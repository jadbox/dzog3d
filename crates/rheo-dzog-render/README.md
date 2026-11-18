# rheo-dzog-render

Dzog renderer plugin boundary and CPU reference compositor. Isolated from the
Rheo engine while the renderer is a plugin.

## Contents

- `descriptor()` — plugin identity (`rheo.dzog.render`, API 1).
- `composite()` — base RGBA + scalar field shading, alpha preserved, per-pixel
  provenance bit set only when the quantized output differs from the base.
- `CompositeParams` — per-frame `gain`, `bias`, `provenance`.
- `gpu::GpuComposite` — headless wgpu compute path: base/field texture upload,
  composite shader, RGBA readback.
- `gpu::composite_gpe()` — live `rheo_dzog::GpeField` upload as density
  (`|psi|^2`) or amplitude (`|psi|`).
- `gpu::GpuComposite::composite_with_mask()` — RGBA plus the GPU per-pixel
  provenance mask (`R32Uint` companion texture).
- `gpu::GpuComposite::render()` — surface-free handoff: dispatch into a
  sampleable `Rgba8Unorm` texture; `output_texture()` exposes it and
  `read_output()` re-reads it without recomputing.
- `shade3d` — isolated 3D brick shading: `shade_cpu` reference ray march over
  active 8x8x8 bricks and `BrickShadeGpu` headless kernel, with a per-pixel
  provenance bit. Sleeping bricks are apertures, not invented backfaces.
- `geometry` — `SectorCurtain` (thin sheet with an optional `Aabb` opening) and
  `ImpactPatch` (local bump on existing surface density). Both activate only
  the bricks they touch.
- `deferred` — depth-aware two-pass shading: `gbuffer_cpu` (first-hit depth,
  position, normal, provenance) and `DeferredGpu` (G-buffer + dynamic-light
  pass). Directional/point lights, palette quantization, provenance, no baked
  lighting.
- `probe` — synthetic Wolf3D room (`WolfRoom`), Quake-style first-hit rail
  (`rail_cast`, `ray_aabb`), and a T3.6 room certificate. `Unknown` outside
  active support.

## Room renderer

- `room::RoomRenderer` — synthetic base-appearance + field-shading harness for
  `../../../implicatemodel/docs/dzogplan.md` §3.9: one or two box rooms, wood/cloth/brick panels, a GI probe volume,
  lamp posts, sphere primitives with `PhysicalMaterial`/`SurfaceDetail`, a
  dynamic sheet, and capsules. Direct light casts structural shadow rays
  through the same panels, capsules, spheres, and sheet holes; no shadow map.
  Emissive sphere bulbs are the visible sources; the fake light-sprite
  intersection is removed, and emissive spheres are skipped by occlusion. The
  GI probe field is recomputed per frame on the GPU from the same
  structural/optical/spot transport, then the energy-thresholded Neumann
  cascade adds bounces until the residual is below the scene threshold; direct
  and probe light use Beer–Lambert
  transmittance through
  `rheo_dzog::optics::OpticalField`; a transmissive sphere refracts through the
  same wavy boundary, casts a colored shadow, and focuses a reciprocal
  light-path caustic. Metal materials trace one reflection ray through the same
  field; `roughness` mixes the sharp reflection with the dynamic GI ambient.
  `room::RoomScene.scatter` carries a `ParticipatingMedium`; a compute pass
  rebuilds the global scatter field every frame from the room lights, panels,
  capsules, spheres, sheet holes, spot cones, optical medium, and caustic, then
  copies it to a sample texture. A local 64³ chart over the wire cage/beam is
  updated by the same source function and sampled before the global field.
  A local section can own a 16³ `FieldChart` in a 16-slot atlas. The chart
  carries a source mask, priority, a local medium density/albedo, and a GI
  albedo; priority selects the active set, overlaps compose by a smooth
  partition of unity, and the global field is the fallback. The cascade's
  `A(x)` is composed from the active chart `gi_albedo` values. Each active
  chart also owns a 16³ local GI solve: its local direct field uses the chart
  source mask, its boundary is the global probe field, and the fragment blends
  `global + w_edge (local - global)` so the correction is zero at the chart
  edge. A `RoomLight` also declares shadow/caustic
  participation and a room id; `RoomScene.side_room` separates direct light,
  scatter, GI, and chart sources across two rooms. `RoomScene.portal` admits a
  direct/scatter/GI-direct segment through the doorway; the GI cascade remains
  room-separated. A coarse 32×16×32 `field_index` gives the chart sampler a
  one-lookup fast path, with overlap cells falling back to the full loop. The fragment
  integrates the current field along the view ray and applies the view
  transmittance. The same
  atmosphere is used by the steel reflection and glass transmission. Spot
  lights (`ColoredLight`/`RoomLight` cone fields) make the beam, and the same
  structural shadow query shapes it. One wgpu pipeline drives both windowed and
  headless output; the demo owns the window and input.
- `demos/demo3d` (owned by `rheo-dzog`) is the thin archery-range driver.
  `--outdoor` opens the z=24 doorway to the sky/sun/terrain boundary;
  `--film` records the 288-frame, 12 s doorway-to-4 km fly-through; `--horizon`
writes the 4 km horizon and its high-resolution reference; `O`/`I` teleport in/out,
  `T` toggles the outdoor door and marks its page `Stale`.
- `pages::{FieldPage, FieldPageTable}` — frame-keyed local sections, far/mid/
  near LOD, one residency set with priority/budget/hysteresis, and
  `Resident`/`Stale`/`Unknown` labels; a page is not a room.
- `examples/scale32` — 32-emitter, 32-chart scale probe: 16 active, 16 evicted,
  stale pixels, and the 1080p p95 budget.
- `examples/chart_overlap` — three chart roles (torch with two sources,
  source-free grate, source-free room corner) on one record: reversed order
  changes 0 pixels above 6 LSB (max 1 LSB); chart-off, chart-albedo, and
  chart-GI controls are the A/B; the GPU seam lens reads the actual
  coverage/correction channels.
- `examples/palette2d` — 2D `d_z = 0` palette path: 4-level pixel-art base,
  two chart sections, zero-field observed frame, 11,600 changed/bits.
- `examples/portal_chain` — 4 sectors / 3 open portals + breach on one support
  field: support 8,160/288/1,152; support A/B 325,805; middle door 29,879;
  half-open 15,116/13,669; breach 14,566; chart GI 10,696; reference 21,670;
  p95 2.5–4.2 ms. The same example measures the full-frame sparse renderer:
  305,000 B vs dense 153,600 B, p95 tied, 2-px image difference.
- `examples/gi_sparse` — dense vs sparse GI cascade model: 4-room dense memory
  winner (0.54 ms/115,200 B vs 0.50 ms/199,488 B), level-scale sparse memory
  winner (0.58 ms/197,120 B vs 0.58 ms/983,040 B).
- `examples/gi_parity` — fixed 320×180 dense/sparse parity with a page snapshot:
  mean 0.0017, max 1 LSB, 0 px above 6.
- `q2` + `level` + `bvh` — Quake 2 PAK/BSP reader, observed triangle/surfel
  adapter, one `FieldScene`, streamed 128×128 lightmap pages, and a flat BVH.
  `examples/q2_render` renders `maps/demo1.bsp` at 960×540 (20,027 triangles,
  15,477 nodes, 259,376 surfels); `examples/q2_film` records
  `out/296_q2_demo1_fly.mp4`; `q2_film --doom3` records
  `out/297_doom3_corridor_fly.mp4`; `q2_film --terrain` records
  `out/298_terrain_alps_fly.mp4`; `examples/q2_stream` shows
  pending/resident lightmap streaming. `examples/combined_gate` and
  `combined_film` merge observed rooms + 64-chunk terrain into one
  support/BVH/page set; film p95 41.0 ms, pages 20/20/21,
  `out/299_combined_room_outdoor_fly.mp4`.
- `caustic` — 64×64 refractive boundary chart for water/glass. The frame loop
  samples the chart; the forward splat is a test oracle only.
  `examples/caustic_reference` reports mean 0.2974 and 16,384 B.
- `doom3` — `mapProcFile003` `.proc` reader plus `.map` player-start, camera
  view, and light entities. `examples/doom3_render` renders the demo Mars City
  corridor; `q2_film --doom3` records a 120-frame AV1 film.
- `terrain` — SRTM `.hgt` heightfield adapter (16 km region, 50,562 triangles)
  through the same support/BVH/pages. `examples/terrain_render` and
  `q2_film --terrain` render the Alps fly-through.
- `examples/water_render` — controlled refractive water surface over a
  checker floor; `out/t3_33_water_refraction.png`.
- `examples/gi_level` — full-frame dense vs sparse room renderer on a 64×20×64
  union with 96/1,280 active bricks: sparse 596,480 B vs dense 1,638,400 B,
  p95 tied, image mean 0.0015 / max 18 LSB.
- `demo3d --sparse` — the demo scene through the sparse atlas; 0 provenance
  mismatches, no pixel above 6 LSB from dense. Dense remains the small-scene
  default because the fixed 256-brick atlas costs 295,328 B vs 144,000 B.

## Boundaries

- No Bevy, `rheo`, or `rheo-session` dependency. It consumes `rheo-dzog` field
  state; `wgpu` is a direct dependency of this plugin crate only.
- The CPU compositor is the reference law; the headless GPU path matches it.
- Frame presentation and the `implicate-bevy` thin adapter arrive in T1.4.
- The engine names no pipeline; this crate owns the renderer.

## Status

T1.4 partial: plugin descriptor, CPU reference compositor, headless wgpu
composite, live GPE density/amplitude upload, and the GPU provenance mask are
tested (0 LSB parity; masks equal on the live fixture). Surface-free composite
budget: 512x288 p95 0.549 ms, 1080p p95 5.486 ms on an RTX 4090 Laptop
(Vulkan, including readback). Surface-free frame handoff is implemented; only
the Bevy adapter remains.

T3.2 complete at the isolated layer: sector curtains with apertures, two-sided
shell shading, coarse volume fill, impact patch, CPU/GPU parity <=1 LSB, and
1080p p95 5.404 ms including readback.

T3.3 complete at the isolated layer: first-hit G-buffer, deferred dynamic-light
shading, palette quantization, provenance, CPU/GPU parity (depth <=1e-3,
RGB <=1 LSB), and 1080p p95 10.633-11.666 ms. Engine/Bevy integration follows
T2.4/T1.4.

T3.7 complete at the synthetic isolated layer: Wolf3D room, rail/world/body
parity, `Unknown` outside support, sparse active bricks, and a T3.6 room
certificate.

T3.8–T3.21 complete: 32-emitter scale (16/32 active,
6,188 stale pixels, 6.9 ms mean / 8.7 ms p95); the chart GI channel (local 16³
solve with a global boundary and an edge-zero blend; `chart_gi` A/B 954
pixels; CPU seam fixture + shader constant check + GPU coverage/correction
seam lens); the three chart roles (torch, source-free grate, source-free room
corner) on one record; overlap order-independence (0 pixels above 6 LSB on
reversed order; chart contribution 13,294); the `Rg8Uint` chart index with the
stale bit; and the 4-room/3-portal `portal_chain` one-field gate (support
8,160 free / 288 aperture / 1,152 wall; support A/B 325,805; door A/B 29,879;
eight charts; chart GI 10,696; high-resolution reference 21,670; p95 2.8 ms).
The sparse 4³ brick atlas/index/active table feeds the fragment `gi_at`/
`gi_global_at` and local-GI boundary (`RoomRenderer::new_sparse`). The 4-room
chain (180/180 active bricks) keeps dense memory (153,600 B vs 305,000 B) with
p95 tied (2.5–4.2 ms (latest 3.9 vs 4.2)) and a 2-px frame difference. The 64×20×64
level fixture (96/1,280 active bricks) keeps sparse memory (596,480 B vs
1,638,400 B, 2.75×) with p95 tied and image mean 0.0015 / max 18 LSB;
`example gi_level` is the gate.
The GI cascade and volumetric scatter sample the one support; direct, scatter,
and GI-direct use `portal_visible`; no light transport branches on a room id.
The renderer provenance target is live at 0 mismatches against the quantized
full/base A/B; demo3d is 13.5–15.7 ms p95 at 1080p; the outdoor doorway is
6.3–10.0 ms p95.

T3.22–T3.24 are complete in the renderer harness. The frame-keyed page table
drives page LOD into the sparse atlas (90/144 bricks at the doorway, 0/144 at
4 km) and a **3-frame streaming queue**. `Sky` is a directional sun/sky
boundary with time-of-day; `Terrain` has a 256² far layer over 4 km and a 256²
near layer over 800×256 m, blended over 24 m. demo3d's doorway has sky A/B
571,824 px, door A/B 921,195 px, outdoor 1080p p95 6.3–10.0 ms, and 12
resident / 12 pending(Unknown) / 256 stale pages. The 4 km films are
`out/293_demo3d_outdoor_4km.mp4` (dense, 8.08 ms / 144,000 B) and
`out/294_demo3d_outdoor_4km_sparse.mp4` (sparse, 7.21 ms / 295,328 B), with
terrain 2,097,152 B and page table 2,064 B. The 4 km horizon reference is mean
0.0196 / max 14. Page labels are packed into the one provenance target's blue
channel when the lens is off. The sparse atlas is a bounded 256-brick page;
`demo3d --sparse` exercises it, and dense remains the small-scene policy
because the fixed atlas loses memory there.

```bash
cargo test -p rheo-dzog-render
cargo run -p rheo-dzog-render --profile fast --example budget
cargo clippy -p rheo-dzog-render --all-targets -- -D warnings
```
