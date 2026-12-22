#!/usr/bin/env python3
"""Fast field-evolve rounds on cached state (10.9 Phase B iteration).

State: <workdir>/field_state.npz {P, C} — initialized from
field_evolved.npz on first run (or fused_field.npz), then updated
in place per round: depth-consistency votes from fit views (exact
ray vectors, front-most only) + kNN Laplacian smoothing, both
form-scale-free. Holdout splat score printed per round (proxy);
renderer gate remains the arbiter (dp2_field_solve).

usage: dp2_field_iterate_fast.py <workdir> --rounds N --scale M [--smooth 0.25]
"""
import json, sys, time
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1])
ROUNDS = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 1
ROUND_OFFSET = int(sys.argv[sys.argv.index("--round-offset") + 1]) if "--round-offset" in sys.argv else 0
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else 0.7360
SMOOTH = float(sys.argv[sys.argv.index("--smooth") + 1]) if "--smooth" in sys.argv else 0.25
STATE = WORK / "field_state.npz"

ev = json.load(open(WORK / "evidence.json"))
K = ev["intrinsics"]
fx, fy, cx, cy = K["fx"], K["fy"], K["cx"], K["cy"]
W, H = int(K["width"]), int(K["height"])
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

if STATE.exists():
    z = np.load(STATE); P, C = z["P"].astype(np.float64), z["C"].astype(np.float64)
    print(f"state loaded {len(P)} surfels")
else:
    src = WORK / "field_evolved.npz"
    if not src.exists():
        src = WORK / "fused_field.npz"
    z = np.load(src); P, C = z["P"].astype(np.float64), z["C"].astype(np.float64)
    print(f"state init from {src.name}: {len(P)} surfels")

def project(cam, P):
    Ctr = np.array(cam["center"], float) * SCALE
    R = quat_R(cam["quaternion"])
    return (R @ (P - Ctr).T).T, Ctr, R

def render(cam, P, C, splat=2):
    pc, _, _ = project(cam, P)
    ok = pc[:, 2] > 0.2
    pc2, col = pc[ok], C[ok]
    u = (pc2[:, 0] / pc2[:, 2] * fx + cx).round().astype(int)
    v = (pc2[:, 1] / pc2[:, 2] * fy + cy).round().astype(int)
    inside = (u >= 0) & (u < W) & (v >= 0) & (v < H)
    u, v, pc2, col = u[inside], v[inside], pc2[inside], col[inside]
    order = np.argsort(-pc2[:, 2]); u, v, col = u[order], v[order], col[order]
    img = np.zeros((H, W, 3), np.float32); covered = np.zeros((H, W), bool)
    for dy in range(-splat, splat + 1):
        for dx in range(-splat, splat + 1):
            uu, vv = u + dx, v + dy
            m = (uu >= 0) & (uu < W) & (vv >= 0) & (vv < H)
            img[vv[m], uu[m]] = col[m]; covered[vv[m], uu[m]] = True
    return img, covered

def holdout_score(P, C):
    maes, covs = [], []
    for cam in hold:
        img, cov = render(cam, P, C)
        gt = np.asarray(Image.open(WORK / "frames" / cam["name"]).convert("RGB"), float)
        if cov.sum() < 100: continue
        maes.append(np.abs(img[cov] - gt[cov]).mean()); covs.append(cov.mean())
    return float(np.mean(maes)), float(np.mean(covs))

from scipy.spatial import cKDTree
mae, cov = holdout_score(P, C)
print(f"round 0: holdout MAE {mae:.2f} cov {cov:.3f}")
for rnd in range(1, ROUNDS + 1):
    t0 = time.time()
    vec = np.zeros_like(P); wsum = np.zeros(len(P))
    for cam in fit:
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
        key = v.astype(np.int64) * W + u
        order = np.argsort(p2[:, 2]); key_s = key[order]
        first = np.ones(len(order), bool); first[1:] = key_s[1:] != key_s[:-1]
        sel = order[first]
        idx_ok, u, v, p2, obs_d = idx_ok[sel], u[sel], v[sel], p2[sel], obs_d[sel]
        delta = np.clip(obs_d - p2[:, 2], -0.3, 0.3)
        ray = p2 / np.maximum(np.linalg.norm(p2, axis=1, keepdims=True), 1e-9)
        ray_w = (R.T @ ray.T).T
        np.add.at(vec, idx_ok, ray_w * delta[:, None])
        np.add.at(wsum, idx_ok, 1.0)
        gt = np.asarray(Image.open(WORK / "frames" / cam["name"]).convert("RGB"), float)
        C[idx_ok] = 0.7 * C[idx_ok] + 0.3 * gt[v, u]
    seen = wsum > 0
    step_sz = 0.7 * 0.65 ** (ROUND_OFFSET + rnd - 1)
    P[seen] += (vec[seen] / wsum[seen][:, None]) * step_sz
    if SMOOTH > 0:
        _, nn = cKDTree(P).query(P, k=9, workers=4)
        P += (P[nn[:, 1:]].mean(axis=1) - P) * SMOOTH
    mae, cov = holdout_score(P, C)
    print(f"round {rnd}: MAE {mae:.2f} cov {cov:.3f} ({time.time()-t0:.1f}s)", flush=True)
    np.savez(STATE, P=P, C=C)
print("saved", STATE)
