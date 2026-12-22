#!/usr/bin/env python3
"""Place the discovery's observed crops at their measured supports.

The support is derived, not tuned: the screen foot ray is intersected with the
actor's own local support plane, and the world height is the observed screen
height at that distance (dist * bbox_px / fy). Appearance is the footage's
crop; the support is labelled `inferred-support`.

usage: billboard_pack.py <seed.rheob> <evidence.json> <audit.json> <frames> <out.rheob> [--actor N]
"""
import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

PROJECT = Path(__file__).resolve().parent.parent


def main() -> None:
    seed = Path(sys.argv[1])
    evidence = json.loads(Path(sys.argv[2]).read_text())
    audit = json.loads(Path(sys.argv[3]).read_text())
    frames = Path(sys.argv[4])
    out = Path(sys.argv[5])
    actor_index = int(sys.argv[sys.argv.index("--actor") + 1]) if "--actor" in sys.argv else 0
    entities_path = Path(sys.argv[sys.argv.index("--entities") + 1]) if "--entities" in sys.argv else Path(sys.argv[2]).with_name("entities.json")

    unpacked = Path("/tmp/opencode/billboard_unpack")
    scene = M.bundle_scene(seed, unpacked)
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    K = evidence["intrinsics"]
    fx, fy, cx, cy = (float(K[k]) for k in ("fx", "fy", "cx", "cy"))
    height_px, width_px = int(K["height"]), int(K["width"])
    cameras = M.cameras(evidence, frame, "all")

    actor = audit["actors"][actor_index]
    test = actor["world_test"]
    support = test["local_support"]
    plane = float(support["height"])
    # The observer's own upright: the mean camera down, carried into the frame.
    down = np.zeros(3)
    for camera in evidence["cameras"]:
        down += M.quat_rotation(camera["quaternion"]).T @ np.array([0.0, 1.0, 0.0])
    down /= np.linalg.norm(down)
    up = frame.rotation @ (-down)
    up /= np.linalg.norm(up)

    # The entity's own observed crop: its rgb/mask grid, no re-crop of a frame.
    entities = json.loads(entities_path.read_text())["entities"]
    entity = max(entities, key=lambda e: e.get("mean_area_frac", 0.0))
    grid = int(entity["grid_w"])
    rgb = np.array(entity["rgb"], np.uint8).reshape(grid, grid, 3)
    mask = np.array(entity["mask"], float).reshape(grid, grid)
    crop = Image.fromarray(rgb).convert("RGB")
    crop.putalpha(Image.fromarray((np.clip(mask, 0, 1) * 255).astype(np.uint8)))
    name = sorted(p.name for p in frames.glob("*.png"))[entity["best_frame"]]
    scale = width_px / 320.0
    x0, y0, x1, y1 = [v * scale for v in entity["best_bbox"]]

    camera = cameras[name]
    foot_u = 0.5 * (x0 + x1)
    foot_v = y1
    direction = camera.to_camera.T @ np.array(
        [(foot_u - cx) / fx, (foot_v - cy) / fy, 1.0]
    )
    direction /= np.linalg.norm(direction)
    denom = float(up @ direction)
    distance = (plane - float(up @ camera.position)) / denom
    foot = camera.position + distance * direction
    support_distance = float(np.linalg.norm(foot - camera.position))
    height = support_distance * (y1 - y0) / fy
    width = height * (x1 - x0) / max(y1 - y0, 1.0)
    rgba = list(crop.convert("RGBA").tobytes())

    style_path = unpacked / "sections" / "style.bin"
    style = json.loads(style_path.read_text()) if style_path.exists() else {}
    style["billboards"] = [
        {
            "position": [float(v) for v in foot],
            "up": [float(v) for v in up],
            "height": float(height),
            "width": float(width),
            "width_px": int(crop.width),
            "height_px": int(crop.height),
            "rgba": rgba,
            "provenance": "inferred-support",
        }
    ]
    style_path.write_text(json.dumps(style))

    manifest = json.loads((unpacked / "manifest.json").read_text())
    spec = []
    for section in manifest["sections"]:
        spec += [
            "--section",
            f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'].replace('/', '__') + '.bin')}",
        ]
    if "style" not in [section["name"] for section in manifest["sections"]]:
        spec += ["--section", f"style=inferred={style_path}"]
    subprocess.run(
        [str(PROJECT / M.RHEO), "bundle", "pack", "--manifest",
         str(unpacked / "manifest.json"), "--seed", *spec, "--out", str(out)],
        check=True,
    )
    print(
        f"billboard_pack: {out} actor {actor_index} frame {name} "
        f"foot {np.round(foot, 3).tolist()} distance {support_distance:.2f} m "
        f"H {height:.2f} m W {width:.2f} m crop {crop.size} provenance inferred-support"
    )


if __name__ == "__main__":
    main()
