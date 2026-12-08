#!/usr/bin/env python3
"""Compute DepthPro2 metric depth (meters) for every fit frame of a work dir.

Cache: <work>/dp2_depth/<frame>.npy float16. Uses the COLMAP focal for
metric scale when available (evidence intrinsics), else the model's
focal estimator. Run with the depthpro venv python:
  ~/.venvs/depthpro/bin/python scripts/dp2_depth_all.py <workdir>

usage: dp2_depth_all.py <workdir>
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1])
CACHE = WORK / "dp2_depth"
CACHE.mkdir(exist_ok=True)

ev = json.load(open(WORK / "evidence.json"))
fx = float(ev["intrinsics"]["fx"]) if ev.get("intrinsics") else None
fit = [c["name"] for c in ev["cameras"] if c["split"] == "fit"]
todo = [n for n in fit if not (CACHE / (n.rsplit(".", 1)[0] + ".npy")).exists()]
print(f"depth: {len(todo)} to compute, {len(fit)-len(todo)} cached")

if todo:
    import torch
    from PIL import Image
    from functools import partial
    from depth_pro_2 import DepthPro2
    from depth_pro_2.model import to_normalized_tensor
    from depth_pro_2.network.fov import FOVEstimator
    from huggingface_hub import hf_hub_download
    from safetensors.torch import load_file

    model = DepthPro2.from_pretrained("apple/DepthPro2-B", precision=torch.bfloat16)
    w = hf_hub_download("apple/DepthPro2-focal", "model.safetensors")
    model.fov = FOVEstimator(torch.bfloat16)
    model.fov.load_state_dict(load_file(w))
    model = model.to("cuda").eval()
    transform = partial(to_normalized_tensor, device=torch.device("cuda"))
    frames_dir = WORK / "frames"
    # Video batch inference (16-frame batches, joint temporal attention):
    # measured faster + temporally steadier than per-frame loops.
    with torch.no_grad():
        for start in range(0, len(todo), 16):
            batch = todo[start:start + 16]
            tensors = [transform(np.asarray(Image.open(frames_dir / n).convert("RGB"))) for n in batch]
            for name, pred in zip(batch, model.infer_video(tensors, f_px=fx)):
                d = pred["depth"].float().cpu().numpy()
                np.save(CACHE / (name.rsplit(".", 1)[0] + ".npy"), d.astype(np.float16))
    print(f"depth: computed {len(todo)}")
