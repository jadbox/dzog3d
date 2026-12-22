#!/usr/bin/env python3
"""Fast segment scan: where does a capture move its observer *and* animate a body?

A single window must satisfy two witnesses to be worth a reconstruction:

- the observer moves (a camera translation): a whole-frame change, not one blob;
- a compact animated body exists: a small region whose temporal variance stands
  out from the frame, away from the HUD/weapon band.

This samples the video at ~1 fps (the temporal variance of a 5-10 s window is
enough for both), ranks windows, and prints the top candidates. It is a mining
tool: the winners are then reconstructed with `rheo ingest sfm` and confirmed
with the camera-span + appearance tests.

usage: segment_scan.py <video> [--start 0] [--duration 300] [--window 10]
                       [--fps 1] [--out /tmp/opencode/segment_scan]
"""
from __future__ import annotations

import argparse
import json
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("video", type=Path)
    parser.add_argument("--start", type=float, default=0.0)
    parser.add_argument("--duration", type=float, default=300.0)
    parser.add_argument("--window", type=float, default=10.0)
    parser.add_argument("--fps", type=float, default=1.0)
    parser.add_argument("--out", type=Path, default=Path("/tmp/opencode/segment_scan"))
    args = parser.parse_args()

    frames_dir = args.out / "frames"
    frames_dir.mkdir(parents=True, exist_ok=True)
    for stale in frames_dir.glob("f_*.png"):
        stale.unlink()
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-ss", str(args.start), "-t", str(args.duration),
         "-i", str(args.video), "-vf", f"fps={args.fps},scale=480:270", str(frames_dir / "f_%05d.png")],
        check=True,
    )
    files = sorted(frames_dir.glob("f_*.png"))
    if len(files) < 4:
        raise SystemExit("segment scan needs at least four frames")
    frames = np.stack([np.asarray(Image.open(path).convert("RGB"), float) for path in files])
    luma = frames @ np.array([0.2126, 0.7152, 0.0722])
    count, height, width = luma.shape

    # The per-frame whole-field change: the observer's own motion (a cut also
    # lands here; the reconstruction is the arbiter of a real translation).
    whole = np.abs(np.diff(luma, axis=0)).mean(axis=(1, 2))

    # The compact animated-body score: temporal variance, excluding the HUD and
    # the weapon band (the bottom fifth and the outer border).
    core = luma[:, int(0.12 * height): int(0.80 * height), int(0.08 * width): int(0.92 * width)]
    span = max(2, int(args.window * args.fps))
    rows = []
    for start in range(0, max(1, count - span + 1), max(1, span // 2)):
        block = core[start: start + span]
        if len(block) < 3:
            continue
        variance = block.var(axis=0)
        threshold = np.percentile(variance, 99.0)
        hot = variance > max(threshold, 25.0)
        # Compact blobs: a 4-neighbour flood fill on the hot mask, keeping the
        # components whose area is object-sized (not the whole frame).
        seen = np.zeros_like(hot, dtype=bool)
        blobs = 0
        blob_area = 0
        for y in range(0, hot.shape[0], 2):
            for x in range(0, hot.shape[1], 2):
                if not hot[y, x] or seen[y, x]:
                    continue
                stack = [(y, x)]
                seen[y, x] = True
                area = 0
                while stack:
                    cy, cx = stack.pop()
                    area += 1
                    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        ny, nx = cy + dy, cx + dx
                        if 0 <= ny < hot.shape[0] and 0 <= nx < hot.shape[1]:
                            if hot[ny, nx] and not seen[ny, nx]:
                                seen[ny, nx] = True
                                stack.append((ny, nx))
                if 6 <= area <= hot.size // 8:
                    blobs += 1
                    blob_area += area
        motion = float(whole[start: start + span].mean()) if start < len(whole) else 0.0
        body = blobs / max(span, 1)
        rows.append({
            "start_s": args.start + start / args.fps,
            "end_s": args.start + (start + span) / args.fps,
            "whole_change": round(motion, 3),
            "compact_blobs": blobs,
            "blob_area_px": blob_area,
            "score": round(motion * 0.05 + body * 4.0, 3),
        })
    rows.sort(key=lambda row: row["score"], reverse=True)
    print(f"video {args.video.name}: {count} frames @ {args.fps} fps, window {args.window} s")
    for row in rows[:10]:
        print(
            f"  {row['start_s']:7.1f}-{row['end_s']:7.1f} s  score {row['score']:6.2f}"
            f"  whole-change {row['whole_change']:5.2f}  compact blobs {row['compact_blobs']:3d}"
            f"  blob area {row['blob_area_px']:5d}"
        )
    (args.out / "scan.json").write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main()
