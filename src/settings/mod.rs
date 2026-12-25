//! `NJ-Wallpaper.exe /settings`: a short-lived WebView2 window. Every control writes `config.toml`
//! (the wallpaper process re-reads it every 500 ms); the only other things it does are thumbnails,
//! file copies and the online sources, all on background threads.
pub(crate) mod library;
pub(crate) mod online;
mod preview;
mod thumbs;
mod we;

use crate::config::{self, Config, Theme};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowExtWindows;
use tao::window::WindowBuilder;
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_SHOWNORMAL};
use wry::{DragDropEvent, WebContext, WebViewBuilder};

const I18N: &str = include_str!("ui/i18n.json");
const HTML: &str = include_str!("ui/index.html");
const CSS: &str = include_str!("ui/style.css");
const JS: &str = include_str!("ui/app.js");
const SIG: &str = include_str!("ui/nj-signature.js");
/// NJ Sans (SIL OFL), put into the page as a data URL so the window needs nothing installed.
const FONT: &[u8] = include_bytes!("../../assets/fonts/NJSans[wght].woff2");

/// Same lists as `media::kind` (a test keeps them in step).
const EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "tif", "tiff", "mp4", "webm", "mkv", "mov", "m4v", "wmv"];

enum Ev { Js(String), Exit, Theme(Option<bool>) }

type Proxy = EventLoopProxy<Ev>;

fn push(p: &Proxy, v: Value) { let _ = p.send_event(Ev::Js(format!("njw.recv({v})"))); }

/// UI string in one language from the embedded table.
pub fn tr(key: &str, ar: bool) -> String {
    serde_json::from_str::<Value>(I18N).ok()
        .and_then(|t| t[key][if ar { "ar" } else { "en" }].as_str().map(String::from)).unwrap_or_default()
}

// ---- config: read-modify-write, never over a file that does not parse ----

static CFG_LOCK: Mutex<()> = Mutex::new(());

fn load_strict() -> Option<Config> {
    let p = config::path();
    match std::fs::read_to_string(&p) {
        Ok(s) => toml::from_str(&s).ok(),
        Err(_) => if p.exists() { None } else { Some(Config::default()) },
    }
}

fn update(f: impl FnOnce(&mut Config)) -> Option<Config> {
    let _g = CFG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = load_strict()?;
    f(&mut c);
    config::save(&c).ok()?;
    Some(c)
}

/// Set `value` at `path` ("screens", "\\.\DISPLAY1", "file") in the config's JSON shape; the result must still be a valid Config.
fn set_path(c: &Config, path: &[String], value: Value) -> Option<Config> {
    let mut v = serde_json::to_value(c).ok()?;
    let mut cur = &mut v;
    for k in path { cur = cur.as_object_mut()?.entry(k.clone()).or_insert(json!({})); }
    *cur = value;
    serde_json::from_value(v).ok()
}

// ---- library ----

fn is_media(p: &Path) -> bool { crate::media::kind(p).is_some() }

/// Copy picked/dropped files into the library under a free name; returns how many.
fn copy_in(files: &[PathBuf], lib: &Path) -> usize {
    let _ = std::fs::create_dir_all(lib);
    let mut n = 0;
    for f in files {
        if !f.is_file() || !is_media(f) || f.parent() == Some(lib) { continue; }
        let (stem, ext) = (f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), f.extension().unwrap_or_default().to_string_lossy().into_owned());
        let mut dest = lib.join(f.file_name().unwrap_or_default());
        let mut i = 2;
        while dest.exists() { dest = lib.join(format!("{stem} ({i}).{ext}")); i += 1; }
        let part = dest.with_extension(format!("{ext}.part"));
        if std::fs::copy(f, &part).is_ok() && std::fs::rename(&part, &dest).is_ok() { n += 1 } else { let _ = std::fs::remove_file(&part); }
    }
    n
}

// ---- library commands from the page: files, folders, Recycle Bin ----

/// Seed of the Random sort: kept for the session so the grid does not reshuffle on every repaint.
static SEED: AtomicU64 = AtomicU64::new(0x4e4a_5741);
fn seed() -> u64 { SEED.load(Ordering::Relaxed) }
fn reshuffle() { SEED.store(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1), Ordering::Relaxed); }

fn paths_of(m: &Value) -> Vec<PathBuf> { m["paths"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(PathBuf::from)).collect() }

/// Stop videos that `pred` selects from playing (a playing video holds its file open): their screens go
/// blank in config.toml and the wallpaper process lets go within its 500 ms poll. Returns (screen, file) to restore.
fn release_videos(pred: impl Fn(&Path) -> bool) -> Vec<(String, PathBuf)> {
    let mut blanked = Vec::new();
    update(|c| for (id, s) in c.screens.iter_mut() {
        if let Some(f) = s.file.clone().filter(|f| crate::media::kind(f) == Some("video") && pred(f)) { s.file = None; blanked.push((id.clone(), f)); }
    });
    if !blanked.is_empty() { std::thread::sleep(std::time::Duration::from_millis(900)); }
    blanked
}

/// Point every screen at the new place of its file (`map` = None leaves it), and put back the screens `release_videos` blanked.
fn repoint(blanked: Vec<(String, PathBuf)>, map: &dyn Fn(&Path) -> Option<PathBuf>) {
    update(|c| {
        for (id, f) in blanked { c.screens.entry(id).or_default().file = Some(map(&f).unwrap_or(f)); }
        library::remap(c, map);
    });
}

type Op = std::result::Result<(usize, usize), &'static str>;

fn op_move(c: &Config, m: &Value) -> Op {
    let (paths, folder) = (paths_of(m), str_of(m, "folder"));
    if m["create"].as_bool() == Some(true) && !folder.is_empty() {
        match library::make_folder(&c.library, folder) { Ok(_) | Err("lib_err_exists") => {}, Err(e) => return Err(e) }
    }
    let blanked = release_videos(|f| paths.iter().any(|p| crate::install::same_path(p, f)));
    let (done, failed) = library::move_files(&c.library, &paths, folder);
    repoint(blanked, &|f| done.iter().find(|(a, _)| crate::install::same_path(a, f)).map(|(_, b)| b.clone()));
    if done.is_empty() && failed > 0 { Err("lib_err_move") } else { Ok((done.len(), failed)) }
}

fn op_rename(c: &Config, m: &Value) -> Op {
    let old = PathBuf::from(str_of(m, "path"));
    let blanked = release_videos(|f| crate::install::same_path(&old, f));
    let r = library::rename_file(&c.library, &old, str_of(m, "name"));
    let new = r.as_ref().ok().cloned();
    repoint(blanked, &|f| new.clone().filter(|_| crate::install::same_path(&old, f)));
    r.map(|_| (1, 0))
}

fn op_remove(c: &Config, m: &Value) -> Op {
    let all = paths_of(m);
    let paths = library::removable(&c.library, &all);
    let order: Vec<PathBuf> = library::list(&c.library, c.lib_sort, seed()).into_iter().map(|e| e.path).collect();
    // a screen showing a removed file moves on first; a video is let go before the file is touched
    let mut video = false;
    update(|c| for (_, s) in c.screens.iter_mut() {
        if let Some(f) = s.file.clone().filter(|f| paths.iter().any(|p| crate::install::same_path(p, f))) {
            video |= crate::media::kind(&f) == Some("video");
            s.file = library::fallback(&order, &paths, &f);
        }
    });
    if video { std::thread::sleep(std::time::Duration::from_millis(900)); }
    let ok = paths.iter().filter(|p| library::recycle_retry(p).is_ok()).count();
    if ok == 0 && !all.is_empty() { Err("lib_err_remove") } else { Ok((ok, all.len() - ok)) }
}

fn op_folder(c: &Config, m: &Value) -> Op {
    match str_of(m, "cmd") {
        "mkdir" => library::make_folder(&c.library, str_of(m, "name")).map(|_| (1, 0)),
        "rmdir" => library::remove_folder(&c.library, str_of(m, "name")).map(|_| (1, 0)),
        _ => {
            let (from, to) = (str_of(m, "from"), str_of(m, "to"));
            let (old, new) = (c.library.join(from), c.library.join(to));
            let blanked = release_videos(|f| f.parent().is_some_and(|d| crate::install::same_path(d, &old)));
            let r = library::rename_folder(&c.library, from, to);
            let moved = r.is_ok();
            repoint(blanked, &|f| (moved && f.parent().is_some_and(|d| crate::install::same_path(d, &old))).then(|| new.join(f.file_name().unwrap_or_default())));
            r.map(|_| (1, 0))
        }
    }
}

/// Run one library command off the UI thread, then tell the page what happened and send the fresh list.
fn lib_cmd(p: &Proxy, m: Value) {
    let p = p.clone();
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let cmd = str_of(&m, "cmd").to_string();
        let Some(c) = load_strict() else { return };
        let r = match cmd.as_str() { "move" => op_move(&c, &m), "rename" => op_rename(&c, &m), "remove" => op_remove(&c, &m), _ => op_folder(&c, &m) };
        let key = format!("lib_msg_{cmd}");
        push(&p, match r {
            Ok((n, failed)) => json!({"type": "libop", "ok": true, "key": key, "n": n, "failed": failed}),
            Err(e) => json!({"type": "libop", "ok": false, "key": e}),
        });
        if let Some(c) = load_strict() { push_cfg(&p, &c); }
    });
}

/// Show one library file in Explorer (only files inside the library).
fn reveal(c: &Config, path: &str) {
    use std::os::windows::process::CommandExt;
    let f = PathBuf::from(path);
    if library::in_library(&c.library, &f) && f.is_file() {
        let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", f.display())).spawn();
    }
}

// ---- state sent to the page ----

fn screens() -> Value {
    let mut m = crate::monitors::list();
    m.sort_by_key(|x| (!x.primary, x.id.clone()));
    Value::Array(m.iter().enumerate().map(|(i, x)| {
        let digits: String = x.id.chars().filter(|c| c.is_ascii_digit()).collect();
        json!({"id": x.id, "n": digits.parse::<usize>().unwrap_or(i + 1), "w": x.rect.right - x.rect.left, "h": x.rect.bottom - x.rect.top, "primary": x.primary})
    }).collect())
}

fn running() -> bool { unsafe { FindWindowW(crate::install::host_class(), None).is_ok() } }

fn state(cfg: &Config) -> Value {
    let (files, folders) = library::payload(cfg, seed());
    json!({"type": "init", "cfg": cfg, "screens": screens(), "autoAr": Config::default().lang.is_arabic(), "running": running(),
           "version": env!("CARGO_PKG_VERSION"), "files": files, "folders": folders})
}

fn push_cfg(p: &Proxy, c: &Config) {
    let (files, folders) = library::payload(c, seed());
    push(p, json!({"type": "cfg", "cfg": c, "files": files, "folders": folders}));
}

// ---- native dialogs (run on the window's thread, owned by it) ----

unsafe fn dialog(owner: HWND, folders: bool, ar: bool) -> Result<Vec<PathBuf>> {
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    let o = d.GetOptions()?;
    if folders { d.SetOptions(o | FOS_PICKFOLDERS)?; } else {
        d.SetOptions(o | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
        let spec = HSTRING::from(EXTS.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";"));
        let name = HSTRING::from(tr("dlg_media", ar));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }])?;
    }
    d.SetTitle(&HSTRING::from(tr(if folders { "dlg_folder" } else { "dlg_add" }, ar)))?;
    d.Show(owner)?;
    let res = d.GetResults()?;
    let mut out = Vec::new();
    for i in 0..res.GetCount()? {
        let name = res.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
        out.push(PathBuf::from(name.to_string()?));
        CoTaskMemFree(Some(name.0 as _));
    }
    Ok(out)
}

fn open_url(url: &str) {
    if !online::link_ok(url) { return; }
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL); }
}

// ---- commands from the page ----

/// `audio` is the pet preview's sound player: dropping it cuts the sound, so it stays here while the sound plays.
struct Ctx { proxy: Proxy, hwnd: HWND, thumbs: Mutex<mpsc::Sender<PathBuf>>, dev: bool, audio: Mutex<Option<crate::pet::sound::Audio>> }

fn str_of<'a>(m: &'a Value, k: &str) -> &'a str { m[k].as_str().unwrap_or("") }

fn handle(ctx: &Ctx, m: Value) {
    let p = &ctx.proxy;
    // the page sends {"cmd": ...}; {"type": "check_update"} is accepted too
    let cmd = if str_of(&m, "cmd").is_empty() { str_of(&m, "type") } else { str_of(&m, "cmd") };
    match cmd {
        "get" => if let Some(c) = load_strict() { let _ = std::fs::create_dir_all(&c.library); push(p, state(&c)); },
        "set" => {
            let path: Vec<String> = m["path"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            if path.is_empty() { return; }
            // a value that no longer fits the config shape is refused, the file stays as it was
            if path.len() == 2 && path[0] == "lib_sort" && path[1] == "key" && m["value"] == "Random" { reshuffle(); }
            let mut ok = false;
            let c = update(|c| if let Some(n) = set_path(c, &path, m["value"].clone()) { *c = n; ok = true; });
            if let (Some(c), true) = (c, ok) {
                // the native title bar follows the page's theme (None = follow Windows)
                if path[0] == "theme" { let _ = p.send_event(Ev::Theme(match c.theme { Theme::Auto => None, t => Some(t.is_light()) })); }
                push_cfg(p, &c);
            }
        }
        "petstate" => push(p, json!({"type": "petstate", "state": crate::pet_state::read()})),
        // the pet preview gallery: one animal's tiles and sounds, only while the pet page is open
        "petview" => if let Some(sp) = preview::species_of(str_of(&m, "species")) { preview::open(p, &format!("{sp:?}"), m["dpr"].as_f64().unwrap_or(1.0) as f32); },
        "petsound" => if let Some(sp) = preview::species_of(str_of(&m, "species")) {
            let vol = load_strict().map_or(60, |c| c.pet.volume);
            preview::play(&ctx.audio, sp, str_of(&m, "clip"), vol);
        },
        "petview_off" => { if let Ok(mut a) = ctx.audio.lock() { drop(a.take()); } }
        "thumb" => { let _ = ctx.thumbs.lock().map(|t| t.send(PathBuf::from(str_of(&m, "path")))); }
        "pickFolder" => {
            let ar = m["ar"].as_bool().unwrap_or(false);
            if let Ok(v) = unsafe { dialog(ctx.hwnd, true, ar) } {
                if let Some(f) = v.into_iter().next() { if let Some(c) = update(|c| c.library = f) { push_cfg(p, &c); } }
            }
        }
        "addFiles" => {
            let ar = m["ar"].as_bool().unwrap_or(false);
            if let Ok(v) = unsafe { dialog(ctx.hwnd, false, ar) } { add_files(p, v); }
        }
        "wh" => {
            let (p, q, page, at) = (p.clone(), str_of(&m, "q").to_string(), m["page"].as_u64().unwrap_or(1) as u32, str_of(&m, "atleast").to_string());
            std::thread::spawn(move || push(&p, reply("wh", online::wallhaven(&q, page, &at))));
        }
        "apod" => {
            let (p, at) = (p.clone(), str_of(&m, "atleast").to_string());
            std::thread::spawn(move || push(&p, reply("apod", online::apod(&at))));
        }
        "src" => {
            let (p, src, q, page, at, seq) = (p.clone(), str_of(&m, "source").to_string(), str_of(&m, "q").to_string(), m["page"].as_u64().unwrap_or(1) as u32, str_of(&m, "atleast").to_string(), m["seq"].clone());
            std::thread::spawn(move || {
                let mut r = reply("src", online::search(&src, &q, page, &at));
                r["source"] = json!(src);
                r["seq"] = seq;
                push(&p, r);
            });
        }
        "we" => {
            let (p, dev) = (p.clone(), ctx.dev);
            std::thread::spawn(move || push(&p, reply("we", Ok(we::to_json(&we::scan(dev))))));
        }
        "use" => {
            let (p, src, id, url, screen) = (p.clone(), str_of(&m, "source").to_string(), str_of(&m, "id").to_string(), str_of(&m, "url").to_string(), str_of(&m, "screen").to_string());
            // title, credit, licence and page go beside the picture as a small credit note
            let note: Vec<String> = ["title", "credit", "licence", "page"].iter().map(|k| str_of(&m, k).to_string()).collect();
            std::thread::spawn(move || {
                let r = use_online(&p, &src, &id, &url, &screen, &note);
                push(&p, json!({"type": "used", "source": src, "id": id, "ok": r.is_ok(), "error": r.err().unwrap_or_default()}));
            });
        }
        "addPaths" if ctx.dev => add_files(p, m["paths"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(PathBuf::from)).collect()),
        "ready" if ctx.dev => {
            if let Some(js) = std::env::var_os("NJW_TEST").and_then(|f| std::fs::read_to_string(f).ok()) { let _ = p.send_event(Ev::Js(js)); }
        }
        "move" | "rename" | "remove" | "mkdir" | "rmdir" | "mvdir" => lib_cmd(p, m),
        "reveal" => if let Some(c) = load_strict() { reveal(&c, str_of(&m, "path")); },
        "check_update" => {
            let (p, dev) = (p.clone(), ctx.dev);
            std::thread::spawn(move || {
                let (code, tag) = crate::update::run(true);
                let ar = load_strict().is_some_and(|c| c.lang.is_arabic());
                push(&p, json!({"type": "update", "code": code as u8, "text": tr(code.key(), ar).replace("{tag}", &tag)}));
                // the new copy replaces this one: leave the window to it
                if code == crate::update::Code::Installing && !dev { let _ = p.send_event(Ev::Exit); }
            });
        }
        "open" => open_url(str_of(&m, "url")),
        "quit" => { crate::install::stop_running(); let _ = p.send_event(Ev::Exit); }
        "close" => { let _ = p.send_event(Ev::Exit); }
        // test hooks, only with NJW_DEV
        "shot" if ctx.dev => { let _ = thumbs::shot_window(ctx.hwnd, Path::new(str_of(&m, "path"))); push(p, json!({"type": "shot"})); }
        "exit" if ctx.dev => { let _ = p.send_event(Ev::Exit); }
        _ => {}
    }
}

fn reply(kind: &str, r: std::result::Result<Value, String>) -> Value {
    match r { Ok(d) => json!({"type": kind, "ok": true, "data": d}), Err(e) => json!({"type": kind, "ok": false, "error": e}) }
}

fn add_files(p: &Proxy, files: Vec<PathBuf>) {
    let Some(c) = load_strict() else { return };
    let p = p.clone();
    std::thread::spawn(move || { copy_in(&files, &c.library); push_cfg(&p, &c); });
}

/// Download one online image into `<library>\Online` and make it the wallpaper of `screen`.
fn use_online(p: &Proxy, source: &str, id: &str, url: &str, screen: &str, note: &[String]) -> std::result::Result<(), String> {
    let c = load_strict().ok_or("config")?;
    let dest = online::target(source, id, url, &c.library).ok_or("not allowed")?;
    if !dest.is_file() { online::download(url, &dest)?; }
    online::write_credit(&dest, note);
    if !screen.is_empty() {
        let c = update(|c| { c.screens.entry(screen.to_string()).or_default().file = Some(dest.clone()); }).ok_or("config")?;
        push_cfg(p, &c);
    }
    Ok(())
}

/// A page part: the embedded text, or (debug builds only) the same file from `NJW_UI_DIR` so a dev run needs no rebuild.
fn part(name: &str, built: &'static str) -> String {
    #[cfg(debug_assertions)]
    if let Some(s) = std::env::var_os("NJW_UI_DIR").and_then(|d| std::fs::read_to_string(Path::new(&d).join(name)).ok()) { return s; }
    let _ = name;
    built.to_string()
}

/// `light` is the theme already resolved (Auto read from Windows), so the first paint has the right colours.
fn page(ar: bool, light: bool) -> String {
    part("index.html", HTML).replace("/*STYLE*/", &part("style.css", CSS)).replace("/*I18N*/", &part("i18n.json", I18N)).replace("/*APP*/", &part("app.js", JS)).replace("/*SIG*/", &part("nj-signature.js", SIG))
        .replace("{{FONT}}", &thumbs::base64(FONT))
        .replace("{{DIR}}", if ar { "rtl" } else { "ltr" }).replace("{{THEME}}", if light { "light" } else { "dark" })
}

/// Webview background before the page paints: the page's `--bg` in each theme (no dark flash in light mode).
fn bg_color(light: bool) -> (u8, u8, u8, u8) { if light { (233, 240, 238, 255) } else { (8, 22, 28, 255) } }

pub fn run() {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let dev = std::env::var_os("NJW_DEV").is_some();
    let cfg = load_strict().unwrap_or_default();
    let ev = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = ev.create_proxy();
    use tao::platform::windows::IconExtWindows;
    let light = cfg.theme.is_light();
    let window = match WindowBuilder::new().with_title("NJ-Wallpaper")
        .with_theme(match cfg.theme { Theme::Auto => None, t => Some(if t.is_light() { tao::window::Theme::Light } else { tao::window::Theme::Dark }) })
        .with_window_icon(tao::window::Icon::from_resource(1, None).ok())
        .with_inner_size(LogicalSize::new(cfg.window.w.max(720) as f64, cfg.window.h.max(520) as f64))
        .with_min_inner_size(LogicalSize::new(720.0, 520.0)).build(&ev) {
        Ok(w) => w, Err(e) => { crate::app::log(&format!("settings window: {e}")); return; }
    };
    let hwnd = HWND(window.hwnd() as _);

    // one worker for thumbnails: shell thumbnails of videos can be slow, the page never waits
    let (tx, rx) = mpsc::channel::<PathBuf>();
    let tp = proxy.clone();
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let dir = thumbs::cache_dir();
        while let Ok(f) = rx.recv() {
            let url = thumbs::data_url(&dir, &f);
            push(&tp, json!({"type": "thumb", "path": f, "url": url}));
        }
    });

    let ctx = Ctx { proxy: proxy.clone(), hwnd, thumbs: Mutex::new(tx), dev, audio: Mutex::new(None) };
    let dp = proxy.clone();
    let mut web = WebContext::new(Some(crate::install::dir().join("webview")));
    let webview = WebViewBuilder::new_with_web_context(&mut web)
        .with_html(page(cfg.lang.is_arabic(), light))
        .with_background_color(bg_color(light))
        .with_ipc_handler(move |req| { if let Ok(m) = serde_json::from_str::<Value>(req.body()) { handle(&ctx, m); } })
        .with_drag_drop_handler(move |e| { if let DragDropEvent::Drop { paths, .. } = e { add_files(&dp, paths); } true })
        .with_navigation_handler(|u| u.starts_with("data:") || u.starts_with("about:"))
        .build(&window);
    let webview = match webview {
        Ok(w) => w, Err(e) => { crate::app::log(&format!("settings webview: {e} (is WebView2 installed?)")); return; }
    };

    ev.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Ev::Js(s)) => { let _ = webview.evaluate_script(&s); }
            Event::UserEvent(Ev::Theme(t)) => window.set_theme(t.map(|l| if l { tao::window::Theme::Light } else { tao::window::Theme::Dark })),
            // the webview keeps its first size after maximize / DPI change unless told: the footer then floats mid-window
            Event::WindowEvent { event: WindowEvent::Resized(s), .. } => {
                let _ = webview.set_bounds(wry::Rect { position: wry::dpi::PhysicalPosition::new(0, 0).into(), size: wry::dpi::PhysicalSize::new(s.width, s.height).into() });
            }
            Event::UserEvent(Ev::Exit) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                let s = window.inner_size().to_logical::<f64>(window.scale_factor());
                let (w, h) = (s.width.round() as u32, s.height.round() as u32);
                if (w, h) != (cfg.window.w, cfg.window.h) && w >= 720 && h >= 520 { update(|c| c.window = config::WindowCfg { w, h }); }
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i18n_complete() {
        let t: Value = serde_json::from_str(I18N).expect("i18n.json is valid JSON");
        let o = t.as_object().unwrap();
        assert!(o.len() > 40);
        for (k, v) in o {
            for l in ["en", "ar"] {
                assert!(v[l].as_str().map(|s| !s.trim().is_empty()).unwrap_or(false), "i18n key {k} has no {l}");
            }
        }
    }

    /// Every key the page or Rust asks for exists (a typo would show an empty label).
    #[test]
    fn i18n_keys_used_exist() {
        let t: Value = serde_json::from_str(I18N).unwrap();
        let mut used: Vec<String> = Vec::new();
        for src in [HTML, JS, include_str!("mod.rs"), include_str!("../tray.rs"), include_str!("../update.rs")] {
            for pat in ["data-i=\"", "L(\"", "data-ip=\"", "tr(\""] {
                for part in src.split(pat).skip(1) { // sabotage-ok: skips the text before the first match, not a test
                    let k: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                    if !k.is_empty() && !k.ends_with('_') && part[k.len()..].starts_with('"') { used.push(k); }
                }
            }
        }
        assert!(used.len() > 30, "found only {} keys", used.len());
        for k in used { assert!(!t[&k].is_null(), "i18n key {k} is used but not defined"); }
    }

    /// The page carries its resolved theme, and the webview background is the page's own `--bg`.
    #[test]
    fn page_has_theme_and_matching_background() {
        assert!(page(false, true).contains("data-theme=\"light\"") && page(true, false).contains("data-theme=\"dark\""));
        assert!(!page(false, true).contains("{{"), "a placeholder was left in the page");
        for (light, hex) in [(true, "#E9F0EE"), (false, "#08161C")] {
            let (r, g, b, a) = bg_color(light);
            assert_eq!(format!("#{r:02X}{g:02X}{b:02X}"), hex);
            assert_eq!(a, 255);
            let css = CSS.split(if light { ":root[data-theme=\"light\"]" } else { "[data-theme=\"dark\"]" }).nth(1).unwrap();
            let head: String = css.chars().take(400).collect(); // the block's own first lines
            assert!(head.contains(&format!("--bg:        {hex};")), "--bg of the {} theme is not {hex}", if light { "light" } else { "dark" });
        }
    }

    /// The Wallpaper Engine import only lists and reads: its source must hold no write, move, delete or copy call.
    #[test]
    fn we_module_has_no_writes() {
        let src = include_str!("we.rs");
        for b in ["fs::write", "fs::remove", "fs::rename", "fs::create", "fs::copy", "File::create", "OpenOptions", "RegSet", "RegDelete",
            "RegCreate", "SHFileOperation", "IFileOperation", "MoveFile", "DeleteFile", "CopyFile", "set_len", "set_permissions"] {
            assert!(!src.contains(b), "src/settings/we.rs contains `{b}`: the import must not change anything");
        }
    }

    #[test]
    fn we_parses_libraries_and_projects() {
        let vdf = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"431960"		"123"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;
        assert_eq!(we::parse_libraries(vdf), [PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]);

        let lib = std::env::temp_dir().join(format!("njw-we-{}", std::process::id()));
        let item = |id: &str, json: &str, files: &[&str]| {
            let d = lib.join(r"steamapps\workshop\content\431960").join(id);
            std::fs::create_dir_all(&d).unwrap();
            for f in files { std::fs::write(d.join(f), b"x").unwrap(); }
            std::fs::write(d.join("project.json"), json).unwrap();
        };
        item("111", "\u{feff}{\"title\":\"Rain\",\"type\":\"Video\",\"file\":\"rain.mp4\",\"preview\":\"preview.gif\"}", &["rain.mp4", "preview.gif"]);
        item("222", r#"{"title":"Scene","type":"scene","file":"scene.pkg"}"#, &["scene.pkg"]);
        item("333", r#"{"title":"Gone","type":"video","file":"gone.mp4"}"#, &[]);
        item("444", r#"{"title":"Odd","type":"video","file":"..\\x.mp4"}"#, &[]);
        let s = we::scan_libraries(&[lib.clone(), lib.clone()]);
        assert_eq!(s.items.len(), 1);
        assert_eq!(s.skipped, 3);
        let i = &s.items[0];
        assert_eq!((i.id.as_str(), i.title.as_str()), ("111", "Rain"));
        assert!(i.file.ends_with("rain.mp4") && i.preview.as_ref().unwrap().ends_with("preview.gif"));
        assert_eq!(we::to_json(&s)["items"][0]["page"], "https://steamcommunity.com/sharedfiles/filedetails/?id=111");
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn dialog_extensions_match_media() {
        for e in EXTS { assert!(crate::media::kind(Path::new(&format!("a.{e}"))).is_some(), "{e}"); }
    }

    #[test]
    fn set_path_edits_and_refuses_bad_values() {
        let c = Config::default();
        let n = set_path(&c, &["quality".into()], json!("High")).unwrap();
        assert_eq!(n.quality, config::Quality::High);
        let n = set_path(&c, &["screens".into(), r"\\.\DISPLAY2".into(), "file".into()], json!(r"C:\w\a.jpg")).unwrap();
        assert_eq!(n.screens[r"\\.\DISPLAY2"].file.as_deref(), Some(Path::new(r"C:\w\a.jpg")));
        assert_eq!(set_path(&c, &["pet".into(), "kind".into()], json!("Penguin")).unwrap().pet.kind, config::PetKind::Penguin);
        assert!(set_path(&c, &["quality".into()], json!("Ultra")).is_none());
        assert!(set_path(&c, &["pet".into(), "kind".into()], json!("Dragon")).is_none());
        // the pet sliders send numbers; a string, a negative or an overflowing number is refused
        let pet = |k: &str, v: serde_json::Value| set_path(&c, &["pet".into(), k.into()], v);
        assert_eq!(pet("size", json!(130)).unwrap().pet.size, 130);
        assert_eq!(pet("volume", json!(0)).unwrap().pet.volume, 0);
        assert_eq!(pet("count", json!(3)).unwrap().pet.count, 3);
        assert_eq!(pet("eat", json!("Often")).unwrap().pet.eat, config::Freq::Often);
        assert!(pet("sound", json!(false)).is_some_and(|n| !n.pet.sound));
        assert!(pet("size", json!("big")).is_none() && pet("size", json!(-5)).is_none() && pet("volume", json!(300)).is_none());
        assert!(pet("talk", json!("Never")).is_none());
        // round 3: walk over icons, tools and mischief; the mischief slider is 0-100, anything else is refused
        assert!(pet("over_icons", json!(false)).is_some_and(|n| !n.pet.over_icons));
        assert!(pet("tools", json!(false)).is_some_and(|n| !n.pet.tools), "the \"back to normal\" button sets this");
        assert_eq!(pet("mischief", json!(80)).unwrap().pet.mischief, 80);
        assert!(pet("mischief", json!(300)).is_none() && pet("mischief", json!(-1)).is_none() && pet("tools", json!("yes")).is_none());
    }

    #[test]
    fn library_lists_media_and_copy_in_never_overwrites() {
        let d = std::env::temp_dir().join(format!("njw-lib-{}", std::process::id()));
        let (lib, src) = (d.join("lib"), d.join("src"));
        std::fs::create_dir_all(lib.join("Online")).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(lib.join("b.jpg"), b"x").unwrap();
        std::fs::write(lib.join("notes.txt"), b"x").unwrap();
        std::fs::write(lib.join("Online").join("a.png"), b"x").unwrap();
        std::fs::write(lib.join("Online").join("c.png.part"), b"x").unwrap();
        let names: Vec<String> = library::list(&lib, config::LibSort::default(), 0).iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, ["a.png", "b.jpg"]);
        std::fs::write(src.join("b.jpg"), b"new").unwrap();
        std::fs::write(src.join("clip.mp4"), b"v").unwrap();
        std::fs::write(src.join("x.exe"), b"v").unwrap();
        assert_eq!(copy_in(&[src.join("b.jpg"), src.join("clip.mp4"), src.join("x.exe")], &lib), 2);
        assert_eq!(std::fs::read(lib.join("b.jpg")).unwrap(), b"x");
        assert_eq!(std::fs::read(lib.join("b (2).jpg")).unwrap(), b"new");
        assert!(lib.join("clip.mp4").is_file() && !lib.join("x.exe").exists());
    }
}
