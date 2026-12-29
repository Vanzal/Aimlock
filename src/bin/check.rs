// Developer check: re-encodes every KV3 block of the relevant game files and compares the result.
use aimlock::{kv3::{self, V}, res::Resource, vpk::Vpk};
fn norm(v: &V) -> V { match v { V::I32(x) => V::I64(*x as i64), V::U32(x) => V::I64(*x as i64), V::U64(x) => V::I64(*x as i64), V::A(a) => V::A(a.iter().map(norm).collect()), V::O(o) => V::O(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()), x => x.clone() } }
fn flags(v: &V, c: &mut std::collections::BTreeMap<u8, usize>) { match v { V::S(_, f) => *c.entry(*f).or_default() += 1, V::A(a) => a.iter().for_each(|x| flags(x, c)), V::O(o) => o.iter().for_each(|x| flags(&x.1, c)), _ => {} } }
fn main() {
    let v = Vpk::open(std::path::Path::new(&std::env::args().nth(1).unwrap())).unwrap();
    let (mut ok, mut bad, mut same, mut diff, mut skipped) = (0, 0, 0, 0, 0);
    let mut nb = 0;
    let mut fl = std::collections::BTreeMap::new();
    for n in v.names() {
        let t: &[u8; 4] = if n.ends_with(".vmat_c") || n.ends_with(".vsndevts_c") { b"DATA" } else if n.ends_with(".vsnd_c") && n.contains("hit_indicators") { b"CTRL" } else { continue };
        let Ok(b) = v.read(n) else { skipped += 1; continue };
        let r = Resource::parse(&b).unwrap();
        let raw = r.block(t).unwrap();
        let d = match kv3::read(raw) { Ok(d) => d, Err(e) => { println!("{n}: {e}"); bad += 1; continue } };
        if n.ends_with("vsndevts_c") { flags(&d, &mut fl); }
        let w = kv3::write(&d, &raw[4..20]).unwrap();
        if norm(&kv3::read(&w).unwrap()) == norm(&d) { ok += 1 } else { bad += 1; println!("mismatch {n}") }
        if raw[0] == 4 { if raw[20..52] == w[20..52] && raw[56..68] == w[56..68] { same += 1 } else { diff += 1; if diff < 3 || raw[44]>0 && diff<600 && {nb+=1;nb<4} { println!("{n}\n {:?}\n {:?}", &raw[20..68], &w[20..68]) } } }
        let r2 = Resource::parse(&r.build()).unwrap();
        assert!(r2.blocks == r.blocks && r2.stream == r.stream);
    }
    println!("ok {ok} bad {bad} skipped {skipped}; v4 headers same {same} diff {diff}; sound flags {fl:?}");
}
