#!/usr/bin/env python3
"""Iterative field evolution (10.9): refine one surfel field by whole-field
updates against fit-view observations, scored only on holdout projections.

State: surfels (position, color) on the single support — no placed parts.
Energy per round: multi-view consistency (surfel depth vs the measured
DP2 depth along each fit ray, median vote) + photometric color running
mean. Every round is a valid field (anytime property): the holdout score
is reported after each round and is the only selection signal — the loop
cannot see holdout views (observer projections are exits, not inputs).

usage: dp2_field_iterate.py <workdir> [--rounds 8] [--voxel 0.1]
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1] if len(sys.argv) > 1 else "/mnt/storage/opencode/filmrun_sfm")
ROUNDS = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 8
VOXEL = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.10

ev = json.load(open(WORK / "evidence.json"))
K = ev["intrinsics"]
fx, fy, cx, cy = K["fx"], K["fy"], K["cx"], K["cy"]
W, H = int(K["width"]), int(K["height"])
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else 0.7360
fit = [c for c in ev["cameras"] if c["split"] == "fit"]
hold = [c for c in ev["cameras"] if c["split"] == "holdout"]

def quat_R(q):
    w, x, y, z = [float(v) for v in q]
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

def load_depth(name):
    return np.load(WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")).astype(np.float32)

# initial field: cached fused cloud, voxel-merged
z = np.load(WORK / "fused_field.npz")
P0, C0 = z["P"], z["COL"]
keys = np.floor(P0 / VOXEL).astype(np.int64)
uniq, idx, inv = np.unique(keys, axis=0, return_index=True, return_inverse=True)
cnt = np.bincount(inv).astype(np.float64)
P = np.zeros((len(uniq), 3)); np.add.at(P, inv, P0); P /= cnt[:, None]
C = np.zeros((len(uniq), 3)); np.add.at(C, inv, C0); C /= cnt[:, None]
print(f"field: {len(P)} surfels")

def project(cam, P):
    Ctr = np.array(cam["center"], float) * SCALE
    R = quat_R(cam["quaternion"])
    pc = (R @ (P - Ctr).T).T
    return pc, Ctr, R

def render(cam, P, C, splat=2):
    pc, _, _ = project(cam, P)
    ok = pc[:, 2] > 0.2
    pc2, col = pc[ok], C[ok]
    u = (pc2[:, 0] / pc2[:, 2] * fx + cx).round().astype(int)
    v = (pc2[:, 1] / pc2[:, 2] * fy + cy).round().astype(int)
    inside = (u >= 0) & (u < W) & (v >= 0) & (v < H)
    u, v, pc2, col = u[inside], v[inside], pc2[inside], col[inside]
    order = np.argsort(-pc2[:, 2])
    u, v, col = u[order], v[order], col[order]
    img = np.zeros((H, W, 3), np.float32)
    covered = np.zeros((H, W), bool)
    for dy in range(-splat, splat + 1):
        for dx in range(-splat, splat + 1):
            uu, vv = u + dx, v + dy
            m = (uu >= 0) & (uu < W) & (vv >= 0) & (vv < H)
            img[vv[m], uu[m]] = col[m]
            covered[vv[m], uu[m]] = True
    return img, covered

def holdout_score(P, C):
    maes, covs = [], []
    for cam in hold:
        img, cov = render(cam, P, C)
        gt = np.asarray(Image.open(WORK / "frames" / cam["name"]).convert("RGB"), float)
        if cov.sum() < 100:
            continue
        maes.append(np.abs(img[cov] - gt[cov]).mean())
        covs.append(cov.mean())
    return float(np.mean(maes)), float(np.mean(covs))

print(f"round 0 (init): holdout MAE {holdout_score(P, C)[0]:.2f} cov {holdout_score(P, C)[1]:.3f}")

rng = np.random.default_rng(3)
for rnd in range(1, ROUNDS + 1):
    # Whole-field update as one projected-gradient step on the depth
    # consistency energy: each fit view votes along its exact ray
    # direction; only the front-most surfel per pixel votes (occluded
    # surfels are not this view's surface). Vector votes accumulate the
    # least-squares intersection direction per surfel — a consistent
    # descent, unlike the earlier radial approximation (oscillated).
    vec_vote = np.zeros_like(P); wsum = np.zeros(len(P))
    views = fit  # full set every round: rotating subsets made color/position chase their tails
    for cam in views:
        dmap = load_depth(cam["name"])
        pc, Ctr, R = project(cam, P)
        ok = pc[:, 2] > 0.2
        idx_ok = np.where(ok)[0]
        p2 = pc[ok]
        u = (p2[:, 0] / p2[:, 2] * fx + cx).round().astype(int)
        v = (p2[:, 1] / p2[:, 2] * fy + cy).round().astype(int)
        inside = (u >= 0) & (u < W) & (v >= 0) & (v < H)
        idx_ok, u, v, p2 = idx_ok[inside], u[inside], v[inside], p2[inside]
        obs_d = dmap[v, u]
        good = np.isfinite(obs_d) & (obs_d > 0.2) & (obs_d < 80)
        idx_ok, u, v, p2, obs_d = idx_ok[good], u[good], v[good], p2[good], obs_d[good]
        # front-most surfel per pixel wins this view's vote
        key = v.astype(np.int64) * W + u
        order = np.argsort(p2[:, 2])
        key_s = key[order]
        first = np.ones(len(order), bool)
        first[1:] = key_s[1:] != key_s[:-1]
        sel = order[first]
        idx_ok, u, v, p2, obs_d = idx_ok[sel], u[sel], v[sel], p2[sel], obs_d[sel]
        delta = np.clip(obs_d - p2[:, 2], -0.3, 0.3)
        ray_cam = p2 / np.maximum(np.linalg.norm(p2, axis=1, keepdims=True), 1e-9)
        ray_world = (R.T @ ray_cam.T).T
        np.add.at(vec_vote, idx_ok, ray_world * delta[:, None])
        np.add.at(wsum, idx_ok, 1.0)
        gt = np.asarray(Image.open(WORK / "frames" / cam["name"]).convert("RGB"), float)
        C[idx_ok] = 0.7 * C[idx_ok] + 0.3 * gt[v, u]
    seen = wsum > 0
    step = np.zeros_like(P)
    step[seen] = vec_vote[seen] / wsum[seen][:, None]
    P[seen] += step[seen] * (0.7 * 0.65 ** (rnd - 1))
    # Laplacian regularization (NeDO-style smoothness energy): pull each
    # surfel toward the centroid of its k nearest neighbours (KDTree).
    # Inside the loop, so the field itself becomes smooth — post-hoc
    # TSDF smoothing measured worse (8.89).
    SMOOTH = float(sys.argv[sys.argv.index("--smooth") + 1]) if "--smooth" in sys.argv else 0.0
    if SMOOTH > 0:
        from scipy.spatial import cKDTree
        _d, _idx = cKDTree(P).query(P, k=9, workers=4)
        target = P[_idx[:, 1:]].mean(axis=1)
        P += (target - P) * SMOOTH
    mae, cov = holdout_score(P, C)
    print(f"round {rnd}: holdout MAE {mae:.2f} cov {cov:.3f} (moved {int(seen.sum())} surfels, mean|step| {np.linalg.norm(step[seen], axis=1).mean():.4f} m)")

np.savez(WORK / "field_evolved.npz", P=P, C=C)
print("saved", WORK / "field_evolved.npz")
