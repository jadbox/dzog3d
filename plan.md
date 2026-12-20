# Holomovement v2 — Faithful Core Execution Plan

*Status: authoritative core plan, 2026-12-19. Supersedes the 2026-11-20
`Dzog Engine v2` proposal and the 2026-12-07 `Dzog v3` plan as the foundation
for `rheo-dzog`, `dzog-gen`, `rheo-dzog-render`, and `dzog-play`. The older
plans remain historical classical-explicate prototypes and compatibility
baselines.*

*Theory source: D. Bohm & B. J. Hiley, `../The_Undivided_universe.md` (read in
full for this plan), especially §§3–15. Design truth:
[`docs/whitepaper.md`](./docs/whitepaper.md) §"Holomovement v2". Measured
evidence and status: [`tasks.md`](./tasks.md). Measurement law:
[`docs/brainstorming/2026-12-19-source-seed-coherence-instruments-plan.md`](./docs/brainstorming/2026-12-19-source-seed-coherence-instruments-plan.md).*

**One law.** One undivided holomovement, one pre-space complex, one density
element, one propagator, one active set, one clock, one provenance channel.
Explicate geometry, light, material, bodies, observers and games are conditional
unfoldments of that state. The theory makes no final claim: like the book's
"mirror", every realization is a limited working hypothesis checked by
falsifiers.

## 0. Verdict on the current engine (why this plan exists)

The 6 s Q2 clip `out/1395_q2_clean3_observer_face_6s.mp4` is the honest current
ceiling: roughly the first two seconds replay the observed source face; the
remainder hands off to a dark, generic inferred room. The source-seed coherence
panel passes observed-pose metrics (Q2 ledger `257fabf54597`, I1–I5 green,
free-roam nine checks, reachable `1.0`), but the book's generative core is not
present:

- `crates/rheo-dzog/src/bohm.rs` is a two-slit toy; the production renderer
  never evaluates its quantum potential. `pilot.rs` consumes one hand-supplied
  phase gradient, not a state-derived whole wave.
- `crates/rheo-dzog/src/holon.rs` is a Cartesian cell/plane table; `C_ij`
  appears as distance-weighted atom adjacency, not as the book's dual contact
  matrix with explosive/implosive transforms and irreducible implicate cases.
- `crates/rheo-dzog/src/implicate.rs` stores sparse p-set atoms, motors and a
  continuous appearance field, but closure remains a room/chamber grammar
  (`unfold_planar_continuation`, `observed_level.rs` colour clustering).
- The renderer is a deferred/raster/BVH/GI/post pipeline over triangles,
  capsules and pages (whitepaper 2026-12-07 diagnosis). G5/G6 removed parallel
  authorities and is necessary hygiene, not a Holomovement core.
- `FieldFrame` defaults to identity across much of the render path; PGA motors
  are camera/page transforms, not the state algebra.
- `dzog-gen` is video reconstruction plus a hand-shaped closure kit. It has no
  inverse enfolding of a transformation algebra, no super-implicate field
  functional, no quantum potential, no configuration-space whole, and no
  dynamics from which "objects", lighting, and free-roam behaviour emerge.
- The green ontology sweep (`0` witnesses) greps for removed role branches and
  parallel transports. It cannot detect a Cartesian engine wearing the book's
  vocabulary. That false confidence is itself a defect this plan removes.

The 5% impression is therefore not a shader or per-clip data defect. The engine
is a classical explicate prototype, and `dzog-gen` is an observed-page projector
with procedural closure. The next gain requires the foundational law to be real.

## 1. Faithful scope and honesty boundary

We implement the **effective Holomovement ontology** of the book at two coupled
levels the book itself distinguishes:

1. **Configuration / implicate level (particles, local matter, active wholes).**
   Complex multi-component amplitude and phase on the joint configuration of
   active degrees of freedom; Clifford spinor/phase density element; guidance
   current, quantum potential, channels and limit cycles. Full exact
   configuration space is bounded to active wholes; larger systems use explicit
   conditional whole charts with an error bound and `Unknown`/truncation labels.
2. **Super-implicate level (continuous fields: light, sound, media, appearance
   response).** Wave functional over normal-mode amplitudes `q_k`; field beables
   `(φ, π)`, super-quantum potential, coherent states as the classical field
   limit, discrete excitations emerging from field-state channels.

Declared boundary: this is a discrete algebraic and GPU-effective realization of
the book's ontology, not a claim to simulate Planck-scale quantum gravity or
consciousness. It does not call a classical probability mixture a wave, does not
put a quantum label on an amplitude force, and does not treat the current
classical renderer as the classical limit until the limit is derived inside this
core. Like the book (§15.13), we keep the account revisable by measurement.

**Explicitly required book laws** (with the sections that govern them):

- `ψ = R e^{iS/ħ}`; `Q = -(ħ²/2m) ∇²R/R`; guidance `p = ∇S`; continuity
  `∂_t ρ + ∇·(ρ ∇S/m) = 0`; `Q` depends on form, not amplitude (§3.1–3.2).
- Many-body joint configuration, common information pool, nonlocal `Q`,
  factorization only when separable; context-dependent properties; no collapse,
  non-overlapping channels and inactive (empty) waves; channel bifurcations,
  states as limit cycles, capture/fission–fusion (§4–§6).
- Nonlocality is correlation without controllable signalling; context-dependent
  spin; antisymmetry/superselection as global constraints; classicality emerges
  when `Q` is negligible and environment/channel separation destroys interference
  (§7–§8, §10, §12).
- Stochastic extension: osmotic velocity `u₀ = D ∇ρ/ρ` and diffusion current
  `-D∇P`; relaxation to `P = |ψ|²`; many-body osmotic coupling is nonlocal —
  an explicit extension, not a replacement for the core (§9.5–9.7, §14.6).
- Bosonic field beables `(φ, π)`, wave functional `Ψ[φ] = R[φ] e^{iS[φ]/ħ}`,
  super-quantum potential, normal modes, coherent-state classical limit,
  emergent quanta (§11.3–11.9, §15.11).
- One preferred order of succession for instantaneous nonlocal beable
  connections; manifest predictions remain Lorentz-covariant and no-signalling
  (§12.1–12.8).
- Propagator/Green function prior to differential equations; holomovement as
  one movement; stable forms repeatedly maintained by unfold/re-enfold
  (§15.3–15.4). Order is recursive similar differences/different similarities
  (§15.6). Transformation algebra `T^n`, sums `Σ a_n T^n`, noncommuting
  generators, superposition over left and right ideals, projection operators
  (§15.7). Particles as converging/diverging wave structures, implication
  parameter `η` (sphere radius in the conformal model), no backward time
  (§15.8–15.9).
- Pre-space p-sets `e_i^p = ∫_{R_i} φ^p dμ` (15.21); dual field/region
  transformations (15.22–15.24); invariant pairing (15.25); contact matrix
  `C_ij` with locally-connected explicate reduction and irreducible
  implicate/curvature/horizon cases; geometry (projective → affine → metric)
  and spacetime emerge as distinguished contact structures (§15.10).
- Order of implicate orders and two-way coupling; superwave functional/density
  matrix as coarse statistical projection only (§15.11–15.13).

## 2. Core mathematics and engine objects

The single core crate `crates/rheo-holomovement` owns the following types and
laws. It has no renderer, video, bundle or game dependency; CPU exact reference
and GPU-upload POD layouts live together.

### 2.1 Pre-space complex and p-sets

```text
PreSpaceComplex
  regions: extended RegionChart records (boundary incidence, scale, chart link, provenance, uncertainty)
  p_sets:  e_i^p for every region i and field/configuration channel p (complex/Clifford section)
  contact: sparse ContactMatrix C_ij (complex weights in an enfolded representation) + boundary chains
  transforms: DualTransform { field α^p_q, region M^j_i } with groupoid partial composition
  chart:   derived explicate geometry embedding, valid only where C is locally connected
```

Rules:

- Regions and boundaries are extended; points, voxels, triangles, planes and
  meshes are derived chart quadrature, never the primitive authority.
- `e_i^p = ∫_{R_i} φ^p dμ`; p-set pairing is the scalar invariant under
  `α ⊗ M` (15.21–15.25). No field authority and region authority may be stored
  separately.
- `contact_locality(C)` computes the locally-connected reduction and a
  horizon/curvature residual. Irreducible implicate configurations must be
  represented and refused as local charts, not silently diagonalized into a
  room kit. Explicate space/metric is extracted from distinguished contact
  structure (Klein hierarchy), not assumed as a 3D grid.
- `OrderHierarchy` records recursive differences and differences-of-differences
  (pitch, orientation, repeat, aperture/contact rhythm); it feeds generator
  priors and closure without named style templates.

### 2.2 Implicate state, density element and active information

```text
HolomovementState
  config: active WholeChart(s) with complex multi-component wave element ψ_cfg = R e^{iS/ħ}
  spin:   Clifford density element ρ_C = ψ_L ε ψ_R (left/right ideals; phase retained)
  field:  super-implicate mode wave functional Ψ[q_k] = R e^{iS/ħ} (coherent/Gaussian/Fock sectors)
  contact: pre-space p-set/contact complex above
  provenance/uncertainty: observed constraints, inferred state, truncation/refusal labels
```

One propagator `T` (unitary/Green operator on closed sectors; explicit auxiliary
modes for environment/open channels) advances the whole state on one clock:
`ψ_{n+1} = T ψ_n`, `ψ = Σ_n a_n T^n ψ_0`, with noncommuting generators
represented. `unfold = T^†`; `enfold = T` (adjoint/residual update). Projection
operators `P_R` are idempotent and propagate by unitary conjugation; interference
requires superposition over both left/right ideals, never summing projection
operators into a mixed state.

Active information is computed from the state, not supplied as a steering field:

- single/whole configuration: `v = ∇S/m` (or `j/ρ` for multi-component spinor);
  quantum potential `Q = -(ħ²/2m) Σ ∇_n²R/R`; acceleration/guidance from
  `-(∇(V+Q))/m` or Hamilton–Jacobi; nodes handled in density/phase form.
- field sector: `∂_t φ = δS/δφ`, `π = δS/δφ`, and the super-quantum potential
  `Q[φ] = -(1/2) ∫ d³x (δ²R/δφ(x)²)/R`; field equation
  `∂_t²φ = ∇²φ - δQ/δφ` in the non-relativistic approximation. Active field
  normal modes `q_k` couple through `Q`; coherent states recover the linear
  classical field limit as occupation/amplitude grows.
- form-not-amplitude: uniform positive scaling of `ψ`/`R` leaves `Q`, guidance
  and beable paths unchanged; gradient/phase topology and contact boundaries are
  active; energy comes from the beable/body, not the guide amplitude.
- whole semantics: `Q` is computed from the joint configuration; a partition is
  independent only when its state factorizes up to the declared tolerance.
  Active wholes are tracked with provenance; capture/fission/fusion are changes
  in the whole/contact/channel structure, not scripted object handlers.
- no-collapse measurement: observer/measurement is an idempotent projection and
  channel interaction; unoccupied channels remain retained `Potentiality`
  records until decoherence/non-overlap renders them inactive. Only measured
  channels acquire `Observed` provenance.
- stochastic extension `StochasticLayer` (optional and labelled): osmotic
  `u₀ = D ∇ρ/ρ`, random flight `ξ(t)`, drift `v = ∇S/m + u₀ + ξ`, with
  equilibrium `P → |ψ|²`; many-body osmotic terms share the global configuration.
- preferred `SuccessionFrame` for nonlocal beable connections; manifest
  observers/projections are covariant, statistical no-signalling is gated.

### 2.3 Observation, generator seed and inverse enfolding

`HolomovementSeed` (format `HSEED4` or successor) is content-addressed and
contains the pre-space complex, state/mode/Clifford coefficients, constitutive
response kernels, observation measurements and provenance/uncertainty. It
contains no scene graph, mesh, material-role table or inferred source image.
Observed appearance pages are measurement boundary values attached to observed
regions only.

Generator law:

```text
video frames + poses/masks/depth
  -> ObservationOperators O_t (projective/camera/masked appearance measurement, covariance)
  -> inverse enfolding: optimize HSeed against fit observations
       E(S) = Σ_fit || O_t U_t(S) - y_t ||²_W + λ_order R_order(S) + λ_prov R_prov
  -> held-out chronological/spatial splits + negative controls
  -> HSeed (p-sets, contact C, density/modes, constitutive law)
  -> unfold at novel observer/idempotent/intervention through the same T
```

`R_order` penalizes unstructured Cartesian/kit complexity and rewards compact
local-connected contact, recursive order invariants and measured p-set/contact
conservation; it is not a style prior. Optimization uses exact adjoint/re-enfold
updates and coarse-to-fine active charts. Fit/holdout separation is enforced in
the artifact generator; no observed holdout enters the seed. The generator
replaces `observed_level.rs` clustering, `unfoldment.rs` chamber plans and
procedural room templates on the production path. Multi-window stitching
(X6.3) becomes one observation chain into one pre-space complex.

### 2.4 Renderer and player projection

`rheo-dzog-render` becomes `ExplicateProjection(HolomovementState, Observer)`:

- visibility/support: conditional beable/support distribution of the state along
  the observer's idempotent projection; observed surfaces are leaf constraints,
  not a separate BVH authority.
- radiance/light/material: super-implicate coherent field flux/energy response
  and region/contact constitutive tensors from the same state; no separate light
  list, GI cascade, material role or presentation transport authority.
- form/geometry: stable contact/distinction boundaries and p-set chart unfoldment;
  exact observed face keeps measured pages only on `Observed` regions and
  reproduces observed-pose checkpoints.
- bodies/agents: stable localized limit-cycle configurations plus beable
  trajectories guided/accelerated by the core; interactions change field/contact/
  aperture state; no engine type branches (`Actor`, `Cell`, `Sprite`) or
  per-object timers.
- GPU storage: sparse active `RegionChart` atlas carrying complex/Clifford
  p-set state and sparse contact rows; mode/coherent sector tables; one
  propagator clock; active-set streaming. Dense 3D Cartesian grids, triangle
  meshes and shader rosters survive only as derived chart quadrature or the
  `ClassicalLimitProjection` oracle.

## 3. Migration and deletion law

Every legacy path is on a named clock. Nothing may remain a second authority:

| Existing path | HV2 disposition |
| --- | --- |
| `observed_level.rs` colour clustering, `unfoldment.rs` chamber/planar continuation, `observed_world` scene graph | replaced by observation operators + inverse enfolder + HSeed; legacy bundle adapter read-only until HM8 |
| `RoomRenderer` deferred/BVH/GI/light loops, material role paths, separate screen/billboard transport | demoted to `ClassicalLimitProjection` oracle/golden baseline; delete after HM5 parity and gates |
| `HolonRegion` plane/cell table, `SeedAtom`/`ImplicateSeed` geometry | migrated into `PreSpaceComplex` p-set/contact/chart records; old codec decode adapter only |
| `bohm.rs`, `pilot.rs` toy two-slit/phase trait | replaced by `ActiveInformation`/state-derived guidance in `rheo-holomovement`; tests retained as core tests |
| `gpe.rs`/`gpe_gpu.rs` standalone local field | one sector of the core propagator/field-functional; no second simulation authority |
| `FieldFrame` identity default / camera-only PGA | `CliffordFrame`/density element derived from core; no authoritative identity default; camera is observer idempotent |
| `observed_start` page playback as the whole product | retained as `Observed` measurement truth (I1) and exact-start floor, not as the generator/renderer law |

G5/G6/G8/G9 remain necessary hygiene and evidence contracts; they are not
permission to stop at classical transport or grep-only conformance. The new
conformance gate must fail seeded violations of book laws, not just find removed
role branches.

## 4. Phases HM0–HM9 — each gated and falsifiable

A phase starts only after the prior gate passes (or its falsifier is recorded and
the design revised). Every phase lands code + focused tests + structured
gate/report + whitepaper/tasks update. No scalar score promotes a phase.

### HM0 — Baseline audit and contract freeze

- Work: run and archive the new `holomovement_audit_gate.py` on current HEAD;
  freeze `out/1395` measured baseline (observed span, I1–I5, free-roam, visual
  identity fail, truth ledger open); create `crates/rheo-holomovement` with
  schema/types and empty exact reference; add HV2 phases to `tasks.md` and the
  whitepaper section; extend the ledger/gates schema for HV gates. Old ontology
  sweep stays green as hygiene but is labelled insufficient.
- Gate: audit records every Cartesian/legacy authority, every unbacked
  Holomovement claim, and baseline hashes; the new conformance gate is red on
  current code with seeded mutants in all categories.
- Falsifier: a rebranded current path passes the audit; or a structural claim
  lacks a digest/measurement.

### HM1 — Pre-space complex, p-sets and contact algebra

- Work: implement `RegionChart`, `PSet`, `ContactMatrix`, `DualTransform`,
  `OrderHierarchy`, locality/horizon reduction, deterministic codec and
  `PreSpaceComplex` invariants. Implement synthetic projective/affine/metric
  chart extraction from locally-connected `C_ij`.
- Gate: exact p-set dual invariance under `α ⊗ M` (15.21–15.25); locally
  connected lattice recovers an explicate chart; irreducible/nonlocal/curved
  `C_ij` is refused as local or marked horizon; area/scale/order-hierarchy
  round-trip; seeded mutants (dense grid fallback, dropped dual term, forced
  local chart) fail.
- Falsifier: contact matrix is only a neighbor lookup/entry registry; points
  or triangles remain authoritative; a nonlocal pre-space is silently turned
  into a Cartesian grid/room kit.

### HM2 — Propagator, transformation algebra, Clifford density element

- Work: implement the one propagator `T`/Green operator, partial groupoid
  composition, noncommuting generator algebra, superposition/interference over
  left/right ideals, idempotent projection operators `P_R`, unitary propagation,
  `unfold`/`enfold` adjoints, `CliffordDensityElement` (`ψ_L ε ψ_R`), and
  observer idempotents on one clock.
- Gate: `T^m T^n = T^{m+n}`, associative partial composition, noncommuting
  order changes result, phase interference differs from mixed-state addition,
  `P_R² = P_R`, `T†T = I` within tolerance, pure state stays pure under
  propagated projection, Clifford observables/current recover from the density
  element; seeded mutants (positive-mixture proxy, per-cell independent update,
  identity frame default) fail.
- Falsifier: dynamics is a per-object update or lookup table; interference
  disappears into probabilities; projection becomes collapse/reset; algebra is
  decorative downstream of a Cartesian scene.

### HM3 — Active information and quantum potential core

- Work: implement exact `R,S,Q`, guidance/current, continuity/equivariance,
  spinor/Dirac current, quantum-potential force/guidance, form-not-amplitude
  normalization, nodes/density-phase regularization, phase topology/AB-like
  gauge case, energy ledger, and optional `StochasticLayer` osmotic/diffusion
  equations. Promote the existing toy two-slit tests into core law tests.
- Gate: two-slit trajectories bunch and linear/classical control does not;
  `Q` and paths invariant under uniform scaling of `ψ`; form change moves
  trajectories; phase flux/gauge topology shifts interference; chaotic
  stochastic relaxation approaches `P = |ψ|²`; many-body `Q` depends on joint
  configuration and factorization separates; spinor current/decomposition and
  contextual singlet spin density pass; no-signalling marginal check passes.
- Falsifier: amplitude scaling changes guidance/response; `Q` is computed from
  an energy density or fixed coefficient; phase is dropped from the core state;
  collapse replaces channel interaction; guidance is a hard-coded steering
  field rather than state-derived.

### HM4 — Whole configuration charts and super-implicate field functional

- Work: implement active `WholeChart` configuration factors with explicit
  coupling/separation tests and truncation error bounds; implement mode-based
  super-implicate wave functional, normal-mode quantum potential
  `Q[φ]`, coherent/Gaussian/Fock sectors, classical field limit, and hierarchy
  of implicate orders with two-way coupling hooks. No dense universal 3N
  allocation; active charts are sparse and labelled.
- Gate: exact small-N entangled reference (EPR/GHZ correlations and no-signalling,
  spin/current contextuality); factorization decouples only within bound;
  bosonic ground state static/local `Q`, excited/normal-mode nonlocal coupling,
  coherent state `Q` negligible vs energy as occupation grows, classical linear
  field recovered; two-slit/Pfleegor–Mandel-type interference; truncation error
  reported and never silently zeroed; seeded mutants (independent fields/per-
  object timers, amplitude-threshold coherent approximation, silent truncation)
  fail.
- Falsifier: wholes are grouping metadata; fields/light/sound have independent
  state; statistics/coherent limit cannot be derived from the field functional;
  active particles spin rigidly or intrinsic values are stored context-free.

### HM5 — Explicate projection renderer and GPU Holomovement kernel

- Work: implement the sparse GPU active pre-space chart atlas, complex/Clifford
  p-set and mode storage, one propagator update, observer conditional-projection
  visibility/radiance/material/appearance, and the `ClassicalLimitProjection`
  oracle derived from the same state. Preserve observed-pose truth and exact
  start; expose observed pages only on observed regions. Retire separate
  GI/light/material/presentation authorities after parity. Re-record canonical
  clips from the new path.
- Gate: deterministic observed-pose parity against the frozen 1395/Q2 canonical
  faces (`0 px` where deterministic pixel identity is expected); `demo3d --fixture`
  parity; classical-limit derivation agrees with old oracle only as an
  explicit `Q`-negligible limit with recorded residual; HV ontology sweep finds
  no second authority/entity-role branch/identity default; per-pixel resolve
  cost independent of emitter count; 1080p60 p95 ≤ 16.7 ms target on reference
  scene; sparse memory/streaming and window/headless parity.
- Falsifier: old Cartesian pipeline still writes pixels independently; observed
  pages leak to inferred regions; projection is just a relabeled shader; cost
  scales with lights/objects or exceeds budget without stated tradeoff;
  renderer state diverges from core state.

### HM6 — Inverse generator (`dzog-gen` v2)

- Work: build `ObservationOperators` (pose/mask/depth/appearance/photometric
  response with covariance and provenance), variational inverse enfolder with
  adjoint `T†`/re-enfold updates, `HSEED4` seed codec/digest, hierarchical
  active charts, held-out splits and controls. Rebuild Q2, Wolf3D, Doom II,
  Raptor, SMB3, Pac-Man and film-run canonical seeds through this path; promote
  multi-window X6.3 observed spans into canonical windows. Replace legacy
  `observed_level`/closure kit production assembly; keep only read-only legacy
  adapters until HM8.
- Gate: deterministic seed build; observed fit/held-out split enforced with no
  leakage; all four canonical C0–C4 coherence ledgers I1–I5 + free-roam pass;
  new HV held-out generator panel (future frames, novel cameras, p-set/contact/
  order conservation) beats current 1395/closure by frozen margin; negative
  controls (flat field, shuffled T/contact, amplitude-only, factorized classical,
  kit closure, observed-page leak) fail; X6.7d visual identity gate + blind
  source/render review pass; no source-type branch.
- Falsifier: inferred geometry samples observed pages; output is a scene
  graph/texture/room kit; held-out or novel views still look like the generic
  dark boxes; closure is a hash/template not state dynamics.

### HM7 — Live dynamics, interventions, capture/fission and free-roam

- Work: implement bodies/agents/props as conditional beables/excitations and
  stable limit cycles in the core; guidance by core `∇S/current/Q`; contact/
  aperture/field edits for opening doors, moving lights, tearing material,
  impacts, capture/fission–fusion; shared-present counterfactual branches;
  paired observed intervention capture for G3 (source clips with lamps/doors/
  cloth/actions when available; otherwise explicit paired capture required, no
  `predicted_only` pass). Remove per-object timers and actor/role policies from
  authority.
- Gate: all nine free-roam checks across canonical domains; predicted vs observed
  intervention outcomes pass where observed data exists (G3 check true only
  with observed counterfactuals); lamp/door/tear/impact changes propagate through
  the same state/active set/clock; counterfactual branches share the present;
  temporal stability/continuation coherence; window/headless parity; seeded
  scripted/overlay/layer hacks fail.
- Falsifier: world cannot answer an intervention or returns an intervention-
  independent frame; changes mutate a presentation layer/finite state machine
  instead of the one field; `agent` earned without an intervention record.

### HM8 — Public scale, showreel promotion, archive and completion

- Work: optimize public-scale capture/streaming throughput (X6.7i) with multi-
  window spanning; run full cross-domain gates; produce showcase MP4s in `out/`
  only after all gates; update whitepaper/tasks/truth ledger/docs/gates.json;
  delete legacy production paths and mark old plan as classical-limit history;
  prune storage under `/mnt/storage/opencode` (<10 GB).
- Gate: HV conformance + generator + renderer + free-roam + source-seed
  coherence + truth closure all green except explicitly data-blocked arms with
  recorded evidence; blind review confirms observed and inferred spans are the
  same world and dynamics; performance budget; no surviving parallel authority.
- Falsifier: any promoted clip fails held-out/intervention/identity or a
  surviving Cartesian authority still drives the output; docs claim completion
  without a digest/gate.

### HM9 — Order of subtle levels (research extension, non-blocking)

- Work: after core HM0–HM8 stability, nest two-way active-information levels
  (observation/agency/control) over the same state with explicit coupling and
  no dualistic module. Only the book's structural hierarchy is in scope;
  consciousness is not claimed or faked.
- Gate: higher/lower level two-way coupling changes dynamics and is measurable;
  no hard-coded terminal level; seeded decorative-module controls fail.

## 5. Gates, controls and evidence contract

1. **HV-C universal law gate (`holomovement_conformance_gate.py` + Rust exact
   reference).** Runs algebraic/physics identities in HM1–HM4; includes seeded
   mutants for every falsifier category. Must fail `1395`/current code and all
   mutants. Reports per-law checks, not token counts.
2. **HV-G generator gate.** Fit/holdout split, novel-view/future prediction,
   p-set/contact/order conservation, intervention prediction, blind identity,
   no observed leak; controls frozen from HM0. No scalar override.
3. **HV-R renderer gate.** Exact observed-pose parity as classical observation
   floor, novel projection from core state, one state/clock/active set, no second
   authority; CUDA/WGPU deterministic parity and cost ledger.
4. **Existing truth contracts remain.** `scripts/coherence_gate.py` I1–I5,
   `free_roam_gate.py` nine checks, `heldout_truth_gate.py`,
   `source_fidelity_gate.py` diagnostic, `ontology_sweep_gate.py` hygiene,
   `truth_closure_gate.py` movement digest; add HV artifacts to the truth
   closure. G3 passes only with observed counterfactual outcomes.
5. **No false promotion.** A visual or performance claim requires the matched
   H panel plus source-video coherence; a book-law claim requires executable
   equations and seeded violations; a truth claim requires artifact hashes and
   provenance. Volatile paths/timings never move the semantic digest.

## 6. Risks and honest limits

- **Configuration-space blow-up:** solved only by active whole charts with
  explicit bounds and exact small-N calibration; a silent truncation is a
  failure, not a speedup.
- **GPU cost of complex/Clifford density + propagator:** start with exact CPU
  reference and a small sparse GPU kernel; keep the classical-limit projection
  as an oracle while measuring; no dense volume or per-cell universal Clifford.
- **Inverse-enfolding identifiability:** observations constrain only measured
  channels; unobservable state is `Unknown`/`Hypothesized` via maximum entropy,
  not fabricated identity. H0 must include holdout/control budget before
  promising a canonical promotion.
- **Time/relativity:** one succession frame is a book-consistent choice, not a
  claim of Lorentz violation in manifest statistics; no-signalling and covariant
  manifest transforms stay gated.
- **Stochastic extension:** explicitly labelled extension; deterministic core
  must stand without it. `P=|ψ|²` is not assumed as a fundamental chooser.
- **No consciousness module:** book §15.12's subtle-level analogy informs
  hierarchy/participation but is not an engine claim.

## 7. Current open-task relationship

- C0–C4 source-seed coherence instruments and free-roam nine checks remain in
  force as the **scientific observation law**; passing them is necessary, not
  sufficient for HV2.
- X6.2–X6.6 / X6.7e/i remain the visual/coherence queue supervised by HV2; their
  observed-span, identity and performance deliverables are absorbed into HM5–
  HM8 rather than pursued as independent shader/closure work.
- G3 stays unchecked until observed counterfactual data exists; HM7 owns that
  acquisition/validation. G8 extends from branch greps to executable book-law
  conformance; G9 archives HV2 artifacts in the truth ledger.
- No phase is checked until its gate and seeded controls are green and the
  whitepaper/tasks evidence is updated in the same commit.

## 8. Research lane (provisional, not authoritative design change)

`tasks.md` §"HV2 research lane" tracks R1–R6 mathematical extensions with a
deterministic spike: `scripts/holomovement_research_spike.py`
(`/mnt/storage/opencode/holomovement_research/spike.json`). Provisional carry
order from the first spike: **R2** projective/gauge-invariant active
information and **R4** causal-unfold/adjoint-re-enfold into HM2/HM3; **R5**
channel-dilation provenance schema into HM2/HM3 (full environment dilation
deferred); **R3** certified hierarchical wholes and **R6** coherent/Gaussian
super-implicate field sector into HM4/HM5; **R1** discrete Clifford–Dirac
pre-space complex as a time-boxed R1a proof against HM1/HM2 exact laws and GPU
budget, not a blocker. Any candidate that fails its seeded mutants or adds cost
without a measured capability win is dropped.
