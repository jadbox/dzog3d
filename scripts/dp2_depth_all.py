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
import os
# DZOG_FIT_ALL=1: product fit over every registered frame (the split
# designates measurement picks only, ledger 9.41).
fit = [c["name"] for c in ev["cameras"] if c["split"] == "fit" or os.environ.get("DZOG_FIT_ALL")]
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
    import os as _os
    _maxside = float(_os.environ.get("DP2_MAXSIDE", "1024"))
    _batch = int(_os.environ.get("DP2_BATCH", "8"))
    with torch.no_grad():
        for start in range(0, len(todo), _batch):
            batch = todo[start:start + _batch]
            imgs = []
            for n in batch:
                im = Image.open(frames_dir / n).convert("RGB")
                W0, H0 = im.size
                scale = min(1.0, _maxside / max(W0, H0))
                if scale < 1.0:
                    im = im.resize((round(W0 * scale), round(H0 * scale)), Image.BILINEAR)
                imgs.append((im, (W0, H0)))
            tensors = [transform(np.asarray(im)) for im, _ in imgs]
            _fx = fx * min(1.0, _maxside / max(imgs[0][1])) if imgs else fx
            for (im, (W0, H0)), name, pred in zip(imgs, batch, model.infer_video(tensors, f_px=_fx)):
                d = pred["depth"].float().cpu().numpy()
                if d.shape != (H0, W0):
                    d = np.asarray(Image.fromarray(d, mode="F").resize((W0, H0), Image.BILINEAR))
                np.save(CACHE / (name.rsplit(".", 1)[0] + ".npy"), d.astype(np.float16))
    print(f"depth: computed {len(todo)}")
