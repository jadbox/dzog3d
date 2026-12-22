# Brainstorming: the witness, not the depth model (2026-12-09)

> **Superseded in part (same day).** The "layer profile" proposed below is
> replaced by the formulation in
> [`2026-12-09-one-field-one-propagator.md`](./2026-12-09-one-field-one-propagator.md):
> there are no profiles or layers, only one field whose rank-1 solution is a
> plane and whose time-dependent modes are the entities. The witness analysis
> (parallax vs order) survives as the *rank* of the observation operator.

**Decision on the table.** Do we restrict the engine to real-life footage, or do
we invest in a stronger monocular depth model (a "better DepthPro2") so that any
3-D-ish or 2.5-D game can be assessed as a field?

**Context, with numbers.** DepthPro2 on the Diablo II desert clip (fixed
isometric camera) returns a **flat ~20 m plane**: median 20.08 m, MAD 0.219 m,
44.8 % of pixels within 1 % of the median, 74.8 % within 5 %, no entity relief.
On film-run (real, moving camera) the same model plus poses gives geometry that
co-registers across views at **84 % within 15 %** (median range error 3.5 %).
Per-view depth calibration reaches a 0.2 % pairwise residual and still does not
improve the 2 cm holdout (27.7 vs 26.9). Per-pixel MVS refinement updates 2–6 %
of pixels and gives 28.3. Full-resolution depth, 0.06 m voxels and a local
0.03 m field are all 28–30. The appearance's compositor variants (average 33.2,
vote 38.4, forward warp 38.7) all lose to single-witness selection (30.7). The
corpus triage: 3 of 47 sources ingest, 28 are stationary, 14 fragmented.

## Topics to discuss

1. Is monocular depth a *measurement* for a fixed camera, or only a prior?
2. What is the witness for a 2.5-D game: parallax, layering, or nothing?
3. Which is the better investment: a game-trained depth model, or a source-type
   witness registry plus the layer profile?
4. What would falsify either position cheaply?

## The conversation

**Carmack.** State the failure plainly: on a fixed camera, depth is
underdetermined. One ray per pixel, one observation; every distance along the
ray projects to the same pixel. DepthPro2 answered "a plane" because the source
*is* a plane seen orthographically. That is not a bug to train away; it is the
information content of the image. A game-trained model would learn to hallucinate
relief from genre cues — torch glow means a wall torch, a sprite with a shadow
means it stands on the ground — and every such inference is unfalsifiable: there
is no second view to check it against. Worse, our measurements say depth is not
the bottleneck even where it *is* measurable: calibration, MVS, full-res depth
and finer fields all land at or above the baseline. The 2 cm holdout floor is
about 27 because a 2 cm view change is genuinely a different image, not because
the range is wrong. So: do not spend weeks training a prior. Spend the time on
capture — 28 stationary sources become worlds if the camera moves — and on the
plane profile that already works.

*Claim.* A monocular model on a fixed 2.5-D source cannot be validated; any
"improvement" is unfalsifiable relief. *Cost of being wrong:* one week of
training plus an eval harness, and a permanent temptation to ship inference as
measurement.

**Hiley.** You are measuring the wrong whole. A 2.5-D game is not a scene with
missing distances; it is an **ordered set of layers**. Its relations are
occlusion order and parallax rate, not metres. Diablo's ground, props and
sprites are already *ranked* by draw order and motion: the ground never changes,
the sprites flicker, the UI sits outside the world. The field we should extract
is that order — the plane by temporal agreement, the actors by temporal dissent,
the lattice by the isometric affine. Depth is then one *inferred* face of a
whole that is already known by its relations. A monocular model is not useless
there; it is simply a prior, and it must be labelled as one. And note: the same
model on a *moving* game camera is checkable, because parallax is a witness. So
the question is not "games or reality"; it is "which witness does this source
carry?"

*Claim.* A 2.5-D source is fully characterised by a layer decomposition plus its
projection affine; a metric depth prior adds only labelled relief. *Cost of
being wrong:* a layer profile that overfits to isometric games and does not
generalise to parallax-scrolling platformers.

**Carmack.** Then name the falsifier for your layer claim. "Layers" is a story
until a pan either keeps occlusion order or does not.

**Hiley.** Fair. Take a fixed-camera game with a sprite in front of a wall.
Decompose. Move the virtual camera. If the sprite keeps occluding the wall and
the wall keeps its texture, the layer order is measured; if the sprite tears or
the wall slides through it, it is not. That is a *scene* test, not a depth test,
and it is cheap. And for the prior: render one isometric scene in a 3-D engine
where the true sprite depths are known, run the model, measure. If it cannot
recover known depths on synthetic ground truth, no amount of training will make
it a witness on real game footage.

**Carmack.** I will take that bet, and I will add the cost you are ignoring:
layers are still a *profile* per source type. We already have two profiles
(plane, field). A third must earn its keep with a gate, or we are collecting
branches — the exact Cartesian atomism the engine refuses.

**Hiley.** Agreed, and the unification is available: **the profile is chosen by
the witness, not by the genre.** Parallax witness → the field profile. Layer
witness → the layer profile. Planar-scroll witness → the plane profile. One law,
three witnesses, one registry. A game is not a special case of reality; it is a
source whose witness we must name. And the provenance rule keeps us honest:
observed, inferred, hypothesised — a monocular prior never upgrades.

## Critique

- **Carmack is right** that a fixed camera has no metric witness and that our
  own sweeps show depth is not the current limiter. He is **wrong** to conclude
  games are out of scope; he is also wrong that capture is the only road — a
  layer decomposition is a measurement, not a prior.
- **Hiley is right** that the unit of 2.5-D is order, and that a witness-first
  registry unifies the profiles. He risks **over-building** a layer profile
  before the first occlusion test proves it, and his "whole" language can hide
  the fact that a fixed camera still cannot give metres.
- **Both missed** the corpus reality: 28 stationary sources will not become
  fields no matter how good a prior is, but many of them *can* become layer or
  plane worlds. The registry is therefore not a refinement; it is what lets the
  corpus be used at all. Both also missed that a learned prior *can* be
  validated — on moving-camera games, where multi-view depth exists.

## What changes

1. **Add a witness kind to the record** (`parallax`, `layer`, `planar-scroll`)
   and choose the profile from it — not from "2-D vs 3-D".
2. **Do not train a monocular model now.** The measured priorities are capture
   and appearance synthesis. A prior is admissible only as `inferred`, and only
   after it passes the synthetic-depth test below.
3. **Build the layer profile for fixed 2.5-D sources**: temporal median/residual
   (already done: 10.2 % entity pixels on Diablo), the projection affine
   (2:1 iso), sprite masks from the residual, and an occlusion-ordered
   compositor. Gate: pan-occlusion preservation.
4. **Keep real footage as the metric benchmark** — it is the only place where
   depth, poses and appearance can be checked end to end.
5. **If a prior is ever wanted**, train and validate it on moving-camera games
   first (MVS as truth), then apply it to fixed 2.5-D as labelled inference.

## The falsifier

- **Layer claim:** on a fixed-camera 2.5-D clip, decompose layers, translate the
  virtual camera, and require the sprite/wall occlusion order to be preserved for
  ≥95 % of the sprite's pixels. Fail → the layer profile is not a measurement.
- **Prior claim:** render one isometric scene with known sprite/ground depths in
  a 3-D engine; a monocular model must recover them within 10 % relative to be
  considered a *useful prior*. Fail → do not train one.
- **Metric claim (already measured):** 2 cm holdout ≤20 MAE. Currently 26.9.

## Executive overview and insights

The question "real footage only, or a better DepthPro2?" is malformed. Depth is
not a property of the *source*; it is a property of the *witness* the source
provides. A moving camera — real or rendered — carries a parallax witness, and
the field profile applies unchanged. A fixed 2.5-D camera carries a **layer**
witness: order without metric distance, recoverable by temporal agreement and
the projection affine, and testable by occlusion under a pan. Spending weeks on
a monocular prior would buy unfalsifiable relief and no gate, while the corpus's
real blockage is capture and the missing layer profile. So: keep real footage as
the metric benchmark, add the layer profile and a witness registry, and admit a
learned prior only where a witness can check it — never as a measurement.

**Insight.** The engine's motto already contains the answer: *one undivided
pre-space, many lawful projections.* The projection is the witness. Name it, and
the pipeline follows; mistake it for the genre, and every game becomes a special
case.
