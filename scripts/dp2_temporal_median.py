#!/usr/bin/env python3
"""Temporal-median DP2 depths: per-pixel median over t-2,t,t+2 frames.

Camera moves slowly (6 fps path), so neighboring depths are nearly
aligned; median kills per-frame flicker (water/vegetation) without
the smear of a mean. Writes <work>/dp2_depth_tmed/<stem>.npy.

usage: dp2_temporal_median.py <workdir>
"""
import sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1])
SRC = WORK / "dp2_depth"
DST = WORK / "dp2_depth_tmed"
DST.mkdir(exist_ok=True)
files = sorted(SRC.glob('*.npy'))
print(f'{len(files)} depth maps')
by_stem = {f.stem: f for f in files if '.' not in f.stem}
stems = sorted(by_stem)
idx = {s: i for i, s in enumerate(stems)}
for s in stems:
    stack = []
    for off in (-2, 0, 2):
        j = idx[s] + off
        if 0 <= j < len(stems):
            stack.append(np.load(by_stem[stems[j]]).astype(np.float32))
    med = np.median(np.stack(stack), axis=0)
    np.save(DST / (s + '.npy'), med.astype(np.float16))
print('wrote', DST)
