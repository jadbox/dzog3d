#!/usr/bin/env python3
"""TSDF mesh -> DMESH2 section with correctly baked per-vertex lightmap radiance.

DMESH2 layout (all little-endian):
  magic "DMESH2"
  u32 vertex_count
  u32 triangle_count
  f32[3] bounds_min_m, f32[3] bounds_max_m   (evidence-meter decode check)
  u8[128*128*4] lightmap page 0 texels (source radiance / 5, RGB8)
  per clustered vertex: xyz bundle-world (3 f32), lm_uv (2 f32)
  per triangle: u32 vertex indices (3)

The shader samples page 0 and multiplies by 5.0, then applies its
class factor (3.25 for up-facing, 1.60 for down-facing, clamp 1.0).
Writer therefore stores radiance/(5*class) in the page, keyed by a
per-vertex atlas cell chosen from local geometry — radiance itself is
visibility-voted from source frames per vertex, occluded by the
measured DP2 depth surface. Triangle albedo is set neutral white in
the loader path by construction (appearance branch returns page).
"""
import json, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
import rheo_measure as M

WORK = Path(sys.argv[1])
BUNDLE = Path(sys.argv[2])
VOX = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.14
MAXT = int(sys.argv[sys.argv.index("--max-tris") + 1]) if "--max-tris" in sys.argv else 650_000
TOL = float(sys.argv[sys.argv.index("--tol") + 1]) if "--tol" in sys.argv else 0.12
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else 0.7360

ev = json.load(open(WORK / "evidence.json"))
K = ev["intrinsics"]; fx, fy, cx, cy = float(K["fx"]), float(K["fy"]), float(K["cx"]), float(K["cy"])
W, H = int(K["width"]), int(K["height"])
fit = [c for c in ev["cameras"] if c["split"] == "fit"]

def quat_R(q):
    w, x, y, z = [float(v) for v in q]
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

mesh = np.load(WORK / "tsdf_mesh.npz")
verts, faces = mesh["verts"].astype(np.float64), mesh["faces"]
print(f"mesh {len(verts)} verts {len(faces)} faces, gauge {SCALE}")

# cluster (same rule as DMESH1 writer)
keys = np.floor(verts / VOX).astype(np.int64)
uniq, inv = np.unique(keys, axis=0, return_inverse=True)
cnt = np.bincount(inv).astype(np.float64)
cv = np.zeros((len(uniq), 3)); np.add.at(cv, inv, verts); cv /= cnt[:, None]
faces_c = inv[faces]
deg = (faces_c[:, 0] == faces_c[:, 1]) | (faces_c[:, 1] == faces_c[:, 2]) | (faces_c[:, 0] == faces_c[:, 2])
faces_c = faces_c[~deg]
print(f"clustered verts {len(cv)} faces {len(faces_c)}")

# vertex normals from clustered faces
fn = np.cross(cv[faces_c[:, 1]] - cv[faces_c[:, 0]], cv[faces_c[:, 2]] - cv[faces_c[:, 0]])
fa = 0.5 * np.linalg.norm(fn, axis=1)
vn = np.zeros_like(cv)
for k in range(3):
    np.add.at(vn, faces_c[:, k], fn * fa[:, None])
vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)

# proximity filter on clustered faces (keeps the 69.53 geometry set)
ez = np.load(WORK / "field_evolved.npz")
from scipy.spatial import cKDTree
tree = cKDTree(ez["P"])
cen_c = cv[faces_c].mean(axis=1)
dist_cen, _ = tree.query(cen_c, workers=4)
PROX = float(sys.argv[sys.argv.index("--prox") + 1]) if "--prox" in sys.argv else 0.8
keep_f = dist_cen < PROX
faces_c = faces_c[keep_f]
print(f"prox<{PROX}: kept {len(faces_c)}/{len(cen_c)} faces")
if len(faces_c) > MAXT:
    a, b, c = cv[faces_c[:, 0]], cv[faces_c[:, 1]], cv[faces_c[:, 2]]
    area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
    faces_c = faces_c[np.argsort(-area)[:MAXT]]
    print(f"capped {len(faces_c)}")

# visibility-voted radiance per clustered vertex (meters, evidence frame)
acc = np.zeros_like(cv); wsum = np.zeros(len(cv))
depth_cache = {}
for cam in fit:
    name = cam["name"]
    dmap = np.load(WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")).astype(np.float32)
    C = np.array(cam["center"], float) * SCALE
    R = quat_R(cam["quaternion"])
    rel = cv - C
    pc = rel @ R.T
    z = pc[:, 2]
    ok = z > 0.3
    if not ok.any():
        continue
    u = pc[:, 0] / np.where(z == 0, 1e-9, z) * fx + cx
    v = pc[:, 1] / np.where(z == 0, 1e-9, z) * fy + cy
    ui = np.round(u).astype(int); vi = np.round(v).astype(int)
    inside = ok & (ui >= 0) & (ui < W) & (vi >= 0) & (vi < H)
    idx = np.where(inside)[0]
    if len(idx) == 0:
        continue
    dmeas = dmap[vi[idx], ui[idx]]
    vis = np.abs(z[idx] - dmeas) < TOL
    idx = idx[vis]
    if len(idx) == 0:
        continue
    view = rel[idx] / np.maximum(np.linalg.norm(rel[idx], axis=1, keepdims=True), 1e-9)
    facing = np.abs(np.einsum("ij,ij->i", vn[idx], -view))
    img = np.asarray(Image.open(WORK / "frames" / name).convert("RGB"), float)
    w = facing / (z[idx] ** 2)
    acc[idx] += img[vi[idx], ui[idx]] * w[:, None]
    wsum[idx] += w
colored = wsum > 0
rad = np.where(colored[:, None], acc / np.maximum(wsum, 1e-12)[:, None], ez["C"][tree.query(cv, workers=4)[1]])
print(f"visibility-colored verts {int(colored.sum())}/{len(cv)} ({colored.mean():.2f})")

# atlas: assign each vertex a cell by (azimuth, elevation) of its normal;
# class factor of that normal then divides the stored radiance.
az = np.arctan2(vn[:, 2], vn[:, 0]) / (2 * np.pi) + 0.5
el = np.arcsin(np.clip(vn[:, 1], -1, 1)) / np.pi + 0.5
ui = np.clip((az * 128).astype(int), 0, 127); vi = np.clip((el * 128).astype(int), 0, 127)
classf = np.where(vn[:, 1] > 0.5, 3.25, np.where(vn[:, 1] < -0.5, 1.60, 1.0))
stored = np.clip(rad / (5.0 * classf[:, None]), 0.0, 1.0)
page = np.zeros((128, 128, 4), np.float64)
cell_w = np.zeros((128, 128))
# accumulate stored radiance per cell (mean over member verts, weighted by face area share ~ count)
np.add.at(page, (vi, ui), np.hstack([stored, np.ones((len(cv), 1))]))
np.add.at(cell_w, (vi, ui), 1.0)
page = np.where(cell_w[..., None] > 0, page / np.maximum(cell_w, 1)[..., None], np.array([51, 51, 51, 255.0]))
page[..., 3] = 255.0
page8 = np.clip(page * 255.0, 0, 255).astype(np.uint8)
uv = np.stack([(ui + 0.5) / 128.0, (vi + 0.5) / 128.0], axis=1).astype(np.float32)

scene = M.bundle_scene(BUNDLE, Path("/tmp/opencode/mesh_section2_unpack"))
frame = M.Frame.of(scene)
ev_units = cv / SCALE
world = np.array([frame.to_world(p) for p in ev_units])
vblock = np.hstack([world, uv]).astype("<f4")
out = WORK / "mesh_section2.bin"
with open(out, "wb") as fh:
    fh.write(b"DMESH2")
    fh.write(struct.pack("<II", len(cv), len(faces_c)))
    fh.write(np.array([ev_units.min(axis=0), ev_units.max(axis=0)]).astype("<f4").tobytes())
    fh.write(page8.tobytes())
    vblock.tofile(fh)
    faces_c.astype("<u4").tofile(fh)
print(f"wrote {out}: verts {len(cv)} tris {len(faces_c)} {out.stat().st_size/1e6:.1f} MB")
