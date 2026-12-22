#!/usr/bin/env python3
"""Run the synthetic multi-entity/occlusion sandbox and render its MP4 demo."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path,
                        default=Path("/mnt/storage/opencode/chart_closure_probe/synthetic_multi_entity_sandbox.json"))
    parser.add_argument("--frames-dir", type=Path,
                        default=Path("/mnt/storage/opencode/chart_closure_probe/synthetic_multi_entity_video"))
    parser.add_argument("--video-out", type=Path,
                        default=ROOT / "out/1405_synthetic_multi_entity_world_4s.mp4")
    parser.add_argument("--sheet", type=Path,
                        default=ROOT / "out/1405_synthetic_multi_entity_world_contact.png")
    args = parser.parse_args()
    args.frames_dir.mkdir(parents=True, exist_ok=True)
    proc = subprocess.run(
        [
            "cargo", "run", "--profile", "fast", "--quiet",
            "-p", "rheo-holomovement", "--example", "synthetic_multi_entity_sandbox", "--",
            "--video-dir", str(args.frames_dir),
        ],
        cwd=ROOT, capture_output=True, text=True, timeout=600,
    )
    if proc.returncode != 0:
        print(proc.stderr[-2000:], file=sys.stderr)
        return 1
    report = json.loads(proc.stdout)
    report["created"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    report["frames_dir"] = str(args.frames_dir)
    report["video"] = str(args.video_out)
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    args.video_out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
            "-framerate", "24", "-i", str(args.frames_dir / "frame_%04d.ppm"),
            "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
            "-c:v", "libaom-av1", "-b:v", "0", "-crf", "32", "-cpu-used", "6",
            "-row-mt", "1", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "96k", "-ar", "44100", "-ac", "2", "-shortest",
            "-movflags", "+faststart", str(args.video_out),
        ],
        cwd=ROOT, check=True,
    )
    tiles = []
    for index in [0, 32, 60, 95]:
        path = args.frames_dir / f"frame_{index:04d}.ppm"
        if path.exists():
            tiles.append(Image.open(path).convert("RGB").resize((320, 180)))
    if tiles:
        sheet = Image.new("RGB", (640, 360), (8, 8, 12))
        for index, tile in enumerate(tiles[:4]):
            sheet.paste(tile, ((index % 2) * 320, (index // 2) * 180))
        args.sheet.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(args.sheet)
    print(json.dumps({
        "pass": report["pass"],
        "ortho2d": report["projections"]["ortho2d"],
        "perspective3d": report["projections"]["perspective3d"],
        "intervention": report["intervention"],
        "digest": report["digest"],
        "video": str(args.video_out),
    }, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
