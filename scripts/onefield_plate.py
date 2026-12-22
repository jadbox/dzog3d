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
DEPTH = float(sys.argv[sys.argv.index("--depth") + 1]) if "--depth" in sys.argv else 5.0
FOV = float(sys.argv[sys.argv.index("--fov") + 1]) if "--fov" in sys.argv else 49.5
SCRATCH = Path("/mnt/storage/opencode/tmp/onefield")

plate = Image.open(PLATE).convert("RGB")
w, h = plate.size
# The plate's vertical fov fixes the focal in pixels; the sheet's world size is
# chosen so its projection at DEPTH fills that fov exactly. A camera shift of
# DEPTH/fx world units is then one plate pixel, i.e. a pure translation.
fov = FOV
fx = (h * 0.5) / np.tan(np.radians(fov * 0.5))
world_w = w * DEPTH / fx
world_h = h * DEPTH / fx
vox = DEPTH / fx
lo = np.array([-world_w * 0.5, -world_h * 0.5, DEPTH - vox], np.float32)
dims = [w, h, 3]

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
# Build-time excitation: the temporal-residual (MAD) image authored with the
# plate, packed as its own section so the player can show moving entities as
# modes of the field rather than recomputing disagreement.
EXCITATION = Path(sys.argv[sys.argv.index("--excitation") + 1]) if "--excitation" in sys.argv else None
if EXCITATION is not None:
    (SCRATCH / "excitation.bin").write_bytes(EXCITATION.read_bytes())
    print(f"excitation section from {EXCITATION}")

# A minimal scene: the sheet's own camera and an empty room. The host supplies
# only the bundle envelope (manifest/provenance); every geometry section is
# replaced, so no host world leaks into the plane.
import json
scene = {
    "schema": "ecrs/procedural/1",
    "name": PLATE.stem,
    "fidelity": "inspired",
    "camera": {"position": [0.0, 0.0, 0.0], "yaw": 0.0, "pitch": 0.0, "fov_deg": float(fov)},
    "room": {"min": [-world_w, -world_h, -1.0], "max": [world_w, world_h, DEPTH + 1.0]},
    "frame_origin": [0.0, 0.0, 0.0],
    "frame_rotation": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    "frame_scale": 1.0,
    "options": {"exposure": 1.0, "fxaa": True, "gi_albedo": 0.55, "volumetric": False},
    "lights": [], "panels": [], "actors": [], "capsules": [], "spheres": [],
    "apertures": [], "shell": [], "points": [], "roof": None, "sky": None,
    "occupancy": None, "observed": None, "overlay": None,
    "light_color": [1.0, 1.0, 1.0],
    "light_color_provenance": "observed-chroma",
    "style_provenance": "inferred",
}
(SCRATCH / "scene.json").write_text(json.dumps(scene))

base = HOST
sections = [("scene", "scene"), ("density", "evidence/density"),
            ("appearance", "evidence/appearance"), ("dense", "evidence/dense")]
if EXCITATION is not None:
    sections.append(("excitation", "evidence/excitation"))
for tag, name in sections:
    out = SCRATCH / f"stage_{tag}.rheob"
    path = SCRATCH / (f"{tag}.json" if tag == "scene" else f"{tag}.bin")
    subprocess.run([sys.executable, str(ROOT / "scripts/pack_section.py"),
                    str(path), name, str(base), str(out)],
                   check=True, capture_output=True)
    base = out
subprocess.run(["cp", str(base), str(OUT)], check=True)
print(f"one-sheet field {w}x{h} at z={DEPTH}, world {world_w:.2f}x{world_h:.2f}, vox {vox:.4f}, fov {fov:.2f} deg -> {OUT}")
print(f"render pose: position [0,0,0] yaw 0 pitch 0 fov_deg {fov:.4f}")
