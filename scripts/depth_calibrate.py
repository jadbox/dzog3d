#!/usr/bin/env python3
"""Per-view depth scale calibration from multi-view range consensus.

If each view's depth is metric but biased by a per-view factor, the pairwise
range disagreement is multiplicative: d_i_meas / z_from_j ~= s_i / s_j. This
solves log s_i over the view graph (least squares, mean-zero gauge) and reports
the scales and the residual range error before/after.

usage: depth_calibrate.py <work> <evidence.json> [--stride 6] [--apply DIR]
Writes <apply>/<stem>.npy with the calibrated depth when --apply is given.
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1]); EV = Path(sys.argv[2])
STRIDE = int(sys.argv[sys.argv.index("--stride") + 1]) if "--stride" in sys.argv else 6
APPLY = Path(sys.argv[sys.argv.index("--apply") + 1]) if "--apply" in sys.argv else None
ev = json.load(open(EV))
intr = ev["intrinsics"]; fx, fy, cx, cy = intr["fx"], intr["fy"], intr["cx"], intr["cy"]
cams = ev["cameras"]; names = [c["name"] for c in cams]; index = {n: k for k, n in enumerate(names)}

def qmat(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ])

scales = {n: 1.0 for n in names}
depth = {}
def load(n):
    if n not in depth:
        d = np.load(WORK / "dp2_depth" / (n.rsplit(".", 1)[0] + ".npy")).astype(np.float32)
        d[~np.isfinite(d)] = 0.0
        depth[n] = d[::STRIDE, ::STRIDE] if APPLY is None else d[::STRIDE, ::STRIDE]
    return depth[n]

def pair_ratio(A, B):
    """d_A_measured / z_predicted_from_B, over A's pixels that B also sees."""
    a, b = load(A) * scales[A], load(B) * scales[B]
    RA = qmat(cams[index[A]]["quaternion"]); RB = qmat(cams[index[B]]["quaternion"])
    cA = np.array(cams[index[A]]["center"], float); cB = np.array(cams[index[B]]["center"], float)
    dA, dB = depth[A], depth[B]
    h, w = dA.shape
    uu, vv = np.meshgrid(np.arange(STRIDE // 2, w * STRIDE, STRIDE), np.arange(STRIDE // 2, h * STRIDE, STRIDE))
    dd = dA.astype(np.float64)
    ok = dd > 0.2
    uu, vv, dd = uu[ok], vv[ok], dd[ok]
    x = (uu + 0.5 - cx) / fx * dd; y = (vv + 0.5 - cy) / fy * dd
    P = (RA.T @ np.stack([x, y, dd], 1).T).T + cA
    Q = (P - cB) @ RB.T
    Z = Q[:, 2]; keep = Z > 0.2
    up = cx + fx * Q[keep, 0] / Z[keep]; vp = cy + fy * Q[keep, 1] / Z[keep]; Z = Z[keep]
    keep = (up >= 0) & (up < depth[B].shape[1] * STRIDE) & (vp >= 0) & (vp < depth[B].shape[0] * STRIDE)
    up, vp, Z = up[keep], vp[keep], Z[keep]
    if len(Z) < 50:
        return None, 0
    bx = np.clip((up / STRIDE).astype(int), 0, depth[B].shape[1] - 1)
    by = np.clip((vp / STRIDE).astype(int), 0, depth[B].shape[0] - 1)
    dB_at = depth[B][by, bx].astype(np.float64)
    m = dB_at > 0.2
    if m.sum() < 50:
        return None, 0
    ratio = np.median(Z[m] / dB_at[m])     # z_pred(A-frame) / d_B  ~ s_B / s_A
    return float(ratio), int(m.sum())

pairs = [(names[k], names[k + 1]) for k in range(len(names) - 1)] + \
        [(names[k], names[k + 2]) for k in range(len(names) - 2)]

rows, rhs = [], []
for A, B in pairs:
    r, n = pair_ratio(A, B)
    if r is None or not (0.5 < r < 2.0):
        continue
    # log r = log s_B - log s_A
    row = np.zeros(len(names)); row[index[B]] += 1.0; row[index[A]] -= 1.0
    rows.append(row); rhs.append(np.log(r))
if len(rows) < 2:
    print("no usable pairs"); raise SystemExit(0)
M = np.array(rows); v = np.array(rhs)
gauge = np.ones((1, len(names))) / len(names)
sol, *_ = np.linalg.lstsq(np.vstack([M, gauge * 100.0]), np.concatenate([v, [0.0]]), rcond=None)
s = np.exp(sol)
print("per-view depth scale:", [f"{x:.4f}" for x in s])
print("scale spread min/max %.4f / %.4f" % (s.min(), s.max()))
resid = M @ sol - v
print("pair log-ratio residual: median %.4f (%.1f%%) rms %.4f" %
      (np.median(np.abs(resid)), 100 * np.median(np.abs(resid)), np.sqrt((resid ** 2).mean())))
for n, x in zip(names, s):
    scales[n] = float(x)
# post-calibration consistency
pre, post = [], []
for A, B in pairs:
    r, _ = pair_ratio(A, B)
    if r is None: continue
    post.append(abs(np.log(r)))
print("median |log ratio| after calibration: %.4f (%.1f%%)" % (np.median(post), 100 * np.median(post)))
if APPLY:
    APPLY.mkdir(parents=True, exist_ok=True)
    for n in names:
        d = np.load(WORK / "dp2_depth" / (n.rsplit(".", 1)[0] + ".npy")).astype(np.float32)
        d = np.where(np.isfinite(d), d * scales[n], 0.0)
        np.save(APPLY / (n.rsplit(".", 1)[0] + ".npy"), d.astype(np.float16))
    print(f"wrote calibrated depth to {APPLY}")
