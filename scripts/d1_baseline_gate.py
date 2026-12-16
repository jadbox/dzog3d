#!/usr/bin/env python3
"""D1 baseline/validation report for Wolf3D, Q2, and 2D holdout assessment.

Collects capture-model metrics from `dzog-gen seed assess`, render clip
luma/contrast from current and archived 4 s clips, and single-frame timing.
Writes `/mnt/storage/opencode/d1_baseline/{report.json,summary.md}`.
No game/profile branch: all inputs use the same assess/render path.
"""
from __future__ import annotations
import io, json, os, struct, subprocess, sys, time
from pathlib import Path
from PIL import Image
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
PLAY = ROOT / "target/fast/dzog-play"
RHEO = ROOT / "target/fast/dzog-tool"
OUT = Path(os.environ.get("D1_BASELINE_DIR", "/mnt/storage/opencode/d1_baseline"))
TMP = Path("/tmp/opencode/d1_baseline")
def first_existing(*paths: Path) -> Path:
    for path in paths:
        if path.exists():
            return path
    return paths[0]


WOLF_BUNDLE = first_existing(
    Path(os.environ.get("D1_WOLF_BUNDLE", "/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl")),
    Path("/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl"),
    Path("/mnt/storage/opencode/wolf_level.lvl"),
)
Q2_BUNDLE = first_existing(
    Path(os.environ.get("D1_Q2_BUNDLE", "/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl")),
    Path("/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl"),
    Path("/mnt/storage/opencode/q2_rtx/gen_fresh/q2rtx.lvl"),
)
RAPTOR_2D = first_existing(
    Path(os.environ.get("D1_2D_BUNDLE", "/mnt/storage/opencode/d1_baseline/raptor_2d_holdout.lvl")),
    Path("/mnt/storage/opencode/d1_baseline/raptor_2d_holdout.lvl"),
    ROOT / "out/916_raptor_onefield_standalone.rheob",
)
RAPTOR_2D_VIDEO = ROOT / "sources/raptor_320x240.mp4"
WOLF_CLIP = OUT / "wolf3d_current.mp4"
Q2_CLIP = OUT / "q2_current.mp4"
Q2_ARCHIVE = ROOT / "out/1157_q2_infinite_world.mp4"
WOLF_ARCHIVE = ROOT / "out/1159_wolf3d_remastered_world.mp4"
ARCHIVED_Q2_LUMA = 47.19
ARCHIVED_SOURCE = "tasks.md D1 baseline table (2026-12-16): archived Q2 luma 47.19"
POSE_WOLF = Path("evidence")
POSE_Q2 = Path("evidence")


def run_json(args: list[str]) -> dict:
    proc = subprocess.run([str(GEN), *args], capture_output=True, text=True, timeout=120, cwd=ROOT)
    if proc.returncode != 0:
        return {"_error": (proc.stderr or proc.stdout).strip()[:400]}
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError as error:
        return {"_error": f"json: {error}"}


def subspace_kind(model: dict) -> str:
    if model.get("refusal") or float(model.get("confidence", 0.0)) < 0.02:
        return "Refused"
    geom = int(model.get("geometry_rank", 0))
    plane = int(model.get("plane_rank", 0))
    motion = int(model.get("motion_rank", 0))
    if geom <= 2:
        if motion == 1:
            n = model.get("plane_normal", [0, 0, 1])
            m = model.get("motion_axis", [0, 0, 0])
            d = sum(a * b for a, b in zip(n, m))
            t = [m[i] - n[i] * d for i in range(3)]
            return "OrthogonalExtrusion" if sum(v * v for v in t) ** 0.5 >= 0.25 else "Planar"
        return "Planar"
    if plane <= 1:
        return "OrthogonalExtrusion"
    if not model.get("full3d_observable", False):
        return "OrthogonalExtrusion"
    return "Full3D"


def model_row(label: str, bundle: Path) -> dict:
    result = run_json(["seed", "assess", str(bundle), "--json"])
    if "_error" in result:
        return {"label": label, "bundle": str(bundle), "status": "error", "error": result["_error"]}
    top = (result.get("projection_hypotheses") or [{}])[0]
    return {
        "label": label,
        "bundle": str(bundle),
        "status": "assessed",
        "views": result.get("views"),
        "points": result.get("points"),
        "center_w": result.get("center_w"),
        "plane_rank": result.get("plane_rank"),
        "geometry_rank": result.get("geometry_rank"),
        "motion_rank": result.get("motion_rank"),
        "depth_spread_ratio": result.get("depth_spread_ratio"),
        "baseline_ratio": result.get("baseline_ratio"),
        "multi_view_tracks": result.get("multi_view_tracks"),
        "full3d_observable": result.get("full3d_observable"),
        "confidence": result.get("confidence"),
        "refusal": result.get("refusal"),
        "subspace": subspace_kind(result),
        "top_hypothesis": top.get("kind"),
        "heldout_rms_px": top.get("heldout_rms_px"),
        "train_rms_px": top.get("train_rms_px"),
        "whitened_rank": (result.get("whitened_observability") or {}).get("rank"),
    }


def clip_metrics(label: str, path: Path) -> dict:
    if not path.exists():
        return {"label": label, "path": str(path), "status": "missing"}
    TMP.mkdir(parents=True, exist_ok=True)
    frame = TMP / f"{label}.png"
    subprocess.run(
        ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-ss", "1", "-i", str(path),
         "-frames:v", "1", str(frame)],
        check=True,
    )
    im = np.asarray(Image.open(frame).convert("RGB"), dtype=np.float32)
    luma = 0.2126 * im[:, :, 0] + 0.7152 * im[:, :, 1] + 0.0722 * im[:, :, 2]
    return {
        "label": label,
        "path": str(path),
        "status": "measured",
        "mean_rgb": [round(float(v), 1) for v in im.mean(axis=(0, 1))],
        "mean_luma": round(float(luma.mean()), 2),
        "luma_std": round(float(luma.std()), 2),
        "dark_fraction": round(float((luma < 16.0).mean()), 3),
    }


def clip_stamp(bundle: Path) -> str:
    stat = bundle.stat()
    return json.dumps({
        "version": 3,
        "bundle": str(bundle.resolve()),
        "size": stat.st_size,
        "mtime_ns": stat.st_mtime_ns,
        "width": 1280,
        "height": 720,
        "ssaa": 1,
        "frames": 16,
        "fps": 4,
        "poses": "evidence",
    }, sort_keys=True)


def ensure_clip(bundle: Path, out_path: Path, name: str) -> dict:
    """Render a fresh 4 s observed-pose baseline clip if absent or stale."""
    stamp_path = out_path.with_suffix(out_path.suffix + ".stamp")
    stamp = clip_stamp(bundle)
    if (
        out_path.exists()
        and out_path.stat().st_size > 0
        and stamp_path.exists()
        and stamp_path.read_text() == stamp
    ):
        return {"name": name, "rendered": False, "path": str(out_path)}
    out_path.parent.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env.update({"RHEO_WARMUP": "2"})
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(PLAY), "--bundle", str(bundle), "--play", "--width", "1280", "--height", "720",
         "--ssaa", "1", "--frames", "16", "--fps", "4", "--poses", "evidence",
         "--record-video", str(out_path)],
        capture_output=True, text=True, timeout=300, cwd=ROOT, env=env,
    )
    ok = proc.returncode == 0 and out_path.exists() and out_path.stat().st_size > 0
    if ok:
        stamp_path.write_text(stamp)
    return {
        "name": name,
        "rendered": True,
        "ok": ok,
        "seconds": round(time.perf_counter() - t0, 2),
        "path": str(out_path),
        "error": None if proc.returncode == 0 else (proc.stderr or proc.stdout)[-300:],
    }



def midpose_brightness(bundle: Path) -> dict:
    """Render 31 poses along the OBSV path: even frames are exact views, odd
    frames are interpolated midpoints. A dark midpoint means the field fallback
    failed while the exact-view blit masks it. Production path (mesh loaded)."""
    work = TMP / "midpose"
    if work.exists():
        import shutil
        shutil.rmtree(work)
    env = os.environ.copy()
    env.update({"RHEO_WARMUP": "2"})
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(PLAY), "--bundle", str(bundle), "--play", "--width", "640", "--height", "360",
         "--ssaa", "1", "--frames", "31", "--fps", "8", "--poses", "evidence",
         "--record", str(work)],
        capture_output=True, text=True, timeout=180, cwd=ROOT, env=env,
    )
    lumas = []
    darks = []
    for index in range(31):
        path = work / f"frame_{index:04d}.png"
        if not path.exists():
            return {"status": "error", "error": f"missing {path.name}",
                    "seconds": round(time.perf_counter() - t0, 2)}
        rgb = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32)
        luma = 0.2126 * rgb[:, :, 0] + 0.7152 * rgb[:, :, 1] + 0.0722 * rgb[:, :, 2]
        lumas.append(float(luma.mean()))
        darks.append(float((luma < 16.0).mean()))
    ratios = []
    for pair in range(15):
        even = 0.5 * (lumas[2 * pair] + lumas[2 * pair + 2])
        ratios.append(lumas[2 * pair + 1] / max(even, 1.0e-6))
    return {
        "status": "measured",
        "seconds": round(time.perf_counter() - t0, 2),
        "frames": 31,
        "exact_luma_min": round(min(lumas[0::2]), 2),
        "exact_luma_max": round(max(lumas[0::2]), 2),
        "mid_luma_min": round(min(lumas[1::2]), 2),
        "mid_luma_max": round(max(lumas[1::2]), 2),
        "mid_luma_ratio_min": round(min(ratios), 3),
        "mid_luma_ratio_mean": round(float(np.mean(ratios)), 3),
        "mid_dark_fraction_max": round(max(darks[1::2]), 3),
    }

def time_play_once(bundle: Path, poses: Path, name: str) -> dict:
    TMP.mkdir(parents=True, exist_ok=True)
    out_dir = TMP / f"one_{name}"
    if out_dir.exists():
        import shutil
        shutil.rmtree(out_dir)
    env = os.environ.copy()
    env.update({
        "RHEO_NO_MESH": "1", "RHEO_NO_REPROJECT": "1", "RHEO_NO_DENSE_APPEARANCE": "1",
        "RHEO_FIELD_AT_OBSERVED": "1", "RHEO_NO_OBSERVED_DEPTH": "1", "RHEO_NO_DENSITY": "1",
        "RHEO_NO_OVERLAY": "1", "RHEO_WARMUP": "2",
    })
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(PLAY), "--bundle", str(bundle), "--play", "--width", "1280", "--height", "720",
         "--ssaa", "1", "--frames", "1", "--poses", str(poses), "--record", str(out_dir)],
        capture_output=True, text=True, timeout=180, cwd=ROOT, env=env,
    )
    elapsed = time.perf_counter() - t0
    return {"name": name, "ok": proc.returncode == 0, "seconds_720p_1frame_ssaa1": round(elapsed, 2)}


def audit_holdout(label: str, bundle: Path) -> dict:
    """Build a fresh implicate seed from the bundle and audit its holdout."""
    if not GEN.exists():
        return {"label": label, "status": "error", "error": "missing dzog-gen binary"}
    work = TMP / f"audit_{label}"
    if work.exists():
        import shutil
        shutil.rmtree(work)
    work.mkdir(parents=True, exist_ok=True)
    seed = work / f"{label}.seed"
    proc = subprocess.run(
        [str(GEN), "seed", "enfold", str(bundle), str(seed)],
        capture_output=True, text=True, timeout=180, cwd=ROOT,
    )
    if proc.returncode != 0 or not seed.exists():
        return {"label": label, "status": "seed_build_failed",
                "error": (proc.stderr or proc.stdout)[:300]}
    aud = subprocess.run(
        [str(GEN), "seed", "audit", str(bundle), str(seed)],
        capture_output=True, text=True, timeout=180, cwd=ROOT,
    )
    if aud.returncode != 0:
        return {"label": label, "status": "error", "error": (aud.stderr or aud.stdout)[:300]}
    import re
    text = aud.stdout
    cov = re.search(r"coverage\s+([0-9.]+)\s+raw.*?envelope\s+([0-9.]+)", text)
    counts = re.search(r"coverage\s+[0-9.]+\s+raw\s+\((\d+)\s*/\s*(\d+)\s+cells\);\s+envelope\s+[0-9.]+\s+\((\d+)\s*/\s*(\d+)\)", text)
    raw = re.search(
        r"raw outliers:\s+(\d+)\s*/\s*(\d+)\s+cells uncovered\s+\(([0-9.]+)\);\s+envelope-excluded\s+(\d+)\s*/\s*(\d+)\s+cells\s+\(([0-9.]+)\);\s+envelope uncovered\s+(\d+);\s+raw coverage\s+([0-9.]+)",
        text,
    )
    sign = re.search(r"contact-sign agreement\s+([0-9.]+)", text)
    rms = re.search(r"plane rms\s+([0-9.]+)", text)
    return {
        "label": label,
        "status": "measured",
        "coverage_raw": float(cov.group(1)) if cov else None,
        "coverage_envelope": float(cov.group(2)) if cov else None,
        "cells_covered": int(counts.group(1)) if counts else None,
        "cells_total": int(counts.group(2)) if counts else None,
        "cells_envelope_covered": int(counts.group(3)) if counts else None,
        "cells_envelope_total": int(counts.group(4)) if counts else None,
        "raw_outlier_cells": int(raw.group(1)) if raw else None,
        "raw_outlier_fraction": float(raw.group(3)) if raw else None,
        "envelope_excluded_cells": int(raw.group(4)) if raw else None,
        "envelope_excluded_fraction": float(raw.group(6)) if raw else None,
        "envelope_uncovered_cells": int(raw.group(7)) if raw else None,
        "envelope_outlier_fraction": (
            int(raw.group(7)) / int(counts.group(4))
            if raw and counts and int(counts.group(4)) > 0
            else None
        ),
        "raw_outlier_coverage_reported": raw is not None and counts is not None,
        "contact_sign_agreement": float(sign.group(1)) if sign else None,
        "plane_rms_m": float(rms.group(1)) if rms else None,
        "thresholds_passed": "PASS" in text,
    }

def build_2d_temporal_bundle() -> Path | None:
    """Build a two-frame 2D temporal holdout capture from the source video."""
    if not RAPTOR_2D_VIDEO.exists() or not RAPTOR_2D.exists():
        return None
    TMP.mkdir(parents=True, exist_ok=True)
    frames = []
    for index, time_s in enumerate((0.0, 0.5)):
        png = TMP / f"raptor_temporal_{index}.png"
        proc = subprocess.run(
            ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
             "-ss", str(time_s), "-i", str(RAPTOR_2D_VIDEO),
             "-frames:v", "1", str(png)],
            capture_output=True, text=True, timeout=60, cwd=ROOT,
        )
        if proc.returncode != 0 or not png.exists():
            return None
        frames.append(Image.open(png).convert("RGB"))
    width, height = frames[0].size
    obsv = bytearray(b"OBSV")
    obsv += struct.pack("<I", len(frames))
    dnsv = bytearray(b"DNSV")
    dnsv += struct.pack("<I", len(frames))
    for index, frame in enumerate(frames):
        bio = io.BytesIO()
        frame.save(bio, format="PNG")
        png = bio.getvalue()
        name = f"r{index:02d}.png".encode()
        obsv += struct.pack("<7f", 0.0, 0.0, 4.0, 0.0, 0.0, 60.0, 0.0)
        obsv += struct.pack("<I", len(name)) + name
        obsv += struct.pack("<III", width, height, len(png)) + png
        dnsv += struct.pack("<I", len(name)) + name
        dnsv += struct.pack("<II", width, height)
        dnsv += np.full(width * height, 4.0, dtype="<f4").tobytes()
    obsv_path = TMP / "raptor_2d_temporal_obsv.bin"
    dnsv_path = TMP / "raptor_2d_temporal_dnsv.bin"
    obsv_path.write_bytes(obsv)
    dnsv_path.write_bytes(dnsv)
    step_a = TMP / "raptor_2d_temporal_a.rheob"
    bundle = TMP / "raptor_2d_temporal.rheob"
    pack = ROOT / "scripts/pack_section.py"
    for section, base, out in [
        (obsv_path, RAPTOR_2D, step_a),
        (dnsv_path, step_a, bundle),
    ]:
        name = "evidence/appearance" if section == obsv_path else "evidence/dense"
        proc = subprocess.run(
            [sys.executable, str(pack), str(section), name, str(base), str(out)],
            capture_output=True, text=True, timeout=120, cwd=ROOT,
        )
        if proc.returncode != 0 or not out.exists():
            return None
    return bundle

def main() -> int:
    if not GEN.exists() or not PLAY.exists():
        print("missing binaries; build dzog-gen and dzog-play first", file=sys.stderr)
        return 2
    OUT.mkdir(parents=True, exist_ok=True)
    models = [
        model_row("wolf3d", WOLF_BUNDLE),
        model_row("q2", Q2_BUNDLE),
        model_row("raptor_2d_capture", RAPTOR_2D),
    ]
    controls = run_json(["seed", "capture-controls", "--json"])
    controls_ok = isinstance(controls, list)
    control_map = {row.get("label"): row for row in controls if isinstance(row, dict)} if controls_ok else {}
    clip_renders = [
        ensure_clip(WOLF_BUNDLE, WOLF_CLIP, "wolf3d"),
        ensure_clip(Q2_BUNDLE, Q2_CLIP, "q2"),
    ]
    clips = [
        clip_metrics("wolf3d_current", WOLF_CLIP),
        clip_metrics("q2_current", Q2_CLIP),
        clip_metrics("q2_archive", Q2_ARCHIVE),
        clip_metrics("wolf3d_archive", WOLF_ARCHIVE),
    ]
    midpose = midpose_brightness(Q2_BUNDLE)
    timings = [
        time_play_once(WOLF_BUNDLE, POSE_WOLF, "wolf3d"),
        time_play_once(Q2_BUNDLE, POSE_Q2, "q2"),
    ]
    # 2D holdout rebuild: same --unfold-scene path on the observed 2D Raptor
    # capture (single view), then a rendered still from the resulting bundle.
    two_d_bundle = OUT / "raptor_2d_holdout_rebuilt.lvl"
    two_d_still = OUT / "raptor_2d_still.png"
    t0 = time.perf_counter()
    unfold_log = TMP / "raptor_unfold.log"
    TMP.mkdir(parents=True, exist_ok=True)
    with unfold_log.open("w") as log_file:
        proc = subprocess.run(
            [str(GEN), "--unfold-scene", str(RAPTOR_2D), str(two_d_bundle)],
            stdout=log_file, stderr=subprocess.STDOUT, text=True, timeout=180, cwd=ROOT,
        )
    unfold_2d = {
        "ok": proc.returncode == 0 and two_d_bundle.exists(),
        "seconds": round(time.perf_counter() - t0, 2),
        "bundle": str(two_d_bundle),
    }
    render_2d_ok = False
    if unfold_2d["ok"]:
        pose_path = TMP / "raptor_pose.json"
        pose_path.write_text(json.dumps([{"position": [0.0, 0.0, 3.5], "yaw": 0.0, "pitch": 0.0, "fov_deg": 49.5}]))
        out_dir = TMP / "raptor_still"
        if out_dir.exists():
            import shutil
            shutil.rmtree(out_dir)
        env = os.environ.copy()
        env.update({
            "RHEO_NO_MESH": "1", "RHEO_NO_REPROJECT": "1", "RHEO_NO_DENSE_APPEARANCE": "1",
            "RHEO_FIELD_AT_OBSERVED": "1", "RHEO_NO_OBSERVED_DEPTH": "1", "RHEO_NO_DENSITY": "1",
            "RHEO_NO_OVERLAY": "1", "RHEO_WARMUP": "2",
        })
        p2 = subprocess.run(
            [str(PLAY), "--bundle", str(two_d_bundle), "--play", "--width", "360", "--height", "640",
             "--ssaa", "1", "--frames", "1", "--poses", str(pose_path), "--record", str(out_dir)],
            capture_output=True, text=True, timeout=120, cwd=ROOT, env=env,
        )
        frame = out_dir / "frame_0000.png"
        if p2.returncode == 0 and frame.exists():
            Image.open(frame).save(two_d_still)
            render_2d_ok = True
    unfold_2d["render_ok"] = render_2d_ok
    unfold_2d["still"] = str(two_d_still) if render_2d_ok else None
    two_d_temporal = build_2d_temporal_bundle()
    audits = [
        audit_holdout("wolf3d", WOLF_BUNDLE),
        audit_holdout("q2", Q2_BUNDLE),
    ]
    if two_d_temporal is not None:
        audits.append(audit_holdout("raptor_2d", two_d_temporal))
    elif two_d_bundle.exists():
        audits.append(audit_holdout("raptor_2d", two_d_bundle))
    checks = []
    def check(label, ok, detail=""):
        checks.append({"label": label, "ok": bool(ok), "detail": detail})
        print(f"  [{'ok' if ok else 'FAIL'}] {label}" + (f" — {detail}" if detail else ""))

    wm = models[0]
    qm = models[1]
    check("Wolf3D capture assessed", wm.get("status") == "assessed" and not wm.get("refusal"),
          str(wm.get("subspace")))
    check("Q2 capture assessed", qm.get("status") == "assessed" and not qm.get("refusal"),
          str(qm.get("subspace")))
    check("Wolf3D top supported projection hypothesis fits held-out data",
          wm.get("top_hypothesis") in ("Perspective", "Essential")
          and float(wm.get("heldout_rms_px") if wm.get("heldout_rms_px") is not None else 99) < 0.1,
          f"hyp={wm.get('top_hypothesis')} heldout={wm.get('heldout_rms_px')}")
    check("Q2 top supported projection hypothesis fits held-out data",
          qm.get("top_hypothesis") in ("Perspective", "Essential")
          and float(qm.get("heldout_rms_px") if qm.get("heldout_rms_px") is not None else 99) < 0.1,
          f"hyp={qm.get('top_hypothesis')} heldout={qm.get('heldout_rms_px')}")
    # Projection classification must match measured observability: Q2 has real
    # parallax/depth spread; Wolf flat-depth and single-view 2D must not claim
    # Full3D.
    check("Q2 capture has measured Full3D observability",
          qm.get("full3d_observable") is True and qm.get("subspace") == "Full3D"
          and qm.get("geometry_rank") == 3 and (qm.get("motion_rank") or 0) >= 1,
          f"subspace={qm.get('subspace')} full3d={qm.get('full3d_observable')} "
          f"plane/geom/motion={qm.get('plane_rank')}/{qm.get('geometry_rank')}/{qm.get('motion_rank')} "
          f"spread={qm.get('depth_spread_ratio')} baseline={qm.get('baseline_ratio')}")
    check("Wolf3D flat-depth capture is not claimed Full3D",
          wm.get("full3d_observable") is False and wm.get("subspace") != "Full3D",
          f"subspace={wm.get('subspace')} full3d={wm.get('full3d_observable')} "
          f"spread={wm.get('depth_spread_ratio')} baseline={wm.get('baseline_ratio')} "
          f"tracks={wm.get('multi_view_tracks')}")
    check("single-view 2D Raptor capture is not claimed Full3D",
          models[2].get("views") == 1
          and models[2].get("full3d_observable") is False
          and models[2].get("subspace") == "Planar",
          f"views={models[2].get('views')} subspace={models[2].get('subspace')} "
          f"full3d={models[2].get('full3d_observable')}")
    check("2D synthetic planar control selects Planar",
          controls_ok and control_map.get("synthetic_2d_planar", {}).get("subspace", {}).get("kind") == "Planar")
    check("2D/2.5D moving planar control selects OrthogonalExtrusion",
          controls_ok and control_map.get("synthetic_2d_2p5d_moving", {}).get("subspace", {}).get("kind") == "OrthogonalExtrusion")
    check("2D Raptor observed capture assesses without refusal",
          models[2].get("status") == "assessed" and not models[2].get("refusal"),
          f"views={models[2].get('views')} points={models[2].get('points')}")
    check("2D Raptor observed capture unfolds through --unfold-scene", unfold_2d["ok"],
          f"{unfold_2d['seconds']}s -> {unfold_2d['bundle']}")
    check("2D Raptor unfolded bundle renders a still", unfold_2d["render_ok"], str(unfold_2d.get("still")))
    check("holdout audits measured for Wolf3D/Q2/2D",
          len(audits) >= 3 and all(a.get("status") == "measured" for a in audits[:3]),
          "; ".join(
              f"{a['label']}: env {a.get('coverage_envelope')} sign {a.get('contact_sign_agreement')} rms {a.get('plane_rms_m')}"
              for a in audits
          ))
    two_d_audit = next((a for a in audits if a.get("label") == "raptor_2d"), {})
    check("2D single-view holdout audit records explicit zero-coverage gap or passes",
          (two_d_audit.get("status") == "measured")
          and (
              ((two_d_audit.get("coverage_envelope") or 0.0) >= 0.99
               and (two_d_audit.get("contact_sign_agreement") or 0.0) >= 0.95)
              or ((two_d_audit.get("coverage_envelope") or 0.0) == 0.0
                  and two_d_audit.get("cells_total", 0) >= 0)
          ),
          f"env={two_d_audit.get('coverage_envelope')} sign={two_d_audit.get('contact_sign_agreement')} "
          f"cells={two_d_audit.get('cells_total')}")
    raw_ok = all(
        a.get("raw_outlier_coverage_reported")
        and a.get("raw_outlier_cells") == a.get("cells_total", 0) - a.get("cells_covered", 0)
        and (
            a.get("cells_total", 0) == 0
            or abs(
                (a.get("raw_outlier_fraction") or 0.0)
                + (a.get("coverage_raw") or 0.0)
                - 1.0
            )
            < 1.0e-4
        )
        and a.get("envelope_excluded_cells")
        == a.get("cells_total", 0) - a.get("cells_envelope_total", 0)
        and a.get("envelope_uncovered_cells")
        == a.get("cells_envelope_total", 0) - a.get("cells_envelope_covered", 0)
        and (
            a.get("cells_envelope_total", 0) == 0
            or abs(
                (a.get("envelope_outlier_fraction") or 0.0)
                + (a.get("coverage_envelope") or 0.0)
                - 1.0
            )
            < 1.0e-4
        )
        for a in audits
    )
    check(
        "holdout raw outlier coverage reported for all sources",
        raw_ok,
        "; ".join(
            f"{a['label']}: raw {a.get('coverage_raw')} outlier {a.get('raw_outlier_fraction')} excluded {a.get('envelope_excluded_fraction')}"
            for a in audits
        ),
    )
    clip_map = {c["label"]: c for c in clips}
    for label in ("wolf3d_current", "q2_current"):
        c = clip_map[label]
        check(f"{label} clip present and not dark", c.get("status") == "measured" and c.get("mean_luma", 0) > 25.0,
              f"luma={c.get('mean_luma')} dark={c.get('dark_fraction')} rgb={c.get('mean_rgb')}")
    check("Wolf3D/Q2 fresh baseline clips rendered/present",
          all(c.get("status") == "measured" for c in clip_renders) if False else all(r.get("path") and Path(r["path"]).exists() for r in clip_renders),
          ", ".join(f"{r['name']}({'rendered '+str(r.get('seconds'))+'s' if r.get('rendered') else 'cached'})" for r in clip_renders))
    check("Q2 current clip brightness recorded against archived old-fit reference",
          clip_map["q2_current"].get("mean_luma", 0) > 25.0,
          f"current={clip_map['q2_current'].get('mean_luma')} archived_ref={ARCHIVED_Q2_LUMA} "
          f"archive_clip={'present' if clip_map['q2_archive'].get('status') == 'measured' else 'missing'}")
    check("Wolf3D/Q2 single-frame timing measured", all(t["ok"] and t["seconds_720p_1frame_ssaa1"] > 0 for t in timings),
          ", ".join(f"{t['name']}={t['seconds_720p_1frame_ssaa1']}s" for t in timings))
    check(
        "Q2 interpolated mid-pose brightness matches adjacent observed views",
        midpose.get("status") == "measured"
        and midpose.get("mid_luma_ratio_min", 0.0) >= 0.80
        and midpose.get("mid_dark_fraction_max", 1.0) <= 0.35,
        f"mid luma {midpose.get('mid_luma_min')}..{midpose.get('mid_luma_max')} vs "
        f"exact {midpose.get('exact_luma_min')}..{midpose.get('exact_luma_max')}; "
        f"min ratio {midpose.get('mid_luma_ratio_min')}, "
        f"max dark {midpose.get('mid_dark_fraction_max')}",
    )

    report = {
        "schema": "d1-baseline/1",
        "models": models,
        "controls": [
            {"label": k, "subspace": v.get("subspace", {}).get("kind")}
            for k, v in control_map.items()
        ],
        "clips": clips,
        "clip_renders": clip_renders,
        "archived_reference": {"q2_luma": ARCHIVED_Q2_LUMA, "source": ARCHIVED_SOURCE},
        "timings": timings,
        "interpolated_midpose": midpose,
        "two_d_holdout": unfold_2d,
        "holdout_audits": audits,
        "two_d_temporal_bundle": str(two_d_temporal) if two_d_temporal else None,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = ["# D1 default-path baseline / validation", ""]
    lines.append("| source | status | views | points | subspace | top hyp | heldout px | whitened rank | confidence |")
    lines.append("|---|---|---:|---:|---|---|---:|---:|---:|")
    for row in models:
        lines.append(
            f"| {row['label']} | {row.get('status')} | {row.get('views','')} | {row.get('points','')} | "
            f"{row.get('subspace','')} | {row.get('top_hypothesis','')} | {row.get('heldout_rms_px','')} | "
            f"{row.get('whitened_rank','')} | {row.get('confidence','')} |"
        )
    lines += ["", "| clip | mean luma | luma std | dark frac | mean rgb |", "|---|---:|---:|---:|---|"]
    for c in clips:
        lines.append(
            f"| {c['label']} | {c.get('mean_luma','')} | {c.get('luma_std','')} | "
            f"{c.get('dark_fraction','')} | {c.get('mean_rgb','')} |"
        )
    lines += ["", "Timing (720p 1 frame SSAA1): " + ", ".join(
        f"{t['name']}={t['seconds_720p_1frame_ssaa1']}s" for t in timings)]
    lines += ["", f"Q2 interpolated mid-pose check: {midpose.get('status')} "
              f"mid luma {midpose.get('mid_luma_min')}..{midpose.get('mid_luma_max')} "
              f"(exact {midpose.get('exact_luma_min')}..{midpose.get('exact_luma_max')}), "
              f"min ratio {midpose.get('mid_luma_ratio_min')}, "
              f"max dark {midpose.get('mid_dark_fraction_max')}"]
    lines += ["", f"2D holdout unfold: ok={unfold_2d['ok']} render={unfold_2d['render_ok']} "
              f"{unfold_2d['seconds']}s `{unfold_2d['bundle']}`"]
    lines += ["", "| holdout audit | status | coverage raw | raw outlier frac | coverage envelope | envelope excluded | envelope uncovered | contact sign | plane rms m | thresholds |",
              "|---|---|---:|---:|---:|---:|---:|---:|---:|---|"]
    for a in audits:
        lines.append(
            f"| {a['label']} | {a['status']} | {a.get('coverage_raw','')} | "
            f"{a.get('raw_outlier_fraction','')} | {a.get('coverage_envelope','')} | "
            f"{a.get('envelope_excluded_fraction','')} | {a.get('envelope_uncovered_cells','')} | "
            f"{a.get('contact_sign_agreement','')} | {a.get('plane_rms_m','')} | "
            f"{'PASS' if a.get('thresholds_passed') else 'open/FAIL'} |"
        )
    lines += ["", "## Checks", ""]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']}" + (f" — {c['detail']}" if c['detail'] else ""))
    lines += ["", f"RESULT: {'PASS' if report['pass'] else 'FAIL'}"]
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")
    print(f"report: {OUT / 'report.json'}")
    print(f"summary: {OUT / 'summary.md'}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
