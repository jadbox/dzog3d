#!/usr/bin/env python3
"""Ontology sweep gate: report hidden second transports and role branches.

Reads only source files and docs; every witness names file, line and token.
Default mode exits nonzero while any witness remains. `--baseline` records the
current red inventory without claiming a pass; `--self-test` injects one
synthetic mutant per category and proves the sweep detects it.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCHEMA = "rheo-ontology-sweep/1"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/ontology_sweep.json")

# (category, relative path, regex, meaning)
RULES = [
    ("light_loop", "crates/rheo-dzog-render/src/room.rs",
     r"pixel_lights:\s*16", "default 16-light per-pixel loop bound"),
    ("light_loop", "crates/rheo-dzog-render/src/room.rs",
     r"pub key_ray_refine:\s*bool", "exact key-ray refinement switch"),
    ("light_loop", "crates/rheo-dzog-render/src/room.wgsl",
     r"let count = u32\(camera\.light_split\.x\);",
     "per-pixel key-light loop over light_split.x"),
    ("light_loop", "crates/rheo-dzog-render/src/room.wgsl",
     r"opaque_occlusion\(p, light_i\.position\.xyz, n, i, true\)",
     "exact key-light BVH shadow ray"),
    ("light_loop", "crates/rheo-dzog-render/src/room.wgsl",
     r"architecture_occlusion\(p, light_i\.position\.xyz, n, i\)",
     "exact architecture ceiling spot shadow ray"),
    ("role_branch", "crates/rheo-dzog-render/src/room.rs",
     r"ROLE_FALLBACK_PROFILES", "role fallback material profile table"),
    ("role_branch", "crates/rheo-dzog-render/src/room.rs",
     r"fn descriptor_profile\(material_form: u32, role: u32\)",
     "role-indexed descriptor profile lookup"),
    ("role_branch", "crates/rheo-dzog-render/src/room.rs",
     r"struct ArchitectureFormKey \{[^}]*\brole: u32,",
     "role enters the compiled architecture form cache key"),
    ("role_branch", "crates/rheo-dzog-render/src/room.rs",
     r"entry\.role == 8", "role 8 wall-lamp branch in room projection"),
    ("role_branch", "crates/rheo-dzog-render/src/room.rs",
     r"entry\.role == 13", "role 13 screen branch in room projection"),
    ("role_branch", "crates/rheo-dzog/src/surface_form.rs",
     r"CARRIER_ROLE_SCALE_PRIORS", "role-to-form-scale prior table"),
    ("role_branch", "crates/rheo-dzog/src/surface_form.rs",
     r"fn surface_form_descriptor\(role: u32, material_form: u32\)",
     "role-indexed surface descriptor resolution"),
    ("role_branch", "crates/rheo-dzog/src/surface_form.rs",
     r"const DESCRIPTOR_RULES", "role/form descriptor rule table"),
    ("role_branch", "crates/rheo-dzog/src/unfoldment.rs",
     r"if role ==|match role \{", "role-branched host material/form selection"),
    ("role_branch", "crates/dzog-play/src/play.rs",
     r"surface_form_descriptor\(t\.role|t\.role == 6",
     "role-indexed host carrier conversion"),
    ("parallel_transport", "crates/rheo-dzog-render/src/billboard.wgsl",
     r"@vertex|@fragment|fn ", "separate billboard transport pipeline"),
    ("parallel_transport", "crates/rheo-dzog-render/src/screen.wgsl",
     r"@vertex|@fragment|fn ", "separate HUD/screen transport pipeline"),
    ("parallel_transport", "crates/rheo-dzog-render/src/presentation_transport.rs",
     r"pub struct (ScreenLayer|PresentedBillboard|ProcessPresentationRecord|ProcessMetadataGpuTable)",
     "presentation transport registry"),
    ("parallel_transport", "crates/rheo-dzog-render/src/room.rs",
     r"pub fn (set_billboards|set_billboards_presented|set_screen_layers|set_process_metadata)",
     "second billboard/HUD/process upload path"),
    ("parallel_transport", "crates/rheo-dzog-render/src/surface_query.rs",
     r"pub struct SurfaceQueryRegistry|pub fn select_surface_hit",
     "surface query registry/selector"),
    ("parallel_transport", "crates/dzog-play/src/presentation.rs",
     r"pub fn (overlay_process|ingest_runtime_layers|compose_presented_billboards|hud_screen_layer|process_metadata_records)",
     "HUD/billboard presentation transport functions"),
    ("env_switch", "crates/dzog-play/src/config.rs",
     r"std::env::var|env_patch|env_generator_patch", "environment compatibility parser"),
    ("env_switch", "crates/dzog-play/src/play.rs",
     r"std::env::var|apply_option_env", "direct runtime environment switch"),
    ("env_switch", "crates/dzog-play/src/play_window.rs",
     r"std::env::var", "direct window runtime environment switch"),
    ("env_switch", "crates/dzog-play/src/scene_runtime.rs",
     r"std::env::var", "direct scene-runtime environment switch"),
    ("env_switch", "crates/dzog-play/src/demo3d/diagnostics.rs",
     r"std::env::var", "direct diagnostic environment switch"),
    ("gi_limit", "docs/accepted-limits.md",
     r"GI aperture leak scale", "accepted cell-scale GI aperture leak"),
    ("gi_limit", "docs/accepted-limits.md",
     r"GI field band at the floor-wall junction", "accepted floor-wall GI band"),
    ("fixed_style_constant", "crates/dzog-play/src/play.rs",
     r"\bARCH_AMBIENT_CONTRAST\b|\bARCH_LIGHT_CONTRAST\b",
     "fixed architecture style contrast constant"),
    ("fixed_style_constant", "crates/rheo-dzog-render/src/room.rs",
     r"\b(ARCH_CEILING_SPOT_GAIN|ARCH_SCREEN_SPILL_GAIN|ARCH_WALL_LAMP_GAIN|EMISSIVE_LIGHT_GAIN|OBSERVED_DETAIL_GAIN)\b",
     "fixed per-style renderer gain constant"),
    ("fixed_style_constant", "crates/rheo-dzog-render/src/renderer_constants.rs",
     r"const (GI_DISPLAY_GAIN|DIRECT_GAIN|AO_BLEND|RELIEF_GAIN|DUST_GAIN)\b",
     "fixed renderer tuning constant"),
    ("fixed_style_constant", "crates/rheo-dzog/src/surface_form.rs",
     r"const SURFACE_FORM_PRIORS", "fixed descriptor prior table"),
]


def scan(root: Path, rules=None) -> list[dict]:
    witnesses: list[dict] = []
    for category, rel, pattern, meaning in rules or RULES:
        path = root / rel
        if not path.exists():
            continue
        text = path.read_text(errors="replace")
        for match in re.finditer(pattern, text, re.MULTILINE | re.DOTALL):
            token = match.group(0).replace("\n", " ")
            line = text.count("\n", 0, match.start()) + 1
            witnesses.append({
                "category": category,
                "file": rel,
                "line": line,
                "token": token[:160],
                "meaning": meaning,
            })
    witnesses.sort(key=lambda w: (w["category"], w["file"], w["line"], w["token"]))
    return witnesses


def digest(witnesses: list[dict]) -> str:
    payload = json.dumps(witnesses, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(payload.encode()).hexdigest()


def self_test() -> int:
    with tempfile.TemporaryDirectory(prefix="ontology-sweep-") as tmp:
        root = Path(tmp)
        for category, rel, _pattern, _meaning in RULES:
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            if path.exists():
                continue
            path.write_text("fn placeholder() {}\n")
        seeds = {
            "light_loop": "crates/rheo-dzog-render/src/room.wgsl",
            "role_branch": "crates/rheo-dzog-render/src/room.rs",
            "parallel_transport": "crates/rheo-dzog-render/src/billboard.wgsl",
            "env_switch": "crates/dzog-play/src/play.rs",
            "gi_limit": "docs/accepted-limits.md",
            "fixed_style_constant": "crates/dzog-play/src/play.rs",
        }
        seed_tokens = {
            "light_loop": "let count = u32(camera.light_split.x);\n",
            "role_branch": "const ROLE_FALLBACK_PROFILES: &[(u32,)] = &[];\n",
            "parallel_transport": "@fragment fn fs_billboard() {}\n",
            "env_switch": "let _ = std::env::var(\"RHEO_TEST\");\n",
            "gi_limit": "GI aperture leak scale\nGI field band at the floor-wall junction\n",
            "fixed_style_constant": "const ARCH_AMBIENT_CONTRAST: f32 = 1.50;\n",
        }
        for category, rel in seeds.items():
            with open(root / rel, "a") as handle:
                handle.write(seed_tokens[category])
        found = {w["category"] for w in scan(root)}
        missing = set(seeds) - found
        if missing:
            print(f"ontology sweep self-test missed seeded categories: {sorted(missing)}")
            return 1
        print(f"ontology sweep self-test killed seeded mutants: {sorted(found)}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", default=str(ROOT))
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--baseline", action="store_true",
                        help="record the red inventory without claiming a pass")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    root = Path(args.root)
    witnesses = scan(root)
    by_category: dict[str, int] = {}
    for witness in witnesses:
        by_category[witness["category"]] = by_category.get(witness["category"], 0) + 1
    report = {
        "schema": SCHEMA,
        "root": str(root),
        "verdict": "red" if witnesses else "green",
        "witnesses": len(witnesses),
        "by_category": dict(sorted(by_category.items())),
        "witness_list": witnesses,
        "digest": digest(witnesses),
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(f"ontology sweep: {report['verdict']} ({report['witnesses']} witnesses) "
          f"{report['by_category']} digest {report['digest'][:12]}")
    if args.baseline:
        return 0
    return 0 if not witnesses else 1


if __name__ == "__main__":
    sys.exit(main())
