//! Robot singer: a 28-band channel vocoder.
//!
//! Each lyric word is spoken once by the macOS `say` voice (cached as WAV). The word's band
//! envelopes are measured, time-stretched to the length of its note, and used to shape a
//! sawtooth carrier playing the melody from `song.rs`. The speech supplies the articulation
//! and the score supplies every pitch.

use crate::song::*;
use crate::synth::{Rng, SR, midi_hz};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::process::Command;

const BANDS: usize = 28;
/// Envelope hop: 240 samples = 5 ms (200 frames per second).
const HOP: usize = 240;
const FRAMES_PER_SEC: f32 = (SR / HOP) as f32;
type Frame = [f32; BANDS];

fn band_hz(b: usize) -> f32 {
    140.0 * (7800.0f32 / 140.0).powf(b as f32 / (BANDS - 1) as f32)
}

/// RBJ band-pass (0 dB peak), transposed direct form II.
#[derive(Clone, Copy)]
struct BandPass {
    b0: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}
impl BandPass {
    fn new(hz: f32, q: f32) -> Self {
        let w = TAU * hz / SR as f32;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }
    fn run(&mut self, x: f32) -> f32 {
        // b1 = 0, b2 = -b0
        let y = self.b0 * x + self.z1;
        self.z1 = -self.a1 * y + self.z2;
        self.z2 = -self.b0 * x - self.a2 * y;
        y
    }
}

fn bank() -> [BandPass; BANDS] {
    std::array::from_fn(|b| BandPass::new(band_hz(b), 8.5))
}

/// Mono samples of a PCM16 WAV, resampled to `SR` if needed.
fn read_wav(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(format!("{}: not a WAV file", path.display()));
    }
    let (mut channels, mut rate, mut bits) = (1usize, SR, 16usize);
    let mut data: &[u8] = &[];
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &bytes[pos + 8..(pos + 8 + len).min(bytes.len())];
        if id == b"fmt " && body.len() >= 16 {
            channels = u16::from_le_bytes([body[2], body[3]]) as usize;
            rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]) as usize;
            bits = u16::from_le_bytes([body[14], body[15]]) as usize;
        } else if id == b"data" {
            data = body;
        }
        pos += 8 + len + (len & 1);
    }
    if bits != 16 || channels == 0 {
        return Err(format!("{}: expected 16-bit PCM", path.display()));
    }
    let mono: Vec<f32> = data
        .chunks_exact(2 * channels)
        .map(|f| i16::from_le_bytes([f[0], f[1]]) as f32 / 32768.0)
        .collect();
    if rate == SR {
        return Ok(mono);
    }
    let ratio = rate as f32 / SR as f32;
    let n = (mono.len() as f32 / ratio) as usize;
    Ok((0..n)
        .map(|i| {
            let x = i as f32 * ratio;
            let j = x as usize;
            let a = mono[j.min(mono.len() - 1)];
            let b = mono[(j + 1).min(mono.len() - 1)];
            a + (b - a) * x.fract()
        })
        .collect())
}

/// What `say` should pronounce for a lyric word sung on its own.
fn spoken(word: &str) -> String {
    match word.to_lowercase().as_str() {
        "a" => "uh".into(),
        w => w.to_string(),
    }
}

/// Speak `word` with `say` (cached in `cache`) and return its trimmed, peak-normalized
/// band envelopes.
fn word_envelopes(word: &str, voice: &str, cache: &Path) -> Result<Vec<Frame>, String> {
    let safe: String = spoken(word)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let wav: PathBuf = cache.join(format!("{voice}_{safe}.wav"));
    if !wav.exists() {
        let status = Command::new("say")
            .args(["-v", voice, "-o"])
            .arg(&wav)
            .args(["--data-format=LEI16@48000", &spoken(word)])
            .status()
            .map_err(|e| format!("cannot run `say`: {e}"))?;
        if !status.success() {
            return Err(format!("`say` failed for {word:?} with voice {voice:?}"));
        }
    }
    let samples = read_wav(&wav)?;
    let mut filters = bank();
    let mut follow = [0.0f32; BANDS];
    let smooth = 1.0 - (-TAU * 60.0 / SR as f32).exp();
    let mut frames: Vec<Frame> = Vec::with_capacity(samples.len() / HOP + 1);
    for (i, &x) in samples.iter().enumerate() {
        for b in 0..BANDS {
            let y = filters[b].run(x).abs();
            follow[b] += smooth * (y - follow[b]);
        }
        if i % HOP == HOP - 1 {
            frames.push(follow);
        }
    }
    let energy: Vec<f32> = frames.iter().map(|f| f.iter().sum()).collect();
    let peak = energy.iter().cloned().fold(0.0f32, f32::max);
    if peak <= 1e-6 {
        return Err(format!("`say` produced silence for {word:?}"));
    }
    let loud = |e: &f32| *e > 0.04 * peak;
    let first = energy.iter().position(loud).unwrap_or(0);
    let last = energy.iter().rposition(loud).unwrap_or(frames.len() - 1);
    let mut out = frames[first..=last].to_vec();
    for f in out.iter_mut() {
        for v in f.iter_mut() {
            *v /= peak;
        }
    }
    Ok(out)
}

/// Stretch `src` to `len` frames. Consonant onsets and releases keep their natural speed and
/// only the middle (the vowel) is stretched, so long notes do not smear the consonants.
fn stretch(src: &[Frame], len: usize) -> Vec<Frame> {
    let m = src.len();
    let sample = |x: f32| -> Frame {
        let j = (x as usize).min(m - 1);
        let k = (j + 1).min(m - 1);
        let f = x.fract();
        std::array::from_fn(|b| src[j][b] + (src[k][b] - src[j][b]) * f)
    };
    if len <= m || m < 6 {
        return (0..len)
            .map(|i| sample(i as f32 * (m - 1) as f32 / (len.max(2) - 1) as f32))
            .collect();
    }
    let edge = (m / 3).min(24);
    (0..len)
        .map(|i| {
            if i < edge {
                sample(i as f32)
            } else if i >= len - edge {
                sample((m - (len - i)) as f32)
            } else {
                let u = (i - edge) as f32 / (len - 2 * edge) as f32;
                sample(edge as f32 + u * (m - 2 * edge) as f32)
            }
        })
        .collect()
}

/// A third above `midi`, staying in the A-minor scale.
fn third_above(midi: i32) -> i32 {
    const SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11]; // C major / A minor pitch classes
    let pc = midi.rem_euclid(12);
    let degree = SCALE.iter().position(|&p| p >= pc).unwrap_or(0);
    let up = degree + 2;
    (midi - pc) + SCALE[up % 7] + 12 * (up / 7) as i32
}

/// One vocoded voice: `envs` shapes a saw carrier following `pitch` (MIDI per frame, 0 = rest).
fn voice(envs: &[Frame], pitch: &[f32], detune: [f32; 3], seed: u32) -> Vec<f32> {
    let n = envs.len() * HOP;
    let mut out = vec![0.0f32; n];
    let mut filters = bank();
    let mut rng = Rng(seed);
    let gains: Frame = std::array::from_fn(|b| (band_hz(b) / 400.0).powf(0.6).min(5.0));
    // sibilants live in the top bands, where the carrier is mostly noise
    let noisy: Frame = std::array::from_fn(|b| ((band_hz(b) - 2400.0) / 2600.0).clamp(0.0, 1.0));
    let mut phases = [0.0f32, 0.37, 0.71, 0.19];
    let mut hz = 220.0f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let f = i / HOP;
        let frac = (i % HOP) as f32 / HOP as f32;
        let (cur, next) = (&envs[f], &envs[(f + 1).min(envs.len() - 1)]);
        if cur.iter().sum::<f32>() + next.iter().sum::<f32>() < 1e-5 {
            continue;
        }
        if pitch[f] > 0.0 {
            hz += (midi_hz(pitch[f]) - hz) * 0.0019; // ~11 ms portamento
        }
        let mut carrier = 0.0;
        for (p, d) in phases.iter_mut().zip([detune[0], detune[1], detune[2], 0.5]) {
            *p = (*p + hz * d / SR as f32).fract();
            carrier += (2.0 * *p - 1.0) * if d == 0.5 { 0.35 } else { 0.5 };
        }
        let noise = rng.next() * 0.7;
        let mut acc = 0.0;
        for b in 0..BANDS {
            let env = cur[b] + (next[b] - cur[b]) * frac;
            let x = carrier * (1.0 - noisy[b]) + noise * noisy[b];
            acc += filters[b].run(x) * env * gains[b];
        }
        *sample = acc;
    }
    out
}

/// Dry stereo vocal for the whole song: lead in the centre, plus a double and a diatonic-third
/// harmony left and right in the choruses and outro.
pub fn render_vocals(score: &Score, voice_name: &str, cache: &Path) -> Result<(Vec<f32>, Vec<f32>), String> {
    std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let n_frames = (song_sec() * FRAMES_PER_SEC) as usize + 1;
    let mut envs: Vec<Frame> = vec![[0.0; BANDS]; n_frames];
    let mut pitch = vec![0.0f32; n_frames];
    let mut harmony = vec![0.0f32; n_frames];
    let mut stacked = vec![false; n_frames];

    for w in &score.words {
        let src = word_envelopes(&w.text, voice_name, cache)?;
        let f0 = (w.t * FRAMES_PER_SEC) as usize;
        let len = (((w.dur - 0.025).max(0.09)) * FRAMES_PER_SEC) as usize;
        let shaped = stretch(&src, len);
        let (sec, _, _) = section_at(w.t);
        for (j, frame) in shaped.iter().enumerate() {
            let Some(dst) = envs.get_mut(f0 + j) else { break };
            let edge = ((j + 1) as f32 / 3.0).min((len - j) as f32 / 3.0).min(1.0);
            for b in 0..BANDS {
                dst[b] = dst[b].max(frame[b] * edge);
            }
            let m = w.midis[(j * w.midis.len() / len.max(1)).min(w.midis.len() - 1)];
            pitch[f0 + j] = m as f32;
            harmony[f0 + j] = third_above(m) as f32;
            stacked[f0 + j] = matches!(sec, Section::Chorus | Section::Outro);
        }
    }

    let lead = voice(&envs, &pitch, [1.0, 1.006, 0.994], 0x51F1_5EED);
    let stack_envs: Vec<Frame> = envs
        .iter()
        .zip(&stacked)
        .map(|(e, &on)| if on { *e } else { [0.0; BANDS] })
        .collect();
    let double = voice(&stack_envs, &pitch, [1.011, 0.989, 1.0], 0x0BAD_C0DE);
    let third = voice(&stack_envs, &harmony, [1.0, 1.007, 0.993], 0x7EA_CAFE);

    let n = lead.len();
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    for i in 0..n {
        l[i] = lead[i] + double[i] * 0.55 + third[i] * 0.25;
        r[i] = lead[i] + double[i] * 0.2 + third[i] * 0.6;
    }
    // Level the vocal: remove rumble, then a gentle soft-knee ceiling
    for ch in [&mut l, &mut r] {
        let a = 1.0 - (-TAU * 110.0 / SR as f32).exp();
        let mut z = 0.0;
        for s in ch.iter_mut() {
            z += a * (*s - z);
            *s -= z;
        }
    }
    let peak = l.iter().chain(&r).fold(0.0f32, |p, s| p.max(s.abs())).max(1e-6);
    for ch in [&mut l, &mut r] {
        for s in ch.iter_mut() {
            *s = (*s / peak * 2.2).tanh() * 0.5;
        }
    }
    Ok((l, r))
}
