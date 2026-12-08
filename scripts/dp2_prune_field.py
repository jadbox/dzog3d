#!/usr/bin/env python3
"""Prune surfels never front-most in any fit view (occluded floaters).

Bank-aware cleanup: surfels inside banks / behind surfaces never win
a pixel; they only add murk (density) and spikes (TSDF prox filter).
Keeps the field's observed support only.

usage: dp2_prune_field.py <workdir> [--scale M] [--min-hits 1]
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1])
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else 0.8030
MINH = int(sys.argv[sys.argv.index("--min-hits") + 1]) if "--min-hits" in sys.argv else 1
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
P, C = z["P"].astype(np.float64), z["C"].astype(np.float64)
hits = np.zeros(len(P), np.int32)
for cam in fit:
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
    hits[idx[order[first]]] += 1
keep = hits >= MINH
print(f"prune: kept {int(keep.sum())}/{len(P)} surfels (hits>={MINH}); dropped {int((~keep).sum())}")
np.savez(WORK / "field_state_pruned.npz", P=P[keep], C=C[keep])
print("saved field_state_pruned.npz")
