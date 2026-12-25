# Dzog3d

![Dzog3d field optics hall with a reflective mirror sphere, a translucent green glass sphere casting a caustic, concentric wood and cloth targets, glowing lanterns, and a doorway opening onto the terrace](./docs/images/hero_demo3d.png)

Dzog is a single-field renderer: every observed view enfolds its radiance and occupancy into one support, and every frame is that field unfolded along the observer's rays — geometry and light are two faces of the same field, and provenance alone separates what was seen from what was inferred.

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
- **The implicate order, honestly.** The one field is a *representation* of
  the implicate order, not the implicate itself. The implicate is the
  undivided whole; the field's phase/`Q` is the subtle representation; the
  caustic, refraction, and geometry are explicate projections. The elevation:
  the pre-space (regions/contact/apertures) primary — now the demo renderer's
  support authority, bit-exact indoors and outdoors (0 / 921,600 px); an
  explicit `EnfoldedFrame` record whose unfold/enfold round-trips the clock
  (step/dt), pages, per-region provenance, active set and support; the pilot
  wave (`∇S`/`Q`) guiding matter as well as light — one 3D `PilotField` law for
  capsules, projectiles, bulk/cloth and the swarm (`--pilot-body` 1.000 vs 0.000);
  provenance as the enfolded record — a sparse per-region record (origin,
  generation, age) that unfolds into the per-pixel channel (`--bot` mismatch 0);
  the whole's consistency as an invariant — contacts derived from the one
  complex (24273 fine, 6008 coarse), one clock cadence, and no local evidence
  upgrade. The demo shows the relationship — whole → subtle form →
  explicate forms — and is honest that a visible form is already explicate.
- **Measured, not asserted.** GPU-timestamp bench at native 1080p measures
  p95 ≈ 12.2–13.8 ms ≤ 16.7 ms on the reference scene. Every v3 phase
  (P0–P7, [`plan.md`](./plan.md)) carries a falsifier and a ledger row in
  [`tasks.md`](./tasks.md); remaining open work is listed honestly in the
  whitepaper's Progress/Open section.

## The theory under it (the short version)

The engine takes its structure from *The Undivided Universe* (1993) by David
Bohm and Basil Hiley: the field and its pre-space relations are primary, and
surfaces, light, and cameras are explicate projections of them. Several ideas
from the book do real work here (details and formal equations live in
[`docs/whitepaper.md`](./docs/whitepaper.md)):

- **Holomovement, implicate and explicate order.** Bohm describes physical
  reality as an undivided flowing whole (*holomovement*) where structure is
  *enfolded* across the whole (implicate order) and *unfolded* into distinct
  manifest forms (explicate order). Dzog mirrors this by keeping one
  `Field–Region Complex`, one active set, and one clock: geometry, light,
  media, and cameras are projections of that single support, not separate
  cached worlds.
- **Enfoldment and unfoldment.** An explicit `EnfoldedFrame` round-trips
  clock state, observed pages, support, active set, and sparse per-region
  provenance. Dynamic geometry and debris unfold from compact rest records
  into motion and re-enfold back into the same representation when settled.
- **Active information (`Q = -∇²R/R`) and form over amplitude.** Writing a
  pilot wave as `ψ = R e^{iS/ħ}`, Bohm's quantum potential
  `Q = -(ħ²/2m) ∇²R/R` depends only on the *form* of `R` (its curvature
  relative to amplitude), staying invariant under uniform rescaling
  `R ↦ c·R`. Dzog uses degree-0 `Q = -∇²R/R` directly in structural collapse
  to find where coherence fails, and keeps optical/material responses
  degree-0 in amplitude: a caustic is a Jacobian ratio, a crease follows
  strain direction, a crack follows stress. Brightness is not structure.
- **Guidance (`p = ∇S` and `-∇R`).** Bodies ride the phase gradient
  `p = ∇S` the way Bohmian trajectories follow a wavefunction's phase — the
  soliton arrow, navigation slices, and shared-phase swarm share one
  `PilotField` law, and doubling the field's amplitude must change no path
  (an automated gate). In structural collapse, `-∇R` biases the topple
  direction toward lost support.
- **Pre-space p-sets and contact matrices.** In Hiley's algebraic pre-space
  (*The Undivided Universe*, §15.10), extended regions `R_i` carry projected
  field quantities (`p`-sets `e_i^p`) linked by a sparse contact matrix
  `C_ij` rather than assuming a global Cartesian grid. Locally connected
  contacts yield explicate geometry and apertures; Dzog treats the
  region/contact/aperture complex as its primary support authority, and the
  authoritative `Holomovement v2` plan in `docs/whitepaper.md` tracks the
  broader move to explicit p-sets and dual transforms (`α^p_q`, `M^j_i`).
- **Capture and fission as one lifecycle.** Pickup, breach, and anneal share
  one capture/fission/recapture law, and shared phase coherence defines a
  "whole" (e.g. the swarm) without per-member steering rules.

Honest boundary: this is a classical GPU field engine inspired by the
Bohm–Hiley formalism, not a quantum simulation. It makes no claim of
Planck-scale physics, and `docs/whitepaper.md` explicitly records where the
current implementation remains a classical-limit projection.

## Level destruction

![Collapsed west brick outbuilding rendered as disjoint slope-aligned brick and timber/slate roof rubble resting on its concrete plinth, with fresh-cut porous clay edges and intact plaster, corrugated metal, glass, and brick targets behind it](./docs/images/destruction_west_rubble.jpg)

Walls, roofs, outbuildings, and terrace targets use one lazy lifecycle on
`HolonComplex` with no pre-cut "destructible" patches or per-building
scripts:

- **Enfolded ⇄ Unfolded → Re-enfolded.**
  - *Enfolded (rest):* intact structures live in static `HolonRegion` /
    `Panel` pages and compact templates with zero integration or physics
    cost.
  - *Unfolded (active):* an impact, wall breach, or support loss unfolds
    only the affected patch into closed-form GPU fracture shards
    (`fracture_wave.wgsl`: `WaveSeedGpu` + `ShardTemplateGpu`), keeping
    rest-space coordinates in `corner0.w` (`2.0` exterior, `3.0` fresh-cut
    interior) for a zero-seam wake-up with no texture swimming.
  - *Re-enfolded (settled):* settled rubble stays in the same
    `ShardTemplateGpu` representation and records compact entries in
    `ResidualStore` (bounded by `MAX_ACTIVE_DEBRIS` / `MAX_RESIDUAL_RUBBLE`),
    stamping occupied bounds back into `FieldSupport` / `HolonComplex` so
    shadows and traversal track the rubble. Subsequent impacts re-unfold
    nearby residuals into active debris.
- **`StructureField` implicate collapse.** Touching solid panels (excluding
  foundation plinths) discretize onto a coarse 3D lattice (`CELL = 0.55 m`).
  A coherence amplitude `R(x)` relaxes from grounded anchors (`R = 1`)
  around missing debris voids (`R = ε`). Degree-0 active information
  `Q(x) = -∇²R/R` locates the failing hinge (`locus_q`), and `-∇R` sets the
  topple bias (`tilt_dir`). When dimensionless support ratios drop below
  threshold (`anchor_ratio < 0.72`, `support_ratio < 0.70`,
  `roof_support < 0.68`, or `corner_support < 0.62`), remaining walls, roof
  slabs, and chimney unfold together along the same `WaveSeedGpu` /
  `ResidualStore` pipeline.
- **Multi-material cleavage laws.** `FractureLawGpu::from_material(&MaterialSection)`
  projects cleavage behavior from the shared material boundary record with
  no material-type branching in the shader: running-bond brick half-bricks,
  jagged concrete spall, grain-aligned wood splinters, low-energy plaster
  punch-through, buckled ductile metal-sheet petals, radial glass dagger
  wedges (with caustic flash and frosted fresh-cut edges), and cloth/weave
  membranes.
- **Shared 3D `MatterField3D` debris dynamics (no 2.5D heightfield cheat).**
  Active shards unfold into `rheo_dzog::matter_field::MatterField3D` — a sparse
  3D cell-keyed field where bodies exchange real linear & angular momentum
  mid-air, collide with terrain/plinths/previously settled tilted rubble via
  inset oriented-box sample points, tip naturally from corner torques, and
  enfold back into the static field once in contact-supported equilibrium.
  Authoritative `(pos, quat, emission)` poses stream to `fracture_wave.wgsl`
  (`ShardPoseGpu`, binding 9) with zero duplicate physics math and zero settle
  snap. Pinned plastic metal dent flaps and cracked glass rim wedges stay
  anchored to their frames. Exterior collapsed rubble is stamped into the
  expanded world-domain `HolonComplex` (`[-12..20, -0.5..5.5, -2..38]`).
  Continuous meadow ground bounce and bidirectional open-portal GI coupling
  link the interior hall and exterior terrace across the doorway.

## Try it

```bash
# Archery range: cloth tear, wood, brick fracture, soliton arrow, GI, doorway
./demo3d.sh

# Record the scripted Phase 3 multi-material destruction showcase video
# (1920x1080 @ 30 fps, 34 s -> out/1447_demo3d_phase3_fixed_debris_34s.mp4:
#  cloth arrow rip, arrows into canvas target, brick breach, live implicate
#  building collapse, stucco punch, metal dent, glass shatter, pillar collapse,
#  lower-third beat captions + live UNFOLDED/REFOLDS HUD)
./demo3d.sh --showcase-video
./demo3d.sh --phase2-check     # dry-run checklist stills in /tmp/opencode/phase2_check

# Optional overrides for video output path, length, frame rate, and resolution:
DEMO3D_SHOWCASE_MP4=out/my_demo.mp4 DEMO3D_SHOWCASE_FPS=24 \
  DEMO3D_SHOWCASE_FRAMES=816 DEMO3D_SHOWCASE_W=1280 DEMO3D_SHOWCASE_H=720 \
  ./demo3d.sh --showcase-video

# Probes (each prints its measured verdict)
cargo run -p dzog-play --profile fast --bin demo3d -- --bench    # GPU-timestamp p95
cargo run -p dzog-play --profile fast --bin demo3d -- --cloth    # tear + GPU emission
cargo run -p dzog-play --profile fast --bin demo3d -- --bot      # gameplay bot run
cargo run -p dzog-play --profile fast --bin demo3d -- --swarm    # shared-phase formation, rendered
cargo run -p dzog-play --profile fast --bin demo3d -- --fixture  # frozen parity fixture

# Procedural night forest from a holon blueprint (renders out/1049_forest.mp4)
./forest.sh

# ZogCraft: living two-keeps diorama over the one field (game crate under zogcraft/)
cargo run -p zogcraft --profile fast --bin zogcraft -- --window
python3 zogcraft/scripts/zogate.py    # Z0 foundation gate + stills/bench report
# Record the living-war showcase (1440 frames, 1080p60, AV1 + procedural soundtrack -> out/1454_zogcraft_living_war_1080p60.mp4)
cargo run -p zogcraft --profile fast --bin zogcraft -- \
  --scenario zogcraft/scenarios/two_keeps_v0/seed.json \
  --script zogcraft/scenarios/two_keeps_v0/war_showcase_script.json \
  --video out/1454_zogcraft_living_war_1080p60.mp4 --frames 1440 --fps 60 --width 1920 --height 1080

# Breakout: Bevy window over the same field renderer
cargo run -p dzog-play --profile fast --bin rheo-breakout
```

`demo3d` is the material/light acceptance test; `rheo-breakout` is the
gameplay test (Bevy owns window/input/presentation; game law lives in
`rheo-dzog`, the field in `rheo-dzog-render`). The demo3d window opens at
1080p with a slow attract *tour* of the features (overview → glass/caustic
→ cloth target → terrace portal → waterfall; any input takes over
instantly, `DEMO3D_NO_ATTRACT=1` disables it). Recordings land in `out/`
as indexed MP4s.

## Video → world (`dzog-gen` + `dzog-play`)

Any walkthrough video becomes a playable world bundle — one field on one
support, unfolded by the same renderer (the generator is an iterative
solver: the support evolves against multi-view measurements and is
scored only on held-out camera projections):

```bash
# 1) Generate: SfM poses/tracks (COLMAP) -> evidence -> upright/gauge ->
#    primitives -> seeded bundle. --dense adds DepthPro2 metric depth
#    fused into the support (needs ~/.venvs/depthpro, see below).
cargo run -p dzog-play --profile fast --bin dzog-gen -- \
  sources/film-run.mp4 out/filmrun.lvl --work /tmp/filmrun_work

# 2) Play / free-roam / record
cargo run -p dzog-play --profile fast --bin dzog-play -- \
  --bundle out/filmrun.lvl --play --window
cargo run -p dzog-play --profile fast --bin dzog-play -- \
  --bundle out/filmrun.lvl --play --frames 120 --record-video out/filmrun_walk.mp4
```

The field's own support is also the walking surface (`--walk`): the seed's
horizontal planes propose floor heights, the density section chooses the one
it observed, and the plane is filled across the recorded camera envelope. A
kinematic body tours it and the gate line reports path length, clearance,
apertures and return:

```bash
cargo run -p dzog-play --profile fast --bin dzog-play -- \
  --bundle out/filmrun.lvl --play --walk --frames 240
```

The champion recipe travels with the bundle: `scripts/recipe_provenance.py
record` writes the stage commands, environment and per-stage SHA-256 beside
the packed file; `rebuild --check` replays it and compares the digest.

**Generator CLI, the control file for no-recompile experiments, environment
reference, and screenshot/MP4 recipes:**
[`crates/dzog-play/README.md`](crates/dzog-play/README.md).

Requirements: `ffmpeg` + `colmap` on PATH (SfM). The optional dense path
uses DepthPro2 (`~/.venvs/depthpro/bin/python`, torch CUDA; research-only
weights — scaffolding for the field, not a shipped dependency). The
scripted equivalent of the whole chain is
`scripts/reconstruct_video.sh`; measured evidence for every stage lives
in `tasks.md`'s ledger.

## QA, review and storage tooling

One warm entrypoint for day-to-day work (`scripts/qa.py`):

```bash
python3 scripts/qa.py build                 # fast dzog-gen / dzog-play / dzog-tool
python3 scripts/qa.py warm                  # demo3d --fixture warms the GPU shader cache
python3 scripts/qa.py test                  # warm cargo tests for product crates
python3 scripts/qa.py test --packages rheo-dzog,dzog-seed --no-warm
python3 scripts/qa.py gates --only lawful_projection_gate.py
python3 scripts/qa.py gates                 # wholeness, biome, observation, observed-contact, conformance, diversity
python3 scripts/qa.py clip out/<clip>.mp4 --out /tmp/opencode/review --ref source.png
python3 scripts/qa.py storage               # /mnt/storage/opencode usage + prune candidates
python3 scripts/rebuild_world.py --name q2 --bundle <bundle.lvl> --work <work> --out-dir /mnt/storage/opencode/world_build/q2 --clip
python3 scripts/world_contact_sheets.py --name q2 --report report.json --diagnostics diag.json --frames-dir work/level_frames
```

`scripts/review_clip.py` emits media metadata, luma/clip/frame-delta metrics
(JSON), a frame sheet, an optional source-vs-render pair, and a short preview
clip. `scripts/world_contact_sheets.py` renders structured source-region and
closed-chamber contact sheets; `scripts/rebuild_world.py` is the manifest
driven rebuild (observed world/report, `seed build`, unfold diagnostics,
contact sheets, optional clip with `--manifest/--trace`). `dzog-play` writes
`rheo-run-manifest/1` via `--manifest` and `rheo-play-trace/1` JSONL via
`--trace`. `scripts/storage_status.py` is dry-run only; heavy artifacts stay
under `/mnt/storage/opencode` (< 10 GB). Gates run sequentially without shell
pipes, so the real script exit code is preserved.

## Layout

```text
crates/rheo-dzog          field state and equations: GPE/Madelung, shells, material process
crates/rheo-dzog-render   the renderer: observed pages, BVH, GI cascade, GPU cloth expansion/refit
crates/dzog-play          player binaries: demo3d range, rheo-breakout, dzog-play, dzog-gen
zogcraft/                 ZogCraft game law, scenarios and gate over the one field (no engine deps)
crates/rheo-{evidence,bundle,ingest,track,motion,geometry,relations,metrics,cli,bench}
                          offline evidence pipeline (video → observed pages/support)
```

`rheo-algebra` (the Clifford/PGA algebra) is the sibling standalone repo
at `../rheo-algebra` (https://github.com/jadbox/rheo-algebra-rs), consumed
as the published crates.io `rheo-algebra 0.2.0`.

More: [`docs/whitepaper.md`](./docs/whitepaper.md) (design truth),
[`docs/philosophy.md`](./docs/philosophy.md), [`tasks.md`](./tasks.md)
(measured evidence).
