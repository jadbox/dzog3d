#!/usr/bin/env python3
"""Render E3q yaw-sweep normal/depth-shaded support-splat geometry to MP4."""
from __future__ import annotations

import hashlib
import json
import struct
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SEED = Path("/mnt/storage/opencode/e3p_rebuild/q2_clean3/work/holomovement_seed.hseed4")
FRAMES_DIR = Path("/mnt/storage/opencode/chart_closure_probe/support_splat_visual_frames")
OUT = ROOT / "out/1407_support_splat_geometry_sweep_2s.mp4"
SHEET = ROOT / "out/1407_support_splat_geometry_sweep_contact.png"


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def main() -> int:
    data = SEED.read_bytes()
    length = struct.unpack_from("<I", data, 8)[0]
    payload = json.loads(data[12 : 12 + length])
    chart = payload["support_splat_charts"][0]
    FRAMES_DIR.mkdir(parents=True, exist_ok=True)
    inp = FRAMES_DIR.parent / "support_splat_visual_input.json"
    frames = 48
    inp.write_text(json.dumps({
        "chart": chart,
        "origin": [0.0, 0.8871934413909912, 0.0],
        "yaw_start": 1.5697613 - 0.6,
        "yaw_end": 1.5697613 + 0.6,
        "pitch": 0.0249204,
        "fov_deg": 58.7155,
        "frames": frames,
        "raster_dir": str(FRAMES_DIR),
    }, separators=(",", ":")))
    proc = subprocess.run(
        [
            "cargo", "run", "--profile", "fast", "--quiet",
            "-p", "rheo-holomovement", "--example", "support_splat_visual_projection", "--",
            str(inp),
        ],
        cwd=ROOT, capture_output=True, text=True, timeout=1200,
    )
    if proc.returncode != 0:
        print(proc.stderr[-2000:], file=sys.stderr)
        return 1
    report = json.loads(proc.stdout)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
            "-framerate", "24", "-i", str(FRAMES_DIR / "frame_%04d.ppm"),
            "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
            "-c:v", "libaom-av1", "-b:v", "0", "-crf", "30", "-cpu-used", "6",
            "-row-mt", "1", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "96k", "-ar", "44100", "-ac", "2", "-shortest",
            "-movflags", "+faststart", str(OUT),
        ],
        cwd=ROOT, check=True,
    )
    tiles = []
    for index in [0, 12, 24, 36]:
        path = FRAMES_DIR / f"frame_{index:04d}.ppm"
        if path.exists():
            tiles.append(Image.open(path).convert("RGB").resize((320, 180)))
    if tiles:
        sheet = Image.new("RGB", (640, 360), (8, 8, 12))
        for index, tile in enumerate(tiles[:4]):
            sheet.paste(tile, ((index % 2) * 320, (index // 2) * 180))
        sheet.save(SHEET)
    report["created"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    report["video"] = str(OUT)
    report["contact_sheet"] = str(SHEET)
    report["digest"] = canonical_digest(report)
    out_path = FRAMES_DIR.parent / "support_splat_visual_report.json"
    out_path.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
