#!/usr/bin/env python3
"""Phase E3r: consume packed support-splat charts in scene gauge with observer
mask and unbounded-depth gates for held-out geometry metrics and diagnostic
video frames (observed / predicted / persistence / error)."""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import support_splat_raycast_probe as ss  # noqa: E402

WORKS = {
    "q2_clean3": (
        Path("/mnt/storage/opencode/e3t_rebuild/q2_clean3/work"),
        Path("/mnt/storage/opencode/e3t_rebuild/q2_clean3/unfolded.lvl"),
    ),
    "pacman_30": (
        Path("/mnt/storage/opencode/e3t_rebuild/pacman_30/work"),
        Path("/mnt/storage/opencode/e3t_rebuild/pacman_30/unfolded.lvl"),
    ),
}
UNBOUNDED_DEPTH_M = 40.0
# Holdout rays deliberately avoid the 32x18 extraction grid so coverage and
# persistence comparisons cannot pass by exact sample alignment.
EVAL_GRID = (19, 33)


def load_scene_frame(bundle: Path) -> tuple[float, np.ndarray, np.ndarray]:
    with tempfile.TemporaryDirectory(prefix="scene_frame_") as td:
        out = Path(td)
        subprocess.run(
            [str(ROOT / "target/fast/dzog-tool"), "bundle", "unpack", str(bundle), str(out)],
            check=True, capture_output=True,
        )
        scene = json.loads((out / "sections/scene.bin").read_text())
        frame = scene["observed"]["frame"]
    return (
        float(frame["scale"]),
        np.asarray(frame["origin"], dtype=np.float64),
        np.asarray(frame["rotation"], dtype=np.float64),
    )


def masked_grid(
    work: Path, cam: dict, shape: tuple[int, int], grid_shape: tuple[int, int] = EVAL_GRID
) -> np.ndarray:
    gh, gw = grid_shape
    path = work / "observer_masks" / f"{cam['name']}.png"
    if not path.exists():
        return np.zeros((gh, gw), dtype=bool)
    mask = np.asarray(Image.open(path).convert("L"))
    height, width = shape
    out = np.zeros((gh, gw), dtype=bool)
    for gy in range(gh):
        sy = min(height - 1, int((gy + 0.5) * height / gh))
        for gx in range(gw):
            sx = min(width - 1, int((gx + 0.5) * width / gw))
            my = min(mask.shape[0] - 1, int(sy * mask.shape[0] / height))
            mx = min(mask.shape[1] - 1, int(sx * mask.shape[1] / width))
            out[gy, gx] = mask[my, mx] < 128
    return out


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def load_chart(seed_path: Path) -> dict:
    data = seed_path.read_bytes()
    length = struct.unpack_from("<I", data, 8)[0]
    payload = json.loads(data[12 : 12 + length])
    charts = payload.get("support_splat_charts", [])
    if not charts:
        raise RuntimeError(f"{seed_path}: no support_splat_charts")
    return charts[0]


def scene_gauge_view(
    evidence: dict,
    cam: dict,
    grid: np.ndarray,
    raw_shape: tuple[int, int],
    scale: float,
    origin: np.ndarray,
    rotation: np.ndarray,
) -> tuple[np.ndarray, list, list, list]:
    directions, observed, normals = ss.view_rays(evidence, cam, grid, raw_shape)
    center = np.asarray(cam["center"], dtype=np.float64)
    ray_origin = scale * (rotation @ center - origin)
    dirs_world = (rotation @ np.asarray(directions, dtype=np.float64).T).T
    normals_world = (rotation @ np.asarray(normals, dtype=np.float64).T).T
    observed_world = [float(v * scale) if v > 0.05 else 0.0 for v in observed]
    return ray_origin, dirs_world.tolist(), observed_world, normals_world.tolist()


def filtered_grid(
    evidence: dict,
    work: Path,
    cam: dict,
    raw: np.ndarray,
    grid_shape: tuple[int, int] = EVAL_GRID,
) -> np.ndarray:
    _, grid = ss.grids(evidence, cam, raw, grid_shape)
    grid[masked_grid(work, cam, raw.shape, grid_shape)] = np.nan
    grid[grid > UNBOUNDED_DEPTH_M] = np.nan
    return grid


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path,
                        default=Path("/mnt/storage/opencode/chart_closure_probe/support_splat_chart_probe.json"))
    parser.add_argument("--render-dir", type=Path,
                        default=Path("/mnt/storage/opencode/chart_closure_probe/support_splat_chart_frames"))
    parser.add_argument("--video-out", type=Path,
                        default=ROOT / "out/1409_support_splat_probe_corrected_4s.mp4")
    parser.add_argument("--sheet", type=Path,
                        default=ROOT / "out/1409_support_splat_probe_contact.png")
    args = parser.parse_args()
    worlds = []
    # Synthetic control packed as a SupportSplatChart.
    fit, norms = [], []
    for y in range(-2, 3):
        for x in range(-2, 3):
            fit.append([x * 0.2, y * 0.2, 2.0])
            norms.append([0.0, 0.0, 1.0])
    for y in range(-3, 4):
        for z in range(-3, 4):
            fit.append([5.0, y * 0.2, 2.0 + z * 0.2])
            norms.append([1.0, 0.0, 0.0])
    worlds.append({
        "name": "control/splat",
        "chart": {"rank": 3, "fit_views": 1, "splat_radius": 0.25, "points": fit, "normals": norms},
        "views": [{
            "name": "view",
            "ray_origin": [0.0, 0.0, 0.0],
            "directions": [[0.0, 0.0, 1.0]] * 4,
            "observed_depths": [2.0] * 4,
            "baseline_depths": [3.0] * 4,
            "observed_normals": [[0.0, 0.0, 1.0]] * 4,
            "grid": [2, 2],
        }],
    })
    metadata = {}
    args.render_dir.mkdir(parents=True, exist_ok=True)
    for world, (work, bundle) in WORKS.items():
        seed = work / "holomovement_seed.hseed4"
        evidence_path = work / "evidence.json"
        if not seed.exists() or not evidence_path.exists() or not bundle.exists():
            metadata[world] = {"available": False}
            continue
        chart = load_chart(seed)
        evidence = json.loads(evidence_path.read_text())
        scale, origin, rotation = load_scene_frame(bundle)
        fit_cams = [c for c in evidence["cameras"] if c["split"] == "fit"]
        hold_cams = [c for c in evidence["cameras"] if c["split"] == "holdout"]
        depth_dir = work / "dp2_depth"
        fit_depths = {}
        for cam in fit_cams:
            path = depth_dir / f"{Path(cam['name']).stem}.npy"
            if path.exists():
                raw = np.load(path).astype(np.float64)
                fit_depths[cam["name"]] = filtered_grid(evidence, work, cam, raw)
        fit_centers = np.asarray([c["center"] for c in fit_cams], dtype=np.float64)
        views, names = [], []
        for cam in hold_cams:
            path = depth_dir / f"{Path(cam['name']).stem}.npy"
            if not path.exists():
                continue
            raw = np.load(path).astype(np.float64)
            grid = filtered_grid(evidence, work, cam, raw)
            center = np.asarray(cam["center"], dtype=np.float64)
            ray_origin, directions, observed, normals = scene_gauge_view(
                evidence, cam, grid, raw.shape, scale, origin, rotation
            )
            nearest = int(np.argmin(((fit_centers - center) ** 2).sum(axis=1)))
            base = fit_depths.get(
                fit_cams[nearest]["name"], np.full(EVAL_GRID, 2.0)
            )
            baseline = [
                float(v * scale) if np.isfinite(v) and v > 0.05 else 2.0 * scale
                for v in base.reshape(-1)
            ]
            views.append({
                "name": Path(cam["name"]).stem,
                "ray_origin": ray_origin.tolist(),
                "directions": directions,
                "observed_depths": observed,
                "baseline_depths": baseline,
                "observed_normals": normals,
                "grid": [EVAL_GRID[1], EVAL_GRID[0]],
            })
            names.append(Path(cam["name"]).stem)
        worlds.append({"name": f"world/{world}", "chart": chart, "views": views})
        metadata[world] = {
            "available": True,
            "frame_scale": scale,
            "packed_points": len(chart["points"]),
            "packed_fit_views": chart["fit_views"],
            "splat_radius": chart["splat_radius"],
            "views": names,
        }
    input_path = args.render_dir.parent / "support_splat_chart_input.json"
    input_path.write_text(json.dumps({"worlds": worlds}, separators=(",", ":")))
    with tempfile.TemporaryDirectory(prefix="splat_chart_") as td:
        report_path = Path(td) / "out.json"
        proc = subprocess.run(
            [
                "cargo", "run", "--profile", "fast", "--quiet",
                "-p", "rheo-holomovement", "--example", "support_splat_chart_probe", "--",
                str(input_path), "--out", str(report_path), "--render-dir", str(args.render_dir),
            ],
            cwd=ROOT, capture_output=True, text=True, timeout=1800,
        )
        if proc.returncode != 0:
            print(proc.stdout[-2000:], file=sys.stderr)
            print(proc.stderr[-2000:], file=sys.stderr)
            return 1
        raw = json.loads(report_path.read_text())
    rows = raw["rows"]
    control = next(r["evaluation"] for r in rows if r["name"].startswith("control/"))
    controls = {"packed_splat_control": {"pass": bool(
        control["candidate_depth_mae"] < 1.0e-6
        and control["improved_persistence"] and control["improved_shuffled"]
        and control["improved_normal"]
    ), **control}}
    controls_pass = all(r["pass"] for r in controls.values())
    agg = {}
    refusals = {}
    for row in rows:
        if not row["name"].startswith("world/"):
            continue
        world = row["name"].split("/")[1]
        if "evaluation" not in row:
            refusals[world] = refusals.get(world, 0) + 1
            continue
        ev = row["evaluation"]
        a = agg.setdefault(world, {"views": 0, "rays": 0, "hits": 0, "cand": 0.0,
                                   "pers": 0.0, "shuf": 0.0, "norm": 0.0,
                                   "shuf_norm": 0.0, "edge": 0.0, "base_edge": 0.0})
        hits, rays = ev["hits"], ev["rays"]
        a["views"] += 1; a["rays"] += rays; a["hits"] += hits
        a["cand"] += ev["candidate_depth_mae"] ** 2 * hits
        a["pers"] += ev["persistence_depth_mae"] ** 2 * hits
        a["shuf"] += ev["shuffled_normal_depth_mae"] ** 2 * rays
        a["norm"] += ev["normal_agreement"] * hits
        a["shuf_norm"] += ev["shuffled_normal_agreement"] * rays
        a["edge"] += ev["edge_iou"] * hits
        a["base_edge"] += ev["persistence_edge_iou"] * hits
    summary = {}
    for world, a in agg.items():
        hits, rays = max(a["hits"], 1), max(a["rays"], 1)
        summary[world] = {
            "views": a["views"], "coverage": round(a["hits"] / rays, 4),
            "candidate_depth_mae": round(float(np.sqrt(a["cand"] / hits)), 5),
            "persistence_depth_mae": round(float(np.sqrt(a["pers"] / hits)), 5),
            "shuffled_normal_depth_mae": round(float(np.sqrt(a["shuf"] / rays)), 5),
            "normal_agreement": round(a["norm"] / hits, 4),
            "shuffled_normal_agreement": round(a["shuf_norm"] / rays, 4),
            "edge_iou": round(a["edge"] / hits, 4),
            "persistence_edge_iou": round(a["base_edge"] / hits, 4),
        }
    # Build diagnostic video frames: hold each panel image for 12 frames.
    panel_paths = sorted(p for p in args.render_dir.glob("world_*.ppm"))
    video_frames = []
    for panel in panel_paths:
        image = Image.open(panel).convert("RGB")
        for _ in range(12):
            video_frames.append(image)
    if video_frames:
        args.video_out.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="splat_vid_") as td:
            for index, image in enumerate(video_frames):
                image.save(Path(td) / f"frame_{index:04d}.png")
            subprocess.run(
                [
                    "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
                    "-framerate", "24", "-i", str(Path(td) / "frame_%04d.png"),
                    "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
                    "-c:v", "libaom-av1", "-b:v", "0", "-crf", "30", "-cpu-used", "6",
                    "-row-mt", "1", "-pix_fmt", "yuv420p",
                    "-c:a", "aac", "-b:a", "96k", "-ar", "44100", "-ac", "2", "-shortest",
                    "-movflags", "+faststart", str(args.video_out),
                ],
                cwd=ROOT, check=True,
            )
        selected = panel_paths[:2] + panel_paths[4:6]
        sheet = Image.new("RGB", (640, 360), (8, 8, 12))
        for index, panel in enumerate(selected[:4]):
            sheet.paste(Image.open(panel).convert("RGB"), ((index % 2) * 320, (index // 2) * 180))
        args.sheet.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(args.sheet)
    report = {
        "schema": "rheo-support-splat-chart-probe/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "input_digest": hashlib.sha256(input_path.read_bytes()).hexdigest(),
        "worlds": metadata, "controls": controls, "controls_pass": controls_pass,
        "summary": summary, "refusals": refusals, "rows": rows,
    }
    report["digest"] = canonical_digest(report)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({"controls_pass": controls_pass, "digest": report["digest"],
                      "summary": summary, "video": str(args.video_out)}, indent=2))
    return 0 if controls_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
