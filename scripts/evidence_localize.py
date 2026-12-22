#!/usr/bin/env python3
"""Localize an evidence cloud to the volume the observers actually saw.

A reconstruction's points include distant background: a map's far wall, sky
fragments, a corridor's vanishing end. `scene from-evidence` builds the room
shell from the *whole* cloud, so a capture of one room inside a large map gets a
map-sized shell whose walls sit outside the render's range and the room
disappears.

The rule is local and scale-free: keep the points within a fraction of the
observers' own path diagonal of some observer. That is the observed volume, and
it is the only support the seed may claim.

usage: evidence_localize.py <evidence.json> <out.json> [--fraction 0.35]
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np


def main() -> None:
    source, out = Path(sys.argv[1]), Path(sys.argv[2])
    fraction = float(sys.argv[sys.argv.index("--fraction") + 1]) if "--fraction" in sys.argv else 0.35
    evidence = json.loads(source.read_text())
    centers = np.array([camera["center"] for camera in evidence["cameras"]], dtype=float)
    points = np.array([point["xyz"] for point in evidence["points"]], dtype=float)
    lo, hi = centers.min(axis=0), centers.max(axis=0)
    extent = hi - lo
    diagonal = float(np.linalg.norm(extent))
    radius = fraction * diagonal if diagonal > 0.0 else 1.0

    keep = np.zeros(len(points), dtype=bool)
    for start in range(0, len(centers), 256):
        block = centers[start:start + 256]
        distances = np.linalg.norm(points[:, None, :] - block[None, :, :], axis=2).min(axis=1)
        keep |= distances <= radius

    kept = [point for point, flag in zip(evidence["points"], keep) if flag]
    evidence["points"] = kept
    evidence["window"] = (
        f"{evidence.get('window', '')}; localized to {len(kept)}/{len(points)} points "
        f"within {radius:.3f} units of an observer"
    )
    out.write_text(json.dumps(evidence))
    print(
        f"localized {len(kept)}/{len(points)} points  path diagonal {diagonal:.2f}  "
        f"radius {radius:.2f} -> {out}"
    )


if __name__ == "__main__":
    main()
