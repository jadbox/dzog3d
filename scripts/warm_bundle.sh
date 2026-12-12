#!/usr/bin/env bash
# Warm the driver pipeline cache for one or more bundles, once per WGSL edit.
#
# The first render after a shader edit is NVIDIA JIT time (100% CPU, 0% GPU),
# not scene time. Keep one warm player for pose iteration; use this script only
# to populate the content-addressed cache after a shader change.
#
# usage: scripts/warm_bundle.sh <bundle.rheob> [bundle.rheob ...]
# env:   WARM_TIMEOUT=900  WARM_WIDTH=320  WARM_HEIGHT=180
set -euo pipefail
cd "$(dirname "$0")/.."
PLAY=target/fast/rheo-play
if [ $# -eq 0 ]; then
    echo "usage: scripts/warm_bundle.sh <bundle.rheob> [...]" >&2
    exit 2
fi
for bundle in "$@"; do
    echo "warm: $bundle"
    timeout "${WARM_TIMEOUT:-900}" env \
        RHEO_NO_OVERLAY=1 \
        RHEO_STARTUP_TIMING=1 \
        DZOG_PIPELINE_CACHE_LOG=1 \
        "$PLAY" --bundle "$bundle" --play --frames 1 \
        --width "${WARM_WIDTH:-320}" --height "${WARM_HEIGHT:-180}" \
        --record /tmp/opencode/warm_bundle >/tmp/opencode/warm_bundle.log 2>&1
    tail -n 4 /tmp/opencode/warm_bundle.log
    echo "warm: done $bundle"
done
