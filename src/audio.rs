//! Decodes user sounds, applies volume / pitch / trim, and writes compiled game sounds.
use crate::{kv3::V, res::Resource, vpk::Res};
use serde::{Deserialize, Serialize};
use std::{io::Cursor, path::Path};
use symphonia::core::{audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint};

pub const RATE: u32 = 44100;
const MAX_SECONDS: usize = 10;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Hit { pub path: String, pub volume: f32, pub pitch: f32, pub trim: bool }
impl Default for Hit { fn default() -> Self { Hit { path: String::new(), volume: 1., pitch: 0., trim: true } } }

fn decode(p: &Path) -> Res<(u32, Vec<[f32; 2]>)> {
    let name = p.file_name().unwrap_or_default().to_string_lossy();
    let io = |e: std::io::Error| format!("Can't read {name}: {e}");
    if std::fs::metadata(p).map_err(io)?.len() > 1 << 28 { return Err(format!("{name} is too big. Use a shorter sound.")); }
    decode_from(std::fs::read(p).map_err(io)?, p.extension().and_then(|e| e.to_str()), &name)
}
fn decode_from(f: Vec<u8>, ext: Option<&str>, name: &str) -> Res<(u32, Vec<[f32; 2]>)> {
    let bad = |e: String| format!("Can't read {name}: {e}");
    // Symphonia panics on a WAV with a sample rate of 0. It also finds one behind other data, so the whole file is searched.
    if let Some(i) = f.windows(4).position(|w| w == b"RIFF") {
        if f[i..].windows(16).any(|w| w.starts_with(b"fmt ") && w[12..] == [0; 4]) { return Err(bad("it's damaged".into())); }
    }
    let mut hint = Hint::new();
    if let Some(e) = ext { hint.with_extension(e); }
    let mut fm = symphonia::default::get_probe().format(&hint, MediaSourceStream::new(Box::new(Cursor::new(f)), Default::default()), &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
        .map_err(|_| bad("not an OGG Vorbis, WAV or MP3 file".into()))?.format;
    let t = fm.default_track().ok_or_else(|| bad("no audio inside".into()))?;
    let id = t.id;
    let mut dec = symphonia::default::get_codecs().make(&t.codec_params, &DecoderOptions::default()).map_err(|_| bad("unsupported audio codec".into()))?;
    let (mut rate, mut out) = (RATE, vec![]);
    loop {
        let pk = match fm.next_packet() { Ok(p) => p, Err(_) => break };
        if pk.track_id() != id { continue; }
        match dec.decode(&pk) {
            Ok(a) => {
                let sp = *a.spec();
                rate = sp.rate;
                let n = sp.channels.count();
                if n == 0 { continue; }
                let mut b = SampleBuffer::<f32>::new(a.capacity() as u64, sp);
                b.copy_interleaved_ref(a);
                out.extend(b.samples().chunks_exact(n).map(|c| [c[0], c[if n > 1 { 1 } else { 0 }]]));
                if out.len() > rate as usize * 60 { break; }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(bad(e.to_string())),
        }
    }
    if out.is_empty() { return Err(bad("it contains no sound".into())); }
    Ok((rate, out))
}

/// Windowed-sinc resampling. `step` is input samples consumed per output sample.
fn resample(s: &[[f32; 2]], step: f64) -> Vec<[f32; 2]> {
    if (step - 1.).abs() < 1e-9 { return s.to_vec(); }
    let cut = (1. / step).min(1.);
    let r = (16. / cut).ceil() as i64;
    (0..(s.len() as f64 / step) as usize).map(|i| {
        let x = i as f64 * step;
        let c = x.floor() as i64;
        let (mut o, mut sum) = ([0f64; 2], 0.);
        for j in (c - r + 1).max(0)..=(c + r).min(s.len() as i64 - 1) {
            let d = x - j as f64;
            let sinc = if d.abs() < 1e-9 { 1. } else { let a = std::f64::consts::PI * d * cut; a.sin() / a };
            let w = 0.5 + 0.5 * (std::f64::consts::PI * d / r as f64).cos();
            let k = sinc * w;
            sum += k;
            for ch in 0..2 { o[ch] += s[j as usize][ch] as f64 * k; }
        }
        let g = if sum.abs() > 1e-6 && x > r as f64 && x < s.len() as f64 - r as f64 { 1. / sum } else { cut };
        [(o[0] * g) as f32, (o[1] * g) as f32]
    }).collect()
}

/// The finished sound, 16-bit stereo at 44.1 kHz. Used for both the Play button and the pack.
pub fn render(h: &Hit) -> Res<Vec<[i16; 2]>> {
    let (rate, mut s) = decode(Path::new(&h.path))?;
    let peak = s.iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
    if peak < 1e-4 { return Err("That sound file is silent".into()); }
    if h.trim { let i = s.iter().position(|f| f[0].abs().max(f[1].abs()) > peak * 0.02).unwrap_or(0); s.drain(..i); }
    let ratio = 2f64.powf(h.pitch.clamp(-12., 12.) as f64 / 12.);
    s.truncate((rate as f64 * MAX_SECONDS as f64 * ratio) as usize + 1);
    let mut s = resample(&s, rate as f64 / RATE as f64 * ratio);
    s.truncate(RATE as usize * MAX_SECONDS);
    let n = s.len();
    let fade = (RATE as usize / 200).min(n); // 5 ms, avoids a click at the end
    for i in 0..fade { let g = i as f32 / fade as f32; let f = &mut s[n - 1 - i]; f[0] *= g; f[1] *= g; }
    let v = h.volume.clamp(0., 2.);
    // Soft knee above 0.8 so boosted sounds saturate instead of crackling.
    let lim = |x: f32| { let a = x.abs(); if a <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) } };
    Ok(s.iter().map(|f| f.map(|x| (lim(x * v) * 32767.) as i16)).collect())
}

pub fn wav(s: &[[i16; 2]]) -> Vec<u8> {
    let n = s.len() as u32 * 4;
    let mut o = b"RIFF".to_vec();
    o.extend((36 + n).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes());
    for x in [1u16, 2] { o.extend(x.to_le_bytes()); }
    o.extend(RATE.to_le_bytes()); o.extend((RATE * 4).to_le_bytes());
    for x in [4u16, 16] { o.extend(x.to_le_bytes()); }
    o.extend(b"data"); o.extend(n.to_le_bytes());
    for f in s { for x in f { o.extend(x.to_le_bytes()); } }
    o
}

/// One of the game's own compiled sounds, ready to play.
pub fn unpack(b: &[u8]) -> Res<Vec<[i16; 2]>> {
    let r = Resource::parse(b)?;
    let c = r.kv(b"CTRL")?;
    let snd = c.get("m_vSound").ok_or("The game's sound layout has changed")?;
    let num = |k| snd.get(k).and_then(V::num).unwrap_or(0.) as u32;
    let (rate, s) = match (snd.get("m_nFormat").and_then(V::str), num("m_nChannels")) {
        (Some("MP3"), _) => decode_from(r.stream, Some("mp3"), "that sound")?,
        (Some("PCM16"), n @ 1..=2) => (num("m_nRate").max(8000), r.stream.chunks_exact(n as usize * 2).map(|f| { let at = |i: usize| i16::from_le_bytes([f[i], f[i + 1]]) as f32 / 32768.; [at(0), at(f.len() - 2)] }).collect()),
        _ => return Err("That sound is stored in a way Aimlock can't play.".into()),
    };
    Ok(resample(&s, rate as f64 / RATE as f64).iter().map(|f| f.map(|x| (x.clamp(-1., 1.) * 32767.) as i16)).collect())
}
/// False if the game repeats this sound, which `compile` can't keep, or if it holds nothing. The start of the file is enough.
pub fn plays_once(head: &[u8]) -> Option<bool> {
    let c = Resource::parse(head).ok()?.kv(b"CTRL").ok()?;
    let snd = c.get("m_vSound")?;
    Some(snd.get("m_nLoopStart").and_then(V::num).is_none_or(|x| x < 0.) && snd.get("m_nChannels").and_then(V::num)? > 0.)
}

/// Puts new PCM audio into a copy of one of the game's own compiled sounds.
pub fn compile(orig: &[u8], s: &[[i16; 2]]) -> Res<Vec<u8>> {
    let mut r = Resource::parse(orig)?;
    let mut c = r.kv(b"CTRL")?;
    let dur = s.len() as f64 / RATE as f64;
    let snd = c.get_mut("m_vSound").ok_or("The game's sound layout has changed")?;
    snd.set("m_nRate", V::I32(RATE as i32));
    snd.set("m_nFormat", V::S("PCM16".into(), 0));
    snd.set("m_nChannels", V::U32(2));
    snd.set("m_nLoopStart", V::I32(-1));
    snd.set("m_nLoopEnd", V::I32(0));
    snd.set("m_nSampleCount", V::U32(s.len() as u32));
    snd.set("m_flDuration", V::F(dur as f32 as f64));
    snd.set("m_nStreamingSize", V::U32(s.len() as u32 * 4));
    if let V::O(o) = snd { for (k, v) in o { if k == "m_nSeekTable" { *v = V::A(vec![]) } else if k == "m_encodedHeader" { *v = V::Blob(vec![]) } } }
    if let Some(curve) = c.get_mut("m_pEnvelopeAnalyzer").and_then(|e| e.get_mut("m_curve")) {
        let win = RATE as usize / 50;
        let y: Vec<f64> = s.chunks(win).map(|w| (w.iter().map(|f| { let m = (f[0] as f64 + f[1] as f64) / 65536.; m * m }).sum::<f64>() / w.len() as f64).sqrt()).collect();
        let sl = |i: usize| if i + 1 < y.len() { (y[i + 1] - y[i]) / 0.02 } else { 0. };
        let o = |k: &[(&str, V)]| V::O(k.iter().map(|(a, b)| (a.to_string(), b.clone())).collect());
        let t = || V::S("CURVE_TANGENT_LINEAR".into(), 0);
        curve.set("m_spline", V::A((0..y.len()).map(|i| o(&[("x", V::F(i as f64 * 0.02)), ("y", V::F(y[i])), ("m_flSlopeIncoming", V::F(if i > 0 { sl(i - 1) } else { 0. })), ("m_flSlopeOutgoing", V::F(sl(i)))])).collect()));
        curve.set("m_tangents", V::A(y.iter().map(|_| o(&[("m_nIncomingTangent", t()), ("m_nOutgoingTangent", t())])).collect()));
        curve.set("m_vDomainMins", V::A(vec![V::F(0.), V::F(0.)]));
        curve.set("m_vDomainMaxs", V::A(vec![V::F(dur), V::F(1.)]));
    }
    r.set_kv(b"CTRL", &c)?;
    r.stream = s.iter().flatten().flat_map(|x| x.to_le_bytes()).collect();
    Ok(r.build())
}

#[cfg(windows)]
pub fn play(w: Vec<u8>) {
    use windows_sys::Win32::Media::Audio::*;
    static NOW: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
    let mut g = NOW.lock().unwrap();
    // Stop first: the previous buffer must outlive its playback.
    unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0); }
    *g = w;
    unsafe { PlaySoundW(g.as_ptr() as *const u16, std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT); }
}
#[cfg(not(windows))]
pub fn play(_: Vec<u8>) {}
