#!/usr/bin/env python3
"""Structure-relevant form control: the same geometry and palette with the panel
forms permuted.

The V1 gate's authored control shares the geometry, so its high-pass is the
geometry's edges — aligned with the source by construction. That makes a *flat*
control a shared-geometry control, not a form control. This builds the control
that isolates form: each panel keeps its geometry, palette and provenance and
carries another panel's form (kind, depth, scale, anisotropy). A fitted form that
is a real distinction must beat the permutation at the same poses.

usage: python3 scripts/form_control.py <bundle> <out> <seed>
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

RHEO = "target/fast/dzog-tool"
FIELDS = ("form", "form_depth", "form_scale", "form_anisotropy")


def main() -> None:
    bundle, out, seed = Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])
    work = out.parent / (out.stem + "_unpack")
    if work.exists():
        shutil.rmtree(work)
    subprocess.run([RHEO, "bundle", "unpack", str(bundle), str(work)],
                   check=True, capture_output=True)
    scene_path = work / "sections/scene.bin"
    scene = json.loads(scene_path.read_text())
    panels = scene["panels"]
    order = np.random.default_rng(seed).permutation(len(panels))
    # A derangement keeps the shuffle honest (no panel keeps its own form).
    for attempt in range(64):
        if all(int(order[i]) != i for i in range(len(panels))):
            break
        order = np.random.default_rng(seed + attempt + 1).permutation(len(panels))
    scenes = [dict(panel) for panel in panels]
    for index, source in enumerate(order):
        for field in FIELDS:
            scenes[index][field] = panels[int(source)].get(field, 0)
        scenes[index]["form_control"] = "permuted"
    scene["panels"] = scenes
    scene_path.write_text(json.dumps(scene))
    manifest = work / "manifest.json"
    spec = []
    for section in json.loads(manifest.read_text())["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={work / 'sections' / (section['name'] + '.bin')}"]
    subprocess.run([RHEO, "bundle", "pack", "--manifest", str(manifest), "--seed", *spec,
                    "--out", str(out)], check=True, capture_output=True)
    print("permutation", " ".join(str(int(s)) for s in order))
    print(f"control -> {out}")


if __name__ == "__main__":
    main()
