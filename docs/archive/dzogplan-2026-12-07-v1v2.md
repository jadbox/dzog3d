> **Superseded for direction.** This is the v1 system plan, kept for history and
> measurement provenance. The v2 plan is [`docs/whitepaper.md`](./whitepaper.md);
> read the whitepaper first. The v1 measured evidence remains in
> [`tasks_backup_2026-11-20.md`](../tasks_backup_2026-11-20.md).

# DzogPlan: the Rheo continuum field renderer

**Status:** point of truth for project direction and system design,
2026-11-20. Measured status and evidence live in [`tasks.md`](../tasks.md).
**Read with:** [`tasks.md`](../tasks.md), [`docs/implicate_model_whitepaper.md`](../../implicatemodel/docs/implicate_model_whitepaper.md), [`docs/brainstorming.md`](../../implicatemodel/docs/brainstorming.md), [`docs/implicate_model_philosophy.md`](./philosophy.md), [`docs/testingtips.md`](../../implicatemodel/docs/testingtips.md), [`docs/brainstorming/2026-11-15-pre-space-field-mechanics.md`](../../implicatemodel/docs/brainstorming/2026-11-15-pre-space-field-mechanics.md), and the dzoglang handbook [`../dzoglang/docs/field_first_whitepaper.md`](../../dzoglang2d/docs/field_first_whitepaper.md).

**Motto.** One evolving field, many lawful projections: one `FieldFrame`, one
`FieldSupport`, one active set, one provenance channel, one clock. Form, not
magnitude. Memory on the one support, not per-object timers. Composition by
relation, not per-game branches. Identity is provenance, not type. Observed
never upgrades; inference is labelled.

All renderer systems are sections of that one dynamic field. The motto is the
decision rule: a feature that needs a second frame/support/active set, a
per-object timer, a per-game branch, a type tag, or a provenance upgrade is
outside the design.

**Decision record.** Build an optional, GPU-only **Dzog continuum field** for
RheoPlay. It is not a second game runtime. It is one field with three strata
(local lattice, portal/spectral transport, structural complex), one
`FieldFrame`, one `FieldSupport`, one active set, one provenance channel, one
clock, one step, and one form law: degree-0 amplitude invariance, projected by
each stratum's native operator (scalar curvature/gradient, inverse ray-bundle
Jacobian, relative spectral contraction). All renderer systems are sections of
that one dynamic field; a second pass, mesh, active set, or provenance channel
is the falsifier. Observed modes remain kinematic; inferred/new modes become
dynamic. The 2D gate ships first; 3D is the same algebra with a sparse shell.

**Material direction (2026-11-18).** One material process, three projections. A
single `MaterialSection` (density, elastic tensor, plastic state, yield,
hardening, fracture energy, dissipation, damage) drives bulk solids (brick,
wood) through MLS-MPM, thin shells (cloth, banners) through a shell projection,
and projectiles through one coherent mode with a measured rigid limit. The
groupoid is the event/section composition; the soliton is a named stable
pattern, not a free label; an MPM particle is a quadrature sample, not an atom.
The scalar heightfield sheet and the rigid-projectile-only ontology are retired.
See §14.

**Current renderer (2026-11-19).** When observed geometry is present it is the
authority: one `FieldComplex` emits support and the observed BVH; the GPU traces
`observed_tris` / `observed_nodes`, and the synthetic registry is the fallback.
The scalar form projection (`rheo_dzog::form`) serves GPE, water normal, cloth
strain, crack path, medium/plume, and dust. A caustic is one
`RefractiveChart` receiver, shared by water and glass; its focus must be the
inverse ray-bundle Jacobian, not a fabricated `FormSample`. The per-pixel
caustic path is not the authority. `FormSample::focus` currently traps its
weight in **[0.5, 1.0]**; that bug is a hygiene gate. Surface relief is the one
height relation projected to normal and cavity; true displacement is the open
slice (tessellated observed section). Performance is the open gate: close glass
**31.09 ms**, room **35.27 ms**; §5.1 and §15.7 hold the partition and the
E1/E2 path. Game mechanics — heat, wetness, fuel, fire, agentic response — are
a later layer; the current work is demo3d rendering and destructible/cloth
physics. See [`tasks.md`](../tasks.md).

**What kind of renderer (2026-11-20).** Dzog is a deferred, hybrid
visibility/ray-cast field renderer: visibility resolves once over the one
observed geometry (a raster probe for the static observed section, BVH traces
for implicit and dynamic sections), then a per-pixel field resolve shades the
frame. It is not a path tracer, a Gaussian point-splat renderer, or a
raster-only pipeline. Structural shadows trace the same geometry (no
shadow-map atlas); diffuse GI is a Neumann/radiosity cascade on the one
support (no path-traced GI); colored media are Beer–Lambert; volumetrics are
single-scattering; caustics are the inverse ray-bundle Jacobian of the
refractive boundary; metals take one mirror ray; one deferred composite and
FXAA finish the frame.

What makes it unusual is the contract behind those projections: one evolving
field, one `FieldFrame`, one `FieldSupport`, one active set, one provenance
channel, one clock. Observed pixels are never upgraded by inference; a breach,
a tear, a lamp, or a viewpoint is a boundary or source change on the same
field, not a new renderer path. One `MaterialSection` projects into bulk,
thin-shell, and coherent-projectile response; response is degree-0 in
amplitude (form, not magnitude). There is no per-room GI solve, no second
cloth renderer, no shadow-map atlas, and no path tracer in the frame loop.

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

The current demo is the field-rendering harness (fixed panel/sphere/light/chart
caps); the observed BVH path is the production direction. The measured
partition, including the current deferred product path, is in §5.1 and §15.7,
and the authoritative status is [`tasks.md`](../tasks.md).

**Design lineage.** The architecture was settled through the reviews below;
their decisions are folded into §3, §13, §14, and §15, and the transcripts remain in
`../../implicatemodel/docs/brainstorming/`:

- 2026-11-16 open review — coupling, fit, representation, transport, compositing.
- 2026-11-16 Carmack/Hiley QWEN — three-axis fitness, position authority, Q deferred.
- 2026-11-16 remaining — form gain, core coherence, event groupoid, spectral certificate.
- 2026-11-16 algebraic transport — Hodge/DEC topology + certified ROM.
- 2026-11-17 unified field — one complex/frame/support/material/source/active/provenance.
- 2026-11-18 material process — one material record, bulk/shell/projectile projections.
- 2026-11-19 form/memory/harmony — one form law, F1 projections, F2–F5 ladder.
- 2026-11-19 neon proposal — E1/E2, degree-0 form law, heat-first F2, two showcases.

**Scope.** This document is system design and philosophy. Task IDs, status,
and measured evidence live in [`tasks.md`](../tasks.md) and
`../../implicatemodel/docs/ledgers/`; the meeting transcripts live in
`../../implicatemodel/docs/brainstorming/`.

**Structure.** §0 is the summary; §1–§2 the starting point and rationale; §3
the architecture; §4 the contracts; §5 the budget; §6 the code layout; §7–§9
the phase order, verification, risks, and stop rules; §10–§11 references and
principles; §12–§15 the local-section, unified-process, material-process, and
form/memory extensions.

**Code location.** The engine is this project. `rheo-algebra` remains in
[`../../implicatemodel`](../../implicatemodel) and is linked here by path.
Paths in §6 describe the pre-split tree; §14–§15 are the current material and
form directions.

---

## 0. The plan in one page

```text
source video
   |
   v
Rheo bundle + RRT          observation, evidence, programs, sections
   |
   v
one field state            local lattice + portal/spectral transport + complex
   |                       one FieldFrame, one clock, one provenance
   v
one step                   guidance -> local field -> global field ->
   |                       coupling -> reduce -> modes commit
   v
one renderer               observed appearance resolve + field shading;
                           one section, one support, one provenance
   |
   v
RheoPlay (optional --renderer dzog)
```

- **Optional.** `--renderer rheo` is the baseline. `--renderer dzog` enables the field. A field failure falls back to the baseline, never to a black frame.
- **Optional per dynamics class.** The base engine remains the game law. Pac-Man and SMB3 may be field-off or field-light; Bomberman, Doom, Quake, and Zelda are field-rich for explosions, light, acoustics, and some projectiles. A field-off source is a valid result, not a failure; an all-field-off corpus is not — the program gate requires at least one measured field-on win (§3.10).
- **Field-first, not lattice-first.** One field state and one law; the continuum is an optional representation. Pac-Man's cells, actors, and pellets are modes/relations in `field_law`; the wave lattice is an extra, not the definition.
- **GPU-first runtime.** No CPU solver pipeline ships. Verification uses analytic fixtures, a kernel-level reference (single step, not a solver), golden GPU traces, and invariants; a second full solver is not maintained. The existing `field_law` sparse authority stays CPU (measured 29 µs/100 modes); it is not a second continuum pipeline.
- **60 FPS at 1080p.** The field resolution is independent of the output resolution. 2D targets `512×288` cells; 3D targets **1–2 M active cells**, not a dense volume.
- **Active only.** Quiet bricks freeze; energy wakes them. A sleeping brick decays analytically, so waking does not resurrect stale energy.
- **Evidence-preserving.** The field never invents base colour, never writes `Observed`, and never overwrites an observed mode's trajectory.
- **Magical, but measured.** The player-facing quality is **form, not magnitude**: a normalized, degree-0 response guides the observed result, null-tested and scale-invariant. The experience contract gates causal attachment, material/room response, honesty, and continuity; “more glow” is not a feature.
- **One algebra.** PGA `Cl(3,0,1)` for geometry, a symplectic leapfrog for evolution, and a portal/spectral complex for room acoustics and light transport. 2D is the `d_z = 0` section of the same construction.
- **One form law.** Every consumer is degree-0 in amplitude: uniform scaling of
  the relation leaves the response unchanged. The projection is native to the
  stratum: scalar curvature/gradient, inverse ray-bundle Jacobian, or relative
  spectral contraction. Form is not a pass, a display gain, or a magnitude;
  forcing a Jacobian through `form::sample` is the category error (§15).
- **One process contract.** One `FieldFrame`, one `FieldSupport`, one
  `MaterialSection`, one excitation/source stream, one `TransportGraph`, one
  `ActiveSet`, one `Provenance`. Light and matter share support, material,
  boundary, sources, active set, and provenance; their propagators are two
  projections, not two runtimes (§13).
- **One material process, three projections.** Bulk solids, thin shells, and
  projectiles are projections of one `MaterialSection` on the same support,
  active set, provenance, and clock. MLS-MPM carries the bulk; a thin-shell
  projection carries cloth; a `ProjectileSection` carries a named coherent mode
  with a measured rigid limit. The groupoid is the event/section composition;
  the soliton is a named pattern, not a free label. See §14.
- **Views, not worlds.** A camera, split-screen player, or network peer is a
  projection of the one field. Multiplayer is designed for as a `ViewSet` over
  one field, one simulation active set per replica, and server authority; it is
  on hold until the single-player 1080p gate.
- **One GPU pipeline.** Production rendering/simulation is GPU-only; CPU
  paths are analytic references, offline fixtures, or diagnostics and never a
  second shipping pipeline. The performance gate is 60 fps at 1080p
  (p95 ≤16.7 ms).
- **2D first.** Pac-Man, SMB3, and Raptor are the gate. A 2D field that cannot preserve their rail and bot ladders is not ready for 3D.
- **Port, don't depend.** The dzoglang equations and kernels are ported into a new MIT-attributed `rheo-dzog` crate.

**Uncertainty:** the 3D and room-scale budgets below are planning targets, not
measurements; current p95 and gate evidence live in [`tasks.md`](../tasks.md).
Every phase has a measured falsifier; no estimate is a claim.

---

## 1. Starting point and gap

Rheo is an evidence-first reconstruction engine. The bundle is the product:
observed frames, cards/surfels, level/sector structure, appearance/behavior
sections, camera and display, and a program store. `field_law` is a sparse,
deterministic runtime field over modes and relations; the renderer is one
resolve over cards/surfels; the diagnostic is a rail/bot contract with one
report. Its stop rules already forbid a second world, per-game branches,
renderer coordinate constants, a dense 3D lattice, a neural pixel writer, and
invented `Observed`.

Dzog is a 2D GPU wave-matter engine: pressure, staggered velocity, Bohmian
guidance, material impedance/cohesion, boundary masks, and luminescence. It has
a saturating soliton law, Fresnel transport, Griffith-style erosion,
reaction-diffusion light, zero-readback body reduction, and material-tuned
audio. Its proof is 2D; it has no bundle, RRT, camera/section contract, or
observed-vs-inferred pixels.

The missing layer is a **continuum runtime** that:

1. is seeded by observed material, geometry, modes, and sections;
2. evolves local wave-matter physics at 60 Hz;
3. supports room-scale acoustics, light transport, projectiles through space,
   and destructible structure;
4. returns responses to the same modes the rest of the engine uses;
5. keeps provenance honest at every step;
6. fits in the 1080p60 budget;
7. projects one material record into bulk solids, thin shells, and projectiles
   without a per-material solver or a private active set.

That is the Dzog field.

## 2. Design review: Carmack and Hiley

This is the brainstorming method from [`docs/brainstorming.md`](../../implicatemodel/docs/brainstorming.md). The two voices are roleplay aids for tension, not claims about the people.

### 2.1 Context with numbers

- Output: 1920×1080 at 60 Hz = **16.7 ms** for everything.
- Existing base resolve: 3.1 ms for 6,284 cards at 1080p (measured, GPU path).
- 2D field candidate: 512×288 = 147,456 cells, 4 substeps, 5 passes ≈ 3 M cell-updates/frame.
- 3D field candidate: 1.5 M active cells, 4 substeps, 4 passes ≈ 24 M cell-updates/frame. At 64–160 bytes/update that is 1.5–3.8 GB/frame; at ~1 TB/s that is 1.5–3.8 ms before overhead.
- CFL at 10 cm cells and 343 m/s: `dt ≤ 0.5·0.1/343 ≈ 0.15 ms`, about **114 substeps** per 16.7 ms frame. A room-scale time-domain wave at centimetre resolution is not a 60 Hz game workload.

### 2.2 The tension

The CFL wall forces a choice: a room-scale time-domain wave is not a 60 Hz game
workload, so the global response is a portal/spectral/ROM constraint and the
local field is near-surface only. The authority rule is the second tension:
provenance, not type, decides whether the field may move a mode. The third is
fit: parameters come from the bundle, not hand-tuning. The design resolves
these in §3, §9.2, and the phase gates.

### 2.3 Critique

**Carmack is right** about the CFL wall, the rebuild cost, and the danger of an unmeasured sparse indirection. A 60 Hz room-scale time-domain wave at centimetre resolution is not feasible; the plan must not pretend otherwise.

**Hiley is right** that the room is a global constraint, not a bigger grid, and that the local/global split is one field with two unfoldings, not two worlds. Portal/spectral transport is the only practical route to room acoustics and GI at 60 Hz.

**Both miss** two things. First, the **fit** problem: the field parameters must be derived from the bundle, not hand-tuned per game. A field that looks good on Asteroids and is tuned by hand for SMB3 is a demo, not an engine. Second, the **render honesty** problem: a field can produce beautiful light that is not observed. The renderer must modulate observed radiance, not replace it, and the diagnostic must compare against the base renderer as a control.

### 2.4 What changes

1. **Three strata, one state.** Local lattice, portal/spectral transport, structural complex. One `FieldFrame`, one `FieldSupport`, one active set, one clock, one provenance, one `step`.
2. **Authority by provenance.** Observed/mirrored modes are kinematic; inferred/new modes are dynamic. A branch changes provenance, not engine.
3. **Portal/spectral global stratum.** Portal transport and light transport are computed on the observed complex; low modes are an option for simple closed rooms. A free-field fallback covers `Unknown` rooms.
4. **Sparse local stratum.** Active bricks only, with an explicit halo/indirection bake-off. No global fine 3D volume.
5. **Evidence-preserving shading.** The base appearance is always the bundle's cards/surfels. The field adds light, stress, refraction, and debug lenses only.
6. **2D gate first, same algebra.** No 2D-only solver.
7. **Fit and control.** Field parameters come from the bundle with a held-out residual; the base renderer is the null control.

### 2.5 Falsifier

The plan is wrong if any of these fail:

- The 2D field cannot preserve the Pac-Man/SMB3/Raptor rail and bot ladders with no invented structure.
- The 3D field cannot hold 1.5 M active cells and a bullet across a room in ≤6 ms on the target GPU.
- The portal/spectral response cannot reproduce a synthetic two-room portal response and a room's modal/decay reference within tolerance.
- A destroyed wall causes a visible audio/light discontinuity that cannot be crossfaded within the declared budget.
- The field renderer regresses the base on rail parity, shows no measurable form gain on observed dynamic events, or wins only by inventing unobserved content. An all-field-off corpus fails the program gate: at least one dynamics class on one gate source must pass field-on with measured gain (§3.10).

---

## 3. Architecture

### 3.1 One field, three strata

```text
FieldState
  frame      : FieldFrame (PGA motor + scale); shared by every stratum
  complex    : observed rooms/sectors/portals/surfaces, support, provenance
  local      : sparse bricks of continuum cells (p, v, L, material, prov)
  global     : portal transport + optional low modes + light probes
  modes      : the existing rheo field_law modes (identity, response, evidence)
  clock      : one simulation clock
  provenance : one channel; every value carries its origin
```

- **Complex** is the observed structure: chart cells, sectors/planes, surfels, occupancy, portals, material classes, support. It is the boundary/connectivity authority.
- **Local** is the fine continuum near surfaces, modes, projectiles, and recent energy. It is the nonlinear wave-matter process.
- **Global** is the room-scale transport and light field. It is the whole-field constraint.
- **Modes** remain the identity and response layer. The field never invents a mode without a response kernel and a provenance label.

Implementation: the existing `Field` gains `continuum: Option<ContinuumState>`. `field_law` remains the mode/relation authority; the continuum is an optional kernel. The rest of the engine does not branch on its presence beyond choosing the renderer and the step path.

The three strata are not three runtimes:

- They share one `FieldFrame`; a world point has one coordinate in all three.
- They share one clock; no stratum advances independently.
- They share one `step`; the order is fixed.
- They share one snapshot/branch/digest; a branch clones all three.
- They share one provenance channel; no stratum can upgrade another's evidence.
- The renderer reads a section; it does not know which stratum produced a value.
- No stratum has its own game rules, spawn table, or camera.

### 3.1.1 One FieldFrame, one FieldSupport, one active set

The unification is **not one scalar equation**. It is one frame, one support,
one active set, one provenance, and one clock; the strata keep their own
equations.

```text
FieldSupport
  frame      : FieldFrame
  occupancy  : free space / wall / aperture / medium
  apertures  : portals/doors as relations, not room borders
  active     : sparse active set (bricks/cells)
  provenance : observed/inferred/unknown support
```

- The support is built from the observed structural complex. Missing support is
  `Unknown`; it is never invented free space.
- Every stratum samples the same support. Resolutions may differ: matter uses
  8³ bricks, GI uses coarse bricks, optical/scatter use medium cells. Different
  sampling is not a private spatial partition.
- Room, sector, and portal ids are **labels and relations** for provenance,
  visibility, and debug. They are not transport partitions.
- Bricks, atlases, charts, and grids are explications/accelerations of the one
  support. A local chart is a section, not a separate world.
- The active set is a projection; eviction and `Stale` are honest limits.

| Stratum | Variables | Native equation | Sampling |
|---|---|---|---|
| Support/structural | occupancy, aperture, medium | structural relation | sparse active |
| Matter | `ψ = R e^{iS/ħ}`, `Q`, `v`, modes | GPE / Madelung | 8³ bricks |
| GI/radiance | diffuse radiance | classical radiosity / Neumann cascade | coarse bricks + charts |
| Optical medium | RGB extinction | Beer–Lambert | medium cells |
| Volumetric scatter | density, albedo, source | single-scattering transport | medium cells |
| Material | density, elastic tensor, plastic state, yield, hardening, fracture energy, dissipation, damage, impedance, IOR, absorption, emission, cohesion, restitution, friction | constitutive/failure + boundary relation | material cells/charts; one record |
| Excitation/source | power, spectrum, coherence, support | source relation | mode/chart/brick |
| Views | camera, visibility, importance | projection | per-view render residency |
| Modes/provenance | identity, response, evidence | `field_law` | mode list |

**One form law across the strata.** The invariant is degree-0 amplitude
invariance: a uniform scaling of the relation leaves the normalized response
unchanged. The projection is native to the stratum: scalar fields use
`form::sample` (support concavity, water height, shell strain, damage ridge,
medium density, terrain height); refractive transport uses the inverse
ray-bundle Jacobian; the GI cascade uses relative spectral contraction. A
feature that needs a display gain or a new pass to expose its form is the
falsifier (§15).

**Material response is a projection, not a new world.** The same
`MaterialSection` is read by bulk solids (MLS-MPM), thin shells (shell
projection), projectiles (coherent mode/rigid limit), contact, radiance, and
optics. The equations differ; the support, active set, provenance, and clock do
not. One material record; one active set; one provenance. A per-material private
solver or active set is the falsifier (§14).

**Purity gate.** No transport operator may branch on a room/sector id. No
stratum may own a private spatial grid. One `FieldFrame`, one `FieldSupport`,
one active set, one provenance, one clock. A per-sector brick allocation is an
acceleration only if the transport operator still sees one support graph.

**2D/3D.** The 2D case is the `d_z = 0` section of the same support and the same
stratum contract; it is not a second renderer.

### 3.1.2 Scaling the one field: pages, clipmaps, and outdoor boundaries

A Quake 2 level with dozens of rooms and a WoW-like outdoor terrain cannot be a
single dense volume, and must not become per-room fields. The one field scales
by **hierarchical explication**:

```text
FieldFrame (floating origin)
  page table      : sparse hash/clipmap rings keyed in frame
  pages           : support + GI + optical + scatter + provenance
  page LOD        : far 8–16 m, mid 2–4 m, near 0.5–1 m
  charts          : 16³ local sections around emitters, portals, thin geometry
  active set      : one residency manager, priority + budget
  fallback        : coarser page/global field, labelled Stale
  unloaded        : Unknown, never invented
```

- **A field page is not a room.** A page is a local section of the one
  `FieldSupport`; it may span half a room, several rooms, a doorway, a cave
  mouth, or open terrain. Page keys are frame coordinates, not game ids.
- **The support is a mip/clipmap.** Occupancy, apertures, terrain, and medium
  exist at several resolutions; coarse far, finer near; local charts refine
  emitters, portals, and thin geometry. One support relation; several sampling
  resolutions.
- **One active set.** One residency manager selects pages/bricks/charts by
  visibility, camera distance/screen coverage, light influence, recent energy,
  and door/destruction state. It has a bounded budget and hysteresis. Evicted
  pages fall back to a coarser field and are `Stale`; unloaded pages are
  `Unknown`. No black frames.
- **One provenance.** Every page/cell carries origin: observed/declared support,
  inferred GI/occlusion, stale coarse, unknown unloaded. A streamed page cannot
  upgrade observed detail; the coarse far field is labelled, not presented as
  fine.
- **Outdoor boundary.** The sky/sun is a directional boundary field
  (irradiance/spectrum/angle), and aerial perspective is the outdoor medium.
  Terrain/heightfield is support. There is no "outdoor room"; a cave/building
  is a support aperture/page cluster.
- **Quake 2.** BSP/vis/PVS is observed structural/visibility data. Portals are
  apertures; doors and destruction change support; the one GI cascade crosses
  them. There is no per-room GI solve.
- **WoW-like outdoor.** A clipmap over terrain: far coarse field, near charts,
  sun/sky boundary, local lights. One field; no sector seams; time-of-day is a
  boundary parameter.
- **2D.** A 2D page is the `d_z = 0` section of the same support and contract.
  The page hierarchy is not 3D-only.

**Scale gates.** A synthetic many-room Quake 2 BSP scene (the 100-room count is
illustrative, not a required asset) and a 1–4 km outdoor terrain scene, camera
fly-through, doors, destruction, page streaming: one
frame/support, no room-id branch, p95 ≤16.7 ms at 1080p, memory under the page
budget, no black frames, `Stale`/`Unknown` labelled, no wall leak, LOD
transitions without pops/seams, and a reference patch within the declared error.

### 3.2 Authority by provenance

This is the load-bearing rule. It replaces a type branch (`Actor`/`Cell`/`Sprite`) with a relation.

| Mode origin | Authority | Field role |
|---|---|---|
| `Observed`, `Mirrored` | The mode's observed trajectory/state wins. | The field pushes, receives, and reports divergence. It cannot overwrite the observed pose. |
| `Inferred`, `Hypothesized` | The field's reduced response drives the mode. | The mode is an initial-value problem; a carried mode reads its position from the reduction (§3.2.1); its identity/provenance persists. |
| `NewInstance` | The response kernel that spawned it owns its rules; the field drives its continuous motion. | A bot projectile, a new body, a second player. |
| `Unsupported`, `Unknown` | No mode. | The field may carry inferred waves; the renderer must label them; gameplay is blocked by the existing `Unknown` rule. |

Consequences:

- **Rail replay**: observed modes are kinematic. The field is a responsive medium around them. A rail frame cannot be changed by the field, only shaded. This preserves source parity.
- **Bot/free play**: modes spawned by observed response kernels are `NewInstance`; the field drives them. This is the dzog behavior without a second world.
- **Counterfactual branch**: the branch changes the provenance of the body it branches (`Observed` → `Hypothesized`/`NewInstance`). The same present, the same law, a different world-line. The diagnostic can compare the branch to the source because the provenance says what is evidence and what is unfolding.
- **Field divergence**: if an observed mode's field response would move it, the divergence is a `StepReport` finding, not a silent position change. The rule is symmetric with the existing trace's authority/precedence edges.

Replay modes:

- `rail`: observed modes kinematic; the field is a responsive medium; the base render is source-exact.
- `bot`: modes spawned by observed response kernels are `NewInstance`; the field drives their continuous motion.
- `counterfactual`: the branched body changes provenance; the field drives the branch. The same present, the same law, a different world-line.

The renderer, field, and diagnostic never branch on the mode's name; they read provenance and response.

The field itself has cell provenance:

```text
Observed    the bundle has observed support for this cell/surface/material
Inferred    a lawful completion from observed relations (free space, continuation)
Hypothesized one coherent branch where several remain
Unknown     no evidence; the field may evolve it, but never present it as observed
```

A cell's provenance never increases by simulation. A deterministic evolution of `Observed` material is `Inferred`/`Mirrored`, not `Observed`. This is the same rule as the rest of Rheo.

### 3.2.1 Collision authority and continuum roles

**Collision.** Support, contact, impedance, and response are `field_law` relations. A Mario landing on a Goomba is a box/disc contact, a support check, and a response kernel in the sparse field; the continuum does not decide the hit. The continuum can supply near-field pressure, stress, luminescence, and fracture candidates to the response, but the contact normal/depth, the mode identity, and the observed/declared response stay in `field_law`. Reasons: a 10–20 cm lattice cannot resolve a 16 px sprite contact; contact must be deterministic and provenance-aware; the rail/bot gates depend on exact contact.

A dense-lattice contact authority would require a much finer local grid around the bodies and a different authority rule; it is out of scope for v1. For unobserved debris or `NewInstance` bodies, the continuum can emit contact/fracture candidates, but the mode kernel still commits them.

Contact geometry is representation-specific: grid/cell (`Chart2D`), sector/portal/ray (`Sector2_5D`), surfel/occupancy/capsule (`Surfel3D`). The continuum does not replace these; it adds near-field response. The contact authority is the representation's `field_law` adapter, not a game type. For `Dynamic` modes, contact is **swept** (segment/capsule vs adapter geometry) so a fast soliton cannot tunnel through a thin wall at 60 Hz. The sweep shares the adapter geometry; it is not a platformer branch.

**Material contact (2026-11-18).** For the solid/shell material process
(§3.8.1, §14), contact is one two-way impulse on the same support: the
projectile is a coherent mode with a measured rigid limit, the material solver
returns penetration/stress, and the mode kernel commits the identity/response.
The dense-lattice contact rule above still governs sprite-scale `field_law`
contact; it is not a second contact authority.

**Continuum roles.** `Projectile`, `Impact`, and `None` describe how the continuum participates in an object or event, not an entity type:

- `Projectile`: the continuum carries the object as a **named coherent mode** (a soliton of the local GPE) with a measured **rigid effective limit**; observed rail projectiles stay kinematic and the field carries their wake. The rigid body is a limit of the pattern, not a second ontology.
- `Impact`: the object stays a mode/base sprite; the impact seeds a local field burst (pressure, light, debris, fracture stress). This is the hitscan/fast-sprite case.
- `None`: the continuum does not represent that object or event; the base renderer is used.

**Position authority.** A carried mode has one position. For `Projectile` + `Dynamic` (inferred/new), the mode's position/velocity **is** a reduction of the continuum: the **core energy centroid within a support window around the predicted position**, with the soliton peak as fallback. `field_law` queries that position for support/contact and never integrates a second trajectory. For `Impact`/`None`, `field_law` integrates the mode and the continuum carries only the wake/burst. The reduce step returns *state* for carried modes and *force* for driven ones. The prediction is the previous reduced position plus its velocity·dt; a reduction-vs-prediction (or reduction-vs-rendered-anchor) divergence beyond ε is a `StepReport` finding, not a silent correction. The window and ε come from the mode's shape/radius and the field resolution, not a game constant.

The reduction also returns **core coherence** `κ_c`: the normalized shape/energy match between the field core and the mode's expected shape within the window. `FieldReduction` is valid only when `κ_c ≥ θ_c`; otherwise the mode falls back to `ModeIntegration`, the field carries the wake, and the finding names the transition. `θ_c` is derived from the mode shape and field resolution, not a game constant. A wake can never pose as a carried core.

The role is chosen by held-out fit, recorded by dynamics class in `rheo.continuum/1`, and consumed as data. It is not a game/entity branch and not a per-frame flag. A game may use several classes; §3.12 lists them.

During a step, the local field uses the previous reduced position for its moving boundary/source; the new reduction is committed after the field step. This is a one-step coupling, not a second integration.

### 3.3 The step

One deterministic step, one clock. The order is load-bearing:

```text
1. frame       update FieldFrame, camera-relative origin, brick keys
2. sources     project modes/events into the local and global strata
3. guidance    existing field_law guidance + action integration (CPU, sparse);
               the single guidance authority (continuum Q is v2, §3.4)
4. local       local substeps: velocity -> pressure/soliton ->
               luminescence -> cohesion/erosion
5. global      portal/sector reverb, optional low modes, light probes
6. coupling    local <-> global power-consistent exchange
7. reduce      per-mode state/force/torque/probe/event reduction (GPU);
               carried modes read position, driven modes read force
8. modes       existing support -> contact/impedance -> cohesion/fracture ->
               bounds -> phase, with continuum state/forces/probes applied
9. commit      observed modes keep authority; carried modes read the continuum
               reduction, driven modes integrate; provenance is written
10. digest     optional diagnostic digest; never in the hot path unless profiling
```

The continuum is an additional kernel inside the existing step, not a replacement. `field_law` remains the authority for support, contact, impedance, cohesion, fracture, bounds, and phase. The continuum supplies continuous state/forces, probes, material stress, and light; it does not own mode contact or response. A carried mode's position is the continuum reduction (§3.2.1); there is no second integration.

Local and global are a **scale decomposition of one field**, not two runtimes: the local stratum carries the high-frequency/near-field residual; the global stratum carries the low-frequency/far-field mean. The coupling is a **power-consistent interface**, not an exact-conservation claim. There are two coupling modes, selected by the global solver:

- **Modal global (spectral split):** the cutoff `k_c` is derived from the mode cap and the local Nyquist. A smooth raised-cosine transition avoids Gibbs ringing. The source is split by the same filter: low-pass into the modes, high-pass into the local field. The local stencil sees `p_global` as a background; the total stress `p_total = p_global + p_local` is used for material erosion and mode forces. The PML sits outside the observed shell, so wall reflection is resolved before it. The low-frequency source projection is the local→modes injection; the PML absorbs the high-frequency outgoing residual, which the low modes cannot carry, and books it as loss. Energy account: `E_local + E_modes + E_pml_loss + E_filter = E_source`.
- **Portal/IR global (early/late split):** the local field carries the early/direct field and impact sources; the PML outside the shell absorbs outgoing power. `P_reverb` is injected into the sector reverb bus; `P_pml_loss` is booked. The late reverb is added as an ambient pressure/light (a diffuse background), not a phase-coherent boundary. There is no `k_c`; the split is early/late. Energy account: `E_local + E_reverb + E_pml_loss = E_source`, with the reverb bus as a low-rank statistical representation of the late field.

Both modes are sections of the same acoustic energy, not two worlds. The gate is the same: drift ≤ 1%/s, no negative energy, no secular growth. The claim is **power-consistent**, not lossless. Light is accounted separately as radiance/flux transport with the same provenance and local/global split; it is not forced into the acoustic energy budget. Local substeps accumulate their source projection; the global transport integrates once per frame (or subcycles only when a portal delay requires it).

- `dt` is fixed within a run. The CFL bound is computed from the active material and the local resolution; the step refuses a non-finite or unstable state.
- Substep count is per-frame, not per-mode. v1 uses one uniform substep count chosen from the worst active brick; v2 adds two-rate bricks for vacuum vs active.
- No hash iteration decides state. Brick lists and contact pairs are ordered by key.
- The reduce→modes handoff is a **same-frame sync**: a small per-mode buffer (KB) is read once; its stall is measured and budgeted. Event/probe buffers not needed for the current step may be double-buffered. No full-field readback.

### 3.4 The local stratum

The local stratum is the dzog lattice, upgraded:

| Channel | Format (v1) | Meaning |
|---|---|---|
| `p` | `R32F` | Pressure at cell centres. |
| `v` | `RGBA16F` or 3×`R16F` | Staggered face velocity. |
| `L` | `R16F` | Reaction-diffusion exciton luminescence. |
| `material` | `RGBA16F` | `(ρ, K, γ, C)`; updated rarely. |
| `prov` | `R8` | Cell provenance. |

2D state lives in a 2D texture atlas or a storage buffer. 3D state lives in brick storage buffers (an `8³` brick plus a one-cell halo is 1,000 cells). The layout is a v1 bake-off; the loser is recorded. Do not allocate a global 3D texture for the fine field.

`Q` and the quadrature pair `(p_r, p_i)` are **deferred to v2**: they are not v1 state, and there is no `Q` pass and no pair-fallback conditional. v1 keeps active information as a **measurement**: `form_probe = -∇²R/R` on the real pressure envelope `R = √(p² + ε²)`, sampled at event/probe points in the reduce/diagnostic pass (or the shading pass), not written as a full-field channel and not a solver pass. The probe is time-averaged/low-passed over the event window; it is a form measurement, not a per-step control. The v2 quadrature pair removes the half-frequency ripple at zero crossings. It has no state channel, no feedback, and no separate pass; it feeds `form_gain` and the debug lens. Re-admission gate: a synthetic guidance fixture where `-∇Q` steering beats `field_law` guidance + `form_probe` on the same task (e.g. debris flow around obstacles). Until then `field_law` guidance is the single authority; the continuum supplies forces/probes, not a second guidance integrator. The v1 channel set is leaner; the bandwidth estimate is re-measured at P1.

- **Brick size:** 2D `16×16`; 3D `8×8×8`. One-cell halo.
- **Brick table:** a GPU storage buffer of brick keys and slots; a compact active list; indirect dispatch. CPU builds keys only when the camera/mode set changes; GPU scans activity every frame.
- **Halo vs indirection:** v1 implements both for the 3D brick boundary and measures. Halo refresh copies only active boundary faces; indirection adds one lookup per neighbor. The loser is recorded.
- **Activity metric:** `A = max(|p|/p_ref, |v|/v_ref, |L|/L_ref, |C-C_ref|, mode influence)`. A brick is active if `A > θ`, within `band` cells of an observed surface, or within the influence radius of an active mode. Quiet bricks freeze.
- **Sleep/wake:** a sleeping brick decays analytically by `exp(-γ_sleep Δt_sleep)`; on wake, it starts from the decayed state, not the stale state. Neighbor activity wakes a brick.
- **Moving brick set:** a projectile owns a capsule of bricks along its path. The set is allocated from a pool and released when the wake falls below threshold. The set is a view of the FieldFrame, not a new world.
- **Shell:** 3D bricks within `band` cells of an observed surfel/sector/plane. The shell is rebuilt incrementally as the camera/mode set moves.
- **CFL:** `Δt ≤ safety / (c_max √(Σ 1/Δx_i²))`, with `c_max = √(max K / min ρ)` over active cells. A brick whose material would force a smaller `Δt` is clamped or subcycled; the choice is recorded.

The local stratum is where solitons, impacts, fracture, Doppler wakes, and near-field light live. It is not where room-scale propagation lives; that is the global stratum.

### 3.5 The global stratum

The global stratum is the whole-field constraint. It has two transports: **acoustic** and **light**. It is not a bigger lattice; it is a representation selected by the complex's connectivity.

For a flat 2D chart with no room, portal, or light demand, the global stratum is dormant. It activates only when the bundle declares a room complex or a light demand. Pac-Man, SMB3, and Raptor do not pay for it in P1/P2.

Store modes, IRs, and probes in room-local coordinates; the `FieldFrame` maps them to world. A floating-origin rebase moves the frame, not the basis.

#### Solver by connectivity

| Connectivity | Default | Why |
|---|---|---|
| connected sectors/portals | portal transport + sector reverb (precomputed IR or algorithmic) | direct path, diffraction, transmission, occlusion; cheap runtime |
| simple closed room | optional low-frequency modal (`M` modes) | low-frequency coloration where a few modes pay |
| open/unknown | free-field fallback (analytic Green's function or coarse `32³`/`64³`) | no room basis; label `Inferred`/`Unknown` |
| validation | coarse FDTD offline | reference IR/RT60; not a runtime default |

The solver choice is data (the room graph), not code. No game name selects it. The reverb bus is a low-rank statistical representation of the late field, derived from the same complex; it is not a second world. The local field owns the near-field state; the bus owns only the late energy.

**Transport certificate (two layers).** The room response is not a bare low-rank spectrum and not a fat IR bank. It is a certificate with two layers:

1. **Structural layer (Hodge/DEC):** the room/portal complex, incidence/boundary operators, Betti numbers, harmonic forms, portal state, and a topology hash. It is discrete, robust, and detects when a portal/breach makes the room a new whole. The exact/coexact/harmonic split gives a stable cache key and detects trapped modes; persistent homology/Betti stability is the robustness check. It does not predict RT60.
2. **Response layer (certified ROM):** a reduced-order model of the transfer function over a declared domain — frequency band, source/receiver subspaces, material/geometry range — with an error bound and an exact/higher-fidelity fallback for out-of-domain queries. POD/SVD, rational Krylov, or balanced truncation are the candidates; the IR/modes are regenerated from the ROM and hash-verified.

The topology layer invalidates/tiers; the ROM predicts. A bare spectrum is not a certificate. Packing the ROM and regenerating the explication are a bake-off gated on IR/RT60/frequency-response error, load time, and hash equality; the loser is recorded. This is the shadow-manifold reading: the complex/spectrum is retained; the IR is one unfolding; the error bound keeps the unfolding honest.

Clifford Fourier transform is **not** a v1 transport dependency: for a scalar homogeneous wave equation ordinary Fourier already diagonalizes the operator, and the Clifford transform adds multivector components. It remains a research track for a problem with genuine geometric coupling.

#### Portal acoustics

- **Direct path:** sector graph + line of sight; gain, delay, low-pass.
- **Portal diffraction/transmission:** aperture state (open/closed/partial), accumulated attenuation.
- **Sector reverb:** precomputed IR or algorithmic; crossfade moving sources/listeners.
- **PML flux:** tagged with the local sector; the complex maps it to that sector's reverb bus and the portal graph.
- **Low modes (optional):** for a simple closed room, solve the low eigenpairs on the room complex:

  ```text
  (∇² + k_m²) φ_m = 0
  q̈_m + 2γ_m q̇_m + ω_m² q_m = F_m(t)
  F_m = ∫ s φ_m dV
  p(x,t) = Σ φ_m(x) q_m(t)
  ```

  `M` modes per room (start 64–128; cap by a measured budget). The runtime is damped oscillators with an exponential/exact integrator.
- **Moving sources/listeners** update sector membership and portal path, not a full solution.
- **Dynamic portals** (doors) update the portal state and crossfade.
- **Unknown rooms** use the free-field fallback and are labelled.

This is how room acoustics works at 60 Hz without a hundred substeps. It also gives the optional audio a physically grounded source.

**Time scale.** The local field may run at a declared `c_sim` for visual/game reasons; the global acoustics uses the real (or declared) sound speed. The audio/room response is driven by the event time, not by the local wake's visual speed. The difference is a declared scale, not a hidden physics claim; the diagnostic labels it.

#### Light transport

- The bundle's observed radiance is the base. The field never replaces it.
- Precompute a radiosity/transport operator or SH probe basis on the same complex. At runtime, dynamic emitters (`L`, impacts, projectiles) update a low-rank set of probe coefficients.
- Portal transfer carries light between rooms; occlusion is a relation, not a per-pixel ray march.
- **Scope:** diffuse/low-frequency dynamic light. Specular reflections, path-traced GI, and RTX parity remain the existing `Radiance` representation; this field does not claim them.
- If the source observed only one light state, dynamic relighting is `Inferred` and must be labelled. Do not invert albedo from one view.

#### Destruction

- A fracture changes the room boundary. The local field shows the crack/debris immediately; the mode kernel splits the structural mode deterministically.
- **Tiered rebuild (topology first):**
  - **topology change** (Betti number, harmonic form, or portal connectivity changes): a new whole; full rebuild;
  - same topology, large spectral change (`Δλ/λ > 0.20` reference): local patch + low-rank update or full rebuild;
  - same topology, small change (`Δλ/λ < 0.05`): boundary perturbation / rank-k update, no full rebuild.
  Topology is the primary test; the spectral thresholds are references, measured. A small dent does not rebuild the cathedral; a breach that changes the whole does.
- Mark the affected room's transport **dirty**. Rebuild asynchronously (CPU/GPU, off the render thread); double-buffer and crossfade.
- **`Stale` budget:** crossfade within a declared window (e.g., 250 ms reference; measure); if exceeded, keep the old response with an energy-leak model and a diagnostic line.
- Portal graph update and reverb/IR crossfade are one event; acoustics and GI share the complex, so there is one boundary change and one consequence.
- Coalesce invalidations per room; rebuild at most one room per frame. If the queue is behind, keep the old response with `Stale` and an energy-leak model; do not block.

**Discrete vs continuous destruction.** A block/cell/door state change (SMB3 brick, Bomberman block, Zelda pot, Doom door) is a `field_law`/program response; the continuum may seed the overpressure event, but the mode kernel commits the transition. Continuous fracture/breach (crack propagation, wall breach, collapsing crystal) is the continuum `C`/fracture path. Do not force a discrete block into a continuum fracture; do not fake a continuous breach with a block deletion.

The destruction sequence, in order:

1. Local overpressure erodes `C`; the brick emits a fracture candidate `(brick, cell, normal, energy)`.
2. The mode kernel applies the observed/declared response, splits the structural mode, and updates support.
3. Local bricks update material/support; debris/spall modes spawn with `Inferred`/`NewInstance` provenance.
4. The room's acoustic and light transports are invalidated together; they share the complex and portal graph.
5. The renderer shows the crack/debris immediately; audio/GI crossfade when the new response commits.
6. A bot in the affected region treats the new support as `Inferred` until the rebuild confirms it; no invisible-wall walk-through.

A fully destructible world adds one relation, not one system: a sparse
load/connectivity check on the same support. A cut removes support; the load
relation decides which disconnected component becomes debris; the transport
rebuild follows once. Support mutation is a sparse delta, not a bundle rewrite;
it persists across eviction with the memory store. Settled debris is promoted
to static support (or a compact residual), so a revisited world is not reset.
A living world adds one relation too: residuals spread and persist on the same
support, and a transition ignites or wets a cell because of those residuals,
not because a script says so. The support mutation/load/debris path is core
physics; the living channels are the later game-mechanics layer, not a
prerequisite for destruction.

Acoustics and GI share the same complex/portal graph. A wall change invalidates both, and the rebuild event carries both. This is the structure-process reading in code: one boundary change, one whole-field consequence. One graph, two transfer operators: a portal's acoustic aperture and optical aperture are separate material relations (a glass window transmits light and reflects sound). The topology is shared; the coefficients are not.

### 3.6 The structural complex

The complex is the observed structure that both the local and global strata query:

- 2D: chart cells, solidity, material class, support, portals.
- 2.5D: sectors, planes, portals, sector light, sprite depth.
- 3D: surfels, occupancy, surfaces, brushes, visibility.
- Radiance: observed radiance/light-transport support.

2.5D is stratified, not voxelized: a wall/plane is a **curtain**, the fine shell is a two-sided boundary layer, the volume fill is the traversable air, and a portal is an aperture. Do not invent a watertight 3D volume for a sector. The volume fill is a coarse brick set (e.g., 2× the shell cell size) allocated only where a mode or source needs bulk air/light; it is not a fine global volume.

It provides:

- **Boundary conditions** for the local field (wall planes, moving hulls, open portals).
- **Room identity** for the global transport.
- **Support/provenance** for every brick and mode.
- **Occlusion/portal relations** for acoustics and light.

The complex is not a third simulation. It is the observed geometry/connectivity that the strata unfold. It has no clock and no independent state beyond the field.

### 3.7 2D/3D unification: PGA, Clifford, symplectic

**Geometry: PGA `Cl(3,0,1)`.** Points, planes, lines, and motors. A `FieldFrame` is a motor `M` and a scale `s`:

```text
world = M (s · local) M̃
```

- A 2D scene is the `d_z = 0` plane section. The 2D chart cell, wall plane, and camera are the same PGA elements with zero `z`.
- A moving hull is a set of oriented planes with face velocities; the same boundary kernel works in 2D and 3D.
- The camera, bricks, transport modes/IRs/probes, surfels, and renderer share the frame. There is no per-representation origin. Rebase the frame when the camera travels far (floating origin), and rebase all strata in one event.

**Evolution: symplectic leapfrog.** The pair `(p, v)` is a Hamiltonian state. Yee staggering plus leapfrog is a symplectic integrator; exponential damping keeps it positive. The quadrature pair `(p_r, p_i)` and `Q = -∇²R/R` are the active-information extension, deferred to v2 (§3.4). This is the "two groupoids" reading: orthogonal Clifford for structure, symplectic for evolution. It is a design guide, not a claim of quantum simulation.

**Local state packing.** A generic 16-component multivector per cell is too expensive for a stencil. Pack the grade components the kernel uses (v1: scalar pressure, vector flux, scalar L; v2 adds phase/Q) into aligned textures. Use PGA at boundaries, frames, and transforms; use fixed-size scalar/vector math in the hot loop. This is the same discipline as a game engine using quaternions for transforms but floats for skinning.

**Global operators.** The complex supplies the operators: portal/transport for acoustics, radiosity/transport for light, and an optional low-mode spectrum for simple closed rooms. All are built on the same 2D/3D complex and share portals and provenance. This is the unifying move: 2D/3D, acoustics/GI, and destruction are transports/sections of one complex.

**Honesty boundary.** The engine is a classical nonlinear field simulation inspired by de Broglie, Bohm, and Hiley. It does not simulate quantum mechanics. "Quantum field" names the field-first nonlinear wave-matter mechanics, not amplitudes or Hilbert space.

### 3.8 The equations

The acoustic system below is the hydrodynamic (Madelung) limit of the adopted
complex field and the linear-limit fixture set; the primary field is the GPE in
the decision below.

Local acoustic/wave-matter law:

```text
ρ ∂v/∂t = -∇p - ρ γ v + f_ext
∂p/∂t = -K_eff ∇·v - γ p + f_nl(p) + s
f_nl(p) = β p / (1 + α p²) - κ p
K_eff = K max(0.35, 1 - χ p² / (1 + α p²))
```

- `β` self-focusing, `α` saturation ceiling, `κ` vacuum gate, `χ` Kerr lensing.
- `f_ext` is boundary work from moving modes, not a game script.
- `s` is a source (shot, impact, thruster, fracture).

Active information (v1 probe; v2 guidance — re-admission gate in §3.4):

```text
R = √(p_r² + p_i² + ε²)          // v2 quadrature; v1 probe uses R = √(p² + ε²)
Q = -∇²R / R
F_total = -κ_p ∇p - κ_Q ∇Q - m ∇Φ_g   // v2 guidance; v1 uses field_law guidance
```

- v1 `form_probe = -∇²R/R` on the real pressure is a **measurement**, fused into reduce/diagnostic; it feeds `form_gain`, not the stencil.
- v2 `Q` adds the quadrature pair and a guidance consumer; it is re-admitted only if it beats `field_law` guidance + `form_probe` on the guidance fixture.
- When re-admitted, `Q` is a potential consumed by that one kernel, never a parallel driver; it is scale-invariant in amplitude outside the vacuum floor and is not fed back into the hyperbolic stencil (that would add a third-order derivative and destabilize reflections).

**Decision (2026-11-16): one complex GPE/Madelung field.** The measured 2D
soliton failure retired the gain/lensing acoustic nonlinearity as the primary
local law. The local continuum is the complex scalar

```text
i ∂ψ/∂t = -½ ∇²ψ + V(x) ψ - g |ψ|² / (1 + σ |ψ|²) ψ
```

with the nonlinear term derived from a potential (no gain; energy-conserving).
The real `p/v` system above is the hydrodynamic (Madelung) reading of the same
field, not a second substance or a parallel solver.

This is the Carmack/Hiley consensus:

- Hiley: one process, particles as stable patterns. A second envelope field
  would be Cartesian dualism; the phase carries velocity and active information.
- Carmack: one local stencil, no global FFT; two floats per cell instead of four;
  2D and 3D share the same update. Sparse active bricks bound 3D cost. The
  explicit RK4 bound is `dt ≤ 1.4 safety / Σ dx⁻²`.
- A real scalar field has no stable static localized soliton in 2D/3D
  (Derrick); the complex field has exact 1D solitons and stable saturable 2D
  solitons.

Reference gate: `crates/rheo-dzog/src/gpe.rs` holds 1D and 2D solitons over
1,000 steps with norm and energy conserved (1D width -0.7%, velocity 0.296 vs
0.3; 2D width -0.2% / +0.2%, velocity 0.195 vs 0.2). The `g`/`sigma` fixture
exposed and fixed a defocusing sign; the earlier broad widths are
superseded. The acoustic
Fresnel/CFL/Doppler/parity/form-probe fixtures remain as the linear-limit
validation. The `rheo.continuum/1` schema migration to density/phase is P1.
Evidence: `../../implicatemodel/docs/ledgers/2026-11-16-rheo-dzog-p0.md`.

Material and response:

```text
c = √(K/ρ)                 Z = √(ρ K)
R_f = (Z₂ - Z₁)/(Z₂ + Z₁)  T_f = 2Z₂/(Z₂ + Z₁)
C' = max(0, C - η (|p| - p_yield) Δt)
C' = min(1, C + η_a R_stim L (1 - C) Δt)
```

One `Material` struct and one Fresnel formula serve both the mode kernel and the continuum. Contact restitution and tangential friction are fields of that record too: a pair takes the more dissipative restitution and the slipperier friction, so no projector, shell, or projectile carries a second coefficient. The continuum samples the same values; it does not define a second material law. The local `C` is a per-cell refinement of the mode's `Material.cohesion`; the reduction returns the minimum/mean over the mode's support, and the mode kernel applies the structural split. A mismatch between the two is a diagnostic finding, not a silent divergence.

Energy and stability:

```text
E_p = Σ p²/(2K) ΔV
E_k = Σ ½ ρ |v|² ΔV
H = E_p + E_k
Δt ≤ safety / (c_max √(Σ 1/Δx_i²))
```

Global low modes (optional, simple closed rooms):

```text
(∇² + k_m²) φ_m = 0
q̈_m + 2γ_m q̇_m + ω_m² q_m = F_m(t)
F_m = ∫ s φ_m dV
p(x,t) = Σ φ_m(x) q_m(t)
```

Coupling (power-consistent interface, two modes):

```text
modal:    source split: s_low = F(s), s_high = s - s_low
          local -> modes: F_m += ∫ s_low φ_m dV
          global -> local: p_b = p_global(x_b), v_b = -∇p_global/(ρ ω)
          PML absorbs high-frequency residual -> P_pml_loss (not injected)
          energy: E_local + E_modes + E_pml_loss + E_filter = E_source

portal:   local -> reverb: P_reverb = P_abs(PML) - P_pml_loss
          global -> local: p_late = reverb_ambient(x), diffuse, not phase-coherent
          energy: E_local + E_reverb + E_pml_loss = E_source
```

The modal cut is low/high; the portal cut is early/late. The PML sits outside the observed shell, so wall reflection is resolved before it. Both modes are filtered and power-consistent: the local high-frequency residual is not blindly fed back, and the PML/filter loss is booked. The gate is drift ≤ 1%/s, no negative energy, no secular growth. It is not an exact-conservation claim.

#### 3.8.1 Solid, shell, and projectile projections

The local GPE is the matter projection. A solid, a shell, and a projectile add
constitutive and failure state, not a second field. One `MaterialSection`
carries density, elastic tensor, plastic state, yield, hardening, fracture
energy, dissipation, and damage; bulk solids (MLS-MPM), thin shells, and the
coherent projectile read it on the same support, active set, provenance, and
clock. Contact is one two-way impulse; a hole, dent, or tear is material damage,
never a scripted edit. Dynamic section meshes refit into the observed BVH. §14
is the authoritative statement; the projection table is §14.3.

### 3.9 Rendering: evidence first, field second

The renderer has two layers:

1. **Base appearance**: the existing RheoRay card/surfel resolve at the native chart/record resolution, using observed textures and provenance. This is the only source of base colour. Textures are a **projection of the active set**: triangles carry a material index, a per-frame `material -> atlas tile` map resolves residence, and tile priority follows page residency (`Resident` before `Stale`/`Unknown`). Eviction rewrites the map and uploads the tile only; it never re-encodes page geometry. A material without a resident tile falls back to its observed mean colour.
2. **Field shading**: a deferred pass at 1080p that samples the field at the world position of each visible surface and modulates the base.

Field shading may add:

- **Emissive luminescence `L`** from impacts, stress, and soliton wakes.
- **Refraction/ripple** from pressure gradients, only where the material supports it (fluid, glass, heat haze). Default off for pixel art unless the source shows it.
- **Cracks/stress tint** from cohesion `C` and overpressure. The crack pattern is a physical field, not a texture overlay.
- **Guidance/debug lenses**: form probe (v1), `Q` (v2), Poynting flux, impedance, cohesion, provenance. Optional; not the product view.
- **Dynamic light from the global probes**: only where the observed radiance support allows; label `Inferred` when relighting.

**Colored media and transport.** Dynamic light may pass through a colored
optical medium. The field carries per-cell RGB extinction; direct light and
probe gathers multiply by the Beer–Lambert integral along the light segment.
A transmissive surface is one geometry primitive with a `PhysicalMaterial`
(transmission, IOR, absorption, emission) and an optional `SurfaceDetail`; the
renderer branches on the geometry and material relation, never on an object
name. The same `SurfaceDetail` relation displaces the visible boundary once the
section is tessellated and stamps the medium, so the visible glass and its
colored shadow are one field relation. No
shadow map and no per-object shadow flag.

Opaque occlusion is a **structural shadow ray**, not a raster shadow map. The
renderer queries the same observed section (or the synthetic panels, capsules,
spheres, and thin shells when no observed BVH is present) that produces the
visible scene; a cloth tear is support removal, and an opaque primitive blocks
it. Direct light casts these rays per frame; the GI probe field is
recomputed per frame on the GPU through the same structural/optical/spot
transport, followed by the energy-thresholded GI cascade in §12. The one-bounce
3×3×3 kernel is the first pass of that cascade, not a hard limit. The CPU probe
bake is a reference fixture.
`rheo-dzog::optics::OpticalField` owns the CPU media/transport law;
`rheo-dzog-render::room` mirrors the structural and optical query on the GPU.

**Dynamic material sections.** Bulk, shell, and projectile meshes/fragments are
part of the observed BVH the room already traces; the same lights, shadows, GI,
and target material see them. The frame never rebuilds the full scene BVH; a
dynamic section refits incrementally. No second cloth renderer and no product
readback.

**Metals and caustics.** A metal material (`metallic`, `roughness`) reflects
the same field with one mirror ray; there is no cubemap or second reflected
world. A transmissive boundary forms a **reciprocal light-path caustic** through
one `RefractiveChart` receiver, the same chart the water pool uses. The chart
carries the boundary normal/IOR/absorption, the finite emitter, the receiver
section, and the inverse ray-bundle Jacobian `|det DΦ|^-1` as its focus. One
boundary-transport operator covers water, glass, prisms, and heat shimmer; no
`lens_radius > 0` shape branch. The per-fragment `caustic_transport` is a
reference/diagnostic until the chart matches the close-view receiver, then it
is deleted. The GI is diffuse ambient and does not carry the caustic.

**Volumetric shafts.** The scatter field is a dynamic single-scattering source
field updated by a GPU compute pass from the same structural/optical transport;
it is not a screen-space god-ray blur and not a static bake. Spot lights carry a
direction and inner/outer cone; the field multiplies the same cone and
occlusion, so a lamp's beam is blocked by the steel sphere, tinted by the glass,
and interrupted by the rotating wire pyramid. The renderer integrates the
current field along the view ray with the view transmittance; the steel
reflection and glass transmission share the same atmosphere. A local
high-resolution chart around thin geometry resolves the wire cage's fog shadow;
the global field carries the broad room haze. Emitters can own local charts in
a shared atlas: the chart resolves the near-field halo that the coarse global
grid averages away, and a thin source-only plume models the emitter's local
density. Chart density tapers to zero at the chart boundary and blends into the
global field.

**Emissive sources.** A bulb is a general sphere with an emissive physical
material; the renderer must not draw a special-case light sprite. The surface
emission and the source relation (point/spot, radius, cone) are separate data
on the same light. The volumetric halo is the single-scattering/GI field
resolved by a per-emitter local chart, not a screen-space bloom. Emissive
spheres are sources, not occluders.

**Rooms and apertures.** A light carries a `room` relation and a scene may
declare a second room AABB and a doorway AABB. The direct pass, scatter compute,
GI direct pass, and FieldChart sources use a `portal_visible` segment:
same-side light is direct, cross-side light is admitted only if the segment
crosses the declared doorway. The GI cascade remains room-separated, so the portal is a
direct/scatter path, not a full global transport coupling. This is the
room-partition slice of the portal-first transport, not a portal solve. It lets
a rear room's candles warm the doorway while keeping the main room's exposure.

**Anti-aliasing.** The base render resolves to a linear HDR target; one compact
FXAA pass produces the final sRGB image. It is a presentation filter, not a
field, and does not carry provenance. TAA is not used in this slice: the
pyramid/arrow motion would need reprojection and history rejection.

**Composite law.** The base is observed; the field is a dynamic response:

```text
L_out = L_base + L_field_dynamic          (linear space)
static ambient: never re-lit
field light:    supported cells only; clamp to observed support
pixel art:      native-res shade -> palette quantize -> integer-nearest upscale
provenance:     per-pixel field bit -> Inferred/Relit, never Observed
```

The field does not re-light the static scene; it adds light from dynamic events (impacts, moving emitters, stress). Static ambient remains the observed base, which avoids double-lighting. A pixel whose colour changes because of field light carries the field provenance bit. Pixel-art sources use palette-aware quantization to observed colours; a bundle declares its palette/pixel-art status from the appearance section.

**Provenance join.** One lattice join across cell/mode/pixel/room; `Observed` cannot be upgraded by a join. Set the per-pixel field bit **iff the quantized output differs from the base** (pixel art: at least half a palette step; otherwise a declared radiance ε). A zero-contribution field sample must not taint an `Observed` pixel.

The renderer must not:

- Invent base colour or texture detail.
- Write `Observed` on a field-derived pixel.
- Draw over the HUD/display section.
- Replace the base resolve with a neural image.

2D presentation keeps the project rule: for pixel art, evaluate `L_base + L_field_dynamic` at the **native chart resolution**, quantize to the observed palette there, then integer-nearest upscale. One palette entry per texel block; the field is a relation on the texel, not a gradient across it. Non-pixel-art/3D presentation shades at output resolution with a depth-aware field sample. The field never resamples the base colour. Temporal reprojection is allowed for `L` only; base appearance is not temporally reprojected.

A field failure (NaN, missing brick, GPU timeout) falls back to the base renderer for that frame and writes a diagnostic event. The player never sees a black frame.

### 3.10 RRT and the program store

The RRT remains a proposer/ranker, not the field and not the renderer.

- **H1 candidate rank**: which material/response/field program explains this observed event.
- **H2 evidence**: observed/inferred/unknown for a field region; calibrated abstention.
- **H3 surface/program**: the complex/geometry program.
- **H4 response/policy**: the response kernel the field should execute.
- **H5 appearance**: view/phase/light coordinates for the renderer.

**Event groupoid.** The producer/fitter does not emit game events; it emits a groupoid of distinctions:

```text
Process { id, region, material, provenance }
Transition { source, target, relation: Contact|Impulse|Dent|Tear|Fracture|Light|Portal|Spawn|Phase,
             time, support, provenance }
EventGroupoid { processes, transitions }
```

A pellet, a stomp, a blast, a hitscan, a door, a dent, and a tear are different **relations**, not different engines. The RRT proposes relation kernels over transitions; the fitter estimates field parameters; the diagnostic composes a sequence (shoot → impact → light → fracture) without a game label.

Offline, the RRT may propose field parameters (`g, σ`, potential, soliton seeds, source strengths) and response kernels. A deterministic fitter verifies them on held-out events; the bundle records the residual and provenance. Runtime uses the compiled deterministic kernels; no network runs in the frame loop. An optional distilled ranker (≤16 ms) may be added only after the core gates, as a feature.

The fit is **dimensionless, tiered, and hierarchical**:

- Fix a reference density scale (`ρ_ref = 1`); do not fix every class density. Fit `c` per class. Fit an impedance contrast `Z` only when a calibrated reflection is observed; otherwise `Z` follows from the class density prior. If `Z` is free, `ρ = Z/c` is implied; report it.
- Tier 0 (per material class, shared across the bundle): `c`, `γ`; initial `C` from the class prior.
- Tier 1 (per event class): `p_yield`, `erosion_rate`, soliton width/velocity.
- Tier 2 (optional): `g, σ` only when the sensitivity/Fisher matrix says the data identifies them. The acoustic `β, α, κ, χ` mapping is retained only in the hydrodynamic-limit fixtures.
- Share class parameters across instances; fit instance deviations; report posterior uncertainty.
- A parameter the observation cannot distinguish is frozen at its prior and labelled `Inferred`. The held-out event is the test.

Fit loop:

```text
observed event (impact, bounce, projectile trail, fracture, light change)
   -> candidate parameters (RRT proposal or deterministic sweep)
   -> sensitivity/Fisher check: which directions are observable?
   -> replay the event through the local/global field
   -> held-out residual + three-axis verdict (rail_parity, response_gain, counterfactual_coherence)
   -> accept: write the continuum section; reject: keep the base renderer
```

The fit is per bundle, not per game code. This is how the renderer is "tuned to replay that game bundle" without a per-game branch.

**The fitness verdict is three-axis.** "Beat the base on held-out frames" conflates reconstruction with response and would disable the field on exactly the unobserved counterfactual events it exists for. The verdict separates them:

```text
rail_parity             field-on rail error <= base error + ε on the observed window
response_gain           held-out residual improvement on observed dynamic events
counterfactual_coherence  relation gates + synthetic reference on unobserved events; Inferred
```

- A class is enabled when `rail_parity` holds **and** (`response_gain > 0` **or** a declared interaction benefit with a passing synthetic control). Unobserved counterfactual content is never required to beat the base on source pixels — there is no source evidence to beat; it is judged by relations and labelled `Inferred`.
- A class that regresses the rail is refused; a bundle where the field loses is disabled by the report, not tuned.
- **Program gate:** at least one dynamics class on at least one gate source passes field-on with `form_gain` above the null margin and `response_gain > 0`. An all-field-off corpus fails the program gate; field-off per bundle remains valid. The 2D reference candidate is Raptor projectile/impact.

`response_gain` has a **form** term (primary) and an event term. The form term is Hiley’s active information made measurable:

```text
g_field = normalize(-∇ form_probe)       // guidance direction; or normalize(-∇p) fallback
g_obs   = observed event direction/flow, or the synthetic reference
form_gain = mean cos(g_field, g_obs) - mean cos(g_null, g_obs)
nulls: shifted field, shuffled field, amplitude-scaled field
```

`form_gain` is scale-invariant: amplitude ×2 must not change it. `response_gain = form_gain + event term`. A class with no declared form observable cannot be enabled.

| Class | Form observable | Event term | Null control |
|---|---|---|---|
| Projectile/impact | Normalized guidance direction (`-∇form_probe`/`-∇p`) vs observed wake/flow. | Event position/timing. | Shifted; shuffled; amplitude-scaled. |
| Explosion/light | Normalized `L`/guidance form vs observed light direction. | Event-region radiance residual. | Zero; uniform; amplitude-scaled. |
| Continuous destruction | Overpressure/crack normal vs observed fracture plane. | Topology/state parity. | Base state; block-deletion. |
| Acoustics | Portal/room form vs reference. | IR/RT60 or arrival/decay. | Dry/anechoic. |

The form gain must exceed the null by a declared margin (a permutation null at p95 is the default). A `response_gain` that only reflects a palette/tonemap change is not a gain; a form gain that changes under amplitude scaling is not form.

The field can also be a **teacher** for H4: counterfactual rollouts produce `(state, action, response)` tuples that train the response head offline. This is optional and must not create a runtime dependency.

No RRT output writes pixels or `Observed`. The deterministic kernel and the evidence gate dispose.

### 3.11 Provenance and `Unknown`

Every field value carries provenance. The renderer and diagnostic read it without branching on a game. One lattice join (never upgrade) applies across cell/mode/pixel/room; the per-pixel field bit is set iff the quantized output differs from the base.

- A field cell outside observed support is `Inferred` or `Unknown`; it can carry waves, but it cannot be presented as observed.
- A relit surface is `Inferred`/`Relit`; the observed radiance remains the base. A field-lit pixel carries a field provenance bit; static ambient pixels stay `Observed`.
- A fractured structure is `Inferred` (lawful consequence) or `Hypothesized` (multiple branches); it is not `Observed`.
- A room whose boundary changed is `Stale`/`Inferred` until the global transport commits.
- A bot body is `NewInstance`; a second player is `NewInstance`; a counterfactual branch is `Hypothesized`.
- `Unknown` is a valid field state. It is not black, magenta, or a crash; it is a labelled hole.

### 3.12 Hundreds of games: field participation by dynamics class

The continuum is not the game law. It is an optional kernel over the same field. The engine's generality comes from `field_law` (support/contact/response), the program store (discrete state/progression), and the sections (appearance/behavior/display/camera). Pac-Man's grid, pellets, and ghosts are already modes/relations in `field_law`; the continuum is an optional continuous kernel. Field-first does not mean every game pays for a wave lattice. The continuum adds continuous response only where the evidence supports it. Participation is chosen **per dynamics class**, not per game.

| Dynamics class | Examples | Authority | Continuum participation |
|---|---|---|---|
| Locomotion/support | Pac-Man grid, SMB3 walk/jump, Zelda walk, Doom/Quake move | `field_law` support/contact | `None` (optionally `Impact` dust/light) |
| Contact/melee | Mario stomp, Zelda sword, Bomberman touch | `field_law` contact/response | `Impact` only for a visible burst/light; contact is not continuum |
| Ballistic projectile | Zelda arrow, Doom/Quake rocket, Raptor shot | mode + `field_law` response; observed rail is kinematic | `Projectile` for inferred/new; wake only for observed |
| Hitscan/fast projectile | Doom pistol, Quake rail, laser | mode + `field_law` response | `Impact` |
| Explosion/blast | Bomberman bomb, Doom barrel, Quake rocket, Zelda bomb | `field_law` response + program | `Impact` (impulsive source) + global acoustics/light |
| Discrete destruction | SMB3 brick, Bomberman block, Zelda pot, Doom door | program/`field_law` state transition | `None` (the continuum may seed overpressure) |
| Continuous destruction | wall breach, crack propagation, collapsing crystal | `field_law` + continuum `C`/fracture | `Impact`/breach |
| Thin shell / cloth | cloth target, banner, curtain, flag | material projection (thin shell) | `Tear`/`Impulse`; the shell is the base, not a sprite |
| Plastic/brittle solid | wood target, brick wall, destructible prop | material projection (bulk) | `Dent`/`Fracture`; permanent strain/support removal |
| Coherent projectile | arrow, cannonball, rocket | material projection (coherent mode/rigid limit) | `Projectile`; the rigid body is a measured limit |
| Light | torch, explosion, cave, muzzle flash | appearance/light section | `Source`; dynamic-light-only composite |
| Acoustics | room, cave, explosion, footstep | global transport | `Source`; portal/reverb |
| Scripted/animating level | torch flicker, door, moving platform | program/phase | `None` for motion; `Source` for light; never mistake animation for agency |
| Progression/inventory/UI | keys, doors, score, menu | program/display | `None` |
| Fluid/ice/water | Zelda water/ice, Quake slime, SMB3 ice | `field_law` material/support | optional continuum flow/impedance response |

Consequences:

- Pac-Man and SMB3 may be **field-off** or field-light; that is a valid result, not a failure. The base engine already supports them.
- Bomberman, Doom, Quake, and Zelda are **field-rich** for explosions, light, acoustics, and some projectiles, while their grid/sector/portal/progression remains `field_law`/program.
- A game may use several classes; the field is enabled per class by the fitness report.
- No game name selects a class. The class is a relation of the dynamics, not a title.

Field-optional extras, if the evidence supports them: Pac-Man maze acoustics/light; SMB3 dust/impact/light; Zelda torch/water/ice; Bomberman chain blast/light; Doom/Quake explosions/light. These add response and atmosphere; they do not replace the game law.

**Future unification.** `Projectile` and `Impact` can become regimes of one excitation: free/sustained vs contact/impulsive, with a field-derived coherence scalar. v1 stores the role as a readout; P5 may replace the discrete role with a continuous excitation record if the soliton→impact transition fixture passes. The field law does not change.

### 3.13 Representation adapter: rank, contact, global solver

The bundle's representation selects the adapter; the adapter selects the contact geometry and the global solver. The continuum follows the adapter; it does not add a second contact authority.

| Representation | Rank | Contact/support authority | Global transport | Continuum |
|---|---|---|---|---|
| `Chart2D` | 2 | grid/cell + box/disc | dormant unless rooms/light | 2D local lattice |
| `Sector2_5D` | 3 with curtains | sector/portal + ray/sector | portal-first | shell + coarse fill |
| `Surfel3D` | 3 | surfel/occupancy + capsule/ray | portal/free-field | shell |
| `Radiance` | 3 | no contact | light transport | `L`/probes only |

Examples: Pac-Man/SMB3/Raptor → `Chart2D`; Bomberman/Zelda rooms/Doom/Wolf3D → `Sector2_5D`; Quake → `Surfel3D`; Quake II RTX → `Radiance`. The examples are gate sources, not code branches.

**What the adapter is, and is not.** It is a thin seam between the observed representation and the one field law. It supplies:

- frame/rank and the `FieldFrame` mapping;
- support/contact geometry (grid/cell, sector/portal/ray, surfel/occupancy/capsule);
- the global transport graph/probes (dormant, portal, surfel/free-field, radiance);
- appearance projection (card/surfel/radiance) and provenance mapping.

It does **not** supply dynamics, response kernels, scoring, progression, camera behavior, or game rules. Those stay in `field_law`, the program store, and the sections. The field law sees one `Space`/`Transport`/`Appearance` interface; the adapter is the projection into it. If an adapter needs a per-game branch, a new response kernel, or a second solver, the boundary is wrong. The test is a synthetic adapter: the same field-law tests must pass against it.

This is the same move as PGA: one algebra, different plane sections. The representation is a chart of the field, not a second field. One law, many charts; the chart changes the query geometry, not the dynamics.

If a game is mostly discrete (Pac-Man, SMB3), the continuum may be `None`; the base engine still plays it. If a game is mostly continuous (Quake, Bomberman blast), the continuum carries the response. Both are the same field law.

---

## 4. Contracts and data

### 4.1 `FieldFrame`

```text
FieldFrame {
  rank: 2 | 3
  origin: [f32; 3]          // camera-relative, floating origin
  scale: f32                // metres or chart units per field cell
  motor: [f32; 8]           // PGA motor: rotation + translation
  epoch: u64                // rebase counter
}
```

- Every stratum uses it. A brick key is an integer coordinate in the frame.
- The camera section, surfels/cards, transport modes/IRs, and renderer use the same transform.
- A rebase is one event; all strata move together. No stratum has a private origin.

Alignment walk-through for a bullet:

```text
world x(t)                    one FieldFrame
  | local brick key            floor((x - origin) / scale)
  | global source              project s(x,t) onto the room transport/modes
  | renderer sample            world -> frame -> field texture/probe
  | impact patch               new brick capsule at the hit point
```

The bullet's local wake, its room acoustic source, and its rendered light all use the same transform. There is no bullet-local origin, no room-local camera offset, and no renderer-side correction constant. That is the "proper alignment" the sparse strata need.

A room's modes/probes are stored in room-local coordinates and mapped through the same frame; a portal is a world-space relation between two room frames. A bullet crossing a portal changes its room source, not its world position.

### 4.2 `rheo.continuum/1` section

A bundle may carry one optional continuum section. Absence means the base renderer.

```json
{
  "schema": "rheo.continuum/1",
  "rank": 3,
  "frame": {"origin": [0, 0, 0], "scale": 1.0, "motor": [1,0,0,0,0,0,0,0]},
  "local": {
    "brick": [8, 8, 8],
    "band": 6,
    "resolution": 0.10,
    "activity": 0.02,
    "max_bricks": 4096,
    "substeps": 4
  },
  "global": {
    "kind": "portal",
    "rooms": 3,
    "portals": 5,
    "sector_reverb": "precomputed",
    "low_modes_per_room": 0,
    "transport_hash": "sha256:...",
    "topology_hash": "sha256:...",
    "betti": [1, 1, 0],
    "rom": {"kind": "pod", "rank": 32, "error_bound": 0.01, "fallback": "packed_ir"},
    "reconstruction_seed": 7,
    "modal_hash": null
  },
  "roles": [
    {"dynamics": "locomotion", "role": "none"},
    {"dynamics": "contact", "role": "impact"},
    {"dynamics": "projectile_ballistic", "role": "projectile"},
    {"dynamics": "projectile_hitscan", "role": "impact"},
    {"dynamics": "explosion", "role": "impact"},
    {"dynamics": "destruction_discrete", "role": "none"},
    {"dynamics": "destruction_continuous", "role": "impact"}
  ],
  "light": "source",
  "materials": [
    {"class": "stone", "density": 2.0, "bulk_modulus": 120.0,
     "damping": 0.8, "cohesion": 1.0, "provenance": "inferred"}
  ],
  "sources": [
    {"kind": "impact", "class": "stone", "strength": 0.7, "provenance": "observed"}
  ],
  "fit": {
    "tier": 1,
    "identified": ["g", "sigma"],
    "conditional": ["density_ratio"],
    "priors": ["bulk_modulus_ratio", "cohesion_0"],
    "residual": 0.041,
    "held_out": 0.052,
    "uncertainty": {"c": 0.02, "Z": 0.05},
    "provenance": "inferred"
  },
  "budget": {"sim_ms": 6.0, "shade_ms": 5.0, "active_cells": 1500000}
}
```

Rules:

- No game name, no per-game constant.
- Material classes come from observed appearance/behavior programs, not a title.
- `global.kind` is selected by the complex's connectivity: `portal` default, `modal` or `hybrid` only where the room supports it. The transport hash is the reproducibility check; a modal hash is optional.
- `roles` are dynamics classes, not game names. A hitscan is `impact`, not a forced soliton. The fit selects the role; the field is disabled where it loses. `light` is a source coupling, not a motion role. A `contact` role of `impact` means the continuum may add the visible burst/light of a contact; it does not decide the contact.
- The fit records identified parameters and priors separately. An unidentifiable parameter is not a measurement; it stays at its class prior and is labelled `Inferred`.
- The fit residual and held-out residual are recorded; the three-axis fitness verdict (§3.10) decides enablement: rail parity, form gain (plus event term) on observed events, counterfactual coherence. A class that regresses the rail is refused.
- The transport is a two-layer certificate: structural (`topology_hash`, `betti`) + response (`rom.kind/rank/error_bound/fallback`, `transport_hash`, `reconstruction_seed`). The IR/modes are regenerated deterministically and verified; the pack/regenerate load-time gate is in §3.5.
- `provenance` is per value, not per section.
- The adopted complex field (§3.8) extends the section with density/phase state, `potential`, `g`, and `sigma`; the migration is P1. The `rho/K/gamma` material fields remain the hydrodynamic mapping.

### 4.3 Brick table

```text
BrickTable {
  keys:      [i32; 3] per slot
  slot:      u32 per active key
  neighbor:  [u32; 6] per slot       // halo or indirection
  activity:  f32 per slot
  age:       f32 per slot
}
```

- Fixed capacity; allocate from a pool; evict the coldest brick when full.
- A brick's key is integer in `FieldFrame`; its world transform is derived from the frame.
- The active list is compacted on GPU; the dispatch is indirect.
- The CPU only builds/evicts keys when the mode/camera set changes; the per-frame scan is GPU.

### 4.4 Mode coupling

The existing `Field` modes gain an optional continuum coupling record:

```text
ContinuumCoupling {
  mode_id: u32
  role: Source | Boundary | Probe | Dynamic
  position_authority: FieldReduction | ModeIntegration
  radius: f32
  strength: f32
  provenance: Origin
}
```

- `Source`: injects an impulse/oscillation into the local/global field.
- `Boundary`: a moving hull/wall; the field sees its planes/velocity.
- `Probe`: a virtual microphone/pressure sample for audio/diagnostics.
- `Dynamic` + `FieldReduction`: a carried `Projectile` reads its position from the continuum core reduction; `field_law` never integrates a second trajectory.
- `Dynamic` + `ModeIntegration`: a driven mode integrates the reduced force; the continuum carries the wake.

The coupling is data; no mode type branch in the kernel. The provenance rule decides whether a `Dynamic` coupling is allowed; `position_authority` decides whether reduce returns state (carried) or force (driven).

### 4.5 Snapshot, branch, digest

- `FieldState` clone includes all three strata. A branch is a clone plus an action log. A continuum branch copies the **active set** (active bricks, modes, global transport state) and shares the frozen pool copy-on-write; it is a diagnostic/counterfactual feature, not a per-frame cost. The branch records the global transport epoch. No full-field clone is allowed in the frame loop; 8 futures from one present must fit a declared budget or the branch is limited to the player's active neighborhood.
- The digest covers the complex, local brick state, global mode state, modes, and provenance. It is computed only for diagnostics/branches, never per frame by default.
- Determinism: same backend + same actions + same seed → same digest. Cross-backend agreement is within a declared tolerance, not bit-exact.
- The active list is compacted with a deterministic prefix sum, not atomic append, so the dispatch order is stable. Fracture/impact events are double-buffered and consumed at the next fixed step boundary; a readback latency cannot change the simulation order.
- The global transport is part of the digest. An asynchronous rebuild commits as a new transport epoch; the branch records the epoch.

---

## 5. Performance

### 5.1 The 16.7 ms budget

| Stage | Target | Notes |
|---|---:|---|
| Base resolve | 3.0 ms | Existing GPU path measured 3.1 ms for 6,284 cards at 1080p. |
| Local field | 4.0 ms | 2D ~0.5 ms; 3D ~4 ms at 1.5 M active cells. |
| Global transport | 0.5 ms | Portal paths + topology + certified ROM + sector reverb. |
| Coupling/reduce | 0.7 ms | Mode forces/probes/events. |
| Field shading | 4.0 ms | Deferred 1080p, depth-aware, 6–8 samples. |
| Audio (optional) | 0.5 ms | Modal synth, 48 kHz. |
| Headroom | 4.0 ms | OS/compositor/Bevy/GC-free overhead. |
| **Total** | **≤16.7 ms** | p95, not mean. |

These are planning estimates. P1/P3 measure p95 on the target GPU and record the partition. If a stage misses, reduce active cells/resolution/substeps or fall back; do not raise the budget silently.

**Current harness (2026-11-19).** The 1080p60 gate is not met. `--look` close
glass reads p95 **31.09 ms**; the room baseline is **35.27 ms**; `--look
--performance` reads **20.52 ms** at 1440×810; `FrameBudget` holds **16.7 ms**
at scale **0.781** (1125×703 presented to 2560×1600). Before E2, two structural
shadow rays cost **12.5 ms**; the E2 scatter field-shadow slice cuts shadow
**11.2–11.5 → 6.35 ms**, and E1.2 cuts the glass **6.83 → 1.15 ms**. After
E1.2, `demo3d --e1` reads merged **29.99 ms**, base **25.94 ms**, trace
**8.29 ms**, base-shade **17.65 ms**, glass **1.15 ms**, field split
**4.05 ms**. The E1.4 raster probe is **0.31–0.49 ms** for the full-res
static observed section; the trace is **7.94–9.45 ms**. The merged fragment is
split into `shade_hit(ro, dir, hit)`, and the deferred path is a visibility
prepass over one depth support followed by one 64-byte/pixel G-buffer cell per
pixel. Fragment storage effects are not depth-gated, so pass two admits exactly
the owning fragment by an explicit depth-equality test; the prepass, not the
pipeline state, decides visibility. It runs at **20–22 ms** vs merged
**30 ms**, and differs from the merged frame in **0.18 %** of pixels
(>12/255, mean 0.12). Implicit sections keep the cell invalid and are shaded by
the one trace: raster and trace disagree on kind-6 ties at tube intersections,
so the cell is the wrong support for them. The observed raster also carried a
real defect: corner 0 of a smoothed triangle interpolated the face normal while
corners 1–2 used their boundary normals. Fixing that made the mirror ball exact
and left only a thin apex sliver. The product stays merged. Both top-8 light caps regressed and are
reverted. The measured partition is in [`tasks.md`](../tasks.md). This table is
the production target, not the current reading.

Portal reverb is not automatically 0.5 ms: a long per-source IR convolution is a budget item. Use a low-rank/parameterized sector reverb or a partitioned convolution with a measured tap cap; the row is a target, not a claim. The reduce→modes sync is part of the coupling/reduce row; its stall is measured, not hidden behind “zero readback.”

**Base budget is a prerequisite.** The base resolve is source-dependent. Raptor's 2D path is ~4 ms; SMB3's 2D level query was measured at 22–24 ms at 256×192 before optimization. A field cannot make a 60 FPS frame on a base that already misses it. P1 starts with a base budget check: if a source's base exceeds 8 ms, the 2D base moves to the GPU card/level path, or the 60 FPS claim is withheld for that source. The field renderer is not allowed to hide a base regression behind a pretty light pass.

**CFL is a configuration, not a constant.** The local field uses a declared wave-speed scale `c_sim`; the substep count is `ceil(Δt_frame / Δt_cfl)`. Defaults:

| Stratum | `dx` | `c_sim` | `Δt_cfl` | Substeps/frame |
|---|---:|---:|---:|---:|
| 2D chart | 1 cell | 120 cells/s | 4.17 ms | 4 |
| 3D shell | 0.20 m | 20 m/s | 5.00 ms | 4 |
| 3D shell (fine) | 0.10 m | 10 m/s | 5.00 ms | 4 |

If a scene needs `0.10 m` cells at `20 m/s`, the solver uses 8 substeps and the budget is re-measured. Realistic room acoustics is the global transport, not the local field. The 2D field is a game-scale wave, not a metric acoustic simulation; the chart sets the time scale.

### 5.2 GPU pipeline

```text
pass 0  frame/brick keys        CPU (small) -> GPU buffer
pass 1  activity/compact        scan active bricks, CFL, indirect count
pass 2  velocity                local v (Q/phase deferred to v2, §3.4)
pass 3  pressure + soliton      local p, nonlinearity, Kerr, damping, cohesion
pass 4  luminescence            local L
pass 5  global transport        portal paths, sector reverb, optional low modes, light probes
pass 6  coupling/reduce         local<->global, per-mode forces/probes/events, form probe
pass 7  shading/composite       base RGBA + field textures -> 1080p
pass 8  audio (optional)        modal samples -> sink
```

- Ping-pong storage textures; no read-write storage textures.
- Workgroup: 8×8 for 2D, 4×4×4 for 3D. No subgroup requirement; feature-detect if used.
- `dispatch_workgroups_indirect` for the active list; a GPU prefix sum compacts.
- Timestamp queries are optional; CPU frame timing is the fallback. No synchronous readback.
- Reduce→modes is a measured same-frame sync: a small per-mode buffer (KB) is read once. Other event/probe buffers may be double-buffered. No full-field readback; debug readback is opt-in.
- WGSL only; no CUDA/ROCm-specific kernels. Query device limits at startup; keep a conservative path.

### 5.3 Active-set and multirate

- **Active:** `A > θ` or near a surface/mode. Quiet bricks freeze.
- **Sleep decay:** `state *= exp(-γ_sleep Δt_sleep)` on wake.
- **Eviction:** coldest brick when the pool is full; a released brick's wake is gone.
- **Moving set:** projectiles own a capsule of bricks; the set follows the mode; no global wake.
- **Multirate (v2):** two rates (1× active, 1/4 quiet) with a conservative interface. A brick at a slower rate uses the neighbor's held state; the interface is a gate. v1 uses one rate for simplicity.
- **Coarse global:** the portal transport, reverb, and probes are not bricked; they are a low-rank global constraint. A free-field fallback may use a `32³`/`64³` coarse grid, never a fine global volume.

### 5.4 2D numbers

- `512×288` = 147,456 cells; 4 substeps; 5 passes ≈ 3 M cell-updates/frame.
- The exact size is `native × supersample`, with `supersample ∈ {1, 2}` chosen by the performance gate. `512×288` is the reference case, not a hard-coded constant; a 224×288 chart uses its own native size and supersample.
- At 64 bytes/update, ~190 MB/frame; at 1 TB/s, <0.2 ms of pure bandwidth. Overhead dominates; target ≤1 ms, ceiling 2 ms.
- Native chart `240×135` is the evidence; `512×288` is a 2× field supersample. The renderer still presents the native base with integer nearest.
- A `960×540` field (518k cells) is a stretch target, not the gate.

### 5.5 3D numbers

- Target 1.5 M active cells; 4 substeps; 4 passes ≈ 24 M cell-updates/frame.
- The `0.20 m` resolution is a reference, not a constant. The bundle declares the field scale from the surfel density and scene scale; a smaller scene may use `0.10 m`, a large room `0.25 m`.
- At 64 bytes/update, ~1.5 GB/frame; at ~1 TB/s, ~1.2 ms; with indirection/halo overhead, target 4 ms, ceiling 6 ms.
- At 128 bytes/update, double the bandwidth; measure and pack.
- Brick `8³` + halo = 1,000 cells/brick; 1.5 M cells ≈ 1,500 bricks. A 4,096-brick pool is 4 M cells of capacity, enough for moving sets and eviction.
- A room shell at 10 cm resolution, 8-cell band, ~300 m² of surface = ~240k surface cells + band ≈ 1.9 M cells. This is the target scale; larger rooms need coarser cells or a smaller band.
- A bullet capsule at 20 m/s, 10 cm cells, 0.5 s wake: a 10-brick-long capsule, not a room.
- Memory: 1.5 M active cells × 64–160 bytes = 96–240 MB for state; brick metadata/pool ≤64 MB; global transport/probes ≤64 MB. Total field budget ≤512 MB; the rest of the engine keeps its own budget.

### 5.6 Failure modes and fallbacks

| Failure | Response |
|---|---|
| NaN/Inf in a brick | Reset the brick to ambient, label `Inferred`, log the event, continue. |
| CFL violation | Clamp material `K` or reduce `dt`/substep count; never step unstable. |
| Brick pool exhaustion | Evict coldest; if the active set still exceeds budget, reduce resolution/band. |
| Global transport rebuild miss | Keep the old response with `Stale`, crossfade, log; do not block the frame. |
| GPU timeout/device loss | Disable the field for the session, fall back to base, write a diagnostic. |
| Field shading exceeds support | Clamp to base radiance; label `Inferred`; no invented observed pixels. |

---

## 6. Code layout and integration

### 6.1 Crates

| Crate | Role | Depends on | Must not contain |
|---|---|---|---|
| `crates/rheo-algebra` **new** | Reusable algebra/geometry/quantum-field math: PGA/CGA, `FieldFrame`, idempotents, Hodge/DEC, Betti/harmonic, spectral/ROM algorithms, generic groupoid algebra. | `nalgebra`; optional `clifford`/`clifford-codegen` (reference), `faer` (offline), `sprs` (offline), `dexterior`/`deep_causality_topology`/`cartan-dec` (prototype), `petgraph` (tooling), `rayon`/`rustfft` (offline) | Bevy, wgpu, repo runtime types, game/field semantics. |
| `crates/rheo` | Base rays/surfels/field state/render; compatibility re-exports of extracted algebra. | `rheo-algebra` | Duplicate GA types, Dzog GPU pipelines. |
| `crates/rheo-dzog` **new** | All Dzog simulation and field-rendering systems: field state, equations, sparse bricks, GPU pipelines, the `DzogRenderer`, transport/topology/ROM integration, event schema, fit, coupling, kernel reference. | `rheo-algebra`, `wgpu`, `bytemuck`, `pollster` | Bevy windowing/UI; per-game code; a second field runtime. |
| `crates/rheo-session` | Bundle/section mapping, base resolve, continuum conversion, diagnostic data. | `rheo-algebra`, `rheo-dzog` | Field kernels, GPU pipelines, math algorithms. |
| `crates/implicate-bevy` | Bevy window/UI/presentation and a thin render-node adapter that calls `DzogRenderer`. | `rheo-session`, `rheo-dzog` | Dzog math, field kernels, GPU pipeline ownership, per-game branches. |
| `crates/implicate-cli` | Headless `rheo diagnose` and producer verbs. | `rheo-session`, `rheo-dzog` | Bevy. |
| `crates/rheo-testing` | QA actors/events/controls. | `rheo-session`, `rheo-dzog` | Field kernels. |

```text
crates/rheo-algebra/       new
  src/pga.rs               Cl(3,0,1)/Cl(2,0,1) sections, motors, planes, FieldFrame
  src/cl4.rs               Cl(4,0) multivectors, bivectors, rotors (extracted)
  src/cga.rs               optional Cl(4,1) geometric primitives, CgaCompiler
  src/idempotent.rs        projectors/spinors, core-coherence algebra
  src/hodge.rs             complex, incidence/boundary, Betti/harmonic, persistence
  src/spectral.rs         POD/SVD, rational Krylov, LOBPCG, balanced truncation
  src/groupoid.rs          generic groupoid algebra/convolution
  src/sparse.rs            sparse operator interface/backends

crates/rheo-dzog/          new
  src/lib.rs               field state, provenance, API; re-exports algebra types
  src/equations.rs         local/global equations, CFL, energy
  src/ref_kernel.rs        single-step scalar/vector reference (unit tests only)
  src/gpu/                 wgpu device/pipelines/buffers; DzogRenderer
  src/gpu/*.wgsl           velocity, pressure, luminescence, transport, reduce, shade
  src/brick.rs             brick table, active list, halo/indirection
  src/transport.rs         complex graph, portal transport, optional low modes, GI probes
  src/topology.rs          room complex construction; calls rheo-algebra::hodge
  src/rom.rs               transfer-model assembly; calls rheo-algebra::spectral
  src/event.rs             rheo.event/1 groupoid, transitions, validation
  src/fit.rs               dimensionless/tiered fit, sensitivity/Fisher, priors
  src/coupling.rs          mode <-> field sources/boundaries/probes
  tests/                   analytic fixtures, kernel reference, golden traces, invariants, determinism
```

**Crate law.** `rheo-algebra` is the only crate allowed to name `clifford`, `faer`, `sprs`, `dexterior`, or `petgraph` directly. `rheo-dzog` consumes the algebra API and owns all Dzog GPU/render systems. `implicate-bevy` owns only the Bevy node/UI and calls `DzogRenderer`; it does not own a second pipeline. The boundary test is `cargo tree -p rheo-algebra` (no Bevy/wgpu), `cargo tree -p rheo-dzog` (no Bevy), and a source grep that `implicate-bevy` names no math kernels.

**Existing algebra is extracted, not rewritten.** The repository already has algebra to reuse:

| Existing source | Types | Destination |
|---|---|---|
| `crates/rheo/src/algebra/pga.rs` | `Pga3`, `Line3`, `Ray3` | `rheo-algebra::pga`; re-exported by `rheo::algebra::pga` |
| `crates/rheo/src/algebra.rs` | `Cl4_0`, `Bivector4`, `Rotor4` core | `rheo-algebra::cl4`; `rheo` keeps `Perturbation`/`PerturbationSignal` and a `Rotor4Controls` extension trait |
| `crates/rheo-session/src/rrt/algebra.rs` | `CgaCompiler`, `AlgebraCost` | `rheo-algebra::cga`; `BodyAlgebra`/`RelationAlgebra`/`PgaStepInvariants` stay in `rheo-session` |
| `crates/rheo/src/algebra/tensor.rs` | Burn tensor helpers (`ray` feature) | stays in `rheo`; not algebra |
| `crates/rheo-session/src/motor.rs` | `Pga3` use | no move; use the re-export/algebra |

The refactor gate is compatibility: `cargo test -p rheo -p rheo-session` unchanged, no duplicate `Pga3`/`Cl4_0`/`Rotor4` definitions, and no `burn` dependency in `rheo-algebra`. Field/control semantics stay in `rheo`; domain body/up/gravity semantics stay in `rheo-session`.

- Port from dzoglang: the `solver` equations, `body/material/energy/boundary` semantics, and the `impulse/velocity/pressure/luminescence/reduce_body` stage responsibilities. Do not port the Bevy field canvas or the 2D texture layout; the Rheo renderer owns appearance.
- `rheo-session` gains a `continuum` module that maps bundle sections to `rheo-dzog`, applies responses, and exposes the diagnostic.
- `implicate-bevy` gains a renderer backend option and a Bevy render node that calls `DzogRenderer` to composite field shading over the base RGBA.
- `implicate-cli` gains `rheo diagnose --backend dzog` (headless).
- The dzoglang code is ported with MIT attribution in `rheo-dzog/NOTICE` and source headers.

#### 6.1.1 Math utilities and libraries

| Need | Library | Placement | Notes |
|---|---|---|---|
| PGA/CGA, motors, planes, `FieldFrame` | in-house fixed `#[repr(C)]` types; `clifford` optional reference | `rheo-algebra::pga`, `::cga` | Extracted `Pga3`/`Cl4_0` types are the runtime truth. `clifford` is young (0.3) and does not document Pod/GPU/allocation guarantees; use it as an oracle/tests, not a runtime dependency. |
| Generated fixed PGA ops | `clifford-codegen` (optional) | `rheo-algebra` build/generated module | Only if generic code misses the mode-level budget; generated types must be cross-checked against the in-house oracle. |
| Small dense matrices | `nalgebra` | `rheo-algebra` | Mode-level transforms, 3×3/4×4, small SVD; never per-cell. |
| Dense SVD/eigen/POD | `faer` 0.24 (offline) | `rheo-algebra::spectral` | Pure-Rust dense SVD/eigen; 0.24 also has matrix-free eigen/partial SVD. No GPU, no MOR; preallocate scratch, keep off deadline threads. |
| Sparse assembly/operators | `sprs` (offline) or `faer::sparse` | `rheo-algebra::sparse` | CSR/CSC/triplet assembly and SpMV. `sprs` is WIP; validate sorted indices, duplicate coordinates, zero rows, serde. No eigen. |
| Sparse low eigenpairs | `faer` matrix-free eigen/partial SVD first; custom LOBPCG if missing | `rheo-algebra::spectral` | Handle nullspace, disconnected components, clustered eigenvalues, preconditioning, convergence failure. |
| Rational Krylov / balanced truncation | custom on `faer`/`sprs` | `rheo-algebra::spectral` | No turnkey Rust MOR pipeline; implement and gate on error/domain. |
| DEC on simplicial meshes | prototype `dexterior`; also `deep_causality_topology`/`cartan-dec` | `rheo-algebra::hodge` | `dexterior` is simplicial only; `deep_causality_topology` documents 2D cubical; `cartan-dec` is young. No verified 3D cubical/Betti/serde/GPU support; bake off before adopting. |
| Cubical/sector complexes | custom incidence/boundary module | `rheo-algebra::hodge` | Chart cells/sector curtains are cubical/2.5D; do not force them into a simplicial mesh. |
| Room/portal graph | `petgraph` (tooling/offline) or compact `Vec` adjacency | `rheo-algebra::graph` | `petgraph` is healthy but general; runtime room adjacency is a compact ID-indexed structure. Stable IDs are engine-owned, not graph-local indices. |
| Persistent homology | custom low-dim Betti/persistence | `rheo-algebra::hodge` | No verified mesh-native Rust crate; `tda_core` is point-cloud/Rips, `gudhi` is C++/FFI. Defer if Betti suffices. |
| Generic groupoid algebra | custom | `rheo-algebra::groupoid` | Event schema lives in `rheo-dzog::event`; convolution is offline. |
| Offline FFT/IR analysis | `rustfft` (offline) | `rheo-algebra::spectral` | Frequency-response/IR analysis; no Clifford Fourier in v1 transport. |
| Offline parallelism | `rayon` | `rheo-algebra` | Snapshot/POD/eigen work; not per-frame. |

**GPU boundary.** `clifford`, `faer`, `sprs`, the DEC libraries, and `petgraph` are CPU/offline tools. None runs in the frame loop. `rheo-dzog` owns the GPU runtime (`wgpu`, `bytemuck`, `pollster`); `rheo-algebra` exposes fixed `#[repr(C)]` POD algebra types for uniforms/storage. Do not upload generic library types, dynamic matrices, or sparse structures to GPU buffers.

**Dependency placement.** The optional `clifford`/`faer`/`sprs`/DEC/`petgraph` crates in `crates/rheo-algebra/Cargo.toml` only. The top-level workspace gains no new dependencies; `rheo`/`rheo-session` gain only path dependencies on `rheo-algebra`.

**Rejected for v1:** runtime `clifford` generic types; `ndarray-linalg` (BLAS/LAPACK/Fortran build); `arpack`/`spectra` native bindings unless a benchmark justifies an offline-only feature; `gudhi` FFI; `tda_core` for mesh topology; a production `dexterior`/`deep_causality_topology`/`cartan-dec` commitment before the cubical/Betti/serde bake-off; generic multivectors per cell; Clifford Fourier in transport. These can return only with a measured gate and a recorded loser.

### 6.2 RheoPlay

- `--renderer rheo` (default): current path.
- `--renderer dzog`: enable the field only if the bundle's three-axis fitness verdict passes (§3.10); otherwise fall back to the base.
- `--field-debug q|poynting|impedance|cohesion|provenance`: diagnostic lenses; not the product.
- `--field-off`: disable the field for an A/B control.
- The menu shows a field status line (active bricks, ms, provenance, fit verdict) only in debug.
- The rail samples at the source's frame times; the field steps at its fixed 60 Hz. No wall-clock delta, no invented intermediate source frames.
- A field failure disables the field and continues; the HUD shows a one-line notice, not a crash.

### 6.3 Diagnostic

Add one backend to the existing one-command diagnostic, not a second product. If a continuum section exists, the default run already compares base and field and writes the fitness report; the backend flag only forces a side.

```bash
rheo diagnose <bundle> --source <video> --mode both      # auto: base + field
rheo diagnose <bundle> --backend dzog                    # force field
rheo diagnose <bundle> --backend rheo                    # force base
rheo diagnose --controls                                 # field controls
```

No per-class flags; the dynamics participation is read from the bundle and the fitness report. `--profile` prints the field stage timings; it is the same profile switch as the rest of the diagnostic.

It runs the existing rail/bot ladder plus the field gates:

```text
field.cfl            dt <= bound; no NaN/Inf; energy drift <= tolerance
field.active         active cells/bricks; sleep/wake parity; pool eviction
field.parity         GPU vs analytic/kernel reference on a small fixture; golden trace; dense vs sparse
field.coupling       power-consistent interface; PML/filter loss booked
field.fit            identified vs prior parameters; three-axis verdict; uncertainty
field.form           form_probe scale invariance; form_gain beats the shuffled/shifted null
field.representation projectile/impact/none role; no forced soliton
field.transport      portal IR/RT60; optional low modes; GI diffuse fixture
field.authority      observed modes unchanged; carried modes read the reduction; driven modes integrate
field.render         base vs field: no invented structure; palette; provenance bit
field.timebase       fixed 60 Hz; source-time rail sampling; no drift
field.perf           p95 stage timings; active cells; bandwidth estimate
```

The report names the first broken relation and the repair site (`engine:`, `bundle:`, `producer:`), like the existing diagnostic.

A `field.fitness` report (`rheo.field.fitness/1`) records the bundle hash, the three-axis verdict (`rail_parity`, `response_gain`, `counterfactual_coherence`), `form_gain`, core coherence, fit/held-out residuals, identified/prior parameters, per-dynamics-class participation (locomotion, contact, projectile, explosion, destruction, light, progression), the field on/off verdict, and p95 timings. It is cached by bundle hash and consumed by the menu and the batch diagnostic; it is not a per-frame artifact.

### 6.4 Bundle

- The continuum section is optional and derived; the bundle remains the product.
- The optional `events` section carries `rheo.event/1` transitions; it is fit/capture evidence, not a renderer input.
- The producer writes the section only after the fit gate passes.
- A patched section is recorded in the manifest with the source hash and section names; a patched prior never passes as a producer output.
- The field does not add a new asset pipeline; it references observed material/appearance sections and the complex.

---

## 7. Phase design

The work is staged by dependency; task IDs, status, and acceptance evidence
live in [`tasks.md`](../tasks.md). The plan fixes only the order and the
contract.

**Status (2026-11-19).** The 2D/breakout gate and the material/demo3d slice run;
the production 1080p60 gate and the page/streaming scale remain open. The phase
order below is the dependency order, not a status claim.

- **P0 Foundations:** algebra/field skeleton, analytic fixtures, provenance
  tests, schema, fit harness.
- **P1 2D local field:** GPU GPE/Madelung, active bricks, 2D seeding,
  composite, soak.
- **P2 2D co-authority:** provenance authority, core coherence, fracture,
  diagnostic, full ladders, two-room destructible slice.
- **P3 3D sector shell:** 3D bricks, sector/portal-first transport, Hodge/DEC
  topology, certified ROM, Quake/Wolf3D probe.
- **P4 Portal acoustics/GI/destruction:** dynamic portals, radiance probes,
  tiered rebuild, optional audio, experience contract.
- **P5 Product:** RRT fit, corpus selection, genre breadth, release gate.

The production-unification and material-process ladders are recorded in
[`tasks_backup_2026-11-19b.md`](../tasks_backup_2026-11-19b.md); open work is
[`tasks.md`](../tasks.md). They follow the same order: 2D field gate → one
production contract → material projections → 1080p60 production gate. No phase may add a
per-game branch, a second solver, or a private active set.

## 8. Verification contract

The design is accepted by measured controls, not by a demo.

- **Analytic fixtures:** impedance/Fresnel, 2D soliton, CFL, energy, moving
  boundary, 2D/3D parity, form-probe scale invariance.
- **Kernel reference:** short-horizon parity, long-horizon invariants, golden
  traces; no second solver.
- **Controls:** field off, zero/shifted/uniform field, dense reference,
  observed static actor, hitscan vs soliton, palette, static ambient, amplitude
  scaling, zero-contribution provenance.
- **Performance:** 1080p p95 ≤16.7 ms; 600 frames after 60 warm-up, same
  machine/driver; p50/p95 and stage split.
- **Experience:** causal attachment, material/room response, honesty,
  continuity; 10 s source/render inventory and human signoff.
- **Evidence:** synthetic controls first, then source clips; visual review is
  advisory. The measured gates decide.

## 9. Risks, stop rules, open questions

### 9.1 Risks

| Risk | Why it hurts | Mitigation |
|---|---|---|
| Two worlds | The field moves things the bundle owns. | Authority by provenance; rail parity; diagnostics. |
| CFL wall | Room-scale time-domain waves need too many substeps. | Portal/spectral transport; scaled local wave speed; local-only fine field. |
| Sparse indirection | The brick lookup costs more than the skipped work. | Halo/indirection bake-off; dense small control; measure. |
| Rebuild cost | Destruction invalidates the room transport. | Async rebuild; perturbation for small holes; `Stale` label; crossfade. |
| Determinism | GPU float order and async rebuild. | Same-backend digest; fixed order; transport epoch; tolerance for cross-backend. |
| Portability | WGSL limits, no subgroups, 3D texture caps. | Conservative path; feature detect; no required optional features. |
| Aesthetic filter | Field shading looks like a post-process. | Physical couplings only; base radiance; visual review/advisory; A/B controls. |
| Overfitting | Hand-tuned field per game. | Bundle-derived materials/parameters; held-out fit; no game names. |
| RRT overreach | A learned model writes the field. | Proposer only; deterministic kernels; no pixels/`Observed`. |
| Scope | 3D/RTX is a program, not a sprint. | 2D gate first; phase budgets; record losers. |
| Genre capture | The field becomes an explosion/light layer and forces continuous physics onto discrete games. | Dynamics-class participation; base engine; field off valid; fitness report. |
| Discrete/continuous confusion | A block deletion is faked as a fracture, or a breach as a block. | §3.5 discrete vs continuous; response kernel; genre-breadth gate. |

### 9.2 Stop rules (extends the whitepaper)

- No second world, second clock, or second state.
- No per-game branch; a difference is data/section.
- No renderer coordinate constant; one `FieldFrame`.
- No dense fine 3D volume; sparse shell + portal/spectral transport.
- No neural pixel writer or neural `Observed`.
- No invented unobserved content; `Unknown` is valid.
- No CPU solver pipeline; verification is analytic, kernel-level, golden-trace and invariant based.
- No second shipping CPU/GPU renderer. CPU is reference, offline bake, or diagnostic; the product loop is one GPU pipeline.
- No per-player field, per-player GI solve, or private simulation active set. Views share one field and one provenance; multiplayer is a `ViewSet` designed in, not implemented yet.
- No status claim without a ledger and a measured gate.
- No rigid projectile as the primary ontology; the rigid body is a measured
  effective limit of a named coherent pattern.
- No scripted hole, dent, or fracture; the material/damage law owns the
  transition.
- No per-material private solver or private active set; one material record,
  projections.
- No per-frame full-scene BVH rebuild; dynamic sections refit incrementally.
- No per-cell Clifford/quantum runtime; the groupoid is composition and the
  soliton is a named pattern, not a quantum claim.

**Generality and numbers.** Every numeric value in this plan is a reference to be derived from the bundle's evidence or measured on the target GPU. The only fixed laws are the equations, the provenance rule, and the one-frame/one-step contract. No gameplay verb (`jump`, `fall`, `shoot`) appears in the field kernel; responses are data. Synthetic fixtures and source clips are the test material; a mathematical blocker goes to Hydrogen/Argon per [`skills.md`](../../implicatemodel/skills.md), and the reply is advisory, never a gate. A confirmed innovation moves into the whitepaper; this plan is the proposal.

### 9.3 Resolved decisions

The open reviews resolved the design threads; the architecture implements them.
The detailed transcripts and thresholds remain in the linked brainstorming
notes.

- Coupling is power-consistent: modal low/high or portal early/late; PML/filter
  loss booked; drift ≤1%/s.
- Identifiability is dimensionless, tiered, hierarchical; unidentifiable
  parameters stay at priors and are `Inferred`.
- Representation roles are `Projectile`/`Impact`/`None`; a hitscan is an
  impact; no forced soliton.
- Transport is a two-layer certificate: Hodge/DEC topology + certified ROM with
  domain, error bound, and out-of-domain fallback.
- Destruction is tiered by topology, then spectral change; async rebuild,
  `Stale`, crossfade.
- Authority is provenance; a carried mode has one position; a branch changes
  provenance, not engine.
- Timebase is a fixed 60 Hz field with source-time rail sampling; no invented
  intermediate frames.
- Corpus selection is the three-axis fitness verdict; an all-field-off corpus
  fails the program gate.
- Constants are derived or declared; the full table lives in the review notes
  and [`tasks.md`](../tasks.md).

### 9.4 What remains is measurement

The architecture is settled. The form/memory workstreams (§15) and the
caustic/displacement slices are the open design surface; the rest is fixtures,
budgets, and ledgers:
base truth, form gain, carried position, capture/events, transport,
destruction, the material process, integration, performance, experience, and
the program gate. A measurement is a ledger entry, not a claim; a provisional
pass is labelled; a failing measurement fixes the general law or disables the
class, never tunes a game.

## 10. References and research notes

### 10.1 Project references

- [`docs/implicate_model_whitepaper.md`](../../implicatemodel/docs/implicate_model_whitepaper.md) — the system of record.
- [`docs/implicate_model_philosophy.md`](./philosophy.md) — process, field, evidence.
- [`docs/brainstorming.md`](../../implicatemodel/docs/brainstorming.md) — the Carmack/Hiley method.
- [`docs/brainstorming/2026-11-15-pre-space-field-mechanics.md`](../../implicatemodel/docs/brainstorming/2026-11-15-pre-space-field-mechanics.md) — the runtime field.
- [`docs/brainstorming/2026-11-15-graphics-coherency-10x-final-review.md`](../../implicatemodel/docs/brainstorming/2026-11-15-graphics-coherency-10x-final-review.md) — four representations, one contract.
- [`docs/brainstorming/2026-11-16-dzog-open-review.md`](../../implicatemodel/docs/brainstorming/2026-11-16-dzog-open-review.md) — coupling, fit, representation, and the global whole.
- [`docs/brainstorming/2026-11-16-dzogplan-carmack-hiley-QWEN-review.md`](../../implicatemodel/docs/brainstorming/2026-11-16-dzogplan-carmack-hiley-QWEN-review.md) — plan review: fitness verdict, position authority, Q deferral.
- [`docs/brainstorming/2026-11-16-dzog-remaining-hiley.md`](../../implicatemodel/docs/brainstorming/2026-11-16-dzog-remaining-hiley.md) — active information, form gain, core coherence, event groupoid, spectral transport, experience contract.
- [`docs/brainstorming/2026-11-16-dzog-algebraic-transport-review.md`](../../implicatemodel/docs/brainstorming/2026-11-16-dzog-algebraic-transport-review.md) — Hodge/DEC topology, certified transport ROM, Clifford-Fourier limits.
- [`docs/brainstorming/2026-11-17-unified-field-system-review.md`](../../implicatemodel/docs/brainstorming/2026-11-17-unified-field-system-review.md) — one FieldFrame/Support/active set/provenance; production budget.
- [`docs/brainstorming/2026-11-17-unified-field-multiplayer-light-matter-review.md`](../../implicatemodel/docs/brainstorming/2026-11-17-unified-field-multiplayer-light-matter-review.md) — light/matter projections and views/multiplayer design.
- [`docs/brainstorming/2026-11-18-unified-material-process.md`](../../implicatemodel/docs/brainstorming/2026-11-18-unified-material-process.md) — one material process: brick, wood, cloth.
- [`docs/brainstorming/2026-11-18-unified-material-process-review2.md`](../../implicatemodel/docs/brainstorming/2026-11-18-unified-material-process-review2.md) — groupoids, solitons, and the coherent projectile.
- [`docs/brainstorming/2026-11-18-one-field-sheet-section.md`](../../implicatemodel/docs/brainstorming/2026-11-18-one-field-sheet-section.md) — the sheet as a field section, not a heightfield.
- [`../dzoglang/docs/field_first_whitepaper.md`](../../dzoglang2d/docs/field_first_whitepaper.md) — dzog equations, Yee/CFL, solitons, Q, fracture, audio.
- [`../dzoglang/philosophy.md`](../../dzoglang2d/philosophy.md) — field-first ontology.
- [`docs/testingtips.md`](../../implicatemodel/docs/testingtips.md) — gates, controls, artifact discipline.

### 10.2 Physics and mathematics

- de Broglie, *Nonlinear Wave Mechanics: A Causal Interpretation* (1956) — double solution, phase harmony, solitons.
- Bohm & Hiley, *The Undivided Universe* (1993) — quantum potential, active information.
- Hiley, *Process, Distinction, Groupoids and Clifford Algebras* (2011/2012) — pre-space, orthogonal/symplectic Clifford algebras, structure process.
- Yee (1966) — staggered FDTD; Courant–Friedrichs–Lewy (1928) — stability bound.
- Fresnel (1823) — impedance reflection/transmission; Griffith (1921) — fracture.
- Dorst, Fontijne, Mann, *Geometric Algebra for Computer Science* (2007); Gunn, *Cayley–Klein Geometries* (2011) — PGA.
- Standard room-acoustics modal/portal models; discrete Hodge Laplacian and radiosity/PRT for light transport.

### 10.3 Research notes

The research notes are advisory, not gates. The material-process search and the
Hiley groupoid/soliton boundary are recorded in
[`2026-11-18-unified-material-process.md`](../../implicatemodel/docs/brainstorming/2026-11-18-unified-material-process.md)
and
[`2026-11-18-unified-material-process-review2.md`](../../implicatemodel/docs/brainstorming/2026-11-18-unified-material-process-review2.md).
Library bake-offs, pinned versions, and gates live in [`tasks.md`](../tasks.md);
no research note is evidence for this engine.

## 11. Design principles

The architecture reduces to a small set of commitments. They are the review
checklist for any new subsystem.

- **Authority is provenance.** A field that can move an observed actor is a
  second runtime, however good it looks. Observed modes are kinematic;
  inferred/new modes are dynamic. A carried mode has one position: the
  continuum reduction, not a second integration.
- **Scale is a whole.** A room is not a bigger grid. Portal/spectral transport
  is cheaper and more honest than a dense time-domain volume; the local field
  is the near-field process.
- **Honesty is the product.** Base appearance is always observed. The field adds
  dynamic light, stress, and response; it never writes `Observed`. `Unknown` is
  a valid state.
- **Fit is evidence.** Parameters come from the bundle with a held-out residual,
  not from hand-tuning. The verdict is three-axis: rail parity, response gain
  with form as the primary term, counterfactual coherence. An all-field-off
  corpus is a failed program.
- **Representation is fitness.** Not every projectile is a wave. A hitscan is an
  impact; a block deletion is not a fracture. The field is a response layer, not
  a universal paint.
- **Genre breadth.** Pac-Man and SMB3 may be field-off; Bomberman, Doom, Quake,
  and Zelda are field-rich. Participation is per dynamics class, never per game.
- **Experience is causal form.** The magic is the wake that bends, the crack
  that follows stress, the room that answers the door. `form_gain` and a human
  signoff keep the claim honest.
- **Algebra is structure, not decoration.** PGA frames geometry, symplectic
  integration evolves it, Hodge/DEC identifies when the room is a new whole, and
  a certified ROM predicts the response. Clifford Fourier is a research track,
  not a v1 speedup.
- **One material process.** Bulk, shell, and projectile are projections of one
  material record. The groupoid is composition; the soliton is a named pattern
  with a measured rigid limit; an MPM particle is a quadrature sample.
- **One form law.** Each consumer is degree-0 in amplitude: uniform scaling
  leaves the normalized response unchanged. The projection is native to the
  stratum, not one stencil. A display gain is not a form; a Jacobian is not a
  Laplacian.
- **One GPU pipeline.** The product loop is GPU-only; CPU is reference, offline
  bake, or diagnostic. The production gate is 1080p60, p95 ≤16.7 ms.

**The one-sentence thesis.** The Dzog field is one process: a power-consistent,
form-coherent section of the same Rheo field, local wave-matter where the
process is, portal/spectral where the whole constrains it, one material record
projected as bulk, thin shell, and coherent projectile, and form, not
magnitude, across every consumer — fitted only as far as the evidence
identifies, and always labelled by provenance.

## 12. Local sections and the unbounded GI cascade

A fixed gallery does not scale. A handful of emitter slots, one light per
chart, and a hand-placed chart turn the ninth emitter into a validation error.
A fixed 3×3×3 blur has the same defect in time: the bounce count is a code
constant, not a property of the field. A Doom or Quake room has dozens of
emitters and thin occluders. The design answer is a local section with a
bounded cache and a cascade whose stopping condition is derived from the
field's own energy.

### 12.1 The FieldChart record

A `FieldChart` is a local section of one field. It is not a `BulbChart`, a
`GrateChart`, or a `RoomChart`; the sampler must never branch on what the chart
was placed around.

```text
FieldChart {
  min, max:        vec3 in FieldFrame          // section bounds
  resolution:      one of the atlas resolutions
  priority:        f32                          // active-set order
  source_mask:     u32                          // lights/emitters in this section
  medium:          { density, radius, albedo }  // local participating medium
  gi_albedo:       f32                          // diffuse reflectance for GI
  atlas_slot:      u32                          // bounded cache index
}
```

- The **global chart** is the coarse base and the fallback. It is not an atlas
  slot. The **local charts** are finer sections placed around emitters, thin
  geometry, or active modes; they use the same record and sampler.
- A chart may contain **several sources**. `source_mask` is a bitmask, not a
  light index; a two-torch corner is one section with two sources.
- The medium is a **density/albedo field**, not a source-only scalar. View
  transmittance samples it; a plume is a local medium, not a special case.
- The active set selects charts by priority into a bounded cache. The sampler
  composes **every active chart containing the point** with a smooth partition
  of unity:

  ```text
  w_i = smoothstep(0, margin, edge_i)
  coverage = max_i w_i
  L_local = Σ w_i L_i / Σ w_i
  L = mix(L_global, L_local, coverage)
  ```

  The weights sum to one; composition is associative and commutative. Priority
  never creates a hard seam.
- The atlas is a bounded **16-slot** cache: four by four slots of `16³` in a
  `64×64×16` atlas. A coarse `32×16×32` `Rg8Uint` index maps a cell to one
  active chart; cells with no chart return the global field, and overlap cells
  fall back to the full partition-of-unity loop. The second channel is the
  stale bit: a cell covered only by an evicted chart is `Stale`/`Inferred`, not
  hidden. The index is an acceleration, not a second representation. Overflow
  evicts the lowest-priority chart, falls back to the global field, and labels
  the region; it never errors and never shows a black frame.
- The same record is dimension-agnostic: a 2D chart is the `d_z = 0` section
  with one cell in z. A zero-extent axis is a section, not an empty box; the
  sampler uses the section coordinate 0.5 instead of dividing by zero. There is
  no 3D-only sampler branch.

### 12.2 The unbounded GI cascade

The GI field is the diffuse radiosity response of the same boundary. The direct
field `L_0` is computed once per frame from the current lights, spot cones,
optical medium, and structural shadows. The bounce operator is a normalized
local gather `G` over the probe neighbors (`Σ w = 1`). The cascade is the
Neumann series of the radiosity relation:

```text
L_{n+1}(x) = L_0(x) + A(x) · (G L_n)(x)
L         = Σ_{k=0..∞} (A G)^k L_0
```

- `A(x)` is a local form field: active chart `gi_albedo` values compose by the
  same partition of unity, with the scene's declared GI albedo as the whole and
  the fallback. `0 ≤ A < 1`. The pass count uses `a_max`, so the energy bound
  holds everywhere even when `A` varies.
- There is **no fixed bounce count**. Each pass adds the next term; the field
  stops when the remaining energy is below the scene's threshold. With a
  relative threshold, `a_max^n < ε_rel`, so
  `n = ceil(log(ε_rel) / log(a_max))`; the absolute residual is
  `a_max^n ||L_0||`. The relative form is invariant under a uniform rescaling
  of the direct field.
- The pass count is derived from the energy threshold and the maximum
  reflectance, not chosen by taste. A safety cap bounds the frame; if the cap
  binds, the residual is labelled `Stale`/declared, not presented as converged.
- The gather is a diffusion/radiosity relation, not a path trace. The direct
  field carries the structural shadow; the bounce gather is local and does not
  re-ray every thin panel. That is a declared approximation, not a claim of
  exact transport.
- The field's energy expires on its own: each term is smaller by `A`; when the
  next term is below `ε`, it contributes nothing the display can resolve.

### 12.3 Domain decomposition: global solve, local correction

The global probe field is the coarse solve. Each `FieldChart` carries a local
GI channel. Its boundary values are sampled from the global field; its interior
runs the same cascade at the chart's resolution, with the chart's `gi_albedo`.
The chart result is a **local correction** to the global field, not a second
lighting system:

```text
L_out(x) = L_global(x) + w_edge(x) · (L_chart(x) - L_global(x))
```

`w_edge` is the same margin used by the scatter charts. The correction is zero
at the chart boundary, so there is no double count and no seam. The chart's
higher-resolution bounce detail is the only new information; the global field
remains the whole. A CPU seam fixture proves zero correction at the edge,
monotonic continuity, and full local weight at the margin; a shader-source test
pins the WGSL `FIELD_EDGE` constant to `CHART_EDGE_MARGIN`.

**Room separation.** The GI direct pass, the scatter source, and the FieldChart
source loop admit cross-room light only through the `portal_visible` relation.
The relation is an aperture, not a room-id branch: wall cells are inactive and
portal cells are active in the one support mask. The cascade reads that same
mask, so it has no `room_at`. The optical and scatter strata sample the same
support at their own sampling resolutions; a dense grid is a resolution, not a
partition.

### 12.4 Provenance and the composite

The direct field is the observed/dynamic light relation; the cascade is
`Inferred`. The renderer writes an `Rgba8Uint` provenance target: the field bit
is set iff the quantized output differs from the base-only layer, and the stale
bit marks an evicted-chart region. A zero-contribution base frame writes zero
bits. The chart correction is `Inferred`; it must not upgrade an `Observed`
pixel. The cascade's residual is a diagnostic, not a product channel: the
renderer records the derived pass count and the residual bound, and the bot
compares the full cascade with the direct-only field.

### 12.5 Gates

- **Convergence:** the image and total field energy change between pass `n` and
  `n+1` is below `ε`; a larger safety cap does not change the result above `ε`.
- **Scale:** a 16-emitter scene uses all charts with no dropped source and no
  seam; a 32-emitter scene with 16 slots evicts by priority, falls back to the
  global field, and labels the degraded region; no crash, no black frame.
- **Source relation:** a two-torch corner is one chart with two sources and no
  double count.
- **Medium:** a chart-density A/B changes view transmittance; the source-only
  overcount is below tolerance.
- **2D:** the same chart and cascade run at `d_z = 0` for the palette path.
- **Budget:** 1080p p95 ≤16.7 ms; the pass count and residual are reported.
- **Provenance:** zero mismatches between the base-vs-field quantized A/B and
  the field bit.

### 12.6 Philosophy fit

`FieldChart` is a section of the engine's process ontology, not a new object
vocabulary.

- **Process before objects.** A chart is a local section of one field, not a
  `Bulb`, `Grate`, or `Room` type. It can be a whole at its own scale and a part
  of the global field, but the sampler branches on bounds and priority, never on
  a named category. Identity remains provenance, not type.
- **Partial composition is a groupoid.** A chart is a local section; an overlap
  is a morphism; composition is defined only when the target of one transition
  is the source of the next. The sampler therefore composes active charts by a
  smooth partition of unity, not a hard priority max. Priority selects the
  active set; the weights sum to one; the support mask is an idempotent
  projection.
- **Two strata.** Chart bounds, source mask, and medium are the structural
  side; the GI transfer operator and its Neumann series are the evolution side.
  The GI gather is a commutative diffusion; this is not a literal Moyal algebra.
- **Form, not magnitude.** The pass count uses a relative threshold, so it is
  invariant under a uniform rescaling of `L_0`; albedo, gather, and medium are
  the form that organizes the response. `GI_DISPLAY_GAIN` is presentation.
- **Pre-space is not a container.** The atlas and active set are an explicate
  representation; the global field is the coarse whole. Priority eviction,
  `Stale`, and `Unknown` are the limits of that explication, not a hidden dense
  guarantee.
- **Energy is a process.** The cascade is the Neumann series of the radiosity
  relation; its pass count is derived from the field's own energy and albedo.
  The energy expires when the next term is below the threshold; the one-bounce
  kernel is the first term, not the model.
- **The whole constrains the part.** The global probe field is the coarse
  solve; charts are local refinements whose boundary values come from the
  whole. The correction is blended to zero at the boundary, so there is no
  second world and no double count.
- **Evidence is not imagination.** A chart does not upgrade an `Observed`
  pixel. The active atlas has finite capacity; priority eviction and a labelled
  `Stale`/`Inferred` fallback are honest degradation. `Unknown` remains a valid
  result.
- **One law, 2D/3D.** The chart is dimension-agnostic; a 3D-only chart path
  would be a second renderer.
- **Honesty boundary.** This is a classical field cascade inspired by the
  implicate-order commitment to process and relation. It is not a quantum
  amplitude or a quantum simulation. Hiley's construction is classical until
  more structure is added; the renderer does not add it.

### 12.7 One support, one transport operator

Per-sector GI volumes plus a portal handoff are rejected as the primary
architecture: they make the room the unit of transport, turn portals into
handoffs between independent solves, and fail open space, destruction, and
non-local whole behavior. The transport ontology is **one active GI field** on
the shared `FieldSupport`:

- The structural complex supplies occupancy: free space active, walls and
  closed doors inactive, portals/doors as active aperture cells.
- The GI field is one active field with a support mask over the level; the
  cascade has no `room_at` branch. Dense allocation is allowed when the
  active-cell/memory budget passes; brick compaction is an allocation
  optimization, not a transport partition.
- Portals are aperture relations in the support; the same cascade flows through
  them. There is no separate portal radiance map or per-sector coupled solve.
- Local charts around emitters and portals are sections of the one global
  field; their boundary samples the whole.
- Rooms and portals remain provenance/visibility scaffolds. Bricks are
  acceleration, not ontology.
- Doors and destruction change the support; the field opens or closes without a
  graph rewire, and `Stale` labels the transition.

**Falsifier:** any transport branch on a room/sector id, a private per-stratum
room partition, or a 4-room/3-portal p95 over budget. Per-sector brick
allocation is allowed only as acceleration with one operator.

### 12.8 Scaling: pages, clipmaps, and outdoor worlds

A Quake 2 level and a WoW-like outdoor terrain cannot be one dense volume, and
must not become per-room fields. §3.1.2 fixes the scaling law: one `FieldSupport`
sampled as a page/clipmap hierarchy, one active-set manager, one provenance, with
`Stale` fallback for evicted pages and `Unknown` for unloaded ones. The
FieldChart is the local section inside that hierarchy; a page is a section, not
a room.

The outdoor boundary is a directional sky/sun field; terrain is support; aerial
perspective is the outdoor medium. Quake 2 BSP/vis/PVS is observed
structural/visibility data; portals are apertures; doors and destruction change
support; there is no per-room GI solve.

**Falsifier:** a camera fly-through of a many-room level and a 1–4 km outdoor
terrain with one support/frame, no room-id branch, p95/memory inside budget, no
black frame, `Stale`/`Unknown` labelled, and no LOD seam.

### 12.9 Scope: harness vs production level renderer

The `RoomRenderer` is a **field-shading and GI harness**, not a Quake 2,
Doom 3, or WoW production renderer. It keeps fixed harness arrays (64 panels,
32 spheres, 32 lights, 16 charts, 8 portals) for the synthetic scenes. When
`RoomScene.observed` is present, the primary and shadow queries trace the
observed `FieldComplex` BVH (`observed_tris` / `observed_nodes`): one section,
one active set, one provenance. The synthetic registry is the fallback. What remains
harness-only is geometry streaming, animated base geometry, and the full
texture/lightmap base. The 4 km terrain is a boundary clipmap outside the GI
cascade. Raising those caps is not generality.

**Decision.** Keep `RoomRenderer` as the harness that isolates the field law.
The production level path is the observed `FieldComplex` adapter: one
`FieldFrame`, one `FieldSupport`, one residency manager over
pages/bricks/charts/strata, one BVH contract (page BLAS, active TLAS), and one
provenance. Geometry is a
projection of the support, not a parallel panel registry. Per-stratum sampling
resolutions are allowed; separate active sets are not. The landed slice is the
observed BVH and streamed lightmap pages; streaming, animated geometry, and the
full texture/lightmap base remain.

**The 1080p60 foundation (2026-11-19).** Measure a pass partition first:
primary, structural shadow, GI, scatter, caustic, reflection, refraction, and
relief, plus the same work timed split vs merged to expose wavefront/register
occupancy. **E1** writes the observed section once into a visibility/surface
buffer and runs field resolve in a deferred pass; **E2** makes `FieldSupport` +
`Aperture(f32)` the shadow authority and refines to the observed BVH only in
occupied boundary cells. The order is set by the partition, not by preference.
The combined gate is native 1080p **≤16.7 ms**; E1 alone is not promised to
close it. The first E1 slice was merged **38.75 ms**, base **34.98 ms**, split **3.77
ms**; after E2 and E1.2 it is merged **29.99 ms**, base **25.94 ms**, trace
**8.29 ms**, base-shade **17.65 ms**, glass **1.15 ms**, field split
**4.05 ms**. The E1.4 raster probe is **0.31–0.49 ms** for the static observed section; the
deferred visibility prepass + G-buffer + `shade_hit` path runs at **20–22 ms**
vs merged **30 ms** and differs from the merged frame in **0.18 %** of pixels
(a thin apex sliver). The product stays merged; fixture parity 0 and
`prov mismatch 0` hold. Both top-8 light caps regressed. E1's next slice is the
observed cell's shading parity. E2's exact direct-shadow 4 ms gate is still
open.

The harness and the production path share the field contract, not the scene
containers. If the production adapter cannot share the contract, the split is
wrong; if it cannot pass a real-level gate, the harness stays a harness. The
production path is a `FieldComplex` that emits both support and ray geometry, a
`MaterialSection` shared by light and matter, and one `ActiveSet` owned by the
scene.

### 12.10 Caustics and transparency

A caustic is a refractive/reflective **boundary relation** of the one support:
normal, IOR, absorption, finite emitter radius, and a local caustic chart. The
GI cascade remains the diffuse low-frequency transport; the caustic chart is a
local section measured against a reference. The frame loop does not gain a path
tracer or a photon map.

- Diffuse GI: the field cascade, no path tracing.
- Specular/RTX: the existing `Radiance` representation, not this field.
- Sphere/glass caustics: one `RefractiveChart` receiver; the chart is the
  consumer and the CPU lens bake is its reference. The focus is
  `|det DΦ|^-1`, regularized by the finite emitter, not a fabricated
  `FormSample`.
- Water caustics: the same receiver chart; `--water-close` measures the A/B.
- One boundary-transport operator covers water, glass, prisms, and heat
  shimmer; no `lens_radius > 0` shape branch. The per-fragment
  `caustic_transport` is retired only after the chart matches the close-view
  receiver.

**Falsifier:** a water/glass caustic reference patch outside the declared error,
a caustic chart that requires a path tracer, or a p95 miss.

## 13. Unified process contract: one frame, one complex, one active set

This section does not replace §3.1's three strata. It names their shared
authority and forbids the parallel scene registries that grew around the
renderer harness. The reviews are
[`2026-11-17-unified-field-system-review.md`](../../implicatemodel/docs/brainstorming/2026-11-17-unified-field-system-review.md)
and
[`2026-11-17-unified-field-multiplayer-light-matter-review.md`](../../implicatemodel/docs/brainstorming/2026-11-17-unified-field-multiplayer-light-matter-review.md).

### 13.1 The contract

```text
FieldProcess
  frame       one FieldFrame: origin, motor, scale, epoch
  complex     one structural relation: occupancy, aperture, terrain, material
  support     one FieldSupport: free / wall / aperture / medium, with LOD
  material    one MaterialSection: density, elastic tensor, plastic state,
              yield, hardening, fracture energy, dissipation, damage,
              impedance, IOR, absorption, emission, cohesion, roughness
  form        one form law: degree-0 amplitude invariance; native operator per stratum
  sources     one excitation stream: matter, light, impact, player, projectile
  transport   one TransportGraph: apertures, portals, occlusion, boundaries
  active      one ActiveSet: pages, bricks, charts, lights, strata, generation
  views       FieldView set: camera, visibility, importance (projections)
  provenance  one channel: observed, inferred, predicted, stale, unknown
  clock       one fixed step, one digest
```

- The **complex** is the authority. It emits support samples **and** the ray
  geometry/projection; `ObservedGeometry` is a projection of the complex, not
  an independent triangle registry. A panel, sphere, terrain cell, light, or
  portal is a stable relation/pattern, not an engine type.
- The **material** is one record. Light, matter, bulk solids, thin shells, and
  projectiles query the same density, elastic tensor, plastic state, yield,
  fracture energy, dissipation, damage, impedance, IOR, absorption, emission,
  and cohesion. Fresnel/contact, refraction, caustics, radiance, plastic
  indentation, fracture, and tearing are boundary/constitutive projections of
  that record.
- The **form** is one law. Every consumer is degree-0 in amplitude: uniform
  scaling of its relation leaves the normalized response unchanged. The
  projection is native to the stratum (scalar curvature/gradient, inverse
  ray-bundle Jacobian, relative spectral contraction); it is not a pass, an
  object type, or a display gain. A Jacobian is not a Laplacian.
- The **source/excitation** is one stream. A projectile, muzzle flash, player
  flashlight, impact, or matter wave has power, spectrum, coherence, support,
  and provenance; it does not have a second world.
- The **transport graph** is one graph. Matter propagation and radiance/Neumann
  transport are two propagator projections; acoustics/optics use the same
  apertures with their own coefficients. No per-room solve.
- The **active set** is one selection. Different strata may sample at different
  resolutions; they may not own private residency managers.
- **Views are projections.** A camera, split-screen player, or network peer is
  a `FieldView`; it does not own a field, frame, active set, or provenance.

### 13.2 Light, matter, and material: one process, propagator projections

Hiley's algebraic picture treats light and matter as different grade/field
projections of one process, not two substances. The engineering reading is
precise and bounded:

- **Shared now:** support, material, apertures, sources, transport graph,
  active set, provenance, frame, and the one form law.
- **Distinct now:** the matter propagator (GPE/Madelung or nonlinear
  pressure-velocity), the radiance propagator (Neumann/radiosity/probe
  transport), and the material projections (bulk elastoplastic/fracture, thin
  shell, contact). Their equations differ; forcing one scalar equation would be
  a category error. The shared record/support/active set/provenance/clock is
  the one field.
- **Projections:** matter uses density/phase/velocity and contact/force;
  radiance uses flux/radiance and shading; bulk/shell use strain, plastic
  state, damage, and contact; caustics use the refractive boundary projection of
  the same material. The renderer branches on the projection it shades, not on
  "light object" versus "matter object."
- **No quantum claim.** The engine is a classical field system inspired by the
  implicate order. Hiley's structure is classical until more structure is
  added; this plan does not add that structure.

The unified material record is the immediate implementation target. It removes
the duplicate material/impedance/IOR narration between renderer, optics, and
continuum, and makes Fresnel, contact, refraction, and caustics one boundary
relation.

**Solid, shell, and projectile are material projections.** The same record is
read by MLS-MPM bulk (brick, wood), a thin-shell projection (cloth, banners),
and a `ProjectileSection` with a named coherent mode and a measured rigid limit.
Their equations differ; the support, active set, source stream, provenance, and
clock do not. The particles are quadrature samples, the shell is a 3D surface
section, and the rigid projectile is an effective limit, not a second ontology.
The event groupoid composes the transitions; the renderer sees the same dynamic
support in the observed BVH. See §14.

### 13.3 One active set, many views

The active set is an idempotent projection of the whole. It is selected from
the complex, sources, camera/view importance, recent energy, and page/residency
state.

- **One simulation active set per world replica.** It includes all players,
  important sources, and recent events. Per-view culling may reduce **render
  residency**; it must not change the simulated field.
- **Union, not per-player budgets.** Priority is a relation over one budget.
  If the union misses budget, reduce LOD fairly for all; do not starve one
  player.
- **Page/chart/brick composition.** Coarse pages are the base; near pages are
  local corrections with a compact partition-of-unity overlap. The groupoid
  chart composition law extends to page LOD and terrain near/far.
- **Provenance limits.** Evicted/missing pages are `Stale`/`Unknown`; coarse
  GI is labelled; a per-view sample never upgrades world provenance.

### 13.4 Hierarchical support and two-level acceleration

A Quake-2/Doom-3/WoW-*like* world cannot be a single dense volume, and must not
become per-room fields.

- **Support mips/clipmap:** far/mid/near occupancy, aperture, terrain, medium,
  and material; one relation, several sampling resolutions.
- **Page LOD:** a page is a section of the support, not a room. It may span
  rooms, a doorway, a cave mouth, or terrain.
- **Static page BVH:** build a BLAS per observed page/chunk once; build a small
  TLAS over active pages when residency changes. The frame path never rebuilds
  a full BVH.
- **Streaming:** geometry, lightmaps, material pages, and light probes share
  the active set and budget. Upload only changed pages; no full-scene upload per
  frame.

### 13.5 One GPU pipeline and the 1080p60 gate

Production rendering/simulation is one GPU pipeline. CPU code is limited to:

- analytic/unit references that never ship in the frame loop;
- offline bakes, reference GI/caustic patches, and fit;
- diagnostics and readback when explicitly requested.

No second shipping CPU renderer, no CPU/GPU dual pipeline, no per-frame full
readback. The product gate is **60 fps at 1080p: p95 ≤16.7 ms** with memory
inside the page budget, no black frames, and `Stale`/`Unknown` labelled. Harness
timings are evidence, not a pass; the gate is measured on the production path.

### 13.6 Multiplayer: designed in, on hold

Multiplayer is not implemented in this phase, but the single-player design must
not block it.

- One world frame, one clock, fixed step, deterministic digest.
- One simulation active set per replica, including all players and important
  events; per-view render residency is a labelled subset.
- Server authority. Client prediction is a `Hypothesized` branch with
  provenance, reconciled by the server; no predicted sample becomes `Observed`.
  The rule is executable: `SectionProvenance::join` takes the weaker label
  (Observed > Dynamic > Inferred > Predicted > Stale), is commutative,
  associative, and idempotent, and a prediction joined with an observation
  stays a prediction. Only the server's replacement arrives as `Observed`.
  Synthetic test: `provenance_join_never_upgrades_a_prediction`.
- Players are stable patterns (`NewInstance`/`Observed` as provenance), not
  engine types. A player adds a view, sources, and importance weights; never a
  field, GI solve, light pass, or caustic map.
- Rollback branches the active set copy-on-write, not a full field per player.
  The branch is the `ActiveSet` (pages, bricks, charts, lights, materials) plus
  the section generations; the digest hashes that set, the clock step, and the
  section generations. No per-player GI/light/caustic state. Design only.
- Split-screen and network views share one support, one transport, one
  provenance; only camera/visibility and render residency differ.

### 13.7 Gates

The unified contract is accepted only when:

1. Production scenes run through one contract with no per-game branch and no
   regression, using one `FieldFrame`, one `FieldSupport`, one `ActiveSet`, one
   `Provenance`.
2. Static page BVH/TLAS: no per-frame full rebuild; observed triangle scale
   stays inside the 1080p p95 budget.
3. Hierarchical support/page LOD has no seam or pop above the declared error;
   coarse GI and local corrections are labelled.
4. GI and caustic reference patches are inside the declared error; no path
   tracer in the frame loop.
5. Material/texture/lightmap/light streaming uses the same active set; the
   direct-light count is not a fixed cap in the production path.
6. One provenance channel covers observed base, dynamic field, coarse GI,
   stale/unknown page, streamed lightmap, chart correction, caustic, and
   predicted network branch. Fallback tiers return a labelled base/coarse
   frame, never an error or black frame.
7. 1080p p95 ≤16.7 ms and memory inside budget on the target GPU.
8. One `MaterialSection` drives bulk, thin shell, and projectile projections;
   no per-material private solver or active set.
9. The three impacts pass from the same material/event contract: cannonball →
   brick fracture, arrow → wood plastic indentation, arrow → cloth pull/flap/
   tear. The projectile has a named coherent mode and a measured rigid limit;
   there is no scripted hole/dent/fracture.
10. Dynamic section meshes/fragments refit into the observed BVH; no second
    cloth renderer, no per-frame full-scene rebuild, no product readback.

### 13.8 Falsifier

A 100-room + outdoor scene with four observers at 1080p:

- one frame, one support, one simulation active set per replica, one
  provenance;
- no per-player field, GI solve, light pass, or caustic map;
- static page BVH/TLAS, no per-frame rebuild;
- p95 ≤16.7 ms, memory inside budget, no black;
- GI/caustic reference patches inside error;
- light and matter share material/support/boundary/provenance with two
  propagator projections and no object-type branch;
- correct `Observed`/`Inferred`/`Predicted`/`Stale`/`Unknown` labels after
  reconciliation;
- no room-id transport partition, no path tracer, no game-format reader in the
  engine;
- the three material impacts (brick, wood, cloth) come from one material record
  and one event groupoid, with dynamic meshes in the same BVH.

If any observer sees a different world law, a private active set, a private GI
solve, or a per-material solver, the unified design has failed.

---

## 14. Unified material process (2026-11-18)

**Status:** point of truth for the material/solid direction. It
supersedes the scalar-heightfield sheet and the rigid-projectile-only ontology
in §3.9 and §3.2.1 where they conflict. The reviews are
[`2026-11-18-one-field-sheet-section.md`](../../implicatemodel/docs/brainstorming/2026-11-18-one-field-sheet-section.md),
[`2026-11-18-unified-material-process.md`](../../implicatemodel/docs/brainstorming/2026-11-18-unified-material-process.md),
and
[`2026-11-18-unified-material-process-review2.md`](../../implicatemodel/docs/brainstorming/2026-11-18-unified-material-process-review2.md).

### 14.1 The contract

```text
FieldProcess
  frame       one FieldFrame
  support     one FieldSupport
  material    one MaterialSection
  process     one EventGroupoid: Process + Transition
  sources     one excitation/source stream
  active      one ActiveSet
  provenance  one channel
  clock       one fixed step
  renderer    one observed field: dynamic sections + fragments in one BVH
```

The one field is the **process contract**, not one scalar equation. Bulk,
shell, projectile, radiance, and optical medium are projections of the same
material/support/active set/provenance/clock.

### 14.2 The material record

One `MaterialSection` carries: density (inertia), elastic tensor (strain
resistance), plastic state, yield, hardening, fracture energy, dissipation,
damage; plus appearance/optics (base colour, IOR, absorption, emission,
cohesion, roughness). The same record is read by the bulk solver, the thin
shell, the projectile/contact, radiance, and optics.

- The parameters come from the bundle's observed events, with priors and a
  held-out residual; an unidentifiable parameter stays at its prior and is
  labelled `Inferred`.
- There is no per-material private solver, private active set, or private
  provenance channel.
- Appearance is a relation on the material (targets, markings), not a material
  type.

### 14.3 The projections

| Projection | State | Law | Renderer |
|---|---|---|---|
| Bulk solid (brick, wood) | material points + deformation/plastic state | MLS-MPM; elastoplastic return map; brittle damage | dynamic mesh/fragments |
| Thin shell (cloth, banner) | 3D positions/velocities + constraints | high in-plane stiffness, low bending, gravity, roof clamp; shell damage | dynamic shell mesh |
| Projectile | coherent mode + rigid limit | local GPE soliton + two-way rigid contact | the same section |
| Radiance/GI | probes/radiance | portal/radiosity Neumann transport | field shading |
| Optical medium | RGB extinction | Beer–Lambert | refraction/scatter |

- MLS-MPM particles are **quadrature samples** of the material, not atoms.
- The thin shell is a **3D surface section**, not a scalar heightfield; it can
  pull in-plane, fold, and move its silhouette.
- The projectile is a stable pattern with a **named local equation** and a
  **measured rigid effective limit**; the rigid body is not the primary
  ontology.
- Contact is one two-way impulse on the same support. An arrow sinks into wood
  by plastic strain; a cannonball fractures brick by damage/support removal; an
  arrow tears cloth by shell damage. No scripted hole, dent, or fracture.
- Substep the contact for a fast projectile; the sweep/support is the same
  material section, not a second world.

### 14.4 Damage, topology, and provenance

Damage is a material state driven by fracture energy; failed support becomes
debris. A crack, tear, or dent is a transition of the material/support, not a
texture decal. Debris and failed cells are `Inferred`/`Stale`, never `Observed`.
The event groupoid composes the transitions:

```text
Contact | Impulse | Dent | Tear | Fracture | Light | Portal | Spawn | Phase
```

The section/chart composition uses the normalized partition of unity. One
provenance channel covers the observed base, the material deformation/damage,
the coarse GI, stale/unknown pages, and the debris.

### 14.5 The renderer

Dynamic bulk/shell/projectile meshes and fragments are part of the **observed
BVH** that the room already traces; the same lights, shadows, GI, and target
material see them. A dynamic section refits incrementally; the frame never
rebuilds the full scene BVH. There is no second cloth renderer and no product
readback. The sheet texture/heightfield path is retired.

Shadow and GI queries are **projections of the one field**, not a parallel
visibility system. The observed section traversal is the field's explicate
geometry: a shadow ray asks the same section the camera and GI ask, at the same
frame and provenance. Therefore: no dynamic light-space shadow maps, no
atlas of rasterized occluders, and no second distance field. Observed lightmap
pages are base appearance evidence, streamed with the section and labelled by
page provenance; they are not a parallel visibility authority. A
cheaper shadow tier, if a product scene ever needs one, is a **field stratum**
sampled per frame from the same section set and invalidated by the same active
set — never a map that must be told when geometry moves or is destroyed. The
measured cost of the exact query is ledgered (U13); the indoor close-up is a
stress view, the production view is the gate.

### 14.6 Groupoids, solitons, and honesty

- **Groupoid:** the event/section composition — partial, associative, and
  defined only when source/target match. It is the grammar, not a per-cell
  runtime.
- **Soliton:** a named stable pattern (the projectile/coherent mode), used only
  where a local equation supplies the solution and stability. It is not a free
  label for every object.
- **MPM particle:** a quadrature sample of the material, not an atom.
- **Rigid body:** an effective classical limit of the coherent pattern, not a
  fundamental object.
- **Clifford/groupoid formalism:** classical until more structure is added;
  the engine does not claim quantum simulation. "Quantum field" names the
  field-first ontology, not amplitudes or Hilbert space.

### 14.7 Order and gates

The material track follows the one production contract and precedes the 1080p60
production gate. Its order is fixed: event groupoid and section composition;
material record and damage schema; bulk; thin shell; coherent projectile;
dynamic BVH refit; one active-set/clock/provenance audit; bundle calibration and
the 2D `d_z = 0` section. Task IDs and status live in [`tasks.md`](../tasks.md);
the P0–P7 ladder is archived in
[`tasks_backup_2026-11-19b.md`](../tasks_backup_2026-11-19b.md). The plan fixes
only the dependency order.

The gates are one material record; the three impacts; the coherent/rigid
agreement; dynamic sections in the observed BVH; one active
set/clock/provenance; the bundle calibration; p95 inside budget.

**Falsifier:** any class that needs a private solver, a scripted hole/dent/
fracture, or a different provenance fails the one-process claim for that class
and is recorded as a projection with its own gate.

### 14.8 Stop rules

- No rigid projectile as the primary ontology.
- No scripted hole, dent, or fracture.
- No per-material private solver or private active set.
- No per-frame full-scene BVH rebuild; dynamic sections refit incrementally.
- No per-cell Clifford/quantum runtime; the groupoid is composition, the
  soliton is a named pattern.
- No status without a ledger and a measured gate.

---

## 15. Next major milestone: form, memory, and harmony (2026-11-19)

**Status:** design milestone. It does not add a new runtime ontology. The
review is
[`2026-11-19-hiley-presearch-harmony.md`](./brainstorming/2026-11-19-hiley-presearch-harmony.md);
the task ladder is in [`tasks.md`](../tasks.md).

Hiley's pre-space is a discipline, not a rendering feature: relations before
geometry, idempotents before objects, form before magnitude, and one process
before many clocks. The engine already has one frame, one support, one active
set, one provenance, and one clock. The next milestone makes those commitments
produce a lifelike image.

### 15.1 The milestone contract

```text
FieldProcess
  frame/support/material/source/transport/active/views/provenance/clock  (existing)
  form        one form law: degree-0 amplitude invariance; native operator per stratum
  memory      sparse residuals on the one support; material relaxation spectra
  transitions EventGroupoid: partial, associative, provenance-labelled
```

- **Form is not a pass.** The form law is degree-0 in amplitude. The projection
  reads the relation the consumer already holds: scalar concavity, curvature,
  strain, vorticity, damage, or density via `form::sample`; the inverse
  ray-bundle Jacobian for refractive transport; relative spectral contraction
  for GI. Display gain is presentation.
- **Memory is not a second world.** A section stores only residuals, persisted
  across eviction as `Stale`, not only in the active set. The material record
  supplies the relaxation spectrum; the one clock advances them; quiet cells
  decay analytically. Wake starts from the decayed state; a revisited cell does
  not reset.
- **Transitions are not scripts.** Contact, impulse, dent, tear, fracture,
  light, portal, spawn, and phase compose by the existing event groupoid. The
  renderer reads the current explicate slice; the diagnostic reads the ledger.
- **Space and time are one.** Pages, charts, and portals are sections and
  overlaps; a view is a projection. No second frame, clock, support, or active
  set.

### 15.2 The six workstreams

| # | Workstream | Relation | Gate |
|---|---|---|---|
| F0 | Idempotent projection audit | active set, residency, chart weights, support projection, provenance join | `select(select(S)) = select(S)`; overlap order/priority independent; weights sum to one |
| F1 | One form law | degree-0 amplitude invariance; native operator per stratum | amplitude x2 leaves form and `form_gain` unchanged; null controls lose the gain; no new pass; a Jacobian is not forced through `form::sample` |
| F2 | Enfolded relaxation memory — **on hold** | heat + conduction + persistence, then wetness/fuel/stress/damage; channels are data | reopen in *Game Mechanics Backlog*; a hot cell warms a neighbor; leave/return preserves the residual |
| F3 | Coherence regimes | one `kappa` blends wave/rigid/shell/plume; load/connectivity collapses a component to debris | demo3d three impacts + a cut/collapse on one material record; fire/water regimes on hold |
| F4 | Transition ledger | `EventGroupoid` + support mutation; ignite/wet/dry/consume on hold | associative composition; no cross-source transition; shoot -> impact -> light -> fracture and cut -> collapse -> debris reported |
| F5 | Space-time harmony audit | one frame/clock/support/active set; views as projections; page/chart/portal overlaps | camera fly-through and transitions with no second frame/clock; `Stale`/`Unknown` honest |

**F1 status (2026-11-19).** The form law is degree-0 amplitude invariance;
`rheo_dzog::form` is its scalar projection. Landed projections: GPE probe/
guidance, water normal (`normal_form`), cloth strain (`Shell::strain_form`),
crack path (`Shell::damage_form` biases link fracture energy during
propagation), medium/plume (`FieldChart.medium_form` shapes the scatter
source), and dust (`terrain_dust` settles the height form in concave cells).
The sphere-lens caustic is not a scalar curvature projection: it is the inverse
ray-bundle Jacobian `|det DΦ|^-1`, regularized by the finite emitter. Near a
fold `J → 0`, so the response is `1/J`; a Laplacian of `J` diverges with the
wrong sign and order. The current `lens_form()` fabricates a `FormSample`; that
is the category error to remove. One defect is open: `FormSample::focus` traps
its weight in **[0.5, 1.0]** (`1.0 / (1.0 + |curvature|).clamp(...)`), so higher
curvature always dims. The signed weight and its A/B are the first correctness-hygiene gate. F1 is
otherwise closed for the memory-free relations; wetness is F2, not a new pass.

Order: measure and freeze, then E2 shadow first, then E1 base-shade partition +
visibility + field resolve, then F0.
Active demo3d work is core rendering (E4 caustics, displacement), then core
physics (material ladder, F3.2 + F4.2 support pair, F3.3 debris, F4.1 ledger).
F2 heat/wetness/fuel and the living transitions are on hold in the *Game
Mechanics Backlog*. F5 is the standing audit. The canonical order and gates are
in [`tasks.md`](../tasks.md).

### 15.3 What this buys visually

- A caustic is the inverse ray-bundle Jacobian of a boundary and source on the
  receiver, not a gain or a LUT.
- A cloth crease follows strain and catches light; a tear follows failed
  support and frays by material coherence.
- Fire and smoke follow vorticity and density form; no billboard flame.
- Water normals follow height/flow curvature; a prism adds dispersion to the
  same boundary relation.
- Cracks follow stress form and stop at material boundaries; debris carries
  provenance.
- Wet stone stays dark, a burned cell stays burned, a fire spreads along fuel
  and stops at a wet cell, heat shimmers: history is a sparse residual on the
  one support, not an object timer, and it survives streaming.
- A room answers a door or a breach through one transition ledger; GI, optics,
  and acoustics see the same boundary change.

The living-world visuals (wet stone, fire spread, remembered crease) are the
later game-mechanics layer; demo3d proves the rendering and destructible/cloth
physics first.

### 15.4 Falsifiers

- A selector is not idempotent, or a chart overlap depends on order/priority.
- A "magical" effect disappears at display gain 1.0; the form was never in the
  field.
- A memory channel needs a per-object clock or grows without bound.
- A coherence transition needs a new object type or a per-game branch.
- The transition ledger cannot compose shoot -> impact -> light -> fracture
  without a script.
- A camera fly-through needs a second frame, support, or active set.
- A form or memory feature requires a new pass without a measured consumer.
- A form projection scales with amplitude, or a Jacobian is forced through
  `form::sample`; the projection is the wrong relation.
- A support change needs a manual sync hook, a second world, or a script.
- A showcase is claimed on `demo3d` alone, or a 2D slice is asked to prove 3D
  shafts/apertures.
- A performance claim hides behind resolution downscaling.
- Memory is lost on page eviction, or a revisited cell resets.
- A breach or a settled debris field resets when the page is revisited.
- A living world needs a per-cell timer or a separate fire system.
- A destructible world needs a per-object fracture script or a second collapse
  system.
- A fully destructible showcase is claimed from a single local breach; load,
  collapse, and debris are the gate.

### 15.5 Honesty boundary

Hiley's groupoid/Clifford structure is "purely classical" until more structure
is added (`1211.2107`). The engine does not add that structure. "Quantum
potential" names a **form measurement**, not a steering force; a guidance
consumer needs its own measured gate. The Clifford density element and per-cell
spinors remain a v2 research track, never a per-cell runtime.

Engineering wording: **one support change, many lawful projections, with
history and provenance.** Status is explicit: support coupling is **partial**
(shadows/GI/scatter; acoustics is probe-only); F2 is **not started**; provenance
is **landed**, counterfactual branching is **design-only**. Do not write
"holomovement made executable"; that is a metaphysical claim, not an engine
claim.

The field makes the world **conditioned**; the game law makes it **agentive**.
Heat, wetness, fuel, and fire are channels on the support, not engine types.
NPC response, schedules, and quests stay in `field_law`/program.

### 15.6 The milestone sentence

The field is one process: its sections compose by relation, its materials
remember by relaxation, its light and matter follow form, not magnitude, its
transitions are a groupoid, and its renderer unfolds one explicate slice. That
is the harmony of space and time the next milestone is for.

### 15.7 Operational direction (2026-11-19)

The 1080p60 gate is the first constraint. The close glass view is **31.09 ms**
and the room baseline **35.27 ms**. E2's scatter field shadow cuts the shadow
delta **11.2–11.5 → 6.35 ms**; E1.2 cuts glass **6.83 → 1.15 ms**. The exact
direct 4 ms gate is open. `demo3d --e1` reads trace **8.29 ms**, base-shade
**17.65 ms**, glass **1.15 ms**, field **4.05 ms**. The E1.4 raster probe is **0.31–0.49 ms** for the static observed section; the
deferred visibility prepass + G-buffer + `shade_hit` path runs at **19.4–20.4 ms**
vs merged **29.4–30.0 ms** and differs from the merged frame in **0.18 %** of
pixels. The base shade remains the blocker, and inside it the **16-light loop**:
`count = 2` measures merged 25.06 and deferred **15.25** (under the gate). A
per-pixel source floor measured net zero. A per-cell source-set bake was built
(`light_mask_update`, one fetch per shaded pixel) and measured: **0.3 ms**, and
the image regressed (22.7 % of pixels at the cell centre, 0.71 % with a 9-sample
union) because the portal relation is a segment/portal crossing, not a per-point
predicate. It was reverted. The loop's expensive work already runs only for the
~4.5 lights that pass, so no exact per-cell relation reaches the magnitude cut's
4.6 ms. A magnitude floor was then measured: 1e-2 costs nothing and 1e-1 saves
0.8 ms for 9.8 % of pixels moved by >12/255, so that route is closed too. The
gate's measurement was also fixed: the GPU idles downclocked, so a 10-frame
warmup gave ±1.0–1.5 ms p95; 40 frames give ±0.06 ms on the merged split. The
E2 shadow delta is now **4.37 ms** (≤4 gate) and **4.5 ms of the pre-fix 5.18
was one closest-hit BVH shadow ray per pixel**. Passing the `Hit` to
`observed_intersect` by pointer instead of by value removed ~0.8 ms from the
merged frame, and shrinking the traversal stack from 64 to its bounded 32
removed another 3.5 ms (it had spilled to local memory), both bit-identical.
The product path is now the deferred one: the cell is **four colour
attachments** admitted by the hardware depth `Equal` test, which removed the
storage-write race that made the earlier storage-buffer version nondeterministic
(fixture repeat parity 8 px). Product **15.56–15.89 ms** at 1080p, merged
reference 24.66–25.33, image difference **83 px >12/255 (0.0040 %)**, fixture
parity **0 px** and repeat parity **0**, `prov mismatch 0`, E2 shadow
**3.40–3.46 ms**. Sustained fire at 1080p is **17.6 ms worst** (8 shots, no
growth) against the ≤16.7 gate. Making
synth-material cells take the one trace makes the deferred frame bit-exact
(0.000 %) but that is trivially the merged expression, and it costs the whole
win (25.8 ms). Two causes were ruled out: dropping the dynamic triangle range
from the cell pass changes nothing and costs 5 ms in fallbacks, and the page BVH
covers all 8140 triangles. The residual's root cause was a **depth-convention
bug**: the shell writes `clip.z/clip.w` (which wgpu maps straight to [0,1]) while
`window_depth` added the OpenGL half-scale, inflating every implicit-section
depth by ~0.02 so a capsule lost `Less` to shells up to twice its depth behind
it. Matching the shell's own quotient took deferred-vs-merged from **0.182 % to
0.0062 %** (128 px above 12/255, max 45, on edges) with the merged frame
bit-identical. The path is:

1. **Measure and freeze.** One observed reference scene; a pass partition
   (primary, shadow, GI, scatter, caustic, reflection, refraction, relief) with
   split-vs-merged occupancy.
2. **E1 + E2.** E2's scatter field shadow is **6.35 ms**; the exact direct 4 ms
   gate is open. E1.2 cut observed glass to **1.15 ms**; the remaining base
   shade is surface **~10.15 ms**, then the primary trace **8.29 ms**, then
   shadow **6.35 ms**. Attack surface/trace before more glass work. The combined
   gate is native 1080p **≤16.7 ms**.
3. **demo3d core rendering.** E4 is one boundary-transport operator with the
   inverse Jacobian and dispersion; the per-fragment `caustic_transport` is
   retired only after receiver parity. True displacement follows the budget.
4. **demo3d core physics.** The material ladder (arrow/cloth/wood/brick), then
   F3.2 load/collapse + F4.2 support mutation as one pair, then F3.3 debris,
   with the F4.1 ledger. These are the demo3d physics gates.
5. **Observed bundles.** A 2D `d_z = 0` observed slice (generality, provenance
   honesty; dormant GI, no 3D shafts) first; a 3D destructible world (cut ->
   load -> collapse -> debris) second; a second game family third. `demo3d` is
   the testbed, not the generality proof.

**On hold: game mechanics.** F2 heat/conduction/persistence, F2.3
wetness/fuel, the F4.1 `Ignite`/`Wet`/`Dry`/`Consume` transitions, the 3D
living world, and agentic response. The field makes the world conditioned; the
game law makes it agentive. Reopen after the demo3d rendering and physics
gates.

The magic claim is cost-gated and evidence-gated: one support change must
reorganize shadows, GI, shafts, matter, memory, and provenance without a second
world, a script, or a per-game branch. A living world is that change persisting
across streaming; a destructible world is that change removing support and
collapsing to debris. The static-world problem is a persistence problem: a world
that resets when the camera leaves is not living. Memory and support deltas
survive eviction as `Stale`, not a second world.
