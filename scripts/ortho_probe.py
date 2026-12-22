#!/usr/bin/env python3
"""Ortho ingest probe: affine camera from phase-correlation translation.

For isometric footage the camera is (near-)orthographic and follows the
character over a ground plane. Perspective SfM is singular there (measured:
COLMAP BA Cholesky failures). The lawful model is affine: screen =
M @ world_ground + t_frame, with M the fixed dimetric projection and t the
per-frame translation. Consecutive-frame phase correlation measures t
increments; the ground mosaic (every frame projected onto the plane and
averaged) is the ingest proof, and its coverage is the map gate.

usage: ortho_probe.py <frames_dir> [out_mosaic.png]
Writes ortho_cameras.json beside the frames and prints shift/coverage stats.
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

FRAMES = Path(sys.argv[1])
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else None
files = sorted(FRAMES.glob("*.png")) + sorted(FRAMES.glob("*.jpg"))
print("frames", len(files))

# Dimetric projection (2:1): u = (X - Z) * cos30, v = (X + Z) * sin30.
C, S = np.cos(np.radians(30.0)), np.sin(np.radians(30.0))
PX_PER_M = 48.0
M = np.array([[C, -C], [S, S]]) * PX_PER_M  # world XZ (m) -> screen px
Minv = np.linalg.inv(M)

def gray(p):
    a = np.asarray(Image.open(p).convert("L"), float)
    h, w = a.shape
    return a[int(0.05 * h):int(0.95 * h), int(0.03 * w):int(0.97 * w)]

def phase_shift(a, b):
    # b shifted by (dy, dx) relative to a: cross-power peak.
    Fa = np.fft.rfft2(a - a.mean())
    Fb = np.fft.rfft2(b - b.mean())
    R = Fa * np.conj(Fb)
    R /= np.maximum(np.abs(R), 1e-12)
    corr = np.fft.irfft2(R, s=a.shape)
    iy, ix = np.unravel_index(np.argmax(corr), corr.shape)
    h, w = corr.shape
    dy = iy if iy <= h // 2 else iy - h
    dx = ix if ix <= w // 2 else ix - w
    peak = float(corr[iy, ix])
    # parabolic subpixel refinement
    def parab(c, m1, p1):
        den = (m1 - 2 * c + p1)
        return 0.5 * (m1 - p1) / den if den != 0 else 0.0
    sx = parab(corr[iy, ix], corr[iy, (ix - 1) % w], corr[iy, (ix + 1) % w])
    sy = parab(corr[iy, ix], corr[(iy - 1) % h, ix], corr[(iy + 1) % h, ix])
    return dx + sx, dy + sy, peak

gra = [gray(f) for f in files]
shifts = []
peaks = []
for i in range(len(gra) - 1):
    dx, dy, pk = phase_shift(gra[i], gra[i + 1])
    shifts.append((dx, dy)); peaks.append(pk)
shifts = np.array(shifts); peaks = np.array(peaks)
print(f"shift px: median |d| {np.median(np.linalg.norm(shifts, axis=1)):.1f} "
      f"peak corr median {np.median(peaks):.3f} min {peaks.min():.3f}")

# Camera ground positions: content shift s_px means camera moved by -Minv@s
# in world (content appears to move opposite the camera).
cam = [np.zeros(2)]
for dx, dy in shifts:
    step = -Minv @ np.array([dx, dy])
    cam.append(cam[-1] + step)
cam = np.array(cam)
print("camera path extent m:", np.ptp(cam, axis=0).round(1))

# Ground canvas: cover all camera positions + view extents.
imgs = [np.asarray(Image.open(f).convert("RGB"), float) for f in files]
H, W = imgs[0].shape[:2]
# view corners in world per frame
def view_corners(c):
    corners = []
    for (px, py) in [(0,0),(W,0),(0,H),(W,H)]:
        corners.append(c + Minv @ np.array([px - W/2, py - H/2]))
    return np.array(corners)
allc = np.vstack([view_corners(c) for c in cam])
lo = allc.min(axis=0) - 2.0
hi = allc.max(axis=0) + 2.0
CW, CH = int((hi[1]-lo[1]) * PX_PER_M * 0.5), int((hi[0]-lo[0]) * PX_PER_M * 0.5)
# canvas in screen-like diamond coords is awkward; use world XZ scaled.
SCALE = 24.0  # canvas px per metre
cw = int((hi[0]-lo[0]) * SCALE) + 4
ch = int((hi[1]-lo[1]) * SCALE) + 4
print("canvas", cw, ch, "world extent", (hi-lo).round(1))
acc = np.zeros((ch, cw, 3)); cnt = np.zeros((ch, cw))
for k, img in enumerate(imgs):
    # warp frame onto ground: for each frame pixel, ground point =
    # cam + Minv @ (px - center). Vectorised inverse is easier: iterate
    # canvas pixels in frame footprint via affine grid.
    ys, xs = np.mgrid[0:ch, 0:cw]
    gx_world = lo[0] + (xs + 0.5) / SCALE
    gz_world = lo[1] + (ys + 0.5) / SCALE
    # screen coords relative to this camera
    rel_x = gx_world - cam[k][0]
    rel_z = gz_world - cam[k][1]
    u = (M[0,0]*rel_x + M[0,1]*rel_z) + W/2
    v = (M[1,0]*rel_x + M[1,1]*rel_z) + H/2
    m = (u >= 0.03 * W) & (u < 0.97 * W) & (v >= 0.10 * H) & (v < 0.82 * H)
    if not m.any():
        continue
    ui = u[m].astype(int); vi = v[m].astype(int)
    acc[m] += img[vi, ui]
    cnt[m] += 1
mosaic = np.zeros((ch, cw, 3))
has = cnt > 0
mosaic[has] = acc[has] / cnt[has, None]
coverage = float(has.mean())
print(f"coverage {coverage:.3f} mean views/cell {cnt[has].mean() if has.any() else 0:.1f}")
out = OUT or (FRAMES.parent / "ortho_mosaic.png")
Image.fromarray(np.clip(mosaic, 0, 255).astype(np.uint8)).save(out)
print("mosaic ->", out)
json.dump({
    "model": "ortho-dimetric-2:1",
    "px_per_m": PX_PER_M,
    "cameras_world_xz": cam.tolist(),
    "shifts_px": shifts.tolist(),
    "peak_corr_median": float(np.median(peaks)),
    "coverage": coverage,
    "world_extent_m": (hi - lo).tolist(),
}, open(FRAMES.parent / "ortho_cameras.json", "w"), indent=1)
print("cameras ->", FRAMES.parent / "ortho_cameras.json")
