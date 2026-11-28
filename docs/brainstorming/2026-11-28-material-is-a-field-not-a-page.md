# The material is a field, not a page per panel

Date: 2026-11-28. Measured decision, not preference.

## What was tried

`generate field` baked a page per observed panel and attached it to the generated
panels as `Panel.sample` (inline RGBA in the scene JSON). It measured:

- pages attach to 17 generated panels;
- atlas + pages vs atlas only: **1.36 %** of the frame differs;
- page resolution 48 -> 128: **no change at all**;
- a shader probe that paints the sampled-page branch magenta: **0 of 230,400 pixels**.

So the page never reaches the surface. The 20 % that earlier looked like page
coverage was the *class atlas*.

## Why it is the wrong shape, not just a bug

A page per panel is the Cartesian move: one bitmap glued to each atom of geometry.
It has to be duplicated per panel (17 copies in the scene JSON, which is what capped
its resolution), it needs a matching rule between source and generated panels, and it
changes nothing if any link in that chain is wrong -- as measured.

The engine already has the non-atomist object: **one observed field** over the
support, the same one the holdout reprojects. A surface's material is the field
sampled at the surface point, in the frame the footage had; a point the footage never
saw is an *inferred* continuation, labelled.

## What that implies

1. Delete the per-panel page producer and the `Panel.sample` plumbing from the
   generator path. Do not repair it: repairing it would ship the atomism.
2. Sample the observed field at the generated surface point. The renderer already
   loads it (`load_observed_field`: views, panels, surfels); the missing piece is the
   lookup in the shading path for generated surfaces.
3. Keep the class atlas only as the *low-frequency* colour it measurably is (~19 % of
   the frame), and label it as inferred continuation, not observed material.
4. Where the field has no observation, the surface is fitted albedo, and says so.

## The falsifier

On the level seed, the fraction of the frame whose radiance comes from the observed
field must rise above the 1.4 % the page achieved -- and the eye-level still must show
the footage's own wall, doorframe and floor tones rather than uniform grey -- while the
room stays at 24.87 x 4.74 x 21.17 m with the eye at 1.60 m.

## Step 1 done: the page channel is deleted

`generate field` no longer bakes or attaches per-panel pages. Verified on the level
seed: **0 of 53 generated panels carry a `sample`**, and the room is unchanged
(43.25 x 6.27 x 78.96 m from 24.87 x 4.74 x 21.17 m, eye 1.60 m). The edge-level
still is unchanged in mean and spread, as it must be: the channel never contributed.

## Step 2, the integration point (next concrete work)

The field is not in the bundle yet. The seed's scene carries panels; the coloured
points that *are* the observed radiance field are not stored in a form the renderer
can sample. So the next step has two ends:

1. **producer**: write the seed's coloured points into a coarse 3-D colour field
   section (`material_field`, e.g. 32^3 RGB8 over the room box), labelled
   `inferred-continuation` -- this is the low-frequency continuation the moto allows,
   and the only material a single-view capture can honestly supply;
2. **consumer**: sample that field at the generated surface point in `shade`, blending
   toward it by a distance kernel, and keep the fitted albedo where the field has no
   observation.

That is the smallest real step: one support, one lookup, no per-panel bitmap, no
matching rule. The falsifier from above stands unchanged.
