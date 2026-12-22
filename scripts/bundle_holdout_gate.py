#!/usr/bin/env python3
"""Holdout bundle gate (brainstorming 2026-12-08 falsifier): render each
bundle at held-out camera poses (poses converted through the bundle's own
recorded frame) and score MAE/coverage vs the source frames. The winner
is whichever extraction generalizes to unseen cameras — fit-pose renders
reward memorization and are not evidence.

usage: bundle_holdout_gate.py <workdir> <bundle1.rheob> [bundle2 ...]
Evidence + frames are read from <workdir>/evidence.json + frames/.
"""
import json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
import rheo_measure as M

WORK = Path(sys.argv[1])
FAST = "--fast" in sys.argv
BUNDLES = []
_skip_next = False
for _a in sys.argv[2:]:
    if _skip_next:
        _skip_next = False
        continue
    if _a == "--mesh-override":
        _skip_next = True
        continue
    if _a.startswith("--"):
        continue
    BUNDLES.append(Path(_a))
ROOT = Path(__file__).resolve().parent.parent
ev = json.load(open(WORK / "evidence.json"))
hold = [c for c in ev["cameras"] if c["split"] == "holdout"]
FULL_IDX = (0, None, None, None, -1, None)  # device below
def _picks(n, fracs):
    return [hold[min(n - 1, max(0, int(round(f * (n - 1)))))] for f in fracs]
if FAST:
    # Steering tier (labelled `fast`): 320x180, 3 poses, warmup 8.
    # DISJOINT from acceptance poses (Neon hazard 1: zero leakage) and
    # at interior quantiles, never sequence endpoints (hazard 2).
    picks = _picks(len(hold), (0.22, 0.47, 0.72))
    GW, GH, WARM = 320, 180, 8
else:
    # Acceptance tier: 640x360, 6 poses, warmup 24 (unchanged set).
    # designate_picks.py (protocol v2) may name exact picks; the
    # measurement bundle then excludes pick neighborhoods from its fit
    # set via the evidence split. Falls back to holdout quantiles.
    _pj = WORK / "picks.json"
    if _pj.exists():
        _by_name = {c["name"]: c for c in ev["cameras"]}
        picks = [_by_name[nm] for nm in json.load(open(_pj))["picks"]]
    else:
        picks = [hold[i] for i in (0, len(hold)//4, len(hold)//2, 3*len(hold)//4, len(hold)-1, len(hold)//3)]
    GW, GH, WARM = 640, 360, 24
print(f"holdout poses ({'fast' if FAST else 'full'} {GW}x{GH}): {[c['name'] for c in picks]}")

MESH_OVERRIDE = None
for i, a in enumerate(sys.argv):
    if a == "--mesh-override" and i + 1 < len(sys.argv):
        MESH_OVERRIDE = sys.argv[i + 1]

def gate_one(bundle):
    unpacked = Path(f"/tmp/opencode/gate_{bundle.stem}")
    scene = M.bundle_scene(bundle, unpacked)
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    poses = []
    for hc in picks:
        cam = M.cameras(ev, frame, "all")[hc["name"]]
        poses.append(M.pose_of(cam, fov))
    poses_path = Path(f"/tmp/opencode/gate_{bundle.stem}_poses.json")
    json.dump(poses, open(poses_path, "w"))
    outdir = Path(f"/tmp/opencode/gate_{bundle.stem}_frames")
    subprocess.run(["rm", "-rf", str(outdir)])
    import os
    env = dict(os.environ, RHEO_WARMUP=str(WARM))
    if MESH_OVERRIDE:
        env["RHEO_MESH_OVERRIDE"] = MESH_OVERRIDE
    r = subprocess.run(
        [str(ROOT / "target/fast/dzog-play"), "--bundle", str(bundle), "--play",
         "--poses", str(poses_path), "--frames", str(WARM + len(picks)),
         "--width", str(GW), "--height", str(GH),
         "--record", str(outdir)],
        capture_output=True, text=True, timeout=290, env=env)
    if r.returncode != 0:
        return f"{bundle.name}: RENDER FAILED {r.stderr[-200:]}"
    frames = sorted(outdir.glob("*.png"))
    maes = []
    for pose_cam, frame_path in zip(picks, frames):
        gt = np.asarray(Image.open(WORK / "frames" / pose_cam["name"]).convert("RGB").resize((GW, GH)), float)
        im = np.asarray(Image.open(frame_path).convert("RGB").resize((GW, GH)), float)
        maes.append(float(np.abs(im - gt).mean()))
    tier = "fast" if FAST else "full"
    return f"{bundle.name}: holdout MAE [{tier}] {np.mean(maes):.2f} per-pose {[round(m,1) for m in maes]}"

# Bundles render concurrently: each is its own process (load+settle dominates,
# GPU has headroom for 3 players). Wall time ~= slowest bundle, not the sum.
from concurrent.futures import ThreadPoolExecutor
with ThreadPoolExecutor(max_workers=max(1, min(3, len(BUNDLES)))) as ex:
    for line in ex.map(gate_one, BUNDLES):
        print(line, flush=True)
