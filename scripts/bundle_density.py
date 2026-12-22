#!/usr/bin/env python3
"""Bundle-native density: build DDENS2 from the bundle's own OBSV poses and
DNSV depth fields, with the grid padded to contain the observer envelope.

Why: the native density was built from the depth-point bounds only, so the
grid started at x=0.414 while the first camera sits at x=0. Everything in
front of the camera (bench, near pillar, bush) had no voxels: the world was
clipped at its own near field, and the fused surface stopped at a boundary
plane that rendered as background (measured: observed-pose MAE 33, NCC
0.58, with the right third of the frame empty).

The observer must stand inside the field's box; the box is the observed
points *union* the camera envelope *union* a margin.

usage: bundle_density.py <bundle.rheob> <out.bin> [--margin 0.6] [--stride 4] [--voxel-m 0.119]
"""
import io, json, struct, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

BUNDLE, OUT = sys.argv[1], sys.argv[2]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
MARGIN = arg("--margin", 0.6)
STRIDE = int(arg("--stride", 4, int))
VOX_M = arg("--voxel-m", 0.119)
GAIN = arg("--gain", -0.35)

UNPACK = Path("/tmp/opencode/bundle_density_unpack")
subprocess.run(["./target/fast/dzog-tool", "bundle", "unpack", BUNDLE, str(UNPACK)],
               check=True, capture_output=True)
SEC = UNPACK / "sections"
scene = json.loads((SEC / "scene.bin").read_bytes())
fscale = float(scene["frame_scale"])

app = (SEC / "evidence__appearance.bin").read_bytes()
dense = (SEC / "evidence__dense.bin").read_bytes()
views = {}
n = struct.unpack_from("<I", app, 4)[0]; off = 8
for _ in range(n):
    vpos = np.array(struct.unpack_from("<3f", app, off), dtype=np.float64)
    yaw, pitch, fov, roll = struct.unpack_from("<4f", app, off + 12)
    nl = struct.unpack_from("<I", app, off + 28)[0]
    name = app[off + 32:off + 32 + nl].decode(); off += 32 + nl
    w, h, ln = struct.unpack_from("<3I", app, off); off += 12
    png = app[off:off + ln]; off += ln
    views[name] = dict(pos=vpos, yaw=yaw, pitch=pitch, fov=fov, roll=roll, w=w, h=h,
                       img=np.asarray(Image.open(io.BytesIO(png)).convert("RGB"), dtype=np.float64))
depths = {}
n2 = struct.unpack_from("<I", dense, 4)[0]; off = 8
for _ in range(n2):
    nl = struct.unpack_from("<I", dense, off)[0]; off += 4
    name = dense[off:off + nl].decode(); off += nl
    dw, dh = struct.unpack_from("<2I", dense, off); off += 8
    depths[name] = np.frombuffer(dense, dtype="<f4", count=dw * dh, offset=off).reshape(dh, dw).astype(np.float64)
    off += dw * dh * 4

def basis(v):
    yaw, pitch, roll = v["yaw"], v["pitch"], v["roll"]
    fwd = np.array([np.sin(yaw) * np.cos(pitch), np.sin(pitch), np.cos(yaw) * np.cos(pitch)])
    right = np.array([np.cos(yaw), 0.0, -np.sin(yaw)])
    up = np.cross(fwd, right)
    if abs(roll) > 1e-6:
        r2 = right * np.cos(roll) + up * np.sin(roll)
        up = -right * np.sin(roll) + up * np.cos(roll)
        right = r2
    fpx = (v["h"] / 2.0) / np.tan(0.5 * np.radians(v["fov"]))
    return fwd, right, up, fpx

P, C = [], []
for name, v in views.items():
    if name not in depths:
        continue
    dep = depths[name][::STRIDE, ::STRIDE]
    dh, dw = dep.shape
    fwd, right, up, fpx = basis(v)
    us = (np.arange(dw) + 0.5) * (v["w"] / dw)
    vs = (np.arange(dh) + 0.5) * (v["h"] / dh)
    nx = (us - v["w"] / 2.0) / fpx
    ny = (v["h"] / 2.0 - vs) / fpx
    valid = (dep > 0.2) & (dep < 80.0)
    yy, xx = np.nonzero(valid)
    dvals = dep[valid]
    dirs = fwd[None, :] + right[None, :] * nx[xx][:, None] + up[None, :] * ny[yy][:, None]
    pts = v["pos"][None, :] + dirs * (dvals * fscale)[:, None]
    P.append(pts)
    img = v["img"]
    xi = np.clip((us[xx]).astype(int), 0, v["w"] - 1)
    yi = np.clip((vs[yy]).astype(int), 0, v["h"] - 1)
    C.append(img[yi, xi] / 255.0)
P = np.concatenate(P); C = np.concatenate(C)
cams = np.array([v["pos"] for v in views.values()])
# Depth fields carry outliers (sky/failure pixels) that would blow the grid
# to hundreds of millions of cells. Keep contacts within 12 world units of
# some observer, then take robust percentiles — the same discipline the
# original builder used, now with the camera envelope unioned in.
near = np.full(len(P), np.inf)
for c in cams:
    d = np.linalg.norm(P - c[None, :], axis=1)
    near = np.minimum(near, d)
keep = near < 12.0
P, C = P[keep], C[keep]
print(f"kept {keep.sum()}/{len(keep)} contacts within 12u of an observer", flush=True)
plo = np.percentile(P, 1.0, axis=0)
phi = np.percentile(P, 99.0, axis=0)
print(f"surfels {len(P)} from {len(depths)} views; robust points {plo.round(2)}..{phi.round(2)}", flush=True)
print(f"camera envelope {cams.min(0).round(2)}..{cams.max(0).round(2)}", flush=True)

lo = np.minimum(plo, cams.min(0)) - MARGIN
hi = np.maximum(phi, cams.max(0)) + MARGIN
VOX = VOX_M * fscale
dims = np.maximum(1, np.ceil((hi - lo) / VOX).astype(int))
print(f"grid dims {dims} ({dims.prod()/1e6:.1f} Mcells) vox {VOX:.4f}", flush=True)
ncell = int(dims.prod())
dens = np.zeros(ncell, np.float32); colsum = np.zeros((ncell, 3), np.float32)
base = np.floor((P - lo) / VOX).astype(int)
lin = np.power(np.clip(C, 0.0, 1.0), 2.2)
offsets = []
for dx, wx in ((0, 0.25), (1, 0.5), (2, 0.25)):
    for dy, wy in ((0, 0.25), (1, 0.5), (2, 0.25)):
        for dz, wz in ((0, 0.25), (1, 0.5), (2, 0.25)):
            offsets.append((dx - 1, dy - 1, dz - 1, wx * wy * wz))
for dx, dy, dz, w in offsets:
    ii = base + (dx, dy, dz)
    m = np.all((ii >= 0) & (ii < dims), axis=1)
    if not m.any():
        continue
    ii = ii[m]
    flat = ii[:, 0] + dims[0] * (ii[:, 1] + dims[1] * ii[:, 2])
    np.add.at(dens, flat, w)
    np.add.at(colsum, flat, lin[m].astype(np.float32) * w)
cells = np.zeros((ncell, 4), np.float32)
nz = dens > 1e-6
cells[nz, :3] = colsum[nz] / dens[nz, None]
cref = 6.0 * (VOX / (0.119 * fscale)) ** 2
occ = 1.0 - np.exp(-dens / cref)
cells[:, 3] = (occ / VOX).astype(np.float32)
with open(OUT, "wb") as fh:
    fh.write(b"DDENS2")
    fh.write(struct.pack("<3I", *dims.tolist()))
    fh.write(lo.astype("<f4").tobytes())
    fh.write(struct.pack("<f", VOX))
    fh.write(struct.pack("<f", GAIN))
    cells.tofile(fh)
print(f"wrote {OUT}: {ncell} cells, occupied {(dens>0.02).mean():.3f}", flush=True)
