#![windows_subsystem = "windows"]
use aimlock::{audio::{self, Hit}, crosshair::Crosshair, pack::{Comp, Config, Detail, Game, Hero, MapTheme, Sky}, steam, tex::Rgb, vpk};
use eframe::egui::*;
use std::{path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};
mod scene;
use scene::Look;

const WELL: Color32 = Color32::from_rgb(16, 14, 20);
const INK: Color32 = Color32::from_rgb(23, 20, 28);
const PANEL: Color32 = Color32::from_rgb(31, 27, 37);
const CHIP: Color32 = Color32::from_rgb(41, 36, 47);
const RAISED: Color32 = Color32::from_rgb(53, 47, 63);
const LINE: Color32 = Color32::from_rgb(74, 67, 84);
const TEXT: Color32 = Color32::from_rgb(244, 236, 222);
const MUTED: Color32 = Color32::from_rgb(181, 173, 185);
const PAINT: Color32 = Color32::from_rgb(255, 92, 56);
const WARN: Color32 = Color32::from_rgb(255, 190, 92);
/// Hero colour in the preview when heroes aren't recoloured.
const PLAIN: Rgb = [142, 112, 92];
const SWATCHES: [Rgb; 16] = [[0, 255, 0], [255, 0, 0], [0, 140, 255], [255, 255, 0], [255, 0, 255], [0, 255, 255], [255, 128, 0], [255, 255, 255], [128, 255, 0], [255, 0, 110], [120, 60, 255], [0, 255, 150], [255, 200, 120], [160, 160, 170], [90, 20, 30], [15, 15, 18]];

#[derive(Clone, Copy, PartialEq)]
enum Tab { Heroes, World, Aim, Sound, Pack }
#[derive(Clone, PartialEq)]
enum Slot { All, One(String) }

enum Msg {
    Progress(f32, String),
    Loaded(PathBuf, Result<Vec<Hero>, String>),
    Applied(Box<Config>, Result<(String, Color32), String>),
    Saved(Result<String, String>),
    Played(Result<(), String>),
    Checked(Option<PathBuf>, Vec<(u32, usize)>),
}

struct App {
    cfg: Config, applied: Option<Config>, saved: Config, dirty_at: Option<Instant>,
    tab: Tab, slot: Slot, hue: [f32; 3], look: Look, hex: String, preset: String,
    /// The crosshair's colour as typed, its last visible outline strength, and frames left to wait for the clipboard.
    aim_hex: String, edge: f32, pasting: u8,
    game: Option<PathBuf>, heroes: Vec<Hero>, installed: Option<PathBuf>, conflicts: Vec<(u32, usize)>,
    busy: Option<(f32, String)>, note: (String, Color32), tx: mpsc::Sender<Msg>, rx: mpsc::Receiver<Msg>, ctx: Context,
}

fn c32(c: Rgb) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
fn hex(c: Rgb) -> String { format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if !s.is_ascii() { return None; }
    let s = if s.len() == 3 { s.chars().flat_map(|c| [c, c]).collect() } else { s.to_string() };
    if s.len() != 6 { return None; }
    let n = u32::from_str_radix(&s, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn shade(c: Color32, f: f32) -> Color32 { let m = |x: u8| (x as f32 * f).clamp(0., 255.) as u8; Color32::from_rgb(m(c.r()), m(c.g()), m(c.b())) }
fn random_colour() -> Rgb {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let n = (n ^ n >> 13).wrapping_mul(0x9e3779b97f4a7c15);
    let c = ecolor::Hsva::new((n >> 40 & 1023) as f32 / 1023., 0.75 + (n >> 20 & 255) as f32 / 1023., 1., 1.).to_srgb();
    [c[0], c[1], c[2]]
}
fn config_in(app: &str) -> PathBuf { std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default().join(app).join("settings.json") }
fn config_file() -> PathBuf { config_in("Aimlock") }
fn bold() -> FontFamily { FontFamily::Name("bold".into()) }
fn head() -> FontFamily { FontFamily::Name("head".into()) }

fn theme(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (n, b) in [("plex", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/IBMPlexSans-Regular.ttf")) as &[u8]), ("bold", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/IBMPlexSans-SemiBold.ttf"))), ("head", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/IBMPlexSansCondensed-SemiBold.ttf")))] { f.font_data.insert(n.into(), FontData::from_static(b).into()); }
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "plex".into());
    f.families.insert(FontFamily::Monospace, vec!["plex".into()]);
    let rest = f.families[&FontFamily::Proportional].clone();
    for n in ["bold", "head"] { let mut v = vec![n.to_string()]; v.extend(rest.clone()); f.families.insert(FontFamily::Name(n.into()), v); }
    ctx.set_fonts(f);
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles = [(TextStyle::Body, FontId::proportional(15.)), (TextStyle::Button, FontId::new(15., bold())), (TextStyle::Small, FontId::proportional(13.)), (TextStyle::Heading, FontId::new(26., head())), (TextStyle::Monospace, FontId::monospace(14.))].into();
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 32.;
        s.spacing.slider_width = 220.;
        let v = &mut s.visuals;
        v.panel_fill = INK; v.window_fill = PANEL; v.extreme_bg_color = WELL;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = PAINT.gamma_multiply(0.55); v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.hyperlink_color = PAINT;
        let r = CornerRadius::same(7);
        for (w, fill, line) in [(&mut v.widgets.noninteractive, PANEL, LINE), (&mut v.widgets.inactive, RAISED, Color32::TRANSPARENT), (&mut v.widgets.hovered, shade(RAISED, 1.3), LINE), (&mut v.widgets.active, shade(RAISED, 1.5), PAINT), (&mut v.widgets.open, RAISED, LINE)] {
            w.bg_fill = fill; w.weak_bg_fill = fill; w.bg_stroke = Stroke::new(1.0_f32, line); w.corner_radius = r; w.expansion = 0.;
        }
        v.slider_trailing_fill = true;
    });
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        theme(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let cfg: Config = std::fs::read_to_string(config_file()).or_else(|_| std::fs::read_to_string(config_in("Deadtint"))).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let look = Look::new(cfg.map_colour(), cfg.sky_colour(), cfg.comp, if cfg.paints_heroes() { cfg.colour } else { PLAIN });
        let mut a = App { hex: hex(cfg.colour), saved: cfg.clone(), cfg, applied: None, dirty_at: None, tab: Tab::Heroes, slot: Slot::All, hue: [0.; 3], look, preset: String::new(), aim_hex: String::new(), edge: 0.8, pasting: 0, game: None, heroes: vec![], installed: None, conflicts: vec![], busy: None, note: (String::new(), MUTED), tx, rx, ctx: cc.egui_ctx.clone() };
        let saved = Path::new(&a.cfg.game).to_path_buf();
        match (!a.cfg.game.is_empty()).then_some(saved).filter(|p| steam::is_game(p)).or_else(steam::detect) {
            Some(g) => a.open_game(g),
            None => { a.tab = Tab::Pack; a.say("Deadlock wasn't found. Choose its folder to continue.", WARN); }
        }
        a
    }
    fn say(&mut self, s: impl Into<String>, c: Color32) { self.note = (s.into(), c); }
    fn spawn(&self, f: impl FnOnce(&dyn Fn(Msg)) + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || f(&|m| { let _ = tx.send(m); ctx.request_repaint(); }));
    }
    fn open_game(&mut self, g: PathBuf) {
        if self.game.as_ref() != Some(&g) { self.applied = None; }
        self.cfg.game = g.to_string_lossy().into_owned();
        self.game = Some(g.clone());
        self.busy = Some((0., "Reading Deadlock's files".into()));
        self.spawn(move |send| { let r = Game::open(&g).and_then(|x| x.heroes(&g)); send(Msg::Loaded(g, r)); });
    }
    fn check(&self) { if let Some(g) = self.game.clone() { self.spawn(move |send| { let i = steam::installed(&g); let c = i.as_ref().and_then(|p| vpk::Vpk::open(p).ok()).map(|v| steam::conflicts(&g, &v.names().cloned().collect())).unwrap_or_default(); send(Msg::Checked(i, c)); }); } }

    fn make(&mut self, save_as: Option<PathBuf>) {
        let Some(g) = self.game.clone() else { return };
        let c = self.cfg.clone();
        self.busy = Some((0., "Starting".into()));
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.spawn(move |send| {
            let tx = std::sync::Mutex::new(tx);
            let go = || -> Result<PathBuf, String> {
                if let Some(p) = &save_as { steam::can_save(p)?; }
                let files = Game::open(&g)?.build(&c, &g, &|f, s| { let _ = tx.lock().unwrap().send(Msg::Progress(f, s.into())); ctx.request_repaint(); })?;
                let _ = tx.lock().unwrap().send(Msg::Progress(0.97, "Writing the pack".into()));
                let p = match &save_as { Some(p) => p.clone(), None => { std::fs::create_dir_all(g.join("addons")).map_err(|e| format!("Can't create the addons folder: {e}"))?; steam::target(&g)? } };
                vpk::write(&p, &files)?;
                Ok(p)
            };
            let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if save_as.is_some() { send(Msg::Saved(go().map(|p| format!("Saved {}.", name(&p))))); return; }
            let r = steam::ensure_gameinfo(&g).and_then(|fixed| go().map(|p| {
                let lost = steam::overridden(&g);
                let mut s = format!("Applied as {}. {}", name(&p), if fixed { "Addon loading is now switched on in gameinfo.gi. " } else { "" });
                if lost.is_empty() { s.push_str("Restart Deadlock if it's open."); return (s, TEXT); }
                let list: Vec<_> = lost.iter().map(|(n, c)| format!("pak{n:02} ({c} files)")).collect();
                s.push_str(&format!("Other mods load first and replace part of it: {}. Turn those mods off to see all of your look, then restart Deadlock.", list.join(", ")));
                (s, WARN)
            }));
            send(Msg::Applied(Box::new(c), r));
        });
    }
    fn remove(&mut self) {
        let Some(p) = self.game.as_deref().and_then(steam::installed) else { self.say("There's no Aimlock pack to remove.", MUTED); return };
        match std::fs::remove_file(&p) {
            Ok(()) => { self.applied = None; self.say(format!("Removed {}. Restart Deadlock if it's open.", p.file_name().unwrap_or_default().to_string_lossy()), TEXT) }
            Err(e) => self.say(format!("Couldn't remove the pack: {e}. Close Deadlock and try again."), WARN),
        }
        self.check();
    }
    fn pump(&mut self) {
        while let Ok(m) = self.rx.try_recv() { match m {
            Msg::Progress(f, s) => self.busy = Some((f, s)),
            Msg::Loaded(g, r) => { if self.game.as_ref() != Some(&g) { continue; } self.busy = None; match r { Ok(h) => { self.say(format!("Found Deadlock with {} heroes.", h.len()), MUTED); self.heroes = h; } Err(e) => { self.game = None; self.heroes.clear(); self.tab = Tab::Pack; self.say(e, WARN) } } self.check(); }
            Msg::Applied(c, r) => { self.busy = None; match r { Ok((s, colour)) => { self.applied = Some(*c); self.say(s, colour) } Err(e) => self.say(e, WARN) } self.check(); }
            Msg::Saved(r) => { self.busy = None; match r { Ok(s) => self.say(s, TEXT), Err(e) => self.say(e, WARN) } }
            Msg::Played(r) => if let Err(e) = r { self.say(e, WARN) },
            Msg::Checked(i, c) => { self.installed = i; self.conflicts = c; }
        } }
        if self.cfg != self.saved { self.saved = self.cfg.clone(); self.dirty_at = Some(Instant::now()); }
        if self.dirty_at.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) { self.store(); } else if self.dirty_at.is_some() { self.ctx.request_repaint_after(Duration::from_millis(650)); }
    }
    fn store(&mut self) {
        self.dirty_at = None;
        let p = config_file(); let t = p.with_extension("tmp");
        let r = std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&t, serde_json::to_string_pretty(&self.cfg).unwrap())).and_then(|_| std::fs::rename(&t, &p));
        if let Err(e) = r { self.say(format!("Couldn't save your settings: {e}"), WARN); }
    }

    fn colour(&self) -> Rgb { match &self.slot { Slot::All => self.cfg.colour, Slot::One(h) => *self.cfg.heroes.get(h).unwrap_or(&self.cfg.colour) } }
    fn set_colour(&mut self, c: Rgb) { self.hex = hex(c); self.cfg.recolour = true; match &self.slot { Slot::All => self.cfg.colour = c, Slot::One(h) => { self.cfg.plain.remove(h); self.cfg.heroes.insert(h.clone(), c); } } }
    /// Whether the picked hero keeps the game's look.
    fn plain(&self) -> bool { matches!(&self.slot, Slot::One(h) if self.cfg.plain.contains(h)) }
    fn select(&mut self, s: Slot) { self.slot = s; self.hex = hex(self.colour()); }

    fn heroes_tab(&mut self, ui: &mut Ui) {
        let who = match &self.slot { Slot::All => "All heroes".to_string(), Slot::One(i) => self.heroes.iter().find(|h| &h.id == i).map_or(i.clone(), |h| h.name.clone()) };
        ui.horizontal(|ui| {
            ui.add_enabled_ui(self.cfg.paints_heroes(), |ui| {
                ui.heading(&who);
                ui.add_space(4.);
                let r = ui.add(TextEdit::singleline(&mut self.hex).desired_width(76.).font(TextStyle::Monospace).margin(vec2(10., 7.)));
                if r.changed() { if let Some(c) = parse_hex(&self.hex) { let t = self.hex.clone(); self.set_colour(c); self.hex = t; } }
                if r.lost_focus() { self.hex = hex(self.colour()); }
                if ui.button("Random").clicked() { self.set_colour(random_colour()); }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = self.cfg.paints_heroes();
                let free = self.cfg.comp == Comp::Off;
                let r = ui.add_enabled_ui(free, |ui| toggle(ui, &mut on, "Recolour")).inner.on_disabled_hover_text("Comp mode colours heroes, except ones you reset.");
                if free && r.changed() { self.cfg.recolour = on; }
            });
        });
        ui.add_enabled_ui(self.cfg.paints_heroes(), |ui| {
            ui.add_space(2.);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(picker_width(ui));
                    let c = self.colour();
                    if let Some(c) = picker(ui, c, &mut self.hue[0]) { self.set_colour(c); }
                });
                ui.add_space(14.);
                ui.vertical(|ui| {
                    let c = self.colour();
                    if let Some(c) = swatches(ui, c, &SWATCHES) { self.set_colour(c); }
                    ui.add_space(6.);
                    ui.label(RichText::new("Your saved colours").color(MUTED));
                    let mut del = None;
                    ScrollArea::vertical().id_salt("pre").max_height(72.).show(ui, |ui| ui.horizontal_wrapped(|ui| {
                        if self.cfg.presets.is_empty() { ui.label(RichText::new("None yet. Name the current colour below to keep it.").small().color(MUTED)); }
                        for (i, (n, c)) in self.cfg.presets.clone().into_iter().enumerate() {
                            let r = ui.add(Button::new(format!("     {n}")).fill(CHIP)).on_hover_text("Click to use, right-click to delete");
                            droplet(ui.painter(), r.rect.left_center() + vec2(17., 0.), 17., c32(c), true);
                            if r.clicked() { self.set_colour(c); }
                            if r.secondary_clicked() { del = Some(i); }
                        }
                    }));
                    if let Some(i) = del { self.cfg.presets.remove(i); }
                    ui.horizontal(|ui| {
                        ui.add(TextEdit::singleline(&mut self.preset).hint_text(RichText::new("Colour name").color(MUTED)).desired_width(150.).margin(vec2(8., 7.)));
                        let n = self.preset.trim().to_string();
                        if ui.add_enabled(!n.is_empty(), Button::new("Save colour")).clicked() { let c = self.colour(); self.cfg.presets.retain(|p| p.0 != n); self.cfg.presets.push((n, c)); self.preset.clear(); }
                    });
                });
            });
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Change one hero").family(bold()));
                let clear = !self.cfg.heroes.is_empty() || !self.cfg.plain.is_empty();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(clear, Button::new("One colour for all").small()).clicked() { self.cfg.heroes.clear(); self.cfg.plain.clear(); self.select(Slot::All); }
                    if let Slot::One(h) = self.slot.clone() {
                        if ui.add_enabled(self.plain() || self.cfg.heroes.contains_key(&h), Button::new("Same as everyone").small()).clicked() { self.cfg.heroes.remove(&h); self.cfg.plain.remove(&h); self.hex = hex(self.colour()); }
                        if ui.add_enabled(!self.plain(), Button::new(format!("Reset {who}")).small()).on_hover_text("Back to the game's look").clicked() { self.cfg.heroes.remove(&h); self.cfg.plain.insert(h); self.hex = hex(self.colour()); }
                    }
                });
            });
            let w = ui.available_width();
            let cols = (w / 180.).floor().max(3.) as usize;
            let cw = (w - 7. * (cols - 1) as f32 - 10.) / cols as f32;
            let mut pick = None;
            ScrollArea::vertical().id_salt("heroes").auto_shrink(false).show(ui, |ui| Grid::new("hg").spacing(vec2(7., 7.)).show(ui, |ui| {
                if hero_chip(ui, cw, "All heroes", self.cfg.colour, true, self.slot == Slot::All) { pick = Some(Slot::All); }
                for (i, h) in self.heroes.iter().enumerate() {
                    if (i + 1) % cols == 0 { ui.end_row(); }
                    let own = self.cfg.heroes.get(&h.id);
                    let (name, rest) = if self.cfg.plain.contains(&h.id) { (format!("{} (off)", h.name), PLAIN) } else { (h.name.clone(), self.cfg.colour) };
                    if hero_chip(ui, cw, &name, *own.unwrap_or(&rest), own.is_some(), self.slot == Slot::One(h.id.clone())) { pick = Some(Slot::One(h.id.clone())); }
                }
            }));
            if let Some(s) = pick { self.select(s); }
        });
    }

    fn world_tab(&mut self, ui: &mut Ui) {
        // The player's own choices, which comp mode sets aside.
        let (map, sky) = (self.cfg.map.colour(self.cfg.map_custom), self.cfg.sky.colour(self.cfg.sky_custom));
        ui.heading("Comp mode");
        ui.label(RichText::new("Solid heroes on a plain, pale map, with a black sky and no snow.").color(MUTED));
        let w = ((ui.available_width() - 16.) / 3.).floor();
        let hero = if self.cfg.recolour { self.cfg.colour } else { PLAIN };
        ui.horizontal(|ui| for c in Comp::ALL {
            let look = if c == Comp::Off { Look::new(map, sky, c, hero) } else { Look::new(None, Some([0; 3]), c, self.cfg.colour) };
            if theme_card(ui, w, c.name(), &look, true, self.cfg.comp == c) { self.cfg.comp = c; }
        });
        ui.label(RichText::new(match self.cfg.comp {
            Comp::Off => "Heroes and the map follow your own choices.",
            Comp::Heroes => "Heroes lose all light and shadow. The map keeps them.",
            Comp::Full => "Heroes and map lose all light and shadow. Objectives keep theirs.",
        }).color(MUTED));
        ui.add_space(12.);
        let own = self.cfg.comp == Comp::Off;
        const SET_ASIDE: &str = "Comp mode picks this. Your own choice comes back when it's off.";
        let w = ((ui.available_width() - 24.) / 4.).floor();
        ui.heading("Map");
        ui.label(RichText::new(if own { "Replaces walls, floors and props with one smooth colour and hides decals." } else { SET_ASIDE }).color(MUTED));
        ui.add_enabled_ui(own, |ui| {
            ui.horizontal_wrapped(|ui| for t in MapTheme::ALL { if theme_card(ui, w, t.name(), &Look::new(t.colour(self.cfg.map_custom), sky, Comp::Off, PLAIN), false, self.cfg.map == t) { self.cfg.map = t; } });
            if own && self.cfg.map == MapTheme::Custom { ui.push_id("map", |ui| paint_box(ui, &mut self.cfg.map_custom, &mut self.hue[1])); }
        });
        ui.add_space(12.);
        ui.heading("Sky");
        ui.label(RichText::new(if own { "One flat colour. Clouds and distant scenery take the sky colour or disappear." } else { SET_ASIDE }).color(MUTED));
        ui.add_enabled_ui(own, |ui| {
            ui.horizontal(|ui| for (s, n) in [(Sky::Game, "Game default"), (Sky::PitchBlack, "Pitch black"), (Sky::Custom, "Custom")] { if theme_card(ui, w, n, &Look::new(map, s.colour(self.cfg.sky_custom), Comp::Off, PLAIN), false, self.cfg.sky == s) { self.cfg.sky = s; } });
            if own && self.cfg.sky == Sky::Custom { ui.push_id("sky", |ui| paint_box(ui, &mut self.cfg.sky_custom, &mut self.hue[2])); }
        });
        ui.add_space(12.);
        ui.horizontal(|ui| {
            ui.heading("Texture detail");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add_enabled_ui(self.cfg.detail != Detail::Game, |ui| toggle(ui, &mut self.cfg.detail_heroes, "Heroes too")));
        });
        ui.label(RichText::new("Smaller textures use less graphics memory. Gains vary by PC.").color(MUTED));
        let w = ((ui.available_width() - 32.) / 5.).floor();
        ui.horizontal(|ui| for d in Detail::ALL { if detail_card(ui, w, d, self.cfg.detail == d) { self.cfg.detail = d; } });
        ui.label(RichText::new(match self.cfg.detail {
            Detail::Game => "Textures stay as the game made them.",
            Detail::Light => "Close to the original. With heroes too, the pack can reach 1.8 GB.",
            Detail::Medium => "A little blurry up close. With heroes too, the pack can reach 600 MB.",
            Detail::Potato => "Clearly blurry up close. With heroes too, the pack can reach 200 MB.",
            Detail::Flat => "Walls and floors become soft plain colours. Signs, fences and heroes keep a blurry picture.",
        }).color(MUTED));
    }

    fn aim_tab(&mut self, ui: &mut Ui) {
        self.paste(ui);
        let (height, unit) = screen(ui);
        let c = &mut self.cfg.crosshair;
        let w = ui.available_width();
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2((w * 0.39).floor(), 178.), Sense::hover());
            let p = ui.painter_at(r);
            scene::gradient(&p, r, &[(0., Color32::from_rgb(58, 54, 68)), (1., Color32::from_rgb(38, 47, 56))]);
            round_off(ui, r, 9.);
            let reach = c.parts(height).iter().filter(|q| q.opacity > 0.).fold(0f32, |m, q| m.max(q.centre[0].abs() + q.size[0] * 0.5)) * unit;
            if reach > 0. {
                // Whole steps keep the edges sharp. Only very large pasted ones need shrinking.
                let fit = 78. / reach;
                let zoom = if fit < 1. { fit } else { fit.floor().min(6.) };
                scene::crosshair(&p, r.center(), c, height, unit * zoom);
                if zoom > 1. { p.text(r.left_bottom() + vec2(11., -13.), Align2::LEFT_CENTER, format!("{zoom}× size"), FontId::proportional(13.), MUTED); }
            } else { p.text(r.center(), Align2::CENTER_CENTER, "Everything is hidden", FontId::proportional(14.), MUTED); }
            ui.add_space(6.);
            let cw = ((ui.available_width() - 16.) / 3.).floor();
            Grid::new("starters").spacing(vec2(8., 8.)).show(ui, |ui| for (i, (n, make)) in Crosshair::STARTERS.into_iter().enumerate() {
                let s = make(c.colour);
                if starter_card(ui, cw, n, &s, height, *c == s) { *c = s; }
                if i % 3 == 2 { ui.end_row(); }
            });
        });
        ui.add_space(2.);
        ui.horizontal(|ui| {
            if let Some(n) = swatches(ui, c.colour, &SWATCHES[..8]) { c.set_colour(n); }
            ui.add_space(6.);
            let id = Id::new("aim_hex");
            if !ui.memory(|m| m.has_focus(id)) { self.aim_hex = hex(c.colour); }
            if ui.add(TextEdit::singleline(&mut self.aim_hex).id(id).desired_width(76.).font(TextStyle::Monospace).margin(vec2(10., 7.))).changed() { if let Some(n) = parse_hex(&self.aim_hex) { c.set_colour(n); } }
        });
        if c.pip_opacity > 0. || c.dot_opacity > 0. { self.edge = c.outline_opacity(); }
        let edge = self.edge;
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 26.;
            ui.spacing_mut().item_spacing.y = 5.;
            ui.columns(2, |ui| {
                ui[0].heading("Lines");
                slide(&mut ui[0], "Length", &mut c.pip_height, 1..=40);
                slide(&mut ui[0], "Thickness", &mut c.pip_width, 1..=12);
                slide(&mut ui[0], "Gap", &mut c.pip_gap, -14..=30);
                if let Some(o) = slide_opacity(&mut ui[0], c.pip_opacity) { c.set_lines(o, edge); }
                ui[1].heading("Dot");
                slide(&mut ui[1], "Size", &mut c.dot_size, 1..=30);
                if let Some(o) = slide_opacity(&mut ui[1], c.dot_opacity) { c.set_dot(o, edge); }
                ui[1].heading("Outline");
                if let Some(o) = ui[1].push_id("edge", |ui| slide_opacity(ui, c.outline_opacity())).inner { c.set_outline(o); }
            });
        });
        ui.add_space(2.);
        ui.horizontal(|ui| {
            let mut spread = !c.pip_gap_static;
            if toggle(ui, &mut spread, "Spread when firing").changed() { c.pip_gap_static = !spread; }
            ui.add_space(10.);
            toggle(ui, &mut c.themed, "Keep heroes' special crosshairs");
        });
        ui.add_space(2.);
        let code = c.encode();
        ui.horizontal(|ui| {
            if ui.add(wide("Copy code", 17., INK, PAINT, vec2(210., 46.))).clicked() { ui.ctx().copy_text(code); self.say("Crosshair code copied. Now paste it in Deadlock.", TEXT); }
            if ui.add(wide("Paste a code", 15., TEXT, RAISED, vec2(128., 46.))).clicked() { ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste); self.pasting = 4; }
        });
        ui.label(RichText::new("In Deadlock: Settings, Game, Reticle, then “Paste & apply code”. The Apply button here doesn't change your crosshair.").small().color(MUTED));
    }
    /// Takes a code from the clipboard, whether from the button or Ctrl+V. The button's text arrives a few frames later, or never if there is none.
    fn paste(&mut self, ui: &Ui) {
        // Ctrl+V while typing in a box belongs to that box.
        if self.pasting == 0 && ui.ctx().wants_keyboard_input() { return; }
        let text = ui.input(|i| i.events.iter().find_map(|e| if let Event::Paste(t) = e { Some(t.clone()) } else { None }));
        let asked = self.pasting;
        self.pasting = asked.saturating_sub(1);
        if self.pasting > 0 { ui.ctx().request_repaint(); }
        if text.is_none() && asked != 1 { return; }
        self.pasting = 0;
        match Crosshair::decode(&text.unwrap_or_default()) { Ok(c) => { self.cfg.crosshair = c; self.say("Crosshair loaded from the code.", TEXT) } Err(e) => self.say(e, WARN) }
    }

    fn sound_tab(&mut self, ui: &mut Ui) {
        ui.heading("Gun volume");
        ui.horizontal(|ui| {
            let mut p = self.cfg.gun * 100.;
            if ui.add(Slider::new(&mut p, 0.0..=100.).step_by(1.).fixed_decimals(0).suffix("%")).changed() { self.cfg.gun = p / 100.; }
            ui.label(RichText::new(if p < 0.5 { "Silent" } else if p > 99.5 { "Unchanged" } else { "" }).color(MUTED));
        });
        ui.label(RichText::new("Firing sounds for every hero, yours and everyone else's. Reloads stay as they are.").small().color(MUTED));
        ui.add_space(12.);
        ui.heading("Hit sounds");
        ui.label(RichText::new("Use your own OGG, WAV or MP3. Sounds longer than 10 seconds are cut.").color(MUTED));
        let mut play = None;
        for (n, h) in [("Headshot", &mut self.cfg.head), ("Body shot", &mut self.cfg.body), ("Killing blow", &mut self.cfg.kill)] { if hit_row(ui, n, h) { play = Some(h.clone()); } }
        if let Some(h) = play { self.note = (String::new(), MUTED); self.spawn(move |send| send(Msg::Played(audio::render(&h).map(|s| audio::play(audio::wav(&s)))))); }
    }

    fn pack_tab(&mut self, ui: &mut Ui) {
        ui.heading("Your setup");
        let c = &self.cfg;
        let file = |h: &Hit| if h.path.is_empty() { "Game default".into() } else { format!("{} ({:.0}%{})", Path::new(&h.path.replace('\\', "/")).file_name().unwrap_or_default().to_string_lossy(), h.volume * 100., if h.pitch != 0. { format!(", {:+.0} st", h.pitch) } else { String::new() }) };
        let own = c.heroes.len();
        let rows = [
            ("Comp mode", c.comp.name().into()),
            ("Heroes", if !c.paints_heroes() { "Game default".into() } else if own + c.plain.len() == 0 { format!("{} for everyone", hex(c.colour)) } else { format!("{}, {own} with their own colour, {} reset", hex(c.colour), c.plain.len()) }),
            ("Map", if c.comp != Comp::Off { "Picked by comp mode".into() } else if c.map == MapTheme::Custom { hex(c.map_custom) } else { c.map.name().into() }),
            ("Sky", match c.sky { _ if c.comp != Comp::Off => "Picked by comp mode".into(), Sky::Game => "Game default".into(), Sky::PitchBlack => "Pitch black".into(), Sky::Custom => hex(c.sky_custom) }),
            ("Texture detail", format!("{}{}", c.detail.name(), if c.detail != Detail::Game && c.detail_heroes { ", heroes too" } else { "" })),
            ("Guns", if c.gun >= 0.995 { "Unchanged".into() } else if c.gun < 0.005 { "Silent".into() } else { format!("{:.0}%", c.gun * 100.) }),
            ("Headshot", file(&c.head)), ("Body shot", file(&c.body)), ("Killing blow", file(&c.kill)),
            ("Installed as", self.installed.as_ref().map_or("Not installed".into(), |p| p.file_name().unwrap_or_default().to_string_lossy().into_owned())),
        ];
        Grid::new("setup").num_columns(2).spacing(vec2(24., 7.)).show(ui, |ui| for (k, v) in rows { ui.label(RichText::new(k).color(MUTED)); ui.add(Label::new(v).truncate()); ui.end_row(); });
        ui.add_space(6.);
        let ready = self.game.is_some() && self.busy.is_none();
        ui.horizontal(|ui| {
            if ui.add_enabled(ready && !self.cfg.is_empty(), Button::new("Save pack as…")).clicked() { if let Some(p) = rfd::FileDialog::new().set_file_name("pak01_dir.vpk").add_filter("Valve pack", &["vpk"]).save_file() { self.make(Some(p)); } }
            if ui.add_enabled(ready && self.installed.is_some(), Button::new("Remove pack")).clicked() { self.remove(); }
        });
        ui.add_space(12.);
        ui.heading("Other mods");
        if self.installed.is_none() { ui.label(RichText::new("Checked after you apply.").color(MUTED)); }
        else if self.conflicts.is_empty() { ui.label("No other pack changes the same files."); }
        else {
            let mine = self.installed.as_ref().and_then(|p| p.file_name()?.to_str()?.get(3..5)?.parse::<u32>().ok()).unwrap_or(0);
            for (n, c) in &self.conflicts { ui.label(RichText::new(format!("pak{n:02}_dir.vpk also changes {c} of these files. {}", if *n < mine { "Its version wins, because its number is lower. Turn that mod off to see Aimlock's." } else { "Aimlock's version wins, because its number is lower." })).color(WARN)); }
        }
        ui.add_space(12.);
        ui.heading("Deadlock folder");
        ui.add(Label::new(self.game.as_ref().map_or("Not found".into(), |g| g.join("addons").display().to_string())).truncate());
        ui.horizontal(|ui| {
            if ui.add_enabled(self.busy.is_none(), Button::new("Choose folder…")).clicked() { if let Some(p) = rfd::FileDialog::new().pick_folder() { match steam::game_from(&p) { Some(g) => self.open_game(g), None => self.say("That folder isn't Deadlock. Pick the Deadlock folder inside steamapps\\common.", WARN) } } }
            if ui.add_enabled(self.busy.is_none(), Button::new("Find automatically")).clicked() { match steam::detect() { Some(g) => self.open_game(g), None => self.say("Deadlock wasn't found in your Steam libraries.", WARN) } }
            if ui.add_enabled(self.game.is_some(), Button::new("Open addons")).clicked() { if let Some(g) = &self.game { steam::launch(&g.join("addons").to_string_lossy()); } }
        });
    }

    fn stage(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        let k = 1. - (-14. * ui.input(|i| i.stable_dt).min(0.05)).exp();
        let hero = if self.cfg.paints_heroes() && !(self.tab == Tab::Heroes && self.plain()) { self.colour() } else { PLAIN };
        if self.look.ease(self.cfg.map_colour(), self.cfg.sky_colour(), self.cfg.comp, hero, k) { ui.ctx().request_repaint(); }
        let p = ui.painter_at(r);
        let chest = scene::stage(&p, r, &self.look, 156.);
        let (height, unit) = screen(ui);
        if self.tab == Tab::Aim || self.cfg.crosshair != Crosshair::default() { scene::crosshair(&p, chest.round(), &self.cfg.crosshair, height, unit); }
        // Darkened top and bottom keep the text readable over any map or sky colour.
        scene::gradient(&p, r.with_max_y(r.top() + 130.), &[(0., INK.gamma_multiply(0.92)), (0.55, INK.gamma_multiply(0.7)), (1., Color32::TRANSPARENT)]);
        scene::gradient(&p, r.with_min_y(r.bottom() - 200.), &[(0., Color32::TRANSPARENT), (0.45, INK.gamma_multiply(0.9)), (0.7, INK), (1., INK)]);
        droplet(&p, r.min + vec2(37., 38.), 32., PAINT, true);
        p.text(r.min + vec2(60., 38.), Align2::LEFT_CENTER, "Aimlock", FontId::new(31., head()), TEXT);
        p.text(r.min + vec2(23., 70.), Align2::LEFT_CENTER, "Sketch of your colours, not a game screenshot", FontId::proportional(13.), MUTED);
        ui.allocate_new_ui(UiBuilder::new().max_rect(r.shrink(22.)).layout(Layout::bottom_up(Align::Min)), |ui| {
            let ready = self.game.is_some() && self.busy.is_none();
            let w = ui.available_width() - 8.;
            let same = self.applied.as_ref().is_some_and(|a| a.same_pack(&self.cfg)) && self.installed.is_some();
            let label = if same { "Applied" } else if self.installed.is_some() { "Apply changes" } else { "Apply" };
            let on = ready && !same && !self.cfg.is_empty();
            // A bottom-up layout reserves this height for the row, so taller buttons would run off the window.
            ui.spacing_mut().interact_size.y = 52.;
            ui.horizontal(|ui| {
                if ui.add_enabled(on, wide(label, 19., INK, PAINT, vec2(w * 0.6, 52.))).clicked() { self.make(None); }
                if ui.add_enabled(self.game.is_some(), wide("Start Deadlock", 15., TEXT, RAISED, vec2(w * 0.4, 52.))).clicked() { steam::launch("steam://rungameid/1422450"); }
            });
            ui.add_space(4.);
            if let Some((f, s)) = &self.busy { ui.add(ProgressBar::new(*f).desired_height(6.).fill(PAINT)); ui.label(RichText::new(s).color(MUTED)); }
            else { ui.add(Label::new(RichText::new(&self.note.0).color(self.note.1)).wrap()); }
        });
    }
}

/// The monitor's height in pixels, and how many points 1/1080 of it takes, so the crosshair on the sketch is as large as in the game.
fn screen(ui: &Ui) -> (f32, f32) {
    let h = ui.input(|i| i.viewport().monitor_size).map_or(1080., |s| s.y);
    ((h * ui.ctx().pixels_per_point()).round(), h / 1080.)
}
/// One labelled slider. Pasted values outside the range stay until they're moved.
fn slide_row(ui: &mut Ui, n: &str, s: Slider) -> bool {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(68., 26.), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, n, FontId::proportional(15.), MUTED);
        ui.spacing_mut().button_padding = vec2(5., 3.);
        ui.spacing_mut().slider_width = (ui.available_width() - 62.).max(60.);
        ui.add(s.clamping(SliderClamping::Edits)).changed()
    }).inner
}
fn slide(ui: &mut Ui, n: &str, v: &mut i32, range: std::ops::RangeInclusive<i32>) { slide_row(ui, n, Slider::new(v, range)); }
fn slide_opacity(ui: &mut Ui, o: f32) -> Option<f32> {
    let mut p = o * 100.;
    slide_row(ui, "Opacity", Slider::new(&mut p, 0.0..=100.).step_by(1.).fixed_decimals(0).suffix("%")).then_some(p / 100.)
}
fn starter_card(ui: &mut Ui, w: f32, n: &str, c: &Crosshair, height: f32, on: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(w, 85.), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 8., if s.hovered() { RAISED } else { CHIP });
    if on || s.has_focus() { p.rect_stroke(r, 8., Stroke::new(2.0_f32, if on { PAINT } else { TEXT }), StrokeKind::Inside); }
    scene::crosshair(&p, pos2(r.center().x, r.top() + 32.).round(), c, height, 1.);
    p.text(pos2(r.center().x, r.bottom() - 14.), Align2::CENTER_CENTER, n, FontId::proportional(13.), if on { TEXT } else { MUTED });
    s.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, n));
    s.clicked()
}

/// Large button with centred text whatever the surrounding layout. The main one is two-tone like the logo.
fn wide(t: &str, size: f32, c: Color32, fill: Color32, dim: Vec2) -> impl Widget + '_ {
    move |ui: &mut Ui| {
        let (r, s) = ui.allocate_exact_size(dim, Sense::click());
        let on = ui.is_enabled();
        let fill = if !on { RAISED } else if s.is_pointer_button_down_on() { shade(fill, 0.85) } else if s.hovered() { shade(fill, 1.15) } else { fill };
        ui.painter().rect_filled(r, 9., fill);
        if on && c == INK { ui.painter().rect_filled(r.with_min_x(r.center().x), CornerRadius { ne: 9, se: 9, ..CornerRadius::ZERO }, shade(fill, 0.89)); }
        if s.has_focus() { ui.painter().rect_stroke(r, 9., Stroke::new(2.0_f32, TEXT), StrokeKind::Inside); }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, t, FontId::new(size, bold()), if on { c } else { MUTED });
        s.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, t));
        s
    }
}
/// The logo's paint drop, lit from the left. Hollow means the colour is shared.
fn droplet(p: &Painter, c: Pos2, h: f32, col: Color32, solid: bool) {
    let r = h * 0.31;
    let (tip, mid) = (c - vec2(0., h * 0.5), c + vec2(0., h * 0.5 - r));
    let arc = |side: f32| (0..=10).map(move |i| { let a = 0.466 - i as f32 / 10. * (0.466 + std::f32::consts::FRAC_PI_2); mid + r * vec2(side * a.cos(), -a.sin()) });
    let all: Vec<Pos2> = std::iter::once(tip).chain(arc(1.)).chain(arc(-1.).rev().skip(1)).collect();
    if !solid { p.add(Shape::closed_line(all, Stroke::new(1.6_f32, col))); return; }
    p.add(Shape::convex_polygon(all, col, Stroke::NONE));
    p.add(Shape::convex_polygon(std::iter::once(tip).chain(arc(1.)).collect(), shade(col, 0.72), Stroke::NONE));
}
fn tab_button(ui: &mut Ui, n: &str, on: bool) -> bool {
    let g = ui.painter().layout_no_wrap(n.into(), FontId::new(16., bold()), Color32::PLACEHOLDER);
    let (r, s) = ui.allocate_exact_size(g.size() + vec2(20., 14.), Sense::click());
    if on || s.hovered() { ui.painter().rect_filled(r, 7., if on { TEXT } else { RAISED }); }
    if s.has_focus() { ui.painter().rect_stroke(r, 7., Stroke::new(2.0_f32, PAINT), StrokeKind::Inside); }
    ui.painter().galley(r.min + vec2(10., 7.), g, if on { INK } else if s.hovered() { TEXT } else { MUTED });
    s.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, n));
    s.clicked()
}
fn toggle(ui: &mut Ui, on: &mut bool, n: &str) -> Response {
    let g = ui.painter().layout_no_wrap(n.into(), FontId::proportional(14.), TEXT);
    let (r, mut s) = ui.allocate_exact_size(vec2(44. + g.size().x, 28.), Sense::click());
    if s.clicked() { *on = !*on; s.mark_changed(); }
    let t = ui.ctx().animate_bool(s.id, *on);
    let b = Rect::from_center_size(r.left_center() + vec2(18., 0.), vec2(36., 20.));
    ui.painter().rect_filled(b, 10., RAISED.lerp_to_gamma(PAINT, t));
    if s.hovered() || s.has_focus() { ui.painter().rect_stroke(b, 10., Stroke::new(1.5_f32, TEXT), StrokeKind::Outside); }
    ui.painter().circle_filled(pos2(b.left() + 10. + 16. * t, b.center().y), 7., MUTED.lerp_to_gamma(INK, t));
    ui.painter().galley(r.left_center() + vec2(44., -g.size().y * 0.5), g, TEXT);
    let v = *on;
    s.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, v, n));
    s
}
/// What's left beside two rows of eight swatches.
fn picker_width(ui: &Ui) -> f32 { (ui.available_width() - 302.).clamp(170., 300.) }
fn paint_box(ui: &mut Ui, c: &mut Rgb, hue: &mut f32) {
    ui.add_space(4.);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| { ui.set_width(picker_width(ui)); if let Some(n) = picker(ui, *c, hue) { *c = n; } });
        ui.add_space(14.);
        ui.vertical(|ui| { if let Some(n) = swatches(ui, *c, &SWATCHES) { *c = n; } ui.add_space(4.); ui.label(RichText::new(hex(*c)).monospace().color(MUTED)); });
    });
}
/// Saturation/brightness field with a hue strip. `hue` is remembered so greys and black don't lose it.
fn picker(ui: &mut Ui, c: Rgb, hue: &mut f32) -> Option<Rgb> {
    let mut h = ecolor::Hsva::from_srgb(c);
    if h.s > 0.01 && h.v > 0.01 { *hue = h.h; } else { h.h = *hue; }
    let col = |h: f32, s: f32, v: f32| { let x = ecolor::Hsva::new(h, s, v, 1.).to_srgb(); Color32::from_rgb(x[0], x[1], x[2]) };
    let w = ui.available_width();
    let (r, f) = ui.allocate_exact_size(vec2(w, 146.), Sense::click_and_drag());
    let (b, g) = ui.allocate_exact_size(vec2(w, 18.), Sense::click_and_drag());
    let mut old = h;
    if let Some(p) = f.interact_pointer_pos() { old.s = ((p.x - r.left()) / r.width()).clamp(0., 1.); old.v = 1. - ((p.y - r.top()) / r.height()).clamp(0., 1.); }
    if let Some(p) = g.interact_pointer_pos() { old.h = ((p.x - b.left()) / b.width()).clamp(0., 0.999); *hue = old.h; }
    let changed = old != h;
    h = old;
    let mesh = |r: Rect, nx: u32, ny: u32, f: &dyn Fn(f32, f32) -> Color32| {
        let mut m = Mesh::default();
        for y in 0..=ny { for x in 0..=nx { let (u, v) = (x as f32 / nx as f32, y as f32 / ny as f32); m.colored_vertex(r.min + vec2(u * r.width(), v * r.height()), f(u, v)); } }
        for y in 0..ny { for x in 0..nx { let i = y * (nx + 1) + x; m.add_triangle(i, i + 1, i + nx + 1); m.add_triangle(i + 1, i + nx + 1, i + nx + 2); } }
        Shape::mesh(m)
    };
    ui.painter().add(mesh(r, 20, 20, &|u, v| col(h.h, u, 1. - v)));
    ui.painter().add(mesh(b, 36, 1, &|u, _| col(u.min(0.999), 1., 1.)));
    for q in [r, b] { round_off(ui, q, 7.); }
    let p = pos2(r.left() + h.s * r.width(), r.bottom() - h.v * r.height()).clamp(r.min + vec2(7., 7.), r.max - vec2(7., 7.));
    ui.painter().circle(p, 7., col(h.h, h.s, h.v), Stroke::new(2.0_f32, if h.v > 0.6 && h.s < 0.6 { INK } else { TEXT }));
    let x = (b.left() + h.h * b.width()).clamp(b.left() + 3., b.right() - 3.);
    ui.painter().rect(Rect::from_center_size(pos2(x, b.center().y), vec2(6., 24.)), 2., col(h.h, 1., 1.), Stroke::new(2.0_f32, TEXT), StrokeKind::Outside);
    changed.then(|| { let c = h.to_srgb(); [c[0], c[1], c[2]] })
}
/// Meshes have square corners, so cover them with the panel colour.
fn round_off(ui: &Ui, r: Rect, radius: f32) { ui.painter().rect_stroke(r, radius, Stroke::new(radius * 0.5, PANEL), StrokeKind::Outside); }
fn swatches(ui: &mut Ui, now: Rgb, all: &[Rgb]) -> Option<Rgb> {
    let mut pick = None;
    Grid::new("sw").spacing(vec2(8., 8.)).min_col_width(27.).min_row_height(27.).show(ui, |ui| for (i, c) in all.iter().enumerate() {
        let (r, s) = ui.allocate_exact_size(vec2(27., 27.), Sense::click());
        ui.painter().rect_filled(r, 7., c32(*c));
        ui.painter().rect_filled(r.with_min_x(r.center().x), CornerRadius { ne: 7, se: 7, ..CornerRadius::ZERO }, shade(c32(*c), 0.72));
        if now == *c { ui.painter().rect_stroke(r.expand(2.), 9., Stroke::new(2.0_f32, TEXT), StrokeKind::Outside); }
        else { ui.painter().rect_stroke(r, 7., Stroke::new(1.0_f32, if s.hovered() || s.has_focus() { TEXT } else { LINE }), StrokeKind::Inside); }
        if s.on_hover_text(hex(*c)).clicked() { pick = Some(*c); }
        if i % 8 == 7 { ui.end_row(); }
    });
    pick
}
fn hero_chip(ui: &mut Ui, w: f32, name: &str, c: Rgb, own: bool, on: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(w, 36.), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 7., if on { shade(RAISED, 1.3) } else if s.hovered() { RAISED } else { CHIP });
    if on || s.has_focus() { p.rect_stroke(r, 7., Stroke::new(2.0_f32, if on { PAINT } else { TEXT }), StrokeKind::Inside); }
    droplet(&p, r.left_center() + vec2(19., 0.), 18., c32(c), own);
    p.text(r.left_center() + vec2(37., 0.), Align2::LEFT_CENTER, name, FontId::new(14., if on { bold() } else { FontFamily::Proportional }), if own || on { TEXT } else { MUTED });
    s.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, name));
    s.clicked()
}
fn theme_card(ui: &mut Ui, w: f32, n: &str, look: &Look, hero: bool, on: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(w, 112.), Sense::click());
    let mut pic = r; pic.set_bottom(r.bottom() - 28.);
    scene::card(&ui.painter_at(pic), pic, look, hero);
    round_off(ui, pic, 8.);
    ui.painter().text(pos2(r.left() + 2., r.bottom() - 13.), Align2::LEFT_CENTER, n, FontId::new(14., if on { bold() } else { FontFamily::Proportional }), if on { TEXT } else { MUTED });
    ui.painter().rect_stroke(pic, 8., if on { Stroke::new(2.5_f32, PAINT) } else { Stroke::new(1.0_f32, if s.hovered() || s.has_focus() { TEXT } else { LINE }) }, StrokeKind::Inside);
    s.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, n));
    s.clicked()
}
fn detail_card(ui: &mut Ui, w: f32, d: Detail, on: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(w, 84.), Sense::click());
    let mut pic = r; pic.set_bottom(r.bottom() - 28.);
    scene::bricks(&ui.painter_at(pic), pic, match d { Detail::Game => 1., Detail::Light => 2., Detail::Medium => 4., Detail::Potato => 8., Detail::Flat => 64. });
    round_off(ui, pic, 8.);
    ui.painter().text(pos2(r.left() + 2., r.bottom() - 13.), Align2::LEFT_CENTER, d.name(), FontId::new(14., if on { bold() } else { FontFamily::Proportional }), if on { TEXT } else { MUTED });
    ui.painter().rect_stroke(pic, 8., if on { Stroke::new(2.5_f32, PAINT) } else { Stroke::new(1.0_f32, if s.hovered() || s.has_focus() { TEXT } else { LINE }) }, StrokeKind::Inside);
    s.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, d.name()));
    s.clicked()
}

fn hit_row(ui: &mut Ui, n: &str, h: &mut Hit) -> bool {
    let mut play = false;
    Frame::new().fill(CHIP).corner_radius(9.).inner_margin(12.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.push_id(n, |ui| {
            let has = !h.path.is_empty();
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(96., 32.), Sense::hover());
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, n, FontId::new(15., bold()), TEXT);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(has, Button::new("Clear")).clicked() { h.path.clear(); }
                    if ui.add_enabled(has, Button::new("Play")).clicked() { play = true; }
                    if ui.button("Choose…").clicked() { if let Some(p) = rfd::FileDialog::new().add_filter("Sounds", &["ogg", "wav", "mp3"]).pick_file() { h.path = p.to_string_lossy().into_owned(); } }
                    let f = if has { Path::new(&h.path.replace('\\', "/")).file_name().unwrap_or_default().to_string_lossy().into_owned() } else { "Game default".into() };
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(RichText::new(f).color(if has { TEXT } else { MUTED })).truncate()));
                });
            });
            if has { ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = ((ui.available_width() - 250.) * 0.5).clamp(80., 200.);
                ui.label(RichText::new("Volume").color(MUTED));
                let mut v = h.volume * 100.;
                if ui.add(Slider::new(&mut v, 0.0..=200.).step_by(1.).fixed_decimals(0).suffix("%")).changed() { h.volume = v / 100.; }
                ui.label(RichText::new("Pitch").color(MUTED));
                ui.add(Slider::new(&mut h.pitch, -12.0..=12.).step_by(1.).fixed_decimals(0).suffix(" st"));
            });
            toggle(ui, &mut h.trim, "Trim silence").on_hover_text("Cuts quiet time at the start so the sound plays right on the hit"); }
        });
    });
    play
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.pump();
        let w = (ctx.screen_rect().width() * 0.435).clamp(400., 640.).round();
        SidePanel::left("stage").exact_width(w).resizable(false).show_separator_line(false).frame(Frame::new().fill(INK)).show(ctx, |ui| self.stage(ui));
        CentralPanel::default().frame(Frame::new().fill(PANEL).inner_margin(Margin { left: 24, right: 22, top: 18, bottom: 16 })).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for (t, n) in [(Tab::Heroes, "Heroes"), (Tab::World, "Map & sky"), (Tab::Aim, "Crosshair"), (Tab::Sound, "Sound"), (Tab::Pack, "Pack")] { if tab_button(ui, n, self.tab == t) { self.tab = t; } }
            });
            ui.add_space(12.);
            if self.tab == Tab::Heroes { self.heroes_tab(ui); } else { ScrollArea::vertical().id_salt(self.tab as u8).auto_shrink(false).show(ui, |ui| match self.tab { Tab::World => self.world_tab(ui), Tab::Aim => self.aim_tab(ui), Tab::Sound => self.sound_tab(ui), _ => self.pack_tab(ui) }); }
        });
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) { if self.dirty_at.is_some() || self.cfg != self.saved { self.store(); } }
}

fn main() {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.png"))).unwrap_or_default();
    let o = eframe::NativeOptions { viewport: ViewportBuilder::default().with_title("Aimlock").with_inner_size([1040., 720.]).with_min_inner_size([940., 640.]).with_icon(icon), ..Default::default() };
    if let Err(e) = eframe::run_native("Aimlock", o, Box::new(|cc| Ok(Box::new(App::new(cc))))) {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Aimlock couldn't start").set_description(format!("{e}\n\nUpdating your graphics driver usually fixes this.")).show();
    }
}
