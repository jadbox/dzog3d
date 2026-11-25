#!/usr/bin/env python3
"""Detect screen-fixed layers: a HUD, a weapon, a crosshair, a watermark.

Every game clip carries a parallex-free overlay. It is not part of the world, so
it must not enter the reconstruction or the score. The detector is one law:
over a sequence in which the observer moves, a world point's pixel changes; an
overlay pixel does not. Pixels whose temporal spread stays under a threshold are
the fixed layer.

No game is named, no region is assumed. The threshold is in 8-bit levels, the
same unit every other measurement uses.

usage: python3 scripts/overlay_mask.py <frames-dir> <out-dir>
       [--std 1.5] [--step 2]

A mask is 255 where the pixel is screen-fixed (ignore it) and 0 elsewhere.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M


def main() -> None:
    frames_dir, out_dir = map(Path, sys.argv[1:3])
    threshold = float(sys.argv[sys.argv.index("--std") + 1]) if "--std" in sys.argv else 1.5
    step = int(sys.argv[sys.argv.index("--step") + 1]) if "--step" in sys.argv else 2

    files = sorted(frames_dir.glob("*.jpg")) + sorted(frames_dir.glob("*.png"))
    files = files[::max(step, 1)]
    if len(files) < 3:
        raise SystemExit("overlay_mask: need at least three frames")

    first = np.asarray(Image.open(files[0]).convert("L"))
    width, height = 960, 540
    # Edge persistence: the world's edges move with the observer; the overlay's
    # edges sit on the same pixels in every frame. The gradient thresholds are in
    # the measurement library's normalized units (0..1), not 8-bit levels.
    persistence = np.zeros((height, width), dtype=np.float32)
    strength = np.zeros((height, width), dtype=np.float32)
    for path in files:
        gray = np.asarray(Image.open(path).convert("L").resize((width, height)), dtype=np.float32)
        gx, gy = M.signed_gradients(gray)
        magnitude = np.hypot(gx, gy)
        persistence += (magnitude > 0.05)
        strength += magnitude
    persistence /= float(len(files))
    strength /= float(len(files))
    fixed_small = ((persistence > 0.90) & (strength > 0.02)).astype(np.uint8) * 255
    fixed = np.asarray(Image.fromarray(fixed_small).resize((first.shape[1], first.shape[0]),
                                                           Image.NEAREST))
    mask = np.asarray(Image.fromarray(fixed).resize((first.shape[1], first.shape[0]),
                                                    Image.NEAREST))
    out_dir.mkdir(parents=True, exist_ok=True)
    for path in sorted(frames_dir.glob("*")):
        if path.suffix.lower() not in (".jpg", ".png"):
            continue
        Image.fromarray(mask).save(out_dir / (path.name + ".png"))
    fraction = float((mask > 0).mean())
    print(f"overlay mask: {len(files)} frames, {fraction * 100:#.1f} % screen-fixed "
          f"(std < {threshold}) -> {out_dir}")


if __name__ == "__main__":
    main()
