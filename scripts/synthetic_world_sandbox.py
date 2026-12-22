#!/usr/bin/env python3
"""Run the synthetic unified contact/order/beable sandbox and seal its digest."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/synthetic_world_sandbox.json"),
    )
    args = parser.parse_args()
    proc = subprocess.run(
        [
            "cargo", "run", "--profile", "fast", "--quiet",
            "-p", "rheo-holomovement", "--example", "synthetic_world_sandbox",
        ],
        cwd=ROOT, capture_output=True, text=True, timeout=600,
    )
    if proc.returncode != 0:
        print(proc.stderr[-2000:], file=sys.stderr)
        return 1
    report = json.loads(proc.stdout)
    report["created"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "pass": report["pass"],
        "planar_pass": report["planar_pass"],
        "perspective_pass": report["perspective_pass"],
        "planar_candidate": report["planar_eval"]["candidate_error"],
        "perspective_candidate": report["perspective_eval"]["candidate_error"],
        "branch_delta": report["shared_present"]["branch_delta_l1"],
        "asset_periodic": report["periodic_level_asset"]["periodic"],
        "digest": report["digest"],
        "out": str(args.out),
    }, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
