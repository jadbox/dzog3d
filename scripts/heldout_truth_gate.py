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
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

SCHEMA = "rheo-heldout-truth-gate/1"
SOURCE_FIDELITY = Path("/mnt/storage/opencode/source_fidelity/source_fidelity.json")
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


def canonical_digest(value) -> str:
    payload = json.dumps(value, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(payload.encode()).hexdigest()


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


def render_poses(bundle: Path, frames_dir: Path, cameras: dict, names: list[str],
                 fov: float, out_dir: Path, exposure: float | None = None) -> list[Path]:
    out_dir.mkdir(parents=True, exist_ok=True)
    poses = []
    for name in names:
        pose = M.pose_of(cameras[name], fov)
        pose = {key: (value.tolist() if hasattr(value, "tolist") else value)
                for key, value in pose.items()}
        if exposure is not None:
            pose["exposure"] = float(exposure)
        poses.append(pose)
    pose_path = out_dir / "poses.json"
    pose_path.write_text(json.dumps(poses))
    record = out_dir / "record"
    if record.exists():
        shutil.rmtree(record)
    env = {**os.environ, "RHEO_WARMUP": WARMUP}
    result = subprocess.run(
        [M.PLAY, "--bundle", str(bundle), "--play",
         "--frames", str(len(poses)), "--width", str(WIDTH), "--height", str(HEIGHT),
         "--poses", str(pose_path), "--record", str(record)],
        capture_output=True, text=True, env=env, timeout=600,
    )
    if result.returncode != 0:
        raise RuntimeError(f"render failed: {result.stderr[-400:]}")
    return [record / f"frame_{index:04d}.png" for index in range(len(poses))]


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


def measure_world(label: str, bundle: Path, work: Path, tmp: Path,
                  fit_count: int, hold_count: int) -> dict:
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
    scene = M.bundle_scene(bundle, tmp / label / "scene")
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    cameras = M.cameras(ev, frame, "all")

    # Calibrate exposure on fit poses only; holdout never touches calibration.
    probe_dir = tmp / label / "probe"
    probe_renders = render_poses(bundle, frames_dir, cameras, fit_pick, fov, probe_dir)
    ratios = []
    for name, png in zip(fit_pick, probe_renders):
        source = frames_dir / name
        if source.exists() and png.exists():
            ratio = M.mean_luma(source) / max(M.mean_luma(png), 1.0e-3)
            if np.isfinite(ratio) and ratio > 0.0:
                ratios.append(ratio)
    exposure = float(np.median(ratios)) if ratios else 1.0

    fit_dir = tmp / label / "fit"
    hold_dir = tmp / label / "holdout"
    fit_renders = render_poses(bundle, frames_dir, cameras, fit_pick, fov, fit_dir, exposure)
    hold_renders = render_poses(bundle, frames_dir, cameras, hold_pick, fov, hold_dir, exposure)
    source_cache = tmp / label / "sources_png"
    fit_scores = score_positions(fit_pick, frames_dir, fit_renders, source_cache)
    hold_scores = score_positions(hold_pick, frames_dir, hold_renders, source_cache)
    # Deterministic repeat on the first held-out pose: same pose -> same score.
    repeat = render_poses(bundle, frames_dir, cameras, hold_pick[:1], fov,
                          tmp / label / "repeat", exposure)
    repeat_score = score_positions(hold_pick[:1], frames_dir, repeat, source_cache)
    repeat_first = hold_scores["poses"][0]
    repeat_second = repeat_score["poses"][0]
    repeat_delta = max(abs(repeat_first[k] - repeat_second[k])
                       for k in ("mae", "iou", "ssim", "ms_ssim"))
    return {
        "bundle": str(bundle),
        "evidence": str(evidence_path),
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
        "repeat_pose_delta": repeat_delta,
        "repeat_ok": repeat_delta <= 1.0e-6,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--world", action="append", default=[],
                        help="label:bundle:work (repeatable)")
    parser.add_argument("--fit-poses", type=int, default=4)
    parser.add_argument("--holdout-poses", type=int, default=4)
    parser.add_argument("--out", default="/mnt/storage/opencode/truth_closure/heldout_truth.json")
    parser.add_argument("--tmp", default="/tmp/opencode/heldout_truth_gate")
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
        row = measure_world(label, bundle, work, tmp, args.fit_poses, args.holdout_poses)
        row["in_fit_source_fidelity"] = source_gap.get(label)
        results[label] = row
        checks.extend([
            {"label": f"{label}: split disjoint and bindable", "ok": row["disjoint"] and bool(row["split_digest"]),
             "detail": f"fit={len(row['fit_cameras'])} holdout={len(row['holdout_cameras'])} digest={row['split_digest'][:12]}"},
            {"label": f"{label}: fit and held-out scores finite", "ok": all(
                np.isfinite(v) for v in row["fit"]["mean"].values()) and all(
                np.isfinite(v) for v in row["holdout"]["mean"].values()),
             "detail": f"fit_ssim={row['fit']['mean']['ssim']:.4f} holdout_ssim={row['holdout']['mean']['ssim']:.4f}"},
            {"label": f"{label}: held-out deterministic repeat", "ok": row["repeat_ok"],
             "detail": f"repeat_delta={row['repeat_pose_delta']:.3e}"},
        ])
    report = {
        "schema": SCHEMA,
        "verdict": "baseline" if results else "no-inputs",
        "checks": checks,
        "worlds": results,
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
    print(f"held-out truth gate: {report['verdict']} pass={report['pass']} -> {out}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
