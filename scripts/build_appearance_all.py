#!/usr/bin/env python3
"""Build an OBSV appearance section for every registered view.

The product bundle should carry the whole observed support; the measurement
bundle keeps its 48-view discipline. This writes one OBSV entry per evidence
camera, with the pose in the renderer frame (`pose_of`) and the source frame
as PNG — the format the player already parses.

usage: build_appearance_all.py <workdir> <bundle.rheob> <out_section.bin>
"""
import io, json, struct, sys, tempfile
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import rheo_measure as M

WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2]); OUT = Path(sys.argv[3])
def arg(flag, default=None):
    return sys.argv[sys.argv.index(flag) + 1] if flag in sys.argv else default
NAMES_FILE = arg("--names-file")
ev = json.load(open(WORK / "evidence.json"))
scene = M.bundle_scene(BUNDLE, Path(tempfile.mkdtemp(prefix="all_app_scene_")))
frame = M.Frame.of(scene)
fov = float(scene["camera"]["fov_deg"])
cams = M.cameras(ev, frame, "all")
if NAMES_FILE:
    keep = {line.strip() for line in open(NAMES_FILE) if line.strip()}
    cams = {k: v for k, v in cams.items() if k in keep}

entries = []
for name, cam in cams.items():
    src = WORK / "frames" / name
    if not src.exists():
        continue
    img = Image.open(src).convert("RGB")
    buf = io.BytesIO()
    img.save(buf, format="PNG", compress_level=3)
    png = buf.getvalue()
    pose = M.pose_of(cam, fov)
    entries.append((pose, name, img.width, img.height, png))
print(f"views {len(entries)} fov {fov:.3f}")

with open(OUT, "wb") as fh:
    fh.write(b"OBSV")
    fh.write(struct.pack("<I", len(entries)))
    for pose, name, w, h, png in entries:
        fh.write(struct.pack("<3f", *pose["position"]))
        fh.write(struct.pack("<4f", pose["yaw"], pose["pitch"], fov, pose["roll"]))
        b = name.encode()
        fh.write(struct.pack("<I", len(b)))
        fh.write(b)
        fh.write(struct.pack("<III", w, h, len(png)))
        fh.write(png)
print(f"wrote {OUT}: {OUT.stat().st_size} bytes")
