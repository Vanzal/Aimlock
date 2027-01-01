//! The window. The page in `ui/` holds the settings and sends every change here; this side saves them and runs the engine.
#![windows_subsystem = "windows"]
// GNU's linker can't read the notes for Microsoft's linker in the WebView2 library, and says so on every build.
#![cfg_attr(target_env = "gnu", allow(linker_messages))]
use aimlock::{audio, crosshair::Crosshair, mods, pack::{Comp, Config, Detail, Game, Hero, MapTheme}, skin::{Edits, Paint, Picture, Skin}, steam, tex::Rgb, tune, vpk::{self, Vpk}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeSet, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard}, time::Duration};
use tauri::{ipc::Response, window::Color, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
#[cfg(all(windows, target_env = "gnu"))]
mod loader;

#[cfg(windows)]
extern "system" { fn CreateMutexW(security: *const u8, owner: i32, name: *const u16) -> isize; }

type Res<T> = Result<T, String>;

#[derive(Clone, Serialize)]
struct Note { text: String, tone: &'static str }
/// Another mod's pack that changes some of our files. `wins` when it loads first, `heroes` when hero files are among them.
#[derive(Clone, Serialize)]
struct Clash { pack: u32, files: usize, wins: bool, heroes: usize }
#[derive(Default)]
struct State {
    cfg: Config, stored: Config, saving: bool, applied: Option<Config>,
    game: Option<PathBuf>, heroes: Vec<Hero>, installed: Option<PathBuf>, clashes: Vec<Clash>,
    busy: Option<(f32, String)>, note: Option<Note>, hidden: bool, count: u64,
    /// What the skin editor has open: the hero, the mod it starts from, and their files.
    skin: Option<(String, Option<String>, Arc<Skin>)>,
    /// The commands a copy of Deadlock knows. Reading them takes a moment, so they're kept.
    names: Option<(PathBuf, Arc<tune::Names>)>,
    /// Whether a mod is downloading, whether it has to stop, and the ones that have arrived but aren't installed.
    fetching: bool, halt: bool, arrived: Vec<mods::Fetched>,
    size: Size,
}
/// The window's size when it isn't maximised, without Windows' scaling.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Size { w: f64, h: f64, full: bool }
impl Default for Size { fn default() -> Self { Size { w: 1100., h: 720., full: false } } }
/// What the page shows. Views can arrive out of order, so the page keeps the one with the highest `count`.
#[derive(Clone, Serialize)]
struct View { count: u64, game: Option<String>, heroes: Vec<(String, String)>, installed: Option<String>, clashes: Vec<Clash>, busy: Option<(f32, String)>, same: bool, empty: bool, hidden: bool }

fn state(app: &AppHandle) -> MutexGuard<'_, State> { app.state::<Mutex<State>>().inner().lock().unwrap() }
fn file_name(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }
fn show(app: &AppHandle) {
    let v = {
        let mut s = state(app);
        s.count += 1;
        View {
            count: s.count, game: s.game.as_ref().map(|g| g.join("addons").display().to_string()), heroes: s.heroes.iter().map(|h| (h.id.clone(), h.name.clone())).collect(),
            installed: s.installed.as_deref().map(file_name), clashes: s.clashes.clone(), busy: s.busy.clone(),
            same: s.installed.is_some() && s.applied.as_ref().is_some_and(|a| a.same_pack(&s.cfg)), empty: s.cfg.is_empty(), hidden: s.hidden,
        }
    };
    let _ = app.emit("state", v);
}
fn say(app: &AppHandle, text: impl Into<String>, tone: &'static str) {
    let n = Note { text: text.into(), tone };
    state(app).note = Some(n.clone());
    let _ = app.emit("note", n);
}
fn progress(app: &AppHandle, f: f32, s: &str) { state(app).busy = Some((f, s.into())); show(app); }

fn config_in(app: &str) -> PathBuf { std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default().join(app).join("settings.json") }
fn load() -> Config { std::fs::read_to_string(config_in("Aimlock")).or_else(|_| std::fs::read_to_string(config_in("Deadtint"))).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn write(p: &Path, what: &impl Serialize) -> std::io::Result<()> {
    let t = p.with_extension("tmp");
    std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&t, serde_json::to_string_pretty(what).unwrap())).and_then(|_| std::fs::rename(&t, p))
}
fn size_file() -> PathBuf { config_in("Aimlock").with_file_name("window.json") }
fn resized(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let (Ok(full), Ok(false), Ok(size), Ok(scale)) = (w.is_maximized(), w.is_minimized(), w.inner_size(), w.scale_factor()) else { return };
    let (mut s, size) = (state(app), size.to_logical::<f64>(scale));
    s.size = if full { Size { full, ..s.size } } else { Size { w: size.width, h: size.height, full } };
}
fn store(app: &AppHandle) {
    let r = {
        let mut s = state(app);
        s.saving = false;
        if s.cfg == s.stored { return; }
        s.stored = s.cfg.clone();
        write(&config_in("Aimlock"), &s.cfg)
    };
    if let Err(e) = r { say(app, format!("Couldn't save your settings: {e}"), "warn"); }
}
/// Saves shortly after a change, so dragging a slider doesn't write the file for every step.
fn store_soon(app: &AppHandle) {
    if std::mem::replace(&mut state(app).saving, true) { return; }
    let app = app.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(600)); store(&app); });
}

fn open_game(app: &AppHandle, g: PathBuf) {
    {
        let mut s = state(app);
        if s.game.as_ref() != Some(&g) { s.applied = None; }
        s.cfg.game = g.to_string_lossy().into_owned();
        s.game = Some(g.clone());
        s.skin = None;
        s.busy = Some((0., "Reading Deadlock's files".into()));
    }
    show(app);
    store_soon(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let r = Game::open(&g).and_then(|x| x.heroes(&g));
        {
            let mut s = state(&app);
            s.busy = None;
            match &r { Ok(h) => s.heroes = h.clone(), Err(_) => { s.game = None; s.heroes.clear(); } }
        }
        if let Err(e) = r { say(&app, e, "warn"); }
        check(&app);
    });
}
/// Looks for our pack and others that change the same files. Slow, so never on the main thread.
fn check(app: &AppHandle) {
    let Some(g) = state(app).game.clone() else { state(app).installed = None; state(app).clashes.clear(); return show(app) };
    let mine = steam::installed(&g);
    let clashes = mine.as_ref().and_then(|p| Vpk::open(p).ok().map(|v| {
        let (files, packs): (HashSet<String>, _) = (v.names().cloned().collect(), steam::packs(&g));
        let at = |n| packs.iter().find(|q| q.0 == n).map(|q| &q.1);
        let own = packs.iter().find(|q| &q.1 == p).map_or(0, |q| q.0);
        steam::conflicts(&g, &files).into_iter().map(|(pack, n)| Clash { pack, files: n, wins: pack < own, heroes: at(pack).and_then(|q| Vpk::open(q).ok()).map_or(0, |q| q.names().filter(|f| f.starts_with("models/heroes") && files.contains(*f)).count()) }).collect()
    })).unwrap_or_default();
    let hidden = steam::addons_hidden(&g);
    { let mut s = state(app); s.installed = mine; s.clashes = clashes; s.hidden = hidden; }
    show(app);
}

/// Builds the pack from the current settings, into Deadlock or into a file of the player's choice.
fn make(app: AppHandle, save_as: Option<PathBuf>) {
    let (g, c) = {
        let mut s = state(&app);
        let (Some(g), None) = (s.game.clone(), &s.busy) else { return };
        s.busy = Some((0., "Starting".into()));
        s.note = None;
        (g, s.cfg.clone())
    };
    show(&app);
    std::thread::spawn(move || {
        let go = || -> Res<PathBuf> {
            if let Some(p) = &save_as { steam::can_save(p)?; }
            let files = Game::open(&g)?.build(&c, &g, &|f, s| progress(&app, f, s))?;
            progress(&app, 0.97, "Writing the pack");
            let p = match &save_as { Some(p) => p.clone(), None => { std::fs::create_dir_all(g.join("addons")).map_err(|e| format!("Can't create the addons folder: {e}"))?; steam::target(&g)? } };
            vpk::write(&p, &files)?;
            Ok(p)
        };
        let r = if save_as.is_some() { go().map(|p| format!("Saved {}.", file_name(&p))) } else {
            steam::ensure_gameinfo(&g).and_then(|fixed| go().map(|p| format!("Applied as {}. {}Restart Deadlock if it's open.", file_name(&p), if fixed { "Addon loading is now switched on in gameinfo.gi. " } else { "" })))
        };
        {
            let mut s = state(&app);
            s.busy = None;
            if r.is_ok() && save_as.is_none() { s.applied = Some(c); }
        }
        match r { Ok(t) => say(&app, t, "ok"), Err(e) => say(&app, e, "warn") }
        check(&app);
    });
}

#[derive(Serialize)]
struct Start { cfg: Config, note: Option<Note>, version: &'static str, comps: Vec<(Comp, &'static str)>, maps: Vec<(MapTheme, &'static str, Option<Rgb>)>, details: Vec<(Detail, &'static str)> }
#[tauri::command]
fn start(app: AppHandle) -> Start {
    show(&app);
    let s = state(&app);
    Start {
        cfg: s.cfg.clone(), note: s.note.clone(), version: env!("CARGO_PKG_VERSION"), comps: Comp::ALL.map(|c| (c, c.name())).to_vec(),
        maps: MapTheme::ALL.map(|m| (m, m.name(), if m == MapTheme::Custom { None } else { m.colour([0; 3]) })).to_vec(), details: Detail::ALL.map(|d| (d, d.name())).to_vec(),
    }
}
#[tauri::command]
fn set(app: AppHandle, cfg: Config) {
    { let mut s = state(&app); let game = std::mem::take(&mut s.cfg.game); s.cfg = Config { game, ..cfg }; }
    show(&app);
    store_soon(&app);
}

#[derive(Deserialize)]
enum Edit { Colour(Rgb), Lines(f32, f32), Dot(f32, f32), Outline(f32), Paste(String) }
type Parts = Vec<([f32; 2], [f32; 2], f32, bool, Rgb, f32)>;
#[derive(Serialize)]
struct Aim { c: Crosshair, code: String, outline: f32, parts: Parts, starters: Vec<(&'static str, Crosshair, Parts, bool)> }
/// Changes a crosshair the way the game would, and says how to draw it on a screen `height` pixels high.
#[tauri::command]
fn aim(mut c: Crosshair, height: f32, edit: Option<Edit>) -> Res<Aim> {
    match edit {
        None => {}
        Some(Edit::Colour(v)) => c.set_colour(v),
        Some(Edit::Lines(o, edge)) => c.set_lines(o, edge),
        Some(Edit::Dot(o, edge)) => c.set_dot(o, edge),
        Some(Edit::Outline(o)) => c.set_outline(o),
        Some(Edit::Paste(t)) => c = Crosshair::decode(&t)?,
    }
    let parts = |c: &Crosshair| c.parts(height).into_iter().filter(|p| p.opacity > 0. && p.size[0].min(p.size[1]) > 0.).map(|p| (p.centre, p.size, p.border, p.round, p.colour, p.opacity)).collect();
    Ok(Aim { code: c.encode(), outline: c.outline_opacity(), parts: parts(&c), starters: Crosshair::STARTERS.iter().map(|(n, make)| { let s = make(c.colour); (*n, s, parts(&s), s == c) }).collect(), c })
}

#[tauri::command]
fn apply(app: AppHandle) { make(app, None); }
#[tauri::command(async)]
fn save_as(app: AppHandle, window: WebviewWindow) {
    if let Some(p) = rfd::FileDialog::new().set_parent(&window).set_file_name("pak01_dir.vpk").add_filter("Valve pack", &["vpk"]).save_file() { make(app, Some(p)); }
}
#[tauri::command(async)]
fn remove(app: AppHandle) {
    let g = { let s = state(&app); if s.busy.is_some() { return; } s.game.clone() };
    match g.as_deref().and_then(steam::installed) {
        None => say(&app, "There's no Aimlock pack to remove.", "plain"),
        Some(p) => match std::fs::remove_file(&p) {
            Ok(()) => { state(&app).applied = None; say(&app, format!("Removed {}. Restart Deadlock if it's open.", file_name(&p)), "ok"); }
            Err(e) => say(&app, format!("Couldn't remove the pack: {e}. Close Deadlock and try again."), "warn"),
        },
    }
    check(&app);
}
#[tauri::command(async)]
fn choose_game(app: AppHandle, window: WebviewWindow) {
    let Some(p) = rfd::FileDialog::new().set_parent(&window).pick_folder() else { return };
    match steam::game_from(&p) { Some(g) => open_game(&app, g), None => say(&app, "That folder isn't Deadlock. Pick the Deadlock folder inside steamapps\\common.", "warn") }
}
#[tauri::command(async)]
fn find_game(app: AppHandle) { match steam::detect() { Some(g) => open_game(&app, g), None => say(&app, "Deadlock wasn't found in your Steam libraries.", "warn") } }
#[tauri::command(async)]
fn open_addons(app: AppHandle) { let g = state(&app).game.clone(); if let Some(g) = g { steam::launch(&g.join("addons").to_string_lossy()); } }
/// Opens a mod's page in the browser. It takes a kind and a number only, so the page can't open anything else.
#[tauri::command(async)]
fn open_page(kind: String, id: u64) { if ["mods", "sounds", "members"].contains(&kind.as_str()) { steam::launch(&format!("https://gamebanana.com/{kind}/{id}")); } }
/// The newest public Aimlock and whether it's newer than this one, or nothing while none is public. Only asked by its button.
#[tauri::command(async)]
fn newest() -> Res<Option<(String, bool)>> { Ok(mods::released()?.map(|v| { let new = mods::newer(&v, env!("CARGO_PKG_VERSION")); (v, new) })) }
#[tauri::command(async)]
fn open_release() { steam::launch("https://github.com/Vanzal/Aimlock/releases/latest"); }
#[tauri::command(async)]
fn start_deadlock(app: AppHandle, plain: bool) -> Res<()> {
    let g = state(&app).game.clone().ok_or("Choose the Deadlock folder first.")?;
    if state(&app).busy.is_some() { return Err("Wait until Aimlock is done with the current job.".into()); }
    if steam::running() { return Err("Deadlock is already open.".into()); }
    if plain { steam::without_addons(&g)?; } else { steam::ensure_gameinfo(&g)?; }
    check(&app);
    steam::launch("steam://rungameid/1422450");
    Ok(())
}

/// Something to do to the mods. `Add` without files asks for some.
#[derive(Deserialize)]
enum Job { Arrange(Vec<String>), Add(Vec<PathBuf>), Install { id: u64, file: u64, sound: bool, replace: Option<String>, bare: bool }, Delete(Vec<String>), Rename(Vec<String>, String), Profile(String, bool), BringOver(bool), Pictures(bool), Names(String) }
#[derive(Serialize)]
struct Mods { list: Vec<mods::Item>, profiles: Vec<mods::Profile> }
fn begin(app: &AppHandle, words: &str) -> Res<()> {
    {
        let mut s = state(app);
        if s.busy.is_some() { return Err("Wait until Aimlock is done with the current job.".into()); }
        s.busy = Some((0., words.into()));
        s.note = None;
    }
    show(app);
    Ok(())
}
/// Packs may have moved, so the skin editor has to look for its own again.
fn end(app: &AppHandle) { { let mut s = state(app); s.busy = None; s.skin = None; } check(app); }
/// Does the job, if there is one, and returns the mods as they are afterwards.
#[tauri::command(async)]
fn library(app: AppHandle, window: WebviewWindow, job: Option<Job>) -> Res<Mods> {
    let g = state(&app).game.clone().ok_or("Choose the Deadlock folder first.")?;
    let job = match job {
        Some(Job::Add(f)) if f.is_empty() => rfd::FileDialog::new().set_parent(&window).add_filter("Mods", &["vpk", "zip", "7z", "rar"]).pick_files().map(Job::Add),
        j => j,
    };
    if let Some(job) = job {
        begin(&app, match &job { Job::Install { .. } => "Installing", Job::Add(_) => "Adding mods", Job::Pictures(_) => "Getting pictures", Job::Names(_) => "Getting names", _ => "Updating your mods" })?;
        let r = change(&app, &g, job);
        end(&app);
        match r? { t if t.is_empty() => {} t => say(&app, t, "ok") }
    }
    let heroes = state(&app).heroes.clone();
    let (list, profiles) = mods::scan(&g, &heroes)?;
    Ok(Mods { list, profiles })
}
/// What was saved about a mod when it was downloaded.
#[tauri::command(async)]
fn details(app: AppHandle, id: u64, sound: bool) -> Option<mods::Details> { let g = state(&app).game.clone(); mods::details(&g?, id, sound) }
fn change(app: &AppHandle, g: &Path, job: Job) -> Res<String> {
    let moves = !matches!(job, Job::Rename(..) | Job::Profile(..) | Job::BringOver(_) | Job::Pictures(_) | Job::Names(_));
    if moves && steam::running() { return Err("Close Deadlock first. Mods can't be changed while it's open.".into()); }
    let done = match job {
        Job::Arrange(want) => mods::arrange(g, &want).map(|_| String::new()),
        Job::Add(files) => {
            for (i, f) in files.iter().enumerate() {
                progress(app, i as f32 / files.len() as f32, &format!("Adding {}", file_name(f)));
                mods::add(g, f, &f.file_stem().unwrap_or_default().to_string_lossy(), None, None)?;
            }
            Ok(if files.len() == 1 { format!("Added {}.", file_name(&files[0])) } else { format!("Added {} mods.", files.len()) })
        }
        Job::Install { id, file, sound, replace, bare } => {
            let got = { let mut s = state(app); let at = s.arrived.iter().position(|f| f.is((id, file, sound))); at.map(|i| s.arrived.remove(i)) };
            mods::install(g, got.ok_or("That download isn't there any more. Try again.")?, replace.as_deref(), bare).map(|n| format!("{n} is installed."))
        }
        Job::Delete(ids) => mods::delete(g, &ids, true).map(|_| "Moved to the Recycle Bin.".into()),
        Job::Rename(ids, name) => mods::rename(g, &ids, &name).map(|_| String::new()),
        Job::Profile(name, keep) => mods::profile(g, &name, keep).map(|_| String::new()),
        Job::BringOver(bare) => mods::bring_over(g).map(|n| {
            // Without them the mods seem to lose the pictures they had in the other program. They're wanted, not needed, so being offline is fine.
            let _ = mods::pictures(g, bare);
            format!("Brought over {n} packs. From now on, change them here and not in Deadlock Mod Manager.")
        }),
        Job::Pictures(bare) => mods::pictures(g, bare).map(|_| String::new()),
        Job::Names(set) => mods::names(g, &set).map(|_| String::new()),
    }?;
    if moves { steam::ensure_gameinfo(g)?; }
    Ok(done)
}

// ---- Downloads ----
/// Downloads a mod without holding up other jobs, and tells the page how far it is. `Install` adds it afterwards. The page keeps the queue and asks for one at a time. False means it was halted.
#[tauri::command(async)]
fn fetch(app: AppHandle, id: u64, file: u64, sound: bool) -> Res<bool> {
    let g = {
        let mut s = state(&app);
        let g = s.game.clone().ok_or("Choose the Deadlock folder first.")?;
        if s.fetching { return Err("Another mod is still downloading. Try again in a moment.".into()); }
        (s.fetching, s.halt) = (true, false);
        s.arrived.retain(|f| !f.is((id, file, sound)));
        g
    };
    let r = mods::fetch(&g, id, file, sound, &|got, size| { let _ = app.emit("arrived", (got, size)); !state(&app).halt });
    let mut s = state(&app);
    s.fetching = false;
    Ok(r?.map(|f| s.arrived.push(f)).is_some())
}
/// Stops the download that's running. What has arrived stays, so it can carry on later.
#[tauri::command]
fn halt(app: AppHandle) { state(&app).halt = true; }
#[tauri::command(async)]
fn discard(app: AppHandle, id: u64, file: u64, sound: bool) {
    let g = { let mut s = state(&app); s.arrived.retain(|f| !f.is((id, file, sound))); s.game.clone() };
    if let Some(g) = g { mods::discard(&g, Some((id, file, sound))); }
}
/// Downloads may run while Deadlock is open, but installing has to wait.
#[tauri::command(async)]
fn playing() -> bool { steam::running() }

// ---- Performance ----
fn game(app: &AppHandle) -> Res<PathBuf> { state(app).game.clone().ok_or_else(|| "Choose the Deadlock folder first.".into()) }
/// The FPS settings as they are in the game, after switching to `ids` if the page sends some.
#[tauri::command(async)]
fn fps(app: AppHandle, ids: Option<BTreeSet<String>>) -> Res<Vec<tune::Shown>> {
    let g = game(&app)?;
    if let Some(ids) = ids {
        if steam::running() { return Err("Close Deadlock first. FPS settings can't be changed while it's open.".into()); }
        // Too quick for a progress bar, but nothing else may write gameinfo.gi meanwhile.
        {
            let mut s = state(&app);
            if s.busy.is_some() { return Err("Wait until Aimlock is done with the current job.".into()); }
            s.busy = Some((0., "Changing FPS settings".into()));
        }
        let r = tune::set(&g, &ids);
        state(&app).busy = None;
        show(&app);
        r?;
    }
    tune::settings(&g)
}
/// The startup commands, after saving `text` if the page sends it.
#[tauri::command(async)]
fn autoexec(app: AppHandle, text: Option<String>) -> Res<tune::Autoexec> {
    let g = game(&app)?;
    if let Some(t) = text { tune::save_autoexec(&g, &t)?; }
    tune::autoexec(&g)
}
/// The lines of `text`, from 0, that do nothing because Deadlock knows none of their commands.
#[tauri::command(async)]
fn unknown(app: AppHandle, text: String) -> Res<Vec<usize>> {
    let g = game(&app)?;
    let kept = state(&app).names.as_ref().filter(|n| n.0 == g).map(|n| n.1.clone());
    let names = match kept { Some(n) => n, None => { let n = Arc::new(tune::Names::read(&g)?); state(&app).names = Some((g, n.clone())); n } };
    Ok(names.unknown(&text))
}

#[tauri::command(async)]
fn choose_sound(window: WebviewWindow) -> Option<String> { rfd::FileDialog::new().set_parent(&window).add_filter("Sounds", &["ogg", "wav", "mp3"]).pick_file().map(|p| p.to_string_lossy().into_owned()) }
#[tauri::command(async)]
fn play(hit: audio::Hit) -> Res<()> { audio::play(audio::wav(&audio::render(&hit)?)); Ok(()) }

// ---- Skin editor ----
/// A hero's files, from the game or from a mod. The last one opened is kept, because the page asks for its pictures one by one.
fn skin(app: &AppHandle, hero: String, source: Option<String>) -> Res<Arc<Skin>> {
    let g = {
        let s = state(app);
        if let Some((h, m, k)) = &s.skin { if *h == hero && *m == source { return Ok(k.clone()); } }
        s.game.clone().ok_or("Choose the Deadlock folder first.")?
    };
    let pack = source.as_ref().map(|id| mods::find(&g, id)).transpose()?;
    let k = Arc::new(Skin::open(&g, &hero, pack.as_deref())?);
    let mut s = state(app);
    // Mods are moved while a job runs, so what was read then may be out of date.
    if s.busy.is_none() && s.game.as_ref() == Some(&g) { s.skin = Some((hero, source, k.clone())); }
    Ok(k)
}
#[derive(Serialize)]
struct SkinParts { paints: Vec<Paint>, pictures: Vec<Picture>, sounds: Vec<(String, String, bool, usize)>, shared: Vec<String>, moulded: bool }
#[tauri::command(async)]
fn skin_open(app: AppHandle, hero: String, source: Option<String>) -> Res<SkinParts> {
    let k = skin(&app, hero, source)?;
    Ok(SkinParts { paints: k.paints.clone(), pictures: k.pictures.clone(), sounds: k.sounds.iter().map(|s| (s.id.clone(), s.name.clone(), s.weapon, s.files.len())).collect(), shared: k.shared.clone(), moulded: k.moulded })
}
/// Width and height as two bytes each, then the pixels. With `png`, the user's own picture as it will be cut.
#[tauri::command(async)]
fn skin_picture(app: AppHandle, hero: String, source: Option<String>, what: String, png: Option<PathBuf>) -> Res<Response> {
    let k = skin(&app, hero, source)?;
    let (w, h, px) = match png { Some(p) => k.show_png(&what, &p)?, None => k.show(&what)? };
    Ok(Response::new([&(w as u16).to_le_bytes()[..], &(h as u16).to_le_bytes(), &px].concat()))
}
#[tauri::command(async)]
fn skin_listen(app: AppHandle, hero: String, source: Option<String>, what: String) -> Res<()> { audio::play(audio::wav(&skin(&app, hero, source)?.listen(&what)?)); Ok(()) }
#[tauri::command(async)]
fn choose_picture(window: WebviewWindow) -> Option<String> { rfd::FileDialog::new().set_parent(&window).add_filter("PNG pictures", &["png"]).pick_file().map(|p| p.to_string_lossy().into_owned()) }
/// Says what's wrong with a sound right after it was picked, and not only when saving.
#[tauri::command(async)]
fn check_sound(hit: audio::Hit) -> Res<()> { audio::render(&hit).map(|_| ()) }
/// Makes the new mod and returns its id. That's empty for a file, and nothing if the user picked none.
#[tauri::command(async)]
fn skin_save(app: AppHandle, window: WebviewWindow, hero: String, source: Option<String>, edits: Edits, name: String, file: bool) -> Res<Option<String>> {
    let name = name.trim();
    if name.is_empty() && !file { return Err("Give the skin a name first.".into()); }
    let g = state(&app).game.clone().ok_or("Choose the Deadlock folder first.")?;
    let to = if file {
        let Some(p) = rfd::FileDialog::new().set_parent(&window).set_file_name("pak01_dir.vpk").add_filter("Valve pack", &["vpk"]).save_file() else { return Ok(None) };
        if p.exists() { return Err(format!("{} is already there. Pick another name or folder, so nothing gets lost.", file_name(&p))); }
        Some(p)
    } else {
        if steam::running() { return Err("Close Deadlock first. Mods can't be changed while it's open.".into()); }
        None
    };
    begin(&app, "Reading the skin")?;
    let go = || -> Res<Option<String>> {
        // Read again, because the game or the mod may have changed since the page showed it.
        let pack = source.as_ref().map(|id| mods::find(&g, id)).transpose()?;
        let files = Skin::open(&g, &hero, pack.as_deref())?.build(&edits, &|f, s| progress(&app, f, s))?;
        progress(&app, 0.95, "Writing the skin");
        if let Some(p) = &to { vpk::write(p, &files)?; return Ok(Some(String::new())); }
        let id = mods::make(&g, &files, name)?;
        steam::ensure_gameinfo(&g)?;
        Ok(Some(id))
    };
    let r = go();
    end(&app);
    let r = r?;
    say(&app, to.map_or_else(|| format!("{name} is saved as a new mod."), |p| format!("Saved {}.", file_name(&p))), "ok");
    Ok(r)
}

#[tauri::command]
fn minimise(window: WebviewWindow) { let _ = window.minimize(); }
#[tauri::command]
fn maximise(window: WebviewWindow) { let _ = if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() }; }
#[tauri::command]
fn close(window: WebviewWindow) { let _ = window.close(); }

/// Without this, curl would go on downloading after Aimlock has closed.
fn drop_downloads(app: &AppHandle) {
    state(app).halt = true;
    for _ in 0..20 { if !state(app).fetching { break; } std::thread::sleep(Duration::from_millis(50)); }
    let g = state(app).game.clone();
    if let Some(g) = g { mods::discard(&g, None); }
}
fn failed(why: String) -> ! {
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Aimlock couldn't start").set_description(why).show();
    std::process::exit(1)
}

fn main() {
    // `setup.iss` looks for this name, so setup and uninstall can ask the user to close Aimlock. Windows drops it when the app ends.
    #[cfg(windows)]
    unsafe { CreateMutexW(std::ptr::null(), 0, "io.github.vanzal.aimlock".encode_utf16().chain([0]).collect::<Vec<u16>>().as_ptr()); }
    if tauri::webview_version().is_err() { failed("Aimlock's window needs Microsoft Edge WebView2, which is part of Windows 11 and most copies of Windows 10.\n\nInstall the WebView2 Runtime from Microsoft's website, then open Aimlock again.".into()); }
    let cfg = load();
    let r = tauri::Builder::default()
        .manage(Mutex::new(State { stored: cfg.clone(), cfg, ..State::default() }))
        .invoke_handler(tauri::generate_handler![start, set, aim, apply, save_as, remove, choose_game, find_game, open_addons, open_page, newest, open_release, start_deadlock, library, fetch, halt, discard, playing, details, fps, autoexec, unknown, choose_sound, play, skin_open, skin_picture, skin_listen, choose_picture, check_sound, skin_save, minimise, maximise, close])
        // The saved pictures of the user's mods, at http://picture.localhost/<name>.
        .register_uri_scheme_protocol("picture", |c, r| {
            let g = state(c.app_handle()).game.clone();
            let found = g.and_then(|g| mods::picture(&g, r.uri().path().trim_start_matches('/')));
            let mut a = tauri::http::Response::new(found.unwrap_or_default());
            if a.body().is_empty() { *a.status_mut() = tauri::http::StatusCode::NOT_FOUND; }
            a
        })
        .setup(|app| {
            let mut size: Size = std::fs::read_to_string(size_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            // The screen may be smaller than last time.
            if let Ok(Some(m)) = app.primary_monitor() { let most = m.work_area().size.to_logical::<f64>(m.scale_factor()); (size.w, size.h) = (size.w.min(most.width), size.h.min(most.height)); }
            state(app.handle()).size = size;
            let mut w = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Aimlock").inner_size(size.w, size.h).min_inner_size(940., 640.).center().maximized(size.full).decorations(false).background_color(Color(20, 23, 42, 255))
                .enable_clipboard_access().general_autofill_enabled(false)
                // GameBanana and deadlock-api.com (for Stats and the heroes' portraits) are the only places the pages may reach. The browser inside can't look up anything else, not even for itself. The first switch is Tauri's own default.
                .additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-background-networking --disable-component-update --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE gamebanana.com, EXCLUDE images.gamebanana.com, EXCLUDE files.gamebanana.com, EXCLUDE api.deadlock-api.com, EXCLUDE assets-bucket.deadlock-api.com\"");
            if let Some(d) = std::env::var_os("LOCALAPPDATA") { w = w.data_directory(Path::new(&d).join("Aimlock")); }
            if let Err(e) = w.build() { failed(e.to_string()); }
            let app = app.handle().clone();
            let saved = PathBuf::from(&state(&app).cfg.game);
            // The list of downloads goes when Aimlock closes, so after a crash nothing would ever clear these.
            match Some(saved).filter(|p| steam::is_game(p)).or_else(steam::detect) { Some(g) => { mods::discard(&g, None); open_game(&app, g) } None => say(&app, "Deadlock wasn't found. Choose its folder to continue.", "warn") }
            Ok(())
        })
        .build(tauri::generate_context!());
    match r { Ok(a) => a.run(|app, e| match e {
        tauri::RunEvent::WindowEvent { event: tauri::WindowEvent::Resized(_), .. } => resized(app),
        // Losing the size is no reason to bother anyone while the window closes.
        tauri::RunEvent::Exit => { store(app); let _ = write(&size_file(), &state(app).size); drop_downloads(app); }
        _ => {}
    }), Err(e) => failed(e.to_string()) }
}
