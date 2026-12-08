#!/usr/bin/env python3
"""Umbrella (Laplacian) smoothing of a triangle mesh, topology-preserving.

Depth-TSDF meshes shade as confetti at 0.12 m voxels (measured gate
frames); volume smoothing instead loses coverage (86.4, recorded
loser). Vertex smoothing keeps the same faces/coverage and only moves
verts toward their neighbour centroid — the surface the evolution
converged to, without re-noising.

usage: dp2_mesh_smooth.py <mesh.npz> <out.npz> [--iters 2] [--lambda 0.3]
"""
import sys
from pathlib import Path
import numpy as np

SRC = Path(sys.argv[1]); DST = Path(sys.argv[2])
ITERS = int(sys.argv[sys.argv.index("--iters") + 1]) if "--iters" in sys.argv else 2
LAM = float(sys.argv[sys.argv.index("--lambda") + 1]) if "--lambda" in sys.argv else 0.3

m = np.load(SRC)
V = m["verts"].astype(np.float64)
F = m["faces"]
print(f"mesh {len(V)} verts {len(F)} faces, iters {ITERS} lambda {LAM}")
# undirected edges -> neighbour lists via CSR-ish accumulation
edges = np.vstack([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]])
edges = np.vstack([edges, edges[:, ::-1]])
deg = np.bincount(edges[:, 0], minlength=len(V)).astype(np.float64)
for it in range(ITERS):
    acc = np.zeros_like(V)
    np.add.at(acc, edges[:, 0], V[edges[:, 1]])
    avg = acc / np.maximum(deg, 1)[:, None]
    iso = deg == 0
    V = np.where(iso[:, None], V, V + LAM * (avg - V))
    print(f"iter {it + 1} done")
np.savez(DST, verts=V.astype(np.float32), faces=F)
print(f"wrote {DST}")
