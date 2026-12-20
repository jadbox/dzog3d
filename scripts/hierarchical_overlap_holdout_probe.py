#!/usr/bin/env python3
"""Phase E2b: hierarchy-coupled overlapping motif continuation on real grids.

Coarse 12-d tile features and fine 4x4 RGB tile appearance p-sets are split
fit/holdout (75/25). Coarse modes use the inner-validated overlap model; fine
modes predict from observed (left coarse, left fine) transitions with
coarse-target row prior backoff. Controls reverse fine fit rows.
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
import motif_holdout_probe as mh  # noqa: E402

WORLDS = ["pacman_30", "smb3_90", "raptor_124"]
TILE_SIZES = (8, 16)
COARSE_COUNTS = (4, 8)
FINE_COUNT = 32
FIT_FRAC = 0.75


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def fine_tile_features(array: np.ndarray, tile: int) -> list[list[float]]:
    h, w, _ = array.shape
    gh, gw = h // tile, w // tile
    rows: list[list[float]] = []
    for ty in range(gh):
        for tx in range(gw):
            x0, y0 = tx * tile, ty * tile
            block = array[y0 : y0 + tile, x0 : x0 + tile]
            values: list[float] = []
            for j in range(4):
                for i in range(4):
                    ya, yb = j * tile // 4, (j + 1) * tile // 4
                    xa, xb = i * tile // 4, (i + 1) * tile // 4
                    values.extend(block[ya:yb, xa:xb].mean(axis=(0, 1)).tolist())
            rows.append(values)
    return rows


def build_grids() -> tuple[list[dict], dict]:
    grids: list[dict] = []
    metadata: dict = {}
    classes = [0] * (12 * 3)
    for x in range(12):
        classes[x] = x % 3
        classes[12 + x] = 0
        classes[24 + x] = x % 2
    fine_classes = [
        (classes[y * 12 + x] + y) % 3 for y in range(3) for x in range(12)
    ]
    grids.append({
        "group": "control/hierarchical_periodic",
        "rank": 2, "shape": [12, 3, 1], "sweep_axis": 0,
        "fit_extent": 8, "coarse_motif_count": 4, "fine_motif_count": 4,
        "coarse_features": [mh.class_feature(c) for c in classes],
        "fine_features": [mh.class_feature(c) for c in fine_classes],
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
                shape, coarse = mh.tile_features(array, tile)
                fine = fine_tile_features(array, tile)
                fit_extent = int(shape[0] * FIT_FRAC)
                for coarse_k in COARSE_COUNTS:
                    grids.append({
                        "group": f"{world}/v{vi}/tile{tile}/c{coarse_k}/f{FINE_COUNT}",
                        "rank": 2,
                        "shape": shape,
                        "sweep_axis": 0,
                        "fit_extent": fit_extent,
                        "coarse_motif_count": coarse_k,
                        "fine_motif_count": FINE_COUNT,
                        "coarse_features": coarse,
                        "fine_features": fine,
                    })
    return grids, metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/hierarchical_overlap_holdout_probe.json"),
    )
    args = parser.parse_args()
    grids, metadata = build_grids()
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "hierarchical_overlap_input.json"
    input_path.write_text(json.dumps({"grids": grids}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="hier_overlap_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "hierarchical_overlap_holdout_probe", "--",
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
    control = next(row["evaluation"] for row in rows if row["group"] == "control/hierarchical_periodic")
    controls = {
        "hierarchical_periodic": {
            "pass": bool(
                control["candidate_fine_feature_error"] < 1.0e-9
                and control["improved_persistence"]
                and control["improved_control"]
            ),
            **control,
        }
    }
    controls_pass = all(row["pass"] for row in controls.values())
    agg: dict[str, dict] = {}
    stencils: dict[str, Counter] = {}
    for row in rows:
        group = row["group"]
        if group.startswith("control/"):
            continue
        ev = row["evaluation"]
        world, view, tile, coarse_k, fine_k = group.split("/")
        key = f"{world}/{tile}/{coarse_k}/{fine_k}"
        a = agg.setdefault(key, {
            "grids": 0, "improved_persistence": 0, "improved_control": 0,
            "candidate_fine_feature_error": 0.0,
            "persistence_fine_feature_error": 0.0,
            "control_fine_feature_error": 0.0,
            "candidate_fine_mode_error": 0.0,
            "persistence_fine_mode_error": 0.0,
            "control_fine_mode_error": 0.0,
            "coarse_candidate_feature_error": 0.0,
            "coarse_persistence_feature_error": 0.0,
            "fallback_cells": 0, "cells": 0,
        })
        cells = (ev["shape"][0] - ev["fit_extent"]) * ev["shape"][1]
        a["grids"] += 1
        a["improved_persistence"] += int(ev["improved_persistence"])
        a["improved_control"] += int(ev["improved_control"])
        a["cells"] += cells
        a["fallback_cells"] += ev["fallback_fine_cells"]
        for field in (
            "candidate_fine_feature_error", "persistence_fine_feature_error",
            "control_fine_feature_error", "candidate_fine_mode_error",
            "persistence_fine_mode_error", "control_fine_mode_error",
            "coarse_candidate_feature_error", "coarse_persistence_feature_error",
        ):
            a[field] += ev[field] * cells
        stencils.setdefault(key, Counter())[ev["selected_stencil"]] += 1
    for key, a in agg.items():
        cells = a["cells"]
        if cells:
            for field in (
                "candidate_fine_feature_error", "persistence_fine_feature_error",
                "control_fine_feature_error", "candidate_fine_mode_error",
                "persistence_fine_mode_error", "control_fine_mode_error",
                "coarse_candidate_feature_error", "coarse_persistence_feature_error",
            ):
                a[field] = round(a[field] / cells, 5)
        a["fallback_fraction"] = round(a["fallback_cells"] / cells, 5) if cells else 0.0
        a["stencils"] = dict(sorted(stencils[key].items()))
    report = {
        "schema": "rheo-hierarchical-overlap-holdout-probe/1",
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
                "cand": a["candidate_fine_feature_error"],
                "pers": a["persistence_fine_feature_error"],
                "ctrl": a["control_fine_feature_error"],
                "cand_mode": a["candidate_fine_mode_error"],
                "pers_mode": a["persistence_fine_mode_error"],
                "impP": a["improved_persistence"],
                "impC": a["improved_control"],
                "grids": a["grids"],
            }
            for key, a in sorted(agg.items())
        },
    }, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
