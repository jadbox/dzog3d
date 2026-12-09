#!/usr/bin/env python3
"""Rewrite an OBSV appearance section's camera poses into the bundle world.

The bundle stores observed-view *positions* in bundle world but the original
capture yaw/pitch/roll, so the reprojection mixes two gauges: positions and
orientations disagree. The renderer's pose_of is the one frame; this writes
each view's yaw/pitch/roll through it, leaving position, fov, size and pixels
untouched.

usage: rewrite_appearance_poses.py <workdir> <bundle.rheob> <out_section.bin>
"""
import json, struct, subprocess, sys, tempfile
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import rheo_measure as M

WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2]); OUT = Path(sys.argv[3])
tmp = Path(tempfile.mkdtemp(prefix="obs_"))
subprocess.run([str(ROOT / "target/fast/rheo"), "bundle", "unpack", str(BUNDLE), str(tmp)],
               check=True, capture_output=True)
raw = (tmp / "sections" / "evidence__appearance.bin").read_bytes()

ev = json.load(open(WORK / "evidence.json"))
scene = M.bundle_scene(BUNDLE, Path(tempfile.mkdtemp(prefix="obs_scene_")))
frame = M.Frame.of(scene)
cams = M.cameras(ev, frame, "all")

def parse(buf):
    assert buf[:4] == b"OBSV"
    count = struct.unpack("<I", buf[4:8])[0]
    off = 8
    out = []
    for _ in range(count):
        pos = struct.unpack("<3f", buf[off:off + 12])
        yaw, pitch, fov, roll = struct.unpack("<4f", buf[off + 12:off + 28])
        nl = struct.unpack("<I", buf[off + 28:off + 32])[0]
        name = buf[off + 32:off + 32 + nl].decode("utf-8", "replace")
        w, h, ln = struct.unpack("<3I", buf[off + 32 + nl:off + 32 + nl + 12])
        png = buf[off + 32 + nl + 12:off + 32 + nl + 12 + ln]
        out.append(dict(pos=pos, yaw=yaw, pitch=pitch, fov=fov, roll=roll,
                        name=name, w=w, h=h, png=png))
        off += 32 + nl + 12 + ln
    return out

views = parse(raw)
print(f"views {len(views)}")
changed = 0
for v in views:
    cam = cams.get(v["name"])
    if cam is None:
        continue
    pose = M.pose_of(cam, v["fov"])
    v["pos"] = tuple(pose["position"])
    v["yaw"] = float(pose["yaw"])
    v["pitch"] = float(pose["pitch"])
    v["roll"] = float(pose["roll"])
    changed += 1
print(f"rewritten {changed}")

with open(OUT, "wb") as fh:
    fh.write(b"OBSV")
    fh.write(struct.pack("<I", len(views)))
    for v in views:
        b = v["name"].encode()
        fh.write(struct.pack("<3f", *v["pos"]))
        fh.write(struct.pack("<4f", v["yaw"], v["pitch"], v["fov"], v["roll"]))
        fh.write(struct.pack("<I", len(b)))
        fh.write(b)
        fh.write(struct.pack("<III", v["w"], v["h"], len(v["png"])))
        fh.write(v["png"])
print(f"wrote {OUT}: {OUT.stat().st_size} bytes")
