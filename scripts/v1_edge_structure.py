#!/usr/bin/env python3
"""V1's edge clause as a *structure* statistic, not an alignment IoU.

An IoU between two edge sets, at one pixel of tolerance, rewards any sharp edge —
including smooth shading steps across a large panel — and therefore scores a
seed *higher* when its observed relief is removed and lower when it carries the
footage's own albedo. This measures what the edge clause is supposed to mean:

  orientation agreement  mean cos(2 dtheta) on mutual edges (both fields' own
                         70th percentile), so structure direction, not position
  edge-energy ratio      rendered / source edge energy inside the same pixels

Controls: the authored seed (same geometry, authored form) and a spatially
shuffled copy of each render (same statistics, no structure).

usage: python3 scripts/v1_edge_structure.py <styled-gate> <authored-gate> <frames> [poses]
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import v2_panel_form as O


def shuffle(gray, tile=20):
    h, w = gray.shape
    tiles = gray.reshape(h // tile, tile, w // tile, tile).transpose(0, 2, 1, 3)
    flat = tiles.reshape(-1, tile, tile)
    order = np.random.default_rng(12345).permutation(len(flat))
    out = flat[order].reshape(h // tile, w // tile, tile, tile).transpose(0, 2, 1, 3)
    return np.ascontiguousarray(out).reshape(h, w)


def structure(source, render):
    mask = np.ones(source.shape, dtype=bool)
    seen = O.structure(*O.signed_gradients(source), mask)
    drawn = O.structure(*O.signed_gradients(render), mask)
    if seen is None or drawn is None:
        return None, None
    agreement = O.compare(seen, drawn)[0]
    energy = drawn["energy"] / max(seen["energy"], 1e-9)
    return agreement, energy


def main() -> None:
    styled, authored, frames = map(Path, sys.argv[1:4])
    rows = []
    for path in sorted(styled.glob("r_f_*.png")):
        name = path.name[2:]
        source = frames / name
        other = authored / path.name
        if not (source.exists() and other.exists()):
            continue
        src = np.asarray(Image.open(source).convert("L"))
        sty = np.asarray(Image.open(path).convert("L"))
        aut = np.asarray(Image.open(other).convert("L"))
        sa, se = structure(src, sty)
        aa, ae = structure(src, aut)
        xa, xe = structure(src, shuffle(sty))
        rows.append((name, sa, se, aa, ae, xa, xe))
    if not rows:
        print("no renders")
        return
    def med(index):
        return float(np.median([row[index] for row in rows]))
    def wins(index, control):
        return sum(1 for row in rows if row[index] > row[control])
    print(f"poses {len(rows)}")
    print("statistic            styled   authored  shuffled   wins styled>auth  styled>shuffled")
    print(f"orientation agree    {med(1):+.3f}   {med(3):+.3f}    {med(5):+.3f}"
          f"       {wins(1, 3):2}/{len(rows)}            {wins(1, 5):2}/{len(rows)}")
    print(f"edge energy ratio    {med(2):.3f}    {med(4):.3f}     {med(6):.3f}")


if __name__ == "__main__":
    main()
