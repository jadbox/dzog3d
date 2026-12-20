#!/usr/bin/env python3
"""Source-seed coherence instrument panel (C0).

The source seed video/frames are the scientific ground truth.  This gate emits
`rheo-coherence-ledger/1` with a multi-axis vector and confidence intervals,
never a promotion scalar:

  I1 observed-pose source-seed reconstruction (masked, pixel-aligned)
  I2 held-out source-seed projection + field/region p-set conservation
  I3 order identity + adversarial gaming controls
  I4 free-roam capability report (100% accessible support coverage)
  I5 holomovement conformance report (one seed/support/provenance)

Subcommands:
  freeze  build a deterministic `rheo-source-seed/1` manifest
  eval    evaluate a render clip/frames against a manifest and pose map
  selftest validate instruments against synthetic true/adversarial controls

Usage:
  python3 scripts/coherence_gate.py freeze --label q2_rtx \
      --video sources/quake2_rtx_no_commentary.mp4 \
      --frames-dir /mnt/storage/opencode/q2_rtx/gen_1280c_fixed_work/level_frames
  python3 scripts/coherence_gate.py eval --manifest /mnt/storage/opencode/coherence/q2_rtx/manifest.json \
      --render out/q2_free_roam_6s.mp4 --pose-map /mnt/storage/opencode/coherence/q2_rtx/pose_map.json \
      --free-roam /mnt/storage/opencode/truth_closure/free_roam.json \
      --conformance /mnt/storage/opencode/truth_closure/holon_conformance.json
  python3 scripts/coherence_gate.py selftest
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import source_fidelity_gate as sf  # noqa: E402
import x6_visual_identity_gate as gate  # noqa: E402

SCHEMA_MANIFEST = "rheo-source-seed/1"
SCHEMA_LEDGER = "rheo-coherence-ledger/1"
SCHEMA_POSE_MAP = "rheo-pose-map/1"
DEFAULT_MANIFEST_DIR = Path("/mnt/storage/opencode/coherence")
DEFAULT_LEDGER_DIR = Path("/mnt/storage/opencode/coherence/ledgers")

# Frozen instrument constants (digest reported in every manifest/ledger).
CROP_BOX = (0.10, 0.08, 0.90, 0.70)
CROP_W, CROP_H = 320, 180
THRESHOLDS = {
    "control_margin": 0.015,
    "i1_score_min": 0.72,
    "i1_mae_max": 0.075,
    "i1_luma_corr_min": 0.86,
    "i1_ssim_min": 0.62,
    "i2_score_min": 0.66,
    "i2_pset_sim_min": 0.58,
    "i3_palette_floor": 0.55,
    "i3_motif_floor": 0.38,
    "i3_organic_floor": 0.50,
    "i3_landmark_floor": 0.35,
    "free_roam_reachable_min": 1.0,
}
WEIGHTS = {
    "i1": {
        "mae": 0.45,
        "luma_corr": 0.20,
        "ssim": 0.25,
        "edge_iou": 0.10,
    },
    "pset": {
        "luma_hist": 0.20,
        "chroma_hist": 0.20,
        "orientation_hist": 0.15,
        "spectral_bands": 0.15,
        "detail_norm": 0.10,
        "coherence": 0.10,
        "luma_std": 0.05,
        "luma_mean": 0.05,
    },
}
CONTROL_SEEDS = {
    "frame_shuffle": 20261219,
    "grain": 20261220,
    "unsharp": 20261221,
    "palette_only": 20261222,
}
BOOTSTRAP_SAMPLES = 200
HELDOUT_BLOCK = 15
HELDOUT_MOD = 4
HELDOUT_REM = 3


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_digest(obj) -> str:
    return sha256_bytes(
        json.dumps(obj, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
    )


def clamp01(x: float) -> float:
    if not math.isfinite(x):
        return 0.0
    return max(0.0, min(1.0, float(x)))


def ratio_sim(a: float, b: float, floor: float = 1e-4) -> float:
    return clamp01(math.exp(-abs(math.log((max(b, 0.0) + floor) / (max(a, 0.0) + floor)))))


def freeze_manifest(
    label: str,
    video: Path,
    frames_dir: Path,
    out_path: Path,
    *,
    trim_start_s: float | None = None,
    world_report: Path | None = None,
    source_kind: str = "video",
) -> dict:
    if not video.exists():
        raise RuntimeError(f"missing source seed video {video}")
    if not frames_dir.exists():
        raise RuntimeError(f"missing source seed frames dir {frames_dir}")
    frame_paths = sorted(
        p
        for p in frames_dir.iterdir()
        if p.suffix.lower() in (".png", ".jpg", ".jpeg")
    )
    if len(frame_paths) < 2:
        raise RuntimeError(f"need >=2 source seed frames in {frames_dir}")
    sample_indices = sorted(
        set(np.linspace(0, len(frame_paths) - 1, min(16, len(frame_paths))).astype(int))
    )
    frame_hashes = {str(i): sha256_file(frame_paths[i]) for i in sample_indices}
    heldout = []
    train = []
    for index in range(len(frame_paths)):
        block = index // HELDOUT_BLOCK
        if block % HELDOUT_MOD == HELDOUT_REM:
            heldout.append(index)
        else:
            train.append(index)
    heldout_rule = {"block": HELDOUT_BLOCK, "mod": HELDOUT_MOD, "rem": HELDOUT_REM}
    if not heldout and len(frame_paths) >= 2:
        # Short videos: deterministic every-4th-frame holdout.
        heldout = [
            index for index in range(len(frame_paths)) if index % HELDOUT_MOD == HELDOUT_REM
        ]
        if not heldout:
            heldout = [len(frame_paths) - 1]
        train = [index for index in range(len(frame_paths)) if index not in set(heldout)]
        heldout_rule = {"fallback_frame_mod": HELDOUT_MOD, "rem": HELDOUT_REM}
    chronology = None
    regions = None
    if world_report and world_report.exists():
        try:
            wr = json.loads(world_report.read_text())
            ow = wr.get("observed_world") or wr
            chronology = ow.get("chronology")
            regions = [
                {
                    "id": r.get("id"),
                    "weight": r.get("weight"),
                    "form": r.get("form"),
                    "materials": r.get("materials"),
                }
                for r in (ow.get("regions") or [])
            ]
        except Exception:
            chronology = None
            regions = None
    manifest = {
        "schema": SCHEMA_MANIFEST,
        "label": label,
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_kind": source_kind,
        "source_video": str(video.resolve()),
        "source_video_sha256": sha256_file(video),
        "source_video_bytes": video.stat().st_size,
        "trim_start_s": trim_start_s,
        "source_frames_dir": str(frames_dir.resolve()),
        "source_frame_count": len(frame_paths),
        "source_frame_sample_sha256": frame_hashes,
        "crop_box": list(CROP_BOX),
        "crop_size": [CROP_W, CROP_H],
        "train_frames": train,
        "heldout_frames": heldout,
        "heldout_rule": heldout_rule,
        "chronology": chronology,
        "regions": regions,
        "thresholds": THRESHOLDS,
        "weights": WEIGHTS,
        "control_seeds": CONTROL_SEEDS,
        "bootstrap_samples": BOOTSTRAP_SAMPLES,
    }
    manifest["thresholds_digest"] = canonical_digest(
        {"thresholds": THRESHOLDS, "weights": WEIGHTS}
    )
    manifest["manifest_digest"] = canonical_digest(
        {k: v for k, v in manifest.items() if k not in ("manifest_digest", "created")}
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


def load_manifest(path: Path) -> dict:
    data = json.loads(path.read_text())
    if data.get("schema") != SCHEMA_MANIFEST:
        raise RuntimeError(f"{path}: not {SCHEMA_MANIFEST}")
    return data


def load_source_crops(manifest: dict) -> list[np.ndarray]:
    return sf.load_source_crops(Path(manifest["source_frames_dir"]))


def load_render_crops(render: Path) -> list[np.ndarray]:
    if render.is_dir():
        paths = sorted(
            p
            for p in render.iterdir()
            if p.suffix.lower() in (".png", ".jpg", ".jpeg")
        )
        return [sf.crop_resize_image(Image.open(p)) for p in paths]
    return sf.decode_clip_crops(render)


def load_mask_crop(path: Path) -> np.ndarray:
    image = Image.open(path).convert("L")
    w, h = image.size
    box = (w * CROP_BOX[0], h * CROP_BOX[1], w * CROP_BOX[2], h * CROP_BOX[3])
    out = image.resize((CROP_W, CROP_H), Image.Resampling.BILINEAR, box=box)
    return (np.asarray(out) >= 128).astype(np.float32)


def luma_of(rgb: np.ndarray) -> np.ndarray:
    a = rgb.astype(np.float32) / 255.0
    return 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]


def pearson(a: np.ndarray, b: np.ndarray, mask: np.ndarray | None = None) -> float:
    if mask is not None:
        m = mask > 0.5
        if int(m.sum()) < 8:
            return 0.0
        a = a[m]
        b = b[m]
    a = a.reshape(-1).astype(np.float64)
    b = b.reshape(-1).astype(np.float64)
    a = a - a.mean()
    b = b - b.mean()
    den = math.sqrt(float((a * a).sum()) * float((b * b).sum())) + 1e-12
    return float((a * b).sum() / den)


def ssim_map(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    radius = 5
    mu_a = sf.box_mean(a, radius)
    mu_b = sf.box_mean(b, radius)
    va = sf.box_mean(a * a, radius) - mu_a * mu_a
    vb = sf.box_mean(b * b, radius) - mu_b * mu_b
    cov = sf.box_mean(a * b, radius) - mu_a * mu_b
    c1 = 0.01 ** 2
    c2 = 0.03 ** 2
    return ((2 * mu_a * mu_b + c1) * (2 * cov + c2)) / (
        (mu_a * mu_a + mu_b * mu_b + c1) * (va + vb + c2) + 1e-12
    )


def edge_map(y: np.ndarray) -> np.ndarray:
    gx = np.zeros_like(y)
    gy = np.zeros_like(y)
    gx[:, :-1] = np.abs(y[:, 1:] - y[:, :-1])
    gy[:-1, :] = np.abs(y[1:, :] - y[:-1, :])
    return np.sqrt(gx * gx + gy * gy)


def edge_iou(a: np.ndarray, b: np.ndarray) -> float:
    ea = edge_map(a)
    eb = edge_map(b)
    ta = float(np.percentile(ea, 75.0))
    tb = float(np.percentile(eb, 75.0))
    ma = ea >= max(ta, 1e-6)
    mb = eb >= max(tb, 1e-6)
    union = float((ma | mb).sum())
    if union <= 0.0:
        return 0.0
    return float((ma & mb).sum()) / union


def pair_coherence(src: np.ndarray, ren: np.ndarray, mask: np.ndarray | None = None) -> dict:
    sf_a = src.astype(np.float32) / 255.0
    sf_b = ren.astype(np.float32) / 255.0
    diff = np.abs(sf_a - sf_b)
    if mask is not None:
        m = mask > 0.5
        mae = float(diff[m].mean()) if m.any() else 1.0
    else:
        mae = float(diff.mean())
    ya = luma_of(src)
    yb = luma_of(ren)
    corr = pearson(ya, yb, mask)
    ssim_map_values = ssim_map(ya, yb)
    if mask is not None and (mask > 0.5).any():
        ssim = float(ssim_map_values[mask > 0.5].mean())
    else:
        ssim = float(ssim_map_values.mean())
    iou = edge_iou(ya, yb)
    mae_sim = math.exp(-mae / 0.08)
    i1 = (
        WEIGHTS["i1"]["mae"] * clamp01(mae_sim)
        + WEIGHTS["i1"]["luma_corr"] * clamp01(corr)
        + WEIGHTS["i1"]["ssim"] * clamp01(ssim)
        + WEIGHTS["i1"]["edge_iou"] * clamp01(iou)
    )
    ms = sf.surface_metrics(src)
    mr = sf.surface_metrics(ren)
    luma_hist = sf.hist_bc(ms["luma_hist"], mr["luma_hist"])
    chroma_hist = sf.hist_bc(ms["chroma_hist"], mr["chroma_hist"])
    orientation_hist = sf.hist_bc(ms["orientation_hist"], mr["orientation_hist"])
    spectral = clamp01(1.0 - 0.5 * float(np.abs(np.asarray(ms["fft_bands"]) - np.asarray(mr["fft_bands"])).sum()))
    detail = ratio_sim(ms["detail_norm"], mr["detail_norm"], 1e-3)
    coherence = clamp01(1.0 - abs(ms["coherence"] - mr["coherence"]))
    luma_std = ratio_sim(ms["luma_std"], mr["luma_std"], 1e-3)
    luma_mean = ratio_sim(ms["luma_mean"], mr["luma_mean"], 1e-3)
    pset_parts = {
        "luma_hist": luma_hist,
        "chroma_hist": chroma_hist,
        "orientation_hist": orientation_hist,
        "spectral_bands": spectral,
        "detail_norm": detail,
        "coherence": coherence,
        "luma_std": luma_std,
        "luma_mean": luma_mean,
    }
    pset_sim = sum(WEIGHTS["pset"][k] * clamp01(v) for k, v in pset_parts.items())
    return {
        "mae": mae,
        "luma_corr": corr,
        "ssim": ssim,
        "edge_iou": iou,
        "i1_score": i1,
        "pset_similarity": pset_sim,
        "pset_parts": pset_parts,
    }


def bootstrap_ci(values: list[float], seed: int = 0, samples: int = BOOTSTRAP_SAMPLES) -> dict:
    arr = np.asarray([v for v in values if math.isfinite(v)], dtype=np.float64)
    if arr.size == 0:
        return {"mean": None, "lo": None, "hi": None, "n": 0}
    rng = np.random.default_rng(seed)
    if arr.size == 1:
        return {"mean": float(arr[0]), "lo": float(arr[0]), "hi": float(arr[0]), "n": 1}
    means = np.array(
        [float(rng.choice(arr, size=arr.size, replace=True).mean()) for _ in range(samples)]
    )
    return {
        "mean": float(arr.mean()),
        "lo": float(np.percentile(means, 2.5)),
        "hi": float(np.percentile(means, 97.5)),
        "n": int(arr.size),
    }


def adversarial_grain(crops: list[np.ndarray], seed: int) -> list[np.ndarray]:
    # Additive perturbation across the full display range: multiplicative grain
    # annihilates pure-black pixels and lets dark/pixel-art frames evade the
    # control (even an exact source passed with margin 0.0146 < 0.015).
    out = []
    for index, frame in enumerate(crops):
        rng = np.random.default_rng(seed + index * 17)
        loc = rng.random(frame.shape[:2]) < 0.01
        sign = np.where(rng.random(frame.shape[:2]) < 0.5, -1.0, 1.0)
        delta = (loc.astype(np.float32) * sign * (0.25 * 255.0))[..., None]
        out.append(
            np.clip(frame.astype(np.float32) + delta, 0, 255).astype(np.uint8)
        )
    return out


def adversarial_unsharp(crops: list[np.ndarray]) -> list[np.ndarray]:
    out = []
    for frame in crops:
        x = frame.astype(np.float32)
        blur = np.asarray(
            Image.fromarray(frame).filter(ImageFilter.GaussianBlur(0.7)),
            dtype=np.float32,
        )
        out.append(np.clip(x + 1.2 * (x - blur), 0, 255).astype(np.uint8))
    return out


def adversarial_palette(crops: list[np.ndarray]) -> list[np.ndarray]:
    out = []
    for frame in crops:
        q = (frame.astype(np.int16) // 64) * 64 + 32
        out.append(np.clip(q, 0, 255).astype(np.uint8))
    return out


def adversarial_generic(crops: list[np.ndarray]) -> list[np.ndarray]:
    return [gate.generic_closure_control(frame.shape) for frame in crops]


def adversarial_rect(crops: list[np.ndarray]) -> list[np.ndarray]:
    return [gate.rectangular_grid_control(frame) for frame in crops]


def make_pairs(
    source_crops: list[np.ndarray],
    render_crops: list[np.ndarray],
    pose_map: dict,
) -> list[dict]:
    pairs = []
    for item in pose_map.get("pairs") or []:
        si = int(item.get("source_frame", 0))
        if item.get("source_path"):
            src = sf.crop_resize_image(Image.open(item["source_path"]))
        else:
            src = source_crops[si % len(source_crops)]
        ri = int(item["render_frame"]) % len(render_crops)
        mask = None
        mask_ref = item.get("mask_path") or item.get("mask")
        if mask_ref:
            mask_path = Path(mask_ref)
            if mask_path.exists():
                mask = load_mask_crop(mask_path)
        pairs.append(
            {
                "region": int(item.get("region", -1)),
                "source_frame": si,
                "render_frame": ri,
                "heldout": bool(item.get("heldout", False)),
                "pose": item.get("pose"),
                "src": src,
                "ren": render_crops[ri],
                "mask": mask,
            }
        )
    return pairs


def score_pairs_i1(pairs: list[dict]) -> tuple[list[dict], dict]:
    rows = []
    for pair in pairs:
        metrics = pair_coherence(pair["src"], pair["ren"], pair.get("mask"))
        rows.append({"region": pair["region"], "source_frame": pair["source_frame"], **metrics})
    if not rows:
        return rows, {"status": "no_pairs"}
    mae_ci = bootstrap_ci([r["mae"] for r in rows])
    corr_ci = bootstrap_ci([r["luma_corr"] for r in rows])
    ssim_ci = bootstrap_ci([r["ssim"] for r in rows])
    iou_ci = bootstrap_ci([r["edge_iou"] for r in rows])
    score_ci = bootstrap_ci([r["i1_score"] for r in rows])
    pset_ci = bootstrap_ci([r["pset_similarity"] for r in rows])
    return rows, {
        "n_pairs": len(rows),
        "mae": mae_ci,
        "luma_corr": corr_ci,
        "ssim": ssim_ci,
        "edge_iou": iou_ci,
        "i1_score": score_ci,
        "pset_similarity": pset_ci,
    }


def evaluate_i1_i2(
    manifest: dict,
    source_crops: list[np.ndarray],
    render_crops: list[np.ndarray],
    pose_map: dict,
    *,
    closure_crops: list[np.ndarray] | None = None,
) -> tuple[dict, dict]:
    pairs = make_pairs(source_crops, render_crops, pose_map)
    rows, summary = score_pairs_i1(pairs)
    if not rows:
        pending = {"status": "pending_pose_alignment", "pass": False, "detail": "pose map has no pairs"}
        return pending, pending
    heldout = set(int(i) for i in manifest.get("heldout_frames") or [])
    # A pose map that carries explicit per-pair heldout flags is authoritative;
    # manifest frame numbers are the scan index, not the pair ordinal. Falling
    # back to the manifest set would relabel fit pairs whose ordinal collides
    # with a heldout scan index (seen on short-video Doom manifest).
    explicit_heldout = bool(pairs) and all("heldout" in p for p in pairs)
    if explicit_heldout:
        held_pairs = [p for p in pairs if bool(p.get("heldout"))]
    else:
        held_pairs = [
            p for p in pairs if p.get("heldout") or p["source_frame"] in heldout
        ]
    if len(held_pairs) < 1:
        held_pairs = pairs[-max(1, len(pairs) // 4):]
    held_rows, held_summary = score_pairs_i1(held_pairs)
    margin = THRESHOLDS["control_margin"]

    controls: dict[str, dict] = {}
    # Source frame shuffle control (same render, permuted source seed frames).
    rng = np.random.default_rng(CONTROL_SEEDS["frame_shuffle"])
    order = rng.permutation(len(source_crops))
    shuffled_pairs = [
        {**pair, "src": source_crops[int(order[pair["source_frame"]])]}
        for pair in pairs
    ]
    _, shuffled_summary = score_pairs_i1(shuffled_pairs)
    controls["frame_shuffle"] = {
        "i1_score": shuffled_summary["i1_score"]["mean"],
        "pset_similarity": shuffled_summary["pset_similarity"]["mean"],
    }
    if closure_crops:
        closure_pairs = [
            {**pair, "ren": closure_crops[pair["render_frame"] % len(closure_crops)]}
            for pair in pairs
        ]
        _, closure_summary = score_pairs_i1(closure_pairs)
        controls["closure"] = {
            "i1_score": closure_summary["i1_score"]["mean"],
            "pset_similarity": closure_summary["pset_similarity"]["mean"],
        }
    # Adversarial transforms of the candidate render: they must never beat the
    # candidate on the source-seed instruments.
    for name, fn in (
        ("grain", lambda c: adversarial_grain(c, CONTROL_SEEDS["grain"])),
        ("unsharp", adversarial_unsharp),
        ("palette_only", adversarial_palette),
        ("generic_closure", adversarial_generic),
        ("rectangular_grid", adversarial_rect),
    ):
        transformed = fn(render_crops)
        t_pairs = [
            {**pair, "ren": transformed[pair["render_frame"] % len(transformed)]}
            for pair in pairs
        ]
        _, t_summary = score_pairs_i1(t_pairs)
        controls[name] = {
            "i1_score": t_summary["i1_score"]["mean"],
            "pset_similarity": t_summary["pset_similarity"]["mean"],
        }

    matched_i1 = summary["i1_score"]["mean"]
    matched_pset = summary["pset_similarity"]["mean"]
    control_ok = True
    control_details = {}
    for name, ctl in controls.items():
        i1_margin = matched_i1 - float(ctl["i1_score"])
        pset_margin = matched_pset - float(ctl["pset_similarity"])
        max_ctl = max(float(ctl["i1_score"]), float(ctl["pset_similarity"]))
        max_match = max(matched_i1, matched_pset)
        # Primary margin on I1; pset must at least not improve under the
        # control. For near-exact observed projection, adversarial speckle
        # changes the I1 composite clearly while the distribution statistics
        # stay close to the source (pset margin small but nonnegative).
        beats = i1_margin >= margin and pset_margin >= 0.0
        if name in ("grain", "unsharp", "palette_only", "generic_closure", "rectangular_grid"):
            beats = beats and max_match > max_ctl
        control_details[name] = {
            **ctl,
            "i1_margin": i1_margin,
            "pset_margin": pset_margin,
            "rejected": bool(beats),
        }
        control_ok = control_ok and beats

    i1_pass = bool(
        summary["i1_score"]["mean"] >= THRESHOLDS["i1_score_min"]
        and summary["mae"]["mean"] <= THRESHOLDS["i1_mae_max"]
        and summary["luma_corr"]["mean"] >= THRESHOLDS["i1_luma_corr_min"]
        and summary["ssim"]["mean"] >= THRESHOLDS["i1_ssim_min"]
        and control_ok
    )
    i1 = {
        "instrument": "I1_observed_pose_seed_reconstruction",
        "status": "measured",
        "pass": i1_pass,
        "matched": {
            "n_pairs": summary["n_pairs"],
            "mae": summary["mae"],
            "luma_corr": summary["luma_corr"],
            "ssim": summary["ssim"],
            "edge_iou": summary["edge_iou"],
            "i1_score": summary["i1_score"],
            "pset_similarity": summary["pset_similarity"],
        },
        "controls": control_details,
        "controls_pass": bool(control_ok),
        "thresholds": {k: THRESHOLDS[k] for k in ("i1_score_min", "i1_mae_max", "i1_luma_corr_min", "i1_ssim_min", "control_margin")},
    }

    # I2: held-out source-seed projection + p-set conservation.
    held_controls = {}
    rng2 = np.random.default_rng(CONTROL_SEEDS["frame_shuffle"] + 1)
    order2 = rng2.permutation(len(source_crops))
    held_shuffled = [
        {**pair, "src": source_crops[int(order2[pair["source_frame"]])]}
        for pair in held_pairs
    ]
    _, held_shuf_summary = score_pairs_i1(held_shuffled)
    held_controls["frame_shuffle"] = {
        "i1_score": held_shuf_summary["i1_score"]["mean"],
        "pset_similarity": held_shuf_summary["pset_similarity"]["mean"],
    }
    held_control_ok = (
        held_summary["i1_score"]["mean"] - held_controls["frame_shuffle"]["i1_score"] >= margin
        and held_summary["pset_similarity"]["mean"] - held_controls["frame_shuffle"]["pset_similarity"] >= margin
    )
    seed_heldout = bool(pose_map.get("seed_heldout", False))
    i2_metric_pass = bool(
        held_summary["i1_score"]["mean"] >= THRESHOLDS["i2_score_min"]
        and held_summary["pset_similarity"]["mean"] >= THRESHOLDS["i2_pset_sim_min"]
        and held_control_ok
    )
    i2_pass = bool(seed_heldout and i2_metric_pass)
    i2 = {
        "instrument": "I2_heldout_projection_pset_conservation",
        "status": "measured" if seed_heldout else "pending_true_seed_holdout",
        "pass": i2_pass,
        "seed_heldout": seed_heldout,
        "observed_span_metric_pass": i2_metric_pass,
        "heldout_frames": sorted(heldout),
        "matched": {
            "n_pairs": held_summary["n_pairs"],
            "mae": held_summary["mae"],
            "luma_corr": held_summary["luma_corr"],
            "ssim": held_summary["ssim"],
            "edge_iou": held_summary["edge_iou"],
            "i1_score": held_summary["i1_score"],
            "pset_similarity": held_summary["pset_similarity"],
            "pset_parts_mean": {
                k: float(np.mean([r["pset_parts"][k] for r in held_rows]))
                for k in WEIGHTS["pset"]
            },
        },
        "controls": held_controls,
        "controls_pass": held_control_ok,
        "thresholds": {"i2_score_min": THRESHOLDS["i2_score_min"], "i2_pset_sim_min": THRESHOLDS["i2_pset_sim_min"]},
    }
    return i1, i2


def evaluate_i3(pairs: list[dict], other_pairs: list[dict] | None = None) -> dict:
    if not pairs:
        return {"instrument": "I3_order_identity_and_adversarial_controls", "status": "pending_pose_alignment", "pass": False}
    scored = gate.score_pairs([{"region": p["region"], "src": p["src"], "ren": p["ren"]} for p in pairs])
    axes = {
        k: float(scored[k])
        for k in ("palette_field", "motif_edge", "organic", "landmark_chroma", "visual_score")
    }
    # Standard identity controls using the same scorer.
    pool = [p["src"] for p in pairs]
    rng = np.random.default_rng(gate.SHUFFLE_SEED)
    order = rng.permutation(len(pool))
    shuffled = gate.score_pairs(
        [{"region": p["region"], "src": pool[int(order[i])], "ren": p["ren"]} for i, p in enumerate(pairs)]
    )
    single = gate.score_pairs([{"region": pairs[0]["region"], "src": pairs[0]["src"], "ren": pairs[0]["ren"]}])
    generic = gate.score_pairs(
        [{"region": p["region"], "src": p["src"], "ren": gate.generic_closure_control(p["ren"].shape)} for p in pairs]
    )
    rect = gate.score_pairs(
        [{"region": p["region"], "src": p["src"], "ren": gate.rectangular_grid_control(p["ren"])} for p in pairs]
    )
    margin = gate.CONTROL_MARGIN

    def control_summary(ctl_scored: dict, *, coverage: float | None = None) -> dict:
        base_axes = {k: axes[k] for k in ("palette_field", "motif_edge", "organic", "landmark_chroma")}
        drops = {k: base_axes[k] - float(ctl_scored[k]) for k in base_axes}
        margin_vis = axes["visual_score"] - float(ctl_scored["visual_score"])
        max_drop = max(drops.values(), default=0.0)
        if coverage is not None:
            fails = coverage < 0.5 or float(ctl_scored["visual_score"]) < axes["visual_score"] - margin
        else:
            fails = margin_vis >= margin or max_drop >= margin
        return {
            "visual_score": float(ctl_scored["visual_score"]),
            "margin_vs_matched": margin_vis,
            "max_axis_drop": max_drop,
            "fails": bool(fails),
        }

    controls = {
        "frame_shuffled": control_summary(shuffled),
        "single_region": control_summary(single, coverage=1.0 / max(len(pairs), 1)),
        "generic_closure": control_summary(generic),
        "rectangular_grid_only": control_summary(rect),
    }
    if other_pairs:
        cross = gate.score_pairs(
            [
                {
                    "region": p["region"],
                    "src": p["src"],
                    "ren": other_pairs[i % len(other_pairs)]["ren"],
                }
                for i, p in enumerate(pairs)
            ]
        )
        controls["other_game"] = control_summary(cross)
    control_ok = all(bool(c["fails"]) for c in controls.values())
    floors_ok = (
        axes["palette_field"] >= THRESHOLDS["i3_palette_floor"]
        and axes["motif_edge"] >= THRESHOLDS["i3_motif_floor"]
        and axes["organic"] >= THRESHOLDS["i3_organic_floor"]
        and axes["landmark_chroma"] >= THRESHOLDS["i3_landmark_floor"]
    )
    return {
        "instrument": "I3_order_identity_and_adversarial_controls",
        "status": "measured",
        "pass": bool(floors_ok and control_ok and "other_game" in controls),
        "axes": axes,
        "controls": controls,
        "floors_ok": bool(floors_ok),
        "controls_pass": bool(control_ok),
        "other_game_available": "other_game" in controls,
        "thresholds": {k: THRESHOLDS[k] for k in ("i3_palette_floor", "i3_motif_floor", "i3_organic_floor", "i3_landmark_floor", "control_margin")},
    }


def evaluate_free_roam(report_path: Path | None) -> dict:
    required = [
        "one_support",
        "clock_continuity",
        "provenance_single_channel",
        "free_look",
        "free_actions",
        "portal_traversal",
        "window_headless_parity",
        "temporal_stability",
        "continuation_coherence",
    ]
    if report_path is None or not report_path.exists():
        return {
            "instrument": "I4_free_roam_capability",
            "status": "pending_free_roam_report",
            "pass": False,
        }
    data = json.loads(report_path.read_text())
    checks = data.get("checks") or data
    coverage = float(data.get("reachable_fraction", 0.0))
    ok = (
        bool(data.get("pass", False))
        and coverage >= THRESHOLDS["free_roam_reachable_min"]
        and all(bool(checks.get(k, False)) for k in required if isinstance(checks, dict))
    )
    return {
        "instrument": "I4_free_roam_capability",
        "status": "measured",
        "pass": bool(ok),
        "reachable_fraction": coverage,
        "checks": checks if isinstance(checks, dict) else {},
        "report": str(report_path),
        "thresholds": {"free_roam_reachable_min": THRESHOLDS["free_roam_reachable_min"]},
    }


def evaluate_conformance(report_path: Path | None) -> dict:
    required = [
        "one_seed_support",
        "field_region_duality_roundtrip",
        "contact_matrix_consistent",
        "motor_groupoid_closure",
        "observer_idempotent_projection",
        "provenance_join",
        "no_observed_pages_on_inferred",
        "no_game_branches",
        "closure_max_entropy_only",
    ]
    if report_path is None or not report_path.exists():
        return {
            "instrument": "I5_holomovement_conformance",
            "status": "pending_conformance_report",
            "pass": False,
        }
    data = json.loads(report_path.read_text())
    checks = data.get("checks") or {}
    ok = bool(data.get("pass", False)) and all(bool(checks.get(k, False)) for k in required)
    return {
        "instrument": "I5_holomovement_conformance",
        "status": "measured",
        "pass": bool(ok),
        "checks": checks,
        "report": str(report_path),
    }


def evaluate_ledger(
    manifest: dict,
    render: Path | None,
    pose_map: dict | None,
    *,
    closure_render: Path | None = None,
    other_render: Path | None = None,
    other_pose_map: dict | None = None,
    other_manifest: dict | None = None,
    free_roam: Path | None = None,
    conformance: Path | None = None,
) -> dict:
    empty = {"pass": False, "status": "pending_render"}
    if render is None or not render.exists() or pose_map is None:
        i1 = i2 = {"instrument": "I1/I2", "status": "pending_render_or_pose_map", "pass": False}
        i3 = {"instrument": "I3", "status": "pending_render_or_pose_map", "pass": False}
    else:
        source_crops = load_source_crops(manifest)
        render_crops = load_render_crops(render)
        closure_crops = load_render_crops(closure_render) if closure_render and closure_render.exists() else None
        i1, i2 = evaluate_i1_i2(manifest, source_crops, render_crops, pose_map, closure_crops=closure_crops)
        pairs = make_pairs(source_crops, render_crops, pose_map)
        other_pairs = None
        if other_render and other_render.exists() and other_pose_map and other_manifest:
            other_src = load_source_crops(other_manifest)
            other_ren = load_render_crops(other_render)
            other_pairs = make_pairs(other_src, other_ren, other_pose_map)
        i3 = evaluate_i3(pairs, other_pairs=other_pairs)
    i4 = evaluate_free_roam(free_roam)
    i5 = evaluate_conformance(conformance)
    instruments = [i1, i2, i3, i4, i5]
    pass_all = all(bool(x.get("pass", False)) for x in instruments)
    ledger = {
        "schema": SCHEMA_LEDGER,
        "generated": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "label": manifest.get("label"),
        "source_seed_manifest_sha256": manifest.get("manifest_digest"),
        "thresholds_digest": manifest.get("thresholds_digest"),
        "render": str(render.resolve()) if render and render.exists() else None,
        "render_sha256": sha256_file(render) if render and render.exists() and render.is_file() else None,
        "instruments": {
            "I1": i1,
            "I2": i2,
            "I3": i3,
            "I4": i4,
            "I5": i5,
        },
        "pass": pass_all,
        "note": "Multi-axis source-seed coherence vector; no scalar promotion override.",
    }
    ledger["ledger_digest"] = canonical_digest(
        {k: v for k, v in ledger.items() if k not in ("ledger_digest", "generated")}
    )
    return ledger


def selftest() -> int:
    with tempfile.TemporaryDirectory(prefix="coherence_selftest_") as td:
        root = Path(td)
        frames = root / "source_frames"
        frames.mkdir()
        rng = np.random.default_rng(12345)
        base_colors = np.array(
            [[40, 80, 130], [160, 80, 40], [70, 140, 90], [120, 100, 150]], dtype=np.float32
        )
        sources = []
        for i in range(60):
            yy, xx = np.mgrid[0:360, 0:640]
            img = np.zeros((360, 640, 3), dtype=np.float32)
            img[:] = base_colors[i % len(base_colors)] * 0.4
            for k in range(8):
                cx = int(40 + (i * 19 + k * 71) % 520)
                cy = int(30 + (i * 13 + k * 37) % 260)
                h = 20 + (k * 7) % 60
                w = 20 + (k * 11) % 80
                col = base_colors[(k + i) % len(base_colors)]
                img[cy : cy + h, cx : cx + w] = col
            noise = rng.normal(0, 8, size=(360, 640, 1)).astype(np.float32)
            img = np.clip(img + noise, 0, 255).astype(np.uint8)
            path = frames / f"{i + 1:04d}.png"
            Image.fromarray(img).save(path)
            sources.append(img)
        video = root / "source.mp4"
        video.write_bytes(b"source-seed-selftest")
        manifest_path = root / "manifest.json"
        manifest = freeze_manifest("selftest", video, frames, manifest_path)
        manifest["label"] = "selftest"
        # True candidate: source with low-amplitude sensor noise.
        rng2 = np.random.default_rng(777)
        true_frames = [
            np.clip(s.astype(np.float32) + rng2.normal(0, 1.0, size=s.shape), 0, 255).astype(np.uint8)
            for s in sources
        ]
        for i, frame in enumerate(true_frames):
            Image.fromarray(frame).save(root / f"true_{i:04d}.png")
        true_dir = root / "true"
        true_dir.mkdir()
        for i, frame in enumerate(true_frames):
            Image.fromarray(frame).save(true_dir / f"{i:04d}.png")
        pose_map = {
            "schema": SCHEMA_POSE_MAP,
            "seed_heldout": True,
            "pairs": [{"source_frame": i, "render_frame": i, "region": i % 4} for i in range(60)],
        }
        # Other-world candidate: distinct palette/structure.
        other_frames = []
        other_dir = root / "other"
        other_dir.mkdir()
        for i in range(60):
            yy, xx = np.mgrid[0:360, 0:640]
            img = np.zeros((360, 640, 3), dtype=np.uint8)
            img[:] = [20, 120, 140]
            img[::24, :, :] = [200, 50, 50]
            img[:, ::31, :] = [220, 200, 60]
            Image.fromarray(img).save(other_dir / f"{i:04d}.png")
            other_frames.append(img)
        # Synthetic passthrough free-roam and conformance reports.
        fr_path = root / "free_roam.json"
        fr_path.write_text(
            json.dumps(
                {
                    "pass": True,
                    "reachable_fraction": 1.0,
                    "checks": {
                        k: True
                        for k in (
                            "one_support",
                            "clock_continuity",
                            "provenance_single_channel",
                            "free_look",
                            "free_actions",
                            "portal_traversal",
                            "window_headless_parity",
                            "temporal_stability",
                            "continuation_coherence",
                        )
                    },
                }
            )
        )
        conf_path = root / "conformance.json"
        conf_path.write_text(
            json.dumps(
                {
                    "pass": True,
                    "checks": {
                        k: True
                        for k in (
                            "one_seed_support",
                            "field_region_duality_roundtrip",
                            "contact_matrix_consistent",
                            "motor_groupoid_closure",
                            "observer_idempotent_projection",
                            "provenance_join",
                            "no_observed_pages_on_inferred",
                            "no_game_branches",
                            "closure_max_entropy_only",
                        )
                    },
                }
            )
        )
        ledger = evaluate_ledger(
            manifest,
            true_dir,
            pose_map,
            other_render=other_dir,
            other_pose_map=pose_map,
            other_manifest=manifest,
            free_roam=fr_path,
            conformance=conf_path,
        )
        controls = {}
        source_crops = load_source_crops(manifest)
        true_crops = load_render_crops(true_dir)
        for name, fn in (
            ("grain", lambda c: adversarial_grain(c, CONTROL_SEEDS["grain"])),
            ("unsharp", adversarial_unsharp),
            ("palette_only", adversarial_palette),
            ("generic_closure", adversarial_generic),
            ("rectangular_grid", adversarial_rect),
        ):
            transf = fn(true_crops)
            i1_bad, i2_bad = evaluate_i1_i2(manifest, source_crops, transf, pose_map)
            controls[name] = {
                "i1_score": i1_bad["matched"]["i1_score"]["mean"],
                "pset_similarity": i1_bad["matched"]["pset_similarity"]["mean"],
                "i1_pass": i1_bad["pass"],
                "i2_pass": i2_bad["pass"],
            }
        shuffle_crops = [true_crops[(i + 3) % len(true_crops)] for i in range(len(true_crops))]
        i1_sh, i2_sh = evaluate_i1_i2(manifest, source_crops, shuffle_crops, pose_map)
        controls["shuffle"] = {
            "i1_score": i1_sh["matched"]["i1_score"]["mean"],
            "pset_similarity": i1_sh["matched"]["pset_similarity"]["mean"],
            "i1_pass": i1_sh["pass"],
            "i2_pass": i2_sh["pass"],
        }
        ledger2 = evaluate_ledger(
            manifest,
            true_dir,
            pose_map,
            other_render=other_dir,
            other_pose_map=pose_map,
            other_manifest=manifest,
            free_roam=fr_path,
            conformance=conf_path,
        )
        checks = []
        def check(label, ok, detail=""):
            checks.append({"label": label, "ok": bool(ok), "detail": detail})
        check("manifest freeze deterministic", manifest["manifest_digest"] == load_manifest(manifest_path)["manifest_digest"])
        check("heldout split non-empty", len(manifest["heldout_frames"]) > 0 and len(manifest["train_frames"]) > 0)
        check("true candidate passes full panel", ledger["pass"], json.dumps({k: v.get("pass") for k, v in ledger["instruments"].items()}))
        check("I1 matched beats all adversarial controls", ledger["instruments"]["I1"]["controls_pass"], json.dumps({k: round(v["i1_margin"], 3) for k, v in ledger["instruments"]["I1"]["controls"].items()}))
        check("I2 heldout controls pass", ledger["instruments"]["I2"]["controls_pass"])
        matched_i1 = ledger["instruments"]["I1"]["matched"]["i1_score"]["mean"]
        check(
            "adversarial transforms never beat matched I1 score",
            all(c["i1_score"] <= matched_i1 - THRESHOLDS["control_margin"] for name, c in controls.items() if name != "shuffle"),
            json.dumps({k: round(v["i1_score"], 3) for k, v in controls.items()}),
        )
        check("shuffled render does not pass I1/I2", not controls["shuffle"]["i1_pass"] and not controls["shuffle"]["i2_pass"])
        check("ledger deterministic digest", ledger["ledger_digest"] == ledger2["ledger_digest"])
        check("grain does not beat source-seed score", ledger["instruments"]["I1"]["matched"]["i1_score"]["mean"] > controls["grain"]["i1_score"])
        check("unsharp does not beat source-seed score", ledger["instruments"]["I1"]["matched"]["i1_score"]["mean"] > controls["unsharp"]["i1_score"])
        ok = all(c["ok"] for c in checks)
        print(json.dumps({"selftest": "pass" if ok else "fail", "checks": checks}, indent=2))
        return 0 if ok else 1


def cmd_freeze(args: argparse.Namespace) -> int:
    out = Path(args.out) if args.out else DEFAULT_MANIFEST_DIR / args.label / "manifest.json"
    trim = args.trim_start
    if trim is None:
        source_manifest = ROOT / "sources" / "manifest.json"
        if source_manifest.exists():
            try:
                for item in json.loads(source_manifest.read_text()):
                    if item.get("file") == args.video or Path(item.get("file", "")).name == Path(args.video).name:
                        trim = item.get("trim_start_s")
                        break
            except Exception:
                pass
    manifest = freeze_manifest(
        args.label,
        Path(args.video),
        Path(args.frames_dir),
        out,
        trim_start_s=trim,
        world_report=Path(args.world_report) if args.world_report else None,
    )
    print(json.dumps({"manifest": str(out), "manifest_digest": manifest["manifest_digest"], "frames": manifest["source_frame_count"], "heldout": len(manifest["heldout_frames"])}, indent=2))
    return 0


def cmd_eval(args: argparse.Namespace) -> int:
    manifest = load_manifest(Path(args.manifest))
    pose_map = None
    if args.pose_map:
        pose_map = json.loads(Path(args.pose_map).read_text())
        if pose_map.get("schema") not in (None, SCHEMA_POSE_MAP):
            raise RuntimeError(f"{args.pose_map}: not {SCHEMA_POSE_MAP}")
    other_manifest = load_manifest(Path(args.other_manifest)) if args.other_manifest else None
    other_pose = json.loads(Path(args.other_pose_map).read_text()) if args.other_pose_map else None
    ledger = evaluate_ledger(
        manifest,
        Path(args.render) if args.render else None,
        pose_map,
        closure_render=Path(args.closure_render) if args.closure_render else None,
        other_render=Path(args.other_render) if args.other_render else None,
        other_pose_map=other_pose,
        other_manifest=other_manifest,
        free_roam=Path(args.free_roam) if args.free_roam else None,
        conformance=Path(args.conformance) if args.conformance else None,
    )
    out = Path(args.out) if args.out else DEFAULT_LEDGER_DIR / f"{manifest['label']}_ledger.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(ledger, indent=2) + "\n")
    print(json.dumps({"ledger": str(out), "pass": ledger["pass"], "instruments": {k: v.get("pass") for k, v in ledger["instruments"].items()}, "ledger_digest": ledger["ledger_digest"]}, indent=2))
    return 0 if ledger["pass"] else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    p_freeze = sub.add_parser("freeze")
    p_freeze.add_argument("--label", required=True)
    p_freeze.add_argument("--video", required=True)
    p_freeze.add_argument("--frames-dir", required=True)
    p_freeze.add_argument("--world-report", default="")
    p_freeze.add_argument("--trim-start", type=float, default=None)
    p_freeze.add_argument("--out", default="")
    p_freeze.set_defaults(func=cmd_freeze)
    p_eval = sub.add_parser("eval")
    p_eval.add_argument("--manifest", required=True)
    p_eval.add_argument("--render", default="")
    p_eval.add_argument("--pose-map", default="")
    p_eval.add_argument("--closure-render", default="")
    p_eval.add_argument("--other-render", default="")
    p_eval.add_argument("--other-pose-map", default="")
    p_eval.add_argument("--other-manifest", default="")
    p_eval.add_argument("--free-roam", default="")
    p_eval.add_argument("--conformance", default="")
    p_eval.add_argument("--out", default="")
    p_eval.set_defaults(func=cmd_eval)
    p_self = sub.add_parser("selftest")
    p_self.set_defaults(func=lambda _args: selftest())
    args = parser.parse_args()
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
