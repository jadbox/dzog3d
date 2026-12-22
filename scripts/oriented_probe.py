#!/usr/bin/env python3
"""Render-free census: what does the fit's own structure tensor say per panel?

A faithful port of `rheo_algebra::oriented` (`oriented_stats`, `projected_pitch`,
`relief_class`) so the seed's per-panel kind can be compared with the class the
classifier produces from the same footage. If they differ, the kind plumbing is
wrong; if they agree, the classifier's *targets* are what would need to change —
and a change would need its own validation.

usage: python3 scripts/oriented_probe.py <work-with-renders> <evidence> <frames>
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import v2_form_metric as E


def profile_along(image, mask, angle):
    h, w = image.shape
    cos, sin = np.cos(angle), np.sin(angle)
    ys, xs = np.mgrid[0:h, 0:w]
    t = xs * cos + ys * sin
    tm = t[mask]
    if tm.size < 16:
        return 0.0, 0.0, 0.0
    t_min, t_max = float(tm.min()), float(tm.max())
    if t_max - t_min < 3.0:
        return 0.0, 0.0, 0.0
    bins = int(np.ceil(t_max - t_min)) + 1
    if bins < 6 or bins > 4096:
        return 0.0, 0.0, 0.0
    index = np.clip(np.floor(t - t_min).astype(int), 0, bins - 1)
    sums = np.zeros(bins, dtype=np.float64)
    counts = np.zeros(bins, dtype=np.int64)
    np.add.at(sums, index[mask], image[mask])
    np.add.at(counts, index[mask], 1)
    profile = np.zeros(bins)
    last, have = 0.0, False
    for b in range(bins):
        if counts[b] > 0:
            last, have = sums[b] / counts[b], True
            profile[b] = last
        elif have:
            profile[b] = last
    nxt, have_next = 0.0, False
    for b in range(bins - 1, -1, -1):
        if counts[b] > 0:
            nxt, have_next = sums[b] / counts[b], True
        elif have_next and profile[b] == 0.0:
            profile[b] = nxt
    profile -= profile.mean()
    for _ in range(2):
        smoothed = profile.copy()
        for i in range(2, bins - 2):
            smoothed[i] = (profile[i - 2] + profile[i - 1] + profile[i]
                           + profile[i + 1] + profile[i + 2]) / 5.0
        profile = smoothed
    slopes = np.zeros(bins)
    peak = 0.0
    for i in range(1, bins - 1):
        slopes[i] = profile[i + 1] - profile[i - 1]
        peak = max(peak, abs(slopes[i]))
    duty = rise = fall = 0.0
    if peak > 1.0e-8:
        threshold = peak * 0.25
        above = np.abs(slopes) > threshold
        duty = float(above.sum()) / bins
        rise = float((slopes[above & (slopes > 0)] ** 2).sum())
        fall = float((slopes[above & (slopes < 0)] ** 2).sum())
    asymmetry = abs(rise - fall) / (rise + fall) if rise + fall > 1.0e-8 else 0.0
    zero = float((profile ** 2).sum())
    if zero <= 1.0e-8:
        return 0.0, duty, asymmetry
    max_lag = max(min(bins // 3, 96), 5)
    corr = np.zeros(max_lag + 2)
    for lag in range(2, max_lag + 1):
        dot = float((profile[:bins - lag] * profile[lag:]).sum())
        norm = float((profile[:bins - lag] ** 2).sum())
        if norm > 1.0e-8:
            corr[lag] = dot / norm
    peaks = [(lag, corr[lag]) for lag in range(5, max_lag + 1)
             if corr[lag] > corr[lag - 1] and corr[lag] >= corr[lag + 1] and corr[lag] > 0.10]
    if not peaks:
        return 0.0, duty, asymmetry
    best = max(v for _, v in peaks)
    if best < 0.08:
        return 0.0, duty, asymmetry
    chosen = [lag for lag, v in peaks if v >= 0.85 * best]
    return float(min(chosen)), duty, asymmetry


def stats(image, mask):
    h, w = image.shape
    sxx = syy = sxy = 0.0
    samples = 0
    for y in range(1, h - 1):
        row = image[y]
        gx = 0.5 * (row[2:] - row[:-2])
        gy = 0.5 * (image[y + 1, 1:-1] - image[y - 1, 1:-1])
        m = mask[y, 1:-1]
        sxx += float((gx[m] ** 2).sum())
        syy += float((gy[m] ** 2).sum())
        sxy += float((gx[m] * gy[m]).sum())
        samples += int(m.sum())
    if samples < 16:
        return None
    trace = sxx + syy
    if trace <= 1.0e-12:
        return None
    bivector = ((sxx - syy) ** 2 + 4 * sxy * sxy) ** 0.5
    coherence = bivector / trace
    gradient_angle = 0.5 * np.arctan2(2 * sxy, sxx - syy)
    pitch, duty, asymmetry = profile_along(image, mask, gradient_angle)
    mean = float(image[mask].mean())
    deviation = image[mask] - mean
    total = float((deviation ** 2).sum())
    local = np.zeros_like(image)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            local += np.roll(np.roll(image, dy, axis=0), dx, axis=1)
    local /= 9.0
    high = float(((image[mask] - local[mask]) ** 2).sum())
    fine = high / total if total > 1e-12 else 0.0
    return dict(coherence=coherence, pitch=pitch, duty=duty, asymmetry=asymmetry,
                fine=fine, energy=trace / samples)


def relief_class(s):
    if s["energy"] < 1.0e-5:
        return "Flat"
    if s["coherence"] > 0.55 and s["duty"] > 0.35 and s["asymmetry"] < 0.50:
        return "Corrugation"
    if s["coherence"] > 0.45 and s["duty"] < 0.15:
        return "Seams"
    if 0.40 < s["coherence"] and 0.12 < s["fine"] < 0.70 and s["asymmetry"] < 0.75:
        return "Sheen"
    return "Grain"


KIND = {"Flat": 0, "Corrugation": 5, "Sheen": 5, "Seams": 3, "Grain": 6}


def main() -> None:
    work, evidence_path, frames = map(Path, sys.argv[1:4])
    scene_path = work / "scene/sections/scene.bin"
    if not scene_path.exists():
        scene_path = work / "sections/scene.bin"
    scene = json.loads(scene_path.read_text())
    evidence = json.loads(evidence_path.read_text())
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    poses = E.poses(scene, evidence, ("fit", "holdout"))
    gathered = {i: [] for i in range(len(panels))}
    for name, pose in poses.items():
        path = frames / name
        if not path.exists():
            continue
        owner, xs, ys = E.ownership(panels, pose, fov)
        gray = np.asarray(Image.open(path).convert("L"), dtype=np.float32) / 255.0
        for index in range(len(panels)):
            mask = np.zeros((E.H, E.W), dtype=bool)
            mask[ys[owner == index], xs[owner == index]] = True
            if mask.sum() < 512:
                continue
            found = stats(gray, mask)
            if found:
                gathered[index].append(found)
    print("panel  n   coh   duty  asym  fine  pitch  class        fit kind")
    for index in sorted(gathered):
        rows = gathered[index]
        if not rows:
            continue
        med = {k: float(np.median([r[k] for r in rows])) for k in rows[0]}
        cls = relief_class(med)
        print("%5d %3d  %.2f  %.2f  %.2f  %.2f  %5.1f  %-12s %s"
              % (index, len(rows), med["coherence"], med["duty"], med["asymmetry"],
                 med["fine"], med["pitch"], cls, KIND[cls]))


if __name__ == "__main__":
    main()
