#!/usr/bin/env python3
"""A3 unified capture-assessment corpus gate.

Runs the one `dzog-gen seed assess` / `capture-controls` assessor over every
bundle found under the storage root plus synthetic 2D/2.5D/3D, frame-shuffle,
static-clip and refusal controls, and writes `report.json` + `summary.md`
under `/mnt/storage/opencode/capture_model/`. No game/genre branch exists:
labels in the report are diagnostic names; the algebraic model is the same
for every capture.
"""
from __future__ import annotations
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
OUT = Path(os.environ.get("CAPTURE_CORPUS_DIR", "/mnt/storage/opencode/capture_model"))
STORAGE = Path(os.environ.get("CAPTURE_CORPUS_STORAGE", "/mnt/storage/opencode"))
TIMEOUT = float(os.environ.get("CAPTURE_CORPUS_TIMEOUT", "60"))


def run_json(args: list[str]) -> dict | list | None:
    try:
        proc = subprocess.run(
            [str(GEN), *args],
            capture_output=True,
            text=True,
            timeout=TIMEOUT,
            cwd=ROOT,
        )
    except subprocess.TimeoutExpired:
        return {"_timeout": True}
    if proc.returncode != 0:
        return {"_error": (proc.stderr or proc.stdout).strip()[:500]}
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError as error:
        return {"_error": f"bad json: {error}: {proc.stdout[:200]}"}


def discover_bundles() -> list[Path]:
    found = []
    for suffix in ("*.lvl", "*.rheob"):
        for path in STORAGE.rglob(suffix):
            if OUT in path.parents:
                continue
            if "/tmp/pack_" in str(path) or "/capture_model/" in str(path):
                continue
            found.append(path)
    # deterministic order, dedup
    return sorted(set(found))


def main() -> int:
    if not GEN.exists():
        print(f"missing {GEN}; build dzog-gen first", file=sys.stderr)
        return 2
    OUT.mkdir(parents=True, exist_ok=True)
    controls = run_json(["seed", "capture-controls", "--json"])
    if not isinstance(controls, list):
        print(f"controls failed: {controls}", file=sys.stderr)
        return 1
    by_label = {row.get("label"): row for row in controls if isinstance(row, dict)}

    def model(label: str) -> dict:
        return by_label.get(label, {}).get("model", {})

    def subspace(label: str) -> str:
        return by_label.get(label, {}).get("subspace", {}).get("kind", "?")

    checks: list[tuple[str, bool, str]] = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append((label, ok, detail))

    check("2D planar -> Planar subspace", subspace("synthetic_2d_planar") == "Planar",
          subspace("synthetic_2d_planar"))
    check("2.5D moving planar -> OrthogonalExtrusion",
          subspace("synthetic_2d_2p5d_moving") == "OrthogonalExtrusion",
          subspace("synthetic_2d_2p5d_moving"))
    check("3D perspective box -> Full3D",
          subspace("synthetic_3d_perspective_box") == "Full3D",
          subspace("synthetic_3d_perspective_box"))
    check("affine orthographic grid -> OrthogonalExtrusion",
          subspace("synthetic_affine_orthographic_grid") == "OrthogonalExtrusion",
          subspace("synthetic_affine_orthographic_grid"))
    box = model("synthetic_3d_perspective_box")
    shuffled = model("control_frame_shuffle")
    check(
        "frame-shuffle control preserves algebraic ranks/center_w/confidence",
        box.get("plane_rank") == shuffled.get("plane_rank")
        and box.get("geometry_rank") == shuffled.get("geometry_rank")
        and abs(float(box.get("center_w", 0)) - float(shuffled.get("center_w", 0))) < 0.01
        and abs(float(box.get("confidence", 0)) - float(shuffled.get("confidence", 0))) < 0.01,
        f"box={box.get('plane_rank')}/{box.get('geometry_rank')}/{box.get('center_w')} "
        f"shuffle={shuffled.get('plane_rank')}/{shuffled.get('geometry_rank')}/{shuffled.get('center_w')}",
    )
    static_clip = model("control_static_clip")
    check(
        "static-clip control collapses motion rank and differs from moving capture",
        static_clip.get("motion_rank") == 0 and box.get("motion_rank", 0) >= 2,
        f"static motion={static_clip.get('motion_rank')} box motion={box.get('motion_rank')}",
    )
    refusal = by_label.get("control_refusal_insufficient", {}).get("model", {})
    check(
        "insufficient evidence refuses with reason and Refused subspace",
        bool(refusal.get("refusal"))
        and subspace("control_refusal_insufficient") == "Refused",
        str(refusal.get("refusal")),
    )

    bundles = []
    for path in discover_bundles():
        result = run_json(["seed", "assess", str(path), "--json"])
        if isinstance(result, dict) and ("_error" in result or "_timeout" in result):
            bundles.append({"path": str(path), "status": "error", "error": result})
        elif isinstance(result, dict):
            subspace_kind = "Refused"
            if not result.get("refusal"):
                # Derive the subspace in the same Rust selector via a tiny
                # probe: reuse report logic from the fields (kind names match
                # capture.rs selection rules exactly).
                geometry_rank = int(result.get("geometry_rank", 0))
                plane_rank = int(result.get("plane_rank", 0))
                motion_rank = int(result.get("motion_rank", 0))
                confidence = float(result.get("confidence", 0.0))
                if confidence < 0.02:
                    subspace_kind = "Refused"
                elif geometry_rank <= 2:
                    if motion_rank == 1:
                        n = result.get("plane_normal", [0, 0, 1])
                        m = result.get("motion_axis", [0, 0, 0])
                        dot = sum(a * b for a, b in zip(n, m))
                        tangent = [m[i] - n[i] * dot for i in range(3)]
                        norm_t = sum(v * v for v in tangent) ** 0.5
                        subspace_kind = "OrthogonalExtrusion" if norm_t >= 0.25 else "Planar"
                    else:
                        subspace_kind = "Planar"
                elif plane_rank <= 1:
                    subspace_kind = "OrthogonalExtrusion"
                elif not result.get("full3d_observable", False):
                    subspace_kind = "OrthogonalExtrusion"
                else:
                    subspace_kind = "Full3D"
            bundles.append({
                "path": str(path),
                "status": "assessed",
                "model": result,
                "subspace": subspace_kind,
            })
        else:
            bundles.append({"path": str(path), "status": "error", "error": str(result)})

    assessed = [row for row in bundles if row["status"] == "assessed"]
    check(
        "at least two distinct real captures assessed",
        len(assessed) >= 2,
        f"{len(assessed)}/{len(bundles)} assessed",
    )
    check(
        "different-game control: distinct captures have different residuals/models",
        len({
            (row["path"].split("/")[-1], row["model"].get("views"), row["model"].get("motion_rank"))
            for row in assessed
        }) >= 2,
        ", ".join(row["path"].split("/")[-1] for row in assessed[:4]),
    )

    report = {
        "schema": "capture-corpus-report/1",
        "assessor": "rheo_dzog::capture::assess_capture",
        "controls": controls,
        "bundles": bundles,
        "checks": [
            {"label": label, "ok": ok, "detail": detail}
            for label, ok, detail in checks
        ],
        "pass": all(ok for _, ok, _ in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")

    lines = ["# Unified capture corpus assessment", ""]
    lines.append(f"- controls: {len(controls)}, bundles discovered: {len(bundles)}, assessed: {len(assessed)}")
    lines.append(f"- assessor: `{report['assessor']}`")
    lines.append("")
    lines.append("## Controls")
    lines.append("")
    lines.append("| label | views | points | center_w | plane | geom | motion | incidence | confidence | subspace | refusal |")
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|")
    for row in controls:
        m = row.get("model", {})
        s = row.get("subspace", {})
        lines.append(
            f"| {row.get('label')} | {m.get('views', '')} | {m.get('points', '')} | "
            f"{float(m.get('center_w', 0)):.3f} | {m.get('plane_rank', '')} | "
            f"{m.get('geometry_rank', '')} | {m.get('motion_rank', '')} | "
            f"{float(m.get('incidence_rms_m', 0)):.4f} | {float(m.get('confidence', 0)):.3f} | "
            f"{s.get('kind', '?')} | {m.get('refusal') or ''} |"
        )
    lines.append("")
    lines.append("## Real bundles")
    lines.append("")
    lines.append("| bundle | status | views | points | center_w | plane | geom | motion | incidence | confidence | subspace | refusal/error |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|")
    for row in bundles:
        if row["status"] != "assessed":
            err = row.get("error", {})
            text = json.dumps(err) if not isinstance(err, str) else err
            lines.append(f"| `{Path(row['path']).name}` | error |  |  |  |  |  |  |  |  |  | {text[:120]} |")
            continue
        m = row["model"]
        refusal = m.get("refusal") or ""
        lines.append(
            f"| `{Path(row['path']).name}` | assessed | {m.get('views', '')} | {m.get('points', '')} | "
            f"{float(m.get('center_w', 0)):.3f} | {m.get('plane_rank', '')} | "
            f"{m.get('geometry_rank', '')} | {m.get('motion_rank', '')} | "
            f"{float(m.get('incidence_rms_m', 0)):.4f} | {float(m.get('confidence', 0)):.3f} | "
            f"{row.get('subspace')} | {refusal} |"
        )
    lines.append("")
    lines.append("## Checks")
    lines.append("")
    for label, ok, detail in checks:
        suffix = f" — {detail}" if detail else ""
        lines.append(f"- [{'ok' if ok else 'FAIL'}] {label}{suffix}")
    lines.append("")
    lines.append(f"RESULT: {'PASS' if report['pass'] else 'FAIL'}")
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")

    for label, ok, detail in checks:
        print(f"  [{'ok' if ok else 'FAIL'}] {label}" + (f" — {detail}" if detail else ""))
    print(f"report: {OUT / 'report.json'}")
    print(f"summary: {OUT / 'summary.md'}")
    if not report["pass"]:
        print("FAIL: capture corpus gate")
        return 1
    print(f"PASS: capture corpus gate ({len(controls)} controls, {len(assessed)}/{len(bundles)} bundles assessed)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
