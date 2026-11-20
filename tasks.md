# Tasks

Open work only. The full ladder to this point, closed evidence included, is
archived in [`tasks_backup_2026-11-19b.md`](./tasks_backup_2026-11-19b.md).
Earlier lists: `tasks_backup_2026-11-17.md`, `-18`, `-19`. Accepted limits:
[`docs/accepted-limits.md`](./docs/accepted-limits.md). Future work:
[`docs/future-work.md`](./docs/future-work.md).

**State.** One `FieldFrame`, one `FieldSupport`, one active set, one provenance
channel, one clock. 231 engine / 169 renderer / 7 dzog-play tests green.
`--bot` exit 0, 18 spheres, `prov mismatch 0`, medium t **0.06/0.97/0.35**;
`--breach` ceiling
**51**; `--wall` **7.986**; `--mist` form A/B **134,815 px**, p95 **16.33 ms**;
`--water-close` p95 **9.28 ms**, caustic **106,763 px**, A/B **21.31**;
breakout p95 **13.15 ms**. `--look` close glass p95 **41.17 ms** at 1920×1080
(room baseline **35.27 ms**); `--look --performance` **20.52 ms** at 1440×810;
`FrameBudget` holds **16.7 ms** at scale **0.781**. Two structural shadow BVH
rays cost **12.5 ms** of the room frame. Renderer surface: `room.rs` **11,290**
lines, `room.wgsl` **3,565** lines.

**Motto.** One evolving field, many lawful projections: one `FieldFrame`, one
`FieldSupport`, one active set, one provenance channel, one clock. Form, not
magnitude. Memory on the one support, not per-object timers. Composition by
relation, not per-game branches. Identity is provenance, not type. Observed
never upgrades; inference is labelled.

**Order.** Measure and freeze first; split the 41 ms pass; make the support the
shadow authority; then the implicate core (memory, coherence, transitions);
then transport and geometry; then the observed-bundle proofs.

## P0 — 1080p60 foundation (measure, freeze, split, shadows)

The close view is **2.4×** over the 16.7 ms gate. Surface work waits until the
partition is measured.

1. **Frozen reference scene — open.** One small observed-only fixture with a
   fixed camera, one cuttable observed wall, and one leave/return path; no
   scene edits during the refactor. Gate: repeated runs within the declared p95
   noise; a stored base image and p95 baseline; parity comparisons use the
   fixture, not the evolving `demo3d` art.
2. **Pass partition — open.** `--look` reports only total p95. Report primary,
   structural shadow, GI, scatter, caustic, reflection, refraction, and relief
   separately, and time the same work **split vs merged** to measure
   wavefront/register occupancy. Gate: the partition sums to the frame within
   **5%**; the top stage is named; the split-vs-merged delta is reported.
   E1/E2 are ordered by that measurement, not by this list.
3. **E1 — deferred visibility + field resolve — open.** Write the observed
   section once into a slim visibility/surface buffer (position/depth, normal,
   material id, provenance, uv), then run field shading, GI, scatter, caustic,
   reflection, refraction and future memory unfolding in a deferred pass. No
   second BVH, support, or active set. The arithmetic is explicit: even with
   shadows at **0 ms**, the room is **22.77 ms** and the close glass view
   **28.67 ms**, so E2 cannot close the gate alone; E1 must recover the
   occupancy tax of the 3,565-line merged kernel; at the E2 target of **≤4 ms**
   the room is still **~26.8 ms**. Gate: the **combined E1+E2** native
   1920×1080 p95 is **≤16.7 ms**; `prov mismatch 0`; frozen-reference
   parity (mean |d| and px > 3 reported); the split-vs-merged occupancy delta
   is reported. If the profile says the split does not pay, record the loser
   and keep one pass.
4. **E2 — field-accelerated shadows + `Aperture(f32)` — open.** Use the
   hierarchical `FieldSupport` occupancy/aperture grid to skip empty space and
   attenuate fractional apertures in the structural shadow ray; refine to the
   observed BVH only in occupied boundary cells or thin dynamic sections. This
   is the candidate fix for Fold 3 and the Fold 6 gust margin. Gate: shadow
   pass **≤4 ms**; a 50% cell transmits **0.5 ± tol**; `--wall` A/B clean; no
   1 m rectangle; one support/one BVH. Fallback: one structural ray (water
   **0.11/255**, gust **1.6/255** mean).
5. **Sustained fire — open.** Per-piece validity, stable slots and the
   content-addressed generation landed. Gate: 1080p over 1/2/4/8 shots with no
   monotonic p95 growth and **≤16.7 ms** without resolution downscaling.

## Correctness hygiene — form bug, F0, and the remaining folds

1. **Form focus bug — open.** `form.rs:43` computes
   `1.0 / (1.0 + curvature.abs()).clamp(0.25, 2.0)`, so the weight is trapped
   in **[0.5, 1.0]**, the `0.25` bound is unreachable, and higher curvature
   always dims. Replace it with a signed, scale-free weight
   `(1.0 + curvature).clamp(0.25, 2.0)`; add tests that a concentrating
   relation gives **>1** and a diverging relation **<1**; re-run the caustic
   focus and water-normal A/Bs. The unit test gates the helper; the renderer
   A/B gates the image.
2. **F0 — idempotent projection audit — open.** Make every selector explicitly
   a projection: active set, residency, chart weights, support projection,
   provenance join. Tests: `select(select(S)) = select(S)`; chart overlap is
   order/priority independent and weights sum to one; `project_to` twice at the
   same resolution is unchanged. Gate: synthetic three-section overlap; a
   priority permutation cannot move the composed field.
3. **Fold 4 — body identity — open.** Slots key on `(key, occurrence)`; the
   occurrence is an array ordinal. The section should mint the body key (fall vs
   pool); the occurrence stays a safety net. Gate: duplicate-key uniqueness
   test; a tear does not move the other body.
4. **Fold 5 — ground — open.** The terrace floor is a plane and the terrain is a
   heightfield; the relief starts at z=24 and rises under the pool. Make the
   terrace a flattening patch of the one heightfield. Gate: `--outdoor` relief;
   the pool is not lifted; water A/B holds.

Fold 3 (aperture) and Fold 6 (gust margin) are folded into E2; their gates are
measured there, not duplicated here.

## Magical core — memory, coherence, transitions

The core is environmental state and lawful change, not NPC scripting. A world
that resets when the camera leaves is not living. A living world is persistent
heat, wetness, fuel, damage, and stress on the one support, spread by one
transport and surviving streaming. A fully destructible world is
support mutation + load + coherence: the same support change invalidates light,
GI, shafts, and matter, and a disconnected component becomes debris. No new
object types, no per-object timers, no per-game branches. NPC schedules and
quests stay in `field_law`/program; day/night is a source schedule.

The proposal bundles this as one `E3`; keep the relations separate with their
own gates. The prices in the proposal are not gates.

Land order: F2.1/F2.2 (memory substrate) -> F3.2 + F4.2 as one pair (a cut
removes support and the load relation decides collapse) -> F2.3 + F4.1 (living
transitions) -> F3.3 (debris residency). F3.1 can land early; the 2D showcase
uses F2.1 + F4.1.

### F2 — memory (the substrate)

1. **F2.1 — heat + conduction — open.** v1 is a surface thermal residual with
   analytic decay by the material's thermal `tau` and one sparse neighbor
   exchange on the support in the one step, not a render pass (heat conducts;
   no extra raymarch). Heat is the first channel because Breakout, demo3d and
   Q2 all produce impact energy without needing a pool or a combustible volume.
   The residual is `Inferred`; the heat
   A/B carries the field provenance bit and never upgrades `Observed`. Gate: a
   hot cell warms a neighbor; rest decays to tolerance; a heat A/B moves the
   image; p95 inside the active-set budget.
2. **F2.2 — persistence across eviction — open.** Memory lives in a compact
   section store, not only the active set. The store is a persistence
   projection, not a second active set; the one clock decays evicted residuals
   analytically. An evicted page keeps its residual as `Stale`; a revisited
   cell does not reset. Gate: leave and return; the heat/wet residual is the
   same or lawfully decayed; memory under the page budget; no unbounded growth;
   no second active set.
3. **F2.3 — wetness, fuel, stress, damage — open.** Add the next channels one
   at a time. Wetness spreads and evaporates; fuel is consumed; stress feeds
   F3; damage is the existing material state. Gate: water wets a region and
   blocks ignition; fuel burns down; a wet cell dries; each A/B; p95 inside
   budget.

### F3 — coherence (what holds)

1. **F3.1 — one kappa — open.** One measured `kappa` blends the
   representations of the same pattern: projectile wave to rigid; cloth held to
   shard; burning volume to smoke; water sheet to spray. A low kappa is a
   labelled transition, not a new entity. Gate: the three impacts stay on one
   material record; a new `ProjectileBecameDebris` type or per-game branch
   fails.
2. **F3.2 — load and collapse — open.** Build one sparse load/connectivity
   relation on the observed support from material strength and gravity. When a
   cut disconnects a component, `kappa` drops and the component becomes debris
   with `Inferred` provenance. Gate: cut a cantilever; it falls; a column loss
   collapses the span; no script; one material record.
3. **F3.3 — debris residency — open.** Fracture a section into many pieces;
   reuse slots; settle; LOD and evict under the one active set. Memory follows
   the material into debris; a burning fragment stays a source. Settled debris
   is promoted to static support (or a compact residual), not dropped on
   eviction. Rigid fragments are part of this gate. Gate: a wall section breaks
   into N pieces; they settle without tunneling; a burning fragment remains a
   source; settled debris persists; no monotonic p95; slot reuse; provenance.

### F4 — transitions (what happens)

1. **F4.1 — ledger + living transitions — open.** Wire
   `rheo_dzog::event::EventGroupoid` into the demo/diagnostic and renderer
   provenance. Add `Ignite`, `Wet`, `Dry`, `Consume` to the relation set. The
   ledger can land early on existing damage/light; the living transitions follow
   F2.3. A burning cell is a source relation on the existing medium/flow, not a
   `Flame` type or a new plume. Gate: fire spreads along fuel, stops at a wet
   cell, and light/shafts follow; associative composition; no cross-source
   transition; provenance never upgraded.
2. **F4.2 — support mutation — open.** A cut removes support from the observed
   section as a sparse support delta, not a bundle rewrite or a second support;
   the same event updates the BVH, GI, optics, scatter, pages, and the E2
   occupancy/aperture cache. Use the tiered rebuild (§3.5), not a full scene
   rebuild. The delta and debris are `Inferred`; the delta persists across
   eviction, so a revisited page keeps the breach. Gate: cut an observed Q2
   wall, not only a synthetic shell; shadows/GI/shafts update; no stale shadow;
   leave/return keeps the breach; p95 inside budget.

The showcase gates are in *Generality proof*: 2D slice, 3D destructible world,
and 3D living world. They are orthogonal: the 2D slice proves generality; the
destructible world proves support mutation/load/debris; the living world proves
memory spread and persistence.

## Transport and geometry — after the budget

1. **E4 — one boundary-transport operator — open.** Replace the nine `lens_*`
   fields and the `if lens_radius > 0` shape branch with one chart relation:
   entry/exit normal, IOR, `n(λ)` dispersion, Beer–Lambert, finite emitter,
   receiver section, and inverse-Jacobian focus. Replace the fabricated
   `lens_form()` `FormSample` (`caustic.rs:221`) with
   `|det DΦ|^-1 = dA_entry / dA_receiver`, regularized by the finite emitter;
   do not feed a Jacobian through `form::sample`. Gate: no shape-specific
   branch; one chart array; zero dispersion within **1 LSB** of the RGB path;
   the focus brightens at a concentrating emitter and dims when diverging.
2. **Forward-splat reference gate — open.** Bake the sphere-lens forward splat
   (light -> entry -> exit -> receiver) and gate the chart against it, the way
   `reference` gates the water `build`. The bake is the gate, not a second
   runtime pass. Gate: chart vs reference residual reported; one
   `receiver_caustic`.
3. **Energy and colour from the relation — open.** Integrate the finite emitter
   and Beer–Lambert absorption over the in-glass path; `n(λ)` dispersion
   supplies the blue-violet edge. No `focus * gain` substitute. Gate: one white
   source gives a green body, violet rim and one green focus; radiance monotone
   in source intensity.
4. **Receiver measurement, not relocation — open.** Measure chart on/off where
   the physical receiver lands (close view: **5,658 px** / chroma **2,802**).
   Moving the chart to a wall the light does not focus on is a fake receiver.
   Gate: caustic A/B px/chroma in the close view; p95 inside the budget;
   capture.
5. **Retire `caustic_transport` — open.** It reads **0 px** under `--bot`, but it
   is still called in the direct and scatter paths. Delete only after the chart
   covers the close-view receiver (**5,658 px**) and the frozen-reference A/B
   shows no loss. It is not zero-cost.
6. **True displacement — open.** Tessellate the synthetic brick/tile/ceiling
   triangles in place, displace vertices by the same `room_relief` height,
   rebuild face normals and the BVH; keep the page key, UVs, lightmap
   block/UVs, material and provenance. Do not start until E1/E2 hold the budget;
   report the triangle delta. Gate: silhouette A/B against the flat section; the
   wall/floor join shows no crack; `prov mismatch 0`; p95 inside budget.
7. **One consumer of the height relation — open.** Once a section is
   tessellated, the shader normal/cavity must not re-apply the same relief on
   that geometry. Keep it only where geometry is not displaced (dynamic,
   un-tessellated). Gate: an A/B with no double relief and no lost cavity where
   the geometry is now real.
8. **Recorded loser — do not retry unchanged.** The per-ray displaced hit
   produced edge artifacts at the wall/floor joins. It is depth, not a
   silhouette, and it fights the section boundary. Reopen only with a solution
   to the boundary discontinuity.

## Generality proof — beyond the archery range

Every milestone is validated on at least one observed bundle, not only the
synthetic room.

1. **2D observed showcase — open.** Breakout or Pac-Man with F2.1 heat + F4.1
   ledger; proves generality and provenance honesty on observed game law with no
   per-game branch. A 2D slice has a dormant global GI stratum and no 3D
   shafts/apertures, so it is the first gate, not the 3D proof. Gate: one field,
   one support, no per-game branch, `prov mismatch 0`; p95 inside budget;
   MP4 in `out/`.
2. **3D destructible world — open.** First on the frozen 3D reference scene at
   1080p60, then on the observed **Q2 BSP** level. One unscripted chain: cut ->
   load -> collapse -> debris -> simultaneous support/aperture/shadow/GI/shaft/
   provenance change, with a heat residual; leave/return keeps the breach.
   Gate: one composed sequence, no per-game branch, no null-control gain,
   `prov mismatch 0`, p95 **≤16.7 ms** on the frozen scene; MP4 in `out/`.
3. **3D living world — open.** First on the frozen 3D reference scene, then on
   Q2 BSP. Fire spreads along fuel, water wets and extinguishes, heat/smoke
   persists, light/shafts follow; a moving sun/torch exercises the source
   stream; leave and return and the residual is still there. Gate: spread,
   extinguish, persistence across eviction, `prov mismatch 0`, p95 **≤16.7 ms**
   on the frozen scene; MP4 in `out/`.
4. **Second game family — open.** Doom corridor or Pac-Man slice, no per-game
   branch, after the Q2 proof.
5. **F5 — space-time harmony audit — open.** One frame, one clock, one support,
   one active set; views are projections; pages/charts/portals are sections and
   overlaps; memory persists across eviction as `Stale`; support mutation
   invalidates transport. Gate: camera fly-through and page/chart/portal
   transitions with no second frame/clock; leave/return preserves memory;
   labels stay `Stale`/`Unknown` honestly.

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
3. **Contact-local tear (P2).** Sub-cell failure samples at the contact; the
   round hole without the 48x40 cost.
4. **Terrain LOD (P2).** Heightfield/material bands.
5. **Conditional:** shadow slots beyond four, GI seeding for sub-probe
   emitters. Rigid fragments are now part of F3.3.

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

The form law is **degree-0 amplitude invariance**: a response operator is
unchanged by a uniform scaling of its relation's amplitude. Each stratum
projects its native normalized operator: scalar fields use `form::sample`
(curvature/gradient); refractive transport uses the inverse ray-bundle Jacobian
`|det DΦ|^-1`; the GI cascade uses relative spectral contraction. Do not force a
Jacobian or a spectral contraction through `form::sample`; that is a category
error, not a stronger unification. A display gain is not a form; a new pass is
not a form.
