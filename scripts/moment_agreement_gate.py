#!/usr/bin/env python3
"""B4 moment agreement gate against the same-support reference flux oracle.

Runs `dzog-gen seed agreement <seed> --json` on the fixed Wolf and Q2 seeds,
extracting the `implicate` seed section from their bundles when needed. Fails
on incomplete/non-finite measurement, missing moments, or a verdict that does
not match its declared tolerance. Retained analytic moments are a lawful
verdict: they are recorded in the report, never silently dropped.
"""
from __future__ import annotations

import argparse
import io
import json
import math
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def extract_seed(source: Path, destination: Path) -> None:
    data = source.read_bytes()
    if data[:4] == b"SEED":
        destination.write_bytes(data)
        return
    if data[:4] != b"RHEB":
        raise SystemExit(f"{source}: not a SEED or RHEB container")
    manifest_len = struct.unpack_from("<I", data, 8)[0]
    manifest_offset = struct.unpack_from("<Q", data, 12)[0]
    manifest = json.loads(data[manifest_offset : manifest_offset + manifest_len])
    sections = manifest.get("sections", [])
    section = next((s for s in sections if s.get("name") == "implicate"), None)
    if section is None:
        raise SystemExit(f"{source}: no `implicate` seed section")
    offset = int(section["offset"])
    length = int(section["length"])
    stored = int(section.get("stored_length", length))
    payload = data[offset : offset + stored]
    if section.get("codec") == "zstd":
        import zstandard

        with zstandard.ZstdDecompressor().stream_reader(io.BytesIO(payload)) as reader:
            payload = reader.read()
    destination.write_bytes(payload)


def run_fixture(gen: Path, name: str, source: Path, temp: Path) -> dict:
    if not source.exists():
        raise SystemExit(f"{name}: fixed fixture not found at {source}")
    seed_path = temp / f"{name}.seed"
    extract_seed(source, seed_path)
    result = subprocess.run(
        [str(gen), "seed", "agreement", str(seed_path), "--json"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(f"{name}: dzog-gen failed: {result.stderr.strip()}")
    report = json.loads(result.stdout)
    moments = report.get("moments", [])
    kinds = {moment.get("kind") for moment in moments}
    expected = {
        "contact_ao",
        "aerial_haze",
        "material_form_reflectance",
        "sky_ambient",
        "luminaire_flux",
    }
    if kinds != expected or len(moments) != len(expected):
        raise SystemExit(f"{name}: incomplete moment records: {sorted(kinds)}")
    if not report.get("probes") or report.get("probes") != len(report.get("reference_samples", [])):
        raise SystemExit(f"{name}: probe/reference sample mismatch")
    image_dims = report.get("image_dims")
    if (
        not isinstance(image_dims, list)
        or len(image_dims) != 2
        or image_dims[0] * image_dims[1] != report.get("probes")
    ):
        raise SystemExit(f"{name}: probe image dims do not match probes")
    full_dims = report.get("full_image_dims")
    full_hits = report.get("full_image_hits")
    if (
        not isinstance(full_dims, list)
        or len(full_dims) != 2
        or full_dims[0] <= 0
        or full_dims[1] <= 0
        or not isinstance(full_hits, int)
        or not (0 < full_hits <= full_dims[0] * full_dims[1])
    ):
        raise SystemExit(f"{name}: invalid full-resolution image measurement")
    for moment in moments:
        tolerance = moment.get("tolerance")
        error = moment.get("error")
        image_max = moment.get("image_max_error")
        full_mae = moment.get("full_image_mae")
        full_max = moment.get("full_image_max_error")
        temporal = moment.get("temporal_error")
        temporal_tolerance = moment.get("temporal_tolerance")
        bias = moment.get("energy_bias")
        if not isinstance(tolerance, (int, float)) or not (tolerance > 0):
            raise SystemExit(f"{name}: bad tolerance for {moment.get('kind')}")
        if not isinstance(error, (int, float)) or not (error >= 0):
            raise SystemExit(f"{name}: bad error for {moment.get('kind')}")
        if not isinstance(image_max, (int, float)) or not (image_max >= 0):
            raise SystemExit(f"{name}: bad image_max_error for {moment.get('kind')}")
        if not isinstance(full_mae, (int, float)) or not (full_mae >= 0):
            raise SystemExit(f"{name}: bad full_image_mae for {moment.get('kind')}")
        if not isinstance(full_max, (int, float)) or not (full_max >= 0):
            raise SystemExit(f"{name}: bad full_image_max_error for {moment.get('kind')}")
        if not isinstance(temporal, (int, float)) or not (temporal >= 0):
            raise SystemExit(f"{name}: bad temporal_error for {moment.get('kind')}")
        if not isinstance(temporal_tolerance, (int, float)) or not (temporal_tolerance > 0):
            raise SystemExit(f"{name}: bad temporal_tolerance for {moment.get('kind')}")
        if not isinstance(bias, (int, float)):
            raise SystemExit(f"{name}: bad bias for {moment.get('kind')}")
        expected_verdict = (
            "agrees"
            if error <= tolerance and temporal <= temporal_tolerance
            else "retain_analytic"
        )
        if moment.get("verdict") != expected_verdict:
            raise SystemExit(f"{name}: verdict/tolerance mismatch for {moment.get('kind')}")
        for key in (
            "analytic_ms_p50",
            "analytic_ms_p95",
            "reference_ms_p50",
            "reference_ms_p95",
        ):
            value = moment.get(key)
            if not isinstance(value, (int, float)) or not (value >= 0):
                raise SystemExit(f"{name}: bad timing {key} for {moment.get('kind')}")
    return report


def run_gpu_parity(example: Path) -> dict:
    if not example.exists():
        raise SystemExit(
            f"GPU cascade parity example not built at {example}; run "
            "cargo build -p rheo-dzog-render --profile fast --example gpu_cascade_parity"
        )
    result = subprocess.run([str(example), "--json"], cwd=ROOT, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(
            f"gpu cascade parity failed: {result.stderr.strip() or result.stdout.strip()}"
        )
    try:
        report = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise SystemExit(f"gpu cascade parity returned non-JSON: {error}: {result.stdout!r}")
    for key in ("mean_abs", "max_abs", "relative_error", "tolerance", "max_abs_tolerance"):
        value = report.get(key)
        if not isinstance(value, (int, float)) or not math.isfinite(value) or value < 0:
            raise SystemExit(f"gpu cascade parity has invalid {key}: {value!r}")
    if report.get("compared_cells", 0) <= 0 or report.get("cells", 0) <= 0:
        raise SystemExit("gpu cascade parity compared no cells")
    if not report.get("pass"):
        raise SystemExit("gpu cascade parity verdict is not PASS")
    if report["relative_error"] > report["tolerance"]:
        raise SystemExit("gpu cascade parity relative error exceeds tolerance")
    if report["max_abs"] > report["max_abs_tolerance"]:
        raise SystemExit("gpu cascade parity max abs error exceeds tolerance")
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wolf", default="/mnt/storage/opencode/wolf_level.lvl")
    parser.add_argument("--q2", default="/mnt/storage/opencode/q2_style.lvl")
    parser.add_argument("--gen", default=str(ROOT / "target/fast/dzog-gen"))
    parser.add_argument(
        "--gpu-example",
        default=str(ROOT / "target/fast/examples/gpu_cascade_parity"),
    )
    parser.add_argument("--skip-gpu", action="store_true")
    args = parser.parse_args()
    gen = Path(args.gen)
    if not gen.exists():
        raise SystemExit(f"dzog-gen not built at {gen}; run cargo build -p dzog-play --bin dzog-gen")
    fixtures = [("wolf", Path(args.wolf)), ("q2", Path(args.q2))]
    with tempfile.TemporaryDirectory(prefix="moment_gate_") as temp_dir:
        temp = Path(temp_dir)
        for name, source in fixtures:
            report = run_fixture(gen, name, source, temp)
            print(
                f"fixture {report['fixture']}: {report['probes']} probes, "
                f"{report['lights']} lights, {report['regions']} regions, "
                f"{report['occluders']} occluders, full image "
                f"{report['full_image_dims'][0]}x{report['full_image_dims'][1]} "
                f"hits {report['full_image_hits']}"
            )
            for moment in report["moments"]:
                print(
                    f"  {moment['kind']}: error {moment['error']:.4f} "
                    f"(tol {moment['tolerance']:.3f}) image_max "
                    f"{moment['image_max_error']:.4f} full_image "
                    f"{moment['full_image_mae']:.4f}/{moment['full_image_max_error']:.4f} temporal "
                    f"{moment['temporal_error']:.4f} (tol {moment['temporal_tolerance']:.3f}) "
                    f"bias {moment['energy_bias']:+.4f} verdict {moment['verdict']} | "
                    f"analytic p50 {moment['analytic_ms_p50']:.5f} ms p95 "
                    f"{moment['analytic_ms_p95']:.5f} ms ref p50 "
                    f"{moment['reference_ms_p50']:.4f} ms p95 {moment['reference_ms_p95']:.4f} ms"
                )
    if not args.skip_gpu:
        gpu = run_gpu_parity(Path(args.gpu_example))
        print(
            f"gpu_cascade_parity: fixture {gpu['fixture']} dims {gpu['dims']} "
            f"bounces {gpu['bounces']} cells {gpu['compared_cells']}/{gpu['cells']} "
            f"mean_abs {gpu['mean_abs']:.6f} max_abs {gpu['max_abs']:.6f} "
            f"relative {gpu['relative_error']:.6f} "
            f"(tol {gpu['tolerance']:.3f}, max_tol {gpu['max_abs_tolerance']:.3f}) PASS"
        )
    print("PASS: moment agreement gate")
    return 0


if __name__ == "__main__":
    sys.exit(main())
