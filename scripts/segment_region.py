#!/usr/bin/env python3
"""Silhouette inside a grounded box, by the region's own border.

A grounding model gives a box. A box is a support, not a body: its width is the
box's width. The body is what differs from the region's *own* border, so the
rule here is one law with no per-object tuning:

  background  = per-channel median of the ring *around* the box (outside it)
  spread      = 1.4826 * MAD of that ring (a robust sigma), floored
  foreground  = a pixel whose largest normalized channel distance exceeds k

Every 4-connected foreground component covering at least `min-fraction` of the
box is part of the body, so a held weapon or a separate limb is not lost; a
speck is. Colours are read in sRGB triples, enough to separate a figure from a
wall of another value.

  segment_region.py --frame FRAME --box x0,y0,x1,y1 --out DIR [--k 3.0]
                    [--ring 0.25] [--min-fraction 0.02]

Writes DIR/mask.png (white = body, at frame resolution) and DIR/mask.json with
the measured bbox, the thresholds used, and the pixel count. Prints the bbox.
"""
import argparse
import json
import os

import numpy as np
from PIL import Image

FLOOR = 2.0  # noise floor in 8-bit levels; a flat wall has a real spread


def ring_around(shape, box, ring):
    """The band outside `box`, `ring` of the box size deep, as a boolean mask."""
    height, width = shape
    x0, y0, x1, y1 = box
    band_y = max(1, int(round((y1 - y0) * ring)))
    band_x = max(1, int(round((x1 - x0) * ring)))
    outer = (max(0, y0 - band_y), min(height, y1 + band_y),
             max(0, x0 - band_x), min(width, x1 + band_x))
    mask = np.zeros((height, width), dtype=bool)
    mask[outer[0]:outer[1], outer[2]:outer[3]] = True
    mask[y0:y1, x0:x1] = False
    return mask


def flood(foreground, start):
    """4-connected component of `foreground` holding `start`."""
    height, width = foreground.shape
    seen = np.zeros_like(foreground)
    component = np.zeros_like(foreground)
    stack = [start]
    seen[start] = True
    while stack:
        y, x = stack.pop()
        component[y, x] = True
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            ny, nx = y + dy, x + dx
            if 0 <= ny < height and 0 <= nx < width and foreground[ny, nx] and not seen[ny, nx]:
                seen[ny, nx] = True
                stack.append((ny, nx))
    return component


def parts(foreground, minimum):
    """Union of 4-connected components covering at least `minimum` pixels."""
    height, width = foreground.shape
    seen = np.zeros_like(foreground)
    body = np.zeros_like(foreground)
    for y in range(height):
        for x in range(width):
            if not foreground[y, x] or seen[y, x]:
                continue
            stack = [(y, x)]
            seen[y, x] = True
            component = []
            while stack:
                cy, cx = stack.pop()
                component.append((cy, cx))
                for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    ny, nx = cy + dy, cx + dx
                    if 0 <= ny < height and 0 <= nx < width and foreground[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        stack.append((ny, nx))
            if len(component) >= minimum:
                for cy, cx in component:
                    body[cy, cx] = True
    return body


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--frame", required=True)
    parser.add_argument("--box", required=True, help="x0,y0,x1,y1 pixels")
    parser.add_argument("--out", required=True)
    parser.add_argument("--k", type=float, default=3.0)
    parser.add_argument("--ring", type=float, default=0.25)
    parser.add_argument("--min-fraction", type=float, default=0.02)
    args = parser.parse_args()

    image = np.asarray(Image.open(args.frame).convert("RGB"), dtype=np.float32)
    x0, y0, x1, y1 = (int(v) for v in args.box.split(","))
    region = image[y0:y1, x0:x1]
    height, width = region.shape[:2]

    surround = image[ring_around(image.shape[:2], (x0, y0, x1, y1), args.ring)]
    median = np.median(surround, axis=0)
    mad = np.median(np.abs(surround - median), axis=0) * 1.4826
    spread = np.maximum(mad, FLOOR)

    distance = np.abs(region - median) / spread
    foreground = distance.max(axis=2) > args.k

    body = parts(foreground, max(4, int(args.min_fraction * height * width)))
    ys, xs = np.nonzero(body)
    if len(ys) == 0:
        raise SystemExit("no silhouette: the region is its own border")

    mask = np.zeros(image.shape[:2], dtype=np.uint8)
    mask[y0:y1, x0:x1] = body.astype(np.uint8) * 255
    os.makedirs(args.out, exist_ok=True)
    Image.fromarray(mask).save(os.path.join(args.out, "mask.png"))
    bbox = [x0 + int(xs.min()), y0 + int(ys.min()), x0 + int(xs.max()) + 1, y0 + int(ys.max()) + 1]
    record = {
        "source_frame": os.path.basename(args.frame),
        "box": [x0, y0, x1, y1],
        "silhouette_bbox": bbox,
        "pixels": int(body.sum()),
        "box_pixels": int(body.size),
        "fill_fraction": round(float(body.sum()) / float(body.size), 4),
        "background_median": [round(float(v), 1) for v in median],
        "spread": [round(float(v), 2) for v in spread],
        "k": args.k,
        "ring": args.ring,
        "min_fraction": args.min_fraction,
        "provenance": "measured-silhouette (region's own border)",
    }
    with open(os.path.join(args.out, "mask.json"), "w") as handle:
        json.dump(record, handle, indent=2)
    print(json.dumps({"silhouette_bbox": bbox, "pixels": record["pixels"],
                      "fill_fraction": record["fill_fraction"]}))


if __name__ == "__main__":
    main()
