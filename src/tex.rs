//! Compiled textures: flat colours, alpha-preserving recolours and flat cubemap skies.
use crate::{res::Resource, vpk::Res};

pub type Rgb = [u8; 3];
pub fn linear(c: u8) -> f32 { let x = c as f32 / 255.; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }
pub fn linear3(c: Rgb) -> [f32; 3] { c.map(linear) }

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
    let (w, h, fmt, mips) = (u16::from_le_bytes([d[20], d[21]]) as usize, u16::from_le_bytes([d[22], d[23]]) as usize, d[26], d[27] as usize);
    let (eo, ec) = (u32::from_le_bytes(d[32..36].try_into().ok()?) as usize, u32::from_le_bytes(d[36..40].try_into().ok()?) as usize);
    for i in 0..ec { if d.get(32 + eo + i * 12)? == &4 { return None; } } // individually compressed mips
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

fn bc3(w: usize, h: usize, a: &[u8], c: Rgb, out: &mut Vec<u8>) {
    let c565 = ((c[0] as u32 * 31 + 127) / 255) << 11 | ((c[1] as u32 * 63 + 127) / 255) << 5 | (c[2] as u32 * 31 + 127) / 255;
    for by in 0..h.div_ceil(4) { for bx in 0..w.div_ceil(4) {
        let px: [u8; 16] = std::array::from_fn(|i| a[(by * 4 + i / 4).min(h - 1) * w + (bx * 4 + i % 4).min(w - 1)]);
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
