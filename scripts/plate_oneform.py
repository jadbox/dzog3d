#!/usr/bin/env python3
"""One form, many faces: the glass sphere as active information.

A transparent, passive curvature (low energy, no pigment) shapes a larger light
process in three different ways: it bends the chart (refraction), focuses the
light (caustic), and filters the spectrum (green absorption). The form is the
cause; the light's energy is the magnitude. One field, many explicate faces.

usage: plate_oneform.py <out.png>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "out/1014_plate_oneform.png")
FRAME = Path("/tmp/opencode/glass_reel/frame_0048.png")
CAUSTIC = Path("out/demo3d_glass.png")
REPO = Path(__file__).resolve().parent.parent

FONT_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
if not Path(FONT_PATH).exists():
    FONT_PATH = "/usr/share/fonts/TTF/DejaVuSans.ttf"
try:
    LABEL = ImageFont.truetype(FONT_PATH, 28)
    CAPTION = ImageFont.truetype(FONT_PATH, 30)
    SMALL = ImageFont.truetype(FONT_PATH, 20)
except OSError:
    LABEL = CAPTION = SMALL = ImageFont.load_default()

frame = Image.open(FRAME).convert("RGB")
caustic = Image.open(CAUSTIC).convert("RGB").resize((960, 540), Image.LANCZOS)

panels = {
    "form": frame.crop((600, 0, 1320, 750)).resize((960, 540), Image.LANCZOS),
    "refraction": frame.crop((740, 60, 1220, 500)).resize((960, 540), Image.LANCZOS),
    "caustic": caustic,
    "filter": frame.crop((300, 80, 900, 700)).resize((960, 540), Image.LANCZOS),
}

W, H = 960, 540
plate = Image.new("RGB", (2 * W, 2 * H), (0, 0, 0))
plate.paste(panels["form"], (0, 0))
plate.paste(panels["refraction"], (W, 0))
plate.paste(panels["caustic"], (0, H))
plate.paste(panels["filter"], (W, H))

draw = ImageDraw.Draw(plate)

def label(x, y, text):
    box = draw.textbbox((x, y), text, font=LABEL)
    draw.rectangle([box[0] - 8, box[1] - 4, box[2] + 8, box[3] + 4], fill=(0, 0, 0))
    draw.text((x, y), text, font=LABEL, fill=(255, 255, 255))

label(8, 8, "THE FORM - a transparent curvature")
label(W + 8, 8, "IT BENDS THE CHART - refraction")
label(8, H + 8, "IT FOCUSES THE LIGHT - caustic pool 1433 px close")
label(W + 8, H + 8, "IT FILTERS THE SPECTRUM - green absorption")

draw.rectangle([0, 2 * H - 82, 2 * W, 2 * H], fill=(0, 0, 0))
draw.text(
    (W, 2 * H - 62),
    "one field, many faces: the transparent form is the cause; the light's energy is the magnitude",
    font=CAPTION,
    fill=(255, 255, 255),
    anchor="mm",
)
draw.text(
    (W, 2 * H - 24),
    "the sphere is low energy and no pigment; its curvature in-forms the light into "
    "refraction, focus and spectrum. The form is the active information.",
    font=SMALL,
    fill=(200, 200, 200),
    anchor="mm",
)

OUT.parent.mkdir(parents=True, exist_ok=True)
plate.save(OUT)
print(f"one-form plate: wrote {OUT} ({plate.width}x{plate.height})")
