#!/usr/bin/env python3
"""DepthPro2 metric depth for a frames directory, no evidence required.

The retired COLMAP path supplied intrinsics to the depth stage; a native build
has none yet. This estimates the focal itself (or takes --fx) and writes one
float16 depth map per frame at the frame's own resolution, named by the frame
stem so `motor_chain` and the dense/density sections find them.

usage: dp2_depth_dir.py <frames_dir> <out_dir> [--fx PX] [--maxside 1024] [--batch 8]
Run with the depthpro venv:
  ~/.venvs/depthpro/bin/python scripts/dp2_depth_dir.py ...
"""
import sys
from pathlib import Path
from functools import partial
import numpy as np
from PIL import Image
import torch
from depth_pro_2 import DepthPro2
from depth_pro_2.model import to_normalized_tensor
from depth_pro_2.network.fov import FOVEstimator
from huggingface_hub import hf_hub_download
from safetensors.torch import load_file

SRC = Path(sys.argv[1]); OUT = Path(sys.argv[2])
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
FX = arg("--fx", 0.0)
MAXSIDE = arg("--maxside", 1024.0); BATCH = int(arg("--batch", 8))
OUT.mkdir(parents=True, exist_ok=True)
frames = sorted([p for p in SRC.iterdir() if p.suffix.lower() in (".png", ".jpg", ".jpeg")])
todo = [p for p in frames if not (OUT / (p.stem + ".npy")).exists()]
print(f"depth: {len(todo)} to compute, {len(frames) - len(todo)} cached")

model = DepthPro2.from_pretrained("apple/DepthPro2-B", precision=torch.bfloat16)
model.fov = FOVEstimator(torch.bfloat16)
model.fov.load_state_dict(load_file(hf_hub_download("apple/DepthPro2-focal", "model.safetensors")))
model = model.to("cuda").eval()
transform = partial(to_normalized_tensor, device=torch.device("cuda"))
with torch.no_grad():
    for start in range(0, len(todo), BATCH):
        batch = todo[start:start + BATCH]
        imgs = []
        for p in batch:
            im = Image.open(p).convert("RGB")
            W0, H0 = im.size
            scale = min(1.0, MAXSIDE / max(W0, H0))
            if scale < 1.0:
                im = im.resize((round(W0 * scale), round(H0 * scale)), Image.BILINEAR)
            imgs.append((im, (W0, H0)))
        tensors = [transform(np.asarray(im)) for im, _ in imgs]
        f_px = FX if FX > 0 else None
        for (im, (W0, H0)), p, pred in zip(imgs, batch, model.infer_video(tensors, f_px=f_px)):
            d = pred["depth"].float().cpu().numpy()
            if d.shape != (H0, W0):
                d = np.asarray(Image.fromarray(d, mode="F").resize((W0, H0), Image.BILINEAR))
            np.save(OUT / (p.stem + ".npy"), d.astype(np.float16))
        print(f"  {batch[-1].name}: {start + len(batch)}/{len(todo)}")
print("depth: done")
