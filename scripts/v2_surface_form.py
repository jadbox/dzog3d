#!/usr/bin/env python3
"""V2's form statistic per *surface*, not per slab.

The seed partitions a physical surface into several panels (a wall cut by a
doorway, a soffit split by posts), so a panel's support can fall under the
resolution floor even when the surface it belongs to is well measured. Panels on
one plane are one distinction: the statistic is computed on the union of their
pixels, which is the surface's own support.

usage: python3 scripts/v2_surface_form.py <styled-bundle> <evidence> <frames>
              <work-with-renders> [floor_px]
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M
import v2_form_metric as V

FLOOR_PX = 2048


def surface_key(panel: dict) -> tuple[int, int, float]:
    lo = np.array(panel["min"], float)
    hi = np.array(panel["max"], float)
    axis = int(np.argmin(hi - lo))
    plane = float(lo[axis] if abs(lo[axis]) < abs(hi[axis]) else hi[axis])
    side = -1 if abs(lo[axis]) < abs(hi[axis]) else 1
    return axis, side, round(plane / 0.05) * 0.05


def main() -> None:
    bundle, evidence_path, frames, renders = map(Path, sys.argv[1:5])
    floor = int(sys.argv[5]) if len(sys.argv) > 5 else FLOOR_PX
    scene = M.bundle_scene(bundle, Path("/tmp/opencode/v2sf_scene"))
    evidence = json.loads(evidence_path.read_text())
    panels = [(p["min"], p["max"]) for p in scene["panels"]]
    groups: dict[tuple, list[int]] = {}
    for index, panel in enumerate(scene["panels"]):
        groups.setdefault(surface_key(panel), []).append(index)
    fov = float(scene["camera"]["fov_deg"])
    poses = V.poses(scene, evidence, ("fit", "holdout"))

    samples: dict[tuple, list[tuple[float, float, float]]] = {key: [] for key in groups}
    for name, pose in poses.items():
        source_path = frames / name
        styled_path = renders / f"styled_{name}"
        authored_path = renders / f"authored_{name}"
        if not (source_path.exists() and styled_path.exists() and authored_path.exists()):
            continue
        owner, xs, ys = M.ownership(panels, pose, fov, 960, 540, stride=1)
        source_img = Image.open(source_path).convert("RGB")
        source = np.asarray(source_img.convert("L"))
        shuffled = M.shuffle_tiles(source)
        styled = np.asarray(Image.open(styled_path).convert("L"))
        authored = np.asarray(Image.open(authored_path).convert("L"))
        grad_source = M.signed_gradients(source)
        grad_shuffled = M.signed_gradients(shuffled)
        grad_styled = M.signed_gradients(styled)
        grad_authored = M.signed_gradients(authored)
        for key, members in groups.items():
            mask = np.isin(owner, members)
            support = int(mask.sum())
            if support < floor:
                continue
            seen = M.structure(*grad_source, mask)
            seen_shuffled = M.structure(*grad_shuffled, mask)
            drawn = M.structure(*grad_styled, mask)
            drawn_authored = M.structure(*grad_authored, mask)
            if None in (seen, seen_shuffled, drawn, drawn_authored):
                continue
            samples[key].append((M.compare(seen, drawn)[0],
                                 M.compare(seen, drawn_authored)[0],
                                 M.compare(seen_shuffled, drawn)[0]))

    print(f"surfaces {len(groups)}  floor {floor} px")
    print("plane(axis,side,coord)  members  n   support  styled   styled-shuffled [95%]      styled-authored")
    for key, members in sorted(groups.items()):
        rows = samples[key]
        if not rows:
            print(f"{str(key):<24} {str(members):<12} 0   below floor / no samples")
            continue
        styled = np.array([r[0] for r in rows])
        authored = np.array([r[1] for r in rows])
        shuffled = np.array([r[2] for r in rows])
        mean, low, high = M.bootstrap(styled - shuffled)
        mean_a, low_a, high_a = M.bootstrap(styled - authored)
        verdict = "pass" if low > 0 else ("fail" if high < 0 else "inadmissible")
        print(f"{str(key):<24} {str(members):<12} {len(rows):<2}  {floor}+      "
              f"{styled.mean():+.3f}  {mean:+.3f} [{low:+.3f}, {high:+.3f}]  "
              f"{mean_a:+.3f} [{low_a:+.3f}, {high_a:+.3f}]  {verdict}")


if __name__ == "__main__":
    main()
