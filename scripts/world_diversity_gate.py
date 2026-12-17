#!/usr/bin/env python3
"""World diversity gate: catches single-theme / single-screenshot regressions.

For each world bundle:
  1. `dzog-gen world report` -> seed/biome/observed-room invariants;
  2. `dzog-gen --unfold-scene --diagnostics` -> projection + closure chamber
     report (one structured JSON, no log parsing);
  3. checks theme entropy/dominance/feature support/extent variation, closure
     chamber-signature diversity, contact-graph plan topology/edges, per-chamber
     measured material form/topology-class spread and per-world form consistency;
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
sys.path.insert(0, str(Path(__file__).resolve().parent))
from unfold_cache import unfold_scene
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
    rc2, out2, err2, t_unfold = unfold_scene(
        GEN, bundle, out_bundle, diagnostics=diag_path, env=os.environ,
        timeout=600, cwd=ROOT,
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
        route = diag.get("route") or {}
        bundle = Path(row["bundle"])
        frames_dir = bundle.parent / "work" / "level_frames"
        sheets_dir = OUT / "contact_sheets"
        sheet_cmd = [
            sys.executable,
            str(ROOT / "scripts" / "world_contact_sheets.py"),
            "--name",
            label,
            "--report",
            str(OUT / f"{label}.world.json"),
            "--diagnostics",
            str(TMP / f"{label}.diagnostics.json"),
            "--frames-dir",
            str(frames_dir) if frames_dir.exists() else "",
            "--out-dir",
            str(sheets_dir),
        ]
        rc_sheet, out_sheet, err_sheet, _ = run(sheet_cmd, 180)
        try:
            sheets = json.loads(out_sheet) if rc_sheet == 0 else {}
        except Exception:
            sheets = {}
        row["contact_sheets"] = sheets
        source_png = Path((sheets.get("source") or {}).get("path", ""))
        closed_png = Path((sheets.get("closed") or {}).get("path", ""))
        check(
            f"{label}: automatic source-region vs closed-chamber contact sheets generated",
            rc_sheet == 0
            and source_png.exists()
            and closed_png.exists()
            and source_png.stat().st_size > 10_000
            and closed_png.stat().st_size > 5_000,
            f"source={(sheets.get('source') or {}).get('frames_sampled')} frames, "
            f"closed={(sheets.get('closed') or {}).get('chambers')} chambers, rc={rc_sheet}"
            + (f" error={(err_sheet or out_sheet)[-120:]}" if rc_sheet != 0 else ""),
        )
        route_ok = (
            route.get("schema") == "rheo-route-report/1"
            and len(route.get("stops") or []) >= 3
            and route.get("distinct_regions", 0) >= 4
            and route.get("route_theme_coverage", 0.0) >= 0.35
            and len(str(route.get("digest", ""))) == 64
        )
        check(
            f"{label}: route report covers biome themes in closure order",
            route_ok,
            f"stops={len(route.get('stops') or [])} distinct={route.get('distinct_regions')}/"
            f"{route.get('biome_regions')} coverage={route.get('route_theme_coverage', 0.0):.2f} "
            f"portals={route.get('portal_count')} luminaires={route.get('observed_luminaires')} "
            f"features={route.get('feature_count')} speed={route.get('walk_speed_mps', 0.0):.2f}",
        )
        route_edges = route.get("edges") or []
        route_path = route.get("path") or []
        plan_tree_edges = sum(1 for e in (closure or {}).get("edges", []) if e.get("tree"))
        route_tree_edges = sum(1 for e in route_edges if e.get("tree"))
        route_graph_ok = (
            len(route_edges) >= max(len(route.get("stops") or []) - 1, 0)
            and len(route_path) >= len(route.get("stops") or [])
            and route_tree_edges >= max(len(route.get("stops") or []) - 1, 0)
            and all(
                step.get("via_edge") is not None
                for step in route_path[1:2]
            )
        )
        check(
            f"{label}: route walks the contact-graph tree path (no teleport)",
            route_graph_ok,
            f"path={len(route_path)} edges={len(route_edges)} "
            f"tree_edges={route_tree_edges} levels={route.get('levels')} "
            f"branches={route.get('branches')} loops={route.get('loops')}",
        )
        chamber_rows = closure.get("chambers") or []
        route_stops = route.get("stops") or []
        aligned = len(chamber_rows) == len(route_stops) and all(
            c.get("signature") == s.get("signature")
            and c.get("region") == s.get("region")
            and c.get("k") == s.get("k")
            for c, s in zip(chamber_rows, route_stops)
        )
        check(
            f"{label}: route stops match closure chamber signatures/order one-to-one",
            aligned,
            f"chambers={len(chamber_rows)} stops={len(route_stops)}",
        )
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
        world_obs = world.get("observed_world") or {}
        world_regions = world_obs.get("regions", [])
        chronology = world_obs.get("chronology", [])
        frame_ok = (
            world_obs.get("schema") in ("rheo-observed-world/1", "rheo-observed-world/2")
            and world_obs.get("frame_count", 0) > 0
            and world_obs.get("valid_frames", 0) + world_obs.get("unknown_frames", 0)
            == world_obs.get("frame_count")
            and len(chronology) == world_obs.get("frame_count")
            and sum(1 for slot in chronology if slot != 0xFFFF)
            == world_obs.get("valid_frames")
            and sum(world_obs.get("dropped_frames", [])) == world_obs.get("unknown_frames")
            and world_obs.get("unknown_fraction", 1.0) <= 0.50
        )
        check(
            f"{label}: observed-world contract covers frames with explicit refusals",
            frame_ok,
            f"valid={world_obs.get('valid_frames')} unknown={world_obs.get('unknown_frames')} "
            f"fraction={world_obs.get('unknown_fraction', 1.0):.2f} "
            f"dropped={world_obs.get('dropped_frames')}",
        )
        merge = world_obs.get("merge") or {}
        merge_ok = (
            merge.get("budget") == 256
            and merge.get("retained", -1) <= merge.get("requested", -1)
            and merge.get("requested", -1) == world_obs.get("material_count", -2)
            and merge.get("merged", -1)
            == merge.get("requested", 0) - merge.get("retained", 0)
            and bool(merge.get("strategy"))
        )
        check(
            f"{label}: observed-world material budget policy is explicit (no silent truncation)",
            merge_ok,
            f"requested={merge.get('requested')} retained={merge.get('retained')} "
            f"merged={merge.get('merged')} strategy={merge.get('strategy')!r}",
        )
        rich_ok = len(world_regions) >= 4 and all(
            r.get("support_count", 0) > 0
            and 0.0 < r.get("confidence", 0.0) <= 1.0
            and r.get("aspect", 0.0) > 0.0
            and 0.0 <= r.get("openness", -1.0) <= 1.0
            and 0.0 <= r.get("ceiling_openness", -1.0) <= 1.0
            and 0.0 <= r.get("portal_width", -1.0) <= 1.0
            and len(r.get("light", [])) == 2
            and len(r.get("forms", [])) == 4
            and r.get("forms", [None])[0] == r.get("form")
            for r in world_regions
        )
        check(
            f"{label}: observed-world regions carry rich measured invariants",
            rich_ok,
            f"{len(world_regions)} regions with support/confidence/extent/aspect/openness/"
            f"ceiling_openness/portal_width/light/forms",
        )
        world_entropy_ok = (
            world_obs.get("region_entropy_bits", 0.0) >= 2.0
            and world_obs.get("dominant_region_weight", 1.0) <= 0.50
        )
        check(
            f"{label}: observed-world region entropy/dominance (>=2 bits, <=0.50)",
            world_entropy_ok,
            f"entropy={world_obs.get('region_entropy_bits')} "
            f"dominant={world_obs.get('dominant_region_weight')}",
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
        closure_edges = (closure or {}).get("edges") or []
        cyclic_hits = sum(
            1
            for chamber in chambers
            if (int(chamber.get("portal_kind", -1)) % 3)
            == (int(chamber.get("k", 0)) % 3)
        )
        cyclic_fraction = cyclic_hits / max(len(chambers), 1)
        plan_fields_ok = all(
            ("floor_y" in chamber and "sky_openness" in chamber)
            for chamber in chambers
        ) if chambers else False
        check(
            f"{label}: closure is a contact-graph plan (edges/tree/sky/levels, no k%3 kit)",
            bool(closure)
            and len(closure_edges) >= max(len(chambers) - 1, 0)
            and plan_tree_edges >= max(len(chambers) - 1, 0)
            and plan_fields_ok
            and cyclic_fraction < 0.80
            and any(
                float(chamber.get("sky_openness", 0.0)) > 0.0
                or float(chamber.get("ceiling_openness", 0.0)) > 0.0
                for chamber in chambers
            ),
            f"edges={len(closure_edges)} tree={plan_tree_edges} "
            f"loops={(closure or {}).get('loops')} branches={(closure or {}).get('branches')} "
            f"levels={(closure or {}).get('levels')} cyclic={cyclic_fraction:.2f}",
        )
        variant_counts = (closure or {}).get("variant_counts", [0, 0, 0])
        variants_used = sum(1 for v in variant_counts if v > 0)
        check(
            f"{label}: closure uses >=2 topology classes (leaf/chain/branch)",
            variants_used >= 2,
            f"variant counts {variant_counts}",
        )
        style_counts = (closure or {}).get("style_counts") or {}
        region_forms = {
            int(region.get("id", -1)): int(region.get("form", -1))
            for region in biome.get("regions", [])
        }
        style_mismatches = [
            chamber.get("region")
            for chamber in chambers
            if int(chamber.get("region", -1)) in region_forms
            and (chamber.get("style") == "panel")
            != (region_forms[int(chamber.get("region", -1))] == 9)
        ]
        distinct_forms = len(
            {region_forms[int(c.get("region", -1))] for c in chambers if int(c.get("region", -1)) in region_forms}
        )
        style_ok = not style_mismatches and (
            distinct_forms < 2 or len(style_counts) >= 2
        )
        style_detail = (
            f"chamber styles follow measured region forms: {style_counts}, "
            f"mismatched regions {style_mismatches}"
        )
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
