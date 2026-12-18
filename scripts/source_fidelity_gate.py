#!/usr/bin/env python3
"""F0.2 source-fidelity gate: measured source vs world/render fidelity.

Reads the canonical observed-world section, cached world report / unfold
diagnostics / play trace (verified against the bundle digest before reuse),
the source level frames and the recorded Holon clip.  No log parsing, no
renders, no scipy/cv2: numpy + PIL only.

Metrics are grouped into the three F0.2 axes:
  * level/contact: source contact graph vs closure/route/play graphs,
    held-out chronology prediction (20 x 15-frame blocks, blocks %4 == 3
    held out), portal/aperture/open-sky/extent relations, route coverage;
  * surface/material: cropped per-frame detail, sharpness, roughness, FFT
    radial bands, orientation, gradient anisotropy, structure-tensor
    coherence, chroma/luma histograms, edge continuity; world material/form
    statistics and wall-band form agreement;
  * objects/features: full-world feature p-sets vs generic residual-detector
    observations on up to 4 source frames/region, closure feature coverage,
    render detection distributions, observer-mask honesty.

Negative controls (video swap, frame shuffle, 20-px tile shuffle, static
single-region source, synthetic 8-chamber cyclic closure) run through the same
scoring functions.  The gate exits 0 only when structural/honesty/determinism
checks pass and every negative control scores below the matched world by the
frozen margin (generic closure is checked on level score, with an explicit
structural-failure fallback -- measured and reported honestly).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import struct
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
import zstandard
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast" / "dzog-gen"
DEFAULT_Q2 = Path("/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl")
DEFAULT_WOLF = Path("/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl")
def default_q2_clip() -> Path:
    """Canonical Q2 6 s clip pinned to the current fixed-evidence world."""
    return ROOT / "out" / "1363_x6_q2_contact_order_6s.mp4"


DEFAULT_Q2_CLIP = default_q2_clip()
DEFAULT_WOLF_CLIP = ROOT / "out" / "1328_wolf3d_holon_free_6s.mp4"
DEFAULT_OUT = Path("/mnt/storage/opencode/source_fidelity")
DEFAULT_WORK = Path("/tmp/opencode/source_fidelity_gate")
DEFAULT_HELDOUT = Path("/mnt/storage/opencode/truth_closure/heldout_truth.json")

SCHEMA = "rheo-source-fidelity/1"
HELDOUT_SCHEMA = "rheo-heldout-truth-gate/1"
HELDOUT_COMPOSITE_SCHEMA = "rheo-heldout-composite/1"
HELDOUT_WEIGHTS = {
    "mae_similarity": 0.15,
    "iou": 0.15,
    "ssim": 0.35,
    "ms_ssim": 0.35,
}
HELDOUT_WORLDS = {
    "q2_rtx": "q2_rtx",
    "wolf3d": "wolf3d",
    "2d_holdout": "raptor_2d",
}
CROP_BOX = (0.10, 0.08, 0.90, 0.70)
CROP_W, CROP_H = 320, 180
WARMUP_FRAMES = 90
CHRON_BLOCK = 15
CHRON_BLOCKS = 20
CHRON_HOLDOUT_MOD = 4
CHRON_HOLDOUT_REM = 3
LAPLACE_ALPHA = 0.5
RNG_SEED = 20261217
TILE_PX = 20
TILE_SEED = 12345

# Frozen weights and thresholds.  Keep this table stable across plan runs; the
# digest is reported beside every score so a moved threshold is visible.
WEIGHTS = {
    "overall": {"level": 0.35, "surface": 0.35, "objects": 0.30},
    "level": {
        "graph_jaccard": 0.28,
        "chronology_skill": 0.16,
        "sky_match": 0.18,
        "aperture_portal_match": 0.18,
        "extent_match": 0.12,
        "portal_non_cyclic": 0.08,
    },
    "surface": {
        "detail": 0.18,
        "hf": 0.18,
        "orientation_bc": 0.06,
        "chroma": 0.14,
        "luma": 0.14,
        "coherence": 0.07,
        "continuity": 0.13,
        "form_agreement": 0.10,
    },
    "objects": {
        "provenance_honesty": 0.15,
        "closure_recall": 0.25,
        "detection_precision": 0.15,
        "detection_recall": 0.20,
        "render_density_similarity": 0.25,
    },
}
THRESHOLDS = {
    "control_margin": 0.01,
    "coverage_min": 0.5,
    "anchor_distance_max": 0.15,
    "detail_radius": 15,
    "residual_min": 0.08,
    "residual_percentile": 95.0,
    "bright_luma": 0.85,
    "detect_downsample": [160, 90],
    "detect_area_min": 0.0005,
    "detect_area_max": 0.12,
    "detect_frames_per_region": 4,
    "observer_crop_observer_max": 0.02,
    "observer_bottom_leak_max": 0.15,
    "floor_level_min": 0.0,
    "wall_plank_anisotropy": 2.5,
    "wall_panel_detail_ratio": 0.18,
    "wall_detail_luma_floor": 32.0 / 255.0,
    "wall_band": [0.30, 0.70],
    "chronology_block": CHRON_BLOCK,
    "chronology_blocks": CHRON_BLOCKS,
    "chronology_holdout_mod": CHRON_HOLDOUT_MOD,
    "chronology_holdout_rem": CHRON_HOLDOUT_REM,
    "chronology_laplace_alpha": LAPLACE_ALPHA,
    "tile_px": TILE_PX,
    "rng_seed": RNG_SEED,
    "tile_seed": TILE_SEED,
    "warmup_frames": WARMUP_FRAMES,
    "crop_box": list(CROP_BOX),
    "crop_size": [CROP_W, CROP_H],
}

# Additive evidence bounds (not part of the frozen WEIGHTS/THRESHOLDS digest).
EVIDENCE_SCHEMA = "rheo-source-fidelity-evidence/1"
BASELINE_FILENAME = "source_fidelity_f0_2_baseline.json"
EVIDENCE_BOUNDS = {
    "max_global_hf_ratio": 2.0,
    "max_render_clip_fraction": 0.02,
    "max_observed_radiance_leak": 0,
}


# ------------------------------------------------------------------ utilities

def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_digest(obj) -> str:
    payload = json.dumps(obj, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return sha256_bytes(payload.encode("utf-8"))


def weights_digest() -> str:
    return canonical_digest({"weights": WEIGHTS, "thresholds": THRESHOLDS})


def clean(value):
    """Convert numpy scalars/arrays to plain JSON values and round floats."""
    if isinstance(value, dict):
        return {str(k): clean(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [clean(v) for v in value]
    if isinstance(value, np.ndarray):
        return clean(value.tolist())
    if isinstance(value, (np.floating, float)):
        x = float(value)
        if not math.isfinite(x):
            return None
        return round(x, 6)
    if isinstance(value, (np.integer, int)) and not isinstance(value, bool):
        return int(value)
    if isinstance(value, (np.bool_, bool)):
        return bool(value)
    if isinstance(value, Path):
        return str(value)
    return value


def clamp01(x: float) -> float:
    return max(0.0, min(1.0, float(x)))


def ratio_sim(source: float, render: float, floor: float = 1e-4) -> float:
    """Symmetric log-ratio similarity in [0, 1] (min/max for positives)."""
    a = max(float(source), 0.0) + floor
    b = max(float(render), 0.0) + floor
    return clamp01(math.exp(-abs(math.log(b / a))))


def exp_sim(err: float, scale: float) -> float:
    return clamp01(math.exp(-max(float(err), 0.0) / max(scale, 1e-9)))


def hist_l1(a, b) -> float:
    a = np.asarray(a, float)
    b = np.asarray(b, float)
    if a.size == 0 or b.size == 0:
        return 1.0
    return float(0.5 * np.abs(a - b).sum())


def hist_bc(a, b) -> float:
    a = np.asarray(a, float)
    b = np.asarray(b, float)
    if a.size == 0 or b.size == 0:
        return 0.0
    a = np.maximum(a, 0.0)
    b = np.maximum(b, 0.0)
    return clamp01(float(np.sqrt(a * b).sum()))


def w1_sorted(a, b) -> float:
    """1-Wasserstein distance between two 1-D empirical samples."""
    a = np.sort(np.asarray(a, float).ravel())
    b = np.sort(np.asarray(b, float).ravel())
    if a.size == 0 or b.size == 0:
        return 1.0
    grid = np.linspace(0.0, 1.0, 128)
    qa = np.quantile(a, grid)
    qb = np.quantile(b, grid)
    return float(np.mean(np.abs(qa - qb)))


def entropy_bits(weights) -> float:
    w = np.asarray(list(weights), float)
    total = w.sum()
    if total <= 1e-12:
        return 0.0
    p = w[w > 0] / total
    return float(max(0.0, -(p * np.log2(p)).sum()))


# ------------------------------------------------------------------ input cache

def read_bundle(bundle: Path) -> tuple[dict, dict, str, str]:
    raw = bundle.read_bytes()
    bundle_sha = sha256_bytes(raw)
    if len(raw) < 52 or raw[:4] != b"RHEB":
        raise RuntimeError(f"{bundle}: not a RHEB bundle")
    magic, version, flags, manifest_len, manifest_off, _reserved = struct.unpack(
        "<4sHHIQ32s", raw[:52]
    )
    manifest = json.loads(raw[manifest_off : manifest_off + manifest_len])
    sections = {s["name"]: s for s in manifest.get("sections", [])}
    section = sections.get("observed/world")
    if section is None:
        raise RuntimeError(f"{bundle}: missing observed/world section")
    payload = raw[section["offset"] : section["offset"] + section["length"]]
    if section.get("codec") == "zstd":
        world_bytes = zstandard.ZstdDecompressor().decompress(
            payload, max_output_size=int(section["length"])
        )
    elif section.get("codec") in (None, "none", "raw"):
        world_bytes = payload
    else:
        raise RuntimeError(f"{bundle}: unsupported section codec {section.get('codec')}")
    world = json.loads(world_bytes)
    return world, manifest, bundle_sha, sha256_bytes(world_bytes)


def discover_build_dir(bundle: Path, bundle_sha: str) -> tuple[Path | None, dict | None, list[Path]]:
    """Find world_build report dirs: exact bundle-path + sha match preferred."""
    roots = [Path("/mnt/storage/opencode/world_build")]
    env = os.environ.get("SOURCE_FIDELITY_BUILD_ROOTS")
    if env:
        roots = [Path(p) for p in env.split(os.pathsep) if p]
    exact: list[tuple[float, Path, dict]] = []
    path_only: list[tuple[float, Path, dict]] = []
    for root in roots:
        if not root.exists():
            continue
        for manifest_path in root.glob("*/build_manifest.json"):
            try:
                bm = json.loads(manifest_path.read_text())
            except Exception:
                continue
            arts = bm.get("artifacts") or {}
            entry = (manifest_path.stat().st_mtime, manifest_path.parent, bm)
            # Canonical unfolded bundles match the manifest's `unfolded`
            # artifact by SHA; base observed bundles match `bundle` by path.
            matched = False
            for key in ("unfolded", "bundle"):
                art = arts.get(key) or {}
                if not art:
                    continue
                bpath = art.get("path")
                if key == "unfolded" and art.get("sha256") == bundle_sha:
                    exact.append(entry)
                    matched = True
                elif bpath and Path(bpath).resolve() == bundle.resolve():
                    path_only.append(entry)
                    if art.get("sha256") == bundle_sha:
                        exact.append(entry)
                    matched = True
            if not matched:
                continue
    exact.sort(key=lambda item: item[0], reverse=True)
    path_only.sort(key=lambda item: item[0], reverse=True)
    if exact:
        return exact[0][1], exact[0][2], [p for _, p, _ in exact] + [
            p for _, p, _ in path_only if p not in {q for _, q, _ in exact}
        ]
    if path_only:
        return path_only[0][1], path_only[0][2], [p for _, p, _ in path_only]
    return None, None, []


def run_command(cmd: list[str], timeout: float = 600.0) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
    return proc.returncode, proc.stdout, proc.stderr, time.perf_counter() - t0


def valid_report(report: dict) -> bool:
    if not isinstance(report, dict) or report.get("schema") != "rheo-world-report/1":
        return False
    ow = report.get("observed_world") or {}
    return (
        isinstance(ow, dict)
        and ow.get("schema") in ("rheo-observed-world/1", "rheo-observed-world/2")
        and isinstance(ow.get("world_digest"), str)
        and len(ow.get("world_digest", "")) == 64
        and isinstance(ow.get("chronology"), list)
    )


def valid_diagnostics(diag: dict) -> bool:
    if not isinstance(diag, dict) or diag.get("schema") != "rheo-unfold-diagnostics/1":
        return False
    projection = diag.get("projection") or {}
    closure = projection.get("closure") or {}
    return (
        isinstance(closure.get("chambers"), list)
        and len(closure.get("chambers", [])) > 0
        and isinstance((diag.get("route") or {}).get("stops"), list)
    )


def artifact_sha_ok(path: Path, artifact: dict | None) -> tuple[bool, str]:
    if not artifact:
        return True, "artifact absent"
    if not path.exists():
        return False, f"missing {path}"
    actual = sha256_file(path)
    expected = artifact.get("sha256")
    if expected and actual != expected:
        return False, f"sha {actual[:12]} != manifest {str(expected)[:12]}"
    return True, "sha matches manifest" if expected else "sha computed"


def collect_inputs(label: str, bundle: Path, clip: Path, work_dir: Path) -> dict:
    if not bundle.exists():
        raise RuntimeError(f"missing bundle {bundle}")
    if not clip.exists():
        raise RuntimeError(f"missing clip {clip}")
    world, bundle_manifest, bundle_sha, section_digest = read_bundle(bundle)
    clip_sha = sha256_file(clip)
    build_dir, build_manifest, candidates = discover_build_dir(bundle, bundle_sha)

    expected_world_sha = None
    expected_source_sha = None
    expected_clip_sha = None
    if build_manifest:
        art = build_manifest.get("artifacts") or {}
        bundle_sha_art = art.get("unfolded") or {}
        if bundle_sha_art.get("sha256") != bundle_sha:
            bundle_sha_art = art.get("bundle") or {}
        expected_world_sha = bundle_sha_art.get("sha256")
        expected_clip_sha = (art.get("clip") or {}).get("sha256")
        expected_source_sha = (build_manifest.get("digests") or {}).get("source")

    cached_report_path = build_dir / "observed_report.json" if build_dir else None
    cached_diag_path = build_dir / "diagnostics.json" if build_dir else None
    cached_manifest_path = build_dir / "build_manifest.json" if build_dir else None
    trace_path = build_dir / "play_trace.jsonl" if build_dir else None
    play_manifest_path = build_dir / "play_manifest.json" if build_dir else None

    cache_reasons: list[str] = []
    reuse = False
    if build_dir and build_manifest and expected_world_sha == bundle_sha:
        report_ok = cached_report_path and cached_report_path.exists()
        diag_ok = cached_diag_path and cached_diag_path.exists()
        if report_ok:
            try:
                report_obj = json.loads(cached_report_path.read_text())
                report_ok = valid_report(report_obj)
            except Exception:
                report_ok = False
        if diag_ok:
            try:
                diag_obj = json.loads(cached_diag_path.read_text())
                diag_ok = valid_diagnostics(diag_obj)
            except Exception:
                diag_ok = False
        art = build_manifest.get("artifacts") or {}
        report_art = art.get("observed_report")
        diag_art = art.get("diagnostics")
        report_sha_ok, report_sha_detail = artifact_sha_ok(cached_report_path, report_art)
        diag_sha_ok, diag_sha_detail = artifact_sha_ok(cached_diag_path, diag_art)
        if report_ok and diag_ok and report_sha_ok and diag_sha_ok:
            reuse = True
        else:
            if not report_ok:
                cache_reasons.append("observed_report invalid/missing")
            else:
                cache_reasons.append(f"observed_report {report_sha_detail}")
            if not diag_ok:
                cache_reasons.append("diagnostics invalid/missing")
            else:
                cache_reasons.append(f"diagnostics {diag_sha_detail}")
    else:
        if build_dir is None:
            cache_reasons.append("no build_manifest for bundle")
        elif expected_world_sha != bundle_sha:
            cache_reasons.append(
                f"bundle sha {bundle_sha[:12]} != manifest {str(expected_world_sha)[:12]}"
            )

    report_path = cached_report_path if reuse else work_dir / f"{label}.observed_report.json"
    diag_path = cached_diag_path if reuse else work_dir / f"{label}.diagnostics.json"
    if not reuse:
        work_dir.mkdir(parents=True, exist_ok=True)
        if not (report_path.exists() and valid_report(json.loads(report_path.read_text()))):
            rc, out, err, secs = run_command(
                [str(GEN), "world", "report", str(bundle), "--json", "--out", str(report_path)]
            )
            if rc != 0:
                raise RuntimeError(f"{label}: world report failed: {(err or out)[-400:]}")
        if not (diag_path.exists() and valid_diagnostics(json.loads(diag_path.read_text()))):
            unfolded = work_dir / f"{label}.unfolded.lvl"
            rc, out, err, secs = run_command(
                [str(GEN), "--unfold-scene", str(bundle), str(unfolded), "--diagnostics", str(diag_path)]
            )
            if rc != 0:
                raise RuntimeError(f"{label}: unfold diagnostics failed: {(err or out)[-400:]}")

    report = json.loads(report_path.read_text())
    diagnostics = json.loads(diag_path.read_text())
    if trace_path is None or not trace_path.exists():
        trace_path = work_dir / f"{label}.play_trace.jsonl"
    trace = []
    if trace_path.exists():
        trace = [json.loads(line) for line in trace_path.read_text().splitlines() if line.strip()]
    play_manifest = None
    if play_manifest_path and play_manifest_path.exists():
        try:
            play_manifest = json.loads(play_manifest_path.read_text())
        except Exception:
            play_manifest = None

    return {
        "label": label,
        "bundle": bundle,
        "bundle_sha256": bundle_sha,
        "clip": clip,
        "clip_sha256": clip_sha,
        "world": world,
        "bundle_manifest": bundle_manifest,
        "section_world_sha256": section_digest,
        "build_dir": build_dir,
        "build_manifest": build_manifest,
        "build_candidates": [str(p) for p in candidates],
        "report_path": report_path,
        "report": report,
        "diagnostics_path": diag_path,
        "diagnostics": diagnostics,
        "trace_path": trace_path,
        "trace": trace,
        "play_manifest_path": play_manifest_path,
        "play_manifest": play_manifest,
        "cache": {
            "reused": reuse,
            "reasons": cache_reasons,
            "manifest_bundle_sha_expected": expected_world_sha,
            "manifest_clip_sha_expected": expected_clip_sha,
            "manifest_source_digest_expected": expected_source_sha,
            "report_sha_ok": artifact_sha_ok(
                report_path, (build_manifest or {}).get("artifacts", {}).get("observed_report")
            )[0]
            if build_manifest and reuse
            else None,
            "diagnostics_sha_ok": artifact_sha_ok(
                diag_path, (build_manifest or {}).get("artifacts", {}).get("diagnostics")
            )[0]
            if build_manifest and reuse
            else None,
        },
    }


# ------------------------------------------------------------------ images

def crop_resize_image(image: Image.Image) -> np.ndarray:
    image = image.convert("RGB")
    w, h = image.size
    box = (w * CROP_BOX[0], h * CROP_BOX[1], w * CROP_BOX[2], h * CROP_BOX[3])
    out = image.resize((CROP_W, CROP_H), Image.Resampling.BILINEAR, box=box)
    return np.asarray(out, dtype=np.uint8)


def load_source_crops(frames_dir: Path) -> list[np.ndarray]:
    if not frames_dir.exists():
        raise RuntimeError(f"missing source frames directory {frames_dir}")
    paths = sorted(
        p for p in frames_dir.iterdir() if p.suffix.lower() in (".png", ".jpg", ".jpeg")
    )
    if not paths:
        raise RuntimeError(f"no source frames in {frames_dir}")
    return [crop_resize_image(Image.open(p)) for p in paths]


def decode_clip_crops(clip: Path) -> list[np.ndarray]:
    proc = subprocess.run(
        [
            "ffmpeg",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            str(clip),
            "-vf",
            f"scale={CROP_W}:{CROP_H}:flags=bilinear,format=rgb24",
            "-f",
            "rawvideo",
            "-",
        ],
        capture_output=True,
        check=True,
    )
    frame_bytes = CROP_W * CROP_H * 3
    count = len(proc.stdout) // frame_bytes
    if count == 0:
        raise RuntimeError(f"no frames decoded from {clip}")
    raw = np.frombuffer(proc.stdout[: count * frame_bytes], dtype=np.uint8).reshape(
        count, CROP_H, CROP_W, 3
    )
    return [crop_resize_image(Image.fromarray(frame)) for frame in raw]


def tile_shuffle_crop(rgb: np.ndarray, tile: int = TILE_PX, seed: int = TILE_SEED) -> np.ndarray:
    h, w, channels = rgb.shape
    th, tw = h // tile, w // tile
    if th == 0 or tw == 0:
        return rgb.copy()
    tiles = rgb[: th * tile, : tw * tile].reshape(th, tile, tw, tile, channels)
    tiles = tiles.transpose(0, 2, 1, 3, 4).reshape(th * tw, tile, tile, channels)
    rng = np.random.default_rng(seed)
    order = rng.permutation(len(tiles))
    shuffled = tiles[order].reshape(th, tw, tile, tile, channels)
    shuffled = shuffled.transpose(0, 2, 1, 3, 4).reshape(th * tile, tw * tile, channels)
    out = rgb.copy()
    if th * tile == h and tw * tile == w:
        return np.ascontiguousarray(shuffled)
    out[: th * tile, : tw * tile] = shuffled
    return out


# ------------------------------------------------------------------ surface metrics

_Y_DX = None


def box_mean(a: np.ndarray, radius: int) -> np.ndarray:
    k = 2 * radius + 1
    pad = np.pad(a, ((radius, radius), (radius, radius)), mode="edge")
    c = np.cumsum(np.cumsum(pad, axis=0), axis=1)
    c = np.pad(c, ((1, 0), (1, 0)), mode="constant")
    return (c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]) / (k * k)


def _fft_grid():
    global _Y_DX
    if _Y_DX is None:
        window = np.outer(np.hanning(CROP_H), np.hanning(CROP_W)).astype(np.float32)
        fy = np.fft.fftfreq(CROP_H)[:, None]
        fx = np.fft.rfftfreq(CROP_W)[None, :]
        radius = np.sqrt(fy * fy + fx * fx)
        bands = [
            (radius > 0.0) & (radius < 0.08),
            (radius >= 0.08) & (radius < 0.25),
            (radius >= 0.25),
        ]
        _Y_DX = (window, bands)
    return _Y_DX


def surface_metrics(rgb: np.ndarray) -> dict:
    a = rgb.astype(np.float32) * (1.0 / 255.0)
    R, G, B = a[..., 0], a[..., 1], a[..., 2]
    Y = 0.2126 * R + 0.7152 * G + 0.0722 * B

    diff_x = Y[:, 1:] - Y[:, :-1]
    diff_y = Y[1:, :] - Y[:-1, :]
    gx_mean = float(np.abs(diff_x).mean())
    gy_mean = float(np.abs(diff_y).mean())
    luma_std = float(Y.std())
    floor_luma = THRESHOLDS["wall_detail_luma_floor"]
    detail_norm = (gx_mean + gy_mean) / max(luma_std, floor_luma)

    lap = (
        4.0 * Y[1:-1, 1:-1]
        - Y[:-2, 1:-1]
        - Y[2:, 1:-1]
        - Y[1:-1, :-2]
        - Y[1:-1, 2:]
    )
    lap_abs = float(np.abs(lap).mean())
    lap_var = float(lap.var())
    rough = float(np.abs(Y - box_mean(Y, 2)).mean())

    window, bands = _fft_grid()
    spectrum = np.fft.rfft2((Y - Y.mean()) * window)
    power = (spectrum.real * spectrum.real + spectrum.imag * spectrum.imag).astype(np.float64)
    power[0, 0] = 0.0
    total_power = float(power.sum())
    non_dc_mean = total_power / power.size
    band_ratios = [
        float(power[mask].sum() / total_power) if total_power > 1e-12 else 0.0
        for mask in bands
    ]

    gxm = 0.5 * diff_x[:-1, :]
    gym = 0.5 * diff_y[:, :-1]
    # Orientation/structure tensor on a 2x2 gradient subsample keeps the
    # statistic stable while paying a quarter of the cost.
    gx_s = gxm[::2, ::2]
    gy_s = gym[::2, ::2]
    mag = np.sqrt(gx_s * gx_s + gy_s * gy_s)
    angles = np.arctan2(gy_s, gx_s) % np.pi
    bin_idx = np.clip((angles / np.pi * 12.0).astype(np.int32), 0, 11)
    ori_hist = np.bincount(bin_idx.ravel(), weights=mag.ravel(), minlength=12).astype(np.float64)
    ori_total = float(ori_hist.sum())
    if ori_total > 1e-12:
        ori_hist /= ori_total
    else:
        ori_hist[:] = 1.0 / 12.0

    jxx = box_mean(gx_s * gx_s, 2)
    jyy = box_mean(gy_s * gy_s, 2)
    jxy = box_mean(gx_s * gy_s, 2)
    coherence = float(
        (np.sqrt((jxx - jyy) ** 2 + 4.0 * jxy * jxy) / (jxx + jyy + 1e-9)).mean()
    )
    grad_aniso = (gx_mean - gy_mean) / (gx_mean + gy_mean + 1e-12)

    total = R + G + B + 1e-6
    rc = np.clip(R / total, 0.0, 0.999999)
    gc = np.clip(G / total, 0.0, 0.999999)
    ci = (rc * 8.0).astype(np.int32) * 8 + (gc * 8.0).astype(np.int32)
    chroma_hist = np.bincount(ci.ravel(), minlength=64).astype(np.float64)
    chroma_hist /= max(chroma_hist.sum(), 1.0)

    li = np.clip((Y * 16.0).astype(np.int32), 0, 15)
    luma_hist = np.bincount(li.ravel(), minlength=16).astype(np.float64)
    luma_hist /= max(luma_hist.sum(), 1.0)
    p10, p50, p90, p99 = np.percentile(Y, [10, 50, 90, 99])
    contrast = float(Y.std())
    bright = float((Y > 0.75).mean())
    clip = float((a.max(axis=2) >= 254.0 / 255.0).mean())

    num = float(
        np.mean(gxm[:, :-1] * gxm[:, 1:]) + np.mean(gym[:-1, :] * gym[1:, :])
    )
    den = math.sqrt(
        max(
            float(np.mean(gxm[:, :-1] ** 2) + np.mean(gym[:-1, :] ** 2)), 0.0
        )
        * max(
            float(np.mean(gxm[:, 1:] ** 2) + np.mean(gym[1:, :] ** 2)), 0.0
        )
    ) + 1e-12
    continuity = clamp01(0.5 * (num / den + 1.0)) * 2.0 - 1.0
    continuity = num / den

    # Observed-level wall-band measurement (30..70% of the cropped frame).
    wy0 = int(CROP_H * THRESHOLDS["wall_band"][0])
    wy1 = int(CROP_H * THRESHOLDS["wall_band"][1])
    wall = Y[wy0:wy1, :]
    wall_std = max(float(wall.std()), floor_luma)
    wall_dx = float(np.abs(wall[:, 1:] - wall[:, :-1]).sum())
    wall_dy = float(np.abs(wall[1:, :] - wall[:-1, :]).sum())
    wall_samples = max((wall.shape[1] - 1) * (wall.shape[0] - 1), 1)
    wall_detail = (wall_dx + wall_dy) / wall_samples / wall_std
    wall_anisotropy = wall_dx / max(wall_dy, 1e-3)
    wall_class = (
        1
        if wall_anisotropy > THRESHOLDS["wall_plank_anisotropy"]
        else (9 if wall_detail < THRESHOLDS["wall_panel_detail_ratio"] else 0)
    )

    return {
        "detail_norm": detail_norm,
        "lap_abs": lap_abs,
        "lap_var": lap_var,
        "sharpness": lap_var,
        "roughness": rough,
        "fft_non_dc_power": non_dc_mean,
        "fft_bands": band_ratios,
        "fft_hf_ratio": band_ratios[2],
        "orientation_hist": ori_hist.tolist(),
        "grad_anisotropy": grad_aniso,
        "coherence": coherence,
        "chroma_hist": chroma_hist.tolist(),
        "luma_hist": luma_hist.tolist(),
        "luma_mean": float(Y.mean()),
        "luma_std": luma_std,
        "luma_contrast": contrast,
        "p10": float(p10),
        "p50": float(p50),
        "p90": float(p90),
        "p99": float(p99),
        "bright": bright,
        "clip": clip,
        "edge_continuity": continuity,
        "wall_anisotropy": wall_anisotropy,
        "wall_detail": wall_detail,
        "wall_class": wall_class,
    }


def aggregate_surface(metrics_list: list[dict]) -> dict:
    if not metrics_list:
        return {
            "frames": 0,
            "detail_norm": 0.0,
            "lap_abs": 0.0,
            "lap_var": 0.0,
            "sharpness": 0.0,
            "roughness": 0.0,
            "fft_non_dc_power": 0.0,
            "fft_bands": [0.0, 0.0, 0.0],
            "fft_hf_ratio": 0.0,
            "orientation_hist": [0.0] * 12,
            "grad_anisotropy": 0.0,
            "coherence": 0.0,
            "chroma_hist": [0.0] * 64,
            "luma_hist": [0.0] * 16,
            "luma_mean": 0.0,
            "luma_std": 0.0,
            "luma_contrast": 0.0,
            "p10": 0.0,
            "p50": 0.0,
            "p90": 0.0,
            "p99": 0.0,
            "bright": 0.0,
            "clip": 0.0,
            "edge_continuity": 0.0,
        }
    out = {"frames": len(metrics_list)}
    scalars = [
        "detail_norm",
        "lap_abs",
        "lap_var",
        "sharpness",
        "roughness",
        "fft_non_dc_power",
        "fft_hf_ratio",
        "grad_anisotropy",
        "coherence",
        "luma_mean",
        "luma_std",
        "luma_contrast",
        "p10",
        "p50",
        "p90",
        "p99",
        "bright",
        "clip",
        "edge_continuity",
    ]
    for key in scalars:
        out[key] = float(np.mean([m[key] for m in metrics_list]))
    for key in ("fft_bands", "orientation_hist", "chroma_hist", "luma_hist"):
        out[key] = np.mean([np.asarray(m[key], float) for m in metrics_list], axis=0).tolist()
    return out


def compare_surface_aggregates(src: dict, ren: dict) -> tuple[dict, dict]:
    detail_sim = ratio_sim(src["detail_norm"], ren["detail_norm"], floor=1e-3)
    hf_sim = ratio_sim(src["fft_hf_ratio"], ren["fft_hf_ratio"], floor=1e-4)
    band_l1 = float(0.5 * np.abs(np.asarray(src["fft_bands"]) - np.asarray(ren["fft_bands"])).sum())
    band_bc = hist_bc(src["fft_bands"], ren["fft_bands"])
    ori_bc = hist_bc(src["orientation_hist"], ren["orientation_hist"])
    chroma_l1 = hist_l1(src["chroma_hist"], ren["chroma_hist"])
    chroma_mean_abs_bin = float(
        np.abs(np.asarray(src["chroma_hist"]) - np.asarray(ren["chroma_hist"])).mean()
    )
    chroma_sim = clamp01(1.0 - chroma_l1)
    luma_l1 = hist_l1(src["luma_hist"], ren["luma_hist"])
    luma_mean_abs_bin = float(
        np.abs(np.asarray(src["luma_hist"]) - np.asarray(ren["luma_hist"])).mean()
    )
    luma_sim = clamp01(1.0 - luma_l1)
    luma_contrast_sim = ratio_sim(src["luma_contrast"], ren["luma_contrast"], floor=1e-3)
    coherence_sim = clamp01(1.0 - abs(src["coherence"] - ren["coherence"]))
    continuity_sim = clamp01(1.0 - 0.5 * abs(src["edge_continuity"] - ren["edge_continuity"]))
    metric = {
        "source": src,
        "render": ren,
        "ratios": {
            "detail": ren["detail_norm"] / max(src["detail_norm"], 1e-6),
            "lap_abs": ren["lap_abs"] / max(src["lap_abs"], 1e-6),
            "sharpness": ren["sharpness"] / max(src["sharpness"], 1e-6),
            "roughness": ren["roughness"] / max(src["roughness"], 1e-6),
            "hf": ren["fft_hf_ratio"] / max(src["fft_hf_ratio"], 1e-6),
            "luma_mean": ren["luma_mean"] / max(src["luma_mean"], 1e-6),
            "coherence": ren["coherence"] / max(src["coherence"], 1e-6),
        },
        "fft_band_l1": band_l1,
        "fft_band_bc": band_bc,
        "orientation_bc": ori_bc,
        "chroma_l1": chroma_l1,
        "chroma_mean_abs_bin": chroma_mean_abs_bin,
        "luma_l1": luma_l1,
        "luma_mean_abs_bin": luma_mean_abs_bin,
        "luma_contrast_similarity": luma_contrast_sim,
        "scores": {
            "detail": detail_sim,
            "hf": hf_sim,
            "orientation_bc": ori_bc,
            "chroma": chroma_sim,
            "luma": luma_sim,
            "coherence": coherence_sim,
            "continuity": continuity_sim,
        },
    }
    return metric, metric["scores"]


# ------------------------------------------------------------------ detections

def connected_components(mask: np.ndarray) -> list[dict]:
    h, w = mask.shape
    seen = np.zeros((h, w), dtype=bool)
    ys, xs = np.nonzero(mask)
    comps: list[dict] = []
    for y0, x0 in zip(ys.tolist(), xs.tolist()):
        if seen[y0, x0]:
            continue
        seen[y0, x0] = True
        stack = [(y0, x0)]
        pts: list[tuple[int, int]] = []
        while stack:
            y, x = stack.pop()
            pts.append((y, x))
            for dy in (-1, 0, 1):
                ny = y + dy
                if ny < 0 or ny >= h:
                    continue
                for dx in (-1, 0, 1):
                    if dy == 0 and dx == 0:
                        continue
                    nx = x + dx
                    if nx < 0 or nx >= w:
                        continue
                    if mask[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        stack.append((ny, nx))
        if len(pts) < 4:
            continue
        arr = np.asarray(pts, dtype=np.float64)
        cy = float(arr[:, 0].mean())
        cx = float(arr[:, 1].mean())
        cov = np.cov(arr.T) if len(pts) > 2 else np.eye(2)
        evals, evecs = np.linalg.eigh(cov)
        vec = evecs[:, int(np.argmax(evals))]
        orientation = float(math.atan2(float(vec[0]), float(vec[1])) % math.pi)
        miny, minx = float(arr[:, 0].min()), float(arr[:, 1].min())
        maxy, maxx = float(arr[:, 0].max()), float(arr[:, 1].max())
        support = 2 if cy / h <= 0.10 else (0 if cy / h >= 0.88 else 1)
        comps.append(
            {
                "cx": cx / w,
                "cy": cy / h,
                "area": len(pts) / (h * w),
                "half_extent": [
                    (maxx - minx + 1.0) / (2.0 * w),
                    (maxy - miny + 1.0) / (2.0 * h),
                ],
                "orientation": orientation,
                "support": support,
                "pixel_count": len(pts),
            }
        )
    return comps


def detect_objects(rgb: np.ndarray) -> list[dict]:
    a = rgb.astype(np.float32) * (1.0 / 255.0)
    Y = 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]
    residual = Y - box_mean(Y, int(THRESHOLDS["detail_radius"]))
    abs_res = np.abs(residual)
    threshold = max(
        float(THRESHOLDS["residual_min"]),
        float(np.percentile(abs_res, THRESHOLDS["residual_percentile"])),
    )
    mask = (abs_res > threshold) | (Y > float(THRESHOLDS["bright_luma"]))
    dw, dh = THRESHOLDS["detect_downsample"]
    sy = CROP_H // dh
    sx = CROP_W // dw
    if sy < 1 or sx < 1:
        raise RuntimeError("invalid detection downsample")
    down = mask.reshape(dh, sy, dw, sx).mean(axis=(1, 3)) >= 0.5
    comps = connected_components(down)
    out: list[dict] = []
    amin = THRESHOLDS["detect_area_min"]
    amax = THRESHOLDS["detect_area_max"]
    for comp in comps:
        if not (amin <= comp["area"] <= amax):
            continue
        cy = int(round(comp["cy"] * (CROP_H - 1)))
        cx = int(round(comp["cx"] * (CROP_W - 1)))
        y0, y1 = max(0, cy - 2), min(CROP_H, cy + 3)
        x0, x1 = max(0, cx - 2), min(CROP_W, cx + 3)
        local = Y[y0:y1, x0:x1]
        comp["emission"] = float(local.mean()) if local.size else float(Y[cy, cx])
        comp["bright_fraction"] = float((local > 0.85).mean()) if local.size else 0.0
        out.append(comp)
    return out


def sample_indices(indices: list[int], count: int) -> list[int]:
    if not indices or count <= 0:
        return []
    if len(indices) <= count:
        return list(indices)
    return [
        indices[(i * (len(indices) - 1)) // max(count - 1, 1)] for i in range(count)
    ]


def cluster_detections(frame_detections: list[tuple[int, list[dict]]], radius: float = 0.10) -> list[dict]:
    """Deduplicate per-frame detections into region-level p-sets."""
    clusters: list[dict] = []
    for frame_index, dets in frame_detections:
        ordered = sorted(dets, key=lambda d: (-d["area"], d["cy"], d["cx"]))
        for det in ordered:
            best_i = -1
            best_d = radius
            for i, cl in enumerate(clusters):
                d = math.hypot(det["cx"] - cl["cx"], det["cy"] - cl["cy"])
                if d <= best_d:
                    best_d = d
                    best_i = i
            if best_i < 0:
                clusters.append(
                    {
                        "cx": det["cx"],
                        "cy": det["cy"],
                        "area": det["area"],
                        "half_extent": list(det["half_extent"]),
                        "orientation": det["orientation"],
                        "emission": det["emission"],
                        "support": det["support"],
                        "frames": {frame_index},
                    }
                )
            else:
                cl = clusters[best_i]
                n = len(cl["frames"])
                if frame_index not in cl["frames"]:
                    cl["frames"].add(frame_index)
                    k = n + 1
                    cl["cx"] = (cl["cx"] * n + det["cx"]) / k
                    cl["cy"] = (cl["cy"] * n + det["cy"]) / k
                    cl["area"] = (cl["area"] * n + det["area"]) / k
                    cl["half_extent"] = [
                        (cl["half_extent"][j] * n + det["half_extent"][j]) / k
                        for j in range(2)
                    ]
                    cl["emission"] = (cl["emission"] * n + det["emission"]) / k
                    cl["orientation"] = det["orientation"]
                    cl["support"] = det["support"]
    for cl in clusters:
        cl["frames"] = len(cl["frames"])
    return clusters


def feature_anchor_crop(feature: dict) -> tuple[float, float]:
    u, v = feature["anchor"]
    support = int(feature["support"])
    x = float(u) + 0.5
    if support == 1:
        y = float(v)
    elif support == 0:
        y = 0.88 + float(v) * 0.12
    else:
        y = float(v) * 0.10
    return x, y


def match_features(
    features: list[dict], detections: list[dict], max_dist: float
) -> dict:
    world_pts = []
    for index, feature in enumerate(features):
        x, y = feature_anchor_crop(feature)
        world_pts.append((index, x, y, int(feature["support"]), feature))
    pairs = []
    for fi, fx, fy, fs, feature in world_pts:
        for di, det in enumerate(detections):
            d = math.hypot(fx - det["cx"], fy - det["cy"])
            if d <= max_dist:
                pairs.append((d, fi, di))
    pairs.sort(key=lambda item: (item[0], item[1], item[2]))
    used_f: set[int] = set()
    used_d: set[int] = set()
    matches = []
    for d, fi, di in pairs:
        if fi in used_f or di in used_d:
            continue
        used_f.add(fi)
        used_d.add(di)
        feature = features[fi]
        det = detections[di]
        ext_err = 0.5 * (
            abs(
                math.log(
                    (det["half_extent"][0] + 1e-4)
                    / (float(feature["half_extent"][0]) + 1e-4)
                )
            )
            + abs(
                math.log(
                    (det["half_extent"][1] + 1e-4)
                    / (float(feature["half_extent"][1]) + 1e-4)
                )
            )
        )
        detail = feature.get("object") if isinstance(feature.get("object"), dict) else None
        orientation_error = None
        if detail is not None and isinstance(detail.get("orientation"), (list, tuple)):
            orientation = detail.get("orientation")
            if len(orientation) >= 3:
                try:
                    support = int(feature.get("support", 1))
                    if support == 1:
                        angle = math.atan2(float(orientation[1]), float(orientation[0]))
                    else:
                        angle = math.atan2(float(orientation[2]), float(orientation[0]))
                    delta = (angle - float(det["orientation"]) + 0.5 * math.pi) % math.pi
                    orientation_error = abs(delta - 0.5 * math.pi)
                except (TypeError, ValueError):
                    orientation_error = None
        matches.append(
            {
                "feature": fi,
                "detection": di,
                "feature_index": int(feature.get("_index", fi)),
                "distance": d,
                "extent_log_error": ext_err,
                "support_agree": int(det["support"]) == int(feature["support"]),
                "emission_abs_error": abs(
                    float(det.get("emission", 0.0)) - float(feature.get("emission", 0.0))
                ),
                "detail_anchor_world": bool(
                    detail is not None and detail.get("anchor_world") is not None
                ),
                "detail_orientation": bool(
                    detail is not None and detail.get("orientation") is not None
                ),
                "detail_extent_world": bool(
                    detail is not None and detail.get("extent_world") is not None
                ),
                "detail_depth": bool(
                    detail is not None and detail.get("depth") is not None
                ),
                "detail_relief": bool(
                    detail is not None and detail.get("relief") is not None
                ),
                "attachment": str(detail.get("attachment", "surface"))
                if detail is not None
                else None,
                "temporal": str(detail.get("temporal", "static"))
                if detail is not None
                else None,
                "observer_attached": bool(detail.get("observer_attached", False))
                if detail is not None
                else False,
                "orientation_abs_error": orientation_error,
            }
        )
    n_feat = len(features)
    n_det = len(detections)
    n_match = len(matches)
    orientation_errors = [
        float(m["orientation_abs_error"])
        for m in matches
        if m["orientation_abs_error"] is not None
    ]
    rich_fields = ("detail_anchor_world", "detail_orientation", "detail_extent_world", "detail_depth", "detail_relief")
    return {
        "matches": matches,
        "n_features": n_feat,
        "n_detections": n_det,
        "n_matches": n_match,
        "precision": n_match / max(n_det, 1) if n_det else 0.0,
        "recall": n_match / max(n_feat, 1) if n_feat else 0.0,
        "anchor_mae": float(np.mean([m["distance"] for m in matches])) if matches else 0.0,
        "extent_log_error": float(np.mean([m["extent_log_error"] for m in matches]))
        if matches
        else 0.0,
        "support_agreement": float(np.mean([1.0 if m["support_agree"] else 0.0 for m in matches]))
        if matches
        else 0.0,
        "emission_abs_error": float(np.mean([m["emission_abs_error"] for m in matches]))
        if matches
        else 0.0,
        "orientation_abs_error": float(np.mean(orientation_errors))
        if orientation_errors
        else None,
        "orientation_detail_matches": len(orientation_errors),
        "rich_detail_matches": sum(
            1 for m in matches if any(bool(m[field]) for field in rich_fields)
        ),
    }


def detection_distribution(per_frame_detections: list[list[dict]]) -> dict:
    if not per_frame_detections:
        return {
            "frames": 0,
            "density_per_frame": 0.0,
            "area_fraction_per_frame": 0.0,
            "orientation_hist": [0.0] * 12,
            "orientation_entropy_bits": 0.0,
            "emission_mean": 0.0,
            "support_counts": [0, 0, 0],
        }
    densities = [len(d) for d in per_frame_detections]
    areas = [sum(c["area"] for c in d) for d in per_frame_detections]
    ori = np.zeros(12, dtype=np.float64)
    supports = [0, 0, 0]
    emissions = []
    for dets in per_frame_detections:
        for det in dets:
            b = min(11, max(0, int(det["orientation"] / math.pi * 12.0)))
            ori[b] += 1.0
            supports[int(det["support"])] += 1
            emissions.append(float(det["emission"]))
    total = float(ori.sum())
    if total > 0:
        ori /= total
    else:
        ori[:] = 1.0 / 12.0
    return {
        "frames": len(per_frame_detections),
        "density_per_frame": float(np.mean(densities)),
        "area_fraction_per_frame": float(np.mean(areas)),
        "orientation_hist": ori.tolist(),
        "orientation_entropy_bits": entropy_bits(ori),
        "emission_mean": float(np.mean(emissions)) if emissions else 0.0,
        "support_counts": supports,
    }


# ------------------------------------------------------------------ level metrics

def undirected_edges(pairs) -> set[tuple[int, int]]:
    out = set()
    for a, b in pairs:
        a, b = int(a), int(b)
        if a == b:
            continue
        out.add((min(a, b), max(a, b)))
    return out


def source_edges(world: dict) -> tuple[set[tuple[int, int]], dict]:
    contact_edges = undirected_edges((c["a"], c["b"]) for c in world.get("contacts", []))
    region_edges = set()
    for r in world.get("regions", []):
        rid = int(r["id"])
        for n in r.get("contact", []) or []:
            if int(n) != rid:
                region_edges.add((min(rid, int(n)), max(rid, int(n))))
    union = contact_edges | region_edges
    return union, {
        "contacts_edges": len(contact_edges),
        "region_adjacency_edges": len(region_edges),
        "union_edges": len(union),
    }


def graph_compare(pred: set[tuple[int, int]], src: set[tuple[int, int]]) -> dict:
    tp = len(pred & src)
    prec = tp / max(len(pred), 1) if pred else 0.0
    rec = tp / max(len(src), 1) if src else 0.0
    jac = tp / max(len(pred | src), 1) if (pred or src) else 0.0
    return {"edges": len(pred), "true_positive": tp, "precision": prec, "recall": rec, "jaccard": jac}


def degree_tv(pred: set[tuple[int, int]], src: set[tuple[int, int]], ids: list[int]) -> float:
    def deg(edges):
        d = {i: 0 for i in ids}
        for a, b in edges:
            if a in d:
                d[a] += 1
            if b in d:
                d[b] += 1
        total = sum(d.values())
        return {i: (d[i] / total if total else 0.0) for i in ids}

    ps, pr = deg(src), deg(pred)
    return 0.5 * sum(abs(ps[i] - pr[i]) for i in ids)


def graph_path_fraction(edges: set[tuple[int, int]], ids: list[int]) -> float:
    if not ids:
        return 0.0
    d = {i: 0 for i in ids}
    for a, b in edges:
        if a in d:
            d[a] += 1
        if b in d:
            d[b] += 1
    return sum(1 for i in ids if d[i] <= 2) / len(ids)


def chronology_metrics(
    chron: list[int],
    n_regions: int,
    world_edges: set[tuple[int, int]],
    contact_weights: dict[tuple[int, int], float] | None = None,
) -> dict:
    if n_regions <= 0:
        return {"valid": 0}
    valid = [(i, int(r)) for i, r in enumerate(chron) if int(r) != 0xFFFF and int(r) < n_regions]
    pairs = []
    for (i, a), (j, b) in zip(valid, valid[1:]):
        pairs.append((a, b, i, j))
    holdout_blocks = {
        bi for bi in range(CHRON_BLOCKS) if bi % CHRON_HOLDOUT_MOD == CHRON_HOLDOUT_REM
    }

    def in_hold(index: int) -> bool:
        return (index // CHRON_BLOCK) in holdout_blocks

    train = [(a, b) for a, b, i, j in pairs if not in_hold(i) and not in_hold(j)]
    eval_pairs = [(a, b) for a, b, i, j in pairs if in_hold(j)]
    counts = np.zeros((n_regions, n_regions), dtype=np.float64)
    for a, b in train:
        counts[a, b] += 1.0
    alpha = LAPLACE_ALPHA
    probs = (counts + alpha) / (counts.sum(axis=1, keepdims=True) + alpha * n_regions)
    unigram = counts.sum(axis=0) + alpha
    unigram_p = unigram / max(unigram.sum(), 1e-12)

    n_eval = len(eval_pairs)
    if n_eval:
        fit_nll = float(
            np.mean([-math.log(max(probs[a, b], 1e-12)) for a, b in eval_pairs])
        )
        order0_nll = float(
            np.mean([-math.log(max(unigram_p[b], 1e-12)) for a, b in eval_pairs])
        )
        top1 = np.argsort(-probs, axis=1, kind="stable")
        fit_top1 = float(np.mean([top1[a, 0] == b for a, b in eval_pairs]))
        fit_top4 = float(np.mean([b in top1[a, :4] for a, b in eval_pairs]))
        contact_eval = [(a, b) for a, b in eval_pairs if (min(a, b), max(a, b)) in world_edges]
        fit_top4_contact = (
            float(np.mean([b in top1[a, :4] for a, b in contact_eval]))
            if contact_eval
            else 0.0
        )
        order0_top1_hit = float(np.mean([int(np.argmax(unigram_p)) == b for a, b in eval_pairs]))
        cycle_hit = float(np.mean([(a + 1) % n_regions == b for a, b in eval_pairs]))
        # Frozen world graph predictor (labelled leakage): strongest weighted
        # frozen source contact neighbour, fallback degree/id.
        contacts = contact_weights or {}
        world_degree = {i: 0 for i in range(n_regions)}
        for a, b in world_edges:
            if a < n_regions:
                world_degree[a] += 1
            if b < n_regions:
                world_degree[b] += 1
        frozen_hits = []
        for a, b in eval_pairs:
            neighbors = [
                n
                for n in range(n_regions)
                if n != a and (min(a, n), max(a, n)) in world_edges
            ]
            if not neighbors:
                frozen_hits.append(0.0)
            else:
                neighbors.sort(
                    key=lambda n: (
                        -float(contacts.get((min(a, n), max(a, n)), 0.0)),
                        -world_degree[n],
                        n,
                    )
                )
                frozen_hits.append(1.0 if neighbors[0] == b else 0.0)
        frozen_hit = float(np.mean(frozen_hits))
        frozen_edge_hit = (
            float(np.mean([(min(a, b), max(a, b)) in world_edges for a, b in eval_pairs]))
            if eval_pairs
            else 0.0
        )
        chronology_skill = (
            clamp01(1.0 - fit_nll / order0_nll) if order0_nll > 1e-9 else 0.0
        )
    else:
        fit_nll = order0_nll = 0.0
        fit_top1 = fit_top4 = fit_top4_contact = order0_top1_hit = cycle_hit = 0.0
        frozen_hit = frozen_edge_hit = 0.0
        chronology_skill = 0.0

    # Source transition entropies: conditional H(next|prev), marginal H(next),
    # joint pair entropy.
    tc = np.zeros((n_regions, n_regions), dtype=np.float64)
    for a, b, _i, _j in pairs:
        tc[a, b] += 1.0
    total_pairs = float(tc.sum())
    cond_entropy = 0.0
    joint_entropy = 0.0
    if total_pairs > 0:
        for a in range(n_regions):
            row = tc[a]
            s = row.sum()
            if s <= 0:
                continue
            p_next = row[row > 0] / s
            cond_entropy += (s / total_pairs) * float(
                max(0.0, -(p_next * np.log2(p_next)).sum())
            )
        p_joint = tc[tc > 0] / total_pairs
        joint_entropy = float(max(0.0, -(p_joint * np.log2(p_joint)).sum()))
    marginal = tc.sum(axis=0)
    marginal_entropy = entropy_bits(marginal) if marginal.sum() > 0 else 0.0
    return {
        "valid": len(valid),
        "pairs": len(pairs),
        "train_pairs": len(train),
        "eval_pairs": len(eval_pairs),
        "holdout_blocks": sorted(holdout_blocks),
        "fit_top1_hit": fit_top1,
        "fit_top4_hit": fit_top4,
        "fit_top4_contact_hit": fit_top4_contact,
        "fit_nll": fit_nll,
        "fit_perplexity": math.exp(min(fit_nll, 50.0)),
        "fit_laplace_alpha": LAPLACE_ALPHA,
        "order0_nll": order0_nll,
        "order0_perplexity": math.exp(min(order0_nll, 50.0)),
        "order0_top1_hit": order0_top1_hit,
        "order0_baseline_hit": order0_top1_hit,
        "generic_cycle_hit": cycle_hit,
        "generic_cycle_baseline_hit": cycle_hit,
        "frozen_world_graph_hit": frozen_hit,
        "frozen_world_graph_edge_hit": frozen_edge_hit,
        "frozen_world_graph_label": "leakage_excluded_from_score",
        "chronology_skill_over_order0": chronology_skill,
        "source_conditional_transition_entropy_bits": cond_entropy,
        "source_transition_marginal_entropy_bits": marginal_entropy,
        "source_transition_joint_entropy_bits": joint_entropy,
        "source_entropy_note": "conditional H(next|prev) and marginal/joint entropies over valid consecutive pairs",
    }


def closure_chambers_sorted(diag: dict) -> list[dict]:
    closure = (diag.get("projection") or {}).get("closure") or {}
    chambers = list(closure.get("chambers") or [])
    return sorted(chambers, key=lambda c: (int(c.get("k", 0)), int(c.get("region", 0))))


def route_stops_sorted(diag: dict) -> list[dict]:
    stops = list((diag.get("route") or {}).get("stops") or [])
    return sorted(stops, key=lambda s: int(s.get("order", 0)))


def level_score_components(metrics: dict) -> dict:
    w = WEIGHTS["level"]
    comps = {
        "graph_jaccard": clamp01(metrics["closure_graph"]["jaccard"]),
        "chronology_skill": clamp01(metrics["chronology"]["chronology_skill_over_order0"]),
        "sky_match": clamp01(metrics["sky"]["sky_match"]),
        "aperture_portal_match": clamp01(metrics["aperture_portal"]["match"]),
        "extent_match": clamp01(metrics["extent"]["match"]),
        "portal_non_cyclic": clamp01(1.0 - metrics["portal"]["cyclic_fraction"]),
    }
    score = sum(w[k] * comps[k] for k in w)
    return {"components": comps, "score": score, "weights": dict(w)}


def plan_topology_metrics(diag: dict, world: dict | None = None) -> dict:
    """Additive RegionComplexPlan topology/source-alignment evidence."""
    projection = (diag.get("projection") or {}) if isinstance(diag, dict) else {}
    plan = projection.get("plan") if isinstance(projection, dict) else None
    if not isinstance(plan, dict):
        plan = diag.get("plan") if isinstance(diag, dict) else None
    closure = (projection.get("closure") or {}) if isinstance(projection, dict) else {}
    chambers = closure.get("chambers") or []
    route = (diag.get("route") or {}) if isinstance(diag, dict) else {}
    source_regions = set()
    if isinstance(world, dict):
        source_regions = {
            int(r["id"]) for r in world.get("regions", []) if "id" in r
        }
    if not isinstance(plan, dict):
        return {"present": False, "reason": "plan absent"}
    nodes = [n for n in (plan.get("nodes") or []) if isinstance(n, dict)]
    edges = [e for e in (plan.get("edges") or []) if isinstance(e, dict)]
    if not nodes:
        return {"present": False, "reason": "plan nodes empty"}
    required_node = (
        "u0",
        "u1",
        "v0",
        "v1",
        "floor_y",
        "ceil_y",
        "openness",
        "sky",
        "material_form",
        "region",
    )
    required_edge = ("a", "b", "tree", "portal_kind")
    missing_node = sum(
        1 for n in nodes if any(field not in n for field in required_node)
    )
    missing_edge = sum(
        1 for e in edges if any(field not in e for field in required_edge)
    )
    node_regions = set()
    for n in nodes:
        try:
            node_regions.add(int(n.get("region", -1)))
        except (TypeError, ValueError):
            pass
    closure_regions = set()
    for c in chambers:
        try:
            closure_regions.add(int(c.get("region", -1)))
        except (TypeError, ValueError):
            pass
    route_region_list = []
    for s in route.get("stops") or []:
        try:
            route_region_list.append(int(s.get("region", -1)))
        except (TypeError, ValueError):
            pass
    route_regions = set(route_region_list)
    tree_edges = sum(1 for e in edges if e.get("tree"))
    loop_edges = len(edges) - tree_edges
    components = int(plan.get("components", 1) or 1)
    loops_formula = len(edges) - len(nodes) + components
    loops_declared = plan.get("loops")
    try:
        loops_consistent = (
            loops_declared is not None and int(loops_declared) == loops_formula
        )
    except (TypeError, ValueError):
        loops_consistent = False
    portal_kinds = sorted(
        {
            int(e.get("portal_kind"))
            for e in edges
            if isinstance(e.get("portal_kind"), (int, float))
        }
    )
    portal_relations = sum(1 for e in edges if isinstance(e.get("portal"), dict))
    level_or_dihedral = sum(
        1
        for e in edges
        if e.get("level_delta") is not None or e.get("dihedral") is not None
    )
    motor_relations = sum(1 for e in edges if e.get("motor") is not None)
    sky_nodes = sum(1 for n in nodes if bool(n.get("sky")))
    measured_nodes = sum(1 for n in nodes if bool(n.get("measured")))
    provenance_counts: dict[str, int] = {}
    for n in nodes:
        prov = n.get("provenance") if isinstance(n.get("provenance"), dict) else {}
        origin = str(prov.get("origin", "unknown"))
        provenance_counts[origin] = provenance_counts.get(origin, 0) + 1
    floor_ys = [float(n.get("floor_y", 0.0)) for n in nodes]
    ceil_ys = [float(n.get("ceil_y", 0.0)) for n in nodes]
    return {
        "present": True,
        "schema": plan.get("schema"),
        "nodes": len(nodes),
        "edges": len(edges),
        "tree_edges": tree_edges,
        "loop_edges": loop_edges,
        "branches": plan.get("branches"),
        "loops": loops_declared,
        "loops_formula": loops_formula,
        "loops_consistent": loops_consistent,
        "levels": plan.get("levels"),
        "components": components,
        "root": plan.get("root"),
        "sky_nodes": sky_nodes,
        "measured_nodes": measured_nodes,
        "missing_required_node_fields": missing_node,
        "missing_required_edge_fields": missing_edge,
        "node_regions": sorted(node_regions),
        "node_regions_match_closure": node_regions == closure_regions
        if closure_regions
        else False,
        "node_regions_in_source": node_regions.issubset(source_regions)
        if source_regions
        else None,
        "route_stops": len(route_region_list),
        "route_regions_match_nodes": route_regions == node_regions
        if route_region_list
        else None,
        "portal_relations": portal_relations,
        "portal_kinds": portal_kinds,
        "level_or_dihedral_relations": level_or_dihedral,
        "motor_relations": motor_relations,
        "node_provenance_counts": provenance_counts,
        "floor_y_range": [min(floor_ys), max(floor_ys)] if floor_ys else None,
        "ceil_y_range": [min(ceil_ys), max(ceil_ys)] if ceil_ys else None,
    }


def make_synthetic_closure(n_regions: int = 8) -> dict:
    chambers = []
    for k in range(n_regions):
        chambers.append(
            {
                "k": k,
                "region": k,
                "width": 8.0,
                "length": 8.0,
                "height": 4.0,
                "openness": 0.10,
                "opening": 0.10,
                "door_half": 2.0,
                "door_top": 2.0,
                "portal_kind": k % 3,
                "annex": False,
                "feature_count": 6,
                "features_by_support": [2, 2, 2],
                "observed_luminaire": False,
                "style": "generic",
                "variant": 0,
                "form": 0,
                "predecessor": None if k == 0 else k - 1,
                "transition_weight": 0.0 if k == 0 else 1.0,
            }
        )
    stops = []
    for k in range(n_regions):
        stops.append(
            {
                "order": k,
                "k": k,
                "region": k,
                "portal_kind": None if k == 0 else k % 3,
                "portal_open": False,
                "portal_door_top": 2.0 if k else None,
                "feature_count": 6,
                "features_by_support": [2, 2, 2],
                "observed_luminaire": False,
                "style": "generic",
                "variant": 0,
            }
        )
    return {
        "diagnostics": {
            "schema": "rheo-unfold-diagnostics/1",
            "projection": {
                "closure": {
                    "chambers": chambers,
                    "digest": "synthetic_generic_closure",
                    "distinct_signatures": 1,
                    "repeated_ratio": 0.0,
                },
                "feature_quads": n_regions * 6,
            },
            "route": {
                "stops": stops,
                "feature_count": n_regions * 6,
                "distinct_regions": n_regions,
                "biome_regions": n_regions,
                "route_theme_coverage": 0.0,
                "observed_luminaires": 0,
                "portal_count": n_regions - 1,
            },
        },
        "trace": [
            {"event": "route_visit", "frame": 0, "region": k, "k": k, "stop": k}
            for k in range(n_regions)
        ],
        "play_manifest": None,
    }


def closure_edges_from_plan(diag: dict) -> set[tuple[int, int]] | None:
    """Read the unfolded RegionComplexPlan region graph, not the chamber list.

    `closure.chambers` is an ordered per-region summary; its consecutive pairs
    collapse a branching plan (nodes/edges) into a path. When the plan is
    present, its `a_region`/`b_region` edges are the actual closure graph.
    """
    projection = diag.get("projection") if isinstance(diag, dict) else None
    if not isinstance(projection, dict):
        return None
    plan = projection.get("plan")
    if not isinstance(plan, dict):
        return None
    raw_edges = plan.get("edges")
    if not isinstance(raw_edges, list) or not raw_edges:
        return None
    node_region: dict[int, int] = {}
    for index, node in enumerate(plan.get("nodes") or []):
        if not isinstance(node, dict):
            continue
        try:
            node_region[int(node.get("id", index))] = int(node.get("region", -1))
        except (TypeError, ValueError):
            continue
    edges: set[tuple[int, int]] = set()
    for edge in raw_edges:
        if not isinstance(edge, dict):
            continue
        try:
            a = int(edge.get("a_region", node_region.get(int(edge.get("a", -1)), -1)))
            b = int(edge.get("b_region", node_region.get(int(edge.get("b", -1)), -1)))
        except (TypeError, ValueError):
            continue
        if a != b and a >= 0 and b >= 0:
            edges.add((min(a, b), max(a, b)))
    return edges or None


def level_metrics(
    world: dict,
    diag: dict,
    trace: list[dict],
    chronology: list[int],
    world_edges_override: set[tuple[int, int]] | None = None,
) -> dict:
    regions = world.get("regions", [])
    n_regions = len(regions)
    ids = [int(r["id"]) for r in regions]
    src_edges, edge_counts = source_edges(world)
    if world_edges_override is not None:
        src_edges = world_edges_override
    chambers = closure_chambers_sorted(diag)
    stops = route_stops_sorted(diag)
    visits = [ev for ev in trace if ev.get("event") == "route_visit"]
    visits.sort(key=lambda ev: (int(ev.get("frame", 0)), int(ev.get("stop", 0))))

    closure_pairs = [
        (chambers[i]["region"], chambers[i + 1]["region"])
        for i in range(len(chambers) - 1)
    ]
    route_pairs = [(stops[i]["region"], stops[i + 1]["region"]) for i in range(len(stops) - 1)]
    play_pairs = [
        (visits[i]["region"], visits[i + 1]["region"]) for i in range(len(visits) - 1)
    ]
    closure_edges = closure_edges_from_plan(diag)
    if closure_edges is None:
        closure_edges = undirected_edges(closure_pairs)
    route_edges = undirected_edges(route_pairs)
    play_edges = undirected_edges(play_pairs)

    closure_graph = graph_compare(closure_edges, src_edges)
    route_graph = graph_compare(route_edges, src_edges)
    play_graph = graph_compare(play_edges, src_edges)
    source_density = len(src_edges) / max(n_regions * (n_regions - 1) / 2, 1)
    for graph, edges in (
        (closure_graph, closure_edges),
        (route_graph, route_edges),
        (play_graph, play_edges),
    ):
        graph["density"] = len(edges) / max(n_regions * (n_regions - 1) / 2, 1)
        graph["degree_tv"] = degree_tv(edges, src_edges, ids)
        graph["path_fraction"] = graph_path_fraction(edges, ids)
    contact_weights: dict[tuple[int, int], float] = {}
    for contact in world.get("contacts", []):
        key = (min(int(contact["a"]), int(contact["b"])), max(int(contact["a"]), int(contact["b"])))
        weight = float(contact.get("weight", 0.0)) + 1e-6 * float(contact.get("transitions", 0))
        contact_weights[key] = max(contact_weights.get(key, 0.0), weight)
    path_frac = graph_path_fraction(closure_edges, ids)
    source_path_frac = graph_path_fraction(src_edges, ids)

    valid_regions = [int(r["id"]) for r in regions]
    route_region_ids = [int(s["region"]) for s in stops]
    distinct_route = sorted(set(route_region_ids))
    biome_regions = int((diag.get("route") or {}).get("biome_regions", n_regions))
    route_theme_coverage = float((diag.get("route") or {}).get("route_theme_coverage", 0.0))
    features_by_region: dict[int, int] = {rid: 0 for rid in valid_regions}
    for f in world.get("features", []):
        rid = int(f.get("region", -1))
        if rid in features_by_region:
            features_by_region[rid] += 1
    total_features = len(world.get("features", []))
    unique_route_features = sum(features_by_region.get(rid, 0) for rid in distinct_route)
    stop_region_features = [features_by_region.get(rid, 0) for rid in route_region_ids]
    route_total_features = int((diag.get("route") or {}).get("feature_count", sum(stop_region_features)))
    duplication = (
        max(0.0, 1.0 - unique_route_features / max(route_total_features, 1))
        if route_total_features
        else 0.0
    )

    # Portal/open-sky/extents matched by region id.
    src_regions = {int(r["id"]): r for r in regions}
    closure_by_region: dict[int, dict] = {}
    for c in chambers:
        closure_by_region[int(c["region"])] = c
    matched_ids = sorted(set(src_regions) & set(closure_by_region))
    aperture_err = []
    openness_dropped_err = []
    closure_opening_err = []
    portal_width_err = []
    floor_level_err = []
    cyclic = []
    for c in chambers:
        cyclic.append(1.0 if (int(c.get("portal_kind", -1)) % 3) == (int(c.get("k", 0)) % 3) else 0.0)
    for rid in matched_ids:
        s = src_regions[rid]
        c = closure_by_region[rid]
        aperture_err.append(abs(float(c.get("openness", 0.0)) - float(s.get("aperture", 0.0))))
        # `measured_openness` carries the region's semantic openness; `openness`
        # on the chamber row is the aperture/opening dimension.
        c_openness = float(c.get("measured_openness", c.get("openness", 0.0)))
        openness_dropped_err.append(
            abs(c_openness - float(s.get("openness", 0.0)))
        )
        if "opening" in c:
            closure_opening_err.append(
                abs(float(c.get("opening", 0.0)) - float(s.get("aperture", 0.0)))
            )
        if "portal_width" in c:
            c_portal_width = float(c.get("portal_width", 0.0))
        else:
            c_width = max(float(c.get("width", 1e-6)), 1e-6)
            c_portal_width = 2.0 * float(c.get("door_half", 0.0)) / c_width
        portal_width_err.append(abs(c_portal_width - float(s.get("portal_width", 0.0))))
        s_floor = (s.get("support") or {}).get("floor_level")
        c_floor = c.get("floor_level")
        if s_floor is not None and c_floor is not None:
            floor_level_err.append(abs(float(c_floor) - float(s_floor)))

    aperture_mae = float(np.mean(aperture_err)) if aperture_err else 0.0
    openness_dropped_mae = float(np.mean(openness_dropped_err)) if openness_dropped_err else 0.0
    closure_opening_mae = float(np.mean(closure_opening_err)) if closure_opening_err else 0.0
    portal_width_mae = float(np.mean(portal_width_err)) if portal_width_err else 0.0
    floor_level_mae = float(np.mean(floor_level_err)) if floor_level_err else None
    cyclic_fraction = float(np.mean(cyclic)) if cyclic else 0.0

    weights = [max(float(r.get("weight", 0.0)), 0.0) for r in regions]
    total_weight = sum(weights)
    sky_mass = (
        sum(
            w
            for w, r in zip(weights, regions)
            if float(r.get("ceiling_openness", 0.0)) >= 0.5
        )
        / total_weight
        if total_weight > 0
        else 0.0
    )
    sky_simple = sum(1 for r in regions if float(r.get("ceiling_openness", 0.0)) >= 0.5) / max(
        n_regions, 1
    )
    closure_sky_values = [
        float(c.get("ceiling_openness", c.get("sky_openness", 0.0)))
        for c in chambers
    ]
    closure_has_sky_field = any(
        ("ceiling_openness" in c or "sky_openness" in c) for c in chambers
    )
    # Match the source definition: weighted fraction of regions whose
    # measured openness classifies them as sky (>= 0.5), not a mean openness.
    if closure_has_sky_field:
        closure_weight = 0.0
        closure_sky_weight = 0.0
        for c in chambers:
            rid = int(c.get("region", -1))
            weight = max(float((src_regions.get(rid) or {}).get("weight", 0.0)), 0.0)
            closure_weight += weight
            value = float(c.get("ceiling_openness", c.get("sky_openness", 0.0)))
            if value >= 0.5:
                closure_sky_weight += weight
        if closure_weight > 0.0:
            closure_sky_mass = closure_sky_weight / closure_weight
        else:
            closure_sky_mass = (
                sum(1 for value in closure_sky_values if value >= 0.5)
                / max(len(closure_sky_values), 1)
            )
    else:
        closure_sky_mass = 0.0
    if not closure_has_sky_field:
        closure_sky_recall = 0.0
    else:
        matched_sky = [
            rid
            for rid in matched_ids
            if float(src_regions[rid].get("ceiling_openness", 0.0)) >= 0.5
        ]
        closure_sky_recall = (
            sum(
                1
                for rid in matched_sky
                if float(
                    closure_by_region[rid].get(
                        "ceiling_openness", closure_by_region[rid].get("sky_openness", 0.0)
                    )
                )
                >= 0.5
            )
            / len(matched_sky)
            if matched_sky
            else 1.0
        )
    sky_match = 1.0 - abs(closure_sky_mass - sky_mass)

    src_ext_norm = []
    closure_ext_norm = []
    src_aspect = []
    closure_aspect = []
    for rid in matched_ids:
        s_ext = [float(x) for x in src_regions[rid].get("extent", [1, 1, 1])]
        c = closure_by_region[rid]
        c_ext = [float(c.get("width", 1.0)), float(c.get("length", 1.0)), float(c.get("height", 1.0))]
        s_sum = max(sum(s_ext), 1e-9)
        c_sum = max(sum(c_ext), 1e-9)
        src_ext_norm.extend(x / s_sum for x in s_ext)
        closure_ext_norm.extend(x / c_sum for x in c_ext)
        src_aspect.append(s_ext[0] / max(s_ext[0] + s_ext[1], 1e-9))
        closure_aspect.append(c_ext[0] / max(c_ext[0] + c_ext[1], 1e-9))
    extent_w1 = w1_sorted(src_ext_norm, closure_ext_norm) if (src_ext_norm and closure_ext_norm) else 1.0
    aspect_w1 = w1_sorted(src_aspect, closure_aspect) if (src_aspect and closure_aspect) else 1.0
    src_heights = [
        float(src_regions[rid].get("extent", [1, 1, 1])[2]) for rid in matched_ids
    ]
    closure_heights = [float(closure_by_region[rid].get("height", 1.0)) for rid in matched_ids]
    def cv(values):
        a = np.asarray(values, float)
        return float(a.std() / max(abs(a.mean()), 1e-9)) if a.size else 0.0
    height_cv_ratio = cv(closure_heights) / max(cv(src_heights), 1e-4)
    source_floor_avail = (
        sum(1 for r in regions if (r.get("support") or {}).get("floor_level") is not None)
        / max(n_regions, 1)
    )
    closure_floor_avail = (
        sum(1 for c in chambers if c.get("floor_level") is not None) / max(len(chambers), 1)
    )
    floor_level_available = (
        sum(
            1
            for rid in matched_ids
            if (src_regions[rid].get("support") or {}).get("floor_level") is not None
            and closure_by_region[rid].get("floor_level") is not None
        )
        / max(len(matched_ids), 1)
    )

    aperture_sim = exp_sim(aperture_mae, 0.08)
    portal_width_sim = exp_sim(portal_width_mae, 0.20)
    openness_semantic_sim = exp_sim(openness_dropped_mae, 0.25)
    aperture_portal_match = (
        0.40 * aperture_sim + 0.35 * portal_width_sim + 0.25 * openness_semantic_sim
    )
    extent_match = (
        0.55 * exp_sim(extent_w1, 0.15)
        + 0.25 * exp_sim(aspect_w1, 0.15)
        + 0.20 * exp_sim(abs(math.log(max(height_cv_ratio, 1e-6))), 0.7)
    )

    chron = chronology_metrics(chronology, n_regions, src_edges, contact_weights)
    metrics = {
        "source_graph": {
            "regions": n_regions,
            **edge_counts,
            "density": source_density,
            "path_fraction": source_path_frac,
        },
        "closure_graph": closure_graph,
        "route_graph": route_graph,
        "play_graph": play_graph,
        "closure_path_fraction": path_frac,
        "route": {
            "stops": len(stops),
            "distinct_regions": len(distinct_route),
            "biome_regions": biome_regions,
            "distinct_region_coverage": len(distinct_route) / max(biome_regions, 1),
            "route_theme_coverage": route_theme_coverage,
            "route_edge_precision": route_graph["precision"],
            "route_edge_recall_over_source_edges": route_graph["recall"],
            "play_edge_precision": play_graph["precision"],
            "play_source_edge_recall": play_graph["recall"],
            "unique_region_feature_count": unique_route_features,
            "route_feature_count": route_total_features,
            "route_unique_feature_coverage": unique_route_features / max(total_features, 1),
            "route_feature_duplication_rate": duplication,
            "world_feature_count": total_features,
            "route_theme_coverage_label": "diagnostics.route_theme_coverage",
        },
        "chronology": chron,
        "portal": {
            "cyclic_fraction": cyclic_fraction,
            "chambers": len(chambers),
            "kinds": [int(c.get("portal_kind", -1)) for c in chambers],
            "ks": [int(c.get("k", 0)) for c in chambers],
            "rule": "portal_kind == k % 3",
        },
        "aperture_portal": {
            "matched_regions": len(matched_ids),
            "aperture_mae": aperture_mae,
            "source_aperture_vs_closure_openness_mae": aperture_mae,
            "openness_dropped_mae": openness_dropped_mae,
            "source_openness_vs_closure_openness_mae": openness_dropped_mae,
            "closure_opening_vs_source_aperture_mae": closure_opening_mae,
            "portal_width_mae": portal_width_mae,
            "aperture_sim": aperture_sim,
            "portal_width_sim": portal_width_sim,
            "openness_semantic_sim": openness_semantic_sim,
            "match": aperture_portal_match,
            "openness_semantics_flag": "source openness != closure chamber openness (closure openness tracks source aperture)",
        },
        "sky": {
            "source_sky_mass_fraction_weighted": sky_mass,
            "source_sky_mass_fraction_simple": sky_simple,
            "closure_sky_mass_fraction": closure_sky_mass,
            "closure_sky_recall": closure_sky_recall,
            "sky_match": sky_match,
            "closure_has_sky_field": closure_has_sky_field,
        },
        "extent": {
            "extent_normalized_w1": extent_w1,
            "aspect_normalized_w1": aspect_w1,
            "height_cv_ratio": height_cv_ratio,
            "source_height_cv": cv(src_heights),
            "closure_height_cv": cv(closure_heights),
            "floor_level_availability_source": source_floor_avail,
            "floor_level_availability_closure": closure_floor_avail,
            "floor_level_availability_both": floor_level_available,
            "floor_level_mae": floor_level_mae,
            "match": extent_match,
        },
        "matched_regions": len(matched_ids),
        "plan_topology": plan_topology_metrics(diag, world),
        "component_agreement": {
            "contact_graph": {
                "closure_jaccard": closure_graph["jaccard"],
                "closure_precision": closure_graph["precision"],
                "closure_recall": closure_graph["recall"],
                "route_jaccard": route_graph["jaccard"],
                "play_jaccard": play_graph["jaccard"],
            },
            "portal": {
                "aperture_portal_match": aperture_portal_match,
                "portal_non_cyclic": clamp01(1.0 - cyclic_fraction),
                "portal_width_mae": portal_width_mae,
                "cyclic_fraction": cyclic_fraction,
            },
            "open_sky": {
                "sky_match": sky_match,
                "closure_sky_mass_fraction": closure_sky_mass,
                "source_sky_mass_fraction_weighted": sky_mass,
                "closure_sky_recall": closure_sky_recall,
            },
            "extent": {
                "extent_match": extent_match,
                "extent_normalized_w1": extent_w1,
                "aspect_normalized_w1": aspect_w1,
                "height_cv_ratio": height_cv_ratio,
            },
        },
    }
    return metrics


# ------------------------------------------------------------------ world/region data

def build_region_frame_lists(chronology: list[int], n_frames: int) -> dict[int, list[int]]:
    stride = max(1, n_frames // max(len(chronology), 1))
    out: dict[int, list[int]] = {}
    for slot, region in enumerate(chronology):
        region = int(region)
        if region == 0xFFFF:
            continue
        frame_index = slot * stride
        if frame_index >= n_frames:
            continue
        out.setdefault(region, []).append(frame_index)
    return out


def render_slices_from_trace(trace: list[dict], n_render_frames: int) -> list[dict]:
    visits = [ev for ev in trace if ev.get("event") == "route_visit"]
    visits.sort(key=lambda ev: (int(ev.get("frame", 0)), int(ev.get("stop", 0))))
    starts = []
    for ev in visits:
        start = max(0, int(ev.get("frame", 0)) - WARMUP_FRAMES)
        start = min(start, n_render_frames)
        if starts and start == starts[-1]:
            # Multiple route visits at/before warmup collapse into the same
            # recorded frame boundary; keep the latest region for that slice.
            starts[-1] = (start, ev)
        else:
            starts.append((start, ev))
    slices = []
    for i, (start, ev) in enumerate(starts):
        end = starts[i + 1][0] if i + 1 < len(starts) else n_render_frames
        if end <= start:
            continue
        slices.append(
            {
                "region": int(ev.get("region", -1)),
                "k": ev.get("k"),
                "stop": ev.get("stop"),
                "start": start,
                "end": end,
                "frames": end - start,
                "visit": ev,
            }
        )
    return slices


def world_material_stats(world: dict) -> dict:
    materials = world.get("materials", []) or []
    regions = world.get("regions", []) or []
    schema = world.get("schema", "")
    roughness = [round(float(m.get("roughness", 0.0)), 6) for m in materials]
    roughness_unique = len(set(roughness))
    rough_groups: dict[float, float] = {}
    for m, value in zip(materials, roughness):
        rough_groups[value] = rough_groups.get(value, 0.0) + max(
            float(m.get("weight", 0.0)), 1e-9
        )
    roughness_entropy = entropy_bits(rough_groups.values()) if rough_groups else 0.0
    forms = [int(m.get("form", 0)) for m in materials]
    weight_total = sum(max(float(m.get("weight", 0.0)), 0.0) for m in materials)
    nonzero_form_fraction_weighted = (
        sum(
            max(float(m.get("weight", 0.0)), 0.0)
            for m in materials
            if int(m.get("form", 0)) != 0
        )
        / weight_total
        if weight_total > 0
        else 0.0
    )
    nonzero_form_fraction_count = (
        sum(1 for f in forms if f != 0) / len(forms) if forms else 0.0
    )
    appearance_count = 0
    spatial_form_nonzero = 0
    for m in materials:
        app = m.get("appearance")
        if isinstance(app, dict):
            appearance_count += 1
            sf = app.get("spatial_form") or {}
            if any(
                abs(float(sf.get(k, 0.0))) > 1e-6
                for k in (
                    "band_energy",
                    "orientation_anisotropy",
                    "edge_density",
                    "contrast",
                    "periodicity_scale",
                    "component_size_mean",
                    "relief",
                    "roughness",
                )
                if k != "band_energy"
            ) or any(abs(float(x)) > 1e-6 for x in sf.get("band_energy", [])):
                spatial_form_nonzero += 1
    material_count = len(materials)
    region_support = [r.get("support") for r in regions]
    support_patches = sum(
        len((r.get("support") or {}).get("surface_patches", []))
        for r in regions
        if isinstance(r.get("support"), dict)
    )
    floor_levels = [
        r["support"].get("floor_level")
        for r in regions
        if isinstance(r.get("support"), dict) and r["support"].get("floor_level") is not None
    ]
    contact_relations = sum(
        1 for c in world.get("contacts", []) if isinstance(c.get("relation"), dict)
    )
    object_detail = sum(
        1 for f in world.get("features", []) if isinstance(f.get("object"), dict)
    )
    return {
        "schema": schema,
        "material_count": material_count,
        "roughness_unique": roughness_unique,
        "roughness_entropy_bits": roughness_entropy,
        "nonzero_form_fraction_weighted": nonzero_form_fraction_weighted,
        "nonzero_form_fraction_count": nonzero_form_fraction_count,
        "form_counts": {
            str(form): sum(1 for f in forms if f == form) for form in sorted(set(forms))
        },
        "spatial_form_coverage": appearance_count / max(material_count, 1),
        "v2_material_appearance_count": appearance_count,
        "v2_spatial_form_nonzero_count": spatial_form_nonzero,
        "v2_spatial_form_coverage_nonzero": spatial_form_nonzero / max(material_count, 1),
        "v2_region_support_count": sum(1 for s in region_support if isinstance(s, dict)),
        "v2_surface_patches": support_patches,
        "v2_floor_level_regions": len(floor_levels),
        "v2_contact_relations": contact_relations,
        "v2_object_details": object_detail,
        "legacy_v1_no_v2_detail": schema == "rheo-observed-world/1",
    }


def wall_form_agreement(
    world: dict, region_frames: dict[int, list[int]], source_metrics: list[dict]
) -> dict:
    rows = []
    agree = 0
    valid_rows = 0
    for region in world.get("regions", []):
        rid = int(region["id"])
        frames = region_frames.get(rid, [])
        classes = [int(source_metrics[i]["wall_class"]) for i in frames if i < len(source_metrics)]
        world_form = int(region.get("wall_form", region.get("form", 0)))
        if classes:
            vals, counts = np.unique(classes, return_counts=True)
            measured = int(vals[int(np.argmax(counts))])
            ok = measured == world_form
            agree += 1 if ok else 0
            valid_rows += 1
            anisotropies = [float(source_metrics[i]["wall_anisotropy"]) for i in frames]
            details = [float(source_metrics[i]["wall_detail"]) for i in frames]
            median_aniso = float(np.median(anisotropies))
            median_detail = float(np.median(details))
        else:
            measured = None
            ok = False
            median_aniso = None
            median_detail = None
        rows.append(
            {
                "region": rid,
                "world_wall_form": world_form,
                "measured_wall_class": measured,
                "agree": bool(ok) if measured is not None else None,
                "source_frames": len(frames),
                "median_wall_anisotropy": median_aniso,
                "median_wall_detail": median_detail,
            }
        )
    agreement = agree / max(valid_rows, 1) if valid_rows else 0.0
    return {
        "agreement": agreement,
        "regions_with_source": valid_rows,
        "regions_total": len(rows),
        "rows": rows,
        "class_labels": {"0": "default", "1": "wood", "9": "panel"},
        "thresholds": {
            "wood_anisotropy_gt": THRESHOLDS["wall_plank_anisotropy"],
            "panel_detail_lt": THRESHOLDS["wall_panel_detail_ratio"],
            "luma_floor": THRESHOLDS["wall_detail_luma_floor"],
            "band_y": THRESHOLDS["wall_band"],
        },
    }


def _finite_number(value) -> bool:
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(float(value))
    )


def _finite_vec(value, length: int, nonneg: bool = False) -> bool:
    if not isinstance(value, (list, tuple)) or len(value) != length:
        return False
    try:
        vals = [float(v) for v in value]
    except (TypeError, ValueError):
        return False
    if any((not math.isfinite(v)) or (nonneg and v < 0.0) for v in vals):
        return False
    return True


ATTACHMENT_KINDS = ("surface", "free", "camera_viewport", "camera_held", "observer")
TEMPORAL_MODES = ("static", "animated", "moving", "transient", "observer_attached")
OBSERVER_ATTACHMENTS = ("observer", "camera_held", "camera_viewport")
RICH_DETAIL_FIELDS = (
    "anchor_world",
    "orientation",
    "extent_world",
    "depth",
    "relief",
    "lifetime_s",
    "cadence_hz",
)


def object_detail_fidelity(world: dict) -> dict:
    """Consume richer ObjectDetail fields where present and record coverage/gap."""
    features = world.get("features", []) or []
    materials = world.get("materials", []) or []
    n = len(features)
    field_counts = {field: 0 for field in RICH_DETAIL_FIELDS}
    attachment_counts: dict[str, int] = {}
    temporal_counts: dict[str, int] = {}
    producer_counts: dict[str, int] = {}
    observer_attached_count = 0
    world_surface_count = 0
    observer_flag_mismatch = 0
    invalid_detail = 0
    detail_valid_count = 0
    base_counts = {
        "anchor_2d": 0,
        "half_extent": 0,
        "emission": 0,
        "material": 0,
        "attachment": 0,
        "temporal": 0,
        "provenance_observed": 0,
    }
    for feature in features:
        anchor = feature.get("anchor")
        half_extent = feature.get("half_extent")
        emission = feature.get("emission")
        material = feature.get("material")
        prov = feature.get("provenance") or {}
        obj = feature.get("object")
        valid_base = True
        if _finite_vec(anchor, 2):
            base_counts["anchor_2d"] += 1
        else:
            valid_base = False
        if _finite_vec(half_extent, 2, nonneg=True):
            base_counts["half_extent"] += 1
        else:
            valid_base = False
        if _finite_number(emission) and float(emission) >= 0.0:
            base_counts["emission"] += 1
        else:
            valid_base = False
        if (
            isinstance(material, int)
            and not isinstance(material, bool)
            and 0 <= material < len(materials)
        ):
            base_counts["material"] += 1
        else:
            valid_base = False
        if (
            str(prov.get("origin", "")) == "observed"
            and str(prov.get("producer", "")) != "inferred_closure"
        ):
            base_counts["provenance_observed"] += 1
        else:
            valid_base = False
        if not isinstance(obj, dict):
            invalid_detail += 1
            continue
        detail_valid = True
        if obj.get("anchor_world") is not None and not _finite_vec(
            obj.get("anchor_world"), 3
        ):
            detail_valid = False
        elif obj.get("anchor_world") is not None:
            field_counts["anchor_world"] += 1
        if obj.get("orientation") is not None and not _finite_vec(
            obj.get("orientation"), 3
        ):
            detail_valid = False
        elif obj.get("orientation") is not None:
            field_counts["orientation"] += 1
        if obj.get("extent_world") is not None and not _finite_vec(
            obj.get("extent_world"), 3, nonneg=True
        ):
            detail_valid = False
        elif obj.get("extent_world") is not None:
            field_counts["extent_world"] += 1
        for key in ("depth", "relief"):
            value = obj.get(key)
            if value is not None and (
                not _finite_number(value) or float(value) < 0.0
            ):
                detail_valid = False
            elif value is not None:
                field_counts[key] += 1
        life = obj.get("lifetime_s")
        if life is not None:
            if not _finite_vec(life, 2) or float(life[1]) < float(life[0]):
                detail_valid = False
            else:
                field_counts["lifetime_s"] += 1
        cadence = obj.get("cadence_hz")
        if cadence is not None:
            if not _finite_number(cadence) or float(cadence) < 0.0:
                detail_valid = False
            else:
                field_counts["cadence_hz"] += 1
        attachment = str(obj.get("attachment", "surface"))
        temporal = str(obj.get("temporal", "static"))
        if attachment not in ATTACHMENT_KINDS:
            detail_valid = False
        else:
            base_counts["attachment"] += 1
            attachment_counts[attachment] = attachment_counts.get(attachment, 0) + 1
        if temporal not in TEMPORAL_MODES:
            detail_valid = False
        else:
            base_counts["temporal"] += 1
            temporal_counts[temporal] = temporal_counts.get(temporal, 0) + 1
        observer_flag = obj.get("observer_attached")
        if observer_flag is not None and not isinstance(observer_flag, bool):
            detail_valid = False
            observer_flag = False
        observer_flag = bool(observer_flag)
        observer_implied = temporal == "observer_attached" or attachment in OBSERVER_ATTACHMENTS
        if observer_flag != observer_implied:
            observer_flag_mismatch += 1
        if observer_flag:
            observer_attached_count += 1
        elif attachment == "surface":
            world_surface_count += 1
        producer = str(prov.get("producer", "unknown"))
        producer_counts[producer] = producer_counts.get(producer, 0) + 1
        if not detail_valid:
            invalid_detail += 1
        else:
            detail_valid_count += 1
        if not valid_base:
            pass
    inv_n = 1.0 / max(n, 1)
    field_coverage = {
        field: (field_counts[field] * inv_n if n else 0.0)
        for field in RICH_DETAIL_FIELDS
    }
    base_coverage = {
        key: (base_counts[key] * inv_n if n else 0.0) for key in base_counts
    }
    base_score = (
        float(np.mean(list(base_coverage.values()))) if n else 0.0
    )
    measured_score = (
        float(np.mean(list(field_coverage.values()))) if n else 0.0
    )
    score = clamp01(0.35 * base_score + 0.65 * measured_score)
    return {
        "field_counts": field_counts,
        "field_coverage": field_coverage,
        "base_field_counts": base_counts,
        "base_field_coverage": base_coverage,
        "attachment_counts": attachment_counts,
        "temporal_counts": temporal_counts,
        "producer_counts": producer_counts,
        "world_surface_count": world_surface_count,
        "observer_attached_count": observer_attached_count,
        "observer_flag_mismatch": observer_flag_mismatch,
        "invalid_object_detail": invalid_detail,
        "detail_valid_count": detail_valid_count,
        "base_contract_score": base_score,
        "measured_detail_score": measured_score,
        "object_fidelity_score": score,
        "object_fidelity_gap": 1.0 - score,
    }


def provenance_stats(world: dict) -> dict:
    features = world.get("features", []) or []
    honest = 0
    origin_counts: dict[str, int] = {}
    producer_counts: dict[str, int] = {}
    invalid_observed = 0
    for f in features:
        prov = f.get("provenance") or {}
        origin = str(prov.get("origin", "unknown"))
        producer = str(prov.get("producer", "unknown"))
        origin_counts[origin] = origin_counts.get(origin, 0) + 1
        producer_counts[producer] = producer_counts.get(producer, 0) + 1
        if origin == "observed" and producer != "inferred_closure":
            honest += 1
        obj = f.get("object") if isinstance(f.get("object"), dict) else None
        observer_layer = False
        if obj is not None:
            observer_layer = (
                bool(obj.get("observer_attached"))
                or str(obj.get("temporal", "")) == "observer_attached"
                or str(obj.get("attachment", "")) in OBSERVER_ATTACHMENTS
            )
        if origin == "observed":
            if observer_layer:
                if producer not in ("observer_viewport", "observer_held"):
                    invalid_observed += 1
            elif producer not in ("observed_evidence", "seed_contact"):
                invalid_observed += 1
    n = len(features)
    objects = [f.get("object") for f in features if isinstance(f.get("object"), dict)]
    observer_attached = sum(
        1
        for o in objects
        if bool(o.get("observer_attached"))
        or str(o.get("temporal", "")) == "observer_attached"
        or str(o.get("attachment", "")) in OBSERVER_ATTACHMENTS
    )
    moving = sum(
        1
        for o in objects
        if str(o.get("temporal", "")) in ("moving", "animated", "transient")
    )
    static = len(features) - observer_attached - moving
    attachments = sorted(
        {str(o.get("attachment", "surface")) for o in objects}
    )
    orientation_detail = sum(1 for o in objects if o.get("orientation") is not None)
    fidelity = object_detail_fidelity(world)
    return {
        "feature_count": n,
        "observed_origin_non_inferred_closure": honest,
        "honesty_fraction": honest / max(n, 1) if n else 0.0,
        "honesty_gap": 1.0 - (honest / max(n, 1) if n else 0.0),
        "baseline_honesty_fraction": 0.0,
        "origin_counts": origin_counts,
        "producer_counts": producer_counts,
        "invalid_observed_provenance": invalid_observed,
        "v2_object_detail_count": len(objects),
        "v2_orientation_detail_count": orientation_detail,
        "v2_attachment_kinds": attachments,
        "static_object_count": static,
        "moving_actor_count": moving,
        "observer_layer_count": observer_attached,
        "observer_layer_separation": 1.0
        if observer_attached == 0
        else max(0.0, 1.0 - observer_attached / max(n, 1)),
        "object_detail_fidelity": fidelity,
    }


def closure_feature_metrics(world: dict, diag: dict) -> dict:
    regions = world.get("regions", [])
    all_features = world.get("features", [])

    def is_surface_feature(feature: dict) -> bool:
        obj = feature.get("object")
        if not isinstance(obj, dict):
            return True
        return (not bool(obj.get("observer_attached"))) and str(
            obj.get("attachment", "surface")
        ) == "surface"

    features = [f for f in all_features if is_surface_feature(f)]
    observer_process_count = sum(
        1
        for f in all_features
        if isinstance(f.get("object"), dict)
        and bool(f["object"].get("observer_attached"))
    )
    free_process_count = sum(
        1
        for f in all_features
        if isinstance(f.get("object"), dict)
        and not bool(f["object"].get("observer_attached"))
        and str(f["object"].get("attachment", "surface")) != "surface"
    )
    chambers = closure_chambers_sorted(diag)
    stops = route_stops_sorted(diag)
    unique_regions = sorted({int(c["region"]) for c in chambers})
    counts_by_region: dict[int, int] = {int(r["id"]): 0 for r in regions}
    for f in features:
        rid = int(f.get("region", -1))
        if rid in counts_by_region:
            counts_by_region[rid] += 1
    total_features = len(features)
    unique_region_feature_count = sum(counts_by_region.get(rid, 0) for rid in unique_regions)
    unique_region_feature_recall = unique_region_feature_count / max(total_features, 1)

    # Count-level coverage per unique closure region (chamber features_by_support
    # vs world region features_by_support).
    closure_feature_count = 0
    closure_unique_feature_slots = 0
    for rid in unique_regions:
        world_region = next((r for r in regions if int(r["id"]) == rid), None)
        if world_region is None:
            continue
        world_count = int(world_region.get("feature_count", counts_by_region.get(rid, 0)))
        chamber_here = [c for c in chambers if int(c["region"]) == rid]
        best = max((int(c.get("feature_count", 0)) for c in chamber_here), default=0)
        closure_unique_feature_slots += min(best, world_count)
    unique_region_feature_count_recall = closure_unique_feature_slots / max(
        unique_region_feature_count, 1
    )

    route_feature_count = int((diag.get("route") or {}).get("feature_count", 0))
    if route_feature_count == 0:
        route_feature_count = sum(int(s.get("feature_count", 0)) for s in stops)
    stop_feature_sum = sum(int(s.get("feature_count", 0)) for s in stops)
    duplication_rate = (
        max(0.0, 1.0 - closure_unique_feature_slots / max(route_feature_count, 1))
        if route_feature_count
        else 0.0
    )
    projection = diag.get("projection") or {}
    feature_quads = int(projection.get("feature_quads", 0) or 0)
    feature_quad_coverage_route = feature_quads / max(route_feature_count, 1)
    feature_quad_coverage_world = feature_quads / max(total_features, 1)

    def is_luminaire(feature: dict) -> bool:
        support = int(feature.get("support", 1))
        emission = float(feature.get("emission", 0.0))
        return (support == 2 and emission > 0.1) or (support != 2 and emission > 0.25)

    lum_features = [f for f in features if is_luminaire(f)]
    emissive_features = [f for f in features if float(f.get("emission", 0.0)) > 0.01]
    closure_regions = {int(c["region"]): c for c in chambers}
    lum_total = len(lum_features)
    lum_hit = sum(
        1
        for f in lum_features
        if int(f.get("region", -1)) in closure_regions
        and bool(closure_regions[int(f.get("region", -1))].get("observed_luminaire"))
    )
    visited_lum_regions = sorted(
        {
            int(f["region"])
            for f in lum_features
            if int(f.get("region", -1)) in closure_regions
        }
    )
    lum_visited_hit = sum(
        1
        for rid in visited_lum_regions
        if bool(closure_regions[rid].get("observed_luminaire"))
    )
    lum_recall_all = lum_hit / max(lum_total, 1)
    lum_recall_visited = lum_visited_hit / max(len(visited_lum_regions), 1)
    emissive_regions = sorted({int(f["region"]) for f in emissive_features})
    return {
        "chambers": len(chambers),
        "unique_regions": len(unique_regions),
        "unique_region_ids": unique_regions,
        "total_world_features": len(all_features),
        "surface_world_features": total_features,
        "non_surface_process_count": len(all_features) - total_features,
        "observer_attached_process_count": observer_process_count,
        "free_process_count": free_process_count,
        "unique_region_feature_count": unique_region_feature_count,
        "unique_region_feature_recall": unique_region_feature_recall,
        "unique_region_count_recall": unique_region_feature_count_recall,
        "route_feature_count": route_feature_count,
        "route_stop_feature_sum": stop_feature_sum,
        "closure_unique_feature_slots": closure_unique_feature_slots,
        "duplication_rate": duplication_rate,
        "feature_quads": feature_quads,
        "feature_quads_per_route_feature": feature_quad_coverage_route,
        "feature_quad_coverage_world": feature_quad_coverage_world,
        "feature_quad_coverage": clamp01(feature_quad_coverage_route),
        "luminaire_feature_count": lum_total,
        "luminaire_feature_recall_all": lum_recall_all,
        "luminaire_region_recall_visited": lum_recall_visited,
        "luminaire_recall": lum_recall_visited,
        "luminaire_visited_regions": visited_lum_regions,
        "emissive_feature_count": len(emissive_features),
        "emissive_region_count": len(emissive_regions),
        "observed_luminaire_chambers": sum(
            1 for c in chambers if bool(c.get("observed_luminaire"))
        ),
        "luminaire_rule": "support==2 & emission>0.1 or support!=2 & emission>0.25",
        "closure_recall_component": clamp01(
            0.6 * unique_region_feature_recall
            + 0.2 * clamp01(feature_quad_coverage_route)
            + 0.2 * lum_recall_all
        ),
    }


def observer_mask_stats(bundle: Path) -> dict:
    work = bundle.parent / "work"
    mask_dir = work / "observer_masks"
    frames_dir = work / "frames"
    level_frames_dir = work / "level_frames"
    frame_paths = (
        sorted(p for p in frames_dir.iterdir() if p.suffix.lower() in (".png", ".jpg", ".jpeg"))
        if frames_dir.exists()
        else []
    )
    level_frame_paths = (
        sorted(p for p in level_frames_dir.iterdir() if p.suffix.lower() in (".png", ".jpg", ".jpeg"))
        if level_frames_dir.exists()
        else []
    )
    mask_paths = sorted(mask_dir.glob("*.png")) if mask_dir.exists() else []
    if not mask_paths:
        return {
            "present": False,
            "mask_files": 0,
            "evidence_frame_files": len(frame_paths),
            "level_frame_files": len(level_frame_paths),
            "mask_file_coverage": 0.0,
            "mask_coverage_of_level_frames": 0.0,
            "crop_observer_fraction": None,
            "bottom_band_world_leak": None,
            "bottom_band_observer_fraction": None,
            "honest": False,
            "detail": "observer_masks missing",
        }
    crop_obs = []
    bottom_obs = []
    bottom_leak = []
    for path in mask_paths:
        arr = np.asarray(Image.open(path).convert("L"))
        h, w = arr.shape
        crop = arr[
            int(h * CROP_BOX[1]) : int(math.ceil(h * CROP_BOX[3])),
            int(w * CROP_BOX[0]) : int(math.ceil(w * CROP_BOX[2])),
        ]
        crop_obs.append(float((crop < 128).mean()))
        bottom = arr[int(h * 0.88) :, :]
        bottom_obs.append(float((bottom < 128).mean()))
        bottom_leak.append(float((bottom >= 128).mean()))
    coverage = len(mask_paths) / max(len(frame_paths), 1) if frame_paths else 1.0
    level_coverage = len(mask_paths) / max(len(level_frame_paths), 1) if level_frame_paths else 0.0
    crop_frac = float(np.mean(crop_obs))
    bot_obs = float(np.mean(bottom_obs))
    bot_leak = float(np.mean(bottom_leak))
    honest = (
        coverage >= 0.5
        and crop_frac <= THRESHOLDS["observer_crop_observer_max"]
        and bot_leak <= THRESHOLDS["observer_bottom_leak_max"]
    )
    return {
        "present": True,
        "mask_files": len(mask_paths),
        "evidence_frame_files": len(frame_paths),
        "level_frame_files": len(level_frame_paths),
        "mask_file_coverage": coverage,
        "mask_coverage_of_level_frames": level_coverage,
        "crop_observer_fraction": crop_frac,
        "bottom_band_observer_fraction": bot_obs,
        "bottom_band_world_leak": bot_leak,
        "honest": honest,
        "detail": "white=world, black=observer; coverage vs work/frames; bottom 12% band checked for observer leak",
    }


# ------------------------------------------------------------------ world evaluation

class WorldData:
    def __init__(self, label: str, inputs: dict):
        self.label = label
        self.inputs = inputs
        self.world = inputs["world"]
        self.report = inputs["report"]
        self.diag = inputs["diagnostics"]
        self.trace = inputs["trace"]
        self.bundle = inputs["bundle"]
        self.clip = inputs["clip"]
        self.chronology = [int(x) for x in self.world.get("chronology", [])]
        self.n_regions = len(self.world.get("regions", []))
        self.source_frames_dir = self.bundle.parent / "work" / "level_frames"
        self.work_dir = self.bundle.parent / "work"
        self.source_crops: list[np.ndarray] = []
        self.render_crops: list[np.ndarray] = []
        self.source_metrics: list[dict] = []
        self.render_metrics: list[dict] = []
        self._source_detection_cache: dict[int, list[dict]] = {}
        self._render_detection_cache: dict[int, list[dict]] = {}
        self._tile_source_detection_cache: dict[int, list[dict]] = {}
        self.region_frames = build_region_frame_lists(self.chronology, 300)
        self.render_slices = render_slices_from_trace(self.trace, 144)
        self.source_digest = (
            (self.report.get("biome") or {}).get("source_digest")
            or (self.report.get("seed") or {}).get("source_digest")
        )
        self.world_digest = sha256_bytes(
            json.dumps(self.world, sort_keys=True, separators=(",", ":")).encode()
        )
        # Report digest is authoritative for the bundle section check.
        self.report_world_digest = ((self.report.get("observed_world") or {}).get("world_digest"))
        self.section_digest = inputs["section_world_sha256"]

    def load_frames(self) -> None:
        t0 = time.perf_counter()
        self.source_crops = load_source_crops(self.source_frames_dir)
        self.render_crops = decode_clip_crops(self.clip)
        self.region_frames = build_region_frame_lists(
            self.chronology, len(self.source_crops)
        )
        self.render_slices = render_slices_from_trace(self.trace, len(self.render_crops))

    def compute_metrics(self) -> None:
        self.source_metrics = [surface_metrics(frame) for frame in self.source_crops]
        self.render_metrics = [surface_metrics(frame) for frame in self.render_crops]

    def source_detections_for_frames(self, frame_indices: list[int]) -> list[tuple[int, list[dict]]]:
        out = []
        for index in frame_indices:
            if index not in self._source_detection_cache:
                self._source_detection_cache[index] = detect_objects(self.source_crops[index])
            out.append((index, self._source_detection_cache[index]))
        return out

    def tile_detections_for_frames(self, frame_indices: list[int]) -> list[tuple[int, list[dict]]]:
        out = []
        for index in frame_indices:
            if index not in self._tile_source_detection_cache:
                shuffled = tile_shuffle_crop(self.source_crops[index])
                self._tile_source_detection_cache[index] = detect_objects(shuffled)
            out.append((index, self._tile_source_detection_cache[index]))
        return out

    def render_detections_for_frames(self, frame_indices: list[int]) -> list[tuple[int, list[dict]]]:
        out = []
        for index in frame_indices:
            if index not in self._render_detection_cache:
                self._render_detection_cache[index] = detect_objects(self.render_crops[index])
            out.append((index, self._render_detection_cache[index]))
        return out

    def source_region_detection_model(
        self,
        region_frames: dict[int, list[int]],
        source_world: dict | None = None,
        mode: str = "original",
        source_data: "WorldData | None" = None,
        static_frame: int | None = None,
    ) -> dict:
        """Generic detector vs full source world features (shared by controls).

        `source_data` supplies the source crops/detection caches (the target's
        own frames by default, or the swapped source world's frames); the
        source world record is `source_world` (filtered for static control).
        """
        if source_world is None:
            source_world = self.world
        det_data = source_data or self
        feat_by_region: dict[int, list[dict]] = {
            int(r["id"]): [] for r in source_world.get("regions", [])
        }
        for index, feature in enumerate(source_world.get("features", [])):
            rid = int(feature.get("region", -1))
            if rid in feat_by_region:
                copy = dict(feature)
                copy["_index"] = index
                feat_by_region[rid].append(copy)
        region_rows = []
        all_features = []
        all_detections = []
        region_detections: dict[int, list[dict]] = {}
        for region in source_world.get("regions", []):
            rid = int(region["id"])
            frames = region_frames.get(rid, [])
            chosen = sample_indices(frames, int(THRESHOLDS["detect_frames_per_region"]))
            if static_frame is not None:
                chosen = [static_frame] * max(len(chosen), 1)
            if mode == "tile":
                per_frame = det_data.tile_detections_for_frames(chosen)
            else:
                per_frame = det_data.source_detections_for_frames(chosen)
            dets = cluster_detections(per_frame)
            raw_per_frame = [dets_frame for _idx, dets_frame in per_frame]
            dist = detection_distribution(raw_per_frame)
            regions_feats = feat_by_region.get(rid, [])
            match = match_features(
                regions_feats, dets, float(THRESHOLDS["anchor_distance_max"])
            )
            region_detections[rid] = dets
            all_features.extend(regions_feats)
            all_detections.extend(dets)
            region_rows.append(
                {
                    "region": rid,
                    "source_frames_total": len(frames),
                    "sampled_frames": len(chosen),
                    "detections_clustered": len(dets),
                    "raw_detections": sum(len(d) for d in raw_per_frame),
                    "world_features": len(regions_feats),
                    "matches": match["n_matches"],
                    "precision": match["precision"],
                    "recall": match["recall"],
                    "anchor_mae": match["anchor_mae"],
                    "extent_log_error": match["extent_log_error"],
                    "support_agreement": match["support_agreement"],
                    "emission_abs_error": match["emission_abs_error"],
                    "orientation_abs_error": match["orientation_abs_error"],
                    "orientation_detail_matches": match["orientation_detail_matches"],
                    "rich_detail_matches": match["rich_detail_matches"],
                    "detection_density_per_frame": dist["density_per_frame"],
                    "detection_area_per_frame": dist["area_fraction_per_frame"],
                    "detection_orientation_hist": dist["orientation_hist"],
                    "detection_oriented_entropy_bits": dist["orientation_entropy_bits"],
                    "detection_emission_mean": dist["emission_mean"],
                    "detection_support_counts": dist["support_counts"],
                    "wall_form_world": int(region.get("wall_form", region.get("form", 0))),
                }
            )
        # Global aggregate
        global_match = match_features(
            all_features, all_detections, float(THRESHOLDS["anchor_distance_max"]) - 0.05
        )
        precision = (
            sum(r["matches"] for r in region_rows) / max(sum(r["detections_clustered"] for r in region_rows), 1)
            if region_rows
            else 0.0
        )
        recall = (
            sum(r["matches"] for r in region_rows) / max(sum(r["world_features"] for r in region_rows), 1)
            if region_rows
            else 0.0
        )
        matched_rows = [r for r in region_rows if r["matches"] > 0]
        orientation_rows = [
            r for r in region_rows if r.get("orientation_abs_error") is not None
        ]
        return {
            "regions": region_rows,
            "region_detections": region_detections,
            "global": {
                "features": len(all_features),
                "detections": len(all_detections),
                "matches": sum(r["matches"] for r in region_rows),
                "precision": precision,
                "recall": recall,
                "anchor_mae": float(np.mean([r["anchor_mae"] for r in matched_rows]))
                if matched_rows
                else 0.0,
                "extent_log_error": float(np.mean([r["extent_log_error"] for r in matched_rows]))
                if matched_rows
                else 0.0,
                "support_agreement": float(
                    np.mean([r["support_agreement"] for r in matched_rows])
                )
                if matched_rows
                else 0.0,
                "emission_abs_error": float(
                    np.mean([r["emission_abs_error"] for r in matched_rows])
                )
                if matched_rows
                else 0.0,
                "orientation_abs_error": float(
                    np.mean([r["orientation_abs_error"] for r in orientation_rows])
                )
                if orientation_rows
                else None,
                "orientation_detail_matches": sum(
                    int(r.get("orientation_detail_matches", 0)) for r in region_rows
                ),
                "rich_detail_matches": sum(
                    int(r.get("rich_detail_matches", 0)) for r in region_rows
                ),
                "regions_with_matches": len(matched_rows),
                "match_distinct_check_detections": global_match["n_detections"],
                "match_distinct_check_precision": global_match["precision"],
                "match_distinct_check_recall": global_match["recall"],
            },
            "all_features": all_features,
        }

    def render_detection_slices(self) -> tuple[list[dict], dict[int, list[dict]]]:
        region_dets: dict[int, list[dict]] = {}
        rows = []
        n_render = len(self.render_crops)
        for sl in self.render_slices:
            frames = list(range(sl["start"], min(sl["end"], n_render)))
            chosen = sample_indices(frames, int(THRESHOLDS["detect_frames_per_region"]))
            per_frame = self.render_detections_for_frames(chosen)
            dist = detection_distribution([dets for _i, dets in per_frame])
            rid = int(sl["region"])
            region_dets.setdefault(rid, []).extend(
                det for _i, dets in per_frame for det in dets
            )
            rows.append(
                {
                    **{k: sl[k] for k in ("region", "k", "stop", "start", "end", "frames")},
                    "sampled_frames": len(chosen),
                    "render_detection_density_per_frame": dist["density_per_frame"],
                    "render_detection_area_per_frame": dist["area_fraction_per_frame"],
                    "render_detection_orientation_hist": dist["orientation_hist"],
                    "render_detection_orientation_entropy_bits": dist["orientation_entropy_bits"],
                    "render_detection_emission_mean": dist["emission_mean"],
                    "render_support_counts": dist["support_counts"],
                }
            )
        return rows, region_dets


def surface_region_table(
    source_metrics: list[dict],
    render_metrics: list[dict],
    region_frames: dict[int, list[int]],
    render_slices: list[dict],
    world: dict,
) -> list[dict]:
    rows = []
    render_by_slice = []
    for sl in render_slices:
        rframes = [i for i in range(sl["start"], min(sl["end"], len(render_metrics)))]
        render_by_slice.append((sl, rframes))
    for sl, rframes in render_by_slice:
        rid = int(sl["region"])
        s_frames = region_frames.get(rid, [])
        s_list = [source_metrics[i] for i in s_frames if i < len(source_metrics)]
        r_list = [render_metrics[i] for i in rframes if i < len(render_metrics)]
        src_agg = aggregate_surface(s_list)
        ren_agg = aggregate_surface(r_list)
        _, sims = compare_surface_aggregates(src_agg, ren_agg)
        rows.append(
            {
                **{k: sl[k] for k in ("region", "k", "stop", "start", "end", "frames")},
                "source_frames": len(s_list),
                "render_frames": len(r_list),
                "source_detail_norm": src_agg["detail_norm"],
                "render_detail_norm": ren_agg["detail_norm"],
                "source_hf_ratio": src_agg["fft_hf_ratio"],
                "render_hf_ratio": ren_agg["fft_hf_ratio"],
                "source_luma_mean": src_agg["luma_mean"],
                "render_luma_mean": ren_agg["luma_mean"],
                "source_orientation_hist": src_agg["orientation_hist"],
                "render_orientation_hist": ren_agg["orientation_hist"],
                "source_chroma_hist": src_agg["chroma_hist"],
                "render_chroma_hist": ren_agg["chroma_hist"],
                "source_luma_hist": src_agg["luma_hist"],
                "render_luma_hist": ren_agg["luma_hist"],
                "source_metrics": src_agg,
                "render_metrics": ren_agg,
                "scores": sims,
                "region_surface_similarity": float(np.mean(list(sims.values()))) if sims else 0.0,
            }
        )
    return rows


def _clip_fraction_stats(crops: list[np.ndarray], indices: list[int] | None = None) -> dict:
    if indices is None:
        indices = list(range(len(crops)))
    bright = []
    dark = []
    for index in indices:
        if index < 0 or index >= len(crops):
            continue
        arr = crops[index]
        if arr.size == 0:
            continue
        max_channel = arr.max(axis=2)
        bright.append(float((max_channel >= 254).mean()))
        dark.append(float((max_channel <= 2).mean()))
    return {
        "frames": len(bright),
        "bright_clip_fraction": float(np.mean(bright)) if bright else 0.0,
        "dark_clip_fraction": float(np.mean(dark)) if dark else 0.0,
    }


def _plan_nodes_by_region(diag: dict) -> dict[int, dict]:
    projection = (diag.get("projection") or {}) if isinstance(diag, dict) else {}
    plan = projection.get("plan") if isinstance(projection, dict) else None
    if not isinstance(plan, dict):
        plan = diag.get("plan") if isinstance(diag, dict) else None
    out: dict[int, dict] = {}
    if not isinstance(plan, dict):
        return out
    for node in plan.get("nodes") or []:
        if not isinstance(node, dict):
            continue
        try:
            rid = int(node.get("region", -1))
        except (TypeError, ValueError):
            continue
        out.setdefault(rid, node)
    return out


def _observer_implied(detail: dict | None) -> bool:
    if not isinstance(detail, dict):
        return False
    return (
        bool(detail.get("observer_attached"))
        or str(detail.get("temporal", "")) == "observer_attached"
        or str(detail.get("attachment", "")) in OBSERVER_ATTACHMENTS
    )


def _observer_surface_leak_count(world: dict) -> int:
    count = 0
    for feature in world.get("features", []) or []:
        detail = feature.get("object") if isinstance(feature.get("object"), dict) else None
        if _observer_implied(detail) and str(detail.get("attachment", "surface")) == "surface":
            count += 1
    return count


def material_evidence(data: "WorldData", surface_object: dict) -> dict:
    """F2.4 additive material/surface crop evidence and honesty checks."""
    world = data.world
    regions_by_id = {
        int(r["id"]): r for r in world.get("regions", []) if "id" in r
    }
    surface_regions = surface_object.get("surface_regions") or []
    form = surface_object.get("form") or {}
    form_rows = form.get("rows") or []
    form_by_region = {
        int(r["region"]): r for r in form_rows if isinstance(r, dict) and "region" in r
    }
    plan_nodes = _plan_nodes_by_region(data.diag)
    global_compare = surface_object.get("surface_global_compare") or {}
    global_src = global_compare.get("source") or {}
    global_ren = global_compare.get("render") or {}
    global_scores = surface_object.get("surface_scores") or {}
    world_stats = (
        (surface_object.get("surface_score_bundle") or {}).get("world_material_stats")
        or world_material_stats(world)
    )

    materials = world.get("materials", []) or []
    face_counts: dict[str, int] = {}
    material_provenance_counts: dict[str, int] = {}
    radiance_face_count = 0
    sample_before_form_count = 0
    appearance_missing_count = 0
    for material in materials:
        appearance = (
            material.get("appearance")
            if isinstance(material.get("appearance"), dict)
            else None
        )
        if appearance is None:
            appearance_missing_count += 1
            continue
        prov = (
            appearance.get("provenance")
            if isinstance(appearance.get("provenance"), dict)
            else {}
        )
        origin = str(prov.get("origin", "unknown"))
        material_provenance_counts[origin] = material_provenance_counts.get(origin, 0) + 1
        record = (
            appearance.get("appearance")
            if isinstance(appearance.get("appearance"), dict)
            else {}
        )
        face = str(record.get("face", "unknown"))
        face_counts[face] = face_counts.get(face, 0) + 1
        if face != "reflectance":
            radiance_face_count += 1
        if bool(record.get("sample_before_form")):
            sample_before_form_count += 1
    observer_on_surface = _observer_surface_leak_count(world)
    leak_count = radiance_face_count + sample_before_form_count + observer_on_surface

    region_rows = []
    for row in surface_regions:
        rid = int(row["region"])
        s_met = row.get("source_metrics") or {}
        r_met = row.get("render_metrics") or {}
        scores = row.get("scores") or {}
        form_row = form_by_region.get(rid, {})
        plan_node = plan_nodes.get(rid)
        world_region = regions_by_id.get(rid, {})
        source_wall_form = world_region.get("wall_form", world_region.get("form"))
        plan_form = (
            plan_node.get("material_form") if isinstance(plan_node, dict) else None
        )
        plan_form_match = None
        if plan_form is not None and source_wall_form is not None:
            try:
                plan_form_match = int(plan_form) == int(source_wall_form)
            except (TypeError, ValueError):
                plan_form_match = None
        source_frames = data.region_frames.get(rid, [])
        if source_frames:
            source_frame = int(source_frames[len(source_frames) // 2])
        else:
            source_frame = next(
                (i for i, r in enumerate(data.chronology) if int(r) != 0xFFFF), 0
            )
        source_frame = min(max(source_frame, 0), max(len(data.source_crops) - 1, 0))
        start = int(row.get("start", 0))
        end = int(row.get("end", start + 1))
        render_frame = int((start + max(end, start + 1) - 1) // 2)
        render_frame = min(max(render_frame, 0), max(len(data.render_crops) - 1, 0))
        shared_floor = 1e-5
        sharpness_src = float(s_met.get("sharpness", 0.0))
        sharpness_ren = float(r_met.get("sharpness", 0.0))
        hf_src = float(s_met.get("fft_hf_ratio", 0.0))
        hf_ren = float(r_met.get("fft_hf_ratio", 0.0))
        region_rows.append(
            {
                "region": rid,
                "source_frames": int(row.get("source_frames", 0)),
                "render_frames": int(row.get("render_frames", 0)),
                "source_frame": source_frame,
                "render_frame": render_frame,
                "slice": [start, end],
                "source_wall_form": source_wall_form,
                "measured_wall_class": form_row.get("measured_wall_class"),
                "material_form_agreement": form_row.get("agree"),
                "plan_material_form": plan_form,
                "plan_form_match": plan_form_match,
                "detail_similarity": float(scores.get("detail", 0.0)),
                "sharpness_similarity": ratio_sim(sharpness_src, sharpness_ren, floor=shared_floor),
                "orientation_bc": float(scores.get("orientation_bc", 0.0)),
                "source_detail_norm": float(s_met.get("detail_norm", 0.0)),
                "render_detail_norm": float(r_met.get("detail_norm", 0.0)),
                "source_sharpness": sharpness_src,
                "render_sharpness": sharpness_ren,
                "source_hf_ratio": hf_src,
                "render_hf_ratio": hf_ren,
                "hf_ratio": hf_ren / max(hf_src, 1e-6),
                "source_clip": float(s_met.get("clip", 0.0)),
                "render_clip": float(r_met.get("clip", 0.0)),
            }
        )

    plan_form_rows = [
        node
        for node in plan_nodes.values()
        if node.get("material_form") is not None
        and int(node.get("region", -1)) in regions_by_id
    ]
    plan_form_matches = 0
    for node in plan_form_rows:
        rid = int(node.get("region", -1))
        source_form = regions_by_id[rid].get(
            "wall_form", regions_by_id[rid].get("form")
        )
        try:
            if source_form is not None and int(node.get("material_form")) == int(source_form):
                plan_form_matches += 1
        except (TypeError, ValueError):
            pass
    plan_form_fraction = plan_form_matches / max(len(plan_form_rows), 1) if plan_form_rows else 0.0

    global_hf_ratio = float(global_ren.get("fft_hf_ratio", 0.0)) / max(
        float(global_src.get("fft_hf_ratio", 0.0)), 1e-6
    )
    global_detail_sim = float(global_scores.get("detail", 0.0))
    global_sharpness_sim = ratio_sim(
        float(global_src.get("sharpness", 0.0)),
        float(global_ren.get("sharpness", 0.0)),
        floor=1e-5,
    )
    global_orientation_bc = float(
        global_compare.get("orientation_bc", global_scores.get("orientation_bc", 0.0))
    )
    region_agreement_rows = [
        r for r in region_rows if r["material_form_agreement"] is not None
    ]
    region_material_agreement = (
        sum(1 for r in region_agreement_rows if r["material_form_agreement"])
        / max(len(region_agreement_rows), 1)
        if region_agreement_rows
        else float(form.get("agreement", 0.0))
    )

    source_clip_stats = _clip_fraction_stats(data.source_crops)
    render_clip_stats = _clip_fraction_stats(data.render_crops)
    clip_bound = float(EVIDENCE_BOUNDS["max_render_clip_fraction"])
    # Clipping is judged as excess over the source's own clip fraction: a
    # source clip with dark HUD/menu bands may legitimately contain near-black
    # pixels, so an absolute render fraction alone misstates the leak.
    clip_ok = (
        render_clip_stats["bright_clip_fraction"]
        <= source_clip_stats["bright_clip_fraction"] + clip_bound
        and render_clip_stats["dark_clip_fraction"]
        <= source_clip_stats["dark_clip_fraction"] + clip_bound
    )
    hf_ratio_bound = float(EVIDENCE_BOUNDS["max_global_hf_ratio"])
    aliasing_ok = global_hf_ratio <= hf_ratio_bound
    leak_ok = leak_count <= int(EVIDENCE_BOUNDS["max_observed_radiance_leak"])
    return {
        "schema": EVIDENCE_SCHEMA,
        "global": {
            "detail_similarity": global_detail_sim,
            "sharpness_similarity": global_sharpness_sim,
            "orientation_bc": global_orientation_bc,
            "material_form_agreement": float(form.get("agreement", region_material_agreement)),
            "region_material_form_agreement": region_material_agreement,
            "material_form_regions": int(form.get("regions_with_source", 0)),
            "plan_material_form_matches": plan_form_matches,
            "plan_material_form_total": len(plan_form_rows),
            "plan_material_form_match_fraction": plan_form_fraction,
            "source_detail_norm": float(global_src.get("detail_norm", 0.0)),
            "render_detail_norm": float(global_ren.get("detail_norm", 0.0)),
            "source_sharpness": float(global_src.get("sharpness", 0.0)),
            "render_sharpness": float(global_ren.get("sharpness", 0.0)),
            "source_hf_ratio": float(global_src.get("fft_hf_ratio", 0.0)),
            "render_hf_ratio": float(global_ren.get("fft_hf_ratio", 0.0)),
            "hf_ratio": global_hf_ratio,
            "source_clip": float(global_src.get("clip", 0.0)),
            "render_clip": float(global_ren.get("clip", 0.0)),
        },
        "material_stats": world_stats,
        "regions": region_rows,
        "aliasing": {
            "hf_ratio": global_hf_ratio,
            "hf_excess_ratio": max(0.0, global_hf_ratio - 1.0),
            "max_region_hf_ratio": max(
                (float(r["hf_ratio"]) for r in region_rows), default=0.0
            ),
            "max_global_hf_ratio": hf_ratio_bound,
            "ok": bool(aliasing_ok),
            "label": "global render FFT high-frequency power <= bound x source (aliasing excess)",
        },
        "clipping": {
            "source": source_clip_stats,
            "render": render_clip_stats,
            "max_render_clip_fraction": clip_bound,
            "ok": bool(clip_ok),
        },
        "observed_radiance_leak": {
            "material_face_counts": face_counts,
            "material_provenance_counts": material_provenance_counts,
            "radiance_face_count": radiance_face_count,
            "sample_before_form_count": sample_before_form_count,
            "observer_on_surface_count": observer_on_surface,
            "appearance_missing_count": appearance_missing_count,
            "leak_count": leak_count,
            "max_allowed": int(EVIDENCE_BOUNDS["max_observed_radiance_leak"]),
            "ok": bool(leak_ok),
        },
        "ok": bool(aliasing_ok and clip_ok and leak_ok),
    }


def _feature_markers(features: list[dict], limit: int = 24) -> list[dict]:
    markers = []
    for feature in features:
        try:
            x, y = feature_anchor_crop(feature)
        except (KeyError, TypeError, ValueError):
            continue
        half = feature.get("half_extent") or [0.05, 0.05]
        detail = feature.get("object") if isinstance(feature.get("object"), dict) else {}
        markers.append(
            {
                "center": [float(x), float(y)],
                "half_extent": [float(half[0]), float(half[1])],
                "support": int(feature.get("support", 1)),
                "attachment": str(detail.get("attachment", "surface")),
                "observer_attached": bool(detail.get("observer_attached", False)),
            }
        )
        if len(markers) >= limit:
            break
    return markers


def _detection_markers(detections: list[dict], limit: int = 24) -> list[dict]:
    markers = []
    for det in detections:
        half = det.get("half_extent") or [0.05, 0.05]
        markers.append(
            {
                "center": [float(det.get("cx", 0.5)), float(det.get("cy", 0.5))],
                "half_extent": [float(half[0]), float(half[1])],
                "support": int(det.get("support", 1)),
                "emission": float(det.get("emission", 0.0)),
            }
        )
        if len(markers) >= limit:
            break
    return markers


def object_crop_cases(
    data: "WorldData", surface_object: dict, max_regions: int = 5
) -> list[dict]:
    """Deterministic matched-region/anchor crop cases for the object sheet."""
    features_by_region: dict[int, list[dict]] = {}
    for index, feature in enumerate(data.world.get("features", []) or []):
        try:
            rid = int(feature.get("region", -1))
        except (TypeError, ValueError):
            continue
        copy = dict(feature)
        copy["_index"] = index
        features_by_region.setdefault(rid, []).append(copy)
    cases = []
    for sl in data.render_slices:
        if len(cases) >= max_regions:
            break
        rid = int(sl["region"])
        source_frames = data.region_frames.get(rid, [])
        if not source_frames or not data.source_crops or not data.render_crops:
            continue
        source_frame = int(source_frames[len(source_frames) // 2])
        source_frame = min(max(source_frame, 0), len(data.source_crops) - 1)
        start = int(sl["start"])
        end = int(sl["end"])
        render_frame = int((start + max(end, start + 1) - 1) // 2)
        render_frame = min(max(render_frame, 0), len(data.render_crops) - 1)
        source_dets = detect_objects(data.source_crops[source_frame])
        render_dets = detect_objects(data.render_crops[render_frame])
        features = features_by_region.get(rid, [])
        match = match_features(
            features, source_dets, float(THRESHOLDS["anchor_distance_max"])
        )
        selected = None
        match_info = None
        if match["matches"]:
            best = min(
                match["matches"],
                key=lambda m: (float(m["distance"]), int(m["feature_index"])),
            )
            fi = int(best["feature"])
            if 0 <= fi < len(features):
                selected = features[fi]
                match_info = best
        if selected is None and features:
            _, selected = max(
                enumerate(features),
                key=lambda pair: (
                    float(pair[1].get("weight", 0.0)),
                    float(pair[1].get("confidence", 0.0)),
                    -pair[0],
                ),
            )
        anchor = [0.5, 0.5]
        if selected is not None:
            try:
                ax, ay = feature_anchor_crop(selected)
                anchor = [
                    float(min(1.0, max(0.0, ax))),
                    float(min(1.0, max(0.0, ay))),
                ]
            except (KeyError, TypeError, ValueError):
                pass
        detail = (
            selected.get("object")
            if selected is not None and isinstance(selected.get("object"), dict)
            else {}
        )
        cases.append(
            {
                "region": rid,
                "source_frame": source_frame,
                "render_frame": render_frame,
                "slice": [start, end],
                "anchor": anchor,
                "feature_index": int(selected.get("_index", -1))
                if selected is not None
                else None,
                "anchor_2d": selected.get("anchor") if selected is not None else None,
                "half_extent": selected.get("half_extent") if selected is not None else None,
                "support": int(selected.get("support", 1)) if selected is not None else None,
                "attachment": str(detail.get("attachment", "surface")) if detail else None,
                "temporal": str(detail.get("temporal", "static")) if detail else None,
                "observer_attached": bool(detail.get("observer_attached", False))
                if detail
                else False,
                "emission": float(selected.get("emission", 0.0))
                if selected is not None
                else None,
                "matched": bool(match_info is not None),
                "match_distance": float(match_info["distance"]) if match_info else None,
                "region_features": len(features),
                "source_detections": len(source_dets),
                "render_detections": len(render_dets),
                "region_matches": int(match["n_matches"]),
                "region_precision": float(match["precision"]),
                "region_recall": float(match["recall"]),
                "feature_markers": _feature_markers(features),
                "detection_markers": _detection_markers(render_dets),
            }
        )
    return cases


def object_evidence(data: "WorldData", surface_object: dict) -> dict:
    """F3.4 additive object detail/placement/attachment/observer evidence."""
    objects = surface_object.get("objects") or {}
    fidelity = objects.get("object_detail_fidelity") or {}
    provenance = objects.get("provenance") or {}
    closure = objects.get("closure") or {}
    observer = objects.get("observer_mask") or {}
    det_global = objects.get("detection_global") or {}
    det_regions = objects.get("detection_regions") or []
    render_regions = objects.get("render_detection_regions") or []
    det_by_region = {
        int(r["region"]): r for r in det_regions if isinstance(r, dict) and "region" in r
    }
    render_by_region = {
        int(r["region"]): r
        for r in render_regions
        if isinstance(r, dict) and "region" in r
    }
    matched_render_ids = sorted(set(det_by_region) & set(render_by_region))
    placement_rows = []
    for row in det_regions:
        if not isinstance(row, dict) or "region" not in row:
            continue
        rid = int(row["region"])
        rr = render_by_region.get(rid)
        placement_rows.append(
            {
                "region": rid,
                "source_frames_total": row.get("source_frames_total"),
                "sampled_frames": row.get("sampled_frames"),
                "world_features": row.get("world_features"),
                "detections_clustered": row.get("detections_clustered"),
                "raw_detections": row.get("raw_detections"),
                "matches": row.get("matches"),
                "precision": row.get("precision"),
                "recall": row.get("recall"),
                "anchor_mae": row.get("anchor_mae"),
                "extent_log_error": row.get("extent_log_error"),
                "support_agreement": row.get("support_agreement"),
                "emission_abs_error": row.get("emission_abs_error"),
                "orientation_abs_error": row.get("orientation_abs_error"),
                "orientation_detail_matches": row.get("orientation_detail_matches"),
                "rich_detail_matches": row.get("rich_detail_matches"),
                "render_slice_present": rr is not None,
                "render_density_similarity": rr.get("density_similarity") if rr else None,
                "render_area_similarity": rr.get("area_similarity") if rr else None,
                "render_orientation_bc": rr.get("orientation_bc") if rr else None,
            }
        )
    observer_surface_leak = _observer_surface_leak_count(data.world)
    cases = object_crop_cases(data, surface_object)
    return {
        "schema": EVIDENCE_SCHEMA,
        "detail_fidelity": {
            "object_fidelity_score": fidelity.get("object_fidelity_score"),
            "object_fidelity_gap": fidelity.get("object_fidelity_gap"),
            "base_contract_score": fidelity.get("base_contract_score"),
            "measured_detail_score": fidelity.get("measured_detail_score"),
            "field_counts": fidelity.get("field_counts"),
            "field_coverage": fidelity.get("field_coverage"),
            "base_field_counts": fidelity.get("base_field_counts"),
            "base_field_coverage": fidelity.get("base_field_coverage"),
            "invalid_object_detail": fidelity.get("invalid_object_detail"),
            "detail_valid_count": fidelity.get("detail_valid_count"),
            "observer_flag_mismatch": fidelity.get("observer_flag_mismatch"),
            "attachment_counts": fidelity.get("attachment_counts"),
            "temporal_counts": fidelity.get("temporal_counts"),
            "world_surface_count": fidelity.get("world_surface_count"),
            "observer_attached_count": fidelity.get("observer_attached_count"),
        },
        "placement": {
            "features": det_global.get("features"),
            "detections": det_global.get("detections"),
            "matches": det_global.get("matches"),
            "precision": det_global.get("precision"),
            "recall": det_global.get("recall"),
            "anchor_mae": det_global.get("anchor_mae"),
            "extent_log_error": det_global.get("extent_log_error"),
            "support_agreement": det_global.get("support_agreement"),
            "emission_abs_error": det_global.get("emission_abs_error"),
            "orientation_abs_error": det_global.get("orientation_abs_error"),
            "orientation_detail_matches": det_global.get("orientation_detail_matches"),
            "rich_detail_matches": det_global.get("rich_detail_matches"),
            "regions_with_matches": det_global.get("regions_with_matches"),
            "source_region_count": len(det_regions),
            "render_slice_count": len(render_regions),
            "matched_render_slices": len(matched_render_ids),
            "matched_render_slice_regions": matched_render_ids,
            "render_density_similarity": objects.get("render_density_similarity"),
            "regions": placement_rows,
        },
        "attachment": {
            "attachment_counts": fidelity.get("attachment_counts"),
            "temporal_counts": fidelity.get("temporal_counts"),
            "world_surface_count": fidelity.get("world_surface_count"),
            "observer_attached_count": fidelity.get("observer_attached_count"),
            "attachment_kinds": provenance.get("v2_attachment_kinds"),
            "observer_layer_separation": provenance.get("observer_layer_separation"),
            "observer_attached_process_count": closure.get(
                "observer_attached_process_count"
            ),
            "free_process_count": closure.get("free_process_count"),
            "non_surface_process_count": closure.get("non_surface_process_count"),
            "surface_world_features": closure.get("surface_world_features"),
            "total_world_features": closure.get("total_world_features"),
        },
        "observer_separation": {
            "invalid_observed_provenance": provenance.get(
                "invalid_observed_provenance"
            ),
            "observer_flag_mismatch": fidelity.get("observer_flag_mismatch"),
            "observer_layer_separation": provenance.get("observer_layer_separation"),
            "observer_attached_count": fidelity.get("observer_attached_count"),
            "observer_surface_leak": observer_surface_leak,
            "observer_mask_present": observer.get("present"),
            "observer_mask_honest": observer.get("honest"),
            "mask_file_coverage": observer.get("mask_file_coverage"),
            "crop_observer_fraction": observer.get("crop_observer_fraction"),
            "bottom_band_world_leak": observer.get("bottom_band_world_leak"),
        },
        "crop_cases": cases,
        "sheet_cases": len(cases),
    }


def combine_scores(
    level_metrics_dict: dict,
    surface_scores: dict,
    form_agreement: float,
    object_scores: dict,
) -> dict:
    """Explicit score formulas (frozen in WEIGHTS/THRESHOLDS).

    level = w_graph*closure_jaccard
          + w_chrono*clip(1 - fit_nll/order0_nll, 0, 1)
          + w_sky*(1 - |closure_sky_mass - source_sky_mass_weighted|)
          + w_ap*(0.40*exp(-aperture_mae/0.08)
                + 0.35*exp(-portal_width_mae/0.20)
                + 0.25*exp(-openness_dropped_mae/0.25))
          + w_extent*(0.55*exp(-extent_w1/0.15)
                    + 0.25*exp(-aspect_w1/0.15)
                    + 0.20*exp(-|ln(height_cv_ratio)|/0.7))
          + w_cyclic*(1 - cyclic_portal_kind_fraction)
    surface = weighted sum of detail log-ratio sim, hf log-ratio sim,
              orientation 12-bin BC, 1-chroma 8x8 L1, 1-luma 16-bin L1,
              1-|coherence diff|, 1-|continuity diff|/2, wall-form agreement.
    objects = weighted sum of provenance honesty, closure recall,
              detection precision, detection recall, render density sim
              (0.55 density + 0.20 area + 0.25 orientation BC).
    overall = w_level*level + w_surface*surface + w_objects*objects.
    """
    level = level_score_components(level_metrics_dict)
    surface_components = dict(surface_scores)
    surface_components["form_agreement"] = clamp01(form_agreement)
    sw = WEIGHTS["surface"]
    surface_score = sum(sw[k] * clamp01(surface_components[k]) for k in sw)
    o_weights = WEIGHTS["objects"]
    object_score = sum(o_weights[k] * clamp01(object_scores[k]) for k in o_weights)
    overall = (
        WEIGHTS["overall"]["level"] * level["score"]
        + WEIGHTS["overall"]["surface"] * surface_score
        + WEIGHTS["overall"]["objects"] * object_score
    )
    return {
        "level": level,
        "surface": {"components": surface_components, "score": surface_score, "weights": dict(sw)},
        "objects": {"components": object_scores, "score": object_score, "weights": dict(o_weights)},
        "overall": overall,
        "gap_to_ideal": 1.0 - overall,
        "baseline_gap": 1.0 - overall,
    }


def score_world_surface_and_objects(
    data: WorldData,
    source_metrics: list[dict],
    source_region_frames: dict[int, list[int]],
    world: dict,
    chronology: list[int],
    detection_mode: str = "original",
    static_source_frame: int | None = None,
    source_data: WorldData | None = None,
) -> dict:
    """Shared scorer for baseline and negative controls.

    `source_metrics`, `source_region_frames` and `world` describe the source
    side; source detections come from `source_data` (defaults to the target's
    own source frames).  Render metrics/slices/detections always come from
    `data` (the target clip).
    """
    src_data = source_data or data
    if static_source_frame is not None:
        first_metric = src_data.source_metrics[static_source_frame]
        source_metrics_use = [first_metric for _ in range(len(source_metrics))]
    else:
        source_metrics_use = source_metrics
    global_src = aggregate_surface(
        [source_metrics_use[i] for i in range(len(source_metrics_use))]
    )
    global_ren = aggregate_surface(data.render_metrics)
    surface_global, surface_global_scores = compare_surface_aggregates(global_src, global_ren)
    region_surface = surface_region_table(
        source_metrics_use,
        data.render_metrics,
        source_region_frames,
        data.render_slices,
        world,
    )
    form = wall_form_agreement(world, source_region_frames, source_metrics_use)

    source_det_model = src_data.source_region_detection_model(
        source_region_frames,
        source_world=world,
        mode=detection_mode,
        source_data=src_data,
        static_frame=static_source_frame,
    )
    detection_rows = source_det_model["regions"]
    detection_global = source_det_model["global"]
    render_rows, render_region_dets = data.render_detection_slices()

    # Per-visited-region render detection similarity vs source region.
    det_rows_by_region = {int(r["region"]): r for r in detection_rows}
    render_compare_rows = []
    density_sims = []
    area_sims = []
    ori_bcs = []
    for rr in render_rows:
        rid = int(rr["region"])
        src_row = det_rows_by_region.get(rid)
        if src_row is None:
            density_sims.append(0.0)
            area_sims.append(0.0)
            ori_bcs.append(0.0)
            render_compare_rows.append(
                {
                    **{k: rr[k] for k in ("region", "k", "stop", "start", "end", "frames")},
                    "source_region_present": False,
                    "density_similarity": 0.0,
                    "area_similarity": 0.0,
                    "orientation_bc": 0.0,
                }
            )
            continue
        ds = ratio_sim(
            src_row["detection_density_per_frame"], rr["render_detection_density_per_frame"], floor=0.05
        )
        asim = ratio_sim(
            src_row["detection_area_per_frame"], rr["render_detection_area_per_frame"], floor=0.005
        )
        obc = hist_bc(
            src_row["detection_orientation_hist"], rr["render_detection_orientation_hist"]
        )
        density_sims.append(ds)
        area_sims.append(asim)
        ori_bcs.append(obc)
        render_compare_rows.append(
            {
                **{k: rr[k] for k in ("region", "k", "stop", "start", "end", "frames")},
                "source_region_present": True,
                "source_detection_density": src_row["detection_density_per_frame"],
                "render_detection_density": rr["render_detection_density_per_frame"],
                "source_detection_area": src_row["detection_area_per_frame"],
                "render_detection_area": rr["render_detection_area_per_frame"],
                "density_similarity": ds,
                "area_similarity": asim,
                "orientation_bc": obc,
                "source_detection_orientation_hist": src_row["detection_orientation_hist"],
                "source_detection_emission_mean": src_row["detection_emission_mean"],
                "render_detection_emission_mean": rr["render_detection_emission_mean"],
                "source_support_counts": src_row["detection_support_counts"],
                "render_detection_orientation_hist": rr["render_detection_orientation_hist"],
                "render_detection_orientation_entropy_bits": rr[
                    "render_detection_orientation_entropy_bits"
                ],
                "render_support_counts": rr["render_support_counts"],
            }
        )
    render_density_sim = (
        0.55 * float(np.mean(density_sims))
        + 0.20 * float(np.mean(area_sims))
        + 0.25 * float(np.mean(ori_bcs))
        if density_sims
        else 0.0
    )

    closure = closure_feature_metrics(world, data.diag)
    provenance = provenance_stats(world)
    observer = observer_mask_stats(data.bundle)
    feature_emissions = [float(f.get("emission", 0.0)) for f in world.get("features", [])]
    feature_emission_stats = {
        "features": len(feature_emissions),
        "mean": float(np.mean(feature_emissions)) if feature_emissions else 0.0,
        "max": max(feature_emissions) if feature_emissions else 0.0,
        "nonzero": sum(1 for e in feature_emissions if e > 0.0),
        "emissive_gt_0_1": sum(1 for e in feature_emissions if e > 0.1),
        "emissive_gt_0_01": sum(1 for e in feature_emissions if e > 0.01),
    }
    object_scores = {
        "provenance_honesty": clamp01(provenance["honesty_fraction"]),
        "closure_recall": clamp01(closure["closure_recall_component"]),
        "detection_precision": clamp01(detection_global["precision"]),
        "detection_recall": clamp01(detection_global["recall"]),
        "render_density_similarity": clamp01(render_density_sim),
    }
    world_stats = world_material_stats(world)

    return {
        "surface_global_compare": surface_global,
        "surface_scores": surface_global_scores,
        "surface_regions": region_surface,
        "form": form,
        "surface_score_bundle": {
            "global": surface_global,
            "scores": surface_global_scores,
            "form_agreement": form["agreement"],
            "form_rows": form["rows"],
            "region_table": region_surface,
            "world_material_stats": world_stats,
        },
        "objects": {
            "detection_global": detection_global,
            "detection_regions": detection_rows,
            "render_detection_global": render_rows,
            "render_detection_regions": render_compare_rows,
            "render_density_similarity": render_density_sim,
            "closure": closure,
            "provenance": provenance,
            "object_detail_fidelity": provenance["object_detail_fidelity"],
            "feature_emission_stats": feature_emission_stats,
            "observer_mask": observer,
            "scores": object_scores,
        },
    }


def evaluate_world(data: WorldData, no_sheets: bool = False) -> dict:
    t0 = time.perf_counter()
    data.load_frames()
    data.compute_metrics()
    load_secs = time.perf_counter() - t0

    t1 = time.perf_counter()
    level = level_metrics(
        data.world, data.diag, data.trace, data.chronology
    )
    surface_object = score_world_surface_and_objects(
        data,
        data.source_metrics,
        data.region_frames,
        data.world,
        data.chronology,
        detection_mode="original",
    )
    metric_secs = time.perf_counter() - t1

    combined = combine_scores(
        level,
        surface_object["surface_scores"],
        surface_object["form"]["agreement"],
        surface_object["objects"]["scores"],
    )
    material_bundle = surface_object["surface_score_bundle"]
    material_bundle["material_evidence"] = material_evidence(data, surface_object)
    surface_object["objects"]["object_evidence"] = object_evidence(data, surface_object)

    # Region table (level chambers + surface slice + object matching).
    closure_ch = closure_chambers_sorted(data.diag)
    closure_by_region = {int(c["region"]): c for c in closure_ch}
    surface_by_region = {int(r["region"]): r for r in surface_object["surface_regions"]}
    det_by_region = {int(r["region"]): r for r in surface_object["objects"]["detection_regions"]}
    render_det_by_region = {
        int(r["region"]): r for r in surface_object["objects"]["render_detection_regions"]
    }
    feature_counts: dict[int, int] = {}
    for f in data.world.get("features", []):
        rid = int(f.get("region", -1))
        feature_counts[rid] = feature_counts.get(rid, 0) + 1
    regions_table = []
    for region in data.world.get("regions", []):
        rid = int(region["id"])
        ch = closure_by_region.get(rid)
        sr = surface_by_region.get(rid)
        dr = det_by_region.get(rid)
        rr = render_det_by_region.get(rid)
        regions_table.append(
            {
                "region": rid,
                "weight": region.get("weight"),
                "support_count": region.get("support_count"),
                "confidence": region.get("confidence"),
                "world_extent": region.get("extent"),
                "world_aspect": region.get("aspect"),
                "world_openness": region.get("openness"),
                "world_ceiling_openness": region.get("ceiling_openness"),
                "world_aperture": region.get("aperture"),
                "world_portal_width": region.get("portal_width"),
                "world_wall_form": region.get("wall_form", region.get("form")),
                "world_features": feature_counts.get(rid, 0),
                "closure_present": ch is not None,
                "closure_k": ch.get("k") if ch else None,
                "closure_width": ch.get("width") if ch else None,
                "closure_length": ch.get("length") if ch else None,
                "closure_height": ch.get("height") if ch else None,
                "closure_openness": ch.get("openness") if ch else None,
                "closure_portal_kind": ch.get("portal_kind") if ch else None,
                "closure_feature_count": ch.get("feature_count") if ch else None,
                "closure_observed_luminaire": ch.get("observed_luminaire") if ch else None,
                "source_frames": sr.get("source_frames") if sr else None,
                "render_slice": [
                    sr["start"],
                    sr["end"],
                ]
                if sr
                else None,
                "surface_similarity": sr.get("region_surface_similarity") if sr else None,
                "source_detection_density": dr.get("detection_density_per_frame") if dr else None,
                "render_detection_density": rr.get(
                    "render_detection_density_per_frame"
                )
                if rr
                else None,
                "detection_density_similarity": rr.get("density_similarity") if rr else None,
                "form_agreement": next(
                    (
                        row["agree"]
                        for row in surface_object["form"]["rows"]
                        if int(row["region"]) == rid
                    ),
                    None,
                ),
            }
        )

    result = {
        "label": data.label,
        "bundle": str(data.bundle),
        "bundle_sha256": data.inputs["bundle_sha256"],
        "clip": str(data.clip),
        "clip_sha256": data.inputs["clip_sha256"],
        "world_digest": data.section_digest,
        "report_world_digest": data.report_world_digest,
        "world_schema": data.world.get("schema"),
        "source_digest": data.source_digest,
        "coverage": {
            "frame_count": data.world.get("frame_count"),
            "valid_frames": data.world.get("valid_frames"),
            "unknown_frames": data.world.get("unknown_frames"),
            "unknown_fraction": data.world.get("unknown_fraction"),
            "valid_fraction": (data.world.get("valid_frames", 0) or 0)
            / max(data.world.get("frame_count", 1) or 1, 1),
            "source_frames_loaded": len(data.source_crops),
            "render_frames_loaded": len(data.render_crops),
            "source_chronology_stride": max(
                1, len(data.source_crops) // max(len(data.chronology), 1)
            ),
            "coverage_ok": (data.world.get("valid_frames", 0) or 0)
            / max(data.world.get("frame_count", 1) or 1, 1)
            > THRESHOLDS["coverage_min"],
        },
        "inputs": {
            "build_dir": str(data.inputs["build_dir"]) if data.inputs["build_dir"] else None,
            "cache_reused": data.inputs["cache"]["reused"],
            "cache_reasons": data.inputs["cache"]["reasons"],
            "observed_report": str(data.inputs["report_path"]),
            "diagnostics": str(data.inputs["diagnostics_path"]),
            "play_trace": str(data.inputs["trace_path"]),
            "play_manifest": str(data.inputs["play_manifest_path"])
            if data.inputs["play_manifest_path"]
            else None,
            "build_manifest": str(data.inputs["build_dir"] / "build_manifest.json")
            if data.inputs["build_dir"]
            else None,
        },
        "level": level,
        "level_score": combined["level"],
        "surface": surface_object["surface_score_bundle"],
        "surface_score": combined["surface"],
        "objects": surface_object["objects"],
        "object_score": combined["objects"],
        "score": combined,
        "regions": regions_table,
        "timing_internal": {"load_and_metrics_s": load_secs, "scoring_s": metric_secs},
    }
    data._baseline_metrics = data.source_metrics
    return result


# ------------------------------------------------------------------ controls

def evaluate_controls(
    world_data: dict[str, WorldData],
    baseline_results: dict[str, dict],
) -> dict:
    # Baseline overview values needed for swap controls.
    q2 = world_data["q2_rtx"]
    wolf = world_data["wolf3d"]
    results: dict = {"video_swap": {}, "frame_shuffle": {}, "tile_shuffle": {}, "static_source": {}, "generic_closure": {}}

    def full_control_score(
        target: WorldData,
        source_world: dict,
        source_chronology: list[int],
        source_metrics: list[dict],
        source_region_frames: dict[int, list[int]],
        detection_mode: str = "original",
        static_frame: int | None = None,
        source_data: WorldData | None = None,
    ) -> dict:
        level = level_metrics(
            source_world, target.diag, target.trace, source_chronology
        )
        # For controls surface/object scoring uses shared functions; source
        # metrics/region frames/detection source come from the control view.
        so = score_world_surface_and_objects(
            target,
            source_metrics,
            source_region_frames,
            source_world,
            source_chronology,
            detection_mode=detection_mode,
            static_source_frame=static_frame,
            source_data=source_data,
        )
        combined = combine_scores(
            level,
            so["surface_scores"],
            so["form"]["agreement"],
            so["objects"]["scores"],
        )
        return {
            "level_score": combined["level"],
            "surface_score": combined["surface"],
            "object_score": combined["objects"],
            "overall": combined["overall"],
            "gap_to_ideal": combined["gap_to_ideal"],
            "level_components": combined["level"]["components"],
            "surface_components": combined["surface"]["components"],
            "object_components": combined["objects"]["components"],
            "surface_global": {
                "source": so["surface_global_compare"]["source"],
                "render": so["surface_global_compare"]["render"],
                "ratios": so["surface_global_compare"]["ratios"],
                "orientation_bc": so["surface_global_compare"]["orientation_bc"],
                "chroma_l1": so["surface_global_compare"]["chroma_l1"],
                "luma_l1": so["surface_global_compare"]["luma_l1"],
                "fft_band_l1": so["surface_global_compare"]["fft_band_l1"],
            },
            "detection_precision": so["objects"]["detection_global"]["precision"],
            "detection_recall": so["objects"]["detection_global"]["recall"],
            "closure_recall": so["objects"]["closure"]["closure_recall_component"],
            "render_density_similarity": so["objects"]["render_density_similarity"],
            "form_agreement": so["form"]["agreement"],
            "chronology": level["chronology"],
        }

    # (a) video/seed swap: Q2 target render/closure scored against Wolf source
    # world+frames, and Wolf target render/closure scored against Q2 source.
    for name, target, source in (
        ("q2_render_vs_wolf_source", q2, wolf),
        ("wolf_render_vs_q2_source", wolf, q2),
    ):
        src_region_frames = build_region_frame_lists(
            source.chronology, len(source.source_metrics)
        )
        res = full_control_score(
            target,
            source.world,
            source.chronology,
            source.source_metrics,
            src_region_frames,
            source_data=source,
        )
        res.update(
            {
                "target_world": target.label,
                "source_world": source.label,
                "control_kind": "video_seed_swap",
            }
        )
        results["video_swap"][name] = res

    # (b) frame shuffle: deterministic permutation of source chronology/frame
    # pairing (frames stay in temporal order; region labels are permuted).
    for label, data in (("q2_rtx", q2), ("wolf3d", wolf)):
        n = len(data.chronology)
        perm = np.random.default_rng(RNG_SEED).permutation(n)
        shuffled_chron = [data.chronology[int(p)] for p in perm]
        shuffled_region_frames = build_region_frame_lists(
            shuffled_chron, len(data.source_metrics)
        )
        res = full_control_score(
            data,
            data.world,
            shuffled_chron,
            data.source_metrics,
            shuffled_region_frames,
            detection_mode="original",
        )
        res.update(
            {
                "control_kind": "frame_shuffle",
                "permutation_seed": RNG_SEED,
                "detail": "source chronology/frame pairing permuted deterministically; region slices and transitions scrambled",
            }
        )
        results["frame_shuffle"][label] = res

    # (c) 20-px tile shuffle of source frames: local continuity/detail broken.
    for label, data in (("q2_rtx", q2), ("wolf3d", wolf)):
        t0 = time.perf_counter()
        shuffled_metrics = [
            surface_metrics(tile_shuffle_crop(frame)) for frame in data.source_crops
        ]
        src_region_frames = build_region_frame_lists(
            data.chronology, len(data.source_metrics)
        )
        res = full_control_score(
            data,
            data.world,
            data.chronology,
            shuffled_metrics,
            src_region_frames,
            detection_mode="tile",
        )
        res.update(
            {
                "control_kind": "tile_shuffle",
                "tile_px": TILE_PX,
                "tile_seed": TILE_SEED,
                "detail": "20x20-px deterministic tile shuffle of source frames before metrics/detections",
            }
        )
        results["tile_shuffle"][label] = res

    # (d) static source clip control: first valid frame repeated / single region.
    for label, data in (("q2_rtx", q2), ("wolf3d", wolf)):
        first_slot = next(
            (i for i, r in enumerate(data.chronology) if r != 0xFFFF), 0
        )
        first_region = int(data.chronology[first_slot])
        stride = max(1, len(data.source_crops) // max(len(data.chronology), 1))
        first_frame = min(first_slot * stride, len(data.source_crops) - 1)
        static_chron = [first_region] * len(data.chronology)
        # Single-region source view: filter world to the first region/feature set.
        src_world = dict(data.world)
        region0 = next(
            (r for r in data.world.get("regions", []) if int(r["id"]) == first_region),
            data.world.get("regions", [{}])[0],
        )
        src_world["regions"] = [region0]
        src_world["features"] = [
            f for f in data.world.get("features", []) if int(f.get("region", -1)) == first_region
        ]
        src_world["contacts"] = []
        src_world["chronology"] = static_chron
        static_metrics = [data.source_metrics[first_frame]] * len(data.source_metrics)
        static_region_frames = {first_region: list(range(len(data.source_metrics)))}
        # Detection model uses static frame repeated (single frame sample).
        res = full_control_score(
            data,
            src_world,
            static_chron,
            static_metrics,
            static_region_frames,
            detection_mode="original",
            static_frame=first_frame,
            source_data=data,
        )
        res.update(
            {
                "control_kind": "static_source_single_region",
                "first_region": first_region,
                "first_frame_index": first_frame,
                "detail": "first valid source frame repeated for all frames; source world filtered to first region; one region slice",
            }
        )
        results["static_source"][label] = res

    # (e) generic closure baseline: synthetic 8 identical chambers linear
    # chain, portal_kind=k%3, no sky, features 2/2/2, scored with the same
    # level metrics/functions against each source world/chronology.
    synth = make_synthetic_closure(8)
    for label, data in (("q2_rtx", q2), ("wolf3d", wolf)):
        level = level_metrics(
            data.world,
            synth["diagnostics"],
            synth["trace"],
            data.chronology,
        )
        scored = level_score_components(level)
        structural = {
            "sky_degenerate": level["sky"]["closure_sky_mass_fraction"] == 0.0
            and level["sky"]["source_sky_mass_fraction_weighted"] > 0.0,
            "identical_extents": level["extent"]["closure_height_cv"] == 0.0
            and level["extent"]["extent_normalized_w1"] > 0.0,
            "portal_cyclic_fraction": level["portal"]["cyclic_fraction"],
            "no_observed_luminaires": level["closure_graph"]["edges"] == 7
            and level["route"]["route_feature_count"] == 48,
        }
        structural_failure = (
            structural["sky_degenerate"]
            or structural["identical_extents"]
            or structural["portal_cyclic_fraction"] >= 1.0
        )
        results["generic_closure"][label] = {
            "control_kind": "generic_closure_baseline",
            "level_score": scored,
            "level_components": scored["components"],
            "level_metrics": level,
            "structural_failure": structural_failure,
            "structural_detail": structural,
            "chambers": 8,
            "portal_kind_rule": "k % 3",
            "sky": "absent",
            "features_by_support": [2, 2, 2],
        }

    return results


# ------------------------------------------------------------------ evidence sheets & report

def deterministic_font(size: int = 12):
    for candidate in (
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ):
        try:
            return ImageFont.truetype(candidate, size)
        except Exception:
            pass
    return ImageFont.load_default()


def crate_detail(rgb: np.ndarray, x0: float, x1: float, y0: float, y1: float) -> Image.Image:
    h, w = rgb.shape[:2]
    box = (w * x0, h * y0, w * x1, h * y1)
    image = Image.fromarray(rgb).resize((160, 90), Image.Resampling.BILINEAR, box=box)
    return image


def write_surface_sheet(data: WorldData, result: dict, out_dir: Path) -> dict:
    label_short = "q2" if data.label == "q2_rtx" else "wolf"
    target_dir = out_dir / label_short
    target_dir.mkdir(parents=True, exist_ok=True)
    path = target_dir / "source_vs_render_surface.png"
    slices = data.render_slices
    # Representative region: first render visit slice; source frame from the
    # same observed region, else the first valid source frame.
    rep_region = int(slices[0]["region"]) if slices else int(data.world["regions"][0]["id"])
    rep_render_idx = (
        (slices[0]["start"] + slices[0]["end"] - 1) // 2 if slices else 0
    )
    rep_render_idx = min(max(rep_render_idx, 0), len(data.render_crops) - 1)
    source_indices = data.region_frames.get(rep_region, [])
    if source_indices:
        rep_source_idx = source_indices[len(source_indices) // 2]
    else:
        rep_source_idx = next(
            (i for i, r in enumerate(data.chronology) if r != 0xFFFF), 0
        )
        rep_source_idx = min(rep_source_idx, len(data.source_crops) - 1)
    src = data.source_crops[rep_source_idx]
    ren = data.render_crops[rep_render_idx]

    font = deterministic_font(13)
    title_h = 26
    canvas = Image.new("RGB", (CROP_W * 3, CROP_H + title_h), (22, 24, 28))
    draw = ImageDraw.Draw(canvas)
    draw.text(
        (6, 5),
        f"{label_short}: source frame {rep_source_idx + 1} (region {rep_region}) | "
        f"render frame {rep_render_idx} | wall/floor 2x2 detail",
        fill=(230, 232, 236),
        font=font,
    )
    canvas.paste(Image.fromarray(src), (0, title_h))
    canvas.paste(Image.fromarray(ren), (CROP_W, title_h))
    detail = Image.new("RGB", (CROP_W, CROP_H), (22, 24, 28))
    # 2x2: source wall, render wall; source floor, render floor.
    detail.paste(crate_detail(src, 0.20, 0.80, 0.22, 0.68), (0, 0))
    detail.paste(crate_detail(ren, 0.20, 0.80, 0.22, 0.68), (160, 0))
    detail.paste(crate_detail(src, 0.15, 0.85, 0.70, 1.0), (0, 90))
    detail.paste(crate_detail(ren, 0.15, 0.85, 0.70, 1.0), (160, 90))
    canvas.paste(detail, (CROP_W * 2, title_h))
    d = ImageDraw.Draw(canvas)
    for x, text in ((4, "source crop"), (CROP_W + 4, "render crop"), (CROP_W * 2 + 4, "wall S/R top, floor S/R bottom")):
        d.rectangle((x, title_h + 2, x + 148, title_h + 17), fill=(22, 24, 28))
        d.text((x + 2, title_h + 2), text, fill=(235, 235, 235), font=deterministic_font(10))
    canvas.save(path)
    return {
        "path": str(path),
        "source_frame": rep_source_idx,
        "render_frame": rep_render_idx,
        "region": rep_region,
        "bytes": path.stat().st_size,
    }


def _tile_from_crop(
    rgb: np.ndarray,
    size: tuple[int, int] = (240, 135),
    box: tuple[float, float, float, float] | None = None,
) -> Image.Image:
    image = Image.fromarray(rgb)
    if box is None:
        return image.resize(size, Image.Resampling.BILINEAR)
    w, h = image.size
    x0, y0, x1, y1 = box
    x0 = max(0.0, min(0.999, x0))
    x1 = max(x0 + 0.001, min(1.0, x1))
    y0 = max(0.0, min(0.999, y0))
    y1 = max(y0 + 0.001, min(1.0, y1))
    return image.resize(
        size,
        Image.Resampling.BILINEAR,
        box=(x0 * w, y0 * h, x1 * w, y1 * h),
    )


def _caption(draw: ImageDraw.ImageDraw, x: float, y: float, text: str) -> None:
    fnt = deterministic_font(10)
    width = max(60, int(draw.textlength(text, font=fnt)) + 8)
    draw.rectangle([x, y, x + width, y + 14], fill=(22, 24, 28))
    draw.text((x + 3, y + 1), text, fill=(236, 238, 242), font=fnt)


def write_material_sheet(data: WorldData, result: dict, out_dir: Path) -> dict:
    label_short = "q2" if data.label == "q2_rtx" else "wolf"
    target_dir = out_dir / label_short
    target_dir.mkdir(parents=True, exist_ok=True)
    path = target_dir / "source_vs_render_materials.png"
    evidence = (result.get("surface") or {}).get("material_evidence") or {}
    regions = evidence.get("regions") or []
    thumb_w, thumb_h = 240, 135
    label_w = 360
    pad = 8
    title_h = 42
    rows = max(len(regions), 1)
    width = label_w + 3 * (thumb_w + pad) + pad
    height = title_h + rows * (thumb_h + pad) + 30
    sheet = Image.new("RGB", (width, height), (22, 24, 28))
    draw = ImageDraw.Draw(sheet)
    fnt_title = deterministic_font(12)
    fnt = deterministic_font(10)
    global_ev = evidence.get("global") or {}
    aliasing = evidence.get("aliasing") or {}
    clipping = evidence.get("clipping") or {}
    leak = evidence.get("observed_radiance_leak") or {}
    draw.text(
        (6, 4),
        f"{label_short}: material/surface crop evidence — detail {float(global_ev.get('detail_similarity', 0)):.3f} "
        f"sharpness {float(global_ev.get('sharpness_similarity', 0)):.3f} "
        f"orientation {float(global_ev.get('orientation_bc', 0)):.3f} "
        f"form {float(global_ev.get('material_form_agreement', 0)):.3f}",
        fill=(230, 232, 236),
        font=fnt_title,
    )
    draw.text(
        (6, 22),
        f"plan_form {int(global_ev.get('plan_material_form_matches', 0))}/"
        f"{int(global_ev.get('plan_material_form_total', 0))} | "
        f"aliasing ok={aliasing.get('ok')} | clipping ok={clipping.get('ok')} | "
        f"radiance leak ok={leak.get('ok')}",
        fill=(175, 195, 210),
        font=fnt,
    )
    if not regions:
        draw.text((6, title_h + 10), "no matched source/render surface regions", fill=(180, 180, 180), font=fnt)
    frames = []
    for row_index, row in enumerate(regions):
        rid = int(row.get("region", -1))
        source_frame = int(row.get("source_frame", 0))
        render_frame = int(row.get("render_frame", 0))
        source_frame = min(max(source_frame, 0), max(len(data.source_crops) - 1, 0))
        render_frame = min(max(render_frame, 0), max(len(data.render_crops) - 1, 0))
        frames.append(
            {
                "region": rid,
                "source_frame": source_frame,
                "render_frame": render_frame,
                "slice": row.get("slice"),
            }
        )
        y = title_h + row_index * (thumb_h + pad)
        src = data.source_crops[source_frame] if data.source_crops else np.zeros((CROP_H, CROP_W, 3), np.uint8)
        ren = data.render_crops[render_frame] if data.render_crops else np.zeros((CROP_H, CROP_W, 3), np.uint8)
        label_lines = [
            f"r{rid} src f{source_frame + 1} ren f{render_frame} slice {row.get('slice')}",
            f"detail {float(row.get('detail_similarity', 0)):.3f} "
            f"sharp {float(row.get('sharpness_similarity', 0)):.3f} "
            f"orient {float(row.get('orientation_bc', 0)):.3f}",
            f"form src {row.get('source_wall_form')} meas {row.get('measured_wall_class')} "
            f"plan {row.get('plan_material_form')} agree {row.get('material_form_agreement')}",
            f"detail S/R {float(row.get('source_detail_norm', 0)):.4f}/"
            f"{float(row.get('render_detail_norm', 0)):.4f}",
            f"hf S/R {float(row.get('source_hf_ratio', 0)):.4f}/"
            f"{float(row.get('render_hf_ratio', 0)):.4f} ratio {float(row.get('hf_ratio', 0)):.2f}",
            f"clip S/R {float(row.get('source_clip', 0)):.4f}/"
            f"{float(row.get('render_clip', 0)):.4f}",
            f"frames S/R {int(row.get('source_frames', 0))}/{int(row.get('render_frames', 0))}",
        ]
        for line_index, line in enumerate(label_lines):
            draw.text((6, y + 4 + line_index * 15), line, fill=(224, 228, 234), font=fnt)
        x0 = label_w
        source_tile = _tile_from_crop(src, (thumb_w, thumb_h))
        render_tile = _tile_from_crop(ren, (thumb_w, thumb_h))
        detail_tile = Image.new("RGB", (thumb_w, thumb_h), (22, 24, 28))
        half_w, half_h = thumb_w // 2, thumb_h // 2
        detail_tile.paste(
            _tile_from_crop(src, (half_w, half_h), (0.20, 0.22, 0.80, 0.68)), (0, 0)
        )
        detail_tile.paste(
            _tile_from_crop(ren, (half_w, half_h), (0.20, 0.22, 0.80, 0.68)), (half_w, 0)
        )
        detail_tile.paste(
            _tile_from_crop(src, (half_w, half_h), (0.15, 0.70, 0.85, 1.0)), (0, half_h)
        )
        detail_tile.paste(
            _tile_from_crop(ren, (half_w, half_h), (0.15, 0.70, 0.85, 1.0)),
            (half_w, half_h),
        )
        for col, (tile, caption) in enumerate(
            (
                (source_tile, "source crop"),
                (render_tile, "render crop"),
                (detail_tile, "wall S/R top, floor S/R bottom"),
            )
        ):
            x = x0 + col * (thumb_w + pad)
            sheet.paste(tile, (x, y))
            _caption(draw, x + 3, y + 3, caption)
    draw.text(
        (6, height - 22),
        f"aliasing hf_ratio {float(aliasing.get('hf_ratio', 0)):.3f} ok={aliasing.get('ok')} | "
        f"clip render bright/dark {float((clipping.get('render') or {}).get('bright_clip_fraction', 0)):.4f}/"
        f"{float((clipping.get('render') or {}).get('dark_clip_fraction', 0)):.4f} ok={clipping.get('ok')} | "
        f"radiance leak {int(leak.get('leak_count', 0))} ok={leak.get('ok')} | "
        f"materials {int((evidence.get('material_stats') or {}).get('material_count', 0) or 0)}",
        fill=(150, 160, 172),
        font=fnt,
    )
    sheet.save(path)
    return {
        "path": str(path),
        "bytes": path.stat().st_size,
        "regions": len(regions),
        "frames": frames,
        "global": global_ev,
        "aliasing_ok": bool(aliasing.get("ok")),
        "clipping_ok": bool(clipping.get("ok")),
        "radiance_leak_ok": bool(leak.get("ok")),
    }


def _marked_tile(
    rgb: np.ndarray,
    size: tuple[int, int],
    markers: list[dict],
    anchor: list[float] | tuple[float, float],
    color: tuple[int, int, int],
) -> Image.Image:
    tile = _tile_from_crop(rgb, size)
    draw = ImageDraw.Draw(tile)
    w, h = size
    for marker in markers or []:
        center = marker.get("center") or [0.5, 0.5]
        half = marker.get("half_extent") or [0.05, 0.05]
        cx, cy = float(center[0]), float(center[1])
        hx, hy = float(half[0]), float(half[1])
        x0 = int(round((cx - hx) * w))
        x1 = int(round((cx + hx) * w))
        y0 = int(round((cy - hy) * h))
        y1 = int(round((cy + hy) * h))
        x0 = max(0, min(w - 1, x0))
        x1 = max(0, min(w - 1, x1))
        y0 = max(0, min(h - 1, y0))
        y1 = max(0, min(h - 1, y1))
        if x1 > x0 and y1 > y0:
            draw.rectangle([x0, y0, x1, y1], outline=color, width=1)
    ax = int(round(float(anchor[0]) * (w - 1)))
    ay = int(round(float(anchor[1]) * (h - 1)))
    draw.line([ax - 7, ay, ax + 7, ay], fill=(255, 80, 80), width=2)
    draw.line([ax, ay - 7, ax, ay + 7], fill=(255, 80, 80), width=2)
    return tile


def write_object_sheet(data: WorldData, result: dict, out_dir: Path) -> dict:
    label_short = "q2" if data.label == "q2_rtx" else "wolf"
    target_dir = out_dir / label_short
    target_dir.mkdir(parents=True, exist_ok=True)
    path = target_dir / "source_vs_render_objects.png"
    evidence = (result.get("objects") or {}).get("object_evidence") or {}
    cases = evidence.get("crop_cases") or []
    detail_fidelity = evidence.get("detail_fidelity") or {}
    placement = evidence.get("placement") or {}
    attachment = evidence.get("attachment") or {}
    observer = evidence.get("observer_separation") or {}
    thumb_w, thumb_h = 240, 135
    label_w = 390
    pad = 8
    title_h = 42
    rows = max(len(cases), 1)
    width = label_w + 4 * (thumb_w + pad) + pad
    height = title_h + rows * (thumb_h + pad) + 30
    sheet = Image.new("RGB", (width, height), (22, 24, 28))
    draw = ImageDraw.Draw(sheet)
    fnt_title = deterministic_font(12)
    fnt = deterministic_font(10)
    title = (
        f"{label_short}: objects — detail {float(detail_fidelity.get('object_fidelity_score') or 0):.3f} "
        f"gap {float(detail_fidelity.get('object_fidelity_gap') or 0):.3f} | "
        f"placement P/R {float(placement.get('precision') or 0):.3f}/{float(placement.get('recall') or 0):.3f} "
        f"anchor {float(placement.get('anchor_mae') or 0):.3f} matches {placement.get('matches')}/"
        f"{placement.get('features')}"
    )
    draw.text((6, 4), title, fill=(230, 232, 236), font=fnt_title)
    draw.text(
        (6, 22),
        f"attachments {attachment.get('attachment_counts')} | "
        f"observer_attached {attachment.get('observer_attached_count')} | "
        f"separation {float(observer.get('observer_layer_separation') or 0):.3f} | "
        f"mask_honest={observer.get('observer_mask_honest')} | "
        f"surface_leak={observer.get('observer_surface_leak')}",
        fill=(175, 195, 210),
        font=fnt,
    )
    if not cases:
        draw.text((6, title_h + 10), "no matched source/render object regions", fill=(180, 180, 180), font=fnt)
    frames = []
    for row_index, case in enumerate(cases):
        rid = int(case.get("region", -1))
        source_frame = int(case.get("source_frame", 0))
        render_frame = int(case.get("render_frame", 0))
        source_frame = min(max(source_frame, 0), max(len(data.source_crops) - 1, 0))
        render_frame = min(max(render_frame, 0), max(len(data.render_crops) - 1, 0))
        frames.append(
            {
                "region": rid,
                "source_frame": source_frame,
                "render_frame": render_frame,
                "anchor": case.get("anchor"),
                "feature_index": case.get("feature_index"),
            }
        )
        y = title_h + row_index * (thumb_h + pad)
        src = data.source_crops[source_frame] if data.source_crops else np.zeros((CROP_H, CROP_W, 3), np.uint8)
        ren = data.render_crops[render_frame] if data.render_crops else np.zeros((CROP_H, CROP_W, 3), np.uint8)
        anchor = case.get("anchor") or [0.5, 0.5]
        ax, ay = float(anchor[0]), float(anchor[1])
        box = (ax - 0.16, ay - 0.16, ax + 0.16, ay + 0.16)
        label_lines = [
            f"r{rid} src f{source_frame + 1} ren f{render_frame} feat#{case.get('feature_index')} "
            f"match={case.get('matched')} dist={case.get('match_distance')}",
            f"anchor ({ax:.2f},{ay:.2f}) attach {case.get('attachment')} "
            f"temporal {case.get('temporal')} obs {case.get('observer_attached')}",
            f"features {case.get('region_features')} src_dets {case.get('source_detections')} "
            f"ren_dets {case.get('render_detections')} matches {case.get('region_matches')}",
            f"precision {float(case.get('region_precision', 0)):.3f} "
            f"recall {float(case.get('region_recall', 0)):.3f}",
            f"detail {float(detail_fidelity.get('object_fidelity_score') or 0):.3f} "
            f"gap {float(detail_fidelity.get('object_fidelity_gap') or 0):.3f} "
            f"obs_sep {float(observer.get('observer_layer_separation') or 0):.2f}",
        ]
        for line_index, line in enumerate(label_lines):
            draw.text((6, y + 4 + line_index * 15), line, fill=(224, 228, 234), font=fnt)
        tiles = [
            (
                _marked_tile(
                    src,
                    (thumb_w, thumb_h),
                    case.get("feature_markers") or [],
                    anchor,
                    (245, 205, 110),
                ),
                "source + features",
            ),
            (
                _marked_tile(
                    ren,
                    (thumb_w, thumb_h),
                    case.get("detection_markers") or [],
                    anchor,
                    (120, 220, 240),
                ),
                "render + detections",
            ),
            (
                _tile_from_crop(src, (thumb_w, thumb_h), box),
                "anchor detail S",
            ),
            (
                _tile_from_crop(ren, (thumb_w, thumb_h), box),
                "anchor detail R",
            ),
        ]
        for col, (tile, caption) in enumerate(tiles):
            x = label_w + col * (thumb_w + pad)
            sheet.paste(tile, (x, y))
            _caption(draw, x + 3, y + 3, caption)
    draw.text(
        (6, height - 22),
        f"observer mask honest={observer.get('observer_mask_honest')} "
        f"invalid_provenance={observer.get('invalid_observed_provenance')} "
        f"observer_surface_leak={observer.get('observer_surface_leak')} "
        f"detail_valid={detail_fidelity.get('detail_valid_count')} invalid_detail={detail_fidelity.get('invalid_object_detail')} "
        f"matched_slices={placement.get('matched_render_slices')}",
        fill=(150, 160, 172),
        font=fnt,
    )
    sheet.save(path)
    return {
        "path": str(path),
        "bytes": path.stat().st_size,
        "regions": len(cases),
        "cases": frames,
        "detail_fidelity": detail_fidelity,
        "placement": {
            k: placement.get(k)
            for k in (
                "features",
                "detections",
                "matches",
                "precision",
                "recall",
                "anchor_mae",
                "extent_log_error",
                "support_agreement",
                "regions_with_matches",
                "matched_render_slices",
            )
        },
        "attachment": attachment,
        "observer_separation": observer,
    }


def _score_gap_closure(base_score, current_score) -> dict:
    base = float(base_score)
    cur = float(current_score)
    base_gap = max(0.0, 1.0 - base)
    cur_gap = max(0.0, 1.0 - cur)
    closed = base_gap - cur_gap
    fraction = closed / base_gap if base_gap > 1e-9 else 0.0
    return {
        "baseline_score": base,
        "current_score": cur,
        "delta": cur - base,
        "baseline_gap": base_gap,
        "current_gap": cur_gap,
        "gap_closed": closed,
        "gap_closure_fraction": fraction,
    }


def load_baseline_snapshot(out_dir: Path) -> dict:
    candidates = [
        Path(out_dir) / BASELINE_FILENAME,
        DEFAULT_OUT / BASELINE_FILENAME,
    ]
    path = next((p for p in candidates if p.exists()), None)
    if path is None:
        return {
            "available": False,
            "path": None,
            "filename": BASELINE_FILENAME,
            "reason": "baseline file not found",
            "worlds": {},
        }
    try:
        data = json.loads(path.read_text())
    except Exception as error:
        return {
            "available": False,
            "path": str(path),
            "filename": path.name,
            "reason": f"baseline parse failed: {error}",
            "worlds": {},
        }
    worlds = {}
    for label in ("q2_rtx", "wolf3d"):
        world = (data.get("worlds") or {}).get(label)
        if not isinstance(world, dict):
            continue
        score = world.get("score") or {}
        level = world.get("level_score") or score.get("level") or {}
        surface = world.get("surface_score") or score.get("surface") or {}
        objects = world.get("object_score") or score.get("objects") or {}
        worlds[label] = {
            "overall": score.get("overall"),
            "gap_to_ideal": score.get("baseline_gap", score.get("gap_to_ideal")),
            "level": {
                "score": level.get("score"),
                "components": level.get("components") or {},
            },
            "surface": {
                "score": surface.get("score"),
                "components": surface.get("components") or {},
            },
            "objects": {
                "score": objects.get("score"),
                "components": objects.get("components") or {},
            },
            "object_detail_fidelity": (
                (world.get("objects") or {}).get("object_detail_fidelity") or {}
            ),
        }
    return {
        "available": bool(worlds),
        "path": str(path),
        "filename": path.name,
        "schema": data.get("schema"),
        "weights_digest": data.get("weights_digest"),
        "worlds": worlds,
    }


def build_baseline_comparison(current_worlds: dict[str, dict], snapshot: dict) -> dict:
    comparison = {
        "schema": "rheo-source-fidelity-baseline-comparison/1",
        "baseline": {
            key: snapshot.get(key)
            for key in ("available", "path", "filename", "schema", "weights_digest", "reason")
        },
        "current_weights_digest": weights_digest(),
        "weights_compatible": (
            snapshot.get("weights_digest") == weights_digest()
            if snapshot.get("available")
            else None
        ),
        "worlds": {},
    }
    for label in ("q2_rtx", "wolf3d"):
        current = current_worlds.get(label) or {}
        base = (snapshot.get("worlds") or {}).get(label)
        if not base or not current:
            comparison["worlds"][label] = {"available": False}
            continue
        cur_score = current.get("score") or {}
        cur_level = current.get("level_score") or cur_score.get("level") or {}
        cur_surface = current.get("surface_score") or cur_score.get("surface") or {}
        cur_objects = current.get("object_score") or cur_score.get("objects") or {}
        level_components = {}
        base_comps = (base.get("level") or {}).get("components") or {}
        cur_comps = cur_level.get("components") or {}
        for key in sorted(set(base_comps) | set(cur_comps)):
            level_components[key] = _score_gap_closure(
                base_comps.get(key, 0.0), cur_comps.get(key, 0.0)
            )
        cur_objects_bundle = current.get("objects") or {}
        cur_detail = (
            cur_objects_bundle.get("object_detail_fidelity")
            or (cur_objects_bundle.get("provenance") or {}).get(
                "object_detail_fidelity"
            )
            or {}
        )
        comparison["worlds"][label] = {
            "available": True,
            "overall": _score_gap_closure(
                base.get("overall", 0.0), cur_score.get("overall", 0.0)
            ),
            "level": {
                **_score_gap_closure(
                    (base.get("level") or {}).get("score", 0.0),
                    cur_level.get("score", 0.0),
                ),
                "components": level_components,
            },
            "surface": _score_gap_closure(
                (base.get("surface") or {}).get("score", 0.0),
                cur_surface.get("score", 0.0),
            ),
            "objects": _score_gap_closure(
                (base.get("objects") or {}).get("score", 0.0),
                cur_objects.get("score", 0.0),
            ),
            "object_detail_fidelity": {
                "baseline_score": (
                    base.get("object_detail_fidelity") or {}
                ).get("object_fidelity_score"),
                "current_score": cur_detail.get("object_fidelity_score"),
            },
        }
    return comparison


def heldout_composite_from_mean(mean: dict) -> dict:
    def clamp(value: float) -> float:
        return max(0.0, min(1.0, float(value)))
    axes = {
        "mae_similarity": clamp(1.0 - float(mean.get("mae", 255.0)) / 255.0),
        "iou": clamp(mean.get("iou", 0.0)),
        "ssim": clamp(mean.get("ssim", 0.0)),
        "ms_ssim": clamp(mean.get("ms_ssim", 0.0)),
    }
    score = sum(HELDOUT_WEIGHTS[k] * axes[k] for k in HELDOUT_WEIGHTS)
    return {
        "axis_scores": axes,
        "axis_gaps": {k: 1.0 - v for k, v in axes.items()},
        "weights": dict(HELDOUT_WEIGHTS),
        "composite_score": score,
        "composite_gap": 1.0 - score,
    }


def load_heldout_truth(path: Path) -> tuple[dict | None, str | None, str | None]:
    if not path.exists():
        return None, None, f"held-out truth artifact missing: {path}"
    try:
        raw = path.read_bytes()
        data = json.loads(raw)
        sha = sha256_bytes(raw)
    except Exception as exc:
        return None, None, f"held-out truth artifact unreadable: {exc}"
    if data.get("schema") != HELDOUT_SCHEMA:
        return None, sha, f"held-out truth schema {data.get('schema')!r} is not {HELDOUT_SCHEMA}"
    return data, sha, None


def fold_heldout_truth(
    baseline: dict[str, dict],
    inputs: dict[str, dict],
    heldout: dict,
    heldout_sha: str,
    heldout_path: Path,
) -> dict:
    worlds = {}
    for gate_label, truth_label in HELDOUT_WORLDS.items():
        row = (heldout.get("worlds") or {}).get(truth_label)
        if row is None:
            continue
        fit_comp = row.get("fit_composite") or heldout_composite_from_mean(
            (row.get("fit") or {}).get("mean") or {}
        )
        hold_comp = row.get("holdout_composite") or heldout_composite_from_mean(
            (row.get("holdout") or {}).get("mean") or {}
        )
        fit_cams = set(row.get("fit_cameras") or [])
        hold_cams = set(row.get("holdout_cameras") or [])
        fit_used = set(row.get("fit_used") or [])
        hold_used = set(row.get("holdout_used") or [])
        block = {
            "schema": HELDOUT_COMPOSITE_SCHEMA,
            "truth_label": truth_label,
            "split_digest": row.get("split_digest"),
            "bundle_sha256": row.get("bundle_sha256"),
            "evidence_sha256": row.get("evidence_sha256"),
            "fit_cameras": row.get("fit_cameras") or [],
            "holdout_cameras": row.get("holdout_cameras") or [],
            "fit_used": row.get("fit_used") or [],
            "holdout_used": row.get("holdout_used") or [],
            "split_disjoint": bool(fit_cams) and bool(hold_cams) and not (fit_cams & hold_cams),
            "used_disjoint": bool(fit_used) and bool(hold_used) and not (fit_used & hold_used),
            "exposure_from_fit": row.get("exposure_from_fit"),
            "fit_mean": (row.get("fit") or {}).get("mean") or {},
            "holdout_mean": (row.get("holdout") or {}).get("mean") or {},
            "fit_composite": fit_comp,
            "holdout_composite": hold_comp,
            "holdout_axis_gaps": row.get("heldout_axis_gaps") or hold_comp.get("axis_gaps"),
            "controls": row.get("controls") or {},
            "repeat_ok": bool(row.get("repeat_ok")),
            "repeat_pose_delta": row.get("repeat_pose_delta"),
            "truth_score": hold_comp["composite_score"],
            "truth_gap": hold_comp["composite_gap"],
        }
        if gate_label in baseline:
            score = baseline[gate_label]["score"]
            block["in_fit_overall"] = score["overall"]
            block["in_fit_gap"] = score["baseline_gap"]
            block["truth_gap_minus_in_fit_gap"] = block["truth_gap"] - score["baseline_gap"]
            score["heldout"] = block
        worlds[gate_label] = block
    return {
        "schema": HELDOUT_COMPOSITE_SCHEMA,
        "path": str(heldout_path),
        "sha256": heldout_sha,
        "weights": dict(HELDOUT_WEIGHTS),
        "weights_digest": canonical_digest(HELDOUT_WEIGHTS),
        "control_margin": heldout.get("control_margin"),
        "seed_control_margin": heldout.get("seed_control_margin"),
        "seed_controls": heldout.get("seed_controls") or {},
        "worlds": worlds,
    }


def build_checks(
    inputs: dict[str, dict],
    baseline: dict[str, dict],
    controls: dict,
    baseline_comparison: dict | None = None,
) -> list[dict]:
    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    margin = THRESHOLDS["control_margin"]
    for label, inp in inputs.items():
        res = baseline[label]
        bm = inp.get("build_manifest") or {}
        arts = bm.get("artifacts") or {}
        bundle_art = arts.get("unfolded") or {}
        if bundle_art.get("sha256") != inp["bundle_sha256"]:
            bundle_art = arts.get("bundle") or bundle_art
        clip_art = arts.get("clip") or {}
        if bundle_art.get("sha256"):
            bundle_ok = bundle_art.get("sha256") == inp["bundle_sha256"]
            bundle_detail = (
                f"bundle={inp['bundle_sha256'][:16]} "
                f"manifest={str(bundle_art.get('sha256'))[:16]}"
            )
        elif inp.get("build_manifest") is None:
            bundle_ok = True
            bundle_detail = f"no build manifest; bundle sha recorded {inp['bundle_sha256'][:16]}"
        else:
            bundle_ok = False
            bundle_detail = "build manifest has no bundle sha256 artifact"
        check(f"{label}: bundle sha256 matches build manifest", bundle_ok, bundle_detail)
        clip_ok = (
            bm is not None
            and bool(clip_art.get("sha256"))
            and clip_art.get("sha256") == inp["clip_sha256"]
        )
        # The clip may be the shipped out/ copy of the build manifest clip:
        # if build manifest clip differs, fall back to checking the play
        # manifest bundle/source binding.
        play_manifest = inp.get("play_manifest") or {}
        clip_detail = f"clip={inp['clip_sha256'][:16]} manifest={str(clip_art.get('sha256'))[:16]}"
        if bm is not None and clip_art.get("sha256"):
            check(f"{label}: clip sha256 matches build manifest", clip_ok, clip_detail)
        else:
            check(
                f"{label}: clip sha256 recorded (no manifest clip sha)",
                True,
                f"clip={inp['clip_sha256'][:16]}",
            )
        report_world_digest = ((inp.get("report") or {}).get("observed_world") or {}).get(
            "world_digest"
        )
        check(
            f"{label}: observed/world section digest matches world report",
            report_world_digest == inp["section_world_sha256"],
            f"section={inp['section_world_sha256'][:16]} report={str(report_world_digest)[:16]}",
        )
        report_ok = valid_report(inp.get("report") or {})
        diag_ok = valid_diagnostics(inp.get("diagnostics") or {})
        check(
            f"{label}: world report and diagnostics schema valid",
            report_ok and diag_ok,
            f"world={((inp.get('report') or {}).get('schema'))} "
            f"observed_world={(inp.get('report') or {}).get('observed_world', {}).get('schema')} "
            f"diagnostics={((inp.get('diagnostics') or {}).get('schema'))}",
        )
        check(
            f"{label}: valid source frame coverage > {THRESHOLDS['coverage_min']:.2f}",
            bool(res["coverage"]["coverage_ok"]),
            f"valid={res['coverage']['valid_frames']}/{res['coverage']['frame_count']} "
            f"({res['coverage']['valid_fraction']:.3f})",
        )
        source_digest_expected = inp["cache"].get("manifest_source_digest_expected")
        source_ok = (source_digest_expected is None) or (
            res["source_digest"] == source_digest_expected
        )
        check(
            f"{label}: source digest consistent with build manifest",
            source_ok,
            f"report={str(res['source_digest'])[:16]} "
            f"manifest={str(source_digest_expected)[:16]}",
        )
        prov = res["objects"]["provenance"]
        check(
            f"{label}: provenance honesty recorded without overclaim",
            prov["invalid_observed_provenance"] == 0
            and 0.0 <= prov["honesty_fraction"] <= 1.0,
            f"honesty_fraction={prov['honesty_fraction']:.3f} "
            f"origin={prov.get('origin_counts')} producer={prov.get('producer_counts')} "
            f"gap={prov['honesty_gap']:.3f}",
        )
        fidelity = res["objects"]["object_detail_fidelity"]
        check(
            f"{label}: object detail fields valid and observer layers separated",
            fidelity["invalid_object_detail"] == 0
            and fidelity["observer_flag_mismatch"] == 0
            and prov["invalid_observed_provenance"] == 0
            and 0.0 <= fidelity["object_fidelity_score"] <= 1.0
            and fidelity["detail_valid_count"] + fidelity["invalid_object_detail"]
            == prov["feature_count"],
            f"object_fidelity_score={fidelity['object_fidelity_score']:.4f} "
            f"gap={fidelity['object_fidelity_gap']:.4f} "
            f"fields={fidelity['field_counts']} "
            f"attachments={fidelity['attachment_counts']} "
            f"temporal={fidelity['temporal_counts']} "
            f"world_surface={fidelity['world_surface_count']} "
            f"observer_attached={fidelity['observer_attached_count']} "
            f"invalid={fidelity['invalid_object_detail']} "
            f"observer_flag_mismatch={fidelity['observer_flag_mismatch']}",
        )
        obs = res["objects"]["observer_mask"]
        check(
            f"{label}: observer mask honesty reported",
            bool(obs["present"])
            and obs["mask_file_coverage"] >= 0.5
            and obs["bottom_band_world_leak"] <= THRESHOLDS["observer_bottom_leak_max"]
            and obs["crop_observer_fraction"] <= THRESHOLDS["observer_crop_observer_max"],
            f"present={obs['present']} coverage={obs['mask_file_coverage']:.2f} "
            f"crop_observer={obs['crop_observer_fraction']} "
            f"bottom_leak={obs['bottom_band_world_leak']} honest={obs['honest']}",
        )
        topo = res["level"].get("plan_topology") or {}
        nodes_n = int(topo.get("nodes", 0) or 0)
        components_n = int(topo.get("components", 1) or 1)
        tree_n = int(topo.get("tree_edges", 0) or 0)
        topo_ok = (
            bool(topo.get("present"))
            and str(topo.get("schema")) == "rheo-region-complex-plan/1"
            and nodes_n >= 3
            and int(topo.get("edges", 0) or 0) >= max(nodes_n - components_n, 0)
            and tree_n >= max(nodes_n - components_n, 0)
            and bool(topo.get("loops_consistent"))
            and int(topo.get("levels", 0) or 0) >= 1
            and int(topo.get("missing_required_node_fields", 1)) == 0
            and int(topo.get("missing_required_edge_fields", 1)) == 0
            and bool(topo.get("node_regions_match_closure"))
            and topo.get("node_regions_in_source") is not False
            and topo.get("route_regions_match_nodes") is not False
        )
        check(
            f"{label}: level RegionComplexPlan topology and source-region alignment",
            topo_ok,
            f"schema={topo.get('schema')} nodes={nodes_n} edges={topo.get('edges')} "
            f"tree={tree_n} loops={topo.get('loops')}/{topo.get('loops_formula')} "
            f"branches={topo.get('branches')} levels={topo.get('levels')} "
            f"components={topo.get('components')} sky_nodes={topo.get('sky_nodes')} "
            f"measured_nodes={topo.get('measured_nodes')} "
            f"node_regions_match_closure={topo.get('node_regions_match_closure')} "
            f"node_regions_in_source={topo.get('node_regions_in_source')} "
            f"route_regions_match_nodes={topo.get('route_regions_match_nodes')} "
            f"portal_kinds={topo.get('portal_kinds')} "
            f"level_relations={topo.get('level_or_dihedral_relations')}",
        )
        mat = (res.get("surface") or {}).get("material_evidence") or {}
        mat_global = mat.get("global") or {}
        mat_ok = (
            bool(mat)
            and bool(mat.get("regions"))
            and 0.0 <= float(mat_global.get("detail_similarity", -1.0)) <= 1.0
            and 0.0 <= float(mat_global.get("sharpness_similarity", -1.0)) <= 1.0
            and 0.0 <= float(mat_global.get("orientation_bc", -1.0)) <= 1.0
            and 0.0 <= float(mat_global.get("material_form_agreement", -1.0)) <= 1.0
            and 0.0 <= float(mat_global.get("plan_material_form_match_fraction", -1.0)) <= 1.0
        )
        check(
            f"{label}: material surface evidence (detail/sharpness/orientation/form agreement)",
            mat_ok,
            f"detail={float(mat_global.get('detail_similarity', 0)):.4f} "
            f"sharpness={float(mat_global.get('sharpness_similarity', 0)):.4f} "
            f"orientation_bc={float(mat_global.get('orientation_bc', 0)):.4f} "
            f"form_agreement={float(mat_global.get('material_form_agreement', 0)):.4f} "
            f"plan_form={mat_global.get('plan_material_form_matches')}/"
            f"{mat_global.get('plan_material_form_total')} "
            f"regions={len(mat.get('regions') or [])}",
        )
        alias = mat.get("aliasing") or {}
        clipping = mat.get("clipping") or {}
        leak = mat.get("observed_radiance_leak") or {}
        safe_ok = bool(alias.get("ok")) and bool(clipping.get("ok")) and bool(leak.get("ok"))
        check(
            f"{label}: no material aliasing excess, clipping, or observed-radiance leak",
            safe_ok,
            f"hf_ratio={float(alias.get('hf_ratio', 0)):.3f}/bound={alias.get('max_global_hf_ratio')} "
            f"max_region_hf_ratio={float(alias.get('max_region_hf_ratio', 0)):.3f} "
            f"render_clip_bright/dark="
            f"{float((clipping.get('render') or {}).get('bright_clip_fraction', 0)):.4f}/"
            f"{float((clipping.get('render') or {}).get('dark_clip_fraction', 0)):.4f} "
            f"leak={leak.get('leak_count')} faces={leak.get('material_face_counts')} "
            f"sample_before_form={leak.get('sample_before_form_count')} "
            f"observer_on_surface={leak.get('observer_on_surface_count')}",
        )
        obj_ev = (res.get("objects") or {}).get("object_evidence") or {}
        obj_fid = obj_ev.get("detail_fidelity") or {}
        obj_place = obj_ev.get("placement") or {}
        obj_att = obj_ev.get("attachment") or {}
        obj_sep = obj_ev.get("observer_separation") or {}
        attachment_sum = sum(
            int(v) for v in (obj_att.get("attachment_counts") or {}).values()
        )
        obj_valid = int(obj_fid.get("detail_valid_count", 0) or 0)
        obj_invalid = int(obj_fid.get("invalid_object_detail", 0) or 0)
        obj_ev_ok = (
            bool(obj_ev)
            and 0.0 <= float(obj_fid.get("object_fidelity_score", -1.0)) <= 1.0
            and 0.0 <= float(obj_fid.get("object_fidelity_gap", -1.0)) <= 1.0
            and attachment_sum == obj_valid
            and obj_valid + obj_invalid == int(prov.get("feature_count", 0) or 0)
            and obj_sep.get("invalid_observed_provenance") == 0
            and obj_sep.get("observer_flag_mismatch") == 0
            and obj_sep.get("observer_surface_leak") == 0
            and bool(obj_sep.get("observer_mask_honest"))
            and 0.0 <= float(obj_sep.get("observer_layer_separation", -1.0)) <= 1.0
            and 0.0 <= float(obj_place.get("precision", -1.0)) <= 1.0
            and 0.0 <= float(obj_place.get("recall", -1.0)) <= 1.0
        )
        check(
            f"{label}: object evidence detail/placement/attachment/observer separation",
            obj_ev_ok,
            f"detail={float(obj_fid.get('object_fidelity_score', 0)):.4f} "
            f"gap={float(obj_fid.get('object_fidelity_gap', 0)):.4f} "
            f"P/R={float(obj_place.get('precision', 0)):.4f}/"
            f"{float(obj_place.get('recall', 0)):.4f} "
            f"anchor_mae={float(obj_place.get('anchor_mae', 0)):.4f} "
            f"matches={obj_place.get('matches')} features={obj_place.get('features')} "
            f"matched_slices={obj_place.get('matched_render_slices')} "
            f"attachments={obj_att.get('attachment_counts')} "
            f"observer_attached={obj_att.get('observer_attached_count')} "
            f"observer_separation={float(obj_sep.get('observer_layer_separation', 0)):.3f} "
            f"observer_surface_leak={obj_sep.get('observer_surface_leak')} "
            f"mask_honest={obj_sep.get('observer_mask_honest')}",
        )

    # Determinism check is filled by main; structural checks here cover
    # controls.
    for label in ("q2_rtx", "wolf3d"):
        matched = baseline[label]["score"]["overall"]
        negative_controls = {
            "video_swap_q2_render_vs_wolf_source": controls["video_swap"][
                "q2_render_vs_wolf_source"
            ]["overall"],
            "video_swap_wolf_render_vs_q2_source": controls["video_swap"][
                "wolf_render_vs_q2_source"
            ]["overall"],
            "frame_shuffle": controls["frame_shuffle"][label]["overall"],
            "tile_shuffle": controls["tile_shuffle"][label]["overall"],
            "static_source": controls["static_source"][label]["overall"],
        }
        max_name = max(negative_controls, key=lambda k: negative_controls[k])
        max_val = negative_controls[max_name]
        worst_margin = matched - max_val
        check(
            f"{label}: matched overall beats all negative controls by >= {margin:.2f}",
            worst_margin >= margin - 1e-9,
            f"matched={matched:.4f} worst={max_name}={max_val:.4f} margin={worst_margin:.4f}",
        )
        generic = controls["generic_closure"][label]
        actual_level = baseline[label]["level_score"]["score"]
        generic_level = generic["level_score"]["score"]
        level_margin = actual_level - generic_level
        structural_fallback = bool(generic["structural_failure"])
        ok = (level_margin >= margin - 1e-9) or structural_fallback
        check(
            f"{label}: generic cyclic 8-chamber closure baseline rejected",
            ok,
            f"actual_level={actual_level:.4f} generic_level={generic_level:.4f} "
            f"level_margin={level_margin:.4f} "
            f"structural_failure={structural_fallback}",
        )
    if baseline_comparison is not None:
        base_meta = baseline_comparison.get("baseline") or {}
        comparison_ok = bool(base_meta.get("available")) and bool(
            baseline_comparison.get("weights_compatible")
        )
        detail_parts = [f"baseline={base_meta.get('path')}"]
        for label in ("q2_rtx", "wolf3d"):
            record = (baseline_comparison.get("worlds") or {}).get(label) or {}
            if not record.get("available"):
                comparison_ok = False
                detail_parts.append(f"{label}=unavailable")
                continue
            for axis in ("overall", "level", "surface", "objects"):
                axis_rec = record.get(axis) or {}
                for key in (
                    "baseline_score",
                    "current_score",
                    "delta",
                    "gap_closed",
                    "gap_closure_fraction",
                ):
                    if not _finite_number(axis_rec.get(key)):
                        comparison_ok = False
            for comp, comp_rec in (record.get("level", {}).get("components") or {}).items():
                if not _finite_number(comp_rec.get("gap_closure_fraction")):
                    comparison_ok = False
            overall = record.get("overall") or {}
            level = record.get("level") or {}
            detail_parts.append(
                f"{label} overall {float(overall.get('baseline_score', 0)):.4f}->"
                f"{float(overall.get('current_score', 0)):.4f} "
                f"delta={float(overall.get('delta', 0)):+.4f} "
                f"gap_closure={float(overall.get('gap_closure_fraction', 0)):.3f}; "
                f"level {float(level.get('baseline_score', 0)):.4f}->"
                f"{float(level.get('current_score', 0)):.4f} "
                f"gap_closure={float(level.get('gap_closure_fraction', 0)):.3f}"
            )
        check(
            "baseline comparison vs F0.2 baseline recorded honestly",
            comparison_ok,
            " | ".join(detail_parts),
        )
    return checks


def build_heldout_checks(
    heldout_report: dict,
    heldout: dict | None,
    heldout_sha: str | None,
    heldout_error: str | None,
    inputs: dict[str, dict],
) -> list[dict]:
    checks: list[dict] = []
    expected_weights = canonical_digest(HELDOUT_WEIGHTS)
    weights_ok = (
        heldout is not None
        and heldout.get("weights_digest") == expected_weights
        and heldout.get("weights") == HELDOUT_WEIGHTS
    )
    checks.append(
        {
            "label": "held-out truth artifact bound to measured bundles",
            "ok": heldout is not None and heldout_error is None and weights_ok,
            "detail": heldout_error
            or f"sha256={str(heldout_sha)[:16]} weights={heldout.get('weights_digest')} "
            f"expected_weights={expected_weights} "
            f"worlds={sorted((heldout.get('worlds') or {}).keys())}",
        }
    )
    if heldout is None:
        return checks
    for label, block in (heldout_report.get("worlds") or {}).items():
        score_bundle = block.get("bundle_sha256")
        expected_bundle = (inputs.get(label) or {}).get("bundle_sha256")
        bound = expected_bundle is None or score_bundle == expected_bundle
        finite = all(
            _finite_number(block.get("truth_gap"))
            and _finite_number(block.get("truth_score"))
            and 0.0 <= float(block.get("truth_gap")) <= 1.0
            and 0.0 <= float(block.get("truth_score")) <= 1.0
            for _ in [0]
        )
        checks.append(
            {
                "label": f"{label}: held-out composite gap reported beside in-fit score",
                "ok": finite and bound and bool(block.get("split_digest")),
                "detail": f"truth_gap={float(block.get('truth_gap', 0)):.4f} "
                f"in_fit_gap={float(block.get('in_fit_gap', 0)):.4f} "
                f"bundle={str(score_bundle)[:16]} manifest={str(expected_bundle)[:16]} "
                f"split={str(block.get('split_digest'))[:12]}",
            }
        )
        checks.append(
            {
                "label": f"{label}: held-out composite excludes fit views/poses",
                "ok": bool(block.get("split_disjoint"))
                and bool(block.get("used_disjoint"))
                and bool(block.get("repeat_ok"))
                and _finite_number(block.get("exposure_from_fit")),
                "detail": f"fit_used={block.get('fit_used')} holdout_used={block.get('holdout_used')} "
                f"disjoint={block.get('used_disjoint')} repeat_ok={block.get('repeat_ok')} "
                f"exposure_from_fit={block.get('exposure_from_fit')}",
            }
        )
    required = set(HELDOUT_WORLDS)
    present = set((heldout_report.get("worlds") or {}).keys())
    checks.append(
        {
            "label": "held-out composite covers Q2, Wolf and 2D holdout on one path",
            "ok": required <= present,
            "detail": f"present={sorted(present)} required={sorted(required)}",
        }
    )
    seed_controls = heldout.get("seed_controls") or {}
    if seed_controls:
        frozen = heldout.get("seed_control_margin")
        control_ok = (
            _finite_number(frozen)
            and all(
                row.get("ok") is True
                and _finite_number(row.get("margin"))
                and _finite_number(row.get("required_margin"))
                and float(row.get("margin")) >= float(row.get("required_margin")) - 1e-9
                and (
                    (row.get("kind") == "scope_guard"
                     and float(row.get("required_margin")) >= 0.0)
                    or (row.get("kind") != "scope_guard"
                        and float(row.get("required_margin")) >= float(frozen) - 1e-9)
                )
                for row in seed_controls.values()
            )
        )
        checks.append(
            {
                "label": "held-out seed controls satisfy per-control frozen margins",
                "ok": control_ok,
                "detail": "; ".join(
                    f"{name}[{row.get('kind') or 'seed_ablation'}]: "
                    f"margin={float(row.get('margin', 0.0)):+.4f} "
                    f"required={row.get('required_margin')} frozen={frozen} "
                    f"bundle={str(row.get('control_bundle_sha256'))[:12]}"
                    for name, row in sorted(seed_controls.items())
                ),
            }
        )
    return checks


def build_summary(report: dict) -> str:
    lines = []
    lines.append("# Source fidelity report (F0.2)")
    lines.append("")
    lines.append(f"- schema: `{report['schema']}`")
    lines.append(f"- pass: **{str(report['pass']).lower()}**")
    lines.append(f"- weights+thresholds digest: `{report['weights_digest']}`")
    lines.append(
        f"- frozen control margin: {report['thresholds']['control_margin']:.2f}; "
        f"coverage min: {report['thresholds']['coverage_min']:.2f}"
    )
    lines.append("")
    lines.append("## Baseline worlds")
    lines.append("")
    lines.append(
        "| world | overall | gap | level | surface | objects | coverage | honesty | world digest |"
    )
    lines.append("|---|---|---|---|---|---|---|---|---|")
    for label in ("q2_rtx", "wolf3d"):
        w = report["worlds"][label]
        lines.append(
            f"| {label} | {w['score']['overall']:.4f} | {w['score']['baseline_gap']:.4f} | "
            f"{w['score']['level']['score']:.4f} | {w['score']['surface']['score']:.4f} | "
            f"{w['score']['objects']['score']:.4f} | "
            f"{w['coverage']['valid_fraction']:.3f} | "
            f"{w['objects']['provenance']['honesty_fraction']:.3f} | "
            f"`{w['world_digest'][:16]}` |"
        )
    lines.append("")
    lines.append("## Component scores")
    lines.append("")
    for label in ("q2_rtx", "wolf3d"):
        w = report["worlds"][label]
        lines.append(f"### {label}")
        lines.append("")
        lines.append("Level components:")
        for k, v in w["level_score"]["components"].items():
            lines.append(f"- {k}: {v:.4f} (weight {w['level_score']['weights'][k]:.2f})")
        lines.append("")
        lines.append("Surface components:")
        for k, v in w["score"]["surface"]["components"].items():
            lines.append(f"- {k}: {v:.4f} (weight {w['score']['surface']['weights'][k]:.2f})")
        lines.append("")
        lines.append("Object components:")
        for k, v in w["score"]["objects"]["components"].items():
            lines.append(f"- {k}: {v:.4f} (weight {w['score']['objects']['weights'][k]:.2f})")
        lines.append("")
        lines.append(
            f"Key level metrics: graph jaccard {w['level']['closure_graph']['jaccard']:.4f}, "
            f"edge precision {w['level']['closure_graph']['precision']:.4f}, "
            f"recall {w['level']['closure_graph']['recall']:.4f}, "
            f"chronology top1 {w['level']['chronology']['fit_top1_hit']:.4f}, "
            f"top4-contact {w['level']['chronology']['fit_top4_contact_hit']:.4f}, "
            f"NLL {w['level']['chronology']['fit_nll']:.4f}, "
            f"perplexity {w['level']['chronology']['fit_perplexity']:.3f}, "
            f"skill {w['level']['chronology']['chronology_skill_over_order0']:.4f}, "
            f"source transition entropy "
            f"{w['level']['chronology']['source_conditional_transition_entropy_bits']:.4f} bits."
        )
        lines.append(
            f"Key surface metrics: detail src/ren "
            f"{w['surface']['global']['source']['detail_norm']:.4f}/"
            f"{w['surface']['global']['render']['detail_norm']:.4f}, "
            f"hf src/ren {w['surface']['global']['source']['fft_hf_ratio']:.4f}/"
            f"{w['surface']['global']['render']['fft_hf_ratio']:.4f}, "
            f"orientation BC {w['surface']['global']['orientation_bc']:.4f}, "
            f"chroma L1 {w['surface']['global']['chroma_l1']:.4f}, "
            f"luma L1 {w['surface']['global']['luma_l1']:.4f}, "
            f"form agreement {w['surface']['form_agreement']:.4f}."
        )
        lines.append(
            f"Key object metrics: world features {w['objects']['closure']['total_world_features']}, "
            f"detection precision {w['objects']['detection_global']['precision']:.4f}, "
            f"recall {w['objects']['detection_global']['recall']:.4f}, "
            f"anchor MAE {w['objects']['detection_global']['anchor_mae']:.4f}, "
            f"extent log error {w['objects']['detection_global']['extent_log_error']:.4f}, "
            f"support agreement {w['objects']['detection_global']['support_agreement']:.4f}, "
            f"closure recall component {w['objects']['closure']['closure_recall_component']:.4f}, "
            f"duplication {w['objects']['closure']['duplication_rate']:.4f}, "
            f"render density similarity {w['objects']['render_density_similarity']:.4f}."
        )
        fidelity = w["objects"].get("object_detail_fidelity") or w["objects"]["provenance"].get(
            "object_detail_fidelity", {}
        )
        if fidelity:
            fields = fidelity["field_coverage"]
            orientation_match = w["objects"]["detection_global"].get(
                "orientation_detail_matches", 0
            )
            orientation_err = w["objects"]["detection_global"].get(
                "orientation_abs_error"
            )
            orientation_err_text = (
                f"{orientation_err:.4f}" if orientation_err is not None else "n/a"
            )
            lines.append(
                "Object detail fidelity: "
                f"score {fidelity['object_fidelity_score']:.4f}, "
                f"gap {fidelity['object_fidelity_gap']:.4f}; "
                f"anchor_world {fields['anchor_world']:.3f}, "
                f"orientation {fields['orientation']:.3f}, "
                f"extent_world {fields['extent_world']:.3f}, "
                f"depth {fields['depth']:.3f}, "
                f"relief {fields['relief']:.3f}, "
                f"lifetime {fields['lifetime_s']:.3f}, "
                f"cadence {fields['cadence_hz']:.3f}; "
                f"attachments {fidelity['attachment_counts']}, "
                f"temporal {fidelity['temporal_counts']}, "
                f"world_surface {fidelity['world_surface_count']}, "
                f"observer_attached {fidelity['observer_attached_count']}, "
                f"orientation match error {orientation_err_text} "
                f"over {orientation_match} matches."
            )
        topo = w["level"].get("plan_topology") or {}
        if topo:
            lines.append(
                "Plan topology: "
                f"present {topo.get('present')}, nodes {topo.get('nodes')}, "
                f"edges {topo.get('edges')}, tree {topo.get('tree_edges')}, "
                f"loops {topo.get('loops')}/{topo.get('loops_formula')}, "
                f"branches {topo.get('branches')}, levels {topo.get('levels')}, "
                f"components {topo.get('components')}, sky_nodes {topo.get('sky_nodes')}, "
                f"measured_nodes {topo.get('measured_nodes')}, "
                f"source_regions_match {topo.get('node_regions_match_closure')}, "
                f"route_match {topo.get('route_regions_match_nodes')}."
            )
        mat = (w.get("surface") or {}).get("material_evidence") or {}
        if mat:
            mg = mat.get("global") or {}
            alias = mat.get("aliasing") or {}
            clipping = mat.get("clipping") or {}
            leak = mat.get("observed_radiance_leak") or {}
            lines.append(
                "Material evidence: "
                f"detail {float(mg.get('detail_similarity', 0)):.4f}, "
                f"sharpness {float(mg.get('sharpness_similarity', 0)):.4f}, "
                f"orientation BC {float(mg.get('orientation_bc', 0)):.4f}, "
                f"form agreement {float(mg.get('material_form_agreement', 0)):.4f}, "
                f"plan form {mg.get('plan_material_form_matches')}/"
                f"{mg.get('plan_material_form_total')}; "
                f"hf_ratio {float(alias.get('hf_ratio', 0)):.3f} ok={alias.get('ok')}, "
                f"clip bright/dark "
                f"{float((clipping.get('render') or {}).get('bright_clip_fraction', 0)):.4f}/"
                f"{float((clipping.get('render') or {}).get('dark_clip_fraction', 0)):.4f} "
                f"ok={clipping.get('ok')}, radiance leak {leak.get('leak_count')} "
                f"ok={leak.get('ok')}."
            )
        obj_ev = (w.get("objects") or {}).get("object_evidence") or {}
        if obj_ev:
            op = obj_ev.get("placement") or {}
            oa = obj_ev.get("attachment") or {}
            os = obj_ev.get("observer_separation") or {}
            lines.append(
                "Object evidence: "
                f"matched slices {op.get('matched_render_slices')}, "
                f"P/R {float(op.get('precision', 0)):.4f}/{float(op.get('recall', 0)):.4f}, "
                f"anchor MAE {float(op.get('anchor_mae', 0)):.4f}, "
                f"attachments {oa.get('attachment_counts')}, "
                f"observer attached {oa.get('observer_attached_count')}, "
                f"separation {float(os.get('observer_layer_separation', 0)):.3f}, "
                f"surface leak {os.get('observer_surface_leak')}."
            )
        lines.append("")
    comparison = report.get("baseline_comparison") or {}
    if comparison:
        lines.append("## Baseline comparison (F0.2)")
        lines.append("")
        lines.append(
            "| world | axis | baseline | current | delta | gap closure |"
        )
        lines.append("|---|---|---|---|---|---|")
        for label in ("q2_rtx", "wolf3d"):
            rec = (comparison.get("worlds") or {}).get(label) or {}
            if not rec.get("available"):
                lines.append(f"| {label} | unavailable | - | - | - | - |")
                continue
            for axis in ("overall", "level", "surface", "objects"):
                axis_rec = rec.get(axis) or {}
                lines.append(
                    f"| {label} | {axis} | {float(axis_rec.get('baseline_score', 0)):.4f} | "
                    f"{float(axis_rec.get('current_score', 0)):.4f} | "
                    f"{float(axis_rec.get('delta', 0)):+.4f} | "
                    f"{float(axis_rec.get('gap_closure_fraction', 0)):.3f} |"
                )
            for comp, comp_rec in (rec.get("level", {}).get("components") or {}).items():
                lines.append(
                    f"| {label} | level.{comp} | "
                    f"{float(comp_rec.get('baseline_score', 0)):.4f} | "
                    f"{float(comp_rec.get('current_score', 0)):.4f} | "
                    f"{float(comp_rec.get('delta', 0)):+.4f} | "
                    f"{float(comp_rec.get('gap_closure_fraction', 0)):.3f} |"
                )
        lines.append("")
    heldout_report = report.get("heldout") or {}
    if heldout_report:
        lines.append("## Held-out truth (fit/test split)")
        lines.append("")
        lines.append(
            "| world | split digest | fit SSIM | held-out SSIM | held-out MAE | "
            "truth score | truth gap | in-fit gap | disjoint |"
        )
        lines.append("|---|---|---|---|---|---|---|---|---|")
        for label, block in (heldout_report.get("worlds") or {}).items():
            fit_mean = block.get("fit_mean") or {}
            hold_mean = block.get("holdout_mean") or {}
            lines.append(
                f"| {label} | `{str(block.get('split_digest', ''))[:12]}` | "
                f"{float(fit_mean.get('ssim', 0)):.4f} | "
                f"{float(hold_mean.get('ssim', 0)):.4f} | "
                f"{float(hold_mean.get('mae', 0)):.2f} | "
                f"{float(block.get('truth_score', 0)):.4f} | "
                f"{float(block.get('truth_gap', 0)):.4f} | "
                f"{float(block.get('in_fit_gap', 0)):.4f} | "
                f"{block.get('used_disjoint')} |"
            )
        lines.append("")
    lines.append("## Controls")
    lines.append("")
    lines.append(
        "| control | target/source | overall | level | surface | objects | margin vs matched |"
    )
    lines.append("|---|---|---|---|---|---|---|")
    for name, c in report["controls"]["video_swap"].items():
        matched = report["worlds"][c["target_world"]]["score"]["overall"]
        lines.append(
            f"| video_swap | {c['target_world']} / {c['source_world']} | {c['overall']:.4f} | "
            f"{c['level_score']['score']:.4f} | {c['surface_score']['score']:.4f} | "
            f"{c['object_score']['score']:.4f} | {matched - c['overall']:.4f} |"
        )
    for kind in ("frame_shuffle", "tile_shuffle", "static_source"):
        for label, c in report["controls"][kind].items():
            matched = report["worlds"][label]["score"]["overall"]
            lines.append(
                f"| {kind} | {label} | {c['overall']:.4f} | {c['level_score']['score']:.4f} | "
                f"{c['surface_score']['score']:.4f} | {c['object_score']['score']:.4f} | "
                f"{matched - c['overall']:.4f} |"
            )
    for label, c in report["controls"]["generic_closure"].items():
        matched = report["worlds"][label]["level_score"]["score"]
        lines.append(
            f"| generic_closure (level only) | {label} | {c['level_score']['score']:.4f} | "
            f"{c['level_score']['score']:.4f} | - | - | {matched - c['level_score']['score']:.4f} |"
        )
    lines.append("")
    lines.append("## Checks")
    lines.append("")
    for chk in report["checks"]:
        lines.append(
            f"- [{'ok' if chk['ok'] else 'FAIL'}] {chk['label']}"
            + (f" — {chk['detail']}" if chk["detail"] else "")
        )
    lines.append("")
    lines.append("## Evidence")
    lines.append("")
    lines.append(f"- JSON: `{report['evidence']['report']}`")
    lines.append(f"- summary: `{report['evidence']['summary']}`")
    for label, sheet in report["evidence"]["sheets"].items():
        if sheet:
            lines.append(f"- {label} surface sheet: `{sheet['path']}`")
    for label, sheet in (report["evidence"].get("material_sheets") or {}).items():
        if sheet:
            lines.append(f"- {label} material sheet: `{sheet['path']}`")
    for label, sheet in (report["evidence"].get("object_sheets") or {}).items():
        if sheet:
            lines.append(f"- {label} object sheet: `{sheet['path']}`")
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--q2", default=str(DEFAULT_Q2))
    parser.add_argument("--wolf", default=str(DEFAULT_WOLF))
    parser.add_argument("--q2-clip", default=str(DEFAULT_Q2_CLIP))
    parser.add_argument("--wolf-clip", default=str(DEFAULT_WOLF_CLIP))
    parser.add_argument("--out-dir", default=str(DEFAULT_OUT))
    parser.add_argument("--work-dir", default=str(DEFAULT_WORK))
    parser.add_argument("--report", default=None)
    parser.add_argument("--heldout", default=str(DEFAULT_HELDOUT))
    parser.add_argument("--no-sheets", action="store_true")
    args = parser.parse_args()

    t_start = time.perf_counter()
    out_dir = Path(args.out_dir)
    work_dir = Path(args.work_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    work_dir.mkdir(parents=True, exist_ok=True)
    report_path = Path(args.report) if args.report else out_dir / "source_fidelity.json"
    summary_path = out_dir / "summary.md"

    specs = [
        ("q2_rtx", Path(args.q2), Path(args.q2_clip)),
        ("wolf3d", Path(args.wolf), Path(args.wolf_clip)),
    ]
    inputs: dict[str, dict] = {}
    for label, bundle, clip in specs:
        inputs[label] = collect_inputs(label, bundle, clip, work_dir)

    world_data: dict[str, WorldData] = {}
    baseline: dict[str, dict] = {}
    for label, _bundle, _clip in specs:
        data = WorldData(label, inputs[label])
        world_data[label] = data
        baseline[label] = evaluate_world(data, no_sheets=args.no_sheets)

    t_controls = time.perf_counter()
    controls = evaluate_controls(world_data, baseline)
    controls_secs = time.perf_counter() - t_controls

    sheets: dict[str, dict | None] = {}
    material_sheets: dict[str, dict | None] = {}
    object_sheets: dict[str, dict | None] = {}
    for label, data in world_data.items():
        if args.no_sheets:
            sheets[label] = None
            material_sheets[label] = None
            object_sheets[label] = None
        else:
            sheets[label] = write_surface_sheet(data, baseline[label], out_dir)
            material_sheets[label] = write_material_sheet(data, baseline[label], out_dir)
            object_sheets[label] = write_object_sheet(data, baseline[label], out_dir)

    # Deterministic repeat of scoring on cached arrays.
    repeat_payload = {}
    for label in ("q2_rtx", "wolf3d"):
        data = world_data[label]
        level = level_metrics(data.world, data.diag, data.trace, data.chronology)
        so = score_world_surface_and_objects(
            data,
            data.source_metrics,
            data.region_frames,
            data.world,
            data.chronology,
            detection_mode="original",
        )
        combined = combine_scores(
            level,
            so["surface_scores"],
            so["form"]["agreement"],
            so["objects"]["scores"],
        )
        repeat_payload[label] = {
            "overall": combined["overall"],
            "level_score": combined["level"],
            "surface_score": combined["surface"],
            "object_score": combined["objects"],
        }
    repeat_digest = canonical_digest(clean(repeat_payload))
    first_payload = {}
    for label in ("q2_rtx", "wolf3d"):
        w = baseline[label]
        first_payload[label] = {
            "overall": w["score"]["overall"],
            "level_score": w["level_score"],
            "surface_score": w["surface_score"],
            "object_score": w["object_score"],
        }
    repeat_compare = canonical_digest(clean(first_payload)) == repeat_digest
    deterministic_ok = repeat_compare

    heldout_path = Path(args.heldout)
    heldout_data, heldout_sha, heldout_error = load_heldout_truth(heldout_path)
    heldout_report = (
        fold_heldout_truth(baseline, inputs, heldout_data, heldout_sha, heldout_path)
        if heldout_data is not None
        else {
            "schema": HELDOUT_COMPOSITE_SCHEMA,
            "path": str(heldout_path),
            "sha256": heldout_sha,
            "weights": dict(HELDOUT_WEIGHTS),
            "weights_digest": canonical_digest(HELDOUT_WEIGHTS),
            "worlds": {},
            "error": heldout_error,
        }
    )
    baseline_snapshot = load_baseline_snapshot(out_dir)
    baseline_comparison = build_baseline_comparison(baseline, baseline_snapshot)
    for label in ("q2_rtx", "wolf3d"):
        record = (baseline_comparison.get("worlds") or {}).get(label) or {}
        if record.get("available"):
            baseline[label]["level"]["baseline_gap_closure"] = {
                "overall": record["overall"],
                "level": record["level"],
                "surface": record["surface"],
                "objects": record["objects"],
            }

    # Report skeleton; checks need baseline+controls and evidence path.
    report = {
        "schema": SCHEMA,
        "harness": {
            "script": "scripts/source_fidelity_gate.py",
            "version": "1",
            "python": sys.version.split()[0],
            "numpy": np.__version__,
            "pillow": Image.__version__,
            "crop_box": list(CROP_BOX),
            "crop_size": [CROP_W, CROP_H],
            "warmup_frames": WARMUP_FRAMES,
            "source_chronology_stride": "max(1, len(source_frames)//len(chronology))",
            "no_log_parsing": True,
            "evidence_schema": EVIDENCE_SCHEMA,
        },
        "weights": WEIGHTS,
        "thresholds": THRESHOLDS,
        "weights_digest": weights_digest(),
        "worlds": baseline,
        "heldout": heldout_report,
        "controls": controls,
        "baseline_comparison": baseline_comparison,
        "determinism": {
            "ok": deterministic_ok,
            "cached_scoring_digest": repeat_digest,
            "repeat_digest": canonical_digest(clean(first_payload)),
            "method": "same scoring functions rerun on cached frame metrics/arrays",
        },
        "evidence": {
            "report": str(report_path),
            "summary": str(summary_path),
            "sheets": sheets,
            "material_sheets": material_sheets,
            "object_sheets": object_sheets,
        },
    }
    checks = build_checks(inputs, baseline, controls, baseline_comparison)
    checks.extend(
        build_heldout_checks(
            heldout_report, heldout_data, heldout_sha, heldout_error, inputs
        )
    )
    checks.append(
        {
            "label": "deterministic scoring repeat",
            "ok": deterministic_ok,
            "detail": f"digest={repeat_digest[:16]} repeat_match={deterministic_ok}",
        }
    )
    if not args.no_sheets:
        for label, sheet in sheets.items():
            checks.append(
                {
                    "label": f"{label}: source_vs_render_surface sheet written",
                    "ok": bool(sheet)
                    and Path(sheet["path"]).exists()
                    and Path(sheet["path"]).stat().st_size > 10_000,
                    "detail": f"{Path(sheet['path']).name} bytes={sheet['bytes']}"
                    if sheet
                    else "sheet not generated",
                }
            )
        for label, sheet in material_sheets.items():
            checks.append(
                {
                    "label": f"{label}: source_vs_render_materials sheet written",
                    "ok": bool(sheet)
                    and Path(sheet["path"]).exists()
                    and Path(sheet["path"]).stat().st_size > 10_000,
                    "detail": f"{Path(sheet['path']).name} bytes={sheet['bytes']} "
                    f"regions={(sheet or {}).get('regions')}"
                    if sheet
                    else "sheet not generated",
                }
            )
        for label, sheet in object_sheets.items():
            checks.append(
                {
                    "label": f"{label}: source_vs_render_objects sheet written",
                    "ok": bool(sheet)
                    and Path(sheet["path"]).exists()
                    and Path(sheet["path"]).stat().st_size > 10_000,
                    "detail": f"{Path(sheet['path']).name} bytes={sheet['bytes']} "
                    f"regions={(sheet or {}).get('regions')}"
                    if sheet
                    else "sheet not generated",
                }
            )
    # Add honest baseline gap check/report line (always records the gap).
    gaps = {label: baseline[label]["score"]["baseline_gap"] for label in baseline}
    checks.append(
        {
            "label": "honest baseline fidelity gap recorded",
            "ok": all(isinstance(v, float) and v >= 0.0 for v in gaps.values()),
            "detail": " ".join(f"{k} gap_to_ideal={v:.4f}" for k, v in gaps.items()),
        }
    )
    report["checks"] = checks
    report["pass"] = all(chk["ok"] for chk in checks)
    report["baseline_gap"] = gaps
    report["heldout_gap"] = {
        label: block["truth_gap"]
        for label, block in (heldout_report.get("worlds") or {}).items()
    }
    report["timing"] = {
        "total_s": round(time.perf_counter() - t_start, 3),
        "controls_s": round(controls_secs, 3),
        "world_internal": {
            label: baseline[label].get("timing_internal", {}) for label in baseline
        },
    }
    # Remove per-world internal timings from deterministic JSON? Keep timing
    # out of the hashed/deterministic report body (runtime is printed only).
    for label in baseline:
        baseline[label].pop("timing_internal", None)
    report.pop("timing", None)
    clean_report = clean(report)
    report_path.write_text(json.dumps(clean_report, indent=2, sort_keys=True) + "\n")
    summary_path.write_text(build_summary(clean_report))
    elapsed = time.perf_counter() - t_start

    # Concise stdout summary.
    print(f"source-fidelity gate: pass={clean_report['pass']} elapsed={elapsed:.2f}s")
    for label in ("q2_rtx", "wolf3d"):
        w = clean_report["worlds"][label]
        print(
            f"  {label}: overall={w['score']['overall']:.4f} gap={w['score']['baseline_gap']:.4f} "
            f"level={w['score']['level']['score']:.4f} "
            f"surface={w['score']['surface']['score']:.4f} "
            f"objects={w['score']['objects']['score']:.4f} "
            f"[{w['score']['level']['components']}]"
        )
        print(
            f"    surface={w['score']['surface']['components']} objects={w['score']['objects']['components']}"
        )
    print("  held-out truth (fit/test split):")
    for label, block in (clean_report.get("heldout", {}).get("worlds") or {}).items():
        print(
            f"    {label}: truth_score={block['truth_score']:.4f} "
            f"truth_gap={block['truth_gap']:.4f} "
            f"in_fit_gap={block.get('in_fit_gap', 0):.4f} "
            f"split={str(block.get('split_digest'))[:12]}"
        )
    print("  controls:")
    for kind in ("video_swap", "frame_shuffle", "tile_shuffle", "static_source"):
        for name, c in clean_report["controls"][kind].items():
            print(f"    {kind}/{name}: overall={c['overall']:.4f}")
    for label, c in clean_report["controls"]["generic_closure"].items():
        print(
            f"    generic_closure/{label}: level={c['level_score']['score']:.4f} "
            f"structural_failure={c['structural_failure']}"
        )
    print("  checks:")
    for chk in clean_report["checks"]:
        print(f"    [{'ok' if chk['ok'] else 'FAIL'}] {chk['label']} — {chk['detail']}")
    return 0 if clean_report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
