# dzog demo3d: archery range

A first-person GPU ray-cast range that exercises the native engine layers:

- `rheo-dzog::shell`: the hanging cloth is a 3D thin shell on the one
  `FieldProjections`/`SimClock`; its intact triangles publish as a dynamic
  mesh section, and an arrow tears it through the shared material law.
- `rheo-dzog::gi`: CPU probe reference and spot-light relation. The renderer
  recomputes the GI probe field per frame from the same structural/optical/spot
  transport; `gi::flicker` drives the slow deterministic lamp variation.
- `rheo-dzog::optics::OpticalField`: per-cell RGB extinction and Beer–Lambert
  transmittance. The glass sphere is one `Sphere` primitive with a
  `PhysicalMaterial` and an optional `SurfaceDetail`; the same detail displaces
  the visible boundary and stamps the medium.
- `rheo-dzog::volumetric::ParticipatingMedium`: the medium config for the
  renderer's dynamic single-scattering field. The renderer rebuilds a global
  48×24×48 field, a local 64³ chart around the wire cage/beam, and a 16-slot
  16³ `FieldChart` atlas (16 active of 17 in the demo) every frame from the same
  structural/optical transport. A chart carries a source mask, priority, a
  local medium, and a GI albedo; active charts compose by a smooth partition of
  unity, resolve the torch near-field halo, and feed the cascade's local
  `A(x)`. Each active chart also solves a 16³ local GI channel with a global
  boundary and an edge-zero blend. The scene has two rooms: the main range
  with seven lamps and the spot (eight lights), and a rear room behind the back
  doorway with eight candles (eight lights). Each light carries a room id as
  provenance only. The one support field marks 6,440 free / 64 aperture / 696
  wall cells; the GI cascade reads its 27-bit neighbour graph, and the direct,
  scatter, and GI-direct paths use `portal_visible`; no light transport
  branches on a room id. A coarse `32×16×32` `Rg8Uint` chart index gives the
  field sampler a one-lookup fast path and a stale bit for evicted regions. The fragment pass
  also writes the `Rgba8Uint` provenance target (field bit, stale bit, and a
  normalized local-GI coverage/correction lens; `provenance_gi`). The
  dynamic GI field
  uses the energy-thresholded cascade: 13 passes, residual 0.0013. A ceiling
  spot and the wire pyramid live in the main beam.
- `rheo-dzog-render::room`: base appearance + dynamic field shading, structural
  shadow rays (no shadow map), dynamic GI cascade, emissive lamp bulbs,
  one-bounce metal reflection, reciprocal color caustics, and one pipeline for
  windowed and headless output. The default level has a right-wall X aperture
  to the outdoor terrace and a rear Z aperture; the same level therefore
  showcases room GI, apertures, sky/sun, near/far terrain, and page LOD without
  a special scene mode.

The demo is only a driver: scene/input/bot. It has no shader or renderer fork.
The default level includes the right-wall X aperture to the terrace and the
rear Z aperture; `--outdoor` is a camera preset, `--film` records, and
`--horizon` is a reference capture, not a separate scene.

## Run

```bash
# interactive (WASD, mouse look, click/space to shoot, R reset, Esc quit)
out/demo3d.sh

# direct
cargo run -p dzog-play --profile fast --bin demo3d

# automated; writes out/demo3d_bot.png
cargo run -p dzog-play --profile fast --bin demo3d -- --bot

# 1080p frame-time bench; prints mean and p95
cargo run -p dzog-play --profile fast --bin demo3d -- --bench

# 32-emitter scale probe (16/32 charts active, stale labels)
cargo run -p rheo-dzog-render --profile fast --example scale32

# three chart roles + overlap / order-independence gate
cargo run -p rheo-dzog-render --profile fast --example chart_overlap

# outdoor doorway showcase: sky/sun, 1 km near/far terrain, page labels
cargo run -p dzog-play --profile fast --bin demo3d -- --outdoor

# 4 km tech-demo film: dense and sparse page LOD, near/far terrain, GI/scatter
cargo run -p dzog-play --profile fast --bin demo3d -- --film
cargo run -p dzog-play --profile fast --bin demo3d -- --film --sparse

# 4 km horizon + high-resolution reference
cargo run -p dzog-play --profile fast --bin demo3d -- --horizon

# interactive doorway: O teleports to the terrace, I back, T toggles the door
cargo run -p dzog-play --profile fast --bin demo3d

# 4-room / 3-portal one-field support and aperture gate
cargo run -p rheo-dzog-render --profile fast --example portal_chain
```

`out/demo3d.sh` is the requested convenience entry point; a tracked
`run.sh` in this folder does the same. The `out/` copy is local because `out/`
is gitignored. Both use the repo's `fast` Cargo profile (opt-level 1, no LTO,
256 codegen units, sccache) — the same profile the repo uses for iteration. Arrows are unlimited: `shoot` only waits for the previous arrow to leave the
bow. Stuck arrows accumulate (the renderer draws the most recent 256 capsules);
two hit the wood, one passes through the cloth to the back wall. The bot verifies both wood hits, the cloth hole, captures the wave, checks the
cloth settles, checks the lamp flicker, and renders an optics-off control. The
control keeps the spheres and disables the optical field; the dynamic GI and
scatter then run without the medium. The bot requires a measurable
colored-shadow difference. A second control clears the per-emitter charts and
requires a measurable halo difference.

## Plan fit

`docs/dzogplan.md` §3.9 describes base appearance + field shading. The room is
a synthetic **base appearance** (procedural brick/checker, wood/cloth panels);
the field layer adds GI, seven flickering lamp posts, real-time structural
shadows, colored optical transport, a refractive wavy glass sphere, a polished
steel sphere, a color caustic on the wood target, a ceiling spot with volumetric
shafts, a rotating wire pyramid, sheet deformation, and arrows. The production RheoRay
card/surfel resolver is still the future base; this demo is the engine-side
harness for the field layer, not a replacement renderer.

The per-pixel field-bit provenance pass is not wired yet; it is the next
renderer gate.
