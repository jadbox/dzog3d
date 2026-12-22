#!/usr/bin/env python3
"""Which transformation of a panel's shading matches the footage?

Panels 2 and 5 are anti-correlated with the footage even when their micro-form is
flat, so the defect is the panel's shading/placement, not its form. The four
candidate transforms of that shading are the identity, a mirror in u, a mirror in
v, and a half turn; the one that maximises signed-gradient agreement names the
repair (a mirrored basis, or a material whose motif and ground are swapped).

usage: python3 scripts/panel_shading_probe.py <work-with-renders> <evidence> <frames> <panels>
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import v2_form_metric as E
import v2_panel_form as O


def agree(observed, rendered, mask, transform):
    """The panel instrument's own agreement: doubled-angle cosine on mutual
    edges. A mirror in u or v sends theta -> -theta, i.e. 2theta -> -2theta;
    negating both axes is the identity under doubling, so there are two
    meaningful transforms plus the identity."""
    gx, gy = rendered
    if transform in ("flip-u", "half"):
        gx = -gx
    if transform in ("flip-v",):
        gy = -gy
    drawn = O.structure(gx, gy, mask)
    seen = O.structure(observed[0], observed[1], mask)
    if drawn is None or seen is None:
        return float("nan")
    return O.compare(seen, drawn)[0]


def main() -> None:
    work, evidence_path, frames = map(Path, sys.argv[1:4])
    wanted = [int(v) for v in sys.argv[4].split(",")]
    scene = json.loads((work / "scene/sections/scene.bin").read_text())
    evidence = json.loads(evidence_path.read_text())
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    poses = E.poses(scene, evidence, ("fit", "holdout"))
    transforms = ("identity", "flip-u", "flip-v", "half")
    for panel in wanted:
        sums = {name: [] for name in transforms}
        for name, pose in poses.items():
            source_path = frames / name
            rendered_path = work / f"styled_{name}"
            if not (source_path.exists() and rendered_path.exists()):
                continue
            owner, xs, ys = E.ownership(panels, pose, fov)
            mask = np.zeros((E.H, E.W), dtype=bool)
            mask[ys[owner == panel], xs[owner == panel]] = True
            if mask.sum() < 512:
                continue
            observed = O.signed_gradients(np.asarray(Image.open(source_path).convert("L")))
            rendered = O.signed_gradients(np.asarray(Image.open(rendered_path).convert("L")))
            for name in transforms:
                value = agree(observed, rendered, mask, name)
                if np.isfinite(value):
                    sums[name].append(value)
        print(f"panel {panel}: n {len(sums['identity'])}")
        for name in transforms:
            values = np.array(sums[name])
            if values.size == 0:
                continue
            print(f"  {name:9} mean {values.mean():+.3f}  median {np.median(values):+.3f}")


if __name__ == "__main__":
    main()
