#!/usr/bin/env python3
"""Run the synthetic paired 2D/3D raster sandbox and build a review sheet."""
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
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/mnt/storage/opencode/chart_closure_probe/synthetic_raster_sandbox.json"),
    )
    args = parser.parse_args()
    proc = subprocess.run(
        [
            "cargo", "run", "--profile", "fast", "--quiet",
            "-p", "rheo-holomovement", "--example", "synthetic_raster_sandbox",
        ],
        cwd=ROOT, capture_output=True, text=True, timeout=600,
    )
    if proc.returncode != 0:
        print(proc.stdout[-2000:], file=sys.stderr)
        print(proc.stderr[-2000:], file=sys.stderr)
        return 1
    report = json.loads(proc.stdout)
    frames_dir = Path(report["frames_dir"])
    order = [
        "ortho2d_truth", "ortho2d_predicted", "ortho2d_persistence", "ortho2d_shuffled",
        "perspective3d_truth", "perspective3d_predicted", "perspective3d_persistence", "perspective3d_shuffled",
    ]
    images = []
    for name in order:
        ppm = frames_dir / f"{name}.ppm"
        if not ppm.exists():
            continue
        png = frames_dir / f"{name}.png"
        image = Image.open(ppm).convert("RGB")
        image.save(png)
        images.append(image.resize((256, 192), Image.Resampling.NEAREST))
    if images:
        cols = 4
        rows = (len(images) + cols - 1) // cols
        sheet = Image.new("RGB", (cols * 256, rows * 192), (10, 10, 14))
        for index, image in enumerate(images):
            sheet.paste(image, ((index % cols) * 256, (index // cols) * 192))
        sheet.save(frames_dir / "contact_sheet.png")
        report["contact_sheet"] = str(frames_dir / "contact_sheet.png")
    report["created"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "pass": report["pass"],
        "ortho2d": report["projections"]["ortho2d"],
        "perspective3d": report["projections"]["perspective3d"],
        "intervention": report["intervention"],
        "contact_sheet": report.get("contact_sheet"),
        "digest": report["digest"],
        "out": str(args.out),
    }, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
