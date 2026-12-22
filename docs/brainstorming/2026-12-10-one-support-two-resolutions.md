# Team meeting: one support, two resolutions, one hit law

*2026-12-10 (third sitting). Carmack × Hiley, per
[`../brainstorming.md`](../brainstorming.md). Prompt: step back and judge
the whole path, not the next bug.*

## Context — what is true now, with numbers

- **Two appearance paths exist, and they disagree about what the world is.**
  - *CPU projector* (`project_field_observed`): per-pixel, with a **miss
    law** — when the density march misses, it searches the nearest view's
    depth field along the ray for the first crossing, then inverse-warps.
    Measured (ledger): held-out view 18.7 MAE, true 2 cm 3.5.
  - *Mesh carrier*: fused contact surface (98.1% of vertices witness-
    vouched), coherent geometry, verified collision, radiance pass-through,
    live warp at 73.7% agreement. Measured: observed pose 18.7, midpoint
    46.7, +21 cm 82.0.
  The mesh wins on geometry and loses on appearance, for one reason: **a
  mesh miss is background, and the projector's miss is a depth-field
  crossing.** Same support, two laws.
- **The A/B is not yet like-for-like.** The projector's 18.7 came from the
  held-out-*view* instrument; the mesh's 82.0 came from a +21 cm *shift*.
  Different instruments. A real comparison needs one pose set, the identity
  blit disabled on both (`RHEO_FIELD_AT_OBSERVED`), and the same source
  frames.
- **Observed radiance is still re-graded.** The display pass applies
  exposure + a filmic curve to everything; the world renders ~8% brighter
  than its own source (149 vs 137). Observed radiance is display-referred
  already; re-grading it is the same category error as re-lighting it.
- **Provenance now works on the GPU** (73.7% observed at an observed pose),
  and holes are still shown as sky rather than as Unknown.
- **Motors are unproven.** Excitation classification is directional on a
  fixed camera; no counterfactual rollout has beaten a no-change control.
- **Generality rests on one 3D capture** (16-view arc), two plane worlds,
  one honest refusal. 47 sources: 3 ingest, 14 fragmented, 28 stationary.

## Topics to discuss (decisions)

1. **D1 — Is the mesh carrier a detour, or the spine?**
2. **D2 — One appearance law, or two?** What happens on a miss?
3. **D3 — Does observed radiance pass through the display transform
   untouched?**
4. **D4 — What is the world model's output artifact** — a frame, or an
   account of what the world does?

## The conversation

**Carmack:** Start with the embarrassing number. We spent a day making a
mesh look like a photograph, and the projector we already had does that
better at novel poses: 18.7 on a held-out view against our 82 at +21 cm.
By the logic of our own method, the mesh is a regression and should be
deleted. Except it isn't, because the projector's geometry melts: it is a
picture painted on a surface that cannot survive a camera leaving the
surveyed tube, and it cannot be collided with. So we have two half-systems.
My question is which half owns the truth.

**Hiley:** Neither half owns it, and that is the diagnosis. You have split
one support into two representations and then argued about which is real.
The book is precise here: a surface is a distinction, a field is its flux,
and they are two faces of one thing. The fused surface and the depth
fields are not two worlds; they are two *resolutions* of the same support —
the surface is the near, coherent, explicate face (it has contact, so it
can be touched and collided with); the per-view depth fields are the dense,
view-limited face. The engine's error is that it treats a miss on one face
as emptiness instead of asking the other face. The projector already knows
the right law: on a miss, look along the ray in the depth field. The mesh
path simply forgot to ask.

**Carmack:** Then the fix is one function, not a rewrite: on a mesh miss,
run the projector's miss search. We already upload three witness depth
fields to the GPU for the warp — the same arrays the miss law needs. So
the shader gains a march on misses only, and the mesh stays as the near
face. That also collapses the two paths: one hit law (first evidence along
the ray, triangle or depth crossing, whichever is nearer), one appearance
law (the photo at that point), one provenance (which face spoke). Cost is
bounded because the march runs only where the mesh has no triangle — and
that is measurable in milliseconds, not argument.

**Hiley:** Careful with "whichever is nearer". The nearest evidence is not
automatically the truest: a depth field can cross in front of the mesh
because its depth is wrong at a grazing angle. The projector's own ledger
already learned this — a second view landing closer with a wrong depth
steals the pixel (inverse views 2 → 1 improved the holdout 22.9 → 18.7).
So the hit law must prefer the *vouched* face: a mesh triangle is a
multi-view agreement by construction (98.1% vouched); a depth crossing is
one view's word. Order: triangle, then depth crossing, and label the
second as inferred. Nearest-only is how we got the 21 cm limiter.

**Carmack:** Agreed, and that gives the A/B a clean form: same poses, same
frames, identity blit off, mesh+miss-law against the projector alone. If
the miss law is right, the mesh path should land within noise of the
projector at midpoints and +21 cm, *and* keep its collision and coherence.
If it does not, we learn the mesh is not the near face — and we say so.
Then the second thing: the display transform. Observed radiance is
display-referred; running it through our exposure and filmic curve is the
same mistake as re-lighting it. Pass it through, and gate it on demo3d so
authored scenes do not move.

**Hiley:** That is the provenance law applied to presentation: observed is
never upgraded, and never re-graded either. The grade is our inference
about how a scene should look; it has no claim on a pixel the footage
supplied. And while we are being honest about faces: a hole is a horizon,
not sky. The renderer currently answers "sky" where no face spoke, which is
an invented explicate claim. It should answer Unknown, in the same tint
the provenance view already uses. The horizon is part of the world model.

**Carmack:** Which brings the fourth question, and the one that decides
whether this is a renderer or a world. Right now the bundle's output is
frames. A world model's output is an account: the static support, the
periodic modes, the one-shot changes, the candidates that respond to an
observer — each with evidence and a confidence. We already have the pieces
(excitation classification, provenance, depth agreement); what we lack is
the artifact that states them. Call it the motor sheet. It is the thing a
bot reads and a stranger can check. But I will not put it before the
appearance law: a motor sheet describing a world that renders wrong is
worse than no sheet.

**Hiley:** Then the order is forced by dependence, not by taste. The hit
law is the support's own statement; the display pass is how the statement
is shown; the horizon is what the statement admits it does not know; the
motor sheet is what the statement *does* over time. Each one is a
projection of the same support, and each can be measured alone. That is
the holistic answer to "are we on the right path": we are, if we stop
treating the two faces as rivals and make them one law with two
resolutions. We are not, if we keep polishing either face in isolation.

## What the baseline measured (after the dialogue, before committing to it)

One pose set, identity blit off, same frames, both paths:

| pose | projector | mesh + warp |
| --- | --- | --- |
| observed 0008 | 3.02 (NCC 0.996) | 19.27 (0.924) |
| midpoint 8–9 | 3.02 (0.996) | 43.86 (0.596) |
| +21 cm shift | 62.55 (0.245) | 76.85 (0.174) |
| +50 cm shift | 72.64 (0.151) | 73.07 (0.140) |

Two corrections to the dialogue above, both from measurement:

1. **The projector is not "18.7"; it is 3.0 at a midpoint.** It writes the
   photo straight into the readback buffer — it bypasses the display pass,
   the atmosphere, GI, bloom and the residual field entirely. Ablating
   every one of those on the mesh path changed nothing (MAE 43.90 in all
   six ablations), which means the gap is not shading.
2. **The gap is the mesh's quantization.** The contact surface is built on
   a 0.119 m voxel (0.0285 world units ≈ 12 cm) with ±3-voxel truncation.
   Appearance sampled at a 12 cm surface is a 12 cm-displaced photo. The
   projector samples the per-pixel depth fields instead — no voxel, no
   truncation. No display or shading fix can recover that; the *dense face*
   is the only face that carries appearance at this fidelity.

The shifted-pose rows are not fidelity numbers (no source frame exists at
a shifted pose); they are included only to show that the ordering holds.

**Revised conclusion.** The dialogue's "prefer the triangle, then the depth
crossing" is wrong for appearance. The two faces answer different
questions, and each should answer its own:

- **Appearance** = the projector law on the per-pixel depth fields
  (dense face). It is already the best appearance we have (3.0).
- **Geometry** = the fused surface (near face): collision, coherence,
  shadow support, free movement.
- **Provenance** = which face spoke, per pixel.

That is not Cartesian atomism: it is one support answering two questions —
what light arrives (dense face) and where a body can stand (near face).
Forcing one face to answer both is what produced a 12 cm-quantized photo.

## Critique — where both voices missed

- **The capture (again).** No law fixes one 16-view arc. The miss law will
  fill holes with one view's word; it cannot invent the other side of a
  pillar. The demo must say "one 3D capture" and the next capability step
  is a second one, which needs the user.
- **Carmack's blind spot.** "Within noise of the projector" is a low bar:
  the projector is itself 18.7 at a held-out view. Matching a weak law is
  not the goal; the goal is a world that survives free movement. The gate
  should be *no regression plus coherence plus collision*, and a separate
  push on the display/coverage numbers.
- **Hiley's blind spot.** "One law with two resolutions" is elegant and
  could still be wrong: the mesh may simply be too coarse to be the near
  face at 4 cm triangles. The A/B decides that; the philosophy must not
  pre-empt it.

## What changes — order of work

1. **Like-for-like A/B — DONE (this sitting).** Numbers above; the
   projector bypasses the shading pipeline and the gap is voxel
   quantization, not shading.
2. **Appearance from the dense face (1–2 days).** The mesh carrier's
   record/window appearance runs the projector law — per-pixel
   depth-field projection with the miss search — and the fused surface
   supplies only what the depth fields cannot: hit distance where no
   view speaks, and the collision/shadow support. Gate: mesh-carrier
   appearance within ~10% of the projector at observed and midpoint
   poses, with collision and coherence unchanged.
3. **Display identity for observed radiance (done, small effect).**
   `set_display_identity` + `fxaa.wgsl` identity path: 46.7 → 43.9.
   Kept because it is correct in principle (observed radiance is
   display-referred), but recorded as *not* the limiter.
4. **Unknown horizon (hours).** Background becomes Unknown where no face
   spoke; provenance sheet re-run. Gate: no sky through holes; the
   labelled fraction is small on the observed path and honest off it.
5. **Motor sheet v0 (1–2 days).** Per bundle: static support, periodic
   modes, one-shot changes, response candidates — each with evidence,
   confidence and provenance. Gate: the Diablo counterfactual rollout beats
   a no-change control; the sheet states the loser if it does not.
6. **Demo script + README truth-up (hours)**, then the MP4 chapters.
7. **Second 3D capture (blocked on user).**

**Recorded losers (do not retry):** per-vertex baked colour as the novel-
pose appearance (blocky: midpoint 46.7 vs the projector's regime);
the legacy surfel/panel reprojector as the headless mesh path (it masked
four defects at once); the synthetic HUD (118 MAE bottom band); re-lighting
observed radiance (61 MAE); the density march as the window carrier
(melt + 96× pops); manifold clamp (user-rejected); iso7/smooth3; vertex
clustering; stride-3 resampling.

## The falsifier

**On one shared pose set, appearance sampled from the dense face (depth
fields) at the mesh's hit distances lands within 10% of the projector at
midpoint, while the mesh keeps collision and coherence and costs under
2 ms.** If it does not close the gap, the depth-field projection is not the
dense face we think it is and the appearance law needs its own review; if
it does, the engine has one support with two lawful resolutions — dense
for light, near for bodies — and the motor sheet is the next projection
of it.

## Executive overview

**The problem.** The engine has two half-worlds — coherent geometry that
renders worse than a photograph, and photographic appearance that cannot
be walked through. The holistic diagnosis is not "which is better" but
"they are two resolutions of one support, and the miss between them is
unhandled."

**What the conversation changed.** The next work is not more surface
polish. It is one hit law with two resolutions (vouched triangle first,
depth crossing second, labelled), observed radiance passing the display
transform untouched, holes answering Unknown instead of sky, and only then
the artifact that makes it a world rather than a renderer: the motor
sheet. The projector's existing miss law is the design to copy, not a
rival to delete.

**What was learned.** Every recent failure had the same shape: a face of
the support answered a question that belonged to the whole — the
reprojector answered for the mesh, the field answered for observed
radiance, sky answered for the horizon. Unifying the hit law is the
general fix; patching each face is the Cartesian trap.

**Order of work.** (1) like-for-like A/B → (2) miss law → (3) display
identity → (4) Unknown horizon → (5) motor sheet v0 → (6) demo → (7)
second capture (blocked on user).
