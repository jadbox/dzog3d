#!/usr/bin/env python3
"""E4j: decompose continuation coherence by observed/transition/inferred class.

Runs the 24-frame canonical walk on Q2 and Pac-Man, labels each frame from the
handoff trace, and reports per-class L2/L3 axes, best-matching source indices,
and luminance/contrast gaps. Synthetic controls verify exact-source passes and
generic/shuffled controls fail before real-world measurements are accepted.

Usage:
  python3 scripts/continuation_coherence_probe.py --out /mnt/storage/opencode/e4j_probe/e4j_report.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import coherence_levels_gate as clg  # noqa: E402
import free_roam_gate as frg  # noqa: E402
import source_fidelity_gate as sf  # noqa: E402

WORLDS = {
    "q2_clean3": {
        "bundle": Path("/mnt/storage/opencode/e3t_rebuild/q2_clean3/unfolded.lvl"),
        "manifest": Path("/mnt/storage/opencode/coherence/q2_rtx/manifest.json"),
        "ledger": Path("/mnt/storage/opencode/coherence/q2_rtx/observed_span_full/ledger.json"),
    },
    "pacman_30": {
        "bundle": Path("/mnt/storage/opencode/e3t_rebuild/pacman_30/unfolded.lvl"),
        "manifest": Path("/mnt/storage/opencode/coherence/pacman_30/manifest.json"),
        "ledger": Path("/mnt/storage/opencode/coherence/pacman_30/observed_span_full/ledger.json"),
    },
}
VISUAL_KEYS = ("visual_score", "palette_field", "motif_edge", "organic", "landmark_chroma")
STRUCT_KEYS = ("i1_score", "luma_corr", "ssim", "edge_iou")


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def image_stats(image: np.ndarray) -> dict:
    arr = image.astype(np.float32)
    gray = arr.mean(axis=2)
    grad = (
        float(np.abs(np.diff(gray, axis=1)).mean())
        + float(np.abs(np.diff(gray, axis=0)).mean())
    ) / 2.0
    return {
        "mean": round(float(arr.mean()), 3),
        "std": round(float(arr.std()), 3),
        "gradient": round(grad, 3),
    }


def mean_dict(rows: list[dict], keys: tuple[str, ...]) -> dict | None:
    if not rows:
        return None
    return {
        key: round(float(np.mean([row[key] for row in rows])), 4)
        for key in keys
    }


def class_summary(rows: list[dict], indices: list[int] | None = None) -> dict:
    chosen = rows if indices is None else [rows[i - 1] for i in indices]
    out = {}
    for cls in ("observed", "transition", "inferred"):
        subset = [row for row in chosen if row["class"] == cls]
        out[cls] = {
            "frames": len(subset),
            "share": round(len(subset) / max(len(chosen), 1), 4),
            "visual": mean_dict([row["visual"] for row in subset], VISUAL_KEYS),
            "structure": mean_dict([row["structure"] for row in subset], STRUCT_KEYS),
            "image": mean_dict([row["stats"] for row in subset], ("mean", "std", "gradient")),
            "matched_source_image": mean_dict(
                [row["matched_source_stats"] for row in subset if "matched_source_stats" in row],
                ("mean", "std", "gradient"),
            ),
            "render_over_matched_source_mean": round(
                float(np.mean([row["render_over_source_mean"] for row in subset])), 4
            ) if subset and all("render_over_source_mean" in row for row in subset) else None,
            "render_over_matched_source_std": round(
                float(np.mean([row["render_over_source_std"] for row in subset])), 4
            ) if subset and all("render_over_source_std" in row for row in subset) else None,
            "best_visual_indices": [row["best_source_visual"] for row in subset if "best_source_visual" in row],
            "best_structure_indices": [row["best_source_structure"] for row in subset if "best_source_structure" in row],
        }
    return out


def index_progress(indices: list[int]) -> dict:
    if not indices:
        return {"count": 0, "distinct": 0, "monotonic_fraction": 0.0, "mean_abs_step": 0.0}
    steps = [abs(b - a) for a, b in zip(indices, indices[1:])]
    steps_signed = [b - a for a, b in zip(indices, indices[1:])]
    return {
        "count": len(indices),
        "distinct": len(set(indices)),
        "min": min(indices),
        "max": max(indices),
        "mean": round(float(np.mean(indices)), 3),
        "monotonic_fraction": round(
            float(np.mean([d >= 0 for d in steps_signed])) if steps_signed else 0.0, 4
        ),
        "mean_abs_step": round(float(np.mean(steps)) if steps else 0.0, 3),
    }


def output_label(labels: dict[int, dict], output_frame: int, warmup: int) -> dict:
    return labels.get(output_frame + warmup, {"class": "unknown"})


def synthetic_selftest() -> dict:
    gate = clg.self_test()
    checks = list(gate.get("checks", []))
    yy, xx = np.mgrid[0:180, 0:320]
    source = np.zeros((180, 320, 3), dtype=np.uint8)
    source[..., 0] = (50 + xx // 2).astype(np.uint8)
    source[..., 1] = (40 + yy).astype(np.uint8)
    source[..., 2] = (((xx // 32 + yy // 24) % 2) * 120 + 40).astype(np.uint8)
    exact = clg.best_source_match(source, [source])
    shuffled = np.roll(source, (37, 61), axis=(0, 1))
    mismatch = clg.best_source_match(shuffled, [source])
    checks.append({
        "label": "probe exact source replay scores above shuffled control",
        "ok": exact["visual"]["visual_score"] > mismatch["visual"]["visual_score"] + 0.02,
    })
    check_rows = [
        {"class": "observed", "visual": {k: 0.9 for k in VISUAL_KEYS},
         "structure": {k: 0.8 for k in STRUCT_KEYS},
         "stats": {"mean": 40.0, "std": 20.0, "gradient": 3.0}},
        {"class": "inferred", "visual": {k: 0.4 for k in VISUAL_KEYS},
         "structure": {k: 0.3 for k in STRUCT_KEYS},
         "stats": {"mean": 30.0, "std": 12.0, "gradient": 2.0}},
    ]
    summary = class_summary(check_rows)
    checks.append({
        "label": "class summary separates observed/inferred means and shares",
        "ok": bool(
            summary["observed"]["share"] == 0.5
            and summary["observed"]["visual"]["visual_score"] == 0.9
            and summary["inferred"]["structure"]["i1_score"] == 0.3
        ),
    })
    mapped = output_label({3: {"class": "observed"}, 5: {"class": "inferred"}}, 1, 2)
    checks.append({
        "label": "warmup offset aligns output frame to trace frame",
        "ok": mapped["class"] == "observed",
    })
    return {
        "pass": all(bool(check["ok"]) for check in checks),
        "checks": checks,
    }


def classify_frames(trace_path: Path) -> dict[int, dict]:
    events = [
        json.loads(line)
        for line in trace_path.read_text().splitlines()
        if line.strip()
    ]
    handoffs: dict[int, dict] = {}
    for event in events:
        if event.get("event") == "handoff":
            handoffs[int(event.get("frame", 0))] = event
    labels = {}
    for frame in sorted(handoffs):
        event = handoffs[frame]
        if frame == 0:
            cls = "start"
        elif bool(event.get("hidden")):
            cls = "inferred"
        elif float(event.get("transition", 0.0)) > 0.0:
            cls = "transition"
        else:
            cls = "observed"
        labels[frame] = {
            "class": cls,
            "moved_distance": round(float(event.get("moved_distance", 0.0)), 4),
            "transition": round(float(event.get("transition", 0.0)), 4),
            "hidden": bool(event.get("hidden")),
            "position": event.get("position"),
            "yaw": event.get("yaw"),
        }
    return labels


def measure_world(world: str, paths: dict, work_dir: Path) -> dict:
    resolved = clg.resolve_world(world, None, None)
    source_crops = [
        sf.crop_resize_image(Image.open(path)) for path in resolved["source_paths"]
    ]
    walk_dir = work_dir / world / "walk"
    warmup = 2
    proc, manifest_path, trace_path, _ = frg.run_play(
        paths["bundle"], walk_dir, frames=24, width=320, height=180,
        fps=24.0, warmup=warmup, walk=True, env_extra={"RHEO_WARMUP": str(warmup)},
    )
    if proc.returncode != 0:
        raise RuntimeError(f"{world}: walk failed: {proc.stderr[-2000:]}")
    frames = [
        sf.crop_resize_image(Image.open(path))
        for path in sorted(walk_dir.glob("frame_*.png"))
    ]
    labels = classify_frames(trace_path)
    source_stats = [image_stats(crop) for crop in source_crops]
    source_mean_stats = {
        key: round(float(np.mean([s[key] for s in source_stats])), 3)
        for key in ("mean", "std", "gradient")
    }
    rows = []
    for frame_index in range(1, len(frames)):
        labels_row = output_label(labels, frame_index, warmup)
        match = clg.best_source_match(frames[frame_index], source_crops)
        frame_stats = image_stats(frames[frame_index])
        matched_source_stats = source_stats[int(match["visual"]["source_index"])]
        rows.append({
            "frame": frame_index,
            "class": labels_row.get("class", "observed"),
            "moved_distance": labels_row.get("moved_distance", 0.0),
            "transition": labels_row.get("transition", 0.0),
            "position": labels_row.get("position"),
            "yaw": labels_row.get("yaw"),
            "stats": frame_stats,
            "matched_source_stats": matched_source_stats,
            "render_over_source_mean": round(
                frame_stats["mean"] / max(matched_source_stats["mean"], 1.0e-6), 4
            ),
            "render_over_source_std": round(
                frame_stats["std"] / max(matched_source_stats["std"], 1.0e-6), 4
            ),
            "visual": match["visual"],
            "structure": match["structure"],
            "best_source_visual": int(match["visual"]["source_index"]),
            "best_source_structure": int(match["structure"]["source_index"]),
        })
    count = len(frames) - 1
    samples = min(16, count)
    gate_indices = sorted(set(np.linspace(1, len(frames) - 1, samples).astype(int).tolist()))
    gate_rows = [rows[index - 1] for index in gate_indices]
    all_class = class_summary(rows)
    gate_class = class_summary(rows, gate_indices)
    visual_axes = mean_dict([row["visual"] for row in gate_rows], VISUAL_KEYS) or {}
    structure_axes = mean_dict([row["structure"] for row in gate_rows], STRUCT_KEYS) or {}
    generic = mean_dict(
        [clg.best_control_match(frames[i], source_crops, kind="generic") for i in gate_indices],
        VISUAL_KEYS,
    ) or {}
    rect = mean_dict(
        [clg.best_control_match(frames[i], source_crops, kind="rect") for i in gate_indices],
        VISUAL_KEYS,
    ) or {}
    observed_mean = all_class["observed"]["visual"]
    inferred_mean = all_class["inferred"]["visual"]
    observed_struct = all_class["observed"]["structure"]
    inferred_struct = all_class["inferred"]["structure"]
    inferred_image = all_class["inferred"]["image"]
    findings = {
        "gate_sample_classes": {cls: gate_class[cls]["frames"] for cls in ("observed", "transition", "inferred")},
        "inferred_gate_share": gate_class["inferred"]["share"],
        "all_frame_classes": {cls: all_class[cls]["frames"] for cls in ("observed", "transition", "inferred")},
        "observed_to_inferred_visual_drop": (
            round(observed_mean["visual_score"] - inferred_mean["visual_score"], 4)
            if observed_mean and inferred_mean else None
        ),
        "observed_to_inferred_i1_drop": (
            round(observed_struct["i1_score"] - inferred_struct["i1_score"], 4)
            if observed_struct and inferred_struct else None
        ),
        "render_inferred_vs_matched_source_mean": all_class["inferred"][
            "render_over_matched_source_mean"
        ],
        "render_inferred_vs_matched_source_std": all_class["inferred"][
            "render_over_matched_source_std"
        ],
        "render_observed_vs_matched_source_mean": all_class["observed"][
            "render_over_matched_source_mean"
        ],
        "render_observed_vs_matched_source_std": all_class["observed"][
            "render_over_matched_source_std"
        ],
        "observed_source_index_progress": index_progress(all_class["observed"]["best_structure_indices"]),
        "inferred_source_index_progress": index_progress(all_class["inferred"]["best_structure_indices"]),
    }
    return {
        "bundle": str(paths["bundle"]),
        "source_dir": resolved["source_dir"],
        "source_frames": len(source_crops),
        "frames": len(frames),
        "sample_frames": gate_indices,
        "trace_classes": labels,
        "source_stats": source_mean_stats,
        "class_all": all_class,
        "class_gate_samples": gate_class,
        "gate_axes": {
            "visual": visual_axes,
            "structure": structure_axes,
            "controls": {
                "generic_closure": generic,
                "rectangular_grid": rect,
                "margin_vs_generic": round(
                    float(visual_axes.get("visual_score", 0.0) - generic.get("visual_score", 0.0)), 4
                ),
                "margin_vs_rect": round(
                    float(visual_axes.get("visual_score", 0.0) - rect.get("visual_score", 0.0)), 4
                ),
            },
        },
        "findings": findings,
        "rows": [
            {
                "frame": row["frame"],
                "class": row["class"],
                "moved_distance": row["moved_distance"],
                "transition": row["transition"],
                "stats": row["stats"],
                "visual_score": round(float(row["visual"]["visual_score"]), 4),
                "palette_field": round(float(row["visual"]["palette_field"]), 4),
                "motif_edge": round(float(row["visual"]["motif_edge"]), 4),
                "organic": round(float(row["visual"]["organic"]), 4),
                "landmark_chroma": round(float(row["visual"]["landmark_chroma"]), 4),
                "best_source_visual": row["best_source_visual"],
                "best_i1_score": round(float(row["structure"]["i1_score"]), 4),
                "best_ssim": round(float(row["structure"]["ssim"]), 4),
                "best_edge_iou": round(float(row["structure"]["edge_iou"]), 4),
                "best_source_structure": row["best_source_structure"],
                "matched_source_stats": row["matched_source_stats"],
                "render_over_source_mean": row["render_over_source_mean"],
                "render_over_source_std": row["render_over_source_std"],
            }
            for row in rows
        ],
        "observations_share": json.loads(manifest_path.read_text()).get("observed_share"),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=Path("/mnt/storage/opencode/e4j_probe/e4j_report.json"))
    parser.add_argument("--work-dir", type=Path, default=Path("/tmp/opencode/e4j_probe"))
    parser.add_argument("--worlds", default="q2_clean3,pacman_30")
    parser.add_argument("--selftest-only", action="store_true")
    args = parser.parse_args()
    selftest = synthetic_selftest()
    if args.selftest_only:
        print(json.dumps(selftest, indent=2))
        return 0 if selftest["pass"] else 1
    args.work_dir.mkdir(parents=True, exist_ok=True)
    worlds = {}
    for world in [name.strip() for name in args.worlds.split(",") if name.strip()]:
        if world not in WORLDS:
            raise SystemExit(f"unknown world {world}")
        worlds[world] = measure_world(world, WORLDS[world], args.work_dir)
        print(f"{world}: {worlds[world]['findings']}", file=sys.stderr)
    report = {
        "schema": "rheo-continuation-coherence-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "note": "E4j decomposition only: classifies canonical walk frames by trace handoff state and reports per-class L2/L3 axes, source-index progress, and source luminance/contrast gaps. Diagnostic, not promotion.",
        "selftest": selftest,
        "worlds": worlds,
        "pass": bool(selftest["pass"] and all(
            world["findings"]["all_frame_classes"]["inferred"] > 0
            for world in worlds.values()
        )),
    }
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({
        "pass": report["pass"],
        "digest": report["digest"],
        "worlds": {name: row["findings"] for name, row in worlds.items()},
    }, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
