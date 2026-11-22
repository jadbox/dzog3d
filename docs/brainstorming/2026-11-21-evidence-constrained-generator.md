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

The footage gives it. `film-run.mp4` is 741 frames; the SfM ledger registered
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

## Interactive fitting — yes, with two loops

The renderer is the forward model; the bottleneck is scene re-observation, not
the pixels. A live loop is feasible if it is **preview-scale** and **evidence
bounded**.

**Two loops.**

1. **Live tune loop (human + machine).** The reference frame/video sits beside
   the generated preview with a residual overlay. Sliders/keys change only the
   measured family parameters: bay pitch, post radius, half-wall height, roof
   height, span, bench pitch, camera. Each slider shows its evidence range and
   confidence; parameters without evidence are greyed `Unknown`.
2. **Fit loop (automatic).** Coarse-to-fine analysis-by-synthesis on the 2–10 s
   window with the robust multi-view loss; "fit camera", "fit family", "fit
   all" buttons. Final still and held-out 10–18 s render at full quality.

**Fast path.**

- Prepare the field once; parameter edits rebuild only the changed sections and
  upload dirty pages. No SfM, no full `observe_scene`, no full shader compile.
- During a drag, render a **proxy** (480×270, reduced GI/shadow budget); on
  release, render the full preview. The proxy is a presentation choice, not a
  second scene.
- Cache the evidence graph and camera; the live loop never re-runs the
  analyzer.

**Performance targets.**

```text
preview 480×270      ≥ 15 fps
preview 960×540      ≥ 5 fps
parameter edit       ≤ 200 ms (preview proxy)
final still/orbit    offline, full quality
```

**Video.**

Scrub the 2–10 s window; the evidence graph is computed on a few keyframes;
the family is fitted to those keyframes; the 10–18 s window is held out and
rendered only for the gate. A moving camera supplies parallax; a single frame
does not.

**Why this is not a neural free-form generator.**

The family and relations are explicit and lawful. The human supplies the
**relational prior** (this is a pavilion, these are posts, this is an opening);
the machine fits the **measured knobs** to the evidence. The interaction makes
analysis-by-synthesis usable; it does not replace the evidence.

**Falsifier.** If a parameter edit needs full re-observation (>200 ms at
preview resolution), the live loop is not interactive: reduce the update scope,
use the proxy, or accept an offline fit.

**Architecture sketch.**

```text
TuneState { evidence_graph, family, params, prepared_field }
  on_parameter_edit -> rebuild dirty sections -> render proxy -> overlay residual
  fit_camera        -> optimize pose against SfM points/planes
  fit_family        -> optimize measured knobs against multi-view loss
  release           -> full-quality render + held-out check
```

The tuner is a winit window like `demo3d`, but its forward model is the
generator family, not a fixed level. It is the fastest way to tune a generator
to an image or a short video without hand-authoring constants.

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
