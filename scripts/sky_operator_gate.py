#!/usr/bin/env python3
"""The sky-operator gate: does the one visibility operator obey its law?

Two controls, both falsifiable:

  A. Face. An observed radiance is never relit. With every observed record
     forced to radiance (`RHEO_OPT_textures=0`), the sky emitter's delta must be
     exactly zero over the whole frame.

  B. Support. The operator must read the support the reconstruction measured.
     The diagnostic lens (`RHEO_OPT_sky_debug`) renders the shader's operator;
     the CPU operator here is the same hemisphere quadrature over the
     reconstruction's *points*. Per panel, the two must agree in rank and
     magnitude. A low correlation is a support defect, not a quadrature defect:
     the shader traces triangles, the footage's occluders (lattice slats) live
     in the points.

usage: python3 scripts/sky_operator_gate.py <bundle> <evidence> <out-dir>
       [--exposure E]
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M
import sky_visibility as S
import v2_form_metric as V

W, H = 960, 540


def luma(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("L"), dtype=float)


def ranks(values) -> np.ndarray:
    order = sorted(range(len(values)), key=lambda i: values[i])
    out = [0.0] * len(values)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and values[order[j + 1]] == values[order[i]]:
            j += 1
        mean = 0.5 * (i + j)
        for k in range(i, j + 1):
            out[order[k]] = mean
        i = j + 1
    return np.array(out)


def correlation(a, b) -> float:
    a, b = ranks(a), ranks(b)
    if a.std() == 0.0 or b.std() == 0.0:
        return 0.0
    return float(np.corrcoef(a, b)[0, 1])


def main() -> None:
    bundle, evidence_path, out = map(Path, sys.argv[1:4])
    exposure = float(sys.argv[sys.argv.index("--exposure") + 1]) if "--exposure" in sys.argv else 0.78
    out.mkdir(parents=True, exist_ok=True)

    scene = M.bundle_scene(bundle, out / "scene")
    evidence = json.loads(evidence_path.read_text())
    frame = M.Frame.of(scene)
    poses = V.poses(scene, evidence, ("fit",))
    fov = float(scene["camera"]["fov_deg"])
    name = sorted(poses)[0]
    pose = {**poses[name], "fov_deg": fov}

    def render(tag: str, *, extra: str | None, env: dict | None = None) -> Path:
        keep = dict(os.environ)
        try:
            os.environ.pop("RHEO_EXTRA", None)
            if extra:
                os.environ["RHEO_EXTRA"] = extra
            os.environ.update(env or {})
            png = out / f"{tag}.png"
            if not M.render(bundle, pose, png, exposure, W, H, out / "work"):
                raise SystemExit(f"sky gate: {tag} render failed")
            return png
        finally:
            os.environ.clear()
            os.environ.update(keep)

    print(f"pose {name}  exposure {exposure:.3f}")

    # --- A. Face: observed radiance is never relit -------------------------
    radiance = {"RHEO_OPT_textures": "0", "RHEO_OPT_bloom": "0", "RHEO_OPT_fxaa": "0"}
    off = luma(render("radiance_off", extra=None, env=radiance))
    on = luma(render("radiance_on", extra="--sky-emitter", env=radiance))
    moved = float(np.abs(on - off).max())
    print(f"\nA. face (observed radiance is not relit): max |delta| = {moved:.3f}")
    print("   " + ("PASS" if moved == 0.0 else "FAIL") + " (must be exactly 0)")

    # --- B. Support: the shader operator against the CPU operator ----------
    rlo = np.array(scene["room"]["min"], float) - 0.5
    rhi = np.array(scene["room"]["max"], float) + 0.5
    rmid = 0.5 * (rlo + rhi)
    dirs = S.hemisphere(12)
    panels = [(p["min"], p["max"]) for p in scene["panels"]]
    owner, _, _ = M.ownership(panels, pose, fov, W, H, stride=1)
    ids = [int(i) for i in np.unique(owner) if i >= 0 and (owner == i).sum() > 3000]

    cpu = {}
    for index in ids:
        side = S.observed_side(scene, evidence, index)
        lo, hi, axis, normal, _u, _v = S.panel_basis(scene["panels"][index], rmid, side)
        plane = float(normal[axis]) * 0.5 * (lo[axis] + hi[axis])
        grid, dims = S.occupancy(evidence, frame, rlo, rhi, 0.08,
                                 exclude_plane=(normal, -plane), dilation=1)
        field = S.visibility_field(scene["panels"][index], rmid, grid, dims, rlo, 0.08,
                                   32, 4.0, dirs, self_shell=0.25, side=side)
        if field is not None:
            cpu[index] = float(np.median(field))

    lens = luma(render("operator", extra=None, env={"RHEO_OPT_sky_debug": "1",
                                                    "RHEO_OPT_bloom": "0",
                                                    "RHEO_OPT_fxaa": "0"})) / 255.0
    rows = []
    print(f"\nB. support (shader operator vs CPU operator over the points)")
    print(f"{'panel':>5} {'cpu V':>6} {'gpu V':>6}")
    for index in ids:
        if index not in cpu:
            continue
        mask = owner == index
        if mask.sum() < 400:
            continue
        rows.append((index, cpu[index], float(lens[mask].mean())))
        print(f"{index:5d} {cpu[index]:6.3f} {lens[mask].mean():6.3f}")
    if len(rows) >= 3:
        rho = correlation([r[1] for r in rows], [r[2] for r in rows])
        gap = float(np.mean([abs(r[1] - r[2]) for r in rows]))
        print(f"   rank corr {rho:+.2f}, mean |gap| {gap:.3f} over {len(rows)} panels")
        print("   " + ("PASS" if rho > 0.5 and gap < 0.15 else
                       "FAIL (support defect: the carrier is coarser than the footage's occluders)"))
    else:
        print(f"   only {len(rows)} panels carry both operators; need 3")


if __name__ == "__main__":
    main()
