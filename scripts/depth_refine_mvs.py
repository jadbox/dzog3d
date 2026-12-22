#!/usr/bin/env python3
"""Multi-view depth refinement by local plane sweep (PatchMatch-lite).

Each pixel's measured depth is re-scored against the *other views' images*:
for a small set of depth scales, the pixel's ray is swept, projected into the
neighbouring frames, and the photometric error is measured. The depth with the
lowest multi-view error wins, so a per-pixel bias that the measured depth
carries is corrected by the footage itself -- not by a per-view scalar.

usage: depth_refine_mvs.py <work> <evidence.json> <out_dir> [--scales 0.94:1.06:7] [--neighbours 3] [--size 480]
Writes <out_dir>/<stem>.npy at full evidence resolution (refined depth).
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1]); EV = Path(sys.argv[2]); OUT = Path(sys.argv[3])
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
if "--scales" in sys.argv:
    lo, hi, n = (float(x) for x in sys.argv[sys.argv.index("--scales") + 1].split(":"))
    SCALES = np.linspace(lo, hi, int(n))
else:
    SCALES = np.linspace(0.94, 1.06, 7)
NB = int(arg("--neighbours", 3)); SIZE = int(arg("--size", 480))
ev = json.load(open(EV))
intr = ev["intrinsics"]; fx, fy, cx, cy = intr["fx"], intr["fy"], intr["cx"], intr["cy"]
cams = ev["cameras"]; names = [c["name"] for c in cams]

def qmat(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ])

def load_image(name):
    img = Image.open(WORK / "frames" / name).convert("RGB")
    w = SIZE; h = max(2, int(round(img.height * w / img.width)))
    return np.asarray(img.resize((w, h)), np.float32)

def sampler(img):
    h, w = img.shape[:2]
    def sample(u, v):
        u = np.where(np.isfinite(u), u, -1e6)
        v = np.where(np.isfinite(v), v, -1e6)
        u = u - 0.5; v = v - 0.5
        x0 = np.floor(u).astype(np.int32); y0 = np.floor(v).astype(np.int32)
        fxw = (u - x0)[..., None]; fyw = (v - y0)[..., None]
        ok = (x0 >= 0) & (y0 >= 0) & (x0 < w - 1) & (y0 < h - 1)
        x0 = np.clip(x0, 0, w - 2); y0 = np.clip(y0, 0, h - 2)
        a = img[y0, x0] * (1 - fxw) + img[y0, x0 + 1] * fxw
        b = img[y0 + 1, x0] * (1 - fxw) + img[y0 + 1, x0 + 1] * fxw
        return a * (1 - fyw) + b * fyw, ok
    return sample

def boxblur(a, k=3):
    p = k // 2
    pad = np.pad(a, ((p, p), (p, p), (0, 0)), mode="edge")
    acc = np.zeros_like(a)
    for dy in range(-p, p + 1):
        for dx in range(-p, p + 1):
            acc += pad[p + dy:p + dy + a.shape[0], p + dx:p + dx + a.shape[1]]
    return acc / (k * k)

images = {n: load_image(n) for n in names}
samplers = {n: sampler(images[n]) for n in names}
centres = {c["name"]: np.array(c["center"], float) for c in cams}
rots = {c["name"]: qmat(c["quaternion"]) for c in cams}
OUT.mkdir(parents=True, exist_ok=True)

for k, name in enumerate(names):
    measured = np.load(WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")).astype(np.float32)
    h, w = measured.shape
    step = max(1, w // SIZE)
    small = measured[::step, ::step]
    hh, ww = small.shape
    scale = w / ww
    # camera rays at the sampled resolution
    us, vs = np.meshgrid(np.arange(ww), np.arange(hh))
    u_img = (us + 0.5) * w / ww; v_img = (vs + 0.5) * h / hh
    ray = np.stack([(u_img - cx) / fx, (v_img - cy) / fy, np.ones_like(u_img)], -1)
    img_i = images[name]
    if img_i.shape[0] != hh:
        img_i = np.asarray(Image.fromarray(img_i.astype(np.uint8)).resize((ww, hh)), np.float32)
    order = sorted(names, key=lambda n: np.linalg.norm(centres[n] - centres[name]))
    neighbours = [n for n in order if n != name][:NB]
    Ri, ci = rots[name], centres[name]
    best_err = np.full((hh, ww), np.inf, np.float32); best_t = np.ones((hh, ww), np.float32)
    for t in SCALES:
        d = small * t
        P = ci[None, None, :] + (Ri.T @ (ray * d[..., None]).reshape(-1, 3).T).T.reshape(hh, ww, 3)
        err = np.zeros((hh, ww), np.float32); nb_valid = np.zeros((hh, ww), np.float32)
        for n in neighbours:
            Rj, cj = rots[n], centres[n]
            Q = (P - cj) @ Rj.T
            z = Q[..., 2]
            valid = z > 0.2
            uj = (Q[..., 0] / np.maximum(z, 1e-6)) * fx + cx
            vj = (Q[..., 1] / np.maximum(z, 1e-6)) * fy + cy
            col, ok = samplers[n](uj, vj)
            m = valid & ok & (small > 0.05)
            e = np.abs(img_i - col).mean(-1)
            err += np.where(m, e, 0.0); nb_valid += m
        err = np.where(nb_valid > 0, err / np.maximum(nb_valid, 1), np.inf)
        err = boxblur(err[..., None])[..., 0]
        better = err < best_err
        best_err = np.where(better, err, best_err); best_t = np.where(better, t, best_t)
    refined = small * best_t
    # Upsample the refined depth back to the evidence resolution.
    up = np.array(Image.fromarray(refined.astype(np.float32)).resize((w, h), Image.BILINEAR), np.float32, copy=True)
    up[measured <= 0.05] = 0.0
    np.save(OUT / (name.rsplit(".", 1)[0] + ".npy"), up.astype(np.float16))
    delta = np.median(best_t[small > 0.05]) - 1.0
    print(f"{name}: median scale {1 + delta:.4f}, updated {(best_t != 1.0).mean() * 100:.1f}% of pixels")
print(f"wrote refined depth to {OUT}")
