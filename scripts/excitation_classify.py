#!/usr/bin/env python3
"""Motion-class classification for a fixed-camera temporal stack.

A pixel that changes over time can do so two ways:
  * flicker  - intensity modulation in place (a torch, a lightning flash):
               luminance varies, chromaticity is stable, displacement is zero;
  * entity   - a different surface stands there in other frames (a monster):
               chromaticity varies *and* the local content displaces.

This measures both from the stack itself: per-pixel luminance/chromaticity
variance for the photometric part, and a block Lucas-Kanade flow magnitude for
the displacement part. The output is an RGB classification image aligned to
the plate: R = entity score, G = flicker score, B = residual strength.

usage: excitation_classify.py <video> <out.png> [--fps 15] [--seconds 20]
                              [--hud-top 0.18] [--hud 0.18] [--start 3]
The crop matches iso_world.py's defaults so the result aligns with its plate.
"""
import subprocess, sys, os
from pathlib import Path
import numpy as np
from PIL import Image

SRC = Path(sys.argv[1]); OUT = Path(sys.argv[2])
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
FPS = arg("--fps", 15.0); SECONDS = arg("--seconds", 20.0); START = arg("--start", 3.0)
HUD_TOP = arg("--hud-top", 0.18); HUD = arg("--hud", 0.18)
SCRATCH = Path(os.environ.get("RHEO_SCRATCH", "/mnt/storage/opencode/tmp")) / f"exc_{SRC.stem}"
SCRATCH.mkdir(parents=True, exist_ok=True)
for old in SCRATCH.glob("*.png"):
    old.unlink()
subprocess.run(["ffmpeg", "-y", "-v", "error", "-ss", str(START), "-t", str(SECONDS),
                "-i", str(SRC), "-vf", f"fps={FPS},scale=480:270", str(SCRATCH / "%04d.png")], check=True)
files = sorted(SCRATCH.glob("*.png"))
stack = np.stack([np.asarray(Image.open(f).convert("RGB"), np.float32) for f in files], 0)
# Content crop at half resolution (pillarbox + HUD bands), as in iso_world.
g0 = stack[0].mean(2)
cols = np.where(g0.mean(0) > 4.0)[0]; rows = np.where(g0.mean(1) > 4.0)[0]
x0, x1 = int(cols[0]), int(cols[-1]) + 1
y0, y1 = int(rows[0]), int(rows[-1]) + 1
y0w = int(y0 + (y1 - y0) * HUD_TOP); y1w = int(y1 - (y1 - y0) * HUD)
stack = stack[:, y0w:y1w, x0:x1]
T, H, W, _ = stack.shape
print(f"stack {T} frames, cropped {W}x{H} (half res)")

plate = np.median(stack, 0)
mad = np.median(np.abs(stack - plate[None]), 0).mean(2)
lum = stack @ np.array([0.2126, 0.7152, 0.0722], np.float32)
lum_std = lum.std(0)
tot = stack.sum(3) + 1e-6
chr_stack = stack / tot[..., None]
chr_std = chr_stack.std(0).mean(2)

def blur(a, k=3):
    p = k // 2
    pad = np.pad(a, ((0, 0), (p, p), (p, p)), mode="edge")
    acc = np.zeros_like(a)
    for dy in range(-p, p + 1):
        for dx in range(-p, p + 1):
            acc += pad[:, p + dy:p + dy + a.shape[1], p + dx:p + dx + a.shape[2]]
    return acc / (k * k)

grey = blur(blur(lum, 3), 3)
# Block Lucas-Kanade flow magnitude, weighted by temporal change.
B = 16
hb, wb = H // B, W // B
flow_sx = np.zeros((hb, wb), np.float64); flow_sy = np.zeros((hb, wb), np.float64); flow_w = np.zeros((hb, wb), np.float64)
for t in range(0, T - 1, 2):
    a, b = grey[t], grey[t + 1]
    it = b - a
    iy, ix = np.gradient(a)
    def blocks(v):
        return v[:hb * B, :wb * B].reshape(hb, B, wb, B)
    ixx = blocks(ix * ix).sum((1, 3)); iyy = blocks(iy * iy).sum((1, 3)); ixy = blocks(ix * iy).sum((1, 3))
    ixt = blocks(ix * it).sum((1, 3)); iyt = blocks(iy * it).sum((1, 3))
    det = ixx * iyy - ixy * ixy
    ok = np.abs(det) > 1e-3
    vx = np.where(ok, -(iyy * ixt - ixy * iyt) / np.where(ok, det, 1.0), 0.0)
    vy = np.where(ok, -(ixx * iyt - ixy * ixt) / np.where(ok, det, 1.0), 0.0)
    mag = np.sqrt(vx * vx + vy * vy)
    wgt = np.abs(blocks(it).mean((1, 3)))
    flow_sx += vx * wgt; flow_sy += vy * wgt; flow_w += wgt
flow_block = np.sqrt((flow_sx / np.maximum(flow_w, 1e-6)) ** 2 + (flow_sy / np.maximum(flow_w, 1e-6)) ** 2)
flow = np.repeat(np.repeat(flow_block, B, 0), B, 1)
flow = np.pad(flow, ((0, max(0, H - flow.shape[0])), (0, max(0, W - flow.shape[1]))), mode="edge")[:H, :W]
flow = blur(flow[None, :, :], 5)[0]

def norm(v, q=98.0):
    s = np.percentile(v, q)
    return np.clip(v / s, 0, 1) if s > 0 else np.zeros_like(v)

presence = np.clip((mad - 2.0) / 10.0, 0, 1)
flowf = np.clip(flow / 1.5, 0, 1)
entity = presence * norm(chr_std) * np.sqrt(flowf)
flicker = presence * norm(lum_std) * (1.0 - flowf)
resid = norm(mad) * 0.7
rgb = np.stack([entity, flicker, resid], -1)
# Upsample to the plate's native resolution if the caller asks via env.
full_w = int(os.environ.get("EXCITE_FULL_W", "0"))
if full_w:
    img = Image.fromarray((rgb * 255).clip(0, 255).astype(np.uint8))
    h2 = round(full_w * H / W)
    img = img.resize((full_w, h2), Image.BILINEAR)
    img.save(OUT)
else:
    Image.fromarray((rgb * 255).clip(0, 255).astype(np.uint8)).save(OUT)
print(f"entity pixels {float((entity>0.5).mean())*100:.1f}%, flicker {float((flicker>0.5).mean())*100:.1f}%")
print(f"flow p50/p90 {np.percentile(flow,50):.3f}/{np.percentile(flow,90):.3f} px/frame (half res)")
print(f"wrote {OUT} (R=entity G=flicker B=residual)")
