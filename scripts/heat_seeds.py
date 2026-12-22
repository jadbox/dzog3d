#!/usr/bin/env python3
"""Heat seeds from the observed field: one implicate seed cloud, not props.

Reads an unpacked bundle's OBSV appearance and DNSV depth sections, computes a
per-pixel heat (edge, saturation, foliage green), back-projects the hot pixels
through the observed camera poses, and clusters them on a voxel grid. The
output is a seed record the Holon growth law can unfold: position, camera-facing
normal, observed colour, heat, and the source view.

usage: python3 scripts/heat_seeds.py <sections-dir> <out.json> [--voxel 0.15]
"""
from __future__ import annotations

import argparse
import io
import json
import struct
from pathlib import Path

import numpy as np
from PIL import Image


def parse_obsv(raw: bytes) -> list[dict]:
    if raw[:4] != b"OBSV":
        raise SystemExit("appearance section is not OBSV")
    count = struct.unpack_from("<I", raw, 4)[0]
    off = 8
    views = []
    for _ in range(count):
        pos = list(struct.unpack_from("<3f", raw, off))
        yaw, pitch, fov, roll = struct.unpack_from("<4f", raw, off + 12)
        name_len = struct.unpack_from("<I", raw, off + 28)[0]
        name = raw[off + 32:off + 32 + name_len].decode()
        at = off + 32 + name_len
        width, height, length = struct.unpack_from("<3I", raw, at)
        png = raw[at + 12:at + 12 + length]
        views.append({"name": name, "position": pos, "yaw": yaw, "pitch": pitch,
                      "fov_deg": fov, "width": width, "height": height, "png": png})
        off = at + 12 + length
    return views


def parse_dnsv(raw: bytes) -> dict[str, np.ndarray]:
    if raw[:4] != b"DNSV":
        raise SystemExit("dense section is not DNSV")
    count = struct.unpack_from("<I", raw, 4)[0]
    off = 8
    out = {}
    for _ in range(count):
        name_len = struct.unpack_from("<I", raw, off)[0]
        off += 4
        name = raw[off:off + name_len].decode()
        off += name_len
        width, height = struct.unpack_from("<2I", raw, off)
        off += 8
        depth = np.frombuffer(raw[off:off + width * height * 4], dtype=np.float32)
        off += width * height * 4
        out[name] = depth.reshape(height, width)
    return out


def camera_rays(pose: dict, width: int, height: int) -> tuple[np.ndarray, np.ndarray]:
    yaw, pitch = pose["yaw"], pose["pitch"]
    forward = np.array([np.sin(yaw) * np.cos(pitch), np.sin(pitch),
                        np.cos(yaw) * np.cos(pitch)])
    right = np.cross(np.array([0.0, 1.0, 0.0]), forward)
    right /= np.linalg.norm(right)
    up = np.cross(forward, right)
    tan_half = np.tan(0.5 * np.radians(pose["fov_deg"]))
    xs = (2.0 * (np.arange(width) + 0.5) / width - 1.0) * tan_half * (width / height)
    ys = (1.0 - 2.0 * (np.arange(height) + 0.5) / height) * tan_half
    gx, gy = np.meshgrid(xs, ys)
    direction = (forward[None, None, :] + gx[..., None] * right[None, None, :]
                 + gy[..., None] * up[None, None, :])
    return direction / np.linalg.norm(direction, axis=-1, keepdims=True), forward


def box_blur(a: np.ndarray, radius: int) -> np.ndarray:
    if radius <= 0:
        return a
    p = np.pad(a, radius, mode="edge")
    c = np.cumsum(np.cumsum(p, axis=0), axis=1)
    c = np.pad(c, ((1, 0), (1, 0)))
    size = 2 * radius + 1
    h, w = a.shape
    total = (c[size:size + h, size:size + w] - c[:h, size:size + w]
             - c[size:size + h, :w] + c[:h, :w])
    return total / (size * size)


def normalize(a: np.ndarray) -> np.ndarray:
    lo, hi = np.quantile(a, 0.02), np.quantile(a, 0.98)
    return np.clip((a - lo) / max(hi - lo, 1e-6), 0.0, 1.0)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("sections", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--voxel", type=float, default=0.15)
    ap.add_argument("--quantile", type=float, default=0.86)
    ap.add_argument("--stride", type=int, default=4)
    args = ap.parse_args()

    views = parse_obsv((args.sections / "evidence__appearance.bin").read_bytes())
    depths = parse_dnsv((args.sections / "evidence__dense.bin").read_bytes())
    voxel = args.voxel
    cells: dict[tuple[int, int, int], dict] = {}
    heat_images = []
    for view in views:
        if view["name"] not in depths:
            continue
        image = Image.open(io.BytesIO(view["png"])).convert("RGB")
        rgb = np.asarray(image, dtype=np.float32) / 255.0
        if rgb.shape[:2] != (view["height"], view["width"]):
            image = image.resize((view["width"], view["height"]))
            rgb = np.asarray(image, dtype=np.float32) / 255.0
        gray = rgb @ np.array([0.299, 0.587, 0.114], dtype=np.float32)
        gx, gy = np.gradient(gray)
        edge = np.hypot(gx, gy)
        sat = (rgb.max(axis=2) - rgb.min(axis=2)) / (rgb.max(axis=2) + 1e-5)
        green = np.clip((rgb[:, :, 1] - np.maximum(rgb[:, :, 0], rgb[:, :, 2])) * 3.0, 0, 1)
        heat = 0.55 * normalize(edge) + 0.25 * normalize(sat) + 0.20 * normalize(green)
        heat = box_blur(heat, 2)
        heat_images.append((view["name"], heat))
        depth = depths[view["name"]]
        if depth.shape != heat.shape:
            # DepthPro runs at a quarter resolution; lift it to the image grid
            # so one pixel is one ray.
            depth = np.asarray(
                Image.fromarray(depth.astype(np.float32), mode="F").resize(
                    (view["width"], view["height"]), Image.BILINEAR
                ),
                dtype=np.float32,
            )
        rays, forward = camera_rays(view, view["width"], view["height"])
        denom = np.maximum(rays @ forward, 1e-4)
        t = depth / denom
        threshold = float(np.quantile(heat, args.quantile))
        ys, xs = np.nonzero(heat[::args.stride, ::args.stride] >= threshold)
        ys = ys * args.stride
        xs = xs * args.stride
        if len(xs) == 0:
            continue
        d = depth[ys, xs]
        valid = (d > 0.2) & (d < 30.0) & np.isfinite(d)
        ys, xs, d = ys[valid], xs[valid], d[valid]
        if len(xs) == 0:
            continue
        points = np.asarray(view["position"], np.float32)[None, :] + rays[ys, xs] * t[ys, xs, None]
        colors = rgb[ys, xs]
        heats = heat[ys, xs]
        normals = -rays[ys, xs]
        keys = np.floor(points / voxel).astype(np.int32)
        for key, p, c, h, n in zip(map(tuple, keys), points, colors, heats, normals):
            slot = cells.get(key)
            if slot is None:
                cells[key] = {"sum": p.astype(np.float64), "color": c.astype(np.float64),
                              "heat": float(h), "n": n.astype(np.float64), "count": 1,
                              "view": view["name"]}
            else:
                slot["sum"] += p
                slot["color"] += c
                slot["heat"] = max(slot["heat"], float(h))
                slot["n"] += n
                slot["count"] += 1
    seeds = []
    for slot in cells.values():
        if slot["count"] < 3:
            continue
        count = slot["count"]
        p = slot["sum"] / count
        n = slot["n"] / max(np.linalg.norm(slot["n"]), 1e-6)
        c = slot["color"] / count
        seeds.append({"p": [round(float(v), 4) for v in p],
                      "n": [round(float(v), 4) for v in n],
                      "color": [round(float(v), 4) for v in c],
                      "heat": round(float(slot["heat"]), 4),
                      "count": count, "view": slot["view"]})
    seeds.sort(key=lambda s: -s["heat"])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({"voxel": voxel, "seed_count": len(seeds), "seeds": seeds},
                                   separators=(",", ":")))
    if heat_images:
        name, heat = heat_images[0]
        Image.fromarray((heat * 255).astype(np.uint8)).save(args.out.with_suffix(".png"))
    print(f"heat seeds: {len(seeds)} clusters from {len(views)} views, voxel {voxel} m")
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
