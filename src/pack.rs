//! Turns the user's settings into a set of replacement game files, always derived from the installed game version.
use crate::{audio::{self, Hit}, crosshair::Crosshair, kv3::{self, V}, res::{self, Resource}, steam, tex::{self, linear3, Rgb}, vpk::{Res, Vpk}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet, HashMap, HashSet}, path::Path};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum MapTheme { Game, SmoothWhite, BrightWhite, DarkSlate, MutedSand, CyberMono, Custom }
impl MapTheme {
    pub const ALL: [MapTheme; 7] = [MapTheme::Game, MapTheme::SmoothWhite, MapTheme::BrightWhite, MapTheme::DarkSlate, MapTheme::MutedSand, MapTheme::CyberMono, MapTheme::Custom];
    pub fn name(self) -> &'static str { match self { MapTheme::Game => "Game default", MapTheme::SmoothWhite => "Smooth white", MapTheme::BrightWhite => "Bright white", MapTheme::DarkSlate => "Dark slate", MapTheme::MutedSand => "Muted sand", MapTheme::CyberMono => "Cyber mono", MapTheme::Custom => "Custom" } }
    pub fn colour(self, custom: Rgb) -> Option<Rgb> { Some(match self { MapTheme::Game => return None, MapTheme::SmoothWhite => [205, 205, 205], MapTheme::BrightWhite => [245, 245, 245], MapTheme::DarkSlate => [64, 72, 84], MapTheme::MutedSand => [184, 166, 134], MapTheme::CyberMono => [30, 32, 40], MapTheme::Custom => custom }) }
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Sky { Game, PitchBlack, Custom }
impl Sky {
    pub fn colour(self, custom: Rgb) -> Option<Rgb> { match self { Sky::Game => None, Sky::PitchBlack => Some([0; 3]), Sky::Custom => Some(custom) } }
}
/// How much of each texture's detail is kept.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Detail { Game, Light, Medium, Potato, Flat }
impl Detail {
    pub const ALL: [Detail; 5] = [Detail::Game, Detail::Light, Detail::Medium, Detail::Potato, Detail::Flat];
    pub fn name(self) -> &'static str { match self { Detail::Game => "Game default", Detail::Light => "Light", Detail::Medium => "Medium", Detail::Potato => "Potato", Detail::Flat => "Flat" } }
    /// Longest side a texture may have. Flat uses this only where the picture matters.
    fn side(self) -> Option<usize> { Some(match self { Detail::Game => return None, Detail::Light => 1024, Detail::Medium => 512, Detail::Potato | Detail::Flat => 256 }) }
}

/// Colours for playing rather than sightseeing: no shading on heroes, or on the map as well.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Comp { Off, Heroes, Full }
impl Comp {
    pub const ALL: [Comp; 3] = [Comp::Off, Comp::Heroes, Comp::Full];
    pub fn name(self) -> &'static str { match self { Comp::Off => "Off", Comp::Heroes => "Heroes only", Comp::Full => "Full" } }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub recolour: bool, pub colour: Rgb, pub heroes: BTreeMap<String, Rgb>,
    /// Heroes that keep the game's own look while the others are coloured, in comp mode too.
    pub plain: BTreeSet<String>,
    pub presets: Vec<(String, Rgb)>,
    pub map: MapTheme, pub map_custom: Rgb, pub sky: Sky, pub sky_custom: Rgb,
    pub comp: Comp, pub detail: Detail, pub detail_heroes: bool,
    pub gun: f32, pub head: Hit, pub body: Hit, pub kill: Hit, pub game: String,
    /// Only kept here with the other settings. It reaches Deadlock as a code, not in the pack.
    pub crosshair: Crosshair,
    /// The FPS settings the player picked, by `Setting::id`. They go in gameinfo.gi, which a game update puts back to normal.
    pub fps: BTreeSet<String>,
}
impl Default for Config {
    fn default() -> Self { Config { recolour: true, colour: [0, 255, 0], heroes: BTreeMap::new(), plain: BTreeSet::new(), presets: vec![], map: MapTheme::Game, map_custom: [120, 140, 170], sky: Sky::Game, sky_custom: [20, 30, 70], comp: Comp::Off, detail: Detail::Game, detail_heroes: false, gun: 1., head: Hit::default(), body: Hit::default(), kill: Hit::default(), game: String::new(), crosshair: Crosshair::default(), fps: BTreeSet::new() } }
}
impl Config {
    /// Comp mode colours heroes either way, and picks the map and sky itself. The player's own choices stay saved for when it's off.
    pub fn paints_heroes(&self) -> bool { self.recolour || self.comp != Comp::Off }
    pub fn map_colour(&self) -> Option<Rgb> { if self.comp == Comp::Off { self.map.colour(self.map_custom) } else { None } }
    pub fn sky_colour(&self) -> Option<Rgb> { if self.comp == Comp::Off { self.sky.colour(self.sky_custom) } else { Some([0; 3]) } }
    /// Whether both build the same pack. Saved colours, the crosshair and the FPS settings aren't in it.
    pub fn same_pack(&self, o: &Config) -> bool {
        let made = |c: &Config| (c.paints_heroes(), c.colour, c.comp, c.map_colour(), c.sky_colour(), c.detail, c.detail != Detail::Game && c.detail_heroes, c.gun);
        made(self) == made(o) && self.heroes == o.heroes && self.plain == o.plain && [&self.head, &self.body, &self.kill] == [&o.head, &o.body, &o.kill]
    }
    pub fn is_empty(&self) -> bool { !self.paints_heroes() && self.map_colour().is_none() && self.sky_colour().is_none() && self.detail == Detail::Game && self.gun >= 0.995 && [&self.head, &self.body, &self.kill].iter().all(|h| h.path.is_empty()) }
}

#[derive(Clone)]
pub struct Hero { pub id: String, pub name: String, pub(crate) model: String }
impl Hero {
    /// The game folder that holds the hero's model and materials.
    pub fn folder(&self) -> &str { self.model.rsplit_once('/').map_or("", |x| x.0) }
}

/// Texture folders shared with effects, UI and gameplay. Changing one would leak into things the user didn't pick.
fn shared(t: &str) -> bool { ["materials/default/", "materials/particle/", "materials/ui/", "materials/effects/", "materials/fx/", "materials/status/", "materials/water/", "materials/noise/"].iter().any(|p| t.starts_with(p)) }
/// Troopers, bosses, turrets and pickups. Some hero materials and spare hero models borrow from them.
pub(crate) fn gameplay(n: &str) -> bool { n.starts_with("models/npc") || n.starts_with("models/props_gameplay/") }
/// Things players need to recognise.
fn landmark(n: &str) -> bool { ["models/npc", "models/props_gameplay/", "models/heroes", "models/abilities/", "models/base/", "models/items/", "materials/default/", "materials/tools", "materials/particle/", "materials/skybox/", "materials/fx/", "materials/effects/", "materials/water/", "materials/status/", "models/particle/", "models/match_intro/"].iter().any(|p| n.starts_with(p)) }
pub(crate) fn colour_param(n: &str) -> bool { n.starts_with("g_tColor") }
fn numbered(n: &str, base: &str) -> bool { n.strip_prefix(base).is_some_and(|r| r.chars().all(|c| c.is_ascii_digit())) }
fn vec4(c: [f32; 3], w: f64) -> V { V::A(vec![V::F(c[0] as f64), V::F(c[1] as f64), V::F(c[2] as f64), V::F(w)]) }

/// Tiny textures of our own that flat surfaces use instead of the game's pictures.
const WHITE: &str = "materials/aimlock/white.vtex";
const BLACK: &str = "materials/aimlock/black.vtex";
/// A level surface that is as rough as can be, so it has no highlights.
const ROUGH: &str = "materials/aimlock/rough.vtex";
const PAINTS: [(&str, [u8; 4]); 3] = [(WHITE, [255; 4]), (BLACK, [0, 0, 0, 255]), (ROUGH, [128, 128, 255, 255])];
/// How strongly flat surfaces glow. The game can't store more.
const GLOW: f32 = 10.;
/// How hidden an invisible hero is, from 0 to 1. The game names its own values by MurmurHash2 of this text.
const CLOAK: (&str, u32) = ("$cloakfactor", 0x29d0a0df);

/// A decoded material with typed access to its parameter lists.
pub(crate) struct Mat { r: Resource, d: V, repainted: bool }
impl Mat {
    pub(crate) fn open(b: &[u8]) -> Res<Mat> { let r = Resource::parse(b)?; let d = r.kv(b"DATA")?; Ok(Mat { r, d, repainted: false }) }
    fn shader(&self) -> &str { self.d.get("m_shaderName").and_then(V::str).unwrap_or("") }
    pub(crate) fn value(&self, list: &str, field: &str, n: &str) -> Option<&V> { self.d.get(list)?.arr().iter().find(|p| p.get("m_name").and_then(V::str) == Some(n))?.get(field) }
    pub(crate) fn flag(&self, n: &str) -> bool { self.value("m_intParams", "m_nValue", n).is_some_and(|v| v.num() != Some(0.)) }
    pub(crate) fn textures(&self) -> Vec<(String, String)> {
        self.d.get("m_textureParams").map_or(&[][..], V::arr).iter().filter_map(|p| Some((p.get("m_name")?.str()?.to_string(), p.get("m_pValue")?.str()?.trim_start_matches("resource:").to_ascii_lowercase() + "_c"))).collect()
    }
    fn edit(&mut self, list: &str, val: &str, f: impl Fn(&str, &V) -> Option<V>) {
        for p in self.d.get_mut(list).and_then(V::arr_mut).into_iter().flatten() {
            let n = p.get("m_name").and_then(V::str).unwrap_or("").to_string();
            if let Some(v) = p.get(val).and_then(|v| f(&n, v)) { p.set(val, v); }
        }
    }
    pub(crate) fn vectors(&mut self, f: impl Fn(&str, f64) -> Option<V>) { self.edit("m_vectorParams", "m_value", |n, v| f(n, v.arr().get(3).and_then(V::num).unwrap_or(0.))) }
    /// Sets a value, adding it if the material doesn't list it.
    fn put(&mut self, name: &str, v: V) {
        let (list, field) = match &v { V::F(_) => ("m_floatParams", "m_flValue"), V::A(_) => ("m_vectorParams", "m_value"), V::S(..) => ("m_textureParams", "m_pValue"), V::Blob(_) => ("m_dynamicParams", "m_value"), _ => ("m_intParams", "m_nValue") };
        let Some(l) = self.d.get_mut(list).and_then(V::arr_mut) else { return };
        let key = |p: &V| p.get("m_name").and_then(V::str).unwrap_or("").to_ascii_lowercase();
        // The game keeps these lists sorted by name.
        let (k, i) = (name.to_ascii_lowercase(), l.partition_point(|p| key(p) < name.to_ascii_lowercase()));
        if l.get(i).is_some_and(|p| key(p) == k) { l[i].set(field, v); } else { l.insert(i, V::O(vec![("m_name".into(), V::S(name.into(), 0)), (field.into(), v)])); }
    }
    /// Turns a setting off even if the material doesn't list it: the shader's own default is often on.
    fn off(&mut self, name: &str) { self.put(name, if name.starts_with("g_b") { V::I64(0) } else { V::F(0.) }) }
    /// Makes the glow fade as the game hides a hero. The cloak only covers part of a half-hidden hero, and a full glow would shine through the rest.
    fn cloak_glow(&mut self) {
        // The game's own little script: 7 is a number, 0x19 reads a game value, 0x15 multiplies, 0x13 adds, 0 ends. The game only sets the value while a hero is hidden, and one that isn't set counts as 0.
        let mut code = vec![7]; code.extend(GLOW.to_le_bytes());
        code.push(7); code.extend((-GLOW).to_le_bytes());
        code.push(0x19); code.extend(CLOAK.1.to_le_bytes());
        code.extend([0x15, 0x13, 0]);
        self.put("g_flSelfIllumScale1", V::Blob(code));
        if let Some(l) = self.d.get_mut("m_renderAttributesUsed").and_then(V::arr_mut) { l.push(V::S(CLOAK.0.into(), 0)); }
    }
    /// Uses one of our own textures.
    fn paint(&mut self, param: &str, with: &str) {
        let mark = self.d.get("m_textureParams").and_then(|l| l.arr().iter().find_map(|p| if let Some(V::S(_, m)) = p.get("m_pValue") { Some(*m) } else { None })).unwrap_or(0);
        self.put(param, V::S(with.into(), mark));
        self.repainted = true;
    }
    /// Cut-out and see-through materials need their alpha channel kept.
    fn shaped(&self) -> bool { ["F_ALPHA_TEST", "F_TRANSLUCENT", "F_ADDITIVE_BLEND", "F_GLASS"].iter().any(|f| self.flag(f)) }
    /// Takes out everything that would tint a new colour, including what each placed object and painted corner adds.
    fn untint(&mut self) {
        self.vectors(|k, w| if ["g_vColorTint", "g_vBorderTint", "g_vAlbedoContrastSaturationBrightness"].iter().any(|b| numbered(k, b)) { Some(vec4([1.; 3], w)) } else if numbered(k, "g_vEmissiveTint") || numbered(k, "g_vLayerSelfIllumTint") { Some(vec4([0.; 3], w)) } else { None });
        let (all, each): (&[&str], &[&str]) = match self.shader() {
            "environment_blend.vfx" => (&[], &["g_bModelTint", "g_fVertexColorStrength", "g_flWorldOverlayStrength", "g_flOverlayStrength", "g_flOverlayNormalStrength"]),
            "environment_layer.vfx" | "environment_parallax_layered.vfx" => (&[], &["g_fVertexColorStrength", "g_flWorldOverlayStrength"]),
            "environment_simple.vfx" => (&["g_flWorldOverlayStrength"], &[]),
            "pbr.vfx" => (&["g_fVertexColorStrength1"], &[]),
            "citadel_snow.vfx" => (&["g_flGlintIntensity", "g_flOverlayColorStrength", "g_flOverlayNormalStrength"], &[]),
            _ => (&[], &[]),
        };
        for k in all { self.off(k); }
        for (param, _) in self.textures() { if let Some(i) = param.strip_prefix("g_tColor").filter(|i| ["", "1", "2", "3"].contains(i)) { for k in each { self.off(&format!("{k}{}", if i.is_empty() { "1" } else { i })); } } }
    }
    /// Replaces a solid surface's pictures with plain colours, `colour` of each picture and the tint on it. See-through ones and unknown shaders are left as they are, and it returns false.
    /// Without `shading` the colour is a faint tint that glows as strongly as the game allows. Light only meets the faint tint, so it hardly shows.
    fn flatten(&mut self, shading: bool, colour: impl Fn(&str, Tint) -> Res<Rgb>) -> Res<bool> {
        let t: BTreeMap<String, String> = self.textures().into_iter().collect();
        let tint = |m: &Mat, i: &str| m.value("m_vectorParams", "m_value", &format!("g_vColorTint{i}")).and_then(|v| match v.arr() { [r, g, b, ..] => Some([r.num()? as f32, g.num()? as f32, b.num()? as f32]), _ => None }).unwrap_or([1.; 3]);
        match self.shader() {
            "pbr.vfx" if !shading => {
                let ghost = ["F_TRANSLUCENT", "F_ADDITIVE_BLEND", "F_ADVANCED_TRANSLUCENCY", "F_GLASS", "F_CLOAK", "F_UNLIT"].iter().any(|f| self.flag(f));
                // A glow the game drives itself belongs to an ability or a blinking light.
                let driven = ["m_dynamicParams", "m_dynamicTextureParams"].iter().any(|l| self.d.get(l).map_or(&[][..], V::arr).iter().any(|p| p.get("m_name").and_then(V::str).is_some_and(|n| n.contains("SelfIllum"))));
                let Some(pic) = t.get("g_tColor").filter(|_| !ghost && !driven) else { return Ok(false) };
                let faint = tex::light(colour(pic, (tint(self, "1"), false))?).map(|x| x / GLOW);
                // Metal has no soft shading, only reflections of its own colour, and that is the faint tint. Cut-outs keep their picture for its outline and store metal separately.
                self.paint(if self.flag("F_ALPHA_TEST") { "g_tMetalness" } else { "g_tColor" }, WHITE);
                self.paint("g_tSelfIllumMask", WHITE);
                self.paint("g_tNormalRoughness", ROUGH);
                // Bright edges, ink outlines and cloth sheen.
                for k in ["g_tTintMaskRimLightMask", "g_tNprOutlineMask", "g_tSheen"] { if t.contains_key(k) { self.paint(k, BLACK); } }
                self.put("F_SELF_ILLUM", V::I64(1));
                self.put("g_flSelfIllumScale1", V::F(GLOW as f64));
                // Only these surfaces can be hidden.
                if self.flag("F_USE_STATUS_EFFECTS_PROXY") { self.cloak_glow(); }
                self.put("g_vSelfIllumTint1", vec4(faint, 0.));
                self.put("g_vSelfIllumFresnelMaskTint1", vec4([1.; 3], 0.));
                self.off("g_flSelfIllumAlbedoFactor1");
                // Sunlight from behind would still draw a white edge. Only the heroes' lighting can switch that off, and only on a rough surface.
                if self.flag("F_USE_NPR_LIGHTING") { self.put("F_NO_SPECULAR_AT_FULL_ROUGHNESS", V::I64(1)); }
                if self.flag("F_DETAIL") { self.off("g_flDetailBlendFactor1"); }
                if self.flag("F_OVERRIDE_BLOOM_AMOUNT") { self.off("g_flOverrideBloomAmount1"); }
            }
            "environment_layer.vfx" | "environment_blend.vfx" => {
                let mut own = vec![];
                for i in ["1", "2", "3"] {
                    let Some(pic) = t.get(&format!("g_tColor{i}")) else { continue };
                    let masked = self.value("m_intParams", "m_nValue", &format!("g_bMaskColorTint{i}")).and_then(V::num) != Some(0.);
                    let c = colour(pic, (tint(self, i), masked))?;
                    own.push((i, if shading { tex::linear3(c) } else { tex::light(c).map(|x| x / GLOW) }));
                }
                self.untint();
                for (i, c) in own {
                    // One texture holds glow and metal.
                    for (k, with) in [("g_tColor", WHITE), ("g_tPacked", if shading { BLACK } else { WHITE }), ("g_tNormalRoughness", ROUGH)] { self.paint(&format!("{k}{i}"), with); }
                    for k in ["g_vLayerMetalnessContrastBrightness", "g_vLayerRoughnessContrastBrightness"] { self.put(&format!("{k}{i}"), vec4([1., 0., 0.], 0.)); }
                    self.put(&format!("g_vColorTint{i}"), vec4(c, 0.));
                    self.off(&format!("g_bMaskColorTint{i}"));
                    self.put(&format!("g_nTextureColorTintMode{i}"), V::I64(0));
                    self.put(&format!("g_fLayerSelfIllumScale{i}"), V::F(if shading { 0. } else { GLOW as f64 }));
                    self.put(&format!("g_vLayerSelfIllumTint{i}"), vec4([1.; 3], 0.));
                    self.off(&format!("g_flOverrideBloomAmount{i}"));
                }
            }
            "environment_parallax_layered.vfx" if !shading => {
                let Some(pic) = t.get("g_tColor2") else { return Ok(false) };
                let faint = tex::light(colour(pic, ([1.; 3], false))?).map(|x| x / GLOW);
                self.untint();
                // Shop windows are a frame with two pictures behind it. Only the first picture is left, because the frame can't glow.
                for (k, with) in [("g_tMask", BLACK), ("g_tMask2", WHITE), ("g_tColor2", WHITE), ("g_tNormalRoughness", ROUGH), ("g_tNormalRoughness2", ROUGH)] { self.paint(k, with); }
                self.put("g_vEmissiveTint2", vec4(faint, 0.));
                // The shader multiplies the strength by the tint's brightness.
                self.put("g_flEmissiveLevel2", V::F((GLOW / (faint[0] * 0.2125 + faint[1] * 0.7154 + faint[2] * 0.0721)) as f64));
                self.off("g_flEmissiveLevel3");
                self.off("g_flOverrideBloomAmount1");
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(crate) fn build(mut self) -> Res<Vec<u8>> {
        if self.repainted { let l = self.d.get("m_textureParams").map_or(&[][..], V::arr).iter().filter_map(|p| Some(p.get("m_pValue")?.str()?.trim_start_matches("resource:").to_string())).collect(); self.r.set_refs(&l); }
        let d = std::mem::replace(&mut self.d, V::Null); self.r.set_kv(b"DATA", &d)?; Ok(self.r.build())
    }
}

/// A material's own tint, and whether the picture's alpha limits where it applies.
type Tint = ([f32; 3], bool);

pub struct Game { pub(crate) vpk: Vpk }
pub type Files = BTreeMap<String, Vec<u8>>;
pub type Progress<'a> = &'a (dyn Fn(f32, &str) + Sync);

impl Game {
    pub fn open(citadel: &Path) -> Res<Game> { Ok(Game { vpk: Vpk::open(&citadel.join("pak01_dir.vpk"))? }) }

    pub(crate) fn refs(&self, v: &Vpk, n: &str) -> Vec<String> {
        let head = v.read_head(n, 1 << 16).ok();
        head.and_then(|b| res::refs(&b)).or_else(|| res::refs(&v.read(n).ok()?)).unwrap_or_default()
    }

    /// Playable heroes, straight from the game's hero list.
    pub fn heroes(&self, citadel: &Path) -> Res<Vec<Hero>> {
        let d = Resource::parse(&self.vpk.read("scripts/heroes.vdata_c")?)?.kv(b"DATA")?;
        let names = std::fs::read_to_string(citadel.join("resource/localization/citadel_gc_hero_names/citadel_gc_hero_names_english.txt")).unwrap_or_default();
        let names: HashMap<String, String> = names.lines().filter_map(|l| { let q: Vec<_> = l.split('"').collect(); Some((q.get(1)?.strip_suffix(":n")?.to_string(), q.get(3)?.to_string())) }).collect();
        let V::O(o) = &d else { return Err("The game's hero list has changed format".into()) };
        let on = |h: &V, k: &str| h.get(k).and_then(V::num).unwrap_or(0.) != 0.;
        let mut out: Vec<Hero> = o.iter().filter_map(|(id, h)| {
            let model = h.get("m_strModelName")?.str()?.to_ascii_lowercase();
            if on(h, "m_bDisabled") || on(h, "m_bInDevelopment") || h.get("m_eHeroType").is_none() || id == "hero_base" { return None; }
            let name = names.get(id).cloned().unwrap_or_else(|| { let s = id.trim_start_matches("hero_"); s[..1].to_uppercase() + &s[1..] });
            Some(Hero { id: id.clone(), name, model })
        }).collect();
        out.sort_by_key(|h| h.name.to_lowercase());
        if out.is_empty() { return Err("No heroes found in the game files".into()); }
        Ok(out)
    }

    pub(crate) fn model_files(&self) -> BTreeSet<&String> { self.vpk.names().filter(|n| n.ends_with(".vmat_c") || n.ends_with(".vmdl_c")).collect() }

    pub(crate) fn hero_materials(&self, h: &Hero, by_dir: &BTreeSet<&String>) -> BTreeSet<String> {
        let dir = h.folder().to_string() + "/";
        let mut m = BTreeSet::new();
        for n in by_dir.range::<String, _>(dir.clone()..).take_while(|n| n.starts_with(&dir)) {
            if n.ends_with(".vmat_c") { m.insert((*n).clone()); }
            if n.ends_with(".vmdl_c") { m.extend(self.refs(&self.vpk, n).into_iter().filter(|r| r.ends_with(".vmat")).map(|r| r + "_c")); }
        }
        m.extend(self.refs(&self.vpk, &(h.model.clone() + "_c")).into_iter().filter(|r| r.ends_with(".vmat")).map(|r| r + "_c"));
        m.retain(|n| self.vpk.has(n) && !n.starts_with("materials/") && !gameplay(n));
        m
    }

    fn recolour_heroes(&self, c: &Config, heroes: &[Hero], out: &mut Files, p: Progress) -> Res<()> {
        let names = self.model_files();
        // A few heroes borrow files from another hero's folder. The borrower mustn't colour a hero that keeps the game's look.
        let kept: Vec<String> = heroes.iter().filter(|h| c.plain.contains(&h.id)).map(|h| format!("{}/", h.folder())).collect();
        let kept = |n: &str| kept.iter().any(|f| n.starts_with(f.as_str()));
        for (i, h) in heroes.iter().enumerate().filter(|(_, h)| !c.plain.contains(&h.id)) {
            p(i as f32 / heroes.len() as f32, &format!("Colouring {}", h.name));
            let rgb = *c.heroes.get(&h.id).unwrap_or(&c.colour);
            let lin = linear3(rgb);
            for n in self.hero_materials(h, &names) {
                if out.contains_key(&n) || kept(&n) { continue; } // shared with a hero already done, or one left alone
                let mut m = Mat::open(&self.vpk.read(&n)?).map_err(|e| format!("{n}: {e}"))?;
                if c.comp != Comp::Off && m.flatten(false, |_, _| Ok(rgb))? { out.insert(n, m.build()?); continue; }
                let shaped = m.shaped();
                let mut base = [1f32; 3];
                for (param, t) in m.textures() {
                    if !(colour_param(&param) || param == "g_tSheen") { continue; }
                    // The engine's shared grey default can't be replaced, so tint it instead.
                    if t.starts_with("materials/default/") { if colour_param(&param) { base = lin.map(|x| x / 0.495); } continue; }
                    if shared(&t) || gameplay(&t) || kept(&t) || out.contains_key(&t) || !self.vpk.has(&t) { continue; }
                    let o = self.vpk.read(&t)?;
                    let b = if shaped { tex::recolour_alpha(&o, rgb) } else { tex::flat(&o, [rgb[0], rgb[1], rgb[2], 255]) }.map_err(|e| format!("{t}: {e}"))?;
                    out.insert(t, b);
                }
                m.vectors(|k, w| {
                    if numbered(k, "g_vColorTint") { Some(vec4(base, w)) }
                    else if numbered(k, "g_vAlbedoContrastSaturationBrightness") || numbered(k, "g_vSheenColorTint") { Some(vec4([1.; 3], w)) }
                    else if numbered(k, "g_vSelfIllumTint") || numbered(k, "g_vSelfIllumFresnelMaskTint") { Some(vec4(lin, w)) }
                    else if numbered(k, "g_vSolidOutlineTint") { Some(vec4(lin.map(|x| x * 0.15), w)) }
                    else { None }
                });
                out.insert(n, m.build()?);
            }
        }
        Ok(())
    }

    /// Skies and every material used by the main map and the practice maps.
    fn map_info(&self, citadel: &Path) -> Res<(BTreeSet<String>, BTreeSet<String>)> {
        // The snow is drawn over every map and no map mentions it.
        let (mut mats, mut skies) = (BTreeSet::from(["materials/dev/citadel_snow.vmat".to_string()]), BTreeSet::new());
        let mut models: BTreeSet<String> = BTreeSet::new();
        for f in ["dl_midtown.vpk", "new_player_basics.vpk", "hero_testing.vpk"] {
            let path = citadel.join("maps").join(f);
            if f != "dl_midtown.vpk" && !path.exists() { continue; }
            let map = Vpk::open(&path)?;
            for n in map.names() {
                if [".vmdl_c", ".vmap_c", ".vwnod_c"].iter().any(|e| n.ends_with(e)) {
                    for r in self.refs(&map, n) { if r.ends_with(".vmat") { mats.insert(r); } else if n.ends_with(".vwnod_c") && r.ends_with(".vmdl") { models.insert(r + "_c"); } }
                }
                if n.ends_with(".vents_c") {
                    let s = kv3::string_table(Resource::parse(&map.read(n)?)?.block(b"DATA")?).map_err(|e| format!("Map entities: {e}"))?;
                    for x in s { let x = x.trim_start_matches("resource:").to_ascii_lowercase(); if x.starts_with("materials/skybox/") { skies.insert(x + "_c"); } else if x.ends_with(".vmdl") { models.insert(x + "_c"); } }
                }
            }
        }
        for m in models { if self.vpk.has(&m) { mats.extend(self.refs(&self.vpk, &m).into_iter().filter(|r| r.ends_with(".vmat"))); } }
        for n in self.vpk.names() { if n.starts_with("materials/skybox/dl_") && n.ends_with(".vmat_c") { skies.insert(n.clone()); } }
        Ok((mats.into_iter().map(|m| m + "_c").filter(|m| self.vpk.has(m)).collect(), skies))
    }

    /// The plain colour comp mode gives a picture on the map: its own average, washed out.
    fn pale(&self, t: &str, (tint, masked): Tint) -> Res<Rgb> {
        if !self.vpk.has(t) { return Ok([150; 3]); }
        let c = self.vpk.read_head(t, 1 << 14).and_then(|b| tex::average(&b)).or_else(|_| tex::average(&self.vpk.read(t)?)).map_err(|e| format!("{t}: {e}"))?;
        let part = if masked { c[3] } else { 1. };
        Ok(tex::pale(std::array::from_fn(|i| c[i] * (1. + (tint[i] - 1.) * part))))
    }

    fn world(&self, c: &Config, mats: &BTreeSet<String>, skies: &BTreeSet<String>, out: &mut Files, p: Progress) -> Res<()> {
        let (map, sky) = (c.map_colour(), c.sky_colour());
        if let Some(s) = sky {
            p(0.3, "Painting the sky");
            let mut texs = BTreeSet::new();
            for n in skies {
                if n.ends_with(".vtex_c") { texs.insert(n.clone()); }
                else if self.vpk.has(n) { texs.extend(Mat::open(&self.vpk.read(n)?)?.textures().into_iter().filter(|t| t.0 == "g_tSkyTexture").map(|t| t.1)); }
            }
            let mut done = 0;
            for t in texs { if self.vpk.has(&t) && !t.starts_with("materials/default/") { if let Ok(b) = tex::sky(&self.vpk.read(&t)?, s, 0.35) { out.insert(t, b); done += 1; } } }
            if done == 0 { return Err("The map's sky wasn't found. The game may have changed how it stores it.".into()); }
        }
        let horizon = |n: &str| ["models/backdrop/", "models/clouds/", "models/factory/factory_pollution_cloud"].iter().any(|p| n.starts_with(p));
        let mut open = vec![];
        let mut reserved: HashSet<String> = HashSet::new();
        for n in mats {
            let m = Mat::open(&self.vpk.read(n)?).map_err(|e| format!("{n}: {e}"))?;
            // Base buildings are ordinary walls and roofs, and share their textures with the rest of the map.
            let wall = n.starts_with("models/base/") && m.shader().starts_with("environment_");
            if landmark(n) && !horizon(n) && !wall { reserved.extend(m.textures().into_iter().map(|t| t.1)); } else { open.push((n.clone(), m)); }
        }
        // Cut-outs go first, so a texture they share keeps its outline.
        open.sort_by_key(|(_, m)| !m.shaped());
        let total = open.len() as f32;
        for (i, (n, mut m)) in open.into_iter().enumerate() {
            if i % 20 == 0 { p(0.4 + 0.6 * i as f32 / total, "Smoothing the map"); }
            if out.contains_key(&n) { continue; }
            let far = horizon(&n);
            // Without a colour for everything, comp mode gives each picture its own.
            let rgb = match (far, map, sky) { (true, _, Some(s)) => Some(s), (_, Some(c), _) => Some(c), _ if c.comp != Comp::Off => None, _ => continue };
            if rgb.is_none() {
                // Snow would hide the road, and it can't be made flat. This is its own height limit, far below every map.
                if m.shader() == "citadel_snow.vfx" { m.put("g_flMaxHeight", V::F(-1e6)); out.insert(n, m.build()?); continue; }
                if m.flatten(c.comp != Comp::Full, |t, tint| self.pale(t, tint))? { out.insert(n, m.build()?); continue; }
            }
            let hide = far && sky.is_some() && m.shaped() || !far && m.shader() == "citadel_overlay.vfx";
            let shaped = m.shaped();
            for (param, t) in m.textures() {
                // Props borrow pictures from creatures and shops too, and not everything that uses those is in the map's list.
                if shared(&t) || landmark(&t) && !t.starts_with("models/base/") || reserved.contains(&t) || out.contains_key(&t) || !self.vpk.has(&t) { continue; }
                let flat = |c: [u8; 4]| -> Res<Vec<u8>> { tex::flat(&self.vpk.read(&t)?, c) };
                let rgb = match rgb { Some(c) => c, None => self.pale(&t, ([1.; 3], false))? };
                // Alpha is the tint mask on walls, metalness on props and visibility on overlays. All should be off.
                let solid = [rgb[0], rgb[1], rgb[2], 0];
                let b = if param == "g_tColorWorldOverlay" || param == "g_tColorOverlay" { flat([222, 222, 222, 0])? }
                    else if colour_param(&param) || param == "g_tSlushColor" { if shaped && !hide { tex::recolour_alpha(&self.vpk.read(&t)?, rgb)? } else { flat(solid)? } }
                    else if param.starts_with("g_tNormalRoughness") { flat([128, 128, 128, 255])? }
                    else if numbered(&param, "g_tPacked") { flat([0, 0, 0, 0])? }
                    else { continue };
                out.insert(t, b);
            }
            let overlay = m.shader() == "citadel_overlay.vfx";
            m.vectors(|k, w| if far && numbered(k, "g_vSelfIllumTint") || overlay && (k == "g_vColorTranslucencyOutputRange" || k == "g_vNormalTranslucencyOutputRange" || k == "g_vRoughnessSelfIllumAoTranslucencyOutputRange") { Some(vec4([0.; 3], w)) } else { None });
            m.untint();
            out.insert(n, m.build()?);
        }
        Ok(())
    }

    /// Swaps textures for the game's own smaller copies. Ones a colour or theme already replaced are left alone.
    fn shrink(&self, c: &Config, side: usize, map: &BTreeSet<String>, citadel: &Path, out: &mut Files, p: Progress) -> Res<()> {
        p(0., "Finding textures");
        let mut mats = map.clone();
        if c.detail_heroes {
            let names = self.model_files();
            for h in self.heroes(citadel)? { mats.extend(self.hero_materials(&h, &names)); }
        }
        let mut sides: BTreeMap<String, usize> = BTreeMap::new();
        for n in &mats {
            // Flat surfaces no longer use the game's pictures, so there's nothing left to shrink for them.
            let m = match out.get(n) { Some(b) => Mat::open(b), None => Mat::open(&self.vpk.read(n)?) }.map_err(|e| format!("{n}: {e}"))?;
            let picture = c.detail != Detail::Flat || landmark(n) || m.shaped() || m.shader() == "citadel_overlay.vfx";
            for (param, t) in m.textures() {
                if shared(&t) || out.contains_key(&t) || !self.vpk.has(&t) || !c.detail_heroes && t.starts_with("models/heroes") { continue; }
                // Masks place lights, tints and blends, so Flat only smooths the surface itself.
                let surface = colour_param(&param) || ["g_tNormalRoughness", "g_tPacked", "g_tAmbientOcclusion"].iter().any(|s| param.starts_with(s));
                let s = if picture || !surface { side } else { 4 };
                let e = sides.entry(t).or_default();
                *e = s.max(*e);
            }
        }
        let (total, before) = (sides.len() as f32, out.len());
        for (i, (t, s)) in sides.into_iter().enumerate() {
            if i % 50 == 0 { p(0.2 + 0.8 * i as f32 / total, "Shrinking textures"); }
            if let Some(b) = tex::shrink(self.vpk.len(&t), s, |n| self.vpk.read_head(&t, n)).map_err(|e| format!("{t}: {e}"))? { out.insert(t, b); }
        }
        if out.len() == before { return Err("No textures could be made smaller. The game may have changed how it stores them.".into()); }
        Ok(())
    }

    fn guns(&self, level: f32, out: &mut Files) -> Res<()> {
        const NULL: &str = "sounds/common/null.vsnd";
        let silent = level < 0.005;
        if silent && !self.vpk.has("sounds/common/null.vsnd_c") { return Err("The game's silent sound file is missing".into()); }
        let db = 20. * (level.max(1e-4) as f64).log10();
        let list: Vec<String> = self.vpk.names().filter(|n| n.starts_with("soundevents/hero/") && n.ends_with(".vsndevts_c")).cloned().collect();
        let mut hits = 0;
        for n in list {
            let mut r = Resource::parse(&self.vpk.read(&n)?)?;
            let mut d = r.kv(b"DATA").map_err(|e| format!("{n}: {e}"))?;
            let base = |k: &str| d.get(k).and_then(|e| e.get("base")).and_then(V::str).map(str::to_string);
            let V::O(ev) = &d else { continue };
            // Follow each event's parents until a shared weapon base; reloads and zooms ("Foley") are left alone.
            let mut guns = vec![];
            for (k, _) in ev {
                let mut b = base(k);
                let direct = b.as_deref().is_some_and(|x| x.starts_with("Base."));
                for _ in 0..8 { match b.as_deref() { Some(x) if !x.starts_with("Base.") => b = base(x), _ => break } }
                if b.is_some_and(|x| (x == "Base.Weapon" || x.starts_with("Base.Weapon.")) && !x.contains("Foley")) { guns.push((k.clone(), direct)); }
            }
            if guns.is_empty() { continue; }
            hits += guns.len();
            for (k, direct) in guns {
                let e = d.get_mut(&k).unwrap();
                if silent {
                    if let V::O(o) = &mut *e { for (f, v) in o { if f.starts_with("vsnd_files") { let fl = match v { V::S(_, x) => *x, V::A(a) => a.first().map_or(0, |s| if let V::S(_, x) = s { *x } else { 0 }), _ => 0 }; *v = V::S(NULL.into(), fl); } } }
                    if direct { for f in ["vsnd_files_tail", "vsnd_files_tail_interior"] { if e.get(f).is_none() { e.set(f, V::S(NULL.into(), 0)); } } }
                }
                let own = e.get("volume").and_then(V::num);
                if own.is_some() || direct { e.set("volume", V::F(if silent { -80. } else { own.unwrap_or(0.) + db })); }
            }
            r.set_kv(b"DATA", &d)?;
            out.insert(n, r.build());
        }
        if hits == 0 { return Err("No gun sounds found. The game may have changed its sound files.".into()); }
        Ok(())
    }

    fn hits(&self, h: &Hit, kind: &str, out: &mut Files) -> Res<()> {
        if h.path.is_empty() { return Ok(()); }
        let pcm = audio::render(h)?;
        let pre = format!("sounds/hit_indicators/damage_send_{kind}_");
        let l: Vec<String> = self.vpk.names().filter(|n| n.starts_with(&pre) && n.ends_with(".vsnd_c")).cloned().collect();
        if l.is_empty() { return Err(format!("The game's {kind} hit sounds weren't found")); }
        for n in l { let b = audio::compile(&self.vpk.read(&n)?, &pcm).map_err(|e| format!("{n}: {e}"))?; out.insert(n, b); }
        Ok(())
    }

    pub fn build(&self, c: &Config, citadel: &Path, p: Progress) -> Res<Files> {
        let mut out = Files::new();
        p(0., "Preparing sounds");
        self.hits(&c.head, "crit", &mut out)?;
        self.hits(&c.body, "default", &mut out)?;
        self.hits(&c.kill, "lethal", &mut out)?;
        if c.gun < 0.995 { self.guns(c.gun, &mut out)?; }
        if c.paints_heroes() { let h = self.heroes(citadel)?; self.recolour_heroes(c, &h, &mut out, &|f, s| p(0.05 + 0.4 * f, s))?; }
        let (themed, side) = (c.comp != Comp::Off || c.map_colour().is_some() || c.sky_colour().is_some(), c.detail.side());
        if themed || side.is_some() {
            p(0.45, "Reading the map");
            let (mats, skies) = self.map_info(citadel)?;
            if themed { self.world(c, &mats, &skies, &mut out, &|f, s| p(0.5 + 0.2 * f, s))?; }
            if let Some(d) = side { self.shrink(c, d, &mats, citadel, &mut out, &|f, s| p(0.7 + 0.25 * f, s))?; }
        }
        if c.comp != Comp::Off {
            let like = self.vpk.names().filter(|n| n.starts_with("materials/default/") && n.ends_with(".vtex_c")).min().ok_or("The game's basic textures are missing")?;
            let like = self.vpk.read(like)?;
            for (n, rgba) in PAINTS { out.insert(format!("{n}_c"), tex::flat(&like, rgba)?); }
        }
        if out.is_empty() { return Err("Nothing to apply yet. Pick a colour, map, sky, texture detail or sound first.".into()); }
        // The marker is how the app recognises its own pack. It holds no file paths from this PC.
        out.insert(steam::MARKER.into(), format!("{{\"app\":\"Aimlock\",\"version\":\"{}\"}}", env!("CARGO_PKG_VERSION")).into_bytes());
        Ok(out)
    }
}
