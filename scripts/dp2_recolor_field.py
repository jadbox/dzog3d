#!/usr/bin/env python3
"""Recolor surfels from the depth-consistentest fit view (no EMA wash).

For each surfel, among fit views where it is front-most, assign the GT
pixel color from the view with smallest |observed_depth - proj_depth|.
Sharp single-view colors instead of multi-view averaged (washed) ones.

usage: dp2_recolor_field.py <workdir> [--scale M]
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1])
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else 0.7360
ev = json.load(open(WORK / "evidence.json"))
K = ev["intrinsics"]; fx, fy, cx, cy = K["fx"], K["fy"], K["cx"], K["cy"]
W, H = int(K["width"]), int(K["height"])
fit = [c for c in ev["cameras"] if c["split"] == "fit"]

def quat_R(q):
    w, x, y, z = [float(v) for v in q]
    return np.array([[1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
                     [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
                     [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)]])

z = np.load(WORK / "field_state.npz")
P = z["P"].astype(np.float64)
C = z["C"].astype(np.float64).copy()
best = np.full(len(P), np.inf)
for cam in fit:
    dmap = np.load(WORK / "dp2_depth" / (cam["name"].rsplit(".", 1)[0] + ".npy")).astype(np.float32)
    Ctr = np.array(cam["center"], float) * SCALE
    R = quat_R(cam["quaternion"])
    pc = (R @ (P - Ctr).T).T
    ok = pc[:, 2] > 0.2
    idx = np.where(ok)[0]
    p2 = pc[ok]
    u = (p2[:, 0] / p2[:, 2] * fx + cx).round().astype(int)
    v = (p2[:, 1] / p2[:, 2] * fy + cy).round().astype(int)
    inside = (u >= 0) & (u < W) & (v >= 0) & (v < H)
    idx, u, v, p2 = idx[inside], u[inside], v[inside], p2[inside]
    key = v.astype(np.int64) * W + u
    order = np.argsort(p2[:, 2])
    key_s = key[order]
    first = np.ones(len(order), bool); first[1:] = key_s[1:] != key_s[:-1]
    sel = order[first]
    idx, u, v, p2 = idx[sel], u[sel], v[sel], p2[sel]
    obs = dmap[v, u]
    good = np.isfinite(obs) & (obs > 0.2) & (obs < 80)
    idx, u, v = idx[good], u[good], v[good]
    resid = np.abs(obs[good] - p2[good, 2])
    gt = np.asarray(Image.open(WORK / "frames" / cam["name"]).convert("RGB"), float)
    better = resid < best[idx]
    C[idx[better]] = gt[v[better], u[better]]
    best[idx[better]] = resid[better]
np.savez(WORK / "field_state_recolor.npz", P=P, C=C)
print(f"recolored: {int((best<np.inf).sum())}/{len(P)} surfels from depth-consistent views")
