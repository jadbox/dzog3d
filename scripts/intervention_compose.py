#!/usr/bin/env python3
"""Compose an intervention: observed photo + the introduced light's delta.

The engine's law is base + field. The dense face supplies the base (the
per-pixel photo, sharp); the renderer supplies the introduced light as the
difference between a lit and an unlit pass of the *same* geometry, which
cancels the coarse mesh shading and leaves only the light.

usage: intervention_compose.py <bundle> <poses.json> <frames> <photo|unlit|lit> <outdir> [--intensity I]
Writes each frame as observed_photo + (lit - unlit), clamped.
"""
import subprocess, os, sys, json
from pathlib import Path
import numpy as np
from PIL import Image

BUNDLE, POSES, FRAMES, MODE, OUT = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
INTENSITY = arg("--intensity", 1.5)
REPO = Path(__file__).resolve().parent.parent
PLAY = str(REPO / "target/fast/rheo-play")
OUTD = Path(OUT); OUTD.mkdir(parents=True, exist_ok=True)

base_env = dict(os.environ)
base_env["RHEO_NO_OVERLAY"] = "1"

def run(tag, extra):
    d = Path(f"/tmp/opencode/ivc_{tag}")
    subprocess.run(["rm", "-rf", d]); d.mkdir(parents=True)
    env = dict(base_env); env.update(extra)
    r = subprocess.run([PLAY, "--bundle", BUNDLE, "--play", "--poses", POSES,
                        "--frames", str(FRAMES), "--width", "640", "--height", "360",
                        "--record", str(d)], env=env, capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stderr[-500:])
    return d

LIGHT = sys.argv[sys.argv.index("--light") + 1] if "--light" in sys.argv else "0,0.42,0,0,0.42,-0.19"
if MODE == "photo":
    # dense face: the projector's per-pixel photo at the mesh hit
    d = run("photo", {})
elif MODE == "unlit":
    d = run("unlit", {"RHEO_NO_DENSITY": "1", "RHEO_NO_DENSE_APPEARANCE": "1",
                      "RHEO_NO_REPROJECT": "1", "RHEO_FIELD_AT_OBSERVED": "1",
                      "RHEO_INTERVENE": "1",
                      "RHEO_SPAWN_LIGHT": f"{LIGHT},0.0"})
elif MODE == "lit":
    d = run("lit", {"RHEO_NO_DENSITY": "1", "RHEO_NO_DENSE_APPEARANCE": "1",
                    "RHEO_NO_REPROJECT": "1", "RHEO_FIELD_AT_OBSERVED": "1",
                    "RHEO_INTERVENE": "1",
                    "RHEO_SPAWN_LIGHT": f"{LIGHT},{INTENSITY}"})
else:
    raise SystemExit("mode must be photo|unlit|lit")

for f in sorted(d.glob("frame_*.png")):
    Image.open(f).save(OUTD / f.name)
print(f"{MODE}: {FRAMES} frames -> {OUTD}")
