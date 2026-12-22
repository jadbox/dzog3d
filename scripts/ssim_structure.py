#!/usr/bin/env python3
"""V1 SSIM decomposition: is the authored flat-grey advantage the metric's
low-frequency bias?

The frame-level gate compares an observed frame with the styled seed and with the
same geometry carrying authored (flat grey) form. Standard SSIM sums a luminance
term and a contrast-structure term over a window, so a low-frequency flat surface
can score well on smooth regions. This probe measures three variants on the same
rendered pairs (already produced by `scripts/v1_render_gate.py`):

  ssim        the gate's standard SSIM (via `rheo evaluate image`)
  structure   the mean contrast-structure term on a high-pass field
              (`image - blur(image)`): where the structure is, not the DC level
  ms-ssim     five-scale MS-SSIM (standard weights)

Controls: the authored bundle, and a tile-shuffled copy of each render (the same
statistics, no spatial structure).

usage: python3 scripts/ssim_structure.py <styled-work> <authored-work> <frames>
       e.g. .../v1_o6/styled/gate .../v1_o6/authored/gate <frames>
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

RHEO = "target/fast/dzog-tool"


def gray(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("L"), dtype=np.float64) / 255.0


def blur(image: np.ndarray, radius: float) -> np.ndarray:
    return np.asarray(
        Image.fromarray((image * 255).astype(np.uint8)).filter(
            ImageFilter.GaussianBlur(radius)
        ),
        dtype=np.float64,
    ) / 255.0


def window_mean(x: np.ndarray, radius: int = 4) -> np.ndarray:
    """Box mean over a (2r+1)^2 window, same-size (edge-clamped)."""
    pad = np.pad(x, radius, mode="edge")
    c = np.cumsum(np.cumsum(pad, 0), 1)
    c = np.pad(c, ((1, 0), (1, 0)))
    k = 2 * radius + 1
    total = (
        c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]
    )
    return total / (k * k)


def ssim(a: np.ndarray, b: np.ndarray) -> float:
    mu_a, mu_b = window_mean(a), window_mean(b)
    va = window_mean(a * a) - mu_a * mu_a
    vb = window_mean(b * b) - mu_b * mu_b
    cov = window_mean(a * b) - mu_a * mu_b
    c1, c2 = 0.01**2, 0.03**2
    value = ((2 * mu_a * mu_b + c1) * (2 * cov + c2)) / (
        (mu_a * mu_a + mu_b * mu_b + c1) * (va + vb + c2)
    )
    return float(value.mean())


def structure(a: np.ndarray, b: np.ndarray) -> float:
    """The contrast-structure term alone, on the high-pass fields."""
    ha, hb = a - blur(a, 3.0), b - blur(b, 3.0)
    va, vb = window_mean(ha * ha), window_mean(hb * hb)
    cov = window_mean(ha * hb)
    c2 = 0.03**2
    return float(((2 * cov + c2) / (va + vb + c2)).mean())


def ms_ssim(a: np.ndarray, b: np.ndarray) -> float:
    weights = [0.0448, 0.2856, 0.3001, 0.2363, 0.1333]
    value = 1.0
    for index, weight in enumerate(weights):
        value *= max(ssim(a, b), 1.0e-6) ** weight
        if index < len(weights) - 1:
            a = blur(a, 1.5)[::2, ::2]
            b = blur(b, 1.5)[::2, ::2]
    return float(value)


def textured(source: np.ndarray, render: np.ndarray) -> np.ndarray:
    """The render carrying the source's high-pass: the upper bound of a
    source-texture reprojection channel, with the render's own low-pass (albedo,
    shading, geometry) kept. If SSIM cannot be won with this, no texture channel
    can win it."""
    return np.clip(render + (source - blur(source, 3.0)), 0.0, 1.0)


def shuffle(image: np.ndarray, tile: int = 20) -> np.ndarray:
    h, w = image.shape
    tiles = image.reshape(h // tile, tile, w // tile, tile).transpose(0, 2, 1, 3)
    flat = tiles.reshape(-1, tile, tile)
    order = np.random.default_rng(12345).permutation(len(flat))
    out = flat[order].reshape(h // tile, w // tile, tile, tile).transpose(0, 2, 1, 3)
    return np.ascontiguousarray(out).reshape(h, w)


def main() -> None:
    styled_dir, authored_dir, frames = map(Path, sys.argv[1:4])
    rows = []
    for render in sorted(styled_dir.glob("r_f_*.png")):
        name = render.name[2:]
        source = frames / name
        other = authored_dir / render.name
        if not source.exists() or not other.exists():
            continue
        s = gray(source)
        se = gray(render)
        au = gray(other)
        shuffled = shuffle(se)
        import v1_render_gate as G
        ssim_gate = G.score(source, render)[2]
        rows.append((name, ssim_gate, ssim(s, se), ssim(s, au), ssim(s, shuffled),
                     structure(s, se), structure(s, au), structure(s, shuffled),
                     ms_ssim(s, se), ms_ssim(s, au), ms_ssim(s, shuffled),
                     ssim(s, textured(s, se)), structure(s, textured(s, se))))
    if not rows:
        print("no rendered pairs")
        return
    def med(index):
        return float(np.median([row[index] for row in rows]))
    def wins(index, control):
        return sum(1 for row in rows if row[index] > row[control])
    print(f"poses {len(rows)}")
    print("metric            styled    authored  shuffled   wins(styled>auth)  wins(styled>shuffled)")
    for label, i in (("ssim (gate)", 2), ("structure (hi-pass)", 5), ("ms-ssim", 8)):
        print(f"{label:18} {med(i):.4f}  {med(i+1):.4f}  {med(i+2):.4f}"
              f"      {wins(i, i+1):2}/{len(rows)}            {wins(i, i+2):2}/{len(rows)}")
    textured_ssim = float(np.median([row[11] for row in rows]))
    textured_structure = float(np.median([row[12] for row in rows]))
    print(f"textured bound     {textured_ssim:.4f}  structure {textured_structure:.4f}"
          f"      wins {sum(1 for row in rows if row[11] > row[3]):2}/{len(rows)}")
    print("per pose")
    for row in rows:
        print("  %s  ssim %.3f/%.3f  structure %+.3f/%+.3f  ms %.3f/%.3f"
              % (row[0], row[2], row[3], row[5], row[6], row[8], row[9]))


if __name__ == "__main__":
    main()
