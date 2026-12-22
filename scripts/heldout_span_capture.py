#!/usr/bin/env python3
"""Add unseen evidence holdout poses to an observed-span capture.

The bundle OBSV section contains the evidence fit split only. This script
verifies that split, binds the evidence holdout cameras through the fit-only
OBSV anchors, calibrates exposure on fit poses only, renders the holdout
poses, and merges them into the C1 pose map as `heldout: true` pairs with
`seed_heldout: true`. No holdout source image enters seed construction.

Usage:
  python3 scripts/heldout_span_capture.py --bundle B.lvl --work DIR \
      --span-dir SPAN --out DIR
"""
from __future__ import annotations

import argparse
import json
import shutil
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import heldout_truth_gate as htg  # noqa: E402
import rheo_measure as M  # noqa: E402

SCHEMA_POSE_MAP = "rheo-pose-map/1"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bundle", required=True)
    parser.add_argument("--work", required=True, help="build work dir with evidence.json/frames")
    parser.add_argument("--span-dir", required=True, help="observed_span_capture output dir")
    parser.add_argument("--out", required=True)
    parser.add_argument("--label", default="q2_span")
    parser.add_argument("--tmp", default="/tmp/opencode/heldout_span_capture")
    args = parser.parse_args()

    bundle = Path(args.bundle)
    work = Path(args.work)
    span_dir = Path(args.span_dir)
    out = Path(args.out)
    tmp = Path(args.tmp)
    tmp.mkdir(parents=True, exist_ok=True)

    ev = json.loads((work / "evidence.json").read_text())
    fit, hold, split_digest = htg.split_digest(ev)
    span_pm = json.loads((span_dir / "pose_map.json").read_text())
    span_names = sorted(
        Path(pair["source_path"]).stem.replace("view_", "")
        for pair in span_pm.get("pairs", [])
    )
    # The bundle OBSV names are the fit views only; holdout names must never
    # appear in the observed seed.
    capture_names = json.loads((span_dir / "capture.json").read_text()).get("names", [])
    seed_names = sorted(Path(name).name for name in capture_names)
    if set(seed_names) & set(hold):
        raise RuntimeError(f"seed OBSV leaks holdout cameras: {sorted(set(seed_names) & set(hold))}")
    if not set(fit).issubset(set(seed_names)):
        raise RuntimeError(f"seed OBSV missing fit cameras: {sorted(set(fit) - set(seed_names))}")

    row = htg.measure_world(
        args.label,
        bundle,
        work,
        tmp,
        fit_count=len(fit),
        hold_count=len(hold),
        bind_frame=True,
    )
    hold_used = row["holdout_used"]
    fit_used = row["fit_used"]
    if sorted(hold_used) != sorted(hold):
        raise RuntimeError(f"holdout sampling incomplete: {hold_used} vs {hold}")

    source_dir = out / "source"
    mask_dir = out / "masks"
    render_dir = out / "render"
    for folder in (source_dir, mask_dir, render_dir):
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)

    # Fit renders are the exact OBSV pose renders from observed_span_capture.
    fit_render_dir = span_dir / "render"
    fit_frames = sorted(fit_render_dir.glob("frame_*.png"))
    if len(fit_frames) < len(fit_used):
        raise RuntimeError(f"span render has {len(fit_frames)} frames, need {len(fit_used)}")
    pairs = []
    for index, pair in enumerate(span_pm["pairs"]):
        if index >= len(fit_used):
            break
        src_path = source_dir / f"view_{index:02d}.png"
        mask_path = mask_dir / f"mask_{index:02d}.png"
        shutil.copy2(pair["source_path"], src_path)
        shutil.copy2(pair["mask_path"], mask_path)
        dst_frame = render_dir / f"frame_{index:04d}.png"
        shutil.copy2(fit_frames[index], dst_frame)
        pairs.append(
            {
                **pair,
                "region": index,
                "source_frame": index,
                "render_frame": index,
                "source_path": str(src_path),
                "mask_path": str(mask_path),
                "heldout": False,
            }
        )

    combined_dir = tmp / args.label / "combined"
    combined_poses = json.loads((combined_dir / "poses.json").read_text())
    combined_record = combined_dir / "record"
    frame_offset = len(fit_used)
    for offset, name in enumerate(hold_used):
        source_raw = work / "frames" / name
        if not source_raw.exists():
            raise RuntimeError(f"missing holdout source frame {source_raw}")
        src_path = source_dir / f"holdout_{offset:02d}.png"
        Image.open(source_raw).convert("RGB").save(src_path)
        mask_raw = work / "observer_masks" / f"{name}.png"
        if not mask_raw.exists():
            raise RuntimeError(f"missing holdout observer mask {mask_raw}")
        mask_path = mask_dir / f"holdout_{offset:02d}.png"
        shutil.copy2(mask_raw, mask_path)
        render_raw = combined_record / f"frame_{frame_offset + offset:04d}.png"
        if not render_raw.exists():
            raise RuntimeError(f"missing holdout render {render_raw}")
        dst_frame = render_dir / f"frame_{len(pairs):04d}.png"
        shutil.copy2(render_raw, dst_frame)
        pose = combined_poses[frame_offset + offset]
        pairs.append(
            {
                "region": len(pairs),
                "source_frame": len(pairs),
                "render_frame": len(pairs),
                "holdout_name": name,
                "source_path": str(src_path),
                "mask_path": str(mask_path),
                "heldout": True,
                "pose": {
                    "position": pose["position"],
                    "yaw": pose["yaw"],
                    "pitch": pose["pitch"],
                    "roll": pose.get("roll", 0.0),
                    "fov_deg": pose["fov_deg"],
                },
            }
        )

    pose_map = {
        "schema": SCHEMA_POSE_MAP,
        "seed_heldout": True,
        "seed_fit_only": True,
        "fit_obsv_names": sorted(fit),
        "holdout_names": sorted(hold_used),
        "split_digest": split_digest,
        "pose_binding": row["pose_binding"],
        "exposure_from_fit": row["exposure_from_fit"],
        "pairs": pairs,
    }
    pose_map_path = out / "pose_map.json"
    pose_map_path.write_text(json.dumps(pose_map, indent=2) + "\n")
    report = {
        "schema": "rheo-heldout-span-capture/1",
        "bundle": str(bundle.resolve()),
        "span_dir": str(span_dir.resolve()),
        "out": str(out.resolve()),
        "fit_views": len(fit_used),
        "holdout_views": len(hold_used),
        "pairs": len(pairs),
        "seed_heldout": True,
        "seed_fit_only": True,
        "split_digest": split_digest,
        "pose_binding": row["pose_binding"],
        "exposure_from_fit": row["exposure_from_fit"],
        "holdout_fit": row["fit"]["mean"],
        "holdout_mean": row["holdout"]["mean"],
        "holdout_controls": row["controls"],
        "repeat_delta": row["repeat_pose_delta"],
        "pose_map": str(pose_map_path),
        "render_dir": str(render_dir),
    }
    (out / "capture.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
