use aimlock::{audio, crosshair::Crosshair, kv3::{self, V}, mods, pack::{Comp, Config, Detail, Game, MapTheme, Sky}, res::{self, Resource}, skin::{Edits, Side, Skin}, steam, tex::{self, Adjust}, tune, vpk::{self, Vpk}};
use std::path::Path;

fn game() -> Option<Vpk> { Vpk::open(Path::new(&std::env::var("AIMLOCK_GAME").ok()?)).ok() }

#[test]
fn sky_block_decodes_to_requested_colour() {
    for c in [[0f32, 0., 0.], [0.35, 0.02, 0.1], [1., 0.5, 0.25], [0.01, 0.3, 0.9]] {
        let mut img = [0u32; 16];
        texture2ddecoder::decode_bc6_block_unsigned(&tex::bc6h_flat(c), &mut img);
        for (i, sh) in [16, 8, 0].iter().enumerate() {
            let got = (img[5] >> sh & 255) as f32 / 255.;
            assert!((got - c[i]).abs() < 0.03, "{c:?} channel {i}: {got}");
        }
    }
}

#[test]
fn recolour_keeps_shape() {
    let Some(v) = game() else { return };
    let mut n = 0;
    for k in v.names().filter(|k| k.ends_with(".vtex_c") && k.starts_with("models/")) {
        let Ok(b) = v.read(k) else { continue };
        let r = Resource::parse(&b).unwrap();
        let d = r.block(b"DATA").unwrap();
        if d[26] != 20 { continue; }
        let o = tex::recolour_alpha(&b, [10, 200, 90]).unwrap();
        let r2 = Resource::parse(&o).unwrap();
        let e = r2.block(b"DATA").unwrap();
        if e[26] != 2 { continue; }
        let dim = |d: &[u8]| (u16::from_le_bytes([d[20], d[21]]) as usize, u16::from_le_bytes([d[22], d[23]]) as usize);
        let ((w, h), (w2, h2)) = (dim(d), dim(e));
        let size = |w: usize, h: usize| w.div_ceil(4) * h.div_ceil(4) * 16;
        let (mut a, mut c) = (vec![0u32; w * h], vec![0u32; w2 * h2]);
        texture2ddecoder::decode_bc7(&r.stream[r.stream.len() - size(w, h)..], w, h, &mut a).unwrap();
        texture2ddecoder::decode_bc3(&r2.stream[r2.stream.len() - size(w2, h2)..], w2, h2, &mut c).unwrap();
        let s = w / w2;
        let mut err = 0f64;
        for y in 0..h2 { for x in 0..w2 {
            let mut m = 0; for j in 0..s { for i in 0..s { m += a[(y * s + j) * w + x * s + i] >> 24; } }
            err += ((m / (s * s) as u32) as f64 - (c[y * w2 + x] >> 24) as f64).abs();
        } }
        err /= (w2 * h2) as f64;
        assert!(err < 8., "{k}: alpha is off by {err}");
        let want = [10u32, 200, 90]; for (i, sh) in [16, 8, 0].iter().enumerate() { assert!((c[0] >> sh & 255).abs_diff(want[i]) < 9, "{k}: colour is off"); }
        n += 1;
        if n > 60 { break; }
    }
    println!("{n} textures"); assert!(n > 10);
}

fn tone(path: &str, f: f32, silence: f32) {
    let mut s = vec![[0i16; 2]; (silence * 44100.) as usize];
    s.extend((0..22050).map(|i| [((i as f32 * f * std::f32::consts::TAU / 44100.).sin() * 12000.) as i16; 2]));
    std::fs::write(path, audio::wav(&s)).unwrap();
}
fn freq(s: &[[i16; 2]]) -> f32 { let z = s.windows(2).filter(|w| w[0][0] < 0 && w[1][0] >= 0).count(); z as f32 * 44100. / s.len() as f32 }

#[test]
fn sounds_trim_pitch_and_volume() {
    let p = std::env::temp_dir().join("aimlock_tone.wav"); let p = p.to_str().unwrap();
    tone(p, 440., 0.25);
    let h = |volume, pitch, trim| audio::render(&audio::Hit { path: p.into(), volume, pitch, trim }).unwrap();
    let a = h(1., 0., true);
    assert!((a.len() as i32 - 22050).abs() < 200, "trimmed length {}", a.len());
    assert!((h(1., 0., false).len() as i32 - 33075).abs() < 10);
    assert!((freq(&a) - 440.).abs() < 5.);
    assert!((freq(&h(1., 12., true)) - 880.).abs() < 8.);
    assert!((freq(&h(1., -12., true)) - 220.).abs() < 5.);
    let pk = |s: &[[i16; 2]]| s.iter().map(|x| x[0].unsigned_abs()).max().unwrap() as f32;
    assert!((pk(&h(0.5, 0., true)) / pk(&a) - 0.5).abs() < 0.02 && (pk(&h(2., 0., true)) / pk(&a) - 2.).abs() < 0.05);
}

#[test]
fn damaged_sounds_are_refused() {
    let p = std::env::temp_dir().join("aimlock_damaged.wav");
    let try_it = |b: &[u8]| { std::fs::write(&p, b).unwrap(); audio::render(&audio::Hit { path: p.to_str().unwrap().into(), ..Default::default() }) };
    let good = audio::wav(&[[9000, -9000]; 500]);
    assert!(try_it(&good).is_ok());
    let mut b = good.clone();
    b[24..28].fill(0);
    assert!(try_it(&b).unwrap_err().contains("damaged"));
    // Found behind junk, and behind another chunk, just the same.
    assert!(try_it(&[&[7; 5000][..], &b].concat()).unwrap_err().contains("damaged"));
    assert!(try_it(&[&b[..12], b"LIST\x04\0\0\0abcd", &b[12..]].concat()).unwrap_err().contains("damaged"));
    // Any other wrong byte in the header is an error or a sound, never a crash.
    for i in 0..44 { for x in [0, 1, 2, 3, 127, 128, 254, 255] { let mut b = good.clone(); b[i] = x; let _ = try_it(&b); } }
    for i in (4..44).step_by(2) { for x in [[0; 2], [255; 2]] { let mut b = good.clone(); b[i..i + 2].copy_from_slice(&x); let _ = try_it(&b); } }
}

#[test]
fn compiled_sound_is_complete() {
    let Some(v) = game() else { return };
    let k = "sounds/hit_indicators/damage_send_crit_01.vsnd_c";
    let pcm: Vec<[i16; 2]> = (0..9000).map(|i| [(i % 300) as i16 * 50; 2]).collect();
    let b = audio::compile(&v.read(k).unwrap(), &pcm).unwrap();
    std::fs::write(std::env::temp_dir().join("aimlock.vsnd_c"), &b).unwrap();
    let r = Resource::parse(&b).unwrap();
    assert_eq!(r.stream.len(), 36000);
    let c = r.kv(b"CTRL").unwrap();
    assert_eq!(c.get("m_vSound").unwrap().get("m_nFormat").unwrap().str(), Some("PCM16"));
}

#[test]
fn gameinfo_gets_addons_once() {
    let t = "\"GameInfo\"\r\n{\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame_Language\tcitadel_*LANGUAGE*\r\n\t\t\tMod\tcitadel\r\n\t\t\tGame\tcitadel\r\n\t\t}\r\n\t}\r\n}\r\n";
    let n = steam::patch_gameinfo(t).unwrap().unwrap();
    assert!(n.find("citadel/addons").unwrap() < n.find("Mod\tcitadel").unwrap());
    assert!(!n.replace("\r\n", "").contains('\n'));
    assert_eq!(steam::patch_gameinfo(&n).unwrap(), None);
    assert!(steam::patch_gameinfo("nothing").is_err());
    // Playing without mods and then with them again leaves the file as it was.
    let off = steam::hide_addons(&n).unwrap().unwrap();
    assert_eq!(steam::hide_addons(&off).unwrap(), None);
    assert_eq!(steam::patch_gameinfo(&off).unwrap().unwrap(), n);
    // Deadlock won't start with addons first in the list unless its own folder is named too. Files an older Aimlock left without those lines are repaired.
    let list = |t: &str| t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| l.contains("citadel") || l == "Game core").collect::<Vec<_>>();
    let want = ["Game_Language citadel_*LANGUAGE*", "Game_LowViolence citadel_lv", "Game citadel/addons", "Mod citadel", "Write citadel", "Game citadel", "Game core"];
    for eol in ["\n", "\r\n"] {
        let valve = "FileSystem\n{\n\tSearchPaths\n\t{\n\t\t// Optional paths.\n\t\tGame_Language\tcitadel_*LANGUAGE*\n\t\tGame_LowViolence\tcitadel_lv\n\n\t\tGame\tcitadel\n\t\tGame\tcore\n\t}\n}\n".replace('\n', eol);
        let old = valve.replace("\t\tGame\tcitadel\r", "\t\tGame\t\t\t\tcitadel/addons\r\n\t\tGame\tcitadel\r").replace("\t\tGame\tcitadel\n", "\t\tGame\t\t\t\tcitadel/addons\n\t\tGame\tcitadel\n");
        let old_off = steam::hide_addons(&old).unwrap().unwrap();
        let fixed = steam::patch_gameinfo(&valve).unwrap().unwrap();
        assert_eq!(list(&fixed), want);
        for t in [&old, &old_off] { assert_eq!(steam::patch_gameinfo(t).unwrap().unwrap(), fixed); }
        assert_eq!(steam::patch_gameinfo(&fixed).unwrap(), None);
        assert_eq!(steam::patch_gameinfo(&steam::hide_addons(&fixed).unwrap().unwrap()).unwrap().unwrap(), fixed);
        assert_eq!(fixed.matches('\n').count(), fixed.matches(eol).count());
    }
    // The backup stays Valve's file however often addons go off and on, until an update brings a new one.
    let d = std::env::temp_dir().join("aimlock_gameinfo"); std::fs::create_dir_all(&d).unwrap();
    let (p, b) = (d.join("gameinfo.gi"), d.join("gameinfo.gi.aimlock-backup")); let _ = std::fs::remove_file(&b);
    std::fs::write(&p, t).unwrap();
    for _ in 0..2 { assert!(steam::ensure_gameinfo(&d).unwrap() && steam::without_addons(&d).unwrap()); }
    assert_eq!(std::fs::read_to_string(&b).unwrap(), t);
    let new = t.replace("FileSystem", "NewSystem");
    std::fs::write(&p, &new).unwrap();
    assert!(steam::ensure_gameinfo(&d).unwrap());
    assert_eq!(std::fs::read_to_string(&b).unwrap(), new);
    std::fs::remove_dir_all(&d).unwrap();
    if let Ok(g) = std::env::var("AIMLOCK_GAME") {
        let real: String = std::fs::read(Path::new(&g).with_file_name("gameinfo.gi")).unwrap().iter().map(|b| *b as char).collect();
        assert_eq!(steam::patch_gameinfo(&real).unwrap(), None); // this PC already has addons enabled
        let off = real.lines().filter(|l| !l.contains("citadel/addons")).collect::<Vec<_>>().join("\n");
        assert!(steam::patch_gameinfo(&off).unwrap().unwrap().contains("citadel/addons"));
    }
}

#[test]
fn fps_settings_leave_the_rest_of_gameinfo_alone() {
    let ids = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<std::collections::BTreeSet<_>>();
    let all = ids(&tune::SETTINGS.iter().map(|s| s.id).collect::<Vec<_>>());
    for eol in ["\n", "\r\n"] {
        let t = "\"GameInfo\"\n{\n\tFileSystem\n\t{\n\t\t// Deadlock Mod Manager - Start\n\t\t// Deadlock Mod Manager - End\n\t}\n\tConVars\n\t{\n\t\t// CompLock Pack Builder\n\t\t\"r_grass_quality\" \"0\"\n\t\t\"rope_collide\" \"0\"\n\t\t// \"cl_disable_ragdolls\" \"true\"\n\t\t\"rate\"\n\t\t{\n\t\t\t\"min\" \"98304\"\n\t\t}\n\t}\n\tAfter\n\t{\n\t}\n}\n".replace('\n', eol);
        let state = |t: &str, id: &str| { let s = tune::shown(t).unwrap().into_iter().find(|s| s.id == id).unwrap(); (s.on, s.owner) };
        assert_eq!((state(&t, "grass"), state(&t, "ropes"), state(&t, "bodies")), ((false, Some("CompLock")), (false, None), (false, None)));
        let n = tune::patch(&t, &all).unwrap().unwrap();
        // Written once each, inside ConVars, and never over another tool's line.
        for (k, times) in [("r_grass_quality", 1), ("rope_collide", 1), ("rope_subdiv", 1), ("r_morphing_enabled", 1)] { assert_eq!(n.matches(&format!("\"{k}\"")).count(), times, "{k}"); }
        let at = n.find("rope_subdiv").unwrap();
        assert!(at > n.find("98304").unwrap() && at < n.find("After").unwrap());
        assert_eq!(n.matches('\n').count(), n.matches(eol).count());
        assert_eq!((state(&n, "ropes"), state(&n, "bodies"), state(&n, "grass")), ((true, None), (true, None), (false, Some("CompLock"))));
        assert_eq!(tune::patch(&n, &all).unwrap(), None);
        // Fewer settings, then none, which leaves the file as it was.
        let few = tune::patch(&n, &ids(&["fog"])).unwrap().unwrap();
        assert_eq!((state(&few, "fog").0, state(&few, "ropes").0), (true, false));
        assert_eq!(tune::patch(&few, &ids(&[])).unwrap().unwrap(), t);
        assert_eq!(tune::patch(&t, &ids(&["grass", "not-a-setting"])).unwrap(), None);
        let half = n.lines().filter(|l| !l.contains("settings - end")).collect::<Vec<_>>().join("\n");
        assert!(tune::patch(&half, &all).is_err() && tune::shown(&half).is_err());
    }
    assert!(tune::patch("\"GameInfo\"\n{\n}\n", &all).is_err() && tune::patch("ConVars\n{\n", &all).is_err());
    let Ok(g) = std::env::var("AIMLOCK_GAME") else { return };
    let citadel = Path::new(&g).parent().unwrap();
    let real: String = std::fs::read(citadel.join("gameinfo.gi")).unwrap().iter().map(|b| *b as char).collect();
    let bare = tune::patch(&real, &ids(&[])).unwrap().unwrap_or(real);
    let n = tune::patch(&bare, &all).unwrap().unwrap();
    assert!(tune::shown(&n).unwrap().iter().all(|s| s.on != s.owner.is_some()));
    assert_eq!(tune::patch(&n, &ids(&[])).unwrap().unwrap(), bare);
}

#[test]
fn autoexec_keeps_the_first_file_and_its_line_ends() {
    let d = std::env::temp_dir().join("aimlock_autoexec"); let _ = std::fs::remove_dir_all(&d);
    let p = d.join("cfg").join("autoexec.cfg");
    let new = || { let a = tune::autoexec(&d).unwrap(); (a.text, a.old) };
    assert_eq!(new(), (String::new(), None));
    tune::save_autoexec(&d, "fps_max 0\n").unwrap();
    assert_eq!((std::fs::read_to_string(&p).unwrap(), new().1), ("fps_max 0\r\n".into(), None));
    std::fs::write(&p, "a 1\nb 2\n").unwrap();
    for t in ["a 2\n", "a 3\r\nb 4"] { tune::save_autoexec(&d, t).unwrap(); }
    assert_eq!(new(), ("a 3\nb 4".into(), Some("a 1\nb 2\n".into())));
    std::fs::write(&p, [b'/', b'/', 0xe9]).unwrap();
    assert!(tune::autoexec(&d).is_err() && tune::save_autoexec(&d, "x").is_err());
    assert_eq!(std::fs::read(&p).unwrap(), [b'/', b'/', 0xe9]);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn autoexec_lines_deadlock_doesnt_know_are_found() {
    let d = std::env::temp_dir().join("aimlock_names"); let _ = std::fs::remove_dir_all(&d);
    let bin = d.join("citadel").join("bin").join("win64"); std::fs::create_dir_all(&bin).unwrap();
    assert!(tune::Names::read(&d.join("citadel")).is_err());
    std::fs::write(bin.join("client.dll"), b"\0fps_max\0\xff\x01bind\0alias\0attack\0ConVars\0Volume\0").unwrap();
    let n = tune::Names::read(&d.join("citadel")).unwrap();
    let t = "\u{feff}FPS_MAX \"0\" // gone 1\nold_thing 1\n// old_thing\n\nbind \"x\" \"gone; +attack\"\n\"gone\" 1; volume 1\ngone 1; old_thing 2\nConVars\n{\nalias go \"gone\"\ngo\n+attack\n}\nfps_maxx 1";
    assert_eq!(n.unknown(t), [1, 6, 7, 8, 12, 13]);
    std::fs::remove_dir_all(&d).unwrap();
    let Ok(g) = std::env::var("AIMLOCK_GAME") else { return };
    let time = std::time::Instant::now();
    let n = tune::Names::read(Path::new(&g).parent().unwrap()).unwrap();
    println!("names read in {:?}", time.elapsed());
    assert_eq!(n.unknown("fps_max 0\nfps_max_ui 1\ncl_showfps 1\nengine_no_focus_sleep 0\nsnd_mute_losefocus 1\ncl_hud_telemetry_frametime_show 2\ncl_hud_telemetry_ping_show 2\nbind x y\nexec z\nmat_queue_mode_nope 2"), [9]);
}

#[test]
fn mods_turn_on_off_and_change_order() {
    let d = std::env::temp_dir().join("aimlock_mods"); let _ = std::fs::remove_dir_all(&d);
    let (a, new) = (d.join("addons"), d.join("new")); for x in [&a, &new] { std::fs::create_dir_all(x).unwrap(); }
    let pack = |p: &Path, files: &[&str], fill: u8| vpk::write(p, &files.iter().map(|f| (f.to_string(), vec![fill; 9])).collect()).unwrap();
    pack(&a.join("pak03_dir.vpk"), &["sounds/a.vsnd_c", "maps/x.vpk", "modinfo.json"], 1);
    pack(&a.join("pak05_dir.vpk"), &["sounds/b.vsnd_c", "modinfo.json"], 2);
    std::fs::write(a.join("complock.json"), format!(r#"{{"files":{{"pak05_dir.vpk":{{"src":"hud.vpk","size":{}}}}}}}"#, std::fs::metadata(a.join("pak05_dir.vpk")).unwrap().len())).unwrap();
    // Two versions of one mod, plus a pack that goes with either.
    for (n, f, v) in [("a", "sounds/a.vsnd_c", 3), ("b", "sounds/a.vsnd_c", 4), ("c", "panorama/c.vxml_c", 5)] { pack(&new.join(format!("{n}_dir.vpk")), &[f], v); }
    let zip = d.join("Ünï mod.zip");
    if cfg!(windows) { assert!(std::process::Command::new("C:\\Windows\\System32\\tar.exe").args(["-a", "-cf"]).arg(&zip).arg("-C").arg(&d).arg("new").status().unwrap().success()); }
    let list = || mods::scan(&d, &[]).unwrap().0;
    let on = || list().into_iter().filter_map(|i| Some((i.slot?, i.name))).collect::<Vec<_>>();
    let first = list();
    assert_eq!((first[0].name.as_str(), first[0].owner, first[0].kinds.clone()), ("pak03", None, vec!["Sounds", "Map"]));
    assert_eq!((first[1].name.as_str(), first[1].owner), ("hud", Some("CompLock")));
    assert!(first[1].loses.is_empty()); // Both have a label file, which isn't a clash.
    if !cfg!(windows) { return; }
    let ids = mods::add(&d, &zip, "Mod", None, None).unwrap();
    assert_eq!(on().into_iter().map(|x| x.0).collect::<Vec<_>>(), [3, 5, 6]);
    assert_eq!(list().iter().filter(|i| i.slot.is_none()).map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Mod (b)", "Mod (c)"]);
    assert_eq!(list().iter().find(|i| i.id == ids[0]).unwrap().loses, [(first[0].id.clone(), 1)]);
    // Moving one to the front leaves CompLock's pack alone.
    let by = |n: &str| list().into_iter().find(|i| i.name == n).unwrap().id;
    let want = [by("Mod (a)"), by("pak03"), by("hud"), by("Mod (c)")];
    mods::arrange(&d, &want).unwrap();
    assert_eq!(on(), [(1, "Mod (a)".to_string()), (3, "pak03".into()), (5, "hud".into()), (6, "Mod (c)".into())]);
    // CompLock's pack can't be moved or deleted, even if it's asked for.
    mods::profile(&d, "All", true).unwrap();
    mods::arrange(&d, &[]).unwrap();
    assert_eq!(on(), [(5, "hud".to_string())]);
    assert!(mods::delete(&d, &want[2..3], false).is_err());
    assert_eq!(list().len(), 5);
    let (_, p) = mods::scan(&d, &[]).unwrap();
    mods::arrange(&d, &p[0].on).unwrap();
    assert_eq!(on().len(), 4);
    // A pack in use stays put, and so does everything else.
    let before = on();
    {
        use std::os::windows::fs::OpenOptionsExt;
        let n = before.iter().find(|m| m.1 == "Mod (c)").unwrap().0;
        let _held = std::fs::OpenOptions::new().read(true).share_mode(1).open(a.join(format!("pak{n:02}_dir.vpk"))).unwrap();
        assert!(mods::arrange(&d, &[]).unwrap_err().contains("Nothing was changed"));
    }
    assert_eq!(on(), before);
    // An update takes the old version's place, in the order and in profiles.
    pack(&new.join("a2_dir.vpk"), &["sounds/a.vsnd_c"], 9);
    let id = mods::add(&d, &new.join("a2_dir.vpk"), "Mod 2", None, Some(&want[0])).unwrap();
    assert_eq!(on()[0].1, "Mod 2");
    assert!(new.join("a2_dir.vpk").is_file());
    assert_eq!(mods::scan(&d, &[]).unwrap().1[0].on[0], id[0]);
    // Adding one that's already on doesn't change the order.
    let before = on();
    mods::add(&d, &new.join("a2_dir.vpk"), "Mod 2", None, None).unwrap();
    assert_eq!(on(), before);
    mods::delete(&d, &id, false).unwrap();
    assert!(!on().iter().any(|m| m.1 == "Mod 2") && list().len() == 4);
    mods::delete(&d, &list().into_iter().filter(|i| i.name.starts_with("Mod (")).map(|i| i.id).collect::<Vec<_>>(), false).unwrap();
    // An update to a download with several packs replaces them all, and the version that was on stays on. A rename survives adding the same file again.
    let from = |file| Some(mods::From { id: 7, file, ..Default::default() });
    let ids = mods::add(&d, &zip, "Set", from(1), None).unwrap();
    let id = |n: &str| list().into_iter().find(|i| i.name == n).unwrap().id;
    mods::rename(&d, &ids, "Mine").unwrap();
    mods::add(&d, &zip, "Set", from(1), None).unwrap();
    let (b, c) = (id("Mine (b)"), id("Mine (c)"));
    mods::arrange(&d, &[b.clone(), id("hud"), c.clone()]).unwrap();
    mods::profile(&d, "Set", true).unwrap();
    for (n, f, v) in [("a", "sounds/a.vsnd_c", 13), ("b", "sounds/a.vsnd_c", 14), ("c", "panorama/c.vxml_c", 15)] { pack(&new.join(format!("{n}_dir.vpk")), &[f], v); }
    std::fs::remove_file(new.join("a2_dir.vpk")).unwrap();
    std::fs::remove_file(&zip).unwrap();
    assert!(std::process::Command::new("C:\\Windows\\System32\\tar.exe").args(["-a", "-cf"]).arg(&zip).arg("-C").arg(&d).arg("new").status().unwrap().success());
    let fresh = mods::add(&d, &zip, "Set", from(2), Some(&b)).unwrap();
    assert!(on().iter().any(|m| m.1 == "Set (b)") && !on().iter().any(|m| m.1 == "Set (a)"));
    assert!(!list().iter().any(|i| ids.contains(&i.id)), "the old packs are gone");
    assert_eq!(list().iter().filter(|i| i.from == from(2)).count(), 3);
    assert!(mods::scan(&d, &[]).unwrap().1.iter().find(|p| p.name == "Set").unwrap().on.iter().all(|i| fresh.contains(i)));
    // Reinstalling puts a damaged file back where it is, and nothing moves.
    let (order, torn) = (on(), mods::find(&d, &fresh[0]).unwrap());
    let whole = std::fs::read(&torn).unwrap();
    let mut bytes = whole.clone(); *bytes.last_mut().unwrap() ^= 255;
    std::fs::write(&torn, &bytes).unwrap();
    assert_eq!(mods::add(&d, &zip, "Set", from(2), Some(&fresh[0])).unwrap(), fresh);
    assert!(std::fs::read(&torn).unwrap() == whole, "the file is as it came");
    assert_eq!(on(), order);
    assert!(list().iter().filter(|i| i.from == from(2)).all(|i| i.added > 0));
    // One picture serves every pack of a download, and goes with the last of them. Its name can't lead out of the folder.
    let shots = d.join("aimlock/pictures");
    std::fs::create_dir_all(&shots).unwrap();
    std::fs::write(shots.join("mod-7"), b"picture").unwrap();
    assert_eq!(list().iter().filter(|i| i.picture.as_deref() == Some("mod-7")).count(), 3);
    assert_eq!(mods::picture(&d, "mod-7").unwrap(), b"picture");
    // A sensitive one keeps its mark, so the page can hide it.
    std::fs::write(shots.join("mod-7-covered"), b"covered").unwrap();
    assert!(list().iter().filter(|i| i.from == from(2)).all(|i| i.picture.as_deref() == Some("mod-7-covered")));
    assert_eq!(mods::picture(&d, "mod-7-covered").unwrap(), b"covered");
    for n in ["", "mod-8", "../library.json", "..\\library.json", "C:mod-7"] { assert!(mods::picture(&d, n).is_none(), "{n}"); }
    // So do its other pictures and its details, and another mod's stay.
    let kept = d.join("aimlock/details");
    std::fs::create_dir_all(&kept).unwrap();
    assert!(mods::details(&d, 7, false).is_none() && !list().iter().any(|i| i.kept));
    std::fs::write(kept.join("mod-7.json"), "[").unwrap();
    assert!(mods::details(&d, 7, false).is_none(), "a damaged file counts as none");
    let pic = |n| serde_json::json!({ "_sBaseUrl": "https://images.gamebanana.com/x", "_sFile530": n });
    std::fs::write(kept.join("mod-7.json"), serde_json::json!({ "at": 5, "about": { "_sName": "Set", "_aPreviewMedia": { "_aImages": [pic("a"), pic("b"), pic("c")] } }, "log": { "_aRecords": [] } }).to_string()).unwrap();
    for n in ["mod-7-2", "mod-70", "mod-70-1", "sound-7"] { std::fs::write(shots.join(n), b"x").unwrap(); }
    let it = mods::details(&d, 7, false).unwrap();
    assert_eq!((it.at, it.about["_sName"].as_str(), it.shots), (5, Some("Set"), vec!["mod-7-covered".to_string(), "mod-7-2".into()]));
    assert!(mods::details(&d, 7, true).is_none(), "sounds are numbered separately");
    assert_eq!(list().iter().filter(|i| i.kept).count(), 3);
    for (left, i) in fresh.iter().enumerate() { assert!(shots.join("mod-7").is_file() && kept.join("mod-7.json").is_file(), "{left}"); mods::delete(&d, &[i.clone()], false).unwrap(); }
    assert!(["mod-7", "mod-7-covered", "mod-7-2"].iter().all(|n| !shots.join(n).exists()) && !kept.join("mod-7.json").exists());
    assert!(["mod-70", "mod-70-1", "sound-7"].iter().all(|n| shots.join(n).is_file()));
    std::fs::write(d.join("bad.zip"), b"nothing").unwrap();
    assert!(mods::add(&d, &d.join("bad.zip"), "x", None, None).is_err());
    assert!(!d.join("aimlock/unpacking").exists());
    std::fs::remove_dir_all(&d).unwrap();
}

/// One download can hold a skin and extras that go on top of it. They're one mod with options, not a mod each.
#[test]
fn a_download_with_options_is_one_mod() {
    if !cfg!(windows) { return; }
    let d = std::env::temp_dir().join("aimlock_options"); let _ = std::fs::remove_dir_all(&d);
    let new = d.join("new"); std::fs::create_dir_all(d.join("addons")).unwrap();
    let body: Vec<String> = (0..8).map(|n| format!("models/heroes/cat/{n}.vmat_c")).collect();
    let pack = |dir: &str, n: u32, files: &[String], fill: u8| {
        std::fs::create_dir_all(new.join(dir)).unwrap();
        vpk::write(&new.join(dir).join(format!("pak{n}_dir.vpk")), &files.iter().map(|f| (f.clone(), vec![fill; 9])).collect()).unwrap();
    };
    let extra = |f: &str| [body[0].clone(), body[1].clone(), format!("models/heroes/cat/{f}.vmat_c")];
    let zip = d.join("cat.zip");
    let fill = |by: u8| {
        pack("1 Hands - Gloves", 86, &extra("gloves"), by + 1);
        pack("1 Hands - Paws (soft)", 85, &extra("paws"), by + 2);
        pack("1 Sounds", 87, &["sounds/cat.vsnd_c".into()], by + 3);
        pack("4 Base", 81, &body, by);
        let _ = std::fs::remove_file(&zip);
        assert!(std::process::Command::new("C:\\Windows\\System32\\tar.exe").args(["-a", "-cf"]).arg(&zip).arg("-C").arg(&d).arg("new").status().unwrap().success());
    };
    fill(10);
    let list = || mods::scan(&d, &[]).unwrap().0;
    let item = |part: &str| list().into_iter().find(|i| i.part == part).unwrap();
    let on = || list().into_iter().filter(|i| i.slot.is_some()).map(|i| i.part).collect::<Vec<_>>();
    let from = |file| Some(mods::From { id: 7, file, ..Default::default() });
    let ids = |parts: &[&str]| parts.iter().map(|p| item(p).id).collect::<Vec<_>>();
    mods::add(&d, &zip, "Cat", from(1), None).unwrap();
    // Only the skin itself goes on. The player picks the extras, which are called what the author called their folders.
    assert_eq!(on(), ["Base"]);
    let mut names: Vec<_> = list().into_iter().map(|i| (i.title, i.part, i.name)).collect(); names.sort();
    assert_eq!(names, ["Base", "Hands - Gloves", "Hands - Paws (soft)", "Sounds"].map(|p| ("Cat".to_string(), p.to_string(), format!("Cat ({p})"))));
    assert!(list().iter().all(|i| !i.set.is_empty() && i.set == list()[0].set));
    // Two that replace most of each other can't be on together. One that changes a bit of the skin goes on top of it.
    let (base, gloves, paws, sounds) = (item("Base"), item("Hands - Gloves"), item("Hands - Paws (soft)"), item("Sounds"));
    assert_eq!((&gloves.rivals, &paws.rivals), (&vec![paws.id.clone()], &vec![gloves.id.clone()]));
    assert_eq!((&gloves.over, &paws.over), (&vec![base.id.clone()], &vec![base.id.clone()]));
    assert!(base.rivals.is_empty() && base.over.is_empty() && sounds.rivals.is_empty() && sounds.over.is_empty());
    // Turning the mod off keeps the picks.
    mods::arrange(&d, &ids(&["Hands - Paws (soft)", "Base"])).unwrap();
    mods::arrange(&d, &[]).unwrap();
    let picks = || { let mut l: Vec<_> = list().into_iter().filter(|i| i.pick).map(|i| i.part).collect(); l.sort(); l };
    assert_eq!(picks(), ["Base", "Hands - Paws (soft)"]);
    // Adding it again, or updating it, keeps them too. Extras stay above the skin.
    mods::add(&d, &zip, "Cat", from(1), None).unwrap();
    assert_eq!(on(), ["Hands - Paws (soft)", "Base"]);
    mods::rename(&d, &list().into_iter().map(|i| i.id).collect::<Vec<_>>(), "Kitty").unwrap();
    fill(20);
    mods::add(&d, &zip, "Cat", from(2), Some(&item("Base").id)).unwrap();
    assert_eq!((on(), list().len()), (vec!["Hands - Paws (soft)".to_string(), "Base".into()], 4));
    // Added from this PC it's one mod as well.
    mods::delete(&d, &list().into_iter().map(|i| i.id).collect::<Vec<_>>(), false).unwrap();
    assert!(list().is_empty());
    mods::add(&d, &zip, "Cat", None, None).unwrap();
    assert!(list().iter().all(|i| !i.set.is_empty() && i.set == list()[0].set));
    // A list from before options had names of their own still works, and adding the mod again names them.
    let lib = d.join("aimlock/library.json");
    let old = list().into_iter().map(|i| format!(r#""{}":{{"name":"Cat (pak{})","from":{{"id":7,"file":2}}}}"#, i.id, match i.part.as_str() { "Base" => 81, "Sounds" => 87, "Hands - Gloves" => 86, _ => 85 })).collect::<Vec<_>>().join(",");
    std::fs::write(&lib, format!(r#"{{"packs":{{{old}}}}}"#)).unwrap();
    assert_eq!((item("pak81").title.as_str(), item("pak81").set == item("pak86").set), ("Cat", true));
    // So does GameBanana's list of what's in the download. A pack that isn't here is no problem, and names that fit two packs are left out.
    let set = item("pak81").set;
    assert!(mods::name_parts(&d, &set, "README.txt\npak81_dir.vpk\npak85_dir.vpk\n").is_err());
    assert!(mods::name_parts(&d, &set, "").is_err());
    mods::name_parts(&d, &set, "1 Bag/pak84_dir.vpk\r\n1 Hands - Gloves/pak86_dir.vpk\r\n1 Hands - Paws (soft)/pak85_dir.vpk\r\n1 Hands - Paws (soft)/pak85_001.vpk\r\n2 A/pak87_dir.vpk\r\n2 B/pak87_dir.vpk\r\n4 Base/pak81_dir.vpk\r\nREADME.txt\r\n").unwrap();
    let mut names: Vec<_> = list().into_iter().map(|i| (i.title, i.part)).collect(); names.sort();
    assert_eq!(names, ["Base", "Hands - Gloves", "Hands - Paws (soft)", "pak87"].map(|p| ("Cat".to_string(), p.to_string())));
    std::fs::write(&lib, format!(r#"{{"packs":{{{old}}}}}"#)).unwrap();
    mods::arrange(&d, &ids(&["pak86", "pak81"])).unwrap();
    mods::add(&d, &zip, "Cat", from(2), None).unwrap();
    assert_eq!(on(), ["Hands - Gloves", "Base"]);
    assert!(list().iter().all(|i| i.title == "Cat"));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn never_touches_other_packs() {
    let d = std::env::temp_dir().join("aimlock_slots"); let _ = std::fs::remove_dir_all(&d);
    let a = d.join("addons"); std::fs::create_dir_all(&a).unwrap();
    let mut f = std::collections::BTreeMap::new();
    f.insert("materials/x.vtex_c".to_string(), vec![1u8; 9]);
    aimlock::vpk::write(&a.join("pak01_dir.vpk"), &f).unwrap();
    std::fs::write(a.join("pak02_dir.vpk"), b"broken").unwrap();
    assert!(steam::installed(&d).is_none());
    assert_eq!(steam::target(&d).unwrap(), a.join("pak03_dir.vpk"));
    let files = f.keys().cloned().collect();
    assert_eq!(steam::conflicts(&d, &files), vec![(1, 1)]);
    f.insert(steam::MARKER.into(), b"{}".to_vec());
    aimlock::vpk::write(&a.join("pak03_dir.vpk"), &f).unwrap();
    assert_eq!(steam::target(&d).unwrap(), a.join("pak03_dir.vpk"));
    assert_eq!(steam::installed(&d).unwrap(), a.join("pak03_dir.vpk"));
    let mut other = f.clone(); other.remove(steam::MARKER);
    aimlock::vpk::write(&a.join("pak05_dir.vpk"), &other).unwrap();
    assert_eq!(steam::conflicts(&d, &files), vec![(1, 1), (5, 1)]);
    // A pack made under the app's old name is still recognised.
    f.remove(steam::MARKER);
    f.insert("deadtint.json".into(), b"{}".to_vec());
    aimlock::vpk::write(&a.join("pak03_dir.vpk"), &f).unwrap();
    assert_eq!(steam::installed(&d).unwrap(), a.join("pak03_dir.vpk"));
    // "Save pack as" may make a new file or replace our own pack, nothing else.
    steam::can_save(&a.join("pak03_dir.vpk")).unwrap();
    steam::can_save(&a.join("pak09_dir.vpk")).unwrap();
    for n in ["pak01_dir.vpk", "pak02_dir.vpk"] { assert!(steam::can_save(&a.join(n)).unwrap_err().contains(n)); }
}

/// Infernus's model has more than 64 blocks and lists its materials after them, so he was never coloured.
#[test]
fn finds_the_file_list_behind_many_blocks() {
    let mut r = aimlock::res::Resource::parse(&[16u32, 12, 8, 0].map(u32::to_le_bytes).concat()).unwrap();
    for _ in 0..90 { r.blocks.push((*b"MVTX", vec![7; 5])); }
    let names = std::collections::BTreeSet::from(["models/a/coat.vmat".to_string(), "models/b/hat.vmat".to_string()]);
    r.set_refs(&names);
    let b = r.build();
    assert_eq!(aimlock::res::refs(&b).unwrap().into_iter().collect::<std::collections::BTreeSet<_>>(), names);
    assert_eq!(aimlock::res::Resource::parse(&b).unwrap().blocks.len(), 91);
}

/// Exported by Deadlock itself with the crosshair left at its defaults.
const GAME_DEFAULT: &str = "DL.AQDAdYkfAQK4NAKGAgIOAQWik5vGAgIFZmFsc2UCDgEFxvj3.gYCBWZhbHNlAgoBBe2f6qYGAgEyAgsBBbTE1vMMAgIxNgIKAQXLpNHpBwIBNAIMAQXl3ZnSBAIDMC41AgoBBfOHp7YDAgExAgoBBffx1KAFAgEwAgwBBdbB3b4MAgMwLjcCCgEFksLJ8AkCATQCCwEE1eWHeQIDMC43AgoBBZ26.vcPAgEyAgoBBdzgptAPAgEwAgwBBdmyhakIAgMwLjcCDAEFnMH9hgECAzI1NQIMAQWBiICZBwIDMjU1AgwBBbOa8uMEAgMyNTUCCgEFmajT9wcCATACCgEF29DgoQMCATACCgEF7M.L6AUCATA=";
/// Exported by Deadlock: still, shorter, thicker and cyan.
const GAME_CYAN: &str = "DL.AQC1e7cEAQK4NAKCAgIOAQWik5vGAgIFZmFsc2UCDQEFxvj3.gYCBHRydWUCCgEF7Z_qpgYCATQCCgEFtMTW8wwCATYCCgEFy6TR6QcCATMCDAEF5d2Z0gQCAzAuNAIKAQXzh6e2AwIBMQIKAQX38dSgBQIBMAIMAQXWwd2.DAIDMC43AgoBBZLCyfAJAgE0AgsBBNXlh3kCAzAuNwIKAQWduvr3DwIBMgIKAQXc4KbQDwIBMAIMAQXZsoWpCAIDMC45AgoBBZzB_YYBAgEwAgwBBYGIgJkHAgMyNTUCDAEFs5ry4wQCAzI1NQIKAQWZqNP3BwIBMAIKAQXb0OChAwIBMAIKAQXsz4voBQIBMA==";
/// Leaves some settings out. This one and the next are test codes from github.com/deadlock-api/deadlock-api (MIT).
const PARTIAL: &str = "DL.AQDehwonAQK4NAJ_AgwBBeXdmdIEAgMwLjkCCgEF1sHdvgwCATECCgEFy6TR6QcCATICCgEF7Z_qpgYCATMCCwEFtMTW8wwCAjEwAgoBBfOHp7YDAgExAgoBBZLCyfAJAgEyAgwBBZzB_YYBAgMyNTUCCwEFgYiAmQcCAjQwAgsBBbOa8uMEAgI0MA==";
const COMPRESSED: &str = "DL.AQHL887tKLUv_WAFAJUGAKQKAQK4NAL.AQIOAQWik5vGAgIFZmFsc2XG.Pf6BgoBBe2f6qYGAgEyAgsBBbTE1vMMAgIxNsuk0ekHAgE05d2Z0gQCATDzh6e2AwIBMffx1KAF1sHdvgySwsnwCQIBNgIJAQTV5Yd5nbr69w8CATLc4KbQDwwBBdmyhakIAgMwLjecwf2GAQIBMoGIgJkHAgMyNTWzmvLjBDSZqNP3B9vQ4KED7M.L6AUCATASKOAmGN0BMOiEHgeaVmthWC_c41q_dnCyWaR3Ou754TAce2dFMQ==";

#[test]
fn crosshair_codes_match_the_game() {
    assert_eq!(Crosshair::default().encode(), GAME_DEFAULT);
    let c = Crosshair::decode(GAME_CYAN).unwrap();
    assert_eq!(c, Crosshair { pip_gap_static: true, pip_width: 4, pip_height: 6, pip_gap: 3, pip_opacity: 0.4, dot_outline_opacity: 0.9, colour: [0, 255, 255], ..Crosshair::default() });
    assert_eq!(c.encode(), GAME_CYAN);
}

#[test]
fn crosshair_codes_read_partial_and_compressed() {
    let c = Crosshair::decode(PARTIAL).unwrap();
    assert_eq!(c, Crosshair { pip_opacity: 0.9, pip_outline_opacity: 1., pip_gap: 2, pip_width: 3, pip_height: 10, dot_size: 2, colour: [255, 40, 40], ..Crosshair::default() });
    let c = Crosshair::decode(COMPRESSED).unwrap();
    assert_eq!(c, Crosshair { pip_opacity: 0., pip_outline_opacity: 0., dot_size: 6, dot_opacity: 1., colour: [2, 255, 242], ..Crosshair::default() });
    assert_eq!(Crosshair::decode(&c.encode()).unwrap(), c);
    // Chat and web pages wrap codes in other text.
    assert_eq!(Crosshair::decode(&format!(" mine: \r\n{COMPRESSED}\n enjoy")).unwrap(), c);
}

#[test]
fn bad_crosshair_codes_explain_themselves() {
    for (code, say) in [("", "no crosshair code"), ("hello", "no crosshair code"), ("DL.", "damaged"), ("DL.A", "damaged"), ("DL.!!!!", "damaged"), ("DL.AgDAdYkfAQK4NA==", "newer")] {
        let e = Crosshair::decode(code).unwrap_err();
        assert!(e.contains(say), "{code:?}: {e}");
    }
    // A valid code for some other setting, not a crosshair.
    assert!(Crosshair::decode("DL.AQDdaMzJAQK4NAIA").unwrap_err().contains("no crosshair in it"));
    // Every cut or changed character is refused, and never panics, which would close the app.
    for code in [GAME_CYAN, COMPRESSED] {
        let end = code.trim_end_matches('=').len();
        for i in 3..end {
            assert!(Crosshair::decode(&code[..i]).is_err(), "cut at {i}");
            let mut b = code.as_bytes().to_vec();
            b[i] = if b[i] == b'x' { b'y' } else { b'x' };
            let _ = Crosshair::decode(std::str::from_utf8(&b).unwrap());
        }
    }
    let mut b = GAME_CYAN.as_bytes().to_vec();
    b[60] = if b[60] == b'x' { b'y' } else { b'x' };
    assert!(Crosshair::decode(std::str::from_utf8(&b).unwrap()).unwrap_err().contains("damaged"));
}

/// Edges in pixels from the centre, measured in 1080p pictures of the two test codes.
#[test]
fn crosshair_parts_sit_where_the_game_draws_them() {
    let edges = |c: &str| Crosshair::decode(c).unwrap().parts(1080.).into_iter().filter(|p| p.opacity > 0.).map(|p| (p.centre[1] - p.size[1] / 2., p.centre[1] + p.size[1] / 2., p.border, p.round)).collect::<Vec<_>>();
    let red = edges(PARTIAL);
    for want in [(-18., -8., 0., false), (-19., -7., 1., false), (8., 18., 0., false), (7., 19., 1., false), (-1., 1., 0., true), (-3., 3., 2., true)] { assert!(red.contains(&want), "{want:?} missing from {red:?}"); }
    assert_eq!(red.len(), 10);
    let teal = edges(COMPRESSED);
    assert_eq!(teal, [(-5., 5., 2., true), (-3., 3., 0., true)]);
    // On a 4K screen the line runs from 30 to 50 pixels, two for each unit.
    let line = &Crosshair::decode(PARTIAL).unwrap().parts(2160.)[6];
    assert_eq!((line.centre, line.size), ([0., 20.], [3., 10.]));
}

#[test]
fn crosshair_edits_leave_no_stray_outlines() {
    let seen = |c: &Crosshair| c.parts(1080.).iter().filter(|p| p.opacity > 0.).count();
    let mut c = Crosshair::default();
    let edge = c.outline_opacity();
    c.set_dot(0., edge);
    assert_eq!(seen(&c), 8);
    c.set_lines(0., edge);
    assert_eq!(seen(&c), 0);
    // Going through zero and back brings the outline back.
    c.set_lines(1., edge);
    assert_eq!((seen(&c), c.outline_opacity()), (8, 0.7));
    c.set_outline(0.2);
    assert_eq!((c.pip_outline_opacity, c.dot_outline_opacity), (0.2, 0.));
    // A pasted code without an outline can be given one.
    c.pip_outline_border = 0;
    assert_eq!(c.outline_opacity(), 0.);
    c.set_outline(0.5);
    assert_eq!(c.outline_opacity(), 0.5);
}

#[test]
fn crosshair_starters_keep_the_colour() {
    for (n, s) in Crosshair::STARTERS {
        let mut c = s([0, 255, 255]);
        assert!(c.parts(1080.).iter().any(|p| p.opacity > 0. && (p.colour == [0, 255, 255] || n == "Game default")), "{n}");
        assert_eq!(Crosshair::decode(&c.encode()).unwrap(), c, "{n}");
        // A ring is all outline, so it has to follow the colour too. Other outlines stay black.
        c.set_colour([255, 0, 0]);
        assert_eq!((c.colour, c.outline), ([255, 0, 0], if n == "Ring" { [255, 0, 0] } else { [0; 3] }), "{n}");
    }
}

#[test]
fn crosshair_is_not_part_of_the_pack() {
    let old: Config = serde_json::from_str(r#"{"colour":[1,2,3]}"#).unwrap();
    assert_eq!((old.colour, old.crosshair), ([1, 2, 3], Crosshair::default()));
    let mut c = old.clone();
    c.crosshair.pip_gap = -4;
    c.presets.push(("Mine".into(), [9; 3]));
    assert!(c.same_pack(&old));
    assert_eq!(serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
    c.gun = 0.5;
    assert!(!c.same_pack(&old));
}

/// A small texture file in the game's layout, with every byte of a size set to that size's number.
fn texture(w: usize, h: usize, sizes: usize, flags: u8, extras: &[u32]) -> Vec<u8> {
    let mut d = vec![1, 0, flags, 0];
    d.extend([0; 16]);
    for x in [w as u16, h as u16, 1] { d.extend(x.to_le_bytes()); }
    d.extend([20, sizes as u8]);
    for x in [0, 8, extras.len() as u32] { d.extend(x.to_le_bytes()); }
    for t in extras { for x in [*t, 0, 0] { d.extend(x.to_le_bytes()); } }
    let mut f = vec![];
    for x in [32 + d.len() as u32, 12, 8, 1] { f.extend(x.to_le_bytes()); }
    f.extend(b"DATA");
    for x in [12u32, d.len() as u32, 0] { f.extend(x.to_le_bytes()); }
    f.extend(d);
    for m in (0..sizes).rev() { f.extend(vec![m as u8; (w >> m).max(1).div_ceil(4) * (h >> m).max(1).div_ceil(4) * 16]); }
    f
}
fn shrink(f: &[u8], max: usize) -> Option<Vec<u8>> { tex::shrink(f.len(), max, |n| Ok(f[..n.min(f.len())].to_vec())).unwrap() }
/// Width, height and number of stored sizes.
fn sizes(r: &Resource) -> (usize, usize, usize) { let d = r.block(b"DATA").unwrap(); (u16::from_le_bytes([d[20], d[21]]) as usize, u16::from_le_bytes([d[22], d[23]]) as usize, d[27] as usize) }

#[test]
fn shrinking_keeps_the_smaller_sizes() {
    let f = texture(512, 256, 7, 0, &[1, 3]);
    let s = Resource::parse(&shrink(&f, 128).unwrap()).unwrap();
    assert_eq!(sizes(&s), (128, 64, 5));
    assert_eq!(s.stream.len(), (32 * 16 + 16 * 8 + 8 * 4 + 4 * 2 + 2) * 16);
    assert!(s.stream[..32].iter().all(|x| *x == 6) && s.stream.ends_with(&[2; 32 * 16 * 16]));
    // Everything else in the header is left as the game made it.
    let (a, b) = (Resource::parse(&f).unwrap(), s.block(b"DATA").unwrap().clone());
    for (i, x) in a.block(b"DATA").unwrap().iter().enumerate() { assert!((20..24).contains(&i) || i == 27 || *x == b[i], "byte {i}"); }
    // The big sizes are never read from disk.
    let most = std::cell::Cell::new(0);
    let big = texture(2048, 2048, 10, 0, &[1]);
    tex::shrink(big.len(), 256, |n| { most.set(most.get().max(n)); Ok(big[..n.min(big.len())].to_vec()) }).unwrap().unwrap();
    assert!(most.get() < big.len() / 40, "read {} of {}", most.get(), big.len());
    // A texture that stops at a large size goes as low as it can.
    assert_eq!(sizes(&Resource::parse(&shrink(&texture(2048, 2048, 3, 0, &[1]), 4).unwrap()).unwrap()), (512, 512, 1));
}

#[test]
fn shrinking_leaves_unknown_layouts_alone() {
    assert!(shrink(&texture(256, 256, 7, 0, &[1]), 256).is_none(), "already small enough");
    assert!(shrink(&texture(2048, 2048, 1, 0, &[1]), 256).is_none(), "only one size");
    assert!(shrink(&texture(512, 512, 8, 0x10, &[1]), 256).is_none(), "cubemap");
    assert!(shrink(&texture(512, 512, 8, 0, &[1, 4]), 256).is_none(), "compressed sizes");
    assert!(shrink(&texture(512, 512, 0, 0, &[]), 256).is_none(), "no sizes");
    let mut odd = texture(512, 512, 8, 0, &[1]);
    odd.push(0);
    assert!(shrink(&odd, 256).is_none(), "more data than the header explains");
}

#[test]
fn texture_detail_is_part_of_the_pack() {
    let old: Config = serde_json::from_str(r#"{"recolour":false}"#).unwrap();
    assert!(old.is_empty() && old.detail == Detail::Game);
    let c = Config { detail: Detail::Potato, ..old.clone() };
    assert!(!c.is_empty() && !c.same_pack(&old));
    assert!(!c.same_pack(&Config { detail_heroes: true, ..c.clone() }));
    // The heroes switch does nothing until a detail level is picked.
    assert!(old.same_pack(&Config { detail_heroes: true, ..old.clone() }));
}

#[test]
fn texture_detail_only_shrinks() {
    let Some(v) = game() else { return };
    let citadel = std::path::PathBuf::from(std::env::var("AIMLOCK_GAME").unwrap()).parent().unwrap().to_path_buf();
    let g = Game::open(&citadel).unwrap();
    let build = |c: Config| { let mut f = g.build(&c, &citadel, &|_, _| {}).unwrap(); f.remove(steam::MARKER).unwrap(); f };
    let plain = Config { recolour: false, ..Config::default() };
    let check = |f: &std::collections::BTreeMap<String, Vec<u8>>, max: usize| for (n, b) in f {
        let (a, s) = (Resource::parse(&v.read(n).unwrap()).unwrap(), Resource::parse(b).unwrap());
        let ((w, h, m), (w2, h2, m2)) = (sizes(&a), sizes(&s));
        assert!(n.ends_with(".vtex_c") && m2 < m && (w2, h2) == ((w >> (m - m2)).max(1), (h >> (m - m2)).max(1)), "{n}: {w}x{h} to {w2}x{h2}");
        assert!(w2.max(h2) <= max || m2 == 1, "{n} is still {w2}x{h2}");
        assert!(a.stream.starts_with(&s.stream), "{n} is a different picture");
        assert!(!n.starts_with("materials/default/") && !n.starts_with("materials/particle/") && !n.starts_with("materials/ui/"), "{n} is shared");
    };
    let map = build(Config { detail: Detail::Potato, ..plain.clone() });
    check(&map, 256);
    assert!(map.len() > 1000 && !map.keys().any(|n| n.starts_with("models/heroes")), "{} files", map.len());
    let all = build(Config { detail: Detail::Potato, detail_heroes: true, ..plain.clone() });
    check(&all, 256);
    assert!(all.keys().filter(|n| n.starts_with("models/heroes")).count() > 500 && map.iter().all(|(n, b)| all.get(n) == Some(b)));
    // Flat keeps outlines, and anything players need to recognise.
    let flat = build(Config { detail: Detail::Flat, detail_heroes: true, ..plain.clone() });
    check(&flat, 256);
    // Heroes never go below Potato, wherever their textures are stored.
    let walls = build(Config { detail: Detail::Flat, ..plain.clone() });
    for (n, b) in flat.iter().filter(|(n, _)| !walls.contains_key(*n)) { assert!(all.get(n) == Some(b), "{n} went flat"); }
    let side = |f: &std::collections::BTreeMap<String, Vec<u8>>, p: &str| { let (n, b) = f.iter().find(|(n, _)| n.starts_with(p)).unwrap_or_else(|| panic!("{p} is missing")); let s = sizes(&Resource::parse(b).unwrap()); (n.clone(), s.0.max(s.1)) };
    assert_eq!(side(&flat, "materials/brick/brick_wall_indus_03b_color").1, 4);
    for n in ["materials/industrial/industrial_fence_chainlinks_01_", "materials/asphalt/asphalt_road_paint_overlay_01_color", "models/heroes_staging/haze/materials/haze_v2_color"] { assert_eq!(side(&flat, n).1, 256, "{n}"); }
    // Colours the user picked win; detail only fills in the rest.
    let themed = Config { map: MapTheme::DarkSlate, ..plain };
    let (a, b) = (build(themed.clone()), build(Config { detail: Detail::Potato, ..themed }));
    assert!(b.len() > a.len() && a.iter().all(|(n, x)| b.get(n) == Some(x)));
}

#[test]
fn mods_of_deadlock_mod_manager_stay_its_own() {
    let d = std::env::temp_dir().join("aimlock_dmm"); let _ = std::fs::remove_dir_all(&d);
    let (a, new) = (d.join("addons"), d.join("new")); for x in [&a, &new] { std::fs::create_dir_all(x).unwrap(); }
    for (n, v) in [("x", 1), ("y", 2)] { vpk::write(&new.join(format!("{n}_dir.vpk")), &[(format!("sounds/{n}.vsnd_c"), vec![v; 9])].into()).unwrap(); }
    std::fs::copy(new.join("x_dir.vpk"), a.join("pak02_dir.vpk")).unwrap();
    std::fs::copy(new.join("y_dir.vpk"), a.join("0_y_dir.vpk")).unwrap();
    std::fs::write(a.join(".dmm.json"), r#"{"mods":{"0":{"currentVpks":["pak02_dir.vpk"],"disabledVpks":["0_y_dir.vpk"]}}}"#).unwrap();
    let owners = || mods::scan(&d, &[]).unwrap().0.into_iter().map(|i| (i.id, i.owner)).collect::<Vec<_>>();
    let before = owners();
    assert!(before.len() == 2 && before.iter().all(|o| o.1 == Some("Deadlock Mod Manager")));
    // Adding or renaming one doesn't take it over, whether it's on or off.
    for n in ["x", "y"] { assert!(mods::add(&d, &new.join(format!("{n}_dir.vpk")), "Mine", None, None).unwrap_err().contains("Bring over")); }
    for (id, _) in &before { assert!(mods::rename(&d, &[id.clone()], "Mine").is_err()); }
    assert_eq!(owners(), before);
    // Bringing them over does, and leaves its files alone.
    assert_eq!(mods::bring_over(&d).unwrap(), 2);
    assert!(owners().iter().all(|o| o.1.is_none()));
    mods::arrange(&d, &[before[1].0.clone(), before[0].0.clone()]).unwrap();
    assert!(a.join("0_y_dir.vpk").is_file() && !std::fs::read_dir(d.join("aimlock")).unwrap().flatten().any(|f| f.path().extension().is_some_and(|e| e == "tmp")));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_skin_preview_matches_the_pack() {
    // Made with `recolour` in `window/ui/skin.js`. The two round differently, so they may be one apart.
    let colours = [[200u8, 60, 30], [12, 200, 140], [90, 90, 90], [255, 255, 0], [40, 20, 250]];
    for ((hue, strength, brightness), want) in [
        ((0., 1., 1.), [[200, 60, 30], [12, 200, 140], [90, 90, 90], [255, 255, 0], [40, 20, 250]]),
        ((120., 1., 1.), [[30, 200, 60], [140, 12, 200], [90, 90, 90], [0, 255, 255], [250, 40, 20]]),
        ((-75., 0.4, 1.3), [[157, 75, 163], [194, 236, 138], [117, 117, 117], [178, 46, 79], [165, 255, 255]]),
        ((30., 2., 0.5), [[126, 71, 0], [0, 98, 132], [45, 45, 45], [23, 150, 0], [122, 0, 217]]),
        ((180., 0., 2.), [[255, 255, 255], [113, 113, 113], [180, 180, 180], [37, 37, 37], [255, 255, 255]]),
    ] {
        for (c, w) in colours.iter().zip(want) {
            let got = Adjust { hue, strength, brightness }.apply(c.map(|x| x as f32 / 255.)).map(|x| (x * 255.).round().min(255.) as i32);
            assert!(got.iter().zip(w).all(|(a, b)| (a - b).abs() <= 1), "{c:?} at {hue} {strength} {brightness}: {got:?}, not {w:?}");
        }
    }
}

#[test]
fn damaged_files_cant_fill_the_memory() {
    // Four billion values in a list whose type takes no bytes.
    let words = |b: &mut Vec<u8>, w: &[u32]| for x in w { b.extend(x.to_le_bytes()) };
    let mut b = b"\x053VK".to_vec();
    b.extend([0; 16]);
    words(&mut b, &[0, 0, 0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
    words(&mut b, &[4, 0, 10, 0, 0, 0, 1, 0, 0, 0, 0, 0]);
    words(&mut b, &[0]); words(&mut b, &[u32::MAX]); b.extend([10, 1]); words(&mut b, &[0xffeedd00]);
    assert!(kv3::read(&b).unwrap_err().contains("too large"));
    // Thousands of blocks, or names, that are all the same bytes.
    let n = 3000u32;
    let mut b = vec![]; words(&mut b, &[0, 0, 8, n]);
    for i in 0..n { b.extend(b"DATA"); words(&mut b, &[n * 12 - i * 12 - 4, 60000]); }
    b.extend([0; 60000]);
    assert_eq!(Resource::parse(&b).err().as_deref(), Some("Resource is damaged"));
    let mut b = vec![]; words(&mut b, &[0, 0, 8, 1]); b.extend(b"RERL"); words(&mut b, &[8, 8 + n * 16 + 60001, 8, n]);
    for i in 0..n { words(&mut b, &[0, 0, (n - i) * 16 - 8, 0]); }
    b.extend([b'a'; 60000]); b.push(0);
    assert_eq!(res::refs(&b), None);
}

#[test]
fn kv3_constants_take_no_stored_byte() {
    // An uncompressed v5 block holding { a: zero, b: byte 7, c: one }.
    let words = |b: &mut Vec<u8>, w: &[u32]| for x in w { b.extend(x.to_le_bytes()) };
    let mut b = b"\x053VK".to_vec();
    b.extend([0; 16]);
    words(&mut b, &[0, 0, 6, 1, 0, 4, 1, 40, 0, 0, 0, 0, 0]);
    words(&mut b, &[12, 0, 28, 0, 1, 0, 3, 0, 0, 1, 0, 0]);
    b.extend(b"a\0b\0c\0\0\0"); words(&mut b, &[3]);
    words(&mut b, &[3, 7, 0, 1, 2]); b.extend([9, 26, 23, 27]); words(&mut b, &[0xffeedd00]);
    let v = kv3::read(&b).unwrap();
    assert_eq!(["a", "b", "c"].map(|k| v.get(k).and_then(V::num)), [Some(0.), Some(7.), Some(1.)]);
}

fn themed_map() -> Option<(Vpk, std::collections::BTreeMap<String, Vec<u8>>)> {
    let v = game()?;
    let citadel = std::path::PathBuf::from(std::env::var("AIMLOCK_GAME").unwrap()).parent().unwrap().to_path_buf();
    let c = Config { recolour: false, map: MapTheme::SmoothWhite, ..Config::default() };
    let f = Game::open(&citadel).unwrap().build(&c, &citadel, &|_, _| {}).unwrap();
    Some((v, f))
}
fn material(b: &[u8]) -> V { Resource::parse(b).unwrap().kv(b"DATA").unwrap() }
fn number(m: &V, name: &str) -> Option<f64> {
    [("m_intParams", "m_nValue"), ("m_floatParams", "m_flValue")].iter().find_map(|(l, f)| m.get(l)?.arr().iter().find(|p| p.get("m_name").and_then(V::str) == Some(name))?.get(f)?.num())
}

#[test]
fn map_theme_reaches_the_practice_maps() {
    let Some((_, f)) = themed_map() else { return };
    for n in ["materials/overlays/signage_mystic_03", "models/props_structures/materials/statue_gargoyle_01", "materials/brick/brick_wall01"] { assert!(f.contains_key(&format!("{n}.vmat_c")), "{n} isn't painted"); }
}

#[test]
fn map_theme_ignores_colours_baked_into_the_map() {
    let Some((_, f)) = themed_map() else { return };
    let mut seen = 0;
    for (n, b) in f.iter().filter(|(n, _)| n.ends_with(".vmat_c")) {
        let m = material(b);
        let shader = m.get("m_shaderName").and_then(V::str).unwrap();
        let off: &[&str] = match shader {
            "environment_blend.vfx" => &["g_bModelTint1", "g_bModelTint2", "g_fVertexColorStrength1", "g_flWorldOverlayStrength1", "g_flOverlayStrength1"],
            "environment_layer.vfx" => &["g_fVertexColorStrength1", "g_flWorldOverlayStrength1"],
            "environment_simple.vfx" => &["g_flWorldOverlayStrength"],
            "pbr.vfx" => &["g_fVertexColorStrength1"],
            _ => continue,
        };
        let two = m.get("m_textureParams").unwrap().arr().iter().any(|p| p.get("m_name").and_then(V::str) == Some("g_tColor2"));
        for k in off.iter().filter(|k| two || !k.ends_with('2')) { assert_eq!(number(&m, k), Some(0.), "{n}: {k}"); }
        // The game looks parameters up in sorted lists.
        for l in ["m_intParams", "m_floatParams"] { let k: Vec<String> = m.get(l).unwrap().arr().iter().map(|p| p.get("m_name").and_then(V::str).unwrap().to_ascii_lowercase()).collect(); assert!(k.windows(2).all(|w| w[0] < w[1]), "{n}: {l} is out of order"); }
        seen += 1;
    }
    assert!(seen > 400, "{seen}");
}

#[test]
fn map_theme_paints_walls_that_share_textures_with_bases() {
    let Some((_, f)) = themed_map() else { return };
    let find = |p: &str| f.iter().find(|(n, _)| n.starts_with(p) && n.ends_with(".vtex_c")).unwrap_or_else(|| panic!("{p} isn't painted")).1;
    // Alpha is the tint mask on walls and metalness on props. Zero turns both off.
    for p in ["materials/stone/stone_tile_01/stone_tile_01_color", "materials/brick/brick_wall_residential_01_color", "models/props_vehicles/materials/classic_truck_01_back_color"] { assert_eq!(Resource::parse(find(p)).unwrap().stream[..4], [205, 205, 205, 0], "{p}"); }
}

#[test]
fn map_theme_paints_the_snow() {
    let Some((_, f)) = themed_map() else { return };
    let m = material(f.get("materials/dev/citadel_snow.vmat_c").expect("snow isn't painted"));
    assert_eq!(["g_flGlintIntensity", "g_flOverlayColorStrength"].map(|k| number(&m, k)), [Some(0.); 2]);
    for p in ["materials/dev/citadel_snow_vmat_g_tcolor", "materials/dev/citadel_snow_vmat_g_tslushcolor"] { let t = f.iter().find(|(n, _)| n.starts_with(p)).unwrap_or_else(|| panic!("{p} isn't painted")).1; assert_eq!(Resource::parse(t).unwrap().stream[..3], [205; 3], "{p}"); }
}

#[test]
fn map_theme_keeps_cut_outs_visible() {
    let Some((v, f)) = themed_map() else { return };
    let mut seen = 0;
    for (n, b) in f.iter().filter(|(n, _)| n.ends_with(".vmat_c")) {
        let m = material(b);
        if number(&m, "F_ALPHA_TEST") != Some(1.) { continue; }
        for p in m.get("m_textureParams").unwrap().arr().iter().filter(|p| p.get("m_name").and_then(V::str) == Some("g_tColor")) {
            let t = p.get("m_pValue").and_then(V::str).unwrap().trim_start_matches("resource:").to_ascii_lowercase() + "_c";
            let (Some(x), true) = (f.get(&t), v.has(&t)) else { continue };
            let r = Resource::parse(x).unwrap();
            assert!(sizes(&r).0 > 4 || r.stream[3] != 0, "{n} would vanish: {t}");
            seen += 1;
        }
    }
    assert!(seen > 10, "{seen}");
}

type Files = std::collections::BTreeMap<String, Vec<u8>>;
const GREEN: tex::Rgb = [0, 255, 0];
const PINK: tex::Rgb = [255, 60, 150];
/// Recolouring is off here on purpose: comp mode paints heroes either way.
fn comp_pack(comp: Comp) -> Option<(Vpk, Files)> {
    let v = game()?;
    let citadel = std::path::PathBuf::from(std::env::var("AIMLOCK_GAME").unwrap()).parent().unwrap().to_path_buf();
    let c = Config { recolour: false, colour: GREEN, heroes: [("hero_haze".to_string(), PINK)].into(), comp, ..Config::default() };
    let f = Game::open(&citadel).unwrap().build(&c, &citadel, &|_, _| {}).unwrap();
    Some((v, f))
}
fn materials(f: &Files) -> impl Iterator<Item = (&String, V)> { f.iter().filter(|(n, _)| n.ends_with(".vmat_c")).map(|(n, b)| (n, material(b))) }
/// Everything that belongs to a hero. Some of it is stored outside the heroes' own folders.
fn hero_files() -> std::collections::BTreeSet<String> {
    let citadel = std::path::PathBuf::from(std::env::var("AIMLOCK_GAME").unwrap()).parent().unwrap().to_path_buf();
    Game::open(&citadel).unwrap().build(&Config::default(), &citadel, &|_, _| {}).unwrap().into_keys().collect()
}
fn textures(m: &V) -> Vec<(String, String)> {
    m.get("m_textureParams").unwrap().arr().iter().map(|p| (p.get("m_name").and_then(V::str).unwrap().to_string(), p.get("m_pValue").and_then(V::str).unwrap().trim_start_matches("resource:").to_ascii_lowercase() + "_c")).collect()
}
fn vector(m: &V, name: &str) -> Option<[f32; 3]> {
    let v = m.get("m_vectorParams")?.arr().iter().find(|p| p.get("m_name").and_then(V::str) == Some(name))?.get("m_value")?.arr();
    Some(std::array::from_fn(|i| v[i].num().unwrap() as f32))
}
/// One pixel of a flat texture in the pack. `None` when the material still uses a picture from the game.
fn texel(f: &Files, m: &V, param: &str) -> Option<[f32; 4]> {
    let r = Resource::parse(f.get(&textures(m).into_iter().find(|t| t.0 == param)?.1)?).unwrap();
    if sizes(&r) != (4, 4, 1) { return None; }
    Some(std::array::from_fn(|i| r.stream[i] as f32 / 255.))
}
/// The colour a wall layer reflects, after the tints its shader applies.
fn wall(f: &Files, m: &V, layer: &str) -> Option<[f32; 3]> {
    let (c, get) = (texel(f, m, &format!("g_tColor{layer}"))?, |k: &str| number(m, &format!("{k}{layer}")));
    assert!(get("g_nTextureColorTintMode").is_none_or(|x| x == 0.) && get("g_fVertexColorStrength") == Some(0.), "something else tints this wall");
    let mask = if get("g_bMaskColorTint") == Some(0.) { 1. } else { c[3] };
    let tint = vector(m, &format!("g_vColorTint{layer}")).unwrap_or([1.; 3]);
    Some(std::array::from_fn(|i| tex::linear((c[i] * 255.).round() as u8) * (1. + (tint[i] - 1.) * mask)))
}
fn is_wall(m: &V) -> bool { ["environment_layer.vfx", "environment_blend.vfx"].contains(&m.get("m_shaderName").and_then(V::str).unwrap()) }
fn layers(m: &V) -> Vec<&'static str> { ["1", "2", "3"].into_iter().filter(|i| textures(m).iter().any(|t| t.0 == format!("g_tColor{i}"))).collect() }
/// What the game's shaders make of a surface, worked out from their compiled code: the light it gives off by itself, the colour that reflects light, and how metallic and rough it is.
struct Surface { glow: [f32; 3], base: [f32; 3], metal: f32, rough: f32 }
/// `None` when the surface is lit like any other.
fn surface(f: &Files, m: &V, layer: &str) -> Option<Surface> {
    let num = |k: &str, default: f32| number(m, &format!("{k}{layer}")).map_or(default, |x| x as f32);
    let vec = |k: &str| vector(m, &format!("{k}{layer}")).unwrap_or([1.; 3]);
    match m.get("m_shaderName").and_then(V::str).unwrap() {
        "pbr.vfx" => {
            let own = textures(m).iter().any(|t| t.0 == "g_tSelfIllumMask" && t.1.starts_with("materials/aimlock/"));
            if number(m, "F_SELF_ILLUM") != Some(1.) || !own { return None; }
            let (mask, scale) = (texel(f, m, "g_tSelfIllumMask")?[0], num("g_flSelfIllumScale", 0.));
            assert!(mask == 1. && scale >= 1., "the picture underneath would show: mask {mask}, strength {scale}");
            assert_eq!((num("g_flSelfIllumAlbedoFactor", 1.), vec("g_vSelfIllumFresnelMaskTint")), (0., [1.; 3]), "glow must not depend on the picture or the angle");
            let cut = number(m, "F_ALPHA_TEST") == Some(1.);
            let base = vec("g_vSelfIllumTint");
            Some(Surface { glow: base.map(|x| x * scale), base, metal: if cut { texel(f, m, "g_tMetalness")?[0] } else { texel(f, m, "g_tColor")?[3] }, rough: texel(f, m, "g_tNormalRoughness")?[2] })
        }
        "environment_layer.vfx" | "environment_blend.vfx" => {
            let (a, p) = (wall(f, m, layer)?, texel(f, m, &format!("g_tPacked{layer}"))?);
            let (glow, tint) = (p[0] * num("g_fLayerSelfIllumScale", 1.), vec("g_vLayerSelfIllumTint"));
            if glow == 0. { return None; }
            // The game stores one colour and one strength, and the strength stops at 10.
            let base: [f32; 3] = std::array::from_fn(|i| (a[i] * 0.1 + a[i] * glow * tint[i]) / (glow + 0.1));
            Some(Surface { glow: base.map(|x| x * glow.min(10.)), base, metal: p[1], rough: texel(f, m, &format!("g_tNormalRoughness{layer}"))?[2] })
        }
        "environment_parallax_layered.vfx" => {
            let (front, inner, pane) = (texel(f, m, "g_tMask")?[0], texel(f, m, "g_tMask2")?[0], texel(f, m, "g_tColor2")?);
            assert_eq!((front, inner, pane), (0., 1., [1.; 4]), "another layer would show through");
            let base = vector(m, "g_vEmissiveTint2").unwrap();
            let glow = number(m, "g_flEmissiveLevel2").unwrap() as f32 * (base[0] * 0.2125 + base[1] * 0.7154 + base[2] * 0.0721);
            // This shader has no metal, so a tenth of the light always counts.
            Some(Surface { glow: base.map(|x| x * glow.min(10.)), base, metal: 1., rough: texel(f, m, "g_tNormalRoughness2")?[2] })
        }
        _ => None,
    }
}
/// Fails unless the surface shows exactly `c` and light landing on it hardly counts.
fn assert_flat(n: &str, s: &Surface, c: tex::Rgb) {
    let want = tex::light(c);
    for i in 0..3 { assert!((s.glow[i] - want[i]).abs() < 0.004 + want[i] * 0.02, "{n} shows {:?}, not {want:?}", s.glow); }
    assert!(s.metal == 1. && s.rough == 1., "{n} still catches light: metal {}, roughness {}", s.metal, s.rough);
    for i in 0..3 { assert!(s.base[i] <= want[i] * 0.102 + 0.0005, "{n} reflects too much light: {:?}", s.base); }
}
fn luma(c: [f32; 3]) -> f32 { c[0] * 0.2125 + c[1] * 0.7154 + c[2] * 0.0721 }

#[test]
fn comp_mode_is_part_of_the_pack() {
    let old: Config = serde_json::from_str(r#"{"recolour":false}"#).unwrap();
    assert!(old.comp == Comp::Off && old.is_empty());
    let [some, full] = [Comp::Heroes, Comp::Full].map(|comp| Config { comp, ..old.clone() });
    assert!(!some.same_pack(&full));
    for c in [some, full] {
        assert!(!c.is_empty() && !c.same_pack(&old));
        assert_eq!(c.sky_colour(), Some([0; 3]));
        // It paints heroes, map and sky itself. The player's own map and sky wait until it's off.
        assert!(c.same_pack(&Config { recolour: true, map: MapTheme::CyberMono, sky: Sky::Custom, ..c.clone() }));
        assert!(!c.same_pack(&Config { colour: PINK, ..c.clone() }) && !c.same_pack(&Config { detail: Detail::Light, ..c.clone() }));
    }
}

#[test]
fn reset_heroes_keep_the_games_look() {
    let old: Config = serde_json::from_str(r#"{"recolour":true}"#).unwrap();
    let reset = |ids: &[&str], comp| Config { plain: ids.iter().map(|i| i.to_string()).collect(), comp, ..old.clone() };
    assert!(old.plain.is_empty() && !old.same_pack(&reset(&["hero_haze"], Comp::Off)));
    if game().is_none() { return; }
    let citadel = std::path::PathBuf::from(std::env::var("AIMLOCK_GAME").unwrap()).parent().unwrap().to_path_buf();
    let g = Game::open(&citadel).unwrap();
    let heroes = g.heroes(&citadel).unwrap();
    let named = |n: &str| heroes.iter().find(|h| h.name == n).unwrap();
    let build = |c: &Config| g.build(c, &citadel, &|_, _| {}).unwrap();
    // Sinclair borrows from Mirage and Paige from Mina, so both have to respect the reset.
    let picks = ["Haze", "Mirage", "Mina"].map(named);
    for comp in [Comp::Off, Comp::Heroes] {
        let (all, some) = (build(&reset(&[], comp)), build(&reset(&picks.map(|h| h.id.as_str()), comp)));
        for h in picks {
            let dir = format!("{}/", h.folder());
            assert!(all.keys().any(|n| n.starts_with(&dir)) && !some.keys().any(|n| n.starts_with(&dir)), "{}", h.name);
        }
        // Everyone else gets the same files as before, with every texture their materials had.
        let dirs = picks.map(|h| format!("{}/", h.folder()));
        let kept = |n: &str| dirs.iter().any(|d| n.starts_with(d.as_str()));
        assert!(some.iter().all(|(n, b)| all.get(n) == Some(b)));
        for h in heroes.iter().filter(|h| !picks.iter().any(|p| p.id == h.id)) {
            let dir = format!("{}/", h.folder());
            for n in all.keys().filter(|n| n.starts_with(&dir) && n.ends_with(".vmat_c")) {
                let m = material(some.get(n).unwrap_or_else(|| panic!("{n} lost its colour")));
                for (_, t) in textures(&m) { assert!(some.contains_key(&t) || !all.contains_key(&t) || kept(&t), "{n} lost {t}"); }
            }
        }
        // A hero whose files are borrowed keeps its colour when only the borrower is reset.
        let borrower = build(&reset(&[&named("Sinclair").id], comp));
        assert!(borrower.contains_key("models/heroes_staging/mirage_v2/materials/miragev2_body.vmat_c"));
    }
}

#[test]
fn flat_colours_show_as_picked() {
    let Some(v) = game() else { return };
    // Runs the game's own tone curve forwards, so this also notices if an update changes the curve.
    let d = material(&v.read("postprocessing/basepostprocess_deadlock.vpost_c").unwrap());
    let p = |k: &str| d.get("m_toneMapParams").unwrap().get(k).and_then(V::num).unwrap();
    let (a, b, c, t, e, f) = (p("m_flShoulderStrength"), p("m_flLinearStrength"), p("m_flLinearAngle"), p("m_flToeStrength"), p("m_flToeNum"), p("m_flToeDenom"));
    let curve = |x: f64| (x * (a * x + c * b) + t * e) / (x * (a * x + b) + t * f) - e / f;
    let shown = |l: f32| { let x = (l as f64 * 2.8 * p("m_flExposureBias").exp2()).min(p("m_flWhitePoint")); let y = curve(x) / curve(p("m_flWhitePoint")); 255. * if y <= 0.0031308 { 12.92 * y } else { 1.055 * y.powf(1. / 2.4) - 0.055 } };
    for want in [GREEN, PINK, [255; 3], [190; 3], [130; 3], [40, 60, 20], [3, 2, 1], [0; 3]] {
        let l = tex::light(want);
        for i in 0..3 { assert!((shown(l[i]) - want[i] as f64).abs() < 1., "{want:?} shows as {}", shown(l[i])); }
        // Brighter than this and the game adds a halo.
        assert!(l.iter().all(|x| (0. ..=1.).contains(x)), "{l:?}");
    }
}

#[test]
fn texture_lists_are_written_like_the_games() {
    let Some(v) = game() else { return };
    let mut seen = 0;
    for n in v.names().filter(|n| n.ends_with(".vmat_c") && n.starts_with("models/")) {
        let mut r = Resource::parse(&v.read(n).unwrap()).unwrap();
        let Ok(was) = r.block(b"RERL").cloned() else { continue };
        let names = r.kv(b"DATA").unwrap().get("m_textureParams").unwrap().arr().iter().map(|p| p.get("m_pValue").and_then(V::str).unwrap().trim_start_matches("resource:").to_string()).collect();
        r.set(b"RERL", vec![]);
        r.set_refs(&names);
        assert!(*r.block(b"RERL").unwrap() == was, "{n}");
        seen += 1;
    }
    assert!(seen > 1000, "{seen}");
}

/// Runs one of the game's scripted material settings. `read` gives the game values it asks for, by number.
fn scripted(code: &[u8], read: impl Fn(u32) -> f32) -> f32 {
    let (mut s, mut i) = (vec![], 0);
    loop {
        let arg = |i: usize| <[u8; 4]>::try_from(&code[i + 1..i + 5]).unwrap();
        match code[i] {
            0 => { assert_eq!((s.len(), i + 1), (1, code.len())); return s[0]; }
            7 => { s.push(f32::from_le_bytes(arg(i))); i += 5; }
            0x19 => { s.push(read(u32::from_le_bytes(arg(i)))); i += 5; }
            op => { let (b, a) = (s.pop().unwrap(), s.pop().unwrap()); s.push(match op { 0x13 => a + b, 0x15 => a * b, _ => panic!("unknown step {op:#x}") }); i += 1; }
        }
    }
}

#[test]
fn comp_mode_lets_heroes_turn_invisible() {
    let Some((_, f)) = comp_pack(Comp::Heroes) else { return };
    // The game's own number for "$cloakfactor": 0 is in plain sight, 1 is hidden.
    const CLOAK: u32 = 0x29d0a0df;
    let mut seen = 0;
    for (n, m) in materials(&f) {
        if surface(&f, &m, "1").is_none() || is_wall(&m) || number(&m, "F_USE_STATUS_EFFECTS_PROXY") != Some(1.) { continue; }
        let list = m.get("m_dynamicParams").unwrap().arr();
        let names: Vec<_> = list.iter().map(|p| p.get("m_name").and_then(V::str).unwrap().to_ascii_lowercase()).collect();
        assert!(names.is_sorted(), "{n}: {names:?}");
        let Some(V::Blob(code)) = list.iter().find(|p| p.get("m_name").and_then(V::str) == Some("g_flSelfIllumScale1")).and_then(|p| p.get("m_value")) else { panic!("{n} glows while invisible") };
        let glow = |c: f32| scripted(code, |id| { assert_eq!(id, CLOAK, "{n}"); c });
        assert_eq!(Some(glow(0.) as f64), number(&m, "g_flSelfIllumScale1"), "{n} changes colour in plain sight");
        assert_eq!(glow(1.), 0., "{n} glows while invisible");
        assert!(m.get("m_renderAttributesUsed").unwrap().arr().iter().any(|a| a.str() == Some("$cloakfactor")), "{n}");
        seen += 1;
    }
    assert!(seen > 300, "{seen}");
}

#[test]
fn comp_mode_makes_heroes_flat() {
    let Some((v, f)) = comp_pack(Comp::Heroes) else { return };
    let (mut flat, mut cut) = (0, 0);
    for (n, m) in materials(&f).filter(|(n, _)| n.starts_with("models/heroes")) {
        let on = |k: &str| number(&m, k).is_some_and(|x| x != 0.);
        // Looked up in the game's own file, because the pack adds a script of its own.
        let scripted = material(&v.read(n).unwrap()).get("m_dynamicParams").is_some_and(|l| l.arr().iter().any(|p| p.get("m_name").and_then(V::str).is_some_and(|k| k.contains("SelfIllum"))));
        let s = surface(&f, &m, "1");
        // Ghostly parts and effects the game drives itself must stay as they are.
        if ["F_TRANSLUCENT", "F_ADDITIVE_BLEND", "F_ADVANCED_TRANSLUCENCY", "F_GLASS", "F_UNLIT", "F_CLOAK"].iter().any(|k| on(k)) || scripted { assert!(s.is_none(), "{n} would turn solid"); continue; }
        if m.get("m_shaderName").and_then(V::str) != Some("pbr.vfx") { continue; }
        let s = s.unwrap_or_else(|| panic!("{n} is still shaded"));
        assert_flat(n, &s, if (s.glow[2] - tex::light(PINK)[2]).abs() < 0.01 { PINK } else { GREEN });
        if on("F_USE_NPR_LIGHTING") {
            assert_eq!(texel(&f, &m, "g_tTintMaskRimLightMask").map(|t| t[1]), Some(0.), "{n} keeps its bright edge");
            assert_eq!(texel(&f, &m, "g_tNprOutlineMask").map(|t| t[0]), Some(0.), "{n} keeps its ink outline");
            // Sunlight from behind puts a white edge on any surface with reflections, however rough or dark.
            assert!(on("F_NO_SPECULAR_AT_FULL_ROUGHNESS"), "{n} keeps white reflections");
        }
        // A cut-out without its own picture would become a solid card.
        if on("F_ALPHA_TEST") { cut += 1; let t = textures(&m).into_iter().find(|t| t.0 == "g_tColor").unwrap().1; assert!(v.has(&t) && !f.contains_key(&t), "{n} lost its shape"); }
        flat += 1;
    }
    assert!(flat > 350 && cut > 10, "{flat} flat, {cut} cut out");
    let haze = surface(&f, &material(&f["models/heroes_staging/haze/materials/hazev2.vmat_c"]), "1").unwrap();
    assert_flat("Haze", &haze, PINK);
    // Infernus's model keeps its materials in another folder.
    let coat = surface(&f, &material(&f["models/heroes_staging/inferno_v4/materials/inferno_clothes.vmat_c"]), "1").unwrap();
    assert_flat("Infernus", &coat, GREEN);
    // Spare models in hero folders borrow from troopers and turrets, which must keep their normal look.
    let leaked: Vec<_> = hero_files().into_iter().filter(|n| n.starts_with("models/npc") || n.starts_with("models/props_gameplay/") || n.starts_with("materials/") && n.ends_with(".vmat_c")).collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}

#[test]
fn comp_mode_makes_the_map_flat() {
    let Some((v, f)) = comp_pack(Comp::Full) else { return };
    let (heroes, mut seen, mut shades) = (hero_files(), 0, std::collections::BTreeSet::new());
    for (n, m) in materials(&f).filter(|(n, _)| !heroes.contains(*n)) {
        let shader = m.get("m_shaderName").and_then(V::str).unwrap();
        if ["models/backdrop/", "models/clouds/", "models/factory/factory_pollution_cloud"].iter().any(|p| n.starts_with(p)) { continue; }
        for i in if is_wall(&m) { layers(&m) } else if shader == "environment_parallax_layered.vfx" { vec![""] } else { continue } {
            let s = surface(&f, &m, i).unwrap_or_else(|| panic!("{n} layer {i} is still shaded"));
            let c = std::array::from_fn(|k| (0..=255).min_by(|a, b| (tex::light([*a; 3])[0] - s.glow[k]).abs().total_cmp(&(tex::light([*b; 3])[0] - s.glow[k]).abs())).unwrap());
            assert_flat(n, &s, c);
            assert!(c.iter().all(|x| (60..=245).contains(x)), "{n} isn't pale: {c:?}");
            shades.insert(c);
            seen += 1;
        }
    }
    // Doors, windows and corners would disappear if everything had one colour.
    assert!(seen > 400 && shades.len() > 40, "{seen} surfaces, {} colours", shades.len());
    let shown = |n: &str| luma(surface(&f, &material(&f[n]), "1").unwrap().glow);
    assert!(shown("materials/asphalt/asphalt_broadway_01.vmat_c") * 1.2 < shown("materials/brick/brick_wall01.vmat_c"), "the road should be darker than walls");
    // White plaster and dark blue paint share one white picture. Only the material's own tint tells them apart.
    assert!(shown("materials/flat/flat_generic_dark_blue_01_layer.vmat_c") * 1.5 < shown("materials/flat/flat_generic_brass_01_layer.vmat_c"), "tinted walls lost their colour");
    // Things players need to recognise, and pictures those share with the map, stay as they are.
    for n in f.keys().filter(|n| !heroes.contains(*n)) { assert!(!["models/npc", "models/props_gameplay/", "models/abilities/", "models/items/"].iter().any(|p| n.starts_with(p)), "{n} should stay as it is"); }
    for n in f.keys().filter(|n| n.starts_with("materials/aimlock/")) { assert!(!v.has(n), "{n} belongs to the game"); }
}

#[test]
fn comp_mode_heroes_only_keeps_the_maps_light() {
    let Some((_, f)) = comp_pack(Comp::Heroes) else { return };
    let (heroes, full) = (hero_files(), comp_pack(Comp::Full).unwrap().1);
    let mut seen = 0;
    for (n, m) in materials(&f).filter(|(n, _)| !heroes.contains(*n)) {
        if ["models/backdrop/", "models/clouds/", "models/factory/factory_pollution_cloud"].iter().any(|p| n.starts_with(p)) { continue; }
        for i in if is_wall(&m) { layers(&m) } else { vec!["1", ""] } { assert!(surface(&f, &m, i).is_none(), "{n} lost its shading"); }
        if !is_wall(&m) { continue; }
        for i in layers(&m) {
            // Switching between the two choices must not change what colour a wall is.
            let (lit, glow) = (wall(&f, &m, i).unwrap_or_else(|| panic!("{n} layer {i} kept its picture")), surface(&full, &material(&full[n]), i).unwrap().glow);
            let c: tex::Rgb = std::array::from_fn(|k| (0..=255).min_by(|a, b| (tex::linear(*a) - lit[k]).abs().total_cmp(&(tex::linear(*b) - lit[k]).abs())).unwrap());
            for k in 0..3 { assert!((tex::light(c)[k] - glow[k]).abs() < 0.004 + glow[k] * 0.02, "{n} layer {i}: {c:?} lit, {glow:?} without light"); }
            assert_eq!(texel(&f, &m, &format!("g_tPacked{i}")).map(|p| p[1]), Some(0.), "{n} would look like metal");
            seen += 1;
        }
    }
    assert!(seen > 400, "{seen}");
}

#[test]
fn comp_mode_clears_the_snow_and_sky() {
    for comp in [Comp::Heroes, Comp::Full] {
        let Some((_, f)) = comp_pack(comp) else { return };
        // The snow's own height limit. No part of any map is this low.
        assert!(number(&material(&f["materials/dev/citadel_snow.vmat_c"]), "g_flMaxHeight").unwrap() < -100000.);
        let sky: Vec<_> = f.iter().filter(|(n, b)| n.ends_with(".vtex_c") && Resource::parse(b).unwrap().block(b"DATA").unwrap()[2] & 0x10 != 0).collect();
        assert!(!sky.is_empty() && sky.iter().all(|(_, b)| Resource::parse(b).unwrap().block(b"DATA").unwrap()[4..16] == [0; 12]));
        // A texture the material doesn't list never loads, and a missing one shows as an error pattern.
        let v = game().unwrap();
        for (n, m) in materials(&f) {
            let used: std::collections::BTreeSet<String> = textures(&m).into_iter().map(|t| t.1).collect();
            assert_eq!(res::refs(&f[n]).unwrap().into_iter().map(|t| t + "_c").collect::<std::collections::BTreeSet<_>>(), used, "{n}");
            // One of the game's own materials names a texture that isn't there, so only new names count.
            let was = res::refs(&v.read(n).unwrap()).unwrap();
            for t in used { assert!(v.has(&t) || f.contains_key(&t) || was.contains(&t.trim_end_matches("_c").to_string()), "{n} uses {t}, which doesn't exist"); }
            for (l, k) in [("m_intParams", "m_name"), ("m_floatParams", "m_name"), ("m_vectorParams", "m_name"), ("m_textureParams", "m_name")] { let names: Vec<String> = m.get(l).unwrap().arr().iter().map(|p| p.get(k).and_then(V::str).unwrap().to_ascii_lowercase()).collect(); assert!(names.windows(2).all(|w| w[0] < w[1]), "{n}: {l} is out of order"); }
        }
    }
}

#[test]
fn gun_volume_changes_only_the_guns() {
    let Some(v) = game() else { return };
    let citadel = citadel().unwrap();
    let g = Game::open(&citadel).unwrap();
    let events = |b: &[u8]| { let V::O(o) = material(b) else { panic!("no events") }; o };
    let base = |e: &V| e.get("base").and_then(V::str).unwrap_or_default().to_string();
    for level in [0.5, 0.] {
        let mut f = g.build(&Config { recolour: false, gun: level, ..Config::default() }, &citadel, &|_, _| {}).unwrap();
        f.remove(steam::MARKER).unwrap();
        let mut changed = 0;
        for (n, b) in &f {
            assert!(n.starts_with("soundevents/hero/"), "{n}");
            let (old, new) = (events(&v.read(n).unwrap()), events(b));
            assert_eq!(old.len(), new.len(), "{n}");
            for ((k, a), (k2, b)) in old.iter().zip(&new) {
                assert_eq!(k, k2);
                if a == b { continue; }
                changed += 1;
                assert!(!base(a).contains("Foley"), "{n}: {k} is a reload or zoom");
                let (V::O(x), V::O(y)) = (a, b) else { panic!("{n}: {k}") };
                let volume = |e: &V| e.get("volume").and_then(V::num);
                for (p, w) in y {
                    let was = x.iter().find(|o| o.0 == *p).map(|o| &o.1);
                    if p == "volume" { continue; }
                    if level > 0. { assert_eq!(was, Some(w), "{n}: {k} {p}"); }
                    else if p.starts_with("vsnd_files") { assert_eq!(w.str(), Some("sounds/common/null.vsnd"), "{n}: {k} {p}"); }
                    else { assert_eq!(was, Some(w), "{n}: {k} {p}"); }
                }
                // Half as loud is 6 decibels less.
                if let Some(now) = volume(b) { let want = if level > 0. { volume(a).unwrap_or(0.) - 6.0206 } else { -80. }; assert!((now - want).abs() < 0.001, "{n}: {k} {now}, not {want}"); }
            }
        }
        // About two for each hero.
        assert!(changed > 50, "{changed} at {level}");
    }
}

#[test]
fn packs_too_big_for_the_game_are_refused() {
    let p = std::env::temp_dir().join("aimlock_too_big_dir.vpk");
    std::fs::write(&p, b"old").unwrap();
    // Zeroed and never read, so this doesn't really use 2 GB.
    let e = vpk::write(&p, &[("a.txt".to_string(), vec![0u8; 1 << 31])].into()).unwrap_err();
    assert!(e.contains("2 GB"), "{e}");
    assert_eq!(std::fs::read(&p).unwrap(), b"old");
    std::fs::remove_file(&p).unwrap();
}

/// Average distance per channel between two lists of pixels, colour and alpha apart.
fn apart(a: &[[u8; 4]], b: &[[u8; 4]]) -> (f64, f64) {
    let sum = |k: std::ops::Range<usize>| a.iter().zip(b).map(|(x, y)| k.clone().map(|i| x[i].abs_diff(y[i]) as f64).sum::<f64>()).sum::<f64>() / (a.len() * k.len()) as f64;
    (sum(0..3), sum(3..4))
}
fn unpack(s: &[u8], fmt: u8, w: usize, h: usize) -> Vec<[u8; 4]> {
    let mut o = vec![0u32; w * h];
    match fmt { 1 => texture2ddecoder::decode_bc1(s, w, h, &mut o), 2 => texture2ddecoder::decode_bc3(s, w, h, &mut o), 20 => texture2ddecoder::decode_bc7(s, w, h, &mut o), _ => panic!("format {fmt}") }.unwrap();
    o.into_iter().map(|p| { let [b, g, r, a] = p.to_le_bytes(); [r, g, b, a] }).collect()
}

#[test]
fn compressed_colours_stay_close() {
    let (w, h) = (64, 64);
    let mut seed = 7u32;
    let mut random = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 24) as u8 };
    let gradient: Vec<[u8; 4]> = (0..w * h).map(|i| { let (x, y) = (i % w, i / w); [(x * 4) as u8, (y * 4) as u8, (255 - x * 2 - y * 2) as u8, (x * 4) as u8] }).collect();
    // Grain on a coloured surface, and pixels with nothing in common, which no two end colours can hold.
    let grain: Vec<[u8; 4]> = (0..w * h).map(|_| { let n = random() / 8; [150 + n, 90 + n, 40 + n, random()] }).collect();
    let noise: Vec<[u8; 4]> = (0..w * h).map(|_| std::array::from_fn(|_| random())).collect();
    for (name, px, most) in [("gradient", gradient, 2.5), ("grain", grain, 3.), ("noise", noise, 45.)] {
        let (c, a) = apart(&px, &unpack(&tex::compress(w, h, &px), 2, w, h));
        println!("{name}: colour {c:.2}, alpha {a:.2}");
        assert!(c < most && a < 9., "{name} is off by {c} and its alpha by {a}");
    }
    // Plain surfaces are common, and a tint on a grey one would show.
    for v in 0..=255u8 {
        let p = [v, v, v, v];
        let got = unpack(&tex::compress(4, 4, &[p; 16]), 2, 4, 4)[5];
        assert!((0..4).all(|k| got[k].abs_diff(v) <= if k == 3 { 0 } else { 2 }), "{p:?} became {got:?}");
    }
    // A size that doesn't fill its last blocks.
    let odd: Vec<[u8; 4]> = (0..50 * 50).map(|i| [(i % 50 * 5) as u8, 80, 20, 255]).collect();
    assert!(apart(&odd, &unpack(&tex::compress(50, 50, &odd), 2, 50, 50)).0 < 3.);
}

#[test]
fn skin_colours_change_as_asked() {
    for hue in [-180., -75., 0., 33., 120., 180.] {
        let a = Adjust { hue, ..Adjust::default() };
        for g in [0f32, 0.2, 0.5, 1.] { assert_eq!(a.apply([g; 3]).map(|x| (x * 1000.).round()), [(g * 1000.).round(); 3], "grey moved at {hue}"); }
    }
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
    assert!(near(Adjust { hue: 120., ..Adjust::default() }.apply([0.8, 0.1, 0.1]), [0.1, 0.8, 0.1]));
    assert!(near(Adjust { hue: -120., ..Adjust::default() }.apply([0.8, 0.1, 0.1]), [0.1, 0.1, 0.8]));
    let dull = Adjust { strength: 0., ..Adjust::default() }.apply([0.8, 0.1, 0.3]);
    assert!((dull[0] - dull[1]).abs() < 1e-3 && (dull[1] - dull[2]).abs() < 1e-3);
    assert!(near(Adjust { brightness: 0.5, ..Adjust::default() }.apply([0.8, 0.1, 0.3]), [0.4, 0.05, 0.15]));
}

fn citadel() -> Option<std::path::PathBuf> { game()?; Some(Path::new(&std::env::var("AIMLOCK_GAME").ok()?).parent()?.to_path_buf()) }

#[test]
fn skins_from_the_game_hold_only_what_changed() {
    let (Some(v), Some(cit)) = (game(), citadel()) else { return };
    let by = Adjust { hue: 140., strength: 1.1, brightness: 1.05 };
    let s = Skin::open(&cit, "hero_dynamo", None).unwrap();
    assert_eq!(s.shared, ["Deadman Danny"]);
    let build = |e: Edits| s.build(&e, &|_, _| {});
    let f = build(Edits { body: by, weapon: by, ..Edits::default() }).unwrap();
    // Deadman Danny wears this one too.
    let both = "models/heroes_wip/dynamo/materials/dynamo_gun_glass_metal_png_2fe2be0a.vtex_c";
    assert!(v.has(both) && !f.contains_key(both) && !f.keys().any(|n| n.starts_with("materials/")));
    let (mut seen, mut worst) = (0, 0f64);
    for (n, b) in &f {
        let (a, r) = (Resource::parse(&v.read(n).unwrap()).unwrap(), Resource::parse(b).unwrap());
        if n.ends_with(".vmat_c") { r.kv(b"DATA").unwrap(); assert!(a.block(b"RERL").unwrap() == r.block(b"RERL").unwrap(), "{n} loads other files"); continue; }
        assert!(sizes(&a) == sizes(&r), "{n} changed size");
        let (da, dr) = (a.block(b"DATA").unwrap(), r.block(b"DATA").unwrap());
        assert!(da.len() == dr.len() && da[..4] == dr[..4], "{n} has other settings");
        let (w, h, mips) = sizes(&a);
        let len = |fmt: u8, w: usize, h: usize| w.div_ceil(4) * h.div_ceil(4) * if fmt == 1 { 8 } else { 16 };
        let (mut ea, mut er) = (a.stream.len(), r.stream.len());
        for m in 0..mips {
            let (w, h) = ((w >> m).max(1), (h >> m).max(1));
            let (sa, sr) = (ea - len(da[26], w, h), er - len(dr[26], w, h));
            let want: Vec<[u8; 4]> = unpack(&a.stream[sa..ea], da[26], w, h).into_iter().map(|p| { let c = by.apply([0, 1, 2].map(|i| p[i] as f32 / 255.)); [(c[0].min(1.) * 255.) as u8, (c[1].min(1.) * 255.) as u8, (c[2].min(1.) * 255.) as u8, p[3]] }).collect();
            let (c, al) = apart(&want, &unpack(&r.stream[sr..er], dr[26], w, h));
            // The smallest sizes squeeze a whole hero into a few blocks, so they're rougher.
            assert!(c < if w.min(h) >= 256 { 5. } else { 16. } && al < 5., "{n} at {w}x{h}: colour off by {c}, alpha by {al}");
            if m == 0 && w >= 1024 { worst = worst.max(c); }
            (ea, er) = (sa, sr);
        }
        assert!(er == 0, "{n} has bytes left over");
        seen += 1;
    }
    println!("{seen} textures in {} files, large ones off by at most {worst:.2}", f.len());
    assert!(seen > 5);
    // The two groups are apart, and doing nothing is refused.
    let gun = build(Edits { weapon: by, ..Edits::default() }).unwrap();
    assert!(!gun.is_empty() && gun.len() < f.len() && gun.keys().all(|n| f.contains_key(n)));
    assert!(gun.keys().filter(|n| n.ends_with(".vtex_c")).all(|n| s.paints.iter().any(|p| p.file == *n && p.side == Side::Weapon)));
    assert!(build(Edits::default()).unwrap_err().contains("first"));
}

#[test]
fn every_hero_can_be_edited() {
    let Some(cit) = citadel() else { return };
    let (mut folders, mut armed) = (std::collections::BTreeMap::new(), 0);
    let heroes = Game::open(&cit).unwrap().heroes(&cit).unwrap();
    let skins: Vec<Skin> = std::thread::scope(|t| heroes.iter().map(|h| t.spawn(|| Skin::open(&cit, &h.id, None).unwrap())).collect::<Vec<_>>().into_iter().map(|j| j.join().unwrap()).collect());
    for (h, s) in heroes.iter().zip(&skins) {
        assert!(s.paints.iter().any(|p| p.side == Side::Body), "{} has nothing to colour", h.name);
        assert_eq!(s.pictures.len(), 6, "{} lacks portraits", h.name);
        assert!(s.sounds.iter().any(|x| x.weapon) && s.sounds.iter().any(|x| !x.weapon), "{} lacks sounds", h.name);
        for x in &s.sounds { let d = x.id.splitn(4, '/').take(3).collect::<Vec<_>>().join("/"); assert_eq!(folders.entry(d).or_insert(h.id.clone()), &h.id, "{} got another hero's sounds", h.name); }
        armed += s.paints.iter().any(|p| p.side == Side::Weapon) as usize;
    }
    println!("{armed} heroes have a weapon of their own");
    assert!(armed >= 33);
}

#[test]
fn skins_from_a_mod_leave_the_rest_alone() {
    let (Some(v), Some(cit)) = (game(), citadel()) else { return };
    let d = std::env::temp_dir().join("aimlock_skin"); let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("addons")).unwrap();
    // A mod for Haze, with a texture in an unusual place and things that don't belong in a pack.
    let s = Skin::open(&cit, "hero_haze", None).unwrap();
    let mut f = s.build(&Edits { body: Adjust { brightness: 0.8, ..Adjust::default() }, ..Edits::default() }, &|_, _| {}).unwrap();
    for n in ["complock.json", "aimlock.json", "addoninfo.txt", "node_modules/a/b.vjs_c", ".git/x"] { f.insert(n.into(), b"label".to_vec()); }
    f.insert("sounds/vo/haze/own.vsnd_c".into(), b"not even a sound".to_vec());
    f.insert("models/heroes_wip/abrams/abrams.vmdl_c".into(), v.read("models/heroes_wip/abrams/abrams.vmdl_c").unwrap());
    let from = d.join("source.vpk");
    vpk::write(&from, &f).unwrap();
    let before = std::fs::read(&from).unwrap();
    let s = Skin::open(&cit, "hero_haze", Some(&from)).unwrap();
    let (png, wav) = (d.join("red.png"), d.join("tone.wav"));
    image::RgbaImage::from_fn(300, 100, |x, _| image::Rgba([255, 0, 0, if x < 150 { 0 } else { 255 }])).save(&png).unwrap();
    tone(wav.to_str().unwrap(), 440., 0.);
    let sound = s.sounds.iter().find(|x| x.weapon).unwrap();
    let e = Edits { weapon: Adjust { hue: 90., strength: 1., brightness: 1.5 }, pictures: [("card".to_string(), png)].into(), sounds: [(sound.id.clone(), audio::Hit { path: wav.to_str().unwrap().into(), ..audio::Hit::default() })].into(), ..Edits::default() };
    let new = s.build(&e, &|_, _| {}).unwrap();
    for n in ["complock.json", "aimlock.json", "addoninfo.txt", "node_modules/a/b.vjs_c", ".git/x"] { assert!(!new.contains_key(n), "{n} came along"); }
    let card = "panorama/images/heroes/haze_card_psd.vtex_c";
    let mine = |n: &String| n == card || sound.files.contains(n) || s.paints.iter().any(|p| p.side == Side::Weapon && p.file == *n) || n.ends_with(".vmat_c") && n.contains("gun");
    for (n, b) in f.iter().filter(|(n, _)| n.contains('/') && !n.contains("node_modules") && !n.starts_with('.')) { assert!(mine(n) || new.get(n) == Some(b), "{n} changed"); }
    assert!(new.keys().all(|n| f.contains_key(n) || mine(n)));
    assert!(std::fs::read(&from).unwrap() == before, "the source changed");
    // The portrait keeps its shape, and a see-through half stays that way in every size.
    let (a, c) = (Resource::parse(&v.read(card).unwrap()).unwrap(), Resource::parse(&new[card]).unwrap());
    assert!(sizes(&a) == sizes(&c) && a.stream.len() == c.stream.len() && a.block(b"DATA").unwrap()[2..4] == c.block(b"DATA").unwrap()[2..4]);
    let (w, _, px) = tex::picture(&new[card], 512).unwrap();
    assert!(px[..4] == [0, 0, 0, 0] && px[(w - 1) * 4..w * 4] == [255, 0, 0, 255], "{:?} {:?}", &px[..4], &px[(w - 1) * 4..w * 4]);
    let heard = audio::unpack(&new[&sound.files[0]]).unwrap();
    assert!((freq(&heard) - 440.).abs() < 5.);
    // Saved as a mod of its own, and not twice.
    let id = mods::make(&d, &new, "Mine").unwrap();
    let (list, _) = mods::scan(&d, &Game::open(&cit).unwrap().heroes(&cit).unwrap()).unwrap();
    assert!(list.iter().any(|m| m.id == id && m.name == "Mine" && m.slot == Some(1) && m.heroes.contains(&"hero_haze".to_string())));
    assert!(mods::make(&d, &new, "Again").unwrap_err().contains("Mine"));
    assert!(std::fs::read_dir(d.join("aimlock")).unwrap().flatten().all(|x| x.file_name() == "library.json"));
    // Only the file in the pack may have the user's name for it, not where it was on their PC.
    let raw = std::fs::read(d.join("addons/pak01_dir.vpk")).unwrap();
    assert!(!raw.windows(12).any(|w| w == b"aimlock_skin"));
    let bad = d.join("bad.png"); std::fs::write(&bad, b"no picture").unwrap();
    assert!(s.show_png("card", &bad).unwrap_err().contains("bad.png isn't a PNG"));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn versions_are_compared_as_numbers() {
    for (a, b, later) in [("1.0.1", "1.0.0", true), ("1.10.0", "1.9.3", true), ("1.0.0", "1.0.0", false), ("0.9.9", "1.0.0", false), ("2.0", "1.9.9", true)] { assert_eq!(mods::newer(a, b), later, "{a} and {b}"); }
}
