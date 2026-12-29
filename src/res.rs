//! Compiled resource container (`*_c` files): blocks plus trailing stream data.
use crate::{kv3::{self, V}, vpk::Res};

pub struct Resource { version: u16, pub blocks: Vec<([u8; 4], Vec<u8>)>, pub stream: Vec<u8> }

fn u32at(b: &[u8], o: usize) -> Res<usize> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("Resource is cut short")?.try_into().unwrap()) as usize) }

impl Resource {
    pub fn parse(b: &[u8]) -> Res<Self> {
        let size = u32at(b, 0)?;
        let version = (u32at(b, 4)? >> 16) as u16;
        let n = u32at(b, 12)?;
        let mut o = 8 + u32at(b, 8)?;
        let mut blocks = vec![];
        for _ in 0..n.min(64) {
            let a = o + 4 + u32at(b, o + 4)?;
            let l = u32at(b, o + 8)?;
            blocks.push((b[o..o + 4].try_into().unwrap(), b.get(a..a + l).ok_or("Resource block is cut short")?.to_vec()));
            o += 12;
        }
        Ok(Resource { version, blocks, stream: b.get(size..).unwrap_or(&[]).to_vec() })
    }
    pub fn block(&self, t: &[u8; 4]) -> Res<&Vec<u8>> { self.blocks.iter().find(|b| &b.0 == t).map(|b| &b.1).ok_or_else(|| format!("Resource has no {} block", String::from_utf8_lossy(t))) }
    pub fn set(&mut self, t: &[u8; 4], d: Vec<u8>) { if let Some(b) = self.blocks.iter_mut().find(|b| &b.0 == t) { b.1 = d } else { self.blocks.push((*t, d)) } }
    pub fn kv(&self, t: &[u8; 4]) -> Res<V> { kv3::read(self.block(t)?) }
    pub fn set_kv(&mut self, t: &[u8; 4], v: &V) -> Res<()> { let f = self.block(t)?.get(4..20).ok_or("KV3 header is cut short")?.to_vec(); self.set(t, kv3::write(v, &f)?); Ok(()) }
    pub fn build(&self) -> Vec<u8> {
        let mut out = vec![0; 16 + self.blocks.len() * 12];
        for (i, (t, d)) in self.blocks.iter().enumerate() {
            while out.len() % 16 != 0 { out.push(0); }
            let (e, a) = (16 + i * 12, out.len());
            out[e..e + 4].copy_from_slice(t);
            out[e + 4..e + 8].copy_from_slice(&((a - e - 4) as u32).to_le_bytes());
            out[e + 8..e + 12].copy_from_slice(&(d.len() as u32).to_le_bytes());
            out.extend(d);
        }
        let n = out.len() as u32;
        out[..4].copy_from_slice(&n.to_le_bytes());
        out[4..6].copy_from_slice(&12u16.to_le_bytes());
        out[6..8].copy_from_slice(&self.version.to_le_bytes());
        out[8..12].copy_from_slice(&8u32.to_le_bytes());
        out[12..16].copy_from_slice(&(self.blocks.len() as u32).to_le_bytes());
        out.extend(&self.stream);
        out
    }
}

/// Paths listed in the external-reference block. Works on a truncated file as long as RERL is inside it.
pub fn refs(b: &[u8]) -> Option<Vec<String>> {
    let n = u32at(b, 12).ok()?;
    let mut o = 8 + u32at(b, 8).ok()?;
    for _ in 0..n.min(64) {
        if b.get(o..o + 4)? == b"RERL" {
            let a = o + 4 + u32at(b, o + 4).ok()?;
            let (off, c) = (u32at(b, a).ok()?, u32at(b, a + 4).ok()?);
            return (0..c).map(|i| {
                let p = a + off + i * 16 + 8;
                let q = p + u32at(b, p).ok()?;
                let s = b.get(q..)?;
                Some(String::from_utf8_lossy(&s[..s.iter().position(|x| *x == 0)?]).to_ascii_lowercase())
            }).collect();
        }
        o += 12;
    }
    Some(vec![])
}
