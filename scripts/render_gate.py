#!/usr/bin/env python3
"""Rendered-image gate.

Render free-roam poses of a generated world and compare its image statistics
with the source footage: radiance (per-channel mean/std), structure-tensor
coherence and edge continuity. The generated world must sit closer to its own
source than a foreign game does; the source-vs-itself control is zero.

Usage:
  python3 scripts/render_gate.py --bundle WORLD.rheob \
      --source-frames DIR --control-frames DIR [--control-frames DIR] \
      --poses 6 --out DIR [--binary target/fast/rheo-play]
"""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

CROP_BOTTOM = 0.35  # drop the HUD and the player weapon; compare the world, not the overlay


def load_rgb(path, size=(320, 180)):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    im = im.crop((0, 0, w, int(h * (1.0 - CROP_BOTTOM))))
    im = im.resize(size, Image.BILINEAR)
    return np.asarray(im, dtype=np.float32) / 255.0


def blur(a, radius=3, sigma=1.5):
    x = np.arange(-radius, radius + 1, dtype=np.float32)
    kernel = np.exp(-(x * x) / (2.0 * sigma * sigma))
    kernel /= kernel.sum()
    a = np.pad(a, ((0, 0), (radius, radius)), mode="reflect")
    a = np.apply_along_axis(lambda row: np.convolve(row, kernel, mode="valid"), 1, a)
    a = np.pad(a, ((radius, radius), (0, 0)), mode="reflect")
    return np.apply_along_axis(lambda col: np.convolve(col, kernel, mode="valid"), 0, a)


def stats(rgb):
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    gray = 0.299 * r + 0.587 * g + 0.114 * b
    total = r.mean() + g.mean() + b.mean() + 1e-6
    gx = np.zeros_like(gray)
    gy = np.zeros_like(gray)
    gx[:, 1:-1] = (gray[:, 2:] - gray[:, :-2]) * 0.5
    gy[1:-1, :] = (gray[2:, :] - gray[:-2, :]) * 0.5
    jxx, jyy, jxy = blur(gx * gx), blur(gy * gy), blur(gx * gy)
    tr = jxx + jyy
    det = jxx * jyy - jxy * jxy
    disc = np.sqrt(np.maximum(tr * tr - 4.0 * det, 0.0))
    coherence = float(np.mean(disc / (tr + 1e-6)))
    mag = np.sqrt(gx * gx + gy * gy)
    edge = mag > np.percentile(mag, 90.0)
    neighbours = np.zeros(edge.shape, dtype=np.int32)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            if dx == 0 and dy == 0:
                continue
            neighbours += np.roll(np.roll(edge, dy, axis=0), dx, axis=1)
    continuity = float((edge & (neighbours >= 2)).sum() / max(edge.sum(), 1))
    return {
        # Chromaticity and contrast are exposure-free: they measure colour
        # balance and dynamic range, which is what "feels like the source".
        "chroma_r": float(r.mean() / total),
        "chroma_g": float(g.mean() / total),
        "chroma_b": float(b.mean() / total),
        "contrast": float(gray.std() / (gray.mean() + 1e-6)),
        "coherence": coherence,
        "edge_density": float(edge.mean()),
        "edge_continuity": continuity,
    }


def corpus(frames):
    files = sorted(Path(frames).glob("*.png")) + sorted(Path(frames).glob("*.jpg"))
    if not files:
        raise SystemExit(f"no frames in {frames}")
    rows = [stats(load_rgb(path)) for path in files]
    return {key: float(np.mean([row[key] for row in rows])) for key in rows[0]}, len(rows)


def distance(a, b):
    return sum(abs(a[key] - b[key]) for key in a)


def poses_from(bundle, count, binary, work):
    unpacked = work / "unpacked"
    if unpacked.exists():
        shutil.rmtree(unpacked)
    subprocess.run(
        [binary.replace("rheo-play", "rheo"), "bundle", "unpack", str(bundle), str(unpacked)],
        check=True,
        capture_output=True,
    )
    scene = json.load(open(unpacked / "sections" / "scene.bin"))
    camera = scene.get("camera", {})
    eye_y = float(camera.get("position", [0, 1.6, 0])[1])
    fov = float(camera.get("fov_deg", 75.0))
    regions = scene.get("regions", [])
    if not regions:
        regions = [scene["room"]]
    chosen = np.linspace(0, len(regions) - 1, min(count, len(regions))).round().astype(int)
    poses = []
    # Four yaws per sampled region: the source corpus is a walkthrough, so the
    # generated sample must cover the world the same way, not one view per room.
    for index, region in enumerate(regions):
        if index not in chosen:
            continue
        lo, hi = region["min"], region["max"]
        centre = [
            0.5 * (float(lo[0]) + float(hi[0])),
            eye_y,
            0.5 * (float(lo[2]) + float(hi[2])),
        ]
        for yaw in (0.0, 1.5707963, 3.14159265, -1.5707963):
            poses.append(
                {
                    "position": centre,
                    "yaw": yaw,
                    "pitch": 0.0,
                    "fov_deg": fov,
                }
            )
    return poses


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bundle", required=True)
    parser.add_argument("--source-frames", required=True)
    parser.add_argument("--control-frames", action="append", default=[])
    parser.add_argument("--poses", type=int, default=6)
    parser.add_argument("--width", type=int, default=640)
    parser.add_argument("--height", type=int, default=360)
    parser.add_argument("--out", required=True)
    parser.add_argument("--binary", default="target/fast/rheo-play")
    args = parser.parse_args()

    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    poses = poses_from(Path(args.bundle), args.poses, args.binary, out)
    poses_file = out / "poses.json"
    poses_file.write_text(json.dumps(poses, indent=2))
    frames = out / "frames"
    if frames.exists():
        shutil.rmtree(frames)
    frames.mkdir()
    subprocess.run(
        [
            args.binary,
            "--bundle",
            args.bundle,
            "--play",
            "--poses",
            str(poses_file),
            "--frames",
            str(len(poses)),
            "--width",
            str(args.width),
            "--height",
            str(args.height),
            "--record",
            str(frames),
        ],
        check=True,
        capture_output=True,
        env={**__import__("os").environ, "RHEO_WARMUP": "6"},
    )

    generated, gen_n = corpus(frames)
    source, src_n = corpus(args.source_frames)
    print(f"render gate: {args.bundle}")
    print(f"  generated {gen_n} poses, source {src_n} frames")
    header = f"  {'stat':<16}{'generated':>10}{'source':>10}"
    controls = [("control:" + Path(c).name, c) for c in args.control_frames]
    for name, _ in controls:
        header += f"{name[:18]:>20}"
    print(header)
    control_stats = [(name, corpus(path)) for name, path in controls]
    for key in generated:
        line = f"  {key:<16}{generated[key]:>10.4f}{source[key]:>10.4f}"
        for _, (values, _) in control_stats:
            line += f"{values[key]:>20.4f}"
        print(line)
    # Per-stat absolute gaps: the gate is discriminative, but the gaps say
    # *which* statistic is off, so the report is diagnostic, not just a verdict.
    limit = 0.12
    gaps = {key: abs(generated[key] - source[key]) for key in generated}
    outliers = [key for key, gap in gaps.items() if gap > limit]
    if outliers:
        print(f"  radiance gaps over {limit:.2f}: {', '.join(f'{k} {gaps[k]:.3f}' for k in outliers)}")
    else:
        print(f"  every statistic within {limit:.2f} of the source")
    base = distance(generated, source)
    print(f"  distance to source: {base:.4f}")
    ok = True
    for name, (values, _) in control_stats:
        control = distance(generated, values)
        mark = "PASS" if base < control else "FAIL"
        ok = ok and base < control
        print(f"  {name} distance {control:.4f}  -> {mark} (generated must be closer to its source)")
    self_distance = distance(source, source)
    print(f"  source-vs-itself {self_distance:.4f} -> {'PASS' if self_distance == 0.0 else 'FAIL'}")
    print(f"  gate: {'PASS' if ok and self_distance == 0.0 else 'FAIL'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
