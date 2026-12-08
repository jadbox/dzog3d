#!/usr/bin/env python3
"""TSDF mesh -> bundle `evidence/mesh` section (field carrier, track 1).

Input: <workdir>/tsdf_mesh.npz (verts in meters, evidence-upright frame)
       + field_evolved.npz (surfel colors) + evidence.json gauge.
Output: <workdir>/mesh_section.bin — "DMESH1", u32 tri count, then per
triangle 12 f32: p0 xyz, p1 xyz, p2 xyz (BUNDLE WORLD meters), rgb.
Vertex clustering at --voxel, degenerate faces dropped, capped by area.
Colors: nearest evolved surfel (KDTree), because the TSDF probe's voxel
lookup greys unmatched regions.

usage: dp2_mesh_section.py <workdir> <bundle.rheob> [--voxel 0.14] [--max-tris 650000]
"""
import json, struct, sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import rheo_measure as M

WORK = Path(sys.argv[1])
BUNDLE = Path(sys.argv[2])
VOX = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.14
MAXT = int(sys.argv[sys.argv.index("--max-tris") + 1]) if "--max-tris" in sys.argv else 650_000

ev = json.load(open(WORK / "evidence.json"))
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else float(ev["gauge"]["scale_m_per_unit"])
MESH_FILE = Path(sys.argv[sys.argv.index("--mesh-file") + 1]) if "--mesh-file" in sys.argv else WORK / "tsdf_mesh.npz"
mesh = np.load(MESH_FILE)
verts, faces = mesh["verts"].astype(np.float64), mesh["faces"]
print(f"mesh {len(verts)} verts {len(faces)} faces, gauge {SCALE}")

# vertex clustering
keys = np.floor(verts / VOX).astype(np.int64)
uniq, inv = np.unique(keys, axis=0, return_inverse=True)
cnt = np.bincount(inv).astype(np.float64)
cv = np.zeros((len(uniq), 3))
np.add.at(cv, inv, verts)
cv /= cnt[:, None]
faces_c = inv[faces]
deg = (faces_c[:, 0] == faces_c[:, 1]) | (faces_c[:, 1] == faces_c[:, 2]) | (faces_c[:, 0] == faces_c[:, 2])
faces_c = faces_c[~deg]
print(f"clustered verts {len(cv)} faces {len(faces_c)} (dropped {int(deg.sum())} degenerate)")
if len(faces_c) > MAXT:
    a, b, c = cv[faces_c[:, 0]], cv[faces_c[:, 1]], cv[faces_c[:, 2]]
    area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
    keep = np.argsort(-area)[:MAXT]
    faces_c = faces_c[keep]
    print(f"capped to {len(faces_c)} faces by area")

# colors from evolved surfels (nearest neighbor); faces far from the
# evolved field are TSDF outliers (grid-bound junk) and are dropped —
# measured: full mesh renders as clutter shards in front of the scene.
ez = np.load(WORK / "field_state.npz") if (WORK / "field_state.npz").exists() and "--from-state" in sys.argv else np.load(WORK / "field_evolved.npz")
from scipy.spatial import cKDTree
tree = cKDTree(ez["P"])
cen_c = cv[faces_c].mean(axis=1)
dist_cen, _ = tree.query(cen_c, workers=4)
PROX = float(sys.argv[sys.argv.index("--prox") + 1]) if "--prox" in sys.argv else 0.3
keep_f = dist_cen < PROX
faces_c = faces_c[keep_f]
print(f"field-proximity filter: kept {len(faces_c)}/{len(cen_c)} clustered faces")
KNN = int(sys.argv[sys.argv.index("--color-knn") + 1]) if "--color-knn" in sys.argv else 1
if KNN > 1:
    dd, nn = tree.query(cv, k=KNN, workers=4)
    w = 1.0 / (dd + 0.05)
    vcol = (ez["C"][nn] * w[:, :, None]).sum(axis=1) / w.sum(axis=1)[:, None] / 255.0
else:
    _, nn = tree.query(cv, workers=4)
    vcol = ez["C"][nn] / 255.0
GAIN = float(sys.argv[sys.argv.index("--gain") + 1]) if "--gain" in sys.argv else 1.5
fcol = np.clip(vcol[faces_c].mean(axis=1) * GAIN, 0.0, 1.5)
# evidence meters -> evidence units -> bundle world
scene = M.bundle_scene(BUNDLE, Path("/tmp/opencode/mesh_section_unpack"))
frame = M.Frame.of(scene)
ev_units = cv / SCALE
world = np.array([frame.to_world(p) for p in ev_units])
tri = world[faces_c]
if "--class-compensate" in sys.argv:
    # Invert room.wgsl's observed-triangle response exactly. With no
    # lightmap page, appearance is `color * 0.30` (alpha 1); the shader
    # then multiplies by 3.25 (up-facing) or 1.60 (down-facing) and
    # clamps to 1.0. Pre-division makes the emitted radiance equal the
    # source color for wall faces, and preserves bright floor detail
    # that the clamp would otherwise clip. Face normals are computed
    # AFTER the frame transform so `up` matches the shader's normal.y.
    _n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    _n /= np.maximum(np.linalg.norm(_n, axis=1, keepdims=True), 1e-12)
    _class = np.where(_n[:, 1] > 0.5, 3.25, np.where(_n[:, 1] < -0.5, 1.60, 1.0))
    # The shader clamps after multiplication, so values above the class
    # ceiling cannot be represented in this branch; keep them at the
    # ceiling rather than darkening the whole face.
    fcol = np.clip(fcol / (0.30 * _class[:, None]), 0.0, 1.0 / _class[:, None])
    print(f"class-compensated: up {(_n[:,1] > 0.5).mean():.2f}, down {(_n[:,1] < -0.5).mean():.2f}")
out = WORK / "mesh_section.bin"
with open(out, "wb") as fh:
    fh.write(b"DMESH1")
    fh.write(struct.pack("<I", len(faces_c)))
    block = np.hstack([tri.reshape(-1, 9), fcol]).astype("<f4")
    block.tofile(fh)
print(f"wrote {out}: {len(faces_c)} tris, {out.stat().st_size/1e6:.1f} MB, world bounds min {world.min(axis=0).round(1)} max {world.max(axis=0).round(1)}")
