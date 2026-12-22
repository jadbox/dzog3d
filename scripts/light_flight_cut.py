#!/usr/bin/env python3
"""Animate the demo3d light-in-flight probe: the form is revealed by its flux."""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
STEADY = ROOT / "out/1024_light_flight_steady.png"
DIST = ROOT / "out/1024_light_flight_distance.bin"
DEPTH = ROOT / "out/1024_light_flight_depth.bin"
OUT = ROOT / "out/1024_light_flight.mp4"
CLEAN = ROOT / "out/1024_light_flight_clean.mp4"
SANS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
SANSB = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
W, H = 1920, 1080
FPS = 24
SECONDS = 12


def caption_at(seconds: float) -> tuple[str, str]:
    if seconds < 2.5:
        return ("The form is already there, before the light.", "A room is a form. Light is its flux.")
    if seconds < 5.0:
        return ("At light speed, each surface answers when the field reaches it.", "The wavefront reveals the room in causal order.")
    if seconds < 8.0:
        return ("The form decides where the light can go.", "Walls, apertures and glass shape the same flux.")
    return ("The steady image is the seen reality.", "One field. One clock. The whole is inferred.")


def main() -> None:
    clean = "--clean" in sys.argv
    out_path = CLEAN if clean else OUT
    steady = Image.open(STEADY).convert("RGB").resize((W, H), Image.LANCZOS)
    base = np.asarray(steady).astype(np.float32)
    raw = np.fromfile(DIST, dtype="<f4")
    if raw.size != 1280 * 720:
        raise SystemExit(f"distance field has {raw.size} values")
    dist = raw.reshape(720, 1280)
    # Smooth the depth to avoid a single-pixel shell edge.
    d_img = Image.fromarray(np.nan_to_num(dist, nan=1.0e6).astype(np.float32), mode="F")
    d_img = d_img.resize((W, H), Image.BILINEAR)
    dist = np.asarray(d_img, dtype=np.float32)
    depth_raw = np.fromfile(DEPTH, dtype="<f4")
    if depth_raw.size != 1280 * 720:
        raise SystemExit(f"depth field has {depth_raw.size} values")
    depth = depth_raw.reshape(720, 1280)
    depth = np.where(np.isfinite(depth) & (depth < 1.0e5), depth, 0.0)
    di = Image.fromarray(depth.astype(np.float32), mode="F").resize((W, H), Image.BILINEAR)
    depth = np.asarray(di, dtype=np.float32)
    gx = np.zeros_like(depth)
    gy = np.zeros_like(depth)
    gx[:, :-1] = np.abs(np.diff(depth, axis=1))
    gy[:-1, :] = np.abs(np.diff(depth, axis=0))
    edge = np.clip((gx + gy) / 0.055, 0.0, 1.0)
    edge_img = Image.fromarray((edge * 255.0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2))
    edge = np.asarray(edge_img, dtype=np.float32) / 255.0
    finite = np.isfinite(dist) & (dist < 1.0e5)
    max_d = float(dist[finite].max()) if finite.any() else 10.0
    frames = FPS * SECONDS
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(out_path),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for index in range(frames):
        seconds = index / FPS
        # 80% of the cut is the flight; the last 20% holds the steady field.
        t = min(1.0, index / (frames * 0.8))
        if t >= 1.0:
            out = base.copy()
        else:
            wave = t * (max_d + 2.0)
            # Light arrives and stays: a smooth arrival step, plus a thin
            # current wavefront band. A pure shell would make every surface
            # go dark again after the pulse passed it.
            arrival = np.clip((wave - dist) / 0.9 + 0.5, 0.0, 1.0)
            arrival = arrival * arrival * (3.0 - 2.0 * arrival)
            shell = np.exp(-((dist - wave) / 0.75) ** 2)
            arrival[~finite] = 0.0
            shell[~finite] = 0.0
            out = base * (0.035 + 0.965 * arrival[..., None])
            out += base * (0.30 * shell[..., None])
            # The latent form: depth contours are visible in the dark, then
            # give way to the lit surface as the field arrives. This is the
            # form light will interact with, not a second scene.
            ghost = edge * np.clip(1.0 - 0.88 * arrival, 0.0, 1.0)
            ghost = ghost + edge * (0.55 * shell)
            out[..., 0] += ghost * 36.0
            out[..., 1] += ghost * 82.0
            out[..., 2] += ghost * 118.0
            glow = shell * 55.0
            out[..., 0] += glow / 3.0
            out[..., 1] += glow / 2.0
            out[..., 2] += glow
            out = np.clip(out, 0, 255)
        img = Image.fromarray(out.astype(np.uint8)).convert("RGBA")
        if not clean:
            shade = Image.new("RGBA", (W, H), (0, 0, 0, 0))
            sd = ImageDraw.Draw(shade)
            for y in range(230):
                alpha = int(175 * (1.0 - y / 230.0))
                sd.line([(0, y), (W, y)], fill=(0, 0, 0, alpha))
            for y in range(H - 110, H):
                alpha = int(120 * ((y - (H - 110)) / 110.0))
                sd.line([(0, y), (W, y)], fill=(0, 0, 0, alpha))
            img = Image.alpha_composite(img, shade).convert("RGB")
            d = ImageDraw.Draw(img)
            f_kick = ImageFont.truetype(SANSB, 20)
            f_cap = ImageFont.truetype(SANSB, 46)
            f_sub = ImageFont.truetype(SANS, 23)
            cap, sub = caption_at(seconds)
            d.text((82, 58), "LIGHT IN FLIGHT", font=f_kick, fill=(120, 190, 220, 255))
            d.text((80, 90), cap, font=f_cap, fill=(238, 246, 255, 255))
            d.text((84, 152), sub, font=f_sub, fill=(165, 185, 205, 255))
            d.text((W - 300, H - 52), "dzog · one field, one clock", font=f_sub, fill=(90, 105, 125, 255))
        img = img.convert("RGB")
        proc.stdin.write(img.tobytes())
    proc.stdin.close()
    code = proc.wait()
    if code != 0:
        raise SystemExit(f"ffmpeg exited {code}")
    print(f"wrote {out_path} ({SECONDS}s, {FPS} fps)")


if __name__ == "__main__":
    main()
