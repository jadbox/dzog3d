#!/usr/bin/env python3
"""Extract support planes from the TSDF iso-surface (10.9 extraction step).

The TSDF mesh (dp2_tsdf_probe) is the field's surface; sequential RANSAC
over area-uniform surface samples yields regions as planes in evidence
units — the seed's primitive language. Compared against: sparse-fit
planes (dzog-gen default) and surfel RANSAC (seg1). Judged downstream
by bundle_holdout_gate.py.

usage: dp2_tsdf_planes.py <workdir> [--max-planes 96] [--tol 0.025]
       [--min-support 400] [--samples 400000]
Reads <workdir>/tsdf_mesh.npz + evidence.json gauge.
Writes <workdir>/primitives_tsdf.json.
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/opencode/dzoggen_dense/work")
MAXP = int(sys.argv[sys.argv.index("--max-planes") + 1]) if "--max-planes" in sys.argv else 96
TOL = float(sys.argv[sys.argv.index("--tol") + 1]) if "--tol" in sys.argv else 0.025
MIN_SUP = int(sys.argv[sys.argv.index("--min-support") + 1]) if "--min-support" in sys.argv else 400
N_SAMP = int(sys.argv[sys.argv.index("--samples") + 1]) if "--samples" in sys.argv else 400_000

ev = json.load(open(WORK / "evidence.json"))
SCALE = float(ev["gauge"]["scale_m_per_unit"])
mesh = np.load(WORK / "tsdf_mesh.npz")
verts, faces = mesh["verts"], mesh["faces"]
print(f"mesh {len(verts)} verts {len(faces)} faces, gauge {SCALE}")

# area-uniform surface samples
a, b, c = verts[faces[:, 0]], verts[faces[:, 1]], verts[faces[:, 2]]
area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
probs = area / area.sum()
rng = np.random.default_rng(9)
pick = rng.choice(len(faces), size=N_SAMP, p=probs)
r1 = np.sqrt(rng.random(N_SAMP))[:, None]
r2 = rng.random(N_SAMP)[:, None]
P = a[pick] * (1 - r1) + b[pick] * (r1 * (1 - r2)) + c[pick] * (r1 * r2)
print(f"sampled {len(P)} surface points")

remaining = np.arange(len(P))
prims = []
for _ in range(MAXP):
    if len(remaining) < MIN_SUP:
        break
    # Score candidates on a subsample (full scans per try dominated runtime);
    # the winning plane is then refit on full inliers below.
    sub = remaining if len(remaining) <= 24000 else rng.choice(remaining, size=24000, replace=False)
    best = None
    for _try in range(220):
        sel = rng.choice(remaining, size=3, replace=False)
        x, y, z = P[sel[0]], P[sel[1]], P[sel[2]]
        n = np.cross(y - x, z - x)
        ln = np.linalg.norm(n)
        if ln < 1e-9:
            continue
        n = n / ln
        d = float(n @ x)
        inl = np.abs(P[sub] @ n - d) < TOL
        cnt = int(inl.sum())
        if best is None or cnt > best[0]:
            best = (cnt, n.copy(), d)
    if best is None or best[0] * (len(remaining) / max(len(sub),1)) < MIN_SUP:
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
out = WORK / "primitives_tsdf.json"
json.dump(prims, open(out, "w"), indent=1)
print(f"planes kept: {len(prims)} -> {out}")
