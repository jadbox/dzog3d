#!/usr/bin/env python3
"""Crop the regions a grounding model marked in a source frame.

The model returns boxes in whatever convention its chat template uses; Qwen-VL
uses 0..1000 whatever the image size, so a box is normalized before it is used.
Nothing here decides *what* a region is: the name is the model's claim, the crop
is the footage's own pixels, and both are recorded with the source frame. A crop
that does not look like its label is a rejected claim, not a body.

  ground_regions.py --frame FRAME --boxes BOXES.txt --out DIR [--margin 0.12]

BOXES.txt: one `name [x0,y0,x1,y1]` per line, in model coordinates.
Writes DIR/<slug>.png and DIR/regions.json with provenance.
"""
import argparse
import json
import os
import re

import numpy as np
from PIL import Image

BOX = re.compile(r"^\s*([A-Za-z][\w '\-]*?)\s*\[\s*([-\d.]+)\s*,\s*([-\d.]+)\s*,\s*([-\d.]+)\s*,\s*([-\d.]+)\s*\]")


def parse(path):
    regions = []
    for line in open(path):
        match = BOX.match(line)
        if not match:
            continue
        name = match.group(1).strip()
        box = [float(v) for v in match.groups()[1:]]
        regions.append((name, box))
    return regions


def slug(name):
    return re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--frame", required=True)
    parser.add_argument("--boxes", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--margin", type=float, default=0.12)
    parser.add_argument("--model", default="Qwen3VL-8B-Instruct-Q4_K_M")
    # A region whose crop does not show its label is rejected, not relabelled.
    parser.add_argument("--rejected", nargs="*", default=[])
    args = parser.parse_args()

    image = Image.open(args.frame).convert("RGB")
    width, height = image.size
    os.makedirs(args.out, exist_ok=True)
    parsed = parse(args.boxes)
    # A grounding model states boxes in 0..1000 whatever the image size; if any
    # coordinate leaves the frame, the whole file is in that convention.
    normalized = any(
        max(box[0], box[2]) > width or max(box[1], box[3]) > height
        for _, box in parsed
    )
    # 0..1000 is a fraction of the frame on each axis, not a pixel count.
    to_pixels = (lambda v, axis: v / 1000.0 * (width if axis == 0 else height)) \
        if normalized else (lambda v, axis: v)
    regions = []
    for name, box in parsed:
        x0, y0, x1, y1 = (to_pixels(v, i % 2) for i, v in enumerate(box))
        x0, x1 = sorted((x0, x1))
        y0, y1 = sorted((y0, y1))
        mx, my = (x1 - x0) * args.margin, (y1 - y0) * args.margin
        crop = [
            int(max(0, np.floor(x0 - mx))),
            int(max(0, np.floor(y0 - my))),
            int(min(width, np.ceil(x1 + mx))),
            int(min(height, np.ceil(y1 + my))),
        ]
        if crop[2] <= crop[0] or crop[3] <= crop[1]:
            print(f"{name}: box outside the frame, skipped")
            continue
        path = os.path.join(args.out, slug(name) + ".png")
        image.crop(tuple(crop)).save(path)
        regions.append(
            {
                "name": name,
                "model_box": box,
                "model_normalized": normalized,
                "pixels": crop,
                "normalized": [round(v / width if i % 2 == 0 else v / height, 4)
                               for i, v in enumerate(crop)],
                "crop": os.path.relpath(path),
                "source_frame": os.path.basename(args.frame),
                "model": args.model,
                "provenance": "observed-region (the footage's own pixels)",
                "verdict": "rejected" if slug(name) in args.rejected
                or name in args.rejected else "accepted",
            }
        )
        print(f"{name}: {crop} -> {path}")
    with open(os.path.join(args.out, "regions.json"), "w") as handle:
        json.dump({"frame": args.frame, "width": width, "height": height,
                   "regions": regions}, handle, indent=2)


if __name__ == "__main__":
    main()
