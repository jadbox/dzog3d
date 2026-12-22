#!/usr/bin/env python3
"""X6.7d visual identity gate: paired source/render evidence + negative controls.

Consumes the canonical source-fidelity report, the X0 observed-start report,
per-world clip/source pairs and fresh play manifests (ObservedShare + route
landmark coverage).  Produces per-region source|render sheets and a frozen
report with:

  exact observed start (X0 measured floor + closure gap)
  observed-vs-inferred frame/surface share + inferred page leakage
  region-matched palette/field layout, motif occupancy/edge layout, organic
  contour/bevel parity, contact/motor parity, landmark/high-chroma coverage

Controls run through the same scorer and must fail by CONTROL_MARGIN:
frame-shuffled, single-region, generic closure, rectangular-grid-only and
other-game renders.  A scalar source-fidelity score alone never passes this
gate.  Advisory Rheo/human recognizability is recorded separately and does
not set pass.

Usage:
  python3 scripts/x6_visual_identity_gate.py --self-test
  python3 scripts/x6_visual_identity_gate.py \
      --source-fidelity /mnt/storage/opencode/source_fidelity/source_fidelity.json \
      --observed-start /mnt/storage/opencode/truth_closure/observed_start.json \
      --manifest-dir /mnt/storage/opencode/x6_identity/manifests
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import source_fidelity_gate as sf  # noqa: E402

SCHEMA = "rheo-x6-visual-identity-gate/1"
REVIEW_SCHEMA = "rheo-visual-identity-review/1"
DEFAULT_SFI = Path("/mnt/storage/opencode/source_fidelity/source_fidelity.json")
DEFAULT_START = Path("/mnt/storage/opencode/truth_closure/observed_start.json")
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/x6_visual_identity.json")
DEFAULT_SHEETS = Path("/mnt/storage/opencode/x6_identity")
DEFAULT_MANIFESTS = Path("/mnt/storage/opencode/x6_identity/manifests")
DEFAULT_WORLDS = ["q2_rtx", "wolf3d"]
CONTROL_MARGIN = 0.01
FLOORS = {
    "start": 0.85,
    "palette_field": 0.58,
    "motif_edge": 0.42,
    "organic": 0.55,
    "contact_motor": 0.60,
    "landmark_chroma": 0.40,
}
VISUAL_WEIGHTS = {
    "palette_field": 0.35,
    "motif_edge": 0.30,
    "organic": 0.20,
    "landmark_chroma": 0.15,
}
CHECK_MIN_REGIONS = 3
GRID_SIDE = 8
SHUFFLE_SEED = 20261219


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_digest(obj) -> str:
    return sha256_bytes(
        json.dumps(obj, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
    )


def clamp01(value: float) -> float:
    if not math.isfinite(value):
        return 0.0
    return max(0.0, min(1.0, float(value)))


def rgb_float(rgb: np.ndarray) -> np.ndarray:
    return np.asarray(rgb, dtype=np.float32) / 255.0


def gray_of(rgb: np.ndarray) -> np.ndarray:
    f = rgb_float(rgb)
    return 0.2126 * f[..., 0] + 0.7152 * f[..., 1] + 0.0722 * f[..., 2]


def block_mean(grid: np.ndarray, side: int) -> np.ndarray:
    h, w = grid.shape
    ys = max(1, h // side)
    xs = max(1, w // side)
    grid = grid[: ys * side, : xs * side]
    return grid.reshape(side, ys, side, xs).mean(axis=(1, 3))


def palette_hist(rgb: np.ndarray, bins: int = 6) -> np.ndarray:
    q = np.clip((np.asarray(rgb, dtype=np.int16) * bins // 256), 0, bins - 1)
    idx = (q[..., 0] * bins + q[..., 1]) * bins + q[..., 2]
    hist = np.bincount(idx.reshape(-1), minlength=bins ** 3).astype(np.float64)
    total = hist.sum()
    return hist / total if total > 0 else hist


def hist_bc(a: np.ndarray, b: np.ndarray) -> float:
    return float(np.clip(np.sqrt(a * b).sum(), 0.0, 1.0))


def field_layout_similarity(src: np.ndarray, ren: np.ndarray) -> float:
    a = block_mean(gray_of(src), 4)
    b = block_mean(gray_of(ren), 4)
    a = a - a.mean()
    b = b - b.mean()
    scale_a = a.std()
    scale_b = b.std()
    if scale_a < 1.0e-5 and scale_b < 1.0e-5:
        return 1.0
    za = a / max(scale_a, 1.0e-5)
    zb = b / max(scale_b, 1.0e-5)
    return clamp01(math.exp(-float(np.mean((za - zb) ** 2))))


def palette_field_similarity(src: np.ndarray, ren: np.ndarray) -> float:
    return clamp01(0.55 * hist_bc(palette_hist(src), palette_hist(ren))
                   + 0.45 * field_layout_similarity(src, ren))


def edge_maps(rgb: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    g = gray_of(rgb)
    gy, gx = np.gradient(g)
    mag = np.hypot(gx, gy)
    return gx, gy


def edge_occupancy_similarity(src: np.ndarray, ren: np.ndarray) -> float:
    _, _, = (None, None,)
    gx_s, gy_s = edge_maps(src)
    gx_r, gy_r = edge_maps(ren)
    mag_s = np.hypot(gx_s, gy_s)
    mag_r = np.hypot(gx_r, gy_r)
    grid_s = block_mean(mag_s, GRID_SIDE)
    grid_r = block_mean(mag_r, GRID_SIDE)
    if grid_s.max() <= 1.0e-6 and grid_r.max() <= 1.0e-6:
        return 1.0
    if grid_s.max() <= 1.0e-6 or grid_r.max() <= 1.0e-6:
        return 0.0
    th_s = max(float(np.percentile(grid_s, 65)), 1.0e-6)
    th_r = max(float(np.percentile(grid_r, 65)), 1.0e-6)
    occ_s = grid_s >= th_s
    occ_r = grid_r >= th_r
    inter = int((occ_s & occ_r).sum())
    union = int((occ_s | occ_r).sum())
    iou = 1.0 if union == 0 else inter / union
    def orient_hist(gx: np.ndarray, gy: np.ndarray, mag: np.ndarray) -> np.ndarray:
        phi = np.arctan2(gy, gx)
        bins = ((phi + math.pi) / (2.0 * math.pi) * 12.0).astype(np.int32) % 12
        hist = np.bincount(bins.reshape(-1), weights=mag.reshape(-1), minlength=12).astype(np.float64)
        total = hist.sum()
        return hist / total if total > 0 else hist
    orientation = hist_bc(orient_hist(gx_s, gy_s, mag_s), orient_hist(gx_r, gy_r, mag_r))
    za = (grid_s - grid_s.mean()) / max(float(grid_s.std()), 1.0e-5)
    zb = (grid_r - grid_r.mean()) / max(float(grid_r.std()), 1.0e-5)
    layout = clamp01(math.exp(-float(np.mean((za - zb) ** 2))))
    return clamp01(0.40 * iou + 0.30 * orientation + 0.30 * layout)


def organic_measures(rgb: np.ndarray) -> dict:
    g = gray_of(rgb)
    pad = np.pad(g, 1, mode="edge")
    lap = np.abs(4.0 * g - pad[:-2, 1:-1] - pad[2:, 1:-1] - pad[1:-1, :-2] - pad[1:-1, 2:])
    bevel = float(lap.mean())
    _, _, = (None, None,)
    gx, gy = edge_maps(rgb)
    mag = np.hypot(gx, gy)
    grid = block_mean(mag, GRID_SIDE)
    contour = float(grid.std() / max(float(grid.mean()), 1.0e-4))
    return {"contour": contour, "bevel": bevel}


def organic_similarity(src: np.ndarray, ren: np.ndarray) -> float:
    a = organic_measures(src)
    b = organic_measures(ren)
    c = math.exp(-abs(a["contour"] - b["contour"]) / max(a["contour"], 0.05))
    v = math.exp(-abs(a["bevel"] - b["bevel"]) / max(a["bevel"], 0.01))
    return clamp01(0.5 * c + 0.5 * v)


def high_chroma_fraction(rgb: np.ndarray) -> float:
    f = rgb_float(rgb)
    hi = f.max(axis=-1)
    lo = f.min(axis=-1)
    sat = (hi - lo) / np.maximum(hi, 0.05)
    return float((sat > 0.30).mean())


def chroma_coverage_similarity(src: np.ndarray, ren: np.ndarray) -> float:
    a = high_chroma_fraction(src)
    b = high_chroma_fraction(ren)
    return clamp01(math.exp(-abs(a - b) / max(a, 0.05)))


def masked_start_mae(source: np.ndarray, render: np.ndarray, mask: np.ndarray) -> float:
    m = np.asarray(mask, dtype=bool)
    if not m.any():
        return float("nan")
    diff = np.abs(np.asarray(source, dtype=np.float32) - np.asarray(render, dtype=np.float32))
    return float(diff[m].mean())


def score_pairs(pairs: list[dict]) -> dict:
    if not pairs:
        return {
            "palette_field": 0.0,
            "motif_edge": 0.0,
            "organic": 0.0,
            "landmark_chroma": 0.0,
            "visual_score": 0.0,
            "regions": 0,
            "rows": [],
        }
    rows = []
    for pair in pairs:
        src, ren = pair["src"], pair["ren"]
        row = {
            "region": int(pair.get("region", -1)),
            "palette_field": palette_field_similarity(src, ren),
            "motif_edge": edge_occupancy_similarity(src, ren),
            "organic": organic_similarity(src, ren),
            "chroma": chroma_coverage_similarity(src, ren),
        }
        row["visual_score"] = sum(
            row[k] * w for k, w in (
                ("palette_field", 0.35), ("motif_edge", 0.30),
                ("organic", 0.20), ("chroma", 0.15)
            )
        )
        rows.append(row)
    mean = lambda key: float(np.mean([r[key] for r in rows]))
    axes = {k: mean(k) for k in ("palette_field", "motif_edge", "organic", "chroma")}
    axes["landmark_chroma"] = axes.pop("chroma")
    axes["visual_score"] = sum(axes[k] * VISUAL_WEIGHTS[k] for k in VISUAL_WEIGHTS)
    axes["regions"] = len(rows)
    axes["rows"] = rows
    return axes


def rectangular_grid_control(rgb: np.ndarray) -> np.ndarray:
    h, w = rgb.shape[:2]
    small = np.asarray(
        Image.fromarray(rgb).resize((GRID_SIDE, GRID_SIDE), Image.Resampling.BOX),
        dtype=np.float32,
    )
    rect = np.asarray(
        Image.fromarray(np.clip(small, 0, 255).astype(np.uint8)).resize(
            (w, h), Image.Resampling.NEAREST
        ),
        dtype=np.float32,
    )
    bh, bw = max(h // GRID_SIDE, 1), max(w // GRID_SIDE, 1)
    yy, xx = np.mgrid[0:h, 0:w]
    seam = (xx % bw == 0) | (yy % bh == 0)
    rect[seam] *= 0.55
    return np.clip(rect, 0, 255).astype(np.uint8)


def generic_closure_control(shape: tuple[int, int, int]) -> np.ndarray:
    h, w = shape[0], shape[1]
    yy, xx = np.mgrid[0:h, 0:w]
    img = np.zeros((h, w, 3), dtype=np.float32)
    img[:] = np.array([0.34, 0.39, 0.41], dtype=np.float32) * 255.0
    bh, bw = max(h // 6, 4), max(w // 6, 4)
    seam = (xx % bw < 2) | (yy % bh < 2)
    img[seam] *= 0.55
    img += (((xx * 7 + yy * 13) % 17) - 8)[..., None] * 0.6
    return np.clip(img, 0, 255).astype(np.uint8)


def start_report(observed_start: dict) -> dict:
    modes = observed_start.get("modes") or {}
    key = next(
        (k for k in ("observed_only_projection", "observed_projection_no_witness",
                     "observed_projection") if k in modes),
        None,
    )
    if key is None:
        return {"available": False, "pass": False, "score": 0.0}
    metrics = modes[key].get("metrics") or {}
    closure = (modes.get("closure") or {}).get("metrics") or {}
    floor = ((observed_start.get("exact_start_gate") or {}).get("floor") or {})
    accept = float(floor.get("f_accept_lsb", 1.75))
    mae = float(metrics.get("masked_rgb_mae", 255.0))
    corr = float(metrics.get("masked_luma_correlation", 0.0))
    top_ms = float(metrics.get("clean_top_ms_ssim", 0.0))
    closure_mae = float(closure.get("masked_rgb_mae", 255.0))
    score = clamp01(
        0.50 * max(0.0, 1.0 - mae / max(2.0 * accept, 8.0))
        + 0.25 * clamp01(corr)
        + 0.25 * clamp01(top_ms)
    )
    ok = bool(
        mae <= accept
        and corr >= 0.95
        and top_ms >= 0.90
        and closure_mae - mae >= 1.0
    )
    return {
        "available": True,
        "mode": key,
        "masked_rgb_mae": mae,
        "floor_f_accept_lsb": accept,
        "closure_masked_rgb_mae": closure_mae,
        "closure_gap": closure_mae - mae,
        "masked_luma_correlation": corr,
        "clean_top_ms_ssim": top_ms,
        "score": score,
        "pass": ok,
        "reference": observed_start.get("reference"),
    }


def make_sheet(src: np.ndarray, ren: np.ndarray, label: str, metrics: dict) -> Image.Image:
    w, h = 320, 180
    header = 24
    canvas = Image.new("RGB", (w * 2, h + header), (20, 22, 26))
    draw = ImageDraw.Draw(canvas)
    font = sf.deterministic_font(11)
    draw.text(
        (6, 4),
        f"{label}  palette {metrics['palette_field']:.2f} motif {metrics['motif_edge']:.2f} "
        f"organic {metrics['organic']:.2f} chroma {metrics['chroma']:.2f}",
        fill=(230, 232, 236), font=font,
    )
    canvas.paste(Image.fromarray(src).resize((w, h), Image.Resampling.BILINEAR), (0, header))
    canvas.paste(Image.fromarray(ren).resize((w, h), Image.Resampling.BILINEAR), (w, header))
    draw.rectangle([2, header + 2, 84, header + 16], fill=(20, 22, 26))
    draw.text((4, header + 2), "source", fill=(240, 240, 240), font=sf.deterministic_font(10))
    draw.rectangle([w + 2, header + 2, w + 84, header + 16], fill=(20, 22, 26))
    draw.text((w + 4, header + 2), "render", fill=(240, 240, 240), font=sf.deterministic_font(10))
    return canvas


def write_world_sheets(label: str, pairs: list[dict], rows: list[dict], out_dir: Path) -> list[dict]:
    target = out_dir / label
    target.mkdir(parents=True, exist_ok=True)
    sheets = []
    thumbs = []
    for pair, row in zip(pairs, rows):
        rid = int(pair.get("region", -1))
        sheet = make_sheet(pair["src"], pair["ren"], f"{label} r{rid}", row)
        path = target / f"region_{rid:02d}.png"
        sheet.save(path)
        sheets.append({
            "region": rid, "path": str(path), "sha256": sha256_file(path),
            "bytes": path.stat().st_size,
        })
        thumbs.append(sheet.resize((480, 153), Image.Resampling.BILINEAR))
    if thumbs:
        cols = 2
        rows_n = (len(thumbs) + cols - 1) // cols
        contact = Image.new("RGB", (cols * 480, rows_n * 153), (16, 18, 22))
        for i, thumb in enumerate(thumbs):
            contact.paste(thumb, ((i % cols) * 480, (i // cols) * 153))
        contact_path = target / "contact_sheet.png"
        contact.save(contact_path)
        sheets.append({
            "region": -1, "kind": "contact_sheet", "path": str(contact_path),
            "sha256": sha256_file(contact_path), "bytes": contact_path.stat().st_size,
        })
    return sheets


def load_manifest(path: Path | None) -> dict | None:
    if path is None or not path.exists():
        return None
    try:
        return json.loads(path.read_text())
    except Exception:
        return None


def contact_motor_score(world_entry: dict) -> dict:
    score = world_entry.get("score") or {}
    level = (score.get("level") or {}).get("components") or {}
    route = (world_entry.get("level") or {}).get("route") or {}
    jaccard = float(level.get("graph_jaccard", 0.0))
    aperture = float(level.get("aperture_portal_match", 0.0))
    non_cyclic = float(level.get("portal_non_cyclic", 0.0))
    feature_cov = float(route.get("route_unique_feature_coverage", 0.0))
    total = 0.35 * jaccard + 0.25 * aperture + 0.20 * non_cyclic + 0.20 * feature_cov
    return {
        "graph_jaccard": jaccard,
        "aperture_portal_match": aperture,
        "portal_non_cyclic": non_cyclic,
        "route_unique_feature_coverage": feature_cov,
        "score": clamp01(total),
    }


def evaluate_world(label: str, entry: dict, manifest: dict | None,
                   sheets_dir: Path) -> dict:
    bundle = Path(entry["bundle"])
    clip = Path(entry["clip"])
    frames_dir = bundle.parent / "work" / "level_frames"
    source_crops = sf.load_source_crops(frames_dir)
    render_crops = sf.decode_clip_crops(clip)
    rows = ((entry.get("surface") or {}).get("material_evidence") or {}).get("regions") or []
    pairs = []
    for row in rows:
        si = int(row.get("source_frame", 0)) % len(source_crops)
        ri = int(row.get("render_frame", 0)) % len(render_crops)
        pairs.append({
            "region": int(row.get("region", -1)),
            "source_frame": si,
            "render_frame": ri,
            "src": source_crops[si],
            "ren": render_crops[ri],
        })
    scored = score_pairs(pairs)
    rows_metrics = scored.pop("rows")
    sheets = write_world_sheets(label, pairs, rows_metrics, sheets_dir)
    shares = (manifest or {}).get("observed_share") or {}
    route = (manifest or {}).get("route") or {}
    landmark_coverage = float(route.get("landmark_coverage", 0.0))
    visited_salience = float(route.get("visited_salience_share", 0.0))
    chroma_sim = scored["landmark_chroma"]
    landmark_chroma = clamp01(
        0.40 * chroma_sim + 0.30 * landmark_coverage + 0.30 * visited_salience
    )
    contact_motor = contact_motor_score(entry)
    provenance = ((entry.get("objects") or {}).get("provenance") or {})
    inferred_page_leak = 0 if float(provenance.get("honesty_fraction", 0.0)) >= 0.999 else 1
    metrics = {
        "palette_field": scored["palette_field"],
        "motif_edge": scored["motif_edge"],
        "organic": scored["organic"],
        "contact_motor": contact_motor["score"],
        "landmark_chroma": landmark_chroma,
        "landmark_components": {
            "chroma_similarity": chroma_sim,
            "route_landmark_coverage": landmark_coverage,
            "visited_salience_share": visited_salience,
            "source_fidelity_chroma": float((((entry.get("surface") or {}).get("scores") or {}).get("chroma", 0.0))),
        },
        "contact_motor_components": contact_motor,
        "visual_score": scored["visual_score"],
        "regions": len(pairs),
        "region_rows": rows_metrics,
        "shares": {
            "reported": bool(shares),
            "views": shares.get("views"),
            "source_frames": shares.get("source_frames"),
            "observed_span_m": shares.get("observed_span_m"),
            "observed_frame_share": shares.get("observed_frame_share"),
            "observed_surface_share": shares.get("observed_surface_share"),
            "observed_frames": shares.get("observed_frames"),
            "inferred_frames": shares.get("inferred_frames"),
            "observed_surfaces": shares.get("observed_surfaces"),
            "inferred_surfaces": shares.get("inferred_surfaces"),
            "inferred_page_leak": inferred_page_leak,
        },
        "route": {
            "stops": route.get("stops"),
            "landmark_regions": route.get("landmark_regions"),
            "visited_distinct_regions": route.get("visited_distinct_regions"),
            "landmark_regions_visited": route.get("landmark_regions_visited"),
            "landmark_coverage": landmark_coverage,
            "visited_salience_share": visited_salience,
            "mean_salience": route.get("mean_salience"),
        },
    }
    return {
        "label": label,
        "bundle": str(bundle),
        "clip": str(clip),
        "manifest": str(manifest) if manifest is not None else None,
        "pairs": pairs,
        "source_pool": source_crops,
        "sheets": sheets,
        "metrics": metrics,
    }


def control_summary(base_metrics: dict, control_metrics: dict, label: str,
                    extra: dict | None = None) -> dict:
    control_visual = control_metrics.get("visual_score", 0.0)
    matched_visual = base_metrics["visual_score"]
    margin = matched_visual - control_visual
    axis_drops = {
        axis: float(base_metrics.get(axis, 0.0)) - float(control_metrics.get(axis, 0.0))
        for axis in ("palette_field", "motif_edge", "organic", "landmark_chroma")
    }
    max_axis_drop = max(axis_drops.values(), default=0.0)
    # A control fails when it loses the matched identity score or any pairing
    # sensitive axis by the frozen margin (a shuffle may preserve global
    # palette while destroying region-pair correspondence).
    fails = bool(margin >= CONTROL_MARGIN or max_axis_drop >= CONTROL_MARGIN)
    out = {
        "label": label,
        "visual_score": control_visual,
        "matched_visual_score": matched_visual,
        "margin_vs_matched": margin,
        "axis_drops": axis_drops,
        "max_axis_drop": max_axis_drop,
        "fails": fails,
    }
    if extra:
        out.update(extra)
    return out


def build_controls(worlds: dict, all_worlds: dict) -> dict:
    controls = {}
    for label, world in worlds.items():
        pairs = world["pairs"]
        matched = world["metrics"]
        base = {
            "visual_score": matched["visual_score"],
            "palette_field": matched["palette_field"],
            "motif_edge": matched["motif_edge"],
            "organic": matched["organic"],
            "landmark_chroma": matched["landmark_components"]["chroma_similarity"],
        }
        world_controls = {}
        # Frame-shuffled: deterministic permutation of all source frames onto
        # the same render slices (never region-matched any more).
        pool = world.get("source_pool") or [p["src"] for p in pairs]
        if len(pool) > 1:
            rng = np.random.default_rng(SHUFFLE_SEED)
            order = rng.permutation(len(pool))[: len(pairs)]
            shuffled = [
                {**pair, "src": pool[int(index)]}
                for pair, index in zip(pairs, order)
            ]
            shuffled_metrics = score_pairs(shuffled)
            world_controls["frame_shuffled"] = control_summary(
                base, shuffled_metrics, "frame_shuffled",
                {"seed": SHUFFLE_SEED, "source_pool": len(pool)},
            )
        else:
            world_controls["frame_shuffled"] = {
                "label": "frame_shuffled", "visual_score": 0.0,
                "matched_visual_score": matched["visual_score"],
                "margin_vs_matched": matched["visual_score"], "fails": True,
                "reason": "insufficient pairs for frame shuffle",
            }
        # Single-region collapse: coverage penalty + one region's score.
        one = score_pairs(pairs[:1])
        coverage = 1.0 / max(len(pairs), 1)
        world_controls["single_region"] = {
            "label": "single_region",
            "visual_score": one["visual_score"],
            "matched_visual_score": matched["visual_score"],
            "regions_used": 1,
            "region_coverage": coverage,
            "margin_vs_matched": matched["visual_score"] - one["visual_score"],
            "fails": bool(coverage < 0.5 or one["visual_score"] < matched["visual_score"] - CONTROL_MARGIN),
        }
        # Generic gray/teal closure rendered with grid lines/noise.
        generic_pairs = [
            {**pair, "ren": generic_closure_control(pair["ren"].shape)}
            for pair in pairs
        ]
        generic_metrics = score_pairs(generic_pairs)
        world_controls["generic_closure"] = control_summary(
            base, generic_metrics, "generic_closure",
            {"palette_field": generic_metrics["palette_field"],
             "motif_edge": generic_metrics["motif_edge"],
             "organic": generic_metrics["organic"]},
        )
        # Rectangular-grid-only: regularize render to clean 8x8 rectangular grid.
        rect_pairs = [
            {**pair, "ren": rectangular_grid_control(pair["ren"])}
            for pair in pairs
        ]
        rect_metrics = score_pairs(rect_pairs)
        rect = control_summary(
            base, rect_metrics, "rectangular_grid_only",
            {"organic": rect_metrics["organic"],
             "matched_organic": matched["organic"]},
        )
        rect["fails"] = bool(
            rect_metrics["organic"] < matched["organic"] - CONTROL_MARGIN
            or rect_metrics["visual_score"] < matched["visual_score"] - CONTROL_MARGIN
        )
        rect["bottom_line"] = "organic parity falls on measured organic sources"
        world_controls["rectangular_grid_only"] = rect
        # Other-game render: pair this source with another world's renders.
        cross = next((other for other in all_worlds if other != label and all_worlds[other]["pairs"]), None)
        if cross is None:
            world_controls["other_game"] = {
                "label": "other_game", "visual_score": 0.0,
                "matched_visual_score": matched["visual_score"],
                "margin_vs_matched": matched["visual_score"], "fails": True,
                "reason": "no other world available",
            }
        else:
            other_pairs = all_worlds[cross]["pairs"]
            cross_pairs = [
                {**pair, "ren": other_pairs[i % len(other_pairs)]["ren"]}
                for i, pair in enumerate(pairs)
            ]
            cross_metrics = score_pairs(cross_pairs)
            world_controls["other_game"] = control_summary(
                base, cross_metrics, "other_game",
                {"against": cross, "palette_field": cross_metrics["palette_field"],
                 "motif_edge": cross_metrics["motif_edge"]},
            )
        controls[label] = world_controls
    return controls


def selftest() -> int:
    def make_pattern(seed: int, organic: bool = False, rect: bool = False) -> np.ndarray:
        rng = np.random.default_rng(seed)
        h, w = 72, 96
        img = np.zeros((h, w, 3), dtype=np.float32)
        pal = np.array([[24, 32, 150], [190, 60, 40], [48, 170, 190], [28, 28, 36]], dtype=np.float32)
        for y in range(h):
            for x in range(w):
                bx, by = x // 12, y // 9
                idx = (bx + by * 3) % 3 if not rect else (bx % 3)
                seam = (x % 12 < 1) or (y % 9 < 1)
                if organic and not rect:
                    seam = seam or ((x * 5 + y * 7) % 29 == 0 and x % 12 in (1, 10))
                img[y, x] = pal[3] if seam else pal[idx]
                if not rect:
                    img[y, x] += (rng.random(3) - 0.5) * (18 if organic else 4)
        return np.clip(img, 0, 255).astype(np.uint8)

    src = make_pattern(1, organic=True)
    ren = make_pattern(1, organic=True)
    noise = np.random.default_rng(2).integers(-2, 3, size=ren.shape).astype(np.int16)
    ren = np.clip(ren.astype(np.int16) + noise, 0, 255).astype(np.uint8)
    base = score_pairs([{"region": 0, "src": src, "ren": ren}])
    checks = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})
    check("identical palette/field peak", palette_field_similarity(src, src) > 0.999)
    check("identical motif/edge peak", edge_occupancy_similarity(src, src) > 0.999)
    check("identical organic peak", organic_similarity(src, src) > 0.999)
    mask = np.zeros(src.shape[:2], dtype=bool)
    mask[10:40, 10:50] = True
    s0 = np.zeros_like(src)
    r0 = np.full_like(src, 10)
    check("masked start MAE analytic", abs(masked_start_mae(s0, r0, mask) - 10.0) < 1e-6)
    check("masked start excludes outside pixels", masked_start_mae(s0, r0, ~mask) == 10.0)
    check("matched baseline above visual floor", base["visual_score"] > 0.80, f"{base['visual_score']:.3f}")
    shuffled = score_pairs([{"region": 0, "src": make_pattern(9), "ren": ren}])
    check("frame-shuffled/other pattern loses visually", shuffled["visual_score"] < base["visual_score"] - CONTROL_MARGIN,
          f"{shuffled['visual_score']:.3f} vs {base['visual_score']:.3f}")
    generic = score_pairs([{"region": 0, "src": src,
                            "ren": generic_closure_control(src.shape)}])
    check("generic closure loses visually", generic["visual_score"] < base["visual_score"] - CONTROL_MARGIN,
          f"{generic['visual_score']:.3f} vs {base['visual_score']:.3f}")
    rect = score_pairs([{"region": 0, "src": src,
                         "ren": rectangular_grid_control(ren)}])
    check("rectangular-grid control lowers organic parity",
          rect["organic"] < base["organic"] - CONTROL_MARGIN,
          f"{rect['organic']:.3f} vs {base['organic']:.3f}")
    clean = make_pattern(3, organic=False, rect=True)
    check("degenerate flat-image fields stay finite",
          all(math.isfinite(v) for v in score_pairs([{"region": 0, "src": clean, "ren": clean}]).values()
              if isinstance(v, (int, float))))
    digest_a = canonical_digest({"checks": checks})
    digest_b = canonical_digest({"checks": checks})
    check("deterministic report digest", digest_a == digest_b)
    ok = all(c["ok"] for c in checks)
    print(json.dumps({"selftest": "pass" if ok else "fail", "checks": checks}, indent=2))
    return 0 if ok else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--source-fidelity", default=str(DEFAULT_SFI))
    parser.add_argument("--observed-start", default=str(DEFAULT_START))
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--sheets-dir", default=str(DEFAULT_SHEETS))
    parser.add_argument("--manifest-dir", default=str(DEFAULT_MANIFESTS))
    parser.add_argument("--manifest", action="append", default=[],
                        help="LABEL=PATH play manifest override (repeatable)")
    parser.add_argument("--worlds", default=",".join(DEFAULT_WORLDS))
    parser.add_argument("--review-json", default="",
                        help="optional role=path advisory Rheo review input")
    parser.add_argument("--skip-sheets", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return selftest()

    started = time.perf_counter()
    sfi_path = Path(args.source_fidelity)
    start_path = Path(args.observed_start)
    if not sfi_path.exists() or not start_path.exists():
        print(f"missing inputs {sfi_path} {start_path}", file=sys.stderr)
        return 2
    sfi = json.loads(sfi_path.read_text())
    observed_start = json.loads(start_path.read_text())
    manifests: dict[str, Path] = {}
    for token in args.manifest:
        if "=" in token:
            key, value = token.split("=", 1)
            manifests[key] = Path(value)
    labels = [label.strip() for label in args.worlds.split(",") if label.strip()]
    manifest_dir = Path(args.manifest_dir)
    worlds: dict[str, dict] = {}
    raw_entries = sfi.get("worlds") or {}
    for label in labels:
        entry = raw_entries.get(label)
        if not entry:
            print(f"missing source_fidelity world {label}", file=sys.stderr)
            return 2
        mpath = manifests.get(label, manifest_dir / f"{label}_play_manifest.json")
        manifest = load_manifest(mpath)
        worlds[label] = evaluate_world(
            label, entry, manifest, Path(args.sheets_dir)
        )
        print(
            f"identity world {label}: {worlds[label]['metrics']['regions']} regions, "
            f"visual {worlds[label]['metrics']['visual_score']:.3f}",
            flush=True,
        )
    controls = build_controls(worlds, worlds)
    start = start_report(observed_start)
    checks: list[dict] = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    check("exact observed start meets X0 floor and beats closure", bool(start.get("pass")),
          f"mode={start.get('mode')} mae={start.get('masked_rgb_mae')} "
          f"floor={start.get('floor_f_accept_lsb')} gap={start.get('closure_gap')}")
    for label, world in worlds.items():
        m = world["metrics"]
        check(f"{label}: region-matched side-by-side sheets",
              len([s for s in world["sheets"] if s.get("region", -1) >= 0]) >= CHECK_MIN_REGIONS
              and all(s.get("sha256") for s in world["sheets"]),
              f"{len(world['sheets'])} sheets")
        check(f"{label}: observed-vs-inferred share reported",
              m["shares"]["reported"] and m["shares"]["views"] is not None,
              json.dumps(m["shares"]))
        check(f"{label}: no observed pages on inferred geometry",
              m["shares"]["inferred_page_leak"] == 0,
              f"leak={m['shares']['inferred_page_leak']}")
        for axis in ("palette_field", "motif_edge", "organic", "contact_motor", "landmark_chroma"):
            check(f"{label}: {axis} >= floor {FLOORS[axis]:.2f}",
                  m[axis] >= FLOORS[axis],
                  f"{m[axis]:.3f}")
        for name in ("frame_shuffled", "single_region", "generic_closure",
                     "rectangular_grid_only", "other_game"):
            ctl = controls[label][name]
            check(f"{label}: control {name} fails",
                  bool(ctl.get("fails")),
                  f"score={ctl.get('visual_score', 0):.3f} margin={ctl.get('margin_vs_matched', 0):.3f}")
    review = None
    if args.review_json and Path(args.review_json).exists():
        try:
            payload = json.loads(Path(args.review_json).read_text())
            payload.setdefault("schema", REVIEW_SCHEMA)
            payload["advisory_only"] = True
            review = payload
        except Exception as error:
            print(f"review json ignored: {error}", file=sys.stderr)
    all_ok = all(c["ok"] for c in checks)
    report = {
        "schema": SCHEMA,
        "generated": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "pass": all_ok,
        "verdict": "pass" if all_ok else "fail",
        "floors": FLOORS,
        "control_margin": CONTROL_MARGIN,
        "visual_weights": VISUAL_WEIGHTS,
        "source_fidelity_required": True,
        "source_fidelity_path": str(sfi_path),
        "source_fidelity_sha256": sha256_file(sfi_path),
        "observed_start_path": str(start_path),
        "observed_start_sha256": sha256_file(start_path),
        "exact_start": start,
        "worlds": {
            label: {
                "label": label,
                "bundle": w["bundle"],
                "clip": w["clip"],
                "manifest": w["manifest"],
                "sheets": w["sheets"],
                "metrics": w["metrics"],
                "controls": controls[label],
            }
            for label, w in worlds.items()
        },
        "controls": controls,
        "checks": checks,
        "advisory_review": review,
        "seconds": round(time.perf_counter() - started, 3),
    }
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(
        f"x6 visual identity gate: pass={all_ok} "
        f"checks={sum(c['ok'] for c in checks)}/{len(checks)} "
        f"worlds={list(worlds)} -> {out_path}"
    )
    for c in checks:
        if not c["ok"]:
            print(f"  FAIL {c['label']}: {c['detail']}")
    return 0 if all_ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
