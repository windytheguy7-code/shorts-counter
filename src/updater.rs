// Finds the newest GitHub release and, when the person asks, swaps this exe for it.
use crate::{data::places, win::*};
use std::{fs, io::ErrorKind, path::PathBuf};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub fn exe() -> PathBuf { std::env::current_exe().unwrap_or_default() }
#[derive(Clone, Debug)]
pub struct Release { pub version: String, url: String, sha256: Option<String> }

fn parts(s: &str) -> Option<[u32; 3]> { let v: Option<Vec<u32>> = s.split('.').map(|p| p.parse().ok()).collect(); v?.try_into().ok() }

/// None when this is already the newest version.
pub fn check() -> Res<Option<Release>> {
    let (code, b) = get(&places().latest, None, 30)?;
    if code == 404 { return Ok(None) }   // nothing released yet
    if code != 200 { return Err(Fail::Net) }
    let d: serde_json::Value = serde_json::from_slice(&b).map_err(|_| Fail::Net)?;
    let tag = d["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if !matches!((parts(&tag), parts(CURRENT)), (Some(n), Some(c)) if n > c) { return Ok(None) }
    Ok(d["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == "ShortsCounter.exe")).map(|a| Release { version: tag, url: a["browser_download_url"].as_str().unwrap_or("").into(), sha256: a["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).map(String::from) }))
}

pub fn install(r: &Release) -> Res<()> {
    let want = match &r.sha256 { Some(s) if r.url.starts_with(&places().download) => s, _ => return say("The update couldn't be checked, so it wasn't installed.") };
    let (code, data) = get(&r.url, None, 120)?;
    if code != 200 { return Err(Fail::Net) }
    if !sha256(&data).eq_ignore_ascii_case(want) { return say("The update didn't download correctly, so it wasn't installed. Try again.") }
    let exe = exe(); let with = |s: &str| { let mut p = exe.clone().into_os_string(); p.push(s); PathBuf::from(p) };
    let (fresh, old) = (with(".new"), with(&format!(".{:08x}.old", now() as u32 ^ std::process::id())));
    let swap = || -> std::io::Result<()> {
        fs::write(&fresh, &data)?;
        fs::rename(&exe, &old)?;   // Windows lets a running exe be renamed, but not overwritten
        fs::rename(&fresh, &exe).inspect_err(|_| { let _ = fs::rename(&old, &exe); })
    };
    swap().or_else(|e| say(if e.kind() == ErrorKind::PermissionDenied { "Windows won't let the app change its own folder. Move it somewhere like Documents and try again." } else { "The update couldn't be saved. Check your free disk space and try again." }))
}
pub fn restart() { let _ = std::process::Command::new(exe()).spawn(); }

pub fn clean_up() {
    let e = exe(); let (Some(dir), Some(name)) = (e.parent(), e.file_name().and_then(|n| n.to_str())) else { return };
    for f in fs::read_dir(dir).into_iter().flatten().flatten() { if let Some(n) = f.file_name().to_str() { if n.starts_with(&format!("{name}.")) && n.ends_with(".old") { let _ = fs::remove_file(f.path()); } } }
}
