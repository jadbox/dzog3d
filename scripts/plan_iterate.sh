#!/usr/bin/env bash
# One turn of the online actor loop: a body plan as data -> a still.
#
#   scripts/plan_iterate.sh plan.json out.png [bundle] [poses]
#
# No compiler is involved: the plan is the generator's output, so editing the
# JSON and re-running is the iteration. `dzog-play --export-plan` writes the
# editable start from the engine's own build.
set -euo pipefail
plan=${1:?plan json}
out=${2:?output png}
bundle=${3:-/tmp/opencode/wolf_flat3.rheob}
poses=${4:-/tmp/opencode/guards.json}
RP=${RP:-./target/fast/dzog-play}
work=$(mktemp -d)
RHEO_WARMUP=8 "$RP" --bundle "$bundle" --play --poses "$poses" --frames 1 \
  --width 900 --height 500 --plan "$plan" --record "$work" >/dev/null 2>&1
cp "$work/frame_0000.png" "$out"
rm -rf "$work"
echo "$out"
