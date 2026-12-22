#!/usr/bin/env python3
import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("rebuild_world", ROOT / "scripts/rebuild_world.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

source = "a" * 64
unfolded = {
    "seed": {"source_digest": source},
    "biome": {"source_digest": source},
}
# Missing seed/biome objects inherit the unfolded source digest.
report = {"seed": None, "biome": None}
assert module.reconcile_observed_source_digest(report, unfolded)
assert report["seed"]["source_digest"] == source
assert report["biome"]["source_digest"] == source
# Existing records stay byte-stable.
stable = {"seed": {"source_digest": "keep"}, "biome": {"source_digest": "keep"}}
assert not module.reconcile_observed_source_digest(stable, unfolded)
assert stable["seed"]["source_digest"] == "keep"
# Empty inputs are refused silently.
assert not module.reconcile_observed_source_digest(None, unfolded)
assert not module.reconcile_observed_source_digest(report, {})
print("ok")
