#!/usr/bin/env python3
"""E4f probe: opt-in renderer carrier consumption of clipped support forms.

Runs rebuilt Q2 and Pac-Man bundles with default architecture and with
RHEO_SUPPORT_SPLAT_CARRIER=1, checks deterministic rendered output and
manifest carrier accounting, runs the opt-in free-roam gate, and records
canonical L2/L3 measurements on the resulting walk frames.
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

import numpy as np
from PIL import Image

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


def run_play(
    bundle: Path,
    out_dir: Path,
    *,
    frames: int,
    walk: bool,
    carrier: bool,
    poses: list[dict] | None = None,
    env_extra: dict[str, str] | None = None,
) -> dict:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    manifest = out_dir / "manifest.json"
    trace = out_dir / "trace.jsonl"
    env = {**os.environ}
    env.pop("RHEO_SUPPORT_SPLAT_CARRIER", None)
    if carrier:
        env["RHEO_SUPPORT_SPLAT_CARRIER"] = "1"
    if env_extra:
        env.update(env_extra)
    cmd = [
        str(PLAY), "--bundle", str(bundle), "--play", "--frames", str(frames),
        "--width", "320", "--height", "180", "--ssaa", "1", "--fps", "24",
        "--record", str(out_dir), "--manifest", str(manifest), "--trace", str(trace),
    ]
    if walk:
        cmd.append("--walk")
    if poses is not None:
        pose_path = out_dir / "poses.json"
        pose_path.write_text(json.dumps(poses))
        cmd += ["--poses", str(pose_path)]
    subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True, timeout=900, check=True)
    frames_paths = sorted(out_dir.glob("frame_*.png"))
    hashes = [hashlib.sha256(path.read_bytes()).hexdigest() for path in frames_paths]
    image = np.asarray(Image.open(frames_paths[0]).convert("RGB"), dtype=np.float32)
    stats = {
        "mean": round(float(image.mean()), 3),
        "std": round(float(image.std()), 3),
        "black_fraction": round(float((image.sum(axis=2) < 3).mean()), 4),
    }
    return {
        "manifest": json.loads(manifest.read_text()),
        "frame_hashes": hashes,
        "frame_stats": stats,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path,
                        default=Path("/mnt/storage/opencode/e4f_probe/e4f_report.json"))
    parser.add_argument("--work-dir", type=Path,
                        default=Path("/mnt/storage/opencode/e4f_probe"))
    parser.add_argument("--tmp", type=Path, default=Path("/tmp/opencode/e4f_carrier_probe"))
    args = parser.parse_args()
    args.work_dir.mkdir(parents=True, exist_ok=True)
    args.tmp.mkdir(parents=True, exist_ok=True)
    worlds = {}
    renderer_all = True
    parity_all = True
    levels_all = True
    for world, paths in WORLDS.items():
        runs = args.tmp / world
        still_default = run_play(paths["bundle"], runs / "still_default", frames=1, walk=False, carrier=False)
        still_carrier = run_play(paths["bundle"], runs / "still_carrier", frames=1, walk=False, carrier=True)
        still_repeat = run_play(paths["bundle"], runs / "still_repeat", frames=1, walk=False, carrier=True)
        carrier = still_carrier["manifest"].get("support_splat_carrier") or {}
        default_off = "support_splat_carrier" not in still_default["manifest"]
        active = carrier.get("active") is True
        refused = (
            carrier.get("active") is False
            and carrier.get("requested") is True
            and bool(carrier.get("reason"))
        )
        free_roam_out = args.work_dir / f"{world}_free_roam_carrier.json"
        free_tmp = runs / "free_roam"
        env = {**os.environ, "RHEO_SUPPORT_SPLAT_CARRIER": "1"}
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
        portal_trace = free_tmp / "portal" / "trace.jsonl"
        hidden_events = []
        if portal_trace.exists():
            hidden_events = [
                event for event in (
                    json.loads(line) for line in portal_trace.read_text().splitlines() if line.strip()
                )
                if event.get("event") == "handoff" and event.get("hidden")
            ]
        hidden_pose = {}
        hidden_default_hashes = []
        hidden_carrier_hashes = []
        if hidden_events:
            handoff = hidden_events[len(hidden_events) // 2]
            hidden_pose = {
                "position": handoff["position"],
                "yaw": handoff["yaw"],
                "pitch": 0.0,
                "roll": 0.0,
                "fov_deg": 58.7155,
            }
            pose_env = {"RHEO_WARMUP": "0", "RHEO_HOLON_START": "1"}
            hidden_default = run_play(
                paths["bundle"], runs / "hidden_default", frames=1, walk=False,
                carrier=False, poses=[hidden_pose], env_extra=pose_env,
            )
            hidden_carrier = run_play(
                paths["bundle"], runs / "hidden_carrier", frames=1, walk=False,
                carrier=True, poses=[hidden_pose], env_extra=pose_env,
            )
            hidden_default_hashes = hidden_default["frame_hashes"]
            hidden_carrier_hashes = hidden_carrier["frame_hashes"]
        still_same = still_default["frame_hashes"] == still_carrier["frame_hashes"]
        hidden_same = (
            bool(hidden_default_hashes)
            and hidden_default_hashes == hidden_carrier_hashes
        )
        geometry_ok = (
            active
            and carrier.get("forms", 0) > 0
            and carrier.get("triangles", 0) > 0
            and carrier.get("triangles", 0) <= 2 * carrier.get("forms", 0)
            and carrier.get("observed_triangles", 0) > 0
            and carrier.get("inferred_triangles", 0) > 0
        ) or (
            refused
            and carrier.get("forms", 0) == 0
            and carrier.get("triangles", 0) == 0
        )
        # Rich support forms are projected from the same architecture quads,
        # so an active carrier must match default frames exactly; refusal must
        # also keep default frames.
        render_behavior_ok = (active or refused) and still_same and hidden_same
        checks = {
            "default_off": default_off,
            "manifest_present": bool(carrier),
            "active_or_refused": bool(active or refused),
            "geometry": geometry_ok,
            "render_behavior": render_behavior_ok,
            "deterministic": (
                still_carrier["frame_hashes"] == still_repeat["frame_hashes"]
                and value_digest(carrier) == value_digest(still_repeat["manifest"].get("support_splat_carrier"))
            ),
            "frame_visible": (
                still_carrier["frame_stats"]["mean"] > 3.0
                and still_carrier["frame_stats"]["std"] > 1.0
                and still_carrier["frame_stats"]["black_fraction"] < 0.98
            ),
        }
        renderer_pass = all(checks.values())
        levels_out = args.work_dir / f"{world}_carrier_levels.json"
        levels_proc = subprocess.run(
            [
                sys.executable, str(ROOT / "scripts/coherence_levels_gate.py"),
                "--world", world,
                "--frames-dir", str(free_tmp / "walk"),
                "--manifest", str(free_tmp / "walk" / "manifest.json"),
                "--ledger", str(paths["ledger"]),
                "--label", f"e4f_{world}_carrier",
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
        renderer_all &= renderer_pass
        parity_all &= free_roam_ok
        levels_all &= levels_measured
        worlds[world] = {
            "renderer_carrier_pass": renderer_pass,
            "carrier_active": active,
            "carrier_refused": refused,
            "checks": checks,
            "carrier": carrier,
            "frame_stats": still_carrier["frame_stats"],
            "frame_sha256_default": still_default["frame_hashes"][0],
            "frame_sha256_carrier": still_carrier["frame_hashes"][0],
            "hidden_pose": hidden_pose,
            "hidden_frame_sha256_default": hidden_default_hashes[0] if hidden_default_hashes else None,
            "hidden_frame_sha256_carrier": hidden_carrier_hashes[0] if hidden_carrier_hashes else None,
            "free_roam_carrier": {
                "pass": free_roam_ok,
                "checks": free_roam.get("checks"),
                "free_actions": free_roam.get("free_actions"),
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
        print(f"{world}: renderer={renderer_pass} free_roam={free_roam_ok} levels={levels_measured}", file=sys.stderr)
    report = {
        "schema": "rheo-support-splat-carrier-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "note": "E4f/E4g/E4h/E4i project rich support FormSpec patches (geometry + appearance closure) from the same architecture quads under RHEO_SUPPORT_SPLAT_CARRIER=1 for non-planar captures; planar/refused captures keep the measured architecture carrier. E4i propagates measured material pset spatial/order data to inferred forms and adds vertical bevel relief on inferred quads; observed and horizontal supports stay exact. Active carriers must match default frames exactly; default-off, refusal behavior and canonical L2/L3 are measured honestly.",
        "worlds": worlds,
        "renderer_carrier_pass": renderer_all,
        "free_roam_parity_pass": parity_all,
        "l2_l3_measured": levels_all,
        "pass": renderer_all and levels_all,
    }
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "pass": report["pass"],
        "renderer_carrier_pass": report["renderer_carrier_pass"],
        "free_roam_parity_pass": report["free_roam_parity_pass"],
        "l2_l3_measured": report["l2_l3_measured"],
        "digest": report["digest"],
        "worlds": {
            k: {
                "renderer": v["renderer_carrier_pass"],
                "free_roam": v["free_roam_carrier"]["pass"],
                "l2": v["levels"]["l2_axes"],
                "l3": v["levels"]["l3_axes"],
            }
            for k, v in worlds.items()
        },
    }, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
