#!/usr/bin/env python3
"""Closed-loop de-lighting, iterated to convergence.

The fit-only division cannot hold the observation: it divides by the direct
lamps, while the renderer also applies its fill, sun and GI/sky terms, and the
shortfall varies per panel (measured 1.9-3.0x). This pass closes the loop against
the renderer itself: render the panel at the fit views, measure the observed and
rendered linear radiance inside the panel, and divide the albedo by their ratio.

Iterated: each pass re-measures against the *current* bundle, with the same
display exposure law the gate uses (re-calibrated per pass, so the loop targets
the per-panel tone, not the global level). The loop stops when every visible
panel is within `TOLERANCE` of the observation, or after `MAX_PASSES`.

usage: python3 scripts/delight_calibrate.py <styled> <evidence> <frames> <work> <out> [passes]
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import v2_form_metric as V

RHEO = "target/fast/dzog-tool"
TOLERANCE = 0.10
MAX_PASSES = 3
# A reflectance is physical: the loop may not push a panel to zero or above 1.
ALBEDO_RANGE = (0.005, 0.98)


def linear(rgb):
    c = np.asarray(rgb, dtype=np.float64) / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def calibrate_pass(bundle: Path, out: Path, work: Path, evidence: dict, frames: Path):
    """One pass: render, measure per-panel ratios, scale the albedos."""
    unpacked = work / "bundle"
    if unpacked.exists():
        shutil.rmtree(unpacked)
    scene = V.unpack(bundle, unpacked)
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    poses = V.poses(scene, evidence)

    # The gate's display law: hold the observed mean radiance on one pose.
    name0, pose0 = next(iter(poses.items()))
    probe = work / "probe.png"
    V.render(bundle, pose0, probe, 1.0, fov, work / "p")
    source0 = np.asarray(Image.open(frames / name0).convert("L"), dtype=float)
    rendered0 = np.asarray(Image.open(probe).convert("L"), dtype=float)
    exposure = float(source0.mean() / max(rendered0.mean(), 1e-3))

    ratios: list[list[float]] = [[] for _ in panels]
    for name, pose in poses.items():
        source_path = frames / name
        if not source_path.exists():
            continue
        png = work / f"render_{name}"
        if not V.render(bundle, pose, png, exposure, fov, work / "r"):
            continue
        owner, xs, ys = V.ownership(panels, pose, fov)
        source = linear(np.asarray(Image.open(source_path).convert("RGB")))
        rendered = linear(np.asarray(Image.open(png).convert("RGB")))
        for index in range(len(panels)):
            mask = np.zeros((V.H, V.W), dtype=bool)
            mask[ys[owner == index], xs[owner == index]] = True
            if mask.sum() < 512:
                continue
            observed = float(source[mask].mean())
            drew = float(rendered[mask].mean())
            if observed > 1.0e-4 and drew > 1.0e-4:
                ratios[index].append(observed / drew)

    worst = 0.0
    applied = 0
    for index, values in enumerate(ratios):
        if not values:
            continue
        ratio = float(np.median(values))
        worst = max(worst, abs(ratio - 1.0))
        entry = scene["panels"][index]
        albedo = entry.get("albedo", [0.5, 0.5, 0.5])
        entry["albedo"] = [float(np.clip(v * ratio, *ALBEDO_RANGE)) for v in albedo]
        entry["delight_ratio"] = ratio
        entry["delight_provenance"] = "closed-loop"
        applied += 1
        print(f"  panel {index:2} ratio {ratio:+.2f} -> albedo "
              f"{[round(v, 3) for v in entry['albedo']]}")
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
    return exposure, worst, applied


def main() -> None:
    styled, evidence_path, frames, work, out = map(Path, sys.argv[1:6])
    passes = int(sys.argv[6]) if len(sys.argv) > 6 else MAX_PASSES
    work.mkdir(parents=True, exist_ok=True)
    evidence = json.loads(evidence_path.read_text())
    current = styled
    for index in range(passes):
        target = out if index == passes - 1 else work / f"pass{index + 1}.rheob"
        print(f"pass {index + 1}")
        exposure, worst, applied = calibrate_pass(current, target, work, evidence, frames)
        print(f"  exposure {exposure:.2f}  panels {applied}  worst |ratio-1| {worst:.2f}")
        current = target
        if worst < TOLERANCE:
            print(f"  converged at pass {index + 1}")
            break
    if current != out:
        shutil.copyfile(current, out)
    print(f"calibrated -> {out}")


if __name__ == "__main__":
    main()
