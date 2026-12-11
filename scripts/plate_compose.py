#!/usr/bin/env python3
"""Compose the controlled plate from three demo3d passes.

The renderer (demo3d --plate-controlled) writes:

  <root>/photo/frame_0000.png  - the fixed base frame (capture light)
  <root>/unlit/frame_0000.png  - the field with no introduced light
  <root>/lit/frame_%04d.png    - the field with the introduced light

The field is `lit - unlit`; the appearance is `base + field`. The base is a
rendered frame, not captured footage; it is never re-graded.

usage: plate_compose.py <root> <frames> <outdir>
       [--gain 2.0] [--threshold 8] [--smooth 3]
"""
import csv
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT, FRAMES, OUT = Path(sys.argv[1]), int(sys.argv[2]), Path(sys.argv[3])
def arg(flag, default, cast=str):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default

GAIN = arg("--gain", 2.0, float)
THRESHOLD = arg("--threshold", 8.0, float)
SMOOTH = arg("--smooth", 3, int)
OUT.mkdir(parents=True, exist_ok=True)

FONT_PATH = "/usr/share/fonts/TTF/DejaVuSans.ttf"
try:
    FONT = ImageFont.truetype(FONT_PATH, 22)
    CAPTION = ImageFont.truetype(FONT_PATH, 18)
except OSError:
    FONT = ImageFont.load_default()
    CAPTION = FONT

def label(draw, x, y, text):
    box = draw.textbbox((x, y), text, font=FONT)
    draw.rectangle([box[0] - 6, box[1] - 4, box[2] + 6, box[3] + 4], fill=(0, 0, 0))
    draw.text((x, y), text, font=FONT, fill=(255, 255, 255))

base = np.asarray(Image.open(ROOT / "photo/frame_0000.png").convert("RGB"), np.float32)
unlit = np.asarray(Image.open(ROOT / "unlit/frame_0000.png").convert("RGB"), np.float32)
H, W = base.shape[:2]

rows, stats = [], []
for i in range(FRAMES):
    lit = np.asarray(Image.open(ROOT / f"lit/frame_{i:04d}.png").convert("RGB"), np.float32)
    delta = np.clip(lit - unlit, 0.0, 255.0)
    composite = np.clip(base + delta, 0.0, 255.0)
    raw = delta.max(axis=2)
    if SMOOTH > 0:
        soft = np.asarray(
            Image.fromarray(np.clip(raw, 0, 255).astype(np.uint8)).filter(
                ImageFilter.GaussianBlur(SMOOTH)
            ),
            np.float32,
        )
    else:
        soft = raw
    field = np.clip(soft * GAIN, 0.0, 255.0)
    mask = soft > THRESHOLD
    if SMOOTH > 0:
        mask = np.asarray(
            Image.fromarray((mask * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(3))
        ) > 127

    # Cool field palette: the introduced light is cool; the base is warm.
    b = np.zeros_like(delta)
    b[..., 0] = field * 0.28
    b[..., 1] = field * 0.62
    b[..., 2] = field

    d = np.zeros_like(delta)
    d[~mask] = (30, 40, 60)
    d[mask] = (40, 200, 120)

    plate = np.zeros((2 * H, 2 * W, 3), np.uint8)
    plate[0:H, 0:W] = np.clip(base, 0, 255).astype(np.uint8)
    plate[0:H, W:2 * W] = b.astype(np.uint8)
    plate[H:2 * H, 0:W] = composite.astype(np.uint8)
    plate[H:2 * H, W:2 * W] = d.astype(np.uint8)

    image = Image.fromarray(plate, "RGB")
    draw = ImageDraw.Draw(image)
    label(draw, 8, 8, "BASE - a fixed rendered frame (not captured)")
    label(draw, W + 8, 8, f"FIELD - the introduced light (x{GAIN:g}, {SMOOTH}px smooth)")
    label(draw, 8, H + 8, "APPEARANCE - base + field")
    label(draw, W + 8, H + 8, "COVERAGE - where the field landed")
    caption = (
        f"controlled scene  ·  base: one fixed frame (not re-graded)  ·  "
        f"field mean {delta.mean():.2f} max {delta.max():.0f}  ·  "
        f"coverage {mask.mean() * 100.0:.1f}%  ·  frame {i + 1}/{FRAMES}"
    )
    draw.rectangle([0, 2 * H - 30, 2 * W, 2 * H], fill=(0, 0, 0))
    draw.text((12, 2 * H - 26), caption, font=CAPTION, fill=(255, 255, 255))
    image.save(OUT / f"frame_{i:04d}.png")
    rows.append([i, f"{delta.mean():.4f}", f"{delta.max():.1f}", f"{mask.mean() * 100.0:.3f}"])
    stats.append(delta.mean())

with open(OUT / "numbers.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["frame", "field_mean", "field_max", "coverage_pct"])
    w.writerows(rows)

print(
    f"controlled plate: {FRAMES} frames {2 * W}x{2 * H}; field mean "
    f"{np.mean(stats):.2f} (min {np.min(stats):.2f} max {np.max(stats):.2f}); "
    f"wrote {OUT}"
)
