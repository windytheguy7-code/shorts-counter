// What the app knows: the channel, its Shorts and videos, comments and settings.
use crate::win::*;
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::PathBuf, sync::OnceLock};

pub struct Places { pub dir: PathBuf, pub site: String, pub feed: String, pub api: String, pub latest: String, pub download: String, pub run_key: String, pub approved_key: String }
pub const REPO: &str = "windytheguy7-code/shorts-counter";
pub fn places() -> &'static Places {
    static P: OnceLock<Places> = OnceLock::new();
    P.get_or_init(|| {
        #[allow(unused_mut)]
        let mut p = Places {
            dir: PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("ShortsCounter"),
            site: "https://www.youtube.com/".into(), feed: "https://www.youtube.com/feeds/videos.xml?playlist_id=".into(), api: "https://www.googleapis.com/youtube/v3/".into(),
            latest: format!("https://api.github.com/repos/{REPO}/releases/latest"), download: format!("https://github.com/{REPO}/releases/download/"),
            run_key: r"Software\Microsoft\Windows\CurrentVersion\Run".into(), approved_key: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run".into(),
        };
        #[cfg(feature = "testing")]
        {
            // A test build refuses to run at all without its own folder, so it can never touch the real one.
            p.dir = PathBuf::from(std::env::var_os("SC_TEST_DIR").expect("SC_TEST_DIR"));
            p.run_key = r"Software\ShortsCounterTest\Run".into(); p.approved_key = r"Software\ShortsCounterTest\Approved".into();
            if std::env::var("SC_TEST_SERVER").as_deref() == Ok("real") { return p }   // the real sites, still with a throwaway folder
            let b = std::env::var("SC_TEST_SERVER").unwrap_or("http://127.0.0.1:9/".into());
            p.site = b.clone() + "site/"; p.feed = b.clone() + "feed?playlist_id="; p.api = b.clone() + "api/";
            p.latest = b.clone() + &std::env::var("SC_TEST_LATEST").unwrap_or("none".into()); p.download = b + "dl/";
        }
        p
    })
}
fn file(n: &str) -> PathBuf { places().dir.join(n) }
fn save(n: &str, b: &[u8]) -> std::io::Result<()> { fs::create_dir_all(&places().dir)?; fs::write(file(n), b) }

#[derive(Clone, Debug, PartialEq)]
pub struct Short { pub id: String, pub title: String, pub published: i64, pub views: i64, pub likes: Option<i64>, pub comments: Option<i64> }

/// Shorts and full-length videos are kept as two separate sets, each with its own totals and skyline.
#[derive(Clone)]
pub struct VideoSet { pub unit: &'static str, pub prefix: &'static str, pub file: &'static str, pub link: &'static str, pub light: u32, pub glow: u32, pub empty: &'static str, pub items: Vec<Short>, pub loaded: bool, pub lead: String }
pub fn sets() -> [VideoSet; 2] {
    let s = VideoSet { unit: "Short", prefix: "UUSH", file: "shorts.json", link: "https://www.youtube.com/shorts/", light: 0xFF6FF3FF, glow: 0xFF25D8F5, empty: "No public Shorts on this channel yet. Your first one will build the first tower.", items: vec![], loaded: false, lead: String::new() };
    let v = VideoSet { unit: "video", prefix: "UULF", file: "videos.json", link: "https://www.youtube.com/watch?v=", light: 0xFFFFD27A, glow: 0xFFFFAE2B, empty: "No full-length videos on this channel yet. Shorts and live streams aren't counted here.", ..s.clone() };
    [s, v]
}
impl VideoSet {
    // YouTube keeps hidden playlists per kind: "UUSH" (Shorts) or "UULF" (full-length videos) + the channel id without "UC".
    fn playlist(&self, channel: &str) -> String { format!("{}{}", self.prefix, &channel[2..]) }

    // The saved file keeps the same shape as the earlier versions of the app, so both can read it.
    pub fn load(&mut self) { self.items = fs::read(file(self.file)).ok().and_then(|b| read_cache(&b)).unwrap_or_default() }
    pub fn save(&self) { let _ = save(self.file, write_cache(&self.items).as_bytes()); }
    pub fn clear(&mut self) { self.items.clear(); self.loaded = false; let _ = fs::remove_file(file(self.file)); }

    /// A series often starts every title the same way ("In this town, ..."), which wastes the small space under a tower.
    pub fn find_lead(&mut self) {
        let leads: Vec<&str> = self.items.iter().filter_map(|s| s.title.find(", ").map(|i| &s.title[..i + 2])).collect();
        let mut best = ("", 0); for l in &leads { let n = leads.iter().filter(|x| x == &l).count(); if n > best.1 { best = (l, n) } }
        self.lead = if best.1 >= 3 && best.1 * 2 > self.items.len() { best.0.into() } else { String::new() };
    }
    pub fn short_title(&self, title: &str) -> String {
        let t = if !self.lead.is_empty() && title.len() > self.lead.len() { title.strip_prefix(&self.lead).unwrap_or(title) } else { title };
        match t.char_indices().find(|(_, c)| c.is_alphabetic()) { Some((i, c)) => t[..i].to_string() + &c.to_uppercase().to_string() + &t[i + c.len_utf8()..], None => t.into() }
    }
}
fn read_cache(b: &[u8]) -> Option<Vec<Short>> {
    serde_json::from_slice::<Value>(b).ok()?.as_array()?.iter().map(|v| Some(Short {
        id: v["Id"].as_str()?.into(), title: v["Title"].as_str()?.into(), views: v["Views"].as_i64()?, likes: v["Likes"].as_i64(), comments: v["Comments"].as_i64(),
        published: v["Published"].as_str()?.trim_matches(|c: char| !c.is_ascii_digit() && c != '-').parse::<i64>().ok()?.div_euclid(1000),
    })).collect()
}
fn write_cache(items: &[Short]) -> String {
    let v: Vec<Value> = items.iter().map(|s| json!({"Id": s.id, "Title": s.title, "Published": format!("/Date({})/", s.published * 1000), "Views": s.views, "Likes": s.likes, "Comments": s.comments})).collect();
    serde_json::to_string(&v).unwrap().replace("\"/Date(", "\"\\/Date(").replace(")/\"", ")\\/\"")
}

pub fn from_feed(v: &VideoSet, channel: &str) -> Res<Vec<Short>> {
    let (code, b) = get(&(places().feed.clone() + &v.playlist(channel)), None, 20)?;
    if code == 404 { return Ok(vec![]) }   // the channel has none of these
    if code != 200 { return Err(Fail::Net) }
    parse_feed(&String::from_utf8_lossy(&b)).ok_or(Fail::Net)
}
pub fn parse_feed(xml: &str) -> Option<Vec<Short>> {
    let d = roxmltree::Document::parse(xml).ok()?;
    d.root_element().children().filter(|n| n.tag_name().name() == "entry").map(|e| {
        let text = |n: &str| e.children().find(|c| c.tag_name().name() == n).and_then(|c| c.text()).unwrap_or("").to_string();
        let num = |n: &str, a: &str| e.descendants().find(|c| c.tag_name().name() == n).and_then(|c| c.attribute(a)).and_then(|t| t.parse().ok());
        Some(Short { id: Some(text("videoId")).filter(|s| !s.is_empty())?, title: text("title"), published: parse_time(&text("published"))?, views: num("statistics", "views").unwrap_or(0), likes: num("starRating", "count"), comments: None })
    }).collect()
}
pub const FEED_LIMIT: usize = 15;
/// The feed lists only the newest 15 and has no comments, so keep what was already known.
pub fn merge(mut feed: Vec<Short>, old: &[Short]) -> Vec<Short> {
    for s in &mut feed { if let Some(o) = old.iter().find(|x| x.id == s.id) { s.comments = o.comments; s.views = s.views.max(o.views); s.likes = s.likes.or(o.likes) } }
    if feed.len() >= FEED_LIMIT { let more: Vec<_> = old.iter().filter(|o| feed.iter().all(|s| s.id != o.id)).cloned().collect(); feed.extend(more) }
    feed
}

fn strip_tags(s: &str) -> String { let (mut o, mut tag) = (String::new(), false); for c in s.chars() { match c { '<' => tag = true, '>' if tag => tag = false, _ if !tag => o.push(c), _ => {} } } o }
fn api(path: &str, key: &str) -> Res<Value> {
    let (code, b) = get(&(places().api.clone() + path), Some(key), 20)?;
    let v: Option<Value> = serde_json::from_slice(&b).ok();
    if !(200..300).contains(&code) { return Err(Fail::Api(v.and_then(|v| v["error"]["message"].as_str().map(strip_tags)).unwrap_or(format!("YouTube returned error {code}.")), code)) }
    v.ok_or(Fail::Net)
}
fn list(v: &Value) -> &[Value] { v.as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
fn txt(v: &Value) -> String { v.as_str().unwrap_or("").into() }

pub fn from_api(v: &VideoSet, channel: &str, key: &str) -> Res<Vec<Short>> {
    let (mut ids, mut page): (Vec<String>, String) = (vec![], String::new());
    loop {
        let d = match api(&format!("playlistItems?part=contentDetails&maxResults=50&playlistId={}{page}", v.playlist(channel)), key) { Err(Fail::Api(_, 404)) => return Ok(vec![]), r => r? };
        ids.extend(list(&d["items"]).iter().map(|i| txt(&i["contentDetails"]["videoId"])));
        match d["nextPageToken"].as_str() { Some(t) => page = format!("&pageToken={}", escape(t)), None => break }
    }
    let mut all = vec![];
    for c in ids.chunks(50) {
        let d = api(&format!("videos?part=snippet,statistics&id={}", c.join(",")), key)?;
        for v in list(&d["items"]) {
            let n = |k: &str| v["statistics"][k].as_str().and_then(|s| s.parse().ok());
            all.push(Short { id: txt(&v["id"]), title: txt(&v["snippet"]["title"]), published: parse_time(&txt(&v["snippet"]["publishedAt"])).ok_or(Fail::Net)?, views: n("viewCount").unwrap_or(0), likes: n("likeCount"), comments: n("commentCount") });
        }
    }
    Ok(all)
}

// ---- the key and the channel

pub fn built_in_key() -> Option<String> { let k = include_str!(concat!(env!("OUT_DIR"), "/key.txt")); if k.is_empty() { None } else { Some(k.into()) } }
pub fn load_key() -> Option<String> { String::from_utf8(unprotect(&fs::read(file("key.bin")).ok()?)?).ok() }
pub fn save_key(k: Option<&str>) -> Res<()> {
    match k {
        None => { let _ = fs::remove_file(file("key.bin")); Ok(()) }
        Some(k) => save("key.bin", &protect(k.as_bytes()).ok_or(Fail::Net)?).map_err(|_| Fail::Net),
    }
}
fn word(s: &str) -> bool { s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }
fn is_id(s: &str) -> bool { s.len() == 24 && s.starts_with("UC") && word(s) }
pub fn load_channel() -> Option<String> { let _ = fs::remove_file(file("account.bin")); fs::read_to_string(file("channel.txt")).ok().map(|s| s.trim().to_string()).filter(|s| is_id(s)) }

pub fn check_key(key: &str, channel: &str) -> Res<()> {
    if !(20..=100).contains(&key.len()) || !word(key) { return say("That doesn't look like a key. Copy the whole key from Google Cloud. It starts with AIza.") }
    match api(&format!("channels?part=id&id={channel}"), key) {
        Err(Fail::Api(x, _)) => {
            let m = x.to_lowercase();
            if m.contains("has not been used") || m.contains("disabled") { say("This key's project doesn't have YouTube turned on yet. Do step 2, wait a few minutes, then try again.") }
            else if m.contains("blocked") { say("This key isn't allowed to use YouTube. In its settings, add YouTube Data API v3 to the allowed APIs.") }
            else if m.contains("not valid") { say("Google says that key isn't right. Copy it again and paste the whole thing.") }
            else if m.contains("quota") { Ok(()) }   // a real key that is just used up for today
            else { say(&format!("That key didn't work. Google said: {x}")) }
        }
        r => r.map(|_| ()),
    }
}

const NO_CHANNEL: &str = "YouTube has no channel at that link. Check it and try again.";
/// Accepts a channel link, an @handle or a channel ID, and remembers the channel it finds.
pub fn set_channel(input: &str, key: Option<&str>) -> Res<String> {
    let input = input.trim();
    let id = if is_id(input) { Some(input.to_string()) } else { input.split("/channel/").nth(1).map(|r| r.split(['/', '?', '#']).next().unwrap().to_string()).filter(|s| is_id(s)) };
    let handle = if id.is_none() { Some(handle(input)?) } else { None };
    let mut found = None;
    if let Some(k) = key {
        let q = match (&id, &handle) { (Some(i), _) => format!("id={i}"), (_, h) => format!("forHandle={}", escape(&format!("@{}", h.as_ref().unwrap()))) };
        match api(&format!("channels?part=id&{q}"), k) {
            Ok(d) => match d["items"][0]["id"].as_str() { Some(i) if is_id(i) => found = Some(i.to_string()), _ => return say(NO_CHANNEL) },
            Err(Fail::Api(..)) => {}   // key trouble: look it up without the key
            Err(e) => return Err(e),
        }
    }
    let found = match (found, id, handle) {
        (Some(f), ..) => f,
        (_, Some(i), _) => match get(&format!("{}channel/{i}", places().site), None, 20)?.0 { 404 => return say(NO_CHANNEL), 200..=299 => i, _ => return Err(Fail::Net) },
        (_, _, h) => from_handle(&h.unwrap())?,
    };
    save("channel.txt", found.as_bytes()).map_err(|_| Fail::Net)?;
    Ok(found)
}
fn handle(input: &str) -> Res<String> {
    let s = unescape(input); let low = s.to_ascii_lowercase(); let mut at = 0;
    for p in ["https://", "http://"] { if low.starts_with(p) { at = p.len(); break } }
    let site = ["www.youtube.com/", "m.youtube.com/", "youtube.com/"].iter().find(|p| low[at..].starts_with(**p));
    if site.is_none() && at > 0 { return bad_link() }
    at += site.map_or(0, |p| p.len());
    let rest = &s[at..];
    if site.is_some() && !rest.starts_with('@') { return bad_link() }
    let rest = rest.strip_prefix('@').unwrap_or(rest); let h = rest.split(['/', '?', '#']).next().unwrap();
    if h.is_empty() || h.contains(|c: char| c.is_whitespace() || c == '@' || c == ':') || h.to_ascii_lowercase().ends_with("youtube.com") { return bad_link() }
    Ok(h.into())
}
fn bad_link<T>() -> Res<T> { say("That doesn't look like a channel. Paste your channel link, like youtube.com/@yourname.") }
fn from_handle(h: &str) -> Res<String> {
    let (code, b) = get(&format!("{}@{}", places().site, escape(h)), None, 20)?;
    if code == 404 { return say(&format!("There's no YouTube channel called @{h}. Check the spelling.")) }
    if !(200..300).contains(&code) { return Err(Fail::Net) }
    let page = String::from_utf8_lossy(&b);
    match page.split("<link rel=\"canonical\" href=\"https://www.youtube.com/channel/").nth(1).and_then(|r| r.get(..24)).filter(|s| is_id(s)) {
        Some(i) => Ok(i.into()), None => say("YouTube didn't say which channel that is. Paste your channel ID instead. You can find it at youtube.com/account_advanced."),
    }
}

// ---- comments

#[derive(Clone, Debug)]
pub struct Comment { pub id: String, pub author: String, pub author_channel: String, pub text: String, pub video: String, pub published: i64, pub likes: i64, pub reply_count: i64, pub replies: Vec<Comment> }
fn comment(d: &Value) -> Comment {
    let s = &d["snippet"];
    Comment { id: txt(&d["id"]), author: s["authorDisplayName"].as_str().unwrap_or("Unknown").into(), author_channel: txt(&s["authorChannelId"]["value"]), text: s["textOriginal"].as_str().or(s["textDisplay"].as_str()).unwrap_or("").into(),
        video: String::new(), published: parse_time(&txt(&s["publishedAt"])).unwrap_or(0), likes: s["likeCount"].as_i64().unwrap_or(0), reply_count: 0, replies: vec![] }
}
pub fn get_comments(channel: &str, key: &str, ids: &HashSet<String>) -> Res<Vec<Comment>> {
    let (mut out, mut page) = (vec![], String::new());
    for _ in 0..4 {   // 50 conversations each
        let d = api(&format!("commentThreads?part=snippet,replies&order=time&textFormat=plainText&maxResults=50&allThreadsRelatedToChannelId={channel}{page}"), key)?;
        for t in list(&d["items"]) {
            let video = txt(&t["snippet"]["videoId"]); if !ids.contains(&video) { continue }
            let mut c = comment(&t["snippet"]["topLevelComment"]);
            c.video = video; c.reply_count = t["snippet"]["totalReplyCount"].as_i64().unwrap_or(0);
            c.replies = list(&t["replies"]["comments"]).iter().map(comment).collect(); c.replies.sort_by_key(|r| r.published);
            out.push(c);
        }
        match d["nextPageToken"].as_str() { Some(t) => page = format!("&pageToken={}", escape(t)), None => break }
    }
    Ok(out)
}

// ---- settings

#[derive(Clone, Debug)]
pub struct Settings { pub background: String, pub dim: f32, pub start_minimized: bool, pub look: String, pub chart: Option<String>, pub hide_buildings: bool, pub lights: [Option<String>; 2] }
impl Settings {
    pub fn load() -> Settings { Self::read(&fs::read(file("settings.json")).unwrap_or_default()) }
    pub fn read(b: &[u8]) -> Settings {
        let v: Value = serde_json::from_slice(b).unwrap_or_default(); let s = |k: &str| v[k].as_str().map(String::from);
        Settings { background: s("Background").unwrap_or("neon".into()), dim: v["Dim"].as_f64().unwrap_or(0.45).clamp(0.0, 0.85) as f32, start_minimized: v["StartMinimized"].as_bool().unwrap_or(false),
            look: s("Look").unwrap_or("classic".into()), chart: s("Chart"), hide_buildings: v["HideBuildings"].as_bool().unwrap_or(false), lights: [s("ShortsLight"), s("VideosLight")] }
    }
    pub fn save(&self) {
        let dim = (self.dim as f64 * 1000.0).round() / 1000.0;
        let _ = save("settings.json", json!({"Background": self.background, "Dim": dim, "StartMinimized": self.start_minimized, "Look": self.look, "Chart": self.chart, "HideBuildings": self.hide_buildings, "ShortsLight": self.lights[0], "VideosLight": self.lights[1]}).to_string().as_bytes());
    }
    pub fn city(&self) -> bool { self.look == "city" }
    pub fn chart(&self) -> &str { match self.chart.as_deref() { Some("graph") => "graph", Some("none") => "none", None if self.hide_buildings => "none", _ => "buildings" } }
}
pub fn picture() -> PathBuf { file("background.jpg") }

// Opening with Windows, for this person only. Off unless they turn it on.
pub mod startup {
    use super::*;
    const NAME: &str = "ShortsCounter";
    fn command() -> String { format!("\"{}\" --startup", crate::updater::exe().display()) }
    pub fn on() -> bool { reg_text(&places().run_key, NAME).is_some() }
    pub fn set(on: bool) -> bool { reg_write(&places().run_key, NAME, if on { Some(command()) } else { None }.as_deref()) }
    /// Windows keeps its own off switch in Task Manager. The app respects it rather than changing it.
    pub fn blocked() -> bool { reg_read(&places().approved_key, NAME).map_or(false, |(_, b)| b.first().map_or(false, |x| x & 1 == 1)) }
    /// Follows the app when it has been moved. Another copy never takes the entry over while the first one still exists.
    pub fn fix_path() {
        if let Some(now) = reg_text(&places().run_key, NAME) { if now != command() {
            let path = now.strip_prefix('"').and_then(|r| r.split('"').next());
            if path.map_or(true, |p| !exists(p)) { set(true); }
        } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(id: &str, v: i64) -> Short { Short { id: id.into(), title: "T".into(), published: 1_767_225_600, views: v, likes: Some(1), comments: Some(2) } }
    #[test] fn times() {
        assert_eq!(parse_time("2026-01-01T00:00:00Z"), Some(1_767_225_600)); assert_eq!(parse_time("2026-01-01T02:00:00+02:00"), Some(1_767_225_600));
        assert_eq!(parse_time("2025-12-31T19:00:00.123-05:00"), Some(1_767_225_600)); assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0)); assert_eq!(parse_time("x"), None);
    }
    #[test] fn cache_round_trip_matches_old_format() {
        let old = br#"[{"Id":"a","Title":"Hi \u0026 bye","Published":"\/Date(1767225600000)\/","Views":5,"Likes":null,"Comments":3}]"#;
        let r = read_cache(old).unwrap(); assert_eq!((r[0].published, r[0].likes, r[0].title.as_str()), (1_767_225_600, None, "Hi & bye"));
        let w = write_cache(&r); assert!(w.contains(r#""\/Date(1767225600000)\/""#), "{w}"); assert_eq!(read_cache(w.as_bytes()).unwrap(), r);
    }
    #[test] fn handles() {
        for i in ["@town", "town", "youtube.com/@town", "https://www.youtube.com/@town/shorts", "HTTPS://m.YouTube.com/@town?x=1", "youtube.com/%40town"] { assert_eq!(handle(i).unwrap(), "town", "{i}") }
        for i in ["youtube.com", "https://youtube.com/", "youtube.com/watch?v=1", "https://example.com/@town", "a b", "", "@"] { assert!(handle(i).is_err(), "{i}") }
    }
    #[test] fn merging() {
        let m = merge(vec![s("a", 3)], &[s("a", 9), s("b", 1)]); assert_eq!((m.len(), m[0].views, m[0].comments), (1, 9, Some(2)));
        let feed: Vec<_> = (0..15).map(|i| s(&i.to_string(), 1)).collect(); assert_eq!(merge(feed, &[s("old", 1)]).len(), 16);
    }
    #[test] fn leads() {
        let mut v = sets()[0].clone(); v.items = ["In this town, a", "In this town, b", "In this town, c", "Other"].iter().map(|t| Short { title: t.to_string(), ..s("x", 1) }).collect(); v.find_lead();
        assert_eq!(v.short_title("In this town, cats"), "Cats"); assert_eq!(v.short_title("\"hey\" you"), "\"Hey\" you"); assert_eq!(v.short_title("123"), "123");
    }
    #[test] fn settings() {
        let d = Settings::read(b""); assert_eq!((d.look.as_str(), d.background.as_str(), d.chart()), ("classic", "neon", "buildings"));
        assert_eq!(Settings::read(br#"{"HideBuildings":true}"#).chart(), "none"); assert_eq!(Settings::read(br#"{"HideBuildings":true,"Chart":"graph"}"#).chart(), "graph");
    }
    #[test] fn secrets() { let p = protect(b"hello").unwrap(); assert_ne!(p, b"hello"); assert_eq!(unprotect(&p).unwrap(), b"hello"); assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") }
}
