use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    FlushFileBuffers, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PeekNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};

use crate::features::{pending, Read, Resolved};
use crate::log;
use crate::il2cpp::Attached;
use crate::mainthread::{self, Outcome};

const MAIN_WAIT: Duration = Duration::from_secs(3);

fn outcome_text<T>(o: &Outcome<Result<T, String>>) -> String {
    match o {
        Outcome::Done(Ok(_)) => "done".into(),
        Outcome::Done(Err(e)) => e.clone(),
        Outcome::Queued => "queued".into(),
        Outcome::Expired => "timeout".into(),
    }
}

fn reply(id: Value, what: &str, out: Outcome<Result<(), String>>) -> Value {
    match out {
        Outcome::Done(Ok(())) => {
            log::line(&format!("{what} done on the main thread"));
            json!({ "id": id, "ok": true })
        }
        Outcome::Done(Err(e)) => json!({ "id": id, "ok": false, "error": e }),
        Outcome::Queued => json!({ "id": id, "ok": true, "queued": true }),
        Outcome::Expired => json!({ "id": id, "ok": false, "error": "timeout" }),
    }
}

pub const PIPE_NAME: &str = r"\\.\pipe\whiteout-bridge";
pub const PROTOCOL: u64 = 1;
const BUF: u32 = 64 * 1024;
const MAX_LINE: usize = 64 * 1024;
const TICK: Duration = Duration::from_millis(20);
const MIN_HZ: f64 = 0.2;
const MAX_HZ: f64 = 20.0;

pub struct Shared {
    pub resolved: OnceLock<Resolved>,
    pub failed: OnceLock<String>,
    pub ingame_save: AtomicBool,
    pub background: AtomicBool,
}

pub fn serve_forever(shared: Arc<Shared>) {
    let name: Vec<u16> = PIPE_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    let mut warned = false;
    loop {
        let h = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                BUF,
                BUF,
                0,
                null(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            if !warned {
                log::line(&format!("pipe create failed ({}), retrying", unsafe { GetLastError() }));
                warned = true;
            }
            sleep(Duration::from_secs(5));
            continue;
        }
        warned = false;
        let ok = unsafe { ConnectNamedPipe(h, null_mut()) } != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if ok {
            log::line("client connected");
            let mut session = Session { h, shared: &shared, buf: Vec::new(), sub: None, sent_ready: false };
            let reason = session.run();
            log::line(&format!("client disconnected ({reason})"));
        }
        unsafe {
            FlushFileBuffers(h);
            DisconnectNamedPipe(h);
            CloseHandle(h);
        }
    }
}

struct Sub {
    paths: Vec<String>,
    every: Duration,
    next: Instant,
}

struct Session<'a> {
    h: HANDLE,
    shared: &'a Shared,
    buf: Vec<u8>,
    sub: Option<Sub>,
    sent_ready: bool,
}

impl<'a> Session<'a> {
    fn run(&mut self) -> &'static str {
        let ready = self.resolved().is_some();
        let hello = {
            let _il2cpp = self.il2cpp();
            self.hello()
        };
        if !self.send(&hello) {
            return "write failed";
        }
        self.sent_ready = ready;
        loop {
            match self.pump() {
                Ok(()) => {}
                Err(r) => return r,
            }
            if !self.sent_ready {
                if let Some(r) = self.resolved() {
                    let _il2cpp = self.il2cpp();
                    let msg = json!({ "type": "features", "ready": true, "features": r.features, "game": r.game_version() });
                    if !self.send(&msg) {
                        return "write failed";
                    }
                    self.sent_ready = true;
                }
            }
            if let Some(sub) = self.sub.as_mut() {
                if Instant::now() >= sub.next {
                    sub.next = Instant::now() + sub.every;
                    let paths = sub.paths.clone();
                    let values = {
                        let _il2cpp = self.il2cpp();
                        self.snapshot(&paths)
                    };
                    let msg = json!({ "type": "values", "t": now_ms(), "values": values });
                    if !self.send(&msg) {
                        return "write failed";
                    }
                }
            }
            sleep(TICK);
        }
    }

    fn resolved(&mut self) -> Option<&'a Resolved> {
        let shared: &'a Shared = self.shared;
        shared.resolved.get()
    }

    fn il2cpp(&self) -> Option<Attached> {
        self.shared.resolved.get().map(|r| r.api.attach(r.domain))
    }

    fn hello(&mut self) -> Value {
        let failed = self.shared.failed.get().cloned();
        let (ready, features, game) = match self.resolved() {
            Some(r) => (true, r.features.clone(), r.game_version()),
            None => (false, pending(), None),
        };
        json!({
            "type": "hello",
            "bridge": env!("CARGO_PKG_VERSION"),
            "protocol": PROTOCOL,
            "game": game,
            "process": "tld.exe",
            "ready": ready,
            "error": failed,
            "features": features,
            "paths": Resolved::paths(),
        })
    }

    fn pump(&mut self) -> Result<(), &'static str> {
        let mut avail: u32 = 0;
        if unsafe { PeekNamedPipe(self.h, null_mut(), 0, null_mut(), &mut avail, null_mut()) } == 0 {
            return Err("peer closed");
        }
        if avail == 0 {
            return Ok(());
        }
        let mut chunk = vec![0u8; avail.min(BUF) as usize];
        let mut got: u32 = 0;
        if unsafe { ReadFile(self.h, chunk.as_mut_ptr(), chunk.len() as u32, &mut got, null_mut()) } == 0 {
            return Err("read failed");
        }
        self.buf.extend_from_slice(&chunk[..got as usize]);
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            let text = String::from_utf8_lossy(&line);
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let reply = {
                let _il2cpp = self.il2cpp();
                self.handle(text)
            };
            if !self.send(&reply) {
                return Err("write failed");
            }
        }
        if self.buf.len() > MAX_LINE {
            return Err("line too long");
        }
        Ok(())
    }

    fn handle(&mut self, text: &str) -> Value {
        let Ok(req) = serde_json::from_str::<Value>(text) else {
            return json!({ "ok": false, "error": "bad_request" });
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let op = req.get("op").and_then(Value::as_str).unwrap_or("");
        match op {
            "ping" => json!({ "id": id, "ok": true }),
            "hello" => {
                let mut h = self.hello();
                h["id"] = id;
                h
            }
            "get" => {
                let Some(path) = req.get("path").and_then(Value::as_str) else {
                    return json!({ "id": id, "ok": false, "error": "bad_request" });
                };
                match self.read(path) {
                    Read::Value(v) => {
                        let mut out = json!({ "id": id, "ok": true });
                        if let (Some(o), Some(src)) = (out.as_object_mut(), v.as_object()) {
                            for (k, val) in src {
                                o.insert(k.clone(), val.clone());
                            }
                        }
                        out
                    }
                    Read::Err(e) => json!({ "id": id, "ok": false, "error": e }),
                }
            }
            "subscribe" => {
                let paths: Vec<String> = req
                    .get("paths")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).take(64).collect())
                    .unwrap_or_default();
                let hz = req.get("hz").and_then(Value::as_f64).unwrap_or(2.0).clamp(MIN_HZ, MAX_HZ);
                if paths.is_empty() {
                    self.sub = None;
                } else {
                    self.sub = Some(Sub { paths, every: Duration::from_secs_f64(1.0 / hz), next: Instant::now() });
                }
                json!({ "id": id, "ok": true })
            }
            "call" => {
                let name = req.get("name").and_then(Value::as_str).unwrap_or("");
                if name == "add_item" {
                    return self.add_item(id, &req);
                }
                if name != "save" {
                    return json!({ "id": id, "ok": false, "error": "unknown_call" });
                }
                let Some(r) = self.resolved() else {
                    return json!({ "id": id, "ok": false, "error": "not_ready" });
                };
                if !r.can_save() {
                    return json!({ "id": id, "ok": false, "error": "unsupported" });
                }
                if !r.in_game() {
                    return json!({ "id": id, "ok": false, "error": "not_in_game" });
                }
                let out = mainthread::run(|| match crate::SHARED.get().and_then(|s| s.resolved.get()) {
                    Some(r) => r.save_now(),
                    None => Err("not_ready".into()),
                }, MAIN_WAIT);
                reply(id, "save", out)
            }
            "config" => {
                if let Some(on) = req.get("ingame_save").and_then(Value::as_bool) {
                    if self.shared.ingame_save.swap(on, Ordering::SeqCst) != on {
                        log::line(&format!("in-game Ctrl+S save {}", if on { "on" } else { "off" }));
                    }
                }
                if let Some(on) = req.get("background").and_then(Value::as_bool) {
                    let changed = self.shared.background.swap(on, Ordering::SeqCst) != on;
                    let supported = self.resolved().is_some_and(|r| r.background.is_some());
                    if changed && supported {
                        let out = mainthread::run(move || match crate::SHARED.get().and_then(|s| s.resolved.get()) {
                            Some(r) => r.set_background(on),
                            None => Err("not_ready".into()),
                        }, Duration::from_millis(1500));
                        log::line(&format!("run in background {} ({})", if on { "on" } else { "off" }, outcome_text(&out)));
                    }
                }
                json!({
                    "id": id,
                    "ok": true,
                    "ingame_save": self.shared.ingame_save.load(Ordering::SeqCst),
                    "background": self.shared.background.load(Ordering::SeqCst),
                })
            }
            "set" => json!({ "id": id, "ok": false, "error": "read_only" }),
            _ => json!({ "id": id, "ok": false, "error": "unknown_op" }),
        }
    }

    fn add_item(&mut self, id: Value, req: &Value) -> Value {
        let item = req.get("item").and_then(Value::as_str).unwrap_or("");
        let valid = !item.is_empty() && item.len() <= 64 && item.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !valid {
            return json!({ "id": id, "ok": false, "error": "bad_request" });
        }
        let count = req.get("count").and_then(Value::as_i64).unwrap_or(1).clamp(1, 999) as i32;
        let condition = req.get("condition").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 1.0) as f32;
        let Some(r) = self.resolved() else {
            return json!({ "id": id, "ok": false, "error": "not_ready" });
        };
        if !r.can_add_items() {
            return json!({ "id": id, "ok": false, "error": "unsupported" });
        }
        if !r.in_game() {
            return json!({ "id": id, "ok": false, "error": "not_in_game" });
        }
        let name = item.to_string();
        let out = mainthread::run(move || match crate::SHARED.get().and_then(|s| s.resolved.get()) {
            Some(r) => r.add_item_now(&name, count, condition),
            None => Err("not_ready".into()),
        }, MAIN_WAIT);
        match &out {
            Outcome::Done(Ok(())) => log::line(&format!("added {count} x {item} at {:.0}%", condition * 100.0)),
            Outcome::Done(Err(e)) => log::line(&format!("add {item} failed: {e}")),
            Outcome::Queued => log::line(&format!("add {count} x {item} queued until the game runs again")),
            Outcome::Expired => log::line(&format!("add {item} timed out")),
        }
        let mut v = reply(id, "add_item", out);
        if v["ok"] == true {
            v["item"] = json!(item);
            v["count"] = json!(count);
        }
        v
    }

    fn read(&mut self, path: &str) -> Read {
        match self.resolved() {
            Some(r) => r.read(path),
            None => Read::Err("not_ready"),
        }
    }

    fn snapshot(&mut self, paths: &[String]) -> Map<String, Value> {
        let mut out = Map::new();
        for p in paths {
            let v = match self.read(p) {
                Read::Value(v) => v,
                Read::Err(e) => json!({ "error": e }),
            };
            out.insert(p.clone(), v);
        }
        out
    }

    fn send(&self, v: &Value) -> bool {
        let mut line = v.to_string().into_bytes();
        line.push(b'\n');
        let mut off = 0usize;
        while off < line.len() {
            let mut wrote: u32 = 0;
            let ok = unsafe {
                WriteFile(self.h, line[off..].as_ptr(), (line.len() - off) as u32, &mut wrote, null_mut())
            };
            if ok == 0 || wrote == 0 {
                return false;
            }
            off += wrote as usize;
        }
        true
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
