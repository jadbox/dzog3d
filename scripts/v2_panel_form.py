#!/usr/bin/env python3
"""V2 per-panel form instrument: does a panel's rendered micro-form match the
footage's structure at that panel, independent of colour and of edge position?

For every observed pose, render the seed, project each panel (nearest-panel
ownership), and compare the *micro-form* inside the panel:

  orientation agreement  mean cos(2 dtheta) over pixels where both fields carry
                         an edge (each field's own 70th percentile, so density
                         does not decide the score). Spatial: a tile shuffle
                         destroys it.
  edge coverage          Jaccard of the two edge sets: how much of the panel's
                         structure exists in both places.
  orientation histogram  Bhattacharyya similarity of the gradient-weighted
                         orientation histograms. Reported, not gated: a spatial
                         shuffle preserves a histogram by construction.

Controls: the authored bundle (same geometry, authored form) and a spatially
shuffled source patch.

usage: python3 scripts/v2_panel_form.py <styled> <authored> <evidence> <frames> <work>
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M
import v2_form_metric as V


def signed_gradients(gray):
    return M.signed_gradients(gray)


def structure(gx, gy, mask):
    return M.structure(gx, gy, mask)


def compare(source, rendered):
    return M.compare(source, rendered)


def main() -> None:
    styled, authored, evidence_path, frames, work_root = map(Path, sys.argv[1:6])
    evidence = json.loads(evidence_path.read_text())
    scene = V.unpack(styled, work_root / "scene")
    panels = [([p["min"][0], p["min"][1], p["min"][2]],
               [p["max"][0], p["max"][1], p["max"][2]]) for p in scene["panels"]]
    fov = float(scene["camera"]["fov_deg"])
    poses = V.poses(scene, evidence)

    def exposure_for(bundle: Path) -> float:
        name, pose = next(iter(poses.items()))
        probe = work_root / f"probe_{bundle.stem}.png"
        if not V.render(bundle, pose, probe, 1.0, fov, work_root / f"p_{bundle.stem}"):
            return 1.0
        source = np.asarray(Image.open(frames / name).convert("L"), dtype=float)
        rendered = np.asarray(Image.open(probe).convert("L"), dtype=float)
        return float(source.mean() / max(rendered.mean(), 1e-3))

    styled_exposure = exposure_for(styled)
    authored_exposure = exposure_for(authored)
    print(f"exposure styled {styled_exposure:.2f} authored {authored_exposure:.2f}")

    rows = []
    for name, pose in poses.items():
        source_path = frames / name
        if not source_path.exists():
            continue
        style_png = work_root / f"fstyled_{name}"
        authored_png = work_root / f"fauthored_{name}"
        if not (V.render(styled, pose, style_png, styled_exposure, fov, work_root / "s")
                and V.render(authored, pose, authored_png, authored_exposure, fov, work_root / "a")):
            continue
        owner, xs, ys = V.ownership(panels, pose, fov)
        source_img = Image.open(source_path).convert("RGB")
        shuffled_img = V.shuffle(source_img)
        sources = [np.asarray(source_img.convert("L")),
                   np.asarray(shuffled_img.convert("L"))]
        styles = [np.asarray(Image.open(style_png).convert("L")),
                  np.asarray(Image.open(authored_png).convert("L"))]
        for index in range(len(panels)):
            mask = np.zeros((V.H, V.W), dtype=bool)
            mask[ys[owner == index], xs[owner == index]] = True
            if mask.sum() < 512:
                continue
            (gxs, gys) = signed_gradients(sources[0])
            (gxh, gyh) = signed_gradients(sources[1])
            (gxt, gyt) = signed_gradients(styles[0])
            (gxa, gya) = signed_gradients(styles[1])
            s_true = structure(gxs, gys, mask)
            s_shuf = structure(gxh, gyh, mask)
            s_style = structure(gxt, gyt, mask)
            s_auth = structure(gxa, gya, mask)
            if None in (s_true, s_shuf, s_style, s_auth):
                continue
            rows.append((
                name, index, int(mask.sum()),
                compare(s_true, s_style),
                compare(s_true, s_auth),
                compare(s_shuf, s_style),
                s_true["energy"], s_style["energy"],
            ))
    if not rows:
        print("no panel-pose samples")
        return
    def median(values):
        values = [v for v in values if np.isfinite(v)]
        return float(np.median(values)) if values else float("nan")
    print(f"panel-pose samples {len(rows)}")
    print(f"orientation agreement  styled {median([r[3][0] for r in rows]):+.4f}"
          f"  authored {median([r[4][0] for r in rows]):+.4f}"
          f"  shuffled {median([r[5][0] for r in rows]):+.4f}")
    print(f"edge coverage           styled {median([r[3][1] for r in rows]):.4f}"
          f"  authored {median([r[4][1] for r in rows]):.4f}"
          f"  shuffled {median([r[5][1] for r in rows]):.4f}")
    print(f"orientation histogram   styled {median([r[3][2] for r in rows]):.4f}"
          f"  authored {median([r[4][2] for r in rows]):.4f}"
          f"  shuffled {median([r[5][2] for r in rows]):.4f}")
    print(f"edge energy             source {median([r[6] for r in rows]):.4f}"
          f"  render {median([r[7] for r in rows]):.4f}")
    print(f"fraction agreement>0.2  styled {np.mean([r[3][0] > 0.2 for r in rows]):.3f}")
    rows.sort(key=lambda r: -r[2])
    for r in rows[:5]:
        print("  %s panel %d px %d  agreement %+.3f coverage %.3f hist %.3f"
              % (r[0], r[1], r[2], r[3][0], r[3][1], r[3][2]))


if __name__ == "__main__":
    main()
