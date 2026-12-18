#!/usr/bin/env python3
"""X6 showcase closure gate: aggregate showcase artifacts and measure target gaps."""
from __future__ import annotations
import json
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent
OUT = Path('/mnt/storage/opencode/truth_closure/x6_showcase.json')
def load(p):
    try: return json.loads(Path(p).read_text())
    except Exception: return {}
def main():
    held = load('/mnt/storage/opencode/truth_closure/heldout_truth.json')
    sf = load('/mnt/storage/opencode/source_fidelity/source_fidelity.json')
    q2 = held.get('worlds', {}).get('q2_rtx', {})
    truth_gap = float(
        q2.get('score', {}).get('truth_gap',
            q2.get('holdout_composite', {}).get('composite_gap', 1.0))
    )
    sf_world = sf.get('worlds', {}).get('q2_rtx', {})
    sf_overall = float(sf_world.get('score', {}).get('overall', sf_world.get('overall', 0.0)))
    checks = {
        'x3_stream': Path('/mnt/storage/opencode/truth_closure/x3_stream.json').exists(),
        'x4_freeroam': Path('/mnt/storage/opencode/truth_closure/x4_freeroam.json').exists(),
        'x5_biome_place': Path('/mnt/storage/opencode/truth_closure/x5_biome_place.json').exists(),
        'heldout_gap_target': truth_gap <= 0.20,
        'source_fidelity_target': sf_overall >= 0.85,
    }
    report = {
        'schema': 'rheo-x6-showcase-gate/1',
        'pass': all(checks.values()),
        'checks': checks,
        'targets': {'q2_heldout_gap_max': 0.20, 'q2_source_fidelity_min': 0.85},
        'measured': {'q2_truth_gap': truth_gap, 'q2_source_fidelity_overall': sf_overall},
        'remaining': [k for k, v in checks.items() if not v],
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))
    return 0 if report['pass'] else 1
if __name__ == '__main__':
    raise SystemExit(main())
