//! Read-only list of the video wallpapers the owner subscribed to in Wallpaper Engine (Steam app 431960).
//! Nothing here changes anything under Steam: files are only listed, and "Use" stores their path in place.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::System::Registry::*;

pub struct Item { pub id: String, pub title: String, pub file: PathBuf, pub preview: Option<PathBuf> }

#[derive(Default)]
pub struct Scan { pub steam: bool, pub items: Vec<Item>, pub skipped: usize }

fn reg_str(root: HKEY, sub: PCWSTR, name: PCWSTR) -> Option<String> {
    unsafe {
        let mut len = 0u32;
        if RegGetValueW(root, sub, name, RRF_RT_REG_SZ, None, None, Some(&mut len)).is_err() || len < 2 { return None; }
        let mut buf = vec![0u16; len as usize / 2 + 1];
        if RegGetValueW(root, sub, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut len)).is_err() { return None; }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

/// Steam's folder: HKCU SteamPath, else HKLM InstallPath. `NJW_STEAM` (dev builds only) points at a fixture tree.
fn steam_dir(dev: bool) -> Option<PathBuf> {
    if dev { if let Some(p) = std::env::var_os("NJW_STEAM") { return Some(PathBuf::from(p)); } }
    let s = reg_str(HKEY_CURRENT_USER, w!(r"Software\Valve\Steam"), w!("SteamPath"))
        .or_else(|| reg_str(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\WOW6432Node\Valve\Steam"), w!("InstallPath")))?;
    let p = PathBuf::from(s.replace('/', "\\"));
    p.is_dir().then_some(p)
}

/// The `"path"` entries of `libraryfolders.vdf` (backslashes are doubled in the file).
pub fn parse_libraries(vdf: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let mut q = line.split('"').skip(1).step_by(2); // sabotage-ok: text between quote pairs, not a test skip
        if let (Some(k), Some(v)) = (q.next(), q.next()) {
            if k.eq_ignore_ascii_case("path") && !v.is_empty() { out.push(PathBuf::from(v.replace(r"\\", r"\"))); }
        }
    }
    out
}

/// A bare file name inside the item's folder: no separators, no `..`.
fn local_file(dir: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains(['/', '\\', ':']) || name == ".." { return None; }
    let p = dir.join(name);
    p.is_file().then_some(p)
}

/// `Some(item)` for a video project whose file exists and plays here; `None` = skipped.
pub fn parse_project(json: &str, id: &str, dir: &Path) -> Option<Item> {
    let v: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    if !v["type"].as_str()?.eq_ignore_ascii_case("video") { return None; }
    let file = local_file(dir, v["file"].as_str()?)?;
    crate::media::kind(&file)?;
    let preview = v["preview"].as_str().and_then(|n| local_file(dir, n)).filter(|p| {
        matches!(p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp"))
    });
    let title = v["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(id).to_string();
    Some(Item { id: id.to_string(), title, file, preview })
}

/// Scan `<library>\steamapps\workshop\content\431960\<id>\project.json` in every library.
pub fn scan_libraries(libs: &[PathBuf]) -> Scan {
    let mut s = Scan { steam: true, ..Default::default() };
    let mut seen: Vec<String> = Vec::new();
    for lib in libs {
        let key = lib.to_string_lossy().to_lowercase();
        if seen.contains(&key) { continue; }
        seen.push(key);
        let root = lib.join(r"steamapps\workshop\content\431960");
        for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let dir = e.path();
            let id = e.file_name().to_string_lossy().into_owned();
            if !dir.is_dir() || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) { continue; }
            let Ok(text) = std::fs::read_to_string(dir.join("project.json")) else { continue };
            match parse_project(&text, &id, &dir) { Some(i) => s.items.push(i), None => s.skipped += 1 }
        }
    }
    s.items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    s
}

pub fn scan(dev: bool) -> Scan {
    let Some(steam) = steam_dir(dev) else { return Scan::default() };
    let mut libs = vec![steam.clone()];
    if let Ok(t) = std::fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")) { libs.extend(parse_libraries(&t)); }
    scan_libraries(&libs)
}

pub fn to_json(s: &Scan) -> Value {
    json!({"steam": s.steam, "skipped": s.skipped, "items": s.items.iter().map(|i| json!({
        "id": i.id, "title": i.title, "path": i.file, "preview": i.preview,
        "page": format!("https://steamcommunity.com/sharedfiles/filedetails/?id={}", i.id)})).collect::<Vec<_>>()})
}
