#!/usr/bin/env python3
"""Multi-level source-video coherence gate for free-roam renders and clips.

The single free-roam capability gate (I4) only checks support, clock, free
look, temporal jumps and a global p-set histogram similarity against the
whole-video scan.  That is necessary but not sufficient: a render can pass it
while collapsing into an unrelated procedural room after the observed start.

This gate reports four separate levels and never hides a failed level behind a
single score:

  L0 observed_start         rendered start frame against the best matching
                            certified observed-span source frame (I1 metrics;
                            frozen CIP thresholds).
  L1 observed_span          held-out observed-pose capture ledger (I1/I2/I3)
                            when available; missing evidence stays pending.
  L2 continuation_identity  every post-start frame against the observed-span
                            source pool: palette/field layout, motif/edge,
                            organic and landmark/chroma similarity (I3 axes,
                            x6 floors), plus generic/rectangular negative
                            controls and the observed-span p-set distribution.
  L3 continuation_structure best matching source frame structural agreement
                            (I1/SSIM/edge/luma correlation), detail retention
                            and visual identity retention from the observed
                            start.

A clip passes only when all required levels are present and pass.

Usage:
  python3 scripts/coherence_levels_gate.py --world q2_clean3 \
      --clip out/1397_q2_holomovement_4s.mp4 \
      --label 1397_q2 --out /mnt/storage/opencode/coherence/levels/1397_q2.json
  python3 scripts/coherence_levels_gate.py --world q2_clean3 --frames-dir DIR \
      --source-dir DIR --out report.json
"""
from __future__ import annotations

import argparse
import glob
import hashlib
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import coherence_gate as cg  # noqa: E402
import free_roam_gate as frg  # noqa: E402
import source_fidelity_gate as sf  # noqa: E402
import x6_visual_identity_gate as vg  # noqa: E402

SCHEMA = "rheo-coherence-levels/1"
WORLD_ROOTS = {
    "q2_clean3": "/mnt/storage/opencode/world_build/q2_clean3",
    "wolf30_501": "/mnt/storage/opencode/world_build/wolf30_501",
    "doom2_238": "/mnt/storage/opencode/world_build/doom2_238",
    "raptor_124": "/mnt/storage/opencode/world_build/raptor_124",
    "pacman_30": "/mnt/storage/opencode/world_build/pacman_30",
    "smb3_90": "/mnt/storage/opencode/world_build/smb3_90",
}
COHERENCE_LABELS = {
    "q2_clean3": "q2_rtx",
    "wolf30_501": "wolf30_501",
    "doom2_238": "doom2_238",
    "raptor_124": "raptor_124",
    "pacman_30": "pacman_30",
    "smb3_90": "smb3_90",
}
L2_FLOORS = {
    "visual_score": 0.72,
    "palette_field": 0.58,
    "motif_edge": 0.42,
    "organic": 0.50,
    "landmark_chroma": 0.40,
}
L3_FLOORS = {
    "best_i1_score": 0.45,
    "best_ssim": 0.50,
    "best_edge_iou": 0.25,
    "visual_retention": 0.72,
}
CONTROL_MARGIN = 0.02


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def resolve_world(world: str, bundle: str | None, source_dir: str | None) -> dict:
    root = Path(WORLD_ROOTS.get(world, world))
    manifest_path = root / "build_manifest.json"
    bundle_path = Path(bundle) if bundle else root / "unfolded.lvl"
    work = None
    if manifest_path.exists():
        bm = json.loads(manifest_path.read_text())
        config = bm.get("config") or {}
        if config.get("work"):
            work = Path(config["work"])
    if source_dir:
        src = Path(source_dir)
    elif work is not None and (work / "frames").exists():
        src = work / "frames"
    else:
        label = COHERENCE_LABELS.get(world, world)
        src = Path(f"/mnt/storage/opencode/coherence/{label}/observed_span_full/source")
    frames = sorted(
        Path(p)
        for p in glob.glob(str(src / "*"))
        if Path(p).suffix.lower() in (".png", ".jpg", ".jpeg")
    )
    if not frames:
        raise RuntimeError(f"no source frames in {src}")
    return {
        "world": world,
        "root": str(root),
        "bundle": str(bundle_path),
        "source_dir": str(src),
        "source_paths": [str(p) for p in frames],
        "covered_ledger": f"/mnt/storage/opencode/coherence/{COHERENCE_LABELS.get(world, world)}/observed_span_full/ledger.json",
    }


def load_clip_crops(clip: Path) -> tuple[list[np.ndarray], dict]:
    info = json.loads(
        subprocess.run(
            [
                "ffprobe", "-v", "error", "-print_format", "json",
                "-show_streams", "-show_format", str(clip),
            ],
            capture_output=True, text=True, check=True,
        ).stdout
    )
    video = next(s for s in info["streams"] if s.get("codec_type") == "video")
    meta = {
        "width": int(video.get("width", 0)),
        "height": int(video.get("height", 0)),
        "fps": video.get("r_frame_rate"),
        "codec": video.get("codec_name"),
        "duration_s": round(float(info.get("format", {}).get("duration", 0.0)), 3),
    }
    return sf.decode_clip_crops(clip), meta


def load_frame_dir_crops(path: Path) -> tuple[list[np.ndarray], dict]:
    files = sorted(
        p for p in path.iterdir()
        if p.suffix.lower() in (".png", ".jpg", ".jpeg")
    )
    if not files:
        raise RuntimeError(f"no frames in {path}")
    first = Image.open(files[0])
    meta = {
        "frames": len(files),
        "width": first.width,
        "height": first.height,
    }
    return [sf.crop_resize_image(Image.open(p)) for p in files], meta


def best_source_match(frame: np.ndarray, source_crops: list[np.ndarray]) -> dict:
    best_visual = None
    best_struct = None
    for index, src in enumerate(source_crops):
        v = vg.score_pairs([{"region": index, "src": src, "ren": frame}])
        if best_visual is None or v["visual_score"] > best_visual["visual_score"]:
            best_visual = {**v, "source_index": index}
            best_visual.pop("rows", None)
        s = cg.pair_coherence(src, frame)
        if best_struct is None or s["i1_score"] > best_struct["i1_score"]:
            best_struct = {**s, "source_index": index}
    return {"visual": best_visual, "structure": best_struct}


def best_control_match(frame: np.ndarray, source_crops: list[np.ndarray], *, kind: str) -> dict:
    if kind == "generic":
        image = vg.generic_closure_control(frame.shape)
    elif kind == "rect":
        image = vg.rectangular_grid_control(frame)
    else:
        raise ValueError(kind)
    best = None
    for index, src in enumerate(source_crops):
        v = vg.score_pairs([{"region": index, "src": src, "ren": image}])
        if best is None or v["visual_score"] > best["visual_score"]:
            best = {**v, "source_index": index}
            best.pop("rows", None)
    return best


def mean_axes(rows: list[dict]) -> dict:
    keys = ("visual_score", "palette_field", "motif_edge", "organic", "landmark_chroma")
    return {k: round(float(np.mean([r[k] for r in rows])), 4) for k in keys}


def evaluate_observed_span(path: Path) -> dict:
    if not path.exists():
        return {
            "status": "pending_missing_capture",
            "available": False,
            "pass": False,
            "ledger": str(path),
        }
    ledger = json.loads(path.read_text())
    instruments = ledger.get("instruments") or {}
    i1 = instruments.get("I1") or {}
    i2 = instruments.get("I2") or {}
    i3 = instruments.get("I3") or {}
    i1m = i1.get("matched") or {}
    i2m = i2.get("matched") or {}

    def stat(block: dict, key: str):
        value = (block.get(key) or {}).get("mean")
        return round(float(value), 4) if isinstance(value, (int, float)) else None

    passed = bool(
        i1.get("pass") and i2.get("pass") and i3.get("pass")
        if i1 and i2 and i3
        else ledger.get("pass")
    )
    return {
        "status": "measured",
        "available": True,
        "pass": passed,
        "ledger": str(path),
        "ledger_digest": ledger.get("ledger_digest"),
        "i1_pass": bool(i1.get("pass")),
        "i2_pass": bool(i2.get("pass")),
        "i3_pass": bool(i3.get("pass")),
        "i1": {
            "mae": stat(i1m, "mae"),
            "luma_corr": stat(i1m, "luma_corr"),
            "ssim": stat(i1m, "ssim"),
            "edge_iou": stat(i1m, "edge_iou"),
            "i1_score": stat(i1m, "i1_score"),
        },
        "i2": {
            "i1_score": stat(i2m, "i1_score"),
            "pset_similarity": stat(i2m, "pset_similarity"),
            "n_pairs": i2m.get("n_pairs"),
        },
        "i3": {"axes": i3.get("axes")},
    }


def evaluate(
    world: str,
    frames: list[np.ndarray],
    source_crops: list[np.ndarray],
    *,
    frame_meta: dict,
    bundle: str,
    ledger_path: Path,
    trace_path: Path | None = None,
    manifest: dict | None = None,
    max_continuation_samples: int = 16,
) -> dict:
    if len(frames) < 2:
        raise RuntimeError("need at least two rendered frames")
    start_metrics = best_source_match(frames[0], source_crops)
    start_i1 = start_metrics["structure"]
    l0_pass = bool(
        start_i1["i1_score"] >= cg.THRESHOLDS["i1_score_min"]
        and start_i1["mae"] <= cg.THRESHOLDS["i1_mae_max"]
        and start_i1["luma_corr"] >= cg.THRESHOLDS["i1_luma_corr_min"]
        and start_i1["ssim"] >= cg.THRESHOLDS["i1_ssim_min"]
    )
    l0 = {
        "pass": l0_pass,
        "matched_source_index": start_metrics["visual"]["source_index"],
        "mae": round(start_i1["mae"], 5),
        "luma_corr": round(start_i1["luma_corr"], 5),
        "ssim": round(start_i1["ssim"], 5),
        "edge_iou": round(start_i1["edge_iou"], 5),
        "i1_score": round(start_i1["i1_score"], 5),
        "pset_similarity": round(start_i1["pset_similarity"], 5),
        "start_visual_score": round(start_metrics["visual"]["visual_score"], 5),
        "thresholds": {
            k: cg.THRESHOLDS[k]
            for k in ("i1_score_min", "i1_mae_max", "i1_luma_corr_min", "i1_ssim_min")
        },
    }

    # All post-start frames are free-roam/continuation, not only post-handoff
    # frames: moving the observed field is a projection too, and cannot be
    # excused just because the hard handoff has not fired yet.
    count = len(frames) - 1
    samples = min(max_continuation_samples, count)
    indices = sorted(set(np.linspace(1, len(frames) - 1, samples).astype(int).tolist()))
    rows = []
    for index in indices:
        frame = frames[index]
        match = best_source_match(frame, source_crops)
        rows.append({
            "frame": int(index),
            "visual": match["visual"],
            "structure": match["structure"],
        })

    visual_axes = mean_axes([r["visual"] for r in rows])
    structure_axes = {
        "best_i1_score": round(float(np.mean([r["structure"]["i1_score"] for r in rows])), 4),
        "best_luma_corr": round(float(np.mean([r["structure"]["luma_corr"] for r in rows])), 4),
        "best_ssim": round(float(np.mean([r["structure"]["ssim"] for r in rows])), 4),
        "best_edge_iou": round(float(np.mean([r["structure"]["edge_iou"] for r in rows])), 4),
    }
    generic_rows = [
        best_control_match(frames[i], source_crops, kind="generic") for i in indices
    ]
    rect_rows = [
        best_control_match(frames[i], source_crops, kind="rect") for i in indices
    ]
    control_generic = mean_axes(generic_rows)
    control_rect = mean_axes(rect_rows)
    control_ok = bool(
        visual_axes["visual_score"] >= control_generic["visual_score"] + CONTROL_MARGIN
        and visual_axes["visual_score"] >= control_rect["visual_score"] + CONTROL_MARGIN
    )

    source_dist = frg.pset_distribution(source_crops)
    cont_dist = frg.pset_distribution([frames[i] for i in indices])
    span_pset, span_pset_parts = frg.pset_similarity(source_dist, cont_dist)
    span_pset_ok = bool(span_pset >= cg.THRESHOLDS["i2_pset_sim_min"])

    floors_ok = {
        key: bool(visual_axes[key] >= floor) for key, floor in L2_FLOORS.items()
    }
    l2_pass = bool(all(floors_ok.values()) and control_ok and span_pset_ok)
    l2 = {
        "pass": l2_pass,
        "sample_frames": [int(i) for i in indices],
        "axes": visual_axes,
        "floors": L2_FLOORS,
        "floors_ok": floors_ok,
        "controls": {
            "generic_closure": control_generic,
            "rectangular_grid": control_rect,
            "margin": CONTROL_MARGIN,
            "margin_vs_generic": round(
                visual_axes["visual_score"] - control_generic["visual_score"], 4
            ),
            "margin_vs_rect": round(
                visual_axes["visual_score"] - control_rect["visual_score"], 4
            ),
            "controls_ok": control_ok,
        },
        "observed_span_pset_similarity": round(float(span_pset), 4),
        "observed_span_pset_parts": {k: round(float(v), 4) for k, v in span_pset_parts.items()},
        "observed_span_pset_threshold": cg.THRESHOLDS["i2_pset_sim_min"],
        "observed_span_pset_ok": span_pset_ok,
    }

    visual_retention = float(
        visual_axes["visual_score"] / max(l0["start_visual_score"], 1.0e-6)
    )
    structure_floors_ok = {
        key: bool(structure_axes[key] >= floor) for key, floor in L3_FLOORS.items()
        if key != "visual_retention"
    }
    retention_ok = bool(visual_retention >= L3_FLOORS["visual_retention"])
    l3_pass = bool(all(structure_floors_ok.values()) and retention_ok)
    l3 = {
        "pass": l3_pass,
        "axes": structure_axes,
        "floors": L3_FLOORS,
        "floors_ok": structure_floors_ok,
        "visual_retention": round(visual_retention, 4),
        "visual_retention_ok": retention_ok,
    }

    l1 = evaluate_observed_span(ledger_path)
    observed_share = (manifest or {}).get("observed_share") if isinstance(manifest, dict) else None
    if isinstance(observed_share, dict):
        observed_count = int(observed_share.get("observed_frames") or 0)
        inferred_count = int(observed_share.get("inferred_frames") or 0)
        total = observed_count + inferred_count
        inferred_share = (inferred_count / total) if total > 0 else 0.0
        novelty = {
            "status": "measured",
            "available": True,
            "pass": bool(inferred_count > 0 and inferred_share >= 0.5),
            "observed_frames": observed_count,
            "inferred_frames": inferred_count,
            "inferred_frame_share": round(inferred_share, 4),
            "rule": "inferred continuation must be the majority of frames (>=0.5); observed-page replay is not free-roam continuation",
        }
    else:
        novelty = {
            "status": "pending_missing_manifest",
            "available": False,
            "pass": False,
            "rule": "manifest observed_share is required to certify inferred continuation vs observed-page replay",
        }
    trace_info = None
    if trace_path is not None and trace_path.exists():
        events = [
            json.loads(line)
            for line in trace_path.read_text().splitlines()
            if line.strip()
        ]
        handoffs = [e for e in events if e.get("event") == "handoff"]
        hidden = [e for e in handoffs if e.get("hidden")]
        trace_info = {
            "handoff_events": len(handoffs),
            "first_hidden_frame": hidden[0].get("frame") if hidden else None,
            "observed_frames": (hidden[0].get("frame") if hidden else len(frames)),
        }

    complete = bool(l1["available"] and novelty["available"])
    passed = bool(complete and l0_pass and l2_pass and l3_pass and novelty["pass"])
    pending = []
    if not l1["available"]:
        pending.append("observed_span")
    if not novelty["available"]:
        pending.append("novel_continuation_manifest")
    report = {
        "schema": SCHEMA,
        "label": None,
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "world": world,
        "bundle": str(Path(bundle).resolve()) if Path(bundle).exists() else bundle,
        "frame_source": frame_meta,
        "frames": len(frames),
        "continuation_frames": int(count),
        "levels": {
            "observed_start": l0,
            "observed_span": l1,
            "continuation_identity": l2,
            "continuation_structure": l3,
            "novel_continuation": novelty,
        },
        "complete": complete,
        "pending": pending,
        "pass": passed,
        "trace": trace_info,
        "per_frame": [
            {
                "frame": r["frame"],
                "visual_score": round(r["visual"]["visual_score"], 4),
                "palette_field": round(r["visual"]["palette_field"], 4),
                "motif_edge": round(r["visual"]["motif_edge"], 4),
                "organic": round(r["visual"]["organic"], 4),
                "landmark_chroma": round(r["visual"]["landmark_chroma"], 4),
                "best_source_visual": int(r["visual"]["source_index"]),
                "best_i1_score": round(r["structure"]["i1_score"], 4),
                "best_ssim": round(r["structure"]["ssim"], 4),
                "best_edge_iou": round(r["structure"]["edge_iou"], 4),
                "best_source_structure": int(r["structure"]["source_index"]),
            }
            for r in rows
        ],
    }
    return report


def self_test() -> dict:
    """Synthetic controls: source passes, generic closure and shuffle fail."""
    checks = []
    yy, xx = np.mgrid[0:360, 0:640]
    synthetic = np.zeros((360, 640, 3), dtype=np.uint8)
    synthetic[..., 0] = (40 + (xx * 160 // 640)).astype(np.uint8)
    synthetic[..., 1] = (50 + (yy * 140 // 360)).astype(np.uint8)
    synthetic[..., 2] = (((xx // 40 + yy // 30) % 2) * 150 + 40).astype(np.uint8)
    source = [sf.crop_resize_image(Image.fromarray(synthetic))]
    synthetic_manifest = {
        "observed_share": {
            "observed_frames": 0,
            "inferred_frames": 2,
            "observed_frame_share": 0.0,
        }
    }
    exact = evaluate(
        "smb3_90", [source[0], source[0]], source,
        frame_meta={"synthetic": "exact"},
        bundle="synthetic",
        ledger_path=Path("/nonexistent"),
        manifest=synthetic_manifest,
    )
    checks.append({"label": "exact source start passes L0", "ok": exact["levels"]["observed_start"]["pass"]})
    checks.append({"label": "exact source continuation passes L2/L3", "ok": exact["levels"]["continuation_identity"]["pass"] and exact["levels"]["continuation_structure"]["pass"]})

    generic = np.asarray(vg.generic_closure_control((180, 320, 3)))
    generic_report = evaluate(
        "smb3_90", [source[0], generic], source,
        frame_meta={"synthetic": "generic"},
        bundle="synthetic",
        ledger_path=Path("/nonexistent"),
        manifest=synthetic_manifest,
    )
    checks.append({
        "label": "generic closure fails continuation identity",
        "ok": not generic_report["levels"]["continuation_identity"]["pass"],
    })
    checks.append({
        "label": "generic closure fails continuation structure",
        "ok": not generic_report["levels"]["continuation_structure"]["pass"],
    })
    missing = evaluate(
        "smb3_90", [source[0], source[0]], source,
        frame_meta={"synthetic": "missing_ledger"},
        bundle="synthetic",
        ledger_path=Path("/nonexistent"),
        manifest=synthetic_manifest,
    )
    checks.append({
        "label": "missing observed-span ledger stays pending and blocks pass",
        "ok": (not missing["pass"]) and "observed_span" in missing["pending"],
    })
    replay = evaluate(
        "smb3_90", [source[0], source[0]], source,
        frame_meta={"synthetic": "observed_replay"},
        bundle="synthetic",
        ledger_path=Path("/nonexistent"),
        manifest={"observed_share": {"observed_frames": 2, "inferred_frames": 0,
                                    "observed_frame_share": 1.0}},
    )
    checks.append({
        "label": "observed-page replay fails novel continuation",
        "ok": (not replay["levels"]["novel_continuation"]["pass"]) and not replay["pass"],
    })
    no_manifest = evaluate(
        "smb3_90", [source[0], source[0]], source,
        frame_meta={"synthetic": "missing_manifest"},
        bundle="synthetic",
        ledger_path=Path("/nonexistent"),
    )
    checks.append({
        "label": "missing observed-share manifest blocks free-roam pass",
        "ok": (not no_manifest["pass"]) and "novel_continuation_manifest" in no_manifest["pending"],
    })
    return {"selftest": "pass" if all(c["ok"] for c in checks) else "fail", "checks": checks}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--world", required=True)
    parser.add_argument("--clip", type=Path)
    parser.add_argument("--frames-dir", type=Path)
    parser.add_argument("--source-dir", type=Path)
    parser.add_argument("--bundle", type=Path)
    parser.add_argument("--ledger", type=Path)
    parser.add_argument("--trace", type=Path)
    parser.add_argument("--manifest", type=Path)
    parser.add_argument("--label")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--max-continuation-samples", type=int, default=16)
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        payload = self_test()
        print(json.dumps(payload, indent=2))
        return 0 if payload["selftest"] == "pass" else 1

    if bool(args.clip) == bool(args.frames_dir):
        parser.error("exactly one of --clip or --frames-dir is required")
    world = resolve_world(args.world, str(args.bundle) if args.bundle else None,
                          str(args.source_dir) if args.source_dir else None)
    source_crops = [sf.crop_resize_image(Image.open(p)) for p in world["source_paths"]]
    if args.clip:
        frames, meta = load_clip_crops(args.clip)
        meta["kind"] = "clip"
        meta["path"] = str(args.clip.resolve())
    else:
        frames, meta = load_frame_dir_crops(args.frames_dir)
        meta["kind"] = "frames_dir"
        meta["path"] = str(args.frames_dir.resolve())
    ledger_path = args.ledger if args.ledger else Path(world["covered_ledger"])
    manifest_path = args.manifest
    if manifest_path is None and args.frames_dir is not None:
        sibling = args.frames_dir.parent / f"{args.frames_dir.name}.manifest.json"
        if sibling.exists():
            manifest_path = sibling
    manifest = None
    if manifest_path is not None and manifest_path.exists():
        try:
            manifest = json.loads(manifest_path.read_text())
            meta["manifest"] = str(manifest_path.resolve())
        except Exception:
            manifest = None
    report = evaluate(
        args.world,
        frames,
        source_crops,
        frame_meta=meta,
        bundle=world["bundle"],
        ledger_path=ledger_path,
        trace_path=args.trace,
        manifest=manifest,
        max_continuation_samples=args.max_continuation_samples,
    )
    report["label"] = args.label or (
        args.clip.stem if args.clip else args.frames_dir.name
    )
    report["source_dir"] = world["source_dir"]
    report["digest"] = canonical_digest(report)
    text = json.dumps(report, indent=2) + "\n"
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text)
    levels = report["levels"]
    print(json.dumps({
        "label": report["label"],
        "pass": report["pass"],
        "complete": report["complete"],
        "pending": report["pending"],
        "observed_start": {
            "pass": levels["observed_start"]["pass"],
            "i1_score": levels["observed_start"]["i1_score"],
        },
        "observed_span": {
            "available": levels["observed_span"]["available"],
            "pass": levels["observed_span"]["pass"],
        },
        "continuation_identity": {
            "pass": levels["continuation_identity"]["pass"],
            "axes": levels["continuation_identity"]["axes"],
        },
        "continuation_structure": {
            "pass": levels["continuation_structure"]["pass"],
            "axes": levels["continuation_structure"]["axes"],
            "visual_retention": levels["continuation_structure"]["visual_retention"],
        },
        "novel_continuation": levels["novel_continuation"],
        "out": str(args.out) if args.out else None,
        "digest": report["digest"],
    }, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
