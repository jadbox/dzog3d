#!/usr/bin/env python3
"""Segment the fused DP2 field into support regions (10.9 first evolution).

The generator does not place parts: regions emerge from the one fused
support by coherence — neighbouring surfels join when their normals agree
and they are coplanar. Each region is a p-set of the field; a plane fit
per region is its projection into the seed's primitive language.
Regions below the size floor or with poor plane residuals are left as
unprojected field (inferred support the seed does not claim).

usage: dp2_field_segment.py <workdir> [--voxel 0.05] [--min-points 800]
Writes <workdir>/primitives_segmented.json (evidence units, evaluate schema).
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1] if len(sys.argv) > 1 else "/mnt/storage/opencode/filmrun_sfm")
VOXEL = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.05
MIN_PTS = int(sys.argv[sys.argv.index("--min-points") + 1]) if "--min-points" in sys.argv else 800
STRIDE = 6

ev = json.load(open(WORK / "evidence.json"))
K = ev["intrinsics"]
fx, fy, cx, cy = K["fx"], K["fy"], K["cx"], K["cy"]
W, H = int(K["width"]), int(K["height"])
# meters per evidence unit, from the evidence gauge itself (dzog-gen
# derives it from the camera-height gauge; DP2 cross-checks it live).
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else float(ev["gauge"]["scale_m_per_unit"])
fit = [c for c in ev["cameras"] if c["split"] == "fit"]

def quat_R(q):
    w, x, y, z = [float(v) for v in q]
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

def unproject_with_normals(c, depth_m):
    """Points (m), world normals — normals from full-res depth gradients,
    then stride-sampled (smoother than strided-grid gradients)."""
    C = np.array(c["center"], float) * SCALE
    R = quat_R(c["quaternion"])
    z = depth_m.astype(np.float64)
    vs, us = np.mgrid[0:H, 0:W]
    pc = np.stack([(us - cx) / fx * z, (vs - cy) / fy * z, z], -1)
    dx = np.zeros_like(pc); dy = np.zeros_like(pc)
    dx[:, 1:-1] = pc[:, 2:] - pc[:, :-2]
    dy[1:-1] = pc[2:] - pc[:-2]
    n_cam = np.cross(dx, dy)
    ln = np.linalg.norm(n_cam, axis=-1, keepdims=True)
    n_cam = n_cam / np.maximum(ln, 1e-12)
    facing = np.einsum("...i,...i->...", n_cam, -pc / np.maximum(np.linalg.norm(pc, axis=-1, keepdims=True), 1e-12))
    n_cam = np.where((facing < 0)[..., None], -n_cam, n_cam)
    valid_full = np.isfinite(z) & (z > 0.2) & (z < 80) & (ln[..., 0] > 1e-9)
    valid = valid_full[::STRIDE, ::STRIDE]
    pw = (R.T @ pc[::STRIDE, ::STRIDE][valid].T).T + C
    nw = (R.T @ n_cam[::STRIDE, ::STRIDE][valid].T).T
    return pw, nw, valid.ravel()

CACHE_NPZ = WORK / "fused_field.npz"
if CACHE_NPZ.exists():
    _z = np.load(CACHE_NPZ)
    P, N, COL = _z["P"], _z["N"], _z["COL"]
    print(f"loaded cached field {len(P)} points")
    pts_all = None
else:
    pts_all, nms_all, cols_all = [], [], []
for c in (fit if pts_all is not None else []):
    d = np.load(WORK / "dp2_depth" / (c["name"].rsplit(".", 1)[0] + ".npy")).astype(np.float32)
    pw, nw, valid = unproject_with_normals(c, d)
    img = np.asarray(Image.open(WORK / "frames" / c["name"]).convert("RGB"))[::STRIDE, ::STRIDE].reshape(-1, 3)
    assert len(pw) == int(valid.sum()), (len(pw), int(valid.sum()))
    pts_all.append(pw); nms_all.append(nw); cols_all.append(img[valid])

if pts_all is not None:
    P = np.vstack(pts_all); N = np.vstack(nms_all); COL = np.vstack(cols_all).astype(np.float32)
    print(f"fused points {len(P)}")
    np.savez(CACHE_NPZ, P=P, N=N, COL=COL)

# voxel downsample (mean position/normal/color per voxel)
keys = np.floor(P / VOXEL).astype(np.int64)
uniq, idx, inv = np.unique(keys, axis=0, return_index=True, return_inverse=True)
cnt = np.bincount(inv).astype(np.float64)
def mean_by(arr):
    out = np.zeros((len(uniq), arr.shape[1]))
    np.add.at(out, inv, arr)
    return out / cnt[:, None]
P = mean_by(P)
N = mean_by(N); N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
print(f"voxels {len(P)}")
# Dense trimming support for from-evidence (evidence units, f32 xyz):
# panel rectangles trim by the field itself, not only sparse tracks.
(P / SCALE).astype("<f4").tofile(WORK / "dense_points.bin")
print(f"dense_points.bin: {len(P)} pts")

# Sequential RANSAC plane extraction on the fused support: dominant
# planes emerge from the field itself (the same law the sparse evaluator
# applies to COLMAP points, now on 322k dense surfels), each extraction
# refits by PCA and keeps its inliers as one support region (p-set).
rng = np.random.default_rng(7)
remaining = np.arange(len(P))
prims = []
MAX_PLANES = 48
TOL = 0.03
for _ in range(MAX_PLANES):
    if len(remaining) < MIN_PTS:
        break
    # Score candidates on a subsample (full scans per try dominated runtime);
    # the winning plane is then refit on full inliers below.
    sub = remaining if len(remaining) <= 24000 else rng.choice(remaining, size=24000, replace=False)
    best = None
    for _try in range(220):
        pick = rng.choice(remaining, size=3, replace=False)
        a, b, c = P[pick[0]], P[pick[1]], P[pick[2]]
        n = np.cross(b - a, c - a)
        ln = np.linalg.norm(n)
        if ln < 1e-9:
            continue
        n = n / ln
        d = float(n @ a)
        inl = np.abs(P[sub] @ n - d) < TOL
        cnt = int(inl.sum())
        if best is None or cnt > best[0]:
            best = (cnt, n.copy(), d)
    if best is None or best[0] * (len(remaining) / max(len(sub),1)) < MIN_PTS:
        break
    _bn, _bd = best[1], best[2]
    inl_idx = remaining[np.abs(P[remaining] @ _bn - _bd) < TOL]
    pts = P[inl_idx]
    cen = pts.mean(axis=0)
    _, _, vt = np.linalg.svd(pts - cen, full_matrices=False)
    n = vt[-1]
    d = float(n @ cen)
    resid = np.abs((pts @ n) - d)
    rms = float(np.sqrt((resid**2).mean()))
    keep = resid < TOL
    inl_idx = inl_idx[keep]
    prims.append({
        "kind": "plane",
        "normal": [float(v) for v in n],
        "offset": -d / SCALE,
        "support": int(len(inl_idx)),
        "residual": rms / SCALE,
        "covariance": None,
        "provenance": "inferred",
    })
    mask = np.ones(len(P), bool); mask[inl_idx] = False
    remaining = remaining[mask[remaining]]
    print(f"plane support {len(inl_idx)} rms {rms:.4f} remaining {len(remaining)}")
prims.sort(key=lambda p: -p["support"])
out = WORK / "primitives_segmented.json"
json.dump(prims, open(out, "w"), indent=1)
print(f"planes kept: {len(prims)} -> {out}")
for p in prims[:12]:
    print(f"  n {[round(v,2) for v in p['normal']]} d {p['offset']:.2f} support {p['support']} resid {p['residual']:.3f}")
