#!/usr/bin/env python3
"""Strict coherence monitor: run synthetic suite and check frozen E3p/E3q
support-geometry and player-parity thresholds against the corrected E3r
report, sealing one monitoring digest."""
from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(json.dumps(body, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def main() -> int:
    suite_proc = subprocess.run(
        [sys.executable, str(ROOT / "scripts/sandbox_suite.py")],
        cwd=ROOT, capture_output=True, text=True, timeout=600,
    )
    suite = json.loads(suite_proc.stdout) if suite_proc.returncode == 0 else {"pass": False}
    e3t = json.loads(Path("/mnt/storage/opencode/e3t_rebuild/e3t_report.json").read_text())
    q2 = e3t["worlds"]["q2_clean3"]
    pac = e3t["worlds"]["pacman_30"]
    angles = q2["player_support_splat"]["angle_coverage"]
    min_angle = min(v["coverage"] for v in angles.values())
    hold = e3t["q2_holdout"]
    pac_hold = e3t["pacman_holdout"]
    visual = e3t["visual_1408"]
    checks = {
        "synthetic_suite_pass": bool(suite.get("pass")),
        "core_tests_pass": bool(suite.get("core_tests_pass")),
        "q2_player_center_coverage>=0.60": q2["player_support_splat"]["coverage"] >= 0.60,
        "q2_player_min_angle_coverage>=0.30": min_angle >= 0.30,
        "q2_holdout_coverage>=0.65": hold["coverage"] >= 0.65,
        "q2_holdout_mae_half_persistence": hold["candidate_depth_mae"] <= 0.5 * hold["persistence_depth_mae"],
        "q2_holdout_normal>=0.85": hold["normal_agreement"] >= 0.85,
        "q2_holdout_edge>=0.60": hold["edge_iou"] >= 0.60,
        "flat_pacman_refused": not pac["player_support_splat"]["structured_gate"],
        "pacman_holdout_improved_persistence": pac_hold["candidate_depth_mae"] < pac_hold["persistence_depth_mae"],
        "q2_opt_in_parity": bool(q2["free_roam_opt_in_pass"]),
        "pacman_opt_in_parity": bool(pac["free_roam_opt_in_pass"]),
        "visual_projection_pass": bool(visual.get("finite_depth"))
        and visual.get("coverage_mean", 0.0) >= 0.30
        and visual.get("coverage_min", 0.0) >= 0.15,
        "video_1408_exists": Path("/home/jdunlap/github/jadbox/implicate_order/dzog3d/out/1408_support_splat_geometry_sweep_clear_2s.mp4").stat().st_size > 1000,
        "video_1411_exists": Path("/home/jdunlap/github/jadbox/implicate_order/dzog3d/out/1411_support_splat_dedup_probe_4s.mp4").stat().st_size > 1000,
    }
    report = {
        "schema": "rheo-coherence-monitor/4",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "suite_digest": suite.get("digest"),
        "e3t_report_digest": e3t.get("digest"),
        "checks": checks,
        "pass": all(checks.values()),
    }
    report["digest"] = digest(report)
    out = Path("/mnt/storage/opencode/coherence/levels/e3t_monitor.json")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
