# Procedural motors and the interactive solve

*2026-12-09. Design note following the sage assessment
(`2026-12-09-intelligence-and-the-order-of-orders.md`). The question: how does
`dzog-gen` become an interactive solver that turns a gameplay video into a
playable world — and what is the "procedural motor" that generates infinite
variations from one sample?*

## 1. The one sentence

A world is not a mesh; it is a **motor** — a lawful generator of forms — and
the video is **one point of its orbit**. The generator's job is to infer the
motor from the point, not to copy the point.

This is the book's law at the level of worlds: the whole is enfolded in each
part; the sample is an explicate shadow of an enfolded order; the order is
what varies lawfully, the sample is what happened to unfold.

## 2. What a procedural motor is, precisely

Three layers, smallest to largest:

1. **The canonical frame** (PGA motor). Each region has a pose and a scale:
   floor plane, wall directions, room axes. A motor `M ∈ Cl(3,0,1)` × scale
   maps the region's canonical frame into the world. Cameras are motors too;
   a ray is a line; a surface patch is a plane; an observation is the meet of
   a ray and a plane. This is not decoration: it makes "match COLMAP/depth" a
   geometric residual in one algebra instead of a pile of ad-hoc projections.
2. **The relation signature** (the invariant). The sample gives a set of
   distinctions: which regions touch, which apertures join them, which
   supports are up-facing, which materials repeat, what proportions hold.
   These relations, not the coordinates, are what a variation must preserve.
   "Form, not magnitude" at the level of worlds.
3. **The variation law** (the orbit). The set of transformations that
   preserve the signature: rigid motor (pose), uniform scale (magnitude),
   and discrete grammar moves (portal count, branch multiplicity, material
   class, prop phase). The generator already draws `region_count` and scale;
   generalize that into a per-family `VariationLaw`.

Infinite variations = sampling this orbit. The sample is one point. The
signature is the invariant. The motor is the seed.

**Honesty boundary.** One shadow does not determine the lantern. The
variation law is a prior, labelled `Inferred`; the sample constrains it, it
does not prove it. The book's own warning applies: symmetries are priors, not
evidence.

## 3. The two motions and the heartbeat

- **Unfoldment:** field → render. The renderer is the observer idempotent.
- **Enfoldment:** observations → field update. The solver is the inverse.

The heartbeat is the loop between them. Today the generator scores against a
splat proxy and the renderer gates later; the ledger records the divergence
repeatedly (9.27, 9.34, 9.36). The upgrade is to close the loop: score at the
fit cameras **through the actual renderer** at the fast tier, in-process. The
proxy was a stand-in for the eye; the eye is available.

## 4. The incremental potential (the NeDO pattern)

The linked cloth solver's real lesson is not cloth. It is the shape of the
algorithm:

- keep a **valid state at all times**;
- take **small steps** that lower one incremental potential;
- **accept or reject** each step by the potential;
- the user can interrupt at any moment and still hold a world.

For worlds, the state is `(program θ, field F)` and the potential is:

```
E(θ,F) = Σ_fit ‖render(F; camera) − video‖        (the eye)
       + Σ_relations violation(θ, observed)        (the signature)
       + playability(support, clearance, aperture) (the body)
       + prior(θ)                                  (the fold)
```

Moves are of three kinds, cheapest first:

- **field moves** (continuous, cheap): relax surfels/density along the
  residual;
- **motor moves** (continuous, structural): apply a small motor or scale to
  one region;
- **grammar moves** (discrete, rare): add/remove a portal, change a material
  class, branch a corridor.

## 5. The right fold of complexity: two clocks

Structure anneals slowly; appearance refines quickly.

- **Slow clock:** program/grammar and motor moves, evaluated every N
  iterations, accepted only on a clear potential drop (a discrete move is a
  hypothesis, not a gradient step).
- **Fast clock:** field relaxation at every iteration.

This is the fold: complexity lives in the **small generative program** and
its relation signature, not in the voxel count. The field is a projection of
the program; solving the program is cheap, and the field follows.

## 6. The playable law: one support for look and touch

A world is playable when the surface the camera sees is the surface the body
stands on. Today the density grid is look-only and the bot walks the scaffold
panels — and ledger 9.39 measured those panels in front of the density
surface. Fix: collision and navigation read the **same occupancy** the march
reads (or the TSDF iso-surface of the same evolved field). The scaffold
becomes the classical-limit fallback, labelled.

Then the bot is not a consumer bolted on after the solve; it is the **second
observer**. Its traversal is a coverage objective: refine the world where
play can go. This is active information in the literal sense — the player's
path organises where the solver spends its effort.

## 7. Interactive solving

"Interactive" has two meanings, both wanted:

1. **Interruptible.** Anytime-valid iterates: pause at any step and the world
   renders and walks. Coarse structure first (regions, supports, apertures),
   appearance later, in the same seed.
2. **Steerable.** The user's constraints are extra potentials: pin a
   support, open a doorway, forbid a branch, drag a wall. The solver re-solves
   the neighbourhood, not the world. This is the cloth-pin interaction of the
   NeDO demo, at world scale.

## 8. What changes in `dzog-gen`, concretely

Existing seams: `dzog_gen.rs` (SfM → evidence → upright/gauge → primitives →
seed), `dzog_solve.rs` (energy-as-loss, line search, PGA motors, anytime
atomic emit), `rheo-relations` (planes, regions, apertures, support control),
`nav.rs` (NavField), `play.rs` (density march, bot).

Ordered stages, each with a gate:

| Stage | Change | Gate | Falsifier |
|---|---|---|---|
| A | **Recipe provenance.** Pin the champion as a rebuildable artifact (fuse, anchor, density, builder env, digest). | One command rebuilds byte-identically. | Any drift from the packed champion. |
| B | **One support for look and touch.** Occupancy → collision/nav; scaffold labelled fallback. | Bot walks film-run and Q2, passes the observed aperture, returns; visual and collision surfaces agree. | Bot only walks the scaffold. |
| C | **Close the loop.** `dzog-solve` scores fit cameras through the renderer at fast tier; step = motor/field move; anytime emit. | Energy decreases monotonically; every iterate renders and walks; determinism at fixed seed. | Renderer-in-loop potential does not track the holdout gate. |
| D | **Motor inference.** Fit the canonical frame + variation law per family from the relation signature; sample variations. | Variations pass support/relation/novelty gates; sample passes too. | Variations indistinguishable from the sample (too tight) or violate the signature (too loose). |
| E | **Interactive + play-driven refine.** User constraints as potentials; bot coverage as a sampling weight. | Steering one region does not disturb the rest beyond tolerance; play-driven refine improves held-out coverage. | Refinement buys nothing on held-out views. |

Stages A–C are the product path. D–E are the "infinite variations" and the
intelligence face. A world that A–C produce but D cannot vary is a copy, not
a motor; a variation that D produces but B cannot walk is invention.

## 9. The mystic's discipline

- Solve the seed, not the pixels. The pixels are the shadow.
- Every level must unfold back. A representation that cannot be unfolded has
  been stored, not understood.
- The mirror must say what it does not reflect: `Observed`, `Inferred`,
  `Predicted`, `Unknown`.
- Variation is lawful or it is invention. The relation signature is the
  boundary between the two.
- Work with the flow: the renderer is the eye, the bot is the body, the
  solver is the breath between them. One loop, not three systems.

## 10. Uncertainty

Stages A–B: high (seams exist; B's risk is occupancy noise). C: medium-high
(the solver exists; the risk is renderer-in-loop cost, mitigated by the fast
tier). D: medium (the relation signature is real; inferring a variation law
from one sample is underdetermined and must stay labelled). E: medium-low
until C–D are green.
