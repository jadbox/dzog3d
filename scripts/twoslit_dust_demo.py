#!/usr/bin/env python3
"""Two-slit chamber with a volumetric guided-dust medium.

A side view of the chamber: the slit wall on the right, the screen on the
left, and a continuous 3D dust density between them. The dust is the guided
Bohmian ensemble: each streamline is splatted into a (z, y) density, and the
camera ray-marches that density with a slab profile in x. The screen carries
the warm fringe histogram of the guided endpoints.

This is a pilot-wave visualization, not a quantum simulation. It is the
starting point for the engine port; the volumetric density is a real 3D
field, not a screen-space texture.
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "out/1042_twoslit_dust.mp4"
VW, VH = 480, 270
OW, OH = 1280, 720
FPS = 24
SECONDS = 12
SEP, K = 2.0, 3.0
Z_FIELD_MAX = 9.5


def psi(z, y):
    re = im = 0.0
    for sy in (-0.5 * SEP, 0.5 * SEP):
        dz = z
        dy = y - sy
        r = max((dz * dz + dy * dy) ** 0.5, 1.0e-6)
        amp = 1.0 / (r ** 0.5)
        re += np.cos(K * r) * amp
        im += np.sin(K * r) * amp
    return re, im


def phase(z, y):
    re, im = psi(z, y)
    return np.arctan2(im, re)


def wrap(d):
    while d > np.pi:
        d -= 2.0 * np.pi
    while d <= -np.pi:
        d += 2.0 * np.pi
    return d


def guidance(z, y, h=0.02):
    dz = wrap(phase(z + h, y) - phase(z - h, y)) / (2.0 * h)
    dy = wrap(phase(z, y + h) - phase(z, y - h)) / (2.0 * h)
    return dz, dy


def advect(z0, y0):
    z, y = z0, y0
    path = [(z, y)]
    dt = 0.02
    while z < Z_FIELD_MAX:
        vz, vy = guidance(z, y)
        zm = z + vz * dt * 0.5
        ym = y + vy * dt * 0.5
        vmz, vmy = guidance(zm, ym)
        z += vmz * dt
        y += vmy * dt
        path.append((z, y))
        if vmz <= 0.0:
            break
    return path


def build_paths():
    # Start at the two slit mouths, not downstream: the viewer must see the
    # two streams emerge and interfere. A small spread keeps the phase
    # singularity from pinning every path to the slit centre.
    rng = np.random.default_rng(7)
    paths = []
    for slit in (-1.0, 1.0):
        for _ in range(320):
            y0 = slit + rng.normal(0.0, 0.75)
            path = advect(1.2, float(y0))
            if max(abs(q[1]) for q in path) <= 2.4:
                paths.append(path)
    finals = np.array([p[-1][1] for p in paths])
    return paths, finals


def density_frame(paths, finals, seconds):
    ny, nz = 256, 512
    density = np.zeros((ny, nz), dtype=np.float32)
    z_front = 1.2 + (seconds / SECONDS) * (9.5 - 1.2)
    for path in paths:
        for i in range(len(path) - 1):
            z0, y0 = path[i]
            z1, y1 = path[i + 1]
            steps = max(1, int(abs(z1 - z0) / 0.06))
            for s in range(steps + 1):
                u = s / steps
                zf = z0 + (z1 - z0) * u
                z = zf
                if z > z_front:
                    continue
                y = y0 + (y1 - y0) * u + 2.0
                if not (0.0 <= y <= 4.0):
                    continue
                yi = int(y / 4.0 * (ny - 1))
                zi = int(z / 10.0 * (nz - 1))
                front = 0.35 + 1.8 * np.exp(-((z - z_front) / 0.12) ** 2)
                for dy in (-1, 0, 1):
                    for dz in (-1, 0, 1):
                        yy = yi + dy
                        zz = zi + dz
                        if 0 <= yy < ny and 0 <= zz < nz:
                            density[yy, zz] += front / (1.0 + abs(dy) + abs(dz))
    # Smooth the splatted trajectories into a medium.
    for _ in range(2):
        density = (density
                   + np.roll(density, 1, 0) + np.roll(density, -1, 0)
                   + np.roll(density, 1, 1) + np.roll(density, -1, 1)) / 5.0
    # The screen carries the two-slit intensity, the explicate fringe
    # pattern. The guided paths are the beables; the screen is the field's
    # own probability density at the receiver.
    screen = np.zeros(ny, dtype=np.float32)
    for yi in range(ny):
        y = (yi + 0.5) / ny * 4.0 - 2.0
        re, im = psi(9.5, y)
        screen[yi] = re * re + im * im
    screen /= max(screen.max(), 1.0)
    return density, screen, z_front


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


def sample_density(density, x, y, z):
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


def render(paths, finals, seconds, cam, rays):
    density, screen, z_front = density_frame(paths, finals, seconds)
    acc = np.zeros((VH, VW), dtype=np.float32)
    warm = np.zeros((VH, VW), dtype=np.float32)
    for step in range(26):
        t = 0.3 + step * 0.26
        p = cam[None, None, :] + rays * t
        x, y, z = p[..., 0], p[..., 1], p[..., 2]
        valid = (x >= -2.0) & (x <= 3.0) & (z >= 0.2) & (z <= 9.5) & (y >= 0.0) & (y <= 4.0)
        if not valid.any():
            continue
        d = sample_density(density, x, y, z)
        slab = np.exp(-(x / 0.7) ** 2)
        e = d * slab * 0.09
        acc += np.where(valid, e, 0.0)
        # Warm screen marks near the left wall.
        screen_band = np.exp(-((z - 9.45) / 0.18) ** 2)
        warm += np.where(valid, screen_band * slab * 0.035, 0.0)
    image = np.zeros((VH, VW, 3), dtype=np.float32)
    image[:] = [4, 7, 11]
    image[..., 0] += acc * 160.0
    image[..., 1] += acc * 320.0
    image[..., 2] += acc * 400.0
    image[..., 0] += warm * 220.0
    image[..., 1] += warm * 140.0
    image[..., 2] += warm * 60.0
    # Chamber edges and the slit wall: simple side-view lines.
    pil = Image.fromarray(np.clip(image, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(pil, "RGBA")
    # Chamber floor and ceiling.
    for y in (0.0, 4.0):
        py = int((1.0 - (y - 2.0) / 4.0) * VH)
        draw.line([(0, py), (VW, py)], fill=(45, 75, 95, 90), width=1)
    # The barrier at z=9.3, with two slit gaps at y=1 and y=3.
    x_bar = int(0.5 * VW + (1.2 - 5.0) / 5.0 * 0.5 * VW)
    for y0, y1 in [(0.0, 0.72), (1.28, 2.72), (3.28, 4.0)]:
        py0 = int((1.0 - (y0 - 2.0) / 4.0) * VH)
        py1 = int((1.0 - (y1 - 2.0) / 4.0) * VH)
        draw.line([(x_bar, py0), (x_bar, py1)], fill=(180, 220, 245, 190), width=3)
    # The screen at z=0.2: the fringe histogram is a vertical strip of bars.
    x_screen = int(0.5 * VW + (9.45 - 5.0) / 5.0 * 0.5 * VW)
    screen_reveal = float(np.clip((seconds / SECONDS - 0.72) / 0.28, 0.0, 1.0))
    for yi, value in enumerate(screen):
        y = (yi + 0.5) / len(screen) * 4.0
        py = int((1.0 - (y - 2.0) / 4.0) * VH)
        if value * screen_reveal < 0.03:
            continue
        width = max(2, int(70 * value * screen_reveal))
        draw.rectangle(
            [x_screen - width, py, x_screen, py + 1],
            fill=(255, 170, 90, int((230 * value + 20) * screen_reveal)),
        )
    pil = pil.resize((OW, OH), Image.LANCZOS)
    return np.asarray(pil)


def main():
    paths, finals = build_paths()
    cam, rays = camera_rays()
    frames = FPS * SECONDS
    if "--still" in sys.argv:
        index = sys.argv.index("--still")
        seconds = float(sys.argv[index + 1])
        path = Path(sys.argv[index + 2])
        Image.fromarray(render(paths, finals, seconds, cam, rays)).save(path)
        print(f"wrote {path}")
        return
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{OW}x{OH}", "-r", str(FPS), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(OUT),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for i in range(frames):
        proc.stdin.write(render(paths, finals, i / FPS, cam, rays).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {OUT} ({SECONDS}s, {FPS} fps, no text)")


if __name__ == "__main__":
    main()
