#!/usr/bin/env python3
"""B5 single-world invariant gate.

Checks that visibility/reference flux, renderer support/shadow/GI, walk,
Holon edits/clock/provenance and analytic transport moments share one support
authority and that analytic moments do not instantiate a second support/world.
Runtime CPU audit is in `rheo_dzog::single_world`.
"""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
def read(path):
    return (ROOT / path).read_text()

REF = read("crates/rheo-dzog/src/reference_flux.rs")
MOMENTS = read("crates/rheo-dzog/src/transport_moment.rs")
HOLON = read("crates/rheo-dzog/src/holon.rs")
ROOM = read("crates/rheo-dzog-render/src/room.rs")
PLAY = read("crates/dzog-play/src/play.rs")
SCENE = read("crates/dzog-play/src/scene_runtime.rs")
UNFOLD = read("crates/rheo-dzog/src/unfoldment.rs")
SINGLE = read("crates/rheo-dzog/src/single_world.rs")

checks = []
def check(label, ok, detail=""):
    checks.append((label, ok, detail))
    print(f"  [{'ok' if ok else 'FAIL'}] {label}{(' — ' + detail) if detail else ''}")

print("single-world invariant gate (B5)")
check("flux oracle consumes the packed Holon support",
      "pack: &HolonPack" in REF and "holon_occluders(pack)" in REF)
check("renderer takes support from the scene Holon pack authority",
      "select_support_authority(" in ROOM
      and "scene.options.holon_pack.as_deref()" in ROOM
      and "project_holon_support" in ROOM)
check("renderer uploads one support/aperture relation",
      "upload_gi_support(" in ROOM and "build_gi_support_mask(support_bytes" in ROOM)
check("walk reads the same Holon pack support",
      "scene.options.holon_pack.as_deref()" in SCENE
      and ("apply_holon_support(pack, &mut support" in SCENE
           or "apply_holon_support_with_observed(" in SCENE)
      and "One support authority for headless and window: SceneRuntime already" in PLAY
      and "runtime_support.as_ref()" in PLAY
      and "walk: support authority" in PLAY
      and "holon_pack" in PLAY)
check("exact architecture and Holon complex share one architecture plan",
      "let plan = architecture_plan(seed, options, origin, high, 1);" in UNFOLD)
check("Holon complex owns one clock and one provenance record",
      "pub clock: u64" in HOLON
      and "pub fn advance(&mut self" in HOLON
      and "provenance_record" in HOLON)
check("analytical moments declare shared support and never observed provenance",
      "reads_shared_support" in MOMENTS
      and "must read the one shared support" in MOMENTS
      and "not observed evidence" in MOMENTS)
check("analytic moments create no second support/world",
      all(token not in MOMENTS for token in (
          "HolonSupport::new", "HolonComplex::new", "HolonPack {", "struct World",
      )))
check("single-world CPU audit covers flux, moments, edits and clock",
      all(token in SINGLE for token in (
          "flux_cascade(&pack", "validate_transport_moment_registry",
          "complex.edit(", "complex.evict(", "complex.advance(",
      )))

failed = [label for label, ok, _ in checks if not ok]
print(f"{len(checks) - len(failed)}/{len(checks)} checks passed")
if failed:
    print("FAIL: single-world invariant gate")
    for label in failed:
        print("  -", label)
    sys.exit(1)
print("PASS: single-world invariant gate")
