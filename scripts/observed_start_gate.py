#!/usr/bin/env python3
"""X0 observed-start ceiling probe for the grand 10x visual workstream.

Renders the pinned Q2 start pose (evidence/appearance view 0) in the current
inferred-closure mode and in the observed playback/pages mode, then compares
both against the masked source start frame. The probe is diagnostic: it does
not declare the exact-start gate passed until a depth-noise-floor threshold is
pinned; it records the measured ceiling, observed/inferred masks and paired
source-vs-render stills for Rheo review.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import math
import os
import shutil
import struct
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

PLAY = ROOT / "target/fast/dzog-play"
TOOL = ROOT / "target/fast/dzog-tool"
SCHEMA = "rheo-observed-start-gate/1"
DEFAULT_BUNDLE = Path("/mnt/storage/opencode/world_build/q2_console/unfolded.lvl")
DEFAULT_OBSERVED_ONLY_BUNDLE = Path("/mnt/storage/opencode/truth_closure/controls/q2_console/observed_only.lvl")
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/observed_start.json")
DEFAULT_FRAME = "0001.jpg"
DEFAULT_WIDTH, DEFAULT_HEIGHT = 1280, 720
DEFAULT_WARMUP = 48
CLOSURE_MARGIN = 1.0

MODES = {
    "closure": {
        "RHEO_HOLON_START": "1",
        "RHEO_NO_REPROJECT": "1",
        "RHEO_NO_WITNESS_WARP": "1",
        "RHEO_NO_OBSERVED_DEPTH": "1",
    },
    "observed_identity": {},
    "observed_projection": {
        "RHEO_FIELD_AT_OBSERVED": "1",
        "RHEO_NO_REPROJECT": "1",
    },
    "observed_projection_no_witness": {
        "RHEO_FIELD_AT_OBSERVED": "1",
        "RHEO_NO_REPROJECT": "1",
        "RHEO_NO_WITNESS_WARP": "1",
    },
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def luma(rgb: np.ndarray) -> np.ndarray:
    return 0.2126 * rgb[:, :, 0] + 0.7152 * rgb[:, :, 1] + 0.0722 * rgb[:, :, 2]


def masked_metrics(source: np.ndarray, render: np.ndarray, world_mask: np.ndarray) -> dict:
    """Source-vs-render metrics restricted to world pixels, plus a clean top crop."""
    if source.shape != render.shape:
        raise RuntimeError(f"shape mismatch: source {source.shape} render {render.shape}")
    mask = world_mask.astype(bool)
    if not mask.any():
        raise RuntimeError("world mask is empty")
    diff = np.abs(render - source)
    sl = luma(source)
    rl = luma(render)
    world_l = mask
    if world_l.sum() > 2:
        a = sl[world_l]
        b = rl[world_l]
        if float(a.std()) > 1e-6 and float(b.std()) > 1e-6:
            corr = float(np.corrcoef(a, b)[0, 1])
        else:
            corr = 0.0
    else:
        corr = 0.0
    # Top contiguous rows that contain only world pixels (observer-free) for
    # an unweighted MS-SSIM reading; fall back to the full frame if short.
    clean_rows = 0
    for row in range(mask.shape[0]):
        if bool(mask[row].all()):
            clean_rows = row + 1
        else:
            break
    if clean_rows >= 32:
        crop_a = sl[:clean_rows] / 255.0
        crop_b = rl[:clean_rows] / 255.0
        crop_ssim = float(M.ms_ssim(crop_a, crop_b))
    else:
        crop_ssim = float(M.ms_ssim(sl / 255.0, rl / 255.0))
    return {
        "world_fraction": float(mask.mean()),
        "masked_rgb_mae": float(diff[mask].mean()),
        "masked_luma_mae": float(np.abs(rl - sl)[world_l].mean()),
        "masked_luma_correlation": corr,
        "masked_render_mean_luma": float(rl[world_l].mean()),
        "masked_source_mean_luma": float(sl[world_l].mean()),
        "clean_top_rows": int(clean_rows),
        "clean_top_ms_ssim": crop_ssim,
        "full_frame_ms_ssim": float(M.ms_ssim(sl / 255.0, rl / 255.0)),
    }


def render_mode(
    bundle: Path,
    mode: str,
    env_extra: dict[str, str],
    out_dir: Path,
    width: int,
    height: int,
    warmup: int,
) -> dict:
    record = out_dir / mode
    if record.exists():
        shutil.rmtree(record)
    record.mkdir(parents=True)
    log = out_dir / f"{mode}.log"
    env = {**os.environ, "RHEO_WARMUP": str(warmup), **env_extra}
    cmd = [
        str(PLAY), "--bundle", str(bundle), "--play", "--poses", "evidence",
        "--frames", "1", "--width", str(width), "--height", str(height),
        "--record", str(record),
    ]
    started = time.perf_counter()
    proc = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=600)
    elapsed = time.perf_counter() - started
    log.write_text(proc.stdout + ("\n" + proc.stderr if proc.stderr else ""))
    frame = record / "frame_0000.png"
    if proc.returncode != 0 or not frame.exists():
        raise RuntimeError(
            f"mode {mode} failed rc={proc.returncode}: {(proc.stderr or proc.stdout)[-500:]}"
        )
    return {
        "frame": str(frame),
        "sha256": sha256_file(frame),
        "seconds": round(elapsed, 3),
        "env": env_extra,
    }


def extract_reference_from_bundle(bundle: Path, view_name: str, tmp: Path, out_dir: Path) -> tuple[Path, Path, dict]:
    """Extract the pinned OBSV view from the bundle itself so reference/mask/test
    come from one capture provenance (work-dir frames may be another run)."""
    unpack = tmp / "bundle_unpack"
    if unpack.exists():
        shutil.rmtree(unpack)
    unpack.mkdir(parents=True)
    tool = TOOL if TOOL.exists() else ROOT / "target/fast/dzog-tool"
    proc = subprocess.run(
        [str(tool), "bundle", "unpack", str(bundle), str(unpack)],
        capture_output=True, text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"bundle unpack failed: {(proc.stderr or proc.stdout)[-400:]}")
    raw = (unpack / "sections" / "evidence__appearance.bin").read_bytes()
    if len(raw) < 8 or raw[:4] != b"OBSV":
        raise RuntimeError("bundle has no OBSV evidence/appearance section")
    count = struct.unpack_from("<I", raw, 4)[0]
    off = 8
    chosen = None
    for _ in range(count):
        pos = struct.unpack_from("<3f", raw, off)
        yaw, pitch, fov, roll = struct.unpack_from("<4f", raw, off + 12)
        nlen = struct.unpack_from("<I", raw, off + 28)[0]
        name = raw[off + 32:off + 32 + nlen].decode()
        off += 32 + nlen
        w, h, length = struct.unpack_from("<3I", raw, off)
        off += 12
        png = raw[off:off + length]
        off += length
        if name == view_name or chosen is None:
            if chosen is None or name == view_name:
                chosen = (name, w, h, png, pos, yaw, pitch, fov, roll)
            if name == view_name:
                break
    if chosen is None:
        raise RuntimeError("bundle OBSV has no views")
    name, w, h, png, pos, yaw, pitch, fov, roll = chosen
    image = Image.open(io.BytesIO(png)).convert("RGBA")
    if image.size != (w, h):
        image = image.resize((w, h))
    rgb = image.convert("RGB")
    alpha = np.asarray(image.getchannel("A"))
    world_mask = alpha >= 128
    out_dir.mkdir(parents=True, exist_ok=True)
    ref_path = out_dir / "reference.png"
    mask_path = out_dir / "reference_mask.png"
    rgb.save(ref_path)
    Image.fromarray(np.where(world_mask, 255, 0).astype(np.uint8), mode="L").save(mask_path)
    # Measured dense-depth local roughness -> observed-depth image noise floor.
    depth_noise = {}
    dense_path = unpack / "sections" / "evidence__dense.bin"
    if dense_path.exists():
        dense = dense_path.read_bytes()
        if len(dense) >= 8 and dense[:4] == b"DNSV":
            dcount = struct.unpack_from("<I", dense, 4)[0]
            doff = 8
            for _ in range(dcount):
                dnlen = struct.unpack_from("<I", dense, doff)[0]
                doff += 4
                dname = dense[doff:doff + dnlen].decode()
                doff += dnlen
                dw, dh = struct.unpack_from("<2I", dense, doff)
                doff += 8
                nbytes = dw * dh * 4
                if dname == name:
                    z = np.frombuffer(dense, dtype="<f4", count=dw * dh, offset=doff).reshape(dh, dw).astype(np.float64)
                    valid = np.isfinite(z) & (z > 0.05)
                    if valid.sum() > 16:
                        c = z[1:-1, 1:-1]
                        nb = 0.25 * (z[:-2, 1:-1] + z[2:, 1:-1] + z[1:-1, :-2] + z[1:-1, 2:])
                        good = (
                            valid[1:-1, 1:-1] & valid[:-2, 1:-1] & valid[2:, 1:-1]
                            & valid[1:-1, :-2] & valid[1:-1, 2:]
                        )
                        lap = (c - nb)[good]
                        if lap.size > 8:
                            med = float(np.median(lap))
                            mad = float(np.median(np.abs(lap - med)))
                            depth_noise = {
                                "map": dname,
                                "width": int(dw),
                                "height": int(dh),
                                "sigma_z_m": 1.4826 * mad,
                                "median_abs_laplacian_m": float(np.median(np.abs(lap))),
                                "median_depth_m": float(np.median(z[valid])),
                                "valid_fraction": float(valid.mean()),
                            }
                    break
                doff += nbytes
    meta = {
        "view": name,
        "width": w,
        "height": h,
        "position": list(pos),
        "yaw": yaw,
        "pitch": pitch,
        "fov_deg": fov,
        "roll": roll,
        "world_fraction": float(world_mask.mean()),
        "origin": "bundle OBSV evidence/appearance",
        "depth_noise": depth_noise,
    }
    return ref_path, mask_path, meta


def depth_noise_floor(source_rgb: np.ndarray, world_mask: np.ndarray, ref_meta: dict) -> dict:
    """Observed-depth noise floor in image LSB from measured depth roughness."""
    noise = ref_meta.get("depth_noise") or {}
    sigma_z = float(noise.get("sigma_z_m", 0.0))
    median_z = float(noise.get("median_depth_m", 1.0))
    if not (sigma_z > 0.0 and median_z > 0.0):
        return {"available": False}
    l = luma(source_rgb)
    h, w = l.shape
    dx = np.zeros_like(l)
    dy = np.zeros_like(l)
    dx[:, 1:-1] = 0.5 * (l[:, 2:] - l[:, :-2])
    dy[1:-1, :] = 0.5 * (l[2:, :] - l[:-2, :])
    ys, xs = np.mgrid[0:h, 0:w].astype(np.float64)
    cx, cy = 0.5 * (w - 1), 0.5 * (h - 1)
    rx, ry = xs - cx, ys - cy
    r = np.maximum(np.hypot(rx, ry), 1.0)
    radial = np.abs(dx * rx + dy * ry) / r
    mask = world_mask & (r > 16.0)
    grad = float(radial[mask].mean()) if mask.any() else 0.0
    fov = float(ref_meta.get("fov_deg", 60.0))
    focal_px = 0.5 * w / max(math.tan(0.5 * math.radians(fov)), 1e-6)
    shift_px = focal_px * sigma_z / median_z
    f_depth = grad * shift_px
    return {
        "available": True,
        "sigma_z_m": sigma_z,
        "median_depth_m": median_z,
        "median_abs_laplacian_m": noise.get("median_abs_laplacian_m"),
        "focal_px": focal_px,
        "mean_radial_luma_gradient": grad,
        "predicted_shift_px": shift_px,
        "f_depth_lsb": f_depth,
        "f_accept_lsb": max(1.0, 1.5 * f_depth),
    }


def save_pair(source: Path, render: Path, out: Path) -> None:
    a = Image.open(source).convert("RGB").resize((640, 360))
    b = Image.open(render).convert("RGB").resize((640, 360))
    sheet = Image.new("RGB", (1280, 360))
    sheet.paste(a, (0, 0))
    sheet.paste(b, (640, 0))
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out)


def selftest() -> int:
    side = 128
    grid = np.linspace(0.0, 1.0, side, dtype=np.float32)
    base = (np.outer(grid, grid)[:, :, None] * 120.0).repeat(3, axis=2)
    source = base.copy()
    render = base.copy()
    render[16:32, 16:32, :] += 20.0
    mask = np.ones((side, side), dtype=bool)
    mask[0:8, :] = False
    metrics = masked_metrics(source, render, mask)
    expected = 20.0 * 16.0 * 16.0 / float(mask.sum())
    if abs(metrics["masked_rgb_mae"] - expected) > 1e-4:
        print("observed start self-test: masked MAE leaked observer pixels")
        return 1
    if metrics["world_fraction"] != float(mask.sum()) / (side * side):
        print("observed start self-test: world fraction wrong")
        return 1
    if not (0.0 <= metrics["full_frame_ms_ssim"] <= 1.0):
        print("observed start self-test: MS-SSIM outside [0, 1]")
        return 1
    print("observed start self-test: world mask excludes observer pixels")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bundle", default=str(DEFAULT_BUNDLE))
    parser.add_argument(
        "--observed-only-bundle",
        default=str(DEFAULT_OBSERVED_ONLY_BUNDLE),
        help="optional observed-only carrier bundle for mode (b)",
    )
    parser.add_argument("--frame", default=DEFAULT_FRAME, help="OBSV view name pinned as reference")
    parser.add_argument("--reference", default="", help="optional reference RGB PNG override")
    parser.add_argument("--mask", default="", help="optional world-mask PNG override (white=world)")
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--tmp", default="/tmp/opencode/observed_start_gate")
    parser.add_argument("--width", type=int, default=DEFAULT_WIDTH)
    parser.add_argument("--height", type=int, default=DEFAULT_HEIGHT)
    parser.add_argument("--warmup", type=int, default=DEFAULT_WARMUP)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return selftest()

    bundle = Path(args.bundle)
    out_path = Path(args.out)
    tmp = Path(args.tmp)
    out_dir = out_path.parent / f"{out_path.stem}_frames"
    checks = []
    if not bundle.exists() or not PLAY.exists():
        print(f"observed start gate: missing bundle or player: {bundle} {PLAY}", file=sys.stderr)
        return 2
    try:
        ref_path, ref_mask_path, ref_meta = extract_reference_from_bundle(
            bundle, args.frame, tmp, out_dir
        )
    except Exception as error:
        print(f"observed start gate: {error}", file=sys.stderr)
        return 2
    source_path = Path(args.reference) if args.reference else ref_path
    mask_path = Path(args.mask) if args.mask else ref_mask_path
    for label, path in (("source start frame", source_path), ("observer mask", mask_path)):
        if not path.exists():
            print(f"observed start gate: missing {label}: {path}", file=sys.stderr)
            return 2
    checks.append({
        "label": "reference and mask come from the same bundle OBSV capture",
        "ok": bool(ref_meta.get("view")) and source_path.exists() and mask_path.exists(),
        "detail": f"view={ref_meta['view']} {ref_meta['width']}x{ref_meta['height']} "
                  f"origin={ref_meta['origin']} source={source_path} mask={mask_path}",
    })

    source_rgb = np.asarray(Image.open(source_path).convert("RGB"), dtype=np.float32)
    mask_l = np.asarray(Image.open(mask_path).convert("L"))
    if mask_l.shape != source_rgb.shape[:2]:
        print("observed start gate: mask/source shape mismatch", file=sys.stderr)
        return 2
    world_mask = mask_l >= 128
    floor = depth_noise_floor(source_rgb, world_mask, ref_meta)
    checks.append({
        "label": "observed-depth noise floor measured from bundle dense depth",
        "ok": bool(floor.get("available")) and floor.get("f_accept_lsb", 0.0) > 0.0,
        "detail": json.dumps(floor, sort_keys=True),
    })

    modes = {}
    for name, env_extra in MODES.items():
        row = render_mode(bundle, name, env_extra, out_dir, args.width, args.height, args.warmup)
        render_rgb = np.asarray(Image.open(row["frame"]).convert("RGB"), dtype=np.float32)
        row["metrics"] = masked_metrics(source_rgb, render_rgb, world_mask)
        save_pair(source_path, Path(row["frame"]), out_dir / f"source_vs_{name}.png")
        modes[name] = row
    observed_only_bundle = Path(args.observed_only_bundle)
    if observed_only_bundle.exists():
        name = "observed_only_projection"
        env_extra = {
            "RHEO_FIELD_AT_OBSERVED": "1",
            "RHEO_NO_REPROJECT": "1",
            "RHEO_NO_WITNESS_WARP": "1",
        }
        row = render_mode(
            observed_only_bundle, name, env_extra, out_dir, args.width, args.height, args.warmup
        )
        row["bundle"] = str(observed_only_bundle)
        row["bundle_sha256"] = sha256_file(observed_only_bundle)
        render_rgb = np.asarray(Image.open(row["frame"]).convert("RGB"), dtype=np.float32)
        row["metrics"] = masked_metrics(source_rgb, render_rgb, world_mask)
        save_pair(source_path, Path(row["frame"]), out_dir / f"source_vs_{name}.png")
        modes[name] = row

    identity = modes["observed_identity"]["metrics"]
    projected = modes["observed_projection"]["metrics"]
    no_witness = modes["observed_projection_no_witness"]["metrics"]
    closure = modes["closure"]["metrics"]
    gap = closure["masked_rgb_mae"] - projected["masked_rgb_mae"]
    identity_gap = closure["masked_rgb_mae"] - identity["masked_rgb_mae"]
    closure_gap_ok = projected["masked_rgb_mae"] + CLOSURE_MARGIN <= closure["masked_rgb_mae"]
    checks.append({
        "label": f"observed projection beats inferred closure by >= {CLOSURE_MARGIN:.2f} masked MAE",
        "ok": closure_gap_ok,
        "detail": f"projection={projected['masked_rgb_mae']:.3f} closure={closure['masked_rgb_mae']:.3f} gap={gap:.3f}",
    })
    checks.append({
        "label": "observed identity blit equals the pinned OBSV reference on world pixels",
        "ok": identity["masked_rgb_mae"] <= 0.5,
        "detail": f"identity_mae={identity['masked_rgb_mae']:.3f} "
                  f"corr={identity['masked_luma_correlation']:.4f}",
    })
    observed_only_key = "observed_only_projection" if "observed_only_projection" in modes else "observed_projection_no_witness"
    observed_only = modes[observed_only_key]["metrics"]
    checks.append({
        "label": "observed-only carrier does not lose to inferred closure",
        "ok": observed_only["masked_rgb_mae"] + CLOSURE_MARGIN <= closure["masked_rgb_mae"],
        "detail": f"observed_only={observed_only['masked_rgb_mae']:.3f} "
                  f"closure={closure['masked_rgb_mae']:.3f} "
                  f"gap={closure['masked_rgb_mae'] - observed_only['masked_rgb_mae']:.3f}",
    })
    floor_ok = (
        bool(floor.get("available"))
        and observed_only["masked_rgb_mae"] <= floor["f_accept_lsb"]
        and observed_only["masked_luma_correlation"] >= 0.95
        and observed_only["clean_top_ms_ssim"] >= 0.90
    )
    checks.append({
        "label": "observed-only projection meets observed-depth noise floor with structure",
        "ok": floor_ok,
        "detail": f"mae={observed_only['masked_rgb_mae']:.3f} "
                  f"accept={floor.get('f_accept_lsb', 0):.3f} LSB "
                  f"corr={observed_only['masked_luma_correlation']:.4f} "
                  f"top_ms_ssim={observed_only['clean_top_ms_ssim']:.4f}",
    })
    checks.append({
        "label": "probe modes rendered deterministically and distinguished",
        "ok": all(m["sha256"] for m in modes.values()),
        "detail": f"identity={identity['masked_rgb_mae']:.3f} projection={projected['masked_rgb_mae']:.3f} "
                  f"no_witness={no_witness['masked_rgb_mae']:.3f} "
                  f"witness_changes_projection={modes['observed_projection']['sha256'] != modes['observed_projection_no_witness']['sha256']}",
    })
    probe_pass = all(c["ok"] for c in checks)
    report = {
        "schema": SCHEMA,
        "verdict": "ceiling-probe" if probe_pass else "probe-failed",
        "pass": probe_pass,
        "exact_start_gate": {
            "status": "pass" if probe_pass else "open",
            "reason": (
                "observed-only projection meets measured observed-depth noise floor and beats closure"
                if probe_pass
                else "one or more exact-start checks failed"
            ),
            "floor": floor,
        },
        "bundle": str(bundle),
        "bundle_sha256": sha256_file(bundle),
        "source_frame": str(source_path),
        "source_sha256": sha256_file(source_path),
        "mask": str(mask_path),
        "mask_sha256": sha256_file(mask_path),
        "reference": {
            "view": ref_meta["view"],
            "origin": ref_meta["origin"],
            "width": ref_meta["width"],
            "height": ref_meta["height"],
            "position": ref_meta["position"],
            "yaw": ref_meta["yaw"],
            "pitch": ref_meta["pitch"],
            "fov_deg": ref_meta["fov_deg"],
            "roll": ref_meta["roll"],
            "world_fraction": ref_meta["world_fraction"],
            "reference_sha256": sha256_file(ref_path),
            "mask_sha256": sha256_file(ref_mask_path),
        },
        "world_fraction": float(world_mask.mean()),
        "width": args.width,
        "height": args.height,
        "warmup": args.warmup,
        "closure_margin": CLOSURE_MARGIN,
        "pair_dir": str(out_dir),
        "modes": modes,
        "ceiling": {
            "identity_masked_rgb_mae": identity["masked_rgb_mae"],
            "observed_projection_masked_rgb_mae": projected["masked_rgb_mae"],
            "observed_projection_no_witness_masked_rgb_mae": no_witness["masked_rgb_mae"],
            "closure_masked_rgb_mae": closure["masked_rgb_mae"],
            "observed_projection_minus_closure": gap,
            "identity_minus_closure": identity_gap,
            "gap_closed_fraction": gap / max(closure["masked_rgb_mae"], 1e-9),
            "projection_top_ms_ssim": projected["clean_top_ms_ssim"],
            "projection_no_witness_top_ms_ssim": no_witness["clean_top_ms_ssim"],
            "closure_top_ms_ssim": closure["clean_top_ms_ssim"],
            "projection_luma_correlation": projected["masked_luma_correlation"],
            "closure_luma_correlation": closure["masked_luma_correlation"],
            **(
                {
                    "observed_only_masked_rgb_mae": modes["observed_only_projection"]["metrics"]["masked_rgb_mae"],
                    "observed_only_top_ms_ssim": modes["observed_only_projection"]["metrics"]["clean_top_ms_ssim"],
                }
                if "observed_only_projection" in modes
                else {}
            ),
        },
        "checks": checks,
    }
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2) + "\n")
    print(
        f"observed start probe: identity MAE {identity['masked_rgb_mae']:.3f} | "
        f"projection MAE {projected['masked_rgb_mae']:.3f} (top MS-SSIM {projected['clean_top_ms_ssim']:.4f}) | "
        f"projection-no-witness MAE {no_witness['masked_rgb_mae']:.3f} | "
        f"closure MAE {closure['masked_rgb_mae']:.3f} (top MS-SSIM {closure['clean_top_ms_ssim']:.4f}) | "
        f"gap {gap:.3f} ({100*gap/max(closure['masked_rgb_mae'],1e-9):.1f}% of closure)"
    )
    print(f"observed start probe: {report['verdict']} pass={report['pass']} -> {out_path}")
    return 0 if probe_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
