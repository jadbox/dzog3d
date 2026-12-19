#!/usr/bin/env python3
"""X4 free-roam handoff / parity probe (in-progress X4 evidence).

Covers the shared observed->inferred handoff law, ±45° free-look, boundary pose
sweep through 10 m, and a 10 m support-backed walk across the frontier with the
single shared clock/support. Window adapter handoff is covered by the shared
ObservedHandoff test and existing headless/window parity unit tests; window
free-roam collision/streaming unification remains open.
"""
from __future__ import annotations

import hashlib
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import source_fidelity_gate as sf

ROOT = Path(__file__).resolve().parent.parent
PLAY = ROOT / "target/fast/dzog-play"
BUNDLE = Path(
    os.environ.get(
        "X4_BUNDLE", "/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl"
    )
)
OBS_START = Path(
    os.environ.get("X4_OBSERVED_START", "/mnt/storage/opencode/truth_closure/observed_start.json")
)
OUT = Path(os.environ.get("X4_OUT", "/mnt/storage/opencode/truth_closure/x4_freeroam.json"))
TMP = Path(os.environ.get("X4_TMP", "/tmp/opencode/x4_gate"))
WIDTH, HEIGHT = 512, 288
WALK_W, WALK_H = 320, 180
WARMUP = 4


def luma(rgb: np.ndarray) -> np.ndarray:
    return 0.2126 * rgb[..., 0] + 0.7152 * rgb[..., 1] + 0.0722 * rgb[..., 2]


def load_frames(directory: Path, count: int) -> list[np.ndarray]:
    frames = []
    for index in range(count):
        path = directory / f"frame_{index:04d}.png"
        if not path.exists():
            raise RuntimeError(f"missing frame {path}")
        frames.append(np.asarray(Image.open(path).convert("RGB"), dtype=np.float32))
    return frames


def run_play(
    poses: list[dict] | None,
    out_dir: Path,
    manifest: Path,
    trace: Path,
    *,
    frames: int,
    fps: float,
    width: int,
    height: int,
    warmup: int,
    walk: bool = False,
    env_extra: dict[str, str] | None = None,
) -> tuple[subprocess.CompletedProcess, float]:
    if out_dir.exists():
        import shutil

        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    pose_path = None
    if poses is not None:
        pose_path = out_dir.with_suffix(".poses.json")
        pose_path.write_text(json.dumps(poses, indent=2))
    env = {
        **os.environ,
        "RHEO_STREAM_STEP": "8",
        "RHEO_WARMUP": str(warmup),
    }
    if env_extra:
        env.update(env_extra)
    cmd = [
        str(PLAY),
        "--bundle",
        str(BUNDLE),
        "--play",
        "--frames",
        str(frames),
        "--fps",
        str(fps),
        "--width",
        str(width),
        "--height",
        str(height),
        "--record",
        str(out_dir),
        "--manifest",
        str(manifest),
        "--trace",
        str(trace),
    ]
    if pose_path is not None:
        cmd += ["--poses", str(pose_path)]
    if walk:
        cmd += ["--walk"]
    started = time.perf_counter()
    proc = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True, timeout=600)
    elapsed = time.perf_counter() - started
    if proc.returncode != 0:
        raise RuntimeError(
            f"dzog-play failed rc={proc.returncode}: {(proc.stderr or proc.stdout)[-600:]}"
        )
    return proc, elapsed


def trace_handoffs(path: Path) -> list[dict]:
    events = []
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        if row.get("event") == "handoff":
            events.append(row)
    return events


def progression_axis(bundle: Path, pose: list[float], fallback_yaw: float) -> list[float]:
    """Certified world progression direction (toward the route centroid).

    The observed-start camera yaw is not guaranteed to align with the seed
    route; the boundary sweep must follow the world's progression axis so it
    crosses observed -> inferred support instead of walking through a side
    wall into the closed void.
    """
    try:
        sha = hashlib.sha256(bundle.read_bytes()).hexdigest()
        build_dir, _manifest, _candidates = sf.discover_build_dir(bundle, sha)
        if build_dir is not None:
            diag = json.loads((build_dir / "diagnostics.json").read_text())
            centers = [
                s["center"]
                for s in (diag.get("route") or {}).get("stops", [])
                if isinstance(s.get("center"), list) and len(s["center"]) >= 3
            ]
            if centers:
                cx = sum(float(c[0]) for c in centers) / len(centers)
                cz = sum(float(c[2]) for c in centers) / len(centers)
                dx, dz = cx - pose[0], cz - pose[2]
                length = math.hypot(dx, dz)
                if length > 0.5:
                    return [dx / length, 0.0, dz / length]
    except Exception:
        pass
    return [math.sin(fallback_yaw), 0.0, math.cos(fallback_yaw)]


def main() -> int:
    TMP.mkdir(parents=True, exist_ok=True)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    if not PLAY.exists() or not BUNDLE.exists() or not OBS_START.exists():
        print(f"x4 gate: missing inputs {PLAY} {BUNDLE} {OBS_START}", file=sys.stderr)
        return 2
    obs = json.loads(OBS_START.read_text())
    ref = obs["reference"]
    pose0 = list(ref["position"])
    yaw0 = float(ref["yaw"])
    pitch = float(ref["pitch"])
    fov = float(ref["fov_deg"])
    axis = [math.sin(yaw0), 0.0, math.cos(yaw0)]
    sweep_axis = progression_axis(BUNDLE, pose0, yaw0)
    sweep_yaw = math.atan2(sweep_axis[0], sweep_axis[2])
    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    # 1. Shared handoff and adapter parity unit tests.
    started = time.perf_counter()
    cargo = subprocess.run(
        ["cargo", "test", "--profile", "fast", "-p", "dzog-play", "--lib"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=600,
    )
    test_seconds = time.perf_counter() - started
    summary = ""
    for line in cargo.stdout.splitlines():
        if line.startswith("test result:"):
            summary = line
    check(
        "dzog-play adapter parity, clock/support, renderer carrier and shared handoff tests pass",
        cargo.returncode == 0 and "0 failed" in summary,
        f"{summary} ({test_seconds:.2f}s)",
    )

    window_source = (ROOT / "crates/dzog-play/src/play_window.rs").read_text()
    check(
        "window free camera uses the shared FieldSupport collision/eye law",
        "if let Some((support, eye)) = self.support.as_ref()" in window_source
        and "support.walkable_at(trial[0], trial[2])" in window_source
        and "self.scene.camera.position[1] = ground - support.down_y * *eye" in window_source,
        "play_window.rs free-camera movement reads shared support",
    )
    check(
        "window observed handoff uses the shared ObservedHandoff and gates observed passes/witness",
        "crate::scene_runtime::observed_handoff(" in window_source
        and "self.renderer.set_observed_hidden(handoff.hidden)" in window_source
        and "!self.observed_hidden" in window_source,
        "play_window.rs handoff + observed GPU/CPU/witness gates",
    )
    check(
        "window stream slide is world-fixed recentered unfold with carrier/support/clock update (no treadmill shift)",
        "crate::play::shift_pack(" not in window_source
        and "crate::play::shift_scene(" not in window_source
        and "support.shift([" not in window_source
        and "window stream slide: origin" in window_source
        and "unfold_brick(" in window_source
        and "build_support_with_config(" in window_source
        and "replace_exact_architecture_records(" in window_source
        and "rebase_frame_clock(&self.clock)" in window_source,
        "play_window.rs unified world-fixed slide path",
    )

    distances = [0.0, 0.3, 0.49, 0.5, 0.51, 0.95, 2.0, 10.0]
    boundary_poses = [
        {
            "position": [
                pose0[0] + sweep_axis[0] * d,
                pose0[1],
                pose0[2] + sweep_axis[2] * d,
            ],
            "yaw": sweep_yaw,
            "pitch": pitch,
            "roll": 0.0,
            "fov_deg": fov,
        }
        for d in distances
    ]
    bound_dir = TMP / "boundary"
    bound_manifest = TMP / "boundary.json"
    bound_trace = TMP / "boundary.jsonl"
    _p, bound_sec = run_play(
        boundary_poses,
        bound_dir,
        bound_manifest,
        bound_trace,
        frames=len(boundary_poses),
        fps=8.0,
        width=WIDTH,
        height=HEIGHT,
        warmup=WARMUP,
    )
    ctl_dir = TMP / "boundary_inferred"
    ctl_manifest = TMP / "boundary_inferred.json"
    ctl_trace = TMP / "boundary_inferred.jsonl"
    _p, ctl_sec = run_play(
        boundary_poses,
        ctl_dir,
        ctl_manifest,
        ctl_trace,
        frames=len(boundary_poses),
        fps=8.0,
        width=WIDTH,
        height=HEIGHT,
        warmup=WARMUP,
        env_extra={"RHEO_HOLON_START": "1"},
    )
    events = trace_handoffs(bound_trace)
    recorded = events[-len(boundary_poses):]
    got_d = [round(float(e["moved_distance"]), 3) for e in recorded]
    hidden_ok = all(
        (not bool(e["hidden"])) == (d < 0.5)
        for d, e in zip(distances, recorded)
    )
    check(
        "boundary pose sweep (0..10 m) switches observed→inferred at the shared 0.5 m handoff",
        len(recorded) == len(distances)
        and all(abs(a - b) < 0.002 for a, b in zip(got_d, distances))
        and hidden_ok,
        f"distances={got_d} hidden={[bool(e['hidden']) for e in recorded]}",
    )
    check(
        "handoff has no alpha double exposure (transition stays zero, inferred-start control hidden)",
        all(float(e.get("transition", 0.0)) == 0.0 for e in events)
        and all(bool(e["hidden"]) for e in trace_handoffs(ctl_trace)),
        f"events={len(events)} ctl_hidden={[bool(e['hidden']) for e in trace_handoffs(ctl_trace)][-4:]}",
    )
    bound_frames = load_frames(bound_dir, len(boundary_poses))
    ctl_frames = load_frames(ctl_dir, len(boundary_poses))
    lumas = [round(float(luma(frame).mean()), 2) for frame in bound_frames]
    check(
        "boundary sweep frames are finite and non-void across observed and inferred sides",
        all(math.isfinite(v) and v > 5.0 for v in lumas)
        and all(np.isfinite(frame).all() for frame in bound_frames),
        f"luma={lumas} seconds={bound_sec:.2f}",
    )
    observed_diff = float(np.abs(bound_frames[0] - ctl_frames[0]).mean())
    late_diffs = [
        float(np.abs(bound_frames[i] - ctl_frames[i]).mean())
        for i, d in enumerate(distances)
        if d >= 2.0
    ]
    check(
        "observed start uses observed projection while >=2 m hidden frames match inferred control (no page leak)",
        observed_diff > 5.0 and max(late_diffs) <= 0.05,
        f"observed_diff={observed_diff:.3f} late_diffs={[round(v,4) for v in late_diffs]}",
    )
    bound_manifest_data = json.loads(bound_manifest.read_text())
    check(
        "manifest records shared handoff state and final observed hidden",
        bool(bound_manifest_data.get("handoff", {}).get("hidden"))
        and float(bound_manifest_data["handoff"]["moved_distance"]) >= 10.0,
        json.dumps(bound_manifest_data.get("handoff")),
    )

    # 2. ±45° free-look at the observed start and after the handoff.
    look_poses = []
    for dy in (-math.pi / 4, 0.0, math.pi / 4):
        for d in (0.0, 2.0):
            look_poses.append(
                {
                    "position": [pose0[0] + axis[0] * d, pose0[1], pose0[2] + axis[2] * d],
                    "yaw": yaw0 + dy,
                    "pitch": pitch,
                    "roll": 0.0,
                    "fov_deg": fov,
                }
            )
    look_dir = TMP / "look"
    look_manifest = TMP / "look.json"
    look_trace = TMP / "look.jsonl"
    _p, look_sec = run_play(
        look_poses,
        look_dir,
        look_manifest,
        look_trace,
        frames=len(look_poses),
        fps=8.0,
        width=WIDTH,
        height=HEIGHT,
        warmup=WARMUP,
    )
    look_frames = load_frames(look_dir, len(look_poses))
    look_lumas = [round(float(luma(f).mean()), 2) for f in look_frames]
    yaw_deltas = [
        float(np.abs(look_frames[0] - look_frames[1]).mean()),
        float(np.abs(look_frames[2] - look_frames[1]).mean()),
        float(np.abs(look_frames[3] - look_frames[4]).mean()),
        float(np.abs(look_frames[5] - look_frames[4]).mean()),
    ]
    check(
        "±45° free-look renders distinct non-void observed-start and inferred frames",
        all(v > 5.0 for v in look_lumas) and all(v > 0.5 for v in yaw_deltas),
        f"luma={look_lumas} yaw_deltas={[round(v,2) for v in yaw_deltas]} seconds={look_sec:.2f}",
    )

    # 3. 10 m support-backed walk across the boundary, one shared clock/support.
    walk_dir = TMP / "walk"
    walk_manifest = TMP / "walk.json"
    walk_trace = TMP / "walk.jsonl"
    walk_frames = 24
    walk_proc, walk_sec = run_play(
        None,
        walk_dir,
        walk_manifest,
        walk_trace,
        frames=walk_frames,
        fps=4.0,
        width=WALK_W,
        height=WALK_H,
        warmup=2,
        walk=True,
        env_extra={
            "RHEO_WALK_SPEED": "2.0",
            "RHEO_WALK_DISTANCE": "10",
        },
    )
    walk_events = trace_handoffs(walk_trace)
    walk_data = json.loads(walk_manifest.read_text())
    walk_summary = walk_data.get("walk") or {}
    final_d = float(walk_data.get("handoff", {}).get("moved_distance", 0.0))
    walk_positions = [
        [float(v) for v in e.get("position", [0.0, 0.0, 0.0])]
        for e in walk_events
    ]
    walk_path_m = sum(
        math.dist(a, b)
        for a, b in zip(walk_positions, walk_positions[1:])
    )
    distances_ok = all(
        later >= earlier - 1e-4
        for earlier, later in zip(
            [e["moved_distance"] for e in walk_events],
            [e["moved_distance"] for e in walk_events[1:]],
        )
    )
    check(
        "support-backed walk (field_walk path >=10 m) crosses handoff monotonically on the shared support",
        walk_summary.get("reached") is True
        and walk_summary.get("authority") == "support"
        and float(walk_summary.get("clearance", 0.0)) >= 0.25
        and walk_summary.get("support_authority") == "bundle"
        and float(walk_summary.get("path", 0.0)) >= 10.0
        and final_d >= 2.0
        and distances_ok,
        f"reached={walk_summary.get('reached')} authority={walk_summary.get('authority')} "
        f"clearance={walk_summary.get('clearance')} planned_path={walk_summary.get('path')} "
        f"walked={walk_path_m:.3f} m moved_from_start={final_d:.3f} "
        f"support={walk_summary.get('support_authority')}",
    )
    check(
        "walk handoff stays binary (no double exposure) and every recorded frame is non-void",
        all(float(e.get("transition", 0.0)) == 0.0 for e in walk_events)
        and any(not bool(e["hidden"]) for e in walk_events)
        and any(bool(e["hidden"]) for e in walk_events)
        and all(
            np.isfinite(frame).all() and float(luma(frame).mean()) > 3.0
            for frame in load_frames(walk_dir, walk_frames)
        )
        and "stream unfold:" not in (walk_proc.stderr or ""),
        f"events={len(walk_events)} hidden_events={sum(bool(e['hidden']) for e in walk_events)} "
        f"seconds={walk_sec:.2f}",
    )

    passed = all(c["ok"] for c in checks)
    report = {
        "schema": "rheo-x4-freeroam-gate/1",
        "scope": "shared handoff/free-look/10m-walk slice; window collision/streaming unification remains open",
        "pass": passed,
        "bundle": str(BUNDLE),
        "bundle_sha256": hashlib.sha256(BUNDLE.read_bytes()).hexdigest(),
        "timing_seconds": {
            "cargo_tests": round(test_seconds, 3),
            "boundary": round(bound_sec, 3),
            "boundary_inferred": round(ctl_sec, 3),
            "look": round(look_sec, 3),
            "walk": round(walk_sec, 3),
        },
        "boundary": {
            "distances": distances,
            "hidden": [bool(e["hidden"]) for e in recorded],
            "luma": lumas,
            "observed_vs_inferred_mae": observed_diff,
            "late_vs_inferred_control_mae": late_diffs,
            "manifest_handoff": bound_manifest_data.get("handoff"),
        },
        "look": {"luma": look_lumas, "yaw_deltas": yaw_deltas},
        "walk": {
            "frames": walk_frames,
            "moved_distance": final_d,
            "walked_m": walk_path_m,
            "reached": walk_summary.get("reached"),
            "clearance": walk_summary.get("clearance"),
            "support_authority": walk_summary.get("support_authority"),
            "handoff_hidden_events": sum(bool(e["hidden"]) for e in walk_events),
            "handoff_events": len(walk_events),
        },
        "checks": checks,
    }
    OUT.write_text(json.dumps(report, indent=2) + "\n")
    print(f"X4 free-roam gate: {sum(c['ok'] for c in checks)}/{len(checks)} checks, pass={passed}")
    for c in checks:
        print(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} -- {c['detail']}")
    print(
        "timing: "
        + ", ".join(f"{k}={v:.2f}s" for k, v in report["timing_seconds"].items())
    )
    print(f"report: {OUT}")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
