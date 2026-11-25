#!/usr/bin/env python3
"""Reconstruction quality: render a seed at every observed pose and score it.

The gate every seed must pass before it is called a replication. A seed carries
the footage's cameras, so each registered pose can be rendered and compared with
the real frame it came from. The output is a per-pose vector and its median: a
mean hides a broken pose, and one broken pose is enough to know the seed is not
a replication.

usage: seed_score.py <bundle.rheob> <evidence.json> <frames-dir>
       [--split fit|holdout|all] [--poses N] [--out dir] [--width 960] [--height 540]
"""
from __future__ import annotations

import json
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

    # Exposure is a presentation convention, not a quality claim: calibrate it
    # from the observed mean radiance, as the V1 gate does, or the score measures
    # the exposure guess instead of the reconstruction.
    usable = [(name, frames / name) for name in names if (frames / name).exists()]
    ratios = []
    for name, source in usable:
        pose = M.pose_of(cameras[name], fov)
        probe = work / f"p_{name}.png"
        if M.render(bundle, pose, probe, 1.0, width, height, work / "work"):
            ratio = M.mean_luma(source) / max(M.mean_luma(probe), 1.0e-3)
            if np.isfinite(ratio) and ratio > 0.0:
                ratios.append(ratio)
    exposure = float(np.median(ratios)) if ratios else 1.0
    print(f"exposure {exposure:.3f} from {len(ratios)} probes")

    rows = []
    for name, source in usable:
        pose = M.pose_of(cameras[name], fov)
        png = work / f"r_{name}.png"
        if not M.render(bundle, pose, png, exposure, width, height, work / "work"):
            rows.append((name, float("nan"), float("nan"), float("nan")))
            continue
        rows.append((name, *M.score_image(source, png)))

    if not rows:
        raise SystemExit("seed_score: no pose had both a frame and a render")
    values = np.array([row[1:] for row in rows], dtype=float)
    with np.errstate(invalid="ignore"):
        med = np.nanmedian(values, axis=0)
        mean = np.nanmean(values, axis=0)
    print(f"{'pose':>16} {'MAE':>7} {'IoU':>7} {'SSIM':>7}")
    for name, mae, iou, ssim in rows:
        print(f"{name:>16} {mae:7.2f} {iou:7.3f} {ssim:7.3f}")
    print(f"{'median':>16} {med[0]:7.2f} {med[1]:7.3f} {med[2]:7.3f}")
    print(f"{'mean':>16} {mean[0]:7.2f} {mean[1]:7.3f} {mean[2]:7.3f}")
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
                "median": {"mae": float(med[0]), "iou": float(med[1]), "ssim": float(med[2])},
                "mean": {"mae": float(mean[0]), "iou": float(mean[1]), "ssim": float(mean[2])},
                "poses": [{"name": n, "mae": m, "iou": i, "ssim": s} for n, m, i, s in rows],
            },
            indent=1,
        )
    )


if __name__ == "__main__":
    main()
