#!/usr/bin/env python3
"""Build deterministic inverse negative controls for G4.

From one matched unfolded bundle, emits the four seed/unfold controls
(shuffled motors, flat heat, single-scale seed, observed-only extension),
their seeds/diagnostics under `<out-dir>`, and the manifest consumed by the
held-out and intervention gates. Each control uses the same observed-world
evidence work dir; no control bundle is fitted to held-out poses.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
SCHEMA = "rheo-seed-controls/1"


def run(cmd: list[str], log: Path) -> None:
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    log.write_text(proc.stdout + ("\n" + proc.stderr if proc.stderr else ""))
    if proc.returncode != 0:
        raise RuntimeError(
            f"command failed ({proc.returncode}): {' '.join(cmd)}\n"
            f"{(proc.stderr or proc.stdout)[-800:]}"
        )
    print(f"[ok] {Path(cmd[0]).name} {' '.join(cmd[1:4])}", flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bundle", required=True, help="matched unfolded bundle")
    parser.add_argument("--work", required=True, help="evidence work dir (frames/evidence.json)")
    parser.add_argument("--out-dir", required=True)
    parser.add_argument(
        "--manifest",
        default="/mnt/storage/opencode/truth_closure/seed_controls.json",
    )
    parser.add_argument("--label", default="q2_rtx")
    parser.add_argument("--force", action="store_true", help="regenerate existing artifacts")
    args = parser.parse_args()

    bundle = Path(args.bundle).resolve()
    work = Path(args.work).resolve()
    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    if not GEN.exists():
        print(f"missing {GEN}; build dzog-gen first", file=sys.stderr)
        return 1
    if not bundle.exists() or not (work / "evidence.json").exists():
        print("missing matched bundle or evidence work dir", file=sys.stderr)
        return 1

    def needed(path: Path) -> bool:
        return args.force or not path.exists()

    raw = out / "raw.seed"
    if needed(raw):
        run([str(GEN), "seed", "enfold", str(bundle), str(raw)], out / "raw_seed.log")

    shuffled_seed = out / "shuffled.seed"
    if needed(shuffled_seed):
        run([str(GEN), "seed", "shuffle", str(raw), str(shuffled_seed)], out / "shuffled_seed.log")

    flat_seed = out / "flat.seed"
    if needed(flat_seed):
        run(
            [str(GEN), "seed", "enfold", str(bundle), str(flat_seed), "--flat-heat"],
            out / "flat_seed.log",
        )

    single_seed = out / "single_scale.seed"
    if needed(single_seed):
        run(
            [str(GEN), "seed", "enfold", str(bundle), str(single_seed), "--levels", "1"],
            out / "single_scale_seed.log",
        )

    controls = []
    for name, seed, extra in (
        ("shuffled_motors", shuffled_seed, []),
        ("flat_heat", flat_seed, []),
        ("single_scale", single_seed, []),
        ("observed_only", None, ["--observed-only"]),
    ):
        control_bundle = out / f"{name}.lvl"
        if needed(control_bundle):
            cmd = [str(GEN), "--unfold-scene", str(bundle), str(control_bundle)]
            if seed is not None:
                cmd.extend(["--seed", str(seed)])
            cmd.extend(extra)
            cmd.extend(["--diagnostics", str(out / f"{name}_diag.json")])
            run(cmd, out / f"{name}_unfold.log")
        entry = {
            "name": name,
            "base_label": args.label,
            "matched_bundle": str(bundle),
            "bundle": str(control_bundle.resolve()),
            "work": str(work),
        }
        if seed is not None:
            entry["seed"] = str(seed.resolve())
        controls.append(entry)

    manifest = {
        "schema": SCHEMA,
        "frozen_margin": 0.01,
        "frozen_margins": {"heldout": 0.01, "intervention": 0.5},
        "source_bundle": str(bundle),
        "controls": controls,
    }
    manifest_path = Path(args.manifest)
    manifest_path.parent.mkdir(parents=True, exist_ok=True)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"seed controls manifest: {manifest_path} ({len(controls)} controls)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
