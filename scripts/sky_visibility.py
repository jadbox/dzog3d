#!/usr/bin/env python3
"""Bake each panel's sky-visibility field into its page's alpha channel.

The appearance page's RGB is what a surface *is*; its alpha becomes the flux it
admits — a per-texel sky-visibility field (ambient occlusion by the
reconstruction). One support, two faces, the same uv: the appearance page already
exists, the shader already samples it, so the field needs no second atlas and no
second channel.

The field is `inferred-occlusion`: it is computed from the reconstructed points,
not measured directly. It is the physical answer to a measured failure — the film
seed renders the ceiling under the pergola at 119 where the footage is 35, because
its sky is ambient with nothing occluding it.

RETIRED CARRIER. Writing the field into the appearance page's alpha is
inadmissible under whitepaper §3.3.1: one provenance per record, and an
appearance page is not a flux record. This module is kept for its *operator*
(`hemisphere`, `occupancy`, `visibility_field`), which `sky_operator_gate.py`
uses as the independent CPU reference for the shader's `hemisphere_visibility`.

usage: python3 scripts/sky_visibility.py <bundle> <evidence> <out>
       [--cell 0.12] [--directions 16] [--range 4.0] [--coarse 64]
"""
from __future__ import annotations

import json
import math
import shutil
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M


def occupancy(evidence: dict, frame: M.Frame, lo: np.ndarray, hi: np.ndarray, cell: float,
              exclude_plane=None, dilation: int = 0, self_shell: float = 0.25):
    """A voxel grid of the reconstruction's points, the sky's occluders.

    `exclude_plane` drops the points of the surface being shaded: a thin slat
    blocks the sky for its neighbours, but a wall does not occlude itself. Without
    that, oblique rays run along the panel plane and hit its own samples (measured:
    a wall's visibility read 0.17 instead of open).
    """
    dims = np.maximum(np.ceil((hi - lo) / cell).astype(int) + 1, 1)
    grid = np.zeros(dims, dtype=bool)
    normal = offset = None
    if exclude_plane is not None:
        normal, offset = exclude_plane
    for point in evidence["points"]:
        world = frame.to_world(point["xyz"])
        if normal is not None and abs(float(normal @ world) + offset) < self_shell:
            continue
        index = np.floor((world - lo) / cell).astype(int)
        if not (np.all(index >= 0) and np.all(index < dims)):
            continue
        # Optional dilation: a surface sampled at centimetres blocks as a surface
        # rather than as isolated points. Coarse cells plus dilation over-block
        # badly (a 3x3x3 dilation at 0.12 m turns the lattice into a wall).
        radius = int(dilation)
        for dx in range(-radius, radius + 1):
            for dy in range(-radius, radius + 1):
                for dz in range(-radius, radius + 1):
                    cell_index = index + np.array([dx, dy, dz])
                    if np.all(cell_index >= 0) and np.all(cell_index < dims):
                        grid[tuple(cell_index)] = True
    return grid, dims


def hemisphere(directions: int) -> list[tuple[np.ndarray, float]]:
    """Stratified cosine-weighted hemisphere directions in the tangent frame."""
    side = int(round(math.sqrt(directions)))
    out = []
    for i in range(side):
        for j in range(side):
            # Cosine-weighted: r = sqrt(u), theta uniform.
            u = (i + 0.5) / side
            v = (j + 0.5) / side
            r = math.sqrt(u)
            phi = 2.0 * math.pi * v
            local = np.array([r * math.cos(phi), r * math.sin(phi), math.sqrt(max(0.0, 1.0 - u))])
            out.append((local, u))
    return out


def observed_side(scene: dict, evidence: dict, panel_index: int) -> int:
    """Which side of a panel the footage saw: +1 along the axis, or -1.

    The visible side is not "away from the room centre" — a ceiling is seen from
    below. It is the side the observing cameras stand on, so it is read from the
    same ownership the gates use.
    """
    import v2_form_metric as V
    frame = M.Frame.of(scene)
    fit = M.cameras(evidence, frame, "fit")
    panels = [(p["min"], p["max"]) for p in scene["panels"]]
    lo = np.array(scene["panels"][panel_index]["min"], float)
    hi = np.array(scene["panels"][panel_index]["max"], float)
    axis = int(np.argmin(hi - lo))
    centre = 0.5 * (lo + hi)
    fov = float(scene["camera"]["fov_deg"])
    votes = 0
    for name, pose in V.poses(scene, evidence, ("fit",)).items():
        camera = fit.get(name)
        if camera is None:
            continue
        owner, _, _ = M.ownership(panels, pose, fov, 960, 540, stride=8)
        if not np.any(owner == panel_index):
            continue
        votes += 1 if (camera.position[axis] - centre[axis]) > 0 else -1
    return 1 if votes >= 0 else -1


def panel_basis(panel: dict, room_mid: np.ndarray, side: int = 0):
    lo = np.array(panel["min"], float)
    hi = np.array(panel["max"], float)
    extent = hi - lo
    axis = int(np.argmin(extent))
    centre = 0.5 * (lo + hi)
    normal = np.zeros(3)
    normal[axis] = float(side) if side != 0 else (1.0 if centre[axis] >= room_mid[axis] else -1.0)
    u_axis, v_axis = (axis + 1) % 3, (axis + 2) % 3
    u = np.zeros(3); u[u_axis] = 1.0
    v = np.zeros(3); v[v_axis] = 1.0
    return lo, hi, axis, normal, u, v


def visibility_field(panel: dict, room_mid: np.ndarray, grid, dims, lo0,
                     cell: float, sampling: int, reach: float, directions,
                     self_shell: float = 0.25, side: int = 0) -> np.ndarray | None:
    lo, hi, axis, normal, u, v = panel_basis(panel, room_mid, side)
    extent = hi - lo
    long_side = max(extent[(axis + 1) % 3], extent[(axis + 2) % 3])
    if long_side < 1e-3:
        return None
    su = max(2, int(round(sampling * extent[(axis + 1) % 3] / long_side)))
    sv = max(2, int(round(sampling * extent[(axis + 2) % 3] / long_side)))
    gu = lo[(axis + 1) % 3] + extent[(axis + 1) % 3] * (np.arange(su) + 0.5) / su
    gv = lo[(axis + 2) % 3] + extent[(axis + 2) % 3] * (np.arange(sv) + 0.5) / sv
    points = np.zeros((sv, su, 3))
    points[:, :, axis] = 0.5 * (lo[axis] + hi[axis])
    points[:, :, (axis + 1) % 3] = gu[None, :]
    points[:, :, (axis + 2) % 3] = gv[:, None]
    flat = points.reshape(-1, 3)
    steps = max(1, int(reach / cell))
    offsets = self_shell + (np.arange(steps) + 0.5) * cell
    total = np.zeros(len(flat))
    weight = np.zeros(len(flat))
    for local, w in directions:
        direction = normal * local[2] + u * local[0] + v * local[1]
        blocked = np.zeros(len(flat), dtype=bool)
        for t in offsets:
            sample = flat + direction[None, :] * t
            index = np.floor((sample - lo0) / cell).astype(int)
            inside = np.all(index >= 0, axis=1) & np.all(index < dims[None, :], axis=1)
            hit = np.zeros(len(flat), dtype=bool)
            if inside.any():
                hit[inside] = grid[index[inside, 0], index[inside, 1], index[inside, 2]]
            blocked |= hit
            if blocked.all():
                break
        total += w * (~blocked)
        weight += w
    field = (total / np.maximum(weight, 1e-9)).reshape(sv, su)
    return field


def main() -> None:
    bundle, evidence_path, out = map(Path, sys.argv[1:4])
    def option(flag, default):
        return float(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
    cell = option("--cell", 0.08)
    dilation = int(option("--dilate", 0))
    # One support cell: everything within the reconstruction's own sampling quantum
    # of the surface *is* the surface, not an occluder of it.
    self_shell = option("--self", 0.25)
    directions = int(option("--directions", 16))
    reach = option("--range", 4.0)
    coarse = int(option("--coarse", 64))

    work = out.parent / (out.stem + "_vis")
    if work.exists():
        shutil.rmtree(work)
    scene = M.bundle_scene(bundle, work)
    evidence = json.loads(evidence_path.read_text())
    frame = M.Frame.of(scene)
    room_lo = np.array(scene["room"]["min"], float) - 0.5
    room_hi = np.array(scene["room"]["max"], float) + 0.5
    room_mid = 0.5 * (room_lo + room_hi)
    dirs = hemisphere(directions)
    sampled = 0
    for index, panel in enumerate(scene["panels"]):
        page = panel.get("sample")
        if not page:
            continue
        side = observed_side(scene, evidence, index)
        lo_p, hi_p, axis, normal, _u, _v = panel_basis(panel, room_mid, side)
        plane = float(normal[axis]) * 0.5 * (lo_p[axis] + hi_p[axis])
        grid, dims = occupancy(evidence, frame, room_lo, room_hi, cell,
                               exclude_plane=(normal, -plane), dilation=dilation,
                               self_shell=self_shell)
        field = visibility_field(panel, room_mid, grid, dims, room_lo, cell, coarse, reach, dirs,
                                 self_shell=self_shell, side=side)
        if field is None:
            continue
        field = np.clip(field, 0.0, 1.0)
        upsampled = np.asarray(
            Image.fromarray((field * 255).astype(np.uint8)).resize(
                (page["width"], page["height"]), Image.BILINEAR),
            dtype=float) / 255.0
        rgba = np.array(page["rgba"], dtype=float).reshape(page["height"], page["width"], 4)
        rgba[..., 3] = np.round(upsampled * 255.0)
        page["rgba"] = rgba.reshape(-1).astype(int).tolist()
        page["alpha_provenance"] = "sky-visibility"
        panel["visibility_provenance"] = "inferred-occlusion"
        sampled += 1
        print(f"  panel {index:2} {page['width']}x{page['height']}  visibility "
              f"median {float(np.median(field)):.2f} p10 {float(np.percentile(field, 10)):.2f}")
    (work / "sections/scene.bin").write_text(json.dumps(scene))
    manifest = json.loads((work / "manifest.json").read_text())
    spec = []
    for section in manifest["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={work / 'sections' / (section['name'] + '.bin')}"]
    import subprocess
    subprocess.run([M.RHEO, "bundle", "pack", "--manifest", str(work / "manifest.json"),
                    "--seed", *spec, "--out", str(out)], check=True, capture_output=True)
    print(f"visibility: {sampled} pages -> {out}")


if __name__ == "__main__":
    main()
