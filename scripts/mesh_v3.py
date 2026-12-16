#!/usr/bin/env python3
"""DMESH1 (soup) -> DMESH3 (shared verts, per-vertex rgb + normal).

Welds duplicated vertices by quantized position, takes normals from the
density field gradient (-grad occ, trilinear at the vertex), and bakes
per-vertex witness colour (nearest view whose measured depth agrees;
field rgb fallback). Shared verts + smooth corner normals kill the
flat-facet shimmer measured on DMESH1 (median 7.9 MAE per 4 cm step).

usage: mesh_v3.py <dmesh1.bin> <bundle.rheob> <out.bin> [--smooth 2]
DMESH3: magic, u32 vcount, u32 tcount, verts (pos3 rgb3 nrm3 f32),
tris (3 u32 indices).
"""
import io, json, struct, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

SRC, BUNDLE, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
SMOOTH = arg("--smooth", 2, int)
CLUSTER = arg("--cluster", 0.0)

UNPACK = Path("/tmp/opencode/mesh_v3_unpack")
subprocess.run(["./target/fast/dzog-tool", "bundle", "unpack", BUNDLE, str(UNPACK)],
               check=True, capture_output=True)
SEC = UNPACK / "sections"

# --- soup -> welded verts + indices
raw = Path(SRC).read_bytes()
assert raw[:6] == b"DMESH1", raw[:6]
cnt = struct.unpack_from("<I", raw, 6)[0]
tris12 = np.frombuffer(raw, dtype="<f4", offset=10).reshape(cnt, 12)
soup = tris12[:, :9].reshape(-1, 3).astype(np.float64)
tri_rgb = tris12[:, 9:12].astype(np.float64)
print(f"soup tris {cnt} verts {len(soup)}", flush=True)
keys = np.round(soup * 8192.0).astype(np.int64)
uniq, inverse = np.unique(keys, axis=0, return_inverse=True)
verts = np.zeros((len(uniq), 3), dtype=np.float64)
np.add.at(verts, inverse, soup)
counts = np.bincount(inverse, minlength=len(uniq)).astype(np.float64)
verts /= counts[:, None]
indices = inverse.reshape(cnt, 3)
print(f"welded {len(verts)} verts", flush=True)

# fallback vertex colour: mean incident tri colour
vcol = np.zeros((len(verts), 3))
np.add.at(vcol, indices.ravel(), np.repeat(tri_rgb, 3, axis=0))
vcol /= counts[:, None]

# --- density field: gradient normals + field rgb fallback (trilinear)
draw = (SEC / "evidence__density.bin").read_bytes()
assert draw[:6] == b"DDENS2"
dims = struct.unpack_from("<3I", draw, 6)
lo = np.array(struct.unpack_from("<3f", draw, 18), dtype=np.float64)
vox = struct.unpack_from("<f", draw, 30)[0]
cells = np.frombuffer(draw, dtype="<f4", offset=38).reshape(-1, 4)
occ = cells[:, 3].reshape(dims[2], dims[1], dims[0]).astype(np.float64)
frgb = cells[:, :3].reshape(dims[2], dims[1], dims[0], 3).astype(np.float64)

def box_blur(a, r=1):
    out = a
    for ax in range(a.ndim):
        pad = [(r, r) if i == ax else (0, 0) for i in range(a.ndim)]
        p = np.pad(out, pad, mode="edge")
        c = np.cumsum(p, axis=ax)
        c = np.pad(c, [(1, 0) if i == ax else (0, 0) for i in range(a.ndim)])
        hi = [slice(None)] * a.ndim; lo_s = [slice(None)] * a.ndim
        hi[ax] = slice(2 * r + 1, None); lo_s[ax] = slice(None, -(2 * r + 1) or None)
        out = (c[tuple(hi)] - c[tuple(lo_s)]) / (2 * r + 1)
    return out

for _ in range(SMOOTH):
    occ = box_blur(occ, 1)
gz, gy, gx = np.gradient(occ)

def trilinear(field, pts):
    idx = (pts - lo) / vox - 0.5
    shape = np.array(field.shape[:3])
    base = np.clip(np.floor(idx).astype(int), 0, shape - 2)
    frac = np.clip(idx - base, 0.0, 1.0)
    bx, by, bz = base[:, 0], base[:, 1], base[:, 2]
    fx, fy, fz = frac[:, 0], frac[:, 1], frac[:, 2]
# note field axes are (z,y,x); pts are (x,y,z)
    def at(dx, dy, dz):
        return field[bz + dz, by + dy, bx + dx]
    out = (((at(0,0,0)*(1-fx)+at(1,0,0)*fx)*(1-fy) + (at(0,1,0)*(1-fx)+at(1,1,0)*fx)*fy)*(1-fz)
           + ((at(0,0,1)*(1-fx)+at(1,0,1)*fx)*(1-fy) + (at(0,1,1)*(1-fx)+at(1,1,1)*fx)*fy)*fz)
    return out

gn = np.stack([trilinear(gx, verts), trilinear(gy, verts), trilinear(gz, verts)], axis=1)
norm = np.linalg.norm(gn, axis=1, keepdims=True)
vnormal = np.where(norm > 1e-9, -gn / np.maximum(norm, 1e-9), np.array([0.0, 1.0, 0.0]))
field_col = np.stack([trilinear(frgb[..., c], verts) for c in range(3)], axis=1)
vcol = np.where(np.isfinite(field_col), field_col, vcol)
print("normals + field colours done", flush=True)

# --- witness bake at vertices
app = (SEC / "evidence__appearance.bin").read_bytes()
dense = (SEC / "evidence__dense.bin").read_bytes()
scene = json.loads((SEC / "scene.bin").read_bytes())
fscale = float(scene["frame_scale"])
views = {}
n = struct.unpack_from("<I", app, 4)[0]; off = 8
for _ in range(n):
    vpos = np.array(struct.unpack_from("<3f", app, off))
    yaw, pitch, fov, roll = struct.unpack_from("<4f", app, off + 12)
    nl = struct.unpack_from("<I", app, off + 28)[0]
    name = app[off + 32:off + 32 + nl].decode(); off += 32 + nl
    w, h, ln = struct.unpack_from("<3I", app, off); off += 12
    png = app[off:off + ln]; off += ln
    views[name] = dict(pos=vpos, yaw=yaw, pitch=pitch, fov=fov, roll=roll,
                       w=w, h=h, img=np.asarray(Image.open(io.BytesIO(png)).convert("RGB"), dtype=np.float64))
depths = {}
assert dense[:4] == b"DNSV"
n2 = struct.unpack_from("<I", dense, 4)[0]; off = 8
for _ in range(n2):
    nl = struct.unpack_from("<I", dense, off)[0]; off += 4
    name = dense[off:off + nl].decode(); off += nl
    dw, dh = struct.unpack_from("<2I", dense, off); off += 8
    depths[name] = np.frombuffer(dense, dtype="<f4", count=dw * dh, offset=off).reshape(dh, dw).astype(np.float64)
    off += dw * dh * 4

best_d = np.full(len(verts), 1e18)
hit = np.zeros(len(verts), dtype=bool)
for name, v in views.items():
    if name not in depths:
        continue
    yaw, pitch, roll = v["yaw"], v["pitch"], v["roll"]
    fwd = np.array([np.sin(yaw) * np.cos(pitch), np.sin(pitch), np.cos(yaw) * np.cos(pitch)])
    right = np.array([np.cos(yaw), 0.0, -np.sin(yaw)])
    up = np.cross(fwd, right)
    if abs(roll) > 1e-6:
        r2 = right * np.cos(roll) + up * np.sin(roll)
        up = -right * np.sin(roll) + up * np.cos(roll)
        right = r2
    off3 = verts - v["pos"][None, :]
    zc = off3 @ fwd
    dist = np.linalg.norm(off3, axis=1)
    ok = zc > 0.05
    fpx = (v["h"] / 2.0) / np.tan(0.5 * np.radians(v["fov"]))
    u = np.where(ok, v["w"] / 2.0 + fpx * (off3 @ right) / np.maximum(zc, 1e-9), -1)
    vv = np.where(ok, v["h"] / 2.0 - fpx * (off3 @ up) / np.maximum(zc, 1e-9), -1)
    dw_, dh_ = depths[name].shape[1], depths[name].shape[0]
    ui = np.clip((u * dw_ / v["w"]).astype(int), 0, dw_ - 1)
    vi = np.clip((vv * dh_ / v["h"]).astype(int), 0, dh_ - 1)
    dep = depths[name][vi, ui]
    agree = ok & (u >= 0) & (u < v["w"]) & (vv >= 0) & (vv < v["h"]) & (np.abs(dep - zc / fscale) < 0.4 + 0.45 * zc / fscale)
    take = agree & (dist < best_d)
    if take.any():
        xi = np.clip(u[take].astype(int), 0, v["w"] - 1)
        yi = np.clip(vv[take].astype(int), 0, v["h"] - 1)
        vcol[take] = v["img"][yi, xi] / 255.0
        best_d[take] = dist[take]
        hit[take] = True
print(f"witness bake: {hit.mean():.3f} verts vouched", flush=True)

if CLUSTER > 0:
    # Vertex clustering: quantize to a world grid, average members, drop
    # degenerate tris. Brings a stride-2 soup under the renderer's
    # 700k-tri observed cap with finer facets than resampling at stride 3.
    ckeys = np.floor(verts / CLUSTER).astype(np.int64)
    cuniq, cinv = np.unique(ckeys, axis=0, return_inverse=True)
    cverts = np.zeros((len(cuniq), 3)); np.add.at(cverts, cinv, verts)
    ccol = np.zeros((len(cuniq), 3)); np.add.at(ccol, cinv, vcol)
    cnrm = np.zeros((len(cuniq), 3)); np.add.at(cnrm, cinv, vnormal)
    ccnt = np.bincount(cinv, minlength=len(cuniq)).astype(np.float64)
    cverts /= ccnt[:, None]; ccol /= ccnt[:, None]
    nn = np.linalg.norm(cnrm, axis=1, keepdims=True)
    cnrm = np.where(nn > 1e-9, cnrm / np.maximum(nn, 1e-9), np.array([0.0, 1.0, 0.0]))
    cidx = cinv[indices]
    keep = (cidx[:, 0] != cidx[:, 1]) & (cidx[:, 1] != cidx[:, 2]) & (cidx[:, 0] != cidx[:, 2])
    verts, vcol, vnormal, indices = cverts, ccol, cnrm, cidx[keep]
    print(f"clustered cell {CLUSTER}: {len(verts)} verts, {len(indices)} tris kept", flush=True)

rec = np.concatenate([verts, vcol, vnormal], axis=1).astype("<f4")
with open(OUT, "wb") as f:
    f.write(b"DMESH3")
    f.write(struct.pack("<2I", len(rec), len(indices)))
    f.write(rec.tobytes())
    f.write(indices.astype("<u4").tobytes())
print(f"wrote {OUT}: {len(rec)} verts {len(indices)} tris, {Path(OUT).stat().st_size / 1e6:.1f} MB")
