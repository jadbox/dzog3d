#!/usr/bin/env python3
"""Objective image-space edge/alias, anisotropy and trim-contrast metrics.

Used for native 1280x720 stills so shader tuning does not rely only on VLM
impressions. Higher edge_roughness = more jagged/aliased edges; uv_anisotropy
> 1 = more horizontal-derivative (vertical-edge) structure; trim_contrast =
mean vertical luminance gradient in the upper wall/ceiling band (higher =
more legible crown profile).
"""
import sys
import numpy as np
from PIL import Image


def metrics(path):
    a = np.asarray(Image.open(path).convert("L"), dtype=np.float32) / 255.0
    h, w = a.shape
    gx = np.abs(a[:, 1:] - a[:, :-1])
    gy = np.abs(a[1:, :] - a[:-1, :])
    gx = gx[: h - 2, : w - 2]
    gy = gy[: h - 2, : w - 2]
    grad = np.hypot(gx, gy)
    lap = np.abs(4.0 * a[1:-1, 1:-1] - a[:-2, 1:-1] - a[2:, 1:-1] - a[1:-1, :-2] - a[1:-1, 2:])
    mask = grad > 0.06
    edge_roughness = float(lap[mask].mean() / max(grad[mask].mean(), 1e-6)) if mask.any() else 0.0
    high_freq = float(lap.mean())
    aniso = float(gx[grad > 0.05].mean() / max(gy[grad > 0.05].mean(), 1e-6)) if (grad > 0.05).any() else 0.0
    top = a[: int(h * 0.20)]
    # ignore bright lamps: darked ceiling/wall band only
    topm = top < 0.82
    trim = float(np.abs(np.diff(top, axis=0))[topm[:-1] & topm[1:]].mean()) if topm.any() else 0.0
    return dict(edge_roughness=edge_roughness, high_freq=high_freq, uv_anisotropy=aniso, trim_contrast=trim)


if __name__ == "__main__":
    print(f"{'image':40s} {'rough':>7s} {'hi_freq':>8s} {'aniso':>7s} {'trim':>7s}")
    for p in sys.argv[1:]:
        m = metrics(p)
        print(f"{p.split('/')[-1]:40s} {m['edge_roughness']:7.4f} {m['high_freq']:8.5f} {m['uv_anisotropy']:7.3f} {m['trim_contrast']:7.4f}")
