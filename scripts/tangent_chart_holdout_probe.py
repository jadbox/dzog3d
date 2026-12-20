#!/usr/bin/env python3
"""Phase E3: depth-supported local tangent chart extraction and holdout.

Samples world-space point grids from observed fit/holdout views (pose + depth),
extracts PCA tangent charts on depth-continuity-gated 5x5 windows of fit views,
and evaluates cross-view holdout transfer of the charts against nearest-fit-point
persistence, best world-axis plane and shuffled-normal controls.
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
GRID_W, GRID_H = 48, 27
PLANARITY_THRESHOLDS = (0.02, 0.05, 0.1)
SUPPORT_SCALE = 2.5
DEPTH_JUMP_LIMIT = 0.35
WINDOW_RADIUS = 2
MIN_WINDOW_POINTS = 12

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


def unproject_grid(
    evidence: dict,
    camera: dict,
    depth: np.ndarray,
    gw: int = GRID_W,
    gh: int = GRID_H,
) -> tuple[list[list[float] | None], list[float | None]]:
    h, w = depth.shape
    intr = evidence["intrinsics"]
    fx, fy = float(intr["fx"]), float(intr["fy"])
    cx, cy = float(intr["cx"]), float(intr["cy"])
    rotation = quat_rotation(camera["quaternion"])
    center = np.asarray(camera["center"], dtype=np.float64)
    points: list[list[float] | None] = []
    depths: list[float | None] = []
    for gy in range(gh):
        sy = min(h - 1, int((gy + 0.5) * h / gh))
        for gx in range(gw):
            sx = min(w - 1, int((gx + 0.5) * w / gw))
            z = float(depth[sy, sx])
            if not np.isfinite(z) or z <= 0.05:
                points.append(None)
                depths.append(None)
                continue
            camera_point = np.array([
                (sx - cx) / fx * z,
                (sy - cy) / fy * z,
                z,
            ])
            world = center + rotation.T @ camera_point
            if not np.all(np.isfinite(world)):
                points.append(None)
                depths.append(None)
                continue
            points.append([float(world[0]), float(world[1]), float(world[2])])
            depths.append(z)
    return points, depths


def synthetic_view(split: str, surface: str) -> dict:
    points: list[list[float] | None] = []
    depths: list[float | None] = []
    for gy in range(16):
        y = (gy - 7.5) * 0.2
        for gx in range(24):
            x = (gx - 11.5) * 0.2 + (0.08 if split == "holdout" else 0.0)
            if surface == "tilted":
                z = 2.0 + 0.5 * x - 0.25 * y
            elif surface == "axis":
                z = 1.0
            elif surface == "rough":
                z = 2.0 + (0.2 if (gx + gy) % 2 == 0 else -0.2)
            elif surface == "step":
                z = 1.0 if x < 0.0 else 3.0
            else:
                raise ValueError(surface)
            points.append([x, y, z])
            depths.append(max(z, 0.05))
    return {
        "split": split,
        "width": 24,
        "height": 16,
        "points": points,
        "depth": depths,
    }


def synthetic_case(surface: str, thresholds: tuple[float, ...]) -> dict:
    return {
        "name": f"control/{surface}",
        "max_planarity": list(thresholds),
        "support_scale": SUPPORT_SCALE,
        "depth_jump_limit": DEPTH_JUMP_LIMIT,
        "window_radius": WINDOW_RADIUS,
        "min_window_points": MIN_WINDOW_POINTS,
        "views": [synthetic_view("fit", surface), synthetic_view("holdout", surface)],
    }


def real_cases() -> tuple[list[dict], dict]:
    cases: list[dict] = []
    metadata: dict = {}
    for world, work in WORLDS.items():
        evidence_path = work / "evidence.json"
        depth_dir = work / "dp2_depth"
        if not evidence_path.exists() or not depth_dir.is_dir():
            metadata[world] = {"available": False, "work": str(work)}
            continue
        evidence = json.loads(evidence_path.read_text())
        views: list[dict] = []
        camera_counts = {"fit": 0, "holdout": 0}
        missing_depth = 0
        for camera in evidence.get("cameras", []):
            split = camera.get("split")
            if split not in ("fit", "holdout"):
                continue
            stem = Path(camera["name"]).stem
            depth_path = depth_dir / f"{stem}.npy"
            if not depth_path.exists():
                missing_depth += 1
                continue
            depth = np.load(depth_path).astype(np.float64)
            points, depths = unproject_grid(evidence, camera, depth)
            views.append({
                "split": split,
                "width": GRID_W,
                "height": GRID_H,
                "points": points,
                "depth": depths,
            })
            camera_counts[split] += 1
        metadata[world] = {
            "available": bool(views),
            "work": str(work),
            "cameras": camera_counts,
            "missing_depth": missing_depth,
            "evidence_sha256": hashlib.sha256(evidence_path.read_bytes()).hexdigest(),
        }
        if not views:
            continue
        cases.append({
            "name": f"world/{world}",
            "max_planarity": list(PLANARITY_THRESHOLDS),
            "support_scale": SUPPORT_SCALE,
            "depth_jump_limit": DEPTH_JUMP_LIMIT,
            "window_radius": WINDOW_RADIUS,
            "min_window_points": MIN_WINDOW_POINTS,
            "views": views,
        })
    return cases, metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/tangent_chart_holdout_probe.json"),
    )
    args = parser.parse_args()
    cases = [
        synthetic_case("tilted", (0.05, 0.1)),
        synthetic_case("axis", (0.05, 0.1)),
        synthetic_case("rough", (0.02, 0.05)),
        synthetic_case("step", (0.05, 0.1)),
    ]
    real, metadata = real_cases()
    cases.extend(real)
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "tangent_chart_holdout_input.json"
    input_path.write_text(json.dumps({"cases": cases}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="tangent_probe_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "tangent_chart_holdout_probe", "--",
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

    def by_name_threshold(name: str, threshold: float) -> dict:
        return next(
            row for row in rows
            if row["name"] == name and abs(row["max_planarity"] - threshold) < 1.0e-12
        )

    tilted = by_name_threshold("control/tilted", 0.05)
    axis = by_name_threshold("control/axis", 0.05)
    rough = by_name_threshold("control/rough", 0.02)
    step = by_name_threshold("control/step", 0.05)
    tilted_transfer = tilted["transfer"] or {}
    axis_transfer = axis["transfer"] or {}
    step_transfer = step["transfer"] or {}
    controls = {
        "tilted_plane": {
            "pass": bool(
                tilted["charts"] > 0
                and tilted_transfer
                and tilted_transfer["support_fraction"] > 0.5
                and tilted_transfer["candidate_plane_rms"] < 1.0e-6
                and tilted_transfer["improved_persistence"]
                and tilted_transfer["improved_axis_plane"]
                and tilted["local_holdout"]["candidate_plane_rms"] < 1.0e-6
                and tilted["local_holdout"]["improved_persistence_windows"] > 0
                and tilted["local_holdout"]["improved_axis_windows"] > 0
            ),
            **tilted,
        },
        "axis_plane_not_promoted": {
            "pass": bool(
                axis["charts"] > 0
                and axis_transfer
                and axis_transfer["candidate_plane_rms"] < 1.0e-6
                and not axis_transfer["improved_axis_plane"]
                and axis["local_holdout"]["candidate_plane_rms"] < 1.0e-6
                and axis["local_holdout"]["improved_axis_windows"] == 0
            ),
            **axis,
        },
        "rough_refused": {
            "pass": bool(
                rough["depth_refused"] == 0
                and rough["planarity_refused"] > 0
                and rough["charts"] == 0
            ),
            **rough,
        },
        "step_depth_gated": {
            "pass": bool(
                step["depth_refused"] > 0
                and step_transfer
                and step_transfer["support_fraction"] > 0.5
                and step_transfer["candidate_plane_rms"] < 1.0e-6
                and step["local_holdout"]["candidate_plane_rms"] < 1.0e-6
            ),
            **step,
        },
    }
    controls_pass = all(row["pass"] for row in controls.values())
    summary: dict[str, dict] = {}
    for row in rows:
        if not row["name"].startswith("world/"):
            continue
        world = row["name"].split("/", 1)[1]
        key = f"{world}/planarity{row['max_planarity']:.2f}"
        transfer = row["transfer"]
        summary[key] = {
            "charts": row["charts"],
            "fit_windows": row["fit_windows"],
            "coverage": round(row["charts"] / max(row["fit_windows"], 1), 4),
            "depth_refused": row["depth_refused"],
            "planarity_refused": row["planarity_refused"],
            "local_holdout": row["local_holdout"],
            "transfer": transfer,
        }
    report = {
        "schema": "rheo-tangent-chart-holdout-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata,
        "controls": controls,
        "controls_pass": controls_pass,
        "summary": dict(sorted(summary.items())),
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
