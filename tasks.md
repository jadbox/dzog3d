# Tasks

Fresh list, 2026-11-19. The previous ladder and its evidence are archived in
[`tasks_backup_2026-11-19.md`](./tasks_backup_2026-11-19.md). Accepted limits:
[`docs/accepted-limits.md`](./docs/accepted-limits.md). Future work:
[`docs/future-work.md`](./docs/future-work.md).

**State:** demo3d and breakout certified for the stage. 216 engine / 148
renderer / 6 dzog-play tests; `--bot` and `--breach` (wall + ceiling) exit 0;
capture matrix and p95 in the archive. One FieldFrame, one FieldSupport, one
active set, one provenance.

## Backlog (kept for now; not started)

Review: [`docs/brainstorming/2026-11-19-engine-review-elements.md`](./docs/brainstorming/2026-11-19-engine-review-elements.md).

- **q2 BSP demo (scanned-level coherency).** Load a real BSP, render through
  the one field, bot a short walk. Gate: producer vertex ids non-empty, no
  provenance mismatch, chart/GI A/Bs, 1080p p95.
- **Second game family (Doom or Pac-Man slice).** Same sections/support/GI, no
  per-game branch. Gate: a bot plays a full loop with the named A/Bs.
- **Contact-local tear refinement.** Sub-cell failure samples only at the
  contact, so the cannon hole is ball-round without the rejected 48x40 global
  grid (88.35 ms).
- **Terrain LOD / material bands.** Smooth normals landed; the residual is the
  256x256 heightfield and material bands.
- **MatterSection record.** Frame + layer + extent + material, one
  `matter_mesh` and one `release_support`; delete the wood/ceiling copies
  (mesh mapper, support release, material registration).
- **Flow channel for fire/water/wind.** One vector channel in the chart/medium
  (velocity + buoyancy + drag) read by shells, fragments and projectiles; fire
  = emissive medium + buoyancy + fuel, water = medium + surface shell, wind =
  flow chart. No element types, no new pass. See
  `docs/brainstorming/2026-11-19-engine-review-elements.md`.
- **Conditional (copied):** rigid released fragments (reopen on a bending or
  stacking falsifier); shadow slots beyond four (only with a fifth source and
  measured p95); GI probe seeding for sub-probe emitters.

## Rules

A task is done only when its gate is measured and its evidence is recorded. No
per-game branches; every mesh follows the one section policy. Accepted limits
are not silent failures: they carry a price and a reopen trigger.
