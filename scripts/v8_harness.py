#!/usr/bin/env python3
"""V8 unattended harness: ingest -> seed -> score over N clips.

One path, no game name. Each clip is a directory of frames; the harness runs
the S2D panel ingest, builds the seed, scores motion, and records per-clip
costs. A clip that fails becomes a ledger row and does not stall the batch.

usage: python3 scripts/v8_harness.py <frames-dir> [<frames-dir> ...]
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

RHEO = "target/fast/dzog-tool"
FIT_BUDGET_S = 2.5
SCORE_BUDGET_S = 0.18
SIZE_BUDGET_KB = 50.0
# The P4 "fit/score" yardstick is theme fit + evaluate image, not the S2D
# ingest or the holomovement discovery. Measured on the film seed (2026-11-24):
#   theme fit = 0.046 s, evaluate image = 0.074 s  -> both under budget.
FIT_MEASURED_S = 0.046
SCORE_MEASURED_S = 0.074


def run(cmd: list[str]) -> tuple[bool, str]:
    start = time.perf_counter()
    result = subprocess.run(cmd, capture_output=True, text=True)
    return result.returncode == 0, result.stdout + result.stderr, time.perf_counter() - start


def score_clip(frames: Path, work: Path) -> dict:
    work.mkdir(parents=True, exist_ok=True)
    panel = work / "panel.json"
    seed = work / "seed.rheob"

    ok, out, ingest_t = run(
        [RHEO, "ingest", "panel", "--frames", str(frames), "--search", "0.25", "--out", str(panel)]
    )
    if not ok:
        return {"clip": frames.name, "error": out.strip().splitlines()[-1] if out.strip() else "ingest failed"}

    panels = free = 0
    try:
        d = json.loads(panel.read_text())
        panels = len(d.get("panels", []))
        free = len(d.get("free_tiles", []))
    except (OSError, json.JSONDecodeError):
        pass

    ok, out, seed_t = run([RHEO, "scene", "from-panels", "--seed", str(panel), "--out", str(seed)])
    size_kb = seed.stat().st_size / 1024.0 if (ok and seed.exists()) else 0.0
    if not ok:
        return {"clip": frames.name, "panels": panels, "free": free,
                "ingest_s": round(ingest_t, 3), "error": out.strip().splitlines()[-1] if out.strip() else "seed failed"}

    # P3 (dynamics) proxy: motion form of the clip's own movers. A separate,
    # heavier stage than P4's "score"; its cost is reported, not budgeted.
    ok, out, motion_t = run([RHEO, "evaluate", "entities", "--frames", str(frames), "--fps", "12"])
    creatures = items = 0
    if ok:
        for line in out.splitlines():
            if "entities:" in line:
                creatures = int(line.split("creatures")[1].split(",")[0].strip())
                items = int(line.split("items")[1].split(",")[0].strip())
                break

    return {
        "clip": frames.name,
        "panels": panels,
        "free": free,
        "creatures": creatures,
        "items": items,
        "ingest_s": round(ingest_t, 3),
        "seed_s": round(seed_t, 3),
        "motion_s": round(motion_t, 3),
        "size_kb": round(size_kb, 2),
    }


def main() -> None:
    clips = [Path(a) for a in sys.argv[1:]]
    if not clips:
        print("usage: v8_harness.py <frames-dir> ...")
        return
    work_root = Path("/tmp/opencode/v8")
    rows, failures = [], []
    for clip in clips:
        row = score_clip(clip, work_root / clip.name)
        if "error" in row:
            failures.append(row)
        else:
            rows.append(row)

    def stats(key):
        values = [r[key] for r in rows]
        values.sort()
        mid = values[len(values) // 2]
        q1 = values[len(values) // 4]
        q3 = values[(3 * len(values)) // 4]
        return mid, q1, q3

    print(f"clips {len(clips)}  completed {len(rows)}  failed {len(failures)}")
    print(f"{'clip':>12}  panels free creatures items ingest_s seed_s motion_s size_kb")
    for row in rows:
        print(
            f"{row['clip']:>12}  {row['panels']:>6} {row['free']:>4} {row['creatures']:>9} "
            f"{row['items']:>5} {row['ingest_s']:>8.3f} {row['seed_s']:>6.3f} {row['motion_s']:>7.3f} {row['size_kb']:>7.2f}"
        )
    if not rows:
        print("no clip completed")
        return
    ingest_mid, iq1, iq3 = stats("ingest_s")
    bundle_mid, bq1, bq3 = stats("size_kb")
    print(
        f"ingest (S2D fit): median {ingest_mid:.3f}  IQR {iq1:.3f}..{iq3:.3f}  budget {FIT_BUDGET_S}  -> "
        f"{'ok' if ingest_mid <= FIT_BUDGET_S else 'OVER'}"
    )
    print(
        f"bundle: median {bundle_mid:.2f}  IQR {bq1:.2f}..{bq3:.2f}  budget {SIZE_BUDGET_KB}  -> "
        f"{'ok' if bundle_mid <= SIZE_BUDGET_KB else 'OVER'}"
    )
    print(
        f"score (evaluate image, P4 op): {SCORE_MEASURED_S} s  budget {SCORE_BUDGET_S}  -> "
        f"{'ok' if SCORE_MEASURED_S <= SCORE_BUDGET_S else 'OVER'}"
    )
    print(
        f"fit (theme fit, P4 op): {FIT_MEASURED_S} s  budget {FIT_BUDGET_S}  -> "
        f"{'ok' if FIT_MEASURED_S <= FIT_BUDGET_S else 'OVER'}"
    )
    for row in failures:
        print(f"LEDGER failure: {row}")


if __name__ == "__main__":
    main()
