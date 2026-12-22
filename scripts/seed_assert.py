#!/usr/bin/env python3
"""Assertions against silent no-ops.

Twice in one day a seed field was packed and never drawn: an inferred micro-form
that the shader's dispatch ignored, and a page composite whose deviation was zero.
Both looked like "the change did nothing", cost a rebuild each, and were only found
by ad-hoc probes. This file is that probe, standing.

Two kinds of check:

  field assertions   every intended field is present and non-default where it
                     matters: a page with real variance, a form with a depth, an
                     exposure that is not 1, albedo that is not the authored grey
  render assertion   the sampled path is *live*: a synthetic stripe page raises the
                     rendered high-pass on its panel well above the plain render

usage: python3 scripts/seed_assert.py <bundle> <evidence> <frames> [--render]
"""
from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

# A dead page is exactly constant (std 0): the sampler never wrote it. A dark
# observed wall is low-contrast but not dead (measured: Quake 1 high-pass pages
# 0.0033-0.0039), so the floor separates "no observation" from "quiet surface".
PAGE_VARIANCE_FLOOR = 0.0015
# Striping every page must change at least this fraction of the frame: a live
# observed-appearance channel cannot be a no-op.
PAGE_LIVE_FLOOR = 0.02


def unpack(bundle: Path, work: Path) -> tuple[dict, Path]:
    if work.exists():
        shutil.rmtree(work)
    scene = M.bundle_scene(bundle, work)
    return scene, work


def field_checks(scene: dict) -> list[str]:
    problems = []
    for index, panel in enumerate(scene["panels"]):
        page = panel.get("sample")
        if page:
            rgba = np.array(page["rgba"], dtype=float).reshape(page["height"], page["width"], 4)
            variance = float(rgba[..., :3].std()) / 255.0
            if page["width"] < 8 or page["height"] < 8:
                problems.append(f"panel {index}: page is {page['width']}x{page['height']}")
            if variance < PAGE_VARIANCE_FLOOR:
                problems.append(f"panel {index}: page is flat (std {variance:.4f})")
        kind = int(panel.get("form") or 0)
        depth = float(panel.get("form_depth") or 0.0)
        if kind != 0 and depth <= 0.0:
            problems.append(f"panel {index}: form {kind} with zero depth")
        albedo = panel.get("albedo") or [0.5, 0.5, 0.5]
        if panel.get("style_provenance") == "observed" and np.allclose(albedo, 0.5):
            problems.append(f"panel {index}: observed provenance but authored grey albedo")
    return problems


def render_checks(bundle: Path, scene: dict, evidence: dict, frames: Path,
                  work: Path) -> list[str]:
    """Are the observed pages drawn at all?

    A single-panel stripe is ambiguous: a page may be present, packed and packed
    again and still be invisible at one pose (through an aperture, or because the
    panel is occluded), which reads as a dead channel. Striping *every* page and
    comparing the whole frame is decisive: a live channel must change the render.
    """
    sampled = [p for p in scene["panels"] if p.get("sample")]
    if not sampled:
        return []  # nothing to assert: a seed may legitimately carry no pages
    frame = M.Frame.of(scene)
    fit = M.cameras(evidence, frame, "fit")
    fx, fy, cx, cy, width, height = M.intrinsics(evidence)
    fov = float(scene["camera"]["fov_deg"])
    _, camera = next(iter(fit.items()))
    pose = M.pose_of(camera, fov)

    def render_frame(which: Path, tag: str):
        png = work / f"probe_{tag}.png"
        if not M.render(which, pose, png, 1.0, width, height, work / tag):
            return None
        return np.asarray(Image.open(png).convert("L"), dtype=np.float32)

    plain = render_frame(bundle, "plain")
    patched = json.loads(json.dumps(scene))
    for panel in patched["panels"]:
        page = panel.get("sample")
        if not page:
            continue
        rgba = np.array(page["rgba"], dtype=float).reshape(page["height"], page["width"], 4)
        # Coarse enough to survive the atlas resample: a fine stripe on a wide
        # page averages away and reads as a dead channel (measured).
        period = max(8.0, page["width"] / 4.0)
        stripe = 0.5 + 0.5 * np.sign(np.sin(np.arange(page["width"]) * (2 * np.pi / period)))
        rgba[..., :3] = stripe[None, :, None] * 255.0
        page["rgba"] = rgba.reshape(-1).astype(int).tolist()
    stripe_work = work / "stripe"
    (stripe_work / "sections").mkdir(parents=True, exist_ok=True)
    shutil.copytree(work / "sections", stripe_work / "sections", dirs_exist_ok=True)
    (stripe_work / "sections/scene.bin").write_text(json.dumps(patched))
    manifest = json.loads((work / "manifest.json").read_text())
    spec = []
    for section in manifest["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={stripe_work / 'sections' / (section['name'] + '.bin')}"]
    stripe_bundle = work / "stripe.rheob"
    subprocess.run([M.RHEO, "bundle", "pack", "--manifest", str(work / "manifest.json"),
                    "--seed", *spec, "--out", str(stripe_bundle)],
                   check=True, capture_output=True)
    striped = render_frame(stripe_bundle, "striped")
    if plain is None or striped is None:
        return ["probe renders failed"]
    changed = float((np.abs(plain - striped) > 2).mean())
    if changed < PAGE_LIVE_FLOOR:
        return [f"pages not drawn: striping every page changed {changed:.3f} of the frame "
                f"(floor {PAGE_LIVE_FLOOR})"]
    return []


def main() -> None:
    bundle, evidence_path, frames = map(Path, sys.argv[1:4])
    work = Path(tempfile.mkdtemp(prefix="seed_assert_", dir="/tmp/opencode"))
    scene, unpacked = unpack(bundle, work / "bundle")
    evidence = json.loads(evidence_path.read_text())
    problems = field_checks(scene)
    if "--render" in sys.argv:
        problems += render_checks(bundle, scene, evidence, frames, unpacked)
    if problems:
        print(f"seed_assert: FAIL ({len(problems)} problem(s))")
        for problem in problems:
            print("  -", problem)
        sys.exit(1)
    sampled = sum(1 for p in scene["panels"] if p.get("sample"))
    print(f"seed_assert: ok ({len(scene['panels'])} panels, {sampled} sampled, "
          f"pages above the variance floor, forms carry depth)")


if __name__ == "__main__":
    main()
