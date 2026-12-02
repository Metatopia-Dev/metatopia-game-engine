//! Procedural instruments and mixdown for the score in `song.rs` (48 kHz stereo).
//!
//! Everything is synthesized: analog-style drums, a filtered saw bass, a detuned saw pad with
//! kick sidechain, a plucked arpeggio, Karplus-Strong guitars through a tanh amp, and a
//! glide-and-vibrato lead. Vocals come from `vocoder.rs`.

use crate::song::*;
use std::f32::consts::TAU;

pub const SR: usize = 48_000;
const SRF: f32 = SR as f32;

pub fn midi_hz(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

/// Deterministic white noise in -1..1 (xorshift32).
pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn lp_coeff(hz: f32) -> f32 {
    1.0 - (-TAU * hz / SRF).exp()
}

fn lowpass(buf: &mut [f32], hz: f32, poles: usize) {
    let a = lp_coeff(hz);
    for _ in 0..poles {
        let mut z = 0.0;
        for s in buf.iter_mut() {
            z += a * (*s - z);
            *s = z;
        }
    }
}

fn highpass(buf: &mut [f32], hz: f32) {
    let a = lp_coeff(hz);
    let mut z = 0.0;
    for s in buf.iter_mut() {
        z += a * (*s - z);
        *s -= z;
    }
}

fn saw(phase: f32) -> f32 {
    2.0 * phase.fract() - 1.0
}

fn idx(t: f32) -> usize {
    (t * SRF) as usize
}

// ─── Drums ─────────────────────────────────────────────────────────────────

fn kick(buf: &mut [f32], t0: f32, rng: &mut Rng) {
    let i0 = idx(t0);
    let mut phase = 0.0f32;
    for n in 0..idx(0.42) {
        let Some(out) = buf.get_mut(i0 + n) else { break };
        let t = n as f32 / SRF;
        phase += (55.0 + 120.0 * (-t * 32.0).exp()) / SRF;
        *out += (phase * TAU).sin() * (-t * 13.0).exp() + rng.next() * (-t * 420.0).exp() * 0.25;
    }
}

/// 80s snare: body tuned to the key (A3 + E4), bright noise and a short gated-reverb tail.
fn snare(buf: &mut [f32], t0: f32, rng: &mut Rng) {
    let i0 = idx(t0);
    let mut prev = 0.0;
    for n in 0..idx(0.3) {
        let Some(out) = buf.get_mut(i0 + n) else { break };
        let t = n as f32 / SRF;
        let white = rng.next();
        let bright = white - prev * 0.6;
        prev = white;
        let body = (TAU * 220.0 * t).sin() * (-t * 22.0).exp() * 0.55
            + (TAU * 329.63 * t).sin() * (-t * 30.0).exp() * 0.25;
        let gate = if t < 0.16 {
            0.22
        } else {
            0.22 * (-(t - 0.16) * 90.0).exp()
        };
        *out += body + bright * ((-t * 17.0).exp() * 0.6 + gate);
    }
}

fn hat(buf: &mut [f32], t0: f32, open: bool, rng: &mut Rng) {
    let i0 = idx(t0);
    let (len, decay) = if open { (0.32, 11.0) } else { (0.07, 75.0) };
    let (mut p1, mut p2) = (0.0, 0.0);
    for n in 0..idx(len) {
        let Some(out) = buf.get_mut(i0 + n) else { break };
        let t = n as f32 / SRF;
        let white = rng.next();
        // second difference = steep high-pass
        let hp = white - 2.0 * p1 + p2;
        p2 = p1;
        p1 = white;
        *out += hp * 0.25 * (-t * decay).exp();
    }
}

fn tom(buf: &mut [f32], t0: f32, hz: f32) {
    let i0 = idx(t0);
    let mut phase = 0.0f32;
    for n in 0..idx(0.5) {
        let Some(out) = buf.get_mut(i0 + n) else { break };
        let t = n as f32 / SRF;
        phase += hz * (1.0 + 0.6 * (-t * 18.0).exp()) / SRF;
        *out += (phase * TAU).sin() * (-t * 7.0).exp();
    }
}

fn crash(buf: &mut [f32], t0: f32, rng: &mut Rng) {
    let i0 = idx(t0);
    let (mut p1, mut p2) = (0.0, 0.0);
    for n in 0..idx(2.2) {
        let Some(out) = buf.get_mut(i0 + n) else { break };
        let t = n as f32 / SRF;
        let white = rng.next();
        let hp = white - 2.0 * p1 + p2;
        p2 = p1;
        p1 = white;
        *out += hp * 0.2 * ((-t * 2.1).exp() + 0.6 * (-t * 14.0).exp());
    }
}

// ─── Pitched instruments ───────────────────────────────────────────────────

fn bass_note(buf: &mut [f32], n: &Note) {
    let i0 = idx(n.t);
    let hz = midi_hz(n.midi as f32);
    let len = idx(n.dur + 0.03);
    let (mut z1, mut z2, mut phase) = (0.0f32, 0.0f32, 0.0f32);
    for k in 0..len {
        let Some(out) = buf.get_mut(i0 + k) else { break };
        let t = k as f32 / SRF;
        phase += hz / SRF;
        let osc = saw(phase) * 0.7 + (phase * TAU).sin() * 0.6 + saw(phase * 2.003) * 0.2;
        let a = lp_coeff(170.0 + 1500.0 * (-t * 9.0).exp());
        z1 += a * (osc - z1);
        z2 += a * (z1 - z2);
        let env = (t / 0.004).min(1.0)
            * (0.55 + 0.45 * (-t * 5.0).exp())
            * ((n.dur + 0.03 - t) / 0.03).clamp(0.0, 1.0);
        *out += z2 * env;
    }
}

fn pad_chord(l: &mut [f32], r: &mut [f32], c: &PadChord, cutoff: f32) {
    let i0 = idx(c.t);
    let len = idx(c.dur + 0.35);
    let mut tmp_l = vec![0.0f32; len];
    let mut tmp_r = vec![0.0f32; len];
    for (v, &m) in c.midis.iter().enumerate() {
        let hz = midi_hz(m as f32);
        let (mut pa, mut pb) = (0.13 * v as f32, 0.57 + 0.21 * v as f32);
        for k in 0..len {
            pa += hz * 1.004 / SRF;
            pb += hz * 0.996 / SRF;
            let (a, b) = (saw(pa), saw(pb));
            tmp_l[k] += a * 0.7 + b * 0.3;
            tmp_r[k] += b * 0.7 + a * 0.3;
        }
    }
    lowpass(&mut tmp_l, cutoff, 2);
    lowpass(&mut tmp_r, cutoff, 2);
    for k in 0..len {
        let t = k as f32 / SRF;
        let env = (t / 0.12).min(1.0) * ((c.dur + 0.35 - t) / 0.35).clamp(0.0, 1.0);
        if let (Some(ol), Some(or)) = (l.get_mut(i0 + k), r.get_mut(i0 + k)) {
            *ol += tmp_l[k] * env;
            *or += tmp_r[k] * env;
        }
    }
}

fn arp_note(buf: &mut [f32], n: &Note) {
    let i0 = idx(n.t);
    let hz = midi_hz(n.midi as f32);
    let (mut z, mut phase) = (0.0f32, 0.0f32);
    for k in 0..idx(0.4) {
        let Some(out) = buf.get_mut(i0 + k) else { break };
        let t = k as f32 / SRF;
        phase += hz / SRF;
        let sq = if phase.fract() < 0.5 { 1.0 } else { -1.0 };
        let osc = sq * 0.5 + saw(phase * 1.005) * 0.5;
        z += lp_coeff(700.0 + 3800.0 * (-t * 14.0).exp()) * (osc - z);
        *out += z * (-t * 10.0).exp() * (t / 0.002).min(1.0);
    }
}

/// Karplus-Strong plucked string.
fn pluck(buf: &mut [f32], t0: f32, dur: f32, midi: i32, palm: bool, gain: f32, rng: &mut Rng) {
    let period = (SRF / midi_hz(midi as f32)).round().max(2.0) as usize;
    let mut line: Vec<f32> = (0..period).map(|_| rng.next()).collect();
    // soften the pick attack (more for palm mutes)
    for _ in 0..if palm { 6 } else { 2 } {
        let first = line[0];
        for i in 0..period {
            let next = if i + 1 < period { line[i + 1] } else { first };
            line[i] = 0.5 * (line[i] + next);
        }
    }
    let i0 = idx(t0);
    let sustain = if palm { 0.986 } else { 0.9982 };
    let hold = idx(dur);
    let mut p = 0usize;
    for k in 0..hold + idx(0.08) {
        let Some(out) = buf.get_mut(i0 + k) else { break };
        let cur = line[p];
        let next = line[(p + 1) % period];
        let fb = if k < hold { sustain } else { 0.93 };
        line[p] = 0.5 * (cur + next) * fb;
        p = (p + 1) % period;
        *out += cur * gain;
    }
}

fn power_chord(buf: &mut [f32], g: &GuitarNote, rng: &mut Rng) {
    let palm = g.kind == GuitarKind::Palm;
    for (i, off) in [0, 7, 12].iter().enumerate() {
        // strings a few milliseconds apart: a downstroke
        pluck(
            buf,
            g.t + i as f32 * 0.006,
            g.dur,
            g.midi + off,
            palm,
            if palm { 0.9 } else { 0.6 },
            rng,
        );
    }
}

/// Amp: tighten the lows, saturate, then roll off like a speaker cabinet.
fn amp(buf: &mut [f32], drive: f32, cab_hz: f32) {
    highpass(buf, 95.0);
    for s in buf.iter_mut() {
        *s = (*s * drive).tanh();
    }
    lowpass(buf, cab_hz, 2);
}

/// Monophonic lead with portamento between notes and delayed vibrato.
fn lead_line(buf: &mut [f32], notes: &[Note]) {
    let mut cur_hz = notes.first().map_or(440.0, |n| midi_hz(n.midi as f32));
    let (mut p1, mut p2, mut p3) = (0.0f32, 0.33f32, 0.0f32);
    for n in notes {
        let target = midi_hz(n.midi as f32);
        let i0 = idx(n.t);
        let len = idx(n.dur + 0.05);
        for k in 0..len {
            let Some(out) = buf.get_mut(i0 + k) else { break };
            let t = k as f32 / SRF;
            cur_hz += (target - cur_hz) * 0.0022;
            let depth = ((t - 0.18) / 0.2).clamp(0.0, 1.0) * 0.011;
            let hz = cur_hz * (1.0 + depth * (TAU * 5.6 * (n.t + t)).sin());
            p1 += hz * 1.003 / SRF;
            p2 += hz * 0.997 / SRF;
            p3 += hz * 0.5 / SRF;
            let sub = if p3.fract() < 0.5 { 0.3 } else { -0.3 };
            let env = (t / 0.004).min(1.0) * ((n.dur + 0.05 - t) / 0.05).clamp(0.0, 1.0);
            *out += (saw(p1) + saw(p2) + sub) * 0.5 * env;
        }
    }
}

// ─── Effects ───────────────────────────────────────────────────────────────

/// Ping-pong delay (wet signal only).
fn ping_pong(input: &[f32], delay_sec: f32, feedback: f32) -> (Vec<f32>, Vec<f32>) {
    let d = idx(delay_sec).max(1);
    let n = input.len();
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    for i in d..n {
        l[i] = input[i - d] + r[i - d] * feedback;
        r[i] = l[i - d] * feedback;
    }
    // r currently lags l by one delay; fold the first echo into both sides
    for i in d..n {
        r[i] += l[i - d] * 0.5;
    }
    (l, r)
}

/// Small Schroeder reverb (wet signal only), decorrelated left/right.
fn reverb(input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let combs = [1687usize, 1601, 2053, 2251, 1867, 1777];
    let allpasses = [347usize, 113, 557];
    let run = |spread: usize| {
        let mut out = vec![0.0f32; input.len()];
        for &c in &combs {
            let len = c + spread;
            let mut line = vec![0.0f32; len];
            let (mut p, mut damp) = (0usize, 0.0f32);
            for (i, &x) in input.iter().enumerate() {
                let y = line[p];
                damp += 0.35 * (y - damp);
                line[p] = x + damp * 0.83;
                p = (p + 1) % len;
                out[i] += y;
            }
        }
        for &a in &allpasses {
            let len = a + spread;
            let mut line = vec![0.0f32; len];
            let mut p = 0usize;
            for s in out.iter_mut() {
                let delayed = line[p];
                let x = *s;
                line[p] = x + delayed * 0.5;
                *s = delayed - x * 0.5;
                p = (p + 1) % len;
            }
        }
        for s in out.iter_mut() {
            *s /= combs.len() as f32;
        }
        out
    };
    (run(0), run(31))
}

// ─── Mixdown ───────────────────────────────────────────────────────────────

pub struct Stems {
    pub names: Vec<&'static str>,
    pub rms: Vec<f32>,
    /// The vocal's share of the finished mix (dry vocal + its delay; `mix - vocal` is the band).
    pub vocal: (Vec<f32>, Vec<f32>),
}

fn rms(buf: &[f32]) -> f32 {
    (buf.iter().map(|s| s * s).sum::<f32>() / buf.len().max(1) as f32).sqrt()
}

/// Render the full song. `vocals` is the dry stereo vocal from the vocoder, if any.
pub fn render(score: &Score, vocals: Option<(Vec<f32>, Vec<f32>)>) -> (Vec<f32>, Vec<f32>, Stems) {
    let n = idx(song_sec());
    let mut rng = Rng(0x9E37_79B9);
    let mono = || vec![0.0f32; n];

    let (mut kicks, mut snares, mut hats, mut toms, mut cymbals) = (mono(), mono(), mono(), mono(), mono());
    for h in &score.drums {
        match h.drum {
            Drum::Kick => kick(&mut kicks, h.t, &mut rng),
            Drum::Snare => snare(&mut snares, h.t, &mut rng),
            Drum::Hat => hat(&mut hats, h.t, false, &mut rng),
            Drum::OpenHat => hat(&mut hats, h.t, true, &mut rng),
            Drum::TomHi => tom(&mut toms, h.t, 196.0),
            Drum::TomMid => tom(&mut toms, h.t, 147.0),
            Drum::TomLo => tom(&mut toms, h.t, 98.0),
            Drum::Crash => crash(&mut cymbals, h.t, &mut rng),
        }
    }

    // Sidechain: everything sustained ducks under the kick
    let mut duck = vec![1.0f32; n];
    for h in score.drums.iter().filter(|h| h.drum == Drum::Kick) {
        let i0 = idx(h.t);
        for k in 0..idx(0.4) {
            let Some(d) = duck.get_mut(i0 + k) else { break };
            *d = d.min(1.0 - (-(k as f32 / SRF) * 9.0).exp());
        }
    }

    let mut bass = mono();
    for b in &score.bass {
        bass_note(&mut bass, b);
    }

    let (mut pad_l, mut pad_r) = (mono(), mono());
    for c in &score.pad {
        let (sec, _, _) = section_at(c.t + 0.01);
        let cutoff = match sec {
            Section::Chorus | Section::Solo | Section::Outro => 2600.0,
            Section::Pre => 1900.0,
            _ => 1200.0,
        };
        pad_chord(&mut pad_l, &mut pad_r, c, cutoff);
    }

    let mut arp = mono();
    for a in &score.arp {
        arp_note(&mut arp, a);
    }

    let (mut gtr, mut clean) = (mono(), mono());
    for g in &score.guitar {
        match g.kind {
            GuitarKind::Clean => pluck(&mut clean, g.t, g.dur, g.midi, false, 0.9, &mut rng),
            _ => power_chord(&mut gtr, g, &mut rng),
        }
    }
    amp(&mut gtr, 5.0, 4200.0);
    lowpass(&mut clean, 5200.0, 1);

    let mut lead = mono();
    lead_line(&mut lead, &score.lead);
    amp(&mut lead, 3.2, 3600.0);

    let (vox_l, vox_r) = vocals.unwrap_or_else(|| (mono(), mono()));

    // Sends
    let dotted_eighth = 3.0 * step_sec();
    let (arp_dl, arp_dr) = ping_pong(&arp, dotted_eighth, 0.4);
    let (lead_dl, lead_dr) = ping_pong(&lead, dotted_eighth, 0.45);
    let (vox_dl, vox_dr) = ping_pong(
        &vox_l
            .iter()
            .zip(&vox_r)
            .map(|(a, b)| 0.5 * (a + b))
            .collect::<Vec<_>>(),
        4.0 * step_sec(),
        0.3,
    );
    let send: Vec<f32> = (0..n)
        .map(|i| {
            snares[i] * 0.5 + toms[i] * 0.3 + lead[i] * 0.35 + clean[i] * 0.5 + (vox_l[i] + vox_r[i]) * 0.3
        })
        .collect();
    let (rev_l, rev_r) = reverb(&send);

    // Arrangement dynamics: the band drops back in verses and the bridge so the choruses lift,
    // and the sustained instruments make room whenever the singer is on a word.
    let mut level = vec![1.0f32; n];
    let mut singing = vec![0.0f32; n];
    for (i, lv) in level.iter_mut().enumerate() {
        *lv = match section_at(i as f32 / SRF).0 {
            Section::Chorus | Section::Solo => 1.0,
            Section::Pre | Section::Outro => 0.86,
            Section::Intro | Section::Verse => 0.76,
            Section::Bridge => 0.68,
        };
    }
    for w in &score.words {
        for s in singing.iter_mut().skip(idx(w.t)).take(idx(w.dur)) {
            *s = 1.0;
        }
    }
    lowpass(&mut level, 4.0, 1);
    lowpass(&mut singing, 12.0, 1);

    const VOX: f32 = 1.75;
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    let mut stem_l = vec![0.0f32; n];
    let mut stem_r = vec![0.0f32; n];
    for i in 0..n {
        let d = duck[i];
        let pump = 0.35 + 0.65 * d;
        let room = 1.0 - 0.28 * singing[i];
        let centre = kicks[i] * 0.72 + snares[i] * 0.55 + bass[i] * 0.5 * (0.6 + 0.4 * d) + toms[i] * 0.5;
        let band_l = centre
            + hats[i] * 0.22
            + cymbals[i] * 0.3
            + (pad_l[i] * 0.075 * pump + (arp[i] * 0.16 + arp_dl[i] * 0.09) * pump + gtr[i] * 0.17) * room
            + clean[i] * 0.26
            + lead[i] * 0.19
            + lead_dl[i] * 0.08
            + rev_l[i] * 0.5;
        let band_r = centre
            + hats[i] * 0.3
            + cymbals[i] * 0.24
            + (pad_r[i] * 0.075 * pump + (arp[i] * 0.12 + arp_dr[i] * 0.11) * pump + gtr[i] * 0.22) * room
            + clean[i] * 0.2
            + lead[i] * 0.23
            + lead_dr[i] * 0.08
            + rev_r[i] * 0.5;
        stem_l[i] = vox_l[i] * VOX + vox_dl[i] * 0.12;
        stem_r[i] = vox_r[i] * VOX + vox_dr[i] * 0.12;
        l[i] = band_l * level[i] + stem_l[i];
        r[i] = band_r * level[i] + stem_r[i];
    }

    // Glue: soft-clip, short fades, peak-normalize to -1 dBFS
    let fade = idx(1.6);
    let mut peak = 0.0f32;
    for i in 0..n {
        let g = (i as f32 / 480.0).min(1.0) * ((n - i) as f32 / fade as f32).min(1.0);
        // the stem gets the same per-sample gain the master applies, so stems still sum to the mix
        let (pre_l, pre_r) = (l[i], r[i]);
        l[i] = (l[i] * 0.6).tanh() * g;
        r[i] = (r[i] * 0.6).tanh() * g;
        stem_l[i] *= if pre_l.abs() > 1e-9 { l[i] / pre_l } else { 0.6 * g };
        stem_r[i] *= if pre_r.abs() > 1e-9 { r[i] / pre_r } else { 0.6 * g };
        peak = peak.max(l[i].abs()).max(r[i].abs());
    }
    let norm = 0.89 / peak.max(1e-6);
    for i in 0..n {
        l[i] *= norm;
        r[i] *= norm;
        stem_l[i] *= norm;
        stem_r[i] *= norm;
    }

    let stems = Stems {
        vocal: (stem_l, stem_r),
        names: vec![
            "kick", "snare", "hats", "toms", "cymbals", "bass", "pad", "arp", "guitar", "clean", "lead",
            "vocals",
        ],
        rms: vec![
            rms(&kicks) * 0.72,
            rms(&snares) * 0.55,
            rms(&hats) * 0.26,
            rms(&toms) * 0.5,
            rms(&cymbals) * 0.27,
            rms(&bass) * 0.5,
            rms(&pad_l) * 0.075,
            rms(&arp) * 0.14,
            rms(&gtr) * 0.2,
            rms(&clean) * 0.23,
            rms(&lead) * 0.21,
            rms(&vox_l) * VOX,
        ],
    };
    (l, r, stems)
}

/// Write a 16-bit stereo PCM WAV.
pub fn write_wav(path: &std::path::Path, l: &[f32], r: &[f32]) -> std::io::Result<()> {
    let data_len = (l.len() * 4) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&(SR as u32).to_le_bytes());
    out.extend_from_slice(&(SR as u32 * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for (a, b) in l.iter().zip(r) {
        out.extend_from_slice(&((a.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        out.extend_from_slice(&((b.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, out)
}
