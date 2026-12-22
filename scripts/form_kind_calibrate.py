#!/usr/bin/env python3
"""Fit each panel's micro-form *kind* to its observed patch's orientation
histogram, where the panel is the observed surface.

The form join's amplitude was measured to be under the observation, so this
measures the other parameter: the kind. For every visible panel it renders the
seed at a few fit poses with that panel's form set to each candidate kind
(none / brick / corrugated / concrete) and keeps the kind whose rendered
orientation histogram is closest to the source patch's (Bhattacharyya
similarity). Pitch and depth are left as the fit measured them.

usage: python3 scripts/form_kind_calibrate.py <styled> <evidence> <frames> <work> <out> [poses]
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
import v2_panel_form as P

RHEO = "target/fast/dzog-tool"
CANDIDATES = [0, 3, 5, 6]  # none, brick, corrugated, concrete


def pack(scene: dict, unpacked: Path, out: Path) -> None:
    (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
    manifest = unpacked / "manifest.json"
    spec = []
    for section in json.loads(manifest.read_text())["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'] + '.bin')}"]
    subprocess.run([RHEO, "bundle", "pack", "--manifest", str(manifest), "--seed", *spec,
                    "--out", str(out)], check=True, capture_output=True)


def main() -> None:
    styled, evidence_path, frames, work, out = map(Path, sys.argv[1:6])
    wanted = int(sys.argv[6]) if len(sys.argv) > 6 else 4
    work.mkdir(parents=True, exist_ok=True)
    unpacked = work / "bundle"
    if unpacked.exists():
        shutil.rmtree(unpacked)
    scene = V.unpack(styled, unpacked)
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    evidence = json.loads(evidence_path.read_text())
    poses = V.poses(scene, evidence)
    names = list(poses)
    step = max(1, len(names) // wanted)
    subset = names[::step][:wanted]

    # Source patches and masks once per pose.
    prepared = []
    for name in subset:
        source_path = frames / name
        if not source_path.exists():
            continue
        owner, xs, ys = V.ownership(panels, poses[name], fov)
        gray = np.asarray(Image.open(source_path).convert("L"))
        prepared.append((name, owner, xs, ys, gray))
    if not prepared:
        print("no poses")
        return

    best_kind = [entry.get("form", 0) for entry in scene["panels"]]
    best_sim = [float("-inf")] * len(panels)
    for index in range(len(panels)):
        visible = any(
            (np.count_nonzero(owner == index) >= 512) for (_, owner, _, _, _) in prepared
        )
        if not visible:
            continue
        for kind in CANDIDATES:
            scene["panels"][index]["form"] = kind
            pack(scene, unpacked, work / "cand.rheob")
            sims = []
            for name, owner, xs, ys, gray in prepared:
                mask = np.zeros((V.H, V.W), dtype=bool)
                mask[ys[owner == index], xs[owner == index]] = True
                if mask.sum() < 512:
                    continue
                png = work / f"r_{name}"
                if not V.render(work / "cand.rheob", poses[name], png, 0.90, fov, work / "r"):
                    continue
                rendered = np.asarray(Image.open(png).convert("L"))
                gxs, gys = P.signed_gradients(gray)
                gxt, gyt = P.signed_gradients(rendered)
                st = P.structure(gxs, gys, mask)
                sh = P.structure(gxt, gyt, mask)
                if None in (st, sh):
                    continue
                sims.append(float(np.sum(np.sqrt(st["hist"] * sh["hist"]))))
            if not sims:
                continue
            value = float(np.median(sims))
            print(f"  panel {index:2} kind {kind}  hist-sim {value:.3f}")
            if value > best_sim[index]:
                best_sim[index] = value
                best_kind[index] = kind
    for index, kind in enumerate(best_kind):
        scene["panels"][index]["form"] = kind
        scene["panels"][index]["form_provenance"] = "observed-kind"
    pack(scene, unpacked, out)
    print("kind fit:")
    for index in range(len(panels)):
        print(f"  panel {index:2} -> kind {best_kind[index]}  sim {best_sim[index]:.3f}")
    print(f"calibrated -> {out}")


if __name__ == "__main__":
    main()
