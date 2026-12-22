#!/usr/bin/env python3
"""Visibility-aware per-face color for the mesh section (10.9 carrier).

Each mesh face centroid is projected into every fit camera; faces
whose nearest surfel depth is occluded (behind the DP2 depth surface
by > tol) are rejected for that view. Surviving views vote with
foreshortening weight; the face color is the weighted mean. This is
the panel_pages visibility law on the field's own faces — no fitted
albedo, no nearest-neighbour bleed across edges.

Inputs are read from the DMESH1 section in <workdir>/mesh_section.bin
(tris in bundle-world meters) — colors are rewritten in place, radius
per face kept. Evidence frames are in bundle-world via the base
bundle's recorded frame (same conversion the gate uses).

usage: dp2_face_color.py <workdir> <base_bundle.rheob> [--tol 0.12]
Writes <workdir>/mesh_section.bin (colors replaced), prints coverage.
"""
import json, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
import rheo_measure as M

WORK = Path(sys.argv[1])
BASE = Path(sys.argv[2])
TOL = float(sys.argv[sys.argv.index("--tol") + 1]) if "--tol" in sys.argv else 0.12

ev = json.load(open(WORK / "evidence.json"))
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else 0.7360
K = ev["intrinsics"]; fx, fy, cx, cy = K["fx"], K["fy"], K["cx"], K["cy"]
W, H = int(K["width"]), int(K["height"])
fit = [c for c in ev["cameras"] if c["split"] == "fit"]

sec_path = WORK / "mesh_section.bin"
sec = sec_path.read_bytes()
assert sec[:6] == b"DMESH1"
n = struct.unpack("<I", sec[6:10])[0]
# strip atlas prefix if present (exact-length rule, mirrors loader)
base_off = 10
if len(sec) == 10 + 128 * 128 * 4 + n * 48:
    base_off = 10 + 128 * 128 * 4
arr = np.frombuffer(sec[base_off:base_off + n * 48], dtype="<f4").reshape(n, 12).copy()
tris = arr[:, :9].reshape(n, 3, 3)
cen = tris.mean(axis=1)
print(f"faces {n}, tol {TOL}")

scene = M.bundle_scene(BASE, Path("/tmp/opencode/face_color_unpack"))
frame = M.Frame.of(scene)
# bundle-world face centroids -> evidence units -> meters for projection compare
# evidence frames live in evidence frame; poses via rheo_measure conversion
def quat_R(q):
    w, x, y, z = [float(v) for v in q]
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

# face centroids in evidence meters: invert frame.to_world
# to_world(p_ev) = fscale * (R @ p_ev - origin) => p_ev = R^T (p/fscale + origin)
R = frame.rotation; fs = frame.scale; org = frame.origin
cen_ev = ((cen / fs + org) @ R) * SCALE
# face normals (world) -> evidence meters direction (rotation only)
e1 = tris[:, 1] - tris[:, 0]; e2 = tris[:, 2] - tris[:, 0]
nw = np.cross(e1, e2)
nw /= np.maximum(np.linalg.norm(nw, axis=1, keepdims=True), 1e-12)
n_ev = nw @ R
n_ev /= np.maximum(np.linalg.norm(n_ev, axis=1, keepdims=True), 1e-12)

acc = np.zeros((n, 3), np.float64)
wsum = np.zeros(n)
cache = {}
for cam in fit:
    name = cam["name"]
    dmap = np.load(WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")).astype(np.float32)
    C = np.array(cam["center"], float) * SCALE
    Rc = quat_R(cam["quaternion"])
    rel = cen_ev - C
    pc = rel @ Rc.T
    z = pc[:, 2]
    ok = z > 0.3
    if not ok.any():
        continue
    u = (pc[:, 0] / np.where(z == 0, 1e-9, z) * fx + cx)
    v = (pc[:, 1] / np.where(z == 0, 1e-9, z) * fy + cy)
    ui = np.round(u).astype(int); vi = np.round(v).astype(int)
    inside = ok & (ui >= 0) & (ui < W) & (vi >= 0) & (vi < H)
    if not inside.any():
        continue
    # occlusion: face depth vs measured depth at its pixel
    dmeas = dmap[vi[inside], ui[inside]]
    vis = np.abs(z[inside] - dmeas) < TOL
    idx = np.where(inside)[0][vis]
    if len(idx) == 0:
        continue
    view_dir = rel[idx] / np.maximum(np.linalg.norm(rel[idx], axis=1, keepdims=True), 1e-9)
    facing = np.abs(np.einsum("ij,ij->i", n_ev[idx], -view_dir))
    img = np.asarray(Image.open(WORK / "frames" / name).convert("RGB"), float)
    w = facing / (z[idx] ** 2)
    acc[idx] += img[vi[idx], ui[idx]] * w[:, None]
    wsum[idx] += w
    cache[name] = True

colored = wsum > 0
newcol = np.where(colored[:, None], acc / np.maximum(wsum, 1e-9)[:, None] / 255.0, arr[:, 9:12])
arr[:, 9:12] = newcol.astype("<f4")
out = sec[:base_off] + arr.astype("<f4").tobytes() + sec[base_off + n * 48:]
sec_path.write_bytes(out)
print(f"recolored {int(colored.sum())}/{n} faces ({colored.mean():.2f}), kept rest")
