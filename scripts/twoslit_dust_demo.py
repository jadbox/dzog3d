#!/usr/bin/env python3
"""Two-slit chamber with a smooth volumetric field medium.

Side view: a thick slit wall on the left, a screen on the right, and a
continuous 3D medium between them. The medium's density is the two-slit wave
intensity, so the chamber shows the field's form rather than a mesh of
trajectories. The screen carries the same intensity as warm fringes. The
one-slit mode removes one source; the fringes disappear.

This is a pilot-wave visualization, not a quantum simulation. The engine port
needs a depth-aware density composite; the prototype uses a Python volumetric
ray march.

Usage:
  ./twodemo.sh                 # two-slit, 12 s MP4
  ./twodemo.sh --one-slit      # one-slit control
  ./twodemo.sh --still 8 out.png
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT_TWO = ROOT / "out/1042_twoslit_dust.mp4"
OUT_ONE = ROOT / "out/1043_twoslit_one_slit.mp4"
VW, VH = 480, 270
OW, OH = 1280, 720
FPS = 24
SECONDS = 12
K = 18.0
SEP = 2.0


def wave_density(seconds, one_slit=False):
    ny, nz = 256, 512
    y = np.linspace(0.0, 4.0, ny, dtype=np.float32)
    z = np.linspace(0.0, 10.0, nz, dtype=np.float32)
    zz, yy = np.meshgrid(z, y)
    yf = yy - 2.0
    sources = (0.0,) if one_slit else (-0.5 * SEP, 0.5 * SEP)
    re = np.zeros_like(zz)
    im = np.zeros_like(zz)
    for sy in sources:
        r = np.sqrt(zz * zz + (yf - sy) ** 2) + 1.0e-6
        amp = 1.0 / np.sqrt(r)
        re += np.cos(K * r) * amp
        im += np.sin(K * r) * amp
    intensity = re * re + im * im
    inside = zz >= 1.2
    intensity /= max(float(intensity[inside].max()), 1.0e-9)
    intensity = np.clip(intensity, 0.0, 1.0) ** 0.62
    z_front = 1.2 + (seconds / SECONDS) * (9.5 - 1.2)
    reveal = 1.0 / (1.0 + np.exp((zz - z_front) / 0.10))
    density = intensity * reveal
    screen = intensity[-1, :].copy()
    screen /= max(float(screen.max()), 1.0e-9)
    return density, screen


def camera_rays():
    cam = np.array([4.0, 2.0, 5.0], dtype=np.float32)
    target = np.array([0.0, 2.0, 5.0], dtype=np.float32)
    f = target - cam
    f /= np.linalg.norm(f)
    right = np.array([0.0, 0.0, 1.0], dtype=np.float32)
    up = np.cross(f, right)
    tan = np.tan(np.radians(55.0) * 0.5)
    aspect = VW / VH
    yy, xx = np.mgrid[0:VH, 0:VW]
    sx = (2.0 * (xx + 0.5) / VW - 1.0) * aspect * tan
    sy = (1.0 - 2.0 * (yy + 0.5) / VH) * tan
    rays = f[None, None, :] + right[None, None, :] * sx[..., None] + up[None, None, :] * sy[..., None]
    rays /= np.linalg.norm(rays, axis=-1, keepdims=True)
    return cam, rays


def sample_density(density, y, z):
    ny, nz = density.shape
    fy = np.clip(y / 4.0 * (ny - 1), 0, ny - 1.001)
    fz = np.clip(z / 10.0 * (nz - 1), 0, nz - 1.001)
    y0 = fy.astype(np.int32)
    z0 = fz.astype(np.int32)
    ty = fy - y0
    tz = fz - z0
    d00 = density[y0, z0]
    d01 = density[y0, z0 + 1]
    d10 = density[y0 + 1, z0]
    d11 = density[y0 + 1, z0 + 1]
    return (d00 * (1 - tz) + d01 * tz) * (1 - ty) + (d10 * (1 - tz) + d11 * tz) * ty


def render(seconds, one_slit, cam, rays):
    density, screen = wave_density(seconds, one_slit)
    acc = np.zeros((VH, VW), dtype=np.float32)
    for step in range(26):
        t = 0.3 + step * 0.26
        p = cam[None, None, :] + rays * t
        x, y, z = p[..., 0], p[..., 1], p[..., 2]
        valid = (x >= -2.0) & (x <= 3.0) & (z >= 1.2) & (z <= 9.5) & (y >= 0.0) & (y <= 4.0)
        if not valid.any():
            continue
        d = sample_density(density, y, z)
        slab = np.exp(-(x / 0.7) ** 2)
        acc += np.where(valid, d * slab * 0.16, 0.0)
    image = np.zeros((VH, VW, 3), dtype=np.float32)
    image[:] = [4, 7, 11]
    image[..., 0] += acc * 90.0
    image[..., 1] += acc * 200.0
    image[..., 2] += acc * 260.0
    pil = Image.fromarray(np.clip(image, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(pil, "RGBA")
    # Chamber floor and ceiling.
    for y in (0.0, 4.0):
        py = int((1.0 - y / 4.0) * VH)
        draw.line([(0, py), (VW, py)], fill=(45, 75, 95, 90), width=1)
    # Slit wall on the left: a thick dark wall with two bright apertures.
    x_wall = int(0.5 * VW + (1.2 - 5.0) / 5.0 * 0.5 * VW)
    for y0, y1 in [(0.0, 0.72), (1.28, 2.72), (3.28, 4.0)]:
        py0 = int((1.0 - y0 / 4.0) * VH)
        py1 = int((1.0 - y1 / 4.0) * VH)
        top, bottom = min(py0, py1), max(py0, py1)
        draw.rectangle([x_wall - 7, top, x_wall + 2, bottom], fill=(9, 13, 18, 255))
        draw.line([(x_wall + 2, top), (x_wall + 2, bottom)], fill=(90, 120, 145, 150), width=1)
    for y in (1.0, 3.0):
        py = int((1.0 - y / 4.0) * VH)
        draw.rectangle([x_wall - 7, py - 5, x_wall + 2, py + 5], fill=(160, 230, 255, 220))
    # Screen on the right: a dark panel with the intensity fringes.
    x_screen = int(0.5 * VW + (9.45 - 5.0) / 5.0 * 0.5 * VW)
    draw.rectangle([x_screen - 8, 0, x_screen + 2, VH], fill=(7, 10, 14, 255))
    reveal = float(np.clip((seconds / SECONDS - 0.70) / 0.30, 0.0, 1.0))
    for yi, value in enumerate(screen):
        y = (yi + 0.5) / len(screen) * 4.0
        py = int((1.0 - y / 4.0) * VH)
        if value * reveal < 0.03:
            continue
        width = max(2, int(105 * value * reveal))
        draw.rectangle(
            [x_screen - width, py, x_screen, py + 1],
            fill=(255, 170, 90, int((235 * value + 20) * reveal)),
        )
    # A soft source glow just outside the slit wall.
    draw.ellipse([x_wall - 30, VH // 2 - 10, x_wall - 18, VH // 2 + 10], fill=(120, 190, 255, 70))
    pil = pil.resize((OW, OH), Image.LANCZOS)
    return np.asarray(pil)


def main():
    one_slit = "--one-slit" in sys.argv
    out = OUT_ONE if one_slit else OUT_TWO
    cam, rays = camera_rays()
    if "--still" in sys.argv:
        index = sys.argv.index("--still")
        seconds = float(sys.argv[index + 1])
        path = Path(sys.argv[index + 2])
        Image.fromarray(render(seconds, one_slit, cam, rays)).save(path)
        print(f"wrote {path}")
        return
    frames = FPS * SECONDS
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{OW}x{OH}", "-r", str(FPS), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(out),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for i in range(frames):
        proc.stdin.write(render(i / FPS, one_slit, cam, rays).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {out} ({SECONDS}s, {FPS} fps, no text)")
    if one_slit:
        print("mode: one slit")


if __name__ == "__main__":
    main()
