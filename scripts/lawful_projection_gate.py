#!/usr/bin/env python3
"""Static falsifier gate for whitepaper §7 19-23 (lawful projection closure).

Checks the production sources for the forbidden shortcuts:
  * 20 second grammar/style threshold: axis_count/sat_sum builder switch;
  * 22 palette-hue material role picks or synth handle-range checks;
  * 21 old analytic bounce / sky-bleed closures and masonry flag plumbing;
  * 19/23 measured form-scale plumbing and projection parity/wedge tests.
Exits non-zero on any failure.
"""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
UNFOLD = (ROOT / "crates/rheo-dzog/src/unfoldment.rs").read_text()
# Production checks exclude the cfg(test) module: test assertions may call
# luma()/chroma() helpers without creating production role thresholds.
UNFOLD_PROD = UNFOLD.split("#[cfg(test)]\nmod tests {", 1)[0]
IMPLICATE = (ROOT / "crates/rheo-dzog/src/implicate.rs").read_text()
OBSERVED = (ROOT / "crates/rheo-dzog/src/observed_level.rs").read_text()
WGSL = (ROOT / "crates/rheo-dzog-render/src/room.wgsl").read_text()
ROOM = (ROOT / "crates/rheo-dzog-render/src/room.rs").read_text()
PLAY = (ROOT / "crates/dzog-play/src/play.rs").read_text()
GEN = (ROOT / "crates/dzog-play/src/bin/dzog_gen.rs").read_text()
BUNDLE = (ROOT / "crates/rheo-bundle/src/lib.rs").read_text()

checks = []
def check(label, ok, detail=""):
    checks.append((label, ok, detail))
    print(f"  [{'ok' if ok else 'FAIL'}] {label}{(' — ' + detail) if detail else ''}")

print("lawful projection gate (§7 falsifiers 19-23)")
# 20: no axis/saturation builder switch; closure phase comes from seed p-set heat.
for token in ("axis_count", "sat_sum"):
    check(f"unfoldment: no `{token}` builder threshold", token not in UNFOLD_PROD)
check(
    "unfoldment: closure phase from seed H_a/H_m/H_s p-set relation",
    all(t in UNFOLD_PROD for t in ("heat_aperture_mean", "heat_material_mean", "heat_scale_mean", "enclosed"))
    and "open_phase" not in UNFOLD_PROD,
)
# 22: no palette-hue role scoring in unfoldment.rs.
hue_patterns = [
    r"albedo\[0\]\s*[<>]",
    r"albedo\[1\]\s*[<>]",
    r"albedo\[2\]\s*[<>]",
    r"albedo\[2\]\s*-\s*0\.8",
    r"chroma\(",
    r"luma\(",
]
hits = []
for pat in hue_patterns:
    hits += re.findall(pat, UNFOLD_PROD)
check("unfoldment: no palette-hue/luma/chroma role thresholds", not hits, ",".join(sorted(set(hits))))
check("unfoldment: roles from spatial material p-sets", all(t in UNFOLD_PROD for t in ("weighted_mode", "orientation_pure", "mat_wall_dark", "mat_floor", "mat_ceil", "heat_material_sum")))
# 22: explicit surface-form carrier; no role/type shading branches.
check(
    "shader: explicit SurfaceForm carrier (arch_form table index, no semantic role)",
    "arch_form: u32" in WGSL
    and "hit.arch_form" in WGSL
    and "surface_forms: array<SurfaceForm" in WGSL
    and "surface_form_for_hit" in WGSL
    and "evaluate_micro_surface" in WGSL,
)
check("shader: no synth 4099..4108 range checks", not re.search(r"synth\s*>=\s*4099u|synth\s*<=\s*4108u", WGSL))
# 21: removed analytic bounce / sky bleed / masonry flag plumbing.
for token in ("q2_arch_bounce", "arch_sky_visibility", "arch4.z", "set_architecture_masonry", "architecture_masonry"):
    source = WGSL if token in ("q2_arch_bounce", "arch_sky_visibility", "arch4.z") else ROOM + PLAY
    check(f"production: no `{token}`", token not in source)
check("shader: arch sky uses one hemisphere visibility operator", "hemisphere_visibility(p, n, false)" in WGSL)
# 23: measured form-scale plumbing + authored fallback.
check("unfoldment/play: FormSpec form_scale propagated to carrier", "form_scale" in UNFOLD_PROD and "form_scale" in PLAY)
check("shader: one pitch law from form_scale", "let form_scale = hit.lm_uv.x;" in WGSL or "form_scale" in WGSL)
check(
    "observed level: seed carries ordered room set; no one-room level",
    all(
        t in IMPLICATE
        for t in ("pub struct SeedRoom", "pub rooms: Vec<SeedRoom>", "room.validate(self.materials.len(), self.rooms.len())")
    )
    and all(
        t in OBSERVED
        for t in ("observe_room_set", "SeedRoom", "ROOM_SECTION_MAGIC", "WALL_PLANK_ANISOTROPY")
    )
    and "room_theme_index" in UNFOLD_PROD
    and "observed/world" in GEN
    and '"observed/world"' in BUNDLE
    and "rheo-observed-world/2" in (ROOT / "crates/rheo-dzog/src/observed_world.rs").read_text(),
)
check(
    "production: legacy observed/rooms is not packed or read",
    "observed/rooms" not in GEN
    and "observed/rooms" not in (ROOT / "crates/dzog-seed/src/cli.rs").read_text()
    and "project_room_set" in GEN,
    "dzog-gen/dzog-seed-cli carry no legacy observed/rooms path; world report projects diagnostics",
)
check(
    "observed level: room footprint/portal/feature closure is adaptive",
    all(
        token in UNFOLD_PROD
        for token in (
            "cell_hash01",
            "boundary_jitter",
            "observed_amplitude",
            "SeedFeature",
            "feature.weight * 10.0",
            "feature.weight * 8.0",
            "measure_level_parity",
            "LevelParity",
        )
    )
    and all(
        token in IMPLICATE
        for token in (
            "pub struct SeedFeature",
            "pub features: Vec<SeedFeature>",
            "width_scale",
            "pub neighbors: [u16; 4]",
            "neighbor is outside rooms",
        )
    )
    and "seed.features" in UNFOLD_PROD
    and "seed.rooms[a].neighbors.contains" in UNFOLD_PROD
    and "pixel_footprint" in WGSL
    and "detail_fade" in WGSL
    and "fwidth(hit.tex_uv" in WGSL,
)
check(
    "shader: no role 10/11/12 branches or descriptor chains; one SurfaceForm evaluator",
    "q2_role_reflectance" not in WGSL
    and "material_micro" not in WGSL
    and "synth_material_color" not in WGSL
    and "holon_field_material" not in WGSL
    and "ARCH_FORM_WALL_MASONRY" not in WGSL
    and "ARCH_FORM_WALL_TIMBER" not in WGSL
    and "ARCH_FORM_CROWN_TRIM" not in WGSL
    and "ARCH_FORM_DARK_REVEAL" not in WGSL
    and "TRIM_REFLECTANCE_GAIN" not in WGSL
    and "else if (role == 12u)" not in WGSL
    and "else if (role == 11u)" not in WGSL
    and "else if (role == 10u)" not in WGSL
    and "material_form_descriptor" in UNFOLD_PROD
    and "surface_carrier_descriptor" in UNFOLD_PROD
    and "fn surface_form_descriptor(" not in UNFOLD_PROD
    and "compile_architecture_surface_form" in ROOM,
)
check(
    "capture assessment: observed/assessment persisted and consumed by unfoldment",
    "observed/assessment" in GEN
    and '"observed/assessment"' in BUNDLE
    and "capture_subspace" in PLAY
    and "ASSESSMENT_SECTION" in GEN,
)
check(
    "shader: appearance sampling is provenance-gated, no fixed room wall tint",
    "0.88, 0.62, 1.35" not in WGSL
    and "surface_origin_writes_evidence" in WGSL
    and "surface_page_sample" in WGSL
    and "if (!observed_support" in WGSL
    and "surface_form_for_hit" in WGSL
    and "Observed wall micro-form" in UNFOLD_PROD
    and "MaterialForm::WOOD" in OBSERVED,
)
# 19: projection parity / support / wedge tests present.
for test, source in (
    ("architecture_quads_project_into_holon_complex_without_drift", UNFOLD),
    ("holon_support_projection_contains_closed_boundary_quads", UNFOLD),
    ("holon_complex_carries_contact_wedges_for_ao", UNFOLD),
    ("architecture_frame_tracks_seed_motor_and_material_invariants", UNFOLD),
    ("seed_p_set_roles_ignore_palette_hue_permutations", UNFOLD),
    ("seed_aperture_heat_switches_closure_phase_and_motor_control_changes_plan", UNFOLD),
    ("observed_room_set_repeats_as_the_whole_level_motif", UNFOLD),
    ("observed_level_closure_adapts_footprints_features_and_source_swap", UNFOLD),
    ("observed_level_geometry_and_feature_parity_gate", UNFOLD),
    ("observed_seed_subspace_projection_parity_matches_holon_complex", UNFOLD),
    ("room_set_round_trips_and_is_validated", IMPLICATE),
    ("vertical_plank_wall_observes_wood_form", OBSERVED),
    ("observes_ordered_room_set_from_frames_and_round_trips", OBSERVED),
):
    check(f"test present: {test}", test in source)

failed = [label for label, ok, _ in checks if not ok]
print(f"\n{len(checks) - len(failed)}/{len(checks)} checks passed")
if failed:
    print("FAIL: " + "; ".join(failed))
    sys.exit(1)
print("PASS: lawful projection gate")
