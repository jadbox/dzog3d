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
- Measured gate, closed section: `--waterfall` render-only p95 **25.16 ms** at
  960×720; the same camera without the water is **12.60 ms**. The section's
  marginal cost is **12.56 ms** for an on/off mean |d| of **0.55** over 691,200
  pixels. The exact exit trace was not viable at this coverage.
- The thin-section analytic exit replaced it: the section's thickness (from the
  shell) rides in the triangle's glass field, the exit is
  `hit + inside * (thickness / cos)`, and the back faces are gone. Measured:
  p95 **18.60 ms**, off **13.21 ms**, marginal **5.39 ms**, A/B **0.50**. Still
  over 16.7 ms at 960×720, but the water law is 2.3x cheaper and one trace per
  glass pixel. The closed volume remains the law for thick media (spheres, a
  water block); a thin section uses the parallel-face limit.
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
serve glass and water alike. Then the gate rejected the volume for a thin sheet:
12.56 ms marginal for 0.55 mean difference. The parallel-face exit is the same
dielectric law at 5.39 ms marginal; the volume stays for thick media.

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
- The measured 12.56 ms marginal cost changes the priority: the exact exit trace
  and the closed back face are over-modeled for a thin sheet. A thin section has
  parallel faces; the exit is analytic (thickness / cos), and the transmitted
  ray keeps its refracted direction. That removes one full trace per glass pixel
  and the back-face triangles. Keep the closed volume path for thick sections
  (spheres, a water block); the section's thickness decides, not its name.

## What changes (order)

1. **Transmissive sections close** in the one mesh policy, gated by
   `MaterialSection.transmission > 0`; opaque sections stay one boundary.
   Landed, then revised by the gate: the exact exit trace costs 12.56 ms
   marginal for 0.55 mean difference. The thin-section analytic exit landed
   instead (p95 18.60, marginal 5.39, A/B 0.50); the closed volume remains for
   thick media. The falsifier is the p95 and the A/B, not the look.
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

## Same-day follow-up (measured)

- **Local medium landed without a new type.** The mist is a `FieldChart` medium
  (density/albedo), the same chart record the GI and emitters use. Door-view A/B:
  mean |d| **1.771**, 21,811 px >3, p95 **16.53 ms** at 960×720;
  `out/demo3d_mist.png`.
- **Fire landed as the same relations.** An emissive brazier section, a warm
  medium chart and an upward flow chart; no `Flame` type. A/B mean |d| **56.66**,
  670,192 px >3, p95 **14.35 ms**; `out/demo3d_fire.png`.
- **Water thin-section path landed.** p95 **16.74 ms** at 960×720, off
  **12.96 ms**, marginal **3.78 ms**, A/B **0.50**. At the 16.7 ms target, still
  not scenic.
- **Outdoor page first slice landed.** `RoomOptions.outdoor_page` extends the
  field index and scatter bounds in +z by 12 m (`OUTDOOR_PAGE_DEPTH`); the
  waterfall opts in, the certified scenes leave it off. The fall chart is
  re-authored with the sun source bit, density 0.55 and a calibrated sun
  in-scatter gain. The page on/off A/B is **1.32** and the capture shows a
  white veil, but the like-for-like water A/B (page fixed) is **0.34**: most of
  the 1.32 is the terrace haze, not the local fall. The lobe gate is landed
  (the fall's 2% reflection trace is skipped). With the page fixed, p95 is
  **21.77 ms** (off 18.09); the room chart-GI baseline alone is 18.09 at
  960x720. Turning chart GI off passes p95 16.45 but removes the mist; that is
  an empty metric, rejected. The GI boundary is now in the page: the
  chart cascade's edge is the sky irradiance and the chart direct pass honors
  the sun bit. The global 13-bounce chart cascade is capped at 2 for the 16^3
  local chart; p95 **19.19 ms** (off 14.14) in the quietest run, 20.7-22.9
  under concurrent load — not certified. The page is a working first slice. The pool grazing LOD and a page-only
chart-GI mask are in; the p95 reads 19.19-21.19 under load. The tenure is green (`Boundary::Rigid` + clamp frame): the wood hole persists
and the second shot hits the back brick wall. The gust A/B is 1.89 m and the
cloth settles (0.0005 step); its p95 is 21.48. The aeration density 0.9 lifts the like-for-like water A/B to **0.42**. The
chart GI is page-only for water and gust; the field scatter (mist/halos) stays.
The terrace admission (room_max.z=36 + terrace sector, water-page only) gives
water A/B **0.24**; p95 19.83/17.84 under load. A ray-aperture guard was
reverted because the observed hit is the water itself. The side-room far wall was a solid plane; opening the z=24 portal admits the
terrace and fall. Disabling the global medium on the page scenes cuts ~5.3 ms:
water p95 **18.67** (off 15.02), A/B **0.45**; gust **26.38**; load 1.73. No idle
certification. A per-chart source cache
is page-scoped; the room keeps all sources (bot GI support 6 px, exit 0). The quiet window is
blocked by CPU load 3.4+, and the room scene's floor changed under the active
edit, so the room-refinement A/B is not certifiable yet.
- **Gust** is in progress in the working tree (not committed here).
- The water's remaining work is precise: an **outdoor field page** (index, GI
  boundary, scatter) for the fall/pool, then the chart and the scenic A/B. No
  new section type, no billboard spray, no water-only shader.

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
thin-section exit cut the marginal cost from 12.56 to 5.39 ms and the latest
refactors put p95 at 16.74 ms (960×720), at the target. The local medium landed
for the room mist and fire, and the outdoor page's first slice now samples the
fall chart (A/B 1.01). The scene is still not scenic: the mist is faint, the GI
boundary is not part of the page, and the p95 is not certified. The next step is
the page's strength/GI boundary and a quiet-window performance gate. The one-active-set leak — three manual shell step paths — is
named and queued after that gate.

## 2026-11-19: the pool body and the shadow ray

Two relations, both measured.

**A piece key is provenance, not an index.** The fall and the pool are two
shells of one water material, so their component keys collide. The stable-slot
cache keyed only on the key: the second body found the first body's slot,
reused its root, and never uploaded its triangles. The pool rendered the fall's
tree. Slots now key on `(key, occurrence)`. Evidence: with the old code the
dynamic water mesh changed **0.000** pixels (on/off mean); the parent commit
changed **0.216**. Water A/B is back to **0.45**.

**Shadow refinement is a boundary, not a blanket.** Two structural shadow rays
per pixel cost **12.5 ms** of the room frame (`--gust` 24.35 → 12.28 with
`structural_shadows` off) while the field-only image is nearly identical. The
strongest shadowed light now takes the one ray; the rest keep the field
stratum and the capsule boundary. The second light's contact shadow moves
**1.6/255 mean**; water moves **0.11/255**. p95 at load 1.2-3.7: water
**10.7-11.2** (off 9.0-9.2), gust **15.7-16.4**. No idle window (<0.5) in 10
minutes of waiting; these are not certified.
