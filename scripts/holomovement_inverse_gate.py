#!/usr/bin/env python3
"""HM6 held-out inverse-enfolder panel on canonical source-derived worlds.

Runs `dzog-gen holomovement-gate` on the four canonical `observed_world.json`
records. The core TemporalEnfolder predicts held-out frame p-sets from the
previous observed region; the frozen baseline is the global closure mean and
the negative control is a held-out frame shuffle. Reports per-domain errors,
improvement, seed digest and a semantic digest. No scalar promotion override.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target/fast/dzog-gen"
SCHEMA = "rheo-holomovement-inverse-gate/1"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/holomovement_inverse.json")
WORLDS = {
    "q2_rtx": "/mnt/storage/opencode/world_build/q2_clean3/observed_world.json",
    "wolf30_501": "/mnt/storage/opencode/world_build/wolf30_501/observed_world.json",
    "doom2_238": "/mnt/storage/opencode/world_build/doom2_238/observed_world.json",
    "raptor_124": "/mnt/storage/opencode/world_build/raptor_124/observed_world.json",
    "smb3_90": "/mnt/storage/opencode/world_build/smb3_90/observed_world.json",
    "pacman_30": "/mnt/storage/opencode/world_build/pacman_30/observed_world.json",
}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with Path(path).open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def semantic_digest(worlds: dict) -> str:
    payload = json.dumps(worlds, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(payload.encode()).hexdigest()


def aggregate(world_rows: dict) -> dict:
    checks = []
    for label, row in sorted(world_rows.items()):
        passed = (
            row.get("candidate_error", 1e9) < row.get("baseline_global_error", 0.0)
            and row.get("candidate_error", 1e9)
            <= row.get("persistence_control_error", 0.0) + 1e-12
            and row.get("candidate_error", 1e9) < row.get("shuffled_control_error", 0.0)
            and row.get("candidate_order_error", 1e9) < row.get("baseline_order_error", 0.0)
            and row.get("candidate_order_error", 1e9)
            < row.get("shuffled_order_error", 0.0)
            and row.get("improvement", -1e9) > 0.0
        )
        row["pass"] = bool(passed)
        checks.append(passed)
    improvements = [row.get("improvement", 0.0) for row in world_rows.values()]
    aggregate_gap = sum(improvements) / len(improvements) if improvements else 0.0
    verdict = "pass" if checks and all(checks) and aggregate_gap > 0.0 else "fail"
    return {
        "verdict": verdict,
        "pass": verdict == "pass",
        "worlds": world_rows,
        "aggregate_improvement": aggregate_gap,
        "digest": semantic_digest(world_rows),
    }


def self_test() -> int:
    good = aggregate(
        {
            "a": {
                "baseline_global_error": 0.10,
                "candidate_error": 0.05,
                "persistence_control_error": 0.07,
                "shuffled_control_error": 0.12,
                "baseline_order_error": 0.10,
                "candidate_order_error": 0.05,
                "shuffled_order_error": 0.12,
                "improvement": 0.05,
            }
        }
    )
    bad_shuffled = aggregate(
        {
            "a": {
                "baseline_global_error": 0.10,
                "candidate_error": 0.05,
                "persistence_control_error": 0.07,
                "shuffled_control_error": 0.04,
                "baseline_order_error": 0.10,
                "candidate_order_error": 0.05,
                "shuffled_order_error": 0.12,
                "improvement": 0.05,
            }
        }
    )
    bad_persistence = aggregate(
        {
            "a": {
                "baseline_global_error": 0.10,
                "candidate_error": 0.05,
                "persistence_control_error": 0.04,
                "shuffled_control_error": 0.12,
                "baseline_order_error": 0.10,
                "candidate_order_error": 0.05,
                "shuffled_order_error": 0.12,
                "improvement": 0.05,
            }
        }
    )
    if not good["pass"] or bad_shuffled["pass"] or bad_persistence["pass"]:
        print("holomovement inverse gate self-test failed")
        return 1
    print("holomovement inverse gate self-test passed")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not BIN.exists():
        print(f"missing {BIN}; build dzog-gen first", file=sys.stderr)
        return 2
    worlds = {}
    tmp_dir = Path("/tmp/opencode/holomovement_inverse_gate")
    tmp_dir.mkdir(parents=True, exist_ok=True)
    for label, world_path in WORLDS.items():
        world = Path(world_path)
        if not world.exists():
            print(f"missing canonical observed world: {world}", file=sys.stderr)
            return 2
        out = tmp_dir / f"{label}.json"
        proc = subprocess.run(
            [str(BIN), "holomovement-gate", str(world), str(out)],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        if proc.returncode != 0:
            print(f"{label}: dzog-gen holomovement-gate failed: {proc.stderr.strip()}", file=sys.stderr)
            return 2
        row = json.loads(out.read_text())
        row["world_sha256"] = sha256(world)
        worlds[label] = row
    report = aggregate(worlds)
    report["schema"] = SCHEMA
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2) + "\n")
    print(
        f"holomovement inverse gate: {report['verdict']} "
        f"aggregate_improvement={report['aggregate_improvement']:.5f} "
        f"digest={report['digest'][:12]} -> {out_path}"
    )
    for label, row in sorted(report["worlds"].items()):
        print(
            f"  {label}: baseline={row['baseline_global_error']:.5f} "
            f"candidate={row['candidate_error']:.5f} "
            f"control={row['shuffled_control_error']:.5f} "
            f"alpha={row['alpha']:.2f} heldout={row['heldout_transitions']} pass={row['pass']}"
        )
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
