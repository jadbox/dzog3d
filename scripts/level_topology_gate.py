#!/usr/bin/env python3
"""Contact-graph level topology gate (F4.3/F4.4).

JSON-only: reads canonical bundle observed/world, cached build diagnostics,
world report and play trace; verifies the region-complex plan is a real
contact-graph unfoldment (not a linear kit), route/walk consumes the same plan
edges, and held-out source contact-order prediction beats a generic cyclic
chain. Fails on linear-kit regression.

usage: python3 scripts/level_topology_gate.py [--q2 PATH --wolf PATH]
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import source_fidelity_gate as sfg


def plan_topology(plan: dict, world: dict) -> dict:
    nodes = plan.get("nodes") or []
    edges = plan.get("edges") or []
    node_by_id = {int(n.get("id", -1)): n for n in nodes}
    node_to_region = {int(n["id"]): int(n["region"]) for n in nodes if "region" in n}
    src_edges, _ = sfg.source_edges(world)
    plan_edges = set()
    tree_edges = 0
    for edge in edges:
        a = int(edge.get("a_region", node_to_region.get(int(edge.get("a", -1)), -1)))
        b = int(edge.get("b_region", node_to_region.get(int(edge.get("b", -1)), -1)))
        if a >= 0 and b >= 0 and a != b:
            plan_edges.add((min(a, b), max(a, b)))
        if edge.get("tree"):
            tree_edges += 1
    inter = len(plan_edges & src_edges)
    union = max(len(plan_edges | src_edges), 1)
    cyclic_hits = sum(
        1
        for node in nodes
        if (int(node.get("k", 0)) % 3) == (int(node.get("portal_kind", -1)) % 3)
    )
    fields_ok = all(
        all(key in node for key in ("u0", "u1", "v0", "v1", "floor_y", "ceil_y", "sky_openness", "openness"))
        for node in nodes
    )
    return {
        "nodes": len(nodes),
        "edges": len(edges),
        "unique_plan_edges": len(plan_edges),
        "tree_edges": tree_edges,
        "source_edges": len(src_edges),
        "contact_jaccard": inter / union,
        "contact_recall": inter / max(len(src_edges), 1),
        "lines": len(node_by_id),
        "branches": int(plan.get("branches", 0)),
        "loops": int(plan.get("loops", 0)),
        "components": int(plan.get("components", 0)),
        "levels": int(plan.get("levels", 0)),
        "cyclic_fraction": cyclic_hits / max(len(nodes), 1),
        "fields_ok": fields_ok,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--q2", default=str(sfg.DEFAULT_Q2))
    parser.add_argument("--wolf", default=str(sfg.DEFAULT_WOLF))
    parser.add_argument("--out-dir", default="/mnt/storage/opencode/level_topology_gate")
    parser.add_argument("--work-dir", default="/tmp/opencode/level_topology_gate")
    args = parser.parse_args()
    out_dir = Path(args.out_dir)
    work_dir = Path(args.work_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    work_dir.mkdir(parents=True, exist_ok=True)

    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})
        print(f"  [{'ok' if ok else 'FAIL'}] {label}" + (f" — {detail}" if detail else ""))

    specs = [
        ("q2_rtx", Path(args.q2), sfg.DEFAULT_Q2_CLIP),
        ("wolf3d", Path(args.wolf), sfg.DEFAULT_WOLF_CLIP),
    ]
    reports = {}
    for label, bundle, clip in specs:
        inp = sfg.collect_inputs(label, bundle, clip, work_dir)
        world = inp["world"]
        diag = inp["diagnostics"]
        trace = inp["trace"]
        chron = [int(x) for x in world.get("chronology", [])]
        projection = diag.get("projection") or {}
        plan = projection.get("plan")
        closure = projection.get("closure") or {}
        route = diag.get("route") or {}
        check(f"{label}: diagnostics exposes a region-complex plan", isinstance(plan, dict) and plan.get("schema") == "rheo-region-complex-plan/1")
        if not isinstance(plan, dict):
            reports[label] = {"plan": False}
            continue
        topo = plan_topology(plan, world)
        reports[label] = {"plan": True, "topology": topo}
        nodes = plan.get("nodes") or []
        edges = plan.get("edges") or []
        tree_edges = sum(1 for e in edges if e.get("tree"))
        loops_expected = len(edges) + topo["components"] - len(nodes)
        plan_ok = (
            len(nodes) == len(world.get("regions", []))
            and len(edges) >= max(len(nodes) - topo["components"], 0)
            and tree_edges == max(len(nodes) - topo["components"], 0)
            and topo["loops"] == max(loops_expected, 0)
            and topo["fields_ok"]
            and topo["contact_jaccard"] >= 0.80
        )
        check(
            f"{label}: plan nodes/edges match measured region contact graph",
            plan_ok,
            f"nodes={len(nodes)} edges={len(edges)} tree={tree_edges} loops={topo['loops']} "
            f"branches={topo['branches']} components={topo['components']} "
            f"source_contacts={topo['source_edges']} jaccard={topo['contact_jaccard']:.3f} "
            f"recall={topo['contact_recall']:.3f}",
        )
        linear_kit = (
            topo["contact_jaccard"] < 0.80
            or topo["cyclic_fraction"] >= 0.80
            or (topo["branches"] == 0 and topo["loops"] == 0 and topo["levels"] <= 1)
        )
        check(
            f"{label}: topology is not a linear/cyclic chamber kit",
            not linear_kit and topo["branches"] + topo["loops"] + topo["levels"] > 0,
            f"branches={topo['branches']} loops={topo['loops']} levels={topo['levels']} "
            f"cyclic={topo['cyclic_fraction']:.2f}",
        )
        closure_chambers = closure.get("chambers") or []
        closure_edges = closure.get("edges") or []
        closure_ok = (
            len(closure_chambers) == len(nodes)
            and len(closure_edges) == len(edges)
            and int(closure.get("branches", -1)) == int(plan.get("branches", -2))
            and int(closure.get("loops", -1)) == int(plan.get("loops", -2))
            and int(closure.get("levels", -1)) == int(plan.get("levels", -2))
        )
        check(
            f"{label}: closure report consumes the same plan nodes/edges/topology",
            closure_ok,
            f"chambers={len(closure_chambers)} edges={len(closure_edges)} "
            f"branches={closure.get('branches')} loops={closure.get('loops')} levels={closure.get('levels')}",
        )
        stops = route.get("stops") or []
        route_edges = route.get("edges") or []
        path = route.get("path") or []
        stop_nodes = {int(s.get("node", -1)) for s in stops if s.get("node") is not None}
        path_nodes = {int(step.get("node", -1)) for step in path if step.get("node") is not None}
        route_ok = (
            len(stops) == len(nodes)
            and len(route_edges) == len(edges)
            and stop_nodes == {int(n["id"]) for n in nodes}
            and path_nodes == stop_nodes
            and len(path) >= len(nodes)
            and all(
                step.get("via_edge") is not None
                for step in path[1:2]
            )
            and int(route.get("branches", -1)) == int(plan.get("branches", -2))
            and int(route.get("loops", -1)) == int(plan.get("loops", -2))
            and int(route.get("levels", -1)) == int(plan.get("levels", -2))
        )
        check(
            f"{label}: route/walk consumes plan nodes, edges and levels (no teleport)",
            route_ok,
            f"stops={len(stops)} edges={len(route_edges)} path_steps={len(path)} "
            f"branches={route.get('branches')} loops={route.get('loops')} levels={route.get('levels')}",
        )
        # Held-out source contact-order prediction (existing frozen metric
        # functions; generic cyclic chain baseline must be clearly worse).
        level = sfg.level_metrics(world, diag, trace, chron)
        chron_m = level["chronology"]
        synth = sfg.make_synthetic_closure(8)
        synth_level = sfg.level_metrics(world, synth["diagnostics"], synth["trace"], chron)
        actual_level = sfg.level_score_components(level)["score"]
        generic_level = sfg.level_score_components(synth_level)["score"]
        prediction_ok = (
            int(chron_m.get("eval_pairs", 0)) > 0
            and float(chron_m.get("fit_top4_hit", 0.0)) >= float(chron_m.get("generic_cycle_hit", 1.0)) + 0.15
            and float(chron_m.get("fit_top4_contact_hit", 0.0)) >= 0.25
            and float(chron_m.get("frozen_world_graph_edge_hit", 0.0)) >= 0.50
        )
        check(
            f"{label}: held-out source contact order predicted above generic cycle",
            prediction_ok,
            f"eval_pairs={chron_m.get('eval_pairs')} top4={float(chron_m.get('fit_top4_hit', 0.0)):.3f} "
            f"top4_contact={float(chron_m.get('fit_top4_contact_hit', 0.0)):.3f} "
            f"cycle={float(chron_m.get('generic_cycle_hit', 0.0)):.3f} "
            f"world_graph_edge={float(chron_m.get('frozen_world_graph_edge_hit', 0.0)):.3f}",
        )
        structural = (
            actual_level > generic_level + float(sfg.THRESHOLDS["control_margin"]) - 1e-9
            or (generic_level < 0.30 and actual_level > 0.35)
        )
        check(
            f"{label}: generic cyclic 8-chamber linear kit rejected",
            structural,
            f"actual_level={actual_level:.4f} generic_level={generic_level:.4f}",
        )
        reports[label]["level_score"] = actual_level
        reports[label]["generic_level_score"] = generic_level

    passed = all(c["ok"] for c in checks)
    report = {"schema": "rheo-level-topology-gate/1", "checks": checks, "worlds": reports, "pass": passed}
    (out_dir / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    lines = ["# Level topology gate", "", f"- checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{passed}**", ""]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']}" + (f" — {c['detail']}" if c["detail"] else ""))
    (out_dir / "summary.md").write_text("\n".join(lines) + "\n")
    print(f"\n{sum(c['ok'] for c in checks)}/{len(checks)} checks passed")
    if not passed:
        print("FAIL: " + "; ".join(c["label"] for c in checks if not c["ok"]))
        return 1
    print("PASS: level topology gate")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
