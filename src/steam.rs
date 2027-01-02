//! Finding Deadlock, the addons folder, and the gameinfo.gi search path.
use crate::vpk::{Res, Vpk};
use std::{collections::HashSet, fs, path::{Path, PathBuf}};

pub const MARKER: &str = "aimlock.json";
/// Packs made before the app was renamed. They are still ours to update or remove.
const OLD_MARKER: &str = "deadtint.json";
pub(crate) fn ours(v: &Vpk) -> bool { v.has(MARKER) || v.has(OLD_MARKER) }

#[cfg(windows)]
fn steam_from_registry() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::*;
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (k, v) = (w("Software\\Valve\\Steam"), w("SteamPath"));
    let mut b = [0u16; 1024];
    let mut n = 2048u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) };
    (r == 0).then(|| PathBuf::from(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).replace('/', "\\")))
}
#[cfg(not(windows))]
fn steam_from_registry() -> Option<PathBuf> { None }

/// Looks through every Steam library for `Deadlock/game/citadel`.
pub fn detect() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = steam_from_registry().into_iter().collect();
    roots.push("C:\\Program Files (x86)\\Steam".into());
    let mut libs = roots.clone();
    for r in &roots {
        if let Ok(t) = fs::read_to_string(r.join("steamapps").join("libraryfolders.vdf")) {
            for l in t.lines() { let q: Vec<_> = l.split('"').collect(); if q.len() >= 4 && q[1] == "path" { libs.push(q[3].replace("\\\\", "\\").into()); } }
        }
    }
    libs.into_iter().map(|l| l.join("steamapps").join("common").join("Deadlock").join("game").join("citadel")).find(|p| is_game(p))
}

pub fn is_game(citadel: &Path) -> bool { citadel.join("pak01_dir.vpk").is_file() }

/// Accepts the addons folder, the citadel folder, or any Deadlock folder above them.
pub fn game_from(p: &Path) -> Option<PathBuf> {
    let mut c = vec![p.to_path_buf(), p.join("citadel"), p.join("game").join("citadel")];
    c.extend(p.parent().map(Into::into));
    c.into_iter().find(|x| is_game(x))
}

fn is_slot(n: &str) -> Option<u32> { let n = n.strip_prefix("pak")?.strip_suffix("_dir.vpk")?; if n.len() == 2 { n.parse().ok() } else { None } }

/// The pack's number, if its name is one the game loads.
pub fn slot(p: &Path) -> Option<u32> { is_slot(&p.file_name()?.to_string_lossy().to_ascii_lowercase()) }

/// Active packs (`pakNN_dir.vpk`), lowest number first.
pub fn packs(citadel: &Path) -> Vec<(u32, PathBuf)> {
    let mut v: Vec<_> = fs::read_dir(citadel.join("addons")).into_iter().flatten().flatten().filter_map(|e| Some((slot(&e.path())?, e.path()))).collect();
    v.sort();
    v
}

fn is_ours(p: &Path) -> bool { Vpk::open(p).is_ok_and(|v| ours(&v)) }
pub fn installed(citadel: &Path) -> Option<PathBuf> { packs(citadel).into_iter().find(|p| is_ours(&p.1)).map(|p| p.1) }

/// Our existing pack if there is one, otherwise the first number nobody uses.
pub fn target(citadel: &Path) -> Res<PathBuf> {
    if let Some(p) = installed(citadel) { return Ok(p); }
    let used: HashSet<u32> = packs(citadel).iter().map(|p| p.0).collect();
    let n = (1..100).find(|n| !used.contains(n)).ok_or("All 99 addon slots are taken. Remove a pack first.")?;
    Ok(citadel.join("addons").join(format!("pak{n:02}_dir.vpk")))
}

/// Save pack as may replace our own pack, but never Valve's files or another mod's.
pub fn can_save(p: &Path) -> Res<()> {
    if !p.exists() || is_ours(p) { return Ok(()); }
    Err(format!("{} in that folder belongs to Deadlock or another mod. Pick a different name or folder.", p.file_name().unwrap_or_default().to_string_lossy()))
}

/// Other active packs that contain any of the given files, with the number of shared files.
pub fn conflicts(citadel: &Path, files: &HashSet<String>) -> Vec<(u32, usize)> {
    packs(citadel).into_iter().filter_map(|(n, p)| { let v = Vpk::open(&p).ok()?; if ours(&v) { return None; } let c = v.names().filter(|x| files.contains(*x)).count(); (c > 0).then_some((n, c)) }).collect()
}

pub(crate) fn words(l: &str) -> Vec<String> { l.split("//").next().unwrap_or("").split_whitespace().map(|w| w.trim_matches('"').to_ascii_lowercase()).collect() }

/// Put in front of the addons line by "Start without mods", so putting the line back leaves the file exactly as it was.
const OFF: &str = "//aimlock-off ";
fn is_addons(w: &[String]) -> bool { w.len() >= 2 && w[0] == "game" && w[1].replace('\\', "/") == "citadel/addons" }

/// Returns the text with addons switched off, or None if they already are.
pub fn hide_addons(t: &str) -> Res<Option<String>> {
    let n: String = t.split_inclusive('\n').flat_map(|l| [if is_addons(&words(l)) { OFF } else { "" }, l]).collect();
    Ok((n.len() != t.len()).then_some(n))
}

/// Returns the edited text if `citadel/addons` isn't a search path yet, or None if nothing needs doing. Deadlock takes the first folder in the list for its own and won't start from `addons`, where its default keys aren't, unless `Mod` and `Write` lines name the right one.
pub fn patch_gameinfo(t: &str) -> Res<Option<String>> {
    let lines: Vec<&str> = t.split_inclusive('\n').collect();
    let start = lines.iter().position(|l| words(l).first().is_some_and(|w| w == "searchpaths")).ok_or("gameinfo.gi has no SearchPaths section")?;
    let len = lines[start..].iter().position(|l| words(l).first().is_some_and(|w| w == "}")).ok_or("gameinfo.gi has an unfinished SearchPaths section")?;
    let sec = start..start + len;
    let w: Vec<_> = lines.iter().map(|l| words(l)).collect();
    let is = |i: usize, k: &str| w[i].len() >= 2 && w[i][0] == k && w[i][1] == "citadel";
    let need: Vec<_> = [("mod", "Mod"), ("write", "Write")].into_iter().filter(|k| !sec.clone().any(|i| is(i, k.0))).collect();
    let on = sec.clone().find(|i| is_addons(&w[*i]));
    if on.is_some() && need.is_empty() { return Ok(None); }
    let there = on.or_else(|| sec.clone().find(|i| lines[*i].starts_with(OFF)));
    let at = there.or_else(|| sec.clone().find(|i| is(*i, "game") || is(*i, "mod"))).ok_or("gameinfo.gi doesn't list the citadel folder")?;
    let bare = |l: &'_ str| l.strip_prefix(OFF).unwrap_or(l).to_string();
    let l = bare(lines[at]);
    let indent = &l[..l.len() - l.trim_start().len()];
    let eol = if l.ends_with("\r\n") { "\r\n" } else { "\n" };
    let mut out: String = lines[..at].iter().map(|l| bare(l)).collect();
    if there.is_some() { out.push_str(&l); } else { out.push_str(&format!("{indent}Game\t\t\t\tcitadel/addons{eol}")); }
    for (_, k) in need { out.push_str(&format!("{indent}{k}\t\t\t\tcitadel{eol}")); }
    out.extend(lines[at + there.is_some() as usize..].iter().map(|l| bare(l)));
    Ok(Some(out))
}

/// Makes sure addons load. Returns true if gameinfo.gi was changed. The backup beside it is the file as it was before Aimlock's first change, or before the first one since a game update.
pub fn ensure_gameinfo(citadel: &Path) -> Res<bool> { edit_gameinfo(citadel, patch_gameinfo) }
/// Switches addons off until `ensure_gameinfo` next runs.
pub fn without_addons(citadel: &Path) -> Res<bool> { edit_gameinfo(citadel, hide_addons) }
/// Whether "Start without mods" left addons switched off.
pub fn addons_hidden(citadel: &Path) -> bool { fs::read(citadel.join("gameinfo.gi")).is_ok_and(|b| b.windows(OFF.len()).any(|w| w == OFF.as_bytes())) }

/// The file, and its text with one character per byte, because it isn't guaranteed to be UTF-8.
pub(crate) fn gameinfo(citadel: &Path) -> Res<(Vec<u8>, String)> {
    let raw = fs::read(citadel.join("gameinfo.gi")).map_err(|e| format!("Can't read gameinfo.gi: {e}"))?;
    let t = raw.iter().map(|b| *b as char).collect();
    Ok((raw, t))
}
pub(crate) fn edit_gameinfo(citadel: &Path, edit: impl Fn(&str) -> Res<Option<String>>) -> Res<bool> {
    let (raw, t) = gameinfo(citadel)?;
    let Some(n) = edit(&t)? else { return Ok(false) };
    let io = |e: std::io::Error| format!("Can't update gameinfo.gi: {e}");
    let put = |to: &Path, b: &[u8]| { let tmp = citadel.join("gameinfo.gi.aimlock-tmp"); fs::write(&tmp, b).and_then(|_| fs::rename(&tmp, to)).map_err(io) };
    let backup = citadel.join("gameinfo.gi.aimlock-backup");
    if !backup.exists() || !t.lines().any(|l| l.starts_with(OFF) || is_addons(&words(l))) { put(&backup, &raw)?; }
    put(&citadel.join("gameinfo.gi"), &n.chars().map(|c| c as u8).collect::<Vec<_>>())?;
    Ok(true)
}

/// Runs a program that comes with Windows, without a console window flashing up.
pub(crate) fn windows_tool(name: &str) -> std::process::Command {
    let mut c = std::process::Command::new(std::env::var_os("SystemRoot").map_or_else(|| name.into(), |r| Path::new(&r).join("System32").join(name).into_os_string()));
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.stdin(std::process::Stdio::null());
    c
}
/// Whether Deadlock is open. Its packs can't be moved then.
pub fn running() -> bool {
    windows_tool("tasklist.exe").args(["/NH", "/FO", "CSV", "/FI", "IMAGENAME eq deadlock.exe"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("\"deadlock.exe\""))
}

/// Puts a file in the Recycle Bin. Windows asks first when it's too big for the bin or the drive has none.
#[cfg(windows)]
pub(crate) fn recycle(p: &Path) -> Res<()> {
    use {std::os::windows::ffi::OsStrExt, windows_sys::Win32::UI::Shell::*};
    // Only a full path goes to the bin. Any other is deleted for good.
    let from: Vec<u16> = std::path::absolute(p).map_err(|e| e.to_string())?.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut o: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    (o.wFunc, o.pFrom, o.fFlags) = (FO_DELETE, from.as_ptr(), (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT | FOF_NOERRORUI) as u16);
    let e = unsafe { SHFileOperationW(&mut o) };
    if o.fAnyOperationsAborted != 0 { return Err("it was cancelled.".into()); }
    if e != 0 || p.exists() { return Err(format!("Windows couldn't move it to the Recycle Bin (error {e}).")); }
    Ok(())
}
#[cfg(not(windows))]
pub(crate) fn recycle(p: &Path) -> Res<()> { fs::remove_file(p).map_err(|e| e.to_string()) }

#[cfg(windows)]
pub fn launch(uri: &str) {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (o, u) = (w("open"), w(uri));
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), o.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
}
#[cfg(not(windows))]
pub fn launch(_: &str) {}
