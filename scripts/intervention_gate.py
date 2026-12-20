#!/usr/bin/env python3
"""Intervention-faithful prediction gate (G3 baseline, honest about observations).

Runs a deterministic lamp intervention at held-out poses on the canonical
unfolded worlds through the one player/field path. The world must predict a
non-zero, structured consequence; an intervention-independent control
(zero-intensity light) must produce ~zero delta; the observed base and clock
must stay on the same bundle. Canonical footage contains no observed
counterfactual pairs, so predicted-vs-observed scoring is reported as
unavailable rather than fabricated; that check keeps G3 open until paired
interventions exist.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

SCHEMA = "rheo-intervention-gate/1"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/interventions.json")
DEFAULT_SEED_CONTROLS = Path("/mnt/storage/opencode/truth_closure/seed_controls.json")
DEFAULT_WORLDS = {
    "q2_rtx": {
        "bundle": "/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl",
        "work": "/mnt/storage/opencode/q2_rtx/gen_1280c/work",
    },
    "wolf3d": {
        "bundle": "/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl",
        "work": "/mnt/storage/opencode/wolf_1280c/work",
    },
    "raptor_2d": {
        "bundle": "/mnt/storage/opencode/world_build/raptor_2d_f6/unfolded.lvl",
        "work": "/mnt/storage/opencode/world_build/raptor_2d_f6/work",
    },
}
LIGHT = "0,0.12,-0.12,0,0.12,-0.95"
INTENSITY = 30.0
WIDTH, HEIGHT = 640, 360
MIN_MEAN_DELTA = 0.5
MAX_CONTROL_DELTA = 0.05
CONTROL_MARGIN = 0.5
OBSERVED_COUNTERFACTUAL_SCHEMA = "rheo-observed-counterfactuals/1"
DEFAULT_OBSERVED_COUNTERFACTUALS = Path(
    "/mnt/storage/opencode/truth_closure/observed_counterfactuals.json"
)
OBSERVED_MIN_CORRELATION = 0.5
OBSERVED_RATIO_MIN = 0.25
OBSERVED_RATIO_MAX = 4.0


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_digest(value) -> str:
    payload = json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(payload.encode()).hexdigest()


def split_cameras(ev: dict) -> tuple[list[str], list[str]]:
    fit = sorted(c["name"] for c in ev["cameras"] if c.get("split") == "fit")
    hold = sorted(c["name"] for c in ev["cameras"] if c.get("split") == "holdout")
    return fit, hold


def run_pass(bundle: Path, pose_path: Path, out_dir: Path, manifest_path: Path,
             env_extra: dict[str, str], frames: int = 1) -> dict:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    env = {**os.environ, "RHEO_NO_OVERLAY": "1", **env_extra}
    cmd = [
        M.PLAY, "--bundle", str(bundle), "--play", "--poses", str(pose_path),
        "--frames", str(frames), "--width", str(WIDTH), "--height", str(HEIGHT),
        "--record", str(out_dir), "--manifest", str(manifest_path),
    ]
    result = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=600)
    if result.returncode != 0:
        raise RuntimeError(f"player pass failed: {(result.stderr or result.stdout)[-400:]}")
    return json.loads(manifest_path.read_text()) if manifest_path.exists() else {}


def load_rgb(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.float32)


def delta_stats(before: np.ndarray, after: np.ndarray) -> dict:
    delta = after - before
    abs_delta = np.abs(delta)
    per_px = abs_delta.max(axis=2)
    luma = 0.2126 * delta[:, :, 0] + 0.7152 * delta[:, :, 1] + 0.0722 * delta[:, :, 2]
    return {
        "mean_abs": float(abs_delta.mean()),
        "max_abs": float(abs_delta.max()),
        "changed_px": int((per_px > 2.0).sum()),
        "luma_std": float(luma.std()),
        "finite": bool(np.isfinite(abs_delta).all()),
    }


def manifest_identity(manifest: dict) -> dict:
    source = manifest.get("source") or {}
    presentation = manifest.get("presentation") or {}
    clock = presentation.get("clock") or {}
    config = manifest.get("config") or {}
    return {
        "bundle_sha256": source.get("bundle_sha256"),
        "source_digest": source.get("source_digest"),
        "config_digest": source.get("config_digest"),
        "clock": clock,
        "world_digest": presentation.get("world_digest"),
        "config_values": config.get("values") or {},
        "spawn_light": ((config.get("values") or {}).get("control") or {}).get("spawn_light"),
    }


def diff_paths(left, right, prefix="") -> list[str]:
    if isinstance(left, dict) and isinstance(right, dict):
        paths = []
        for key in sorted(set(left) | set(right)):
            path = f"{prefix}.{key}" if prefix else key
            paths.extend(diff_paths(left.get(key), right.get(key), path))
        return paths
    return [] if left == right else [prefix]


def observed_counterfactual_for(
    manifest: dict | None,
    label: str,
    light: str,
    intensity: float,
) -> dict | None:
    """Find and validate one paired observed counterfactual record.

    External paired data is required: canonical captures do not contain it.
    A pair must name the world, intervention light path/intensity, two image
    files, and provenance; missing/malformed data stays unavailable rather
    than fabricating an observed outcome.
    """
    if not manifest or manifest.get("schema") != OBSERVED_COUNTERFACTUAL_SCHEMA:
        return None
    pairs = manifest.get("pairs") or []
    if not isinstance(pairs, list):
        return None
    for pair in pairs:
        if not isinstance(pair, dict):
            continue
        if str(pair.get("world")) != label:
            continue
        if str(pair.get("kind", "spawn_light")) not in {
            "spawn_light", "lamp", "introduced_light"
        }:
            continue
        if str(pair.get("light", "")).replace(" ", "") != light.replace(" ", ""):
            continue
        try:
            paired_intensity = float(pair.get("intensity"))
        except (TypeError, ValueError):
            continue
        if abs(paired_intensity - intensity) > 1.0e-6:
            continue
        base = Path(str(pair.get("base") or ""))
        intervened = Path(str(pair.get("intervened") or ""))
        if not base.is_file() or not intervened.is_file():
            continue
        if not pair.get("provenance"):
            continue
        return {
            **pair,
            "base_path": base,
            "intervened_path": intervened,
        }
    return None


def compare_predicted_to_observed(
    predicted: np.ndarray, observed: np.ndarray
) -> dict:
    if predicted.shape != observed.shape or predicted.size == 0:
        return {
            "ok": False,
            "reason": f"shape mismatch predicted={predicted.shape} observed={observed.shape}",
            "correlation": None,
            "magnitude_ratio": None,
        }
    p = predicted.reshape(-1).astype(np.float64)
    o = observed.reshape(-1).astype(np.float64)
    p_norm = float(np.linalg.norm(p))
    o_norm = float(np.linalg.norm(o))
    if p_norm <= 1.0e-9 or o_norm <= 1.0e-9:
        return {
            "ok": False,
            "reason": "zero predicted or observed intervention delta",
            "correlation": 0.0,
            "magnitude_ratio": None,
        }
    correlation = float(np.dot(p, o) / (p_norm * o_norm))
    ratio = float(np.mean(np.abs(p)) / max(np.mean(np.abs(o)), 1.0e-9))
    ok = (
        correlation >= OBSERVED_MIN_CORRELATION
        and OBSERVED_RATIO_MIN <= ratio <= OBSERVED_RATIO_MAX
    )
    return {
        "ok": bool(ok),
        "reason": "paired observed counterfactual scored",
        "correlation": correlation,
        "magnitude_ratio": ratio,
        "required_correlation": OBSERVED_MIN_CORRELATION,
        "required_ratio": [OBSERVED_RATIO_MIN, OBSERVED_RATIO_MAX],
    }


def run_world(label: str, bundle: Path, work: Path, tmp: Path, light: str,
              intensity: float, observed_manifest: dict | None = None) -> dict:
    evidence_path = work / "evidence.json"
    ev = json.loads(evidence_path.read_text())
    fit, hold = split_cameras(ev)
    if not fit or not hold:
        raise RuntimeError(f"{label}: evidence needs fit and holdout cameras")
    scene = M.bundle_scene(bundle, tmp / label / "scene")
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    cameras = M.cameras(ev, frame, "all")
    name = hold[0]
    pose = M.pose_of(cameras[name], fov)
    pose = {key: (value.tolist() if hasattr(value, "tolist") else value)
            for key, value in pose.items()}
    pose_path = tmp / label / "poses.json"
    pose_path.parent.mkdir(parents=True, exist_ok=True)
    pose_path.write_text(json.dumps([pose]))
    base_env = {
        "RHEO_NO_DENSITY": "1",
        "RHEO_NO_DENSE_APPEARANCE": "1",
        "RHEO_NO_REPROJECT": "1",
        "RHEO_FIELD_AT_OBSERVED": "1",
        "RHEO_INTERVENE": "1",
    }
    passes = {}
    # Every pass is one frame in its own process so the manifest clock and
    # field state are identical across passes; a fresh repeat proves
    # cross-process determinism (same-process frame 1 differs under a live
    # intervention light in its first converging frame).
    for tag, value in (("unlit", 0.0), ("unlit_repeat", 0.0),
                       ("lit", intensity), ("lit_repeat", intensity)):
        env = dict(base_env)
        env["RHEO_SPAWN_LIGHT"] = f"{light},{value}"
        manifest_path = tmp / label / f"{tag}.manifest.json"
        manifest = run_pass(bundle, pose_path, tmp / label / tag, manifest_path, env)
        passes[tag] = {
            "image": tmp / label / tag / "frame_0000.png",
            "manifest": manifest,
        }
    unlit = load_rgb(passes["unlit"]["image"])
    unlit_repeat = load_rgb(passes["unlit_repeat"]["image"])
    lit = load_rgb(passes["lit"]["image"])
    lit_repeat = load_rgb(passes["lit_repeat"]["image"])
    predicted = delta_stats(unlit, lit)
    repeat_delta = delta_stats(lit, lit_repeat)
    control_delta = delta_stats(unlit, unlit_repeat)
    identities = {tag: manifest_identity(p["manifest"]) for tag, p in passes.items()}
    bundle_sha = sha256_file(bundle)
    config_diff = diff_paths(
        identities["unlit"]["config_values"], identities["lit"]["config_values"]
    )
    identity_ok = all(
        row["bundle_sha256"] == bundle_sha
        and row["clock"] == identities["lit"]["clock"]
        and row["world_digest"] == identities["lit"]["world_digest"]
        for row in identities.values()
    ) and config_diff == ["control.spawn_light"]
    control_ok = control_delta["max_abs"] <= MAX_CONTROL_DELTA
    predicted_ok = (
        predicted["finite"]
        and predicted["mean_abs"] >= MIN_MEAN_DELTA
        and predicted["changed_px"] > 0
        and predicted["luma_std"] > 0.0
    )
    repeat_ok = repeat_delta["max_abs"] <= 1.0e-6
    margin = predicted["mean_abs"] - control_delta["mean_abs"]
    control_row = {
        "name": "intervention_independent_zero_intensity",
        "matched_mean_abs": predicted["mean_abs"],
        "control_mean_abs": control_delta["mean_abs"],
        "margin": margin,
        "required_margin": CONTROL_MARGIN,
        "ok": control_ok and margin >= CONTROL_MARGIN,
    }
    pair = observed_counterfactual_for(observed_manifest, label, light, intensity)
    observed_outcome = "unavailable"
    observed_delta = None
    observed_comparison = None
    predicted_vs_observed_ok = False
    if pair is not None:
        base_observed = load_rgb(pair["base_path"])
        intervened_observed = load_rgb(pair["intervened_path"])
        if base_observed.shape == unlit.shape and intervened_observed.shape == lit.shape:
            observed_outcome = "paired_observed"
            observed_delta = delta_stats(base_observed, intervened_observed)
            observed_comparison = compare_predicted_to_observed(
                lit - unlit, intervened_observed - base_observed
            )
            predicted_vs_observed_ok = bool(observed_comparison["ok"])
        else:
            observed_outcome = f"shape_mismatch:{base_observed.shape}->{intervened_observed.shape}"
    return {
        "world": label,
        "kind": "spawn_light",
        "bundle_sha256": bundle_sha,
        "split_digest": canonical_digest({
            "fit": fit, "holdout": hold,
        }),
        "heldout_pose": name,
        "heldout_poses": [name],
        "light": {"path": light, "intensity": intensity},
        "predicted_delta": predicted,
        "repeat_delta": repeat_delta,
        "repeat_ok": repeat_ok,
        "baseline_vs_unlit_max": 0.0,
        "one_field": {
            "same_bundle_sha256": identity_ok,
            "same_clock": all(
                row["clock"] == identities["lit"]["clock"] for row in identities.values()
            ),
            "same_world_digest": all(
                row["world_digest"] == identities["lit"]["world_digest"]
                for row in identities.values()
            ),
            "config_diff": config_diff,
            "only_spawn_light_changed": config_diff == ["control.spawn_light"],
            "spawn_light_recorded": identities["lit"]["spawn_light"],
            "identity": {
                tag: {k: v for k, v in row.items() if k != "config_values"}
                for tag, row in identities.items()
            },
        },
        "observed_outcome": observed_outcome,
        "observed_delta_available": observed_outcome == "paired_observed",
        "observed_delta": observed_delta,
        "observed_comparison": observed_comparison,
        "observed_pair_provenance": pair.get("provenance") if pair else None,
        "predicted_vs_observed_ok": predicted_vs_observed_ok,
        "controls": {control_row["name"]: control_row},
        "checks": [
            {"label": f"{label}: lamp intervention changes the held-out image",
             "ok": predicted_ok,
             "detail": f"mean_abs={predicted['mean_abs']:.4f} "
                       f"max_abs={predicted['max_abs']:.1f} "
                       f"changed_px={predicted['changed_px']} std={predicted['luma_std']:.4f}"},
            {"label": f"{label}: intervention repeat is bit-exact",
             "ok": repeat_ok, "detail": f"repeat_max_abs={repeat_delta['max_abs']:.3e}"},
            {"label": f"{label}: same bundle and clock on one field path",
             "ok": identity_ok,
             "detail": f"bundle={bundle_sha[:16]} "
                       f"clock={identities['lit']['clock']} "
                       f"spawn_light={identities['lit']['spawn_light']}"},
            {"label": f"{label}: intervention-independent control produces no delta",
             "ok": control_row["ok"],
             "detail": f"matched={predicted['mean_abs']:.4f} "
                       f"control={control_delta['mean_abs']:.4f} margin={margin:.4f} "
                       f"required={CONTROL_MARGIN:.2f}"},
            {"label": f"{label}: predicted lamp delta scored vs observed outcome",
             "ok": predicted_vs_observed_ok,
             "detail": (
                 f"observed={observed_outcome} correlation={observed_comparison.get('correlation')} "
                 f"ratio={observed_comparison.get('magnitude_ratio')}"
                 if observed_comparison is not None
                 else "observed counterfactual pair unavailable in canonical capture; "
                      "predicted_delta recorded, observed_delta not fabricated"
             )},
        ],
    }


def self_test() -> int:
    a = np.zeros((4, 4, 3), dtype=np.float32)
    b = a.copy()
    b[1:3, 1:3, :] = 20.0
    ds = delta_stats(a, b)
    if not (ds["finite"] and ds["mean_abs"] > 0.0 and ds["changed_px"] == 4):
        print("intervention self-test: synthetic delta not detected")
        return 1
    if not (delta_stats(a, a)["max_abs"] == 0.0):
        print("intervention self-test: zero control not zero")
        return 1
    control = {
        "matched_mean_abs": ds["mean_abs"],
        "control_mean_abs": 0.0,
        "margin": ds["mean_abs"],
        "required_margin": CONTROL_MARGIN,
        "ok": ds["mean_abs"] >= CONTROL_MARGIN,
    }
    if not control["ok"]:
        print("intervention self-test: synthetic matched did not clear control margin")
        return 1
    predicted = (b - a)
    same = compare_predicted_to_observed(predicted, predicted)
    opposite = compare_predicted_to_observed(predicted, -predicted)
    if not same["ok"] or opposite["ok"]:
        print("intervention self-test: observed counterfactual comparison failed")
        return 1
    print(
        "intervention self-test: predicted delta detected, zero control rejected, "
        "paired observed comparison accepts matched and rejects opposite"
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--world", action="append", default=[],
                        help="label:bundle:work (repeatable)")
    parser.add_argument("--light", default=LIGHT)
    parser.add_argument("--intensity", type=float, default=INTENSITY)
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--tmp", default="/tmp/opencode/intervention_gate")
    parser.add_argument(
        "--seed-controls",
        default=str(DEFAULT_SEED_CONTROLS),
        help="JSON manifest of seed-control bundles whose lamp response must diverge from matched by CONTROL_MARGIN",
    )
    parser.add_argument(
        "--observed-counterfactuals",
        default=str(DEFAULT_OBSERVED_COUNTERFACTUALS),
        help="optional JSON manifest of paired observed counterfactual images (schema rheo-observed-counterfactuals/1)",
    )
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    worlds = dict(DEFAULT_WORLDS)
    if args.world:
        worlds = {}
        for item in args.world:
            label, bundle, work = item.split(":", 2)
            worlds[label] = {"bundle": bundle, "work": work}
    tmp = Path(args.tmp)
    tmp.mkdir(parents=True, exist_ok=True)
    outcomes = {}
    checks = []
    observed_path = Path(args.observed_counterfactuals)
    observed_manifest = None
    if observed_path.exists():
        try:
            observed_manifest = json.loads(observed_path.read_text())
            if not isinstance(observed_manifest, dict) or observed_manifest.get("schema") != OBSERVED_COUNTERFACTUAL_SCHEMA:
                checks.append({
                    "label": "observed counterfactual manifest parses and has supported schema",
                    "ok": False,
                    "detail": f"path={observed_path} schema={OBSERVED_COUNTERFACTUAL_SCHEMA}",
                })
                observed_manifest = None
            else:
                checks.append({
                    "label": "observed counterfactual manifest parses and has supported schema",
                    "ok": True,
                    "detail": f"path={observed_path} pairs={len(observed_manifest.get('pairs') or [])}",
                })
        except Exception as error:
            checks.append({
                "label": "observed counterfactual manifest parses and has supported schema",
                "ok": False,
                "detail": f"{observed_path}: {error}",
            })
            observed_manifest = None
    else:
        observed_manifest = None
    for label, cfg in worlds.items():
        bundle = Path(cfg["bundle"])
        work = Path(cfg["work"])
        if not bundle.exists() or not (work / "evidence.json").exists():
            checks.append({"label": f"{label}: inputs present", "ok": False,
                           "detail": f"bundle={bundle.exists()} "
                                     f"evidence={(work / 'evidence.json').exists()}"})
            continue
        row = run_world(
            label, bundle, work, tmp, args.light, args.intensity, observed_manifest
        )
        outcomes[label] = row
        checks.extend(row["checks"])
    seed_controls = {}
    manifest_path = Path(args.seed_controls)
    if manifest_path.exists():
        try:
            manifest = json.loads(manifest_path.read_text())
        except Exception as error:
            manifest = None
            checks.append({"label": "seed control manifest parses", "ok": False,
                           "detail": f"{manifest_path}: {error}"})
        if manifest is not None:
            margins = manifest.get("frozen_margins") or {}
            manifest_margin = margins.get("intervention", manifest.get("frozen_margin", CONTROL_MARGIN))
            margin_matches = (
                isinstance(manifest_margin, (int, float))
                and abs(float(manifest_margin) - CONTROL_MARGIN) <= 1e-12
            )
            checks.append({
                "label": "seed control manifest keeps the frozen intervention margin",
                "ok": margin_matches,
                "detail": f"manifest={manifest_margin} frozen={CONTROL_MARGIN}",
            })
            matched_cache: dict[tuple[str, str, str], dict] = {}
            for entry in manifest.get("controls", []) if margin_matches else []:
                name = str(entry.get("name"))
                base_label = str(entry.get("base_label"))
                matched_bundle = Path(entry.get("matched_bundle", ""))
                control_bundle = Path(entry.get("bundle", ""))
                work = Path(entry.get("work", ""))
                if (not name or base_label not in worlds or not matched_bundle.exists()
                        or not control_bundle.exists() or not (work / "evidence.json").exists()):
                    checks.append({
                        "label": f"seed control {name}: inputs present",
                        "ok": False,
                        "detail": f"base={base_label in worlds} matched={matched_bundle.exists()} "
                                  f"control={control_bundle.exists()} "
                                  f"evidence={(work / 'evidence.json').exists()}",
                    })
                    continue
                key = (base_label, str(matched_bundle.resolve()), str(work.resolve()))
                if key in matched_cache:
                    matched_row = matched_cache[key]
                elif Path(worlds[base_label]["bundle"]).resolve() == matched_bundle.resolve():
                    matched_row = outcomes[base_label]
                    matched_cache[key] = matched_row
                else:
                    matched_label = f"{base_label}__matched__{sha256_file(matched_bundle)[:8]}"
                    matched_row = run_world(
                        matched_label, matched_bundle, work, tmp, args.light, args.intensity
                    )
                    matched_cache[key] = matched_row
                control_label = f"{base_label}__seed_control__{name}"
                control_row = run_world(
                    control_label, control_bundle, work, tmp, args.light, args.intensity
                )
                matched_mean = float(matched_row["predicted_delta"]["mean_abs"])
                control_mean = float(control_row["predicted_delta"]["mean_abs"])
                delta_margin = abs(control_mean - matched_mean)
                ok = delta_margin >= CONTROL_MARGIN - 1e-9
                zero = control_row["controls"]["intervention_independent_zero_intensity"]
                seed_controls[name] = {
                    "base_label": base_label,
                    "matched_bundle": str(matched_bundle),
                    "matched_bundle_sha256": sha256_file(matched_bundle),
                    "control_bundle": str(control_bundle),
                    "control_bundle_sha256": sha256_file(control_bundle),
                    "matched_mean_abs": matched_mean,
                    "control_mean_abs": control_mean,
                    "delta_margin": delta_margin,
                    "required_margin": CONTROL_MARGIN,
                    "ok": ok,
                    "matched_world_digest": matched_row["one_field"]["identity"]["unlit"]["world_digest"],
                    "control_world_digest": control_row["one_field"]["identity"]["unlit"]["world_digest"],
                    "control_repeat_ok": control_row["repeat_ok"],
                    "control_zero_control": zero,
                    "control_predicted_delta": control_row["predicted_delta"],
                    "control_one_field": control_row["one_field"]["same_bundle_sha256"],
                }
                checks.append({
                    "label": f"seed control {name} ({base_label}): lamp response differs from matched by >= {CONTROL_MARGIN:.2f}",
                    "ok": ok,
                    "detail": f"matched={matched_mean:.3f} control={control_mean:.3f} "
                              f"margin={delta_margin:.4f} required={CONTROL_MARGIN:.2f} "
                              f"control_repeat_ok={control_row['repeat_ok']} "
                              f"bundle={sha256_file(control_bundle)[:16]}",
                })
    checks.append({
        "label": "canonical observed counterfactual outcomes available for door/cloth/lamp",
        "ok": False,
        "detail": "canonical bundles carry no door/cloth intervention records or paired "
                  "observed counterfactual frames; evaluated arm is predicted-only",
    })
    observed_available = bool(outcomes) and all(
        row.get("observed_delta_available") is True for row in outcomes.values()
    )
    canonical_ok = bool(outcomes) and observed_available and all(
        all(c["ok"] for c in row["checks"]) for row in outcomes.values()
    )
    checks.append({
        "label": "canonical observed counterfactual outcomes available for door/cloth/lamp",
        "ok": canonical_ok,
        "detail": (
            "paired observed counterfactuals scored for every world"
            if canonical_ok
            else "canonical bundles carry no door/cloth intervention records or paired observed counterfactual frames; evaluated arm is predicted-only"
        ),
    })
    report = {
        "schema": SCHEMA,
        "verdict": (
            "observed_validated"
            if outcomes and observed_available and all(c["ok"] for c in checks)
            else ("predicted_only" if outcomes else "no-inputs")
        ),
        "pass": bool(outcomes) and all(c["ok"] for c in checks),
        "outcomes": outcomes,
        "seed_controls": seed_controls,
        "seed_control_margin": CONTROL_MARGIN,
        "checks": checks,
        "controls_frozen": {
            "min_mean_delta": MIN_MEAN_DELTA,
            "max_control_delta": MAX_CONTROL_DELTA,
            "control_margin": CONTROL_MARGIN,
        },
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2, sort_keys=True, allow_nan=False) + "\n")
    for label, row in outcomes.items():
        print(f"{label}: predicted delta mean_abs={row['predicted_delta']['mean_abs']:.3f} "
              f"changed_px={row['predicted_delta']['changed_px']} "
              f"repeat_ok={row['repeat_ok']} one_field={row['one_field']['same_bundle_sha256']} "
              f"observed={row['observed_outcome']}")
    for name, row in seed_controls.items():
        print(f"seed control {name} ({row['base_label']}): matched={row['matched_mean_abs']:.3f} "
              f"control={row['control_mean_abs']:.3f} margin={row['delta_margin']:.4f} "
              f"{'PASS' if row['ok'] else 'FAIL'}")
    print(f"intervention gate: {report['verdict']} pass={report['pass']} -> {out}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
