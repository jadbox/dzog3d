# Brick flicker: the aperture is the operator

Date: 2026-11-28

## Context (numbers first)

- `out/497` (empty flat cube, slow pan): no visible issue. Static camera at the
  scene pose and at a novel pose: temporal std **0.0000**. The renderer is
  deterministic and does not stream GI; float drift is not the cause.
- `out/496` (generated world tour): large surfaces "get slightly lighter" over
  a couple of frames.
- Falsifier on **identical cube geometry**, only the material kind changed, slow
  pan (0.0005 rad/frame), temporal **second difference** (zero for smooth
  motion, nonzero only for flicker):

  ```
  kind 0 plank      0.118
  kind 3 brick      0.481   (4x)
  kind 6 concrete   0.172
  kind 7 stone      0.233
  ```

  The brick (kind 3) is the flicker. The empty cube with plank/concrete is
  stable; the generated world's walls are brick.
- Earlier ablations on the generated world: GI (`field_gain`) ~11%, field
  texture +0.16, TAA/shadow/chart-GI/specular/dither neutral. The 8-bit display
  dither was dead and is now wired (commit `0774c10`); it removed banding, not
  the brick flicker.

## Topics to discuss

1. Why does a *brick* pattern flicker when a *plank* pattern on the same face
   does not?
2. Is the fix another `detail_fade` term on the brick sub-features, or one
   operator over the whole material?
3. What is the pixel, in the field-first ontology?

## The conversation

**Carmack.** Measure, then cut. Same geometry, same light, same camera: brick
0.481, plank 0.118. So it is the brick *function*, not the scene. The brick is a
discontinuous function of surface position: cell identity `hash21(id)` is
constant per cell and **jumps** at every boundary, the joints are step edges, the
pits are a hash at 170/m. A point sample of a discontinuous function aliases the
moment the camera moves, because a pixel sitting on a boundary flips between two
bricks. `detail_fade` fades a term when the *whole brick* is sub-pixel, but at
tour distance a brick is five to ten pixels, so the fade is near one and the
boundaries still flip. Plank (0.118) has few, wide, low-contrast cells; brick has
many hard cells. The falsifiable claim: the flicker is the **cell-boundary step**,
not the lighting. Prefilter the cell function and it drops.

**Hiley.** You are describing the symptom correctly and reaching for the wrong
cure. `detail_fade` on the joints, another on the shade, another on the pits, a
third on the chip — that is a Cartesian pile: each sub-feature treated as a
separate atom with its own threshold. The whole is simpler. The pixel is not a
point. It is a **finite aperture**, a small region of the surface. What the
observer records is the material **integrated over that aperture**, not the
material at its centre. A discontinuous function sampled at the centre aliases;
the same function *integrated over the aperture* is continuous in the camera by
construction. The perfect solution is not a set of fades; it is the one law the
renderer already believes elsewhere — the observer is an idempotent of finite
extent, and the image is its projection of the field. So the material is the
area mean over the pixel footprint.

**Carmack.** Fine, but "integrate over the aperture" has to cost. Area-integrating
a procedural brick analytically is a mess of conditionals — the very thing we are
trying to avoid. Monte Carlo: evaluate the material at a handful of jittered
points inside the footprint and average. Four taps at half-pixel offsets already
halve the boundary variance; eight nearly vanish it. The cost is N times the
material eval, which is small next to the trace. And it is *one* operator over
*every* sub-feature — joints, shade, pits, chip, the atlas tile — so it deletes
the per-term fades rather than adding to them. That is cutting, not patching.

**Hiley.** Now we agree, and it is not a hack. The N jittered samples are N
explicate projections of one enfolded material field; their mean is the aperture's
projection. Notice what it buys beyond anti-aliasing: the same operator band-limits
the *atlas* sample and the *procedural* cell with one law, so the atlas and the
procedural pattern stop being two representations glued by a weight — they are
two faces of one material field, each integrated over the same footprint. Form,
not magnitude: the footprint is a *ratio* of the surface to the pixel, so the
operator is scale-invariant. No magic per-feature thresholds.

**Carmack.** Two cautions. First, jitter must be **deterministic and screen-
anchored** — a hash of the pixel plus the tap index, not a time-varying RNG — or
we trade a temporal flicker for a spatial noise that crawls. Second, do not
supersample the whole shader; supersample only the **material** (`synth_material_color`
and the atlas fetch), because that is where the discontinuity lives. Lighting is
smooth and must not be paid N times.

**Hiley.** And keep the pixel's finite aperture explicit in the *sampling of the
atlas* too: the same footprint, in surface space, chooses the band. A screen-space
LOD is a different observer than the surface footprint; one law, the surface
aperture, for both.

## Critique

- **Carmack is right** that the loyal measurement is the bisection: same
  geometry, only the kind changed. That isolates the brick function and rules out
  GI, TAA, LOD, and the atlas as the primary cause.
- **Carmack is at risk** of the "just add another fade" reflex. The per-term
  `detail_fade` pile is already large; more fades is the atomist trap.
- **Hiley is right** that the cure is one operator, and that the pixel is a finite
  aperture, which is already the engine's ontology (observer as idempotent).
- **Hiley is at risk** of under-costing: "integrate the aperture" is only cheap
  if done by a few deterministic taps over the *material* alone, not the shader.
- **Both missed** the prior failure mode: this project has mistaken a data
  structure for the truth before. The falsifier below must gate the operator, not
  the argument.

## What changes

1. **One aperture operator over the material.** Replace the per-term brick fades
   with a deterministic N-tap (N=4, then 8) average of the *material* over the
   pixel footprint: `synth_material_color` and the atlas fetch, at half-pixel
   jittered offsets hashed by pixel+tap. Lighting is untouched.
2. **The footprint is the band parameter**, in surface space, shared by the
   procedural cell and the atlas sample. No screen-space LOD for the material.
3. **Delete the redundant per-term fades** where the aperture operator subsumes
   them (the brick shade, pits, mottle, mortar grain, and the atlas LOD) — fewer
   conditionals, fewer magic numbers.

## Falsifier results (measured, not argued)

Two falsifiers were run on the same kind-3 brick cube, slow pan, temporal second
difference:

- **Aperture / aliasing — falsified.** `--ssaa 2` (render 2x, box-filter) and
  `--ssaa 3` do *not* reduce the brick flicker: 0.481 -> 0.485 -> 0.459. If the
  cause were sub-pixel aliasing, supersampling would cut it. It does not. The
  flicker is **resolved spatial variation sliding with the camera**, not aliasing.
- **Relief — partial.** Turning `surface_relief` off drops 0.481 -> 0.357 (~26%).
  Gain 0.35 -> 0.386. So the brick's *relief normal* is a quarter of it; the
  other ~0.24 is the **procedural brick cell/joint pattern** itself (shade and
  mortar), which is resolved and slides.

So the real cause is not the pixel aperture. It is a **world-tiled procedural
brick grid** painted on the surface: each brick is a slightly different shade and
the mortar is a hard line, so panning slides a resolved pattern across the face.
Plank (few, wide cells) is stable; brick (many hard cells) is 4x.

## The corrected perfect solution

Do not paint a world-tiled procedural brick grid on a surface at all. The
surface's appearance is its **own observed radiance** -- a field fixed to the
support, not a global pattern sampled by world coordinates. A world-tiled grid is
a Cartesian imposition; when the camera slides, the grid slides. The observed
field does not slide: panning reveals the same surface texels, smoothly.

The order this implies: sharpen the per-surface observed bake (per-plane
orthographic, best view -- the earlier path), let it carry the brick pattern, and
demote the procedural brick to a low-frequency modulation (or remove it). The
procedural cell grid is the flicker; the observed field is the cure the project
already has the machinery for.

## The next falsifier

On the generated world, replace the procedural brick color with the observed
per-surface field (procedural demoted to a broad modulation) and measure the
kind-3 / generated-world temporal second difference. Pass if it falls toward the
plank floor (~0.12) with the render gate holding. Fail if it does not, which
would point at the relief normals alone.

## The aperture operator (superseded, kept for the record)

Implement the N=4 aperture operator over the material on the *same* cube test.
Measure the kind-3 brick temporal second difference over the slow pan:

- **pass** if it falls from 0.481 toward the plank floor 0.118 (target ≤ 0.20),
  while kind-0 stays ≤ 0.13 and the render gate holds (seed 33 coherence,
  distance within 0.12; holdout 19.06/0.212/0.410 ± noise);
- **fail** if the drop is < 30%, which would mean the cell boundary is not the
  cause and the flicker is elsewhere (then bisect the atlas fetch alone).

## Executive overview and insights

**Problem.** The generated world's flat faces flicker under motion; an empty
cube does not. Bisection on identical geometry isolates it to the **brick
material**, not lighting, GI, TAA, or LOD.

**What the conversation changed.** It moved the fix from "another `detail_fade`
on the brick joints" (an atomist pile) to **one operator**: the pixel is a finite
aperture, so the material is its **area mean over the footprint**, computed by a
few deterministic taps over the material alone. The atlas and the procedural
pattern become two projections of one material field, band-limited by one
surface-space footprint.

**What was learned.** The flicker is not a tuning constant; it is a *point sample
of a discontinuous function*. The cure is to sample the field the way the observer
actually does — over an aperture — which is the engine's own ontology, not a
graphics patch.

**Order of work.** (1) N=4 aperture over the material; falsifier above. (2) If it
passes, delete the subsumed fades and re-measure both gates. (3) If it fails,
bisect the atlas fetch alone with the same operator.
