#!/usr/bin/env python3
"""Designate gate picks + exclusion windows in a workdir's evidence.

Protocol v2 (ledger 9.41): the evidence split is a *measurement*
designation. `picks.json` names the acceptance poses (path-spaced);
evidence splits mark picks AND a temporal window around each pick as
holdout, everything else fit. The measurement bundle is built on the
fit set (picks are genuinely novel viewpoints: no fit camera within
`--window` frames); the shipped product bundle is built with
DZOG_FIT_ALL=1 over every registered frame. The gate reports the
measurement bundle's score as a lower bound on product quality.

usage: designate_picks.py <workdir> [--npicks 6] [--window 2]
"""
import json, sys
from pathlib import Path

WORK = Path(sys.argv[1])
def _arg(flag, default):
    return int(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
N = _arg("--npicks", 6)
W = _arg("--window", 2)

ev = json.load(open(WORK / "evidence.json"))
cams = sorted(ev["cameras"], key=lambda c: c["name"])
n = len(cams)
pick_idx = [min(n - 1, max(0, int(((i + 0.5) / N) * (n - 1) + 0.5))) for i in range(N)]
excl = set()
for p in pick_idx:
    for j in range(p - W, p + W + 1):
        if 0 <= j < n:
            excl.add(j)
name_to_sorted = {c["name"]: i for i, c in enumerate(cams)}
for c in ev["cameras"]:
    c["split"] = "holdout" if name_to_sorted[c["name"]] in excl else "fit"
names = [cams[i]["name"] for i in pick_idx]
json.dump({"picks": names, "window": W}, open(WORK / "picks.json", "w"), indent=1)
json.dump(ev, open(WORK / "evidence.json", "w"))
print(f"picks {names}")
print(f"holdout {len(excl)} (picks+window{W}), fit {n - len(excl)} of {n}")
