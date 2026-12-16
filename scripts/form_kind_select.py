#!/usr/bin/env python3
"""Select panels' micro-form kinds by orientation agreement, and write the bundle.

The fit's own kind choice is a histogram score, which cannot see a *sign*: panel 2
was fitted as corrugated (5) and scored -0.192 orientation agreement, while brick
(3) scores -0.043. This renders each candidate kind on the panel and keeps the one
whose signed-gradient agreement with the footage is highest, over the best-covered
poses where the panel is visible.

usage: python3 scripts/form_kind_select.py <bundle> <evidence> <frames> <work> <out>
              [--panels 1,2] [--poses 8] [--kinds 0,3,5,6]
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


def option(name, default):
    if name not in sys.argv:
        return default
    return sys.argv[sys.argv.index(name) + 1]


def pack(unpacked: Path, out: Path) -> None:
    manifest = unpacked / "manifest.json"
    spec = []
    for section in json.loads(manifest.read_text())["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'] + '.bin')}"]
    subprocess.run([RHEO, "bundle", "pack", "--manifest", str(manifest), "--seed", *spec,
                    "--out", str(out)], check=True, capture_output=True)


def main() -> None:
    bundle, evidence_path, frames, work, out = map(Path, sys.argv[1:6])
    panels_wanted = [int(v) for v in option("--panels", "").split(",") if v]
    pose_cap = int(option("--poses", "8"))
    kinds = [int(v) for v in option("--kinds", "0,3,5,6").split(",")]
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
    if not panels_wanted:
        panels_wanted = list(range(len(panels)))

    # Per panel, the best-covered poses where it is visible.
    visible = {index: [] for index in panels_wanted}
    for name, pose in poses.items():
        if not (frames / name).exists():
            continue
        owner, xs, ys = E.ownership(panels, pose, fov)
        for index in panels_wanted:
            mask = np.zeros((E.H, E.W), dtype=bool)
            mask[ys[owner == index], xs[owner == index]] = True
            if mask.sum() >= 1024:
                visible[index].append((int(mask.sum()), name, pose, mask))
    for index in visible:
        visible[index].sort(reverse=True)
        visible[index] = visible[index][:pose_cap]
        print(f"panel {index}: {len(visible[index])} poses")

    probe_name = next(name for index in visible for _, name, _, _ in visible[index])
    probe_pose = next(pose for index in visible for _, name, pose, _ in visible[index]
                      if name == probe_name)
    probe = work / "probe.png"
    if not E.render(bundle, probe_pose, probe, 1.0, fov, work / "p"):
        raise SystemExit("probe render failed")
    source = np.asarray(Image.open(frames / probe_name).convert("L"), dtype=float)
    drawn = np.asarray(Image.open(probe).convert("L"), dtype=float)
    exposure = float(source.mean() / max(drawn.mean(), 1e-3))
    print(f"exposure {exposure:.2f}")

    chosen = {}
    for index in panels_wanted:
        best = (-np.inf, None)
        for kind in kinds:
            scene["panels"][index]["form"] = kind
            if kind == 0:
                scene["panels"][index]["form_depth"] = 0.0
            (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
            candidate = work / f"p{index}_k{kind}.rheob"
            pack(unpacked, candidate)
            values = []
            for _, name, pose, mask in visible[index]:
                png = work / f"r_{index}_{kind}_{name}"
                if not E.render(candidate, pose, png, exposure, fov, work / f"w{index}_{kind}"):
                    continue
                observed = O.structure(*O.signed_gradients(
                    np.asarray(Image.open(frames / name).convert("L"))), mask)
                drawn_s = O.structure(*O.signed_gradients(
                    np.asarray(Image.open(png).convert("L"))), mask)
                if observed is None or drawn_s is None:
                    continue
                values.append(O.compare(observed, drawn_s)[0])
            mean = float(np.mean(values)) if values else -np.inf
            print(f"  panel {index} kind {kind}: {mean:+.3f}  n {len(values)}")
            if mean > best[0]:
                best = (mean, kind)
        chosen[index] = best[1]
        scene["panels"][index]["form"] = best[1]
        scene["panels"][index]["form_kind_provenance"] = "observed-orientation"
        print(f"panel {index}: chosen kind {best[1]} ({best[0]:+.3f})")

    (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
    pack(unpacked, out)
    print(f"kinds -> {out}")


if __name__ == "__main__":
    main()
