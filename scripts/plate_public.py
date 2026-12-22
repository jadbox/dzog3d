#!/usr/bin/env python3
"""The public plate cut: active information, for humans.

The base room is fixed. The engine adds a light the box never emitted; the
box's *form* shapes it into a shadow. Then the light's energy goes to 4x: the
room brightens, but the shadow's form is the same. The low-energy form is the
cause; the magnitude is not.

usage: plate_public.py <root> <frames> <outdir>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT, FRAMES, OUT = Path(sys.argv[1]), int(sys.argv[2]), Path(sys.argv[3])
OUT.mkdir(parents=True, exist_ok=True)
W, H = 1920, 1080

FONT_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
if not Path(FONT_PATH).exists():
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
    return np.asarray(
        Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).resize(
            (W, H), Image.LANCZOS
        ),
        np.float32,
    )

base_big = upscale(base)
app1_big = None
app4_big = None

def smooth(t):
    return t * t * (3.0 - 2.0 * t)

def label(draw, x, y, text, font, anchor="la"):
    box = draw.textbbox((x, y), text, font=font, anchor=anchor)
    draw.rectangle([box[0] - 8, box[1] - 4, box[2] + 8, box[3] + 4], fill=(0, 0, 0))
    draw.text((x, y), text, font=font, fill=(255, 255, 255), anchor=anchor)

for i in range(FRAMES):
    lit = np.asarray(Image.open(ROOT / f"lit/frame_{i:04d}.png").convert("RGB"), np.float32)
    lit4 = np.asarray(Image.open(ROOT / f"lit4/frame_{i:04d}.png").convert("RGB"), np.float32)
    d1 = np.clip(lit - unlit, 0.0, 255.0)
    d4 = np.clip(lit4 - unlit, 0.0, 255.0)
    app1 = np.clip(base + d1, 0, 255)
    app4 = np.clip(base + d4, 0, 255)
    if app1_big is None:
        app1_big = upscale(app1)
        app4_big = upscale(app4)
    else:
        app1_big = upscale(app1)
        app4_big = upscale(app4)

    phase = i / (FRAMES - 1) if FRAMES > 1 else 0.0
    if phase < 0.15:
        frame = base_big
        top = "THE BASE ROOM  (fixed)"
        text = "a fixed base room  -  no new light"
    elif phase < 0.35:
        a = smooth((phase - 0.15) / 0.20)
        frame = base_big * (1.0 - a) + app1_big * a
        top = "THE ENGINE ADDS A LIGHT"
        text = "the box emits nothing  -  its form shapes the light"
    elif phase < 0.50:
        frame = app1_big
        top = "THE ENGINE ADDS A LIGHT"
        text = "the box emits nothing  -  its form shapes the light"
    elif phase < 0.70:
        a = smooth((phase - 0.50) / 0.20)
        frame = app1_big * (1.0 - a) + app4_big * a
        top = "4x THE LIGHT, THE SAME SHADOW"
        text = "four times the light  -  the same shadow"
    elif phase < 0.85:
        frame = app4_big
        top = "4x THE LIGHT, THE SAME SHADOW"
        text = "the form is causal; the magnitude is not"
    else:
        a = smooth((phase - 0.85) / 0.15)
        frame = app4_big * (1.0 - a) + base_big * a
        top = "THE BASE ROOM  (fixed)"
        text = "the base never changes  -  only the field does"

    image = Image.fromarray(np.clip(frame, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(image)
    label(draw, 24, 20, top, LABEL)
    draw.rectangle([0, H - 96, W, H], fill=(0, 0, 0))
    draw.text((W // 2, H - 72), text, font=CAPTION, fill=(255, 255, 255), anchor="mm")
    draw.text(
        (W // 2, H - 28),
        f"fixed base + inferred light  ·  source 4.00x  ·  frame {i + 1}/{FRAMES}",
        font=SMALL,
        fill=(200, 200, 200),
        anchor="mm",
    )
    image.save(OUT / f"frame_{i:04d}.png")

print(f"public plate: {FRAMES} frames {W}x{H}; wrote {OUT}")
