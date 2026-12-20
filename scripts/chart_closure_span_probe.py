#!/usr/bin/env python3
"""Measure AxisClosure on real observed-span local fields and controls.

Extracts fit/holdout series from canonical observed-span source views:

* spatial rows of the certified 320x180 world crop (fit = left 240 columns,
  holdout = right 80 columns);
* temporal 15-channel appearance features over the fit/holdout OBSV view
  sequence.

The compiled core `rheo-holomovement` example runs the actual closure law and
emits per-group periodic/order/refusal counts plus holdout errors against the
persistence control. Synthetic linear/periodic positive controls and a
shuffled-order negative control validate the harness itself.

Usage:
  python3 scripts/chart_closure_span_probe.py \
      --out /mnt/storage/opencode/chart_closure_probe/span_probe.json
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


def frame_features(array: np.ndarray) -> list[float]:
    a = np.asarray(
        Image.fromarray(np.clip(array * 255.0, 0, 255).astype(np.uint8)).resize(
            (32, 18), Image.Resampling.BOX
        ),
        dtype=np.float64,
    ) / 255.0
    luma = 0.2126 * a[:, :, 0] + 0.7152 * a[:, :, 1] + 0.0722 * a[:, :, 2]
    high = a.max(axis=2)
    low = a.min(axis=2)
    sat = np.where(high > 1.0e-6, (high - low) / np.maximum(high, 1.0e-6), 0.0)
    gx = float(np.abs(np.diff(luma, axis=1)).mean())
    gy = float(np.abs(np.diff(luma, axis=0)).mean())
    features = [
        float(a[:, :, 0].mean()),
        float(a[:, :, 1].mean()),
        float(a[:, :, 2].mean()),
        float(luma.mean()),
        float(luma.std()),
        float(sat.mean()),
        gx,
        gy,
        float(np.percentile(luma, 90)),
        float(np.percentile(luma, 10)),
    ]
    for by in range(3):
        for bx in range(3):
            features.append(float(luma[by * 6 : (by + 1) * 6, bx * 11 : (bx + 1) * 11].mean()))
    return features


def build_series() -> tuple[list[dict], dict]:
    series: list[dict] = []
    metadata: dict = {}

    # Harness controls.
    linear = [1.0 + 2.0 * i for i in range(14)]
    series.append({
        "label": "control/linear", "group": "control/linear",
        "fit": linear[:10], "holdout": linear[10:],
    })
    periodic_one = [1.0, -1.0, 0.5, -0.5]
    periodic_fit = periodic_one * 3
    periodic_holdout = periodic_one * 1
    series.append({
        "label": "control/periodic", "group": "control/periodic",
        "fit": periodic_fit, "holdout": periodic_holdout,
    })
    shuffled = periodic_fit.copy()
    rng = np.random.default_rng(20261220)
    rng.shuffle(shuffled)
    series.append({
        "label": "control/shuffled_periodic", "group": "control/shuffled_periodic",
        "fit": shuffled, "holdout": periodic_holdout,
    })

    for world, label in WORLDS.items():
        pose_path = Path(
            f"/mnt/storage/opencode/coherence/{label}/observed_span_full/pose_map.json"
        )
        if not pose_path.exists():
            metadata[world] = {"available": False}
            continue
        pose_map = json.loads(pose_path.read_text())
        pairs = pose_map.get("pairs", [])
        fit_pairs = [pair for pair in pairs if not pair.get("heldout")]
        holdout_pairs = [pair for pair in pairs if pair.get("heldout")]
        metadata[world] = {
            "available": True,
            "fit_views": len(fit_pairs),
            "holdout_views": len(holdout_pairs),
            "pose_map_sha256": hashlib.sha256(pose_path.read_bytes()).hexdigest(),
        }
        if fit_pairs:
            crop = source_crop(Path(fit_pairs[0]["source_path"]))
            fit_width = int(sf.CROP_W * 0.75)
            group = f"{world}/spatial_rows"
            for y in range(sf.CROP_H):
                for channel in range(3):
                    series.append({
                        "label": f"{group}/y{y}/c{channel}",
                        "group": group,
                        "fit": crop[y, :fit_width, channel].tolist(),
                        "holdout": crop[y, fit_width:, channel].tolist(),
                    })
        if fit_pairs and holdout_pairs:
            fit_features = [frame_features(source_crop(Path(p["source_path"]))) for p in fit_pairs]
            holdout_features = [
                frame_features(source_crop(Path(p["source_path"]))) for p in holdout_pairs
            ]
            group = f"{world}/temporal_views"
            for channel in range(len(fit_features[0])):
                series.append({
                    "label": f"{group}/c{channel}",
                    "group": group,
                    "fit": [row[channel] for row in fit_features],
                    "holdout": [row[channel] for row in holdout_features],
                })
    return series, metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/span_probe.json"),
    )
    parser.add_argument("--input-json")
    args = parser.parse_args()

    series, metadata = build_series()
    payload = {"series": series}
    out_dir = args.out.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    input_path = Path(args.input_json) if args.input_json else out_dir / "probe_input.json"
    input_path.write_text(json.dumps(payload, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="closure_probe_") as td:
        report_path = Path(td) / "probe_out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "closure_probe", "--",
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
        raw_report = json.loads(report_path.read_text())

    groups = {row["group"]: row for row in raw_report["groups"]}
    controls = {}
    for name in ("control/linear", "control/periodic"):
        row = groups.get(name, {})
        controls[name] = {
            "pass": bool(row.get("closed") == 1 and row.get("improved_series") == 1),
            **row,
        }
    shuffled_row = groups.get("control/shuffled_periodic", {})
    controls["control/shuffled_periodic"] = {
        "pass": bool(shuffled_row.get("improved_series", 0) == 0),
        **shuffled_row,
    }
    controls_pass = all(row["pass"] for row in controls.values())
    report = {
        "schema": "rheo-chart-closure-span-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata,
        "controls": controls,
        "controls_pass": controls_pass,
        "groups": raw_report["groups"],
        "config": raw_report["config"],
    }
    report["digest"] = canonical_digest(report)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    compact = {
        "controls_pass": controls_pass,
        "digest": report["digest"],
        "out": str(args.out),
        "world_groups": {
            row["group"]: {
                "series": row["series"],
                "closed": row["closed"],
                "periodic": row["periodic"],
                "order": row["order"],
                "refused": row["refused"],
                "improved_series": row["improved_series"],
                "refusals": row["refusals"],
            }
            for row in raw_report["groups"]
            if not row["group"].startswith("control/")
        },
    }
    print(json.dumps(compact, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
