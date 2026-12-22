#!/usr/bin/env python3
"""One view: the room through a holographic aperture.

The reconstruction comes from the Fourier plate window, so the aperture is
physical: a small window blurs the world. Fine fringes are phase-locked to the
room's depth, so they bend around the forms instead of sitting on top as a
separate plate. As the aperture opens, the world sharpens and the fringes
fade; as it closes, the world dissolves back into the interference.

This is a holographic interferogram visualization of the rendered room, not a
quantum simulation. No text. 24 s. 1920x1080.
"""
import importlib.util
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("hologram_cut", ROOT / "scripts/hologram_cut.py")
h = importlib.util.module_from_spec(spec)
spec.loader.exec_module(h)

OW, OH = 1920, 1080
OUT = ROOT / "out/1038_hologram_inline.mp4"
FPS = 24
SECONDS = 24

rgb, w2, spectrum, _plate, room_full, _centre = h.load()
depth = np.fromfile(ROOT / "out/1024_light_flight_depth.bin", dtype="<f4").reshape(720, 1280)
depth = np.asarray(
    Image.fromarray(depth, mode="F").resize((OW, OH), Image.BILINEAR), dtype=np.float32
)
depth = np.nan_to_num(depth, nan=0.0, posinf=0.0, neginf=0.0)
yy, xx = np.mgrid[0:OH, 0:OW]


def sigma_at(seconds: float) -> float:
    if seconds < 2.5:
        return 0.045
    if seconds < 12.0:
        k = (seconds - 2.5) / 9.5
        return 0.045 * (0.50 / 0.045) ** k
    if seconds < 16.0:
        return 0.50
    if seconds < 22.0:
        k = (seconds - 16.0) / 6.0
        return 0.50 * (0.045 / 0.50) ** k
    return 0.045


def frame_at(seconds: float) -> np.ndarray:
    sigma = sigma_at(seconds)
    rec, _win = h.reconstruct(spectrum, w2, sigma)
    base = np.asarray(
        Image.fromarray((rec * 255.0).astype(np.uint8)).resize((OW, OH), Image.LANCZOS),
        dtype=np.float32,
    )
    enfold = float(np.clip((0.50 - sigma) / (0.50 - 0.045), 0.0, 1.0))
    contrast = 0.08 + 0.34 * enfold
    phase = 2.0 * np.pi * (xx / 11.0 + yy / 15.0) + depth * 0.55 + 0.45 * seconds
    fr = 0.5 + 0.5 * np.cos(phase + 0.12)
    fg = 0.5 + 0.5 * np.cos(phase)
    fb = 0.5 + 0.5 * np.cos(phase - 0.12)
    mod = np.stack([fr, fg, fb], axis=-1)
    out = base * (1.0 - contrast + contrast * mod)
    out += mod * (contrast * 9.0)
    return np.clip(out, 0.0, 255.0).astype(np.uint8)


def main() -> None:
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
        proc.stdin.write(frame_at(index / FPS).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {OUT} ({SECONDS}s, {FPS} fps, no text)")


if __name__ == "__main__":
    main()
