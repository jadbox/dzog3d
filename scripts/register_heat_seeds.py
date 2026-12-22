#!/usr/bin/env python3
"""Register the observed heat cloud on the fitted scene's one support.

The heat seeds are in the observed frame. The fitted scene is a different
explication of the same room, so a seed is only usable where it lands on a
scene surface. Each seed is projected to the nearest panel or capsule surface;
seeds farther than `--radius` are dropped, not guessed. The survivors are
voxel-deduplicated and written for the Holon growth law.

usage: python3 scripts/register_heat_seeds.py <scene.json> <heat.json> <out.json>
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np


def closest_on_box(p: np.ndarray, lo: np.ndarray, hi: np.ndarray):
    q = np.clip(p, lo, hi)
    outside = np.linalg.norm(p - q)
    if outside > 1e-9:
        n = (p - q) / outside
        return q, n, outside
    # Inside: nearest face and its outward normal.
    faces = np.stack([p - lo, hi - p])
    axis, side = np.unravel_index(int(np.argmin(faces)), faces.shape)
    q = p.copy()
    q[axis] = lo[axis] if side == 0 else hi[axis]
    n = np.zeros(3)
    n[axis] = -1.0 if side == 0 else 1.0
    return q, n, float(faces[axis, side])


def closest_on_capsule(p, a, b, radius):
    ab = b - a
    denom = float(ab @ ab)
    t = 0.0 if denom < 1e-12 else float(np.clip((p - a) @ ab / denom, 0.0, 1.0))
    q = a + ab * t
    offset = p - q
    length = float(np.linalg.norm(offset))
    if length < 1e-9:
        # Pick a stable radial normal for a point on the axis.
        axis = ab / max(np.linalg.norm(ab), 1e-9)
        side = np.cross(axis, np.array([0.0, 1.0, 0.0]))
        if np.linalg.norm(side) < 1e-6:
            side = np.cross(axis, np.array([1.0, 0.0, 0.0]))
        n = side / max(np.linalg.norm(side), 1e-9)
        return q + n * radius, n, 0.0
    n = offset / length
    return q + n * radius, n, max(0.0, length - radius)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("scene", type=Path)
    ap.add_argument("heat", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--radius", type=float, default=0.30)
    ap.add_argument("--voxel", type=float, default=0.25)
    ap.add_argument("--max-seeds", type=int, default=120)
    ap.add_argument("--max-input", type=int, default=4000)
    args = ap.parse_args()

    scene = json.loads(args.scene.read_text())
    heat = json.loads(args.heat.read_text())["seeds"]
    heat.sort(key=lambda s: -s["heat"])
    heat = heat[: args.max_input]
    panels = [(np.array(p["min"], float), np.array(p["max"], float)) for p in scene["panels"]]
    caps = [(np.array(c["a"], float), np.array(c["b"], float), float(c["radius"]))
            for c in scene["capsules"]]
    survivors = []
    for seed in heat:
        p = np.array(seed["p"], float)
        best = None
        for lo, hi in panels:
            q, n, d = closest_on_box(p, lo, hi)
            if best is None or d < best[2]:
                best = (q, n, d)
        for a, b, r in caps:
            q, n, d = closest_on_capsule(p, a, b, r)
            if best is None or d < best[2]:
                best = (q, n, d)
        if best is None or best[2] > args.radius:
            continue
        q, n, d = best
        q = q + n * 0.02
        survivors.append({"p": [round(float(v), 4) for v in q],
                          "n": [round(float(v), 4) for v in n],
                          "color": seed["color"], "heat": seed["heat"],
                          "source": seed["view"], "snap": round(float(d), 3)})
    # One seed per voxel, highest heat wins.
    voxels = {}
    for seed in survivors:
        key = tuple(np.floor(np.array(seed["p"]) / args.voxel).astype(int))
        if key not in voxels or seed["heat"] > voxels[key]["heat"]:
            voxels[key] = seed
    seeds = sorted(voxels.values(), key=lambda s: -s["heat"])[: args.max_seeds]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({"seed_count": len(seeds), "seeds": seeds}, separators=(",", ":")))
    print(f"registered {len(seeds)} / {len(heat)} seeds within {args.radius} m, voxel {args.voxel} m")
    if seeds:
        print(f"snap distance median {np.median([s['snap'] for s in seeds]):.3f} m")
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
