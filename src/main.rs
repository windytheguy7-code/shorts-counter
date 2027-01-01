// Shorts Counter: a YouTube channel's views, likes and comments as a neon skyline.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod access; mod app; mod data; mod gfx; mod scene; mod updater; mod win;
use app::*;
use gfx::{r, R};
use std::{cell::Cell, mem::size_of, sync::OnceLock};
use win::*;
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Com::*, Threading::*, LibraryLoader::GetModuleHandleW}, UI::{Accessibility::UiaRootObjectId, Controls::{Dialogs::*, *}, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

const WM_USER_PRESS: u32 = WM_APP + 1; const WM_USER_FOCUS: u32 = WM_APP + 2;
const TICK: usize = 1; const MOVE: usize = 2; const SHOT: usize = 3;
thread_local! { static EDIT: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) }; static TIP: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) }; static FONT: Cell<HFONT> = const { Cell::new(HFONT(std::ptr::null_mut())) }; static SECRET: Cell<bool> = const { Cell::new(false) }; static SEEN: Cell<f32> = const { Cell::new(0.0) }; static FIRST: Cell<bool> = const { Cell::new(true) }; }
static SNAP: OnceLock<String> = OnceLock::new();

/// Runs with the app's state, then does whatever had to wait until it was put away.
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    let (out, later) = APP.with(|a| { let mut a = a.try_borrow_mut().ok()?; let a = a.as_mut()?; let o = f(a); Some((o, std::mem::take(&mut a.later))) })?;
    sync(); for l in later { do_later(l) } Some(out)
}
fn hwnd() -> HWND { APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| a.hwnd))).unwrap_or_default() }

/// Keeps the text box in step with the page, and asks Windows to repaint what changed.
fn sync() {
    unsafe {
        let Some((h, want, b, s, d, face)) = APP.with(|a| { let mut a = a.try_borrow_mut().ok()?; let a = a.as_mut()?; let d = a.dirty; Some((a.hwnd, a.editing(), a.edit_box(), a.scale, d, a.g.face().to_vec())) }) else { return };
        if d.w > 0.0 && !IsIconic(h).as_bool() { let q = RECT { left: (d.x * s).floor() as i32, top: (d.y * s).floor() as i32, right: (d.right() * s).ceil() as i32, bottom: (d.bottom() * s).ceil() as i32 }; let _ = InvalidateRect(h, Some(&q), false); wake(h); }
        let e = EDIT.get();
        match (want, b) {
            (Some(secret), Some(b)) => {
                if !e.is_invalid() && SECRET.get() != secret { let _ = DestroyWindow(e); EDIT.set(HWND::default()) }
                let lh = 22.0; let q = [b.x + 11.0, b.y + (b.h - lh) / 2.0, b.w - 22.0, lh].map(|v| (v * s).round() as i32);
                if EDIT.get().is_invalid() {
                    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_AUTOHSCROLL | if secret { ES_PASSWORD } else { 0 }) as u32);
                    let e = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), if secret { w!("Your YouTube key") } else { w!("Your channel link or @handle") }, style, q[0], q[1], q[2], q[3], h, HMENU(7 as _), GetModuleHandleW(None).unwrap(), None).unwrap_or_default();
                    let _ = SetWindowTextW(e, w!("")); let f = CreateFontW(-(18.0 * s).round() as i32, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, pw(&face)); SendMessageW(e, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1)); let old = FONT.replace(f); if !old.is_invalid() { let _ = DeleteObject(old); }
                    SendMessageW(e, EM_LIMITTEXT, WPARAM(200), LPARAM(0)); EDIT.set(e); SECRET.set(secret); give_focus(e);
                } else { let _ = MoveWindow(e, q[0], q[1], q[2], q[3], true); }
            }
            _ => if !e.is_invalid() { EDIT.set(HWND::default()); let _ = DestroyWindow(e); give_focus(h); },
        }
    }
}
/// Moves the keyboard here. Test windows never take it from whatever the person is doing.
fn give_focus(h: HWND) { unsafe { if !cfg!(feature = "testing") || GetForegroundWindow() == hwnd() { let _ = SetFocus(h); } } }
fn typed() -> String { unsafe { let e = EDIT.get(); if e.is_invalid() { return String::new() } let mut b = [0u16; 512]; GetWindowTextW(e, &mut b); from_wide(&b) } }

fn do_later(l: Later) {
    unsafe {
        let h = hwnd();
        match l {
            Later::Show(c) => { let _ = ShowWindow(h, c); } Later::Close | Later::Quit => { let _ = DestroyWindow(h); }
            Later::Focus => { let e = EDIT.get(); if !e.is_invalid() { let _ = SetWindowTextW(e, w!("")); give_focus(e); } }
            Later::Warn(s) => { let s = wide(&s); MessageBoxW(h, pw(&s), w!("Shorts Counter"), MB_OK); }
            Later::PickPicture => {
                let mut f = vec![0u16; 4096]; let filter: Vec<u16> = "Pictures\0*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.heic\0\0".encode_utf16().collect();
                let mut o = OPENFILENAMEW { lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: h, lpstrFilter: pw(&filter), lpstrFile: PWSTR(f.as_mut_ptr()), nMaxFile: 4096, lpstrTitle: w!("Choose a background picture"), Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER, ..Default::default() };
                if GetOpenFileNameW(&mut o).as_bool() { let p = from_wide(&f); with(|a| a.picked_picture(&p)); }
            }
            Later::PickColor(v, c) => {
                let flip = |c: u32| (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF; let mut own = [COLORREF(0xFFFFFF); 16];
                let mut k = CHOOSECOLORW { lStructSize: size_of::<CHOOSECOLORW>() as u32, hwndOwner: h, rgbResult: COLORREF(flip(c)), lpCustColors: own.as_mut_ptr(), Flags: CC_FULLOPEN | CC_RGBINIT, ..Default::default() };
                if ChooseColorW(&mut k).as_bool() { let c = flip(k.rgbResult.0); with(|a| a.picked_color(v, c)); }
            }
        }
    }
}

/// True when nobody could see the window: minimized, on another desktop, or behind a full-screen app.
fn unseen(h: HWND) -> bool {
    #[cfg(feature = "testing")]
    if std::env::var_os("SC_TEST_SEEN").is_some() { return unsafe { IsIconic(h).as_bool() } }   // measure as if nothing covers it
    unsafe {
        if IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() { return true }
        let mut c = 0u32; if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut u32 as *mut _, 4).is_ok() && c != 0 { return true }
        let f = GetForegroundWindow(); if f.is_invalid() || f == h || GetWindow(f, GW_OWNER).is_ok_and(|o| o == h) { return false }
        let (mut a, mut b) = (RECT::default(), RECT::default()); let _ = GetWindowRect(h, &mut a); let solid = GetWindowLongW(f, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 == 0;
        solid && DwmGetWindowAttribute(f, DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut RECT as *mut _, 16).is_ok() && b.left <= a.left.max(b.left) && b.left <= a.left && b.top <= a.top && b.right >= a.right && b.bottom >= a.bottom
    }
}
#[cfg(feature = "testing")]
fn second_screen() -> Option<RECT> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; if GetMonitorInfoW(m, &mut i).as_bool() && i.dwFlags & 1 == 0 { *(out.0 as *mut Option<RECT>) = Some(i.rcWork); return false.into() } true.into() }
    let mut r = None; unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut r as *mut _ as isize)); } r
}
fn dpi(h: HWND) -> u32 {
    #[cfg(feature = "testing")]
    if let Some(d) = std::env::var("SC_TEST_DPI").ok().and_then(|d| d.parse().ok()) { return d }
    unsafe { if h.is_invalid() { GetDpiForSystem() } else { GetDpiForWindow(h) } }
}
fn wake(h: HWND) { arm(h, 30) }
/// Sets when the next step of movement happens. Windows slows ordinary timers in apps that aren't in front, so a
/// precise one leads, and an ordinary one covers for it while a menu or a window drag holds up the main loop.
fn arm(h: HWND, ms: u32) { unsafe { let due = -(ms as i64) * 10_000; let p = PRECISE.get(); let exact = !p.is_invalid() && ms < 500 && SetWaitableTimer(p, &due, 0, None, None, false).is_ok(); SetTimer(h, MOVE, if exact { ms + 120 } else { ms }, None); } }
fn calm(h: HWND) { unsafe { let _ = CancelWaitableTimer(PRECISE.get()); let _ = KillTimer(h, MOVE); } }
thread_local! { static PRECISE: Cell<HANDLE> = const { Cell::new(HANDLE(std::ptr::null_mut())) }; }

/// Copies part of the finished picture to the window.
fn show(a: &App, dc: HDC, q: &RECT) {
    a.compose((q.left, q.top, q.right, q.bottom), |px, x, y, w, n| unsafe {
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -n, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        SetDIBitsToDevice(dc, x, y, w as u32, n as u32, 0, 0, 0, n as u32, px.as_ptr() as *const _, &i, DIB_RGB_COLORS);
    });
}
fn frame(h: HWND) {
    unsafe {
        if unseen(h) { arm(h, 1000); return }
        #[cfg(feature = "testing")]
        let began = std::time::Instant::now();
        let next = with(|a| {
            let next = a.animate(); let t = a.clock(); let q = a.sky_patches(SEEN.get(), t); SEEN.set(t); let s = a.scale;
            #[cfg(feature = "testing")]
            if !q.is_empty() { FRAMES.set(FRAMES.get() + 1) }
            if a.dirty.w <= 0.0 && !q.is_empty() { let dc = GetDC(h); for b in q { show(a, dc, &RECT { left: (b.x * s).floor() as i32, top: (b.y * s).floor() as i32, right: (b.right() * s).ceil() as i32, bottom: (b.bottom() * s).ceil() as i32 }) } ReleaseDC(h, dc); }
            else { for b in q { a.touch(R { ..b }) } }
            next
        }).flatten();
        #[cfg(feature = "testing")]
        SPENT.set(SPENT.get() + began.elapsed().as_micros() as u32);
        match next { Some(ms) => arm(h, ms), None => calm(h) }
    }
}

fn set_hover(h: HWND, to: Option<Act>) {
    let mut tip = None;
    with(|a| if a.hover != to { for k in [a.hover.clone(), to.clone()].into_iter().flatten() { if let Some(b) = a.place_of(&k) { a.touch(b.grow(4.0)) } } tip = Some(to.as_ref().and_then(|t| a.tip(t))); a.hover = to });
    if let Some(t) = tip { unsafe { let t = t.unwrap_or_default(); let t = wide(&t); let i = TTTOOLINFOW { cbSize: size_of::<TTTOOLINFOW>() as u32, hwnd: h, uId: 1, lpszText: PWSTR(t.as_ptr() as *mut u16), ..Default::default() }; SendMessageW(TIP.get(), TTM_POP, WPARAM(0), LPARAM(0)); SendMessageW(TIP.get(), TTM_UPDATETIPTEXTW, WPARAM(0), LPARAM(&i as *const _ as isize)); } }
}
fn run(a: Act) { let t = typed(); with(|p| p.act(a, t)); }

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (lx, ly) = ((lp.0 & 0xFFFF) as i16 as i32, (lp.0 >> 16 & 0xFFFF) as i16 as i32); let scale = || dpi(h).max(96) as f32 / 96.0; let here = || { let s = scale(); (lx as f32 / s, ly as f32 / s) };
    let no = LRESULT(0);
    match m {
        WM_NCCALCSIZE if wp.0 != 0 => {   // no title bar; a maximized window hangs over the screen edge by its border, so pull it back
            if IsZoomed(h).as_bool() { let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS); let d = dpi(h); let k = GetSystemMetricsForDpi(SM_CXFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d); let q = &mut p.rgrc[0]; q.left += k; q.top += k; q.right -= k; q.bottom -= k }
            no
        }
        WM_NCHITTEST => {
            let (mut p, mut q) = (POINT { x: lx, y: ly }, RECT::default()); let _ = ScreenToClient(h, &mut p); let _ = GetClientRect(h, &mut q); let s = scale(); let k = (6.0 * s) as i32;
            if !IsZoomed(h).as_bool() { let (l, t, rr, b) = (p.x < k, p.y < k, p.x >= q.right - k, p.y >= q.bottom - k); let e = match (l, t, rr, b) { (true, true, ..) => HTTOPLEFT, (_, true, true, _) => HTTOPRIGHT, (true, _, _, true) => HTBOTTOMLEFT, (_, _, true, true) => HTBOTTOMRIGHT, (true, ..) => HTLEFT, (_, _, true, _) => HTRIGHT, (_, true, ..) => HTTOP, (.., true) => HTBOTTOM, _ => 0 }; if e != 0 { return LRESULT(e as isize) } }
            let f = APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().and_then(|a| a.find(p.x as f32 / s, p.y as f32 / s))));
            LRESULT(match f { Some(Act::Max) => HTMAXBUTTON, None if (p.y as f32) < 48.0 * s => HTCAPTION, _ => HTCLIENT } as isize)
        }
        WM_NCMOUSEMOVE => { set_hover(h, if wp.0 as u32 == HTMAXBUTTON { Some(Act::Max) } else { None }); let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); DefWindowProcW(h, m, wp, lp) }
        WM_NCLBUTTONDOWN if wp.0 as u32 == HTMAXBUTTON => no, WM_NCLBUTTONUP if wp.0 as u32 == HTMAXBUTTON => { run(Act::Max); no }
        WM_NCMOUSELEAVE | WM_MOUSELEAVE => { set_hover(h, None); no }
        WM_GETMINMAXINFO => { let i = &mut *(lp.0 as *mut MINMAXINFO); let s = scale(); i.ptMinTrackSize = POINT { x: (760.0 * s) as i32, y: (740.0 * s) as i32 }; no }
        WM_NCACTIVATE => DefWindowProcW(h, m, wp, LPARAM(-1)),
        WM_GETOBJECT if lp.0 as i32 == UiaRootObjectId => access::answer(h, wp, lp),
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            if wp.0 as u32 == SIZE_MINIMIZED { with(|a| a.sleep()); calm(h); SetTimer(h, TICK, 1000, None); }
            else if lx > 0 && ly > 0 { let s = scale(); with(|a| a.resized(lx as f32 / s, ly as f32 / s, s)); SetTimer(h, TICK, 1000, None); wake(h); }
            no
        }
        WM_DPICHANGED => { let q = &*(lp.0 as *const RECT); let e = EDIT.replace(HWND::default()); if !e.is_invalid() { let _ = DestroyWindow(e); } let _ = SetWindowPos(h, None, q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_NOZORDER | SWP_NOACTIVATE); no }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default(); let dc = BeginPaint(h, &mut ps);
            if !IsIconic(h).as_bool() { APP.with(|a| if let Ok(mut a) = a.try_borrow_mut() { if let Some(a) = a.as_mut() { a.draw(); a.dirty = R::default(); show(a, dc, &ps.rcPaint) } }) }   // nothing to show while minimized
            let _ = EndPaint(h, &ps); no
        }
        WM_TIMER => { match wp.0 { TICK => { let hidden = IsIconic(h).as_bool(); if let Some(ms) = with(|a| a.tick(hidden)) { SetTimer(h, TICK, ms, None); } } MOVE => frame(h), SHOT => snapshot(h), _ => {} } no }
        WM_APP => { while let Some(Some(())) = with(|a| a.news.try_recv().ok().map(|n| a.hear(n))) {} if IsIconic(h).as_bool() { SetTimer(h, TICK, 1000, None); } no }
        #[cfg(feature = "testing")]
        WM_USER => {   // tests ask what's on screen
            let d = &data::places().dir; with(|a| { let v: Vec<_> = a.controls().into_iter().map(|c| serde_json::json!({"act": format!("{:?}", c.0), "name": c.1, "x": (c.2.x + c.2.w / 2.0) * a.scale, "y": (c.2.y + c.2.h / 2.0) * a.scale, "on": c.3})).collect(); let _ = std::fs::write(d.join("state.tmp"), serde_json::json!({"controls": v, "words": a.words(), "focus": format!("{:?}", a.focus), "editing": a.editing(), "scroll": [a.scroll_x, a.scroll_y]}).to_string()); });
            let _ = std::fs::rename(d.join("state.tmp"), d.join("state.json")); no
        }
        WM_USER_PRESS => { if let Some(a) = access::find(wp.0 as u32 as i32) { run(a) } no }
        WM_USER_FOCUS => { if let Some(f) = access::find(wp.0 as u32 as i32) { with(|a| { a.focus = Some(f); a.ring = true; let all = a.all(); a.touch(all) }); access::moved_focus(h) } no }
        WM_MOUSEMOVE => {
            let (x, y) = here(); let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t);
            let held = with(|a| if a.drag.is_some() { a.drag_bar(x, y); true } else if a.press == Some(Act::Dim) { a.slide(Some(x), 0.0, false); true } else { false }); if held != Some(true) { let f = with(|a| if a.bar().map_or(false, |b| b.1.has(x, y)) { None } else { a.find(x, y) }).flatten(); set_hover(h, f) } no
        }
        WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT => { if wp.0 != h.0 as usize { return DefWindowProcW(h, m, wp, lp) } let over = APP.with(|a| a.try_borrow().ok().map_or(false, |a| a.as_ref().map_or(false, |a| a.hover.is_some()))); SetCursor(LoadCursorW(None, if over { IDC_HAND } else { IDC_ARROW }).unwrap_or_default()); LRESULT(1) }
        WM_LBUTTONDOWN => {
            let (x, y) = here(); give_focus(h); SetCapture(h);
            with(|a| {
                a.ring = false; let all = a.all();
                if let Some((across, t, b)) = a.bar().filter(|b| b.1.has(x, y)) { if b.has(x, y) { a.drag = Some((across, if across { x - b.x } else { y - b.y })) } else if across { a.scroll(if x < b.x { -all.w } else { all.w } * 0.8, 0.0) } else { a.scroll(0.0, if y < b.y { -t.h } else { t.h } * 0.8) } a.touch(t) }
                else { a.press = a.find(x, y); a.focus = a.press.clone(); if a.press == Some(Act::Dim) { a.slide(Some(x), 0.0, false) } else if let Some(b) = a.press.clone().and_then(|p| a.place_of(&p)) { a.touch(b.grow(4.0)) } }
            }); no
        }
        WM_LBUTTONUP => {
            let (x, y) = here();   // the press is read before letting go of the mouse, which clears it
            let hit = with(|a| { if a.drag.take().is_some() { let b = a.bar().map_or(r(0.0, 0.0, 0.0, 0.0), |b| b.1); a.touch(b); return None } let p = a.press.take()?; if let Some(b) = a.place_of(&p) { a.touch(b.grow(4.0)) } if p == Act::Dim { a.slide(None, 0.0, true); return None } if a.find(x, y) == Some(p.clone()) { Some(p) } else { None } }).flatten();
            let _ = ReleaseCapture(); if let Some(p) = hit { run(p) } no
        }
        WM_CAPTURECHANGED => { with(|a| { a.drag = None; a.press = None }); no }
        WM_MOUSEWHEEL => { let d = (wp.0 >> 16) as i16 as f32; with(|a| a.wheel(d)); no } WM_MOUSEHWHEEL => { let d = (wp.0 >> 16) as i16 as f32; with(|a| a.scroll(d, 0.0)); no }
        WM_KEYDOWN => { if key(VIRTUAL_KEY(wp.0 as u16)) { no } else { DefWindowProcW(h, m, wp, lp) } }
        WM_CTLCOLOREDIT => { let dc = HDC(wp.0 as _); SetTextColor(dc, COLORREF(0xFFF2F4)); SetBkColor(dc, COLORREF(0x26070B)); static B: OnceLock<isize> = OnceLock::new(); LRESULT(*B.get_or_init(|| CreateSolidBrush(COLORREF(0x26070B)).0 as isize)) }
        WM_SETFOCUS => { let e = EDIT.get(); if !EDIT_HOLD.take() && !e.is_invalid() { give_focus(e); } no }
        WM_SETTINGCHANGE => { let on = motion(); with(|a| if a.motion != on { a.motion = on; a.rebuild() }); no }
        WM_DESTROY => { PostQuitMessage(0); no }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// Keys that work anywhere in the window. True when it used the key.
fn key(k: VIRTUAL_KEY) -> bool {
    let editing = !EDIT.get().is_invalid() && unsafe { GetFocus() } == EDIT.get(); let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0; let focus = with(|a| a.focus.clone()).flatten(); let page = with(|a| a.editing()).flatten();
    match k {
        VK_TAB => { if editing { give_focus(hwnd_raw()); with(|a| a.focus = None); } let wrapped = with(|a| { a.step_focus(back); let c = a.controls(); a.focus == c.get(if back { c.len() - 1 } else { 0 }).map(|c| c.0.clone()) }) == Some(true); access::moved_focus(hwnd()); let e = EDIT.get(); if !editing && wrapped && !e.is_invalid() { with(|a| { a.focus = None; a.ring = false; let all = a.all(); a.touch(all) }); give_focus(e); } true }
        VK_RETURN if editing || (page.is_some() && focus.is_none()) => { run(if page == Some(true) { Act::SaveKey } else { Act::UseChannel }); true }
        VK_RETURN | VK_SPACE if !editing => { if let Some(f) = focus { run(f) } true }
        VK_ESCAPE if page.is_some() => { run(if page == Some(true) { Act::KeyBack } else { Act::Back }); true }
        VK_F5 => { run(Act::Refresh); true }
        _ if editing => false,
        VK_LEFT | VK_RIGHT => { let d = if k == VK_LEFT { -1.0 } else { 1.0 }; with(|a| if focus == Some(Act::Dim) { a.slide(None, d * 0.05, true) } else { a.scroll(d * 146.0, 0.0) }); true }
        VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END => { let d = match k { VK_UP => -60.0, VK_DOWN => 60.0, VK_PRIOR => -400.0, VK_NEXT => 400.0, VK_HOME => -1e6, _ => 1e6 }; with(|a| a.scroll(if matches!(k, VK_UP | VK_DOWN) { 0.0 } else { d }, d)); true }
        _ => false,
    }
}
fn hwnd_raw() -> HWND { unsafe { let e = EDIT.get(); if e.is_invalid() { hwnd() } else { let h = GetParent(e).unwrap_or_default(); EDIT_HOLD.set(true); h } } }
thread_local! { static EDIT_HOLD: Cell<bool> = const { Cell::new(false) }; }
fn motion() -> bool { unsafe { let mut b = BOOL(1); let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut b as *mut BOOL as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); b.as_bool() } }

/// --snapshot file.png: saves a picture of the window and quits (used for testing).
fn snapshot(h: HWND) {
    with(|a| {
        a.settle(); a.draw(); let (w, n) = ((a.size.0 * a.scale).round() as i32, (a.size.1 * a.scale).round() as i32); let mut px = vec![0u32; (w * n) as usize];
        a.compose((0, 0, w, n), |s, _, y, sw, _| px[(y * sw) as usize..][..s.len()].copy_from_slice(s)); let _ = scene::save_png(&a.g, SNAP.get().unwrap(), &px, w as u32, n as u32);
    });
    unsafe { let _ = DestroyWindow(h); }
}

fn main() {
    if let Err(e) = start() { unsafe { let s = wide(&format!("Shorts Counter couldn't start. {}", e.message())); MessageBoxW(None, pw(&s), w!("Shorts Counter"), MB_ICONERROR); } }
}
fn start() -> Result<()> {
    unsafe {
        let args: Vec<String> = std::env::args().skip(1).collect(); let has = |s: &str| args.iter().any(|a| a == s); updater::clean_up();
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?; let me = GetModuleHandleW(None)?;
        let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: me.into(), hIcon: LoadIconW(me, PCWSTR(1 as _)).unwrap_or_default(), hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("ShortsCounterWindow"), ..Default::default() }; RegisterClassExW(&c);
        let d = dpi(HWND::default()) as f32 / 96.0; let (w, n) = ((960.0 * d) as i32, (780.0 * d) as i32); let mut area = RECT::default(); let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        #[cfg(feature = "testing")]
        if let Some(m) = second_screen() { area = m }   // tests stay off the screen the person is using
        #[cfg(feature = "testing")]
        let (w, n) = std::env::var("SC_TEST_SIZE").ok().and_then(|s| { let (a, b) = s.split_once('x')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((w, n));
        let n = n.min(area.bottom - area.top).max((740.0 * d) as i32);
        let h = CreateWindowExW(if cfg!(feature = "testing") { WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE(0) }, c.lpszClassName, w!("Shorts Counter"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, area.left + (area.right - area.left - w) / 2, (area.top + (area.bottom - area.top - n) / 2).max(area.top), w, n, None, None, me, None)?;
        let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyBottomHeight: 1, ..Default::default() }); let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let t = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, None, WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX), 0, 0, 0, 0, h, None, me, None)?; TIP.set(t);
        let mut none = [0u16; 1]; let i = TTTOOLINFOW { cbSize: size_of::<TTTOOLINFOW>() as u32, uFlags: TTF_SUBCLASS, hwnd: h, uId: 1, rect: RECT { left: 0, top: 0, right: 32000, bottom: 32000 }, lpszText: PWSTR(none.as_mut_ptr()), ..Default::default() }; SendMessageW(t, TTM_ADDTOOLW, WPARAM(0), LPARAM(&i as *const _ as isize)); SendMessageW(t, TTM_SETMAXTIPWIDTH, WPARAM(0), LPARAM((360.0 * d) as isize));
        let a = App::new(h, motion())?; APP.with(|x| *x.borrow_mut() = Some(a));
        with(|a| { let mut q = RECT::default(); let _ = GetClientRect(h, &mut q); let s = dpi(h) as f32 / 96.0; a.resized(q.right as f32 / s, q.bottom as f32 / s, s); if has("--settings") { a.go(Tab::Settings) } if has("--videos") { a.go(Tab::Videos) } if has("--comments") { a.go(Tab::Comments) } a.refresh(false) });
        let small = has("--startup") && with(|a| a.settings.start_minimized) == Some(true);
        if args.first().map_or(false, |a| a == "--snapshot") && args.len() > 1 { let _ = SNAP.set(args[1].clone()); SetTimer(h, SHOT, 3000, None); }
        let _ = ShowWindow(h, if small { SW_SHOWMINNOACTIVE } else if SNAP.get().is_some() || cfg!(feature = "testing") { SW_SHOWNOACTIVATE } else { SW_SHOW }); SetTimer(h, TICK, 1000, None); if !small { wake(h) }
        let mut m = MSG::default();
        PRECISE.set(CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).unwrap_or_default());
        'run: loop {
            let p = PRECISE.get(); let n = if p.is_invalid() { 0 } else { 1 };
            if MsgWaitForMultipleObjectsEx(Some(&[p][..n]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) == WAIT_OBJECT_0 && n == 1 { frame(h) }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { break 'run } if m.message == WM_KEYDOWN && m.hwnd == EDIT.get() && matches!(VIRTUAL_KEY(m.wParam.0 as u16), VK_TAB | VK_RETURN | VK_ESCAPE) { if key(VIRTUAL_KEY(m.wParam.0 as u16)) { continue } } let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        }
        let done = APP.with(|a| a.borrow_mut().take()); drop(done);   // while Windows' drawing code is still loaded
        Ok(())
    }
}
