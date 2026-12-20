#!/usr/bin/env python3
"""Phase E2d: continuous local-context pattern synthesis on fit-view grids.

Carrier is the order-aware 4x4 RGB tile appearance vector (48-d) rather than
discrete motif modes. Fit/holdout columns are 75/25; candidate is causal kNN
overlap continuation with inner-selected context length/neighbor count.
Controls: persistence, row mean, linear extrapolation, reversed fit rows and a
deterministic within-row shuffled association preserving row marginals.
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

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import hierarchical_overlap_holdout_probe as hh  # noqa: E402
import motif_holdout_probe as mh  # noqa: E402

WORLDS = ["pacman_30", "smb3_90", "raptor_124"]
TILE_SIZES = (8, 16)
FIT_FRAC = 0.75
FIELDS = (
    "candidate_feature_error",
    "persistence_feature_error",
    "row_mean_feature_error",
    "linear_extrapolation_feature_error",
    "shuffled_association_feature_error",
    "reversed_row_feature_error",
)


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def feature(class_id: int) -> list[float]:
    row = [0.0] * 8
    row[class_id % 8] = 1.0
    return row


def synthetic_grid() -> dict:
    height, width, fit_extent = 4, 20, 16
    features = []
    for y in range(height):
        a, b = y, y + 4
        for x in range(width):
            features.append(feature(a if x % 2 == 0 else b))
    return {
        "group": "control/local_pattern_alternating",
        "rank": 2,
        "shape": [width, height, 1],
        "sweep_axis": 0,
        "fit_extent": fit_extent,
        "features": features,
    }


def build_grids() -> tuple[list[dict], dict]:
    grids = [synthetic_grid()]
    metadata: dict = {}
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
                # shape only from coarse grid helper; fine layout is 4x4 RGB.
                shape, _ = mh.tile_features(array, tile)
                fine = hh.fine_tile_features(array, tile)
                fit_extent = int(shape[0] * FIT_FRAC)
                grids.append({
                    "group": f"{world}/v{vi}/tile{tile}/appearance48",
                    "rank": 2,
                    "shape": shape,
                    "sweep_axis": 0,
                    "fit_extent": fit_extent,
                    "features": fine,
                })
    return grids, metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/local_pattern_holdout_probe.json"),
    )
    args = parser.parse_args()
    grids, metadata = build_grids()
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "local_pattern_holdout_input.json"
    input_path.write_text(json.dumps({"grids": grids}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="local_pattern_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "local_pattern_holdout_probe", "--",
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
    control_row = next(row for row in rows if row["group"] == "control/local_pattern_alternating")
    control = control_row["evaluation"]
    controls = {
        "local_pattern_alternating": {
            "pass": bool(
                control["candidate_feature_error"] < 1.0e-9
                and control["improved_persistence"]
                and control["improved_row_mean"]
                and control["improved_linear_extrapolation"]
                and control["improved_shuffled_association"]
                and control["improved_reversed_row"]
            ),
            **control,
        }
    }
    controls_pass = all(row["pass"] for row in controls.values())
    agg: dict[str, dict] = {}
    selected: dict[str, Counter] = {}
    for row in rows:
        group = row["group"]
        if group.startswith("control/"):
            continue
        ev = row["evaluation"]
        world, view, tile, rep = group.split("/")
        key = f"{world}/{tile}/{rep}"
        a = agg.setdefault(key, {
            "grids": 0,
            "cells": 0,
            "improved_persistence": 0,
            "improved_row_mean": 0,
            "improved_linear_extrapolation": 0,
            "improved_shuffled_association": 0,
            "improved_reversed_row": 0,
            **{field: 0.0 for field in FIELDS},
        })
        cells = (ev["shape"][0] - ev["fit_extent"]) * ev["shape"][1]
        a["grids"] += 1
        a["cells"] += cells
        for flag in (
            "improved_persistence",
            "improved_row_mean",
            "improved_linear_extrapolation",
            "improved_shuffled_association",
            "improved_reversed_row",
        ):
            a[flag] += int(ev[flag])
        for field in FIELDS:
            a[field] += ev[field] * cells
        selected.setdefault(key, Counter())[
            f"ctx{ev['selected_context_length']}_k{ev['selected_neighbor_count']}"
        ] += 1
    for key, a in agg.items():
        cells = a["cells"]
        if cells:
            for field in FIELDS:
                a[field] = round(a[field] / cells, 5)
        a["selected"] = dict(sorted(selected[key].items()))
    report = {
        "schema": "rheo-local-pattern-holdout-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata,
        "controls": controls,
        "controls_pass": controls_pass,
        "aggregates": dict(sorted(agg.items())),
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
                "cand": a["candidate_feature_error"],
                "pers": a["persistence_feature_error"],
                "mean": a["row_mean_feature_error"],
                "lin": a["linear_extrapolation_feature_error"],
                "shuf": a["shuffled_association_feature_error"],
                "rev": a["reversed_row_feature_error"],
                "impP": a["improved_persistence"],
                "impM": a["improved_row_mean"],
                "impL": a["improved_linear_extrapolation"],
                "impS": a["improved_shuffled_association"],
                "impV": a["improved_reversed_row"],
                "grids": a["grids"],
                "selected": a["selected"],
            }
            for key, a in sorted(agg.items())
        },
    }, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
