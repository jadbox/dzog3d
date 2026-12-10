#!/usr/bin/env python3
"""Consequence sheet: source | world | world + intervention | provenance.

The one image the claim needs. Four panels at the same pose, with the
measured numbers printed where they belong: the world's error against the
footage, and how much of the view the observed depth actually vouches for.

usage: consequence_sheet.py <bundle> <pose.json> <source.jpg> <photo.png>
                            <intervened.png> <out.png> [--width 640] [--height 360]
"""
import json, os, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

BUNDLE, POSE, SOURCE, PHOTO, INTERVENED, OUT = sys.argv[1:7]
def arg(flag, default, cast=int):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
W, H = arg("--width", 640), arg("--height", 360)
REPO = Path(__file__).resolve().parent.parent

pose = json.load(open(POSE))
one = pose[0] if isinstance(pose, list) else pose
hold = "/tmp/opencode/consequence_pose.json"
json.dump([one], open(hold, "w"))

prov_dir = Path("/tmp/opencode/consequence_prov")
subprocess.run(["rm", "-rf", prov_dir]); prov_dir.mkdir(parents=True)
env = dict(os.environ)
env.update({"RHEO_NO_OVERLAY": "1", "RHEO_PROVENANCE_VIEW": "1",
            "RHEO_FIELD_AT_OBSERVED": "1"})
r = subprocess.run([str(REPO / "target/fast/rheo-play"), "--bundle", BUNDLE, "--play",
                    "--poses", hold, "--frames", "1", "--width", str(W), "--height", str(H),
                    "--record", str(prov_dir)], env=env, capture_output=True, text=True)
if r.returncode != 0:
    raise SystemExit(r.stderr[-400:])

src = Image.open(SOURCE).convert("RGB").resize((W, H), Image.BILINEAR)
photo = Image.open(PHOTO).convert("RGB")
intervened = Image.open(INTERVENED).convert("RGB")
prov = Image.open(prov_dir / "frame_0000.png").convert("RGB")

mae = float(np.abs(np.asarray(photo, float) - np.asarray(src, float)).mean())
a = np.asarray(prov, float)
green = float(((a[:, :, 1] > 1.5 * a[:, :, 0]) & (a[:, :, 1] > 1.1 * a[:, :, 2])).mean())

panels = [
    ("source footage", src),
    (f"the world at that pose\nMAE {mae:.2f}", photo),
    ("+ an introduced light\n(the light is not in the footage)", intervened),
    (f"provenance\n{100*green:.0f}% measured · green=observed yellow=inferred", prov),
]
sheet = Image.new("RGB", (W * 4, H + 64), (20, 20, 20))
dr = ImageDraw.Draw(sheet)
dr.text((8, 6), "One video, one world, one intervention: the corridor is footage; the light is the field. "
                "The engine states which is which.", fill=(255, 220, 120))
for i, (label, im) in enumerate(panels):
    sheet.paste(im, (W * i, 64))
    for j, line in enumerate(label.split("\n")):
        dr.text((W * i + 8, 22 + 12 * j), line, fill=(225, 225, 225))
sheet.save(OUT)
print(f"wrote {OUT}: photo MAE {mae:.2f}, provenance {100*green:.1f}% measured")
