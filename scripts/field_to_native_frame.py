#!/usr/bin/env python3
"""Carry an evolved field from the COLMAP evidence frame into the native frame.

Both solves observe the same capture, so their camera paths differ by a
similarity (measured on film-run: scale 1.24, 20-view centre RMS 0.23 m). That
map is lawful — it is a change of coordinates, not a new estimate — so the
engine's tuned evolved field (field_state.npz) can be moved into the native
evidence frame and used with the native bundle's own scene frame.

usage: field_to_native_frame.py <work> <colmap_evidence.json> <native_evidence.json> <out_work>
Writes <out_work>/field_state.npz (P in the native frame, C unchanged) and
copies the native evidence to <out_work>/evidence.json for dp2_density_section.
"""
import json, shutil, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1]); COL = Path(sys.argv[2]); NAT = Path(sys.argv[3]); OUT = Path(sys.argv[4])
col = json.load(open(COL)); nat = json.load(open(NAT))
by_nat = {c["name"]: c for c in nat["cameras"]}
by_col = {c["name"]: c for c in col["cameras"]}
names = [n for n in by_col if n in by_nat]
X = np.array([np.array(by_nat[n]["center"], float) for n in names])
Y = np.array([np.array(by_col[n]["center"], float) for n in names])
Xc, Yc = X - X.mean(0), Y - Y.mean(0)
U, S, Vt = np.linalg.svd(Yc.T @ Xc)
R = U @ Vt
if np.linalg.det(R) < 0:
    Vt[-1] *= -1
    R = U @ Vt
scale = S.sum() / (Xc ** 2).sum()
shift = Y.mean(0) - scale * R @ X.mean(0)
pred = scale * (R @ X.T).T + shift
rms = float(np.sqrt(((pred - Y) ** 2).sum(1).mean()))
fz = np.load(WORK / "field_state.npz")
Pn = (R.T @ (fz["P"].astype(np.float64) - shift).T).T / scale
OUT.mkdir(parents=True, exist_ok=True)
np.savez(OUT / "field_state.npz", P=Pn, C=fz["C"])
shutil.copy(NAT, OUT / "evidence.json")
print(
    f"native<-colmap: {len(names)} views, scale {scale:.4f}, centre RMS {rms:.3f} m, "
    f"{len(Pn)} surfels -> {OUT}"
)
