#!/usr/bin/env python3
"""The guided flow ahead of the radiating light.

The base is the real 1031 light-flight cut, so the pulse radiates outward and
the surfaces answer in causal order. The arrival gradient is drawn as a
phase-shifted LIC, visible only ahead of the front. The flow therefore leads
the light and disappears as each surface is lit; on the return it reappears
as the room enfolds.

The flow is a screen-space visualization of the arrival gradient, not a
physical medium. No text. 30 s. 1920x1080.
"""
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BASE = ROOT / "out/1031_light_tof.mp4"
OUT = ROOT / "out/1039_guided_flow_wave.mp4"
OW, OH = 1920, 1080
FPS = 24
SECONDS = 30
MAX_TOF = 13.39


def load_field(path: Path, fill: float) -> np.ndarray:
    raw = np.fromfile(path, dtype="<f4").reshape(720, 1280)
    raw = np.nan_to_num(raw, nan=fill, posinf=fill, neginf=fill)
    return np.asarray(
        Image.fromarray(raw.astype(np.float32), mode="F").resize((OW, OH), Image.BILINEAR),
        dtype=np.float32,
    )


def build_lic():
    tof = load_field(ROOT / "out/1024_light_flight_tof.bin", 1.0e6)
    tof = np.where(tof < 100.0, tof, MAX_TOF)
    depth = load_field(ROOT / "out/1024_light_flight_depth.bin", 0.0)
    valid = (depth > 0.1) & (depth < 50.0)
    gx, gy = np.gradient(tof)
    mag = np.hypot(gx, gy) + 1.0e-6
    gx /= mag
    gy /= mag
    # smooth the direction field a little; the screen gradient is noisy at
    # depth discontinuities.
    def box(a):
        s = np.zeros_like(a)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                s += np.roll(np.roll(a, dy, 0), dx, 1)
        return s / 9.0
    gx = box(gx)
    gy = box(gy)
    n = np.hypot(gx, gy) + 1.0e-6
    gx /= n
    gy /= n
    rng = np.random.default_rng(11)
    noise = rng.random((OH // 4, OW // 4)).astype(np.float32)
    noise = np.asarray(
        Image.fromarray((noise * 255).astype(np.uint8)).resize((OW, OH), Image.BICUBIC),
        dtype=np.float32,
    ) / 255.0
    yy, xx = np.mgrid[0:OH, 0:OW].astype(np.float32)
    a = np.zeros((OH, OW), dtype=np.float32)
    b = np.zeros((OH, OW), dtype=np.float32)
    wsum = np.zeros((OH, OW), dtype=np.float32)
    for s in range(-60, 61, 4):
        sx = np.clip(xx + gx * s, 0, OW - 2)
        sy = np.clip(yy + gy * s, 0, OH - 2)
        x0 = sx.astype(np.int32)
        y0 = sy.astype(np.int32)
        fx = sx - x0
        fy = sy - y0
        sample = (
            noise[y0, x0] * (1 - fx) * (1 - fy)
            + noise[y0, x0 + 1] * fx * (1 - fy)
            + noise[y0 + 1, x0] * (1 - fx) * fy
            + noise[y0 + 1, x0 + 1] * fx * fy
        )
        w = 1.0 / (1.0 + abs(s) * 0.012)
        a += sample * w * np.cos(s * 0.10)
        b += sample * w * np.sin(s * 0.10)
        wsum += w
    a /= wsum
    b /= wsum
    return tof, valid, a, b


def main() -> None:
    tof, valid, a, b = build_lic()
    decoder = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-i", str(BASE), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        stdout=subprocess.PIPE,
    )
    assert decoder.stdout is not None
    encoder = subprocess.Popen(
        [
            "ffmpeg", "-y", "-v", "error",
            "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{OW}x{OH}", "-r", str(FPS), "-i", "-",
            "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
            "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
            "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(OUT),
        ],
        stdin=subprocess.PIPE,
    )
    assert encoder.stdin is not None
    frame_bytes = OW * OH * 3
    frames = FPS * SECONDS
    for index in range(frames):
        raw = decoder.stdout.read(frame_bytes)
        if len(raw) < frame_bytes:
            break
        base = np.frombuffer(raw, dtype=np.uint8).reshape(OH, OW, 3).astype(np.float32)
        seconds = index / FPS
        if seconds < 4.0:
            reveal = 0.0
        elif seconds < 18.0:
            reveal = (seconds - 4.0) / 14.0
        elif seconds < 24.0:
            reveal = 1.0
        elif seconds < 27.0:
            reveal = 1.0 - (seconds - 24.0) / 3.0
        else:
            reveal = 0.0
        wave = reveal * (MAX_TOF + 1.2)
        ahead = np.clip((tof - wave) / 0.55, 0.0, 1.0)
        lic = 0.5 + 0.9 * (a * np.cos(1.4 * seconds) + b * np.sin(1.4 * seconds))
        amount = np.clip(lic, 0.0, 1.0) * valid * ahead
        out = base.copy()
        out[..., 0] += amount * 30.0
        out[..., 1] += amount * 82.0
        out[..., 2] += amount * 128.0
        encoder.stdin.write(np.clip(out, 0, 255).astype(np.uint8).tobytes())
    encoder.stdin.close()
    decoder.stdout.close()
    decoder.wait()
    if encoder.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {OUT} ({SECONDS}s, {FPS} fps, no text)")


if __name__ == "__main__":
    main()
