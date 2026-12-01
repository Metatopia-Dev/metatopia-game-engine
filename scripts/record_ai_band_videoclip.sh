#!/usr/bin/env bash
# Reproducible music video for examples/ai_band_videoclip ("Parallel Lines" by The Geodesics).
#   1. Synthesize the song (instruments + vocoder vocals; vocals need the macOS `say` command)
#   2. Render the stage offscreen with `--capture`, in chunks so the PNG frames never pile up
#   3. Mux, loudness-normalise to -15 LUFS, and write a companion that fits in 20 MB
# Outputs (mp4 files are gitignored):
#   artifacts/ai_band_videoclip.mp4             master
#   artifacts/ai_band_videoclip_compressed.mp4  <= 20 MB companion
#   artifacts/ai_band_videoclip.srt             lyrics as captions
#   artifacts/ai_band_videoclip_contact_sheet.png, artifacts/ai_band_videoclip_ebu_r128.txt
# Usage: scripts/record_ai_band_videoclip.sh [WIDTHxHEIGHT] [FPS]     (default 1920x1080 30)
# Requires: ffmpeg, ffprobe, python3.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
SIZE="${1:-1920x1080}"
FPS="${2:-30}"
CHUNK=300
OUT="artifacts"
NAME="ai_band_videoclip"
WORK="$(mktemp -d "$ROOT/target/${NAME}_work.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"

echo "[1/5] Build + synthesize the song"
cargo build -q --release --example "$NAME"
BIN="target/release/examples/$NAME"
"$BIN" --write-audio "$WORK/song.wav"
"$BIN" --write-srt "$OUT/$NAME.srt"
SECONDS_TOTAL="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$WORK/song.wav")"
FRAMES="$(python3 -c "print(int(float('$SECONDS_TOTAL') * $FPS))")"

echo "[2/5] Render $FRAMES frames at $SIZE, $FPS fps"
: > "$WORK/chunks.txt"
START=0
while [ "$START" -lt "$FRAMES" ]; do
  N=$(( FRAMES - START < CHUNK ? FRAMES - START : CHUNK ))
  T="$(python3 -c "print($START / $FPS)")"
  "$BIN" --start "$T" --capture "$WORK/frames" --frames "$N" --fps "$FPS" --size "$SIZE" >/dev/null
  PART="$WORK/part_$(printf '%05d' "$START").mp4"
  ffmpeg -loglevel error -y -framerate "$FPS" -i "$WORK/frames/frame_%05d.png" \
    -c:v libx264 -preset medium -crf 21 -pix_fmt yuv420p "$PART"
  rm -rf "$WORK/frames"
  echo "file '$PART'" >> "$WORK/chunks.txt"
  START=$(( START + N ))
  echo "      $START / $FRAMES"
done

echo "[3/5] Mux + loudness"
# -15 LUFS with 3 dB of true-peak headroom: the dense mix overshoots after AAC encoding otherwise
AUDIO_FILTER="loudnorm=I=-15:TP=-3:LRA=11,aresample=48000,alimiter=limit=0.7:level=false"
ffmpeg -loglevel error -y -f concat -safe 0 -i "$WORK/chunks.txt" -i "$WORK/song.wav" \
  -map 0:v -map 1:a -c:v copy \
  -af "$AUDIO_FILTER" -c:a aac -b:a 192k -ar 48000 -ac 2 \
  -shortest -movflags +faststart "$OUT/$NAME.mp4"

echo "[4/5] <= 20 MB companion"
DUR="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$OUT/$NAME.mp4")"
VBR="$(python3 -c "print(int(18.6e6 * 8 / float('$DUR') / 1000 - 96))")"
ffmpeg -loglevel error -y -i "$OUT/$NAME.mp4" -c:v libx264 -preset slow -b:v "${VBR}k" \
  -pass 1 -passlogfile "$WORK/pass" -an -f null /dev/null
ffmpeg -loglevel error -y -i "$OUT/$NAME.mp4" -i "$WORK/song.wav" -map 0:v -map 1:a \
  -c:v libx264 -preset slow -b:v "${VBR}k" -pass 2 -passlogfile "$WORK/pass" \
  -af "$AUDIO_FILTER" -c:a aac -b:a 96k -shortest -movflags +faststart \
  "$OUT/${NAME}_compressed.mp4"
BYTES=$(stat -f%z "$OUT/${NAME}_compressed.mp4" 2>/dev/null || stat -c%s "$OUT/${NAME}_compressed.mp4")
[ "$BYTES" -le 20000000 ] || { echo "companion is $BYTES bytes (> 20 MB)"; exit 1; }

echo "[5/5] Loudness report + 9-frame contact sheet"
ffmpeg -hide_banner -nostats -i "$OUT/$NAME.mp4" -af ebur128=peak=true -f null - 2>&1 \
  | sed -n '/Summary:/,$p' > "$OUT/${NAME}_ebu_r128.txt"
for i in 0 1 2 3 4 5 6 7 8; do
  T="$(python3 -c "print(round(float('$DUR') * ($i + 0.5) / 9, 2))")"
  ffmpeg -loglevel error -y -ss "$T" -i "$OUT/$NAME.mp4" -frames:v 1 -vf scale=640:-2 "$WORK/sheet_$i.png"
done
ffmpeg -loglevel error -y $(for i in 0 1 2 3 4 5 6 7 8; do echo "-i $WORK/sheet_$i.png"; done) \
  -filter_complex "xstack=inputs=9:layout=0_0|w0_0|w0+w1_0|0_h0|w0_h0|w0+w1_h0|0_h0+h1|w0_h0+h1|w0+w1_h0+h1" \
  "$OUT/${NAME}_contact_sheet.png"
ls -l "$OUT/$NAME"*
