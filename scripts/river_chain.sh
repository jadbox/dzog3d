#!/usr/bin/env bash
# River -> representative world bundle, one chain (ledger 9.31 spec).
#
# Capture spec (the user's part): lateral sway +-1 m at ~0.2 Hz while
# advancing, at least two back-and-forth passes (heading reversals >=120
# degrees), 20-30 s. Acceptance at capture: depth-agreement relIQR < 0.35
# (film-run 0.168, the old river 1.173). This script refuses above 0.35.
#
# usage: river_chain.sh <video> <workdir> <out.rheob>
#        [--fps 6] [--start 0] [--duration 30] [--voxel 0.3]
#        [--allow-drift] [--dry-run]
set -euo pipefail
cd "$(dirname "$0")/.."

VIDEO=${1:?usage: river_chain.sh <video> <workdir> <out.rheob>}
WORK=${2:?usage: river_chain.sh <video> <workdir> <out.rheob>}
OUT=${3:?usage: river_chain.sh <video> <workdir> <out.rheob>}
shift 3
FPS=6; START=0; DURATION=30; VOXEL=0.3; ALLOW=0; DRY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --fps) FPS=$2; shift 2;;
    --start) START=$2; shift 2;;
    --duration) DURATION=$2; shift 2;;
    --voxel) VOXEL=$2; shift 2;;
    --allow-drift) ALLOW=1; shift;;
    --dry-run) DRY=1; shift;;
    *) echo "unknown option $1"; exit 2;;
  esac
done
[ -f "$VIDEO" ] || { echo "missing video: $VIDEO"; exit 2; }
mkdir -p "$WORK" /mnt/storage/opencode/tmp
export RHEO_SCRATCH=/mnt/storage/opencode/tmp
LOG="$WORK/chain.log"
PY="$HOME/.venvs/depthpro/bin/python"

if [ "$DRY" -eq 1 ]; then
  cat <<EOF
dry-run plan (no work):
  stage 1  dzog-gen $VIDEO $OUT --work $WORK --dense --fps $FPS --start $START --duration $DURATION
           guard: depth-agreement relIQR < 0.35, else refuse
  stage 2  DZOG_FIT_ALL=1 $PY scripts/dp2_depth_all.py $WORK
  stage 3  $PY scripts/dp2_fuse_probe.py $WORK --stride 4 --voxel 0.04
  stage 4  $PY scripts/dp2_export_field.py $WORK $OUT --from-fused
  stage 5  DZOG_FIT_ALL=1 ./target/fast/dzog_solve $WORK --rounds 12 --scale <anchor>
  stage 6  scripts/field_out_to_state.py $WORK/field_out.bin $WORK/field_state.npz
  stage 7  scripts/dp2_density_section.py $WORK $OUT --voxel $VOXEL --scale <anchor> --gain -0.5
  stage 8  pack density, appearance (all views), depths (all views)
  stage 9  scripts/bundle_holdout_gate.py $WORK <final>
  evidence: \$RHEO_SCRATCH/gate_<stem>_frames
EOF
  exit 0
fi

stage() { echo "== $*" | tee -a "$LOG"; }

stage "generate (dzog-gen --dense, fps $FPS, ${DURATION}s from ${START}s)"
./target/fast/dzog-gen "$VIDEO" "$OUT" --work "$WORK" --dense --fps "$FPS" \
  --start "$START" --duration "$DURATION" 2>&1 | tee -a "$LOG"
REL=$(grep -oE "depth agreement relIQR [0-9.]+" "$LOG" | tail -1 | grep -oE "[0-9.]+$")
echo "capture depth-agreement relIQR ${REL:-unknown} (bar 0.35)"
if [ -z "${REL:-}" ]; then echo "REFUSE: no depth-agreement metric in the log"; exit 3; fi
if [ "$ALLOW" -eq 0 ] && python3 -c "import sys; sys.exit(0 if float('$REL') > 0.35 else 1)"; then
  echo "REFUSE: relIQR $REL > 0.35 — this capture cannot support a representative field."
  echo "Recapture: lateral sway +-1 m at ~0.2 Hz, >=2 back-and-forth passes, 20-30 s."
  exit 3
fi

stage "depths (DepthPro2, every frame)"
DZOG_FIT_ALL=1 "$PY" scripts/dp2_depth_all.py "$WORK" 2>&1 | tail -2 | tee -a "$LOG"

stage "fuse (stride 4, voxel 0.04)"
"$PY" scripts/dp2_fuse_probe.py "$WORK" --stride 4 --voxel 0.04 2>&1 | tail -3 | tee -a "$LOG"
SCALE=$(python3 -c "import json;print(json.load(open('$WORK/scale.json'))['scale_m_per_unit'])")
echo "anchor $SCALE"

stage "export field"
"$PY" scripts/dp2_export_field.py "$WORK" "$OUT" --from-fused 2>&1 | tail -1 | tee -a "$LOG"

stage "energy evolution (dzog-solve)"
DZOG_FIT_ALL=1 ./target/fast/dzog_solve "$WORK" --rounds 12 --scale "$SCALE" 2>&1 | tail -4 | tee -a "$LOG"
python3 scripts/field_out_to_state.py "$WORK/field_out.bin" "$WORK/field_state.npz"

stage "density grid (${VOXEL} m, surface)"
python3 scripts/dp2_density_section.py "$WORK" "$OUT" --voxel "$VOXEL" --scale "$SCALE" --gain -0.5 2>&1 | tail -2 | tee -a "$LOG"

stage "pack density"
MID="${OUT%.rheob}_density.rheob"
python3 scripts/pack_section.py "$WORK/density_section.bin" evidence/density "$OUT" "$MID" 2>&1 | tail -1 | tee -a "$LOG"

stage "appearance (all registered views, pose_of frame)"
python3 scripts/build_appearance_all.py "$WORK" "$MID" "$WORK/appearance_all.bin" 2>&1 | tail -2 | tee -a "$LOG"
APPD="${OUT%.rheob}_appearance.rheob"
python3 scripts/pack_section.py "$WORK/appearance_all.bin" evidence/appearance "$MID" "$APPD" 2>&1 | tail -1 | tee -a "$LOG"

stage "depths section (all views)"
WPM=$(python3 - "$WORK" "$APPD" <<'PY'
import json, sys
sys.path.insert(0, "scripts")
import rheo_measure as M
from pathlib import Path
work, bundle = Path(sys.argv[1]), Path(sys.argv[2])
ev = json.load(open(work / "evidence.json"))
scene = M.bundle_scene(bundle, Path("/mnt/storage/opencode/tmp/wpm_scene"))
frame = M.Frame.of(scene)
print(frame.scale / float(ev["gauge"]["scale_m_per_unit"]))
PY
)
echo "world per metre $WPM"
"$PY" scripts/dense_section.py "$WORK" "$APPD" --downsample 4 --world-per-metre "$WPM" --out "$WORK/dense_all.bin" 2>&1 | tail -2 | tee -a "$LOG"
FINAL="${OUT%.rheob}_world.rheob"
python3 scripts/pack_section.py "$WORK/dense_all.bin" evidence/dense "$APPD" "$FINAL" 2>&1 | tail -1 | tee -a "$LOG"

stage "gate (full tier)"
python3 scripts/bundle_holdout_gate.py "$WORK" "$FINAL" 2>&1 | tail -1 | tee -a "$LOG"
echo "bundle: $FINAL"
echo "done. gate line above is the acceptance; gate frames under $RHEO_SCRATCH"
