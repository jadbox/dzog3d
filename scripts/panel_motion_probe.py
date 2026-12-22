#!/usr/bin/env python3
"""S2D probe: is the panel field recoverable from the observer's own motion?

COLMAP registers 0/60 on the flat-tiled Wolf3D mock (repeating brick, dark
floor). This probe asks the complementary question: does a whole-field estimator
(phase correlation) recover the observer transform that SIFT cannot?

Output: correlation of the recovered per-frame displacement against the render's
ground-truth camera translation. No model of the scene is used.
"""
import json
import sys
from pathlib import Path

import numpy as np

def load_ppm(path: Path) -> np.ndarray:
    data = path.read_bytes()
    # P6 header: magic, width, height, maxval, then binary.
    parts, index = [], 0
    while len(parts) < 4:
        while data[index:index + 1].isspace():
            index += 1
        if data[index:index + 1] == b"#":
            while data[index:index + 1] != b"\n":
                index += 1
            continue
        start = index
        while not data[index:index + 1].isspace():
            index += 1
        parts.append(data[start:index])
    index += 1
    width, height = int(parts[1]), int(parts[2])
    return np.frombuffer(data[index:index + width * height * 3], np.uint8).reshape(height, width, 3)

def shift(a: np.ndarray, b: np.ndarray) -> tuple[float, float, float]:
    """Peak of the phase correlation of two luminance frames."""
    ga = a.mean(axis=2)
    gb = b.mean(axis=2)
    ga = ga - ga.mean()
    gb = gb - gb.mean()
    window = np.outer(np.hanning(ga.shape[0]), np.hanning(ga.shape[1]))
    fa = np.fft.fft2(ga * window)
    fb = np.fft.fft2(gb * window)
    cross = fa * np.conj(fb)
    cross /= np.maximum(np.abs(cross), 1e-9)
    corr = np.fft.ifft2(cross).real
    peak = np.unravel_index(np.argmax(corr), corr.shape)
    dy, dx = peak
    h, w = corr.shape
    if dy > h // 2:
        dy -= h
    if dx > w // 2:
        dx -= w
    return float(dx), float(dy), float(corr[peak])

def main() -> None:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/opencode/p0_mock")
    poses = json.loads((root / "poses.json").read_text())
    frames = sorted((root / "truth").glob("frame_*.ppm"))
    estimate, truth = [], []
    for i in range(1, len(frames)):
        a = load_ppm(frames[i - 1])
        b = load_ppm(frames[i])
        dx, dy, score = shift(a, b)
        estimate.append([dx, dy])
        t0, t1 = poses[i - 1]["translation"], poses[i]["translation"]
        truth.append([t1[0] - t0[0], t1[2] - t0[2]])
    e = np.array(estimate)
    t = np.array(truth)
    # Camera forward differs per frame; the image displacement of a distant
    # panel is what we compare, so take the magnitude of each step and the
    # correlation of the raw signed components with the dominant camera axis.
    print(f"frames {len(frames)}  median |dxy| est {np.median(np.abs(e)):.2f} px"
          f"  median |dt| {np.median(np.hypot(*t.T)):.3f} m")
    print(f"corr(dx_est, dx_true) {np.corrcoef(e[:,0], t[:,0])[0,1]:.3f}"
          f"  corr(dy_est, dz_true) {np.corrcoef(e[:,1], t[:,1])[0,1]:.3f}")
    print(f"corr(|est|, |truth|) {np.corrcoef(np.hypot(*e.T), np.hypot(*t.T))[0,1]:.3f}")

if __name__ == "__main__":
    main()
