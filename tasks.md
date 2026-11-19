# Tasks

Fresh list, 2026-11-19. The previous ladder and its evidence are archived in
[`tasks_backup_2026-11-19.md`](./tasks_backup_2026-11-19.md). Accepted limits:
[`docs/accepted-limits.md`](./docs/accepted-limits.md). Future work:
[`docs/future-work.md`](./docs/future-work.md).

**State:** demo3d and breakout certified for the stage. 216 engine / 148
renderer / 6 dzog-play tests; `--bot` and `--breach` (wall + ceiling) exit 0;
capture matrix and p95 in the archive. One FieldFrame, one FieldSupport, one
active set, one provenance.

## Backlog (prioritized; kept as backlog until started)

Order is dependency-first: remove the frame duplication, add the missing
process channel, then prove it with the elements in demo3d, then content.

1. **MatterSection frame (P0) — landed.** `MatterFrame` (UV axes/origin/extent,
   normal axis, plane, push) with `WOOD_FRAME`/`CEIL_FRAME`; one
   `matter_mesh(shell, material, frame)` and one `release_matter_support`
   derive the layer from the frame. The wood and ceiling mesh/support copies
   are deleted; tests, `--breach` (wall + ceiling) and `--bot` pass unchanged.
   A third frame (the waterfall sheet) adds no mapper. Remaining: fold the
   per-section material registration into the same record.
2. **Field flow channel (P0) — first slice landed.** `rheo_dzog::flow`
   (`FlowChart` + `VelocityField`) with priority selection and
   `advect` (drag toward the medium + buoyancy). Demo `--wind`: a chart at
   x -3..1 drags the same arrow from x -2.141 to -1.245 (**drift 0.896 m**),
   exit 0; unit test for the active chart. **Remaining:** apply the flow to the
   cloth shells and released fragments, and use it as the waterfall's boundary
   condition.
3. **Scenic waterfall outside the room (P1).** A water sheet at the outdoor
   terrace, visible through the door, that tests the same materials/physics:
   - surface: a `Shell` sheet with the flow channel as its boundary condition,
     falling under the one gravity, tearing at the lip and meeting a pool;
   - volume: the existing `ParticipatingMedium` (density/albedo/absorption),
     lit and advected by the same flow;
   - caustics: the existing chart path, not a new one;
   - pool: a resting surface shell with the same contact.
   No scrolling normal maps, no billboard spray, no shader-only water: the
   sheet is geometry, the fall is the field's flow, the mist is the medium.
   Gate: waterfall A/B, door-view capture, p95; the water reads as falling,
   refracting, and making caustics on the pool.
4. **Fire: a burning volume (P1).** Emissive medium + upward buoyancy from the
   flow channel + a fuel scalar; a wall torch in demo3d. No `Flame` type or
   pass. Gate: A/B (emission/fuel), p95.
5. **Wind demo (P1).** A chart-driven gust across the cloth; the cloth ripple
   and the trail respond through the one flow. Gate: A/B, p95.
6. **q2 BSP demo (P2).** Scanned-level coherency: ids, charts, GI, provenance,
   p95.
7. **Second game family (P2).** Doom corridor or Pac-Man slice, no per-game
   branch.
8. **Contact-local tear (P2).** Sub-cell failure samples at the contact; the
   round hole without the 48x40 cost.
9. **Terrain LOD (P2).** Heightfield/material bands.
10. **Conditional:** rigid fragments (reopen on bending/stacking), shadow slots
    beyond four, GI seeding for sub-probe emitters.

Review: `docs/brainstorming/2026-11-19-engine-review-elements.md`.

## Rules

A task is done only when its gate is measured and its evidence is recorded. No
per-game branches; every mesh follows the one section policy. Accepted limits
are not silent failures: they carry a price and a reopen trigger.
