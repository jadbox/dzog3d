#!/usr/bin/env python3
"""G7a sub-cell aperture leak gate (measures directional leakage vs coarse scalar)."""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_EXAMPLE = ROOT / "target/fast/examples/aperture_leak"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/aperture_leak.json")
SCHEMA = "rheo-aperture-leak-gate/1"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--example", default=str(DEFAULT_EXAMPLE))
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    args = parser.parse_args()
    example = Path(args.example)
    if not example.exists():
        raise SystemExit(
            f"aperture_leak example not built at {example}; run "
            "cargo build -p rheo-dzog-render --profile fast --example aperture_leak"
        )
    proc = subprocess.run([str(example), "--json"], cwd=ROOT, capture_output=True, text=True)
    if proc.returncode != 0:
        raise SystemExit(f"aperture_leak failed: {proc.stderr.strip() or proc.stdout.strip()}")
    data = json.loads(proc.stdout)
    cpu = data.get("cpu") or {}
    scalar = float(data.get("excess_scalar", 0.0))
    subcell = float(data.get("excess_subcell", 0.0))
    ratio = float(data.get("ratio", 1.0))
    checks = [
        {"label": "CPU directional aperture values exact",
         "ok": bool(data.get("cpu_pass"))
         and abs(float(cpu.get("free_to_hole", -1.0)) - 0.25) <= 1e-6
         and abs(float(cpu.get("hole_to_free", -1.0)) - 1.0) <= 1e-6
         and abs(float(cpu.get("solid_to_hole", -1.0))) <= 1e-6,
         "detail": f"free->hole={cpu.get('free_to_hole')} hole->free={cpu.get('hole_to_free')} solid={cpu.get('solid_to_hole')}"},
        {"label": "support projection counts bound the aperture",
         "ok": data.get("support_counts", {}).get("open") == [224, 1, 31]
         and data.get("support_counts", {}).get("closed") == [224, 0, 32],
         "detail": f"open={data.get('support_counts', {}).get('open')} closed={data.get('support_counts', {}).get('closed')}"},
        {"label": "sub-cell excess is nonzero (hole transmits)",
         "ok": subcell > 0.0,
         "detail": f"excess_subcell={subcell:.6g}"},
        {"label": "sub-cell excess shrinks below half the scalar leak",
         "ok": scalar > 0.0 and ratio <= float(data.get("ratio_threshold", 0.5)),
         "detail": f"excess_scalar={scalar:.6f} excess_subcell={subcell:.6f} ratio={ratio:.6f} <= {data.get('ratio_threshold')}"},
        {"label": "example verdict PASS",
         "ok": bool(data.get("pass")),
         "detail": f"pass={data.get('pass')}"},
    ]
    report = {
        "schema": SCHEMA,
        "verdict": "green" if all(c["ok"] for c in checks) else "red",
        "checks": checks,
        "measurement": data,
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(f"aperture leak gate: {report['verdict']} ratio={ratio:.6f} "
          f"subcell={subcell:.6f} scalar={scalar:.6f} -> {out}")
    return 0 if report["verdict"] == "green" else 1


if __name__ == "__main__":
    sys.exit(main())
