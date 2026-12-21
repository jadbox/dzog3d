# Tasks — dzog3d

> Fresh task list started **2026-12-21**.
>
> **Last archive:** [`docs/tasks-archive-2026-12-21b.md`](docs/tasks-archive-2026-12-21b.md) (`demo3d` Active Information, optics, cloth rip, and `MasonryBay` baseline results).
> Earlier archives:
> - [`docs/tasks-archive-2026-12-21.md`](docs/tasks-archive-2026-12-21.md) (3,930 lines — Holomovement v2 / E1–E4k checkpoint)
> - [`docs/tasks-archive-2026-12-19.md`](docs/tasks-archive-2026-12-19.md)
> - [`docs/tasks-archive-2026-12-17.md`](docs/tasks-archive-2026-12-17.md)
> - [`docs/tasks-archive-2026-12-13.md`](docs/tasks-archive-2026-12-13.md)
>
> Design truth: [`docs/whitepaper.md`](docs/whitepaper.md). Theory source: [`../The_Undivided_universe.md`](../The_Undivided_universe.md).

## Vision
**One undivided unfolding/enfolding field fabric.** Every surface, prop, door, wall, and medium in the level shares one lifecycle — **Enfolded (static, zero dynamic cost) ⇄ Unfolded (active motion / transformation) → Re-enfolded (new rest state + compact residual delta)** — with zero visual seams, zero special-case "interactive/destructible" patches, and zero per-object engines.

---

## Phase 1 — Enfold / Unfold Lifecycle, Rich Level Detail & Dynamic Activation *(current focus)*

Goal: prove visually and numerically that rich, sculpted levels stay zero-cost while enfolded, unfold seamlessly to animate (starting with the door and props), update light/physics/sound together, and re-enfold cleanly back to `unfolded = 0`.

- [x] **P1.1 — Document the Enfold / Unfold law in `docs/whitepaper.md`** *(2026-12-21)*
  - Added the `Enfolded ⇄ Unfolded → Re-enfolded` lifecycle law, transition invariants (0 px wake-up seam via `corner0.w = 2.0`, amortized re-enfoldment, compact `ResidualStore` seeds for re-unfolding), and `FieldSupport` column wake-up dependencies to `docs/whitepaper.md`.
- [x] **P1.2 — Zero-seam rest-anchored shading (`crates/rheo-dzog-render/src/room.wgsl`)** *(2026-12-21)*
  - Encoded rest-space vertex coordinates in `ObservedTriangle::corner_normals` when `corner0.w == 2.0` (`0.0` flat, `1.0` smoothed normals) — **0 extra bytes** in `ObservedTriangle` or `struct Hit`.
  - Recorded 1-based `hit.panel` triangle index in `trace_observed_leaf`, `trace_observed_arch`, `primary_ray`, and `mask_ray`; `evaluate_micro_surface` interpolates `(p_rest, n_rest)` via barycentrics and passes them to `material_pattern_color()` while keeping world `(p, n)` for lighting/shadows.
  - Wired `MasonryBay` through an exact `PanelKind::Brick` synthetic material slot (`form.scale = 0.0` → `BRICK_PITCH = 0.44`), flush front face (`BAY_CENTER_Z = 20.07` → `z_front = 19.96`), and `MORTAR_GAP = 0.0`.
  - **Verified:** `out/1424_demo3d_rest_anchored_seam0_12s.mp4` (`1.9 MB`, 12 s, AV1 Main `1280×720`); before/at/after frames inspected in `/tmp/opencode/dbg1424/brick_seam0.png` — **unbroken bay is completely indistinguishable from the static brick wall** before impact, and tumbling bricks retain their exact original clay/mortar/mottle/dust with zero swimming.
- [x] **P1.3 — Unified `Enfolded ⇄ Unfolded` state & telemetry (`crates/dzog-play/src/demo3d/unfold.rs`, `showcase.rs`, `window.rs`)** *(2026-12-21)*
  - Added `FoldState` / `UnfoldHandle` (`wake()`, `tick(active, dt) -> bool` returning `true` on re-enfold) and `UnfoldTelemetry`, shared by both `ArticulatedDoor` and `MasonryBay`.
  - Added live compact HUD pill (`UNFOLDED N · REFOLDS M`) beneath the FPS badge via `hud_screen_layers_with_unfold()` (emerald-cyan while active, calm amber when `0`).
  - **Verified:** unit test `unfold::tests::lifecycle_unfolds_on_wake_and_refolds_after_idle_delay` passed; video HUD visibly tracks `0/0 → 1/0 → 0/1 → 1/1 → 0/2`.
- [x] **P1.4 — Dynamic activation: articulated door opening (`crates/dzog-play/src/demo3d/door.rs`, `scene.rs`)** *(2026-12-21)*
  - Added rich double paneled oak doors in `PORTAL_MIN..PORTAL_MAX` (`[4.8..7.2, 0.0..2.8, 20.0]`) with molded frame/architrave, raised stiles/rails, recessed beveled panels, forged iron strap hinges, and brass lever handles.
  - Rest-anchored (`corner0.w == 2.0`), cached while `Enfolded` (zero CPU rebuild at rest), spring-damped inward swing on `T` (or `nudge()`), zero `self.complex = None` wipe, continuous `portals[0].openness` & `FieldSupport` sync.
  - **Verified:** `door::tests::door_unfolds_on_toggle_opens_smoothly_and_refolds_at_rest` passed; `out/1425_demo3d_enfold_door_unfold_12s.mp4` (`1.7 MB`, 12 s, AV1 Main `1280×720`) + `/tmp/opencode/dbg1425/{story_3x3,door_heroes}.png` inspected — golden chamber light sweeps cleanly as doors swing open and re-enfold.
  - *Polish note for P1.5:* populate `uv0..2` on door boxes so `table_wood_section` oak grain renders crisply across stiles/panels.
- [ ] **P1.5 — Rich enfolded level detail & prop wake-up**
  - Enrich the `demo3d` hall using compact templates/recipes (zero extra per-frame cost when idle): molded arch/doorframe, paneled door with frame & handle, wall pilasters/cornice/baseboard molding, detailed workbench/table joinery, stacked props (crates/cups/lamp) resting on the table via `FieldSupport`.
  - Test cascading wake-up: nudge/open/bump a support prop → items resting in the `FieldSupport` column above unfold, settle, and re-enfold cleanly.
  - Persist altered rest states as compact `ResidualStore` deltas (door angle, displaced prop transforms) so leave/return preserves the world.
- [ ] **P1.6 — Phase 1 Showcase Demo & Video (`out/1424_*.mp4`)**
  - Record a crisp, warm-lit 1080p/720p AV1 MP4 showcasing the *Undivided Universe* lifecycle:
    1. Richly detailed room at rest (`unfolded = 0`, 60+ FPS).
    2. `Space` Active Information mode subtly highlighting enfolded (calm) vs. unfolded (live glowing) field regions — zero clutter.
    3. Door unfolds smoothly (light spills across the room, shadows sweep, sound/acoustics update), then re-enfolds back to `unfolded = 0`.
    4. Props wake via cascading `FieldSupport` and settle back to `unfolded = 0`.
  - Verify `demo3d --fixture` stays **0 px / 0 chroma** and interactive window holds high FPS.

---

## Phase 2 — *Red Faction*–Style Multi-Material Destruction *(after Phase 1)*

Goal: apply the exact same `Enfolded ⇄ Unfolded → Re-enfolded` lifecycle to **every material and object in the level** — visually and structurally uniform, zero pre-cut bays, massive visual detail at flat FPS.

- [ ] **P2.1 — Lazy whole-level region carving**
  - Retire the hard-coded `MasonryBay` wall cutout. Any static `Panel` / `HolonRegion` (all walls, ceilings, floors, pillars, furniture, doors) lazily carves only the impacted sub-region and unfolds matching local holons using the exact same `hit.synth` + `p_rest`.
  - **Gate:** Pre-impact A/B = **0 px**; shooting 3 arbitrary locations across different walls/pillars breaches each cleanly with zero signposting.
- [ ] **P2.2 — Implicate fracture wave & closed-form GPU debris (`fracture_wave.wgsl`)**
  - Store compact `WaveSeed { origin, dir, energy, material_id, t0, seed }` (~64 B/impact).
  - Separate GPU compute pass evaluates macro/meso shard transforms `(pos, quat)` closed-form from `(WaveSeed, clock_t, k)` into `SectionTable` instanced templates — zero CPU integration loops.
  - Benchmark `1920×1080` FPS at **100 / 2,000 / 8,000** active shards.
- [ ] **P2.3 — Multi-material cleavage law (data-driven via `MaterialSection`)**
  - **Brick / Stone (`BRICK`, `TILE`)**: running-bond/block prisms aligned to shader pitch; anisotropic bed-joint wave; cleaved half-bricks.
  - **Concrete (`CONCRETE`)**: Voronoi/radial jagged chunks + spall cone on exit face.
  - **Wood (`WOOD`)**: anisotropic grain-aligned splinters & snapped planks.
  - **Drywall / Plaster**: low-energy punch-through hole matching projectile cross-section + chalk flakes.
  - **Fabric (`WEAVE`)**: existing `Shell` membrane bills & jagged slit tears.
  - **Metal (`CORRUGATED` / `metallic`)**: ductile plastic dent + bending petals under extreme impulse.
  - **Glass (`transmission > 0`)**: radial/concentric spiderweb shards with caustic flashes.
- [ ] **P2.4 — Fresh-cut interior material law & O(1) volumetric dust**
  - One `exterior` vs. `fresh_cut` bit switches exposed fracture faces to raw clay / aggregate / wood fiber / gypsum from the same `MaterialSection`.
  - Stamp fine mortar dust, chalk plume, and sawdust directly into tight local `local_scatter` AABBs (O(1) in mote count, zero opaque floating spheres).
- [ ] **P2.5 — Structural support collapse (*Red Faction* cascades)**
  - Coarse `ground_anchors` connectivity flood-fill over wall/pillar regions; undermining a pillar or cutting a wall strip detaches unsupported upper spans, unfolding them into cascading falling/shattering rubble.
- [ ] **P2.6 — Bounded sedimentation & re-unfolding rubble**
  - Cap active dynamic holon ring buffer; settled rubble re-enfolds into static `HolonComplex` / `FieldSupport` (walkable, shadows/GI-active) while keeping compact `(template_id, pose, rest_p, material_id)` records in `ResidualStore` so shooting settled rubble unfolds it again.
  - **Gate:** Destruction #50 runs at the same FPS as destruction #1.
- [ ] **P2.7 — Phase 2 Showcase Demo & Video**
  - Multi-material destruction showcase: blast through brick, splinter wood, punch drywall, dent metal, shatter glass, rip cloth, collapse a load-bearing pillar — all driven by one projected field, ending with the room re-enfolded at high FPS.

---

## Parked / Baseline Debt
- [ ] Fix pre-existing `HEAD` failure in `target/fast/demo3d --bot` (`GI cascade changed only 0 pixels`).
- [ ] Resume/prioritize open HV2 / real-video reconstruction items from [`docs/tasks-archive-2026-12-21.md`](docs/tasks-archive-2026-12-21.md) as needed (Q2 chroma regression from `3991eb9d`, G3 paired observed counterfactuals, HM5–HM8 debt).
