#!/usr/bin/env python3
"""DepthPro2 dense fusion vs COLMAP sparse support, scored on holdout poses.

Pipeline (10.9 field-generator step 1): COLMAP poses (Observed scaffold) +
DepthPro2 metric depth per frame (Inferred initialization) -> one surfel
field in meters (global scale from the DP2/COLMAP median ratio, robust
per-dataset) -> render held-out cameras by z-buffered splatting.
Control: the sparse COLMAP points alone, same renderer, same poses.
Score: MAE over covered pixels + coverage on holdout frames.
Depth maps are cached under <work>/dp2_depth/*.npy (float16 meters).

usage: dp2_fuse_probe.py <workdir> [--frames 96] [--stride 6] [--voxel 0.05]
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1] if len(sys.argv) > 1 else "/mnt/storage/opencode/filmrun_sfm")
STRIDE = int(sys.argv[sys.argv.index("--stride") + 1]) if "--stride" in sys.argv else 6
VOXEL = float(sys.argv[sys.argv.index("--voxel") + 1]) if "--voxel" in sys.argv else 0.05
CACHE = WORK / "dp2_depth"
CACHE.mkdir(exist_ok=True)

ev = json.load(open(WORK / "evidence.json"))
K = ev["intrinsics"]
fx, fy, cx, cy = K["fx"], K["fy"], K["cx"], K["cy"]
W, H = int(K["width"]), int(K["height"])
cams = {c["name"]: c for c in ev["cameras"]}
import os as _os
# DZOG_FIT_ALL=1: product fit over every registered frame; the holdout
# list stays for the diagnostic render only (in-sample then, ledger 9.41).
fit = [c for c in ev["cameras"] if c["split"] == "fit" or _os.environ.get("DZOG_FIT_ALL")]
hold = [c for c in ev["cameras"] if c["split"] == "holdout"]
print(f"fit {len(fit)} holdout {len(hold)}")

def quat_R(q):
    w, x, y, z = [float(v) for v in q]
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

def depth_for(name):
    """DP2 metric depth (m) for one frame, cached as float16 npy."""
    out = CACHE / (name.rsplit(".", 1)[0] + ".npy")
    if out.exists():
        return np.load(out).astype(np.float32)
    import torch
    from depth_pro_2 import DepthPro2
    from depth_pro_2.model import to_normalized_tensor
    from depth_pro_2.network.fov import FOVEstimator
    from huggingface_hub import hf_hub_download
    from safetensors.torch import load_file
    from PIL import Image
    from functools import partial
    if not hasattr(depth_for, "model"):
        m = DepthPro2.from_pretrained("apple/DepthPro2-B", precision=torch.bfloat16)
        w = hf_hub_download("apple/DepthPro2-focal", "model.safetensors")
        m.fov = FOVEstimator(torch.bfloat16)
        m.fov.load_state_dict(load_file(w))
        depth_for.model = m.to("cuda").eval()
        depth_for.transform = partial(to_normalized_tensor, device=torch.device("cuda"))
    img = Image.open(WORK / "frames" / name).convert("RGB")
    with torch.no_grad():
        d = depth_for.model.infer(depth_for.transform(np.asarray(img)), f_px=fx)["depth"].float().cpu().numpy()
    np.save(out, d.astype(np.float16))
    return d

# --- global scale: median DP2/COLMAP depth ratio at sparse points ---
ratios = []
for c in fit[::12]:
    d = depth_for(c["name"])
    C = np.array(c["center"], float)
    R = quat_R(c["quaternion"])
    for p in ev["points"]:
        if not any(o["camera"] == c["name"] for o in p["observations"]):
            continue
        pc = R @ (np.array(p["xyz"], float) - C)
        if pc[2] <= 0:
            continue
        u, v = int(round(pc[0]/pc[2]*fx+cx)), int(round(pc[1]/pc[2]*fy+cy))
        if 0 <= u < W and 0 <= v < H:
            dd = float(d[v, u])
            if np.isfinite(dd) and dd > 0.3 and pc[2] > 0.3:
                ratios.append(dd / pc[2])
median_ratio = float(np.median(ratios))  # meters per evidence unit
print(f"scale: median dp2/colmap = {median_ratio:.4f} m/unit (n={len(ratios)})")

# --- fuse fit frames into one surfel field (meters) ---
def unproject(c, depth_m):
    C = np.array(c["center"], float) * median_ratio
    R = quat_R(c["quaternion"])
    vs, us = np.mgrid[0:H:STRIDE, 0:W:STRIDE]
    z = depth_m[::STRIDE, ::STRIDE]
    valid = np.isfinite(z) & (z > 0.2) & (z < 80)
    pc = np.stack([(us - cx) / fx * z, (vs - cy) / fy * z, z], -1)[valid]
    pw = (R.T @ pc.T).T + C
    return pw

from PIL import Image
pts_all, cols_all = [], []
for c in fit:
    d = depth_for(c["name"])
    pw = unproject(c, d)
    z = d[::STRIDE, ::STRIDE].ravel()
    keep = np.isfinite(z) & (z > 0.2) & (z < 80)
    img = np.asarray(Image.open(WORK / "frames" / c["name"]).convert("RGB"))[::STRIDE, ::STRIDE].reshape(-1, 3)
    pts_all.append(pw); cols_all.append(img[keep])
P = np.vstack(pts_all); COL = np.vstack(cols_all).astype(np.float32)
print(f"fused raw points: {len(P)}")
# voxel downsample
keys = np.floor(P / VOXEL).astype(np.int64)
_, idx, inv = np.unique(keys, axis=0, return_index=True, return_inverse=True)
P = P[idx]; COL = COL[idx]
print(f"voxel {VOXEL}m -> {len(P)} surfels")
np.savez(WORK / "fused_field.npz", P=P, COL=COL)
json.dump({"scale_m_per_unit": float(median_ratio)}, open(WORK / "scale.json", "w"))
print("saved fused_field.npz + scale.json")

# sparse control cloud (evidence points, meters)
SP = np.array([p["xyz"] for p in ev["points"]], float) * median_ratio
SC = np.array([p["rgb"] for p in ev["points"]], float)

def render(points, colors, cam, splat):
    C = np.array(cam["center"], float) * median_ratio
    R = quat_R(cam["quaternion"])
    pc = (R @ (points - C).T).T
    ok = pc[:, 2] > 0.2
    pc, col = pc[ok], colors[ok]
    u = (pc[:, 0] / pc[:, 2] * fx + cx).round().astype(int)
    v = (pc[:, 1] / pc[:, 2] * fy + cy).round().astype(int)
    inside = (u >= 0) & (u < W) & (v >= 0) & (v < H)
    u, v, pc, col = u[inside], v[inside], pc[inside], col[inside]
    order = np.argsort(-pc[:, 2])
    u, v, col = u[order], v[order], col[order]
    img = np.zeros((H, W, 3), np.float32)
    covered = np.zeros((H, W), bool)
    for dy in range(-splat, splat + 1):
        for dx in range(-splat, splat + 1):
            uu, vv = u + dx, v + dy
            m = (uu >= 0) & (uu < W) & (vv >= 0) & (vv < H)
            img[vv[m], uu[m]] = col[m]
            covered[vv[m], uu[m]] = True
    return img, covered

def score(points, colors, splat):
    maes, covs = [], []
    for cam in hold:
        img, cov = render(points, colors, cam, splat)
        gt = np.asarray(Image.open(WORK / "frames" / cam["name"]).convert("RGB"), float)
        if cov.sum() < 100:
            continue
        maes.append(np.abs(img[cov] - gt[cov]).mean())
        covs.append(cov.mean())
    return float(np.mean(maes)), float(np.mean(covs))

mae_f, cov_f = score(P, COL, splat=2)
mae_s, cov_s = score(SP, SC, splat=2)
print(f"FUSED  MAE {mae_f:.2f} coverage {cov_f:.3f} ({len(P)} pts)")
print(f"SPARSE MAE {mae_s:.2f} coverage {cov_s:.3f} ({len(SP)} pts)")

# save one holdout comparison (first holdout camera)
cam = hold[len(hold)//2]
img, cov = render(P, COL, cam, splat=2)
Image.fromarray(img.clip(0, 255).astype(np.uint8)).save("/tmp/opencode/dp2_holdout_render.png")
gt = Image.open(WORK / "frames" / cam["name"]).convert("RGB")
gt.save("/tmp/opencode/dp2_holdout_gt.png")
print("saved /tmp/opencode/dp2_holdout_render.png + gt (cam", cam["name"], ")")
