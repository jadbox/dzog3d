#!/usr/bin/env python3
"""The P1.4 field-window micro-story: the form bends the field, then is removed."""
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
WITH = ROOT / "out/1022_field_window_with.png"
WITHOUT = ROOT / "out/1022_field_window_field.png"
OUT = ROOT / "out/1022_field_window.mp4"
SANS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
SANSB = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
W, H = 1920, 1080
FPS = 24
SECONDS = 14


def frame(path: Path) -> Image.Image:
    img = Image.open(path).convert("RGB").resize((W, H), Image.LANCZOS)
    arr = np.asarray(img).astype(np.float32)
    yy, xx = np.mgrid[0:H, 0:W]
    # Keep the target and the form; settle the room border into darkness.
    dx = np.maximum(np.maximum(330 * W / 1280 - xx, xx - 950 * W / 1280), 0) / 90.0
    dy = np.maximum(np.maximum(120 * H / 720 - yy, yy - 600 * H / 720), 0) / 90.0
    outside = np.clip(np.sqrt(dx * dx + dy * dy), 0.0, 1.0)
    arr *= (1.0 - 0.93 * outside)[..., None]
    return Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8))


def overlay(img: Image.Image, caption: str, sub: str) -> Image.Image:
    d = ImageDraw.Draw(img)
    f_kick = ImageFont.truetype(SANSB, 20)
    f_cap = ImageFont.truetype(SANSB, 48)
    f_sub = ImageFont.truetype(SANS, 23)
    d.text((82, 58), "THE UNDIVIDED FIELD", font=f_kick, fill=(120, 190, 220, 255))
    d.text((80, 90), caption, font=f_cap, fill=(238, 246, 255, 255))
    d.text((84, 158), sub, font=f_sub, fill=(165, 185, 205, 255))
    d.text((W - 300, H - 52), "dzog · one field, one clock", font=f_sub, fill=(90, 105, 125, 255))
    return img


def main() -> None:
    with_img = frame(WITH)
    field_img = frame(WITHOUT)
    frames = FPS * SECONDS
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(OUT),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for index in range(frames):
        t = index / (frames - 1)
        if t < 0.34:
            img = with_img.copy()
            caption = "You do not see the ball."
            sub = "You see how it bends the field."
        elif t < 0.66:
            k = (t - 0.34) / 0.32
            img = Image.blend(with_img, field_img, k)
            caption = "You see how it bends the field."
            sub = "The form is a distinction, not a painted object."
        else:
            img = field_img.copy()
            caption = "Remove the form: the field is straight."
            sub = "Active information: a weak form in-forms a much larger field."
        proc.stdin.write(overlay(img, caption, sub).tobytes())
    proc.stdin.close()
    code = proc.wait()
    if code != 0:
        raise SystemExit(f"ffmpeg exited {code}")
    print(f"wrote {OUT} ({SECONDS}s, {FPS} fps)")


if __name__ == "__main__":
    main()
