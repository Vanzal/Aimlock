#![windows_subsystem = "windows"]
use aimlock::{audio::{self, Hit}, pack::{Config, Game, Hero, MapTheme, Sky}, steam, tex::Rgb, vpk};
use eframe::egui::*;
use std::{path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};

const INK: Color32 = Color32::from_rgb(24, 22, 28);
const PANEL: Color32 = Color32::from_rgb(34, 31, 39);
const RAISED: Color32 = Color32::from_rgb(48, 44, 55);
const LINE: Color32 = Color32::from_rgb(66, 61, 75);
const TEXT: Color32 = Color32::from_rgb(244, 236, 222);
const MUTED: Color32 = Color32::from_rgb(172, 164, 176);
const PAINT: Color32 = Color32::from_rgb(255, 92, 56);
const WARN: Color32 = Color32::from_rgb(255, 190, 92);
const SWATCHES: [Rgb; 16] = [[0, 255, 0], [255, 0, 0], [0, 140, 255], [255, 255, 0], [255, 0, 255], [0, 255, 255], [255, 128, 0], [255, 255, 255], [128, 255, 0], [255, 0, 110], [120, 60, 255], [0, 255, 150], [255, 200, 120], [160, 160, 170], [90, 20, 30], [15, 15, 18]];

#[derive(Clone, Copy, PartialEq)]
enum Tab { Heroes, World, Sound, Pack }
#[derive(Clone, PartialEq)]
enum Slot { All, One(String) }

enum Msg {
    Progress(f32, String),
    Loaded(PathBuf, Result<Vec<Hero>, String>),
    Applied(Box<Config>, Result<String, String>),
    Saved(Result<String, String>),
    Played(Result<(), String>),
    Checked(Option<PathBuf>, Vec<(u32, usize)>),
}

struct App {
    cfg: Config, applied: Option<Config>, saved: Config, dirty_at: Option<Instant>,
    tab: Tab, slot: Slot, hue: f32, hex: String, preset: String,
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
        s.text_styles = [(TextStyle::Body, FontId::proportional(15.)), (TextStyle::Button, FontId::new(15., bold())), (TextStyle::Small, FontId::proportional(13.)), (TextStyle::Heading, FontId::new(24., head())), (TextStyle::Monospace, FontId::monospace(14.))].into();
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 32.;
        s.spacing.slider_width = 220.;
        let v = &mut s.visuals;
        v.panel_fill = INK; v.window_fill = PANEL; v.extreme_bg_color = Color32::from_rgb(17, 15, 20);
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = PAINT.gamma_multiply(0.55); v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.hyperlink_color = PAINT;
        let r = CornerRadius::same(5);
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
        let mut a = App { hex: hex(cfg.colour), saved: cfg.clone(), cfg, applied: None, dirty_at: None, tab: Tab::Heroes, slot: Slot::All, hue: 0., preset: String::new(), game: None, heroes: vec![], installed: None, conflicts: vec![], busy: None, note: (String::new(), MUTED), tx, rx, ctx: cc.egui_ctx.clone() };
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
                let files = Game::open(&g)?.build(&c, &g, &|f, s| { let _ = tx.lock().unwrap().send(Msg::Progress(f, s.into())); ctx.request_repaint(); })?;
                let _ = tx.lock().unwrap().send(Msg::Progress(0.97, "Writing the pack".into()));
                let p = match &save_as { Some(p) => p.clone(), None => { std::fs::create_dir_all(g.join("addons")).map_err(|e| format!("Can't create the addons folder: {e}"))?; steam::target(&g)? } };
                vpk::write(&p, &files)?;
                Ok(p)
            };
            let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if save_as.is_some() { send(Msg::Saved(go().map(|p| format!("Saved {}.", name(&p))))); return; }
            let r = steam::ensure_gameinfo(&g).and_then(|fixed| go().map(|p| format!("Applied as {}. {}Restart Deadlock if it's open.", name(&p), if fixed { "Addon loading is now switched on in gameinfo.gi. " } else { "" })));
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
            Msg::Applied(c, r) => { self.busy = None; match r { Ok(s) => { self.applied = Some(*c); self.say(s, TEXT) } Err(e) => self.say(e, WARN) } self.check(); }
            Msg::Saved(r) => { self.busy = None; match r { Ok(s) => self.say(s, TEXT), Err(e) => self.say(e, WARN) } }
            Msg::Played(r) => if let Err(e) = r { self.say(e, WARN) },
            Msg::Checked(i, c) => { self.installed = i; self.conflicts = c; }
        } }
        if self.cfg != self.saved { self.saved = self.cfg.clone(); self.dirty_at = Some(Instant::now()); }
        if self.dirty_at.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) { self.store(); } else if self.dirty_at.is_some() { self.ctx.request_repaint_after(Duration::from_millis(650)); }
    }
    fn store(&mut self) {
        self.dirty_at = None;
        let p = config_file();
        let r = std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, serde_json::to_string_pretty(&self.cfg).unwrap()));
        if let Err(e) = r { self.say(format!("Couldn't save your settings: {e}"), WARN); }
    }

    fn colour(&self) -> Rgb { match &self.slot { Slot::All => self.cfg.colour, Slot::One(h) => *self.cfg.heroes.get(h).unwrap_or(&self.cfg.colour) } }
    fn set_colour(&mut self, c: Rgb) { self.hex = hex(c); self.cfg.recolour = true; match &self.slot { Slot::All => self.cfg.colour = c, Slot::One(h) => { self.cfg.heroes.insert(h.clone(), c); } } }
    fn select(&mut self, s: Slot) { self.slot = s; self.hex = hex(self.colour()); }

    fn heroes_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| { ui.heading("Heroes"); ui.with_layout(Layout::right_to_left(Align::Center), |ui| { ui.checkbox(&mut self.cfg.recolour, "Recolour heroes"); }); });
        ui.add_enabled_ui(self.cfg.recolour, |ui| {
            let who = match &self.slot { Slot::All => "all heroes".to_string(), Slot::One(i) => self.heroes.iter().find(|h| &h.id == i).map_or(i.clone(), |h| h.name.clone()) };
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(236.);
                    ui.label(RichText::new(format!("Colour for {who}")).color(MUTED));
                    let c = self.colour();
                    if let Some(c) = picker(ui, c, &mut self.hue) { self.set_colour(c); }
                });
                ui.add_space(12.);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add(TextEdit::singleline(&mut self.hex).desired_width(92.).font(TextStyle::Monospace).margin(vec2(8., 7.)));
                        if r.changed() { if let Some(c) = parse_hex(&self.hex) { let t = self.hex.clone(); self.set_colour(c); self.hex = t; } }
                        if r.lost_focus() { self.hex = hex(self.colour()); }
                        if ui.button("Random").clicked() { self.set_colour(random_colour()); }
                    });
                    Grid::new("sw").spacing(vec2(6., 6.)).show(ui, |ui| for (i, c) in SWATCHES.iter().enumerate() { if swatch(ui, *c, self.colour() == *c, &hex(*c)).clicked() { self.set_colour(*c); } if i % 8 == 7 { ui.end_row(); } });
                    ui.add_space(4.);
                    ui.label(RichText::new("Your saved colours").color(MUTED));
                    let mut del = None;
                    ScrollArea::vertical().id_salt("pre").max_height(76.).show(ui, |ui| ui.horizontal_wrapped(|ui| {
                        if self.cfg.presets.is_empty() { ui.label(RichText::new("None yet. Name the current colour below to keep it.").small().color(MUTED)); }
                        for (i, (n, c)) in self.cfg.presets.clone().into_iter().enumerate() {
                            let r = ui.add(Button::new(format!("     {n}"))).on_hover_text("Click to use, right-click to delete");
                            ui.painter().circle(r.rect.left_center() + vec2(16., 0.), 6., c32(c), Stroke::new(1.0_f32, LINE));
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
            ui.add_space(6.);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pick a hero to give it its own colour").color(MUTED));
                let clear = !self.cfg.heroes.is_empty();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(clear, Button::new("Reset all").small()).clicked() { self.cfg.heroes.clear(); self.select(Slot::All); }
                    if let Slot::One(h) = self.slot.clone() { if ui.add_enabled(self.cfg.heroes.contains_key(&h), Button::new(format!("Reset {who}")).small()).clicked() { self.cfg.heroes.remove(&h); self.hex = hex(self.colour()); } }
                });
            });
            let w = ui.available_width();
            let cols = (w / 150.).floor().max(2.) as usize;
            let cw = (w - 8. * (cols - 1) as f32 - 10.) / cols as f32;
            let mut pick = None;
            ScrollArea::vertical().id_salt("heroes").auto_shrink(false).show(ui, |ui| Grid::new("hg").spacing(vec2(8., 6.)).show(ui, |ui| {
                if hero_chip(ui, cw, "All heroes", self.cfg.colour, true, self.slot == Slot::All) { pick = Some(Slot::All); }
                for (i, h) in self.heroes.iter().enumerate() {
                    if (i + 1) % cols == 0 { ui.end_row(); }
                    let own = self.cfg.heroes.get(&h.id);
                    if hero_chip(ui, cw, &h.name, *own.unwrap_or(&self.cfg.colour), own.is_some(), self.slot == Slot::One(h.id.clone())) { pick = Some(Slot::One(h.id.clone())); }
                }
            }));
            if let Some(s) = pick { self.select(s); }
        });
    }

    fn world_tab(&mut self, ui: &mut Ui) {
        ui.heading("Map");
        ui.label(RichText::new("Replaces walls, floors and props with one smooth colour and hides decals.").color(MUTED));
        let w = ((ui.available_width() - 24.) / 4.).floor();
        ui.horizontal_wrapped(|ui| for t in MapTheme::ALL { if theme_card(ui, w, t.name(), t.colour(self.cfg.map_custom), self.cfg.sky_colour(), self.cfg.map == t) { self.cfg.map = t; } });
        if self.cfg.map == MapTheme::Custom { picker_row(ui, "Map colour", &mut self.cfg.map_custom); }
        ui.add_space(14.);
        ui.heading("Sky");
        ui.label(RichText::new("One flat colour. Clouds and distant scenery take the sky colour or disappear.").color(MUTED));
        ui.horizontal(|ui| for (s, n) in [(Sky::Game, "Game default"), (Sky::PitchBlack, "Pitch black"), (Sky::Custom, "Custom")] { if choice(ui, n, self.cfg.sky == s) { self.cfg.sky = s; } });
        if self.cfg.sky == Sky::Custom { picker_row(ui, "Sky colour", &mut self.cfg.sky_custom); }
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
            ("Heroes", if !c.recolour { "Game default".into() } else if own == 0 { format!("{} for everyone", hex(c.colour)) } else { format!("{}, {own} with their own colour", hex(c.colour)) }),
            ("Map", if c.map == MapTheme::Custom { hex(c.map_custom) } else { c.map.name().into() }),
            ("Sky", match c.sky { Sky::Game => "Game default".into(), Sky::PitchBlack => "Pitch black".into(), Sky::Custom => hex(c.sky_custom) }),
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
            for (n, c) in &self.conflicts { ui.label(RichText::new(format!("pak{n:02}_dir.vpk also changes {c} of these files. {}", if *n < mine { "Its version should win, because its number is lower." } else { "Aimlock's version should win, because its number is lower." })).color(WARN)); }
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
        ui.label(RichText::new("Aimlock").font(FontId::new(30., head())));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 330.), Sense::hover());
        let hero = if self.cfg.recolour { c32(self.colour()) } else { Color32::from_rgb(142, 112, 92) };
        scene(&ui.painter_at(r), r, self.cfg.map.colour(self.cfg.map_custom).map(c32), self.cfg.sky_colour().map(c32), Some(hero));
        ui.painter().rect_stroke(r, 6., Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
        ui.label(RichText::new("Sketch of your colours, not a game screenshot").small().color(MUTED));
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let ready = self.game.is_some() && self.busy.is_none();
            let w = ui.available_width();
            if ui.add_enabled(self.game.is_some(), wide("Start Deadlock", 15., TEXT, RAISED, vec2(w, 38.))).clicked() { steam::launch("steam://rungameid/1422450"); }
            let same = self.applied.as_ref() == Some(&self.cfg) && self.installed.is_some();
            let label = if same { "Applied" } else if self.installed.is_some() { "Apply changes" } else { "Apply" };
            let on = ready && !same && !self.cfg.is_empty();
            if ui.add_enabled(on, wide(label, 18., INK, PAINT, vec2(w, 48.))).clicked() { self.make(None); }
            if let Some((f, s)) = &self.busy { ui.add(ProgressBar::new(*f).desired_height(6.).fill(PAINT)); ui.label(RichText::new(s).color(MUTED)); }
            else { ui.add(Label::new(RichText::new(&self.note.0).color(self.note.1)).wrap()); }
        });
    }
}

/// Full-width button with centred text whatever the surrounding layout.
fn wide(t: &str, size: f32, c: Color32, fill: Color32, dim: Vec2) -> impl Widget + '_ {
    move |ui: &mut Ui| {
        let (r, s) = ui.allocate_exact_size(dim, Sense::click());
        let on = ui.is_enabled();
        ui.painter().rect_filled(r, 6., if !on { RAISED } else if s.is_pointer_button_down_on() { shade(fill, 0.85) } else if s.hovered() { shade(fill, 1.15) } else { fill });
        if s.has_focus() { ui.painter().rect_stroke(r, 6., Stroke::new(2.0_f32, TEXT), StrokeKind::Inside); }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, t, FontId::new(size, bold()), if on { c } else { MUTED });
        s.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, t));
        s
    }
}
/// Saturation/brightness field with a hue strip. `hue` is remembered so greys and black don't lose it.
fn picker(ui: &mut Ui, c: Rgb, hue: &mut f32) -> Option<Rgb> {
    let mut h = ecolor::Hsva::from_srgb(c);
    if h.s > 0.01 && h.v > 0.01 { *hue = h.h; } else { h.h = *hue; }
    let col = |h: f32, s: f32, v: f32| { let x = ecolor::Hsva::new(h, s, v, 1.).to_srgb(); Color32::from_rgb(x[0], x[1], x[2]) };
    let w = ui.available_width();
    let (r, f) = ui.allocate_exact_size(vec2(w, 132.), Sense::click_and_drag());
    let (b, g) = ui.allocate_exact_size(vec2(w, 20.), Sense::click_and_drag());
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
    let p = pos2(r.left() + h.s * r.width(), r.bottom() - h.v * r.height()).clamp(r.min + vec2(7., 7.), r.max - vec2(7., 7.));
    ui.painter().circle(p, 7., col(h.h, h.s, h.v), Stroke::new(2.0_f32, if h.v > 0.6 && h.s < 0.6 { INK } else { TEXT }));
    let x = (b.left() + h.h * b.width()).clamp(b.left() + 3., b.right() - 3.);
    ui.painter().rect(Rect::from_center_size(pos2(x, b.center().y), vec2(6., 24.)), 2., col(h.h, 1., 1.), Stroke::new(2.0_f32, TEXT), StrokeKind::Outside);
    changed.then(|| { let c = h.to_srgb(); [c[0], c[1], c[2]] })
}
fn swatch(ui: &mut Ui, c: Rgb, on: bool, tip: &str) -> Response {
    let (r, s) = ui.allocate_exact_size(vec2(30., 30.), Sense::click());
    ui.painter().rect_filled(r, 4., c32(c));
    ui.painter().rect_stroke(r, 4., if on { Stroke::new(2.5_f32, TEXT) } else { Stroke::new(1.0_f32, if s.hovered() || s.has_focus() { TEXT } else { LINE }) }, StrokeKind::Inside);
    s.on_hover_text(tip)
}
fn hero_chip(ui: &mut Ui, w: f32, name: &str, c: Rgb, own: bool, on: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(w, 34.), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 5., if on { shade(RAISED, 1.35) } else if s.hovered() { RAISED } else { PANEL });
    if on || s.has_focus() { p.rect_stroke(r, 5., Stroke::new(1.5_f32, if on { PAINT } else { TEXT }), StrokeKind::Inside); }
    let d = r.left_center() + vec2(17., 0.);
    if own { p.circle_filled(d, 7.5, c32(c)); p.circle_stroke(d, 7.5, Stroke::new(1.0_f32, LINE)); } else { p.circle_stroke(d, 6.5, Stroke::new(2.0_f32, c32(c))); }
    p.text(r.left_center() + vec2(33., 0.), Align2::LEFT_CENTER, name, FontId::proportional(14.), if own || on { TEXT } else { MUTED });
    s.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, name));
    s.clicked()
}
fn choice(ui: &mut Ui, n: &str, on: bool) -> bool { ui.add(Button::new(n).stroke(Stroke::new(1.5_f32, if on { PAINT } else { Color32::TRANSPARENT }))).clicked() }
fn picker_row(ui: &mut Ui, n: &str, c: &mut Rgb) { ui.horizontal(|ui| { ui.spacing_mut().interact_size.x = 64.; ui.color_edit_button_srgb(c); ui.label(n); ui.label(RichText::new(hex(*c)).monospace().color(MUTED)); }); }
fn theme_card(ui: &mut Ui, w: f32, n: &str, c: Option<Rgb>, sky: Option<Rgb>, on: bool) -> bool {
    let (r, s) = ui.allocate_exact_size(vec2(w, 112.), Sense::click());
    let mut pic = r; pic.set_bottom(r.bottom() - 28.);
    scene(&ui.painter_at(pic), pic, c.map(c32), sky.map(c32), None);
    ui.painter().text(pos2(r.left() + 2., r.bottom() - 13.), Align2::LEFT_CENTER, n, FontId::new(14., if on { bold() } else { FontFamily::Proportional }), if on { TEXT } else { MUTED });
    ui.painter().rect_stroke(pic, 5., if on { Stroke::new(2.5_f32, PAINT) } else { Stroke::new(1.0_f32, if s.hovered() || s.has_focus() { TEXT } else { LINE }) }, StrokeKind::Inside);
    s.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, n));
    s.clicked()
}
fn hit_row(ui: &mut Ui, n: &str, h: &mut Hit) -> bool {
    let mut play = false;
    Frame::new().fill(PANEL).corner_radius(6.).inner_margin(12.).show(ui, |ui| {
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
                ui.spacing_mut().slider_width = 110.;
                ui.label(RichText::new("Volume").color(MUTED));
                let mut v = h.volume * 100.;
                if ui.add(Slider::new(&mut v, 0.0..=200.).step_by(1.).fixed_decimals(0).suffix("%")).changed() { h.volume = v / 100.; }
                ui.label(RichText::new("Pitch").color(MUTED));
                ui.add(Slider::new(&mut h.pitch, -12.0..=12.).step_by(1.).fixed_decimals(0).suffix(" st"));
                ui.checkbox(&mut h.trim, "Trim silence").on_hover_text("Cuts quiet time at the start so the sound plays right on the hit");
            }); }
        });
    });
    play
}

/// Street sketch showing map, sky and hero colours together.
fn scene(p: &Painter, r: Rect, map: Option<Color32>, sky: Option<Color32>, hero: Option<Color32>) {
    let at = |x: f32, y: f32| r.min + vec2(x * r.width(), y * r.height());
    let poly = |pts: &[(f32, f32)], c: Color32| p.add(Shape::convex_polygon(pts.iter().map(|q| at(q.0, q.1)).collect(), c, Stroke::NONE));
    let rect = |x: f32, y: f32, x2: f32, y2: f32, c: Color32| { p.rect_filled(Rect::from_min_max(at(x, y), at(x2, y2)), 0., c); };
    match sky { Some(c) => rect(0., 0., 1., 1., c), None => {
        for i in 0..24 { let t = i as f32 / 24.; rect(0., t * 0.62, 1., (t + 0.05) * 0.62, Color32::from_rgb((44. + 130. * t) as u8, (48. + 72. * t) as u8, (84. + 10. * t) as u8)); }
        rect(0.12, 0.2, 0.5, 0.215, Color32::from_rgb(120, 96, 110)); rect(0.42, 0.29, 0.86, 0.305, Color32::from_rgb(150, 108, 104));
    } }
    let plain = map.is_none();
    let (a, b, g) = match map { Some(c) => (c, shade(c, 0.93), shade(c, 0.8)), None => (Color32::from_rgb(126, 74, 58), Color32::from_rgb(104, 92, 84), Color32::from_rgb(70, 66, 68)) };
    rect(0., 0.6, 1., 1., g);
    rect(0.4, 0.42, 0.62, 0.62, shade(b, 0.75));
    poly(&[(0., 0.02), (0.3, 0.26), (0.3, 0.66), (0., 0.86)], shade(a, 0.82));
    poly(&[(0.3, 0.26), (0.41, 0.26), (0.41, 0.63), (0.3, 0.66)], shade(a, 0.6));
    poly(&[(1., 0.1), (0.7, 0.32), (0.7, 0.66), (1., 0.84)], shade(b, 0.95));
    poly(&[(0.7, 0.32), (0.61, 0.32), (0.61, 0.63), (0.7, 0.66)], shade(b, 0.68));
    poly(&[(0., 0.86), (0.3, 0.66), (0.36, 0.66), (0.1, 1.), (0., 1.)], shade(g, 1.14));
    poly(&[(1., 0.84), (0.7, 0.66), (0.64, 0.66), (0.9, 1.), (1., 1.)], shade(g, 1.14));
    if plain {
        let lit = Color32::from_rgb(240, 190, 110);
        for i in 0..3 { for j in 0..3 {
            let (x, y) = (0.03 + i as f32 * 0.09, 0.2 + j as f32 * 0.17 + i as f32 * 0.035 * (1. - j as f32 * 0.7));
            poly(&[(x, y), (x + 0.045, y + 0.02), (x + 0.045, y + 0.1), (x, y + 0.095)], if (i + j) % 3 == 0 { lit } else { shade(a, 0.45) });
            let x = 0.96 - i as f32 * 0.09;
            poly(&[(x, y + 0.05), (x - 0.045, y + 0.065), (x - 0.045, y + 0.13), (x, y + 0.13)], if (i * j) % 3 == 1 { lit } else { shade(b, 0.5) });
        } }
        for i in 0..5 { let y = 0.7 + i as f32 * 0.065; rect(0.2 - i as f32 * 0.03, y, 0.8 + i as f32 * 0.03, y + 0.006, shade(g, 0.8)); }
    } else { for i in 1..4 { let t = i as f32 * 0.075; p.line_segment([at(t, 0.02 + 0.8 * t), at(t, 0.86 - 0.66 * t)], Stroke::new(1.0_f32, shade(a, 0.76))); } }
    let Some(h) = hero else { return };
    let d = shade(h, 0.62);
    p.add(Shape::ellipse_filled(at(0.5, 0.935), vec2(0.17 * r.width(), 0.025 * r.height()), shade(g, 0.55)));
    // Coat, legs, arms, head and hat: left half lit, right half in shade.
    poly(&[(0.435, 0.72), (0.49, 0.72), (0.485, 0.93), (0.43, 0.93)], h);
    poly(&[(0.51, 0.72), (0.565, 0.72), (0.57, 0.93), (0.515, 0.93)], d);
    poly(&[(0.42, 0.44), (0.5, 0.43), (0.5, 0.8), (0.39, 0.82)], h);
    poly(&[(0.5, 0.43), (0.58, 0.44), (0.61, 0.82), (0.5, 0.8)], d);
    poly(&[(0.42, 0.45), (0.385, 0.48), (0.355, 0.66), (0.39, 0.67), (0.425, 0.56)], shade(h, 0.88));
    poly(&[(0.58, 0.45), (0.615, 0.48), (0.7, 0.57), (0.685, 0.605), (0.575, 0.55)], shade(h, 0.5));
    poly(&[(0.675, 0.545), (0.79, 0.52), (0.795, 0.55), (0.71, 0.575), (0.7, 0.62), (0.675, 0.62)], shade(h, 0.38));
    p.add(Shape::ellipse_filled(at(0.5, 0.375), vec2(0.05 * r.width(), 0.058 * r.height()), shade(h, 0.85)));
    p.add(Shape::ellipse_filled(at(0.5, 0.335), vec2(0.1 * r.width(), 0.014 * r.height()), d));
    poly(&[(0.445, 0.335), (0.455, 0.255), (0.545, 0.255), (0.555, 0.335)], h);
    poly(&[(0.5, 0.335), (0.5, 0.255), (0.545, 0.255), (0.555, 0.335)], d);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.pump();
        SidePanel::left("stage").exact_width(316.).resizable(false).show_separator_line(false).frame(Frame::new().fill(PANEL).inner_margin(18.)).show(ctx, |ui| self.stage(ui));
        CentralPanel::default().frame(Frame::new().fill(INK).inner_margin(Margin { left: 24, right: 24, top: 14, bottom: 16 })).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 22.;
                for (t, n) in [(Tab::Heroes, "Heroes"), (Tab::World, "Map & sky"), (Tab::Sound, "Sound"), (Tab::Pack, "Pack")] {
                    let on = self.tab == t;
                    let r = ui.add(Button::new(RichText::new(n).size(16.).color(if on { TEXT } else { MUTED })).frame(false));
                    if on { ui.painter().hline(r.rect.x_range(), r.rect.bottom() + 5., Stroke::new(3.0_f32, PAINT)); }
                    if r.clicked() { self.tab = t; }
                }
            });
            ui.add_space(6.); ui.separator(); ui.add_space(6.);
            if self.tab == Tab::Heroes { self.heroes_tab(ui); } else { ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.tab { Tab::World => self.world_tab(ui), Tab::Sound => self.sound_tab(ui), _ => self.pack_tab(ui) }); }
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
