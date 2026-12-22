#!/usr/bin/env python3
"""Build deterministic inverse negative controls for G4.

From one matched unfolded bundle, emits the four seed/unfold controls
(shuffled motors, flat heat, single-scale flat-heat seed, observed-only
extension), their seeds/diagnostics under `<out-dir>`, and the manifest
consumed by the held-out and intervention gates. Each control uses the same
observed-world evidence work dir; no control bundle is fitted to held-out
poses.

Manifest v2 records each control's evaluation contract: `seed_ablation`
controls must lose the held-out gap by the frozen margin, while
`observed_only` is a scope guard checked for non-superiority and observed-only
diagnostics. The declared `eval_env` uses the inferred Holon start path
(`RHEO_HOLON_START=1`) for matched and control when OBSV pose binding is
active; the unbound default gate keeps observed playback.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
SCHEMA = "rheo-seed-controls/2"
HELDOUT_MARGIN = 0.01
INTERVENTION_MARGIN = 0.5
EVAL_ENV = {"RHEO_HOLON_START": "1"}
SINGLE_SCALE_FLAGS = ("--levels", "1", "--flat-heat")
SEED_ABLATION_POLICY = {"mode": "superiority", "required_margin": HELDOUT_MARGIN}
SCOPE_GUARD_POLICY = {
    "mode": "non_superiority",
    "required_margin": 0.0,
    "diagnostics": {
        "regions.inferred": 0,
        "projection.projection_path": "observed_only",
        "seed.observed_only": True,
    },
}
CONTROL_STEMS = {
    "shuffled_motors": "shuffled",
    "flat_heat": "flat",
    "single_scale": "single_scale",
    "observed_only": "observed_only",
}
CONTROL_SPECS = (
    ("shuffled_motors", "shuffled", "seed_ablation", "shuffled_motors",
     SEED_ABLATION_POLICY, ()),
    ("flat_heat", "flat", "seed_ablation", "flat_heat",
     SEED_ABLATION_POLICY, ()),
    ("single_scale", "single_scale", "seed_ablation", "single_scale_flat_heat",
     SEED_ABLATION_POLICY, ()),
    ("observed_only", None, "scope_guard", "observed_only",
     SCOPE_GUARD_POLICY, ("--observed-only",)),
)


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
            [str(GEN), "seed", "enfold", str(bundle), str(single_seed), *SINGLE_SCALE_FLAGS],
            out / "single_scale_seed.log",
        )

    seeds = {
        "shuffled": shuffled_seed,
        "flat": flat_seed,
        "single_scale": single_seed,
    }
    controls = []
    for name, seed_key, kind, ablation, check_policy, extra in CONTROL_SPECS:
        seed = seeds.get(seed_key) if seed_key is not None else None
        stem = CONTROL_STEMS[name]
        control_bundle = out / f"{stem}.lvl"
        diag_path = out / f"{stem}_diag.json"
        if needed(control_bundle) or needed(diag_path):
            cmd = [str(GEN), "--unfold-scene", str(bundle), str(control_bundle)]
            if seed is not None:
                cmd.extend(["--seed", str(seed)])
            cmd.extend(extra)
            cmd.extend(["--diagnostics", str(diag_path)])
            run(cmd, out / f"{stem}_unfold.log")
        entry = {
            "name": name,
            "kind": kind,
            "ablation": ablation,
            "base_label": args.label,
            "matched_bundle": str(bundle),
            "bundle": str(control_bundle.resolve()),
            "work": str(work),
            "eval_env": dict(EVAL_ENV),
            "diagnostics": str(diag_path.resolve()),
            "check_policy": check_policy,
        }
        if seed is not None:
            entry["seed"] = str(seed.resolve())
        controls.append(entry)

    manifest = {
        "schema": SCHEMA,
        "frozen_margin": HELDOUT_MARGIN,
        "frozen_margins": {"heldout": HELDOUT_MARGIN, "intervention": INTERVENTION_MARGIN},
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
