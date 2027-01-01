// The sky, the ground and the little things that move, plus background pictures.
use crate::{data, gfx::*, win::*};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct2D::*, Imaging::*}, System::Com::StructuredStorage::*}};

pub struct Scene { pub id: &'static str, pub name: &'static str, pub floor: u32, pub sky: [u32; 4], pub ground: [u32; 2] }
pub const SCENES: [Scene; 4] = [
    Scene { id: "neon", name: "Neon night", floor: 0xFFFF6FD0, sky: [0xFF0B0726, 0xFF22105C, 0xFF64208C, 0xFFC23A9E], ground: [0xFF1E0C48, 0xFF0B0726] },
    Scene { id: "sun", name: "Retro sun", floor: 0xFFFF9A5C, sky: [0xFF140A33, 0xFF3D1060, 0xFFA02A6B, 0xFFF0784A], ground: [0xFF3A1036, 0xFF0B0726] },
    Scene { id: "space", name: "Deep space", floor: 0xFF5C8DFF, sky: [0xFF02030F, 0xFF060A22, 0xFF0D1740, 0xFF22408C], ground: [0xFF0C1638, 0xFF0B0726] },
    Scene { id: "aurora", name: "Aurora", floor: 0xFF4CE0B3, sky: [0xFF03101C, 0xFF062433, 0xFF0A3D45, 0xFF14695F], ground: [0xFF08302F, 0xFF0B0726] },
];
pub fn sky_brush(p: &P, s: &Scene, b: R) -> ID2D1LinearGradientBrush { let c = s.sky; p.blend((0.0, b.y), (0.0, b.bottom()), &[(0.0, c[0]), (0.5, c[1]), (0.82, c[2]), (1.0, c[3])]) }

/// The same number sequence the first versions of the app used, so the stars and skyline haven't moved.
struct Random { a: [i32; 56], i: usize, j: usize }
impl Random {
    fn new(seed: i32) -> Random {
        let mut a = [0i32; 56]; let (mut mj, mut mk) = (161803398 - seed, 1); a[55] = mj;
        for i in 1..55 { let k = 21 * i % 55; a[k] = mk; mk = mj - mk; if mk < 0 { mk += i32::MAX } mj = a[k] }
        for _ in 1..5 { for i in 1..56 { a[i] = a[i].wrapping_sub(a[1 + (i + 30) % 55]); if a[i] < 0 { a[i] = a[i].wrapping_add(i32::MAX) } } }
        Random { a, i: 0, j: 21 }
    }
    fn next(&mut self) -> f32 {
        self.i = if self.i >= 55 { 1 } else { self.i + 1 }; self.j = if self.j >= 55 { 1 } else { self.j + 1 };
        let mut n = self.a[self.i].wrapping_sub(self.a[self.j]); if n == i32::MAX { n -= 1 } if n < 0 { n = n.wrapping_add(i32::MAX) }
        self.a[self.i] = n; (n as f64 / i32::MAX as f64) as f32
    }
}

pub enum Mover { Star { x: f32, y: f32, size: f32, from: f32, secs: f32 }, Trail { y: f32, len: f32, right: bool, color: u32, secs: f32, phase: f32 } }
impl Mover {
    /// Where it is now, in window units. `wd` is the width of the sky.
    pub fn area(&self, t: f32, wd: f32) -> R {
        match self {
            Mover::Star { x, y, size, .. } => r(*x, *y, *size, *size),
            Mover::Trail { y, len, right, secs, phase, .. } => { let k = ((t + phase) / secs).fract(); let span = wd + len; r(if *right { -len + span * k } else { wd - span * k }, *y, *len, 2.5) }
        }
    }
    /// Adds it to a strip of pixels. `o` is the strip, whose top left is (ox, oy) on a canvas at scale `s`.
    pub fn paint(&self, o: &mut [u32], ox: i32, oy: i32, w: i32, h: i32, s: f32, t: f32, wd: f32, tall: f32, power: f32) {
        let a = self.area(t, wd); let b = r(a.x * s, a.y * s, a.w * s, a.h * s);
        let (x0, x1) = ((b.x.floor() as i32).max(ox).max(0), (b.right().ceil() as i32).min(ox + w)); let (y0, y1) = ((b.y.floor() as i32).max(oy), (b.bottom().ceil() as i32).min(oy + h).min((tall * s) as i32));
        for y in y0..y1 { for x in x0..x1 {
            let (fx, fy) = (x as f32, y as f32);
            let (c, k) = match self {
                Mover::Star { from, secs, .. } => { let q = (t / secs) % 2.0; let q = if q > 1.0 { 2.0 - q } else { q }; let d = ((fx + 0.5 - b.x - b.w / 2.0).powi(2) + (fy + 0.5 - b.y - b.h / 2.0).powi(2)).sqrt(); (0xFFFFFF, (b.w / 2.0 + 0.5 - d).clamp(0.0, 1.0) * (from + (0.1 - from) * q)) }
                Mover::Trail { right, color, .. } => { let along = ((fx + 0.5 - b.x) / b.w).clamp(0.0, 1.0); ((*color), (if *right { along } else { 1.0 - along }) * ((fy + 1.0).min(b.bottom()) - fy.max(b.y)).clamp(0.0, 1.0) * ((fx + 1.0).min(b.right()) - fx.max(b.x)).clamp(0.0, 1.0)) }
            };
            let k = k * power; if k <= 0.003 { continue }
            let i = ((y - oy) * w + x - ox) as usize; let q = o[i];
            let f = |sh: u32| ((q >> sh & 255) as f32 * (1.0 - k) + (c >> sh & 255) as f32 * k + 0.5) as u32;
            o[i] = 0xFF000000 | f(16) << 16 | f(8) << 8 | f(0);
        } }
    }
}

pub struct Photo { pub px: Vec<u32>, pub w: u32, pub h: u32 }

/// Paints everything that stays still and returns what moves.
pub fn paint(p: &P, size: (f32, f32), horizon: f32, s: &Scene, city: bool, photo: Option<(&Photo, f32)>, quiet: bool, motion: bool) -> Vec<Mover> {
    let (wd, ht) = size; let mut mv = vec![];
    p.rect(r(0.0, 0.0, wd, ht), 0xFF0B0726);
    if let Some((f, dim)) = photo {
        let k = (wd / f.w as f32).max(ht / f.h as f32); let (w, h) = (f.w as f32 * k, f.h as f32 * k);
        p.pixels(&f.px, f.w, f.h, r((wd - w) / 2.0, (ht - h) / 2.0, w, h)); p.rect(r(0.0, 0.0, wd, ht), fade(0xFF0B0726, dim)); return mv;
    }
    let sky = r(0.0, 0.0, wd, horizon); let ground = r(0.0, horizon, wd, 230.0);
    p.fill(sky, &sky_brush(p, s, sky)); p.fill(ground, &p.blend((0.0, horizon), (0.0, horizon + 230.0), &[(0.0, s.ground[0]), (0.5, s.ground[1])]));
    p.clipped(ground, |p| {
        let c = s.floor; let b = p.blend((0.0, horizon), (0.0, horizon + 230.0), &[(0.0, alpha(c, 0xB0)), (0.35, alpha(c, 0x30)), (1.0, alpha(c, 0x18))]);
        for i in -24..=24 { let i = i as f32; p.line(wd / 2.0 + i * 48.0, horizon, wd / 2.0 + i * 190.0, horizon + 230.0, 1.0, &b) }
        let (mut y, mut step) = (7.0, 7.0f32); while y < 230.0 { p.line(0.0, horizon + y, wd, horizon + y, 1.0, &b); step *= 1.45; y += step }
    });
    let mut art = |p: &P| {
        let h = horizon;
        let calm = |x: f32, y: f32| -> bool { let far = |cx: f32, cy: f32, q: f32| (x - cx).powi(2) + (y - cy).powi(2) > q * q;
            (!city || y < h * 0.5) && match s.id { "space" => far(wd * 0.8, h * 0.36, 74f32.min(h * 0.2) * 1.8), "sun" => far(wd * 0.72, h * 0.8, (h * 0.62).min(wd * 0.24)), "neon" => far(wd * 0.86, h * 0.27, 42.0), _ => true } };
        let mut stars = |p: &P, tall: f32, n: usize| {
            let mut q = Random::new(7);
            for i in 0..n {
                let size = if q.next() < 0.12 { 3.0 } else { 1.0 + q.next() }; let op = 0.35 + q.next() * 0.6; let (x, y) = (q.next() * wd, q.next() * tall * 0.95);
                if motion && i % 12 == 0 { let secs = 1.5 + q.next() * 2.5; if calm(x, y) { mv.push(Mover::Star { x, y, size, from: op, secs }); continue } }
                p.circle(x + size / 2.0, y + size / 2.0, size / 2.0, fade(0xFFFFFFFF, op));
            }
        };
        match s.id {
            "neon" if city => { stars(p, h * 0.55, 90); moon(p, wd * 0.86, h * 0.27, 40.0) }
            "space" => { stars(p, h, 170); planet(p, wd * 0.8, h * 0.36, 74f32.min(h * 0.2)) }
            "aurora" => { stars(p, h * 0.7, 70); aurora(p, wd, h) }
            "sun" => { stars(p, h * 0.4, 40); sun(p, wd * 0.72, h, (h * 0.62).min(wd * 0.24)) }
            _ => {}
        }
        if city { skyline(p, wd, h, s, motion, &mut mv) }
    };
    p.clipped(sky, |p| if quiet { p.faded(sky, 0.3, None, |p| art(p)) } else { art(p) });
    mv
}

fn join(p: &P, a: &ID2D1Geometry, b: &ID2D1Geometry, how: D2D1_COMBINE_MODE) -> ID2D1Geometry {
    unsafe { let g = p.g.d2d.CreatePathGeometry().unwrap(); let s = g.Open().unwrap(); a.CombineWithGeometry(b, how, None, 0.05, &s).unwrap(); s.Close().unwrap(); g.cast().unwrap() }
}
fn oval(p: &P, x: f32, y: f32, a: f32, b: f32) -> ID2D1Geometry { unsafe { p.g.d2d.CreateEllipseGeometry(&D2D1_ELLIPSE { point: v2(x, y), radiusX: a, radiusY: b }).unwrap().cast().unwrap() } }
fn block(p: &P, b: R) -> ID2D1Geometry { unsafe { p.g.d2d.CreateRectangleGeometry(&b.d2()).unwrap().cast().unwrap() } }

fn moon(p: &P, x: f32, y: f32, q: f32) {
    let g = join(p, &oval(p, x, y, q, q), &oval(p, x + q * 0.5, y - q * 0.25, q * 0.88, q * 0.88), D2D1_COMBINE_MODE_EXCLUDE);
    p.glow(0, r(x - q, y - q, 2.0 * q, 2.0 * q), fx(0xFFFF9ADB, 40.0, 1.0), |p| p.shape(&g, &p.solid(0xFFFFE6F6), None));
}
fn planet(p: &P, x: f32, y: f32, q: f32) {
    let ring = join(p, &oval(p, 0.0, 0.0, q * 1.75, q * 0.42), &oval(p, 0.0, 0.0, q * 1.45, q * 0.3), D2D1_COMBINE_MODE_EXCLUDE);
    let (sn, cs) = (-16f32).to_radians().sin_cos(); let turn = windows::Foundation::Numerics::Matrix3x2 { M11: cs, M12: sn, M21: -sn, M22: cs, M31: x, M32: y };
    let half = |front: bool| { let g = join(p, &ring, &block(p, r(-q * 2.0, if front { 0.0 } else { -q }, q * 4.0, q)), D2D1_COMBINE_MODE_INTERSECT); p.moved(turn, |p| p.shape(&g, &p.solid(0xC8A9C4FF), None)) };
    half(false);
    let (s5, c5) = 50f32.to_radians().sin_cos();
    p.glow(0, r(x - q, y - q, 2.0 * q, 2.0 * q), fx(0xFF5C8DFF, 50.0, 0.7), |p| p.shape(&oval(p, x, y, q, q), &p.blend((x - q, y - q), (x - q + 2.0 * q * c5, y - q + 2.0 * q * s5), &[(0.0, 0xFF8FB2FF), (1.0, 0xFF1B2A78)]), None));
    half(true);
}
fn sun(p: &P, x: f32, horizon: f32, q: f32) {
    let y = horizon - q * 0.3; let mut g = oval(p, x, y, q, q);
    for i in 0..7 { let i = i as f32; g = join(p, &g, &block(p, r(x - q, y - q * 0.52 + i * q * 0.155, q * 2.0, 2.0 + i * q * 0.012)), D2D1_COMBINE_MODE_EXCLUDE) }   // the classic slices, thicker toward the horizon
    p.glow(0, r(x - q, y - q, 2.0 * q, 2.0 * q), fx(0xFFFF7A5C, 60.0, 0.8), |p| p.shape(&g, &p.blend((0.0, y - q), (0.0, y + q), &[(0.0, 0xFFFFE38A), (1.0, 0xFFFF4F8B)]), None));
}
fn aurora(p: &P, wd: f32, h: f32) {
    for (n, c) in [0xFF4CE0B3u32, 0xFF3FB6E8, 0xFF9B6BFF].into_iter().enumerate() {
        let n = n as f32; let (y, tall) = (h * (0.3 + n * 0.13), h * (0.34 - n * 0.05)); let (mut top, mut bot) = (vec![], vec![]);
        for i in 0..=40 { let i = i as f32; let x = wd * (i / 40.0 * 1.1 - 0.05); let wave = (i * 0.22 + n * 1.9).sin() * h * 0.08 + (i * 0.53 + n).sin() * h * 0.025; top.push((x, y + wave - tall)); bot.push((x, y + wave)) }
        let hi = top.iter().fold(f32::MAX, |a, q| a.min(q.1)); let lo = bot.iter().fold(f32::MIN, |a, q| a.max(q.1));
        bot.reverse(); top.extend(bot);
        p.blurred(r(-0.05 * wd, hi, wd * 1.1, lo - hi), 26.0, |p| p.shape(&p.poly(&top).cast().unwrap(), &p.blend((0.0, hi), (0.0, lo), &[(0.0, alpha(c, 0)), (1.0, alpha(c, 150))]), None));
    }
}
/// Two rows of far-off buildings, hazier the further away, and traffic in the sky.
fn skyline(p: &P, wd: f32, h: f32, s: &Scene, motion: bool, mv: &mut Vec<Mover>) {
    let mut q = Random::new(21);
    for layer in 0..2 {
        let (top, low) = if layer == 0 { (alpha(s.sky[2], 150), alpha(s.sky[3], 90)) } else { (alpha(s.sky[1], 225), alpha(s.sky[2], 200)) }; let mut x = -10.0;
        while x < wd {
            let bw = 26.0 + q.next() * 44.0; let bh = h * if layer == 0 { 0.2 + q.next() * 0.26 } else { 0.08 + q.next() * 0.2 };
            let b = r(x, h - bh, bw, bh); p.fill(b, &p.down(b, &[top, low]));
            if q.next() < 0.3 { let b = r(x + bw / 2.0, h - bh - 16.0, 2.0, 16.0); p.fill(b, &p.down(b, &[top, low])) }
            if layer == 1 { for _ in 0..7 { if q.next() < 0.55 { let c = if q.next() < 0.5 { 0xB0FFD27A } else { 0xB06FF3FF }; let wx = x + 5.0 + q.next() * (bw - 12.0); let wy = h - bh + 8.0 + q.next() * (bh - 20.0).max(1.0); p.rect(r(wx, wy, 3.0, 3.0), c) } } }
            x += bw + q.next() * 8.0;
        }
    }
    for i in 0..7 {
        let right = i % 2 == 0; let len = 40.0 + q.next() * 50.0; let color = if right { 0xFF6FF3FF } else { 0xFFFF7FD6 }; let y = h * (0.42 + q.next() * 0.3); let x = q.next() * wd;
        if motion { let secs = 14.0 + q.next() * 14.0; mv.push(Mover::Trail { y, len, right, color, secs, phase: q.next() * 14.0 }) }
        else { let b = r(x, y, len, 2.5); let (a, z) = if right { (alpha(color, 0), color) } else { (color, alpha(color, 0)) }; p.fill(b, &p.blend((x, 0.0), (b.right(), 0.0), &[(0.0, a), (1.0, z)])) }
    }
}

// ---- pictures

fn open(g: &Gfx, path: &str) -> Result<IWICBitmapFrameDecode> { unsafe { let f = wide(path); g.wic.CreateDecoderFromFilename(pw(&f), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0) } }
fn copy(g: &Gfx, src: &IWICBitmapSource) -> Result<Photo> {
    unsafe {
        let c = g.wic.CreateFormatConverter()?; c.Initialize(src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0); c.GetSize(&mut w, &mut h)?; let mut px = vec![0u32; (w * h) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut u8, px.len() * 4))?; Ok(Photo { px, w, h })
    }
}
/// The saved background, just big enough to cover `w` by `h` pixels.
pub fn load_picture(g: &Gfx, w: f32, h: f32) -> Option<Photo> {
    unsafe {
        let f = open(g, data::picture().to_str()?).ok()?; let (mut fw, mut fh) = (0, 0); f.GetSize(&mut fw, &mut fh).ok()?;
        let k = (w / fw as f32).max(h / fh as f32).min(1.0); let z = g.wic.CreateBitmapScaler().ok()?;
        z.Initialize(&f, ((fw as f32 * k).ceil() as u32).max(1), ((fh as f32 * k).ceil() as u32).max(1), WICBitmapInterpolationModeFant).ok()?; copy(g, &z.cast().ok()?).ok()
    }
}
fn encode(g: &Gfx, path: &str, kind: &GUID, px: &IWICBitmapSource, format: &GUID, quality: Option<f32>) -> Result<()> {
    unsafe {
        let s = g.wic.CreateStream()?; let f = wide(path); s.InitializeFromFilename(pw(&f), GENERIC_WRITE.0)?;
        let e = g.wic.CreateEncoder(kind, std::ptr::null())?; e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let (mut fr, mut bag) = (None, None); e.CreateNewFrame(&mut fr, &mut bag)?; let fr = fr.unwrap();
        if let (Some(q), Some(b)) = (quality, &bag) { let mut n = wide("ImageQuality"); let o = PROPBAG2 { pstrName: PWSTR(n.as_mut_ptr()), ..Default::default() }; b.Write(1, &o, &VARIANT::from(q))?; }
        fr.Initialize(bag.as_ref())?; let (mut w, mut h) = (0, 0); px.GetSize(&mut w, &mut h)?; fr.SetSize(w, h)?; let mut pf = *format; fr.SetPixelFormat(&mut pf)?;
        fr.WriteSource(px, std::ptr::null())?; fr.Commit()?; e.Commit()
    }
}
/// Copies a picture into the app's folder: turned the right way up, at most 2560 wide, without its photo details.
pub fn import_picture(g: &Gfx, path: &str) -> Result<()> {
    unsafe {
        let f = open(g, path)?; let (mut w, mut h) = (0, 0); f.GetSize(&mut w, &mut h)?;
        let turn = f.GetMetadataQueryReader().ok().and_then(|m| { let mut v = PROPVARIANT::default(); m.GetMetadataByName(w!("System.Photo.Orientation"), &mut v).ok()?; u16::try_from(&v).ok() }).unwrap_or(1);
        let k = (2560.0 / w.max(h) as f64).min(1.0); let z = g.wic.CreateBitmapScaler()?;
        z.Initialize(&f, ((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1), WICBitmapInterpolationModeFant)?;
        let c = g.wic.CreateFormatConverter()?; c.Initialize(&z, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let still = g.wic.CreateBitmapFromSource(&c, WICBitmapCacheOnLoad)?; let t = g.wic.CreateBitmapFlipRotator()?;
        t.Initialize(&still, match turn { 3 => WICBitmapTransformRotate180, 6 => WICBitmapTransformRotate90, 8 => WICBitmapTransformRotate270, _ => WICBitmapTransformRotate0 })?;
        std::fs::create_dir_all(&data::places().dir)?; let to = data::picture(); let tmp = to.with_extension("new");   // a half-written file never replaces the old picture
        encode(g, tmp.to_str().unwrap(), &GUID_ContainerFormatJpeg, &t.cast()?, &GUID_WICPixelFormat24bppBGR, Some(0.9)).inspect_err(|_| { let _ = std::fs::remove_file(&tmp); })?;
        std::fs::rename(&tmp, &to)?; Ok(())
    }
}
pub fn save_png(g: &Gfx, path: &str, px: &[u32], w: u32, h: u32) -> Result<()> {
    unsafe { let b = g.wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGRA, w * 4, std::slice::from_raw_parts(px.as_ptr() as *const u8, px.len() * 4))?; encode(g, path, &GUID_ContainerFormatPng, &b.cast()?, &GUID_WICPixelFormat32bppBGRA, None) }
}
#[cfg(test)]
mod tests {
    use super::*;
    // What the original app's number generator gives for the same seed.
    #[test] fn same_stars() { let mut q = Random::new(7); let got: Vec<f32> = (0..3).map(|_| q.next()).collect(); for (g, w) in got.iter().zip(include!("random7.txt")) { assert!((g - w).abs() < 1e-6, "{got:?}") } }
    // Brings in a big picture, shrinks it, and reads it back.
    #[cfg(feature = "testing")]
    #[test] fn pictures() {
        let d = std::env::temp_dir().join(format!("sc-test-{}", std::process::id())); std::env::set_var("SC_TEST_DIR", &d); std::fs::create_dir_all(&d).unwrap();
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } let g = Gfx::new().unwrap();
        let from = d.join("in.png"); save_png(&g, from.to_str().unwrap(), &vec![0xFF3366CC; 3000 * 1500], 3000, 1500).unwrap(); import_picture(&g, from.to_str().unwrap()).unwrap();
        let p = load_picture(&g, 9000.0, 9000.0).unwrap(); assert_eq!((p.w, p.h), (2560, 1280)); let c = p.px[1000]; assert!((c >> 16 & 255).abs_diff(0x33) < 4 && (c & 255).abs_diff(0xCC) < 4, "{c:x}");
        std::fs::write(d.join("bad.jpg"), b"nope").unwrap(); assert!(import_picture(&g, d.join("bad.jpg").to_str().unwrap()).is_err()); assert!(load_picture(&g, 10.0, 10.0).is_some()); let _ = std::fs::remove_dir_all(&d);
    }
}
