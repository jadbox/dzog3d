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
    topm = top < 0.82
    trim = float(np.abs(np.diff(top, axis=0))[topm[:-1] & topm[1:]].mean()) if topm.any() else 0.0
    # Wall-masked metrics: isolate middle wall band from floor/ceiling edges.
    y0, y1 = int(h * 0.18), int(h * 0.58)
    wall = a[y0:y1]
    wlx = np.abs(wall[:, 1:] - wall[:, :-1])
    wly = np.abs(wall[1:, :] - wall[:-1, :])
    wgx = wlx[: wall.shape[0] - 2, : wall.shape[1] - 2]
    wgy = wly[: wall.shape[0] - 2, : wall.shape[1] - 2]
    wgrad = np.hypot(wgx, wgy)
    wlap = np.abs(4.0 * wall[1:-1, 1:-1] - wall[:-2, 1:-1] - wall[2:, 1:-1]
                  - wall[1:-1, :-2] - wall[1:-1, 2:])
    wmask = wgrad > 0.05
    wall_rough = float(wlap[wmask].mean() / max(wgrad[wmask].mean(), 1e-6)) if wmask.any() else 0.0
    wall_hf = float(wlap.mean())
    # Crown band: vertical luminance gradient in the upper wall/ceiling band
    # excluding very dark ceiling and bright lamps.
    c0, c1 = int(h * 0.08), int(h * 0.32)
    crown = a[c0:c1]
    cmask = (crown < 0.82) & (crown > 0.04)
    crown_contrast = float(np.abs(np.diff(crown, axis=0))[cmask[:-1] & cmask[1:]].mean()) if cmask.any() else 0.0
    # Brick-face mask: middle wall band, excluding floor/ceiling, dilated
    # dark doorways/jambs and warm wood surfaces; preserve gray/blue brick faces.
    rgb = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32) / 255.0
    br = rgb[..., 0]; bg = rgb[..., 1]; bb = rgb[..., 2]
    lum = a
    dark = lum < 0.14
    # cheap dilation by 8 px (separable maximum)
    dmask = dark.copy()
    for _ in range(8):
        d2 = dmask.copy()
        d2[1:, :] |= dmask[:-1, :]
        d2[:-1, :] |= dmask[1:, :]
        d2[:, 1:] |= dmask[:, :-1]
        d2[:, :-1] |= dmask[:, 1:]
        dmask = d2
    warm = (br > bb + 0.07) & (br > bg + 0.03)
    blue = bb > br + 0.08
    # exclude structural strong edges (door frames, trim, floor line) with a
    # dilated gradient mask so only brick-face texture remains
    strong = np.zeros_like(lum, dtype=bool)
    strong[1:-1, 1:-1] = (grad > 0.22)
    for _ in range(7):
        s2 = strong.copy()
        s2[1:, :] |= strong[:-1, :]
        s2[:-1, :] |= strong[1:, :]
        s2[:, 1:] |= strong[:, :-1]
        s2[:, :-1] |= strong[:, 1:]
        strong = s2
    row = np.arange(h)[:, None]
    face = (row >= int(h * 0.24)) & (row <= int(h * 0.50)) & (~dmask) & (~warm) & (~blue) & (~strong) & (lum < 0.86)
    # edge metrics restricted to face pixels
    f_valid = face[1:-1, 1:-1] & face[:-2, 1:-1] & face[2:, 1:-1] & face[1:-1, :-2] & face[1:-1, 2:]
    fmask = f_valid & (grad > 0.05)
    brick_rough = float(lap[fmask].mean() / max(grad[fmask].mean(), 1e-6)) if fmask.any() else 0.0
    brick_hf = float(lap[face[1:-1, 1:-1]].mean()) if face[1:-1, 1:-1].any() else 0.0
    brick_cov = float(face.mean())
    return dict(edge_roughness=edge_roughness, high_freq=high_freq, uv_anisotropy=aniso,
                trim_contrast=trim, wall_rough=wall_rough, wall_hf=wall_hf,
                crown_contrast=crown_contrast, brick_rough=brick_rough,
                brick_hf=brick_hf, brick_cov=brick_cov)


if __name__ == "__main__":
    print(f"{'image':24s} {'rough':>7s} {'hi_freq':>8s} {'trim':>7s} {'wrough':>7s} {'brough':>7s} {'bhf':>8s} {'bcov':>6s}")
    for p in sys.argv[1:]:
        m = metrics(p)
        print(f"{p.split('/')[-1]:24s} {m['edge_roughness']:7.4f} {m['high_freq']:8.5f} {m['trim_contrast']:7.4f} {m['wall_rough']:7.4f} {m['brick_rough']:7.4f} {m['brick_hf']:8.5f} {m['brick_cov']:6.3f}")
