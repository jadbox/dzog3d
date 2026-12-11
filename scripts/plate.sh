#!/usr/bin/env bash
# The plate demo: one observed frame as observed + field = appearance.
#
# This is the renderer's true join: the dense-face footage is the observed base
# (never re-graded), an introduced light the footage never had is the field, and
# the plate shows base | field | join | coverage. The law is the measured
# intervention (`out/992`, `out/993`).
#
# usage: scripts/plate.sh
# env:   FRAMES=96 WIDTH=960 HEIGHT=540 BUNDLE=... POSE=...
#        LIGHT=x0,y0,z0,x1,y1,z1 INTENSITY=30 GAIN=2 THRESHOLD=16 SMOOTH=3
#        OUTDIR=/tmp/opencode/plate MP4=out/1006_plate.mp4
set -eu
cd "$(dirname "$0")/.."

BIN=./target/fast/rheo-play
if [ ! -x "$BIN" ]; then
  cargo build --profile fast -p dzog-play --bin rheo-play
fi

BUNDLE=${BUNDLE:-out/984_pipeline_hfov96.rheob}
POSE=${POSE:-out/984_intervention_pose.json}
FRAMES=${FRAMES:-96}
WIDTH=${WIDTH:-960}
HEIGHT=${HEIGHT:-540}
OUTDIR=${OUTDIR:-/tmp/opencode/plate}
MP4=${MP4:-out/1006_plate.mp4}

python3 scripts/plate.py "$BUNDLE" "$POSE" "$FRAMES" "$OUTDIR" \
  --light "${LIGHT:-0,0.12,-0.12,0,0.12,-0.95}" \
  --intensity "${INTENSITY:-30}" \
  --width "$WIDTH" --height "$HEIGHT" \
  --gain "${GAIN:-2.0}" --threshold "${THRESHOLD:-16}" --smooth "${SMOOTH:-3}"

ffmpeg -y -v error -framerate 24 -i "$OUTDIR/frame_%04d.png" \
  -f lavfi -i anullsrc=channel_layout=stereo:sample_rate=44100 \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p \
  -c:a aac -b:a 128k -shortest "$MP4"
echo "wrote $MP4"
ffprobe -v error \
  -show_entries stream=codec_name,width,height -show_entries format=duration \
  -of default=nw=1 "$MP4"
