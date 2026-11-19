# Review: the water section, the closed boundary, and one active set

2026-11-19. Method: `docs/brainstorming.md`. Context read: `docs/dzogplan.md`
§3.1.1 (one frame/support/active set), §3.8.1 (projections), §3.9 (rendering);
the 2026-11-16 Hiley review; the 2026-11-19 elements review. This session decides
the water representation and the next two moves; it does not re-plan the roadmap.

## Context with numbers

- 221 engine, 148 renderer, 6 dzog-play tests. `--wind` drifts the same arrow
  **0.896 m**; `--breach` wall + ceiling and `--bot` exit 0.
- `--waterfall` (960×720): a 3.0 × 4.5 m hanging water sheet at z = 31, a
  4.5 × 5.0 m pool, and two flow charts (a lip chart that throws the sheet
  toward the room, a fall chart that carries it down).
- The first capture exposed a **vertical pool**: `Shell::slab` builds in XY, so
  the pool was a 5 × 7 m wall, not a water plane. Fixed by rotating the pool grid
  into XZ (a rotation of the same section, not a new type).
- The fall was an opaque dark column. Cause: `for_each_face` emitted one
  surface, while `observed_glass` needs an exit boundary. The mesh now emits a
  front and a back boundary at ±`thickness/2` for a **transmissive** material
  (`MaterialSection.transmission > 0`); an opaque section stays one boundary
  because the shader already faces it to the ray. This is a condition on the
  material relation, not on an object type.
- Closing **every** section exceeded the dynamic triangle cap: 12,906 triangles
  against `MAX_DYNAMIC_TRIS = 8,192`. Closing only the transmissive sections
  fits and is the optical requirement. The cap is the measurement that rejected
  the stronger reading of the review.
- The dielectric path gained two general laws: the sky is the miss radiance for
  a refracted/reflected ray (not a black constant), and roughness perturbs the
  boundary normal from the material record (`absorption.w`, packed from
  `SyntheticMaterial.roughness`). Water uses roughness 0.18; a smooth boundary
  keeps the old path.
- The current capture shows a **transmissive, rippled sheet** and a horizontal
  pool. It is not scenic yet: a clear 3.5 cm sheet at normal incidence has almost
  no body. The missing capability is a **local medium section** for aeration
  and mist; the global `ParticipatingMedium` is uniform room haze.
- A second leak: `FieldProjections::step` calls `Shell::step_with_flow` but not
  `resolve_support`; the scene compensates by stepping the wood by hand
  (`step_on_support`) and the water fall by hand (`step_with_flow`). One clock,
  one support, one flow, three step paths. The "one active set" is bookkeeping,
  not one method yet.

## Topics to discuss

1. How is a transmissive **section** represented so water refracts without a
   water shader, a new pass, or a `Water` type?
2. Do we close every shell, add a thickness field to the material record, or
   reuse the existing `hit.water` caustic path?
3. What is the next engine capability that makes the waterfall scenic, and does
   the one-active-set step refactor precede it?

## The conversation

**Carmack.** The water had two bugs with one cause: the pool was built in the
wrong plane, and the sheet was a surface pretending to be a volume. Three ways
out. **(A)** Add thickness to the material record and a thin-film fallback in
`observed_glass`: cheap, but two dielectric paths and a geometric value in the
material. **(B)** Close the section and reuse the sphere law: one entry, exit and
absorption path, no shader branch. **(C)** Reuse `hit.water`: no. That path is a
caustic-plane path with a fixed tint and procedural wave constants; it would
make water a special case.

**Hiley.** B is the relation. A section is the boundary of a volume; a surface
plus a thickness attribute is the Cartesian split. The orthogonal side gives the
closed boundary, the symplectic side the flow that carries it. The fall is not an
object; it is a stable pattern of the one field, and its identity is the section
relation. The sphere already has an inside; give the sheet one and the dielectric
law is one law.

**Carmack.** I measured B: closing every section doubles the dynamic mesh to
12,906 triangles and breaks the 8,192 cap. Closing only transmissive materials
fits. That is not a retreat: an opaque boundary is already visible from both
sides because the shader faces the normal to the ray; a second face would only
cost triangles. The condition is `transmission > 0`, the optical phase, not a
`Water` tag. Two general fixes fell out: the glass path now samples the sky on a
miss, and roughness perturbs the boundary normal from the material record. Both
serve glass and water alike.

**Hiley.** Then a clear sheet is still a clear sheet. The current capture is
honest: ripples, refraction, no body. The waterfall's visible identity is
aeration and mist, which is a **medium** relation, not a surface tint. Do not
invent a foam constant to rescue the shot. The same local medium is the fire
volume's carrier; build it once.

**Carmack.** Agreed. The global `ParticipatingMedium` is uniform haze; the
plan's local charts are the right shape. Cost: a medium section (box, density,
albedo, priority) sampled by the scatter source and the view transmittance, with
the same priority rule as the flow. That is the next feature. The one-active-set
refactor is separate: one `Shell::step_in_field(dt, gravity, flow, support)` and
the wood/water in the projection set. It must not ride along with the medium
change, and it must not break the wood's support contact.

## Critique

- The closure is right, but the per-triangle offset can open seams on a sharply
  bent cloth; the cloth is opaque and stays single, so the risk is limited to
  thick transmissive sections. The water sheet's 1.7 cm half-offset is small.
- The sky-on-miss and roughness laws are general, but the smooth-noise frequency
  (2.5 cycles/m) is a rendering detail, not a material value. It should become a
  surface-detail parameter when `SurfaceDetail` lands.
- The `hit.water` caustic path remains for the pool caustics; it is not deleted.
  The waterfall should not use it for its body.
- A 3.5 cm clear sheet is physically faint. Asking roughness alone to make it
  scenic would be dishonest; the medium is the missing relation.

## What changes (order)

1. **Transmissive sections close** in the one mesh policy, gated by
   `MaterialSection.transmission > 0`; opaque sections stay one boundary.
   Landed; tests pass.
2. **Dielectric polish**: sky on a miss, roughness from the material record.
   Landed; the sheet is now a rippled transmissive boundary.
3. **Local medium section (next feature).** A box of density/albedo composed
   with the global medium by priority, sampled by the scatter source and the
   view transmittance. The waterfall's mist/aeration and the fire volume both
   use it. Gate: waterfall A/B (mist on/off), door-view capture, p95.
4. **One active set.** `Shell::step_in_field(dt, gravity, flow, support)`; wood,
   ceiling, water and cloth in `FieldProjections`. Gate: breach, bot, cloth
   counts, p95.
5. Then the wind cloth and the fire volume.

## Falsifier

- If the closed section still fails to refract, the exit search or epsilon is
  wrong, not the water.
- A `Water`/`Fluid` type, a new pass, or a water-only shader path is a failure of
  the abstraction.
- If closing transmissive sections breaks the 8,192 cap or moves 720p p95 by
  more than 1 ms, the mesh policy is too expensive.
- If the local medium needs a per-object density or a new pass, it is not a
  section relation; stop and redesign.
- If the step unification changes the wood's support contact or the cloth
  counts, it is not ready; revert and keep the manual step.

## Executive overview

The waterfall's first bug was representation: a pool built in the wrong plane,
and a sheet meshed as a surface while the dielectric law expects an entry and an
exit. The fix stays inside the one field: transmissive sections close into a thin
volume, opaque sections stay one boundary, and the sphere and the sheet share one
entry/exit/absorption law. Two general laws followed: a dielectric miss sees the
sky, and roughness comes from the material record. The capture now shows a
transmissive rippled sheet, but it is not scenic: a clear sheet has no body. The
next feature is the local medium section (mist/aeration), which is also the fire
volume's carrier. The one-active-set leak — three manual shell step paths — is
named and queued after that gate.
