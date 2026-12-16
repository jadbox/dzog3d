#!/usr/bin/env python3
"""Build the `evidence/dense` (DNSV) section from cached DepthPro2 depths.

The player's novel-pose reprojection needs measured depth: without it a pose
the capture never took has no observed radiance to unfold (B1's blobs). This
takes the per-view DP2 metric depths, matches them to the bundle's observed
views by name, converts metres to bundle-world units, and writes the section
the player already parses.

usage: dense_section.py <workdir> <bundle.rheob> [--downsample 4]
       [--world-per-metre 1.0] [--out <workdir>/dense_section.bin]
"""
import json, os, struct, subprocess, sys, tempfile
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
SCRATCH = Path(os.environ.get("RHEO_SCRATCH", "/mnt/storage/opencode/tmp"))
SCRATCH.mkdir(parents=True, exist_ok=True)
WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2])
def arg(flag, default):
    return sys.argv[sys.argv.index(flag) + 1] if flag in sys.argv else default
DS = int(arg("--downsample", 4))
WPM = float(arg("--world-per-metre", 1.0))
OUT = Path(arg("--out", str(WORK / "dense_section.bin")))

# The bundle's observed view names are the authority for matching.
tmp = Path(tempfile.mkdtemp(prefix="dense_", dir=SCRATCH))
subprocess.run([str(ROOT / "target/fast/dzog-tool"), "bundle", "unpack", str(BUNDLE), str(tmp)],
               check=True, capture_output=True)
app = (tmp / "sections" / "evidence__appearance.bin").read_bytes()
assert app[:4] == b"OBSV", app[:4]
count = struct.unpack("<I", app[4:8])[0]
off = 8
names = []
for _ in range(count):
    nl = struct.unpack("<I", app[off + 28:off + 32])[0]
    name = app[off + 32:off + 32 + nl].decode("utf-8", "replace")
    off = off + 32 + nl + 12 + struct.unpack("<I", app[off + 32 + nl + 8:off + 32 + nl + 12])[0]
    names.append(name)
print(f"appearance views {len(names)}")

def depth_for(name: str):
    stem = name.rsplit(".", 1)[0]
    p = WORK / "dp2_depth" / f"{stem}.npy"
    if not p.exists():
        return None
    a = np.load(p).astype(np.float32)
    a[~np.isfinite(a)] = 0.0
    a[a < 0.05] = 0.0
    a = a[::DS, ::DS] * WPM
    return np.ascontiguousarray(a, dtype=np.float32)

views = []
for name in names:
    d = depth_for(name)
    if d is None:
        continue
    views.append((name, d.shape[1], d.shape[0], d))
print(f"depths matched {len(views)} / {len(names)}")

with open(OUT, "wb") as fh:
    fh.write(b"DNSV")
    fh.write(struct.pack("<I", len(views)))
    for name, w, h, d in views:
        b = name.encode()
        fh.write(struct.pack("<I", len(b)))
        fh.write(b)
        fh.write(struct.pack("<II", w, h))
        fh.write(d.tobytes())
print(f"wrote {OUT}: {OUT.stat().st_size} bytes, {len(views)} views at {views[0][1]}x{views[0][2]}")
