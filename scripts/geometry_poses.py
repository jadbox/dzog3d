#!/usr/bin/env python3
"""Poses from the geometry convention, for any bundle.

forward = frame.rotation @ (R^T e_z), centre = frame.to_world(camera.center),
yaw = atan2(f.x, f.z), pitch = asin(f.y). These are the poses the field was
built from; the seed's appearance writer uses the other rotor form and can
face the camera backwards (measured on the native film-run bundle).

usage: geometry_poses.py <bundle.rheob> <uprighted_evidence.json> <out.json> [--count N] [--shift S]
Writes a pose list; `--shift` offsets each position along +x (the 1 cm gate).
"""
import json, sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

BUNDLE = Path(sys.argv[1]); EV = Path(sys.argv[2]); OUT = Path(sys.argv[3])
COUNT = int(sys.argv[sys.argv.index("--count") + 1]) if "--count" in sys.argv else 8
SHIFT = float(sys.argv[sys.argv.index("--shift") + 1]) if "--shift" in sys.argv else 0.0
# `--shift-m` takes metres and converts through the bundle's own frame scale,
# so a test labelled 2 cm is actually 2 cm.
SHIFT_M = float(sys.argv[sys.argv.index("--shift-m") + 1]) if "--shift-m" in sys.argv else 0.0

frame = M.Frame.of(M.bundle_scene(BUNDLE, Path("/tmp/opencode/geometry_frame")))
ev = json.load(open(EV))

def qmat(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ])

fov = 66.3836
if ev.get("intrinsics"):
    k = ev["intrinsics"]
    fov = float(np.degrees(2 * np.arctan(k["height"] / (2 * k["fy"]))))
poses = []
for cam in ev["cameras"][:COUNT]:
    world = frame.scale * (frame.rotation @ np.array(cam["center"], float) - frame.origin)
    world[0] += SHIFT + SHIFT_M * frame.scale
    forward = frame.rotation @ (qmat(cam["quaternion"]).T @ np.array([0.0, 0.0, 1.0]))
    forward /= max(np.linalg.norm(forward), 1e-9)
    poses.append({
        "position": world.tolist(),
        "yaw": float(np.arctan2(forward[0], forward[2])),
        "pitch": float(np.arcsin(np.clip(forward[1], -1.0, 1.0))),
        "fov_deg": fov,
    })
OUT.write_text(json.dumps(poses, indent=1))
print(f"wrote {OUT}: {len(poses)} geometry poses, shift {SHIFT} units + {SHIFT_M} m")
