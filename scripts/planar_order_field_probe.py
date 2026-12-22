#!/usr/bin/env python3
"""Bounded planar order/contact-global sandbox after E2e rejection.

Fits a global 2D bandlimited (cosine mode) field on fit columns and extends
held-out columns per row; compares against persistence, row mean, shuffled
association and reversed rows on the E2d appearance48 grids.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import time
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_IN = Path("/mnt/storage/opencode/chart_closure_probe/local_pattern_holdout_input.json")
DEFAULT_OUT = Path("/mnt/storage/opencode/chart_closure_probe/planar_order_field_probe.json")


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def basis(x_vals, y_vals, q, r):
    return np.cos(np.pi * q * x_vals) * np.cos(np.pi * r * y_vals)


def design_matrix(width, height, xs, q_max, r_max):
    rows = []
    for y in range(height):
        yn = y / max(height - 1, 1)
        for x in xs:
            xn = x / max(width - 1, 1)
            rows.append([basis(xn, yn, q, r) for q in range(q_max + 1) for r in range(r_max + 1)])
    return np.asarray(rows, dtype=np.float64)


def fit_predict(features, fit_width, q_max, r_max, ridge=1.0e-6):
    height, width, dim = features.shape
    xs_fit = np.arange(fit_width)
    xs_hold = np.arange(fit_width, width)
    a_fit = design_matrix(width, height, xs_fit, q_max, r_max)
    a_hold = design_matrix(width, height, xs_hold, q_max, r_max)
    y_fit = features[:, :fit_width, :].reshape(height * fit_width, dim)
    gram = a_fit.T @ a_fit + ridge * np.eye(a_fit.shape[1])
    coeff = np.linalg.solve(gram, a_fit.T @ y_fit)
    pred = (a_hold @ coeff).reshape(height, width - fit_width, dim)
    return pred


def shuffle_rows(features, fit_width, seed=7):
    rng = np.random.default_rng(seed)
    out = features.copy()
    for y in range(features.shape[0]):
        perm = rng.permutation(fit_width)
        out[y, :fit_width] = features[y, perm]
    return out


def evaluate(features, fit_width):
    height, width, dim = features.shape
    hold = features[:, fit_width:, :]
    inner_fit = int(fit_width * 0.8)
    # Inner-select global mode rank on fit columns only.
    best = None
    for q_max, r_max in [(2, 2), (4, 2), (6, 3), (8, 4)]:
        pred_inner = fit_predict(features[:, :fit_width], inner_fit, q_max, r_max)
        truth_inner = features[:, inner_fit:fit_width]
        error = float(np.abs(pred_inner - truth_inner).mean())
        if best is None or error < best[0]:
            best = (error, q_max, r_max)
    _, q_max, r_max = best
    candidate = fit_predict(features, fit_width, q_max, r_max)
    persistence = np.repeat(features[:, fit_width - 1 : fit_width, :], width - fit_width, axis=1)
    mean = np.repeat(features[:, :fit_width, :].mean(axis=1, keepdims=True), width - fit_width, axis=1)
    shuffled_full = features.copy()
    shuffled_full[:, :fit_width] = shuffle_rows(features[:, :fit_width], fit_width)
    shuffled_pred = fit_predict(shuffled_full, fit_width, q_max, r_max)
    reversed_full = features.copy()
    reversed_full[:, :fit_width] = features[::-1, :fit_width]
    reversed_pred = fit_predict(reversed_full, fit_width, q_max, r_max)
    errors = {
        "candidate": float(np.abs(candidate - hold).mean()),
        "persistence": float(np.abs(persistence - hold).mean()),
        "row_mean": float(np.abs(mean - hold).mean()),
        "shuffled": float(np.abs(shuffled_pred - hold).mean()),
        "reversed": float(np.abs(reversed_pred - hold).mean()),
    }
    return errors, q_max, r_max


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--input", type=Path, default=DEFAULT_IN)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    args = parser.parse_args()
    payload = json.loads(args.input.read_text())
    grids = [g for g in payload["grids"] if not g["group"].startswith("control/")]
    # Synthetic low-frequency control.
    synthetic = {
        "group": "control/global_cosine",
        "shape": [20, 8, 1],
        "fit_extent": 15,
        "features": [],
    }
    for y in range(8):
        for x in range(20):
            v = [
                0.5 + 0.3 * np.cos(np.pi * x / 19) * np.cos(np.pi * y / 7),
                0.4 + 0.2 * np.cos(np.pi * x / 19),
            ]
            synthetic["features"].append(v)
    controls = {}
    agg = {}
    for grid in [synthetic]:
        width, height, _ = grid["shape"]
        features = np.asarray(grid["features"], dtype=np.float64).reshape(height, width, -1)
        errors, q_max, r_max = evaluate(features, grid["fit_extent"])
        controls[grid["group"]] = {
            "pass": bool(
                errors["candidate"] < 1.0e-3
                and errors["candidate"] < errors["persistence"]
                and errors["candidate"] < errors["row_mean"]
                and errors["candidate"] < errors["shuffled"]
                and errors["candidate"] < errors["reversed"]
            ),
            "q_max": q_max, "r_max": r_max, **errors,
        }
    for grid in grids:
        width, height, _ = grid["shape"]
        features = np.asarray(grid["features"], dtype=np.float64).reshape(height, width, -1)
        errors, q_max, r_max = evaluate(features, grid["fit_extent"])
        world, view, tile, rep = grid["group"].split("/")
        key = f"{world}/{tile}/{rep}"
        c = width * height
        a = agg.setdefault(key, {"grids": 0, "cells": 0, **{k: 0.0 for k in errors},
                                 "impP": 0, "impM": 0, "impS": 0, "impV": 0})
        a["grids"] += 1; a["cells"] += c
        for name in errors:
            a[name] += errors[name] * c
        a["impP"] += int(errors["candidate"] < errors["persistence"])
        a["impM"] += int(errors["candidate"] < errors["row_mean"])
        a["impS"] += int(errors["candidate"] < errors["shuffled"])
        a["impV"] += int(errors["candidate"] < errors["reversed"])
    for a in agg.values():
        cells = max(a["cells"], 1)
        for name in ("candidate", "persistence", "row_mean", "shuffled", "reversed"):
            a[name] = round(a[name] / cells, 5)
        del a["cells"]
    report = {
        "schema": "rheo-planar-order-field-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "controls": controls,
        "controls_pass": all(row["pass"] for row in controls.values()),
        "aggregates": dict(sorted(agg.items())),
    }
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "controls_pass": report["controls_pass"],
        "digest": report["digest"],
        "out": str(args.out),
        "aggregates": {k: {kk: v[kk] for kk in ("candidate", "persistence", "row_mean", "shuffled", "reversed", "impP", "impM", "impS", "impV", "grids")} for k, v in agg.items()},
    }, indent=2))
    return 0 if report["controls_pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
