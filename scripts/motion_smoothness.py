#!/usr/bin/env python3
"""Moving-camera smoothness: does the image change *smoothly* under motion?

A still surface's colour is a function of the surface point, so a moving camera
produces a first difference that varies smoothly with the view. A temporal
artifact (shimmer, a re-solving field, an aliased page) adds high-frequency
spikes. The metric is the SECOND difference of the per-frame mean-abs-diff: a
smooth pan has a small second difference; flicker spikes it. Reported as the
max second difference and its fraction of the mean first difference.

Independent of demo3d's own detector, by construction.

usage: motion_smoothness.py <bundle> <poses.json> [--warmup 256] [--out dir]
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
    bundle, poses_path = Path(sys.argv[1]), Path(sys.argv[2])
    warmup = int(sys.argv[sys.argv.index("--warmup") + 1]) if "--warmup" in sys.argv else 256
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else Path("/tmp/opencode/ms")
    out.mkdir(parents=True, exist_ok=True)
    poses = json.loads(poses_path.read_text())
    record = out / "record"
    subprocess.run(
        [M.PLAY, "--bundle", str(bundle), "--play", "--frames", str(len(poses)),
         "--width", "640", "--height", "360", "--poses", str(poses_path),
         "--record", str(record)],
        env={**os.environ, "RHEO_WARMUP": str(warmup), "RHEO_OPT_exposure": "1.0"},
        capture_output=True, text=True,
    )
    fs = sorted(record.glob("*.png"))
    luma = [np.asarray(Image.open(f).convert("L"), dtype=float) for f in fs]
    first = np.array([np.abs(luma[i + 1] - luma[i]).mean() for i in range(len(luma) - 1)])
    second = np.abs(np.diff(first))
    print(f"poses {len(luma)}  mean first-diff {first.mean():.2f}  max first {first.max():.2f}")
    print(f"max second-diff {second.max():.3f}  mean second {second.mean():.3f}  "
          f"flicker ratio (max2/mean1) {second.max() / max(first.mean(), 1e-6):.4f}")
    verdict = "SMOOTH" if second.max() / max(first.mean(), 1e-6) < 0.5 else "FLICKER"
    print(f"verdict: {verdict}")
    (out / "smoothness.json").write_text(json.dumps({
        "bundle": str(bundle), "poses": len(luma),
        "mean_first": float(first.mean()), "max_first": float(first.max()),
        "max_second": float(second.max()), "mean_second": float(second.mean()),
        "ratio": float(second.max() / max(first.mean(), 1e-6)), "verdict": verdict,
    }, indent=1))


if __name__ == "__main__":
    main()
