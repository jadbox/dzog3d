#!/usr/bin/env python3
"""Choose one panel's micro-form kind by *orientation agreement*, not histogram.

Panel 2's form is significantly anti-correlated with the footage (orientation
agreement -0.324, CI [-0.414, -0.246]): its edges point the wrong way. The
histogram instrument cannot see a sign, so this scores each candidate kind by the
signed-gradient agreement it produces on that panel, over every pose where the
panel is visible, with a bootstrap interval.

usage: python3 scripts/form_kind_orientation.py <bundle> <evidence> <frames> <work> <panel> [kinds]
       (kinds default: 0 3 5 6)
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import v2_form_metric as E
import v2_panel_form as O

RHEO = "target/fast/dzog-tool"


def pack(unpacked: Path, out: Path) -> None:
    manifest = unpacked / "manifest.json"
    spec = []
    for section in json.loads(manifest.read_text())["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'] + '.bin')}"]
    subprocess.run([RHEO, "bundle", "pack", "--manifest", str(manifest), "--seed", *spec,
                    "--out", str(out)], check=True, capture_output=True)


def bootstrap(values, draws=2000, seed=12345):
    values = np.asarray([v for v in values if np.isfinite(v)])
    if values.size == 0:
        return float("nan"), float("nan"), float("nan")
    rng = np.random.default_rng(seed)
    means = np.array([values[rng.integers(0, values.size, values.size)].mean()
                      for _ in range(draws)])
    return float(values.mean()), float(np.percentile(means, 2.5)), float(np.percentile(means, 97.5))


def main() -> None:
    bundle, evidence_path, frames, work = map(Path, sys.argv[1:5])
    panel = int(sys.argv[5]) if len(sys.argv) > 5 else 2
    kinds = [int(v) for v in sys.argv[6:]] or [0, 3, 5, 6]
    work.mkdir(parents=True, exist_ok=True)
    unpacked = work / "bundle"
    if unpacked.exists():
        shutil.rmtree(unpacked)
    scene = E.unpack(bundle, unpacked)
    evidence = json.loads(evidence_path.read_text())
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    poses = E.poses(scene, evidence, ("fit", "holdout"))

    # Every pose where the panel is visible, with its mask.
    visible = []
    for name, pose in poses.items():
        if not (frames / name).exists():
            continue
        owner, xs, ys = E.ownership(panels, pose, fov)
        mask = np.zeros((E.H, E.W), dtype=bool)
        mask[ys[owner == panel], xs[owner == panel]] = True
        if mask.sum() < 512:
            continue
        visible.append((name, pose, mask))
    if not visible:
        print(f"panel {panel} is not visible in any pose")
        return
    print(f"panel {panel} visible at {len(visible)} poses")

    probe_name, probe_pose, _ = visible[0]
    probe = work / "probe.png"
    if not E.render(bundle, probe_pose, probe, 1.0, fov, work / "p"):
        print("probe render failed")
        return
    source = np.asarray(Image.open(frames / probe_name).convert("L"), dtype=float)
    drawn = np.asarray(Image.open(probe).convert("L"), dtype=float)
    exposure = float(source.mean() / max(drawn.mean(), 1e-3))
    print(f"exposure {exposure:.2f}")

    for kind in kinds:
        scene["panels"][panel]["form"] = kind
        if kind == 0:
            scene["panels"][panel]["form_depth"] = 0.0
        (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
        candidate = work / f"kind{kind}.rheob"
        pack(unpacked, candidate)
        values = []
        for name, pose, mask in visible:
            png = work / f"r_{kind}_{name}"
            if not E.render(candidate, pose, png, exposure, fov, work / f"w{kind}"):
                continue
            source_gray = np.asarray(Image.open(frames / name).convert("L"))
            rendered_gray = np.asarray(Image.open(png).convert("L"))
            observed = O.structure(*O.signed_gradients(source_gray), mask)
            drawn_s = O.structure(*O.signed_gradients(rendered_gray), mask)
            if observed is None or drawn_s is None:
                continue
            values.append(O.compare(observed, drawn_s)[0])
        mean, low, high = bootstrap(values)
        print(f"  kind {kind}: orientation agreement mean {mean:+.3f}"
              f"  CI [{low:+.3f}, {high:+.3f}]  n {len(values)}")


if __name__ == "__main__":
    main()
