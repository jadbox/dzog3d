#!/usr/bin/env python3
"""X3 seed-derived infinite continuation and seam gate.

Slides the 48 m toroidal window (192 x 0.25 m) by 8 m steps across the Q2
region-complex grammar. Measures zero overlap mismatches, world-plane seam
error against the pinned observed-depth noise floor, leading/evicted slabs,
bounded RSS, deterministic rerun, seed contact-sign audit, and the four
negative controls (shuffled motors, flat heat, single-scale, observed-only).

Evidence goes to `/mnt/storage/opencode/truth_closure/x3_stream.json`; work
artifacts stay under `/tmp/opencode/x3_gate`.
"""
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "target/fast/dzog-tool"
GEN = ROOT / "target/fast/dzog-gen"
OUT = Path(os.environ.get("X3_OUT", "/mnt/storage/opencode/truth_closure/x3_stream.json"))
TMP = Path(os.environ.get("X3_TMP", "/tmp/opencode/x3_gate"))

MATCHED_BUNDLE = Path(
    os.environ.get(
        "X3_BUNDLE", "/mnt/storage/opencode/world_build/q2_console/unfolded.lvl"
    )
)
CONTROLS_DIR = Path(
    os.environ.get(
        "X3_CONTROLS", "/mnt/storage/opencode/truth_closure/controls/q2_console"
    )
)
SEED_CONTROLS = Path(
    os.environ.get("X3_SEED_CONTROLS", "/mnt/storage/opencode/truth_closure/seed_controls.json")
)
OBSERVED_START = Path(
    os.environ.get("X3_OBSERVED_START", "/mnt/storage/opencode/truth_closure/observed_start.json")
)

# 48 m window at 0.25 m cells, 8 m steps, toroidal period 48 m along the
# certified progression axis.
DIMS = [192, 96, 192]
CELL = 0.25
ORIGIN = [-2.0, -1.4257804, -5.962393]
STEP = [8.0, 0.0, 0.0]
PROGRESSION_AXIS = [0.99904966, 0.0, -0.04358703]
PROGRESSION_ORIGIN = [0.0, 0.0]
BREADTH = 6
MAX_REGIONS = 250_000
PERIOD_M = 48.0
WINDOW_COUNT = 7  # 6 slides = 48 m
CONTROL_COUNT = 4  # 3 slides = 24 m, past the observed envelope
SEED_CONTACT_MIN = 0.95
SEED_ENVELOPE_MIN = 0.99
SEED_PLANE_RMS_MAX = 0.5
MAX_NORMAL_ANGLE_RAD = 0.01
RSS_RATIO_MAX = 1.02


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def run_advance(
    bundle: Path, prefix: Path, count: int, *, observed_only: bool = False
) -> tuple[dict, float, str, int]:
    report_json = prefix.with_suffix(".json")
    if report_json.exists():
        report_json.unlink()
    cmd = [
        str(TOOL),
        "unfold",
        "advance",
        str(bundle),
        str(prefix),
        "--count",
        str(count),
        "--step",
        ",".join(f"{v:g}" for v in STEP),
        "--dims",
        ",".join(str(v) for v in DIMS),
        "--cell",
        f"{CELL:g}",
        "--breadth",
        str(BREADTH),
        "--max-regions",
        str(MAX_REGIONS),
        "--origin",
        ",".join(f"{v:g}" for v in ORIGIN),
        "--progression-axis",
        ",".join(f"{v:g}" for v in PROGRESSION_AXIS),
        "--progression-origin",
        ",".join(f"{v:g}" for v in PROGRESSION_ORIGIN),
        "--toroidal-period",
        f"{PERIOD_M:g}",
        "--no-packs",
        "--json",
        str(report_json),
    ]
    if observed_only:
        cmd.append("--observed-only")
    started = time.perf_counter()
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=900)
    elapsed = time.perf_counter() - started
    if proc.returncode != 0 or not report_json.exists():
        detail = (proc.stderr or proc.stdout)[-800:]
        raise RuntimeError(f"advance failed rc={proc.returncode} {bundle.name}: {detail}")
    return json.loads(report_json.read_text()), elapsed, proc.stdout.strip(), proc.returncode


def run_seed_audit() -> tuple[dict, float, list[str], int]:
    raw_seed = CONTROLS_DIR / "raw.seed"
    cmd = [
        str(GEN),
        "seed",
        "audit",
        str(MATCHED_BUNDLE),
        str(raw_seed),
        "--json",
    ]
    started = time.perf_counter()
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=600)
    elapsed = time.perf_counter() - started
    data = json.loads(proc.stdout) if proc.returncode == 0 and proc.stdout.strip() else {}
    return data, elapsed, cmd, proc.returncode


def load_noise_floor() -> dict:
    fallback = {
        "available": False,
        "sigma_z_m": 0.00579,
        "f_accept_lsb": 1.7505,
        "f_depth_lsb": 1.1670,
        "focal_px": 1137.78,
        "median_depth_m": 9.125,
        "mean_radial_luma_gradient": 1.6161,
    }
    if not OBSERVED_START.exists():
        return fallback
    try:
        data = json.loads(OBSERVED_START.read_text())
        for check in data.get("checks", []):
            if "depth noise floor" in check.get("label", ""):
                parsed = json.loads(check["detail"])
                if parsed.get("available"):
                    parsed["available"] = True
                    return parsed
    except Exception:
        pass
    return fallback


def response_divergence(matched: list[dict], control: list[dict]) -> float:
    n = min(len(matched), len(control))
    if n == 0:
        return 0.0
    matched_regions = [max(int(w["regions"]), 0) for w in matched[:n]]
    control_regions = [max(int(w["regions"]), 0) for w in control[:n]]
    denom = max(sum(matched_regions), 1)
    return sum(abs(a - b) for a, b in zip(matched_regions, control_regions)) / denom


def main() -> int:
    TMP.mkdir(parents=True, exist_ok=True)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    for required in (TOOL, GEN, MATCHED_BUNDLE, SEED_CONTROLS, CONTROLS_DIR):
        if not Path(required).exists():
            print(f"x3 gate: missing {required}", file=sys.stderr)
            return 2

    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    # 1. Matched 48 m toroidal run (7 windows = 6 x 8 m slides) + repeat.
    matched, sec_matched, stdout_matched, _ = run_advance(
        MATCHED_BUNDLE, TMP / "matched_a", WINDOW_COUNT
    )
    repeated, sec_repeat, stdout_repeat, _ = run_advance(
        MATCHED_BUNDLE, TMP / "matched_b", WINDOW_COUNT
    )
    windows = matched["windows"]
    repeat_windows = repeated["windows"]
    noise = load_noise_floor()
    sigma_z = float(noise.get("sigma_z_m", 0.0))
    f_accept = float(noise.get("f_accept_lsb", 0.0))
    focal_px = float(noise.get("focal_px", 0.0))
    median_z = float(noise.get("median_depth_m", 1.0))
    radial_grad = float(noise.get("mean_radial_luma_gradient", 0.0))
    max_offset = float(matched.get("max_offset_error_m", 0.0))
    max_angle = float(matched.get("max_normal_angle_rad", 0.0))
    seam_px = focal_px * max_offset / max(median_z, 1e-6)
    seam_lsb = radial_grad * seam_px

    check(
        "48 m window slides 6 x 8 m with positive retained overlap, leading and evicted cells each step",
        len(windows) == WINDOW_COUNT
        and all(
            w["overlap_cells"] > 0
            and w["leading_cells"] > 0
            and w["evicted_cells"] > 0
            for w in windows[1:]
        ),
        f"slides={len(windows) - 1} span={((len(windows) - 1) * STEP[0]):.0f} m; "
        + ", ".join(
            f"w{w['index']}:ov={w['overlap_cells']},lead={w['leading_cells']},evict={w['evicted_cells']}"
            for w in windows[1:]
        ),
    )
    check(
        "independent adjacent windows agree on overlap cells with zero mismatches",
        int(matched.get("mismatch_cells", 1)) == 0
        and all(w["overlap_mismatch"] == 0 for w in windows[1:]),
        f"total overlap={matched.get('overlap_cells')} mismatches={matched.get('mismatch_cells')}",
    )
    check(
        "world-plane seam error is below the pinned observed-depth noise floor",
        max_offset <= sigma_z and max_angle <= MAX_NORMAL_ANGLE_RAD and seam_lsb <= f_accept,
        f"max_offset={max_offset:.9f} m <= sigma_z={sigma_z:.6f} m; "
        f"max_angle={max_angle:.6f} rad <= {MAX_NORMAL_ANGLE_RAD}; "
        f"seam={seam_px:.6f} px / {seam_lsb:.6f} LSB <= F_accept={f_accept:.4f} LSB",
    )
    check(
        "observed evidence leaves the window while labelled inferred continuation stays populated",
        windows[0]["observed_regions"] > 0
        and windows[-1]["observed_regions"] == 0
        and windows[-1]["inferred_regions"] > 0
        and all(w["regions"] == w["observed_regions"] + w["inferred_regions"] for w in windows),
        f"observed {windows[0]['observed_regions']} -> {windows[-1]['observed_regions']}, "
        f"inferred last={windows[-1]['inferred_regions']}",
    )
    regions = [w["regions"] for w in windows]
    late_regions = regions[1:]
    rss = [w["rss_kb"] for w in windows]
    late_rss = rss[1:]
    check(
        "window memory and region count stay bounded across slides (constant resident memory)",
        max(regions) <= MAX_REGIONS
        and min(regions) > 0
        and max(late_regions) <= 2 * min(late_regions)
        and min(late_rss) > 0
        and max(late_rss) / min(late_rss) <= RSS_RATIO_MAX,
        f"regions={regions}; rss_kb={rss} late_ratio={max(late_rss)/max(min(late_rss),1):.4f}",
    )
    digests = [w["digest"] for w in windows]
    repeat_digests = [w["digest"] for w in repeat_windows]
    forms = [w["forms"] for w in windows]
    repeat_forms = [w["forms"] for w in repeat_windows]
    check(
        "deterministic rerun: byte-stable window digests and forms on repeat",
        digests == repeat_digests
        and forms == repeat_forms
        and stdout_matched == stdout_repeat,
        f"matched={digests[0][:12]}..{digests[-1][:12]} repeat={repeat_digests[0][:12]}..{repeat_digests[-1][:12]}; "
        f"forms_equal={forms == repeat_forms}",
    )

    # 2. Seed contact-sign audit on the matched bound seed + raw seed.
    audit, sec_audit, audit_cmd, audit_rc = run_seed_audit()
    report = audit.get("report") or {}
    sign = float(report.get("sign_agreement", 0.0))
    envelope = float(report.get("envelope_coverage", 0.0))
    plane_rms = float(report.get("plane_rms", 999.0))
    check(
        "contact sign above seed gate (sign >= 0.95, envelope >= 0.99, plane RMS <= 0.5 m)",
        audit_rc == 0
        and sign >= SEED_CONTACT_MIN
        and envelope >= SEED_ENVELOPE_MIN
        and plane_rms <= SEED_PLANE_RMS_MAX,
        f"sign={sign:.6f} envelope={envelope:.6f} plane_rms={plane_rms:.6f} m",
    )

    # 3. Controls: shuffled motors, flat heat, single-scale, observed-only.
    frozen = json.loads(SEED_CONTROLS.read_text()).get("frozen_margins", {})
    margin = float(frozen.get("heldout", 0.0))
    check(
        "frozen seed-control margins consumed from seed_controls.json",
        abs(margin - 0.01) < 1e-9 and abs(float(frozen.get("intervention", 0.0)) - 0.5) < 1e-9,
        f"frozen={frozen}",
    )
    controls: dict[str, dict] = {}
    control_specs = [
        ("shuffled_motors", "shuffled", False),
        ("flat_heat", "flat", False),
        ("single_scale", "single_scale", False),
        ("observed_only", "observed_only", True),
    ]
    for name, stem, observed_only in control_specs:
        bundle = CONTROLS_DIR / f"{stem}.lvl"
        if not bundle.exists():
            check(f"control {name} bundle exists", False, str(bundle))
            continue
        data, sec, _stdout, _rc = run_advance(
            bundle, TMP / f"control_{name}", CONTROL_COUNT, observed_only=observed_only
        )
        cw = data["windows"]
        divergence = response_divergence(windows, cw)
        controls[name] = {
            "bundle": str(bundle),
            "bundle_sha256": sha256_file(bundle),
            "seconds": round(sec, 3),
            "overlap_cells": data.get("overlap_cells"),
            "mismatch_cells": data.get("mismatch_cells"),
            "max_offset_error_m": data.get("max_offset_error_m"),
            "max_normal_angle_rad": data.get("max_normal_angle_rad"),
            "digests": [w["digest"][:16] for w in cw],
            "regions": [w["regions"] for w in cw],
            "observed_regions": [w["observed_regions"] for w in cw],
            "inferred_regions": [w["inferred_regions"] for w in cw],
            "leading_cells": [w["leading_cells"] for w in cw],
            "evicted_cells": [w["evicted_cells"] for w in cw],
            "response_divergence": divergence,
        }
        check(
            f"control {name}: zero overlap mismatches across slides",
            int(data.get("mismatch_cells", 1)) == 0
            and all(w["overlap_mismatch"] == 0 for w in cw[1:]),
            f"overlap={data.get('overlap_cells')} mismatches={data.get('mismatch_cells')}",
        )
        if observed_only:
            check(
                "control observed_only: no inferred continuation and no observed copies",
                all(w["inferred_regions"] == 0 for w in cw)
                and all(w["regions"] == w["observed_regions"] for w in cw),
                f"inferred={[w['inferred_regions'] for w in cw]} "
                f"observed={[w['observed_regions'] for w in cw]}",
            )
            check(
                "control observed_only diverges from matched continuation above frozen margin",
                divergence >= margin,
                f"response_divergence={divergence:.4f} >= {margin}",
            )
        else:
            check(
                f"control {name}: continuation remains populated and leads into the next slab",
                all(w["inferred_regions"] > 0 for w in cw)
                and all(w["leading_cells"] > 0 for w in cw[1:]),
                f"inferred={[w['inferred_regions'] for w in cw]} "
                f"leading={[w['leading_cells'] for w in cw]}",
            )
            check(
                f"control {name} response diverges from matched above frozen margin",
                divergence >= margin
                and [w["digest"] for w in cw] != digests[: len(cw)],
                f"response_divergence={divergence:.4f} >= {margin}",
            )
    if len(controls) == len(control_specs):
        signatures = {tuple(v["regions"]) for v in controls.values()}
        matched_sig = tuple(w["regions"] for w in windows[:CONTROL_COUNT])
        check(
            "all four controls produce distinct continuation responses from matched",
            len(signatures) == 4 and matched_sig not in signatures,
            f"signatures={sorted(signatures)} matched={matched_sig}",
        )

    passed = all(c["ok"] for c in checks)
    report_out = {
        "schema": "rheo-x3-stream-gate/1",
        "harness": "scripts/x3_stream_gate.py",
        "pass": passed,
        "bundle": str(MATCHED_BUNDLE),
        "bundle_sha256": sha256_file(MATCHED_BUNDLE),
        "window": {
            "dims_cells": DIMS,
            "cell_m": CELL,
            "size_m": [d * CELL for d in DIMS],
            "origin": ORIGIN,
            "step_m": STEP,
            "period_m": PERIOD_M,
            "count": WINDOW_COUNT,
            "slides": WINDOW_COUNT - 1,
            "travel_m": (WINDOW_COUNT - 1) * STEP[0],
            "progression_axis": PROGRESSION_AXIS,
            "progression_origin": PROGRESSION_ORIGIN,
            "max_regions": MAX_REGIONS,
        },
        "timing_seconds": {
            "matched": round(sec_matched, 3),
            "repeat": round(sec_repeat, 3),
            "seed_audit": round(sec_audit, 3),
            "controls": {k: v["seconds"] for k, v in controls.items()},
        },
        "matched": {
            "overlap_cells": matched.get("overlap_cells"),
            "mismatch_cells": matched.get("mismatch_cells"),
            "max_offset_error_m": max_offset,
            "max_normal_angle_rad": max_angle,
            "seam_px": seam_px,
            "seam_lsb": seam_lsb,
            "noise_floor": noise,
            "windows": windows,
            "stdout": stdout_matched,
        },
        "determinism": {
            "digests_equal": digests == repeat_digests,
            "forms_equal": forms == repeat_forms,
            "digests": digests,
        },
        "seed_audit": {
            "command": audit_cmd,
            "report": report,
            "seconds": round(sec_audit, 3),
            "passes": audit_rc == 0
            and sign >= SEED_CONTACT_MIN
            and envelope >= SEED_ENVELOPE_MIN
            and plane_rms <= SEED_PLANE_RMS_MAX,
        },
        "controls": controls,
        "checks": checks,
    }
    OUT.write_text(json.dumps(report_out, indent=2) + "\n")
    print(f"X3 stream gate: {sum(c['ok'] for c in checks)}/{len(checks)} checks, pass={passed}")
    for c in checks:
        print(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} -- {c['detail']}")
    print(
        f"timing: matched={sec_matched:.2f}s repeat={sec_repeat:.2f}s audit={sec_audit:.2f}s "
        f"controls=" + ", ".join(f"{k}:{v['seconds']:.2f}s" for k, v in controls.items())
    )
    print(f"report: {OUT}")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
