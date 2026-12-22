#!/usr/bin/env python3
"""The level's formal trade-off: fused support vs the three-view warp.

Runs the holdout twice -- once with the fused support (`RHEO_WARP_FUSION=1`)
and once with the sharp three-view warp -- and prints which face wins each
metric. No face dominates: the fused surface wins MAE/SSIM, the three-view warp
wins edge IoU/MS-SSIM. This is a measured, accepted trade-off, not an open bug.

usage: tradeoff.py <bundle.rheob> <evidence.json> <frames-dir> [--split holdout]
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

METRICS = ("mae", "iou", "ssim", "ms_ssim")


def score(script: Path, bundle: Path, evidence: Path, frames: Path, out: Path, fused: bool) -> dict:
    env = {**os.environ}
    if fused:
        env["RHEO_WARP_FUSION"] = "1"
    else:
        env.pop("RHEO_WARP_FUSION", None)
    subprocess.run(
        [sys.executable, str(script), str(bundle), str(evidence), str(frames),
         "--split", "holdout", "--out", str(out)],
        env=env, capture_output=True, text=True, check=True,
    )
    return json.loads((out / "score.json").read_text())["median"]


def main() -> None:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) < 3:
        raise SystemExit("usage: tradeoff.py <bundle> <evidence> <frames>")
    bundle, evidence, frames = Path(args[0]), Path(args[1]), Path(args[2])
    work = Path("/tmp/opencode/tradeoff")
    script = Path(__file__).resolve().parent / "seed_score.py"
    fused = score(script, bundle, evidence, frames, work / "fused", True)
    view = score(script, bundle, evidence, frames, work / "view", False)

    print(f"{'metric':>10} {'fused':>8} {'3-view':>8}  winner")
    wins = {"fused": 0, "3-view": 0, "tie": 0}
    for metric in METRICS:
        a, b = fused[metric], view[metric]
        if abs(a - b) < 1e-6:
            who = "tie"
        elif metric in ("mae",):
            who = "fused" if a < b else "3-view"
        else:
            who = "fused" if a > b else "3-view"
        wins[who] += 1
        print(f"{metric:>10} {a:8.3f} {b:8.3f}  {who}")
    verdict = "no face dominates (a measured trade-off)" if wins["fused"] and wins["3-view"] else "one face dominates"
    print(f"\nverdict: {verdict}  |  fused {wins['fused']}  three-view {wins['3-view']}  tie {wins['tie']}")
    (work / "tradeoff.json").write_text(json.dumps({"fused": fused, "three_view": view, "wins": wins}, indent=1))


if __name__ == "__main__":
    main()
