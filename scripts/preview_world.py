#!/usr/bin/env python3
"""Fast still preview of an unfolded world using existing dzog-play flags.

Runs `dzog-play --bundle BUNDLE --play --walk --frames N --width W --height H
--ssaa S --fps F --preview <out>/frames` (no AV1 encode), keeping the PNG
frames and building a contact sheet when PIL is available.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PLAY = ROOT / "target/fast/dzog-play"

try:
    from PIL import Image, ImageDraw, ImageFont
except Exception:  # pragma: no cover
    Image = None
    ImageDraw = None
    ImageFont = None


def sha256_file(path: Path) -> str | None:
    if not path.exists() or not path.is_file():
        return None
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def parse_size(text: str) -> tuple[int, int]:
    cleaned = text.strip().lower().replace("×", "x")
    parts = cleaned.split("x")
    if len(parts) != 2:
        raise argparse.ArgumentTypeError(f"size must be WxH, got {text!r}")
    try:
        width, height = int(parts[0]), int(parts[1])
    except ValueError as error:
        raise argparse.ArgumentTypeError(f"size must be WxH, got {text!r}") from error
    if width < 1 or height < 1:
        raise argparse.ArgumentTypeError(f"size must be positive, got {text!r}")
    return width, height


def font(size: int = 12):
    if ImageFont is None:
        return None
    try:
        return ImageFont.truetype("/usr/share/fonts/TTF/DejaVuSans.ttf", size)
    except Exception:
        try:
            return ImageFont.load_default()
        except Exception:
            return None


def build_contact_sheet(frames: list[Path], out_path: Path, thumb_width: int = 384) -> Path | None:
    if Image is None:
        print("preview_world: PIL unavailable; skipping contact sheet", file=sys.stderr)
        return None
    if not frames:
        return None
    thumbs: list[tuple[Path, object]] = []
    for frame in frames:
        try:
            image = Image.open(frame).convert("RGB")
        except Exception as error:
            print(f"preview_world: cannot read {frame}: {error}", file=sys.stderr)
            continue
        width, height = image.size
        if width > thumb_width:
            scale = thumb_width / float(width)
            image = image.resize(
                (max(1, int(round(width * scale))), max(1, int(round(height * scale)))),
                Image.Resampling.LANCZOS if hasattr(Image, "Resampling") else Image.LANCZOS,
            )
        thumbs.append((frame, image))
    if not thumbs:
        return None
    cols = 1 if len(thumbs) == 1 else 2 if len(thumbs) <= 4 else 3
    rows = (len(thumbs) + cols - 1) // cols
    pad = 8
    label_h = 20
    cell_w = max(image.size[0] for _, image in thumbs)
    cell_h = max(image.size[1] for _, image in thumbs) + label_h
    sheet_w = pad + cols * (cell_w + pad)
    sheet_h = pad + rows * (cell_h + pad)
    sheet = Image.new("RGB", (sheet_w, sheet_h), (16, 18, 22))
    draw = ImageDraw.Draw(sheet)
    fnt = font(12)
    for index, (frame, image) in enumerate(thumbs):
        col, row = index % cols, index // cols
        x = pad + col * (cell_w + pad)
        y = pad + row * (cell_h + pad)
        draw.text((x + 2, y + 2), f"{frame.stem}  {image.size[0]}x{image.size[1]}", fill=(220, 224, 232), font=fnt)
        sheet.paste(image, (x, y + label_h))
    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path)
    return out_path


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__.splitlines()[0],
        epilog=(
            "Examples:\n"
            "  preview_world.py --bundle out/unfolded.lvl --frames 4 --size 640x360\n"
            "  preview_world.py --bundle out/unfolded.lvl --frames 8 --size 1280x720 --ssaa 1 --warmup 0\n"
            "\n"
            "Outputs: <out-dir>/frames/frame_NNNN.png, <out-dir>/contact_sheet.png"
            " (unless --no-contact-sheet), <out-dir>/preview.json.\n"
            "Preview dir defaults to /tmp/opencode/world_preview/<name>.\n"
        ),
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--bundle", required=True, help="unfolded bundle (.lvl) to play")
    parser.add_argument("--out-dir", default="", help="preview dir (default /tmp/opencode/world_preview/<name>)")
    parser.add_argument("--name", default="", help="preview name (default bundle stem)")
    parser.add_argument("--frames", type=int, default=144, help="timeline frames (default 144 = 6 s @ 24 fps)")
    parser.add_argument("--samples", type=int, default=6, help="evenly sampled stills across the timeline (0 = all frames)")
    parser.add_argument("--size", type=parse_size, default=(640, 360), help="WxH (default 640x360)")
    parser.add_argument("--width", type=int, default=0, help="override --size width")
    parser.add_argument("--height", type=int, default=0, help="override --size height")
    parser.add_argument("--ssaa", type=int, default=1, help="supersample factor 1..4 (default 1)")
    parser.add_argument("--fps", type=float, default=24.0, help="walk frame rate (default 24)")
    parser.add_argument("--warmup", type=int, default=8, help="pre-roll frames via RHEO_WARMUP (default 8; 0 skips convergence)")
    parser.add_argument("--play", default=str(PLAY), help="dzog-play binary (default target/fast/dzog-play)")
    parser.add_argument("--no-contact-sheet", action="store_true", help="keep frames only")
    parser.add_argument("--observed-start", action="store_true", help="do not set RHEO_HOLON_START (observed start instead of inferred)")
    parser.add_argument("--params", default="", help="optional RunConfig params JSON passed to dzog-play")
    parser.add_argument("--timeout", type=float, default=900.0)
    args = parser.parse_args()

    bundle = Path(args.bundle)
    if not bundle.exists() or not bundle.is_file():
        print(f"preview_world: missing bundle {bundle}", file=sys.stderr)
        return 2
    if args.frames < 1:
        print("preview_world: --frames must be >= 1", file=sys.stderr)
        return 2
    if args.samples < 0:
        print("preview_world: --samples must be >= 0", file=sys.stderr)
        return 2
    expected_frames = args.samples if args.samples > 0 else args.frames
    if args.warmup < 0:
        print("preview_world: --warmup must be >= 0", file=sys.stderr)
        return 2
    width, height = args.size
    if args.width > 0:
        width = args.width
    if args.height > 0:
        height = args.height
    if width < 1 or height < 1:
        print("preview_world: width/height must be positive", file=sys.stderr)
        return 2
    ssaa = max(1, min(4, args.ssaa))
    name = args.name or bundle.stem
    out_dir = Path(args.out_dir) if args.out_dir else Path("/tmp/opencode/world_preview") / name
    frames_dir = out_dir / "frames"
    frames_dir.mkdir(parents=True, exist_ok=True)
    for stale in frames_dir.glob("frame_*.png"):
        stale.unlink()

    cmd = [
        args.play,
        "--bundle",
        str(bundle),
        "--play",
        "--walk",
        "--frames",
        str(args.frames),
        "--width",
        str(width),
        "--height",
        str(height),
        "--ssaa",
        str(ssaa),
        "--fps",
        str(args.fps),
        "--preview",
        str(frames_dir),
    ]
    if args.samples > 0:
        cmd += ["--preview-samples", str(args.samples)]
    if args.params:
        cmd += ["--params", str(Path(args.params).resolve())]
    env = os.environ.copy()
    if args.observed_start:
        env.pop("RHEO_HOLON_START", None)
    else:
        env.setdefault("RHEO_HOLON_START", "1")
    env["RHEO_WARMUP"] = str(args.warmup)

    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            cwd=ROOT,
            env=env,
            timeout=args.timeout,
        )
        rc, out, err = proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired as error:
        rc, out, err = 124, "", f"TIMEOUT {error}"
    seconds = round(time.perf_counter() - t0, 3)
    print(f"[preview] rc={rc} in {seconds:.2f}s", flush=True)
    if rc != 0:
        tail = (err or out).strip().splitlines()[-8:]
        print("\n".join(tail), file=sys.stderr, flush=True)
        return 1

    frames = sorted(frames_dir.glob("frame_*.png"))
    if not frames:
        print("preview_world: dzog-play recorded no frames", file=sys.stderr)
        return 1
    if len(frames) < expected_frames:
        print(
            f"preview_world: warning: expected {expected_frames} frames, found {len(frames)}",
            file=sys.stderr,
        )
    sheet_path = None
    if not args.no_contact_sheet:
        sheet_path = build_contact_sheet(frames, out_dir / "contact_sheet.png")

    meta = {
        "schema": "rheo-world-preview/1",
        "name": name,
        "bundle": {
            "path": str(bundle),
            "sha256": sha256_file(bundle),
        },
        "config": {
            "frames": args.frames,
            "samples": args.samples,
            "width": width,
            "height": height,
            "ssaa": ssaa,
            "fps": args.fps,
            "warmup": args.warmup,
            "holon_start": not args.observed_start,
        },
        "command": cmd,
        "seconds": seconds,
        "frames_dir": str(frames_dir),
        "frames": [
            {"path": str(path), "sha256": sha256_file(path), "bytes": path.stat().st_size}
            for path in frames
        ],
        "contact_sheet": str(sheet_path) if sheet_path else None,
        "returncode": rc,
    }
    meta_path = out_dir / "preview.json"
    meta_path.write_text(json.dumps(meta, indent=2) + "\n")
    sheet_note = f", sheet {sheet_path.name}" if sheet_path else ""
    print(f"preview: {out_dir} ({len(frames)} frames{sheet_note})")
    print(f"frames: {frames_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
