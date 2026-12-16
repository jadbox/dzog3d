#!/usr/bin/env python3
"""Rewrite a bundle's observed-view poses from the geometry convention.

The seed writes each observed view's yaw/pitch from one rotor form; when the
evidence stores the other form, the appearance views face the wrong way and
the field's radiance is sampled from the wrong pixels (measured: native field
54 MAE, geometry-consistent; seed appearance yaw -1.64 vs geometry +1.68).

This rewrites only the pose fields of `evidence/appearance` (positions, yaw,
pitch; fov/roll kept), computes them as:
    world   = scale * (rotation @ evidence - origin)
    forward = rotation @ (R^T e_z)          (world->camera rotor)
    yaw = atan2(f.x, f.z), pitch = asin(f.y)

usage: rewrite_appearance_poses.py <bundle.rheob> <uprighted_evidence.json> <out.rheob>
"""
import json, struct, sys, subprocess
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

BUNDLE = Path(sys.argv[1]); EV = Path(sys.argv[2]); OUT = Path(sys.argv[3])
scene = M.bundle_scene(BUNDLE, Path("/tmp/opencode/appearance_frame"))
frame = M.Frame.of(scene)
ev = json.load(open(EV))
by = {c["name"]: c for c in ev["cameras"]}

def qmat(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ])

unpacked = Path("/tmp/opencode/appearance_rewrite")
subprocess.run([str(Path(__file__).resolve().parent.parent / "target/fast/dzog-tool"),
                "bundle", "unpack", str(BUNDLE), str(unpacked)], check=True,
               capture_output=True)
section = unpacked / "sections" / "evidence__appearance.bin"
raw = bytearray(section.read_bytes())
assert raw[:4] == b"OBSV"
count = struct.unpack_from("<I", raw, 4)[0]
off = 8
rewritten = 0
for _ in range(count):
    name_len = struct.unpack_from("<I", raw, off + 28)[0]
    name = raw[off + 32:off + 32 + name_len].decode()
    w, h, length = struct.unpack_from("<3I", raw, off + 32 + name_len)
    png_at = off + 32 + name_len + 12
    cam = by.get(name)
    if cam is not None:
        c = np.array(cam["center"], float)
        world = frame.scale * (frame.rotation @ c - frame.origin)
        R = qmat(cam["quaternion"])
        fwd = frame.rotation @ (R.T @ np.array([0.0, 0.0, 1.0]))
        fwd /= max(np.linalg.norm(fwd), 1e-9)
        yaw = float(np.arctan2(fwd[0], fwd[2]))
        pitch = float(np.arcsin(np.clip(fwd[1], -1.0, 1.0)))
        fov, roll = struct.unpack_from("<2f", raw, off + 20)
        struct.pack_into("<3f", raw, off, *world)
        struct.pack_into("<4f", raw, off + 12, yaw, pitch, fov, roll)
        rewritten += 1
    off = png_at + length
section.write_bytes(bytes(raw))
print(f"rewrote {rewritten}/{count} observed poses from the geometry convention")
subprocess.run([sys.executable, str(Path(__file__).resolve().parent / "pack_section.py"),
                str(section), "evidence/appearance", str(BUNDLE), str(OUT)], check=True)
print(f"wrote {OUT}")
