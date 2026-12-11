#!/usr/bin/env python3
"""Intervention sequence: observed photo + the introduced light's delta.

Three passes of the same bundle and camera — the dense-face photo, the
renderer with the introduced light at zero, and the renderer with it at
strength — then photo + (lit - unlit) per frame. The subtraction cancels the
coarse mesh base and leaves only the introduced light, so the frame keeps the
footage's fidelity and gains a shadowed light.

usage: intervention_sequence.py <bundle> <poses.json> <frames> <outdir>
       [--light x0,y0,z0,x1,y1,z1] [--intensity I] [--width 640] [--height 360]
"""
import json, os, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

BUNDLE, POSES, FRAMES, OUT = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
def arg(flag, default, cast=str):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
LIGHT = arg("--light", "0,0.12,-0.12,0,0.12,-0.95")
INTENSITY = arg("--intensity", 30.0, float)
W = arg("--width", 640, int)
H = arg("--height", 360, int)
REPO = Path(__file__).resolve().parent.parent
PLAY = str(REPO / "target/fast/rheo-play")
OUTD = Path(OUT); OUTD.mkdir(parents=True, exist_ok=True)

poses = json.load(open(POSES))
cam = poses[0]
hold = f"/tmp/opencode/intervention_hold_{FRAMES}.json"
json.dump([cam] * FRAMES, open(hold, "w"))

def run(tag, extra):
    d = Path(f"/tmp/opencode/intervention_{tag}")
    subprocess.run(["rm", "-rf", d]); d.mkdir(parents=True)
    env = dict(os.environ); env["RHEO_NO_OVERLAY"] = "1"; env.update(extra)
    try:
        r = subprocess.run([PLAY, "--bundle", BUNDLE, "--play", "--poses", hold,
                            "--frames", str(FRAMES), "--width", str(W), "--height", str(H),
                            "--record", str(d)], env=env, capture_output=True, text=True,
                           timeout=600.0)
    except subprocess.TimeoutExpired:
        raise SystemExit(f"{tag}: timeout after 600s")
    if r.returncode != 0:
        raise SystemExit(f"{tag}: {r.stderr[-400:]}")
    return d

photo_d = run("photo", {})
unlit_d = run("unlit", {"RHEO_NO_DENSITY": "1", "RHEO_NO_DENSE_APPEARANCE": "1",
                        "RHEO_NO_REPROJECT": "1", "RHEO_FIELD_AT_OBSERVED": "1",
                        "RHEO_INTERVENE": "1",
                        "RHEO_SPAWN_LIGHT": f"{LIGHT},0.0"})
lit_d = run("lit", {"RHEO_NO_DENSITY": "1", "RHEO_NO_DENSE_APPEARANCE": "1",
                    "RHEO_NO_REPROJECT": "1", "RHEO_FIELD_AT_OBSERVED": "1",
                    "RHEO_INTERVENE": "1",
                    "RHEO_SPAWN_LIGHT": f"{LIGHT},{INTENSITY}"})

photo = np.asarray(Image.open(photo_d / "frame_0000.png").convert("RGB"), float)
deltas = []
for i in range(FRAMES):
    u = np.asarray(Image.open(unlit_d / f"frame_{i:04d}.png").convert("RGB"), float)
    l = np.asarray(Image.open(lit_d / f"frame_{i:04d}.png").convert("RGB"), float)
    d = np.clip(l - u, 0.0, 255.0)
    deltas.append(d.mean())
    final = np.clip(photo + d, 0, 255).astype(np.uint8)
    Image.fromarray(final).save(OUTD / f"frame_{i:04d}.png")
print(f"wrote {FRAMES} frames to {OUTD}; light delta mean {np.mean(deltas):.2f} "
      f"(min {np.min(deltas):.2f} max {np.max(deltas):.2f})")
