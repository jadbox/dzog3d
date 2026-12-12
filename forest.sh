#!/usr/bin/env bash
# demo-forest: a procedural night clearing with grass, trees, and fireflies.
set -euo pipefail
cd "$(dirname "$0")"
cargo build -q -p dzog-play --profile fast --bin demo3d
DEMO3D_FOREST_FRAMES="${FRAMES:-192}" ./target/fast/demo3d --forest
ffmpeg -y -v error -framerate 24 -i /tmp/opencode/forest/frame_%04d.png \
  -f lavfi -i anullsrc=channel_layout=stereo:sample_rate=44100 -shortest \
  -c:v libsvtav1 -preset 8 -crf 32 -pix_fmt yuv420p \
  -c:a aac -b:a 128k out/1049_forest.mp4
echo "wrote out/1049_forest.mp4"
