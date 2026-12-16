#!/usr/bin/env python3
"""P1 capture-model refinement gate over the current Q2, Wolf3D and 2D bundles.

Checks the ranked projection-hypothesis bank (5 families), deterministic
point-bootstrap CIs, whitened-Jacobian observability, live capture metrics,
and the synthetic 2D/2.5D/3D controls through the production assessor.
Writes /mnt/storage/opencode/p1_refinement/{report.json,summary.md}.
"""
from __future__ import annotations
import json, os, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
OUT = Path(os.environ.get("P1_REFINEMENT_DIR", "/mnt/storage/opencode/p1_refinement"))
HYPOTHESIS_KINDS = {
    "Perspective",
    "AffineOrthographic",
    "PlanarHomography",
    "Fundamental",
    "Essential",
}
MULTIVIEW_KINDS = {"Perspective", "Fundamental", "Essential"}


def run_json(args: list[str]) -> dict | list:
    proc = subprocess.run([str(GEN), *args], capture_output=True, text=True, timeout=120, cwd=ROOT)
    if proc.returncode != 0:
        raise RuntimeError((proc.stderr or proc.stdout).strip()[:400])
    return json.loads(proc.stdout)


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    bundles = [
        ("q2_rtx", Path(os.environ.get("P1_Q2_BUNDLE", "/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl"))),
        ("wolf3d", Path(os.environ.get("P1_WOLF_BUNDLE", "/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl"))),
        ("raptor_2d", Path(os.environ.get("P1_2D_BUNDLE", "/mnt/storage/opencode/d1_baseline/raptor_2d_holdout.lvl"))),
    ]
    rows = []
    for label, bundle in bundles:
        if not bundle.exists():
            print(f"missing {label} bundle: {bundle}", file=sys.stderr)
            return 2
        model = run_json(["seed", "assess", str(bundle), "--json"])
        hyps = model.get("projection_hypotheses") or []
        boots = model.get("projection_hypothesis_bootstrap") or []
        wo = model.get("whitened_observability") or {}
        rows.append({
            "label": label,
            "bundle": str(bundle),
            "views": model.get("views"),
            "points": model.get("points"),
            "confidence": model.get("confidence"),
            "refusal": model.get("refusal"),
            "hypotheses": [
                {
                    "kind": h.get("kind"),
                    "train_rms_px": h.get("train_rms_px"),
                    "heldout_rms_px": h.get("heldout_rms_px"),
                    "bic": h.get("bic"),
                    "selected": h.get("selected"),
                    "confidence": h.get("confidence"),
                }
                for h in hyps
            ],
            "bootstrap": [
                {
                    "kind": b.get("kind"),
                    "resamples": b.get("resamples"),
                    "mean_heldout_rms_px": b.get("mean_heldout_rms_px"),
                    "ci95_low_px": b.get("ci95_low_px"),
                    "ci95_high_px": b.get("ci95_high_px"),
                }
                for b in boots
            ],
            "whitened_observability": {
                "rank": wo.get("rank"),
                "observations": wo.get("observations"),
                "sigma_px": wo.get("sigma_px"),
                "condition_number": wo.get("condition_number"),
                "singular_values": wo.get("singular_values"),
                "gauge_dim": len(wo.get("gauge_basis") or []),
                "covariance_xx": ((wo.get("covariance") or [[None]])[0] or [None])[0],
            },
            "estimated_focal_px": model.get("estimated_focal_px"),
            "pose_observability_rank": model.get("pose_observability_rank"),
            "center_w": model.get("center_w"),
            "plane_rank": model.get("plane_rank"),
            "geometry_rank": model.get("geometry_rank"),
            "motion_rank": model.get("motion_rank"),
            "depth_spread_ratio": model.get("depth_spread_ratio"),
            "baseline_ratio": model.get("baseline_ratio"),
            "multi_view_tracks": model.get("multi_view_tracks"),
            "full3d_observable": model.get("full3d_observable"),
        })

    controls = run_json(["seed", "capture-controls", "--json"])
    control_rows = [
        {
            "label": row.get("label"),
            "views": (row.get("model") or {}).get("views"),
            "points": (row.get("model") or {}).get("points"),
            "refusal": (row.get("model") or {}).get("refusal"),
            "selected": next(
                (h.get("kind") for h in ((row.get("model") or {}).get("projection_hypotheses") or []) if h.get("selected")),
                None,
            ),
            "subspace": (row.get("subspace") or {}).get("kind"),
        }
        for row in controls
    ]

    checks = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    for row in rows:
        kinds = {h["kind"] for h in row["hypotheses"]}
        selected = next((h for h in row["hypotheses"] if h["selected"]), None)
        check(
            f"{row['label']}: capture assessed without refusal",
            row["refusal"] is None and (row["points"] or 0) > 0 and (row["views"] or 0) > 0,
            f"views={row['views']} points={row['points']} confidence={row['confidence']}",
        )
        SENTINEL = 999.0
        valid_hyps = all(
            h["kind"] in HYPOTHESIS_KINDS
            and h["train_rms_px"] is not None and 0.0 <= float(h["train_rms_px"]) < SENTINEL
            and h["heldout_rms_px"] is not None and 0.0 <= float(h["heldout_rms_px"]) < SENTINEL
            for h in row["hypotheses"]
        )
        check(
            f"{row['label']}: ranked projection bank keeps only valid fits (no sentinel 1000 px)",
            bool(row["hypotheses"]) and valid_hyps and selected is not None,
            f"kinds={sorted(kinds)} selected={selected['kind'] if selected else None} heldout={selected['heldout_rms_px'] if selected else None}",
        )
        boot_kinds = {b["kind"] for b in row["bootstrap"]}
        boot_ok = (
            boot_kinds == kinds
            and all(
                b["resamples"] == 8
                and b["ci95_low_px"] <= b["mean_heldout_rms_px"] <= b["ci95_high_px"]
                and 0.0 <= b["ci95_low_px"] < SENTINEL
                and b["ci95_high_px"] < SENTINEL
                for b in row["bootstrap"]
            )
        )
        check(
            f"{row['label']}: track-bootstrap CIs cover exactly the supported families",
            boot_ok,
            f"resamples={row['bootstrap'][0]['resamples'] if row['bootstrap'] else None} kinds={sorted(boot_kinds)}",
        )
        if row["views"] < 2:
            check(
                f"{row['label']}: single-view capture excludes multi-view hypotheses",
                kinds.isdisjoint(MULTIVIEW_KINDS)
                and selected is not None and selected["kind"] not in MULTIVIEW_KINDS
                and row["multi_view_tracks"] == 0,
                f"kinds={sorted(kinds)} tracks={row['multi_view_tracks']} selected={selected['kind'] if selected else None}",
            )
        else:
            persp = next((h for h in row["hypotheses"] if h["kind"] == "Perspective"), None)
            check(
                f"{row['label']}: multi-view tracks make Perspective non-tautological",
                (row["multi_view_tracks"] or 0) > 0
                and persp is not None
                and float(persp["heldout_rms_px"]) > 0.0,
                f"tracks={row['multi_view_tracks']} perspective_heldout={persp['heldout_rms_px'] if persp else None}",
            )
        wo = row["whitened_observability"]
        check(
            f"{row['label']}: whitened-Jacobian observability reports rank/gauge/covariance",
            wo["rank"] is not None
            and wo["gauge_dim"] == 6 - int(wo["rank"])
            and wo["condition_number"] is not None
            and wo["covariance_xx"] is not None,
            f"rank={wo['rank']}/6 gauge={wo['gauge_dim']} condition={wo['condition_number']} sigma={wo['sigma_px']}",
        )
        if row["label"] in ("q2_rtx", "wolf3d"):
            check(
                f"{row['label']}: selected hypothesis is a calibrated family with held-out support",
                selected is not None
                and selected["kind"] in ("Perspective", "Essential")
                and float(selected["heldout_rms_px"]) < 0.1,
                f"hyp={selected['kind'] if selected else None} heldout={selected['heldout_rms_px'] if selected else None}px focal_est={row['estimated_focal_px']}",
            )

    row_map = {row["label"]: row for row in rows}
    check(
        "Full3D flag follows measured parallax/depth observability",
        row_map.get("q2_rtx", {}).get("full3d_observable") is True
        and row_map.get("wolf3d", {}).get("full3d_observable") is False
        and row_map.get("raptor_2d", {}).get("full3d_observable") is False,
        f"q2={row_map.get('q2_rtx', {}).get('full3d_observable')} "
        f"wolf={row_map.get('wolf3d', {}).get('full3d_observable')} "
        f"2d={row_map.get('raptor_2d', {}).get('full3d_observable')}",
    )
    control_map = {row["label"]: row for row in control_rows}
    check(
        "subspace selection distinguishes 2D/2.5D/3D and refuses unsupported",
        control_map.get("synthetic_2d_planar", {}).get("subspace") == "Planar"
        and control_map.get("synthetic_2d_2p5d_moving", {}).get("subspace") == "OrthogonalExtrusion"
        and control_map.get("synthetic_3d_perspective_box", {}).get("subspace") == "Full3D"
        and control_map.get("synthetic_affine_orthographic_grid", {}).get("subspace") == "OrthogonalExtrusion"
        and control_map.get("control_refusal_insufficient", {}).get("subspace") == "Refused"
        and control_map.get("control_static_clip", {}).get("subspace") != "Full3D",
        ", ".join(f"{k}={v.get('subspace')}" for k, v in control_map.items()),
    )
    check(
        "synthetic capture controls cover 2D/2.5D/3D/shuffle/static/refusal",
        all(
            label in control_map
            for label in (
                "synthetic_2d_planar",
                "synthetic_2d_2p5d_moving",
                "synthetic_3d_perspective_box",
                "synthetic_affine_orthographic_grid",
                "control_frame_shuffle",
                "control_static_clip",
                "control_refusal_insufficient",
            )
        ),
        ", ".join(c["label"] or "?" for c in control_rows),
    )
    check(
        "synthetic 3D box selects Perspective; 2D/2.5D controls stay non-refused",
        control_map.get("synthetic_3d_perspective_box", {}).get("selected") == "Perspective"
        and control_map.get("synthetic_2d_planar", {}).get("refusal") is None
        and control_map.get("synthetic_2d_2p5d_moving", {}).get("refusal") is None
        and control_map.get("control_refusal_insufficient", {}).get("refusal") is not None,
        f"box={control_map.get('synthetic_3d_perspective_box', {}).get('selected')} "
        f"planar_refusal={control_map.get('synthetic_2d_planar', {}).get('refusal')} "
        f"refusal_control={control_map.get('control_refusal_insufficient', {}).get('refusal')}",
    )
    report = {
        "schema": "p1-refinement-gate/1",
        "rows": rows,
        "controls": control_rows,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = ["# P1 refinement gate", "", f"- checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{report['pass']}**", ""]
    lines += ["| bundle | selected | heldout px | bootstrap kinds | whitened rank | gauge | condition |", "|---|---|---:|---:|---:|---:|---:|"]
    for row in rows:
        selected = next((h for h in row["hypotheses"] if h["selected"]), {})
        wo = row["whitened_observability"]
        lines.append(
            f"| {row['label']} | {selected.get('kind')} | {selected.get('heldout_rms_px')} | "
            f"{len(row['bootstrap'])} | {wo['rank']}/6 | {wo['gauge_dim']} | {wo['condition_number']} |"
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
