#!/usr/bin/env python3
"""Append neighbour-interpolated poses for COLMAP-dropped frames.

Registration by the motor's own continuity: interior frames lerp between
registered neighbours; end frames extrapolate the last velocity. Provenance
is `inferred` — these poses were composed, not observed. Energy refinement
of them was measured harmful (dzog-solve --register-dropped self-test).

usage: append_registered.py <workdir> [--out evidence_reg.json]
Writes the augmented evidence beside the original (never overwrites it
unless --out names evidence.json) and prints the dropped-frame list.
"""
import json, sys
from pathlib import Path
import numpy as np

WORK = Path(sys.argv[1])
OUT = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else WORK / "evidence_reg.json"
ev = json.load(open(WORK / "evidence.json"))
cams = ev["cameras"]
def idx(name): return int(name.rsplit(".", 1)[0])
reg = sorted(cams, key=lambda c: idx(c["name"]))
frames = sorted(p.name for p in (WORK / "frames").iterdir()
                if p.suffix.lower() in (".png", ".jpg"))
have = {c["name"] for c in cams}
dropped = [f for f in frames if f not in have]
print(f"registered {len(have)} dropped {len(dropped)}")

def nlerp(qa, qb, t):
    qa = np.array(qa, float); qb = np.array(qb, float)
    if qa @ qb < 0: qb = -qb
    q = qa + (qb - qa) * t
    return (q / np.linalg.norm(q)).tolist()

added = []
for name in dropped:
    i = idx(name)
    prev = [c for c in reg if idx(c["name"]) < i]
    nxt = [c for c in reg if idx(c["name"]) > i]
    if prev and nxt:
        a, b = prev[-1], nxt[0]
        t = (i - idx(a["name"])) / (idx(b["name"]) - idx(a["name"]))
        center = (np.array(a["center"]) + (np.array(b["center"]) - np.array(a["center"])) * t).tolist()
        quat = nlerp(a["quaternion"], b["quaternion"], t)
    elif prev:
        b = prev[-1]; a = prev[-2]
        span = idx(b["name"]) - idx(a["name"])
        t = (i - idx(b["name"])) / span
        center = (np.array(b["center"]) + (np.array(b["center"]) - np.array(a["center"])) * t).tolist()
        qa = np.array(a["quaternion"], float); qb = np.array(b["quaternion"], float)
        if qa @ qb < 0: qa = -qa
        q = qb + (qb - qa) * t
        quat = (q / np.linalg.norm(q)).tolist()
    elif nxt:
        a = nxt[0]; b = nxt[1]
        span = idx(b["name"]) - idx(a["name"])
        t = (idx(a["name"]) - i) / span
        center = (np.array(a["center"]) - (np.array(b["center"]) - np.array(a["center"])) * t).tolist()
        qa = np.array(a["quaternion"], float); qb = np.array(b["quaternion"], float)
        if qa @ qb < 0: qb = -qb
        q = qa - (qb - qa) * t
        quat = (q / np.linalg.norm(q)).tolist()
    else:
        continue
    added.append({
        "name": name, "split": "fit", "center": [round(float(x), 7) for x in center],
        "quaternion": [round(float(x), 7) for x in quat],
        "covariance": None, "provenance": "inferred",
    })

ev2 = dict(ev)
ev2["cameras"] = sorted(cams + added, key=lambda c: c["name"])
json.dump(ev2, open(OUT, "w"))
Path(WORK / "dropped_names.txt").write_text("\n".join(dropped) + "\n")
print(f"appended {len(added)} -> {OUT} (total {len(ev2['cameras'])})")
print("dropped:", dropped[:6], "...", dropped[-3:])
