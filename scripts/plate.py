#!/usr/bin/env python3
"""The plate: one observed frame as `observed + field = appearance`.

Three passes of the same bundle and held pose, exactly the measured
intervention law (`docs/ledgers/progress.md`, out/992/993):

  photo  - the dense-face footage, the observed base
  unlit  - the field at zero light
  lit    - the field with an introduced light

The field is `lit - unlit`; the appearance is `photo + field`; the coverage
panel marks where the introduced light landed. The observed base is never
re-graded: the footage is the authority, the introduced light is the inferred
term.

usage: plate.py <bundle> <pose.json> <frames> <outdir>
       [--light x0,y0,z0,x1,y1,z1] [--intensity I]
       [--width 960] [--height 540] [--gain 2.0] [--threshold 16]
       [--smooth 3]
"""
import csv
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

BUNDLE, POSE, FRAMES, OUT = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
def arg(flag, default, cast=str):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default

LIGHT = arg("--light", "0,0.12,-0.12,0,0.12,-0.95")
INTENSITY = arg("--intensity", 30.0, float)
W = arg("--width", 960, int)
H = arg("--height", 540, int)
GAIN = arg("--gain", 2.0, float)
SMOOTH = arg("--smooth", 3, int)
TIMEOUT = arg("--timeout", 600.0, float)
THRESHOLD = arg("--threshold", 2.0, float)
REPO = Path(__file__).resolve().parent.parent
PLAY = str(REPO / "target/fast/rheo-play")
OUTD = Path(OUT)
OUTD.mkdir(parents=True, exist_ok=True)

poses = json.load(open(POSE))
cam = poses[0]
hold = str(OUTD / "pose_hold.json")
json.dump([cam] * FRAMES, open(hold, "w"))

def run(tag, extra, frames=None):
    d = Path(f"/tmp/opencode/plate_{tag}")
    subprocess.run(["rm", "-rf", str(d)])
    d.mkdir(parents=True)
    env = dict(os.environ)
    env["RHEO_NO_OVERLAY"] = "1"
    env.update(extra)
    try:
        r = subprocess.run(
            [PLAY, "--bundle", BUNDLE, "--play", "--poses", hold,
             "--frames", str(frames if frames is not None else FRAMES),
             "--width", str(W), "--height", str(H),
             "--record", str(d)],
            env=env, capture_output=True, text=True, timeout=TIMEOUT,
        )
    except subprocess.TimeoutExpired:
        raise SystemExit(f"{tag}: timeout after {TIMEOUT:.0f}s")
    if r.returncode != 0:
        raise SystemExit(f"{tag}: {r.stderr[-500:]}")
    return d

base_env = {
    "RHEO_NO_DENSITY": "1",
    "RHEO_NO_DENSE_APPEARANCE": "1",
    "RHEO_NO_REPROJECT": "1",
    "RHEO_FIELD_AT_OBSERVED": "1",
    "RHEO_INTERVENE": "1",
}
# The pose is held, so the observed base is one frame; only the light moves.
photo_d = run("photo", {}, 1)
unlit_d = run("unlit", dict(base_env, RHEO_SPAWN_LIGHT=f"{LIGHT},0.0"))
lit_d = run("lit", dict(base_env, RHEO_SPAWN_LIGHT=f"{LIGHT},{INTENSITY}"))

photo = np.asarray(
    Image.open(photo_d / "frame_0000.png").convert("RGB"), np.float32
)

FONT_PATH = "/usr/share/fonts/TTF/DejaVuSans.ttf"
try:
    FONT = ImageFont.truetype(FONT_PATH, 22)
    CAPTION = ImageFont.truetype(FONT_PATH, 18)
except OSError:
    FONT = ImageFont.load_default()
    CAPTION = FONT

def label(draw, x, y, text):
    box = draw.textbbox((x, y), text, font=FONT)
    draw.rectangle(
        [box[0] - 6, box[1] - 4, box[2] + 6, box[3] + 4],
        fill=(0, 0, 0),
    )
    draw.text((x, y), text, font=FONT, fill=(255, 255, 255))

rows = []
stats = []
for i in range(FRAMES):
    unlit = np.asarray(
        Image.open(unlit_d / f"frame_{i:04d}.png").convert("RGB"), np.float32
    )
    lit = np.asarray(
        Image.open(lit_d / f"frame_{i:04d}.png").convert("RGB"), np.float32
    )
    delta = np.clip(lit - unlit, 0.0, 255.0)
    composite = np.clip(photo + delta, 0.0, 255.0)

    # The field pass is the 12 cm field surface. A labelled 3 px smooth keeps
    # the light's form readable; the raw delta mean/max below stay unblurred.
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
            Image.fromarray((mask * 255).astype(np.uint8)).filter(
                ImageFilter.MedianFilter(3)
            )
        ) > 127

    # Field panel: warm light, not a brightness copy.
    b = np.zeros_like(delta)
    b[..., 0] = field
    b[..., 1] = field * 0.55
    b[..., 2] = field * 0.12

    # Coverage panel: green where the introduced light landed, slate on the
    # observed base. This is the measured field footprint, not a guessed mask.
    d = np.zeros_like(delta)
    d[~mask] = (30, 40, 60)
    d[mask] = (40, 200, 120)

    plate = np.zeros((2 * H, 2 * W, 3), np.uint8)
    plate[0:H, 0:W] = np.clip(photo, 0, 255).astype(np.uint8)
    plate[0:H, W:2 * W] = b.astype(np.uint8)
    plate[H:2 * H, 0:W] = composite.astype(np.uint8)
    plate[H:2 * H, W:2 * W] = d.astype(np.uint8)

    image = Image.fromarray(plate, "RGB")
    draw = ImageDraw.Draw(image)
    label(draw, 8, 8, "OBSERVED - the footage (the base)")
    label(draw, W + 8, 8, f"FIELD - the introduced light (x{GAIN:g}, {SMOOTH}px smooth)")
    label(draw, 8, H + 8, "APPEARANCE - observed + field")
    label(draw, W + 8, H + 8, "COVERAGE - where the field landed")
    caption = (
        f"a light the footage never had  ·  base: one photo frame (invariant)  ·  "
        f"field mean {delta.mean():.2f} max {delta.max():.0f}  ·  "
        f"coverage {mask.mean() * 100.0:.1f}%  ·  frame {i + 1}/{FRAMES}"
    )
    draw.rectangle([0, 2 * H - 30, 2 * W, 2 * H], fill=(0, 0, 0))
    draw.text((12, 2 * H - 26), caption, font=CAPTION, fill=(255, 255, 255))

    image.save(OUTD / f"frame_{i:04d}.png")
    rows.append([i, f"{delta.mean():.4f}", f"{delta.max():.1f}",
                 f"{mask.mean() * 100.0:.3f}"])
    stats.append(delta.mean())

with open(OUTD / "numbers.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["frame", "field_mean", "field_max", "coverage_pct"])
    w.writerows(rows)

print(
    f"plate: {FRAMES} frames {2 * W}x{2 * H}; field mean "
    f"{np.mean(stats):.2f} (min {np.min(stats):.2f} max {np.max(stats):.2f}); "
    f"wrote {OUTD}"
)
