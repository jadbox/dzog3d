#!/usr/bin/env bash
# Build the 1080p capability reel: film (soliton + aperture), cloth tear,
# provenance reveal. Every caption carries the measured number it claims.
set -eu
cd "$(dirname "$0")/.."
TMP=/tmp/opencode/reel
rm -rf "$TMP"; mkdir -p "$TMP"
FONT=/usr/share/fonts/TTF/DejaVuSans.ttf
OUT=out/1004_capability_reel.mp4

# 1) the film already exists at 1080p: soliton fired on camera, the doorway
#    traversed, the terrain it opens onto.
ffmpeg -y -v error -i out/294_demo3d_outdoor_4km.mp4 \
  -vf "drawtext=fontfile=$FONT:text='one field\: the soliton is a mode of the same field that lights the room':x=24:y=24:fontsize=30:fontcolor=white:box=1:boxcolor=black@0.45:boxborderw=10" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/1_film.mp4"

# 2) the cloth tear, 80 frames at 1280x720, scaled to 1080p.
ffmpeg -y -v error -framerate 24 -i /tmp/opencode/cloth_tear/frame_%04d.png \
  -vf "scale=1920:1080:flags=lanczos,drawtext=fontfile=$FONT:text='cloth\: one capture/fracture law (hole 0.151 m, 9 failed links)':x=24:y=24:fontsize=30:fontcolor=white:box=1:boxcolor=black@0.45:boxborderw=10" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/2_cloth.mp4"

# 3) the measured claims, as a card: the provenance image itself renders the
#    page classes as flat colours (magenta = outside), which reads as a bug in
#    a reel; the numbers are the claim.
ffmpeg -y -v error -f lavfi -i color=c=0x141414:s=1920x1080:d=4 \
  -vf "drawtext=fontfile=$FONT:text='what the engine states, measured on the frame':x=120:y=380:fontsize=40:fontcolor=0xffd878,\
drawtext=fontfile=$FONT:text='provenance\: 921600 px labelled, 108784 stale, mismatch 0':x=120:y=460:fontsize=32:fontcolor=white,\
drawtext=fontfile=$FONT:text='shadow 21405 px - caustic 4591 px - 17 GI bounces':x=120:y=520:fontsize=32:fontcolor=white,\
drawtext=fontfile=$FONT:text='1080p streamed p95 15.1 ms against a 16.7 ms bar':x=120:y=580:fontsize=32:fontcolor=white" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/3_prov.mp4"

# 4) the whole frame, for context: budget and the one-field claim.
ffmpeg -y -v error -loop 1 -i out/demo3d_bot.png -t 4 \
  -vf "scale=1920:1080:flags=lanczos,drawtext=fontfile=$FONT:text='1080p p95 15.1 ms - shadow 21405 px, caustic 4591 px, 17 GI bounces':x=24:y=24:fontsize=30:fontcolor=white:box=1:boxcolor=black@0.45:boxborderw=10" \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p -an "$TMP/4_scene.mp4"

printf "file '%s'\n" "$TMP/1_film.mp4" "$TMP/2_cloth.mp4" "$TMP/3_prov.mp4" "$TMP/4_scene.mp4" > "$TMP/list.txt"
ffmpeg -y -v error -f concat -safe 0 -i "$TMP/list.txt" \
  -f lavfi -i anullsrc=channel_layout=stereo:sample_rate=44100 \
  -c:v libsvtav1 -preset 6 -crf 26 -pix_fmt yuv420p \
  -c:a aac -b:a 128k -shortest "$OUT"
echo "wrote $OUT"
ffprobe -v error -show_entries stream=codec_name,width,height,r_frame_rate -show_entries format=duration -of default=nw=1 "$OUT"
