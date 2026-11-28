# Plan A — carry the surface material as a field on the surface, not a world-tiled grid

Date: 2026-11-28

## Problem, with numbers

The generated world's brick faces flicker under a slow camera pan; an empty flat
cube does not. Bisection on identical geometry, only the material kind changed
(temporal second difference, slow pan):

```
kind 0 plank      0.118
kind 3 brick      0.481   (4x)
kind 6 concrete   0.172
kind 7 stone      0.233
```

Falsified causes (kept out of the design):

- **Aliasing?** No: `--ssaa 2/3` does not reduce it (0.481 -> 0.485 -> 0.459).
  It is resolved spatial variation, not sub-pixel aliasing.
- **Per-cell identity?** No: fading shade/overfired/tint/chip leaves 0.484.
- **Mortar contrast?** No: milder mortar 0.468.
- **Lighting / GI / TAA / shadows / chart-GI?** No: neutral or ~10%.
- **Relief?** Partial: 0.481 -> 0.357 (~26%).
- **Field texture tiling?** Contributes 0.13 of the large-scale part; higher
  tile frequency is worse (scale 4 -> 0.644).

The brick flicker that remains is the brick's **fine within-cell texture,
resolved and moving with the camera**, plus the world-tiled grid sliding. Plank
(few, wide, smooth cells) is stable. It is not a bug in the temporal pipeline; it
is a *representation* problem: a world-tiled procedural brick grid painted on a
surface is a Cartesian imposition that slides.

## The upgrade (form, not magnitude)

The surface's material is its **own observed radiance, carried on the surface** —
one mapping per face, band-limited by the surface footprint. No world-space tiling
grid, no second procedural grid.

Nothing in 496 needs new theory; it needs the panel-local UV that already exists in
the level's triangle store (`level.rs` writes panel-local 0..1 UVs for inferred
panels, line ~1037) to reach the shader, and the field atlas to be sampled by it
once per face.

## Steps

1. **Surface the panel UV.** The synth triangle carries per-vertex uv; the trace
   sets `hit.uv = 0`. Interpolate the triangle uv into `hit.uv` at the synth hit.
   Unit: a shader test that two opposite panel corners give 0 and 1.
2. **Thread it to the material.** Pass `hit.uv` into `shade` (single caller at
   `surface_linear`), and sample the field atlas by `fract(panel_uv * tiles)` with
   `tiles` a small per-panel count drawn from the panel's aspect (one or two per
   face, not per metre). The world-tiled `fract(uv*scale)` path is removed.
3. **Demote the procedural brick under the field.** When `camera.field_tex.x` is
   on, `synth_material_color` returns the base albedo (its pattern is the second,
   sliding representation). Keep the *relief* (form) for depth, or halve it.
4. **Keep the display dither** (already wired) for the 8-bit banding.

## Risks and guards

- **Blur.** One bake tile stretched over a 6 m face is low-resolution. Mitigate
  by tiling the tile `tiles = ceil(face / 2 m)` per face (a per-panel count, not a
  global grid) and by the existing mips. If the render gate drops > 0.12, raise the
  bake resolution or the per-face tile count.
- **Gate.** Hold the render gate (seed 33 coherence ~0.59, distance ~0.31, every
  statistic within 0.12) and the holdout (19.06 / 0.212 / 0.410). The observed
  faces bypass the field material, so the holdout is untouched.
- **Regression discipline.** Each step is measured on the kind-3 cube and the
  generated world; revert any step that does not move the metric.

## The falsifier

On the generated world, after steps 1-3, the temporal second difference over the
slow pan must fall from **0.600** toward the **flat floor** (the plank/concrete
range, ~0.12-0.17), with the render gate and holdout holding. Pass at <= 0.25.
Fail if < 30% drop, which would point at the relief normals alone (step 3b:
halve the relief gain and re-measure).

## Order

Step 1 (UV) is the load-bearing change; do it alone and verify the UV reaches the
shader (render a two-tone test tile). Then step 2 (sample by it), measure. Then
step 3 (demote procedural), measure. Commit each green step.
