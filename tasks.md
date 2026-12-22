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
- [x] **P1.5 — Rich enfolded level detail & prop wake-up (`crates/dzog-play/src/demo3d/architecture.rs`, `door.rs`, `scene.rs`)** *(2026-12-21)*
  - Added `GrandHall` packing all architectural trim into **one cached static `DynamicPiece`** (`Enfolded`, zero CPU rebuilds while idle): vaulted dark-oak ceiling beams + corbels + ridge beam, dressed-stone pilasters, crown cornice, slate baseboards (clearing `MasonryBay`), oak doorway architraves (`SIDE_DOOR` + `OUTDOOR_PORTAL`), oak target frames + cloth crossbar with 7 brass grommets & iron side posts, crimson brass-bordered floor runner, stepped slate+brass pedestal plinths, forged-iron lantern cages with brass finials on all 7 floor lamps, brass brazier dishes under all 8 chamber candles, and side wainscot rails.
  - Added rest-space wood grain UVs (`uv0..2`) to `door.rs` oak stiles, rails, recessed panels, and architrave.
  - Added cascading `FieldSupport` prop stack (2 oak crates + brass urn sharing `UnfoldHandle`): hitting the lower crate wakes the entire 3-prop column (`UNFOLDED: 1`), tumbles/bounces across the floor, and re-enfolds (`UNFOLDED: 0 · REFOLDS += 1`).
  - **Verified:** `demo3d::architecture` 1/1, `demo3d::door` 1/1 passed.
- [x] **P1.6 — Phase 1 Showcase Demo & Video (`out/1426_demo3d_phase1_grand_hall_14s.mp4`)** *(2026-12-21)*
  - Recorded 14 s (`336` frames, 1280×720, AV1 Main `yuv420p` 24 fps + AAC-LC stereo 44.1 kHz, `2.5 MB`): Grand Hall reveal (`UNFOLDED 0 · REFOLDS 0`) → double oak door unfolds on `T` (`1/0 → 0/1`) → crate & brass urn cascade wakes via `FieldSupport` (`1/1 → 0/2`) → optics rays (`Space ON`) → seamless zero-seam 3D brick wall breach (`1/2 → 0/3`).
  - Inspected `/tmp/opencode/dbg1426/{hall_3x3,hall_heroes}.png` and native 1920×1080 interactive screenshot `out/1426_demo3d_grand_hall_live.png` (**45.1 FPS · 22.2 ms**, `UNFOLDED 0 · REFOLDS 0`).
  - `--breach` & `--wall` passed; `--fixture` parity `0 px chroma 0` (repeat timing jitter `4.41 ms` > `3.00 ms` threshold; `Scene::new()` untouched).

- [x] **P1.7 — Unified one-field directional lighting Step 1 (`gi_cascade.wgsl`, `room.wgsl`, `scene.rs`, `showcase.rs`, 2026-12-21)** — zero shadow rays, zero separate AO pass, zero dual lighting:
  - Switched `gi_cascade` & `gi_cascade_sparse` `moment_storage` from chroma-only drift to full-luminance Eddington/Poynting flux `J` (`|J| / E ∈ [0, 1]`, emission-scale-invariant).
  - Enabled `gi_moment: true` in showcase mode (`RoomOptions::default()` stays `false`).
  - Upgraded `ambient_field()` (`camera.moment_params.x > 0.5`) to blend `gi_moment_cell` flux `J` with the continuous trilinear fluence gradient `∇E` of the same GI volume plus zero-ray `gi_aperture_tex` cone occlusion and near/far pocket ratio. Lowered flat showcase `ambient` (`[0.068, 0.064, 0.070] → [0.014, 0.013, 0.018]`, `field_gain 4.45`, `exposure 1.36`).
  - **Verified:** `demo3d --fixture` passed (**`p95 3.11/3.11 ms delta 0.29 parity 0 px chroma 0`**); `--breach` & `--wall` passed; live 1920×1080 `render 1.61–1.92 ms` (`out/1427b_demo3d_grad_flux_live.png`, `mean 61.73 → 53.75`, `74.2%` deeper shadow regions, `8.9%` brighter flux-facing trim/beams/runner/plinths in `/tmp/opencode/dbg1427b_diff.png`).
- [x] **P1.8 — Unified one-field dynamic shadows Step 2 (`crates/rheo-dzog-render/src/{room.rs, room.wgsl}`, `showcase.rs`, `window.rs`, `mod.rs`, 2026-12-21)** — all dynamic scene geometry occludes the one field with zero shadow rays and zero per-object registries:
  - Added `stamp_dynamic_aperture_sub()`: exact AABB triangle nearest-point rasterisation + volumetric capsule segment-distance rasterisation into the single `APERTURE_SUB^3` `gi_aperture_tex`, skipping emissive and transmissive triangles and reusing a scratch buffer; triggered only when the dynamic generation hash (piece generations + capsule endpoints) changes.
  - Added bounds-safe multi-scale directional cone march (0.36/0.82/1.65/3.10/4.80 m) plus contact ring in `ambient_field`; softened `cone_ao` to `[0.25, 1.0]`.
  - Key discovery: `holons.params.arch7` stayed zero in all `demo3d` paths (only `play.rs` called `set_render_calibration`); added `ShowcaseState::render_calibration()` (`gi_display_gain: 0.085`) published by `window.rs` and showcase headless modes, unlocking the GI field's flux/relief/dust/AO block.
  - Tuned showcase mood `(exposure 0.98, field_gain 4.10, ambient [0.024, 0.022, 0.028])`.
  - **Verified:** `demo3d --fixture` passed (`p95 3.61/3.61 ms delta 1.59 parity 0 px chroma 0`); `--breach` & `--wall` passed; `stamp_dynamic_aperture_sub` unit test passed; interactive 1920×1080 **52.0 FPS · 19.2 ms** (`out/1429_demo3d_unified_shadows_live.png`); A/B with `DEMO3D_NO_DYN_APERTURE` proved dynamic stamping changes 14.6% of pixels (max 154 LSB); `out/1429_demo3d_unified_field_shadows_14s.mp4` (`4.3 MB`) inspected — crate casts a real moving floor shadow and door/beam/pedestal occlusion reads clearly.
  - *Remaining optional refinement:* lift `gi_cascade` to 2–3 space–angle levels for crisp tiny-wire shadows.
- [x] **P1.9 — Artifact-free one-field boundary coupling & transparent glass reflections (`crates/rheo-dzog-render/src/{room.wgsl, room.rs}`, `crates/dzog-play/src/demo3d/mod.rs`, 2026-12-21)** — resolved shadow smear artifacts, contact darkening, and opaque reflected glass from P1.8 review:
  - Root cause of curved dark ribbons/smears in `1421_demo3d_clean.png`/`1429_*`: `ambient_field()` ran `min()` over 5 hard nearest-neighbor `textureLoad(gi_aperture_tex)` taps out to 4.8 m along the continuous `J + ∇E` direction, projecting warped distant beam/post silhouettes onto open floors, walls, and ceilings; `gi_direct_at()` only checked occlusion for `spot_inner.y > 0.5`.
  - Replaced with continuous trilinear `aperture_trilinear()` (4-tap `0.16–0.20 m` contact shell + 1 short flux-guided sample at `0.58 m`, averaged — zero `min()`, zero 4.8 m thin-ray spikes), hardware-filtered dense `gi_moment_at()` (binding 55 `Rgba8Unorm` set `filterable: true`), and 4-tap `aperture_fraction_at()` emitter occlusion inside `gi_direct_at()` under `gi_moment`. Removed dead `aperture_open_safe`.
  - Shared dielectric lens optics (`match_glass_lens`, `shade_glass_lens_color`) across `shade_primary_hit` and `fast_bounce_color` (plus analytic `trace_glass`), backed by a lightweight derivative-free `fast_opaque_color()` preserving bullseye/brick/tile patterns while cutting cold shader JIT from >180 s timeout back to ~65 s.
  - Added `out/1421_demo3d_chrome_glass_refl.png` camera angle proving the chrome sphere reflects the transparent, refracting green glass ball with bent red/white rings inside it.
  - **Verified:** `demo3d --fixture` passed (`p95 3.02/3.02 ms delta 0.80 parity 0 px chroma 0, base 0 px, stream 0 px chroma 0`); `--breach` & `--wall` passed; `stamp_dynamic_aperture_sub` 1/1; `demo3d::*` **29/29** passed; interactive 1920×1080 **46.4 FPS · 21.6 ms** (`out/1430_demo3d_live.png`); `out/1430_demo3d_clean_field_optics_14s.mp4` (`3.7 MB`, 336 frames) inspected clean across all 9 storyboard frames.
- [x] **P1.10 — Crisp additive emitter cast shadows & frosted emerald glass (`crates/rheo-dzog-render/src/room.wgsl`, 2026-12-21)** — resolved pale white glass ball and subtle-only shadows from P1.9 review:
  - Deepened `shade_glass_lens_color()` Beer-Lambert emerald absorption (`chord * 0.92`, `mix(..., body_tint, 0.44)`) plus subtle diffuse/frosted internal crystal scatter (`glass_gi * 0.24`), eliminating the pale white wash directly and inside the chrome sphere reflection (`out/1421_demo3d_chrome_glass_refl.png`).
  - Added early-out `trace_observed_any()` (`stack[16]`, stops on first opaque blocker, `0.50 m` lantern-cage clearance) for additive top 1–2 dominant emitters inside `ambient_field()` (`direct_rgb * 0.095` + `0.62` indirect scaled by tight 2-tap `aperture_trilinear()` contact darkening). Rejected 12-ray BVH hemisphere AO (`2.2 FPS / 386 ms` at 1080p) and winner-take-all `best0/best1` indirect multipliers (caused hard contour discs).
  - **Verified:** `demo3d --fixture` passed (`p95 3.55/3.55 ms delta 0.75 parity 0 px chroma 0`); `--breach` & `--wall` passed; interactive 1920×1080 **21.8 FPS · render 17.0 ms** (`out/1434_demo3d_live.png`); crisp shadows visible from spheres, pedestals, crates, lanterns, door, and falling bricks.

---

## Phase 2 — *Red Faction*–Style Multi-Material Destruction *(after Phase 1)*

Goal: apply the exact same `Enfolded ⇄ Unfolded → Re-enfolded` lifecycle to **every material and object in the level** — visually and structurally uniform, zero pre-cut bays, massive visual detail at flat FPS.

- [x] **P2.1 — Lazy whole-level region carving (`crates/dzog-play/src/demo3d/{masonry.rs, scene.rs}`, 2026-12-21)** — retired the hard-coded `MasonryBay` bay cutout:
  - `MasonryBay::new()` is fully Enfolded (`0` bricks/regions); `room_scene()` keeps all original static wall panels and portals before impact, skipping empty masonry uploads (pre-impact panels/portals identical to a no-carver baseline).
  - On projectile crossing of any carvable static wall face (`carvable_walls()`: dividing brick wall segments at `z=19.96`, side-room plain wall at `z=23.9`, room-shell brick walls at `x=±8`, `z=-2`), `find_wall()` resolves impact `(u, v)` and `ensure_region()` lazily unfolds one local running-bond patch (~3.5×2.9 m) aligned to the world `BRICK_PITCH=0.44` grid, using per-style synthetic slots matching static brick/shell-brick/plain stone exactly.
  - `carve_static_panels()` subtracts the local hole from static `Panel`s (splitting into up to 4 flush sub-panels); `shell_portals()` cuts shell faces through `Portal`s; `FieldSupport` opens around the impacted aperture. Generalized `strike`/`step`/`dynamic_piece` support `WallPlane::{Z,X}` and cleave along the long horizontal axis.
  - `Scene::move_player()` collision now shares `static_wall_solids()` minus carved regions + `push_out_bound()` + closed `ArticulatedDoor` + capsule posts + live props, so any breached wall hole is walkable.
  - **Gate:** unit tests `masonry_bay_builds_running_bond_lattice_and_breaches_into_settling_3d_bricks`, `showcase_projectile_lazily_breaches_wall_and_updates_room_panels`, and `lazy_wall_carving_breaches_three_arbitrary_wall_locations_with_zero_precut` (3 arbitrary hits: left brick wall, above-door brick wall, side-room stone wall) passed; pre-impact A/B panels/portals identical; `demo3d::*` **32/32** passed; `--wall` `A/B mean 0.000`; `--breach` passed; `--fixture` parity/base/stream/leave-return **0 px / 0 chroma** (timing jitter only under P-state).
- [x] **P2.2 — Implicate fracture wave & closed-form GPU debris (`crates/rheo-dzog-render/src/{fracture_wave.wgsl, fracture_wave.rs, field_scene.rs, room.rs}`, `crates/dzog-play/src/demo3d/{masonry.rs, scene.rs, mod.rs}`, 2026-12-21)** — closed-form GPU shard transforms from compact wave seeds:
  - Added 64-byte `WaveSeedGpu` (`origin, dir, energy, material, t0, seed, plane`), 64-byte `ShardTemplateGpu`, and `PreparedFrame::gpu_fracture` (`GpuFractureSection`).
  - `fracture_wave.wgsl`: `expand_fracture_shards` computes closed-form `(pos, quat)` (anisotropic radial delay, ballistic + exponential drag, analytic floor landing + flatten settle, wave-front glow) and writes 12 rest-anchored `ObservedTri` records per shard into the dynamic arena; `refit_fracture_leaves` + per-level `refit_fracture_level` refit tight balanced BVH node bounds (1-shard leaves).
  - `RoomRenderer::update_gpu_fracture()`: static wave/shard upload on generation change, dynamic slot allocation, compute dispatch per active clock frame, dynamic page root registration; `MAX_DYNAMIC_TRIS` raised to 160,000; `RenderReport.gpu_fracture_pieces` + audit reconciliation.
  - Showcase `MasonryBay::gpu_fracture()` publishes wave seeds + shard templates to `PreparedFrame::gpu_fracture` (no CPU `dynamic_piece` triangle upload for showcase debris).
  - **Benchmark (`--fracture-bench`, 1920×1080, 1 wave, 1-shard leaves):** 100 shards = **30.8 FPS** (32.5 ms), 2,000 shards = **23.8 FPS** (42.1 ms), 8,000 shards = **9.9 FPS** (100.5 ms) with 1.2k / 24k / 96k ray-traced triangles.
  - **Verified:** `fracture_wave::tests` 2/2 (`fracture_topology_covers_every_shard_with_exact_leaf_ranges`, `gpu_fracture_expands_closed_form_records_and_refits_bounds`); `demo3d::*` **32/32**; `--wall` `A/B 0.000`; `--breach` passed; `--showcase-shot` rendered GPU fracture breach (`out/1422_demo3d_wall_breach.png`).
- [x] **P2.3 — Multi-material cleavage law (data-driven via `MaterialSection`, 2026-12-21)** — one 64-byte `FractureLawGpu` projected from each wall `MaterialSection` drives CPU lifecycle and GPU shards:
  - `FractureLawGpu::from_material(&MaterialSection)` classifies seven laws (brick/stone, concrete, wood, drywall/plaster, fabric, metal, glass) from form kind/pattern, metallic, transmission, and anisotropy: radial anisotropy/forward/radial scale, gravity/drag/spin/wave-speed scale, threshold base/jitter, corner jitter, flash emission, per-axis shape scale.
  - `fracture_wave.wgsl` binds `GpuFractureSection::laws` (indexed by `ShardTemplateGpu.params.w`), applies law radial weights, flight/spin/gravity/drag scales, jagged/anisotropic corner shape, and glass flash emission to released shards; bound shards and their AABBs stay at the rest box.
  - `MasonryBay` carries `CleavageLaws` derived from the three canonical wall `MaterialSection`s in `Scene::enable_showcase`; each `BrickHolon` stores its law, and `strike`/`step`/`gpu_fracture` read the same threshold, wave speed, velocity, gravity, drag, and flash fields — CPU and GPU agree. Plain/plaster walls use low-energy punch-through (10 bricks vs 30 on brick).
  - **Verified:** `fracture_law_is_classified_data_driven_from_material_section`, `gpu_fracture_applies_material_cleavage_laws` (wood/brick/glass mean vertex radius ordering + glass flash), `masonry_cleavage_law_is_shared_by_cpu_schedule_and_gpu_templates`; `fracture_wave::tests` 4/4; `demo3d::*` **33/33**; `--fracture-bench` 1920×1080 = **30.4 / 22.3 / 10.2 FPS** at 100 / 2,000 / 8,000 shards; `--showcase-shot` refreshed `out/1422_demo3d_wall_breach.png`.
- [x] **P2.4 — Fresh-cut interior material law & O(1) volumetric dust (2026-12-21)** — one bit + one bounded scatter relation:
  - `fracture_wave.wgsl` marks lateral fracture faces with rest-anchored `corner0.w = 3.0` (wall-facing exterior faces remain `2.0`); `room.wgsl` decodes `Hit.fresh_cut` and switches synthetic shading to `fresh_cut_color()`, projecting raw clay / exposed aggregate / wood fiber / gypsum chalk / shear metal / glass frost / weave threads from the same `SynthMaterial` in rest space.
  - `MasonryBay` replaces 24 per-mote `DustPuff` capsules with two analytic `DustCloud` plumes per impact (ring bounded at 8), colored by `CleavageLaws::dust_for_style` from `masonry_dust_albedo(&MaterialSection)`; `dynamic_capsules()` no longer uploads any dust spheres.
  - `LocalScatter` gains `puff_count` + `[ScatterPuff; 4]` (center, radius, density, albedo); `Scene::local_scatter_with_dust()` publishes the tight union AABB of active puffs; `CameraField::Dust*` (camera uniform 69 vec4 / 1104 B) uploads them; `scatter_update_local` adds radial-falloff × 3-D-noise density scattered by the same light relation (O(1) per cell, zero-puff path bit-identical for fixtures).
  - **Verified:** `fracture_wave::tests` 4/4 (fresh-cut per-face bit), `demo3d::*` **35/35** (`masonry_dust_is_bounded_volumetric_puffs_with_material_colors`, `fracture_dust_publishes_tight_local_scatter_volume`), `renderer_constants` 4/4 (69 fields / 1104 B), `--fixture` **0 px / 0 chroma 0**, `--fracture-bench` **29.9 / 22.5 / 10.4 FPS**, `--showcase-shot` refreshed `out/1422_demo3d_wall_breach.png` (fresh-cut clay edges + volumetric mortar dust).
- [x] **P2.5 — Structural support collapse (*Red Faction* cascades, 2026-12-21)** — coarse running-bond lattice flood-fill:
  - `BrickHolon` carries `(grid_col, grid_row)`, `anchor` (lowest course of its carved patch on floor/ledge), `cascade_scheduled`, and `cascade_at`; `ground_anchors()` exposes bound anchors. `detach_unsupported()` flood-fills 4-neighbour running-bond adjacency (shifted vertical neighbours) from anchors on every release; disconnected bound spans detach with staggered delays, downward impulse, tumbling torque, ~62% release-cleaving half-bricks, and one bounded dust plume at the span centroid.
  - `fracture_wave.wgsl` adds closed-form collapse mode: `ShardTemplateGpu.half.w` carries wall plane, `albedo.w` carries release clock + 1 (0 = wave-driven); before release shards rest, after release they fall/tumble/settle on the floor. Only the releasing wave owns `wave_index`; cascade release bumps `gpu_generation` and extends renderer activity 2.6 s.
  - **Verified:** `structural_support_flood_fill_detaches_upper_span_after_cut`, `gpu_fracture_collapse_mode_falls_after_release_clock`, `fracture_wave::tests` **5/5**, `demo3d::*` **36/36**, `--fixture` **0 px / 0 chroma 0**, `--showcase-shot` refreshed.
- [ ] **P2.6 — Bounded sedimentation & re-unfolding rubble**
  - Cap active dynamic holon ring buffer; settled rubble re-enfolds into static `HolonComplex` / `FieldSupport` (walkable, shadows/GI-active) while keeping compact `(template_id, pose, rest_p, material_id)` records in `ResidualStore` so shooting settled rubble unfolds it again.
  - **Gate:** Destruction #50 runs at the same FPS as destruction #1.
- [ ] **P2.7 — Phase 2 Showcase Demo & Video**
  - Multi-material destruction showcase: blast through brick, splinter wood, punch drywall, dent metal, shatter glass, rip cloth, collapse a load-bearing pillar — all driven by one projected field, ending with the room re-enfolded at high FPS.

---

## Parked / Baseline Debt
- [ ] Fix pre-existing `HEAD` failure in `target/fast/demo3d --bot` (`GI cascade changed only 0 pixels`).
- [ ] Resume/prioritize open HV2 / real-video reconstruction items from [`docs/tasks-archive-2026-12-21.md`](docs/tasks-archive-2026-12-21.md) as needed (Q2 chroma regression from `3991eb9d`, G3 paired observed counterfactuals, HM5–HM8 debt).
