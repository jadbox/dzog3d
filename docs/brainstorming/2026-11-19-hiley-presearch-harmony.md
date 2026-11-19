# Hiley review: pre-space, active information, and a lifelike field

**Date:** 2026-11-19. **Method:** [`../brainstorming.md`](../brainstorming.md)
and a Perplexity literature pass over Hiley's primary papers and secondary
summaries. **Status:** research note and design proposal; no code changed.

**Primary sources.** Hiley, [*Process, Distinction, Groupoids and Clifford
Algebras*](https://arxiv.org/abs/1211.2107); Hiley & Callaghan, [*The Clifford
Algebra Approach to Quantum Mechanics
A*](https://arxiv.org/abs/1011.4031) and
[*B*](https://arxiv.org/abs/1011.4033); Hiley, [*Bohmian Non-commutative
Dynamics*](https://arxiv.org/abs/1303.6057); Hiley, [*Time and the Algebraic
Theory of Moments*](https://arxiv.org/abs/1302.2323); Bohm & Hiley, *The
Undivided Universe* (1993); Bohm, *Wholeness and the Implicate Order* (1980).
The Perplexity synthesis was used to locate and cross-check the claims; the
claims below are the ones the papers support. **Honesty boundary:** Hiley says
the groupoid/Clifford structure is "purely classical" until more structure is
added. This is not a quantum simulation proposal.

## What Hiley actually claims

1. **Pre-space is relation, not a container.** Space-time is abstracted from a
   deeper order of relations. The algebra comes first; a particular geometry is
   a representation of it, not its ground.
2. **The process algebra is a Brandt groupoid.** Composition is partial:
   `[P1P2] · [P2P3]` exists only when the target of the first is the source of
   the second; the product is associative. Local sections and their overlaps
   are the obvious engine instance.
3. **Idempotents are stable patterns.** `[PP]² = [PP]`. A "point", observer, or
   stable mode is a dynamic invariant, an equivalence class, not a changeless
   atom. Idempotents define explicate frames; support masks, active sets, and
   provenance joins are projections in this sense.
4. **Two groupoids become two Clifford algebras.** The orthogonal side gives
   structure (geometry, light-cone); the symplectic side gives evolution
   (phase space, Hamiltonian flow). They are two projections of one process,
   not two worlds.
5. **The Clifford density element is a state inside the algebra.** Hiley and
   Callaghan write `ρ = ψ_L ε ψ_R`: a left-ideal element, a primitive
   idempotent, and its conjugate. Spinors live inside the algebra; no external
   Hilbert space is needed. This is a **v2 research track**, not a per-cell
   runtime.
6. **Active information is form, not magnitude.** With `ψ = R e^{iS/ħ}`,
   `Q = -(ħ²/2m) ∇²R/R`. `Q` is invariant under a uniform rescaling of `R`,
   but depends on the local shape of `R` and on boundary conditions. The
   information organizes a larger activity; it is not a force proportional to
   intensity. This is the precise engineering analogue we need.
7. **Space and time are explicate orders.** The implicate order is enfolded;
   the explicate world is its unfolding. A static frame is a slice, not the
   whole process. The holomovement is the whole activity, not travel through a
   pre-existing container.
8. **Fields and particles are abstractions from process.** A particle is a
   localized, persistent pattern; a field is a stabilized relation. Neither is
   a fundamental atom.

## Translation into engine laws

| Hiley | Engine law | What it forbids |
|---|---|---|
| Pre-space | one `FieldFrame`/`FieldSupport`/active set/provenance; relation tables before meshes | a second frame, a private registry, an object type |
| Groupoid | sections compose by partial overlap; charts/pages/portals are morphisms | winner-take-all priority, a hard room/sector branch |
| Idempotent | active set, support mask, chart weights, provenance join are projections | "the scene" as a mutable bag of objects |
| Orthogonal / symplectic | support/material/chart structure vs flow/GI/material evolution | one scalar equation for everything |
| Active information | normalized curvature/gradient of the relevant relation | a display gain presented as a feature |
| Implicate / explicate | one clock; a frame is an unfolded slice; history is enfolded | per-object clocks, frozen/dynamic worlds |
| Density element | one coherence scalar for a localized mode, if a consumer exists | per-cell Clifford/quantum state |
| Holomovement | one process; the whole constrains the part | completion without observed constraints |

The most important sentence for the renderer is **"form, not magnitude."**
A caustic, a crease, a plume, and a crack are all forms of a relation. The
engine should compute the form and let the material/field determine the
magnitude. `GI_DISPLAY_GAIN` is presentation; the albedo and gather are the
form. The same test applies to every new effect.

## Where the engine already follows

- One `FieldFrame`, one `FieldSupport`, one active set, one provenance, one
  clock. The folds in `tasks.md` made this real rather than a slogan.
- Charts compose by a normalized partition of unity; the chart overlap is the
  groupoid transition; priority only selects the active set.
- The GI pass count is relative and scale-invariant; the medium/albedo/gather
  are the form. Caustics are a reciprocal projection of the same source and
  boundary, not a second lighting system.
- The shell is a 3D surface section; its cut is a failed support relation, not
  a scripted hole. The wave/rigid projectile is a measured limit of one pattern.
- `Residency` is one eviction order over pages/charts/materials/textures/
  shadows. It is a projection of the active set, not five private worlds.
- The event groupoid (`Process` + `Transition`) exists in `rheo-dzog::event`,
  but it is not yet wired into the demo/renderer. That is the missing causal
  ledger.

## Five folds for magic and life

These are ordered by leverage, not novelty. Each is a relation projection, not
a new object type.

### 1. Idempotent projection audit (foundation, cheap)

Make every selector explicitly idempotent and test it:

- `ActiveSet::select(select(S)) = select(S)`.
- `chart_partition_weights` composes associatively and commutatively on an
  overlap; the weights sum to one.
- `FieldSupport::project_to` twice at the same resolution is unchanged.
- `SectionProvenance::join` is idempotent; `Residency::select` is idempotent.
- A page/chart/material/texture eviction is a projection: the same input order
  produces the same survivor set.

Gate: algebraic tests plus a synthetic three-section overlap; a priority
permutation does not change the composed field. This is the "one active set"
contract made algebraic rather than asserted.

### 2. One form operator (the magical look)

Add a single **normalized form** projection over existing sections. It is not
a pass or a channel; it is a function each consumer calls on the relation it
already has:

```text
form(relation) = normalize(curvature or gradient of the relation's scalar)
```

Projections:

- **Caustic**: `form` of the boundary curvature and the source angle; the
  focus is the form, the gain is presentation. A wavy pool already has it; a
  prism will add dispersion to the same boundary relation.
- **Cloth**: `form` of the strain tensor's principal directions; creases and
  anisotropic highlights follow the fold, not a normal map.
- **Fire/smoke**: `form` of the velocity vorticity and density gradient; the
  plume curls from the flow, not a billboard.
- **Water**: `form` of the height/flow curvature; the surface normal is a
  projection, not a scrolling texture.
- **Cracks/dents**: `form` of the damage/cohesion gradient; the crack follows
  stress and stops at a material boundary.
- **Dust/wetness**: `form` of support concavity and the medium's history; dust
  settles in the hollows, water darkens where it pooled.

Gate: amplitude scaling by 2 leaves the normalized form and `form_gain`
unchanged; a null control (shifted/shuffled/zero field) loses the gain; p95 is
not increased by a new pass. The renderer branches on the form relation, not
on a Fire/Water/Cloth type.

### 3. Enfolded relaxation memory (the lifelike continuity)

A frame is an explicate slice. The most lifelike thing the engine lacks is
**enfolded history**: the crease that remains after the cloth relaxes, the heat
that shimmers after the fire, the wetness that darkens the stone, the fuel that
remains in a burning volume, the stress that remembers a dent.

Add a sparse **section memory** on the one support, not a global history buffer:

```text
SectionMemory {
  key: section provenance
  channels: damage, heat, wetness, fuel, stress
  relaxation: [τ] from the material section
}
```

- The material owns the relaxation spectrum; the field stores only residuals in
  the active set. A quiet cell decays analytically, exactly like a sleeping
  brick, so waking does not resurrect stale energy.
- The renderer unfolds the memory into appearance: wetness darkens albedo and
  raises specularity, heat perturbs the optical medium, fuel feeds the flame,
  stress biases crack direction.
- No per-object timer; one clock. The relaxation time is a material relation,
  not a second clock.

Gate: a rest section decays to the declared tolerance; a wake starts from the
decayed state, not the stale one; a wet/heat/fuel A/B changes the image; p95
inside the active-set budget. Reopen only with a measured consumer.

### 4. Coherence regimes (one pattern, not an object type)

A localized pattern has a measured coherence `κ` (shape/energy match in its
support window). Use `κ` to blend the representations of the **same** pattern:

- projectile: coherent core → rigid effective limit;
- cloth: held fabric → free shard;
- fire: burning volume → smoke/dissipation;
- water: coherent sheet → spray/droplets.

This is already the seed of `CoherentMode::coherence()`. Extend the idea to the
other projections only where a measured consumer exists. A low `κ` is a
labelled transition, not a new entity.

Gate: the three impacts (brick, wood, cloth) still pass from one material
record; a projectile's rigid limit is measured; a branch that needs a
`ProjectileBecameDebris` type fails.

### 5. Transition ledger (the causal magic)

Wire the existing `EventGroupoid` into the demo/diagnostic and renderer
provenance. A contact, impulse, dent, tear, fracture, light, portal, spawn, or
phase is a **relation** with a source, target, time, support, and provenance.
The groupoid composes them; the renderer reads the current explicate slice.

- A shot → impact → light → fracture sequence is one composed transition, not a
  game script.
- A breach/portal changes the support and the same transition invalidates GI,
  optics, and acoustics.
- A view/diagnostic can replay the transition ledger and explain why a pixel is
  `Inferred` or `Stale`.

Gate: the sequence composes associatively; a transition cannot cross a failed
source/target; provenance never upgrades; the demo's shoot→impact→light→
fracture is reported without a per-game branch.

## Space-time harmony

The engine's space and time are already one frame and one clock. The next step
is to make **time a relation of the material**, not a global animation:

- Each material has a relaxation spectrum (elastic, plastic, thermal, hydric).
  The one clock advances the field; the material's spectrum determines how
  long each residual remains enfolded.
- A page/chart/portal is a section of space, not a room; its overlap is a
  groupoid transition. A moving camera is a view projection, not a new world.
- A frame is the explicate slice of the active set; the enfolded memory is the
  history that has not yet decayed. This is the honest reading of
  "unfoldment": no hidden second simulation, just sparse residuals in the one
  field.
- The active set is an idempotent projection. Eviction is a labelled
  `Stale`/`Unknown` limit, not a silent truth.

This is how the engine becomes more lifelike without becoming more Cartesian:
the world is not a set of objects with timers; it is one process whose
materials remember, whose sections overlap, and whose renderer unfolds the
current slice.

## What not to do

- No per-cell Clifford/quantum runtime, spinors, or Hilbert space. Hiley's
  structure is classical until more structure is added; the engine does not add
  it.
- No "quantum potential" as a steering force. `Q` is a measurement of form; a
  guidance consumer needs its own measured gate.
- No `Fire`, `Water`, `Wind`, or `Prism` object types. They are sections and
  relations, not entities.
- No display gain, bloom, or LUT presented as a feature. The form must survive
  amplitude scaling.
- No global history buffer. Memory is sparse, active-set bounded, and decays.
- No completion without observed constraints. Symmetry is a prior, not
  evidence; `Unknown` is valid.

## Falsifier

The design is decorative if any of these fail:

- A selector is not idempotent, or a chart overlap depends on order/priority.
- A "magical" effect disappears when its display gain is set to one; the form
  was never in the field.
- A material memory needs a per-object clock or grows without bound.
- A coherence transition needs a new object type or a per-game branch.
- The transition ledger cannot compose shoot→impact→light→fracture without a
  script.
- The camera fly-through needs a second frame, support, or active set.

The one measurement that settles the form claim: scale the source by 2; the
normalized form and `form_gain` must not move, while the display magnitude
scales linearly. The one measurement that settles the memory claim: a resting
section decays to tolerance and a wake starts from the decayed state; p95 stays
inside the active-set budget.

## Executive overview

Hiley's pre-space is not a new renderer feature; it is a discipline. Relations
come before geometry, idempotents before objects, form before magnitude, and
one process before many clocks. The engine already follows this in its frame,
support, active set, provenance, chart composition, and material projections.
What it lacks for "magic" is not more effects but **form and memory**:

1. make every selector an explicit idempotent projection;
2. compute one normalized form for caustics, cloth, fire, water, cracks, and
   dust instead of per-effect constants;
3. enfold sparse material memory (damage, heat, wetness, fuel, stress) into the
   one support, with relaxation spectra from the material record;
4. use one coherence scalar to blend wave/rigid/shell/plume regimes;
5. wire the existing event groupoid as the causal ledger.

These make the render lifelike because it remembers and because its light and
matter follow the shape of relations, not the size of a gain. They make it
magical because the same boundary/source/form law produces a caustic, a crease,
a plume, and a crack. They keep it honest because every step is a projection of
one field, and `Unknown` remains a valid result.
