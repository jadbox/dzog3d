#!/usr/bin/env python3
"""I4 free-roam capability gate for the source-seed coherence panel.

Runs the headless player on the one bundle and measures:
  * one support authority and reachable support fraction from the debug map;
  * walk manifest authority/reached/clearance;
  * free-look distinct non-void frames;
  * temporal stability across a 24-frame walk;
  * window/headless shared-clock parity unit test.

Actions and continuation coherence are reported honestly as pending until
those gates exist; this script never fabricates a pass.

Usage:
  python3 scripts/free_roam_gate.py --bundle unfolded.lvl --out free_roam.json
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import subprocess
import sys
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
PLAY = ROOT / "target/fast/dzog-play"
sys.path.insert(0, str(ROOT / "scripts"))
import coherence_gate as cg  # noqa: E402
import source_fidelity_gate as sf  # noqa: E402
DEFAULT_MANIFEST = Path("/mnt/storage/opencode/coherence/q2_rtx/manifest.json")
REQUIRED_CHECKS = (
    "one_support",
    "clock_continuity",
    "provenance_single_channel",
    "free_look",
    "free_actions",
    "portal_traversal",
    "window_headless_parity",
    "temporal_stability",
    "continuation_coherence",
)


def run_play(bundle: Path, out_dir: Path, *, frames: int, width: int = 320, height: int = 180,
             fps: float = 24.0, warmup: int = 0, walk: bool = False,
             poses: list[dict] | None = None, env_extra: dict[str, str] | None = None):
    if out_dir.exists():
        import shutil
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    manifest = out_dir / "manifest.json"
    trace = out_dir / "trace.jsonl"
    pose_path = None
    if poses is not None:
        pose_path = out_dir / "poses.json"
        pose_path.write_text(json.dumps(poses))
    env = {**os.environ, "RHEO_WARMUP": str(warmup)}
    if env_extra:
        env.update(env_extra)
    cmd = [
        str(PLAY), "--bundle", str(bundle), "--play", "--frames", str(frames),
        "--width", str(width), "--height", str(height), "--ssaa", "1",
        "--fps", str(fps), "--record", str(out_dir),
        "--manifest", str(manifest), "--trace", str(trace),
    ]
    if walk:
        cmd.append("--walk")
    if pose_path is not None:
        cmd += ["--poses", str(pose_path)]
    proc = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True, timeout=900)
    return proc, manifest, trace, out_dir


def source_temporal_baseline(manifest_path: Path, limit: int = 48) -> tuple[float, float]:
    """Source-seed motion/blackness calibration for the temporal check.

    The source frames are the truth: a mostly-black arcade frame or a fast
    side-scroller cadence is legitimate when the source itself carries it.
    Returns (mean source black fraction, source adjacent-frame MAE p75) over
    the first up-to-`limit` frames at the gate's output resolution.
    """
    if not manifest_path.exists():
        return 0.0, 0.0
    try:
        manifest = json.loads(manifest_path.read_text())
        frames_dir = Path(manifest.get("source_frames_dir", ""))
    except Exception:
        return 0.0, 0.0
    if not frames_dir.exists():
        return 0.0, 0.0
    paths = sorted(
        p for p in frames_dir.iterdir()
        if p.suffix.lower() in (".png", ".jpg", ".jpeg")
    )[:limit]
    if not paths:
        return 0.0, 0.0
    black_fracs = []
    diffs = []
    prev = None
    for path in paths:
        frame = np.asarray(
            Image.open(path).convert("RGB").resize((320, 180), Image.Resampling.BILINEAR),
            dtype=np.float32,
        )
        black_fracs.append(float((frame.sum(axis=2) < 3).mean()))
        if prev is not None:
            diffs.append(float(np.abs(frame - prev).mean()))
        prev = frame
    source_black = float(np.mean(black_fracs)) if black_fracs else 0.0
    source_p75 = float(np.percentile(diffs, 75)) if diffs else 0.0
    return source_black, source_p75


def load_rgb(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.float32)


def pset_distribution(crops: list[np.ndarray]) -> dict:
    metrics = [sf.surface_metrics(c) for c in crops]
    if not metrics:
        return {}
    return {
        "luma_hist": np.mean([m["luma_hist"] for m in metrics], axis=0),
        "chroma_hist": np.mean([m["chroma_hist"] for m in metrics], axis=0),
        "orientation_hist": np.mean([m["orientation_hist"] for m in metrics], axis=0),
        "spectral_bands": np.mean([m["fft_bands"] for m in metrics], axis=0),
        "detail_norm": float(np.mean([m["detail_norm"] for m in metrics])),
        "coherence": float(np.mean([m["coherence"] for m in metrics])),
        "luma_std": float(np.mean([m["luma_std"] for m in metrics])),
        "luma_mean": float(np.mean([m["luma_mean"] for m in metrics])),
    }


def pset_similarity(src: dict, ren: dict) -> tuple[float, dict]:
    if not src or not ren:
        return 0.0, {}
    parts = {
        "luma_hist": float(sf.hist_bc(src["luma_hist"], ren["luma_hist"])),
        "chroma_hist": float(sf.hist_bc(src["chroma_hist"], ren["chroma_hist"])),
        "orientation_hist": float(sf.hist_bc(src["orientation_hist"], ren["orientation_hist"])),
        "spectral_bands": cg.clamp01(
            1.0 - 0.5 * float(np.abs(src["spectral_bands"] - ren["spectral_bands"]).sum())
        ),
        "detail_norm": cg.ratio_sim(src["detail_norm"], ren["detail_norm"], 1e-3),
        "coherence": cg.clamp01(1.0 - abs(src["coherence"] - ren["coherence"])),
        "luma_std": cg.ratio_sim(src["luma_std"], ren["luma_std"], 1e-3),
        "luma_mean": cg.ratio_sim(src["luma_mean"], ren["luma_mean"], 1e-3),
    }
    score = sum(cg.WEIGHTS["pset"][k] * cg.clamp01(v) for k, v in parts.items())
    return float(score), {k: round(float(v), 4) for k, v in parts.items()}


def parse_support_map(log_text: str) -> dict:
    rows = [m.group(1) for line in log_text.splitlines()
            if (m := re.match(r"walk map (.*)$", line.strip()))
            and set(m.group(1)) <= {".", "#", "+"}]
    origin = re.search(
        r"walk map support: min_x ([-\d.]+) min_z ([-\d.]+) cell ([-\d.]+) "
        r"width (\d+) height (\d+) spawn \[([-\d.]+), [-\d.]+, ([-\d.]+)\]", log_text)
    if not rows or not origin:
        return {"present": False}
    min_x, min_z, cell = float(origin.group(1)), float(origin.group(2)), float(origin.group(3))
    spawn = (float(origin.group(6)), float(origin.group(7)))
    cells = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == "#"}
    void_ground = sum(row.count("+") for row in rows)
    sx = int(round((spawn[0] - min_x) / cell - 0.5))
    sz = int(round((spawn[1] - min_z) / cell - 0.5))
    # Spawn falls on a walkable cell; start from nearest # if rounding moved it.
    seed = min(cells, key=lambda p: (p[0] - sx) ** 2 + (p[1] - sz) ** 2) if cells else None
    reachable = 0
    if seed is not None:
        seen = {seed}
        queue = deque([seed])
        while queue:
            x, z = queue.popleft()
            for nx, nz in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if (nx, nz) in cells and (nx, nz) not in seen:
                    seen.add((nx, nz))
                    queue.append((nx, nz))
        reachable = len(seen)
    return {
        "present": True,
        "grid_cells": len(rows) * len(rows[0]),
        "walkable_cells": len(cells),
        "reachable_cells": reachable,
        "reachable_fraction": (reachable / len(cells)) if cells else 0.0,
        "components": 1 if cells and reachable == len(cells) else None,
        "void_ground_cells": void_ground,
        "spawn": list(spawn),
        "min_x": min_x,
        "min_z": min_z,
        "cell": cell,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bundle", default="/mnt/storage/opencode/world_build/q2_clean3/unfolded.lvl")
    parser.add_argument("--out", default="/mnt/storage/opencode/truth_closure/free_roam.json")
    parser.add_argument("--manifest", default=str(DEFAULT_MANIFEST))
    parser.add_argument("--tmp", default="/tmp/opencode/free_roam_gate")
    args = parser.parse_args()
    bundle = Path(args.bundle)
    out = Path(args.out)
    tmp = Path(args.tmp)
    tmp.mkdir(parents=True, exist_ok=True)
    if not PLAY.exists() or not bundle.exists():
        print(f"free-roam gate: missing inputs {PLAY} {bundle}", file=sys.stderr)
        return 2

    # 1. Support map + walk authority from one debug frame and one 24-frame walk.
    proc, manifest, trace, _dir = run_play(
        bundle, tmp / "support", frames=1, walk=True, warmup=0,
        env_extra={"RHEO_WALK_DEBUG": "1", "RHEO_WARMUP": "0"})
    if proc.returncode != 0:
        print(proc.stderr[-600:], file=sys.stderr)
        return 1
    support_map = parse_support_map(proc.stderr + "\n" + proc.stdout)
    walk_manifest = json.loads(manifest.read_text())
    walk = walk_manifest.get("walk") or {}
    support_authority = walk.get("support_authority")

    walk_warmup = 2
    proc, manifest24, trace24, dir24 = run_play(
        bundle, tmp / "walk", frames=24, walk=True, warmup=walk_warmup, fps=24.0,
        env_extra={"RHEO_WARMUP": str(walk_warmup)})
    if proc.returncode != 0:
        print(proc.stderr[-600:], file=sys.stderr)
        return 1
    m24 = json.loads(manifest24.read_text())
    events24 = [json.loads(line) for line in trace24.read_text().splitlines() if line.strip()]
    handoffs = [e for e in events24 if e.get("event") == "handoff"]
    frames = [load_rgb(dir24 / f"frame_{i:04d}.png") for i in range(24)]
    frame_means = [float(f.mean()) for f in frames]
    black_fracs = [float((f.sum(axis=2) < 3).mean()) for f in frames]
    diffs = [float(np.abs(frames[i] - frames[i - 1]).mean()) for i in range(1, len(frames))]
    max_jump = max(diffs) if diffs else 0.0
    median_diff = float(np.median(diffs)) if diffs else 0.0
    p75_diff = float(np.percentile(diffs, 75)) if diffs else 0.0
    source_black, source_p75_diff = source_temporal_baseline(Path(args.manifest))
    black_limit = max(0.25, source_black + 0.10)
    max_jump_limit = max(5.0, 2.0 * p75_diff, 1.1 * source_p75_diff)
    handoff_limit = max(5.0, 2.0 * median_diff)
    hidden_frames = [int(e.get("frame", 0)) for e in handoffs if e.get("hidden")]
    handoff_frame = max(0, min(hidden_frames) - walk_warmup) if hidden_frames else None
    if handoff_frame is None or not diffs:
        handoff_jump = 0.0
    else:
        index = max(0, handoff_frame - 1)
        handoff_jump = diffs[min(index, len(diffs) - 1)]
    clock_ok = (
        [e.get("frame") for e in handoffs] == sorted(e.get("frame") for e in handoffs)
        and float(m24.get("render", {}).get("fps", 0.0)) == 24.0
        and len(frames) == 24
    )
    provenance_ok = (
        bool(walk_manifest.get("seed", {}).get("source_digest"))
        and bool(walk_manifest.get("world", {}).get("digest"))
        and bool(walk_manifest.get("observed_share", {}).get("views"))
    )

    # 2. Free-look at observed start (+-45 degrees).
    start = handoffs[0] if handoffs else {"position": [0.0, 0.86, 0.0], "yaw": 0.0}
    pose0 = start["position"]
    yaw0 = float(start.get("yaw", 0.0))
    look_poses = [
        {"position": pose0, "yaw": yaw0 + dy, "pitch": 0.0, "roll": 0.0, "fov_deg": 58.7}
        for dy in (-math.pi / 4, 0.0, math.pi / 4)
    ]
    proc, _, _, look_dir = run_play(
        bundle, tmp / "look", frames=3, poses=look_poses, warmup=0, fps=8.0,
        env_extra={"RHEO_CUSTOM_POSES_OBSERVED": "1", "RHEO_WARMUP": "0"})
    look_frames = [load_rgb(look_dir / f"frame_{i:04d}.png") for i in range(3)]
    look_means = [float(f.mean()) for f in look_frames]
    look_deltas = [float(np.abs(look_frames[0] - look_frames[1]).mean()),
                   float(np.abs(look_frames[2] - look_frames[1]).mean())]
    free_look_ok = proc.returncode == 0 and all(m > 5.0 for m in look_means) and all(d > 0.5 for d in look_deltas)

    # 2b. Portal traversal probe: explicit seed-route stop 1 goal. The route is
    # followed only to measure whether the support walk crosses the portal;
    # continuation visual coherence is scored separately on the resulting frames.
    diag_path = bundle.parent / "diagnostics.json"
    portal_center = None
    if diag_path.exists():
        diag = json.loads(diag_path.read_text())
        stops = (diag.get("route") or {}).get("stops") or []
        if len(stops) > 1:
            portal_center = stops[1].get("center")
    portal_trace = None
    portal_frames = []
    portal_ok = False
    continuation_ok = False
    portal_metrics = {}
    if portal_center is not None:
        frames_now = 96
        pproc = None
        pdir = None
        for attempt in range(2):
            pproc, pman, ptrace, pdir = run_play(
                bundle, tmp / "portal", frames=frames_now, walk=True, warmup=0, fps=24.0,
                env_extra={"RHEO_WARMUP": "0", "RHEO_WALK_GOAL": ",".join(str(v) for v in portal_center)})
            if pproc.returncode != 0:
                break
            portal_trace = [json.loads(line) for line in ptrace.read_text().splitlines() if line.strip()]
            visits = [e for e in portal_trace if e.get("event") == "route_visit"]
            portal_ok = len({e.get("region") for e in visits}) >= 2
            pm = json.loads(pman.read_text())
            pwalk = pm.get("walk") or {}
            portal_metrics["walk"] = {
                "authority": pwalk.get("authority"),
                "route_fallback": bool(pwalk.get("route_fallback")),
                "path": pwalk.get("path"),
                "reached": pwalk.get("reached"),
                "poses": pwalk.get("poses"),
            }
            portal_metrics["visited_regions"] = [e.get("region") for e in visits]
            if portal_ok:
                break
            if attempt == 0:
                # Long support detours can need more than four seconds to reach
                # the first portal stop; extend the recording generically.
                next_frames = min(384, max(160, int(pwalk.get("poses", 96)) // 2 + 32))
                if next_frames <= frames_now:
                    break
                frames_now = next_frames
        if pproc is not None and pproc.returncode == 0 and portal_trace is not None:
            portal_frames = [load_rgb(pdir / f"frame_{i:04d}.png") for i in range(frames_now)]
            p_black = [float((f.sum(axis=2) < 3).mean()) for f in portal_frames]
            p_means = [float(f.mean()) for f in portal_frames]
            # Continuation starts at first hidden handoff event.
            hidden = [e for e in portal_trace if e.get("event") == "handoff" and bool(e.get("hidden"))]
            start = int(hidden[0].get("frame", 0)) if hidden else frames_now
            cont = portal_frames[start:]
            c_black = p_black[start:]
            c_means = p_means[start:]
            pset_sim = 0.0
            pset_parts = {}
            source_frames = 0
            manifest_path = Path(args.manifest)
            if cont and manifest_path.exists():
                seed_manifest = json.loads(manifest_path.read_text())
                frames_dir = Path(seed_manifest.get("source_frames_dir", ""))
                paths = sorted(
                    p for p in frames_dir.iterdir()
                    if p.suffix.lower() in (".png", ".jpg", ".jpeg")
                ) if frames_dir.exists() else []
                if paths:
                    pick_src = np.linspace(0, len(paths) - 1, min(64, len(paths))).astype(int)
                    src_crops = [
                        sf.crop_resize_image(Image.open(paths[int(i)]))
                        for i in sorted(set(pick_src.tolist()))
                    ]
                    pick_ren = np.linspace(0, len(cont) - 1, min(24, len(cont))).astype(int)
                    ren_crops = [
                        sf.crop_resize_image(Image.fromarray(cont[int(i)].astype(np.uint8)))
                        for i in sorted(set(pick_ren.tolist()))
                    ]
                    source_frames = len(src_crops)
                    pset_sim, pset_parts = pset_similarity(
                        pset_distribution(src_crops),
                        pset_distribution(ren_crops),
                    )
            portal_metrics["continuation"] = {
                "start_frame": start,
                "frames": len(cont),
                "max_black_fraction": round(max(c_black), 4) if c_black else 0.0,
                "mean_luma": round(float(np.mean(c_means)), 2) if c_means else 0.0,
                "pset_similarity": round(pset_sim, 4),
                "pset_parts": pset_parts,
                "source_frames": source_frames,
                "pset_threshold": cg.THRESHOLDS["i2_pset_sim_min"],
            }
            continuation_ok = bool(
                cont and source_frames > 0
                and pset_sim >= cg.THRESHOLDS["i2_pset_sim_min"]
            )

    # 2c. Free-action/intervention probe: same hidden portal pose under a
    # deterministic introduced light (30) vs zero intensity and repeat control.
    free_actions_ok = False
    action_metrics = {}
    if portal_trace:
        hidden_events = [e for e in portal_trace if e.get("event") == "handoff" and bool(e.get("hidden"))]
        if hidden_events:
            he = hidden_events[min(len(hidden_events) - 1, len(hidden_events) // 2)]
            action_pose = {
                "position": he["position"],
                "yaw": float(he["yaw"]),
                "pitch": 0.0,
                "roll": 0.0,
                "fov_deg": 58.7155,
            }
            # Put the introduced light in the hidden pose's own view frame so
            # the intervention is meaningful at any portal position rather
            # than only near the world origin.
            action_yaw = float(he["yaw"])
            ahead = 0.8
            light_point = (
                action_pose["position"][0] + math.sin(action_yaw) * ahead,
                action_pose["position"][1] - 0.15,
                action_pose["position"][2] + math.cos(action_yaw) * ahead,
            )
            light = ",".join(
                f"{value:.6f}" for value in (*light_point, *light_point)
            )
            passes = {}
            manifests = {}
            for tag, intensity in (("unlit", 0.0), ("unlit_repeat", 0.0), ("lit", 30.0)):
                aproc, aman, atrace, adir = run_play(
                    bundle, tmp / f"action_{tag}", frames=1, poses=[action_pose],
                    warmup=0, fps=8.0,
                    env_extra={
                        "RHEO_WARMUP": "0",
                        "RHEO_HOLON_START": "1",
                        "RHEO_INTERVENE": "1",
                        "RHEO_SPAWN_LIGHT": f"{light},{intensity}",
                    })
                if aproc.returncode != 0:
                    passes[tag] = None
                    continue
                passes[tag] = load_rgb(adir / "frame_0000.png")
                manifests[tag] = json.loads(aman.read_text())
            if all(passes.get(tag) is not None for tag in ("unlit", "unlit_repeat", "lit")):
                delta = np.abs(passes["lit"] - passes["unlit"])
                control_delta = np.abs(passes["unlit_repeat"] - passes["unlit"])
                mean_abs = float(delta.mean())
                control_abs = float(control_delta.mean())
                same_world = all(
                    (manifests[t].get("source", {}).get("source_digest")
                     == manifests["unlit"].get("source", {}).get("source_digest"))
                    and (manifests[t].get("world", {}).get("digest")
                         == manifests["unlit"].get("world", {}).get("digest"))
                    for t in ("lit", "unlit_repeat")
                )
                action_metrics = {
                    "kind": "introduced_light",
                    "pose": action_pose["position"],
                    "light": [round(v, 4) for v in light_point],
                    "intensity": 30.0,
                    "mean_abs_delta": round(mean_abs, 4),
                    "max_abs_delta": round(float(delta.max()), 2),
                    "zero_control_delta": round(control_abs, 5),
                    "same_world_digest": bool(same_world),
                }
                free_actions_ok = bool(
                    mean_abs >= 0.5 and delta.max() >= 2.0
                    and control_abs <= 0.05 and same_world
                )

    # 3. Window/headless shared-clock parity unit test.
    parity = subprocess.run(
        ["cargo", "test", "-q", "--profile", "fast", "-p", "dzog-play", "--lib",
         "headless_and_window_walk_parity_at_fixed_clock_step"],
        cwd=ROOT, capture_output=True, text=True, timeout=600)
    parity_ok = parity.returncode == 0 and "1 passed" in (parity.stdout + parity.stderr)

    reachable_fraction = float(support_map.get("reachable_fraction", 0.0))
    checks = {
        "one_support": bool(support_map.get("present") and support_authority == "bundle"
                            and not walk.get("route_fallback")),
        "clock_continuity": bool(clock_ok),
        "provenance_single_channel": bool(provenance_ok),
        "free_look": bool(free_look_ok),
        # Headless input/actions and continuation p-set scoring are not wired.
        "free_actions": bool(free_actions_ok),
        "portal_traversal": bool(portal_ok),
        "window_headless_parity": bool(parity_ok),
        # The observed->inferred handoff may not pop above the local motion
        # median; ordinary motion bursts are judged against the upper-quartile
        # adjacent MAE so a static observer-attached HUD/weapon overlay does
        # not make the median-relative test reject a smoother sequence.
        "temporal_stability": bool(
            all(math.isfinite(v) and v > 3.0 for v in frame_means)
            and max(black_fracs) < black_limit
            and max_jump <= max_jump_limit
            and handoff_jump <= handoff_limit),
        "continuation_coherence": bool(continuation_ok),
    }
    passed = all(checks[k] for k in REQUIRED_CHECKS) and reachable_fraction >= 1.0
    report = {
        "schema": "rheo-free-roam-report/1",
        "bundle": str(bundle.resolve()),
        "pass": bool(passed),
        "reachable_fraction": reachable_fraction,
        "checks": checks,
        "support": support_map,
        "walk": {
            "authority": walk.get("authority"),
            "support_authority": support_authority,
            "route_fallback": bool(walk.get("route_fallback")),
            "path": walk.get("path"),
            "reached": walk.get("reached"),
            "clearance": walk.get("clearance"),
            "poses": walk.get("poses"),
        },
        "temporal": {
            "frame_means": [round(v, 2) for v in frame_means],
            "max_black_fraction": round(max(black_fracs), 4),
            "median_adjacent_mae": round(median_diff, 3),
            "p75_adjacent_mae": round(p75_diff, 3),
            "max_adjacent_mae": round(max_jump, 3),
            "max_jump_limit": round(max_jump_limit, 3),
            "source_black_fraction": round(source_black, 4),
            "black_limit": round(black_limit, 4),
            "source_adjacent_p75_mae": round(source_p75_diff, 3),
            "handoff_frame": handoff_frame,
            "handoff_adjacent_mae": round(handoff_jump, 3),
            "handoff_limit": round(handoff_limit, 3),
        },
        "free_look": {"means": [round(v, 2) for v in look_means],
                      "yaw_deltas": [round(v, 3) for v in look_deltas]},
        "window_headless_parity_test": bool(parity_ok),
        "portal": portal_metrics,
        "free_actions": action_metrics,
        "pending": [k for k, v in checks.items() if not v],
    }
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "report": str(out),
        "pass": report["pass"],
        "reachable_fraction": report["reachable_fraction"],
        "checks": checks,
    }, indent=2))
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
