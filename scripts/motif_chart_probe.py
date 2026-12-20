#!/usr/bin/env python3
"""Measure motif-mode chart extraction on observed-span tile grids.

Tile appearance features are measured from fit-view source crops, quantized
into deterministic motif modes by core `deterministic_kmeans`, represented as
one-hot motif-mode p-sets on a local contact chart, and extended by
`extract_motif_charts` only on contiguous ordered transverse bands.

Usage:
  python3 scripts/motif_chart_probe.py \
      --out /mnt/storage/opencode/chart_closure_probe/motif_chart_probe.json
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
sys.path.insert(0, str(ROOT / "scripts"))
import source_fidelity_gate as sf  # noqa: E402

WORLDS = {
    "smb3_90": "smb3_90",
    "pacman_30": "pacman_30",
    "q2_rtx": "q2_rtx",
    "wolf30_501": "wolf30_501",
    "raptor_124": "raptor_124",
    "doom2_238": "doom2_238",
}
TILE_SIZES = (8, 16)
MOTIF_COUNTS = (4, 8)
STEPS = 8


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def source_crop(path: Path) -> np.ndarray:
    image = Image.open(path).convert("RGB")
    w, h = image.size
    box = (w * sf.CROP_BOX[0], h * sf.CROP_BOX[1], w * sf.CROP_BOX[2], h * sf.CROP_BOX[3])
    return np.asarray(
        image.resize((sf.CROP_W, sf.CROP_H), Image.Resampling.BILINEAR, box=box),
        dtype=np.float64,
    ) / 255.0


def tile_features(array: np.ndarray, tile: int) -> tuple[list[int], list[list[float]]]:
    h, w, _ = array.shape
    gh = h // tile
    gw = w // tile
    luma = 0.2126 * array[:, :, 0] + 0.7152 * array[:, :, 1] + 0.0722 * array[:, :, 2]
    rows: list[list[float]] = []
    for y in range(gh):
        for x in range(gw):
            block = array[y * tile : (y + 1) * tile, x * tile : (x + 1) * tile]
            l = luma[y * tile : (y + 1) * tile, x * tile : (x + 1) * tile]
            high = block.max(axis=2)
            low = block.min(axis=2)
            sat = np.where(high > 1.0e-6, (high - low) / np.maximum(high, 1.0e-6), 0.0)
            gx = float(np.abs(np.diff(l, axis=1)).mean())
            gy = float(np.abs(np.diff(l, axis=0)).mean())
            half = tile // 2
            quadrants = [
                float(l[:half, :half].mean()),
                float(l[:half, half:].mean()),
                float(l[half:, :half].mean()),
                float(l[half:, half:].mean()),
            ]
            rows.append([
                float(block[:, :, 0].mean()),
                float(block[:, :, 1].mean()),
                float(block[:, :, 2].mean()),
                float(l.mean()),
                float(l.std()),
                float(sat.mean()),
                gx,
                gy,
                *quadrants,
            ])
    return [gw, gh, 1], rows


def class_features(class_index: int) -> list[float]:
    return [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]][class_index]


def build_grids() -> tuple[list[dict], dict]:
    grids: list[dict] = []
    metadata: dict = {}

    # Positive synthetic control: two periodic rows (period 3 and constant),
    # one aperiodic row, one period-2 row.
    classes = [0] * (12 * 4)
    for x in range(12):
        classes[x] = x % 3
        classes[12 + x] = 0
        classes[24 + x] = [0, 2, 1, 2, 0, 1, 1, 2, 0, 0, 1, 2][x]
        classes[36 + x] = x % 2
    grids.append({
        "group": "control/periodic_bands",
        "rank": 2,
        "shape": [12, 4, 1],
        "sweep_axis": 0,
        "steps": 3,
        "motif_count": 4,
        "features": [class_features(c) for c in classes],
    })
    shuffled = classes.copy()
    shuffled[0], shuffled[5] = shuffled[5], shuffled[0]
    shuffled[12], shuffled[13] = shuffled[13], shuffled[12]
    grids.append({
        "group": "control/shuffled_bands",
        "rank": 2,
        "shape": [12, 4, 1],
        "sweep_axis": 0,
        "steps": 3,
        "motif_count": 4,
        "features": [class_features(c) for c in shuffled],
    })

    for world, label in WORLDS.items():
        pose_path = Path(
            f"/mnt/storage/opencode/coherence/{label}/observed_span_full/pose_map.json"
        )
        if not pose_path.exists():
            metadata[world] = {"available": False}
            continue
        pose_map = json.loads(pose_path.read_text())
        fit_pairs = [pair for pair in pose_map.get("pairs", []) if not pair.get("heldout")]
        if not fit_pairs:
            metadata[world] = {"available": False}
            continue
        crop = source_crop(Path(fit_pairs[0]["source_path"]))
        metadata[world] = {
            "available": True,
            "fit_views": len(fit_pairs),
            "pose_map_sha256": hashlib.sha256(pose_path.read_bytes()).hexdigest(),
        }
        for tile in TILE_SIZES:
            shape, features = tile_features(crop, tile)
            for motifs in MOTIF_COUNTS:
                grids.append({
                    "group": f"{world}/tile{tile}/k{motifs}",
                    "rank": 2,
                    "shape": shape,
                    "sweep_axis": 0,
                    "steps": STEPS,
                    "motif_count": motifs,
                    "features": features,
                })
    return grids, metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/motif_chart_probe.json"),
    )
    args = parser.parse_args()
    grids, metadata = build_grids()
    input_payload = {"grids": grids}
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = out_dir / "motif_probe_input.json"
    input_path.write_text(json.dumps(input_payload, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="motif_probe_") as td:
        report_path = Path(td) / "probe_out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "motif_probe", "--",
                str(input_path), str(report_path),
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=1200,
        )
        if proc.returncode != 0:
            print(proc.stdout[-2000:], file=sys.stderr)
            print(proc.stderr[-2000:], file=sys.stderr)
            return 1
        raw = json.loads(report_path.read_text())

    by_group = {row["group"]: row for row in raw["grids"]}
    positive = by_group.get("control/periodic_bands", {})
    negative = by_group.get("control/shuffled_bands", {})
    controls = {
        "periodic_bands": {
            "pass": bool(
                not positive.get("refused", True)
                and positive.get("closed_lines", 0) >= 3
                and positive.get("bands", 0) >= 2
                and positive.get("generated_regions", 0) > 0
            ),
            **positive,
        },
        "shuffled_bands": {
            "pass": bool(
                not negative.get("refused", True)
                and negative.get("closed_lines", 99) < positive.get("closed_lines", 0)
            ),
            **negative,
        },
    }
    controls_pass = all(row["pass"] for row in controls.values())
    report = {
        "schema": "rheo-motif-chart-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata,
        "controls": controls,
        "controls_pass": controls_pass,
        "grids": raw["grids"],
        "config": raw["config"],
    }
    report["digest"] = canonical_digest(report)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "controls_pass": controls_pass,
        "digest": report["digest"],
        "out": str(args.out),
        "world_grids": {
            row["group"]: {
                "dictionary": row["dictionary_size"],
                "swept_lines": row["swept_lines"],
                "closed_lines": row["closed_lines"],
                "bands": row["bands"],
                "generated_regions": row["generated_regions"],
                "refused": row["refused"],
            }
            for row in raw["grids"]
            if not row["group"].startswith("control/")
        },
    }, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
