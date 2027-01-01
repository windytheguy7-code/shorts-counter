// Small helpers over Windows: text, time, web requests, encryption, the registry.
use std::{ffi::c_void, path::Path, ptr::null_mut, time::{SystemTime, UNIX_EPOCH}};
use windows::{core::*, Win32::{Foundation::*, Globalization::*, Networking::WinHttp::*, Security::Cryptography::*, System::Registry::*, System::Time::*, UI::Shell::ShellExecuteW, UI::WindowsAndMessaging::SW_SHOWNORMAL}};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn pw(v: &[u16]) -> PCWSTR { PCWSTR(v.as_ptr()) }
pub fn from_wide(v: &[u16]) -> String { String::from_utf16_lossy(&v[..v.iter().position(|&c| c == 0).unwrap_or(v.len())]) }

/// Something the person can act on (Api) or a connection that didn't work (Net).
#[derive(Debug, Clone)]
pub enum Fail { Api(String, u32), Net }
pub fn say<T>(s: &str) -> std::result::Result<T, Fail> { Err(Fail::Api(s.into(), 0)) }
pub type Res<T> = std::result::Result<T, Fail>;
impl From<Error> for Fail { fn from(_: Error) -> Self { Fail::Net } }

pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

/// "2026-12-30T12:00:00Z" or with an offset, as seconds since 1970.
pub fn parse_time(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400); let yoe = yy - era * 400; let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * mm + 2) / 5 + d - 1;
    let mut t = (era * 146097 + doe - 719468) * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let rest = s.get(19..)?; let z = rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    if z.len() >= 6 && (z.starts_with('+') || z.starts_with('-')) {
        let o = z.get(1..3)?.parse::<i64>().ok()? * 3600 + z.get(4..6)?.parse::<i64>().ok()? * 60;
        t -= if z.starts_with('-') { -o } else { o };
    }
    Some(t)
}

fn local(t: i64) -> SYSTEMTIME {
    unsafe {
        let v = ((t + 11_644_473_600) * 10_000_000) as u64;
        let ft = FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 };
        let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        let _ = FileTimeToSystemTime(&ft, &mut u);
        let _ = SystemTimeToTzSpecificLocalTime(None, &u, &mut l);
        l
    }
}
pub fn clock(t: i64) -> String { unsafe { let l = local(t); let mut b = [0u16; 64]; GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&l), PCWSTR::null(), Some(&mut b)); from_wide(&b) } }
pub fn date(t: i64) -> String { unsafe { let l = local(t); let mut b = [0u16; 64]; GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(&l), w!("d MMM yyyy"), Some(&mut b), PCWSTR::null()); from_wide(&b) } }

/// 14341 -> "14,341", with this PC's separator.
pub fn group(n: i64) -> String {
    use std::sync::OnceLock; static SEP: OnceLock<String> = OnceLock::new();
    let sep = SEP.get_or_init(|| unsafe { let mut b = [0u16; 8]; GetLocaleInfoEx(PCWSTR::null(), LOCALE_STHOUSAND, Some(&mut b)); from_wide(&b) });
    let d = n.unsigned_abs().to_string(); let mut o = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in d.chars().enumerate() { if i > 0 && (d.len() - i) % 3 == 0 { o += sep } o.push(c) }
    o
}
pub fn count(n: i64, unit: &str) -> String { format!("{} {unit}{}", group(n), if n == 1 { "" } else { "s" }) }

pub fn open(url: &str) { unsafe { let u = wide(url); ShellExecuteW(None, w!("open"), pw(&u), None, None, SW_SHOWNORMAL); } }

pub fn escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
pub fn unescape(s: &str) -> String {
    let b = s.as_bytes(); let (mut o, mut i) = (vec![], 0);
    while i < b.len() {
        if b[i] == b'%' { if let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3; continue } }
        o.push(b[i]); i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

struct H(*mut c_void);
impl Drop for H { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }

/// Fetches a page. Any answer from the server is Ok, whatever its status.
pub fn get(url: &str, key: Option<&str>, seconds: i32) -> Res<(u32, Vec<u8>)> {
    unsafe {
        let u = wide(url);
        let mut c = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, dwExtraInfoLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&u[..u.len() - 1], 0, &mut c)?;
        let host: Vec<u16> = std::slice::from_raw_parts(c.lpszHostName.0, c.dwHostNameLength as usize).iter().copied().chain([0]).collect();
        let path = wide(&String::from_utf16_lossy(std::slice::from_raw_parts(c.lpszUrlPath.0, (c.dwUrlPathLength + c.dwExtraInfoLength) as usize)));
        let ok = |p: *mut c_void| if p.is_null() { Err(Fail::Net) } else { Ok(H(p)) };
        let s = ok(WinHttpOpen(w!("ShortsCounter"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        let ms = seconds * 1000; WinHttpSetTimeouts(s.0, ms, ms, ms, ms)?;
        let all = WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE;
        let _ = WinHttpSetOption(Some(s.0), WINHTTP_OPTION_DECOMPRESSION, Some(&all.to_ne_bytes()));
        let con = ok(WinHttpConnect(s.0, pw(&host), c.nPort, 0))?;
        let r = ok(WinHttpOpenRequest(con.0, w!("GET"), pw(&path), None, None, null_mut(), if c.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        if let Some(k) = key {
            let h = wide(&format!("X-Goog-Api-Key: {k}")); WinHttpAddRequestHeaders(r.0, &h[..h.len() - 1], WINHTTP_ADDREQ_FLAG_ADD)?;
            let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes()));   // the key only ever goes to Google
        }
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut u32 as *mut c_void), &mut n, null_mut())?;
        let (mut out, mut buf) = (vec![], vec![0u8; 16384]);
        loop {
            let mut got = 0; WinHttpReadData(r.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut got)?;
            if got == 0 { break }
            out.extend(&buf[..got as usize]); if out.len() > 64 << 20 { return Err(Fail::Net) }
        }
        Ok((code, out))
    }
}

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB { CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 } }
unsafe fn take(b: CRYPT_INTEGER_BLOB) -> Vec<u8> { let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec(); let _ = LocalFree(HLOCAL(b.pbData as *mut c_void)); v }
/// Encrypts for this Windows account only.
pub fn protect(b: &[u8]) -> Option<Vec<u8>> { unsafe { let mut o = Default::default(); CryptProtectData(&blob(b), None, None, None, None, 0, &mut o).ok()?; Some(take(o)) } }
pub fn unprotect(b: &[u8]) -> Option<Vec<u8>> { unsafe { let mut o = Default::default(); CryptUnprotectData(&blob(b), None, None, None, None, 0, &mut o).ok()?; Some(take(o)) } }
pub fn sha256(b: &[u8]) -> String {
    let mut h = [0u8; 32];
    unsafe { if BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut h).is_err() { return String::new() } }
    h.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn reg_read(key: &str, name: &str) -> Option<(u32, Vec<u8>)> {
    unsafe {
        let (k, n) = (wide(key), wide(name)); let (mut size, mut kind) = (0u32, REG_VALUE_TYPE(0));
        RegGetValueW(HKEY_CURRENT_USER, pw(&k), pw(&n), RRF_RT_ANY, None, None, Some(&mut size)).ok().ok()?;
        let mut b = vec![0u8; size as usize];
        RegGetValueW(HKEY_CURRENT_USER, pw(&k), pw(&n), RRF_RT_ANY, Some(&mut kind), Some(b.as_mut_ptr() as *mut c_void), Some(&mut size)).ok().ok()?;
        b.truncate(size as usize); Some((kind.0, b))
    }
}
pub fn reg_text(key: &str, name: &str) -> Option<String> {
    let (k, b) = reg_read(key, name)?; if k != REG_SZ.0 && k != REG_EXPAND_SZ.0 { return None }
    Some(from_wide(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
}
pub fn reg_write(key: &str, name: &str, value: Option<&str>) -> bool {
    unsafe {
        let (k, n) = (wide(key), wide(name));
        match value {
            Some(v) => { let v = wide(v); RegSetKeyValueW(HKEY_CURRENT_USER, pw(&k), pw(&n), REG_SZ.0, Some(v.as_ptr() as *const c_void), v.len() as u32 * 2).is_ok() }
            None => { let e = RegDeleteKeyValueW(HKEY_CURRENT_USER, pw(&k), pw(&n)); e.is_ok() || e == ERROR_FILE_NOT_FOUND }
        }
    }
}
pub fn exists(p: &str) -> bool { Path::new(p).is_file() }
