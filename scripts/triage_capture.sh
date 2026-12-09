#!/usr/bin/env bash
# Capture triage: judge a clip in seconds, before any ingest.
#
# Reports the three things that decide whether a video can become a world:
#   1. camera motion   — stationary footage has no world to reconstruct
#   2. support span    — the native chain's largest connected component
#   3. closure         — whether that component is self-consistent
#
# usage: triage_capture.sh <video.mp4 | frames_dir> [--width 640] [--fps 6]
#
# Exit codes: 0 = worth ingesting, 2 = stationary, 3 = support too fragmented.
set -euo pipefail

SRC=${1:?usage: triage_capture.sh <video|frames_dir> [--width N] [--fps N]}
WIDTH=${3:-640}
FPS=${5:-6}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SCRATCH=${RHEO_SCRATCH:-/mnt/storage/opencode/tmp}
mkdir -p "$SCRATCH"
WORK=${RHEO_TRIAGE_DIR:-$SCRATCH/triage_$(basename "${SRC%.*}")}

rm -rf "$WORK"
mkdir -p "$WORK/frames"

echo "== triage: $SRC"
if [ -d "$SRC" ]; then
  cp "$SRC"/*.png "$SRC"/*.jpg "$WORK/frames/" 2>/dev/null || true
else
  # 1 fps sampling is enough for motion detection and keeps the scan fast.
  # Motion is measured across 1 s steps; the support test needs dense
  # frames (a 1 fps clip moves too far between them for any matcher).
  ffmpeg -y -v error -i "$SRC" -vf "fps=${FPS},scale=480:-2" "$WORK/frames/%04d.png"
fi
FRAMES=$(ls "$WORK/frames" | wc -l | tr -d ' ')
[ "$FRAMES" -ge 3 ] || { echo "FAIL: fewer than 3 frames"; exit 3; }

# 1. camera motion (phase correlation per second; HUD bands masked).
MOTION=$(python3 - "$WORK/frames" "$FPS" <<'PY'
import sys, glob
import numpy as np
from PIL import Image
files = sorted(glob.glob(sys.argv[1] + "/*.png"))
def gray(p):
    a = np.asarray(Image.open(p).convert("L"), float)
    h, w = a.shape
    return a[int(0.10*h):int(0.85*h), int(0.03*w):int(0.97*w)]
def shift(a, b):
    Fa = np.fft.rfft2(a - a.mean()); Fb = np.fft.rfft2(b - b.mean())
    R = Fa * np.conj(Fb); R /= np.maximum(np.abs(R), 1e-12)
    c = np.fft.irfft2(R, s=a.shape)
    iy, ix = np.unravel_index(np.argmax(c), c.shape)
    h, w = c.shape
    dy = iy if iy <= h//2 else iy - h
    dx = ix if ix <= w//2 else ix - w
    return float(np.hypot(dx, dy))
stride = max(1, int(round(float(sys.argv[2]))))
g = [gray(files[i]) for i in range(0, len(files), stride)]
m = np.array([shift(g[i], g[i+1]) for i in range(len(g)-1)])
print(f"{np.median(m):.2f} {np.percentile(m, 90):.2f}")
PY
)
MEDIAN=$(echo "$MOTION" | cut -d' ' -f1)
P90=$(echo "$MOTION" | cut -d' ' -f2)
echo "camera motion: median ${MEDIAN} px/s, p90 ${P90} px/s"

if awk "BEGIN{exit !($MEDIAN < 1.0)}"; then
  echo "VERDICT: STATIONARY — a fixed camera has no world to reconstruct."
  echo "         Record a walking traversal (20-30 s, move forward with turns)."
  exit 2
fi

# 2+3. Native support span and closure over the moving clip.
SPAN=$(cd "$ROOT" && "$ROOT/target/fast/motor_chain" "$WORK" --chain 24 --no-oracle --width "$WIDTH" 2>/dev/null | grep -E "gate:|segment" | tail -2 || true)
echo "support:"
echo "$SPAN" | sed 's/^/  /'

BEST=$(echo "$SPAN" | grep -oE "[0-9]+ views" | head -1 | cut -d' ' -f1 || echo 0)
if [ "${BEST:-0}" -ge 16 ]; then
  echo "VERDICT: INGEST — ${BEST}-view contiguous span recovered."
  exit 0
fi
echo "VERDICT: FRAGMENTED — largest span ${BEST:-0} views. Needs more texture/overlap;"
echo "         a capture with continuous detail across the motion will ingest."
exit 3
