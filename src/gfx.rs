// Drawing on ordinary memory with Direct2D. Nothing here uses the graphics card, so an idle window costs almost nothing.
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use windows::{core::*, Foundation::Numerics::Matrix3x2, Win32::{Foundation::*, Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::*, Imaging::*}, System::Com::*}};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn right(&self) -> f32 { self.x + self.w } pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.right() && y < self.bottom() }
    pub fn grow(&self, n: f32) -> R { r(self.x - n, self.y - n, self.w + 2.0 * n, self.h + 2.0 * n) }
    pub fn and(&self, o: &R) -> R { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); r(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0)) }
    pub fn or(&self, o: &R) -> R { if self.w <= 0.0 { return *o } if o.w <= 0.0 { return *self } let (x, y) = (self.x.min(o.x), self.y.min(o.y)); r(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y) }
    pub fn meets(&self, o: &R) -> bool { let a = self.and(o); a.w > 0.0 && a.h > 0.0 }
    pub fn d2(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() } }
}
pub fn v2(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
pub fn col(c: u32) -> D2D1_COLOR_F { let f = |s: u32| ((c >> s) & 255) as f32 / 255.0; D2D1_COLOR_F { r: f(16), g: f(8), b: f(0), a: f(24) } }
pub fn alpha(c: u32, a: u32) -> u32 { c & 0xFFFFFF | a << 24 }
pub fn fade(c: u32, k: f32) -> u32 { alpha(c, ((c >> 24) as f32 * k.clamp(0.0, 1.0)).round() as u32) }

pub struct Gfx { pub d2d: ID2D1Factory, soft: ID2D1StrokeStyle, pub dw: IDWriteFactory, pub wic: IWICImagingFactory, face: Vec<u16>, formats: RefCell<HashMap<(u32, u32, bool), IDWriteTextFormat>>, cache: RefCell<HashMap<u64, (Rc<Vec<u32>>, u32, u32)>> }
pub struct Surface { pub bmp: IWICBitmap, pub rt: ID2D1RenderTarget, pub w: u32, pub h: u32, pub s: f32 }

/// Shadow or glow behind something.
#[derive(Clone, Copy)]
pub struct Fx { pub color: u32, pub blur: f32, pub depth: f32, pub power: f32 }
pub fn fx(color: u32, blur: f32, power: f32) -> Fx { Fx { color, blur, depth: 0.0, power } }

#[derive(Clone, Copy)]
pub struct St { pub size: f32, pub weight: u32, pub color: u32, pub icon: bool }
pub fn st(size: f32, color: u32) -> St { St { size, weight: 400, color, icon: false } }
impl St { pub fn w(self, weight: u32) -> St { St { weight, ..self } } pub fn icon(self) -> St { St { icon: true, ..self } } }

impl Gfx {
    pub fn new() -> Result<Gfx> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None; dw.GetSystemFontCollection(&mut fonts, false)?;
            let (mut i, mut have) = (0, BOOL(0)); fonts.unwrap().FindFamilyName(w!("Bahnschrift"), &mut i, &mut have)?;
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?; let soft = d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() }, None)?;
            Ok(Gfx { d2d, soft, dw, wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?, face: crate::win::wide(if have.as_bool() { "Bahnschrift" } else { "Segoe UI" }), formats: Default::default(), cache: Default::default() })
        }
    }
    /// The font the two text boxes use, which Windows draws itself.
    pub fn face(&self) -> &[u16] { &self.face }
    pub fn forget(&self) { self.cache.borrow_mut().clear() }
    pub fn surface(&self, w: u32, h: u32, s: f32) -> Result<Surface> {
        unsafe {
            let (w, h) = (w.max(1), h.max(1));
            let bmp = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let p = D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0 * s, dpiY: 96.0 * s, ..Default::default() };
            let rt = self.d2d.CreateWicBitmapRenderTarget(&bmp, &p)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Surface { bmp, rt, w, h, s })
        }
    }
    fn format(&self, t: St) -> Result<IDWriteTextFormat> {
        let k = (t.size.to_bits(), t.weight, t.icon);
        if let Some(f) = self.formats.borrow().get(&k) { return Ok(f.clone()) }
        let f = unsafe { self.dw.CreateTextFormat(if t.icon { w!("Segoe MDL2 Assets") } else { PCWSTR(self.face.as_ptr()) }, None, DWRITE_FONT_WEIGHT(t.weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, t.size, w!("en-us"))? };
        self.formats.borrow_mut().insert(k, f.clone()); Ok(f)
    }
    pub fn text(&self, s: &str, t: St, wrap: f32, tall: f32) -> Text {
        unsafe {
            let f = self.format(t).unwrap(); let u: Vec<u16> = s.encode_utf16().collect();
            let l = self.dw.CreateTextLayout(&u, &f, if wrap > 0.0 { wrap } else { 100000.0 }, if tall > 0.0 { tall } else { 100000.0 }).unwrap();
            let _ = l.SetWordWrapping(if wrap > 0.0 { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            if tall > 0.0 { if let Ok(e) = self.dw.CreateEllipsisTrimmingSign(&f) { let _ = l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &e); } }
            let mut m = DWRITE_TEXT_METRICS::default(); let _ = l.GetMetrics(&mut m);
            Text { layout: l, w: m.widthIncludingTrailingWhitespace, h: if tall > 0.0 { m.height.min(tall) } else { m.height }, color: t.color, lift: if t.icon { 0.0 } else { t.size * 0.085 } }
        }
    }
}
pub struct Text { layout: IDWriteTextLayout, pub w: f32, pub h: f32, color: u32, lift: f32 }   // `lift` centres this font in its line

impl Surface {
    pub fn read<T>(&self, f: impl FnOnce(&[u32]) -> T) -> T {
        unsafe {
            let l = self.bmp.Lock(&WICRect { X: 0, Y: 0, Width: self.w as i32, Height: self.h as i32 }, WICBitmapLockRead.0 as u32).unwrap();
            let (mut n, mut p) = (0, std::ptr::null_mut()); l.GetDataPointer(&mut n, &mut p).unwrap();
            f(std::slice::from_raw_parts(p as *const u32, n as usize / 4))
        }
    }
}

/// A place to draw. `clip` is the part that needs drawing; anything fully outside can be skipped.
pub struct P<'a> { pub g: &'a Gfx, pub rt: &'a ID2D1RenderTarget, pub s: f32, pub base: Matrix3x2, pub clip: R }
pub fn shift(x: f32, y: f32) -> Matrix3x2 { Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: x, M32: y } }
fn mul(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 { Matrix3x2 { M11: a.M11 * b.M11 + a.M12 * b.M21, M12: a.M11 * b.M12 + a.M12 * b.M22, M21: a.M21 * b.M11 + a.M22 * b.M21, M22: a.M21 * b.M12 + a.M22 * b.M22, M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31, M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32 } }

impl<'a> P<'a> {
    pub fn on(g: &'a Gfx, s: &'a Surface, clip: R) -> P<'a> { P { g, rt: &s.rt, s: s.s, base: shift(0.0, 0.0), clip } }
    pub fn sees(&self, b: &R) -> bool { self.clip.meets(b) }
    pub fn solid(&self, c: u32) -> ID2D1SolidColorBrush { unsafe { self.rt.CreateSolidColorBrush(&col(c), None).unwrap() } }
    /// Colors along a line; each is (where, color).
    pub fn blend(&self, a: (f32, f32), b: (f32, f32), stops: &[(f32, u32)]) -> ID2D1LinearGradientBrush {
        unsafe {
            let s: Vec<_> = stops.iter().map(|x| D2D1_GRADIENT_STOP { position: x.0, color: col(x.1) }).collect();
            let c = self.rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).unwrap();
            self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(a.0, a.1), endPoint: v2(b.0, b.1) }, None, &c).unwrap()
        }
    }
    pub fn down(&self, b: R, c: &[u32]) -> ID2D1LinearGradientBrush { let n = (c.len() - 1) as f32; self.blend((0.0, b.y), (0.0, b.bottom()), &c.iter().enumerate().map(|(i, c)| (i as f32 / n, *c)).collect::<Vec<_>>()) }
    pub fn rect(&self, b: R, c: u32) { if self.sees(&b) { unsafe { self.rt.FillRectangle(&b.d2(), &self.solid(c)) } } }
    pub fn fill<'b>(&self, b: R, c: impl Param<ID2D1Brush>) { unsafe { self.rt.FillRectangle(&b.d2(), c) } }
    pub fn round(&self, b: R, rad: f32, c: u32) { unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: b.d2(), radiusX: rad, radiusY: rad }, &self.solid(c)) } }
    pub fn round_with(&self, b: R, rad: f32, c: impl Param<ID2D1Brush>) { unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: b.d2(), radiusX: rad, radiusY: rad }, c) } }
    /// An outline drawn just inside the box.
    pub fn outline(&self, b: R, rad: f32, t: f32, c: u32) { let i = b.grow(-t / 2.0); let rad = (rad - t / 2.0).max(0.0); unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: i.d2(), radiusX: rad, radiusY: rad }, &self.solid(c), t, None) } }
    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: impl Param<ID2D1Brush>) { unsafe { self.rt.DrawLine(v2(x1, y1), v2(x2, y2), c, t, None) } }
    pub fn circle(&self, x: f32, y: f32, rad: f32, c: u32) { unsafe { self.rt.FillEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: rad, radiusY: rad }, &self.solid(c)) } }
    pub fn poly(&self, pts: &[(f32, f32)]) -> ID2D1PathGeometry {
        unsafe {
            let g = self.g.d2d.CreatePathGeometry().unwrap(); let s = g.Open().unwrap();
            s.BeginFigure(v2(pts[0].0, pts[0].1), D2D1_FIGURE_BEGIN_FILLED); for p in &pts[1..] { s.AddLine(v2(p.0, p.1)) }
            s.EndFigure(D2D1_FIGURE_END_CLOSED); s.Close().unwrap(); g
        }
    }
    pub fn shape(&self, g: &ID2D1Geometry, fill: impl Param<ID2D1Brush>, edge: Option<(u32, f32)>) { unsafe { self.rt.FillGeometry(g, fill, None); if let Some((c, t)) = edge { self.rt.DrawGeometry(g, &self.solid(c), t, &self.g.soft) } } }
    pub fn text(&self, t: &Text, x: f32, y: f32) {
        if !self.sees(&r(x - 4.0, y - 4.0, t.w + 8.0, t.h + 8.0)) { return }
        unsafe { self.rt.DrawTextLayout(v2(x, y - t.lift), &t.layout, &self.solid(t.color), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) }
    }
    /// Draws one line of text and says how big it is.
    pub fn say(&self, s: &str, t: St, x: f32, y: f32) -> (f32, f32) { let l = self.g.text(s, t, 0.0, 0.0); self.text(&l, x, y); (l.w, l.h) }
    pub fn clipped(&self, b: R, f: impl FnOnce(&P)) {
        let c = self.clip.and(&b); if c.w <= 0.0 || c.h <= 0.0 { return }
        unsafe { self.rt.PushAxisAlignedClip(&b.d2(), D2D1_ANTIALIAS_MODE_ALIASED); f(&P { clip: c, ..*self }); self.rt.PopAxisAlignedClip() }
    }
    pub fn moved(&self, m: Matrix3x2, f: impl FnOnce(&P)) {
        unsafe { let b = mul(&m, &self.base); self.rt.SetTransform(&b); f(&P { base: b, clip: r(-1e6, -1e6, 2e6, 2e6), ..*self }); self.rt.SetTransform(&self.base) }
    }
    pub fn faded(&self, b: R, opacity: f32, mask: Option<&ID2D1LinearGradientBrush>, f: impl FnOnce(&P)) {
        unsafe {
            let m: Option<ID2D1Brush> = mask.map(|m| m.cast().unwrap());
            let p = D2D1_LAYER_PARAMETERS { contentBounds: b.d2(), maskTransform: shift(0.0, 0.0), opacity, opacityBrush: std::mem::ManuallyDrop::new(m), maskAntialiasMode: D2D1_ANTIALIAS_MODE_ALIASED, ..Default::default() };
            self.rt.PushLayer(&p, None); f(self); self.rt.PopLayer(); drop(std::mem::ManuallyDrop::into_inner(p.opacityBrush));
        }
    }
    pub fn pixels(&self, px: &[u32], w: u32, h: u32, at: R) {
        unsafe {
            let pf = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
            if let Ok(b) = self.rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: pf, dpiX: 96.0, dpiY: 96.0 }) { self.rt.DrawBitmap(&b, Some(&at.d2()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) }
        }
    }
    /// Draws something with a glow or shadow behind it. With a key, the result is kept and reused.
    pub fn glow(&self, key: u64, area: R, e: Fx, draw: impl FnOnce(&P)) { self.effect(key, area, Some(e), 0.0, draw) }
    pub fn blurred(&self, area: R, blur: f32, draw: impl FnOnce(&P)) { self.effect(0, area, None, blur, draw) }
    fn effect(&self, key: u64, area: R, e: Option<Fx>, blur: f32, draw: impl FnOnce(&P)) {
        let m = e.map_or(blur, |e| e.blur + e.depth) + 1.0; let s = self.s;
        let (x0, y0) = (((area.x - m) * s).floor() / s, ((area.y - m) * s).floor() / s);
        let (w, h) = (((area.right() + m - x0) * s).ceil().max(1.0) as u32, ((area.bottom() + m - y0) * s).ceil().max(1.0) as u32);
        let at = r(x0, y0, w as f32 / s, h as f32 / s);
        if !self.sees(&at) { return }
        let hit = if key != 0 { self.g.cache.borrow().get(&key).filter(|c| c.1 == w && c.2 == h).cloned() } else { None };
        if let Some((px, w, h)) = hit { return self.pixels(&px, w, h, at) }
        let Ok(t) = self.g.surface(w, h, s) else { return };
        unsafe {
            t.rt.BeginDraw(); t.rt.Clear(None); let b = shift(-x0, -y0); t.rt.SetTransform(&b);
            draw(&P { g: self.g, rt: &t.rt, s, base: b, clip: r(-1e6, -1e6, 2e6, 2e6) });
            if t.rt.EndDraw(None, None).is_err() { return }
        }
        let px = t.read(|src| match e {
            None => { let mut ch: Vec<Vec<f32>> = (0..4).map(|k| src.iter().map(|p| (p >> (8 * k) & 255) as f32).collect()).collect(); for c in &mut ch { soften(c, w as usize, h as usize, blur * s / 3.0) } (0..src.len()).map(|i| (0..4).fold(0, |a, k| a | (ch[k][i] + 0.5) as u32 >> 0 << (8 * k))).collect::<Vec<u32>>() }
            Some(e) => {
                let mut a: Vec<f32> = src.iter().map(|p| (p >> 24) as f32).collect(); soften(&mut a, w as usize, h as usize, e.blur * s / 3.0);
                let d = (e.depth * s * 0.707).round() as usize; let c = col(e.color); let c = D2D1_COLOR_F { r: c.r.powf(2.2), g: c.g.powf(2.2), b: c.b.powf(2.2), a: 1.0 };   // the deep glow of the first versions
                let mut o = vec![0u32; src.len()];
                for y in 0..h as usize { for x in 0..w as usize {
                    let i = y * w as usize + x; let sh = if x >= d && y >= d { a[i - d * w as usize - d] * e.power } else { 0.0 };
                    let q = src[i]; let k = sh * (1.0 - (q >> 24) as f32 / 255.0);
                    let f = |sft: u32, t: f32| (((q >> sft & 255) as f32 + k * t + 0.5) as u32).min(255) << sft;
                    o[i] = f(24, 1.0) | f(16, c.r) | f(8, c.g) | f(0, c.b);
                } }
                o
            }
        });
        self.pixels(&px, w, h, at);
        if key != 0 { let mut c = self.g.cache.borrow_mut(); if c.len() > 160 { c.clear() } c.insert(key, (Rc::new(px), w, h)); }
    }
}

/// Three quick box blurs, which together look like a smooth one.
fn soften(a: &mut [f32], w: usize, h: usize, sigma: f32) {
    let rad = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0 - 0.5).round().max(1.0) as usize;
    let k = 1.0 / (2 * rad + 1) as f32; let mut t = vec![0f32; w.max(h)];
    for _ in 0..3 {
        for row in a.chunks_exact_mut(w) { let mut sum: f32 = row[..rad.min(w)].iter().sum(); for x in 0..w { if x + rad < w { sum += row[x + rad] } if x > rad { sum -= row[x - rad - 1] } t[x] = sum.max(0.0) * k } row.copy_from_slice(&t[..w]) }
        // columns, a whole row at a time so memory is read in order
        let mut sums = vec![0f32; w]; let src = a.to_vec();
        for y in 0..rad.min(h) { for x in 0..w { sums[x] += src[y * w + x] } }
        for y in 0..h {
            if y + rad < h { let q = &src[(y + rad) * w..(y + rad + 1) * w]; for x in 0..w { sums[x] += q[x] } }
            if y > rad { let q = &src[(y - rad - 1) * w..(y - rad) * w]; for x in 0..w { sums[x] -= q[x] } }
            let o = &mut a[y * w..(y + 1) * w]; for x in 0..w { o[x] = sums[x].max(0.0) * k }
        }
    }
}
pub fn hash(parts: &[u64]) -> u64 { parts.iter().fold(0xcbf29ce484222325, |h: u64, p| (h ^ p).wrapping_mul(0x100000001b3).rotate_left(23)) | 1 }
pub fn hash_str(s: &str) -> u64 { s.bytes().fold(7, |h: u64, b| h.wrapping_mul(1099511628211) ^ b as u64) }
