# One field, one propagator: the end of profiles (2026-12-09)

**Decision on the table.** Should the engine carry separate "profiles" (a field
profile, a plane profile, a layer profile) or one field law whose solutions
include all of them? The standing answer of this project is the motto: *one
undivided pre-space, one generative pair, many lawful projections.* A profile is
a table of cases; a field law is a law. The book says why.

## What the source says

Bohm and Hiley, *The Undivided Universe*, §15.3: the hologram does not hold the
object in point-to-point correspondence; **each region enfolds the whole**, and
the image is an *unfoldment*. Their law is not a differential equation over a
Cartesian container but the **propagator** itself:

> "the Green's function is more basic than the differential equation (which
> latter will only be an approximation)."

And §15.10: the order of **pre-space** is prior to the explicate geometry; space
is not a container in which process happens. The engine's existing field-first
ontology says the same in engineering terms: the ground is primary, entities are
persistent configurations of it, and appearance is an inseparable projection.

The consequence for our design is exact. An observed view is **not** an "author"
that writes a profile. It is a **constraint** on one field, enfolded along its
rays. The world is the field that satisfies all constraints under the least
curvature the observations leave free. Rendering is the unfoldment of that field
into a novel view. One operator, two directions.

## The formulation

Let `F(x)` be the one field on one support: occupancy `ρ`, orientation `n`,
radiance `a`, provenance `p` — no per-source schema. Let each observation `v`
give a projective kernel `K_v` (its camera and rays) and an image `I_v`.

**Enfoldment** (one observation): `F ← F + K_vᵀ W_v (I_v − K_v F)` — the
propagator update, a measurement along that view's rays.

**The world** is the minimiser of one energy:

```
E[F] = Σ_v ‖K_v F − I_v‖²_W  +  λ ∫ |∇²ρ|²  +  μ ∫ |∂_t F|²
```

The first term is the footage; the second is minimal curvature (the field bends
only where an observation makes it); the third is temporal coherence (one clock).

**Unfoldment** (a novel view): render `K_t F`.

### Everything we called a profile is a rank of the constraint

| Source | Observation rank | What the minimiser is |
|---|---|---|
| film-run, moving camera | many `K_v` with distinct origins | a volume: depth is identifiable by intersection |
| 3D game, moving camera | same | the same volume, no genre branch |
| isometric / fixed 2.5D | **one** `K_v` | the **plane**: minimal curvature under one projective constraint |
| planar scroller | one `K_v` per frame, translating | the plane, recovered by the scroll kernel |

A plane is not a profile. It is **the regularised solution of a rank-1
observation set.** Nor is there a "sprite" representation. A monster, a torch, a
projectile — these are **localised, persistent, self-maintaining excitations of
the same field** (the de Broglie double solution: matter as a soliton, a verb
rather than a noun). The field is one; "ground" and "entity" are explicate names
for a static solution and a time-dependent mode of that one solution. The
threshold is scale-invariant and lives in the field's own variance, not in a
type tag.

This is the deeper uniformity: the difference between a 2D and a 3D world is not
a branch in the engine. It is the **rank of the observation operator** — a
property of the data, read by the same solver.

## What this deletes

- `plane/mosaic`, `scene/plane`, `rheo-plane`, `plane_window`, and the plane
  branch in `play.rs` — a parallel renderer for what is a one-sheet field.
- The "author"/"profile" split. The only source descriptor is the observation
  set and its provenance.
- Any temptation to build a monocular prior as a separate instrument. A view is
  a constraint; a prior is only the regulariser's choice, and it is the *same*
  regulariser that gives the plane.

## What this adds

1. **One solver pass**: relaxation of `E[F]` over the support, taking the
   observation set. The existing splat/fusion is a crude first iteration of it;
   the plane case is the same pass with one view and the curvature term doing
   the work.
2. **One residual channel**: `|∂_t F|` classifies excitations (moving entities)
   against animated world texture (torches: variance without displacement).
   Identity is temporal persistence, not a type tag.
3. **One provenance field**: each cell remembers which observations constrained
   it; unconstrained cells are hypothesised, and the renderer says so.

## The demo this enables (the tech demo, not a table)

One binary, one solver, one window. Point it at film-run: it produces a volume
and free-roams it. Point it at Diablo: the *same* solver produces a plane and its
residual sprites, and the same window free-roams it. No plane player, no layer
profile, no per-source branch. The capability shown is the engine's real claim:
**worlds are fields inferred under observations**, and every game is a different
rank of observation, not a different renderer.

## The falsifier

One relaxation, with no source-type branch, must deliver both:

1. the Diablo plane through the field path, matching the existing mosaic pan at
   **NCC ≥ 0.99**;
2. the film-run field with its gates unchanged (**1 cm 15.8, 2 cm 26.9**), and
   the same solver marking the moving monsters on Diablo as excitations of the
   one field (not as a composited layer).

If one solver cannot do both, the unification is wrong and the profiles must
stay. If it can, the profiles were the Cartesian residue.

## Costs and risks

- **A real solver** is a build: a relaxation over the support with the data
  term, not a splat. The first version can reuse the existing density and
  appearance sections as its discretisation; the risk is over-smoothing, held in
  check by the data weight and by the rank of observations.
- **The rank-1 plane is a prior, not a measurement.** The minimiser is the
  smoothest surface consistent with one view; it is honest only if the
  provenance says "one observation". That is exactly what `p` is for.
- **Temporal residuals** need a clock and a threshold that is scale-invariant
  (relative to the field's own variance), or they become a magic number.

## Executive overview

The book's lesson is that order is primary and geometry is an unfoldment of it.
Our profiles put geometry first (plane, layer, volume) and then wrote three
renderers around it. The uniform architecture is the reverse: one field, one
propagator, one energy; observations are constraints of different rank; planes,
volumes and sprite excitations are all its solutions. That is fewer moving parts,
not more — it deletes a renderer and two profile concepts — and it is the only
formulation in which "2D and 3D share maximum code" is a theorem rather than a
hope. The first test is cheap: make the Diablo plane fall out of the film-run
field path, at NCC 0.99, with no branch.
