use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub const DLL: &str = "winhttp.dll";
pub const GAME_EXE: &str = "tld.exe";
const LOG: &str = "whiteout-bridge.log";
const MARKER: &[u8] = b"WHITEOUT-BRIDGE-VERSION:";
const OLD_MARKER: &[u8] = b"loaded whiteout-bridge";
const RESOURCE: &str = "bridge/winhttp.dll";
const TMP_SUFFIX: &str = ".whiteout-tmp";
const OTHER_LOADERS: [&str; 2] = ["version.dll", "dobby.dll"];

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstallStatus {
    pub supported: bool,
    pub reason: Option<String>,
    pub game_dir: Option<String>,
    pub found_by: Option<String>,
    pub tried: Vec<String>,
    pub state: String,
    pub installed_version: Option<String>,
    pub bundled_version: Option<String>,
    pub other_loader: Option<String>,
    pub game_running: bool,
}

#[derive(Debug, PartialEq)]
pub enum Kind {
    Missing,
    Current,
    Ours(Option<String>),
    Foreign,
}

pub fn marker_version(bytes: &[u8]) -> Option<String> {
    let at = bytes.windows(MARKER.len()).position(|w| w == MARKER)? + MARKER.len();
    let rest = &bytes[at..bytes.len().min(at + 32)];
    let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
    let v = std::str::from_utf8(&rest[..end]).ok()?.trim();
    (!v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')).then(|| v.to_string())
}

pub fn is_ours(bytes: &[u8]) -> bool {
    marker_version(bytes).is_some() || bytes.windows(OLD_MARKER.len()).any(|w| w == OLD_MARKER)
}

pub fn classify(installed: Option<&[u8]>, bundled: &[u8]) -> Kind {
    match installed {
        None => Kind::Missing,
        Some(b) if b == bundled => Kind::Current,
        Some(b) if is_ours(b) => Kind::Ours(marker_version(b)),
        Some(_) => Kind::Foreign,
    }
}

pub fn parse_installdir(acf: &str) -> Option<String> {
    acf.lines().find_map(|line| {
        let parts: Vec<&str> = line.split('"').filter(|s| !s.trim().is_empty()).collect();
        (parts.len() >= 2 && parts[0].eq_ignore_ascii_case("installdir")).then(|| parts[1].to_string())
    })
}

pub fn is_game_dir(dir: &Path) -> bool {
    dir.join(GAME_EXE).is_file()
}

fn steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        for key in ["HKCU\\Software\\Valve\\Steam", "HKLM\\SOFTWARE\\WOW6432Node\\Valve\\Steam"] {
            for value in ["SteamPath", "InstallPath"] {
                let out = std::process::Command::new("reg")
                    .args(["query", key, "/v", value])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
                if let Ok(out) = out {
                    let text = String::from_utf8_lossy(&out.stdout);
                    if let Some(p) = text.lines().find_map(|l| l.split("REG_SZ").nth(1)).map(str::trim) {
                        if !p.is_empty() {
                            roots.push(PathBuf::from(p.replace('/', "\\")));
                        }
                    }
                }
            }
        }
        for p in ["C:\\Program Files (x86)\\Steam", "C:\\Program Files\\Steam"] {
            roots.push(PathBuf::from(p));
        }
    }
    let mut seen: Vec<String> = Vec::new();
    roots.retain(|r| {
        let k = r.to_string_lossy().to_lowercase();
        if seen.contains(&k) {
            false
        } else {
            seen.push(k);
            true
        }
    });
    roots
}

pub fn game_candidates(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut libs: Vec<PathBuf> = Vec::new();
    for root in roots {
        libs.push(root.clone());
        for vdf in [root.join("steamapps").join("libraryfolders.vdf"), root.join("config").join("libraryfolders.vdf")] {
            if let Ok(text) = fs::read_to_string(&vdf) {
                libs.extend(crate::steam_library_paths(&text).into_iter().map(|p| PathBuf::from(p.to_string_lossy().replace("\\\\", "\\"))));
            }
        }
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for lib in libs {
        let apps = lib.join("steamapps");
        let manifest = apps.join(format!("appmanifest_{}.acf", crate::TLD_STEAM_APP_ID));
        if let Some(dir) = fs::read_to_string(&manifest).ok().and_then(|t| parse_installdir(&t)) {
            out.push(apps.join("common").join(dir));
        }
        out.push(apps.join("common").join("TheLongDark"));
    }
    let mut seen: Vec<String> = Vec::new();
    out.retain(|p| {
        let k = p.to_string_lossy().to_lowercase();
        if seen.contains(&k) {
            false
        } else {
            seen.push(k);
            true
        }
    });
    out
}

fn bundled_path(app: &AppHandle) -> Option<PathBuf> {
    let p = app.path().resolve(RESOURCE, tauri::path::BaseDirectory::Resource).ok()?;
    p.is_file().then_some(p)
}

fn running() -> bool {
    crate::game_process_name(None).is_some()
}

pub fn status_for(dir: Option<&Path>, found_by: Option<&str>, tried: Vec<String>, bundled: Option<&[u8]>, game_running: bool) -> InstallStatus {
    let mut st = InstallStatus {
        supported: cfg!(windows) && bundled.is_some(),
        reason: if !cfg!(windows) { Some("windows_only".into()) } else if bundled.is_none() { Some("not_bundled".into()) } else { None },
        game_dir: dir.map(|d| d.to_string_lossy().to_string()),
        found_by: found_by.map(String::from),
        tried,
        state: "no_game".into(),
        installed_version: None,
        bundled_version: bundled.and_then(marker_version),
        other_loader: None,
        game_running,
    };
    let (Some(dir), Some(bundled)) = (dir, bundled) else { return st };
    st.other_loader = OTHER_LOADERS.iter().find(|n| dir.join(n).is_file()).map(|n| n.to_string());
    let installed = fs::read(dir.join(DLL)).ok();
    st.state = match classify(installed.as_deref(), bundled) {
        Kind::Missing => "not_installed".into(),
        Kind::Current => {
            st.installed_version = st.bundled_version.clone();
            "installed".into()
        }
        Kind::Ours(v) => {
            st.installed_version = Some(v.unwrap_or_else(|| "older".into()));
            "outdated".into()
        }
        Kind::Foreign => "foreign".into(),
    };
    st
}

fn locate(dir: Option<String>) -> (Option<PathBuf>, Option<&'static str>, Vec<String>) {
    if let Some(d) = dir.map(PathBuf::from).filter(|d| !d.as_os_str().is_empty()) {
        let tried = vec![d.to_string_lossy().to_string()];
        return if is_game_dir(&d) { (Some(d), Some("custom"), tried) } else { (None, None, tried) };
    }
    let candidates = game_candidates(&steam_roots());
    let tried = candidates.iter().map(|p| p.to_string_lossy().to_string()).collect();
    match candidates.into_iter().find(|p| is_game_dir(p)) {
        Some(d) => (Some(d), Some("steam"), tried),
        None => (None, None, tried),
    }
}

fn status(app: &AppHandle, dir: Option<String>) -> InstallStatus {
    let (game, by, tried) = locate(dir);
    let bundled = bundled_path(app).and_then(|p| fs::read(p).ok());
    status_for(game.as_deref(), by, tried, bundled.as_deref(), running())
}

fn io(e: std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => format!("permission: {e}"),
        _ => format!("io: {e}"),
    }
}

#[tauri::command(async)]
pub fn live_install_status(app: AppHandle, dir: Option<String>) -> InstallStatus {
    status(&app, dir)
}

#[tauri::command(async)]
pub fn live_install(app: AppHandle, dir: Option<String>) -> Result<InstallStatus, String> {
    let st = status(&app, dir.clone());
    if !st.supported {
        return Err(st.reason.unwrap_or_else(|| "unsupported".into()));
    }
    let game = st.game_dir.clone().map(PathBuf::from).ok_or("no_game")?;
    if st.state == "foreign" {
        return Err("foreign".into());
    }
    if st.state == "installed" {
        return Ok(st);
    }
    if st.game_running {
        return Err("game_running".into());
    }
    let bytes = fs::read(bundled_path(&app).ok_or("not_bundled")?).map_err(io)?;
    let target = game.join(DLL);
    let tmp = game.join(format!("{DLL}{TMP_SUFFIX}"));
    fs::write(&tmp, &bytes).map_err(io)?;
    if let Err(e) = fs::rename(&tmp, &target) {
        let _ = fs::remove_file(&tmp);
        return Err(io(e));
    }
    let after = status(&app, dir);
    if after.state != "installed" {
        return Err("verify_failed".into());
    }
    Ok(after)
}

#[tauri::command(async)]
pub fn live_uninstall(app: AppHandle, dir: Option<String>) -> Result<InstallStatus, String> {
    let st = status(&app, dir.clone());
    let game = st.game_dir.clone().map(PathBuf::from).ok_or("no_game")?;
    match st.state.as_str() {
        "not_installed" => return Ok(st),
        "foreign" => return Err("foreign".into()),
        _ => {}
    }
    if st.game_running {
        return Err("game_running".into());
    }
    let target = game.join(DLL);
    let bytes = fs::read(&target).map_err(io)?;
    if !is_ours(&bytes) {
        return Err("foreign".into());
    }
    fs::remove_file(&target).map_err(io)?;
    let _ = fs::remove_file(game.join(LOG));
    Ok(status(&app, dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dll(version: &str) -> Vec<u8> {
        let mut b = b"MZ....code....".to_vec();
        b.extend_from_slice(MARKER);
        b.extend_from_slice(version.as_bytes());
        b.push(0);
        b.extend_from_slice(b"....more");
        b
    }

    #[test]
    fn reads_the_version_marker() {
        assert_eq!(marker_version(&dll("0.2.2")).as_deref(), Some("0.2.2"));
        assert_eq!(marker_version(b"no marker here"), None);
    }

    #[test]
    fn old_bridges_without_a_marker_are_still_ours() {
        let old = b"xx loaded whiteout-bridge 0.2.1 pid".to_vec();
        assert!(is_ours(&old));
        assert_eq!(classify(Some(&old), &dll("0.2.2")), Kind::Ours(None));
    }

    #[test]
    fn classifies_installed_files() {
        let bundled = dll("0.2.2");
        assert_eq!(classify(None, &bundled), Kind::Missing);
        assert_eq!(classify(Some(&bundled), &bundled), Kind::Current);
        assert_eq!(classify(Some(&dll("0.2.1")), &bundled), Kind::Ours(Some("0.2.1".into())));
        assert_eq!(classify(Some(b"MelonLoader proxy"), &bundled), Kind::Foreign);
    }

    #[test]
    fn parses_the_steam_install_dir() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"305620\"\n\t\"installdir\"\t\t\"TheLongDark\"\n}\n";
        assert_eq!(parse_installdir(acf).as_deref(), Some("TheLongDark"));
        assert_eq!(parse_installdir("\"AppState\" {}"), None);
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("whiteout-installer-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_the_game_through_the_steam_manifest() {
        let root = temp("steam");
        let lib = root.join("lib2");
        fs::create_dir_all(root.join("steamapps")).unwrap();
        fs::write(
            root.join("steamapps").join("libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", lib.to_string_lossy().replace('\\', "\\\\")),
        )
        .unwrap();
        let apps = lib.join("steamapps");
        fs::create_dir_all(apps.join("common").join("TLD Custom")).unwrap();
        fs::write(apps.join("appmanifest_305620.acf"), "\"AppState\"\n{\n\t\"installdir\"\t\t\"TLD Custom\"\n}\n").unwrap();
        fs::write(apps.join("common").join("TLD Custom").join(GAME_EXE), b"exe").unwrap();
        let found = game_candidates(&[root.clone()]).into_iter().find(|p| is_game_dir(p));
        assert_eq!(found, Some(apps.join("common").join("TLD Custom")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn status_reports_conflicts_and_other_loaders() {
        let dir = temp("status");
        fs::write(dir.join(GAME_EXE), b"exe").unwrap();
        let bundled = dll("0.2.2");
        let st = status_for(Some(&dir), Some("steam"), vec![], Some(&bundled), false);
        assert_eq!(st.state, "not_installed");
        assert_eq!(st.bundled_version.as_deref(), Some("0.2.2"));
        fs::write(dir.join(DLL), b"someone else's proxy").unwrap();
        fs::write(dir.join("version.dll"), b"x").unwrap();
        let st = status_for(Some(&dir), Some("steam"), vec![], Some(&bundled), false);
        assert_eq!(st.state, "foreign");
        assert_eq!(st.other_loader.as_deref(), Some("version.dll"));
        fs::write(dir.join(DLL), dll("0.2.1")).unwrap();
        let st = status_for(Some(&dir), Some("steam"), vec![], Some(&bundled), true);
        assert_eq!(st.state, "outdated");
        assert_eq!(st.installed_version.as_deref(), Some("0.2.1"));
        assert!(st.game_running);
        fs::write(dir.join(DLL), &bundled).unwrap();
        assert_eq!(status_for(Some(&dir), None, vec![], Some(&bundled), false).state, "installed");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_bundled_dll_means_unsupported() {
        let st = status_for(None, None, vec![], None, false);
        assert!(!st.supported);
        assert_eq!(st.state, "no_game");
    }
}
