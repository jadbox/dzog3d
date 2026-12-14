#!/usr/bin/env python3
"""Evolved surfel field -> world-space density grid section (DDENS1).

One support, no meshing: surfels splat (separable [0.25,0.5,0.25] kernel)
into a voxel grid in bundle-world coordinates; cells carry linearized
mean color + accumulated density. Consumed by the perspective density
march in dzog-play (RHEO_DENSITY_FILE or bundle `evidence/density`).

usage: dp2_density_section.py <workdir> <bundle.rheob> [--voxel 0.3] [--scale M]
"""
import json, struct, sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import rheo_measure as M

WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2])
VOX_M = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.3  # meters; converted below
ev = json.load(open(WORK / "evidence.json"))
SCALE = float(sys.argv[sys.argv.index("--scale") + 1]) if "--scale" in sys.argv else float(ev["gauge"]["scale_m_per_unit"])
if "--from-fused" in sys.argv:
    _fz = np.load(WORK / "fused_field.npz")
    ez = {"P": _fz["P"], "C": _fz["COL"]}
    src = WORK / "fused_field.npz"
else:
    src = WORK / "field_state.npz" if (WORK / "field_state.npz").exists() else WORK / "field_evolved.npz"
    ez = np.load(src)
P = ez["P"].astype(np.float64); C = ez["C"].astype(np.float64) / 255.0
scene = M.bundle_scene(BUNDLE, Path("/tmp/opencode/density_unpack"))
frame = M.Frame.of(scene)
eu = P / SCALE
world = frame.scale * ((frame.rotation @ eu.T).T - frame.origin)
VOX = VOX_M * frame.scale / SCALE  # world units per meter
lin = np.power(np.clip(C, 0.0, 1.0), 2.2)
_pct = float(__import__('os').environ.get("DENSITY_PCT", "2.0"))
lo = np.percentile(world, _pct, axis=0) - 0.4
hi = np.percentile(world, 100.0 - _pct, axis=0) + 0.4
# Optional asymmetric box extension (world units, comma triples),
# quantized to whole voxels so existing cell alignment is preserved:
# widening the percentile globally imports tail strays that pollute
# marches elsewhere (Q2 measured, ledger 9.40); extending one face
# toward unobserved-by-bounds geometry does not.
def _ext(name):
    raw = __import__('os').environ.get(name, "")
    if not raw:
        return np.zeros(3)
    v = np.array([float(t) for t in raw.split(",")], float)
    assert v.shape == (3,), name
    return np.ceil(np.maximum(v, 0.0) / VOX) * VOX
lo = lo - _ext("DENSITY_LO_EXT")
hi = hi + _ext("DENSITY_HI_EXT")
dims = np.maximum(1, np.ceil((hi - lo) / VOX).astype(int))
print(f"grid dims {dims} voxel {VOX} lo {lo.round(1)} surfels {len(P)}")
n = int(dims[0] * dims[1] * dims[2])
dens = np.zeros(n, np.float32)
colsum = np.zeros((n, 3), np.float32)
base = np.floor((world - lo) / VOX).astype(int)
kern = [(0, 0.25), (1, 0.5), (2, 0.25)]  # offsets -1,0,+1 by axis index below
offsets = []
for dx, wx in ((-1, 0.25), (0, 0.5), (1, 0.25)):
    for dy, wy in ((-1, 0.25), (0, 0.5), (1, 0.25)):
        for dz, wz in ((-1, 0.25), (0, 0.5), (1, 0.25)):
            offsets.append((dx, dy, dz, wx * wy * wz * 8.0))  # *8: kernel sums to 1 -> scale so surface cells ~O(1..3)
ANISO = float(sys.argv[sys.argv.index("--aniso") + 1]) if "--aniso" in sys.argv else 0.0
Nw = None
if ANISO > 0.0:
    # Surfel normals in world space (field N if present, else NN
    # transfer from fused_field). Tangent-plane deposits: weight
    # falls off across the plane normal, not isotropically.
    if "N" in ez:
        Nev = ez["N"].astype(np.float64)
    else:
        from scipy.spatial import cKDTree
        fz = np.load(WORK / "fused_field.npz")
        _, nn = cKDTree(fz["P"]).query(P, workers=4)
        Nev = fz["N"][nn].astype(np.float64)
    Nev /= np.maximum(np.linalg.norm(Nev, axis=1, keepdims=True), 1e-12)
    Nw = (frame.rotation @ Nev.T).T
    print(f"anisotropic deposit K={ANISO} (tangent-plane splat)")
for dx, dy, dz, w in offsets:
    idx = base + np.array([dx, dy, dz])
    m = np.all((idx >= 0) & (idx < dims), axis=1)
    if not m.any():
        continue
    ii = idx[m]
    flat = ii[:, 0] * dims[1] * dims[2] + ii[:, 1] * dims[2] + ii[:, 2]  # x-major? keep consistent with shader below
    # shader index: c.x + dims.x*(c.y + dims.y*c.z)  (x-fastest)
    flat = ii[:, 0] + dims[0] * (ii[:, 1] + dims[1] * ii[:, 2])
    if Nw is not None:
        dn = Nw[m] @ np.array([dx, dy, dz], float)
        wgt = (w * np.exp(-ANISO * dn * dn)).astype(np.float32)
    else:
        wgt = np.full(int(m.sum()), w, np.float32)
    np.add.at(dens, flat, wgt)
    np.add.at(colsum, flat, lin[m].astype(np.float32) * np.asarray(wgt)[:, None])
SMOOTH = float(sys.argv[sys.argv.index("--smooth") + 1]) if "--smooth" in sys.argv else 0.0
if SMOOTH > 0.0:
    # Normalized-convolution smoothing of density+color (sharper occ
    # crossings, less speckle; color stays a local mean).
    from scipy.ndimage import gaussian_filter
    shp = (dims[2], dims[1], dims[0])
    dens = gaussian_filter(dens.reshape(shp), SMOOTH).ravel()
    colsum = gaussian_filter(colsum.reshape((*shp, 3)), (SMOOTH, SMOOTH, SMOOTH, 0)).reshape(n, 3)
    print(f"smoothed dens/colsum sigma {SMOOTH}")
if "--color-narrow" in sys.argv:
    # Color from center-cell deposits only (no cross-cell averaging):
    # sharper texture, density keeps the wide kernel.
    cdens = np.zeros(n, np.float32)
    ccol = np.zeros((n, 3), np.float32)
    m = np.all((base >= 0) & (base < dims), axis=1)
    ii = base[m]
    flat = ii[:, 0] + dims[0] * (ii[:, 1] + dims[1] * ii[:, 2])
    np.add.at(cdens, flat, 1.0)
    np.add.at(ccol, flat, lin[m].astype(np.float32))
    print(f"color-narrow: {int((cdens>0).sum())} cells with center color")
else:
    cdens, ccol = dens, colsum
cells = np.zeros((n, 4), np.float32)
nz = dens > 1e-6
cells[nz, :3] = colsum[nz] / dens[nz, None]
cm = cdens > 0
cells[cm, :3] = ccol[cm] / cdens[cm, None]
# Coverage density (sampling- and voxel-invariant): occ saturates
# with surfel count per cell, mu = occ / voxel is an occlusion
# coefficient per world length. Surface crossing optical depth
# ~ occ x gain x thickness_in_voxels — independent of voxel size
# and of how densely the field was sampled.
# Saturation count scales with voxel area (surface cells): reference
# 6.0 at the film-run 0.07 m grid (0.119 world units).
_cref = 6.0 * (VOX / 0.119) ** 2
occ = 1.0 - np.exp(-dens / _cref)
cells[:, 3] = (occ / VOX).astype(np.float32)
ERODE = float(sys.argv[sys.argv.index("--erode-path") + 1]) if "--erode-path" in sys.argv else 0.0
if ERODE > 0.0:
    # Zero cells near fit-camera centers (world): surfels within
    # arm's reach of the path fill the frame with murk (river banks).
    from scipy.spatial import cKDTree
    centers = np.array([c["center"] for c in ev["cameras"] if c["split"] == "fit"], float)
    cw = frame.scale * ((frame.rotation @ centers.T).T - frame.origin)
    # cell centers in world, x-fastest flat order (matches shader idx)
    flat_idx = np.arange(n)
    cx = flat_idx % dims[0]
    cy = (flat_idx // dims[0]) % dims[1]
    cz = flat_idx // (dims[0] * dims[1])
    cen = np.stack([lo[0] + (cx + 0.5) * VOX, lo[1] + (cy + 0.5) * VOX, lo[2] + (cz + 0.5) * VOX], axis=1)
    dmin, _ = cKDTree(cw).query(cen, workers=4)
    kill = dmin < ERODE
    cells[kill] = 0.0
    print(f"path erosion {ERODE} world units: zeroed {int(kill.sum())} cells")
GAIN_DEFAULT = float(sys.argv[sys.argv.index("--gain") + 1]) if "--gain" in sys.argv else 1.2
out = WORK / "density_section.bin"
with open(out, "wb") as fh:
    fh.write(b"DDENS2")
    fh.write(struct.pack("<3I", *dims.tolist()))
    fh.write(lo.astype("<f4").tobytes())
    fh.write(struct.pack("<f", VOX))
    fh.write(struct.pack("<f", GAIN_DEFAULT))
    cells.tofile(fh)
print(f"wrote {out}: {n} cells, occupied {(dens>0.02).mean():.3f}, dens p50/max {np.percentile(dens[nz],50):.2f}/{dens.max():.1f}")
