#!/usr/bin/env python3
"""Phase E3g: dense support-splat field with measured full-resolution normals
and visibility/occlusion controls."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
GRID_W, GRID_H = 32, 18
WORLDS = {
    "q2_clean3": Path("/mnt/storage/opencode/e3c_rebuild/q2_clean3/work"),
    "wolf30_501": Path("/mnt/storage/opencode/wolf30_501/work"),
    "doom2_238": Path("/mnt/storage/opencode/doom2_238/work"),
    "pacman_30": Path("/mnt/storage/opencode/e3c_rebuild/pacman_30/work"),
}


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def rot(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ], dtype=np.float64)


def unproject_pixel(rotation, center, fx, fy, cx, cy, sx, sy, z):
    pc = np.array([(sx - cx) / fx * z, (sy - cy) / fy * z, z])
    return center + rotation.T @ pc


def fullres_normal(rotation, center, fx, fy, cx, cy, depth, sx, sy, z):
    h, w = depth.shape
    x0, x1 = max(0, sx - 1), min(w - 1, sx + 1)
    y0, y1 = max(0, sy - 1), min(h - 1, sy + 1)
    if x0 == sx or x1 == sx or y0 == sy or y1 == sy:
        return None
    values = [
        depth[sy, x1], depth[sy, x0], depth[y1, sx], depth[y0, sx],
    ]
    if any(not np.isfinite(v) or v <= 0.05 for v in values):
        return None
    p1 = unproject_pixel(rotation, center, fx, fy, cx, cy, x1, sy, values[0])
    p0 = unproject_pixel(rotation, center, fx, fy, cx, cy, x0, sy, values[1])
    p3 = unproject_pixel(rotation, center, fx, fy, cx, cy, sx, y1, values[2])
    p2 = unproject_pixel(rotation, center, fx, fy, cx, cy, sx, y0, values[3])
    n = np.cross(p1 - p0, p3 - p2)
    length = np.linalg.norm(n)
    if length <= 1.0e-9:
        return None
    return n / length


def view_sample(evidence, camera, depth):
    h, w = depth.shape
    intr = evidence["intrinsics"]
    fx, fy, cx, cy = float(intr["fx"]), float(intr["fy"]), float(intr["cx"]), float(intr["cy"])
    rotation = rot(camera["quaternion"])
    center = np.asarray(camera["center"], dtype=np.float64)
    points, normals = [], []
    grid_depth = np.full((GRID_H, GRID_W), np.nan)
    directions, observed, obs_normals = [], [], []
    for gy in range(GRID_H):
        sy = min(h - 1, int((gy + 0.5) * h / GRID_H))
        for gx in range(GRID_W):
            sx = min(w - 1, int((gx + 0.5) * w / GRID_W))
            z = float(depth[sy, sx])
            cam_dir = np.array([(sx - cx) / fx, (sy - cy) / fy, 1.0])
            directions.append((rotation.T @ cam_dir).tolist())
            if not np.isfinite(z) or z <= 0.05:
                observed.append(0.0)
                obs_normals.append([0.0, 0.0, 1.0])
                continue
            grid_depth[gy, gx] = z
            observed.append(z)
            p = unproject_pixel(rotation, center, fx, fy, cx, cy, sx, sy, z)
            n = fullres_normal(rotation, center, fx, fy, cx, cy, depth, sx, sy, z)
            if n is None:
                n = np.array([0.0, 0.0, 1.0])
            obs_normals.append(n.tolist())
            points.append(p.tolist())
            normals.append(n.tolist())
    return points, normals, grid_depth, directions, observed, obs_normals


def median_spacing(points):
    stride = max(1, len(points) // 256)
    sample = points[::stride][:256]
    ds = []
    for start in range(0, len(sample), 32):
        chunk = sample[start : start + 32]
        d2 = ((chunk[:, None, :] - points[None, :, :]) ** 2).sum(axis=2)
        d2 = np.where(d2 < 1.0e-18, 1.0e18, d2)
        ds.extend(np.sqrt(d2.min(axis=1)).tolist())
    return float(np.median(ds))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/support_field_visibility_probe.json"),
    )
    args = parser.parse_args()
    worlds = []
    # Synthetic two-plane support control.
    fit, norms = [], []
    for y in range(-4, 5):
        for x in range(-4, 5):
            fit.append([x * 0.2, y * 0.2, 2.0])
            norms.append([0.0, 0.0, 1.0])
    for y in range(-3, 4):
        for z in range(-3, 4):
            fit.append([5.0, y * 0.2, 2.0 + z * 0.2])
            norms.append([1.0, 0.0, 0.0])
    worlds.append({
        "name": "control/splat",
        "fit_points": fit,
        "fit_normals": norms,
        "splat_radius": 0.25,
        "views": [{
            "name": "view",
            "ray_origin": [0.0, 0.0, 0.0],
            "directions": [[0.0, 0.0, 1.0]] * 4,
            "observed_depths": [2.0] * 4,
            "baseline_depths": [3.0] * 4,
            "observed_normals": [[0.0, 0.0, 1.0]] * 4,
            "grid": [2, 2],
        }],
    })
    metadata = {}
    for world, work in WORLDS.items():
        if not (work / "evidence.json").exists():
            metadata[world] = {"available": False}
            continue
        evidence = json.loads((work / "evidence.json").read_text())
        fit_cams = [c for c in evidence["cameras"] if c["split"] == "fit"]
        hold_cams = [c for c in evidence["cameras"] if c["split"] == "holdout"]
        depth_dir = work / "dp2_depth"
        fit_points, fit_normals, fit_depths = [], [], {}
        for cam in fit_cams:
            path = depth_dir / f"{Path(cam['name']).stem}.npy"
            if not path.exists():
                continue
            raw = np.load(path).astype(np.float64)
            pts, nrm, grid, _, _, _ = view_sample(evidence, cam, raw)
            fit_points.extend(pts)
            fit_normals.extend(nrm)
            fit_depths[cam["name"]] = grid
        fit_centers = np.asarray([c["center"] for c in fit_cams], dtype=np.float64)
        if not fit_points:
            metadata[world] = {"available": False}
            continue
        spacing = median_spacing(np.asarray(fit_points))
        views = []
        for cam in hold_cams:
            path = depth_dir / f"{Path(cam['name']).stem}.npy"
            if not path.exists():
                continue
            raw = np.load(path).astype(np.float64)
            _, _, grid, directions, observed, normals = view_sample(evidence, cam, raw)
            center = np.asarray(cam["center"], dtype=np.float64)
            nearest = int(np.argmin(((fit_centers - center) ** 2).sum(axis=1)))
            base = fit_depths.get(fit_cams[nearest]["name"])
            if base is None:
                base = np.full((GRID_H, GRID_W), 2.0)
            baseline = [
                float(v) if np.isfinite(v) and v > 0.05 else 2.0
                for v in base.reshape(-1)
            ]
            views.append({
                "name": Path(cam["name"]).stem,
                "ray_origin": cam["center"],
                "directions": directions,
                "observed_depths": observed,
                "baseline_depths": baseline,
                "observed_normals": normals,
                "grid": [GRID_W, GRID_H],
            })
        worlds.append({
            "name": f"world/{world}",
            "fit_points": fit_points,
            "fit_normals": fit_normals,
            "splat_radius": max(1.0e-9, spacing),
            "views": views,
        })
        metadata[world] = {
            "available": True,
            "fit_points": len(fit_points),
            "spacing": spacing,
            "views": len(views),
        }
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "support_field_visibility_input.json"
    input_path.write_text(json.dumps({"worlds": worlds}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="field_visibility_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "support_splat_raycast_probe", "--",
                str(input_path), str(report_path),
            ],
            cwd=ROOT, capture_output=True, text=True, timeout=1800,
        )
        if proc.returncode != 0:
            print(proc.stdout[-2000:], file=sys.stderr)
            print(proc.stderr[-2000:], file=sys.stderr)
            return 1
        raw = json.loads(report_path.read_text())
    rows = raw["rows"]
    control = next(r["evaluation"] for r in rows if r["name"].startswith("control/"))
    controls = {"occlusion": {"pass": bool(
        control["candidate_depth_mae"] < 1.0e-6
        and control["improved_persistence"] and control["improved_shuffled"]
        and control["improved_normal"]
    ), **control}}
    controls_pass = all(r["pass"] for r in controls.values())
    agg = {}
    for row in rows:
        if not row["name"].startswith("world/"):
            continue
        world = row["name"].split("/")[1]
        ev = row["evaluation"]
        a = agg.setdefault(world, {"views": 0, "rays": 0, "hits": 0, "cand_sq": 0.0,
                                   "pers_sq": 0.0, "shuf_sq": 0.0, "norm": 0.0,
                                   "shuf_norm": 0.0, "edge": 0.0, "base_edge": 0.0,
                                   "impP": 0, "impS": 0, "impN": 0, "impE": 0})
        hits, rays = ev["hits"], ev["rays"]
        a["views"] += 1; a["rays"] += rays; a["hits"] += hits
        a["cand_sq"] += ev["candidate_depth_mae"] ** 2 * hits
        a["pers_sq"] += ev["persistence_depth_mae"] ** 2 * hits
        a["shuf_sq"] += ev["shuffled_normal_depth_mae"] ** 2 * rays
        a["norm"] += ev["normal_agreement"] * hits
        a["shuf_norm"] += ev["shuffled_normal_agreement"] * rays
        a["edge"] += ev["edge_iou"] * hits
        a["base_edge"] += ev["persistence_edge_iou"] * hits
        a["impP"] += int(ev["improved_persistence"]); a["impS"] += int(ev["improved_shuffled"])
        a["impN"] += int(ev["improved_normal"]); a["impE"] += int(ev["improved_edges"])
    summary = {}
    for world, a in agg.items():
        hits, rays = max(a["hits"], 1), max(a["rays"], 1)
        summary[world] = {
            "views": a["views"], "hits": a["hits"], "rays": a["rays"],
            "coverage": round(a["hits"] / rays, 4),
            "candidate_depth_mae": round(float(np.sqrt(a["cand_sq"] / hits)), 5),
            "persistence_depth_mae": round(float(np.sqrt(a["pers_sq"] / hits)), 5),
            "shuffled_normal_depth_mae": round(float(np.sqrt(a["shuf_sq"] / rays)), 5),
            "normal_agreement": round(a["norm"] / hits, 4),
            "shuffled_normal_agreement": round(a["shuf_norm"] / rays, 4),
            "edge_iou": round(a["edge"] / hits, 4),
            "persistence_edge_iou": round(a["base_edge"] / hits, 4),
            "improved_persistence_views": a["impP"], "improved_shuffled_views": a["impS"],
            "improved_normal_views": a["impN"], "improved_edges_views": a["impE"],
        }
    report = {
        "schema": "rheo-support-field-visibility-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata, "controls": controls, "controls_pass": controls_pass,
        "summary": summary, "rows": rows,
    }
    report["digest"] = canonical_digest(report)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({"controls_pass": controls_pass, "digest": report["digest"], "summary": summary}, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
