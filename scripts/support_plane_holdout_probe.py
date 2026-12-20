#!/usr/bin/env python3
"""Phase E3b: contact-conditioned support-plane region transfer.

Extracts deterministic support-plane regions from observed fit-view world point
clouds (32x18 grid) and associates held-out view points by the plane assigned to
their nearest observed fit point. Tolerance is a fixed multiple of the median
nearest-neighbour fit-point spacing (0.5 primary, 1.0 sensitivity). Controls:
synthetic tilted two-plane exact, axis-aligned plane not promoted against the
best-axis control, persisted nearest fit point, best world-axis plane and a
deterministically shuffled region normal.
"""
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
TOLERANCE_RATIOS = (0.5, 1.0)
MAX_PLANES = 32
MIN_INLIERS = 40
ITERATIONS = 96
SAMPLE_CAP = 4000

WORLDS = {
    "q2_rtx": Path("/mnt/storage/opencode/q2_rtx/gen_1280c_fixed_work"),
    "wolf30_501": Path("/mnt/storage/opencode/wolf30_501/work"),
    "doom2_238": Path("/mnt/storage/opencode/doom2_238/work"),
    "raptor_124": Path("/mnt/storage/opencode/raptor_124/work"),
}


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def quat_rotation(q: list[float]) -> np.ndarray:
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ], dtype=np.float64)


def view_points(evidence: dict, camera: dict, depth: np.ndarray) -> list[list[float]]:
    h, w = depth.shape
    intr = evidence["intrinsics"]
    fx, fy = float(intr["fx"]), float(intr["fy"])
    cx, cy = float(intr["cx"]), float(intr["cy"])
    rotation = quat_rotation(camera["quaternion"])
    center = np.asarray(camera["center"], dtype=np.float64)
    points: list[list[float]] = []
    for gy in range(GRID_H):
        sy = min(h - 1, int((gy + 0.5) * h / GRID_H))
        for gx in range(GRID_W):
            sx = min(w - 1, int((gx + 0.5) * w / GRID_W))
            z = float(depth[sy, sx])
            if not np.isfinite(z) or z <= 0.05:
                continue
            camera_point = np.array([(sx - cx) / fx * z, (sy - cy) / fy * z, z])
            world = center + rotation.T @ camera_point
            if np.all(np.isfinite(world)):
                points.append([float(world[0]), float(world[1]), float(world[2])])
    return points


def median_nearest_neighbor(points: np.ndarray) -> float:
    stride = max(1, len(points) // 256)
    sample = points[::stride][:256]
    distances = []
    for start in range(0, len(sample), 32):
        chunk = sample[start : start + 32]
        d2 = ((chunk[:, None, :] - points[None, :, :]) ** 2).sum(axis=2)
        d2 = np.where(d2 < 1.0e-18, 1.0e18, d2)
        distances.extend(np.sqrt(d2.min(axis=1)).tolist())
    return float(np.median(distances))


def synthetic_cases() -> list[dict]:
    tilted_fit = []
    tilted_hold = []
    for y in range(-4, 5):
        for x in range(-4, 5):
            px = x * 0.2
            py = y * 0.2
            tilted_fit.append([px, py, 2.0 + 0.5 * px - 0.25 * py])
            if x in (-1, 0, 1) and y in (-1, 0, 1):
                tilted_hold.append([px + 0.07, py + 0.05, 2.0 + 0.5 * (px + 0.07) - 0.25 * (py + 0.05)])
    wall = [
        [6.0, y * 0.2, 2.0 + z * 0.2]
        for y in range(-3, 4)
        for z in range(-3, 4)
    ]
    axis_fit = []
    axis_hold = []
    for y in range(-4, 5):
        for x in range(-4, 5):
            px = x * 0.2
            py = y * 0.2
            axis_fit.append([px, py, 1.0])
            if x in (-1, 0, 1) and y in (-1, 0, 1):
                axis_hold.append([px + 0.07, py + 0.05, 1.0])
    return [
        {
            "name": "control/tilted_two_plane",
            "tolerance": 0.01,
            "max_planes": 4,
            "min_inliers": 12,
            "iterations": 128,
            "sample_cap": 1000,
            "fit_points": tilted_fit + wall,
            "holdout_points": tilted_hold,
        },
        {
            "name": "control/axis_plane",
            "tolerance": 0.01,
            "max_planes": 4,
            "min_inliers": 12,
            "iterations": 128,
            "sample_cap": 1000,
            "fit_points": axis_fit,
            "holdout_points": axis_hold,
        },
    ]


def world_cases() -> tuple[list[dict], dict]:
    cases = []
    metadata = {}
    for world, work in WORLDS.items():
        evidence_path = work / "evidence.json"
        depth_dir = work / "dp2_depth"
        if not evidence_path.exists() or not depth_dir.is_dir():
            metadata[world] = {"available": False}
            continue
        evidence = json.loads(evidence_path.read_text())
        fit_points: list[list[float]] = []
        holdout_points: list[list[float]] = []
        views = {"fit": 0, "holdout": 0}
        for camera in evidence.get("cameras", []):
            split = camera.get("split")
            if split not in ("fit", "holdout"):
                continue
            depth_path = depth_dir / f"{Path(camera['name']).stem}.npy"
            if not depth_path.exists():
                continue
            depth = np.load(depth_path).astype(np.float64)
            points = view_points(evidence, camera, depth)
            if split == "fit":
                fit_points.extend(points)
            else:
                holdout_points.extend(points)
            views[split] += 1
        if not fit_points or not holdout_points:
            metadata[world] = {"available": False, "views": views}
            continue
        fit_array = np.asarray(fit_points, dtype=np.float64)
        spacing = median_nearest_neighbor(fit_array)
        metadata[world] = {
            "available": True,
            "views": views,
            "fit_points": len(fit_points),
            "holdout_points": len(holdout_points),
            "median_nearest_neighbor": spacing,
            "evidence_sha256": hashlib.sha256(evidence_path.read_bytes()).hexdigest(),
        }
        for ratio in TOLERANCE_RATIOS:
            cases.append({
                "name": f"world/{world}/ratio{ratio:.1f}",
                "tolerance": max(1.0e-9, spacing * ratio),
                "max_planes": MAX_PLANES,
                "min_inliers": MIN_INLIERS,
                "iterations": ITERATIONS,
                "sample_cap": SAMPLE_CAP,
                "fit_points": fit_points,
                "holdout_points": holdout_points,
            })
    return cases, metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/support_plane_holdout_probe.json"),
    )
    args = parser.parse_args()
    cases = synthetic_cases()
    real, metadata = world_cases()
    cases.extend(real)
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "support_plane_holdout_input.json"
    input_path.write_text(json.dumps({"cases": cases}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="support_plane_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "support_plane_holdout_probe", "--",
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
    by_name = {row["name"]: row["evaluation"] for row in rows}
    tilted = by_name["control/tilted_two_plane"]
    axis = by_name["control/axis_plane"]
    controls = {
        "tilted_two_plane": {
            "pass": bool(
                tilted["candidate_plane_rms"] < 1.0e-6
                and tilted["improved_persistence"]
                and tilted["improved_axis_plane"]
                and tilted["improved_shuffled_region"]
            ),
            **tilted,
        },
        "axis_plane_not_promoted": {
            "pass": bool(
                axis["candidate_plane_rms"] < 1.0e-6
                and axis["improved_persistence"]
                and not axis["improved_axis_plane"]
            ),
            **axis,
        },
    }
    controls_pass = all(row["pass"] for row in controls.values())
    summary = {}
    for row in rows:
        if not row["name"].startswith("world/"):
            continue
        world, ratio = row["name"].split("/")[1:]
        ev = row["evaluation"]
        summary[f"{world}/{ratio}"] = {
            "tolerance": ev["tolerance"],
            "planes": len(ev["planes"]),
            "assigned_fit_fraction": ev["assigned_fit_fraction"],
            "support_fraction": ev["support_fraction"],
            "candidate_plane_rms": ev["candidate_plane_rms"],
            "persistence_rms": ev["persistence_rms"],
            "axis_plane_rms": ev["axis_plane_rms"],
            "shuffled_region_normal_rms": ev["shuffled_region_normal_rms"],
            "improved_persistence": ev["improved_persistence"],
            "improved_axis_plane": ev["improved_axis_plane"],
            "improved_shuffled_region": ev["improved_shuffled_region"],
        }
    report = {
        "schema": "rheo-support-plane-holdout-probe/1",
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
        "out": str(args.out),
        "summary": summary,
    }, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
