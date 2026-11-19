# Review: the next folds — one source, one material, one boundary

**Date:** 2026-11-19. **Scope:** the demo3d source/material/water/caustic/
medium/support records, and the feature path to rainbow prism light and
receiver caustics. **Method:** [`../brainstorming.md`](../brainstorming.md).
**Status:** design review and proposal; no code changed.

## Context, with numbers

The five folds (and the gust margin) in [`tasks.md`](../../tasks.md) are the
current gate: medium presence, page scope, aperture consumption, body identity,
and ground support. This review does not reopen those measurements. It asks
what the *next* folds are, and which of them the requested visual features
actually need.

Current evidence:

- 222 engine / 148 renderer / 6 dzog-play tests; `--bot`, `--breach`, `--wall`
  exit 0; `prov mismatch 0`.
- Medium fold: water p95 **11.22**, A/B **0.48**; page fold: p95 **11.38**,
  A/B **0.50**; gust idle p95 **16.24–16.79** against **16.7**.
- `--wall` A/B **0.072**, **4,707 px > 3**; `--budget` scale **0.781**, p95
  **15.98 ms**.
- Water is now reflection-only at grazing (cutoff 1.0), A/B **0.42–0.45**;
  marginal water cost **3.78 ms** at 960×720.
- The fixed 1440×900 tier is **26–27 ms**; the controller is the display policy.
- Chart medium A/B **1.771**; fire A/B **56.66**.

The engine is coherent at the section/solver level. `Shell` is the one matter
section; `step_in_field` is the one step; `Boundary` is the one tenure; the
chart sampler is a normalized partition of unity; the provenance join cannot
upgrade evidence; `FrameBudget` is the one display policy. Those are real and
measured. The remaining duplication is one layer up: the records that *name* a
source, a material, a medium, a page, a frame, and a caustic. Those records are
the next folds.

## What the code says

These are code-level double representations, not art choices, roughly in
severity order. The first one is live, not latent: the code path is
unambiguous, but the demo's two-color A/B has not been run, so its visible size
is unmeasured. The gate below is the measurement that settles it.

| Duplicate | Evidence | Why it is two truths |
|---|---|---|
| **Source identity is an array ordinal** | `FieldChart.sources` is a `u32` bitmask (`room.rs`); `PreparedFrame::set_lights` sorts lights by attenuated importance (`field_scene.rs`), then the shader tests `chart.sources & (1 << i)` against that sorted array (`room.wgsl`). Bit 31 is also the sun, and the room allows 256 lights. | A chart authored against the scene order is read against the sorted order. Reordering lights silently re-lights the chart. Beyond 31 lights the mask cannot name them; bit 31 collides with the sun. |
| **Two `FieldFrame`s** | `rheo-algebra/src/frame.rs` has a PGA-motor frame; `rheo-dzog-render/src/pages.rs` redefines a quaternion-motor frame with the same name. The demo's physics clock uses the first; `PageSnapshot` uses the second. | One frame is the contract; the other is a second origin/scale/motor. They agree only while both are identity. |
| **Nine provenance/label vocabularies** | `Origin` (dzog), `SectionProvenance`, `PageProvenance`, `PageState`, `PagePixel`, `LightProvenance`, `MediumProvenance`, `DynamicProvenance`, `ShadowProvenance`. `SectionProvenance` ranks `Inferred` above `Predicted`, but its discriminants say the reverse, and the GPU receives the discriminant. | One evidence order, nine label sets, and one order that disagrees with itself. The join is correct; the order is not one. |
| **Material is authored twice** | `MaterialSection` (physics + optics) and `SyntheticMaterial` (80-byte renderer record) both carry `transmission`, `ior`, `density`, `absorption`, `metallic`, `roughness`, and an albedo. `MatterFrame.transmission` is a third copy, and `FieldChart.gi_material` is a whole `SyntheticMaterial` used for one GI scalar. Water's `MaterialSection.density` is **1000**; its `SyntheticMaterial.density` is **1.0**, and the shader multiplies absorption by it. | Same field names, different quantities. A material edit can make the mesh glass while the solver says opaque. `observed_glass` still gates on `kind == 5`, an object type, although `transmission > 0` is the relation. |
| **Water is a shader path** | `hit.water` drives a dedicated `fs` branch (`room.wgsl`), with its own refraction, Fresnel, tint, wave constants, and IOR read from `caustics[0].plane.y`. `water_caustic` is a separate sampler. | The dielectric glass path already has entry, thin-section exit, absorption, roughness, and sky-on-miss. Water duplicates it because the pool needs caustics, not because the boundary law differs. |
| **Caustic has its own source list** | `RefractiveChart` carries `sun_direction`, `sun_color`, `source_mask`, `lights: Vec<CausticLight>`, and `SUN_CAUSTIC_GAIN`; the scatter has `SUN_SCATTER_GAIN`; GI has `GI_DISPLAY_GAIN`. | The same sun/bulb is three records with three calibrations. A source move must be authored twice. |
| **Medium is three fields** | Global `ParticipatingMedium { density, albedo }`, local `ScatterVolume`, per-cell `OpticalField { sigma }`, chart `medium_density/radius/albedo`, `Sky.haze`. View extinction uses `scatter_params.x`; a chart's density enters only its source, not the same transmittance. | A chart can glow without attenuating the view. Density and albedo are not one section; the base/global and the chart are added, not composed by partition of unity. |
| **Boundary is authored three ways** | `Panel { base, accent, kind }`, `Capsule { color, emission }`, `Sphere { material }`, observed triangles with `albedo` and a material index, and `MatterFrame` sections. The brick wall is a `Panel` until `brick_hits > 0`, then a section. | Appearance/emission is inline on two primitives and a record on the third. The breach proxy is keyed on a counter, not on the support/section provenance. |
| **Support is voxelized twice** | The demo hand-builds `FieldSupport.cells` (floor, wood, brick) from `build_gi_support`; `FieldComplex` voxelizes observed triangles into `support`; `build_gi_support` also authors sectors/portals. | The physics support and the GI support are independent producers, not two resolutions of one record. A cell can be blocked in one and open in the other. |
| **Five active sets** | `MaterialPool` (own LRU/clock), `FieldPageTable` (own budget), `field_chart_order` (truncate 16), `OBSERVED_ATLAS_TILES` texture atlas, `select_shadow_lights` (top 4). | One budget/priority relation is the plan; five eviction orders are the code. This is the last fold, not the first. |

## Topics to discuss

1. Is the chart source mask a bug of identity, and does it block prism/caustic?
2. Is a prism a material relation or a new renderer feature?
3. Can water delete its shader path and keep its caustics?
4. Is the caustic a second lighting system or the reciprocal of the same
   boundary/source relation?
5. Which fold unlocks the requested look without a new pass or object type?

## The conversation

**Carmack.** Start with the live one. `FieldChart.sources` is an ordinal bit.
`PreparedFrame::set_lights` sorts the light array by attenuated importance, then
the shader tests the chart's bits against that sorted array. The chart was
authored against the scene order. Move a lamp or change its intensity and the
chart's mist follows a different lamp. This is the body-key bug again, one layer
up. It is also a hard ceiling: 32 bits, bit 31 reserved for the sun, and the
room accepts 256 lights. A chart must name a source by relation, not by slot.

**Hiley.** The chart is a local section; the source is a local section; their
overlap is the relation. A bitmask is a membership token, which is the Cartesian
habit: a container listing its members. The field-native form is support
overlap: a source whose support intersects the chart feeds it. No index, no
32-source ceiling, and the same rule already used for page scope. The source
itself should be one record with support, power, spectrum, direction, radius,
and provenance. The direct light, the emissive sphere, the medium source, and
the caustic are projections of that record, not four lists.

**Carmack.** Cost it. One `SourceSection` array, a support-overlap query per
chart (16 charts × N sources, a few hundred tests), and a stable key for the
GPU slot. The shader can still take a compact source array; the chart stores a
source key mask, not an array index. For hundreds of lights, the atlas/residency
selects the strongest; a chart's source set is `intersect(chart.support,
source.support, active_set)`. The gate is a two-color pair: reorder the lights,
the image must not change; move a source, only its chart changes.

**Hiley.** And a prism is already in that record if the source carries a
**spectrum** and the boundary carries **dispersion**. A prism is not a new
object; it is a transmissive boundary whose refractive index is a function of
wavelength. A rainbow is the spectral projection of one source through one
boundary. If the source is only `RoomLight.color` and the material is only one
`ior`, the feature has nowhere to live except a new shader.

**Carmack.** Materials are the same disease. `MaterialSection` says water density
1000; `SyntheticMaterial` says 1.0 and calls it density. The shader multiplies
absorption by it. That is not a unit conversion; it is two quantities with one
name. `MatterFrame.transmission` is a third copy of the glass flag. `Capsule`
carries `color`/`emission`, `Panel` carries `base`/`accent`/`kind`, `Sphere`
carries a material record. A material edit has to be repeated in three shapes.
The 80-byte GPU record is fine as a projection; authoring it separately is not.
Derive it from the one record; keep only the appearance pattern (`kind`) as a
renderer namespace, and never use it for physical law. `observed_glass` should
test `transmission > 0`, not `kind == 5`.

**Hiley.** Yes: the material is the boundary relation. Appearance is a
projection of it, not a second material. A prism's dispersion belongs on the
one record as `n(λ)`; a water pool's absorption belongs there too. The renderer
may pack one ior for the common case and a spectral table for the dispersive
case, but both are projections of the same relation. If the packer is the
authority, the record is decorative.

**Carmack.** Water is the proving ground. The pool has `hit.water`: its own
entry refraction, its own Fresnel, a fixed wave, and an IOR stolen from the
caustic chart. The glass path already does entry, thin-section exit (thickness /
cos), absorption, roughness, and sky-on-miss. Give the water section a chart
normal or a `SurfaceDetail` wave and delete `hit.water`. Then the caustic chart
is the only special case left: its own sun, its own light list, its own gain, a
64×64 grid, and a receiver plane 64 m below the surface. Make it a receiver
section of the same boundary/source relation. One builder, one sampler, any
receiver: pool floor, wall, terrain.

**Hiley.** That is the reciprocal pair. The view path is source → boundary →
eye. The caustic is source → boundary → receiver. One relation, two projections;
the chart is where the second lands. A rainbow is the same chart with a spectral
boundary; the receiver is the wall. If the chart keeps its own source list, the
rainbow is a second world and the pool caustic is a third.

**Carmack.** Medium next. The global scatter uses `scatter_params.x` for view
extinction; the chart's density only enters its source. So a chart can be bright
without attenuating the view. The chart albedo and the global albedo are
separate. That is two media. One `MediumSection` with density, RGB extinction,
albedo, and emission; compose global, page, chart, and local sections by the
same partition of unity; use the same density for source and transmittance. Then
a rainbow shaft is a spectral extinction on the same section, not a new pass.

**Hiley.** And the support. The demo authors physics cells; the renderer
voxelizes triangles; `build_gi_support` authors sectors and portals. A breach is
a failed link, an AABB, support cells, and a rim. The AABB is the rectangle the
last review warned about, only smaller. One failed cell is the aperture; the
physics, GI, and renderer project it. The panel is the section's static
projection while it is intact; `brick_hits` is not a renderer switch.

**Carmack.** Order the work by evidence, not by elegance. Cheap first: one
frame, one provenance order, one source record, one material projection,
water/caustic. The support authority is a larger refactor; do it after the
water gate, not with it. The five active sets are a budget policy; one manager
is right, but it can wait until the records are one. Do not let a five-budget
refactor hide the live source bug.

**Hiley.** Agreed, with one caution: the support fold is not optional for the
dream. Hand-authored cells will not survive Quake or streamed terrain. But it is
the second chapter. The first chapter removes the containers that make the field
lie about its relations.

## Critique

**Carmack is right** that the source mask is a correctness bug, not just design
debt, and that the cheap folds pay immediately. The two-color reorder test is
the right falsifier; it costs a fixture, not a pass.

**Hiley is right** that the duplicates share one form: a container/flag where a
relation belongs. The source list, the material record, the water branch, the
caustic chart, the medium switch, and the support cells are all the same
mistake at different scales.

**Both miss** three things. First, the demo is the harness; the production
`FieldComplex` will exercise these duplicates harder (streamed pages, hundreds
of sources, multiple views), so the source/support folds are scale work, not
polish. Second, the spectral path must be priced: 3-band RGB is cheap; 8 bands
only at a dispersive boundary and its caustic chart. If the prism scene misses
p95, fall back to 3 bands and record the loser; do not widen every kernel.
Third, the scene is still being edited while the gates are read. A fold gate
needs a frozen reference scene, separate from the demo art.

**Recorded losers (proposed, not yet measured):**

- A `Prism`, `Water`, or `Flame` object type. It repeats the object ontology.
- A rainbow LUT, screen-space prism pass, or a second caustic light list. It is
  a second lighting system, not a relation.
- A universal N-band transport for every path. Keep RGB as the projection;
  spectral only at a dispersive boundary and its receiver chart.
- Extending the chart bitmask to 64/128 bits. The cap is the symptom; the
  ordinal is the disease.
- Deleting the static panels before the section emits its static projection.
  The wall would disappear; the projection must land first.
- One global active set before the records are one. Budget refactors hide
  identity bugs.

## What changes

Order is dependency-first. Item 0 is the current five; items 1–5 are the
identity/material/optics folds; items 6–8 are the scale chapter. A fold is done
only when its gate is measured.

| # | Fold | One relation | Gate |
|---|---|---|---|
| 0 | Finish the five immediate folds | medium presence, page scope, aperture, body key, ground | The existing gates in `tasks.md`. |
| 1 | **One frame** | `rheo-algebra::FieldFrame`; `pages`/GPU frames are projections | Same page key for a point under rotation/translation; no second `FieldFrame` type. |
| 2 | **One provenance order** | one canonical evidence order; per-stratum labels are projections | Table test maps every enum to the same rank; `SectionProvenance` discriminants agree with `rank`; join test stays green. |
| 3 | **One source stream** | `SourceSection` with stable key, support, power, spectrum, cone, caustic bit | Reorder lights → 0 changed px; move one source → only its support changes; 40+ sources with source residency and no bit collision; no `1 << index` in a chart. |
| 4 | **One material record** | `MaterialSection` is authored once; `SyntheticMaterial` is a packed projection; `kind` is appearance only | A material edit reaches panel, capsule, sphere, shell, and glass; `transmission > 0` alone enables the dielectric path; water's optical density is a named field, not mass density; no `kind == 5` physical branch. |
| 5 | **One dielectric path; one caustic relation** | `Boundary::refract/absorb`; view and receiver are projections of the same source/boundary | Delete `hit.water`; water A/B stays in 0.42–0.50; sphere and water caustics move together under one source change; p95 holds; no water-only shader. |
| 6 | **One medium section** | `MediumSection` with density, RGB extinction, albedo, emission; partition-of-unity composition | Chart-only mist with global density 0; colored fog A/B where the same density attenuates and scatters; source-intensity scaling is linear; p95. |
| 7 | **One support authority; one boundary projection** | the section emits support + ray geometry; the static panel is its intact projection; failed cells are apertures | Remove the brick panel from authoring; a breach changes the section/support only; physics cell = GI aperture; floor/terrain agree; `--wall`, `--bot`. |
| 8 | **One active set** | one residency manager over pages, bricks, charts, materials, atlas tiles, shadow slots | No p95 growth; one eviction order; an evicted page takes its chart/material tile with it; no black frame. Landed; one order. |

## The feature path: rainbow prism light and great caustics

The features are consequences of folds 3–6, not new systems. The design is one
source relation, one boundary relation, two projections (view and receiver).

1. **Spectrum on the source.** Add a fixed-band `Spectrum` to `SourceSection`.
   RGB remains the 3-band projection; an 8-band table is used only where a
   boundary is dispersive or a receiver chart asks for it. A white sun/spot is
   a flat spectrum; a warm lamp is a tilted one. No source type.
2. **Dispersion on the material.** Add `ior(λ)` (Cauchy `A + B/λ²` or a small
   table) and spectral absorption to `MaterialSection`. A prism is a
   transmissive section with `B > 0`; it is not a `Prism`. `refract` and
   `absorb` take a wavelength; the boundary law is one function.
3. **One dielectric path.** `observed_glass` and the water thin section call the
   same entry/exit/absorption/Fresnel functions. `hit.water` is deleted. The
   water surface normal comes from the section's chart or `SurfaceDetail`, not
   a shader wave. The CPU caustic reference and the GPU path are parity-tested
   samplings of one law, not two laws.
4. **Caustic as a receiver section.** `CausticChart` becomes a receiver section
   (bounds, plane/normal, resolution, priority) plus a boundary/source
   projection. It is generated by the existing forward sweep (the test
   reference) or a reciprocal gather; it is sampled by the receiver surface.
   It carries the same spectrum. A prism's rainbow is the chart on the wall;
   a pool's caustic is the chart on the floor. No path tracer, no second scene.
5. **Medium with spectral extinction.** The one `MediumSection` carries the
   extinction/albedo used by the view path and the scatter source. A colored
   shaft is the same section with a spectral extinction; the rainbow is not a
   post effect.
6. **Composition and budget.** Charts, pages, media, and caustic receivers
   compose by the same partition of unity and share the one active set. The
   spectral path is a material/receiver projection; the frame loop still has one
   traversal and no new pass.

Gates for the feature:

- **Zero dispersion is free:** a material with `B = 0` renders within 1 LSB of
  today's RGB path, and p95 is unchanged.
- **Source identity:** reordering the lights changes 0 pixels; moving one
  source changes only its support.
- **Prism:** red/blue angular separation at the exit; band-summed radiance
  equals the source within 1% before absorption; no branch outside the boundary
  law.
- **Caustic:** water A/B holds (0.42–0.50); a wall caustic from a prism is
  visible; receiver integrated power equals incident minus absorption within
  tolerance; p95 holds. Capture in `out/`.
- **Medium:** chart-only mist with global density 0; a colored fog A/B where the
  same density attenuates and scatters; doubling source power doubles both the
  mist and the caustic (one source relation, one magnitude).
- **Fallback:** if the 8-band prism scene misses p95, use 3 bands, record the
  loser, and keep the relation. The relation is the feature; the band count is a
  sampling choice.

## Philosophy fit

- **One source is a process, not a list.** A bulb, the sun, a muzzle flash, and
  a prism's white light are all local sections of one excitation stream. The
  chart is a local section; their overlap is the relation.
- **One material is a boundary relation.** A prism is not an object; it is a
  transmissive boundary with `n(λ)`. A rainbow is that relation explicated by
  the source's spectrum. A pool is the same relation with absorption and a
  receiver chart.
- **A caustic is reciprocal, not second.** The view path and the receiver path
  are two projections of one source/boundary relation. The receiver chart is an
  explication of where the relation lands, not a second lighting system.
- **Spectra are a representation, not a quantum claim.** RGB is a 3-band
  projection of the source; a dispersive boundary asks for more bands. This is
  classical transport. Hiley's groupoid/Clifford structure is the composition
  law, not a quantum runtime; the engine does not add the structure that would
  make it quantum.

The motto survives because the folds remove containers, not capabilities: one
`FieldFrame`, one `FieldSupport`, one active set, one provenance, and one
source/material/boundary relation that every stratum projects.

## Implementation note (2026-11-19)

The first pass landed the cheap folds and measured the two risky ones.

- **One frame** is the algebra frame; `pages` re-exports it. Page rebase is a
  frame projection. Three frame tests pass.
- **One order** is `SectionProvenance`; its discriminant is its rank, and the
  local labels convert into it. The old discriminant order was wrong.
- **One source** is support-overlap membership: a chart's active set is the
  lights whose support meets its bounds, uploaded as an 8-word (256-light)
  mask. The shader tests that mask; the authored low mask is only the fallback.
  The sun moved to `medium2.w`, freeing bit 31. The caustic chart reads the one
  `RoomLight` record. Three overlap tests and the stable-order/remap tests pass.
- **One material** is landed: `MaterialSection` carries appearance and optics;
  `SyntheticMaterial::from_section` is the only packed projection; `Panel` and
  `Capsule` store the material record, not inline colour/emission; `FieldChart`
  carries `gi_albedo`, not a chart material. `MatterFrame.transmission` and the
  `kind == 5` dielectric guard are gone.
- **Water** now has one dielectric path: `hit.water` is gone, water uses
  `observed_glass`. `RefractiveChart.receiver_y` is the receiver section; the
  demo builds the pool chart from the pool shell, its material, the same sky,
  and the same `RoomLight` caustic set. `--water-close` p95 **10.27 ms**, A/B
  **12.87**, caustic **3,958 px**; `--waterfall` p95 **11.69 ms**. The first
  receiver chart is a small blue focus patch; the relation is live, the art is
  not final.
- **Medium** landed with a separate extinction channel. `FieldChart` carries
  `medium_extinction` beside `medium_density`; the view path composes the
  global base with the active chart section, while the source bake still reads
  density. `--waterfall` A/B **5.08** (p95 **10.63 ms**), `--mist` A/B **4.200** at full
  quality with chart GI on (p95 on **15.26** / off **15.61 ms**); the chart-GI
  solve is cached by its own key, so full quality is not charged every frame.
  `--bot` unchanged. Reusing density as extinction remains the recorded loser:
  bot GI-bounce delta collapsed to **42 px**.
- **Support** is landed: `FieldComplex` consumes the one `FieldSupport` via
  `project_to`; the failed-link AABB is gone and `release_failed_cells` opens
  the exact failed structural-link cells. The wall A/B closes those support
  cells directly: **12.751 mean |d|**, 243,634 px. The old **0.072** was an
  optics-only AABB control. The breach cell is now `(23, 1784, 4, 6)`; the
  ceiling still **51**.
- **One active set** is landed: `residency::Residency` orders pages, charts,
  materials, atlas tiles, and shadow slots by one `(priority, stamp, kind, key)`
  law. The caches are projections; the per-kind capacities are sampling
  budgets. No p95 growth in `--bot`, `--waterfall`, or breakout.
- **Optics/scatter support** now projects the frame's one `support_section`;
  `build_gi_support` remains only the no-frame compatibility path. Chart GI is
  cached by `(gi_bounces, chart_bounces, chart_gi, albedo, threshold,
  geometry generation)`; a one-chart field-GI lookup skips the index texture.

Evidence: engine **225**, renderer **165**; `--bot` exit 0 with `prov mismatch
0`; `--breach` **51**; `--wall` **0.072 / 4,729 px**; breakout bot **12.71 ms**
(`out/breakout_bot.png`).

## Falsifier

The folds are decorative if any of these remain after the work:

- A chart names a source by an array index or a 32-bit membership mask.
- A prism needs a `Prism` type, a rainbow LUT, or a new renderer pass.
- Water needs `hit.water`; a caustic needs its own source list or its own sun.
- A medium cell has two densities, or a chart can glow without attenuating.
- A material edit must be repeated in `SyntheticMaterial` or `MatterFrame`.
- Two `FieldFrame` types, or two evidence orders, remain.
- A breach is an AABB authored from failed links rather than a support cell the
  renderer and GI project.

The one measurement that settles the source fold: a two-color pair, one chart,
reorder the lights by importance; the image must be identical. Then move one
source; only its support may change. The one measurement that settles the
feature: a prism A/B with a receiver wall chart, energy-conserving to 1% and
inside p95. If either fails, the relation is not yet the engine.

## Executive overview

The engine is past the section/solver duplication; the remaining double
representations are in the records that name things. The most urgent is the
chart source bitmask: it is an ordinal identity read after the light array is
sorted, so it is a live mis-light, not just debt. The next folds are one frame,
one provenance order, one source stream, one material record, one
water/dielectric path, and one caustic relation. The medium and support folds
follow; the one active set is last.

Those folds are also the feature path. A prism is not an object; it is a
transmissive boundary with dispersion. A rainbow is not a shader; it is the
spectral projection of one source through that boundary. A caustic is not a
second lighting system; it is the reciprocal projection of the same relation
onto a receiver section. Once the source carries a spectrum and the material
carries `n(λ)`, rainbow prism light and great caustics are projections of the
existing dielectric and caustic paths. Without those folds, every new effect
would be another list, another gain, and another branch — the Cartesian habit
the engine exists to escape.

The order is: finish the five; one frame and one provenance order; one source;
one material; one water/dielectric and caustic; one medium; one support; one
active set. The relation first, the sampling second, the feature last.
