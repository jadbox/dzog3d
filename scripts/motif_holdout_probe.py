#!/usr/bin/env python3
"""Phase E1: fit/holdout value of motif-band closure on real fit views.

Splits each observed fit-view tile grid along x into fit (75%) and holdout
(25%) columns before motif quantization/closure. Candidate predictions are
compared against persistence and reversed-transverse/shuffled controls in
feature error, mode error and coverage.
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
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
WORLDS = ["pacman_30", "smb3_90", "raptor_124"]
TILE_SIZES = (8, 16)
MOTIF_COUNTS = (4, 8)
FIT_FRAC = 0.75


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def tile_features(array: np.ndarray, tile: int) -> tuple[list[int], list[list[float]]]:
    h, w, _ = array.shape
    gh, gw = h // tile, w // tile
    luma = 0.2126 * array[:, :, 0] + 0.7152 * array[:, :, 1] + 0.0722 * array[:, :, 2]
    half = tile // 2
    rows: list[list[float]] = []
    for ty in range(gh):
        for tx in range(gw):
            x0, y0 = tx * tile, ty * tile
            block = array[y0 : y0 + tile, x0 : x0 + tile]
            l = luma[y0 : y0 + tile, x0 : x0 + tile]
            high, low = block.max(axis=2), block.min(axis=2)
            sat = np.where(high > 1.0e-6, (high - low) / np.maximum(high, 1.0e-6), 0.0)
            ex = np.abs(l[:, :-1] - l[:, 1:]).sum() / ((tile - 1) * tile)
            ey = np.abs(l[:-1, :] - l[1:, :]).sum() / ((tile - 1) * tile)
            quad = [
                l[:half, :half].mean(),
                l[:half, half:].mean(),
                l[half:, :half].mean(),
                l[half:, half:].mean(),
            ]
            rows.append([
                block[:, :, 0].mean(),
                block[:, :, 1].mean(),
                block[:, :, 2].mean(),
                l.mean(),
                l.std(),
                sat.mean(),
                ex,
                ey,
                *quad,
            ])
    return [gw, gh, 1], rows


def class_feature(cls: int) -> list[float]:
    base = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]][cls]
    return base + [0.0] * 9


def build_grids() -> tuple[list[dict], dict]:
    grids: list[dict] = []
    metadata: dict = {}
    # Positive synthetic control: periodic/constant rows with exact holdout.
    classes = [0] * (12 * 4)
    for x in range(12):
        classes[x] = x % 3
        classes[12 + x] = 0
        classes[24 + x] = [0, 2, 1, 2, 0, 1, 1, 2, 0, 0, 1, 2][x]
        classes[36 + x] = x % 2
    grids.append({
        "group": "control/periodic_holdout",
        "rank": 2, "shape": [12, 4, 1], "sweep_axis": 0,
        "fit_extent": 8, "motif_count": 4,
        "features": [class_feature(c) for c in classes],
    })
    grids.append({
        "group": "control/aperiodic_holdout",
        "rank": 1, "shape": [12, 1, 1], "sweep_axis": 0,
        "fit_extent": 8, "motif_count": 4,
        "features": [class_feature(c) for c in [0, 2, 1, 2, 0, 1, 1, 2, 0, 0, 1, 2]],
    })

    for world in WORLDS:
        pose_path = Path(
            f"/mnt/storage/opencode/coherence/{world}/observed_span_full/pose_map.json"
        )
        if not pose_path.exists():
            metadata[world] = {"available": False}
            continue
        pose_map = json.loads(pose_path.read_text())
        fits = [pair for pair in pose_map.get("pairs", []) if not pair.get("heldout")]
        metadata[world] = {
            "available": True,
            "fit_views": len(fits),
            "pose_map_sha256": hashlib.sha256(pose_path.read_bytes()).hexdigest(),
        }
        for vi, pair in enumerate(fits):
            image = Image.open(pair["source_path"]).convert("RGB").resize(
                (320, 180), Image.Resampling.BILINEAR
            )
            array = np.asarray(image, dtype=np.float64) / 255.0
            for tile in TILE_SIZES:
                shape, features = tile_features(array, tile)
                fit_extent = int(shape[0] * FIT_FRAC)
                for k in MOTIF_COUNTS:
                    grids.append({
                        "group": f"{world}/v{vi}/tile{tile}/k{k}",
                        "rank": 2,
                        "shape": shape,
                        "sweep_axis": 0,
                        "fit_extent": fit_extent,
                        "motif_count": k,
                        "features": features,
                    })
    return grids, metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/motif_holdout_probe.json"),
    )
    args = parser.parse_args()
    grids, metadata = build_grids()
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "motif_holdout_input.json"
    input_path.write_text(json.dumps({"grids": grids}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="motif_holdout_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "motif_holdout_probe", "--",
                str(input_path), str(report_path),
            ],
            cwd=ROOT, capture_output=True, text=True, timeout=1200,
        )
        if proc.returncode != 0:
            print(proc.stdout[-2000:], file=sys.stderr)
            print(proc.stderr[-2000:], file=sys.stderr)
            return 1
        raw = json.loads(report_path.read_text())

    rows = raw["rows"]
    by_group = {row["group"]: row["evaluation"] for row in rows}
    pos = by_group["control/periodic_holdout"]
    neg = by_group["control/aperiodic_holdout"]
    controls = {
        "periodic_holdout": {
            "pass": bool(
                pos["generated_cells"] > 0
                and pos["candidate_feature_error"] is not None
                and pos["candidate_feature_error"] < 1.0e-9
                and pos["improves_persistence"]
            ),
            **pos,
        },
        "aperiodic_holdout": {
            "pass": bool(neg["generated_cells"] == 0 and not neg["improves_persistence"]),
            **neg,
        },
    }
    controls_pass = all(row["pass"] for row in controls.values())

    aggregates: dict[str, dict] = {}
    for row in rows:
        group = row["group"]
        if group.startswith("control/"):
            continue
        world, view, tile, k = group.split("/")
        key = f"{world}/{tile}/{k}"
        agg = aggregates.setdefault(key, {
            "grids": 0, "grids_with_bands": 0, "closed_lines": 0,
            "swept_lines": 0, "generated_cells": 0, "total_holdout_cells": 0,
            "improves_persistence": 0, "improves_control": 0,
            "candidate_mode_sum": 0.0, "persistence_mode_sum": 0.0,
            "control_mode_sum": 0.0, "candidate_feature_sum": 0.0,
            "persistence_feature_sum": 0.0, "control_feature_sum": 0.0,
            "control_cells": 0, "closed_grids_candidate_feature_mean": 0.0,
            "closed_grids_persistence_feature_mean": 0.0,
            "closed_grids_candidate_mode_mean": 0.0,
            "closed_grids_persistence_mode_mean": 0.0,
            "closed_count": 0,
        })
        ev = row["evaluation"]
        agg["grids"] += 1
        agg["closed_lines"] += ev["closed_lines"]
        agg["swept_lines"] += ev["swept_lines"]
        agg["generated_cells"] += ev["generated_cells"]
        agg["total_holdout_cells"] += ev["total_holdout_cells"]
        if ev["generated_cells"] > 0:
            agg["grids_with_bands"] += 1
            agg["closed_count"] += 1
            if ev["candidate_mode_error"] is not None:
                agg["candidate_mode_sum"] += ev["candidate_mode_error"] * ev["generated_cells"]
                agg["persistence_mode_sum"] += ev["persistence_mode_error"] * ev["generated_cells"]
                agg["candidate_feature_sum"] += ev["candidate_feature_error"] * ev["generated_cells"]
                agg["persistence_feature_sum"] += ev["persistence_feature_error"] * ev["generated_cells"]
                agg["closed_grids_candidate_feature_mean"] += ev["candidate_feature_error"]
                agg["closed_grids_persistence_feature_mean"] += ev["persistence_feature_error"]
                agg["closed_grids_candidate_mode_mean"] += ev["candidate_mode_error"]
                agg["closed_grids_persistence_mode_mean"] += ev["persistence_mode_error"]
            if ev["candidate_feature_error"] is not None and ev["control_feature_error"] is not None:
                agg["control_mode_sum"] += ev["control_mode_error"] * ev["control_cells"]
                agg["control_feature_sum"] += ev["control_feature_error"] * ev["control_cells"]
                agg["control_cells"] += ev["control_cells"]
            agg["improves_persistence"] += int(ev["improves_persistence"])
            agg["improves_control"] += int(ev["improves_control"])
    for agg in aggregates.values():
        cells = agg["generated_cells"]
        agg["coverage"] = (
            round(agg["generated_cells"] / agg["total_holdout_cells"], 4)
            if agg["total_holdout_cells"] else 0.0
        )
        if cells > 0:
            agg["candidate_mode_error"] = round(agg["candidate_mode_sum"] / cells, 5)
            agg["persistence_mode_error"] = round(agg["persistence_mode_sum"] / cells, 5)
            agg["candidate_feature_error"] = round(agg["candidate_feature_sum"] / cells, 5)
            agg["persistence_feature_error"] = round(agg["persistence_feature_sum"] / cells, 5)
        if agg["control_cells"] > 0:
            agg["control_mode_error"] = round(agg["control_mode_sum"] / agg["control_cells"], 5)
            agg["control_feature_error"] = round(agg["control_feature_sum"] / agg["control_cells"], 5)
        for key in list(agg):
            if key.endswith("_sum"):
                del agg[key]

    report = {
        "schema": "rheo-motif-holdout-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata,
        "controls": controls,
        "controls_pass": controls_pass,
        "aggregates": dict(sorted(aggregates.items())),
        "rows": rows,
    }
    report["digest"] = canonical_digest(report)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "controls_pass": controls_pass,
        "digest": report["digest"],
        "out": str(args.out),
        "aggregates": {
            key: {
                "grids": agg["grids"],
                "with_bands": agg["grids_with_bands"],
                "coverage": agg["coverage"],
                "cand_feat": agg.get("candidate_feature_error"),
                "pers_feat": agg.get("persistence_feature_error"),
                "ctrl_feat": agg.get("control_feature_error"),
                "cand_mode": agg.get("candidate_mode_error"),
                "pers_mode": agg.get("persistence_mode_error"),
                "improved_pers": agg["improves_persistence"],
                "improved_ctrl": agg["improves_control"],
            }
            for key, agg in sorted(aggregates.items())
        },
    }, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
