# Dzog3d

A GPU field–region renderer built on the Rheo evidence model, with a small
archery range and a playable Breakout as its demos.

> **One undivided pre-space, one generative pair, many lawful projections.**
> One frame, one Field–Region Complex, one active set, one provenance channel,
> one clock.
> Geometry and light are dual explicate faces: a surface is a distinction, a
> field is its flux, a camera is an observer idempotent.
> Form, not magnitude. Memory on the one support, not per-object timers.
> Composition by relation, not per-game branches. Identity is provenance, not
> type. Observed never upgrades; inference is labelled.

Dzog3d is not a second game runtime. V1 is the working, measured field renderer:
one `FieldFrame`, one `FieldSupport`, one `MaterialSection`, one active set, one
provenance channel, one clock. V2, specified in
[`docs/whitepaper.md`](./docs/whitepaper.md), folds the remaining geometry/light
split into one **Field–Region Complex**; it is the plan on the `v2` branch, not
a measured claim yet. Direction superseded by v3 on branch `v3` (2026-12-07):
[`plan.md`](./plan.md) P0–P7, design in the whitepaper's Dzog v3 section.

The base appearance always comes from the observed bundle; the field adds
dynamic light, material response, and failure. The renderer is optional, and a
field failure falls back to the base frame.

The current tree is the engine and renderer harness, not the finished
production level path. The demos are the acceptance pair; the 1080p60
production gate remains open.

## V2 — the undivided field–region engine

> **Status:** system plan. V1 is the measured renderer; V2 is specified in
> [`docs/whitepaper.md`](./docs/whitepaper.md) and gated task by task. No V2
> performance figure below is a measured claim. Current direction is v3 —
> see [`plan.md`](./plan.md).

V2 is not a faster path tracer, a rasterizer with a GI pass, a Gaussian-splat
renderer, or a neural denoiser. It is one sparse hierarchical **Field–Region
Complex**: every active region carries a PGA boundary distinction, its two-sided
`[A, B]` aperture, the material record, enfolded residuals, provenance, and
directional **Clifford radiance**. Geometry and light are not two systems; they
are dual explicate projections of the same complex.

### How it differs from existing engines

| existing family | its split | V2 |
|---|---|---|
| path tracer | stochastic rays; noise; geometry and light sampled separately | one deterministic directional radiance field evolved on the same regions; per-pixel resolve is O(1) in emitter count |
| rasterizer + GI | separate depth/shadow/GI/media caches; per-light loops | one region hierarchy; a cut changes one complex, not five caches |
| Gaussian splats | primitive/alpha representation; no exact observed authority | exact observed leaf geometry + hierarchical region aggregates; the observed base is never overwritten |
| neural denoiser | learned reconstruction without causal provenance | analytic transport with a provenance join; inferred and stale are labelled |
| voxel GI | isotropic cells; thin walls leak | two-sided `[A, B]` distinctions; an opaque thin wall has zero transmission by construction |

- **One substrate, dual projection.** A surface is a distinction; light is the
  flux through the same contact algebra; a camera is an observer idempotent.
- **One generative pair, many effective laws.** The commutator/anticommutator
  pair is shared; radiance, shell/MPM, acoustics, and residuals keep the best
  numerical kernel for their projection. One process contract is not one scalar
  equation.
- **Two-sided apertures.** Doors, breaches, and thin cloth are one aperture
  record read by light, GI, media, and collision; no room-id branch.
- **Directional, not isotropic.** Grade-0 fluence, grade-1 flux, and grade-2
  concentration on the same regions; space–angle duality instead of a
  direction-blind 3D grid.
- **Observed stays observed.** `L_base + L_field_dynamic` with the provenance
  join; a zero-contribution field sample never taints an observed pixel.
- **2D and 3D are one section.** A 2D game is the `d_z = 0` plane of the same
  complex, not a second renderer.
- **No bitmap dependence.** Brick chamfer, cloth weave, wood grain, contact AO,
  and bevels are analytic material/form projections; no texture atlas is
  required.

The first V2 gate is the modular shader split; the second is the two-sided
region complex; the directional cascade is prototyped against the measured
key-light ray before the 16-light loop is retired. See [`tasks.md`](./tasks.md).

## V1 — the current, measured renderer

**Dzog is a deferred, hybrid visibility/ray-cast field renderer.** Visibility
is resolved once over the one observed geometry — a raster probe for static
observed pages and BVH traces for implicit and dynamic sections — then a
per-pixel field resolve shades the frame. It is not a path tracer, a Gaussian
point-splat renderer, or a raster-only pipeline.

- **Observed geometry is the authority.** Cards, surfels, sectors, and terrain
  are projected into one structural complex. The same complex emits support
  samples and the ray geometry the renderer traces. A dynamic section (cloth,
  debris, a projectile) refits into that BVH; there is no second cloth
  renderer and no full-scene rebuild per frame.
- **Light is a field relation.** Direct light traces structural shadows; the
  diffuse response is a Neumann/radiosity cascade on the same support. Local
  `FieldChart` sections refine emitters and thin geometry and compose by a
  normalized partition of unity. Colored media are Beer–Lambert, volumetrics
  are single-scattering, caustics are the inverse ray-bundle Jacobian of the
  refractive boundary, and metals take one mirror ray. The frame loop has no
  path tracer and no shadow-map atlas.
- **Material is one record.** Density, elastic tensor, plastic state, yield,
  hardening, fracture energy, dissipation, damage, and the optical boundary
  live in one `MaterialSection`. Bulk solids, thin shells, and coherent
  projectiles are projections of that record, not separate solvers. Holes,
  dents, and tears are material state; they are never scripted.
- **Provenance is the boundary.** A field value is `Observed`, `Inferred`,
  `Stale`, or `Unknown`. The field never writes `Observed` and never invents
  base colour. A zero-contribution field sample does not taint an observed
  pixel.

### What makes it unusual

- **One field contract, many projections.** Light, matter, GI, optics,
  scatter, material response, and acoustics probes share one `FieldFrame`, one
  `FieldSupport`, one active set, one provenance channel, and one clock. The
  equations differ; the world does not.
- **No conventional global-illumination machinery.** There is no path tracer
  in the frame loop, no per-room GI solve, and no shadow-map atlas. Shadows
  trace the same observed geometry the camera sees; a breach or an open door
  changes the field's support, not a renderer mode.
- **Apertures are support relations.** Portals, doors, and holes are one
  `Aperture(f32)` occupancy record read by GI, optics, scatter, and the
  structural shadow ray. A room id is a label, not a transport partition.
- **Form, not magnitude.** Response is degree-0 in amplitude: a caustic is the
  inverse ray-bundle Jacobian, a crease follows strain, a crack follows stress.
  A display gain is not a form.
- **Active, deterministic, labelled.** Sparse pages, bricks, and charts are
  selected by one residency manager at a fixed step. Evicted regions are
  `Stale`; unloaded regions are `Unknown`; a field failure falls back to the
  base frame instead of a black one.

### A talk description

> Dzog is a GPU ray-cast field renderer. Visibility is resolved once against
> the one observed geometry — raster for the static pages, traced for implicit
> and dynamic sections — and the effects that normally push a renderer toward
> path tracing are projected from one sparse field instead: a Neumann GI
> cascade on active probes, Beer–Lambert colored media, single-scattering
> volumetrics, and refractive caustics from the inverse ray-bundle Jacobian.
> Shadows are structural rays, not maps; GI is a cascade, not a path trace; and
> one provenance channel keeps observed pixels observed while every inferred
> response is labelled. The discipline is *one evolving field, many lawful
> projections*: one `FieldFrame`, one `FieldSupport`, one active set, one
> clock. A breach, a tear, a lamp, or a viewpoint is a boundary or source
> change on that field, not a new renderer path. That is the unusual part:
> physically coupled light and matter without a second world, and performance
> held as a measured budget rather than a fixed look.

## Demos

```bash
# Archery range: cloth, wood, brick, arrows, GI, outdoor doorway
cargo run -p dzog-play --profile fast --bin demo3d
cargo run -p dzog-play --profile fast --bin demo3d -- --bench
cargo run -p dzog-play --profile fast --bin demo3d -- --outdoor

# Frozen parity fixture (fixed camera on the observed wall; --cut to cut it)
cargo run -p dzog-play --profile fast --bin demo3d -- --fixture

# Pass partition: one-feature-off p95 at the close 1080p view
cargo run -p dzog-play --profile fast --bin demo3d -- --partition

# E1 split: merged vs base/visibility p95 at the same view
cargo run -p dzog-play --profile fast --bin demo3d -- --e1

# Breakout: Bevy window over the same field renderer
cargo run -p dzog-play --profile fast --bin rheo-breakout
cargo run -p dzog-play --profile fast --bin rheo-breakout -- --bot

# Local shortcuts (ignored, copied from the old out/)
./out/demo3d.sh --bench
./out/demo-breakout.sh --bot
```

`demo3d` is the material/light test: an arrow pulls and tears the cloth target,
sinks into wood, and a cannonball fractures brick. `rheo-breakout` is the
gameplay test: Bevy owns the window, input, HUD, and presentation; the game law
lives in `rheo-dzog`; `rheo-dzog-render` owns the field.

The `rheo-dzog-render` examples are the controlled probes: `portal_chain`,
`scale32`, `gi_parity`, `chart_overlap`, `palette2d`, `shadow_reference`,
`fallback_tiers`, and the Q2/Doom3/terrain scenes. They are diagnostics, not
product modes.

## Philosophy

- **Field first, not lattice first.** A lattice is an explication, not the
  definition. The observed complex and its relations are primary; the local
  wave field is an optional continuous response.
- **One process, several projections.** Light and matter share support,
  material, apertures, sources, active set, provenance, and clock. Their
  propagators differ because the mathematics differs. One process contract is
  not one scalar equation.
- **Identity is provenance, not type.** The renderer branches on geometry,
  appearance, and provenance, never on `Actor`/`Cell`/`Sprite`. A game
  difference is data, a dynamics class, or a section.
- **Form, not glow.** The field earns its place by causal attachment: the wake
  bends, the crack follows stress, the room answers the door. `form_gain` and
  the three-axis fitness verdict keep the claim measurable.
- **Honest structure.** The groupoid is event/section composition; the soliton
  is a named stable pattern where the local equation supplies one; an MPM
  particle is a quadrature sample, not an atom; a rigid projectile is a
  measured effective limit. The engine is a classical field system and does not
  claim quantum simulation.
- **One GPU pipeline.** CPU code is reference, offline bake, fit, or
  diagnostic. The product target is 1080p60, p95 ≤16.7 ms.

## Layout

```text
crates/rheo-dzog          field state, equations, sparse bricks, material process
crates/rheo-dzog-render   observed-field renderer, GI cascade, dynamic sections
crates/dzog-play          Bevy player binaries, including rheo-breakout
```

`rheo-algebra` remains in the `implicatemodel` workspace and is linked here by
path. Both projects read the same algebra and the same material record.

Design, philosophy, and tasks are local; evidence stays with the main project:

- `docs/whitepaper.md`
- `docs/philosophy.md`
- `tasks.md`
- `../implicatemodel/docs/ledgers/`

Review media stays in `../implicatemodel/out/`; new captures go to the ignored
local `out/`.
