#!/usr/bin/env python3
"""Estimate the capture's field of view by cross-view depth consistency.

The pipeline assumed hfov 90 and the film-run capture is 96.2 (fx 861 at
1920); the render was zoomed and the midpoint gate failed (26.57 vs 3.63
once the focal was right). A focal is measurable, not a taste: under the
correct focal, one view's measured depth back-projects onto the same
surfaces the other views measured. Search the focal and keep the one the
depth fields agree on.

usage: focal_consistency.py <bundle.rheob> [--lo 60] [--hi 110] [--step 2]
Reads the bundle's own OBSV poses and DNSV depth (one frame of truth).
"""
import json, struct, subprocess, sys
from pathlib import Path
import numpy as np

BUNDLE = sys.argv[1]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
LO, HI, STEP = arg("--lo", 60.0), arg("--hi", 110.0), arg("--step", 2.0)
PAIRS = int(arg("--pairs", 6, int))

UNPACK = Path("/tmp/opencode/focal_unpack")
import shutil
shutil.rmtree(UNPACK, ignore_errors=True)
subprocess.run(["./target/fast/dzog-tool", "bundle", "unpack", BUNDLE, str(UNPACK)],
               check=True, capture_output=True)
SEC = UNPACK / "sections"

app = (SEC / "evidence__appearance.bin").read_bytes()
n = struct.unpack_from("<I", app, 4)[0]; off = 8; views = []
for _ in range(n):
    pos = np.array(struct.unpack_from("<3f", app, off), dtype=np.float64)
    yaw, pitch, fov, roll = struct.unpack_from("<4f", app, off + 12)
    nl = struct.unpack_from("<I", app, off + 28)[0]; name = app[off + 32:off + 32 + nl].decode(); off += 32 + nl
    w, h, ln = struct.unpack_from("<3I", app, off); off += 12 + ln
    views.append({"name": name, "pos": pos, "yaw": yaw, "pitch": pitch, "roll": roll,
                  "w": w, "h": h, "fov": fov})

dense = (SEC / "evidence__dense.bin").read_bytes()
depths = {}
n2 = struct.unpack_from("<I", dense, 4)[0]; off = 8
for _ in range(n2):
    nl = struct.unpack_from("<I", dense, off)[0]; off += 4
    name = dense[off:off + nl].decode(); off += nl
    dw, dh = struct.unpack_from("<2I", dense, off); off += 8
    depths[name] = np.frombuffer(dense, dtype="<f4", count=dw * dh, offset=off).reshape(dh, dw).astype(np.float64)
    off += dw * dh * 4
have = [v for v in views if v["name"] in depths]
print(f"{len(have)}/{len(views)} views with depth; bundle fov {views[0]['fov']:.2f}", flush=True)

def basis(v):
    yaw, pitch, roll = v["yaw"], v["pitch"], v["roll"]
    fwd = np.array([np.sin(yaw) * np.cos(pitch), np.sin(pitch), np.cos(yaw) * np.cos(pitch)])
    right = np.array([np.cos(yaw), 0.0, -np.sin(yaw)])
    up = np.cross(fwd, right)
    if abs(roll) > 1e-6:
        r2 = right * np.cos(roll) + up * np.sin(roll)
        up = -right * np.sin(roll) + up * np.cos(roll)
        right = r2
    return fwd, right, up

# Sample pixels once per view (stride for speed).
STRIDE = 6
samples = []
for v in have:
    dep = depths[v["name"]]
    dh, dw = dep.shape
    fwd, right, up = basis(v)
    ys, xs = np.mgrid[0:dh:STRIDE, 0:dw:STRIDE]
    d = dep[ys, xs]
    ok = (d > 0.3) & (d < 60.0)
    samples.append((v, xs[ok].astype(np.float64), ys[ok].astype(np.float64), d[ok], fwd, right, up, dw, dh, dep))

def score(fov_deg):
    errs = []
    pairs = 0
    for i in range(len(samples)):
        for j in range(i + 1, min(i + 1 + 3, len(samples))):
            if pairs >= PAIRS:
                break
            va, xa, ya, da, fa, ra, ua, dwa, dha, _ = samples[i]
            vb, xb, yb, _db, fb, rb, ub, dwb, dhb, depb = samples[j]
            fpx = (va["h"] / 2.0) / np.tan(0.5 * np.radians(fov_deg))
            # pixel centres -> ray offsets (tan units)
            nx = ((xa + 0.5) * va["w"] / dwa - va["w"] / 2.0) / fpx
            ny = (va["h"] / 2.0 - (ya + 0.5) * va["h"] / dha) / fpx
            dirs = fa[None, :] + ra[None, :] * nx[:, None] + ub[None, :] * ny[:, None]
            world = va["pos"][None, :] + dirs * da[:, None]
            offb = world - vb["pos"][None, :]
            zb = offb @ fb
            good = zb > 0.2
            if not good.any():
                continue
            ubx = vb["w"] / 2.0 + fpx * (offb @ rb) / np.maximum(zb, 1e-9)
            vby = vb["h"] / 2.0 - fpx * (offb @ ub) / np.maximum(zb, 1e-9)
            inside = good & (ubx >= 0) & (ubx < vb["w"]) & (vby >= 0) & (vby < vb["h"])
            if not inside.any():
                continue
            ui = np.clip((ubx[inside] * dwb / vb["w"]).astype(int), 0, dwb - 1)
            vi = np.clip((vby[inside] * dhb / vb["h"]).astype(int), 0, dhb - 1)
            ref = depb[vi, ui]
            valid = ref > 0.3
            if not valid.any():
                continue
            rel = np.abs(ref[valid] - zb[inside][valid]) / np.maximum(zb[inside][valid], 1e-9)
            errs.append(rel)
            pairs += 1
    if not errs:
        return float("inf")
    return float(np.median(np.concatenate(errs)))

best = (float("inf"), 0.0)
for fov in np.arange(LO, HI + 1e-9, STEP):
    s = score(fov)
    print(f"  fov {fov:6.1f}  median rel depth error {s:.4f}", flush=True)
    if s < best[0]:
        best = (s, fov)
print(f"best fov {best[1]:.1f} (median rel error {best[0]:.4f}); bundle says {views[0]['fov']:.2f}")
