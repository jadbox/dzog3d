#!/usr/bin/env python3
"""V1 render-vs-source gate: every observed pose, styled seed vs authored control.

The seed camera is an observed pose, so a seed can be rendered at any observed
pose and compared with the real frame. The exposure is calibrated once from the
observed mean radiance (a labelled presentation inference), never fitted to the
score.

usage: python3 scripts/v1_render_gate.py <bundle.rheob> <evidence.json> <frames> <out-dir>
"""
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np

import rheo_measure as M

RHEO = M.RHEO
PLAY = M.PLAY
W, H = 960, 540


def bundle_scene(bundle: Path, out: Path) -> dict:
    return M.bundle_scene(bundle, out)


def poses_in_seed_frame(scene: dict, evidence: dict):
    """Every recorded fit pose, placed through the seed's own frame."""
    frame = M.Frame.of(scene)
    out = {}
    for camera in M.cameras(evidence, frame, "fit").values():
        out[camera.name] = M.pose_of(camera, float(scene["camera"]["fov_deg"]))
    return out


def render(bundle: Path, pose: dict, out_png: Path, exposure: float) -> bool:
    return M.render(bundle, pose, out_png, exposure, W, H, out_png.parent)


def score(source: Path, render_png: Path) -> tuple[float, float, float]:
    return M.score_image(source, render_png)


def mean_luma(image: Path) -> float:
    return M.mean_luma(image)


def run(bundle: Path, evidence: dict, frames: Path, work: Path, exposure: float | None):
    scene = bundle_scene(bundle, work / "scene")
    poses = poses_in_seed_frame(scene, evidence)
    rows = []
    for name, pose in poses.items():
        source = frames / name
        if not source.exists():
            continue
        render_png = work / f"r_{name}"
        rendered = render(bundle, pose, render_png, exposure if exposure is not None else 1.0)
        if not rendered:
            continue
        rows.append((name, source, render_png))
    return rows


def gate(bundle: Path, evidence: dict, frames: Path, work: Path) -> dict[str, tuple[float, float, float]]:
    """One bundle at every observed pose, exposure from the observed mean."""
    probe = run(bundle, evidence, frames, work / "probe", None)
    ratios = [mean_luma(src) / mean_luma(r) for _, src, r in probe if mean_luma(r) > 1e-3]
    exposure = float(np.median(ratios))
    rows = run(bundle, evidence, frames, work / "gate", exposure)
    return {name: score(src, r) for name, src, r in rows}, exposure


def main() -> None:
    if len(sys.argv) > 5:
        compare(*map(Path, sys.argv[1:6]))
        return
    bundle, evidence_path, frames, work_root = map(Path, sys.argv[1:5])
    evidence = json.loads(evidence_path.read_text())
    work_root.mkdir(parents=True, exist_ok=True)
    # Calibrate the presentation from the observed mean radiance: render at 1.0
    # once, take the median source/render luma ratio. One number, not a fit.
    probe = run(bundle, evidence, frames, work_root / "probe", None)
    ratios = []
    for _, source, render_png in probe:
        rendered = mean_luma(render_png)
        if rendered > 1e-3:
            ratios.append(mean_luma(source) / rendered)
    exposure = float(np.median(ratios))
    rows = run(bundle, evidence, frames, work_root / "gate", exposure)
    scores = [score(source, render_png) for _, source, render_png in rows]
    if not scores:
        print("no frames scored")
        return
    mae, edge, ssim = (float(np.mean([s[i] for s in scores])) for i in range(3))
    print(f"poses {len(scores)}  exposure {exposure:.2f}  "
          f"MAE {mae:.2f}  edge IoU {edge:.3f}  SSIM {ssim:.4f}")


def compare(styled: Path, authored: Path, evidence_path: Path, frames: Path, work: Path) -> None:
    """Per-pose: does the styled seed beat the authored one at every pose?"""
    evidence = json.loads(evidence_path.read_text())
    a, ea = gate(styled, evidence, frames, work / "styled")
    b, eb = gate(authored, evidence, frames, work / "authored")
    poses = sorted(set(a) & set(b))
    if not poses:
        print("no common poses")
        return
    wins = [0, 0, 0]
    margins = [[], [], []]
    for name in poses:
        for metric in range(3):
            # MAE lower is better; edge and SSIM higher.
            better = a[name][metric] < b[name][metric] if metric == 0 else a[name][metric] > b[name][metric]
            wins[metric] += int(better)
            sign = -1.0 if metric == 0 else 1.0
            margins[metric].append(sign * (a[name][metric] - b[name][metric]))
    n = len(poses)
    print(f"poses {n}  exposures styled {ea:.2f} authored {eb:.2f}")
    print(f"MAE   styled {np.median([a[p][0] for p in poses]):.2f}  authored {np.median([b[p][0] for p in poses]):.2f}  wins {wins[0]}/{n}")
    print(f"edge  styled {np.median([a[p][1] for p in poses]):.3f}  authored {np.median([b[p][1] for p in poses]):.3f}  wins {wins[1]}/{n}")
    print(f"SSIM  styled {np.median([a[p][2] for p in poses]):.4f}  authored {np.median([b[p][2] for p in poses]):.4f}  wins {wins[2]}/{n}")
    # The instrument writes its own record, stamped with the seed's digest: a
    # registry entry cannot drift from the artifact it describes.
    try:
        import gates
        gates.record("V1.mae", {
            "poses": str(n),
            "styled": f"{np.median([a[p][0] for p in poses]):.2f}",
            "authored": f"{np.median([b[p][0] for p in poses]):.2f}",
            "wins": f"{wins[0]}/{n}",
        }, styled)
        gates.record("V1.ssim", {
            "poses": str(n),
            "styled": f"{np.median([a[p][2] for p in poses]):.4f}",
            "authored": f"{np.median([b[p][2] for p in poses]):.4f}",
            "wins": f"{wins[2]}/{n}",
            "mean_delta": f"{float(np.mean([a[p][2] - b[p][2] for p in poses])):.4f}",
        }, styled)
    except Exception as error:  # the gate must not fail because a record could not be written
        print(f"gates: record skipped ({error})")


if __name__ == "__main__":
    main()
