#!/usr/bin/env bash
# Reproducible walkthrough video for the latest engine features:
#   1. Chamber 6 (Kerr ergosphere), deterministic offscreen capture via `--capture` (10 s)
#   2. web/portal (Rust -> wasm32 + WebGPU) recorded with Playwright (~23 s)
# Captions are rendered with Pillow (ffmpeg here has no drawtext); the soundtrack is a 48 kHz
# stereo drone loudness-normalised to -14 LUFS. Outputs (gitignored):
#   artifacts/walkthrough.mp4, artifacts/walkthrough_compressed.mp4 (only if > 20 MB),
#   artifacts/walkthrough_contact_sheet.png (9 frames, 3x3), walkthrough.srt, ebu_r128_report.txt
# Requires: ffmpeg, uv, node + playwright (global), wasm toolchain (see web/portal/build.sh).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
OUT="artifacts"
mkdir -p "$OUT"

echo "[1/5] Kerr chamber: 600 offscreen frames"
cargo run -q --release --example non_euclidean_puzzle_fps -- --chamber 6 --demo \
  --capture "$WORK/kerr" --frames 600 --fps 60 --size 1280x720

echo "[2/5] Browser portal (wasm32 + WebGPU) via Playwright"
./web/portal/build.sh >/dev/null
NODE_PATH="${NODE_PATH:-$(npm root -g)}" node scripts/record_web_walkthrough.cjs "$WORK/web.webm"

echo "[3/5] Captions"
uv run -q --with pillow python3 - "$WORK" <<'PY'
import sys
from PIL import Image, ImageDraw, ImageFont
work = sys.argv[1]
font = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", 22)
small = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", 17)
cards = {
    "cap_kerr.png": ("Chamber 6 · Kerr black hole",
                     "spin a* 0.30 -> 0.95: prograde ISCO disk shrinks, ergoregion opens, frame-dragging bands"),
    "cap_web.png": ("Browser · Rust -> wasm32 + WebGPU",
                    "engine PortalExplorer: E3 -> H3 -> S3 -> Escher loop, then H3 lattice & Klein bottle"),
}
for name, (title, sub) in cards.items():
    img = Image.new("RGBA", (1280, 720), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    w = max(d.textlength(title, font=font), d.textlength(sub, font=small)) + 36
    d.rounded_rectangle((24, 610, 24 + w, 692), radius=8, fill=(7, 9, 14, 215), outline=(0, 229, 255, 120))
    d.text((42, 622), title, font=font, fill=(0, 229, 255, 255))
    d.text((42, 657), sub, font=small, fill=(230, 237, 243, 255))
    img.save(f"{work}/{name}")
PY

echo "[4/5] Assemble + soundtrack"
WEB_SECONDS="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$WORK/web.webm")"
TOTAL="$(python3 -c "print(round(10 + float('$WEB_SECONDS') - 2.0, 2))")"
ffmpeg -loglevel error -y \
  -framerate 60 -i "$WORK/kerr/frame_%05d.png" \
  -ss 2.0 -i "$WORK/web.webm" \
  -loop 1 -i "$WORK/cap_kerr.png" -loop 1 -i "$WORK/cap_web.png" \
  -f lavfi -i "aevalsrc='0.18*sin(2*PI*55*t)*(0.75+0.25*sin(2*PI*0.25*t))+0.10*sin(2*PI*82.41*t)+0.07*sin(2*PI*110*t)*(0.5+0.5*sin(2*PI*0.5*t))|0.18*sin(2*PI*55.4*t)*(0.75+0.25*sin(2*PI*0.25*t))+0.10*sin(2*PI*82.6*t)+0.07*sin(2*PI*110.3*t)*(0.5+0.5*sin(2*PI*0.5*t))':s=48000:d=$TOTAL" \
  -filter_complex "\
[0:v]fps=60,format=yuv420p[k];[2:v]format=rgba[ck];[k][ck]overlay=shortest=1[kc];\
[1:v]fps=60,scale=1280:720,format=yuv420p[w];[3:v]format=rgba[cw];[w][cw]overlay=shortest=1[wc];\
[kc][wc]concat=n=2:v=1:a=0,format=yuv420p[v];\
[4:a]afade=t=in:d=1.5,afade=t=out:st=$(python3 -c "print($TOTAL-2)"):d=2,loudnorm=I=-14:TP=-1.5:LRA=7,aresample=48000[a]" \
  -map "[v]" -map "[a]" -c:v libx264 -preset slow -crf 22 -pix_fmt yuv420p \
  -c:a aac -b:a 96k -ar 48000 -ac 2 -movflags +faststart "$OUT/walkthrough.mp4"

SIZE=$(stat -f%z "$OUT/walkthrough.mp4" 2>/dev/null || stat -c%s "$OUT/walkthrough.mp4")
if [ "$SIZE" -gt 20000000 ]; then
  ffmpeg -loglevel error -y -i "$OUT/walkthrough.mp4" -c:v libx264 -crf 30 -preset slow \
    -c:a aac -b:a 96k -movflags +faststart "$OUT/walkthrough_compressed.mp4"
else
  rm -f "$OUT/walkthrough_compressed.mp4"
fi

# Sidecar closed captions (same text as the on-screen cards) + measured EBU R128 loudness
WEB_END="$(python3 -c "
t=$TOTAL; h=int(t//3600); m=int(t%3600//60); s=t%60
print(f'{h:02d}:{m:02d}:{int(s):02d},{int(round((s-int(s))*1000)):03d}')")"
# Cue times follow scripts/record_web_walkthrough.cjs: web segment starts at 10 s, the 12 s
# portal walk ends ~22.5 s, then 4.7 s each in scenes 2 and 5. Lines <= 42 chars.
cat > "$OUT/walkthrough.srt" <<SRT
1
00:00:00,000 --> 00:00:05,000
Chamber 6 · Kerr black hole
spin a* 0.30 -> 0.95

2
00:00:05,000 --> 00:00:10,000
Prograde ISCO disk shrinks,
ergoregion opens: frame-dragging bands

3
00:00:10,000 --> 00:00:15,000
Browser: Rust -> wasm32 + WebGPU
running the engine's PortalExplorer

4
00:00:15,000 --> 00:00:22,500
Walking the 4-chart portal loop
E3 -> H3 -> S3 -> Escher -> E3

5
00:00:22,500 --> 00:00:27,200
Scene 2: hyperbolic H3 {4,3,5}
honeycomb lattice

6
00:00:27,200 --> $WEB_END
Scene 5: Klein bottle K3
and 3-torus labyrinth
SRT
ffmpeg -hide_banner -nostats -i "$OUT/walkthrough.mp4" -af ebur128=peak=true -f null - 2>&1 \
  | sed -n '/Summary:/,$p' > "$OUT/ebu_r128_report.txt"

echo "[5/5] 9-frame contact sheet"
DUR="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$OUT/walkthrough.mp4")"
for i in 0 1 2 3 4 5 6 7 8; do
  T="$(python3 -c "print(round($DUR * ($i + 0.5) / 9, 2))")"
  ffmpeg -loglevel error -y -ss "$T" -i "$OUT/walkthrough.mp4" -frames:v 1 -vf scale=640:-2 "$WORK/sheet_$i.png"
done
ffmpeg -loglevel error -y $(for i in 0 1 2 3 4 5 6 7 8; do echo "-i $WORK/sheet_$i.png"; done) \
  -filter_complex "xstack=inputs=9:layout=0_0|w0_0|w0+w1_0|0_h0|w0_h0|w0+w1_h0|0_h0+h1|w0_h0+h1|w0+w1_h0+h1" \
  "$OUT/walkthrough_contact_sheet.png"
ls -l "$OUT"/walkthrough*
