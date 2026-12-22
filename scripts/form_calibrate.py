#!/usr/bin/env python3
"""Calibrate a panel's micro-form amplitude to its observed patch, per panel.

The form join added structure the footage does not have: the high-pass
contrast-structure term favours the authored flat grey at every pose. The
renderer's relief normal perturbance is proportional to `form_depth`, so the
correction is multiplicative: render the panel at the fit views, measure the
high-pass RMS inside the panel for the observation and the render, and scale
`form_depth` by their ratio. A panel whose observed patch carries no structure
(below the frame's own noise floor) drops to `form = none`.

One pass is near-exact for a linear amplitude; the loop runs up to two and stops
when every panel is within `TOLERANCE` of the observed structure.

usage: python3 scripts/form_calibrate.py <styled> <evidence> <frames> <work> <out> [passes]
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parent))
import v2_form_metric as V

RHEO = "target/fast/dzog-tool"
TOLERANCE = 0.25
MAX_PASSES = 2
# Below this high-pass RMS the observation carries no structure to carry.
NOISE_FLOOR = 0.015


def high_pass_rms(gray: np.ndarray, mask: np.ndarray) -> float:
    image = Image.fromarray(gray.astype(np.uint8))
    low = np.asarray(image.filter(ImageFilter.GaussianBlur(3.0)), dtype=np.float32)
    high = gray.astype(np.float32) - low
    return float(np.sqrt(np.mean(high[mask] ** 2)))


def calibrate_pass(bundle: Path, out: Path, work: Path, evidence: dict, frames: Path):
    unpacked = work / "bundle"
    if unpacked.exists():
        shutil.rmtree(unpacked)
    scene = V.unpack(bundle, unpacked)
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    poses = V.poses(scene, evidence)
    name0, pose0 = next(iter(poses.items()))
    probe = work / "probe.png"
    V.render(bundle, pose0, probe, 1.0, fov, work / "p")
    source0 = np.asarray(Image.open(frames / name0).convert("L"), dtype=float)
    rendered0 = np.asarray(Image.open(probe).convert("L"), dtype=float)
    exposure = float(source0.mean() / max(rendered0.mean(), 1e-3))

    ratios: list[list[float]] = [[] for _ in panels]
    observed_energy: list[list[float]] = [[] for _ in panels]
    for name, pose in poses.items():
        source_path = frames / name
        if not source_path.exists():
            continue
        png = work / f"render_{name}"
        if not V.render(bundle, pose, png, exposure, fov, work / "r"):
            continue
        owner, xs, ys = V.ownership(panels, pose, fov)
        source = np.asarray(Image.open(source_path).convert("L"))
        rendered = np.asarray(Image.open(png).convert("L"))
        for index in range(len(panels)):
            mask = np.zeros((V.H, V.W), dtype=bool)
            mask[ys[owner == index], xs[owner == index]] = True
            if mask.sum() < 512:
                continue
            obs = high_pass_rms(source, mask)
            drew = high_pass_rms(rendered, mask)
            observed_energy[index].append(obs)
            if obs > 1.0e-4 and drew > 1.0e-4:
                ratios[index].append(obs / drew)

    worst = 0.0
    changed = 0
    for index, values in enumerate(ratios):
        if not values:
            continue
        ratio = float(np.median(values))
        observed = float(np.median(observed_energy[index]))
        entry = scene["panels"][index]
        depth = float(entry.get("form_depth", 0.0))
        if observed < NOISE_FLOOR:
            depth_new = 0.0
        else:
            depth_new = float(np.clip(depth * min(ratio, 1.0), 0.0, 1.0))
        worst = max(worst, abs(ratio - 1.0))
        entry["form_depth"] = depth_new
        entry["form_calibration"] = ratio
        if depth_new < 0.03:
            entry["form"] = 0
            entry["form_depth"] = 0.0
        entry["form_provenance"] = "observed-calibrated"
        changed += 1
        print(f"  panel {index:2} obs {observed:.3f} ratio {ratio:+.2f} depth "
              f"{depth:.3f} -> {entry['form_depth']:.3f} kind {entry.get('form')}")
    (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
    manifest = unpacked / "manifest.json"
    spec = []
    for section in json.loads(manifest.read_text())["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'] + '.bin')}"]
    subprocess.run(
        [RHEO, "bundle", "pack", "--manifest", str(manifest), "--seed", *spec,
         "--out", str(out)],
        check=True, capture_output=True,
    )
    return exposure, worst, changed


def main() -> None:
    styled, evidence_path, frames, work, out = map(Path, sys.argv[1:6])
    passes = int(sys.argv[6]) if len(sys.argv) > 6 else MAX_PASSES
    work.mkdir(parents=True, exist_ok=True)
    evidence = json.loads(evidence_path.read_text())
    current = styled
    for index in range(passes):
        target = out if index == passes - 1 else work / f"pass{index + 1}.rheob"
        print(f"pass {index + 1}")
        exposure, worst, changed = calibrate_pass(current, target, work, evidence, frames)
        print(f"  exposure {exposure:.2f}  panels {changed}  worst |ratio-1| {worst:.2f}")
        current = target
        if worst < TOLERANCE:
            print(f"  converged at pass {index + 1}")
            break
    if current != out:
        shutil.copyfile(current, out)
    print(f"calibrated -> {out}")


if __name__ == "__main__":
    main()
