#!/usr/bin/env python3
"""Render the synthetic paired 2D/3D contact-world demo to MP4."""
from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--frames-dir", type=Path,
                        default=Path("/mnt/storage/opencode/chart_closure_probe/synthetic_world_video"))
    parser.add_argument("--out", type=Path, default=ROOT / "out/1404_synthetic_paired_world_4s.mp4")
    parser.add_argument("--sheet", type=Path, default=ROOT / "out/1404_synthetic_paired_world_contact.png")
    args = parser.parse_args()
    args.frames_dir.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "cargo", "run", "--profile", "fast", "--quiet",
            "-p", "rheo-holomovement", "--example", "synthetic_raster_sandbox", "--",
            "--video-dir", str(args.frames_dir),
        ],
        cwd=ROOT, check=True,
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
            "-framerate", "24", "-i", str(args.frames_dir / "frame_%04d.ppm"),
            "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
            "-c:v", "libaom-av1", "-b:v", "0", "-crf", "32", "-cpu-used", "6",
            "-row-mt", "1", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "96k", "-ar", "44100", "-ac", "2", "-shortest",
            "-movflags", "+faststart", str(args.out),
        ],
        cwd=ROOT, check=True,
    )
    frames = [0, 24, 48, 95]
    tiles = [Image.open(args.frames_dir / f"frame_{i:04d}.ppm").convert("RGB").resize((320, 180))
             for i in frames if (args.frames_dir / f"frame_{i:04d}.ppm").exists()]
    if tiles:
        sheet = Image.new("RGB", (640, 360), (8, 8, 12))
        for index, tile in enumerate(tiles[:4]):
            sheet.paste(tile, ((index % 2) * 320, (index // 2) * 180))
        args.sheet.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(args.sheet)
    print(args.out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
