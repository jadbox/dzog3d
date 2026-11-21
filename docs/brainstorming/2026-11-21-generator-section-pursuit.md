# Generator: from a corridor seed to residual section pursuit

## Context

The generator is one crate with a 21-quantity `CorridorSeed` (15 fitted) and a
1004-line `corridor.rs` that authors a walkway. Two images pass through it:

- walkway (roofed): fitted **0.2388**, fixed-pose hf gray 13.6, red+cage 69.6,
  floor 36.3, ceiling 54.2;
- autumn path (open): fitted **0.3239**, width 3.10 m, 220 leaf panels.

The last four passes added, in order: observed chirality (`mirror`), an outdoor
family (`outdoor`), leaf panels, and width as a fit parameter. Each improved its
target. Each also added a flag and a branch:

```text
if seed.mirror { mirror_scene(...) }
if seed.outdoor { ... hedge, trunks, canopy, posts ... } else { ... window wall ... }
if !seed.outdoor { ceiling slab, ribs, purlins }
```

The red wall's side is observed correctly. The reflection is an isometry. But
the grammar is now two hand-authored scenes in one function, selected by a
boolean. That is the Cartesian atomism the project forbids, arriving through the
back door.

The measured ceiling is not a tuning problem. The fit turns global knobs; it
cannot add a section the grammar lacks. hf remains far below target on every
surface because the target has structure the seed cannot express, not because
the optimizer has not found the right numbers.

## Topics to discuss

1. Is the global seed still the right intermediate representation, or is the
   scene a list of sections with a much smaller shared operator set?
2. Should structure be proposed by image residual, or hand-authored per family?
3. What is the minimal de-branching that is worth doing now?
4. What falsifier stops residual pursuit from becoming texture hallucination?

## The conversation

**Carmack.** Start with the load-bearing number: the fit improves 10–15% and
then stops at 0.32 on the autumn image. The optimizer has 15 dimensions. The
image has hedges, a lamp, bicycles, a canopy, a brick wall. No setting of 15
global numbers draws a bicycle. We keep buying quality by hand-authoring another
branch, and each branch is a new thing to maintain. The seed is the wrong IR.
The scene is a list of sections; the seed should be the fit state of a shared
operator set, not the whole world.

**Hiley.** The list is not a bag of objects either. A section is an idempotent
support mask plus a boundary relation: a plane, an aperture, an extrusion, a
repeat. The corridor and the path are two explicate projections of the same
section algebra; `outdoor` is not a different world, it is an aperture fraction
and a material/geometry choice. A boolean is a slice through a continuous
relation. If the algebra is right, the flag disappears into a field quantity.

**Carmack.** Fine, but "make it algebraic" is not a schedule. Concretely: what
does a section pursuit cost? For each iteration, propose one section, re-render,
score. At 960×540 the demo fit already takes ~60 s for 15 params. A hundred
section proposals is a hundred renders. That is affordable offline, not in a
loop. And the score is MAE+sobel+chroma; it will happily accept a section that
paints the residual instead of explaining it. Bound the section count, add a
penalty, and hold out a band of the image.

**Hiley.** The residual is exactly the right signal, if it is read as a
difference of projections rather than as noise. The region where the projection
fails is where the current section set does not yet carry the whole. But a
section must be a *stable pattern*: coherent over an area, persistent under the
camera, and composable with its neighbours. A single high-error pixel is not a
section. Use the oriented structure tensor already in `rheo-algebra::oriented`:
coherence and pitch decide whether the residual is a surface, a seam, or noise.
That is the same evidence C2 already trusts.

**Carmack.** Then the proposal is a matching pursuit, and the atom is a section
with a measured orientation. Good. But the depth is inferred from one image.
Every proposed section needs provenance: observed region, inferred depth. Do not
let an inferred section become structure in the next fit. And do not let the
pursuit touch the walkway's canonical seed until it beats 0.2388 on a held-out
strip. The last three "improvements" that regressed were caught only by the
fixed-pose A/B; keep that discipline.

**Hiley.** Agreed. The composition law matters too: sections overlap, and the
overlap must be a smooth partition, not a hard max. That is the groupoid lesson
already recorded for charts. A hedge in front of a trunk is not a priority
contest; it is a partial composition with an occlusion relation. If the section
IR carries extents and a support mask, the renderer already resolves it; the
generator must not invent a second mechanism.

**Carmack.** So the order is: (1) extract the section IR and port the current
scene through it, pixel-identical; (2) add bounded residual pursuit behind a
gate; (3) only then chase hf with the new sections. Do not rewrite the renderer.
Do not add Clifford algebra to the radiosity probe. The win is structure
discovery, not new math.

## Critique

Both voices are right about the diagnosis and incomplete about the cost.

- Carmack is right that the global seed is the ceiling and that the score can be
  gamed. He underestimates the coupling: the fit, the walker, and the saved seed
  format all assume the seed is the world. The IR port touches all three.
- Hiley is right that `outdoor` is a continuous relation, not a genre, and that
  the residual is evidence. He underestimates depth ambiguity: a coherent region
  can be a surface at many depths. The IR must carry an explicit
  observed/inferred label or the pursuit will launder guesses into structure.
- Both miss the cheapest experiment. Before any pursuit, express `outdoor` and
  `mirror` as fields (aperture fraction, side sign) and prove the render is
  pixel-identical. That is a day, and it tells us whether the algebra is real or
  just renaming.
- The pursuit should be judged on a hold-out strip and a section budget, not on
  the same score it optimizes. Otherwise it is a texture-painting machine.

## What changes

1. **Section IR (one day).** `Section { support, extents, material, source }`
   with a compile step to the existing `RoomScene`. Port corridor and outdoor
   through it. Falsifier: walkway and autumn renders are bit-identical to the
   current seeds.
2. **De-branch (one day).** Replace `mirror: bool` with a side sign and
   `outdoor: bool` with aperture fractions (roof 0/1, side 0/1). Falsifier: same
   pixels, no `if seed.outdoor` in `build`.
3. **Bounded pursuit (one week).** Top residual region → oriented tensor →
   section proposal → refit light → accept only if total improves **and** the
   held-out band does not regress; cap at N sections. Falsifier: autumn **< 0.30**
   with no walkway hold-out regression; otherwise record the loser and stop.
4. **Perf stays separate.** The shadow A/B is a renderer question; do not couple
   it to the grammar.

## The falsifier

One run: on the autumn target, with the section IR and a budget of 24 proposed
sections, the fitted total must fall below **0.30** while the walkway's held-out
band and fixed-pose hf do not regress. If it does not, the pursuit is not the
next fold; return to measured detail on the existing sections.

## Executive overview

The generator's ceiling is structural, not photometric. The seed is a global
parameter vector, so every new image becomes another hand-authored branch; the
autumn work already produced `mirror` and `outdoor` flags. The elegant fix is to
make the scene a list of sections composed on the one support, and to let the
image residual propose sections with measured orientation and explicit
provenance. That is a matching pursuit over section relations: the corridor and
the path become projections of one algebra, not two scenes. The order is IR port
(pixel-identical), de-branch (pixel-identical), bounded pursuit (hold-out gate),
then detail/hf. Reject the pursuit if it cannot beat 0.30 without regressing the
walkway; record the number either way.
