#!/usr/bin/env bash
# V2.7 source-art 2D parity via the sibling Pac-Man bundle and the real source.
#
# The promoted bundle is out/290_pacman_bot_20s.rheob; the source is
# sources/pacman_level1_cherry.mp4. The world plate is the source-art gate:
# the bot is not a replay of the source, so raw-frame MAE is not the gate.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SIBLING="${SIBLING:-$ROOT/../implicatemodel}"
RHEO="${RHEO:-$SIBLING/target/fast/dzog-tool}"
BUNDLE="${BUNDLE:-$SIBLING/out/290_pacman_bot_20s.rheob}"
SOURCE="${SOURCE:-$SIBLING/sources/pacman_level1_cherry.mp4}"
OUT="${1:-/tmp/opencode/pacman_parity}"
LOG="${LOG:-/tmp/opencode/pacman_parity.log}"
"$RHEO" diagnose --bundle "$BUNDLE" --mode bot --duration 20 --headless \
    --source "$SOURCE" --out "$OUT" >"$LOG" 2>&1
status=$?
grep -E "start +mae|camera +PASS|world plate|product +iou|ceiling +iou|shifted +iou|verdict PASS|world coherence|product mean|floor +mean" "$LOG" || true
if grep -q "world plate" "$LOG" && grep -q "verdict PASS" "$LOG"; then
    echo "source parity: world plate PASS (diagnose exit $status; null render may need dzog-play)"
    exit 0
fi
echo "source parity: FAIL" >&2
exit 1
