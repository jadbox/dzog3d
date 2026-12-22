#!/usr/bin/env python3
"""Photometric floor: place the floor from the footage's bright low field.

The reconstruction's fitted planes are not the floor on Q2 (the one horizontal
plane is the ceiling). This instrument finds the floor *photometrically*: the
wall bases are the strongest bright-below / dark-above edge in the lower field,
so for a candidate floor height it projects the room box's wall-base perimeter
through every fit camera and scores the luma step there. The peak over the floor
height is the footage's floor.

The estimate uses the physical up (the camera's own up: COLMAP's camera y is
down) and the point support, never an aligned world axis, so the floor height —
and the metric scale — is invariant to the world's vertical convention.

usage: floor_photo.py <evidence.json> <frames-dir>
       [--box-trim 0.02] [--low -2.5] [--high 0.5] [--step 0.05]

Report only: this is an instrument. It is not wired into the seed because it has
to clear the 5 % scale gate first (Task 6.2b).
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

LUMA = np.array([0.2126, 0.7152, 0.0722])


def rotation(q) -> np.ndarray:
    w, x, y, z = q
    n = float(np.sqrt(w * w + x * x + y * y + z * z)) or 1.0
    w, x, y, z = w / n, x / n, y / n, z / n
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    parser.add_argument("frames", type=Path)
    parser.add_argument("--box-trim", type=float, default=0.02)
    parser.add_argument("--reach", type=float, default=3.0,
                        help="search the floor within this many units of the camera median")
    parser.add_argument("--step", type=float, default=0.05)
    parser.add_argument("--up", type=str, default=None, help="override x,y,z (diagnostic)")
    args = parser.parse_args()

    evidence = json.loads(args.evidence.read_text())
    intrinsics = evidence["intrinsics"]
    fx, fy, cx, cy = intrinsics["fx"], intrinsics["fy"], intrinsics["cx"], intrinsics["cy"]
    width, height = intrinsics["width"], intrinsics["height"]

    # Physical up: the camera's own up. COLMAP's camera y axis is image-down.
    ups = [rotation(np.array(c["quaternion"], float)).T @ np.array([0.0, -1.0, 0.0])
           for c in evidence["cameras"]]
    up = np.mean(ups, axis=0)
    up /= np.linalg.norm(up)
    if args.up:
        up = np.array([float(v) for v in args.up.split(",")], float)
        up /= np.linalg.norm(up)
    helper = np.array([1.0, 0.0, 0.0]) if abs(up[0]) < 0.9 else np.array([0.0, 0.0, 1.0])
    right = np.cross(helper, up)
    right /= np.linalg.norm(right)
    back = np.cross(right, up)
    axes = np.stack([right, up, back])  # evidence -> aligned (rows)

    points = np.array([p["xyz"] for p in evidence["points"]], float) @ axes.T
    cameras = np.array([c["center"] for c in evidence["cameras"]], float) @ axes.T
    lo = np.percentile(points, 100.0 * args.box_trim, axis=0)
    hi = np.percentile(points, 100.0 * (1.0 - args.box_trim), axis=0)
    lo[0] = min(lo[0], cameras[:, 0].min())
    hi[0] = max(hi[0], cameras[:, 0].max())
    lo[2] = min(lo[2], cameras[:, 2].min())
    hi[2] = max(hi[2], cameras[:, 2].max())
    print(
        f"box units x [{lo[0]:.2f},{hi[0]:.2f}] y [{lo[1]:.2f},{hi[1]:.2f}] "
        f"z [{lo[2]:.2f},{hi[2]:.2f}]; camera y median {np.median(cameras[:, 1]):.3f}"
    )

    frames = []
    for camera in evidence["cameras"]:
        if camera["split"] != "fit":
            continue
        path = args.frames / camera["name"]
        if not path.exists():
            continue
        image = Image.open(path).convert("RGB")
        if image.size != (width, height):
            image = image.resize((width, height))
        luma = np.asarray(image, float) @ LUMA
        frames.append((
            rotation(np.array(camera["quaternion"], float)),
            axes @ np.array(camera["center"], float),
            luma,
        ))
    if not frames:
        raise SystemExit("no readable fit frame")

    xs = np.linspace(lo[0], hi[0], 24)
    zs = np.linspace(lo[2], hi[2], 24)
    perimeter = []
    for x in xs:
        perimeter += [[x, 0.0, lo[2]], [x, 0.0, hi[2]]]
    for z in zs:
        perimeter += [[lo[0], 0.0, z], [hi[0], 0.0, z]]
    perimeter = np.array(perimeter)

    def score(floor_y: float) -> tuple[float, int]:
        total = 0.0
        count = 0
        for camera_rotation, centre, luma in frames:
            world = perimeter + np.array([0.0, floor_y, 0.0])
            delta = world - centre
            direction = np.einsum("ij,kj->ki", camera_rotation, delta @ axes)
            depth = direction[:, 2]
            keep = depth > 0.05
            if not keep.any():
                continue
            u = cx + fx * direction[keep, 0] / depth[keep]
            v = cy + fy * direction[keep, 1] / depth[keep]
            inside = (u >= 2) & (u < width - 2) & (v >= 2) & (v < height - 2)
            for x, y in zip(u[inside].astype(int), v[inside].astype(int)):
                total += float(luma[y + 2, x] - luma[y - 2, x])
                count += 1
        return total / max(count, 1), count

    camera_median = float(np.median(cameras[:, 1]))
    low = camera_median - args.reach
    high = camera_median + args.reach
    best: tuple[float, float, int] | None = None
    for floor_y in np.arange(low, high + 1.0e-9, args.step):
        value, count = score(float(floor_y))
        if best is None or value > best[1]:
            best = (float(floor_y), value, count)
    assert best is not None
    floor_y, value, count = best
    # The floor is the support *below* the observers along the given up. A
    # flipped up mirrors the aligned y, so the distance is the absolute value and
    # the scale is invariant to the up convention.
    eye = abs(camera_median - floor_y)
    print(
        f"photometric floor y {floor_y:.3f} (score {value:.2f} over {count} samples); "
        f"eye height {eye:.3f} units -> scale {1.6 / eye:.3f} m/unit"
    )
    for probe in np.linspace(low, high, 6):
        v, _ = score(float(probe))
        print(f"  floor y {probe:+.2f}: score {v:+.2f}")


if __name__ == "__main__":
    main()
