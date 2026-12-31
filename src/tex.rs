//! Compiled textures: flat colours, alpha-preserving recolours, flat cubemap skies and dropping the largest sizes.
use crate::{res::Resource, vpk::Res};

pub type Rgb = [u8; 3];
pub fn linear(c: u8) -> f32 { let x = c as f32 / 255.; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }
pub fn linear3(c: Rgb) -> [f32; 3] { c.map(linear) }
/// How much light must leave a surface to show as this colour. Undoes the game's tone curve, from postprocessing/basepostprocess_deadlock.vpost.
pub fn light(c: Rgb) -> [f32; 3] {
    const SHOULDER: f32 = 0.3538;
    const LINE: f32 = 0.3258;
    const ANGLE: f32 = 0.2528;
    const TOE: f32 = 0.6966 * 0.7819;
    const WHITE: f32 = 3.9996;
    const EXPOSURE: f32 = 2.8 * 1.865;
    const TOP: f32 = WHITE * (SHOULDER * WHITE + ANGLE * LINE) / (WHITE * (SHOULDER * WHITE + LINE) + TOE);
    linear3(c).map(|y| { let y = y * TOP; let (a, b) = (SHOULDER * (1. - y), LINE * (ANGLE - y)); ((b * b + 4. * a * y * TOE).sqrt() - b) / (2. * a) / EXPOSURE })
}
/// A washed-out version of a linear colour. Dark windows, roads and pale walls still differ, but nothing competes with a hero.
pub fn pale(c: [f32; 3]) -> Rgb {
    let s = c.map(|x| { let x = x.clamp(0., 1.); if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1. / 2.4) - 0.055 } });
    let l = s[0] * 0.2125 + s[1] * 0.7154 + s[2] * 0.0721;
    s.map(|x| (((0.25 + 0.87 * l).min(0.9) + 0.35 * (x - l)) * 255.).round() as u8)
}

fn header(orig: &[u8], reflect: [f32; 4], w: u16, h: u16, fmt: u8, mips: u8) -> Vec<u8> {
    let flags = u16::from_le_bytes([orig[2], orig[3]]) & 7; // keep clamp modes only
    let mut d = 1u16.to_le_bytes().to_vec();
    d.extend(flags.to_le_bytes());
    for x in reflect { d.extend(x.to_le_bytes()); }
    for x in [w, h, 1] { d.extend(x.to_le_bytes()); }
    d.extend([fmt, mips]);
    for x in [0u32, 8, 0] { d.extend(x.to_le_bytes()); }
    d
}

fn data(r: &Resource) -> Res<&Vec<u8>> { let d = r.block(b"DATA")?; if d.len() < 40 { Err("Texture header is cut short".into()) } else { Ok(d) } }
/// Width, height, format and number of stored sizes.
fn layout(d: &[u8]) -> (usize, usize, u8, usize) { (u16::from_le_bytes([d[20], d[21]]) as usize, u16::from_le_bytes([d[22], d[23]]) as usize, d[26], d[27].clamp(1, 16) as usize) }
/// Average linear colour and alpha, which the header carries, so the start of the file is enough.
pub fn average(head: &[u8]) -> Res<[f32; 4]> { let r = Resource::parse(head)?; let d = data(&r)?; Ok(std::array::from_fn(|i| f32::from_le_bytes([d[4 + i * 4], d[5 + i * 4], d[6 + i * 4], d[7 + i * 4]]))) }
/// Types of the extra records after the header. 1 is a tiny stand-in shown while loading, 3 the source's size, 4 means sizes are compressed one by one.
pub(crate) fn extras(d: &[u8]) -> Option<Vec<u8>> {
    let u = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize);
    (0..u(36)?).map(|i| d.get(32 + u(32)? + i * 12).copied()).collect()
}

/// Replaces a texture with one flat RGBA value.
pub fn flat(orig: &[u8], c: [u8; 4]) -> Res<Vec<u8>> {
    let mut r = Resource::parse(orig)?;
    let l = linear3([c[0], c[1], c[2]]);
    let h = header(data(&r)?, [l[0], l[1], l[2], c[3] as f32 / 255.], 4, 4, 4, 1);
    r.set(b"DATA", h);
    r.stream = c.repeat(16);
    Ok(r.build())
}

fn mip_size(fmt: u8, w: usize, h: usize) -> Option<usize> { let b = w.div_ceil(4) * h.div_ceil(4); Some(match fmt { 1 | 27 => b * 8, 2 | 19 | 20 | 21 => b * 16, 4 | 28 => w * h * 4, _ => return None }) }

/// Decodes the alpha channel of the largest mip that is at most `max` pixels wide.
fn alpha(r: &Resource, max: usize) -> Option<(usize, usize, Vec<u8>)> {
    let d = data(r).ok()?;
    let (w, h, fmt, mips) = layout(d);
    if extras(d)?.contains(&4) { return None; }
    let dim = |m: usize| ((w >> m).max(1), (h >> m).max(1));
    let m = (0..mips).find(|m| dim(*m).0.max(dim(*m).1) <= max).unwrap_or(mips - 1);
    // Mips are stored smallest first, so walk back from the end.
    let mut end = r.stream.len();
    for i in 0..m { let (a, b) = dim(i); end = end.checked_sub(mip_size(fmt, a, b)?)?; }
    let (w, h) = dim(m);
    let n = mip_size(fmt, w, h)?;
    let s = &r.stream[end.checked_sub(n)?..end];
    if fmt == 4 || fmt == 28 { return Some((w, h, s.chunks(4).map(|p| p[3]).collect())); }
    let mut img = vec![0u32; w * h];
    match fmt { 20 => texture2ddecoder::decode_bc7(s, w, h, &mut img), 2 => texture2ddecoder::decode_bc3(s, w, h, &mut img), _ => return None }.ok()?;
    Some((w, h, img.iter().map(|p| (p >> 24) as u8).collect()))
}

/// The same picture without the sizes above `max`, or `None` if there's nothing to drop or the layout is unfamiliar.
/// Small sizes come first in the file, so `read` (the first n bytes of a file `len` long) never has to fetch the big ones.
pub fn shrink(len: usize, max: usize, read: impl Fn(usize) -> Res<Vec<u8>>) -> Res<Option<Vec<u8>>> {
    let mut head = read(1 << 14)?;
    let mut r = match Resource::parse(&head) { Ok(r) => r, Err(_) => { head = read(len)?; Resource::parse(&head)? } };
    let body = head.len() - r.stream.len();
    let mut d = data(&r)?.clone();
    let (w, h, fmt, mips) = layout(&d);
    let from = |a: usize| (a..mips).map(|m| mip_size(fmt, (w >> m).max(1), (h >> m).max(1))).sum::<Option<usize>>();
    let m = (0..mips).find(|m| w.max(h) >> m <= max).unwrap_or(mips - 1);
    // Cubemaps, arrays and volumes store several pictures per size. The length check catches anything else we'd cut in the wrong place.
    let plain = d[2] & 0x70 == 0 && d[24..26] == [1, 0] && extras(&d).is_some_and(|e| e.iter().all(|t| [1, 3].contains(t))) && from(0) == len.checked_sub(body);
    let Some(keep) = from(m).filter(|_| m > 0 && plain) else { return Ok(None) };
    r.stream = read(body + keep)?.split_off(body);
    d[20..22].copy_from_slice(&((w >> m).max(1) as u16).to_le_bytes());
    d[22..24].copy_from_slice(&((h >> m).max(1) as u16).to_le_bytes());
    d[27] = (mips - m) as u8;
    r.set(b"DATA", d);
    Ok(Some(r.build()))
}

fn alpha_block(px: [u8; 16], out: &mut Vec<u8>) {
    let (hi, lo) = (*px.iter().max().unwrap(), *px.iter().min().unwrap());
    out.extend([hi, lo]);
    let mut bits = 0u64;
    if hi > lo {
        for (i, p) in px.iter().enumerate() {
            let q = ((hi - p) as u32 * 14 / (hi - lo) as u32 + 1) / 2; // 0 = hi .. 7 = lo
            bits |= (match q { 0 => 0, 7 => 1, x => x as u64 + 1 }) << (3 * i);
        }
    }
    out.extend(&bits.to_le_bytes()[..6]);
}

fn bc3(w: usize, h: usize, a: &[u8], c: Rgb, out: &mut Vec<u8>) {
    let c565 = ((c[0] as u32 * 31 + 127) / 255) << 11 | ((c[1] as u32 * 63 + 127) / 255) << 5 | (c[2] as u32 * 31 + 127) / 255;
    for by in 0..h.div_ceil(4) { for bx in 0..w.div_ceil(4) {
        alpha_block(std::array::from_fn(|i| a[(by * 4 + i / 4).min(h - 1) * w + (bx * 4 + i % 4).min(w - 1)]), out);
        out.extend((c565 as u16).to_le_bytes()); out.extend((c565 as u16).to_le_bytes()); out.extend([0; 4]);
    } }
}

/// Flat colour that keeps the original's cut-out or translucency shape. Falls back to an opaque flat colour.
pub fn recolour_alpha(orig: &[u8], c: Rgb) -> Res<Vec<u8>> {
    let mut r = Resource::parse(orig)?;
    let Some((mut w, mut h, mut a)) = alpha(&r, 512) else { return flat(orig, [c[0], c[1], c[2], 255]) };
    if a.iter().all(|x| *x == a[0]) { let x = a[0]; return flat(orig, [c[0], c[1], c[2], x]); }
    let (w0, h0) = (w, h);
    let mean = a.iter().map(|x| *x as f32).sum::<f32>() / a.len() as f32 / 255.;
    let mut mips = vec![];
    loop {
        let mut m = vec![];
        bc3(w, h, &a, c, &mut m);
        mips.push(m);
        if w <= 4 || h <= 4 { break; }
        let (nw, nh) = (w / 2, h / 2);
        a = (0..nw * nh).map(|i| { let (x, y) = (i % nw * 2, i / nw * 2); ((a[y * w + x] as u32 + a[y * w + x + 1] as u32 + a[(y + 1) * w + x] as u32 + a[(y + 1) * w + x + 1] as u32) / 4) as u8 }).collect();
        (w, h) = (nw, nh);
    }
    let l = linear3(c);
    let hd = header(data(&r)?, [l[0], l[1], l[2], mean], w0 as u16, h0 as u16, 2, mips.len() as u8);
    r.set(b"DATA", hd);
    r.stream = mips.into_iter().rev().flatten().collect();
    Ok(r.build())
}

fn half(x: f32) -> u32 { if x <= 6.2e-5 { return 0; } let b = x.min(65000.).to_bits(); (((b >> 23) - 112) << 10) | ((b >> 13) & 0x3ff) }

/// One BC6H block (mode 11) holding a single unsigned HDR colour.
pub fn bc6h_flat(c: [f32; 3]) -> [u8; 16] {
    let q = c.map(|x| ((half(x) * 64).div_ceil(31) >> 6).min(1023) as u128);
    let mut b = 0b00011u128;
    for i in 0..6 { b |= q[i % 3] << (5 + 10 * i); }
    b.to_le_bytes()
}

/// Flat-colour cubemap. The ambient-light data stored in the texture is kept, so heroes stay lit as before.
pub fn sky(orig: &[u8], c: Rgb, brightness: f32) -> Res<Vec<u8>> {
    let mut r = Resource::parse(orig)?;
    let mut d = data(&r)?.clone();
    if d[2] & 0x10 == 0 || d[26] != 19 { return Err("The sky texture uses a format this version doesn't know".into()); }
    let l = linear3(c).map(|x| x * brightness);
    for (i, x) in l.iter().enumerate() { d[4 + i * 4..8 + i * 4].copy_from_slice(&x.to_le_bytes()); }
    d[20..24].copy_from_slice(&[4, 0, 4, 0]);
    d[27] = 1;
    r.set(b"DATA", d);
    r.stream = bc6h_flat(l).repeat(6);
    Ok(r.build())
}

/// Colour changes made by the skin editor: `hue` in degrees, the others as factors.
#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(default)]
pub struct Adjust { pub hue: f32, pub strength: f32, pub brightness: f32 }
impl Default for Adjust { fn default() -> Self { Adjust { hue: 0., strength: 1., brightness: 1. } } }
impl Adjust {
    pub fn is_none(&self) -> bool { *self == Self::default() }
    /// Changes an sRGB colour from 0 to 1. Turning the hue keeps the largest and smallest channel, so greys stay grey.
    /// `recolour` in `window/ui/skin.js` draws the preview and must give the same result.
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let d = hi - lo;
        let c = if d <= 0. || self.hue == 0. { c } else {
            let h = if hi == c[0] { (c[1] - c[2]) / d } else if hi == c[1] { (c[2] - c[0]) / d + 2. } else { (c[0] - c[1]) / d + 4. };
            let h = (h + self.hue / 60.).rem_euclid(6.);
            [5f32, 3., 1.].map(|n| { let k = (n + h) % 6.; hi - d * k.min(4. - k).clamp(0., 1.) })
        };
        let l = c[0] * 0.2125 + c[1] * 0.7154 + c[2] * 0.0721;
        c.map(|x| ((l + (x - l) * self.strength) * self.brightness).max(0.))
    }
    fn bytes(&self, c: Rgb) -> Rgb { self.apply(c.map(|x| x as f32 / 255.)).map(|x| (x * 255. + 0.5) as u8) }
}

fn to565(c: [f32; 3]) -> [u8; 3] { [(c[0] * 31. / 255. + 0.5) as u8, (c[1] * 63. / 255. + 0.5) as u8, (c[2] * 31. / 255. + 0.5) as u8] }
fn wide(x: u8, bits: u32) -> u8 { x << (8 - bits) | x >> (2 * bits - 8) }
fn from565(c: [u8; 3]) -> [f32; 3] { [wide(c[0], 5) as f32, wide(c[1], 6) as f32, wide(c[2], 5) as f32] }
/// For each value of a channel with 5 or 6 bits, the pair of ends whose one-third mix comes closest. A plain block is off by several steps without this.
fn mixes(bits: u32) -> &'static [[u8; 2]; 256] {
    static T: [std::sync::OnceLock<[[u8; 2]; 256]>; 2] = [const { std::sync::OnceLock::new() }; 2];
    T[bits as usize - 5].get_or_init(|| std::array::from_fn(|v| {
        let all = (0..1u8 << bits).flat_map(|a| (0..1u8 << bits).map(move |b| [a, b]));
        // Ends far apart are mixed differently by some graphics cards, so near ones win a tie.
        all.min_by_key(|[a, b]| ((2 * wide(*a, bits) as i32 + wide(*b, bits) as i32 - 3 * v as i32).abs() * 64) + (*a as i32 - *b as i32).abs()).unwrap()
    }))
}

/// Packs 4×4 pixels into two end colours and a step between them for each pixel. Always the kind of block without a see-through step.
fn colour_block(px: &[Rgb; 16]) -> [u8; 8] {
    let pack = |mut a: [u8; 3], mut b: [u8; 3], mut idx: u32| {
        let u = |c: [u8; 3]| (c[0] as u16) << 11 | (c[1] as u16) << 5 | c[2] as u16;
        if u(a) < u(b) { std::mem::swap(&mut a, &mut b); idx ^= 0x5555_5555; }
        if u(a) == u(b) { idx = 0; }
        let mut o = [0; 8];
        o[..2].copy_from_slice(&u(a).to_le_bytes()); o[2..4].copy_from_slice(&u(b).to_le_bytes()); o[4..].copy_from_slice(&idx.to_le_bytes());
        o
    };
    if px.iter().all(|p| *p == px[0]) {
        let m = [mixes(5)[px[0][0] as usize], mixes(6)[px[0][1] as usize], mixes(5)[px[0][2] as usize]];
        return pack(m.map(|x| x[0]), m.map(|x| x[1]), 0xaaaa_aaaa);
    }
    let p = px.map(|c| c.map(f32::from));
    let mean: [f32; 3] = std::array::from_fn(|k| p.iter().map(|c| c[k]).sum::<f32>() / 16.);
    let mut cov = [[0f32; 3]; 3];
    for c in &p { for i in 0..3 { for j in 0..3 { cov[i][j] += (c[i] - mean[i]) * (c[j] - mean[j]); } } }
    // The direction the colours vary most in, by repeated multiplication from the channel that varies most.
    let mut v = cov[(0..3).max_by(|a, b| cov[*a][*a].total_cmp(&cov[*b][*b])).unwrap()];
    for _ in 0..4 {
        let n: [f32; 3] = std::array::from_fn(|i| cov[i][0] * v[0] + cov[i][1] * v[1] + cov[i][2] * v[2]);
        let l = n[0].abs().max(n[1].abs()).max(n[2].abs());
        if l > 0. { v = n.map(|x| x / l); }
    }
    let l = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    let v = v.map(|x| x / l);
    let at = |c: &[f32; 3]| (0..3).map(|k| (c[k] - mean[k]) * v[k]).sum::<f32>();
    let (lo, hi) = p.iter().map(at).fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t), b.max(t)));
    let mut ends = [hi, lo].map(|t| std::array::from_fn(|k| (mean[k] + v[k] * t).clamp(0., 255.)));
    let mut best = (f32::MAX, [0; 8]);
    for _ in 0..3 {
        let q = ends.map(to565);
        let (a, b) = (from565(q[0]), from565(q[1]));
        let mix = |x: f32| std::array::from_fn::<f32, 3, _>(|k| a[k] * x + b[k] * (1. - x));
        let steps = [a, b, mix(2. / 3.), mix(1. / 3.)];
        let (mut err, mut idx) = (0., 0u32);
        // Sums for the least-squares ends that suit these steps best.
        let (mut aa, mut bb, mut ab, mut ac, mut bc) = (0f32, 0f32, 0f32, [0f32; 3], [0f32; 3]);
        for (i, c) in p.iter().enumerate() {
            let far = |s: &[f32; 3]| (c[0] - s[0]) * (c[0] - s[0]) + (c[1] - s[1]) * (c[1] - s[1]) + (c[2] - s[2]) * (c[2] - s[2]);
            let (mut n, mut e) = (0, far(&steps[0]));
            for (j, s) in steps.iter().enumerate().skip(1) { let f = far(s); if f < e { (n, e) = (j, f); } }
            err += e;
            idx |= (n as u32) << (2 * i);
            let x = [1., 0., 2. / 3., 1. / 3.][n];
            aa += x * x; bb += (1. - x) * (1. - x); ab += x * (1. - x);
            for k in 0..3 { ac[k] += x * c[k]; bc[k] += (1. - x) * c[k]; }
        }
        if err >= best.0 { break; }
        best = (err, pack(q[0], q[1], idx));
        let det = aa * bb - ab * ab;
        if det.abs() < 1e-4 { break; }
        ends = [std::array::from_fn(|k| ((ac[k] * bb - bc[k] * ab) / det).clamp(0., 255.)), std::array::from_fn(|k| ((bc[k] * aa - ac[k] * ab) / det).clamp(0., 255.))];
    }
    best.1
}

/// Compresses a strip of RGBA pixels as BC3: alpha in one half of each block, colour in the other. Edges repeat to fill the last blocks.
fn bc3_strip(w: usize, h: usize, px: &[[u8; 4]], out: &mut Vec<u8>) {
    for by in 0..h.div_ceil(4) { for bx in 0..w.div_ceil(4) {
        let b: [[u8; 4]; 16] = std::array::from_fn(|i| px[(by * 4 + i / 4).min(h - 1) * w + (bx * 4 + i % 4).min(w - 1)]);
        alpha_block(b.map(|p| p[3]), out);
        out.extend(colour_block(&b.map(|p| [p[0], p[1], p[2]])));
    } }
}
/// Compresses an RGBA picture as BC3.
pub fn compress(w: usize, h: usize, px: &[[u8; 4]]) -> Vec<u8> { let mut o = vec![]; bc3_strip(w, h, px, &mut o); o }

const UNKNOWN: &str = "This picture is stored in a way this version doesn't know";
/// The stored sizes, largest first: width, height and bytes. Cubemaps, arrays and sizes compressed one by one aren't supported.
fn sizes(r: &Resource) -> Option<Vec<(usize, usize, &[u8])>> {
    let d = data(r).ok()?;
    let (w, h, fmt, mips) = layout(d);
    if d[2] & 0x70 != 0 || d[24..26] != [1, 0] || extras(d)?.contains(&4) { return None; }
    let mut end = r.stream.len();
    let mut out = vec![];
    for m in 0..mips {
        let (w, h) = ((w >> m).max(1), (h >> m).max(1));
        // Small sizes come first, so walk back from the end.
        let a = end.checked_sub(mip_size(fmt, w, h)?)?;
        out.push((w, h, &r.stream[a..end]));
        end = a;
    }
    (end == 0).then_some(out)
}
fn decode(fmt: u8, w: usize, h: usize, s: &[u8]) -> Option<Vec<[u8; 4]>> {
    if fmt == 4 { return Some(s.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()); }
    if fmt == 28 { return Some(s.chunks_exact(4).map(|p| [p[2], p[1], p[0], p[3]]).collect()); }
    let mut img = vec![0u32; w * h];
    match fmt { 1 => texture2ddecoder::decode_bc1(s, w, h, &mut img), 2 => texture2ddecoder::decode_bc3(s, w, h, &mut img), 20 => texture2ddecoder::decode_bc7(s, w, h, &mut img), _ => return None }.ok()?;
    Some(img.into_iter().map(|p| { let [b, g, r, a] = p.to_le_bytes(); [r, g, b, a] }).collect())
}
/// Width and height, if `repaint` can change this texture. The start of the file is enough.
pub fn paintable(head: &[u8]) -> Option<(usize, usize)> {
    let r = Resource::parse(head).ok()?;
    let d = data(&r).ok()?;
    let (w, h, fmt, _) = layout(d);
    ([1, 2, 4, 20, 28].contains(&fmt) && d[2] & 0x70 == 0 && d[24..26] == [1, 0] && !extras(d)?.contains(&4)).then_some((w, h))
}

pub fn size(b: &[u8]) -> Res<(usize, usize)> { let r = Resource::parse(b)?; let (w, h, ..) = layout(data(&r)?); Ok((w, h)) }

/// Where the tiny picture shown while loading is kept: 32×32 pixels in BC3, whatever the shape of the real one.
fn stand_in(d: &[u8]) -> Option<std::ops::Range<usize>> {
    let u = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize);
    let i = extras(d)?.iter().position(|t| *t == 1)?;
    let o = 36 + u(32)? + i * 12;
    let a = o + u(o)?;
    (u(o + 4)? == 1024 && a + 1024 <= d.len()).then_some(a..a + 1024)
}

/// Changes the colours of a texture and keeps everything else: its sizes, its alpha, and how the game is told to use it.
/// The result is BC3, or BC1 if nothing is see-through, because those can be made well without a large encoder.
pub fn repaint(orig: &[u8], by: &Adjust) -> Res<Vec<u8>> {
    let mut r = Resource::parse(orig)?;
    let mut d = data(&r)?.clone();
    let fmt = d[26];
    let all = sizes(&r).ok_or(UNKNOWN)?;
    // A BC1 block whose ends are in this order may have see-through pixels, which the new format can't tell from black.
    if fmt == 1 && r.stream.chunks_exact(8).any(|b| u16::from_le_bytes([b[0], b[1]]) <= u16::from_le_bytes([b[2], b[3]]) && (0..16).any(|i| b[4 + i / 4] >> (2 * (i % 4)) & 3 == 3)) { return Err(UNKNOWN.into()); }
    let (block, mut stream, mut mean, mut opaque) = (mip_size(fmt, 1, 1).ok_or(UNKNOWN)?, Vec::with_capacity(r.stream.len() * if fmt == 1 { 2 } else { 1 }), [0f64; 3], true);
    let plain = fmt == 4 || fmt == 28;
    for (w, h, s) in all.iter().rev() {
        let (w, h) = (*w, *h);
        // The average in the header comes from a small size. All of them have the same one.
        let small = w.max(h) <= 64 || stream.is_empty();
        if small { mean = [0.; 3]; }
        // A strip at a time, because a whole large texture takes 64 MB unpacked and several are done at once.
        let row = if plain { w * 16 } else { w.div_ceil(4) * block };
        for (i, strip) in s.chunks(row).enumerate() {
            let rows = 4.min(h - i * 4);
            let mut px = decode(fmt, w, rows, strip).ok_or(UNKNOWN)?;
            for p in &mut px {
                let c = by.bytes([p[0], p[1], p[2]]);
                *p = [c[0], c[1], c[2], p[3]];
                if small { for k in 0..3 { mean[k] += linear(c[k]) as f64 / (w * h) as f64; } }
                opaque &= p[3] == 255;
            }
            match fmt { 4 => stream.extend(px.iter().flatten()), 28 => stream.extend(px.iter().flat_map(|p| [p[2], p[1], p[0], p[3]])), _ => bc3_strip(w, rows, &px, &mut stream) }
        }
    }
    if !plain {
        d[26] = if opaque { 1 } else { 2 };
        if opaque { stream = stream.chunks_exact(16).flat_map(|b| &b[8..]).copied().collect(); }
    }
    for (i, x) in mean.iter().enumerate() { d[4 + i * 4..8 + i * 4].copy_from_slice(&(*x as f32).to_le_bytes()); }
    if let Some(at) = stand_in(&d) {
        let mut px = decode(2, 32, 32, &d[at.clone()]).ok_or(UNKNOWN)?;
        for p in &mut px { let c = by.bytes([p[0], p[1], p[2]]); *p = [c[0], c[1], c[2], p[3]]; }
        d[at].copy_from_slice(&compress(32, 32, &px));
    }
    r.set(b"DATA", d);
    r.stream = stream;
    Ok(r.build())
}

/// The largest stored size that is at most `max` pixels wide and high, as RGBA. If there is none, the smallest.
pub fn picture(orig: &[u8], max: usize) -> Res<(usize, usize, Vec<u8>)> {
    let r = Resource::parse(orig)?;
    let (w, h, fmt, _) = layout(data(&r)?);
    // These two hold a whole PNG file.
    if fmt == 16 || fmt == 18 {
        let i = image::load_from_memory_with_format(&r.stream, image::ImageFormat::Png).map_err(|_| UNKNOWN)?;
        let i = if w.max(h) > max { i.thumbnail(max as u32, max as u32) } else { i }.into_rgba8();
        return Ok((i.width() as usize, i.height() as usize, i.into_raw()));
    }
    let all = sizes(&r).ok_or(UNKNOWN)?;
    let (w, h, s) = *all.iter().find(|s| s.0.max(s.1) <= max).unwrap_or(all.last().unwrap());
    Ok((w, h, decode(fmt, w, h, s).ok_or(UNKNOWN)?.into_iter().flatten().collect()))
}

/// Reads a PNG file the user picked.
pub fn open_png(p: &std::path::Path) -> Res<image::RgbaImage> {
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let b = std::fs::read(p).map_err(|e| format!("Can't open {name}: {e}"))?;
    let bad = || format!("{name} isn't a PNG picture, or it's damaged. Save it as PNG in a picture editor and try again.");
    let (w, h) = image::ImageReader::with_format(std::io::Cursor::new(&b), image::ImageFormat::Png).into_dimensions().map_err(|_| bad())?;
    // Unpacked for resizing, a larger one would take gigabytes.
    if w.max(h) > 4096 { return Err(format!("{name} is {w} by {h} pixels. Make it at most 4096 on each side.")); }
    Ok(image::load_from_memory_with_format(&b, image::ImageFormat::Png).map_err(|_| bad())?.into_rgba8())
}
/// Fills `w` by `h` pixels with the middle of a picture.
pub fn fill(img: &image::RgbaImage, w: usize, h: usize) -> Vec<[u8; 4]> {
    let (iw, ih, tw, th) = (img.width() as u64, img.height() as u64, w as u64, h as u64);
    let (cw, ch) = if iw * th > ih * tw { ((ih * tw / th).max(1), ih) } else { (iw, (iw * th / tw).max(1)) };
    let part = image::imageops::crop_imm(img, ((iw - cw) / 2) as u32, ((ih - ch) / 2) as u32, cw as u32, ch as u32);
    // Colours count by how solid they are, or the hidden colour of see-through pixels would leave a dark rim.
    let solid = image::ImageBuffer::<image::Rgba<f32>, Vec<f32>>::from_fn(cw as u32, ch as u32, |x, y| { let p = image::GenericImageView::get_pixel(&*part, x, y).0.map(|v| v as f32 / 255.); image::Rgba([p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]) });
    image::imageops::resize(&solid, w as u32, h as u32, image::imageops::FilterType::Triangle).pixels().map(|p| {
        let a = p[3].clamp(0., 1.);
        let c = |x: f32| if a > 0. { ((x / a).clamp(0., 1.) * 255. + 0.5) as u8 } else { 0 };
        [c(p[0]), c(p[1]), c(p[2]), (a * 255. + 0.5) as u8]
    }).collect()
}
/// Puts a new picture into a copy of one of the game's own, with the same sizes.
pub fn replace(orig: &[u8], img: &image::RgbaImage) -> Res<Vec<u8>> {
    let mut r = Resource::parse(orig)?;
    let mut d = data(&r)?.clone();
    let (w, h, fmt, mips) = layout(&d);
    let first = fill(img, w, h);
    if fmt == 16 {
        let mut o = std::io::Cursor::new(vec![]);
        image::RgbaImage::from_raw(w as u32, h as u32, first.iter().flatten().copied().collect()).ok_or(UNKNOWN)?.write_to(&mut o, image::ImageFormat::Png).map_err(|e| format!("Couldn't store the picture: {e}"))?;
        r.stream = o.into_inner();
    } else {
        sizes(&r).ok_or(UNKNOWN)?;
        // Uncompressed, like most of the game's portraits. The few compressed ones are small.
        d[26] = 28;
        r.stream = (0..mips).rev().flat_map(|m| if m == 0 { first.clone() } else { fill(img, (w >> m).max(1), (h >> m).max(1)) }).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    }
    let mut mean = [0f64; 4];
    for p in &first { for k in 0..4 { mean[k] += if k < 3 { linear(p[k]) as f64 } else { p[3] as f64 / 255. } / first.len() as f64; } }
    for (i, x) in mean.iter().enumerate() { d[4 + i * 4..8 + i * 4].copy_from_slice(&(*x as f32).to_le_bytes()); }
    if let Some(at) = stand_in(&d) {
        let mid = image::RgbaImage::from_raw(w as u32, h as u32, first.into_iter().flatten().collect()).ok_or(UNKNOWN)?;
        d[at].copy_from_slice(&compress(32, 32, &image::imageops::resize(&mid, 32, 32, image::imageops::FilterType::Triangle).pixels().map(|p| p.0).collect::<Vec<_>>()));
    }
    r.set(b"DATA", d);
    Ok(r.build())
}
