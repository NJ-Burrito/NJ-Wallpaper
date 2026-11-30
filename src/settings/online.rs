//! Online sources, still pictures only (never generated): Wallhaven, NASA picture of the day (the APOD
//! feed), Wikimedia Commons featured pictures, the NASA Image Library and the Cleveland Museum of Art
//! open access (CC0). Plain HTTPS through the Windows URL moniker (no extra crate), every request on a
//! worker thread with a time-out, every URL checked against a fixed host list before it is used.
//! Nothing here carries a key: the sources chosen need none.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;

const WH_FULL: &str = "https://w.wallhaven.cc/";
const WH_THUMB: &str = "https://th.wallhaven.cc/";
const WH_PAGE: &str = "https://wallhaven.cc/";
const APOD_FEED: &str = "https://science.nasa.gov/feed/apod-basic/";

/// Hosts an image may come from, per source (checked on search results and again before a download).
const IMG_HOSTS: &[(&str, &[&str])] = &[
    ("wallhaven", &[WH_FULL]),
    ("nasa", &["https://assets.science.nasa.gov/"]),
    ("nasalib", &["https://images-assets.nasa.gov/"]),
    ("wikimedia", &["https://upload.wikimedia.org/"]),
    ("cleveland", &["https://openaccess-cdn.clevelandart.org/"]),
];
const WM_THUMB: &[&str] = &["https://upload.wikimedia.org/", "https://thumb.wikimedia.org/"];

const JSON_SECS: u64 = 25;
const FILE_SECS: u64 = 120;
/// A picture bigger than this is not offered (a wallpaper never needs it).
const MAX_BYTES: u64 = 60_000_000;
const PER_PAGE: u32 = 12;
const BIG_PAGE: u32 = 24;

fn host_ok(url: &str, hosts: &[&str]) -> bool { hosts.iter().any(|h| url.starts_with(h)) }
fn img_ok(source: &str, url: &str) -> bool { IMG_HOSTS.iter().any(|(s, h)| *s == source && host_ok(url, h)) }

// ---- network: a worker thread per request, the caller waits at most `secs` ----

/// Download `url` to `dest` through a `.part` file; a failure or a time-out leaves nothing behind.
pub fn download(url: &str, dest: &Path) -> Result<(), String> { fetch(url, dest, FILE_SECS) }

fn fetch(url: &str, dest: &Path, secs: u64) -> Result<(), String> {
    if let Some(d) = dest.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = std::fs::remove_file(&part);
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let (u, pp) = (url.to_string(), part.clone());
    std::thread::spawn(move || {
        let r = unsafe { URLDownloadToFileW(None, &HSTRING::from(u.as_str()), &HSTRING::from(pp.as_os_str()), 0, None) };
        let full = std::fs::metadata(&pp).map(|m| m.len() > 0).unwrap_or(false);
        let res = match r { Err(e) => Err(failure(&e.to_string(), e.code().0 as u32)), Ok(_) if !full => Err("refused".into()), Ok(_) => Ok(()) };
        // after a failure, or when the caller already gave up (time-out), the part file is nobody's
        let failed = res.is_err();
        if tx.send(res).is_err() || failed { let _ = std::fs::remove_file(&pp); }
    });
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(Ok(())) if std::fs::rename(&part, dest).is_ok() => Ok(()),
        Ok(Ok(())) => { let _ = std::fs::remove_file(&part); Err("could not save".into()) }
        Ok(Err(e)) => Err(e),
        Err(mpsc::RecvTimeoutError::Timeout) => Err("timeout".into()),
        Err(_) => Err("download stopped".into()),
    }
}

/// What the page shows: `refused` (the site answered with an error status), `timeout`, or `net: …`.
/// The URL moniker reports every HTTP error (404, 429, 503) as 0x800C0008 and cannot say which.
fn failure(text: &str, code: u32) -> String {
    if code == 0x800C_0008 { "refused".into() } else { format!("net: {text}") }
}

fn get_text(url: &str, secs: u64) -> Result<String, String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("njw-{}-{nanos}.tmp", std::process::id()));
    let r = fetch(url, &tmp, secs).and_then(|_| std::fs::read_to_string(&tmp).map_err(|e| e.to_string()));
    let _ = std::fs::remove_file(&tmp);
    r
}

pub fn get_json(url: &str) -> Result<Value, String> {
    get_text(url, JSON_SECS).and_then(|s| serde_json::from_str(&s).map_err(|e| format!("bad data: {e}")))
}

// ---- small helpers ----

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn unescape(s: &str) -> String {
    s.replace("&#038;", "&").replace("&#039;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&amp;", "&")
}

/// Text of an HTML snippet: tags dropped, entities decoded, white space collapsed, at most 120 characters.
fn plain(s: &str) -> String {
    let s = s.replace("<br>", " ").replace("<br/>", " ").replace("<br />", " ");
    let (mut out, mut tag) = (String::new(), false);
    for c in s.chars() { match c { '<' => tag = true, '>' => tag = false, _ if !tag => out.push(c), _ => {} } }
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect()
}

/// `1920x1200` → (1920, 1200); anything else → None.
fn wxh(at: &str) -> Option<(u32, u32)> {
    if at.len() >= 12 { return None; }
    let (w, h) = at.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// Unknown size (0) passes; a known size must cover the screen.
fn fits(w: u64, h: u64, at: Option<(u32, u32)>) -> bool { at.map_or(true, |(aw, ah)| w == 0 || h == 0 || (w >= aw as u64 && h >= ah as u64)) }

fn pages(total: u64, per: u32) -> u64 { total.div_ceil(per as u64).clamp(1, 100) }

pub fn safe_name(s: &str) -> bool { !s.is_empty() && s.len() < 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }

// ---- Wallhaven (still, SFW) ----

pub fn wallhaven_url(q: &str, page: u32, atleast: &str) -> String {
    let mut u = format!("https://wallhaven.cc/api/v1/search?purity=100&categories=111&page={}", page.max(1));
    if q.trim().is_empty() { u += "&sorting=toplist&topRange=1M"; } else { u += &format!("&sorting=relevance&q={}", enc(q.trim())); }
    if wxh(atleast).is_some() { u += &format!("&atleast={atleast}"); }
    u
}

/// Keep only what the page needs, and only from the allowed hosts (the page never sees other URLs).
pub fn wallhaven_items(v: &Value) -> Value {
    let items: Vec<Value> = v["data"].as_array().map(|a| a.iter().filter_map(|i| {
        let (id, full, thumb, page) = (i["id"].as_str()?, i["path"].as_str()?, i["thumbs"]["large"].as_str()?, i["url"].as_str()?);
        (full.starts_with(WH_FULL) && thumb.starts_with(WH_THUMB) && page.starts_with(WH_PAGE) && safe_name(id)).then(|| {
            json!({"id": id, "full": full, "thumb": thumb, "page": page, "res": i["resolution"].as_str().unwrap_or(""), "credit": "", "licence": ""})
        })
    }).collect()).unwrap_or_default();
    json!({"items": items, "page": v["meta"]["current_page"].as_u64().unwrap_or(1), "last": v["meta"]["last_page"].as_u64().unwrap_or(1)})
}

pub fn wallhaven(q: &str, page: u32, atleast: &str) -> Result<Value, String> {
    get_json(&wallhaven_url(q, page, atleast)).map(|v| wallhaven_items(&v))
}

// ---- NASA picture of the day: the public APOD feed (the keyed API now serves a placeholder logo) ----

fn tag<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let (o, c) = (format!("<{name}>"), format!("</{name}>"));
    let i = s.find(&o)? + o.len();
    let j = s[i..].find(&c)?;
    Some(&s[i..i + j])
}

fn cdata(s: &str) -> &str { let t = s.trim(); t.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(t) }

/// True when a credit line names only NASA, its missions and partner agencies, or nobody (public domain).
/// Anything else (a person, a company, "Processing:", "License:") is an owner and stays hidden by default.
pub fn nasa_credit(credit: &str) -> bool {
    const OK: &[&str] = &["nasa", "esa", "csa", "jpl", "caltech", "stsci", "jwst", "hubble", "hst", "webb", "iss", "juno", "cassini", "voyager",
        "swri", "msss", "ssi", "swift", "goddard", "gsfc", "apollo", "mro", "hirise", "lro", "lroc", "sdo", "soho", "spitzer", "chandra", "cxc", "sao",
        "viking", "mars", "curiosity", "perseverance", "opportunity", "spirit", "new", "horizons", "parker", "solar", "probe", "galileo", "magellan",
        "messenger", "dawn", "osiris", "rex", "usgs", "noaa", "science", "team", "imaging", "planetary", "data", "system", "space", "telescope",
        "institute", "laboratory", "and", "image", "credit", "mission", "goes", "lunar", "reconnaissance", "orbiter", "camera"];
    credit.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty())
        .all(|t| t.bytes().all(|b| b.is_ascii_digit()) || OK.contains(&t.to_lowercase().as_str()))
}

fn month(m: &str) -> Option<usize> {
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|x| *x == m).map(|i| i + 1)
}

/// Parse the APOD RSS feed. Every item keeps its credit; `pd` says whether the credit names only NASA-side parties.
pub fn apod_items(xml: &str, atleast: &str) -> Value {
    let at = wxh(atleast);
    let items: Vec<Value> = xml.split("<item>").skip(1).filter_map(|it| { // sabotage-ok: skips the text before the first item
        let date = {
            let p: Vec<&str> = tag(it, "pubDate")?.split_whitespace().collect();
            format!("{}-{:02}-{:02}", p.get(3)?, month(p.get(2)?)?, p.get(1)?.parse::<u32>().ok()?)
        };
        let full = unescape(tag(it, "apod:hdurl")?.trim());
        let (base, query) = full.split_once('?').unwrap_or((&full, ""));
        let ext = base.rsplit('.').next()?.to_ascii_lowercase();
        let page = tag(it, "link")?.trim();
        // a rendition path ("…/jcr:content/renditions/…") is a 48 px thumbnail, not the picture
        if !img_ok("nasa", base) || base.contains("jcr:content") || !matches!(ext.as_str(), "jpg" | "jpeg" | "png") || !page.starts_with("https://science.nasa.gov/") || !safe_name(&date) { return None; }
        let dim = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)).unwrap_or("").to_string();
        let res = if query.is_empty() { String::new() } else { format!("{}x{}", dim("w="), dim("h=")) };
        // too small for the screen is flagged, not hidden: the public-domain ones are few and the card shows the size
        let small = !fits(dim("w=").parse().unwrap_or(0), dim("h=").parse().unwrap_or(0), at);
        let credit = plain(cdata(tag(it, "apod:credit").unwrap_or("")));
        let pd = nasa_credit(&credit);
        Some(json!({"id": date, "thumb": format!("{base}?w=480&h=480&fit=clip"), "full": full, "title": plain(tag(it, "title")?), "res": res,
            "credit": credit, "licence": if pd { "lic_nasa_pd" } else { "lic_owner" }, "page": page, "pd": pd, "small": small}))
    }).collect();
    json!({"items": items})
}

/// The feed holds the last 30 days; an empty result for a screen is a valid answer, an empty feed is not.
pub fn apod(atleast: &str) -> Result<Value, String> {
    let xml = get_text(APOD_FEED, JSON_SECS)?;
    if !xml.contains("<item>") { return Err("bad data: no items in the feed".into()); }
    Ok(apod_items(&xml, atleast))
}

// ---- Wikimedia Commons: featured pictures, licence per file ----

pub fn wikimedia_url(q: &str, page: u32, atleast: &str) -> String {
    let (w, h) = wxh(atleast).unwrap_or((1920, 1080));
    let search = format!("incategory:\"Featured pictures on Wikimedia Commons\" {} filew:>{} fileh:>{} filetype:bitmap", q.trim().replace('"', ""), w.saturating_sub(1), h.saturating_sub(1));
    format!("https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search&gsrnamespace=6&gsrlimit={PER_PAGE}&gsroffset={}&gsrsearch={}\
        &prop=imageinfo&iiprop=url%7Csize%7Cmime%7Cextmetadata&iiextmetadatafilter=LicenseShortName%7CArtist%7CObjectName&iiurlwidth=480",
        (page.max(1) - 1) * PER_PAGE, enc(&search))
}

pub fn wikimedia_items(v: &Value, page: u32) -> Value {
    let mut ps: Vec<&Value> = v["query"]["pages"].as_object().map(|o| o.values().collect()).unwrap_or_default();
    ps.sort_by_key(|p| p["index"].as_u64().unwrap_or(0));
    let items: Vec<Value> = ps.into_iter().filter_map(|p| {
        let ii = &p["imageinfo"][0];
        let (url, thumb, desc) = (ii["url"].as_str()?, ii["thumburl"].as_str()?, ii["descriptionurl"].as_str()?);
        let url = url.split('?').next()?;
        let id = p["pageid"].as_u64()?.to_string();
        if !matches!(ii["mime"].as_str(), Some("image/jpeg" | "image/png")) || ii["size"].as_u64()? > MAX_BYTES { return None; }
        if !img_ok("wikimedia", url) || !host_ok(thumb, WM_THUMB) || !desc.starts_with("https://commons.wikimedia.org/") { return None; }
        let em = &ii["extmetadata"];
        let name = p["title"].as_str().unwrap_or("").trim_start_matches("File:");
        let title = em["ObjectName"]["value"].as_str().map(plain).filter(|t| !t.is_empty())
            .unwrap_or_else(|| name.rsplit_once('.').map_or(name, |x| x.0).to_string());
        Some(json!({"id": id, "thumb": thumb, "full": url, "title": title, "res": format!("{}x{}", ii["width"], ii["height"]),
            "credit": plain(em["Artist"]["value"].as_str().unwrap_or("")), "licence": plain(em["LicenseShortName"]["value"].as_str().unwrap_or("")), "page": desc}))
    }).collect();
    json!({"items": items, "page": page, "last": 0, "more": v["continue"].is_object()})
}

// ---- NASA Image Library (images-api.nasa.gov, no key) ----

pub fn nasalib_url(q: &str, page: u32) -> String {
    let q = if q.trim().is_empty() { "nebula" } else { q.trim() };
    format!("https://images-api.nasa.gov/search?media_type=image&page_size={BIG_PAGE}&page={}&q={}", page.max(1), enc(q))
}

pub fn nasalib_items(v: &Value, page: u32, atleast: &str) -> Value {
    let at = wxh(atleast);
    let items: Vec<Value> = v["collection"]["items"].as_array().map(|a| a.iter().filter_map(|i| {
        let d = &i["data"][0];
        let id = d["nasa_id"].as_str()?;
        let links = i["links"].as_array()?;
        let find = |k: &str| links.iter().find(|l| l["href"].as_str().is_some_and(|h| h.contains(k)));
        let (orig, thumb) = (find("~orig")?, find("~small").or_else(|| find("~thumb"))?["href"].as_str()?);
        let full = orig["href"].as_str()?;
        let (w, h) = (orig["width"].as_u64().unwrap_or(0), orig["height"].as_u64().unwrap_or(0));
        let ext = full.rsplit('.').next()?.to_ascii_lowercase();
        if !safe_name(id) || !img_ok("nasalib", full) || !img_ok("nasalib", thumb) || !matches!(ext.as_str(), "jpg" | "jpeg" | "png") || !fits(w, h, at) { return None; }
        let credit = d["secondary_creator"].as_str().or_else(|| d["photographer"].as_str()).unwrap_or("NASA");
        Some(json!({"id": id, "thumb": thumb, "full": full, "title": plain(d["title"].as_str().unwrap_or(id)), "res": if w > 0 && h > 0 { format!("{w}x{h}") } else { String::new() },
            "credit": plain(credit), "licence": "lic_nasalib", "page": format!("https://images.nasa.gov/details/{id}")}))
    }).collect()).unwrap_or_default();
    let total = v["collection"]["metadata"]["total_hits"].as_u64().unwrap_or(0);
    json!({"items": items, "page": page, "last": pages(total.min(10_000), BIG_PAGE)})
}

// ---- Cleveland Museum of Art open access (CC0 paintings) ----

pub fn cleveland_url(q: &str, page: u32) -> String {
    let q = if q.trim().is_empty() { "landscape" } else { q.trim() };
    format!("https://openaccess-api.clevelandart.org/api/artworks/?cc0=1&has_image=1&type=Painting&limit={BIG_PAGE}&skip={}&q={}", (page.max(1) - 1) * BIG_PAGE, enc(q))
}

pub fn cleveland_items(v: &Value, page: u32, atleast: &str) -> Value {
    let at = wxh(atleast);
    let num = |x: &Value| x.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| x.as_u64()).unwrap_or(0);
    let items: Vec<Value> = v["data"].as_array().map(|a| a.iter().filter_map(|i| {
        if i["share_license_status"].as_str() != Some("CC0") { return None; }
        let (print, web) = (&i["images"]["print"], &i["images"]["web"]);
        let (full, thumb, page_url) = (print["url"].as_str()?, web["url"].as_str()?, i["url"].as_str()?);
        let (w, h) = (num(&print["width"]), num(&print["height"]));
        let id = i["id"].as_u64()?.to_string();
        let ext = full.rsplit('.').next()?.to_ascii_lowercase();
        // unlike the other sources the size is not a filter in the query: a page may come back thinner
        if w == 0 || h == 0 || !fits(w, h, at) || !img_ok("cleveland", full) || !img_ok("cleveland", thumb) || !page_url.starts_with("https://clevelandart.org/") || !matches!(ext.as_str(), "jpg" | "jpeg") { return None; }
        let artist = i["creators"][0]["description"].as_str().unwrap_or("");
        Some(json!({"id": id, "thumb": thumb, "full": full, "title": plain(i["title"].as_str().unwrap_or("")), "res": format!("{w}x{h}"),
            "credit": plain(artist), "licence": "lic_cc0", "page": page_url}))
    }).collect()).unwrap_or_default();
    json!({"items": items, "page": page, "last": pages(v["info"]["total"].as_u64().unwrap_or(0), BIG_PAGE)})
}

/// One entry point for the sources that share the search box: `wikimedia`, `nasalib`, `cleveland`.
pub fn search(source: &str, q: &str, page: u32, atleast: &str) -> Result<Value, String> {
    let page = page.max(1);
    match source {
        "wikimedia" => get_json(&wikimedia_url(q, page, atleast)).map(|v| wikimedia_items(&v, page)),
        "nasalib" => get_json(&nasalib_url(q, page)).map(|v| nasalib_items(&v, page, atleast)),
        "cleveland" => get_json(&cleveland_url(q, page)).map(|v| cleveland_items(&v, page, atleast)),
        _ => Err("unknown source".into()),
    }
}

/// Where a fetched image goes: `<library>\Online\<source>-<id>.<ext>`; None when the URL is not allowed.
pub fn target(source: &str, id: &str, url: &str, library: &Path) -> Option<PathBuf> {
    let ext = url.split(['?', '#']).next()?.rsplit('.').next()?.to_ascii_lowercase();
    (img_ok(source, url) && safe_name(id) && matches!(ext.as_str(), "jpg" | "jpeg" | "png")).then(|| library.join("Online").join(format!("{source}-{id}.{ext}")))
}

/// Credit and licence travel with the picture: `<picture>.credit.txt` beside it (never overwritten).
pub fn write_credit(dest: &Path, lines: &[String]) {
    let note = dest.with_extension("credit.txt");
    if !note.exists() && lines.iter().any(|l| !l.trim().is_empty()) { let _ = std::fs::write(note, lines.join("\r\n")); }
}

/// Links the page may open in the default browser.
pub fn link_ok(url: &str) -> bool {
    const HOSTS: &[&str] = &["wallhaven.cc", "nasa.gov", "wikimedia.org", "clevelandart.org", "steamcommunity.com", "moewalls.com",
        "motionbgs.com", "mixkit.co", "pixabay.com", "coverr.co", "pexels.com"];
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.contains('@') && HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const APOD_FEED_FIXTURE: &str = include_str!("fixtures/apod-feed.xml");

    fn fixture(s: &str) -> Value { serde_json::from_str(s).expect("fixture parses") }
    fn ids(v: &Value) -> Vec<String> { v["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect() }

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

    /// The real feed of 2026-11-30 (trimmed): the new feed carries the credit in `apod:copyright` for every item,
    /// so ownership is read from the credit text, and the 48 px "rendition" entry is not a picture.
    #[test]
    fn apod_feed_licence_filter_and_hd_urls() {
        let r = apod_items(APOD_FEED_FIXTURE, "");
        let a = r["items"].as_array().unwrap();
        assert_eq!(a.len(), 8, "9 items in the fixture, the rendition thumbnail is dropped: {:?}", ids(&r));
        let by = |id: &str| a.iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("no {id}"));
        // named owners are flagged, NASA-credited or credit-less items are the public-domain ones
        assert_eq!(by("2026-11-30")["pd"], false);
        assert!(by("2026-11-30")["credit"].as_str().unwrap().contains("Zubuyer Kaolin"));
        assert_eq!(by("2026-11-29")["pd"], false); // ESO
        assert_eq!(by("2026-11-28")["pd"], false); // Apollo 17, anaglyph by a named person
        assert_eq!(by("2026-11-22")["pd"], false); // NASA data, processing and licence by named people
        assert_eq!(by("2026-11-06")["pd"], false); // NASA/Swift and a named mosaic maker
        assert_eq!(by("2026-11-25")["pd"], false); // SPHEREx data, but processing by named people
        assert_eq!(by("2026-11-11")["pd"], false); // Hubble Heritage: staff names count as named parties
        assert_eq!(by("2026-11-05")["pd"], true); // Enceladus: Cassini team, SSI, JPL, ESA, NASA only
        assert_eq!(a.iter().filter(|i| i["pd"] == true).count(), 1);
        // hdurl is kept with its size, entities decoded, and a 480 px thumbnail comes from the same asset
        let s = by("2026-11-30");
        assert_eq!(s["full"], "https://assets.science.nasa.gov/dynamicimage/assets/science/cds/apod/apod/2026/november/BeaverMoon_Keolin_3200.jpg?w=3200&h=4000&fit=clip");
        assert_eq!(s["res"], "3200x4000");
        assert!(s["thumb"].as_str().unwrap().ends_with("BeaverMoon_Keolin_3200.jpg?w=480&h=480&fit=clip"));
        // a 982 px wide picture is flagged small for a 1920 px screen, not dropped; the big one is not flagged
        let for_screen = apod_items(APOD_FEED_FIXTURE, "1920x1200");
        let flag = |id: &str| for_screen["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap()["small"].clone();
        assert_eq!((flag("2026-11-05"), flag("2026-11-30")), (json!(true), json!(false)));
        assert!(a.iter().all(|i| i["small"] == false));
        assert!(a.iter().all(|i| !i["full"].as_str().unwrap().contains("jcr:content") && i["page"].as_str().unwrap().starts_with("https://science.nasa.gov/")));
    }

    /// What the keyed API returned on 2026-11-30 for every date: the same logo on another host. It must never be offered.
    #[test]
    fn apod_placeholder_logo_is_not_a_picture() {
        let logo = "https://science.nasa.gov/wp-content/themes/nasa-child/assets/images/nasa-logo@2x.png";
        let xml = format!("<item><title>NASA Science</title><link>https://science.nasa.gov/x/</link><pubDate>Sun, 19 Apr 2020 05:05:00 +0000</pubDate><apod:hdurl>{logo}</apod:hdurl></item>");
        assert!(apod_items(&xml, "")["items"].as_array().unwrap().is_empty());
    }

    #[test]
    fn nasa_credit_names_only_nasa_side_parties() {
        for ok in ["", "NASA", "Cassini Imaging Team, SSI, JPL, ESA, NASA", "NASA, ESA, CSA, STScI, JWST", "NASA/JPL-Caltech, Apollo 17"] { assert!(nasa_credit(ok), "{ok}"); }
        for bad in ["Zubuyer Kaolin", "NASA, ESA, CSA, STScI, JWST; Processing: A. Pagan", "ESA, DLR, FU Berlin; Processing & License: J. Mai", "Gene Cernan, Apollo 17, NASA", "NASA/Swift and AndreaMosaic"] { assert!(!nasa_credit(bad), "{bad}"); }
    }

    #[test]
    fn wikimedia_query_filters_by_screen_and_parses_licences() {
        let u = wikimedia_url("mountain lake", 3, "2560x1440");
        assert!(u.contains("gsroffset=24") && u.contains("filew%3A%3E2559") && u.contains("fileh%3A%3E1439") && u.contains("Featured%20pictures"), "{u}");
        let r = wikimedia_items(&fixture(include_str!("fixtures/wikimedia.json")), 1);
        let a = r["items"].as_array().unwrap();
        assert_eq!(a.len(), 3);
        assert_eq!(a[0]["licence"], "CC BY 4.0");
        assert!(a[0]["credit"].as_str().unwrap().contains("Argenberg"), "credit is plain text: {}", a[0]["credit"]);
        assert!(!a[0]["credit"].as_str().unwrap().contains('<'));
        assert_eq!(a[0]["res"], "4032x2688");
        assert!(!a[0]["full"].as_str().unwrap().contains('?'), "tracking query dropped");
        assert_eq!(a[2]["licence"], "Public domain");
        assert_eq!(r["more"], true);
        // a file on another host is dropped
        let mut v = fixture(include_str!("fixtures/wikimedia.json"));
        let k = v["query"]["pages"].as_object().unwrap().keys().next().unwrap().clone();
        v["query"]["pages"][&k]["imageinfo"][0]["url"] = json!("https://evil.example/a.jpg");
        assert_eq!(wikimedia_items(&v, 1)["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn nasalib_picks_the_original_and_filters_by_known_size() {
        let v = fixture(include_str!("fixtures/nasalib.json"));
        let r = nasalib_items(&v, 1, "");
        assert_eq!(ids(&r), ["PIA14417", "PIA04216", "GSFC_20171208_Archive_e001465"]);
        let first = &r["items"][0];
        assert_eq!(first["full"], "https://images-assets.nasa.gov/image/PIA14417/PIA14417~orig.jpg");
        assert!(first["thumb"].as_str().unwrap().contains("~small"));
        assert_eq!(first["page"], "https://images.nasa.gov/details/PIA14417");
        assert_eq!(first["credit"], "NASA/JPL-Caltech/Harvard-Smithsonian CfA");
        // 1072 px wide is too small for a 1920 screen; an unknown size is kept (the page cannot know)
        assert_eq!(ids(&nasalib_items(&v, 1, "1920x1080")), ["PIA14417", "GSFC_20171208_Archive_e001465"]);
        assert!(nasalib_url("", 1).contains("q=nebula") && nasalib_url("a b", 2).contains("page=2") && nasalib_url("a b", 2).contains("q=a%20b"));
    }

    #[test]
    fn cleveland_is_cc0_only_and_filtered_by_print_size() {
        let v = fixture(include_str!("fixtures/cleveland.json"));
        let all = cleveland_items(&v, 1, "");
        assert_eq!(all["items"].as_array().unwrap().len(), 3);
        assert_eq!(all["last"], 67); // 1595 hits, 24 per page
        let big = cleveland_items(&v, 1, "1920x1200");
        assert_eq!(ids(&big), ["152006"]);
        let i = &big["items"][0];
        assert_eq!((i["res"].as_str().unwrap(), i["licence"].as_str().unwrap()), ("3400x2603", "lic_cc0"));
        assert!(i["credit"].as_str().unwrap().contains("Gainsborough"));
        let mut not_cc0 = v.clone();
        not_cc0["data"][1]["share_license_status"] = json!("Copyrighted");
        assert_eq!(cleveland_items(&not_cc0, 1, "")["items"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn targets_and_links_are_restricted() {
        let lib = Path::new(r"C:\w");
        assert_eq!(target("wallhaven", "abc", "https://w.wallhaven.cc/full/ab/wallhaven-abc.jpg", lib), Some(PathBuf::from(r"C:\w\Online\wallhaven-abc.jpg")));
        assert!(target("wallhaven", "abc", "https://evil.example/a.jpg", lib).is_none());
        assert!(target("wallhaven", "../x", "https://w.wallhaven.cc/a.jpg", lib).is_none());
        assert!(target("nasa", "2026-11-01", "https://apod.nasa.gov/a.exe", lib).is_none());
        // a query string after the extension is fine (APOD sizes), a wrong source/host pair is not
        let apod = "https://assets.science.nasa.gov/dynamicimage/assets/science/cds/apod/apod/2026/november/x.jpg?w=3200&h=4000&fit=clip";
        assert_eq!(target("nasa", "2026-11-30", apod, lib), Some(PathBuf::from(r"C:\w\Online\nasa-2026-11-30.jpg")));
        assert!(target("wikimedia", "1", apod, lib).is_none());
        assert!(target("wikimedia", "1", "https://upload.wikimedia.org/wikipedia/commons/9/90/Everest%2C_Himalayas.jpg", lib).is_some());
        assert!(target("wikimedia", "1", "https://upload.wikimedia.org/wikipedia/commons/a/a1/Doc.tif", lib).is_none());
        assert!(target("nasalib", "PIA14417", "https://images-assets.nasa.gov/image/PIA14417/PIA14417~orig.jpg", lib).is_some());
        assert!(target("cleveland", "152006", "https://openaccess-cdn.clevelandart.org/1984.59/1984.59_print.jpg", lib).is_some());
        assert!(target("cleveland", "152006", "https://evil.example/1984.59_print.jpg", lib).is_none());
        assert!(target("nope", "1", "https://w.wallhaven.cc/a.jpg", lib).is_none());
        assert!(link_ok("https://steamcommunity.com/app/431960/workshop/") && link_ok("https://www.pexels.com/videos/"));
        assert!(link_ok("https://commons.wikimedia.org/wiki/File:A.jpg") && link_ok("https://images.nasa.gov/details/PIA1") && link_ok("https://clevelandart.org/art/1984.59"));
        assert!(!link_ok("https://pexels.com.evil.example/") && !link_ok("http://pexels.com") && !link_ok("https://x@pexels.com"));
    }

    #[test]
    fn refusals_are_named_and_a_dead_host_leaves_nothing() {
        assert_eq!(failure("The download of the specified resource has failed.", 0x800C_0008), "refused");
        assert!(failure("The server name or address could not be resolved", 0x800C_0005).starts_with("net: "));
        // an address that never answers: the caller gets an error after `secs`, and no part file is left
        let t = std::env::temp_dir().join(format!("njw-timeout-{}.jpg", std::process::id()));
        let r = fetch("https://10.255.255.1/x.jpg", &t, 1);
        assert!(r.is_err() && !t.exists());
    }

    #[test]
    fn credit_note_is_written_once() {
        let d = std::env::temp_dir().join(format!("njw-credit-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pic = d.join("wikimedia-1.jpg");
        write_credit(&pic, &["A".into(), "CC BY 4.0".into()]);
        write_credit(&pic, &["B".into()]);
        assert_eq!(std::fs::read_to_string(d.join("wikimedia-1.credit.txt")).unwrap(), "A\r\nCC BY 4.0");
        write_credit(&d.join("none.jpg"), &["".into()]);
        assert!(!d.join("none.credit.txt").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Needs the network: `cargo test live -- --ignored --nocapture`.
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

    /// One real search and one real download per source; prints file name and size.
    fn live_one(source: &str, q: &str) {
        let r = if source == "nasa" { apod("") } else { search(source, q, 1, "1920x1200") }.unwrap_or_else(|e| panic!("{source}: {e}"));
        let items = r["items"].as_array().unwrap();
        println!("{source}: {} items", items.len());
        let it = items.iter().find(|i| source != "nasa" || i["pd"] == true).unwrap_or_else(|| panic!("{source}: nothing to download"));
        println!("{source}: {} | {} | {} | {}", it["title"], it["res"], it["credit"], it["licence"]);
        let thumb = std::env::temp_dir().join(format!("njw-live-{source}-thumb.jpg"));
        download(it["thumb"].as_str().unwrap(), &thumb).unwrap_or_else(|e| panic!("{source} thumb: {e}"));
        let lib = std::env::temp_dir().join("njw-live-lib");
        let dest = target(source, it["id"].as_str().unwrap(), it["full"].as_str().unwrap(), &lib).expect("target");
        download(it["full"].as_str().unwrap(), &dest).unwrap_or_else(|e| panic!("{source} full: {e}"));
        println!("{source}: saved {} ({} bytes), thumb {} bytes", dest.display(), std::fs::metadata(&dest).unwrap().len(), std::fs::metadata(&thumb).unwrap().len());
    }

    #[test] #[ignore] fn live_apod() { live_one("nasa", ""); }
    #[test] #[ignore] fn live_wikimedia() { live_one("wikimedia", "mountain"); }
    #[test] #[ignore] fn live_nasalib() { live_one("nasalib", "nebula"); }
    #[test] #[ignore] fn live_cleveland() { live_one("cleveland", "landscape"); }

    /// A 404 is a plain error (0x800C0006) and leaves nothing behind. Observed 2026-11-30: the keyed NASA API's HTTP 429
    /// came back as 0x800C0008, which is the "refused" case (429 and 5xx cannot be told apart by the URL moniker).
    #[test]
    #[ignore]
    fn live_missing() {
        let t = std::env::temp_dir().join("njw-missing.jpg");
        let e = download("https://w.wallhaven.cc/full/zz/nope.jpg", &t).unwrap_err();
        assert!(e.starts_with("net: ") && e.contains("0x800C0006"), "{e}");
        assert!(!t.exists() && !t.with_extension("jpg.part").exists());
    }
}
