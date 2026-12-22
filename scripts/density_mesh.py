#!/usr/bin/env python3
"""Density field -> surface mesh: marching tetrahedra on the bundle's own
`evidence/density` occupancy, vertex colour interpolated from the field.

The density section is a splatted surfel field; rendered by warp it fits
observed views and melts off them. Its iso-surface is real geometry:
coherent from any angle by construction. This extracts that surface.

usage: density_mesh.py <bundle.rheob> <out.bin> [--iso 12] [--stride 2] [--smooth 1]
Writes DMESH1 (u32 count, per tri: p0 p1 p2 xyz + rgb).
"""
import struct, subprocess, sys
from pathlib import Path
import numpy as np

BUNDLE, OUT = sys.argv[1], sys.argv[2]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
ISO = arg("--iso", 12.0)
STRIDE = arg("--stride", 2, int)
SMOOTH = arg("--smooth", 1, int)
WITNESS = "--witness" in sys.argv

UNPACK = Path("/tmp/opencode/density_mesh_unpack")
subprocess.run(["./target/fast/dzog-tool", "bundle", "unpack", BUNDLE, str(UNPACK)],
               check=True, capture_output=True)
raw = (UNPACK / "sections" / "evidence__density.bin").read_bytes()
assert raw[:6] == b"DDENS2", raw[:6]
dims = struct.unpack_from("<3I", raw, 6)
lo = np.array(struct.unpack_from("<3f", raw, 18), dtype=np.float64)
vox = struct.unpack_from("<f", raw, 30)[0]
cells = np.frombuffer(raw, dtype="<f4", offset=38).reshape(-1, 4)
occ = cells[:, 3].reshape(dims[2], dims[1], dims[0]).astype(np.float64)  # z,y,x
rgb = cells[:, :3].reshape(dims[2], dims[1], dims[0], 3).astype(np.float64)
print(f"grid {dims} vox {vox:.4f} occ max {occ.max():.1f} filled {(occ > ISO).mean():.3f}")

def box_blur(a, r=1):
    # separable moving average, edge-padded (radius r cells)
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
    rgb = box_blur(rgb, 1) if rgb.ndim == 4 else rgb

if STRIDE > 1:
    occ = occ[::STRIDE, ::STRIDE, ::STRIDE]
    rgb = rgb[::STRIDE, ::STRIDE, ::STRIDE]
    vox *= STRIDE
nz, ny, nx = occ.shape
print(f"mesh grid {nx}x{ny}x{nz} vox {vox:.4f}")

# corners of cell (i,j,k) in (x,y,z): bit0=x, bit1=y, bit2=z
CORNERS = [(dx, dy, dz) for dz in (0, 1) for dy in (0, 1) for dx in (0, 1)]
# 6 tets around body diagonal 0-7
TETS = [(0, 1, 3, 7), (0, 1, 5, 7), (0, 2, 3, 7), (0, 2, 6, 7), (0, 4, 5, 7), (0, 4, 6, 7)]

def corner_vals(vals):
    # vals: (nz,ny,nx,...) -> list of 8 corner arrays over cells (nz-1,ny-1,nx-1)
    return [vals[dz:dz + nz - 1, dy:dy + ny - 1, dx:dx + nx - 1] for dx, dy, dz in CORNERS]

occ_c = corner_vals(occ)
shape = occ_c[0].shape
cell_origin = lo.copy()

tri_pos, tri_col = [], []
for tet in TETS:
    vs = [occ_c[c] for c in tet]
    mask = np.zeros(shape, dtype=np.int32)
    for b, v in enumerate(vs):
        mask |= (v > ISO).astype(np.int32) << b
    # edge crossing point cache per tet (positions/colors in cell-local uvw 0..1)
    def edge_point(ea, eb):
        va, vb = vs[ea], vs[eb]
        t = np.clip((ISO - va) / np.maximum(vb - va, 1e-9), 0.0, 1.0)
        # careful sign: where vb==va fraction 0 fine
        ca = [corner_vals(rgb)[tet[ea]] if False else None]
        return t
    col_c = corner_vals(rgb)
    cs = [col_c[c] for c in tet]
    pts = {}
    for a in range(4):
        for b in range(a + 1, 4):
            va, vb = vs[a], vs[b]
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
            P = np.stack([pts[tuple(sorted(e))][0][sel] for e in tri], axis=1)  # cell-local
            C = np.stack([pts[tuple(sorted(e))][1][sel] for e in tri], axis=1)
            org = cell_origin[None, None, :] + np.stack([idx[:, 2], idx[:, 1], idx[:, 0]], axis=1)[:, None, :] * vox
            tri_pos.append((org + P * vox).astype(np.float32))
            tri_col.append(C.astype(np.float32))
    # 1 inside (bit b): tri on edges from b to others
    for b in range(4):
        others = [o for o in range(4) if o != b]
        emit(1 << b, [tuple(sorted((b, o)) for o in others)[0:3] and
                      [(b, others[0]), (b, others[1]), (b, others[2])]])
    # 3 inside = 1 outside: tri on edges from outside vertex b
    for b in range(4):
        others = [o for o in range(4) if o != b]
        emit(0b1111 ^ (1 << b), [[(b, others[0]), (b, others[1]), (b, others[2])]])
    # 2 inside (bits a,b inside): quad on crossing edges a-c, a-d, b-c, b-d
    for a in range(4):
        for b in range(a + 1, 4):
            c, d = [o for o in range(4) if o not in (a, b)]
            emit((1 << a) | (1 << b), [[(a, c), (a, d), (b, c)], [(a, d), (b, d), (b, c)]])

pos = np.concatenate(tri_pos, axis=0) if tri_pos else np.zeros((0, 3, 3), np.float32)
col = np.concatenate(tri_col, axis=0) if tri_col else np.zeros((0, 3, 3), np.float32)
print(f"raw tris {len(pos)}")

# orient: normal must point toward decreasing occ (outward = down-gradient).
grad = np.gradient(occ)  # dz, dy, dx
cent = pos.mean(axis=1)
ci = np.clip(((cent - lo) / vox).astype(int), 0, np.array([nx - 1, ny - 1, nz - 1]) - 1)
g = np.stack([grad[2][ci[:, 2], ci[:, 1], ci[:, 0]],
              grad[1][ci[:, 2], ci[:, 1], ci[:, 0]],
              grad[0][ci[:, 2], ci[:, 1], ci[:, 0]]], axis=1)
n = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
flip = np.einsum("ij,ij->i", n, g) > 0
pos[flip] = pos[flip][:, [0, 2, 1]]
col[flip] = col[flip][:, [0, 2, 1]]
print(f"flipped {flip.mean():.2f}")

tri_rgb = col.mean(axis=1)  # DMESH1: one rgb per triangle

if WITNESS:
    # Bake appearance by the witness law: each triangle takes the colour of
    # the nearest view whose measured depth agrees with the surface point.
    # Sharp footage on coherent geometry; field rgb remains the fallback.
    import io, json as _json
    from PIL import Image as _Image
    app = (UNPACK / "sections" / "evidence__appearance.bin").read_bytes()
    dense = (UNPACK / "sections" / "evidence__dense.bin").read_bytes()
    scene = _json.loads((UNPACK / "sections" / "scene.bin").read_bytes())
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
                           w=w, h=h, img=np.asarray(_Image.open(io.BytesIO(png)).convert("RGB"), dtype=np.float64))
    depths = {}
    assert dense[:4] == b"DNSV"
    n2 = struct.unpack_from("<I", dense, 4)[0]; off = 8
    for _ in range(n2):
        nl = struct.unpack_from("<I", dense, off)[0]; off += 4
        name = dense[off:off + nl].decode(); off += nl
        dw, dh = struct.unpack_from("<2I", dense, off); off += 8
        depths[name] = np.frombuffer(dense, dtype="<f4", count=dw * dh, offset=off).reshape(dh, dw).astype(np.float64)
        off += dw * dh * 4
    cent = pos_tri = pos.mean(axis=1).astype(np.float64)
    best_d = np.full(len(cent), 1e18)
    baked = tri_rgb.astype(np.float64).copy()
    hit = np.zeros(len(cent), dtype=bool)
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
        off3 = cent - v["pos"][None, :]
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
            baked[take] = v["img"][yi, xi] / 255.0
            best_d[take] = dist[take]
            hit[take] = True
    print(f"witness bake: {hit.mean():.3f} tris vouched, {1 - hit.mean():.3f} field fallback")
    tri_rgb = baked
rec = np.concatenate([pos.reshape(len(pos), 9), tri_rgb], axis=1).astype("<f4")  # 12 f32/tri
with open(OUT, "wb") as f:
    f.write(b"DMESH1")
    f.write(struct.pack("<I", len(rec)))
    f.write(rec.tobytes())
print(f"wrote {OUT}: {len(rec)} tris, {Path(OUT).stat().st_size / 1e6:.1f} MB")
