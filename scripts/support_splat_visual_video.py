#!/usr/bin/env python3
"""Render full-resolution depth-buffered support-splat geometry (E3r) as a
side-by-side review clip: observed start view (reference) + swept geometry."""
from __future__ import annotations

import hashlib
import json
import struct
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SEED = Path("/mnt/storage/opencode/e3r_rebuild/q2_clean3/work/holomovement_seed.hseed4")
OBSERVED = Path("/mnt/storage/opencode/e3r_rebuild/q2_clean3/work/frames/0001.jpg")
FRAMES_DIR = Path("/mnt/storage/opencode/chart_closure_probe/support_splat_visual_frames")
OUT = ROOT / "out/1408_support_splat_geometry_sweep_clear_2s.mp4"
SHEET = ROOT / "out/1408_support_splat_geometry_sweep_contact.png"
REPORT = Path("/mnt/storage/opencode/chart_closure_probe/support_splat_visual_report_e3r.json")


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
    yaw0 = 1.5697613
    pitch = 0.0249204
    inp.write_text(json.dumps({
        "chart": chart,
        "origin": [0.0, 0.8871934413909912, 0.0],
        "yaw_start": yaw0 - 0.6,
        "yaw_end": yaw0 + 0.6,
        "pitch": pitch,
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
    observed = Image.open(OBSERVED).convert("RGB").resize((640, 360))
    annotated = FRAMES_DIR / "annotated"
    annotated.mkdir(exist_ok=True)
    for index in range(frames):
        geom = Image.open(FRAMES_DIR / f"frame_{index:04}.ppm").convert("RGB")
        canvas = Image.new("RGB", (1280, 390), (8, 10, 16))
        canvas.paste(observed, (0, 30))
        canvas.paste(geom, (640, 30))
        draw = ImageDraw.Draw(canvas)
        yaw = yaw0 - 0.6 + 1.2 * (index / max(frames - 1, 1))
        draw.text((10, 8), "Observed Q2 start view (reference evidence, static)", fill=(235, 240, 250))
        draw.text((650, 8), "E3r support-splat field | full-res depth-buffered oriented splats", fill=(235, 240, 250))
        draw.text((10, 374), "left: observed source frame 0001 | right: fit-only support geometry, normal/depth shaded", fill=(170, 200, 230))
        draw.text((650, 374), f"yaw {yaw:+.2f} rad | coverage {report['coverage_mean']:.3f} mean | dark = no observed support", fill=(170, 200, 230))
        canvas.save(annotated / f"frame_{index:04d}.png")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
            "-framerate", "24", "-i", str(annotated / "frame_%04d.png"),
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
        path = annotated / f"frame_{index:04d}.png"
        if path.exists():
            tiles.append(Image.open(path).convert("RGB").resize((640, 195)))
    if tiles:
        sheet = Image.new("RGB", (1280, 390), (8, 8, 12))
        for index, tile in enumerate(tiles[:4]):
            sheet.paste(tile, ((index % 2) * 640, (index // 2) * 195))
        sheet.save(SHEET)
    report["created"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    report["video"] = str(OUT)
    report["contact_sheet"] = str(SHEET)
    report["resolution"] = [1280, 390]
    report["geometry_resolution"] = [640, 360]
    report["observed_reference"] = str(OBSERVED)
    report["digest"] = canonical_digest(report)
    REPORT.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
