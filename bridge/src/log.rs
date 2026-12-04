use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

const LOG_NAME: &str = "whiteout-bridge.log";

static LOG: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub fn open(game_dir: &Path) {
    let mut candidates = vec![game_dir.join(LOG_NAME)];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(Path::new(&local).join("Hinterland").join("TheLongDark").join(LOG_NAME));
    }
    candidates.push(std::env::temp_dir().join(LOG_NAME));
    let file = candidates
        .iter()
        .find_map(|p| OpenOptions::new().create(true).write(true).truncate(true).open(p).ok());
    let _ = LOG.set(Mutex::new(file));
}

pub fn line(text: &str) {
    let Some(lock) = LOG.get() else { return };
    let Ok(mut guard) = lock.lock() else { return };
    let Some(f) = guard.as_mut() else { return };
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let _ = writeln!(
        f,
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {text}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    );
    let _ = f.flush();
}
