# Thick shell, one contact: the next stage

## Context (what is true, with numbers)

- Tests: **211 engine, 145 renderer, 7 dzog-play**. Tree green at `126d301`
  plus the arrow fix `b831b47`.
- The wood is still a **bespoke body model**: `MatterPanel` + `DebrisBody`
  (per-cell BFS, per-cell rigid quads, AABB neighbour separation, floor/wall
  planes). `Shell::slab` exists and is unused by the demo.
- `contact_capsule` has **no CFL bound** since the rigid-shaft separation was
  made geometric. The arrow/cannon split is **two scalars** (`shaft`,
  `patch_radius`), not one contact relation.
- Multi-light shadows: the voxel `shadow_field` computes **one** light
  (`params.light`), and per-pixel `capsule_shadow` is bound to one
  `shadow_light`. The pyramid therefore shows one shadow.
- Cloth slowdown: `--stress 6` shows **step 9.85 → 7.65 ms**, prepare
  **12.88 → 1.31 ms** while pieces grow 3 → 11. The simulation is flat; the
  interactive stall is in the window frame path (accumulator catch-up,
  `update_with_frame`, or per-piece render), not the solver.
- The motto holds: one `FieldFrame`, one `FieldSupport`, one active set, one
  provenance, one clock. The wood is the one place that violates it.

## Topics to discuss

1. Is "wood is a thick shell" the right unification, or does thickness need a
   different continuum section?
2. What is the one projectile→target relation that replaces `shaft`/`patch`?
3. Should fragments be bodies at all, or components whose contact goes through
   the one support?
4. What is the cheapest honest way to get a second light shadow stratum?
5. What do we measure before touching the interactive slowdown?

## The conversation

**Carmack.** The substitution is not speculative. `Shell` already has exactly
what the wood needs: the same `UniaxialState`, `components()`, the
cut-consistent `for_each_face`, and `piece_tris()` with per-piece ranges. The
demo's wood has four jobs — dent, tear, release pieces, hold a target motif —
and `Shell::slab` can do all four. Delete `MatterPanel` and `DebrisBody` in one
pass; the tests that matter are the cannon-vs-arrow fixture and the four matter
tests. The bespoke model is the reason the hole size, the fragment contact and
the slowdown all have separate explanations.

**Hiley.** Agreed, but be precise about what replaces them. A wall and a cloth
are not two objects that happen to share a material. They are two **boundary
relations** of the same field: one is clamped, one is free, both carry a
`MaterialSection` whose thickness and bending are fields, not types. Once the
wood is a slab, "fragment" is not a body either; it is a stable pattern — an
idempotent projection of the section after a link fails. Its motion is the
field's motion, and its contact is the field's boundary, not an AABB.

**Carmack.** Then the contact must become one relation too. Today the arrow and
the ball differ by `shaft` and `patch_radius` — two numbers we tune. The
projectile is already a `ProjectileSection` with mass, area, and velocity; the
target is the cloth's patch mass or the support cell. The transfer is
momentum through the contact, and the footprint is the section's own area. One
function, `contact_section(section, patch, dt)`, with the CFL bound on the
transport. If the ball is heavier and wider, the hole is wider; no shafts.

**Hiley.** The CFL bound is not a detail; it is the difference between a
relation and a teleport. The rigid separation should be the strain response of
the links the boundary crosses, integrated over the contact's duration, not a
one-step displacement of every sample inside a radius. The hole then opens the
way a real tear does — link by link — and the arrow and the ball differ only by
their sections. That also removes the `if heavy` branch.

**Carmack.** Fragments: the honest cheap version is that a component is
published as a piece and moves under the same clock; contact with the floor and
wall is the `FieldSupport` query the projectiles already use, and neighbour
contact is `contact_capsule` between component boundaries. AABB separation was
a placeholder to stop overlap; it is exactly the Cartesian atomism we are
supposed to avoid. Cost: one support lookup per fragment vertex per step, with
the same blocked-cell test as the projectile. That is affordable at ~10
fragments.

**Hiley.** Shadows: one field per light is the honest structure, but not
necessarily one *grid* per light. The field is a relation; the light is a
source term. If the grid is shared, the visibility channel needs a light index,
and the cost is `lights × cells` in the worst case. Before building it, measure
the second light's field cost; if it is memory-bound, a second stratum is a
budget decision, not an architecture change. The pyramid should show two
shadows because two lights exist, not because a demo was tuned.

**Carmack.** Slowdown: do not guess. The stress probe already says the solve is
flat. Instrument the window loop with three counters — steps per frame, upload
time, render time — and run it while shooting the cloth. If render grows with
pieces, the per-piece page roots are the cost; if upload grows, the per-frame
node refit is. Fix that one term; do not cap pieces as a first move.

## Critique

- **Both voices missed capture work.** The substitution needs a before/after
  `--wood` clip and the cannon-vs-arrow fixture at the same camera, or the
  change is unverifiable.
- **Carmack's estimate is optimistic.** Deleting `MatterPanel` touches the
  scene's impact, support release, piece publication, debris bounds, the wood
  report, and four tests. That is one focused pass, not an hour.
- **Hiley's "one relation" can hide a budget.** One contact function is right;
  the support query per fragment vertex is still O(fragments × vertices ×
  cells) unless the query is the same active-set projection the projectiles
  use. Reuse the projection, do not re-scan the grid.
- **The unbounded push was a loser.** It widened the ball's hole but made the
  arrow match it. Record it: geometry without a CFL bound is not a contact law.
- **Don't build a second field for shadows before measuring the first.** A
  second light may fit the existing stratum with a light-indexed channel.

## What changes (order of work)

1. **Wood substitution.** `matter: Shell::slab`, publish `piece_tris` exactly
   like `cloth_mesh`, delete `MatterPanel`/`DebrisBody`. Port the wood report
   (`pieces`, `debris`, `dent`) to components and failed links. Gate: the
   cannon-vs-arrow fixture, `--wood`, `--bot`, `--audit`.
2. **One contact relation.** `contact_section(section, patch, dt)` replacing
   the two scalars; restore the CFL bound; the hole opens over the contact
   duration. Gate: the same fixture, plus a dart and a ball at equal momentum
   producing different footprints.
3. **Fragment contact through the support.** Floor/wall and neighbour contact
   use `FieldSupport` + `contact_capsule`; delete the AABB pass. Gate: fragments
   settle without overlap, nothing sinks, and a fragment resting against the
   wall reads a blocked cell.
4. **Shadow strata.** Measure a second light in the shadow field; if it fits,
   index the visibility by light and add the pyramid's second shadow. Gate:
   two lights, two distinct shadows, p95 recorded.
5. **Interactive slowdown.** Instrument steps/upload/render per frame; fix the
   term that grows with pieces. Gate: 8 cloth shots with no frame over 33 ms.

## The falsifier

- **Wood:** if the cannon-vs-arrow fixture needs any wood-specific constant to
  pass, the substitution is not finished.
- **Contact:** if the ball and the arrow produce the same hole *area per unit
  momentum*, the two-scalar split is still hiding in the law.
- **Fragments:** if a fragment at rest against a wall does not read a blocked
  support cell, the contact is still an AABB, not the field.
- **Shadows:** if a second shadow costs more than the frame budget, the
  limitation is priced and recorded, not hidden.
- **Slowdown:** if steps/upload/render are all flat while the game stalls, the
  cause is the event loop, not the engine.

## Executive overview

The engine is close to the one-field law everywhere except the wood. The next
stage is not a feature; it is a deletion. `Shell::slab` already carries the
wood's quadrature, damage, cut-consistent faces and pieces, so the bespoke
`MatterPanel`/`DebrisBody` model is ceremony. Replacing it removes three
special cases at once (panel BFS, per-cell bodies, AABB contact) and makes the
cannon-vs-arrow difference a property of the sections, not of two tuned radii.

The one contact relation is the second half: projectile section → target patch
→ momentum with a CFL-bounded strain response. The hole then opens over the
contact's duration and scales with the section's area. Fragments follow as
components of the same section; their contact is the one `FieldSupport` query,
not a second collision world.

Shadows and the interactive slowdown are separate, measurable stages: a
light-indexed shadow stratum after its cost is known, and a frame-path
instrumentation before any cap or rewrite.

**Order:** wood substitution → one contact relation → support contact for
fragments → shadow strata → frame-path fix. Each stage ends with a named gate
and a recorded number; the bespoke model is deleted, not deprecated.
