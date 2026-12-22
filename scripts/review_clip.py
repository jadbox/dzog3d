#!/usr/bin/env python3
"""Reusable clip review: media spec, temporal/luma metrics, preview, sheets.

Usage:
  scripts/review_clip.py <clip.mp4> [--out DIR] [--label NAME]
      [--ref SOURCE_IMAGE_OR_VIDEO] [--preview-seconds 4]
      [--sheet-frames 7] [--pair-frame 0] [--no-preview] [--no-sheet]

Writes <label>_metrics.json, <label>_sheet.png, <label>_preview.mp4 and,
when --ref is supplied, <label>_source_vs_render.png. Prints a concise summary.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def probe(path: Path) -> dict:
    proc = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            str(path),
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(proc.stdout)


def media_summary(info: dict) -> tuple[dict, dict]:
    video = next((s for s in info.get("streams", []) if s.get("codec_type") == "video"), {})
    audio = next((s for s in info.get("streams", []) if s.get("codec_type") == "audio"), {})
    v = {
        "codec": video.get("codec_name"),
        "profile": video.get("profile"),
        "width": video.get("width"),
        "height": video.get("height"),
        "pix_fmt": video.get("pix_fmt"),
        "r_frame_rate": video.get("r_frame_rate"),
        "avg_frame_rate": video.get("avg_frame_rate"),
        "nb_frames": int(video["nb_frames"]) if str(video.get("nb_frames", "")).isdigit() else None,
        "duration_s": round(float(info.get("format", {}).get("duration", 0.0)), 3),
        "bit_rate": int(info.get("format", {}).get("bit_rate", 0) or 0),
    }
    a = {
        "codec": audio.get("codec_name"),
        "profile": audio.get("profile"),
        "sample_rate": audio.get("sample_rate"),
        "channels": audio.get("channels"),
        "channel_layout": audio.get("channel_layout"),
    }
    return v, a


def decode_frames(path: Path, width: int, height: int) -> np.ndarray:
    proc = subprocess.run(
        [
            "ffmpeg",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            str(path),
            "-vf",
            "format=rgb24",
            "-f",
            "rawvideo",
            "-",
        ],
        capture_output=True,
        check=True,
    )
    frame_bytes = width * height * 3
    count = len(proc.stdout) // frame_bytes
    if count == 0:
        raise RuntimeError(f"no frames decoded from {path}")
    return np.frombuffer(proc.stdout[: count * frame_bytes], dtype=np.uint8).reshape(
        count, height, width, 3
    )


def frame_metrics(frames: np.ndarray) -> dict:
    n, h, w, _ = frames.shape
    x0, x1 = int(w * 0.10), int(np.ceil(w * 0.90))
    y0, y1 = int(h * 0.08), int(np.ceil(h * 0.70))
    full = np.empty(n, dtype=np.float32)
    central = np.empty(n, dtype=np.float32)
    clip = np.empty(n, dtype=np.float32)
    nearwhite = np.empty(n, dtype=np.float32)
    deltas = np.empty(max(n - 1, 0), dtype=np.float32)
    prev = None
    for index in range(n):
        frame = frames[index].astype(np.float32)
        luma = 0.2126 * frame[..., 0] + 0.7152 * frame[..., 1] + 0.0722 * frame[..., 2]
        full[index] = float(luma.mean())
        central[index] = float(luma[y0:y1, x0:x1].mean())
        clip[index] = float((frame.max(axis=2) >= 254.0).mean() * 100.0)
        nearwhite[index] = float((luma >= 250.0).mean() * 100.0)
        if prev is not None:
            deltas[index - 1] = float(np.abs(frame - prev).mean())
        prev = frame
    top_indices = (
        np.argsort(deltas)[::-1][:8].tolist() if deltas.size else []
    )
    return {
        "frames": n,
        "luma": {
            "min": round(float(full.min()), 2),
            "mean": round(float(full.mean()), 2),
            "max": round(float(full.max()), 2),
        },
        "central_luma_mean": round(float(central.mean()), 2),
        "clipping_percent": round(float(clip.mean()), 4),
        "nearwhite_percent": round(float(nearwhite.mean()), 4),
        "frame_delta": {
            "mean": round(float(deltas.mean()), 3) if deltas.size else 0.0,
            "p95": round(float(np.percentile(deltas, 95)), 3) if deltas.size else 0.0,
            "max": round(float(deltas.max()), 3) if deltas.size else 0.0,
            "top": [
                {"frame": int(i) + 1, "delta": round(float(deltas[i]), 2)}
                for i in top_indices
            ],
        },
    }


def make_sheet(frames: np.ndarray, count: int, path: Path, tile_width: int = 426) -> None:
    n, h, w, _ = frames.shape
    count = max(1, min(count, n))
    indices = sorted(set(np.linspace(0, n - 1, count).round().astype(int).tolist()))
    tile_h = max(1, round(tile_width * h / w))
    cols = min(4, len(indices))
    rows = (len(indices) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * tile_width, rows * tile_h), (30, 30, 30))
    for slot, index in enumerate(indices):
        tile = Image.fromarray(frames[index]).resize((tile_width, tile_h))
        sheet.paste(tile, ((slot % cols) * tile_width, (slot // cols) * tile_h))
    sheet.save(path)


def load_reference_frame(ref: Path) -> Image.Image:
    suffix = ref.suffix.lower()
    if suffix in {".png", ".jpg", ".jpeg", ".webp", ".bmp"}:
        return Image.open(ref).convert("RGB")
    info = probe(ref)
    video, _ = media_summary(info)
    w, h = int(video["width"]), int(video["height"])
    frame = decode_frames(ref, w, h)[0]
    return Image.fromarray(frame)


def make_pair(render_frame: np.ndarray, ref_path: Path, out_path: Path) -> None:
    render = Image.fromarray(render_frame)
    ref = load_reference_frame(ref_path)
    height = 360
    rw = round(render.width * height / render.height)
    ref_w = round(ref.width * height / ref.height)
    render = render.resize((rw, height))
    ref = ref.resize((ref_w, height))
    pair = Image.new("RGB", (ref.width + render.width + 6, height), (30, 30, 30))
    pair.paste(ref, (0, 0))
    pair.paste(render, (ref.width + 6, 0))
    pair.save(out_path)


def write_preview(clip: Path, out_path: Path, seconds: float) -> None:
    subprocess.run(
        [
            "ffmpeg",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            str(clip),
            "-t",
            str(seconds),
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "26",
            str(out_path),
        ],
        check=True,
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("clip", type=Path)
    parser.add_argument("--out", type=Path, default=None, help="output directory")
    parser.add_argument("--label", default=None)
    parser.add_argument("--ref", type=Path, default=None, help="source image/video for pair sheet")
    parser.add_argument("--preview-seconds", type=float, default=4.0)
    parser.add_argument("--sheet-frames", type=int, default=7)
    parser.add_argument("--pair-frame", type=int, default=0)
    parser.add_argument("--no-preview", action="store_true")
    parser.add_argument("--no-sheet", action="store_true")
    args = parser.parse_args()

    clip = args.clip.resolve()
    if not clip.exists():
        print(f"missing clip: {clip}", file=sys.stderr)
        return 1
    label = args.label or clip.stem
    out_dir = (args.out or clip.parent / "review").resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    info = probe(clip)
    video, audio = media_summary(info)
    if not video.get("width") or not video.get("height"):
        print(f"no decodable video stream: {clip}", file=sys.stderr)
        return 1
    frames = decode_frames(clip, int(video["width"]), int(video["height"]))
    metrics = {
        "schema": "rheo-clip-review/1",
        "path": str(clip),
        "label": label,
        "bytes": clip.stat().st_size,
        "video": video,
        "audio": audio,
        **frame_metrics(frames),
    }
    metrics_path = out_dir / f"{label}_metrics.json"
    metrics_path.write_text(json.dumps(metrics, indent=2) + "\n")
    outputs = {"metrics": str(metrics_path)}
    if not args.no_sheet:
        sheet_path = out_dir / f"{label}_sheet.png"
        make_sheet(frames, args.sheet_frames, sheet_path)
        outputs["sheet"] = str(sheet_path)
    if args.ref is not None:
        pair_path = out_dir / f"{label}_source_vs_render.png"
        index = max(0, min(args.pair_frame, len(frames) - 1))
        make_pair(frames[index], args.ref.resolve(), pair_path)
        outputs["pair"] = str(pair_path)
    if not args.no_preview:
        preview_path = out_dir / f"{label}_preview.mp4"
        write_preview(clip, preview_path, args.preview_seconds)
        outputs["preview"] = str(preview_path)

    print(f"clip: {clip}")
    print(
        "video: {codec} {profile} {width}x{height} {pix_fmt} {fr} fps; "
        "audio: {acodec} {arate} Hz {ach} ch".format(
            codec=video.get("codec"),
            profile=video.get("profile"),
            width=video.get("width"),
            height=video.get("height"),
            pix_fmt=video.get("pix_fmt"),
            fr=video.get("r_frame_rate"),
            acodec=audio.get("codec"),
            arate=audio.get("sample_rate"),
            ach=audio.get("channels"),
        )
    )
    print(
        f"luma: {metrics['luma']['min']}..{metrics['luma']['max']} mean {metrics['luma']['mean']} "
        f"(central {metrics['central_luma_mean']}); clip {metrics['clipping_percent']}% "
        f"nearwhite {metrics['nearwhite_percent']}%"
    )
    delta = metrics["frame_delta"]
    print(f"delta: mean {delta['mean']} p95 {delta['p95']} max {delta['max']}")
    for kind, path in outputs.items():
        print(f"{kind}: {path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
