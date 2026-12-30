//! Deadlock's crosshair: its settings, the "DL." codes players share, and where the game draws each part.
//! The code format and placement were worked out by github.com/deadlock-api/deadlock-api (MIT).
use crate::{tex::Rgb, vpk::Res};
use serde::{Deserialize, Serialize};
use std::io::Read;

/// Named and defaulted like the game's own settings. The four lines are "pips" there.
/// Sizes are in 1/1080 of the screen height, opacities go from 0 to 1.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Crosshair {
    /// Heroes with their own crosshair keep it.
    pub themed: bool,
    /// The lines don't spread while firing.
    pub pip_gap_static: bool,
    pub pip_width: i32, pub pip_height: i32, pub pip_gap: i32, pub pip_opacity: f32,
    pub pip_outline_border: i32, pub pip_outline_gap: i32, pub pip_outline_opacity: f32,
    pub dot_size: i32, pub dot_opacity: f32,
    pub dot_outline_border: i32, pub dot_outline_gap: i32, pub dot_outline_opacity: f32,
    pub colour: Rgb, pub outline: Rgb,
}
impl Default for Crosshair {
    fn default() -> Self { Crosshair { themed: false, pip_gap_static: false, pip_width: 2, pip_height: 16, pip_gap: 4, pip_opacity: 0.5, pip_outline_border: 1, pip_outline_gap: 0, pip_outline_opacity: 0.7, dot_size: 4, dot_opacity: 0.7, dot_outline_border: 2, dot_outline_gap: 0, dot_outline_opacity: 0.7, colour: [255; 3], outline: [0; 3] } }
}

/// One drawn piece in 1/1080 of the screen height, centred `centre` away from the middle of the screen. A `border` above 0 means only that much of its edge is drawn.
pub struct Part { pub centre: [f32; 2], pub size: [f32; 2], pub border: f32, pub round: bool, pub colour: Rgb, pub opacity: f32 }

enum Field<'a> { Bool(&'a mut bool), Int(&'a mut i32), Float(&'a mut f32), Byte(&'a mut u8) }

/// The game's revision number for this list of settings.
const REVISION: u32 = 6712;
const NONE: &str = "There's no crosshair code there. Copy one first, it starts with DL.";
const DAMAGED: &str = "That crosshair code is damaged or incomplete. Copy the whole code and try again.";

impl Crosshair {
    /// Ready-made shapes to start from. Each keeps the chosen colour except the game's own.
    pub const STARTERS: [(&'static str, fn(Rgb) -> Crosshair); 6] = [
        ("Cross", |c| Self::cross(c, 6, -4)),
        ("Small", |c| Self::cross(c, 4, -6)),
        ("Cross and dot", |c| Crosshair { dot_opacity: 1., dot_outline_opacity: 0.8, ..Self::cross(c, 6, -2) }),
        ("Dot", |c| Crosshair { pip_opacity: 0., pip_outline_opacity: 0., dot_size: 6, dot_opacity: 1., dot_outline_opacity: 0.8, ..Self::cross(c, 6, -4) }),
        ("Ring", |c| Crosshair { pip_opacity: 0., pip_outline_opacity: 0., dot_size: 14, dot_outline_border: 2, dot_outline_opacity: 1., outline: c, ..Self::cross(c, 6, -4) }),
        ("Game default", |_| Crosshair::default()),
    ];
    fn cross(colour: Rgb, height: i32, gap: i32) -> Crosshair { Crosshair { pip_gap_static: true, pip_height: height, pip_gap: gap, pip_opacity: 1., pip_outline_opacity: 0.8, dot_opacity: 0., dot_outline_border: 1, dot_outline_opacity: 0., colour, ..Crosshair::default() } }

    /// Every setting in a code, in the order the game writes them.
    fn fields(&mut self) -> [(&'static str, Field<'_>); 20] {
        use Field::*;
        let ([r, g, b], [or, og, ob]) = (&mut self.colour, &mut self.outline);
        [
            ("themed", Bool(&mut self.themed)), ("pip_gap_static", Bool(&mut self.pip_gap_static)),
            ("pip_width", Int(&mut self.pip_width)), ("pip_height", Int(&mut self.pip_height)), ("pip_gap", Int(&mut self.pip_gap)), ("pip_opacity", Float(&mut self.pip_opacity)),
            ("pip_outline_border", Int(&mut self.pip_outline_border)), ("pip_outline_gap", Int(&mut self.pip_outline_gap)), ("pip_outline_opacity", Float(&mut self.pip_outline_opacity)),
            ("dot_size", Int(&mut self.dot_size)), ("dot_opacity", Float(&mut self.dot_opacity)),
            ("dot_outline_border", Int(&mut self.dot_outline_border)), ("dot_outline_gap", Int(&mut self.dot_outline_gap)), ("dot_outline_opacity", Float(&mut self.dot_outline_opacity)),
            ("color_r", Byte(r)), ("color_g", Byte(g)), ("color_b", Byte(b)), ("outline_color_r", Byte(or)), ("outline_color_g", Byte(og)), ("outline_color_b", Byte(ob)),
        ]
    }

    /// The code Deadlock's "Paste & apply code" button takes.
    pub fn encode(mut self) -> String {
        let mut list = vec![];
        for (name, f) in self.fields() {
            let v = match f { Field::Bool(v) => v.to_string(), Field::Int(v) => v.to_string(), Field::Float(v) => v.to_string(), Field::Byte(v) => v.to_string() };
            let mut one = vec![];
            record(&mut one, 1, &varint(key(name)));
            record(&mut one, 2, v.as_bytes());
            record(&mut list, 2, &one);
        }
        let mut body = vec![];
        record(&mut body, 1, &varint(REVISION));
        record(&mut body, 2, &list);
        let mut b = vec![1, 0];
        b.extend(crc32fast::hash(&body).to_le_bytes());
        b.extend(body);
        format!("DL.{}", base64(&b))
    }

    /// Reads the first code in `text`. Settings it leaves out keep the game's defaults.
    pub fn decode(text: &str) -> Res<Crosshair> {
        let b = unbase64(text.split_whitespace().find_map(|w| w.strip_prefix("DL.")).ok_or(NONE)?).ok_or(DAMAGED)?;
        if b.first().is_some_and(|v| *v != 1) { return Err("That code is from a newer Deadlock than this Aimlock understands. Look for a newer Aimlock.".into()); }
        let (head, mut body) = (b.get(..6).ok_or(DAMAGED)?, b[6..].to_vec());
        if head[1] & 1 != 0 {
            let mut v = vec![];
            ruzstd::decoding::StreamingDecoder::new(&body[..]).map_err(|_| DAMAGED)?.take(1 << 16).read_to_end(&mut v).map_err(|_| DAMAGED)?;
            body = v;
        }
        if crc32fast::hash(&body).to_le_bytes() != head[2..6] { return Err(DAMAGED.into()); }
        let (mut c, mut known) = (Crosshair::default(), false);
        for (_, list) in records(&body).ok_or(DAMAGED)?.into_iter().filter(|r| r.0 == 2) {
            for (_, one) in records(list).ok_or(DAMAGED)? {
                let one = records(one).ok_or(DAMAGED)?;
                let part = |t| one.iter().find(|r| r.0 == t).map(|r| r.1);
                let (Some(k), Some(v)) = (part(1).and_then(|mut k| read_varint(&mut k)), part(2)) else { continue };
                let n = match std::str::from_utf8(v) { Ok("true") => 1., Ok(s) => s.parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(0.), Err(_) => 0. };
                let Some((_, f)) = c.fields().into_iter().find(|f| key(f.0) == k) else { continue };
                match f { Field::Bool(v) => *v = n != 0., Field::Int(v) => *v = n as i32, Field::Float(v) => *v = n as f32, Field::Byte(v) => *v = n as i32 as u8 }
                known = true;
            }
        }
        if !known { return Err("That Deadlock code has no crosshair in it. Copy one from Settings, Game, Reticle.".into()); }
        Ok(c)
    }

    /// The pieces in the order the game paints them. The gap is rounded differently on taller screens, so `height` is the screen's in pixels.
    pub fn parts(&self, height: f32) -> [Part; 10] {
        let edge = |border: f32, o: f32| if border > 0. { o.clamp(0., 1.) } else { 0. };
        let (dot, ring) = (self.dot_size as f32, self.dot_outline_border as f32);
        let (w, h, border) = (self.pip_width as f32, self.pip_height as f32, self.pip_outline_border as f32);
        // The gap runs to the middle of a line, not its end, and stops shrinking at -14.
        let far = 4. + (height / 160.).round_ties_even() + (self.pip_gap as f32).max(-14.);
        let line = |x: f32, y: f32, out: bool| {
            let (w, h) = if x == 0. { (w, h) } else { (h, w) };
            let grow = if out { 2. * border + self.pip_outline_gap as f32 } else { 0. };
            Part { centre: [x, y], size: [w + grow, h + grow], border: if out { border } else { 0. }, round: false, colour: if out { self.outline } else { self.colour }, opacity: if out { edge(border, self.pip_outline_opacity) } else { self.pip_opacity.clamp(0., 1.) } }
        };
        let round = |d: f32, border: f32, colour: Rgb, opacity: f32| Part { centre: [0.; 2], size: [d; 2], border, round: true, colour, opacity };
        [
            round(dot + 2. * ring + self.dot_outline_gap as f32, ring, self.outline, edge(ring, self.dot_outline_opacity)),
            round(dot, 0., self.colour, self.dot_opacity.clamp(0., 1.)),
            line(0., -far, false), line(0., -far, true), line(far, 0., false), line(far, 0., true),
            line(0., far, false), line(0., far, true), line(-far, 0., false), line(-far, 0., true),
        ]
    }

    /// How strong the visible outline is. The game keeps one for the lines and one for the dot.
    pub fn outline_opacity(&self) -> f32 {
        let (border, o) = if self.pip_opacity > 0. { (self.pip_outline_border, self.pip_outline_opacity) } else { (self.dot_outline_border, self.dot_outline_opacity) };
        if border > 0 { o } else { 0. }
    }
    pub fn set_outline(&mut self, o: f32) {
        let lines = self.pip_opacity > 0.;
        if lines { self.pip_outline_opacity = o; self.pip_outline_border = self.pip_outline_border.max(1); }
        if !lines || self.dot_opacity > 0. || self.dot_outline_opacity > 0. { self.dot_outline_opacity = o; self.dot_outline_border = self.dot_outline_border.max(1); }
    }
    /// Hiding the lines or the dot hides its outline too, or the game would draw an empty one. `edge` is its strength when shown again.
    pub fn set_lines(&mut self, o: f32, edge: f32) {
        if (o > 0.) != (self.pip_opacity > 0.) { self.pip_outline_opacity = if o > 0. { edge } else { 0. }; }
        self.pip_opacity = o;
    }
    pub fn set_dot(&mut self, o: f32, edge: f32) {
        if (o > 0.) != (self.dot_opacity > 0.) { self.dot_outline_opacity = if o > 0. { edge } else { 0. }; }
        self.dot_opacity = o;
    }
    /// An outline in the crosshair's own colour, as rings have, follows it. A black one stays black.
    pub fn set_colour(&mut self, c: Rgb) {
        if self.outline == self.colour && self.colour != [0; 3] { self.outline = c; }
        self.colour = c;
    }
}

/// The game names settings in a code by the MurmurHash2 of their console name.
fn key(name: &str) -> u32 {
    const M: u32 = 0x5bd1e995;
    let name = [b"crosshair_", name.as_bytes()].concat();
    let mut h = 0x4453_4554 ^ name.len() as u32;
    let words = name.chunks_exact(4);
    let rest = words.remainder();
    for w in words { let k = u32::from_le_bytes([w[0], w[1], w[2], w[3]]).wrapping_mul(M); h = h.wrapping_mul(M) ^ (k ^ k >> 24).wrapping_mul(M); }
    if !rest.is_empty() { for (i, b) in rest.iter().enumerate() { h ^= (*b as u32) << (8 * i); } h = h.wrapping_mul(M); }
    h = (h ^ h >> 13).wrapping_mul(M);
    h ^ h >> 15
}

fn varint(mut n: u32) -> Vec<u8> { let mut v = vec![]; while n > 127 { v.push(n as u8 | 128); n >>= 7; } v.push(n as u8); v }
fn read_varint(b: &mut &[u8]) -> Option<u32> {
    let mut n = 0u64;
    for i in 0..5 { let (x, rest) = b.split_first()?; *b = rest; n |= ((x & 127) as u64) << (7 * i); if x & 128 == 0 { return u32::try_from(n).ok(); } }
    None
}
fn record(out: &mut Vec<u8>, tag: u32, body: &[u8]) { out.extend(varint(tag)); out.extend(varint(body.len() as u32)); out.extend(body); }
fn records(mut b: &[u8]) -> Option<Vec<(u32, &[u8])>> {
    let mut v = vec![];
    while !b.is_empty() {
        let (tag, n) = (read_varint(&mut b)?, read_varint(&mut b)? as usize);
        v.push((tag, b.get(..n)?));
        b = &b[n..];
    }
    Some(v)
}

/// Base64 with the game's own last two characters.
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._";
fn base64(b: &[u8]) -> String {
    b.chunks(3).flat_map(|c| {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        (0..4).map(move |i| if i > c.len() { '=' } else { DIGITS[(n >> (18 - 6 * i) & 63) as usize] as char })
    }).collect()
}
fn unbase64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=').as_bytes();
    if s.len() % 4 == 1 { return None; }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.chunks(4) {
        let mut n = 0u32;
        for (i, b) in c.iter().enumerate() { n |= (DIGITS.iter().position(|d| d == b)? as u32) << (18 - 6 * i); }
        out.extend(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}
