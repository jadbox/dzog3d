#!/usr/bin/env zsh
# Video -> bundle in one chain (filmrun-proven 2026-12-08, ledger 8.75):
#   frames -> COLMAP (PINHOLE) -> evidence (gauge by camera height)
#   -> upright -> primitives -> seed_build bundle.
# Usage: scripts/reconstruct_video.sh <video.mp4> <workdir> <profile.json> <out.rheob>
# The profile must pin evidence/frames/primitives paths inside <workdir>
# (filmrun.json pins /mnt/storage/opencode/filmrun_sfm/... + /tmp primitives).
# Scale is not guessed: ingest at raw units, upright, then set
# gauge.scale_m_per_unit from the median camera height above the p5
# ground (1.6 m observer gauge) — the mistake this fixes cost a day.
set -eu
cd "$(dirname "$0")/.."

VIDEO="$1"; WORK="$2"; PROFILE="$3"; OUT="$4"
mkdir -p "$WORK/frames"

echo "== frames (2s..18s @6fps, the filmrun window)"
if [ -z "$(ls -A "$WORK/frames" 2>/dev/null)" ]; then
  ffmpeg -y -v error -ss 2 -i "$VIDEO" -t 16 -vf fps=6,scale=1920:1080 -q:v 3 "$WORK/frames/%04d.jpg"
fi

echo "== colmap (PINHOLE, sequential)"
rm -f "$WORK/database.db"
colmap feature_extractor --database_path "$WORK/database.db" \
  --image_path "$WORK/frames" --ImageReader.single_camera 1 \
  --ImageReader.camera_model PINHOLE --SiftExtraction.max_num_features 8192 >/dev/null 2>&1
colmap sequential_matcher --database_path "$WORK/database.db" \
  --SequentialMatching.overlap 10 --SequentialMatching.loop_detection 0 >/dev/null 2>&1
rm -rf "$WORK/sparse"; mkdir -p "$WORK/sparse"
colmap mapper --database_path "$WORK/database.db" --image_path "$WORK/frames" \
  --output_path "$WORK/sparse" >/dev/null 2>&1
MODEL=$(colmap model_analyzer --path "$WORK/sparse/0" 2>&1 | grep -q "Registered images: 96" && echo "$WORK/sparse/0" || echo "")
if [ -z "$MODEL" ]; then
  for d in "$WORK"/sparse/*/; do
    n=$(colmap model_analyzer --path "$d" 2>&1 | grep -oE "Registered images: [0-9]+" | grep -oE "[0-9]+")
    if [ "${n:-0}" -ge 90 ]; then MODEL="${d%/}"; break; fi
  done
fi
[ -n "$MODEL" ] || { echo "reconstruct: no model with >=90 registered images in $WORK/sparse"; exit 1; }
echo "model: $MODEL"

echo "== evidence (raw units; gauge fixed after upright)"
./target/fast/rheo ingest evidence --model "$MODEL" --out "$WORK/evidence_raw.json" \
  --scale 1.0 --camera-height 1.6 --source "$(basename "$VIDEO")" >/dev/null
python3 scripts/evidence_upright.py "$WORK/evidence_raw.json" "$WORK/evidence.json" >/dev/null

echo "== gauge scale from camera height"
python3 - "$WORK/evidence.json" <<'PY'
import json, sys
import numpy as np
path = sys.argv[1]
d = json.load(open(path))
P = np.array([p["xyz"] for p in d["points"]], float)
C = np.array([c["center"] for c in d["cameras"]], float)
ground = np.percentile(P[:, 1], 5)
height_units = float(np.median(C[:, 1]) - ground)
scale = 1.6 / height_units
d["gauge"]["scale_m_per_unit"] = round(scale, 6)
json.dump(d, open(path, "w"))
print(f"gauge: median cam height {height_units:.2f} units -> scale {scale:.4f} m/unit")
PY

echo "== primitives"
PRIMS=$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['primitives'])" "$PROFILE")
./target/fast/rheo evaluate primitives --evidence "$WORK/evidence.json" --out "$PRIMS" | tail -1

echo "== seed bundle"
python3 scripts/seed_build.py --profile "$PROFILE" --out "$OUT"
echo "bundle: $OUT"
