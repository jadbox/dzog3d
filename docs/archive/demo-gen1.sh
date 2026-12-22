#!/usr/bin/env bash
# Picture -> level -> walkable Dzog scene.
#
#   ./demo-gen1.sh          walk the last fitted seed (fit it first if absent)
#   ./demo-gen1.sh --fit    re-fit the photograph, then walk
#   ./demo-gen1.sh --seed out/generator/fitted_seed.txt
#
# Controls: WASD move, mouse look, R reset, Esc quit.
set -euo pipefail
cd "$(dirname "$0")"

PROFILE="${PROFILE:-fast}"
TARGET="${TARGET:-/home/jdunlap/Pictures/PXL_20261121_134809284.jpg}"
PASSES="${PASSES:-2}"
WALK="target/$PROFILE/rheo-generator-walk"
DEMO="target/$PROFILE/rheo-generator-demo"

fit=0
if [[ "${1:-}" == "--fit" ]]; then
    fit=1
    shift
fi

if (( fit )) || [[ ! -f out/generator/fitted_seed.txt ]]; then
    echo "rheo generator: fitting $TARGET"
    cargo build --profile "$PROFILE" -p rheo-generator --bins
    "$DEMO" --target "$TARGET" --passes "$PASSES"
else
    cargo build --profile "$PROFILE" -p rheo-generator --bin rheo-generator-walk
fi

echo "rheo generator: walking the fitted corridor"
echo "  first launch may compile the Dzog shader; later launches are warm"
exec "$WALK" "$@"
