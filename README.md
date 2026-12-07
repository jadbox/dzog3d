# Dzog3d

A GPU **field–region renderer**: light and matter are projections of one
field living on one set of regions, not two systems glued together. Rust +
wgpu/WGSL. Branch `v3`; design truth is [`docs/whitepaper.md`](./docs/whitepaper.md),
execution plan [`plan.md`](./plan.md), measured evidence [`tasks.md`](./tasks.md).

> **One undivided pre-space, one generative pair, many lawful projections.**
> One frame, one Field–Region Complex, one active set, one provenance channel,
> one clock. Geometry and light are dual explicate faces: a surface is a
> distinction, a field is its flux, a camera is an observer idempotent.
> Form, not magnitude. Identity is provenance, not type. Observed never
> upgrades; inference is labelled.

## What this is

Dzog is a **deferred hybrid visibility/ray-cast field renderer**:

1. **Visibility is resolved once** against the one observed geometry — a
   raster probe over static observed pages, BVH traces for dynamic and
   implicit sections.
2. **A per-pixel field resolve then shades the frame** from that same
   support: structural shadow rays for direct light, a Neumann/radiosity GI
   cascade, Beer–Lambert colored media, single-scattering volumetrics,
   refractive caustics from the inverse ray-bundle Jacobian, one mirror ray
   for metals.

There is no path tracer in the frame loop and no shadow-map atlas. One
`MaterialSection`, one clock (1/120 s), and one provenance channel serve
bulk solids, cloth shells, projectiles, light, and sound probes alike.

Final colour is a provenance join: `L_base + L_field_dynamic`. The observed
base image is the authority for appearance; the field adds dynamic light,
material response, and failure — and never writes an `Observed` pixel. If
the field fails, the base frame stands.

## How it differs from other renderers

| Family | How it gets pixels | Strength | Dzog contrast |
|---|---|---|---|
| **Clear-and-raster** (classic triangle pipeline, incl. deferred) | Clear colour/depth, project triangles, depth-test; light from shadow maps and per-light loops in separate caches | Fast, exact for opaque triangles, huge tooling | Raster is only a visibility probe here. Shadows trace the same geometry the camera sees; a door or breach changes the field's support, not five caches. Dynamic cloth expands and refits on GPU into the *same* BVH — no second cloth renderer |
| **Ray casting / tracing** (grid raycasts to full path tracing) | Cast rays per pixel — or per light bounce, stochastically | Correct visibility and transport for arbitrary paths | Rays are used structurally only (shadow, mirror, caustic Jacobian); GI is a deterministic cascade solve on the region support, not sampled paths. No noise, no denoiser, no per-bounce bookkeeping |
| **Gaussian splatting** | Fit soft 3D primitives to captured images; alpha-blend them per view | Superb novel-view synthesis from photos/video | Dzog keeps exact observed leaf geometry and an observed appearance page; primitives here are regions of one complex, and light is *causal* — move a lamp, open a door, tear the cloth, and the field answers. A splat cannot relight, shadow, or collide |
| **Neural renderers/denoisers** | Learned reconstruction of missing light/samples | Hides noise and missing data well | Analytic transport with labelled provenance: every non-observed contribution is `Inferred` or `Stale`, never silently upgraded |

The short version: splats blend fitted primitives, raycasters march rays,
rasterizers clear-and-project triangles. Dzog resolves visibility once over
observed geometry, then evaluates *one field* — defined on the same regions
that define the geometry — for everything that normally needs a separate
pass, a separate cache, or a separate renderer.

## What makes it special

- **One field, many projections.** Light, GI, media, caustics, material
  response, and guidance read the same `FieldFrame`, support, active set,
  and clock. The equations differ; the world does not.
- **Apertures are relations, not room ids.** Doors, breaches, and tears are
  one two-sided aperture record read by light, GI, collision, and sound.
  There is no per-room or per-game branch: the renderer branches on
  geometry, appearance, and provenance — never on actor type.
- **One material record.** Density, elasticity, damage, fracture energy,
  dissipation, and the optical boundary live in a single `MaterialSection`.
  Cloth, wood, brick, and projectiles are projections of it; holes and
  tears are material state, never scripted events. One strike law governs
  capture and fracture for every target kind.
- **Matter from the field.** The arrow flies a 3D soliton mode of the
  Gross–Pitaevskii field (the linear control disperses; the soliton holds
  over the 26 m range). Agents follow the phase gradient ∇S — the nav
  distance field is just the S = distance slice. A shared-phase swarm
  settles into a carrier field's nodal valleys with zero per-agent steering
  (`--swarm`, rendered).
- **Algebra live, not decorative.** The camera orientation motor in
  Cl(3,0,1) is uploaded per frame and consumed in-shader at every basis
  site; topology derivation is a single cached read keyed by the
  failed-link set.
- **Measured, not asserted.** GPU-timestamp bench at native 1080p measures
  p95 ≈ 12.2–13.8 ms ≤ 16.7 ms on the reference scene. Every v3 phase
  (P0–P7, [`plan.md`](./plan.md)) carries a falsifier and a ledger row in
  [`tasks.md`](./tasks.md); remaining open work is listed honestly in the
  whitepaper's Progress/Open section.

## The theory under it (the short version)

The engine follows Bohm & Hiley's implicate order: the field is primary,
surfaces and cameras are explicate projections of it. Three ideas do real
work:

- **Guidance by form (p = ∇S).** Bodies ride the phase gradient the way
  Bohmian trajectories ride the wavefunction's phase. The field carries
  phase only; bodies book their own power. Doubling the field's amplitude
  must change no path — that invariance is an automated gate.
- **Form, not magnitude.** Responses are degree-0 in amplitude: a caustic
  is a Jacobian ratio, a crease follows strain direction, a crack follows
  stress. Brightness is not structure.
- **Capture and fission as one lifecycle.** Pickup, breach, and anneal are
  one law (capture / fission / recapture), the same way shared phase
  coherence defines a "whole" — e.g. the swarm — without any member
  steering the others.

Honest structure: this is a classical field system using that formalism.
It does not claim quantum simulation.

## Try it

```bash
# Archery range: cloth tear, wood, brick fracture, soliton arrow, GI, doorway
cargo run -p dzog-play --profile fast --bin demo3d

# Probes (each prints its measured verdict)
cargo run -p dzog-play --profile fast --bin demo3d -- --bench    # GPU-timestamp p95
cargo run -p dzog-play --profile fast --bin demo3d -- --cloth    # tear + GPU emission
cargo run -p dzog-play --profile fast --bin demo3d -- --bot      # gameplay bot run
cargo run -p dzog-play --profile fast --bin demo3d -- --swarm    # shared-phase formation, rendered
cargo run -p dzog-play --profile fast --bin demo3d -- --fixture  # frozen parity fixture

# Breakout: Bevy window over the same field renderer
cargo run -p dzog-play --profile fast --bin rheo-breakout
```

`demo3d` is the material/light acceptance test; `rheo-breakout` is the
gameplay test (Bevy owns window/input/presentation; game law lives in
`rheo-dzog`, the field in `rheo-dzog-render`). The demo3d window opens at
1080p with a slow attract push-in toward the cloth target — any input
takes over instantly (`DEMO3D_NO_ATTRACT=1` disables it). Recordings land
in `out/` as indexed MP4s.

## Layout

```text
crates/rheo-dzog          field state and equations: GPE/Madelung, shells, material process
crates/rheo-dzog-render   the renderer: observed pages, BVH, GI cascade, GPU cloth expansion/refit
crates/dzog-play          player binaries: demo3d range, rheo-breakout
crates/rheo-{evidence,bundle,ingest,track,motion,geometry,relations,metrics,cli,bench}
                          offline evidence pipeline (video → observed pages/support)
```

`rheo-algebra` (the Clifford/PGA algebra) is the sibling standalone repo
at `../rheo-algebra` (https://github.com/jadbox/rheo-algebra-rs), linked
by path during development.

More: [`docs/whitepaper.md`](./docs/whitepaper.md) (design truth),
[`docs/philosophy.md`](./docs/philosophy.md), [`tasks.md`](./tasks.md)
(measured evidence).
