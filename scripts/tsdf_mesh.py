#!/usr/bin/env python3
"""TSDF contact surface -> DMESH3 soup-equivalent (welded in mesh_decimate flow).

Fuses the bundle's measured depth fields into a truncated signed-distance
field on the bundle density grid by ray sampling around each measured
surface point (sign = which side of the surface the voxel is on — the
contact relation the occupancy splat discards), then marching tetrahedra
at sdf=0 with gradient-oriented winding. Vertex normals from the SDF
gradient; colours by the witness law (nearest agreeing view), field
fallback from the density rgb.

usage: tsdf_mesh.py <bundle.rheob> <out.bin> [--trunc-vox 3] [--stride-px 2] [--smooth 1] [--target 1350000]
Writes DMESH3 directly (welded). Decimation: pipe through mesh_decimate.py.
"""
import io, json, struct, subprocess, sys, time
from pathlib import Path
import numpy as np
from PIL import Image

BUNDLE, OUT = sys.argv[1], sys.argv[2]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
TRUNC_VOX = arg("--trunc-vox", 3.0)
STRIDE_PX = int(arg("--stride-px", 2, int))
SMOOTH = int(arg("--smooth", 1, int))

UNPACK = Path("/tmp/opencode/tsdf_unpack")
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
assert dense[:4] == b"DNSV"
n2 = struct.unpack_from("<I", dense, 4)[0]; off = 8
for _ in range(n2):
    nl = struct.unpack_from("<I", dense, off)[0]; off += 4
    name = dense[off:off + nl].decode(); off += nl
    dw, dh = struct.unpack_from("<2I", dense, off); off += 8
    depths[name] = np.frombuffer(dense, dtype="<f4", count=dw * dh, offset=off).reshape(dh, dw).astype(np.float64)
    off += dw * dh * 4
print(f"{len(views)} views, {len(depths)} depth fields, frame_scale {fscale:.4f}", flush=True)

draw = (SEC / "evidence__density.bin").read_bytes()
assert draw[:6] == b"DDENS2"
dims = struct.unpack_from("<3I", draw, 6)
lo = np.array(struct.unpack_from("<3f", draw, 18), dtype=np.float64)
vox = float(struct.unpack_from("<f", draw, 30)[0])
cells = np.frombuffer(draw, dtype="<f4", count=dims[0]*dims[1]*dims[2]*4, offset=38).reshape(-1, 4)
frgb = cells[:, :3].reshape(dims[2], dims[1], dims[0], 3).astype(np.float64)
NX, NY, NZ = int(dims[0]), int(dims[1]), int(dims[2])
print(f"grid {dims} vox {vox:.4f}", flush=True)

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

# --- TSDF fusion by ray sampling around measured surface points
sdf_sum = np.zeros((NZ, NY, NX), dtype=np.float64)
w_sum = np.zeros((NZ, NY, NX), dtype=np.float64)
trunc_m = TRUNC_VOX * vox / fscale          # metres
step_m = vox / fscale                       # metres per voxel step along ray
steps = int(np.ceil(trunc_m / step_m))
t0 = time.time()
for name, v in views.items():
    if name not in depths:
        continue
    dep = depths[name][::STRIDE_PX, ::STRIDE_PX]          # (dh, dw) metres
    dh, dw = dep.shape
    fwd, right, up, fpx = basis(v)
    # pixel centres in source-image coordinates
    us = (np.arange(dw) + 0.5) * (v["w"] / dw)
    vs = (np.arange(dh) + 0.5) * (v["h"] / dh)
    nx = (us - v["w"] / 2.0) / fpx
    ny = (v["h"] / 2.0 - vs) / fpx
    valid = (dep > 0.2) & (dep < 80.0)
    yy, xx = np.nonzero(valid)
    dvals = dep[valid]                                     # metres, axial
    # ray direction per sample (unnormalized axial basis)
    dirs = (fwd[None, :] + right[None, :] * nx[xx][:, None] + up[None, :] * ny[yy][:, None])
    for k in range(-steps, steps + 1):
        t_m = dvals + k * step_m                           # axial metres
        pts = v["pos"][None, :] + dirs * (t_m * fscale)[:, None]
        idx = np.floor((pts - lo[None, :]) / vox).astype(np.int64)
        sdf_s = (t_m - dvals) * fscale                     # world units, + = outside (toward viewer side is -? )
        # sign: point between camera and surface (t<d) is OUTSIDE solid -> positive.
        sdf_s = -sdf_s
        m = np.all((idx >= 0) & (idx < np.array([NX, NY, NZ])[None, :]), axis=1)
        if not m.any():
            continue
        ii = idx[m]
        lin = ii[:, 0] + NX * (ii[:, 1] + NY * ii[:, 2])
        np.add.at(sdf_sum.ravel(), lin, sdf_s[m])
        np.add.at(w_sum.ravel(), lin, 1.0)
print(f"fusion {time.time()-t0:.0f}s, sampled voxels {(w_sum>0).mean():.3f}", flush=True)
trunc_w = TRUNC_VOX * vox
sdf = np.where(w_sum > 0, sdf_sum / np.maximum(w_sum, 1e-9), trunc_w).astype(np.float64)
sdf = np.clip(sdf, -trunc_w, trunc_w)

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
    sdf = box_blur(sdf, 1)

ISO = 0.0
CORNERS = [(dx, dy, dz) for dz in (0, 1) for dy in (0, 1) for dx in (0, 1)]
TETS = [(0, 1, 3, 7), (0, 1, 5, 7), (0, 2, 3, 7), (0, 2, 6, 7), (0, 4, 5, 7), (0, 4, 6, 7)]

def corner_vals(vals):
    return [vals[dz:dz + NZ - 1, dy:dy + NY - 1, dx:dx + NX - 1] for dx, dy, dz in CORNERS]

sdf_c = corner_vals(sdf)
shape = sdf_c[0].shape
tri_pos, tri_col = [], []
rgb_c = corner_vals(frgb)
for tet in TETS:
    vs_ = [sdf_c[c] for c in tet]
    mask = np.zeros(shape, dtype=np.int32)
    for b, val in enumerate(vs_):
        mask |= (val > ISO).astype(np.int32) << b
    cs = [rgb_c[c] for c in tet]
    pts = {}
    for a in range(4):
        for b in range(a + 1, 4):
            va, vb = vs_[a], vs_[b]
            denom = vb - va
            t = np.where(np.abs(denom) > 1e-9, (ISO - va) / np.where(np.abs(denom) > 1e-9, denom, 1.0), 0.5)
            t = np.clip(t, 0.0, 1.0)
            pa = np.array(CORNERS[tet[a]], dtype=np.float64)
            pb = np.array(CORNERS[tet[b]], dtype=np.float64)
            p = pa[None, None, None, :] + (pb - pa)[None, None, None, :] * t[..., None]
            col = cs[a] + (cs[b] - cs[a]) * t[..., None]
            pts[(a, b)] = (p, col)
    def emit(case_mask, tris_idx):
        idx = np.argwhere(mask == case_mask)
        if len(idx) == 0:
            return
        sel = tuple(idx.T)
        for tri in tris_idx:
            P = np.stack([pts[tuple(sorted(e))][0][sel] for e in tri], axis=1)
            C = np.stack([pts[tuple(sorted(e))][1][sel] for e in tri], axis=1)
            org = lo[None, None, :] + np.stack([idx[:, 2], idx[:, 1], idx[:, 0]], axis=1)[:, None, :] * vox
            tri_pos.append((org + P * vox).astype(np.float32))
            tri_col.append(C.astype(np.float32))
    for b in range(4):
        others = [o for o in range(4) if o != b]
        emit(1 << b, [[(b, others[0]), (b, others[1]), (b, others[2])]])
    for b in range(4):
        others = [o for o in range(4) if o != b]
        emit(0b1111 ^ (1 << b), [[(b, others[0]), (b, others[1]), (b, others[2])]])
    for a in range(4):
        for b in range(a + 1, 4):
            c, d = [o for o in range(4) if o not in (a, b)]
            emit((1 << a) | (1 << b), [[(a, c), (a, d), (b, c)], [(a, d), (b, d), (b, c)]])

pos = np.concatenate(tri_pos, axis=0) if tri_pos else np.zeros((0, 3, 3), np.float32)
col = np.concatenate(tri_col, axis=0) if tri_col else np.zeros((0, 3, 3), np.float32)
print(f"raw tris {len(pos)}", flush=True)

# orient: outward = +grad(sdf) (sdf increases from inside to outside)
gz, gy, gx = np.gradient(sdf)
def trilinear(field, pts):
    idx = (pts - lo) / vox - 0.5
    sh = np.array(field.shape[:3])
    base = np.clip(np.floor(idx).astype(int), 0, sh - 2)
    frac = np.clip(idx - base, 0.0, 1.0)
    bx, by, bz = base[:, 0], base[:, 1], base[:, 2]
    fx, fy, fz = frac[:, 0], frac[:, 1], frac[:, 2]
    def at(dx, dy, dz):
        return field[bz + dz, by + dy, bx + dx]
    return (((at(0,0,0)*(1-fx)+at(1,0,0)*fx)*(1-fy) + (at(0,1,0)*(1-fx)+at(1,1,0)*fx)*fy)*(1-fz)
            + ((at(0,0,1)*(1-fx)+at(1,0,1)*fx)*(1-fy) + (at(0,1,1)*(1-fx)+at(1,1,1)*fx)*fy)*fz)
soup = pos.reshape(-1, 3).astype(np.float64)
tri_rgb = col.mean(axis=1)

# orient soup tris by sdf gradient at centroid (batch in chunks)
cent = pos.mean(axis=1).astype(np.float64)
flip = np.zeros(len(pos), dtype=bool)
for s in range(0, len(pos), 200_000):
    e = min(len(pos), s + 200_000)
    g = np.stack([trilinear(gx, cent[s:e]), trilinear(gy, cent[s:e]), trilinear(gz, cent[s:e])], axis=1)
    n = np.cross(pos[s:e, 1] - pos[s:e, 0], pos[s:e, 2] - pos[s:e, 0])
    flip[s:e] = np.einsum("ij,ij->i", n, g) < 0
pos[flip] = pos[flip][:, [0, 2, 1]]
print(f"flipped {flip.mean():.2f}", flush=True)
soup = pos.reshape(-1, 3).astype(np.float64)

# weld
keys = np.round(soup * 8192.0).astype(np.int64)
uniq, inverse = np.unique(keys, axis=0, return_inverse=True)
verts = np.zeros((len(uniq), 3)); np.add.at(verts, inverse, soup)
counts = np.bincount(inverse, minlength=len(uniq)).astype(np.float64)
verts /= counts[:, None]
indices = inverse.reshape(-1, 3)
print(f"welded {len(verts)} verts", flush=True)

# normals from sdf gradient (+grad = outward)
gn = np.stack([trilinear(gx, verts), trilinear(gy, verts), trilinear(gz, verts)], axis=1)
nn = np.linalg.norm(gn, axis=1, keepdims=True)
vnormal = np.where(nn > 1e-9, gn / np.maximum(nn, 1e-9), np.array([0.0, 1.0, 0.0]))
# fallback colour: incident tri mean, then field rgb trilinear
vcol = np.zeros((len(verts), 3))
np.add.at(vcol, indices.ravel(), np.repeat(tri_rgb, 3, axis=0))
vcol /= np.bincount(indices.ravel(), minlength=len(verts)).clip(1)[:, None]
fcol = np.stack([trilinear(frgb[..., c], verts) for c in range(3)], axis=1)
vcol = np.where(np.isfinite(fcol), fcol, vcol)

# witness bake at vertices
best_d = np.full(len(verts), 1e18)
hit = np.zeros(len(verts), dtype=bool)
for name, v in views.items():
    if name not in depths:
        continue
    fwd, right, up, fpx = basis(v)
    off3 = verts - v["pos"][None, :]
    zc = off3 @ fwd
    dist = np.linalg.norm(off3, axis=1)
    ok = zc > 0.05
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

rec = np.concatenate([verts, vcol, vnormal], axis=1).astype("<f4")
with open(OUT, "wb") as f:
    f.write(b"DMESH3")
    f.write(struct.pack("<2I", len(rec), len(indices)))
    f.write(rec.tobytes())
    f.write(indices.astype("<u4").tobytes())
print(f"wrote {OUT}: {len(rec)} verts {len(indices)} tris, {Path(OUT).stat().st_size/1e6:.1f} MB")
