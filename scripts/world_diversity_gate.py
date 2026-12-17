#!/usr/bin/env python3
"""World diversity gate: catches single-theme / single-screenshot regressions.

For each world bundle:
  1. `dzog-gen world report` -> seed/biome/observed-room invariants;
  2. `dzog-gen --unfold-scene --diagnostics` -> projection + closure chamber
     report (one structured JSON, no log parsing);
  3. checks theme entropy/dominance/feature support/extent variation, closure
     chamber-signature diversity, per-chamber structural style/variant spread
     and per-world form consistency;
  4. writes report.json + summary.md under /mnt/storage/opencode/world_diversity_gate.

Controls (static clip, frame shuffle, video swap) remain enforced by the
wholeness/biome/observer gates; this gate is the structural-diversity
regression detector for the closure + whole-video themes.
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast" / "dzog-gen"
OUT = Path(os.environ.get("WORLD_DIVERSITY_DIR", "/mnt/storage/opencode/world_diversity_gate"))
TMP = Path(os.environ.get("WORLD_DIVERSITY_WORK", "/tmp/opencode/world_diversity_gate"))


def run(cmd: list[str], timeout: float = 600.0) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
    return proc.returncode, proc.stdout, proc.stderr, time.perf_counter() - t0


def collect(label: str, bundle: Path) -> dict:
    report_path = OUT / f"{label}.world.json"
    diag_path = TMP / f"{label}.diagnostics.json"
    out_bundle = TMP / f"{label}.lvl"
    rc, out, err, t_report = run(
        [str(GEN), "world", "report", str(bundle), "--json", "--out", str(report_path)]
    )
    world = json.loads(report_path.read_text()) if rc == 0 and report_path.exists() else None
    rc2, out2, err2, t_unfold = run(
        [
            str(GEN),
            "--unfold-scene",
            str(bundle),
            str(out_bundle),
            "--diagnostics",
            str(diag_path),
        ]
    )
    diag = json.loads(diag_path.read_text()) if rc2 == 0 and diag_path.exists() else None
    if diag_path.exists():
        (OUT / f"{label}.unfold.json").write_text(diag_path.read_text())
    return {
        "label": label,
        "bundle": str(bundle),
        "world_rc": rc,
        "world_seconds": round(t_report, 2),
        "world_error": None if rc == 0 else (err or out)[-400:],
        "world": world,
        "unfold_rc": rc2,
        "unfold_seconds": round(t_unfold, 2),
        "unfold_error": None if rc2 == 0 else (err2 or out2)[-400:],
        "diagnostics": diag,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--q2", default="/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl"
    )
    parser.add_argument(
        "--wolf", default="/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl"
    )
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    TMP.mkdir(parents=True, exist_ok=True)
    rows = []
    for label, path in [("q2_rtx", Path(args.q2)), ("wolf3d", Path(args.wolf))]:
        if not path.exists():
            print(f"missing bundle {path}", file=sys.stderr)
            return 2
        print(f"collecting {label}: {path}", flush=True)
        rows.append(collect(label, path))

    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    for row in rows:
        label = row["label"]
        world = row.get("world") or {}
        diag = row.get("diagnostics") or {}
        biome = world.get("biome") or {}
        projection = diag.get("projection") or {}
        closure = projection.get("closure")
        check(
            f"{label}: structured world report and unfold diagnostics read",
            row["world_rc"] == 0
            and row["unfold_rc"] == 0
            and world.get("schema") == "rheo-world-report/1"
            and diag.get("schema") == "rheo-unfold-diagnostics/1",
            f"world_rc={row['world_rc']} unfold_rc={row['unfold_rc']}",
        )
        # Ignore the known provisional contact-adjacency warning here; the
        # biome/observed-contact gates track that separately.
        critical_warnings = [
            w
            for w in world.get("warnings", [])
            if "contact adjacency" not in w
        ]
        check(
            f"{label}: world report has no critical diversity warnings",
            not critical_warnings,
            "; ".join(critical_warnings) or "none",
        )
        check(
            f"{label}: observed theme coverage (>=4 regions, entropy >=2 bits, dominant <=0.50)",
            biome.get("region_count", 0) >= 4
            and biome.get("theme_entropy_bits", 0.0) >= 2.0
            and biome.get("dominant_theme_weight", 1.0) <= 0.50,
            f"regions={biome.get('region_count')} entropy={biome.get('theme_entropy_bits'):.2f} "
            f"effective={biome.get('effective_themes'):.2f} dominant={biome.get('dominant_theme_weight'):.2f}",
        )
        features_per_region = (
            sum(r.get("feature_count", 0) for r in biome.get("regions", []))
            / max(biome.get("region_count", 1), 1)
        )
        check(
            f"{label}: observed feature support (>=2 features/region)",
            features_per_region >= 2.0,
            f"{features_per_region:.2f} features/region",
        )
        form_weights = biome.get("form_weights") or {}
        top_form = max(form_weights.items(), key=lambda kv: kv[1]) if form_weights else ("none", 0.0)
        check(
            f"{label}: material-form family not collapsed (>0.95 single form)",
            not (biome.get("region_count", 0) > 1 and top_form[1] > 0.95),
            f"form weights {form_weights}",
        )
        extents = [
            v
            for r in biome.get("regions", [])
            for v in r.get("extent", [])
        ]
        extent_rel = (max(extents) - min(extents)) / max(extents) if extents and max(extents) > 0 else 0.0
        check(
            f"{label}: observed room extents vary (relative range >0.10)",
            extent_rel > 0.10,
            f"range {min(extents):.2f}..{max(extents):.2f} rel={extent_rel:.2f}" if extents else "no extents",
        )
        chambers = (closure or {}).get("chambers", [])
        check(
            f"{label}: closure report present with >=3 chambers and low signature repetition",
            bool(closure)
            and len(chambers) >= 3
            and (closure or {}).get("repeated_ratio", 1.0) <= 0.50
            and (closure or {}).get("distinct_signatures", 0) == len(chambers),
            f"chambers={len(chambers)} distinct={(closure or {}).get('distinct_signatures')} "
            f"repeat={(closure or {}).get('repeated_ratio', 1.0):.2f}",
        )
        variant_counts = (closure or {}).get("variant_counts", [0, 0, 0])
        variants_used = sum(1 for v in variant_counts if v > 0)
        check(
            f"{label}: closure uses >=2 structural variants",
            variants_used >= 2,
            f"variant counts {variant_counts}",
        )
        style_counts = (closure or {}).get("style_counts") or {}
        panel_weight = form_weights.get("panel", 0.0)
        non_panel_weight = 1.0 - panel_weight
        if panel_weight > 0.5 and non_panel_weight > 0.10:
            style_ok = style_counts.get("panel", 0) > 0 and style_counts.get("stone", 0) > 0
            style_detail = f"panel-majority world expects mixed room styles: {style_counts}"
        elif panel_weight <= 0.5:
            style_ok = style_counts.get("panel", 0) == 0
            style_detail = f"stone/wood world keeps no panel-style chamber: {style_counts}"
        else:
            style_ok = True
            style_detail = f"styles {style_counts}"
        check(f"{label}: per-chamber style follows observed material form", style_ok, style_detail)
        wood_weight = form_weights.get("wood", 0.0)
        if wood_weight > 0.05:
            wood_chambers = sum(
                1 for chamber in chambers if chamber.get("form") == 1
            )
            check(
                f"{label}: wood-form themes appear in closure chambers",
                wood_chambers > 0,
                f"wood weight {wood_weight:.2f}, wood chambers {wood_chambers}/{len(chambers)}",
            )
        widths = [c.get("width", 0.0) for c in chambers]
        lengths = [c.get("length", 0.0) for c in chambers]
        heights = [c.get("height", 0.0) for c in chambers]
        dims_ok = (
            len(set(round(v, 1) for v in widths)) >= 2
            and len(set(round(v, 1) for v in lengths)) >= 2
            and len(set(round(v, 1) for v in heights)) >= 2
        )
        check(
            f"{label}: closure chamber proportions vary (width/length/height)",
            dims_ok,
            f"width {min(widths, default=0):.1f}..{max(widths, default=0):.1f}, "
            f"length {min(lengths, default=0):.1f}..{max(lengths, default=0):.1f}, "
            f"height {min(heights, default=0):.1f}..{max(heights, default=0):.1f}",
        )

    report = {
        "schema": "rheo-world-diversity-gate/1",
        "harness": "scripts/world_diversity_gate.py",
        "rows": rows,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = [
        "# World diversity gate",
        "",
        f"- checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{report['pass']}**",
        "",
        "## Checks",
        "",
    ]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(f"report: {OUT / 'report.json'}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
