#!/usr/bin/env python3
"""I1.4 observation gate: whole-video observer contract, controls and chain.

Checks:
  1. controlled synthetic observation tests (dark rooms, bright outdoor vs
     dark interior, repeated vs distinct spaces, wood/masonry/panel forms,
     refusal/chronology accounting, explicit material-budget merge policy);
  2. Q2 RTX / Wolf3D `world report` observed-world contracts: coverage,
     explicit unknown frames, rich per-region invariants, entropy/dominance,
     legacy observed-room diagnostic projection consistency;
  3. frame-shuffle refusal (causal record law) and different-source digests;
  4. one CLI chain: `dzog-gen seed build` binds the same observed-world
     digest through the wholeness channels (`seed wholeness` observer digest
     equals the world digest prefix).
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast" / "dzog-gen"
OUT = Path(os.environ.get("OBSERVATION_GATE_DIR", "/mnt/storage/opencode/observation_gate"))
TMP = Path(os.environ.get("OBSERVATION_GATE_WORK", "/tmp/opencode/observation_gate"))


def run(cmd: list[str], timeout: float = 300.0) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
        return proc.returncode, proc.stdout, proc.stderr, time.perf_counter() - t0
    except subprocess.TimeoutExpired as error:
        return 124, "", f"TIMEOUT {error}", time.perf_counter() - t0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--q2", default="/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl")
    parser.add_argument("--wolf", default="/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    TMP.mkdir(parents=True, exist_ok=True)
    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})
        print(f"  [{'ok' if ok else 'FAIL'}] {label}" + (f" — {detail}" if detail else ""), flush=True)

    # 1. Controlled synthetic observation coverage (real Rust tests).
    for name, expected_min in (
        ("observed_level::tests", 10),
        ("observed_world::tests", 2),
        ("wholeness::tests", 5),
    ):
        rc, out, err, elapsed = run(
            [
                "cargo",
                "test",
                "-q",
                "--profile",
                "fast",
                "-p",
                "rheo-dzog",
                "--lib",
                name,
            ],
            300,
        )
        text = out + err
        passed = 0
        for line in text.splitlines():
            if "test result: ok." in line:
                passed += int(line.split("test result: ok.")[1].split("passed")[0].strip())
        check(
            f"controlled observation tests {name}",
            rc == 0 and passed >= expected_min,
            f"{passed} passed (>= {expected_min}) in {elapsed:.1f}s",
        )

    # 2. Real whole-video observed-world contracts.
    worlds: dict[str, dict] = {}
    for label, path in (("q2_rtx", Path(args.q2)), ("wolf3d", Path(args.wolf))):
        report_path = OUT / f"{label}.world.json"
        rc, out, err, elapsed = run(
            [str(GEN), "world", "report", str(path), "--json", "--out", str(report_path)]
        )
        report = json.loads(report_path.read_text()) if rc == 0 and report_path.exists() else {}
        worlds[label] = {"path": path, "report": report, "rc": rc, "seconds": elapsed}
        observed = report.get("observed_world") or {}
        regions = observed.get("regions", [])
        chronology = observed.get("chronology", [])
        coverage_ok = (
            rc == 0
            and observed.get("schema") in ("rheo-observed-world/1", "rheo-observed-world/2")
            and observed.get("frame_count", 0) >= 200
            and observed.get("valid_frames", 0) >= 150
            and observed.get("valid_frames", 0) + observed.get("unknown_frames", 0)
            == observed.get("frame_count")
            and len(chronology) == observed.get("frame_count")
            and sum(1 for slot in chronology if slot != 0xFFFF)
            == observed.get("valid_frames")
            and sum(observed.get("dropped_frames", [])) == observed.get("unknown_frames")
            and 0.0 < observed.get("unknown_fraction", 1.0) <= 0.50
        )
        check(
            f"{label}: whole-video coverage with explicit refusals",
            coverage_ok,
            f"valid={observed.get('valid_frames')}/{observed.get('frame_count')} "
            f"unknown={observed.get('unknown_frames')} "
            f"dropped={observed.get('dropped_frames')} ({elapsed:.1f}s)",
        )
        theme_ok = (
            observed.get("region_count", 0) >= 8
            and observed.get("region_entropy_bits", 0.0) >= 2.0
            and observed.get("dominant_region_weight", 1.0) <= 0.50
        )
        check(
            f"{label}: observed-world themes cover source (>=8 regions, entropy >=2 bits, dominant <=0.50)",
            theme_ok,
            f"regions={observed.get('region_count')} "
            f"entropy={observed.get('region_entropy_bits')} "
            f"dominant={observed.get('dominant_region_weight')}",
        )
        rich_ok = all(
            r.get("support_count", 0) > 0
            and 0.0 < r.get("confidence", 0.0) <= 1.0
            and len(r.get("extent", [])) == 3
            and r.get("aspect", 0.0) > 0.0
            and 0.0 <= r.get("openness", -1.0) <= 1.0
            and 0.0 <= r.get("ceiling_openness", -1.0) <= 1.0
            and 0.0 <= r.get("portal_width", -1.0) <= 1.0
            and len(r.get("light", [])) == 2
            and len(r.get("forms", [])) == 4
            and r.get("forms", [None])[0] == r.get("form")
            and len(r.get("contact_weights", [])) <= 4
            for r in regions
        )
        check(
            f"{label}: rich per-region invariants present",
            bool(regions) and rich_ok,
            f"{len(regions)} regions with support/confidence/extent/aspect/openness/"
            f"ceiling_openness/portal_width/light/forms/contacts",
        )
        merge = observed.get("merge") or {}
        merge_ok = (
            merge.get("budget") == 256
            and merge.get("requested", -1) == observed.get("material_count", -2)
            and merge.get("retained", -1) <= merge.get("requested", -1)
            and merge.get("merged", -1)
            == merge.get("requested", 0) - merge.get("retained", 0)
            and bool(merge.get("strategy"))
        )
        check(
            f"{label}: explicit 256-material budget merge policy",
            merge_ok,
            f"requested={merge.get('requested')} retained={merge.get('retained')} "
            f"merged={merge.get('merged')}",
        )
        legacy = report.get("observed_rooms") or {}
        surface_features = observed.get("surface_feature_count")
        if surface_features is None:
            surface_features = sum(
                len((region.get("support") or {}).get("feature_refs") or [])
                for region in regions
            )
        non_surface = int(observed.get("features", 0)) - int(surface_features)
        check(
            f"{label}: legacy observed/rooms is the diagnostic projection of the world",
            legacy.get("rooms") == observed.get("region_count")
            and legacy.get("materials") == observed.get("material_count")
            and legacy.get("features") == surface_features
            and non_surface >= 0,
            f"world regions/materials/total features/surface features={observed.get('region_count')}/"
            f"{observed.get('material_count')}/{observed.get('features')}/{surface_features} "
            f"(non-surface processes {non_surface}) vs legacy "
            f"{legacy.get('rooms')}/{legacy.get('materials')}/{legacy.get('features')}",
        )

    q2_obs = (worlds["q2_rtx"]["report"].get("observed_world") or {})
    wolf_obs = (worlds["wolf3d"]["report"].get("observed_world") or {})
    check(
        "different sources produce different observed-world contracts",
        bool(q2_obs) and bool(wolf_obs)
        and q2_obs.get("world_digest") != wolf_obs.get("world_digest")
        and (q2_obs.get("region_count"), q2_obs.get("material_count"))
        != (wolf_obs.get("region_count"), wolf_obs.get("material_count")),
        f"Q2 digest {str(q2_obs.get('world_digest'))[:8]} "
        f"{q2_obs.get('region_count')}/{q2_obs.get('material_count')} vs Wolf "
        f"{str(wolf_obs.get('world_digest'))[:8]} "
        f"{wolf_obs.get('region_count')}/{wolf_obs.get('material_count')}",
    )

    # 3. Frame-shuffle control must refuse (causal record law).
    wolf_bundle = Path(args.wolf)
    if wolf_bundle.exists():
        rc, out, err, elapsed = run(
            [str(GEN), "seed", "wholeness", str(wolf_bundle), "--shuffle-frames", "--json"]
        )
        shuffled_refused = rc != 0 and "causal" in (out + err).lower()
        check(
            "frame-shuffle control refuses non-causal observation",
            shuffled_refused,
            f"rc={rc} error={(err or out).strip()[-120:]} ({elapsed:.1f}s)",
        )
        # 4. Single chain: seed build binds the same observed-world digest,
        # and seed wholeness reads the same contract.
        seed_path = TMP / "wolf_built.seed"
        rc, out, err, elapsed = run(
            [str(GEN), "seed", "build", str(wolf_bundle), str(seed_path)], 300
        )
        text = (out + err).strip()
        world_digest = str(wolf_obs.get("world_digest", ""))
        build_ok = (
            rc == 0
            and seed_path.exists()
            and world_digest
            and f"observer={world_digest[:8]}" in text
        )
        check(
            "single CLI chain seed build binds the observed-world digest",
            build_ok,
            f"rc={rc} {text.splitlines()[-1] if text else ''} ({elapsed:.1f}s)",
        )
        rc, out, err, elapsed = run(
            [str(GEN), "seed", "wholeness", str(wolf_bundle), "--json"]
        )
        wholeness = json.loads(out) if rc == 0 and out.strip().startswith("{") else {}
        observer_hex = bytes(wholeness.get("observer_digest", [])).hex()
        check(
            "seed wholeness fuses the same observed-world contract",
            rc == 0 and bool(world_digest) and observer_hex == world_digest,
            f"rc={rc} observer={observer_hex[:8]} world={world_digest[:8]} ({elapsed:.1f}s)",
        )
    else:
        check("frame-shuffle control refuses non-causal observation", False, "missing wolf bundle")
        check("single CLI chain seed build binds the observed-world digest", False, "missing wolf bundle")
        check("seed wholeness fuses the same observed-world contract", False, "missing wolf bundle")

    report = {
        "schema": "rheo-observation-gate/1",
        "harness": "scripts/observation_gate.py",
        "checks": checks,
        "worlds": {
            label: {
                "path": str(row["path"]),
                "rc": row["rc"],
                "seconds": round(row["seconds"], 2),
                "observed_world": row["report"].get("observed_world"),
            }
            for label, row in worlds.items()
        },
        "pass": all(c["ok"] for c in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = [
        "# Observation gate",
        "",
        f"- checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{report['pass']}**",
        "",
        "## Checks",
        "",
    ]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(f"report: {OUT / 'report.json'}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
