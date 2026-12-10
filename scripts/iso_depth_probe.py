#!/usr/bin/env python3
"""Does a monocular depth model give a fixed isometric source a volume?

Runs DepthPro2 on sampled frames and reports the flatness of the result over
the ground band, plus a colourised map. The question is not whether the model
returns numbers (it always does) but whether the numbers carry relief: on a
fixed orthographic camera over a plane they should be a plane, and anything
else would be an invented volume.

usage: iso_depth_probe.py <frames_dir> <out_dir> [--count 8] [--stride 16]
Run with the depthpro venv: ~/.venvs/depthpro/bin/python scripts/iso_depth_probe.py ...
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
COUNT = int(sys.argv[sys.argv.index("--count") + 1]) if "--count" in sys.argv else 8
STRIDE = int(sys.argv[sys.argv.index("--stride") + 1]) if "--stride" in sys.argv else 16
OUT.mkdir(parents=True, exist_ok=True)
frames = sorted(SRC.glob("*.png"))[::STRIDE][:COUNT]
model = DepthPro2.from_pretrained("apple/DepthPro2-B", precision=torch.bfloat16)
model.fov = FOVEstimator(torch.bfloat16)
model.fov.load_state_dict(load_file(hf_hub_download("apple/DepthPro2-focal", "model.safetensors")))
model = model.to("cuda").eval()
transform = partial(to_normalized_tensor, device=torch.device("cuda"))
imgs = [Image.open(p).convert("RGB").resize((960, 540)) for p in frames]
with torch.no_grad():
    preds = list(model.infer_video([transform(np.asarray(im)) for im in imgs]))
for p, pred in zip(frames, preds):
    d = pred["depth"].float().cpu().numpy()
    np.save(OUT / (p.stem + "_depth.npy"), d.astype(np.float16))
    h, w = d.shape
    vv = np.arange(h)[:, None] * np.ones((1, w))
    band = (vv > 0.15 * h) & (vv < 0.8 * h) & np.isfinite(d)
    med = float(np.median(d[band])); mad = float(np.median(np.abs(d[band] - med)))
    within = float((np.abs(d[band] - med) / max(med, 1e-6) < 0.05).mean())
    print(f"{p.name}: ground median {med:.2f} m, MAD {mad:.3f} m, within 5% {within * 100:.1f}%")
    view = (np.log(np.clip(d, 1e-3, None)) - np.log(np.percentile(d, 2))) / (
        np.log(np.percentile(d, 98)) - np.log(np.percentile(d, 2)) + 1e-9)
    Image.fromarray((np.clip(view, 0, 1) * 255).astype(np.uint8)).save(OUT / (p.stem + "_depth.png"))
