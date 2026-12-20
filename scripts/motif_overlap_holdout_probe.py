#!/usr/bin/env python3
"""Phase E2: overlapping motif context continuation on real fit/holdout grids.

Reuses the E1 feature grids and fit/holdout splits, runs the core
`evaluate_overlap_motif_holdout` (inner-validated context stencil + backoff)
and aggregates candidate vs persistence and reversed-transverse controls.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import motif_holdout_probe as mh  # noqa: E402


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/motif_overlap_holdout_probe.json"),
    )
    args = parser.parse_args()
    all_grids, metadata = mh.build_grids()
    grids = [grid for grid in all_grids if not grid["group"].startswith("control/")]
    # Positive control uses only the periodic rows, excluding the aperiodic row.
    periodic_features = []
    classes = [0] * (12 * 3)
    for x in range(12):
        classes[x] = x % 3
        classes[12 + x] = 0
        classes[24 + x] = x % 2
    for cls in classes:
        periodic_features.append(mh.class_feature(cls))
    grids.append({
        "group": "control/overlap_periodic",
        "rank": 2, "shape": [12, 3, 1], "sweep_axis": 0,
        "fit_extent": 8, "motif_count": 4, "features": periodic_features,
    })
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "motif_overlap_holdout_input.json"
    input_path.write_text(json.dumps({"grids": grids}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="overlap_holdout_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "overlap_holdout_probe", "--",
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
    control_row = next(row["evaluation"] for row in rows if row["group"] == "control/overlap_periodic")
    controls = {
        "overlap_periodic": {
            "pass": bool(
                control_row["candidate_feature_error"] < 1.0e-9
                and control_row["improved_persistence"]
                and control_row["improved_control"]
            ),
            **control_row,
        }
    }
    controls_pass = all(row["pass"] for row in controls.values())
    aggregates: dict[str, dict] = {}
    stencil_counts: dict[str, Counter] = {}
    for row in rows:
        group = row["group"]
        if group.startswith("control/"):
            continue
        ev = row["evaluation"]
        world, view, tile, k = group.split("/")
        key = f"{world}/{tile}/{k}"
        agg = aggregates.setdefault(key, {
            "grids": 0,
            "improved_persistence": 0,
            "improved_control": 0,
            "candidate_feature_error": 0.0,
            "persistence_feature_error": 0.0,
            "control_feature_error": 0.0,
            "candidate_mode_error": 0.0,
            "persistence_mode_error": 0.0,
            "control_mode_error": 0.0,
            "fallback_cells": 0,
            "cells": 0,
        })
        agg["grids"] += 1
        agg["improved_persistence"] += int(ev["improved_persistence"])
        agg["improved_control"] += int(ev["improved_control"])
        cells = ev["shape"][0] * ev["shape"][1] - ev["fit_extent"] * ev["shape"][1]
        agg["cells"] += cells
        agg["fallback_cells"] += ev["fallback_cells"]
        agg["candidate_feature_error"] += ev["candidate_feature_error"] * cells
        agg["persistence_feature_error"] += ev["persistence_feature_error"] * cells
        agg["control_feature_error"] += ev["control_feature_error"] * cells
        agg["candidate_mode_error"] += ev["candidate_mode_error"] * cells
        agg["persistence_mode_error"] += ev["persistence_mode_error"] * cells
        agg["control_mode_error"] += ev["control_mode_error"] * cells
        stencil_counts.setdefault(key, Counter())[ev["selected_stencil"]] += 1
    for key, agg in aggregates.items():
        cells = agg["cells"]
        if cells:
            for field in (
                "candidate_feature_error", "persistence_feature_error", "control_feature_error",
                "candidate_mode_error", "persistence_mode_error", "control_mode_error",
            ):
                agg[field] = round(agg[field] / cells, 5)
        agg["stencils"] = dict(sorted(stencil_counts[key].items()))
        agg["fallback_fraction"] = round(agg["fallback_cells"] / cells, 5) if cells else 0.0
    report = {
        "schema": "rheo-overlap-holdout-probe/1",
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
                "cand_feat": agg["candidate_feature_error"],
                "pers_feat": agg["persistence_feature_error"],
                "ctrl_feat": agg["control_feature_error"],
                "cand_mode": agg["candidate_mode_error"],
                "pers_mode": agg["persistence_mode_error"],
                "ctrl_mode": agg["control_mode_error"],
                "improved_pers": agg["improved_persistence"],
                "improved_ctrl": agg["improved_control"],
                "fallback": agg["fallback_fraction"],
                "stencils": agg["stencils"],
            }
            for key, agg in sorted(aggregates.items())
        },
    }, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
