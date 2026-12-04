#![cfg(windows)]

mod features;
mod forward;
mod hotkey;
mod il2cpp;
mod log;
mod mainthread;
mod pipe;
mod trace;

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::{Arc, OnceLock};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HMODULE, TRUE};
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW, GetModuleHandleW};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::{CreateThread, GetCurrentProcessId};

use features::Resolved;
use il2cpp::Api;
use pipe::Shared;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

#[used]
pub static WHITEOUT_BRIDGE_VERSION: &str = concat!("WHITEOUT-BRIDGE-VERSION:", env!("CARGO_PKG_VERSION"), "\0");
const GAME_EXE: &str = "tld.exe";
const GAME_ASSEMBLY: &str = "GameAssembly.dll";
const ASSEMBLY: &str = "Assembly-CSharp";
const WAIT_LIMIT: Duration = Duration::from_secs(180);
const INIT_LIMIT: Duration = Duration::from_secs(300);
const INIT_SETTLE: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(50);

const ANTI_CHEAT: &[&str] = &[
    "EasyAntiCheat.dll",
    "EasyAntiCheat_x64.dll",
    "EasyAntiCheat_EOS.dll",
    "BEClient.dll",
    "BEClient_x64.dll",
    "GameGuard.des",
    "xigncode.dll",
];

#[no_mangle]
pub unsafe extern "system" fn DllMain(module: HMODULE, reason: u32, _: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        DisableThreadLibraryCalls(module);
        let thread = CreateThread(null(), 0, Some(worker), null(), 0, null_mut());
        if !thread.is_null() {
            CloseHandle(thread);
        }
    }
    TRUE
}

unsafe extern "system" fn worker(_: *mut c_void) -> u32 {
    let _ = std::panic::catch_unwind(run);
    0
}

fn run() {
    std::hint::black_box(&WHITEOUT_BRIDGE_VERSION);
    let Some(exe) = exe_path() else { return };
    let is_game = exe
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case(GAME_EXE));
    if !is_game {
        return;
    }
    let game_dir = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
    log::open(&game_dir);
    log::line(&format!(
        "loaded whiteout-bridge {VERSION} pid {} exe {}",
        unsafe { GetCurrentProcessId() },
        exe.display()
    ));
    if idle_for_anti_cheat() {
        return;
    }
    let started = Instant::now();
    let game_assembly = loop {
        if let Some(h) = module(GAME_ASSEMBLY) {
            break h;
        }
        if started.elapsed() > WAIT_LIMIT {
            log::line("GameAssembly not found, giving up");
            return;
        }
        sleep(POLL);
    };
    log::line(&format!(
        "GameAssembly found at {:#x} after {} ms",
        game_assembly as usize,
        started.elapsed().as_millis()
    ));
    let missing = il2cpp::missing(game_assembly);
    if !missing.is_empty() {
        log::line(&format!("il2cpp exports missing: {}", missing.join(", ")));
        return;
    }
    log::line(&format!("il2cpp exports ok ({}/{})", il2cpp::REQUIRED.len(), il2cpp::REQUIRED.len()));
    let Some(api) = Api::load(game_assembly) else {
        log::line("il2cpp bind failed");
        return;
    };
    let shared = Arc::new(Shared { resolved: OnceLock::new(), failed: OnceLock::new(), ingame_save: std::sync::atomic::AtomicBool::new(false), background: std::sync::atomic::AtomicBool::new(false) });
    let _ = SHARED.set(shared.clone());
    let server = shared.clone();
    std::thread::spawn(move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pipe::serve_forever(server)));
        log::line("pipe server stopped");
    });
    log::line(&format!("pipe {} listening", pipe::PIPE_NAME));
    match resolve(api) {
        Ok(r) => {
            log::line("resolver ready");
            let _ = shared.resolved.set(r);
            let keys = shared.clone();
            std::thread::spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hotkey::run(keys)));
                log::line("hotkey thread stopped");
            });
            let tracer = shared.clone();
            std::thread::spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| trace::run(tracer, game_dir)));
                log::line("trace thread stopped");
            });
        }
        Err(e) => {
            log::line(&format!("resolver failed: {e}"));
            let _ = shared.failed.set(e);
        }
    }
}

fn resolve(api: Api) -> Result<Resolved, String> {
    let started = Instant::now();
    while unsafe { (api.get_corlib)() }.is_null() {
        if started.elapsed() > INIT_LIMIT {
            return Err("il2cpp did not initialise".into());
        }
        sleep(POLL);
    }
    sleep(INIT_SETTLE);
    log::line(&format!("il2cpp initialised after {} ms", started.elapsed().as_millis()));
    if idle_for_anti_cheat() {
        return Err("anti-cheat present".into());
    }
    let domain = unsafe { (api.domain_get)() };
    if domain.is_null() {
        return Err("no il2cpp domain".into());
    }
    let thread = unsafe { (api.thread_attach)(domain) };
    let detach = api.thread_detach;
    let result = resolve_attached(api, domain);
    if !thread.is_null() {
        unsafe { detach(thread) };
    }
    result
}

fn resolve_attached(api: Api, domain: il2cpp::Ptr) -> Result<Resolved, String> {
    let name = std::ffi::CString::new(ASSEMBLY).unwrap();
    let assembly = unsafe { (api.domain_assembly_open)(domain, name.as_ptr()) };
    if assembly.is_null() {
        return Err(format!("{ASSEMBLY} not found"));
    }
    let image = unsafe { (api.assembly_get_image)(assembly) };
    if image.is_null() {
        return Err(format!("{ASSEMBLY} has no image"));
    }
    let mut r = Resolved::new(api, domain, image, &|s| log::line(s)).ok_or_else(|| "GameManager not found".to_string())?;
    let core = std::ffi::CString::new("UnityEngine.CoreModule").unwrap();
    let core_asm = unsafe { (r.api.domain_assembly_open)(domain, core.as_ptr()) };
    let core_img = if core_asm.is_null() { std::ptr::null_mut() } else { unsafe { (r.api.assembly_get_image)(core_asm) } };
    r.background = (!core_img.is_null())
        .then(|| r.api.class_ns(core_img, "UnityEngine", "Application"))
        .flatten()
        .and_then(|c| r.api.method(c, "set_runInBackground", 1));
    log::line(if r.background.is_some() { "background ok: Application.set_runInBackground" } else { "background unsupported" });
    if r.in_game() {
        log::line("note: a game is already loaded while installing the hook");
    }
    match mainthread::install(&r.api, r.game_manager) {
        Ok(at) => log::line(&format!("main thread hook installed on GameManager.Update at {at:#x}")),
        Err(e) => log::line(&format!("main thread hook unavailable: {e}")),
    }
    Ok(r)
}

fn idle_for_anti_cheat() -> bool {
    match ANTI_CHEAT.iter().copied().find(|m| module(m).is_some()) {
        Some(m) => {
            log::line(&format!("anti-cheat module {m} present, bridge stays idle"));
            true
        }
        None => false,
    }
}

fn exe_path() -> Option<PathBuf> {
    let mut buf = vec![0u16; 32768];
    let len = unsafe { GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
}

fn module(name: &str) -> Option<HMODULE> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe { GetModuleHandleW(wide.as_ptr()) };
    (!h.is_null()).then_some(h)
}
