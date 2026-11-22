#!/usr/bin/env python3
"""Find monster close-ups in gameplay footage.

Doom-era monsters are the rare saturated brown/red vertical blobs in a
grey-green techbase. This scanner segments those pixels, keeps compact
vertical components in the game view, clusters overlapping detections into
tracks, and writes a contact sheet of the best frames. It is a mining tool:
the frames are references, not engine assets.

Usage:
    python3 scripts/monster_scan.py sources/doom_gameplay_raw.webm \
        --out /tmp/opencode/monster_scan --fps 4
"""

import argparse
import json
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


def extract(video: Path, out: Path, fps: float) -> list[Path]:
    out.mkdir(parents=True, exist_ok=True)
    if not any(out.glob("f_*.png")):
        subprocess.run(
            [
                "ffmpeg", "-v", "error", "-y", "-i", str(video),
                "-vf", f"fps={fps}", str(out / "f_%05d.png"),
            ],
            check=True,
        )
    return sorted(out.glob("f_*.png"))


def components(mask: np.ndarray, limit: int = 60_000):
    """4-connected components on a downsampled mask; boxes in small pixels."""
    h, w = mask.shape
    seen = np.zeros((h, w), dtype=bool)
    found = []
    for y in range(h):
        for x in range(w):
            if not mask[y, x] or seen[y, x]:
                continue
            stack = [(y, x)]
            seen[y, x] = True
            count = 0
            min_x = max_x = x
            min_y = max_y = y
            while stack:
                cy, cx = stack.pop()
                count += 1
                if count > limit:
                    break
                if cx < min_x:
                    min_x = cx
                if cx > max_x:
                    max_x = cx
                if cy < min_y:
                    min_y = cy
                if cy > max_y:
                    max_y = cy
                for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
                    if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        stack.append((ny, nx))
            if count <= limit:
                found.append((count, min_x, min_y, max_x, max_y))
    return found


def scan(frame_paths: list[Path], out: Path) -> list[dict]:
    detections = []
    for index, path in enumerate(frame_paths):
        image = Image.open(path).convert("RGB")
        width, height = image.size
        view_h = int(height * 0.78)  # HUD and the player's weapon live below.
        hsv = np.asarray(image.convert("HSV"), dtype=np.uint8)
        h, s, v = hsv[..., 0], hsv[..., 1], hsv[..., 2]
        # Brown/orange skin, red eyes/wounds, and a narrow green-brown band
        # for former humans. Exclude the dark weapon and pale walls by
        # saturation and value.
        brown = ((h < 46) | (h > 220)) & (s > 92) & (v > 45) & (v < 246)
        green = (h >= 46) & (h < 72) & (s > 120) & (v > 45) & (v < 210)
        mask = (brown | green)[:view_h, :]
        small = mask[::2, ::2]
        for count, min_x, min_y, max_x, max_y in components(small):
            box_w = (max_x - min_x + 1) * 2
            box_h = (max_y - min_y + 1) * 2
            area = count * 4
            if area < 140 or box_w < 5 or box_h < 10:
                continue
            # A wall or floor fills a large part of the view; a monster is a
            # compact body with sky/wall around it.
            if box_w > width * 0.45 or box_h > view_h * 0.80:
                continue
            aspect = box_h / box_w
            if aspect < 1.05 or aspect > 8.0:
                continue
            density = area / max(1, box_w * box_h)
            if density < 0.24:
                continue
            # A compact vertical body, not a floor band or a wall stripe.
            x0 = min_x * 2
            y0 = min_y * 2
            x1 = min(max_x * 2 + 2, width)
            y1 = min(max_y * 2 + 2, view_h)
            # The player's hand/weapon is bottom-centre; reject that column.
            centre = (x0 + x1) * 0.5
            if y1 > view_h - 18 and abs(centre - width * 0.5) < width * 0.22:
                continue
            # Red-dominant sprites (cacodemon/lost soul) are rare in the
            # grey-green techbase; brown humanoids still score on shape.
            red = (((h < 14) | (h > 238)) & (s > 140) & (v > 80)).astype(bool)
            red_frac = float(red[y0:y1, x0:x1].mean()) if x1 > x0 and y1 > y0 else 0.0
            score = area * min(aspect, 3.0) * (0.5 + density) * (1.0 + 2.5 * red_frac)
            detections.append(
                {
                    "frame": index,
                    "path": str(path),
                    "time": index,
                    "box": [x0, y0, x1, y1],
                    "area": int(area),
                    "aspect": round(float(aspect), 3),
                    "density": round(float(density), 3),
                    "score": round(float(score), 1),
                }
            )
    # Cluster detections by overlapping bbox in nearby frames; keep the best
    # frame per track, so a walk cycle does not fill the sheet with clones.
    detections.sort(key=lambda item: item["score"], reverse=True)
    tracks = []
    for det in detections:
        x0, y0, x1, y1 = det["box"]
        matched = None
        for track in tracks:
            bx0, by0, bx1, by1 = track["box"]
            ix = max(0, min(x1, bx1) - max(x0, bx0))
            iy = max(0, min(y1, by1) - max(y0, by0))
            inter = ix * iy
            union = (x1 - x0) * (y1 - y0) + (bx1 - bx0) * (by1 - by0) - inter
            if union > 0 and inter / union > 0.25 and abs(det["frame"] - track["frame"]) < 24:
                matched = track
                break
        if matched is None:
            tracks.append(det)
    tracks.sort(key=lambda item: item["score"], reverse=True)
    return tracks[:24]


def sheet(tracks: list[dict], out: Path) -> None:
    cols, rows = 4, 6
    tw, th = 320, 210
    canvas = Image.new("RGB", (cols * tw, rows * th), (18, 18, 20))
    draw = ImageDraw.Draw(canvas)
    for index, track in enumerate(tracks):
        image = Image.open(track["path"]).convert("RGB")
        x0, y0, x1, y1 = track["box"]
        x0 = max(0, x0 - 30)
        y0 = max(0, y0 - 30)
        x1 = min(image.width, x1 + 30)
        y1 = min(image.height, y1 + 30)
        crop = image.crop((x0, y0, x1, y1))
        crop.thumbnail((tw - 12, th - 30))
        cx = (index % cols) * tw
        cy = (index // cols) * th
        canvas.paste(crop, (cx + 6, cy + 22))
        draw.text(
            (cx + 6, cy + 4),
            f"#{index} frame {track['frame']}  score {track['score']}",
            fill=(255, 240, 170),
        )
    canvas.save(out, quality=92)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("video", type=Path)
    parser.add_argument("--out", type=Path, default=Path("/tmp/opencode/monster_scan"))
    parser.add_argument("--fps", type=float, default=4.0)
    parser.add_argument("--sheet", type=Path, default=Path("out/testing/monster_candidates.jpg"))
    args = parser.parse_args()
    frames = extract(args.video, args.out, args.fps)
    tracks = scan(frames, args.out)
    args.sheet.parent.mkdir(parents=True, exist_ok=True)
    sheet(tracks, args.sheet)
    (args.out / "tracks.json").write_text(json.dumps(tracks, indent=2))
    for index, track in enumerate(tracks[:6]):
        print(index, track["frame"], track["box"], track["score"])
    print(f"{len(tracks)} tracks -> {args.sheet}")


if __name__ == "__main__":
    main()
