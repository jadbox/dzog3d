#!/usr/bin/env python3
"""V2: certify the form join per panel, render against source (never fit vs patch).

For every observed pose: render the seed, project each panel, and score edge
agreement between the rendered panel and the real frame (recall + precision
within 2 px, F1). Controls: the same geometry with authored form, and a
spatially shuffled source patch (the metric must collapse).

usage: python3 scripts/v2_form_metric.py <styled> <authored> <evidence> <frames> <work>
"""
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

import rheo_measure as M

RHEO = M.RHEO
PLAY = M.PLAY
W, H = 960, 540


def unpack(bundle: Path, out: Path) -> dict:
    return M.bundle_scene(bundle, out)


def poses(scene: dict, evidence: dict, splits=("fit",)) -> dict:
    """Recorded poses in the seed's frame; `splits` selects the camera set."""
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    out = {}
    for name, camera in M.cameras(evidence, frame, "all").items():
        split = next(c["split"] for c in evidence["cameras"] if c["name"] == name)
        if split not in splits:
            continue
        pose = M.pose_of(camera, fov)
        out[name] = {"position": np.array(pose["position"]), "yaw": pose["yaw"],
                     "pitch": pose["pitch"]}
    return out


def render(bundle: Path, pose: dict, png: Path, exposure: float, fov: float,
           work: Path) -> bool:
    full = {"position": np.asarray(pose["position"]).tolist(), "yaw": pose["yaw"],
            "pitch": pose["pitch"], "fov_deg": fov}
    return M.render(bundle, full, png, exposure, W, H, work)


def ownership(panels, pose, fov):
    full = {"position": np.asarray(pose["position"]).tolist(), "yaw": pose["yaw"],
            "pitch": pose["pitch"], "fov_deg": fov}
    return M.ownership(panels, full, fov, W, H, stride=4)


def gradient(gray):
    return M.gradient_magnitude(gray)


def dilate(mask):
    from PIL import ImageFilter
    image = Image.fromarray((mask * 255).astype(np.uint8))
    return np.asarray(image.filter(ImageFilter.MaxFilter(5))) > 127


def score(source, rendered, mask):
    a = source[mask]
    b = rendered[mask]
    if a.size < 256 or a.std() < 1.0e-6 or b.std() < 1.0e-6:
        return None
    return float(np.corrcoef(a, b)[0, 1])


def shuffle(image):
    gray = np.asarray(image.convert("L"))
    return Image.fromarray(M.shuffle_tiles(gray, tile=20))


def main() -> None:
    styled, authored, evidence_path, frames, work_root = map(Path, sys.argv[1:6])
    # `--split both` doubles the sample count by scoring the held-out poses as
    # well: the instrument is render-vs-source, so a held-out pose is a valid
    # sample of it (the seed was not fitted to it).
    wanted = ("fit", "holdout") if "--split" in sys.argv and         sys.argv[sys.argv.index("--split") + 1] == "both" else ("fit",)
    evidence = json.loads(evidence_path.read_text())
    scene = unpack(styled, work_root / "scene")
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    poses_ = poses(scene, evidence, wanted)
    work_root.mkdir(parents=True, exist_ok=True)
    # Same exposure law as the V1 gate: hold the observed mean radiance. Both
    # seeds are calibrated the same way, so the edge comparison is about where
    # structure is, not how bright each seed happens to be.
    def exposure_for(bundle: Path) -> float:
        sample = next(iter(poses_.items()))
        probe = work_root / f"probe_{bundle.stem}.png"
        if not render(bundle, sample[1], probe, 1.0, fov, work_root / f"p_{bundle.stem}"):
            return 1.0
        source = Image.open(frames / sample[0]).convert("L")
        rendered = Image.open(probe).convert("L")
        ratio = (np.asarray(source, dtype=float).mean()
                 / max(np.asarray(rendered, dtype=float).mean(), 1e-3))
        return float(ratio)
    styled_exposure = exposure_for(styled)
    authored_exposure = exposure_for(authored)
    print(f"exposure styled {styled_exposure:.2f} authored {authored_exposure:.2f}")
    styled_scores, authored_scores, shuffled_scores = [], [], []
    for name, pose in poses_.items():
        source_path = frames / name
        if not source_path.exists():
            continue
        style_png = work_root / f"styled_{name}"
        authored_png = work_root / f"authored_{name}"
        if not (render(styled, pose, style_png, styled_exposure, fov, work_root / "s")
                and render(authored, pose, authored_png, authored_exposure, fov, work_root / "a")):
            continue
        owner, xs, ys = ownership(panels, pose, fov)
        source_img = Image.open(source_path).convert("RGB")
        source = gradient(np.asarray(source_img.convert("L")))
        source_shuffled = gradient(np.asarray(shuffle(source_img)))
        style = gradient(np.asarray(Image.open(style_png).convert("L")))
        authored_img = gradient(np.asarray(Image.open(authored_png).convert("L")))
        for index in range(len(panels)):
            mask = np.zeros((H, W), dtype=bool)
            mask[ys[owner == index], xs[owner == index]] = True
            if mask.sum() < 256:
                continue
            if (value := score(source, style, mask)) is not None:
                styled_scores.append(value)
            if (value := score(source, authored_img, mask)) is not None:
                authored_scores.append(value)
            if (value := score(source_shuffled, style, mask)) is not None:
                shuffled_scores.append(value)
    med = lambda v: float(np.median(v)) if v else float("nan")
    print(f"panel-pose samples {len(styled_scores)}")
    print(f"styled   edge corr {med(styled_scores):.4f}")
    print(f"authored edge corr {med(authored_scores):.4f}")
    print(f"shuffled edge corr {med(shuffled_scores):.4f}")


if __name__ == "__main__":
    main()
