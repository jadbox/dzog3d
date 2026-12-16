#!/usr/bin/env python3
"""Holon conformance gate for the retired template grammar builders.

Fails if production references `plan_masonry`/`plan_corridor`, if the
production `architecture_plan` falls back to grammar instead of the observed
contact/feature + seed-invariant inferred closure path, or if default
production is not the observed path.
"""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
UNFOLD = (ROOT / "crates/rheo-dzog/src/unfoldment.rs").read_text()
PLAY = (ROOT / "crates/dzog-play/src/play.rs").read_text()
GEN = (ROOT / "crates/dzog-play/src/bin/dzog_gen.rs").read_text()

checks = []
def check(label, ok, detail=""):
    checks.append((label, ok, detail))
    print(f"  [{'ok' if ok else 'FAIL'}] {label}{(' — ' + detail) if detail else ''}")

print("holon conformance gate (Workstream 0.2 quarantine)")
for name in ("plan_masonry", "plan_corridor"):
    check(
        f"unfoldment: `{name}` is cfg(test)-quarantined",
        f"#[cfg(test)]\nfn {name}(" in UNFOLD,
    )
    call_sites = UNFOLD.count(f"{name}(")
    # definition + calls inside cfg(test) architecture_plan_grammar only
    block_start = UNFOLD.find("#[cfg(test)]\nfn architecture_plan_grammar")
    block_end = UNFOLD.find("\nfn architecture_plan(", block_start)
    check(
        f"unfoldment: `{name}` has no production call site",
        block_start != -1
        and block_end != -1
        and UNFOLD[:block_start].count(f"{name}(") == 1
        and UNFOLD[block_start:block_end].count(f"{name}(") == 1
        and UNFOLD[block_end:].count(f"{name}(") == 0,
        f"occurrences={call_sites}",
    )
check("unfoldment: default UnfoldOptions selects observed projection", "observed_projection: true," in UNFOLD)
check("unfoldment: architecture_plan projects observed contacts/features", all(
    token in UNFOLD
    for token in (
        "observed_contact_projection_plan",
        "observed_feature_projection_plan",
        "inferred_surface_closure",
    )
))
check("play: default production is observed; grammar is opt-in baseline",
      'std::env::var_os("RHEO_GRAMMAR_BASELINE").is_none()' in PLAY
      and "RHEO_OBSERVED_PROJECTION" not in PLAY)
check("dzog-gen: no production grammar override", "plan_masonry" not in GEN and "plan_corridor" not in GEN)
check("production: no TemplateGrammar provenance on default closure",
      "inferred_closure(0)" in UNFOLD)

failed = [label for label, ok, _ in checks if not ok]
print(f"{len(checks) - len(failed)}/{len(checks)} checks passed")
if failed:
    print("FAIL: holon conformance gate:")
    for label in failed:
        print("  -", label)
    sys.exit(1)
print("PASS: holon conformance gate")
