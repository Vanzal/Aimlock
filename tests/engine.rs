use aimlock::{audio, crosshair::Crosshair, kv3::{self, V}, pack::{Config, Detail, Game, MapTheme}, res::Resource, steam, tex, vpk::{self, Vpk}};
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
    if let Ok(g) = std::env::var("AIMLOCK_GAME") {
        let real: String = std::fs::read(Path::new(&g).with_file_name("gameinfo.gi")).unwrap().iter().map(|b| *b as char).collect();
        assert_eq!(steam::patch_gameinfo(&real).unwrap(), None); // this PC already has addons enabled
        let off = real.lines().filter(|l| !l.contains("citadel/addons")).collect::<Vec<_>>().join("\n");
        assert!(steam::patch_gameinfo(&off).unwrap().unwrap().contains("citadel/addons"));
    }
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
