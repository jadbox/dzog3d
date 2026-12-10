#!/usr/bin/env python3
"""Compile a fixed-camera plate into a one-sheet field and render it.

This is T1 of tasks_1field.md: a rank-1 observation set (one camera, one
image) whose minimal-curvature solution is a plane. The field is written in the
*existing* sections (`evidence/density`, `evidence/appearance`, `evidence/dense`)
and rendered by the normal field player - no plane profile, no plane branch.

usage: onefield_plate.py <host.rheob> <plate.png> <out.rheob> [--depth 500]
The host supplies only the scene/player plumbing; its density, appearance and
dense sections are replaced.
"""
import struct, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
HOST = Path(sys.argv[1]); PLATE = Path(sys.argv[2]); OUT = Path(sys.argv[3])
DEPTH = float(sys.argv[sys.argv.index("--depth") + 1]) if "--depth" in sys.argv else 500.0
SCRATCH = Path("/mnt/storage/opencode/tmp/onefield")

plate = Image.open(PLATE).convert("RGB")
w, h = plate.size
# Focal in pixels = depth in world units: one world unit per plate pixel, so the
# sheet maps 1:1 at its own depth and a camera translation is a pixel shift.
fx = DEPTH
fov = 2.0 * np.degrees(np.arctan((h * 0.5) / fx))
lo = np.array([-w * 0.5, -h * 0.5, DEPTH - 1.0], np.float32)
dims = [w, h, 3]
vox = 1.0

# --- density: a single occupied sheet at z = DEPTH -------------------------
cells = np.zeros((dims[0] * dims[1] * dims[2], 4), np.float32)
cells[:, 0:3] = 0.5
mid = np.zeros((dims[0], dims[1]), np.int64)
idx = np.arange(dims[0] * dims[1])
k = idx + dims[0] * dims[1] * 1                 # z slice 1
cells[k, 3] = 2.0 / vox                          # occupancy well above threshold
density = bytearray(b"DDENS2")
density += struct.pack("<3I", *dims)
density += lo.astype("<f4").tobytes()
density += struct.pack("<f", vox)
density += struct.pack("<f", -0.35)
density += cells.astype("<f4").tobytes()

# --- appearance: one observation of the plate ------------------------------
png = (SCRATCH / "plate.png")
SCRATCH.mkdir(parents=True, exist_ok=True)
plate.save(png)
raw = png.read_bytes()
name = b"diablo_plate.png"
app = bytearray(b"OBSV" + struct.pack("<I", 1))
app += struct.pack("<3f", 0.0, 0.0, 0.0)                 # position
app += struct.pack("<4f", 0.0, 0.0, fov, 0.0)            # yaw, pitch, fov, roll
app += struct.pack("<I", len(name)) + name
app += struct.pack("<3I", w, h, len(raw)) + raw

# --- dense: the one view's depth is the sheet ------------------------------
depth_map = np.full((h, w), DEPTH, np.float32)
dense = bytearray(b"DNSV" + struct.pack("<I", 1))
dense += struct.pack("<I", len(name)) + name + struct.pack("<2I", w, h)
dense += depth_map.astype("<f4").tobytes()

SCRATCH.mkdir(parents=True, exist_ok=True)
for tag, blob in (("density", density), ("appearance", app), ("dense", dense)):
    (SCRATCH / f"{tag}.bin").write_bytes(bytes(blob))

base = HOST
for tag in ("density", "appearance", "dense"):
    out = SCRATCH / f"stage_{tag}.rheob"
    subprocess.run([sys.executable, str(ROOT / "scripts/pack_section.py"),
                    str(SCRATCH / f"{tag}.bin"), f"evidence/{tag}", str(base), str(out)],
                   check=True, capture_output=True)
    base = out
subprocess.run(["cp", str(base), str(OUT)], check=True)
print(f"one-sheet field {w}x{h} at z={DEPTH}, fov {fov:.2f} deg -> {OUT}")
print(f"render pose: position [0,0,0] yaw 0 pitch 0 fov_deg {fov:.4f}")
