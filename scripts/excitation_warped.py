#!/usr/bin/env python3
"""Build-time excitation for a moving camera: warped-neighbour temporal stack.

For each reference view i, the neighbouring views are backward-warped into i
through i's measured depth and the calibrated poses. In that common frame:
  * presence  = min_j |I_i - warp_j(I_j)|   (best static explanation)
  * chroma/lum variance across {I_i, warp_prev, warp_next}
  * block Lucas-Kanade flow between warp_prev and warp_next (both in i's frame)
Entity = presence x chroma x sqrt(flow); flicker = presence x lum x (1-flow).
Output is one EXC1 container (`evidence/excitation` section format):
  EXC1 | count, then per view: name_len, name, png_len, PNG (RGB classification).

usage: excitation_warped.py <work> <evidence.json> <out_container.bin> [--stride 1]
<work> holds frames/ and dp2_depth/ as in the native front-end.
"""
import json, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1]); EV = Path(sys.argv[2]); OUT = Path(sys.argv[3])
SCALE = 0.5
ev = json.load(open(EV))
intr = ev["intrinsics"]
fx, fy, cx, cy = intr["fx"] * SCALE, intr["fy"] * SCALE, intr["cx"] * SCALE, intr["cy"] * SCALE
cams = ev["cameras"]; names = [c["name"] for c in cams]
W = int(round(intr["width"] * SCALE)); H = int(round(intr["height"] * SCALE))

def qmat(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ])

def load_img(name):
    return np.asarray(Image.open(WORK / "frames" / name).convert("RGB").resize((W, H)), np.float32)

def load_depth(name):
    d = np.load(WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")).astype(np.float32)
    d = np.array(Image.fromarray(d, mode="F").resize((W, H), Image.BILINEAR), np.float32, copy=True)
    d[~np.isfinite(d)] = 0.0
    return d

def sample(img, u, v):
    h, w = img.shape[:2]
    u = np.where(np.isfinite(u), u, -1e6) - 0.5
    v = np.where(np.isfinite(v), v, -1e6) - 0.5
    x0 = np.floor(u).astype(np.int32); y0 = np.floor(v).astype(np.int32)
    fxw = (u - x0)[..., None]; fyw = (v - y0)[..., None]
    ok = (x0 >= 0) & (y0 >= 0) & (x0 < w - 1) & (y0 < h - 1)
    x0 = np.clip(x0, 0, w - 2); y0 = np.clip(y0, 0, h - 2)
    a = img[y0, x0] * (1 - fxw) + img[y0, x0 + 1] * fxw
    b = img[y0 + 1, x0] * (1 - fxw) + img[y0 + 1, x0 + 1] * fxw
    return a * (1 - fyw) + b * fyw, ok

def blur2(a, k=3):
    p = k // 2
    if a.ndim == 2: a = a[None]
    pad = np.pad(a, ((0, 0), (p, p), (p, p)), mode="edge")
    acc = np.zeros_like(a)
    for dy in range(-p, p + 1):
        for dx in range(-p, p + 1):
            acc += pad[:, p + dy:p + dy + a.shape[1], p + dx:p + dx + a.shape[2]]
    out = acc / (k * k)
    return out

def lk_mag(a_img, b_img, B=16):
    ga = blur2(blur2(a_img.mean(2)[None]))[0] if False else None
    # operate on luminance fields (H,W)
    fa = blur2(blur2(a_img.mean(2)[None]))[0]
    fb = blur2(blur2(b_img.mean(2)[None]))[0]
    it = fb - fa
    iy, ix = np.gradient(fa)
    hb, wb = H // B, W // B
    def blk(v): return v[:hb * B, :wb * B].reshape(hb, B, wb, B)
    ixx = blk(ix * ix).sum((1, 3)); iyy = blk(iy * iy).sum((1, 3)); ixy = blk(ix * iy).sum((1, 3))
    ixt = blk(ix * it).sum((1, 3)); iyt = blk(iy * it).sum((1, 3))
    det = ixx * iyy - ixy * ixy
    ok = np.abs(det) > 1e-3
    vx = np.where(ok, -(iyy * ixt - ixy * iyt) / np.where(ok, det, 1.0), 0.0)
    vy = np.where(ok, -(ixx * iyt - ixy * ixt) / np.where(ok, det, 1.0), 0.0)
    mag = np.sqrt(vx * vx + vy * vy)
    up = np.repeat(np.repeat(mag, B, 0), B, 1)
    up = np.pad(up, ((0, max(0, H - up.shape[0])), (0, max(0, W - up.shape[1]))), mode="edge")[:H, :W]
    return blur2(up[None], 5)[0]

def norm(v, q=98.0):
    s = np.percentile(v, q)
    return np.clip(v / s, 0, 1) if s > 0 else np.zeros_like(v)

entries = []
us, vs = np.meshgrid(np.arange(W), np.arange(H))
ray = np.stack([(us + 0.5 - cx) / fx, (vs + 0.5 - cy) / fy, np.ones_like(us, np.float32)], -1)
for i, name in enumerate(names):
    Ri = qmat(cams[i]["quaternion"]); ci = np.array(cams[i]["center"], float)
    Ii = load_img(name); di = load_depth(name)
    P = ci[None, None, :] + (Ri.T @ (ray * di[..., None]).reshape(-1, 3).T).T.reshape(H, W, 3)
    warps = []
    for j in (i - 1, i + 1):
        if j < 0 or j >= len(names): continue
        Rj = qmat(cams[j]["quaternion"]); cj = np.array(cams[j]["center"], float)
        Q = (P - cj) @ Rj.T
        z = Q[..., 2]
        uj = cx + fx * Q[..., 0] / np.maximum(z, 1e-6)
        vj = cy + fy * Q[..., 1] / np.maximum(z, 1e-6)
        col, ok = sample(load_img(names[j]), uj, vj)
        valid = ok & (z > 0.2) & (di > 0.05)
        warps.append((col, valid))
    if not warps:
        continue
    samples = [Ii] + [w for w, _ in warps]
    valid_any = np.ones((H, W), bool)
    for _, v in warps: valid_any &= v
    diffs = []
    for wimg, v in warps:
        d = np.abs(Ii - wimg).mean(2)
        diffs.append(np.where(v, d, np.inf))
    presence = np.min(np.stack(diffs), 0)
    presence = np.where(np.isfinite(presence), presence, 0.0)
    arr = np.stack(samples, 0)
    lum = arr @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    lum_std = lum.std(0)
    tot = arr.sum(3) + 1e-6
    chr_std = (arr / tot[..., None]).std(0).mean(2)
    if len(warps) >= 2:
        flow = lk_mag(warps[0][0], warps[1][0])
    else:
        flow = np.zeros((H, W), np.float32)
    pres_n = np.clip((presence - 2.0) / 10.0, 0, 1)
    flowf = np.clip(flow / 1.5, 0, 1)
    entity = pres_n * norm(chr_std) * np.sqrt(flowf)
    flicker = pres_n * norm(lum_std) * (1.0 - flowf)
    resid = norm(presence) * 0.7
    rgb = np.stack([entity, flicker, resid], -1)
    png_path = WORK / f"_exc_{i:02d}.png"
    Image.fromarray((rgb * 255).clip(0, 255).astype(np.uint8)).save(png_path)
    entries.append((name, png_path.read_bytes()))
    print(f"{name}: presence p90 {np.percentile(presence, 90):.1f}, flow p90 {np.percentile(flow, 90):.2f}, "
          f"entity>0.5 {float((entity>0.5).mean())*100:.1f}% flicker>0.5 {float((flicker>0.5).mean())*100:.1f}%")

buf = bytearray(b"EXC1" + struct.pack("<I", len(entries)))
for name, png in entries:
    nb = name.encode()
    buf += struct.pack("<I", len(nb)) + nb + struct.pack("<I", len(png)) + png
OUT.write_bytes(bytes(buf))
print(f"wrote {OUT}: {len(entries)} views, {len(buf)/1e6:.1f} MB")
