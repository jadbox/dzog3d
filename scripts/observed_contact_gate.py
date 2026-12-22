#!/usr/bin/env python3
"""Workstream 0.1/0.3 observed-contact decision and closure determinism gate.

Runs the production unfold and the opt-in mixed closure candidate over Q2 RTX
and Wolf3D seeds, reads the structured `--diagnostics` JSON emitted by
`dzog-gen`, records observed support coverage/residuals, checks that
production follows the observed residual gate (observed-contact carrier when
the measured residual is within budget, labelled InferredClosure otherwise),
and checks deterministic byte-identical unfoldment. No stderr/log regex
parsing is used.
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
sys.path.insert(0, str(Path(__file__).resolve().parent))
from unfold_cache import unfold_scene
GEN = ROOT / "target/fast/dzog-gen"
OUT = Path(os.environ.get("OBSERVED_CONTACT_DIR", "/mnt/storage/opencode/observed_contact"))
TMP = Path(os.environ.get("OBSERVED_CONTACT_WORK", "/tmp/opencode/observed_contact"))
RESIDUAL_LIMIT = 0.05
MIXED_AREA_FRACTION_LIMIT = 0.01


def unfold(bundle: Path, out: Path, mixed: bool, diag: Path, use_cache: bool = True) -> tuple[str, float, int, dict]:
    env = os.environ.copy()
    env["RHEO_OBSERVED_DEBUG"] = "1"
    if mixed:
        env["RHEO_MIXED_CLOSURE"] = "1"
    else:
        env.pop("RHEO_MIXED_CLOSURE", None)
    if diag.exists():
        diag.unlink()
    rc, stdout, stderr, elapsed = unfold_scene(
        GEN, bundle, out, diagnostics=diag, env=env, timeout=300, cwd=ROOT,
        use_cache=use_cache,
    )
    data = json.loads(diag.read_text()) if diag.exists() else {}
    return stdout + "\n" + stderr, elapsed, rc, data


def parse_diagnostics(data: dict) -> dict:
    out: dict = {}
    if data.get("biome"):
        biome = data["biome"]
        out["biome"] = {
            "regions": int(biome.get("regions", 0)),
            "contacts": int(biome.get("contacts", 0)),
            "motors": int(biome.get("motors", 0)),
        }
    projection = data.get("projection") or {}
    if projection.get("supports") is not None:
        out["support_supports"] = int(projection["supports"])
        out["support_residual_fraction"] = float(projection.get("residual_fraction", 1.0))
        out["support_residual_atoms"] = int(projection.get("residual_atoms", 0))
        out["support_observed_atoms"] = int(projection.get("observed_atoms", 0))
        out["support_residual_ok"] = bool(projection.get("residual_ok", False))
    out["coherent"] = bool(projection.get("contact_coherent", False))
    out["coherence_area"] = float(projection.get("contact_area", 0.0))
    out["reference_envelope_area"] = float(projection.get("contact_ref", 0.0))
    mixed = projection.get("mixed")
    if mixed:
        observed_area = float(mixed.get("observed_area", 0.0))
        envelope_area = max(float(mixed.get("envelope_area", 0.0)), 1e-9)
        out["mixed"] = {
            "observed_quads": int(mixed.get("observed_quads", 0)),
            "inferred_quads": int(mixed.get("inferred_quads", 0)),
            "observed_area": observed_area,
            "envelope_area": envelope_area,
            "observed_area_fraction": observed_area / envelope_area,
            "residual_atoms": int(mixed.get("residual_atoms", 0)),
            "observed_atoms": int(mixed.get("observed_atoms", 0)),
        }
    elif projection.get("mixed_refusal"):
        envelope = max(
            out.get("reference_envelope_area") or out.get("coherence_area") or 1.0, 1e-9
        )
        out["mixed"] = {
            "observed_quads": 0,
            "inferred_quads": 0,
            "observed_area": 0.0,
            "envelope_area": envelope,
            "observed_area_fraction": 0.0,
            "residual_atoms": out.get("support_residual_atoms", 0),
            "observed_atoms": out.get("support_observed_atoms", 0),
            "refused": str(projection["mixed_refusal"]).strip(),
        }
    path = projection.get("projection_path")
    if path:
        label = {
            "observed_contact": "observed contact",
            "mixed_closure": "mixed closure",
            "inferred_surface_closure": "inferred surface closure",
        }.get(str(path), str(path))
        out["production"] = {
            "observed_patches": int(projection.get("contact_patches", 0)),
            "atoms": int(projection.get("atoms", 0)),
            "path": label,
            "surface_quads": int(projection.get("surface_quads", 0)),
            "feature_quads": int(projection.get("feature_quads", 0)),
        }
    if data.get("regions"):
        regions = data["regions"]
        out["regions"] = {
            "total": int(regions.get("total", 0)),
            "observed": int(regions.get("observed", 0)),
            "inferred": int(regions.get("inferred", 0)),
        }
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
        default_diag = TMP / f"{label}_default.diagnostics.json"
        mixed_diag = TMP / f"{label}_mixed.diagnostics.json"
        log_default, sec_default, rc_default, diag_default = unfold(
            bundle, default_out, False, default_diag
        )
        log_mixed, sec_mixed, rc_mixed, diag_mixed = unfold(
            bundle, mixed_out, True, mixed_diag
        )
        (OUT / f"{label}_default.log").write_text(log_default)
        (OUT / f"{label}_mixed.log").write_text(log_mixed)
        if default_diag.exists():
            (OUT / f"{label}_default.diagnostics.json").write_text(
                default_diag.read_text()
            )
        if mixed_diag.exists():
            (OUT / f"{label}_mixed.diagnostics.json").write_text(mixed_diag.read_text())
        rows.append({
            "label": label,
            "bundle": str(bundle),
            "seconds": {"default": round(sec_default, 2), "mixed": round(sec_mixed, 2)},
            "exit": {"default": rc_default, "mixed": rc_mixed},
            "default": parse_diagnostics(diag_default),
            "mixed": parse_diagnostics(diag_mixed),
            "default_sha256_12": hashlib.sha256(default_out.read_bytes()).hexdigest()[:12] if default_out.exists() else None,
        })

    # Deterministic byte-identical repeat of one unfold.
    wolf = bundles[1][1]
    repeat_out = TMP / "wolf3d_repeat.lvl"
    repeat_diag = TMP / "wolf3d_repeat.diagnostics.json"
    _, sec_repeat, rc_repeat, _ = unfold(
        wolf, repeat_out, False, repeat_diag, use_cache=False
    )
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
        path = (d.get("production") or {}).get("path")
        stays_inferred = path == "inferred surface closure"
        observed_contact = path == "observed contact"
        # When no observed planar support survives (flat/2D capture), there is
        # no contact candidate to promote; production is still InferredClosure
        # and the mixed-closure refusal check below records the reason.
        no_supports = supports in (None, 0)
        residual_ok = residual is not None and residual <= RESIDUAL_LIMIT
        expected_path = observed_contact if (residual_ok and not no_supports) else stays_inferred
        check(
            f"{label}: production default follows observed residual gate (observed contact when residual <= {RESIDUAL_LIMIT}, else inferred closure)",
            expected_path
            and (observed_contact == (residual_ok and not no_supports))
            and (no_supports or residual is not None),
            f"residual={residual} supports={supports} path={path} "
            f"coherent={d.get('coherent')} expected="
            f"{'observed contact' if residual_ok and not no_supports else 'inferred surface closure'}",
        )
        if observed_contact:
            production = d.get("production") or {}
            check(
                f"{label}: observed-contact production carrier has surface and feature quads",
                int(production.get("surface_quads", 0)) > 0
                and bool(d.get("coherent"))
                and row["exit"]["default"] == 0,
                f"surface_quads={production.get('surface_quads')} "
                f"feature_quads={production.get('feature_quads')} coherent={d.get('coherent')}",
            )
            check(
                f"{label}: observed-contact production supersedes the mixed-closure candidate",
                (m.get("production") or {}).get("path") == "observed contact"
                and row["exit"]["mixed"] == 0
                and row["default_sha256_12"] is not None,
                f"default_sha={row['default_sha256_12']} mixed_path={(m.get('production') or {}).get('path')}",
            )
        else:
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
    promoted_observed = [
        r["label"]
        for r in rows
        if (r["default"].get("production") or {}).get("path") == "observed contact"
    ]
    decision = (
        "PROMOTE observed contact closure: " + ", ".join(promoted_observed)
        if promoted_observed
        else "NOT PROMOTED: production remains labelled InferredClosure"
    )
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
