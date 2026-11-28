#!/usr/bin/env python3
"""Temporal coherence of a recorded pan.

The second difference of an image sequence answers "does it flicker". It cannot
say whether the change is the image *translating* (correct: the material slides
with the camera) or the material *changing* (the glimmer). For a camera that only
rotates, the frame-to-frame map is an exact homography, independent of depth, so
the translation can be removed with no model error:

    H(b <- a) = K R_b^T R_a K^-1

What survives the warp is incoherent: the same surface point rendered as a
different colour. That is the defect.

Usage:
  flicker.py DIR [--poses poses.json] [--crop x0,x1,y0,y1] [--json]
"""
import argparse
import glob
import json
import os

import numpy as np
from PIL import Image


def load(directory):
    frames = sorted(glob.glob(os.path.join(directory, "*.png")))
    if not frames:
        raise SystemExit(f"no frames in {directory}")
    return np.stack([np.asarray(Image.open(f).convert("L"), dtype=np.float32) for f in frames])


def basis(yaw, pitch):
    """Camera-to-world rotation, matching the renderer's own convention."""
    sy, cy = np.sin(yaw), np.cos(yaw)
    sp, cp = np.sin(pitch), np.cos(pitch)
    forward = np.array([sy * cp, sp, cy * cp])
    right = np.array([cy, 0.0, -sy])
    up = np.cross(forward, right)
    return np.stack([right, up, forward], axis=1)


def homography(a, b, width, height):
    focal = 0.5 * height / np.tan(0.5 * np.radians(a["fov_deg"]))
    K = np.array([[focal, 0, width / 2], [0, focal, height / 2], [0, 0, 1]])
    Kinv = np.linalg.inv(K)
    R = basis(b["yaw"], b["pitch"]).T @ basis(a["yaw"], a["pitch"])
    return K @ R @ Kinv


def warp(img, H):
    """Resample img through H (maps img -> output)."""
    h, w = img.shape
    y, x = np.mgrid[0:h, 0:w].astype(np.float64)
    Hinv = np.linalg.inv(H)
    denom = Hinv[2, 0] * x + Hinv[2, 1] * y + Hinv[2, 2]
    xs = (Hinv[0, 0] * x + Hinv[0, 1] * y + Hinv[0, 2]) / denom
    ys = (Hinv[1, 0] * x + Hinv[1, 1] * y + Hinv[1, 2]) / denom
    inside = (xs >= 0) & (xs <= w - 1) & (ys >= 0) & (ys <= h - 1)
    x0 = np.clip(np.floor(xs).astype(int), 0, w - 2)
    y0 = np.clip(np.floor(ys).astype(int), 0, h - 2)
    tx = np.clip(xs - x0, 0, 1)
    ty = np.clip(ys - y0, 0, 1)
    out = (
        img[y0, x0] * (1 - ty) * (1 - tx)
        + img[y0, x0 + 1] * (1 - ty) * tx
        + img[y0 + 1, x0] * ty * (1 - tx)
        + img[y0 + 1, x0 + 1] * ty * tx
    )
    return out, inside


def report(frames, poses):
    raw = np.abs(frames[2:] - 2 * frames[1:-1] + frames[:-2]).mean()
    h, w = frames.shape[1:]
    residuals = []
    for i in range(1, len(frames)):
        moved, inside = warp(frames[i - 1], homography(poses[i - 1], poses[i], w, h))
        residuals.append(np.abs(moved - frames[i])[inside].mean())
    return raw, float(np.mean(residuals))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("directory")
    parser.add_argument("--poses")
    parser.add_argument("--crop", default="")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    frames = load(args.directory)
    if args.crop:
        x0, x1, y0, y1 = (int(v) for v in args.crop.split(","))
        frames = frames[:, y0:y1, x0:x1]
    poses = json.load(open(args.poses))[: len(frames)] if args.poses else None
    if poses is None:
        raise SystemExit("need --poses for the exact rotation warp")
    raw, inc = report(frames, poses)
    if args.json:
        print(json.dumps({"raw_second_difference": round(raw, 4),
                          "incoherent_residual": round(inc, 4)}))
    else:
        print(f"{args.directory}")
        print(f"  raw second difference   {raw:.4f}")
        print(f"  incoherent residual     {inc:.4f}")


if __name__ == "__main__":
    main()
