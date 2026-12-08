#!/usr/bin/env python3
"""TSDF fusion of DP2 depth (organic surface extraction, 10.9 next step).

The fused surfel field becomes a signed-distance field on one support
grid (truncated ray integration from fit views), iso-surfaced by
marching cubes. Scored like the surfel field: splat-sampled mesh points
rendered into holdout cameras, MAE + coverage. Control: the evolved
surfel field (dp2_field_iterate round-8 state) under the same renderer.

usage: dp2_tsdf_probe.py <workdir> [--voxel 0.08] [--trunc 0.15]
Workdir must contain evidence.json (uprighted, gauged), frames/,
dp2_depth/ (from dp2_depth_all.py), field_evolved.npz (control).
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1] if len(sys.argv) > 1 else "/mnt/storage/opencode/filmrun_sfm")
VOX = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.08
TRUNC = float(sys.argv[sys.argv.index("--trunc") + 1]) if "--trunc" in sys.argv else 0.15
STRIDE = 4

ev = json.load(open(WORK / "evidence.json"))
K = ev["intrinsics"]
fx, fy, cx, cy = K["fx"], K["fy"], K["cx"], K["cy"]
W, H = int(K["width"]), int(K["height"])
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else float(ev["gauge"]["scale_m_per_unit"])
fit = [c for c in ev["cameras"] if c["split"] == "fit"]
hold = [c for c in ev["cameras"] if c["split"] == "holdout"]
print(f"gauge {SCALE} m/unit, fit {len(fit)} hold {len(hold)}")

def quat_R(q):
    w, x, y, z = [float(v) for v in q]
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

def load_depth(name):
    return np.load(WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")).astype(np.float32)

# bounds from evolved field percentiles (meters)
_state = WORK / "field_state.npz"
ez = np.load(_state) if (_state.exists() and "--from-state" in sys.argv) else np.load(WORK / "field_evolved.npz")
FROM_FIELD_EARLY = "--from-field" in sys.argv
PE = ez["P"]
lo = np.percentile(PE, 0.5, axis=0) - 0.5
hi = np.percentile(PE, 99.5, axis=0) + 0.5
dims = np.ceil((hi - lo) / VOX).astype(int)
print("grid", dims, "from", lo.round(2), "to", hi.round(2))
tsdf = np.zeros(dims, np.float32)
weight = np.zeros(dims, np.float32)

vs, us = np.mgrid[0:H:STRIDE, 0:W:STRIDE]
for c in ([] if FROM_FIELD_EARLY else fit):
    dmap = load_depth(c["name"])
    z = dmap[::STRIDE, ::STRIDE].astype(np.float64)
    valid = np.isfinite(z) & (z > 0.2) & (z < 80)
    if not valid.any():
        continue
    C = np.array(c["center"], float) * SCALE
    R = quat_R(c["quaternion"])
    # rays in world space (unit)
    dirs = np.stack([(us - cx) / fx, (vs - cy) / fy, np.ones_like(us, float)], -1)
    dirs = dirs / np.linalg.norm(dirs, axis=-1, keepdims=True)
    dirs_w = (R.T @ dirs.reshape(-1, 3).T).T
    # sample distances along each ray: from max(0.2, d-TRUNC) to d+TRUNC
    ts = np.linspace(-1.0, 1.0, 9)  # fractional offsets around surface
    du, dv = dmap.shape[1]//1, dmap.shape[0]
    flat_valid = valid.ravel()
    origins = np.broadcast_to(C, (len(dirs_w), 3))
    for t_frac in ts:
        dists = z.ravel() + t_frac * TRUNC
        pts = origins + dirs_w * dists[:, None]
        sdf = np.clip(dists - z.ravel(), -TRUNC, TRUNC) * -1.0  # + outside, - inside: surface at 0 ahead is -frac*TRUNC... sign: ahead of surface (dist>d) outside +
        sdf = np.clip(dists - z.ravel(), -TRUNC, TRUNC)
        idx = np.floor((pts - lo) / VOX).astype(int)
        inside = np.all(idx >= 0, axis=1) & np.all(idx < dims, axis=1) & flat_valid
        if not inside.any():
            continue
        ii = idx[inside]
        flat = (ii[:, 0] * dims[1] + ii[:, 1]) * dims[2] + ii[:, 2]
        w = 1.0
        np.add.at(tsdf.ravel(), flat, sdf[inside] * w)
        np.add.at(weight.ravel(), flat, w)
    print("fused", c["name"], flush=True)
seen = weight > 0
tsdf[seen] /= weight[seen]
# Unobserved voxels must sit OUTSIDE (+TRUNC), not at 0: 0 is the iso
# level, so the old init skinned every void (shard shells in renders;
# measured 2026-12-08). Field-native mode overwrites tsdf below.
tsdf[~seen] = TRUNC
FROM_FIELD = "--from-field" in sys.argv
if FROM_FIELD:
    # Field-native extraction: the evolved surfels ARE the support.
    # Splat them to occupancy, smooth, iso-surface at a low level —
    # the surface the evolution converged to, not a re-integration
    # of raw depth (which re-noises it, measured 8.89/8.90).
    from scipy.ndimage import gaussian_filter
    occ = np.zeros(dims, np.float32)
    fidx = np.floor((ez["P"] - lo) / VOX).astype(int)
    fin = np.all(fidx >= 0, axis=1) & np.all(fidx < dims, axis=1)
    fi = fidx[fin]
    np.add.at(occ, (fi[:, 0], fi[:, 1], fi[:, 2]), 1.0)
    sigma = float(sys.argv[sys.argv.index("--fsigma") + 1]) if "--fsigma" in sys.argv else 1.0
    tsdf = gaussian_filter(occ, sigma)
    LEVEL = float(sys.argv[sys.argv.index("--level") + 1]) if "--level" in sys.argv else 0.35
    print(f"from-field: occ max {occ.max():.0f}, smoothed max {tsdf.max():.2f}, level {LEVEL}")
    seen = tsdf > LEVEL
SMOOTH = float(sys.argv[sys.argv.index("--smooth") + 1]) if "--smooth" in sys.argv else 0.0
if SMOOTH > 0:
    # Normalized convolution: smooth the signed field over observed
    # support only (unobserved voxels stay 0, they are not surface).
    from scipy.ndimage import gaussian_filter
    w = (weight > 0).astype(np.float32)
    num = gaussian_filter(tsdf * w, SMOOTH)
    den = gaussian_filter(w, SMOOTH)
    tsdf = np.where(den > 1e-3, num / np.maximum(den, 1e-9), 0.0).astype(np.float32)
    print(f"smoothed sigma {SMOOTH} voxels")
print(f"observed voxels {int(seen.sum())}/{tsdf.size}")

from skimage.measure import marching_cubes
_mc_level = LEVEL if FROM_FIELD else 0.0
verts, faces, normals, _ = marching_cubes(tsdf, level=_mc_level, spacing=(VOX, VOX, VOX))
verts = verts + lo
print(f"mesh: {len(verts)} verts {len(faces)} faces")
np.savez(WORK / "tsdf_mesh.npz", verts=verts, faces=faces)

# sample points uniformly on faces for splat scoring
def sample_mesh(verts, faces, n_target=400_000):
    a, b, c = verts[faces[:, 0]], verts[faces[:, 1]], verts[faces[:, 2]]
    area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
    probs = area / area.sum()
    pick = np.random.default_rng(5).choice(len(faces), size=n_target, p=probs)
    r1 = np.sqrt(np.random.default_rng(6).random(n_target))[:, None]
    r2 = np.random.default_rng(7).random(n_target)[:, None]
    pts = a[pick] * (1 - r1) + b[pick] * (r1 * (1 - r2)) + c[pick] * (r1 * r2)
    return pts

MP = sample_mesh(verts, faces)
# colors: nearest evolved surfel color per mesh point via voxel lookup
def colors_for(P):
    # Nearest evolved surfel color (the voxel-table lookup greys
    # unmatched regions and confounded earlier mesh scorings).
    from scipy.spatial import cKDTree
    _, nn = cKDTree(ez["P"]).query(P, workers=4)
    return ez["C"][nn]

MC = colors_for(MP)

def render(points, colors, cam, splat=2):
    C = np.array(cam["center"], float) * SCALE
    R = quat_R(cam["quaternion"])
    pc = (R @ (points - C).T).T
    ok = pc[:, 2] > 0.2
    pc2, col = pc[ok], colors[ok]
    u = (pc2[:, 0] / pc2[:, 2] * fx + cx).round().astype(int)
    v = (pc2[:, 1] / pc2[:, 2] * fy + cy).round().astype(int)
    inside = (u >= 0) & (u < W) & (v >= 0) & (v < H)
    u, v, pc2, col = u[inside], v[inside], pc2[inside], col[inside]
    order = np.argsort(-pc2[:, 2])
    u, v, col = u[order], v[order], col[order]
    img = np.zeros((H, W, 3), np.float32); covered = np.zeros((H, W), bool)
    for dy in range(-splat, splat + 1):
        for dx in range(-splat, splat + 1):
            uu, vv = u + dx, v + dy
            m = (uu >= 0) & (uu < W) & (vv >= 0) & (vv < H)
            img[vv[m], uu[m]] = col[m]; covered[vv[m], uu[m]] = True
    return img, covered

def score(P, C, label):
    maes, covs = [], []
    for cam in hold:
        img, cov = render(P, C, cam)
        gt = np.asarray(Image.open(WORK / "frames" / cam["name"]).convert("RGB"), float)
        if cov.sum() < 100: continue
        maes.append(np.abs(img[cov] - gt[cov]).mean()); covs.append(cov.mean())
    print(f"{label}: MAE {np.mean(maes):.2f} cov {np.mean(covs):.3f}")
    return float(np.mean(maes)), float(np.mean(covs))

score(MP, MC, "TSDF-MESH")
score(ez["P"], ez["C"], "EVOLVED-SURFEL")
cam = hold[len(hold)//2]
img, _ = render(MP, MC, cam)
Image.fromarray(img.clip(0,255).astype(np.uint8)).save("/tmp/opencode/tsdf_holdout_render.png")
Image.open(WORK / "frames" / cam["name"]).convert("RGB").save("/tmp/opencode/tsdf_holdout_gt.png")
print("saved holdout pair, cam", cam["name"])
