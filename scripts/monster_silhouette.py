#!/usr/bin/env python3
"""Find backlit monster silhouettes in gameplay footage.

Projectiles and explosions are bright, short-lived, saturated blobs. A monster
in a dark room is the opposite: a compact dark body against a bright doorway or
wall. This pass segments dark components, requires a bright surrounding ring,
tracks them across frames, and writes a contact sheet. It is the complement to
monster_scan.py, not a replacement: colour finds brown/green bodies; silhouette
finds the backlit ones the colour pass misses.

Usage:
    python3 scripts/monster_silhouette.py sources/doom_gameplay_raw.webm \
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
                min_x = min(min_x, cx)
                max_x = max(max_x, cx)
                min_y = min(min_y, cy)
                max_y = max(max_y, cy)
                for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
                    if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        stack.append((ny, nx))
            if count <= limit:
                found.append((count, min_x, min_y, max_x, max_y))
    return found


def scan(frame_paths: list[Path]) -> list[dict]:
    detections = []
    for index, path in enumerate(frame_paths):
        image = Image.open(path).convert("RGB")
        width, height = image.size
        view_h = int(height * 0.78)
        hsv = np.asarray(image.convert("HSV"), dtype=np.uint8)
        s, v = hsv[..., 1], hsv[..., 2]
        dark = (v < 105) & (v > 8) & (s > 12)
        small = dark[:view_h, :][::2, ::2]
        for count, min_x, min_y, max_x, max_y in components(small):
            x0, y0 = min_x * 2, min_y * 2
            x1 = min(max_x * 2 + 2, width)
            y1 = min(max_y * 2 + 2, view_h)
            box_w, box_h = x1 - x0, y1 - y0
            area = count * 4
            if area < 500 or box_w < 12 or box_h < 24:
                continue
            if box_w > width * 0.40 or box_h > view_h * 0.80:
                continue
            # Decorative black borders frame the source; they are not bodies.
            if x0 < 40 or x1 > width - 40:
                continue
            aspect = box_h / box_w
            if aspect < 0.70 or aspect > 5.0:
                continue
            # The body must sit near the floor.
            if y1 < view_h * 0.55:
                continue
            centre = (x0 + x1) * 0.5
            if y1 > view_h - 18 and abs(centre - width * 0.5) < width * 0.22:
                continue
            body = float(v[y0:y1, x0:x1].mean())
            ring = v[max(0, y0 - 22):min(view_h, y1 + 22),
                     max(0, x0 - 22):min(width, x1 + 22)]
            # A dim room still has a lit doorway behind the body; use the
            # bright part of the ring, not the mean that includes the room.
            rim = float(np.percentile(ring, 90))
            if rim - body < 24.0:
                continue
            score = area * min(aspect, 3.0) * (rim - body) / 100.0
            detections.append(
                {
                    "frame": index,
                    "path": str(path),
                    "box": [x0, y0, x1, y1],
                    "area": area,
                    "aspect": round(float(aspect), 3),
                    "rim": round(rim - body, 1),
                    "score": round(float(score), 1),
                }
            )
    # Tracks: overlap across adjacent frames. A single frame is an effect or a
    # poster; a body persists.
    tracks = []
    for det in sorted(detections, key=lambda item: item["frame"]):
        x0, y0, x1, y1 = det["box"]
        best = None
        best_iou = 0.0
        for track in tracks:
            if det["frame"] - track["frame"] > 2:
                continue
            bx0, by0, bx1, by1 = track["box"]
            ix = max(0, min(x1, bx1) - max(x0, bx0))
            iy = max(0, min(y1, by1) - max(y0, by0))
            inter = ix * iy
            union = (x1 - x0) * (y1 - y0) + (bx1 - bx0) * (by1 - by0) - inter
            if union > 0 and inter / union > 0.20 and inter / union > best_iou:
                best = track
                best_iou = inter / union
        if best is None:
            tracks.append({**det, "hits": 1, "first": det["frame"]})
        else:
            best["hits"] += 1
            best["frame"] = det["frame"]
            best["path"] = det["path"]
            best["box"] = det["box"]
            if det["score"] > best["score"]:
                best.update(det)
    tracks = [track for track in tracks if track["hits"] >= 2]
    tracks.sort(key=lambda item: (item["hits"], item["score"]), reverse=True)
    return tracks[:24]


def sheet(tracks: list[dict], out: Path) -> None:
    cols, rows = 4, 6
    tw, th = 320, 240
    canvas = Image.new("RGB", (cols * tw, rows * th), (18, 18, 20))
    draw = ImageDraw.Draw(canvas)
    for index, track in enumerate(tracks):
        image = Image.open(track["path"]).convert("RGB")
        x0, y0, x1, y1 = track["box"]
        crop = image.crop((max(0, x0 - 24), max(0, y0 - 24),
                           min(image.width, x1 + 24), min(image.height, y1 + 24)))
        crop = crop.resize((crop.width * 2, crop.height * 2), Image.LANCZOS)
        crop.thumbnail((tw - 12, th - 32))
        cx = (index % cols) * tw
        cy = (index // cols) * th
        canvas.paste(crop, (cx + 6, cy + 24))
        draw.text((cx + 6, cy + 4),
                  f"#{index} f{track['frame']} hits {track['hits']} rim {track['rim']}",
                  fill=(255, 240, 170))
    canvas.save(out, quality=92)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("video", type=Path)
    parser.add_argument("--out", type=Path, default=Path("/tmp/opencode/monster_scan"))
    parser.add_argument("--fps", type=float, default=4.0)
    parser.add_argument("--sheet", type=Path,
                        default=Path("out/testing/monster_silhouettes.jpg"))
    args = parser.parse_args()
    frames = extract(args.video, args.out, args.fps)
    tracks = scan(frames)
    args.sheet.parent.mkdir(parents=True, exist_ok=True)
    sheet(tracks, args.sheet)
    (args.out / "silhouettes.json").write_text(json.dumps(tracks, indent=2))
    for index, track in enumerate(tracks[:8]):
        print(index, track["frame"], track["box"], track["hits"], track["rim"])
    print(f"{len(tracks)} silhouette tracks -> {args.sheet}")


if __name__ == "__main__":
    main()
