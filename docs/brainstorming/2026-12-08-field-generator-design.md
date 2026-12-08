# Field generator design session — 2026-12-08

> Carmack/Hiley dialogue per `docs/brainstorming.md`. Advisory voices,
> measured gates decide. Context numbers are from tasks.md ledger
> 8.63–8.79 and this session's runs.

## Context (measured, this chain)

- Video→bundle works end-to-end twice over: `dzog-gen` (Rust, SfM
  in-process) and `scripts/reconstruct_video.sh`; both exit 0 on
  film-run.mp4 (96/96 cameras). Bundle renders in rheo-play.
- Dense field: DepthPro2 depth fused through COLMAP poses, 824k surfels
  @5cm. Holdout reprojection: **MAE 40.97 @ 65.0% coverage** vs sparse
  COLMAP 35.11 @ 11.5% (coverage-adjusted, fused wins).
- Evolution loop (whole-field updates vs fit-view depth+color):
  holdout MAE **42.56 → 38.50**, plateau by round 5 (NeDO-style
  energy descent works; rotating subsets and constant steps oscillate,
  full-view decaying steps converge).
- Bundle geometry is the weak projection: 6-plane and 48-plane bundles
  both render as floating shards at fit poses; the fused field itself
  reads closer to the scene than either bundle.

## Decision

**What is the next generator architecture step: (A) TSDF-mesh the evolved
field into bundle geometry, (B) segment the evolved field by coherence
boundaries and fit per-region planes, or (C) keep evolving the field
(more rounds / better energy) before any extraction?**

## The conversation

**Carmack:** "Stop polishing the field in numpy. It converged — 38.5 and
flat for five rounds; more iterations buy nothing. The product doesn't
consume surfels; it consumes panels in a bundle at 60fps. The measured
bottleneck is extraction: splat-rendered field reads as the pavilion,
bundle renders read as shards. Smallest shippable next step: extract
geometry the renderer already eats, from the *evolved* field, and measure
the bundle render against the same holdout poses. If TSDF meshing is a
week, do the two-day version first: segmentation on the evolved field
with tighter tolerances and more planes. Numbers or it didn't happen:
bundle-render MAE at fit poses must beat the 6-plane bundle by a wide
margin, at p95 ≤ 16.7ms."

**Hiley:** "You keep asking which parts to cut from the field. A plane, a
mesh, a panel — these are explicate projections; choose by what they
preserve, not by rendering convenience. The field is one support; its
regions are p-sets — integrals over extended regions, not fitted
fractions of triangles. Segmentation by coherence boundaries (where the
field's own normal/curvature breaks) keeps faith with that: regions are
discovered, not placed. A TSDF iso-surface is still a thresholded
assembly of parts, smoother atomism. And note what your own numbers say:
the field at 38.5 MAE *is* the world estimate; every extraction so far
has only degraded it. The honest generator evolves the field and lets
each consumer — renderer, collision, guidance — project it its own way.
Panels are one projection. Do not mistake the projection for the thing."

**Carmack:** "Beautiful. Meanwhile the user has a bundle that renders
shards. Projections are all anyone ever ships — the renderer itself is
one. The question isn't parts vs whole, it's which projection loses
least, measured. Your coherence segmentation is a hypothesis; price it:
one to two hours to run on the evolved field we already have. If it
doesn't beat RANSAC tiling on holdout bundle MAE, record the loser and
move to TSDF. What are you *not* doing so this can happen?"

**Hiley:** "Agreed on the measurement — but measure the right invariant.
Bundle MAE at fit poses rewards overfitting the fit views. Score at
held-out poses, as your own loop already does, and let the segmentation
that generalizes win. And one more thing both of us keep missing: the
capture itself. Ninety-six frames at 6fps from a walking phone is a
thin enfoldment; no extraction recovers what was never observed. Denser
capture (more frames, slower walk) may buy more than any algorithm here."

**Carmack:** "Conceded — capture density is unpriced in both our plans.
Add it to the falsifier: if segmentation-v2 on the evolved field doesn't
beat the current bundle on holdout poses, the next dollar goes to
capture, not extraction."

## Critique — what both voices missed

- **Capture work** (the method's usual blind spot): 96 frames @6fps is
  sparse; neither position priced denser capture or slower traversal,
  which may dominate every algorithmic choice downstream.
- **Process gates**: neither named the ending gate until forced — bundle
  render vs source at *held-out* poses, MAE + coverage + p95. Fit-pose
  renders reward memorization.
- **Appearance path**: texture projection seams on shards may dominate
  perceived realism more than geometry choice; per-panel exposure already
  iterates in seed_build, but page assignment quality on dense regions
  is unmeasured.

## What changes

1. **Segmentation v2 on the evolved field** (coherence boundaries →
   per-region plane fits, tighter tolerance, more regions) replaces
   RANSAC tiling as the primitive source when it wins on the holdout
   bundle gate; loser recorded either way.
2. **TSDF meshing deferred** until segmentation's measured ceiling is
   known; it is the fallback extraction, not the next step.
3. **Capture density becomes a named variable**: the generator contract
   states frames-per-meter expectations; filmrun at 6fps walking pace is
   the documented floor case.
4. Tasks: 10.9 updated with this decision order; texture-path quality
   joins as part of the same gate (bundle render MAE includes it).

## The falsifier

Segmentation v2 (coherence regions on the evolved field) → bundle →
render at **held-out** poses: MAE must beat the RANSAC-tiling bundle
(8.77) by ≥20% at comparable coverage, p95 ≤ 16.7 ms. If it doesn't,
extraction is not the bottleneck — capture density and field evolution
are, and work moves there. Recorded either way.

## Executive overview

The generator today: field converges (38.50 plateau), extraction loses
(planes → shards). The session's decision: stop evolving the field
(it has converged), stop meshing prematurely (unpriced week), and run
the cheap decisive experiment — coherence segmentation on the evolved
field, judged at held-out poses against the incumbent bundle. Carmack
was right that the field is done and extraction is the measured
bottleneck; Hiley was right that extraction must discover regions, not
place parts, and that capture bounds everything. Both missed the gate
and the capture variable until forced. Order of work: segmentation v2 →
holdout bundle gate → (TSDF extraction | capture densification)
whichever the gate indicts.
