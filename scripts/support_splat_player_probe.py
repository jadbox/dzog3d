#!/usr/bin/env python3
"""E4e probe: generated clipped support stream in the real opt-in player path.

Runs the built player on rebuilt Q2 and Pac-Man bundles with the default-off
and RHEO_SUPPORT_SPLAT=1 diagnostics, checks deterministic clipped generated
support windows and frame parity, runs the opt-in free-roam gate, and records
canonical L2/L3 measurements on the opt-in walk frames.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PLAY = ROOT / "target/fast/dzog-play"
WORLDS = {
    "q2_clean3": {
        "bundle": Path("/mnt/storage/opencode/e3t_rebuild/q2_clean3/unfolded.lvl"),
        "manifest": Path("/mnt/storage/opencode/coherence/q2_rtx/manifest.json"),
        "ledger": Path("/mnt/storage/opencode/coherence/q2_rtx/observed_span_full/ledger.json"),
    },
    "pacman_30": {
        "bundle": Path("/mnt/storage/opencode/e3t_rebuild/pacman_30/unfolded.lvl"),
        "manifest": Path("/mnt/storage/opencode/coherence/pacman_30/manifest.json"),
        "ledger": Path("/mnt/storage/opencode/coherence/pacman_30/observed_span_full/ledger.json"),
    },
}


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def value_digest(value) -> str:
    return hashlib.sha256(
        json.dumps(value, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def run_play(bundle: Path, out_dir: Path, *, frames: int, walk: bool, opt_in: bool) -> dict:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    manifest = out_dir / "manifest.json"
    trace = out_dir / "trace.jsonl"
    env = {**os.environ}
    env.pop("RHEO_SUPPORT_SPLAT", None)
    if opt_in:
        env["RHEO_SUPPORT_SPLAT"] = "1"
    cmd = [
        str(PLAY), "--bundle", str(bundle), "--play", "--frames", str(frames),
        "--width", "320", "--height", "180", "--ssaa", "1", "--fps", "24",
        "--record", str(out_dir), "--manifest", str(manifest), "--trace", str(trace),
    ]
    if walk:
        cmd.append("--walk")
    subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True, timeout=900, check=True)
    frame_hashes = [
        hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sorted(out_dir.glob("frame_*.png"))
    ]
    return {"manifest": json.loads(manifest.read_text()), "frame_hashes": frame_hashes}


def validate_diagnostic(diag: dict) -> dict:
    gen = diag.get("generated_biome") or {}
    angles = gen.get("angle_coverage") or {}
    min_angle = min((v.get("coverage", 0.0) for v in angles.values()), default=0.0)
    checks = {
        "seed_chart_available": bool(diag.get("enabled") and diag.get("available")),
        "generated_available": bool(gen.get("enabled") and gen.get("available")),
        "forms_mixed_provenance": bool(
            gen.get("forms", 0) > 0
            and gen.get("observed_forms", 0) > 0
            and gen.get("inferred_forms", 0) > 0
        ),
        "regions_mixed_provenance": bool(
            gen.get("observed_regions", 0) > 0 and gen.get("inferred_regions", 0) > 0
        ),
        "clipped_points": bool(
            gen.get("points", 0) > 0
            and gen.get("clips", -1) == gen.get("points")
            and gen.get("splat_radius", 0.0) > 0.0
        ),
        "structured": bool(
            gen.get("structured_gate")
            and gen.get("normal_spread", 0.0) >= 0.15
        ),
        "coverage": bool(
            gen.get("coverage", 0.0) >= 0.80
            and min_angle >= 0.65
            and gen.get("rays", 0) == 33 * 19
        ),
    }
    return {
        "checks": checks,
        "min_angle_coverage": round(min_angle, 4),
        "pass": all(checks.values()),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path,
                        default=Path("/mnt/storage/opencode/e4e_probe/e4e_player_report.json"))
    parser.add_argument("--work-dir", type=Path,
                        default=Path("/mnt/storage/opencode/e4e_probe"))
    parser.add_argument("--tmp", type=Path, default=Path("/tmp/opencode/e4e_player_probe"))
    args = parser.parse_args()
    args.work_dir.mkdir(parents=True, exist_ok=True)
    args.tmp.mkdir(parents=True, exist_ok=True)
    worlds = {}
    all_pass = True
    for world, paths in WORLDS.items():
        runs = args.tmp / world
        still_default = run_play(paths["bundle"], runs / "still_default", frames=1, walk=False, opt_in=False)
        still_opt = run_play(paths["bundle"], runs / "still_opt", frames=1, walk=False, opt_in=True)
        still_repeat = run_play(paths["bundle"], runs / "still_repeat", frames=1, walk=False, opt_in=True)
        walk_default = run_play(paths["bundle"], runs / "walk_default", frames=4, walk=True, opt_in=False)
        walk_opt = run_play(paths["bundle"], runs / "walk_opt", frames=4, walk=True, opt_in=True)
        diag = still_opt["manifest"].get("support_splat") or {}
        diag_check = validate_diagnostic(diag)
        repeat_digest_ok = (
            value_digest(diag) == value_digest(still_repeat["manifest"].get("support_splat"))
        )
        default_off = (
            "support_splat" not in still_default["manifest"]
            and "support_splat" not in walk_default["manifest"]
        )
        pixel_parity = (
            still_default["frame_hashes"] == still_opt["frame_hashes"]
            and len(still_opt["frame_hashes"]) == 1
        )
        walk_pixel_parity = (
            walk_default["frame_hashes"] == walk_opt["frame_hashes"]
            and len(walk_opt["frame_hashes"]) == 4
        )
        free_roam_out = args.work_dir / f"{world}_free_roam_opt_in.json"
        free_tmp = runs / "free_roam"
        env = {**os.environ, "RHEO_SUPPORT_SPLAT": "1"}
        free_proc = subprocess.run(
            [
                sys.executable, str(ROOT / "scripts/free_roam_gate.py"),
                "--bundle", str(paths["bundle"]),
                "--manifest", str(paths["manifest"]),
                "--out", str(free_roam_out),
                "--tmp", str(free_tmp),
            ],
            cwd=ROOT, env=env, capture_output=True, text=True, timeout=1800,
        )
        free_roam = json.loads(free_roam_out.read_text()) if free_roam_out.exists() else {}
        free_roam_ok = bool(free_proc.returncode == 0 and free_roam.get("pass"))
        levels_out = args.work_dir / f"{world}_opt_in_levels.json"
        levels_proc = subprocess.run(
            [
                sys.executable, str(ROOT / "scripts/coherence_levels_gate.py"),
                "--world", world,
                "--frames-dir", str(free_tmp / "walk"),
                "--manifest", str(free_tmp / "walk" / "manifest.json"),
                "--ledger", str(paths["ledger"]),
                "--label", f"e4e_{world}_opt_in",
                "--out", str(levels_out),
            ],
            cwd=ROOT, capture_output=True, text=True, timeout=1800,
        )
        levels = json.loads(levels_out.read_text()) if levels_out.exists() else {}
        level_levels = levels.get("levels") or {}
        l2 = level_levels.get("continuation_identity") or {}
        l3 = level_levels.get("continuation_structure") or {}
        novel = level_levels.get("novel_continuation") or {}
        levels_measured = bool(
            levels_out.exists()
            and "axes" in l2
            and "axes" in l3
            and novel.get("status") == "measured"
        )
        world_pass = all((
            diag_check["pass"],
            repeat_digest_ok,
            default_off,
            pixel_parity,
            walk_pixel_parity,
            free_roam_ok,
            levels_measured,
        ))
        all_pass &= world_pass
        worlds[world] = {
            "pass": world_pass,
            "diagnostic": diag,
            "diagnostic_checks": diag_check,
            "deterministic_repeat": repeat_digest_ok,
            "default_off": default_off,
            "pixel_parity": pixel_parity,
            "walk_pixel_parity": walk_pixel_parity,
            "frame_sha256": still_opt["frame_hashes"][0],
            "free_roam_opt_in": {
                "pass": free_roam_ok,
                "checks": free_roam.get("checks"),
                "temporal": {
                    k: (free_roam.get("temporal") or {}).get(k)
                    for k in (
                        "max_adjacent_mae", "max_jump_limit",
                        "handoff_frame", "handoff_adjacent_mae", "handoff_limit",
                    )
                },
            },
            "levels": {
                "measured": levels_measured,
                "returncode": levels_proc.returncode,
                "digest": levels.get("digest"),
                "pass": levels.get("pass"),
                "l2_pass": l2.get("pass"),
                "l2_axes": l2.get("axes"),
                "l2_floors_ok": l2.get("floors_ok"),
                "l3_pass": l3.get("pass"),
                "l3_axes": l3.get("axes"),
                "l3_floors_ok": l3.get("floors_ok"),
                "novel_continuation": novel.get("pass"),
            },
        }
        print(f"{world}: pass={world_pass} diag={diag_check['pass']} pixel={pixel_parity and walk_pixel_parity} free_roam={free_roam_ok} levels={levels_measured}", file=sys.stderr)
    report = {
        "schema": "rheo-support-splat-player-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "note": "E4e wires generated clipped support windows into RHEO_SUPPORT_SPLAT=1 player manifest diagnostics using the active stream seed/options/camera. Default-off remains manifest/frame parity; free-roam 9/9 parity holds; canonical L2/L3 are measured and recorded without promotion.",
        "worlds": worlds,
        "pass": all_pass,
    }
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "pass": report["pass"],
        "digest": report["digest"],
        "worlds": {k: {"pass": v["pass"], "l2_pass": v["levels"]["l2_pass"], "l3_pass": v["levels"]["l3_pass"]} for k, v in worlds.items()},
    }, indent=2))
    return 0 if all_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
