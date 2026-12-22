#!/usr/bin/env python3
"""Phase E3d: consume E3c packed support-plane charts as held-out geometry.

Reads support_plane_charts from sandbox HSEED4 seeds and ray casts held-out
view rays (32x18) against the nearest positive plane hit. Scores held-out
depth MAE, plane-normal agreement and depth-edge IoU against nearest-fit-view
persistence depths and a shuffled-normal plane control.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
GRID_W, GRID_H = 32, 18
WORLDS = {
    "q2_clean3": {
        "work": Path("/mnt/storage/opencode/e3c_rebuild/q2_clean3/work"),
        "seed": Path("/mnt/storage/opencode/e3c_rebuild/q2_clean3/work/holomovement_seed.hseed4"),
    },
    "pacman_30": {
        "work": Path("/mnt/storage/opencode/e3c_rebuild/pacman_30/work"),
        "seed": Path("/mnt/storage/opencode/e3c_rebuild/pacman_30/work/holomovement_seed.hseed4"),
    },
}


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def quat_rotation(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ], dtype=np.float64)


def load_chart(seed_path: Path) -> dict:
    data = seed_path.read_bytes()
    length = struct.unpack_from("<I", data, 8)[0]
    payload = json.loads(data[12 : 12 + length])
    charts = payload.get("support_plane_charts", [])
    if not charts:
        raise RuntimeError(f"{seed_path}: no support_plane_charts")
    return charts[0]


def sample_grid(depth: np.ndarray) -> np.ndarray:
    h, w = depth.shape
    out = np.zeros((GRID_H, GRID_W), dtype=np.float64)
    for gy in range(GRID_H):
        sy = min(h - 1, int((gy + 0.5) * h / GRID_H))
        for gx in range(GRID_W):
            sx = min(w - 1, int((gx + 0.5) * w / GRID_W))
            out[gy, gx] = float(depth[sy, sx])
    return out


def view_rays(evidence: dict, camera: dict, depth_grid: np.ndarray):
    intr = evidence["intrinsics"]
    fx, fy, cx, cy = float(intr["fx"]), float(intr["fy"]), float(intr["cx"]), float(intr["cy"])
    h, w = np.load(WORLDS_CURRENT["depth"]).shape if False else (0, 0)
    # Use full-resolution intrinsics with sampled pixel centers.
    depth_shape = WORLDS_CURRENT["depth_shape"]
    h, w = depth_shape
    rotation = quat_rotation(camera["quaternion"])
    directions = []
    observed = []
    normals = []
    world_grid = np.full((GRID_H, GRID_W, 3), np.nan)
    center = np.asarray(camera["center"], dtype=np.float64)
    for gy in range(GRID_H):
        sy = min(h - 1, int((gy + 0.5) * h / GRID_H))
        for gx in range(GRID_W):
            sx = min(w - 1, int((gx + 0.5) * w / GRID_W))
            z = float(depth_grid[gy, gx])
            cam_dir = np.array([(sx - cx) / fx, (sy - cy) / fy, 1.0])
            directions.append((rotation.T @ cam_dir).tolist())
            if not np.isfinite(z) or z <= 0.05:
                observed.append(0.0)
                normals.append([0.0, 0.0, 1.0])
                continue
            observed.append(z)
            cam_pt = np.array([(sx - cx) / fx * z, (sy - cy) / fy * z, z])
            world = center + rotation.T @ cam_pt
            world_grid[gy, gx] = world
            normals.append([0.0, 0.0, 1.0])
    # Depth-gradient normals from sampled world grid.
    for gy in range(GRID_H):
        for gx in range(GRID_W):
            if not np.all(np.isfinite(world_grid[gy, gx])):
                continue
            x0 = max(0, gx - 1)
            x1 = min(GRID_W - 1, gx + 1)
            y0 = max(0, gy - 1)
            y1 = min(GRID_H - 1, gy + 1)
            if x0 == gx or x1 == gx or y0 == gy or y1 == gy:
                continue
            dx = world_grid[gy, x1] - world_grid[gy, x0]
            dy = world_grid[y1, gx] - world_grid[y0, gx]
            n = np.cross(dx, dy)
            length = np.linalg.norm(n)
            if length > 1.0e-9:
                normals[gy * GRID_W + gx] = (n / length).tolist()
    return directions, observed, normals


def main() -> int:
    global WORLDS_CURRENT
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/support_plane_raycast_probe.json"),
    )
    args = parser.parse_args()
    cases = []
    # Synthetic exact raycast control with two planes and shuffled-normal control.
    synthetic_chart = {
        "rank": 3, "fit_views": 1, "tolerance": 0.01, "assigned_fit_fraction": 1.0,
        "planes": [
            {"origin": [0.0, 0.0, 2.0], "normal": [0.0, 0.0, 1.0], "offset": 2.0, "inliers": 20},
            {"origin": [5.0, 0.0, 0.0], "normal": [1.0, 0.0, 0.0], "offset": 5.0, "inliers": 20},
        ],
    }
    cases.append({
        "name": "control/plane_raycast",
        "chart": synthetic_chart,
        "ray_origin": [0.0, 0.0, 0.0],
        "directions": [[0.0, 0.0, 1.0]] * 4,
        "observed_depths": [2.0] * 4,
        "baseline_depths": [3.0] * 4,
        "observed_normals": [[0.0, 0.0, 1.0]] * 4,
        "grid": [2, 2],
    })
    metadata = {}
    for world, config in WORLDS.items():
        work = config["work"]
        if not config["seed"].exists() or not (work / "evidence.json").exists():
            metadata[world] = {"available": False}
            continue
        chart = load_chart(config["seed"])
        evidence = json.loads((work / "evidence.json").read_text())
        fit = [c for c in evidence["cameras"] if c["split"] == "fit"]
        holdout = [c for c in evidence["cameras"] if c["split"] == "holdout"]
        fit_centers = np.asarray([c["center"] for c in fit], dtype=np.float64)
        depth_dir = work / "dp2_depth"
        fit_depths = {}
        for cam in fit:
            path = depth_dir / f"{Path(cam['name']).stem}.npy"
            if path.exists():
                fit_depths[cam["name"]] = sample_grid(np.load(path).astype(np.float64))
        metadata[world] = {
            "available": True,
            "chart_planes": len(chart["planes"]),
            "fit_views": len(fit),
            "holdout_views": len(holdout),
            "views": [],
        }
        for cam in holdout:
            path = depth_dir / f"{Path(cam['name']).stem}.npy"
            if not path.exists():
                continue
            raw = np.load(path).astype(np.float64)
            grid = sample_grid(raw)
            WORLDS_CURRENT = {"depth": path, "depth_shape": raw.shape}
            directions, observed, normals = view_rays(evidence, cam, grid)
            # Baseline: depth from nearest fit camera center at same grid.
            center = np.asarray(cam["center"], dtype=np.float64)
            nearest_index = int(np.argmin(((fit_centers - center) ** 2).sum(axis=1)))
            nearest_name = fit[nearest_index]["name"]
            base_grid = fit_depths.get(nearest_name)
            if base_grid is None:
                base_grid = np.full((GRID_H, GRID_W), 2.0)
            baseline = [float(max(v, 0.1)) if np.isfinite(v) and v > 0.05 else 2.0
                        for v in base_grid.reshape(-1)]
            case = {
                "name": f"world/{world}/holdout_{Path(cam['name']).stem}",
                "chart": chart,
                "ray_origin": cam["center"],
                "directions": directions,
                "observed_depths": observed,
                "baseline_depths": baseline,
                "observed_normals": normals,
                "grid": [GRID_W, GRID_H],
            }
            cases.append(case)
            metadata[world]["views"].append(Path(cam["name"]).stem)
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "support_plane_raycast_input.json"
    input_path.write_text(json.dumps({"cases": cases}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="support_raycast_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "support_plane_raycast_probe", "--",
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
    control = next(row["evaluation"] for row in rows if row["name"] == "control/plane_raycast")
    controls = {
        "plane_raycast": {
            "pass": bool(
                control["candidate_depth_mae"] < 1.0e-6
                and control["improved_persistence"]
                and control["improved_shuffled"]
                and control["improved_normal"]
            ),
            **control,
        }
    }
    controls_pass = all(row["pass"] for row in controls.values())
    agg = {}
    for row in rows:
        if not row["name"].startswith("world/"):
            continue
        world = row["name"].split("/")[1]
        ev = row["evaluation"]
        a = agg.setdefault(world, {
            "views": 0, "rays": 0, "hits": 0,
            "candidate_sq": 0.0, "persistence_sq": 0.0, "shuffled_sq": 0.0,
            "normal_sum": 0.0, "shuffled_normal_sum": 0.0,
            "edge_numerator": 0.0, "baseline_edge_numerator": 0.0,
            "improved_persistence_views": 0, "improved_shuffled_views": 0,
            "improved_normal_views": 0, "improved_edges_views": 0,
        })
        hits = ev["hits"]
        rays = ev["rays"]
        a["views"] += 1
        a["rays"] += rays
        a["hits"] += hits
        a["candidate_sq"] += ev["candidate_depth_mae"] ** 2 * hits
        a["persistence_sq"] += ev["persistence_depth_mae"] ** 2 * hits
        a["shuffled_sq"] += ev["shuffled_plane_depth_mae"] ** 2 * rays
        a["normal_sum"] += ev["normal_agreement"] * hits
        a["shuffled_normal_sum"] += ev["shuffled_normal_agreement"] * rays
        a["edge_numerator"] += ev["edge_iou"] * hits
        a["baseline_edge_numerator"] += ev["persistence_edge_iou"] * hits
        a["improved_persistence_views"] += int(ev["improved_persistence"])
        a["improved_shuffled_views"] += int(ev["improved_shuffled"])
        a["improved_normal_views"] += int(ev["improved_normal"])
        a["improved_edges_views"] += int(ev["improved_edges"])
    summary = {}
    for world, a in agg.items():
        hits = max(a["hits"], 1)
        rays = max(a["rays"], 1)
        summary[world] = {
            "views": a["views"],
            "hits": a["hits"],
            "rays": a["rays"],
            "coverage": round(a["hits"] / rays, 4),
            "candidate_depth_mae": round(float(np.sqrt(a["candidate_sq"] / hits)), 5),
            "persistence_depth_mae": round(float(np.sqrt(a["persistence_sq"] / hits)), 5),
            "shuffled_plane_depth_mae": round(float(np.sqrt(a["shuffled_sq"] / rays)), 5),
            "normal_agreement": round(a["normal_sum"] / hits, 4),
            "shuffled_normal_agreement": round(a["shuffled_normal_sum"] / rays, 4),
            "edge_iou": round(a["edge_numerator"] / hits, 4),
            "persistence_edge_iou": round(a["baseline_edge_numerator"] / hits, 4),
            "improved_persistence_views": a["improved_persistence_views"],
            "improved_shuffled_views": a["improved_shuffled_views"],
            "improved_normal_views": a["improved_normal_views"],
            "improved_edges_views": a["improved_edges_views"],
        }
    report = {
        "schema": "rheo-support-plane-raycast-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata,
        "controls": controls,
        "controls_pass": controls_pass,
        "summary": summary,
        "rows": rows,
    }
    report["digest"] = canonical_digest(report)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "controls_pass": controls_pass,
        "digest": report["digest"],
        "summary": summary,
    }, indent=2))
    return 0 if controls_pass else 1


WORLDS_CURRENT = {}

if __name__ == "__main__":
    raise SystemExit(main())
