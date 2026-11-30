//! Updates like NJ-Sort: GitHub's latest release; a newer `vX.Y.Z` tag means download `NJ-Wallpaper.exe`
//! to %TEMP% and run it, and its self-install (`install.rs`) replaces the running copy.
//! Plain HTTPS through the same urlmon calls as the online sources; nothing personal is sent.
use crate::settings::online;
use serde_json::Value;
use std::path::PathBuf;

const API: &str = "https://api.github.com/repos/NJ-Burrito/NJ-Wallpaper/releases/latest";
const ASSET_PREFIX: &str = "https://github.com/NJ-Burrito/NJ-Wallpaper/releases/download/";
const ASSET: &str = "NJ-Wallpaper.exe";

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome { NoReleases, UpToDate, Newer { tag: String, url: String }, Failed(String) }

/// What the user is told (also the `WM_UPDATE` payload).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code { NoReleases = 0, UpToDate = 1, Installing = 2, Failed = 3, Available = 4 }

impl Code {
    pub fn from_u8(n: usize) -> Code {
        match n { 0 => Code::NoReleases, 1 => Code::UpToDate, 2 => Code::Installing, 4 => Code::Available, _ => Code::Failed }
    }
    /// The i18n key of the message for this result.
    pub fn key(self) -> &'static str {
        match self { Code::NoReleases => "upd_none", Code::UpToDate => "upd_latest", Code::Installing => "upd_installing", Code::Failed => "upd_failed", Code::Available => "upd_available" }
    }
}

/// `v1.2.3` / `1.2.3` (a `-beta` or `+build` tail is ignored).
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let core = s.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut p = core.split('.').map(|x| x.parse::<u64>().ok());
    Some((p.next()??, p.next()??, p.next()??))
}

pub fn is_newer(tag: &str, current: &str) -> bool {
    matches!((parse_version(tag), parse_version(current)), (Some(a), Some(b)) if a > b)
}

/// Decide from the "latest release" JSON. Only the asset named exactly `NJ-Wallpaper.exe`, served from this repo's release URL, is accepted.
pub fn classify(v: &Value, current: &str) -> Outcome {
    let Some(tag) = v["tag_name"].as_str() else {
        return if v["message"].as_str() == Some("Not Found") { Outcome::NoReleases } else { Outcome::Failed("unexpected reply".into()) };
    };
    if !is_newer(tag, current) { return Outcome::UpToDate; }
    let url = v["assets"].as_array().into_iter().flatten()
        .find(|a| a["name"].as_str() == Some(ASSET))
        .and_then(|a| a["browser_download_url"].as_str()).filter(|u| u.starts_with(ASSET_PREFIX));
    match url {
        Some(u) => Outcome::Newer { tag: tag.to_string(), url: u.to_string() },
        None => Outcome::Failed(format!("{tag} has no {ASSET}")),
    }
}

/// urlmon reports an HTTP 404 as INET_E_OBJECT_NOT_FOUND (0x800C0006); no network is 0x800C0005 and stays an error.
fn is_not_found(err: &str) -> bool { err.to_uppercase().contains("0X800C0006") }

fn user_agent() {
    // URLMON_OPTION_USERAGENT: GitHub's API refuses a request with no User-Agent
    const UA: &[u8] = b"NJ-Wallpaper";
    unsafe { let _ = windows::Win32::System::Com::Urlmon::UrlMkSetSessionOption(0x1000_0001, Some(UA.as_ptr() as *const _), UA.len() as u32, 0); }
}

pub fn check() -> Outcome {
    user_agent();
    // the query only defeats the WinINet cache; GitHub ignores it
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    // shortcut: urlmon hides the HTTP status; a 404 (no release yet) shows up as its "not found" HRESULT, mapped in is_not_found
    match online::get_json(&format!("{API}?t={nanos}")) {
        Err(e) if is_not_found(&e) => Outcome::NoReleases,
        Err(e) => Outcome::Failed(e),
        Ok(v) => classify(&v, env!("CARGO_PKG_VERSION")),
    }
}

/// Download the release exe to %TEMP% and run it. A dev run (`NJW_DEV`) downloads but never runs it:
/// the exe would install itself over the real copy.
pub fn install(url: &str) -> Result<(), String> {
    if !url.starts_with(ASSET_PREFIX) { return Err("not a release URL".into()); }
    let dest = std::env::temp_dir().join("NJ-Wallpaper-update").join(ASSET);
    user_agent();
    online::download(url, &dest)?;
    let head = std::fs::read(&dest).map_err(|e| e.to_string())?;
    if head.len() < 100_000 || &head[..2] != b"MZ" { let _ = std::fs::remove_file(&dest); return Err("the download is not a program".into()); }
    if crate::install::dev() { crate::app::log(&format!("update: dev run, downloaded {} but not started", dest.display())); return Ok(()); }
    std::process::Command::new(&dest).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Check, and when `manual` also install a newer release (a silent check only reports it; the balloon click installs).
/// Runs on a worker thread; the tag is for the message.
pub fn run(manual: bool) -> (Code, String) {
    let out = check();
    crate::app::log(&format!("update check ({}): {out:?}", if manual { "manual" } else { "daily" }));
    match out {
        Outcome::Failed(_) => return (Code::Failed, String::new()),
        Outcome::NoReleases => { mark(); (Code::NoReleases, String::new()) }
        Outcome::UpToDate => { mark(); (Code::UpToDate, String::new()) }
        Outcome::Newer { tag, url } => {
            mark();
            if !manual { return (Code::Available, tag); }
            match install(&url) { Ok(()) => (Code::Installing, tag), Err(e) => { crate::app::log(&format!("update install: {e}")); (Code::Failed, tag) } }
        }
    }
}

// ---- once a day ----

fn stamp() -> PathBuf { crate::config::path().with_file_name("update-check.txt") }

fn today() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) }

pub fn due_on(last: Option<u64>, today: u64) -> bool { last != Some(today) }

/// True when no check has been recorded today. A failed check records nothing, so the next start tries again.
pub fn due() -> bool { due_on(std::fs::read_to_string(stamp()).ok().and_then(|s| s.trim().parse().ok()), today()) }

fn mark() { let _ = std::fs::write(stamp(), today().to_string()); }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Network: the real GitHub release. Run with NJW_DEV=1 so install() downloads and checks the exe but never starts it.
    #[test]
    #[ignore]
    fn live_release_check_and_download() {
        assert!(crate::install::dev(), "set NJW_DEV=1: without it install() would run the downloaded exe");
        let out = check();
        println!("check: {out:?}");
        assert!(matches!(out, Outcome::UpToDate | Outcome::Newer { .. }), "{out:?}");
        let url = format!("{ASSET_PREFIX}v{}/{ASSET}", env!("CARGO_PKG_VERSION"));
        install(&url).unwrap();
        let got = std::fs::metadata(std::env::temp_dir().join("NJ-Wallpaper-update").join(ASSET)).unwrap().len();
        println!("downloaded {url}: {got} bytes");
        assert!(got > 1_000_000);
    }

    /// Shape of GitHub's real "latest release" reply (NJ-Sort's, trimmed to what matters), with this repo's names.
    fn release(tag: &str, asset: &str, url: &str) -> Value {
        json!({"url": "https://api.github.com/repos/NJ-Burrito/NJ-Wallpaper/releases/1", "tag_name": tag, "name": format!("NJ-Wallpaper {tag}"),
               "draft": false, "prerelease": false, "published_at": "2026-11-29T09:02:16Z",
               "assets": [{"name": asset, "content_type": "application/x-msdownload", "size": 1310208, "browser_download_url": url}],
               "body": "- notes"})
    }
    const GOOD: &str = "https://github.com/NJ-Burrito/NJ-Wallpaper/releases/download/v1.1.1/NJ-Wallpaper.exe";

    #[test]
    fn versions_parse_and_compare() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_version("v2.0.0-beta.1"), Some((2, 0, 0)));
        assert_eq!(parse_version("v1.2"), None);
        assert_eq!(parse_version("latest"), None);
        assert!(is_newer("v0.1.1", "0.1.0") && is_newer("v0.2.0", "0.1.9") && is_newer("v1.0.0", "0.99.99"));
        assert!(is_newer("v0.10.0", "0.9.0"), "numbers, not text");
        assert!(!is_newer("v0.1.0", "0.1.0") && !is_newer("v0.0.9", "0.1.0") && !is_newer("garbage", "0.1.0"));
    }

    #[test]
    fn release_json_gives_the_asset_of_a_newer_tag() {
        assert_eq!(classify(&release("v1.1.1", ASSET, GOOD), "0.1.0"), Outcome::Newer { tag: "v1.1.1".into(), url: GOOD.into() });
        assert_eq!(classify(&release("v0.1.0", ASSET, GOOD), "0.1.0"), Outcome::UpToDate);
        assert_eq!(classify(&release("v0.0.5", ASSET, GOOD), "0.1.0"), Outcome::UpToDate);
    }

    #[test]
    fn only_the_exact_asset_from_this_repo_is_accepted() {
        let other_name = release("v1.1.1", "NJ-Sort.exe", GOOD);
        assert!(matches!(classify(&other_name, "0.1.0"), Outcome::Failed(_)));
        let other_host = release("v1.1.1", ASSET, "https://evil.example/NJ-Burrito/NJ-Wallpaper/releases/download/v1.1.1/NJ-Wallpaper.exe");
        assert!(matches!(classify(&other_host, "0.1.0"), Outcome::Failed(_)));
        let other_repo = release("v1.1.1", ASSET, "https://github.com/NJ-Burrito/NJ-Sort/releases/download/v1.1.1/NJ-Wallpaper.exe");
        assert!(matches!(classify(&other_repo, "0.1.0"), Outcome::Failed(_)));
        assert!(install("https://github.com/NJ-Burrito/NJ-Sort/releases/download/v1/NJ-Wallpaper.exe").is_err());
    }

    #[test]
    fn a_missing_repo_or_release_means_no_releases_not_an_error() {
        // what api.github.com answers while the repo has no release (HTTP 404)
        let nf = json!({"message": "Not Found", "documentation_url": "https://docs.github.com/rest/releases/releases#get-the-latest-release", "status": "404"});
        assert_eq!(classify(&nf, "0.1.0"), Outcome::NoReleases);
        assert!(matches!(classify(&json!({"message": "rate limit exceeded"}), "0.1.0"), Outcome::Failed(_)));
        assert!(is_not_found("The requested resource was not found (0x800C0006)"));
        assert!(!is_not_found("The server or proxy was not found (0x800C0005)") && !is_not_found("Access is denied. (0x80070005)"));
    }

    #[test]
    fn the_daily_check_runs_once_a_day() {
        assert!(due_on(None, 20_000) && due_on(Some(19_999), 20_000));
        assert!(!due_on(Some(20_000), 20_000));
    }

    #[test]
    fn code_round_trips_and_every_message_exists() {
        for c in [Code::NoReleases, Code::UpToDate, Code::Installing, Code::Failed, Code::Available] {
            assert_eq!(Code::from_u8(c as usize), c);
            for ar in [false, true] { assert!(!crate::settings::tr(c.key(), ar).is_empty(), "{c:?}"); }
        }
    }
}
