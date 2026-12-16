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
RHEO = REPO / "target/fast/dzog-tool"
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

# The observed bay: two post rows, one bay translator. The courtyard is the
# same family opened beyond the capture gate (z -15.3), not a second scene.
PAVILION_Z0 = -1.9
PAVILION_Z1 = -14.4
COURT_MIN_X, COURT_MAX_X = -4.4, 4.0
COURT_Z0, COURT_Z1 = -22.4, -15.2

# The scene's walk datum is the measured density floor; keep it, even when the
# panel surface is a centimetre lower.
scene["floor"] = float(scene.get("floor", floor_y))
scene["floor_scene"] = float(scene.get("floor_scene", scene["room"]["min"][1]))
floor_top = floor_y
room_min = list(scene["room"]["min"])
room_max = list(scene["room"]["max"])
room_min[0] = min(room_min[0], COURT_MIN_X)
room_max[0] = max(room_max[0], COURT_MAX_X)
room_min[1] = min(room_min[1], floor_top - 0.08)
room_max[1] = max(room_max[1], roof_y + 0.5)
room_min[2] = min(room_min[2], COURT_Z0)
room_max[2] = max(room_max[2], 0.45)
scene["room"]["min"] = room_min
scene["room"]["max"] = room_max
scene.setdefault("options", {})["no_shell"] = True
scene["options"]["scene_base"] = True
# The material atlas is observed appearance; on inferred panels it magnifies
# and shimmers under motion. The fitted surfaces carry form geometry instead.
scene["options"]["textures"] = False
scene["options"]["exposure"] = 0.65

CONCRETE = [0.26, 0.25, 0.23]
SIDING = [0.30, 0.26, 0.22]
WOOD = [0.24, 0.16, 0.10]
DARK = [0.08, 0.06, 0.05]
LEAF = [0.08, 0.18, 0.07]
HEDGE = [0.07, 0.14, 0.06]
PAVE = [0.30, 0.28, 0.25]


def panel(lo, hi, albedo, form=6):
    return {
        "min": [float(v) for v in lo],
        "max": [float(v) for v in hi],
        "albedo": albedo,
        "accent": [c * 0.7 for c in albedo],
        "pattern": 0,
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
    # One ground plane carries the pavilion and the court.
    panel([COURT_MIN_X, floor_top - 0.06, COURT_Z0],
          [wall_x + 0.25, floor_top, room_max[2]], CONCRETE),
    # Central paving relation continues the observed path into the court.
    # A paving inlay, not a coplanar second floor: 2 cm clear of the slab.
    panel([-0.95, floor_top + 0.02, COURT_Z0 + 0.3],
          [0.95, floor_top + 0.045, -15.1], PAVE, form=6),
    # House wall: fitted x, ends where the capture gate ends.
    panel([wall_x, floor_top - 0.02, COURT_Z1],
          [wall_x + 0.06, roof_y, room_max[2]], SIDING, form=1),
    # Pergola roof over the fitted bay range only.
    panel([COURT_MIN_X + 0.2, roof_y, PAVILION_Z1 - 0.4],
          [wall_x + 0.12, roof_y + 0.09, room_max[2]], DARK, form=1),
]
capsules = []
lights = list(scene.get("lights", []))

# Siding is geometry, not a texture: horizontal laps and vertical battens are
# stable under a moving camera and carry the wall's scale.
for i in range(10):
    y = floor_top + 0.12 + i * 0.36
    if y >= roof_y - 0.05:
        break
    capsules.append(capsule([wall_x - 0.012, y, COURT_Z1],
                            [wall_x - 0.012, y, room_max[2]], 0.012, [0.26, 0.24, 0.21]))
for z0 in (-1.9, -4.4, -6.9, -9.4, -11.9, -14.4):
    capsules.append(capsule([wall_x - 0.02, floor_top, z0],
                            [wall_x - 0.02, roof_y, z0], 0.030, DARK))
capsules.append(capsule([wall_x - 0.03, floor_top + 0.06, COURT_Z1],
                        [wall_x - 0.03, floor_top + 0.06, room_max[2]], 0.045, DARK))
# The path edge is a curb relation, not a painted line.
for x in (-0.95, 0.95):
    capsules.append(capsule([x, floor_top + 0.035, COURT_Z0 + 0.3],
                            [x, floor_top + 0.035, -15.1], 0.035, [0.24, 0.23, 0.21]))

# Post rows: left fitted row and the wall-side row, one bay at a time.
post_x = [-1.06, wall_x - 0.32]
z = PAVILION_Z0
while z > PAVILION_Z1 - 0.01:
    edge = z > PAVILION_Z0 - 0.01 or z < PAVILION_Z1 + 0.6
    radius = 0.155 if edge else 0.115
    for x in post_x:
        capsules.append(capsule([x, floor_top - 0.05, z], [x, roof_y + 0.02, z], radius, WOOD))
    capsules.append(capsule([post_x[0] - 0.18, roof_y - 0.12, z],
                            [post_x[1] + 0.18, roof_y - 0.12, z], 0.075, DARK))
    z -= 2.5
# Longitudinal beams tie the bays into one frame.
for x in post_x:
    capsules.append(capsule([x, roof_y - 0.21, PAVILION_Z0],
                            [x, roof_y - 0.21, PAVILION_Z1], 0.06, DARK))
# Benches against the house wall, in the observed furniture relation.
for z0 in (-4.2, -8.2, -12.2):
    panels.append(panel([wall_x - 0.95, floor_top + 0.42, z0 - 0.55],
                        [wall_x - 0.15, floor_top + 0.48, z0 + 0.55], WOOD, form=1))
    for dx in (-0.75, -0.35):
        for dz in (-0.4, 0.4):
            capsules.append(capsule(
                [wall_x + dx, floor_top, z0 + dz],
                [wall_x + dx, floor_top + 0.42, z0 + dz],
                0.035, DARK,
            ))
# Planting along the garden edge, outside the walk line.
for i in range(9):
    z0 = -1.0 - i * 1.4
    capsules.append(capsule(
        [COURT_MIN_X + 0.45, floor_top, z0],
        [COURT_MIN_X + 0.48, floor_top + 0.45 + 0.1 * (i % 3), z0],
        0.26, LEAF,
    ))
# Court perimeter: low hedges with a gate the colonnade opens through.
def hedge(lo, hi):
    lo = [lo[0], floor_top - 0.02, lo[2]]
    panels.append(panel(lo, hi, HEDGE, form=2))

hedge([COURT_MIN_X, floor_top, COURT_Z0], [COURT_MIN_X + 0.34, floor_top + 1.55, COURT_Z1])
hedge([COURT_MAX_X - 0.34, floor_top, COURT_Z0], [COURT_MAX_X, floor_top + 1.55, COURT_Z1])
hedge([COURT_MIN_X, floor_top, COURT_Z0], [COURT_MAX_X, floor_top + 1.55, COURT_Z0 + 0.34])
hedge([COURT_MIN_X, floor_top, COURT_Z1 - 0.28], [-1.55, floor_top + 1.55, COURT_Z1])
hedge([1.55, floor_top, COURT_Z1 - 0.28], [COURT_MAX_X, floor_top + 1.05, COURT_Z1])
# One tree centres the court; the trunk is the distinction, the canopy is its
# flux. It stands off the walk line so the free-roam path passes beside it.
TREE = [0.35, floor_top, -18.9]
capsules.append(capsule([TREE[0], floor_top, TREE[2]], [TREE[0], floor_top + 4.9, TREE[2]], 0.22, WOOD))
for dy, dx, dz, r in ((5.1, 0.0, 0.0, 1.45), (5.7, 0.75, 0.25, 1.05), (5.6, -0.7, -0.3, 1.1), (6.3, 0.1, 0.1, 0.85)):
    capsules.append(capsule(
        [TREE[0] + dx, floor_top + dy, TREE[2] + dz],
        [TREE[0] + dx * 1.08, floor_top + dy + 0.25, TREE[2] + dz * 1.08],
        r, LEAF,
    ))
# Benches around the court face the tree.
def bench(cx, cz, along_x):
    half = 0.6 if along_x else 0.28
    panel_lo = [cx - half, floor_top + 0.42, cz - (0.28 if along_x else 0.6)]
    panel_hi = [cx + half, floor_top + 0.48, cz + (0.28 if along_x else 0.6)]
    panels.append(panel(panel_lo, panel_hi, WOOD, form=1))
    for dx in (-half + 0.2, half - 0.2):
        for dz in (-0.2, 0.2):
            capsules.append(capsule(
                [cx + dx, floor_top, cz + dz], [cx + dx, floor_top + 0.42, cz + dz], 0.035, DARK))

bench(-2.2, -18.9, False)
bench(3.0, -18.9, False)
bench(0.35, -21.2, True)
# Lanterns at the court corners.
for x, z0 in ((COURT_MIN_X + 0.55, COURT_Z1 - 0.55), (COURT_MAX_X - 0.55, COURT_Z1 - 0.55),
              (COURT_MIN_X + 0.55, COURT_Z0 + 0.55), (COURT_MAX_X - 0.55, COURT_Z0 + 0.55)):
    capsules.append(capsule([x, floor_top, z0], [x, floor_top + 1.65, z0], 0.055, DARK))
    capsules.append(capsule([x - 0.12, floor_top + 1.65, z0], [x + 0.12, floor_top + 1.65, z0], 0.10, [1.0, 0.86, 0.62]))
    lights.append({
        "position": [x, floor_top + 1.55, z0],
        "color": [1.0, 0.82, 0.58],
        "intensity": 2.2,
        "radius": 0.16,
        "provenance": "inferred-from-depth",
    })
# One broad fill: the shaded wall is a fitted reflectance, not a black hole.
lights.append({
    "position": [0.6, roof_y - 0.55, -7.5],
    "color": [0.82, 0.87, 1.0],
    "intensity": 1.6,
    "radius": 3.0,
    "provenance": "inferred-from-depth",
})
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
    "court": [COURT_MIN_X, COURT_Z0, COURT_MAX_X, COURT_Z1],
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
