#!/usr/bin/env python3
"""Capture all observed OBSV seed views and render at every certified pose.

Used by C1 (source-seed coherence): extract the bundle's observed views as
exact source truth images/masks, render the world at each observed pose, and
emit a `rheo-pose-map/1` that binds every render frame to its source view.

Usage:
  python3 scripts/observed_span_capture.py --bundle B.lvl --work DIR --out DIR \
      --width 1280 --height 720
"""
from __future__ import annotations

import argparse
import io
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "target/fast/dzog-tool"
PLAY = ROOT / "target/fast/dzog-play"
SCHEMA_POSE_MAP = "rheo-pose-map/1"


def extract_obsv_views(bundle: Path) -> list[dict]:
    with tempfile.TemporaryDirectory(prefix="observed_views_") as td:
        out = Path(td)
        proc = subprocess.run(
            [str(TOOL), "bundle", "unpack", str(bundle), str(out)],
            capture_output=True,
            text=True,
            cwd=ROOT,
        )
        if proc.returncode != 0:
            raise RuntimeError(f"bundle unpack failed: {(proc.stderr or proc.stdout)[-500:]}")
        raw = (out / "sections" / "evidence__appearance.bin").read_bytes()
    if len(raw) < 8 or raw[:4] != b"OBSV":
        raise RuntimeError(f"{bundle}: no OBSV evidence/appearance section")
    count = struct.unpack_from("<I", raw, 4)[0]
    off = 8
    views = []
    for _ in range(count):
        pos = struct.unpack_from("<3f", raw, off)
        yaw, pitch, fov, roll = struct.unpack_from("<4f", raw, off + 12)
        nlen = struct.unpack_from("<I", raw, off + 28)[0]
        name = raw[off + 32 : off + 32 + nlen].decode()
        off += 32 + nlen
        w, h, length = struct.unpack_from("<3I", raw, off)
        off += 12
        png = raw[off : off + length]
        off += length
        image = Image.open(io.BytesIO(png)).convert("RGBA")
        if image.size != (w, h):
            image = image.resize((w, h), Image.Resampling.BILINEAR)
        rgb = image.convert("RGB")
        alpha = np.asarray(image.getchannel("A"))
        world = alpha >= 128
        views.append(
            {
                "name": name,
                "width": w,
                "height": h,
                "rgb": rgb,
                "mask": Image.fromarray(np.where(world, 255, 0).astype(np.uint8), mode="L"),
                "pose": {
                    "position": list(pos),
                    "yaw": yaw,
                    "pitch": pitch,
                    "fov_deg": fov,
                    "roll": roll,
                },
            }
        )
    return views


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bundle", required=True)
    parser.add_argument("--work", required=True, help="build work dir with play_trace/manifest and frames")
    parser.add_argument("--out", required=True)
    parser.add_argument("--width", type=int, default=1280)
    parser.add_argument("--height", type=int, default=720)
    parser.add_argument("--warmup", type=int, default=4)
    parser.add_argument("--skip-render", action="store_true")
    args = parser.parse_args()

    bundle = Path(args.bundle)
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    views = extract_obsv_views(bundle)
    if not views:
        print("observed span capture: no OBSV views", file=sys.stderr)
        return 2
    source_dir = out / "source"
    mask_dir = out / "masks"
    source_dir.mkdir(exist_ok=True)
    mask_dir.mkdir(exist_ok=True)
    pairs = []
    n = len(views)
    for index, view in enumerate(views):
        src_path = source_dir / f"view_{index:02d}.png"
        mask_path = mask_dir / f"mask_{index:02d}.png"
        view["rgb"].save(src_path)
        view["mask"].save(mask_path)
        pairs.append(
            {
                "region": index,
                "source_frame": index,
                "render_frame": index,
                "source_path": str(src_path),
                "mask_path": str(mask_path),
                "heldout": index >= max(1, n - max(1, n // 4)),
                "pose": view["pose"],
            }
        )
    pose_map = {"schema": SCHEMA_POSE_MAP, "seed_heldout": False, "pairs": pairs}
    pose_map_path = out / "pose_map.json"
    pose_map_path.write_text(json.dumps(pose_map, indent=2) + "\n")

    record_dir = out / "render"
    manifest_path = out / "play_manifest.json"
    trace_path = out / "play_trace.jsonl"
    if not args.skip_render:
        if record_dir.exists():
            shutil.rmtree(record_dir)
        record_dir.mkdir(parents=True)
        env = {**os.environ, "RHEO_WARMUP": str(args.warmup)}
        cmd = [
            str(PLAY),
            "--bundle",
            str(bundle),
            "--play",
            "--poses",
            "evidence",
            "--frames",
            str(n),
            "--width",
            str(args.width),
            "--height",
            str(args.height),
            "--record",
            str(record_dir),
            "--manifest",
            str(manifest_path),
            "--trace",
            str(trace_path),
        ]
        proc = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True, timeout=1800)
        (out / "render.log").write_text(proc.stdout + ("\n" + proc.stderr if proc.stderr else ""))
        if proc.returncode != 0:
            print(
                f"observed span capture: render failed rc={proc.returncode}: "
                f"{(proc.stderr or proc.stdout)[-800:]}",
                file=sys.stderr,
            )
            return 1
    report = {
        "schema": "rheo-observed-span-capture/1",
        "bundle": str(bundle.resolve()),
        "views": n,
        "pose_map": str(pose_map_path),
        "source_dir": str(source_dir),
        "mask_dir": str(mask_dir),
        "render_dir": str(record_dir),
        "manifest": str(manifest_path),
        "trace": str(trace_path),
        "names": [v["name"] for v in views],
    }
    (out / "capture.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
