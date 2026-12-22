#!/usr/bin/env python3
"""Accumulate residual seed batches for the next growth pass.

Each heat-residual pass writes a new batch. The scene's free-foliage budget is
finite, so the next pass consumes the highest-scoring seeds from the union of
all batches, deduplicated on the same voxel grid the heat extractor uses.

usage: python3 scripts/merge_residual_seeds.py OUT.json A.json B.json ...
       [--voxel 0.2] [--max 48]
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("out", type=Path)
    ap.add_argument("inputs", nargs="+", type=Path)
    ap.add_argument("--voxel", type=float, default=0.20)
    ap.add_argument("--max", type=int, default=48)
    args = ap.parse_args()
    cells: dict[tuple[int, int, int], tuple[float, dict]] = {}
    total = 0
    for path in args.inputs:
        seeds = json.loads(path.read_text()).get("seeds", [])
        total += len(seeds)
        for seed in seeds:
            key = tuple(int(math.floor(v / args.voxel)) for v in seed["p"])
            score = float(seed["heat"]) * min(int(seed.get("count", 1)), 4)
            if key not in cells or score > cells[key][0]:
                cells[key] = (score, seed)
    merged = [seed for _, seed in sorted(cells.values(), key=lambda item: -item[0])][: args.max]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({"seed_count": len(merged), "seeds": merged},
                                   separators=(",", ":")))
    print(f"merged {len(merged)} / {total} seeds from {len(args.inputs)} batches")
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
