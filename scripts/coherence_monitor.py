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
    e4 = json.loads(Path("/mnt/storage/opencode/e4_rebuild/e4d_report.json").read_text())
    player = json.loads(Path("/mnt/storage/opencode/e4e_probe/e4e_player_report.json").read_text())
    e4f = json.loads(Path("/mnt/storage/opencode/e4f_probe/e4f_report.json").read_text())
    e4f_worlds = e4f.get("worlds") or {}

    def carrier_world_ok(world: str) -> bool:
        row = e4f_worlds.get(world) or {}
        checks = row.get("checks") or {}
        carrier = row.get("carrier") or {}
        active = carrier.get("active") is True
        refused = carrier.get("active") is False and bool(carrier.get("reason"))
        return bool(
            row.get("renderer_carrier_pass")
            and all(checks.values())
            and (
                (active and carrier.get("forms", 0) > 0 and carrier.get("triangles", 0) > 0)
                or (refused and row.get("carrier_refused"))
            )
        )

    e4f_renderer_ok = bool(e4f.get("renderer_carrier_pass")) and all(
        carrier_world_ok(world) for world in ("q2_clean3", "pacman_30")
    )
    e4f_default_off_ok = all(
        bool(((e4f_worlds.get(world) or {}).get("checks") or {}).get("default_off"))
        for world in ("q2_clean3", "pacman_30")
    )
    player_worlds = player.get("worlds") or {}
    q2 = e4["worlds"]["q2_clean3"]
    pac = e4["worlds"]["pacman_30"]
    angles = q2["player_support_splat"]["angle_coverage"]
    min_angle = min(v["coverage"] for v in angles.values())
    hold = e4["q2_holdout"]
    pac_hold = e4["pacman_holdout"]
    visual = e4["visual_1408"]
    structural = e4["structural_sandbox"]
    biome = e4["biome_sandbox"]
    generated = e4["generated_biome"]
    generated_rows = generated["rows"]
    generated_ok = (
        bool(e4.get("generated_biome_pass"))
        and bool(generated.get("pass"))
        and generated_rows[0].get("observed_forms", 0) > 0
        and generated_rows[-1].get("observed_forms", 1) == 0
        and all(row.get("inferred_forms", 0) > 0 for row in generated_rows[1:])
        and all(row.get("missed_hits", 1) == 0 and row.get("false_hits", 1) == 0 for row in generated_rows)
        and all(row.get("boundary_overhang_hits", 1) == 0 for row in generated_rows)
        and all(row.get("seam_mismatch_cells", 1) == 0 for row in generated_rows[1:])
        and generated.get("biome_contact_breaks", 1) == 0
        and generated.get("biome_sequence_distinct", 0) > 1
    )
    biome_ok = (
        bool(biome.get("pass"))
        and biome.get("coverage", 0.0) >= 0.95
        and biome.get("candidate_rmse", 1.0) <= 1.0e-6
        and biome.get("themes_seen", 0) == 3
        and biome.get("wrong_theme_control_bad", 0) > 0
        and biome.get("far_observed_hits", 1) == 0
    )
    def player_world_ok(world: str) -> bool:
        row = player_worlds.get(world) or {}
        diag = (row.get("diagnostic") or {}).get("generated_biome") or {}
        return bool(
            row.get("pass")
            and (row.get("diagnostic_checks") or {}).get("pass")
            and row.get("deterministic_repeat")
            and row.get("default_off")
            and row.get("pixel_parity")
            and row.get("walk_pixel_parity")
            and (row.get("free_roam_opt_in") or {}).get("pass")
            and (row.get("levels") or {}).get("measured")
            and diag.get("forms", 0) > 0
            and diag.get("observed_forms", 0) > 0
            and diag.get("inferred_forms", 0) > 0
            and diag.get("points", 0) > 0
            and diag.get("clips", -1) == diag.get("points")
            and diag.get("structured_gate")
            and diag.get("coverage", 0.0) >= 0.80
        )

    player_ok = bool(player.get("pass")) and all(
        player_world_ok(world) for world in ("q2_clean3", "pacman_30")
    )
    player_frames_ok = all(
        bool(
            (player_worlds.get(world) or {}).get("default_off")
            and (player_worlds.get(world) or {}).get("pixel_parity")
            and (player_worlds.get(world) or {}).get("walk_pixel_parity")
        )
        for world in ("q2_clean3", "pacman_30")
    )
    player_parity_ok = all(
        bool((player_worlds.get(world) or {}).get("free_roam_opt_in", {}).get("pass"))
        for world in ("q2_clean3", "pacman_30")
    )
    player_levels_ok = all(
        bool((player_worlds.get(world) or {}).get("levels", {}).get("measured"))
        for world in ("q2_clean3", "pacman_30")
    )
    structural_ok = (
        bool(structural.get("pass"))
        and structural.get("coverage", 0.0) >= 0.95
        and structural.get("candidate_rmse", 1.0) <= 1.0e-6
        and structural.get("inferred_hits", 0) > 0
        and structural.get("far_observed_hits", 1) == 0
        and structural.get("wrong_lattice_bad", 0) > 0
        and structural.get("shuffled_normals_bad", 0) > 0
    )
    checks = {
        "synthetic_suite_pass": bool(suite.get("pass")),
        "core_tests_pass": bool(suite.get("core_tests_pass")),
        "splat_infinite_sandbox_pass": structural_ok,
        "splat_biome_sandbox_pass": biome_ok,
        "generated_biome_probe_pass": generated_ok,
        "e4e_player_integration_pass": player_ok,
        "e4e_default_off_frame_parity": player_frames_ok,
        "e4e_free_roam_opt_in_parity": player_parity_ok,
        "e4e_l2_l3_measured": player_levels_ok,
        "e4f_renderer_carrier_pass": e4f_renderer_ok,
        "e4f_default_off": e4f_default_off_ok,
        "e4f_l2_l3_measured": bool(e4f.get("l2_l3_measured")),
        "e4f_free_roam_parity_pass": bool(e4f.get("free_roam_parity_pass")),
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
        "schema": "rheo-coherence-monitor/10",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "suite_digest": suite.get("digest"),
        "e4d_report_digest": e4.get("digest"),
        "e4e_player_report_digest": player.get("digest"),
        "e4f_report_digest": e4f.get("digest"),
        "checks": checks,
        "pass": all(checks.values()),
    }
    report["digest"] = digest(report)
    out = Path("/mnt/storage/opencode/coherence/levels/e4f_monitor.json")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
