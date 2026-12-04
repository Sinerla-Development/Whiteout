use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::features::Resolved;
use crate::il2cpp::{cstr, read_ptr, Api, Ptr, FIELD_STATIC, TYPE_CLASS};
use crate::log;
use crate::pipe::Shared;

const FLAG: &str = "whiteout-trace.on";
const OUT: &str = "whiteout-trace.tsv";
const SAMPLE: Duration = Duration::from_millis(500);
const FLAG_CHECK: Duration = Duration::from_secs(2);
const FLOAT_EVERY: Duration = Duration::from_secs(1);
const MAX_BYTES: u64 = 200 * 1024 * 1024;
const MAX_FIELDS: usize = 30000;
const MAX_STR: usize = 120;
const FIELD_LITERAL: i32 = 0x40;
const BAD_OFFSET: usize = 0x10_0000;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Bool,
    Char,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Str,
    Vec2,
    Vec3,
    Quat,
}

impl Kind {
    fn from_enum(t: i32) -> Option<Kind> {
        Some(match t {
            0x02 => Kind::Bool,
            0x03 => Kind::Char,
            0x04 => Kind::I8,
            0x05 => Kind::U8,
            0x06 => Kind::I16,
            0x07 => Kind::U16,
            0x08 => Kind::I32,
            0x09 => Kind::U32,
            0x0a => Kind::I64,
            0x0b => Kind::U64,
            0x0c => Kind::F32,
            0x0d => Kind::F64,
            0x0e => Kind::Str,
            _ => return None,
        })
    }

    fn smooth(self) -> bool {
        matches!(self, Kind::F32 | Kind::F64 | Kind::Vec2 | Kind::Vec3 | Kind::Quat)
    }
}

struct Field {
    name: String,
    kind: Kind,
    offset: usize,
    last: Option<String>,
    written: Option<Instant>,
}

struct Component {
    name: String,
    slot: usize,
    class: Ptr,
    fields: Vec<Field>,
}

struct Tracer<'a> {
    api: &'a Api,
    gm: Ptr,
    statics: Vec<Field>,
    slots: Vec<(String, usize)>,
    components: Vec<Component>,
    known: HashSet<usize>,
    total: usize,
}

fn kind_of(api: &Api, field: Ptr) -> Option<Kind> {
    let t = unsafe { (api.field_get_type)(field) };
    if t.is_null() {
        return None;
    }
    let te = unsafe { (api.type_get_type)(t) };
    if te != 0x11 {
        return Kind::from_enum(te);
    }
    let class = unsafe { (api.class_from_type)(t) };
    if class.is_null() {
        return None;
    }
    if unsafe { (api.class_is_enum)(class) } {
        let base = unsafe { (api.class_enum_basetype)(class) };
        if base.is_null() {
            return None;
        }
        return Kind::from_enum(unsafe { (api.type_get_type)(base) });
    }
    let ns = cstr(unsafe { (api.class_get_namespace)(class) });
    if ns != "UnityEngine" {
        return None;
    }
    match cstr(unsafe { (api.class_get_name)(class) }).as_str() {
        "Vector2" => Some(Kind::Vec2),
        "Vector3" => Some(Kind::Vec3),
        "Quaternion" => Some(Kind::Quat),
        _ => None,
    }
}

fn fields_of(api: &Api, class: Ptr, want_static: bool, limit: usize) -> Vec<Field> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut k = class;
    let mut depth = 0;
    while !k.is_null() && depth < 12 {
        let ns = cstr(unsafe { (api.class_get_namespace)(k) });
        if depth > 0 && (ns.starts_with("UnityEngine") || ns.starts_with("System")) {
            break;
        }
        let mut iter: Ptr = null_mut();
        loop {
            let f = unsafe { (api.class_get_fields)(k, &mut iter) };
            if f.is_null() || out.len() >= limit {
                break;
            }
            let flags = unsafe { (api.field_get_flags)(f) };
            if flags & FIELD_LITERAL != 0 || (flags & FIELD_STATIC != 0) != want_static {
                continue;
            }
            let offset = unsafe { (api.field_get_offset)(f) };
            if offset >= BAD_OFFSET || !seen.insert(offset) {
                continue;
            }
            let Some(kind) = kind_of(api, f) else { continue };
            let name = cstr(unsafe { (api.field_get_name)(f) });
            out.push(Field { name, kind, offset, last: None, written: None });
        }
        if want_static {
            break;
        }
        k = unsafe { (api.class_get_parent)(k) };
        depth += 1;
    }
    out
}

unsafe fn read_value(api: &Api, base: *const u8, f: &Field) -> Option<String> {
    let p = base.add(f.offset);
    let ru = |o: usize| std::ptr::read_unaligned(p.add(o) as *const f32);
    Some(match f.kind {
        Kind::Bool => (std::ptr::read_unaligned(p) != 0).to_string(),
        Kind::Char => char::from_u32(std::ptr::read_unaligned(p as *const u16) as u32).unwrap_or('?').to_string(),
        Kind::I8 => (std::ptr::read_unaligned(p as *const i8)).to_string(),
        Kind::U8 => (std::ptr::read_unaligned(p)).to_string(),
        Kind::I16 => (std::ptr::read_unaligned(p as *const i16)).to_string(),
        Kind::U16 => (std::ptr::read_unaligned(p as *const u16)).to_string(),
        Kind::I32 => (std::ptr::read_unaligned(p as *const i32)).to_string(),
        Kind::U32 => (std::ptr::read_unaligned(p as *const u32)).to_string(),
        Kind::I64 => (std::ptr::read_unaligned(p as *const i64)).to_string(),
        Kind::U64 => (std::ptr::read_unaligned(p as *const u64)).to_string(),
        Kind::F32 => num(ru(0) as f64),
        Kind::F64 => num(std::ptr::read_unaligned(p as *const f64)),
        Kind::Vec2 => format!("{},{}", num(ru(0) as f64), num(ru(4) as f64)),
        Kind::Vec3 => format!("{},{},{}", num(ru(0) as f64), num(ru(4) as f64), num(ru(8) as f64)),
        Kind::Quat => format!("{},{},{},{}", num(ru(0) as f64), num(ru(4) as f64), num(ru(8) as f64), num(ru(12) as f64)),
        Kind::Str => {
            let s = std::ptr::read_unaligned(p as *const Ptr);
            match api.string(s) {
                Some(v) => clean(&v),
                None => "null".into(),
            }
        }
    })
}

fn num(v: f64) -> String {
    if !v.is_finite() {
        return v.to_string();
    }
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn clean(s: &str) -> String {
    let mut out: String = s.chars().take(MAX_STR).map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.chars().count() > MAX_STR {
        out.push('…');
    }
    out
}

fn clock() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:02}:{:02}:{:02}.{:03}", t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

impl<'a> Tracer<'a> {
    fn new(r: &'a Resolved) -> Self {
        let api = &r.api;
        let gm = r.game_manager;
        let mut slots = Vec::new();
        let mut iter: Ptr = null_mut();
        loop {
            let f = unsafe { (api.class_get_fields)(gm, &mut iter) };
            if f.is_null() {
                break;
            }
            let flags = unsafe { (api.field_get_flags)(f) };
            if flags & FIELD_STATIC == 0 || flags & FIELD_LITERAL != 0 {
                continue;
            }
            let t = unsafe { (api.field_get_type)(f) };
            if t.is_null() || unsafe { (api.type_get_type)(t) } != TYPE_CLASS {
                continue;
            }
            let offset = unsafe { (api.field_get_offset)(f) };
            if offset >= BAD_OFFSET {
                continue;
            }
            slots.push((cstr(unsafe { (api.field_get_name)(f) }), offset));
        }
        let statics = fields_of(api, gm, true, MAX_FIELDS);
        let total = statics.len();
        Tracer { api, gm, statics, slots, components: Vec::new(), known: HashSet::new(), total }
    }

    fn discover(&mut self, data: *const u8) -> usize {
        let mut added = 0;
        for (name, slot) in self.slots.clone() {
            if self.known.contains(&slot) || self.total >= MAX_FIELDS {
                continue;
            }
            let obj = unsafe { read_ptr(data, slot) };
            if obj.is_null() {
                continue;
            }
            let class = unsafe { (self.api.object_get_class)(obj) };
            if class.is_null() {
                continue;
            }
            let ns = cstr(unsafe { (self.api.class_get_namespace)(class) });
            if ns.starts_with("UnityEngine") || ns.starts_with("System") {
                self.known.insert(slot);
                continue;
            }
            let fields = fields_of(self.api, class, false, MAX_FIELDS - self.total);
            self.known.insert(slot);
            self.total += fields.len();
            added += fields.len();
            let cname = cstr(unsafe { (self.api.class_get_name)(class) });
            self.components.push(Component { name: format!("{name}<{cname}>"), slot, class, fields });
        }
        added
    }

    fn sample(&mut self, out: &mut dyn Write, now: Instant) -> std::io::Result<usize> {
        let Some(data) = self.api.static_data(self.gm) else { return Ok(0) };
        let found = self.discover(data);
        if found > 0 {
            writeln!(out, "{}\t#discover\t{} fields, {} components", clock(), found, self.components.len())?;
        }
        let stamp = clock();
        let mut lines = 0;
        for f in self.statics.iter_mut() {
            lines += emit(self.api, data, "GameManager", f, &stamp, now, out)?;
        }
        for c in self.components.iter_mut() {
            let obj = unsafe { read_ptr(data, c.slot) } as *const u8;
            if obj.is_null() {
                continue;
            }
            if unsafe { (self.api.object_get_class)(obj as Ptr) } != c.class {
                continue;
            }
            for f in c.fields.iter_mut() {
                lines += emit(self.api, obj, &c.name, f, &stamp, now, out)?;
            }
        }
        Ok(lines)
    }
}

fn emit(api: &Api, base: *const u8, owner: &str, f: &mut Field, stamp: &str, now: Instant, out: &mut dyn Write) -> std::io::Result<usize> {
    let Some(v) = (unsafe { read_value(api, base, f) }) else { return Ok(0) };
    if f.last.as_deref() == Some(v.as_str()) {
        return Ok(0);
    }
    if f.kind.smooth() && f.last.is_some() {
        if let Some(w) = f.written {
            if now.duration_since(w) < FLOAT_EVERY {
                return Ok(0);
            }
        }
    }
    writeln!(out, "{stamp}\t{owner}.{}\t{v}", f.name)?;
    f.last = Some(v);
    f.written = Some(now);
    Ok(1)
}

pub fn run(shared: Arc<Shared>, game_dir: PathBuf) {
    let flag = game_dir.join(FLAG);
    let out_path = game_dir.join(OUT);
    loop {
        if flag.exists() {
            if let Some(r) = shared.resolved.get() {
                session(r, &flag, &out_path);
            }
        }
        sleep(FLAG_CHECK);
    }
}

fn session(r: &Resolved, flag: &Path, out_path: &Path) {
    let Ok(file) = File::create(out_path) else {
        log::line(&format!("trace: cannot create {}", out_path.display()));
        return;
    };
    let mut out = BufWriter::new(file);
    let mut tracer = {
        let _il2cpp = r.api.attach(r.domain);
        Tracer::new(r)
    };
    log::line(&format!(
        "trace: started, {} GameManager statics, {} component slots -> {}",
        tracer.statics.len(),
        tracer.slots.len(),
        out_path.display()
    ));
    let _ = writeln!(out, "# whiteout-bridge {} trace, time\tpath\tvalue, floats at most once a second", env!("CARGO_PKG_VERSION"));
    let mut bytes: u64 = 0;
    let mut last_flag = Instant::now();
    loop {
        let now = Instant::now();
        if now.duration_since(last_flag) >= FLAG_CHECK {
            last_flag = now;
            if !flag.exists() {
                let _ = writeln!(out, "{}\t#stop\tflag removed", clock());
                break;
            }
        }
        let mut buf: Vec<u8> = Vec::new();
        let sampled = {
            let _il2cpp = r.api.attach(r.domain);
            tracer.sample(&mut buf, now)
        };
        if sampled.is_err() {
            break;
        }
        bytes += buf.len() as u64;
        if out.write_all(&buf).is_err() {
            break;
        }
        let _ = out.flush();
        if bytes > MAX_BYTES {
            let _ = writeln!(out, "{}\t#stop\tsize limit", clock());
            break;
        }
        sleep(SAMPLE);
    }
    let _ = out.flush();
    log::line(&format!("trace: stopped after {} MB, {} fields in {} components", bytes / (1024 * 1024), tracer.total, tracer.components.len()));
    while flag.exists() {
        sleep(FLAG_CHECK);
    }
}
