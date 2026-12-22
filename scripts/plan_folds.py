#!/usr/bin/env python3
"""Add irregular cloth folds to a body plan as segments -- data, not code.

    python3 scripts/plan_folds.py in.json out.json [count] [seed]

A fold is a capsule on the garment's own surface: 10-25 cm long, 2-5 cm proud,
and carrying the garment's optics. Real cloth is irregular: the script varies
length, depth and angle per fold, and adds compression creases at the waist.
The plan is the generator's output, so this needs no compiler.
"""
import json
import math
import random
import sys


def main():
    src, dst = sys.argv[1], sys.argv[2]
    count = int(sys.argv[3]) if len(sys.argv) > 3 else 7
    seed = int(sys.argv[4]) if len(sys.argv) > 4 else 7
    rng = random.Random(seed)
    plan = json.load(open(src))
    segs = plan['segments']
    tunic = max(
        (i for i, s in enumerate(segs)
         if s['role'] == 'Cloth' and abs(s['a'][0]) < 0.05 and abs(s['b'][0]) < 0.05
         and s['a'][1] > s['b'][1] and s['radius'] > 0.10),
        key=lambda i: segs[i]['radius'],
    )
    t = segs[tunic]
    ax, ay, az = t['a']
    bx, by, bz = t['b']
    ra = t['radius']
    rb = t.get('radius_b', 0.0) or ra

    def fold(angle, f0, f1, r, taper, parent, lean=0.0):
        pts = []
        for k, f in enumerate((f0, f1)):
            a = angle + lean * (k / 1.0)
            ca, sa = math.cos(a), math.sin(a)
            rad = ra + (rb - ra) * f + r * 0.45
            pts.append((ax + (bx - ax) * f + ca * rad,
                        ay + (by - ay) * f,
                        az + (bz - az) * f + sa * rad))
        segs.append({
            'layer': 'Armor',
            'role': 'Cloth',
            'a': list(pts[0]),
            'b': list(pts[1]),
            'radius': r,
            'radius_b': r * taper,
            'blend': 0.014,
            'relief': 0.004,
            'phase': [0.0, 0.0, 0.0],
            'attack': [0.0, 0.0, 0.0],
            'parent': parent,
        })

    for i in range(count):
        angle = 2.0 * math.pi * (i + rng.uniform(-0.25, 0.25)) / count
        f0 = rng.uniform(0.12, 0.30)
        f1 = rng.uniform(0.82, 0.97)
        r = rng.uniform(0.022, 0.048)
        fold(angle, f0, f1, r, rng.uniform(0.45, 0.8), tunic, rng.uniform(-0.45, 0.45))
    # Compression creases: short horizontal folds where cloth bunches, at the
    # waist and just under the chest. Relation, not a per-garment table.
    for f in (0.62, 0.66, 0.30):
        angle = rng.uniform(0.0, math.tau)
        r = rng.uniform(0.018, 0.030)
        fold(angle + 1.35, f, f + rng.uniform(0.04, 0.09), r, 0.7, tunic)
    json.dump(plan, open(dst, 'w'))
    print('folds %d -> %s' % (len(segs) - len(plan['segments']) + count + 3, dst))


if __name__ == '__main__':
    main()
