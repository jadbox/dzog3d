#!/usr/bin/env python3
"""Measure a generated hedge silhouette from rendered frames.

For each column, segment the green hedge body, then measure the fraction of
columns whose vertical run is continuous (no sky hole) and the variation of the
top edge. A box is continuous but flat; a field shell should be continuous with
a varied top. This is a presentation metric for generated form, not a film
claim.

usage: hedge_edge.py <frames_dir> <out.json>
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

frames = sorted(Path(sys.argv[1]).glob("frame_*.png"))
out = Path(sys.argv[2])
rows = []
for path in frames:
    rgb = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32) / 255.0
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    mask = (g > r * 1.08) & (g > b * 1.12) & (g < 0.65)
    hedge_columns = 0
    solid_columns = 0
    tops = []
    continuity_sum = 0.0
    for x in range(mask.shape[1]):
        ys = np.flatnonzero(mask[:, x])
        if ys.size < 8:
            continue
        hedge_columns += 1
        top = int(ys[0])
        bottom = int(ys[-1])
        span = bottom - top + 1
        continuity = ys.size / max(span, 1)
        continuity_sum += continuity
        tops.append(top)
        if continuity >= 0.90:
            solid_columns += 1
    if hedge_columns == 0:
        rows.append({"frame": path.name, "hedge_columns": 0})
        continue
    rows.append({
        "frame": path.name,
        "hedge_columns": hedge_columns,
        "solid_columns": solid_columns,
        "edge_coverage": solid_columns / hedge_columns,
        "mean_continuity": continuity_sum / hedge_columns,
        "top_variation_px": float(np.std(tops)),
        "top_span_px": int(max(tops) - min(tops)),
    })

valid = [row for row in rows if row["hedge_columns"]]
summary = {
    "frames": len(frames),
    "hedge_columns": sum(row["hedge_columns"] for row in valid),
    "edge_coverage": (
        sum(row["solid_columns"] for row in valid)
        / max(sum(row["hedge_columns"] for row in valid), 1)
    ),
    "mean_continuity": (
        sum(row["mean_continuity"] * row["hedge_columns"] for row in valid)
        / max(sum(row["hedge_columns"] for row in valid), 1)
    ),
    "mean_top_variation_px": (
        sum(row["top_variation_px"] for row in valid) / max(len(valid), 1)
    ),
    "per_frame": rows,
}
out.write_text(json.dumps(summary, indent=1))
print(
    f"hedge edge: coverage {summary['edge_coverage']:.3f}, "
    f"continuity {summary['mean_continuity']:.3f}, "
    f"top variation {summary['mean_top_variation_px']:.1f} px "
    f"({summary['hedge_columns']} columns, {len(frames)} frames)"
)
