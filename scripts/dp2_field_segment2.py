#!/usr/bin/env python3
"""Segmentation v2 (brainstorming 2026-12-08 decision): coherence-boundary
regions on the EVOLVED field. Neighbour surfels join only when normals
agree and they are coplanar — region boundaries emerge where the field
itself breaks (edges between wall/post/ground), not from RANSAC tiling.
Per-region plane fits project to primitives (evidence units).

usage: dp2_field_segment2.py <workdir> [--voxel 0.1] [--min-points 300]
Reads <workdir>/fused_field.npz (normals source) + field_evolved.npz
(positions/colors). Writes primitives_segmented2.json.
"""
import json, sys
from pathlib import Path
import numpy as np
from collections import defaultdict

WORK = Path(sys.argv[1] if len(sys.argv) > 1 else "/mnt/storage/opencode/filmrun_sfm")
VOXEL = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.10
MIN_PTS = int(sys.argv[sys.argv.index("--min-points") + 1]) if "--min-points" in sys.argv else 300

ev = json.load(open(WORK / "evidence.json"))
SCALE = float(ev["gauge"]["scale_m_per_unit"])

fused = np.load(WORK / "fused_field.npz")
evolved = np.load(WORK / "field_evolved.npz")
PF, NF = fused["P"], fused["N"]
PE, CE = evolved["P"], evolved["C"]
print(f"fused {len(PF)} evolved {len(PE)} scale {SCALE}")

# voxel-mean fused normals on the evolved grid resolution
def voxelize(P, extra=None):
    keys = np.floor(P / VOXEL).astype(np.int64)
    uniq, idx, inv = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    cnt = np.bincount(inv).astype(np.float64)
    def mean_by(a):
        out = np.zeros((len(uniq), a.shape[1]))
        np.add.at(out, inv, a)
        return out / cnt[:, None]
    return uniq, mean_by(P), (mean_by(extra) if extra is not None else None), inv

uniq_f, PFv, NFv, _ = voxelize(PF, NF)
NFv = NFv / np.maximum(np.linalg.norm(NFv, axis=1, keepdims=True), 1e-12)
fused_normal = {tuple(k): NFv[i] for i, k in enumerate(uniq_f)}

uniq, P, C, _inv_e = voxelize(PE, CE)
# evolved normals by fused-grid lookup (nearest same-cell, else drop normal)
N = np.zeros_like(P)
have = np.zeros(len(P), bool)
for i, k in enumerate(uniq):
    n = fused_normal.get(tuple(k))
    if n is not None:
        N[i] = n; have[i] = True
N = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
print(f"voxels {len(P)} with inherited normals {int(have.sum())}")

# Seeded region extraction: RANSAC plane over the remaining field, then
# keep only its largest *connected* inlier component as one region
# (contiguity is the p-set boundary; coplanar-but-disjoint patches stay
# separate regions). Single-linkage union-find was measured to chain
# around corners into L-blobs (RMS rejects everything) — seeded planes
# with connectivity enforcement replace it.
key_to_i = {tuple(k): i for i, k in enumerate(uniq)}
OFFSETS = [(a, b, c) for a in (-1, 0, 1) for b in (-1, 0, 1) for c in (-1, 0, 1)
           if 0 < (a != 0) + (b != 0) + (c != 0) <= 2]
rng = np.random.default_rng(11)
remaining = np.arange(len(P))
prims = []
TOL = 0.03
for _round in range(48):
    if len(remaining) < MIN_PTS:
        break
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
        inl = np.abs(P[remaining] @ n - d) < TOL
        cnt = int(inl.sum())
        if best is None or cnt > best[0]:
            best = (cnt, inl)
    if best is None or best[0] < MIN_PTS:
        break
    inl_global = remaining[best[1]]
    # largest connected component among inliers (grid adjacency)
    inl_set = {int(i): tuple(uniq[i]) for i in inl_global}
    by_key = {tuple(uniq[i]): int(i) for i in inl_global}
    seen = set()
    largest = []
    for start in inl_global:
        start = int(start)
        if start in seen:
            continue
        stack = [start]; comp = []
        seen.add(start)
        while stack:
            cur = stack.pop()
            comp.append(cur)
            ck = tuple(uniq[cur])
            for off in OFFSETS:
                nb = by_key.get((ck[0] + off[0], ck[1] + off[1], ck[2] + off[2]))
                if nb is not None and nb not in seen:
                    seen.add(nb); stack.append(nb)
        if len(comp) > len(largest):
            largest = comp
    if len(largest) < MIN_PTS:
        # remove the full inlier set to guarantee progress, emit nothing
        keep_mask = np.ones(len(P), bool); keep_mask[inl_global] = False
        remaining = remaining[keep_mask[remaining]]
        continue
    pts = P[largest]
    cen = pts.mean(axis=0)
    _, _, vt = np.linalg.svd(pts - cen, full_matrices=False)
    n = vt[-1]
    d = float(n @ cen)
    resid = np.abs((pts @ n) - d)
    rms = float(np.sqrt((resid**2).mean()))
    if rms <= 0.05:
        prims.append({
            "kind": "plane",
            "normal": [float(v) for v in n],
            "offset": -d / SCALE,
            "support": int(len(largest)),
            "residual": rms / SCALE,
            "covariance": None,
            "provenance": "inferred",
        })
    keep_mask = np.ones(len(P), bool); keep_mask[largest] = False
    remaining = remaining[keep_mask[remaining]]
    print(f"region support {len(largest)} rms {rms:.4f} remaining {len(remaining)}")
prims.sort(key=lambda p: -p["support"])
out = WORK / "primitives_segmented2.json"
json.dump(prims, open(out, "w"), indent=1)
print(f"planes kept: {len(prims)} -> {out}")
for p in prims[:10]:
    print(f"  n {[round(v,2) for v in p['normal']]} d {p['offset']:.2f} support {p['support']} resid {p['residual']:.3f}")
