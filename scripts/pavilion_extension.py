#!/usr/bin/env python3
"""First pavilion-courtyard extension around a video-seed pavilion.

Prototype of the Holon `PavilionFamily`: read the seed's datum, palette and
floor, then project a reached colonnade/courtyard through a gate. Every added
part is `inferred`; the observed sections are untouched.

usage: scripts/pavilion_extension.py <seed.rheob> <out.rheob>
"""
import json
import shutil
import struct
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RHEO = REPO / "target/fast/dzog-tool"
WORK = Path("/tmp/opencode/pavilion_extension")

BUNDLE = Path(sys.argv[1]) if len(sys.argv) > 1 else None
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else None
if BUNDLE is None or OUT is None:
    print("usage: scripts/pavilion_extension.py <seed.rheob> <out.rheob>", file=sys.stderr)
    sys.exit(2)

shutil.rmtree(WORK, ignore_errors=True)
subprocess.run([str(RHEO), "bundle", "unpack", str(BUNDLE), str(WORK)], check=True)
scene = json.loads((WORK / "sections/scene.bin").read_text())

floor = float(scene.get("floor", scene["room"]["min"][1]))
authored_floor = float(scene.get("floor_scene", scene["room"]["min"][1]))
scene["floor_scene"] = authored_floor
room_min = scene["room"]["min"]
room_max = scene["room"]["max"]
# The observed floor panel's top is the visible datum; the walk datum is `floor`.
floor_top = floor
for panel in scene.get("panels", []):
    if (panel["max"][1] - panel["min"][1]) < 0.3 and panel["min"][1] <= floor + 0.2:
        floor_top = max(floor_top, float(panel["max"][1]))

# Measured-ish pavilion parameters from the seed family. These stay explicit
# so the Rust Holon form can take them as a seed vector later.
BAY = 2.5
# Gate at the observed density far end, not the smaller scene room end.
density = (WORK / "sections/evidence__density.bin").read_bytes()
dims_d = struct.unpack_from("<3I", density, 6)
lo_d = struct.unpack_from("<3f", density, 18)
GATE_Z = lo_d[2] - 0.10
COURT_Z = GATE_Z - 9.0
PATH_MIN_X = room_min[0] + 0.15
PATH_MAX_X = room_max[0] - 0.15
POST_L = PATH_MIN_X + 0.20
POST_R = PATH_MAX_X - 0.20
POST_RADIUS = 0.16
POST_TOP = floor_top + 2.15
ROOF_Y = floor_top + 2.25

CONCRETE = [0.50, 0.49, 0.47]
WOOD = [0.30, 0.21, 0.13]
DARK_WOOD = [0.20, 0.14, 0.09]
LEAF = [0.10, 0.22, 0.09]


def panel(min_, max_, albedo, form=6, provenance="inferred", pattern=2):
    return {
        "min": [float(v) for v in min_],
        "max": [float(v) for v in max_],
        "albedo": albedo,
        "accent": [c * 0.7 for c in albedo],
        "pattern": pattern,
        "form": form,
        "form_scale": 0.8,
        "form_depth": 0.05,
        "form_anisotropy": 0.3,
        "metallic": 0.0,
        "roughness": 0.85,
        "provenance": provenance,
        "style_provenance": "inferred-relation",
    }


def capsule(a, b, radius, color, provenance="inferred"):
    return {
        "a": [float(v) for v in a],
        "b": [float(v) for v in b],
        "radius": float(radius),
        "color": color,
        "emission": 0.0,
        "provenance": provenance,
    }


panels = list(scene.get("panels", []))
capsules = list(scene.get("capsules", []))
lights = list(scene.get("lights", []))

# Courtyard floor: one concrete plane from the gate to the far wall.
panels.append(panel([PATH_MIN_X - 0.25, floor - 0.06, COURT_Z],
                    [PATH_MAX_X + 0.25, floor_top, GATE_Z], CONCRETE))
# Gate frame: two posts and a lintel; a threshold, not a blend.
panels.append(panel([POST_L - 0.22, floor_top, GATE_Z - 0.1],
                    [POST_L + 0.22, POST_TOP + 0.25, GATE_Z + 0.1], DARK_WOOD, form=0))
panels.append(panel([POST_R - 0.22, floor_top, GATE_Z - 0.1],
                    [POST_R + 0.22, POST_TOP + 0.25, GATE_Z + 0.1], DARK_WOOD, form=0))
panels.append(panel([POST_L - 0.25, POST_TOP + 0.15, GATE_Z - 0.12],
                    [POST_R + 0.25, POST_TOP + 0.35, GATE_Z + 0.12], DARK_WOOD, form=0))
# Far wall closes the courtyard; the return loop is along the sides.
panels.append(panel([PATH_MIN_X - 0.3, floor_top, COURT_Z - 0.25],
                    [PATH_MAX_X + 0.3, POST_TOP + 0.4, COURT_Z], DARK_WOOD, form=3))
# Side wall on the building side, low planter wall on the garden side.
panels.append(panel([PATH_MAX_X - 0.06, floor_top, COURT_Z],
                    [PATH_MAX_X + 0.02, POST_TOP, GATE_Z], [0.34, 0.33, 0.30], form=6))
panels.append(panel([PATH_MIN_X - 0.3, floor_top, COURT_Z],
                    [PATH_MIN_X - 0.16, floor_top + 0.35, GATE_Z], [0.30, 0.29, 0.26], form=6))
# Roof over the courtyard: beams + a light canopy. The observed pavilion is
# covered; the courtyard stays under the same order.
panels.append(panel([PATH_MIN_X - 0.3, ROOF_Y, COURT_Z],
                    [PATH_MAX_X + 0.3, ROOF_Y + 0.10, GATE_Z], DARK_WOOD, form=3))
# Posts and beams at the measured bay rhythm.
z = GATE_Z - BAY * 0.5
while z > COURT_Z + 0.5:
    for x in (POST_L, POST_R):
        capsules.append(capsule([x, floor_top - 0.05, z], [x, POST_TOP, z], POST_RADIUS, WOOD))
    capsules.append(capsule([PATH_MIN_X - 0.2, POST_TOP - 0.05, z],
                            [PATH_MAX_X + 0.2, POST_TOP - 0.05, z], 0.09, DARK_WOOD))
    z -= BAY
# Benches: two bays, low slabs on legs.
for z0 in (GATE_Z - 2.2, GATE_Z - 6.4):
    panels.append(panel([POST_L + 0.15, floor_top + 0.42, z0 - 0.55],
                        [POST_L + 0.85, floor_top + 0.48, z0 + 0.55], WOOD, form=3))
    for dx in (0.22, 0.72):
        capsules.append(capsule([POST_L + 0.15 + dx, floor_top, z0 - 0.4],
                                [POST_L + 0.15 + dx, floor_top + 0.42, z0 - 0.4], 0.035, DARK_WOOD))
        capsules.append(capsule([POST_L + 0.15 + dx, floor_top, z0 + 0.4],
                                [POST_L + 0.15 + dx, floor_top + 0.42, z0 + 0.4], 0.035, DARK_WOOD))
# Planting capsules along the garden wall; low dark-green columns, not a forest.
for i in range(7):
    z0 = GATE_Z - 1.0 - i * 1.2
    h = 0.45 + 0.12 * (i % 3)
    capsules.append(capsule([PATH_MIN_X - 0.42, floor_top, z0],
                            [PATH_MIN_X - 0.38, floor_top + h, z0], 0.28, LEAF))
# Two warm lamps under the canopy; the observed light stays.
for z0 in (GATE_Z - 2.0, GATE_Z - 6.5):
    lights.append({
        "position": [0.0, POST_TOP - 0.35, z0],
        "color": [1.0, 0.82, 0.58],
        "intensity": 3.0,
        "radius": 0.20,
        "provenance": "inferred-relation",
    })

scene["panels"] = panels
scene["capsules"] = capsules
scene["lights"] = lights
scene.setdefault("options", {})["no_shell"] = True
# The room is the enclosure of every part: a panel outside it is a scene
# schema error, not a hidden extension.
for part in panels:
    for axis in range(3):
        scene["room"]["min"][axis] = min(scene["room"]["min"][axis], part["min"][axis])
        scene["room"]["max"][axis] = max(scene["room"]["max"][axis], part["max"][axis])
for capsule in capsules:
    for axis in range(3):
        scene["room"]["min"][axis] = min(
            scene["room"]["min"][axis], capsule["a"][axis] - capsule["radius"],
            capsule["b"][axis] - capsule["radius"])
        scene["room"]["max"][axis] = max(
            scene["room"]["max"][axis], capsule["a"][axis] + capsule["radius"],
            capsule["b"][axis] + capsule["radius"])
scene["room"]["min"][2] = min(scene["room"]["min"][2], COURT_Z - 0.2)
scene["extension"] = {
    "family": "pavilion_courtyard",
    "provenance": "inferred",
    "gate_z": GATE_Z,
    "court_z": COURT_Z,
    "bay": BAY,
    "post_radius": POST_RADIUS,
    "floor": floor,
}
(WORK / "sections/scene.bin").write_text(json.dumps(scene, separators=(",", ":")))
subprocess.run(
    [str(RHEO), "bundle", "set", str(BUNDLE), "scene", "inferred",
     str(WORK / "sections/scene.bin"), str(OUT)],
    check=True,
)
print(
    f"pavilion extension: {len(panels)} panels, {len(capsules)} capsules, "
    f"{len(lights)} lights; gate z {GATE_Z:.2f}, courtyard z {COURT_Z:.2f} -> {OUT}"
)
