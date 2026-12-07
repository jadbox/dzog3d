# Dzog v3 — Field Dynamics as the Primary Ontology

*Proposal, 2026-12-07. Basis: Bohm & Hiley, The Undivided Universe (1993);
`docs/dzogplan.md` (the v2 strata design); measured state of
`rheo-dzog-render` + `dzog-play::demo3d` (surveyed this date); rheo census and
reader gates over both trees.*

## 0. Diagnosis — what v1/v2 actually are today

The v2 design in `dzogplan.md` is sound and mostly *specified*. What is
measured in the tree is narrower:

- **The field governs light, not matter.** The product renderer
  (`RoomRenderer`, ~16.6k lines + 6.4k-line `room.wgsl`) is a deferred +
  fullscreen-raytrace hybrid over triangle soup (flat BVH), capsule/sphere
  primitives, voxel GI cascades and scatter volumes. The GPE complex field,
  MLS-MPM bulk and cloth shell exist in `rheo-dzog` but are **isolated
  kernels**; the renderer never consumes them. Demo3d bridges sim→pixels by
  emitting CPU triangle streams every frame.
- **Matter is explicate primitives.** Bodies are authored capsule lists;
  collision is plane-crossing tests with per-target handlers; released
  fragments fall as rigid translations. Entities are structs; interactions
  are manager checks.
- **The algebra is decorative downstream.** `Cl4_0`/`Pga3` are defined and
  tested in `rheo-algebra`, but the renderer uses only `FieldFrame` (in
  practice identity; the motor is never uploaded to GPU) and
  `MaterialSection`. `rheo-geometry/motion/relations/track/ingest` feed the
  CLI evidence pipeline, not the renderer.
- **Demo3d's interactive path is broken.** Window clock is 1/60
  (`window.rs:21`), scene clock 1/120 (`scene.rs:807`); `Scene::step`
  rejects mismatched dt before advancing, so in windowed mode physics,
  pyramid and lamps **never advance** — only the camera moves. All headless
  probes use 1/120 and work. One projectile at a time; per-frame full
  `RoomScene` clone + mesh re-emission regardless of change; demo-scale caps
  (32 spheres, 128 panels, 16-light bitmask).
- **Doc debt:** `docs/whitepaper.md` begins mid-bullet; its first header is
  §6b.1 at line 326. `dzogplan.md` §0 is the de facto spec head. V3 needs the
  head restored so there is one authoritative statement.

V3 is therefore **not a rewrite and not new subsystems**. It is the
promotion of the already-designed strata to primary ontology, plus deletion
of the CPU explicate emission path — making the field govern matter the way
it already governs light.

## 1. The v3 ontology — book law → engine form

| Bohm–Hiley law (book) | Engine form in v3 | What it replaces |
|---|---|---|
| ψ = R·e^(iS/ħ); guidance **p = ∇S** (§3.1) | Madelung field (ρ=R², S) on the support; beables (actors, projectiles) ride v = ∇S/m plus their own thrust | Kinematic projectile integration + flow advection |
| Q = −(∇²R)/R depends on **form, not amplitude** (§3.2) | Degree-0 form law at every consumer: guidance, caustic focus, fracture focus, cascade normalization (dzogplan §3.10) | Magnitude-tuned steering, gains, thresholds |
| Active information: weak form in-forms strong energy; energy is the body's own (§3.2, §5.2) | The field carries phase/potential only; bodies book their own power. Guidance ≠ force | Force-based steering; field-as-push |
| Many-body ψ in configuration space; **common pool ⇒ objective whole**, factorized ψ ⇒ independent parts (§4.2) | Shared phase coherence over a region defines a whole (swarm, room mode, fused body); loss of coherence = fission | Per-entity structs + manager grouping |
| Capture / fission–fusion: wholes form and dissolve as channels separate (§5.5) | Entity lifecycle law: pickup = capture, breach = fission, anneal = recapture, door = channel gate | Scripted per-target damage handlers |
| States are **stable limit cycles**; transitions = orbit moves between cycle sets (§5.4) | Actor/material states as attractors of the guided flow; hits push orbits across separatrices | HP integers + state machines |
| Measurement = channel selection; other packets persist as **empty waves** (§5.5–5.6, ch. 6) | Observer/camera is a projection (idempotent) over the one support; `Inferred`/`Stale` labels are the empty-wave discipline made visible | Camera as entity; silent completion |
| Implicate/explicate order; whole enfolded in each region (§15.3) | Support stores enfolded order (regions, apertures, material, phase); rendering is unfoldment | Triangle soup as the world |
| Pre-space: begin with **extended regions** (p-sets), contact algebra; locality is a special case (§15.7–15.10) | Regions + two-sided apertures + contact relations are primary; points/cells are derived sampling | Cell grid as ontology |
| Classical limit: when Q negligible, explicate self-determined motion (§8) | Observed BVH mesh path remains lawful — as the Q→0 limit, not a rival renderer | Dual-world suspicion |

De Broglie's double solution (§3.3) is the projectile law: a nonlinear
self-focusing core (the soliton that carries energy) phase-locked to a
linear pilot phase (the form that guides). This is already the shape of
dzoglang2d's GPE and of demo3d's "relaxed saturable soliton" coherent
sections — v3 makes it the product path instead of a probe.

## 2. Architecture — the three strata, re-founded

Keep dzogplan's strata; change what is primary in each:

- **Local stratum (matter).** GPE/Madelung on active bricks, near surfaces
  and actors only (the CFL wall stands: no room-scale time-domain wave at
  cm resolution — dzogplan §2.1). `MaterialSection` is the field's local
  dispersion law (impedance/cohesion = wave speed and self-focusing
  strength), fit from the bundle, never hand-tuned per game.
- **Global stratum (whole).** Portal/spectral transport = the propagator K
  over the support; room modes are eigenchannels of one pool. Light and
  sound are two flux projections of the same K — one transport, not two
  caches.
- **Structural complex (distinctions).** Regions, two-sided apertures,
  contact relations (§15.10 contact matrix, made concrete). `HolonPack`
  planes are already p-set-like; the support grid is their sampling, not
  their replacement.
- **Renderer.** Observed pages stay the authority (empty-wave discipline:
  inference labelled, never upgraded). Dynamic bodies render from field
  density on GPU (the existing `trace_holon_field` smin/smax superposition
  is the seed) — deleting per-frame CPU triangle emission for dynamic
  sections. Light remains the cascade, read as the flux projection.
- **Camera/frame.** `FieldFrame`'s PGA motor is actually uploaded; camera
  motion, page placement and rebase are sandwiches in `Cl(3,0,1)`. The
  observer is an idempotent over the support, never a body in it.
- **Guidance.** Agents and projectiles follow ∇S of the pilot phase.
  `NavField`'s geodesic distance potential is the special case S = distance
  — v3 generalizes the provider, keeping the mission gates it already passes.

## 3. Phases — each with gate and falsifier

- **P0 Baseline repairs.** Fix demo3d windowed clock (one clock: 1/120
  scene, window accumulator already exists). Record p50/p95 for step /
  prepare / upload / render on the reference scene. *Gate:* windowed
  physics advances; ledger entry exists. *Falsifier:* any dt≠1/120 path
  still silently freezes.
- **P1 Field matter in the product path.** One soliton projectile in the
  3D GPE brick field replaces the kinematic arrow; linear control wave
  without the saturating term must disperse. *Gate:* survives the 26 m
  range, energy drift ≤1%/s, field step ≤6 ms. *Falsifier:* soliton
  disperses like the linear control (nonlinearity not biting).
- **P2 Guidance by form.** Enemy/agent steering by ∇S replaces the
  NavField gradient (NavField supplies S). *Gate:* alcove + corridor
  missions still complete; obstacle flexing emerges without per-agent
  avoid code. *Falsifier:* doubling field amplitude changes any path
  (whitepaper falsifier #4) — form must be degree-0.
- **P3 Capture/fracture as one lifecycle law.** Wood/brick/ceiling become
  cohesion fields; breach = channel separation opening support cells;
  pickup/anneal = capture. Per-target handlers deleted. *Gate:* missions
  complete, breach/fall/settle measured, no per-game branch.
  *Falsifier:* a target kind still needs its own contact code.
- **P4 One representation for dynamics.** Bodies render from ρ on GPU;
  CPU `matter_mesh`/`cloth_mesh` emission for dynamic sections deleted
  (observed BVH path untouched). *Gate:* prepare-time for dynamics ≈ 0,
  p95 improves, fixture parity held. *Falsifier:* density render loses
  observed parity or costs more than emission.
- **P5 Algebra live.** Motor uploaded; PGA camera and page transforms;
  rebase epoch exercised. *Gate:* rebase correctness test, zero frame
  regression. *Falsifier:* motor path is slower than baked matrices with
  no stated win (whitepaper falsifier #8).
- **P6 Wholes.** Shared-phase swarm: escorts settle into nodal valleys of
  a radiated carrier and flex around an obstacle with no per-agent
  steering (the Chladni demonstration). *Gate:* formation measure passes
  with the steering code absent. *Falsifier:* formation needs pairwise
  rules — then there is no pool, only parts.
- **P7 Production gate.** 1080p60 p95 ≤16.7 ms on the reference scene;
  static caps replaced by paging (spheres/panels/lights); ECRS crates
  (geometry/relations) feed support and material fits into the renderer
  input — ending their orphan status by data flow, not by new code.

## 4. Demo3d v3 — what changes for the user

Same range, same controls, different physics underneath: arrows are
solitons that can interfere; cloth impact is capture into the support;
brick breach is fission; the enemy navigates by form and parts around
obstacles. The ~58 headless probe modes become the phase gates above
(each probe already prints its measures; P0–P7 name which probes are
canonical). File surgery is deletion-first: `mod.rs` probe graveyard →
gate table; `scene.rs` per-target handlers → projections; `window.rs`
clock unified. No new renderer.

## 5. Falsifiers (extend whitepaper §7, keep all twelve)

1. A soliton disperses like its linear control — the double solution is
   not implemented, only named.
2. Any guidance/path changes under uniform amplitude scaling ×2.
3. A "whole" (swarm, fused body) persists with no shared phase pool.
4. Density rendering regresses observed parity on any fixture.
5. Field step exceeds budget at 1.5 M active cells, or needs dense
   volume to hold quality.
6. Windowed and headless runs diverge in scene state at equal steps.

## 6. Risks, stated plainly

- **CFL wall** (dzogplan §2.1): mitigated by near-surface bricks + scaled
  wave speed + spectral global stratum. Not solved by wishing.
- **3D GPE cost/stability:** the 2D GPU kernel exists; 3D sparse bricks
  are the risk. P1 is deliberately one projectile before any agent.
- **Fit, not tuning:** soliton strength per material must come from the
  bundle fit with held-out residual, or v3 is a demo with better words.
- **Determinism:** fixed-order reductions and transport epoch, as in
  dzogplan §9.1.

## 7. What v3 is not

No dense 3D volume. No per-cell Clifford runtime. No neural pixel
writer. No per-material solver. No second renderer. The observed mesh
path is not deleted — it is demoted to its lawful place as the classical
limit, which is exactly the status Bohm–Hiley give explicate order.
