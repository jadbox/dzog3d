#!/usr/bin/env python3
"""Greedy surface boxes from the evolved field (10.9 track 1 extraction).

Occupancy from evolved surfels -> exposed faces -> greedy rectangle
merging per axis direction -> one plane primitive per merged rectangle
(evidence units, evaluator offset convention n.p + offset = 0).
Curved/organic surface is approximated by many small axis slabs —
the panel machinery (from-evidence) then trims and textures them.

usage: dp2_greedy_boxes.py <workdir> [--voxel 0.12] [--max-planes 480]
Reads <workdir>/field_evolved.npz + evidence.json gauge.
Writes <workdir>/primitives_greedy.json.
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1] if len(sys.argv) > 1 else "/mnt/storage/opencode/filmrun_sfm")
VOX = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.12
MAXP = int(sys.argv[sys.argv.index("--max-planes") + 1]) if "--max-planes" in sys.argv else 480

ev = json.load(open(WORK / "evidence.json"))
SCALE = float(ev["gauge"]["scale_m_per_unit"])
ez = np.load(WORK / "field_evolved.npz")
P = ez["P"]
lo = np.percentile(P, 0.2, axis=0) - 0.3
hi = np.percentile(P, 99.8, axis=0) + 0.3
dims = np.ceil((hi - lo) / VOX).astype(int)
print("grid", dims, "from", lo.round(2), "to", hi.round(2), "gauge", SCALE)
idx = np.floor((P - lo) / VOX).astype(int)
inside = np.all(idx >= 0, axis=1) & np.all(idx < dims, axis=1)
occ = np.zeros(dims, bool)
occ[idx[inside, 0], idx[inside, 1], idx[inside, 2]] = True
print(f"occupied {int(occ.sum())} / {occ.size}")

def greedy_rects(mask2d):
    """Maximal rectangles of True in a 2D mask (row-run greedy)."""
    rects = []
    m = mask2d.copy()
    rows, cols = m.shape
    for r in range(rows):
        c = 0
        while c < cols:
            if not m[r, c]:
                c += 1
                continue
            w = 1
            while c + w < cols and m[r, c + w]:
                w += 1
            h = 1
            while r + h < rows and m[r + h, c:c + w].all():
                h += 1
            rects.append((r, c, h, w))
            m[r:r + h, c:c + w] = False
            c += w
    return rects

prims = []
axes = [(0, 1, 2), (1, 2, 0), (2, 0, 1)]  # (normal axis, u axis, v axis)
for axis, ua, va in axes:
    for sign in (1, -1):
        # exposed faces: occupied with empty neighbour in +sign direction
        occ_t = np.moveaxis(occ, axis, 0)
        if sign > 0:
            exposed = occ_t[:-1] & ~occ_t[1:]
            face_at = np.arange(occ_t.shape[0] - 1)
        else:
            exposed = occ_t[1:] & ~occ_t[:-1]
            face_at = np.arange(1, occ_t.shape[0])
        n_vec = np.zeros(3); n_vec[axis] = float(sign)
        for si, layer in enumerate(exposed):
            if not layer.any():
                continue
            # layer axes after moveaxis: (u=ua, v=va) remaining dims order preserved
            for (r0, c0, hh, ww) in greedy_rects(layer):
                # rectangle corners in grid coords (before moveaxis)
                rect = [0, 0, 0]
                cell_min = [0, 0, 0]; cell_max = [0, 0, 0]
                cell_min[axis] = face_at[si]
                cell_max[axis] = face_at[si] + 1
                cell_min[ua] = r0; cell_max[ua] = r0 + hh
                cell_min[va] = c0; cell_max[va] = c0 + ww
                p0 = lo + np.array(cell_min) * VOX
                p1 = lo + np.array(cell_max) * VOX
                # plane through the exposed face: n.p = d, offset_ev = -d/SCALE... 
                # face plane coordinate along axis:
                face_coord_m = float(p1[axis]) if sign > 0 else float(p0[axis])
                d_m = sign * face_coord_m  # n.p_m = d_m with n=sign*e_axis
                support = int(hh * ww)
                prims.append({
                    "kind": "plane",
                    "normal": [float(v) for v in n_vec],
                    "offset": -d_m / SCALE,
                    "support": support,
                    "residual": 0.01,
                    "covariance": None,
                    "provenance": "inferred",
                })
    if len(prims) >= MAXP:
        break

prims.sort(key=lambda p: -p["support"])
prims = prims[:MAXP]  # cap after ranking by support, not by traversal order
out = WORK / "primitives_greedy.json"
json.dump(prims, open(out, "w"), indent=1)
print(f"rectangles/planes: {len(prims)} -> {out}")
