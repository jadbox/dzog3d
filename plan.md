# Dzog v3 Plan — Field Dynamics as the Primary Ontology

*Branch `v3` (from `v2-rheo`), 2026-12-07. This file is the v3 execution
plan. Design truth: [`docs/whitepaper.md`](./docs/whitepaper.md) §"Dzog v3".
Status and measured evidence: [`tasks.md`](./tasks.md). Full Rheo assessment:
[`docs/brainstorming/2026-12-07-v3-field-dynamics-plan.md`](./docs/brainstorming/2026-12-07-v3-field-dynamics-plan.md).
The v1/v2 system plan is archived at
[`docs/archive/dzogplan-2026-12-07-v1v2.md`](./docs/archive/dzogplan-2026-12-07-v1v2.md);
there was no prior `plan.md` to archive.*

**Motto.** One undivided pre-space, one generative pair, many lawful
projections. One frame, one Field–Region Complex, one active set, one
provenance channel, one clock. Form, not magnitude. Observed never upgrades;
inference is labelled.

## Diagnosis (measured, 2026-12-07)

- **The field governs light, not matter.** `RoomRenderer` is a deferred +
  raytrace hybrid over triangle soup, capsule primitives and GI cascades.
  The GPE complex field, MPM bulk and cloth shell in `rheo-dzog` are
  isolated kernels the renderer never consumes. Demo3d bridges sim→pixels
  by emitting CPU triangle streams every frame.
- **The algebra is decorative downstream.** `Cl4_0`/`Pga3` are defined and
  tested, but render/play use only `FieldFrame` (identity in practice; the
  PGA motor is never uploaded) and `MaterialSection`. The ECRS crates feed
  the CLI evidence pipeline, not the renderer.
- **Demo3d windowed mode never advances physics:** window clock 1/60
  (`crates/dzog-play/src/demo3d/window.rs`) vs scene clock 1/120
  (`crates/dzog-play/src/demo3d/scene.rs:807`); `Scene::step` rejects the
  mismatch. Headless probes at 1/120 work.
- **Doc debt (fixed this branch):** the whitepaper head (§§1–6) was lost in
  `889e67b`; restored from `5f4534a` with the v3 section and falsifiers
  13–18 added.

V3 is not a rewrite. The three strata are right; v3 promotes them from
specification to primary ontology and deletes the CPU explicate emission
path for dynamic matter.

## Thesis — book law → engine form

| Bohm–Hiley law | V3 form |
| --- | --- |
| Guidance **p = ∇S** (§3.1) | Madelung field (ρ, S); actors/projectiles ride ∇S + own thrust |
| $Q$ depends on **form, not amplitude** (§3.2) | Degree-0 form law everywhere; ×2-amplitude invariance is a gate |
| Active information (§3.2) | Field carries phase only; bodies book their own power |
| Common pool ⇒ objective whole (§4.2) | Shared phase coherence defines wholes; factorization = independence |
| Capture / fission–fusion (§5.5) | Pickup = capture, breach = fission, anneal = recapture |
| States = limit cycles (§5.4) | Attractors of guided flow; hits cross separatrices |
| Empty waves (ch. 6) | `Observed`/`Inferred`/`Stale` labels; camera = idempotent projection |
| Pre-space p-sets (§15.7) | Regions + two-sided apertures + contact algebra primary |
| Classical limit (§8) | Observed BVH path stays as the Q→0 limit, not a rival renderer |

De Broglie's double solution (nonlinear soliton core + linear pilot phase)
is the projectile law in the product path, replacing kinematic arrows.

## Phases — gated, falsifiable, in order

A phase starts only when the previous gate passes, or its falsifier is
recorded in `tasks.md` and the design is revised. Every measurement goes
to `tasks.md`; design changes land in the whitepaper in the same work.

### P0 — Baseline repairs (first)

- Work: unify demo3d on one clock — 1/120 scene clock with a window
  accumulator (`window.rs` DT 1/60 is the defect). Record the p50/p95
  ledger for step / prepare / upload / render on the reference scene.
- Gate: windowed physics, lamps and pyramid advance; ledger entry exists.
- Falsifier: any dt≠1/120 path still silently freezes (whitepaper #18).

### P1 — Field matter in the product path

- Work: one soliton projectile in the 3D GPE brick field replaces the
  kinematic arrow; the linear control (no saturating term) must disperse.
- Gate: survives the 26 m range, energy drift ≤1%/s, field step ≤6 ms.
- Falsifier: the soliton disperses like the linear control (#13).

### P2 — Guidance by form

- Work: steering by ∇S replaces the NavField gradient; NavField supplies S.
- Gate: alcove + corridor missions still complete; obstacle flexing with
  no per-agent avoid code.
- Falsifier: doubling field amplitude changes any path (#14).

### P3 — Capture/fracture as one lifecycle law

- Work: wood/brick/ceiling become cohesion fields; breach = channel
  separation opening support cells; pickup/anneal = capture. Per-target
  handlers deleted.
- Gate: missions complete; breach/fall/settle measured; no per-game branch.
- Falsifier: a target kind still needs its own contact code.

### P4 — One representation for dynamics

- Work: bodies render from ρ on GPU (seed: `trace_holon_field`); CPU
  `matter_mesh`/`cloth_mesh` emission for dynamic sections deleted.
  Observed BVH path untouched.
- Gate: prepare-time for dynamics ≈ 0, p95 improves, fixture parity held.
- Falsifier: density rendering regresses observed parity (#16).

### P5 — Algebra live

- Work: PGA motor actually uploaded; camera, page placement and rebase as
  sandwiches in $Cl(3,0,1)$; rebase epoch exercised.
- Gate: rebase correctness test, zero frame regression.
- Falsifier: motor path slower than baked matrices with no stated win (#8).

### P6 — Wholes (shared-phase swarm)

- Work: escorts settle into nodal valleys of a radiated carrier and flex
  around an obstacle with no per-agent steering (Chladni demonstration).
- Gate: formation measure passes with the steering code absent.
- Falsifier: formation needs pairwise rules — no pool, only parts (#15).

### P7 — Production gate

- Work: 1080p60 p95 ≤16.7 ms on the reference scene (#6); static caps
  (spheres/panels/lights) replaced by paging; ECRS crates feed support and
  material fits into the renderer input by data flow.
- Gate: the budget holds at 1.5 M active cells (#17).

## Demo3d v3 — what changes for the user

Same range, same controls, different physics underneath: arrows are
solitons that can interfere; cloth impact is capture into the support;
brick breach is fission; the enemy navigates by form and parts around
obstacles. The ~58 headless probe modes become the phase gates above;
file surgery is deletion-first (probe graveyard → gate table, per-target
handlers → projections, clock unified). No new renderer.

## Risks

- **CFL wall:** near-surface bricks + scaled wave speed + spectral global
  stratum. Not solved by wishing.
- **3D GPE cost/stability:** the 2D GPU kernel exists; 3D sparse bricks are
  the risk. P1 is one projectile before any agent.
- **Fit, not tuning:** soliton strength per material must come from the
  bundle fit with held-out residual.
- **Determinism:** fixed-order reductions and transport epoch.

## What v3 is not

No dense 3D volume. No per-cell Clifford runtime. No neural pixel writer.
No per-material solver. No second renderer. The observed mesh path is not
deleted — it is the classical limit.
