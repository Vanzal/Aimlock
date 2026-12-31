//! FPS settings in gameinfo.gi, and the player's autoexec.cfg.
use crate::{steam, vpk::Res};
use serde::Serialize;
use std::{collections::{BTreeSet, HashMap, HashSet}, fs, hash::{DefaultHasher, Hasher}, path::Path};

/// `level` is the first preset with the setting: 1 for Balanced, 2 for Most FPS.
pub struct Setting { pub id: &'static str, pub level: u8, pub name: &'static str, pub words: &'static str, sets: &'static [(&'static str, &'static str)] }
const fn s(id: &'static str, level: u8, name: &'static str, words: &'static str, sets: &'static [(&'static str, &'static str)]) -> Setting { Setting { id, level, name, words, sets } }
/// Nothing here may show players something the game hides, or change what Deadlock's own video settings already cover.
/// Cloth stays out too, because switching it off breaks some recoloured heroes.
pub const SETTINGS: &[Setting] = &[
    s("shadow-size", 1, "Smaller lamp shadows", "Shadows from lamps get blurrier.", &[("lb_dynamic_shadow_resolution_base", "512"), ("lb_barnlight_shadowmap_scale", "0.5")]),
    s("fog", 1, "Simpler fog", "Fog and light beams lose some detail.", &[("volume_fog_width", "120"), ("volume_fog_height", "80"), ("volume_fog_depth", "64")]),
    s("clutter", 1, "No small clutter", "Leaves, litter and pebbles go.", &[("sc_clutter_enable", "false")]),
    s("hair", 1, "Simpler hair", "Hair loses its own shading and shadows.", &[("r_hair_ao", "false"), ("r_hair_shadowtile", "false")]),
    s("menus", 1, "Plain menus", "Menus lose their blur and soft shadows.", &[("panorama_disable_blur", "true"), ("panorama_disable_box_shadow", "true")]),
    s("ropes", 1, "Stiff ropes and cables", "They stop swaying and look more angular.", &[("rope_subdiv", "0"), ("rope_wind_dist", "0"), ("rope_collide", "0")]),
    s("sparks", 1, "No sparks or splashes", "Bullets hitting metal and water look plainer.", &[("fx_drawmetalspark", "false"), ("cl_show_splashes", "false")]),
    s("marks", 1, "Blurrier marks on heroes", "Bullet marks on heroes use smaller pictures.", &[("r_character_decal_resolution", "256")]),
    s("own-hero", 1, "Less detail on your own hero", "Yours is drawn like everyone else’s.", &[("citadel_player_model_force_highest_lod", "false")]),
    s("shadows", 2, "No lamp or distant shadows", "The sun keeps its shadows. Change those in Deadlock.", &[("lb_enable_shadow_casting", "false"), ("r_citadel_distancefield_shadows", "false")]),
    s("grass", 2, "No grass", "Lawns become flat ground.", &[("r_grass_quality", "0")]),
    s("wind", 2, "No wind", "Plants and banners stand still.", &[("r_world_wind_strength", "0")]),
    s("effects", 2, "Simpler effects", "Abilities lose some of their extra particles.", &[("r_particle_max_detail_level", "1")]),
    s("effect-lights", 2, "No light from effects", "Abilities and shots stop lighting up what’s near them.", &[("r_citadel_disable_particle_lights", "true")]),
    s("faces", 2, "Still faces", "Heroes’ faces stop moving.", &[("r_morphing_enabled", "false")]),
    s("bodies", 2, "No falling bodies", "The dead vanish instead of tumbling.", &[("cl_disable_ragdolls", "true")]),
];

const START: &str = "// Aimlock FPS settings - start";
const END: &str = "// Aimlock FPS settings - end";

/// gameinfo.gi without our part, and what our part and everyone else set.
struct Info<'a> { lines: Vec<&'a str>, ours: Vec<(String, String)>, others: HashMap<String, &'static str>, close: usize }
fn read(t: &str) -> Res<Info<'_>> {
    let mut lines: Vec<&str> = t.split_inclusive('\n').collect();
    let mut ours = vec![];
    if let Some(a) = lines.iter().position(|l| l.trim() == START) {
        let n = lines[a..].iter().position(|l| l.trim() == END).ok_or("Aimlock's part of gameinfo.gi is damaged. In Steam, open Deadlock's properties, choose Installed Files and verify them, then try again.")?;
        for l in lines.drain(a..=a + n) { let mut w = steam::words(l).into_iter(); if let (Some(k), Some(v)) = (w.next(), w.next()) { ours.push((k, v)); } }
    }
    let start = lines.iter().position(|l| steam::words(l).first().is_some_and(|w| w == "convars")).ok_or("gameinfo.gi has no ConVars section")?;
    let (mut depth, mut others, mut who) = (0, HashMap::new(), "gameinfo.gi");
    for (i, l) in lines.iter().enumerate().skip(start) {
        // The other tools name themselves in a comment above their lines.
        for tool in ["CompLock", "Deadlock Mod Manager"] { if l.trim_start().starts_with("//") && l.contains(tool) { who = tool; } }
        let w = steam::words(l);
        if depth == 1 { if let Some(k) = w.first().filter(|k| *k != "{" && *k != "}") { others.insert(k.clone(), who); } }
        for x in &w {
            if x == "{" { depth += 1; }
            if x == "}" { depth -= 1; if depth == 0 { return Ok(Info { lines, ours, others, close: i }); } }
        }
    }
    Err("gameinfo.gi has an unfinished ConVars section".into())
}

/// Returns gameinfo.gi with exactly these settings in our part, or None if it's like that already. Lines other tools wrote stay, and win.
pub fn patch(t: &str, ids: &BTreeSet<String>) -> Res<Option<String>> {
    let i = read(t)?;
    let l = i.lines[i.close];
    let (indent, eol) = (&l[..l.len() - l.trim_start().len()], if l.ends_with("\r\n") { "\r\n" } else { "\n" });
    let sets: String = SETTINGS.iter().filter(|s| ids.contains(s.id)).flat_map(|s| s.sets).filter(|(k, _)| !i.others.contains_key(*k)).map(|(k, v)| format!("{indent}\t\"{k}\"\t\"{v}\"{eol}")).collect();
    let mut n = i.lines[..i.close].concat();
    if !sets.is_empty() { n += &format!("{indent}\t{START}{eol}{sets}{indent}\t{END}{eol}"); }
    n += &i.lines[i.close..].concat();
    Ok((n != t).then_some(n))
}

#[derive(Serialize)]
pub struct Shown { pub id: &'static str, pub level: u8, pub name: &'static str, pub words: &'static str, pub on: bool, /** Who set all of it already. */ pub owner: Option<&'static str> }
pub fn shown(t: &str) -> Res<Vec<Shown>> {
    let i = read(t)?;
    Ok(SETTINGS.iter().map(|s| {
        let free: Vec<_> = s.sets.iter().filter(|(k, _)| !i.others.contains_key(*k)).collect();
        Shown { id: s.id, level: s.level, name: s.name, words: s.words, on: !free.is_empty() && free.iter().all(|(k, v)| i.ours.iter().any(|(a, b)| a == k && b == v)), owner: if free.is_empty() { i.others.get(s.sets[0].0).copied() } else { None } }
    }).collect())
}
pub fn settings(citadel: &Path) -> Res<Vec<Shown>> { shown(&steam::gameinfo(citadel)?.1) }
/// Takes effect the next time Deadlock starts.
pub fn set(citadel: &Path, ids: &BTreeSet<String>) -> Res<bool> { steam::edit_gameinfo(citadel, |t| patch(t, ids)) }

/// The player's startup commands: the file as it is, and as it was before Aimlock first saved it.
#[derive(Serialize)]
pub struct Autoexec { pub text: String, pub old: Option<String> }
fn text(p: &Path) -> Res<Option<String>> {
    match fs::read(p) {
        Ok(b) => String::from_utf8(b).map(Some).map_err(|_| "autoexec.cfg has letters Aimlock can't read. Open it in Notepad, choose Save as, pick UTF-8 and save it.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Can't read autoexec.cfg: {e}")),
    }
}
pub fn autoexec(citadel: &Path) -> Res<Autoexec> {
    let d = citadel.join("cfg");
    Ok(Autoexec { text: text(&d.join("autoexec.cfg"))?.unwrap_or_default(), old: text(&d.join("autoexec.cfg.aimlock-backup"))? })
}
pub fn save_autoexec(citadel: &Path, new: &str) -> Res<()> {
    let d = citadel.join("cfg");
    let (p, tmp, backup) = (d.join("autoexec.cfg"), d.join("autoexec.cfg.aimlock-tmp"), d.join("autoexec.cfg.aimlock-backup"));
    let old = text(&p)?;
    let put = |to: &Path, t: &str| fs::write(&tmp, t).and_then(|_| fs::rename(&tmp, to)).map_err(|e| format!("Can't save autoexec.cfg: {e}"));
    fs::create_dir_all(&d).map_err(|e| format!("Can't save autoexec.cfg: {e}"))?;
    if let Some(o) = old.as_ref().filter(|_| !backup.exists()) { put(&backup, o)?; }
    // A text box only has plain line ends.
    let n = new.replace("\r\n", "\n");
    put(&p, &if old.is_none_or(|o| o.contains("\r\n")) { n.replace('\n', "\r\n") } else { n })
}

/// The commands in a line of a .cfg file, each as its words.
fn commands(l: &str) -> Vec<Vec<String>> {
    let (mut all, mut cmd, mut word, mut quoted) = (vec![], vec![], String::new(), false);
    let mut c = l.chars().peekable();
    while let Some(x) = c.next() {
        if x == '"' { quoted = !quoted; continue; }
        let stop = !quoted && x == '/' && c.peek() == Some(&'/');
        if !quoted && (stop || x == ';' || x.is_whitespace()) {
            if !word.is_empty() { cmd.push(std::mem::take(&mut word)); }
            if x == ';' { all.push(std::mem::take(&mut cmd)); }
            if stop { break; }
        } else { word.push(x); }
    }
    if !word.is_empty() { cmd.push(word); }
    all.push(cmd);
    all.retain(|c| !c.is_empty());
    all
}
fn key(n: &[u8]) -> u64 { let mut h = DefaultHasher::new(); for b in n { h.write_u8(b.to_ascii_lowercase()); } h.finish() }

/// Every name in the game's programs, which includes all its commands and settings. Only their hashes, to save memory.
pub struct Names(HashSet<u64>);
impl Names {
    pub fn read(citadel: &Path) -> Res<Names> {
        let mut files = vec![];
        for d in [citadel.join("bin").join("win64"), citadel.with_file_name("bin").join("win64")] {
            files.extend(fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("exe"))));
        }
        let mut names = HashSet::new();
        for f in files {
            let b = fs::read(&f).map_err(|e| format!("Can't read {}: {e}", f.display()))?;
            for run in b.split(|b| *b == 0) {
                let n = run.iter().rev().take(65).take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
                if (2..65).contains(&n) { names.insert(key(&run[run.len() - n..])); }
            }
        }
        if names.is_empty() { return Err("Deadlock's program files weren't found, so the commands can't be checked.".into()); }
        Ok(Names(names))
    }
    /// The lines, from 0, on which Deadlock knows none of the commands.
    pub fn unknown(&self, text: &str) -> Vec<usize> {
        let lines: Vec<_> = text.trim_start_matches('\u{feff}').lines().map(commands).collect();
        let made: HashSet<String> = lines.iter().flatten().filter(|c| c[0].eq_ignore_ascii_case("alias")).filter_map(|c| c.get(1)).map(|n| n.to_ascii_lowercase()).collect();
        let knows = |c: &[String]| {
            let n = c[0].to_ascii_lowercase();
            // The name of a section in gameinfo.gi, often pasted here by mistake.
            n != "convars" && (made.contains(&n) || self.0.contains(&key(n.trim_start_matches(['+', '-']).as_bytes())))
        };
        lines.iter().enumerate().filter(|(_, l)| !l.is_empty() && !l.iter().any(|c| knows(c))).map(|x| x.0).collect()
    }
}
