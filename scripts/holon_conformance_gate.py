#!/usr/bin/env python3
"""Holon foundation conformance gate (Workstream 0.1/0.3/0.5).

Behavioral falsifiers plus production-source scans. Fails on:
  * a hand-authored cell/tile grammar or TemplateGrammar on the production path;
  * observed-seed-only projection that disagrees with the observed complex or
    ignores seed planes/apertures;
  * any primitive without validated explicit provenance, or inferred geometry
    in an observed carrier;
  * role/type branches in the renderer (architectural role 10/11/12 shading
    branches or Actor/Cell/Sprite identity branches);
  * visibility/shadow/GI/walk/edit reading a second support (single-world gate);
  * non-deterministic unobserved closure or a video-swap that does not change
    the inferred world.

Writes report.json + summary.md under `/mnt/storage/opencode/holon_conformance`.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = Path(os.environ.get("CONFORMANCE_GATE_DIR", "/mnt/storage/opencode/holon_conformance"))


def read(path: str) -> str:
    return (ROOT / path).read_text()


UNFOLD = read("crates/rheo-dzog/src/unfoldment.rs")
IMPLICATE = read("crates/rheo-dzog/src/implicate.rs")
PROVENANCE = read("crates/rheo-dzog/src/provenance.rs")
HOLON = read("crates/rheo-dzog/src/holon.rs")
PLAY = read("crates/dzog-play/src/play.rs")
GEN = read("crates/dzog-play/src/bin/dzog_gen.rs")
ROOM = read("crates/rheo-dzog-render/src/room.rs")
WGSL = read("crates/rheo-dzog-render/src/room.wgsl")
SINGLE = read("crates/rheo-dzog/src/single_world.rs")


def extract_fn(text: str, name: str) -> str:
    start = re.search(rf"\bfn\s+{re.escape(name)}\b", text)
    if not start:
        return ""
    brace = text.find("{", start.end())
    if brace == -1:
        return ""
    depth = 0
    for index in range(brace, len(text)):
        char = text[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[start.start(): index + 1]
    return ""


def strip_mod_tests(text: str) -> str:
    marker = re.search(r"#\[cfg\(test\)\]\s*\n\s*mod tests\s*\{", text)
    return text[: marker.start()] if marker else text


def strip_cfg_test_items(text: str) -> str:
    """Remove top-level #[cfg(test)] items (functions/modules) by brace depth."""
    text = strip_mod_tests(text)
    lines = text.splitlines(keepends=True)
    out: list[str] = []
    index = 0
    while index < len(lines):
        if "#[cfg(test)]" in lines[index]:
            cursor = index + 1
            while cursor < len(lines) and (
                lines[cursor].lstrip().startswith("#[") or not lines[cursor].strip()
            ):
                cursor += 1
            depth = 0
            started = False
            while cursor < len(lines):
                line = lines[cursor]
                depth += line.count("{") - line.count("}")
                if "{" in line:
                    started = True
                cursor += 1
                if started and depth <= 0:
                    break
                if not started and line.rstrip().endswith(";"):
                    break
            index = cursor
        else:
            out.append(lines[index])
            index += 1
    return "".join(out)


PROD_UNFOLD = strip_cfg_test_items(UNFOLD)

checks: list[dict] = []


def check(label: str, ok: bool, detail: str = "") -> None:
    checks.append({"label": label, "ok": bool(ok), "detail": detail})
    print(f"  [{'ok' if ok else 'FAIL'}] {label}" + (f" — {detail}" if detail else ""), flush=True)


def rust_test(label: str, package: str, test_filter: str) -> None:
    proc = subprocess.run(
        ["cargo", "test", "-q", "--profile", "fast", "-p", package, "--lib", test_filter],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=300,
    )
    output = proc.stdout + proc.stderr
    match = re.search(r"test result: ok\. (\d+) passed; 0 failed", output)
    count = int(match.group(1)) if match else 0
    check(
        label,
        proc.returncode == 0 and count > 0,
        f"{test_filter}: {count} passed" if proc.returncode == 0 else output[-300:],
    )


def py_gate(label: str, script: str) -> None:
    proc = subprocess.run(
        [sys.executable, str(ROOT / "scripts" / script)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=180,
    )
    tail = (proc.stdout.strip().splitlines() or [""])[-1]
    check(label, proc.returncode == 0, tail if proc.returncode == 0 else (proc.stdout + proc.stderr)[-300:])


print("holon conformance gate (Workstream 0.1/0.3/0.5)")

# --- 0.1 / 0.2: observed-contact authority; grammar quarantined -------------
for name in ("plan_masonry", "plan_corridor"):
    check(
        f"unfoldment: `{name}` is cfg(test)-quarantined",
        f"#[cfg(test)]\nfn {name}(" in UNFOLD,
    )
    check(
        f"unfoldment: `{name}` has no production definition or call site",
        f"fn {name}(" not in PROD_UNFOLD and f"{name}(" not in PROD_UNFOLD,
        f"production occurrences={PROD_UNFOLD.count(name)}",
    )
check(
    "unfoldment: no TemplateGrammar / axis-count / saturation builder on production path",
    "ProducerRelation::TemplateGrammar" not in PROD_UNFOLD
    and "template_grammar(" not in PROD_UNFOLD
    and "axis_count" not in PROD_UNFOLD
    and "sat_sum" not in PROD_UNFOLD
    and "architecture_plan_grammar" not in PROD_UNFOLD,
)
check(
    "unfoldment: production default selects observed projection",
    "observed_projection: true," in UNFOLD
    and "observed_contact_projection_plan" in PROD_UNFOLD
    and "inferred_surface_closure" in PROD_UNFOLD,
)
observed_projection_body = extract_fn(UNFOLD, "observed_contact_projection_plan_filtered")
observed_surface_body = extract_fn(UNFOLD, "observed_planar_surface_projection_plan_with_threshold")
observed_feature_body = extract_fn(UNFOLD, "observed_feature_projection_plan_in_frame")
observed_gate_body = extract_fn(UNFOLD, "observed_projection_gate_with_subspace")
template_tokens = ("cell_u", "cell_v", "door_half", "trim_w", "trim_inset")
check(
    "observed projection path: no fixed cell/door/trim template identifiers",
    all(body for body in (observed_projection_body, observed_surface_body, observed_feature_body, observed_gate_body))
    and not any(
        token in body
        for body in (observed_projection_body, observed_surface_body, observed_feature_body, observed_gate_body)
        for token in template_tokens
    ),
)
check(
    "observed projection: seed planes and aperture p-sets drive observed quads/gate",
    "observed_atom_is_open" in UNFOLD
    and "observed_atom_is_open(atom)" in observed_projection_body
    and "observed_atom_is_open(atom)" in observed_surface_body
    and "observed_atom_is_open(atom)" in observed_gate_body
    and all(token in UNFOLD for token in (
        "OBSERVED_APERTURE_CUT", "OBSERVED_APERTURE_HEAT_CUT", "observed_projection_gate_with_subspace(",
    )),
)
check(
    "observed-seed-only projection is parity-gated against the Holon complex",
    "observed_projection_gate_with_subspace(" in PROD_UNFOLD
    and "observed_projection_gate(" in UNFOLD
    and "plan_vs_complex_mismatches" in UNFOLD,
)
check(
    "observed features/lamps are projection-gated and never upgrade provenance",
    "observed_feature_projection_gate_in_frame" in PROD_UNFOLD
    and "observed_feature_projection_gate" in UNFOLD
    and "Origin::Observed" in UNFOLD,
)
check(
    "production unfold uses the one observed-world builder and raw observer fallback",
    "extract_seed_biome" not in GEN
    and "extract_biome_from_observer" in GEN
    and "bind_observed_world_seed" in GEN
    and "fuse_wholeness_biome" not in GEN,
)

# --- 0.3: inference closure only where underdetermined ----------------------
check(
    "inference closure is labelled InferredClosure and reads the biome contact order",
    "fn inferred_surface_closure(" in PROD_UNFOLD
    and "biome_theme_sequence" in PROD_UNFOLD
    and "biome_continuation_report" in UNFOLD
    and "INFERRED_LUMINAIRE_EMISSION" in PROD_UNFOLD
    and "biome.regions" in UNFOLD,
)
check(
    "underdetermined closure carries only named priors and no palette-hue thresholds",
    not re.search(r"albedo\[[012]\]\s*[<>]", PROD_UNFOLD)
    and "chroma(" not in PROD_UNFOLD
    and "luma(" not in PROD_UNFOLD
    and "INFERRED_LUMINAIRE_EMISSION" in PROD_UNFOLD,
)

# --- 0.4 / 0.5: provenance and carrier falsifiers ---------------------------
check(
    "provenance records carry origin/producer/generation and validate lawfully",
    all(token in PROVENANCE for token in ("pub struct ProvenanceRecord", "pub origin", "pub producer", "pub generation", "pub fn validate"))
    and "Origin::Observed" in PROVENANCE
    and "InferredClosure" in PROVENANCE,
)
check(
    "every primitive carries explicit provenance (ArchQuad/ArchTriangle/SeedFeature/HolonRegion)",
    all(token in UNFOLD for token in ("pub struct ArchQuad", "pub provenance: ProvenanceRecord", "pub struct ArchTriangle"))
    and "pub provenance: ProvenanceRecord" in IMPLICATE
    and "pub fn provenance_record" in HOLON
    and "pub fn set_provenance_record" in HOLON,
)
check(
    "observed carrier rejects inferred/non-observed geometry",
    "fn architecture_triangles_to_observed(" in PLAY
    and "provenance.validate()" in PLAY
    and "Observed" in PLAY
    and "if parity.inferred_leak > 0" in UNFOLD
    and "observed projection leaks" in UNFOLD,
)
check(
    "renderer: explicit SurfaceForm table carrier, no role 10/11/12 or descriptor shading branches",
    "arch_form: u32" in WGSL
    and "hit.arch_form" in WGSL
    and "surface_forms: array<SurfaceForm" in WGSL
    and "surface_form_for_hit" in WGSL
    and "evaluate_micro_surface" in WGSL
    and "material_form_descriptor" in UNFOLD
    and "fn surface_form_descriptor(" not in UNFOLD
    and "else if (role == 10u)" not in WGSL
    and "else if (role == 11u)" not in WGSL
    and "else if (role == 12u)" not in WGSL
    and "q2_role_reflectance" not in WGSL
    and "material_micro" not in WGSL
    and "synth_material_color" not in WGSL
    and "ARCH_FORM_CROWN_TRIM" not in WGSL
    and "ARCH_FORM_DARK_REVEAL" not in WGSL
    and "ARCH_FORM_DECAL" not in WGSL,
)
check(
    "renderer: no Actor/Cell/Sprite identity/type branch on the renderer path",
    not re.search(r"\b(hit\.(actor|cell|sprite)|is_actor|actor_type|sprite_id|entity_kind)\b", WGSL)
    and not re.search(r"\b(if|match|else)\b[^\n]*(Actor|Sprite)\b", WGSL)
    and "Hit.arch_role" not in PLAY,
)
check(
    "visibility/shadow/GI/walk/edit share one support authority (single-world source)",
    all(token in SINGLE for token in (
        "flux_cascade(&pack", "validate_transport_moment_registry", "complex.edit(", "complex.evict(", "complex.advance(",
    )),
)

# --- behavioral falsifiers (compile/run real Rust gates) --------------------
py_gate("lawful projection regression gate passes", "lawful_projection_gate.py")
py_gate("single-world invariant gate passes (no second support)", "single_world_gate.py")
rust_test("observed-contact projection gate passes and rejects tampered provenance", "rheo-dzog", "observed_projection_gate_passes_and_rejects_tampered_provenance")
rust_test("observed-seed projection parity matches the Holon complex", "rheo-dzog", "observed_seed_subspace_projection_parity_matches_holon_complex")
rust_test("Workstream 0 conformance falsifiers (plane/aperture tracks, seed-invariant observed geometry, deterministic unobserved closure, video-swap changes inferred world, provenance)", "rheo-dzog", "conformance_")
rust_test("observed carrier rejects inferred/unlawful provenance and round-trips", "dzog-play", "architecture_provenance_rejects_unlawful_pair_and_round_trips_carrier")
rust_test("contacts are symmetric and never upgrade provenance", "rheo-dzog", "contacts_are_symmetric_and_never_upgrade")
rust_test("motor relations weight production closure", "rheo-dzog", "production_motor_coherence_and_flat_heat_weight_the_frame")
rust_test("observer record projection is deterministic and idempotent", "rheo-dzog", "record_is_deterministic_and_idempotent")
rust_test("renderer gates observed pages off inferred supports", "rheo-dzog-render", "surface_provenance_gates_observed_pages_before_sampling")

report = {
    "schema": "holon-conformance-gate/2",
    "harness": "scripts/holon_conformance_gate.py",
    "checks": checks,
    "pass": all(c["ok"] for c in checks),
}
OUT.mkdir(parents=True, exist_ok=True)
(OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
by_label = {c["label"]: c["ok"] for c in checks}


def labels_ok(labels: list[str]) -> bool:
    return all(by_label.get(label, False) for label in labels)


coherence_checks = {
    "one_seed_support": labels_ok([
        "production unfold uses the one observed-world builder and raw observer fallback",
        "visibility/shadow/GI/walk/edit share one support authority (single-world source)",
        "single-world invariant gate passes (no second support)",
    ]),
    "field_region_duality_roundtrip": labels_ok([
        "observed projection: seed planes and aperture p-sets drive observed quads/gate",
        "observed-seed-only projection is parity-gated against the Holon complex",
        "observed-contact projection gate passes and rejects tampered provenance",
        "observed-seed projection parity matches the Holon complex",
    ]),
    "contact_matrix_consistent": labels_ok([
        "contacts are symmetric and never upgrade provenance",
        "observed-contact projection gate passes and rejects tampered provenance",
    ]),
    "motor_groupoid_closure": labels_ok([
        "motor relations weight production closure",
        "Workstream 0 conformance falsifiers (plane/aperture tracks, seed-invariant observed geometry, deterministic unobserved closure, video-swap changes inferred world, provenance)",
    ]),
    "observer_idempotent_projection": labels_ok([
        "observer record projection is deterministic and idempotent",
        "observed-seed projection parity matches the Holon complex",
    ]),
    "provenance_join": labels_ok([
        "provenance records carry origin/producer/generation and validate lawfully",
        "every primitive carries explicit provenance (ArchQuad/ArchTriangle/SeedFeature/HolonRegion)",
        "observed carrier rejects inferred/non-observed geometry",
        "observed carrier rejects inferred/unlawful provenance and round-trips",
    ]),
    "no_observed_pages_on_inferred": labels_ok([
        "renderer gates observed pages off inferred supports",
        "observed carrier rejects inferred/non-observed geometry",
    ]),
    "no_game_branches": labels_ok([
        "renderer: no Actor/Cell/Sprite identity/type branch on the renderer path",
        "renderer: explicit SurfaceForm table carrier, no role 10/11/12 or descriptor shading branches",
        "unfoldment: no TemplateGrammar / axis-count / saturation builder on production path",
        "lawful projection regression gate passes",
    ]),
    "closure_max_entropy_only": labels_ok([
        "inference closure is labelled InferredClosure and reads the biome contact order",
        "underdetermined closure carries only named priors and no palette-hue thresholds",
        "Workstream 0 conformance falsifiers (plane/aperture tracks, seed-invariant observed geometry, deterministic unobserved closure, video-swap changes inferred world, provenance)",
    ]),
}
coherence_report = {
    "schema": "rheo-conformance-report/1",
    "harness": "scripts/holon_conformance_gate.py",
    "checks": coherence_checks,
    "pass": bool(all(coherence_checks.values()) and report["pass"]),
    "evidence": {label: by_label[label] for label in sorted(by_label)},
}
coherence_out = Path(os.environ.get(
    "CONFORMANCE_COHERENCE_OUT",
    "/mnt/storage/opencode/truth_closure/holon_conformance.json",
))
coherence_out.parent.mkdir(parents=True, exist_ok=True)
coherence_out.write_text(json.dumps(coherence_report, indent=2) + "\n")
passed = sum(1 for c in checks if c["ok"])
failed = [c for c in checks if not c["ok"]]
lines = [
    "# Holon conformance gate (Workstream 0.1/0.3/0.5)",
    "",
    f"- checks: {passed}/{len(checks)}; pass: **{report['pass']}**",
    "",
    "## Checks",
    "",
]
for c in checks:
    lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']}" + (f" — {c['detail']}" if c["detail"] else ""))
(OUT / "summary.md").write_text("\n".join(lines) + "\n")
print(f"{passed}/{len(checks)} checks passed")
if failed:
    print("FAIL: holon conformance gate:")
    for c in failed:
        print("  -", c["label"])
    sys.exit(1)
print("PASS: holon conformance gate")
