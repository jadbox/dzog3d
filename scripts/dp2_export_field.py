#!/usr/bin/env python3
"""Export field state + bundle frame for the Rust PGA solver (dzog-solve).

field_in.bin: magic FSTATE1, u32 n, then P (f32 n*3, meters), C (f32 n*3,
0..255), N (f32 n*3 unit normals NN-transferred from fused_field).
frame.json: {rotation 3x3, scale, origin} from the base bundle's recorded
frame (world = scale * (R @ evidence_units - origin)).

usage: dp2_export_field.py <workdir> <base_bundle.rheob> [--from-state]
"""
import json, struct, sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import rheo_measure as M

WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2])
if "--from-fused" in sys.argv:
    _fz0 = np.load(WORK / "fused_field.npz")
    class _E(dict):  # minimal view with P/C keys like npz loads
        pass
    ez = {"P": _fz0["P"], "C": _fz0["COL"]}
    src = WORK / "fused_field.npz"
else:
    src = WORK / "field_state.npz" if ("--from-state" in sys.argv and (WORK / "field_state.npz").exists()) else WORK / "field_evolved.npz"
    ez = np.load(src)
fz = np.load(WORK / "fused_field.npz")
from scipy.spatial import cKDTree
if "N" in fz:
    _, nn = cKDTree(fz["P"]).query(ez["P"], workers=4)
    N = fz["N"][nn].astype(np.float64)
else:
    # PCA normals from kNN neighborhoods (chunked batched eigh).
    print("fused_field has no N: estimating PCA normals")
    Psrc = fz["P"].astype(np.float64)
    _, nidx = cKDTree(Psrc).query(ez["P"], k=12, workers=4)
    N = np.zeros((len(ez["P"]), 3))
    for s in range(0, len(N), 20000):
        nb = Psrc[nidx[s:s+20000]]                       # (b,12,3)
        cen = nb.mean(axis=1, keepdims=True)
        X = nb - cen
        cov = np.einsum("bki,bkj->bij", X, X)
        _, vecs = np.linalg.eigh(cov)
        N[s:s+20000] = vecs[:, :, 0]
    print("PCA normals done")
N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
P, C = ez["P"].astype(np.float32), ez["C"].astype(np.float32)
out = WORK / "field_in.bin"
with open(out, "wb") as fh:
    fh.write(b"FSTATE2"); fh.write(struct.pack("<I", len(P)))
    P.tofile(fh); C.tofile(fh); N.astype(np.float32).tofile(fh)
    np.zeros((len(P), 3), np.float32).tofile(fh)  # spec lobe init 0
scene = M.bundle_scene(BUNDLE, Path("/tmp/opencode/export_frame_unpack"))
fr = M.Frame.of(scene)
json.dump({"rotation": fr.rotation.tolist(), "scale": fr.scale, "origin": fr.origin.tolist()},
          open(WORK / "frame.json", "w"))
print(f"exported {src.name}: {len(P)} surfels -> {out}, frame scale {fr.scale}")
