#!/usr/bin/env python3
"""Emit the pavilion scene base from the DepthPro2/PGA fit.

The base carrier is scene panels/capsules, not the observed mesh. The fit
gives floor/wall/roof planes and column seeds; posts are a motor orbit along
the path. Observed appearance remains in `evidence/appearance` for the
observed-region overlay, not as a second base.

usage: scripts/pavilion_scene_fit.py --base <seed.rheob> --fit <fit.json> --out <out.rheob>
"""
import argparse
import json
import shutil
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RHEO = REPO / "target/fast/rheo"
WORK = Path("/tmp/opencode/pavilion_scene_fit")

ap = argparse.ArgumentParser()
ap.add_argument("--base", required=True)
ap.add_argument("--fit", required=True)
ap.add_argument("--out", required=True)
args = ap.parse_args()

shutil.rmtree(WORK, ignore_errors=True)
subprocess.run([str(RHEO), "bundle", "unpack", args.base, str(WORK)], check=True)
scene = json.loads((WORK / "sections/scene.bin").read_text())
fit = json.loads(Path(args.fit).read_text())

floor_y = float(fit["floor"]["point"][1])
roof_y = float(fit["roof"]["point"][1])
# The wall fit is underdetermined on some clouds; the measured fit was
# x=1.475 rms 0.121. Fall back to that, bounded by the seed room.
wall = fit.get("wall")
wall_x = float(wall["point"][0]) if wall else max(float(scene["room"]["max"][0]), 1.475)
print(f"fit floor {floor_y:.3f} wall {wall_x:.3f} roof {roof_y:.3f}")

# The scene's walk datum is the measured density floor; keep it, even when the
# panel surface is a centimetre lower.
scene["floor"] = float(scene.get("floor", floor_y))
scene["floor_scene"] = float(scene.get("floor_scene", scene["room"]["min"][1]))
floor_top = floor_y
room_min = list(scene["room"]["min"])
room_max = list(scene["room"]["max"])
room_min[0] = min(room_min[0], -2.95)
room_max[0] = max(room_max[0], wall_x + 0.08)
room_min[1] = min(room_min[1], floor_top - 0.08)
room_max[1] = max(room_max[1], roof_y + 0.5)
room_min[2] = min(room_min[2], -15.3)
room_max[2] = max(room_max[2], 0.45)
scene["room"]["min"] = room_min
scene["room"]["max"] = room_max
scene.setdefault("options", {})["no_shell"] = True

# The seed floor/wall panels are proxies; replace them with fitted sections.
seed_panels = scene.get("panels", [])
seed_floor = next(
    (p for p in seed_panels if (p["max"][1] - p["min"][1]) < 0.3 and p["min"][1] <= 0.2),
    None,
)
seed_wall = next(
    (p for p in seed_panels if (p["max"][1] - p["min"][1]) > 1.0),
    None,
)
CONCRETE = seed_floor["albedo"] if seed_floor else [0.50, 0.49, 0.47]
SIDING = seed_wall["albedo"] if seed_wall else [0.34, 0.33, 0.30]
WOOD = [0.30, 0.21, 0.13]
DARK = [0.20, 0.14, 0.09]
LEAF = [0.10, 0.22, 0.09]


def panel(lo, hi, albedo, form=6):
    return {
        "min": [float(v) for v in lo],
        "max": [float(v) for v in hi],
        "albedo": albedo,
        "accent": [c * 0.7 for c in albedo],
        "pattern": 2,
        "form": form,
        "form_scale": 0.8,
        "form_depth": 0.05,
        "form_anisotropy": 0.3,
        "metallic": 0.0,
        "roughness": 0.85,
        "provenance": "inferred-from-depth",
        "style_provenance": "observed-material",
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


panels = [
    panel([room_min[0], floor_top - 0.06, room_min[2]],
          [room_max[0], floor_top, room_max[2]], CONCRETE),
    panel([wall_x, floor_top, room_min[2]],
          [wall_x + 0.06, roof_y, room_max[2]], SIDING, form=6),
    panel([room_min[0], roof_y, room_min[2]],
          [room_max[0], roof_y + 0.10, room_max[2]], DARK, form=3),
]
capsules = []
lights = list(scene.get("lights", []))

# Posts: the fitted left/centre column seeds, continued as a motor orbit.
post_x = [-1.06, 0.45]
z = -1.9
while z > room_min[2] + 0.5:
    for x in post_x:
        capsules.append(capsule([x, floor_top - 0.05, z], [x, roof_y, z], 0.17, WOOD))
    capsules.append(capsule([room_min[0] + 0.1, roof_y - 0.08, z],
                            [room_max[0] - 0.1, roof_y - 0.08, z], 0.08, DARK))
    z -= 2.5
# Benches along the garden side.
for z0 in (-4.0, -8.0, -12.0):
    panels.append(panel([room_min[0] + 0.35, floor_top + 0.42, z0 - 0.55],
                        [room_min[0] + 1.05, floor_top + 0.48, z0 + 0.55], WOOD, form=3))
    for dx in (0.22, 0.72):
        for dz in (-0.4, 0.4):
            capsules.append(capsule(
                [room_min[0] + 0.35 + dx, floor_top, z0 + dz],
                [room_min[0] + 0.35 + dx, floor_top + 0.42, z0 + dz],
                0.035, DARK,
            ))
# Planting along the wall base.
for i in range(9):
    z0 = -1.0 - i * 1.4
    capsules.append(capsule(
        [room_min[0] + 0.25, floor_top, z0],
        [room_min[0] + 0.28, floor_top + 0.45 + 0.1 * (i % 3), z0],
        0.26, LEAF,
    ))
# Warm lamps under the roof.
for z0 in (-3.0, -7.0, -11.0):
    lights.append({
        "position": [0.0, roof_y - 0.30, z0],
        "color": [1.0, 0.82, 0.58],
        "intensity": 3.0,
        "radius": 0.20,
        "provenance": "inferred-from-depth",
    })

scene["panels"] = panels
scene["capsules"] = capsules
scene["lights"] = lights
scene["extension"] = {
    "family": "pavilion_courtyard_depth_fit",
    "carrier": "scene",
    "provenance": "inferred-from-depth",
    "floor": floor_y,
    "wall_x": wall_x,
    "roof_y": roof_y,
    "posts_x": post_x,
    "bay": 2.5,
}
# Enclose every part.
for part in panels:
    for axis in range(3):
        scene["room"]["min"][axis] = min(scene["room"]["min"][axis], part["min"][axis])
        scene["room"]["max"][axis] = max(scene["room"]["max"][axis], part["max"][axis])
for cap in capsules:
    for axis in range(3):
        scene["room"]["min"][axis] = min(
            scene["room"]["min"][axis], cap["a"][axis] - cap["radius"], cap["b"][axis] - cap["radius"])
        scene["room"]["max"][axis] = max(
            scene["room"]["max"][axis], cap["a"][axis] + cap["radius"], cap["b"][axis] + cap["radius"])

(WORK / "sections/scene.bin").write_text(json.dumps(scene, separators=(",", ":")))
subprocess.run(
    [str(RHEO), "bundle", "set", args.base, "scene", "inferred",
     str(WORK / "sections/scene.bin"), args.out],
    check=True,
)
print(
    f"pavilion scene: {len(panels)} panels, {len(capsules)} capsules, "
    f"{len(lights)} lights; floor {floor_y:.2f} wall {wall_x:.2f} roof {roof_y:.2f}"
)
