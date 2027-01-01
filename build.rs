// Puts the icon, version details and manifest into the exe, without needing Microsoft's resource compiler:
// it writes a small object file holding a standard Windows resource section.
use std::{env, fs, path::PathBuf};

fn w16(v: &mut Vec<u8>, x: u16) { v.extend(x.to_le_bytes()) }
fn w32(v: &mut Vec<u8>, x: u32) { v.extend(x.to_le_bytes()) }
fn wstr(v: &mut Vec<u8>, s: &str) { for c in s.encode_utf16().chain([0]) { w16(v, c) } }
fn pad(v: &mut Vec<u8>) { while v.len() % 4 != 0 { v.push(0) } }

fn node(key: &str, value: &[u8], text: bool, kids: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![];
    w16(&mut v, 0); w16(&mut v, if text { value.len() / 2 } else { value.len() } as u16); w16(&mut v, text as u16);
    wstr(&mut v, key); pad(&mut v); v.extend(value);
    for k in kids { pad(&mut v); v.extend(k) }
    let n = v.len() as u16; v[..2].copy_from_slice(&n.to_le_bytes()); v
}

fn version() -> Vec<u8> {
    let s = env::var("CARGO_PKG_VERSION").unwrap();
    let p: Vec<u32> = s.split('.').map(|x| x.parse().unwrap()).collect();
    let (hi, lo) = (p[0] << 16 | p[1], p[2] << 16);
    let mut fixed = vec![];
    for x in [0xFEEF04BD, 0x10000, hi, lo, hi, lo, 0x3F, 0, 0x40004, 1, 0, 0, 0] { w32(&mut fixed, x) }
    let text = |k: &str, t: &str| { let mut b = vec![]; wstr(&mut b, t); node(k, &b, true, &[]) };
    let full = format!("{s}.0");
    let table = node("040904B0", &[], true, &[text("FileDescription", "Shorts Counter"), text("ProductName", "Shorts Counter"), text("FileVersion", &full), text("ProductVersion", &full), text("OriginalFilename", "ShortsCounter.exe")]);
    let mut tr = vec![]; w16(&mut tr, 0x409); w16(&mut tr, 1200);
    node("VS_VERSION_INFO", &fixed, false, &[node("StringFileInfo", &[], true, &[table]), node("VarFileInfo", &[], true, &[node("Translation", &tr, false, &[])])])
}

fn main() {
    println!("cargo:rerun-if-changed=icon/app.ico"); println!("cargo:rerun-if-changed=app.manifest"); println!("cargo:rerun-if-changed=api-key.txt");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // With api-key.txt in the project, the app carries that YouTube key, so everyone who uses it can read comments.
    fs::write(out.join("key.txt"), fs::read_to_string("api-key.txt").unwrap_or_default().trim()).unwrap();

    let ico = fs::read("icon/app.ico").unwrap();
    let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut group = ico[..6].to_vec(); let mut icons = vec![];
    for i in 0..n {
        let e = &ico[6 + 16 * i..22 + 16 * i];
        let (len, at) = (u32::from_le_bytes(e[8..12].try_into().unwrap()) as usize, u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize);
        group.extend(&e[..12]); w16(&mut group, i as u16 + 1);
        icons.push((i as u32 + 1, ico[at..at + len].to_vec()));
    }
    // type -> [(id, data)], in rising order as Windows expects
    let types: Vec<(u32, Vec<(u32, Vec<u8>)>)> = vec![(3, icons), (14, vec![(1, group)]), (16, vec![(1, version())]), (24, vec![(1, fs::read("app.manifest").unwrap())])];
    let total: usize = types.iter().map(|t| t.1.len()).sum();
    let dir = |v: &mut Vec<u8>, count: usize| { for _ in 0..3 { w32(v, 0) } w16(v, 0); w16(v, count as u16) };
    let names_at = 16 + 8 * types.len(); let langs_at = names_at + types.iter().map(|t| 16 + 8 * t.1.len()).sum::<usize>();
    let entries_at = langs_at + 24 * total; let data_at = entries_at + 16 * total;
    let mut s = vec![];
    dir(&mut s, types.len());
    let mut at = names_at;
    for t in &types { w32(&mut s, t.0); w32(&mut s, 0x8000_0000 | at as u32); at += 16 + 8 * t.1.len() }
    let mut k = 0;
    for t in &types { dir(&mut s, t.1.len()); for r in &t.1 { w32(&mut s, r.0); w32(&mut s, 0x8000_0000 | (langs_at + 24 * k) as u32); k += 1 } }
    for i in 0..total { dir(&mut s, 1); w32(&mut s, 0x409); w32(&mut s, (entries_at + 16 * i) as u32) }
    let (mut data, mut fix) = (vec![], vec![]);
    for r in types.iter().flat_map(|t| &t.1) {
        while data.len() % 8 != 0 { data.push(0) }
        fix.push(s.len() as u32); w32(&mut s, (data_at + data.len()) as u32); w32(&mut s, r.1.len() as u32); w32(&mut s, 0); w32(&mut s, 0);
        data.extend(&r.1);
    }
    s.extend(data); pad(&mut s);
    let mut o = vec![];   // COFF: header, one section, its relocations, one symbol
    w16(&mut o, 0x8664); w16(&mut o, 1); w32(&mut o, 0); w32(&mut o, (60 + s.len() + 10 * fix.len()) as u32); w32(&mut o, 1); w16(&mut o, 0); w16(&mut o, 0);
    o.extend(b".rsrc\0\0\0"); w32(&mut o, 0); w32(&mut o, 0); w32(&mut o, s.len() as u32); w32(&mut o, 60); w32(&mut o, (60 + s.len()) as u32); w32(&mut o, 0); w16(&mut o, fix.len() as u16); w16(&mut o, 0); w32(&mut o, 0x4030_0040);
    o.extend(&s);
    for f in fix { w32(&mut o, f); w32(&mut o, 0); w16(&mut o, 3) }
    o.extend(b".rsrc\0\0\0"); w32(&mut o, 0); w16(&mut o, 1); w16(&mut o, 0); o.push(3); o.push(0); w32(&mut o, 4);
    let f = out.join("resources.o"); fs::write(&f, o).unwrap();
    println!("cargo:rustc-link-arg-bins={}", f.display());
}
