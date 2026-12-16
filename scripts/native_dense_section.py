#!/usr/bin/env python3
"""Build `evidence/dense` for a bundle from the work dir's measured depth.

The field-surface appearance law accepts a view only where that view has a
measured depth field (it is the visibility witness). A bundle without
`evidence/dense` therefore renders voxel colour only -- measured on the native
film-run world: 54 MAE with appearance and no dense, 15.8 with dense.

usage: native_dense_section.py <work> <bundle.rheob> <out.bin> [--stride 4]
Reads <work>/dp2_depth/<stem>.npy for the names in the bundle's appearance
section and writes a DNSV section (name, w, h, f32 depth, row-major).
"""
import struct, subprocess, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2]); OUT = Path(sys.argv[3])
STRIDE = int(sys.argv[sys.argv.index("--stride") + 1]) if "--stride" in sys.argv else 4
UNPACK = Path("/tmp/opencode/native_dense_unpack")

subprocess.run([str(Path(__file__).resolve().parent.parent / "target/fast/dzog-tool"),
                "bundle", "unpack", str(BUNDLE), str(UNPACK)], check=True,
               capture_output=True)
raw = (UNPACK / "sections" / "evidence__appearance.bin").read_bytes()
count = struct.unpack_from("<I", raw, 4)[0]
off = 8
names = []
for _ in range(count):
    name_len = struct.unpack_from("<I", raw, off + 28)[0]
    names.append(raw[off + 32:off + 32 + name_len].decode())
    _, _, length = struct.unpack_from("<3I", raw, off + 32 + name_len)
    off += 32 + name_len + 12 + length

buf = bytearray(b"DNSV" + struct.pack("<I", len(names)))
wrote = 0
for name in names:
    path = WORK / "dp2_depth" / (name.rsplit(".", 1)[0] + ".npy")
    if not path.exists():
        continue
    depth = np.load(path).astype(np.float32)[::STRIDE, ::STRIDE]
    depth[~np.isfinite(depth)] = 0.0
    encoded = name.encode()
    buf += struct.pack("<I", len(encoded)) + encoded
    buf += struct.pack("<2I", depth.shape[1], depth.shape[0])
    buf += depth.astype("<f4").tobytes()
    wrote += 1
OUT.write_bytes(bytes(buf))
print(f"wrote {OUT}: {wrote}/{len(names)} views, {OUT.stat().st_size / 1e6:.1f} MB")
