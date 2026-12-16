#!/usr/bin/env python3
"""Place a pickup from one frame and one box.

    python3 scripts/pickup_from_box.py --frame FRAME.png --box x0,y0,x1,y1 [--pitch 5.1]

The box is in the frame's own pixels. The floor cue measures the support (distance and
height) from the box and the camera height; the crop becomes the sprite, its silhouette is
its coverage, and the world places it as a billboard at that support. Prints the record so
the placement can be checked before any render.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image


def silhouette(crop):
    import numpy as np

    a = np.asarray(crop.convert('RGB'), dtype=np.float32)
    border = np.concatenate([a[0], a[-1], a[:, 0], a[:, -1]])
    background = np.median(border, axis=0)
    distance = np.linalg.norm(a - background, axis=2)
    cut = max(float(np.percentile(distance, 35)), 6.0)
    alpha = np.clip((distance - cut) / cut, 0.0, 1.0)
    rgba = crop.convert('RGBA')
    out = np.asarray(rgba).copy()
    out[..., 3] = (alpha * 255.0).round().astype('uint8')
    return Image.fromarray(out, 'RGBA')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--frame', required=True)
    parser.add_argument('--box', required=True, help='x0,y0,x1,y1 in frame pixels')
    parser.add_argument('--pitch', type=float, default=5.1)
    parser.add_argument('--evidence', default='/mnt/storage/opencode/wolf3d_test/evidence3.json')
    parser.add_argument('--guard', default='/tmp/opencode/bodies_final.json')
    parser.add_argument('--out', default='/tmp/opencode/bodies_pickup.json')
    args = parser.parse_args()

    box = tuple(int(float(v)) for v in args.box.split(','))
    if len(box) != 4 or box[2] <= box[0] or box[3] <= box[1]:
        sys.exit('box must be x0,y0,x1,y1 with x1>x0 and y1>y0')

    cue = subprocess.run(
        ['target/fast/dzog-tool', 'evaluate', 'floor-cue',
         '--evidence', args.evidence,
         '--frame', Path(args.frame).name,
         '--bbox', ','.join(str(v) for v in box),
         '--pitch', str(args.pitch)],
        capture_output=True, text=True)
    if cue.returncode != 0:
        sys.exit('floor cue failed: ' + cue.stderr.strip())
    measured = json.loads(cue.stdout.strip().splitlines()[-1])

    crop = silhouette(Image.open(args.frame).convert('RGB').crop(box))
    guard = json.loads(Path(args.guard).read_text())[0]
    item = {
        'height_m': measured['height_m'],
        'distance_m': measured['distance_m'],
        'kind': 'item',
        'provenance': 'measured-floor-cue, observed sprite (' + Path(args.frame).name + ')',
        'color': [0.6, 0.45, 0.3],
        'lateral_m': -0.7,
        'sample': {'width': crop.width, 'height': crop.height,
                   'rgba': list(crop.tobytes())},
    }
    Path(args.out).write_text(json.dumps([guard, item]))
    alpha = crop.getchannel('A').tobytes()
    opaque = sum(1 for v in alpha if v > 128)
    print('support  %.2f m away, %.3f m tall (floor cue: %s)'
          % (measured['distance_m'], measured['height_m'], measured['provenance']))
    print('sprite   %dx%d px, %.1f%% opaque' % (crop.width, crop.height,
          100.0 * opaque / (crop.width * crop.height)))
    print('written  ' + args.out)


if __name__ == '__main__':
    main()