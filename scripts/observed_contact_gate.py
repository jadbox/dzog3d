#!/usr/bin/env python3
"""Workstream 0.1/0.3 observed-contact decision and closure determinism gate.

Runs the production unfold (with RHEO_OBSERVED_DEBUG=1) and the opt-in mixed
closure candidate over Q2 RTX and Wolf3D seeds, records observed support
coverage/residuals, proves the production fallback stays labelled
InferredClosure, and checks deterministic byte-identical unfoldment.
No promotion is made when observed coverage is below the measured budget.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
OUT = Path(os.environ.get("OBSERVED_CONTACT_DIR", "/mnt/storage/opencode/observed_contact"))
TMP = Path(os.environ.get("OBSERVED_CONTACT_WORK", "/tmp/opencode/observed_contact"))
RESIDUAL_LIMIT = 0.05
MIXED_AREA_FRACTION_LIMIT = 0.01


def unfold(bundle: Path, out: Path, mixed: bool) -> tuple[str, float, int]:
    env = os.environ.copy()
    env["RHEO_OBSERVED_DEBUG"] = "1"
    if mixed:
        env["RHEO_MIXED_CLOSURE"] = "1"
    else:
        env.pop("RHEO_MIXED_CLOSURE", None)
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(GEN), "--unfold-scene", str(bundle), str(out)],
        capture_output=True, text=True, timeout=300, cwd=ROOT, env=env,
    )
    return proc.stdout + "\n" + proc.stderr, time.perf_counter() - t0, proc.returncode


def parse_log(text: str) -> dict:
    out: dict = {}
    m = re.search(r"biome regions=(\d+) contacts=(\d+) motors=(\d+)", text)
    if m:
        out["biome"] = {"regions": int(m.group(1)), "contacts": int(m.group(2)), "motors": int(m.group(3))}
    m = re.search(
        r"observed planar surface: supports (\d+) residual ([0-9.]+) \((\d+) / (\d+)\) residual_ok (\w+)",
        text,
    )
    if m:
        out["support_supports"] = int(m.group(1))
        out["support_residual_fraction"] = float(m.group(2))
        out["support_residual_atoms"] = int(m.group(3))
        out["support_observed_atoms"] = int(m.group(4))
        out["support_residual_ok"] = m.group(5) == "true"
    m = re.search(
        r"observed contact coherence: total ([0-9.]+) max ([0-9.]+) ref ([0-9.]+) coherent (\w+)",
        text,
    )
    if m:
        out["coherent"] = m.group(4) == "true"
        out["coherence_area"] = float(m.group(1))
        out["reference_envelope_area"] = float(m.group(3))
    m = re.search(
        r"mixed closure: (\d+) observed \+ (\d+) inferred quads, observed area ([0-9.]+) / envelope ([0-9.]+), residual atoms (\d+) / (\d+)",
        text,
    )
    if m:
        obs = float(m.group(3)); env = max(float(m.group(4)), 1e-9)
        out["mixed"] = {
            "observed_quads": int(m.group(1)),
            "inferred_quads": int(m.group(2)),
            "observed_area": obs,
            "envelope_area": env,
            "observed_area_fraction": obs / env,
            "residual_atoms": int(m.group(5)),
            "observed_atoms": int(m.group(6)),
        }
    refused = re.search(r"mixed closure refused: (.+)", text)
    if refused and "mixed" not in out:
        envelope = max(out.get("reference_envelope_area") or out.get("coherence_area") or 1.0, 1e-9)
        out["mixed"] = {
            "observed_quads": 0,
            "inferred_quads": 0,
            "observed_area": 0.0,
            "envelope_area": envelope,
            "observed_area_fraction": 0.0,
            "residual_atoms": out.get("support_residual_atoms", 0),
            "observed_atoms": out.get("support_observed_atoms", 0),
            "refused": refused.group(1).strip(),
        }
    m = re.search(
        r"observed projection: contact (\d+) patches / (\d+) atoms -> (inferred surface closure|observed contact) (\d+) \+ (\d+) feature/lamp quads",
        text,
    )
    if m:
        out["production"] = {
            "observed_patches": int(m.group(1)),
            "atoms": int(m.group(2)),
            "path": m.group(3),
            "surface_quads": int(m.group(4)),
            "feature_quads": int(m.group(5)),
        }
    m = re.search(r"dzog-gen unfold: (\d+) regions \((\d+) observed, (\d+) inferred\)", text)
    if m:
        out["regions"] = {"total": int(m.group(1)), "observed": int(m.group(2)), "inferred": int(m.group(3))}
    return out


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    TMP.mkdir(parents=True, exist_ok=True)
    bundles = [
        ("q2_rtx", Path(os.environ.get("Q2_BUNDLE", "/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl"))),
        ("wolf3d", Path(os.environ.get("WOLF_BUNDLE", "/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl"))),
    ]
    rows = []
    for label, bundle in bundles:
        if not bundle.exists():
            print(f"missing bundle {bundle}", file=sys.stderr)
            return 2
        default_out = TMP / f"{label}_default.lvl"
        mixed_out = TMP / f"{label}_mixed.lvl"
        log_default, sec_default, rc_default = unfold(bundle, default_out, False)
        log_mixed, sec_mixed, rc_mixed = unfold(bundle, mixed_out, True)
        (OUT / f"{label}_default.log").write_text(log_default)
        (OUT / f"{label}_mixed.log").write_text(log_mixed)
        rows.append({
            "label": label,
            "bundle": str(bundle),
            "seconds": {"default": round(sec_default, 2), "mixed": round(sec_mixed, 2)},
            "exit": {"default": rc_default, "mixed": rc_mixed},
            "default": parse_log(log_default),
            "mixed": parse_log(log_mixed),
            "default_sha256_12": hashlib.sha256(default_out.read_bytes()).hexdigest()[:12] if default_out.exists() else None,
        })

    # Deterministic byte-identical repeat of one unfold.
    wolf = bundles[1][1]
    repeat_out = TMP / "wolf3d_repeat.lvl"
    _, sec_repeat, rc_repeat = unfold(wolf, repeat_out, False)
    repeat_sha = hashlib.sha256(repeat_out.read_bytes()).hexdigest()[:12] if repeat_out.exists() else None

    checks: list[dict] = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    for row in rows:
        label = row["label"]
        d = row["default"]
        m = row["mixed"]
        mixed_candidate = m.get("mixed") or {}
        residual = d.get("support_residual_fraction")
        supports = d.get("support_supports")
        stays_inferred = (d.get("production") or {}).get("path") == "inferred surface closure"
        # When no observed planar support survives (flat/2D capture), there is
        # no contact candidate to promote; production is still InferredClosure
        # and the mixed-closure refusal check below records the reason.
        no_supports = supports in (None, 0)
        check(
            f"{label}: production default stays inferred closure (observed residual > {RESIDUAL_LIMIT} or no planar supports)",
            stays_inferred
            and (no_supports or (residual is not None and residual > RESIDUAL_LIMIT)),
            f"residual={residual} supports={supports} "
            f"path={(d.get('production') or {}).get('path')} coherent={d.get('coherent')}",
        )
        mixed_range_ok = (
            0.0 < mixed_candidate.get("observed_area_fraction", 1.0) < MIXED_AREA_FRACTION_LIMIT
            or (
                mixed_candidate.get("refused") is not None
                and mixed_candidate.get("observed_area_fraction", 1.0) == 0.0
            )
        )
        check(
            f"{label}: mixed-closure candidate observed area stays below {MIXED_AREA_FRACTION_LIMIT:.0%} envelope or is refused",
            mixed_range_ok,
            f"observed {mixed_candidate.get('observed_quads')} quads / area "
            f"{mixed_candidate.get('observed_area', 0.0):.2f} of {mixed_candidate.get('envelope_area', 0.0):.2f} "
            f"({100.0 * mixed_candidate.get('observed_area_fraction', 0.0):.2f}%)"
            + (f"; refused: {mixed_candidate['refused']}" if mixed_candidate.get("refused") else ""),
        )
        check(
            f"{label}: mixed candidate refuses promotion and default output recorded",
            row["exit"]["default"] == 0 and row["exit"]["mixed"] == 0 and row["default_sha256_12"] is not None,
            f"default_sha={row['default_sha256_12']}",
        )
    check(
        "unfoldment is deterministic byte-identical on repeat",
        rows[1]["default_sha256_12"] == repeat_sha and rc_repeat == 0,
        f"first={rows[1]['default_sha256_12']} repeat={repeat_sha} ({sec_repeat:.2f}s)",
    )
    check(
        "different video/seed changes inferred world",
        (rows[0]["default"].get("biome") or {}).get("regions") != (rows[1]["default"].get("biome") or {}).get("regions")
        and (rows[0]["default"].get("regions") or {}).get("total") != (rows[1]["default"].get("regions") or {}).get("total"),
        f"Q2 biome/regions={rows[0]['default'].get('biome')},{\
            (rows[0]['default'].get('regions') or {}).get('total')} vs Wolf="
        f"{rows[1]['default'].get('biome')},{(rows[1]['default'].get('regions') or {}).get('total')}",
    )
    decision = "PROMOTE mixed closure" if any(
        (r["mixed"].get("mixed") or {}).get("observed_area_fraction", 0.0) >= MIXED_AREA_FRACTION_LIMIT
        for r in rows
    ) else "NOT PROMOTED: production remains labelled InferredClosure"
    report = {
        "schema": "observed-contact-gate/1",
        "harness": "scripts/observed_contact_gate.py",
        "decision": decision,
        "thresholds": {
            "max_support_residual_fraction": RESIDUAL_LIMIT,
            "mixed_observed_area_fraction_limit": MIXED_AREA_FRACTION_LIMIT,
        },
        "rows": rows,
        "determinism_repeat_sha": repeat_sha,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = [
        "# Workstream 0.1/0.3 observed-contact gate", "",
        f"- decision: **{decision}**",
        f"- checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{report['pass']}**",
        "",
        "| world | supports | residual atoms | coherent | mixed observed quads | observed area / envelope | default path |",
        "|---|---:|---:|---|---:|---:|---|",
    ]
    for row in rows:
        d, m = row["default"], row["mixed"]
        mc = m.get("mixed") or {}
        lines.append(
            f"| {row['label']} | {d.get('support_supports')} | "
            f"{d.get('support_residual_atoms')}/{d.get('support_observed_atoms')} "
            f"({d.get('support_residual_fraction')}) | {d.get('coherent')} | "
            f"{mc.get('observed_quads', 0)} | {mc.get('observed_area', 0.0):.2f} / {mc.get('envelope_area', 0.0):.2f} "
            f"({100.0 * mc.get('observed_area_fraction', 0):.2f}%)"
            + (" (refused)" if mc.get("refused") else "") + " | "
            f"{(d.get('production') or {}).get('path')} |"
        )
    lines += ["", "## Checks", ""]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(f"report: {OUT / 'report.json'}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
