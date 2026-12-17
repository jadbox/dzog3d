#!/usr/bin/env python3
"""F2.3 residual re-enfolding fidelity gate (JSON only).

Runs the production observer pass (`dzog-gen --observe-world`) on a
deterministic fit half of the canonical scan frames (even frames), reads the
emitted observed-world JSON (no log parsing), and measures how far each
observed support material's compiled form prediction (`prior_spatial_form`)
and residual-refined form (`spatial_form`) are from the independently measured
spatial form of the held-out frames (odd frames) assigned to that region.

Controls:
  * shuffled fit frames: same fit frames permuted across chronological slots;
    the held-out source frames and region mapping are unchanged.
  * video swap: a world observed from one canonical source scored against the
    other source's held-out frames.

The Python form accumulator mirrors `observed_level::BandStat` (multi-scale
band energies, orientation anisotropy, edge density, contrast, periodicity,
relief and roughness); `component_size_mean` is excluded because the Rust
observer measures it from one reference frame per cluster.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import random
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
SCHEMA = "rheo-residual-fidelity-gate/1"
FIT_STRIDE = 2
SHUFFLE_SEED = 20261217
# Controls must not reproduce the matched held-out improvement: they must stay
# below this fraction of it.
CONTROL_MAX_FRACTION = 0.95
WORLD_FIELDS = (
    "band_energy",
    "orientation_anisotropy",
    "edge_density",
    "contrast",
    "periodicity_scale",
    "relief",
    "roughness",
)


def empty_stat() -> dict:
    return {
        "pixels": 0.0,
        "luma_sum": 0.0,
        "luma_sum2": 0.0,
        "dx_sum": 0.0,
        "dx_n": 0.0,
        "dy_sum": 0.0,
        "dy_n": 0.0,
        "lap_sum": 0.0,
        "lap_n": 0.0,
        "grad_sum": 0.0,
        "grad_n": 0.0,
        "scale_sum": [0.0] * 4,
        "scale_n": [0.0] * 4,
    }


def add_band(acc: dict, luma: np.ndarray) -> None:
    h, w = luma.shape
    if h <= 0 or w <= 0:
        return
    acc["pixels"] += float(h * w)
    acc["luma_sum"] += float(luma.sum())
    acc["luma_sum2"] += float((luma * luma).sum())
    if w > 1:
        acc["dx_sum"] += float(np.abs(luma[:, 1:] - luma[:, :-1]).sum())
        acc["dx_n"] += float(h * (w - 1))
    if h > 1:
        acc["dy_sum"] += float(np.abs(luma[1:, :] - luma[:-1, :]).sum())
        acc["dy_n"] += float((h - 1) * w)
    if h > 2 and w > 2:
        lap = np.abs(
            luma[:-2, 1:-1]
            + luma[2:, 1:-1]
            + luma[1:-1, :-2]
            + luma[1:-1, 2:]
            - 4.0 * luma[1:-1, 1:-1]
        )
        acc["lap_sum"] += float(lap.sum())
        acc["lap_n"] += float((h - 2) * (w - 2))
        gx = np.abs(luma[:-1, 1:] - luma[:-1, :-1])
        gy = np.abs(luma[1:, :-1] - luma[:-1, :-1])
        acc["grad_sum"] += float((gx + gy).sum())
        acc["grad_n"] += float((h - 1) * (w - 1))
    for band, lag in enumerate((1, 2, 4, 8)):
        if w > lag:
            acc["scale_sum"][band] += float(np.abs(luma[:, lag:] - luma[:, :-lag]).sum())
            acc["scale_n"][band] += float(h * (w - lag))
        if h > lag:
            acc["scale_sum"][band] += float(np.abs(luma[lag:, :] - luma[:-lag, :]).sum())
            acc["scale_n"][band] += float((h - lag) * w)


def finalize_stat(acc: dict) -> dict:
    if acc["pixels"] <= 0.0:
        return {field: ([0.0] * 4 if field == "band_energy" else 0.0) for field in WORLD_FIELDS}
    n = acc["pixels"]
    mean = acc["luma_sum"] / n
    variance = max(0.0, acc["luma_sum2"] / n - mean * mean)
    std = math.sqrt(variance)
    dx = acc["dx_sum"] / acc["dx_n"] if acc["dx_n"] > 0 else 0.0
    dy = acc["dy_sum"] / acc["dy_n"] if acc["dy_n"] > 0 else 0.0
    edge = min(1.0, max(0.0, 0.5 * (dx + dy) / 255.0))
    contrast = min(1.0, max(0.0, std / 255.0))
    orientation = min(4.0, max(-4.0, math.log((dx + 0.5) / (dy + 0.5))))
    lap = acc["lap_sum"] / acc["lap_n"] if acc["lap_n"] > 0 else 0.0
    grad = acc["grad_sum"] / acc["grad_n"] if acc["grad_n"] > 0 else 0.0
    rough_ratio = min(4.0, max(0.0, lap / (grad + 1.0)))
    roughness = min(0.95, max(0.05, 0.22 + 0.22 * rough_ratio))
    scale = [0.0] * 4
    total = 0.0
    dominant = 0
    for band in range(4):
        if acc["scale_n"][band] > 0:
            scale[band] = acc["scale_sum"][band] / acc["scale_n"][band]
        total += scale[band]
        if scale[band] > scale[dominant]:
            dominant = band
    if total > 1.0e-6:
        band_energy = [min(1.0, max(0.0, value / total)) for value in scale]
        periodicity = (1, 2, 4, 8)[dominant] / 320.0
    else:
        band_energy = [0.0] * 4
        periodicity = 0.0
    relief = min(1.0, max(0.0, 0.45 * edge + 0.55 * roughness))
    return {
        "band_energy": band_energy,
        "orientation_anisotropy": orientation,
        "edge_density": edge,
        "contrast": contrast,
        "periodicity_scale": periodicity,
        "relief": relief,
        "roughness": roughness,
    }


def form_delta(a: dict, b: dict) -> float:
    total = 0.0
    for left, right in zip(a["band_energy"], b["band_energy"]):
        total += abs(float(left) - float(right))
    total += abs(float(a["orientation_anisotropy"]) - float(b["orientation_anisotropy"])) * 0.25
    total += abs(float(a["edge_density"]) - float(b["edge_density"]))
    total += abs(float(a["contrast"]) - float(b["contrast"]))
    total += abs(float(a["periodicity_scale"]) - float(b["periodicity_scale"])) * 2.0
    total += abs(float(a["relief"]) - float(b["relief"]))
    total += abs(float(a["roughness"]) - float(b["roughness"]))
    return total / 10.0


def load_luma(path: Path) -> np.ndarray:
    image = Image.open(path).convert("RGB")
    rgb = np.asarray(image, dtype=np.float64)
    return 0.2126 * rgb[:, :, 0] + 0.7152 * rgb[:, :, 1] + 0.0722 * rgb[:, :, 2]


def world_bands(luma: np.ndarray) -> dict[int, np.ndarray]:
    h, w = luma.shape
    x0 = int(math.floor(w * 0.10))
    x1 = int(math.ceil(w * 0.90))
    y0 = int(math.floor(h * 0.08))
    y1 = int(math.ceil(h * 0.70))
    x1 = min(x1, w)
    y1 = min(y1, h)
    if x1 <= x0 + 8 or y1 <= y0 + 8:
        return {}
    win = luma[y0:y1, x0:x1]
    hh = y1 - y0
    wall_y0 = (hh * 30) // 100
    wall_y1 = (hh * 70) // 100
    floor_y0 = (hh * 88) // 100
    ceil_y1 = max(1, (hh * 10) // 100)
    return {
        1: win[wall_y0:wall_y1, :],
        0: win[floor_y0:, :],
        2: win[:ceil_y1, :],
    }


def prepare_work(
    work: Path,
    frames_dir: Path,
    order: list[int],
) -> None:
    if work.exists():
        shutil.rmtree(work)
    level = work / "level_frames"
    level.mkdir(parents=True)
    for slot, original in enumerate(order):
        source = frames_dir / f"{original + 1:04d}.png"
        if not source.exists():
            raise RuntimeError(f"missing scan frame {source}")
        os.symlink(source, level / f"{slot + 1:04d}.png")


def run_observer(work: Path, out_json: Path) -> dict:
    if not GEN.exists():
        raise RuntimeError(f"missing observer binary {GEN}; build with cargo build --profile fast -p dzog-play --bin dzog-gen")
    proc = subprocess.run(
        [str(GEN), "--observe-world", "unused.mp4", str(out_json), "--work", str(work)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=300,
    )
    if proc.returncode != 0 or not out_json.exists():
        raise RuntimeError(f"observer failed ({proc.returncode}) on {work}: {(proc.stderr or proc.stdout)[-400:]}")
    return json.loads(out_json.read_text())


def region_for_slot(chronology: list[int], slot: int) -> int | None:
    if 0 <= slot < len(chronology) and chronology[slot] != 0xFFFF:
        return int(chronology[slot])
    for distance in range(1, len(chronology)):
        for candidate in (slot - distance, slot + distance):
            if 0 <= candidate < len(chronology) and chronology[candidate] != 0xFFFF:
                return int(chronology[candidate])
    return None


def combine_into(acc: dict, stats: dict, weight: float) -> None:
    if weight <= 0.0:
        return
    acc["weight"] += weight
    acc["frames"] += 1
    for field in ("orientation_anisotropy", "edge_density", "contrast", "periodicity_scale", "relief", "roughness"):
        acc[field] += float(stats[field]) * weight
    for band in range(4):
        acc["band_energy"][band] += float(stats["band_energy"][band]) * weight


def new_combined() -> dict:
    return {
        "weight": 0.0,
        "frames": 0,
        "band_energy": [0.0] * 4,
        "orientation_anisotropy": 0.0,
        "edge_density": 0.0,
        "contrast": 0.0,
        "periodicity_scale": 0.0,
        "relief": 0.0,
        "roughness": 0.0,
    }


def combined_to_stats(acc: dict) -> dict:
    weight = acc["weight"]
    if weight <= 0.0:
        return {field: ([0.0] * 4 if field == "band_energy" else 0.0) for field in WORLD_FIELDS}
    return {
        "band_energy": [value / weight for value in acc["band_energy"]],
        "orientation_anisotropy": acc["orientation_anisotropy"] / weight,
        "edge_density": acc["edge_density"] / weight,
        "contrast": acc["contrast"] / weight,
        "periodicity_scale": acc["periodicity_scale"] / weight,
        "relief": acc["relief"] / weight,
        "roughness": acc["roughness"] / weight,
    }


def measure_heldout(world: dict, eval_frames: Path, holdout_indices: list[int]) -> dict:
    chronology = [int(slot) for slot in world.get("chronology", [])]
    regions = world.get("regions", [])
    materials = world.get("materials", [])
    per_region: dict[tuple[int, int], dict] = {}
    for original in holdout_indices:
        slot = original // FIT_STRIDE
        region = region_for_slot(chronology, slot)
        if region is None or region >= len(regions):
            continue
        luma = load_luma(eval_frames / f"{original + 1:04d}.png")
        for support, band in world_bands(luma).items():
            key = (region, support)
            if key not in per_region:
                per_region[key] = empty_stat()
            add_band(per_region[key], band)
    material_targets: dict[int, dict] = {}
    for (region, support), acc in per_region.items():
        stats = finalize_stat(acc)
        if acc["pixels"] <= 0:
            continue
        rec = regions[region]
        mats = rec.get("materials", [0, 0, 0, 0])
        if support == 1:
            targets = [mats[0], mats[1]]
        elif support == 0:
            targets = [mats[2]]
        else:
            targets = [mats[3]]
        for material in targets:
            if material >= len(materials):
                continue
            combined = material_targets.setdefault(material, new_combined())
            combine_into(combined, stats, acc["pixels"])
    before: list[float] = []
    after: list[float] = []
    weights: list[float] = []
    per_material: list[dict] = []
    for material, combined in sorted(material_targets.items()):
        target = combined_to_stats(combined)
        entry = materials[material]
        appearance = entry.get("appearance") or {}
        prior = appearance.get("prior_spatial_form")
        refined = appearance.get("spatial_form")
        if prior is None or refined is None:
            continue
        b = form_delta(prior, target)
        a = form_delta(refined, target)
        w = max(1.0, float(combined["frames"]))
        before.append(b)
        after.append(a)
        weights.append(w)
        per_material.append(
            {
                "material": material,
                "support_frames": int(combined["frames"]),
                "before": b,
                "after": a,
            }
        )
    if before:
        weight_sum = sum(weights)
        mean_before = sum(v * w for v, w in zip(before, weights)) / weight_sum
        mean_after = sum(v * w for v, w in zip(after, weights)) / weight_sum
        improvement = mean_before - mean_after
        ratio = improvement / max(mean_before, 1.0e-9)
    else:
        mean_before = mean_after = improvement = ratio = 0.0
    return {
        "materials": len(before),
        "mean_delta_before": float(mean_before),
        "mean_delta_after": float(mean_after),
        "improvement": float(improvement),
        "ratio": float(ratio),
    }


def measure_source(label: str, work: Path, tmp: Path, args) -> tuple[dict, dict]:
    frames_dir = work / "level_frames"
    if not frames_dir.exists():
        raise RuntimeError(f"{label}: missing {frames_dir}")
    available = sorted(
        {int(path.stem) - 1 for path in frames_dir.glob("*.png") if path.stem.isdigit()}
    )
    fit_indices = available[::FIT_STRIDE]
    holdout_indices = available[1::FIT_STRIDE]
    matched_work = tmp / label / "matched_work"
    matched_out = tmp / label / "matched_world.json"
    prepare_work(matched_work, frames_dir, fit_indices)
    matched_world = run_observer(matched_work, matched_out)
    shuffled_order = fit_indices[:]
    random.Random(SHUFFLE_SEED).shuffle(shuffled_order)
    shuffled_work = tmp / label / "shuffled_work"
    shuffled_out = tmp / label / "shuffled_world.json"
    prepare_work(shuffled_work, frames_dir, shuffled_order)
    shuffled_world = run_observer(shuffled_work, shuffled_out)
    return (
        {
            "world": matched_world,
            "frames_dir": frames_dir,
            "holdout": holdout_indices,
            "residual": matched_world.get("residual"),
        },
        {
            "world": shuffled_world,
            "frames_dir": frames_dir,
            "holdout": holdout_indices,
            "residual": shuffled_world.get("residual"),
        },
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--q2-work", default="/mnt/storage/opencode/q2_rtx/gen_1280c/work")
    parser.add_argument("--wolf-work", default="/mnt/storage/opencode/wolf_1280c/work")
    parser.add_argument("--out", default="/mnt/storage/opencode/source_fidelity/residual_fidelity.json")
    parser.add_argument("--tmp", default="/tmp/opencode/residual_fidelity_gate")
    args = parser.parse_args()
    tmp = Path(args.tmp)
    tmp.mkdir(parents=True, exist_ok=True)
    sources = [("q2_rtx", Path(args.q2_work)), ("wolf3d", Path(args.wolf_work))]
    matched: dict[str, dict] = {}
    shuffled: dict[str, dict] = {}
    for label, work in sources:
        matched_ref, shuffled_ref = measure_source(label, work, tmp, args)
        matched[label] = {
            **matched_ref,
            "heldout": measure_heldout(matched_ref["world"], matched_ref["frames_dir"], matched_ref["holdout"]),
        }
        shuffled[label] = {
            **shuffled_ref,
            "heldout": measure_heldout(shuffled_ref["world"], shuffled_ref["frames_dir"], shuffled_ref["holdout"]),
        }
    swapped: dict[str, dict] = {}
    for label, work in sources:
        other_label, other_work = next((item for item in sources if item[0] != label))
        other_frames = other_work / "level_frames"
        holdout = matched[label]["holdout"]
        swapped[f"{label}_world_on_{other_label}_frames"] = measure_heldout(
            matched[label]["world"], other_frames, holdout
        )
    report = {
        "schema": SCHEMA,
        "canonical": {
            label: {
                "work": str(work),
                "matched": {
                    "residual": matched[label]["residual"],
                    "heldout": matched[label]["heldout"],
                },
                "control_shuffled": {
                    "residual": shuffled[label]["residual"],
                    "heldout": shuffled[label]["heldout"],
                },
            }
            for label, work in sources
        },
        "controls": {
            "swapped": swapped,
        },
    }
    checks = []
    for label, _ in sources:
        matched_heldout = matched[label]["heldout"]
        residual = matched[label]["residual"] or {}
        checks.append(
            {
                "label": f"{label}: held-out form improves after residual",
                "ok": matched_heldout["materials"] > 0
                and matched_heldout["mean_delta_after"] < matched_heldout["mean_delta_before"],
                "detail": f"materials={matched_heldout['materials']} "
                f"before={matched_heldout['mean_delta_before']:.6f} "
                f"after={matched_heldout['mean_delta_after']:.6f} "
                f"ratio={matched_heldout['ratio']:.3f}",
            }
        )
        checks.append(
            {
                "label": f"{label}: residual summary records bounded convergence",
                "ok": residual.get("schema") == "rheo-residual-refine/1"
                and residual.get("steps", 0) >= 1
                and residual.get("steps", 0) <= 32
                and residual.get("converged") is True
                and residual.get("updated_materials", 0) > 0
                and residual.get("skipped_inferred") == 0
                and residual.get("skipped_radiance") == 0,
                "detail": json.dumps(residual, sort_keys=True),
            }
        )
        matched_improvement = matched_heldout["improvement"]
        shuffled_improvement = shuffled[label]["heldout"]["improvement"]
        checks.append(
            {
                "label": f"{label}: shuffled-fit control does not show the matched improvement",
                "ok": shuffled_improvement < matched_improvement * CONTROL_MAX_FRACTION,
                "detail": f"matched={matched_improvement:.6f} shuffled={shuffled_improvement:.6f} "
                f"fraction={shuffled_improvement / max(matched_improvement, 1.0e-9):.3f}",
            }
        )
        for key, swapped_heldout in swapped.items():
            if not key.startswith(f"{label}_"):
                continue
            checks.append(
                {
                    "label": f"{label}: {key} swap control does not show the matched improvement",
                    "ok": swapped_heldout["improvement"] < matched_improvement * CONTROL_MAX_FRACTION,
                    "detail": f"matched={matched_improvement:.6f} swapped={swapped_heldout['improvement']:.6f} "
                    f"fraction={swapped_heldout['improvement'] / max(matched_improvement, 1.0e-9):.3f}",
                }
            )
    report["checks"] = checks
    report["pass"] = all(check["ok"] for check in checks)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(report, indent=2, sort_keys=True) + "\n"
    out.write_text(text)
    print(text, end="")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
