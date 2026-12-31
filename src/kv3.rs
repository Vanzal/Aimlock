//! Binary KeyValues3: reads v4 and v5, writes v4 (LZ4), the two versions the game ships.
use crate::vpk::Res;

#[derive(Clone, Debug, PartialEq)]
pub enum V { Null, Bool(bool), I32(i32), U32(u32), I64(i64), U64(u64), F(f64), S(String, u8), Blob(Vec<u8>), A(Vec<V>), O(Vec<(String, V)>) }

impl V {
    pub fn get(&self, k: &str) -> Option<&V> { if let V::O(o) = self { o.iter().find(|x| x.0 == k).map(|x| &x.1) } else { None } }
    pub fn get_mut(&mut self, k: &str) -> Option<&mut V> { if let V::O(o) = self { o.iter_mut().find(|x| x.0 == k).map(|x| &mut x.1) } else { None } }
    pub fn set(&mut self, k: &str, v: V) { if let Some(x) = self.get_mut(k) { *x = v } else if let V::O(o) = self { o.push((k.into(), v)) } }
    pub fn str(&self) -> Option<&str> { if let V::S(s, _) = self { Some(s) } else { None } }
    pub fn arr(&self) -> &[V] { if let V::A(a) = self { a } else { &[] } }
    pub fn arr_mut(&mut self) -> Option<&mut Vec<V>> { if let V::A(a) = self { Some(a) } else { None } }
    pub fn num(&self) -> Option<f64> { Some(match self { V::F(x) => *x, V::I32(x) => *x as f64, V::U32(x) => *x as f64, V::I64(x) => *x as f64, V::U64(x) => *x as f64, V::Bool(b) => *b as u8 as f64, _ => return None }) }
    pub fn strings<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self { V::S(s, _) => out.push(s), V::A(a) => a.iter().for_each(|x| x.strings(out)), V::O(o) => o.iter().for_each(|x| x.1.strings(out)), _ => {} }
    }
}

struct C<'a> { b: &'a [u8], o: usize }
impl<'a> C<'a> {
    fn take(&mut self, n: usize) -> Res<&'a [u8]> { let r = self.b.get(self.o..self.o.saturating_add(n)).ok_or("KV3 data is cut short")?; self.o += n; Ok(r) }
    fn u8(&mut self) -> Res<u8> { Ok(self.take(1)?[0]) }
    fn u16(&mut self) -> Res<u16> { Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap())) }
    fn u32(&mut self) -> Res<u32> { Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
    fn u64(&mut self) -> Res<u64> { Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap())) }
    fn z(&mut self) -> Res<String> {
        let r = &self.b[self.o.min(self.b.len())..];
        let n = r.iter().position(|x| *x == 0).ok_or("KV3 string is cut short")?;
        self.o += n + 1;
        Ok(String::from_utf8_lossy(&r[..n]).into_owned())
    }
}

fn unpack(m: u32, s: &[u8], n: usize) -> Res<Vec<u8>> {
    if n > 1 << 28 { return Err("KV3 block is too large".into()); }
    match m {
        0 => Ok(s.to_vec()),
        1 => lz4_flex::block::decompress(s, n).map_err(|e| e.to_string()),
        2 => { use std::io::Read; let mut v = vec![]; ruzstd::decoding::StreamingDecoder::new(s).map_err(|e| e.to_string())?.take(n as u64 + 1).read_to_end(&mut v).map_err(|e| e.to_string())?; Ok(v) }
        _ => Err("Unknown KV3 compression".into()),
    }
}

/// Blobs under LZ4 are split into 16 KiB frames; each frame may refer back to earlier output.
fn unchain(b: &[u8], blobs: &[u32], frames: &mut C) -> Res<Vec<u8>> {
    let (mut out, mut c) = (Vec::<u8>::new(), C { b, o: 0 });
    for n in blobs {
        let mut left = *n as usize;
        while left > 0 {
            let k = left.min(16384);
            let f = frames.u16()? as usize;
            let dict = out.len().saturating_sub(65536);
            let d = lz4_flex::block::decompress_with_dict(c.take(f)?, k, &out[dict..]).map_err(|e| e.to_string())?;
            if d.len() != k { return Err("KV3 blob is cut short".into()); }
            out.extend(d);
            left -= k;
        }
    }
    Ok(out)
}

/// The four value lanes (bytes, shorts, ints, doubles) of one buffer.
struct Lanes<'a> { l1: C<'a>, l2: C<'a>, l4: C<'a>, l8: C<'a> }
fn lanes(b: &[u8], mut o: usize, n: [usize; 4], force: bool) -> (Lanes<'_>, usize) {
    let mut at = |i: usize, sz: usize| { if n[i] > 0 || force { o = o.div_ceil(sz) * sz; } let s = o; o += n[i] * sz; C { b, o: s } };
    let (l1, l2, l4, l8) = (at(0, 1), at(1, 2), at(2, 4), at(3, 8));
    (Lanes { l1, l2, l4, l8 }, o)
}

/// Room for the values of one file. The game's largest need a fraction of this.
const MOST: usize = 1 << 28;
struct Rd<'a> { l: Vec<Lanes<'a>>, members: Option<C<'a>>, types: C<'a>, st: Vec<String>, blobs: std::vec::IntoIter<u32>, blob: Vec<u8>, bo: usize, room: usize }
impl Rd<'_> {
    fn ty(&mut self) -> Res<(u8, u8)> { let t = self.types.u8()?; Ok(if t & 0x80 != 0 { (t & 0x3f, self.types.u8()?) } else { (t, 0) }) }
    /// Some values take no bytes and strings can be used again and again, so a tiny damaged file could otherwise fill the memory.
    fn spend(&mut self, n: usize) -> Res<()> { self.room = self.room.checked_sub(n).ok_or("KV3 data is damaged or too large")?; Ok(()) }
    fn text(&mut self, i: usize, e: &str) -> Res<String> { let s = self.st.get(i).ok_or(e)?.clone(); self.spend(s.len())?; Ok(s) }
    fn val(&mut self, t: (u8, u8), a: usize, depth: u32) -> Res<V> {
        self.spend(size_of::<(String, V)>())?;
        if depth > 200 { return Err("KV3 is nested too deeply".into()); }
        let l = &mut self.l[a];
        Ok(match t.0 {
            1 => V::Null, 2 => V::Bool(l.l1.u8()? == 1), 3 => V::I64(l.l8.u64()? as i64), 4 => V::U64(l.l8.u64()?), 5 => V::F(f64::from_bits(l.l8.u64()?)),
            6 => { let i = l.l4.u32()? as i32; V::S(if i < 0 { String::new() } else { self.text(i as usize, "KV3 string index is out of range")? }, t.1) }
            7 => { let n = self.blobs.next().ok_or("KV3 blob is missing")? as usize; let r = self.blob.get(self.bo..self.bo + n).ok_or("KV3 blob is cut short")?.to_vec(); self.bo += n; V::Blob(r) }
            8 => { let n = l.l4.u32()?; let mut v = vec![]; for _ in 0..n { let t = self.ty()?; v.push(self.val(t, a, depth + 1)?); } V::A(v) }
            9 => {
                let n = match &mut self.members { Some(m) => m.u32()?, None => l.l4.u32()? };
                let mut v = vec![];
                for _ in 0..n { let k = self.l[a].l4.u32()? as usize; let k = self.text(k, "KV3 key index is out of range")?; let t = self.ty()?; v.push((k, self.val(t, a, depth + 1)?)); }
                V::O(v)
            }
            10 | 24 | 25 => {
                let n = if t.0 == 10 { l.l4.u32()? } else { l.l1.u8()? as u32 };
                let e = self.ty()?;
                let b = if t.0 == 25 { 0 } else { a };
                let mut v = vec![];
                for _ in 0..n { v.push(self.val(e, b, depth + 1)?); }
                V::A(v)
            }
            11 => V::I32(l.l4.u32()? as i32), 12 => V::U32(l.l4.u32()?), 13 => V::Bool(true), 14 => V::Bool(false), 15 => V::I64(0), 16 => V::I64(1), 17 => V::F(0.), 18 => V::F(1.),
            19 => V::F(f32::from_bits(l.l4.u32()?) as f64), 20 => V::I32(l.l2.u16()? as i16 as i32), 21 => V::U32(l.l2.u16()? as u32),
            22 => V::I32(l.l1.u8()? as i8 as i32), 23 => V::U32(l.l1.u8()? as u32), 26 => V::U32(0), 27 => V::U32(1),
            x => return Err(format!("Unknown KV3 type {x}. The game's file format may have changed.")),
        })
    }
}

pub fn read(b: &[u8]) -> Res<V> {
    if b.get(1..4) != Some(b"3VK") || !(4..=5).contains(&b[0]) { return Err("Unknown KV3 version. The game's file format may have changed.".into()); }
    let v5 = b[0] == 5;
    let mut h = C { b, o: 20 };
    let method = h.u32()?; h.u32()?;
    let (n1, n4, n8, types) = (h.u32()? as usize, h.u32()? as usize, h.u32()? as usize, h.u32()? as usize);
    h.u32()?;
    let (us, cs, bc, bt) = (h.u32()? as usize, h.u32()? as usize, h.u32()?, h.u32()? as usize);
    let n2 = h.u32()? as usize; h.u32()?;
    let mut sizes = vec![];
    // Blob sizes, then the end marker; the cursor is left on the LZ4 frame sizes.
    let mut tail = |c: &mut C| -> Res<()> { for _ in 0..bc { sizes.push(c.u32()?); } if c.u32()? != 0xffeedd00 { return Err("KV3 layout has changed".into()); } Ok(()) };
    if v5 {
        let mut f = [0usize; 12];
        for x in &mut f { *x = h.u32()? as usize; }
        let (c0, c1) = if method == 0 { (f[0], f[2]) } else { (f[1], f[3]) };
        let b0 = unpack(method, h.take(c0)?, f[0])?;
        let b1 = unpack(method, h.take(c1)?, f[2])?;
        let mut blob = vec![];
        if bt > 0 && method != 1 { blob = unpack(method, h.take(if method == 0 { bt } else { cs.saturating_sub(c0 + c1) })?, bt)?; }
        let (mut a, _) = lanes(&b0, 0, [n1, n2, n4, n8], false);
        let n = a.l4.u32()?;
        let st = (0..n).map(|_| a.l1.z()).collect::<Res<Vec<_>>>()?;
        let (d, e) = lanes(&b1, f[9] * 4, [f[4], f[5], f[6], f[7]], false);
        let mut t = C { b: &b1, o: e + types };
        tail(&mut t)?;
        if bt > 0 && method == 1 { blob = unchain(&b[h.o..], &sizes, &mut t)?; }
        let mut r = Rd { l: vec![a, d], members: Some(C { b: &b1, o: 0 }), types: C { b: &b1, o: e }, st, blobs: sizes.into_iter(), blob, bo: 0, room: MOST };
        let t = r.ty()?;
        r.val(t, 1, 0)
    } else {
        let b0 = unpack(method, h.take(cs)?, us + if method == 2 { bt } else { 0 })?;
        let (mut a, e) = lanes(&b0, 0, [n1, n2, n4, n8], true);
        let mut t = C { b: &b0, o: e };
        let n = a.l4.u32()?;
        let st = (0..n).map(|_| t.z()).collect::<Res<Vec<_>>>()?;
        let mut e2 = C { b: &b0, o: e + types };
        tail(&mut e2)?;
        let blob = if method == 1 { unchain(&b[h.o..], &sizes, &mut e2)? } else { b0.get(e + types + 4 * bc as usize + 4..).unwrap_or(&[]).to_vec() };
        let mut r = Rd { l: vec![a], members: None, types: t, st, blobs: sizes.into_iter(), blob, bo: 0, room: MOST };
        let t = r.ty()?;
        r.val(t, 0, 0)
    }
}

#[derive(Default)]
struct Wr { l4: Vec<u8>, l8: Vec<u8>, types: Vec<u8>, st: Vec<String>, ix: std::collections::HashMap<String, u32>, objs: u32, arrs: u32, blobs: Vec<Vec<u8>> }
impl Wr {
    fn id(&mut self, s: &str) -> u32 { if let Some(i) = self.ix.get(s) { return *i; } let i = self.st.len() as u32; self.st.push(s.into()); self.ix.insert(s.into(), i); i }
    fn i(&mut self, x: u32) { self.l4.extend(x.to_le_bytes()) }
    fn put(&mut self, v: &V) -> Res<()> {
        let mut t = |x: u8| self.types.push(x);
        match v {
            V::Null => t(1), V::Bool(b) => t(if *b { 13 } else { 14 }),
            V::I64(0) => t(15), V::I64(1) => t(16), V::I64(x) => { t(3); self.l8.extend(x.to_le_bytes()) } V::U64(x) => { t(4); self.l8.extend(x.to_le_bytes()) }
            V::I32(x) => { t(11); self.i(*x as u32) } V::U32(x) => { t(12); self.i(*x) }
            V::F(x) if x.to_bits() == 0 => t(17), V::F(x) if *x == 1. => t(18), V::F(x) => { t(5); self.l8.extend(x.to_le_bytes()) }
            V::S(s, f) => { if *f != 0 { t(0x86); t(*f) } else { t(6) } let i = if s.is_empty() { u32::MAX } else { self.id(s) }; self.i(i) }
            V::A(a) => { t(8); self.arrs += 1; self.i(a.len() as u32); for x in a { self.put(x)?; } }
            V::O(o) => { t(9); self.objs += 1; self.i(o.len() as u32); for (k, x) in o { let i = self.id(k); self.i(i); self.put(x)?; } }
            V::Blob(b) => { t(7); self.blobs.push(b.clone()) }
        }
        Ok(())
    }
}

/// `format` is the 16-byte format GUID of the block being replaced.
pub fn write(v: &V, format: &[u8]) -> Res<Vec<u8>> {
    let mut w = Wr::default();
    w.i(0);
    w.put(v)?;
    let n = w.st.len() as u32;
    w.l4[..4].copy_from_slice(&n.to_le_bytes());
    let mut u = w.l4.clone();
    while u.len() % 8 != 0 { u.push(0); }
    u.extend(&w.l8);
    let mut types = vec![];
    for s in &w.st { types.extend(s.as_bytes()); types.push(0); }
    types.extend(&w.types);
    u.extend(&types);
    let (mut frames, mut sizes) = (vec![], vec![]);
    for b in &w.blobs {
        u.extend((b.len() as u32).to_le_bytes());
        for f in b.chunks(16384) { let c = lz4_flex::block::compress(f); sizes.extend((c.len() as u16).to_le_bytes()); frames.extend(c); }
    }
    let total: usize = w.blobs.iter().map(Vec::len).sum();
    if total > 0 { frames.extend(0xffeedd00u32.to_le_bytes()); }
    u.extend(0xffeedd00u32.to_le_bytes());
    u.extend(&sizes);
    let c = lz4_flex::block::compress(&u);
    let mut out = b"\x043VK".to_vec();
    out.extend(format);
    out.extend(1u32.to_le_bytes()); out.extend(0u16.to_le_bytes()); out.extend(16384u16.to_le_bytes());
    for x in [0, w.l4.len() / 4, w.l8.len() / 8, types.len()] { out.extend((x as u32).to_le_bytes()); }
    for x in [w.objs, w.arrs] { out.extend((x.min(65535) as u16).to_le_bytes()); }
    for x in [u.len(), c.len(), w.blobs.len(), total, 0, sizes.len()] { out.extend((x as u32).to_le_bytes()); }
    out.extend(c);
    out.extend(frames);
    Ok(out)
}

/// Just the string table: enough to see which files a block mentions, without decoding its values.
pub fn string_table(b: &[u8]) -> Res<Vec<String>> {
    if b.get(..4) != Some(b"\x053VK") { let v = read(b)?; let mut s = vec![]; v.strings(&mut s); return Ok(s.into_iter().map(Into::into).collect()); }
    let mut h = C { b, o: 20 };
    let method = h.u32()?; h.u32()?;
    let n = [h.u32()? as usize, h.u32()? as usize, h.u32()? as usize];
    h.take(24)?;
    let n2 = h.u32()? as usize; h.u32()?;
    let (size, packed) = (h.u32()? as usize, h.u32()? as usize);
    h.take(40)?;
    let b0 = unpack(method, h.take(if method == 0 { size } else { packed })?, size)?;
    let (mut a, _) = lanes(&b0, 0, [n[0], n2, n[1], n[2]], false);
    let n = a.l4.u32()?;
    (0..n).map(|_| a.l1.z()).collect()
}
