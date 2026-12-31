//! Valve VPK archives: reader (v1/v2, multi-part) and single-file v2 writer.
use std::{collections::{BTreeMap, BTreeSet, HashMap}, fs::File, io::{BufWriter, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}};

pub type Res<T> = Result<T, String>;
const SIG: u32 = 0x55aa1234;
const EMBEDDED: u16 = 0x7fff;

#[derive(Clone)]
struct Entry { crc: u32, archive: u16, offset: u32, len: u32, preload: Vec<u8> }

pub struct Vpk { path: PathBuf, data_start: u64, files: HashMap<String, Entry> }

fn u16at(d: &[u8], o: usize) -> Option<u16> { Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?)) }
fn u32at(d: &[u8], o: usize) -> Option<u32> { Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?)) }

impl Vpk {
    pub fn open(path: &Path) -> Res<Self> {
        let bad = || format!("{} is not a readable VPK", path.display());
        let mut f = File::open(path).map_err(|e| format!("Can't open {}: {e}", path.display()))?;
        let size = f.metadata().map_err(|e| e.to_string())?.len();
        let mut h = [0u8; 28];
        f.read_exact(&mut h[..12]).map_err(|_| bad())?;
        if u32at(&h, 0) != Some(SIG) { return Err(bad()); }
        let head = match u32at(&h, 4) { Some(1) => 12u64, Some(2) => 28, _ => return Err(bad()) };
        let tree = u32at(&h, 8).unwrap() as u64;
        if head + tree > size { return Err(bad()); }
        f.seek(SeekFrom::Start(head)).map_err(|e| e.to_string())?;
        let mut d = vec![0; tree as usize];
        f.read_exact(&mut d).map_err(|_| bad())?;
        let files = Self::tree(&d).ok_or_else(bad)?;
        Ok(Vpk { path: path.into(), data_start: head + tree, files })
    }

    fn tree(d: &[u8]) -> Option<HashMap<String, Entry>> {
        let mut o = 0;
        let s = |o: &mut usize| -> Option<String> {
            let n = d.get(*o..)?.iter().position(|b| *b == 0)?;
            let r = String::from_utf8_lossy(&d[*o..*o + n]).into_owned();
            *o += n + 1;
            Some(r)
        };
        let mut files = HashMap::new();
        loop {
            let ext = s(&mut o)?;
            if ext.is_empty() { return Some(files); }
            loop {
                let dir = s(&mut o)?;
                if dir.is_empty() { break; }
                loop {
                    let name = s(&mut o)?;
                    if name.is_empty() { break; }
                    let pre = u16at(d, o + 4)? as usize;
                    let e = Entry { crc: u32at(d, o)?, archive: u16at(d, o + 6)?, offset: u32at(d, o + 8)?, len: u32at(d, o + 12)?, preload: d.get(o + 18..o + 18 + pre)?.to_vec() };
                    o += 18 + pre;
                    let mut p = String::new();
                    if dir != " " { p.push_str(&dir); p.push('/'); }
                    p.push_str(&name);
                    if ext != " " { p.push('.'); p.push_str(&ext); }
                    files.insert(p.to_ascii_lowercase(), e);
                }
            }
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &String> { self.files.keys() }
    pub fn has(&self, n: &str) -> bool { self.files.contains_key(n) }
    pub fn len(&self, n: &str) -> usize { self.files.get(n).map_or(0, |e| e.preload.len() + e.len as usize) }
    pub fn read(&self, n: &str) -> Res<Vec<u8>> { self.read_head(n, usize::MAX) }
    /// Names the pack by what's in it, so a renamed or moved copy is still recognised.
    pub fn id(&self) -> String {
        let mut f: Vec<_> = self.files.iter().collect();
        f.sort_unstable_by_key(|x| x.0);
        let mut m = md5::Context::new();
        for (n, e) in f { m.consume(n); m.consume([0]); m.consume(e.crc.to_le_bytes()); m.consume(((e.preload.len() + e.len as usize) as u32).to_le_bytes()); }
        format!("{:x}", m.compute())
    }
    /// Numbers of the other files this pack keeps its contents in.
    pub fn parts(&self) -> BTreeSet<u16> { self.files.values().filter(|e| e.archive != EMBEDDED && e.len > 0).map(|e| e.archive).collect() }
    pub fn part(&self, n: u16) -> PathBuf { self.path.with_file_name(self.path.file_name().unwrap_or_default().to_string_lossy().replace("_dir.vpk", &format!("_{n:03}.vpk"))) }

    /// Reads at most `max` bytes, which keeps header-only scans of large models fast.
    pub fn read_head(&self, n: &str, max: usize) -> Res<Vec<u8>> {
        let e = self.files.get(n).ok_or_else(|| format!("{n} is missing from the game files"))?;
        let (p, off) = if e.archive == EMBEDDED { (self.path.clone(), self.data_start + e.offset as u64) } else { (self.part(e.archive), e.offset as u64) };
        let mut out = e.preload.clone();
        let want = (e.len as usize).min(max.saturating_sub(out.len()));
        if want > 0 {
            let mut f = File::open(&p).map_err(|x| format!("Can't open {}: {x}", p.display()))?;
            f.seek(SeekFrom::Start(off)).map_err(|x| x.to_string())?;
            f.take(want as u64).read_to_end(&mut out).map_err(|x| x.to_string())?;
            if out.len() != e.preload.len() + want { return Err(format!("{n} is cut short. Verify the game files in Steam.")); }
        }
        Ok(out)
    }
}

/// Writes a self-contained `_dir.vpk`, via a temporary file so a failure never leaves half a pack.
/// Goes straight to disk, because a pack of textures can be larger than the memory left over.
pub fn write(path: &Path, files: &BTreeMap<String, Vec<u8>>) -> Res<()> {
    // Offsets are 32-bit, and whether the game reads them as signed is unknown, so stay below both limits.
    let size: usize = files.values().map(Vec::len).sum();
    if size >= (1 << 31) - (1 << 24) { return Err("This pack would be over 2 GB, which Deadlock may not load. Pick a lower texture detail.".into()); }
    let mut t: BTreeMap<&str, BTreeMap<&str, Vec<(&str, &Vec<u8>)>>> = BTreeMap::new();
    for (p, b) in files {
        let (dir, f) = p.rsplit_once('/').unwrap_or((" ", p));
        let (name, ext) = f.rsplit_once('.').unwrap_or((f, " "));
        t.entry(ext).or_default().entry(dir).or_default().push((name, b));
    }
    let (mut tree, mut data, mut at) = (vec![], vec![], 0u32);
    let z = |v: &mut Vec<u8>, s: &str| { v.extend(s.as_bytes()); v.push(0) };
    for (ext, dirs) in t {
        z(&mut tree, ext);
        for (dir, fs) in dirs {
            z(&mut tree, dir);
            for (n, b) in fs {
                z(&mut tree, n);
                tree.extend(crc32fast::hash(b).to_le_bytes());
                tree.extend(0u16.to_le_bytes());
                tree.extend(EMBEDDED.to_le_bytes());
                tree.extend(at.to_le_bytes());
                tree.extend((b.len() as u32).to_le_bytes());
                tree.extend(0xffffu16.to_le_bytes());
                at += b.len() as u32;
                data.push(b);
            }
            tree.push(0);
        }
        tree.push(0);
    }
    tree.push(0);
    let head: Vec<u8> = [SIG, 2, tree.len() as u32, at, 0, 48, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
    let sums = [md5::compute(&tree).0, md5::compute([]).0].concat();
    let tmp = path.with_extension("vpk.tmp");
    let r = File::create(&tmp).and_then(|f| {
        let (mut f, mut whole) = (BufWriter::new(f), md5::Context::new());
        for b in [&head, &tree].into_iter().chain(data).chain([&sums]) { whole.consume(b); f.write_all(b)?; }
        f.write_all(&whole.compute().0)?;
        f.into_inner().map_err(|e| e.into_error())?.sync_all()
    }).and_then(|_| std::fs::rename(&tmp, path));
    r.map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("Can't write {}: {e}. Close Deadlock and try again.", path.display()) })
}
