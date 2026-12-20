#!/usr/bin/env python3
"""Cascade field-path parity and emitter-invariance gate (G5)."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
DEMO = ROOT / "target/fast/demo3d"
SCHEMA = "rheo-cascade-parity-gate/1"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/cascade_parity.json")


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_mode(tmp: Path, tag: str) -> dict:
    report = ROOT / "out/demo3d_emitters_report.json"
    if report.exists():
        report.unlink()
    proc = subprocess.run([str(DEMO), "--emitters"], cwd=ROOT,
                          capture_output=True, text=True, timeout=600)
    if proc.returncode != 0:
        raise RuntimeError(f"{tag} emitters failed: {(proc.stderr or proc.stdout)[-400:]}")
    if not report.exists():
        raise RuntimeError(f"{tag}: missing out/demo3d_emitters_report.json")
    out = tmp / tag
    out.mkdir(parents=True, exist_ok=True)
    for name in ("demo3d_emitters.png", "demo3d_emitters_2x.png", "demo3d_emitters_report.json"):
        src = ROOT / "out" / name
        if not src.exists():
            raise RuntimeError(f"{tag}: missing out/{name}")
        shutil.copy2(src, out / name)
    data = json.loads((out / "demo3d_emitters_report.json").read_text())
    data["image_sha256"] = sha(out / "demo3d_emitters.png")
    data["image_2x_sha256"] = sha(out / "demo3d_emitters_2x.png")
    return data


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--tmp", default="/tmp/opencode/cascade_parity_gate")
    parser.add_argument("--baseline", action="store_true")
    args = parser.parse_args()
    tmp = Path(args.tmp)
    tmp.mkdir(parents=True, exist_ok=True)
    field = run_mode(tmp, "field")
    repeat = run_mode(tmp, "repeat")
    a = np.asarray(Image.open(tmp / "field/demo3d_emitters.png").convert("RGB"), dtype=np.int16)
    b = np.asarray(Image.open(tmp / "repeat/demo3d_emitters.png").convert("RGB"), dtype=np.int16)
    if a.shape != b.shape:
        raise RuntimeError(f"shape mismatch field {a.shape} repeat {b.shape}")
    diff = np.abs(a - b).max(axis=2)
    mismatch = int((diff > 2).sum())
    peak = int(diff.max())
    ratio = float(field.get("field_2x_ratio", 0.0))
    field_only = field.get("key_mode") == "field" and "pixel_lights" not in field
    checks = [
        {"label": "single field path edge parity 0 px (>2)", "ok": mismatch == 0,
         "detail": f"mismatch_px={mismatch} peak={peak}"},
        {"label": "field-only transport, no per-pixel key loop", "ok": field_only,
         "detail": f"key_mode={field.get('key_mode')}"},
        {"label": "2x field ratio within 2% of 2.0", "ok": abs(ratio - 2.0) <= 0.04,
         "detail": f"ratio={ratio:.4f}"},
        {"label": "2x pass count invariant", "ok": bool(field.get("bounce_invariant")),
         "detail": f"{field.get('gi_bounces')} -> {field.get('gi_bounces_2x')}"},
        {"label": "p95 <= 16.7 ms", "ok": bool(field.get("p95_gate")),
         "detail": f"p95={field.get('p95_ms')}"},
    ]
    report = {
        "schema": SCHEMA,
        "verdict": "green" if all(c["ok"] for c in checks) else "red",
        "checks": checks,
        "field": field,
        "repeat": repeat,
        "edge_mismatch_px": mismatch,
        "edge_peak_diff": peak,
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(f"cascade parity: {report['verdict']} mismatch_px={mismatch} peak={peak} "
          f"ratio={ratio:.3f} -> {out}")
    if args.baseline:
        return 0
    return 0 if report["verdict"] == "green" else 1


if __name__ == "__main__":
    sys.exit(main())
