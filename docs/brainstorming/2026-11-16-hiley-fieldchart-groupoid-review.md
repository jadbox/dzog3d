# Hiley review: process, groupoids, and the FieldChart

**Date:** 2026-11-16. **Scope:** `rheo-dzog-render::room` FieldChart, the GI
cascade, and `../dzogplan.md` §12. **Status:** research note and design
change.

## What was read

Primary sources:

- Hiley, [*Process, Distinction, Groupoids and Clifford Algebras: an
  Alternative View of the Quantum Formalism*](https://arxiv.org/abs/1211.2107)
  (2012; Lecture Notes in Physics 813, 2011). This is the central paper:
  process → two groupoids → orthogonal and symplectic Clifford algebras;
  Brandt groupoid; idempotents; pre-space; shadow manifolds.
- Binz, de Gosson, Hiley, [*Clifford Algebras in Symplectic Geometry and
  Quantum Mechanics*](https://arxiv.org/abs/1112.2378) (2012). Symplectic
  Clifford algebra and phase space.
- Hiley & Callaghan, [*The Clifford Algebra Approach to Quantum Mechanics A:
  The Schrödinger and Pauli Particles*](https://arxiv.org/abs/1011.4031) and
  [*B: The Dirac Particle and its relation to the Bohm
  Approach*](https://arxiv.org/abs/1011.4033) (2010). Clifford density
  element, minimal left ideals, no external Hilbert space.
- Hiley, [*Bohmian Non-commutative Dynamics: History and New
  Developments*](https://arxiv.org/abs/1303.6057) (2013). Fields and particles
  as abstractions from process; the implicate order; active information.
- Hiley, [*Time and the Algebraic Theory of
  Moments*](https://arxiv.org/abs/1302.2323) (2013). Pre-space, durons,
  moments.
- Bohm, *Time, the Implicate Order and Pre-Space* (1986); Frescura & Hiley,
  *Algebras, Quantum Theory and Pre-Space* (1984). The algebraic pre-space
  background.
- Bohm & Hiley, *The Undivided Universe* (1993); Hiley & Pylkkänen, *Can mind
  affect matter via active information?* (2005). Active information and the
  quantum potential.

The Perplexity search was used to locate the primary papers; the claims below
are checked against the papers, not taken from the synthesis. The active
information summary used the Perplexity answer, but the equation and the
uniform-rescaling property are standard and primary-sourced.

## What Hiley actually claims

1. **Process is basic; objects are stable distinctions.** Hiley starts with
   `[P1 P2]`, an indivisible process with two distinguishable poles. A region
   that continually transforms into itself is `[P P]`, an idempotent:
   `[P P][P P] = [P P]`. A "point" is a dynamic idempotent, not a changeless
   atom. The sum of all such relations is the holomovement.
2. **The process algebra is a Brandt groupoid.** Composition is partial:
   `[sa →a ta][sb →b tb] = [sa →ab tb]` only if `ta = sb`. A groupoid is a
   small category in which every morphism is invertible; source and target maps
   define when composition is allowed. The product is associative.
3. **Two groupoids become two Clifford algebras.** The orthogonal groupoid,
   with added structure, becomes the orthogonal Clifford algebra of
   space-time/light-cone geometry. The symplectic groupoid becomes the
   symplectic Clifford algebra, a non-commutative geometry whose projections
   are "shadow manifolds" — phase-space explicate orders.
4. **Pre-space is not a container.** The algebra/relations are primary; the
   vector space and space-time are derived (`η: C → V`). Idempotents define
   equivalence classes of observers and explicate frames. The implicate order
   is the whole; the shadow manifolds are its explicate projections.
5. **The structure is classical until more structure is added.** Hiley says
   explicitly that the Clifford/groupoid structure is "purely classical and
   contains no feature of quantum mechanics even though we have a
   non-commutative algebra. To introduce quantum processes we must add more
   structure." This is the honesty boundary for our engine: a Clifford or
   groupoid structure is not automatically quantum.
6. **Active information is form organizing activity.** With
   `ψ = R e^{iS/ℏ}`, the quantum potential is
   `Q = -(ℏ²/2m) ∇²R / R`. `Q` is invariant under a uniform rescaling of `R`
   (`R → cR` leaves `∇²R/R` unchanged), but it depends on the local shape of
   `R` and on the boundary conditions that determine `ψ`. Bohm and Hiley call
   this "active information": a form with little energy organizes a larger
   energy; it is not a mechanical push proportional to intensity. The
   information is formative, not Shannon information. This is an
   interpretation of the equation, not an extra term.
7. **Fields and particles are abstractions from process.** Hiley's later
   review argues that the primitive notion is process/flux; particles and even
   fields are abstracted from it. The implicate order is not a field in a
   background spacetime; spacetime itself is an explicate order.

## What applies to the FieldChart and GI cascade

### 1. Chart overlaps are a groupoid, not a hard max

This is the strongest substantive connection. A `FieldChart` is a local
section (an object); an overlap between two charts is a transition
(a morphism). Composition is only defined when the target of one transition is
the source of the next. The current sampler chooses the highest-priority chart
containing a point and blends to the global field over an edge margin. That is
a **max**, not a composition: with three overlapping charts, the result can
depend on the order and the priority can create a seam.

The groupoid reading says the overlap should be a **normalized transition**,
not a winner-take-all. A smooth partition of unity:

```text
w_i(p) = smoothstep(0, margin, edge_i(p))     // 0 at the chart edge
coverage(p) = max_i w_i(p)
local(p) = Σ_i w_i(p) L_i(p) / Σ_i w_i(p)
L(p) = mix(L_global(p), local(p), coverage(p))
```

is associative and commutative on the overlap; the weights sum to one. The
priority remains a **selection relation** for the bounded atlas (which charts
are active, which are evicted), not the blend. This is the field-native
composition: the local sections compose; the global chart is the base.

The idempotent `[P P]` is the chart's self-overlap (the identity transition);
the support mask `m_i` is a projection (`m_i² = m_i`). The active set is a
projection of the whole, not an entity registry.

**Decision:** implement the partition-of-unity sampler; update §12.2; add
T3.12. The demo's charts are disjoint, so the visual result should not change;
the gate is a synthetic three-chart overlap where order-independence and
normalization are measured.

### 2. The two groupoids split the feature

The FieldChart representation is the **orthogonal/structural** side: bounds,
regions, source masks, medium, priority — the geometry and relations of the
local sections. The GI cascade is the **symplectic/evolution** side: the
transfer operator `G`, the Neumann series, the fixed point, the energy
threshold. This is exactly the plan's §3.7 reading (orthogonal Clifford for
structure, symplectic for evolution), applied to the renderer.

Caveat: our `G` is a commutative diffusion/radiosity gather, not a Moyal star
product or a symplectic Clifford algebra. The mapping is architectural, not a
literal use of the symplectic algebra. That is acceptable; it keeps the
feature honest and leaves the Clifford algebra where it belongs (geometry and
the local wave-matter field), not in a radiosity probe.

### 3. Active information gives the precise form/magnitude test

Hiley's `Q` is invariant under a uniform rescaling of `R`, but depends on the
local shape and boundary conditions. Our GI pass count is invariant under a
uniform rescaling of the direct field `L_0`: the threshold is relative, and
`gi_bounce_count` takes only albedo and threshold. The **form** of the medium
(albedo, gather, chart mask) determines the decay; the **magnitude** is
separate. `GI_DISPLAY_GAIN` is presentation, not a bounce count.

This is the precise engineering analogue: "shape organizes response." It is
not a claim that the renderer computes the quantum potential. The falsifier is
simple: scale `L_0` by a constant and verify the derived pass count and the
relative residual bound are unchanged; the output scales linearly (before the
display map). The current function already has the right signature; the test
should make the property explicit.

### 4. Pre-space supports the active set, not a fixed grid

The 16-slot atlas is a bounded **explicate** representation, not a fundamental
space. The active set is selected by priority; the global field is the coarse
whole; evicted regions fall back to the global field and should be labelled
`Stale`/`Inferred`. `Unknown` remains a valid result. This is the plan's
active-only law, read through the implicate/explicate distinction: the chart
bounds are an explicate order, not the field's ground.

This is a philosophical fit, not a new algorithm. It supports the existing
design and the `Stale` label requirement.

### 5. Idempotents and stable patterns

A bulb, a grate, a wall, or a room is not an engine type; it is a stable
pattern in the field. The FieldChart's source mask/medium describe a local
pattern's relations, not its object identity. The chart support mask is a
projection; the active set is a projection; the global field is the whole. The
sampler branches on bounds/relations, not on names. This is exactly the
project's process-before-objects commitment, and it is already the shape of the
code.

### 6. Honesty boundary

Hiley's own paper says the groupoid/Clifford structure is classical until more
structure is added. Our GI cascade is a classical radiosity/Neumann transfer,
not a quantum amplitude. The "quantum field-based engine" language is the
field-first ontology/inspiration, not a claim that the renderer simulates
quantum mechanics. The plan's §3.7 boundary stands. The active-information
analogy is "form organizes response," not "the quantum potential transports
energy."

## Engine decision

**Do not make the core engine more quantum-mechanical now.** Hiley's own
boundary (`1211.2107`) says the groupoid/Clifford structure is purely classical
until more structure is added. The plan's §3.7 says the same. Adding Clifford
per-cell state, spinors, or a symplectic Moyal solver to the GI probe would be a
category error and would risk the 2D gate and the 60 fps budget.

The Hiley-derived adjustments that *do* belong now are compositional and
measurable:

1. **Groupoid-consistent chart composition.** The partition-of-unity sampler is
   implemented in `room.wgsl`; priority selects the active set only. The CPU
   normalization/order-independence test is in `room.rs`, and the synthetic
   three-chart GPU overlap gate passes: reversed order changes 0 pixels above
   6 LSB (max 1 LSB); the chart-off control changes 13,294 pixels. T3.12 is
   complete.
2. **Relative GI threshold and form/magnitude separation.** `gi_bounce_count`
   takes only albedo and relative threshold; the pass count is invariant under
   a uniform rescaling of the direct field. `GI_DISPLAY_GAIN` is presentation.
   The 13-pass/residual-0.0013 evidence is in the demo ledger. Add the explicit
   scale-invariance unit test if it is not already covered by the signature.
3. **Idempotent active set.** The support mask and active-set selection are
   projections; the global field is the coarse whole. The `Rgba8Uint` provenance
   target and the chart-index stale bit now label evicted regions; `scale32`
   evicts 16 of 32 charts and marks 6,188 stale pixels at 6.9 ms mean /
   8.7 ms p95. T3.9 is complete for the harness.
4. **Deferred research track.** The scalar `A(x)` composed from chart
   `gi_albedo` is now the §12.3 form field. The Clifford density element
   `ρ = ψ_L ε ψ_R` at the localized-mode level, and a per-cell form/albedo
   *tensor* for the GI gather beyond that scalar, are **T3.13 research**, not
   the next phase. They need a measured consumer, a held-out mode fixture, and
   the 2D gate.

The overlap gate (T3.12), the scale/stale gate (T3.9), and the renderer
provenance join are landed. The global cascade now reads a per-cell `A(x)`
composed from active chart `gi_albedo` (all-zero chart albedo changes 3,708
demo3d pixels); the local chart GI *correction* is now live as a
16³ chart solve with a global boundary and an edge-zero blend (`chart_gi` A/B
953 pixels). The edge law is pinned by a CPU seam fixture (zero correction at
the edge, monotonic continuity, full local weight at the margin), a
shader-source constant check, and a GPU coverage/correction lens (coverage max
255, step 52; normalized correction max 161, step 63, edge 0); `chart_overlap`
exercises torch, source-free grate, and source-free room-corner roles on the
same record. `palette2d` lands the 2D `d_z = 0` palette path: 4 levels,
11,600 changed/bits, weights sum 1.000000. The zero-extent
axis is a valid `d_z = 0`
section at the record/sampler level; the real 2D palette path and the Breakout
TUI regression are T3.17. Nothing in this review justifies replacing the
classical field with a quantum-amplitude solver.

## What changes

| Change | Where | Gate |
|---|---|---|
| Chart overlaps compose by a smooth partition of unity; priority only selects the active set | implemented in `room.wgsl` `field_scatter`; `../dzogplan.md` §12.2 | CPU normalization/order test and `chart_overlap` GPU gate pass (reversed order 0 px above 6 LSB; chart-off 13,294 px) |
| Add T3.12 for groupoid chart composition and the overlap test; T3.13 for the deferred Clifford density element | `../../tasks.md` | 2D `d_z=0` section and a synthetic overlap |
| Add the form/magnitude scale-invariance test for the GI cascade | `room.rs` tests / ledger | Uniform `L_0` scale leaves pass count/residual bound unchanged; output scales linearly |
| State the two-groupoid split and the honesty boundary in §12.8 | `../dzogplan.md` | No claim of quantum simulation; no Clifford runtime in the GI probe |
| Keep the FieldChart source mask/priority/medium as relations, not object types | already in `room.rs` | No chart-type branch; no per-game chart name |

## Falsifier

A synthetic scene with three overlapping charts must produce the same local
field regardless of chart order and priority (priority only chooses the active
set), with the weights summing to one and no seam. If the partition-of-unity
sampler fails this, the groupoid reading is only decorative; revert to the
documented hard-priority limit and record the loser.

## Executive overview

Hiley's work applies more than the "process/whole/relations" slogan. The
substantive connections are:

1. **Partial composition / groupoid** → chart overlaps must be a normalized
   transition, not a hard max. This is a real code change with a falsifier.
2. **Idempotents/projections** → stable patterns, support masks, active-set
   selection; already the shape of the FieldChart, now named correctly.
3. **Form vs magnitude / active information** → the GI pass count is
   scale-invariant; the medium/albedo/gather are the form; the display gain is
   separate. This is a precise analogy, not quantum simulation.
4. **Two groupoids** → orthogonal structure (charts) + symplectic evolution
   (GI transfer); an architectural split, not a literal Moyal algebra.
5. **Pre-space/implicate order** → the active chart set is an explicate
   representation of a whole; the global field is the coarse base; `Stale` and
   `Unknown` are honest labels.

The partition-of-unity chart composition is now the sampler's law; the next
measured step is the synthetic three-chart overlap and the 2D `d_z=0` section.
The next research step is not more quantum vocabulary; it is a held-out
mode-level fixture for the Clifford density element, deferred to T3.13.
