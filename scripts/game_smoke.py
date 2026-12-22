#!/usr/bin/env python3
"""Quality smoke across games: does each seed render a coherent frame?

A gate can pass while a seed renders black, floats geometry or crashes on another
corpus. This runs the *player* on each game's seed at the seed's own camera and
checks the frame is a picture, not a void:

  render ok        the player exits 0 and writes a frame
  luma             mean in (6, 250): not black, not blown out
  void fraction    < 95 % of pixels below luma 6
  structure        high-pass std > 1.0: a picture has gradients

usage: python3 scripts/game_smoke.py [name=bundle ...]
       with no arguments it uses the recorded corpus list.
"""
from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

CORPUS = [
    ("quake", Path("/mnt/storage/opencode/v4/q1_pinned.rheob")),
    ("doom", Path("/mnt/storage/opencode/doom_audit/doom_modern_observed.rheob")),
    ("doom_authored", Path("/mnt/storage/opencode/doom_audit/doom_modern.rheob")),
    ("blake", Path("/mnt/storage/opencode/blake_style/blake_style.rheob")),
    ("film", Path("/tmp/opencode/v7/film_pipeline.rheob")),
]

LUMA_FLOOR, LUMA_CEIL, VOID_LIMIT, STRUCTURE_FLOOR = 6.0, 250.0, 0.95, 1.0


def seed_pose(scene: dict) -> dict:
    camera = scene.get("camera") or {}
    return {
        "position": camera.get("position", [0.0, 1.6, 0.0]),
        "yaw": float(camera.get("yaw", 0.0)),
        "pitch": float(camera.get("pitch", 0.0)),
        "fov_deg": float(camera.get("fov_deg", 60.0)),
    }


def main() -> None:
    pairs = CORPUS
    if len(sys.argv) > 1:
        pairs = []
        for token in sys.argv[1:]:
            name, path = token.split("=", 1)
            pairs.append((name, Path(path)))
    work = Path(tempfile.mkdtemp(prefix="game_smoke_", dir="/tmp/opencode"))
    rows = []
    for name, bundle in pairs:
        if not bundle.exists():
            rows.append((name, "missing", "", "", "", str(bundle)))
            continue
        try:
            scene = M.bundle_scene(bundle, work / f"scene_{name}")
        except Exception as error:
            rows.append((name, "unpack-fail", "", "", "", str(error)[:40]))
            continue
        pose = seed_pose(scene)
        png = work / f"{name}.png"
        ok = M.render(bundle, pose, png, 1.0, 960, 540, work / f"r_{name}")
        if not ok:
            rows.append((name, "render-fail", "", "", "", ""))
            continue
        gray = np.asarray(Image.open(png).convert("L"), dtype=np.float32)
        luma = float(gray.mean())
        void = float((gray < LUMA_FLOOR).mean())
        structure = float(M.high_pass(gray).std())
        verdict = "ok"
        if not (LUMA_FLOOR <= luma <= LUMA_CEIL):
            verdict = "luma-out-of-range"
        elif void >= VOID_LIMIT:
            verdict = "void"
        elif structure <= STRUCTURE_FLOOR:
            verdict = "flat"
        rows.append((name, verdict, f"{luma:.1f}", f"{void:.3f}", f"{structure:.2f}", ""))
    width = max(len(r[0]) for r in rows)
    print(f"{'seed':<{width}}  {'verdict':<18}{'luma':>7}{'void':>7}{'hp-std':>8}  note")
    for row in rows:
        print(f"{row[0]:<{width}}  {row[1]:<18}{row[2]:>7}{row[3]:>7}{row[4]:>8}  {row[5]}")
    bad = [row for row in rows if row[1] != "ok"]
    print(f"game_smoke: {len(rows) - len(bad)}/{len(rows)} ok")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
