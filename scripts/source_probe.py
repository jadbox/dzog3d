#!/usr/bin/env python3
"""Source-video suitability probe for the field stage.

Metrics, measured on 1 fps frames (central crop, bottom HUD masked):
  texture  mean Laplacian variance (SfM needs detail)
  motion   mean |frame_t - frame_{t+1}| (fast motion lowers overlap)
  revisit  fraction of frame pairs >=5 s apart with correlation > 0.80,
           and the max correlation (the same place seen twice)

Controls: film-run (known good field, relIQR 0.168) and film-river (known
bad, relIQR 1.173).
usage: source_probe.py <video> [<video> ...]
"""
import subprocess, sys, tempfile
from pathlib import Path
import numpy as np
from PIL import Image

SCRATCH = Path("/mnt/storage/opencode/tmp/srcprobe")
SCRATCH.mkdir(parents=True, exist_ok=True)

def probe(video: Path):
    d = Path(tempfile.mkdtemp(prefix="p_", dir=SCRATCH))
    subprocess.run(["ffmpeg", "-v", "error", "-i", str(video), "-vf", "fps=1,scale=320:180",
                    str(d / "%04d.jpg")], check=True)
    files = sorted(d.glob("*.jpg"))
    if len(files) < 8:
        return None
    gray, tex = [], []
    for f in files[:90]:
        a = np.asarray(Image.open(f).convert("L"), float)
        h, w = a.shape
        # central crop; mask the bottom 15% (HUD/weapon)
        crop = a[int(0.03 * h):int(0.85 * h), int(0.03 * w):int(0.97 * w)]
        gray.append(np.asarray(Image.fromarray(crop.astype(np.uint8)).resize((96, 54)), float))
        lap = np.abs(4 * crop[1:-1, 1:-1] - crop[:-2, 1:-1] - crop[2:, 1:-1]
                     - crop[1:-1, :-2] - crop[1:-1, 2:])
        tex.append(float(lap.var()))
    G = np.stack(gray)
    Gn = (G - G.mean(axis=(1, 2), keepdims=True)) / (G.std(axis=(1, 2), keepdims=True) + 1e-6)
    n = len(G)
    flat = Gn.reshape(n, -1)
    motion = float(np.mean([np.abs(G[i + 1] - G[i]).mean() for i in range(n - 1)]))
    pairs = [(i, j) for i in range(n) for j in range(i + 5, n)]
    rs = np.array([float(flat[i] @ flat[j] / flat.shape[1]) for i, j in pairs])
    revisit = float((rs > 0.80).mean()) if rs.size else 0.0
    maxr = float(rs.max()) if rs.size else 0.0
    return dict(frames=n, texture=float(np.median(tex)), motion=motion,
                revisit=revisit, maxr=maxr)

print(f"{'video':44s} {'fr':>3s} {'texture':>8s} {'motion':>6s} {'revisit':>7s} {'maxr':>5s}")
for name in sys.argv[1:]:
    p = Path(name)
    r = probe(p)
    if r is None:
        print(f"{p.name:44s}  too short"); continue
    print(f"{p.name:44s} {r['frames']:3d} {r['texture']:8.0f} {r['motion']:6.1f} "
          f"{r['revisit']:7.2f} {r['maxr']:5.2f}")
