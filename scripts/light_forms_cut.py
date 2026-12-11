#!/usr/bin/env python3
"""The public cut: the demo3d room's latent forms are filled by a light pulse.

No captions, no end card. One 24 s breath: ghost forms, pulse, steady room,
return to ghost. The source is a warm point; the latent contours are the
engine's own depth edges.
"""
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
STEADY = ROOT / "out/1024_light_flight_steady.png"
DIST = ROOT / "out/1024_light_flight_distance.bin"
DEPTH = ROOT / "out/1024_light_flight_depth.bin"
OUT = ROOT / "out/1029_light_forms.mp4"
W, H = 1920, 1080
FPS = 24
SECONDS = 30


def main() -> None:
    steady = Image.open(STEADY).convert("RGB").resize((W, H), Image.LANCZOS)
    base = np.asarray(steady).astype(np.float32)
    dist = np.fromfile(DIST, dtype="<f4").reshape(720, 1280)
    di = Image.fromarray(np.nan_to_num(dist, nan=1.0e6).astype(np.float32), mode="F")
    dist = np.asarray(di.resize((W, H), Image.BILINEAR), dtype=np.float32)
    finite = np.isfinite(dist) & (dist < 1.0e5)
    max_d = float(dist[finite].max()) if finite.any() else 10.0

    depth = np.fromfile(DEPTH, dtype="<f4").reshape(720, 1280)
    depth = np.where(np.isfinite(depth) & (depth < 1.0e5), depth, 0.0)
    d_img = Image.fromarray(depth.astype(np.float32), mode="F").resize((W, H), Image.BILINEAR)
    depth = np.asarray(d_img, dtype=np.float32)
    gx = np.zeros_like(depth)
    gy = np.zeros_like(depth)
    gx[:, :-1] = np.abs(np.diff(depth, axis=1))
    gy[:-1, :] = np.abs(np.diff(depth, axis=0))
    edge = np.clip((gx + gy) / 0.055, 0.0, 1.0)
    edge = np.asarray(
        Image.fromarray((edge * 255.0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2)),
        dtype=np.float32,
    ) / 255.0

    yy, xx = np.mgrid[0:H, 0:W]
    # The real lamp bulb that emits the pulse, projected from the light-flight
    # camera. It is not a persistent marker; only a brief flash at ignition.
    sx, sy = 182.0, 335.0
    r2 = (xx - sx) ** 2 + (yy - sy) ** 2
    core = np.exp(-r2 / (2.0 * 10.0 * 10.0))
    halo = np.exp(-r2 / (2.0 * 48.0 * 48.0))

    frames = FPS * SECONDS
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(OUT),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for index in range(frames):
        seconds = index / FPS
        # 0-4 ghost, 4-18 pulse, 18-24 steady, 24-27 return, 27-30 ghost.
        if seconds < 4.0:
            reveal = 0.0
            shell_t = 0.0
        elif seconds < 18.0:
            reveal = (seconds - 4.0) / 14.0
            shell_t = reveal
        elif seconds < 24.0:
            reveal = 1.0
            shell_t = 1.0
        elif seconds < 27.0:
            k = (seconds - 24.0) / 3.0
            reveal = 1.0 - k
            shell_t = -1.0
        else:
            reveal = 0.0
            shell_t = 0.0

        if shell_t >= 0.0:
            wave = shell_t * (max_d + 2.0)
            shell = np.exp(-((dist - wave) / 0.45) ** 2)
        else:
            shell = np.zeros_like(dist)
        # A sharper, later front: a surface must not glow globally before the
        # wave reaches it. The only pre-arrival light is the lamp flash.
        arrival = np.clip((reveal * (max_d + 2.0) - dist) / 0.35 + 0.5, 0.0, 1.0)
        arrival = arrival * arrival * (3.0 - 2.0 * arrival)
        ghost = edge * np.clip(1.0 - 0.88 * arrival, 0.0, 1.0)
        ghost = ghost + edge * (0.55 * shell)
        out = base * (arrival[..., None])
        out += base * (0.35 * shell[..., None])
        out[..., 0] += ghost * 36.0
        out[..., 1] += ghost * 82.0
        out[..., 2] += ghost * 118.0
        glow = shell * 55.0
        out[..., 0] += glow / 3.0
        out[..., 1] += glow / 2.0
        out[..., 2] += glow
        # The lamp flashes as the pulse is born, then the steady bulb remains
        # part of the lit room. There is no floating marker.
        flash = 1.8 * np.exp(-((seconds - 4.0) / 0.7) ** 2)
        out[..., 0] += core * flash * 230.0 + halo * flash * 50.0
        out[..., 1] += core * flash * 185.0 + halo * flash * 35.0
        out[..., 2] += core * flash * 120.0 + halo * flash * 18.0
        out = np.clip(out, 0, 255)
        proc.stdin.write(out.astype(np.uint8).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {OUT} ({SECONDS}s, {FPS} fps, no text)")


if __name__ == "__main__":
    main()
