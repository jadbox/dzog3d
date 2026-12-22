#!/usr/bin/env python3
"""Floor-flicker gate: how much does the floor change between consecutive views?

A page is a function of the surface point, so as the camera moves the floor's
colour at a fixed world point should not change; only parallax on the floor's
edges should differ between consecutive frames. A noisy or aliased page makes
the *interior* of the floor change too, and that is the shimmer the eye sees.
This measures the consecutive-frame diff restricted to the floor's pixels, so
motion of the walls or the actor does not count.

usage: floor_flicker.py <bundle> <evidence> <frames-dir> [--poses N] [--out dir]
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M


def main() -> None:
    bundle, evidence_path, frames = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    count = int(sys.argv[sys.argv.index("--poses") + 1]) if "--poses" in sys.argv else 12
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else Path("/tmp/opencode/floor")
    out.mkdir(parents=True, exist_ok=True)
    width, height = 960, 540

    scene = M.bundle_scene(bundle, out / "scene")
    evidence = json.loads(evidence_path.read_text())
    frame = M.Frame.of(scene)
    cameras = M.cameras(evidence, frame, "fit")
    fov = float(scene["camera"]["fov_deg"])
    stride = int(sys.argv[sys.argv.index("--stride") + 1]) if "--stride" in sys.argv else 1
    names = sorted(cameras)[::stride][:count]
    poses = [M.pose_of(cameras[name], fov) for name in names]
    clean = [{key: (value.tolist() if hasattr(value, "tolist") else value)
              for key, value in pose.items()} for pose in poses]
    pose_path = out / "poses.json"
    pose_path.write_text(json.dumps(clean))

    record = out / "record"
    subprocess.run(
        [M.PLAY, "--bundle", str(bundle), "--play", "--frames", str(len(clean)),
         "--width", str(width), "--height", str(height), "--poses", str(pose_path),
         "--record", str(record)],
        env={**os.environ, "RHEO_WARMUP": "256", "RHEO_OPT_exposure": "1.0"},
        capture_output=True, text=True,
    )
    panels = [(p["min"], p["max"]) for p in scene["panels"]]
    # The floor is the panel whose normal is +Y and extent is largest in x/z.
    floor = None
    for index, (lo, hi) in enumerate(panels):
        extent = np.array(hi) - np.array(lo)
        if extent[1] < 0.1 and extent[0] * extent[2] > (floor[0] if floor else 0):
            floor = (extent[0] * extent[2], index)
    if floor is None:
        raise SystemExit("floor_flicker: no floor panel found")
    floor_index = floor[1]

    frames_out = sorted(record.glob("*.png"))
    luma = [np.asarray(Image.open(p).convert("L"), dtype=float) for p in frames_out]
    diffs = []
    for index in range(len(luma) - 1):
        mask_a = M.ownership(panels, poses[index], fov, width, height, stride=1)[0] == floor_index
        mask_b = M.ownership(panels, poses[index + 1], fov, width, height, stride=1)[0] == floor_index
        both = mask_a & mask_b
        if both.sum() < 256:
            continue
        # Shrink the mask to the floor's interior, away from parallax edges.
        diffs.append(float(np.abs(luma[index + 1][both] - luma[index][both]).mean()))
    print(f"floor panel {floor_index}, {len(diffs)} consecutive views")
    print(f"  mean floor diff {np.mean(diffs):.3f}  max {np.max(diffs):.3f}  last {diffs[-1]:.3f}")
    (out / "floor.json").write_text(json.dumps({
        "bundle": str(bundle), "floor": floor_index, "diffs": diffs,
        "mean": float(np.mean(diffs)), "max": float(np.max(diffs)),
    }, indent=1))


if __name__ == "__main__":
    main()
