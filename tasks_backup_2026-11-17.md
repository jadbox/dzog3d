# tasksdz — Dzog continuum field build ladder

**Source of truth:** [`docs/dzogplan.md`](./docs/dzogplan.md). This file is the execution ladder, not a second plan.
**Status:** design resolved; `rheo-algebra` foundation landed (T0.0a–d); no Dzog field runtime yet. `TASKS.md` remains the active project ladder; this is the Dzog workstream.
**Rule:** a task is done only when its gate is measured and its evidence is in a ledger. A checkbox without evidence is not a pass.

---

## 0. Standing rules

- **GPU-first.** No CPU solver pipeline. A single-step kernel reference is allowed for unit tests; it never ships and never runs in the frame loop.
- **One field law.** `field_law` remains the authority for support, contact, impedance, cohesion, fracture, bounds, phase, and response. The continuum is an optional kernel.
- **One position.** Observed modes are kinematic. A carried mode reads the continuum reduction; a driven mode integrates force. No second trajectory.
- **One provenance.** `Observed` cannot be upgraded by simulation or a join. `Unknown` is a result.
- **No per-game branch.** Differences are data, dynamics classes, or sections. Field-off per bundle is valid; an all-field-off corpus fails the program gate.
- **No dense fine 3D volume.** Sparse shell + coarse volume fill + portal/spectral transport.
- **No neural pixels, no neural `Observed`.** The RRT proposes; deterministic kernels and gates dispose.
- **No status claim without a ledger.** Provisional passes are labelled; only the full rail+bot ladder is a PASS.
- **Fail forward, not sideways.** If a gate fails, fix the general law or disable the class; never tune per game.

---

## 0b. Crate boundaries

| Crate | Owns | Must not contain |
|---|---|---|
| `rheo-algebra` **new** | PGA/CGA, `FieldFrame`, idempotents, Hodge/DEC, Betti/harmonic, spectral/ROM algorithms, generic groupoid algebra, sparse interfaces. | Bevy, wgpu, repo runtime types, field/game semantics. |
| `rheo` | Base rays/surfels/field state/render; compatibility re-exports of extracted algebra. | Duplicate GA types, Dzog GPU pipelines. |
| `rheo-dzog` **new** | All Dzog simulation and field-rendering systems: field state, equations, GPU pipelines, `DzogRenderer`, transport/topology/ROM integration, event schema, fit, coupling, kernel reference. | Bevy window/UI; per-game code; a second runtime. |
| `rheo-session` | Bundle/section mapping, base resolve, continuum conversion, diagnostic data. | Field kernels, GPU pipelines, math algorithms. |
| `implicate-bevy` | Bevy window/UI/presentation; thin render-node adapter that calls `DzogRenderer`. | Dzog math, field kernels, GPU pipeline ownership, per-game branches. |
| `implicate-cli` | Headless `rheo diagnose` and producer verbs. | Bevy. |
| `rheo-testing` | QA actors/events/controls. | Field kernels. |

**Dependency law:** `rheo-algebra` is the only crate allowed to name `clifford`, `faer`, `sprs`, `dexterior`, or `petgraph` directly. `rheo-dzog` consumes the algebra API and owns all Dzog GPU/render systems. `implicate-bevy` owns only the Bevy node/UI.

**Existing algebra is extracted, not rewritten:**

| Existing source | Types | Destination |
|---|---|---|
| `crates/rheo/src/algebra/pga.rs` | `Pga3`, `Line3`, `Ray3` | `rheo-algebra::pga`; re-exported by `rheo::algebra::pga` |
| `crates/rheo/src/algebra.rs` | `Cl4_0`, `Bivector4`, `Rotor4` core | `rheo-algebra::cl4`; `rheo` keeps `Perturbation`/`PerturbationSignal` and `Rotor4Controls` |
| `crates/rheo-session/src/rrt/algebra.rs` | `CgaCompiler`, `AlgebraCost` | `rheo-algebra::cga`; `BodyAlgebra`/`RelationAlgebra`/`PgaStepInvariants` stay |
| `crates/rheo/src/algebra/tensor.rs` | Burn tensor helpers (`ray` feature) | stays in `rheo`; not algebra |
| `crates/rheo-session/src/motor.rs` | `Pga3` use | no move; use the re-export/algebra |

The refactor gate is `cargo test -p rheo -p rheo-session` unchanged, no duplicate `Pga3`/`Cl4_0`/`Rotor4`, and no `burn` dependency in `rheo-algebra`.

**Boundary test:** `cargo tree -p rheo-algebra` has no Bevy/wgpu; `cargo tree -p rheo-dzog` has no Bevy; `implicate-bevy` names no math/pipeline kernels. Record the result in the L0/L1 ledger.

**Math libraries (T0.0/T0.9):**

| Need | Library | Placement |
|---|---|---|
| PGA/CGA, motors, planes, `FieldFrame` | in-house fixed `#[repr(C)]` types; `clifford` optional oracle | `rheo-algebra` |
| Generated fixed PGA ops | optional `clifford-codegen` | `rheo-algebra` |
| Small dense matrices | `nalgebra` | `rheo-algebra` |
| Dense SVD/eigen/POD | `faer` 0.24 (offline) | `rheo-algebra::spectral` |
| Sparse assembly/operators | `sprs` (offline) or `faer::sparse` | `rheo-algebra::sparse` |
| Sparse low eigenpairs / rational Krylov / balanced truncation | `faer` matrix-free eigen/partial SVD first; custom LOBPCG/ROM if missing | `rheo-algebra::spectral` |
| DEC on simplicial meshes | prototype `dexterior`; also `deep_causality_topology`/`cartan-dec` | `rheo-algebra::hodge` |
| Cubical/sector complexes | custom incidence/boundary | `rheo-algebra::hodge` |
| Room/portal graph | `petgraph` (tooling/offline) or compact runtime adjacency | `rheo-algebra::graph` |
| Persistent homology | custom low-dim Betti/persistence | `rheo-algebra::hodge` |
| Offline FFT/IR analysis | `rustfft` (offline) | `rheo-algebra::spectral` |
| Offline parallelism | `rayon` | `rheo-algebra` |
| GPU buffers/pipelines | `wgpu`, `bytemuck`, `pollster` | `rheo-dzog` |

**GPU boundary:** `clifford`, `faer`, `sprs`, DEC libraries, and `petgraph` are CPU/offline. They never run in the frame loop. `rheo-dzog` owns the GPU runtime; `rheo-algebra` exposes fixed `#[repr(C)]` POD algebra types for uniforms/storage. Do not upload generic library types, dynamic matrices, or sparse structures.

**Dependency placement:** T0.9 declares optional crates in `crates/rheo-algebra/Cargo.toml` only; the top-level workspace gains no new dependencies. `rheo`/`rheo-session` gain only path deps on `rheo-algebra`.

**Not v1:** runtime `clifford` generic types; `ndarray-linalg` (BLAS/Fortran), `arpack`/`spectra` native, `gudhi` FFI, `tda_core` for mesh topology, a production `dexterior`/`deep_causality_topology`/`cartan-dec` commitment before the cubical/Betti/serde bake-off, generic multivectors per cell, Clifford Fourier in transport.

---

## 0c. Brainstorming decisions (2026-11-16)

Source: [`docs/brainstorming/2026-11-16-hiley-fieldchart-groupoid-review.md`](./docs/brainstorming/2026-11-16-hiley-fieldchart-groupoid-review.md)
and the Hiley profile update in [`docs/brainstorming.md`](./docs/brainstorming.md).

- **Process/groupoid:** chart overlaps compose by a smooth partition of unity;
  priority selects the active set and eviction order, not the sample. T3.12.
- **Idempotents/projections:** support masks and active-set selection are
  projections; the global field is the whole; `Stale`/`Unknown` are honest
  explicate limits. T3.9/T3.11.
- **Two groupoids:** chart bounds/source mask/medium are the orthogonal
  structure; the GI transfer/Neumann series is the symplectic evolution. The GI
  gather is a commutative diffusion, not a literal Moyal algebra.
- **Form vs magnitude:** the GI pass count uses a relative threshold and is
  invariant under uniform rescaling of the direct field; `GI_DISPLAY_GAIN` is
  presentation. T3.10.
- **No core quantum-field change now.** The mode-level Clifford density element
  (`ρ = ψ_L ε ψ_R`) and a per-cell form/albedo field are T3.13 research, not the
  next phase. Hiley's own construction is classical until more structure is
  added; the renderer keeps the §3.7 honesty boundary.
- **Next renderer phase:** T3.12 overlap gate + T3.9 scale/`Stale` + T3.11
  chart GI/provenance. The second GI bounce, multi-bounce metal, and
  SDF/material unification stay deferred.

---

## 1. Critical path and parallel tracks

```text
L0 algebra + contract/fixtures
  -> L1 GPU 2D local field + composite
  -> L2 2D authority/core coherence/fracture + 2D two-room slice
  -> L3 3D sector shell + Hodge/ROM transport
  -> L4 portal acoustics/GI/destruction/experience
  -> L5 corpus/RRT/product/release
```

| Layer | Deliverable | Exit gate |
|---|---|---|
| L0 | Algebra crate, contract, equations, kernel reference, schemas, fixtures | Tests pass; schemas refuse the first broken relation; `rheo-algebra` no Bevy/wgpu; `rheo-dzog` no Bevy. |
| L1 | GPU 2D field + composite | 1080p p95 ≤16.7 ms; base ≤8 ms; active/dense parity; soak. |
| L2 | 2D authority/core coherence/fracture + slice | Full 2D ladders; 2D two-room slice; form_gain win; media/ledger. |
| L3 | 3D shell + Hodge/ROM transport | 1.5 M cells ≤6 ms; bullets/portals; transport control; 1080p. |
| L4 | Portal acoustics/GI/destruction/experience | IR/RT60/GI; destruction; breadth smoke; experience; magic control. |
| L5 | Corpus/RRT/product | Corpus batch; program gate; genre matrix; release gate. |

Parallel tracks:

| Track | Tasks | Can run alongside |
|---|---|---|
| Capture/producer | T0.6, T0.7, T1.6, T5.1 | L0–L2 |
| Renderer/integration | T1.0, T1.4, T3.3, T3.8–T3.12, T3.14–T3.17 | L1–L3 |
| Transport algebra | T3.4, T3.5, T3.6 | L3 |
| Experience/product | T4.6, T4.7, T5.5, T5.6 | L4–L5 |

**External blockers:** base visual truth Q4/F1.4; SMB3 317 signoff; Wolf3D capture/COLMAP; SMB3 2D base 22–24 ms before optimization; the event/material-class extractor does not exist yet. The field cannot certify a base that is itself rejected.

---

## 2. Layer 0 — Contract, equations, fixtures (P0)

**Goal:** one field API, one kernel reference, all analytic and schema gates. No GPU yet.
**P0 reference landed:** T0.1/T0.2/T0.3/T0.4/T0.5/T0.6/T0.7/T0.8/T0.9 — evidence [`docs/ledgers/2026-11-16-rheo-dzog-p0.md`](./docs/ledgers/2026-11-16-rheo-dzog-p0.md) and [`docs/ledgers/2026-11-16-math-library-bakeoff.md`](./docs/ledgers/2026-11-16-math-library-bakeoff.md). T0.2's soliton gate passes on the complex GPE/Madelung field adopted in `dzogplan.md` §3.8; the acoustic law remains the linear/hydrodynamic limit. T0.6 is complete (synthetic recovery, cache, measured 0.61 us/bundle cold).
**Landed:** T0.0/T0.0a–d — evidence [`docs/ledgers/2026-11-16-rheo-algebra-foundation.md`](./docs/ledgers/2026-11-16-rheo-algebra-foundation.md).
**Execution order:** T0.0 → T0.0a → T0.0b → T0.0c → T0.0d → T0.1 → T0.2 → T0.3 → T0.4 → T0.5 → T0.7 → T0.6 → T0.8 → T0.9. T0.5 can run in parallel with T0.4/T0.7; T0.9 can start after T0.0.
**Exit gate:** `cargo test -p rheo-algebra -p rheo-dzog`; `cargo test -p rheo -p rheo-session` unchanged after extraction; every analytic/kernel fixture passes; `rheo.continuum/1` and `rheo.event/1` accept valid records and refuse the first broken relation; `cargo tree -p rheo-algebra` has no Bevy/wgpu; `cargo tree -p rheo-dzog` has no Bevy; no duplicate `Pga3`/`Cl4_0`/`Rotor4`; GPU POD layout tests pass; no generic `clifford` type in a GPU buffer.

- [x] **T0.0 — `rheo-algebra` crate.**
  - Depends: none.
  - Deliverable: crate skeleton; PGA/CGA/`FieldFrame`/idempotent core; module interfaces/stubs for Hodge/spectral/groupoid/sparse; dependency law.
  - Gate: `cargo tree -p rheo-algebra` has no Bevy/wgpu/repo runtime; `clifford` is isolated; core fixed-size types compile and pass mode-level tests.

- [x] **T0.0a — Existing algebra inventory.**
  - Depends: none.
  - Deliverable: inventory of `rheo::algebra`, `pga`, `tensor`, `rheo-session::rrt::algebra`, `motor`; dependency map and extraction order.
  - Gate: every existing algebra type has a destination or an explicit "stays" reason; no duplicate type.

- [x] **T0.0b — Extract pure PGA/CGA.**
  - Depends: T0.0, T0.0a.
  - Deliverable: `Pga3`/`Line3`/`Ray3` → `rheo-algebra::pga`; `CgaCompiler`/`AlgebraCost` → `rheo-algebra::cga`; compatibility re-exports.
  - Gate: `cargo test -p rheo -p rheo-session` unchanged; no duplicate `Pga3`/`CgaCompiler`.

- [x] **T0.0c — Extract Cl4/Rotor core.**
  - Depends: T0.0b.
  - Deliverable: `Cl4_0`/`Bivector4`/`Rotor4` core → `rheo-algebra::cl4`; `Perturbation`/`PerturbationSignal` and `Rotor4Controls` stay in `rheo`; `tensor.rs` stays.
  - Gate: existing algebra tests unchanged; no `burn` in `rheo-algebra`; no duplicate `Cl4_0`/`Rotor4`.

- [x] **T0.0d — GPU algebra layout.**
  - Depends: T0.0c.
  - Deliverable: fixed `#[repr(C)]` POD types for `FieldFrame`/`Pga3`/`Cl4_0`/`CgaCompiler`; `bytemuck` roundtrip; explicit padding/alignment.
  - Gate: size/alignment/roundtrip tests; no generic `clifford` type in any GPU buffer; GPU buffer layout documented.

- [x] **T0.1 — `rheo-dzog` crate skeleton.**
  - Depends: T0.0.
  - Deliverable: `crates/rheo-dzog` state, equations, provenance, error types; `src/ref_kernel.rs` single-step reference; depends on `rheo-algebra`.
  - Gate: compiles; no Bevy in `rheo-dzog`; no direct `clifford`/`faer`/`sprs` names outside `rheo-algebra`; kernel reference is not a solver.

- [x] **T0.2 — Equations and analytic fixtures.**
  - Depends: T0.1.
  - Deliverable: local acoustic update, CFL, exponential damping, energy, moving boundary, `form_probe`, 2D/3D parity fixtures.
  - Gate: 1D Fresnel, 2D soliton shape/velocity, CFL bound, energy drift, Doppler, z-invariant 2D/3D parity at the 3D-stable `dt`, `form_probe` amplitude ×2 invariant.
  - Status: all gates pass. The acoustic Fresnel/CFL/energy/Doppler/2D-3D/form-probe fixtures pass; the 2D soliton gate passes on the complex GPE/Madelung field adopted in `dzogplan.md` §3.8 (1D and 2D solitons hold shape/velocity over 1,000 steps with norm/energy conserved). The acoustic gain/lensing law is retained only as the linear/hydrodynamic limit. Schema migration to density/phase is P1. Evidence: [`docs/ledgers/2026-11-16-rheo-dzog-p0.md`](./docs/ledgers/2026-11-16-rheo-dzog-p0.md).

- [x] **T0.3 — Provenance and authority.**
  - Depends: T0.1.
  - Deliverable: observed kinematic, carried reduction, driven integration, branch provenance; `position_authority`; core coherence `κ_c` fallback.
  - Gate: a branch changes provenance; an observed mode is never overwritten; a wake-only field cannot pass `FieldReduction`.

- [x] **T0.4 — `rheo.continuum/1` schema.**
  - Depends: T0.1.
  - Deliverable: frame, local, global, roles, materials, sources, fit, budget; validation.
  - Gate: non-finite/unknown field refused; first broken relation named; no per-game name field.

- [x] **T0.5 — Identifiability fixture.**
  - Depends: T0.1, T0.2.
  - Deliverable: fit `c`, `γ`, `p_yield` from synthetic impact/bounce/decay; `Z` conditional on a calibrated reflection; priors/uncertainty.
  - Gate: known parameters recovered within tolerance; unidentifiable directions stay at prior and are labelled `Inferred`.

- [x] **T0.6 — Synthetic-first fit harness.**
  - Depends: T0.5, T0.7.
  - Deliverable: `demo/synthetic` ground-truth transitions; fitter recovers known params; cache by bundle hash.
  - Gate: recovery within tolerance; per-bundle cost measured; no real-source extractor yet. Evidence: [`docs/ledgers/2026-11-16-rheo-dzog-p0.md`](./docs/ledgers/2026-11-16-rheo-dzog-p0.md) (0.61 us/bundle cold, 0.07 us/bundle warm, 128 bundles).

- [x] **T0.7 — `rheo.event/1` groupoid.**
  - Depends: T0.1.
  - Deliverable: process/transition schema, relation enum (`Contact|Impulse|Fracture|Light|Portal|Spawn|Phase`), support/provenance, composition.
  - Gate: compose shoot → impact → light → fracture with no game label; an unknown relation is refused.

- [x] **T0.8 — Derived-constants audit.**
  - Depends: T0.2–T0.5.
  - Deliverable: initial table for `K_eff` floor, activity `θ`, band, `p_ref/v_ref/L_ref`, `γ_sleep`, CFL safety, `κ_p/κ_Q` (v2), `ε`, `θ_c`, form-gain margin, palette `ε`, spectral tiers, `Stale` budget, ROM rank/error; L3/L4 rows completed at their phase.
  - Gate: initial table covers L0/L1 constants, each with a derivation/declaring section and a falsifier; L3/L4 rows are completed at their phase and audited before T4.7. Evidence: [`docs/ledgers/2026-11-16-derived-constants.md`](./docs/ledgers/2026-11-16-derived-constants.md).

- [x] **T0.9 — Math library bake-off.**
  - Depends: T0.0; T0.2 for benchmarks.
  - Deliverable: `clifford` vs `clifford-geometry`; `faer` vs `nalgebra`; `sprs` vs `faer::sparse`; `dexterior` vs custom cubical; record winners/losers, dependency features, and pinned versions in `rheo-algebra` only.
  - Gate: chosen libraries compile in `rheo-algebra` only; runtime deps pure Rust; benchmark/error loser recorded; no `ndarray-linalg`/`gudhi`/`tda_core` mesh dependency.
  - Validation: `clifford` allocation/POD/compile; `faer` dense + matrix-free eigen/partial SVD with scratch; `sprs` sorted indices/duplicates/serde; DEC cubical/Betti/serde; `petgraph` tooling vs compact runtime.
  - Status: complete. Optional deps/features, per-feature compile gates, measured comparisons for dense eigen, sparse matvec, graph BFS, motor composition, and a topology Betti/serde comparison are recorded; evidence [`docs/ledgers/2026-11-16-math-library-bakeoff.md`](./docs/ledgers/2026-11-16-math-library-bakeoff.md). Winner: custom cubical topology; dexterior stays an optional prototype.

**Layer 0 falsifier:** a fixture that cannot be reproduced by the equations, or a schema that accepts a dangling relation. Fix the law/schema before GPU work.

---

## 3. Layer 1 — GPU 2D local field + composite (P1)

**Goal:** GPU-only 2D field over sparse bricks, seeded from a bundle, composited at 1080p.
**Execution order:** T1.0 and T1.7 in parallel → T1.1 → T1.2 → T1.3 → T1.4 → T1.5; T1.6 parallel from T0.7. T1.7 gates T1.1/T1.3.
**Prerequisite:** T1.0 base budget (can run in parallel with L0/T1.1).
**Exit gate:** 512×288 field p95 ≤2 ms; full frame p95 ≤16.7 ms at 1080p; base ≤8 ms; active/dense parity; no full-field readback; reduce→modes sync measured; 10-minute soak clean; `DzogRenderer` owns the pipelines in `rheo-dzog`; Bevy is a thin adapter.

- [ ] **T1.0 — Base budget check.**
  - Depends: existing base engine.
  - Deliverable: measure Pac-Man/SMB3/Raptor; move the 2D base to the GPU card/level path if >8 ms.
  - Gate: base p95 ≤8 ms at native size; the field budget is measured against the real base, not a assumed one.

- [x] **T1.1 — WGSL passes.**
  - Depends: T0.0, T0.1, T0.2.
  - Deliverable: wgpu device/pipeline bootstrap in `rheo-dzog`; density/phase (GPE/Madelung), luminescence, reduce + form probe; GPU buffers use `rheo-algebra` fixed types; ping-pong storage; no read-write storage textures.
  - Gate: short-horizon kernel-reference parity <1e-4 (32 steps) against `rheo-dzog::gpe`; long-horizon energy/shape/velocity invariants and golden traces within tolerance; form probe amplitude-invariant.
  - Status: complete for the isolated kernels. RK4 32-step **2.98e-8**, 1,000-step **3.28e-7**; form probe **2.79e-6** and amplitude-invariant; velocity **5.96e-7**; reduce norm/centroid/peak; luminescence **1.86e-9**; golden digest `0x948db525a07a7e31`. Bundle/`FieldFrame` wiring is T1.3/T1.4. Evidence: [`docs/ledgers/2026-11-16-gpe-wgsl-t1.1.md`](./docs/ledgers/2026-11-16-gpe-wgsl-t1.1.md).

- [x] **T1.2 — Active bricks.**
  - Depends: T1.1.
  - Deliverable: 2D `16×16` bricks, active list, deterministic prefix-sum compaction, indirect dispatch, sleep/wake decay.
  - Gate: active vs dense parity; a sleeping brick wakes without stale energy; no CPU readback in the frame.
  - Status: complete for the isolated reference. 2D 16x16 table; CPU/GPU multi-block prefix-sum compaction (65,536 slots); active-vs-dense parity **2.98e-8**; indirect dispatch; cell-map halo/indirection including partial edges (**2.98e-8**); activity decay and coldest-slot eviction. Frame/no-readback consumption is T1.3/T1.4. Evidence: [`docs/ledgers/2026-11-16-brick-table-t1.2.md`](./docs/ledgers/2026-11-16-brick-table-t1.2.md).

- [ ] **T1.3 — 2D bundle seeding.**
  - Depends: T0.4, T1.2.
  - Deliverable: chart cells, material classes, potential/`g`/`sigma`, modes, provenance, `FieldFrame` mapping.
  - Gate: Pac-Man/SMB3/Raptor rail frames unchanged with the field off; no per-game constant.

- [ ] **T1.4 — DzogRenderer and Bevy adapter.**
  - Depends: T1.1, T1.3.
  - Deliverable: `DzogRenderer` in the `rheo-dzog-render` plugin crate; `implicate-bevy` thin render node calls it; base RGBA + field shading; native-res pixel-art order; per-pixel provenance bit.
  - Gate: 512×288 field at 1080p p95 ≤16.7 ms; sim ≤2 ms; `rheo-dzog-render` owns pipelines; Bevy names no math/pipeline; no invented base pixels.
  - Status: CPU reference compositor, plugin descriptor, headless wgpu composite, live GPE density/amplitude upload, the GPU provenance mask, a surface-free handoff texture, and the budget landed in `rheo-dzog-render` (0 LSB parity; masks equal; 512x288 p95 0.549 ms, 1080p p95 5.486 ms on an RTX 4090 Laptop with readback). The `implicate-bevy` adapter is the only remaining, engine-adjacent item. Evidence: [`docs/ledgers/2026-11-16-render-wgpu.md`](./docs/ledgers/2026-11-16-render-wgpu.md).

- [ ] **T1.5 — Soak.**
  - Depends: T1.4.
  - Deliverable: 10-minute run on the three sources.
  - Gate: no NaN/Inf, no leak, no device loss; deterministic digest on the same backend.

- [ ] **T1.6 — Real-source event extractor.**
  - Depends: T0.7.
  - Deliverable: one general producer verb over `rheo.event/1`; per-bundle cost budget; cache by hash.
  - Gate: one Raptor/Doom event class extracted as transitions; the fit uses it; no per-game code.

- [x] **T1.7 — GPE continuum contract.**
  - Depends: T0.2, T0.4.
  - Deliverable: extend `rheo.continuum` to the adopted complex field: density/phase or `psi_re/psi_im`, potential, `g`, `sigma`; validation and bundle mapping; extend fit priors/identifiability to `g`/`sigma` (T0.5 stays the linear-limit check); name the acoustic fields as the hydrodynamic limit.
  - Gate: schema roundtrip/refusal; seeded bundle carries no acoustic-only field names; `rheo-dzog::gpe` is the parity target for T1.1.
  - Status: complete at the crate level. Full `ContinuumSection` ↔ `GpeField` roundtrip preserves metadata; density/phase/potential/g/sigma/grid/dt map with validation; material keys are the hydrodynamic limit (`density`/`bulk_modulus`/`damping`/`cohesion`), no acoustic-only names. Engine bundle seeding (T1.3) remains. Evidence: [`docs/ledgers/2026-11-16-continuum-t1.7.md`](./docs/ledgers/2026-11-16-continuum-t1.7.md), [`docs/ledgers/2026-11-16-gpe-fit-t1.7.md`](./docs/ledgers/2026-11-16-gpe-fit-t1.7.md). Evidence: [`docs/ledgers/2026-11-16-continuum-t1.7.md`](./docs/ledgers/2026-11-16-continuum-t1.7.md), [`docs/ledgers/2026-11-16-gpe-fit-t1.7.md`](./docs/ledgers/2026-11-16-gpe-fit-t1.7.md).

**Layer 1 falsifier:** active/dense divergence, a NaN, a missed frame budget, or a base that already misses 60 FPS. Fix the kernel/layout/base; do not lower the gate.

**Capture note:** T1.6 is on the parallel producer track. It may trail the L1 render exit, but it must close before T2.5/T5.1 rely on real-source fits.

---

## 4. Layer 2 — 2D authority, core coherence, fracture, diagnostic (P2)

**Goal:** the 2D field is co-authoritative, coherent, fracture-capable, and gated by the one-command diagnostic.
**Execution order:** T2.1 → T2.2 → T2.3 → T2.4 → T2.7 → T2.5 → T2.6; T2.8 after T2.1; T2.9 after T1.5/T2.1. The IDs are not the order; T2.7 de-risks before the full ladders.
**Exit gate:** full Pac-Man/SMB3/Raptor ladders with field on where the verdict passes; ≥1 class field-on with `form_gain` above null; 2D two-room destructible slice passes; ledger + 20 s MP4; no per-game flag.

- [ ] **T2.1 — Authority and core coherence.**
  - Depends: T1.3, T1.4.
  - Deliverable: provenance authority in the step; `position_authority`; core coherence `κ_c`; wake-only fallback; reports.
  - Gate: observed modes unchanged; carried modes read the reduction only above `θ_c`; wake-only falls back; branch correct.

- [ ] **T2.2 — Cohesion, fracture, swept contact.**
  - Depends: T2.1.
  - Deliverable: erosion, fracture events, mode split, cell clear, annealing; swept contact for dynamic modes.
  - Gate: synthetic fracture matches topology; fast projectile through a thin wall; rail/bot no regression.

- [ ] **T2.3 — Diagnostic.**
  - Depends: T2.1, T2.2.
  - Deliverable: `rheo diagnose` auto base+field when a continuum exists; `--backend` forces a side; controls, form gain, performance, provenance; no per-class flags.
  - Gate: declared field controls pass; negative controls lose; one report names the first broken relation.

- [ ] **T2.4 — Composite and provenance.**
  - Depends: T1.4.
  - Deliverable: dynamic-light-only, native-res palette quantization, zero-contribution `Observed`, field bit, fill-ratio/color-count gate.
  - Gate: base-vs-field A/B: no invented structure; palette delta within tolerance; zero-contribution stays `Observed`; changed pixel gets the bit.

- [ ] **T2.7 — 2D two-room destructible slice.**
  - Depends: T2.2, T2.4.
  - Deliverable: rooms, portal, fracture, composite, timebase in 2D; the architecture falsifier at 2D.
  - Gate: topology/fracture/portal/composite/timebase pass; no pop/stall; field on/off; provenance.

- [ ] **T2.5 — Full 2D ladders.**
  - Depends: T2.3, T2.4, T2.7.
  - Deliverable: Pac-Man/SMB3/Raptor rail + bot ladders; field on where the three-axis verdict passes; ≥1 `form_gain` win.
  - Gate: rail exact; bot coherent; no invented structure; no regression; an all-field-off 2D gate fails.

- [ ] **T2.6 — Ledger and media.**
  - Depends: T2.5.
  - Deliverable: ledger, `out/<index>_dzog_2d.mp4`, bundle.
  - Gate: `out/` media + ledger; operator review; base dependency Q4/F1.4 named if open.

- [ ] **T2.8 — Mode coupling record.**
  - Depends: T0.4, T2.1.
  - Deliverable: `ContinuumCoupling` (`Source | Boundary | Probe | Dynamic`), role/authority, serde, and tests; coupling is data, not a mode-type branch in the kernel.
  - Gate: one position authority per mode; observed is never overwritten; a source/boundary/probe coupling leaves the rail unchanged.
  - Status: record, serde, and authority validation landed in `rheo-dzog::coupling` and `ContinuumSection.couplings`; the rail regression test remains engine-side. Evidence: [`docs/ledgers/2026-11-16-coupling-t2.8.md`](./docs/ledgers/2026-11-16-coupling-t2.8.md).

- [ ] **T2.9 — Snapshot, branch, digest.**
  - Depends: T1.5, T2.1.
  - Deliverable: active-set clone + copy-on-write pool, action log, digest over complex/local/global/modes/provenance, deterministic prefix-sum order, double-buffered events, transport epoch.
  - Gate: same backend/actions/seed → same digest; branch budget; no full-field clone in the frame; branch records the epoch.
  - Status: reference snapshot/branch/digest landed in `rheo-dzog::snapshot` (canonical FNV over section + field, action log/epoch, JSON roundtrip). Engine active-set/COW integration and the branch budget remain. Evidence: [`docs/ledgers/2026-11-16-snapshot-t2.9.md`](./docs/ledgers/2026-11-16-snapshot-t2.9.md).

**Layer 2 falsifier:** a field-driven observed mode, a rail regression, a wake posing as a core, or an invented pixel. Fix the authority/render rule before 3D.

---

## 5. Layer 3 — 3D sector shell + Hodge/ROM transport (P3)

**Goal:** sparse 3D shell, bullet/portal continuity, 3D shading, two-layer transport certificate.
**Execution order:** T3.1 → T3.2 → T3.3; T3.4 → T3.5 → T3.6 after T3.2 (T3.3 can run in parallel with T3.4); T3.7 after T3.3/T3.6.
**Prerequisite:** L2 exit; T2.7; base Q4/F1.4 named.
**Exit gate:** 1.5 M active cells ≤6 ms; 3D p95 ≤16.7 ms at 1080p; no dense fine volume; bullet/doorway/thin-wall pass; transport control passes.

- [x] **T3.1 — 3D bricks.**
  - Depends: T1.2, T2.7.
  - Deliverable: `8³` bricks, halo/indirection bake-off, moving brick set for projectiles, pool/eviction.
  - Gate: 1.5 M active cells ≤6 ms; active/dense parity at a brick boundary; the loser is recorded.
  - Status: complete for the isolated bricks. 3D 8x8x8 table; CPU/GPU active-list compaction; decay, eviction, moving capsule set; CPU/GPU field kernel with cell-map parity (**5.96e-8** partial edges); 1.5M-cell budget (**p95 0.094 ms**); halo-buffer bake-off recorded (cell map wins, halo is the memory-favorable loser). 3D shading/sector shell are T3.2/T3.3. Evidence: [`docs/ledgers/2026-11-16-brick3-t3.1.md`](./docs/ledgers/2026-11-16-brick3-t3.1.md).

- [x] **T3.2 — Sector curtain + shell + volume fill.**
  - Depends: T3.1, T0.4.
  - Deliverable: sector curtains, two-sided shell, coarse traversable fill, portals as apertures; no watertight volume.
  - Gate: bullet crosses a doorway/portal with no gap; fast projectile through a thin wall; impact patch; no invented backside.
  - Status: complete at the isolated layer. `rheo-dzog-render::shade3d` CPU/GPU ray march over active 8x8x8 bricks; `geometry::SectorCurtain` with `Aabb` apertures and two-sided shell shading; `geometry::ImpactPatch` raises only existing surface density; doorway, thin-wall, sleeping-brick, and curtain+patch parity tests pass (**<=1 LSB**); 1080p p95 **5.404 ms**. Engine/Bevy integration is T3.3/T1.4. Evidence: [`docs/ledgers/2026-11-16-shade3d-t3.2.md`](./docs/ledgers/2026-11-16-shade3d-t3.2.md).

- [x] **T3.3 — 3D shading.**
  - Depends: T2.4, T3.2.
  - Deliverable: deferred, depth-aware, dynamic-light-only; palette/provenance; no static re-light.
  - Gate: 1080p p95 ≤16.7 ms; no dense volume; base-vs-field A/B clean.
  - Status: complete at the isolated layer. `rheo-dzog-render::deferred` runs a first-hit G-buffer pass (depth/position/normal/provenance) then a dynamic-light pass with palette quantization; CPU/GPU parity (**depth ≤1e-3**, **RGB ≤1 LSB**), base-vs-field A/B clean, 1080p p95 **10.633-11.666 ms**. Engine/Bevy integration follows T2.4/T1.4. Evidence: [`docs/ledgers/2026-11-16-deferred-t3.3.md`](./docs/ledgers/2026-11-16-deferred-t3.3.md).

- [x] **T3.4 — Hodge/DEC topology layer.**
  - Depends: T3.2, T0.0, T0.9.
  - Deliverable: room/portal complex construction in `rheo-dzog`; calls `rheo-algebra::hodge` for incidence/boundary, Betti/harmonic forms, topology hash, persistent-homology/Betti stability.
  - Gate: a portal/breach changes topology and invalidates; a small dent does not; no RT60 claim from topology alone.
  - Status: complete at the isolated topology layer. `RoomPortalComplex`, Betti numbers via `rheo-algebra::hodge`, harmonic cycle basis, persistent H0/H1 bars, Betti stability window, and topology hash/invalidation. ROM certificate wiring is T3.5/T3.6. Evidence: [`docs/ledgers/2026-11-16-topology-t3.4.md`](./docs/ledgers/2026-11-16-topology-t3.4.md).

- [x] **T3.5 — Certified ROM response layer.**
  - Depends: T3.4.
  - Deliverable: `rheo-dzog::rom` assembly; calls `rheo-algebra::spectral` for POD/rational Krylov/balanced truncation; declared domain, error bound, out-of-domain fallback; pack vs regenerate; IR/modes regeneration + hash.
  - Gate: IR/RT60/frequency-response error within the declared bound; load/hash; fallback works; loser recorded.
  - Status: complete at the isolated layer. POD, rational Krylov SISO, and balanced-truncation/Gramian paths with declared frequency domain/error bounds; deterministic hashes; pack-vs-regenerate (`RomPack`/`RomTraining`, `RationalKrylovPack`/`Training`, `BalancedPack`/`Training`); IR/modes assembly with same-topology patch; bundle load budget with pass/fail checks. Loser recorded: balanced truncation is the audit path (dense Lyapunov cost), POD packed wins snapshot load size. Engine transport wiring remains (engine-adjacent). Evidence: [`docs/ledgers/2026-11-16-rom-t3.5.md`](./docs/ledgers/2026-11-16-rom-t3.5.md).

- [x] **T3.6 — Transport certificate control.**
  - Depends: T3.4, T3.5.
  - Deliverable: portal-breach certificate control: topology invalidation, ROM domain/error/fallback, load/hash.
  - Gate: topology change → invalidation; same topology → perturbation/patch; out-of-domain → fallback; bundle/load within budget.
  - Status: complete at the isolated layer. Certificates for POD, rational Krylov, balanced truncation, and IR assembly. POD carries topology/ROM/domain/bound/fallback/load hashes; rational and balanced add frequency domain plus observed-error rejection; IR adds same-topology patching. Pack/regenerate parity and bundle load budgets are covered. Engine transport wiring remains (engine-adjacent). Evidence: [`docs/ledgers/2026-11-16-rom-t3.5.md`](./docs/ledgers/2026-11-16-rom-t3.5.md).

- [x] **T3.7 — Wolf3D/Quake probe.**
  - Depends: T3.2, T3.3, T3.6.
  - Deliverable: Wolf3D synthetic room / Quake rail probe.
  - Gate: rail/world/body parity; `Unknown` outside support; no dense volume.
  - Status: complete at the synthetic isolated layer. `rheo-dzog-render::probe` builds a 32x32x40 Wolf3D room (72/80 active bricks), `rail_cast` with `Inferred` hits and `Unknown` outside support, rail/world parity **0.12** (half-step) and body-in-front parity, plus a T3.6 room certificate that a breach invalidates. Real captures and engine integration remain external. Evidence: [`docs/ledgers/2026-11-16-probe-t3.7.md`](./docs/ledgers/2026-11-16-probe-t3.7.md).

**Layer 3 falsifier:** a dense global fine volume, a bullet/portal gap, a topology change missed, a ROM error-bound miss, or a missed budget. The sector/transport design is wrong.

---

## 5b. Layer 3b — FieldChart and the unbounded GI cascade (P3b)

**Goal:** one sparse local-field representation and an energy-thresholded GI
cascade. This is the renderer-side capability described in `dzogplan.md` §12;
it closes the fixed 8-chart/one-bounce limits without adding a second renderer.

**Depends:** T3.3, T4.2, and the demo3d harness. The global chart remains the
coarse base; local charts are refinements.

- [x] **T3.8 — FieldChart record and sampler.**
  - Depends: T3.3, T4.2.
  - Deliverable: replace the emitter-only `BulbChart` with a general
    `FieldChart` (bounds, resolution, priority, source mask, medium
    density/albedo, GI albedo, atlas slot); one sampler for global/local/emitter
    sections; 16-slot atlas; no chart-type branch.
  - Gate: a chart around a torch, a grate, and a room corner uses the same
    path; a two-torch corner is one chart with both sources and no double count;
    no chart seam.
  - Status: complete. The record, 16-slot `16³` atlas, source mask, priority,
    medium albedo, GI albedo, local GI channel, and one sampler are live in
    `rheo-dzog-render::room`; demo3d uses sixteen source charts plus one evicted
    duplicate (16/17). `chart_overlap` exercises the three roles with the same
    record: a torch chart with **two sources in one chart**, a source-free grate
    material section, and a source-free room-corner material section. Reversed
    order changes **0 pixels above 6 LSB** (max **1 LSB**); charts contribute
    **13,294** pixels, chart albedo **752**, local chart GI **5,898**. No
    chart-type branch. The CPU seam fixture
    (`chart_gi_blend_is_zero_at_the_edge_and_continuous`) and the shader-source
    constant check pin the edge margin.

- [x] **T3.9 — Active atlas capacity and degradation.**
  - Depends: T3.8.
  - Deliverable: priority/eviction, global fallback, `Stale`/`Inferred` label
    for evicted regions; 16-slot capacity; no validation error on overflow.
  - Gate: a 16-emitter scene keeps all charts; a 32-emitter scene evicts by
    priority, falls back to global, labels the degraded region, and does not
    crash or black-frame; 1080p p95 ≤16.7 ms.
  - Status: complete. Priority selection chooses the active set only; the
    sampler composes by partition of unity; global fallback and the
    `Rg8Uint` stale bit are live. demo3d measures **16 lights / 16 active of
    17 charts** at **13.5–14.9 ms mean / 15.5 ms p95**; the 17th duplicate is
    redundant, so it has no stale region. The `scale32` probe measures
    **32 lights / 16 active of 32 charts**, 16 evicted, **6,188 stale
    pixels**, **6.9 ms mean / 8.7 ms p95**, no black frame. Evidence:
    [`docs/ledgers/2026-11-16-demo3d.md`](./docs/ledgers/2026-11-16-demo3d.md);
    `cargo run -p rheo-dzog-render --profile fast --example scale32`.

- [x] **T3.10 — Unbounded GI cascade.**
  - Depends: T3.8, T4.2.
  - Deliverable: direct field once per frame; normalized gather `G`; Neumann
    iteration `L_{n+1} = L_0 + A · G L_n`; pass count derived from
    `ε`/`a_max`; safety cap and residual diagnostic; ping-pong textures; no
    fixed one-bounce limit.
  - Gate: energy bound `a_max^n · ||L_0|| < ε`; pass `n` vs `n+1` differs below
    `ε`; increasing the cap above the derived count does not change the result;
    direct-only A/B is measurable; 1080p p95 ≤16.7 ms.
  - Status: complete in the demo3d harness. `albedo 0.6` / `threshold 0.002`
    derives **13** passes and residual **0.0013**; the 12-vs-13 pass control is
    **0** changed pixels; direct-only vs full is **759,935** pixels and
    one-bounce vs full is **472,196**; 1080p **13.5–14.9 ms mean / 15.5 ms p95**
    (two rooms, 16 lights, 18 spheres, 16/17 charts). Evidence:
    [`docs/ledgers/2026-11-16-demo3d.md`](./docs/ledgers/2026-11-16-demo3d.md).

- [x] **T3.11 — Chart GI correction and 2D section.**
  - Depends: T3.10.
  - Deliverable: chart GI channel; global boundary values; local correction
    with edge blend; chart `gi_albedo`; 2D `d_z = 0` section; provenance label.
  - Gate: no double count; boundary continuity (no seam); 2D palette path uses
    the same law; chart correction is `Inferred`; bit iff final quantized output
    differs from base.
  - Status: complete in the room harness. Each active chart owns a 16³ local
    GI channel: the local direct field uses the chart source mask, the boundary
    is the global probe field, and the fragment blends
    `L_global + w_edge (L_chart - L_global)`. The `chart_gi` A/B changes **954**
    pixels; the cascade's per-cell `A(x)` from chart `gi_albedo` changes
    **3,494** pixels when all chart albedos are zero. The `Rgba8Uint` provenance
    join reports **0 mismatches**, **921,600 field pixels**, and a
    zero-contribution base frame with zero bits. The CPU seam fixture
    (`chart_gi_blend_is_zero_at_the_edge_and_continuous`) proves zero
    correction at the edge, monotonic continuity, and full local weight at the
    margin; a shader-source test pins `FIELD_EDGE` to
    `CHART_EDGE_MARGIN`. The GPU seam fixture reads the actual provenance
    coverage/correction channels on the back wall: coverage max **255**, max
    adjacent step **52**; normalized correction max **161**, max adjacent step
    **63**, edge correction **0**, interior **138**, no saturation;
    `out/t3_8_seam.png` is the lens image. The zero-extent chart axis
    is the `d_z = 0` section at the record/sampler level. The real 2D palette
    renderer and the Breakout TUI check are T3.17.

- [x] **T3.12 — Groupoid chart composition.**
  - Depends: T3.8.
  - Deliverable: overlap transitions as a normalized partition of unity;
    priority selects the active set, not the sample; support masks are
    idempotent projections; a synthetic three-chart overlap.
  - Gate: order-independent blend, weights sum to one, no chart seam; the same
    law at `d_z = 0`.
  - Status: complete. The partition-of-unity sampler and CPU
    normalization/order test pass; `chart_overlap` renders three overlapping
    chart roles (torch with two sources in one chart, source-free grate,
    source-free room corner). Reversing the chart order changes **0 pixels
    above 6 LSB** (max **1 LSB**); the chart-off / chart-albedo / chart-GI
    controls change **13,294 / 752 / 5,898** pixels. Evidence:
    `out/t3_12_overlap.png`, `out/t3_12_overlap_reversed.png`,
    `out/t3_12_nochart.png`.

- [x] **T3.14 — Two-room light separation and doorway aperture.**
  - Depends: T3.8, T3.9.
  - Deliverable: `RoomLight.room`, `RoomScene.side_room`, room filter in the
    direct pass, scatter source, GI direct/cascade, and FieldChart sources;
    Brick wall panels with two-sided shading normals; a doorway aperture.
  - Gate: main room eight lights; rear room eight candles; no cross-room
    direct/scatter/GI leak; rear room visible through the doorway; 16 lights and
    16/17 charts at 1080p ≤16.7 ms.
  - Status: complete in demo3d at **13.5–14.9 ms mean / 15.5 ms p95**. The doorway aperture now carries
    a direct portal path (T3.15); the GI cascade remains room-separated. The
    32-emitter scene and `Stale` label are T3.9.

- [x] **T3.15 — Doorway portal light.**
  - Depends: T3.14.
  - Deliverable: `RoomScene.portal`, `RoomLight.room`, and `room_light` segment
    transport; direct, scatter, and GI-direct paths admit cross-room light only
    through the doorway AABB; the GI cascade stays room-separated.
  - Gate: main room eight lights plus a local doorway spill; no wall leak; rear
    room visible; 1080p ≤16.7 ms.
  - Status: complete in demo3d at **13.5–14.9 ms mean / 15.5 ms p95**. The portal is direct/scatter/GI
    direct, not a full global transport coupling; the cascade separation is
    intentional. A one-cell cascade portal gather was tried and reverted: it
    changed at most **3 pixels** above 6 LSB (0 with a 4× rear-room boost), so
    a real portal solve needs an aperture flux, not a diffusion neighbor.

- [x] **T3.16 — Coarse FieldChart index.**
  - Depends: T3.8.
  - Deliverable: `FIELD_INDEX_DIMS` 32×16×32 `Rg8Uint` texture; single-chart
    fast path; overlap-cell fallback to the partition-of-unity loop; stale bit
    for evicted-chart regions; index built from the active set each update.
  - Gate: 16 active of 17 charts; one texture lookup per field sample; no seam;
    no crash; 1080p budget.
  - Status: complete in demo3d. The index trades a small chart-edge approximation
    for ~1.7 ms; chart pixels fall from 4,944 to 3,725 and the visible halo
    remains. Overlap cells use the full loop; the stale bit labels the `scale32`
    evicted regions (6,188 pixels).

- [x] **T3.17 — 2D Breakout TUI and no-special-handling regression.**
  - Depends: T2.4, T3.11, T3.12.
  - Deliverable: confirm the existing `rheo-dzog` Breakout demo still runs
    through the shared field law with no 2D-only engine branch; interactive TUI
    and `--bot --headless` both work; the `d_z = 0` section is the same chart,
    sampler, and provenance path as the 3D room.
  - Gate: `cargo run -p rheo-dzog --example breakout` starts, plays, and quits
    cleanly; `--bot --headless --frames 20000` reaches a terminal phase and
    prints the field digest; paddle/brick/wall field probes are unchanged; the
    renderer has no `Actor`/`Cell`/`Sprite` or game-name branch; the 2D
    provenance bit follows the same base-vs-field rule. A 2D-only code path is
    the falsifier.
  - Status: complete in the harness. The interactive TUI starts and exits `0`
    under a pseudo-terminal (`script -qec ... breakout`, key `q`). The headless
    path clears 50/50 bricks, phase Won, field digest `0x46e0b6ef99869837`
    (`--bot --headless --frames 20000`). `palette2d` renders a 320x180
    pixel-art base through `GpuComposite` with **4 palette levels** and two
    `FieldChart` sections at `d_z = 0`: overlap weights sum to **1.000000**,
    the zero-field frame leaves the observed base exact with zero bits, and the
    field frame has **11,600** changed pixels and **11,600** provenance bits.
    No game-name branch; the palette level is data. Evidence:
    `out/t3_17_palette2d.png`, `out/t3_17_palette2d_provenance.png`. The TUI
    remains the headless reference. The Bevy showcase is
    `cargo run -p implicate-bevy --profile fast --bin rheo-breakout`: shared
    `rheo_dzog::breakout` law, a 3D arena rendered by `rheo-dzog-render` with
    ball/paddle/impact lights, four charts, scatter, GI, and an emissive trail;
    `out/295_breakout_bevy.mp4`. See
    [`docs/ledgers/2026-11-17-breakout-bevy.md`](./docs/ledgers/2026-11-17-breakout-bevy.md).

- [x] **T3.18 — Support field and one-field GI.**
  - Depends: T3.14, T3.15, T3.17.
  - Deliverable: a `FieldSupport`/`FieldStratum` contract (one frame, one
    support, one active set, one provenance, one clock; GI, optical medium,
    scatter, and structural queries share the support; each keeps its own
    equation); a coarse GI support field from the structural complex (active
    free-space cells, inactive walls/closed doors, active portal apertures);
    one GI field over the level with an active-cell support mask; dense
    allocation is allowed when the active-cell/memory budget passes;
    `Brick3Field`-style compaction is an allocation optimization, not a
    transport partition. No per-room GI textures and no `room_at` in the
    cascade. Rooms and portals remain provenance/visibility scaffolds.
  - Gate: 4 rooms / 3 portals; one support; direct/GI through open portals; no
    wall leak; active-cell/memory budget; 1080p p95. Purity audit: no
    `room ==` in any stratum and no private per-stratum spatial grid. A
    transport branch on a room/sector id is the falsifier.
  - Status: complete. The one-field support/direct/portal gates pass: support
    **8,160 free / 288 aperture / 1,152 wall**, support A/B **325,805** pixels,
    no room-id branch. The sparse 4³ brick atlas/index/active table feeds the
    room renderer's fragment `gi_at`/`gi_global_at` and local-GI boundary
    (`RoomRenderer::new_sparse`, `gi_update_sparse`, `gi_cascade_sparse`). The
    4-room/3-portal chain has **180/180** active bricks; dense wins GI memory
    (**153,600 B vs sparse 305,000 B**), p95 is tied within run noise
    (**2.5–4.2 ms (latest 3.9 vs 4.2)**), and the sparse/dense frame difference is
    **2 px** above 6 LSB. The 64×20×64 level fixture has **96/1,280** active
    bricks; sparse wins memory (**596,480 B vs dense 1,638,400 B**) (2.75×) with p95
    tied (**3.5–4.0 ms (latest 3.5 vs 3.7)**) and image mean **0.0015** / max **18** LSB.
    demo3d `--sparse` renders with **0** provenance mismatches and no pixel
    above 6 LSB from dense; its fixed-atlas overhead loses memory
    (**295,328 B vs 144,000 B**), so dense remains the small-scene policy. The
    256-brick atlas is a bounded page; residency/overflow is T3.22. Gates:
    [`crates/rheo-dzog-render/examples/gi_level.rs`](./crates/rheo-dzog-render/examples/gi_level.rs),
    `portal_chain`, `gi_sparse`, demo3d `--sparse`. Design review:
    [`docs/brainstorming/2026-11-17-sector-less-gi.md`](./docs/brainstorming/2026-11-17-sector-less-gi.md).

- [x] **T3.19 — Aperture-native GI transport.**
  - Depends: T3.18.
  - Deliverable: portal/door apertures as active support cells/edges; openness
    scales transmission; the one cascade flows through them. No separate
    portal radiance map or per-sector coupled solve by default.
  - Gate: bright room warms its neighbour; closed door stops GI; moving door
    no pop; no wall leak; reference error; 1080p p95.
  - Status: complete in `portal_chain`. The middle door open vs closed changes
    **29,879** pixels; half-open support is **240 aperture / 1,200 wall** cells
    and changes **15,116** pixels from open, **13,669** from closed; the door
    sweep [0, 0.25, 0.5, 0.75, 1.0] changes every step
    **[3,435, 6,673, 7,291, 5,012]** pixels. The one-cell neighbour gather
    (≤3 px) remains the recorded loser; the field-native aperture is the path.
    The high-resolution reference differs by **21,670** pixels; p95 **3.6 ms**.
    No separate portal radiance map or per-sector coupled solve.

- [x] **T3.20 — Adaptive portal charts, destruction, and reference.**
  - Depends: T3.19.
  - Deliverable: local charts around portals/thin geometry with the one global
    field boundary; destructible walls change the support without a graph
    rewire; `Stale` transition; CPU/high-resolution reference for the
    4-room/3-portal fixture.
  - Gate: portal chart no seam; destruction changes transport; reference error;
    1080p p95; no per-game branch.
  - Status: complete in `portal_chain`. Four light charts plus four portal
    charts; chart GI A/B **10,696** pixels; the 4-room/4-portal support changes
    with the door/breach without a graph rewire; the breach support is
    **8,160/348/1,092** and changes **14,566** pixels; high-resolution reference
    **51,840 free / 1,008 aperture / 4,752 wall**, difference **21,670** pixels;
    p95 **3.6 ms**. The breach removes the wall panel and opens the support
    aperture; it is a structural breach, not a mesh-fracture solve.

- [x] **T3.21 — Field strata unification audit.**
  - Depends: T3.18.
  - Deliverable: migrate the light and volumetric strata (GI, scatter,
    structural queries) to the shared `FieldSupport`/active set; material
    strata (optical medium) use the same `FieldFrame` at their sampling
    resolution; remove private room partitions; keep one provenance and one
    clock. The matter `ψ`, GI radiance, optical medium, scatter, and structural
    support remain distinct strata, not separate worlds.
  - Gate: light/volumetric strata sample the same support; material strata use
    the `FieldFrame`; no private room partition; no `room ==` in any transport;
    optical/scatter A/B; 1080p p95; 2D `d_z = 0` uses the same contract.
  - Status: complete in the room harness. The GI cascade and the volumetric
    scatter both sample the one support mask; direct, scatter, and GI-direct
    use `portal_visible`; no `room ==` branch. The optical transmittance samples
    `optics_support` and skips inactive cells; the optical medium remains a
    material-property volume on the `FieldFrame` (not a room/sector grid).
    Structural queries build the support. The 4-room/3-portal chain and the 2D
    `palette2d` contract are the gates. Dense stratum grids are allowed as
    sampling resolutions; no stratum owns a room partition.

- [x] **T3.22 — Field pages, clipmap support, and active residency.**
  - Depends: T3.18, T3.21.
  - Deliverable: `FieldPage`/`FieldPageTable` keyed in the `FieldFrame`; pages
    may span rooms/portals/terrain; hierarchical `FieldSupport` far/mid/near;
    one active-set residency manager with priority, budget, and hysteresis;
    eviction to coarse fallback + `Stale`, unload to `Unknown`; no black.
  - Gate: one support/frame; no room-id/page-room key; p95/memory; no black;
    LOD no seam; reference patch.
  - Status: complete in the renderer harness. `FieldPage`/`FieldPageTable` in
    [`crates/rheo-dzog-render/src/pages.rs`](./crates/rheo-dzog-render/src/pages.rs):
    frame-keyed pages, `PageLod` far/mid/near, priority/budget/hysteresis,
    `Resident`/`Stale`/`Unknown`, `mark_stale`, and one-frame deferred residency
    (`begin_update`/`commit_pending`). Page LOD drives the sparse atlas: Unknown
    and Far bricks are excluded, Mid keeps a stable half, Near keeps all; the
    demo outdoor view is **90/144** bricks, the 4 km horizon **0/144**. The page
    snapshot packs Resident/Stale/Unknown/Outside into the one provenance
    target's blue channel (lens off). Dense/sparse outdoor A/B differs by **2 px**
    above 6 LSB. The 4 km horizon reference is mean **0.0213** / max **19**;
    sparse 1080p p95 **7.09 ms** / **295,328 B**, dense **7.16 ms** /
    **144,000 B**. The 100-room count was illustrative, not built. Design:
    [`docs/brainstorming/2026-11-17-large-levels-field-scaling.md`](./docs/brainstorming/2026-11-17-large-levels-field-scaling.md).

- [x] **T3.23 — Outdoor sky/solar boundary and terrain support.**
  - Depends: T3.22.
  - Deliverable: directional sky/sun boundary field; terrain/heightfield
    support; aerial perspective/medium; time-of-day as a boundary parameter;
    caves/buildings as support apertures/pages, not rooms.
  - Gate: 1–4 km outdoor fly-through; sun/sky A/B; far/near clipmap; p95/memory;
    no sector seams; reference horizon/terrain patch.
  - Status: complete in the renderer harness. `Sky` (sun direction/colour/
    intensity, horizon/zenith/ground, haze, `from_time_of_day`) and `Terrain`
    with far/near layers (256² far over 4 km, 256² near over 800×256 m) are in
    the room renderer; the shader blends the layers over 24 m, traces the
    heightfield, adds sky/sun on ray escape, sun shadowing, and aerial
    perspective. demo3d opens a z=24 doorway: sky A/B **571,824 px**, door A/B
    **921,195 px**, support **6,440/64/696**, outdoor 1080p p95 **6.3–10.5 ms**.
    The 12 s films fly to z=3,900 with **143 near / 145 far** frames: dense
    `out/293_demo3d_outdoor_4km.mp4` (**8.08 ms**, **144,000 B**) and sparse
    `out/294_demo3d_outdoor_4km_sparse.mp4` (**7.21 ms**, **295,328 B**);
    terrain **2,097,152 B**, page table **2,064 B**. The 4 km horizon reference
    is mean **0.0196** / max **14** (`out/t3_24_horizon_4km.png` + 2048×1152
    reference).

- [x] **T3.24 — Large-level streaming, doors, destruction, and provenance.**
  - Depends: T3.22, T3.23.
  - Deliverable: async page residency; doors/destruction update touched pages
    only; page-level provenance/Stale/Unknown; no full-field clone; one clock.
  - Gate: door/destruction A/B; streamed page labels; p95/memory; camera
    fly-through; no black.
  - Status: complete in the renderer harness. Page residency streams with a
    bounded **3-frame latency** queue (`begin_update` / `commit_pending`), so
    pending pages read `Unknown` until commit. The demo3d outdoor door flushes
    the queue, toggles support, and marks only its page `Stale`; sky/door A/B
    **571,824 / 921,195 px**. The 4 km films report **12 resident / 12
    pending(Unknown) / 256 stale** pages with no full-field clone. Per-pixel
    page labels use the one provenance target's blue channel (lens off): open
    doorway `resident/stale/unknown/outside 596,737/10,430/35,781/278,652`,
    closed `0/921,600/0/0`; the 4 km film frame is
    `0/0/393,961/527,639`. The stream is deterministic frame-boundary scheduling,
    not thread I/O.

- [ ] **T3.25 — Render report and explicit fallback semantics.**
  - Depends: T3.22–T3.24.
  - Deliverable: `render` returns `Result<RenderReport, RenderError>`; report
    field-on reason, active/resident bricks, page residency/LOD, GI bounces and
    residual, counts vs caps, per-stratum bytes, and fallback tier. Missing
    targets, shader/device failure, or over-budget scenes fall back to the base
    frame and carry a report; no silent `eprintln!`/black.
  - Gate: forced missing target and oversized scene produce labelled fallback
    reports; no-panic render path; report values match the scene.
  - Status: partial. `render` returns `Result<RenderReport, String>`; the
    report carries field/sparse mode, active/total bricks, GI bounces/residual,
    light/panel/sphere/chart/portal counts, and GI/terrain/page bytes. Bevy
    prints it. Missing-target/device-loss fallback tiers and forced-failure
    fixtures remain.

- [ ] **T3.26 — Scene validation and support consistency.**
  - Depends: T3.25.
  - Deliverable: `RoomScene::validate()` names the first broken relation:
    non-finite/degenerate geometry, invalid dims/materials, oversized arrays,
    panels outside active support, apertures not on a wall/portal, terrain
    overlapping room support, charts/lights outside the declared field.
  - Gate: each control fixture is refused with the first broken relation;
    valid demo scenes pass; no silent truncation of portals/charts/lights.
  - Status: partial. `RoomScene::validate` checks finite/degenerate camera,
    bounds, lights, panels, capsules, spheres, charts, portals, sectors,
    terrain layers, page snapshot, and option values; it refuses oversized
    arrays before GPU upload and names the first broken relation. Panels,
    portals, and sectors must stay inside the room bounds.
    `scene_validation_names_the_first_broken_relation` covers NaN light, panel
    overflow, and an out-of-room panel. Support/aperture/terrain consistency
    remains.

- [ ] **T3.27 — General field apertures.**
  - Depends: T3.26.
  - Deliverable: one `FieldAperture` relation (plane normal, bounds, openness)
    shared by support, `room_aperture`, `portal_visible`, GI direct/gather, and
    the AABB opening; no z-plane-only branch.
  - Gate: x/y/z and oblique aperture fixtures; GI/direct transport crosses
    each; no wall leak; one support.
  - Status: partial. Axis-aligned X/Y/Z apertures are shared by support,
    `room_aperture`, and `portal_visible`; `gi_support_marks_x_y_z_apertures`
    covers the support side. Oblique apertures and a GPU x/y transport fixture
    remain.

- [x] **T3.28 — Coarse GI fallback for page LOD.**
  - Depends: T3.22, T3.25.
  - Deliverable: coarse page/global GI probe field sampled by Far/Unknown page
    bricks; `Stale` until coarse is fresh; near/far LOD transition measured
    against a dense reference.
  - Gate: far-page fly-through has no GI discontinuity above the declared
    threshold; p95/memory recorded; no black.
  - Status: complete in the renderer harness. A GPU coarse pass (GI dims /4)
    writes direct light, then one coarse Neumann update writes the total; sparse
    `gi_probe` samples it when the brick atlas slot is absent; page state is
    `Stale`. `gi_parity` forces all pages Far and compares to dense:
    **mean 0.7593, max 6 LSB, 0 px above 6**, no black. The recorded loser:
    two coarse passes **mean 4.724, max 20, 22,934 px**; eight passes
    **mean 68.7, max 118** (overcount). One coarse pass is the policy.

- [ ] **T3.29 — Terrain GI policy and one-field boundary.**
  - Depends: T3.23, T3.27.
  - Deliverable: decide and measure whether terrain pages participate in the
    GI cascade or remain a declared boundary-only sun/sky layer; terrain pages
    join the same page/residency contract or carry a measured reference error.
  - Gate: 4 km horizon reference error, room/terrain bounce A/B, p95/memory,
    no sector seam.
  - Status: partial. Terrain remains a declared boundary-only sun/sky layer;
    the 4 km horizon reference is mean 0.0196 / max 14, and the sparse/dense
    4 km films are measured. A room/terrain GI bounce A/B and a reference
    terrain patch remain.

- [x] **T3.30 — Typed provenance decode.**
  - Depends: T3.25.
  - Deliverable: `ProvenanceSample` decoder for field/stale/page/lens channels;
    page state and diagnostic lens share the one target without raw-channel
    consumers.
  - Gate: lens on/off decode tests; zero-field remains observed; page state
    `0/1/2/3` decoded exactly; no second provenance target.
  - Status: complete. `decode_provenance` returns `field`, `stale`, optional
    `PagePixel` (`Resident`/`Stale`/`Unknown`/`Outside`) and optional lens
    `(coverage, correction)`; `provenance_decode_separates_page_and_lens`
    covers all four page codes and lens mode. demo3d page counts use the
    decoder; one provenance target.

- [ ] **T3.31 — Deterministic GPU fixtures and stage timings.**
  - Depends: T3.25–T3.30.
  - Deliverable: small fixed-camera GPU fixtures (320×180) for dense/sparse,
    page LOD, terrain seam, apertures, provenance, resize; optional GPU
    timestamps with CPU stage fallback; idle-machine p95 report.
  - Gate: fixture MAE/p95 thresholds recorded; dense/sparse and LOD parity;
    stage timings reproducible; no load-inflated claims.
  - Status: partial. `examples/renderer_report` is a fixed 320×180 scene with
    `RenderReport` assertions and separate update/render timing;
    `examples/gi_parity` renders dense vs sparse with a Resident/Near page
    snapshot: mean **0.0017**, max **1 LSB**, 0 px above 6. LOD/aperture golden
    fixtures and GPU timestamps remain.

- [x] **T3.32 — One FieldScene and one active-set manager.**
  - Depends: T3.26, T3.28.
  - Deliverable: `FieldScene` from observed support/surfels; geometry is a
    projection of support, not a parallel panel registry; one residency manager
    over pages, GI bricks, charts, and strata; per-stratum sampling resolutions
    allowed, separate active sets not.
  - Gate: multi-room + outdoor scene with one support/active set/provenance;
    no split residency; p95/memory; no black; `Stale`/`Unknown` labels.
  - Status: complete for the production path. `FieldScene` in
    [`crates/rheo-dzog-render/src/field_scene.rs`](./crates/rheo-dzog-render/src/field_scene.rs)
    owns the frame-keyed page manager and derives one `FieldFrame` (support,
    active bricks, charts, page/provenance). `RoomRenderer::update_with_frame`
    consumes it directly. The level adapter voxelises observed triangles into
    that one support, samples surfels, and projects the same pages into
    streamed lightmaps; `q2_stream` shows pending/resident labels. The
    combined gate is one merged scene: observed rooms + chunked terrain through
    `cut_opening` + `merge_levels`, with `observed_geometry_active` streaming
    pages. `combined_film`: pages 20/20/21, active 57,955–70,504 triangles,
    p95 **41.0 ms**, near-black **0.01%**. demo3d remains the synthetic
    panel-registry fixture; the production gate is the combined scene. See
    [`docs/ledgers/2026-11-17-production-level.md`](./docs/ledgers/2026-11-17-production-level.md).

- [x] **T3.33 — Field-native caustics and transparency.**
  - Depends: T3.27.
  - Deliverable: refractive boundary chart (normal, IOR, absorption, finite
    emitter radius, local caustic chart) for water/glass; keep the analytic
    sphere caustic as the control; no path tracer or photon map.
  - Gate: water/glass caustic reference error; p95/memory; declared scope or a
    recorded loser; no path tracer in the frame loop.
  - Status: complete. `caustic::RefractiveChart` is a 64×64 local boundary
    chart with normal, IOR, absorption, finite emitter radius, and wave;
    `examples/caustic_reference` reports mean **0.2974**, max **16.9356**,
    chart **16,384 B**, reference **28–37 ms**, `out/t3_33_caustic_reference.png`.
    The production shader also refracts the view ray through observed water
    surfaces and traces the transmitted ray; the controlled checker-floor
    fixture is `out/t3_33_water_refraction.png` at 960×540, p95 **22.6 ms**.
    The analytic sphere caustic remains the glass control. No path tracer or
    photon map runs in the frame loop.

- [x] **T3.34 — Production level adapter and acceleration.**
  - Depends: T3.32, T3.33.
  - Deliverable: generic observed triangle/surfel adapter for production
    worlds; BVH/grid traversal; chunked terrain; geometry/lightmap streaming;
    one field contract; no per-room transport partition. Quake 2, Doom 3, and
    SRTM loaders are optional stress fixtures, not engine requirements.
  - Gate: real-level camera fly-through; p95/memory; no black; GI/caustic
    reference patches within error; one support/active set/provenance.
  - Status: complete. `level::LevelAdapter` accepts any observed triangle
    level; `terrain::TerrainLevel` is a generic chunked heightfield builder,
    exercised on SRTM. Q2 BSP and Doom 3 `.proc` are stress fixtures for the
    same contract, not engine requirements. The combined gate merges observed
    rooms + chunked terrain into one support/BVH/page set.
    `ObservedGeometry` uploads triangles in BVH leaf order; `trace_observed`
    and shadow rays use the BVH. Evidence:
    Q2 20,027 tri / 15,477 nodes / 259,376 surfels,
    `out/296_q2_demo1_fly.mp4` p95 **48.2 ms**;
    Doom 3 54,380 tri / 32,605 nodes / 174,216 surfels, p95 **67.4 ms**,
    `out/297_doom3_corridor_fly.mp4`;
    SRTM terrain 50,562 tri / 32,767 nodes / 152,734 surfels, p95 **27.2 ms**,
    `out/298_terrain_alps_fly.mp4`.
    All three 120-frame AV1 films are 960×540 with no black frames.
    Combined gate: 70,504 triangles total / 58,925 active, 64 terrain chunks,
    9.7 MB observed, pages 20/0/12, dense/sparse GI mean 0.0410/max 26,
    caustic chart mean 0.3399, near-black 0.48%; film p95 41.0 ms and
    `out/299_combined_room_outdoor_fly.mp4`. `q2_stream`: pending 4 pages /
    0 active / 1 lightmap → resident 4 pages / 5,573 active / 8 lightmaps,
    1,326,800 B. Boundary: readers are stress fixtures; no WoW MPQ/ADT
    importer is required; GPU appearance is material mean colour × lightmap.
    See
    [`docs/ledgers/2026-11-17-production-level.md`](./docs/ledgers/2026-11-17-production-level.md).

- [ ] **T3.13 — Quantum-field research track: mode-level Clifford density element.**
  - Depends: the 2D gate, T3.11, and a measured consumer. **Research only; not
    the next phase.**
  - Deliverable: evaluate Hiley's Clifford density element `ρ = ψ_L ε ψ_R` at
    the localized-mode level against the complex GPE/Madelung state; phase,
    spin/geometry, and idempotent projection; no per-cell Clifford runtime. The
    scalar per-cell `A(x)` from chart `gi_albedo` is the §12.3 form field and is
    already live; this task is the Clifford/tensor extension beyond it.
  - Gate: a held-out mode fixture shows a measured advantage over the scalar
    field; no runtime dependency; no quantum-amplitude claim; 60 fps budget
    preserved. If no advantage, record the loser and keep the scalar field.
  - Status: deferred. The current field is classical and the plan's §3.7
    honesty boundary applies.

**Layer 3b falsifier:** a fixed one-bounce result that cannot be distinguished
from a converged cascade, a chart-type branch, a ninth-emitter error, a chart
seam, a 16-emitter frame over budget, a 2D-only branch, a transport branch on a
room/sector id, a page keyed by a room id, or a private per-stratum spatial
grid. Fix the record/cascade; do not add a second renderer.

---

## 6. Layer 4 — Portal acoustics, GI, destruction, experience (P4)

**Goal:** the full whole-field response and the player-facing contract.
**Execution order:** T4.1/T4.2/T4.3 parallel after T3.6 → T4.4 (after T4.1) and T4.5 (after T4.1/T4.3) in parallel → T4.6 → T4.7.
**Prerequisite:** T3.6, T3.7.
**Exit gate:** portal IR/RT60/door; diffuse GI; destruction no pop/stall; breadth smoke; experience contract; magic control.

- [x] **T4.1 — Portal transport and dynamic portals.**
  - Depends: T3.6.
  - Deliverable: portal transport + sector reverb + optional low modes; door open/closed.
  - Gate: two-room IR/RT60; door continuity; no pop/click; cost within budget.
  - Status: complete at the isolated transport layer. `rheo-dzog::portal` couples two sectors (RT60 + optional modes) through `smoothstep(openness) * aperture * (1 - loss)` with an acoustic delay; measured sector RT60 **0.601/1.200**, coupled **1.282**, closed door silent, `openness=1e-3` energy ratio **8.99e-12**, 48 kHz/1 s p95 **2.082 ms**. Engine portal assembly remains engine-side; audio output is T4.4, **ON HOLD**. Evidence: [`docs/ledgers/2026-11-16-portal-t4.1.md`](./docs/ledgers/2026-11-16-portal-t4.1.md).

- [x] **T4.2 — GI probes/radiosity.**
  - Depends: T3.6.
  - Deliverable: diffuse probe/radiosity transport + dynamic `L`; observed radiance discipline.
  - Gate: diffuse GI fixture matches reference; no invented observed radiance; no RTX claim.
  - Status: complete at the isolated diffuse-probe layer. `rheo-dzog::gi` solves patch radiosity (two-patch closed form exact), direct probe light with occlusion, and one diffuse bounce; `Observed` only from direct light, bounce is `Inferred`, unsupported is `Unknown`. 1024 probes x 8 bounces p95 **10.650 ms**. CPU reference only; no RTX claim. GPU probes/engine light integration remain engine-side. Evidence: [`docs/ledgers/2026-11-16-gi-t4.2.md`](./docs/ledgers/2026-11-16-gi-t4.2.md).

- [x] **T4.3 — Tiered destruction.**
  - Depends: T3.4, T3.5.
  - Deliverable: topology-first tiers, `Δλ/λ` secondary, `Stale` budget, one acoustics/GI event.
  - Gate: wall-hole fixture: no pop/stall; correct tier; `Stale` labelled.
  - Status: complete at the isolated destruction-policy layer. `rheo-dzog::destruction` applies topology-first tiers (Betti `[2,0]` -> `[1,0]`, certificate invalidated), `Δλ/λ` secondary (3.96% vs 0.204%), a stale budget that leaves the assembly/IR untouched, and exactly one acoustics/GI event per breach; 100 growth steps p95 **0.111 ms**. Engine trigger/GI plumbing remains engine-side; the audio event path is T4.4, **ON HOLD**. Evidence: [`docs/ledgers/2026-11-16-destruction-t4.3.md`](./docs/ledgers/2026-11-16-destruction-t4.3.md).

- [ ] **T4.4 — Optional audio.** **ON HOLD**
  - Depends: T4.1.
  - Deliverable: field probe + global spectrum; 48 kHz; material pitch; silent-first path.
  - Gate: stream clean; no source audio stolen; video path MP4/AAC-ready.
  - Status: **ON HOLD — paused by request.** The isolated signal layer remains in `rheo-dzog::audio` (48 kHz stereo material voice, silent-first PCM, Hann FFT; 1 s synthesis + spectrum p95 **2.278 ms**), but no further audio work will proceed. AAC encoding, device output, and the MP4/AAC mux are not being pursued. Evidence: [`docs/ledgers/2026-11-16-audio-t4.4.md`](./docs/ledgers/2026-11-16-audio-t4.4.md).

- [x] **T4.5 — Breadth smoke.**
  - Depends: T2.7, T4.1, T4.3.
  - Deliverable: Bomberman blast/block + Zelda torch/door/room.
  - Gate: discrete vs continuous destruction; light/portal; no progression in the field.
  - Status: complete at the synthetic isolated layer. `rheo-dzog::breadth` composes a discrete blast/block (`Topology`, Betti `[1,0]`, one event) against a continuous dent (`Modal`, `[2,0]`) and a Zelda-style torch/door/room (closed/open energy 0/514.6, RT60 0.641, probe origins 1/1/1, occluded direct 0); the 350-byte report has 0 progression/game tokens and smoke p95 **0.794 ms**. Actual Bomberman/Zelda engine ladders remain engine-side under T2.7. Evidence: [`docs/ledgers/2026-11-16-breadth-t4.5.md`](./docs/ledgers/2026-11-16-breadth-t4.5.md).

- [ ] **T4.6 — Experience contract.**
  - Depends: T4.1, T4.2, T4.3, T4.5.
  - Deliverable: causal attachment, material/room response, honesty, continuity; 10 s source/render slices; human signoff.
  - Gate: inventory agrees; `form_gain` above null; no detached overlay; visual review advisory only.

- [ ] **T4.7 — Magic control.**
  - Depends: T4.1, T4.2, T4.3, T4.5, T4.6; T4.4 audio is optional and **ON HOLD**.
  - Deliverable: two-room destructible + projectile + torch + palette + 6/60 Hz.
  - Gate: form gain above null and amplitude-invariant; core coherence/fallback; event composition; topology/ROM; destruction; experience; p95 ≤16.7 ms.

**Layer 4 falsifier:** an IR/RT60 mismatch, a portal/light pop, a destruction stall, a missed topology change, or an experience inventory mismatch. The global/experience layer is not ready.

---

## 7. Layer 5 — Corpus, RRT, product (P5)

**Goal:** prove the engine across hundreds of games, fit the RRT, ship a product.
**Execution order:** T5.1 → T5.2/T5.3/T5.6 in parallel → T5.4 → T5.5.
**Prerequisite:** L4 exit; magic control; base Q4/F1.4.
**Exit gate:** corpus batch + program gate + genre matrix + release gate; `out/` media and ledger; no per-game flag.

- [x] **T5.1 — Offline RRT fit.**
  - Depends: T1.6, T0.7, T4.7.
  - Deliverable: RRT fit over event-groupoid transitions; material/response/field parameters; held-out residual.
  - Gate: held-out residual beats the deterministic baseline; no per-game token; no pixels.
  - Status: complete at the isolated offline-fitter layer. `rheo-dzog::rrt_fit` fits `response = c[material] * energy^p * r[relation]` over `rheo.event/1` transitions with frozen priors for unidentifiable parameters; held-out RMSE **0.0831** vs baseline **3.0064** (gain 0.97), fit p95 **2.924 ms**, all parameters `Inferred`, no game token or pixels. The RRT proposer and real corpora (T1.6/T4.7) remain engine/data-side. Evidence: [`docs/ledgers/2026-11-16-rrt-fit-t5.1.md`](./docs/ledgers/2026-11-16-rrt-fit-t5.1.md).

- [x] **T5.2 — Field-as-teacher dataset.**
  - Depends: T5.1.
  - Deliverable: counterfactual `(state, action, response)` tuples for H4.
  - Gate: offline only; no runtime dependency; no `Observed` write.
  - Status: complete at the isolated dataset layer. `rheo-dzog::teacher` clones one field state per action, runs null/impulse/boost/potential RK4 rollouts, and records `(state, action, response)` deltas in an `offline_only` `rheo.teacher/1` dataset; 4 tuples, 1,986-byte JSON with no field payload, 0 `Observed` writes, base unchanged, generation p95 **15.561 ms**. H4 training/runtime integration remains engine-side. Evidence: [`docs/ledgers/2026-11-16-teacher-t5.2.md`](./docs/ledgers/2026-11-16-teacher-t5.2.md).

- [x] **T5.3 — Cross-source/multiplayer.**
  - Depends: L4.
  - Deliverable: one field, plural bodies/views; `NewInstance` provenance.
  - Gate: shared enemies/level/rules; determinism; no second simulation.
  - Status: complete at the isolated one-field/multi-view layer. `rheo-dzog::multi_view` advances one `GpeField` once per tick and updates plural `NewInstance` bodies from it; field digest matches an independent control, replay and view order are deterministic, and 8 ticks x 4 views cost p95 **2.602 ms**. Engine networking/shared rules and multiplayer transport remain engine-side. Evidence: [`docs/ledgers/2026-11-16-multi-view-t5.3.md`](./docs/ledgers/2026-11-16-multi-view-t5.3.md).

- [x] **T5.4 — Corpus batch.**
  - Depends: T4.7, T5.1.
  - Deliverable: `rheo diagnose --batch` field on/off; per-bundle three-axis verdict + `form_gain`.
  - Gate: no per-game flag; field wins only where supported; ≥1 field-on `form_gain` win; all-field-off corpus fails.
  - Status: complete at the isolated verdict-aggregator layer. `rheo-dzog::corpus` applies the three-axis verdict plus the `form_gain`/permutation-null margin; a mixed 6-bundle synthetic corpus yields 1 win and passes, all-field-off fails, unsupported high form gain never wins, reports contain 0 per-game tokens, and 1,000 rows aggregate in p95 **0.185 ms**. The `rheo diagnose --batch` runner and real bundles remain engine-side. Evidence: [`docs/ledgers/2026-11-16-corpus-t5.4.md`](./docs/ledgers/2026-11-16-corpus-t5.4.md).

- [ ] **T5.6 — Genre-breadth matrix.**
  - Depends: T4.7.
  - Deliverable: Pac-Man, SMB3, Raptor, Bomberman, Zelda, Doom, Quake rows; representation + participation + on/off.
  - Gate: each records representation/field participation/on-off; field off valid; no regression; no per-game flag.

- [ ] **T5.5 — Product and release.**
  - Depends: T5.4, T5.6.
  - Deliverable: product ladder, `out/` MP4 + `.rheob`, ledger, release report.
  - Gate: release gate; full rail+bot ladders; controls lose; provenance clean; no per-game flag.

**Layer 5 falsifier:** no measured field-on `form_gain` win on any gate source, a per-game branch, or an all-field-off corpus passing the program gate. Do not ship.

---

## 8. Measurement checklist (what remains)

| Measurement | Task(s) | Evidence |
|---|---|---|
| Crate boundaries | T0.0, T0.0a–d, T0.1, T0.9, T1.4 | `cargo tree`/source grep: algebra no Bevy/wgpu; dzog no Bevy; Bevy no kernels; existing tests unchanged; no duplicate types; no burn in algebra. |
| GPU algebra layout | T0.0d, T1.1 | size/alignment/roundtrip; no generic `clifford` type in GPU buffers. |
| Base 2D budget ≤8 ms | T1.0 | p95 report; GPU base path if needed. |
| GPU/kernel parity short-horizon | T1.1 | <1e-4 at 32 steps; invariants/golden. |
| Active vs dense parity | T1.2, T3.1 | state diff at brick boundary. |
| Field-off rail unchanged | T1.3, T2.5 | rail frames; no per-game constant. |
| 1080p60 p95 | T1.4, T3.3, T3.8–T3.11, T4.7 | stage split; 600 frames after warm-up. |
| FieldChart scale + GI convergence | T3.8–T3.12, T3.14–T3.21 | Two rooms, 16 lights / 16-of-17 charts at 13.5–14.9 ms mean / 15.5 ms p95; doorway portal spill; coarse chart index; 32-emitter scale probe at 6.9 ms mean / 8.7 ms p95 with 6,188 stale pixels; three chart roles (torch/grate/corner) on one record; partition-of-unity overlap/no seam (0 px above 6 LSB, max 1 LSB); local chart GI 954 demo3d px / 5,898 fixture px; CPU edge blend zero at the boundary and continuous; GPU seam coverage max 255, step 52; correction max 161, step 63, edge 0 (normalized, nonsaturating); 2D palette fixture 4 levels, 11,600 changed/bits at d_z=0; 4-room/3-open-portals + breach `portal_chain` support 8,160/288/1,152, active bricks 180/180, probes 11,520/9,600, cascade model sparse/dense bytes 187,200/153,600, support A/B 325,805, door A/B 29,879, half-open 15,116/13,669, sweep [3,435,6,673,7,291,5,012], breach 14,566, chart GI 10,696, reference 21,670, p95 3.6 ms; scatter support-gated; sparse room-renderer full-frame 4-room dense 153,600 B vs sparse 305,000 B (memory loser), p95 tied 2.5–4.2 ms, image diff 2 px; level 96/1,280 active, dense 1,638,400 B vs sparse 596,480 B (winner, 2.75×), p95 tied 3.5–4.0 ms, image mean 0.0015/max 18 LSB; demo3d --sparse 0 provenance mismatches, dense remains small-scene policy; provenance field bit 0 mismatches; `a_max^n < ε_rel`; no fixed one-bounce. |
| Production level path | T3.32–T3.34 complete | One `FieldScene`/active set/provenance; generic observed triangle/BVH/support/lightmap contract; combined observed rooms + 64-chunk terrain gate (70,504 tri, 58,925 active, 9.7 MB, p95 41.0 ms, near-black 0.01%); dense/sparse GI mean 0.0410; caustic chart mean 0.3399; GPU water refraction; no path tracer or room-id page partition. Q2/Doom3/SRTM are stress fixtures. |
| Renderer robustness | T3.25–T3.31 | Partial: `RenderReport`/`Result`, `RoomScene::validate`, axis-aligned X/Y/Z apertures, typed provenance decode, GPU one-pass coarse LOD GI (mean 0.759/max 6), and 320×180 dense/sparse + LOD parity fixtures landed; forced fallbacks, full support consistency, oblique apertures, terrain GI policy, and aperture/timestamp fixtures remain. |
| Large-level field scaling | T3.22–T3.24 complete | Frame-keyed `FieldPage`/residency, LOD sparse-atlas filtering, 3-frame streaming, one-provenance page labels, far/near terrain clipmap, 4 km sky/sun/terrain and a demo3d doorway; 12 resident / 12 pending(Unknown) / 256 stale; 4 km sparse 7.21 ms / 295,328 B, dense 8.08 ms / 144,000 B; terrain 2,097,152 B, page table 2,064 B; horizon reference mean 0.0196/max 14; no room-id page key. |
| Core coherence / wake fallback | T2.1 | `κ_c`, `θ_c`; wake-only fails. |
| Form gain null/scale | T2.5, T4.7 | form_gain > p95 null; amplitude ×2 invariant. |
| 2D two-room slice | T2.7 | architecture falsifier in 2D. |
| 3D active cells/bullets/portal | T3.1, T3.2 | 1.5 M cells ≤6 ms; no gap/tunnel. |
| Hodge topology invalidation | T3.4, T3.6 | Betti/harmonic/portal change; dent does not. |
| ROM error/domain/fallback | T3.5, T3.6 | IR/RT60/frequency bound; out-of-domain fallback. |
| Destruction tiers/Stale | T4.3 | no pop/stall; correct tier. |
| Experience contract | T4.6, T4.7 | 10 s inventory; human signoff; no detached overlay. |
| Program gate | T5.4 | ≥1 field-on form_gain win; all-off corpus fails. |
| Genre breadth | T5.6 | field off valid; no per-game flag. |

---

## 9. Definition of done

- L0–L5 exit gates pass with ledgers.
- At least one field-on product clip with `form_gain` above null, a human experience signoff, and no invented `Observed` content.
- The all-field-off corpus fails the program gate; field-off per bundle remains valid.
- The two-room destructible / magic control passes.
- No CPU solver, no per-game branch, no second runtime, no dense fine 3D volume, no neural `Observed`.
- Crate boundaries hold: `rheo-algebra` has no Bevy/wgpu; `rheo-dzog` has no Bevy; `implicate-bevy` has no math/pipeline kernels; existing algebra is extracted with compatibility re-exports and no duplicate types.
- GPU algebra layout is fixed POD: no generic library type in a GPU buffer; sizes/alignments/roundtrips tested.
- `out/` has the promoted MP4 + `.rheob`; the release report has the full rail+bot ladders and the first broken relation for any failure.

---

## 10. Stop rules

- No per-game flag or tuned constant.
- No second simulation/clock/state.
- No field-driven observed mode.
- No bare spectrum called a certificate; no ROM without a domain, error bound, and fallback.
- No topology claim as an acoustic response.
- No Clifford Fourier transform in v1 transport; research track only.
- No groupoid convolution in the frame loop; offline bookkeeping.
- No status without a ledger.
