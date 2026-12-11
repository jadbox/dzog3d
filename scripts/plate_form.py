#!/usr/bin/env python3
"""The form plate: active information in the renderer.

The same box, the same introduced light at 1x and 4x source energy. The top row
is the appearance (the room brightens). The bottom row is the field normalized
by its own peak: the *form* — the light pool and the box's shadow — is the same.
The box emits nothing; its form shapes the light.

usage: plate_form.py <root> <frames> <outdir>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT, FRAMES, OUT = Path(sys.argv[1]), int(sys.argv[2]), Path(sys.argv[3])
OUT.mkdir(parents=True, exist_ok=True)

FONT_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
if not Path(FONT_PATH).exists():
    FONT_PATH = "/usr/share/fonts/TTF/DejaVuSans.ttf"
try:
    LABEL = ImageFont.truetype(FONT_PATH, 26)
    CAPTION = ImageFont.truetype(FONT_PATH, 30)
    SMALL = ImageFont.truetype(FONT_PATH, 20)
except OSError:
    LABEL = CAPTION = SMALL = ImageFont.load_default()

base = np.asarray(Image.open(ROOT / "photo/frame_0000.png").convert("RGB"), np.float32)
unlit = np.asarray(Image.open(ROOT / "unlit/frame_0000.png").convert("RGB"), np.float32)
H, W = base.shape[:2]

def norm_field(delta):
    peak = max(float(delta.max()), 1.0)
    n = delta.max(axis=2) / peak
    out = np.zeros((H, W, 3), np.uint8)
    v = np.clip(n * 255.0, 0, 255)
    out[..., 0] = v * 0.28
    out[..., 1] = v * 0.62
    out[..., 2] = v
    return out

def label(draw, x, y, text, font):
    box = draw.textbbox((x, y), text, font=font)
    draw.rectangle([box[0] - 6, box[1] - 4, box[2] + 6, box[3] + 4], fill=(0, 0, 0))
    draw.text((x, y), text, font=font, fill=(255, 255, 255))

forms = []
for i in range(FRAMES):
    lit = np.asarray(Image.open(ROOT / f"lit/frame_{i:04d}.png").convert("RGB"), np.float32)
    lit4 = np.asarray(Image.open(ROOT / f"lit4/frame_{i:04d}.png").convert("RGB"), np.float32)
    d1 = np.clip(lit - unlit, 0.0, 255.0)
    d4 = np.clip(lit4 - unlit, 0.0, 255.0)
    app1 = np.clip(base + d1, 0, 255).astype(np.uint8)
    app4 = np.clip(base + d4, 0, 255).astype(np.uint8)
    f1 = norm_field(d1)
    f4 = norm_field(d4)

    n1 = d1 / max(float(d1.max()), 1.0)
    n4 = d4 / max(float(d4.max()), 1.0)
    form_diff = float(np.abs(n1 - n4).mean())
    peak_ratio = float(d4.max()) / max(float(d1.max()), 1.0)

    plate = np.zeros((2 * H, 2 * W, 3), np.uint8)
    plate[0:H, 0:W] = app1
    plate[0:H, W:2 * W] = app4
    plate[H:2 * H, 0:W] = f1
    plate[H:2 * H, W:2 * W] = f4

    image = Image.fromarray(plate, "RGB")
    draw = ImageDraw.Draw(image)
    label(draw, 8, 8, "APPEARANCE - 1x the light", LABEL)
    label(draw, W + 8, 8, "APPEARANCE - 4x the light", LABEL)
    label(draw, 8, H + 8, "FIELD, NORMALIZED - 1x", LABEL)
    label(draw, W + 8, H + 8, "FIELD, NORMALIZED - 4x  (same form)", LABEL)

    draw.rectangle([0, 2 * H - 58, 2 * W, 2 * H], fill=(0, 0, 0))
    draw.text(
        (W, 2 * H - 44),
        "the box emits nothing - its form shapes the light",
        font=CAPTION,
        fill=(255, 255, 255),
        anchor="mm",
    )
    draw.text(
        (W, 2 * H - 16),
        f"source 4.00x  ·  image peak x{peak_ratio:.2f} (tone-mapped)  ·  "
        f"normalized field mean |diff| {form_diff:.4f}  ·  frame {i + 1}/{FRAMES}",
        font=SMALL,
        fill=(200, 200, 200),
        anchor="mm",
    )
    image.save(OUT / f"frame_{i:04d}.png")
    forms.append((form_diff, peak_ratio))

mean_diff = sum(f[0] for f in forms) / len(forms)
mean_peak = sum(f[1] for f in forms) / len(forms)
print(
    f"form plate: {FRAMES} frames {2 * W}x{2 * H}; normalized mean |diff| "
    f"{mean_diff:.4f}; image peak x{mean_peak:.2f} (source 4.00x); wrote {OUT}"
)
