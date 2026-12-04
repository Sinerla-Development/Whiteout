use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(windows)]
pub const PIPE: &str = r"\\.\pipe\whiteout-bridge";
pub const PROTOCOL: u64 = 1;
pub const PATHS: [&str; 15] = [
    "player.health",
    "player.calories",
    "player.thirst",
    "player.fatigue",
    "player.freezing",
    "player.position",
    "player.save_position",
    "player.sleeping",
    "world.weather",
    "world.indoors",
    "world.temperature",
    "world.wind_strength",
    "world.wind_mph",
    "world.windchill",
    "game.scene",
];
const MAX_PATHS: usize = 64;
pub const HZ: f64 = 2.0;
const RETRY: Duration = Duration::from_secs(2);
const CALL_TIMEOUT: Duration = Duration::from_secs(4);

#[cfg_attr(not(windows), allow(dead_code))]
pub struct Outgoing {
    pub id: u64,
    pub line: String,
    pub reply: Sender<Value>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveStatus {
    pub state: String,
    pub bridge: Option<String>,
    pub game: Option<String>,
    pub protocol: Option<u64>,
    pub ready: bool,
    pub features: Value,
    pub error: Option<String>,
}

impl LiveStatus {
    pub fn off() -> Self {
        LiveStatus {
            state: if cfg!(windows) { "off" } else { "unsupported" }.into(),
            bridge: None,
            game: None,
            protocol: None,
            ready: false,
            features: json!({}),
            error: None,
        }
    }
}

pub struct Live {
    status: Mutex<LiveStatus>,
    outbox: Mutex<Option<Sender<Outgoing>>>,
    next_id: AtomicU64,
    ingame_save: AtomicBool,
    background: AtomicBool,
    save_key: Mutex<Option<String>>,
}

impl Default for Live {
    fn default() -> Self {
        Live {
            status: Mutex::new(LiveStatus::off()),
            outbox: Mutex::new(None),
            next_id: AtomicU64::new(100),
            ingame_save: AtomicBool::new(true),
            background: AtomicBool::new(true),
            save_key: Mutex::new(None),
        }
    }
}

pub fn request_line(id: u64, op: &str, extra: Value) -> String {
    let mut v = json!({ "id": id, "op": op });
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        for (k, x) in e {
            o.insert(k.clone(), x.clone());
        }
    }
    format!("{v}\n")
}

pub fn reply_error(v: &Value) -> Option<String> {
    if v.get("ok").and_then(Value::as_bool) == Some(true) {
        None
    } else {
        Some(v.get("error").and_then(Value::as_str).unwrap_or("failed").to_string())
    }
}

fn call(live: &Live, op: &str, extra: Value) -> Result<Value, String> {
    let tx = live.outbox.lock().map_err(|_| "lock")?.clone().ok_or("not_connected")?;
    let id = live.next_id.fetch_add(1, Ordering::SeqCst);
    let (reply, rx) = mpsc::channel();
    tx.send(Outgoing { id, line: request_line(id, op, extra), reply }).map_err(|_| "not_connected")?;
    let v = rx.recv_timeout(CALL_TIMEOUT).map_err(|_| "timeout")?;
    match reply_error(&v) {
        None => Ok(v),
        Some(e) => Err(e),
    }
}

pub fn save_game(app: &AppHandle) -> Result<Value, String> {
    call(&app.state::<Live>(), "call", json!({ "name": "save" }))
}

#[tauri::command(async)]
pub fn live_save(app: AppHandle) -> Result<Value, String> {
    save_game(&app)
}

fn config_extra(live: &Live) -> Value {
    json!({
        "ingame_save": live.ingame_save.load(Ordering::SeqCst),
        "background": live.background.load(Ordering::SeqCst),
    })
}

#[tauri::command(async)]
pub fn live_add_item(app: AppHandle, item: String, count: i64, condition: f64) -> Result<Value, String> {
    call(
        &app.state::<Live>(),
        "call",
        json!({ "name": "add_item", "item": item, "count": count.clamp(1, 999), "condition": condition.clamp(0.0, 1.0) }),
    )
}

#[tauri::command(async)]
pub fn live_config(live: State<'_, Live>, ingame_save: bool, background: bool) -> Result<(), String> {
    live.ingame_save.store(ingame_save, Ordering::SeqCst);
    live.background.store(background, Ordering::SeqCst);
    match call(&live, "config", config_extra(&live)) {
        Ok(_) => Ok(()),
        Err(e) if e == "not_connected" => Ok(()),
        Err(e) => Err(e),
    }
}

#[tauri::command(async)]
pub fn live_save_key(app: AppHandle, live: State<'_, Live>, accel: Option<String>) -> Result<(), String> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let gs = app.global_shortcut();
    let mut cur = live.save_key.lock().map_err(|_| "io: lock")?;
    if let Some(old) = cur.take() {
        let _ = gs.unregister(old.as_str());
    }
    let Some(next) = accel.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) else {
        return Ok(());
    };
    gs.on_shortcut(next.as_str(), |app, _, event| {
        if event.state() == ShortcutState::Pressed {
            let app = app.clone();
            thread::spawn(move || {
                let result = save_game(&app);
                let queued = result.as_ref().ok().and_then(|v| v.get("queued")).and_then(Value::as_bool).unwrap_or(false);
                let _ = app.emit("live-save", json!({ "ok": result.is_ok(), "queued": queued, "error": result.err(), "source": "shortcut" }));
            });
        }
    })
    .map_err(|e| format!("shortcut: {e}"))?;
    *cur = Some(next);
    Ok(())
}

pub fn from_hello(hello: &Value) -> Option<LiveStatus> {
    if hello.get("type").and_then(Value::as_str) != Some("hello") {
        return None;
    }
    let protocol = hello.get("protocol").and_then(Value::as_u64);
    let bridge = hello.get("bridge").and_then(Value::as_str).map(String::from);
    let matches = protocol == Some(PROTOCOL);
    Some(LiveStatus {
        state: if matches { "on" } else { "old" }.into(),
        error: if matches {
            hello.get("error").and_then(Value::as_str).map(String::from)
        } else {
            Some(format!(
                "The bridge speaks protocol {}, this Whiteout needs {PROTOCOL}",
                protocol.map(|p| p.to_string()).unwrap_or_else(|| "?".into())
            ))
        },
        bridge,
        game: hello.get("game").and_then(Value::as_str).map(String::from),
        protocol,
        ready: hello.get("ready").and_then(Value::as_bool).unwrap_or(false),
        features: hello.get("features").cloned().unwrap_or_else(|| json!({})),
    })
}

pub fn paths_from_hello(hello: &Value) -> Vec<String> {
    let offered: Vec<String> = hello
        .get("paths")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).take(MAX_PATHS).collect())
        .unwrap_or_default();
    if offered.is_empty() {
        PATHS.iter().map(|p| p.to_string()).collect()
    } else {
        offered
    }
}

pub fn subscribe_line(paths: &[String]) -> String {
    format!("{}\n", json!({ "id": 1, "op": "subscribe", "paths": paths, "hz": HZ }))
}

fn set_status(app: &AppHandle, next: LiveStatus) {
    let live = app.state::<Live>();
    let changed = match live.status.lock() {
        Ok(mut s) => {
            let changed = *s != next;
            *s = next.clone();
            changed
        }
        Err(_) => false,
    };
    if changed {
        let _ = app.emit("live-status", next);
    }
}

#[cfg(windows)]
fn current(app: &AppHandle) -> LiveStatus {
    app.state::<Live>().status.lock().map(|s| s.clone()).unwrap_or_else(|_| LiveStatus::off())
}

#[tauri::command]
pub fn live_status(live: State<'_, Live>) -> LiveStatus {
    live.status.lock().map(|s| s.clone()).unwrap_or_else(|_| LiveStatus::off())
}

pub fn start(app: AppHandle) {
    if !cfg!(windows) {
        return;
    }
    thread::spawn(move || loop {
        let (tx, rx) = mpsc::channel::<Outgoing>();
        if let Ok(mut o) = app.state::<Live>().outbox.lock() {
            *o = Some(tx);
        }
        let _ = session(&app, &rx);
        if let Ok(mut o) = app.state::<Live>().outbox.lock() {
            *o = None;
        }
        set_status(&app, LiveStatus::off());
        thread::sleep(RETRY);
    });
}

#[cfg(windows)]
fn session(app: &AppHandle, outbox: &Receiver<Outgoing>) -> Result<(), String> {
    use std::fs::OpenOptions;
    use std::io::{BufRead, BufReader, Write};

    let file = OpenOptions::new().read(true).write(true).open(PIPE).map_err(|e| e.to_string())?;
    let mut writer = file.try_clone().map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
        return Err("closed".into());
    }
    let hello: Value = serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
    let status = from_hello(&hello).ok_or("no hello")?;
    let subscribe = status.state == "on";
    set_status(app, status);
    if subscribe {
        let config = config_extra(&app.state::<Live>());
        writer.write_all(subscribe_line(&paths_from_hello(&hello)).as_bytes()).map_err(|e| e.to_string())?;
        writer.write_all(request_line(2, "config", config).as_bytes()).map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
    }
    let mut pending: Vec<(u64, Sender<Value>)> = Vec::new();
    loop {
        while let Ok(out) = outbox.try_recv() {
            if !subscribe {
                let _ = out.reply.send(json!({ "ok": false, "error": "bridge_outdated" }));
                continue;
            }
            writer.write_all(out.line.as_bytes()).map_err(|e| e.to_string())?;
            writer.flush().map_err(|e| e.to_string())?;
            pending.push((out.id, out.reply));
        }
        line.clear();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else { continue };
        if let Some(id) = msg.get("id").and_then(Value::as_u64) {
            if let Some(i) = pending.iter().position(|(p, _)| *p == id) {
                let (_, reply) = pending.swap_remove(i);
                let _ = reply.send(msg);
            }
            continue;
        }
        match msg.get("type").and_then(Value::as_str) {
            Some("values") => {
                let _ = app.emit("live-values", msg.get("values").cloned().unwrap_or_else(|| json!({})));
            }
            Some("features") => {
                let mut s = current(app);
                s.ready = msg.get("ready").and_then(Value::as_bool).unwrap_or(true);
                if let Some(f) = msg.get("features") {
                    s.features = f.clone();
                }
                if let Some(g) = msg.get("game").and_then(Value::as_str) {
                    s.game = Some(g.to_string());
                }
                set_status(app, s);
            }
            _ => {}
        }
    }
}

#[cfg(not(windows))]
fn session(_app: &AppHandle, _outbox: &Receiver<Outgoing>) -> Result<(), String> {
    Err("unsupported".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_with_matching_protocol_is_on() {
        let s = from_hello(&json!({
            "type": "hello", "bridge": "0.1.0", "protocol": 1, "ready": false, "game": "2.60 189457",
            "features": { "health": "pending" }
        }))
        .unwrap();
        assert_eq!(s.state, "on");
        assert_eq!(s.game.as_deref(), Some("2.60 189457"));
        assert_eq!(s.bridge.as_deref(), Some("0.1.0"));
        assert!(!s.ready);
        assert_eq!(s.features["health"], "pending");
        assert!(s.error.is_none());
    }

    #[test]
    fn hello_with_other_protocol_is_old() {
        let s = from_hello(&json!({ "type": "hello", "bridge": "9.0.0", "protocol": 2 })).unwrap();
        assert_eq!(s.state, "old");
        assert!(s.error.unwrap().contains("protocol 2"));
    }

    #[test]
    fn requests_are_one_json_line() {
        let line = request_line(7, "call", json!({ "name": "save" }));
        assert!(line.ends_with('\n') && line.matches('\n').count() == 1);
        let v: Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(v["id"], 7);
        assert_eq!(v["op"], "call");
        assert_eq!(v["name"], "save");
    }

    #[test]
    fn replies_report_errors() {
        assert_eq!(reply_error(&json!({ "id": 1, "ok": true })), None);
        assert_eq!(reply_error(&json!({ "id": 1, "ok": false, "error": "not_in_game" })).as_deref(), Some("not_in_game"));
        assert_eq!(reply_error(&json!({ "id": 1 })).as_deref(), Some("failed"));
    }

    #[test]
    fn non_hello_is_rejected() {
        assert!(from_hello(&json!({ "type": "values" })).is_none());
    }

    #[test]
    fn subscribe_line_lists_paths_once() {
        let paths = paths_from_hello(&json!({ "type": "hello" }));
        assert_eq!(paths.len(), PATHS.len());
        let line = subscribe_line(&paths);
        assert!(line.ends_with('\n'));
        let v: Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(v["op"], "subscribe");
        assert_eq!(v["paths"].as_array().unwrap().len(), PATHS.len());
    }

    #[test]
    fn paths_offered_by_the_bridge_win() {
        let paths = paths_from_hello(&json!({ "type": "hello", "paths": ["player.health", "world.wind", 7] }));
        assert_eq!(paths, vec!["player.health".to_string(), "world.wind".to_string()]);
    }
}
