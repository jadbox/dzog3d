#!/usr/bin/env zsh
# Warm product QA loop. Rebuilds every binary that embeds room.wgsl, then runs
# the visual/provenance gates without the cold-renderer or full diagnostic
# suites. Use before a commit; reserve cargo test --lib and cold probes for the
# gate.
set -eu
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--shader-dev" ]; then
  # Shader-only iteration: no rebuild. The binaries embed room.wgsl, but
  # shader_text() reads RHEO_SHADER_DIR at runtime, so a WGSL edit costs a
  # restart (~4 s) instead of a rebuild + relink. Quality is identical: the
  # same source reaches the same driver cache.
  export RHEO_SHADER_DIR="crates/rheo-dzog-render/src"
  echo "== shader-dev (no rebuild) =="
else
  echo "== build =="
  cargo build -q -p dzog-play --profile fast --bin demo3d --bin rheo-breakout
fi
# Warm the driver's shader cache before any gate: the first RoomRenderer in a
# fresh process pays the 19-pipeline JIT (~66 s measured cold, ~2 s warm).

echo "== fixture =="
target/fast/demo3d --fixture 2>&1 | grep -E "^demo3d fixture" | head -1

echo "== bot =="
target/fast/demo3d --bot 2>&1 | grep -oE "prov mismatch [0-9]+" | tail -1

echo "== thin wall =="
target/fast/demo3d --thin-wall 2>&1 | tail -1

echo "== thin wall GI =="
target/fast/demo3d --thin-wall-gi 2>&1 | tail -1

echo "== corner AO =="
target/fast/demo3d --corner 2>&1 | tail -1

echo "== corner 4-plane gate =="
target/fast/demo3d --corner-gate 2>&1 | tail -1

echo "== breakout =="
# The first invocation after a shader change compiles cold; the second is the
# honest product p95.
target/fast/rheo-breakout --headless --bot --frames 1 > /dev/null 2>&1
target/fast/rheo-breakout --headless --bot --frames 300 2>&1 \
  | grep -E "breakout headless" | tail -1
