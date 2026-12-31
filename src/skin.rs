//! The skin editor: starts from a hero's own look or a skin in the library, and makes a new pack with other colours, pictures and sounds.
//! The game and the other pack are only read.
use crate::{audio::{self, Hit}, kv3::V, pack::{colour_param, gameplay, Files, Game, Hero, Mat, Progress}, res::Resource, tex::{self, Adjust}, vpk::{Res, Vpk}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet, HashSet}, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering}, Mutex}};

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub enum Side { Body, Weapon }
/// A colour texture. `main` ones are on the hero's own model, not only on something an ability adds.
#[derive(Clone, Debug, Serialize)]
pub struct Paint { pub file: String, pub side: Side, pub width: usize, pub height: usize, pub main: bool }
/// One of the hero's portraits. The game keeps some in several files.
#[derive(Clone, Debug, Serialize)]
pub struct Picture { pub id: &'static str, pub name: &'static str, pub files: Vec<String>, pub width: usize, pub height: usize }
/// Sounds the game picks from at random, so they're replaced together.
#[derive(Clone, Debug, Serialize)]
pub struct Sound { pub id: String, pub name: String, pub weapon: bool, pub files: Vec<String> }

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Edits { pub body: Adjust, pub weapon: Adjust, pub pictures: BTreeMap<String, PathBuf>, pub sounds: BTreeMap<String, Hit> }

pub struct Skin {
    game: Game, pack: Option<Vpk>, mats: Vec<(String, Side)>,
    pub paints: Vec<Paint>, pub pictures: Vec<Picture>, pub sounds: Vec<Sound>,
    /// Heroes that wear some of the same textures, which are left alone.
    pub shared: Vec<String>,
    /// Whether part of the hero has its colours in the model and not in a texture. Only its brightness can change.
    pub moulded: bool,
}

const PORTRAITS: [(&str, &str, &str); 6] = [("card", "Portrait", "_card"), ("critical", "Portrait, badly hurt", "_card_critical"), ("gloat", "Portrait, gloating", "_card_gloat"), ("vertical", "Tall portrait", "_vertical"), ("sm", "Small portrait", "_sm"), ("mm", "Minimap icon", "_mm")];

/// Tells weapons from bodies by name, which is all the game gives. Heroes without a weapon of their own, like Infernus, have none.
fn side(mat: &str) -> Side {
    let name = mat.rsplit('/').next().unwrap_or(mat).trim_end_matches("_c").trim_end_matches(".vmat");
    let weapon = |w: &str| w.ends_with("gun") || w.ends_with("sword") || w.starts_with("knife") || ["weapon", "weapons", "pistol", "rifle", "crossbow", "bat", "rapier", "missile", "grenade"].contains(&w);
    // A bow is a ribbon in most mods. Grey Talon's is the only one that shoots.
    if name == "archer_bow" || name.split(['_', '-', ' ', '.']).any(|w| weapon(w.trim_end_matches(|c: char| c.is_ascii_digit()))) { Side::Weapon } else { Side::Body }
}

/// Files a pack can do without: labels of mod programs, which the game doesn't read, and what came along from the author's own folders.
fn junk(n: &str) -> bool { !n.contains('/') || n.split('/').any(|d| d.starts_with('.') || d == "node_modules" || d == "__macosx") }

impl Skin {
    /// Everything about a hero that can be changed, in the game's own files or in a pack's.
    pub fn open(citadel: &Path, hero: &str, pack: Option<&Path>) -> Res<Skin> {
        let game = Game::open(citadel)?;
        let heroes = game.heroes(citadel)?;
        let hero = heroes.iter().find(|h| h.id == hero).ok_or("That hero isn't in the game any more.")?;
        let mut s = Skin { game, pack: pack.map(Vpk::open).transpose()?, mats: vec![], paints: vec![], pictures: vec![], sounds: vec![], shared: vec![], moulded: false };
        s.find_paints(hero, &heroes)?;
        let list = Resource::parse(&s.game.vpk.read("scripts/heroes.vdata_c")?)?.kv(b"DATA")?;
        s.find_pictures(list.get(&hero.id).ok_or("That hero isn't in the game any more.")?);
        s.find_sounds(&list, &heroes, hero)?;
        Ok(s)
    }

    fn has(&self, n: &str) -> bool { self.pack.as_ref().is_some_and(|p| p.has(n)) || self.game.vpk.has(n) }
    fn from(&self, n: &str) -> &Vpk { self.pack.as_ref().filter(|p| p.has(n)).unwrap_or(&self.game.vpk) }
    pub fn read(&self, n: &str) -> Res<Vec<u8>> { self.from(n).read(n) }
    /// Whether a file is the hero's. The game's other folders hold things that effects, menus and troopers use too. A file only the pack has can be anywhere.
    fn own(&self, n: &str) -> bool { self.has(n) && !gameplay(n) && (!self.game.vpk.has(n) || ["models/heroes", "models/abilities/", "models/weapons/"].iter().any(|d| n.starts_with(d))) }
    fn mats_in(&self, model: &str) -> impl Iterator<Item = String> { self.game.refs(self.from(model), model).into_iter().filter(|r| r.ends_with(".vmat")).map(|r| r + "_c") }

    fn materials(&self, h: &Hero, names: &BTreeSet<&String>) -> BTreeSet<String> {
        let mut m = self.game.hero_materials(h, names);
        let dir = h.folder().to_string() + "/";
        if let Some(p) = self.pack.as_ref().filter(|p| p.names().any(|n| n.starts_with(&dir))) {
            let models = |v: &Vpk| v.names().filter(|n| n.starts_with(&dir) && n.ends_with(".vmdl_c")).cloned().collect::<Vec<_>>();
            let (mut gone, mut used) = (HashSet::new(), HashSet::new());
            for n in models(&self.game.vpk) { if p.has(&n) { gone.extend(self.game.refs(&self.game.vpk, &n).into_iter().map(|r| r + "_c")); } else { used.extend(self.mats_in(&n)); } }
            for n in models(p) { used.extend(self.mats_in(&n)); }
            // Materials that only the replaced models used aren't seen any more.
            m.retain(|n| !gone.contains(n) || used.contains(n) || p.has(n));
            m.extend(used);
            m.extend(p.names().filter(|n| n.starts_with(&dir) && n.ends_with(".vmat_c")).cloned());
        }
        m.retain(|n| self.own(n));
        m
    }

    fn find_paints(&mut self, hero: &Hero, heroes: &[Hero]) -> Res<()> {
        let names = self.game.model_files();
        let mine = self.materials(hero, &names);
        let worn: HashSet<String> = self.mats_in(&(hero.model.clone() + "_c")).collect();
        let pics = |m: &Mat| m.textures().into_iter().filter(|t| colour_param(&t.0)).map(|t| t.1).collect::<Vec<_>>();
        let mut mats = vec![];
        for n in mine { let m = Mat::open(&self.read(&n)?).map_err(|e| format!("{n}: {e}"))?; mats.push((side(&n), pics(&m), m, n)); }
        // Files another hero wears too aren't this one's to change.
        let mut theirs: HashSet<String> = HashSet::new();
        for h in heroes.iter().filter(|h| h.id != hero.id) {
            let all = self.materials(h, &names);
            let mut both = false;
            for n in &all { for t in self.game.refs(self.from(n), n).into_iter().map(|r| r + "_c").chain([n.clone()]) { if mats.iter().any(|m| m.3 == t || m.1.contains(&t)) && self.own(&t) { both = true; theirs.insert(t); } } }
            if both { self.shared.push(h.name.clone()); }
            // One borrowed from another hero's folder stays too, or the new mod would count as a skin for both.
            let dir = h.folder().to_string() + "/";
            if hero.folder().starts_with(&dir) { continue; }
            theirs.extend(mats.iter().flat_map(|m| m.1.iter().chain([&m.3])).filter(|n| n.starts_with(&dir) && self.game.vpk.has(n)).cloned());
        }
        let mut paints: BTreeMap<String, Paint> = BTreeMap::new();
        for (side, pics, m, n) in &mats {
            let flat = |t: &String| self.from(t).read_head(t, 1 << 14).ok().and_then(|b| tex::average(&b).ok()).is_some_and(|c| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) < 0.02);
            self.moulded |= worn.contains(n) && m.flag("F_VERTEX_COLOR") && pics.iter().all(flat);
            for t in pics.iter().filter(|t| self.own(t) && !theirs.contains(*t)) {
                let Some((width, height)) = self.from(t).read_head(t, 1 << 14).ok().and_then(|b| tex::paintable(&b)).or_else(|| tex::paintable(&self.read(t).ok()?)) else { continue };
                let p = paints.entry(t.clone()).or_insert(Paint { file: t.clone(), side: *side, width, height, main: false });
                p.main |= worn.contains(n);
                if *side == Side::Body { p.side = Side::Body; }
            }
        }
        self.mats = mats.into_iter().filter(|m| !theirs.contains(&m.3)).map(|m| (m.3, m.0)).collect();
        self.paints = paints.into_values().collect();
        // The page shows the first few, so what's only seen while an ability runs goes later.
        let effect = |p: &Paint| ["smoke", "glow", "_fx", "_ui", "invis", "opacity"].iter().any(|w| p.file.rsplit('/').next().is_some_and(|f| f.contains(w)));
        self.paints.sort_by_key(|p| (!p.main, effect(p), std::cmp::Reverse(p.width * p.height)));
        Ok(())
    }

    fn find_pictures(&mut self, hero: &V) {
        let mut text = vec![];
        hero.strings(&mut text);
        // Names inside the game don't always match: Abrams is hero_atlas and his pictures are called bull.
        let Some(name) = text.iter().find_map(|t| t.rsplit_once("images}/heroes/")?.1.strip_suffix("_card.psd").map(str::to_ascii_lowercase)) else { return };
        for (id, label, end) in PORTRAITS {
            let base = format!("panorama/images/heroes/{name}{end}_");
            // Besides the main file there can be one for another size, with a code at the end.
            let fits = |n: &String| n.strip_prefix(&base).and_then(|r| r.strip_suffix(".vtex_c")).is_some_and(|r| r.strip_prefix("psd").or_else(|| r.strip_prefix("png")).is_some_and(|c| c.is_empty() || c.len() == 9 && c.starts_with('_') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())));
            let files: BTreeSet<String> = self.game.vpk.names().chain(self.pack.iter().flat_map(|p| p.names())).filter(|n| fits(n)).cloned().collect();
            let mut files: Vec<_> = files.into_iter().collect();
            files.sort_by_key(|f| f.len());
            let Some((width, height)) = files.first().and_then(|f| tex::size(&self.template(f).ok()?).ok()) else { continue };
            self.pictures.push(Picture { id, name: label, files, width, height });
        }
    }
    /// The file whose shape a replacement takes: the game's, because a mod's may be stored in a way that can't be written.
    fn template(&self, n: &str) -> Res<Vec<u8>> { if self.game.vpk.has(n) { self.game.vpk.read(n) } else { self.read(n) } }

    /// The hero's abilities name sound events, and those name the files. The files are in one folder for abilities and one for the weapon, and neither has to be called like the hero.
    fn find_sounds(&mut self, list: &V, heroes: &[Hero], hero: &Hero) -> Res<()> {
        let v = &self.game.vpk;
        let mut events: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for n in v.names().filter(|n| n.starts_with("soundevents/") && n.ends_with(".vsndevts_c") && !n.contains("/vo/")) {
            let Ok(V::O(found)) = Resource::parse(&v.read(n)?).and_then(|r| r.kv(b"DATA")) else { continue };
            for (k, e) in &found { let mut s = vec![]; e.strings(&mut s); events.insert(k.clone(), s.into_iter().filter(|s| s.ends_with(".vsnd")).map(|s| s.to_ascii_lowercase() + "_c").collect()); }
        }
        let abilities = Resource::parse(&v.read("scripts/abilities.vdata_c")?)?.kv(b"DATA")?;
        // Many heroes borrow from someone else, sometimes more than they have themselves. A folder belongs to the hero for whom it's the largest part.
        let mut claims = vec![];
        for h in heroes {
            let mut hits: BTreeMap<(bool, String), HashSet<&String>> = BTreeMap::new();
            let Some(V::O(bound)) = list.get(&h.id).and_then(|h| h.get("m_mapBoundAbilities")) else { continue };
            for a in bound.iter().filter_map(|(_, a)| abilities.get(a.str()?)) {
                let mut s = vec![];
                a.strings(&mut s);
                for f in s.into_iter().filter_map(|e| events.get(e)).flatten() {
                    let p: Vec<_> = f.splitn(4, '/').collect();
                    if p.len() == 4 && p[0] == "sounds" && (p[1] == "abilities" || p[1] == "weapons") && p[2] != "shared" { hits.entry((p[1] == "weapons", format!("sounds/{}/{}/", p[1], p[2]))).or_default().insert(f); }
                }
            }
            for weapon in [true, false] {
                let all: usize = hits.iter().filter(|(k, _)| k.0 == weapon).map(|(_, f)| f.len()).sum();
                claims.extend(hits.iter().filter(|(k, _)| k.0 == weapon).map(|((_, d), f)| (f.len() as f32 / all as f32, weapon, h.id.clone(), d.clone())));
            }
        }
        claims.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (mut dirs, mut given) = (vec![], HashSet::new());
        for (_, weapon, id, d) in claims {
            if given.contains(&d) || given.contains(&format!("{id}{weapon}")) { continue; }
            if id == hero.id { dirs.push((weapon, d.clone())); }
            given.insert(format!("{id}{weapon}")); given.insert(d);
        }
        let used: BTreeSet<&String> = events.values().flatten().collect();
        let mut out: BTreeMap<String, Sound> = BTreeMap::new();
        for (weapon, dir) in &dirs {
            for f in used.iter().filter(|f| f.starts_with(dir.as_str()) && v.has(f)) {
                if v.read_head(f, 1 << 13).ok().and_then(|b| audio::plays_once(&b)).or_else(|| audio::plays_once(&v.read(f).ok()?)) != Some(true) { continue; }
                let base = f[dir.len()..].trim_end_matches(".vsnd_c");
                let base = base.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['_', '-']);
                let id = format!("{dir}{base}");
                out.entry(id.clone()).or_insert_with(|| Sound { id, name: label(base), weapon: *weapon, files: vec![] }).files.push(f.to_string());
            }
        }
        self.sounds = out.into_values().collect();
        self.sounds.sort_by(|a, b| (!a.weapon, &a.name).cmp(&(!b.weapon, &b.name)));
        Ok(())
    }

    /// One of the listed pictures as RGBA, for the page.
    pub fn show(&self, what: &str) -> Res<(usize, usize, Vec<u8>)> {
        if let Some(p) = self.pictures.iter().find(|p| p.id == what) { return tex::picture(&self.read(&p.files[0])?, 512); }
        if !self.paints.iter().any(|p| p.file == what) { return Err("That picture isn't part of this hero.".into()); }
        tex::picture(&self.read(what)?, 256)
    }
    /// The user's own picture, cut to fit where it goes.
    pub fn show_png(&self, id: &str, png: &Path) -> Res<(usize, usize, Vec<u8>)> {
        let p = self.pictures.iter().find(|p| p.id == id).ok_or("That picture isn't part of this hero.")?;
        Ok((p.width, p.height, tex::fill(&tex::open_png(png)?, p.width, p.height).into_iter().flatten().collect()))
    }
    pub fn listen(&self, id: &str) -> Res<Vec<[i16; 2]>> { audio::unpack(&self.read(&self.sounds.iter().find(|s| s.id == id).ok_or("That sound isn't part of this hero.")?.files[0])?) }

    /// The files of the new pack: everything in the pack it starts from, with the changes on top.
    pub fn build(&self, e: &Edits, p: Progress) -> Res<Files> {
        let mut new = Files::new();
        for (id, png) in &e.pictures {
            p(0., "Fitting your pictures");
            let img = tex::open_png(png)?;
            for f in &self.pictures.iter().find(|p| p.id == *id).ok_or("One of the pictures isn't part of this hero.")?.files { new.insert(f.clone(), tex::replace(&self.template(f)?, &img)?); }
        }
        for (i, (id, hit)) in e.sounds.iter().enumerate() {
            p(0.1 * i as f32 / e.sounds.len() as f32, "Preparing your sounds");
            let s = audio::render(hit)?;
            for f in &self.sounds.iter().find(|s| s.id == *id).ok_or("One of the sounds isn't part of this hero.")?.files { new.insert(f.clone(), audio::compile(&self.template(f)?, &s)?); }
        }
        let by = |s: Side| Some(if s == Side::Body { &e.body } else { &e.weapon }).filter(|a| !a.is_none());
        let jobs: Vec<(&Paint, &Adjust)> = self.paints.iter().filter_map(|t| Some((t, by(t.side)?))).collect();
        let (next, done, out) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new((Files::new(), None)));
        let work = || while let Some((t, a)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let r = self.read(&t.file).and_then(|b| tex::repaint(&b, a)).map_err(|e| format!("{}: {e}", t.file));
            let mut o = out.lock().unwrap();
            if o.1.is_some() { return; }
            match r { Ok(b) => { o.0.insert(t.file.clone(), b); } Err(e) => o.1 = Some(e) }
            drop(o);
            p(0.1 + 0.8 * (done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / jobs.len() as f32, "Changing the colours");
        };
        std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(jobs.len()) { s.spawn(work); });
        let (painted, failed) = out.into_inner().unwrap();
        if let Some(e) = failed { return Err(e); }
        for (n, s) in &self.mats { if let Some(a) = by(*s) { if let Some(b) = self.tint(n, a, &painted)? { new.insert(n.clone(), b); } } }
        new.extend(painted);
        if new.is_empty() { return Err(if e.body.is_none() && e.weapon.is_none() { "Change a colour, a picture or a sound first." } else { "This hero has nothing those colours can change. Try the other colour group." }.into()); }
        if let Some(v) = &self.pack {
            p(0.92, "Copying the rest of the skin");
            if v.names().map(|n| v.len(n)).sum::<usize>() > 1_900_000_000 { return Err("That skin is too large to copy. Start from another one.".into()); }
            for n in v.names().filter(|n| !junk(n)) { if !new.contains_key(n) { new.insert(n.clone(), v.read(n)?); } }
        }
        Ok(new)
    }

    /// The material with its own colours changed the same way, or nothing if it has none that would change.
    fn tint(&self, n: &str, a: &Adjust, painted: &Files) -> Res<Option<Vec<u8>>> {
        let mut m = Mat::open(&self.read(n)?).map_err(|e| format!("{n}: {e}"))?;
        let pics: Vec<_> = m.textures().into_iter().filter(|t| colour_param(&t.0)).map(|t| t.1).collect();
        // The texture already carries the brightness. Where it had to be left alone, the tint carries it instead.
        let dim = Adjust { brightness: if pics.iter().any(|t| painted.contains_key(t)) { 1. } else { a.brightness }, ..*a };
        let mut new: BTreeMap<String, V> = BTreeMap::new();
        for (base, by) in [("g_vColorTint", dim), ("g_vSelfIllumTint", Adjust { brightness: 1., ..*a }), ("g_vSelfIllumFresnelMaskTint", Adjust { brightness: 1., ..*a }), ("g_vSheenColorTint", Adjust { brightness: 1., ..*a }), ("g_vSolidOutlineTint", Adjust { brightness: 1., ..*a })] {
            for i in ["", "1", "2", "3"] {
                let k = format!("{base}{i}");
                let Some([r, g, b, rest @ ..]) = m.value("m_vectorParams", "m_value", &k).map(V::arr) else { continue };
                let (Some(r), Some(g), Some(b)) = (r.num(), g.num(), b.num()) else { continue };
                let old = [r as f32, g as f32, b as f32];
                // Tints are linear, and some are above 1.
                let c = by.apply(old.map(|x| if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1. / 2.4) - 0.055 })).map(|x| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) });
                if c.iter().zip(old).any(|(x, y)| (x - y).abs() > 1e-4) { new.insert(k, V::A(c.iter().map(|x| V::F(*x as f64)).chain(rest.iter().cloned()).collect())); }
            }
        }
        if new.is_empty() { return Ok(None); }
        m.vectors(|k, _| new.get(k).cloned());
        m.build().map(Some)
    }
}

/// "a2_smoke_bomb/cast_far" becomes "Smoke bomb: cast far".
fn label(path: &str) -> String {
    let word = |p: &str| {
        let p = p.split_once('_').filter(|(a, _)| a.len() == 2 && a.starts_with('a') && a.ends_with(|c: char| c.is_ascii_digit())).map_or(p, |x| x.1);
        p.split('_').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    };
    let s = path.split('/').map(word).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(": ");
    let mut c = s.chars();
    c.next().map_or_else(|| "Sound".into(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
