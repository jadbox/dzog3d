#!/usr/bin/env python3
"""Bake the sky-visibility field from the reconstruction's point support.

Whitepaper §3.3.1: the sky is one emitter measure, and its operator must read
the support the footage measured. The reconstruction's points carry the pergola
slats; the rasterizer's triangles do not. This script evaluates the operator on
the points and publishes the result on the same lattice the shadow strata use
(`section_table.dims`), so the shader's emitter samples the measured support.

The cell's normal comes from the occupancy gradient (the SDF normal, pointing
into free space), so the field is already projected at bake time: a ceiling cell
is evaluated with the ceiling's downward hemisphere, not a floor's upward one.

usage: python3 scripts/sky_field.py <bundle> <evidence> <out.rheob>
       [--cell 0.08] [--directions 8] [--range 4.0]
"""
from __future__ import annotations

import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M
import sky_visibility as S

LATTICE = (16, 16, 16)


def hemisphere(directions: int) -> list[tuple[np.ndarray, float]]:
    """Cosine-weighted directions in a canonical frame (+Z)."""
    side = int(round(math.sqrt(directions)))
    out = []
    for i in range(side):
        for j in range(side):
            u = (i + 0.5) / side
            v = (j + 0.5) / side
            r = math.sqrt(u)
            phi = 2.0 * math.pi * v
            out.append((np.array([r * math.cos(phi), r * math.sin(phi), math.sqrt(max(0.0, 1.0 - u))]), u))
    return out


def frame(normal: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    up = np.array([0.0, 1.0, 0.0])
    if abs(float(normal @ up)) > 0.999:
        up = np.array([0.0, 0.0, 1.0])
    t = np.cross(up, normal)
    t /= max(np.linalg.norm(t), 1.0e-9)
    return t, np.cross(normal, t)


def main() -> None:
    bundle, evidence_path, out = map(Path, sys.argv[1:4])
    def option(flag, default):
        return float(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default

    cell = option("--cell", 0.08)
    directions = int(option("--directions", 8))
    reach = option("--range", 4.0)

    work = out.parent / (out.stem + "_skyfield")
    scene = M.bundle_scene(bundle, work)
    evidence = json.loads(evidence_path.read_text())
    frame_of = M.Frame.of(scene)

    lo = np.array(scene["room"]["min"], float) - 0.5
    hi = np.array(scene["room"]["max"], float) + 0.5
    grid, dims = S.occupancy(evidence, frame_of, lo, hi, cell)

    # Coarse lattice on the same box the shader samples.
    axes = [np.linspace(lo[a], hi[a], LATTICE[a]) for a in range(3)]
    points = np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1).reshape(-1, 3)

    def sample(field, p):
        index = np.clip(np.floor((p - lo) / cell).astype(int), 0, np.array(field.shape) - 1)
        return field[index[..., 0], index[..., 1], index[..., 2]]

    # SDF-ish normal from a smoothed occupancy density.
    k = 2
    density = grid.astype(float)
    smoothed = np.zeros_like(density)
    for dx in range(-k, k + 1):
        for dy in range(-k, k + 1):
            for dz in range(-k, k + 1):
                smoothed += np.roll(np.roll(np.roll(density, dx, 0), dy, 1), dz, 2)
    normals = np.zeros_like(points)
    h = max(cell * 2.0, 0.05)
    for a in range(3):
        plus = points.copy(); plus[:, a] += h
        minus = points.copy(); minus[:, a] -= h
        normals[:, a] = sample(smoothed, minus) - sample(smoothed, plus)
    length = np.linalg.norm(normals, axis=1, keepdims=True)
    solid = (length[:, 0] < 1.0e-6) & (sample(density, points) > 0.5)
    normals = np.where(length > 1.0e-6, normals / np.maximum(length, 1.0e-9), 0.0)
    normals[solid] = 0.0
    # Free space with no gradient sees the open sky.
    flat = np.linalg.norm(normals, axis=1) < 0.5
    normals[flat] = np.array([0.0, 1.0, 0.0])

    dirs = hemisphere(directions)
    steps = max(1, int(reach / cell))
    up = np.where(np.abs(normals[:, 1:2]) > 0.999,
                  np.array([0.0, 0.0, 1.0]), np.array([0.0, 1.0, 0.0]))
    tangents = np.cross(up, normals)
    tangents /= np.maximum(np.linalg.norm(tangents, axis=1, keepdims=True), 1.0e-9)
    bitangents = np.cross(normals, tangents)
    starts = points + normals * max(cell * 3.0, 0.15)
    open_fraction = np.zeros(len(points))
    for local, _w in dirs:
        march = (normals * local[2] + tangents * local[0] + bitangents * local[1])
        blocked = solid.copy()
        for step in range(steps):
            p = starts + march * (step * cell)
            index = np.floor((p - lo) / cell).astype(int)
            inside = np.all(index >= 0, axis=1) & np.all(index < dims[None, :], axis=1)
            hit = np.zeros(len(points), dtype=bool)
            if inside.any():
                hit[inside] = grid[index[inside, 0], index[inside, 1], index[inside, 2]]
            blocked |= inside & hit
        open_fraction += (~blocked).astype(float) / len(dirs)

    field = np.round(np.clip(open_fraction, 0.0, 1.0) * 255.0).astype(int).reshape(LATTICE)
    scene["sky_field"] = {
        "dims": list(LATTICE),
        "data": field.reshape(-1).tolist(),
        "provenance": "inferred-occlusion",
        "support": "points",
    }

    (work / "sections/scene.bin").write_text(json.dumps(scene))
    manifest = json.loads((work / "manifest.json").read_text())
    spec = []
    for section in manifest["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={work / 'sections' / (section['name'] + '.bin')}"]
    subprocess.run([M.RHEO, "bundle", "pack", "--manifest", str(work / "manifest.json"),
                    "--seed", *spec, "--out", str(out)], check=True, capture_output=True)

    values = field.reshape(-1)
    print(f"sky field: {LATTICE}  median {np.median(values) / 255.0:.2f} "
          f"p10 {np.percentile(values, 10) / 255.0:.2f} "
          f"p90 {np.percentile(values, 90) / 255.0:.2f} -> {out}")


if __name__ == "__main__":
    main()
