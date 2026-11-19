# Tasks

Open work only. The full ladder to this point, closed evidence included, is
archived in [`tasks_backup_2026-11-19b.md`](./tasks_backup_2026-11-19b.md).
Earlier lists: `tasks_backup_2026-11-17.md`, `-18`, `-19`. Accepted limits:
[`docs/accepted-limits.md`](./docs/accepted-limits.md). Future work:
[`docs/future-work.md`](./docs/future-work.md).

**State.** One `FieldFrame`, one `FieldSupport`, one active set, one provenance,
one clock. 231 engine / 169 renderer / 7 dzog-play tests green. `--bot` exit 0,
18 spheres, `prov mismatch 0`, medium t **0.06/0.97/0.35**; `--breach` ceiling
**51**; `--wall` **7.986**; `--mist` form A/B **134,815 px**, p95 **16.33 ms**;
`--water-close` p95 **9.28 ms**, caustic **106,763 px**, A/B **21.31**;
breakout p95 **13.15 ms**. `--look` close p95 **41.17 ms**, glass caustic A/B
**5,658 px** / chroma **2,802**. F1 (one form operator) is closed for the
memory-free relations; the open milestone items are F0 and F2–F5.

## Active (2026-11-19): one-form caustic and in-place displacement

Both proposals fit §15 only under the conditions below. A second pass, a second
mesh, a second BVH, a glass/wall-only branch, or a per-effect gain is a
falsifier, not a shortcut. Review:
[`2026-11-19-hiley-presearch-harmony.md`](./docs/brainstorming/2026-11-19-hiley-presearch-harmony.md).

### Caustic — the glass sphere as one chart

1. **Lens form is not `1 / radius` — open.** A sphere's curvature is constant,
   so `lens_form` is degenerate. Project `form::sample` onto the boundary ×
   source-angle relation (the normalized incidence/curvature of the lens
   silhouette against the finite emitter) and let that weight the focus. Gate:
   move or rotate the light → the focus footprint and `FormSample` move;
   amplitude x2 leaves the normalized form and `form_gain` unchanged.
2. **Forward-splat reference gate — open.** Bake the sphere-lens forward splat
   (light → entry → exit → receiver) and gate `build_lens` against it, the way
   `reference` gates the water `build`. The bake is the gate, not a second
   runtime pass. Gate: chart vs reference residual reported; one chart array,
   one `receiver_caustic`; zero dispersion within 1 LSB of the RGB path.
3. **Energy and colour from the relation — open.** Integrate the finite emitter
   and Beer–Lambert absorption over the in-glass path; `n(λ)` dispersion
   supplies the blue-violet edge. No `focus * gain` substitute. Gate: one white
   source gives a green body, violet rim and one green focus; radiance monotone
   in source intensity.
4. **One authority — open.** `caustic_transport` still reads 0 px under `--bot`
   while the chart carries the visible caustic. Retire it or demote it to a
   reference; the chart is the consumer. Gate: `--bot` caustic px > 0 where the
   chart lands, or the shader path is removed; `prov mismatch 0`.
5. **Receiver measurement, not relocation — open.** Measure chart on/off where
   the physical receiver lands (close view: **5,658 px** / chroma **2,802**).
   Moving the chart to a wall the light does not focus on is a fake receiver
   and is rejected. Gate: caustic A/B px/chroma in the close view; p95 inside
   the budget; capture.

Feature contract: a prism is a transmissive boundary with `n(λ)`, not a `Prism`;
a rainbow is the spectral projection of one source; a caustic is the reciprocal
projection onto a receiver section.

### True displacement — the observed section in place

1. **Tessellate the synthetic section in place — open.** Subdivide the
   brick/tile/ceiling triangles, displace vertices by the same `room_relief`
   height along the section normal, rebuild face normals and the BVH. Keep the
   page key, UVs, lightmap block/UVs, material and provenance: one BVH, one
   active set, one support. Gate: silhouette A/B against the flat section; the
   wall/floor join shows no crack; `prov mismatch 0`.
2. **One consumer of the height relation — open.** Once a section is
   tessellated, the shader normal/cavity must not re-apply the same relief on
   that geometry. Keep it only where geometry is not displaced (dynamic,
   un-tessellated). Gate: an A/B with no double relief and no lost cavity where
   the geometry is now real.
3. **Gate the whole ladder — open.** `--wall` support A/B; `--breach` ceiling
   **51**; `--bot` 18 spheres, `prov mismatch 0`; `--mist` form;
   `--water-close` caustic; p95 inside the active-set budget; wall silhouette
   capture.
4. **Recorded loser — do not retry unchanged.** The per-ray displaced hit
   produced edge artifacts at the wall/floor joins. It is depth, not a
   silhouette, and it fights the section boundary. Reopen only with a solution
   to the boundary discontinuity.

## Remaining folds (2026-11-19) — no new representation

Folds 1–2 of the six landed (archive). No new representation until these are
folded; each has a measured gate. Review:
[`2026-11-19-medium-field-scope-review.md`](./docs/brainstorming/2026-11-19-medium-field-scope-review.md).

3. **Aperture — open.** `Occupancy::Aperture(f32)` is consumed by the GI probes
   only; the direct shadow ray still reads binary support. Consume the same
   fraction along the ray. Gate: `--wall` A/B; a 50% cell delivers 0.5; no 1 m
   rectangle.
4. **Body identity — open.** Slots key on `(key, occurrence)`; the occurrence is
   an array ordinal. The section should mint the body key (fall vs pool); the
   occurrence stays a safety net. Gate: duplicate-key uniqueness test; a tear
   does not move the other body.
5. **Ground — open.** The terrace floor is a plane and the terrain is a
   heightfield; the relief starts at z=24 and rises under the pool. Make the
   terrace a flattening patch of the one heightfield. Gate: `--outdoor` relief;
   the pool is not lifted; water A/B holds.
6. **Gust margin — open.** Idle p95 spans **16.24–16.79** (target 16.7). The
   medium fold is not on its path. The lever is the one structural ray or the
   room base, not the cloth (3.5 ms, the measured relation).

## Milestone (2026-11-19 Hiley review) — open workstreams

Review: [`2026-11-19-hiley-presearch-harmony.md`](./docs/brainstorming/2026-11-19-hiley-presearch-harmony.md).
Form, not magnitude. The engine stays classical; the groupoid is composition,
not a quantum runtime.

**F1 — one form operator: closed for memory-free relations.** Landed
projections: GPE pressure envelope, caustic focus (`RefractiveChart::form_focus`),
water normal (`normal_form`), cloth strain (`Shell::strain_form`), crack path
(`Shell::damage_form`), medium/plume (`FieldChart.medium_form`), dust
(`terrain_dust`). Wetness darkening is the F2 memory relation, not a new pass.
The caustic form work above reopens only the degenerate sphere case; it uses the
same operator.

1. **F0 — idempotent projection audit — open.** Make every selector explicitly
   a projection: active set, residency, chart weights, support projection,
   provenance join. Tests: `select(select(S)) = select(S)`; chart overlap is
   order/priority independent and weights sum to one; `project_to` twice at the
   same resolution is unchanged. Gate: synthetic three-section overlap; a
   priority permutation cannot move the composed field.
2. **F2 — enfolded relaxation memory — open.** Sparse `SectionMemory` on the one
   support: damage, heat, wetness, fuel, stress; relaxation spectra come from
   the material record; one clock; quiet cells decay analytically. The renderer
   unfolds the residual (wet stone, heat shimmer, remembered crease, fuel).
   Gate: rest decays to tolerance; wake starts from the decayed state; a
   wet/heat/fuel A/B moves the image; p95 inside the active-set budget.
3. **F3 — coherence regimes — open.** One measured `kappa` blends the
   representations of the same pattern: projectile wave to rigid; cloth held to
   shard; burning volume to smoke; water sheet to spray. A low kappa is a
   labelled transition, not a new entity. Gate: the three impacts stay on one
   material record; a new `ProjectileBecameDebris` type or per-game branch
   fails.
4. **F4 — transition ledger — open.** Wire `rheo_dzog::event::EventGroupoid`
   into the demo/diagnostic and renderer provenance. Contact, impulse, dent,
   tear, fracture, light, portal, spawn, phase are partial relations; the
   sequence shoot -> impact -> light -> fracture is composed, not scripted.
   Gate: associative composition, no cross-source transition, provenance never
   upgraded, one reported sequence.
5. **F5 — space-time harmony audit — open.** One frame, one clock, one support,
   one active set; views are projections; pages/charts/portals are sections and
   overlaps. Gate: camera fly-through and page/chart/portal transitions with no
   second frame/clock; labels stay `Stale`/`Unknown` honestly.

## P0 — remaining performance gate

- **Sustained fire — open.** Per-piece validity, stable slots and the
  content-addressed generation landed (archive). The remaining gate is 1080p
  over 1/2/4/8 shots with no monotonic p95 growth. `FrameBudget` is the display
  policy; the fixed 1440×900 tier remains above 16.7 ms and is not the answer.

## Backlog (prioritized; kept until started)

1. **Scenic waterfall (P1) — physics slice landed, scenic open.** The sheet,
   pool, flow and contact relations run (`--waterfall` p95 **10.70 ms**, water
   A/B **0.45**, not idle-certified). Open: the page's GI boundary; a room/chart
   GI perf decision (chart GI off passes p95 **16.45** but removes the mist,
   rejected as an empty metric); caustics on the pool; a lit cliff backdrop. No
   scrolling normal maps, no billboard spray, no water-only shader.
2. **Wind demo (P1) — gate measured.** One `FlowChart` moves the cloth **1.889
   m** and it settles when removed; the bot-settle gate is green (peak 0.0428,
   exit 0). Open: idle p95 inside the active-set budget; capture.
3. **q2 BSP demo (P2).** Scanned-level coherency: ids, charts, GI, provenance,
   p95.
4. **Second game family (P2).** Doom corridor or Pac-Man slice, no per-game
   branch.
5. **Contact-local tear (P2).** Sub-cell failure samples at the contact; the
   round hole without the 48x40 cost.
6. **Terrain LOD (P2).** Heightfield/material bands.
7. **Conditional:** rigid fragments (reopen on bending/stacking), shadow slots
   beyond four, GI seeding for sub-probe emitters.

## Recorded losers — do not retry unchanged

- **Per-ray displaced hit:** wall/floor edge artifacts; reverted (`f42db34`).
  Depth, not a silhouette; it fights the section boundary.
- **Support portals:** a 1 m cluster and a 0.4 m failed-hole portal both
  darkened the wall and produced a bright rectangle
  (`out/demo3d_brick_aperture_falsified.png`).
- **`medium_density` as extinction:** collapsed the bot GI delta to **42 px**;
  the separate `medium_extinction` channel is the fix.
- **Chart at the waterfall:** selected at priority 2.0, A/B stayed **0.50**,
  p95 **23.65**; an outdoor chart has no global GI boundary or view medium.
  Removed.
- **Chart GI off:** p95 **16.45** passes but removes the mist; an empty metric.
- **Frame-only matter clamp:** released 156 overlapping wood spalls that
  tunneled; the per-section `Boundary` is the fix.
- **Caustic chart relocation:** moving the glass chart to a wall the light does
  not focus is a fake receiver, not a caustic improvement.

## Rules

A task is done only when its gate is measured and its evidence is recorded. No
per-game branches; every mesh follows the one section policy. Accepted limits
are not silent failures: they carry a price and a reopen trigger.
