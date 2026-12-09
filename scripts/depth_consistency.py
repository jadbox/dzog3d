#!/usr/bin/env python3
"""Cross-view depth consistency: the acceptance test that a blit cannot pass.

Take view A's measured depth, back-project it through A's pose, project the
points into view B, and compare the predicted range with B's own measured
depth at the landed pixel. If the poses and depths co-register, most points
agree within `--tol`; if the relative translation or the rotor convention is
wrong, they do not. No rendering, no blit, no appearance.

usage: depth_consistency.py <work> <evidence.json> [--pairs i,j ...] [--tol 0.15]
                             [--stride 8] [--cap 20]
Prints both quaternion conventions; the higher fraction is the usable one.
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1]); EV = Path(sys.argv[2])
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
TOL = arg("--tol", 0.15); STRIDE = arg("--stride", 8, int); CAP = arg("--cap", 20.0)
ev = json.load(open(EV))
NAMED = {c["name"]: c for c in ev["cameras"]}
intr = ev["intrinsics"]; fx, fy, cx, cy = intr["fx"], intr["fy"], intr["cx"], intr["cy"]
names = [c["name"] for c in ev["cameras"]]
pairs = []
if "--pairs" in sys.argv:
    i = sys.argv.index("--pairs") + 1
    while i + 1 < len(sys.argv) and not sys.argv[i].startswith("--"):
        pairs.append((names[int(sys.argv[i])], names[int(sys.argv[i + 1])])); i += 2
else:
    pairs = [(names[k], names[k + 1]) for k in range(min(4, len(names) - 1))]

def qmat(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ])

def depth(name):
    return np.load(WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")).astype(np.float32)

def run(A, B, conv):
    dA, dB = depth(A), depth(B); hA, wA = dA.shape; hB, wB = dB.shape
    RA, RB = qmat(NAMED[A]["quaternion"]), qmat(NAMED[B]["quaternion"])
    MA = RA.T if conv == "A" else RA          # columns = camera axes
    MB = RB.T if conv == "A" else RB
    cA = np.array(NAMED[A]["center"], float); cB = np.array(NAMED[B]["center"], float)
    uu, vv = np.meshgrid(np.arange(STRIDE // 2, wA, STRIDE), np.arange(STRIDE // 2, hA, STRIDE))
    dd = dA[vv, uu].astype(np.float64)
    ok = np.isfinite(dd) & (dd > 0.2) & (dd < CAP)
    uu, vv, dd = uu[ok], vv[ok], dd[ok]
    x = (uu + 0.5 - cx) / fx * dd; y = (vv + 0.5 - cy) / fy * dd
    P = (MA @ np.stack([x, y, dd], 1).T).T + cA
    Q = (P - cB) @ MB
    Z = Q[:, 2]; keep = Z > 0.2
    u = wB * 0.5 + fx * Q[keep, 0] / Z[keep]
    v = hB * 0.5 + fy * Q[keep, 1] / Z[keep]
    Z = Z[keep]
    keep = (u >= 0) & (u < wB) & (v >= 0) & (v < hB) & np.isfinite(u) & np.isfinite(v)
    u, v, Z = u[keep], v[keep], Z[keep]
    if not len(Z):
        return 0.0, 0, 1.0
    dB_at = dB[np.clip(v.astype(int), 0, hB - 1), np.clip(u.astype(int), 0, wB - 1)]
    good = np.isfinite(dB_at) & (dB_at > 0.2)
    if not good.any():
        return 0.0, len(Z), 1.0
    rel = np.abs(dB_at[good] - Z[good]) / np.maximum(Z[good], 1e-6)
    return float(np.mean(rel < TOL)), len(Z), float(np.median(rel))

for conv in ("A", "B"):
    fracs, meds = [], []
    for A, B in pairs:
        f, n, m = run(A, B, conv)
        fracs.append(f); meds.append(m)
    print(f"convention {conv}: pairs {[(a.split('.')[0], b.split('.')[0]) for a, b in pairs]}")
    print(f"  consistent(<{TOL:.0%}) per pair {[round(f, 2) for f in fracs]}  mean {np.mean(fracs):.2f}")
    print(f"  median relative range error per pair {[round(m, 3) for m in meds]}  mean {np.mean(meds):.3f}")
