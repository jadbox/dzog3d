# The glimmer: material is a field, not a grid

Date: 2026-11-28

## Context (numbers)

- `out/497` (empty flat cube, slow pan): no glimmer. Temporal second difference
  0.118; static 0.0000.
- `out/496` (generated world tour): heavy glimmer. Empty cube stable, brick world
  flickers — the glimmer scales with the **material's detail**.
- Same cube, only the material kind changed, slow pan, second difference (zero for
  smooth motion):

  ```
  kind 0 plank      0.118
  kind 3 brick      0.481
  kind 6 concrete   0.172
  kind 7 stone      0.233
  ```
- `--ssaa 2/3` does not reduce it (0.481 -> 0.485 -> 0.459): not aliasing.
- Freezing `detail_fade` to 1 (no screen-derivative LOD) makes it **worse**
  (0.481 -> 0.782): the fwidth fades are anti-aliasing, already halving it.
- Per-panel field mapping (Plan A step 1-2) removed the 1 m world grid and held
  the gate, but the brick glimmer stayed at ~0.55. Demoting the procedural brick
  darkened the world and regressed the gate.
- The per-panel bake now in `out/496` treats each face as an atom with its own
  mapping. That is the Cartesian move the user flags.

## Topics

1. What kind of thing is a surface's material?
2. Why is a uniform cube glimmer-free and a brick world not?
3. Is the per-face bake a fix or an atomism?

## The conversation

**Carmack.** The number is the whole story: 0.118 plank, 0.481 brick, 0.782 with
the fwidth fades frozen. The glimmer is the brick's **detail** moving under the
camera, and the fwidth fades are already doing half the work; freezing them makes
it worse. Supersampling does nothing, so it is not aliasing. So the levers are
exactly two: show **less detail**, or show detail that is **coherent with the
surface** so it does not read as noise. Cutting the detail is cheap and loses the
look. The honest target is a material whose detail is the footage's own, carried
on the surface.

**Hiley.** Then start from what a material is. A material is not a picture glued
on a face; it is the **radiance the surface unfolds from the field**, a relation
between the support and the light it has seen. The brick is a *procedure*: a grid
of cells, each a different shade, sampled by world position. That grid is a
Cartesian imposition — atoms (bricks) laid in a container (the wall) — and it
glimmers because it is a synthetic order that does not belong to the surface. A
uniform cube has no imposed order and so has nothing to glimmer. The per-face
bake is the same error one level up: it makes each face an atom with its own UV,
instead of sampling one field at a point.

**Carmack.** Concretely: one field, sampled at each surface point. The engine
already has it — the observed radiance on the surfels, the same field the holdout
reprojects. For the generated world, sample that field at the generated surface
point, per point, at the surface's own scale. Then the detail is the footage's,
coherent, and there is no tile, no per-face UV, no procedural cell grid to
glimmer. The cost is coverage: the chain extends past the source volume, so the
field must be defined where the source was never observed.

**Hiley.** That cost is the real question, and it is honest. Where the field is
observed, carry it. Where it is not, that is *inferred*, and its inference must be
labelled, not dressed as observed detail. The glimmer comes from painting
*invented* high-frequency detail (procedural cells) onto surfaces. The field-first
answer: observed detail where observed, a **low-frequency inferred continuation**
elsewhere — never a synthetic cell grid masquerading as material. Form, not
magnitude: the inference is the *shape* of the field, not a denser fake texture.

**Carmack.** So the design is: a single radiance field over the support; the
material at a generated point is the field sampled there; where the point maps to
no observation, the field is a smooth (low-frequency) inference, explicitly
labelled. The procedural brick is deleted, not tuned. The per-face UV is deleted.
The fwidth fades stay only as the pixel's own anti-aliasing, not as the material's
definition. That is one law and no grid.

**Hiley.** And it is idempotent: the same surface point gives the same radiance
for every observer, which is what a camera must be. The glimmer was the observer
changing the material (world-tiled cells re-sampled, and per-face maps), so the
appearance depended on who looked. Under one field, the observer only integrates
the field over its aperture; the material does not change.

## Critique

- **Carmack is right** that it is detail, that ssaa/freezing are dead ends, and
  that the two levers are detail amount or coherent detail.
- **Carmack's risk**: "delete the procedural brick" darkens the world (measured:
  mean 58, gate distance 0.346) because the observed bake is dim and blurry. The
  field must be strong enough to carry the detail before the brick is deleted.
- **Hiley is right** that the per-face bake and the procedural grid are both
  Cartesian impositions, and that the field is the non-atomist object.
- **Hiley's risk**: "inferred continuation" can become invention. The unobserved
  chain must be a *low-frequency* inference, labelled, not synthetic high
  frequency.
- **Both must respect the gate**: the earlier full field (demoted procedural) lost
  fidelity because the bake was too weak; the bake must improve first.

## What changes

1. **Stop mapping per face and stop the procedural grid.** The material is one
   radiance field over the support; sample it at the generated surface point.
2. **Strengthen the observed field** (a brighter, sharper per-surface bake) so it
   can carry the brick detail before the procedural brick is removed.
3. **Infer only low frequency** where the field is unobserved, and label it.

## The falsifier

Render the generated world with the material sampled from the observed field at
each surface point, procedural brick removed, and the bake brightened enough that
the render gate's distance is no worse than the current 0.297. Measure the
temporal second difference over the slow pan: pass if it falls toward the uniform
floor (~0.12-0.17); fail if the distance or contrast regresses first, which would
mean the bake is not yet strong enough to carry the material.

## Executive overview

**Problem.** The generated world glimmers because it paints synthetic brick detail
(a world-tiled procedural grid) and now per-face maps onto the surfaces. A uniform
cube does not glimmer because it has no imposed order. The glimmer is the detail
moving, and supersampling/LOD tricks are falsified.

**What the conversation changed.** It rejected the per-face bake as the same
atomism as the brick grid, and set the real object: the material is **one observed
radiance field over the support**, sampled per surface point, idempotent in the
observer. Procedural cells and per-face UVs are deleted, not tuned.

**Learned.** The glimmer is a *representation* artifact, not a temporal or
aliasing bug: a synthetic order painted on a surface. The cure is to carry the
surface's own observed field, and to infer only low frequency where it was never
observed.

**Order of work.** (1) Strengthen the bake so the observed field can carry the
brick (measured against the gate). (2) Sample the field per surface point; delete
the per-face UV and the procedural brick. (3) Low-frequency labelled inference for
the unobserved chain. Each step gated.

## Follow-up measurement (bake is the blocker)

Inspected the baked field tiles (unpacked from `tc_33`): they are **not a clean
material**. They contain whole-room smears, a doorway, big diagonal triangles and
blank tiles. The bake projects a plane point into a view and samples that pixel
with no visibility test, so it inherits occluded and off-surface content. That is
why the field cannot replace the procedural brick.

Added a visibility test using the measured dense depth (`evidence/dense`, DNSV):
reject a sample whose witness depth disagrees with the projected point. Result:
the tiles become clean where visible but **~47% flat grey**, because the dense
depth's view order/scale does not match the appearance views well enough; a loose
tolerance rejects too much. Reverted rather than ship a half-flat bake.

**The order of work changes:** step 1 is not "brighten the bake" but **make the
bake sample only visible surface**, by matching the dense depth to the appearance
views (name/order/scale) and testing occlusion. Only then can the field carry the
brick and the procedural grid be removed. Falsifier unchanged: glimmer toward the
uniform floor with the gate holding, after a clean, visible-only bake.

## Dense-depth calibration (measured)

- `evidence/appearance` (OBSV, 30 views, 960x540) and `evidence/dense` (DNSV, 30
  views, 240x135) match by **name and order** (30/30). Depth is in metres
  (median 5.0, max 53), valid on 69% of pixels (31% holes).
- Visibility test with the correct semantics — reject only a *measured* witness
  that disagrees, accept a hole — cleans the occluded smears: the tiles are now
  clean material, no garbage rooms (`d7e7435`). Gate holds (contrast 0.627,
  coherence 0.546, distance 0.325; controls 5.0 / 0.56).
- **Coverage is the limit.** A frontal gate (cosine >= 0.5) leaves ~40% of texels
  unobserved (filled flat). Lowering it to 0.15 fills to 14% but the tiles become
  **streaky**: a plane patch baked from a perspective view stretches at any
  grazing angle, even when the surface is correct. So the smear is grazing
  stretch, not only occlusion, and the frontal gate is load-bearing.

## Conclusion

The observed-field bake cannot carry the brick from 30 views: frontal-only leaves
40% grey, grazing fills with stretch. The perfect field-first solution needs a
**proper multi-view texture bake** (per-surfel, front-facing, fused across dense
views — the MVS texture-atlas problem), not a per-plane patch projection. The
glimmer persists because the procedural brick supplies the detail the bake cannot.

**Next concrete step:** a per-surfel front-facing texture bake — unproject the
visible surfels, keep only samples whose surface is front-on to their view, and
splat into the material tile — so coverage is real surface, not a stretched
patch. Falsifier: grey < 10%, no grazing streaks, gate distance <= 0.33.

## The glimmer measured, not guessed (2026-11-28, after Plan A)

A new instrument resolves *where* and *what kind* of change the glimmer is:
`scripts/flicker.py` reports the temporal second difference and the residual
after removing an exact rotation homography `H(b←a) = K R_bᵀ R_a K⁻¹` (a
pure rotation has no parallax, so the warp is exact). A synthetic, perfectly
antialiased brick pan at the same sub-pixel speed scores **0.025**, so the
metric can distinguish a clean moving image from a changing one.

Measured on the same cube geometry, slow pan (0.0005 rad/frame):

| configuration | second difference |
| --- | --- |
| plank (smooth, few edges) | 0.118 |
| brick | 0.481 |
| brick, `--ssaa 2 / 3 / 4` | 0.485 / 0.459 / 0.431 |
| brick, 4× native render + external box downsample | 0.434 |
| brick, `detail_fade` frozen to 1 (no LOD) | 0.782 |
| brick, `fwidth` footprint → analytic camera aperture | 0.458 |
| brick, brick relief off | 0.328 |
| brick, FXAA off | 0.487 |
| brick, TAA off / shadows off / chart-GI off / dither off | 0.458 (no change) |

**The spatial map is the finding.** Rendering the per-pixel second difference as
an image shows the **brick faces black and every mortar joint and brick border
bright**. The faces do not flicker at all; only the high-contrast discontinuities
do. That kills every theory that puts the cause in the material's bulk
(mottle, speckle, per-brick shade) and puts it on the joints.

**It is not a temporal integration bug.** The frame sequence is statistically
indistinguishable from a rigid translation of one still frame: shifting frame 7
by 0.38 px/frame reproduces the measured 0.483 against 0.481; the plank's
0.1175 against 0.1178. There is no state, history, or accumulation error. What
is left is the sampling of fine, high-contrast detail.

**It is also not fully sampling.** Sweeping the pan speed, the second difference
grows as **v^0.8** (0.159 → 0.270 → 0.458 → 0.775 → 1.342 for 2× steps), between
the v¹ of aliasing energy and the v² of a band-limited image's curvature. So the
joint is *partly* resolved and *partly* aliased — it sits right at the sampling
limit, which is why supersampling gains only 10 % and freezing the fade loses.

**Conclusion.** The glimmer is a *band-limit* property of the material, not a
bug in the field, the GI, or the clock: the joints are drawn sharper than the
display's own sample spacing, and a joint at 1–3 px on a high-contrast edge has
no stable appearance under sub-pixel motion. The levers, in measured order:
relief (−28 %), the camera-aperture footprint (−5 %), softer joint profile
(next), more display samples per pixel (10 %). Restoring the *observed* field
cannot help this by itself: the flicker is in the joint's geometry/albedo, and
the bake is only a colour patch.

**The landed change.** `pixel_footprint(p, n)` — the camera's angular pixel
projected onto the surface — replaces `fwidth` in the brick joint, mottle,
speckle, mortar grain, and the plaster grid. The material is now a function of
the surface point, not of the sample grid; measured −5 % on the brick and the
render gate holds (coherence 0.576, contrast 0.626, distance 0.297).

## The joint's shared boundary (2026-11-28)

The brick chip was keyed by the *cell*: `hash21(floor(bu), floor(bv))`. A mortar
line is shared by the two bricks it separates, so one side chipped and the other
did not, and the height field stepped by the pit depth (0.45) exactly on the
border. The finite-difference normal turns that cliff into a one-pixel bright
line which has no appearance of its own. Keying the chips by the **line**
(`floor(bu)` for vertical, `floor(bv)` for horizontal) makes the two faces meet
exactly. The brick height field also had un-widened `smoothstep` joints while the
albedo joint was aperture-widened; both now use `pixel_footprint`, so colour and
height are one material seen two ways.

| | second difference |
| --- | --- |
| brick cube, before | 0.458 |
| brick cube, boundary-keyed chip + aperture joint in the height | **0.427** |
| plank cube (control) | 0.118 (unchanged) |
| generated world | 0.547 → **0.519** |

Render gate: coherence 0.576, contrast 0.625, distance 0.296 (was 0.297) — PASS.

**Independent image check (Qwen3VL-8B, CPU).** On `out/498`: "Narrow corridor
with 3 openings … right wall has horizontal brick pattern (light brown, gray,
tan bricks); far wall is dark wood paneling. Ceiling: brown wood grain … with a
central light source. Lighting: single warm ceiling light casting downward glow
and shadows." Artifacts named: smearing near edges and in dark areas, repeated
wood grain and brick patterns, banding in the darker areas. The next three
targets are therefore: tiled repetition, banding, edge smear.

## The tall bricks: a normalized UV is a Cartesian imposition (2026-11-28)

Independent read of `out/498` (Qwen3VL-8B): the brick wall's courses looked
stretched. The cause was in the producer, not the shader: an inferred panel's
surface coordinate was normalized 0..1 on **both** axes, so the field page was
painted through the face's aspect. A 6.0 x 2.9 m wall got a 2.07:1 vertical
stretch. The procedural brick is world-space and was never stretched; the
*observed page* was.

One unit of the surface coordinate is now the panel's v extent, so a page covers
the same metres per unit on both axes on any rectangular face. Checked by a unit
test (`inferred_panel_uv_is_physical_so_a_page_cannot_stretch`) and by the VLM:
"the brick wall on the right has normal brick courses -- bricks are wider than
tall. No wall texture appears vertically stretched or smeared."

With square texels, one page per face is the best measured setting:

| | distance | coherence | slow-pan 2nd difference |
| --- | --- | --- | --- |
| 2 pages per face | 0.2838 | 0.5461 | 0.4508 |
| 1 page per face | **0.2755** | **0.5510** | 0.4608 |

All within the 0.12 statistic band; gate PASS. Artifacts: `out/500`, `out/501`.
