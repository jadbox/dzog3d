#!/usr/bin/env bash
# Build the 1080p capability reel. Every caption carries the measured number
# it claims; every panel is produced by a probe in this tree. Captions go
# through textfile= so no shell/ffmpeg quoting can mangle them.
#
# Prerequisites (the probes, not this script, produce the frames):
#   DEMO3D_CLOTH_CLOSE=1 DEMO3D_CLOTH_DIR=/tmp/opencode/cloth_close demo3d --cloth
#   DEMO3D_PROVENANCE_REEL=1 demo3d --bot     # writes /tmp/opencode/prov_reel
#   DEMO3D_APERTURE_REEL=96 demo3d --outdoor  # writes /tmp/opencode/aperture_reel
#   DEMO3D_GLASS_REEL=96 demo3d --glass       # writes /tmp/opencode/glass_reel
#   DEMO3D_SWARM_REEL=96 demo3d --swarm       # writes /tmp/opencode/swarm_reel
set -eu
cd "$(dirname "$0")/.."
REEL_TIMEOUT=${REEL_TIMEOUT:-180}
run() {
  local code=0
  timeout "$REEL_TIMEOUT" "$@" || code=$?
  if [ "$code" -eq 124 ]; then
    echo "timeout after ${REEL_TIMEOUT}s: $*" >&2
  fi
  return "$code"
}
TMP=/tmp/opencode/reel
rm -rf "$TMP"; mkdir -p "$TMP"
FONT=/usr/share/fonts/TTF/DejaVuSans.ttf
OUT=out/1004_capability_reel.mp4

caption() { # $1 = slot, $2 = text
  printf '%s' "$2" > "$TMP/cap_$1.txt"
  echo "drawtext=fontfile=$FONT:textfile=$TMP/cap_$1.txt:fontsize=30:fontcolor=white:box=1:boxcolor=black@0.45:boxborderw=10:x=24:y=24"
}

# 1) one field: the soliton fired on camera, the doorway traversed.
run ffmpeg -y -v error -i out/294_demo3d_outdoor_4km.mp4 \
  -vf "$(caption film 'one field: matter is a mode of the same field that lights the room')" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/1_film.mp4"

# 2) the aperture consequence in motion: hold the shut door, cut the panel,
# let the field re-solve. `DEMO3D_APERTURE_REEL=96 --outdoor` writes the frames;
# the A/B is 921025 px at 1280x720.
run ffmpeg -y -v error -framerate 24 -i /tmp/opencode/aperture_reel/frame_%04d.png \
  -vf "$(caption aperture 'aperture: one relation; cutting the panel changes 921025 px (1280x720 A/B)')" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/2_aperture.mp4"

# 3) cloth: one capture/fracture law tears the fabric target. The close
# camera (DEMO3D_CLOTH_CLOSE=1) puts the sheet in frame; the shot is unchanged.
run ffmpeg -y -v error -framerate 24 -i /tmp/opencode/cloth_close/frame_%04d.png \
  -vf "scale=1920:1080,$(caption cloth 'cloth: one capture/fracture law (hole 0.151 m, 9 failed links)')" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/3_cloth.mp4"

# 4) light through glass: the same field refracted and focused. The orbit is
# the probe camera (`DEMO3D_GLASS_REEL=96 --glass`); 1080p offline p95 41.6 ms.
run ffmpeg -y -v error -framerate 24 -i /tmp/opencode/glass_reel/frame_%04d.png \
  -vf "$(caption glass 'light through glass: one field, refracted and focused (caustic 319-711 px A/B, glass probe 1080p offline)')" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/4_glass.mp4"

# 5) shared-phase swarm: 64 agents settle into the field's nodal valleys with
# no per-agent steering. `DEMO3D_SWARM_REEL=96 --swarm` writes the frames.
run ffmpeg -y -v error -framerate 24 -i /tmp/opencode/swarm_reel/frame_%04d.png \
  -vf "$(caption swarm 'shared-phase swarm: 64 agents settle into the field (settled 1.000, rms 0.0433, 0 intrusions), no steering')" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/5_swarm.mp4"

# 6) provenance: green = the field contributed, amber = stale, slate = base.
# The channel is read every frame while the observer pans (DEMO3D_PROVENANCE_REEL=1
# writes /tmp/opencode/prov_reel); this is a live read, not a one-shot painting.
run ffmpeg -y -v error -stream_loop 1 -framerate 24 -i /tmp/opencode/prov_reel/overlay_%04d.png -t 4 \
  -vf "scale=1920:1080,$(caption prov 'provenance in motion: green = field contributed (88 percent), amber = stale (12 percent), mismatch 0')" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/6_prov.mp4"

# 7) the whole frame, with the budget it was rendered in.
run ffmpeg -y -v error -loop 1 -i out/demo3d_bot.png -t 4 \
  -vf "scale=1920:1080,$(caption scene '1080p p95 15.1 ms - shadow 21405 px, caustic 4591 px, 17 GI bounces')" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/7_scene.mp4"

printf "file '%s'\n" "$TMP/1_film.mp4" "$TMP/2_aperture.mp4" \
  "$TMP/3_cloth.mp4" "$TMP/4_glass.mp4" "$TMP/5_swarm.mp4" "$TMP/6_prov.mp4" "$TMP/7_scene.mp4" > "$TMP/list.txt"
run ffmpeg -y -v error -f concat -safe 0 -i "$TMP/list.txt" \
  -f lavfi -i anullsrc=channel_layout=stereo:sample_rate=44100 \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p \
  -c:a aac -b:a 128k -shortest "$OUT"
echo "wrote $OUT"
ffprobe -v error -show_entries stream=codec_name,width,height -show_entries format=duration -of default=nw=1 "$OUT"
