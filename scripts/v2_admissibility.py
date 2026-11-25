#!/usr/bin/env python3
"""V2 admissibility: does the edge statistic separate the seed from its controls?

A gate statistic certifies nothing unless a null loses to it. This scores two
panel statistics on the same renders, with the same controls:

  edge agreement        Pearson correlation of edge-magnitude fields (the
                        statistic V2 has been quoting)
  orientation agreement signed-gradient agreement, i.e. does the render's edge
                        point the same way as the footage's

Controls: the same geometry with authored form, and a spatially shuffled source
patch (the metric must collapse). Paired bootstrap over panel-pose samples gives
the confidence interval of each difference; a statistic whose styled-minus-
control interval straddles zero is dead.

usage: python3 scripts/v2_admissibility.py <work-with-renders> <evidence> <frames> [samples]
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import v2_form_metric as E
import v2_panel_form as O


def bootstrap(differences, draws=2000, seed=12345):
    values = np.asarray([d for d in differences if np.isfinite(d)])
    if values.size == 0:
        return float("nan"), float("nan")
    rng = np.random.default_rng(seed)
    means = np.array([
        values[rng.integers(0, values.size, values.size)].mean() for _ in range(draws)
    ])
    return float(np.percentile(means, 2.5)), float(np.percentile(means, 97.5))


def main() -> None:
    work, evidence_path, frames = map(Path, sys.argv[1:4])
    draws = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
    scene = json.loads((work / "scene/sections/scene.bin").read_text())
    evidence = json.loads(evidence_path.read_text())
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    wanted = ("fit", "holdout") if "--split" in sys.argv and \
        sys.argv[sys.argv.index("--split") + 1] == "both" else ("fit",)
    poses = E.poses(scene, evidence, wanted)

    rows = []
    for name, pose in poses.items():
        source_path = frames / name
        styled_path = work / f"styled_{name}"
        authored_path = work / f"authored_{name}"
        if not (source_path.exists() and styled_path.exists() and authored_path.exists()):
            continue
        source_img = Image.open(source_path).convert("RGB")
        source = np.asarray(source_img.convert("L"))
        shuffled = np.asarray(E.shuffle(source_img).convert("L"))
        styled_gray = np.asarray(Image.open(styled_path).convert("L"))
        authored_gray = np.asarray(Image.open(authored_path).convert("L"))

        edge_source = E.gradient(source)
        edge_shuffled = E.gradient(shuffled)
        edge_styled = E.gradient(styled_gray)
        edge_authored = E.gradient(authored_gray)
        (oxs, oys) = O.signed_gradients(source)
        (oxh, oyh) = O.signed_gradients(shuffled)
        (oxt, oyt) = O.signed_gradients(styled_gray)
        (oxa, oya) = O.signed_gradients(authored_gray)
        owner, xs, ys = E.ownership(panels, pose, fov)
        for index in range(len(panels)):
            mask = np.zeros((E.H, E.W), dtype=bool)
            mask[ys[owner == index], xs[owner == index]] = True
            if mask.sum() < 512:
                continue
            sample = {"pose": name, "panel": index, "pixels": int(mask.sum())}
            for label, field in (("styled", edge_styled), ("authored", edge_authored)):
                value = E.score(edge_source, field, mask)
                sample[f"edge_{label}"] = np.nan if value is None else value
            value = E.score(edge_shuffled, edge_styled, mask)
            sample["edge_shuffled"] = np.nan if value is None else value
            for label, (gx, gy) in (("styled", (oxt, oyt)), ("authored", (oxa, oya)),
                                    ("shuffled", (oxh, oyh))):
                observed = O.structure(oxs, oys, mask)
                rendered = O.structure(gx, gy, mask)
                if observed is None or rendered is None:
                    sample[f"orientation_{label}"] = np.nan
                else:
                    sample[f"orientation_{label}"] = O.compare(observed, rendered)[0]
            rows.append(sample)

    if not rows:
        print("no samples")
        return
    print(f"panel-pose samples {len(rows)}")
    for statistic in ("edge", "orientation"):
        print(f"{statistic} agreement")
        for label in ("styled", "authored", "shuffled"):
            values = np.array([row[f"{statistic}_{label}"] for row in rows])
            values = values[np.isfinite(values)]
            print(f"  {label:9} median {np.median(values):+.4f}  mean {values.mean():+.4f}"
                  f"  n {values.size}")
        for label in ("authored", "shuffled"):
            differences = []
            wins = 0
            total = 0
            for row in rows:
                a = row[f"{statistic}_styled"]
                b = row[f"{statistic}_{label}"]
                if not (np.isfinite(a) and np.isfinite(b)):
                    continue
                differences.append(a - b)
                wins += int(a > b)
                total += 1
            low, high = bootstrap(differences, draws)
            print(f"  styled - {label:8} mean {np.mean(differences):+.4f}"
                  f"  CI [{low:+.4f}, {high:+.4f}]  wins {wins}/{total}")
    # Per-panel intervals: a pooled mean hides whether one plane carries the
    # statistic (measured: panel 1, the largest, is uncorrelated).
    print("per panel (orientation agreement, interval over poses)")
    for panel in sorted({row["panel"] for row in rows}):
        subset = [row for row in rows if row["panel"] == panel]
        pixels = int(np.median([row["pixels"] for row in subset]))
        differences = [row["orientation_styled"] - row["orientation_shuffled"]
                       for row in subset
                       if np.isfinite(row["orientation_styled"])
                       and np.isfinite(row["orientation_shuffled"])]
        styleds = [row["orientation_styled"] for row in subset
                   if np.isfinite(row["orientation_styled"])]
        low, high = bootstrap(differences, draws)
        print(f"  panel {panel:2} n {len(subset):3} px {pixels:5}"
              f"  styled {np.mean(styleds):+.3f}"
              f"  styled-shuffled {np.mean(differences):+.3f} CI [{low:+.3f}, {high:+.3f}]")

    biggest = sorted(rows, key=lambda row: -row["pixels"])[:5]
    print("dominant panels")
    for row in biggest:
        print(f"  {row['pose']} panel {row['panel']} px {row['pixels']}"
              f"  edge {row['edge_styled']:+.3f}/{row['edge_shuffled']:+.3f}"
              f"  orientation {row['orientation_styled']:+.3f}/{row['orientation_shuffled']:+.3f}")


if __name__ == "__main__":
    main()
