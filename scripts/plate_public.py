#!/usr/bin/env python3
"""The public plate cut: an A/B crossfade, for humans.

The whole frame is the captured room, then the engine's room (capture + a light
that was never in the capture), then back. The same pixels; the new light and
the box's new shadow fade in and out. The capture never changes.

usage: plate_public.py <root> <frames> <outdir>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT, FRAMES, OUT = Path(sys.argv[1]), int(sys.argv[2]), Path(sys.argv[3])
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1920, 1080

FONT_PATH = "/usr/share/fonts/TTF/DejaVuSans.ttf"
try:
    LABEL = ImageFont.truetype(FONT_PATH, 30)
    CAPTION = ImageFont.truetype(FONT_PATH, 36)
    SMALL = ImageFont.truetype(FONT_PATH, 22)
except OSError:
    LABEL = CAPTION = SMALL = ImageFont.load_default()

base = np.asarray(Image.open(ROOT / "photo/frame_0000.png").convert("RGB"), np.float32)
unlit = np.asarray(Image.open(ROOT / "unlit/frame_0000.png").convert("RGB"), np.float32)

def upscale(img):
    return np.asarray(Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).resize(
        (W, H), Image.LANCZOS), np.float32)

base_big = upscale(base)

def label(draw, x, y, text, font, anchor="la"):
    box = draw.textbbox((x, y), text, font=font, anchor=anchor)
    draw.rectangle([box[0] - 8, box[1] - 4, box[2] + 8, box[3] + 4], fill=(0, 0, 0))
    draw.text((x, y), text, font=font, fill=(255, 255, 255), anchor=anchor)

def smooth(t):
    return t * t * (3.0 - 2.0 * t)

for i in range(FRAMES):
    lit = np.asarray(Image.open(ROOT / f"lit/frame_{i:04d}.png").convert("RGB"), np.float32)
    delta = np.clip(lit - unlit, 0.0, 255.0)
    appearance = np.clip(base + delta, 0, 255)
    app_big = upscale(appearance)

    phase = i / (FRAMES - 1) if FRAMES > 1 else 0.0
    if phase < 0.20:
        a = 0.0
    elif phase < 0.40:
        a = smooth((phase - 0.20) / 0.20)
    elif phase < 0.62:
        a = 1.0
    elif phase < 0.82:
        a = 1.0 - smooth((phase - 0.62) / 0.20)
    else:
        a = 0.0

    frame = base_big * (1.0 - a) + app_big * a
    image = Image.fromarray(np.clip(frame, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(image)
    if a < 0.5:
        label(draw, 24, 20, "THE BASE ROOM  (fixed)", LABEL)
    else:
        label(draw, 24, 20, "THE ENGINE ADDS A LIGHT", LABEL)

    if a == 0.0 and phase < 0.2:
        text = "a fixed base room  -  the engine holds it as one field"
    elif a > 0.5:
        text = "the box's new shadow is computed"
    elif phase > 0.62:
        text = "the base never changes  -  only the field does"
    else:
        text = "a light that was never in the base"

    draw.rectangle([0, H - 96, W, H], fill=(0, 0, 0))
    draw.text((W // 2, H - 72), text, font=CAPTION, fill=(255, 255, 255), anchor="mm")
    draw.text(
        (W // 2, H - 28),
        f"fixed base + inferred light  ·  field mean {delta.mean():.2f}  ·  "
        f"frame {i + 1}/{FRAMES}",
        font=SMALL,
        fill=(200, 200, 200),
        anchor="mm",
    )
    image.save(OUT / f"frame_{i:04d}.png")

print(f"public plate: {FRAMES} frames {W}x{H}; wrote {OUT}")
