#!/usr/bin/env python3
"""Phase E2c: near-context-coupled fine motif continuation on real fit grids.

Coarse 12-d tile features and fine 4x4 RGB tile appearance are split fit/holdout
(75/25). Coarse modes use the inner-validated overlap continuation; fine modes
choose among deterministic local contexts on an inner fit/validation split,
then continue held-out columns. Controls: persistence, row-prior-only, reversed
fit rows and a deterministic within-row shuffled fine association preserving
row marginals while breaking spatial/coarse coupling.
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
import hierarchical_overlap_holdout_probe as hh  # noqa: E402

WORLDS = ["pacman_30", "smb3_90", "raptor_124"]
TILE_SIZES = (8, 16)
COARSE_COUNTS = (4, 8)
FINE_COUNT = 32
FIT_FRAC = 0.75
FIELDS = (
    "candidate_fine_feature_error",
    "persistence_fine_feature_error",
    "row_prior_fine_feature_error",
    "shuffled_association_fine_feature_error",
    "reversed_row_fine_feature_error",
    "candidate_fine_mode_error",
    "persistence_fine_mode_error",
    "row_prior_fine_mode_error",
    "shuffled_association_fine_mode_error",
    "reversed_row_fine_mode_error",
    "coarse_candidate_feature_error",
    "coarse_persistence_feature_error",
)


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def class_feature(cls: int) -> list[float]:
    row = [0.0] * 12
    row[cls % 12] = 10.0
    return row


def synthetic_grid() -> dict:
    height, width, fit_extent = 8, 32, 28
    coarse_classes = []
    fine_classes = []
    for y in range(height):
        fine = y % 4
        for x in range(width):
            coarse = (x + y) % 4
            coarse_classes.append(coarse)
            if x > 0:
                fine = (coarse + fine + 1) % 4
            fine_classes.append(fine)
    return {
        "group": "control/context_recurrent",
        "rank": 2,
        "shape": [width, height, 1],
        "sweep_axis": 0,
        "fit_extent": fit_extent,
        "coarse_motif_count": 4,
        "fine_motif_count": 4,
        "coarse_features": [class_feature(c) for c in coarse_classes],
        "fine_features": [class_feature(c) for c in fine_classes],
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
                shape, coarse = mh.tile_features(array, tile)
                fine = hh.fine_tile_features(array, tile)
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
        default=Path("/mnt/storage/opencode/chart_closure_probe/context_coupled_holdout_probe.json"),
    )
    args = parser.parse_args()
    grids, metadata = build_grids()
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "context_coupled_holdout_input.json"
    input_path.write_text(json.dumps({"grids": grids}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="context_probe_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "context_coupled_holdout_probe", "--",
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
    control_row = next(row for row in rows if row["group"] == "control/context_recurrent")
    control = control_row["evaluation"]
    controls = {
        "context_recurrent": {
            "pass": bool(
                control["candidate_fine_feature_error"] < 1.0e-9
                and control["improved_persistence"]
                and control["improved_row_prior"]
                and control["improved_shuffled_association"]
                and control["improved_reversed_row"]
            ),
            **control,
        }
    }
    controls_pass = all(row["pass"] for row in controls.values())
    agg: dict[str, dict] = {}
    contexts: dict[str, Counter] = {}
    stencils: dict[str, Counter] = {}
    for row in rows:
        group = row["group"]
        if group.startswith("control/"):
            continue
        ev = row["evaluation"]
        world, view, tile, coarse_k, fine_k = group.split("/")
        key = f"{world}/{tile}/{coarse_k}/{fine_k}"
        a = agg.setdefault(key, {
            "grids": 0,
            "cells": 0,
            "fallback_cells": 0,
            "improved_persistence": 0,
            "improved_row_prior": 0,
            "improved_shuffled_association": 0,
            "improved_reversed_row": 0,
            **{field: 0.0 for field in FIELDS},
        })
        cells = (ev["shape"][0] - ev["fit_extent"]) * ev["shape"][1]
        a["grids"] += 1
        a["cells"] += cells
        a["fallback_cells"] += ev["fallback_fine_cells"]
        a["improved_persistence"] += int(ev["improved_persistence"])
        a["improved_row_prior"] += int(ev["improved_row_prior"])
        a["improved_shuffled_association"] += int(ev["improved_shuffled_association"])
        a["improved_reversed_row"] += int(ev["improved_reversed_row"])
        for field in FIELDS:
            a[field] += ev[field] * cells
        contexts.setdefault(key, Counter())[ev["selected_fine_context"]] += 1
        stencils.setdefault(key, Counter())[ev["selected_coarse_stencil"]] += 1
    for key, a in agg.items():
        cells = a["cells"]
        if cells:
            for field in FIELDS:
                a[field] = round(a[field] / cells, 5)
        a["fallback_fraction"] = round(a["fallback_cells"] / cells, 5) if cells else 0.0
        a["contexts"] = dict(sorted(contexts[key].items()))
        a["stencils"] = dict(sorted(stencils[key].items()))
    report = {
        "schema": "rheo-context-coupled-holdout-probe/1",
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
                "prior": a["row_prior_fine_feature_error"],
                "shuf": a["shuffled_association_fine_feature_error"],
                "rev": a["reversed_row_fine_feature_error"],
                "impP": a["improved_persistence"],
                "impR": a["improved_row_prior"],
                "impS": a["improved_shuffled_association"],
                "impV": a["improved_reversed_row"],
                "grids": a["grids"],
                "context": a["contexts"],
            }
            for key, a in sorted(agg.items())
        },
    }, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
