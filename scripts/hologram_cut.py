#!/usr/bin/env python3
"""The room as a Fourier hologram: the whole in each part.

The rendered room is transformed to its Fourier plate. A shrinking Gaussian
window on the plate reconstructs the whole room, blurred but present; the
window expands and the room sharpens. This is scalar Fourier optics, not a
quantum simulation: it is the book's holographic illustration of the
implicate order, computed from the engine's own steady frame.

No text. 24 s. 1920x1080.
"""
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
STEADY = ROOT / "out/1024_light_flight_steady.png"
OUT = ROOT / "out/1036_hologram_room.mp4"
W, H = 960, 540
OW, OH = 1920, 1080
FPS = 24
SECONDS = 24


def taper(n: int, frac: float = 0.12) -> np.ndarray:
    w = np.ones(n, dtype=np.float32)
    k = max(2, int(n * frac))
    edge = np.sin(np.linspace(0.0, np.pi / 2.0, k, dtype=np.float32)) ** 2
    w[:k] = edge
    w[-k:] = edge[::-1]
    return w


def load():
    room = Image.open(STEADY).convert("RGB").resize((W, H), Image.LANCZOS)
    rgb = np.asarray(room).astype(np.float32) / 255.0
    w2 = np.outer(taper(H), taper(W)).astype(np.float32)
    spectrum = np.fft.fftshift(np.fft.fft2(rgb * w2[..., None], axes=(0, 1)), axes=(0, 1))
    luma = 0.2126 * spectrum[..., 0] + 0.7152 * spectrum[..., 1] + 0.0722 * spectrum[..., 2]
    yy, xx = np.mgrid[0:H, 0:W]
    cy, cx = H / 2.0, W / 2.0
    radius = np.hypot(xx - cx, yy - cy)
    magnitude = np.log1p(np.abs(luma) * (1.0 + radius / 45.0))
    phase = np.angle(luma)
    hsv = np.zeros((H, W, 3), dtype=np.float32)
    hsv[..., 0] = 0.52 + 0.10 * np.sin(phase)
    hsv[..., 1] = 0.38
    hsv[..., 2] = np.clip((magnitude / magnitude.max()) ** 0.30, 0.0, 1.0)
    plate = np.asarray(
        Image.fromarray((hsv * 255.0).astype(np.uint8), "HSV").convert("RGB"),
        dtype=np.float32,
    ) / 255.0
    plate = np.asarray(
        Image.fromarray((plate * 255.0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.5)),
        dtype=np.float32,
    ) / 255.0
    vignette = np.clip(1.0 - 0.30 * np.hypot((xx - cx) / cx, (yy - cy) / cy), 0.0, 1.0)
    plate *= vignette[..., None]
    room_full = np.asarray(
        Image.open(STEADY).convert("RGB").resize((OW, OH), Image.LANCZOS),
        dtype=np.float32,
    )
    return rgb, w2, spectrum, plate, room_full, (cx, cy)


def window(sigma: float, shape=(H, W)):
    h, w = shape
    yy, xx = np.mgrid[0:h, 0:w]
    cy, cx = h / 2.0, w / 2.0
    sx, sy = sigma * w, sigma * h
    return np.exp(-(((xx - cx) / sx) ** 2 + ((yy - cy) / sy) ** 2) * 0.5).astype(np.float32)


def reconstruct(spectrum, w2, sigma):
    win = window(sigma)
    rec = np.abs(
        np.fft.ifft2(np.fft.ifftshift(spectrum * win[..., None], axes=(0, 1)), axes=(0, 1))
    )
    rec /= np.maximum(w2[..., None], 0.15)
    ref = np.percentile(rec[..., 1], 99.5)
    return np.clip(rec / max(ref, 1.0e-6) * 0.9, 0.0, 1.0), win


def split_frame(plate, rec, win, sigma, cx, cy):
    canvas = np.zeros((OH, OW, 3), dtype=np.uint8)
    canvas[:] = [6, 9, 14]
    dim = plate * 0.55
    plate_win = dim + (plate - dim) * np.clip(win[..., None] * 1.8, 0.0, 1.0)
    left = np.asarray(
        Image.fromarray((plate_win * 255.0).astype(np.uint8)).resize((W, H), Image.LANCZOS)
    )
    right = np.asarray(
        Image.fromarray((rec * 255.0).astype(np.uint8)).resize((W, H), Image.LANCZOS)
    )
    top = (OH - H) // 2
    canvas[top : top + H, 0:W] = left
    canvas[top : top + H, W:OW] = right
    image = Image.fromarray(canvas)
    draw = ImageDraw.Draw(image, "RGBA")
    draw.line([(W - 1, top), (W - 1, top + H)], fill=(80, 120, 150, 120), width=1)
    sx, sy = win.shape[1], win.shape[0]
    x0 = cx / sx * W
    y0 = top + cy / sy * H
    if sigma <= 0.18:
        rx = sigma * 2.2 * W
        ry = sigma * 2.2 * H
        draw.ellipse([x0 - rx, y0 - ry, x0 + rx, y0 + ry], outline=(180, 235, 255, 190), width=2)
    return np.asarray(image)


def sigma_at(seconds):
    if seconds < 6.5:
        return 0.50
    if seconds < 14.5:
        k = (seconds - 6.5) / 8.0
        return 0.50 * (0.045 / 0.50) ** k
    if seconds < 18.0:
        return 0.045
    if seconds < 22.0:
        k = (seconds - 18.0) / 4.0
        return 0.045 * (0.50 / 0.045) ** k
    return 0.50


def blend_at(seconds):
    if seconds < 2.5:
        return 0.0
    if seconds < 4.5:
        return (seconds - 2.5) / 2.0
    if seconds < 22.0:
        return 1.0
    if seconds < 24.0:
        return 1.0 - (seconds - 22.0) / 2.0
    return 0.0


def frame_at(seconds, data):
    rgb, w2, spectrum, plate, room_full, (cx, cy) = data
    sigma = sigma_at(seconds)
    rec, win = reconstruct(spectrum, w2, sigma)
    split = split_frame(plate, rec, win, sigma, cx, cy).astype(np.float32)
    alpha = blend_at(seconds)
    out = room_full * (1.0 - alpha) + split * alpha
    return np.clip(out, 0.0, 255.0).astype(np.uint8)


def main() -> None:
    data = load()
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
    for index in range(frames):
        proc.stdin.write(frame_at(index / FPS, data).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {OUT} ({SECONDS}s, {FPS} fps, no text)")


if __name__ == "__main__":
    main()
