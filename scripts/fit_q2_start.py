#!/usr/bin/env python3
"""Iterative start-fit solver for the generated Holon world.

Renders the pure generated Holon architecture at the certified Q2 start pose,
scores masked-world photometric residual against the source frame, and
coordinate-descents seed-derived architecture parameters. Emits fit JSON;
later play runs can consume the parameters through RHEO_FIT_* env overrides.
"""
import json, os, subprocess, sys, tempfile, shutil
from pathlib import Path
import numpy as np
from PIL import Image

REPO = Path(__file__).resolve().parent.parent
BUNDLE = Path(os.environ.get("FIT_BUNDLE", "/tmp/opencode/q2_style.lvl"))
POSE = Path(os.environ.get("FIT_POSE", "/tmp/opencode/bay0_pose.json"))
REF = Path(os.environ.get("FIT_REF", "/tmp/opencode/q2_ref_f0.png"))
MASK = Path(os.environ.get("FIT_MASK", "/tmp/opencode/q2_40v_reproj_work/observer_masks/0001.jpg.png"))
OUT = Path(os.environ.get("FIT_OUT", "/tmp/opencode/q2_fit.json"))
W, H = 320, 180

ref = np.asarray(Image.open(REF).convert("RGB").resize((W, H), Image.BILINEAR), dtype=np.float32)
mask = np.asarray(Image.open(MASK).convert("L").resize((W, H), Image.NEAREST)) > 128
# world pixels only; ignore an eroded border of the mask
world = mask.copy()

defaults = {
    "stage_fraction": -0.20,
    "half_width": 2.14,
    "floor_y": 1.41,
    "ceil_y": 4.07,
    "door_bottom": 1.32,
    "door_top": 0.84,
    "panel_offset": 0.60,
    "panel_half": 0.23,
    "gain": 1.0,
    "wall_gain": 1.0,
    "floor_gain": 1.0,
    "facade_gain": 1.0,
    "stone_gain": 1.0,
    "lamp_y_offset": 0.26,
    "ambient_r": 0.045,
    "ambient_g": 0.095,
    "ambient_b": 0.17,
    "light_gain": 0.75,
    "bounce_gain": 1.0,
    "sky_gain": 1.0,
    "sky_visual_gain": 1.0,
}
ENV = {
    "stage_fraction": "RHEO_FIT_STAGE_FRACTION",
    "half_width": "RHEO_FIT_HALF_W",
    "floor_y": "RHEO_FIT_FLOOR_Y",
    "ceil_y": "RHEO_FIT_CEIL_Y",
    "door_bottom": "RHEO_FIT_DOOR_BOTTOM",
    "door_top": "RHEO_FIT_DOOR_TOP",
    "panel_offset": "RHEO_FIT_PANEL_OFFSET",
    "panel_half": "RHEO_FIT_PANEL_HALF",
    "gain": "RHEO_FIT_GAIN",
    "wall_gain": "RHEO_FIT_WALL_GAIN",
    "floor_gain": "RHEO_FIT_FLOOR_GAIN",
    "facade_gain": "RHEO_FIT_FACADE_GAIN",
    "stone_gain": "RHEO_FIT_STONE_GAIN",
    "lamp_y_offset": "RHEO_FIT_LAMP_Y",
    "ambient_r": "RHEO_FIT_AMBIENT_R",
    "ambient_g": "RHEO_FIT_AMBIENT_G",
    "ambient_b": "RHEO_FIT_AMBIENT_B",
    "light_gain": "RHEO_FIT_LIGHT_GAIN",
    "bounce_gain": "RHEO_FIT_BOUNCE_GAIN",
    "sky_gain": "RHEO_FIT_SKY_GAIN",
    "sky_visual_gain": "RHEO_FIT_SKY_VISUAL_GAIN",
}
steps = {
    "stage_fraction": 0.05,
    "half_width": 0.16,
    "floor_y": 0.06,
    "ceil_y": 0.16,
    "door_bottom": 0.08,
    "door_top": 0.06,
    "panel_offset": 0.08,
    "panel_half": 0.03,
    "gain": 0.08,
    "wall_gain": 0.12,
    "floor_gain": 0.12,
    "facade_gain": 0.12,
    "stone_gain": 0.12,
    "lamp_y_offset": 0.08,
    "ambient_r": 0.02,
    "ambient_g": 0.03,
    "ambient_b": 0.04,
    "light_gain": 0.12,
    "bounce_gain": 0.45,
    "sky_gain": 0.30,
    "sky_visual_gain": 0.30,
}
limits = {
    "stage_fraction": (-0.45, 0.05),
    "half_width": (1.5, 3.2),
    "floor_y": (0.2, 2.2),
    "ceil_y": (3.2, 5.0),
    "door_bottom": (0.95, 1.75),
    "door_top": (0.58, 1.15),
    "panel_offset": (0.38, 0.84),
    "panel_half": (0.13, 0.34),
    "gain": (0.5, 1.5),
    "wall_gain": (0.35, 1.8),
    "floor_gain": (0.35, 1.8),
    "facade_gain": (0.35, 1.8),
    "stone_gain": (0.35, 1.8),
    "lamp_y_offset": (0.02, 0.65),
    "ambient_r": (0.0, 0.45),
    "ambient_g": (0.0, 0.55),
    "ambient_b": (0.0, 0.65),
    "light_gain": (0.15, 2.0),
    "bounce_gain": (0.0, 6.0),
    "sky_gain": (0.4, 4.0),
    "sky_visual_gain": (0.4, 4.0),
}

cache = {}
def evaluate(params):
    key = tuple(round(params[k], 4) for k in sorted(params))
    if key in cache:
        return cache[key]
    d = tempfile.mkdtemp(prefix="fit_")
    env = os.environ.copy()
    env.update({
        "RHEO_NO_MESH": "1",
        "RHEO_NO_REPROJECT": "1",
        "RHEO_NO_DENSE_APPEARANCE": "1",
        "RHEO_SHADER_DIR": str(REPO / "crates/rheo-dzog-render/src"),
        "RHEO_FIELD_AT_OBSERVED": "1",
        "RHEO_NO_OBSERVED_DEPTH": "1",
        "RHEO_NO_DENSITY": "1",
        "RHEO_NO_OVERLAY": "1",
        "RHEO_WARMUP": "2",
    })
    for k, v in params.items():
        env[ENV[k]] = f"{v:.5f}"
    try:
        subprocess.run([
            str(REPO / "target/fast/dzog-play"), "--bundle", str(BUNDLE), "--play",
            "--width", str(W), "--height", str(H), "--frames", "1",
            "--poses", str(POSE), "--record", d,
        ], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=60, check=True)
        img = np.asarray(Image.open(Path(d) / "frame_0000.png").convert("RGB"), dtype=np.float32)
        if img.shape[:2] != (H, W):
            img = np.asarray(Image.fromarray(img.astype(np.uint8)).resize((W, H), Image.BILINEAR), dtype=np.float32)
        diff = np.abs(img - ref)
        mae = float(diff[world].mean())
        # edge/gradient residual as a secondary structural term
        gi = np.abs(np.diff(img.mean(2), axis=1)) - np.abs(np.diff(ref.mean(2), axis=1))
        ge = float(np.abs(gi)[world[:, :-1]].mean())
        score = mae + 0.35 * ge
    except Exception as e:
        print(f"eval error: {e}", flush=True)
        score = 1e9
        mae = 1e9
    finally:
        shutil.rmtree(d, ignore_errors=True)
    cache[key] = (score, mae)
    print(f"eval score={score:.3f} mae={mae:.2f} params={json.dumps({k: round(v,3) for k,v in params.items()})}", flush=True)
    return cache[key]

best = dict(defaults)
init_path = os.environ.get("FIT_INIT")
if init_path and Path(init_path).exists():
    loaded = json.loads(Path(init_path).read_text()).get("params", {})
    for k, v in loaded.items():
        if k in best:
            best[k] = float(v)
best_score, best_mae = evaluate(best)
print(f"initial score={best_score:.3f} mae={best_mae:.2f}", flush=True)
order = os.environ.get(
    "FIT_ORDER",
    "sky_visual_gain,sky_gain,bounce_gain,light_gain,ambient_r,ambient_g,ambient_b,gain,wall_gain,floor_gain,facade_gain,stone_gain,stage_fraction,half_width,floor_y,ceil_y,door_bottom,door_top,lamp_y_offset,panel_offset,panel_half",
).split(",")
for rnd in range(2):
    improved_any = False
    for k in order:
        step = steps[k] * (0.5 if rnd else 1.0)
        for delta in (-step, step):
            cand = dict(best)
            cand[k] = float(np.clip(best[k] + delta, *limits[k]))
            if cand[k] == best[k]:
                continue
            # Keep the three facade panels separated by a readable pier.
            if cand["panel_offset"] <= 2.0 * cand["panel_half"] + 0.06:
                continue
            s, m = evaluate(cand)
            if s < best_score - 1e-4:
                best, best_score, best_mae = cand, s, m
                improved_any = True
                print(f"  accept {k}={best[k]:.4f} score={best_score:.3f} mae={best_mae:.2f}", flush=True)
    if not improved_any and rnd > 0:
        break
OUT.write_text(json.dumps({"score": best_score, "mae": best_mae, "params": best}, indent=2))
print(f"best score={best_score:.3f} mae={best_mae:.2f} -> {OUT}", flush=True)
print(json.dumps(best, indent=2), flush=True)
