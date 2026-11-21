# Neon proposal review: one support, many projections, fewer worlds

## Context

The 2026-11-19 neon proposal is renderer-centric: a 41.17 ms close view, a
12.5 ms two-ray shadow term, an 11k-line `room.rs` / 3.5k-line `room.wgsl`
monolith, and four structural fixes (E1 deferred visibility, E2 field-aperture
shadows, E3 memory/transitions, E4 general refractive transport). Its form-law
critique named a real bug: `FormSample::focus` was unreachable-clamped. That
specific bug is **already fixed** in the current tree —
`(1.0 + curvature).clamp(0.25, 2.0)` — with concentrating/diverging tests.

The current state is different from the note's numbers:

- product p95 at 1920x1080 output with `DEMO3D_BENCH_SCALE=0.75` is **15.39 ms**
  (passes 15.6);
- full internal is **22.1 ms**, with the structural-shadow term **6.5 ms**
  (`NO_SHADOW` 16.27);
- the generator has a **section IR** (`SectionSet`, per-section activity,
  `Patch`), observed chirality, open support, recursive trees, capsule walkers;
- autumn fitted **0.3165**; walkway **0.2388**, hf 13.6/69.6/36.3/54.2;
- the residual pursuit passes the numeric gate only by painting colour cards
  and fails the visual gate;
- F2 memory, EventGroupoid transitions, and field-aperture shadows are not
  started; provenance is landed; GEN-H is blocked on the home photo.

So the note's thesis still bites, but its numbers and its center of gravity
need translation: the generator is now where the "many projections" question
is sharpest.

## Topics to discuss

1. What is the one atom shared by generator, visibility, shadows, GI, and
   memory: a section, a triangle, or a field cell?
2. Which of E1/E2/E3/E4 is the next fold, priced against the current numbers?
3. How do agents (trees, people, breaches) become section laws with memory
   instead of meshes with scripts?
4. What can Dzog do that Unreal cannot, stated without overclaiming?

## The conversation

**Carmack.** The note's 41.17 ms is stale, but the shape of the problem is not.
Full internal is 22.1 ms; shadows are 6.5 of it; the product only passes by
rendering at 0.75 scale. Adding brick tessellation or a fancier canopy inside
that frame is polishing the hood ornament. The current generator's pursuit
proves the point: it can buy the metric with coloured cards and still fail the
visual gate. The first rule is that every new feature must be measured on a
frozen fixture at native resolution, and the product scale is a fallback, not
the design.

**Hiley.** The deeper error in the old note is the same one the generator is
now escaping: treating the section as geometry rather than as a **distinction
with an aperture**. The generator's per-section activity is already a
fractional support. If the renderer's direct shadow and GI queries read the
same fractional support, then a 50% open section transmits 0.5 in both — one
relation, not two stratified worlds. That is E2 and the section IR becoming
one thing.

**Carmack.** Price it. A fractional aperture in the shadow ray means the ray
does not stop at the first occupied cell; it attenuates and continues. That is
cheaper than a BVH hit when the support is coarse, and it removes the binary
"hard wall in shadows, fractional in GI" split the old note identified. But it
needs the shadow traversal to read the section support, not the triangle BVH,
and the generator's sections must publish aperture. Two days, one gate: 50%
cell transmits 0.5 in shadow and GI, pixel parity at 100%, no second BVH.

**Hiley.** Then the monolith. The old note wants E1 first. I would keep E1 but
demote it from "the fix" to "the projection boundary." Primary visibility is
the observer's idempotent: trace once, write position/normal/material/
provenance. Field resolve is the flux: shadows, GI, scatter, memory. Splitting
them is not a graphics trick; it is the motto's geometry/light duality made
operational. But it is only worth it if the measured full-internal frame drops
below 20 ms with parity. Otherwise the monolith stays and we record the loser.

**Carmack.** The magical core is E3, but the old note bundles three different
states under it. Unbundle. F2 memory starts with **one** channel: heat. Every
target family — Breakout, the walkway, Quake — produces impact heat without
needing water or fuel. One residual on the one support, analytic decay on the
one clock, albedo/emission projection; no per-object timers. Then EventGroupoid
composes `impact -> heat -> breach -> light` as a partial composition, not a
scripted chain. Coherence `κ` is a third track. Each has its own gate; none is
allowed to hide behind the others.

**Hiley.** And the generator's agents are the same law. A tree is a branch
program plus a canopy field chart with a rim of leaf sections; a person is a
chain plus a gait phase; a breach is an aperture transition on a section. The
agent is the law and the memory, not a mesh. The renderer never learns
`Tree`/`Person`; it sees sections with aperture, material, provenance, and
memory. The residual pursuit should propose **relations** — oriented form,
aperture, memory — not mean colours. Its visual failure is the proof.

**Carmack.** Then the falsifiers are simple. Aperture: one support, 0.5
transmits 0.5 in shadow and GI. Deferred: full internal < 20 ms with parity.
Heat: analytic decay matches a reference curve; no timers; wake parity.
Event chain: one unscripted impact updates shadows, GI, light, aperture, and
provenance together. Agent canopy: fewer sections than 220 leaves, no fog,
autumn <= 0.3165. Relation pursuit: beat 0.3165 without colour cards. If any
fails, record the loser and keep the current path.

## Critique

- The old note is right that the harness monolith and binary shadow support are
  both Cartesian residue. It is wrong to treat E1 as the first proven lever;
  the current measured shadow term is 6.5 ms, not 12.5, and the product gate is
  already met at 0.75. E1/E2 must be measured on the current fixture.
- The note's E3 bundle is a planning failure: F2, F4, and F3 have separate
  state and separate gates. Unbundle; start heat.
- The note's "holomovement made executable" language overclaims the status.
  Use the engineering sentence: *one support change, many lawful projections,
  with history and provenance*.
- The form-operator critique was correct but the code fix already landed.
  Keep the degree-0 form law per stratum: normalized curvature for scalar
  fields, ray-bundle Jacobian for refractive transport, relative contraction
  for GI. Do not force one Laplacian on all three.
- Both voices underweight the generator's visual gate. The pursuit result shows
  the score can be bought with colour; the held-out band was not enough. A
  relation proposal must also pass a blind visual A/B.

## What changes

1. **Freeze the walkway fixture** (half day): seed, camera, resolution, and
   parity hashes, so generator and renderer changes share one ground truth.
2. **Section aperture** (2 days): publish fractional aperture from
   `SectionSet`; read it in direct shadows and GI. Gate: 0.5 transmits 0.5 in
   both; 1.0 is pixel-identical; no second BVH.
3. **Deferred visibility/field resolve** (2-3 days): trace once, write the
   observer buffer, shade in a field pass. Gate: full internal < 20 ms with
   parity; keep only if measured.
4. **Heat memory, one channel** (2-3 days): residual on the one support,
   analytic decay on the clock, material spectrum, no timers. Gate: decay and
   wake parity.
5. **EventGroupoid transition** (2-3 days): one composed impact chain that
   updates aperture, shadows, GI, light, and provenance. Gate: no scripts;
   null control.
6. **Agent section laws** (3-5 days): branch/chain/canopy chart; gate: fewer
   sections, no fog, autumn <= 0.3165.
7. **Generality proofs**: 2D observed slice first, then Q2 BSP; no per-game
   branch. GEN-H only when the home photo path exists.

## The falsifiers

- A 50% aperture cell transmits **0.5 ± 0.02** in direct shadow and GI, with
  one support and no second BVH.
- The deferred split reaches **full-internal p95 < 20 ms** with pixel parity;
  otherwise revert and keep the monolith.
- Heat decays by `exp(-t/tau)` within 2% of the analytic curve, with no
  per-object timers; wake parity holds.
- One unscripted impact changes shadows, GI, light, aperture, and provenance
  in one frame sequence; a null-control run does not.
- The tree agent renders with **fewer sections than 220 leaves**, does not read
  as fog, and keeps autumn **<= 0.3165**.
- A relation pursuit beats 0.3165 without producing coloured cards; otherwise
  it is a recorded loser.

## Executive overview

The neon note's diagnosis survives, but its numbers and its ordering do not.
The current engine's first shared atom is the **section with aperture**; the
generator already emits fractional activity, and the renderer should read the
same fraction in shadows and GI. That is E2 and the section IR converging.
E1 is a projection boundary worth measuring, not an assumed win. The magical
core is **one memory channel (heat) plus an EventGroupoid transition**, then
agent section laws; each has its own gate and its own visual proof. The
generator's residual pursuit must propose relations, not colours. The order is
fixture, aperture, deferred, heat, transition, agents, generality; GEN-H waits
for the home photo. The motto is already right: one evolving field, many
projections, form guides response, memory enfolds history, sections compose by
relation.
