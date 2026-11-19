# Tasks

Fresh list, 2026-11-19. The previous ladder and its evidence are archived in
[`tasks_backup_2026-11-19.md`](./tasks_backup_2026-11-19.md). Accepted limits:
[`docs/accepted-limits.md`](./docs/accepted-limits.md). Future work:
[`docs/future-work.md`](./docs/future-work.md).

**State:** demo3d and breakout certified for the stage. 216 engine / 148
renderer / 6 dzog-play tests; `--bot` and `--breach` (wall + ceiling) exit 0;
capture matrix and p95 in the archive. One FieldFrame, one FieldSupport, one
active set, one provenance.

## P0 — next

- **q2 BSP demo (scanned-level coherency).** Load a real BSP, render through
  the one field, bot a short walk. Gate: non-empty producer vertex ids, no
  provenance mismatch, chart/GI A/Bs, p95 at 1080p. This is the first content
  we did not author; it tests the one-method claim directly.
- **Second game family reconstruction (Doom or Pac-Man).** Pick the smaller
  faithful slice; use the same sections/support/GI, no per-game branch. Gate:
  a bot plays a full loop; all named A/Bs; p95. This is the real generality
  test beyond the archery/breakout pair.

## Backlog (prioritized, not started)

Copied at your request; keep as backlog until the current stage's evidence is
reviewed. The engine review that motivates the element items is
[`docs/brainstorming/2026-11-19-engine-review-elements.md`](./docs/brainstorming/2026-11-19-engine-review-elements.md).

1. **Terrain LOD / material bands.** Smooth normals landed; residual faceting is
   the 256×256 heightfield and its material bands. Gate: outdoor capture without
   faceting, p95 unchanged.
2. **Contact-local tear refinement.** Sub-cell failure samples only at the
   contact, so the cannon hole is round without the 48×40 global cost (88.35 ms
   rejected). Gate: roundness at the same p95 band.
3. **`SectionFrame` + one `slab_mesh`.** Reuse the `FieldFrame` motor for section
   orientation; wall/ceiling/water become frames, not axis swaps, and the
   duplicated `wood_mesh`/`ceiling_mesh` collapse to one path.
4. **`FlowSection` (wind, currents, explosions).** One vector field sampled by
   shells, projectiles and the medium; `gravity` is its constant part. Gate: a
   cloth in a wind volume moves and settles with no per-element branch.
5. **Medium source (fire).** Extend the participating medium with `fuel`/`heat`;
   emission + GI read it. Gate: a fire source changes GI chroma at a measured
   point, not only the emitter pixel.
6. **Water as a composition.** A shell with IOR + the existing optical field +
   flow; no water-specific pass. Gate: refraction of a target through the
   surface, p95.
7. **demo3d elements.** Brazier (fire), fountain/basin (water), wind volume
   through the cloth — three uses of the same flow/medium/frame. Visual gate:
   captures in `out/` showing each element affecting the field.
8. **Rigid fragments** — conditional, falsifier in accepted-limits.
9. **Shadow slots beyond four** — conditional on a fifth source and p95.
10. **GI seeding for tiny emitters** — the ball A/B passes; sub-probe emitters
    may still need seeding.

## Blocked / conditional (copied)

- **Rigid released fragments.** Accepted with a falsifier; reopen only if a
  scene needs bending or per-vertex stacking (see accepted-limits).
- **Shadow strata beyond four.** Extend the slot array only with a scene that
  needs a fifth shadow source and a measured p95.
- **Multi-light GI probe seeding for tiny emitters.** The ball A/B verifies
  the current path; a sub-probe emitter may still need seeding.

## Rules

A task is done only when its gate is measured and its evidence is recorded. No
per-game branches; every mesh follows the one section policy. Accepted limits
are not silent failures: they carry a price and a reopen trigger.
