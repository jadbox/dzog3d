#!/usr/bin/env python3
"""Native density section: the evidence's own depth fields, back-projected
through the evidence's own poses, splatted into the bundle's world grid.

The COLMAP-era field_state.npz lives in the COLMAP evidence frame; a native
bundle lives in the native evidence frame, so reusing it misaligns the field
(measured: field-only observed-pose MAE 71.5, a grey blob). This builds the
field from the same evidence the poses came from.

usage: native_density_section.py <work> <bundle.rheob> [--voxel 0.119] [--gain -0.35] [--stride 10]
Writes <work>/density_section.bin (DDENS2) and prints grid + occupancy.
"""
import json, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2])
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
VOX_M = arg("--voxel", 0.119)
GAIN = arg("--gain", -0.35)
STRIDE = arg("--stride", 10, int)
CAP = arg("--cap", 60.0)

ev = json.load(open(WORK / "evidence.json"))
scene = M.bundle_scene(BUNDLE, Path("/tmp/opencode/native_density_unpack"))
frame = M.Frame.of(scene)
intr = ev["intrinsics"]
fx, fy, cx, cy = intr["fx"], intr["fy"], intr["cx"], intr["cy"]

def qmat(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ])

points, colours = [], []
for cam in ev["cameras"]:
    name = cam["name"]
    stem = name.rsplit(".", 1)[0]
    depth_path = WORK / "dp2_depth" / f"{stem}.npy"
    if not depth_path.exists():
        continue
    depth = np.load(depth_path).astype(np.float32)
    frame_img = None
    for ext in (".jpg", ".png"):
        image_path = WORK / "frames" / f"{stem}{ext}"
        if image_path.exists():
            frame_img = np.asarray(Image.open(image_path).convert("RGB"))
            break
    R = qmat(cam["quaternion"]); c = np.array(cam["center"], float)
    h, w = depth.shape
    us = np.arange(STRIDE // 2, w, STRIDE)
    vs = np.arange(STRIDE // 2, h, STRIDE)
    uu, vv = np.meshgrid(us, vs)
    d = depth[vv, uu]
    ok = np.isfinite(d) & (d > 0.05) & (d < CAP)
    if not ok.any():
        continue
    uu, vv, d = uu[ok], vv[ok], d[ok]
    # Evidence camera frames are y-up; image rows increase downward.
    ray = np.stack([(uu + 0.5 - cx) / fx, -(vv + 0.5 - cy) / fy, np.ones_like(d)], axis=1)
    cam_pts = ray * d[:, None]
    world_ev = (R.T @ cam_pts.T).T + c          # evidence frame (world->camera rotor)
    points.append(world_ev)
    if frame_img is not None:
        fh, fw = frame_img.shape[:2]
        px = np.clip((uu / w * fw).astype(int), 0, fw - 1)
        py = np.clip((vv / h * fh).astype(int), 0, fh - 1)
        colours.append(frame_img[py, px].astype(np.float32) / 255.0)
    else:
        colours.append(np.full((len(d), 3), 0.5, np.float32))
    print(f"{stem}: {len(d)} surfels")
P = np.concatenate(points); C = np.concatenate(colours)
world = frame.scale * ((frame.rotation @ P.T).T - frame.origin)
# Local fine field: crop to a sphere around the observation path so a
# sub-2 cm voxel is affordable. Unobserved distance is not invented.
RADIUS = arg("--radius", 0.0)
if RADIUS > 0.0:
    centre = world.mean(0)
    keep = ((world - centre) ** 2).sum(1) <= RADIUS * RADIUS
    world = world[keep]
    C = C[keep]
    print(f"local field: {int(keep.sum())}/{len(keep)} surfels within {RADIUS} world units of the path centroid")
VOX = VOX_M * frame.scale
print(f"surfels {len(P)}, voxel {VOX:.4f}, world span {world.min(0).round(1)} .. {world.max(0).round(1)}")
lo = np.percentile(world, 2.0, axis=0) - 0.4
hi = np.percentile(world, 98.0, axis=0) + 0.4
# The observer must stand inside the field's box: a camera outside the grid
# marches nothing and the frame is empty (measured: flat grey at every pose).
cw = np.array([frame.scale * (frame.rotation @ np.array(c["center"], float) - frame.origin)
               for c in ev["cameras"]], float)
# A local fine field does not need a 4 m camera margin; that only dilutes
# the grid. Keep the observers inside with a voxel-scale margin instead.
CAM_MARGIN = 0.15 if RADIUS > 0.0 else 1.0
lo = np.minimum(lo, cw.min(0) - CAM_MARGIN)
hi = np.maximum(hi, cw.max(0) + CAM_MARGIN)
dims = np.maximum(1, np.ceil((hi - lo) / VOX).astype(int))
print(f"grid dims {dims} ({dims.prod()/1e6:.1f} Mcells)")
n = int(dims.prod())
dens = np.zeros(n, np.float32); colsum = np.zeros((n, 3), np.float32)
base = np.floor((world - lo) / VOX).astype(int)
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
cells = np.zeros((n, 4), np.float32)
nz = dens > 1e-6
cells[nz, :3] = colsum[nz] / dens[nz, None]
cref = 6.0 * (VOX / (0.119 * frame.scale)) ** 2
occ = 1.0 - np.exp(-dens / cref)
cells[:, 3] = (occ / VOX).astype(np.float32)
out = WORK / "density_section.bin"
with open(out, "wb") as fh:
    fh.write(b"DDENS2")
    fh.write(struct.pack("<3I", *dims.tolist()))
    fh.write(lo.astype("<f4").tobytes())
    fh.write(struct.pack("<f", VOX))
    fh.write(struct.pack("<f", GAIN))
    cells.tofile(fh)
print(f"wrote {out}: {n} cells, occupied {(dens>0.02).mean():.3f}")
