use aimlock::{audio, res::Resource, steam, tex, vpk::Vpk};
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
}
