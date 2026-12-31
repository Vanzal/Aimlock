//! The mods library: which packs are on, in what order, and where the ones that are off are kept.
//!
//! The files are the truth. A pack is on when it is `addons/pakNN_dir.vpk` and off when it is in `citadel/aimlock/`, and it is
//! recognised by its contents. `library.json` only holds names, origins and profiles, so a crash or another manager can't make it wrong.
use crate::{pack::Hero, steam::{self, windows_tool}, vpk::{self, Res, Vpk}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs, path::{Path, PathBuf}, time::UNIX_EPOCH};

/// Our own pack changes with every Apply, so it goes by this name instead of its contents.
pub const LOOK: &str = "look";
const DMM: &str = "Deadlock Mod Manager";

/// Where a mod was downloaded: GameBanana's numbers for the mod and the file, and the date of the mod's newest file at the time. Sounds are numbered separately there.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct From { pub id: u64, pub file: u64, pub sound: bool, pub date: u64, pub image: String }
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known { name: String, from: Option<From> }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile { pub name: String, pub on: Vec<String> }
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Library { packs: BTreeMap<String, Known>, profiles: Vec<Profile> }

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub id: String, pub name: String, pub from: Option<From>, pub size: u64,
    /// What its picture is called, if one is saved.
    pub picture: Option<String>,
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
            let image = known.and_then(|k| k["images"][0].as_str()).unwrap_or_default().to_string();
            let files: Vec<&str> = ["currentVpks", "disabledVpks"].iter().flat_map(|k| m[*k].as_array().into_iter().flatten()).filter_map(|f| f.as_str()).collect();
            for f in &files {
                let own = stem(Path::new(f));
                let name = if files.len() > 1 { format!("{name} ({})", own.strip_prefix(&format!("{id}_")).unwrap_or(&own)) } else { name.clone() };
                dmm.insert(f.to_ascii_lowercase(), Known { name, from: id.parse().ok().map(|id| From { id, image: image.clone(), ..From::default() }) });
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
        let (mut name, mut from) = known.or(theirs).map_or_else(|| (stem(&path), None), |k| (k.name.clone(), k.from.clone()));
        let mut owner = (theirs.is_some() && known.is_none()).then_some(DMM);
        if let Some((n, _)) = c.complock.get(&file).filter(|x| slot.is_some() && x.1 == size) { (name, from, owner) = (n.clone(), None, Some("CompLock")); }
        if id == LOOK { (name, from, owner) = ("Your Aimlock look".into(), None, None); }
        // Unreadable packs, and second copies of one already listed, can't be told apart later. They stay where they are.
        if copy || vpk.is_none() { owner = Some(if copy { "Copy of another pack" } else { "Not readable" }); id = file; }
        out.push(Pack { item: Item { id, name, from, size, picture: None, slot, owner, heroes: vec![], kinds: vec![], loses: vec![] }, path, vpk });
    }
    out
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
        item.picture = item.from.as_ref().and_then(|f| saved(citadel, f));
        item.loses = lost.into_iter().map(|(w, n)| (all[w].item.id.clone(), n)).collect();
        item.kinds = kinds.into_iter().filter_map(|k| k.1.then_some(k.0)).collect();
        item.heroes = heroes.iter().zip(own).filter_map(|(h, o)| o.then(|| h.id.clone())).collect();
        item
    }).collect();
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
        if id != LOOK && !l.packs.contains_key(id) { l.packs.insert(id.clone(), Known { name: p.item.name.clone(), from: None }); named = true; }
        for (f, end) in parts(&p.path, v) {
            let h = home(citadel).join(format!("{id}{end}"));
            if p.item.slot.is_some() { out.push((f, h.clone())); }
            if let Some(n) = to { back.push((h, citadel.join("addons").join(format!("pak{n:02}{end}")))); }
        }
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
fn active(all: &[Pack]) -> Vec<String> { all.iter().filter(|p| p.item.slot.is_some()).map(|p| p.item.id.clone()).collect() }

/// Adds a pack, or every pack inside an archive, and turns it on. Packs that change the same files are usually versions of one mod, so only the first of those goes on.
/// With `replace`, the new packs take the place of that one and of any others from the same download.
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
    // The numbered parts of a pack aren't packs themselves.
    found.retain(|p| { let s = stem(p); !s.rsplit_once('_').is_some_and(|(_, n)| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit())) || file_name(p).to_ascii_lowercase().ends_with("_dir.vpk") });
    if found.is_empty() { return Err(format!("{} has no mod pack (.vpk) inside.", file_name(file))); }
    let mut l = library(citadel)?;
    let old = packs(citadel, &l);
    let origin = |i: &Item| i.from.as_ref().map(|f| (f.id, f.file, f.sound));
    let gone: Vec<&Item> = old.iter().map(|o| &o.item).find(|i| Some(i.id.as_str()) == replace && i.owner.is_none()).map_or(vec![], |r| old.iter().map(|o| &o.item).filter(|i| i.id == r.id || i.owner.is_none() && origin(i).is_some() && origin(i) == origin(r)).collect());
    let many = found.len() > 1;
    let label = |p: &Path| if many { format!("{name} ({})", stem(p)) } else { name.to_string() };
    // In an update, the versions that were on stay on.
    let was = |p: &Path| gone.iter().find(|g| g.name == label(p)).map(|g| g.slot.is_some());
    found.sort_by_key(|p| was(p) != Some(true));
    let (mut ids, mut on, mut taken): (Vec<String>, Vec<String>, HashSet<String>) = (vec![], vec![], HashSet::new());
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
    for (p, v, id, files) in found {
        if was(p) != Some(false) && v.names().all(|n| !taken.contains(n)) { on.push(id.clone()); taken.extend(v.names().cloned()); }
        if !old.iter().any(|o| o.item.id == id) {
            // The listing goes last, so a pack never shows up before its parts are there.
            for (f, end) in files.into_iter().rev() {
                let to = home(citadel).join(format!("{id}{end}"));
                // What was unpacked, downloaded or made in our own folder is ours to move.
                if f.starts_with(home(citadel)) { fs::rename(&f, &to) } else { copy(&f, &to) }.map_err(|e| format!("Couldn't copy {}: {e}", file_name(&f)))?;
            }
        }
        // Adding a mod again doesn't undo a rename.
        let known = l.packs.entry(id.clone()).or_insert_with(|| Known { name: label(p), from: None });
        if from.is_some() { known.from = from.clone(); }
        ids.push(id);
    }
    if on.is_empty() { on.push(ids[0].clone()); }
    save(citadel, &l)?;
    let mut want = active(&old);
    if gone.is_empty() { on.retain(|o| !want.contains(o)); want.append(&mut on); }
    // An update to a mod that's off stays off.
    let swap = |list: &mut Vec<String>| if let Some(i) = list.iter().position(|w| gone.iter().any(|g| g.id == *w)) {
        list.insert(i, String::new());
        list.retain(|w| !on.contains(w) && !gone.iter().any(|g| g.id == *w));
        let i = list.iter().position(|w| w.is_empty()).unwrap();
        list.splice(i..=i, on.iter().cloned());
    };
    swap(&mut want);
    arrange(citadel, &want)?;
    if !gone.is_empty() {
        l = library(citadel)?;
        for p in &mut l.profiles { swap(&mut p.on); }
        save(citadel, &l)?;
        for g in gone.iter().filter(|g| !ids.contains(&g.id)) { delete(citadel, &g.id)?; }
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

/// Deletes a pack for good. Only packs we look after.
pub fn delete(citadel: &Path, id: &str) -> Res<()> {
    let all = packs(citadel, &library(citadel)?);
    let p = all.iter().find(|p| p.item.id == id).ok_or("That mod isn't there any more.")?;
    if let Some(o) = p.item.owner { return Err(format!("{} can't be deleted here ({o}).", p.item.name)); }
    let Some(v) = &p.vpk else { return Err(format!("{} can't be read, so it can't be deleted here.", p.item.name)) };
    if p.item.slot.is_some() { let mut want = active(&all); want.retain(|w| w != id); arrange(citadel, &want)?; }
    for (_, end) in parts(&p.path, v) { fs::remove_file(home(citadel).join(format!("{id}{end}"))).map_err(|e| format!("Couldn't delete {}: {e}", p.item.name))?; }
    let mut l = library(citadel)?;
    l.packs.remove(id);
    save(citadel, &l)?;
    // The picture belongs to the mod, which can have more packs.
    if let Some(n) = p.item.from.as_ref().map(shot) { if !all.iter().any(|o| o.item.id != id && o.item.from.as_ref().map(shot).as_ref() == Some(&n)) { for end in ["", COVERED] { let _ = fs::remove_file(shots(citadel).join(format!("{n}{end}"))); } } }
    Ok(())
}

pub fn rename(citadel: &Path, id: &str, name: &str) -> Res<()> {
    let mut l = library(citadel)?;
    // An entry in the list is what makes a pack ours, so one that isn't can't get a name here.
    if let Some(i) = packs(citadel, &l).iter().map(|p| &p.item).find(|i| i.id == id) { if let Some(o) = i.owner { return Err(format!("{} can't be renamed here ({o}).", i.name)); } }
    let from = l.packs.get(id).and_then(|k| k.from.clone());
    l.packs.insert(id.into(), Known { name: name.trim().into(), from });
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

/// Downloads one of a mod's files from GameBanana, checks it and adds it. `bare` saves its picture even if it's a sensitive one, and `part` hears how much has arrived.
pub fn download(citadel: &Path, id: u64, file: u64, sound: bool, replace: Option<&str>, bare: bool, part: &(dyn Fn(f32) + Sync)) -> Res<String> {
    let dir = home(citadel).join("downloading");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("Can't create {}: {e}", dir.display()))?;
    let r = download_to(citadel, &dir, id, file, sound, replace, part);
    let _ = fs::remove_dir_all(&dir);
    let (title, from, pic) = r?;
    if let Some((url, end)) = pic.filter(|p| bare || p.1.is_empty()) { save_shot(citadel, &(shot(&from) + end), &url); }
    Ok(title)
}
fn curl() -> std::process::Command { let mut c = windows_tool("curl.exe"); c.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20"]); c }
const OFFLINE: &str = "Couldn't reach GameBanana. Check your internet connection and try again.";
/// What GameBanana says about a mod.
fn about(id: u64, sound: bool) -> Res<serde_json::Value> {
    let r = curl().args(["--max-time", "60"]).arg(format!("https://gamebanana.com/apiv11/{}/{id}/ProfilePage", if sound { "Sound" } else { "Mod" })).output().map_err(|_| OFFLINE)?;
    serde_json::from_slice(&r.stdout).map_err(|_| OFFLINE.into())
}

/// Pictures are kept here, one for each mod, so the library can show them without going online.
fn shots(citadel: &Path) -> PathBuf { home(citadel).join("pictures") }
fn shot(f: &From) -> String { format!("{}-{}", if f.sound { "sound" } else { "mod" }, f.id) }
/// Ends the name of a picture GameBanana covers up, so the page can hide it again.
const COVERED: &str = "-covered";
/// The covered one first, in case the author marked the mod as sensitive later on.
fn saved(citadel: &Path, f: &From) -> Option<String> { [COVERED, ""].map(|end| shot(f) + end).into_iter().find(|n| shots(citadel).join(n).is_file()) }
/// Where a mod's first picture is, and how its name ends.
fn shot_url(page: &serde_json::Value) -> Option<(String, &'static str)> {
    let pic = &page["_aPreviewMedia"]["_aImages"][0];
    let url = format!("{}/{}", pic["_sBaseUrl"].as_str()?, pic["_sFile530"].as_str().or(pic["_sFile"].as_str())?);
    url.starts_with("https://images.gamebanana.com/").then_some((url, if page["_sInitialVisibility"] == "show" { "" } else { COVERED }))
}
/// A mod works without its picture, so one that can't be saved is left for the next time.
fn save_shot(citadel: &Path, name: &str, url: &str) {
    let (to, part) = (shots(citadel).join(name), shots(citadel).join(format!("{name}.tmp")));
    let got = fs::create_dir_all(shots(citadel)).is_ok() && curl().args(["--max-redirs", "0", "--max-time", "30", "--max-filesize", "8000000"]).arg("-o").arg(&part).arg(url).output().is_ok_and(|r| r.status.success());
    if !got || fs::rename(&part, &to).is_err() { let _ = fs::remove_file(&part); }
}
/// Gets the pictures that are missing. Sensitive ones only with `bare`.
pub fn pictures(citadel: &Path, bare: bool) -> Res<()> {
    let want: BTreeMap<String, From> = packs(citadel, &library(citadel)?).into_iter().filter_map(|p| p.item.from).filter(|f| saved(citadel, f).is_none()).map(|f| (shot(&f), f)).collect();
    for few in want.iter().collect::<Vec<_>>().chunks(6) {
        std::thread::scope(|s| for (n, f) in few { s.spawn(move || if let Some((u, end)) = about(f.id, f.sound).ok().and_then(|p| shot_url(&p)).filter(|p| bare || p.1.is_empty()) { save_shot(citadel, &format!("{n}{end}"), &u) }); });
    }
    Ok(())
}
/// A saved picture. The name comes from an address, so it mustn't lead out of the folder.
pub fn picture(citadel: &Path, name: &str) -> Option<Vec<u8>> {
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return None; }
    fs::read(shots(citadel).join(name)).ok()
}
type Shot = Option<(String, &'static str)>;
fn download_to(citadel: &Path, dir: &Path, id: u64, file: u64, sound: bool, replace: Option<&str>, part: &(dyn Fn(f32) + Sync)) -> Res<(String, From, Shot)> {
    let page = about(id, sound)?;
    let f = page["_aFiles"].as_array().into_iter().flatten().find(|f| f["_idRow"].as_u64() == Some(file)).ok_or("That file isn't on GameBanana any more.")?;
    if f["_sAvResult"].as_str() != Some("clean") { return Err("GameBanana's virus scan hasn't cleared this file, so it wasn't downloaded.".into()); }
    let name = f["_sFile"].as_str().unwrap_or_default();
    let ext = name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    if !["vpk", "zip", "7z", "rar"].contains(&ext.as_str()) { return Err(format!("Aimlock can't open .{ext} files. Get this one from its page.")); }
    let (size, to) = (f["_nFilesize"].as_u64().unwrap_or(0), dir.join(format!("mod.{ext}")));
    let arrived = || fs::metadata(&to).map_or(0, |m| m.len());
    let (mut had, mut stuck) = (0, 0);
    // GameBanana often hangs up partway through a large file, so carry on from there for as long as more arrives.
    loop {
        let mut c = curl().args(["--continue-at", "-", "--speed-limit", "1", "--speed-time", "30", "--max-filesize", &(size + 1).to_string()]).arg("-o").arg(&to).arg(format!("https://gamebanana.com/dl/{file}")).spawn().map_err(|_| OFFLINE)?;
        let done = loop {
            if let Some(s) = c.try_wait().map_err(text)? { break s.success(); }
            part(arrived() as f32 / size.max(1) as f32);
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
    if Some(format!("{:x}", sum.compute()).as_str()) != f["_sMd5Checksum"].as_str() { return Err("The download doesn't match GameBanana's checksum, so it wasn't used. Try again.".into()); }
    let mut title = page["_sName"].as_str().unwrap_or(name).to_string();
    // A second file of the same mod needs a name of its own.
    if replace.is_none() && library(citadel)?.packs.values().any(|k| k.name == title && k.from.as_ref().is_some_and(|f| f.file != file)) { title = format!("{title} ({})", name.rsplit_once('.').map_or(name, |n| n.0)); }
    let pic = shot_url(&page);
    let image = pic.iter().find(|p| p.1.is_empty()).map(|p| p.0.clone()).unwrap_or_default();
    // A mod can have several files, so an update is one newer than all of these.
    let date = page["_aFiles"].as_array().into_iter().flatten().filter_map(|f| f["_tsDateAdded"].as_u64()).max().unwrap_or(0);
    let from = From { id, file, sound, date, image };
    add(citadel, &to, &title, Some(from.clone()), replace)?;
    Ok((title, from, pic))
}
