#!/usr/bin/env python3
"""The level unfolds from its depth field.

The room's visible depth contours are warped by a smooth field. The warp
settles; the contours become the room's geometry; the colors fill in; then
1046's light arrives. This is a level-first cut: the geometry itself emerges
from the implicate field, not a light ramp.

The contour field is a representation of the level's depth order, not a
quantum simulation. 24 s, 1920x1080, no text.
"""
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
DEPTH = ROOT / "out/1024_light_flight_depth.bin"
STEADY = ROOT / "out/1024_light_flight_steady.png"
AMBIENT = ROOT / "out/1046_ambient_frame.png"
OUT = ROOT / "out/1048_level_unfold.mp4"
TMP = Path("/tmp/opencode/level_unfold")
SW, SH = 1280, 720
OW, OH = 1920, 1080
FPS = 24
CONTOUR_SECONDS = 11


def smoothstep(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3.0 - 2.0 * x)


def bilinear(a, x, y):
    x0 = np.clip(x.astype(np.int32), 0, SW - 2)
    y0 = np.clip(y.astype(np.int32), 0, SH - 2)
    fx = np.clip(x - x0, 0.0, 1.0)
    fy = np.clip(y - y0, 0.0, 1.0)
    return (
        a[y0, x0] * (1 - fx) * (1 - fy)
        + a[y0, x0 + 1] * fx * (1 - fy)
        + a[y0 + 1, x0] * (1 - fx) * fy
        + a[y0 + 1, x0 + 1] * fx * fy
    )


def main() -> None:
    depth = np.fromfile(DEPTH, dtype="<f4").reshape(SH, SW)
    depth = np.nan_to_num(depth, nan=0.0, posinf=0.0, neginf=0.0)
    steady = np.asarray(
        Image.open(STEADY).convert("RGB").resize((SW, SH), Image.LANCZOS),
        dtype=np.float32,
    ) / 255.0
    ambient = steady * 0.10
    ambient = np.asarray(
        Image.fromarray((ambient * 255).astype(np.uint8)).resize((OW, OH), Image.LANCZOS),
        dtype=np.float32,
    )
    yy, xx = np.mgrid[0:SH, 0:SW].astype(np.float32)
    TMP.mkdir(parents=True, exist_ok=True)
    frames = FPS * CONTOUR_SECONDS
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{OW}x{OH}", "-r", str(FPS), "-i", "-",
        "-c:v", "libsvtav1", "-preset", "8", "-crf", "32", "-pix_fmt", "yuv420p",
        str(TMP / "contour.mp4"),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for index in range(frames):
        t = index / FPS
        settle = float(smoothstep((t - 2.0) / 7.0))
        color = float(smoothstep((t - 6.0) / 4.0))
        blend = float(smoothstep((t - 10.0) / 1.0))
        amp = 40.0 * (1.0 - settle)
        dx = amp * np.sin(yy * 0.045 + xx * 0.018 + 1.3) * np.sin(xx * 0.022 + 0.7)
        dy = amp * np.cos(xx * 0.040 + yy * 0.015 + 0.4) * np.cos(yy * 0.025 + 1.1)
        warped = bilinear(depth, xx + dx, yy + dy)
        valid = (warped > 0.1) & (warped < 50.0)
        phase = warped / 0.55
        band = np.exp(-((phase - np.round(phase)) / 0.13) ** 2)
        band = np.where(valid, band, 0.0)
        band = np.asarray(
            Image.fromarray((band * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.8)),
            dtype=np.float32,
        ) / 255.0
        depth_t = np.clip((warped - 10.0) / 10.0, 0.0, 1.0)
        cyan = np.stack(
            [0.12 + 0.55 * depth_t, 0.45 + 0.35 * depth_t, 0.85 + 0.15 * depth_t],
            axis=-1,
        )
        line = cyan * (1.0 - color) + steady * color
        image = band[..., None] * line
        image = np.asarray(
            Image.fromarray((np.clip(image, 0, 1) * 255).astype(np.uint8)).resize(
                (OW, OH), Image.LANCZOS
            ),
            dtype=np.float32,
        )
        image = image * (1.0 - blend) + ambient * blend
        proc.stdin.write(np.clip(image, 0, 255).astype(np.uint8).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("contour ffmpeg failed")
    print(f"wrote {TMP / 'contour.mp4'} ({CONTOUR_SECONDS}s)")

    # Join the level-first contour act to 1046's light: ambient -> flash/wave ->
    # steady/return. The contour act ends on the ambient whole room.
    segments = [
        str(TMP / "contour.mp4"),
        f"file '{ROOT / 'out/1046_implicate_ambient.mp4'}'",
    ]
    # The 1046 segment is trimmed in a second pass below.
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-i", str(TMP / "contour.mp4"),
        "-i", str(ROOT / "out/1046_implicate_ambient.mp4"),
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-filter_complex",
        "[1:v]trim=4:10,setpts=PTS-STARTPTS[a];"
        "[1:v]trim=10:14,setpts=PTS-STARTPTS[b];"
        "[1:v]trim=20:23,setpts=PTS-STARTPTS[c];"
        "[0:v][a][b][c]concat=n=4:v=1:a=0[v]",
        "-map", "[v]", "-map", "2:a", "-shortest",
        "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(OUT),
    ]
    subprocess.run(cmd, check=True)
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
