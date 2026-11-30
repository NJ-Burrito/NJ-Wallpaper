//! The library folder as the settings window manages it: listing with sort, one level of real
//! subfolders, renames and moves that never overwrite, and removal through the Recycle Bin.
//! Every path that arrives from the page is checked here (`in_library`); the page is never the guard.
use crate::config::{Config, LibSort, SortKey};
use crate::install::same_path;
use serde_json::{json, Value};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::UI::Shell::*;

pub struct Entry { pub path: PathBuf, pub name: String, pub folder: String, pub kind: &'static str, pub size: u64, pub modified: u64, pub added: u64 }

fn secs(t: std::io::Result<SystemTime>) -> u64 { t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0) }

/// Media files in the library folder and in its subfolders one level down.
pub fn scan(lib: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut one = |dir: &Path, folder: &str| {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(kind) = crate::media::kind(&p) else { continue };
            let Ok(m) = e.metadata() else { continue };
            if !m.is_file() { continue; }
            let modified = secs(m.modified());
            let added = match secs(m.created()) { 0 => modified, c => c };
            out.push(Entry { name: e.file_name().to_string_lossy().into_owned(), path: p, folder: folder.to_string(), kind, size: m.len(), modified, added });
        }
    };
    one(lib, "");
    for (name, _) in folders(lib) { one(&lib.join(&name), &name); }
    out
}

/// Real subfolders of the library with their media counts, by name.
pub fn folders(lib: &Path) -> Vec<(String, usize)> {
    let mut v: Vec<(String, usize)> = std::fs::read_dir(lib).into_iter().flatten().flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let n = std::fs::read_dir(e.path()).into_iter().flatten().flatten().filter(|f| crate::media::kind(&f.path()).is_some()).count();
            (e.file_name().to_string_lossy().into_owned(), n)
        })
        .filter(|(n, _)| !n.starts_with('.') && !n.starts_with('$'))
        .collect();
    v.sort_by_key(|(n, _)| n.to_lowercase());
    v
}

/// Order the list. Random is a fixed shuffle for `seed`, so the grid does not reshuffle on every repaint.
pub fn sort(v: &mut [Entry], s: LibSort, seed: u64) {
    let name = |e: &Entry| e.name.to_lowercase();
    match s.key {
        SortKey::Name => v.sort_by_key(name),
        SortKey::Added => v.sort_by_key(|e| (e.added, name(e))),
        SortKey::Modified => v.sort_by_key(|e| (e.modified, name(e))),
        SortKey::Size => v.sort_by_key(|e| (e.size, name(e))),
        SortKey::Type => v.sort_by_key(|e| (e.kind, name(e))),
        SortKey::Random => v.sort_by_key(|e| { let mut h = std::collections::hash_map::DefaultHasher::new(); (e.path.to_string_lossy().to_lowercase(), seed).hash(&mut h); h.finish() }),
    }
    if s.desc && s.key != SortKey::Random { v.reverse(); }
}

pub fn list(lib: &Path, s: LibSort, seed: u64) -> Vec<Entry> { let mut v = scan(lib); sort(&mut v, s, seed); v }

/// What the page gets: the files in order (with the data to sort and filter by) and the folders.
pub fn payload(c: &Config, seed: u64) -> (Value, Value) {
    let files = list(&c.library, c.lib_sort, seed).into_iter().map(|e| json!({
        "path": e.path, "name": e.name, "kind": e.kind, "folder": e.folder, "online": e.folder == "Online",
        "size": e.size, "modified": e.modified, "added": e.added })).collect();
    let folders = folders(&c.library).into_iter().map(|(name, n)| json!({"name": name, "n": n})).collect();
    (Value::Array(files), Value::Array(folders))
}

// ---- names and paths ----

/// A file or folder name the user typed: one path component Windows accepts.
pub fn valid_name(n: &str) -> bool {
    let t = n.trim();
    if t.is_empty() || t.chars().count() > 100 || t != n || n.ends_with('.') || n == "." || n == ".." { return false; }
    if n.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) { return false; }
    let stem = n.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| ('1'..='9').contains(&c)));
    !reserved
}

/// `p` is a file directly in the library folder or in one of its subfolders; no `..`, no other place.
pub fn in_library(lib: &Path, p: &Path) -> bool {
    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) { return false; }
    let Some(dir) = p.parent() else { return false };
    same_path(dir, lib) || dir.parent().is_some_and(|d| same_path(d, lib))
}

/// `dir` is the library folder itself or a direct subfolder of it.
fn folder_ok(lib: &Path, dir: &Path) -> bool { same_path(dir, lib) || (dir.parent().is_some_and(|d| same_path(d, lib)) && dir.is_dir()) }

/// `stem.ext`, or `stem (2).ext`, `stem (3).ext` … until the name is free in `dir`.
pub fn free_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let make = |s: String| if ext.is_empty() { dir.join(s) } else { dir.join(format!("{s}.{ext}")) };
    let mut dest = make(stem.to_string());
    let mut i = 2;
    while dest.exists() { dest = make(format!("{stem} ({i})")); i += 1; }
    dest
}

fn stem_ext(p: &Path) -> (String, String) {
    (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().unwrap_or_default().to_string_lossy().into_owned())
}

/// Rename retried while a playing video still holds the file (sharing violation); anything else fails at once.
fn rename_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = Ok(());
    for _ in 0..16 {
        last = std::fs::rename(from, to);
        match &last { Err(e) if matches!(e.raw_os_error(), Some(32) | Some(33)) => std::thread::sleep(Duration::from_millis(150)), _ => break }
    }
    last
}

// ---- operations; each returns what changed so the caller can repoint the config ----

/// Move files into `folder` ("" = the library folder). A name taken there gets a free one; nothing is overwritten.
pub fn move_files(lib: &Path, files: &[PathBuf], folder: &str) -> (Vec<(PathBuf, PathBuf)>, usize) {
    let dir = if folder.is_empty() { lib.to_path_buf() } else if valid_name(folder) { lib.join(folder) } else { return (vec![], files.len()) };
    if !folder_ok(lib, &dir) { return (vec![], files.len()); }
    let (mut done, mut failed) = (vec![], 0);
    for f in files {
        if !in_library(lib, f) || !f.is_file() || crate::media::kind(f).is_none() { failed += 1; continue; }
        if f.parent().is_some_and(|d| same_path(d, &dir)) { continue; }
        let (stem, ext) = stem_ext(f);
        // shortcut: free_name then rename is not atomic; fine for one person's own folder.
        let dest = free_name(&dir, &stem, &ext);
        match rename_retry(f, &dest) { Ok(()) => done.push((f.clone(), dest)), Err(_) => failed += 1 }
    }
    (done, failed)
}

/// Give a file a new name (the extension stays). A name that exists is refused, never replaced.
pub fn rename_file(lib: &Path, f: &Path, stem: &str) -> Result<PathBuf, &'static str> {
    if !in_library(lib, f) || !f.is_file() || crate::media::kind(f).is_none() { return Err("lib_err_path"); }
    if !valid_name(stem) { return Err("lib_err_name"); }
    let (_, ext) = stem_ext(f);
    let dest = f.with_file_name(if ext.is_empty() { stem.to_string() } else { format!("{stem}.{ext}") });
    if dest.exists() && !same_path(&dest, f) { return Err("lib_err_exists"); }
    rename_retry(f, &dest).map(|_| dest).map_err(|_| "lib_err_busy")
}

pub fn make_folder(lib: &Path, name: &str) -> Result<PathBuf, &'static str> {
    if !valid_name(name) { return Err("lib_err_name"); }
    let d = lib.join(name);
    if d.exists() { return Err("lib_err_exists"); }
    std::fs::create_dir_all(&d).map(|_| d).map_err(|_| "lib_err_busy")
}

pub fn rename_folder(lib: &Path, from: &str, to: &str) -> Result<(PathBuf, PathBuf), &'static str> {
    if !valid_name(from) || !valid_name(to) { return Err("lib_err_name"); }
    let (a, b) = (lib.join(from), lib.join(to));
    if !a.is_dir() { return Err("lib_err_path"); }
    if b.exists() && !same_path(&a, &b) { return Err("lib_err_exists"); }
    rename_retry(&a, &b).map(|_| (a, b)).map_err(|_| "lib_err_busy")
}

/// Only an empty folder goes; a folder with anything in it is refused.
pub fn remove_folder(lib: &Path, name: &str) -> Result<(), &'static str> {
    if !valid_name(name) { return Err("lib_err_name"); }
    let d = lib.join(name);
    if !d.is_dir() { return Err("lib_err_path"); }
    std::fs::remove_dir(&d).map_err(|_| "lib_err_not_empty")
}

/// The paths from the page that may be removed: library media files that exist, nothing else.
pub fn removable(lib: &Path, paths: &[PathBuf]) -> Vec<PathBuf> {
    paths.iter().filter(|p| in_library(lib, p) && p.is_file() && crate::media::kind(p).is_some()).cloned().collect()
}

/// Send one file to the Recycle Bin (never a permanent delete). WANTNUKEWARNING makes Windows ask
/// instead of silently destroying a file the bin cannot hold.
pub fn recycle(p: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    // SHFileOperation deletes for good (no bin) when the path is not fully qualified
    if !p.is_absolute() { return Err("not an absolute path".into()); }
    let mut from: Vec<u16> = p.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE, pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 { return Err(format!("0x{r:x}")); }
    if op.fAnyOperationsAborted.as_bool() { return Err("aborted".into()); }
    Ok(())
}

/// Recycle with a short retry (a playing video may still hold the file for a moment after the config changed).
pub fn recycle_retry(p: &Path) -> Result<(), String> {
    let mut last = Ok(());
    for i in 0..10 {
        last = recycle(p);
        if last.is_ok() || !p.exists() { return Ok(()); }
        if last.as_ref().is_err_and(|e| e == "aborted") || i == 9 { break; }
        std::thread::sleep(Duration::from_millis(200));
    }
    last
}

// ---- keeping config.toml pointing at files that moved or went ----

/// Repoint every screen whose file `f` maps to a new path (also screens of unplugged monitors).
pub fn remap(c: &mut Config, f: impl Fn(&Path) -> Option<PathBuf>) {
    for s in c.screens.values_mut() { if let Some(n) = s.file.as_deref().and_then(&f) { s.file = Some(n); } }
}

/// Where a screen goes when its file is removed: the next file in the list that stays, else the one before it, else nothing.
pub fn fallback(order: &[PathBuf], removed: &[PathBuf], cur: &Path) -> Option<PathBuf> {
    let gone = |p: &PathBuf| removed.iter().any(|r| same_path(r, p));
    let i = order.iter().position(|p| same_path(p, cur))?;
    order[i + 1..].iter().find(|p| !gone(p)).or_else(|| order[..i].iter().rev().find(|p| !gone(p))).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ScreenCfg;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("njw-libtest-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn entry(name: &str, kind: &'static str, size: u64, modified: u64, added: u64) -> Entry {
        Entry { path: PathBuf::from(format!(r"C:\lib\{name}")), name: name.into(), folder: String::new(), kind, size, modified, added }
    }
    fn names(v: &[Entry]) -> Vec<&str> { v.iter().map(|e| e.name.as_str()).collect() }

    #[test]
    fn sort_orders() {
        let mut v = vec![entry("b.mp4", "video", 50, 3, 1), entry("A.jpg", "still", 900, 1, 3), entry("c.png", "still", 10, 2, 2)];
        let s = |key, desc| LibSort { key, desc };
        sort(&mut v, s(SortKey::Name, false), 0);
        assert_eq!(names(&v), ["A.jpg", "b.mp4", "c.png"]);
        sort(&mut v, s(SortKey::Name, true), 0);
        assert_eq!(names(&v), ["c.png", "b.mp4", "A.jpg"]);
        sort(&mut v, s(SortKey::Size, false), 0);
        assert_eq!(names(&v), ["c.png", "b.mp4", "A.jpg"]);
        sort(&mut v, s(SortKey::Added, true), 0);
        assert_eq!(names(&v), ["A.jpg", "c.png", "b.mp4"]);
        sort(&mut v, s(SortKey::Modified, false), 0);
        assert_eq!(names(&v), ["A.jpg", "c.png", "b.mp4"]);
        sort(&mut v, s(SortKey::Type, false), 0);
        assert_eq!(names(&v), ["A.jpg", "c.png", "b.mp4"]);
        sort(&mut v, s(SortKey::Type, true), 0);
        assert_eq!(names(&v), ["b.mp4", "c.png", "A.jpg"]);
    }

    #[test]
    fn random_is_stable_for_a_seed_and_changes_with_it() {
        let make = || (0..40).map(|i| entry(&format!("f{i}.jpg"), "still", 1, 1, 1)).collect::<Vec<_>>();
        let r = LibSort { key: SortKey::Random, desc: false };
        let (mut a, mut b, mut c) = (make(), make(), make());
        sort(&mut a, r, 7);
        sort(&mut b, r, 7);
        sort(&mut c, r, 8);
        assert_eq!(names(&a), names(&b));
        assert_ne!(names(&a), names(&c));
        assert_ne!(names(&a), names(&make()), "a shuffle that leaves the order alone is not one");
    }

    #[test]
    fn folders_and_listing() {
        let lib = tmp("list");
        std::fs::create_dir_all(lib.join("Cars")).unwrap();
        std::fs::create_dir_all(lib.join("Empty")).unwrap();
        std::fs::create_dir_all(lib.join(".hidden")).unwrap();
        std::fs::create_dir_all(lib.join("Cars").join("deep")).unwrap();
        std::fs::write(lib.join("a.jpg"), b"x").unwrap();
        std::fs::write(lib.join("Cars").join("z.mp4"), b"xx").unwrap();
        std::fs::write(lib.join("Cars").join("n.txt"), b"x").unwrap();
        std::fs::write(lib.join("Cars").join("deep").join("lost.jpg"), b"x").unwrap();
        assert_eq!(folders(&lib), [("Cars".to_string(), 1), ("Empty".to_string(), 0)]);
        let v = list(&lib, LibSort::default(), 0);
        assert_eq!(names(&v), ["a.jpg", "z.mp4"]);
        assert_eq!((v[0].folder.as_str(), v[1].folder.as_str(), v[1].kind, v[1].size), ("", "Cars", "video", 2));
        assert!(v[0].added > 0 && v[0].modified > 0);
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn move_never_overwrites_and_stays_inside() {
        let d = tmp("move");
        let lib = d.join("lib");
        std::fs::create_dir_all(lib.join("Cars")).unwrap();
        std::fs::write(lib.join("a.jpg"), b"root").unwrap();
        std::fs::write(lib.join("Cars").join("a.jpg"), b"cars").unwrap();
        let outside = d.join("out.jpg");
        std::fs::write(&outside, b"o").unwrap();
        let (done, failed) = move_files(&lib, &[lib.join("a.jpg"), outside.clone()], "Cars");
        assert_eq!(failed, 1, "a file outside the library is refused");
        assert_eq!(done, [(lib.join("a.jpg"), lib.join("Cars").join("a (2).jpg"))]);
        assert_eq!(std::fs::read(lib.join("Cars").join("a.jpg")).unwrap(), b"cars");
        assert_eq!(std::fs::read(lib.join("Cars").join("a (2).jpg")).unwrap(), b"root");
        assert!(outside.is_file());
        // back to the root; a file already there is a no-op, a missing folder or a bad name fails
        let (done, _) = move_files(&lib, &[lib.join("Cars").join("a.jpg")], "");
        assert_eq!(done[0].1, lib.join("a.jpg"));
        assert_eq!(move_files(&lib, &[lib.join("a.jpg")], "").0.len(), 0);
        assert_eq!(move_files(&lib, &[lib.join("a.jpg")], "Nope").1, 1);
        assert_eq!(move_files(&lib, &[lib.join("a.jpg")], "..").1, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn paths_must_be_inside_the_library() {
        let lib = Path::new(r"C:\w\lib");
        assert!(in_library(lib, Path::new(r"C:\w\lib\a.jpg")) && in_library(lib, Path::new(r"C:\W\LIB\Sub\a.jpg")));
        assert!(!in_library(lib, Path::new(r"C:\w\lib\a\b\c.jpg")));
        assert!(!in_library(lib, Path::new(r"C:\w\other\a.jpg")));
        assert!(!in_library(lib, Path::new(r"C:\w\lib\..\x.jpg")));
        assert!(!in_library(lib, Path::new(r"C:\w\lib\Sub\..\..\x\a.jpg")));
        assert!(!in_library(lib, Path::new(r"C:\w\lib2\a.jpg")));
    }

    #[test]
    fn only_library_media_can_be_removed() {
        let d = tmp("rm");
        let lib = d.join("lib");
        std::fs::create_dir_all(lib.join("Sub").join("deep")).unwrap();
        for f in [lib.join("a.jpg"), lib.join("Sub").join("b.mp4"), lib.join("Sub").join("deep").join("c.jpg"), lib.join("notes.txt"), d.join("outside.jpg")] { std::fs::write(f, b"x").unwrap(); }
        let ask = [lib.join("a.jpg"), lib.join("Sub").join("b.mp4"), lib.join("Sub").join("deep").join("c.jpg"), lib.join("notes.txt"), d.join("outside.jpg"),
            lib.join("..").join("outside.jpg"), lib.join("missing.jpg"), lib.join("Sub")];
        assert_eq!(removable(&lib, &ask), [lib.join("a.jpg"), lib.join("Sub").join("b.mp4")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn names_are_checked() {
        for ok in ["Cars", "my pics", "a.b", "نادر"] { assert!(valid_name(ok), "{ok}"); }
        for bad in ["", " ", " x", "x ", "x.", ".", "..", "a/b", "a\\b", "a:b", "a?", "CON", "nul.txt", "COM3", "LPT9", "a\"b", &"x".repeat(101)] { assert!(!valid_name(bad), "{bad:?}"); }
    }

    #[test]
    fn rename_keeps_extension_and_refuses_taken_names() {
        let lib = tmp("ren");
        std::fs::write(lib.join("a.jpg"), b"a").unwrap();
        std::fs::write(lib.join("b.jpg"), b"b").unwrap();
        assert_eq!(rename_file(&lib, &lib.join("a.jpg"), "sea").unwrap(), lib.join("sea.jpg"));
        assert_eq!(rename_file(&lib, &lib.join("sea.jpg"), "b"), Err("lib_err_exists"));
        assert_eq!(rename_file(&lib, &lib.join("sea.jpg"), "a/b"), Err("lib_err_name"));
        assert_eq!(rename_file(&lib, &lib.join("sea.jpg"), "SEA").unwrap(), lib.join("SEA.jpg"));
        assert_eq!(std::fs::read(lib.join("b.jpg")).unwrap(), b"b");
        assert_eq!(rename_file(&lib, &std::env::temp_dir().join("x.jpg"), "q"), Err("lib_err_path"));
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn folder_create_rename_delete_empty() {
        let lib = tmp("fold");
        make_folder(&lib, "Cars").unwrap();
        assert_eq!(make_folder(&lib, "cars"), Err("lib_err_exists"));
        assert_eq!(make_folder(&lib, "a\\b"), Err("lib_err_name"));
        make_folder(&lib, "Other").unwrap();
        assert_eq!(rename_folder(&lib, "Cars", "Other"), Err("lib_err_exists"));
        rename_folder(&lib, "Cars", "Vehicles").unwrap();
        std::fs::write(lib.join("Vehicles").join("a.jpg"), b"x").unwrap();
        assert_eq!(remove_folder(&lib, "Vehicles"), Err("lib_err_not_empty"));
        assert!(lib.join("Vehicles").join("a.jpg").is_file());
        remove_folder(&lib, "Other").unwrap();
        assert!(!lib.join("Other").exists());
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn recycle_sends_the_file_to_the_bin() {
        let lib = tmp("bin");
        let f = lib.join(format!("njw-recycle-test-{}.jpg", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        let count = || unsafe {
            let mut i = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
            SHQueryRecycleBinW(windows::core::PCWSTR::null(), &mut i).unwrap();
            i.i64NumItems
        };
        let before = count();
        recycle(&f).unwrap();
        assert!(!f.exists(), "the file is gone from the folder");
        assert!(count() > before, "and it is in the Recycle Bin (a permanent delete would not add an item)");
        assert!(recycle_retry(&f).is_ok(), "a file that is already gone is not an error");
        // a relative path would be deleted for good by the shell: it is refused before anything happens
        std::fs::write(lib.join("rel.jpg"), b"x").unwrap();
        let old = std::env::current_dir().unwrap();
        std::env::set_current_dir(&lib).unwrap();
        let r = recycle(Path::new("rel.jpg"));
        std::env::set_current_dir(old).unwrap();
        assert!(r.is_err() && lib.join("rel.jpg").is_file());
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn config_follows_moves_and_removals() {
        let mut c = Config::default();
        let s = |f: &str| ScreenCfg { file: Some(PathBuf::from(f)), ..Default::default() };
        c.screens.insert("A".into(), s(r"C:\lib\a.mp4"));
        c.screens.insert("B".into(), s(r"C:\lib\b.jpg"));
        c.screens.insert("C".into(), ScreenCfg::default());
        remap(&mut c, |p| same_path(p, Path::new(r"C:\LIB\A.mp4")).then(|| PathBuf::from(r"C:\lib\Cars\a.mp4")));
        assert_eq!(c.screens["A"].file.as_deref(), Some(Path::new(r"C:\lib\Cars\a.mp4")));
        assert_eq!(c.screens["B"].file.as_deref(), Some(Path::new(r"C:\lib\b.jpg")));

        let order: Vec<PathBuf> = ["a", "b", "c", "d"].iter().map(|n| PathBuf::from(format!(r"C:\lib\{n}.jpg"))).collect();
        let p = |n: &str| PathBuf::from(format!(r"C:\lib\{n}.jpg"));
        assert_eq!(fallback(&order, &[p("b")], &p("b")), Some(p("c")));
        assert_eq!(fallback(&order, &[p("b"), p("c")], &p("b")), Some(p("d")));
        assert_eq!(fallback(&order, &[p("c"), p("d")], &p("c")), Some(p("b")));
        assert_eq!(fallback(&order, &order, &p("a")), None);
        assert_eq!(fallback(&order, &[p("zz")], &p("zz")), None);
    }
}
