#!/usr/bin/env python3
"""FSTATE2 solver output -> field_state.npz {P, C} for the density builder."""
import struct, sys
from pathlib import Path
import numpy as np

src = Path(sys.argv[1]); out = Path(sys.argv[2])
raw = open(src, "rb").read(11)
assert raw[:7] == b"FSTATE2", raw[:7]
n = struct.unpack("<I", raw[7:11])[0]
a = np.memmap(src, dtype="<f4", mode="r", offset=11, shape=(4 * n, 3))
np.savez(out, P=np.array(a[:n]), C=np.array(a[n:2 * n]))
print(f"{src} -> {out}: {n} surfels")
