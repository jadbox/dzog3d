#!/usr/bin/env python3
"""G7b floor-wall GI band gate (boundary-flux fill and temporal spike)."""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_EXAMPLE = ROOT / "target/fast/examples/floor_wall_band"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/floor_wall_band.json")
SCHEMA = "rheo-floor-wall-band-gate/1"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--example", default=str(DEFAULT_EXAMPLE))
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    args = parser.parse_args()
    example = Path(args.example)
    if not example.exists():
        raise SystemExit(
            f"floor_wall_band example not built at {example}; run "
            "cargo build -p rheo-dzog-render --profile fast --example floor_wall_band"
        )
    proc = subprocess.run([str(example), "--json"], cwd=ROOT, capture_output=True, text=True)
    if proc.returncode != 0:
        raise SystemExit(
            f"floor_wall_band failed: {proc.stderr.strip() or proc.stdout.strip()}"
        )
    data = json.loads(proc.stdout)
    thresholds = data.get("thresholds") or {}
    frame_max = float(thresholds.get("frame_ratio_max", 1.0))
    base_min = float(thresholds.get("base_flux_ratio_min", 0.75))
    checks = []
    for renderer in ("dense", "sparse"):
        row = data.get(renderer) or {}
        frame_ratio = float(row.get("frame_ratio", 1.0e9))
        base_ratio = float(row.get("base_flux_ratio", -1.0))
        gi_mid = float(row.get("gi_mid_contribution", 0.0))
        gi_base = float(row.get("gi_base_contribution", 0.0))
        checks.extend([
            {
                "label": f"{renderer}: GI flux reaches wall base (junction band removed)",
                "ok": gi_mid > 0.0 and gi_base > 0.0 and base_ratio >= base_min,
                "detail": f"gi_mid={gi_mid:.4f} gi_base={gi_base:.4f} "
                          f"base_ratio={base_ratio:.4f} >= {base_min:.3f}",
            },
            {
                "label": f"{renderer}: smooth walk frame diff falls to field0 floor",
                "ok": frame_ratio <= frame_max,
                "detail": f"gi_on={row.get('gi_on_max_frame_diff')} "
                          f"field0={row.get('field0_max_frame_diff')} "
                          f"ratio={frame_ratio:.4f} <= {frame_max:.3f}",
            },
            {
                "label": f"{renderer}: junction row and positive GI flux measured",
                "ok": int(row.get("junction_row", 0)) > 0
                and float(row.get("gi_on_mean_luma", 0.0)) > 0.0
                and float(row.get("field0_mean_luma", 0.0)) > 0.0,
                "detail": f"junction_row={row.get('junction_row')} "
                          f"mean_luma gi={row.get('gi_on_mean_luma')} "
                          f"field0={row.get('field0_mean_luma')}",
            },
        ])
    checks.append({
        "label": "example verdict PASS",
        "ok": bool(data.get("pass")),
        "detail": f"pass={data.get('pass')}",
    })
    report = {
        "schema": SCHEMA,
        "verdict": "green" if all(c["ok"] for c in checks) else "red",
        "checks": checks,
        "measurement": data,
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    dense = data.get("dense") or {}
    sparse = data.get("sparse") or {}
    print(
        f"floor-wall band gate: {report['verdict']} dense frame_ratio={dense.get('frame_ratio', float('nan')):.4f} "
        f"base_flux_ratio={dense.get('base_flux_ratio', float('nan')):.4f} | "
        f"sparse frame_ratio={sparse.get('frame_ratio', float('nan')):.4f} "
        f"base_flux_ratio={sparse.get('base_flux_ratio', float('nan')):.4f} -> {out}"
    )
    return 0 if report["verdict"] == "green" else 1


if __name__ == "__main__":
    sys.exit(main())
