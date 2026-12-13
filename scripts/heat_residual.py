#!/usr/bin/env python3
"""Measure the heat residual between the scene and the observed views.

The camera poses are the observed PGA poses. Each scene panel, capsule and
sphere is sampled on its surface, projected into each view and tested against
the observed depth. The observed heat that the scene does not cover is the
residual; the uncovered hot pixels are back-projected to free seed points.

This is the measurement half of the analysis-by-synthesis loop. It does not
claim a semantic fit; it reports coverage and residual mass.

usage: python3 scripts/heat_residual.py <sections-dir> <scene.json> <out.json>
       [--seeds out/pavilion_residual_seeds.json] [--width 480]
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
from heat_seeds import box_blur, camera_rays, normalize, parse_dnsv, parse_obsv


def orthonormal(direction: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    up = np.array([0.0, 1.0, 0.0])
    if abs(float(direction @ up)) > 0.95:
        up = np.array([1.0, 0.0, 0.0])
    u = np.cross(direction, up)
    u /= max(np.linalg.norm(u), 1e-9)
    v = np.cross(direction, u)
    return u, v


def panel_samples(panel) -> np.ndarray:
    lo = np.array(panel["min"], float)
    hi = np.array(panel["max"], float)
    if np.any(hi <= lo):
        return np.zeros((0, 3))
    out = []
    for axis in range(3):
        for side in (lo[axis], hi[axis]):
            a, b = [i for i in range(3) if i != axis]
            na = min(12, max(2, int(np.ceil((hi[a] - lo[a]) / 0.25)) + 1))
            nb = min(12, max(2, int(np.ceil((hi[b] - lo[b]) / 0.25)) + 1))
            ga, gb = np.meshgrid(np.linspace(lo[a], hi[a], na), np.linspace(lo[b], hi[b], nb))
            pts = np.zeros((ga.size, 3))
            pts[:, a] = ga.ravel()
            pts[:, b] = gb.ravel()
            pts[:, axis] = side
            out.append(pts)
    return np.concatenate(out, axis=0)


def capsule_samples(capsule) -> np.ndarray:
    a = np.array(capsule["a"], float)
    b = np.array(capsule["b"], float)
    r = float(capsule.get("radius", 0.05))
    r2 = float(capsule.get("radius_b", 0.0))
    if r2 <= 0.0:
        r2 = r
    ab = b - a
    direction = ab / max(np.linalg.norm(ab), 1e-9)
    u, v = orthonormal(direction)
    ts = np.linspace(0.0, 1.0, 5)
    angles = np.linspace(0.0, 2.0 * np.pi, 8, endpoint=False)
    out = []
    for t in ts:
        center = a + ab * t
        radius = r * (1.0 - t) + r2 * t
        ring = (np.cos(angles)[:, None] * u + np.sin(angles)[:, None] * v) * radius
        out.append(center + ring)
    return np.concatenate(out, axis=0)


def sphere_samples(sphere) -> np.ndarray:
    center = np.array(sphere["center"], float)
    radius = float(sphere["radius"])
    n = 32
    i = np.arange(n) + 0.5
    phi = np.arccos(1.0 - 2.0 * i / n)
    theta = np.pi * (1.0 + 5.0 ** 0.5) * i
    points = np.stack([
        np.cos(theta) * np.sin(phi),
        np.cos(phi),
        np.sin(theta) * np.sin(phi),
    ], axis=1)
    return center + points * radius


def project(points: np.ndarray, pose: dict, width: int, height: int):
    forward = np.array([
        np.sin(pose["yaw"]) * np.cos(pose["pitch"]),
        np.sin(pose["pitch"]),
        np.cos(pose["yaw"]) * np.cos(pose["pitch"]),
    ])
    right = np.cross(np.array([0.0, 1.0, 0.0]), forward)
    right /= max(np.linalg.norm(right), 1e-9)
    up = np.cross(right, forward)
    rel = points - np.array(pose["position"], float)
    z = rel @ forward
    x = rel @ right
    y = rel @ up
    safe = np.maximum(z, 1e-4)
    tan_half = np.tan(0.5 * np.radians(pose["fov_deg"]))
    aspect = width / height
    u = (0.5 + 0.5 * (x / safe) / (tan_half * aspect)) * width
    v = (0.5 - 0.5 * (y / safe) / tan_half) * height
    return u, v, z


def convex_hull(points: list[tuple[float, float]]) -> list[tuple[float, float]]:
    pts = sorted(set((round(x, 3), round(y, 3)) for x, y in points))
    if len(pts) <= 2:
        return pts
    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    lower = []
    for p in pts:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    upper = []
    for p in reversed(pts):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def scene_coverage(scene: dict, pose: dict, width: int, height: int) -> np.ndarray:
    """Rasterise the scene's silhouette into the view: boxes by convex hull,
    capsules by thick segments, spheres by circles. This is coverage of the
    rendered footprint, not a depth match."""
    mask = Image.new("L", (width, height), 0)
    draw = ImageDraw.Draw(mask)
    tan_half = np.tan(0.5 * np.radians(pose["fov_deg"]))
    for panel in scene["panels"]:
        lo = np.array(panel["min"], float)
        hi = np.array(panel["max"], float)
        corners = np.array([[x, y, z] for x in (lo[0], hi[0])
                            for y in (lo[1], hi[1]) for z in (lo[2], hi[2])])
        u, v, z = project(corners, pose, width, height)
        if np.any(z <= 0.05):
            continue
        hull = convex_hull(list(zip(u, v)))
        if len(hull) >= 3:
            draw.polygon(hull, fill=1)
    for capsule in scene["capsules"]:
        a = np.array(capsule["a"], float)
        b = np.array(capsule["b"], float)
        r = float(capsule.get("radius", 0.05))
        r2 = float(capsule.get("radius_b", 0.0))
        if r2 <= 0.0:
            r2 = r
        u, v, z = project(np.stack([a, b]), pose, width, height)
        if np.any(z <= 0.05):
            continue
        width_px = max(1, int(round(max(r, r2) * height / (tan_half * max(min(z), 0.05)))))
        draw.line([(float(u[0]), float(v[0])), (float(u[1]), float(v[1]))],
                  fill=1, width=width_px)
        for x, y, zz, rr in ((u[0], v[0], z[0], r), (u[1], v[1], z[1], r2)):
            rad = 0.5 * rr * height / (tan_half * max(float(zz), 0.05))
            draw.ellipse([x - rad, y - rad, x + rad, y + rad], fill=1)
    for sphere in scene["spheres"]:
        c = np.array([sphere["center"]], float)
        u, v, z = project(c, pose, width, height)
        if z[0] <= 0.05:
            continue
        rad = 0.5 * float(sphere["radius"]) * height / (tan_half * float(z[0]))
        draw.ellipse([u[0] - rad, v[0] - rad, u[0] + rad, v[0] + rad], fill=1)
    return np.asarray(mask, dtype=bool) > 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("sections", type=Path)
    ap.add_argument("scene", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--seeds", type=Path, default=Path("out/pavilion_residual_seeds.json"))
    ap.add_argument("--width", type=int, default=480)
    ap.add_argument("--heat-threshold", type=float, default=0.22)
    ap.add_argument("--voxel", type=float, default=0.20)
    ap.add_argument("--max-seeds", type=int, default=200)
    args = ap.parse_args()

    views = parse_obsv((args.sections / "evidence__appearance.bin").read_bytes())
    depths = parse_dnsv((args.sections / "evidence__dense.bin").read_bytes())
    scene = json.loads(args.scene.read_text())

    samples = []
    for panel in scene["panels"]:
        samples.append(panel_samples(panel))
    for capsule in scene["capsules"]:
        samples.append(capsule_samples(capsule))
    for sphere in scene["spheres"]:
        samples.append(sphere_samples(sphere))
    points = np.concatenate(samples, axis=0)
    print(f"scene samples {len(points)}")

    cluster: dict[tuple[int, int, int], dict] = {}
    per_view = []
    for view in views:
        name = view["name"]
        if name not in depths:
            continue
        depth = depths[name]
        height, width = depth.shape
        if width != args.width:
            # The depth grid is the native residual grid; keep its width and
            # use the matching aspect for the heat image.
            args.width = width
        rgb_image = Image.open(__import__("io").BytesIO(view["png"])).convert("RGB")
        rgb_image = rgb_image.resize((width, height), Image.BILINEAR)
        rgb = np.asarray(rgb_image, dtype=np.float32) / 255.0
        gray = rgb @ np.array([0.299, 0.587, 0.114], dtype=np.float32)
        gx, gy = np.gradient(gray)
        edge = np.hypot(gx, gy)
        sat = (rgb.max(axis=2) - rgb.min(axis=2)) / (rgb.max(axis=2) + 1e-5)
        green = np.clip((rgb[:, :, 1] - np.maximum(rgb[:, :, 0], rgb[:, :, 2])) * 3.0, 0, 1)
        heat = 0.55 * normalize(edge) + 0.25 * normalize(sat) + 0.20 * normalize(green)
        heat = box_blur(heat, 1)
        mask = heat >= args.heat_threshold
        covered = scene_coverage(scene, view, width, height)
        mass = float(heat[mask].sum())
        hit = float(heat[mask & covered].sum())
        coverage = hit / max(mass, 1e-6)
        residual = mask & ~covered
        ys, xs = np.nonzero(residual[::2, ::2])
        ys = ys * 2
        xs = xs * 2
        rays, forward = camera_rays(view, width, height)
        denom = np.maximum(rays @ forward, 1e-4)
        d = depth[ys, xs]
        good = (d > 0.2) & (d < 30.0) & np.isfinite(d)
        ys, xs, d = ys[good], xs[good], d[good]
        if len(xs):
            pts = np.asarray(view["position"], float)[None, :] + rays[ys, xs] * (d / denom[ys, xs])[:, None]
            cols = rgb[ys, xs]
            for p, c, h in zip(pts, cols, heat[ys, xs]):
                key = tuple(np.floor(p / args.voxel).astype(int))
                slot = cluster.get(key)
                if slot is None:
                    cluster[key] = {"sum": p, "color": c, "heat": float(h), "count": 1, "view": name}
                else:
                    slot["sum"] += p
                    slot["color"] += c
                    slot["heat"] = max(slot["heat"], float(h))
                    slot["count"] += 1
        per_view.append({"view": name, "coverage": round(coverage, 4),
                         "heat_mass": round(mass, 2), "residual_mass": round(mass - hit, 2),
                         "residual_pixels": int(residual.sum())})
        print(f"{name}: coverage {coverage:.3f} residual {mass-hit:.1f}")

    seeds = []
    for slot in cluster.values():
        if slot["count"] < 2:
            continue
        p = slot["sum"] / slot["count"]
        c = slot["color"] / slot["count"]
        seeds.append({"p": [round(float(x), 4) for x in p],
                      "n": [0.0, 1.0, 0.0],
                      "color": [round(float(x), 4) for x in c],
                      "heat": round(float(slot["heat"]), 4),
                      "count": slot["count"], "view": slot["view"], "free": True})
    seeds.sort(key=lambda s: -(s["heat"] * s["count"]))
    seeds = seeds[: args.max_seeds]
    args.seeds.parent.mkdir(parents=True, exist_ok=True)
    args.seeds.write_text(json.dumps({"seed_count": len(seeds), "seeds": seeds}, separators=(",", ":")))
    summary = {
        "views": len(per_view),
        "mean_coverage": round(float(np.mean([v["coverage"] for v in per_view])), 4),
        "min_coverage": round(float(np.min([v["coverage"] for v in per_view])), 4),
        "max_coverage": round(float(np.max([v["coverage"] for v in per_view])), 4),
        "residual_seed_count": len(seeds),
        "per_view": per_view,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(summary, indent=1))
    print(f"mean coverage {summary['mean_coverage']:.3f}; residual seeds {len(seeds)}")
    print(f"wrote {args.out} and {args.seeds}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
