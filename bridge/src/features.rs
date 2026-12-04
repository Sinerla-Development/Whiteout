use serde_json::{json, Map, Value};

use crate::il2cpp::{read_f32, read_ptr, Api, Ptr, TYPE_BOOL, TYPE_CLASS, TYPE_R4, TYPE_STRING, TYPE_VALUETYPE};

pub struct Need {
    pub key: &'static str,
    pub path: &'static str,
    pub component: &'static str,
    pub class: &'static str,
    pub value: &'static str,
    pub max: &'static str,
}

pub const NEEDS: &[Need] = &[
    Need { key: "health", path: "player.health", component: "m_Condition", class: "Condition", value: "m_CurrentHP", max: "m_MaxHP" },
    Need { key: "calories", path: "player.calories", component: "m_Hunger", class: "Hunger", value: "m_CurrentReserveCalories", max: "m_MaxReserveCalories" },
    Need { key: "thirst", path: "player.thirst", component: "m_Thirst", class: "Thirst", value: "m_CurrentThirst", max: "m_MaxThirst" },
    Need { key: "fatigue", path: "player.fatigue", component: "m_Fatigue", class: "Fatigue", value: "m_CurrentFatigue", max: "m_MaxFatigue" },
    Need { key: "freezing", path: "player.freezing", component: "m_Freezing", class: "Freezing", value: "m_CurrentFreezing", max: "m_MaxFreezing" },
];

pub struct Vec3Field {
    pub key: &'static str,
    pub path: &'static str,
    pub component: &'static str,
    pub class: &'static str,
    pub field: &'static str,
}

pub const VECS: &[Vec3Field] = &[
    Vec3Field { key: "position", path: "player.position", component: "m_PlayerManager", class: "PlayerManager", field: "m_LastPlayerPosition" },
    Vec3Field { key: "save_position", path: "player.save_position", component: "m_PlayerManager", class: "PlayerManager", field: "m_SaveGamePosition" },
];

#[derive(Clone, Copy)]
pub enum ScalarKind {
    Float,
    Bool,
    Enum(&'static [(i32, &'static str)]),
}

pub struct Scalar {
    pub key: &'static str,
    pub path: &'static str,
    pub component: &'static str,
    pub class: &'static str,
    pub field: &'static str,
    pub kind: ScalarKind,
}

const WEATHER_STAGES: &[(i32, &str)] = &[
    (0, "DenseFog"), (1, "LightSnow"), (2, "HeavySnow"), (3, "PartlyCloudy"), (4, "Clear"), (5, "Cloudy"),
    (6, "LightFog"), (7, "Blizzard"), (8, "ClearAurora"), (9, "ToxicFog"), (10, "ElectrostaticFog"), (11, "Undefined"),
];
const INDOOR_STATES: &[(i32, &str)] = &[(-1, "NotSet"), (0, "Outdoors"), (1, "Indoors")];
const WIND_STRENGTHS: &[(i32, &str)] = &[(0, "Calm"), (1, "SlightlyWindy"), (2, "Windy"), (3, "VeryWindy"), (4, "Blizzard")];

pub const SCALARS: &[Scalar] = &[
    Scalar { key: "weather", path: "world.weather", component: "m_Weather", class: "Weather", field: "m_CurrentWeatherStage", kind: ScalarKind::Enum(WEATHER_STAGES) },
    Scalar { key: "indoors", path: "world.indoors", component: "m_Weather", class: "Weather", field: "m_IsIndoors", kind: ScalarKind::Enum(INDOOR_STATES) },
    Scalar { key: "temperature", path: "world.temperature", component: "m_Weather", class: "Weather", field: "m_CurrentTemperature", kind: ScalarKind::Float },
    Scalar { key: "wind_strength", path: "world.wind_strength", component: "m_Wind", class: "Wind", field: "m_CurrentStrength", kind: ScalarKind::Enum(WIND_STRENGTHS) },
    Scalar { key: "wind_mph", path: "world.wind_mph", component: "m_Wind", class: "Wind", field: "m_CurrentMPH", kind: ScalarKind::Float },
    Scalar { key: "wind_angle", path: "world.wind_angle", component: "m_Wind", class: "Wind", field: "m_CurrentAngleDeg", kind: ScalarKind::Float },
    Scalar { key: "windchill", path: "world.windchill", component: "m_Wind", class: "Wind", field: "m_WindChill", kind: ScalarKind::Float },
    Scalar { key: "sleeping", path: "player.sleeping", component: "m_Rest", class: "Rest", field: "m_Sleeping", kind: ScalarKind::Bool },
];

pub const SCENE_PATH: &str = "game.scene";

struct BoundScalar {
    scalar: &'static Scalar,
    component: usize,
    field: usize,
}

struct BoundVec {
    vec: &'static Vec3Field,
    component: usize,
    field: usize,
}

struct Bound {
    need: &'static Need,
    component: usize,
    value: usize,
    max: usize,
}

pub struct Resolved {
    pub api: Api,
    pub domain: Ptr,
    pub game_manager: Ptr,
    scene: Option<usize>,
    bound: Vec<Bound>,
    vecs: Vec<BoundVec>,
    scalars: Vec<BoundScalar>,
    version: Option<usize>,
    #[allow(dead_code)]
    save_flag: Option<usize>,
    player_manager: Option<usize>,
    add_item: Option<Ptr>,
    save_method: Option<Ptr>,
    pub background: Option<Ptr>,
    pub features: Map<String, Value>,
}

unsafe impl Send for Resolved {}
unsafe impl Sync for Resolved {}

pub enum Read {
    Value(Value),
    Err(&'static str),
}

impl Resolved {
    pub fn new(api: Api, domain: Ptr, image: Ptr, log: &dyn Fn(&str)) -> Option<Resolved> {
        let Some(gm) = api.class(image, "GameManager") else {
            log("class GameManager not found");
            return None;
        };
        let mut features = Map::new();
        let scene = match api.field(gm, "m_ActiveScene", TYPE_STRING, true) {
            Ok(o) => {
                features.insert("scene".into(), json!("ok"));
                Some(o)
            }
            Err(e) => {
                log(&format!("scene unsupported: {e}"));
                features.insert("scene".into(), json!("unsupported"));
                None
            }
        };
        let mut bound = Vec::new();
        for need in NEEDS {
            match bind(&api, image, gm, need) {
                Ok(b) => {
                    log(&format!(
                        "{} ok: GameManager.{}@{:#x} {}.{}@{:#x} {}@{:#x}",
                        need.key, need.component, b.component, need.class, need.value, b.value, need.max, b.max
                    ));
                    features.insert(need.key.into(), json!("ok"));
                    bound.push(b);
                }
                Err(e) => {
                    log(&format!("{} unsupported: {e}", need.key));
                    features.insert(need.key.into(), json!("unsupported"));
                }
            }
        }
        let mut vecs = Vec::new();
        for vec in VECS {
            match bind_vec(&api, image, gm, vec) {
                Ok(b) => {
                    log(&format!(
                        "{} ok: GameManager.{}@{:#x} {}.{}@{:#x}",
                        vec.key, vec.component, b.component, vec.class, vec.field, b.field
                    ));
                    features.insert(vec.key.into(), json!("ok"));
                    vecs.push(b);
                }
                Err(e) => {
                    log(&format!("{} unsupported: {e}", vec.key));
                    features.insert(vec.key.into(), json!("unsupported"));
                }
            }
        }
        let mut scalars = Vec::new();
        for sc in SCALARS {
            match bind_scalar(&api, image, gm, sc) {
                Ok(b) => {
                    log(&format!("{} ok: GameManager.{}@{:#x} {}.{}@{:#x}", sc.key, sc.component, b.component, sc.class, sc.field, b.field));
                    features.insert(sc.key.into(), json!("ok"));
                    scalars.push(b);
                }
                Err(e) => {
                    log(&format!("{} unsupported: {e}", sc.key));
                    features.insert(sc.key.into(), json!("unsupported"));
                }
            }
        }
        let version = api.field(gm, "m_GameVersionString", TYPE_STRING, true).ok();
        let save_flag = api.field(gm, "m_CheckPointSaveRequested", TYPE_BOOL, true).ok();
        let save_method = ["TriggerSurvivalSaveAndDisplayHUDMessage", "ForceSaveGame"]
            .iter()
            .find_map(|n| api.method(gm, n, 0).map(|m| (*n, m)));
        match save_method {
            Some((n, _)) => {
                log(&format!("save ok: GameManager.{n}()"));
                features.insert("save".into(), json!("ok"));
            }
            None => {
                log("save unsupported: no GameManager save method");
                features.insert("save".into(), json!("unsupported"));
            }
        }
        let save_method = save_method.map(|(_, m)| m);
        let player_manager = api.field(gm, "m_PlayerManager", TYPE_CLASS, true).ok();
        let add_item = api.class(image, "PlayerManager").and_then(|pm| api.method(pm, "AddItemCONSOLE", 3));
        match (player_manager, add_item) {
            (Some(_), Some(m)) => {
                log(&format!("add_item ok: PlayerManager.AddItemCONSOLE@{m:p}"));
                features.insert("add_item".into(), json!("ok"));
            }
            _ => {
                log("add_item unsupported: PlayerManager.AddItemCONSOLE not found");
                features.insert("add_item".into(), json!("unsupported"));
            }
        }
        Some(Resolved { api, domain, game_manager: gm, scene, bound, vecs, scalars, version, save_flag, player_manager, add_item, save_method, background: None, features })
    }

    pub fn read(&self, path: &str) -> Read {
        if path == SCENE_PATH {
            let Some(off) = self.scene else { return Read::Err("unsupported") };
            let Some(data) = self.api.static_data(self.game_manager) else { return Read::Err("not_ready") };
            let s = unsafe { read_ptr(data, off) };
            return match self.api.string(s) {
                Some(v) => Read::Value(json!({ "value": v })),
                None => Read::Value(json!({ "value": null })),
            };
        }
        if let Some(sc) = SCALARS.iter().find(|x| x.path == path) {
            let Some(b) = self.scalars.iter().find(|b| b.scalar.path == sc.path) else { return Read::Err("unsupported") };
            let Some(data) = self.api.static_data(self.game_manager) else { return Read::Err("not_ready") };
            let obj = unsafe { read_ptr(data, b.component) } as *const u8;
            if obj.is_null() {
                return Read::Err("not_in_game");
            }
            return match sc.kind {
                ScalarKind::Float => {
                    let v = unsafe { read_f32(obj, b.field) };
                    if v.is_finite() { Read::Value(json!({ "value": round(v) })) } else { Read::Err("bad_value") }
                }
                ScalarKind::Bool => {
                    let v = unsafe { std::ptr::read_unaligned(obj.add(b.field)) } != 0;
                    Read::Value(json!({ "value": v }))
                }
                ScalarKind::Enum(names) => {
                    let v = unsafe { std::ptr::read_unaligned(obj.add(b.field) as *const i32) };
                    let name = names.iter().find(|(n, _)| *n == v).map(|(_, s)| *s);
                    Read::Value(json!({ "value": v, "name": name }))
                }
            };
        }
        if let Some(vec) = VECS.iter().find(|v| v.path == path) {
            let Some(b) = self.vecs.iter().find(|b| b.vec.path == vec.path) else { return Read::Err("unsupported") };
            let Some(data) = self.api.static_data(self.game_manager) else { return Read::Err("not_ready") };
            let obj = unsafe { read_ptr(data, b.component) } as *const u8;
            if obj.is_null() {
                return Read::Err("not_in_game");
            }
            let v = unsafe { [read_f32(obj, b.field), read_f32(obj, b.field + 4), read_f32(obj, b.field + 8)] };
            if v.iter().any(|x| !x.is_finite()) {
                return Read::Err("bad_value");
            }
            return Read::Value(json!({ "value": [round(v[0]), round(v[1]), round(v[2])] }));
        }
        let Some(need) = NEEDS.iter().find(|n| n.path == path) else { return Read::Err("unknown_path") };
        let Some(b) = self.bound.iter().find(|b| b.need.path == need.path) else { return Read::Err("unsupported") };
        let Some(data) = self.api.static_data(self.game_manager) else { return Read::Err("not_ready") };
        let obj = unsafe { read_ptr(data, b.component) } as *const u8;
        if obj.is_null() {
            return Read::Err("not_in_game");
        }
        let value = unsafe { read_f32(obj, b.value) };
        let max = unsafe { read_f32(obj, b.max) };
        if !value.is_finite() || !max.is_finite() {
            return Read::Err("bad_value");
        }
        Read::Value(json!({ "value": round(value), "max": round(max) }))
    }

    pub fn in_game(&self) -> bool {
        let Some(data) = self.api.static_data(self.game_manager) else { return false };
        let Some(b) = self.bound.first() else { return false };
        if unsafe { read_ptr(data, b.component) }.is_null() {
            return false;
        }
        match self.scene {
            Some(off) => {
                let s = unsafe { read_ptr(data, off) };
                !matches!(self.api.string(s).as_deref(), None | Some("") | Some("MainMenu") | Some("Boot") | Some("Empty"))
            }
            None => true,
        }
    }

    pub fn can_save(&self) -> bool {
        self.save_method.is_some()
    }

    pub fn save_now(&self) -> Result<(), String> {
        let method = self.save_method.ok_or("unsupported")?;
        if !self.in_game() {
            return Err("not_in_game".into());
        }
        let mut exc: Ptr = std::ptr::null_mut();
        unsafe { (self.api.runtime_invoke)(method, std::ptr::null_mut(), std::ptr::null_mut(), &mut exc) };
        if !exc.is_null() {
            return Err(format!("exception: {}", self.api.exception_text(exc)));
        }
        Ok(())
    }

    pub fn set_background(&self, on: bool) -> Result<(), String> {
        let method = self.background.ok_or("unsupported")?;
        let mut value: u8 = on as u8;
        let mut params: [Ptr; 1] = [&mut value as *mut u8 as Ptr];
        let mut exc: Ptr = std::ptr::null_mut();
        unsafe { (self.api.runtime_invoke)(method, std::ptr::null_mut(), params.as_mut_ptr(), &mut exc) };
        if !exc.is_null() {
            return Err(format!("exception: {}", self.api.exception_text(exc)));
        }
        Ok(())
    }

    pub fn can_add_items(&self) -> bool {
        self.player_manager.is_some() && self.add_item.is_some()
    }

    pub fn add_item_now(&self, name: &str, count: i32, condition: f32) -> Result<(), String> {
        let (Some(slot), Some(method)) = (self.player_manager, self.add_item) else { return Err("unsupported".into()) };
        let data = self.api.static_data(self.game_manager).ok_or("not_ready")?;
        let pm = unsafe { read_ptr(data, slot) };
        if pm.is_null() {
            return Err("not_in_game".into());
        }
        let cname = std::ffi::CString::new(name).map_err(|_| "bad_request")?;
        let s = unsafe { (self.api.string_new)(cname.as_ptr()) };
        let mut count = count;
        let mut condition = condition;
        let mut params: [Ptr; 3] = [s, &mut count as *mut i32 as Ptr, &mut condition as *mut f32 as Ptr];
        let mut exc: Ptr = std::ptr::null_mut();
        let ret = unsafe { (self.api.runtime_invoke)(method, pm, params.as_mut_ptr(), &mut exc) };
        if !exc.is_null() {
            return Err(format!("exception: {}", self.api.exception_text(exc)));
        }
        if ret.is_null() {
            return Err("unknown_item".into());
        }
        Ok(())
    }

    pub fn game_version(&self) -> Option<String> {
        let off = self.version?;
        let data = self.api.static_data(self.game_manager)?;
        let s = unsafe { read_ptr(data, off) };
        let v = self.api.string(s)?;
        let v = v.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        (!v.is_empty() && v != "<UNKNOWN>").then_some(v)
    }

    pub fn paths() -> Vec<&'static str> {
        let mut p: Vec<&'static str> = NEEDS.iter().map(|n| n.path).collect();
        p.extend(VECS.iter().map(|v| v.path));
        p.extend(SCALARS.iter().map(|v| v.path));
        p.push(SCENE_PATH);
        p
    }
}

fn bind(api: &Api, image: Ptr, gm: Ptr, need: &'static Need) -> Result<Bound, String> {
    let class = api.class(image, need.class).ok_or_else(|| format!("class {} not found", need.class))?;
    let component = api.field(gm, need.component, TYPE_CLASS, true)?;
    let value = api.field(class, need.value, TYPE_R4, false)?;
    let max = api.field(class, need.max, TYPE_R4, false)?;
    Ok(Bound { need, component, value, max })
}

fn bind_scalar(api: &Api, image: Ptr, gm: Ptr, sc: &'static Scalar) -> Result<BoundScalar, String> {
    let class = api.class(image, sc.class).ok_or_else(|| format!("class {} not found", sc.class))?;
    let component = api.field(gm, sc.component, TYPE_CLASS, true)?;
    let kind = match sc.kind {
        ScalarKind::Float => TYPE_R4,
        ScalarKind::Bool => TYPE_BOOL,
        ScalarKind::Enum(_) => TYPE_VALUETYPE,
    };
    let field = api.field(class, sc.field, kind, false)?;
    Ok(BoundScalar { scalar: sc, component, field })
}

fn bind_vec(api: &Api, image: Ptr, gm: Ptr, vec: &'static Vec3Field) -> Result<BoundVec, String> {
    let class = api.class(image, vec.class).ok_or_else(|| format!("class {} not found", vec.class))?;
    let component = api.field(gm, vec.component, TYPE_CLASS, true)?;
    let field = api.field(class, vec.field, TYPE_VALUETYPE, false)?;
    Ok(BoundVec { vec, component, field })
}

fn round(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 1000.0
}

pub fn pending() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("scene".into(), json!("pending"));
    for n in NEEDS {
        m.insert(n.key.into(), json!("pending"));
    }
    for v in VECS {
        m.insert(v.key.into(), json!("pending"));
    }
    for v in SCALARS {
        m.insert(v.key.into(), json!("pending"));
    }
    m.insert("save".into(), json!("pending"));
    m.insert("add_item".into(), json!("pending"));
    m
}
