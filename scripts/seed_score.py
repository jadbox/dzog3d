#!/usr/bin/env python3
"""Reconstruction quality: render a seed at every observed pose and score it.

The gate every seed must pass before it is called a replication. A seed carries
the footage's cameras, so each registered pose can be rendered and compared with
the real frame it came from. The output is a per-pose vector and its median: a
mean hides a broken pose, and one broken pose is enough to know the seed is not
a replication.

The batch renders every pose in ONE process. The camera is an observer
idempotent: the field solve and the uploads do not depend on it, so paying them
once per observer was pure waste (measured: 5 poses in 0.71 s against 3.65 s as
five processes).

usage: seed_score.py <bundle.rheob> <evidence.json> <frames-dir>
       [--split fit|holdout|all] [--poses N] [--out dir] [--width 960] [--height 540]
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

W, H = 960, 540


def main() -> None:
    bundle, evidence_path, frames = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    split = sys.argv[sys.argv.index("--split") + 1] if "--split" in sys.argv else "all"
    limit = int(sys.argv[sys.argv.index("--poses") + 1]) if "--poses" in sys.argv else 0
    width = int(sys.argv[sys.argv.index("--width") + 1]) if "--width" in sys.argv else W
    height = int(sys.argv[sys.argv.index("--height") + 1]) if "--height" in sys.argv else H
    work = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else Path("/tmp/opencode/seed_score")
    work.mkdir(parents=True, exist_ok=True)

    scene = M.bundle_scene(bundle, work / "scene")
    evidence = json.loads(evidence_path.read_text())
    frame = M.Frame.of(scene)
    splits = ("fit", "holdout") if split == "all" else (split,)
    cameras = {}
    for part in splits:
        cameras.update(M.cameras(evidence, frame, part))
    fov = float(scene["camera"]["fov_deg"])
    names = sorted(cameras)
    if limit > 0:
        names = names[:limit]
    usable = [(name, frames / name) for name in names if (frames / name).exists()]
    if not usable:
        raise SystemExit("seed_score: no observed pose has its source frame")

    poses = []
    for name, _ in usable:
        pose = M.pose_of(cameras[name], fov)
        poses.append({key: (value.tolist() if hasattr(value, "tolist") else value)
                      for key, value in pose.items()})
    pose_path = work / "poses.json"
    pose_path.write_text(json.dumps(poses))

    def batch(exposure: float, tag: str) -> list[Path]:
        record = work / f"batch_{tag}"
        if record.exists():
            shutil.rmtree(record)
        subprocess.run(
            [M.PLAY, "--bundle", str(bundle), "--play", "--frames", str(len(poses)),
             "--width", str(width), "--height", str(height), "--poses", str(pose_path),
             "--record", str(record)],
            # The field must settle before the first pose: a batch pays the solve
            # once, but the early frames would otherwise score an unconverged
            # field (measured: 49.22 against 47.05 with the settle).
            env={**os.environ, "RHEO_WARMUP": os.environ.get("RHEO_SCORE_WARMUP", "48"),
                 "RHEO_OPT_exposure": str(exposure)},
            capture_output=True, text=True,
        )
        return [record / f"frame_{index:04d}.png" for index in range(len(poses))]

    # Exposure is a presentation convention, not a quality claim: calibrate it
    # from the observed mean radiance, as the V1 gate does.
    ratios = []
    for (name, source), probe in zip(usable, batch(1.0, "probe")):
        if probe.exists():
            ratio = M.mean_luma(source) / max(M.mean_luma(probe), 1.0e-3)
            if np.isfinite(ratio) and ratio > 0.0:
                ratios.append(ratio)
    exposure = float(np.median(ratios)) if ratios else 1.0
    # A camera face: the capture's exposure is part of the observer, not the
    # scene. `--per-pose-exposure` fits one exposure per pose from the whole
    # frame (not from the floor), so the metric measures the scene's structure
    # after the capture's own swing is removed.
    per_pose = "--per-pose-exposure" in sys.argv or os.environ.get("RHEO_PER_POSE_EXPOSURE") == "1"
    if per_pose and len(ratios) == len(poses):
        for pose, ratio in zip(poses, ratios):
            pose["exposure"] = float(ratio)
        pose_path = work / "poses_per_pose.json"
        pose_path.write_text(json.dumps(poses))
        print(f"per-pose exposure face: {len(ratios)} poses, median {exposure:.3f}")
    print(f"exposure {exposure:.3f} from {len(ratios)} probes")

    rows = []
    for (name, source), png in zip(usable, batch(exposure, "gate")):
        if not png.exists():
            rows.append((name, float("nan"), float("nan"), float("nan"), float("nan")))
            continue
        rows.append((name, *M.score_image(source, png)))

    values = np.array([row[1:] for row in rows], dtype=float)
    with np.errstate(invalid="ignore"):
        med = np.nanmedian(values, axis=0)
        mean = np.nanmean(values, axis=0)
    print(f"{'pose':>16} {'MAE':>7} {'IoU':>7} {'SSIM':>7} {'MS-SSIM':>8}")
    for name, mae, iou, ssim, msssim in rows:
        print(f"{name:>16} {mae:7.2f} {iou:7.3f} {ssim:7.3f} {msssim:8.3f}")
    print(f"{'median':>16} {med[0]:7.2f} {med[1]:7.3f} {med[2]:7.3f} {med[3]:8.3f}")
    print(f"{'mean':>16} {mean[0]:7.2f} {mean[1]:7.3f} {mean[2]:7.3f} {mean[3]:8.3f}")
    print(f"poses {len(rows)}  split {split}  {width}x{height}")
    (work / "score.json").write_text(
        json.dumps(
            {
                "bundle": str(bundle),
                "evidence": str(evidence_path),
                "frames": str(frames),
                "split": split,
                "width": width,
                "height": height,
                "exposure": exposure,
                "median": {"mae": float(med[0]), "iou": float(med[1]), "ssim": float(med[2]), "ms_ssim": float(med[3])},
                "mean": {"mae": float(mean[0]), "iou": float(mean[1]), "ssim": float(mean[2]), "ms_ssim": float(mean[3])},
                "poses": [{"name": n, "mae": m, "iou": i, "ssim": s, "ms_ssim": q} for n, m, i, s, q in rows],
            },
            indent=1,
        )
    )


if __name__ == "__main__":
    main()
