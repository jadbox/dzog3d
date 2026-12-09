#!/usr/bin/env python3
"""DepthPro2 metric depth for named frames (e.g. COLMAP-dropped ones).

usage: dp2_depth_names.py <workdir> <name> [<name> ...]
Writes <workdir>/dp2_depth/<stem>.npy float16, same cache as dp2_depth_all.
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1]); names = sys.argv[2:]
CACHE = WORK / "dp2_depth"; CACHE.mkdir(exist_ok=True)
ev = json.load(open(WORK / "evidence.json"))
fx = float(ev["intrinsics"]["fx"]) if ev.get("intrinsics") else None
todo = [n for n in names if not (CACHE / (n.rsplit(".", 1)[0] + ".npy")).exists()]
print(f"depth names: {len(todo)} to compute, {len(names) - len(todo)} cached")
if todo:
    import torch, os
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
    maxside = float(os.environ.get("DP2_MAXSIDE", "1024"))
    with torch.no_grad():
        for n in todo:
            im = Image.open(WORK / "frames" / n).convert("RGB")
            W0, H0 = im.size
            scale = min(1.0, maxside / max(W0, H0))
            small = im.resize((round(W0 * scale), round(H0 * scale)), Image.BILINEAR) if scale < 1.0 else im
            fxv = fx * scale if fx else None
            pred = model.infer(transform(np.asarray(small)), f_px=fxv)
            d = pred["depth"].float().cpu().numpy()
            if d.shape != (H0, W0):
                d = np.asarray(Image.fromarray(d, mode="F").resize((W0, H0), Image.BILINEAR))
            np.save(CACHE / (n.rsplit(".", 1)[0] + ".npy"), d.astype(np.float16))
            print(f"  {n} depth {d.shape}")
print("done")
