// What the app shows and does. Everything on screen is an Item; `layout` places them and `paint` draws them.
use crate::{access::Node, data::{self, *}, gfx::*, scene::{self, Mover, Photo, SCENES}, updater, win::*};
use std::{cell::RefCell, collections::HashSet, sync::mpsc::*, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Direct2D::*, UI::WindowsAndMessaging::*}};

const INK: u32 = 0xFFF4F2FF; const DIM: u32 = 0xFFC9C0F2; const CYAN: u32 = 0xFF6FF3FF; const PINK: u32 = 0xFFFF9ADB; const GOLD: u32 = 0xFFFFD98A; const ICE: u32 = 0xFFB9F9FF; const NIGHT: u32 = 0xFF0B0726; const EDGE: u32 = 0xFFFF7FD6;
const BARS: [u32; 6] = [0xFFFF5C6C, 0xFF3FA9FF, 0xFF7CDB8A, 0xFFFFD86B, 0xFFFF8BEF, 0xFFA98BFF];
const LIGHTS: [(&str, &str); 8] = [("#6FF3FF", "Blue"), ("#FFD27A", "Gold"), ("#FF7FD6", "Pink"), ("#7CFF9B", "Green"), ("#FF6B6B", "Red"), ("#B48CFF", "Purple"), ("#FFFFFF", "White"), ("rainbow", "Rainbow")];
const CHARTS: [(&str, &str); 3] = [("buildings", "Buildings"), ("graph", "Bar graph"), ("none", "Numbers only")];
const PLOT: f32 = 190.0; const BAR_W: f32 = 136.0;
pub const SCROLL: f32 = 17.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Videos, Shorts, Comments, Settings }
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Tab(Tab), Update, Min, Max, Close, Refresh, Channel, Key, UseChannel, Back, SaveKey, KeyBack, RemoveKey, Link(String), House(usize), Start, Small, Look(usize), Scene(usize), Picture, Dim, Chart(usize), Light(usize, usize) }
/// Things that open other windows or move this one. They run after the app's state is put away.
pub enum Later { PickPicture, PickColor(usize, u32), Warn(String), Show(SHOW_WINDOW_CMD), Close, Quit, Focus }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Zone { Street, Page, Top, Caps, Bar }
const ZONES: [Zone; 5] = [Zone::Street, Zone::Page, Zone::Top, Zone::Caps, Zone::Bar];
enum Look { Label(Text), Title(Text), Tab(&'static str, bool), TabFlat(bool), Caption(&'static str), Plain, Bright, Neon(Option<&'static str>), NeonFlat, Tile(Art, bool), Swatch(u32, bool), Switch(bool), Slider, House, Box { bg: u32, edge: u32, mine: bool }, Face(u32), Bar }
#[derive(Clone, Copy)]
enum Art { Look(bool), Scene(usize), Photo, Chart(usize) }
struct Item { zone: Zone, b: R, look: Look, act: Option<Act>, label: String, text: Option<Text>, on: bool }
impl Item { fn new(zone: Zone, b: R, look: Look) -> Item { Item { zone, b, look, act: None, label: String::new(), text: None, on: true } } }

pub enum News {
    Numbers { channel: String, live: bool, failed: bool, problem: Option<String>, got: [Option<Vec<Short>>; 2], comments: Option<std::result::Result<Vec<Comment>, String>> },
    Comments { channel: String, got: std::result::Result<Vec<Comment>, String> },
    Channel(Res<String>), KeyChecked(String, Res<()>), Update { asked: bool, got: Res<Option<updater::Release>> }, Installed(Res<()>),
}
#[derive(Clone, Copy, Default)]
struct Roll { from: i64, to: i64, since: Option<Instant> }
impl Roll { fn now(&self) -> (i64, bool) { match self.since { Some(t) if t.elapsed().as_secs_f32() < 1.4 => { let p = t.elapsed().as_secs_f64() / 1.4; (self.from + ((self.to - self.from) as f64 * (1.0 - (1.0 - p).powi(4))).round() as i64, true) } _ => (self.to, false) } } }

pub struct App {
    pub g: Gfx, pub hwnd: HWND, pub size: (f32, f32), pub scale: f32, pub motion: bool,
    back: Option<Surface>, front: Option<Surface>, movers: Vec<Mover>, photo: bool, thumb: Option<Photo>,
    items: Vec<Item>, streets: R, page: R, content: f32, pub scroll_x: f32, pub scroll_y: f32, street_w: f32,
    pub hover: Option<Act>, pub focus: Option<Act>, pub ring: bool, pub press: Option<Act>, pub drag: Option<(bool, f32)>,
    sets: [VideoSet; 2], pub settings: Settings, channel: Option<String>, key: Option<String>, shared: bool, view: usize, tab: Tab, choosing: bool, keying: bool, note: String, waiting: bool, start_note: String, picture_note: String,
    comments: Option<Vec<Comment>>, comment_problem: Option<String>,
    message: String, last: Instant, next: Instant, next_api: Instant, last_api: Option<Instant>, busy: bool, again: bool,
    totals: [Option<Roll>; 3], lit: [bool; 2], entrance: Option<Instant>, born: Instant,
    update: Option<updater::Release>, update_text: String, updating: bool, next_check: Instant,
    send: Sender<News>, pub news: Receiver<News>, pub later: Vec<Later>, pub dirty: R, bar_text: (String, String), part: i32,
}

fn hex(s: &str) -> Option<u32> { s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).map(|c| 0xFF000000 | c) }
fn scaled(c: u32, k: f32) -> u32 { let f = |s: u32| ((c >> s & 255) as f32 * k) as u32; c & 0xFF000000 | f(16) << 16 | f(8) << 8 | f(0) }
/// Rainbow runs up the tower, one color per floor.
fn rainbow(floor: usize) -> u32 {
    let h = floor as f32 * 0.6 % 6.0; let x = 1.0 - (h % 2.0 - 1.0).abs();
    let c = match h as u32 { 0 => [1.0, x, 0.0], 1 => [x, 1.0, 0.0], 2 => [0.0, 1.0, x], 3 => [0.0, x, 1.0], 4 => [x, 0.0, 1.0], _ => [1.0, 0.0, x] };
    c.iter().fold(0xFF, |a, v| a << 8 | (105.0 + 150.0 * v) as u32)
}
/// 1, 2, 5, 10, 20, 50 ...
fn round_steps() -> impl Iterator<Item = i64> { (0..18u32).flat_map(|p| [1, 2, 5].map(|m| m * 10i64.pow(p))) }
fn brief(n: i64) -> String {
    let f = |v: f64, u: &str| { let s = format!("{v:.1}"); s.strip_suffix(".0").unwrap_or(&s).to_string() + u };
    if n >= 1_000_000 { f(n as f64 / 1e6, "M") } else if n >= 10_000 { f(n as f64 / 1e3, "K") } else { group(n) }
}
fn ago(t: i64) -> String {
    let s = now() - t;
    if s < 60 { "just now".into() } else if s < 3600 { format!("{} min ago", s / 60) } else if s < 86400 { format!("{} hr ago", s / 3600) } else if s < 7 * 86400 { count(s / 86400, "day") + " ago" } else { date(t) }
}
fn up(h: f32) -> f32 { h.round() }

impl App {
    pub fn new(hwnd: HWND, motion: bool) -> Result<App> {
        startup::fix_path();
        let (send, news) = channel(); let own = load_key(); let built = built_in_key(); let mut sets = data::sets(); for s in &mut sets { s.load(); s.find_lead() }
        let t = Instant::now();
        let mut a = App { g: Gfx::new()?, hwnd, size: (960.0, 780.0), scale: 1.0, motion, back: None, front: None, movers: vec![], photo: false, thumb: None, items: vec![], streets: R::default(), page: R::default(), content: 0.0, scroll_x: 0.0, scroll_y: 0.0, street_w: 0.0,
            hover: None, focus: None, ring: false, press: None, drag: None, shared: own.is_none() && built.is_some(), key: own.or(built), sets, settings: Settings::load(), channel: load_channel(), view: 0, tab: Tab::Shorts, choosing: false, keying: false, note: String::new(), waiting: false, start_note: String::new(), picture_note: String::new(),
            comments: None, comment_problem: None, message: "Getting your numbers".into(), last: t, next: t, next_api: t, last_api: None, busy: false, again: false, totals: [None; 3], lit: [false; 2], entrance: None, born: t, update: None, update_text: "Check for updates".into(), updating: false, next_check: t,
            send, news, later: vec![], dirty: R::default(), bar_text: Default::default(), part: -1 };
        if a.settings.background == "picture" && !data::picture().is_file() { a.settings.background = "neon".into() }   // the picture is gone
        a.show_totals(); a.show_street();
        Ok(a)
    }
    fn work(&self, f: impl FnOnce() -> News + Send + 'static) {
        let (s, h) = (self.send.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || { if s.send(f()).is_ok() { unsafe { let _ = PostMessageW(HWND(h as *mut _), WM_APP, WPARAM(0), LPARAM(0)); } } });
    }

    // ---- state

    fn open(&self) -> bool { self.channel.is_some() && !self.choosing && !self.keying }
    fn own_key(&self) -> bool { self.key.is_some() && !self.shared }
    fn street_on(&self) -> bool { self.open() && matches!(self.tab, Tab::Videos | Tab::Shorts) }
    pub fn editing(&self) -> Option<bool> { if self.keying { Some(true) } else if !self.open() { Some(false) } else { None } }
    fn scene(&self) -> &'static scene::Scene { SCENES.iter().find(|s| s.id == self.settings.background).unwrap_or(&SCENES[0]) }
    fn light(&self, v: usize) -> Option<u32> {   // None = rainbow
        match self.settings.lights[v].as_deref() { Some("rainbow") => None, Some(c) if hex(c).is_some() => hex(c), _ if self.settings.chart() == "graph" => None, _ => Some(self.sets[v].light) }
    }

    pub fn go(&mut self, t: Tab) {
        if t == Tab::Comments && self.key.is_none() { return }
        if matches!(t, Tab::Videos | Tab::Shorts) { self.view = (t == Tab::Videos) as usize }
        let moved = t != self.tab; self.tab = t; self.scroll_y = 0.0; if moved { self.scroll_x = 0.0 }
        self.thumb = None; self.picture_note.clear();
        if t == Tab::Settings { self.start_note = Self::start_text() }
        self.show_totals(); if moved { self.show_street() }
        if t == Tab::Comments && self.comments.is_none() && self.key.is_some() && self.sets.iter().any(|s| !s.items.is_empty()) { self.load_comments() }
        self.layout();
    }
    fn start_text() -> String { if startup::on() && startup::blocked() { "Windows has this turned off. Turn it on in Task Manager, under Startup apps." } else { "Opens by itself when you sign in to Windows." }.into() }

    /// The Comments tab covers both kinds, so its totals do too, and the label says so.
    fn shown_sets(&self) -> Vec<usize> { if self.tab == Tab::Comments { (0..2).filter(|&i| !self.sets[i].items.is_empty()).collect() } else { vec![self.view] } }
    fn show_totals(&mut self) {
        let sets = self.shown_sets(); let all: Vec<&Short> = sets.iter().flat_map(|&i| &self.sets[i].items).collect();
        let known = if self.tab == Tab::Comments { self.sets.iter().all(|s| s.loaded) } else { self.sets[self.view].loaded };
        if all.is_empty() && !known { self.totals = [None; 3]; return }   // unknown is not the same as zero
        let sums = [Some(all.iter().map(|s| s.views).sum()), Some(all.iter().map(|s| s.likes.unwrap_or(0)).sum()), if all.is_empty() || all.iter().any(|s| s.comments.is_some()) { Some(all.iter().map(|s| s.comments.unwrap_or(0)).sum::<i64>()) } else { None }];
        for (t, n) in self.totals.iter_mut().zip(sums) {
            *t = n.map(|to| { let old = t.unwrap_or_default(); if old.to == to && t.is_some() { old } else { Roll { from: old.now().0, to, since: if self.motion { Some(Instant::now()) } else { None } } } })
        }
    }
    fn show_street(&mut self) {
        if self.sets[self.view].items.is_empty() { self.entrance = None; return }
        if !self.lit[self.view] { self.lit[self.view] = true; self.entrance = if self.motion { Some(Instant::now()) } else { None } }
        else if self.entrance.map_or(false, |t| t.elapsed().as_secs() > 2) { self.entrance = None }
    }
    fn label_views(&self) -> String { if self.totals[0].is_none() { return "views".into() } let s: Vec<_> = self.shown_sets().iter().map(|&i| count(self.sets[i].items.len() as i64, self.sets[i].unit)).collect(); format!("views on {}", if s.is_empty() { "0 Shorts".into() } else { s.join(" and ") }) }

    // ---- keeping the numbers fresh

    // Everyone with a shared key uses one daily YouTube allowance, so it asks the API every 15 minutes
    // (less for huge channels) and uses the free public feed in between.
    fn api_due(&self, asked: bool) -> bool { self.key.is_some() && (!self.shared || Instant::now() >= self.next_api || (asked && self.last_api.map_or(true, |t| t.elapsed().as_secs() >= 60))) }
    pub fn refresh(&mut self, asked: bool) {
        let Some(ch) = self.channel.clone() else { return };
        if self.busy { self.again |= asked; return }   // run once more when this check ends
        self.busy = true; let use_api = self.api_due(asked);
        if use_api { let t = Instant::now(); self.last_api = Some(t); self.next_api = t + Duration::from_secs(900 * (self.sets.iter().map(|s| s.items.len()).sum::<usize>() as u64 / 200).max(1)) }
        let (sets, key, wants) = (self.sets.clone(), self.key.clone(), !self.shared || self.tab == Tab::Comments);
        self.work(move || {
            let (mut live, mut failed, mut problem, mut got) = (false, false, None::<String>, [None, None]);
            for (i, v) in sets.iter().enumerate() {
                let r = (|| -> Res<Vec<Short>> {
                    if let (true, None, Some(k)) = (use_api, &problem, &key) {
                        match from_api(v, &ch, k) { Ok(x) => { live = true; return Ok(x) } Err(Fail::Net) => return Err(Fail::Net),
                            Err(Fail::Api(m, _)) => problem = Some("Some numbers may be out of date. ".to_string() + if m.to_lowercase().contains("quota") { "This app has used up its YouTube allowance for today. It resets at midnight Pacific time." } else { &m }) }
                    }
                    if key.is_some() && problem.is_none() && v.loaded && v.items.is_empty() { return Ok(vec![]) }
                    Ok(merge(from_feed(v, &ch)?, &v.items))
                })();
                match r { Ok(mut x) => { x.sort_by(|a, b| b.published.cmp(&a.published)); got[i] = Some(x) } Err(_) => failed = true }   // one list failing must not hide the other
            }
            let comments = if live && wants { let ids = got.iter().zip(&sets).flat_map(|(g, s)| g.as_ref().unwrap_or(&s.items)).map(|s| s.id.clone()).collect(); Some(fetch_comments(&ch, key.as_deref().unwrap(), &ids)) } else { None };
            News::Numbers { channel: ch, live, failed, problem, got, comments }
        });
        self.layout_bar();
    }
    fn load_comments(&self) {
        let (Some(ch), Some(k)) = (self.channel.clone(), self.key.clone()) else { return }; let ids: HashSet<String> = self.sets.iter().flat_map(|s| &s.items).map(|s| s.id.clone()).collect();
        self.work(move || { let got = fetch_comments(&ch, &k, &ids); News::Comments { channel: ch, got } });
    }
    fn take_comments(&mut self, c: std::result::Result<Vec<Comment>, String>) { match c { Ok(c) => { self.comments = Some(c); self.comment_problem = None } Err(e) => self.comment_problem = Some(e) } }

    pub fn hear(&mut self, n: News) {
        match n {
            News::Numbers { channel, live, failed, problem, got, comments } => {
                self.busy = false;
                if Some(&channel) != self.channel.as_ref() { self.next_api = Instant::now(); self.again = false; self.refresh(true); return }
                for (v, g) in self.sets.iter_mut().zip(got) { if let Some(g) = g { let same = v.items == g; v.items = g; v.loaded = true; if !same { v.save() } v.find_lead() } }
                self.show_totals(); self.show_street();
                match comments { Some(c) if self.key.is_some() => self.take_comments(c), _ => if problem.is_some() { self.comment_problem = problem.clone() } }
                let some = self.sets.iter().any(|s| !s.items.is_empty());
                self.message = problem.unwrap_or_else(|| if failed { (if self.key.is_none() { "YouTube's free feed is down right now. Add a key to get your numbers anyway. " } else { "YouTube isn't answering right now. " }).to_string() + if some { "Showing the last saved numbers." } else { "The app keeps trying." } } else { format!("Updated at {}.", clock(now())) });
                self.last = Instant::now(); self.next = self.last + Duration::from_secs(if live && !self.shared { 60 } else { 300 });
                self.layout(); if std::mem::take(&mut self.again) { self.refresh(true) }
            }
            News::Comments { channel, got } => if Some(&channel) == self.channel.as_ref() && self.key.is_some() { self.take_comments(got); if self.tab == Tab::Comments { self.layout() } },
            News::Channel(r) => {
                self.waiting = false;
                match r {
                    Err(Fail::Api(m, _)) => self.note = m, Err(Fail::Net) => self.note = "YouTube isn't answering. Check your internet connection, or try again in a few minutes.".into(),
                    Ok(c) => {   // Never mixes two channels' numbers or comments.
                        self.note.clear(); self.choosing = false;
                        if self.channel.as_ref() != Some(&c) {
                            for v in &mut self.sets { v.clear() } self.lit = [false; 2]; self.totals = [None; 3]; self.comments = None; self.comment_problem = None; self.next_api = Instant::now(); self.last_api = None; self.message = "Getting your numbers".into(); self.channel = Some(c);
                        }
                        self.go(Tab::Shorts); self.rebuild(); self.refresh(true);
                    }
                }
                self.layout();
            }
            News::KeyChecked(k, r) => {
                self.waiting = false;
                match r.and_then(|_| save_key(Some(&k))) {
                    Ok(()) => { self.key_changed(Some(k)) } Err(Fail::Api(m, _)) => self.note = m, Err(Fail::Net) => self.note = "Couldn't check or save the key. Check your internet connection and try again.".into(),
                }
                self.layout();
            }
            News::Update { asked, got } => {
                self.updating = false;
                match got { Ok(Some(u)) => { self.update_text = format!("Update to {}", u.version); self.update = Some(u) } Ok(None) => if asked { self.update_text = "You have the newest version".into() }, Err(_) => if asked { self.update_text = "Couldn't check. Try again".into() } }
                self.layout();
            }
            News::Installed(r) => match r {
                Ok(()) => { updater::restart(); self.later.push(Later::Quit) }
                Err(e) => { self.updating = false; self.update_text = format!("Update to {}", self.update.as_ref().map_or("", |u| &u.version)); self.layout(); self.later.push(Later::Warn(match e { Fail::Api(m, _) => m, Fail::Net => "The update couldn't be downloaded. Check your internet connection and try again.".into() })) }
            },
        }
    }
    fn key_changed(&mut self, own: Option<String>) {
        let built = built_in_key(); self.shared = own.is_none() && built.is_some(); self.key = own.or(built);
        self.comments = None; self.comment_problem = None; self.keying = false; self.note.clear();
        if self.key.is_none() { for s in self.sets.iter_mut().flat_map(|v| &mut v.items) { s.comments = None } }   // they would only go stale
        self.next_api = Instant::now(); self.last_api = None;
        self.go(Tab::Shorts); self.rebuild(); self.refresh(true);
    }
    fn check_update(&mut self, asked: bool) {
        if self.updating { return } self.updating = true; self.next_check = Instant::now() + Duration::from_secs(6 * 3600);
        if asked { self.update_text = "Checking".into(); self.layout() }
        self.work(move || News::Update { asked, got: updater::check() });
    }
    /// Once a second while on screen, and only when something is due while minimized. Returns how long until the next.
    pub fn tick(&mut self, hidden: bool) -> u32 {
        let t = Instant::now(); if t >= self.next_check { self.check_update(false) }
        if self.channel.is_some() { if t >= self.next && !self.busy { self.refresh(false) } else if !hidden { self.layout_bar(); self.countdown() } }
        if !hidden { return 1000 }
        let due = self.next.min(self.next_check).saturating_duration_since(t).as_millis() as u32; if self.channel.is_none() { 3_600_000 } else { due.clamp(1000, 3_600_000) }
    }

    // ---- doing what's asked

    pub fn act(&mut self, a: Act, typed: String) {
        match a {
            Act::Tab(t) => self.go(t), Act::Min => self.later.push(Later::Show(SW_MINIMIZE)), Act::Close => self.later.push(Later::Close),
            Act::Max => self.later.push(Later::Show(if unsafe { IsZoomed(self.hwnd).as_bool() } { SW_RESTORE } else { SW_MAXIMIZE })),
            Act::Update => if let Some(u) = self.update.clone() { if !self.updating { self.updating = true; self.update_text = "Updating".into(); self.layout(); self.work(move || News::Installed(updater::install(&u))) } } else { self.check_update(true) },
            Act::Refresh => self.refresh(true),
            Act::Channel => { self.choosing = true; self.note.clear(); self.leave() } Act::Key => { self.keying = true; self.note.clear(); self.leave() }
            Act::Back => if self.channel.is_some() { self.choosing = false; self.note.clear(); self.go(Tab::Shorts); self.rebuild() }, Act::KeyBack => { self.keying = false; self.note.clear(); if self.channel.is_some() { self.go(Tab::Shorts) } self.rebuild() }
            Act::UseChannel => if !self.waiting { if typed.trim().is_empty() { self.note = "Paste your channel link first.".into() } else { self.waiting = true; self.note = "Finding your channel".into(); let k = self.key.clone(); self.work(move || News::Channel(set_channel(&typed, k.as_deref()))) } self.layout() },
            Act::SaveKey => if !self.waiting { let k = typed.trim().to_string(); if k.is_empty() { self.note = "Paste your key first.".into() } else { self.waiting = true; self.note = "Checking your key".into(); let ch = self.channel.clone().unwrap_or_default(); self.work(move || { let r = check_key(&k, &ch); News::KeyChecked(k, r) }) } self.layout() },
            Act::RemoveKey => { let _ = save_key(None); self.key_changed(None) }
            Act::Link(u) => crate::win::open(&u), Act::House(i) => { let v = &self.sets[self.view]; if let Some(s) = v.items.get(i) { crate::win::open(&(v.link.to_string() + &escape(&s.id))) } }
            Act::Start => { let ok = startup::set(!startup::on()); self.start_note = if ok { Self::start_text() } else { "Windows didn't allow that change.".into() }; self.layout() }
            Act::Small => if startup::on() { self.settings.start_minimized ^= true; self.settings.save(); self.layout() },
            Act::Look(i) => { self.settings.look = ["classic", "city"][i].into(); self.settings.save(); self.rebuild() }
            Act::Scene(i) => { self.settings.background = SCENES.get(i).map_or("picture", |s| s.id).into(); self.settings.save(); self.rebuild() }
            Act::Picture => self.later.push(Later::PickPicture), Act::Dim => {}
            Act::Chart(i) => { self.settings.chart = Some(CHARTS[i].0.into()); self.settings.save(); self.lit = [false; 2]; self.layout() }
            Act::Light(v, i) => if let Some(l) = LIGHTS.get(i) { self.settings.lights[v] = Some(l.0.into()); self.settings.save(); self.layout() } else { self.later.push(Later::PickColor(v, self.light(v).unwrap_or(0xFFFFFFFF))) },
        }
    }
    fn leave(&mut self) { self.tab = Tab::Shorts; self.view = 0; self.scroll_y = 0.0; self.show_totals(); self.later.push(Later::Focus); self.rebuild() }
    pub fn picked_picture(&mut self, path: &str) { match scene::import_picture(&self.g, path) { Ok(()) => { self.settings.background = "picture".into(); self.settings.save(); self.thumb = None; self.picture_note.clear(); self.rebuild() } Err(_) => { self.picture_note = "That picture couldn't be opened. Try a JPG or PNG.".into(); self.layout() } } }
    pub fn picked_color(&mut self, v: usize, c: u32) { self.settings.lights[v] = Some(format!("#{:06X}", c & 0xFFFFFF)); self.settings.save(); self.layout() }
    /// Moves the picture's darkness slider to where the pointer is.
    pub fn slide(&mut self, x: Option<f32>, by: f32, done: bool) {
        if let Some(i) = self.items.iter().find(|i| i.act == Some(Act::Dim)) { let k = x.map_or(self.settings.dim + by, |x| (x - i.b.x - 8.0) / (i.b.w - 16.0) * 0.85).clamp(0.0, 0.85); if k != self.settings.dim { self.settings.dim = k; self.back = None; self.touch(self.all()) } }
        if done { self.settings.save() }
    }

    // ---- where things go

    pub fn all(&self) -> R { r(0.0, 0.0, self.size.0, self.size.1) }
    pub fn touch(&mut self, b: R) { self.dirty = self.dirty.or(&b.and(&self.all())) }
    /// Everything changed, the scenery included.
    pub fn rebuild(&mut self) { self.back = None; self.layout() }
    pub fn resized(&mut self, w: f32, h: f32, s: f32) { if (w, h, s) != (self.size.0, self.size.1, self.scale) || self.front.is_none() { self.size = (w, h); self.scale = s; self.back = None; self.front = None; self.g.forget(); self.layout() } }
    /// Lets go of every picture in memory. They are drawn again when the window comes back.
    pub fn sleep(&mut self) { self.back = None; self.front = None; self.movers = vec![]; self.thumb = None; self.g.forget() }
    fn head(&self) -> f32 { if self.settings.city() { 52.0 } else { 40.0 } }
    fn status(&self) -> (String, String) {
        let s = self.next.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64;
        let first = if self.message == "Getting your numbers" { self.message.clone() } else { format!("{} Next check in {}", self.message, if s >= 60 { format!("{} min.", (s + 59) / 60) } else { format!("{s} sec.") }) };
        let v = &self.sets[self.view]; let n = v.items.len(); if n == 0 { return (first, if v.loaded { v.empty.into() } else { String::new() }) }
        let mut t = vec![]; if self.settings.chart() == "buildings" { t.push(format!("Each lit window is {}.", count(self.per(), "view"))) }
        if self.key.is_none() { t.push("YouTube refreshes these numbers about every 15 minutes.".into()); if n >= FEED_LIMIT { t.push(format!("It only lists your newest 15 {}s.", v.unit)) } } if n > 60 { t.push("Showing your newest 60.".into()) }
        (first, t.join(" "))
    }
    fn towers(&self) -> &[Short] { let i = &self.sets[self.view].items; &i[..i.len().min(60)] }   // totals still count every one
    fn per(&self) -> i64 { let m = self.towers().iter().map(|s| s.views).max().unwrap_or(0); round_steps().find(|p| m <= p * 40).unwrap_or(1) }
    fn grid(&self) -> (i64, i64) { let m = self.towers().iter().map(|s| s.views).max().unwrap_or(0); let s = round_steps().find(|p| p * 5 >= m).unwrap_or(1); (s, ((m + s - 1) / s).max(1)) }

    fn label(&mut self, z: Zone, s: &str, t: St, x: f32, y: f32, wrap: f32) -> f32 { let l = self.g.text(s, t, wrap, 0.0); let h = up(l.h); self.items.push(Item { label: s.into(), ..Item::new(z, r(x, y, l.w, h), Look::Label(l)) }); h }
    /// A button sized to its words. Returns its width and height.
    fn button(&mut self, z: Zone, look: Look, s: &str, size: f32, x: f32, y: f32, a: Act, on: bool) -> (f32, f32) {
        let (c, px, py) = match &look { Look::Bright => (NIGHT, 10.0, 5.0), Look::NeonFlat => (CYAN, 15.0, 9.0), Look::Neon(_) => (INK, 17.0, 9.0), Look::Tab(_, on) => (if *on { NIGHT } else { 0xFFDAD4FF }, 14.0, 6.0), Look::TabFlat(on) => (if *on { ICE } else { DIM }, 12.0, 8.0), _ => (CYAN, 6.0, 5.0) };
        let t = self.g.text(s, st(size, c), 0.0, 0.0); let extra = match &look { Look::Neon(Some(_)) => 23.0, Look::Tab(..) => 21.0, _ => 0.0 };
        let b = r(x, y, t.w.ceil() + 2.0 * px + extra, up(t.h) + 2.0 * py + if matches!(look, Look::TabFlat(_)) { 2.0 } else { 0.0 });
        self.items.push(Item { act: Some(a), label: s.into(), text: Some(t), on, ..Item::new(z, b, look) }); (b.w, b.h)
    }
    fn neon(&self, icon: &'static str) -> Look { if self.settings.city() { Look::Neon(if icon.is_empty() { None } else { Some(icon) }) } else { Look::NeonFlat } }

    fn totals_height(&self) -> f32 { self.total_parts().iter().fold(0f32, |a, p| a.max(p.1.bottom())) }
    /// Which total, where, its words, and the size of its lamps.
    fn total_parts(&self) -> Vec<(usize, R, String, f32)> {
        let city = self.settings.city(); let (x0, y0) = if city { (34.0, self.head() + 14.0) } else { (36.0, self.head() + 8.0) }; let gaps = if city { [26.0, 20.0, 0.0] } else { [64.0, 52.0, 0.0] };
        let mut v: Vec<(usize, R, String, f32)> = vec![];
        for i in 0..if self.key.is_some() { 3 } else { 2 } {
            let words = match &self.totals[i] { Some(t) => group(t.now().0), None if i == 2 && self.totals[0].is_some() => "–".into(), None => "…".into() };
            let (w, h, p) = if city { let p = [9.5f32, 7.0, 7.0][i].min([400.0, 175.0, 175.0][i] / columns(&words) as f32); let (px, py) = if self.photo { (0.0, 12.0) } else { (36.0, 30.0) }; (columns(&words) as f32 * p + px, (7.0 * p + py).floor(), p) } else { let t = self.g.text(&words, st([96.0, 46.0, 46.0][i], 0).w(300), 0.0, 0.0); (t.w, up(t.h), 0.0) };
            let l = self.g.text(&self.total_label(i), st(17.0, 0), 0.0, 0.0); v.push((i, r(0.0, 0.0, w.max(l.w + if city { 2.0 } else { 0.0 }).ceil(), h + up(l.h) + if city { 9.0 } else { 0.0 }), words, p));
        }
        let (mut x, mut y, mut row) = (x0, y0, 0); let most = self.size.0 - x0;
        for k in 0..=v.len() {
            if k == v.len() || (k > row && x + v[k].1.w > most) { let tall = v[row..k].iter().fold(0f32, |a, p| a.max(p.1.h)); for p in &mut v[row..k] { p.1.y = y + tall - p.1.h } y += tall; x = x0; row = k; if k == v.len() { break } }
            v[k].1.x = x; x += v[k].1.w + gaps[v[k].0];
        }
        v
    }
    fn total_label(&self, i: usize) -> String { match i { 0 => self.label_views(), 1 => "likes".into(), _ => "comments".into() } }
    fn totals_area(&self) -> R { r(0.0, self.head(), self.size.0, self.totals_height() - self.head() + 2.0) }

    fn layout_bar(&mut self) {
        if !self.open() { return } let t = self.status(); let able = !self.busy;
        if self.bar_text == t && self.items.iter().any(|i| i.act == Some(Act::Refresh) && i.on == able) { return }
        let old = self.streets.bottom(); self.place_bar(t); if (self.streets.bottom() - old).abs() > 0.5 { self.layout() } else { self.touch(r(0.0, old, self.size.0, self.size.1 - old)) }
    }
    fn place_bar(&mut self, t: (String, String)) {
        self.items.retain(|i| i.zone != Zone::Bar); let at = self.items.len(); let (w, h) = self.size;
        let mut x = 0.0; let mut tall = 0f32; let key = if self.own_key() { "YouTube key" } else { "Add a key" };
        for (i, s, a) in [("\u{E192}", key, Act::Key), ("\u{E8AB}", "Change channel", Act::Channel), ("\u{E72C}", "Refresh now", Act::Refresh)] { let on = a != Act::Refresh || !self.busy; let look = self.neon(i); let b = self.button(Zone::Bar, look, s, 14.0, x, 0.0, a, on); x += b.0 + 10.0; tall = tall.max(b.1) }
        let left = w - 36.0 - (x - 10.0); for i in &mut self.items[at..] { i.b.x += left }
        let mid = self.items.len(); let wrap = left - 50.0; let a = self.label(Zone::Bar, &t.0, st(14.0, INK), 36.0, 0.0, wrap); let b = if t.1.is_empty() { 16.0 } else { self.label(Zone::Bar, &t.1, st(13.0, DIM), 36.0, a + 3.0, wrap) };
        let words = a + 3.0 + b; let full = tall.max(words) + 28.0; let top = h - full;
        for (k, i) in self.items[at..].iter_mut().enumerate() { i.b.y += top + 8.0 + if k < mid - at { ((full - 28.0 - tall) / 2.0).floor() } else { ((full - 28.0 - words) / 2.0).round() } }
        self.bar_text = t; self.streets.h = top - self.streets.y;
    }

    pub fn layout(&mut self) {
        self.photo = self.settings.background == "picture"; self.items.clear(); self.touch(self.all());
        let (w, h) = self.size; let (city, open) = (self.settings.city(), self.open());
        // the top: tabs on the left, window buttons on the right
        if open {
            let mut x = if city { 34.0 } else { 24.0 };
            for (t, i, s) in [(Tab::Videos, "\u{E714}", "Videos"), (Tab::Shorts, "\u{E945}", "Shorts"), (Tab::Comments, "\u{E8BD}", "Comments"), (Tab::Settings, "\u{E713}", "Settings")] {
                if t == Tab::Comments && self.key.is_none() { continue }
                let on = t == self.tab; x += self.button(Zone::Top, if city { Look::Tab(i, on) } else { Look::TabFlat(on) }, s, 15.0, x, if city { 12.0 } else { 2.0 }, Act::Tab(t), true).0;
            }
        }
        for (k, (g, a, s)) in [("\u{E921}", Act::Min, "Minimize"), ("\u{E922}", Act::Max, "Maximize or restore"), ("\u{E8BB}", Act::Close, "Close")].into_iter().enumerate() { self.items.push(Item { act: Some(a), label: s.into(), ..Item::new(Zone::Caps, r(w - 138.0 + 46.0 * k as f32, 0.0, 46.0, 34.0), Look::Caption(g)) }) }
        let n = self.items.len(); let t = self.update_text.clone(); let (bw, bh) = self.button(Zone::Caps, if self.update.is_some() { Look::Bright } else { Look::Plain }, &t, 13.0, 0.0, 0.0, Act::Update, true);
        self.items[n].b.x = w - 148.0 - bw; self.items[n].b.y = (4.0 + (30.0 - bh) / 2.0).round();

        self.streets = r(0.0, self.head(), w, h - self.head()); self.page = R::default(); self.content = 0.0; self.street_w = 0.0;
        if open { let t = self.status(); self.place_bar(t) } else { self.bar_text = Default::default() }
        if self.keying { self.key_page() } else if !open { self.welcome() } else { match self.tab { Tab::Settings => self.settings_page(), Tab::Comments => self.comments_page(), _ => self.street() } }
        self.scroll_y = self.scroll_y.clamp(0.0, (self.content - self.page.h).max(0.0)); self.scroll_x = self.scroll_x.clamp(0.0, (self.street_w - w).max(0.0));
        self.part = -1; if let Some(a) = &self.hover { if !self.items.iter().any(|i| i.act.as_ref() == Some(a)) { self.hover = None } }
    }
    fn horizon(&self) -> f32 { self.streets.bottom() - 230.0 }
    fn tower(&self, s: &Short, per: i64) -> (usize, usize, f32) { let on = ((s.views + per - 1) / per) as usize; let rows = ((on + 3) / 4).max(1); (on, rows, rows as f32 * 16.0 + if self.settings.city() { 60.0 } else { 54.0 }) }
    fn street(&mut self) {
        let hz = self.horizon(); let per = self.per(); let kind = self.settings.chart(); let graph = kind == "graph"; let none = kind == "none"; let mut x = if graph { 82.0 } else { 36.0 }; let mut v = vec![];
        for (i, s) in self.towers().iter().enumerate() {
            let (w, tall) = if graph { (BAR_W, PLOT + 22.0) } else { (122.0, if none { 0.0 } else { self.tower(s, per).2 }) };
            v.push(Item { act: Some(Act::House(i)), label: format!("{}, {}, {}", s.title, count(s.views, "view"), s.likes.map_or(String::new(), |l| count(l, "like"))), ..Item::new(Zone::Street, r(x, hz - tall, w, tall + 230.0), Look::House) });
            x += if graph { BAR_W } else { 146.0 };
        }
        self.street_w = if v.is_empty() { 0.0 } else { x - if graph { 0.0 } else { 12.0 } + 24.0 }; self.items.extend(v);
    }

    fn welcome(&mut self) {
        let z = Zone::Page; let w = (self.size.0 - 72.0).min(640.0); let mut y = self.head() + 40.0; self.page = r(0.0, 0.0, self.size.0, self.size.1);
        let t = self.g.text("Turn your Shorts into a city", st(52.0, ICE).w(300), w, 0.0); let h = up(t.h); self.items.push(Item { label: "Turn your Shorts into a city".into(), ..Item::new(z, r(36.0, y, t.w, h), Look::Title(t)) }); y += h + 14.0;
        y += self.label(z, "Every Short is a tower, and every lit window is views. The totals keep counting while the app is open.", st(17.0, INK), 36.0, y, w) + 26.0;
        y += self.label(z, "Your channel link or @handle", st(15.0, INK), 36.0, y, w) + 6.0;
        self.items.push(Item { act: None, label: "edit".into(), ..Item::new(z, r(36.0, y, w, 40.0), Look::Box { bg: NIGHT, edge: 0x996FF3FF, mine: false }) }); y += 48.0;
        let n = self.note.clone(); y += self.label(z, if n.is_empty() { " " } else { &n }, st(15.0, GOLD), 36.0, y, w) + 10.0;
        let look = self.neon(""); let (on, b) = (!self.waiting, self.button(z, look, "Show my city", 17.0, 36.0, y, Act::UseChannel, !self.waiting)); let _ = on;
        if self.channel.is_some() { self.button(z, Look::Plain, "Go back", 14.0, 46.0 + b.0, y + ((b.1 - 27.0) / 2.0).round(), Act::Back, true); } y += b.1 + 18.0;
        y += self.label(z, "Shorts Counter uses YouTube API Services. By using it you agree to the YouTube Terms of Service.", st(13.0, INK), 36.0, y, w) + 2.0;
        let mut x = 30.0; for (s, u) in [("YouTube Terms of Service", "https://www.youtube.com/t/terms".to_string()), ("Google Privacy Policy", "https://policies.google.com/privacy".into()), ("Shorts Counter privacy", format!("https://github.com/{REPO}/blob/main/PRIVACY.md"))] { x += self.button(z, Look::Plain, s, 14.0, x, y, Act::Link(u), true).0 }
        self.content = y;
    }
    fn key_page(&mut self) {
        let z = Zone::Page; let w = (self.size.0 - 72.0).min(640.0); let mut y = self.head() + 28.0; self.page = r(0.0, 0.0, self.size.0, self.size.1);
        y += self.label(z, "Use your own YouTube key", st(38.0, ICE).w(300), 36.0, y, w) + 8.0;
        y += self.label(z, if self.own_key() { "You're using your own key. Paste a new one to replace it." } else { "A free key from Google keeps your numbers coming when YouTube's free feed is down. It also adds comments and counts everything you've posted, not just your newest 15." }, st(16.0, INK), 36.0, y, w) + 4.0;
        for (s, b, u) in [("1. Sign in to Google Cloud and create a project. Any name works.", "Create a project", "https://console.cloud.google.com/projectcreate"), ("2. With that project selected, turn on YouTube Data API v3.", "Turn on YouTube", "https://console.cloud.google.com/apis/library/youtube.googleapis.com"), ("3. Choose Create credentials, then API key. Limit it to YouTube Data API v3 if Google asks, and copy it.", "Create the key", "https://console.cloud.google.com/apis/credentials")] {
            y += 12.0; y += self.label(z, s, st(16.0, INK), 36.0, y, w); y += self.button(z, Look::Plain, b, 14.0, 48.0, y, Act::Link(u.into()), true).1;
        }
        y += 12.0; y += self.label(z, "4. Paste the key here", st(16.0, INK), 36.0, y, w) + 6.0;
        self.items.push(Item { label: "edit".into(), ..Item::new(z, r(36.0, y, w, 40.0), Look::Box { bg: NIGHT, edge: 0x996FF3FF, mine: false }) }); y += 48.0;
        let n = self.note.clone(); y += self.label(z, if n.is_empty() { " " } else { &n }, st(15.0, GOLD), 36.0, y, w) + 10.0;
        let look = self.neon(""); let b = self.button(z, look, "Save key", 16.0, 36.0, y, Act::SaveKey, !self.waiting); let mid = y + ((b.1 - 27.0) / 2.0).round(); let c = self.button(z, Look::Plain, "Go back", 14.0, 46.0 + b.0, mid, Act::KeyBack, true);
        if self.own_key() { self.button(z, Look::Plain, "Remove key", 14.0, 46.0 + b.0 + c.0, mid, Act::RemoveKey, true); } y += b.1 + 14.0;
        self.label(z, "The key is stored encrypted on this PC and only sent to Google. Don't share it.", st(13.0, INK), 36.0, y, w);
    }
    pub fn edit_box(&self) -> Option<R> { self.items.iter().find(|i| i.label == "edit").map(|i| i.b) }

    fn tiles(&mut self, x: f32, y: f32, v: Vec<(String, Art, bool, Act)>) -> f32 {
        let n = v.len(); for (i, (s, art, on, a)) in v.into_iter().enumerate() { let t = self.g.text(&s, st(14.0, if on { ICE } else { INK }), 0.0, 0.0); self.items.push(Item { act: Some(a), label: s, text: Some(t), ..Item::new(Zone::Page, r(x + (i % 3) as f32 * 124.0, y + (i / 3) as f32 * 100.0, 112.0, 88.0), Look::Tile(art, on)) }) }
        ((n + 2) / 3) as f32 * 100.0
    }
    fn settings_page(&mut self) {
        let z = Zone::Page; let x = 62.0; let top = self.head() + 20.0; let mut y = top + 22.0; let on = startup::on(); let pic = self.settings.background == "picture"; let have = data::picture().is_file();
        let look = Look::Switch(on); self.switch(look, "Open when I start my PC", 17.0, x, y, Act::Start, true); y += 28.0;
        let n = self.start_note.clone(); y += self.label(z, &n, st(14.0, DIM), x + 56.0, y, 430.0) + 14.0;
        self.switch(Look::Switch(self.settings.start_minimized), "Start minimized on the taskbar", 15.0, x + 56.0, y, Act::Small, on); y += 24.0 + 28.0;
        y += self.label(z, "Look", st(17.0, INK), x, y, 0.0) + 10.0; let c = self.settings.city();
        y += self.tiles(x, y, vec![("Classic".into(), Art::Look(false), !c, Act::Look(0)), ("Neon city".into(), Art::Look(true), c, Act::Look(1))]) + 14.0;
        y += self.label(z, "Background", st(17.0, INK), x, y, 0.0) + 10.0; let now = self.scene().id;
        let mut v: Vec<_> = SCENES.iter().enumerate().map(|(i, s)| (s.name.to_string(), Art::Scene(i), !pic && s.id == now, Act::Scene(i))).collect(); if have { v.push(("Your picture".into(), Art::Photo, pic, Act::Scene(4))); if self.thumb.is_none() { self.thumb = scene::load_picture(&self.g, 112.0 * self.scale, 66.0 * self.scale) } }
        y += self.tiles(x, y, v) + 4.0;
        let look = self.neon(""); y += self.button(z, look, if have { "Choose another picture" } else { "Use your own picture" }, 14.0, x, y, Act::Picture, true).1 + 8.0;
        let n = self.picture_note.clone(); if !n.is_empty() { y += self.label(z, &n, st(14.0, GOLD), x, y, 480.0) }
        if pic { y += 22.0; y += self.label(z, "Darken the picture", st(14.0, INK), x, y, 0.0) + 4.0; self.items.push(Item { act: Some(Act::Dim), label: "Darken the picture".into(), ..Item::new(z, r(x - 4.0, y, 308.0, 26.0), Look::Slider) }); y += 26.0 }
        y += 24.0; y += self.label(z, "Show views as", st(17.0, INK), x, y, 0.0) + 10.0; let k = self.settings.chart().to_string();
        y += self.tiles(x, y, CHARTS.iter().enumerate().map(|(i, c)| (c.1.to_string(), Art::Chart(i), c.0 == k, Act::Chart(i))).collect());
        for (v, s) in ["Color for Shorts", "Color for videos"].into_iter().enumerate() {
            y += 12.0; y += self.label(z, s, st(17.0, INK), x, y, 0.0) + 10.0; let now = self.light(v); let known = LIGHTS.iter().any(|l| hex(l.0) == now);
            for i in 0..9 {
                let c = if i < 8 { hex(LIGHTS[i].0) } else { now }; let mine = if i < 8 { c == now } else { !known };
                let t = if i == 8 && known { Some(self.g.text("+", st(18.0, INK), 0.0, 0.0)) } else { None };
                self.items.push(Item { act: Some(Act::Light(v, i)), label: format!("{} lights for {}s", if i < 8 { LIGHTS[i].1 } else { "Pick any color," }, self.sets[v].unit), text: t, ..Item::new(z, r(x + i as f32 * 46.0, y, 36.0, 36.0), Look::Swatch(if i == 8 && known { 0 } else { c.unwrap_or(0) }, mine)) });
            }
            y += 42.0;
        }
        self.content = y + 18.0 - top; self.page = r(36.0, top, 560.0, self.content.min(self.streets.bottom() - 16.0 - top));
    }
    fn switch(&mut self, look: Look, s: &str, size: f32, x: f32, y: f32, a: Act, on: bool) { let t = self.g.text(s, st(size, INK), 0.0, 0.0); let b = r(x, y, 56.0 + t.w, 24.0); self.items.push(Item { act: Some(a), label: s.into(), text: Some(t), on, ..Item::new(Zone::Page, b, look) }) }

    fn comments_page(&mut self) {
        let z = Zone::Page; let top = self.totals_height().round() + 20.0; self.page = r(0.0, top, self.size.0, self.streets.bottom() - top); let wide = (self.size.0 - SCROLL).min(860.0) - 72.0; let mut y = top + 24.0;
        if let Some(p) = self.comment_problem.clone() { y += self.label(z, &p, st(14.0, GOLD), 36.0, y, wide) + 20.0 }
        let list = self.comments.take();
        match &list {
            None => if self.comment_problem.is_none() { self.label(z, "Loading comments", st(20.0, DIM), 36.0, y, wide); },
            Some(l) if l.is_empty() => { self.label(z, "No comments yet. New ones show up here.", st(20.0, INK), 36.0, y, wide); }
            Some(l) => for c in l {
                let city = self.settings.city(); let about = self.sets.iter().find_map(|v| v.items.iter().find(|s| s.id == c.video).map(|s| v.short_title(&s.title)));
                y += self.comment(c, about, 36.0, y, wide);
                for q in &c.replies { y += 12.0; if city { y += self.comment(q, None, 88.0, y, wide - 52.0) } else { let h = self.comment(q, None, 58.0, y, wide - 22.0); self.items.push(Item::new(z, r(42.0, y, 2.0, h), Look::Bar)); y += h } }
                y += 6.0; let s = if c.reply_count > c.replies.len() as i64 { format!("See all {} {} on YouTube", group(c.reply_count), if c.reply_count == 1 { "reply" } else { "replies" }) } else { "Open on YouTube".into() };
                y += self.button(z, Look::Plain, &s, 14.0, if city { 86.0 } else { 30.0 }, y, Act::Link(format!("https://www.youtube.com/watch?v={}&lc={}", escape(&c.video), escape(&c.id))), true).1 + 30.0;
            },
        }
        self.comments = list; self.content = y + 12.0 - top;
    }
    fn comment(&mut self, c: &Comment, about: Option<String>, x: f32, y: f32, wide: f32) -> f32 {
        let z = Zone::Page; let city = self.settings.city(); let mine = Some(&c.author_channel) == self.channel.as_ref(); let name = if mine { "You".to_string() } else { c.author.clone() };
        let face = if mine { 0xFFFF7FD6 } else { [0xFF6FF3FF, 0xFFFF7FD6, 0xFFFFD27A, 0xFF7CFF9B, 0xFFB48CFF, 0xFFFF8E6B][(c.author.encode_utf16().fold(5u32, |h, k| h.wrapping_mul(31).wrapping_add(k as u32)) % 6) as usize] };
        let room = if city { (wide - 52.0).min(560.0) - 36.0 } else { wide };
        let who = self.g.text(&name, st(15.0, if city { face } else if mine { PINK } else { CYAN }).w(600), 0.0, 0.0); let when_s = ago(c.published) + &about.map_or(String::new(), |a| format!(" on {a}")); let when = self.g.text(&when_s, st(13.0, DIM), room, 0.0);
        let text = self.g.text(&c.text, st(if city { 17.0 } else { 16.0 }, if city { 0xFFFFFFFF } else { INK }), room, 0.0); let likes = if c.likes > 0 { Some(self.g.text(&count(c.likes, "like"), st(13.0, PINK), 0.0, 0.0)) } else { None };
        let below = who.w + 10.0 + when.w > room; let gap = if city { 5.0 } else { 4.0 };   // a long title goes under the name
        let head = if below { up(who.h) + up(when.h) } else { up(who.h) }; let w = (if below { who.w.max(when.w) } else { who.w + 10.0 + when.w }).max(text.w).max(likes.as_ref().map_or(0.0, |l| l.w)).ceil();
        let h = head + gap + up(text.h) + likes.as_ref().map_or(0.0, |l| gap + up(l.h)); let (mut tx, mut ty, mut tall) = (x, y, h);
        if city {
            tall = h + 25.0; let bw = w + 36.0; let bx = if mine { x + wide - 52.0 - bw } else { x + 52.0 }; let fx = if mine { x + wide - 40.0 } else { x };
            self.items.push(Item::new(z, r(bx, y, bw, tall), Look::Box { bg: if mine { 0xB3561A5C } else { 0xB3241560 }, edge: 0x40FFFFFF, mine }));
            let first = name.trim_start_matches('@').chars().next().unwrap_or('?').to_uppercase().to_string(); let t = self.g.text(&first, st(19.0, NIGHT).w(600), 0.0, 0.0); self.items.push(Item { text: Some(t), ..Item::new(z, r(fx, y, 40.0, 40.0), Look::Face(face)) }); tx = bx + 17.0; ty = y + 12.0;
        }
        let whw = who.w; let whh = up(who.h); let mut put = |t: Text, s: String, x: f32, y: f32| { let h = up(t.h); self.items.push(Item { label: s, ..Item::new(z, r(x, y, t.w, h), Look::Label(t)) }); h };
        put(who, name, tx, ty); let (wx, wy) = if below { (tx, ty + whh) } else { (tx + whw + 10.0, ty) }; put(when, when_s, wx, wy); ty += head + gap; ty += put(text, c.text.clone(), tx, ty) + gap; if let Some(l) = likes { put(l, count(c.likes, "like"), tx, ty); }
        tall
    }

    // ---- finding and scrolling

    fn offset(&self, z: Zone) -> (f32, f32) { match z { Zone::Street => (-self.scroll_x, 0.0), Zone::Page => (0.0, -self.scroll_y), _ => (0.0, 0.0) } }
    fn window(&self, z: Zone) -> R { match z { Zone::Street => self.streets, Zone::Page => self.page, _ => self.all() } }
    fn place(&self, i: &Item) -> R { let o = self.offset(i.zone); r(i.b.x + o.0, i.b.y + o.1, i.b.w, i.b.h) }
    pub fn find(&self, x: f32, y: f32) -> Option<Act> { ZONES.iter().rev().find_map(|z| self.items.iter().rev().find(|i| i.zone == *z && i.act.is_some() && i.on && self.place(i).and(&self.window(*z)).has(x, y)).and_then(|i| i.act.clone())) }
    pub fn place_of(&self, a: &Act) -> Option<R> { self.items.iter().find(|i| i.act.as_ref() == Some(a)).map(|i| self.place(i).and(&self.window(i.zone))) }
    pub fn tip(&self, a: &Act) -> Option<String> { match a { Act::House(i) => self.towers().get(*i).map(|s| format!("Watch: {}", s.title)), Act::Min | Act::Max | Act::Close => self.items.iter().find(|i| i.act.as_ref() == Some(a)).map(|i| i.label.clone()), Act::Light(_, i) => Some(LIGHTS.get(*i).map_or("Pick any color", |l| l.1).into()), _ => None } }
    #[cfg(feature = "testing")]
    pub fn words(&self) -> Vec<String> { vec![format!("frames {} {}", FRAMES.get(), SPENT.get()), self.message.clone(), self.note.clone(), self.bar_text.1.clone(), self.label_views(), self.update_text.clone(), self.comment_problem.clone().unwrap_or_default(), format!("{:?}", self.totals.map(|t| t.map(|t| t.to))), format!("{} comments", self.comments.as_ref().map_or(-1, |c| c.len() as i32)), self.start_note.clone(), format!("layers {}", self.back.is_some() as u8 + self.front.is_some() as u8)] }
    /// Everything that can be used right now: what it is, its name, where it is, and whether it's on.
    pub fn controls(&self) -> Vec<(Act, String, R, Option<bool>)> {
        [Zone::Top, Zone::Page, Zone::Street, Zone::Bar, Zone::Caps].iter().flat_map(|z| self.items.iter().filter(move |i| i.zone == *z)).filter(|i| i.act.is_some() && i.on).map(|i| (i.act.clone().unwrap(), i.label.clone(), self.place(i), match i.look { Look::Tab(_, o) | Look::TabFlat(o) | Look::Tile(_, o) | Look::Swatch(_, o) | Look::Switch(o) => Some(o), _ => None })).collect()
    }
    /// Everything on screen by name, for screen readers.
    pub fn nodes(&self) -> Vec<Node> {
        let mut v = vec![]; let all = self.all(); let mut texts = 0;
        if self.open() && self.tab != Tab::Settings { let t: Vec<_> = self.totals.iter().enumerate().filter_map(|(i, t)| t.map(|t| format!("{} {}", group(t.to), self.total_label(i)))).collect(); v.push(Node { key: 1, name: if t.is_empty() { "Loading totals".into() } else { t.join(", ") }, at: self.totals_area(), act: None, state: None, usable: true, focused: false, seen: true }) }
        for z in [Zone::Top, Zone::Page, Zone::Street, Zone::Bar, Zone::Caps] { for i in self.items.iter().filter(|i| i.zone == z && !i.label.is_empty() && i.label.trim() != "" && i.label != "edit") {
            let at = self.place(i).and(&self.window(z)).and(&all); let key = if let Some(a) = &i.act { hash_str(&format!("{a:?}")) as i32 | 0x4000_0000 } else { texts += 1; 1 + texts };
            v.push(Node { key, name: i.label.clone(), at, act: i.act.clone(), state: match i.look { Look::Tab(_, o) | Look::TabFlat(o) | Look::Tile(_, o) | Look::Swatch(_, o) | Look::Switch(o) => Some(o), _ => None }, usable: i.on, focused: self.ring && i.act.is_some() && i.act == self.focus, seen: at.w > 0.0 && at.h > 0.0 })
        } }
        v
    }
    pub fn step_focus(&mut self, back: bool) {
        let v = self.controls(); if v.is_empty() { return } let n = v.len(); let at = self.focus.as_ref().and_then(|f| v.iter().position(|c| &c.0 == f));
        let k = match at { Some(i) => (i + if back { n - 1 } else { 1 }) % n, None => if back { n - 1 } else { 0 } }; self.focus = Some(v[k].0.clone()); self.ring = true; let b = v[k].2;
        if matches!(v[k].0, Act::House(_)) { if b.x < 24.0 { self.scroll_x += b.x - 24.0 } else if b.right() > self.size.0 - 24.0 { self.scroll_x += b.right() - self.size.0 + 24.0 } }
        else if self.items.iter().any(|i| i.zone == Zone::Page && i.act == self.focus) { if b.y < self.page.y + 12.0 { self.scroll_y += b.y - self.page.y - 12.0 } else if b.bottom() > self.page.bottom() - 12.0 { self.scroll_y += b.bottom() - self.page.bottom() + 12.0 } }
        self.scroll(0.0, 0.0); self.touch(self.all());
    }
    pub fn scroll(&mut self, dx: f32, dy: f32) {
        let was = (self.scroll_x, self.scroll_y); self.scroll_x = (self.scroll_x + dx).clamp(0.0, (self.street_w - self.size.0).max(0.0)); self.scroll_y = (self.scroll_y + dy).clamp(0.0, (self.content - self.page.h).max(0.0));
        if was != (self.scroll_x, self.scroll_y) { self.touch(if self.street_on() { self.streets } else { self.page }) }
    }
    pub fn wheel(&mut self, d: f32) { if self.street_on() { self.scroll(-d, 0.0) } else if self.editing().is_none() { self.scroll(0.0, -d * 0.6) } }
    /// The scroll bar: its track and its handle.
    pub fn bar(&self) -> Option<(bool, R, R)> {
        if self.street_on() && self.street_w > self.size.0 { let t = r(36.0, self.streets.bottom() - SCROLL, self.size.0 - 72.0, SCROLL); let k = t.w / self.street_w; Some((true, t, r(t.x + self.scroll_x * k, t.y, self.size.0 * k, t.h))) }
        else if self.editing().is_none() && !self.street_on() && self.content > self.page.h + 0.5 { let t = r(self.page.right() - SCROLL, self.page.y, SCROLL, self.page.h); let k = t.h / self.content; Some((false, t, r(t.x, t.y + self.scroll_y * k, t.w, (self.page.h * k).max(24.0)))) } else { None }
    }
    pub fn drag_bar(&mut self, x: f32, y: f32) { if let (Some((_, from)), Some((across, t, _))) = (self.drag, self.bar()) { if across { let to = (x - from - t.x) * self.street_w / t.w; self.scroll(to - self.scroll_x, 0.0) } else { let to = (y - from - t.y) * self.content / t.h; self.scroll(0.0, to - self.scroll_y) } } }

    // ---- movement

    fn countdown(&mut self) { if !self.street_on() { return } let p = self.part_now(); if p != self.part { let (a, b) = (p.min(self.part.max(0)) as f32 / self.scale, p.max(self.part) as f32 / self.scale); self.touch(r(a - 18.0, self.horizon() - 18.0, b - a + 36.0, 38.0)); } }
    fn part_now(&self) -> i32 { let t = (self.next - self.last).as_secs_f32().max(0.001); ((self.next.saturating_duration_since(Instant::now()).as_secs_f32() / t).clamp(0.0, 1.0) * self.size.0 * self.scale) as i32 }
    /// Moves everything one step. Returns how long until the next one, or nothing when all is still.
    pub fn animate(&mut self) -> Option<u32> {
        let mut wait = None;
        if self.totals.iter().flatten().any(|t| t.since.is_some()) { if self.open() && self.tab != Tab::Settings { self.touch(self.totals_area()) } let mut live = false; for t in self.totals.iter_mut().flatten() { if t.now().1 { live = true } else { t.since = None } } if live { wait = Some(30) } }
        if let Some(t) = self.entrance { if self.street_on() { let top = self.items.iter().filter(|i| i.zone == Zone::Street).fold(self.horizon(), |a, i| a.min(i.b.y)) - 14.0; self.touch(r(0.0, top, self.size.0, self.horizon() + 36.0 - top)) } if t.elapsed().as_millis() > 2600 { self.entrance = None } else { wait = Some(30) } }
        if self.back.is_some() { if self.movers.iter().any(|m| matches!(m, Mover::Trail { .. })) { wait = Some(30) } else if !self.movers.is_empty() && wait.is_none() { wait = Some(100) } }
        wait
    }
    /// The small patches where something in the sky moved since the last frame.
    pub fn sky_patches(&self, before: f32, t: f32) -> Vec<R> { self.movers.iter().map(|m| m.area(before, self.size.0).or(&m.area(t, self.size.0)).grow(1.5)).filter(|b| b.w < self.size.0 * 0.8).collect() }
    /// Skips to the end of any movement (used for testing).
    pub fn settle(&mut self) { self.entrance = None; for t in self.totals.iter_mut().flatten() { t.since = None } self.touch(self.all()) }
    pub fn clock(&self) -> f32 { self.born.elapsed().as_secs_f32() }

    // ---- drawing

    /// Brings the two layers up to date: the still scenery, and everything in front of it.
    pub fn draw(&mut self) {
        let (w, h) = ((self.size.0 * self.scale).round() as u32, (self.size.1 * self.scale).round() as u32); let full = self.all();
        if self.back.is_none() {
            let Ok(s) = self.g.surface(w, h, self.scale) else { return }; let pic = if self.photo { scene::load_picture(&self.g, w as f32, h as f32) } else { None };
            unsafe { s.rt.BeginDraw(); let p = P::on(&self.g, &s, full); self.movers = scene::paint(&p, self.size, self.horizon(), self.scene(), self.settings.city(), pic.as_ref().map(|p| (p, self.settings.dim)), !self.open(), self.motion); let _ = s.rt.EndDraw(None, None); }
            self.back = Some(s);
        }
        if self.front.is_none() { self.front = self.g.surface(w, h, self.scale).ok(); self.dirty = full }
        if self.dirty.w <= 0.0 { return } let Some(s) = self.front.take() else { return };
        let k = self.scale; let d = self.dirty; let (x, y) = ((d.x * k).floor() / k, (d.y * k).floor() / k); let d = r(x, y, (d.right() * k).ceil() / k - x, (d.bottom() * k).ceil() / k - y);
        unsafe { s.rt.BeginDraw(); let p = P::on(&self.g, &s, full); p.clipped(d, |p| { p.rt.Clear(None); self.paint(p) }); let _ = s.rt.EndDraw(None, None); }
        self.front = Some(s); self.part = self.part_now();
    }
    /// Puts the layers and the moving sky together for one part of the window, a strip at a time.
    pub fn compose(&self, b: (i32, i32, i32, i32), mut out: impl FnMut(&[u32], i32, i32, i32, i32)) {
        let (Some(back), Some(front)) = (&self.back, &self.front) else { return }; let (sw, sh) = (back.w as i32, back.h as i32); let (x0, y0, x1, y1) = (b.0.max(0), b.1.max(0), b.2.min(sw), b.3.min(sh)); if x1 <= x0 || y1 <= y0 { return }
        let (w, t) = ((x1 - x0) as usize, self.clock()); let tall = if self.photo { 0.0 } else { self.horizon() }; let power = if self.open() { 1.0 } else { 0.3 };
        back.read(|bp| front.read(|fp| {
            let mut buf = vec![0u32; w * 64.min((y1 - y0) as usize)]; let mut y = y0;
            while y < y1 {
                let n = 64.min(y1 - y); let strip = &mut buf[..w * n as usize];
                for k in 0..n as usize { let at = (y as usize + k) * sw as usize + x0 as usize; strip[k * w..(k + 1) * w].copy_from_slice(&bp[at..at + w]) }
                for m in &self.movers { m.paint(strip, x0, y, w as i32, n, self.scale, t, self.size.0, tall, power) }
                for k in 0..n as usize { let at = (y as usize + k) * sw as usize + x0 as usize; for (o, &f) in strip[k * w..(k + 1) * w].iter_mut().zip(&fp[at..at + w]) {
                    let a = f >> 24; if a == 255 { *o = f } else if f != 0 { let i = 255 - a; let rb = (*o & 0xFF00FF) * i + 0x800080; let g = (*o >> 8 & 0xFF) * i + 0x80; *o = 0xFF000000 | (f & 0xFFFFFF) + (((rb + (rb >> 8 & 0xFF00FF)) >> 8 & 0xFF00FF) | (((g + (g >> 8)) >> 8) << 8)) }
                } }
                out(strip, x0, y, w as i32, n); y += n;
            }
        }))
    }

    fn paint(&self, p: &P) {
        let (w, h) = self.size; let open = self.open(); let (hz, end) = (self.horizon(), self.streets.bottom());
        if self.street_on() {
            p.rect(r(0.0, hz, w, 2.0), 0x556FF3FF); let n = self.part_now() as f32 / self.scale;
            if n > 0.5 { p.glow(0, r(0.0, hz, n, 2.0).and(&p.clip.grow(20.0)), fx(CYAN, 14.0, 1.0), |p| p.rect(r(0.0, hz, n, 2.0), CYAN)) }
            p.clipped(self.streets, |p| self.paint_street(p));
        }
        if open && !self.photo { p.rect(r(0.0, end, w, h - end), NIGHT) }
        if open && self.tab == Tab::Comments { p.rect(self.page, if self.photo { 0xA00B0726 } else { NIGHT }) }
        if open && self.tab == Tab::Settings { p.round(self.page, 10.0, 0xE00B0726) }
        // over a picture there are no dark boxes, so the words carry a soft shadow instead
        let shade = |on: bool, b: R, f: &dyn Fn(&P)| if on && self.photo { p.glow(0, b, Fx { color: 0xFF05030F, blur: 7.0, depth: 1.0, power: 1.0 }, |p| f(p)) } else { f(p) };
        if p.sees(&self.page) { shade(!open, self.page, &|p| p.clipped(self.page, |p| self.paint_zone(p, Zone::Page))) }
        if open {
            let top = r(20.0, 0.0, w - 330.0, self.head());
            if self.settings.city() { let b = self.items.iter().filter(|i| i.zone == Zone::Top).fold(R::default(), |a, i| a.or(&i.b)).grow(2.0); p.round(b, 17.0, 0x40120A38); p.outline(b, 17.0, 1.0, 0x33FFFFFF) }
            if p.sees(&top) { shade(true, top, &|p| self.paint_zone(p, Zone::Top)) }
            let t = self.totals_area(); if self.tab != Tab::Settings && p.sees(&t.grow(20.0)) { shade(true, t, &|p| self.paint_totals(p)) }
            let b = r(0.0, end, w, h - end); if p.sees(&b) { shade(true, b, &|p| self.paint_zone(p, Zone::Bar)) }
        }
        let caps = r(w - 360.0, 0.0, 360.0, 40.0); if p.sees(&caps) { shade(true, caps, &|p| self.paint_zone(p, Zone::Caps)) }
        if let Some((across, _, b)) = self.bar() { let b = if across { r(b.x + 2.0, b.y + 3.0, b.w - 4.0, b.h - 6.0) } else { r(b.x + 2.0, b.y + 2.0, b.w - 4.0, b.h - 4.0) }; if p.sees(&b) { p.round(b, 4.0, if self.drag.is_some() { 0xCC6FF3FF } else { 0x886FF3FF }) } }
        if let (true, Some(a)) = (self.ring, &self.focus) { if let Some(b) = self.place_of(a) { if b.w > 0.0 && b.h > 0.0 { p.outline(b.grow(1.0), 6.0, 2.0, 0xFFFFFFFF) } } }
    }

    fn paint_totals(&self, p: &P) {
        let city = self.settings.city();
        for (i, b, words, pitch) in self.total_parts() {
            let live = self.totals[i].map_or(false, |t| t.now().1); let lh = up(self.g.text("x", st(17.0, 0), 0.0, 0.0).h); p.say(&self.total_label(i), st(17.0, INK), b.x + if city { 2.0 } else { 0.0 }, b.bottom() - lh);
            let key = if live { 0 } else { hash(&[hash_str(&words), i as u64, city as u64, self.photo as u64, (self.scale * 100.0) as u64, (b.x * 64.0) as u64, (b.y * 64.0) as u64]) };
            if city {
                let edge = [CYAN, EDGE, 0xFFFFC35C][i]; let c = columns(&words) as f32 * pitch; let (mut x, mut y) = (b.x, b.y + 8.0);
                if !self.photo { let s = r(b.x, b.y, c + 36.0, 7.0 * pitch + 30.0); p.round(s, 8.0, 0xB3080418); p.outline(s, 8.0, 2.0, edge); x += 18.0; y = b.y + 15.0 }
                let off = if self.photo { None } else { Some(0x0DFFFFFF) };
                p.glow(key, r(x, y, c, 7.0 * pitch), fx([0xFF25D8F5, 0xFFFF3DB8, 0xFFFFAE2B][i], 16.0, 1.0), |p| lamps(p, &words, x, y, pitch, [0xFF8FF7FF, PINK, GOLD][i], off));
            } else {
                let t = self.g.text(&words, st([96.0, 46.0, 46.0][i], [ICE, PINK, GOLD][i]).w(300), 0.0, 0.0);
                p.glow(key, r(b.x, b.y, t.w, t.h), fx([0xFF25D8F5, 0xFFFF3DB8, 0xFFFFAE2B][i], [28.0, 20.0, 20.0][i], 0.9), |p| p.text(&t, b.x, b.y));
            }
        }
    }

    fn paint_zone(&self, p: &P, z: Zone) { for i in self.items.iter().filter(|i| i.zone == z) { let b = self.place(i); if p.sees(&b.grow(4.0)) { if i.on { self.paint_item(p, i, b) } else { p.faded(b.grow(2.0), 0.48, None, |p| self.paint_item(p, i, b)) } } } }
    fn paint_item(&self, p: &P, i: &Item, b: R) {
        let over = i.act.is_some() && self.hover == i.act && i.on; let down = over && self.press == i.act;
        let words = |x: f32, pad: f32| if let Some(t) = &i.text { p.text(t, b.x + x, b.y + pad) }; let mid = i.text.as_ref().map_or(0.0, |t| (b.h - t.h) / 2.0); let centre = i.text.as_ref().map_or(0.0, |t| (b.w - t.w) / 2.0);
        match &i.look {
            Look::House => {}
            Look::Label(t) => p.text(t, b.x, b.y),
            Look::Title(t) => p.glow(0, b, fx(0xFF25D8F5, 24.0, 0.8), |p| p.text(t, b.x, b.y)),
            Look::Tab(icon, on) => { if *on { p.round(b, 15.0, CYAN) } else if over { p.round(b, 15.0, 0x26FFFFFF) } p.say(icon, st(13.0, if *on { NIGHT } else { 0xFFDAD4FF }).icon(), b.x + 14.0, b.y + 8.0); words(35.0, 6.0) }
            Look::TabFlat(on) => { if *on { p.rect(r(b.x, b.bottom() - 2.0, b.w, 2.0), CYAN) } if over && !*on { p.say(&i.label, st(15.0, 0xFFFFFFFF), b.x + 12.0, b.y + 8.0); } else { words(12.0, 8.0) } }
            Look::Caption(g) => { if over { p.rect(b, if i.act == Some(Act::Close) { 0xFFC42B1C } else { 0x33FFFFFF }) } let t = self.g.text(g, st(10.0, INK).icon(), 0.0, 0.0); p.text(&t, (b.x + (b.w - t.w) / 2.0).round(), (b.y + (b.h - t.h) / 2.0).round()) }
            Look::Plain => { if over { p.round(b, 5.0, if down { 0x556FF3FF } else { 0x336FF3FF }) } words(6.0, 5.0) }
            Look::Bright => { p.round(b, 5.0, if over { 0xFFFFFFFF } else { CYAN }); words(10.0, 5.0) }
            Look::NeonFlat => { p.round(b, 6.0, if down { 0x606FF3FF } else if over { 0x406FF3FF } else { 0x99141A40 }); p.outline(b, 6.0, 1.0, 0x996FF3FF); words(15.0, 9.0) }
            Look::Neon(icon) => { p.round(b, 18.0, if down { 0x606FF3FF } else if over { 0x406FF3FF } else { 0x99141A40 }); p.outline(b, 18.0, 1.0, 0x556FF3FF); if let Some(g) = icon { p.say(g, st(14.0, CYAN).icon(), b.x + 17.0, b.y + 11.0); words(40.0, 9.0) } else { words(17.0, 9.0) } }
            Look::Switch(on) => { let s = r(b.x, b.y, 44.0, 24.0); p.round(s, 12.0, if *on { CYAN } else { 0xFF2B1B66 }); p.outline(s, 12.0, 1.0, if *on { CYAN } else { 0xFF8C7FD0 }); p.circle(b.x + if *on { 32.0 } else { 12.0 }, b.y + 12.0, 8.0, if *on { NIGHT } else { DIM }); words(56.0, mid) }
            Look::Slider => { let (x, y, w) = (b.x + 8.0, b.y + 13.0, b.w - 16.0); let k = self.settings.dim / 0.85; p.round(r(x, y - 2.0, w, 4.0), 2.0, 0xFF3A2A7A); p.round(r(x, y - 2.0, w * k, 4.0), 2.0, CYAN); p.circle(x + w * k, y, if over { 9.0 } else { 8.0 }, 0xFFFFFFFF) }
            Look::Swatch(c, on) => { if *c != 0 { p.round(b, 6.0, *c) } else if i.text.is_none() { p.round_with(b, 6.0, &p.blend((b.x, 0.0), (b.right(), 0.0), &(0..9).map(|n| (n as f32 / 8.0, rainbow(n))).collect::<Vec<_>>())) } p.outline(b, 6.0, 3.0, if *on { 0xFFFFFFFF } else if over { 0xAAFFFFFF } else { 0x44FFFFFF }); words(centre, mid) }
            Look::Tile(art, on) => { let t = r(b.x, b.y, 112.0, 66.0); self.paint_art(p, *art, t); p.outline(t, 6.0, 2.0, if *on { CYAN } else if over { 0xAAFFFFFF } else { 0x55FFFFFF }); words(2.0, 71.0) }
            Look::Box { bg, edge, mine } => if i.label == "edit" { p.rect(b, *bg); p.outline(b, 0.0, 1.0, *edge) } else { let g = bubble(p, b.grow(-0.5), *mine); p.shape(&g, &p.solid(*bg), Some((*edge, 1.0))) },
            Look::Face(c) => { p.circle(b.x + 20.0, b.y + 20.0, 20.0, *c); words(centre, mid) }
            Look::Bar => p.rect(b, 0xFF664FD0),
        }
    }

    // Little drawings for the tiles in Settings.
    fn paint_art(&self, p: &P, art: Art, b: R) {
        if !p.sees(&b) { return } let g = unsafe { p.g.d2d.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: b.d2(), radiusX: 6.0, radiusY: 6.0 }).unwrap() };
        unsafe {
            let m: ID2D1Geometry = g.cast().unwrap(); let l = D2D1_LAYER_PARAMETERS { contentBounds: b.d2(), geometricMask: std::mem::ManuallyDrop::new(Some(m)), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: shift(0.0, 0.0), opacity: 1.0, ..Default::default() };
            p.rt.PushLayer(&l, None); drop(std::mem::ManuallyDrop::into_inner(l.geometricMask));
        }
        match art {
            Art::Scene(i) => p.fill(b, &scene::sky_brush(p, &SCENES[i], b)),
            Art::Photo => if let Some(t) = &self.thumb { let k = (b.w / t.w as f32).max(b.h / t.h as f32); let (w, h) = (t.w as f32 * k, t.h as f32 * k); p.pixels(&t.px, t.w, t.h, r(b.x + (b.w - w) / 2.0, b.y + (b.h - h) / 2.0, w, h)) },
            Art::Look(city) => p.moved(shift(b.x, b.y), |p| {
                let f = r(0.0, 0.0, 112.0, 66.0); p.fill(f, &scene::sky_brush(p, &SCENES[0], f));
                if city { for q in [r(4.0, 30.0, 14.0, 30.0), r(40.0, 24.0, 12.0, 36.0), r(74.0, 32.0, 16.0, 28.0), r(96.0, 26.0, 12.0, 34.0)] { p.rect(q, 0x805A2AA6) } let s = r(6.0, 6.0, 40.0, 14.0); p.round(s, 2.0, 0xFF080418); p.outline(s, 2.0, 1.0, CYAN); for i in 0..7 { for k in 0..3 { if (i * 3 + k * 5) % 4 != 1 { p.circle(11.0 + i as f32 * 5.0, 9.5 + k as f32 * 3.6, 1.3, 0xFF8FF7FF) } } } } else { p.say("123", st(17.0, ICE).w(300), 7.0, 3.0); }
                for (x, y) in [(18.0, 38.0), (56.0, 30.0)] {
                    if city { p.shape(&p.poly(&[(x, y), (x + 5.0, y - 4.0), (x + 27.0, y - 4.0), (x + 27.0, 60.0), (x + 22.0, 60.0), (x + 22.0, y)]).cast().unwrap(), &p.solid(0xFF4A2AA6), Some((EDGE, 1.0))) }
                    let t = r(x, y, 22.0, 60.0 - y); p.rect(t, 0xFF150A3C); p.outline(t.grow(0.5), 0.0, 1.0, EDGE); let mut wy = y + 5.0; while wy < 57.0 { for c in 0..3 { p.rect(r(x + 3.0 + c as f32 * 6.0, wy, 4.0, 3.0), CYAN) } wy += 6.0 }
                }
                p.rect(r(0.0, 60.0, 112.0, 6.0), NIGHT); p.rect(r(0.0, 59.5, 112.0, 1.0), CYAN);
            }),
            Art::Chart(k) => p.moved(shift(b.x, b.y), |p| {
                p.rect(r(0.0, 0.0, 112.0, 66.0), 0xFF1B0E4A);
                match k {
                    1 => { for i in 0..4 { p.rect(r(16.0, 10.0 + i as f32 * 12.0, 86.0, 1.0), 0x40FFFFFF) } for (i, t) in [38.0, 30.0, 20.0, 44.0, 26.0].into_iter().enumerate() { p.rect(r(20.0 + i as f32 * 16.0, 58.0 - t, 16.0, t), BARS[i]) } p.rect(r(15.0, 8.0, 1.5, 51.0), DIM) }
                    0 => for (x, y) in [(16.0, 34.0), (45.0, 20.0), (74.0, 28.0)] { let t = r(x, y, 22.0, 58.0 - y); p.rect(t, 0xFF150A3C); p.outline(t.grow(0.5), 0.0, 1.0, EDGE); let mut wy = y + 5.0; while wy < 55.0 { for c in 0..3 { p.rect(r(x + 3.0 + c as f32 * 6.0, wy, 4.0, 3.0), CYAN) } wy += 6.0 } },
                    _ => for i in 0..3 { let x = 16.0 + i as f32 * 29.0; p.rect(r(x, 22.0, 20.0, 5.0), ICE); p.rect(r(x, 32.0, 14.0, 3.0), PINK); p.rect(r(x, 40.0, 20.0, 3.0), DIM) },
                }
                p.rect(r(0.0, 58.0, 112.0, 1.0), CYAN);
            }),
        }
        unsafe { p.rt.PopLayer() }
    }

    // ---- the street

    /// How far along something is that starts after `wait` and lasts `long` milliseconds.
    fn grown(&self, wait: f32, long: f32) -> f32 { self.entrance.map_or(1.0, |t| ((t.elapsed().as_secs_f32() * 1000.0 - wait) / long).clamp(0.0, 1.0)) }
    fn paint_street(&self, p: &P) {
        let hz = self.horizon(); let v = &self.sets[self.view]; let kind = self.settings.chart(); let graph = kind == "graph"; let per = self.per(); let (step, lines) = self.grid(); let light = self.light(self.view); let city = self.settings.city(); let base = hz - PLOT;
        let soft = |b: R, f: &dyn Fn(&P)| if self.photo { p.glow(0, b, Fx { color: 0xFF05030F, blur: 7.0, depth: 1.0, power: 1.0 }, |p| f(p)) } else { f(p) };
        if graph && !self.towers().is_empty() {
            let x = 24.0 - self.scroll_x; if p.sees(&r(x, base - 12.0, 60.0, PLOT + 14.0)) {
                soft(r(x, base - 10.0, 50.0, PLOT + 12.0), &|p| for i in 0..=lines { let t = self.g.text(&brief(step * i), st(13.0, INK), 0.0, 0.0); p.text(&t, x + 48.0 - t.w, hz - PLOT * i as f32 / lines as f32 - if i == 0 { 17.0 } else { 8.0 }) });
                p.line(x + 57.0, base - 6.0, x + 57.0, hz, 1.5, &p.solid(INK));
            }
        }
        for (n, i) in self.items.iter().filter(|i| i.zone == Zone::Street).enumerate() {
            let b = self.place(i); if !p.sees(&b.grow(14.0)) { continue } let s = &self.towers()[n]; let wait = n.min(10) as f32 * 70.0;
            if self.hover == i.act && self.hover.is_some() { p.round_with(b, 8.0, &p.blend((0.0, b.y), (0.0, b.bottom()), &[(0.0, 0x006FF3FF), (0.6, 0x386FF3FF), (1.0, 0x006FF3FF)])) }
            if graph {
                for k in 1..=lines { let y = hz - PLOT * k as f32 / lines as f32; p.line(b.x, y, b.right(), y, 1.0, &p.solid(0x55FFFFFF)) }
                let c = light.unwrap_or(BARS[n % 6]); let odd = light.is_some() && n % 2 == 1; let (hi, lo) = if odd { (scaled(c, 0.8), scaled(c, 0.62)) } else { (c, scaled(c, 0.8)) };   // one color still needs to show where each bar ends
                let tall = if s.views == 0 { 0.0 } else { (PLOT * s.views as f32 / (step * lines) as f32).max(3.0) } * (1.0 - (1.0 - self.grown(wait, 650.0)).powi(3)); let t = r(b.x, hz - tall, BAR_W, tall); if tall > 0.0 { p.fill(t, &p.down(t, &[hi, lo])) }
            } else if kind == "buildings" {
                let (on, rows, tall) = self.tower(s, per); let top = hz - tall;
                let draw = |p: &P| {
                    let (gx, gy) = if city { city_tower(p, s, b.x, top, rows); (b.x + 8.0, top + 54.0) } else { classic_tower(p, b.x, top, hz); (b.x + 8.0, top + 48.0) };
                    let area = r(gx, gy, 80.0, rows as f32 * 16.0); let moving = self.entrance.is_some() && self.grown(wait + on as f32 * 28.0, 180.0) < 1.0;
                    let grid = |p: &P| for k in 0..rows * 4 {
                        let up = (rows - 1 - k / 4) * 4 + k % 4; let w = if city { 18.0 } else { 20.0 }; let c = r(gx + (k % 4) as f32 * w + (w - 12.0) / 2.0, gy + (k / 4) as f32 * 16.0 + 3.0, 12.0, 10.0);   // lit from the ground floor up
                        p.rect(c, 0x307F6FE0); if up < on { let f = if moving { self.grown(wait + up as f32 * 28.0, 180.0) } else { 1.0 }; if f > 0.0 { p.rect(c, fade(light.unwrap_or_else(|| rainbow(up / 4)), f)) } }
                    };
                    let glow = match light { None => 0xFFB48CFF, Some(c) if c == v.light => v.glow, Some(c) => c };
                    if n < 30 { p.glow(if moving { 0 } else { hash(&[on as u64, rows as u64, light.unwrap_or(1) as u64, glow as u64, city as u64, (b.x * self.scale).fract().to_bits() as u64, (top * self.scale).fract().to_bits() as u64]) }, area, fx(glow, 12.0, 1.0), |p| grid(p)) } else { grid(p) }   // blur is costly, so only the newest towers glow
                };
                draw(p);
                // wet-street reflection: the bottom of the tower, flipped and faded out
                let m = r(b.x, hz, if city { 102.0 } else { 96.0 }, 34.0);
                if p.sees(&m) { p.clipped(m, |p| p.faded(m, 1.0, Some(&p.blend((0.0, hz), (0.0, hz + 34.0), &[(0.0, 0x82000000), (1.0, 0)])), |p| p.moved(windows::Foundation::Numerics::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: -1.0, M31: 0.0, M32: 2.0 * hz + 3.0 }, |p| draw(p)))) }
            }
            let (x, y) = (b.x + if graph { 8.0 } else { 0.0 }, hz + if graph { 6.0 } else { 34.0 }); let words = r(x, y, if graph { 122.0 } else { b.w }, 230.0 - (y - hz));
            if p.sees(&words) { soft(words, &|p| self.paint_words(p, s, v, x, y, words.w, city)) }
        }
    }
    fn paint_words(&self, p: &P, s: &Short, v: &VideoSet, x: f32, mut y: f32, w: f32, city: bool) {
        if city {
            y += 6.0; y += up(p.say(&group(s.views), st(26.0, ICE).w(300), x, y).1) - 2.0; y += up(p.say(if s.views == 1 { "view" } else { "views" }, st(13.0, INK), x, y).1) + 7.0; let mut sx = x; let mut tall = 0.0;
            for (g, n, c) in [("\u{EB52}", s.likes, PINK), ("\u{E8BD}", s.comments, GOLD)] { if let Some(n) = n { sx += p.say(g, st(12.0, c).icon(), sx, y + 3.0).0 + 5.0; let t = p.say(&group(n), st(15.0, c), sx, y); sx += t.0 + 14.0; tall = up(t.1) } } y += tall;
        } else {
            y += 12.0; y += up(p.say(&count(s.views, "view"), st(18.0, ICE).w(600), x, y).1); y += 3.0; y += if let Some(l) = s.likes { up(p.say(&count(l, "like"), st(14.0, PINK), x, y).1) } else { 17.0 }; if let Some(c) = s.comments { y += 3.0; y += up(p.say(&count(c, "comment"), st(14.0, GOLD), x, y).1) }
        }
        p.text(&self.g.text(&v.short_title(&s.title), st(13.0, INK), w, 70.0), x, y + 8.0);
    }
}
fn fetch_comments(ch: &str, k: &str, ids: &HashSet<String>) -> std::result::Result<Vec<Comment>, String> { get_comments(ch, k, ids).map_err(|e| match e { Fail::Api(m, _) => format!("Couldn't load comments. {m}"), Fail::Net => "Couldn't load comments. Check your internet connection.".into() }) }

fn bubble(p: &P, b: R, mine: bool) -> ID2D1Geometry {
    unsafe {
        let g = p.g.d2d.CreatePathGeometry().unwrap(); let s = g.Open().unwrap(); let (tl, tr) = if mine { (16.0, 4.0) } else { (4.0, 16.0) }; let q = 16.0;
        let arc = |x: f32, y: f32, k: f32| s.AddArc(&D2D1_ARC_SEGMENT { point: v2(x, y), size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F { width: k, height: k }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: D2D1_ARC_SIZE_SMALL });
        s.BeginFigure(v2(b.x + tl, b.y), windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_FILLED); s.AddLine(v2(b.right() - tr, b.y)); arc(b.right(), b.y + tr, tr); s.AddLine(v2(b.right(), b.bottom() - q)); arc(b.right() - q, b.bottom(), q); s.AddLine(v2(b.x + q, b.bottom())); arc(b.x, b.bottom() - q, q); s.AddLine(v2(b.x, b.y + tl)); arc(b.x + tl, b.y, tl);
        s.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_CLOSED); s.Close().unwrap(); g.cast().unwrap()
    }
}
fn classic_tower(p: &P, x: f32, y: f32, hz: f32) {
    p.rect(r(x + 70.0, y, 2.0, 22.0), EDGE); let q = y + 22.0; p.rect(r(x, q + 17.0, 96.0, hz - q - 17.0), 0xFF150A3C);
    p.shape(&p.poly(&[(x + 0.5, q + 17.5), (x + 0.5, q + 12.0), (x + 58.0, q + 0.5), (x + 95.5, q + 0.5), (x + 95.5, q + 17.5)]).cast().unwrap(), &p.solid(0xFF150A3C), Some((EDGE, 1.0)));
    p.rect(r(x, q + 17.0, 1.0, hz - q - 17.0), EDGE); p.rect(r(x + 95.0, q + 17.0, 1.0, hz - q - 17.0), EDGE);
}
fn city_tower(p: &P, s: &Short, x: f32, y: f32, rows: usize) {
    let (top, end) = (46.0, rows as f32 * 16.0 + 60.0); let edge = Some((EDGE, 1.0));
    let shape = |v: &[(f32, f32)], a: u32, b: u32| { let v: Vec<_> = v.iter().map(|q| (q.0 + x, q.1 + y)).collect(); let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q.1), m.1.max(q.1))); p.shape(&p.poly(&v).cast().unwrap(), &p.blend((0.0, lo), (0.0, hi), &[(0.0, a), (1.0, b)]), edge) };
    let (w1, w2, flat) = (0xFF2A1670, 0xFF10072F, 0xFF4A2AA6);
    match s.id.encode_utf16().fold(7u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32)) % 4 {
        0 => { shape(&[(20.0, 34.0), (62.0, 34.0), (62.0, top), (20.0, top)], w1, w2); shape(&[(62.0, 34.0), (72.0, 28.0), (72.0, 40.0), (62.0, top)], 0xFF3B1F8A, 0xFF3B1F8A); shape(&[(20.0, 34.0), (30.0, 28.0), (72.0, 28.0), (62.0, 34.0)], flat, flat) }
        1 => shape(&[(41.0, 6.0), (46.0, top - 5.0), (36.0, top - 5.0)], w1, w2),
        2 => { let v: Vec<_> = (0..=32).map(|i| { let a = std::f32::consts::PI * (1.0 - i as f32 / 32.0); (44.0 + 30.0 * a.cos(), top - 3.0 - 26.0 * a.sin()) }).collect(); shape(&v, w1, w2) }
        _ => { let c = p.solid(EDGE); p.line(x + 24.0, y + 14.0, x + 24.0, y + top - 3.0, 2.0, &c); p.line(x + 34.0, y + 24.0, x + 34.0, y + top - 3.0, 2.0, &c); p.glow(hash(&[99, (x * p.s).fract().to_bits() as u64]), r(x + 21.0, y + 9.0, 6.0, 6.0), fx(0xFFFF5C7A, 12.0, 1.0), |p| p.circle(x + 24.0, y + 12.0, 3.0, 0xFFFF5C7A)) }
    }
    shape(&[(0.0, top), (14.0, top - 9.0), (98.0, top - 9.0), (84.0, top)], flat, flat); shape(&[(84.0, top), (98.0, top - 9.0), (98.0, end), (84.0, end)], 0xFF3B1F8A, 0xFF1A0B48); shape(&[(0.0, top), (84.0, top), (84.0, end), (0.0, end)], w1, w2);
}

// A dot-matrix sign: every character is 5 x 7 little lamps, one byte a row.
fn glyph(c: char) -> (usize, [u8; 7]) {
    match c {
        '0' => (5, [14, 17, 19, 21, 25, 17, 14]), '1' => (5, [4, 12, 4, 4, 4, 4, 14]), '2' => (5, [14, 17, 1, 6, 8, 16, 31]), '3' => (5, [30, 1, 1, 14, 1, 1, 30]), '4' => (5, [2, 6, 10, 18, 31, 2, 2]), '5' => (5, [31, 16, 30, 1, 1, 17, 14]), '6' => (5, [6, 8, 16, 30, 17, 17, 14]), '7' => (5, [31, 1, 2, 4, 8, 8, 8]), '8' => (5, [14, 17, 17, 14, 17, 17, 14]), '9' => (5, [14, 17, 17, 15, 1, 2, 12]),
        ',' => (2, [0, 0, 0, 0, 1, 1, 2]), '.' => (1, [0, 0, 0, 0, 0, 0, 1]), '–' => (3, [0, 0, 0, 7, 0, 0, 0]), '…' => (5, [0, 0, 0, 0, 0, 0, 21]), _ => (2, [0; 7]),
    }
}
fn columns(s: &str) -> usize { s.chars().map(|c| glyph(c).0 + 1).sum::<usize>().max(2) - 1 }
fn lamps(p: &P, s: &str, x: f32, y: f32, pitch: f32, on: u32, off: Option<u32>) {
    let (lit, dark) = (p.solid(on), off.map(|c| p.solid(c))); let mut at = 0; let total = columns(s);
    let dot = |c: usize, row: usize, l: bool| { let b = if l { Some(&lit) } else { dark.as_ref() }; if let Some(b) = b { unsafe { p.rt.FillEllipse(&D2D1_ELLIPSE { point: v2(x + (c as f32 + 0.5) * pitch, y + (row as f32 + 0.5) * pitch), radiusX: pitch * 0.4, radiusY: pitch * 0.4 }, b) } } };
    for ch in s.chars() { let (w, g) = glyph(ch); for row in 0..7 { for c in 0..=w { if at + c < total { dot(at + c, row, c < w && g[row] >> (w - 1 - c) & 1 == 1) } } } at += w + 1 }
}

#[cfg(feature = "testing")]
thread_local! { pub static FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; pub static SPENT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
thread_local! { pub static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn steps() { let s: Vec<_> = round_steps().take(7).collect(); assert_eq!(s, [1, 2, 5, 10, 20, 50, 100]) }
    #[test] fn brief_numbers() { assert_eq!((brief(500).as_str(), brief(12_500).as_str(), brief(20_000).as_str(), brief(3_000_000).as_str()), ("500", "12.5K", "20K", "3M")) }
    #[test] fn colors() { assert_eq!(hex("#6FF3FF"), Some(0xFF6FF3FF)); assert_eq!(hex("red"), None); assert_eq!(rainbow(0), 0xFFFF6969) }
}
