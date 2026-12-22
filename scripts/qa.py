#!/usr/bin/env python3
"""One warm QA entrypoint for build, tests, gates, clip review and storage.

Subcommands:
  build      build the fast-profile product binaries (dzog-gen/dzog-play/dzog-tool)
  warm       build if needed and run demo3d --fixture to warm the GPU shader cache
  test       run warm cargo tests for selected crates (default: the four product crates)
  gates      run the standard gate scripts sequentially and preserve real exit codes
  clip       delegate to scripts/review_clip.py (metrics + preview + sheets)
  storage    delegate to scripts/storage_status.py (capacity/prune report)

All subprocesses are invoked without a shell; failures propagate as non-zero
exit codes. Paths print as relative when inside the repo.
"""
from __future__ import annotations

import argparse
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FAST = ROOT / "target" / "fast"
DEFAULT_PACKAGES = ["rheo-dzog", "dzog-seed", "dzog-play", "rheo-dzog-render"]
STANDARD_SELF_TESTS = [
    ("ontology_sweep_gate.py", ["--self-test"]),
    ("truth_closure_gate.py", ["--self-test"]),
    ("coherence_levels_gate.py", ["--world", "smb3_90", "--selftest"]),
]
STANDARD_GATES = [
    "wholeness_channel_gate.py",
    "biome_unfold_gate.py",
    "observation_gate.py",
    "residual_fidelity_gate.py",
    "observed_contact_gate.py",
    "holon_conformance_gate.py",
    "lawful_projection_gate.py",
    "single_world_gate.py",
    "world_diversity_gate.py",
    "level_topology_gate.py",
    "source_fidelity_gate.py",
    "x3_stream_gate.py",
    "x4_freeroam_gate.py",
    "x5_biome_place_gate.py",
    "x6_identity_multigame_audit.py",
]


def run(cmd: list[str], *, cwd: Path = ROOT) -> int:
    shown = " ".join(str(c) for c in cmd)
    print(f"+ {shown}", flush=True)
    t0 = time.perf_counter()
    proc = subprocess.run(cmd, cwd=cwd)
    dt = time.perf_counter() - t0
    print(f"  rc={proc.returncode} in {dt:.2f}s", flush=True)
    return proc.returncode


def build(*, demo_only: bool = False) -> int:
    if demo_only:
        return run(
            ["cargo", "build", "--profile", "fast", "-p", "dzog-play", "--bin", "demo3d"]
        )
    rc = run(
        [
            "cargo",
            "build",
            "--profile",
            "fast",
            "-p",
            "dzog-play",
            "--bin",
            "dzog-gen",
            "--bin",
            "dzog-play",
            "-p",
            "dzog-tool",
            "--bin",
            "dzog-tool",
        ]
    )
    return rc


def warm(*, ensure_build: bool = False) -> int:
    demo = FAST / "demo3d"
    if ensure_build or not demo.exists():
        rc = build(demo_only=True)
        if rc != 0:
            return rc
    return run([str(demo), "--fixture"])


def test(packages: list[str], *, warm_first: bool = True) -> int:
    if warm_first:
        demo = FAST / "demo3d"
        if not demo.exists():
            rc = build(demo_only=True)
            if rc != 0:
                return rc
        rc = run([str(demo), "--fixture"])
        if rc != 0:
            print("warm-up failed before tests", file=sys.stderr)
            return rc
    cmd = ["cargo", "test", "--profile", "fast", "--no-fail-fast"]
    for package in packages:
        cmd.extend(["-p", package])
    rc = run(cmd)
    if rc != 0:
        print(f"test failed for: {', '.join(packages)}", file=sys.stderr)
        return rc
    print(f"all tested packages passed: {', '.join(packages)}")
    return 0


def gates(names: list[str]) -> int:
    failed: list[tuple[str, int]] = []
    for name, args in STANDARD_SELF_TESTS:
        script = ROOT / "scripts" / name
        if not script.exists():
            print(f"missing self-test script: {script}", file=sys.stderr)
            failed.append((name, 2))
            continue
        print(f"\n== self-test: {name} {' '.join(args)} ==", flush=True)
        rc = run([sys.executable, str(script), *args])
        if rc != 0:
            failed.append((name, rc))
    for name in names:
        script = ROOT / "scripts" / name
        if not script.exists():
            print(f"missing gate script: {script}", file=sys.stderr)
            failed.append((name, 2))
            continue
        print(f"\n== gate: {name} ==", flush=True)
        rc = run([sys.executable, str(script)])
        if rc != 0:
            failed.append((name, rc))
    if failed:
        print(
            "gate failures: " + ", ".join(f"{n} (rc={rc})" for n, rc in failed),
            file=sys.stderr,
        )
        return 1
    print(f"all gates passed: {', '.join(names)}")
    return 0


def delegate(script: str, args: list[str]) -> int:
    target = ROOT / "scripts" / script
    return subprocess.run([sys.executable, str(target), *args], cwd=ROOT).returncode


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("build", help="build fast product binaries")

    p_warm = sub.add_parser("warm", help="warm the GPU shader cache")
    p_warm.add_argument("--build", action="store_true", help="rebuild demo3d first")

    p_test = sub.add_parser("test", help="run warm cargo tests")
    p_test.add_argument(
        "--packages",
        default=",".join(DEFAULT_PACKAGES),
        help="comma-separated cargo packages (default: product crates)",
    )
    p_test.add_argument(
        "--no-warm", action="store_true", help="skip the demo3d fixture warm-up"
    )

    p_gates = sub.add_parser("gates", help="run standard gate scripts")
    p_gates.add_argument(
        "--only",
        default=",".join(STANDARD_GATES),
        help="comma-separated gate script names",
    )
    p_gates.add_argument("--list", action="store_true", help="list standard gates")

    p_clip = sub.add_parser("clip", help="review a rendered clip")
    p_clip.add_argument("args", nargs=argparse.REMAINDER)

    p_storage = sub.add_parser("storage", help="storage capacity and prune report")
    p_storage.add_argument("args", nargs=argparse.REMAINDER)

    args = parser.parse_args()
    if args.command == "build":
        return build()
    if args.command == "warm":
        return warm(ensure_build=args.build)
    if args.command == "test":
        packages = [p.strip() for p in args.packages.split(",") if p.strip()]
        return test(packages, warm_first=not args.no_warm)
    if args.command == "gates":
        if args.list:
            for gate in STANDARD_GATES:
                print(gate)
            return 0
        names = [n.strip() for n in args.only.split(",") if n.strip()]
        return gates(names)
    if args.command == "clip":
        return delegate("review_clip.py", args.args)
    if args.command == "storage":
        return delegate("storage_status.py", args.args)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
