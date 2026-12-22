#!/usr/bin/env python3
"""One Wave courtyard materials: cloth and water on the fitted pavilion.

Adds the two material projections that read the pulse as a *form*, not as a
per-material timer:
- a cloth panel (MaterialForm::WEAVE) whose weave height carries the signed
  pulse strain;
- a standing-water panel (MaterialForm::WATER) whose radial ripple is the
  pulse phase, enclosed by a stone rim.
No dust capsules: capsule dust read as floating rocks and was rejected.

usage: scripts/one_wave_materials.py --base <court.rheob> --out <bundle.rheob>
"""
import argparse
import json
import shutil
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RHEO = REPO / "target/fast/dzog-tool"
WORK = Path("/tmp/opencode/one_wave_materials")

ap = argparse.ArgumentParser()
ap.add_argument("--base", required=True)
ap.add_argument("--out", required=True)
ap.add_argument("--amplitude", type=float, default=1.0)
args = ap.parse_args()

shutil.rmtree(WORK, ignore_errors=True)
subprocess.run([str(RHEO), "bundle", "unpack", args.base, str(WORK)], check=True)
scene = json.loads((WORK / "sections/scene.bin").read_text())
floor = float(scene["floor"])
room_min = list(scene["room"]["min"])
room_max = list(scene["room"]["max"])


def panel(lo, hi, albedo, form, roughness=0.85, metallic=0.0, scale=0.8,
          depth=0.05, provenance="inferred-material"):
    return {
        "min": [float(v) for v in lo],
        "max": [float(v) for v in hi],
        "albedo": albedo,
        "accent": [c * 0.7 for c in albedo],
        "pattern": 0,
        "form": form,
        "form_scale": scale,
        "form_depth": depth,
        "form_anisotropy": 0.3,
        "metallic": metallic,
        "roughness": roughness,
        "provenance": "inferred-from-depth",
        "style_provenance": provenance,
    }


def capsule(a, b, radius, color):
    return {
        "a": [float(v) for v in a],
        "b": [float(v) for v in b],
        "radius": float(radius),
        "color": color,
        "emission": 0.0,
        "provenance": "inferred-from-depth",
    }


panels = list(scene.get("panels", []))
capsules = list(scene.get("capsules", []))

# Hanging cloth on the garden side of the gate. The weave relief carries the
# pulse strain; it is not a second deformation path.
panels.append(panel([-2.95, floor + 0.12, -14.86], [-1.55, floor + 2.68, -14.76],
                    [0.62, 0.57, 0.49], form=2, scale=14.0, depth=0.080,
                    roughness=0.90))
capsules.append(capsule([-3.02, floor + 2.70, -14.81], [-1.48, floor + 2.70, -14.81],
                        0.045, [0.14, 0.11, 0.08]))

# Standing water in the court, with a stone rim. The pulse phase drives the
# radial ripple in MaterialForm::WATER; the pool is one boundary form.
pool = [-2.95, -21.15, -1.35, -19.55]
panels.append(panel([pool[0], floor + 0.02, pool[1]], [pool[2], floor + 0.035, pool[3]],
                    [0.015, 0.030, 0.045], form=10, scale=1.8, depth=0.25,
                    roughness=0.04, metallic=0.55))
for x in (pool[0], pool[2]):
    capsules.append(capsule([x, floor + 0.06, pool[1]], [x, floor + 0.06, pool[3]],
                            0.045, [0.20, 0.19, 0.17]))
for z in (pool[1], pool[3]):
    capsules.append(capsule([pool[0], floor + 0.06, z], [pool[2], floor + 0.06, z],
                            0.045, [0.20, 0.19, 0.17]))

scene["panels"] = panels
scene["capsules"] = capsules
scene["pulse"] = {
    "origin": [0.35, floor + 1.0, -18.9],
    "speed": 1.2,
    "width": 0.35,
    "intensity": 2.2,
    "color": [1.0, 0.55, 0.22],
    "start": 0.5,
    "end": 12.0,
    "form": 0.6,
    "amplitude": args.amplitude,
}
scene["extension"] = {
    "family": "one_wave_court_materials",
    "carrier": "scene",
    "provenance": "inferred-from-depth",
    "projections": ["emissive front", "strain", "cloth weave", "water ripple"],
}

for part in panels:
    for axis in range(3):
        room_min[axis] = min(room_min[axis], part["min"][axis])
        room_max[axis] = max(room_max[axis], part["max"][axis])
for cap in capsules:
    for axis in range(3):
        room_min[axis] = min(room_min[axis], cap["a"][axis] - cap["radius"],
                             cap["b"][axis] - cap["radius"])
        room_max[axis] = max(room_max[axis], cap["a"][axis] + cap["radius"],
                             cap["b"][axis] + cap["radius"])
scene["room"]["min"] = room_min
scene["room"]["max"] = room_max

(WORK / "sections/scene.bin").write_text(json.dumps(scene, separators=(",", ":")))
subprocess.run([str(RHEO), "bundle", "set", args.base, "scene", "inferred",
                str(WORK / "sections/scene.bin"), args.out], check=True)
print(f"one wave materials: {len(panels)} panels, {len(capsules)} capsules, "
      f"amplitude {args.amplitude}")
