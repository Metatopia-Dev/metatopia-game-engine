#!/usr/bin/env -S uv run --quiet
# /// script
# requires-python = ">=3.10,<3.13"
# dependencies = [
#   "numpy", "scipy", "librosa", "soundfile", "matplotlib", "pyloudnorm",
#   "faster-whisper", "av<17",
# ]
# ///
"""Listen to "Parallel Lines" (examples/ai_band_videoclip) without ears.

Each check measures something a listener would notice, against the score the song was
synthesized from:

  rhythm   do the kick and snare land on the grid, and is the tempo what the score says?
  harmony  does each bar sound like its chord?
  melody   does the singer hit the written pitches?
  words    can a speech recognizer make out the lyrics, alone and in the mix?
  balance  is the vocal audible over the band, is the tone dark or harsh, is it clipping,
           do the choruses lift, is the low end mono?

Inputs (make them first):
  B=target/release/examples/ai_band_videoclip; D=target/ai_band_videoclip/listen
  $B --write-score $D/score.json && $B --write-audio $D/mix.wav --stems $D

Usage: scripts/listen_ai_band_videoclip.py [dir] [--no-asr] [--asr-model small.en]
Writes report.md, report.json, spectrogram.png and melody.png into the directory.
The speech model is downloaded from Hugging Face on first use.
"""
import json
import re
import sys
from pathlib import Path

import librosa
import matplotlib
import numpy as np
import pyloudnorm
import soundfile as sf
from scipy.signal import butter, sosfiltfilt

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402

args = [a for a in sys.argv[1:] if not a.startswith("--")]
ROOT = Path(args[0] if args else "target/ai_band_videoclip/listen")
ASR = "--no-asr" not in sys.argv
ASR_MODEL = sys.argv[sys.argv.index("--asr-model") + 1] if "--asr-model" in sys.argv else "small.en"

score = json.loads((ROOT / "score.json").read_text())
mix, sr = sf.read(ROOT / "mix.wav")
vocals, _ = sf.read(ROOT / "vocals.wav")
band, _ = sf.read(ROOT / "band.wav")
mono = lambda x: x.mean(axis=1)  # noqa: E731
db = lambda x: 20 * np.log10(max(float(x), 1e-12))  # noqa: E731
rms = lambda x: float(np.sqrt(np.mean(np.square(x)))) if len(x) else 0.0  # noqa: E731
BAR = score["bar_sec"]
bars = score["bars"]
report, findings = {}, []


def flag(ok, text):
    findings.append(("ok" if ok else "PROBLEM", text))


def section_spans():
    spans, start = [], 0
    for i in range(1, len(bars) + 1):
        if i == len(bars) or bars[i]["section"] != bars[start]["section"]:
            spans.append((bars[start]["section"], bars[start]["t"], start * BAR + (i - start) * BAR))
            start = i
    return spans


# ─── rhythm ────────────────────────────────────────────────────────────────
hop = 256
band_m = mono(band)
onset_env = librosa.onset.onset_strength(y=band_m.astype(np.float32), sr=sr, hop_length=hop)
onsets = librosa.onset.onset_detect(onset_envelope=onset_env, sr=sr, hop_length=hop, units="time", backtrack=False)
tempo = float(np.atleast_1d(librosa.feature.tempo(onset_envelope=onset_env, sr=sr, hop_length=hop))[0])
errs = {}
for drum in ("Kick", "Snare"):
    times = np.array([d["t"] for d in score["drums"] if d["drum"] == drum])
    nearest = np.array([onsets[np.argmin(np.abs(onsets - t))] - t for t in times])
    heard = np.abs(nearest) < 0.05
    errs[drum] = {
        "hits": int(len(times)),
        "heard_pct": round(100 * heard.mean(), 1),
        "median_ms": round(1000 * float(np.median(nearest[heard])), 1) if heard.any() else None,
        "spread_ms": round(1000 * float(np.std(nearest[heard])), 1) if heard.any() else None,
    }
# a tempo estimate may lock to half or double time
ratio = tempo / score["bpm"]
tempo_ok = min(abs(ratio - r) for r in (0.5, 1, 2)) < 0.03
report["rhythm"] = {"tempo_bpm": round(tempo, 1), "score_bpm": score["bpm"], **errs}
flag(tempo_ok, f"tempo heard {tempo:.1f} BPM vs {score['bpm']} written")
for drum, e in errs.items():
    flag(e["heard_pct"] > 85, f"{drum.lower()}: {e['heard_pct']}% of {e['hits']} hits heard as onsets, "
         f"offset {e['median_ms']} ms, spread {e['spread_ms']} ms")

# ─── harmony ───────────────────────────────────────────────────────────────
harm = librosa.effects.harmonic(band_m.astype(np.float32), margin=3.0)
chroma = librosa.feature.chroma_cqt(y=harm, sr=sr, hop_length=1024)
frame_t = librosa.frames_to_time(np.arange(chroma.shape[1]), sr=sr, hop_length=1024)
NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
templates = {}
for root in range(12):
    for minor in (False, True):
        t = np.zeros(12)
        t[[root, (root + (3 if minor else 4)) % 12, (root + 7) % 12]] = 1
        templates[NAMES[root] + ("m" if minor else "")] = t / np.linalg.norm(t)
right, wrong, silent = 0, [], 0
for i, b in enumerate(bars):
    seg = chroma[:, (frame_t >= b["t"] + 0.05) & (frame_t < b["t"] + BAR)]
    seg_audio = harm[int(b["t"] * sr):int((b["t"] + BAR) * sr)]
    if seg.size == 0 or rms(seg_audio) < 1e-3:
        silent += 1
        continue
    v = seg.mean(axis=1)
    v = v / (np.linalg.norm(v) + 1e-9)
    want = NAMES[b["root"] % 12] + ("m" if b["minor"] else "")
    ranked = sorted(templates, key=lambda k: -float(templates[k] @ v))
    if ranked[0] == want:
        right += 1
    else:
        wrong.append({"bar": i, "section": b["section"], "written": want, "heard": ranked[0],
                      "rank_of_written": ranked.index(want) + 1})
judged = len(bars) - silent
report["harmony"] = {"bars_judged": judged, "bars_matching": right, "mismatches": wrong}
flag(right / max(judged, 1) > 0.8, f"harmony: {right}/{judged} bars sound like their written chord")

# ─── melody ────────────────────────────────────────────────────────────────
voc_m = mono(vocals).astype(np.float32)
voc_22 = librosa.resample(voc_m, orig_sr=sr, target_sr=22050)
f0, voiced, _ = librosa.pyin(voc_22, fmin=110, fmax=1100, sr=22050, hop_length=256, frame_length=2048)
f0_t = librosa.frames_to_time(np.arange(len(f0)), sr=22050, hop_length=256)
cents, octave_slips, notes = [], 0, 0
for w in score["words"]:
    n = len(w["midis"])
    for j, midi in enumerate(w["midis"]):
        a, b = w["t"] + w["dur"] * j / n, w["t"] + w["dur"] * (j + 1) / n
        # skip the glide into the note
        sel = (f0_t >= a + 0.25 * (b - a)) & (f0_t < b) & voiced & ~np.isnan(f0)
        if sel.sum() < 2:
            continue
        notes += 1
        c = 1200 * np.log2(np.median(f0[sel]) / librosa.midi_to_hz(midi))
        folded = (c + 600) % 1200 - 600
        octave_slips += abs(c - folded) > 1
        cents.append(folded)
cents = np.array(cents)
report["melody"] = {
    "notes_tracked": notes,
    "median_cents": round(float(np.median(cents)), 1),
    "within_50_cents_pct": round(100 * float((np.abs(cents) < 50).mean()), 1),
    "tracked_in_other_octave": int(octave_slips),
}
flag(report["melody"]["within_50_cents_pct"] > 85,
     f"melody: {report['melody']['within_50_cents_pct']}% of {notes} sung notes within 50 cents of the score "
     f"(median {report['melody']['median_cents']} cents)")

# ─── words ─────────────────────────────────────────────────────────────────
norm = lambda s: re.sub(r"[^a-z' ]", "", s.lower()).replace("'", "").split()  # noqa: E731


def transcribe(model, audio):
    y = librosa.resample(mono(audio).astype(np.float32), orig_sr=sr, target_sr=16000)
    segs, _ = model.transcribe(y, beam_size=5, word_timestamps=True, condition_on_previous_text=False)
    return [(w.start, w.word) for s in segs for w in s.words]


def recall(heard):
    per_line, got, total = [], 0, 0
    for line in score["lines"]:
        want = norm(line["text"])
        pool = [x for t, w in heard if line["t0"] - 1.0 <= t <= line["t1"] + 1.0 for x in norm(w)]
        hit = 0
        for w in want:
            if w in pool:
                pool.remove(w)
                hit += 1
        got, total = got + hit, total + len(want)
        per_line.append({"t": round(line["t0"], 1), "written": line["text"], "recall": round(hit / len(want), 2)})
    return round(100 * got / total, 1), per_line


if ASR:
    from faster_whisper import WhisperModel

    model = WhisperModel(ASR_MODEL, device="cpu", compute_type="int8")
    solo_pct, solo_lines = recall(transcribe(model, vocals))
    mix_pct, mix_lines = recall(transcribe(model, mix))
    worst = sorted(solo_lines, key=lambda l: l["recall"])[:6]
    report["words"] = {"model": ASR_MODEL, "vocal_stem_recall_pct": solo_pct, "in_mix_recall_pct": mix_pct,
                       "hardest_lines_solo": worst, "lines_solo": solo_lines, "lines_mix": mix_lines}
    flag(solo_pct > 50, f"words: recognizer recovers {solo_pct}% of the lyric words from the singer alone")
    flag(mix_pct > 0.6 * solo_pct, f"words: {mix_pct}% recovered with the band playing (masking check)")

# ─── balance ───────────────────────────────────────────────────────────────
mix_m = mono(mix)
meter = pyloudnorm.Meter(sr)
sections = []
for name, a, b in section_spans():
    ia, ib = int(a * sr), int(min(b, len(mix) / sr) * sr)
    sung = np.zeros(ib - ia, dtype=bool)
    for w in score["words"]:
        wa, wb = int(w["t"] * sr) - ia, int((w["t"] + w["dur"]) * sr) - ia
        if wb > 0 and wa < len(sung):
            sung[max(wa, 0):wb] = True
    v, k = mono(vocals[ia:ib]), mono(band[ia:ib])
    sections.append({
        "section": name, "t": round(a, 1),
        "lufs": round(float(meter.integrated_loudness(mix[ia:ib])), 1),
        "vocal_minus_band_db": round(db(rms(v[sung])) - db(rms(k[sung])), 1) if sung.sum() > sr else None,
    })
report["sections"] = sections
vb = [s["vocal_minus_band_db"] for s in sections if s["vocal_minus_band_db"] is not None]
flag(min(vb) > -9, f"vocal level vs band while singing: {min(vb)} to {max(vb)} dB across sections "
     "(a lead vocal usually sits within about 6 dB of the band)")
chorus = np.mean([s["lufs"] for s in sections if s["section"] == "Chorus"])
verse = np.mean([s["lufs"] for s in sections if s["section"] == "Verse"])
flag(chorus - verse > 1.0, f"lift: choruses are {chorus - verse:+.1f} LU against the verses")

# tone: octave bands against the 250-500 Hz band; mastered pop falls roughly 3-5 dB per octave above 1 kHz
edges = [30, 60, 120, 250, 500, 1000, 2000, 4000, 8000, 16000]
spec = np.abs(librosa.stft(mix_m.astype(np.float32), n_fft=8192, hop_length=4096)) ** 2
freqs = librosa.fft_frequencies(sr=sr, n_fft=8192)
levels = [10 * np.log10(spec[(freqs >= lo) & (freqs < hi)].sum() + 1e-12) for lo, hi in zip(edges, edges[1:])]
tone = {f"{lo}-{hi}": round(float(l - levels[3]), 1) for (lo, hi), l in zip(zip(edges, edges[1:]), levels)}
report["tone_db_vs_250_500"] = tone
flag(tone["2000-4000"] < tone["500-1000"] + 3, f"tone: presence band 2-4 kHz at {tone['2000-4000']} dB, "
     f"mids 0.5-1 kHz at {tone['500-1000']} dB (harsh if presence leads the mids)")
flag(tone["8000-16000"] > -30, f"tone: air band 8-16 kHz at {tone['8000-16000']} dB (dull below about -30)")
flag(tone["30-60"] < 9, f"tone: sub band 30-60 Hz at {tone['30-60']} dB (boomy above about +9)")

peak = float(np.abs(mix).max())
crest = db(peak) - db(rms(mix_m))
clipped = float((np.abs(mix) > 0.985).mean() * 100)
corr = float(np.corrcoef(mix[:, 0], mix[:, 1])[0, 1])
low = sosfiltfilt(butter(4, 120, "low", fs=sr, output="sos"), mix, axis=0)
low_corr = float(np.corrcoef(low[:, 0], low[:, 1])[0, 1])
report["master"] = {
    "lufs": round(float(meter.integrated_loudness(mix)), 1), "peak_dbfs": round(db(peak), 1),
    "crest_db": round(crest, 1), "samples_near_full_scale_pct": round(clipped, 3),
    "stereo_correlation": round(corr, 2), "low_end_correlation": round(low_corr, 2),
}
flag(crest > 8, f"dynamics: crest factor {crest:.1f} dB (squashed below about 8)")
flag(clipped < 0.01, f"clipping: {clipped:.3f}% of samples at full scale")
flag(0.3 < corr < 0.98, f"stereo: left/right correlation {corr:.2f} (1.0 is mono, below 0.3 is phasey)")
flag(low_corr > 0.9, f"low end: correlation below 120 Hz {low_corr:.2f} (should be near 1)")

# ─── pictures ──────────────────────────────────────────────────────────────
mel = librosa.power_to_db(librosa.feature.melspectrogram(y=mix_m.astype(np.float32), sr=sr, n_fft=4096,
                                                         hop_length=2048, n_mels=128, fmax=16000), ref=np.max)
fig, ax = plt.subplots(figsize=(18, 5))
librosa.display.specshow(mel, sr=sr, hop_length=2048, x_axis="time", y_axis="mel", fmax=16000, ax=ax, cmap="magma")
for name, a, _ in section_spans():
    ax.axvline(a, color="white", lw=0.8, alpha=0.7)
    ax.text(a + 0.3, 12000, name, color="white", fontsize=9)
ax.set_title("Parallel Lines: mix, mel spectrogram with sections")
fig.tight_layout()
fig.savefig(ROOT / "spectrogram.png", dpi=90)

a, b = 34.5, 53.0  # first chorus
fig, ax = plt.subplots(figsize=(18, 5))
for w in score["words"]:
    n = len(w["midis"])
    for j, m in enumerate(w["midis"]):
        ax.hlines(m, w["t"] + w["dur"] * j / n, w["t"] + w["dur"] * (j + 1) / n, color="#19d3ff", lw=7, alpha=0.5)
    if a <= w["t"] <= b:
        ax.text(w["t"], w["midis"][0] + 0.6, w["text"], fontsize=8)
sel = voiced & ~np.isnan(f0)
ax.plot(f0_t[sel], librosa.hz_to_midi(f0[sel]), ".", color="#ff2eae", ms=3)
ax.set_xlim(a, b)
ax.set_ylim(52, 80)
ax.set_xlabel("seconds")
ax.set_ylabel("MIDI note")
ax.set_title("First chorus: written melody (bars) and the pitch the singer produced (dots)")
fig.tight_layout()
fig.savefig(ROOT / "melody.png", dpi=90)

# ─── report ────────────────────────────────────────────────────────────────
lines = ["# Listening report: Parallel Lines", ""]
lines += [f"- **{state}** {text}" for state, text in findings]
lines += ["", "## Sections", "", "| section | starts | LUFS | vocal - band (dB) |", "| --- | --- | --- | --- |"]
lines += [f"| {s['section']} | {s['t']} s | {s['lufs']} | {s['vocal_minus_band_db']} |" for s in sections]
lines += ["", "## Tone (dB against 250-500 Hz)", "", " · ".join(f"{k} Hz: {v}" for k, v in tone.items())]
if wrong:
    lines += ["", "## Bars that did not sound like their chord", ""]
    lines += [f"- bar {w['bar']} ({w['section']}): written {w['written']}, heard {w['heard']} "
              f"(written chord ranked {w['rank_of_written']})" for w in wrong]
if ASR:
    lines += ["", "## Hardest lines for the recognizer (singer alone)", ""]
    lines += [f"- {l['t']} s, {int(l['recall'] * 100)}%: {l['written']}" for l in report["words"]["hardest_lines_solo"]]
(ROOT / "report.md").write_text("\n".join(lines) + "\n")
(ROOT / "report.json").write_text(json.dumps(report, indent=1))
print("\n".join(lines))
sys.exit(1 if any(s == "PROBLEM" for s, _ in findings) else 0)
