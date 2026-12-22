#!/usr/bin/env python3
"""Compose and animate the P1.1 pilot-wave story.

The engine writes the Q/fringe plate and the hero path as data. This script
draws the hero, stages the plain captions, and can encode the 20 s AV1 cut.
No measured number is invented here; 1.000/0.071 come from the engine gate.
"""
import argparse
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
PLATE = ROOT / "out/1019_twoslit_story_plate.png"
PATH = ROOT / "out/1019_twoslit_story_path.csv"
FINALS = ROOT / "out/1019_twoslit_story_finals.csv"
STILL = ROOT / "out/1019_twoslit_story.png"
VIDEO = ROOT / "out/1019_twoslit_story.mp4"
SANS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
SANSB = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
MONO = "/usr/share/fonts/TTF/DejaVuSansMono.ttf"
W, H = 1920, 1080
PW, PH = 1024, 576
Z_MAX, Y_MAX = 14.0, 6.0


def load_path(path: Path) -> list[tuple[float, float]]:
    points = []
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        z, y = line.split(",")
        points.append((float(z), float(y)))
    if len(points) < 2:
        raise SystemExit(f"{path}: path needs at least two points")
    return points


def load_finals(path: Path) -> list[float]:
    return [float(line) for line in path.read_text().splitlines() if line.strip()]


def draw_screen(img: Image.Image, finals: list[float], t: float) -> Image.Image:
    """The screen's fringe bars grow with the flight; the distribution, not a
    second path, is what the screen records."""
    d = ImageDraw.Draw(img, "RGBA")
    bins = 96
    counts = [0.0] * bins
    for y in finals:
        if -Y_MAX <= y < Y_MAX:
            index = int(((y + Y_MAX) / (2.0 * Y_MAX)) * bins)
            counts[min(index, bins - 1)] += 1.0
    peak = max(counts) or 1.0
    for index, count in enumerate(counts):
        if count <= 0.0:
            continue
        py = int((1.0 - (index + 0.5) / bins) * PH)
        length = int((count / peak) * 70.0 * max(0.0, min(1.0, t)))
        for dx in range(length):
            x = PW - 1 - dx
            if 0 <= x < PW and 0 <= py < PH:
                d.point((x, py), fill=(80, 230, 255, 255))
    return img


def plate_xy(z: float, y: float) -> tuple[float, float]:
    return (z / Z_MAX * PW, (1.0 - (y + Y_MAX) / (2.0 * Y_MAX)) * PH)


def smooth(points: list[tuple[float, float]], window: int = 5) -> list[tuple[float, float]]:
    if window <= 1 or len(points) < 3:
        return points
    radius = window // 2
    out = []
    for index, point in enumerate(points):
        lo = max(0, index - radius)
        hi = min(len(points), index + radius + 1)
        xs = sum(p[0] for p in points[lo:hi]) / (hi - lo)
        ys = sum(p[1] for p in points[lo:hi]) / (hi - lo)
        out.append((xs, ys))
    out[0], out[-1] = points[0], points[-1]
    return out


def draw_hero(plate: Image.Image, path: list[tuple[float, float]], t: float) -> Image.Image:
    img = plate.copy()
    d = ImageDraw.Draw(img, "RGBA")
    z_limit = 1.2 + max(0.0, min(1.0, t)) * (Z_MAX - 1.2)
    points = [plate_xy(z, y) for z, y in path if z <= z_limit]
    points = smooth(points, 7)
    if len(points) >= 2:
        d.line(points, fill=(8, 50, 70, 255), width=7, joint="curve")
        d.line(points, fill=(70, 220, 255, 255), width=3, joint="curve")
    if points:
        hx, hy = points[-1]
        for radius, color in ((11, (8, 50, 70, 255)),
                              (6, (40, 150, 190, 255)),
                              (3, (190, 250, 255, 255))):
            d.ellipse([hx - radius, hy - radius, hx + radius, hy + radius], fill=color)
    # The classical control: a straight dashed line from the same start.
    y0 = path[0][1]
    z = 1.2
    on = True
    while z < z_limit:
        if on:
            x, y = plate_xy(z, y0)
            d.ellipse([x - 1, y - 1, x + 1, y + 1], fill=(250, 150, 55, 255))
        on = not on
        z += 0.12
    return img


def caption_at(seconds: float) -> str:
    if seconds < 4.0:
        return "The field is one; the path is its unfolding."
    if seconds < 8.0:
        return "The form guides; the body carries its own energy."
    if seconds < 12.0:
        return "Two slits. One form. A fringe on the screen."
    if seconds < 16.0:
        return "The screen sees the distribution, not one path."
    return "The caustic is explicate. The whole is inferred."


def compose(
    plate: Path,
    path_file: Path,
    finals_file: Path,
    t: float,
    caption: str | None = None,
    minimal: bool = False,
) -> Image.Image:
    base = Image.open(plate).convert("RGB")
    if base.size != (PW, PH):
        base = base.resize((PW, PH), Image.LANCZOS)
    base = draw_screen(base, load_finals(finals_file), t)
    path = load_path(path_file)
    base = draw_hero(base, path, t)
    img = base.resize((W, H), Image.LANCZOS)
    arr = np.asarray(img).astype(np.float32)
    yy, xx = np.mgrid[0:H, 0:W]
    r = np.sqrt(((xx - W / 2) / (W / 2)) ** 2 + ((yy - H / 2) / (H / 2)) ** 2)
    vig = np.clip(1.16 - 0.26 * r, 0.74, 1.0)[..., None]
    img = Image.fromarray(np.clip(arr * vig, 0, 255).astype(np.uint8))
    d = ImageDraw.Draw(img)
    f_kick = ImageFont.truetype(SANSB, 20)
    f_title = ImageFont.truetype(SANSB, 54)
    f_sub = ImageFont.truetype(SANS, 24)
    f_small = ImageFont.truetype(SANS, 18)
    f_num = ImageFont.truetype(MONO, 24)
    f_label = ImageFont.truetype(SANSB, 18)
    white = (238, 246, 255, 255)
    dim = (150, 170, 190, 255)
    cyan = (110, 225, 255, 255)
    orange = (255, 170, 90, 255)

    if minimal:
        d.text((84, 54), "THE SUBTLE FORM GUIDES A PATH", font=f_kick, fill=(120, 190, 220, 255))
        d.text((84, 86), "The screen shows the distribution, not one path.", font=ImageFont.truetype(SANSB, 34), fill=white)
        d.text((84, 138), "guided 1.000   ·   classical 0.071", font=ImageFont.truetype(MONO, 22), fill=(165, 220, 240, 255))
    else:
        d.text((84, 54), "THE UNDIVIDED FIELD", font=f_kick, fill=(120, 190, 220, 255))
        d.text((80, 86), "One whole. One subtle form. Many paths.", font=f_title, fill=white)
        d.text((84, 156), "A two-slit pilot wave, unfolded as a guided body and a screen fringe.", font=f_sub, fill=dim)
        if caption:
            d.line([(84, 202), (108, 202)], fill=(70, 170, 200, 255), width=2)
            d.text((120, 190), caption, font=ImageFont.truetype(SANS, 22), fill=(165, 220, 240, 255))

    d.text((112, 540 + 44), "two slits", font=f_label, fill=cyan)
    d.line([(100, 540 + 30), (150, 540 + 30)], fill=(70, 170, 200, 255), width=2)
    d.text((1920 - 300, 92), "screen", font=f_label, fill=cyan)
    d.text((1920 - 300, 116), "fringes", font=f_label, fill=(90, 200, 225, 255))
    d.line([(1920 - 190, 150), (1920 - 190, 1080 - 190)], fill=(40, 95, 115, 255), width=1)

    if not minimal:
        x0, y0 = 84, 1080 - 190
        d.rectangle([x0 - 18, y0 - 18, x0 + 520, y0 + 116], fill=(7, 12, 18, 255), outline=(38, 70, 88, 255), width=1)
        d.text((x0, y0), "guided fringe contrast", font=f_small, fill=dim)
        d.text((x0 + 360, y0 - 4), "1.000", font=f_num, fill=cyan)
        d.text((x0, y0 + 40), "classical control", font=f_small, fill=dim)
        d.text((x0 + 360, y0 + 36), "0.071", font=f_num, fill=orange)
        d.text((x0, y0 + 82), "Q = −(ℏ²/2m)(∇²R)/R      p = ∇S", font=ImageFont.truetype(MONO, 19), fill=(130, 155, 175, 255))
    d.text((1920 - 330, 1080 - 58), "dzog · one field, one clock", font=f_small, fill=(90, 105, 125, 255))
    return img


def render_video(
    plate: Path,
    path_file: Path,
    finals_file: Path,
    out: Path,
    frames: int,
    fps: int,
    minimal: bool = False,
) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(fps), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(out),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for index in range(frames):
        # 80% of the cut is the flight; the last 20% holds the screen.
        t = min(1.0, index / (frames * 0.8))
        img = compose(
            plate,
            path_file,
            finals_file,
            t,
            caption_at(index / fps),
            minimal=minimal,
        )
        proc.stdin.write(img.tobytes())
    proc.stdin.close()
    code = proc.wait()
    if code != 0:
        raise SystemExit(f"ffmpeg exited {code}")
    print(f"wrote {out} ({frames} frames, {fps} fps)")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--plate", type=Path, default=PLATE)
    ap.add_argument("--path", type=Path, default=PATH)
    ap.add_argument("--finals", type=Path, default=FINALS)
    ap.add_argument("--out", type=Path, default=None)
    ap.add_argument("--video", action="store_true")
    ap.add_argument("--minimal", action="store_true")
    ap.add_argument("--frames", type=int, default=480)
    ap.add_argument("--fps", type=int, default=24)
    ap.add_argument("--t", type=float, default=0.92)
    args = ap.parse_args()
    if args.video:
        render_video(
            args.plate,
            args.path,
            args.finals,
            args.out or VIDEO,
            args.frames,
            args.fps,
            args.minimal,
        )
    else:
        img = compose(
            args.plate,
            args.path,
            args.finals,
            args.t,
            caption_at(args.t * 20.0),
            minimal=args.minimal,
        )
        out = args.out or STILL
        out.parent.mkdir(parents=True, exist_ok=True)
        img.save(out)
        print(f"saved {out}")


if __name__ == "__main__":
    main()
