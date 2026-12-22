#!/usr/bin/env python3
"""Temporal stability: does a still surface change between frames?

A surface's appearance is a function of the surface point, not of the frame.
When it is not -- a field that is still converging, a page whose residency
shifts, a baked foreground that re-samples at new uv -- consecutive frames at a
FIXED pose differ. This instrument renders N frames at one pose and measures the
consecutive-frame difference. A converged render is exactly zero; a temporal
artifact is a nonzero tail that decays with the warmup.

This is the numeric replacement for an eye on a clip: a shimmer is a nonzero
diff, and a fix is a diff that falls below the gate.

usage: temporal_stability.py <bundle.rheob> <pose.json>
       [--frames 32] [--warmup 0] [--width 960] [--height 540] [--out dir]
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

W, H = 960, 540


def main() -> None:
    bundle, pose = Path(sys.argv[1]), Path(sys.argv[2])
    frames = int(sys.argv[sys.argv.index("--frames") + 1]) if "--frames" in sys.argv else 32
    warmup = int(sys.argv[sys.argv.index("--warmup") + 1]) if "--warmup" in sys.argv else 0
    width = int(sys.argv[sys.argv.index("--width") + 1]) if "--width" in sys.argv else W
    height = int(sys.argv[sys.argv.index("--height") + 1]) if "--height" in sys.argv else H
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else Path("/tmp/opencode/ts")
    out.mkdir(parents=True, exist_ok=True)
    record = out / "record"
    subprocess.run(
        [M.PLAY, "--bundle", str(bundle), "--play", "--frames", str(frames),
         "--width", str(width), "--height", str(height), "--pose", str(pose),
         "--record", str(record)],
        env={**os.environ, "RHEO_WARMUP": str(warmup), "RHEO_OPT_exposure": "1.0"},
        capture_output=True, text=True,
    )
    names = sorted(record.glob("*.png"))
    if len(names) < 2:
        raise SystemExit("temporal_stability: fewer than two frames rendered")
    luma = np.stack([np.asarray(Image.open(p).convert("L"), dtype=float) for p in names])
    diffs = np.abs(np.diff(luma, axis=0)).mean(axis=(1, 2))
    print(f"warmup {warmup}  frames {len(names)}  consecutive mean-abs-diff (0..255)")
    for index, value in enumerate(diffs, start=1):
        print(f"  {index:2}->{index + 1:2}: {value:8.3f}")
    print(f"  first {diffs[0]:.3f}  last {diffs[-1]:.3f}  max {diffs.max():.3f}")
    verdict = "STABLE" if diffs[-1] < 0.5 else "UNSTABLE"
    print(f"verdict: {verdict} (tail {diffs[-1]:.3f})")
    (out / "stability.json").write_text(
        __import__("json").dumps({
            "bundle": str(bundle), "pose": str(pose), "warmup": warmup,
            "frames": len(names), "diffs": [float(v) for v in diffs],
            "first": float(diffs[0]), "last": float(diffs[-1]), "max": float(diffs.max()),
            "verdict": verdict,
        }, indent=1)
    )


if __name__ == "__main__":
    main()
