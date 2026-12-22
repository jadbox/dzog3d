#!/usr/bin/env python3
"""Pure-visual loops: form/field and glass/opaque. No captions."""
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
W, H = 1920, 1080
FPS = 24
SANS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"


def graded(path: Path) -> Image.Image:
    img = Image.open(path).convert("RGB").resize((W, H), Image.LANCZOS)
    arr = np.asarray(img).astype(np.float32)
    yy, xx = np.mgrid[0:H, 0:W]
    dx = np.maximum(np.maximum(330 * W / 1280 - xx, xx - 950 * W / 1280), 0) / 90.0
    dy = np.maximum(np.maximum(120 * H / 720 - yy, yy - 600 * H / 720), 0) / 90.0
    outside = np.clip(np.sqrt(dx * dx + dy * dy), 0.0, 1.0)
    arr *= (1.0 - 0.93 * outside)[..., None]
    return Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8))


def encode(frame_fn, out: Path, seconds: float) -> None:
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(out),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    total = int(seconds * FPS)
    for index in range(total):
        t = index / (total - 1)
        proc.stdin.write(frame_fn(t).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit(f"ffmpeg failed for {out}")


def loop(a: Image.Image, b: Image.Image):
    def frame(t: float) -> Image.Image:
        # with 0-0.18, dissolve 0.18-0.34, without 0.34-0.66,
        # dissolve back 0.66-0.82, with 0.82-1.
        if t < 0.18:
            return a.copy()
        if t < 0.34:
            return Image.blend(a, b, (t - 0.18) / 0.16)
        if t < 0.66:
            return b.copy()
        if t < 0.82:
            return Image.blend(b, a, (t - 0.66) / 0.16)
        return a.copy()
    return frame


def main() -> None:
    field_a = graded(ROOT / "out/1022_field_window_with.png")
    field_b = graded(ROOT / "out/1022_field_window_field.png")
    matter_a = graded(ROOT / "out/1020_glass_dark_with.png")
    matter_b = graded(ROOT / "out/1021_matter.png")
    # The opaque render is faceted at this scale; a smooth silhouette reads as
    # the same form becoming a distinction instead of a low-poly black hole.
    from PIL import ImageDraw
    md = ImageDraw.Draw(matter_b)
    cx, cy, r = 960, 540, 198
    md.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(2, 4, 7))
    md.ellipse([cx - r, cy - r, cx + r, cy + r], outline=(90, 210, 240), width=2)
    encode(loop(field_a, field_b), ROOT / "out/1026_field_window_loop.mp4", 8.0)
    encode(loop(matter_a, matter_b), ROOT / "out/1027_matter_light_loop.mp4", 8.0)
    print("wrote 1026_field_window_loop.mp4 and 1027_matter_light_loop.mp4")


if __name__ == "__main__":
    main()
