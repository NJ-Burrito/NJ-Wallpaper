//! Online sources: Wallhaven (still, SFW) and NASA APOD (still). Plain HTTPS through the Windows
//! URL moniker (no extra crate); every URL is checked against a fixed host list before it is used.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;

const WH_FULL: &str = "https://w.wallhaven.cc/";
const WH_THUMB: &str = "https://th.wallhaven.cc/";
const WH_PAGE: &str = "https://wallhaven.cc/";
const APOD_IMG: &str = "https://apod.nasa.gov/";

/// Download `url` to `dest` through a `.part` file; a failure leaves nothing behind.
pub fn download(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(d) = dest.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = std::fs::remove_file(&part);
    let r = unsafe { URLDownloadToFileW(None, &HSTRING::from(url), &HSTRING::from(part.as_os_str()), 0, None) };
    let ok = r.is_ok() && std::fs::metadata(&part).map(|m| m.len() > 0).unwrap_or(false);
    if ok && std::fs::rename(&part, dest).is_ok() { return Ok(()); }
    let _ = std::fs::remove_file(&part);
    Err(match r { Err(e) => format!("{e}"), Ok(_) => "empty download".into() })
}

pub fn get_json(url: &str) -> Result<Value, String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("njw-{}-{nanos}.json", std::process::id()));
    download(url, &tmp)?;
    let v = std::fs::read_to_string(&tmp).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()));
    let _ = std::fs::remove_file(&tmp);
    v
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn wallhaven_url(q: &str, page: u32, atleast: &str) -> String {
    let mut u = format!("https://wallhaven.cc/api/v1/search?purity=100&categories=111&page={}", page.max(1));
    if q.trim().is_empty() { u += "&sorting=toplist&topRange=1M"; } else { u += &format!("&sorting=relevance&q={}", enc(q.trim())); }
    let wxh = atleast.len() < 12 && atleast.contains('x') && atleast.bytes().all(|b| b.is_ascii_digit() || b == b'x');
    if wxh { u += &format!("&atleast={atleast}"); }
    u
}

/// Keep only what the page needs, and only from the allowed hosts (the page never sees other URLs).
pub fn wallhaven_items(v: &Value) -> Value {
    let items: Vec<Value> = v["data"].as_array().map(|a| a.iter().filter_map(|i| {
        let (id, full, thumb, page) = (i["id"].as_str()?, i["path"].as_str()?, i["thumbs"]["large"].as_str()?, i["url"].as_str()?);
        (full.starts_with(WH_FULL) && thumb.starts_with(WH_THUMB) && page.starts_with(WH_PAGE) && safe_name(id)).then(|| {
            json!({"id": id, "full": full, "thumb": thumb, "page": page, "res": i["resolution"].as_str().unwrap_or("")})
        })
    }).collect()).unwrap_or_default();
    json!({"items": items, "page": v["meta"]["current_page"].as_u64().unwrap_or(1), "last": v["meta"]["last_page"].as_u64().unwrap_or(1)})
}

pub fn wallhaven(q: &str, page: u32, atleast: &str) -> Result<Value, String> {
    get_json(&wallhaven_url(q, page, atleast)).map(|v| wallhaven_items(&v))
}

/// Only `media_type == image` with no `copyright` field (NASA public domain).
pub fn apod_items(v: &Value) -> Value {
    let items: Vec<Value> = v.as_array().map(|a| a.iter().filter_map(|i| {
        if i["media_type"].as_str() != Some("image") || !i["copyright"].is_null() { return None; }
        let url = i["url"].as_str()?;
        let full = i["hdurl"].as_str().unwrap_or(url);
        let date = i["date"].as_str()?;
        (url.starts_with(APOD_IMG) && full.starts_with(APOD_IMG) && safe_name(date) && date.len() == 10).then(|| {
            json!({"id": date, "thumb": url, "full": full, "title": i["title"].as_str().unwrap_or(""),
                   "page": format!("https://apod.nasa.gov/apod/ap{}.html", &date.replace('-', "")[2..])})
        })
    }).collect()).unwrap_or_default();
    json!({"items": items})
}

pub fn apod(key: &str) -> Result<Value, String> {
    let key = if safe_name(key) { key } else { "DEMO_KEY" };
    get_json(&format!("https://api.nasa.gov/planetary/apod?count=12&api_key={key}")).map(|v| apod_items(&v))
}

pub fn safe_name(s: &str) -> bool { !s.is_empty() && s.len() < 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }

/// Where a fetched image goes: `<library>\Online\<source>-<id>.<ext>`; None when the URL is not allowed.
pub fn target(source: &str, id: &str, url: &str, library: &Path) -> Option<PathBuf> {
    let ok = match source { "wallhaven" => url.starts_with(WH_FULL), "nasa" => url.starts_with(APOD_IMG), _ => false };
    let ext = url.rsplit('.').next()?.to_ascii_lowercase();
    (ok && safe_name(id) && matches!(ext.as_str(), "jpg" | "jpeg" | "png")).then(|| library.join("Online").join(format!("{source}-{id}.{ext}")))
}

/// Links the page may open in the default browser.
pub fn link_ok(url: &str) -> bool {
    const HOSTS: &[&str] = &["wallhaven.cc", "nasa.gov", "steamcommunity.com", "moewalls.com", "motionbgs.com",
        "mixkit.co", "pixabay.com", "coverr.co", "pexels.com"];
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.contains('@') && HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallhaven_query_is_sfw_and_encoded() {
        let u = wallhaven_url("blue & red", 2, "1920x1200");
        assert!(u.contains("purity=100") && u.contains("page=2") && u.contains("q=blue%20%26%20red") && u.contains("atleast=1920x1200"));
        assert!(wallhaven_url("", 1, "").contains("sorting=toplist"));
        assert!(!wallhaven_url("", 1, "1920x1200&purity=111").contains("atleast"));
    }

    #[test]
    fn wallhaven_keeps_only_allowed_hosts() {
        let v = json!({"data":[
            {"id":"abc123","url":"https://wallhaven.cc/w/abc123","path":"https://w.wallhaven.cc/full/ab/wallhaven-abc123.jpg","resolution":"3840x2160","thumbs":{"large":"https://th.wallhaven.cc/lg/ab/abc123.jpg"}},
            {"id":"evil","url":"https://wallhaven.cc/w/evil","path":"https://evil.example/x.jpg","resolution":"1x1","thumbs":{"large":"https://th.wallhaven.cc/lg/x.jpg"}}],
            "meta":{"current_page":1,"last_page":9}});
        let r = wallhaven_items(&v);
        assert_eq!(r["items"].as_array().unwrap().len(), 1);
        assert_eq!(r["last"], 9);
    }

    #[test]
    fn apod_drops_video_and_copyrighted() {
        let v = json!([
            {"date":"2026-11-01","media_type":"image","url":"https://apod.nasa.gov/apod/image/a.jpg","hdurl":"https://apod.nasa.gov/apod/image/a_big.jpg","title":"A"},
            {"date":"2026-11-02","media_type":"image","url":"https://apod.nasa.gov/apod/image/b.jpg","copyright":"Someone"},
            {"date":"2026-11-03","media_type":"video","url":"https://www.youtube.com/embed/x"}]);
        let r = apod_items(&v);
        let a = r["items"].as_array().unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0]["full"], "https://apod.nasa.gov/apod/image/a_big.jpg");
        assert_eq!(a[0]["page"], "https://apod.nasa.gov/apod/ap261101.html");
    }

    #[test]
    fn targets_and_links_are_restricted() {
        let lib = Path::new(r"C:\w");
        assert_eq!(target("wallhaven", "abc", "https://w.wallhaven.cc/full/ab/wallhaven-abc.jpg", lib), Some(PathBuf::from(r"C:\w\Online\wallhaven-abc.jpg")));
        assert!(target("wallhaven", "abc", "https://evil.example/a.jpg", lib).is_none());
        assert!(target("wallhaven", "../x", "https://w.wallhaven.cc/a.jpg", lib).is_none());
        assert!(target("nasa", "2026-11-01", "https://apod.nasa.gov/a.exe", lib).is_none());
        assert!(link_ok("https://steamcommunity.com/app/431960/workshop/") && link_ok("https://www.pexels.com/videos/"));
        assert!(!link_ok("https://pexels.com.evil.example/") && !link_ok("http://pexels.com") && !link_ok("https://x@pexels.com"));
    }

    /// Needs the network: `cargo test live -- --ignored`.
    #[test]
    #[ignore]
    fn live_wallhaven() {
        let w = wallhaven("", 1, "1920x1080").expect("wallhaven");
        assert!(!w["items"].as_array().unwrap().is_empty());
        let t = std::env::temp_dir().join("njw-live-thumb.jpg");
        download(w["items"][0]["thumb"].as_str().unwrap(), &t).expect("thumb");
        assert!(std::fs::metadata(&t).unwrap().len() > 1000);
        let _ = std::fs::remove_file(&t);
        let nope = std::env::temp_dir().join("njw-nope.jpg");
        assert!(download("https://w.wallhaven.cc/full/zz/nope.jpg", &nope).is_err());
        assert!(!nope.exists() && !std::env::temp_dir().join("njw-nope.jpg.part").exists());
    }
}
