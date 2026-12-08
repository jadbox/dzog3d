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
# colors from evolved surfels (nearest neighbor); faces far from the
# evolved field are TSDF outliers (grid-bound junk) and are dropped —
# measured: full mesh renders as clutter shards in front of the scene.
ez = np.load(WORK / "field_state.npz") if (WORK / "field_state.npz").exists() and "--from-state" in sys.argv else np.load(WORK / "field_evolved.npz")
from scipy.spatial import cKDTree
tree = cKDTree(ez["P"])
PROX = float(sys.argv[sys.argv.index("--prox") + 1]) if "--prox" in sys.argv else 0.3
PROX_FIRST = "--prox-first" in sys.argv

def _prox_filter(faces_in):
    cen = cv[faces_in].mean(axis=1)
    dist, _ = tree.query(cen, workers=4)
    kept = faces_in[dist < PROX]
    print(f"field-proximity filter: kept {len(kept)}/{len(cen)} clustered faces")
    return kept

def _area_cap(faces_in):
    if len(faces_in) > MAXT:
        a, b, c = cv[faces_in[:, 0]], cv[faces_in[:, 1]], cv[faces_in[:, 2]]
        area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
        keep = np.argsort(-area)[:MAXT]
        faces_in = faces_in[keep]
        print(f"capped to {len(faces_in)} faces by area")
    return faces_in

if PROX_FIRST:
    faces_c = _area_cap(_prox_filter(faces_c))
else:
    faces_c = _prox_filter(_area_cap(faces_c))

MAXEDGE = float(sys.argv[sys.argv.index("--max-edge") + 1]) if "--max-edge" in sys.argv else 0.0
if MAXEDGE > 0.0:
    _a, _b, _c = cv[faces_c[:, 0]], cv[faces_c[:, 1]], cv[faces_c[:, 2]]
    _e = np.maximum(np.linalg.norm(_b - _a, axis=1),
                    np.maximum(np.linalg.norm(_c - _b, axis=1), np.linalg.norm(_a - _c, axis=1)))
    _keep = _e <= MAXEDGE
    print(f"max-edge {MAXEDGE}: kept {int(_keep.sum())}/{len(_e)} faces")
    faces_c = faces_c[_keep]

CARVE = float(sys.argv[sys.argv.index("--carve") + 1]) if "--carve" in sys.argv else 0.0
if CARVE > 0.0:
    # Visibility carving: a face floating in free space sits well in
    # front of the depth observed from every view that projects it;
    # real surface agrees with observed depth in at least one view.
    _K = ev["intrinsics"]
    _fx, _fy, _cx, _cy = _K["fx"], _K["fy"], _K["cx"], _K["cy"]
    _W2, _H2 = int(_K["width"]), int(_K["height"])
    def _quat_R(q):
        w, x, y, z = [float(v) for v in q]
        return np.array([
            [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
            [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
            [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
        ])
    _cen = cv[faces_c].mean(axis=1)
    _front = np.zeros(len(_cen), int)
    _ok = np.zeros(len(_cen), int)
    for _cam in [c for c in ev["cameras"] if c["split"] == "fit"]:
        _Ctr = np.array(_cam["center"], float) * SCALE
        _R = _quat_R(_cam["quaternion"])
        _pc = (_R @ (_cen - _Ctr).T).T
        _in = _pc[:, 2] > 0.2
        _u = (_pc[:, 0] / np.maximum(_pc[:, 2], 1e-9) * _fx + _cx).round().astype(int)
        _v = (_pc[:, 1] / np.maximum(_pc[:, 2], 1e-9) * _fy + _cy).round().astype(int)
        _in &= (_u >= 0) & (_u < _W2) & (_v >= 0) & (_v < _H2)
        if not _in.any():
            continue
        _dm = np.load(WORK / "dp2_depth" / (_cam["name"].rsplit(".", 1)[0] + ".npy"))
        _obs = _dm[_v[_in], _u[_in]]
        _z = _pc[_in, 2]
        _good = np.isfinite(_obs) & (_obs > 0.2)
        _idx = np.where(_in)[0][_good]
        _front[_idx[_z[_good] < _obs[_good] - CARVE]] += 1
        _ok[_idx[np.abs(_z[_good] - _obs[_good]) <= CARVE]] += 1
    _drop = (_front >= 2) & (_ok == 0)
    print(f"visibility carving tol {CARVE}: dropped {int(_drop.sum())}/{len(_cen)} faces (front>=2, ok==0)")
    faces_c = faces_c[~_drop]
KNN = int(sys.argv[sys.argv.index("--color-knn") + 1]) if "--color-knn" in sys.argv else 1
if KNN > 1:
    dd, nn = tree.query(cv, k=KNN, workers=4)
    w = 1.0 / (dd + 0.05)
    vcol = (ez["C"][nn] * w[:, :, None]).sum(axis=1) / w.sum(axis=1)[:, None] / 255.0
else:
    _, nn = tree.query(cv, workers=4)
    vcol = ez["C"][nn] / 255.0
GAIN = float(sys.argv[sys.argv.index("--gain") + 1]) if "--gain" in sys.argv else 1.5
if "--face-color" in sys.argv and sys.argv[sys.argv.index("--face-color") + 1] == "centroid":
    _cen = cv[faces_c].mean(axis=1)
    _, _nn = tree.query(_cen, workers=4)
    base_col = ez["C"][_nn] / 255.0
else:
    base_col = vcol[faces_c].mean(axis=1)
DESAT = float(sys.argv[sys.argv.index("--desat") + 1]) if "--desat" in sys.argv else 0.0
if DESAT > 0.0:
    lum = base_col.mean(axis=1, keepdims=True)
    base_col = base_col * (1.0 - DESAT) + lum * DESAT
if "--srgb-lin" in sys.argv:
    # Renderer treats stored albedo as linear radiance and re-encodes
    # for display; uncompensated sRGB values render washed-bright
    # (measured 2026-12-08: exact comp without linearization 70.4,
    # grey-cap accident 62.7). Linearize source colors first.
    base_col = np.power(np.clip(base_col, 0.0, 1.0), 2.2)
fcol = np.clip(base_col * GAIN, 0.0, 1.5)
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
    # Class from vertex-welded normals, matching the renderer's
    # smooth_observed_normals (area-weighted per-position average +
    # barycentric blend): the shader's class uses the blended normal,
    # so the writer must compensate with the same normal, not the
    # raw face normal (mismatch = 3.25x confetti patches).
    _tri_ev = ev_units[faces_c]
    _cw = np.cross(_tri_ev[:, 1] - _tri_ev[:, 0], _tri_ev[:, 2] - _tri_ev[:, 0])
    _vn = np.zeros_like(cv)
    for _c in range(3):
        np.add.at(_vn, faces_c[:, _c], _cw)
    _vn /= np.maximum(np.linalg.norm(_vn, axis=1, keepdims=True), 1e-12)
    # faces_c indices are into clustered verts cv, but tri is in world
    # space; the frame transform is rigid-free (scale+rotation), so
    # transform welded normals by the same rotation via a probe point.
    _probe = np.array([0.0, 0.0, 0.0])
    _pw = np.array(frame.to_world(_probe))
    _axis = np.array(frame.to_world(np.array([1.0, 0.0, 0.0]))) - _pw
    _axis /= max(np.linalg.norm(_axis), 1e-12)
    # Rebuild rotation columns from basis images (frame may include mirror).
    _cols = []
    for _b in ([1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]):
        _v = np.array(frame.to_world(np.array(_b))) - _pw
        _cols.append(_v / max(np.linalg.norm(_v), 1e-12))
    _R = np.stack(_cols, axis=1)
    _fn = (_vn[faces_c].mean(axis=1) @ _R.T)
    _fn /= np.maximum(np.linalg.norm(_fn, axis=1, keepdims=True), 1e-12)
    _class = np.where(_fn[:, 1] > 0.5, 3.25, np.where(_fn[:, 1] < -0.5, 1.60, 1.0))
    # No 1/class cap: stored albedo may exceed 1 (f32 buffer); the
    # shader clamps AFTER the class multiply, which is the true
    # ceiling. The old cap pinned 97% of faces to a constant 0.30
    # radiance (measured 2026-12-08) — compensation is now exact:
    # final = clamp(base*gain) for every class.
    fcol = np.clip(base_col * GAIN / (0.30 * _class[:, None]), 0.0, 8.0)
    print(f"class-compensated (welded): up {(_fn[:,1] > 0.5).mean():.2f}, down {(_fn[:,1] < -0.5).mean():.2f}")
out = WORK / "mesh_section.bin"
with open(out, "wb") as fh:
    fh.write(b"DMESH1")
    fh.write(struct.pack("<I", len(faces_c)))
    block = np.hstack([tri.reshape(-1, 9), fcol]).astype("<f4")
    block.tofile(fh)
print(f"wrote {out}: {len(faces_c)} tris, {out.stat().st_size/1e6:.1f} MB, world bounds min {world.min(axis=0).round(1)} max {world.max(axis=0).round(1)}")
