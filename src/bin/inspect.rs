// Developer check: summarises a built pack and proves every file in it parses.
use aimlock::{res::{self, Resource}, vpk::Vpk};
use std::collections::BTreeMap;
fn main() {
    let v = Vpk::open(std::path::Path::new(&std::env::args().nth(1).unwrap())).unwrap();
    let mut c: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for n in v.names() {
        let b = v.read(n).unwrap();
        let k = format!("{}.{}", n.split('/').take(2).collect::<Vec<_>>().join("/"), n.rsplit('.').next().unwrap());
        let e = c.entry(k).or_default(); e.0 += 1; e.1 += b.len(); e.2 = e.2.max(b.len());
        if n.ends_with("_c") { let r = Resource::parse(&b).unwrap(); if !n.ends_with("vtex_c") { let t = if n.ends_with("vsnd_c") { b"CTRL" } else { b"DATA" }; r.kv(t).unwrap(); } res::refs(&b).unwrap(); }
    }
    for (k, x) in &c { println!("{k}: {} files, {} KB, biggest {} KB", x.0, x.1 / 1024, x.2 / 1024); }
}
