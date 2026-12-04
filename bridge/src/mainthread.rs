use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use retour::RawDetour;

use crate::il2cpp::{Api, Ptr};
use crate::log;

type Job = Box<dyn FnOnce() + Send>;
type UpdateFn = unsafe extern "C" fn(*mut c_void, *const c_void);

const JOBS_PER_FRAME: usize = 8;
const IDLE_AFTER: Duration = Duration::from_millis(400);
const QUEUED_TTL: Duration = Duration::from_secs(30 * 60);

pub enum Outcome<T> {
    Done(T),
    Queued,
    Expired,
}

static QUEUE: Mutex<VecDeque<(Instant, Job)>> = Mutex::new(VecDeque::new());
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static LAST_FRAME_MS: AtomicU64 = AtomicU64::new(0);
static START: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

pub fn idle() -> bool {
    let last = LAST_FRAME_MS.load(Ordering::Relaxed);
    last == 0 || now_ms().saturating_sub(last) > IDLE_AFTER.as_millis() as u64
}

pub fn run<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, wait: Duration) -> Outcome<T> {
    if idle() {
        submit(Box::new(move || {
            let _ = f();
        }), QUEUED_TTL);
        return Outcome::Queued;
    }
    let (tx, rx) = mpsc::channel();
    submit(Box::new(move || {
        let _ = tx.send(f());
    }), wait.saturating_sub(Duration::from_millis(500)));
    match rx.recv_timeout(wait) {
        Ok(v) => Outcome::Done(v),
        Err(_) => Outcome::Expired,
    }
}

pub fn install(api: &Api, game_manager: Ptr) -> Result<usize, String> {
    let method = api.method(game_manager, "Update", 0).ok_or("GameManager.Update not found")?;
    let target = unsafe { *(method as *const usize) };
    if target == 0 {
        return Err("GameManager.Update has no code".into());
    }
    let detour = unsafe { RawDetour::new(target as *const (), hooked as *const ()) }.map_err(|e| format!("detour: {e}"))?;
    ORIGINAL.store(detour.trampoline() as *const () as usize, Ordering::SeqCst);
    unsafe { detour.enable() }.map_err(|e| format!("enable: {e}"))?;
    std::mem::forget(detour);
    Ok(target)
}

pub fn submit(job: Job, ttl: Duration) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push_back((Instant::now() + ttl, job));
    }
}

unsafe extern "C" fn hooked(this: *mut c_void, method: *const c_void) {
    let original = ORIGINAL.load(Ordering::SeqCst);
    if original != 0 {
        let f: UpdateFn = std::mem::transmute(original);
        f(this, method);
    }
    LAST_FRAME_MS.store(now_ms(), Ordering::Relaxed);
    if FRAMES.fetch_add(1, Ordering::Relaxed) == 0 {
        log::line("main thread hook: first frame");
    }
    let _ = std::panic::catch_unwind(drain);
}

fn drain() {
    for _ in 0..JOBS_PER_FRAME {
        let next = match QUEUE.try_lock() {
            Ok(mut q) => q.pop_front(),
            Err(_) => return,
        };
        let Some((deadline, job)) = next else { return };
        if Instant::now() <= deadline {
            job();
        }
    }
}
