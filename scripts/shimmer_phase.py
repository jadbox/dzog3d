#!/usr/bin/env python3
"""Sub-pixel phase variance: the shimmer detector for any seed.

The correct instrument for the artifact the mean-diff metrics missed. A still
surface must not change its own pixels when the camera slides by a fraction of a
pixel. Render the same pose at N sub-pixel offsets along the camera's right
axis, take the per-pixel luma variance across phases, and report its p99 and
median by image band. Smooth shading gives a low spread; an explicate
discontinuity (a patch seam, a page teixel, a specular edge) gives a high spread
exactly where the detail frequency exceeds the pixel rate.

This is the demo3d `--shimmer` methodology applied to a `dzog-play` seed: the
gate is relative to the image's own smooth regions (p99/median), so it carries no
absolute magic constant.

usage: shimmer_phase.py <bundle> <pose.json> [--width 640] [--height 360]
                          [--phases 8] [--step 0.002] [--warmup 256] [--out dir]
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

PLAY = "target/fast/dzog-play"


def bands(height: int):
    third = height // 3
    return [("ceiling", slice(0, third)), ("walls", slice(third, 2 * third)),
            ("floor", slice(2 * third, height))]


def main() -> None:
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    bundle = Path(sys.argv[1])
    pose = json.loads(Path(sys.argv[2]).read_text())
    arg = lambda name, default: (type(default)(sys.argv[sys.argv.index(name) + 1])
                                 if name in sys.argv else default)
    width = arg("--width", 640)
    height = arg("--height", 360)
    phases = arg("--phases", 8)
    step = arg("--step", 0.002)
    warmup = arg("--warmup", 256)
    out = Path(arg("--out", "/tmp/opencode/shimmer_phase"))
    out.mkdir(parents=True, exist_ok=True)
    record = out / "record"
    for stale in record.glob("*.png"):
        stale.unlink()

    poses = []
    for index in range(phases):
        shifted = dict(pose)
        position = list(pose["position"])
        position[0] += index * step  # +X right axis at yaw 0; a pure sub-pixel slide
        shifted["position"] = position
        poses.append(shifted)
    pose_path = out / "phases.json"
    pose_path.write_text(json.dumps(poses))

    result = subprocess.run(
        [PLAY, "--bundle", str(bundle), "--play", "--frames", str(phases),
         "--width", str(width), "--height", str(height),
         "--poses", str(pose_path), "--record", str(record)],
        env={**os.environ, "RHEO_WARMUP": str(warmup), "RHEO_OPT_exposure": "1.0"},
        capture_output=True, text=True,
    )
    frames = sorted(record.glob("*.png"))
    if result.returncode != 0 or len(frames) < phases:
        print(f"shimmer_phase: render failed ({result.returncode}); "
              f"{len(frames)}/{phases} frames", file=sys.stderr)
        print(result.stderr[-800:], file=sys.stderr)
        sys.exit(1)

    luma = np.array([np.asarray(Image.open(f).convert("L"), dtype=float) for f in frames])
    variance = luma.var(axis=0)
    summary = {"bundle": str(bundle), "poses": phases, "step": step,
               "width": width, "height": height, "bands": {}}
    for name, sl in bands(height):
        v = variance[sl]
        median = float(np.median(v))
        summary["bands"][name] = {
            "median": round(median, 4),
            "p99": round(float(np.percentile(v, 99)), 2),
            "ratio": round(float(np.percentile(v, 99)) / max(median, 1.0e-4), 2),
        }
    overall_median = float(np.median(variance))
    overall_p99 = float(np.percentile(variance, 99))
    summary["overall"] = {"median": round(overall_median, 4),
                          "p99": round(overall_p99, 2),
                          "ratio": round(overall_p99 / max(overall_median, 1.0e-4), 2)}
    (out / "shimmer.json").write_text(json.dumps(summary, indent=1))
    print(json.dumps(summary, indent=1))


if __name__ == "__main__":
    main()
