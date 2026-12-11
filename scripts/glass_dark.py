#!/usr/bin/env python3
"""Compose the P1.2 dark-glass diptych: the form and the field alone."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
WITH = ROOT / "out/1020_glass_dark_with.png"
WITHOUT = ROOT / "out/1020_glass_dark_field.png"
OUT = ROOT / "out/1020_glass_dark.png"
SANS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
SANSB = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"

# Crop the target and a little of the room; darken the room border with a
# soft rectangular mask so the rings are the figure, not the brick.
CROP = (300, 90, 980, 620)
KEEP = (24, 24, 656, 506)  # x0,y0,x1,y1 within the crop


def panel(path: Path) -> Image.Image:
    img = Image.open(path).convert("RGB").crop(CROP)
    arr = np.asarray(img).astype(np.float32)
    h, w, _ = arr.shape
    yy, xx = np.mgrid[0:h, 0:w]
    x0, y0, x1, y1 = KEEP
    # Soft distance outside the keep rectangle.
    dx = np.maximum(np.maximum(x0 - xx, xx - x1), 0) / 50.0
    dy = np.maximum(np.maximum(y0 - yy, yy - y1), 0) / 50.0
    outside = np.clip(np.sqrt(dx * dx + dy * dy), 0.0, 1.0)
    gain = 1.0 - 0.92 * outside
    arr *= gain[..., None]
    return Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).resize((820, 660), Image.LANCZOS)


def fit(img: Image.Image, size: tuple[int, int]) -> Image.Image:
    return ImageOps_contain(img, size)


def ImageOps_contain(img: Image.Image, size: tuple[int, int]) -> Image.Image:
    # Small local contain helper; avoid importing ImageOps for one call.
    w, h = img.size
    scale = min(size[0] / w, size[1] / h)
    resized = img.resize((int(w * scale), int(h * scale)), Image.LANCZOS)
    canvas = Image.new("RGB", size, (4, 7, 10))
    canvas.paste(resized, ((size[0] - resized.width) // 2, (size[1] - resized.height) // 2))
    return canvas


def main() -> None:
    W, H = 1920, 1080
    img = Image.new("RGB", (W, H), (4, 7, 10))
    d = ImageDraw.Draw(img)
    f_kick = ImageFont.truetype(SANSB, 20)
    f_title = ImageFont.truetype(SANSB, 50)
    f_label = ImageFont.truetype(SANSB, 22)
    f_sub = ImageFont.truetype(SANS, 20)
    f_body = ImageFont.truetype(SANS, 26)
    white = (238, 246, 255, 255)
    dim = (150, 170, 190, 255)
    cyan = (110, 225, 255, 255)
    orange = (255, 170, 90, 255)

    d.text((78, 48), "THE UNDIVIDED FIELD / P1.2", font=f_kick, fill=(120, 190, 220, 255))
    d.text((76, 76), "The ball is not painted. Its shape bends the light.", font=f_title, fill=white)
    d.text((80, 138), "Remove the form and the same field is straight. One field, two faces.", font=f_sub, fill=dim)

    left = panel(WITH)
    right = panel(WITHOUT)
    img.paste(left, (84, 218))
    img.paste(right, (1016, 218))
    d.rectangle([84, 218, 84 + left.width, 218 + left.height], outline=(44, 78, 96, 255), width=1)
    d.rectangle([1016, 218, 1016 + right.width, 218 + right.height], outline=(44, 78, 96, 255), width=1)
    d.text((100, 188), "WITH THE FORM", font=f_label, fill=cyan)
    d.text((1032, 188), "THE FIELD ALONE", font=f_label, fill=(90, 200, 225, 255))
    d.text((100, 892), "refracted rings", font=f_sub, fill=dim)
    d.text((1032, 892), "straight rings", font=f_sub, fill=dim)

    d.line([(84, 960), (110, 960)], fill=(70, 170, 200, 255), width=2)
    d.text((122, 946), "A dark glass ball is a form, not a pigment. The light is the same; the rings tell the difference.", font=f_body, fill=(185, 205, 220, 255))
    d.text((W - 320, H - 50), "dzog · one field, one clock", font=f_sub, fill=(90, 105, 125, 255))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    img.save(OUT)
    print(f"saved {OUT}")


if __name__ == "__main__":
    main()
