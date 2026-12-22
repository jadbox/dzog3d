#!/usr/bin/env python3
"""Isometric plane world: a fixed camera over a ground plane.

An isometric game is a camera that never moves over a plane. Every frame is
the same field; monsters, effects and the player are the residual. So:

  background = per-pixel temporal median (what every observation agrees on)
  entities   = median absolute deviation (what moves)
  plane      = the background rectified by the isometric motor
               u = cx + (X - Y), v = cy + 0.5 * (X + Y)   (2:1 iso)

Free-roam is a virtual camera translating over the plane; the observed patch
is its only extent, so the pan never leaves it.

usage: iso_world.py <video> <out_prefix> [--fps 5] [--seconds 20]
Writes <prefix>_plate.png, <prefix>_entities.png, <prefix>_plane.png,
<prefix>_pan.mp4 and prints the content box, residual and patch extent.
"""
import subprocess, sys, os
from pathlib import Path
import numpy as np
from PIL import Image

SRC = Path(sys.argv[1]); PREFIX = Path(sys.argv[2])
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
FPS = arg("--fps", 5.0); SECONDS = arg("--seconds", 20.0)
SCRATCH = Path(os.environ.get("RHEO_SCRATCH", "/mnt/storage/opencode/tmp")) / f"iso_{SRC.stem}"
SCRATCH.mkdir(parents=True, exist_ok=True)
for old in SCRATCH.glob("*.png"):
    old.unlink()
subprocess.run(["ffmpeg", "-y", "-v", "error", "-ss", "3", "-t", str(SECONDS),
                "-i", str(SRC), "-vf", f"fps={FPS}", str(SCRATCH / "%04d.png")], check=True)
files = sorted(SCRATCH.glob("*.png"))
frames = [np.asarray(Image.open(f).convert("RGB")) for f in files]
H, W = frames[0].shape[:2]

# Content box: drop pillarbox/letterbox (near-black borders) and the HUD band.
def content_box(a):
    g = a.mean(2)
    cols = np.where(g.mean(0) > 4.0)[0]
    rows = np.where(g.mean(1) > 4.0)[0]
    return int(cols[0]), int(cols[-1]) + 1, int(rows[0]), int(rows[-1]) + 1
x0, x1, y0, y1 = content_box(frames[0])
# The HUD is the bottom ~13% of the content; keep the world above it.
HUD = arg("--hud", 0.13)
HUD_TOP = arg("--hud-top", 0.16)
y0w = int(y0 + (y1 - y0) * HUD_TOP)
y1w = int(y1 - (y1 - y0) * HUD)
crop = (x0, y0w, x1, y1w)
stack = np.stack([f[y0w:y1w, x0:x1].astype(np.float32) for f in frames], 0)
plate = np.median(stack, 0)
spread = np.median(np.abs(stack - plate[None]), 0)
plate_img = np.clip(plate, 0, 255).astype(np.uint8)
dev = np.clip(spread.mean(2) * 6.0, 0, 255).astype(np.uint8)
Image.fromarray(plate_img).save(f"{PREFIX}_plate.png")
Image.fromarray(dev).save(f"{PREFIX}_entities.png")
h, w = plate_img.shape[:2]
print(f"content {content_box(frames[0])} crop {crop} -> world {w}x{h}, {len(frames)} frames")
print(f"residual (median MAD) {spread.mean():.2f} grey; entity image scaled x6")
print(f"entity pixels (>20 MAD): {float((spread.mean(2) > 20).mean()) * 100:.1f}%")

# Rectify by the 2:1 isometric motor. For plane (X,Y) in pixels:
#   u = cx + (X - Y), v = cy + 0.5 (X + Y)
# Inverse mapping: sample the plate for every plane pixel.
side = 560
xs, ys = np.meshgrid(np.arange(side), np.arange(side))
X = (xs - side / 2.0) * 1.0
Y = (ys - side / 2.0) * 1.0
u = w / 2.0 + (X - Y)
v = h / 2.0 + 0.5 * (X + Y)
uu = np.clip(u, 0, w - 1).astype(np.int32); vv = np.clip(v, 0, h - 1).astype(np.int32)
plane = plate_img[vv, uu]
Image.fromarray(plane).save(f"{PREFIX}_plane.png")

# Virtual camera pan over the plane (within the observed patch).
pan = SCRATCH / "pan"; pan.mkdir(exist_ok=True)
for f in pan.glob("*.png"): f.unlink()
vw, vh = int(w * 0.55), int(h * 0.55)
for k in range(96):
    t = k / 95.0
    cx = int((w - vw) * t)
    cy = int((h - vh) * 0.5)
    Image.fromarray(plate_img[cy:cy + vh, cx:cx + vw]).save(pan / f"p{k:04d}.png")
subprocess.run(["ffmpeg", "-y", "-v", "error", "-framerate", "24", "-i", str(pan / "p%04d.png"),
                "-c:v", "libaom-av1", "-crf", "30", "-b:v", "0", "-pix_fmt", "yuv420p",
                f"{PREFIX}_pan.mp4"], check=True)
print(f"plane {side}x{side} (2:1 iso), pan {vw}x{vh} across {w}x{h}; wrote {PREFIX}_*.png/_pan.mp4")
