#!/usr/bin/env python3
"""Phase E2e: diagnostic planar-chart render with E2d local-pattern synthesis.

Uses one observed fit view (Pac-Man view_07, tile 8, 48-d 4x4 RGB features).
Local-context kNN continuation (context length/neighbor count inner-selected on
the fit view) extends the tile world to the right; a diagnostic scrolling
planar-chart renderer produces 320x180 frames. Controls are persistence, row
mean and a within-row shuffled-association predictor. Every variant is scored
by the canonical `coherence_levels_gate.py` L2/L3 metrics (no observed source
page is sampled after the observed start frame).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import coherence_levels_gate as clg  # noqa: E402
import hierarchical_overlap_holdout_probe as hh  # noqa: E402
import source_fidelity_gate as sf  # noqa: E402

TILE = 8
GRID_W, GRID_H = 40, 22
WORLD_COLS = 80
N_FRAMES = 16
FIT_SPLIT = 0.8
CONTEXT_OPTIONS = (1, 2)
NEIGHBOR_OPTIONS = (1, 3, 5)
VIEW_PATH = Path("/mnt/storage/opencode/coherence/pacman_30/observed_span_full/source/view_07.png")
OUT_ROOT = Path("/mnt/storage/opencode/chart_closure_probe/local_pattern_render_probe")
SOURCE_DIR = Path("/mnt/storage/opencode/world_build/pacman_30/work/frames")


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def fine_grid(array: np.ndarray) -> np.ndarray:
    rows = hh.fine_tile_features(array, TILE)
    return np.asarray(rows, dtype=np.float64).reshape(GRID_H, GRID_W, 48)


def predict_columns(
    fit_grid: np.ndarray,
    fit_width: int,
    total_width: int,
    from_col: int,
    context_length: int,
    neighbor_count: int,
) -> np.ndarray:
    """Causal row-wise kNN continuation from `fit_width` to `total_width`."""
    height = fit_grid.shape[0]
    dim = fit_grid.shape[2]
    out = np.zeros((height, total_width, dim), dtype=np.float64)
    out[:, :fit_width] = fit_grid[:, :fit_width]
    for y in range(height):
        samples_a = []
        samples_b = []
        for x in range(context_length, fit_width):
            samples_a.append(
                fit_grid[y, x - context_length : x].reshape(-1)
            )
            samples_b.append(fit_grid[y, x])
        samples_a = np.asarray(samples_a)
        samples_b = np.asarray(samples_b)
        for x in range(from_col, total_width):
            context = out[y, x - context_length : x].reshape(-1)
            d2 = ((samples_a - context) ** 2).sum(axis=1)
            order = np.argsort(d2, kind="stable")[:neighbor_count]
            out[y, x] = samples_b[order].mean(axis=0)
    return out


def select_params(fit_grid: np.ndarray) -> tuple[int, int, float, dict]:
    inner_fit = int(GRID_W * FIT_SPLIT)
    truth = fit_grid[:, inner_fit:GRID_W]
    best = None
    errors = {}
    for context_length in CONTEXT_OPTIONS:
        for neighbor_count in NEIGHBOR_OPTIONS:
            predicted = predict_columns(
                fit_grid, inner_fit, GRID_W, inner_fit, context_length, neighbor_count
            )[:, inner_fit:]
            error = float(np.abs(predicted - truth).mean())
            errors[f"ctx{context_length}_k{neighbor_count}"] = error
            if best is None or error < best[0]:
                best = (error, context_length, neighbor_count)
    error, context_length, neighbor_count = best
    return context_length, neighbor_count, error, errors


def shuffle_rows(fit_grid: np.ndarray) -> np.ndarray:
    rng = np.random.default_rng(7)
    shuffled = fit_grid.copy()
    for y in range(shuffled.shape[0]):
        perm = rng.permutation(fit_grid.shape[1])
        shuffled[y] = fit_grid[y, perm]
    return shuffled


def build_world(fit_grid: np.ndarray, variant: str, ctx: int, k: int) -> np.ndarray:
    if variant == "local_pattern":
        return predict_columns(fit_grid, GRID_W, WORLD_COLS, GRID_W, ctx, k)
    if variant == "persistence":
        return np.concatenate(
            [fit_grid, np.repeat(fit_grid[:, -1:, :], WORLD_COLS - GRID_W, axis=1)], axis=1
        )
    if variant == "row_mean":
        mean = fit_grid.mean(axis=1, keepdims=True)
        return np.concatenate(
            [fit_grid, np.repeat(mean, WORLD_COLS - GRID_W, axis=1)], axis=1
        )
    if variant == "shuffled":
        shuffled = shuffle_rows(fit_grid)
        # Keep observed start from the true fit grid; synthesize with shuffled model.
        generated = predict_columns(shuffled, GRID_W, WORLD_COLS, GRID_W, ctx, k)
        out = generated.copy()
        out[:, :GRID_W] = fit_grid
        return out
    raise ValueError(variant)


def world_image(world: np.ndarray) -> np.ndarray:
    height = GRID_H * TILE
    width = WORLD_COLS * TILE
    image = np.zeros((height, width, 3), dtype=np.float64)
    for y in range(GRID_H):
        for x in range(WORLD_COLS):
            block = np.clip(world[y, x], 0.0, 1.0).reshape(4, 4, 3)
            tile = np.repeat(np.repeat(block, 2, axis=0), 2, axis=1)
            image[y * TILE : (y + 1) * TILE, x * TILE : (x + 1) * TILE] = tile
    image = np.clip(image * 255.0, 0.0, 255.0)
    rgba = np.zeros((height + 4, width, 3), dtype=np.float64)
    rgba[:height] = image
    rgba[height:] = image[-1:]
    return rgba


def render_frames(world: np.ndarray, observed_start: np.ndarray, out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    image = world_image(world)
    height, width, _ = image.shape
    # Frame 0 is the observed start (provenance: observed).
    Image.fromarray(observed_start.astype(np.uint8)).save(out_dir / "frame_0000.png")
    for frame in range(1, N_FRAMES + 1):
        scroll = (frame / N_FRAMES) * (width - 320)
        xs = scroll + np.arange(320)
        xi = np.clip(xs.astype(int), 0, width - 1)
        rec = image[:, xi, :]
        Image.fromarray(np.clip(rec, 0, 255).astype(np.uint8)).save(
            out_dir / f"frame_{frame:04d}.png"
        )


def run_gate(frames_dir: Path, report_path: Path) -> dict:
    source_crops = sf.load_source_crops(SOURCE_DIR)
    files = sorted(frames_dir.glob("frame_*.png"))
    frames = [np.asarray(Image.open(p).convert("RGB")) for p in files]
    report = clg.evaluate(
        "pacman_30",
        frames,
        source_crops,
        frame_meta={
            "frames": len(frames),
            "width": 320,
            "height": 180,
            "kind": "diagnostic_clip",
            "path": str(frames_dir),
        },
        bundle="/mnt/storage/opencode/world_build/pacman_30/unfolded.lvl",
        ledger_path=Path("/mnt/storage/opencode/coherence/pacman_30/observed_span_full/ledger.json"),
        manifest=None,
    )
    report["label"] = frames_dir.name
    report["source_dir"] = str(SOURCE_DIR)
    report["digest"] = clg.canonical_digest(report)
    report_path.write_text(json.dumps(report, indent=2) + "\n")
    return report


def summarize_gate(report: dict) -> dict:
    levels = report["levels"]
    return {
        "pass": report["pass"],
        "l0_pass": levels["observed_start"]["pass"],
        "l2_pass": levels["continuation_identity"]["pass"],
        "l2_axes": levels["continuation_identity"]["axes"],
        "l2_controls": levels["continuation_identity"]["controls"],
        "l3_pass": levels["continuation_structure"]["pass"],
        "l3_axes": levels["continuation_structure"]["axes"],
        "visual_retention": levels["continuation_structure"]["visual_retention"],
        "digest": report["digest"],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=OUT_ROOT / "report.json")
    args = parser.parse_args()
    observed_start = sf.crop_resize_image(Image.open(VIEW_PATH))
    fit_grid = fine_grid(observed_start.astype(np.float64) / 255.0)
    ctx, k, inner_error, inner_errors = select_params(fit_grid)
    variants = {}
    for variant in ("local_pattern", "persistence", "row_mean", "shuffled"):
        world = build_world(fit_grid, variant, ctx, k)
        frame_dir = OUT_ROOT / variant
        render_frames(world, observed_start, frame_dir)
        gate_path = OUT_ROOT / f"{variant}_levels.json"
        report = run_gate(frame_dir, gate_path)
        variants[variant] = {
            "frames_dir": str(frame_dir),
            "levels_report": str(gate_path),
            "summary": summarize_gate(report),
        }
    report = {
        "schema": "rheo-local-pattern-render-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "view": str(VIEW_PATH),
        "source_dir": str(SOURCE_DIR),
        "tile": TILE,
        "grid": [GRID_W, GRID_H],
        "world_cols": WORLD_COLS,
        "frames": N_FRAMES,
        "selected_context_length": ctx,
        "selected_neighbor_count": k,
        "inner_validation_error": inner_error,
        "inner_errors": inner_errors,
        "no_observed_page_replay": "fit columns only; continuation frames sample synthesized 4x4 RGB feature blocks; frame 0 is observed start",
        "variants": variants,
    }
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "digest": report["digest"],
        "selected": f"ctx{ctx}_k{k}",
        "inner_validation_error": inner_error,
        "variants": {
            name: {
                "l2": v["summary"]["l2_pass"],
                "l2_axes": v["summary"]["l2_axes"],
                "l3": v["summary"]["l3_pass"],
                "l3_axes": v["summary"]["l3_axes"],
                "l0": v["summary"]["l0_pass"],
            }
            for name, v in variants.items()
        },
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
