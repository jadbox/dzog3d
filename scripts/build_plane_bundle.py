#!/usr/bin/env python3
"""Package a reconstructed 2D plane as a bundle the door of rheo-play reads.

Sections: `plane/mosaic` (the observed plane as PNG) and `scene/plane` (world
extent + the motor that produced it). The player free-roams it by camera
translation, the same `--poses` interface as a 3D bundle.

usage: build_plane_bundle.py <mosaic.png> <out.rheob> [--source NAME]
"""
import json, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
MOSAIC = Path(sys.argv[1]); OUT = Path(sys.argv[2])
SOURCE = sys.argv[sys.argv.index("--source") + 1] if "--source" in sys.argv else MOSAIC.stem
img = Image.open(MOSAIC)
meta = {
    "schema": "ecrs/plane/1",
    "world": [img.width, img.height],
    "motor": "translation",
    "source": SOURCE,
    "coverage": None,
}
with tempfile.TemporaryDirectory(prefix="plane_bundle_") as tmp:
    tmp = Path(tmp)
    (tmp / "plane.json").write_text(json.dumps(meta, indent=1))
    (tmp / "manifest.json").write_text(json.dumps({"schema": "ecrs/plane/1", "name": SOURCE}, indent=1))
    subprocess.run([
        str(ROOT / "target/fast/rheo"), "bundle", "pack",
        "--manifest", str(tmp / "manifest.json"),
        "--out", str(OUT),
        "--section", f"plane/mosaic=observed={MOSAIC}",
        "--section", f"scene/plane=observed={tmp / 'plane.json'}",
    ], check=True)
print(f"wrote {OUT} ({OUT.stat().st_size} bytes, {img.width}x{img.height})")
