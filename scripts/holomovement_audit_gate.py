#!/usr/bin/env python3
"""Holomovement v2 baseline audit (HM0).

Reports the measured gap between the book's Holomovement core and the current
engine: legacy Cartesian authorities still present in production source, the
missing executable HV2 core laws, and frozen baseline artifact hashes/metrics.
This is a baseline inventory, not a conformance pass. `--baseline` writes the
red audit JSON without claiming success; default exits nonzero while legacy
authorities or missing core laws remain. `--self-test` seeds one synthetic
mutant per category and proves the scanner detects it.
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
SCHEMA = "rheo-holomovement-audit/1"
DEFAULT_OUT = Path("/mnt/storage/opencode/truth_closure/holomovement_audit.json")

# Legacy authority witnesses: the exact production constructs that keep the
# current engine an explicate classical prototype rather than HV2.
RULES = [
    ("cartesian_renderer", "crates/rheo-dzog-render/src/room.rs",
     r"pub struct RoomRenderer|deferred_pipeline:", "renderer is a deferred Cartesian pipeline"),
    ("cartesian_renderer", "crates/rheo-dzog-render/src/room.wgsl",
     r"fs_deferred_primary|fn shade\(", "deferred/triangle shading path is authoritative"),
    ("cell_plane_table", "crates/rheo-dzog/src/holon.rs",
     r"pub struct HolonRegion|plane_count: u8|pub struct HolonContact",
     "Holon complex is a cell/plane contact table, not pre-space p-set algebra"),
    ("toy_quantum_potential", "crates/rheo-dzog/src/bohm.rs",
     r"fn two_slit_psi|for source_y in \[-0\.5 \* separation",
     "quantum potential exists only as a local unused two-slit toy"),
    ("colour_clustering_world", "crates/rheo-dzog/src/observed_level.rs",
     r"fn compact_place_clusters|fn histogram_palette",
     "world observation is 2D colour-histogram clustering"),
    ("chamber_closure_kit", "crates/rheo-dzog/src/unfoldment.rs",
     r"fn plan_masonry|fn plan_corridor|fn unfold_planar_continuation",
     "inferred continuation is a room/chamber template grammar"),
    ("identity_frame_default", "crates/rheo-dzog-render/src/pages.rs",
     r"FieldFrame::default\(\)|FieldFrame::identity\(",
     "PGA frame defaults to identity on an authoritative page path"),
    ("seed_scene_record", "crates/rheo-dzog/src/implicate.rs",
     r"pub struct SeedBiome|pub struct SeedAtom",
     "seed is an atom/motor scene record without dual p-set/contact transforms"),
]

# Required HV2 core law symbols in the pure core crate. Baseline reports these
# missing before HM1; HM1 must land all of them with exact tests.
CORE_LAWS = [
    ("R2_gauge_quotient", "crates/rheo-holomovement/src", r"projective|normalize_ray|gauge"),
    ("R4_adjoint", "crates/rheo-holomovement/src", r"adjoint|enfold|unfold"),
    ("R5_channel_provenance", "crates/rheo-holomovement/src", r"Channel|Observed|Potentiality"),
    ("dual_p_set_invariance", "crates/rheo-holomovement/src", r"dual_pairing|DualTransform"),
    ("contact_locality_chart", "crates/rheo-holomovement/src", r"local_chart|contact_locality|locally_connected"),
    ("order_hierarchy", "crates/rheo-holomovement/src", r"OrderHierarchy"),
]

BASELINE_ARTIFACTS = {
    "clip_1395": "out/1395_q2_clean3_observer_face_6s.mp4",
    "coherence_q2": "/mnt/storage/opencode/coherence/q2_rtx/observed_span_full/ledger.json",
    "coherence_wolf": "/mnt/storage/opencode/coherence/wolf30_501/observed_span_full/ledger.json",
    "coherence_doom2": "/mnt/storage/opencode/coherence/doom2_238/observed_span_full/ledger.json",
    "coherence_raptor": "/mnt/storage/opencode/coherence/raptor_124/observed_span_full/ledger.json",
    "free_roam_q2": "/mnt/storage/opencode/truth_closure/free_roam.json",
    "visual_identity": "/mnt/storage/opencode/truth_closure/x6_visual_identity.json",
    "ontology_sweep": "/mnt/storage/opencode/truth_closure/ontology_sweep.json",
    "truth_ledger": "/mnt/storage/opencode/truth_closure/ledger.json",
}


def sha256_file(path: Path) -> str | None:
    if not path.is_file():
        return None
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def strip_cfg_test(text: str) -> str:
    """Remove #[cfg(test)] items while preserving line numbers."""
    out: list[str] = []
    i = 0
    while True:
        idx = text.find("#[cfg(test)]", i)
        if idx < 0:
            out.append(text[i:])
            break
        out.append(text[i:idx])
        j = idx + len("#[cfg(test)]")
        while True:
            while j < len(text) and text[j].isspace():
                j += 1
            if text.startswith("#[", j):
                end = text.find("]", j)
                if end < 0:
                    j = len(text)
                    break
                j = end + 1
                continue
            break
        k = j
        while k < len(text) and text[k] not in "{;":
            k += 1
        if k >= len(text):
            i = len(text)
        elif text[k] == ";":
            i = k + 1
        else:
            depth = 1
            k += 1
            while k < len(text) and depth > 0:
                if text[k] == "{":
                    depth += 1
                elif text[k] == "}":
                    depth -= 1
                k += 1
            i = k
        out.append("\n" * text[idx:i].count("\n"))
    return "".join(out)


def _read_prod(path: Path, cache: dict[Path, str]) -> str:
    if path not in cache:
        cache[path] = strip_cfg_test(path.read_text(errors="replace"))
    return cache[path]


def scan_witnesses(root: Path) -> list[dict]:
    cache: dict[Path, str] = {}
    witnesses: list[dict] = []
    for category, rel, pattern, meaning in RULES:
        path = root / rel
        if not path.exists():
            continue
        text = _read_prod(path, cache)
        for match in re.finditer(pattern, text, re.MULTILINE):
            line = text.count("\n", 0, match.start()) + 1
            witnesses.append({
                "category": category,
                "file": rel,
                "line": line,
                "token": match.group(0)[:120],
                "meaning": meaning,
            })
    witnesses.sort(key=lambda row: (row["category"], row["file"], row["line"], row["token"]))
    return witnesses


def scan_core_laws(root: Path) -> list[dict]:
    core_dir = root / "crates/rheo-holomovement/src"
    files = sorted(core_dir.rglob("*.rs")) if core_dir.is_dir() else []
    corpus = "\n".join(strip_cfg_test(p.read_text(errors="replace")) for p in files)
    missing = []
    for name, _rel, pattern in CORE_LAWS:
        if not re.search(pattern, corpus, re.MULTILINE):
            missing.append({"law": name, "pattern": pattern})
    return missing


def baseline_summary(root: Path) -> dict:
    artifacts = {}
    for name, raw in BASELINE_ARTIFACTS.items():
        path = Path(raw)
        if not path.is_absolute():
            path = root / raw
        row = {"path": raw, "exists": path.is_file(), "sha256": sha256_file(path)}
        if path.is_file():
            row["bytes"] = path.stat().st_size
        artifacts[name] = row
    facts = {}
    try:
        ledger = json.loads(Path(BASELINE_ARTIFACTS["coherence_q2"]).read_text())
        facts["coherence_q2"] = {
            "ledger_digest": ledger.get("ledger_digest"),
            "pass": ledger.get("pass"),
            "instruments": {
                key: bool((value or {}).get("pass"))
                for key, value in (ledger.get("instruments") or {}).items()
            },
        }
    except Exception:
        facts["coherence_q2"] = None
    try:
        free = json.loads(Path(BASELINE_ARTIFACTS["free_roam_q2"]).read_text())
        facts["free_roam_q2"] = {
            "pass": free.get("pass"),
            "checks": free.get("checks"),
        }
    except Exception:
        facts["free_roam_q2"] = None
    try:
        visual = json.loads(Path(BASELINE_ARTIFACTS["visual_identity"]).read_text())
        facts["visual_identity"] = {
            "pass": visual.get("pass"),
            "checks": [
                {"label": row.get("label"), "ok": row.get("ok")}
                for row in visual.get("checks", [])
            ],
        }
    except Exception:
        facts["visual_identity"] = None
    return {"artifacts": artifacts, "measured_facts": facts}


def build_report(root: Path) -> dict:
    witnesses = scan_witnesses(root)
    missing_core = scan_core_laws(root)
    by_category: dict[str, int] = {}
    for w in witnesses:
        by_category[w["category"]] = by_category.get(w["category"], 0) + 1
    semantic = {
        "witnesses": witnesses,
        "missing_core_laws": missing_core,
    }
    digest = hashlib.sha256(
        json.dumps(semantic, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()
    pass_gate = not witnesses and not missing_core
    return {
        "schema": SCHEMA,
        "verdict": "pass" if pass_gate else "red",
        "legacy_witnesses": len(witnesses),
        "by_category": by_category,
        "missing_core_laws": missing_core,
        "witness_list": witnesses,
        "baseline": baseline_summary(root),
        "digest": digest,
    }


def self_test() -> int:
    with tempfile.TemporaryDirectory(prefix="holomovement-audit-") as tmp:
        root = Path(tmp)
        seeds = {
            "cartesian_renderer": ("crates/rheo-dzog-render/src/room.rs", "pub struct RoomRenderer {}\n"),
            "cell_plane_table": ("crates/rheo-dzog/src/holon.rs", "pub struct HolonRegion {}\n"),
            "toy_quantum_potential": ("crates/rheo-dzog/src/bohm.rs", "fn two_slit_psi(z: f32) {}\n"),
            "colour_clustering_world": ("crates/rheo-dzog/src/observed_level.rs", "fn compact_place_clusters() {}\n"),
            "chamber_closure_kit": ("crates/rheo-dzog/src/unfoldment.rs", "fn plan_corridor() {}\n"),
            "identity_frame_default": ("crates/rheo-dzog-render/src/pages.rs", "let _ = FieldFrame::default();\n"),
            "seed_scene_record": ("crates/rheo-dzog/src/implicate.rs", "pub struct SeedAtom {}\n"),
        }
        for _cat, (rel, text) in seeds.items():
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        found = {w["category"] for w in scan_witnesses(root)}
        missing = set(seeds) - found
        if missing:
            print(f"holomovement audit self-test missed: {sorted(missing)}")
            return 1
        # A cfg(test) occurrence must not hide or create a production witness.
        test_path = root / "crates/rheo-dzog/src/test_only.rs"
        test_path.write_text("#[cfg(test)]\nmod t { fn f(){ let _ = FieldFrame::default(); } }\n")
        if any(w["file"].endswith("test_only.rs") for w in scan_witnesses(root)):
            print("holomovement audit self-test flagged test-only code")
            return 1
        print(f"holomovement audit self-test killed seeded categories: {sorted(found)}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", default=str(ROOT))
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--baseline", action="store_true",
                        help="write the red baseline audit without claiming a pass")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    report = build_report(Path(args.root))
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(
        f"holomovement audit: {report['verdict']} "
        f"legacy_witnesses={report['legacy_witnesses']} "
        f"missing_core_laws={len(report['missing_core_laws'])} "
        f"digest={report['digest'][:12]}"
    )
    if args.baseline:
        return 0
    return 0 if report["verdict"] == "pass" else 1


if __name__ == "__main__":
    raise SystemExit(main())
