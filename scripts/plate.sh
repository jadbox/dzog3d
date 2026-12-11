#!/usr/bin/env bash
# The plate demo: one frame as `base + field = appearance`.
#
# Two modes, same composition:
#   ./scripts/plate.sh                 observed footage + introduced light
#                                      (out/1006_plate.mp4; the captured proof)
#   CONTROLLED=1 ./scripts/plate.sh    controlled neutral room + introduced light
#                                      (out/1008_plate_controlled.mp4; the clean
#                                       teaching plate; the base is a rendered
#                                       frame, not captured footage)
#
# env: FRAMES=96 WIDTH=960 HEIGHT=540 BUNDLE=... POSE=...
#      LIGHT=x0,y0,z0,x1,y1,z1 INTENSITY=30 GAIN=2 THRESHOLD=16 SMOOTH=3
#      OUTDIR=/tmp/opencode/plate MP4=...
set -eu
cd "$(dirname "$0")/.."

# Every long child is bounded. A hung renderer must not run forever.
RUN_TIMEOUT=${PLATE_TIMEOUT:-600}
run() {
  local code=0
  timeout "$RUN_TIMEOUT" "$@" || code=$?
  if [ "$code" -eq 124 ]; then
    echo "timeout after ${RUN_TIMEOUT}s: $*" >&2
  fi
  return "$code"
}

FRAMES=${FRAMES:-96}
OUTDIR=${OUTDIR:-}
GAIN=${GAIN:-}
SMOOTH=${SMOOTH:-3}

if [ "${CONTROLLED:-0}" = "1" ]; then
  GAIN=${GAIN:-2.0}
  if [ "${PUBLIC:-0}" = "1" ]; then
    OUTDIR=${OUTDIR:-/tmp/opencode/plate_public_out}
  elif [ "${FORM:-0}" = "1" ]; then
    OUTDIR=${OUTDIR:-/tmp/opencode/plate_form_out}
  else
    OUTDIR=${OUTDIR:-/tmp/opencode/plate_controlled_out}
  fi
  run cargo build --profile fast -p dzog-play --bin demo3d
  DEMO3D_PLATE_FRAMES="$FRAMES" run ./target/fast/demo3d --plate-controlled
  if [ "${PUBLIC:-0}" = "1" ]; then
    run python3 scripts/plate_public.py /tmp/opencode/plate_controlled "$FRAMES" "$OUTDIR"
    MP4=${MP4:-out/1010_plate_public.mp4}
  elif [ "${FORM:-0}" = "1" ]; then
    run python3 scripts/plate_form.py /tmp/opencode/plate_controlled "$FRAMES" "$OUTDIR"
    MP4=${MP4:-out/1012_plate_form.mp4}
  else
    run python3 scripts/plate_compose.py /tmp/opencode/plate_controlled "$FRAMES" "$OUTDIR" \
      --gain "$GAIN" --threshold "${THRESHOLD:-8}" --smooth "$SMOOTH"
    MP4=${MP4:-out/1008_plate_controlled.mp4}
  fi
  FPS=${FPS:-24}
else
  GAIN=${GAIN:-2.0}
  OUTDIR=${OUTDIR:-/tmp/opencode/plate}
  BIN=./target/fast/rheo-play
  if [ ! -x "$BIN" ]; then
    run cargo build --profile fast -p dzog-play --bin rheo-play
  fi
  BUNDLE=${BUNDLE:-out/984_pipeline_hfov96.rheob}
  POSE=${POSE:-out/984_intervention_pose.json}
  WIDTH=${WIDTH:-960}
  HEIGHT=${HEIGHT:-540}
  run python3 scripts/plate.py "$BUNDLE" "$POSE" "$FRAMES" "$OUTDIR" \
    --light "${LIGHT:-0,0.12,-0.12,0,0.12,-0.95}" \
    --intensity "${INTENSITY:-30}" \
    --width "$WIDTH" --height "$HEIGHT" \
    --gain "$GAIN" --threshold "${THRESHOLD:-16}" --smooth "$SMOOTH"
  MP4=${MP4:-out/1006_plate.mp4}
  FPS=${FPS:-12}
fi

run ffmpeg -y -v error -framerate "$FPS" -i "$OUTDIR/frame_%04d.png" \
  -f lavfi -i anullsrc=channel_layout=stereo:sample_rate=44100 \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p \
  -c:a aac -b:a 128k -shortest "$MP4"
echo "wrote $MP4"
ffprobe -v error \
  -show_entries stream=codec_name,width,height -show_entries format=duration \
  -of default=nw=1 "$MP4"
