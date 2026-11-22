# 2026-11-21 — Why the pavilion looks like a guess, and the theory that fixes it

## Context

The pavilion v2 is a **hand-fit**: post radius, half-wall height, bay pitch,
bench positions, hedge line, and camera were chosen by eye from one frame. It
has no likelihood, no depth, no held-out view, and no uncertainty. It looks
like a guess because it is one.

A single frame underdetermines 3D. That is the same reason the 2D sprite
pipeline failed: extracting pixels from a moving camera confuses sprite,
parallax, and camera motion. The missing evidence is **motion and
multi-view geometry**, not a better sprite segmenter.

The footage gives it. `sources/film-run.mp4` is 741 frames; the SfM ledger registered
**32/32** frames in both the 2–10 s and 10–18 s windows. The geometry is
recoverable. The generator did not use it.

## The decision

Replace the hand-fit family with **Evidence-Constrained Relational Synthesis
(ECRS)**:

> The generator is an **inverse projection**, not a sampler. It infers a
> relation graph from multi-view evidence, binds a small parametric family to
> that graph, and fits it with the renderer as the forward model. A held-out
> view decides.

Do not hand-author another pavilion. Fit the one the footage supports.

## The theory

### 1. Evidence layer — what is actually known

- SfM camera poses and sparse/dense points from the 2–10 s window.
- Planes and lines by RANSAC in **PGA**: ground, walls, roof, posts.
- Oriented regions and relief classes from the existing `propose_regions`.
- Observed albedo/chroma and material evidence; motion tracks.
- Every item carries confidence and provenance (`Observed`, `Inferred`,
  `Hypothesized`).

### 2. Relational prior — what a pavilion is

Not a list of named objects. A small algebra of relations:

- **support**: walls, posts, benches rest on the ground; the roof spans posts;
- **repetition**: posts repeat at a bay pitch; lap siding repeats at a board
  pitch; benches repeat along the wall;
- **aperture**: the bay is open above the half-wall; the far end is an opening;
- **symmetry**: left/right post pairs, roof centrelines;
- **scale**: camera height and vanishing geometry fix metres where they can;
  elsewhere the parameter stays uncertain.

The family is a **lawful pattern**, not a model kit.

### 3. Parametric family — only measured knobs

For the pavilion: bay pitch, post radius, half-wall height, roof height, span,
bench pitch. Each is either measured from the evidence (SfM points, repetition,
vanishing) or explicitly uncertain. No `0.27` chosen by eye.

### 4. Forward model — the one renderer

The dzog renderer is the forward projection. A candidate scene is rendered
through the SfM camera; the residual is measured in relations, not just pixels:

- reprojection of SfM points and planes,
- mask/edge alignment of the posts, half-walls, roof and opening,
- depth/normal consistency against the SfM points,
- observed albedo/material agreement,
- **held-out view** reprojection.

### 5. Inference — analysis by synthesis

Optimize the small parameter set against the 2–10 s evidence, then test on
10–18 s. Use the existing coarse-to-fine fit machinery; keep a robust loss and
a parameter posterior/uncertainty. If multiple families fit equally well,
report `Unknown` and simplify; do not invent a corridor.

### 6. Provenance — the honest boundary

Observed SfM geometry and planes stay `Observed`. Surfaces reconstructed
between them are `Inferred`. Hidden backsides are `Hypothesized`. The renderer
never upgrades a label. A hand-set constant is not evidence.

## Hiley, precisely

- **Relations before geometry.** The scene graph is a groupoid of supports,
  contacts, apertures, and repetitions. Planes and posts are its explicate
  projections, not atoms in a container.
- **Depth is enfolded in motion.** A single frame is one explicate slice. The
  multi-view parallax is the implicate depth; the fit unfolds it. A per-pixel
  depth guess from one image is the Cartesian trap.
- **The observer is an idempotent.** The SfM camera is a stable projection; the
  held-out view is a conjugate observer. If the scene is real, it projects
  lawfully for both.
- **PGA is the natural algebra**: planes, lines, vanishing points, and rigid
  motors live in one frame; repetition and symmetry are projective relations,
  not magic numbers.

## Why this is robust

- **Identifiability**: no parameter without evidence; uncertainty is reported.
- **Held-out validation**: fit 2–10 s, test 10–18 s. A scene that only matches
  the frame it was authored from is a guess.
- **Relations, not object names**: the same evidence graph serves a pavilion,
  a corridor, a room, or a bridge; only the family relations change.
- **2D games**: the same theory with the game's projection as evidence; infer
  support/repetition/aperture/motion, not sprites. No pixel extraction.

## Interactive fitting — a generator-internal loop, not a GUI

“Interactive” means the **generator tunes itself** against the evidence. No
window, no sliders, no manual dragging.

**Inner loop (preview scale).**

The generator owns a measured parameter vector and a proposer — coordinate
descent, CMA-ES, or a Bayesian search. Each iteration:

```text
propose a measured parameter edit
  -> render a preview through the one renderer
  -> compute the residual against the reference view
  -> accept / reject, update the posterior
  -> repeat
```

The human supplies the **family** and the **evidence constraints** (this is a
pavilion; these are posts; this is an opening). The loop runs headless, or as an
overlay in the existing viewer; it is not a control panel. Evidence bounds are
hard constraints on the proposer, not UI ranges.

**Outer loop (full fit).**

Full-quality multi-view analysis-by-synthesis on 2–10 s, then the held-out
10–18 s check. The inner loop only accelerates the search; it does not replace
the gate.

**Fast path.**

- Prepare the field once; a parameter edit rebuilds only the changed sections
  and uploads dirty pages.
- During search, render a proxy at 480×270 with a reduced GI/shadow budget; the
  accepted candidate gets the full preview.
- No re-SfM and no analyzer rerun inside the loop.

**Budgets.**

```text
candidate evaluation    <= 200 ms at 480×270
search rate             5–15 candidates/s
final still/orbit        offline, full quality
held-out gate            offline, full quality
```

**What this buys.** The generator explores the measured family in seconds, not
sessions. The residual is the feedback signal; the family and evidence are the
constraints. A human reviews the fitted result, not every knob.

**Not a neural free-form generator.** The family and relations remain explicit
and lawful; the loop fits measured parameters. It is analysis-by-synthesis with
a fast inner search, not a learned scene generator.

**Falsifier.** If one candidate evaluation exceeds 200 ms at preview
resolution, the inner loop is not interactive: reduce dimensionality, use the
proxy, or accept an offline fit.

## What changes

1. **Stop hand-fitting the pavilion.** The v2 still is a preview, not a gate.
2. **Evidence ingest**: use the film-run SfM poses/points (2–10 s) and plane
   extraction; if the bundle is not wired into dzog, re-run the existing SfM
   tool and export the pose/point record.
3. **Pavilion family fit**: bay pitch, post radius, wall/roof heights, span,
   camera; fit by analysis-by-synthesis.
4. **Held-out gate**: reproject the 10–18 s frames; measure point/plane
   reprojection, mask/edge agreement, and depth/normal consistency.
5. **Then** the GEN-V2 2D lift and `CORPUS-1`, using the same ECRS loop.

## The falsifier

- If the 2–10 s fit cannot reproject the 10–18 s views within a bounded error,
  the family/relations are wrong; reject the scene, do not hand-tune.
- If several families fit the evidence equally well, the depth is
  underdetermined; report `Unknown` and simplify.
- If any parameter must be hand-set without evidence, ECRS has failed for that
  part.

## Executive overview

The pavilion looks like a guess because it is a hand-authored single-frame
preview. The fix is not a better guess; it is to treat the generator as an
inverse projection: infer relations from the footage's multi-view geometry,
bind a small family to them, fit with the one renderer, and validate on a
held-out view. That is the theory for robust, accurate procedural generation —
relations first, geometry as a measured projection, provenance honest.


---

## Post-mortem — 2026-11-22

The pilot is frozen as a baseline. It proved the plumbing — SfM, metric
rectification, the one renderer, a held-out window, a free-roam lift — but not
the inference. The post rows, wall band, roof band and facades were extracted
with hand-set colour/x/z bands; the family was stipulated; the fit was a scalar
class/RGB score; the wall family was changed after seeing the failure; the 2D
lift was a synthetic colour-region demo. The five corpus `Unknown`s are evidence
gaps, not solved families.

The next program is
[`2026-11-22-scientific-ecrs.md`](./2026-11-22-scientific-ecrs.md):

- benchmark and pre-registered gates first,
- automatic primitives with covariance, using PGA/CGA for incidence and motors,
- a probabilistic relation grammar with MDL/model selection,
- calibrated posterior predictive likelihood on held-out views,
- a symplectic/phase-space extension for dynamics and agency,
- `sources/film-run.mp4` as the real evidence; synthetic scenes as ground truth; the
  real 2D game frame deferred until permitted evidence exists.
