#!/usr/bin/env python3
"""Held-out truth gate: render the unfolded world on unseen poses, not fit views.

Reads the evidence camera split (fit vs holdout) with a digest-bound split,
calibrates exposure on fit poses only, renders fit + holdout poses in one
player process per world, scores both against source frames, and reports the
held-out gap beside the existing source-fidelity gap. No pass claim is made
while the inverse residual loop is still open (G1 baseline measurement).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

SCHEMA = "rheo-heldout-truth-gate/1"
SOURCE_FIDELITY = Path("/mnt/storage/opencode/source_fidelity/source_fidelity.json")
DEFAULT_SEED_CONTROLS = Path("/mnt/storage/opencode/truth_closure/seed_controls.json")
DEFAULT_WORLDS = {
    "q2_rtx": {
        "bundle": "/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl",
        "work": "/mnt/storage/opencode/q2_rtx/gen_1280c/work",
    },
    "wolf3d": {
        "bundle": "/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl",
        "work": "/mnt/storage/opencode/wolf_1280c/work",
    },
    "raptor_2d": {
        "bundle": "/mnt/storage/opencode/world_build/raptor_2d_f6/unfolded.lvl",
        "work": "/mnt/storage/opencode/world_build/raptor_2d_f6/work",
    },
}
WIDTH, HEIGHT = 640, 360
WARMUP = "48"
CONTROL_MARGIN = 0.01
TILE_PX = 20
TILE_SEED = 12345
# Frozen held-out axis composition. These weights are not tuned to any world;
# every held-out axis is already normalized to 0..1 (MAE similarity = 1 - mae/255).
HELDOUT_WEIGHTS = {
    "mae_similarity": 0.15,
    "iou": 0.15,
    "ssim": 0.35,
    "ms_ssim": 0.35,
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_digest(value) -> str:
    payload = json.dumps(value, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(payload.encode()).hexdigest()


def heldout_axes(mean: dict) -> dict:
    def clamp(value: float) -> float:
        return max(0.0, min(1.0, float(value)))
    return {
        "mae_similarity": clamp(1.0 - float(mean.get("mae", 255.0)) / 255.0),
        "iou": clamp(mean.get("iou", 0.0)),
        "ssim": clamp(mean.get("ssim", 0.0)),
        "ms_ssim": clamp(mean.get("ms_ssim", 0.0)),
    }


def heldout_composite(mean: dict) -> dict:
    axes = heldout_axes(mean)
    score = sum(HELDOUT_WEIGHTS[k] * axes[k] for k in HELDOUT_WEIGHTS)
    return {
        "axis_scores": axes,
        "axis_gaps": {k: 1.0 - v for k, v in axes.items()},
        "weights": dict(HELDOUT_WEIGHTS),
        "composite_score": score,
        "composite_gap": 1.0 - score,
    }


def split_digest(ev: dict) -> tuple[list[str], list[str], str]:
    fit_rows = [c for c in ev["cameras"] if c.get("split") == "fit"]
    hold_rows = [c for c in ev["cameras"] if c.get("split") == "holdout"]
    fit = sorted(c["name"] for c in fit_rows)
    hold = sorted(c["name"] for c in hold_rows)
    payload = {
        "fit": sorted(({"name": c["name"], "center": c.get("center"),
                        "quaternion": c.get("quaternion")} for c in fit_rows),
                      key=lambda row: row["name"]),
        "holdout": sorted(({"name": c["name"], "center": c.get("center"),
                            "quaternion": c.get("quaternion")} for c in hold_rows),
                          key=lambda row: row["name"]),
    }
    return fit, hold, canonical_digest(payload)


def sample_names(names: list[str], count: int) -> list[str]:
    if count <= 0 or len(names) <= count:
        return names
    picks = []
    for index in range(count):
        at = int(round(index * (len(names) - 1) / max(count - 1, 1)))
        if names[at] not in picks:
            picks.append(names[at])
    return picks


def parse_obs_views(scene_dir: Path) -> dict:
    """Read registered OBSV poses (bundle world frame) from the unpacked bundle."""
    path = scene_dir / "sections" / "evidence__appearance.bin"
    if not path.exists():
        return {}
    raw = path.read_bytes()
    if len(raw) < 8 or raw[:4] != b"OBSV":
        return {}
    count = struct.unpack_from("<I", raw, 4)[0]
    offset = 8
    views = {}
    for _ in range(count):
        if offset + 32 > len(raw):
            break
        position = np.asarray(struct.unpack_from("<3f", raw, offset), float)
        yaw, pitch, fov, roll = struct.unpack_from("<4f", raw, offset + 12)
        name_len = struct.unpack_from("<I", raw, offset + 28)[0]
        offset += 32
        name = raw[offset:offset + name_len].decode("utf-8", errors="replace")
        offset += name_len
        if offset + 12 > len(raw):
            break
        _, _, length = struct.unpack_from("<3I", raw, offset)
        offset += 12 + length
        views[name] = {
            "position": position,
            "yaw": float(yaw),
            "pitch": float(pitch),
            "fov_deg": float(fov),
            "roll": float(roll),
        }
    return views


def _obs_basis(yaw: float, pitch: float):
    forward = np.array([np.sin(yaw) * np.cos(pitch), np.sin(pitch),
                        np.cos(yaw) * np.cos(pitch)], float)
    right = np.array([np.cos(yaw), 0.0, -np.sin(yaw)], float)
    return right, np.cross(forward, right), forward


def _kabsch(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """Proper rotation minimizing |R a - b| for paired rows."""
    mean_a = a.mean(axis=0)
    mean_b = b.mean(axis=0)
    u, _, vt = np.linalg.svd((b - mean_b).T @ (a - mean_a))
    det = float(np.sign(np.linalg.det(u @ vt))) or 1.0
    return u @ np.diag([1.0, 1.0, det]) @ vt


def bind_cameras_to_bundle(ev: dict, frame, scene_dir: Path,
                           fit_names: list[str]) -> tuple[dict, dict, dict]:
    """Bind evidence cameras to the bundle frame through fit-only OBSV anchors.

    Registered OBSV views carry exact bundle-world poses. Fit cameras that have
    an OBSV view recover one similarity transform (scale, proper rotation,
    translation) from the evidence frame to the bundle frame; holdout cameras
    are mapped by that transform without entering the fit. A drifted or
    re-solved evidence record is therefore bound to the frame the bundle was
    built in, or refused (falling back to the recorded scene frame) when the
    anchor residual is too large.
    """
    cameras = M.cameras(ev, frame, "all")
    obs = parse_obs_views(scene_dir)
    fit_set = set(fit_names)
    anchors = [c for c in ev["cameras"]
               if c.get("name") in fit_set and c.get("name") in obs]
    exact_poses = {}
    for name, view in obs.items():
        if name not in fit_set:
            continue
        exact_poses[name] = {
            "position": view["position"].tolist(),
            "yaw": view["yaw"],
            "pitch": view["pitch"],
            "roll": view["roll"],
            "fov_deg": view["fov_deg"],
        }
    binding = {
        "method": "evidence_frame",
        "obsv_views": len(obs),
        "fit_anchors": len(anchors),
        "applied": False,
        "position_rmse_m": None,
        "axis_median_deg": None,
        "scale": None,
    }
    if len(anchors) < 6:
        return cameras, exact_poses, binding
    centers = np.asarray([c["center"] for c in anchors], float)
    targets = np.asarray([obs[c["name"]]["position"] for c in anchors], float)
    dirs_ev = []
    dirs_obs = []
    for c in anchors:
        view = obs[c["name"]]
        r_obs, u_obs, f_obs = _obs_basis(view["yaw"], view["pitch"])
        rq = M.quat_rotation(c["quaternion"])
        for ev_axis, obs_axis in ((rq[0], r_obs), (rq[1], u_obs), (rq[2], f_obs)):
            dirs_ev.append(ev_axis / max(np.linalg.norm(ev_axis), 1e-9))
            dirs_obs.append(obs_axis / max(np.linalg.norm(obs_axis), 1e-9))
    dirs_ev = np.asarray(dirs_ev, float)
    dirs_obs = np.asarray(dirs_obs, float)
    rotation = _kabsch(dirs_ev, dirs_obs)
    mean_c = centers.mean(axis=0)
    mean_t = targets.mean(axis=0)
    rotated = (rotation @ (centers - mean_c).T).T
    denom = float(((centers - mean_c) ** 2).sum())
    scale = float(((targets - mean_t) * rotated).sum() / denom) if denom > 0 else 1.0
    translation = mean_t - scale * rotation @ mean_c
    pred = scale * (rotation @ centers.T).T + translation
    pos_rmse = float(np.sqrt(((pred - targets) ** 2).mean()))
    axes = (rotation @ dirs_ev.T).T
    dots = np.clip((axes * dirs_obs).sum(axis=1), -1.0, 1.0)
    axis_med = float(np.degrees(np.median(np.arccos(dots))))
    binding.update({
        "position_rmse_m": pos_rmse,
        "axis_median_deg": axis_med,
        "scale": scale,
    })
    if not (np.isfinite(pos_rmse) and np.isfinite(axis_med)
            and pos_rmse <= 0.35 and axis_med <= 3.0 and scale > 0.0):
        return cameras, exact_poses, binding
    by_name = {c.get("name"): c for c in ev["cameras"]}
    bound = {}
    for name, cam in cameras.items():
        if name in fit_set and name in exact_poses:
            bound[name] = cam
            continue
        raw = by_name.get(name)
        if raw is None:
            bound[name] = cam
            continue
        rq = M.quat_rotation(raw["quaternion"])
        position = scale * (rotation @ np.asarray(raw["center"], float)) + translation
        forward = rotation @ rq[2]
        forward = forward / max(np.linalg.norm(forward), 1e-9)
        bound[name] = M.Camera(
            name=name,
            position=position,
            forward=forward,
            to_camera=rq @ rotation.T,
        )
    binding["applied"] = True
    binding["method"] = "obsv_fit_similarity"
    return bound, exact_poses, binding


def pose_entry(cameras: dict, name: str, fov: float,
               exposure: float | None = None, exact: dict | None = None) -> dict:
    if exact is not None and name in exact:
        pose = dict(exact[name])
    else:
        pose = M.pose_of(cameras[name], fov)
    pose = {key: (value.tolist() if hasattr(value, "tolist") else value)
            for key, value in pose.items()}
    if exposure is not None:
        pose["exposure"] = float(exposure)
    return pose


def normalize_eval_env(raw) -> dict[str, str]:
    """Validate a per-control eval_env fragment before merging player env."""
    if raw is None:
        return {}
    if not isinstance(raw, dict):
        raise ValueError("eval_env must be an object")
    env: dict[str, str] = {}
    for key, value in raw.items():
        key = str(key)
        if not key:
            raise ValueError("eval_env key must be non-empty")
        if key == "RHEO_CUSTOM_POSES_OBSERVED":
            raise ValueError("eval_env must not override RHEO_CUSTOM_POSES_OBSERVED")
        if key == "RHEO_OBSERVED_START":
            raise ValueError(
                "eval_env must not set RHEO_OBSERVED_START "
                "(conflicts with held-out observed playback)")
        env[key] = str(value)
    return env


def player_env(eval_env: dict[str, str] | None = None) -> dict[str, str]:
    """Base held-out playback env with per-control eval_env merged after it."""
    env = {
        **os.environ,
        "RHEO_WARMUP": WARMUP,
        # Held-out source-camera evaluation frames use registered observed
        # playback; free-roam custom poses still obey the X4 0.5 m handoff.
        "RHEO_CUSTOM_POSES_OBSERVED": "1",
    }
    # Never let a stray start-carrier env conflict with held-out playback.
    env.pop("RHEO_OBSERVED_START", None)
    env.update(normalize_eval_env(eval_env))
    return env


def render_pose_entries(bundle: Path, poses: list[dict], out_dir: Path,
                        eval_env: dict[str, str] | None = None) -> list[Path]:
    out_dir.mkdir(parents=True, exist_ok=True)
    pose_path = out_dir / "poses.json"
    pose_path.write_text(json.dumps(poses))
    record = out_dir / "record"
    if record.exists():
        shutil.rmtree(record)
    env = player_env(eval_env)
    result = subprocess.run(
        [M.PLAY, "--bundle", str(bundle), "--play",
         "--frames", str(len(poses)), "--width", str(WIDTH), "--height", str(HEIGHT),
         "--poses", str(pose_path), "--record", str(record)],
        capture_output=True, text=True, env=env, timeout=600,
    )
    if result.returncode != 0:
        raise RuntimeError(f"render failed: {result.stderr[-400:]}")
    return [record / f"frame_{index:04d}.png" for index in range(len(poses))]


def render_poses(bundle: Path, frames_dir: Path, cameras: dict, names: list[str],
                 fov: float, out_dir: Path, exposure: float | None = None,
                 exact_poses: dict | None = None,
                 eval_env: dict[str, str] | None = None) -> list[Path]:
    poses = [pose_entry(cameras, name, fov, exposure, exact_poses) for name in names]
    return render_pose_entries(bundle, poses, out_dir, eval_env=eval_env)


def source_png(frames_dir: Path, name: str, cache: Path) -> Path | None:
    source = frames_dir / name
    if not source.exists():
        return None
    if source.suffix.lower() == ".png":
        return source
    cache.mkdir(parents=True, exist_ok=True)
    out = cache / (source.stem + ".png")
    if not out.exists():
        from PIL import Image
        Image.open(source).convert("RGB").save(out)
    return out


def score_positions(names: list[str], frames_dir: Path, renders: list[Path], cache: Path) -> dict:
    rows = []
    for name, png in zip(names, renders):
        source = source_png(frames_dir, name, cache)
        if source is None or not png.exists():
            rows.append({"name": name, "mae": float("nan"), "iou": float("nan"),
                         "ssim": float("nan"), "ms_ssim": float("nan")})
            continue
        mae, iou, ssim, msssim = M.score_image(source, png)
        rows.append({"name": name, "mae": mae, "iou": iou, "ssim": ssim, "ms_ssim": msssim})
    def agg(key):
        vals = [r[key] for r in rows if np.isfinite(r[key])]
        return float(np.mean(vals)) if vals else float("nan")
    return {
        "poses": rows,
        "mean": {key: agg(key) for key in ("mae", "iou", "ssim", "ms_ssim")},
    }


def score_control_paths(source_paths: list[Path], renders: list[Path]) -> dict:
    rows = []
    for source, png in zip(source_paths, renders):
        if source is None or not source.exists() or not png.exists():
            continue
        mae, iou, ssim, msssim = M.score_image(source, png)
        rows.append({"name": source.name, "mae": mae, "iou": iou, "ssim": ssim, "ms_ssim": msssim})
    def agg(key):
        vals = [r[key] for r in rows if np.isfinite(r[key])]
        return float(np.mean(vals)) if vals else float("nan")
    mean = {key: agg(key) for key in ("mae", "iou", "ssim", "ms_ssim")}
    return {"mean": mean, "composite": heldout_composite(mean)}


def tile_shuffle_source(source: Path, out: Path) -> Path:
    import random
    from PIL import Image
    if out.exists():
        return out
    out.parent.mkdir(parents=True, exist_ok=True)
    arr = np.asarray(Image.open(source).convert("RGB"))
    h, w = arr.shape[:2]
    tiles = []
    for y in range(0, h, TILE_PX):
        for x in range(0, w, TILE_PX):
            tiles.append(arr[y:y + TILE_PX, x:x + TILE_PX].copy())
    random.Random(TILE_SEED).shuffle(tiles)
    shuffled = np.zeros_like(arr)
    index = 0
    for y in range(0, h, TILE_PX):
        for x in range(0, w, TILE_PX):
            tile = tiles[index]
            index += 1
            shuffled[y:y + tile.shape[0], x:x + tile.shape[1]] = tile
    Image.fromarray(shuffled).save(out)
    return out


def summarize_diagnostics(diag: dict) -> dict:
    regions = diag.get("regions") if isinstance(diag.get("regions"), dict) else {}
    projection = diag.get("projection") if isinstance(diag.get("projection"), dict) else {}
    seed = diag.get("seed") if isinstance(diag.get("seed"), dict) else {}
    return {
        "regions_inferred": regions.get("inferred"),
        "regions_observed": regions.get("observed"),
        "regions_total": regions.get("total"),
        "projection_path": projection.get("projection_path"),
        "seed_observed_only": seed.get("observed_only"),
        "seed_levels": seed.get("levels"),
        "seed_override": seed.get("override"),
        "seed_sha256": seed.get("sha256"),
    }


def observed_only_diagnostics_ok(summary: dict) -> bool:
    inferred = summary.get("regions_inferred")
    return (
        isinstance(inferred, (int, float))
        and not isinstance(inferred, bool)
        and float(inferred) == 0.0
        and summary.get("projection_path") == "observed_only"
        and summary.get("seed_observed_only") is True
    )


def load_diagnostics(path: Path) -> tuple[dict | None, str | None]:
    if not str(path) or not path.is_file():
        return None, f"missing diagnostics: {path}"
    try:
        data = json.loads(path.read_text())
    except Exception as error:
        return None, f"invalid diagnostics {path}: {error}"
    if not isinstance(data, dict):
        return None, f"diagnostics root is not an object: {path}"
    return data, None


def parse_control_contract(entry: dict, schema_v2: bool) -> tuple[dict | None, str | None]:
    """Validate manifest v2 control metadata and return its evaluated contract."""
    name = str(entry.get("name") or "")
    if schema_v2:
        missing = [key for key in (
            "kind", "ablation", "eval_env", "diagnostics", "check_policy"
        ) if key not in entry]
        if missing:
            return None, f"control {name}: manifest v2 missing {missing}"
    kind = str(entry.get("kind") or "seed_ablation")
    if kind not in ("seed_ablation", "scope_guard"):
        return None, f"control {name}: unknown kind {kind!r}"
    try:
        eval_env = normalize_eval_env(entry.get("eval_env"))
    except ValueError as error:
        return None, f"control {name}: {error}"
    policy = entry.get("check_policy")
    if not isinstance(policy, dict):
        policy = {
            "mode": "superiority" if kind == "seed_ablation" else "non_superiority",
            "required_margin": CONTROL_MARGIN if kind == "seed_ablation" else 0.0,
        }
    mode = str(policy.get("mode") or (
        "superiority" if kind == "seed_ablation" else "non_superiority"))
    margin_raw = policy.get(
        "required_margin", CONTROL_MARGIN if kind == "seed_ablation" else 0.0)
    if (not isinstance(margin_raw, (int, float)) or isinstance(margin_raw, bool)
            or not np.isfinite(margin_raw)):
        return None, f"control {name}: invalid required_margin {margin_raw!r}"
    required_margin = float(margin_raw)
    if kind == "seed_ablation":
        if mode != "superiority" or abs(required_margin - CONTROL_MARGIN) > 1e-12:
            return None, (
                f"control {name}: seed_ablation must keep frozen margin "
                f"{CONTROL_MARGIN} (mode={mode}, margin={required_margin})")
    else:
        if mode != "non_superiority" or required_margin < 0.0:
            return None, (
                f"control {name}: scope_guard must use non_superiority "
                f"margin >= 0 (mode={mode}, margin={required_margin})")
    diagnostics = entry.get("diagnostics")
    if schema_v2 and not (isinstance(diagnostics, str) and diagnostics):
        return None, f"control {name}: missing diagnostics path"
    return {
        "kind": kind,
        "ablation": entry.get("ablation"),
        "eval_env": eval_env,
        "policy": policy,
        "mode": mode,
        "required_margin": required_margin,
        "diagnostics": diagnostics,
    }, None


def measure_world(label: str, bundle: Path, work: Path, tmp: Path,
                  fit_count: int, hold_count: int,
                  bind_frame: bool = False,
                  eval_env: dict[str, str] | None = None) -> dict:
    eval_env = normalize_eval_env(eval_env)
    evidence_path = work / "evidence.json"
    frames_dir = work / "frames"
    ev = json.loads(evidence_path.read_text())
    fit, hold, digest = split_digest(ev)
    if not fit or not hold:
        raise RuntimeError(f"{label}: evidence needs both fit and holdout cameras")
    if set(fit) & set(hold):
        raise RuntimeError(f"{label}: fit/holdout split overlaps")
    fit_pick = sample_names(fit, fit_count)
    hold_pick = sample_names(hold, hold_count)
    scene_dir = tmp / label / "scene"
    scene = M.bundle_scene(bundle, scene_dir)
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    if bind_frame:
        cameras, exact_poses, binding = bind_cameras_to_bundle(
            ev, frame, scene_dir, fit)
    else:
        cameras = M.cameras(ev, frame, "all")
        exact_poses = {}
        binding = {
            "method": "evidence_frame",
            "obsv_views": 0,
            "fit_anchors": 0,
            "applied": False,
            "position_rmse_m": None,
            "axis_median_deg": None,
            "scale": None,
        }

    # Calibrate exposure on fit poses only; holdout never touches calibration.
    probe_dir = tmp / label / "probe"
    probe_renders = render_poses(
        bundle, frames_dir, cameras, fit_pick, fov, probe_dir,
        exact_poses=exact_poses, eval_env=eval_env)
    ratios = []
    for name, png in zip(fit_pick, probe_renders):
        source = frames_dir / name
        if source.exists() and png.exists():
            ratio = M.mean_luma(source) / max(M.mean_luma(png), 1.0e-3)
            if np.isfinite(ratio) and ratio > 0.0:
                ratios.append(ratio)
    exposure = float(np.median(ratios)) if ratios else 1.0

    # One process renders fit + holdout + repeat with per-pose exposure after
    # the fit-only calibration probe. Pose order does not affect static pixels
    # (verified bit-identical against separate processes on Q2/Wolf/2D).
    combined_poses = (
        [pose_entry(cameras, name, fov, exposure, exact_poses) for name in fit_pick]
        + [pose_entry(cameras, name, fov, exposure, exact_poses) for name in hold_pick]
        + [pose_entry(cameras, hold_pick[0], fov, exposure, exact_poses)]
    )
    all_renders = render_pose_entries(
        bundle, combined_poses, tmp / label / "combined", eval_env=eval_env)
    fit_renders = all_renders[: len(fit_pick)]
    hold_renders = all_renders[len(fit_pick): len(fit_pick) + len(hold_pick)]
    repeat_renders = [all_renders[-1]]
    source_cache = tmp / label / "sources_png"
    fit_scores = score_positions(fit_pick, frames_dir, fit_renders, source_cache)
    hold_scores = score_positions(hold_pick, frames_dir, hold_renders, source_cache)
    # Held-out negative control: the same held-out renders scored against a
    # deterministic 20-px tile-shuffled source (same distribution, no spatial
    # structure). No fit view enters the matched held-out score; the control
    # must lose by the frozen margin.
    shuffled_paths = []
    for name in hold_pick:
        source = source_png(frames_dir, name, source_cache)
        if source is None:
            continue
        shuffled_paths.append(
            tile_shuffle_source(source, source_cache / (source.stem + "_tile_shuffle.png"))
        )
    tile_control = score_control_paths(shuffled_paths, hold_renders)
    matched_comp = heldout_composite(hold_scores["mean"])
    controls = {
        "tile_shuffle": {
            "tile_px": TILE_PX,
            "seed": TILE_SEED,
            "composite": tile_control["composite"],
            "mean": tile_control["mean"],
        },
    }
    # Deterministic repeat on the first held-out pose: same pose -> same score.
    repeat = repeat_renders
    repeat_score = score_positions(hold_pick[:1], frames_dir, repeat, source_cache)
    repeat_first = hold_scores["poses"][0]
    repeat_second = repeat_score["poses"][0]
    repeat_delta = max(abs(repeat_first[k] - repeat_second[k])
                       for k in ("mae", "iou", "ssim", "ms_ssim"))
    observer_residual = None
    observed_path = work / "observed_world.json"
    if observed_path.exists():
        try:
            observed = json.loads(observed_path.read_text())
            residual = observed.get("residual")
            if isinstance(residual, dict):
                decision = residual.get("acceptance") or {}
                channels = decision.get("channels") or []
                observer_residual = {
                    "schema": residual.get("schema"),
                    "steps": residual.get("steps"),
                    "converged": residual.get("converged"),
                    "acceptance_present": bool(decision),
                    "accepted": decision.get("accepted"),
                    "refusal": decision.get("refusal"),
                    "channels": len(channels),
                    "measured_channels": sorted(
                        channel.get("channel") for channel in channels
                        if channel.get("measured")
                    ),
                }
        except Exception:
            observer_residual = None
    return {
        "bundle": str(bundle),
        "bundle_sha256": sha256_file(bundle),
        "evidence": str(evidence_path),
        "evidence_sha256": sha256_file(evidence_path),
        "eval_env": eval_env,
        "split_digest": digest,
        "fit_cameras": fit,
        "holdout_cameras": hold,
        "fit_used": fit_pick,
        "holdout_used": hold_pick,
        "disjoint": not (set(fit) & set(hold)),
        "exposure_from_fit": exposure,
        "fit": fit_scores,
        "holdout": hold_scores,
        "heldout_axis_gaps": {
            "mae": hold_scores["mean"]["mae"],
            "iou_gap": 1.0 - hold_scores["mean"]["iou"],
            "ssim_gap": 1.0 - hold_scores["mean"]["ssim"],
            "ms_ssim_gap": 1.0 - hold_scores["mean"]["ms_ssim"],
        },
        "fit_composite": heldout_composite(fit_scores["mean"]),
        "holdout_composite": matched_comp,
        "controls": controls,
        "observer_residual": observer_residual,
        "pose_binding": binding,
        "repeat_pose_delta": repeat_delta,
        "repeat_ok": repeat_delta <= 1.0e-6,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--world", action="append", default=[],
                        help="label:bundle:work (repeatable)")
    parser.add_argument("--fit-poses", type=int, default=4)
    parser.add_argument("--holdout-poses", type=int, default=4)
    parser.add_argument(
        "--bind-observer-frame",
        action="store_true",
        help="Bind evidence poses to the bundle OBSV frame through fit-only "
             "anchors (experimental: seed-control margins collapse under correct "
             "near-observed poses)",
    )
    parser.add_argument("--out", default="/mnt/storage/opencode/truth_closure/heldout_truth.json")
    parser.add_argument("--tmp", default="/tmp/opencode/heldout_truth_gate")
    parser.add_argument(
        "--seed-controls",
        default=str(DEFAULT_SEED_CONTROLS),
        help="JSON manifest of seed-control bundles; v2 carries per-control kind, "
             "eval_env, diagnostics and check_policy",
    )
    args = parser.parse_args()
    worlds = dict(DEFAULT_WORLDS)
    if args.world:
        worlds = {}
        for item in args.world:
            label, bundle, work = item.split(":", 2)
            worlds[label] = {"bundle": bundle, "work": work}
    tmp = Path(args.tmp)
    tmp.mkdir(parents=True, exist_ok=True)
    source_gap = {}
    if SOURCE_FIDELITY.exists():
        try:
            sf = json.loads(SOURCE_FIDELITY.read_text())
            for label, row in (sf.get("baseline_comparison") or {}).get("worlds", {}).items():
                source_gap[label] = {
                    "overall_current_gap": row.get("overall", {}).get("current_gap"),
                    "overall_current_score": row.get("overall", {}).get("current_score"),
                }
        except Exception:
            source_gap = {}
    results = {}
    checks = []
    for label, cfg in worlds.items():
        bundle = Path(cfg["bundle"])
        work = Path(cfg["work"])
        if not bundle.exists() or not (work / "evidence.json").exists():
            checks.append({"label": f"{label}: inputs present", "ok": False,
                           "detail": f"bundle={bundle.exists()} evidence={(work / 'evidence.json').exists()}"})
            continue
        row = measure_world(
            label, bundle, work, tmp, args.fit_poses, args.holdout_poses,
            bind_frame=args.bind_observer_frame)
        row["in_fit_source_fidelity"] = source_gap.get(label)
        results[label] = row
        matched_gap = row["holdout_composite"]["composite_gap"]
        worst_margin = CONTROL_MARGIN
        control_details = []
        for control_name, control in row["controls"].items():
            control_gap = control["composite"]["composite_gap"]
            margin = control_gap - matched_gap
            worst_margin = min(worst_margin, margin)
            control_details.append(
                f"{control_name}: control_gap={control_gap:.4f} margin={margin:.4f}"
            )
        checks.extend([
            {"label": f"{label}: split disjoint and bindable", "ok": row["disjoint"] and bool(row["split_digest"]),
             "detail": f"fit={len(row['fit_cameras'])} holdout={len(row['holdout_cameras'])} digest={row['split_digest'][:12]}"},
            {"label": f"{label}: fit and held-out scores finite", "ok": all(
                np.isfinite(v) for v in row["fit"]["mean"].values()) and all(
                np.isfinite(v) for v in row["holdout"]["mean"].values()),
             "detail": f"fit_ssim={row['fit']['mean']['ssim']:.4f} holdout_ssim={row['holdout']['mean']['ssim']:.4f}"},
            {"label": f"{label}: held-out deterministic repeat", "ok": row["repeat_ok"],
             "detail": f"repeat_delta={row['repeat_pose_delta']:.3e}"},
            {"label": f"{label}: held-out composite beats tile-shuffle control by >= {CONTROL_MARGIN:.2f}",
             "ok": worst_margin >= CONTROL_MARGIN - 1e-9,
             "detail": f"matched_gap={matched_gap:.4f} " + "; ".join(control_details)},
        ])
    seed_controls = {}
    seed_controls_schema = None
    manifest_path = Path(args.seed_controls)
    if manifest_path.exists():
        try:
            manifest = json.loads(manifest_path.read_text())
        except Exception as error:
            manifest = None
            checks.append({"label": "seed control manifest parses", "ok": False,
                           "detail": f"{manifest_path}: {error}"})
        if manifest is not None:
            seed_controls_schema = manifest.get("schema")
            schema_v2 = seed_controls_schema == "rheo-seed-controls/2"
            if seed_controls_schema is not None:
                checks.append({
                    "label": "seed control manifest schema supported",
                    "ok": seed_controls_schema in ("rheo-seed-controls/1", "rheo-seed-controls/2"),
                    "detail": f"schema={seed_controls_schema}",
                })
            margins = manifest.get("frozen_margins") or {}
            manifest_margin = margins.get("heldout", manifest.get("frozen_margin", CONTROL_MARGIN))
            margin_matches = (
                isinstance(manifest_margin, (int, float))
                and abs(float(manifest_margin) - CONTROL_MARGIN) <= 1e-12
            )
            checks.append({
                "label": "seed control manifest keeps the frozen held-out margin",
                "ok": margin_matches,
                "detail": f"manifest={manifest_margin} frozen={CONTROL_MARGIN}",
            })
            matched_cache: dict[tuple[str, str, str, str], dict] = {}
            for entry in manifest.get("controls", []) if margin_matches else []:
                name = str(entry.get("name"))
                base_label = str(entry.get("base_label"))
                matched_bundle = Path(entry.get("matched_bundle", ""))
                control_bundle = Path(entry.get("bundle", ""))
                work = Path(entry.get("work", ""))
                contract, contract_error = parse_control_contract(entry, schema_v2)
                if contract is None:
                    checks.append({
                        "label": f"seed control {name}: manifest v2 contract valid",
                        "ok": False,
                        "detail": contract_error or "invalid control contract",
                    })
                    continue
                # The inferred-start eval env exists to expose seed changes
                # when OBSV pose binding removes the observed-start reset; the
                # unbound default gate keeps its observed-playback env.
                declared_eval_env = contract["eval_env"]
                eval_env = declared_eval_env if args.bind_observer_frame else {}
                kind = contract["kind"]
                required_margin = contract["required_margin"]
                diagnostics_path = Path(str(contract["diagnostics"] or ""))
                diagnostics_present = (
                    bool(contract["diagnostics"]) and diagnostics_path.is_file())
                if (not name or base_label not in worlds or not matched_bundle.exists()
                        or not control_bundle.exists() or not (work / "evidence.json").exists()
                        or (schema_v2 and not diagnostics_present)):
                    checks.append({
                        "label": f"seed control {name}: inputs present",
                        "ok": False,
                        "detail": f"base={base_label in worlds} matched={matched_bundle.exists()} "
                                  f"control={control_bundle.exists()} "
                                  f"evidence={(work / 'evidence.json').exists()} "
                                  f"diagnostics={diagnostics_present}",
                    })
                    continue
                env_key = canonical_digest(eval_env)
                key = (base_label, str(matched_bundle.resolve()), str(work.resolve()), env_key)
                if key in matched_cache:
                    matched_row = matched_cache[key]
                elif (Path(worlds[base_label]["bundle"]).resolve() == matched_bundle.resolve()
                      and not eval_env):
                    matched_row = results[base_label]
                    matched_cache[key] = matched_row
                else:
                    matched_label = f"{base_label}__matched__{sha256_file(matched_bundle)[:8]}"
                    if eval_env:
                        matched_label += f"__{env_key[:8]}"
                    matched_row = measure_world(
                        matched_label, matched_bundle, work, tmp,
                        args.fit_poses, args.holdout_poses,
                        bind_frame=args.bind_observer_frame,
                        eval_env=eval_env,
                    )
                    matched_cache[key] = matched_row
                control_label = f"{base_label}__seed_control__{name}"
                if eval_env:
                    control_label += f"__{env_key[:8]}"
                control_row = measure_world(
                    control_label, control_bundle, work, tmp,
                    args.fit_poses, args.holdout_poses,
                    bind_frame=args.bind_observer_frame,
                    eval_env=eval_env,
                )
                matched_gap = float(matched_row["holdout_composite"]["composite_gap"])
                control_gap = float(control_row["holdout_composite"]["composite_gap"])
                margin = control_gap - matched_gap
                diagnostics, diagnostics_error = load_diagnostics(diagnostics_path)
                diagnostics_summary = (
                    summarize_diagnostics(diagnostics)
                    if diagnostics is not None
                    else {"error": diagnostics_error}
                )
                diagnostics_ok = (
                    (diagnostics is not None) if schema_v2 else True)
                if kind == "scope_guard":
                    diagnostics_ok = diagnostics_ok and observed_only_diagnostics_ok(
                        diagnostics_summary)
                margin_ok = margin >= required_margin - 1e-9
                ok = margin_ok and diagnostics_ok
                seed_controls[name] = {
                    "base_label": base_label,
                    "kind": kind,
                    "ablation": contract["ablation"],
                    "eval_env": eval_env,
                    "declared_eval_env": declared_eval_env,
                    "diagnostics": str(diagnostics_path) if contract["diagnostics"] else None,
                    "diagnostics_summary": diagnostics_summary,
                    "diagnostics_ok": diagnostics_ok,
                    "check_policy": contract["policy"],
                    "check_mode": contract["mode"],
                    "work": str(work),
                    "matched_bundle": str(matched_bundle),
                    "matched_bundle_sha256": sha256_file(matched_bundle),
                    "matched_eval_env": matched_row.get("eval_env", {}),
                    "control_bundle": str(control_bundle),
                    "control_bundle_sha256": sha256_file(control_bundle),
                    "seed": entry.get("seed"),
                    "matched_gap": matched_gap,
                    "control_gap": control_gap,
                    "margin": margin,
                    "required_margin": required_margin,
                    "ok": ok,
                    "matched_composite": matched_row["holdout_composite"],
                    "control_composite": control_row["holdout_composite"],
                    "control_fit_composite": control_row["fit_composite"],
                    "control_mean": control_row["holdout"]["mean"],
                    "control_fit_mean": control_row["fit"]["mean"],
                    "exposure_from_fit": control_row["exposure_from_fit"],
                    "split_digest": control_row["split_digest"],
                    "repeat_ok": control_row["repeat_ok"],
                    "repeat_pose_delta": control_row["repeat_pose_delta"],
                }
                if kind == "scope_guard":
                    checks.append({
                        "label": f"seed scope guard {name} ({base_label}): diagnostics observed-only",
                        "ok": diagnostics_ok,
                        "detail": f"diagnostics={diagnostics_path} "
                                  f"inferred={diagnostics_summary.get('regions_inferred')} "
                                  f"projection_path={diagnostics_summary.get('projection_path')} "
                                  f"seed_observed_only={diagnostics_summary.get('seed_observed_only')} "
                                  f"error={diagnostics_summary.get('error')}",
                    })
                    label = (f"seed scope guard {name} ({base_label}): held-out gap "
                             f"non-superior margin >= {required_margin:.2f}")
                else:
                    label = (f"seed ablation {name} ({base_label}): held-out gap "
                             f"fails matched by >= {required_margin:.2f}")
                checks.append({
                    "label": label,
                    "ok": ok,
                    "detail": f"kind={kind} ablation={contract['ablation']} "
                              f"eval_env={eval_env} matched_gap={matched_gap:.4f} "
                              f"control_gap={control_gap:.4f} margin={margin:.4f} "
                              f"required={required_margin:.2f} "
                              f"diagnostics_ok={diagnostics_ok} "
                              f"diag_inferred={diagnostics_summary.get('regions_inferred')} "
                              f"diag_path={diagnostics_summary.get('projection_path')} "
                              f"diag_observed_only={diagnostics_summary.get('seed_observed_only')} "
                              f"control_repeat_ok={control_row['repeat_ok']} "
                              f"control_repeat_delta={control_row['repeat_pose_delta']:.3e} "
                              f"bundle={sha256_file(control_bundle)[:16]}",
                })
    report = {
        "schema": SCHEMA,
        "verdict": "baseline" if results else "no-inputs",
        "checks": checks,
        "worlds": results,
        "seed_controls": seed_controls,
        "seed_controls_schema": seed_controls_schema,
        "seed_control_margin": CONTROL_MARGIN,
        "weights": HELDOUT_WEIGHTS,
        "weights_digest": canonical_digest(HELDOUT_WEIGHTS),
        "control_margin": CONTROL_MARGIN,
        "fit_test_policy": "split from evidence.json; exposure calibrated on fit only; holdout never fit",
        "pass": bool(results) and all(c["ok"] for c in checks),
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    for label, row in results.items():
        print(f"{label}: fit SSIM {row['fit']['mean']['ssim']:.4f} MAE {row['fit']['mean']['mae']:.2f} | "
              f"held-out SSIM {row['holdout']['mean']['ssim']:.4f} MAE {row['holdout']['mean']['mae']:.2f} | "
              f"split {row['split_digest'][:12]}")
    for name, row in seed_controls.items():
        print(f"seed control {name} ({row['base_label']}): matched gap {row['matched_gap']:.4f} "
              f"control gap {row['control_gap']:.4f} margin {row['margin']:.4f} "
              f"{'PASS' if row['ok'] else 'FAIL'}")
    print(f"held-out truth gate: {report['verdict']} pass={report['pass']} -> {out}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
