#!/usr/bin/env python3
"""Evolved surfels -> bundle `evidence/mesh` section as tangent quads.

Field-direct carrier test: each evolved surfel becomes a small quad in
its tangent plane (normal transferred from the fused field by nearest
neighbour, since evolution carries positions/colors only). No TSDF
re-integration: the surface the solver converged to is carried as-is,
which is the book's one-support discipline (§15.10 region integrals
flattened to their tangent patches).

Input: <workdir>/field_evolved.npz (P meters, C 0-255), fused_field.npz
       (P,N,C for normals), evidence.json gauge; bundle for frame.
Output: DMESH1 section (2 tris/surfel, 12 f32 per tri) at
       <workdir>/mesh_section_surfel.bin.

usage: dp2_surfel_section.py <workdir> <bundle.rheob> [--radius 0.09]
       [--gain 1.0] [--scale M] [--max-surfel 320000]
"""
import json, struct, sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import rheo_measure as M

WORK = Path(sys.argv[1])
BUNDLE = Path(sys.argv[2])
RADIUS = float(sys.argv[sys.argv.index("--radius") + 1]) if "--radius" in sys.argv else 0.09
GAIN = float(sys.argv[sys.argv.index("--gain") + 1]) if "--gain" in sys.argv else 1.0
MAXS = int(sys.argv[sys.argv.index("--max-surfel") + 1]) if "--max-surfel" in sys.argv else 320_000

ev = json.load(open(WORK / "evidence.json"))
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else float(ev["gauge"]["scale_m_per_unit"])

_state = WORK / "field_state.npz"
ez = np.load(_state) if (_state.exists() and "--from-state" in sys.argv) else np.load(WORK / "field_evolved.npz")
fz = np.load(WORK / "fused_field.npz")
P, C = ez["P"].astype(np.float64), ez["C"].astype(np.float64)
from scipy.spatial import cKDTree
_, nn = cKDTree(fz["P"]).query(P, workers=4)
N = fz["N"][nn]
N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
print(f"surfels {len(P)}, gauge {SCALE}")

if len(P) > MAXS:
    sel = np.linspace(0, len(P) - 1, MAXS).round().astype(int)
    P, C, N = P[sel], C[sel], N[sel]
    print(f"subsampled to {len(P)}")

# tangent basis: t2 = n x t1 ensures cross(t1,t2) = n (right-handed)
helper = np.where(np.abs(N[:, 1:2]) < 0.9, np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0]))
t1 = np.cross(N, helper)
t1 /= np.maximum(np.linalg.norm(t1, axis=1, keepdims=True), 1e-12)
t2 = np.cross(N, t1)

scene = M.bundle_scene(BUNDLE, Path("/tmp/opencode/surfel_section_unpack"))
frame = M.Frame.of(scene)
def to_world(p_m):
    return frame.to_world(p_m / SCALE)
# transform corners in batches via vectorized frame application
def to_world_arr(A):
    # frame.to_world(p) = scale_f * (R @ p - origin); M.Frame exposes fields
    R = frame.rotation; s = frame.scale; o = frame.origin
    return s * ((A @ R.T) - o)

c00 = to_world_arr(P - t1 * RADIUS - t2 * RADIUS)
c10 = to_world_arr(P + t1 * RADIUS - t2 * RADIUS)
c11 = to_world_arr(P + t1 * RADIUS + t2 * RADIUS)
c01 = to_world_arr(P - t1 * RADIUS + t2 * RADIUS)
base_col = C / 255.0
if "--srgb-lin" in sys.argv:
    base_col = np.power(np.clip(base_col, 0.0, 1.0), 2.2)
col = np.clip(base_col * GAIN, 0.0, 1.5)
if "--class-compensate" in sys.argv:
    # Exact inverse of the observed-triangle response (see
    # dp2_mesh_section.py): final = clamp(base*gain) per class.
    _fn = np.cross(c10 - c00, c11 - c00)
    _fn /= np.maximum(np.linalg.norm(_fn, axis=1, keepdims=True), 1e-12)
    _class = np.where(_fn[:, 1] > 0.5, 3.25, np.where(_fn[:, 1] < -0.5, 1.60, 1.0))
    col = np.clip(base_col * GAIN / (0.30 * _class[:, None]), 0.0, 8.0)
    print(f"class-compensated surfels: up {(_fn[:,1] > 0.5).mean():.2f}, down {(_fn[:,1] < -0.5).mean():.2f}")
n = len(P)
block = np.empty((2 * n, 12), np.float32)
block[0::2, 0:3] = c00; block[0::2, 3:6] = c10; block[0::2, 6:9] = c11; block[0::2, 9:12] = col
block[1::2, 0:3] = c00; block[1::2, 3:6] = c11; block[1::2, 6:9] = c01; block[1::2, 9:12] = col
out = WORK / "mesh_section_surfel.bin"
with open(out, "wb") as fh:
    fh.write(b"DMESH1")
    fh.write(struct.pack("<I", 2 * n))
    block.astype("<f4").tofile(fh)
print(f"wrote {out}: {2*n} tris from {n} surfels, {out.stat().st_size/1e6:.1f} MB")
