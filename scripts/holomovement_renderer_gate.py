#!/usr/bin/env python3
"""HM5 core pre-space visibility/radiance/material projection gate.

Runs `dzog-gen holomovement-render` over the four canonical observed worlds and
verifies the core projection is finite, preserves observed/inferred region
provenance, and records the classical-limit (zero-contact-step) residual.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target/fast/dzog-gen"
SCHEMA = "rheo-holomovement-renderer-gate/1"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/holomovement_renderer.json")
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


def finite(value) -> bool:
    return isinstance(value, (int, float)) and math.isfinite(float(value))


def validate_row(row: dict) -> tuple[bool, str]:
    if row.get("schema") != "rheo-holomovement-render-projection/1":
        return False, "schema mismatch"
    regions = row.get("regions") or []
    observed = row.get("observed_regions")
    inferred = row.get("inferred_regions")
    if not regions or observed is None or inferred is None:
        return False, "missing regions/provenance counts"
    if observed + inferred != len(regions) or observed <= 0:
        return False, "region provenance counts invalid"
    for key in (
        "visibility_mass",
        "luma_mean",
        "luma_contrast",
        "saturation",
        "material_luma",
        "openness",
        "aperture",
        "region_scale",
        "macro_material_luma",
        "macro_material_chroma",
        "macro_emission_mean",
        "macro_emission_peak",
        "classical_limit_residual",
        "classical_limit_visibility_mass",
        "classical_limit_luma_mean",
        "classical_limit_luma_contrast",
        "classical_limit_saturation",
        "classical_limit_material_luma",
        "classical_limit_openness",
        "classical_limit_aperture",
        "classical_limit_region_scale",
        "classical_limit_macro_material_luma",
        "classical_limit_macro_material_chroma",
        "classical_limit_macro_emission_mean",
        "classical_limit_macro_emission_peak",
    ):
        if not finite(row.get(key)):
            return False, f"non-finite {key}"
    for key in (
        "luma_mean",
        "luma_contrast",
        "saturation",
        "material_luma",
        "openness",
        "aperture",
        "macro_material_luma",
        "macro_material_chroma",
        "macro_emission_mean",
        "macro_emission_peak",
    ):
        if not 0.0 <= float(row[key]) <= 1.0:
            return False, f"{key} outside [0,1]"
    if float(row["region_scale"]) <= 0.0:
        return False, "region_scale must be positive"
    if row["visibility_mass"] <= 0.0 or row["classical_limit_residual"] < 0.0:
        return False, "visibility/residual invalid"
    for region in regions:
        for key in ("visibility", "radiance", "material_luma", "saturation", "contact_support"):
            if not finite(region.get(key)):
                return False, f"region non-finite {key}"
    return True, f"residual={row['classical_limit_residual']:.6f}"


def aggregate(rows: dict) -> dict:
    worlds = {}
    checks = []
    for label, (row, world_sha) in sorted(rows.items()):
        ok, detail = validate_row(row)
        rows_out = {
            "pass": bool(ok),
            "detail": detail,
            "world_sha256": world_sha,
            "regions": len(row.get("regions") or []),
            "observed_regions": row.get("observed_regions"),
            "inferred_regions": row.get("inferred_regions"),
            "visibility_mass": row.get("visibility_mass"),
            "luma_mean": row.get("luma_mean"),
            "luma_contrast": row.get("luma_contrast"),
            "saturation": row.get("saturation"),
            "material_luma": row.get("material_luma"),
            "openness": row.get("openness"),
            "aperture": row.get("aperture"),
            "region_scale": row.get("region_scale"),
            "macro_material_luma": row.get("macro_material_luma"),
            "macro_material_chroma": row.get("macro_material_chroma"),
            "macro_emission_mean": row.get("macro_emission_mean"),
            "macro_emission_peak": row.get("macro_emission_peak"),
            "classical_limit_residual": row.get("classical_limit_residual"),
        }
        worlds[label] = rows_out
        checks.append(bool(ok))
    residual_sum = sum(
        float(row.get("classical_limit_residual", 0.0) or 0.0)
        for row, _world_sha in rows.values()
    )
    verdict = "pass" if checks and all(checks) else "fail"
    return {
        "verdict": verdict,
        "pass": verdict == "pass",
        "worlds": worlds,
        "aggregate_classical_limit_residual": residual_sum / max(len(rows), 1),
        "digest": hashlib.sha256(
            json.dumps(worlds, sort_keys=True, separators=(",", ":")).encode()
        ).hexdigest(),
    }


def self_test() -> int:
    good = {
        "schema": "rheo-holomovement-render-projection/1",
        "observed_regions": 1,
        "inferred_regions": 1,
        "regions": [
            {"visibility": 0.5, "radiance": 0.1, "material_luma": 0.4, "saturation": 0.3, "contact_support": 0.1},
            {"visibility": 0.5, "radiance": 0.2, "material_luma": 0.6, "saturation": 0.4, "contact_support": 0.2},
        ],
        "visibility_mass": 1.0,
        "luma_mean": 0.4,
        "luma_contrast": 0.2,
        "saturation": 0.35,
        "material_luma": 0.5,
        "openness": 0.2,
        "aperture": 0.15,
        "region_scale": 1.0,
        "macro_material_luma": 0.5,
        "macro_material_chroma": 0.2,
        "macro_emission_mean": 0.05,
        "macro_emission_peak": 0.3,
        "classical_limit_residual": 0.01,
        "classical_limit_visibility_mass": 1.0,
        "classical_limit_luma_mean": 0.4,
        "classical_limit_luma_contrast": 0.2,
        "classical_limit_saturation": 0.35,
        "classical_limit_material_luma": 0.5,
        "classical_limit_openness": 0.2,
        "classical_limit_aperture": 0.15,
        "classical_limit_region_scale": 1.0,
        "classical_limit_macro_material_luma": 0.5,
        "classical_limit_macro_material_chroma": 0.2,
        "classical_limit_macro_emission_mean": 0.05,
        "classical_limit_macro_emission_peak": 0.3,
    }
    report = aggregate({"a": (good, "x")})
    bad = dict(good)
    bad["observed_regions"] = 0
    if not report["pass"] or aggregate({"a": (bad, "x")})["pass"]:
        print("holomovement renderer gate self-test failed")
        return 1
    print("holomovement renderer gate self-test passed")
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
    tmp = Path("/tmp/opencode/holomovement_renderer_gate")
    tmp.mkdir(parents=True, exist_ok=True)
    rows = {}
    for label, world_path in WORLDS.items():
        world = Path(world_path)
        if not world.exists():
            print(f"missing canonical observed world: {world}", file=sys.stderr)
            return 2
        out = tmp / f"{label}.json"
        proc = subprocess.run(
            [str(BIN), "holomovement-render", str(world), str(out)],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        if proc.returncode != 0:
            print(f"{label}: holomovement-render failed: {proc.stderr.strip()}", file=sys.stderr)
            return 2
        rows[label] = (json.loads(out.read_text()), sha256(world))
    report = aggregate(rows)
    report["schema"] = SCHEMA
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2) + "\n")
    print(
        f"holomovement renderer gate: {report['verdict']} "
        f"residual={report['aggregate_classical_limit_residual']:.6f} "
        f"digest={report['digest'][:12]} -> {out_path}"
    )
    for label, row in sorted(report["worlds"].items()):
        print(
            f"  {label}: regions={row['regions']} observed={row['observed_regions']} "
            f"inferred={row['inferred_regions']} luma={row['luma_mean']:.4f} "
            f"residual={row['classical_limit_residual']:.6f} pass={row['pass']}"
        )
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
