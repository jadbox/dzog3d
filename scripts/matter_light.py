#!/usr/bin/env python3
"""Compose the P1.3 matter/light plate: one form, two faces."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
MATTER = ROOT / "out/1021_matter.png"
LIGHT = ROOT / "out/1020_glass_dark_field.png"
OUT = ROOT / "out/1021_matter_light.png"
SANS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
SANSB = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
CROP = (300, 90, 980, 620)
KEEP = (24, 24, 656, 506)


def panel(path: Path, matter: bool) -> Image.Image:
    img = Image.open(path).convert("RGB").crop(CROP)
    arr = np.asarray(img).astype(np.float32)
    h, w, _ = arr.shape
    yy, xx = np.mgrid[0:h, 0:w]
    x0, y0, x1, y1 = KEEP
    dx = np.maximum(np.maximum(x0 - xx, xx - x1), 0) / 50.0
    dy = np.maximum(np.maximum(y0 - yy, yy - y1), 0) / 50.0
    outside = np.clip(np.sqrt(dx * dx + dy * dy), 0.0, 1.0)
    arr *= (1.0 - 0.92 * outside)[..., None]
    img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8))
    if matter:
        # A smooth silhouette: the engine sphere is faceted at this scale.
        d = ImageDraw.Draw(img)
        cx, cy, r = 340, 270, 132
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(2, 4, 7))
        d.ellipse([cx - r, cy - r, cx + r, cy + r], outline=(90, 210, 240), width=2)
        img = img.filter(ImageFilter.GaussianBlur(0.6))
    return img.resize((820, 660), Image.LANCZOS)


def main() -> None:
    W, H = 1920, 1080
    img = Image.new("RGB", (W, H), (4, 7, 10))
    d = ImageDraw.Draw(img)
    f_kick = ImageFont.truetype(SANSB, 20)
    f_title = ImageFont.truetype(SANSB, 50)
    f_label = ImageFont.truetype(SANSB, 24)
    f_sub = ImageFont.truetype(SANS, 21)
    f_body = ImageFont.truetype(SANS, 26)
    white = (238, 246, 255, 255)
    dim = (150, 170, 190, 255)
    cyan = (110, 225, 255, 255)

    d.text((78, 48), "THE UNDIVIDED FIELD / P1.3", font=f_kick, fill=(120, 190, 220, 255))
    d.text((76, 76), "Matter is a distinction. Light is its flux.", font=f_title, fill=white)
    d.text((80, 138), "The same form appears as the object and as the field it shapes.", font=f_sub, fill=dim)

    left = panel(MATTER, True)
    right = panel(LIGHT, False)
    img.paste(left, (84, 220))
    img.paste(right, (1016, 220))
    d.rectangle([84, 220, 84 + left.width, 220 + left.height], outline=(44, 78, 96, 255), width=1)
    d.rectangle([1016, 220, 1016 + right.width, 220 + right.height], outline=(44, 78, 96, 255), width=1)
    d.text((100, 190), "MATTER — the form", font=f_label, fill=cyan)
    d.text((1032, 190), "LIGHT — the flux", font=f_label, fill=(90, 200, 225, 255))
    d.text((100, 894), "a silhouette: the field distinguished", font=f_sub, fill=dim)
    d.text((1032, 894), "the same field, flowing", font=f_sub, fill=dim)

    # A quiet 'same form' arrow between the two cards.
    d.line([(930, 550), (990, 550)], fill=(70, 170, 200, 255), width=2)
    d.polygon([(990, 550), (978, 543), (978, 557)], fill=(70, 170, 200, 255))

    d.line([(84, 962), (110, 962)], fill=(70, 170, 200, 255), width=2)
    d.text((122, 948), "One form, two faces: where the field is distinguished, and how it flows.", font=f_body, fill=(185, 205, 220, 255))
    d.text((W - 320, H - 50), "dzog · one field, one clock", font=f_sub, fill=(90, 105, 125, 255))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    img.save(OUT)
    print(f"saved {OUT}")


if __name__ == "__main__":
    main()
