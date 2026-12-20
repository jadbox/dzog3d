#!/usr/bin/env python3
"""E3l structured-support gate probe: normal-spread gate accepts multi-surface
3D charts and refuses flat/near-planar support charts."""
from __future__ import annotations

import hashlib
import json
import struct
import time
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
THRESHOLD = 0.15
SEEDS = {
    "pacman_30": Path("/mnt/storage/opencode/e3h_rebuild/pacman_30/work/holomovement_seed.hseed4"),
    "q2_clean3": Path("/mnt/storage/opencode/e3h_rebuild/q2_clean3/work/holomovement_seed.hseed4"),
}


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def main() -> int:
    worlds = {}
    for world, seed in SEEDS.items():
        data = seed.read_bytes()
        length = struct.unpack_from("<I", data, 8)[0]
        payload = json.loads(data[12 : 12 + length])
        chart = payload["support_splat_charts"][0]
        normals = np.asarray(chart["normals"], dtype=np.float64)
        mean = normals.mean(axis=0)
        covariance = (normals - mean).T @ (normals - mean) / len(normals)
        spread = float(np.sqrt(np.trace(covariance)))
        accepted = spread >= THRESHOLD
        worlds[world] = {
            "points": len(chart["points"]),
            "normal_spread": spread,
            "threshold": THRESHOLD,
            "structured_gate": accepted,
            "expected": world == "q2_clean3",
        }
    pass_controls = all(row["structured_gate"] == row["expected"] for row in worlds.values())
    report = {
        "schema": "rheo-support-splat-gate-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "worlds": worlds,
        "controls_pass": pass_controls,
    }
    report["digest"] = canonical_digest(report)
    out = Path("/mnt/storage/opencode/chart_closure_probe/support_splat_gate_probe.json")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if pass_controls else 1


if __name__ == "__main__":
    raise SystemExit(main())
