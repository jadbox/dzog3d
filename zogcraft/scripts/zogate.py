#!/usr/bin/env python3
"""ZogCraft Z0 foundation gate.

Runs:
- `cargo test -p zogcraft --profile fast`
- deterministic replay of the Two Keeps scenario (twice, compare replay/events)
- 2-minute idle run (14,400 ticks, twice, keeps stand, identical)
- boundary checks: no demo3d import, no HP/health fields, no pathfinding mesh,
  no wall-clock/random reads in game law/simulation source, no engine crate
  depends on zogcraft

Writes a JSON report under /mnt/storage/opencode/zogcraft/ (or a temp dir if
storage is unavailable). Exits 0 only if every check passes.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ZOG_DIR = Path(__file__).resolve().parent.parent
ROOT = ZOG_DIR.parent
SCENARIO_DIR = ZOG_DIR / "scenarios" / "two_keeps_v0"
SEED = SCENARIO_DIR / "seed.json"
SCRIPT = SCENARIO_DIR / "script.json"
EXPECTED = SCENARIO_DIR / "expected.json"
CRATE_DIR = ZOG_DIR / "crates" / "zogcraft"


def run(cmd: list[str], cwd: Path = ROOT, timeout: int = 900) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, cwd=cwd, text=True, capture_output=True, timeout=timeout)


def build_binary() -> tuple[Path, subprocess.CompletedProcess]:
    proc = run(["cargo", "build", "-p", "zogcraft", "--profile", "fast", "--bin", "zogcraft"])
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    binary = target_dir / "fast" / "zogcraft"
    return binary, proc


def run_match(binary: Path, script: Path, ticks: int, manifest: Path) -> subprocess.CompletedProcess:
    return run(
        [
            str(binary),
            "--scenario",
            str(SEED),
            "--script",
            str(script),
            "--ticks",
            str(ticks),
            "--manifest",
            str(manifest),
        ]
    )


def run_match_idle(
    binary: Path, script: Path, ticks: int, manifest: Path, war: bool = False
) -> subprocess.CompletedProcess:
    cmd = [
        str(binary),
        "--scenario",
        str(SEED),
        "--script",
        str(script),
        "--ticks",
        str(ticks),
        "--manifest",
        str(manifest),
    ]
    if war:
        cmd.append("--war")
    return run(cmd)


def replay_equal(a: dict, b: dict) -> bool:
    keys = [
        "schema",
        "seed_digest",
        "world_digest",
        "script_digest",
        "dt",
        "rules",
        "ticks",
        "initial_digest",
        "tick_digests",
        "final_digest",
        "outcome",
    ]
    return all(a.get(k) == b.get(k) for k in keys) and a.get("events") == b.get("events")


def boundary_checks() -> tuple[bool, list[str]]:
    errors: list[str] = []
    src_root = CRATE_DIR / "src"
    rs_files = sorted(src_root.rglob("*.rs"))
    for path in rs_files:
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(ROOT)
        if re.search(r"demo3d", text, re.IGNORECASE):
            errors.append(f"{rel}: imports/references demo3d")
        if re.search(r"\bhp\b|health|hit_points", text, re.IGNORECASE):
            errors.append(f"{rel}: HP/health-style symbol found")
        if re.search(r"navmesh", text, re.IGNORECASE):
            errors.append(f"{rel}: pathfinding mesh reference found")
        if "bin" not in path.parts:
            if re.search(r"\bInstant\b|\bSystemTime\b|\brand\b", text):
                errors.append(f"{rel}: wall-clock or random symbol in law/sim source")
    # No engine crate may depend on zogcraft.
    for manifest in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        text = manifest.read_text(encoding="utf-8")
        if re.search(r"(?m)^\s*zogcraft\s*=", text) or re.search(r"zogcraft\s*=\s*\{", text):
            errors.append(f"{manifest.relative_to(ROOT)}: engine crate depends on zogcraft")
    return (len(errors) == 0), errors


def main() -> int:
    checks: dict[str, dict] = {}
    ok = True

    tests = run(["cargo", "test", "-p", "zogcraft", "--profile", "fast"])
    checks["cargo_test"] = {
        "pass": tests.returncode == 0,
        "tail": (tests.stdout + tests.stderr).splitlines()[-8:],
    }
    ok &= tests.returncode == 0

    binary, build = build_binary()
    checks["build"] = {
        "pass": build.returncode == 0 and binary.exists(),
        "binary": str(binary),
        "tail": (build.stdout + build.stderr).splitlines()[-6:],
    }
    ok &= checks["build"]["pass"]

    expected = json.loads(EXPECTED.read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory(prefix="zogate_") as tmp:
        tmp_path = Path(tmp)
        m_a = tmp_path / "a.json"
        m_b = tmp_path / "b.json"
        pa = run_match(binary, SCRIPT, expected["ticks"], m_a)
        pb = run_match(binary, SCRIPT, expected["ticks"], m_b)
        replay_ok = pa.returncode == 0 and pb.returncode == 0 and m_a.exists() and m_b.exists()
        detail = {"pass": False}
        if replay_ok:
            a = json.loads(m_a.read_text())
            b = json.loads(m_b.read_text())
            digests_ok = (
                a.get("seed_digest") == expected["seed_digest"]
                and a.get("world_digest") == expected["world_digest"]
                and a.get("script_digest") == expected["script_digest"]
                and a.get("final_digest") == expected["final_digest"]
            )
            outcome_ok = a.get("outcome") == expected["outcome"]
            events = a.get("events", [])
            kinds = [e.get("event") for e in events]
            required_ok = all(k in kinds for k in expected["required_events"])
            order_positions = [kinds.index(k) for k in expected["causal_order"] if k in kinds]
            order_ok = (
                len(order_positions) == len(expected["causal_order"])
                and order_positions == sorted(order_positions)
            )
            metrics = a.get("metrics", {})
            metrics_ok = (
                metrics.get("collapses") == expected["expected_collapses"]
                and metrics.get("refolds") == expected["expected_refolds"]
                and metrics.get("residual_rubble") == expected["expected_residual_rubble"]
            )
            deterministic_ok = replay_equal(a, b)
            detail = {
                "pass": bool(
                    digests_ok and outcome_ok and required_ok and order_ok and metrics_ok and deterministic_ok
                ),
                "digests": digests_ok,
                "outcome": outcome_ok,
                "required_events": required_ok,
                "causal_order": order_ok,
                "metrics": metrics_ok,
                "deterministic": deterministic_ok,
                "event_kinds": kinds,
                "final_digest": a.get("final_digest"),
            }
        checks["two_keeps_replay"] = detail
        ok &= detail["pass"]

        idle_script = tmp_path / "idle.json"
        idle_script.write_text('{"schema":"zogcraft-script/1","commands":[]}\n')
        idle_a = tmp_path / "idle_a.json"
        idle_b = tmp_path / "idle_b.json"
        ia = run_match(binary, idle_script, 14400, idle_a)
        ib = run_match(binary, idle_script, 14400, idle_b)
        idle_ok = ia.returncode == 0 and ib.returncode == 0 and idle_a.exists() and idle_b.exists()
        idle_detail = {"pass": False}
        if idle_ok:
            a = json.loads(idle_a.read_text())
            b = json.loads(idle_b.read_text())
            metrics = a.get("metrics", {})
            stands = (
                a.get("outcome") is None
                and metrics.get("collapses") == 0
                and metrics.get("refolds") == 0
                and metrics.get("units_spawned", 0) >= 2
            )
            same = replay_equal(a, b)
            idle_detail = {
                "pass": bool(stands and same),
                "stands": stands,
                "deterministic": same,
                "final_digest": a.get("final_digest"),
                "units_spawned": metrics.get("units_spawned"),
            }
        checks["idle_2min"] = idle_detail
        ok &= idle_detail["pass"]

        war_a = tmp_path / "war_a.json"
        war_b = tmp_path / "war_b.json"
        ca = run_match_idle(binary, idle_script, 2400, war_a, war=True)
        cb = run_match_idle(binary, idle_script, 2400, war_b, war=True)
        war_detail = {"pass": False}
        if ca.returncode == 0 and cb.returncode == 0 and war_a.exists() and war_b.exists():
            a = json.loads(war_a.read_text())
            b = json.loads(war_b.read_text())
            cuts = [e for e in a.get("events", []) if e.get("event") == "cut"]
            amber_side = sum(
                1 for e in cuts if 0.5 * (e["min"][0] + e["max"][0]) < 0.0
            )
            cobalt_side = sum(
                1 for e in cuts if 0.5 * (e["min"][0] + e["max"][0]) > 0.0
            )
            metrics = a.get("metrics", {})
            reinforces = sum(1 for e in a.get("events", []) if e.get("event") == "reinforce")
            dissolved = sum(
                1 for e in a.get("events", []) if e.get("event") == "unit_dissolved"
            )
            forms = sorted(
                {
                    e.get("form")
                    for e in a.get("events", [])
                    if e.get("event") == "unit_spawn" and e.get("form")
                }
            )
            war_detail = {
                "pass": bool(
                    replay_equal(a, b)
                    and a.get("outcome") is not None
                    and amber_side >= 2
                    and cobalt_side >= 2
                    and reinforces >= 1
                    and dissolved >= 1
                    and forms == ["mender", "sapper", "thrall"]
                    and metrics.get("collapses", 0) >= 1
                    and metrics.get("refolds", 0) >= 1
                ),
                "deterministic": replay_equal(a, b),
                "outcome": a.get("outcome"),
                "cuts_amber_side": amber_side,
                "cuts_cobalt_side": cobalt_side,
                "reinforces": reinforces,
                "unit_dissolved": dissolved,
                "forms": forms,
                "collapses": metrics.get("collapses"),
                "refolds": metrics.get("refolds"),
                "final_digest": a.get("final_digest"),
            }
        checks["living_war_replay"] = war_detail
        ok &= war_detail["pass"]

        still = tmp_path / "first_view.png"
        pv = run(
            [
                str(binary),
                "--scenario",
                str(SEED),
                "--script",
                str(SCRIPT),
                "--ticks",
                "0",
                "--still",
                str(still),
                "--width",
                "640",
                "--height",
                "360",
            ]
        )
        viewport_detail = {"pass": False, "returncode": pv.returncode}
        if pv.returncode == 0 and still.exists():
            data = still.read_bytes()
            png = data[:8] == b"\x89PNG\r\n\x1a\n"
            dims = (0, 0)
            if png and len(data) >= 24:
                width = int.from_bytes(data[16:20], "big")
                height = int.from_bytes(data[20:24], "big")
                dims = (width, height)
            viewport_detail = {
                "pass": bool(png and dims == (640, 360) and len(data) > 20000),
                "png": png,
                "dimensions": list(dims),
                "bytes": len(data),
                "stdout": pv.stdout.strip().splitlines()[-1:] if pv.stdout.strip() else [],
            }
        checks["viewport_still"] = viewport_detail
        ok &= viewport_detail["pass"]

        bench = run(
            [
                str(binary),
                "--scenario",
                str(SEED),
                "--script",
                str(SCRIPT),
                "--ticks",
                "0",
                "--bench-frames",
                "10",
                "--width",
                "640",
                "--height",
                "360",
            ]
        )
        bench_line = next(
            (line for line in bench.stdout.splitlines() if line.startswith("zogcraft bench:")),
            "",
        )
        p95_match = re.search(r"p95=([0-9.]+) ms", bench_line)
        bench_detail = {
            "pass": bool(bench.returncode == 0 and p95_match),
            "line": bench_line,
            "p95_ms": float(p95_match.group(1)) if p95_match else None,
        }
        checks["viewport_bench"] = bench_detail
        ok &= bench_detail["pass"]

    boundary_ok, boundary_errors = boundary_checks()
    checks["boundaries"] = {"pass": boundary_ok, "errors": boundary_errors}
    ok &= boundary_ok

    report = {"schema": "zogcraft-foundations-gate/1", "pass": bool(ok), "checks": checks}
    report_dir = Path("/mnt/storage/opencode/zogcraft")
    try:
        report_dir.mkdir(parents=True, exist_ok=True)
        report_path = report_dir / "foundations_gate.json"
    except OSError:
        report_path = Path(tempfile.gettempdir()) / "zogcraft_foundations_gate.json"
    report_path.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({"pass": report["pass"], "checks": {k: v["pass"] for k, v in checks.items()}, "report": str(report_path)}, indent=2))
    if not ok:
        for name, item in checks.items():
            if not item.get("pass"):
                print(f"FAILED {name}: {json.dumps(item)[:800]}", file=sys.stderr)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
