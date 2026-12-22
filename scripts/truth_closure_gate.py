#!/usr/bin/env python3
"""Truth-closure ledger: one structured digest over the two truth gaps.

Reads the measured reports (source fidelity, residual, held-out truth,
ontology sweep, cascade parity, optional interventions), hashes every artifact
as provenance, and derives a movement digest over semantic content only so
volatile paths and timings cannot move it. `--baseline` records an open
ledger; default mode requires the ontology sweep to be green.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCHEMA = "rheo-truth-closure-ledger/1"
DEFAULT_OUT = "/mnt/storage/opencode/truth_closure/ledger.json"
ARTS = {
    "source_fidelity": "/mnt/storage/opencode/source_fidelity/source_fidelity.json",
    "residual_fidelity": "/mnt/storage/opencode/source_fidelity/residual_fidelity.json",
    "heldout_truth": "/mnt/storage/opencode/truth_closure/heldout_truth.json",
    "ontology_sweep": "/mnt/storage/opencode/truth_closure/ontology_sweep.json",
    "cascade_parity": "/mnt/storage/opencode/truth_closure/cascade_parity.json",
    "interventions": "/mnt/storage/opencode/truth_closure/interventions.json",
    "coherence_q2": "/mnt/storage/opencode/coherence/q2_rtx/observed_span_full/ledger.json",
    "coherence_wolf": "/mnt/storage/opencode/coherence/wolf30_501/observed_span_full/ledger.json",
    "coherence_doom2": "/mnt/storage/opencode/coherence/doom2_238/observed_span_full/ledger.json",
    "coherence_raptor": "/mnt/storage/opencode/coherence/raptor_124/observed_span_full/ledger.json",
    "coherence_pacman": "/mnt/storage/opencode/coherence/pacman_30/observed_span_full/ledger.json",
    "coherence_smb3": "/mnt/storage/opencode/coherence/smb3_90/observed_span_full/ledger.json",
    "coherence_levels_q2": "/mnt/storage/opencode/coherence/levels/free_roam_q2.json",
    "coherence_levels_wolf": "/mnt/storage/opencode/coherence/levels/free_roam_wolf.json",
    "coherence_levels_doom2": "/mnt/storage/opencode/coherence/levels/free_roam_doom.json",
    "coherence_levels_raptor": "/mnt/storage/opencode/coherence/levels/free_roam_raptor.json",
    "coherence_levels_pacman": "/mnt/storage/opencode/coherence/levels/free_roam_pacman.json",
    "coherence_levels_smb3": "/mnt/storage/opencode/coherence/levels/free_roam_smb3.json",
    "free_roam_q2": "/mnt/storage/opencode/truth_closure/free_roam.json",
    "free_roam_wolf": "/mnt/storage/opencode/coherence/wolf30_501/free_roam.json",
    "free_roam_doom2": "/mnt/storage/opencode/coherence/doom2_238/free_roam.json",
    "free_roam_raptor": "/mnt/storage/opencode/coherence/raptor_124/free_roam.json",
    "free_roam_pacman": "/mnt/storage/opencode/coherence/pacman_30/free_roam.json",
    "free_roam_smb3": "/mnt/storage/opencode/coherence/smb3_90/free_roam.json",
    "holomovement_inverse": "/mnt/storage/opencode/truth_closure/holomovement_inverse.json",
    "holomovement_renderer": "/mnt/storage/opencode/truth_closure/holomovement_renderer.json",
    "holomovement_audit": "/mnt/storage/opencode/truth_closure/holomovement_audit.json",
}


def sha(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)


def digest(value) -> str:
    return hashlib.sha256(canonical(value).encode()).hexdigest()


def summarize(name: str, data: dict) -> dict:
    """Extract semantic measurements; never include paths, roots or timings."""
    if name == "source_fidelity":
        worlds = {}
        for label, row in (data.get("baseline_comparison") or {}).get("worlds", {}).items():
            worlds[label] = {
                "overall_gap": row.get("overall", {}).get("current_gap"),
                "overall_score": row.get("overall", {}).get("current_score"),
                "delta": row.get("overall", {}).get("delta"),
            }
        heldout = {}
        for label, row in (data.get("heldout") or {}).get("worlds", {}).items():
            heldout[label] = {
                "split_digest": row.get("split_digest"),
                "truth_score": row.get("truth_score"),
                "truth_gap": row.get("truth_gap"),
                "in_fit_gap": row.get("in_fit_gap"),
                "holdout_axis_gaps": row.get("holdout_axis_gaps"),
            }
        return {
            "schema": data.get("schema"),
            "weights_digest": data.get("weights_digest"),
            "pass": data.get("pass"),
            "worlds": worlds,
            "heldout": heldout,
            "controls": sorted((data.get("controls") or {}).keys()),
            "checks": [
                {"label": c.get("label"), "ok": c.get("ok")}
                for c in data.get("checks", [])
            ],
        }
    if name == "residual_fidelity":
        canonical_rows = {}
        for label, row in (data.get("canonical") or {}).items():
            matched = row.get("matched", {})
            shuffled = row.get("control_shuffled", {})
            canonical_rows[label] = {
                "residual": matched.get("residual"),
                "heldout": matched.get("heldout"),
                "acceptance_binding": matched.get("acceptance_binding"),
                "shuffled_heldout": shuffled.get("heldout"),
                "shuffled_acceptance_binding": shuffled.get("acceptance_binding"),
            }
        return {
            "schema": data.get("schema"),
            "canonical": canonical_rows,
            "controls": sorted((data.get("controls") or {}).keys()),
        }
    if name == "heldout_truth":
        worlds = {}
        for label, row in (data.get("worlds") or {}).items():
            worlds[label] = {
                "split_digest": row.get("split_digest"),
                "fit_cameras": row.get("fit_cameras"),
                "holdout_cameras": row.get("holdout_cameras"),
                "fit_used": row.get("fit_used"),
                "holdout_used": row.get("holdout_used"),
                "fit_mean": row.get("fit", {}).get("mean"),
                "holdout_mean": row.get("holdout", {}).get("mean"),
                "fit_composite": row.get("fit_composite"),
                "holdout_composite": row.get("holdout_composite"),
                "controls": {
                    name: {
                        "composite_gap": (control.get("composite") or {}).get("composite_gap"),
                        "mean": control.get("mean"),
                    }
                    for name, control in (row.get("controls") or {}).items()
                },
                "observer_residual": row.get("observer_residual"),
                "repeat_ok": row.get("repeat_ok"),
            }
        seed_controls = {
            name: {
                "base_label": row.get("base_label"),
                "kind": row.get("kind"),
                "eval_env": row.get("eval_env"),
                "matched_gap": row.get("matched_gap"),
                "control_gap": row.get("control_gap"),
                "margin": row.get("margin"),
                "required_margin": row.get("required_margin"),
                "ok": row.get("ok"),
                "matched_bundle_sha256": row.get("matched_bundle_sha256"),
                "control_bundle_sha256": row.get("control_bundle_sha256"),
                "repeat_ok": row.get("repeat_ok"),
            }
            for name, row in (data.get("seed_controls") or {}).items()
        }
        return {
            "schema": data.get("schema"),
            "pass": data.get("pass"),
            "fit_test_policy": data.get("fit_test_policy"),
            "weights_digest": data.get("weights_digest"),
            "control_margin": data.get("control_margin"),
            "seed_control_margin": data.get("seed_control_margin"),
            "seed_controls": seed_controls,
            "worlds": worlds,
        }
    if name == "ontology_sweep":
        return {
            "schema": data.get("schema"),
            "verdict": data.get("verdict"),
            "witnesses": data.get("witnesses"),
            "by_category": data.get("by_category"),
            "digest": data.get("digest"),
        }
    if name == "cascade_parity":
        field = data.get("field", data.get("refined", {}))
        return {
            "schema": data.get("schema"),
            "verdict": data.get("verdict"),
            "edge_mismatch_px": data.get("edge_mismatch_px"),
            "edge_peak_diff": data.get("edge_peak_diff"),
            "checks": [{"label": c.get("label"), "ok": c.get("ok")} for c in data.get("checks", [])],
            "field": {k: field.get(k) for k in (
                "key_mode", "key_lights", "field_emitters", "gi_bounces", "field_2x_ratio")},
        }
    if name == "interventions":
        seed_controls = {
            name: {
                "matched_mean_abs": row.get("matched_mean_abs"),
                "control_mean_abs": row.get("control_mean_abs"),
                "delta_margin": row.get("delta_margin"),
                "required_margin": row.get("required_margin"),
                "ok": row.get("ok"),
                "matched_bundle_sha256": row.get("matched_bundle_sha256"),
                "control_bundle_sha256": row.get("control_bundle_sha256"),
            }
            for name, row in (data.get("seed_controls") or {}).items()
        }
        return {
            "schema": data.get("schema"),
            "pass": data.get("pass"),
            "outcomes": data.get("outcomes"),
            "seed_controls": seed_controls,
            "seed_control_margin": data.get("seed_control_margin"),
            "checks": [{"label": c.get("label"), "ok": c.get("ok")} for c in data.get("checks", [])],
        }
    if name.startswith("coherence_") and not name.startswith("coherence_levels_"):
        instruments = data.get("instruments") or {}

        def inst(key: str) -> dict:
            return instruments.get(key) or {}

        def matched(key: str) -> dict:
            row = inst(key).get("matched") or {}
            return {
                metric: (row.get(metric) or {}).get("mean")
                for metric in ("mae", "ssim", "i1_score", "pset_similarity")
            }

        i1 = inst("I1")
        i2 = inst("I2")
        i3 = inst("I3")
        i4 = inst("I4")
        i5 = inst("I5")
        return {
            "schema": data.get("schema"),
            "label": data.get("label"),
            "ledger_digest": data.get("ledger_digest"),
            "pass": data.get("pass"),
            "I1": {"pass": i1.get("pass"), "status": i1.get("status"),
                   "matched": matched("I1"), "controls_pass": i1.get("controls_pass")},
            "I2": {"pass": i2.get("pass"), "status": i2.get("status"),
                   "seed_heldout": i2.get("seed_heldout"),
                   "matched": matched("I2"), "controls_pass": i2.get("controls_pass")},
            "I3": {"pass": i3.get("pass"), "status": i3.get("status"),
                   "axes": i3.get("axes"), "controls_pass": i3.get("controls_pass")},
            "I4": {"pass": i4.get("pass"), "status": i4.get("status"),
                   "reachable_fraction": i4.get("reachable_fraction"),
                   "checks": i4.get("checks")},
            "I5": {"pass": i5.get("pass"), "status": i5.get("status"),
                   "checks": i5.get("checks")},
        }
    if name.startswith("coherence_levels_"):
        levels = data.get("levels") or {}
        start = levels.get("observed_start") or {}
        span = levels.get("observed_span") or {}
        identity = levels.get("continuation_identity") or {}
        structure = levels.get("continuation_structure") or {}
        return {
            "schema": data.get("schema"),
            "label": data.get("label"),
            "pass": data.get("pass"),
            "complete": data.get("complete"),
            "pending": data.get("pending"),
            "observed_start": {
                "pass": start.get("pass"),
                "i1_score": start.get("i1_score"),
            },
            "observed_span": {
                "available": span.get("available"),
                "pass": span.get("pass"),
                "ledger_digest": span.get("ledger_digest"),
            },
            "continuation_identity": {
                "pass": identity.get("pass"),
                "axes": identity.get("axes"),
            },
            "continuation_structure": {
                "pass": structure.get("pass"),
                "axes": structure.get("axes"),
                "visual_retention": structure.get("visual_retention"),
            },
            "digest": data.get("digest"),
        }
    if name.startswith("free_roam_"):
        portal = (data.get("portal") or {}).get("continuation") or {}
        temporal = data.get("temporal") or {}
        actions = data.get("free_actions") or {}
        return {
            "schema": data.get("schema"),
            "pass": data.get("pass"),
            "reachable_fraction": data.get("reachable_fraction"),
            "checks": data.get("checks"),
            "temporal": {
                "median_adjacent_mae": temporal.get("median_adjacent_mae"),
                "max_adjacent_mae": temporal.get("max_adjacent_mae"),
                "max_black_fraction": temporal.get("max_black_fraction"),
            },
            "portal": {
                "visited_regions": (data.get("portal") or {}).get("visited_regions"),
                "continuation": {
                    "pset_similarity": portal.get("pset_similarity"),
                    "max_black_fraction": portal.get("max_black_fraction"),
                    "mean_luma": portal.get("mean_luma"),
                },
            },
            "free_actions": {
                "mean_abs_delta": actions.get("mean_abs_delta"),
                "zero_control_delta": actions.get("zero_control_delta"),
                "same_world_digest": actions.get("same_world_digest"),
            },
        }
    if name == "holomovement_audit":
        return {
            "schema": data.get("schema"),
            "verdict": data.get("verdict"),
            "legacy_witnesses": data.get("legacy_witnesses"),
            "by_category": data.get("by_category"),
            "missing_core_laws": data.get("missing_core_laws"),
            "digest": data.get("digest"),
        }
    if name == "holomovement_renderer":
        worlds = {}
        for label, row in (data.get("worlds") or {}).items():
            worlds[label] = {
                "pass": row.get("pass"),
                "regions": row.get("regions"),
                "observed_regions": row.get("observed_regions"),
                "inferred_regions": row.get("inferred_regions"),
                "luma_mean": row.get("luma_mean"),
                "luma_contrast": row.get("luma_contrast"),
                "saturation": row.get("saturation"),
                "material_luma": row.get("material_luma"),
                "classical_limit_residual": row.get("classical_limit_residual"),
                "world_sha256": row.get("world_sha256"),
            }
        return {
            "schema": data.get("schema"),
            "verdict": data.get("verdict"),
            "pass": data.get("pass"),
            "aggregate_classical_limit_residual": data.get("aggregate_classical_limit_residual"),
            "digest": data.get("digest"),
            "worlds": worlds,
        }
    if name == "holomovement_inverse":
        worlds = {}
        for label, row in (data.get("worlds") or {}).items():
            worlds[label] = {
                "pass": row.get("pass"),
                "baseline_global_error": row.get("baseline_global_error"),
                "candidate_error": row.get("candidate_error"),
                "persistence_control_error": row.get("persistence_control_error"),
                "shuffled_control_error": row.get("shuffled_control_error"),
                "baseline_order_error": row.get("baseline_order_error"),
                "candidate_order_error": row.get("candidate_order_error"),
                "shuffled_order_error": row.get("shuffled_order_error"),
                "improvement": row.get("improvement"),
                "alpha": row.get("alpha"),
                "heldout_transitions": row.get("heldout_transitions"),
                "seed_digest": row.get("seed_digest"),
                "world_sha256": row.get("world_sha256"),
            }
        return {
            "schema": data.get("schema"),
            "verdict": data.get("verdict"),
            "pass": data.get("pass"),
            "aggregate_improvement": data.get("aggregate_improvement"),
            "digest": data.get("digest"),
            "worlds": worlds,
        }
    return {"keys": sorted(data.keys())}


def build_ledger(artifacts: dict[str, Path]) -> dict:
    provenance = {}
    summaries = {}
    missing = []
    for name, path in artifacts.items():
        if not path.exists():
            missing.append(name)
            continue
        data = json.loads(path.read_text())
        provenance[name] = {"sha256": sha(path), "schema": data.get("schema")}
        summaries[name] = summarize(name, data)
    movement = digest(summaries)
    checks = []
    checks.append({"label": "all required truth artifacts present",
                   "ok": not any(name in missing for name in (
                       "source_fidelity", "residual_fidelity", "heldout_truth", "ontology_sweep"))})
    if "heldout_truth" in summaries:
        h = summaries["heldout_truth"]
        checks.append({"label": "held-out split recorded for every world",
                       "ok": bool(h.get("worlds")) and all(
                           row.get("split_digest") and row.get("fit_used") and row.get("holdout_used")
                           and row.get("repeat_ok") for row in h["worlds"].values()),
                       "detail": sorted((h.get("worlds") or {}).keys())})
        checks.append({"label": "held-out composite gap present for every world",
                       "ok": bool(h.get("worlds")) and bool(h.get("weights_digest")) and all(
                           isinstance((row.get("holdout_composite") or {}).get("composite_gap"), (int, float))
                           for row in h["worlds"].values()),
                       "detail": f"weights={h.get('weights_digest')} "
                                 f"worlds={sorted((h.get('worlds') or {}).keys())}"})
        if h.get("seed_controls"):
            checks.append({
                "label": "seed controls satisfy per-control held-out gap policy",
                "ok": all(
                    row.get("ok") is True
                    and isinstance(row.get("margin"), (int, float))
                    and isinstance(row.get("required_margin"), (int, float))
                    and row["margin"] >= row["required_margin"] - 1e-9
                    and (row.get("kind") != "scope_guard" or row["required_margin"] >= 0.0)
                    for row in h["seed_controls"].values()
                ),
                "detail": ", ".join(
                    f"{name}[{row.get('kind') or 'seed_ablation'}]:"
                    f"{row.get('margin'):+.4f}>={row.get('required_margin'):.2f}"
                    if isinstance(row.get("margin"), (int, float)) else f"{name}:invalid"
                    for name, row in sorted(h["seed_controls"].items())
                ),
            })
    if "residual_fidelity" in summaries:
        r = summaries["residual_fidelity"]
        canonical = r.get("canonical") or {}
        checks.append({"label": "accepted residuals bind to held-out error decline",
                       "ok": bool(canonical) and all(
                           (row.get("acceptance_binding") or {}).get("heldout_error_fell") is True
                           and (row.get("acceptance_binding") or {}).get("observer_accepted") is True
                           for row in canonical.values()),
                       "detail": sorted(canonical.keys())})
    if "ontology_sweep" in summaries:
        o = summaries["ontology_sweep"]
        checks.append({"label": "ontology sweep green (no parallel transport/role witness)",
                       "ok": o.get("verdict") == "green" and o.get("witnesses") == 0,
                       "detail": f"verdict={o.get('verdict')} witnesses={o.get('witnesses')}"})
    if "cascade_parity" in summaries:
        c = summaries["cascade_parity"]
        checks.append({"label": "cascade edge parity and 2x invariance green",
                       "ok": c.get("verdict") == "green",
                       "detail": f"verdict={c.get('verdict')} px={c.get('edge_mismatch_px')}"})
    if "interventions" in summaries:
        i = summaries["interventions"]
        checks.append({"label": "intervention outcomes available and pass",
                       "ok": bool(i.get("pass")),
                       "detail": f"pass={i.get('pass')}"})
        if i.get("seed_controls"):
            checks.append({
                "label": "seed negative controls diverge from matched lamp response by frozen margin",
                "ok": all(
                    row.get("ok") is True
                    and isinstance(row.get("delta_margin"), (int, float))
                    and isinstance(row.get("required_margin"), (int, float))
                    and row["delta_margin"] >= row["required_margin"] - 1e-9
                    for row in i["seed_controls"].values()
                ),
                "detail": ", ".join(
                    f"{name}:{row.get('delta_margin'):+.4f}>={row.get('required_margin'):.2f}"
                    if isinstance(row.get("delta_margin"), (int, float)) else f"{name}:invalid"
                    for name, row in sorted(i["seed_controls"].items())
                ),
            })
    coherence = {
        k: v for k, v in summaries.items()
        if k.startswith("coherence_") and not k.startswith("coherence_levels_")
    }
    if coherence:
        required = ("I1", "I2", "I3", "I4", "I5")
        checks.append({
            "label": "all canonical source-seed coherence ledgers pass I1–I5",
            "ok": len(coherence) >= 6 and all(
                row.get("pass") is True
                and all((row.get(key) or {}).get("pass") is True for key in required)
                for row in coherence.values()
            ),
            "detail": ", ".join(
                f"{name}:{(row.get('ledger_digest') or '')[:12]}"
                for name, row in sorted(coherence.items())
            ),
        })
    levels = {k: v for k, v in summaries.items() if k.startswith("coherence_levels_")}
    if levels:
        checks.append({
            "label": "all six multi-level free-roam coherence reports pass L0–L3",
            "ok": len(levels) >= 6 and all(
                row.get("pass") is True and row.get("complete") is True
                and not row.get("pending")
                for row in levels.values()
            ),
            "detail": ", ".join(
                f"{name}:{'pass' if row.get('pass') else 'fail'}"
                f"(vis={(row.get('continuation_identity') or {}).get('axes', {}).get('visual_score')},"
                f"i1={(row.get('continuation_structure') or {}).get('axes', {}).get('best_i1_score')})"
                for name, row in sorted(levels.items())
            ),
        })
    free_roam = {k: v for k, v in summaries.items() if k.startswith("free_roam_")}
    if free_roam:
        checks.append({
            "label": "all free-roam reports pass nine checks",
            "ok": len(free_roam) >= 4 and all(
                row.get("pass") is True
                and isinstance(row.get("checks"), dict)
                and len(row["checks"]) == 9
                and all(bool(ok) for ok in row["checks"].values())
                for row in free_roam.values()
            ),
            "detail": ", ".join(sorted(free_roam.keys())),
        })
    if "holomovement_inverse" in summaries:
        h = summaries["holomovement_inverse"]
        checks.append({
            "label": "holomovement inverse held-out panel beats p-set/order global closure, persistence and frame-shuffle controls",
            "ok": h.get("pass") is True
            and h.get("verdict") == "pass"
            and isinstance(h.get("aggregate_improvement"), (int, float))
            and h["aggregate_improvement"] > 0.0
            and bool(h.get("worlds"))
            and all((row or {}).get("pass") is True for row in h["worlds"].values()),
            "detail": f"aggregate_improvement={h.get('aggregate_improvement')} digest={(h.get('digest') or '')[:12]}",
        })
    if "holomovement_audit" in summaries:
        h = summaries["holomovement_audit"]
        checks.append({
            "label": "holomovement audit passes with zero legacy witnesses and no missing core laws",
            "ok": h.get("verdict") == "pass"
            and h.get("legacy_witnesses") == 0
            and not (h.get("missing_core_laws") or [])
            and bool(h.get("digest")),
            "detail": f"witnesses={h.get('legacy_witnesses')} digest={(h.get('digest') or '')[:12]}",
        })
    if "holomovement_renderer" in summaries:
        h = summaries["holomovement_renderer"]
        checks.append({
            "label": "holomovement core pre-space visibility/radiance/material projection passes with recorded classical-limit residual",
            "ok": h.get("pass") is True
            and h.get("verdict") == "pass"
            and isinstance(h.get("aggregate_classical_limit_residual"), (int, float))
            and h["aggregate_classical_limit_residual"] >= 0.0
            and bool(h.get("worlds"))
            and all((row or {}).get("pass") is True for row in h["worlds"].values()),
            "detail": f"residual={h.get('aggregate_classical_limit_residual')} digest={(h.get('digest') or '')[:12]}",
        })
    return {
        "schema": SCHEMA,
        "artifacts": provenance,
        "summaries": summaries,
        "missing": missing,
        "checks": checks,
        "movement_digest": movement,
        "status": "green" if all(c["ok"] for c in checks) else "open",
    }


def self_test() -> int:
    base = {
        "source_fidelity": {"schema": "s", "worlds": {"q2": {"overall_gap": 0.39}}},
        "ontology_sweep": {"schema": "o", "verdict": "red", "witnesses": 167},
        "heldout_truth": {"schema": "h", "worlds": {"q2": {"split_digest": "abc", "fit_mean": {"ssim": 0.4}}}},
    }
    moved = json.loads(json.dumps(base))
    moved["_path"] = "/somewhere/else"
    moved["_timing"] = 123.4
    if digest(base) != digest({k: v for k, v in moved.items() if not k.startswith("_")}):
        print("ledger self-test: volatile path/timing moved the digest")
        return 1
    changed = json.loads(json.dumps(base))
    changed["ontology_sweep"]["witnesses"] = 166
    if digest(base) == digest(changed):
        print("ledger self-test: semantic change did not move the digest")
        return 1
    print("ledger self-test: volatile path/timing stable, semantic change moves digest")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", default=DEFAULT_OUT)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    artifacts = {name: Path(path) for name, path in ARTS.items()}
    ledger = build_ledger(artifacts)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(ledger, indent=2) + "\n")
    print(f"truth closure ledger: {ledger['status']} movement {ledger['movement_digest'][:12]} "
          f"artifacts {sorted(ledger['artifacts'])} missing {ledger['missing']}")
    if args.baseline:
        return 0
    return 0 if ledger["status"] == "green" else 1


if __name__ == "__main__":
    sys.exit(main())
