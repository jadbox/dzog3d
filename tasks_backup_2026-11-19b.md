# Tasks

Fresh list, 2026-11-19. The previous ladder and its evidence are archived in
[`tasks_backup_2026-11-19.md`](./tasks_backup_2026-11-19.md). Accepted limits:
[`docs/accepted-limits.md`](./docs/accepted-limits.md). Future work:
[`docs/future-work.md`](./docs/future-work.md).

**State:** demo3d and breakout certified for the stage. Tenure green:
`Boundary::Rigid` + `clamp_frame`; the wood hole `(10,2,3)` persists, the second
shot hits the back brick wall; `--breach`, `--wall`, `--bot` exit 0. 231 engine /
169 renderer / 7 dzog-play tests; seven-fold ladder landed; one FieldFrame, one
FieldSupport, one active set, one provenance.

**Look (2026-11-19).** One filmic display curve (ACES fit) replaces
`x / (1 + x)`; exposure is a camera parameter (0.75 room, 0.4 exterior, 0.65
waterfall). Every non-metal boundary gets one GGX specular lobe: roughness is
the material record, or the tile/brick normal relation (floor 0.6 satin, brick
0.8); the lobe is added after albedo, not tinted by it. The floor is not a
mirror. **Green glass:** the visible ball is the observed transmissive sphere.
`observed_glass` now mixes a green body (the material base) and a blue-violet
grazing rim with the transmitted room, so it stays see-through but holds the
green. The `Sphere` section remains the optics/caustic relation (transmission
`0.60`, absorption `[2.2, 0.02, 0.80]`, IOR `1.42`). Capture
`out/demo3d_marble.png`. **Surface relief:** the brick/tile/ceiling height relation is evaluated
at the hit; its normalized gradient tilts the normal and its low cells darken
the crevice. There is no tessellation pass; the observed section resolves the
relief at pixel resolution. `RoomOptions.surface_relief` is the A/B.
Evidence: `--look` glass close 1920x1080 p95 **37.87 ms**;
`--look --performance` 1440x810 p95 **20.52 ms**; `--bot` 18 spheres,
prov mismatch 0, medium t **0.06/0.97/0.35**; `--mist` form A/B **134,815 px**
p95 **16.33 ms**; `--outdoor` dust A/B **121,458 px** p95 **19.09 ms**;
`--water-close` p95 **9.30 ms**, A/B **10.35**; `--wall` **7.986**; `--breach`
ceiling **51**; breakout p95 **13.15 ms**. Captures `out/demo3d_room.png`,
`out/demo3d_marble.png`, `out/demo3d_room_norelief.png`,
`out/demo3d_room_performance.png`.

**True displacement (next).** Superseded by *One-form caustic and in-place
displacement* below. The per-ray depth path failed its boundary test; the
observed section's tessellation is the route. The relief A/B is the gate; the
silhouette is not landed yet.

**Glass caustic chart (2026-11-19).** The glass sphere is now a local
`RefractiveChart` lens section (`from_lens`/`build_lens`), the same one
caustic consumer the water pool uses. The chart lives on the floor receiver
and carries the green absorption. `--look` close caustic A/B **5,658 px** /
chroma **2,802**, p95 **41.17 ms**; the bot camera still reads **0 px**
because that view does not frame the floor receiver. The per-pixel
`caustic_transport` is no longer the authority. The default/bot camera does
not frame the floor receiver; the close view does.

**True displacement status (2026-11-19).** A per-ray displaced hit was tried
and produced edge artifacts at the wall/floor joins; it was reverted. The next
route is a tessellated displaced observed section (see below).

**Shadow/fog/glass (2026-11-19).** The filled pyramid shadow was the coarse
`shadow_field`: capsules thinner than 1.5 cells are now left to the analytic
`capsule_shadow`, so the wireframe pyramid casts a wireframe shadow
(`NO_FIELD_SHADOW` is the A/B). The glass ball is a real green filter; the
broad `glass_transmission` chord tints the wall green, while the focused
caustic stays with the key light. The GI brick set is capped at 96 by camera
distance (`GI_BRICK_BUDGET`); the window autowalk measured 75→108 active bricks
before, 75→96 after, with `dropped_bricks` reported. The render submission
still grows 4→9 ms in the fog/chart-heavy view; that is view cost, not a leak.
The fog source no longer bakes capsule shadows; the per-step version cost
16.2→17.5 p95 and was reverted.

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

## Immediate (2026-11-19): fold the five double representations

One relation, one record, every consumer projects it. No new features until
these are folded; each has a measured gate. Review:
[`2026-11-19-medium-field-scope-review.md`](./docs/brainstorming/2026-11-19-medium-field-scope-review.md).

1. **Medium — landed (`bf71e57`).** Presence, bounds and march step come from
   the sections: the base scatter when present, else the chart union. The water
   page renders its chart mist with the global haze off: A/B **0.48**, p95
   **11.22** (was 15.4-17.8 on the full-ray march). The gust path is unchanged;
   its margin is item 6.
2. **Page scope — landed.** `chart_in_page` is a support overlap with the page
   sectors (the room is the first sector); the sun bit is only a source. Unit
   test `page_scope_is_support_overlap_not_the_sun_bit` covers the pair: a sun
   chart in the room is excluded, a non-sun chart in the terrace is included.
   Water A/B **0.50**, p95 **11.38**; renderer 152 tests; `--bot` exit 0,
   `prov mismatch 0`.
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
6. **Gust margin — open.** Idle p95 spans **16.24-16.79** (target 16.7). The
   medium fold is not on its path. The lever is the one structural ray or the
   room base, not the cloth (3.5 ms, the measured relation).

## Next folds (2026-11-19 review) — one source, one material, one boundary

Review: [`2026-11-19-next-folds-rainbow-caustics.md`](./docs/brainstorming/2026-11-19-next-folds-rainbow-caustics.md).
Begin only after the six gates above are measured. Each fold is one relation,
and every consumer projects it; the gate is in the review.

**Implementation note (2026-11-19).** Engine 231 / renderer 169 / 7 dzog-play tests green;
`--bot` exit 0, `prov mismatch 0`; `--breach` ceiling **51**; `--wall` support A/B
**14.196**, **245,384 px > 3**; `--waterfall` p95 **10.99 ms**, A/B **4.57**;
`--water-close` p95 **8.81 ms**, A/B **16.92**, caustic **106,908 px**,
form **108,405 px**, normal **3,748 px**; `--mist` A/B **8.694**, form **71,022 px**,
p95 on **15.68** / off **15.38 ms** at full
quality with chart GI on; breakout bot `score 3/50`, p95 **12.95 ms**, capture
`out/breakout_bot.png`; `--outdoor` dust A/B **93,750 px**, p95 **18.38 ms** at
1080p, `out/demo3d_outdoor_nodust.png`.

1. **One frame — landed.** `rheo-algebra::FieldFrame` is the one frame;
   `rheo-dzog-render::pages` re-exports it, and page rebase is a frame
   projection. Tests: `frame_roundtrip_and_rebase_preserve_world_bounds`,
   `scale_and_motor_roundtrip`, `rebase_moves_the_occupied_set_with_the_keys`.
2. **One provenance order — landed (critical fix).** `SectionProvenance`
   discriminants now equal `rank`; `Light`/`Medium`/`Dynamic`/`Shadow` labels
   convert into it. Test: `provenance_discriminant_is_evidence_rank`.
3. **One source stream — support-overlap landed.** A chart's source set is
   computed from support overlap (`chart_source_words`), uploaded as an 8-word
   (256-light) mask; the shader tests that mask, not an authored index. The
   sun moved to `medium2.w`; bit 31 is free for a light. Tests:
   `chart_source_words_support_more_than_32_lights`,
   `chart_source_words_follow_support_not_the_array_index`,
   `chart_source_words_fall_back_to_the_authored_mask_without_overlap`;
   stable order/remap tests stay green. The authored low mask remains a
   fallback; `CausticLight` is deleted and the caustic chart reads `RoomLight`.
4. **One material record — landed.** `MaterialSection` carries appearance
   (`pattern`, `accent`, `pattern_scale`, `two_sided`, `back_albedo`) and optics
   (`optical_density`, transmission, IOR, absorption, roughness, metallic) as
   one record. `SyntheticMaterial::from_section` is the single packed
   projection. `Panel` and `Capsule` store `material: MaterialSection`; their
   inline colour/emission fields are gone (`Panel::new`/`Capsule::new` are
   authoring helpers). `FieldChart.gi_material` is replaced by `gi_albedo`;
   `set_field_charts` no longer registers a second material namespace.
   `MatterFrame.transmission` and the `kind == 5` dielectric guard are gone.
   Evidence: engine **224** / renderer **163**; `--bot` exit 0 `prov mismatch 0`;
   `--wall` **0.072 / 4,729 px**; `--breach` ceiling **51**; `--waterfall` p95
   **11.78 ms** A/B **2.79**; `--water-close` p95 **10.33 ms** A/B **12.93**
   caustic **3,958 px**; breakout bot **12.35 ms**, score 3/50.
5. **One dielectric path + receiver caustic — landed.** `hit.water`'s shader
   path is deleted; water goes through `observed_glass`'s entry/exit/Fresnel/
   absorption law. `RefractiveChart` carries `receiver_y`; the demo builds a
   pool chart from the pool shell bounds, its `MaterialSection`, the same
   `Sky`, and the same `RoomLight` caustic set. The terrace flattens into a
   basin under the pool so the receiver is visible. `--water-close` (new mode):
   p95 **10.33 ms**, A/B **12.93**, caustic **3,958 px** / chroma **3,751**;
   `--waterfall` p95 **11.78 ms**, A/B **2.79**. Test:
   `receiver_depth_is_a_section_relation`. The first receiver chart reads as a
   small blue focus patch, not a polished caustic; that is art, not the
   relation.
6. **One medium section — landed with a separate extinction channel.**
   `FieldChart.medium_extinction` is the view-path extinction; `medium_density`
   remains the source density. `medium_extinction_at` uses the global base plus
   the active chart section (one chart is a constant; overlaps compose by max).
   The chart GPU layout is pinned by `field_chart_gpu_layout_matches_cpu`
   (offset 76, size 112). Evidence: `--mist` A/B **4.200**, p95 on **15.26 ms**
   / off **15.61 ms** at full quality with chart GI on; the chart-GI solve is
   cached by `(gi_bounces, chart_bounces, chart_gi, albedo, threshold,
   geometry generation)` and recomputes only on a changed key. `--waterfall`
   A/B **5.08**, p95 **10.63 ms**; `--bot` exit 0,
   `prov mismatch 0`, counts unchanged (lamp charts extinction 0). The old
   loser is recorded: reusing `medium_density` as extinction collapsed the bot
   GI delta to **42 px**.
7. **One support authority — landed.** `FieldComplex::from_scene_sections_with_support`
   consumes the one `FieldSupport`; the coarse GI support is `project_to`
   (`a_fine_support_projects_to_one_gi_support`), not a triangle voxelization.
   `release_failed_cells` opens the exact failed structural-link cells; the
   failed-link AABB and `RoomOptions.apertures` demo boxes are gone. GI, optics,
   and scatter now project the same `frame.support_section`; the wall A/B
   closes those frame support cells directly: **12.738 mean |d|**, 243,700 px
   > 3, with the hole still open. The old **0.072 / 4,729 px** was an
   optics-only AABB control, not the support record. Breach first `(23, 1784,
   4, 6)` (was `(12, 1788, 2, 4)`), second unchanged; ceiling **51**. Support
   projection counts **6251/0/949**; `--bot` exit 0, `prov mismatch 0`;
   `--waterfall` p95 **11.90 ms**, A/B **5.08**; breakout **11.94 ms**.
8. **One active set — landed.** `residency::Residency` owns the one eviction
   order (`priority`, then `stamp`, then kind/key). Page selection, chart order,
   `MaterialPool` victims, atlas tile victims, and the four shadow slots all
   select through it; their caches are projections, not private orders. Tests:
   `one_order_spans_pages_charts_materials_textures_and_shadows`,
   `one_order_evicts_the_lowest_priority_then_oldest`. No p95 growth:
   `--bot` support **6251/0/949**, `prov mismatch 0`; `--waterfall` **10.63 ms**,
   A/B **5.08**; `--mist` **15.26 ms** at full quality with chart GI on;
   breakout **13.13 ms**. `--wall` **12.751 / 243,634 px**, `--breach` ceiling **51**.

Feature path: a prism is a transmissive boundary with `n(λ)`, not a `Prism`; a
rainbow is the spectral projection of one source; a caustic is the reciprocal
projection onto a receiver section. Zero dispersion must be within 1 LSB of the
RGB path; no new pass or object type.

## Next major milestone (2026-11-19 Hiley review) — form, memory, harmony

Review: [`2026-11-19-hiley-presearch-harmony.md`](./docs/brainstorming/2026-11-19-hiley-presearch-harmony.md).
This is a design milestone, not a new object vocabulary. The engine stays
classical; Hiley's groupoid/Clifford structure is composition, not a quantum
runtime. The one sentence is **form, not magnitude**.

1. **Idempotent projection audit — open.** Make every selector explicitly a
   projection: active set, residency, chart weights, support projection,
   provenance join. Tests: `select(select(S)) = select(S)`; chart overlap is
   order/priority independent and weights sum to one; `project_to` twice at the
   same resolution is unchanged. Gate: synthetic three-section overlap; a
   priority permutation cannot move the composed field.
2. **One form operator — complete for every memory-free relation.** `rheo_dzog::form`
   is the one normalized `FormSample` (`value`, `gradient`, `laplacian`,
   `curvature`, `direction`, `focus`). `form_probe`/`guidance` now project it
   onto the GPE pressure envelope; `RefractiveChart::boundary_form` projects it
   onto the refractive height. Tests: `uniform_amplitude_scaling_leaves_form_invariant`,
   `a_flat_relation_has_no_form`, `a_quadratic_relation_has_constant_curvature`,
   `a_section_axis_is_ignored`, `form_probe_is_scale_invariant`,
   `caustic_boundary_form_is_scale_invariant`. **Caustic radiance — landed:**
   `RefractiveChart.form_focus` weights the baked focus by `FormSample::focus`
   (a normalized curvature damp, not a gain); the A/B rebuilds the chart with
   `form_focus=false` and changes **107,479 px** (chroma **106,243**) at the
   same source/boundary amplitude. **Water normal — landed:** the chart's
   normalized form weights the water normal (`water_form_normal`), isolated by
   a `normal_form=false` A/B: **3,737 px** / chroma **3,132** at unchanged
   amplitude. `--water-close` p95 **9.28 ms**, A/B **21.31**, caustic
   **106,763 px**, form **108,283 px**. **Cloth strain — landed:**
   `Shell::strain_form` measures the link strain with the same `form::sample`
   on the sheet's parametric axes and returns `direction * (|curvature| /
   (1 + |curvature|))`; the dynamic triangle's first uv pair carries it and the
   shader tilts the normal by one presentation gain. The test is
   `strain_form_is_the_one_operator_and_scale_invariant` (strain x2 unchanged,
   flat strain zero). A/B at the peak fold: `--cloth` **8,047 px**, `--bot`
   cloth-only **1,914 px**, both at unchanged amplitude. **Crack path —
   landed:** `Shell::damage_form` measures the accumulated link damage with the
   same `form::sample`; `Shell::damage` weakens high-form links by up to
   `CRACK_FORM_COUPLING` (0.5) only after the first link has failed, so
   nucleation stays the material's own law and the crack path follows the
   damage ridge. Tests: `damage_form_is_the_one_operator_and_scale_invariant`
   and the dzog-play `the_damage_form_steers_the_cloth_crack_path` (same shot,
   failure set changes: **9 vs 8** links, hole **0.151 vs 0.074 m**). `--cloth`
   reports failed 9 / hole 0.151 m; `--bot` is unchanged (holes 8, tear 10).
   **Medium / plume — landed:** `FieldChart.medium_form` projects the form of
   the mixed scatter source (`source_form_focus`) in the single-chart march
   and the density form (`medium_form_focus`) in the multi-chart bake. Both
   use one WGSL `form_focus` mirroring `form::sample` + `focus()`. Test:
   `medium_form_is_scale_invariant` (density x2 unchanged, flat zero) and
   `scatter_source_form_is_scale_invariant` (source x2 unchanged). `--mist`
   form A/B **71,022 px** / chroma **3,849** at unchanged density; p95
   **15.68** / **15.38 ms**. **Dust — landed:** `terrain_concavity` measures
   the height above the terrain datum with the same operator; `terrain_dust`
   mixes a dust tint into the concave cells. Test:
   `terrain_height_form_is_scale_invariant` (relief x2 unchanged, flat zero).
   `--outdoor` dust A/B **93,750 px** / chroma **5,203**; p95 **18.38 ms** at
   1080p; capture `out/demo3d_outdoor_nodust.png`. **F1 is closed:** every
   relation the engine already holds has one projection. Wetness darkening is
   not an F1 gap; it is the F2 memory relation (the support's water history)
   and lands with F2. No new pass or Fire/Water/Cloth type. Gate for each
   projection:
   amplitude x2 leaves the normalized form and `form_gain` unchanged; null
   controls lose the gain; p95 inside the active-set budget; capture.
   The current `--water-close` capture still shows the receiver caustic as a
   large blue focus patch; the form weight is now live, but the chart's art and
   receiver composition are the remaining visual gap.
3. **Enfolded relaxation memory — open.** Sparse `SectionMemory` on the one
   support: damage, heat, wetness, fuel, stress; relaxation spectra come from
   the material record; one clock; quiet cells decay analytically. The renderer
   unfolds the residual (wet stone, heat shimmer, remembered crease, fuel).
   Gate: rest decays to tolerance; wake starts from the decayed state; a
   wet/heat/fuel A/B moves the image; p95 inside the active-set budget.
4. **Coherence regimes — open.** One measured `kappa` blends the
   representations of the same pattern: projectile wave to rigid; cloth held to
   shard; burning volume to smoke; water sheet to spray. A low kappa is a
   labelled transition, not a new entity. Gate: the three impacts stay on one
   material record; a new `ProjectileBecameDebris` type or per-game branch
   fails.
5. **Transition ledger — open.** Wire `rheo_dzog::event::EventGroupoid` into
   the demo/diagnostic and renderer provenance. Contact, impulse, dent, tear,
   fracture, light, portal, spawn, phase are partial relations; the sequence
   shoot -> impact -> light -> fracture is composed, not scripted. Gate:
   associative composition, no cross-source transition, provenance never
   upgraded, one reported sequence.
6. **Space-time harmony audit — open.** One frame, one clock, one support, one
   active set; views are projections; pages/charts/portals are sections and
   overlaps. Gate: camera fly-through and page/chart/portal transitions with no
   second frame/clock; labels stay `Stale`/`Unknown` honestly.

Order: 1 and 2 first (cheap, measurable); 3 is the larger lifelike step; 4 and
5 follow once their consumers exist. Record the loser if a form/memory feature
needs a display gain, a per-object clock, a new type, or a new pass.

## Current position (2026-11-19) — seams closed, budget controller landed

Review: [`2026-11-19-tenure-aperture-review.md`](./docs/brainstorming/2026-11-19-tenure-aperture-review.md).
Tests: **231 + 11 + 1 engine, 169 renderer, 7 dzog-play** green.

- **Cloth tear: one cut policy.** A face touching a failed structural link is
  the hole; an unheld component is a fragment; shear/bending are solved only
  inside a component. `--stress 4 --heavy` at 1280×720: failed 206, intact
  3733, fragments 74, pieces **4** (was 176), render p95 **27.4 → 26.6 ms**,
  flat. `--cloth --heavy`: hole 2.408 m, failed 97, pieces 1. The old half-cell
  sliver lattice and the per-island piece explosion are gone.
- **Brick wall: matter section.** `BRICK_FRAME`, 40×24, brittle brick record;
  `--wall`: first `(1, (12, 1788, 2, 4))`, second unchanged; the cannonball
  keeps its coherent mode and punches through, so the hole is clear. The cut
  boundary now emits a rim (`Shell::rim_tris_keyed`), so the hole shows wall
  thickness. `--breach`: first `(1, (10, 2), 3, 0)`, second
  `(1, (10, 2), 3, 1)`, ceiling `(1, 51)`, release y 0.200..0.821; the second
  ball passes the wood and reaches the back brick wall without re-hitting the
  wood. Capture `out/demo3d_brick.png`.
- **Ball cross-section.** `ProjectileSection::cross_section` is the authored
  transverse radius; the equal-mass sphere is only the rigid diagnostic.
  Cannon 0.2, arrow 0.03. `--bot` exit 0; breach wall+ceiling unchanged.
- **Settle.** Torn cloth at max held speed 0.0348 was a flap micro-slip; the
  gate is 0.05 m/s (0.4 mm per 120 Hz step, sub-pixel at the cloth distance).
  `--bot` settle peak 0.0428, tail 0.0407; exit 0.
- **Perf.** `--look --performance` 1440×900 **27.38 ms**, 1440×810
  **23.72 ms**; `--sequence` idle p95 **26.49 ms**. `--budget` holds the
  16.70 ms deadline at scale **0.781** (1125×703 to 2560×1600), p95 **15.98
  ms**. The fixed tier stays a quality floor; the controller is the display
  policy.
- **Visual gap — closed.** A hole shows the dark side-room panel with its own
  candles, and the cut has a rim (`--wall`). The far side has a distinct
  material and light; `out/demo3d_brick.png`.

## P0 — seams the review found (close before new features)

Review: [`2026-11-19-seams-aperture-backface-review.md`](./docs/brainstorming/2026-11-19-seams-aperture-backface-review.md).

1. **Provenance — 0 pixels, landed.** The shader no longer guesses the 8-bit
   output: the field bit is `any(full != base)` in linear light. The CPU
   visible-change check is a subset; a zero-contribution frame leaves the bit
   clear. Evidence: `--bot` exit 0, **prov mismatch 0**, `prov px 921600`; the
   four-code experiment (31 → 29) is removed. Renderer suite 148 passed (the
   GPU fixture makes it a 462 s run).
2. **One dynamic tree builder — landed.** Deleted `dynamic_sections`,
   `DynamicTopology` and `refit_dynamic_nodes`; the node-cap test now builds
   every piece with `build_piece_tree`. `piece_node_capacity` and
   `DYNAMIC_LEAF_TARGET` replace the 64/512/32 magic; a slot reserves exactly
   its tree. No second composition remains.
3. **One support occupancy record — landed.** `Occupancy` in `rheo-dzog`; the
   GI fraction is a dedicated `R32Float` texture at binding 8. No stolen bits.
4. **Material backface — landed.** `two_sided`/`back_albedo` on the 80-byte
   material record; the kind/constant placeholder is deleted.
5. **One rim for thin sections — landed.** Cloth uses `rim_tris_keyed` with
   `Shell::rest_normal`; one edge treatment for brick, wood, ceiling, cloth.
6. **One chart table — landed.** `Scene.field_charts` is the one authored
   source. `FieldComplex::set_field_charts` resolves each `Record` into the
   material namespace idempotently (same slot on unchanged charts, new slot
   only on a changed record) and `prepare_room` syncs it every frame. The
   `--charts` A/B now edits only the authored table and still moves the image
   (mean |d| 0.005, 232 px > 3); the complex no longer holds a divergent copy.
7. **Quality tier — budget controller landed.** `FrameBudget` chooses the
   largest internal scale that fits the deadline; it does not branch the scene.
   `--budget`: deadline **16.70 ms**, scale **0.781**, internal **1125×703**
   presented to 2560×1600, p95 **15.98–16.51 ms**, gate passes.

## P0 — performance, then the one relation

0. **Demo3d frame budget — preset landed.** Native 2560×1600:
   quality **80.92 ms**, performance **37.43 ms** (fixed internal 1440×900,
   filtered present); 1920×1080: **47.21 → 34.40 ms**. The performance tier
   uses `gi_threshold 0.02`, `chart_gi off`, and no candle shadow strata; the
   direct light, lamp halos and the one field stay. The capture present is
   CPU-only (≈104 ms) for the PNG; a player's GPU blit is the display path, not
   this measurement. `--bot` stays full quality: exit 0, provenance **31 px**
   unchanged. Still above 16.7; the room baseline is 25 ms and the next levers
   are per-piece dynamic validity and the GI/shadow budget. The content hash
   did **not** move the fixed p95; it only helps a truly resting section.
   **Per-piece validity — landed.** `DynamicPiece.key` (stable across index
   shifts), per-piece generation cache in `RoomRenderer`, changed-piece node
   refit in `dynamic_sections`; `RenderReport` exposes `dynamic_piece_refits` /
   `dynamic_piece_reused`. Sequence at 1440×900 (2560×1600 performance):
   - idle: update p95 3.59 ms, render 56.25 ms, mesh refits +0, pieces +0/0;
   - ripple: update 3.66 ms, render 44.68 ms, mesh refits +30, pieces +30/60
     (one changed cloth piece, two reused);
   - shot: update 2.09 ms, render 48.02 ms, mesh refits +60, pieces +71/114;
   - settle: update 3.83 ms, render 67.61 ms, pieces +350/364 (tears rebuild
     the topology; every node refits);
   - idle after: update 3.68 ms, render 59.85 ms, mesh refits +0, pieces +0/0.
   **Stable piece slots — landed.** Every piece key owns a persistent triangle
   and node range (`DynamicSlot`, caps 12,288 triangles / 512 nodes). A tear
   allocates a slot only for the new/changed piece; the static wall's range is
   unchanged and it is not rewritten. The last sequence at 1440×900:
   - idle: render p95 35.43 ms, mesh refits +0, pieces +0/0;
   - ripple: 31.75 ms, +30 refits, pieces +30/60;
   - shot: 33.12 ms, +60 refits, pieces +65/120;
   - settle: 36.48 ms, +120 refits, pieces +348/366 (the wall is reused; the
     cloth's held/free pieces do the refits);
   - idle after: 35.84 ms, +0, +0/0.
   Update p95 1.8–4.3 ms.
   **Budget controller — landed.** `FrameBudget` (`rheo-dzog-render::budget`)
   picks the largest internal scale whose smoothed frame fits the deadline
   (8% jitter margin), then the gate measures 30 frames at that scale.
   `--budget` at the performance preset: deadline **16.70 ms**, scale **0.781**,
   internal **1125×703** presented to 2560×1600, p95 **15.98 ms** (3 changes),
   capture `out/demo3d_budget.png`. The fixed 1440×900 tier remains above the
   deadline: `--sequence` idle p95 **26.49 ms** (ripple 16.89, shot 20.94,
   settle 27.19, idle after 26.77); `--look --performance` 1440×900 reads
   **27.38 ms**, 1440×810 **23.72 ms**. The controller is the display answer;
   the shader's per-pixel field cost is unchanged.
   `--bot` full quality exit 0, provenance **0 px**; 222 engine / 148 renderer
   / 6 play tests; `--breach` unchanged.


1. **Tenure — landed.** `Shell::Boundary` is the section's boundary relation:
   `Rigid` holds the frame, `Membrane` holds the clamped samples.
   `connectivity.held` is that one record; `release_detached_components` and
   `released_components` read it, not the outer-row scan. Rigid: wood, ceiling,
   brick, pool; membrane: cloth/water fall. Falsified alternative: clamping
   every matter section by the frame only made the rigid wood release 156
   spalls that overlapped and tunneled (blocked cell `[27,0,106]`); the
   boundary relation is the fix. Evidence: 221 engine / 6 play; `--breach`,
   `--wall`, `--bot` green; `--wood` debris y **0.200..0.821**.
2. **Support occupancy — one record, landed.** `Occupancy { Blocked, Free,
   Aperture(f32) }` lives in `rheo-dzog`; `FieldSupport.cells` is the one
   physics record. `build_gi_support` returns `(binary cells, counts, aperture)`
   and the renderer uploads the fraction as a dedicated `R32Float` 3D texture
   (binding 8, dense and sparse cascades). The `2 + fraction` byte and the
   mask bits 28–31 are deleted, so no consumer steals support bits. The two
   portal attempts remain the recorded falsifier: a 1 m support cluster and a
   0.4 m failed-hole portal both darkened the wall and produced a bright
   rectangle (`out/demo3d_brick_aperture_falsified.png`).
   Evidence: `--wall` A/B **mean |d| 0.072 over 921,600 px, 4,707 px > 3**;
   the wall stays lit, the bright rectangle is gone, and 50 support apertures
   remain. `--bot` exit 0, **prov mismatch 0**, `prov px 921600`. Tests: 222
   engine, 148 renderer, 6 play.
   **Direct shadow-ray term — landed.** The structural shadow ray reads the
   same aperture record at the blocker (`aperture_fraction_at`, binding 46):
   a partial cell transmits its open fraction instead of turning binary. The
   binding is declared in every room.wgsl layout (room, field GI, coarse GI,
   coarse cascade), so the render and compute pipelines validate. The
   `--wall` A/B stays **0.072 / 4,713 px > 3**; the visible residual is the
   indirect cell composition, recorded in `docs/accepted-limits.md`.

3. **Section rim — one policy, landed.** `Shell::rim_tris_keyed` closes every
   severed structural edge into the section's thickness, using the section's
   own `rest_normal()`. `matter_mesh` attaches each rim to its component and
   `cloth_mesh` now does the same, so brick, wood, ceiling and cloth share one
   method; a rigid or fabric shard carries its cut face.
4. **Backface — material record, landed.** `SyntheticMaterial` carries
   `two_sided` + `back_albedo` in an 80-byte record (`MATERIAL_SLOT_BYTES`);
   `surface_split` uses the authored reverse albedo lit by the same lightmap.
   The `kind == 8` / **0.55** placeholder is deleted. Cloth/wood publish backs;
   `--cannon` exit 0: cloth failed 103, brick failed 23, hole faces 6, p95
   38.00 ms at 1280x720; close-up `out/demo3d_cannon_close.png`.
5. **Static/dynamic split.** Per-piece validity + content-addressed generation
   so a moving cloth does not rebake the static wall/wood/ceiling. Gate: 1080p
   over 1/2/4/8 shots, no monotonic p95 growth.

## P1 — scene quality (from `out/demo3d_room.png`)

- **Checker monopoly — landed.** `checker_color` is now a stone tile floor
  (low-contrast per-tile hash + grout) and a dark plaster ceiling with a 2 m
  beam grid. No shared checker. Capture `out/demo3d_room.png`; p95 **47.30 ms**
  at 1920×1080 (the room baseline, not a gate). Price: the `--bot` provenance
  A/B reads **31 px** mismatch on 892,501 field pixels (was 0); the 1-LSB
  rounding changed with the albedo. No gate fails; record it for the
  provenance pass.
- **Targets — landed.** Cloth palette is cool linen with teal rings; wood is
  darker/richer. The 420-cycle weave fades by UV footprint, removing the grid
  at 1080p. A/B not needed; capture.
- **Lighting — landed.** Lamp charts carry the lamp's warm colour at density
  4.0 / extent 1.5. `--charts` (medium on/off, same lights/geometry): mean
  **|d| 0.006**, **556 px > 3**, max 13/765, localized to the lamp band
  (x 556–954, y 202–404); p95 **24.28 / 20.25 ms** at 1280×720, so the halo
  costs **4.03 ms**. The bulb is a tone-mapped sphere; the halo is physical,
  no bloom/sprite. Captures `out/demo3d_charts.png` +
  `out/demo3d_charts_no_medium.png`.
- **Side room — landed.** Dark plain far-wall panel plus eight `room: 1`
  candles on the floor; the room reads with its own light and material.
- **Cannonball artifacts — close-up landed.** `out/demo3d_cannon_close.png`
  shows the hole, the ball and the shards; the free shards use the cloth
  material and the material `two_sided`/`back_albedo` record. `--cannon`:
  cloth failed 103, brick failed 23, hole faces 6, p95 38.00 ms at 1280x720.
- Review: [`2026-11-19-perf-glow-artifacts-review.md`](./docs/brainstorming/2026-11-19-perf-glow-artifacts-review.md).
- **Outdoor portal — relief landed.** The height function now lifts the terrace
  into rolling near hills and one far ridge (two spatial octaves, one function
  shared by the support, optics and renderer). `--outdoor` shows relief against
  the sky gradient; capture `out/demo3d_outdoor.png`. Cost: p95 **38.66 ms** at
  1080p (was 19.63 when most terrain rays escaped to sky), so the terrain march
  is now on the frame-budget path.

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
2. **Field flow channel (P0) — landed.** `rheo_dzog::flow` (`FlowChart` +
   `VelocityField`) with priority selection and `advect` (drag toward the
   medium + buoyancy). Shells (`step_with_flow`), fragments and projectiles
   sample it; a uniform-flow drift is 0.7432 m, an empty field is bit-identical
   to still air, and `--wind` drifts the arrow **0.896 m** (exit 0).
3. **Scenic waterfall outside the room (P1) — physics slice landed, not
   scenic.** A 3.0 x 4.5 m hanging sheet with a lip chart and a fall chart, a
   4.5 x 5.0 m pool, and the same matter/flow/contact relations. Landed:
   - transmissive sections close into a thin volume (`transmission > 0` emits
     front/back boundaries; opaque sections stay one boundary, since closing
     every section hit 12,906 > 8,192 dynamic triangles);
   - the dielectric path samples the sky on a miss and perturbs the normal from
     the material roughness (`absorption.w`); water roughness 0.18;
   - the pool grid is rotated into XZ (it was a vertical wall).
   `--waterfall`: render-only p95 **25.16 ms** at 960x720; the same camera
   without water is **12.60 ms**, so the section costs **12.56 ms** marginal for
   an on/off mean |d| of **0.55** over 691,200 px. Over the 16.7 ms target and
   nearly invisible. The sheet is transmissive and rippled but has no body: a
   clear 3.5 cm layer at normal incidence is physically faint.
   **Perf, landed:** the thin-section analytic exit (parallel faces; thickness
   from the shell in the glass field; no back-face triangles) replaced the exact
   exit trace. p95 **18.60 ms** at 960x720 (off **13.21 ms**, marginal
   **5.39 ms**, down from 12.56), A/B **0.50**. Still above 16.7 at 960x720; the
   remaining cost is the transmission + reflection traces per glass pixel.
   **Gap 2 (look):** the `FieldChart` medium landed for mist (`--mist` A/B
   1.771, p95 16.53) and fire (`--fire` A/B 56.66, p95 14.35), no new section
   type. A chart **at the fall** was tried: selected at priority 2.0, A/B stayed
   **0.50**, p95 **23.65**; the field index/GI/scatter page is the room, so an
   outdoor chart has no global GI boundary or view medium. The chart was
   removed; the sun source bit (`0x8000_0000`, validated) is the page's first
   slice. Water p95 is now **16.74 ms** at 960x720 (off 12.96, marginal 3.78).
   **Page first slice:** `RoomOptions.outdoor_page` extends the field index and
   scatter bounds 12 m into the terrace; the certified scenes leave it off. The
   fall chart (sun bit, density **0.9**) plus a calibrated sun in-scatter gain
   shows a white veil; like-for-like water A/B is now **0.42** (was 0.34).
   **Lobe gate landed:** the fall's 2% reflection trace is
   skipped. The page on/off A/B is **1.32**, but that is mostly the terrace
   haze; the **like-for-like water A/B is 0.42**. A per-chart field-source cache
   is page-scoped (water/gust static cameras); the room keeps every source
   refreshed, and `--bot` is back to GI support **6 px**, exit 0. The chart-GI solve is now
   page-only for water and gust while the field-scatter source stays on (mist
   and room halos survive); the pool grazing cutoff is 0.5. Water p95 **19.44**
   (off 14.47). The pool is now reflection-only (grazing cutoff 1.0); water A/B
   stays 0.42. The room scene is being edited (checker floor now plain tile),
   so the room-refinement A/B is not certifiable yet. The room chart-GI baseline is
   18.09 at 960x720, above 16.7. Turning chart GI off passes p95 **16.45** but
   removes the mist (A/B 0.46/page-off); rejected as an empty metric. The GI
   boundary is not yet in the page. Next: the page's GI boundary and a room/chart
   GI perf decision; then caustics on the pool and a lit cliff backdrop. No
   scrolling normal maps, no billboard spray, no water-only shader.
   **2026-11-19 (body fix + shadow importance).** The A/B regression was the
   water body, not a scene parameter: the fall and pool shells share a piece
   key, and the stable-slot cache keyed on it alone, so the pool reused the
   fall's root and never uploaded its triangles (mesh delta 0.0). Slots key on
   `(key, occurrence)`; the mesh delta is restored (0.216 mean) and the A/B is
   **0.45**. One structural shadow ray for the strongest light; the other
   shadowed lights keep the field stratum (contact delta 1.6/255 mean). p95
   under load ~3: water **10.70** (off 9.08), gust **15.66**; not
   idle-certified.
4. **One shell step / active set (P0) — landed.** `Shell::step_in_field(dt,
   gravity, flow, support)` is the one call for flow + solver + support; the
   wood, ceiling, water fall/pool and cloth all route through it. Evidence at
   landing: `--breach` wall+ceiling, `--bot` exit 0, `--cloth` 0.671/140,
   6 tests.
5. **Fire: a burning volume (P1) — landed.** `demo3d --fire` composes the
   relations (no Flame type): an emissive brazier section, a warm medium chart
   (density/albedo = fuel), and an upward flow chart. A/B with the same camera
   and no fire: mean |d| **56.66**, 670,192 px > 3, p95 **14.35 ms** at
   960x720; capture `out/demo3d_fire.png`. Original task: Remaining art: the brazier is a
   bare emissive sphere (no bowl/flame shape); the relations are gated, the
   prop is not polished.
6. **Wind demo (P1) — gust gate measured, paused for P0 polish.** One
   `FlowChart` moves the cloth 1.889 m and it settles when removed; full numbers
   in *Current position* above. Pending the bot-settle regression and commit.
7. **q2 BSP demo (P2).** Scanned-level coherency: ids, charts, GI, provenance,
   p95.
9. **Second game family (P2).** Doom corridor or Pac-Man slice, no per-game
   branch.
10. **Contact-local tear (P2).** Sub-cell failure samples at the contact; the
   round hole without the 48x40 cost.
11. **Terrain LOD (P2).** Heightfield/material bands.
12. **Conditional:** rigid fragments (reopen on bending/stacking), shadow slots
    beyond four, GI seeding for sub-probe emitters.

Review: [`2026-11-19-engine-review-elements.md`](./docs/brainstorming/2026-11-19-engine-review-elements.md),
[`2026-11-19-water-closed-section.md`](./docs/brainstorming/2026-11-19-water-closed-section.md).

## Rules

A task is done only when its gate is measured and its evidence is recorded. No
per-game branches; every mesh follows the one section policy. Accepted limits
are not silent failures: they carry a price and a reopen trigger.
