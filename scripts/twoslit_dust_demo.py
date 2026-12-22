#!/usr/bin/env python3
"""Two-slit chamber: two slits, one slit, and which-path detection.

A side-view chamber with a smooth volumetric wave-intensity medium. The slit
wall is explicit, so the one-slit state really has one aperture. The final
state adds a which-path detector at the slits: the coherent cross term is
removed, and the screen becomes the incoherent sum of two single-slit
envelopes — particle-like, no fringes.

This is a pilot-wave/optics visualization, not a quantum simulation.

Usage:
  ./twodemo.sh                 # 18 s MP4 to out/1044_twoslit_toggle.mp4
  ./twodemo.sh --still 8 out.png
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "out/1044_twoslit_toggle.mp4"
VW, VH = 480, 270
OW, OH = 1280, 720
FPS = 24
SECONDS = 18
K = 18.0
SEP = 2.0
SLIT_LOW = 1.0
SLIT_HIGH = 3.0


def field(sources, coherent=True):
    ny, nz = 256, 512
    y = np.linspace(0.0, 4.0, ny, dtype=np.float32)
    z = np.linspace(0.0, 10.0, nz, dtype=np.float32)
    zz, yy = np.meshgrid(z, y)
    yf = yy - 2.0
    if coherent:
        re = np.zeros_like(zz)
        im = np.zeros_like(zz)
        for sy in sources:
            r = np.sqrt(zz * zz + (yf - sy) ** 2) + 1.0e-6
            amp = 1.0 / np.sqrt(r)
            re += np.cos(K * r) * amp
            im += np.sin(K * r) * amp
        intensity = re * re + im * im
    else:
        intensity = np.zeros_like(zz)
        for sy in sources:
            r = np.sqrt(zz * zz + (yf - sy) ** 2) + 1.0e-6
            intensity += 1.0 / r
    inside = zz >= 1.2
    intensity /= max(float(intensity[inside].max()), 1.0e-9)
    intensity = np.clip(intensity, 0.0, 1.0) ** 0.62
    screen = intensity[-1, :].copy()
    screen /= max(float(screen.max()), 1.0e-9)
    return intensity, screen


def weights(seconds):
    if seconds < 5.5:
        return 1.0, 0.0, 0.0
    if seconds < 6.5:
        k = (seconds - 5.5) / 1.0
        return 1.0 - k, k, 0.0
    if seconds < 11.5:
        return 0.0, 1.0, 0.0
    if seconds < 12.5:
        k = (seconds - 11.5) / 1.0
        return 0.0, 1.0 - k, k
    return 0.0, 0.0, 1.0


def wall_state(seconds):
    w2, w1, ww = weights(seconds)
    open_low = w2 + ww
    open_high = w1 + w2 + ww
    detector = ww
    return open_low, open_high, detector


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


def render(seconds, fields, cam, rays):
    i_two, s_two = fields["two"]
    i_one, s_one = fields["one"]
    i_which, s_which = fields["which"]
    w2, w1, ww = weights(seconds)
    density = i_two * w2 + i_one * w1 + i_which * ww
    screen = s_two * w2 + s_one * w1 + s_which * ww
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
    for y in (0.0, 4.0):
        py = int((1.0 - y / 4.0) * VH)
        draw.line([(0, py), (VW, py)], fill=(45, 75, 95, 90), width=1)
    open_low, open_high, detector = wall_state(seconds)
    x_wall = int(0.5 * VW + (1.2 - 5.0) / 5.0 * 0.5 * VW)
    # The wall is dark; the apertures are lit only while open.
    draw.rectangle([x_wall - 7, 0, x_wall + 2, VH], fill=(9, 13, 18, 255))
    for y, opening in [(SLIT_LOW, open_low), (SLIT_HIGH, open_high)]:
        py = int((1.0 - y / 4.0) * VH)
        if opening > 0.05:
            draw.rectangle(
                [x_wall - 7, py - 5, x_wall + 2, py + 5],
                fill=(150, 225, 255, int(240 * opening)),
            )
        draw.line([(x_wall + 2, py - 5), (x_wall + 2, py + 5)], fill=(90, 120, 145, 120), width=1)
        if detector > 0.05:
            # A small lens ring at the slit: the which-path detector.
            draw.ellipse(
                [x_wall - 16, py - 9, x_wall + 6, py + 9],
                outline=(255, 205, 120, int(230 * detector)),
                width=2,
            )
            draw.ellipse(
                [x_wall - 4, py - 4, x_wall + 4, py + 4],
                fill=(255, 220, 150, int(120 * detector)),
            )
    # Source glow behind the wall.
    for y, opening in [(SLIT_LOW, open_low), (SLIT_HIGH, open_high)]:
        if opening < 0.1:
            continue
        py = int((1.0 - y / 4.0) * VH)
        draw.ellipse(
            [x_wall - 34, py - 10, x_wall - 22, py + 10],
            fill=(120, 190, 255, int(80 * opening)),
        )
    x_screen = int(0.5 * VW + (9.45 - 5.0) / 5.0 * 0.5 * VW)
    # Which-path particles: individual tracks through one slit or the other.
    # The medium behind them is the incoherent sum, so the fringes are gone.
    if detector > 0.05:
        x_source = x_wall - 28
        py_source = VH // 2
        for y_slit in (SLIT_LOW, SLIT_HIGH):
            py_slit = int((1.0 - y_slit / 4.0) * VH)
            for j in range(4):
                y_land = y_slit + (j - 1.5) * 0.22
                py_land = int((1.0 - y_land / 4.0) * VH)
                alpha = int(190 * detector)
                draw.line(
                    [(x_source, py_source), (x_wall, py_slit)],
                    fill=(255, 210, 140, alpha),
                    width=1,
                )
                draw.line(
                    [(x_wall, py_slit), (x_screen, py_land)],
                    fill=(255, 210, 140, alpha),
                    width=1,
                )
                draw.ellipse(
                    [x_screen - 3, py_land - 3, x_screen + 3, py_land + 3],
                    fill=(255, 235, 190, alpha),
                )
    # Screen: warm intensity fringes.
    x_screen = int(0.5 * VW + (9.45 - 5.0) / 5.0 * 0.5 * VW)
    draw.rectangle([x_screen - 8, 0, x_screen + 2, VH], fill=(7, 10, 14, 255))
    reveal = float(np.clip((seconds - 2.0) / 1.0, 0.0, 1.0))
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
    pil = pil.resize((OW, OH), Image.LANCZOS)
    return np.asarray(pil)


def main():
    fields = {
        "two": field((-0.5 * SEP, 0.5 * SEP), coherent=True),
        "one": field((0.5 * SEP,), coherent=True),
        "which": field((-0.5 * SEP, 0.5 * SEP), coherent=False),
    }
    cam, rays = camera_rays()
    if "--still" in sys.argv:
        index = sys.argv.index("--still")
        seconds = float(sys.argv[index + 1])
        path = Path(sys.argv[index + 2])
        Image.fromarray(render(seconds, fields, cam, rays)).save(path)
        print(f"wrote {path}")
        return
    frames = FPS * SECONDS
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
        proc.stdin.write(render(i / FPS, fields, cam, rays).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {OUT} ({SECONDS}s, {FPS} fps, no text)")


if __name__ == "__main__":
    main()
