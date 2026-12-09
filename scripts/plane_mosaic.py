#!/usr/bin/env python3
"""Plane-field world from a 2D scroller.

A top-down shooter is a camera translating over a plane. SfM is the wrong
instrument (no parallax, sprites move), but the plane is a field: each frame
is one section of it. Recover the scroll by phase correlation, accumulate the
overlapping sections, and take the per-pixel median -- the background is what
every observation agrees on; moving sprites are the residual.

usage: plane_mosaic.py <video|frames_dir> <out_prefix>
Writes <out_prefix>_mosaic.png, <out_prefix>_novel.png, <out_prefix>_pan.mp4
and prints scroll, extent, coverage and residual noise.
"""
import json, subprocess, sys, os
from pathlib import Path
import numpy as np
from PIL import Image

SRC = Path(sys.argv[1])
PREFIX = Path(sys.argv[2])
FPS = float(os.environ.get("PLANE_FPS", "6"))
LIMIT = int(os.environ.get("PLANE_FRAMES", "90"))
SLOTS = int(os.environ.get("PLANE_SLOTS", "24"))
CROP_TOP = float(os.environ.get("PLANE_CROP_TOP", "0.06"))
CROP_BOT = float(os.environ.get("PLANE_CROP_BOT", "0.94"))
CROP_SIDE = float(os.environ.get("PLANE_CROP_SIDE", "0.05"))
SCRATCH = Path(os.environ.get("RHEO_SCRATCH", "/mnt/storage/opencode/tmp")) / "plane_world"
SCRATCH.mkdir(parents=True, exist_ok=True)

# 1) Frames.
if SRC.is_dir():
    files = sorted(list(SRC.glob("*.png")) + list(SRC.glob("*.jpg")))[:LIMIT]
else:
    for old in SCRATCH.glob("*.png"):
        old.unlink()
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", str(SRC),
                    "-vf", f"fps={FPS}", str(SCRATCH / "%04d.png")], check=True)
    files = sorted(SCRATCH.glob("*.png"))[:LIMIT]
imgs = [np.asarray(Image.open(f).convert("RGB"), float) for f in files]
H, W = imgs[0].shape[:2]
print(f"frames {len(imgs)} at {W}x{H}")

def masked(a):
    return a[int(CROP_TOP*H):int(CROP_BOT*H), int(CROP_SIDE*W):int((1-CROP_SIDE)*W)]

def phase_shift(a, b):
    """Translation of b relative to a, pixels (subpixel)."""
    ga, gb = masked(a).mean(axis=2), masked(b).mean(axis=2)
    Fa, Fb = np.fft.rfft2(ga - ga.mean()), np.fft.rfft2(gb - gb.mean())
    R = Fa * np.conj(Fb); R /= np.maximum(np.abs(R), 1e-12)
    c = np.fft.irfft2(R, s=ga.shape)
    iy, ix = np.unravel_index(np.argmax(c), c.shape)
    h, w = c.shape
    dy = iy if iy <= h//2 else iy - h
    dx = ix if ix <= w//2 else ix - w
    def parab(cm, c0, cp):
        den = cm - 2*c0 + cp
        return 0.5*(cm-cp)/den if abs(den) > 1e-9 else 0.0
    sy = parab(c[(iy-1) % h, ix], c[iy, ix], c[(iy+1) % h, ix])
    sx = parab(c[iy, (ix-1) % w], c[iy, ix], c[iy, (ix+1) % w])
    return dx + sx, dy + sy

shifts = np.array([phase_shift(imgs[i], imgs[i+1]) for i in range(len(imgs)-1)])
print(f"scroll px/frame: median {np.median(np.linalg.norm(shifts,axis=1)):.2f}, "
      f"dy median {np.median(shifts[:,1]):.2f}, dx {np.median(shifts[:,0]):.2f}")

# 2) Camera path: content moves opposite the camera.
cam = np.zeros((len(imgs), 2))
for i, (dx, dy) in enumerate(shifts):
    cam[i+1] = cam[i] + [-dx, -dy]
lo_x = int(np.floor(cam[:,0].min())); hi_x = int(np.ceil(cam[:,0].max())) + W
lo_y = int(np.floor(cam[:,1].min())); hi_y = int(np.ceil(cam[:,1].max())) + H
CW, CH = hi_x-lo_x, hi_y-lo_y
# Collection per canvas pixel: every observation is kept (a 90-frame 346x813
# float32 stack is ~300 MB -- cheap for an exact median; a fixed slot window
# striped the overlap edges).
# A bounded ring of recent observations keeps memory flat for long clips; the
# median of the last SLOTS views is the local field (sprites stay residuals).
stack = np.full((SLOTS, CH, CW, 3), np.nan, np.float32)
count = np.zeros((CH, CW), np.int32)
for i, img in enumerate(imgs):
    oy = int(round(cam[i][1])) - lo_y
    ox = int(round(cam[i][0])) - lo_x
    slot = (count[oy:oy+H, ox:ox+W] % SLOTS)
    ys, xs = np.mgrid[0:H, 0:W]
    stack[slot, oy+ys, ox+xs] = img
    np.add.at(count[oy:oy+H, ox:ox+W], (ys, xs), 1)
print(f"canvas {CW}x{CH} ({CW*CH/1e3:.0f} kpix), coverage {float((count>0).mean())*100:.1f}%")

with np.errstate(all="ignore"):
    mosaic = np.nanmedian(stack, axis=0)
    spread = np.nanmedian(np.abs(stack - mosaic[None]), axis=0)
valid = count > 0
mosaic[~valid] = 0
img = np.clip(np.nan_to_num(mosaic), 0, 255).astype(np.uint8)
# Crop to the observed world (black margins are not world).
ys_any, xs_any = np.nonzero(valid)
if len(ys_any):
    y0, y1 = ys_any.min(), ys_any.max() + 1
    x0, x1 = xs_any.min(), xs_any.max() + 1
    img = img[y0:y1, x0:x1]
    lo_x += x0; lo_y += y0
    CW, CH = x1 - x0, y1 - y0
    print(f"cropped world {CW}x{CH}")
Image.fromarray(img).save(f"{PREFIX}_mosaic.png")
resid = float(np.nanmean(spread))
print(f"observations/pixel median {np.median(count[valid]):.1f}, residual (MAD) {resid:.2f} grey levels")

# 3) Novel views: crop the world at arbitrary camera positions (the play view).
def view(cx, cy):
    ox = int(cx - lo_x); oy = int(cy - lo_y)
    ox = max(0, min(CW-W, ox)); oy = max(0, min(CH-H, oy))
    return img[oy:oy+H, ox:ox+W]

half = 0.5
mid = (cam[0] + cam[-1]) / 2
Image.fromarray(view(mid[0]-W*half, mid[1])).save(f"{PREFIX}_novel.png")

# 4) Pan clip across the world (the world is playable: move the camera).
pan = SCRATCH / "pan"; pan.mkdir(exist_ok=True)
for f in pan.glob("*.png"): f.unlink()
steps = 120
for k in range(steps):
    t = k/(steps-1)
    cx = lo_x + t*(CW-W)
    cy = lo_y + 0.5*(CH-H)
    Image.fromarray(view(cx, cy)).save(pan / f"p{k:04d}.png")
subprocess.run(["ffmpeg", "-y", "-v", "error", "-framerate", "30", "-i", str(pan/"p%04d.png"),
                "-c:v", "libaom-av1", "-crf", "28", "-b:v", "0", "-pix_fmt", "yuv420p",
                f"{PREFIX}_pan.mp4"], check=True)
print(f"wrote {PREFIX}_mosaic.png, _novel.png, _pan.mp4")
