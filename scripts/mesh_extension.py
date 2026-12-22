#!/usr/bin/env python3
"""Append an inferred pavilion courtyard to the observed mesh carrier.

The observed carrier is the one surface. Inferred triangles carry baked vertex
colour; where an observed view vouches, the witness warp still wins. This is the
first projection of the Holon pavilion family into `evidence/mesh` (DMESH3).

usage: scripts/mesh_extension.py <seed.rheob> <out.rheob>
"""
import json
import math
import shutil
import struct
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RHEO = REPO / "target/fast/dzog-tool"
WORK = Path("/tmp/opencode/mesh_extension")

BUNDLE = Path(sys.argv[1]) if len(sys.argv) > 1 else None
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else None
if BUNDLE is None or OUT is None:
    print("usage: scripts/mesh_extension.py <seed.rheob> <out.rheob>", file=sys.stderr)
    sys.exit(2)

shutil.rmtree(WORK, ignore_errors=True)
subprocess.run([str(RHEO), "bundle", "unpack", str(BUNDLE), str(WORK)], check=True)
scene = json.loads((WORK / "sections/scene.bin").read_text())
floor = float(scene.get("floor", scene["room"]["min"][1]))
authored_floor = float(scene.get("floor_scene", scene["room"]["min"][1]))
scene["floor_scene"] = authored_floor
room_min = list(scene["room"]["min"])
room_max = list(scene["room"]["max"])

# Read the observed mesh.
raw = (WORK / "sections/evidence__mesh.bin").read_bytes()
if raw[:6] != b"DMESH3":
    raise SystemExit("expected a DMESH3 mesh carrier")
vcount, tcount = struct.unpack_from("<2I", raw, 6)
base_v = 14
base_i = base_v + vcount * 36
vertices = []
for i in range(vcount):
    vertices.append(struct.unpack_from("<9f", raw, base_v + i * 36))
indices = list(struct.unpack_from(f"<{tcount * 3}I", raw, base_i))


def add_vertex(p, c, n):
    vertices.append((p[0], p[1], p[2], c[0], c[1], c[2], n[0], n[1], n[2]))
    return len(vertices) - 1


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def norm(v):
    n = math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    return v if n < 1e-9 else (v[0] / n, v[1] / n, v[2] / n)


def quad(p0, p1, p2, p3, color, normal=None):
    # The loader shades with corner normals and computes the triangle normal
    # from winding. Both must agree; the winding is the authority.
    normal = norm(cross(sub(p1, p0), sub(p2, p0)))
    i0 = add_vertex(p0, color, normal)
    i1 = add_vertex(p1, color, normal)
    i2 = add_vertex(p2, color, normal)
    i3 = add_vertex(p3, color, normal)
    indices.extend((i0, i1, i2, i0, i2, i3))


def box(lo, hi, color):
    x0, y0, z0 = lo
    x1, y1, z1 = hi
    # Outward CCW faces; `quad` takes the normal from the winding.
    quad((x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1), color)
    quad((x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0), color)
    quad((x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0), color)
    quad((x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1), color)
    quad((x0, y0, z0), (x0, y1, z0), (x1, y1, z0), (x1, y0, z0), color)
    quad((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1), color)


def cylinder(cx, cz, y0, y1, radius, color, sides=8):
    for i in range(sides):
        a0 = 2.0 * math.pi * i / sides
        a1 = 2.0 * math.pi * (i + 1) / sides
        p0 = (cx + radius * math.cos(a0), y0, cz + radius * math.sin(a0))
        p1 = (cx + radius * math.cos(a1), y0, cz + radius * math.sin(a1))
        p2 = (cx + radius * math.cos(a1), y1, cz + radius * math.sin(a1))
        p3 = (cx + radius * math.cos(a0), y1, cz + radius * math.sin(a0))
        quad(p0, p3, p2, p1, color)


CONCRETE = (0.50, 0.49, 0.47)
WOOD = (0.30, 0.21, 0.13)
DARK = (0.20, 0.14, 0.09)
WALL = (0.34, 0.33, 0.30)
LEAF = (0.10, 0.22, 0.09)

BAY = 2.5
# The observed density's far end, not the scene room end: the gate belongs at
# the surface the capture actually reached. The room seed is smaller than the
# observed shell; placing the gate at room.min.z puts the courtyard behind the
# photogrammetric surface.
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
POST_TOP = floor + 2.15
ROOF_Y = floor + 2.25

# Floor, far wall, side wall, planter, roof.
box((PATH_MIN_X - 0.25, floor - 0.06, COURT_Z),
    (PATH_MAX_X + 0.25, floor, GATE_Z), CONCRETE)
box((PATH_MIN_X - 0.3, floor, COURT_Z - 0.25),
    (PATH_MAX_X + 0.3, POST_TOP + 0.4, COURT_Z), DARK)
box((PATH_MAX_X - 0.06, floor, COURT_Z),
    (PATH_MAX_X + 0.02, POST_TOP, GATE_Z), WALL)
box((PATH_MIN_X - 0.3, floor, COURT_Z),
    (PATH_MIN_X - 0.16, floor + 0.35, GATE_Z), WALL)
box((PATH_MIN_X - 0.3, ROOF_Y, COURT_Z),
    (PATH_MAX_X + 0.3, ROOF_Y + 0.10, GATE_Z), DARK)
# Gate posts/lintel.
for x in (POST_L, POST_R):
    cylinder(x, GATE_Z, floor, POST_TOP + 0.25, POST_RADIUS + 0.04, DARK)
box((POST_L - 0.25, POST_TOP + 0.15, GATE_Z - 0.12),
    (POST_R + 0.25, POST_TOP + 0.35, GATE_Z + 0.12), DARK)
# Colonnade and beams.
z = GATE_Z - BAY * 0.5
while z > COURT_Z + 0.5:
    for x in (POST_L, POST_R):
        cylinder(x, z, floor, POST_TOP, POST_RADIUS, WOOD)
    box((PATH_MIN_X - 0.2, POST_TOP - 0.1, z - 0.06),
        (PATH_MAX_X + 0.2, POST_TOP, z + 0.06), DARK)
    z -= BAY
# Benches.
for z0 in (GATE_Z - 2.2, GATE_Z - 6.4):
    box((POST_L + 0.15, floor + 0.42, z0 - 0.55),
        (POST_L + 0.85, floor + 0.48, z0 + 0.55), WOOD)
    for dx in (0.22, 0.72):
        for dz in (-0.4, 0.4):
            box((POST_L + 0.15 + dx - 0.03, floor, z0 + dz - 0.03),
                (POST_L + 0.15 + dx + 0.03, floor + 0.42, z0 + dz + 0.03), DARK)
# Planting.
for i in range(7):
    z0 = GATE_Z - 1.0 - i * 1.2
    h = 0.45 + 0.12 * (i % 3)
    cylinder(PATH_MIN_X - 0.42, z0, floor, floor + h, 0.26, LEAF, sides=6)

# Write DMESH4: original triangles observed, appended triangles inferred.
new_tris = len(indices) // 3
out_raw = bytearray(b"DMESH4")
out_raw += struct.pack("<2I", len(vertices), new_tris)
for v in vertices:
    out_raw += struct.pack("<9f", *v)
out_raw += struct.pack(f"<{len(indices)}I", *indices)
flags = bytes([0]) * tcount + bytes([1]) * (new_tris - tcount)
out_raw += flags
(WORK / "sections/evidence__mesh.bin").write_bytes(bytes(out_raw))

# Scene: open pavilion, extended room/support, no second visible extension.
scene["room"]["min"][2] = COURT_Z - 0.2
scene.setdefault("options", {})["no_shell"] = True
scene["extension"] = {
    "family": "pavilion_courtyard",
    "carrier": "evidence/mesh",
    "provenance": "inferred",
    "gate_z": GATE_Z,
    "court_z": COURT_Z,
    "bay": BAY,
    "floor": floor,
}
(WORK / "sections/scene.bin").write_text(json.dumps(scene, separators=(",", ":")))

subprocess.run(
    [str(RHEO), "bundle", "set", str(BUNDLE), "evidence/mesh", "inferred",
     str(WORK / "sections/evidence__mesh.bin"), str(OUT)],
    check=True,
)
# The scene section also changed; replace it.
subprocess.run(
    [str(RHEO), "bundle", "set", str(OUT), "scene", "inferred",
     str(WORK / "sections/scene.bin"), str(OUT)],
    check=True,
)
print(
    f"mesh extension: {vcount} -> {len(vertices)} vertices, "
    f"{tcount} -> {new_tris} tris; gate z {GATE_Z:.2f}, court z {COURT_Z:.2f} -> {OUT}"
)
