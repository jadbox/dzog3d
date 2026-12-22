#!/usr/bin/env python3
"""Thin-structure fit: cluster the points that stand in front of the room's planes.

The film corpus is a pergola. Its slats sit 0.5-1 m in front of the fitted room,
so a single depth through the room cannot be right at a pixel, and the existing
plane fitter recovers zero planes (the slats are too thin and too few for a plane
support test). This treats them as *patches* instead: grid the unsupported points,
keep the connected clusters, and give each one a thin box of its own extent.

Labelled `inferred-structure`: a cluster is a hypothesis about a slat, not a
measured surface.

usage: python3 scripts/thin_structure.py <bundle> <evidence> <out> [--write]
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

RHEO = "target/fast/dzog-tool"


def main() -> None:
    bundle, evidence_path, out = map(Path, sys.argv[1:4])
    write = "--write" in sys.argv
    work = out.parent / (out.stem + "_thin")
    if work.exists():
        shutil.rmtree(work)
    subprocess.run([RHEO, "bundle", "unpack", str(bundle), str(work)],
                   check=True, capture_output=True)
    scene = json.loads((work / "sections/scene.bin").read_text())
    evidence = json.loads(evidence_path.read_text())
    frame = scene["observed"]["frame"]
    rotation = np.array(frame["rotation"], float)
    scale = float(frame["scale"])
    origin = np.array(frame["origin"], float)

    fit_names = {c["name"] for c in evidence["cameras"] if c["split"] == "fit"}
    points = np.array([
        scale * (rotation @ np.array(p["xyz"], float) - origin)
        for p in evidence["points"]
        if any(o["camera"] in fit_names for o in p.get("observations", []))
    ])
    panels = [(np.array(p["min"], float), np.array(p["max"], float)) for p in scene["panels"]]
    capsules = [(np.array(c["a"], float), np.array(c["b"], float), float(c["radius"]))
                for c in scene.get("capsules", [])]

    # On a panel's surface: supported. Inside a capsule: a body.
    def supported(point):
        for lo, hi in panels:
            inside = np.all(point >= lo - 0.10) and np.all(point <= hi + 0.10)
            if inside:
                return True
        for a, b, radius in capsules:
            ab = b - a
            length = float(ab @ ab)
            t = 0.0 if length < 1e-9 else float(np.clip((point - a) @ ab / length, 0.0, 1.0))
            if np.linalg.norm(point - (a + ab * t)) <= radius + 0.10:
                return True
        return False

    loose = np.array([p for p in points if not supported(p)])
    print(f"points {len(points)}  unsupported {len(loose)}")

    cell = 0.20
    keys = np.floor(loose / cell).astype(int)
    occupied = {tuple(k): [] for k in keys}
    for key, point in zip(map(tuple, keys), loose):
        occupied[key].append(point)
    remaining = set(occupied)
    clusters = []
    while remaining:
        start = remaining.pop()
        component = [start]
        cursor = 0
        while cursor < len(component):
            key = component[cursor]
            cursor += 1
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    for dz in (-1, 0, 1):
                        neighbour = (key[0] + dx, key[1] + dy, key[2] + dz)
                        if neighbour in remaining:
                            remaining.remove(neighbour)
                            component.append(neighbour)
        members = [p for key in component for p in occupied[key]]
        if len(members) >= 40:
            clusters.append(np.array(members))

    print(f"clusters {len(clusters)}")
    emit = []
    for members in clusters:
        lo = members.min(axis=0)
        hi = members.max(axis=0)
        extent = hi - lo
        # A slat is a thin box: give every axis a minimum thickness so the patch
        # is a surface, not a line.
        thin = np.argmin(extent)
        hi[thin] = lo[thin] + max(extent[thin], 0.04)
        emit.append((lo, hi, len(members)))
    emit.sort(key=lambda item: -item[2])
    for lo, hi, count in emit[:8]:
        extent = hi - lo
        print(f"  n {count:4}  extent {np.round(extent, 2)}  centre {np.round((lo + hi) / 2, 2)}")
    if not write:
        return
    for lo, hi, _ in emit:
        scene["panels"].append({
            "min": [float(v) for v in lo],
            "max": [float(v) for v in hi],
            "albedo": [0.55, 0.54, 0.52],
            "accent": [0.42, 0.41, 0.39],
            "roughness": 0.72,
            "metallic": 0.02,
            "pattern": 2,
            "form": 0,
            "form_depth": 0.0,
            "form_scale": 0.0,
            "form_anisotropy": 0.0,
            "provenance": "inferred-structure",
        })
    (work / "sections/scene.bin").write_text(json.dumps(scene))
    manifest = work / "manifest.json"
    spec = []
    for section in json.loads(manifest.read_text())["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={work / 'sections' / (section['name'] + '.bin')}"]
    subprocess.run([RHEO, "bundle", "pack", "--manifest", str(manifest), "--seed", *spec,
                    "--out", str(out)], check=True, capture_output=True)
    print(f"panels {len(scene['panels'])} -> {out}")


if __name__ == "__main__":
    main()
