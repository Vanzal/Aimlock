//! The mods library: which packs are on, in what order, and where the ones that are off are kept.
//!
//! The files are the truth. A pack is on when it is `addons/pakNN_dir.vpk` and off when it is in `citadel/aimlock/`, and it is
//! recognised by its contents. `library.json` only holds names, origins, picked options and profiles, so a crash or another manager can't make it wrong.
use crate::{pack::Hero, steam::{self, windows_tool}, vpk::{self, Res, Vpk}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

/// Our own pack changes with every Apply, so it goes by this name instead of its contents.
pub const LOOK: &str = "look";
const DMM: &str = "Deadlock Mod Manager";

/// Where a mod was downloaded: GameBanana's numbers for the mod and the file, the date of the mod's newest file at the time, and who made it. Sounds are numbered separately there.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct From { pub id: u64, pub file: u64, pub sound: bool, pub date: u64, pub image: String, pub by: String }
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    name: String, from: Option<From>,
    /// What this pack is called inside a mod with several. Lists from before that have it in the name.
    part: String,
    /// Shared by the packs of an archive added from this PC. Downloads go by `from`.
    set: String,
    /// Whether this pack comes back when its mod is turned on again.
    pick: bool,
    /// When its files were put here, in seconds since 1970. 0 in lists from before this was kept.
    added: u64,
}
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile { pub name: String, pub on: Vec<String> }
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Library { packs: BTreeMap<String, Known>, profiles: Vec<Profile> }

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub id: String, pub name: String, pub from: Option<From>, pub size: u64, pub added: u64,
    /// The packs of one download are one mod with options: they share `set` and `title`, and `part` tells them apart.
    pub set: String, pub title: String, pub part: String,
    /// The options that go on with the mod.
    pub pick: bool,
    /// Options that replace most of each other, so only one makes sense at a time, and bigger ones this goes on top of.
    pub rivals: Vec<String>, pub over: Vec<String>,
    /// What its picture is called, if one is saved, and whether its details are.
    pub picture: Option<String>, pub kept: bool,
    /// The pack's number when it's on.
    pub slot: Option<u32>,
    /// The program that looks after this pack. We leave those alone.
    pub owner: Option<&'static str>,
    pub heroes: Vec<String>, pub kinds: Vec<&'static str>,
    /// Packs that win over this one, and how many of its files each replaces.
    pub loses: Vec<(String, usize)>,
}
struct Pack { item: Item, path: PathBuf, vpk: Option<Vpk> }

fn home(citadel: &Path) -> PathBuf { citadel.join("aimlock") }
fn text(e: std::io::Error) -> String { e.to_string() }

fn library(citadel: &Path) -> Res<Library> {
    match fs::read(home(citadel).join("library.json")) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("Aimlock's list of mods is damaged: {e}. Delete library.json in {} to start a new one. Your mods stay.", home(citadel).display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::default()),
        Err(e) => Err(format!("Can't read the list of mods: {e}")),
    }
}
fn save(citadel: &Path, l: &Library) -> Res<()> {
    let (p, t) = (home(citadel).join("library.json"), home(citadel).join("library.tmp"));
    fs::create_dir_all(home(citadel)).and_then(|_| fs::write(&t, serde_json::to_vec_pretty(l).unwrap())).and_then(|_| fs::rename(&t, &p)).map_err(|e| format!("Can't save the list of mods: {e}"))
}

/// A pack's files: the one that lists the rest, then any numbered parts it needs.
fn parts(path: &Path, v: &Vpk) -> Vec<(PathBuf, String)> {
    let mut f = vec![(path.to_path_buf(), "_dir.vpk".into())];
    f.extend(v.parts().into_iter().map(|n| (v.part(n), format!("_{n:03}.vpk"))));
    f
}
fn vpks(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("vpk"))).collect()
}
fn file_name(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }
fn stem(p: &Path) -> String { let n = file_name(p); n.strip_suffix(".vpk").map(|s| s.strip_suffix("_dir").unwrap_or(s).to_string()).unwrap_or(n) }

/// The files the game reads from a pack. Ones outside any folder are labels written by mod tools.
fn inside(v: &Vpk) -> impl Iterator<Item = &String> { v.names().filter(|n| n.contains('/')) }
fn shared(a: &Vpk, b: &Vpk) -> usize { inside(a).filter(|n| b.has(n)).count() }
/// Whether two packs are versions of the same thing. One that only changes a bit of the other is an extra for it.
fn rival(a: &Vpk, b: &Vpk) -> bool { shared(a, b) * 2 > inside(a).count().max(inside(b).count()) }
fn weight(v: &Vpk) -> u64 { inside(v).map(|n| v.len(n) as u64).sum() }
/// The pack a mod can't do without: the biggest, or the first of its versions.
fn main_of(all: &[&Vpk]) -> usize {
    let big = (0..all.len()).rev().max_by_key(|i| weight(all[*i])).unwrap_or(0);
    (0..big).find(|i| rival(all[*i], all[big])).unwrap_or(big)
}
/// "Mod (pak01)" without its last brackets, which can have more inside.
fn cut(name: &str) -> &str {
    let mut t = name;
    while name.ends_with(')') && (t.len() == name.len() || t.matches('(').count() != t.matches(')').count()) { match t.rfind(" (") { Some(i) => t = &t[..i], None => return name } }
    t
}
/// Names for the packs of an archive, after the folders they came in. Authors number those to sort them, and that says nothing here.
fn labels(found: &[PathBuf], top: &Path) -> Vec<String> {
    let mut dirs: Vec<Vec<String>> = found.iter().map(|p| p.parent().and_then(|d| d.strip_prefix(top).ok()).into_iter().flat_map(|d| d.iter()).map(|c| c.to_string_lossy().into_owned()).collect()).collect();
    // Folders that all of them are in don't tell them apart.
    while dirs[0].first().is_some_and(|f| dirs.iter().all(|d| d.first() == Some(f))) { for d in &mut dirs { d.remove(0); } }
    while dirs[0].last().is_some_and(|f| dirs.iter().all(|d| d.last() == Some(f))) { for d in &mut dirs { d.pop(); } }
    let plain = |s: &String| { let r = s.trim_start_matches(|c: char| c.is_ascii_digit()); let t = r.trim_start_matches([' ', '.', '-', '_', ')']); if r.len() == s.len() || t.len() == r.len() || t.is_empty() { s.clone() } else { t.to_string() } };
    let names: Vec<String> = dirs.iter().map(|d| d.iter().map(plain).collect::<Vec<_>>().join(" - ")).collect();
    names.iter().zip(found).map(|(n, p)| if n.is_empty() { stem(p) } else if names.iter().filter(|x| *x == n).count() > 1 { format!("{n} - {}", stem(p)) } else { n.clone() }).collect()
}

/// The numbered parts of a pack aren't packs themselves.
fn whole(p: &Path) -> bool { let s = stem(p); !s.rsplit_once('_').is_some_and(|(_, n)| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit())) || file_name(p).to_ascii_lowercase().ends_with("_dir.vpk") }

/// Files other mod programs say are theirs, by file name.
struct Claims { complock: HashMap<String, (String, u64)>, dmm: HashMap<String, Known> }
fn claims(citadel: &Path) -> Claims {
    let json = |p: PathBuf| fs::read(p).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
    let addons = citadel.join("addons");
    let complock = json(addons.join("complock.json"))["files"].as_object().into_iter().flatten().map(|(f, v)| (f.to_ascii_lowercase(), (stem(Path::new(v["src"].as_str().unwrap_or(f))), v["size"].as_u64().unwrap_or(0)))).collect();
    let mut dmm = HashMap::new();
    let list = json(addons.join(".dmm.json"));
    if let Some(mods) = list["mods"].as_object().filter(|m| !m.is_empty()) {
        // Its settings hold the names. They're only read, and a mod without one is still listed.
        let state = std::env::var_os("APPDATA").map(|d| json(Path::new(&d).join("dev.stormix.deadlock-mod-manager").join("state.json"))).unwrap_or_default();
        let state: serde_json::Value = state["local-config"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
        for (id, m) in mods {
            let known = state["state"]["localMods"].as_array().into_iter().flatten().find(|x| x["remoteId"].as_str() == Some(id));
            let name = known.and_then(|k| k["name"].as_str()).map_or_else(|| format!("Mod {id}"), Into::into);
            let [image, by] = ["/images/0", "/author"].map(|k| known.and_then(|m| m.pointer(k)?.as_str()).unwrap_or_default().to_string());
            let files: Vec<&str> = ["currentVpks", "disabledVpks"].iter().flat_map(|k| m[*k].as_array().into_iter().flatten()).filter_map(|f| f.as_str()).collect();
            for f in &files {
                let own = stem(Path::new(f));
                let name = if files.len() > 1 { format!("{name} ({})", own.strip_prefix(&format!("{id}_")).unwrap_or(&own)) } else { name.clone() };
                dmm.insert(f.to_ascii_lowercase(), Known { name, from: id.parse().ok().map(|id| From { id, image: image.clone(), by: by.clone(), ..From::default() }), ..Known::default() });
            }
        }
    }
    Claims { complock, dmm }
}

/// Every pack that is on, by number, then every pack that is off.
fn packs(citadel: &Path, l: &Library) -> Vec<Pack> {
    let (c, mut seen) = (claims(citadel), HashSet::new());
    let on = steam::packs(citadel).into_iter().map(|(n, p)| (Some(n), p));
    // Deadlock Mod Manager keeps packs that are off in the addons folder too, under names the game doesn't load.
    let theirs = c.dmm.keys().map(|f| citadel.join("addons").join(f)).filter(|p| p.is_file() && steam::slot(p).is_none());
    let off = vpks(&home(citadel)).into_iter().filter(|p| file_name(p).ends_with("_dir.vpk")).chain(theirs).map(|p| (None, p));
    let mut out = vec![];
    for (slot, path) in on.chain(off) {
        let vpk = Vpk::open(&path).ok();
        if vpk.is_none() && slot.is_none() { continue; }
        let (size, file) = (fs::metadata(&path).map_or(0, |m| m.len()), file_name(&path).to_ascii_lowercase());
        let mut id = vpk.as_ref().map_or(String::new(), |v| if steam::ours(v) { LOOK.into() } else { v.id() });
        let copy = !seen.insert(id.clone());
        if copy && slot.is_none() { continue; }
        let (known, theirs) = (l.packs.get(&id), c.dmm.get(&file));
        let (mut title, mut from) = known.or(theirs).map_or_else(|| (stem(&path), None), |k| (k.name.clone(), k.from.clone()));
        let mut owner = (theirs.is_some() && known.is_none()).then_some(DMM);
        if let Some((n, _)) = c.complock.get(&file).filter(|x| slot.is_some() && x.1 == size) { (title, from, owner) = (n.clone(), None, Some("CompLock")); }
        if id == LOOK { (title, from, owner) = ("Your Aimlock look".into(), None, None); }
        // Unreadable packs, and second copies of one already listed, can't be told apart later. They stay where they are.
        if copy || vpk.is_none() { owner = Some(if copy { "Copy of another pack" } else { "Not readable" }); id = file; }
        let (own, part) = (known.filter(|_| owner.is_none()), known.map_or(String::new(), |k| k.part.clone()));
        let set = own.and_then(|k| k.from.as_ref().map(|f| format!("{}-{}", shot(f), f.file)).or((!k.set.is_empty()).then(|| k.set.clone()))).unwrap_or_else(|| id.clone());
        let (name, pick, added) = (if part.is_empty() { title.clone() } else { format!("{title} ({part})") }, own.is_some_and(|k| k.pick), own.map_or(0, |k| k.added));
        out.push(Pack { item: Item { id, name, from, size, added, set, title, part, pick, rivals: vec![], over: vec![], picture: None, kept: false, slot, owner, heroes: vec![], kinds: vec![], loses: vec![] }, path, vpk });
    }
    for of in sets(&out) {
        if of.iter().any(|i| out[*i].item.slot.is_some()) { for i in &of { out[*i].item.pick = out[*i].item.slot.is_some(); } }
        if of.len() < 2 || of.iter().all(|i| !out[*i].item.part.is_empty()) { continue; }
        // From before options had names of their own. Most names agree on the title, even if the player renamed one.
        let titles: Vec<String> = of.iter().map(|i| { let m = &out[*i].item; if m.part.is_empty() { cut(&m.title).into() } else { m.title.clone() } }).collect();
        let title = titles.iter().rev().max_by_key(|t| titles.iter().filter(|x| x == t).count()).unwrap().clone();
        for i in of {
            let m = &mut out[i].item;
            if m.part.is_empty() { m.part = m.name.strip_prefix(&format!("{title} (")).and_then(|r| r.strip_suffix(')')).unwrap_or(&m.name).into(); }
            m.title = title.clone();
        }
    }
    out
}
/// Which packs belong together, as places in the list.
fn sets(all: &[Pack]) -> Vec<Vec<usize>> {
    let mut by: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, p) in all.iter().enumerate() { by.entry(&p.item.set).or_default().push(i); }
    by.into_values().collect()
}

/// The whole list for the window. Slow, so never on the main thread.
pub fn scan(citadel: &Path, heroes: &[Hero]) -> Res<(Vec<Item>, Vec<Profile>)> {
    let l = library(citadel)?;
    let all = packs(citadel, &l);
    let mut first: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<Item> = all.iter().enumerate().map(|(i, p)| {
        let mut item = p.item.clone();
        let mut lost: BTreeMap<usize, usize> = BTreeMap::new();
        let (mut kinds, mut own) = ([("Skins", false), ("Sounds", false), ("HUD", false), ("Map", false)], vec![false; heroes.len()]);
        for n in p.vpk.iter().flat_map(|v| v.names()) {
            // Files outside any folder are labels written by mod tools. The game doesn't read them.
            if item.slot.is_some() && n.contains('/') { let w = *first.entry(n).or_insert(i); if w != i { *lost.entry(w).or_default() += 1; } }
            if n.starts_with("models/heroes") { kinds[0].1 = true; if let Some(h) = heroes.iter().position(|h| n.strip_prefix(h.folder()).is_some_and(|r| r.starts_with('/'))) { own[h] = true; } }
            else if n.starts_with("sound") { kinds[1].1 = true; }
            else if n.starts_with("panorama/") { kinds[2].1 = true; }
            else if n.starts_with("maps/") { kinds[3].1 = true; }
        }
        if let Some(f) = &item.from { (item.picture, item.kept) = (saved(citadel, &shot(f)), details_file(citadel, f).is_file()); }
        item.loses = lost.into_iter().map(|(w, n)| (all[w].item.id.clone(), n)).collect();
        item.kinds = kinds.into_iter().filter_map(|k| k.1.then_some(k.0)).collect();
        item.heroes = heroes.iter().zip(own).filter_map(|(h, o)| o.then(|| h.id.clone())).collect();
        item
    }).collect();
    for of in sets(&all) {
        let of: Vec<(usize, &Vpk)> = of.into_iter().filter_map(|i| Some((i, all[i].vpk.as_ref()?))).collect();
        if !of.is_empty() && !of.iter().any(|x| out[x.0].pick) { out[of[main_of(&of.iter().map(|x| x.1).collect::<Vec<_>>())].0].pick = true; }
        for (k, (a, v)) in of.iter().enumerate() {
            for (b, w) in &of[k + 1..] {
                if rival(v, w) { let (x, y) = (out[*a].id.clone(), out[*b].id.clone()); out[*a].rivals.push(y); out[*b].rivals.push(x); }
                else if shared(v, w) > 0 { let (top, low) = if weight(v) < weight(w) { (*a, *b) } else { (*b, *a) }; let id = out[low].id.clone(); out[top].over.push(id); }
            }
        }
    }
    let on = out.iter().take_while(|i| i.slot.is_some()).count();
    out[on..].sort_by_key(|i| i.name.to_lowercase());
    Ok((out, l.profiles))
}

/// Numbers for the wanted packs, keeping as many where they are as the order allows. `fixed` packs can't move.
fn slots(want: &[(Option<u32>, bool)], fixed: &HashSet<u32>) -> Res<Vec<u32>> {
    let (mut out, mut next, mut i) = (vec![], 1, 0);
    while i < want.len() {
        let end = want[i..].iter().position(|w| w.1).map_or(want.len(), |n| i + n);
        let stop = want.get(end).and_then(|w| w.0).unwrap_or(100);
        let free: Vec<u32> = (next..stop).filter(|n| !fixed.contains(n)).collect();
        if free.len() < end - i || stop < next { return Err(if stop == 100 { "All 99 pack numbers are taken. Turn a mod off first.".into() } else { format!("There's no free number before pak{stop:02}, which another program looks after.") }); }
        let mut at = 0;
        for k in i..end {
            let last = free.len() - (end - k);
            let keep = want[k].0.filter(|s| want[k + 1..end].iter().all(|w| w.0.is_none_or(|x| x > *s))).and_then(|s| free[at..=last].iter().position(|f| *f == s));
            at += keep.unwrap_or(0);
            out.push(free[at]);
            at += 1;
        }
        if end < want.len() { out.push(stop); next = stop + 1; }
        i = end + 1;
    }
    Ok(out)
}

/// Turns on exactly these packs, in this order. Every rename is undone if one fails.
pub fn arrange(citadel: &Path, want: &[String]) -> Res<()> {
    let mut l = library(citadel)?;
    let all = packs(citadel, &l);
    let find = |id: &String| all.iter().find(|p| p.item.id == *id);
    let mut once = HashSet::new();
    // A profile can name mods that were deleted since.
    let list: Vec<&Pack> = want.iter().filter(|id| once.insert(*id)).filter_map(find).filter(|p| p.item.owner.is_none() || p.item.slot.is_some()).collect();
    let fixed: HashSet<u32> = all.iter().filter(|p| p.item.owner.is_some()).filter_map(|p| p.item.slot).collect();
    let nums = slots(&list.iter().map(|p| (p.item.slot, p.item.owner.is_some())).collect::<Vec<_>>(), &fixed)?;
    let goal: HashMap<&str, u32> = list.iter().zip(nums).map(|(p, n)| (p.item.id.as_str(), n)).collect();
    let (mut out, mut back, mut named) = (vec![], vec![], false);
    for p in all.iter().filter(|p| p.item.owner.is_none()) {
        let (to, Some(v)) = (goal.get(p.item.id.as_str()).copied(), &p.vpk) else { continue };
        if to == p.item.slot { continue; }
        let id = &p.item.id;
        if id != LOOK && !l.packs.contains_key(id) { l.packs.insert(id.clone(), Known { name: p.item.name.clone(), ..Known::default() }); named = true; }
        for (f, end) in parts(&p.path, v) {
            let h = home(citadel).join(format!("{id}{end}"));
            if p.item.slot.is_some() { out.push((f, h.clone())); }
            if let Some(n) = to { back.push((h, citadel.join("addons").join(format!("pak{n:02}{end}")))); }
        }
    }
    // A mod that's turned off remembers which of its options were on.
    let picked: HashSet<&str> = list.iter().map(|p| p.item.set.as_str()).collect();
    for p in all.iter().filter(|p| p.item.owner.is_none()) {
        let (pick, Some(k)) = (if picked.contains(p.item.set.as_str()) { goal.contains_key(p.item.id.as_str()) } else { p.item.pick }, l.packs.get_mut(&p.item.id)) else { continue };
        if k.pick != pick { k.pick = pick; named = true; }
    }
    fs::create_dir_all(home(citadel)).map_err(text)?;
    if named { save(citadel, &l)?; }
    let mut done: Vec<&(PathBuf, PathBuf)> = vec![];
    for m in out.iter().chain(&back) {
        // Only our own store may be written over: a file with the same name there has the same contents.
        let r = if !m.1.starts_with(home(citadel)) && m.1.exists() { Err(format!("{} is already there", file_name(&m.1))) } else { fs::rename(&m.0, &m.1).map_err(text) };
        if let Err(e) = r {
            for (a, b) in done.into_iter().rev() { let _ = fs::rename(b, a); }
            return Err(format!("Couldn't move {}: {e}. Nothing was changed. Close Deadlock and other mod programs, then try again.", file_name(&m.0)));
        }
        done.push(m);
    }
    Ok(())
}
/// Copies under another name first, so a copy that stops halfway is never taken for a pack.
fn copy(f: &Path, to: &Path) -> std::io::Result<()> {
    let part = to.with_extension("tmp");
    fs::copy(f, &part).and_then(|_| fs::rename(&part, to)).inspect_err(|_| { let _ = fs::remove_file(&part); })
}
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn active(all: &[Pack]) -> Vec<String> { all.iter().filter(|p| p.item.slot.is_some()).map(|p| p.item.id.clone()).collect() }

/// Adds a pack, or every pack inside an archive as one mod with options, and turns it on. Of those only the main one goes on, and the player picks the rest.
/// With `replace`, the new packs take the place of that one and of any others from the same download. Options that were picked before stay picked. Replacing a download with itself puts its files back as they came.
pub fn add(citadel: &Path, file: &Path, name: &str, from: Option<From>, replace: Option<&str>) -> Res<Vec<String>> {
    let tmp = home(citadel).join("unpacking");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| format!("Can't create {}: {e}", tmp.display()))?;
    let r = add_from(citadel, file, &tmp, name, from, replace);
    let _ = fs::remove_dir_all(&tmp);
    r
}
fn add_from(citadel: &Path, file: &Path, tmp: &Path, name: &str, from: Option<From>, replace: Option<&str>) -> Res<Vec<String>> {
    let archive = !file.extension().is_some_and(|x| x.eq_ignore_ascii_case("vpk"));
    let mut found = vec![];
    if archive {
        let r = windows_tool("tar.exe").arg("-xf").arg(file).arg("-C").arg(tmp).args(["--include", "*.[vV][pP][kK]"]).output().map_err(|e| format!("Can't open {}: {e}", file_name(file)))?;
        if !r.status.success() {
            let (n, e) = (file_name(file), String::from_utf8_lossy(&r.stderr));
            if e.contains("Not found in archive") { return Err(format!("{n} has no mod pack (.vpk) inside.")); }
            // The tar in older Windows can't unpack these, and says so in several ways.
            if !file.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) { return Err(format!("Windows couldn't unpack {n}. It's damaged, or your Windows is too old for this kind of archive. Unpack it with a program like 7-Zip, then add the .vpk file inside.")); }
            return Err(format!("{n} is damaged. Download it again."));
        }
        let mut dirs = vec![tmp.to_path_buf()];
        while let Some(d) = dirs.pop() {
            found.extend(vpks(&d));
            dirs.extend(fs::read_dir(&d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()));
        }
        found.sort();
    } else { found.push(file.into()); }
    found.retain(|p| whole(p));
    if found.is_empty() { return Err(format!("{} has no mod pack (.vpk) inside.", file_name(file))); }
    let mut l = library(citadel)?;
    let old = packs(citadel, &l);
    let origin = |i: &Item| i.from.as_ref().map(|f| (f.id, f.file, f.sound));
    let gone: Vec<&Item> = old.iter().map(|o| &o.item).find(|i| Some(i.id.as_str()) == replace && i.owner.is_none()).map_or(vec![], |r| old.iter().map(|o| &o.item).filter(|i| i.id == r.id || i.owner.is_none() && origin(i).is_some() && origin(i) == origin(r)).collect());
    let parts_of = if found.len() > 1 { labels(&found, tmp) } else { vec![String::new()] };
    // Every pack is looked at before any is copied, so a refusal leaves nothing behind.
    let found = found.iter().map(|p| {
        let v = Vpk::open(p).map_err(|_| format!("{} is damaged or isn't a mod pack.", file_name(p)))?;
        if steam::ours(&v) { return Err("That's an Aimlock pack. Use Apply to make one here.".into()); }
        let id = v.id();
        if let Some((n, o)) = old.iter().find(|o| o.item.id == id).and_then(|o| Some((&o.item.name, o.item.owner?))) { return Err(format!("You already have {n}, and {o} looks after it.{}", if o == DMM { " Bring over your mods in the Mods library first." } else { "" })); }
        let files = parts(p, &v);
        if let Some((f, _)) = files.iter().find(|f| !f.0.is_file()) { return Err(format!("{} is missing. Add the archive the mod came in.", file_name(f))); }
        Ok((p, v, id, files))
    }).collect::<Res<Vec<_>>>()?;
    let ids: Vec<String> = found.iter().map(|f| f.2.clone()).collect();
    // The same pack in the library, or the one it replaces. Options from before they had names go by their file.
    let before: Vec<Option<&Item>> = found.iter().zip(&parts_of).map(|((p, _, id, _), part)| old.iter().map(|o| &o.item).find(|i| i.id == *id).or_else(|| gone.iter().find(|g| g.part == *part || g.part == stem(p)).copied())).collect();
    let (main, mut picks) = (main_of(&found.iter().map(|f| &f.1).collect::<Vec<_>>()), (0..found.len()).filter(|i| before[*i].is_some_and(|b| b.pick)).collect::<Vec<_>>());
    // Extras for a skin that's off would show on nothing.
    let bare = |i: &usize| shared(&found[*i].1, &found[main].1) > 0;
    if !picks.iter().any(|i| *i == main || rival(&found[*i].1, &found[main].1)) && (picks.is_empty() || before[main].is_none() || picks.iter().any(bare)) { picks.push(main); }
    // Small ones change a bit of the bigger ones, so they go first.
    picks.retain(|i| !ids[..*i].contains(&ids[*i]));
    picks.sort_by_key(|i| weight(&found[*i].1));
    let mut on: Vec<String> = picks.iter().map(|i| ids[*i].clone()).collect();
    // Adding a mod again doesn't undo a rename.
    let key = from.as_ref().map_or_else(|| ids[0].clone(), |f| format!("{}-{}", shot(f), f.file));
    let title = old.iter().map(|o| &o.item).find(|i| i.set == key && ids.contains(&i.id)).map_or(name, |i| i.title.as_str());
    for ((_, _, id, files), part) in found.into_iter().zip(parts_of) {
        let was = old.iter().find(|o| o.item.id == id);
        let new = was.is_none() || gone.iter().any(|g| g.id == id);
        if new {
            // The listing goes last, so a pack never shows up before its parts are there.
            for (f, end) in files.into_iter().rev() {
                let to = was.map_or_else(|| home(citadel).join(format!("{id}{end}")), |o| o.path.with_file_name(format!("{}{end}", stem(&o.path))));
                // What was unpacked, downloaded or made in our own folder is ours to move.
                if f.starts_with(home(citadel)) { fs::rename(&f, &to) } else { copy(&f, &to) }.map_err(|e| format!("Couldn't copy {}: {e}", file_name(&f)))?;
            }
        }
        let known = l.packs.entry(id.clone()).or_insert_with(|| Known { name: name.into(), ..Known::default() });
        if !part.is_empty() { (known.name, known.part, known.set) = (title.into(), part, ids[0].clone()); }
        if from.is_some() { known.from = from.clone(); }
        if new { known.added = now(); }
        known.pick = on.contains(&id);
    }
    save(citadel, &l)?;
    let mut want = active(&old);
    // Next to options that are on already, or after everything else.
    if gone.is_empty() { let at = want.iter().rposition(|w| on.contains(w)).map_or(want.len(), |i| i + 1); on.retain(|o| !want.contains(o)); want.splice(at..at, on.iter().cloned()); }
    // An update to a mod that's off stays off.
    let swap = |list: &mut Vec<String>, on: &[String]| if let Some(i) = list.iter().position(|w| gone.iter().any(|g| g.id == *w)) {
        list.insert(i, String::new());
        list.retain(|w| !on.contains(w) && !gone.iter().any(|g| g.id == *w));
        let i = list.iter().position(|w| w.is_empty()).unwrap();
        list.splice(i..=i, on.iter().cloned());
    };
    swap(&mut want, &on);
    arrange(citadel, &want)?;
    if !gone.is_empty() {
        l = library(citadel)?;
        for p in &mut l.profiles {
            // A profile keeps its own options, as far as the new version has them.
            let own: Vec<String> = p.on.iter().filter_map(|w| Some(ids[before.iter().position(|b| b.is_some_and(|b| b.id == *w))?].clone())).filter(|i| !gone.iter().any(|g| g.id == *i)).collect();
            swap(&mut p.on, if own.is_empty() { &on } else { &own });
        }
        save(citadel, &l)?;
        delete(citadel, &gone.iter().filter(|g| !ids.contains(&g.id)).map(|g| g.id.clone()).collect::<Vec<_>>(), false)?;
    }
    Ok(ids)
}

/// Where a pack is now. Its number may have changed since it was listed.
pub fn find(citadel: &Path, id: &str) -> Res<PathBuf> { packs(citadel, &library(citadel)?).into_iter().find(|p| p.item.id == id).map(|p| p.path).ok_or_else(|| "That mod isn't there any more.".into()) }

/// Saves files as a new mod and turns it on. Returns its id.
pub fn make(citadel: &Path, files: &BTreeMap<String, Vec<u8>>, name: &str) -> Res<String> {
    fs::create_dir_all(home(citadel)).map_err(|e| format!("Can't create {}: {e}", home(citadel).display()))?;
    let p = home(citadel).join("new.vpk");
    let r = vpk::write(&p, files).and_then(|_| {
        let id = Vpk::open(&p)?.id();
        if let Some(o) = packs(citadel, &library(citadel)?).iter().find(|o| o.item.id == id) { return Err(format!("You already have exactly this mod. It's called {}.", o.item.name)); }
        add(citadel, &p, name, None, None).map(|_| id)
    });
    let _ = fs::remove_file(&p);
    r
}

/// Deletes packs, to the Recycle Bin with `bin` and for good without. Only ones we look after, and nothing if one of them isn't.
pub fn delete(citadel: &Path, ids: &[String], bin: bool) -> Res<()> {
    let all = packs(citadel, &library(citadel)?);
    let doomed = ids.iter().map(|id| {
        let p = all.iter().find(|p| p.item.id == *id).ok_or("That mod isn't there any more.")?;
        if let Some(o) = p.item.owner { return Err(format!("{} can't be deleted here ({o}).", p.item.name)); }
        Ok((p, p.vpk.as_ref().ok_or_else(|| format!("{} can't be read, so it can't be deleted here.", p.item.name))?))
    }).collect::<Res<Vec<_>>>()?;
    if doomed.iter().any(|d| d.0.item.slot.is_some()) { let mut want = active(&all); want.retain(|w| !ids.contains(w)); arrange(citadel, &want)?; }
    let mut l = library(citadel)?;
    let (mut left, mut r): (Vec<&Item>, _) = (all.iter().map(|p| &p.item).collect(), Ok(()));
    for (p, v) in doomed {
        // The listing goes first, so a pack that's half gone doesn't show up.
        if let Some(e) = parts(&p.path, v).into_iter().find_map(|(_, end)| {
            let f = home(citadel).join(format!("{}{end}", p.item.id));
            if bin { steam::recycle(&f) } else { fs::remove_file(f).map_err(|e| e.to_string()) }.err()
        }) { r = Err(format!("Couldn't delete {}: {e}", p.item.name)); break; }
        // One restored from the Recycle Bin gets its name back from the list.
        if !bin { l.packs.remove(&p.item.id); }
        left.retain(|i| i.id != p.item.id);
        // The pictures and details belong to the mod, which can have more packs.
        if let Some(f) = p.item.from.as_ref().filter(|f| !left.iter().any(|o| o.from.as_ref().map(shot) == Some(shot(f)))) { clear(citadel, f, &[]); let _ = fs::remove_file(details_file(citadel, f)); }
    }
    save(citadel, &l)?;
    r
}

/// Gives a mod another name. Its options keep theirs.
pub fn rename(citadel: &Path, ids: &[String], name: &str) -> Res<()> {
    let mut l = library(citadel)?;
    for i in packs(citadel, &l).into_iter().map(|p| p.item).filter(|i| ids.contains(&i.id)) {
        // An entry in the list is what makes a pack ours, so one that isn't can't get a name here.
        if let Some(o) = i.owner { return Err(format!("{} can't be renamed here ({o}).", i.name)); }
        let k = l.packs.entry(i.id).or_default();
        (k.name, k.part) = (name.trim().into(), i.part);
    }
    save(citadel, &l)
}

/// Saves the packs that are on now under this name, or forgets the profile.
pub fn profile(citadel: &Path, name: &str, keep: bool) -> Res<()> {
    let mut l = library(citadel)?;
    // Other programs' packs aren't ours to turn on or off, so a profile leaves them out.
    let on = packs(citadel, &l).into_iter().filter(|p| p.item.slot.is_some() && p.item.owner.is_none()).map(|p| p.item.id).collect();
    l.profiles.retain(|p| p.name != name);
    if keep { l.profiles.push(Profile { name: name.into(), on }); l.profiles.sort_by_key(|p| p.name.to_lowercase()); }
    save(citadel, &l)
}

/// Takes over the mods Deadlock Mod Manager looks after. Ones that are on stay where they are; the others are linked into our store, so its own files aren't touched.
pub fn bring_over(citadel: &Path) -> Res<usize> {
    let (mut l, mut n) = (library(citadel)?, 0);
    fs::create_dir_all(home(citadel)).map_err(text)?;
    for (file, mut known) in claims(citadel).dmm {
        let path = citadel.join("addons").join(&file);
        let Ok(v) = Vpk::open(&path) else { continue };
        let id = v.id();
        if steam::ours(&v) || l.packs.contains_key(&id) { continue; }
        // When it was put here stands in for the upload date, which isn't recorded.
        let made = fs::metadata(&path).and_then(|m| m.created()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        if let Some(f) = &mut known.from { f.date = made; }
        known.added = made;
        if steam::slot(&path).is_none() {
            for (f, end) in parts(&path, &v).into_iter().rev() {
                let to = home(citadel).join(format!("{id}{end}"));
                if !to.exists() { fs::hard_link(&f, &to).or_else(|_| copy(&f, &to)).map_err(|e| format!("Couldn't bring over {}: {e}", known.name))?; }
            }
        }
        l.packs.insert(id, known);
        n += 1;
    }
    save(citadel, &l)?;
    Ok(n)
}

/// A file from GameBanana that has arrived and been checked, and what GameBanana says about its mod.
pub struct Fetched { to: PathBuf, id: u64, file: u64, sound: bool, name: String, page: serde_json::Value }
impl Fetched { pub fn is(&self, one: (u64, u64, bool)) -> bool { (self.id, self.file, self.sound) == one } }
/// Every download has a folder of its own, so a paused one can carry on from what's already there.
fn arriving(citadel: &Path, id: u64, file: u64, sound: bool) -> PathBuf { home(citadel).join("downloading").join(format!("{}-{id}-{file}", if sound { "sound" } else { "mod" })) }
/// Throws away what has arrived of a download, or of all of them.
pub fn discard(citadel: &Path, one: Option<(u64, u64, bool)>) { let _ = fs::remove_dir_all(one.map_or_else(|| home(citadel).join("downloading"), |(id, file, sound)| arriving(citadel, id, file, sound))); }
/// Downloads one of a mod's files from GameBanana and checks it. `part` hears how many bytes have arrived, and of how many. When it says no the download stops, and the next one for this file carries on from there.
pub fn fetch(citadel: &Path, id: u64, file: u64, sound: bool, part: &dyn Fn(u64, u64) -> bool) -> Res<Option<Fetched>> {
    let page = about(id, sound, "ProfilePage")?;
    let f = page["_aFiles"].as_array().into_iter().flatten().find(|f| f["_idRow"].as_u64() == Some(file)).ok_or("That file isn't on GameBanana any more.")?;
    if f["_sAvResult"].as_str() != Some("clean") { return Err("GameBanana's virus scan hasn't cleared this file, so it wasn't downloaded.".into()); }
    let name = f["_sFile"].as_str().unwrap_or_default().to_string();
    let ext = name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    if !["vpk", "zip", "7z", "rar"].contains(&ext.as_str()) { return Err(format!("Aimlock can't open .{ext} files. Get this one from its page.")); }
    let dir = arriving(citadel, id, file, sound);
    fs::create_dir_all(&dir).map_err(|e| format!("Can't create {}: {e}", dir.display()))?;
    let (size, to) = (f["_nFilesize"].as_u64().unwrap_or(0), dir.join(format!("mod.{ext}")));
    let arrived = || fs::metadata(&to).map_or(0, |m| m.len());
    let (mut had, mut stuck) = (arrived(), 0);
    // GameBanana often hangs up partway through a large file, so carry on from there for as long as more arrives. There's nothing left to ask for when it was stopped right at the end.
    while size == 0 || arrived() < size {
        if !part(arrived(), size) { return Ok(None); }
        let mut c = curl().args(["--continue-at", "-", "--speed-limit", "1", "--speed-time", "30", "--max-filesize", &(size + 1).to_string()]).arg("-o").arg(&to).arg(format!("https://gamebanana.com/dl/{file}")).spawn().map_err(|_| OFFLINE)?;
        let done = loop {
            if let Some(s) = c.try_wait().map_err(text)? { break s.success(); }
            if !part(arrived(), size) { let _ = c.kill().and_then(|_| c.wait()); return Ok(None); }
            std::thread::sleep(std::time::Duration::from_millis(200));
        };
        if done { break; }
        let now = arrived();
        stuck = if now > had { 0 } else { stuck + 1 };
        if stuck == 3 { return Err("The download stopped. Check your internet connection and try again.".into()); }
        had = now;
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let mut sum = md5::Context::new();
    std::io::copy(&mut fs::File::open(&to).map_err(text)?, &mut sum).map_err(text)?;
    if Some(format!("{:x}", sum.compute()).as_str()) != f["_sMd5Checksum"].as_str() { discard(citadel, Some((id, file, sound))); return Err("The download doesn't match GameBanana's checksum, so it wasn't used. Try again.".into()); }
    Ok(Some(Fetched { to, id, file, sound, name, page }))
}
/// Adds a mod that was fetched, and returns its name. `bare` saves its pictures even if they're sensitive ones.
pub fn install(citadel: &Path, got: Fetched, replace: Option<&str>, bare: bool) -> Res<String> {
    let Fetched { to, id, file, sound, name, page } = got;
    let mut title = page["_sName"].as_str().unwrap_or(&name).to_string();
    // A second file of the same mod needs a name of its own.
    if replace.is_none() && packs(citadel, &library(citadel)?).iter().any(|p| p.item.name == title && p.item.from.as_ref().is_some_and(|f| f.file != file)) { title = format!("{title} ({})", name.rsplit_once('.').map_or(name.as_str(), |n| n.0)); }
    let image = shot_urls(&page).into_iter().next().filter(|_| ending(&page).is_empty()).unwrap_or_default();
    // A mod can have several files, so an update is one newer than all of these.
    let date = page["_aFiles"].as_array().into_iter().flatten().filter_map(|f| f["_tsDateAdded"].as_u64()).max().unwrap_or(0);
    let from = From { id, file, sound, date, image, by: author(&page) };
    add(citadel, &to, &title, Some(from.clone()), replace)?;
    discard(citadel, Some((id, file, sound)));
    keep(citadel, &from, page, bare);
    Ok(title)
}
fn curl() -> std::process::Command { let mut c = windows_tool("curl.exe"); c.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20"]); c }
const OFFLINE: &str = "Couldn't reach GameBanana. Check your internet connection and try again.";
/// The newest Aimlock on GitHub, or nothing while none is public. Only for the button that asks for it.
pub fn released() -> Res<Option<String>> {
    let no = "Couldn't reach GitHub. Check your internet connection and try again.";
    let r = curl().args(["--max-time", "30", "-w", "\n%{http_code}", "https://api.github.com/repos/Vanzal/Aimlock/releases/latest"]).output().map_err(|_| no)?;
    let out = String::from_utf8_lossy(&r.stdout);
    match out.rsplit_once('\n') {
        Some((_, "404")) => Ok(None),
        Some((page, "200")) => serde_json::from_str::<serde_json::Value>(page).ok().and_then(|p| Some(Some(p["tag_name"].as_str()?.trim_start_matches('v').to_string()))).ok_or_else(|| no.into()),
        Some((_, "403" | "429")) => Err("GitHub is busy. Try again in an hour.".into()),
        _ => Err(no.into()),
    }
}
/// Whether version `a` comes after `b`.
pub fn newer(a: &str, b: &str) -> bool { let n = |v: &str| v.split('.').map(|p| p.parse().unwrap_or(0)).collect::<Vec<u32>>(); n(a) > n(b) }
/// What GameBanana says about a mod: its `ProfilePage`, or its `Updates`.
fn about(id: u64, sound: bool, what: &str) -> Res<serde_json::Value> {
    let r = curl().args(["--max-time", "60"]).arg(format!("https://gamebanana.com/apiv11/{}/{id}/{what}", if sound { "Sound" } else { "Mod" })).output().map_err(|_| OFFLINE)?;
    let page: serde_json::Value = serde_json::from_slice(&r.stdout).map_err(|_| OFFLINE)?;
    // Its errors can arrive as a normal answer.
    match page["_sErrorCode"].as_str() { None => Ok(page), Some("NO_SUCH_RECORD") => Err("That mod isn't on GameBanana any more.".into()), Some(_) => Err("GameBanana couldn't answer that. Try again in a minute.".into()) }
}

/// Names the options of a mod that was downloaded before they had any. GameBanana lists what's in each download, so it needn't be fetched again.
pub fn names(citadel: &Path, set: &str) -> Res<()> {
    let from = packs(citadel, &library(citadel)?).into_iter().find(|p| p.item.set == set).and_then(|p| p.item.from).filter(|f| f.file > 0).ok_or("Aimlock doesn't know which download this mod came from. Install it from the Store again to get the names.")?;
    let r = curl().args(["--max-time", "60"]).arg(format!("https://gamebanana.com/apiv11/File/{}/RawFileList", from.file)).output().map_err(|_| OFFLINE)?;
    // With -f, 22 is an answer that says no.
    if r.status.code() == Some(22) { return Err("GameBanana couldn't list what's in this download. The author may have removed it.".into()); }
    if !r.status.success() { return Err(OFFLINE.into()); }
    name_parts(citadel, set, &String::from_utf8_lossy(&r.stdout))
}
/// The same, from a list of the files in the download. Only options still called after their file get a name.
pub fn name_parts(citadel: &Path, set: &str, files: &str) -> Res<()> {
    let found: Vec<PathBuf> = files.lines().map(|f| PathBuf::from(f.trim())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("vpk")) && whole(p)).collect();
    let called = if found.is_empty() { vec![] } else { labels(&found, Path::new("")) };
    let (mut l, mut any) = (library(citadel)?, false);
    for i in packs(citadel, &l).into_iter().map(|p| p.item).filter(|i| i.set == set && i.owner.is_none()) {
        // Two packs with the same file name can't be told apart.
        let mut same = found.iter().zip(&called).filter(|(p, _)| stem(p) == i.part);
        let (Some((_, name)), None) = (same.next(), same.next()) else { continue };
        if let Some(k) = l.packs.get_mut(&i.id).filter(|_| *name != i.part) { (k.name, k.part, any) = (i.title, name.clone(), true); }
    }
    if any { save(citadel, &l) } else { Err("The author didn't name the options in this download.".into()) }
}

/// Pictures are kept here, so the library and a mod's page can show them without going online. The first is the mod's own, and the others have a number.
fn shots(citadel: &Path) -> PathBuf { home(citadel).join("pictures") }
fn shot(f: &From) -> String { format!("{}-{}", if f.sound { "sound" } else { "mod" }, f.id) }
/// Ends the name of a picture GameBanana covers up, so the page can hide it again.
const COVERED: &str = "-covered";
/// The covered one first, in case the author marked the mod as sensitive later on.
fn saved(citadel: &Path, name: &str) -> Option<String> { [COVERED, ""].map(|end| format!("{name}{end}")).into_iter().find(|n| shots(citadel).join(n).is_file()) }
/// What a mod's nth picture is called, without its ending.
fn nth(name: String, n: usize) -> String { if n == 0 { name } else { format!("{name}-{n}") } }
/// Where a mod's pictures are.
fn shot_urls(page: &serde_json::Value) -> Vec<String> {
    let url = |pic: &serde_json::Value| Some(format!("{}/{}", pic["_sBaseUrl"].as_str()?, pic["_sFile530"].as_str().or(pic["_sFile"].as_str())?));
    page["_aPreviewMedia"]["_aImages"].as_array().into_iter().flatten().filter_map(url).filter(|u| u.starts_with("https://images.gamebanana.com/")).collect()
}
/// How the names of its pictures end.
fn ending(page: &serde_json::Value) -> &'static str { if page["_sInitialVisibility"] == "show" { "" } else { COVERED } }
/// Removes a mod's pictures, except the ones in `but`.
fn clear(citadel: &Path, f: &From, but: &[(String, String)]) {
    let name = shot(f);
    for p in fs::read_dir(shots(citadel)).into_iter().flatten().flatten() {
        let n = p.file_name().to_string_lossy().into_owned();
        if n.strip_prefix(&name).is_some_and(|r| r.is_empty() || r.starts_with('-')) && !but.iter().any(|b| b.0 == n) { let _ = fs::remove_file(p.path()); }
    }
}
/// What GameBanana said about a mod when it was downloaded, so its page opens without asking again. `log` is its changelog, `at` when this was, and `shots` the pictures that are saved.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Details { pub at: u64, pub about: serde_json::Value, pub log: serde_json::Value, pub shots: Vec<String> }
fn details_file(citadel: &Path, f: &From) -> PathBuf { home(citadel).join("details").join(shot(f) + ".json") }
pub fn details(citadel: &Path, id: u64, sound: bool) -> Option<Details> {
    let f = From { id, sound, ..From::default() };
    let mut d: Details = serde_json::from_slice(&fs::read(details_file(citadel, &f)).ok()?).ok()?;
    d.shots = (0..shot_urls(&d.about).len()).filter_map(|n| saved(citadel, &nth(shot(&f), n))).collect();
    Some(d)
}
/// Saves a mod's details and pictures. It works without them, so what can't be saved is left out.
fn keep(citadel: &Path, f: &From, about_it: serde_json::Value, bare: bool) {
    let end = ending(&about_it);
    let pics: Vec<(String, String)> = shot_urls(&about_it).into_iter().enumerate().map(|(n, u)| (nth(shot(f), n) + end, u)).collect();
    // An answer without pictures may be a mod that was taken down, so the saved ones stay.
    if !pics.is_empty() { clear(citadel, f, &pics); }
    if bare || end.is_empty() { for few in pics.chunks(6) { std::thread::scope(|s| for (n, u) in few { s.spawn(move || save_shot(citadel, n, u)); }); } }
    let d = Details { at: now(), log: about(f.id, f.sound, "Updates?_nPage=1&_nPerpage=15").unwrap_or_default(), about: about_it, shots: vec![] };
    let (to, part) = (details_file(citadel, f), details_file(citadel, f).with_extension("tmp"));
    let _ = fs::create_dir_all(to.parent().unwrap()).and_then(|_| fs::write(&part, serde_json::to_vec(&d).unwrap())).and_then(|_| fs::rename(&part, &to)).inspect_err(|_| { let _ = fs::remove_file(&part); });
}
fn author(page: &serde_json::Value) -> String { page["_aSubmitter"]["_sName"].as_str().unwrap_or_default().into() }
fn save_shot(citadel: &Path, name: &str, url: &str) {
    let (to, part) = (shots(citadel).join(name), shots(citadel).join(format!("{name}.tmp")));
    let got = fs::create_dir_all(shots(citadel)).is_ok() && curl().args(["--max-redirs", "0", "--max-time", "30", "--max-filesize", "8000000"]).arg("-o").arg(&part).arg(url).output().is_ok_and(|r| r.status.success());
    if !got || fs::rename(&part, &to).is_err() { let _ = fs::remove_file(&part); }
}
/// Gets the pictures, authors and details that are missing. Sensitive pictures only with `bare`.
pub fn pictures(citadel: &Path, bare: bool) -> Res<()> {
    let (mut l, mut by) = (library(citadel)?, HashMap::new());
    let want: BTreeMap<String, From> = packs(citadel, &l).into_iter().filter_map(|p| p.item.from).filter(|f| f.by.is_empty() || saved(citadel, &shot(f)).is_none() || !details_file(citadel, f).is_file()).map(|f| (shot(&f), f)).collect();
    for few in want.into_iter().collect::<Vec<_>>().chunks(3) {
        std::thread::scope(|s| {
            let asked: Vec<_> = few.iter().map(|(n, f)| s.spawn(move || {
                let page = about(f.id, f.sound, "ProfilePage").ok()?;
                let by = author(&page);
                keep(citadel, f, page, bare);
                Some((n.clone(), by))
            })).collect();
            by.extend(asked.into_iter().filter_map(|t| t.join().ok().flatten()));
        });
    }
    let mut any = false;
    for f in l.packs.values_mut().filter_map(|k| k.from.as_mut()).filter(|f| f.by.is_empty()) {
        if let Some(b) = by.get(&shot(f)).filter(|b| !b.is_empty()) { (f.by, any) = (b.clone(), true); }
    }
    if any { save(citadel, &l) } else { Ok(()) }
}
/// A saved picture. The name comes from an address, so it mustn't lead out of the folder.
pub fn picture(citadel: &Path, name: &str) -> Option<Vec<u8>> {
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return None; }
    fs::read(shots(citadel).join(name)).ok()
}
