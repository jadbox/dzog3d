#!/usr/bin/env python3
"""Surfel appearance probe: the fused surface vs the density, out of capture.

Builds the one support from the 48 aligned fit views (pose_of + DP2 depth),
fuses per-surfel colour and normal, and renders the six gate poses with a
z-buffered splat. Then fits the shared light field's scale/ambient and
re-renders through albedo * shading. Reports in-capture and out-of-capture
separately: only the latter is a novel-view number.

usage: surfel_appearance_probe.py <workdir> <base.rheob> <poses.json> [cell]
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import rheo_measure as M

WORK = Path(sys.argv[1]); BUNDLE = Path(sys.argv[2]); POSES = Path(sys.argv[3])
CELL = float(sys.argv[4]) if len(sys.argv) > 4 else 0.07
WPM = 1.0146
PICKS = ['0009.jpg', '0025.jpg', '0041.jpg', '0056.jpg', '0072.jpg', '0088.jpg']

ev = json.load(open(WORK / "evidence.json"))
scene = M.bundle_scene(BUNDLE, Path("/mnt/storage/opencode/tmp/probe_scene"))
frame = M.Frame.of(scene)
fov = float(scene["camera"]["fov_deg"])
cams = M.cameras(ev, frame, "all")
fit_names = [f"{i:04d}.jpg" for i in range(1, 49)]
fit = [{"name": n} for n in fit_names if n in cams]
print("fit views", len(fit))

def basis(yaw, pitch):
    f = np.array([np.sin(yaw) * np.cos(pitch), np.sin(pitch), np.cos(yaw) * np.cos(pitch)])
    r = np.cross([0.0, 1.0, 0.0], f); r /= np.linalg.norm(r)
    u = np.cross(r, f)
    return f, r, u

P, C, N = [], [], []
for cam in fit:
    name = cam["name"]; stem = name.rsplit(".", 1)[0]
    dp = WORK / "dp2_depth" / f"{stem}.npy"
    src = WORK / "frames" / name
    if not dp.exists() or not src.exists():
        continue
    pose = M.pose_of(cams[name], fov)
    d = np.load(dp).astype(np.float32) * WPM
    d[~np.isfinite(d)] = 0.0
    d[d > 100.0] = 0.0
    d = d[::4, ::4]
    dh, dw = d.shape
    f, r, u = basis(pose["yaw"], pose["pitch"])
    fx = (dh * 4 * 0.5) / np.tan(0.5 * np.radians(fov))
    cx, cy = dw * 4 * 0.5, dh * 4 * 0.5
    ys, xs = np.nonzero(d > 0.05)
    if len(xs) == 0:
        continue
    z = d[ys, xs]
    uu = (xs + 0.5) * 4.0
    vv = (ys + 0.5) * 4.0
    x = (uu - cx) / fx
    y = -(vv - cy) / fx
    pts = np.array(pose["position"])[None, :] + z[:, None] * (
        r[None, :] * x[:, None] + u[None, :] * y[:, None] + f[None, :])
    img = np.asarray(Image.open(src).convert("RGB"), float) / 255.0
    cols = img[np.clip(vv.astype(int), 0, img.shape[0] - 1),
               np.clip(uu.astype(int), 0, img.shape[1] - 1)]
    g = np.full((dh, dw, 3), np.nan); g[ys, xs] = pts
    tang_r = np.roll(g, -1, 1) - g
    tang_d = np.roll(g, -1, 0) - g
    nn = np.nan_to_num(np.cross(tang_d, tang_r))
    nn /= np.maximum(np.linalg.norm(nn, axis=-1, keepdims=True), 1e-9)
    nrm = nn[ys, xs]
    to_cam = np.array(pose["position"])[None, :] - pts
    flip = np.sum(nrm * to_cam, axis=1) < 0
    nrm[flip] *= -1
    P.append(pts); C.append(cols); N.append(nrm)

P = np.vstack(P); C = np.vstack(C); N = np.vstack(N)
keys = np.floor(P / CELL).astype(np.int64)
_, inv, cnt = np.unique(keys, axis=0, return_inverse=True, return_counts=True)
sP = np.zeros((cnt.size, 3)); sC = np.zeros((cnt.size, 3)); sN = np.zeros((cnt.size, 3))
np.add.at(sP, inv, P); np.add.at(sC, inv, C); np.add.at(sN, inv, N)
P = sP / cnt[:, None]; C = sC / cnt[:, None]
N = sN / np.maximum(np.linalg.norm(sN, axis=1, keepdims=True), 1e-9)
print("fused surfels", len(P), "cell", CELL)

# Shared light from the bundle's own lights (one field, not per-object).
lights = scene.get("lights", []) if isinstance(scene, dict) else []
LP = np.array([l["position"] for l in lights], float) if lights else np.zeros((0, 3))
LI = np.array([l["intensity"] for l in lights], float) if lights else np.zeros(0)
LR = np.array([l.get("radius", 1.0) for l in lights], float) if lights else np.zeros(0)
shade = np.zeros(len(P))
for i in range(len(LP)):
    d = LP[i][None, :] - P
    r2 = np.sum(d * d, axis=1) + 0.05
    l = d / np.sqrt(r2)[:, None]
    shade += LI[i] * np.maximum(np.sum(N * l, axis=1), 0.0) / r2
# Global scale + ambient from the observed radiance (magnitude only; form is
# the geometry's). Per-channel luminance fit keeps it one light.
lum = C.mean(axis=1)
A = np.stack([shade, np.ones_like(shade)], 1)
sol, *_ = np.linalg.lstsq(A, lum, rcond=None)
k, amb = max(float(sol[0]), 1e-6), float(sol[1])
S = k * shade + amb
alb = C / np.maximum(S[:, None], 1e-4)
print(f"light fit k {k:.3f} ambient {amb:.3f} shade p50 {np.median(shade):.3f}")

poses = json.load(open(POSES))

def render(pose, albedo=False, W=640, H=360):
    cam = np.array(pose["position"])
    f, r, u = basis(pose["yaw"], pose["pitch"])
    tan = np.tan(0.5 * np.radians(pose["fov_deg"]))
    d = P - cam
    z = d @ f
    m = z > 0.05
    d = d[m]; zz = z[m]; col = C[m]
    if albedo:
        col = alb[m] * S[m][:, None]
    uu = 0.5 + (d @ r) / zz / (2 * tan * (W / H))
    vv = 0.5 - (d @ u) / zz / (2 * tan)
    acc = np.zeros((H * W, 3)); npc = np.zeros(H * W); zb = np.full(H * W, np.inf)
    for ox in (-1.0, 0.0, 1.0):
        for oy in (-1.0, 0.0, 1.0):
            px = np.floor((uu + ox / W) * W).astype(np.int64)
            py = np.floor((vv + oy / H) * H).astype(np.int64)
            good = (px >= 0) & (px < W) & (py >= 0) & (py < H)
            idx = py[good] * W + px[good]; zs = zz[good]; cs = col[good]
            np.minimum.at(zb, idx, zs)
            near = zs <= zb[idx] + 1e-3
            np.add.at(acc, idx[near], cs[near]); np.add.at(npc, idx[near], 1.0)
    out = np.zeros((H * W, 3)); has = npc > 0
    out[has] = acc[has] / npc[has, None]
    return out.reshape(H, W, 3), has.reshape(H, W)

for variant in (False, True):
    print("variant", "albedo*light" if variant else "surfel colour")
    ins, outs = [], []
    for i, name in enumerate(PICKS):
        img, mask = render(poses[i], albedo=variant)
        gt = np.asarray(Image.open(WORK / "frames" / name).convert("RGB").resize((640, 360)), float) / 255.0
        mae = float(np.abs(img - gt).mean() * 255)
        cov_mae = float(np.abs(img - gt)[mask].mean() * 255) if mask.any() else float("nan")
        cov = float(mask.mean())
        inside = name <= "0048.jpg"
        (ins if inside else outs).append(mae)
        print(f"  {name} in={inside} cov={cov:.2f} MAE={mae:.1f} covered={cov_mae:.1f}")
    print(f"  in {np.mean(ins):.2f}  OUT {np.mean(outs):.2f}")
