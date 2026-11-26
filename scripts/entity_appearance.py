#!/usr/bin/env python3
"""Entity appearance: is a discovered track a world body or a screen overlay?

Motion alone cannot decide a static overlay: a hero-select icon on a still
camera is indistinguishable from a static body by its track. This instrument
adds the witnesses the track lacks:

- the observer's *translation* over the entity's frames (a body's depth needs a
  translating observer; a rotation-only capture sees a projection);
- the observer's orientation span (rotation is not translation);
- the crop's appearance: a UI icon is crisp and palette-poor (high edge
  density, many quantised colours), a scene object carries the footage's grain.

usage: entity_appearance.py <entities.json> <crops-dir> <evidence.json> <frames-dir>
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def main() -> None:
    report = json.loads(Path(sys.argv[1]).read_text())
    crops = Path(sys.argv[2])
    evidence = json.loads(Path(sys.argv[3]).read_text())
    frames = Path(sys.argv[4])
    names = sorted(p.name for p in frames.glob("*.png"))
    cameras = {camera["name"]: camera for camera in evidence["cameras"]}

    print(
        f"entities {len(report['entities'])}  hud {report.get('hud_fraction', 0.0)*100:.1f}%  "
        f"creatures {report.get('creatures', 0)}  items {report.get('items', 0)}"
    )
    for entity in report["entities"]:
        samples = entity.get("sample_observations", [])
        frames_used = [sample["frame"] for sample in samples]
        centres = np.array([sample["centre"] for sample in samples], float)
        positions = []
        forwards = []
        for index in frames_used:
            if index >= len(names):
                continue
            camera = cameras.get(names[index])
            if not camera:
                continue
            positions.append(camera["center"])
            w, x, y, z = camera["quaternion"]
            # Camera forward in world coordinates: R^T (0, 0, 1).
            forward = [
                2 * (x * z + w * y),
                2 * (y * z - w * x),
                1 - 2 * (x * x + y * y),
            ]
            forwards.append(forward)
        positions = np.array(positions) if positions else np.zeros((0, 3))
        forwards = np.array(forwards) if forwards else np.zeros((0, 3))
        translation = (
            float(np.linalg.norm(positions.max(0) - positions.min(0)))
            if len(positions) > 1
            else 0.0
        )
        orientation = 0.0
        if len(forwards) > 1:
            cos = np.clip(forwards @ forwards.T, -1.0, 1.0)
            orientation = float(np.degrees(np.arccos(cos.min())))
        pixel_span = (
            float(np.linalg.norm(centres.max(0) - centres.min(0)))
            if len(centres) > 1
            else 0.0
        )
        saturation = edge = 0.0
        colours = 0
        crop = crops / f"e{entity['id']:02d}_{entity.get('kind', 'entity')}_f{entity.get('best_frame', 0):04d}.png"
        if not crop.exists():
            matches = sorted(crops.glob(f"e{entity['id']:02d}_*.png"))
            crop = matches[0] if matches else None
        if crop and crop.exists():
            image = np.asarray(Image.open(crop).convert("RGB"), float)
            high = image.max(2)
            low = image.min(2)
            saturation = float(np.mean((high - low) / np.maximum(high, 1.0)))
            gx = np.abs(np.diff(image.mean(2), axis=1)).mean() if image.shape[1] > 1 else 0.0
            gy = np.abs(np.diff(image.mean(2), axis=0)).mean() if image.shape[0] > 1 else 0.0
            edge = float((gx + gy) / 2.0)
            colours = len(np.unique((image // 32).astype(int).reshape(-1, 3), axis=0))
        print(
            f"#{entity['id']:2d} {entity.get('kind', '?'):9s} frames {entity['first_frame']:3d}-{entity['last_frame']:3d}"
            f"  camera translation {translation:5.2f} m  rotation {orientation:5.1f} deg"
            f"  pixel span {pixel_span:5.1f} px"
            f"  area {entity['mean_area_frac']*100:4.1f}%  sat {saturation:.2f} edge {edge:4.1f} colours {colours:3d}"
        )
    print(
        "read: a world body needs camera translation (the depth witness); a"
        " screen overlay is crisp, palette-poor, and rides a still or rotating"
        " observer. A lift without translation is a projection, not a body."
    )


if __name__ == "__main__":
    main()
