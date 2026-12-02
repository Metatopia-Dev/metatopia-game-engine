//! Score for "Parallel Lines" by The Geodesics: 64 bars at 110 BPM in A minor.
//!
//! One event list drives both the synthesizer (`synth.rs`, `vocoder.rs`) and the stage
//! animation (`stage.rs`), so every stick hit, strum and sung word lands on the same timestamp
//! in the audio and in the picture.

pub const BPM: f32 = 110.0;
pub const TOTAL_BARS: usize = 64;
pub const STEPS_PER_BAR: usize = 16;
/// Ring-out after the last bar.
pub const TAIL_SEC: f32 = 2.4;

pub fn step_sec() -> f32 {
    60.0 / BPM / 4.0
}
pub fn beat_sec() -> f32 {
    60.0 / BPM
}
pub fn bar_sec() -> f32 {
    step_sec() * STEPS_PER_BAR as f32
}
pub fn song_sec() -> f32 {
    TOTAL_BARS as f32 * bar_sec() + TAIL_SEC
}
fn at(bar: usize, step: usize) -> f32 {
    (bar * STEPS_PER_BAR + step) as f32 * step_sec()
}

// ─── Form ──────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Intro,
    Verse,
    Pre,
    Chorus,
    Solo,
    Bridge,
    Outro,
}

/// `(section, first bar, length in bars)`
pub const FORM: [(Section, usize, usize); 10] = [
    (Section::Intro, 0, 4),
    (Section::Verse, 4, 8),
    (Section::Pre, 12, 4),
    (Section::Chorus, 16, 8),
    (Section::Verse, 24, 8),
    (Section::Pre, 32, 4),
    (Section::Chorus, 36, 8),
    (Section::Solo, 44, 4),
    (Section::Bridge, 48, 4),
    (Section::Chorus, 52, 8),
];

/// Section containing `bar`, the bar's index inside it and the section length.
pub fn section_at_bar(bar: usize) -> (Section, usize, usize) {
    for &(s, start, len) in &FORM {
        if bar >= start && bar < start + len {
            return (s, bar - start, len);
        }
    }
    (Section::Outro, bar.saturating_sub(60), 4)
}

pub fn section_at(t: f32) -> (Section, usize, usize) {
    section_at_bar(((t.max(0.0) / bar_sec()) as usize).min(TOTAL_BARS - 1))
}

/// Stage energy per section, 0..1 (lights, body motion, camera speed).
pub fn energy(s: Section) -> f32 {
    match s {
        Section::Intro => 0.45,
        Section::Verse => 0.55,
        Section::Pre => 0.75,
        Section::Chorus | Section::Solo => 1.0,
        Section::Bridge => 0.35,
        Section::Outro => 0.7,
    }
}

// ─── Harmony ───────────────────────────────────────────────────────────────

/// Triad given by its bass-register root (MIDI note) and quality.
#[derive(Clone, Copy, Debug)]
pub struct Chord {
    pub root: i32,
    pub minor: bool,
}
impl Chord {
    pub fn third(&self) -> i32 {
        if self.minor { 3 } else { 4 }
    }
}
const AM: Chord = Chord {
    root: 33,
    minor: true,
};
const F: Chord = Chord {
    root: 29,
    minor: false,
};
const C: Chord = Chord {
    root: 36,
    minor: false,
};
const G: Chord = Chord {
    root: 31,
    minor: false,
};
const DM: Chord = Chord {
    root: 38,
    minor: true,
};
const E: Chord = Chord {
    root: 28,
    minor: false,
};

pub fn chord_at_bar(bar: usize) -> Chord {
    let (s, k, _) = section_at_bar(bar);
    match s {
        Section::Intro | Section::Verse | Section::Solo => [AM, F, C, G][k % 4],
        Section::Pre => [DM, F, G, G][k % 4],
        Section::Chorus => [F, G, C, AM, F, G, AM, AM][k % 8],
        Section::Bridge => [DM, F, G, E][k % 4],
        Section::Outro => [F, G, AM, AM][k % 4],
    }
}

// ─── Lyrics ────────────────────────────────────────────────────────────────
//
// One entry per two-bar line: `(first bar, tokens)`. A token is `word:eighths:pitches`
// (`_` in a word is a space, `-` separates the pitches sung across the word) or `_:eighths`
// for a rest. `|` marks a bar line and is ignored. Every bar must add up to 8 eighths.

const CHORUS: [&str; 4] = [
    "Bend:2:c5 the:1:c5 space:2:c5 between:2:a4-c5 us:1:a4 | _:1 let:1:g4 the:1:g4 parallel:2:b4-b4-g4 lines:1:b4 meet:2:d5",
    "I'm:1:e5 falling:2:e5-d5 on:1:c5 a:1:c5 geodesic:3:c5-d5-e5-c5 | _:1 straight:1:a4 into:2:c5-a4 your:1:a4 gravity:3:c5-b4-a4",
    "Bend:2:c5 the:1:c5 space:2:c5 between:2:a4-c5 us:1:a4 | _:1 there:1:g4 is:1:g4 nothing:2:b4-g4 in:1:b4 between:2:b4-d5",
    "_:1 just:2:c5 your:1:b4 curve:4:a4 | _:1 and:2:g4 me:5:a4",
];

const VERSE_1: [&str; 4] = [
    "_:1 They:1:e4 told:1:e4 me:1:d4 parallel:2:e4-g4-e4 lines:2:e4 | never:2:f4-f4 ever:2:e4-e4 meet:3:c4 _:1",
    "_:1 Side:1:e4 by:1:e4 side:1:g4 forever:3:g4-a4-g4 _:1 | on:1:d4 a:1:d4 flat:1:d4 and:1:e4 frozen:2:d4-b3 sheet:2:d4",
    "_:1 But:1:e4 I've:1:e4 seen:1:d4 the:1:e4 starlight:3:g4-e4 | lean:2:f4 around:2:e4-f4 the:1:e4 sun:3:c4",
    "_:1 And:1:e4 nothing:2:g4-g4 here:1:g4 is:1:a4 straight:2:g4 | my:1:d4 love:2:e4 once:1:d4 gravity's:2:d4-d4-b3 begun:2:b3-d4",
];

const VERSE_2: [&str; 4] = [
    "_:1 You:1:e4 drew:1:e4 a:1:d4 triangle:3:e4-g4-e4 _:1 | on:1:f4 the:1:f4 surface:2:e4-e4 of:1:e4 a:1:d4 sphere:2:c4",
    "_:1 Its:1:e4 angles:2:g4-g4 summed:1:g4 to:1:a4 more:2:g4 | than:1:d4 they:1:d4 ever:2:e4-d4 taught:1:d4 us:1:b3 here:2:d4",
    "_:1 If:1:e4 the:1:e4 map:1:d4 says:1:e4 we're:1:g4 apart:2:e4-e4 | then:1:f4 the:1:f4 map:2:e4 is:1:f4 insincere:3:e4-d4-c4",
    "_:1 A:1:e4 hyperbolic:3:g4-g4-a4-g4 heart:1:g4 has:1:a4 room:1:g4 | for:1:d4 infinity:3:d4-e4-d4-b3 in:1:b3 here:3:d4",
];

const PRE_A: &str = "_:2 So:1:d4 curve:2:f4 the:1:f4 night:2:a4 | _:3 curve:2:f4 the:1:f4 floor:2:a4";
const PRE_1B: &str = "_:1 fold:2:g4 the:1:g4 distance:2:b4-g4 to:1:g4 your:1:a4 | door:6:b4 _:2";
const PRE_2B: &str = "_:1 walk:2:g4 the:1:g4 portal:2:b4-g4 through:1:g4 my:1:a4 | door:6:b4 _:2";

const BRIDGE: [&str; 2] = [
    "_:1 At:1:d4 the:1:d4 event:2:f4-f4 horizon:3:f4-a4-f4 | _:1 time:2:a4 slows:1:a4 to:1:a4 a:1:g4 crawl:2:a4",
    "_:1 I:1:g4 will:1:g4 orbit:2:b4-g4 you:1:g4 until:2:b4-d5 | the:1:d5 last:1:e5 of:1:d5 the:1:b4 stars:2:d5 fall:2:e5",
];

const OUTRO: [&str; 2] = [
    "Bend:2:c5 the:1:c5 space:2:c5 between:2:a4-c5 us:1:a4 | _:8",
    "_:2 parallel:2:a4-a4-g4 lines:2:a4 meet:10:c5",
];

fn lyric_sheet() -> Vec<(usize, &'static str)> {
    let mut sheet = Vec::new();
    let mut block = |start: usize, lines: &[&'static str]| {
        for (i, l) in lines.iter().enumerate() {
            sheet.push((start + 2 * i, *l));
        }
    };
    block(4, &VERSE_1);
    block(12, &[PRE_A, PRE_1B]);
    block(16, &CHORUS);
    block(24, &VERSE_2);
    block(32, &[PRE_A, PRE_2B]);
    block(36, &CHORUS);
    block(48, &BRIDGE);
    block(52, &CHORUS);
    block(60, &OUTRO);
    sheet
}

/// `"a4"`, `"c#5"` -> MIDI note number (A4 = 69).
fn note(name: &str) -> i32 {
    let b = name.as_bytes();
    let pc = match b[0].to_ascii_lowercase() {
        b'c' => 0,
        b'd' => 2,
        b'e' => 4,
        b'f' => 5,
        b'g' => 7,
        b'a' => 9,
        b'b' => 11,
        other => panic!("bad note letter {}", other as char),
    };
    let (sharp, rest) = if b.get(1) == Some(&b'#') {
        (1, &name[2..])
    } else {
        (0, &name[1..])
    };
    let octave: i32 = rest.parse().expect("note octave");
    pc + sharp + (octave + 1) * 12
}

// ─── Events ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drum {
    Kick,
    Snare,
    Hat,
    OpenHat,
    TomHi,
    TomMid,
    TomLo,
    Crash,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand {
    Left,
    Right,
    Foot,
}

#[derive(Clone, Copy, Debug)]
pub struct DrumHit {
    pub t: f32,
    pub drum: Drum,
    pub hand: Hand,
}

#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub t: f32,
    pub dur: f32,
    pub midi: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct PadChord {
    pub t: f32,
    pub dur: f32,
    pub midis: [i32; 3],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuitarKind {
    /// Palm-muted power-chord chug.
    Palm,
    /// Ringing distorted power chord.
    Chord,
    /// Clean single plucked string.
    Clean,
}

#[derive(Clone, Copy, Debug)]
pub struct GuitarNote {
    pub t: f32,
    pub dur: f32,
    /// Root of the power chord, or the plucked pitch for `Clean`.
    pub midi: i32,
    pub kind: GuitarKind,
}

#[derive(Clone, Debug)]
pub struct Word {
    pub t: f32,
    pub dur: f32,
    /// As shown on screen.
    pub text: String,
    /// Pitches sung across the word, evenly spaced.
    pub midis: Vec<i32>,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub t0: f32,
    pub t1: f32,
    pub first_word: usize,
    pub n_words: usize,
}

pub struct Score {
    pub drums: Vec<DrumHit>,
    pub bass: Vec<Note>,
    pub pad: Vec<PadChord>,
    pub arp: Vec<Note>,
    pub guitar: Vec<GuitarNote>,
    pub lead: Vec<Note>,
    pub words: Vec<Word>,
    pub lines: Vec<Line>,
}

/// Index of the last element with `key(e) <= t` in a time-sorted slice.
pub fn last_at<T>(v: &[T], t: f32, key: impl Fn(&T) -> f32) -> Option<usize> {
    let n = v.partition_point(|e| key(e) <= t);
    n.checked_sub(1)
}

impl Score {
    pub fn build() -> Self {
        let mut s = Score {
            drums: Vec::new(),
            bass: Vec::new(),
            pad: Vec::new(),
            arp: Vec::new(),
            guitar: Vec::new(),
            lead: Vec::new(),
            words: Vec::new(),
            lines: Vec::new(),
        };
        for bar in 0..TOTAL_BARS {
            s.drum_bar(bar);
            s.bass_bar(bar);
            s.keys_bar(bar);
            s.guitar_bar(bar);
        }
        s.solo();
        s.lyrics();
        s.drums.sort_by(|a, b| a.t.total_cmp(&b.t));
        s
    }

    fn drum_bar(&mut self, bar: usize) {
        let (sec, k, len) = section_at_bar(bar);
        let last = k + 1 == len;
        let evens: Vec<usize> = (0..16).step_by(2).collect();
        let all: Vec<usize> = (0..16).collect();
        let mut kicks: Vec<usize> = Vec::new();
        let mut snares: Vec<usize> = Vec::new();
        let mut hats: Vec<usize> = Vec::new();
        let mut open: &[usize] = &[];
        let mut fill_from = 16;
        let mut crash = false;
        match sec {
            Section::Intro => {
                if k >= 2 {
                    kicks = vec![0, 4, 8, 12];
                    hats = vec![2, 6, 10, 14];
                }
                if last {
                    fill_from = 12;
                }
            }
            Section::Verse => {
                kicks = vec![0, 7, 8];
                snares = vec![4, 12];
                hats = evens;
                crash = k == 0 && bar > 4;
                if last {
                    fill_from = 14;
                }
            }
            Section::Pre => {
                kicks = if k < 2 { vec![0, 8] } else { vec![0, 4, 8, 12] };
                snares = vec![4, 12];
                hats = evens;
                if last {
                    snares = vec![0, 2, 4, 6];
                    fill_from = 8;
                }
            }
            Section::Chorus | Section::Solo => {
                kicks = vec![0, 4, 8, 12];
                snares = vec![4, 12];
                hats = all;
                open = &[2, 6, 10, 14];
                crash = k % 4 == 0;
                if last {
                    fill_from = 12;
                }
            }
            Section::Bridge => {
                kicks = vec![0];
                snares = vec![8];
                hats = vec![0, 4, 8, 12];
                if last {
                    kicks = vec![0, 4];
                    snares = vec![0, 2, 4, 6];
                    fill_from = 8;
                }
            }
            Section::Outro => {
                if k < 2 {
                    kicks = vec![0, 4, 8, 12];
                    snares = vec![4, 12];
                    hats = all;
                    open = &[2, 6, 10, 14];
                    crash = k == 0;
                } else if k == 2 {
                    kicks = vec![0];
                    crash = true;
                }
            }
        }
        let mut hit = |step: usize, drum: Drum, hand: Hand| {
            self.drums.push(DrumHit {
                t: at(bar, step),
                drum,
                hand,
            });
        };
        if crash {
            hit(0, Drum::Crash, Hand::Left);
        }
        for &st in kicks.iter().filter(|&&st| st < fill_from.max(8)) {
            hit(st, Drum::Kick, Hand::Foot);
        }
        for &st in snares.iter().filter(|&&st| st < fill_from) {
            hit(st, Drum::Snare, Hand::Right);
        }
        for &st in hats.iter().filter(|&&st| st < fill_from) {
            if crash && st == 0 {
                continue;
            }
            let drum = if open.contains(&st) {
                Drum::OpenHat
            } else {
                Drum::Hat
            };
            hit(st, drum, Hand::Left);
        }
        // Tom fill running down the kit, ending on the snare
        let n = 16 - fill_from;
        for (i, st) in (fill_from..16).enumerate() {
            let drum = if n <= 2 || i + 1 == n {
                Drum::Snare
            } else if i * 3 < n {
                Drum::TomHi
            } else if i * 3 < 2 * n {
                Drum::TomMid
            } else {
                Drum::TomLo
            };
            let hand = if i % 2 == 0 { Hand::Right } else { Hand::Left };
            hit(st, drum, hand);
        }
    }

    fn bass_bar(&mut self, bar: usize) {
        let (sec, k, _) = section_at_bar(bar);
        let root = chord_at_bar(bar).root;
        let eighth = 2.0 * step_sec();
        let mut eighths = |pattern: [i32; 8]| {
            for (i, off) in pattern.iter().enumerate() {
                self.bass.push(Note {
                    t: at(bar, i * 2),
                    dur: eighth * 0.92,
                    midi: root + off,
                });
            }
        };
        match sec {
            Section::Intro if k < 2 => {}
            Section::Intro | Section::Verse | Section::Pre => eighths([0; 8]),
            Section::Chorus | Section::Solo => eighths([0, 0, 12, 0, 0, 12, 0, 7]),
            Section::Outro if k < 2 => eighths([0, 0, 12, 0, 0, 12, 0, 7]),
            Section::Bridge => {
                for half in 0..2 {
                    self.bass.push(Note {
                        t: at(bar, half * 8),
                        dur: bar_sec() * 0.48,
                        midi: root,
                    });
                }
            }
            Section::Outro if k == 2 => self.bass.push(Note {
                t: at(bar, 0),
                dur: bar_sec() * 1.8,
                midi: root,
            }),
            Section::Outro => {}
        }
    }

    fn keys_bar(&mut self, bar: usize) {
        let (sec, k, _) = section_at_bar(bar);
        let ch = chord_at_bar(bar);
        let r = ch.root + 24;
        if sec != Section::Outro || k < 3 {
            let dur = if sec == Section::Outro && k == 2 {
                bar_sec() * 1.9
            } else {
                bar_sec()
            };
            self.pad.push(PadChord {
                t: at(bar, 0),
                dur,
                midis: [r, r + ch.third(), r + 7],
            });
        }
        let tones = [r + 12, r + 12 + ch.third(), r + 19, r + 24, r + 24 + ch.third()];
        let sixteenths = [0, 2, 1, 2, 3, 2, 1, 2, 0, 2, 1, 2, 3, 2, 4, 2];
        match sec {
            Section::Intro | Section::Chorus | Section::Solo => {
                for (st, &i) in sixteenths.iter().enumerate() {
                    self.arp.push(Note {
                        t: at(bar, st),
                        dur: step_sec(),
                        midi: tones[i],
                    });
                }
            }
            Section::Outro if k < 2 => {
                for (st, &i) in sixteenths.iter().enumerate() {
                    self.arp.push(Note {
                        t: at(bar, st),
                        dur: step_sec(),
                        midi: tones[i],
                    });
                }
            }
            Section::Pre => {
                for (e, &i) in [0, 1, 2, 3, 2, 3, 4, 3].iter().enumerate() {
                    self.arp.push(Note {
                        t: at(bar, e * 2),
                        dur: 2.0 * step_sec(),
                        midi: tones[i],
                    });
                }
            }
            _ => {}
        }
    }

    fn guitar_bar(&mut self, bar: usize) {
        let (sec, k, _) = section_at_bar(bar);
        let ch = chord_at_bar(bar);
        let root = ch.root + 12;
        let eighth = 2.0 * step_sec();
        let strum = [0usize, 3, 6, 8, 11, 14];
        let ringing = |g: &mut Vec<GuitarNote>| {
            for (i, &st) in strum.iter().enumerate() {
                let next = strum.get(i + 1).copied().unwrap_or(16);
                g.push(GuitarNote {
                    t: at(bar, st),
                    dur: (next - st) as f32 * step_sec(),
                    midi: root,
                    kind: GuitarKind::Chord,
                });
            }
        };
        match sec {
            Section::Verse if bar >= 8 => {
                for e in 0..8 {
                    self.guitar.push(GuitarNote {
                        t: at(bar, e * 2),
                        dur: eighth * 0.8,
                        midi: root,
                        kind: GuitarKind::Palm,
                    });
                }
            }
            Section::Pre if k < 3 => self.guitar.push(GuitarNote {
                t: at(bar, 0),
                dur: bar_sec(),
                midi: root,
                kind: GuitarKind::Chord,
            }),
            Section::Pre => {
                for e in 0..8 {
                    self.guitar.push(GuitarNote {
                        t: at(bar, e * 2),
                        dur: eighth,
                        midi: root,
                        kind: GuitarKind::Chord,
                    });
                }
            }
            Section::Chorus => ringing(&mut self.guitar),
            Section::Outro if k < 2 => ringing(&mut self.guitar),
            Section::Outro if k == 2 => self.guitar.push(GuitarNote {
                t: at(bar, 0),
                dur: bar_sec() * 1.9,
                midi: root,
                kind: GuitarKind::Chord,
            }),
            Section::Bridge => {
                let r = ch.root + 24;
                let t3 = ch.third();
                let tones = [r, r + 7, r + 12, r + 12 + t3, r + 19, r + 12 + t3, r + 12, r + 7];
                for (e, &m) in tones.iter().enumerate() {
                    self.guitar.push(GuitarNote {
                        t: at(bar, e * 2),
                        dur: eighth * 1.6,
                        midi: m,
                        kind: GuitarKind::Clean,
                    });
                }
            }
            _ => {}
        }
    }

    /// Four-bar lead-guitar solo over Am F C G (bars 44..48), as `pitch:eighths`.
    fn solo(&mut self) {
        let phrase = "e5:2 a5:2 g5:1 e5:1 d5:1 e5:1 f5:3 e5:1 c5:2 a4:2 \
                      g5:2 e5:1 g5:1 c6:2 b5:1 g5:1 d5:1 g5:1 b5:1 d6:1 b5:4";
        let eighth = 2.0 * step_sec();
        let mut t = at(44, 0);
        for tok in phrase.split_whitespace() {
            let (p, d) = tok.split_once(':').expect("solo token");
            let dur = d.parse::<f32>().expect("solo duration") * eighth;
            self.lead.push(Note {
                t,
                dur: dur * 0.96,
                midi: note(p),
            });
            t += dur;
        }
    }

    fn lyrics(&mut self) {
        let eighth = 2.0 * step_sec();
        for (bar, line) in lyric_sheet() {
            let first_word = self.words.len();
            let mut pos = 0.0f32; // eighths from the start of the line
            for tok in line.split_whitespace().filter(|t| *t != "|") {
                let mut parts = tok.split(':');
                let word = parts.next().expect("lyric word");
                let len: f32 = parts.next().and_then(|d| d.parse().ok()).expect("lyric duration");
                if word != "_" {
                    let midis: Vec<i32> = parts
                        .next()
                        .expect("lyric pitches")
                        .split('-')
                        .map(note)
                        .collect();
                    self.words.push(Word {
                        t: at(bar, 0) + pos * eighth,
                        dur: len * eighth,
                        text: word.replace('_', " "),
                        midis,
                    });
                }
                pos += len;
            }
            assert!(
                pos % 8.0 == 0.0,
                "lyric line at bar {bar} is {pos} eighths, not whole bars"
            );
            let n_words = self.words.len() - first_word;
            let last = &self.words[self.words.len() - 1];
            self.lines.push(Line {
                t0: self.words[first_word].t,
                t1: last.t + last.dur,
                first_word,
                n_words,
            });
        }
    }

    /// Seconds since the most recent hit of `drum` at or before `t`.
    pub fn drum_age(&self, drum: Drum, t: f32) -> Option<f32> {
        let n = self.drums.partition_point(|h| h.t <= t);
        self.drums[..n]
            .iter()
            .rev()
            .take(64)
            .find(|h| h.drum == drum)
            .map(|h| t - h.t)
    }

    /// Singer's mouth opening 0..1 at `t`: one bump per sung pitch.
    pub fn vocal_level(&self, t: f32) -> f32 {
        let Some(i) = last_at(&self.words, t, |w| w.t) else {
            return 0.0;
        };
        let w = &self.words[i];
        let u = (t - w.t) / w.dur;
        if u >= 1.0 {
            return 0.0;
        }
        let syll = (u * w.midis.len() as f32).fract();
        0.35 + 0.65 * (std::f32::consts::PI * syll).sin()
    }

    /// Text of a lyric line as shown on screen.
    pub fn line_text(&self, line: &Line) -> String {
        self.words[line.first_word..line.first_word + line.n_words]
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The whole score as JSON, for `scripts/listen_ai_band_videoclip.py`.
    pub fn json(&self) -> String {
        use serde_json::json;
        let bars: Vec<_> = (0..TOTAL_BARS)
            .map(|b| {
                let (sec, _, _) = section_at_bar(b);
                let ch = chord_at_bar(b);
                json!({ "t": b as f32 * bar_sec(), "section": format!("{sec:?}"),
                        "root": ch.root, "minor": ch.minor })
            })
            .collect();
        let words: Vec<_> = self
            .words
            .iter()
            .map(|w| json!({ "t": w.t, "dur": w.dur, "text": w.text, "midis": w.midis }))
            .collect();
        let lines: Vec<_> = self
            .lines
            .iter()
            .map(|l| json!({ "t0": l.t0, "t1": l.t1, "text": self.line_text(l) }))
            .collect();
        let drums: Vec<_> = self
            .drums
            .iter()
            .map(|d| json!({ "t": d.t, "drum": format!("{:?}", d.drum) }))
            .collect();
        let lead: Vec<_> = self
            .lead
            .iter()
            .map(|n| json!({ "t": n.t, "dur": n.dur, "midi": n.midi }))
            .collect();
        json!({ "bpm": BPM, "bar_sec": bar_sec(), "seconds": song_sec(), "bars": bars,
                "words": words, "lines": lines, "drums": drums, "lead": lead })
        .to_string()
    }

    /// SubRip captions, one cue per lyric line.
    pub fn srt(&self) -> String {
        let stamp = |t: f32| {
            let ms = (t.max(0.0) * 1000.0).round() as u64;
            format!(
                "{:02}:{:02}:{:02},{:03}",
                ms / 3_600_000,
                ms / 60_000 % 60,
                ms / 1000 % 60,
                ms % 1000
            )
        };
        let mut out = String::new();
        for (i, l) in self.lines.iter().enumerate() {
            out.push_str(&format!(
                "{}\n{} --> {}\n{}\n\n",
                i + 1,
                stamp(l.t0),
                stamp(l.t1),
                self.line_text(l)
            ));
        }
        out
    }
}
