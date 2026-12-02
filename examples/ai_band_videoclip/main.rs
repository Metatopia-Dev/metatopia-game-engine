//! AI BAND VIDEOCLIP: "Parallel Lines" by The Geodesics.
//!
//! A four-piece robot band (vocals + keys, guitar, bass, drums) performs an original
//! synthwave-rock song in front of a black hole. The song is written as data (`song.rs`),
//! synthesized from scratch (`synth.rs`), sung by a channel vocoder driven by the macOS `say`
//! voice (`vocoder.rs`), and performed by IK-posed robots (`stage.rs`) whose every motion comes
//! from the same score.
//!
//! ```bash
//! # Watch and listen (synthesizes the song on first run)
//! cargo run --release --example ai_band_videoclip
//!
//! # Write the song, the captions, or offscreen frames
//! cargo run --release --example ai_band_videoclip -- --write-audio parallel_lines.wav
//! cargo run --release --example ai_band_videoclip -- --write-srt parallel_lines.srt
//! cargo run --release --example ai_band_videoclip -- --write-score parallel_lines.json
//! cargo run --release --example ai_band_videoclip -- --start 35 --capture frames --frames 300 --fps 30
//!
//! # Full music video (frames + audio -> mp4)
//! ./scripts/record_ai_band_videoclip.sh
//! ```

mod font;
mod song;
mod stage;
mod synth;
mod vocoder;

use metatopia_engine::quickstart::*;
use std::path::{Path, PathBuf};

const CACHE_DIR: &str = "target/ai_band_videoclip";

struct BandClip {
    stage: stage::Stage,
    /// Song time of frame zero (`--start`), so a capture can begin anywhere in the song.
    start: f32,
    t: f32,
    aspect: f32,
    /// Song to play in the interactive window.
    music: Option<PathBuf>,
    playing: bool,
}

impl GameApp for BandClip {
    fn title(&self) -> &str {
        "Parallel Lines - The Geodesics (Metatopia Engine)"
    }
    fn grab_cursor(&self) -> bool {
        false
    }
    fn is_dynamic_mesh(&self) -> bool {
        true
    }
    fn shader_source(&self) -> String {
        std::fs::read_to_string("shaders/ai_band_stage.wgsl")
            .unwrap_or_else(|_| include_str!("../../shaders/ai_band_stage.wgsl").to_string())
    }

    fn update(&mut self, ctx: &mut UpdateCtx) {
        if ctx.key_pressed(VirtualKey::Escape) {
            ctx.quit();
        }
        if let Some(path) = self.music.as_ref().filter(|_| !self.playing) {
            ctx.audio.play_music(&path.to_string_lossy());
            self.playing = true;
        }
        // the interactive window loops with the music; a capture runs straight through
        self.t = if self.music.is_some() {
            ctx.time % song::song_sec()
        } else {
            ctx.time + self.start
        };
        self.aspect = ctx.resolution.0 as f32 / ctx.resolution.1.max(1) as f32;

        let (pos, target) = stage::camera(self.t);
        let dir = target - pos;
        ctx.camera.position = pos;
        ctx.camera.yaw = dir.z.atan2(dir.x);
        ctx.camera.pitch = (dir.y / cgmath::InnerSpace::magnitude(dir)).asin();

        let s = self.stage.signals(self.t);
        let sc = &mut *ctx.scene;
        sc.sun_direction = [0.25, 0.75, 0.6, 1.5];
        sc.sun_color = [1.0, 0.95, 0.9, 0.0];
        sc.light0_pos = [0.0, 3.4, -2.6, 10.0];
        sc.light0_color = [1.0, 0.6, 0.2, 14.0 * s.kick * s.energy];
        sc.params = [self.t, s.fade, s.energy, s.beat];
        sc.game_data = [s.kick, s.snare, s.vocal, s.kick_age];
        sc.extra0 = [0.0, 0.9, s.guitarist[0], s.guitarist[1]];
        sc.extra1 = [-3.0, -0.4, 0.0, -3.2];
    }

    fn build_mesh(&self) -> (Vec<GameVertex>, Vec<u32>) {
        self.stage.build(self.t, self.aspect)
    }
}

/// Synthesize the song to `path`. Falls back to an instrumental if `say` is unavailable.
fn write_audio(
    score: &song::Score,
    path: &Path,
    voice: &str,
    vocals: bool,
    stems_dir: Option<&Path>,
) -> Result<(), String> {
    let vox = if vocals {
        match vocoder::render_vocals(score, voice, &Path::new(CACHE_DIR).join("words")) {
            Ok(v) => Some(v),
            Err(e) => {
                eprintln!("Vocals unavailable ({e}); rendering the instrumental.");
                None
            }
        }
    } else {
        None
    };
    if std::env::args().any(|a| a == "--only-vocals") {
        // dry vocoder output on its own, for checking the singer
        let (l, r) = vox.ok_or("no vocals to write")?;
        return synth::write_wav(path, &l, &r).map_err(|e| e.to_string());
    }
    let (l, r, stems) = synth::render(score, vox);
    synth::write_wav(path, &l, &r).map_err(|e| e.to_string())?;
    if let Some(dir) = stems_dir {
        // exact additive split of the finished mix: vocals.wav + band.wav == the mix
        let (vl, vr) = &stems.vocal;
        let band_l: Vec<f32> = l.iter().zip(vl).map(|(m, v)| m - v).collect();
        let band_r: Vec<f32> = r.iter().zip(vr).map(|(m, v)| m - v).collect();
        synth::write_wav(&dir.join("vocals.wav"), vl, vr).map_err(|e| e.to_string())?;
        synth::write_wav(&dir.join("band.wav"), &band_l, &band_r).map_err(|e| e.to_string())?;
    }
    println!(
        "Wrote {} ({:.1} s, 48 kHz stereo)",
        path.display(),
        song::song_sec()
    );
    for (name, level) in stems.names.iter().zip(&stems.rms) {
        println!(
            "  {name:<8} {:>6.1} dB RMS in the mix",
            20.0 * level.max(1e-9).log10()
        );
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let voice = value("--voice").unwrap_or_else(|| "Samantha".to_string());
    let score = song::Score::build();

    if has("--info") {
        println!(
            "Parallel Lines: {} bars at {} BPM, {:.2} s, {} words in {} lines, {} drum hits",
            song::TOTAL_BARS,
            song::BPM,
            song::song_sec(),
            score.words.len(),
            score.lines.len(),
            score.drums.len()
        );
        return;
    }
    if let Some(path) = value("--write-score") {
        std::fs::write(&path, score.json()).expect("write score");
        println!("Wrote {path}");
        return;
    }
    if let Some(path) = value("--write-srt") {
        std::fs::write(&path, score.srt()).expect("write captions");
        println!("Wrote {path}");
        return;
    }
    if let Some(path) = value("--write-audio") {
        if let Err(e) = write_audio(
            &score,
            Path::new(&path),
            &voice,
            !has("--no-vocals"),
            value("--stems").as_deref().map(Path::new),
        ) {
            eprintln!("Audio render failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    let capturing = has("--capture");
    let music = if capturing {
        None
    } else {
        let wav = Path::new(CACHE_DIR).join("parallel_lines.wav");
        if !wav.exists() {
            println!("Synthesizing the song (first run only)...");
            if let Err(e) = write_audio(&score, &wav, &voice, true, None) {
                eprintln!("Audio render failed: {e}");
            }
        }
        wav.exists().then_some(wav)
    };
    let start: f32 = value("--start").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    run_game(BandClip {
        stage: stage::Stage::new(score),
        start,
        t: start,
        aspect: 16.0 / 9.0,
        music,
        playing: false,
    });
}
