use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::log;
use crate::mainthread::{self, Outcome};
use crate::pipe::Shared;

const POLL: Duration = Duration::from_millis(25);
const COOLDOWN: Duration = Duration::from_secs(15);
const VK_S: i32 = 0x53;

fn down(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

fn game_has_focus() -> bool {
    let w = unsafe { GetForegroundWindow() };
    if w.is_null() {
        return false;
    }
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(w, &mut pid) };
    pid == unsafe { GetCurrentProcessId() }
}

pub fn run(shared: Arc<Shared>) {
    let mut was_s = false;
    let mut last: Option<Instant> = None;
    loop {
        sleep(POLL);
        if !shared.ingame_save.load(Ordering::SeqCst) {
            was_s = false;
            continue;
        }
        let s = down(VK_S);
        let pressed = s && !was_s;
        was_s = s;
        if !pressed || !down(VK_CONTROL as i32) || down(VK_MENU as i32) || down(VK_SHIFT as i32) || !game_has_focus() {
            continue;
        }
        if last.is_some_and(|t| t.elapsed() < COOLDOWN) {
            continue;
        }
        let Some(r) = shared.resolved.get() else { continue };
        let ready = {
            let _il2cpp = r.api.attach(r.domain);
            r.can_save() && r.in_game()
        };
        if !ready {
            log::line("Ctrl+S save skipped: not in a game");
            continue;
        }
        last = Some(Instant::now());
        let out = mainthread::run(|| match crate::SHARED.get().and_then(|s| s.resolved.get()) {
            Some(r) => r.save_now(),
            None => Err("not_ready".into()),
        }, Duration::from_secs(3));
        match out {
            Outcome::Done(Ok(())) => log::line("saved by Ctrl+S in game"),
            Outcome::Done(Err(e)) => log::line(&format!("Ctrl+S save failed: {e}")),
            Outcome::Queued => log::line("Ctrl+S save queued"),
            Outcome::Expired => log::line("Ctrl+S save timed out"),
        }
    }
}
