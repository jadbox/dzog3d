# The Undivided World Simulator (and Game Engine)

**Dzog Engine System v2 Proposal: Dissolving the Geometry–Lighting Split through Hiley's Algebraic Pre-Space**

*Status: The 2026-11-20 "Dzog Engine System v2" proposal below is Historical Classical-Explicate Design. The authoritative core foundation is **Holomovement v2 — Faithful Core Plan (2026-12-19)** immediately following. Its scientific observation law remains the **Source-seed coherence instruments**. Historical measured contracts remain in [`tasks.md`](../tasks.md), [`README.md`](../README.md), and [`docs/archive/dzogplan-2026-12-07-v1v2.md`](./archive/dzogplan-2026-12-07-v1v2.md).*

> **One undivided pre-space, one generative pair, many lawful projections.**
> One frame, one Field–Region Complex, one active set, one provenance channel, one clock.
> Geometry and light are dual explicate faces: a surface is a distinction, a field is its flux, a camera is an observer idempotent.
> Form, not magnitude. Memory on the one support, not per-object timers. Composition by relation, not per-game branches. Identity is provenance, not type. Observed never upgrades; inference is labelled.

**v2 Extension.** Geometry and light are not two systems sharing a coordinate frame. They are **dual explicate projections of one undivided Field–Region Complex**. A surface is a sharp optical–mechanical distinction; a light field is directional Clifford flux flowing through the exact same contact algebra; a camera is an observer idempotent unfolding a shadow manifold.

---

## Holomovement v2 — Faithful Core Plan (2026-12-19, authoritative)

**Status: authoritative core design and plan.** Execution detail:
[`plan.md`](../plan.md). Measured status:
[`tasks.md`](../tasks.md). Theory source: Bohm & Hiley,
[`../The_Undivided_universe.md`](../The_Undivided_universe.md), read in full
for this revision (especially §§3–15). This section supersedes the 2026-11-20
"Dzog Engine v2" proposal and the 2026-12-07 "Dzog v3" plan as the foundation
for `rheo-dzog`, `dzog-gen`, `rheo-dzog-render`, and `dzog-play`.

**Honesty verdict that triggered HV2.** `out/1395_q2_clean3_observer_face_6s.mp4`
passes the source-seed observation panel (Q2 ledger `257fabf54597`, I1–I5
green, free-roam nine checks, reachable `1.0`), but roughly the first two
seconds are observed-page playback and the rest is a dark generic inferred
room. Measured X6.7d visual identity remains fail (e.g. Q2 palette `.553 <
.58`, motif `.391 < .42`; Wolf visual `.462`). The reason is not polish: the
runtime is a Cartesian deferred/raster/BVH/GI renderer, `bohm.rs` is a
two-slit toy unused by production, `HolonRegion` is a cell/plane table,
`dzog-gen` is colour clustering plus a chamber kit, and the green 2026-12-19
ontology sweep only greps old role/transport branches. **We are not yet
simulating the book's Holomovement; we are a classical prototype using its
vocabulary.** HV2 makes the book's ontology and mathematics executable base
law, not a metaphor.

### 1. Faithful law: what the core must be

The book's mathematical structure we implement (citations are section numbers
of *The Undivided Universe*):

| Book law | Required executable law |
| --- | --- |
| Wave and active information (§3.1–3.2) | `ψ = R e^{iS/ħ}`; `Q = -(ħ²/2m) ∇²R/R`; `p = ∇S`; continuity `∂_t ρ + ∇·(ρ ∇S/m) = 0`; `mẍ = -∇(V+Q)` or Hamilton–Jacobi. `Q` and guidance are form-invariant under `ψ → cψ`; energy belongs to the beable, not the guide amplitude. |
| Many-body whole (§4.1–4.2) | One joint configuration wave for active wholes; `Q` contains all particles' Laplacians; common pool gives objective wholeness; factorization separates `Q = Q_A + Q_B`; no per-object preassigned interaction in place of the whole wave. |
| Transitions, no collapse (§5.2–5.5, §6) | Empty channels remain inactive potentiality; channel separation/overlap, bifurcations, limit-cycle families; capture/fission–fusion changes whole pools; measurement is participatory channel interaction with idempotent observer projection, never primitive collapse. |
| Nonlocality and classicality (§7, §8, §10, §12) | Nonlocal guidance/correlations with no controllable signalling; contextual spin from circulatory current `j_S = ∇×(ψ†σψ)/(2m)` (no rigid intrinsic spin); antisymmetry/global constraints; classical `Q→0` limit plus environment/decoherence; one preferred order of succession for nonlocal beables while manifest statistics are covariant; no von Neumann cut. |
| Statistics and stochastic extension (§9.5–9.7, §14.6) | Deterministic core + optional labelled `StochasticLayer`: osmotic `u₀ = D∇ρ/ρ`, diffusion `-D∇P`, drift `∇S/m + u₀ + ξ`; `P → |ψ|²` is an equilibrium/relaxation statement, not an axiom or sampled collapse. |
| Field beables and super-implicate (§11.3–11.9, §15.11) | Continuous fields `(φ,π)` with wave functional `Ψ[φ]=R[φ] e^{iS[φ]/ħ}`; super-quantum potential `Q[φ] = -(1/2) ∫ d³x (δ²R/δφ²)/R`; `∂_tφ = δS/δφ`, `π = δS/δφ`, `∂_t²φ = ∇²φ - δQ/δφ`; normal modes couple nonlocally via `Q`; coherent states recover the linear classical field as amplitude/occupation grows; emergent quanta are channel/discrete-mode structure. |
| Propagator and transformation algebra (§15.3–15.7) | Green propagator `ψ(z,t) = ∫ K(z-z', t-t') ψ(z',t') dz'` is prior to differential equations; `ρ_n = T^n ρ_0`, superpositions `Σ a_n T^n ρ_0`, noncommuting `T_1,T_2`; interference requires both left and right ideals (left/right density element `ρ = ψ_L ε ψ_R`); projection operators `P_R` idempotent and propagated by unitary conjugation, not summed into a classical mixture. Time/order is an implication structure (`η`; sphere radius in §15.9), not just a parameter. |
| Pre-space p-sets and contact matrix (§15.10) | Extended regions `R_i`, `e_i^p = ∫_{R_i} φ^p dμ` (15.21); field explosion/implosion `α^p_q` and dual region transform `M^j_i` (15.22–15.24) preserve the combined invariant pairing (15.25); contact matrix `C_ij` is sparse/unity in an explicate representation, complex/general under enfoldment; locally-connected reduction yields explicate geometry (projective→affine→metric), while irreducible `C_ij` is implicate/curvature/horizon and must refuse a forced local grid. |
| Order and hierarchy (§15.6, §15.11–15.13) | Order is recursive similar differences/different similarities; implement `OrderHierarchy`; higher implicate orders couple two-way to lower ones with explicit bounds; the theory is a limited mirror, revisable by falsifiers, not a final theory of everything. |

**Declared level.** HV2 realizes the book's effective ontology as a discrete
algebraic/GPU core: exact configuration charts for active local wholes,
field-functional/coherent-mode sectors for continuous fields, and a bounded
stochastic extension. It does not claim Planck-scale quantum gravity or
consciousness. This boundary is explicit in the core schema and must not be
used to smuggle in a hidden classical authority.

### 2. Core schema and architecture

**`crates/rheo-holomovement` (new pure core).** No renderer, video, scene, or
game dependency. Exact CPU reference + GPU-upload POD records:

```text
PreSpaceComplex:
  regions: extended RegionChart (boundary incidence, scale, derived chart link,
           provenance, uncertainty)
  p_sets:  e_i^p per region and field/configuration channel p (complex/Clifford)
  contact: sparse ContactMatrix C_ij (complex weights when enfolded) + boundary chains
  transforms: DualTransform { α^p_q, M^j_i }, partial groupoid composition
  chart:   explicate embedding only where contact_locality(C) succeeds

HolomovementState:
  config: active WholeChart(s) — joint complex multi-component ψ = R e^{iS/ħ}
  spin:   Clifford density element ρ_C = ψ_L ε ψ_R (phase/left-right ideals)
  field:  super-implicate mode functional Ψ[q_k] = R e^{iS/ħ}
          (coherent/Gaussian/Fock sectors)
  contact: the pre-space complex above; one provenance/uncertainty record
  ActiveInformation: derived R, S, Q, ∇S/current, spin current, super-Q
  Propagator T: one clock/unitary/Green operator + explicit environment modes;
                unfold T, enfold T†, projection P_R, groupoid partial products
  ObserverMeasurement M_o: idempotent observer projection; channel/potentiality;
                Observed provenance only for measured channels
```

**One clock, one state, one authority.** `T` advances the whole state;
observers/projections query conditional beables/expected responses; bodies,
light, material, geometry, sound and presentation are downstream. No object
type branch, per-object timer, separate light/material/transport table, or
identity `FieldFrame` default may be authoritative. The `ClassicalLimitProjection`
is derived from the same state and allowed only as the `Q`-negligible oracle
until deleted after parity.

**Renderer (`rheo-dzog-render` v2 — Explicate Projection).** Given
`HolomovementState` and observer idempotent, compute visibility/support,
radiance/light, material/form and exact observed-face projection from the same
p-set/contact state. GPU storage is a sparse active `RegionChart` atlas with
complex/Clifford p-set state, sparse contact rows, mode/coherent sectors and one
propagator update. Triangles/cells/planes are derived chart quadrature only.
Observed source pages remain measurement truth on `Observed` regions; inferred
regions never sample them.

**Generator (`dzog-gen` v2 — Inverse Enfolding).** Video yields
`ObservationOperators` (camera/idempotent, masks, depth, masked appearance
measurement with covariance), not a scene graph. The inverse enfolder fits
`HolomovementSeed` (`HSEED4`) by optimizing

```text
E(S) = Σ_fit || O_t U_t(S) - y_t ||²_W + λ_order R_order(S) + λ_prov R_prov(S)
```

with adjoint `T†` re-enfold updates, coarse-to-fine active charts, fit/holdout
separation and frozen negative controls (flat field, shuffled `T`/contact,
amplitude-only, factorized classical, kit closure, observed-page leak).
`R_order` encodes recursive order/contact simplicity, not a room template. The
seed holds p-sets, contact `C`, density/mode coefficients, constitutive response
and observation boundaries; no scenes, meshes, role tables or inferred source
images. X6.3 multi-window `motor_chain` stitching becomes one observation chain
into one pre-space complex. `observed_level.rs` colour clustering,
`unfoldment.rs` chamber/planar kit and synthesis closure leave the production
path.

**Interactions and bodies.** A body/agent/prop is a stable localized
limit-cycle/excitation configuration plus beable worldline guided/accelerated
by `∇S/current/Q`; capture, fission/fusion, tearing and opening are changes in
contact/coherence/channel structure of the same state. Interventions modify the
state, then unfold; counterfactual branches share the exact present. G3 passes
only with observed paired counterfactual data, never `predicted_only`.

### 3. Phases and gates (detail in `plan.md`)

Every phase requires code + tests + structured gate + whitepaper/tasks update;
no scalar score promotes a phase. Seeded mutants must fail every gate.

| Phase | Work | Hard gate / falsifier |
| --- | --- | --- |
| **HM0** | Audit baseline `1395`; build `holomovement_audit_gate.py`; scaffold `rheo-holomovement`; freeze evidence. | Audit lists every classical/legacy authority and unbacked claim; conformance red with seeded mutants. Falsifier: relabeled current engine passes. |
| **HM1** | Pre-space regions/p-sets/contact matrix, dual transforms, order hierarchy, locality/horizon charts. | Exact 15.21–15.25 invariant; locally-connected contact recovers chart; irreducible C refuses local grid. Falsifier: contact table is decoration/point grid forced. |
| **HM2** | Propagator `T`, groupoid algebra, noncommuting generators, left/right ideal density element, idempotent projections, unfold/enfold. | Semigroup/partial composition identities, interference vs mixture, `P²=P`, round-trip, pure-state preservation. Falsifier: per-object update / collapse reset / decorative Clifford. |
| **HM3** | Active information: `R,S,Q`, guidance/current, continuity/equivariance, spinor/Dirac current, nodes, stochastic extension. | Two-slit bunching vs linear control; amplitude×2 no path change; phase/AB test; spin contextual singlet; `P→|ψ|²` stochastic model; no-signalling. Falsifier: Q/guidance amplitude-dependent or hand-supplied. |
| **HM4** | Whole configuration charts, factorization bounds, super-implicate field functional/modes/coherent limit, two-way level hierarchy hook. | Exact small-N entangled reference; factorization decouples only within bound; bosonic ground/coherent/classical limits; truncation reported. Falsifier: independent fields, rigid spin, silent truncation. |
| **HM5** | GPU sparse pre-space core, propagator/projection renderer, classical-limit oracle from same state, migration off separate GI/light/material/presentation authorities. | Observed-pose `0 px` parity on frozen 1395/Q2 start; novel projection from core; one state/clock/active set; HV sweep green; 1080p60 p95 ≤16.7 ms target. Falsifier: second Cartesian authority or observed leak. |
| **HM6** | Observation operators, inverse enfolder, `HSEED4`, controls, multi-window canonical seeds (Q2/Wolf/Doom/Raptor/SMB3/Pac-Man/film). | Existing I1–I5/free-roam pass; new held-out novel-view/future prediction + p-set/contact/order panel beats 1395/closure; X6.7d identity + blind review pass; controls fail. Falsifier: scene graph/kit or generic dark room remains. |
| **HM7** | Live beable bodies, independent dynamics, contact edits/interventions, capture/fission, shared-present counterfactuals; G3 observed data. | Free-roam 9/9; predicted vs observed interventions pass with observed data; one field change propagates all; no per-object timers. Falsifier: layer hack/predicted_only/scripted target handlers. |
| **HM8** | Public scale/streaming, full cross-domain re-gate, showreels in `out/`, truth-ledger archive, legacy deletion. | All HV + existing gates green; blind review confirms same world/dynamics; performance/storage budgets; no surviving parallel authority. Falsifier: claim without digest or surviving old path drives pixels. |
| **HM9** | Research only after core: nested two-way subtle-level active-information hierarchy. | Coupling measurable, no decorative module; no consciousness claim. |

### 4. Evidence contract and relation to existing tasks

- **Source-seed coherence remains the observation law.** The frozen I1–I5
  instruments, held-out splits/controls, nine-check free-roam gate and existing
  canonical ledgers remain mandatory. Passing them is necessary, not sufficient
  for HV2. `out/1395` is the frozen baseline and negative control for novel
  views/continuation/identity; the new engine must beat it outside the observed
  face while preserving its observed truth.
- **HV conformance is executable, not grep-only.** `holomovement_conformance_gate`
  runs HM1–HM4 identities and seeded mutants (mixture-instead-of-interference,
  amplitude-dependent Q, forced local grid on curved C, per-object update,
  dropped dual transform, rigid spin, silent truncation, second authority).
- **Truth closure.** Add HV conformance, generator and renderer artifacts to
  `truth_closure_gate.py`/`docs/gates.json`; volatile paths/timings stay out of
  the movement digest. G3 only passes with observed counterfactual outcomes.
  G8 enforcement expands from branch greps to these executable book-law gates;
  G9 archives the evidence.
- **Work order.** HM0→HM8 is the priority; X6.2–X6.6/X6.7e/i become supervised
  deliverables inside HM5–HM8 (observed span in HM6, visual identity in HM6,
  throughput in HM8), not a parallel polish queue. C0–C4 stay green as
  measurement law; no phase is checked until its gate and controls are green.
- **Measured progress (2026-12-20).** The pure core crate now carries
  p-set/contact algebra, projective active information, propagator/adjoint,
  full Cl(3,0,1) density element/observables/current and Cayley generator,
  whole-chart certified truncation, coupled
  super-implicate modes, Fock truncation, canonical `HolomovementSeed`, and
  the HM6 inverse `TemporalEnfolder`. Canonical worlds map to 11-channel core
  seeds (`Q2 cc02f2582912`, `Wolf 3d401b03da6a`, `Doom 2ac265e7decc`,
  `Raptor 4b8f1fdbb6ac`) with content-addressed `HSEED4` envelopes. The
  held-out p-set/contact inverse panel passes all four domains with aggregate
  improvement `0.03108` and beats global-closure, persistence and
  frame-shuffle controls; the recursive similar-differences order axis also
  beats baseline/shuffle in every domain (`holomovement_inverse` in the truth
  ledger, digest `88a6764bc48c`). The HM5 core display projection unfolds the observed
  seed's p-set weighted light mean, contrast and material saturation into the
  inferred continuation display pass with a stable first-frame domain
  reference; fresh canonical free-roam reports pass all nine checks and improve
  rendered held-out continuation p-set similarity in all four domains: Q2
  `.7837 -> .7843`, Wolf `.8943 -> .8976`, Doom II `.9219 -> .9233`, Raptor
  `.7782 -> .7954` (average `.8445 -> .8502`; truth movement
  `c91bc58b6276`). The per-pixel projection transform now runs in the renderer's
  three-pass WGSL compute pipeline (`holomovement_projection.{rs,wgsl}`); fresh
  canonical free-roam gates pass nine checks with portal frames byte-identical
  to the CPU path (max pixel diff `0`). Observed playback and source-seed
  observed-span coherence ledgers remain unchanged/green; the local
  observed-level colour-cluster and palette quantizers now live in core
  `rheo-holomovement::observe` and the page frame is now an explicit
  data-anchored `FieldFrame` rather than an identity default; inferred closure
  now projects the observed biome through core pre-space/observer channels
  (`unfold_contact_closure`, `pre_space_from_biome`), dropping the legacy
  closure wrapper; provenance and cell/plane contact algebra now live in core
  `rheo-holomovement` with p-set/chart projections (audit legacy witnesses
  `13 -> 6`; `SeedAtom`/`SeedPlane`/`SeedHeat` live in core `atom.rs` and
  `SeedBiome` is a specialization of generic core `biome.rs` (audit `13 -> 4`,
  digest `b18db0c62c67`). The legacy renderer is demoted to
  `ClassicalLimitProjection` (`classical_limit_shade`/`fs_classical_limit_primary`);
  audit witnesses reach **0** (`verdict=pass`, digest `7e6bf81ce6bb`). A core
  `CoreRenderProjection` gate records per-world visibility/radiance/material
  plus the direct classical-limit residual (`holomovement_renderer`, pass,
  aggregate residual `0.000001`, digest `b3058c2601b4`); core-seed bundles
  derive their renderer lighting calibration from that projection, improving
  packed-seed Q2 continuation p-set `.7843 -> .7855`; `RenderCalibration::from_core_projection`
  and `LightingClosure::from_core_projection` replace the seed-lighting closure
  entirely on core-seed bundles; the core GPU surface-transport pass now
  computes visibility/radiance/material diffusion on the atlas and supplies the
  core-seed display target (packed Q2 p-set `.7850`). Core lighting closure
  and renderer calibration now apply to all canonical play bundles: fresh
  free-roam gates pass 9/9 with continuation p-set Q2 `.7849`, Wolf `.8981`,
  Doom II `.9246`, Raptor `.8076` (truth movement `8b7e249c21f4`).
  Full deletion of the classical-limit oracle, full GPU
  visibility/radiance/material replacement and the remaining
  observed-world/closure production assembly remain open. The display target
  now comes from the core observer projection (`rheo-holomovement/src/projection.rs`)
  over the shared 15-channel p-set complex rather than a bridge-local sum, and
  `dzog-gen observe` packs canonical `HSEED4` binary seeds and `dzog-play`
  decodes both `HSEED4` and legacy JSON; `holomovement_atlas.rs`
  packs/uploads the core seed region/p-set/contact lanes as GPU storage
  buffers for core-seed bundles, and core-seed play uses
  the propagated observer projection (one contact Cayley step) for its display
  target.
  The observer projection carries per-region visibility/radiance/material/
  contact-support records, and `ObservationOperator` now accepts validated
  pose/mask/depth/appearance/channel covariance without changing legacy seed
  bytes. HM7 core `beable.rs` now carries conditional excitation currents, one
  shared clock/Cayley step, contact interventions, capture/fission
  conservation and shared-present counterfactual branches; `levels.rs` starts
  non-blocking HM9 arbitrary-depth two-way subtle-level chains over one clock.
  Observed-world beable/intervention bridge helpers
  (`intervention_beable_from_observed_world`, `intervene_beable_light`) now
  exist and are tested; `dzog-play` gates beable intervention wiring on a
  bundle's core `holomovement` seed section while legacy bundles stay
  byte-identical, and a packed-seed Q2 bundle passes all nine free-roam checks.
  Held-out rendered free-roam was extended to two additional genres:
  source-seed manifests were frozen for SMB3 (`3ba9bd28cf45`) and Pac-Man
  (`55a6835aa46c`), and `free_roam_gate.py` now calibrates temporal black/jump
  bounds to the source seed's own black fraction and adjacent-frame motion.
  Pac-Man passes 9/9 (continuation p-set `.7646`, actions `1.3302`, black
  `.4705` vs source-calibrated limit `.7082`) and is archived as
  `free_roam_pacman` (truth movement `628ce1215bd5`, 14 checks, only G3
  false). SMB3 passes continuation coherence `.6671` and source-calibrated
  temporal stability, but remains blocked by `one_support` (route fallback,
  `3/1866` walkable support cells) and `portal_traversal` (visited region
  `[1]`). Captured support bridging connected disconnected floor components
  through the shortest unblocked missing-support gap (strict spawn pruning
  remains for supports without an observed capture): SMB3 passes 9/9
  (walk `support`, path `5.0 m`, visited regions `[0, 3, 0]`, continuation
  pset `.6859`, actions `36.9052`, `132` walkable support cells), Pac-Man
  remains 9/9 `.7646`, and canonical domains remain 9/9 with identical
  pset/action metrics; truth closure archives six free-roam reports (movement
  `fa0e77a9a724`, 14 checks, only G3 false).
  SMB3 and Pac-Man canonical source worlds were rebuilt through the core
  pipeline (`smb3_90` world `217d4a395712`, HSEED4 `6611c0183fb8`;
  `pacman_30` world `eaa79ed1105b`, HSEED4 `ff495db71109`), expanding the
  held-out inverse panel to six canonical worlds (`pass`, aggregate
  improvement `.03108 -> .05826`, digest `bfccd142ac30`) and the renderer
  projection gate to six worlds, now including core pre-space aerial-haze
  closure channels (`CoreRenderProjection::aerial_haze_closure`; `pass`,
  residual `0.000007`, digest `7694136499b8`). The renderer's aerial in-scatter
  transport now derives from the core pre-space p-set openness/aperture/scale
  channels (`AerialHazeClosure::from_core_projection`), with all four canonical
  free-roam reports byte-identical. The material/surface-form closure now also
  derives from core p-set channels 11..14 (observed global material
  luma/chroma and feature emission mean/peak; `CoreRenderProjection::material_closure`,
  `CoreMaterialClosure`), with exact closure parity across all six canonical
  worlds and byte-identical canonical free-roam reports; six-world renderer
  gate digest `e5c353612ae1` (residual `0.000005`) and inverse gate digest
  `b1c0e79131f9` (aggregate `0.04273`). Truth closure archives the passing
  audit (14 checks, movement `5afde3caec40`; only G3 observed counterfactuals
  false).
  The gated core pre-space GI radiance transport now projects chart region
  AABBs and per-region p-sets into `HolonParams`; `classical_limit_shade` reads
  `core_pre_space_at(p)` instead of the GI volume lookup for core-seed bundles,
  normalized by the core `gi_display_gain`. The core region path is now
  uploaded for all observed-world bundles and contrast-blended (p-set regional
  light contrast gate: 0 at `0.22`, full at `0.30`): canonical free-roam gates
  all pass 9/9 with continuation p-set Q2 `.7849 -> .8276`, Wolf `.8981 -> .9000`,
  Doom II `.9246 -> .9246`, Raptor `.8076 -> .8646` (average `.8538 -> .8792`);
  packed HSEED4 Q2 passes 9/9 at `.8272`. The core path now also owns contact
  visibility: `core_pre_space_at` carries region visibility and contact support
  and `architecture_contact_ao` derives the contact occlusion from the core
  p-set contact ratio (`contact_support / visibility`) instead of the 8-ray
  architecture BVH stratum when core region p-sets are active; canonical gates
  pass 9/9 at Q2 `.8242`, Wolf `.9063`, Doom II `.9211`, Raptor `.8651`
  (average `.8792`) and packed HSEED4 Q2 `.8235`, truth movement
  `b409c64189fe` (14 checks, only G3 false). Structural shadow transport now
  follows the same gate: under core region p-sets `opaque_occlusion_dir` relies
  on the shared field/holon visibility stratum instead of the per-light
  classical `trace_observed_shadow` BVH ray; canonical gates remain 9/9 with
  continuation p-set unchanged at 4 decimals and packed HSEED4 Q2 `.8235`,
  truth movement `067dce0eea73` (14 checks, only G3 false). The display
  projection now runs over the rendered texture before readback: its GPU
  shader computes central luma stats, the bounded luma/contrast law, the
  first-frame saturation reference and a single steady-state transform pass;
  the unprojected central luma is copied alongside the frame readback for the
  exposure closure, and the observer-attached face composes after projection so
  measured HUD/viewmodel pixels remain source truth. Canonical gates pass 9/9
  at Q2 `.8242`, Wolf `.9063`, Doom II `.9207`, Raptor `.8651` (average `.8791`)
  and packed HSEED4 Q2 `.8236`, truth movement `f2e0eed1fb3f` (14 checks, only
  G3 false). Surface micro-relief now derives its height gradient from
  screen-space derivatives of the height field and pattern coordinate instead
  of two extra finite-difference `micro_terms` passes, reusing the base terms
  for h0; GPU render p50 fell `11.6 -> 9.0 ms` and canonical gates pass 9/9
  with unchanged continuation p-set at 4 decimals (Q2 `.8242`, Wolf `.9063`,
  Doom II `.9207`, Raptor `.8651`, average `.8791`), packed HSEED4 Q2 `.8236`,
  truth movement `6759f0814378` (14 checks, only G3 false). Faded sub-pixel
  micro-term evaluations are guarded out in `micro_terms`; canonical gates
  remain 9/9 at Q2 `.8242`, Wolf `.9063`, Doom II `.9207`, Raptor `.8651`
  (average `.8791`) and packed HSEED4 Q2 `.8236`, truth movement
  `90ac1018b147` (14 checks, only G3 false). Clean embedded 120-frame inferred
  1080p Q2 timing is median `11.60 ms`, p95 `14.43 ms`. A 4 s Q2 walk clip
  `out/1397_q2_holomovement_4s.mp4` (1280x720 SSAA2, 24 fps, AV1/AAC, 96
  frames; walk `support` path 10.25 m, 2 visited regions) was rendered and
  advisory-reviewed for visual milestone evidence. Smooth core-region Gaussian
  interpolation was probed for the low-contrast GI fallback and rejected:
  canonical psets regressed (Q2 `.7874`, Wolf `.8979`, Doom `.9120`, Raptor
  `.8443`) and free-action response was lost. Tightening the contrast ramp to
  `.22..0.26` improved Q2 `.8253`, Raptor `.8700`, and packed HSEED4 Q2
  `.8246`, but regressed Wolf `.9063 -> .9052` and actions
  `44.3488 -> 44.1650`; the baseline `.22..0.30` law is retained. Four-second
  held-out genre clips followed: `out/1398_pacman30_holomovement_4s.mp4`
  (640x360 SSAA2, 24 fps, `support` walk 12.5 m, 2 regions; render mean 14.9
  vs source 12.3) and `out/1399_smb3_holomovement_4s.mp4` (same spec, 5.0 m,
  2 regions; render mean 167.1 vs source 146.6). **Reassessment
  (2026-12-20):** these clips are not coherent visual milestones. The
  nine-check free-roam gate measured capability and global p-set histograms,
  not the spatial/identity collapse visible after the observed start. New
  `scripts/coherence_levels_gate.py` adds separate measured levels: L0
  observed-start I1 against the best certified source view, L1 held-out
  observed-span ledger, L2 post-start continuation identity vs the observed
  span pool (palette/field, motif/edge, organic, landmark/chroma floors plus
  generic/rect controls and span p-set), and L3 continuation structure
  (best-source I1/SSIM/edge plus visual retention). The archived clips pass
  L0 (`.885/.834/.928`) but fail L2 (visual `.632/.495/.506`; SMB3 palette
  `.352`, Pac-Man organic `.366`) and L3 (best I1 `.291/.276/.208`, retention
  `.690/.554/.523`). All six canonical 96-frame walk runs also fail L2/L3
  despite 9/9 free-roam capability checks (Q2 `.629/.291`, Wolf `.651/.282`,
  Doom II `.607/.367`, Raptor `.606/.311`, Pac-Man `.582/.270`, SMB3
  `.515/.218`; visual/best-I1). Root causes measured: observed carrier
  handoff hides at frames 42/1/6/1/1/19, after which classical closure-kit
  geometry writes pixels; the HM5 core display path is scalar luma/contrast/
  saturation and cannot preserve spatial layout or motif; planar-sheet
  captures still walk a 3D floor support into inferred walls; fresh observed
  span ledgers now exist for both held-out genres (Pac-Man
  `fbebe07bb491` passes I1–I5 with heldout MAE `.006`; SMB3 `1fb6c5f7160c`
  passes I1 only, heldout I2 MAE `.081`, luma corr `.604`, SSIM `.616`), and
  both manifests still point `source_frames_dir` at the whole-video scan.
  Advisory still-image review is rejected as a promotion basis; continuation
  multi-level coherence blocks new clip/showreel claims until the HM5/HM6
  core carrier replaces the closure-kit inferred world.
  **Core planar-chart carrier (2026-12-20):** an observed 2D chart is
  measured, not assumed: `observed_carrier` accepts robust depth spread
  `(p95-p05)/p50 <= .12` (measured pixel-art depth bias SMB3 `.092`,
  Pac-Man `.029`, Wolf `.066`, Raptor `.048`; genuine 3D Q2 `12.57`, Doom II
  `1.37`). `PlanarChart` learns fit-view 2D content flow (coarse luma SAD,
  subpixel parabola, recent-6 linear extrapolation), accumulates observed
  chart offsets, projects bounded chart windows (spatial scroll) or
  bounce-cycles observed temporal views (static charts), extrapolates fit-only
  flow for aligned novel observed-playback poses (exact fits still blit),
  preserves HUD overlay and refuses closure-kit substitution outside the
  chart. SMB3 held-out I2 now passes (holdout mean MAE `19.6 -> 6.54`, SSIM
  `.713 -> .893`, IoU `.470 -> .745`; ledger `f6af1d87de19` I1–I5 pass;
  Pac-Man `fbebe07bb491` I1–I5 pass). All six free-roam gates pass 9/9;
  multi-level L0–L3 passes Wolf (`.971/.727` visual/best-I1), Raptor
  (`.940/.730`), Pac-Man (`.966/.884`), SMB3 (`.927/.762`), with Q2
  (`.629/.291`) and Doom II (`.607/.367`) still failing 3D continuation.
  Four 4 s clips `out/1400`–`1403` initially passed L0–L3, but direct review
  found them static/slightly panned observed-chart playback, not generative
  free-roam. The gate now requires manifest `observed_share.inferred_frame_share
  >= 0.5` (`novel_continuation`) and rejects missing manifests: the four
  planar reports have inferred share `0.0` and fail; Q2/Doom pass novelty
  but fail L2/L3; all six multi-level reports fail. The clips are demoted to
  observed-chart probes. **Local pre-space closure foundation:** new core
  module `crates/rheo-holomovement/src/closure.rs` implements order-conditioned
  contact-line and 2D/3D local chart closure — scale-invariant recursive finite
  differences choose the lowest uniform order or a repeated harmonic motif
  (`AxisClosure`), Newton backward-difference/Fourier synthesis evaluates
  integer and continuous chart offsets, leave-one-out residual bounds
  uncertainty, and `ObservedChartPatch`/`ChartFieldClosure`/`extend_observed_chart`
  generate appearance p-sets (palette/spectrum/motif channels), region
  measure, contact weights and boundary links into `Inferred` chart slices
  while observed provenance is untouched. Non-local contacts, missing chart
  samples, non-observed fit data, non-uniform order, excess uncertainty,
  degenerate contacts and non-positive measure refuse rather than invoking a
  closure kit. **Observed-span fit/holdout extraction:** `extract_observed_chart_fit`
  removes holdout slices before closure, `evaluate_observed_chart_holdout`
  scores inferred slices against held-out p-set/measure/contact truth plus
  persistence and shuffled-order/transverse controls (holdout mutations leave
  the fit and predictions identical), and `ObservedSpanChart` attaches the
  fit-only chart plus inferred slices as an optional `HolomovementSeed` field
  (absent seeds keep canonical bytes via `skip_serializing_if`); bridge
  `core_seed_with_observed_chart` validates and packs it. **Measured hardening
  (2026-12-20):** real observed-span probes showed the initial periodic rule
  could fit a motif with fewer than two complete repeats and could mistake a
  large constant offset for repeatability, and order forecasts were not
  gated on beating persistence. `AxisClosure` now requires `2 * period <= n`,
  centers residual/amplitude for scale/translation invariance, and validates
  every order/periodic forecast against a rolling one-step persistence control
  with `ClosureConfig.persistence_margin` (`PersistenceControlWins` refusal);
  `SeriesClosure` uses centered amplitude uncertainty on the same control.
  `scripts/chart_closure_span_probe.py` runs the compiled core
  `examples/closure_probe.rs` on the six canonical observed spans: positive
  linear/periodic controls close and beat persistence, shuffled periodicity
  refuses, while raw spatial-row fields close only `30/540` SMB3 and
  `105/540` Wolf32 rows (zero elsewhere, zero periodic wins) and temporal
  15-channel view features close `0-1/19` per world; no closed real group
  improves on persistence. Artifact
  `/mnt/storage/opencode/chart_closure_probe/span_probe.json` digest
  `d521caa21ae9`. Raw screen/time p-sets are therefore measured as **not** a
  lawful local-order chart; extraction must target observed contact/order
  modes (motifs/contact chart), not raw rows. **Motif-mode extraction
  (2026-12-20):** `deterministic_kmeans` + `extract_motif_charts` quantize
  observed local cell features into a deterministic observed motif dictionary,
  encode cells as one-hot motif-mode p-sets on a local contact chart, and extend
  only contiguous transverse bands whose motif sequences pass the same order/
  periodic/persistence closure gate. `MotifChartExtraction` validates dictionary,
  cell modes, band ranges and inferred provenance; `HolomovementSeed.motif_charts`
  and bridge `core_seed_with_motif_charts` carry validated charts (empty charts
  keep legacy seed bytes). `dzog-gen` builds seed motif charts from fit-view
  frames only via `observed_level::tile_feature_grid` (best lawful extraction
  at 8/16 px tiles and 4/8 motifs). Probe
  `scripts/motif_chart_probe.py` (compiled core `examples/motif_probe.rs`)
  passes periodic/constant synthetic controls and shuffled-row rejection:
  real fit-view tile charts yield nonzero lawful bands for Pac-Man
  (`14/22` lines at tile8/k4, 3 bands, 112 generated cells), Raptor (`4/22`,
  2 bands, 32 cells), and SMB3 (`4/22`, 1 band, 32 cells); Q2/Wolf/Doom yield
  zero motif bands (correct refusal of non-local/unordered perspective grids).
  Artifact `/mnt/storage/opencode/chart_closure_probe/motif_chart_probe.json`
  digest `d19f7a6da6c5`. **Renderer consumption (2026-12-20):** `PlanarChart`
  now consumes `HolomovementSeed.motif_charts` through `MotifPlanarChart`:
  coarse motif bands from the closure law drive generated chart columns;
  optional fine appearance-order prototypes (8x8 color p-sets attached by
  `attach_motif_appearance_order` from `observed_level::tile_appearance_grid`,
  128 modes in `dzog-gen`) are palette-quantized and selected for generated
  cells by minimal 3x3 coarse-contact context (deterministic phase tie break).
  Pixels are synthesized from measured motif order modes, never observed source
  pages; the first free-roam frame remains the exact observed start and later
  frames count as inferred. Measured on the Pac-Man test bundle
  `chart_closure_probe/pacman_motif_test2.lvl` (view7 tile8 k4, 14/22 closed
  lines, 4 bands, 128 fine modes): manifest `observed_frames=1`,
  `inferred_frames=95` (`0.9896` inferred share); multi-level report
  `ac6ca68e3b57` passes L0 `.88067`, L1, and novelty; L2 visual `.7003` just
  below `.72` with palette `.7457`, motif `.5002`, organic `.7948`, landmark
  `.8683` all passing; L3 fails (`best_i1 .2338`, `ssim .2055`, `edge .1696`,
  retention `.7335` passes). Canonical Pac-Man free-roam checks remain
  identical 9/9. Motif field synthesis is now wired, but generated spatial
  structure remains below the coherence threshold; no visual claim.
  **Phase E holdout experiments (2026-12-20):** `evaluate_motif_chart_holdout`
  on 196 real fit-view grids shows exact periodic/constant motif-band closure
  never beats persistence or reversed-transverse controls on held-out columns
  (0/12 aggregate configs; artifact digest `6548d3307c11`), so those bands are
  rejected as a standalone generator. A deterministic per-row overlapping
  context continuation prototype (`overlap.rs`, inner-fit stencil selection +
  backoff) improves persistence on 8/12 aggregates (up to 16/16 Pac-Man
  tile8/k8 grids; artifact digest `21caa43b0be0`) but remains far below L3
  structure. A hierarchy-coupled E2b prototype (coarse overlap continuation +
  fine `(coarse target, fine left)` transitions; artifact digest
  `23ee4a49b2b9`) improves persistence on Pac-Man tile16/c4 (`16/16`) and
  Raptor tile16/c4 (`15/16`) but loses to the reversed-fine-row control on
  Raptor/Pac-Man tile8 and remains mixed, so it is not promoted. **Phase E3
  (tangent chart extraction):** `fit_tangent_chart` on depth-continuity-gated
  5×5 world-point windows reduces held-out inner-3×3 plane error well below
  nearest-point persistence and best-axis plane controls on Q2/Wolf/Doom (and
  2D Raptor) across planarity bounds 0.02–0.10 (coverage Q2 `.16–.48`, Doom
  `.16–.56`, Wolf `.64–.91`; artifact digest `d7e3f804588a`), while cross-view
  nearest-chart transfer is worse than persistence/best-axis in all three 3D
  worlds (Raptor beats persistence only), so local closure is supported but
  view-to-view chart association remains unpromoted. **Phase E2c** adds
  inner-selected fine contexts plus a within-row shuffled-association control
  preserving row marginals; controls pass but candidate gains are mostly
  captured by row-prior-only and disrupted by shuffled-association/reversed-row
  controls on tile8 (artifact digest `251539018a94`), so hierarchical
  fine-context continuation is rejected for renderer promotion. **Phase E4
  (production rebuild):** clean `pacman_30` and `q2_clean3` rebuilds through
  current `dzog-gen` fit-view extraction produce deterministic HSEED4 seeds
  (`d9ef39f2ed27` with 1 motif chart/14 closed lines/4 bands for Pac-Man;
  `d8a199b02fbe` with 0 motif charts for 3D Q2) with byte-identical decode/
  re-encode roundtrip and observed worlds `eaa79ed1105b`/`ed8a82472e5f`.
  Rendering packed motif charts by default regressed Pac-Man free-roam
  `temporal_stability` (handoff adjacent MAE `11.454` > `5.0`); motif chart
  attachment is therefore opt-in via `RHEO_MOTIF_CHARTS=1` (default off),
  restoring 9/9 free-roam parity on both rebuilt bundles (report sha256
  `346fb82ff8bc`). Motif renderer remains unpromoted by default. **Phase E2d
  (continuous local-pattern synthesis):** causal kNN continuation on the 48-d
  4x4 RGB appearance vector with inner-selected context/neighbors beats
  row-mean, linear, shuffled and reversed controls and improves persistence on
  Pac-Man tile8/16, Raptor tile8 and SMB3 tile8 but loses persistence on Raptor
  tile16 and SMB3 tile16 (artifact digest `508e6ce72ec7`); not renderer-wired
  pending L2/L3. **Phase E3b (support-plane transfer):** deterministic RANSAC
  support-plane regions from fit points with contact-conditioned association
  by the nearest fit support point beat persistence, best-axis and
  shuffled-region-normal controls in all 8 real configs (Q2/Wolf/Doom/Raptor,
  tolerance 0.5×/1.0× median fit spacing; artifact digest `fed453e5362c`),
  with support coverage `.535–.993`; artifact digest `fed453e5362c`. **Phase
  E3c** packs fit-only support-plane charts (`SupportPlaneChart`, rank 3,
  validated; legacy seed bytes unchanged) through the `rheo-dzog` bridge into
  HSEED4 from `dzog-gen observe`: sandbox rebuilds pack 32 planes (Pac-Man
  assigned `.951`, Q2 `.635`), roundtrip byte-identically and preserve 9/9
  free-roam parity with motif rendering opt-in default-off (report digest
  `0ad34e17d234`). **Phase E2e** diagnostic render of the E2d local-pattern arm
  passes L2 (`.7483` visual) but fails L3 (`.3014` best_i1/SSIM, `.1881` edge)
  and does not beat persistence/row-mean/shuffled controls; rejected as a
  renderer carrier (digest `534aa4f37dfa`). **Synthetic unified-world
  sandbox** passes toy checks: one 7-region contact/order field projected as
  planar-2D and perspective-3D seeds, held-out transition prediction for both
  (~`1e-17` error), shared-present beable contact-edit branch divergence after
  12 clock ticks with conserved mass/deterministic repeat, and a periodic
  clock-driven level channel (digest `91e2df1c3d0f`). **Phase E3d** consumes the
  E3c chart via `evaluate_support_plane_raycast`; infinite-plane raycasting
  fails held-out geometry (Q2 depth MAE `30.85` vs persistence `15.78`, edge
  IoU `.294` vs `.738`; artifact digest `1fd66f5cc054`), so bounded support
  regions/TSDF are required before renderer consumption. **Synthetic paired
  raster sandbox** passes controlled checks: shared contact/order/beable law
  projected to 2D orthographic and 3D perspective rasters with periodic level
  asset and roaming excitation predicts 16 held-out frames at MAE `0.0`/edge
  IoU `1.0` vs persistence `.119`/`.211` and shuffled `.054`/`.417` (2D) and
  `.033`/`.734`, `.016`/`.827` (3D); contact-edit branch diverges raster MAE
  `.00284` with present unchanged (digest `9ec00ad77d77`). **Synthetic partial
  observation:** with 1/3 deterministic occlusion and low noise, constrained
  latent inference + fitted contact rate `.2146` (true `.22`) and phase
  frequency `1.048` (true `1.047`) predicts 12 held-out frames at MAE
  `.00044`/`.000145` and edge IoU `.995`/`.999` vs persistence
  `.0134`/`.0048` and `.667`/`.848`, and contact-edit branch error `.00034`
  vs baseline `.00934` (digest `02035fc60613`). **E3e** support-radius bounds
  still fail Q2 geometry (`30.93` vs `15.78` persistence; digest
  `8b2c2df07d95`), and the planar global cosine-mode field is rejected
  (`1f54658e9223`). **Phase E3f** introduces oriented contact-splat support
  fields: nearest bounded tangent-splat raycast recovers Q2 held-out depth
  `1.178` vs persistence `13.148`/shuffled-normal `15.786` (coverage `.483`,
  normal `.953` vs `.230`) and Doom `0.138` vs `.463`/`.185` (coverage `.852`,
  normal `.996`, edge `.872` vs `.794`, all 4/4 views improved); Wolf/Pac-Man
  flat support still favor persistence (artifact digest `93a5148ca9e3`).
  **Phase E3g** dense/full-resolution-normal splats fail Q2 (`14.08` vs
  persistence `12.40`) and saturate shuffled controls on Doom/Pac-Man (digest
  `a0d3e53673c6`), so E3f remains the sandbox geometry baseline. **Synthetic
  multi-entity/occlusion sandbox** passes with one 9-region field carrying a
  localized two-region oscillating asset and roaming ring under 3D
  depth-ordered occlusion: held-out model MAE `0.0` vs persistence
  `.0232/.0123` and shuffled contact `.0089/.0022`; shared-present edit changes
  roaming probability `.0413` and raster MAE `.00327/.00073` while asset
  difference is `0.0` (digest `06bb5ae551f9`). **Partial-observation
  multi-entity/occlusion** fits asset rate `1.0` and roam rate `.21934` (true
  `.22`) from occluded noisy 2D/3D prefix frames; held-out model MAE
  `.0000478/.0000160` vs persistence `.0112/.0089` and shuffled
  `.000209/.000049`, edge IoU `.999/.997` vs `.618/.638`, edit branch error
  `.000045` vs baseline `.000774` (digest `74bf07aead10`). **Phase E3h** packs
  fit-only `SupportSplatChart` into HSEED4 (Pac-Man 7,680 points, Q2 8,160
  points) with free-roam 9/9 parity and visibility/occlusion unit controls
  (report digest `8f0b780ff83b`). **Phase E3i** consumes packed charts via
  `SupportSplatField`: Q2 held-out depth MAE `1.178` vs persistence `13.148`,
  normal `.953` vs `.230`, coverage `.483`; diagnostic depth video
  `out/1406_support_splat_q2_pacman_geometry_4s.mp4`; unified synthetic
  dashboard `scripts/sandbox_suite.py` passes all five controlled sandboxes +
  core tests (digest `fa96260042d4`), plus **E3j** synthetic projection
  sandbox (`project_depth`, occlusion ordering `1.5/3.0`, horizon refusal
  `4/4`, candidate RMSE `0.0` vs persistence `1.148`, digest
  `e7fc96752a35`) and **E3k** 24-frame free-roam sweep (candidate RMSE `0.0`,
  persistence `.319`, horizon `108/108`, edge IoU `1.0` vs `.184`, digest
  `f84f518d619c`). **Phase E3l** adds a structured-support gate: normal-spread
  threshold `.15` refuses flat Pac-Man chart (`.0105`) and accepts Q2 (`.8206`),
  with bridge `support_splat_field_from_seed`; synthetic room accepted/flat
  plane refused, suite digest `8e66bcf17b09`). **Phase E3m** wires the gated
  field into an opt-in player path (`RHEO_SUPPORT_SPLAT=1`): Q2 accepted
  (coverage `.064` at observed-start camera, 576 rays), Pac-Man flat refused,
  both keep 9/9 free-roam parity with default-off manifests unchanged (report
  digest `d18ebd71a2d3`). **Phase E3n** yaw-sweep projection passes (`[-0.6,0,
  0.6]`: 36/36 horizons refused, 63 hits, RMSE `0`, digest `b4b6c9761c2e`) and
  diagnoses the player's low Q2 coverage as an evidence-coordinate vs
  unfolded-scene-frame mismatch requiring chart-frame alignment before visual
  consumption; suite digest `6c53b263d935`. **Phase E3o** applies the bundle
  observed frame similarity to packed support charts
  (`SupportSplatChart::transformed`): Q2 observed-start player coverage rises
  `.064 -> .486`, flat Pac-Man stays refused, opt-in free-roam remains 9/9
  (report digest `cdf50fee0fe7`). **Phase E3p** switches support radius to
  local 4th-nearest-neighbor spacing: Q2 observed-start coverage `.766` (was
  `.486`), multi-angle yaw `±.5` coverage `.349/.392`, pitch `±.25`
  `.339/.627`; scene-gauge holdout coverage `.714`, MAE `1.01` vs persistence
  `3.842`, normal `.906`, edge `.675`; flat Pac-Man refused; opt-in free-roam
  parity 9/9 (report digest `9d93050c7436`). **Phase E3q** adds
  `SupportSplatField::raycast_hit` and a yaw-sweep normal/depth-shaded visual
  projection sandbox (48 frames, coverage mean `.402`, min `.358`, digest
  `3b45878cddcb`; `out/1407_support_splat_geometry_sweep_2s.mp4`);
  `coherence_monitor.py` enforces 13 frozen suite/geometry/coverage/parity
  thresholds and passes (digest `b27f0422c95f`). **Phase E3r (correction)**
  fixes the evidence y-up unprojection (`(cy-sy)/fy`), observer-mask and
  40 m unbounded-depth gates in support extraction, the probe's scene-gauge
  transform, and the splat vertical projection (`v = (0.5 - 0.5*y/tan_half)`).
  Q2 support chart is 7,140 points (radius `.04312`, spread `.7547`, bbox
  `[-0.59,-0.03,-3.45]..[6.49,3.79,3.99]`). Honest Q2 holdout: coverage
  `.6363`, RMSE `.5173` vs persistence `.5380`, normal `.9085` vs `.3722`,
  edge `.6598` vs persistence `.7658`; Pac-Man `.0956` vs `.0841`. The E3p/E3q
  holdout numbers were self-consistent with the mirrored convention and are
  superseded. Opt-in parity stays 9/9; monitor fails 3 frozen coverage checks
  (`ea57292d1bb9`), so support-splat is not promoted. **Phase E3s** adds
  three-hit depth-consensus support raycast (median of nearest cluster within
  one splat radius) shared by field and evaluation, plus non-aligned 33×19
  holdout/player ray grids (32×18 aligned with extraction inflated
  coverage/persistence). Synthetic consensus-bias and occlusion controls pass
  (core 111/111). Q2 honest holdout: coverage `.2751`, RMSE `.1955` vs
  persistence `.5976`, normal `.9384`, edge `.6866`; flat Pac-Man rows refuse
  `EmptyHoldout`. Player non-aligned coverage is `.0654` center; chart is
  15–16 near-duplicate views with per-view spacing `.276`/`.177` scene, so
  deduplication and single-view radius estimation are next (`1b14d51502cf`,
  coverage checks only fail). **Phase E3t** deduplicates near-duplicate fit
  views at 0.25 single-view spacing (normal dot >=0.5) and sets splat radius
  from unique post-dedup 4th-nearest spacing: Q2 chart 7,140→2,436 points,
  radius `.16794`, spread `.7918`; Pac-Man 6,736→842, radius `.17548`. Q2
  non-aligned holdout coverage `.8186`, RMSE `.5474` vs persistence `.6163`,
  normal `.8495`, edge `.6345`; player coverage `.8262` center. Pac-Man
  holdout coverage `.7352`, RMSE `.0551` vs `.0841`, normal `.9913`, edge
  `1.0`. Coverage checks now pass; monitor fails only Q2 MAE-ratio and normal
  (`de2818e47768`); bridge 4/4. Unique-spacing splats overshoot Q2 depth edges,
  so edge-aware visibility gating is next. **Phase E4a** adds structural
  extension beyond the observed seed: `SupportSplatField::infer_lattice`
  measures shortest independent translations from repeated surface
  orientations (normal-bin validation, median refinement) and
  `raycast_lattice_hit` streams coherent cells around remote player
  coordinates, labelling non-identity cells inferred. Consensus clusters now
  split across surface-normal discontinuities to stop corner blending.
  `support_splat_infinite_sandbox` observes a 2×2 patch of a periodic 3D hall,
  infers both `4 m` lattice vectors, and streams players three remote cells
  away: coverage `1.0`, RMSE `0.0`, 25 observed / 215 inferred hits, 0 far
  observed hits; controls fail (no extension `2/240`, wrong lattice `140/240`,
  shuffled normals `240/240`). Report `1f96870738e6`; monitor `4203d1267fb7`
  fails only Q2 MAE ratio. This is a controlled structural-extension law, not
  yet integrated with real biome themes/player streaming (next E4b).
  **Phase E4b** tightens lattice inference after a real-seed audit found a
  spurious Q2 lattice (min support `.5`, reject vectors below matching
  tolerance; real Q2/Pac now return `None`). The opt-in player diagnostic
  reports `lattice`/`lattice_cell_radius` and streams through inferred cells
  when present; parity stays 9/9. `raycast_support_biome_hit` adds
  heterogeneous theme cells over a shared lattice, validated by
  `support_splat_biome_sandbox`: three contact-linked room themes (heights
  `2/3/4`) streamed around six player cells, coverage `1.0`, RMSE `0.0`, 60
  observed / 300 inferred hits, all 3 themes seen, wrong-theme control fails
  `300/360`. Suite 8/8 digest `46c81ff3bbb5`; report `1b19bac165aa`; monitor
  `c1ed265a48ea` fails only Q2 MAE ratio. Real seeds lack translational
  lattice, so next E4c wires `biome_theme_sequence` and per-theme support tiles
  around the player. **Phase E4c** samples support splats from real unfolded
  generated biome forms (`support_splat_chart_from_forms`) and streams four
  periodic Q2 `StreamWindow` advances along the observed player start path:
  biome continuation has 10 distinct contact-followed regions (0 breaks);
  observed forms `14/0/0/0`, inferred forms `93/93/102/93`; support field
  matches generating forms on all truth hits (RMSE ≤ `1.5e-7`, max ≤ `3.2e-7`),
  zero misses/deep false hits, 4 boundary-overhang hits within splat radius,
  seam overlap 1507–1523 cells with 0 mismatch. Without periodic tiling far
  windows collapsed (`154/92/16/0` forms at 4 m steps), a real continuation
  limitation. Report `7361b8fb8d08`; monitor `c4d2b2ac908b` fails only Q2 MAE
  ratio; bridge 5/5. **Phase E4d** adds `SupportSplatClip` tangent-patch clip
  rectangles; generated form samples stay owned by their source form (no
  cross-form dedup), so clipping removes overhang without losing adjacent-patch
  support. Q2 stream: points 2910/2680/2863/2644, RMSE ≤ `2.5e-8`, max ≤
  `6.9e-8`, zero misses/false hits/overhang hits (E4c had 4)/seam mismatches;
  probe requires overhang zero. Synthetic clip test shows unclipped overhang
  hit removed while interior hit stays; core 112/112, bridge 5/5. Report
  `cdc41a86d911`; monitor `efb2eb068c46` fails only Q2 MAE ratio. **Phase
  E4e** adds `generated_support_splat_from_window` and wires the active
  `StreamState` window into the `RHEO_SUPPORT_SPLAT=1` player manifest
  diagnostic. Generated fields are structured, clipped, mixed provenance and
  high coverage (Q2 forms 1143, points 25648, coverage `.8628`; Pac-Man forms
  163, points 7279, coverage `.9107`; seed chart flat-refused on Pac-Man).
  Deterministic repeat, default-off, still+walk pixel parity and free-roam
  opt-in 9/9 parity pass. Canonical L2/L3 are recorded honestly: Q2 L2 visual
  `.6172`, L3 `best_i1 .3005`/SSIM `.3518`/edge `.1614` fail; Pac-Man L2/L3
  pass (`.9621`; `.8827/.9372/.6833`) but novel continuation fails (`0`
  inferred frames). Report `a8859e7d3e81`; monitor `d07856afaaa1` fails only
  Q2 MAE ratio; core 112/112, bridge 6/6, dzog-play lib 194/194. This is player
  diagnostic integration, not renderer consumption. **Phase E4f** adds
  `support_form_triangles` (FormSpec → exact `ArchTriangle` with material,
  provenance and winding preserved) and opt-in
  `RHEO_SUPPORT_SPLAT_CARRIER=1` rendering through the existing architecture
  SurfaceForm carrier path; default-off manifest/frame parity is untouched.
  Q2 1143 forms → 2286 triangles (34 observed/2252 inferred), deterministic
  still/hidden frame changes, free-roam 9/9, L2 visual `.6306` (up from
  `.6172`, still below `.72`), L3 `.2703/.3016/.1617` fail. Pac-Man 163 forms
  → 326 triangles (2/324), deterministically changed hidden pose but
  observed-start planar frame unchanged; free-roam 8/9 (`free_actions` light
  delta `0.0` vs default `1.1717`), L2/L3 pass (`.9621`; `.8827/.9372/.6833`)
  but novel continuation fails. Report `9dc8b6f63f8e`; monitor
  `a1e70b3bebe1` fails Q2 MAE + E4f parity. **Phase E4g** gates the support
  carrier by measured capture subspace: 3D captures (Q2 Full3D) consume
  support-form triangles; planar/refused captures (Pac-Man Planar) keep the
  measured architecture carrier, wired through headless/runtime/window and a
  synthetic gate test. Orientation-role inferred-material grounding was
  measured and rejected (Q2 L2 `.6306`→`.6211`, landmark `.8111`→`.6928`)
  and removed. Final probe: Q2 1143 forms/2286 triangles, free-roam **9/9**,
  L2 `.6306`/L3 `.2703/.3016/.1617` fail; Pac-Man refusal keeps architecture,
  free-roam **9/9**, L2/L3 `.9621` / `.8827/.9372/.6833` pass but novel
  continuation fails. Report `0d518eeab73f`; monitor `9b7ae38c4e9b` fails only
  Q2 MAE; core 112/112, bridge 6/6, dzog-play lib 195/195. **Phase E4h**
  unifies rich geometry and appearance through the `ArchQuad` common
  primitive: optional `FormAppearance` rides `FormSpec`, and
  `ArchQuad::to_form_spec` / `support_forms_from_quads` feed the support
  carrier while preserving exact quad corners and appearance fields. Q2
  support carrier: 10143 forms (5825 observed/4318 inferred) → 9596 triangles,
  pixel-identical default still/hidden frames (`d89a23ebb2ab`/`fca02b6660b4`),
  free-roam 9/9; L2 `.6172`, L3 `.3005/.3518/.1614` (default baseline; floors
  still red). Pac-Man planar refusal keeps architecture, 9/9. Report
  `5c4bfce1a2be`; monitor `ba51d5c1b221` fails only Q2 MAE; core 112/112,
  bridge 6/6, dzog-play lib 195/195. **Phase E4i** enriches inferred
  architecture appearance and shape without upgrading observed evidence:
  inferred carriers inherit measured material pset spatial/order form (the
  legacy `SeedAppearanceBand` table indexes initial quantizer materials, not
  observed material psets, so dead seed-band packing was removed), flat
  single-cluster measured supports retain smooth-panel microrelief (detail
  gain 0.65, 12% measured palette/field tint) instead of rendering as slabs,
  and inferred vertical quads get size-derived chamfer/bevel panels;
  observed/evidenced and horizontal floor/ceiling/top quads stay exact so
  measured floor texture and contact planes never shift. Q2 carrier: 12223
  forms (5825 observed/6398 inferred) → 13756 triangles; default/carrier still
  and hidden frames stay pixel-identical (`dd5eecbca961`/`7603fb6de7a3`),
  free-roam 9/9; L2 `.6138` (palette `.6052`, organic `.6607`, landmark
  `.805`; slight honest dip from `.6172`, floors still red), L3
  `.3018/.3551/.1605`; Pac-Man planar refusal keeps architecture, free-roam
  9/9, L2/L3 `.9621` / `.8827/.9372/.6833` pass but novel continuation fails.
  Report `46b0376c5782`; player probe `19055d548fdd`; monitor
  `3f91411c3084` fails only Q2 MAE; synthetic suite `46c81ff3bbb5`; core
  606/606, render 291/291, bridge 6/6, dzog-play lib 195/195. Production
  stays off; next unresolved remains global appearance/order L2/L3 structure
  and G3 paired observed counterfactuals.
  **Contact-field law (E4k, synthetic-verified):** one `ContactField`
  compiled from the measured biome is the shared pre-space for observed and
  free-roam projections. Regions carry 16 measured p-set channels; the
  contact matrix `C_ij` contains every measured biome contact symmetrically
  (legacy top-4 slots never truncate the graph; dense/over-connected graphs
  are refused as implicate horizon); unfold composes only measured motors
  with exact inverse `t_inv = -R(-yaw)t`, labels every unmeasured edge as
  horizon, and measures cycle closure (center/yaw error) instead of hiding
  it. Voxel-atom to biome material identity is a measured appearance
  correspondence, not index equality, and alone does not localize atoms to
  video-theme regions. Production synthetic sandbox
  `contact_field_coherence_sandbox` 12/12 digest `2c589c291201` verifies 4
  recorded + 6 free-roam cameras through the production compiler/unfolder:
  exact center RMSE `2.83e-7`, yaw `1.21e-8`, pset `1.24e-8`, cycle closure
  `9.83e-7`; recorded/free view MAE `8.06e-9`/`1.53e-8`, edge IoU `1/1`;
  coherent measured noise free MAE `.00115`/IoU `.769` vs recorded
  `.00076`/`.889`; generic room-box, observed-only replay, missing-motor
  horizon, inconsistent-cycle and dense-contact controls fail/refuse as
  labelled. Real Q2's video-theme graph (41 pairs / 10 regions, max degree
  9) is over-connected horizon; measured motors on `{2,8,9}` cycle-close at
  `0` error, leaving 7/10 regions horizon. Regions also carry measured
  support plane frames (center/normal/half-extents/material from observed
  surface patches), and the biome carries the measured evidence→scene gauge
  similarity `scene = scale·(R·evidence − origin)` (`BiomeFrame`) so
  frames, measured motors and shell atoms share one scene gauge; evidence
  camera +y-up quaternions are converted to the y-down pixel convention
  when loading observer views. Production sandbox now 12/12 digest
  `2c589c291201` with support-frame/gauge carry exact (`24` frames, zero
  center/extent/normal error, gauged center max `2.67e-7`) and synthetic
  observed-shell alignment (`32/32` matched, plane residual `2.18e-7`,
  zero normal error). Observed material reflectance uses the same `2.2`
  chroma-expansion law as enfold (previously omitted, causing p-set collapse),
  and wall-band support frames select deterministic dominant vertical-wall
  inliers before horizontal normal fitting. Production shell alignment is
  geometry-first (plane `.10 m`, normal `.30 rad`, measured extent) with
  material agreement reported separately. Rebuilt canonical Q2/Pac bundles
  (observer y-axis fix, unified material law, dominant walls, `BiomeFrame`)
  give Q2 `9` frames on `3/10` regions, `38/1243` aligned atoms (`region 8:1`,
  `region 9:37`, only `3` material-mapped), `1205` horizon; Pac `0/341` and
  `0` planar frames. Real Q2/Pac alignment remains partial until support
  frames and material p-sets cover the observed shell.
  Visual
  milestones (diagnostic, not renderer claims):
  `out/1404_synthetic_paired_world_4s.mp4`,
  `out/1405_synthetic_multi_entity_world_4s.mp4`,
  `out/1406_support_splat_q2_pacman_geometry_4s.mp4`,
  `out/1407_support_splat_geometry_sweep_2s.mp4`,
  `out/1408_support_splat_geometry_sweep_clear_2s.mp4`,
  `out/1409_support_splat_probe_corrected_4s.mp4`,
  `out/1410_support_splat_consensus_probe_4s.mp4`,
  `out/1411_support_splat_dedup_probe_4s.mp4`,
  `out/1412_support_splat_player_integration_contact.png`,
  `out/1412_support_splat_player_integration_review_4s.mp4`,
  `out/1413_support_form_richness_contact.png`,
  `out/1413_support_form_richness_review_4s.mp4`,
  `out/1414_texture_shape_enrichment_contact.png`, and
  `out/1414_texture_shape_enrichment_review_4s.mp4`,
  `out/1415_contact_field_coherence_contact.png`, and
  `out/1415_contact_field_coherence_review_4s.mp4`.
  **Harmonious path assertion:** one contact/order field, many lawful
  projections — 2D/3D geometry, appearance and beable process are projections
  of the same pre-space; explicate charts (motif tiles, tangent/support
  planes) are measurements/boundary conditions, never Cartesian primitives.
  Geometry must emerge from connected support/visibility or TSDF contact
  regions (E3d/E3e falsify infinite/radius planes); appearance must be a
  global/order-conditioned field projection, not local patch interpolation or
  fixed basis extension (E2c/E2e/planar-order falsifiers); process is contact
  transport on one shared clock, validated by synthetic exact/partial raster
  and intervention controls before real-video counterfactual evidence (G3).
  Production stays default-off until L2/L3, parity, and real observed
  counterfactual gates pass.
  Tests cover exact 2D/3D periodic-motif and quadratic/linear continuation,
  continuous harmonic/polynomial field synthesis, complex gauge/phase and
  field-dual transform equivariance, provenance, all refusal cases,
  persistence/control separation, motif band extraction/refusal, tangent chart
  fit/holdout/transfer, support-plane transfer/seed charts/raycast,
  context-coupled holdout, local-pattern synthesis, synthetic world/raster
  sandboxes, support-splat raycast, HSEED4 roundtrip and seed-chart tamper
  rejection (core suite 112/112; bridge 6/6).
  R1's `positive_gap 1.17e-15` is symmetry degeneracy, not
  a doubler zero mode; a Clifford–Dirac operator can later supply one
  propagator/connection/holonomy, but it cannot replace this local
  appearance/geometry closure law. Truth closure includes six coherence
  ledgers and six multi-level reports (15 checks, movement `372d80046f15`;
  G3 and multi-level continuation remain false). After
  caching bundle frame scale/support projection, mask-bounded rayon
  observer-face compositing, parallel core display stats and in-place GPU
  projection readback, the warm 1080p Q2 headless frame is median
  `~30-33 ms` (inferred `~49 ms`; stage post `18.0 -> 11.4 ms` and inferred
  pre-face luma scan `5.6 -> 1.0 ms` with per-view observer-face overlay cache;
  stats `4.2 -> 0.5 ms`, composite `4 -> 1.5-2.4 ms`, apply `5 -> 3.2 ms`;
  update `rest` `8.5 -> 0.07 ms` via surface-form revision upload and cached
  active-material scan, parallel observer-face overlay apply post
  `10.4 -> 6.5 ms`, and core p-set contact-AO replacement of the classical
  8-ray stratum; retiring the structural shadow BVH ray under the core path
  moving the display projection onto the rendered texture and replacing
  finite-difference surface relief with screen-space height derivatives give
  inferred 1080p Q2 timing through band-limited micro-term guards to a clean
  embedded 120-frame median `11.60 ms`, p95 `14.43 ms`, within the `16.7 ms`
  p95 budget (post `6.9 -> 0.5 ms`), so the performance budget is met while
  remaining HM5/HM6/HM7 oracle and counterfactual items leave HM8 showreel
  promotion open
  stays open. Observed G3 counterfactuals remain open; `intervention_gate.py` now accepts
  and scores a validated `rheo-observed-counterfactuals/1` pair manifest once
  supplied, but canonical captures still report `predicted_only`.
  Observed-page admission inside a projected core region now joins the core
  pre-space provenance: `core_pre_space_at` exposes the region `observed`
  flag and `hit_is_observed_support` refuses pages in inferred core regions;
  outside the projected core chart the carrier-provenance fallback remains.
  Canonical reports stay byte-identical and packed HSEED4 Q2 passes 9/9
  (`.8236`). A pure-core replacement of the low-contrast GI blend was probed
  and rejected as a coherence regression (avg `.8791 -> .8629`; Doom
  `.9207 -> .8634`, Wolf `.9063 -> .8928`); the spatial fallback remains
  pending a core p-set transport that preserves source detail.

---

## Source-seed coherence instruments (2026-12-19) — observation and measurement law under HV2

**Status: authoritative reset.** Full plan:
[`docs/brainstorming/2026-12-19-source-seed-coherence-instruments-plan.md`](brainstorming/2026-12-19-source-seed-coherence-instruments-plan.md).

The source seed video is the scientific ground truth for every render. The
prior scalar source-fidelity diagnostic (`source_fidelity_gate.py`) is
explicitly demoted to a secondary diagnostic: its aggregated FFT/histogram
components can improve under unmeasured grain, sharpening, or palette-block
synthesis while the frame looks nothing like the source. Those probes
(`lum4`, `hf1`–`hf6`, sharpened clips) are rejected by this law.

The engine is one undivided holomovement seed: p-set field integrals
`e_i^p = ∫_{R_i} φ^p dμ`, contact matrix `C_ij`, groupoid/PGA motors,
idempotent observers/cameras, and active-information order. Explicate
geometry, light, materials, objects, HUD/viewmodel attachments and free-roam
motion are lawful projections of that one seed; closure only fills
underdetermined slots by maximum-entropy invariants, labelled by provenance.
No game branches, templates, or second procedural renderer paths.

**Promotion requires the frozen source-seed coherence instrument panel (CIP),
reported as a multi-axis vector with bootstrap confidence intervals and
frozen negative controls; no scalar override:**

1. **I1 — Observed-pose source-seed reconstruction.** Render every certified
   observed camera motor/clock and compare masked pixels directly to the
   source seed frame (masked MAE/PSNR, luma correlation, SSIM/MS-SSIM, edge
   IoU, observer separation). Matched observed projection must beat closure,
   frame-shuffle, static-source, tile-shuffle and other-game controls. If a
   frame cannot reconstruct its own source seed at the observed pose, it is
   not a projection of the seed. Observed-pose playback maps each recorded
   frame to its own certified view index when the run renders one frame per
   OBSV view, so duplicate near-static camera poses still present each
   observation's own source frame.
2. **I2 — Held-out projection and p-set conservation.** The observed seed is
   built from one whole-video scan field plus the evidence fit split only;
   holdout cameras remain unseen truth, never source pages/geometry/closure
   inputs. A short pose/depth track supplies observer support but never
   collapses whole-video structural places; observed pages/geometry attach to
   the matching structural place. Recorded and free-roam showcase clips start
   at the observed seed pose and hand off by distance, never at an inferred
   legacy start; route-fallback walks blend from the certified first observed
   view over the shared intro window. Held-out evidence cameras are bound
   through fit-only OBSV anchors and exposure calibrated on fit poses only, so
   `seed_heldout` is true only when the bundle OBSV names are a subset of the
   evidence fit split. When a pose map carries explicit per-pair `heldout`
   flags, those flags are authoritative over manifest scan-frame ordinals.
   Hold out whole
   chronological blocks/regions; project/predict them from the learned seed
   and compare paired pixels and region p-sets: geometry/contact area,
   normals, apertures/sky, luma/chroma/spectral bands, measured order/palette/
   motif invariants, light moments, motor/route/flow statistics. Inferred
   free-roam continuation must stay inside the source-seed p-set envelope
   within uncertainty; symmetric distribution distances and controls are
   reported per axis.
3. **I3 — Order identity and adversarial controls.** Freeze region/frame
   manifests from the source seed; report palette/field, motif/edge, organic/
   relief, landmark/chroma, contact/motor, observed-start and provenance
   separation. Positive gaming controls — unmeasured grain/noise, unsharp/
   contrast, palette-only/flat blocks, generic closure, checkerboard, blurred
   source — must fail; if a control raises the score without improving I1/I2,
   the instrument is miscalibrated. The grain control is additive across the
   display range (25% full scale on 1% of pixels), so pure-black pixels cannot
   exempt dark or pixel-art sources: multiplicative grain let even an exact
   source pass with margin 0.0146 < the frozen 0.015 control margin.
4. **I4 — 100% free-roam capability.** One support/clock/provenance authority
   for walk, collision, visibility, GI, streaming, window and headless modes.
   An explorer/bot from the observed start must reach 100% of player-accessible
   connected support, traverse portals, free-look, take free actions and close
   a return loop; no rail-only route or invisible wall/void. Sampled free-roam
   poses must pass I1–I3 coherence and temporal stability. The observed envelope
   is measured from the farthest certified view baseline (clamped to at least
   the 0.5 m near-view pocket) and shared by headless and window handoff; the
   measured observed walk support remains authoritative inside that envelope
   when merged with the seed Holon support, and the support walk is the default
   whenever a non-trivial support path exists (route spine is a near-zero-path
   fallback only). The default observed-start walk follows the seed route's
   first chamber portal (stop 1) with the measured observed envelope inset by
   the body radius, and the calibrated ambient tint persists across frames.
   Inferred continuation display exposure closes by damped per-frame feedback
   on the inferred carrier's masked central luma toward the observed start
   view target (clamped 0.02..8), preventing dark corridor poses from
   collapsing to black while preserving the observed-start exposure. Explicit
   free-roam goal/distance overrides still exercise arbitrary continuation.
   The I4 gate measures portal traversal with an explicit stop-1 route goal,
   continuation coherence on post-handoff portal frames by full p-set
   distribution similarity against the frozen source-seed manifest (luma/chroma/
   orientation histograms, spectral bands, detail norm, coherence, luma std/mean;
   threshold >=0.58, black/luma diagnostics reported), and free
   actions/interventions with a deterministic introduced light placed in the
   hidden pose's own view frame (0.8 m ahead, 0.15 m below the eye) against a
   zero-intensity repeat control on the same source/world digest (threshold
   >=0.5 mean abs delta, control <=0.05). When a walk ends the distance
   transition in fewer than four frames (including a fast planar walk that
   skips the band), the recorded loop continues from the observed weight
   already shown (`1 - previous_transition`) scaled by four shared-clock
   steps 0.75/0.5/0.25/0.0. A strongly planar sheet capture (robust depth
   spread `(p95 - p05) / p50 <= 0.05`) hands off from an exact planar
   observation to the inferred world and uses twelve shared-clock steps from
   11/12 down by 1/12 to 0, bounding the high-contrast handoff (four steps
   measured 9.49 adjacent MAE against a 7.34 threshold; twelve steps measure
   4.06 against 5.94). The merged Holon support keeps only the spawn-
   connected walkable support; disconnected ground fragments remain rendered
   but are marked void in the walk map (`+`, counted as `void_ground_cells`
   in the gate report) with one walkable component. For a strongly planar
   sheet capture the observed leaf is a planar projection withheld as soon as
   the walker moves (`moved_distance > 0.001 m`); observed-provenance regions
   are excluded from the Holon pack support projection and measured observed
   obstacles do not block the inferred continuation, while the measured
   observed floor still anchors spawn. This keeps support and visibility one
   authority: a hidden planar observation plane cannot leave an invisible wall
   across the inferred world. Temporal stability checks the adjacent MAE across
   the observed->inferred handoff boundary against `max(5, 2 * median adjacent
   MAE)` and the overall largest adjacent MAE against `max(5, 2 * p75 adjacent
   MAE)`: the handoff check still rejects the 4-step Raptor pop (`9.49 > 7.34`)
   while a static observer-attached HUD/weapon overlay or smoother handoff that
   lowers the median does not turn ordinary motion into a false failure.
   Low-chroma smooth painted/metal supports with modest
   measured block-tone variation use the smooth panel microrelief path rather
   than discrete vector motif blocks. Inferred display exposure closes on the
   first observed view's masked central luma (observed start is the source
   truth for handoff continuity), and the ambient fill's chromaticity is
   tinted toward that view's measured central RGB mean with total ambient
   energy preserved.
5. **I5 — Holomovement conformance.** One seed/Field–Region Complex;
   field-region duality round-trip; contact matrix consistency; partial
   groupoid motor composition/closure; idempotent camera/observer projection;
   provenance joins (`Observed` never upgrades, observed pages never on
   inferred geometry); active-information/maximum-entropy closure over seed
   invariants only; refusal when unobservable instead of templates or noise.

**Coherence ledger.** Every change records its commit, source-seed manifest
SHA, bundle/clip SHAs, full I1–I5 vector with CIs and control margins, paired
effect size against the prior ledger, and pass/fail per instrument under
`/mnt/storage/opencode/coherence/`. Thresholds and weights are frozen with a
digest. Promotion is allowed only if the vector improves or holds with
confidence, adversarial controls remain rejected, free-roam coverage is 100%,
and holomovement conformance passes; visual review is advisory only.

**Clean-start reset (2026-12-19).** `cargo clean` and removal of old generated
videos and `.lvl` bundles; raw `sources/*.mp4` source seeds and source seed
frames are retained. Rebuild begins from the source seed through C0→C4
(coherence instruments → truthful observed-span projection → held-out/p-set
coherence + closure/HUD → 100% free-roam gate → cross-domain re-gate).

**C4 cross-domain closure (2026-12-19).** One projection law now passes the
frozen I1–I5 vector and nine-check free-roam gate on four domains:
**Q2** (`q2_clean3`, manifest digest `cf5c73c8…`, ledger `eb9a3b05…`):
I1 MAE .0027/corr .9928/SSIM .9764/I1 .9754, I2 holdout MAE .0137/SSIM
.8822/I1 .8770/pset .9852, I3 visual .9920, I4 support 2221/2221, temporal
13.615/7.095, continuation pset .7687;
**Wolf 3D** (`wolf30_501`, source 501.0 s @ 30 fps, ledger `e45d7488…`):
I1 .9475, I2 .7376/pset .9936, I3 visual .9980, I4 support 14716/14716,
temporal 16.278/8.74, continuation pset .7811;
**Doom II** (`doom2_238`, source 238.2 s @ 60 fps, ledger `75ad8fc5…`):
I1 .9540, I2 .7700/pset .9971, I3 visual .9957, I4 support 5260/5260,
temporal 9.794/5.174, continuation pset .8609;
**Raptor 2D** (`raptor_124`, source `raptor_call_of_the_shadows.mp4` sha
`08ae8644…`, window 124.0 s / 0.65 s @ 30 fps, manifest digest `999ee364…`,
ledger `da8a6958…`): I1 MAE .0067/corr .9443/SSIM .9519/edge .9067/I1 .9372,
I2 holdout MAE .0333/SSIM .7596/I1 .6859/pset .9827, I3 visual .9891, I4
support 3615/3615, temporal 4.055/2.97, action delta 21.8399, continuation
pset .7445. All six adversarial controls are rejected in every domain. Seed
rotation is mandatory (Q2, Wolf, Doom II, Raptor 2D, SMB3, Pac-Man; all
listed in `sources/manifest.json`), and better graphics than the source (e.g.
GI) are acceptable while the source-seed controls pass.

---

## Dzog v3 (2026-12-07) — Historical Classical-Explicate Prototype

> **Superseded as core foundation by Holomovement v2 (2026-12-19) above.**
> The P0–P7 probes below are retained as measured classical-limit/compatibility
> evidence; they are not proof of the book's Holomovement and do not authorize
> the current engine as faithful.

*Status: current design. Branch `v3` from `v2-rheo`. Assessment by Rheo
(`../rheo-llm`, global `rheo` CLI) over Bohm & Hiley, *The Undivided
Universe* (1993), this whitepaper, and a measured survey of
`rheo-dzog-render` + `dzog-play::demo3d`:
[`docs/brainstorming/2026-12-07-v3-field-dynamics-plan.md`](./brainstorming/2026-12-07-v3-field-dynamics-plan.md).
Execution plan: [`plan.md`](../plan.md) (P0–P7, each gated). Status and
measured evidence remain in [`tasks.md`](../tasks.md). The v1/v2 system plan
is archived at [`docs/archive/dzogplan-2026-12-07-v1v2.md`](./archive/dzogplan-2026-12-07-v1v2.md);
§§1–8 below are unchanged v2 law except where this section supersedes them.
This head was restored 2026-12-07 from `5f4534a`: commit `889e67b`
truncated this file from 3,516 lines to a mid-bullet fragment; the
post-truncation additions are retained at the end of this document.*

### Diagnosis (measured, 2026-12-07)

- **The field governs light, not matter.** `RoomRenderer` is a deferred +
  raytrace hybrid over triangle soup, capsule primitives and GI cascades.
  The GPE complex field, MPM bulk and cloth shell exist in `rheo-dzog` as
  isolated kernels; the renderer never consumes them. Demo3d bridges
  sim→pixels by emitting CPU triangle streams every frame.
- **The algebra is decorative downstream.** `Cl4_0`/`Pga3` are defined and
  tested, but render/play use only `FieldFrame` (identity in practice; the
  PGA motor is never uploaded) and `MaterialSection`. The five ECRS crates
  feed the CLI evidence pipeline, not the renderer.
- **Demo3d's windowed mode is silently frozen:** window clock 1/60
  (`demo3d/window.rs`) vs scene clock 1/120 (`demo3d/scene.rs:807`);
  `Scene::step` rejects the mismatch, so interactive physics never advances.
  Headless probes at 1/120 work.

### Thesis

V3 is not a rewrite. Dzogplan's three strata are right; v3 promotes them
from specification to primary ontology and deletes the CPU explicate
emission path for dynamic matter — the field governs matter as it already
governs light:

| Bohm–Hiley law | V3 form |
| --- | --- |
| Guidance **p = ∇S** (§3.1) | Madelung field (ρ, S); actors/projectiles ride ∇S + own thrust |
| $Q$ depends on **form, not amplitude** (§3.2) | Degree-0 form law at every consumer; ×2-amplitude invariance is a gate |
| Active information (§3.2) | Field carries phase only; bodies book their own power. Guidance ≠ force |
| Common pool ⇒ objective whole (§4.2) | Shared phase coherence defines wholes; factorization = independence |
| Capture / fission–fusion (§5.5) | One lifecycle law: pickup = capture, breach = fission, anneal = recapture |
| States = limit cycles (§5.4) | Attractors of guided flow; hits move orbits across separatrices |
| Empty waves (ch. 6) | `Observed`/`Inferred`/`Stale` labels are the discipline; camera = idempotent projection, never a body |
| Pre-space p-sets (§15.7) | Regions + two-sided apertures + contact algebra primary; cells are derived sampling |
| Classical limit (§8) | Observed BVH path stays — demoted to the Q→0 limit, not a rival renderer |

De Broglie's double solution (nonlinear soliton core + linear pilot phase)
is the projectile law in the product path, replacing kinematic arrows.

### Architecture (strata re-founded)

- **Local stratum (matter).** GPE/Madelung on active bricks near surfaces
  and actors only (the CFL wall stands). `MaterialSection` is the field's
  local dispersion law, fit from the bundle, never hand-tuned per game.
- **Global stratum (whole).** Portal/spectral transport is the propagator
  over the support; room modes are eigenchannels of one pool. Light and
  sound are two flux projections of the same propagator.
- **Structural complex (distinctions).** Regions, two-sided apertures and
  contact relations are primary; the support grid is their sampling.
- **Renderer.** Observed pages stay authoritative (inference labelled,
  never upgraded). Dynamic bodies render from field density on GPU;
  per-frame CPU triangle emission for dynamic sections is deleted. The
  observed BVH path is untouched (classical limit).
- **Frame.** The PGA motor is actually uploaded; camera, page placement
  and rebase are sandwiches in $Cl(3,0,1)$. The observer is an idempotent
  over the support, never a body in it.
- **Guidance.** Agents and projectiles follow ∇S. `NavField`'s distance
  potential is the special case S = distance; v3 generalizes the provider.

### Phases (historical v3 detail in `docs/brainstorming/2026-12-07-v3-field-dynamics-plan.md`)

- **P0 Baseline repairs.** One clock (1/120 scene, window accumulator);
  p50/p95 ledger for step/prepare/upload/render. *Gate:* windowed physics
  advances. *Falsifier:* any dt≠1/120 path still silently freezes (#18).
- **P1 Field matter in the product path.** One soliton projectile in the
  3D GPE brick field; linear control must disperse. *Falsifier:* #13.
- **P2 Guidance by form.** Steering by ∇S; NavField supplies S. Gates:
  missions still complete; ×2 amplitude changes no path (#14).
- **P3 Capture/fracture lifecycle.** Cohesion fields replace per-target
  handlers. *Falsifier:* a target kind still needs its own contact code.
- **P4 One representation for dynamics.** Bodies from ρ on GPU; CPU mesh
  emission for dynamic sections deleted. *Falsifier:* #16.
- **P5 Algebra live.** Motor uploaded; PGA camera/pages; rebase epoch.
  *Falsifier:* #8 (empty metaphor) with no stated win.
- **P6 Wholes.** Shared-phase swarm (Chladni): formation with zero
  per-agent steering. *Falsifier:* #15.
- **P7 Production gate.** 1080p60 p95 ≤16.7 ms (#6); static caps replaced
  by paging; ECRS crates feed the renderer by data flow.

### Progress (2026-12-07)

- **P0 done:** one clock everywhere; windowed demo3d advances physics
  (was silently frozen), p50/p95 ledger is live in the frame log.
- **P1 complete:** soliton holds where the linear control disperses,
  measured in 1D and 3D; the product mode is 3D-capable and probed in
  demo3d (`--soliton`), and the Scene arrow itself now flies the 3D brick
  mode (relax converged by ~600 steps; 800 fitted, +1.6 s startup,
  pixel-identical output).
- **P2:** the follower law reads any potential slice (geodesic distance is
  the S = distance case); amplitude/monotone invariance measured
  (falsifier #14); the mission agent steers through the generalized law,
  and a wavefront-phase provider now supplies S through the same seam.
- **P3:** one strike law for cloth/wood/ceiling/brick shells (strain →
  contact → optional breach → support release). Brick’s pack-residency
  clearing remains, a residency difference, not a target-kind branch.
- **P4 scoped:** prepare baseline measured (mesh emission ≈1.3 ms of
  ≈2.3 ms prepare; complex ≈0.2, observed pages ≈0.6). Static-section
  emission is now content-cached (wood/ceiling/brick pieces re-emitted
  only when content moves; mesh span 1.33 → 0.93 ms, pixel-identical).
  Cloth still emits per step: a content cache for it measured negative
  (key cost exceeds hit savings while cloth moves), and a representation
  change would break pixel parity. Measured share: cloth emission is
  0.865 ms of the 0.900 ms mesh span (96%) — but the pieces feed the
  dynamic BVH used by primary trace, shadow rays, and visibility, so
  deletion requires GPU BVH refit or density participation in the
  renderer, not just emission removal. A GPU BVH-refit prototype
  (leaf bounds + block reduce from an uploaded position buffer) is
  bit-identical to CPU bounds at cloth scale and dispatches in ~0.03 ms;
  wiring it into the dynamic-mesh path (positions upload + traversal over
  refit bounds, replacing ~776 KB of per-step triangle emission with a
  ~24 KB position upload) is the remaining P4 build. The expansion kernel
  (positions+rest+form → records) is proven against CPU emission:
  bit-identical except normals/uv.y within 1 ulp (GPU length/division).
  Wiring verdict from the measured split (record build 0.29 ms of 0.65 ms
  emission; topology derivation and strain form remain CPU): expansion
  alone buys ~13% of prepare — deferred until topology derivation also
  moves GPU-side with the refit. Update: the expansion+refit path is now
  wired behind `RHEO_CLOTH_GPU=1` (default off): indexed topology +
  position/rest/form uploads, GPU record expansion into the dynamic
  ranges, exact CPU bounds over a static block tree. Measured: cloth
  prepare 1.21 → 0.36 ms, physics measures identical, fixture count
  identical, bot frames differ in 38 edge pixels (BVH tie-breaks +
  1-ulp normals) — inside the renegotiated parity budget. **GPU cloth
  expansion is now the default** (`RHEO_CLOTH_GPU=0` opts back into CPU
  emission, bit-identical). Topology derivation is now one cached read:
  `Shell` caches its connectivity record keyed by the failed-link set,
  the clamp set, and the grid (positions are not topology), and the
  partition/rim/face walks thread that one record instead of re-deriving
  it up to four times per frame — behaviour bit-identical on both cloth
  paths, measured emit unchanged within noise. Update: topology
  derivation is materialized on GPU — a connectivity kernel (sequential
  union-find in link order, parallel label/held/key reductions) is
  bit-identical to the CPU record in parity tests, and cut-rim records
  are GPU-expanded in the cloth path (CPU rim pieces deleted from it;
  bot frames now within 1 px of the CPU-emission baseline). Wiring the
  connectivity kernel into prepare was measured and decided against:
  at demo-cloth scale (48×42) GPU dispatch costs 3.3 ms and dispatch +
  synchronous readback 3.5–3.8 ms per derivation, against 0.063–0.073 ms
  for the CPU derivation on a topology change (0.037–0.044 ms cache hit)
  — prepare partitioning is host-side, so labels must cross the bus, and
  the cached CPU record wins by ~50×. The GPU kernel remains the proven
  derivation for future GPU-resident consumers. Density verdict (Phase
  9.1c, falsifier #16): the coherence-density representation carries
  coverage, orientation, uv and strain form GPU-exact (silhouette IoU
  0.938, normal cos 0.9999, uv/form diff 0.0), and shaded in-renderer
  through the identical pipeline it measures 14.6/channel against the
  triangle path — density parity holds; the residual is grid
  quantization, not lighting. The product path stays GPU triangle
  expansion (default since P4) until a per-pixel raymarch consumer
  exists; density participation is proven, not yet default. Receiver caustics now
  join observed surfaces as field-dynamic light (the observed early
  return previously discarded the field term there); the demo range's
  green sphere is lightly frosted glass on the same record
  (transmission 0.95, roughness 0.05), backlit by the spot behind it so
  its caustic pool lands on the open floor in front of the stand; both
  shade paths share one glass helper (the deferred secondary previously
  shaded transmissive sections as opaque vein).
- **P5 steps 1–3:** the camera orientation motor is uploaded live (16 PGA
  blades in the camera uniform) and derived in-shader by sandwich at every
  basis site — primary rays, world→camera transforms, billboard offsets,
  and the observed-geometry visibility pass (whose Camera layout now
  matches the main shader field-for-field) — with the baked basis as
  fallback behind one switch. Pinned by tests (basis mapping,
  blade-Rodrigues ≡ sandwich and inverse, rebase invariance); bot frames
  bit-identical A/B, fixture within one pixel, no frame-time regression
  measured. Page placement and rebase already run on this motor:
  `FieldPageTable` keys/bounds derive from the one `FieldFrame` sandwich,
  one rebase event moves every key, and the combined gate's rendered
  rebase is bit-exact. The epoch is now exercised in demo3d's
  prepare/render path (`--rebase`): one `rebase_pages([2,-1,1])` event
  increments the epoch, shifts a fixed point's page key by exactly
  -delta, and leaves the rendered frame bit-identical after residency/
  temporal settling (24 prepares; still `out/614`). The windowed loop
  auto-rebases on drift: before each prepare, if the camera's page key
  moved from the anchor set at the last epoch, one rebase by exactly
  that drift fires first (unit-pinned: epoch +1 once, camera key back
  on the anchor, fixed world keys shift by -delta).
- **P6 first increment:** a shared-phase swarm forms with no per-agent
  steering — one carrier field (Chladni mode + optional barrier), one
  descent law, formation measured as settlement into nodal valleys
  (empty field exact; with obstacle, settled outside it, zero
  intrusions) and rendered in demo3d as capsule agents over the carrier
  field (`--swarm`, still out/613).
  Amplitude scaling changes no basin (falsifier #15 companion).
- **P7 GATE PASSES on frame cost:** production bench at native 1080p —
  avg ~10.8 ms after exact shadow-path pruning (selection-loop
  spot-factor pruning, capsule-shadow AABB reject; bit-identical output).
  GPU timestamp queries (bench now instruments streamed frames) measure
  per-frame GPU cost p50 ~10.1 ms, **p95 12.2–13.8 ms ≤ 16.7 ms gate**.
  The older poll-per-frame p95 (~20 ms) is sync latency from draining
  the queue every frame, not frame cost — it was insensitive to every
  cost removal except disabling the shadow path. Ablation history:
  structural shadows dominated avg cost; GI, caustics and the field term
  measure ≈0. Also landed: the deferred-off toggle on a product renderer
  no longer panics (named refusal when the merged pipeline was never
  built). The key-ray refinement policy was A/B'd and **decided against**
  (3,811–5,797 bot pixels, max Δ112, for ~1.4 ms avg; exact ray remains
  default).
- **P2 wavefront provider:** `NavField::wavefront_phase` supplies S = k·T,
  the eikonal phase of an outgoing wavefront from the goal, propagated
  over walkable columns only; the follower over it routes identically
  (wavenumber-invariant). Product agents still consume the geodesic
  slice by default — the provider is the seam a GPE wavefront fills.
- **Open:** none in v3 scope. P0–P7 are landed or measured-decided;
  remaining items are new work beyond this plan, not v3 debt.
- **Fixture resolved:** the long-standing 550,252 px absolute mismatch
  was a stale untracked baseline (Nov 25 capture in ignored `out/`);
  old-vs-new comparison showed identical composition with only
  appearance-page resampling and brightness calibration differing, so
  the baseline was regenerated with evidence and `--fixture` now
  passes at 0 px (parity, stream, and leave/return all clean).

### What v3 is not

No dense 3D volume. No per-cell Clifford runtime. No neural pixel writer.
No per-material solver. No second renderer. The observed mesh path is not
deleted — it is demoted to its lawful place as the classical limit.

---

## Executive Summary (historical 2026-11-20 v2 proposal)

> **Historical classical-explicate design.** Kept for measured contracts and
> migration history. HV2 above is authoritative for core foundations, the
> generator, and the renderer; the v2/v3 paths below are classical-limit oracles
> until retired. that a real-time GPU engine can unify its *authority* without collapsing into genre-bound hacks: one `FieldFrame` (PGA), one `FieldSupport`, one `MaterialSection`, one `ActiveSet`, one `Provenance` lattice, one clock, and one deferred 1080p60 path (**15.1–15.6 ms** measured on `demo3d`, 0 px fixture parity, 0 provenance mismatches, 400+ passing tests).

Yet v1 stops one fold short of its own ontology. Inspecting the live v1 renderer (`room.rs` at 11,290 lines, `room.wgsl` at 4,384 lines, 46+ GPU bindings) reveals a lingering **Cartesian dualism between Geometry and Lighting**:

1. **Geometry** lives in a Cartesian container of primitives (`ObservedTri` + `PageBvh`, `Panel`, `Capsule`, `Sphere`, `terrain_tex`), rasterized for visibility and re-traversed for shadows.
2. **Lighting** lives in **six separate transport systems** layered on top of that container: (a) a per-pixel 16-light direct shading loop with BVH shadow rays, (b) a voxel `shadow_field` bitmask for scatter lights, (c) an isotropic RGB diffusion stencil (`gi_cascade.wgsl`), (d) separate volumetric `scatter_tex` + `FieldChart` grids, (e) a separate Beer–Lambert `optics_tex` grid, and (f) separate 2D `caustic_chart` receivers plus special-case mirror/glass ray branches.

Because geometry and light have different native representations, every breach, cut, tear, or moving body forces manual synchronization across five derived caches, thin walls leak light at voxel scale, the 16-light fragment loop dominates shading cost, and CAD-flat triangles fight bolt-on relief shaders.

Drawing directly from Basil Hiley's algebraic pre-space program — *Process, Distinction, Groupoids and Clifford Algebras* (`docs/papers/procress clifford algebra-hiley-paper.pdf`, arXiv:1211.2107) and Bohm & Hiley's *The Undivided Universe* (`docs/papers/The_Undivided_universe.pdf`, 1993) — **Dzog Engine v2** resolves this split with five concrete, GPU-native architectural unifications:

1. **Field–Region Duality (`HolonComplex`):** Replace separate geometry/support/media grids with one hierarchical sparse **Clifford Field–Region Complex** $(R_i, C_{ij})$. Leaf regions carry exact observed geometry; every region at every scale carries one **PGA boundary plane $P_i$**, a **two-sided Kauffman distinction $[A, B]$**, occupancy/aperture, optical extinction, curvature form, material record, enfolded memory residuals, and provenance.
2. **Unified Directional Light (`CliffordRadiance` $\hat{\mathcal{L}}$):** Replace all six v1 lighting pipelines with one **Clifford Radiance Density Element** (grade-0 fluence, grade-1 Poynting flux vector, grade-2 directional concentration/bivector) transported across the exact same contact algebra $C_{ij}$ via a hierarchical **Clifford Radiance Cascade**. Per-pixel resolve becomes **$O(1)$ in emitter count**. That is a resolve statement, not a frame statement: emission injection and cascade transport still scale with active emitters and directions, so the 200-emitter gate is the falsifier. The 16-light loop is retired only after that gate, and the key-light observed ray stays until the cascade matches its edge parity.
3. **One Generative Pair, Many Effective Laws (Dirac Commutator & Anticommutator):** Unify transport (radiative transfer, caustics $|\det D\Phi|^{-1}$, acoustics, mass/momentum conservation) under the **commutator** $[H, \hat{\rho}]_-$ and form/refraction/guidance (optical eikonal, Snell dispersion, caustic regularization, stress/strain form, active information) under the **anticommutator** $[H, \hat{\rho}]_+$. One generative pair, many effective laws: the pair is shared, while every stratum keeps its own Hamiltonian, state, and numerical kernel.
4. **Geometry-as-Form (Modular Micro-Explication):** Factor the 4,384-line uber-shader along Hiley's algebraic seams — Visibility (`HolonId`), Transport (`CliffordRadiance`), and Boundary Form Resolve (`MaterialSection` micro-form, contact bevels/AO from adjacent planes in $C_{ij}$) — solving v1's CAD-flatness and 412 s cold shader compile without bitmap dependencies.
5. **World Simulator and Game Engine on One Ground:** Treat time as Hiley's **moment** (enfolded past via sparse relaxation memory + adjacent possible via copy-on-write counterfactual `ActiveSet` branches), causality as a **Brandt Event Groupoid**, and cameras/players/sensors as **observer idempotents** projecting shadow manifolds from one simulated whole.

**Honesty boundary (explicit):** Following Hiley's own statement in arXiv:1211.2107 (§5.2), the orthogonal Clifford and groupoid construction used here is **purely classical**. Dzog v2 is a classical continuum/algebraic world simulator inspired by Bohm and Hiley's process ontology; it does not simulate quantum mechanics or claim quantum amplitudes. Every v2 performance figure in this document is a **planning target with a falsifier**, not a measured claim.

---

## 1. Diagnosis: Where Dzog v1 Still Splits the World

Dzog v1's discipline succeeded at the *system contract* level (`FieldFrame`, `FieldSupport`, `MaterialSection`, `ActiveSet`, `Provenance`, one clock). Its remaining structural friction is concentrated in five concrete splits inside the current renderer and solver boundary:

| # | Residual Split in Dzog v1 | Observable Cost in Code & Measurements (`tasks.md`, `room.wgsl`) |
|---|---|---|
| **S1** | **Geometry vs. Transport Support** | `ObservedTri`/`PageBvh` (ray geometry), `Panel`/`Capsule`/`Sphere` (synthetic primitives), `support_tex`/`gi_aperture_tex` (voxel GI mask), `scatter_support`, `optics_tex`, and `portals` (AABB checks) all encode the *same* walls and openings in five incompatible formats. Cutting a wall must mutate and synchronize multiple derived representations, and fractional apertures still exhibit cell-scale GI leaks (`accepted-limits.md`). |
| **S2** | **Isotropic Grid vs. Directional Light** | `gi_cascade.wgsl` stores only isotropic scalar RGB energy (`0.55` center + `0.45` neighbor mean) with a presentation multiplier (`GI_DISPLAY_GAIN = 0.16`). Because directionality is discarded, the engine must bolt on five separate directional systems: a 16-light direct fragment loop + closest-hit BVH shadow ray (**3.3–5.2 ms**), `shadow_field.wgsl` bitmasks, `scatter_tex` single-scattering, `caustic_chart` 2D maps, and special-case mirror/glass rays. The 16-light loop is the single largest fragment shading bottleneck. |
| **S3** | **Hard Surfaces vs. Participating Media** | Solid surfaces (`Hit` with 22 type-like fields: `kind`, `panel`, `sphere`, `water`, `synth`, `glass`, `thin`) and volumetric media (`scatter_tex`, `optics_tex`, `FieldChart`) are treated as separate substances. Implicit capsules vs. rasterized triangles caused depth-convention disagreements and coplanar tie-break bugs (`tasks.md` P0.9). |
| **S4** | **Flat Triangles vs. Structural Form** | Surfaces look CAD-flat (`tasks.md` Visual Realism V1–V9) because geometry is flat triangles while micro-form (brick relief, cloth crease, mortar cavity, dust, contact AO) was grafted into one 4,384-line monolithic shader (`room.wgsl`), inflating register pressure and driving cold NVIDIA shader compiles to **412.7 s**. |
| **S5** | **Loose Light–Matter Coupling** | Matter (`shell.rs`, `bulk.rs`, `gpe.rs`, `heat.rs`) and Light (`room.rs`) communicate across a narrow bridge (`matter_mesh` → BVH refit, `burn_lights` → `RoomLight` array). Light cannot seamlessly reflect off, refract through, or shadow arbitrary evolving media without bespoke conversion paths. |

```mermaid
flowchart TD
    subgraph V1["Dzog v1: Unified Contract, Split Machinery (46+ bindings, 4,384-line shader)"]
        B["Observed Bundle / Dynamic Matter"] --> G1["ObservedTri + PageBvh<br/>(Primary & Direct Shadows)"]
        B --> G2["Panels / Capsules / Spheres<br/>(Implicit Primitives)"]
        B --> G3["support_tex + aperture_tex<br/>(Voxel GI Mask)"]
        B --> G4["optics_tex<br/>(Beer-Lambert Grid)"]
        B --> G5["scatter_tex + FieldCharts<br/>(Volumetric Grid)"]
        B --> G6["caustic_chart + portals<br/>(2D Receiver + AABBs)"]
        G1 --> SH["Monolithic Resolve<br/>(16-light loop + BVH shadow ray +<br/>mirror ray + glass branch + relief)"]
        G2 --> SH
        G3 --> GI["Isotropic GI Cascade<br/>(direction-blind)"] --> SH
        G4 --> SH
        G5 --> SH
        G6 --> SH
    end
```

The root cause is unmistakable: **v1 kept the Cartesian premise that Space is a geometric container filled with triangle objects, and Light is an extra calculation performed inside that container.**

---

## 2. Mathematical Foundations from Basil Hiley

Scanning the two primary works in `docs/papers/` reveals a remarkably direct mathematical blueprint for dissolving the Geometry–Lighting split — not as metaphor, but as exact algebra.

### 2.1 Process, Distinctions, Idempotents, and the Brandt Groupoid
*(Hiley, arXiv:1211.2107, §1, §2.1, §3.1–3.3)*

Hiley begins from Grassmann's distinction between **form** and **magnitude** (§1): modern physics overweights magnitude in a fixed coordinate box, whereas algebraic process begins with **distinctions** $[P_1 P_2]$ (oriented extensives linking distinguishable poles of an indivisible process) and their partial, associative composition — a **Brandt groupoid** (§3.1):

$$[s_a \xrightarrow{a} t_a] \bullet [s_b \xrightarrow{b} t_b] = [s_a \xrightarrow{ab} t_b] \quad \text{iff } t_a = s_b$$

Two consequences reshape engine ontology:

1. **Idempotents as Dynamic Invariants (§1, §2.1):** A region that continually transforms into itself satisfies $[PP] \bullet [PP] = [PP]$ ($\varepsilon^2 = \varepsilon$). Points, walls, rooms, active sets, support masks, and observers are *not* passive atoms in a container; they are **stable idempotent patterns** within ongoing flux.
2. **Two-Sided Distinctions (§3.2–3.3):** Following Kauffman's calculus of distinctions $[A, B]$ (marking an *inside* $A$ and an *outside* $B$ across a boundary), Hiley constructs the algebraic annihilation/creation operators $a, a^\dagger$ and minimal-left-ideal spinors $\psi_{L1} = aa^\dagger + a^\dagger$, $\psi_{L2} = a^\dagger a + a$ acting on $[A, B]$:
   $$\psi_{L1} * [A, B] = [A, A], \qquad \psi_{L2} * [A, B] = [B, B]$$
   **Engine consequence:** A boundary cell cut by a thin wall is *never* one isotropic scalar voxel. It is an algebraic two-sided distinction $[A, B]$ whose two half-spaces remain decoupled whenever the boundary operator is opaque, eliminating thin-wall light leaks by construction.

### 2.2 Field–Region Duality and the Contact Matrix $C_{ij}$
*(Bohm & Hiley, The Undivided Universe, §15.10, pp. 374–378, eqs. 15.21–15.25)*

To move beyond dimensionless points, Bohm and Hiley define **p-sets** — pairings of a field configuration $\phi^p$ with an extended region $R_i$:

$$e_i^p = \int_{R_i} \phi^p = \int_{R_i'} \phi^{p'}$$

invariant under dual transformations of fields ($e_i^p = \alpha_i^j e_j'^p$) and regions ($e_i^p = e_i'^q \beta_q^p$). Their conclusion (p. 376) is the exact mathematical foundation of Dzog v2:

> *"There is a complete symmetry between the implicate order as applied to fields and the implicate order applied to regions... Indeed from this symmetry it becomes clear that there is ultimately no distinction between the fields and space-time itself. Each is a dual description of the other. Physical quantities will then be invariants which can be interpreted as relations between fields or between regions."*

Locality itself is not assumed as a Cartesian grid; it is expressed by a **contact matrix** $C_{ij}$ (pp. 376–378) encoding which regions directly couple. Where $C_{ij}$ is sparse and locally connected, ordinary explicate geometry emerges; where $C_{ij}$ connects distant regions (e.g., open doorways, portals, unobstructed lines of sight across free space, or multi-scale coarse aggregates), non-local constraints act across the whole at once.

**Engine consequence:** Geometry (regions $R_i$ and boundary contact $C_{ij}$) and Light/Matter (fields $\phi^p$) are dual faces of **one structure**. Mutating a boundary mutates $C_{ij}$; no secondary lighting-support sync exists.

### 2.3 Light-Cone Geometry and the Clifford Density Element $\hat{\rho}$
*(Hiley, arXiv:1211.2107, §2.2, §4.4–4.6, §5.1–5.2, §7.1–7.3)*

Hiley shows that orthogonal Clifford algebras ($C_{0,2}$, $C_{1,1}$, Pauli $C_{3,0}$, Dirac $C_{3,1}$, Conformal $C_{2,4}$) do not require an *a priori* vector space — nor quantum mechanics! Rather, **classical light-cone geometry emerges directly from the algebra**:

1. **Minimal Ideals Generate Light Rays (§4.4, eq. 4.4):** Given a primitive idempotent $\varepsilon = \frac{1}{2}(1 + e_3)$ in $C_{3,0}$ and an even multivector $\psi_L = g_0 + g_1 e_{23} + g_2 e_{31} + g_3 e_{12}$, the **Clifford density element**
   $$\hat{\rho} = \Psi_L \Psi_R = \psi_L \varepsilon \tilde{\psi}_L = v_0 + v_1 e_1 + v_2 e_2 + v_3 e_3$$
   satisfies $v_0^2 = v_1^2 + v_2^2 + v_3^2$ (the Hopf map) — a **null light ray**!
2. **Bilinear Invariants by Grade (§7.1–7.2):** Any physical observable is extracted cleanly by the Clifford trace $\langle B \rangle = \operatorname{tr}(B \hat{\rho})$, decomposing state by geometric grade:
   - $\operatorname{tr}(1 \hat{\rho}) \to$ **scalar** (energy density / fluence $L_0$)
   - $\operatorname{tr}(e_j \hat{\rho}) \to$ **vector** (directional flux / Poynting vector $\mathbf{J}$, oriented plane normal)
   - $\operatorname{tr}(e_{ij} \hat{\rho}) \to$ **bivector** (angular concentration / plane of incidence / rotation generator / vorticity / curvature)
3. **Conformal Light-Cone Links (§5.1, eq. 5.6):** Lifting to the conformal Clifford algebra $C_{2,4}$ produces the **bi-twistor** relating light cones at two separated points via $U(\Delta x) = 1 - \Delta x^\mu P_\mu$. In 3D Euclidean graphics, this is the exact algebraic kinship between **PGA $Cl(3,0,1)$** (where points, planes, Plücker light rays, and rigid motors live together) and **CGA $Cl(4,1)$** (where spheres, cones, and conformal light bundles live together).
4. **Shadow Manifolds (§5.2, Fig. 7):** Choosing an observer idempotent $\varepsilon' = g \varepsilon g^{-1}$ projects an explicate "shadow manifold" $\eta_i$ from the underlying algebraic whole $E$. Multiple observers are conjugate idempotents projecting one world, not multiple worlds.

### 2.4 Left & Right Dirac Connections: Conservation and Form from One Operator
*(Hiley, arXiv:1211.2107, §6.1–6.2, eqs. 6.1–6.3; The Undivided Universe, §11.2–11.7, §15.11)*

With left and right Dirac operators $\vec{D} = \sum e_j \partial_{x_j}$ and $\overleftarrow{D} = \sum \partial_{x_j} e_j$ acting on $\hat{\rho} = \Psi_L \Psi_R$, Hiley derives **two universal dynamical equations** from one Hamiltonian/transport operator $H$:

$$i \partial_t \hat{\rho} = [H, \hat{\rho}]_- \qquad \text{(Commutator: Flux Conservation / Liouville)}$$
$$i[(\partial_t \Psi_L)\Psi_R - \Psi_L(\partial_t \Psi_R)] = [H, \hat{\rho}]_+ \qquad \text{(Anticommutator: Eikonal / Hamilton–Jacobi + Form } Q\text{)}$$

In the polar decomposition $\Psi = R e^{e S}$:
- The **commutator** gives the continuity / flux-conservation law: $\partial_t P + \nabla \cdot (P \nabla S / m) = 0$.
- The **anticommutator** gives the Hamilton–Jacobi / eikonal law with the **degree-0 form potential**: $\partial_t S + (\nabla S)^2 / 2m + Q + V = 0$, where $Q = -\nabla^2 R / (2mR)$ is strictly invariant under $R \to cR$ (**form, not magnitude**).

**The Optical–Geometric Payoff:** Apply the exact same polar split $u = R e^{i k_0 S}$ to scalar/vector wave optics ($\nabla^2 u + k_0^2 n(x)^2 u = 0$):
- **Commutator (flux conservation):** $\nabla \cdot (R^2 \nabla S) = 0$. Integrating along a ray tube yields $I_{\text{recv}} = I_{\text{entry}} \cdot |\det D\Phi|^{-1}$ — **caustic focusing IS flux conservation**, not a separate subsystem!
- **Anticommutator (optical eikonal + diffraction form):** $(\nabla S)^2 = n(x)^2 + \frac{1}{k_0^2} \frac{\nabla^2 R}{R}$. In the classical limit ($k_0 \to \infty$), this yields Snell's law, dispersion $n(\lambda)$, and curved atmospheric rays; near a caustic fold where classical $1/J \to \infty$, the optical form term $Q_{\text{opt}}$ naturally regularizes the singularity!

And as Bohm & Hiley prove in *The Undivided Universe* (§11.2–11.7), **bosonic light cannot be consistently modeled as point-like billiard-ball photons** — its fundamental ontology is a **continuous field**, with ray-like packets emerging in the high-coherence classical limit (§11.6). That is why path tracing billions of stochastic point photons is conceptually backward for a real-time world simulator: **light should be evolved as a coherent directional field on the region complex.**

### 2.5 Symplectic Phase Space and Time as a Moment
*(Hiley, arXiv:1211.2107, §4.1, §8.1–8.2)*

1. **Symplectic Complementarity (§8):** In the Weyl/symplectic algebra $UV = \omega VU$, position idempotents $\epsilon_j$ and momentum/direction idempotents $\epsilon'_j$ are linked by a finite Fourier transform $Z$: every spatial region enfolds all directions, and every direction enfolds all space. **Engine consequence:** A spatial-only GI grid (v1's `gi_tex`) collapses momentum space and breaks directional lighting; a ray-only path tracer collapses spatial coherence and pays noisy Monte Carlo variance. The true light field lives in **phase space $(R_i, \omega)$** with **hierarchical space–angle duality** (fine spatial / coarse angular near surfaces; coarse spatial / fine angular across distance)!
2. **Time as a Moment / Duron (§4.1):** An instantaneous frame ($t_2 - t_1 \to 0$) is a measure-zero abstraction that loses structural becoming. Following Feynman's past/future intersection $|\psi(R')\rangle\langle\psi(R'')|$ and Stuart Kauffman's *adjacent possible*, an evolving world requires **both** a trace of the past (enfolded relaxation memory on the support) **and** structured counterfactual futures (branchable `ActiveSet` rollouts from a shared present).

---

## 3. Dzog Engine v2 Architecture: The Undivided Field–Region Complex

Dzog v2 collapses v1's split geometry/lighting machinery into **one algebraic substrate** with three clean layers:

```mermaid
flowchart LR
    subgraph PRE["1. Undivided Pre-Space (One State)"]
        HC["HolonComplex<br/>Hierarchical Regions R_i (mip 0..L)<br/>+ PGA Boundary Plane P_i<br/>+ Two-Sided Distinction [A,B]<br/>+ Contact-Horizon Algebra C_ij"]
        MAT["One MaterialSection<br/>Constitutive + Optical +<br/>Micro-Form + Relaxation Tau"]
        MEM["Enfolded Memory<br/>Sparse Residuals<br/>(Heat, Wetness, Fuel, Stress, Damage)"]
        PROV["One Provenance Lattice<br/>Observed > Dynamic > Inferred ><br/>Predicted > Stale > Unknown"]
    end

    subgraph DYN["2. Dual Dynamical Operators (One Clock, One Step)"]
        COMM["Commutator Transport [H, rho]_-<br/>- Clifford Radiance Cascade (Light)<br/>- Hodge/ROM Portal Acoustics<br/>- Continuum Flux (GPE/MPM/Shell)<br/>- Residual Diffusion"]
        ANTI["Anticommutator Form [H, rho]_+<br/>- Optical Eikonal / Snell / Caustics<br/>- Degree-0 Form (Strain/Crack/Plume)<br/>- Coherence Blending kappa<br/>- Brandt Event Groupoid Transitions"]
    end

    subgraph OBS["3. Observer Shadow Manifolds (FieldView Projections)"]
        V1["Player Camera (1080p60)<br/>Visibility Id + O(1) Clifford Resolve"]
        V2["Split-Screen / Network Peer<br/>(Conjugate Idempotent g e g^-1)"]
        V3["Bot / AI Counterfactual Rollout<br/>(CoW ActiveSet Branch)"]
    end

    PRE <--> DYN
    DYN --> OBS
```

### 3.1 The `HolonComplex`: Unifying Geometry, Support, and Media

In v2, there are **no separate arrays** for `Panel`, `Capsule`, `Sphere`, `support_tex`, `scatter_support`, `optics_tex`, or `gi_aperture_tex`. Everything — static observed levels (Rheo bundles, Quake 2 BSPs, outdoor terrain), dynamic cloth/wood/brick sections, glass lenses, water pools, fog banks, fire plumes, and open air — projects into **one sparse hierarchical tree of Regions (`HolonRegion`)** in the one floating-origin PGA `FieldFrame`:

- **Leaf Level ($\ell = 0$, Observed & Dynamic Authority):**
  - Observed triangles/surfels and dynamic shell/bulk meshes live as **leaf boundary clusters** attached to fine `HolonRegion` bricks (e.g., $4^3$ or $8^3$ cells per active brick, $d_z = 0$ slice for 2D!).
  - Exact primary visibility still resolves directly against the leaf geometry (preserving **0 px observed parity** with v1's `demo3d --fixture` and 2D pixel-art exactness!).
- **Hierarchical Levels ($\ell = 1 \dots L$, Algebraic Renormalization):**
  - Every parent `HolonRegion` is an **idempotent aggregation** of its $2^3$ (or $2^2$ in 2D) child regions, computed bottom-up on GPU **only for dirty bricks** when geometry moves, tears, fractures, or streams in.
  - Because every level stores the **same algebraic record** (`HolonRegion`), light transport, shadow cone queries, volumetric integration, acoustic portals, and collision broadphase all query **the exact same tree**!

#### Concrete GPU Record: `HolonRegion` (64 bytes = 1 GPU cache line)

```wgsl
/// One undivided space-matter-optics region in the HolonComplex.
/// Identical layout across all mip levels (0 = finest brick, L = world/page coarse)
/// and both 2D (d_z = 0 section) and 3D.
struct HolonRegion {
    // --- Orthogonal / Structural Distinction (PGA Cl(3,0,1)) ---
    // Dominant boundary plane P = (nx, ny, nz, d) in region-local frame.
    // |P.xyz| = 0 in pure free space or isotropic participating medium;
    // |P.xyz| = 1 on an oriented surface/shell/portal distinction.
    boundary_plane: vec4<f32>,

    // --- Two-Sided Distinction [A, B] & Media Impedance ---
    // x: occupancy/opacity alpha in [0, 1] (0 = open aperture, 1 = closed wall)
    // y: coherence kappa in [0, 1] (1 = sharp solid/glass boundary, 0 = diffuse medium/plume)
    // z: curvature / roughness form (mean curvature signed, or microfacet roughness)
    // w: optical thickness / aperture transmission T_AB in [0, 1] across the plane
    distinction: vec4<f32>,

    // --- Optical Extinction & Scattering (Beer-Lambert + Albedo) ---
    // rgb: packed linear spectral extinction sigma_t (1/m) or surface albedo * alpha
    // a:   IOR offset (n - 1.0) + dispersion slope packed, or metallic factor
    optics_ab: vec4<f16>,       // 8 bytes: Side A (+P) albedo/extinction & IOR/metallic
    optics_ba: vec4<f16>,       // 8 bytes: Side B (-P) albedo/extinction (two-sided cloth/walls!)

    // --- Emission & Provenance / Material / Contact Links ---
    // rgb: self-emission radiance (bulbs, fire cells, muzzle flashes, sky boundary)
    // a:   emission radius / cone sharpness
    emission: vec4<f16>,        // 8 bytes
    material_id: u32,           // Index into one MaterialSection table
    provenance_flags: u32,      // Low bits: Provenance lattice; high bits: dirty/sided/leaf flags
    leaf_or_child: u32,         // Child brick index (l > 0) or leaf primitive cluster (l = 0)
    memory_slot: u32,           // Sparse handle into EnfoldedMemory residuals (0 = ambient)
};
```

**One plane is the leaf distinction; a coarse region needs a plane set.** A region containing a corner, a wall plus a floor, or a thin wall with free space on both sides cannot be represented by one dominant plane. At levels $\ell \ge 1$, `boundary_plane` is the dominant plane and `leaf_or_child` indexes a small side table of **2–4 planes** with per-plane aperture/transmission, or a directional visibility function. The corner/wall-floor/thin-wall-in-one-brick test is a standing gate (V2.2). Without it, the thin-wall falsifier passes while corners smear.

**Why this 64-byte record dissolves S1, S3, and S5 in one stroke:**
- **Solid wall:** `|boundary_plane.xyz| = 1`, `alpha = 1`, `kappa = 1`, `T_AB = 0`. Two sides (`optics_ab`, `optics_ba`) can even have different materials (painted interior vs. exterior brick!) with **zero light leak across the plane**.
- **Thin cloth / torn banner:** `|boundary_plane.xyz| = 1`, `alpha = 1 - tear_fraction`, `T_AB = translucency`. When an arrow tears 3 links, the leaf updates `alpha` and `T_AB`, bottom-up aggregation propagates the aperture upward in 0.1 ms, and direct shadows, GI, shafts, and wind flow immediately pass through the exact hole!
- **Glass lens / water surface:** `|boundary_plane.xyz| = 1`, `kappa = 1`, `T_AB > 0`, `IOR > 1`, `optics` carries Beer–Lambert RGB absorption, `distinction.z` carries signed curvature!
- **Fog / mist / smoke / volumetric fire:** `|boundary_plane.xyz| = 0`, `kappa = 0`, `optics` carries scatter albedo & extinction $\sigma_t$, `emission` carries flame blackbody radiance derived from the heat/fuel memory residual!
- **Light bulb / torch / burning cell:** Simply a `HolonRegion` with `emission.rgb > 0`! **There is no separate `Light` registry and no `MAX_LIGHTS` cap.**
- **Doorway / Portal:** Simply a `HolonRegion` whose `alpha` smoothly transitions $1 \to 0$ (and `T_AB` $0 \to 1$) as the door opens! No separate `portals` AABB array, no `room_id` branch!

#### 3.1.1 The holon blueprint (2026-12-12)

A level generator emits a **holon blueprint**, not a mesh: a sparse list of
parts, each a nominal form (`ground`, `capsule`, `sphere`, `grass patch`,
`firefly swarm`, `light`) with one two-sided distinction, one material, one
provenance, and one memory slot. One projection pass produces exact leaves for
visibility, one `HolonRegion` per occupied support cell, the packed complex,
and the coarse GI support. A scatter is one part and many leaves — a grass
patch or a firefly swarm — so authoring stays compact while the leaf table
stays bounded.

The forest is the first shot (`rheo-dzog-render/src/blueprint.rs`,
`run_forest`): **24 parts → 3,205 regions → 945 capsules, 89 spheres, 15
lights, 300 fireflies**; **353,392 B** packed complex; **3,031** blocked
support cells. `out/1049_forest.mp4` is **8 s, 1280×720, 24 fps, no text**;
**p50 20.44 ms / p95 23.14 ms**. The holon support and the triangle
voxelization render identically at this scale (`DEMO3D_FOREST_SUPPORT=scene`
A/B), so the GI support is now a projection of the complex, not a second
voxel authority.

The tree is one `HolonForm::Tree` part: a curved trunk, two branch levels, a
crown clump, and leaf clumps at the tips. The projector expands it into tapered
capsules with a small smooth-union blend and bark relief, plus small foliage
spheres. That removed the flat "trunk + two branches + three blobs" look
without changing the renderer. The leaf vocabulary is still capsules and
spheres, so the result is stylized; richer leaf cards, bark micro-form, and a
terrain ground part are the next geometry rungs, not a claim already earned.

The claim earned is narrow: one blueprint drove leaves, regions, support, and
emitters, and the measured frame cost did not regress. The complex has no
emission or optics fields yet, so fireflies remain `RoomLight` plus billboard
projections; curved-form plane sets and a per-pixel complex resolve are the
next structural rungs.

#### 3.1.2 Inferred geometry in the observed carrier (2026-12-12)

A video seed now carries two datums: `floor` is the observed floor in the
player/density frame, `floor_scene` the authored scene floor. The player shifts
every scene projection by `floor - floor_scene`; extending the room bounds does
not move the datum. On film-run the measured floor is **-1.335 m** (walk
-1.33), the scene camera lands inside the density, and observed-pose parity is
**0.0000 MAE / 1.000000 NCC**.

The inferred pavilion is projected into the observed mesh carrier, not a
second scene: `DMESH4` appends one provenance byte per triangle (0 observed,
1 inferred). Inferred triangles carry baked vertex colour and the shader skips
the witness warp for page `0xFFFFFFFD`. `RoomOptions.no_shell` opens the
pavilion so an extension is not sealed in a brick room box. The extension
renders in the no-appearance/scene-only control (posts, benches, roof, floor).
The gbuffer visibility id is now read back with depth
(`observed_hits_with_ids`) and an inferred DMESH4 hit (`p2.w = -3`) is made
non-finite so `project_field_observed` skips it. The mask alone does not make
the inferred mesh the visible carrier: the default player still draws observed
surfels/dense appearance outside the observed field, so the court pose reads
as observed dots/smear. A second mask reads the base provenance target's page
state and skips observed appearance on base/outside (3/4); a third writes an
explicit carrier id in provenance.w (1 observed, 2 scene, 4 inferred). Both
keep observed parity **0.0**, but the court is unchanged because the base
render is still the observed field: scene panels never become the base. The
next gate is a base carrier switch/two-target split or a holon-native inferred
carrier, not another post-mask. A `RHEO_BASE_SCENE` flag beyond the density far
end sets `scene.observed=None`, but the renderer retains its observed
field/page state; the court still shows observed dots. The scene base needs a
second renderer/target, not a scene flag. A depth-first test showed
`evidence/mesh` is a depth/appearance proxy, not the visible base: with the
observed field, density, and appearance off, the court is empty sky/ground;
scene panels/capsules are the visible base. DepthPro2 metric depth (16 film-run
views, 1080p, 1.2–3.8 m) is the constraint for fitting the pavilion family to
scene sections. Observed appearance stays on the registered-pose page; a novel
pose is the fitted form, never an observed page promoted to inference.
The mesh carrier remains a diagnostic. The depth-first fit now closes the
loop: `scripts/depth_scene_fit.py` backprojects the 16 DepthPro2 views (the
evidence scale and Y-down sign were measured and corrected), giving floor
**y −1.365, rms 0.022**, wall **x 1.475, rms 0.121**, roof **y 2.288, rms
0.203**, and column seeds. `pavilion_pga.rs` proves the bay is a `Pga3` motor
orbit: the floor/wall meet is the colonnade line, a post is a `Line3`, one
translator makes the next bay, and four bays plus the inverse close the loop.
`pavilion_scene_fit.py` emits the scene base (15 panels, 85 capsules, 9 lights);
the frame audit passes, observed parity remains 0.0, and the scene-only
observed/court stills show the pavilion and courtyard. The P3 walk is **36.0 m**
(809 cells, 567 walkable, 2 apertures, clearance 0.50, return true). The
observed-appearance CPU projector is the per-pixel sink (1280x720 ~112 s,
640x360 ~35 s; 98% CPU, GPU idle); on the scene base it is disabled at novel
poses, so the fitted surface is the visible carrier.

The material atlas is an observed appearance, not a fitted form. Sampling it at
level 0 on inferred panels made the wall and floor shimmer under camera motion;
the atlas now uploads a per-tile mip chain and the shader takes an analytic LOD,
but the measured residual is magnification of the atlas content, not
minification. Inferred panels therefore carry **form geometry** (siding laps,
battens, path curbs) and the observed atlas is off. A 1 mm camera orbit over 30
frames reduced the >16 temporal range from **5872** to **3422** pixels and
removed the broad wall/floor bands; the residue is thin edges on siding and
posts. Ten consecutive wall frames show smooth lines.

Frame cost is measured as render + copy + readback, separate from PNG/IO:
**720p p95 10.82 ms**, **1080p p95 18.44 ms**. The recorded-frame p95 is
49.47 / 113.82 ms, dominated by PNG save. The 24 fps output budget is met at
1080p; the 16.7 ms interactive target is 1.7 ms over at 1080p.

#### 3.1.3 The Implicate Seed and Contact-Matrix Unfoldment (2026-12-13)

The free-roam substrate is not a depthmap warp and not a hand-authored
primitive list. It is an **unfoldment of an enfolded seed**, following Hiley's
p-sets and contact matrix ($C_{ij}$) rather than a Cartesian object graph.

**Enfoldment.** From the source video, its range images, normals and materials,
the enfolder computes, at several scales:

- the p-set $e_i^c = \int_{R_i}\phi_c\,d\mu$ of every occupied region;
- the boundary plane $P_i$ (weighted PCA, up to four planes per coarse region);
- the contact matrix $C_{ij} = \tau_{ij}\exp(-\|x_i-x_j\|^2/2\sigma^2)$;
- the recurrent PGA motors $M_{ij}$ ($P_j = M_{ij}P_i\widetilde{M}_{ij}$);
- four distinction channels: geometry $H_g$, material $H_m$, aperture $H_a$,
  and scale $H_s$.

The result is the **Implicate Seed** $\mathcal{S}$: sparse p-set atoms, a motor
histogram per scale, subdivision conditionals, a continuous appearance field,
and provenance. The seed stores no view-dependent depthmap and no pixels. It is
a compressed set of invariants, not a scene.

**Unfoldment.** For a world brick $b$, $U(\mathcal{S}, b, \partial\mathcal{W})$
runs coarse-to-fine. Breadth extends a frontier by motor candidates and accepts
an extension only when it lowers the whole-consistency energy
$\sum w_{ij}(C_{ij}-\hat C_{ij})^2 + \lambda_e\sum\|e_i-\hat e_i\|^2 + \dots$
and keeps the contact matrix locally connected (at most six face neighbours).
Depth subdivides each coarse region into its $2^3$ children conditioned on the
parent heat signature and contact wedge: planar geometry for high $H_g$, a
branching field for high $H_s$, an aperture or transmissive plane for high
$H_a$. The output is one `HolonComplex` plus neutral `FormSpec`s; the renderer
maps them to `HolonForm` and the one blueprint. The observer does not branch on
producer type — only on geometry, appearance relation and provenance.

**Forms carrier and the scene-completion constraint (2026-12-14).** The seed's
global `FormSpec`s now project to the `DMESH4` carrier: **103 forms -> 824
vertices / 412 triangles** (156 observed, 256 inferred), material colour and
per-triangle provenance, with **355 rheo-dzog tests**. The raw projection is a
**negative**: floating plane shards and points, no floor/wall/ceiling contact,
and the observed page floats. The carrier is not the world. **Frame
registration + global floor/wall/ceiling completion as one contact relation**
must precede the room; the pavilion template and the Q2 panel scene are
diagnostics, not the free-roam projection. Water is the `H_a`/`H_m` relation
of the seed, not a hand-authored pattern-5 panel.

**Complete-room law (2026-12-14).** `complete_room` adds the floor, ceiling
and four walls as inferred regions in the one Holon complex before form
aggregation; the registered 981 brick is **11,300 regions / 11 panels** and
the contacts are derived from the same support. The room-centre render is
still a **negative** (`out/1158` removed): a grey void and a floating observed
fragment; Rheo finds no projected one-contact relation. The completion is in
the complex, but the **HolonForm/contact projection** — inferred surfaces with
contact AO/bevel, observed pages only on observed geometry — is the missing
renderer law. A panel merge cannot substitute for it.

**Measured registered-scene negative (2026-12-14).** The 981 seed registers to
the fitted scene with frame `[0,1.51,0] -> [0.16,1.60,-0.81]`; the brick holds
**3,247 regions** and the scene command's panel merge yields **8 panels**. The
room-centre render is still a **negative** (`out/1158` removed): a dark void,
one floating photoreal fragment with page speckle, and a pale floor strip.
Rheo: "one contact relation: Not visible; fragment is isolated." The
panel-level merge is not the contact relation. The floor/wall/ceiling regions
must be added to the **Holon complex** of the registered seed brick, with the
contacts derived, before the `FormSpec`/`HolonForm` projection. The template
room is a registration datum, not the world.

**Holdout gate (measured).** On the 16-view film bundle, even views enfold (8)
and odd views audit (8): raw held-out cell coverage **0.8996**
(24,390/27,112); coverage restricted to the held-out cells inside the seed
views' observed envelope is **0.9964** (13,732/13,781) PASS, and contact-sign
agreement is **1.0000** (347,891/347,891) PASS, plane RMS **0.0895 m**. The 10%
raw gap is disocclusion, not a seed miss: those cells are seen only by the
holdout. The even-view seed is **1.9 MB**; the full 16-view seed is **5.90 MB**
at 0.25 m against the 6 MB gate. Negative controls now fail structural gates. A single-scale seed degrades
envelope coverage to **0.9469** (FAIL). Flat heat at the matched 23,890-atom
budget still covers **0.9972**, but loses the **high-curvature detail gate**:
baseline covers **0.8826** of the top-decile geometry-heat held-out samples
with a scale-0 atom within one cell at plane RMS **0.0778 m**, flat heat only
**0.8619 / 0.0805 m** — a differential **FAIL** for the control. Shuffled
motors leave the atoms identical but fragment the inferred extension: brick
[0,0,−1] **374 inferred / 225 forms** vs **436 / 211**, observed regions equal
(+16.6% inferred, −6.2% forms), so the **inferred-extension gate FAILs** the
control. The atom gate is motor-blind by construction; the motor control is a
separate unfoldment gate. `dzog-gen --unfold-scene --seed` validates a raw
unbound seed's `source_digest` against the observation evidence and accepts
`--observed-only` (observed carriers only, config-persisted for player
reconstruction); `seed audit --json` reports signed matched-vs-control margins
beside the frozen detail gate. Shuffled motors and flat heat are retained as
named controls; the production frame now consumes them load-bearingly
(2026-12-17 G4 progress): `derive_seed_frame` and periodic continuation scale
the median motor pitch by `motor_closure_coherence` (motors grouped by
`(scale, weight)`: aligned half-space or balanced reciprocal groups close at
1; mixed direction groups use `1 - 4 d (1 - d)`), and
`seed_heat_measured` requires a non-zero heat channel or the pitch clamps to
`3.0`. On Q2 the raw matched seed keeps canonical closure `f83ff806…`, route
`1c47f19f…`, 128011 regions / 3515 forms / wall thickness `.3745`; shuffled
motors change closure to `ee5c8da1…`, route `3e1d2c6a…`, 130156 regions /
3575 forms / thickness `.34`; flat heat changes closure to `67b5bc9f…`,
route `9505d79b…`, 115169 regions / 3339 forms / thickness `.34`.
**G4 control wiring (2026-12-17).** `scripts/seed_controls.py` creates the
shuffled-motor, flat-heat, single-scale and observed-only control bundles and
the shared manifest with frozen margins (`heldout 0.01`, `intervention 0.5`);
the held-out gate measures matched Q2 `q2_console` gap `0.6087` against
control gaps `0.6340` (`+0.0253`), `0.6316` (`+0.0228`), `0.6258` (`+0.0171`)
and `0.6942` (`+0.0855`), rejecting every control by the frozen held-out
margin; `source_fidelity_gate.py` carries the same check (48/48). The residual
gate keeps frozen `CONTROL_MAX_FRACTION=0.95` with shuffled-fit fractions
`0.797`/`0.941`, swap `0.799`/`0.681` and the observed-only/inferred guard.
The intervention gate runs the same seed controls beside matched lamp response
`3.889` (shuffled `5.692`, flat `6.331`, single-scale `4.390`, observed-only
`0.304` failing the minimum response), all diverging by frozen `0.5` with
repeat/one-field identity; `docs/gates.json` records `G4.seed_controls` and the
ledger remains open only on ontology witnesses and unavailable observed
counterfactuals.

**Generalization (measured).** The same law runs on the 96-view Q2 game bundle
with no code change: even views give **76,125 atoms / 5.9 MB**; the odd-view
audit gives envelope coverage **1.0000** and contact-sign **0.9890**; a 64^3
brick at 0.25 m unfolds **12,009 regions / 525 forms / 29,290 contacts** and
reruns byte-identically. No film/game token appears in the seed or unfoldment
code.

**Continuous Contact-Matrix Continuation (2026-12-14).** `dzog-gen --unfold-scene`
preserves the observed leaf (`evidence/mesh`) as the observed carrier at the
first certified view and unfolds a **coplanar architectural continuation** of
the same `HolonComplex` (`unfold_planar_continuation`, 0.125 m cells,
160x96x160 support). The **generated Holon world is the default primary
start surface** (`RHEO_OBSERVED_START=1` restores the capture carrier as a
diagnostic); the observed leaf is fit evidence and valid observed-world
radiance only, never observer weapon/HUD geometry (observer domain). The
per-seed fitted parameters auto-load from `<bundle stem>.fit.json` /
`RHEO_ARCH_FIT`; the iterative residual solver (`scripts/fit_q2_start.py`)
coordinate-descents seed-derived architecture and lighting parameters against
the masked source frame. Fitted pure-Holon start baseline
(`out/q2_tech_demo/06_generated_holon_start_baseline.png`) reaches
masked-world MAE 37.07. The cell complex is the support/AO/GI projection only:
its cell-clipped planes are no longer the visible boundary. `dzog-play`
derives **exact continuous architecture triangles**
(`planar_architecture_triangles`, roles: corridor wall, ceiling, floor,
facade panel, stone, beam, portal frame, lamp) from the same seed-derived
frame over a wide halo (12 bays beyond the support window). Walls with
trapezoidal portals, frames, cross luminaires, slatted panels, stone piers,
beams and floor/ceiling strips are emitted as exact planar convex quads
triangulated into hardware-rasterized triangles with straight edges at any
resolution. Facade slat panels are real tilted louver blades (0.19 m pitch, 82% blade
coverage, 0.02 to 0.152 m depth, dark recessed backing) rather than flat
striped quads, and corridor side walls are solid. They form the inferred
tail of the observed triangle carrier
(role handle encoded in `normal.w = -(4100+role)`, inferred page marker,
two-sided winding); the visibility pass draws only the observed leaf when
`gi.w = 0` and only the architecture tail when `gi.w = 1`. The direct Holon
DDA is disabled while the exact carrier is active (`HolonParams.arch.x`), so
it remains the support/AO/GI authority without stair-stepping the image. The
same `q2_role_reflectance` material law supplies both projections from the
seed material essence; fine texture bands are distance-band-limited to avoid
crawling. On the exact architecture carrier that law is pure **reflectance**
(seed albedo, contact AO, per-role roughness/metallic from the seed Holon
material record encoded in the arch triangle UVs), and the renderer's one
`shade()` transport lights it: fitted ambient fill, physical point lights
derived from the emissive cross-luminaire triangles (offset into the corridor
and nearest-selected to the active set), sun/sky flux, and the GI field.
Sky visibility for exact architecture is evaluated analytically from the
same metric frame (enclosed ceilinged corridor parity bays vs open courtyard
bays), not from the coarse point-support occupancy lattice, so interior
corridor bays do not leak sky. Emission remains the lamp role's own record;
the same light and material are one Holon essence. A first analytic bounce
term (`q2_arch_bounce`) re-emits lamp flux from the corridor metric frame
and material record, weighted toward walls/ceiling and away from the floor
source, with a second floor-to-ceiling term; crisp contact-crease AO seams
darken floor/wall/ceiling junctions. Aerial perspective is in-scatter
radiance along the view path (not albedo tint), and the displayed sky
backdrop gain is decoupled from the surface sky flux (`sky_visual_gain`).
Floor reflectance is desaturated toward source beige with symmetric
pixel-footprint analytic grout anti-aliasing; courtyard vertical sky
visibility is raised so open-bay walls receive the sky measure. Contact AO
uses a narrow crease term with a 0.18 floor so floor seams read without going
to black; wall/ceiling corner floors are lifted (0.32/0.44) and facade above
the corridor ceiling is excluded from ceiling-corner AO. Gate closure (2026-12-15): observed-start masked-world MAE 1.97 and
Rheo-confirmed clean observed frame; exact architecture shared-edge seam gap
9e-6 m vs 1.2116 m mean panel-edge control; full lib suites green and
`/mnt/storage/opencode` at 6.2 GB. A 10 s 720p showcase
(`out/1157_q2_infinite_world.mp4`) records the generated
corridor start with ±45° free-look, a 10 m walk through the doorway into the
courtyard, and the >200 m seeded extension. The hall above the louver bank is
a dressed-stone dentil frieze, and facade
panels rotate three geometric styles by deterministic bay/panel hash
(tilted horizontal louver banks, deep vertical fin banks, and stone inset
panels with dark vent slots), each set in a deep beam frame reveal with
varied pitch, weather gaps and patina; courtyard sky visibility
grades with height and a sky-bounce fill reaches facing walls. Floor tile
grout uses screen-derivative (`fwidth`) anisotropic anti-aliasing. Full field-solved GI bounce from
these architecture lights is still to be added. Architecture triangles are regenerated on every stream slide from
the certified progression frame, and the observed->inferred handoff is the
two-frame cross-fade. The continuation frame is derived from the seed alone:
the certified start camera forward gives the progression axis; floor/ceiling
atom modes give the vertical bounds; horizontal motor lengths give the repeat
bay pitch; the seed's material palette gives floor, dark corridor, warm stone,
facade-panel, beam and amber-lamp materials; and the seed's harmonic
appearance bands set each inferred cell's distinction around its material
base. Corridor and courtyard bays alternate by parity along the progression
axis: covered dark ribbed corridors with trapezoidal portal walls and amber
lamps alternate with open courtyard bays carrying a taller dressed-stone
facade with three tall warm slatted panels, a beam, a central walkable door,
and open sky. The corridor face and courtyard face of each bay boundary are
separate offset contact planes (0.5 m structural wall, 0.25 m either side)
so each face owns one material role instead of two roles overwriting cells on
a diagonal wall. Inferred regions carry their architectural role in the
Holon region's `memory_slot` field (`header.counts.w`), which the renderer
uses to select the Q2 material law (floor tile, corridor ribbed wall/coffered
ceiling, slatted facade panels, dressed stone, beam, ribbed portal frame,
amber luminaire) while keeping the seed material's chromaticity and harmonic
tint. Observed atom cells overlapping stamped architecture are superseded by
role-tagged Inferred regions; the observed evidence stays in the leaf mesh
and on the observed provenance channel, never relabelled. The renderer's
`gi.z` flag tells the direct Holon trace that a role-tagged pack is an
architecture complex and skips leftover observed atom cells; `gi.w` hides the
observed leaf once the walker leaves the near-view pocket. The handoff is one
shared state (`ObservedHandoff`): at the measured observed envelope (minimum
0.50 m, or 0.001 m for a flat-depth capture, or immediately under the explicit
inferred-start diagnostic) the observed leaf is hidden, display identity is
off, and observed witness/depth slots are withheld. Over the final 0.30 m
before the boundary the aligned observed and inferred carriers cross-dissolve
using the inferred carrier's calibrated exposure and the observed-start-room
material grounding; the transition value is emitted per frame in the
`handoff` trace event and recorded in the run manifest. When the distance
transition ends in fewer than four frames (including a fast planar walk that
skips the band), the recorded loop continues from the observed weight already
shown (`1 - previous_transition`) scaled by four steps 0.75/0.5/0.25/0.0; a
strongly planar sheet capture (robust depth spread <= 0.05) uses twelve
shared-clock steps from 11/12 down by 1/12 to 0. For a strongly planar sheet
capture the observed leaf's planar boundaries are excluded from the Holon pack
support projection so the hidden observation plane cannot leave an invisible
wall across the inferred continuation. Inferred continuation
triangles inherit the observed-start room's wall/accent/floor/ceiling
material p-sets by role so remote whole-video regions cannot import an
unrelated palette into the immediate continuation; remote observed decal
carriers whose material p-set is outside the observed-start room are withheld
from the continuation (they belong to another structural place). Registered evidence
playback keeps observed traffic at recorded views; custom free-roam poses and
walk obey the distance handoff. Headless and the window adapter call the same
function; the window observed GPU/CPU passes and witness slots are gated by its
hidden flag. Floor and ceiling cell layers are kept single-role:
walls start from the next vertical cell row, their plane margin still reaching
the seam, so floor tiles never pick up wall-material patches; covered vs open
floor exposure lives in the continuously trilinearly-blended Holon
distinction, eliminating the stair-stepped bay seam. The portal lamps are
cross-shaped cells (Q2 luminaire silhouette) with amber emission and a
clustered light field.
The observed-leaf periodic mesh copy (`DZOG_LEAF_COPY`) is experimental and
off by default: its interior is TSDF shell blobs, rejected for walkthrough.
Role-tagged exact planes bypass PCA FormSpec regularization (`build_forms`
excludes them and the appearance pass does not snap them), preventing cell-
centre-fit planes from tilting diagonal walls. Contact AO is the plane-wedge relation `|P_i ∧ P_j|` (open
planes 1.0, corners down to 0.55); warm lamps also add a clustered inverse-
square received-light lift to the Holon distinction itself. A seed sky exists
only when measured region detail reports open-sky support (area-weighted
`BiomeRegionDetail.sky_openness > 0.01`); it is then scaled to cool hazy zenith /
warm pale horizon daylight. A closed interior keeps a zero-radiance sky
boundary (no invented daylight, sun or sky flux), so measured surface palettes
are not desaturated by a guessed outdoor dome. No game name or hand-authored
template enters the law; a second video uses the same code path. Seed `SeedAppearanceBand`s remain uploaded at `holon_bands` (binding 63)
and evaluated per pixel on inferred Holon hits. `MAX_HOLON_REGIONS` and
`MAX_HOLON_PLANES` are raised to 131,072 (renderer and stream window gate,
512-step DDA) so the 0.125 m unfolded window (82,959 regions / 2,191
FormSpecs on the Q2 seed) fits with headroom and portal/aperture edges step
at half the previous cell size.

**Infinity.** The GPU pack is a 48 m window ($192\times0.25$ m), not the world.
A macro brick is $64\Delta = 16$ m; the resident window is the centre brick plus
one halo. When the player crosses half a brick, the trailing slab is evicted and
the leading slab is unfolded from $\mathcal{S}$ and the shared face. Adjacent
bricks agree on the shared face because both evaluate the same face law from the
same world key. $U$ is a pure function of $(\mathcal{S}, b)$ with a
counter-based hash, so the infinite world is deterministic and reproducible.

**Infinite continuation and seam (2026-12-18).** The X3 stream window is a pure,
world-fixed projection $U(\mathcal{S}, \text{window})$ of 48 m ($192\times0.25$
m), slid in cell-aligned 8 m steps. `StreamWindow::advance` keeps the overlap
frontier $\partial W$ from the previous brick rebased into the new window and
measures it with `SeamReport` (sign-normalized, all planes per cell in world
coordinates, worst offset and normal angle), never by local plane offsets or
hash iteration. A slide never translates observed atoms (`seed_shift` is
cleared): observed evidence lives only at its true world position and never
upgrades to an inferred copy. Continuation comes from tiling the finite
region-complex plan with `toroidal_period_m`: every translated tile carries the
same seed contact/motor/aperture grammar, and the gap between tiles is bridged
by splice galleries cloned from the high-boundary room's materials, height,
aperture, floor and edge relation, joined by physical portal edges. Only tile 0
retains observed-node ownership; translated tiles and splices are labelled
`InferredClosure` and carry no observed pages. Neighbor tiles remain in the plan
graph for portal and interior-bounds consistency while emission outside the
window is skipped, so an active node's wall openings and details depend only on
its world key.
Plane deduplication compares canonical planes at the shared cell centre with a
1 mm tolerance (origin-invariant); feature carrier bounds use the fixed room
envelope $v_{\text{anchor}}\pm\text{pitch}$ rather than moving window bounds;
`BTreeSet` ordering removes nondeterministic `HashSet` iteration from observed
support planning; and decoration phase follows the stable `node.k` rather than
the tiled-id index. Measured on the Q2 bound seed: 7 windows (6 x 8 m slides =
48 m), 179,924 overlap cells, 0 mismatches, worst plane offset 7.6 um and
0.000598 rad, seam 0.000951 px / 0.001537 LSB against the pinned observed-depth
floor $\sigma_z=5.79$ mm and $F_{\text{accept}}=1.75$ LSB; leading and evicted
cells are positive on every slide; resident RSS is 83,024 KB constant after the
initial window (70,608 KB); window digests and FormSpec counts are identical on
repeat; seed contact-sign 0.998772, envelope 0.990029, plane RMS 0.121955 m.
Controls remain load-bearing: shuffled motors, flat heat and single-scale seeds
stay populated with zero mismatches and diverge from matched continuation by
3.59%, 5.97% and 3.12% in window-region response (frozen margin 1%);
observed-only emits 0 inferred cells and 0 inferred continuation. Gate:
`scripts/x3_stream_gate.py` (21/21 checks, report
`/mnt/storage/opencode/truth_closure/x3_stream.json`). The window adapter's
stream slide now uses the same world-fixed recentering law: it re-unfolds the
Holon window around the camera from the stored seed/options, rebuilds the
exact architecture carriers and the shared `FieldSupport`, rebases the one
process clock, and keeps camera/actor in world coordinates instead of shifting
stale scene/support/pack copies.

**Biome places (2026-12-18).** Whole-video biome observation no longer uses
coarse colour histograms or k-means. `observe_world_with_observer` assigns
frames, evidence views and lifted features to spatial places from the observer
camera pose track; planar captures without poses use a palette-invariant 8x8
spatial edge-orientation layout (`PLACE_STRUCTURE_TOLERANCE = 0.005`).
`dzog-gen` feeds one unified observer stream (evidence frames with masks and
pose/depth; scan frames only as the no-pose fallback). Spatial contacts carry
measured camera-transit `TransitionMotor`s and level delta, metric support
patches supply dihedral/level relations, and measured material p-sets are
deduplicated across places by form/albedo/roughness (Q2 18 places/39 materials,
Wolf 12/71, Raptor 2D 4/9). Gate `scripts/x5_biome_place_gate.py` passes 7/7;
the absent film clip is recorded as a named data requirement rather than a
silent pass.

**Why this is not Perlin / WFC / L-systems / splats.** A noise field has no
p-set, contact matrix, aperture or provenance; a heightmap is single-valued and
cannot hold a wall + floor + thin wall in one region; WFC needs a hand-authored
tile catalog where the seed has continuous PGA relations; an L-system is a
string rewriting, while here branching is one depth operator of one law; a splat
has no support cell, boundary plane or aperture and tears off-pose, which is
exactly the current failure. The generator is an inverse problem over the
observed contact algebra, and the refusal tests in `tasks.md` are the
falsifiers.

**Form projection.** The unfoldment's forms are not per-cell panels. A
deterministic global-plane RANSAC over the complex, followed by connected
component rectangles, reduces a 2,484-region brick to **40** oriented patches.
The window origin is explicit: a window is a view on the world, not a grid
corner. The remaining bridge is frame registration (evidence frame to fitted
scene) and global floor/wall/ceiling completion; per-plane slats alone do not
make a room.

**Frame registration and floor completion (2026-12-13).** The evidence frame
and the fitted scene frame are related by one PGA versor (`T·R`) built from the
first observed camera and the scene camera; the seed's atoms, planes, motors and
bounds all move through it. A separate coverage grid samples smooth surfaces
(the heat channels select detail, not coverage), and `complete_floor` adds an
inferred horizontal support under every observed column. The registered 981
scene measures **18,340 regions / 96 panels**, floor datum **-0.04** vs authored
**-1.33**, frame audit **PASS**, and a walk of **113.5 m / 19,184 walkable / 5
apertures / 0.25 m clearance, reached**. Rheo reports no swimming, tearing or
popping; the remaining defect is visual fragmentation (slab walls, abrupt
terminations, flat materials), which is the M3 appearance/connected-surface
work, not the registration.

**M3 connected surface and continuous appearance (2026-12-13).** The unfolded
complex now reconstructs a surface: a Gaussian-blended signed plane distance on
a narrow band around the p-set atoms, surface nets, largest-component filtering
and Laplacian smoothing. Vertex color is the same Gaussian blend of the material
p-sets, so appearance is continuous across the surface rather than a per-panel
mean. Completed wall/floor/ceiling forms are added as inferred atoms to close
gaps. Measured: **124,325 vertices / 181,846 triangles**, frame audit **PASS**,
walk **113.5 m / 19,184 walkable / 5 apertures**. Watertight completion now uses grayscale min/max closing, boundary-loop fill
and a shared-vertex double-sided shell: **0 boundary edges** on the registered
981 brick. World-space pages are baked per vertex by projecting back through
the registration versor, depth-testing OBSV/DNSV and taking a multi-view median
(**3,399 / 118,294 vertices sampled**); no DMESH4 UV is used. The DMESH4 loader
guard was also fixed — it rejected `DMESH4` before its own parser, so the mesh
had never been drawn. The remaining visual defect is the reconstructed shell
itself (inside-out/chaotic), not the page projection.

**Sliding-window chain (2026-12-14).** `stitch_windows` unfolds overlapping
bricks of the same pure `U(seed, brick)` into one complex. Planes are compared
in **world** coordinates, not their window-local offsets. Measured: 3 windows
at an 8 m step give **699 overlap cells, 0 mismatches**, 9,375 regions; the
stitched walk is **42.5 m / 6,163 walkable / 2 apertures**, frame audit
**PASS**, and Rheo reports no popping, tearing or module misalignment. The
prototype precomputes the chain into one 128-cell pack; `StreamWindow` now
advances the window at the current origin, and a 25-window three-axis sequence
(`[8, 4, -8]`) measures **300 m / 702 overlap cells / 0 mismatches**. The player now rebases the window: `RHEO_STREAM_STEP` shifts the scene, camera,
portals/terrain and Holon pack origin together, validates the leading slab with
`StreamWindow`, uploads the shifted pack and rebuilds the `FieldComplex` from
the shifted scene. A 220 m three-axis path crosses **25 rebases** with every
pack populated (9,375 shifted regions; leading slab 11,173). The geometry-rich seam pair is certified: with rebase at z=-8 the seam MAE is
**3.3025377**, bit identical to the no-rebase control **3.3025377**. The walk-support rebase is landed at the planner level: `FieldSupport::shift`
moves the support and grounded points, `tiled` repeats the window, and
`stream_walk` plans a segment then shifts support/cursor. 30 steps of 8 m
measure **240 m forward / 570 m planner path / 120 apertures / reached**. A combined **x/z** actor traversal with the band: 39 slides, z **-319.3 m**,
x **7.4..10.8 m**, floor fixed at **-1.74**; the court walls limit the lateral
lane, so a vertical actor path still needs a multi-level world. The window's
three-axis `rheo unfold advance` `[8,4,-8]` remains the 300 m window measure.
The resident band is constant-memory: peak RSS is **953,396 KB at 7 slides**
versus **952,684 KB at 34 slides** over the same 640x360 walk — 0.1% apart
across 27 extra 8 m re-bakes. The
interactive GUI actor loop first shifted support/actor/camera/scene/pack, which
walked but left the visual room; a true-slide rebase (world/support/pack -step,
camera fixed, trigger follows) records 29 rebases / 232 m, but the camera exits
the finite room. The working law is **world fixed, window resident**: the
authored court is the world, `scene_support` projects its floor and vertical
panels onto the one walk support, and `cull_scene` keeps a 28 m resident band
(759 of 5,580 panels) that follows the walker at 8 m. The camera and support do
not move with the band, so the walker never leaves the court. Measured:
**34 band slides / 272 m offset / 278.5 m first-person camera over 560 frames
at 720p**; Rheo reports one coherent pavilion court (floor, pergola, pillars,
sky) with no tearing and no void; defects are sparse low-poly geometry and a
slight jitter at one slide. The Holon pack is support-only when its dims exceed
the 192-cell render window; the authored court floor is the walk authority. The
planner numeric gate (240 m / 570 m / 120 apertures) remains certified.

**The vertical relation (2026-12-14).** The one walk support is a per-cell
ground function, not a plane: a cell is occupied by the horizontal panel with
the largest overlap in that cell (a stair tread beats the floor it was cut
from; a tabletop does not beat the larger floor under it), and ties resolve to
the surface closest to the support datum, then the lower one. Walls rasterize
by cell-interval overlap (`floor(min)..ceil(max)-1`), never by ceiling the max
edge — the extra cell used to consume the body erosion and close a 3 m stair
corridor. The body mounts a rise only within `STEP_HEIGHT`; the eye is computed
from the body's own ground, so a raised tier lifts the camera with it. The tier
is content, not an engine branch: a 6 m stair tower (20 treads, 0.19 m rise) at
the walker's lane lifts the far court 3.8 m at z -120 while the support stays
fixed and only the resident band moves. Measured on the player/window path:
**z -23.7 → -319.0 m, y -1.74 → +2.06 m, x 6.8 → 10.0 m, 390.0 m path, 36
slides**; the first upper-tier sample is frame 240 at z -115.4. The flat-court 319 m
traversal is the same band path; this is its vertical relation. The 720p clip
`out/1156_tier_three_axis.mp4` and Rheo's 4 s stair/upper reviews confirm a
continuous climb with closed risers and no tearing, holes or stair-top pop;
the open terrace edge is the court's content, and the 8 m resident-band seam
remains peripheral.

**Measured baseline.** The observed-depth primary pass is **3.24 / 6.21**
(mean/max) against **5.26 / 16.58** for the legacy reprojector; the 96-view
journey stays photoreal under a ±0.35 m off-pose sway (MAE **1.68**). The
seeded 3-court window walks **85.5 m / 8,599 walkable / 19 apertures**, audit
PASS. Those are the baseline the unfoldment must keep, not a claim that infinity
is already shipped.

#### 3.1.4 Lawful Projections and Closures (2026-12-15)

The implicate order is undivided; it is not a grid. The `HolonComplex` is the
subtle representation — the seed's p-sets, boundary planes $P_i$, contact
matrix $C_{ij}$, apertures, motors and material records — and its cell lattice
is an address/support sampling, not the world. The book's implicate/explicate
relation permits many explicate forms from one order; it does not require
every explicate projection to use the same discretization. This subsection
states the projection law that keeps one authority while allowing exact,
robust render carriers.

**Authority and lawful projections.** The Implicate Seed $\mathcal{S}$ and its
unfolded Holon complex $\mathcal{H}$ are the authority for support, contact,
aperture, material and provenance. Every renderable carrier is a projection
$\Pi_r(\mathcal{H})$ or $\Pi_r(\mathcal{S}, b)$: the canonical cell lattice,
exact continuous boundary primitives (planes, convex quads, smooth manifolds),
micro-forms, harmonic appearance bands, raster triangles, light records and GI
probes. Resolution and representation are caches, not the law (§3.3.1). A
projection is lawful only when:

1. it is generated from seed/complex invariants by a pure, deterministic
   function of $(\mathcal{S}, b)$ — no view-dependent state, no per-video
   switch;
2. its support/contact/aperture projection agrees with the complex: overlap
   parity, shared-face contact and aperture open/closed parity match within
   the quantisation bound, or the complex is rebuilt from the refined
   primitives and re-verified;
3. it preserves provenance and material/form identity (below); and
4. visibility, shadow, GI, walk, acoustics and edits read the same support
   authority — never a second coarser world.

**Exact continuous refinement.** Exact continuous boundary quads derived from
the seed's plane families, contact matrix, apertures and recurrent PGA motors
are a lawful refinement $\Pi_{\mathrm{exact}}$ of the one complex, not a
parallel grammar or template. Where an exact quad refines a cell boundary, its
material/form record and provenance are inherited from the refined regions;
where the complex carries role-tagged memory slots they are indexing hints only
(§3.1.3), never the shading law.

**Seed-consistent inference closure.** Geometry not fixed by observation is
underdetermined; the inference law is a minimal-complexity (maximum-entropy)
closure over the seed's invariants: recurrent motor lattice, dominant plane
families, aperture histogram, spatial material p-sets, FormSpec scales and
harmonic appearance bands. It is a pure function $U(\mathcal{S}, b)$ labelled
`Inferred`, never overrides `Observed`, and may use only generic named priors
(symmetry, minimality, smoothness). Seed magnitudes and relations determine
sizes, proportions, pitch and material identity; a seed-statistic threshold
selecting a hand-authored grammar, a square-grid/hash room template, or an RGB
hue heuristic assigning semantic material roles is inadmissible. The same law
must unfold Q2's open corridor/courtyard and a saturated-palette enclosed
masonry seed by their seed invariants, not by different builders.
When `Metric3D` depth exists, sky/ceiling classification is gated by unbounded
overhead depth (`d > 40 m`, fraction `>= 0.05`) rather than top-band
brightness (*form, not magnitude*), and correspondence matching in `motor_chain`
excludes observer-masked HUD/viewmodel pixels so static UI cannot collapse
camera baselines.

**Unified PGA capture assessment (2026-12-15).** Every capture family is
represented in the one projective algebra `Cℓ(3,0,1)` (`rheo-algebra::pga`)
without a game- or projection-type enum branch. `rheo_dzog::capture` builds
each camera as a PGA motor (rotor from right/up/forward plus translator),
measures Plücker ray-point incidence (`Line3::distance_to_point`), compares
perspective reprojection against an ideal-center affine fit to obtain the
continuous `center_w` (1 finite center, 0 ideal/parallel, 0.5 ambiguous),
extracts normal-span/geometry/motion ranks from symmetric eigen-decomposition,
and measures sequential relative-motor and route closure. Insufficient
evidence returns an explicit `refusal`; the model is labelled `Inferred`
from observed evidence and never upgrades it. `dzog-seed::capture` adapts
whole-bundle OBSV/DNSV evidence (observer/actor alpha excluded, local normals
from depth gradients) and exposes `dzog-gen seed assess <bundle> [--json]`.
Measured on the 2026-12-15 base bundles: Q2 `center_w 1.000`, perspective rms
0.00 px (affine 182.71 px), incidence 0.0000 m, ranks 3/3/3, motor closure
0.00000, confidence 0.952; Wolf `center_w 1.000`, perspective rms 0.00 px
(affine 73.26 px), incidence 0.0000 m, ranks 3/3/3, motor closure 0.00000,
route closure 0.04125, confidence 0.944. Per-view pose observability from the
whitened reprojection Jacobian (`J^T J` over 6 DOF, weakest-view rank/
condition) now reports Q2 rank 6/6, min singular 297.672, condition 11.600,
route 2.063 m / 0.282 rad; Wolf rank 6/6, min singular 183.439, condition
6.955, route 0.082 m / 0.001 rad; a repeated-point fixture drops rank and
forces condition 0. It is consumed by unfoldment (A4).
The P1 refinement bank now scores five families (Perspective,
AffineOrthographic, PlanarHomography, Fundamental, Essential) with train/
held-out BIC and deterministic bootstrap CIs; a named pinhole sanity bound
rejects near-affine focal estimates (Wolf degenerate planar evidence returns
`None` instead of 28,925 px), and planar homography focal calibration runs
only on rank-2 geometry. The pose graph uses SE(3) tangent loop residual
factors with Huber weighting, incremental Schur smoothing, and switchable
Cauchy loop constraints (`FACTOR_GRAPH_LOOP_SWITCH_SCALE=0.05`) that reject
false closures without shifting poses (test drift <0.02 m). Whitened-Jacobian
observability, joint focal/radial/rolling-shutter factors and held-out
whole-view localization are exposed in CLI/report. `scripts/p1_refinement_gate.py`
passes 21/21 on Q2/Wolf/2D and synthetic controls (including single-view and
observability gating regressions); profile-likelihood
covariance over every parameter and the 100+ corpus remain carried research
items; the production plan remains provisional.

**Transport closures are labelled moments.** Analytic AO, bounce, sky and
visibility approximations are admissible only as explicitly labelled
limits/moments of the one transport operator `flux(p,n)` (§3.3.1) on the same
support, with a named measure and a convergence/agreement gate against the
field solve wherever that measure is active. Fixed per-style constants
(bounce colours, sky-visibility bleed, role-specific brick pitch or lamp size)
are not law: they must be derived from the seed's material record, FormSpec
scale and emissive measure, or disappear once the cascade carries the same
measure. AO remains a projection of visibility, never a tint atlas.

**Identity and provenance.** Every primitive and region carries an explicit
provenance record (origin, producer relation, generation, material/form
reference), not a synthetic handle range or magic role id. The renderer
branches on geometry, appearance relation and provenance only; material/form
semantics come from the seed's spatial material p-sets, FormSpec scales,
emissive measure and harmonic bands, never RGB thresholds.

**Current status (2026-12-15).** The Q2 role-tagged exact carrier and the
masonry extension are **provisional implementations**, not conformance.
Progress under this section: `ArchQuad` is the single projection primitive;
`architecture_plan` builds `SeedFrame` + quads, `triangulate_quads` is the
renderer carrier, and `unfold_planar_continuation` stamps the same quads into
the Holon complex (projection-parity and GI-support-containment tests pass;
Wolf/Q2 GI support now covers closed geometry); the masonry analytic bounce
and sky-bleed constants are removed, sky uses the hemisphere operator over
the unified support, brick pitch reads measured `form_scale` with the
authored fallback, masonry door/lamp scale derives from seed pitch/cell, and
exact-architecture contact AO is `q2_contact_ao`, eight cosine-weighted
short rays against the exact architecture BVH (radius 0.58 m, strength 0.86):
continuous world-space contact darkening at floor/wall/column junctions with
no support-cell grid or periodic metric bands. The coarse Holon plane-wedge
AO remains only on DDA/field surfaces; wall planes are appended to
floor/ceiling layer cells (preserving the layer material) for that field
wedge, not for exact surfaces.
Synth handle-range checks were replaced by an explicit decoded
`Hit.arch_role` carrier field (bevel exclusion uses it). The
`axis_count/sat_sum` builder threshold and palette-hue role picks were
removed: closure phase is set by the seed distinction p-sets
(`enclosed = H_a < H_m * H_s`), and material roles come from spatial material
p-sets (modal vertical p-set, orientation purity, mean material heat, p-set
weight). The observed level is carried as an ordered `SeedRoom` set: a full-
source, 1 fps observation pass (`rheo-dzog::observed_level`) filters screen-
border UI cards, clusters world frames by wall-band material total variation,
and records each room's spatial material p-sets (wall, accent, floor,
ceiling) in `ImplicateSeed.rooms` and bundle section `observed/rooms`. The
inference closure reads that observed room/biome set: `SeedRoom` extents
drive variable chamber width/length/height (with bounded calibration/jitter),
observed `neighbors` transitions drive the chamber sequence with a
low-discrepancy weighted fallback, portals alternate open height-transition
bays, wide low arches and narrower segmental arches, and alternating chambers
open into side annexes. Seed `SeedFeature` records drive support-anchored
machinery placement/size/material: ribbed service pylons with sloped console
decks, screens/indicator bars, monitor banks, louvers (`ARCH_FORM_VENT`),
coated machinery forms (`ARCH_FORM_MACHINE`), faceted service tubes/ducts and
diagonal braces; the observed wall micro-form (`form`) still reaches the
shader via carrier `uv0.y` (timber planks vs running-bond masonry vs industrial
panels). Exact architecture uses the seed material procedural forms instead of
the tiled source field texture; the fixed role-10 blue hue weighting is
removed. The static lawful-projection
gate (`scripts/lawful_projection_gate.py`) currently passes 30/30 (static
token/test checks; not proof of conformance). **Foundation audit
(2026-12-15):** the demo is a **provisional hybrid, not pure Holon law**.
`plan_masonry`/`plan_corridor` remain hand-authored parametric grid grammars
(fixed cells/doors/alcoves/trim/panel hashes) whose quads are stamped into
`HolonComplex` (grammar-first order reversal); `SeedRoom`/`SeedFeature` and
`observed_level` are 2D image statistics rather than 3D p-sets/contact
matrix/PGA motors/FormSpec/page records; Wolf evidence has broken poses/flat
depth; analytic AO/haze/role shading lacks field-solve gates; carrier
provenance is implicit; static gate cannot detect this. Audit:
`docs/brainstorming/2026-12-15-holon-foundation-audit.md`. First
video-adaptive closure pass landed: `SeedRoom` carries observed relative
extents/openness, `SeedFeature` records support-anchored observed props/decals/
fixtures, the seed and `observed/rooms` v2 carry them, room selection is
deterministic counter-keyed weighted sampling from observed weights (not
`(i+j) mod N`), and the masonry closure varies ceiling height/door width and
emits floor props, side-wall decals and ceiling fixtures through the same
carrier. Both `plan_masonry` and `plan_corridor` now consume observed room scales/
openness and support-anchored features: counter-keyed boundary jitter varies
footprints/portals while shared boundary keys keep openings aligned, and
features place by observed-weight survival + per-cell jitter. The video-swap
digest control and `measure_level_parity`/`LevelParity` parity gate are in
place (theme TV, width/height range, feature support rate, video-swap changed
quads); shared-centre progression portals with min-ceiling headers removed the
threshold popping/flicker in the Rheo motion gate. Observed temporal-transition room adjacency is carried in `SeedRoom.neighbors`
and gates side portals; wood/brick shader AA/grain landed. Long-sequence
theme-run/module-distinctness parity metrics, staggered-board/2x-fwidth AA and
recessed side-wall alcoves (non-rectangular room outlines) and beveled
crown molding landed; physical-metre wood UVs and 3x-fwidth brick AA landed;
added objective native-still alias/anisotropy/trim metrics
(`scripts/objective_alias_metrics.py`), derivative-footprint texture
prefiltering, and low-discrepancy anti-cluster room/feature placement; wood
high-frequency/anisotropy/trim and brick high-frequency improved, brick edge
roughness remains >0.90 in the global metric (dominated by floor/trim edges;
added wall-band/crown metrics and deeper crown geometry: brick trim contrast
reached 0.0083, but wall_rough worsened with the stronger trim silhouette;
brick-face mask (excluding trim/jambs/floor/strong edges) measures brick
roughness 0.81 (<0.90), brick_hf 0.0090, trim 0.0083 and crown 0.0111 on the
final demo; geometry/motion/parity gates pass.
Remaining: measured `FormSpec` micro-form scale fallback where the seed
carries no measured form scale, further Q2 fit refinement, and the full
observed-level-module closure. Recorded baselines remain subject to §7
falsifiers 19–23.

**D2 sync 2026-12-16 — lawful projections and closures.** Observed-contact
authority is enforced by construction: archived `TemplateGrammar` builders are
`cfg(test)` only, and `scripts/holon_conformance_gate.py` passes 9/9. Observed
contact atoms are grouped by spatial merge plus PCA plane residual (bounded
patch span, `OBSERVED_PATCH_MAX_SPAN_CELLS = 8`); the real Wolf seed yields
484 patches / 3176 atoms (6.56 atoms/patch) but the oversized-projective-area
coherence gate rejects the scattered cloud (`total 334.2 m2 > 136.5 m2`
reference), leaving production on the labelled `InferredClosure` envelope
(328 triangles). Observed room features now own longitudinal room slots and
non-emissive decals use `ARCH_FORM_DECAL = 38`; underdetermined seeds with no
rooms/features gain inferred side-wall luminaires (32 Q2 lights, 200
triangles). Capture assessment persists `observed/assessment` and gates
observed projection by the selected `ProjectionSubspace`
(`observed_projection_gate_with_subspace`); `scripts/capture_corpus_gate.py`
passes 7 controls and 36/39 bundles. Single-view planar captures now enfold
(`min(min_observations, selected_views)`), and the Raptor 2D holdout unfolds
and renders a framed portrait plane (`scripts/d1_baseline_gate.py` 13/13).
Remaining uncertainty: closed coherent observed surfaces from scattered atoms
are still rejected, and real 2D level layout/content cleanup remains open.

**Observed-contact production law (2026-12-18, X1).** Observed-contact
projection cuts free-space/aperture p-sets (named priors
`OBSERVED_APERTURE_CUT = 0.5`, `OBSERVED_APERTURE_HEAT_CUT = 0.8`; low plane
aperture, high aperture-heat + transmission, or zero normal) before planar
clustering/tiling and parity gating. The observed planar support fit uses the
measured `SeedAtom.residual` as each `PlaneSample.sigma`; a support is kept
when it explains at least `min_inliers` previously unassigned samples
(`novel >= min_inliers`) rather than by origin-offset/normal coincidence,
under a bounded support budget. The observed projection gate uses the same
per-atom tolerance and judges the normalized plane RMS ratio. When the
observed carrier passes residual/coherence/subspace/provenance gates it is the
production carrier (`observed_contact`); otherwise underdetermined slots stay
labelled `InferredClosure` with the same region-complex closure report
populated from the one plan. Observed contact geometry remains invariant under
swapped seeds; inferred slots stay deterministic; provenance and parity laws
are unchanged.

**Observed/inferred spatial composition and observed appearance (2026-12-18,
X2).** Composition is node-exclusive on the one region-complex support: a
node is observed-owned when measured observed contact area reaches
`OBSERVED_NODE_MIN_SHELL_FRACTION` of its shell; observed-owned nodes suppress
inferred shell, features, and portal frames, while unobserved nodes carry
`InferredClosure` only. Observed support normals follow the measured
atom-plane front side; one-cell gap closing operates on the union cell set and
never fills a cell crossed by an observed aperture atom, with fill cells
inheriting deterministic neighbor-majority material while original observed
cells retain material-matched coverage. A node is observed-owned only when its observed contact shell coverage meets
`OBSERVED_NODE_MIN_SHELL_FRACTION` and overlapping observed support quads stay
within `OBSERVED_NODE_MAX_SUPPORT_CONFLICT` sampled on
`OBSERVED_NODE_CONFLICT_VOXEL_CELLS` voxels; conflicted nodes fall back to
clean labelled inferred closure. Observed quads render only inside
observed-owned nodes; observed-owned nodes also receive
labelled inferred free-slot closure microtiles at `OBSERVED_FREE_SLOT_TILE_M`
beyond `OBSERVED_FREE_SLOT_CLEARANCE_M` from observed contact atoms, so
unobserved slots close without inferred geometry claiming observed pages or
overlapping observed-owned slots. Only fine (`scale = 0`) observed atoms
are visible surfaces; coarse atoms belong to the motor grammar and stay out of
the observed contact carrier. Overlapping near-coplanar supports consolidate
onto the dominant or joint refit plane, spending only the residual-atom budget
allowed by `OBSERVED_SURFACE_MAX_RESIDUAL_FRACTION`. A support cell carrying
more than one material never emits coincident per-material quads: it remains
occupied for gap closing, leaves material-row tiling, and its atoms emit
atom-local observed microquads on their measured planes. Observed material identity is carried
through triangulation and resolves the field atlas tile by seed material
index; observed carriers compile measured material p-sets (albedo, spatial
form, optics, coverage, confidence) directly rather than through descriptor
profiles, preserving carrier provenance. Observed material p-set interning
merges two records only when albedo (normalized reflectance channel difference
`<= 0.04`), roughness, emission class, measured spatial form statistics (band
energy, edge density, contrast, orientation anisotropy) and measured
support-band radiance (`MeasuredRadiance`: luma mean within `0.06`, luma std
within `0.10`) agree, so equal-reflectance supports
with distinct measured forms or brightness (e.g. a lit ceiling grid versus a
mid-grey wall/accent p-set) keep separate field tiles; near the 256-material
budget the interning falls back to albedo/roughness merge so the world record
stays within its bounds. Support material colours are averaged from the
un-lifted source pixels of the selected modal bin (lifted colours remain only
for palette-invariant matching), so de-lit reflectance preserves the source
chromatic ratio instead of compressing it under gamma lift.
Metric support patches sampled from pose/depth observer views additionally
carry `MeasuredRadiance` (display-referred mean RGB, luma mean/std, sample
count) beside their de-lit reflectance p-set, so world-space brightness and
emission contrast (e.g. a lit ceiling grid versus wall panels) survives
reflectance normalization and remains available to closure/lighting laws.
Wall-form classification refines the single detail-ratio prior with measured
spatial form statistics: a low-edge, moderate-contrast wall with strong
high-frequency band energy (regular panel seams/ribs) is classified paneling
even when perspective texture detail exceeds the masonry detail threshold
(Doom II grooved metal corridor: `wall_form 0 -> 9`); wood and masonry remain
unchanged. Wall-band texture detail is measured per RGB channel, each
normalised by its own floored standard deviation, with the most textured
channel deciding (`analysis_wall_texture`): saturated blue brick contrast is
no longer discounted by Rec.709 luma, so blue masonry stays masonry while a
smooth blue wall still reads as panel; pinned by
`color_aware_wall_texture_classifies_blue_brick_as_textured`. Planar/film place segmentation uses an 8x8 palette/brightness-free
structural descriptor (mean-subtracted luminance layout + edge-magnitude +
relative edge-density grids), deterministic farthest-first centroid clustering
with a sqrt-frame support floor, nearest-centroid overflow folding (never
truncating valid frames), and temporal hysteresis reset across refused gaps;
chronological adjacency walks consecutive valid region pairs without bridging
unknown frames. Feature materialization deduplicates same-region/support
residual anchors within `0.08` normalized screen distance (strongest track
wins) and honours a per-place budget of four support role p-sets plus two
dedicated feature p-sets (`<= 6` materials/place), merging overflow into the
nearest retained p-set.
`MeasuredRadiance` flows from the observed-world support patches through
`BiomeRegionDetail.support_radiance` into `RegionComplexNode`; when the
measured ceiling support is materially brighter and more varied than the wall
support (`luma ratio > 1.15`, ceiling luma `> 0.25`, std `> 0.03`), inferred
closure emits a ceiling light-panel field whose layout follows room dimensions
and whose emission follows the measured ceiling/wall contrast (`0.06..0.50`),
instead of only a fixed pendant lamp. Inferred closure shell quads also consume
the measured support chromaticity per floor/wall/ceiling slot: luminance is
preserved (region light factor) while the quad's chromaticity blends toward
the sample-weighted, luma-normalized measured support radiance (low-sample or
dark records refused; emissive lamps keep their own closure). The field atlas samples on the
world-projected plane frame at the physical swatch period; inferred carriers
never claim a field tile or observed page, and the provenance gate precedes
every observed atlas read.
**Measured spatial form into inferred carriers.** Each region's measured
floor/wall/ceiling spatial form statistics propagate from the observed material
p-sets through `BiomeRegionDetail.support_spatial` and
`RegionComplexNode.support_spatial` onto every inferred closure carrier
(`ArchQuad.spatial`/`ArchTriangle.spatial`, selected by carrier role or feature
support). The renderer form key includes the spatial bits so two measured forms
never alias. In `architecture_surface_form`, inferred rows preserve measured
orientation, roughness and relief floor while the named descriptor prior
supplies the band/edge/contrast/relief envelope and metric pitch: far-field
observed spatial statistics under-resolve micro-contrast, and direct use
collapsed inferred detail (`detail 0.77 -> 0.66`, `hf 0.20 -> 0.17`). With the
prior envelope and high-band-weighted panel/masonry descriptor bands
(`masonry [0.10,0.20,0.34,0.36]`, `panel [0.08,0.16,0.36,0.40]`, mirrored in
the `surface_form` descriptor priors for panel/screen/vent/machine), the
template-free Q2 probe reaches overall `0.8551` (`level 0.8440`, `surface
0.9238`, `objects 0.7879`; `detail 0.982`, `hf 0.992`, `luma 0.946`,
`chroma 0.614`, `density 0.747`, precision `0.462`, recall `0.660`), while
seed-control margins stay green (`+0.0242/+0.0427/+0.0440/+0.0926`). The
world chronology carries a gap-safe temporal persistence filter
(`ObservedWorld::smooth_place_chronology`, `dzog-gen world smooth`, radius 3):
within each uninterrupted valid segment a frame takes its ±3 majority place
label, ties keep the current label and refused frames stay unknown. The `world
smooth` path applies its median-anchored form
(`smooth_place_chronology_anchored`): two consensus majority passes sharpen
place runs, then a deterministic quantile-balanced repair keeps each region's
representative median frame and every refused frame fixed, so temporal
persistence sharpens transition statistics without moving the source frame
that anchors visual-identity pairing. On the promoted Q2/Wolf worlds this
raises chronology skill to `0.401/0.469` while keeping palette `.581/.638`,
motif `.459/.479`, organic `.734/.763` and landmark coverage unchanged;
source-fidelity controls beat their worst negative control by `.0227/.0343`. **Observed feature refresh and contact wire
canonicalisation.** A persistent world keeps its measured places, supporting
materials, extents and contacts while re-extracting feature p-sets on its
final chronology (`observed_level::refresh_observed_world_features`;
`dzog-gen world refresh-features <frames-dir> <in> <out> [--per-support N]`):
each support band runs the one tracked-residual extractor on the retained
region's assigned frames, deduplicates anchors within `0.08`, caps the
strongest tracks per region/support (default 12), and interns new feature
p-sets inside the 256-material budget. On the Q2 probe this refreshes features
`79 -> 191` (materials `131 -> 212`) without changing region geometry or
contacts, raising detection precision `0.198 -> 0.462`, recall `0.684 ->
0.660`, high-frequency ratio `0.886 -> 0.992`, continuity `0.973 -> 0.979`,
and surface `0.908 -> 0.924`. `ObservedWorld` wire encoding emits absent
contact slots as the region's own zero-weight id while decode canonicalizes
self slots back to `u16::MAX`; the raw bundle therefore carries no phantom
`65535` neighbour and closure/source contact-graph Jaccard rises `0.961 ->
1.000`. `reconcile_feature_chronology` drops features owned by regions with
no valid chronology frame and resynchronises support counts. When a connected
observed projection owns zero plan nodes, the extension falls back to labelled
inferred closure and relabels every extension carrier (including seed feature
p-sets) `InferredClosure`, so observed provenance never leaks onto inferred
geometry. The promoted
canonical Q2 bundle (`909451ff89ec…`) and 6 s clip (`226c4da69e41…`,
AV1/yuv420p+AAC-LC) pass `x6_showcase_gate` 5/5 with held-out gap `0.1793`
(controls `+0.0242/+0.0427/+0.0440/+0.0926`), source fidelity Q2 `0.8551`,
Wolf `0.7174`, and `x3`/`x4`/`x5` green. Support-first walking uses the
shared support authority whenever the support path covers at least `0.40` of
the paced target; below that the measured chamber-spine route fallback keeps
the 6 s showcase traversing representative measured rooms (Q2 support ratio
`0.113`, route fallback; `q2_console` walk fixture ratio `0.495`, support
authority). **Cross-domain carrier precedence and feature budget.** A density field
coarser than the shared support lattice is an envelope prior, not an
authoritative visible surface: when `density.voxel > support_cell * 1.01`
(Wolf canonical: `0.238 > 0.125`), the exact architecture carrier remains
primary instead of being shadowed by a coarse density march; a density miss in
surface mode now falls through to the traced scene rather than painting the
constant carrier background. This removes the flat/blank Wolf probe frame and
restores exposure calibration (`probe` responds across exposures instead of
staying constant). Observed feature sets carry a measured confidence budget
(`ObservedWorld::retain_feature_confidence_share`, `dzog-gen world
prune-features --keep SHARE`): the top confidence fraction is retained with
deterministic original-order ties and region support refs resynchronised
(Wolf: top `0.53` -> 90 stable features from 170). A fresh colour-aware
re-observation of Wolf3D (`wolf_1280c` 300 frames, 10 regions/34 materials)
with the density and feature-budget laws reaches canonical source-fidelity
`0.7863` (`level 0.7970`, `surface 0.7636`, `objects 0.8002`; detail `0.842`,
hf `0.474`, chroma `0.715`, luma `0.684`, form agreement `0.8`, precision
`0.247`, recall `0.822`, density `0.795`, closure `1.0`), held-out gap
`0.5436` and source controls margin `+0.0109` on the isolated probe
(`world_build/wolf_x6_tc53`). **Visual promotion rejected:** the probe frames
still read as noisy gray/teal sci-fi concrete with flat mounted panels, not
Wolfenstein's saturated block-textured walls, cyan doors and flat gray
floor/ceiling; the route also never visits the blue-brick regions (`r1/r2/r7`).
Canonical Wolf artifacts were restored to the pre-probe backup and the probe
kept only as a metric/engine-fix reference (`0.7863` is not a visual fidelity
claim). Needed next: chromatic block-texture carrier (not stochastic grain),
measured wolf-style wall/door/floor palette separation, and route coverage of
the high-chroma regions before re-promotion.
**Visual identity is measured field order, not scalar moments (2026-12-19
decision).** Grounded in the 2026-12-14 plan and book ch. 15: a p-set is a
field integrated over an extended region (`e_i^p = ∫_{R_i} φ^p dμ`); field and
region are dual, the contact matrix `C_ij` defines explicate locality, and
order is the recurrence of similar differences/different similarities. Global
statistics (albedo, band energy, edge/contrast, anisotropy, periodicity,
component scale) and descriptor priors are necessary controls, not identity: a
generic gray/teal concrete world can match them while bearing almost no
resemblance to the source game. Recognizability lives in measured order over
the support region: harmonic appearance bands / field basis `α(h_i, P_i)`, the
four distinction heatmaps (`H_geo/H_mat/H_ap/H_scale`), palette clusters and
their spatial layout, periodic cell/block pitch, joint/mortar width and
colour, motif orientation/phase, occupancy/edge layout, measured proportions
and object silhouettes (e.g. Wolf3D's blue block walls with light mortar, cyan
doors, flat gray floor/ceiling and black sky; Q2's rusted riveted panels,
vents and orange accents). The seed therefore preserves one compact measured
order/field record per material p-set and compact measured
silhouette/attachment records for feature carriers. Measured order carries
face palette clusters sampled per contiguous face run (area-weighted), a
separately measured dark mortar colour from the lowest brightness quantile,
area shares, the 4x4 luminance field, motif aspect/stagger/joint half-width
measured from dark gaps, block-width and course-height variation, and
within-block tone/texture contrast and organic mortar-gap/edge irregularity;
organic synthesis domain-warps courses, rounds/chips block corners, cuts
non-rectangular face occupancy and displaces micro-relief by the measured
irregularity (`style.organic_scale`, zero = rectangular control). The wall
accent p-set is selected by chromaticity-direction separation from the modal
wall p-set (not another brightness quantile of the same hue), so a measured
cyan door/trim survives beside a dominant blue or stone wall. Unrectified
appearance order is synthesized as a measured rectangular motif partition:
a binary space subdivision driven by measured aspect and size variation emits
cells ranging from small units to tall/wide spans (no fixed brick rows,
courses or ashlar template), with joint width, crisp bevel rim and organic
corner chips driven by measured order invariants; a rectified 8x8 symbolic
grid modulates cell classes/tone through its measured phase/orientation. The
motif partition is a generic texture/pattern impression, not a brick
simulator; the style exposes `cell_scale` (default 2.0) for measured-density
calibration. Flat/fullbright captures (measured shading flatness >= 0.99)
keep the measured palette's absolute source brightness and chroma instead of
rescaling it to a de-lit scalar material albedo, so saturated blue/cyan walls
stop rendering electric and room-to-room luminance contrast survives; lit
captures with real light pools keep the reflectance-normalized mapping.
Rectified 8x8 symbolic grids own synthesis only at measured confidence > 0.50
and are tiled spatially with measured phase/orientation; low-confidence grids
fall back to the measured motif partition. Low-tone-variation, low-chroma
supports (weighted palette chromaticity below ~0.35 and measured block-tone
spread below ~0.27: smooth gray/painted metal panels, flat walls) fade the
discrete motif partition out: their weighted measured palette and field act as
a tint over form-band microrelief (plate seams, rivets, grain, gated at the
observed mean-gradient edge scale 0.010..0.060) instead of forcing stone/brick
cells, so Doom II's paneled corridors read as paneled metal while saturated
doors/painted accents and masonry worlds keep the measured motif palette and
structure. Single-cluster measured supports still take this smooth-panel
microrelief path (0.65 detail gain, 12% palette/field tint) so measured
floors/ceilings do not collapse to flat slabs. Inferred vertical architecture
quads carry a size-derived chamfer/bevel (outer boundary exact, interior
lifted, four bevel strips); observed/evidenced and horizontal supports stay
exact so measured contact/texture planes never swap depth. Measured accent material is carried on wall accent panels placed
on the longest portal-free solid wall span of each region: walls whose
measured wall material is door form carry full-height accent door leaves,
while panel/masonry/timber walls keep a smaller inset accent panel and crown
trim uses wall stock (no invented colored cornice), so cyan/rusted/timber
accent p-sets survive without flooding masonry mass. Where
pose/depth supports a metric plane, the observer rectifies sampled support
pixels into the patch tangent frame and measures one 8x8 symbolic motif grid
(void/mortar/face/edge class + 4-bit relative tone) plus a low-order harmonic
basis (u/v phase, dominant gradient orientation, first/diagonal/fine
amplitudes) attached to that support's material order; planar captures keep
the periodic-statistics fallback and a zero grid. The GPU SurfaceForm row
(320 -> 432 bytes) carries the packed symbolic grid, harmonic basis and grid
metadata; synthesis samples the grid over block coordinates with measured
phase/orientation and uses its classes for palette pick, mortar/void/edge
joints/tone and relief plus gentle harmonic field modulation. When a populated
rectified grid is active it owns the measured occupancy/edge shape and
alignment: synthetic domain warp, running-bond stagger and block width/row
jitter are suppressed (30% organic, 10% stagger, 35% size jitter) so rectified
panel grids stay straight and aligned while planar/ungridded orders keep the
ashlar/organic fallback. Only symbolic classes/order are stored, never source
pixels; flat/unimodal supports collapse to one cluster with no lattice rather
than falling back to a procedural grid. Feature/object p-sets additionally
carry a compact measured 8x8 silhouette mask with occupancy, aspect,
orientation, signed support-normal attachment depth, bevel/recess allowance
and boundary-outline cue; the signed depth is always bounded by the measured
bevel and wall cap. Carrier geometry emits one front quad per occupied mask
row-run plus beveled sides per run, seated on the support plane (protruding,
recessed or flush) rather than a full rectangle, while silhouette-free legacy
objects keep the five-quad box. Architecture lighting contrast is also measured rather than
fixed: the
weighted low-frequency order-field std divided by within-face texture contrast
(flat fullbright sources score low, sources with real light pools score high)
selects ambient-dominant or direct-contrast lighting, while explicit `fit`
overrides still win. The seed-derived ambient fill is neutral (no fixed
warm/green channel tint): measured material albedo already carries scene hue,
so a tinted ambient would double-tint every measured palette and desaturate
gray supports. Ceilings and portals are closed from measured evidence:
observed roofs survive the screen top-band heuristic, open sky requires
measured unbounded overhead depth (portal sky share requires both sides open),
inferred side-wall luminaires are open/underdetermined fallback only, and
luminaire role owns a dark emitter body plus lamp closure independent of the
owning material form; sky-miss display exposure clamps at unit so interior
exposure calibration cannot clip an open-sky aperture white, and the unfolded
scene sky itself is gated on the area-weighted measured `sky_openness` from
biome region detail (closed interiors use a zero-radiance boundary, never a
guessed daylight dome).
Inferred closure unfolds surfaces and carriers from this measured order with
`InferredClosure` provenance; stochastic hash grain/lattice and generic box
shells are fallback only, and no inferred carrier may sample an observed page. Observed pages stay
legal only on observed geometry; the exact observed start (masked source frame
at source pose) remains the first identity gate, and multi-window observed
span extends the exact-source region. `motor_chain --stitch-windows` certifies
overlapping windows independently (observer-masked matches, cycle/closure
gates) and stitches them into one pose graph: shared frames average the
window-to-base rotor, shared metric centres fix the similarity scale and
translation, and only newly covered frames/points are appended (overlap
residuals reported; first window keeps shared poses). `dzog-gen observe`
enables it for captures longer than one chain window; Raptor's 39-frame
stitched probe extends OBSV views 16 -> 30 and passes I1–I5 with a 1.3 s exact
observed span. HUD and held viewmodel are
observer-attached substructures on their own support and provenance, never
baked into world seed/pages/contacts/GI. Promotion requires a visual identity
gate beside the statistical source-fidelity gate: matched source/render
side-by-side sheets, exact observed-start error, observed-vs-inferred share,
region-matched palette/field/motif layout and contact/motor parity,
landmark/high-chroma coverage controls and blind recognizability review. A
score pass with generic rooms is not a fidelity success. The live gate
`scripts/x6_visual_identity_gate.py` emits per-region source|render sheets and
measures X0 exact start against its measured floor, observed-vs-inferred
frame/surface share plus inferred-page leakage, region-matched palette/field
layout, 8x8 motif/edge occupancy, organic contour/bevel parity, contact/motor
parity and landmark/high-chroma coverage; its frozen controls (frame-shuffled,
single-region, generic closure, rectangular-grid-only, other-game renders) run
through the same scorer and must lose by the frozen margin. Advisory Rheo/
human recognizability is recorded separately and cannot set pass; scalar
source-fidelity score alone cannot pass. Fresh canonical artifacts pass all 27
identity checks (Q2 palette `.581`, motif `.459`, organic `.734`, landmark
`.735`; Wolf palette `.638`, motif `.479`, organic `.763`, landmark `.519`)
with all five controls failing by margin; the promoted Q2/Wolf canonical
bundles and clips (`out/1391`, `out/1392`) bind fresh source-fidelity and
held-out passes (controls margins `.0227/.0343`, held-out gaps
`.1793/.5425`), observed-start binds the promoted Q2 bundle, x3 passes 21/21 (metric-capture
rooms stay unscaled so the shuffled-motor control remains load-bearing),
x4 passes 12/12 (the boundary pose sweep follows the certified route
progression axis instead of assuming the observed-start yaw aligns with the
world), and x5 passes 7/7 on the promoted clips. Q2 scalar source fidelity is
`.7989` (down from the pre-identity `.8551` tradeoff), so cross-domain `.85`
recovery remains open under X6.6. A multi-game critical audit
(`scripts/x6_identity_multigame_audit.py`) measures the scorer across four
independent source videos (Q2, Wolf3D, Doom II, Raptor 2D): region-matched
composites `.598/.597/.541/.436` beat the worst cross-game source by
`.205/.184/.112/.164`, Doom II (`palette .555 < .58`) and Raptor
(`palette .291`) are correctly rejected, but per-axis separability is
uneven: palette is strong (`.31/.33` Q2/Wolf margins), organic weak
(`.056/.037`), motif thin (`.009/.030`, Doom II `-.086`), and raw chroma
reverses (Wolf `-.012`, Raptor `-.125`). The composite plus cross-game
controls carry the evidence; per-axis floors are sanity checks, not
independent identity certificates.
Inferred closure role-8 luminaires take
the node's most chromatic measured support p-set chromaticity while keeping
the seed lamp luma (`measured_lamp_color`), so direct light hue varies per
measured room without a per-game hue prior. A measured top-band feature in an
open-sky node is an overhead fixture/p-set rather than nothing: closure emits
its carrier at the measured overhead height inside the node, and the parity
gate counts it, raising feature-quad coverage to `1.0` and object closure
recall to `1.0`. Rejected probes: cooler open-sky aperture light from the
seed's coolest material (`0.8185`); ambient/light contrast `1.2/6.0`
(`0.8211`); grain coefficient `5.8` (`0.8213`); measured-contrast envelope
scaling (`0.7989`, hf collapsed `0.629`). Source-paced showcase walking derives
speed from the 6 fps observer optical-flow magnitude with
`SOURCE_WALK_FLOW_GAIN = 1.68` (Q2 settles ~5.0 m/s): the low-cadence flow
statistic under-reads the player's true traversal pace, and the calibrated
pace lets a short showcase route reach a representative span of distinct
measured rooms (red/neutral/dark regions, not one warm branch) while staying
inside the 1–8 m/s sane room-traversal clamp. Rejected pacing probes: 6 m/s
(`overall 0.8178`, density fell to `0.550`); lookahead clamp 2.0 at 6 m/s
(`0.8131`); deepest-first and subtree-size route orderings (`0.7666` and
`0.8057`/`0.8147` at 5 m/s).
Flat planar captures (every measured biome region on the horizontal
`plane_family`, no metric-depth patches) carry an ungauged horizontal atom
cloud, so their masonry chambers (measured ceiling openness and room openness
both high, masonry wall form) use a wall-height-relative footprint scale
(`PLANAR_MASONRY_FOOTPRINT_SCALE = 4.5`) while door/panel rooms keep measured
tight extents; metric captures keep their depth-derived footprint even when an
individual room falls inside those openness bounds, so mixed metric/planar
worlds stay gauge-free and motor-negative controls remain load-bearing. The
showcase route pace multiplies by the same world-level footprint gauge so the
same salience route is traversed in the source clip duration. Door-form chamber walls carry full-span full-height accent door
leaves, the observer frames the measured leaf off-center toward the approach
flank while crossing the chamber center (keeping wall/corridor context beside
the door), and door-form closure dressing is limited to measured feature
carriers so synthesized console banks cannot occlude the measured door.
**Measured luminance exposure, region light and micro grain.** Display
exposure calibrates against the seed's measured world luminance: the
coverage-weighted mean of `BiomeRegionDetail.measured_light[0]` across observed
regions (`target_luma 20.38`, exposure settles `0.064`), falling back to
observed-view central luma only when no measured biome detail exists. The
observed region luminance prior also scales inferred closure surface albedo
relative to the coverage-weighted world mean (`measured_region_luma_factors`,
clamped `0.30..2.75`); lamps keep full flux so dark rooms retain bright pools.
`architecture_albedo` preserves measured relative reflectance luminance
(`seed_luma / 0.42`, clamped `0.25..2.75`) and the full measured chromatic
tint instead of flattening every material to the role level. The inferred
micro-form gains a footprint-faded high-frequency grain octave
(`value_noise2` at 32/54/78 cycles per pitch, `0.35/0.40/0.25` weights,
contrast-driven amplitude `5.2`) beside the existing wave/mottle/joint/plate
terms, restoring measured micro-contrast and spectral high-band energy after
the measured-luminance exposure settles. Rejected probes: luma-only exposure
without micro grain (`detail 0.531`, overall `0.7258`), surface-grain
frequency/amplitude sweeps below the retained balance (`detail/hf` collapse),
sky-aperture gain `1.8 -> 0.5` (overall `0.7912`), and full-saturation tint
`1.4` (`overall 0.7988`).
**Template-free seed-driven closure.** Every inferred closure node emits its
shell, unified post-and-lintel portals, crown trim, one generic ceiling cross
beam, material/form assignment, measured ceiling light field and seed-driven
feature/object carriers (re-labelled `InferredClosure` on measured worlds).
The legacy panel/stone template branches are deleted: fixed columns, ducts,
vents, pipes, struts, pilasters, fallback banks/stacks/banners and route
column detours no longer exist. Floor features drive wall-attached console
banks for panel/masonry/timber wall forms (door-form chambers keep measured
feature carriers only); remaining floor features on the same side drive
low feature plinths; wall features drive stacked monitor displays when their
material form is unmeasured or paneling, and portal-safe banner/emblem dressing
when it is a measured door/timber/other form; ceiling features drive shallow
recessed bezel frames at their measured anchors. Anchors, extents and materials
all come from the seed; with no such features no furniture or dressing is
fabricated. One closure law serves every capture subspace.
**Portal width and kind law.** Portal kind classification derives effective
opening width from measured aperture via one shared `opening_width_share` law
when no direct width exists (wide vs door); only direct measured width/height
can mark an open portal, so derived kinds never fabricate full-height openings
and portal geometry stays control-compatible. `portal_build` uses the same
width law for fallback geometry. A proportional one-scale chamber-dimension
law over measured extents was probed and rejected: it improved extent W1 but
moved cameras too close to surfaces (`hf 0.404 -> 0.196`) and collapsed the
q2_console seed-control margins (`+0.0013/+0.0038/+0.0039`). The retained
extent law keeps frame-derived width/length framing and mean height,
mean-preservingly calibrates height spread to the measured region height CV,
and projects the frame-derived footprint axes area-preservingly onto the
measured footprint aspect (metric floor-patch extent ratio; square recordings
still map to the prior square footprint). Measured portal `height_share`
feeds `door_top` headroom while retaining the minimum clearance. With
measured region extents square (`aspect 1.0`), this raises `extent_match
0.6336 -> 0.9371` (level `0.7722 -> 0.8036`) while surface detail/hf hold
under the grain law; an area-preserving half-blend toward the aspect was
rejected (`extent_match 0.7865`, hf `0.622`, overall `0.7968`), and the
measured world's near-maximal library graph jaccard `0.9608` reflects two
sentinel-contact edges in the legacy world record rather than plan drift.
Per-region measured chroma, landmark/luminaire/feature and contrast cues form
a generic route salience score; route branches visit higher-salience subtrees
before contact-strength tie-breaks, without reordering plan nodes or closure
alignment. Every run
manifest reports `ObservedShare` (views, source frames, metric observed span,
observed-vs-inferred frame share and surface-carrier triangle share) and
route coverage reports distinct visited stops/regions, landmark coverage and
visited salience share; route selection is never a game-name branch.
**Witness availability and observed projection (2026-12-18, X0).** Witness
radiance and the observed depth pass are declared only when witness slots
exist; disabling witness warp also disables the observed depth pass. With no
witness slots the observed mesh/field carrier uses its own provenance, form
and pages rather than the fused-radiance sentinel. The observed-start
reference RGB/alpha is extracted from the bundle's own OBSV capture so
reference, mask and projection share one provenance; observed projection and
observed-only carrier remain separate from the inferred closure at the same
pose, and the observed depth noise floor is measured from the bundle's dense
depth. `scripts/holon_conformance_gate.py` replaces
static token checks with **25 checks** (all PASS): production grammar absence,
observed template constants absent, provenance and carrier rejection,
renderer role/type branches absent, single-support invariants, plus actual
Rust behavioral runs (`conformance_` 2/2, observed projection gate 1/1,
observed-seed parity 1/1, carrier provenance round-trip/reject 1/1) and
`lawful_projection_gate.py` 33/33 + `single_world_gate.py` 9/9. Report:
`/mnt/storage/opencode/holon_conformance/`.
**One world record v2 (2026-12-17, F0.3).** `rheo-observed-world/2` promotes
the observed contract to the one world record. Regions carry `RegionSupport`
(surface patches, measured floor/ceiling levels, sky openness, portal
geometry, plane family, floor/wall/ceiling support material and feature
references, provenance); materials carry `MaterialAppearance` + `AppearanceRecord`
(metallic/emission, `SpatialFormStats`, coverage/confidence/provenance,
radiance-vs-reflectance face, UV basis, atlas/mip owner, sample-before-form);
features carry `ObjectDetail` (3D anchor/orientation/extent/depth/relief,
attachment relation, temporal mode, lifetime/cadence, observer-attached flag);
contacts carry `ContactRelation` (portal geometry, dihedral, level delta,
transition motor, confidence, provenance). Unknown detail is explicit (`None`),
not invented. Legacy `/1` sections decode with detail absent and re-encode
byte-identically (skip-default fields appended at struct end), preserving old
section digests; `/2` validates detail presence on every region, material,
object and contact. `append_observed_world` returns an explicit world→seed
material map; `bound_material_map` recovers the same deterministic map for an
already-bound seed; `SeedBiome::from_observed_world` preserves measured
region/contact/object fields, per-role forms, measured light, openness/ceiling
openness/portal/contact weights and world merge policy into optional
`BiomeRegionDetail`/`BiomeContactDetail`, `BiomeObject`s and `SeedBiome`
additive JSON fields (legacy biome JSON omits defaults); `from_implicate`
remains the labelled legacy projection. `wholeness::fuse_wholeness_observed_world`
uses the lossless biome and consumes world-derived geometry/appearance/temporal
channel fields (openness, ceiling openness, portal width, contact weights,
roughness/spatial-form coverage, chronology unknown fraction); observed
feature provenance is `ObservedEvidence`, not `inferred_closure`. Synthetic
tests cover v2 detail validation, legacy byte-stable round-trip, merge map
accounting/recovery and lossless biome mapping. Legacy `observed/rooms`
remains a labelled diagnostic projection until F1.4 migration.
**Production consumer migration and v2 canonical rebuild (2026-12-17,
F1.4).** Production `dzog-gen observe` no longer packs `observed/rooms`;
`--unfold-scene` and `dzog-seed wholeness` read only `observed/world` (raw
observer p-set extraction remains the labelled fallback when no world is
present); `world report` derives the legacy `observed_rooms` report as the
diagnostic `project_room_set()` projection of the world, and `lawful_projection_gate.py`
asserts absence of legacy packing/reads (34/34). Clean v2 canonical bundles
were rebuilt from v2 observed-world JSON with the legacy section dropped and
the full unfold/seed/report/contact-sheet chain (`world_build/q2_v2`,
`world_build/wolf3d_v2`; old canonical bundles preserved as
`*_pre_v2.lvl`). Q2 canonical SHA `5cd7d7901791...`, world/observer digest
`48cc32feb730...`, seed `15c3f8747ab6...`, closure `6dae09bac3eb...`, route
`db7ed4954485...`; Wolf canonical SHA `79b7befce555...`, world/observer
`c0986fe940ab...`, seed `8f418df576e2...`, closure `ddb221db61b1...`, route
`197eed202b0e...`. Source-fidelity gate refreshed on v2 (provenance honesty
1.0): Q2 overall `0.5376` / gap `0.4624`, Wolf `0.4917` / `0.5083`; frozen
F0.2 baseline copy remains `0.4926` / `0.4467` gap `0.5074` / `0.5533`.
**Observed-world form/portal enrichment (2026-12-17, F1.2/F1.3 progress).**
`observed_level` measures per-support spatial form p-sets from source pixels
(per-band multi-scale difference energies, gradient orientation anisotropy,
edge density, contrast, roughness/relief and characteristic scale; de-lit
albedo and coverage/confidence preserved) and attaches them to each
`MaterialAppearance`; material roughness follows the measured form and each
p-set owns a distinct atlas slot. `room.rs` reserves field-swatch columns
`0..5` and allocates material atlas tiles only from `5..256` (pure
`material_tile_candidates` constant + test) so field mip chains no longer
collide with material tiles. `observe_world` also records per-region portal
geometry (width/height/offset/open-sky shares) and contact relation portal
averages, and `ObservedWorld::contact_graph_metrics()` exposes graph
structure (components, branches, leaves, independent loops, degrees,
neighbor-slot symmetry, chronology contact coverage) through `world report`.
Q2 canonical `bda224e53abc...` / world `ad21c501e6a6...`; Wolf
`c6e127d4ae85...` / `95ae5c2cd1cb...` (closure/route digests unchanged); old
bundles retained as `*_pre_v2.lvl` / `*_v2.lvl`. Residuals: floor-level,
dihedral and transition-motor values require depth/pose and stay labelled
`None`; per-material field-texture entries and single-extractor observer
migration remain F1.1/F2.2.
**Single observer pass with masks, motion and metric support (2026-12-17,
F1.1/F1.3).** `observe_world_with_observer` fuses scan-frame observer masks,
motion/spatial-edge appearance descriptors, evidence-view pose+depth masks and
robust `fit_plane_positions` fitting into the one observed-world record.
`SupportSpace` labels each region `Planar` or `Metric3D`; a depth-variance
observability gate (`sigma/mu < 0.05`) keeps flat/raycast captures planar
(Wolf 16/16 planar), while Q2's evidence window lifts 2 regions into 6
surface patches with 2 floor and 2 ceiling levels (plus dihedral/level-delta
contacts where both endpoints are measured). Mask exclusion and metric plane
recovery are unit-tested; canonical `q2_f11` world `57c305c2e3e0...` (13
regions, 49 contacts, graph 1 component/37 loops/degree 7.54/coverage 1.0)
and `wolf3d_f11` `f54831f7b71b...` (16 regions, 54 contacts, graph 37/39
loops, degree 6.75, coverage 1.0) pass all gates; source-fidelity gaps Q2
`0.4620`, Wolf `0.5150`.
**One surface-form compiler (2026-12-17, F2.1 progress).**
`rheo_dzog::surface_form::SurfaceForm` (`rheo-surface-form/1`) compiles each
material p-set into one deterministic row: albedo, roughness, metallic,
emission, form/form scale, `SpatialFormStats`, `AppearanceRecord` ownership
(face/UV/atlas/mip/sample-before-form), coverage/confidence, stable
material-identity seed and provenance. Legacy materials without v2 detail
compile as `Unknown` provenance (never observed), and validation rejects an
inferred form carrying an observed radiance face; `ObservedWorld::surface_forms()`
provides the table for architecture, observed surfaces, objects and actors.
`SurfaceFormDocument` (`rheo-surface-form/1`) carries schema/table-digest
serialization, merged-carrier form/roughness/scale preservation and
atlas/mip/sample-before-form ownership tests (stable seed golden
`0xf1ba_0485`); `room.rs::compile_surface_form` converts a CPU `SurfaceForm`
directly into a validated GPU row (observed radiance pages preserved only for
evidence provenance; inferred pages stripped/rejected). Play-path direct row
emission remains the residual.
**Bounded residual re-enfolding (2026-12-17, F2.3).**
`rheo_dzog::residual_refine::refine_surface_forms` is the deterministic
image-form residual step: an observed reflectance `SurfaceForm` blends its
band energies, orientation, edge/contrast, scale, component size, relief,
roughness and albedo toward a measured `MaterialTarget` at a fixed rate until
the tolerance or step budget; inferred forms and observed radiance pages are
never rewritten and are reported as skipped. Live wiring: `SurfaceForm::predicted_spatial`
is the deterministic prior, the observer pass derives per-material measured
support targets once and runs `refine_observed_world` with a bounded 10-step
budget, folding refined form/roughness/albedo into observed reflectance
materials and additive `prior_spatial_form`/`ObservedWorld.residual` records
(legacy v2 round-trip preserved). `scripts/residual_fidelity_gate.py` (8/8)
measures held-out form improvement Q2 `88%`, Wolf `77.7%` with shuffle/swap
controls. Object residual maps (`ObjectTarget`/`refine_observed_objects`) and
the footprint-limited observed-support high-pass carrier (`observed_detail_band`)
landed; real `reproject_gate` high-pass improvement on regenerated clips
remains open.
**Held-out truth split and ontology sweep (2026-12-17, G0/G1/G8 foundation).**
A truth claim is scored on a digest-bound held-out view/pose split, never on
the views used to fit it. `scripts/heldout_truth_gate.py` hashes the
`evidence.json` fit/holdout camera split, calibrates exposure on fit poses only,
renders fit and held-out poses in one process, and reports MAE/IoU/SSIM/MS-SSIM
beside the source-fidelity score; the first frozen baseline is
`/mnt/storage/opencode/truth_closure/baseline.json`. Ontology claims are
similarly measured: `scripts/ontology_sweep_gate.py` emits file/line/token
witnesses for every remaining second transport, role branch, per-style
constant and accepted GI limit, with a seeded-mutant `--self-test` wired into
`scripts/qa.py`. The sweep reads production code only (`#[cfg(test)]` items
are stripped with line numbers preserved) and permits direct process
environment reads in exactly one gateway (`crates/rheo-env/src/lib.rs`); any
other `std::env::var/var_os` is a red `env_switch` witness. The sweep is red
until the witnesses are deleted or made unrepresentable, never masked by a
threshold. Current inventory is **green (0 witnesses)**: `light_loop`,
`role_branch` (including the renderer surface-form profile table in
`room_surface_form.rs`), `parallel_transport`, `env_switch`,
`fixed_style_constant` and `gi_limit` are all green. The three presentation
records collapsed into one `PresentationRecord` carrying shared provenance,
alpha, composition and `SurfaceForm`. The truth ledger also carries semantic
summaries and hashes of all four source-seed coherence ledgers (I1–I5) and all
four free-roam reports, with checks for both; only G3 observed counterfactuals
remain absent. Carrier selection now lives directly on
`RoomSurfaceDispatch`/`SurfaceHit::select` (no separate query registry), the
legacy billboard wrapper is removed, and process metadata compiles into the
bounded row table without a separate wrapper type. This foundation adds measurement only; G2–G9 close
the gaps. The sparse
residual acceptance law (`rheo_dzog::residual_accept::ResidualAcceptance`) is
now explicit and named: held-out error and whole-consistency energy must both
fall, contact connectivity must hold before and after, and observed pixels may
not upgrade; each refusal names its cause. The emitter diagnostic writes
structured `rheo-emitter-parity/1`, and `scripts/cascade_parity_gate.py` records
the exact-vs-refined edge mismatch and 2× field ratio; the initial G0 baseline
was red (`406` px >2, peak `95`, 2× `1.638`), superseded by the green G5 parity
result below.
**Held-out composite, sparse residual acceptance and cascade parity (2026-12-17, G1/G2/G5 progress).**
`heldout_truth_gate.py` binds each world split to the bundle/evidence
SHA-256, composes held-out MAE/IoU/SSIM/MS-SSIM into a frozen
`0.15/0.15/0.35/0.35` composite and rejects tile-shuffled source controls by `>=0.01` (margins `0.1096`/`0.1311`/`0.0607`); `source_fidelity_gate.py` folds the
resulting `truth_gap` beside the old in-fit gap for Q2/Wolf/2D
(`0.6139/0.6784/0.6543` vs `0.3950/0.3902/0.0000`), with disjoint
fit/holdout, bundle-binding and fit-only-exposure checks. One
`ResidualReport.acceptance` decision now spans all six sparse channels
(`geometry`, `material`, `aperture`, `light`, `objects`, `level_topology`);
the observer accumulates withheld cluster-frame support stats, evaluates the
candidate re-enfolding on a clone and commits only when held-out error and
whole-consistency energy both fall, contact connectivity holds and
`observed_pixels_upgraded == 0`, otherwise leaving the world unchanged with
a named refusal. `residual_fidelity_gate.py` binds the accepted pass to
independent held-out error and keeps shuffled/swap controls plus the
observed-only/inferred guard. The field transport now owns direct and indirect lighting: `shade` has no
per-pixel light loop and no exact key/architecture shadow ray; every active
source in the one light buffer contributes through the resolved field
(`ambient_field` direct+indirect flux; `LightSplit` carries the full active
set). `cascade_parity_gate.py` verifies the single field path at green
(`0 px` deterministic repeat, ratio `2.0000`, `17 -> 17` passes, p95
`3.64 ms`) and `run_emitters` isolates the 200 field emitters for the 2×
readback. The remaining ontology witnesses are the 27 presentation-transport
paths.
The same evaluator now restores authored synthetic material pattern forms
(brick courses, bullseye/wood/panel/stone/tech/concrete/water) from the one
material record's pattern/form data without role branches, and does not stack
the generic band-lattice normal on authored patterns; `demo3d --fixture`
patchwork is gone and the refreshed baseline passes clean. Intervention truth
is recorded honestly in `scripts/intervention_gate.py`: held-out lamp
interventions produce structured non-zero deltas (Q2 `5.16` mean_abs, Wolf
`26.32`, 2D `5.92`), repeat bit-exact, keep one bundle/clock/world digest with
only `control.spawn_light` changed, and reject the zero-intensity control,
while canonical observed counterfactual pairs and door/cloth records are
unavailable, so the gate stays `predicted_only`/open rather than claiming
observed intervention fidelity.
**Startup and gate profiling (2026-12-17).** Profiling one Q2 static player
invocation with `RHEO_STARTUP_TIMING=1` measured `65.84 s` total, of which
`60.49 s` was `unfold_brick` re-unfolding the seed even though the bundle
already carries the identical `holon` pack (`scene_runtime` `2.23 s`,
`planar_architecture_triangles` `0.50 s`, closure/route/carriers `<0.07 s`,
renderer init + frame `<2 s`). Static `--play` stills now reuse the bundle's
`holon` pack (walk/stream keeps its recentred unfold); the same Q2 pose drops
to `4.84 s` with `0 px` image difference. Warmup is not reducible without
changing pixels (`warmup 0` vs `48/90` changes `147k`/`204k` px), so it stays.
Held-out truth combines fit+holdout+repeat after the fit-only exposure probe
(bit-identical `0 px` vs separate processes); intervention keeps one-frame
passes so manifest clock and field state stay identical across passes; the
held-out gate drops from `393 s` (6m33) to `67.04 s` (1m07) with identical
scores and the intervention gate drops from `420 s` (7m00) to `123.22 s`
(2m03) with identical predicted deltas. Gate unfold probes share
`scripts/unfold_cache.py`, keyed by generator binary SHA-256, bundle SHA-256
and semantic env/options (diagnostics-only env excluded), replaying logs and
diagnostics; a wolf cache hit measured `15.43 s -> 0.014 s` with byte-identical
bundle and diagnostics (`biome_unfold_gate` `104.5 s -> 1.92 s`,
`world_diversity_gate` `111.1 s -> 0.60 s`, full `qa.py gates`
`466.2 s -> 180.74 s` on a cold mixed-closure cache). Remaining cost is mostly
the one-time deterministic Q2 unfold cache miss and intentionally fresh
mixed-closure/repeat probes.
**Per-material field atlas and door form (2026-12-17, F1.2).**
`dzog_gen` builds a deterministic 16x16 de-lit per-material field atlas
(samples each material's own observed plane atoms, explicit
`rheo-field-materials/1` metadata and flat fallback/overflow records);
`room.rs` owns a separate 2048x2048 texture with its own 8-level mip chain
(bindings 64/65; legacy 640x128 five-swatch bundles still load), preserving
observed material atlas tile ownership 5..256. `room.wgsl` samples a
material's own field tile only behind the observed-support provenance gate.
`observed_level` measures a distinct door form (`MATERIAL_FORM_DOOR = 10`)
from wall-band inset geometry without hue thresholds (neutral-gray
door/panel/masonry test).
**Shared runtime loaders and frame clock (2026-12-17, F5.1 progress).**
`crates/dzog-play/src/scene_runtime.rs` provides `FrameClock`, shared grid
dimensions, pure `decode_density` (DDENS1/2) and `decode_mesh_section`
(DMESH1-4) with corruption/truncation/finite validation, observed carrier/
witness/support/route adapters, and `SceneRuntime` constructors for headless
(`play.rs`) and window (`play_window.rs`). Both paths now load bundle/scene/
mesh/density/field/observed/support state through those adapters; unsupported
legacy texture/material/synthetic tables are explicit labelled states rather
than silent empties. Tests cover legacy decode, identical headless/window
runtime digests and fixed-clock walk parity; headless `--walk` candidate
support, window field-atlas/route/observed-depth presentation and a Rust
`SurfaceQuery` GPU registry remain open.
**Process normal form, clock and robustness (2026-12-17, F3.3/F5.3
progress).** `rheo-process/1` defines one serializable `ProcessRecord` for
observed/inferred objects and observer/free processes (support transform,
extent/orientation/relief, material/form/emission + optional `SurfaceForm`,
attachment/temporal/lifetime/cadence, observer flag, provenance, alpha/
composition) with conversions from features/biome objects, world-vs-observer
separation and `ProcessSet` branch/restore. `ProcessClock` derives phases,
offsets, lifetime visibility and alpha from time/fps/epoch (`rebase` bumps
epoch) with no per-object timers. Robustness tests cover budget caps/atomic
refusal, unknown frames, legacy/truncated bundle/SEED/assessment/observed-world
decode, missing/invalid pose/depth/normal/view refusal and zero-spread depth
controls; `rheo-dzog --lib` 517 tests pass. Runtime manifest/trace wiring and
headless/window clock parity remain open.
**One object carrier through the support (2026-12-17, F3.2).**
`feature_object_quads` emits one support-attached oriented volume carrier
(front + four bevel sides, back face on the support plane, room-envelope
clamping) from measured `BiomeObject`/`ObjectDetail` (extent/orientation/
relief/depth or bounded fallback) and carries the feature's material/form/
provenance/emission unchanged. Observed/inferred paths share it; observer/free
actors are filtered; inferred closure drops the max-feature pick and emits
per-object carriers/dressings with per-room ownership. Play carrier conversion
no longer skips `ARCH_FORM_DECAL` carriers; objects enter architecture/shadow
BVH and walk-support geometry with observed-only field tiles and isolated
inferred reflectance; generic role-6 form-0 maps to `ARCH_FORM_DECAL`. 59
unfoldment tests, 126 dzog-play tests and 248 renderer tests pass.
**Generated-chamber visual closure (2026-12-17).** Feature carriers refine
measured source extent at most `1.25x` and clamp half-extent to `0.32 m`
(wall-plane thickness `<= 0.06 m`, floor/ceiling `<= 0.18 m`); only horizontal
floor/ceiling features keep measured in-plane orientation while wall fixtures
stay plumb and wall-aligned. Console dressing picks at most one floor feature
per wall side, clamps depth against structural-column clearance, trims to free
intervals outside portal spans, and skips sites too narrow for a solid
cabinet; route walk paths add column-detour waypoints and the route-fallback
camera heading uses the same look-ahead damped law as the cinematic walk. An
observed ceiling luminaire suppresses the inferred room lamp only when that
luminaire is actually projected (open-sky stone chambers keep inferred light).
**Process tracks, runtime clock and unified surfaces (2026-12-17
post-F6 integration).** Observed/free/observer processes carry bounded
`ProcessTrack` silhouettes, trajectories, IoU confidence and honest
appearance/disappearance/fission/fusion events; biome metadata and
`ProcessRecord` carry tracks without entering world surfaces. `ProcessTimeline`
builds the one runtime process set from observed world/seed biome, deterministically
replays/interpolates tracks on `FrameClock`, enforces world-vs-observer
separation, branch/restore/rebase parity and writes additive
manifest/trace records; headless/window layers share the same process normal
form and headless `--walk` uses the shared `SceneRuntime` support authority.
Architecture/object carriers compile through one CPU `SurfaceForm` row and
`compile_surface_form` into the GPU table (atlas/mip owners packed in the
128 B row); observed-support high-pass detail is a footprint-limited luma
residual gated by provenance. `surface_query.rs` defines the Rust
`SurfaceQuery`/`SurfaceHit` precedence/provenance-join protocol and room
adapter. `config.rs` introduces typed layered `RunConfig` precedence and
`rheo-run-manifest/2` report/walk/process chain (JSON walk summary in
`frame_audit.py`; procedural seeds accept `config` section).
`renderer_constants.rs` generates the WGSL `Camera` layout and all shared
renderer/GI/high-pass/SurfaceForm/atlas constants from Rust (room.wgsl has no
mirrored top-level constants); `SurfaceQueryRegistry`/`RoomSurfaceDispatch`
enforce one carrier precedence/provenance-join law across visibility, shadow,
GI and walk dispatch seams. `presentation.rs` composes HUD/viewmodel/actor/
body-plan/interactable/billboard/overlay layers through `ProcessTimeline`
support transforms/alpha/provenance; window SceneRuntime shares field-atlas,
witness, observed-depth, density, route and process presentation parity.
Headless and window floor authority are unified and `frame_audit.py` reports
physical path clearance (wolf/q2 PASS). Residuals remain for GPU-side
SurfaceQuery buffer routing, final HUD/billboard GPU transport collapse,
SceneRuntime env compatibility/bundle config composer and post-integration
clip acceptance.
**Unified carriers, config and process presentation (2026-12-17, final
integration).** One `SurfaceForm` descriptor/prior table (`surface_form.rs`)
now compiles architecture, observed surfaces, objects, actors and observer
processes (`SurfaceForm::from_carrier`, `ObservedWorld`/`ImplicateSeed`/
`ProcessSet` form tables; `ARCH_FORM_*` aliases; inferred pages/radiance
stripped; fixed 0.75 roughness removed). The renderer uploads a bounded 5-row
`SurfaceCarrierGpuTable` (binding 66) with digest/parity/confidence/material/
form/provenance/field tile and enforces one carrier precedence/provenance join
in shader witness/shadow/GI/occlusion paths; play/window register all carrier
kinds through shared `carriers.rs`/`RoomSurfaceDispatch` with exact
architecture parity. Presentation transport is one process-composed path:
`ScreenLayer`/`PresentedBillboard`/`ProcessPresentationRecord` (bindings 67,
screen.wgsl/billboard.wgsl) carry alpha/composition/provenance/SurfaceForm for
HUD/overlay/billboards/capsules spheres panels. All 88 remaining runtime/
generator env switches are parsed once into typed `RunConfig` sections with
static no-direct-env tests; bundle config composer packs/loads typed config
with digest/provenance; `frame_audit.py` reads structured walk JSON. Residuals:
legacy public wrappers/non-player tool env reads remain outside the runtime
compatibility layer; final f8 clip acceptance landed below.
**Canonical F6 rebuild and honest gap closure (2026-12-17, final f8).**
Through the one observed-world → seed → region-complex unfold → clip chain,
Q2 (`q2_f6`: unfolded `5a853ca91e3e…`, world `4848ead96f2c…`, closure
`f83ff8069066…`, route `1c47f19f32c8…`), Wolf (`wolf3d_f6`: unfolded
`ca3539550d8b…`, world `fcca20b65d0a…`, closure `afabb01a0acc…`, route
`f1c904c03163…`) and a 2D platformer source holdout (`raptor_2d_f6`: unfolded
`11b264ed4a67…`, world `becb4348482d…`, 1 node) were rebuilt; 6 s
AV1-Main/AAC-LC clips saved as `out/1327`/`1328` and 2 s 640×360 clip as
`out/1329`. All 11 standard gates pass (source 39/39, topology 14/14, residual
8/8, conformance 25/25, lawful 34/34, wholeness 13/13, observation 17/17,
contact 8/8, single-world 9/9, diversity pass, biome pass); `frame_audit.py`
passes Q2/Wolf (floor residual 0.000 m, physical clearance 0.5625 m).
Final source-fidelity: Q2 `0.6050` (gap `0.3950`, baseline `0.4926`/`0.5074`,
closure `0.222`), Wolf `0.6098` (gap `0.3902`, baseline `0.4467`/`0.5533`,
closure `0.295`); controls reject with margins `0.0253`/`0.0274`. Honest
residuals: half-baseline gap target not reached (gap ratios `0.778`/`0.705`),
Wolf surface component regressed `-0.0076`, chronology skill regressed, and
Rheo f8 `inspect_media` and frame review flagged Q2 pillar seam + kiosk
clipping (usable-with-defects), Wolf t3 foreground purple wall faces as
floating/critical while t5 shows a coherent corridor with seams/kiosk
clipping; neither has black cutouts; the 2D holdout is a grey empty stage. `docs/gates.json` (`rheo-gates/2`, 33 gates + `f6_closure`
manifest) and `docs/tasks-archive-2026-12-17.md` record the closure.
**Fidelity evidence closure (2026-12-17, F2.4/F3.4/F4.4).**
`source_fidelity_gate.py` now writes per-world material and object crop
sheets (`source_vs_render_materials.png`, `source_vs_render_objects.png`),
records per-region material evidence (detail/sharpness/orientation/form
agreement, aliasing/clipping/radiance-leak bounds), object evidence (placement,
extent/anchor, attachment/temporal, observer separation) and plan topology
(nodes/edges/tree/loops/branches/levels/alignment/relations) plus level
component agreement and per-component gap closure against the frozen F0.2
baseline. Gate: 39/39 pass, controls unchanged; Q2 overall `0.6072` / gap
closure `0.226`, Wolf `0.6165` / `0.307`; contact-sheet plan nodes/edges and
the JSON-only `level_topology_gate.py` complete the level evidence.
**One shader micro-surface evaluator (2026-12-17, F2.2).**
`room.rs` uploads a validated bounded `SurfaceForm` table (binding 44: 256
synthetic + 768 architecture rows, 128 B each) and rewrites architecture
carrier `normal.w` to the row index. `room.wgsl` resolves every hit through
`surface_form_for_hit` and one `evaluate_micro_surface`: footprint-limited
bands/lattice/mottle, relief/cavity normal, roughness/sheen/emission, and an
appearance lookup gated by provenance (observed supports may read a material
atlas page or reserved de-lit field tile; inferred supports return before the
observed atlas). Role/descriptor shading branches, Q2 priors, floor/ceiling
gains and the green-marble branch are gone; conformance/lawful gates reject
role/descriptor/Q2 tokens and require the one evaluator; shader/render tests
246/246 and `demo3d --fixture` pass. `compile_surface_form` converts CPU
SurfaceForm rows directly (observed pages preserved only for evidence
provenance, inferred pages stripped); door form maps to `ARCH_FORM_DOOR = 45`
with a distinct measured frame/inset/bevel profile. Host/play builders still
translate legacy role/pattern hints into rows; direct play row emission is
the residual. This is the current material law and supersedes the earlier
role/Q2 material law descriptions in the historical progression above.
**Irregular band micro-relief (2026-12-17).**
`micro_terms` carries the measured four-band energies with offset two-octave
value noise (`value_noise2`, one scale/offset per band and seed) instead of
phase-locked sinusoidal waves, and the footprint aperture still fades each
term before aliasing. Periodic sine bands read as stripes across large walls;
the noise replacement removes the banding while retaining band-limited
micro-relief. `room::tests::micro_terms_band_energy_is_irregular_noise_not_a_periodic_sine`
pins the law; `demo3d --fixture` stays `0 px` delta (`p95 8.73 ms`).
**Form-statistic plate micro-detail (2026-12-17).**
The same `micro_terms` evaluator adds footprint-faded plate seams on a
half-cell grid, corner rivets and gravity-aligned grime streaks, all gated by
the SurfaceForm's edge density, contrast and orientation anisotropy
(`plate_mode` softens the masonry lattice joint/tone when edge density is high
and anisotropy low and deepens the plate seam). No material/role branch is
read; `micro_terms_plate_rivets_and_streaks_are_form_statistic_driven` pins
the law. Fast Q2 4-pose probe changed mean pixels by `1.3/1.3/3.7/1.8`
(exposure unchanged `0.120`), `demo3d --fixture` stays `0 px` (`p95 8.19 ms`),
and Rheo pair review (poses 1/3/4) judged the right-hand side more
Quake-2-like industrial metal/stone (seams, rivets, grime) with no banding or
artifacts beyond the intentional center split of the pair sheet. The vent
slat variant was dropped because it repeated across wall panels; the
`seed * 1.25` measured-albedo experiment was dropped because Rheo judged it
muddy/washed out. Clip `out/1332_q2_holon_free_6s.mp4` (`27d9d2b15341…`)
carries both shader laws (luma `23.74–68.9` mean `44.32`, delta mean
`10.33` / p95 `17.24` / max `20.16`, clip `0%`); Rheo stills review found
industrial panel read with no new holes/clipping, residual advisory shading
patches on one panel wall and the unchanged dark doorway/console mass.
**Tracked object p-sets and observer processes (2026-12-17, F3.1).**
`observed_level` replaces colour-bin feature peaks with localized residual
connected components tracked across frames by bbox IoU/centroid; each track
fills `ObjectDetail` orientation, extent, relief, emission, lifetime/cadence,
temporal mode and confidence, and metric pose/depth-lifted anchor/extent/depth
only on Metric3D regions. Observer/actor masks become tracked processes with
explicit `Free`/`CameraViewport`/`CameraHeld` attachment, `observer_attached`
and observer producers; `feature_is_world_surface` keeps them out of region
feature refs and surface projections. Feature material reflectance averages
the un-lifted source pixels of each tracked component (lifted colours stay on
the transport aggregate for residual matching), preserving feature chroma just
like surface p-sets. Structured bright residual promotion lets a component
exceeding the ordinary 8% residual share (up to a 35% structural budget) become
a measured feature when its mean luma is `> 0.55` and exceeds its support-band
mean by `max(0.12, 0.5·band_std)`, rejecting uniform full-band washes while
keeping solid light panels, ceiling/wall strips and glow cards. Canonical Q2/Wolf rebuild to 79/93 rich
features; later integration adds bounded `ProcessTrack` silhouettes, trajectories,
IoU confidence and appearance/disappearance/fission/fusion events on
observer/free processes (never world surfaces), plus live observed object
residual maps; 526 rheo-dzog tests pass and feature-carrier provenance is
pinned through F3.2.
**Measured wall form on a canonical analysis grid (2026-12-17, F1.2/F2.4).**
Observed wall texture (detail/anisotropy form classification) is evaluated on
a 320x180 bilinear resampling of the central world window, not capture pixel
scale, using the per-frame measured class majority (deterministic lowest-id
tie break), so form thresholds are resolution-independent and agree with the
source-fidelity measurement (final form agreement Q2 `1.0`, Wolf `1.0`;
canonical f6 Q2 overall `0.6024`/gap `0.3976`, Wolf `0.6027`/gap `0.3973`,
worst control margins `0.0173`/`0.0192`).
**Contact-graph region-complex unfoldment (2026-12-17, F4.1–F4.3).**
`unfoldment.rs` plans levels from the measured region/contact graph:
`RegionComplexPlan` nodes carry measured extents/aspect/openness/ceiling/sky/
floor/materials/features/objects/provenance; edges carry contact weight,
portal/aperture geometry, motor, dihedral/level-delta and confidence. Placement
follows contact edges with clearance, branches, loops, levels and measured
sky; closure emission builds thick boundaries, multi-opening portals/reveals,
stairs/ramps and open-sky edges from the plan, with observed relation detail
pinned and emitted closure labelled inferred. `ChamberStyle`, hash kits and
`k % 3` portal assignment are removed; `route_walk_path` drives floor-following
walk waypoints over plan edges/portals and report/trace/manifest carry plan
node/edge/level data. Q2 13 nodes/49 edges (12 tree, 37 loops, 3 branches, 3
levels), Wolf 16/54 (15 tree, 39 loops, 3 branches, 1 level); unfoldment 55
tests pass and diversity gate checks plan topology. `scripts/level_topology_gate.py`
verifies plan edges against measured source contacts (Jaccard Q2 `0.961`,
Wolf `0.900`), closure/route plan consumption, held-out contact order above
the generic cycle, and rejects linear kits. Nav/support authority collapse,
headless/window parity and contact-sheet plan edges remain open.
**Carried closure + final showcase (2026-12-17).** All carried items closed:
the coarse-to-fine subdivision operator `holon::subdivide_region` is
conditioned on heat `h_i` and contact wedge `|P_i ∧ P_j|` (geometry/scale
heat or wedge keeps the 2–4 plane set; aperture heat opens to
transmissive/free-space children; smooth children take the minimal dominant
plane; material/provenance/memory/leaf inherit). Toroidal sliding preserves
the overlap frontier (`StreamWindow::advance`, 240 m / 154,628 overlap cells /
0 mismatches; `stream_walk` and motor breadth tests pass). Projective TSDF
contact-field tests pass in the `dzog-seed` 50-test suite; exact observed
poses/interpolation and audit gates pass. Final 1280×720 SSAA2 6 s showcase
clips `out/1319_q2_holon_free_6s.mp4` (exposure 0.398, luma 54.9–72.6, 0%
clip, Rheo clean + Neon P1 PASS) and `out/1320_wolf3d_holon_free_6s.mp4`
(exposure 1.295, luma 80.4–97.4, 0% clip, Rheo clean) are AV1 Main yuv420p
24 fps + AAC-LC 44.1 kHz stereo. Standing suites: `rheo-dzog` 463,
`dzog-seed` 50, `dzog-play` 116, `rheo-dzog-render` 235; conformance 25/25,
lawful 33/33, single-world 9/9, wholeness 11/11, biome 13/13; A3 corpus100
9/9 (100 clips / 104 sources gap 0).
### 3.2 `CliffordRadiance` $\hat{\mathcal{L}}$ and the Unified Radiance Cascade

In Dzog v1, lighting failed to unify because `gi_tex` discarded angular momentum space. Following Hiley's **Clifford density element** (§7.1–7.2) and **symplectic space–direction duality** (§8), Dzog v2 stores light on every active `HolonRegion` as a **two-sided Clifford Radiance Element** (`CliffordRadiance`, 32 bytes per side):

```wgsl
/// Compact Clifford Radiance Density Element (Grade-0 + Grade-1 + Grade-2 form)
/// stored per active HolonRegion side (Side A: +P, Side B: -P; identical when unsplit).
struct CliffordRadiance {
    // Grade-0 scalar fluence (total irradiance, linear HDR RGB) + coherence scalar |J|/L0
    scalar_coherence: vec4<f16>,    // (L0_r, L0_g, L0_b, coherence in [0,1])
    // Grade-1 normalized Poynting flux direction J_hat (unit vector) + angular concentration
    // (concentration = 0 -> isotropic diffuse; high -> collimated beam / caustic / specular)
    flux_dir_conc: vec4<f16>,       // (Jx, Jy, Jz, concentration)
    // Grade-2 directional color bias / second-order lobe axis (resolves opposing emitters
    // and Fresnel/polarization plane without collapsing to zero vector!)
    bivector_lobe: vec4<f16>,       // (Bx, By, Bz, secondary_energy_ratio)
    // Auxiliary spectral dispersion / shadow-horizon distance (mean free path to occluder)
    horizon_disp: vec4<f16>,        // (mean_free_path, caustic_jacobian_inv, disp_shift, age)
};
```

*(For pure high-angular-resolution cascade levels $\ell \ge 1$, the engine pairs this compact region summary with a **Space–Angle Cascade Buffer** storing $N_\theta(\ell)$ directional probes per coarse region — the exact discrete realization of Hiley's §8 Weyl duality!)*

#### How Space–Angle Duality Works on the GPU (The Clifford Radiance Cascade)

Hiley's §8 proves that position resolution $\Delta x$ and momentum/angular resolution $\Delta \omega$ are Fourier duals. In radiative transfer, this is the exact **Penumbral / Radiance Cascades Scaling Law**:
- **Far from an emitter or occluder (Coarse Level $\ell$):** You need **high angular resolution** (many directions $\omega_k$) to resolve sharp shadows and small distant lamps, but only **low spatial resolution** ($\Delta x_\ell = 2^\ell \Delta x_0$).
- **Near a surface or emitter (Fine Level $\ell = 0$):** You need **high spatial resolution** ($\Delta x_0$) to resolve contact shadows, thin geometry, and creases, while angular detail over short intervals is smooth!

Therefore, the total number of `(region, direction)` phase-space elements at **every level $\ell$** stays **bounded and nearly constant**. The per-pixel lookup is $O(1)$ in emitter count; the **cascade update is bounded, not $O(1)$** — active emitters and directions still cost work. The 200-emitter gate measures that distinction.

**One Unified Transport Pass (Coarse-to-Fine Merging + Boundary Scattering):**
1. **Emit & Inject:** Every active region with `emission > 0` (lamps, sun/sky boundary at level $L$, burning cells, glowing projectiles) seeds $\hat{\mathcal{L}}$ at its native scale.
2. **Short-Interval Ray-March / Contact Transfer at Level $\ell$:** Each directional interval at level $\ell$ marches a fixed, tiny number of steps (e.g., 4–6 cells) through the **exact same `HolonComplex` level $\ell$**:
   - Reads `boundary_plane` $P_i$, `distinction` $(\alpha_i, \kappa_i, T_{AB})$, and `optics` (Beer–Lambert transmittance $\exp(-\sigma_t \Delta s)$).
   - **Two-sided distinction check:** If the ray crosses $P_i$ with $\text{dot}(\omega, P_i.\text{xyz}) < 0$ and $T_{AB} = 0$, transmittance drops sharply to 0 — **no leak across thin walls!**
   - **Refractive bend (Eikonal anticommutator):** When traversing a refractive region ($\text{IOR} > 1, \kappa \approx 1$), the direction applies the **Clifford Snell Versor** $V_{\text{Snell}}(P_i, n_1/n_2)$ and updates the ray-bundle divergence (`caustic_jacobian_inv`) from `distinction.z` (boundary curvature), naturally focusing light onto downstream receiver regions as **unified volumetric & surface caustics**!
   - **Scatter & Bounce:** Absorbed flux at opaque/translucent boundaries re-emits into the next cascade step via **one algebraic boundary operator**:
     - Diffuse part: $(\mathbf{J} \cdot P_i) \, A_{\text{diffuse}}$
     - Specular / Metal part: Clifford reflection sandwich $-P_i \hat{\mathcal{L}} P_i$ weighted by Fresnel $F(\theta, M_i)$!
3. **Coarse-to-Fine Merging (Implicate $\to$ Explicate Unfolding):** Level $\ell$ merges its short-interval radiance with the bilinearly/partition-of-unity-interpolated far-field radiance from level $\ell + 1$ weighted by residual transmittance $T_\ell$.
4. **Degree-0 Convergence Law (Form, Not Magnitude):** Temporal/iterative multi-bounce convergence retains v1's exact **relative spectral contraction** rule ($a_{\max}^n < \varepsilon_{\text{rel}}$), completely invariant under uniform scaling of emission intensity!

**Color bleeding is a projection, not a feature.** The grade-0 RGB fluence is
the full spectrum of the boundary exchange; every diffuse bounce re-emits the
boundary's albedo-tinted radiance, so a red wall tints the floor and green
glass tints the wall behind it. There is no separate "color bleeding" pass, no
bleed radius, and no per-material switch: it is ordinary multi-bounce transport
of the same `CliffordRadiance` element. The grade-1/2 terms make the bleed
directional (the floor is tinted from the wall's side, not uniformly), and the
two-sided boundary transmission carries it through apertures and glass. The
probe cascade carries the per-cell albedo correctly, but the first measurement
(`--color-bleed`, 2026-11-20) read **0.00 LSB** on the floor because the
field's boundary cell is solid and zero by construction: the surface sampled
the zero cell, not the flux. The surface now samples the free side at **1.5
cell centers along the normal** (`gi_at_surface`) — the boundary condition of
the same field, not a gain and not a bleed pass. The floor tint then measures
**7.22 LSB at 0.25 m, 1.38 at 0.55 m, below 1 LSB by 0.85 m** (white-wall
control 0.18); the raw field at the wall-adjacent cell is **4.58 R / 1.25 G**
versus **4.58** neutral. The grade-1 direction moment and the 200-emitter/
edge-parity gates remain.

**A converged static frame is not re-solved.** When the camera, lights,
geometry, textures, options, and dynamic frame are unchanged for 256 updates,
the renderer skips the uploads and the GI/shadow solve; the resolve continues.
The one field resolve carries both key and field sources, so the key-light
shadow parity is **0 px by construction** (deterministic repeat verified). In
the 200-source gate room at 1920×1080 the steady p95 is **3.65 ms** (update
0.055 + render 3.60); the one-time solve is bounded and cached. The exact key
ray and 16-light per-pixel loop are deleted.

**2× emission invariance.** With the scene's own sky, lamps, and cloth
emitters cleared, the field-only 200-source room scales **2.000** under 2×
emission at the converged low-gain setting, with the pass count unchanged
(**13 = 13**). At the high gain the 256-frame static stop leaves the 1× field
under-converged (4.442); the keyed scene's 1.039 is key-diluted, not an
emission failure. The ratio is a whole-field mean, not a sampled subset.

**Stored grade-1 chromatic moment.** The dense cascade stores the direction of
the chromatic flux — each supported neighbour's direction weighted by the
length of its chromatic radiance, normalized by the chromatic gather — with its
relative magnitude, normalized by the neighbourhood chroma spread (standard
deviation), so a uniform chroma offset cancels. `gi_at_surface` adds the
chromatic part of the field along that direction (gain 1.0); the white base
flux stays isotropic, so a perpendicular boundary is unchanged. The white-receiver/red-wall probe measures
**0.95 → 1.64 LSB (Δ +0.69)** with the floor control at **0.00**. Dense path
only; the sparse/chart moment and the 2× ratio remain.

**Sparse temporal cascade.** The sparse update had copied the direct into the
previous-field sample, discarding the Neumann history each 16-frame refresh.
The sparse path now preserves the previous field and adds one Neumann term per
frame (the dense path runs all passes in one update), with the full 256-brick
window resident and a 1.0 first-order moment gain. At production dims
(24×10×30, 144 bricks) the dense/sparse moment parity is **0.87 / 0.79 LSB**
receiver with floor **0.20 / 0.24**. The earlier 0.33/0.67 was the probe's
48×36×48 grid (1296 bricks; the receiver ranked 476), where the fallback was a
neutral analytic coarse. That grid now recovers **0.55** through the coarse
fallback below.

**Two-sided boundary (falsified).** The red/blue slab probe has a white
receiver on each side. The left observer reads red 0.40 / blue -0.20; the right
reads blue 0.50 / red 0.50. The right red is the red panel's own external +x
face: a box `Panel` exposes both outer faces with the same front albedo.
`MaterialSection` already carries `back_albedo` and `two_sided`, but a box has
no single front/back sheet, and `build_gi_albedo` uses one color for both
normal signs. The missing form is a one-sided sheet boundary (front red, back
blue) plus the anti-normal albedo choice in the observed rasterizer. The probe
is opt-in and records the failing gate.

**Anti-normal albedo and side support.** The observed rasterizer chooses
`back_albedo` for a free cell on the anti-normal side of a `two_sided`
boundary, with the cell's side from `dot(cell_center - p0, n)`; the front side
keeps `albedo`. A flat panel inside the sector marks the one cell its plane
crosses solid; a shell panel is already the sector boundary. The two free
sides then carry the two albedos, and the cascade's support bits block the
solid distinction. The strict probe (full-section sheet, one light per side)
reads field left **[10.60, 2.89, 2.89]** red and right **[2.89, 3.01,
10.60]** blue; the rendered receivers are presentation only. The observed
albedo build also decodes the shader's negative synthetic slot
(`-normal.w - 2`), so the back material resolves.

**Coarse fallback.** A non-resident sparse brick used to lose both its moment
and its chromatic radiance: `gi_moment_cell` returned neutral and the coarse
volume was an analytic direct with one uniform albedo. The field now carries a
coarse moment volume written after the coarse cascade, `gi_coarse_update`
reduces the resident sparse atlas (4³ average) into the coarse radiance, and
the sparse gather fills non-resident neighbours from the coarse field instead
of dropping them. At 48×36×48 (1296 bricks, 256 resident) the sparse moment
recovers **0.33 → 0.55**, above the receiver gate; production sparse stays
0.79. The gather normalizer also ignores zero-aperture neighbours, so a
blocked side is absent rather than black.

**Atlas capacity is the field's, not a cap.** The sparse atlas must hold the
room's whole field: a 24×18×36 field needs 270 bricks, so the old 256-brick
budget truncated the table (sorted by z) and dropped **14 bricks — the far
wall and ceiling — every frame**; their surfaces sampled the coarse grid as
dark squares that crawled with the camera (measured `bricks_dropped 14`).
`GI_ATLAS_SLOTS` [8,8,4]→[8,8,8], `MAX_GI_BRICKS`/`GI_BRICK_BUDGET` 256→512,
and the `active_bricks`/`sparse_active` uniform arrays 256→512. Measured
`bricks_dropped 14 → 0`. Dropped bricks are still reported, never hidden.

**Chart-cascade moment and per-cell boundary.** The local `FieldChart` cascade
writes a chart-atlas moment channel with the same chromatic
direction/magnitude, blended by chart coverage. Its albedo is the per-cell
boundary, not the chart's one authored color: observed albedo outranks the
chart, a free cell carries the scene's boundary mean (the transport proxy, so
a chart tints surfaces rather than air), and the chart samples the albedo atlas
with a filtered lookup so a one-cell observed boundary reaches the coarser
chart cell. A uniform chart color has no direction by construction; with a
neutral whole-room chart over the observed red wall the receiver measures
**Δ +0.78 LSB**, floor **0.84** (≤1), against dense **0.87** and sparse
**0.79**. The chart moment is copied to its sample **after** the cascade
solve; the earlier copy left the sampled channel stale. One cascade, one
moment channel, no second transport.

**Scale-invariant grade-1 magnitude and the f16 field.** The grade-1
direction is the first moment of the chroma density; its magnitude is the
concentration `|m| / σ`, where σ is the standard deviation of the chroma over
the 3³ neighbourhood. A uniform low-level chroma offset cancels, so f16's
preserved chroma no longer deflates the direction. The global radiance volumes
(storage, sample, direct) and the chart radiance volumes are `Rgba16Float`;
the 8-bit ceiling is gone; the readback decodes f16 (8 bytes per texel).
Dense/sparse/chart receiver Δ **0.77 / 0.83 / 0.68** LSB with floors
**0.24 / 0.24 / 0.96**. Field-only 2× **2.006**; keyed p95 **10.23 ms**.

**Emitter flatness.** The field-only 1080p gate is flat across the
field-source count: p95 **3.68 / 3.51 / 5.05 / 3.65 ms** at **8 / 32 / 128 /
200** sources, with steady update **0.056 / 0.050 / 0.109 / 0.055 ms**. At 200
sources the isolated field 2× ratio is **2.000** with pass count unchanged
(**17 -> 17**). The single field path has deterministic edge parity **0 px**
(>2) by construction because the exact key/architecture rays and the 16-light
per-pixel loop are deleted.

**Portal and medium map.** `optics_tex` is the volumetric optical medium;
`scatter_support`/`optics_support` project the one support section; the
`caustic_chart` is a separate 2D atlas; `portal_visible` keeps the exact
plane/bounds crossing. The portal open state is cached once per update from
the one support's aperture (`portal_aperture_fractions` → `portal_state`), so
the shader reads a scalar and never samples the aperture per crossing. The
per-crossing read regressed the fixture p95 **7.15 → 10.97**; the GI-grid
projection into the fine scatter/optics supports regressed them to **10.94 /
14.30**. Both remain rejected. The
scatter now rides the one `MediumSection` with the optical grid: `set_scatter`
publishes it, the renderer reads the section's scatter, and the scene uniform
is the compatibility fallback. A caustic is a receiver chart: `receiver_caustic`
selects the first caustic chart whose bounds contain the point; the 2D caustic
map is the layer storage, not a global scene scan. Light field charts are
source volumes and do not stand in for the receiver (the earlier
`chart_caustic` slot map missed any receiver outside every light volume, and
the glass focus is one). F6 is now one support, one medium section, and the
receiver-selected caustic.

**Refractive boundary element and one caustic path (V2.5).** The dielectric
boundary builds the one `CliffordRadiance` element: the Snell versor rotates
the incident direction, the reflection is the sandwich `v - 2n(n·v)`, and the
horizon carries the spherical curvature Jacobian `|det DΦ|^-1`. The CPU
reference matches the vector projection below total internal reflection. At
the glass boundary the trace fills L0 with the transmitted radiance, the
bivector with the reflection sandwich and its weight, and the horizon with the
actual sphere Jacobian at the traced receiver (a parallel-illumination
inference, labelled).

The lens transport now has one curvature law. `imaging_jacobian` is the
finite-conjugate `(1 - receiver/s')^-2`, reducing to `curvature_jacobian` as
the object recedes; it replaces the peak gain stamped across the patch. The
receiver patch is derived from the undeviated light→lens-centre axis and the
projected source radius, not authored: the old patch was on the wrong side and
the bake was empty. A sign error in the CPU exit refraction (outward normal at
glass→air) turned every reverse ray back; `refract` now orients the normal
against the incident ray, and the glass chart bakes 74/4096 texels at its
centre.

Caustics are receiver charts: `receiver_caustic` selects the first chart whose
bounds contain the point, and the per-light `caustic_transport` trace is
removed. The texture sample stays outside the selection loop; a sample inside
divergent control flow measured breakout **35.5 ms** versus **7.9 ms** outside.
The chart is a receiver surface, not a volume: `receiver_y` rides in
`absorption.w`, and the shader rejects points more than 0.08 m from it. A table
section at y=1.70 catches the glass focus; the chart bakes 74/4096 texels with
peak **[1.095, 19.672, 5.049]**, and the glass probe's caustic A/B is **819 px**
(695 ≥16 LSB). The old floor receiver was 6.3 m past the focus and sub-LSB; the
table is now the certified receiver, and the fixture is re-certified for the
section (stream **98753**). The glass forward-splat reference (512² rays from
the light aperture through the sphere onto the receiver plane) matches the
chart's support centroid within **2.5 texels**; the water forward reference
remains green. The green glass sphere is a real volume filter: its material
sets `optical_density` 0.55 (not just a surface tint), so the transmitted room
and the lens caustic are green (peak R 0.32 / G 19.47 / B 3.23; 703 px). The
rim is the body's own darker green, not a blue constant. The heightfield chart
also carries per-channel `ior_rgb` and a triangular `PrismSection`; the prism bakes each channel with the forward splat,
because a Jacobian at the same xz is translation-invariant and cannot encode a
uniform slope's displacement. Red and blue support centroids separate by **6.3
texels**; the 512² forward reference peak agrees within **1.5 texels**. The
point-light splat shares the same `splat_ior` source closure and agrees within
**1.5 texels** at 512². The `lens_radius` implicit type test is collapsed: `ChartBoundary::{Surface, Lens}`
is explicit provenance and `build` dispatches on it; the lens geometry remains
a chart section. A lens chart also refines to a Nyquist-quarter receiver patch
centred on its coarse focus support; the fine chart is inserted ahead of the
coarse chart and selected by containment. A chart's extent is its actual
bounds; the hidden 1 m extent floor is gone. The glass probe measures coarse
**819 px** and fine **718 px**, with the fine spot resolved; the adaptive test
requires the fine support >2× coarse and the coarse peak inside the fine
bounds. V2.5's forward-splat, receiver, and adaptive gates are met. The water
chart shares the same receiver selection and plane rule.

**Micro-form as data (V2.6 first slice).** `MaterialSection.form` is a
`MaterialForm { kind, depth, scale, anisotropy }`; `SyntheticMaterial` packs it
into the sixth shader slot vec4 (96-byte record). The shader evaluates wood
grain, cloth weave, brick chamfer/mortar, and tile grout from the record,
deriving the UV tangent basis from screen derivatives. The wood target is one
board with grain, the cloth crosshatch is visible, and the brick background
keeps its chamfer/mortar. There is no texture asset and no material-identity
branch. The fixture is re-certified for the form change (stream **98753**).
The same record now carries two world-space forms: **`CORRUGATED`** evaluates a
trapezoidal sheet-metal profile with seam lines, paint scuffs, and a rust accent
at the base; **`CONCRETE`** evaluates aggregate, broad mottle, stains, sparse
pits, and a wandering hairline crack. Their frequency is metres, so the shader
uses a world-space height gradient rather than the UV tangent basis. The
generator binds them to the container steel and floor; the surface remains
editable geometry and light, not a baked texture. **Oriented surface evidence
(GEN-C2).** `rheo-algebra::oriented` turns one masked image region into a
Clifford-valued structure tensor: scalar gradient energy, a trace-free bivector
whose angle is the gradient orientation, coherence as the bivector/scalar ratio,
and a projected-autocorrelation pitch. The generator binds the right wall's
measured pitch to `MaterialForm.scale` and `CorridorSeed::surface_pitch`; the
value is observed, not a fit parameter. A low-coherence mask returns no pitch,
so a smooth wall is not given invented corrugation. The probe also reports the
projected profile's **duty** (continuous bump vs sparse seam), its rise/fall
**asymmetry**, and a high-pass **fine_ratio**, and classifies
`Flat / Corrugation / Sheen / Seams / Grain`; coherent sub-tiles keep a
surface's own relief rather than averaging it with windows or a grille. The
walkway ceiling classifies **Sheen**: fine glossy ribbing on sparse structure,
not a panel train. Horizontal surfaces are calibrated through the same
one-point projection: `z = rise / tan(pitch + atan((h/2 - y)/f))`, and the
local `dz/dy` converts the measured pixel pitch to metres. The walkway ceiling
measures **0.657 m**; a `Sheen` class binds the fine sheet form at a quarter of
that structural pitch (**0.164 m**), while the structural ribs remain
sections. At the observed 0.164 m pitch the roof also carries real dark
folds, 0.014 m wide, because that is the finest geometry the 4 m support pages
resolve; at 0.082 m the folds merge. Only a `Sheen` proposal creates them, so
a smooth ceiling is never given invented ribs. The fine form is a material
relation; the folds are real silhouette sections. **The reference is measured
without FXAA.** A photograph is sharp, and a post-AA pass removes the edges the
fit is judging; the reference Oracle therefore renders the authored scene
straight, while the interactive walk keeps its own FXAA. The two are different
observers of the same support, not different scenes. **A traced metal
reflection uses the same relief normal as the shading.** The sheen of a
corrugated sheet is the reflection of the room and windows under the fine
folds, not a material constant; with the geometric normal alone the folds
never enter the reflection. The quality switch is explicit
(`relief_reflections`), so the product can keep its measured p95 while the
reference carries the full sheet. **Relief is one support-wide gain.** `terrain_near_albedo.w`
is that gain; it must be written even when no terrain layer exists, otherwise
every `MaterialForm` is invisible. It is a material relation, not a terrain
child. No shader layout changed.
A calibration surface metric (hf on a photograph) is a
**source-resolution diagnostic**, not an engine gate: the walkway's remaining
red gap is fixed-rectangle composition and its ceiling gap is the observed
support's resolution. Acceptance of such a limit is explicit; the engine gate
is the corpus/generalization, not one photo. **Projective camera evidence
(GEN-C1).** `rheo_algebra::pga::{Line2, Point2}`
provides homogeneous joins and meets. A Hough transform yields long image
lines; pair meets become vanishing points. The corridor z VP and an orthogonal
finite family give `f² = -(vz-c)·(vx-c)`, then yaw/pitch from the z VP. A
synthetic two-pencil case at 100° fov recovers within 2°; the rendered walkway
recovers yaw/pitch within 0.03 rad. The photograph is one-point, so fov is
underdetermined: the proposal is printed with a 70° prior and declined, and the
photometric fit keeps the camera. The second image is also one-point. This is
the mathematically honest limit, not a recovered fov.
**Observed chirality (GEN-C4).** The red region's wall is observed, not
assumed: `red_segment` counts saturated red on both halves, and
`CorridorSeed::mirror` reflects the whole complex in x about the centreline
when the mass is left. A reflection is an isometry, so panels stay boxes,
lights and the sun direction mirror, and camera yaw negates; no section type or
material branch is added. The walkway seed is unchanged and pixel-identical
(right wall); the autumn path target, whose red brick/ivy mass is 59% left,
improves **0.3681 → 0.3514**.
**Outdoor section family (GEN-C5).** A bright top band (observed luma > 0.40)
opens the same support instead of adding a second grammar: the shell is
apertured by a full-height X portal and a Y roof portal, the ceiling ribs and
window wall are omitted, and a hedge, leaning trunk capsules, clustered foliage
spheres and path lamp posts are authored as sections. Canopy and hedge albedos
come from the photograph's top and lower bands. Canopy mass is 14 spheres
(under the renderer's 32-sphere upload cap) plus **220 leaf panels**; the
leaf band carries the silhouette, the spheres the volume. Path width is now a
fit quantity bounded **[2.2, 6.5] m** — length and height remain measured
structure, while one photograph underdetermines the lateral span. The autumn
path fits **0.3340 → 0.3239** at width **3.10 m**; a flat leaf slab scored
**0.3758**. The roofed walkway seed is pixel-identical at **0.2388**, and its
fresh refit lands at **0.2391 / 2.65 m**, so width freedom buys it nothing.
The path remains narrower than the photograph and the leaf panels are flat,
not a full leaf-scale surface; that is the remaining gap, not a renderer
split.
**Section IR and continuous support (GEN-C6).** `build` now compiles a
`SectionSet` — panels, capsules, spheres, lights, portals, sectors and one side
sign — into the `RoomScene`; assembly is one seam. Observed chirality is the
field `side ∈ {−1,+1}`; support openness is the pair `roof`, `open_side` in
[0, 1], and the stronger projection selects the roofed or open family. Legacy
`mirror`/`outdoor` keys parse into these fields. The port is bit-identical:
old and new binaries render the autumn seed with **zero pixel difference**, and
the walkway is unchanged at **0.2388** with hf **13.6 / 69.6 / 36.3 / 54.2**.
The level set remains where discrete section presence meets a continuous
aperture; replacing those two comparisons with per-section activity is the next
IR step, not a new renderer.
**Layered wall planes (GEN-C3).** `rheo_algebra::pga::Plane3` adds a normalized
plane, two-plane meet to a `Line3`, three-plane meet to a point, and three-point
join. The right-wall stack is now one base plane `x = x1` with a single
`WallStack`: steel 0–0.070 m, enamel 0.074–0.094, ribs 0.098–0.138, cage
0.154–0.184, rails 0.144–0.194, near ribs 0.078–0.112. The test asserts all
**12 faces are distinct** and the wall/floor meet is the corridor z line. Panel
code reads the stack; no `panels.push` was added and the observed count stays
**219**. Photo 0.2449 -> 0.2446; second image 0.3261 -> 0.3190. This is a
measured refactor, not a new object system.
**V2.8 geometry boundary (2026-11-21).** The table now uses the shared plank
section (pattern 0, `MaterialForm::WOOD` grain, joints, edge wear), not a
table-only shader. Brick chips are emitted triangle geometry on the outer
boundary (`chip_boundary`) and the cut rim (`chip_cut`), seeded per 0.12 m and
0.075 m cell. The fixed-pose table crop moves hf 41.67 -> 44.80 LSB/px; the
cannon-hole crop moves 19.11 -> 27.52 LSB/px with mean |Δ| 14.57 LSB. The
silhouette now breaks geometrically. The 1920x1080 bench measures 19.55 ms,
**p95 22.81 ms**, so the V2.8 15.6 ms gate remains open. No texture and no
material-name branch.
The micro-form probe also renders a floor grout/mortar close-up, the intact
cloth, and a heavy-section tear: the opened weave is the shell's damage state,
not a decal. The original V1–V9 list is recovered: V1 relief, V2
edge/contact AO, V3 display response, V4 cloth sheen, and V5 glass dispersion
landed; V8 props/wear landed. V9 TAA/supersampling is an **accepted
exclusion**: the exact 2× lattice still supersample measures flat-edge MAE
1.718 vs FXAA 1.419 and real-edge 1.802 vs 1.802, so it is off and `--taa` is
the falsifier. V2.6 is met except V9.

**Delivery sampling and encode.** A recorded clip is a measurement of the
renderer, so the delivery chain may not destroy what the renderer made. Two
rules. (1) *One footprint law, and it is the camera's.* Every procedural term
fades by the pixel's own footprint at two pixels per cycle:
`detail_fade(cycles_per_pixel) = 1 − smoothstep(0.20, 0.40, c)`. The footprint
itself is the observer aperture, `pixel_footprint(p, n) = |p − eye| / (f ·
|cos θ|)` — the camera's angular pixel projected onto the surface — **not**
`fwidth`. A 2×2 quad difference measures the sampling grid, so a term faded by
it changes with the sampling rate and its value is itself noise: the material
then has no appearance of its own, and the joint width wanders per pixel. One
camera, one aperture; the material is a function of the surface point. Albedo
and relief share the fade, so a brick joint or mottle narrower than a pixel is
an area average, not a stipple the camera can crawl across. (2) *Encode as a
constant.* SVT-AV1's default CRF 35 turned brick
joints into crawling blocks; the player encodes at **CRF 22, preset 6**, and
`--ssaa 1..4` area-samples the frame (box filter after the render, HUD and
palette quantiser after the filter). `--record-video` owns its frame directory
and removes it after the encode (`RHEO_KEEP_FRAMES=1` keeps it for a QA diff).
Measured on the two-room walk: raw-vs-encode MAE **1.64**, PSNR **39.0**;
CRF 35 vs 22 on identical frames PSNR **39.51 vs 40.11**.

**Wear as a residual projection (V8).** Soot and a wet floor path are the
same heat/wetness channels of the one support, applied to the boundary albedo:
the `--wear` band measures **0.470** mean luma over 55,469 px. The baseboard is
a wall/floor support-boundary trim, not a prop registry: an adjacent-render
A/B measures **0.327** over 13,615 px at p95 **7.90 ms**. Chipped brick edges
are the cannon rim (23 failed cells, four fragments, six hole faces). The trim
is off for observed-only levels, so the Q2 observed projection is unchanged.
No texture asset and no material-name branch.

**One material relation (V4/V5).** The form's anisotropy is the strand
tangent's weight: the same close-up measures **0.013** mean luma change head-on
and **0.800** at grazing incidence, so the sheen is an incidence relation, not
a cloth switch. Glass dispersion rides the material's own `dispersion` field:
the observed record carries it in `extra.x` (112-byte slot), and the exit law
is sampled at three IORs. A neutral glass measures **0.942** mean |ΔR−ΔB|,
peak **75**, 93,170 px > 1. The tear rim is the shell's torn triangles and rim
band, so the fray is at the mesh/weave scale; thread-scale serration is not
claimed. The alt-fire cannonball fails **106** cloth links and **23** brick
cells with **6** hole faces, and the brick close-up shows a ragged hole with
four fragments. The material/room p95 and fixture
parity remain green.

**One display response (V3).** Transport writes exposed linear radiance into
the `Rgba16Float` scene target; the display pass owns glare, the single filmic
curve, and FXAA. Glare is a quarter-resolution soft-knee bright pass and two
separable blurs, composited before the curve, so a highlight blooms without
hazing lit surfaces and cannot clip beyond the curve's own saturation. The
`--display` A/B on the lamp and the fire at exposures 0.40/0.75 adds 55k–290k
glow pixels with clipped pixels unchanged at 0.000–0.013%, and only +0.008 pt
at fire e0.75. The fixture base image is re-certified because presentation
changed (repeat parity 0 px, base 0 px). The leave/return stream is a separate
open F2.2/F4.2 gate at 373885 px (pre-V3 98753); the display can amplify a
small field delta, so transport and presentation are reported apart.

Still-frame temporal supersampling was attempted as V9: 32 jittered samples
accumulated on one history, with FXAA after the accumulation. It measures edge
MAE **2.233** versus FXAA-only **1.804** against a 2x linear-downsampled
reference, so it does not land. `RoomOptions.taa` is opt-in and defaults off;
`--taa` is the falsifier. The reference is confounded by
resolution-dependent micro-form, so a better edge metric remains open.
Update (2026-12-08): with the probe's relief control the still arm now
passes (on **1.683** < off **2.025**), but a 48-frame dolly motion arm
measures TAA **2.132** ≈ FXAA **2.113** — accumulation keys on the
camera+static key, so live motion/flicker resets it every frame and it
degenerates to unfiltered renders. Default stays off (decided against);
TAA remains an opt-in still-frame tool until history is reprojected by
velocity rather than keyed on stillness.

**Two observers, one field (V2.7 first slice).** `--split` sets a `ViewSet` of
two cameras over one `FieldComplex`; one prepared frame feeds both 960×1080
renders. The active-set digest is **0b27dfeb37cdf089** over 8 pages, residency
8/8, 16 lights, 16 charts, 9/9 sections, dropped 0; p95 **19.39 ms** for the
two-view render. The `rheo.event/1` ledger has 4 processes and 3 transitions;
the observed A/B light transitions leave the inferred fold **Inferred**, and
the shared world stays **Observed**. Two deterministic 300-frame breakout runs
are pixel-identical (**0 px**, score 1/49); the residual leave/return keeps
**0.8144**, exactly its analytic value, and returns to **0.8144** after
eviction. The Q2 `demo1` proof projects **20027/20027** observed triangles,
with 296 water triangles and 4 caustic charts; leave/return restores the exact
4 pages / 20027 triangles / 8 lightmaps with digest **5ec952c677f4f028**.
**Leave/return restores from source.** The fixture's leave/return delta was
**369452 px**; a 300-frame return stayed at **370079**, so it was not temporal
GI convergence. A no-leave control measured **10 px / 8 chroma**, isolating the
leave's transient complex state. A return now rebuilds the one complex from the
authored scene (same sections, same clock) and compares against a fresh-return
control: **0 px / 0 chroma**. The base delta **10 px / 8 chroma** is the
renderer's one-LSB restart floor, identical to the no-leave control, and the
fixture reports **clean**. Transient residency is a projection, not the field:
a return trusts the source, not the cache.

`out/334`/`out/335` pair the split, the 2D breakout, and the 3D fire/water
frame; `out/336` is the engine Q2 BSP frame and the proof card. The
production `q2_render` path carries a heat/fuel residual on the Q2 GI grid:
after 240 steps cell [36,7,36] is heat 0.963 / fuel 0.041, rendered with
20027 observed triangles, 259376 surfels, 28 pages and 4 Q2 water charts
(`out/337`). `Q2_DESTROY` removes observed triangles within a 128-unit sphere of the
hit (page **[-1,0,0]** at **[-128,32,64]**: 160/1228 removed, 1068 kept),
rebuilds the hit page root as one leaf over the kept triangles, and adds four
debris spheres; combined with the residual fire and the 4 water charts, the
production renderer is `out/340`. The page-level removal remains `out/338` as
the historical coarse form. `ResidualStore` records
are `Arc<SectionResidual>`: `branch()` shares them until a write, which clones
only the touched section; the probe keeps the original at **0.8144** while the
branch writes **0.2500**. Pac-Man source-art is **out of scope** (2026-11-21,
user direction). The historical world plate remains evidence — IoU 0.9818 /
MAE 1.317, shifted control 0.6450, coherence 0.648 PASS — but it is not an
engine gate, and no replay/raw-frame work continues. The 2D engine gate is the
deterministic breakout run.

**Realism direction (V2.8): the brick is a field, not a texture.** A brick wall
reads as real when its distinctions vary lawfully: per-brick identity (size,
row phase, small rotation, colour/roughness scatter) seeded by the support
cell; mortar as a real cavity with AO and dust/soot collecting in the recess;
chipped corners on the plane wedge that break the silhouette at grazing
incidence; low-frequency face bow/tilt rather than a normal map; roughness
breakup and contact shadows at the base; world-space brick coordinates with a
per-cell hash so nothing tiles. These are projections of the one material
relation and support, not a bitmap, an imported model, or a material-name
branch. The V2.8 screenshot QA measures current vs candidate at fixed poses
before any of them lands.

**One source buffer, one field resolve.** Every active light lives in the one
light buffer; the resolved field (`gi_direct_at` / `gi_global_at`, including
the Holon support transmission and observed geometry) is the sole direct +
indirect transport. There is no per-pixel light loop, no 16-source key cap,
and no exact key-light or architecture ceiling-spot ray. `RoomOptions` no
longer carries `pixel_lights`, `key_ray_refine` or `key_refine_band`;
`LightSplit` publishes the full active count. In the 200-source gate room at
1920×1080 the steady p95 is **3.65 ms** (update `0.055 ms`, render `3.60 ms`);
the single-path deterministic edge parity is `0 px` and the 2× field ratio is
`2.000` (`17 -> 17` passes). The earlier exact/refined split and its
`4954 px`/`1087 px` A/B are historical evidence only.

**Foundation gate before V2.5 (2026-11-20 review).** V2.5's refractive versors
are written on `CliffordRadiance`; the live field is still an isotropic rgba8
grid with a dense-only chromatic direction. `grep CliffordRadiance crates/`
finds no type, the product renders through the chart/sparse paths,
`HolonMip::build_mip` is used only in tests, and
`optics_tex`/`scatter_support`/`caustic_chart`/`portal_visible` remain separate.
V2.5 therefore waits on V2.4.5: one grade-0/1 element (with a documented grade-2
reduction), the moment in the product paths, an f16 radiance/caustic channel,
two-sided boundary radiance, resident mips, and the V2.1 optics/scatter/portal
unification. Starting V2.5 on the current split would add the seventh lighting
path the standing falsifiers reject. A sparse-atlas audit found that the
active batch was written at table indices while shaders indexed compact
`wg.x`, and the cascade used `wg.x+1` rather than the entry's slot: correcting
both raises the keyed 2× ratio (4.442 → 2.083) and cuts the thin-wall GI
residual (47 584 → 8 646 px). The pass bound is now derived from the uploaded
albedo field (max 0.851) with a 10× solve margin; the static stop waits
`bounces × 16` frames. The bot convergence A/B had been reusing the previous
A/B's field; re-establishing the main field gives **0 px** with `prov
mismatch 0`. The fixture is deliberately re-baselined. Sparse moment
write/sample is proven by readback; the computed sparse Δ is 0.01 because the
field's chroma at the sampled receiver is neutral. The chart-cascade moment,
f16/HDR, and F2 parity remain.

#### What Disappears Instantly in Dzog v2

| Legacy v1 Subsystem | Status in Dzog v2 |
|---|---|
| 16-light direct fragment loop | **Retired after the 200-emitter and edge-parity gates.** All emitters live in `HolonComplex` emission; pixel resolve is $O(1)$ in light count. |
| Per-pixel full-BVH `shadow0` ray (3.3–5.2 ms) | **Kept for the key light until** the cascade's directional visibility + boundary-only leaf refinement matches its edge parity; then retired. The refinement handles penumbrae ($\alpha \in (0, 1)$); the exact ray is the reference. |
| `shadow_field.wgsl` capsule bitmask | **Deleted.** Dynamic capsules/cloth/projectiles are leaf `HolonRegion`s in the same hierarchy. |
| `gi_cascade.wgsl` isotropic 3D grid | **Subsumed** by the directional Clifford Radiance Cascade. |
| `scatter_tex` + `local_scatter_tex` + `FieldChart` atlas | **Subsumed.** Free-space `HolonRegion`s carry medium density and directional $\hat{\mathcal{L}}$; view rays integrate them directly. |
| `optics_tex` Beer–Lambert grid | **Subsumed** into `HolonRegion.optics_ab` / `optics_ba`. |
| `caustic_chart` + `if lens_radius > 0` branch | **Subsumed** by the refractive Snell versor + curvature Jacobian inside the unified transport (with an optional fine-grid adaptive focus chart only where $|\det D\Phi|^{-1} > \theta_{\text{fold}}$, sharing the exact same `HolonRegion` contract!). |
| `portals` AABB visibility hack & `room_id` | **Deleted.** Open doorways are `alpha = 0` regions in `HolonComplex`; walls are `alpha = 1` two-sided distinctions. |

```mermaid
flowchart TD
    subgraph V2["Dzog v2: One Undivided Field-Region Complex (~10 bindings, modular passes)"]
        SRC["Observed Bundle + Dynamic Material Projections<br/>(Bulk / Shell / Coherent Projectile / Media)"] --> HC["HolonComplex<br/>(Leaf Observed/Dynamic + Hierarchical Mips 1..L)<br/>One 64B HolonRegion per active cell:<br/>PGA Plane P_i + [A,B] Distinction + Optics + Material + Memory"]
        HC --> CRC["One Clifford Radiance Cascade<br/>(Space-Angle Duality + Two-Sided Anti-Leak +<br/>Snell/Reflection Versors + Beer-Lambert)"]
        HC --> VIS["Explicate Visibility Pass<br/>(R32Uint Leaf Id + Depth, <0.8 ms)"]
        VIS --> RES["Modular Surface-Medium-Form Resolve<br/>O(1) Clifford Radiance Lookup +<br/>Boundary-Only Silhouette/Mirror Refinement +<br/>Micro-Form Bevel/AO/Weave + Provenance"]
        CRC --> RES
        HC --> RES
    end
```

---

### 3.3 One Generative Pair, Many Effective Laws

The commutator/anticommutator pair is the one generative form; the effective laws are many. Every stratum implements the pair over the same contact algebra with its own Hamiltonian, state, and numerical kernel. The unity is in the generative pair, the contact matrix, and the invariants — not in the discretization. Dzog v2 preserves v1's hard-won discipline: **do not force every physical phenomenon into one scalar PDE.** Instead, every stratum is an explicit realization of Hiley's **Dirac commutator / anticommutator pair** (§6.2) operating on the **same `HolonComplex` contact algebra $C_{ij}$** and **same `MaterialSection`**:

| Stratum | State on `HolonComplex` | Commutator $[H, \hat{\rho}]_-$ (Conservation / Transport) | Anticommutator $[H, \hat{\rho}]_+$ (Eikonal / Degree-0 Form) | High-Coherence Limit ($\kappa \to 1$) |
|---|---|---|---|---|
| **Optical / Light** | `CliffordRadiance` $\hat{\mathcal{L}}$ | Radiative flux balance across $C_{ij}$; Beer–Lambert absorption; ray-tube caustic focus $|\det D\Phi|^{-1}$ | Optical Eikonal $(\nabla S)^2 = n(\lambda)^2 + Q_{\text{opt}}$; Snell versor; dispersion; fold regularization | Crisp reflection ($-P\hat{\mathcal{L}}P$), geometric shadows, sharp refraction |
| **Acoustics** | Hodge 0/1-cochains + certified ROM on $C_{ij}$ | Portal flux conservation + damped modal/reverb decay | Wave phase + aperture diffraction form | Direct ray arrival + early reflections |
| **Continuum Matter** | GPE $\psi = R e^{iS}$ / MLS-MPM / Thin Shell | Mass & momentum conservation; two-way contact impulse | Bohmian form $Q = -\nabla^2 R/R$; strain principal axis (cloth crease); stress ridge (crack propagation) | Rigid projectile / settled debris slab |
| **Enfolded Residuals** | Sparse channels `(heat, wetness, fuel, stress, damage)` | Six-neighbor Fourier conduction / diffusion across $C_{ij}$ | Material relaxation spectrum $\tau$ (analytic decay across eviction); degree-0 appearance projection | Permanent scars, settled wet/dry boundaries, collapsed static spans |

#### 3.3.1 The one transport form: `flux(p, n)`

Every lighting phenomenon is one bilinear form over directions, integrated
against the one support:

$$\Phi(p,n) = \int_{S^2} L(\omega)\, V(p,\omega)\, \max(n\cdot\omega, 0)\; d\omega$$

`V` is **one operator**: the support's visibility, evaluated by the same
ray/segment test a lamp shadow uses (`opaque_occlusion_dir`). `L` is the
**emitter measure**. Nothing else exists:

| phenomenon | measure `L(ω)` | stored state |
|---|---|---|
| lamp shadow | delta at the lamp direction, finite radius | none (the visibility lattice caches `V`) |
| sun | delta on the clock's direction | none |
| sky | constant over the hemisphere (`0.6 zenith + 0.4 horizon`) | none |
| **shadowed ambient / AO** | `L = 1` | none — it *is* the integral |

**AO is a visibility, not a tint.** Ambient occlusion is never multiplied into
albedo at full strength: that double-counts the field's own occlusion and reads
as dirt in every crease. It enters through one blend toward the open field
(`AO_BLEND = 0.75`), applied to the relief cavity, the self-field cavity of a body,
and the ambient sample itself — which is read at two distances along the normal
and mixed, so a crease owns its boundary cell and still sees a little of the open
field. Measured on the generated Q1 room: the shadowed corner lifts 40.8 -> 50.8
luma (+24 %) while the lit floor moves 58.3 -> 62.2, the shadow/lit ratio moves
0.295 -> 0.276 toward the source's 0.246, and the render-gate distance improves
0.288 -> 0.283.
| GI / bounce | the support's own outgoing radiance | the one field |
| caustic | `V` through transmissive support | transport, not a term |

Two consequences are laws, not preferences:

1. **AO is not a feature and is never stored as a scalar channel.** It is the
   constant-measure projection of `V`. `CliffordRadiance.horizon_disp` (mean
   free path to the occluder) is the only place `V` is summarised, and it is a
   field on the one support. A per-texel AO atlas, a page-alpha bake, or a
   per-panel ambient factor is a second carrier of the same operator and is
   therefore inadmissible. Measured: baking sky visibility into the appearance
   page's alpha and multiplying the ambient by it changed V1 from 63.70 to
   63.75 — neutral, because the page already carries the light.
2. **An appearance record names its face.** A fitted form is a pure
   *reflectance*; a page or lightmap is a broad reflectance **whose observed sky
   is already in it**. The flux lights a reflectance, and the face names which
   emitter has already contributed, so *light applies once*:
   `appearance_albedo` returns `(rgb, face)`. The face suppresses only the
   measure the record already carries — never all light. Measured: declaring a
   page pure radiance and not relighting it at all is **falsified** (V1 68.85,
   5/20; edges 0/20) because the page is a smooth multi-view average and the
   form supplies the edge. Video-derived radiance is display-referred: its
   material texels are gamma-encoded raw bytes and its exposure is identity;
   adding a seed exposure or a second sRGB decode darkens interpolated
   observed poses even when exact-view blits look correct.

**Doubling is impossible by construction**, not avoided by a predicate: the
emitter set is summed once, and the face decides whether a given emitter has
already contributed. **One active set** is the emitter set; the sky is an entry
in it, not a mode. **One clock** moves the measures; the operator and the face
rule never change. **Resolution is a cache, not a law**: the lattice answers the
global solve, a keyed surface-resolution cache answers within-panel detail, and
both evaluate the same integral.

Measured on `film` (20 observed poses, styled seed vs authored control):

| build | MAE | edge IoU | SSIM |
|---|---|---|---|
| emitter off (baseline) | **63.70** (20/20) | 0.081 (17/20) | 0.2293 (11/20) |
| sky emitter, reflectance faces only | **62.53** (12/20) | 0.145 (0/20) | 0.2234 (17/20) |
| pages treated as pure radiance (not relit) | 68.85 (5/20) | 0.137 (0/20) | 0.2059 (10/20) |

The pure-radiance reading is **falsified**: pages are broad multi-view averages
and the form supplies the sharp edge, so a page must still be lit. The sky
emitter improves MAE and SSIM in absolute terms but makes the authored control
relatively better at edges, so V1's styled-beats-authored gate does not admit it
yet; it ships opt-in (`--sky-emitter`). The remaining gap is the styled seed's
page smoothness, not the operator.

**The operator must read the reconstruction's own support.** A sky ray is only
as good as the occluders it meets. The reconstruction measures a *point*
support (the dense MVS points carry the pergola lattice); the rasterizer traces
the *triangle* support, which is a coarser projection and does not contain the
slats. Measured on `film`, ceiling panels: the CPU operator over the point
support reads **V = 0.15–0.19**, the shader operator over the triangle support
reads **V = 0.51–0.78**, Pearson **+0.13** across eight panels. The shader
therefore sees an open sky where the footage was shaded. This is not a
quadrature error; it is a *support* error, and it is the reason the visibility
field belongs on the one support (the field lattice built from the points), with
the triangle mesh as a render projection of it — never as a second, coarser
world. Until that lattice carries the point occupancy, the sky emitter is a
labelled inference (`--sky-emitter`), not a measured law.

**The carrier's resolution is the remaining open problem.** Baking the same
operator from the point support onto the shadow lattice (16³ world cells) was
implemented and measured: the shader then reads **V = 0.77–0.86** against the
surface-projected CPU operator's **0.15–0.48** (rank +0.07, 8 panels). A world
lattice at 0.2–0.4 m dilutes the pergola slats, whose period is ~0.1 m, and the
cell centres fall in free space. The law is untouched; the *cache* is wrong: a
visibility field must be **surface-parameterised** (the receiver's own uv), not
a world lattice, because the quantity varies at the surface's texel scale. The
shadow lattice remains the right carrier for *elliptical* emitters whose
variation is smooth over a cell (a distant lamp), not for a nearby lattice.

**Two lawful carriers, one law.** The resolution measurement leaves two
implementations, and the choice is a trade, not a doctrine:

1. **Per-receiver uv field** — a visibility atlas keyed to the support digest,
   sampled by the receiver's own uv. Resolves the surface's texel (the slats),
   static, one provenance (`inferred-occlusion`), one record. The right carrier
   for a captured surface.
2. **Occupancy field of the point support** — one 64³ bit field (0.5 MB at
   0.1 m cells) marched by the same `V` operator the lamp uses. Dynamic (a door,
   a moving sun), support-parameterised, and no bake. The right carrier for
   inference about geometry the triangles do not carry.

Both leave `V` unchanged; only the cache differs. A world *scalar* lattice is
excluded by measurement (16³ reads 0.77–0.86 against the surface's 0.15–0.48):
the quantity varies below the world cell, so the cache must be indexed by the
receiver or by a fine occupancy, never by a coarse world cell.

**Closure, not a second transport.** The exact-carrier and analytic closures
used by generated worlds (architecture bounce, sky visibility, contact AO) are
admissible only under §3.1.4: each must be a labelled moment of the same
$\Phi(p,n)$ over the same support, derived from the seed's material record,
FormSpec scale and emissive measure, with a gate against the GI cascade where
active. A fixed per-style shader constant is a second transport in disguise;
the triangle carrier is a render projection of the one support, never a second
coarser world. AO remains the constant-measure projection of $V$; it is never
a tint atlas. `LightingClosure` now owns the emitter calibration
(`emissive_gain`, ceiling/screen/wall lobe gains), display/GI gains, observed
detail gain and the architecture contrast law (`ambient = 1 + 0.5·pool`,
`direct = 9.2·light_gain·pool³`, where `pool = 1 − measured flatness`); the
renderer receives them as `RenderCalibration` in `holon_params.arch7/arch8`.
Horizontal architecture emitters select their lobe by measured emitting area
(compact sconce to display panel smoothstep), closure support slots follow
carrier orientation, and feature coloring/decal classification follow measured
emission/support rather than role ids. Carrier descriptors are explicit
producer data: `material_form_descriptor` resolves measured material forms
(0 masonry, 1 timber, 2 accent, 5 rib, 9 panel, 10 door), while each
architecture producer selects its carrier descriptor (floor, ceiling, lamp,
trim, reveal, decal, screen, rib, accent, vent, machine, wall stock) at the
emission site. Unmeasured-form carrier priors preserve the measured scales
and renderer profiles with no role-indexed table. `descriptor_profile` takes
only the carrier descriptor/material form (`ROLE_FALLBACK_PROFILES` is
deleted), and the play grounding pass preserves each carrier's explicit
descriptor when it swaps in the observed-start material p-set (keeping raw
measured `material_form` for identity), so luminaires remain luminaires in
any wall p-set form. Measured door form stays authoritative in
`SurfaceForm::from_carrier`, with the explicit luminaire closure retaining
its lamp identity. Unmeasured descriptor fallback priors are data only:
measured carrier fields always override them.

**The gauge is not observability.** SfM recovers a world only up to a similarity;
the metric scale is a separate inference. The engine's prior is the camera's
height above the dominant floor plane, which is an invariant only on a level
floor. Measured on a multi-level course: `scale` holdout error 307 %, and the
robust/local variants fail too. A seed therefore requires either a level floor
(a capture property) or a second metric anchor. Registration success is not
metric success, and a gate must report them separately.

**The occupancy carrier is in.** The point support is bit-packed over the room
box (one bit per cell, cell = the support quantum or the budget's finest,
whichever is coarser), written into the visibility buffer's sky slot, and
marched by the same `V` operator the lamp uses (Amanatides–Woo). One slot, one
operator, one support: no second buffer, no second binding, no world scalar
lattice. The seed builder bakes it from the evidence's points; a seed without
one falls back to the triangle-ray operator, so nothing shipped changes. The
shader and the baker derive the dims from the same rule (`ceil(extent / cell)`),
so the field has exactly one description.

**One dense support serves the gauge and the field.** The metric scale and the
visibility carrier are different questions about the same body of evidence, and
they fail together for one reason: the sparse MVS cloud has no point under the
observer and no surface in the cell. The law: the seed's support is the **TSDF**
when the pipeline produced one; the sparse cloud is a projection of it (and its
fallback). Measured: the observer gauge passes the film at **0.3974 m/unit**
(plane gauge 0.3791, 4.8 % apart; holdout 0.91 %; shuffled control +6.0 %), and
fails Hero Mastery and the Overwatch range only on density — **87/101 and 13/33
cameras have no support point beneath them**. A level floor is no longer the
requirement; **density** is, and density is a pipeline stage, not a capture
accident.

**The code's ambient terms now meet in one accessor.** `shade` had four light
paths and one `field` accumulator shared between the ambient terms and the
per-light transmission term — the reason every emitter needed a flag. Stage 1
extracts `surface_flux(p, n, albedo, observed_light)` (GI field, receiver
caustic, sun lobe, sky emitter) and gives the transmission its own accumulator,
which joins the flux once after the loop. V1 is **bit-identical** (63.70 /
0.081 / 0.2293, 20/20) and the cross-game smoke is 5/5, because the film seed
carries no transmission and the ambient order is unchanged. Stage 2 is the real
collapse: the direct lights become entries in the same emitter set (they carry
specular, spot and glass), retiring `observed_light` and `sky_params.x`.

**The collapse is in: one delta transport over the active set.** `shade` now
reads ambient through two measures and directional light through one loop:
`ambient_field(p, n, albedo)` (the GI boundary and receiver caustic — a field
needs no direction), `sky_flux(p, n, observed_light)` (the constant measure over
the hemisphere, its membership decided by the face), and a single loop over the
**active set** whose last member is the sun — a delta at infinity, no falloff,
one exact shadow ray. A face that already carries the sky is expressed as the
sky emitter's absence, not as a shading branch. Measured: V1 **bit-identical**
(63.70 / 0.081 / 0.2293, 20/20) and the cross-game smoke **5/5** with unchanged
luma, because the film's transmission is zero and the sun keeps its exact
mathematics. The next increment is to give the sun the loop's specular and
glass blocks (an appearance change to measure), not to add another path.

**One shading law, one mode.** `shade_cheap` was a second, cruder lighting law
for secondary rays, and it had drifted: it omitted albedo on the transmitted
light and applied the sun to the base instead of the flux. It is deleted.
`shade` now takes `cast_shadows`; a secondary ray uses the same law with the
shadow strata, the optical transport and the sun's shadow ray skipped — the
difference is one predicate, not one function. The engine cannot have two
lighting laws that disagree, because there is only one.

**A delta emitter carries both faces.** The sun was diffuse-only; as the last
member of the delta loop it now carries the same specular lobe as a lamp, with
no falloff. Measured on the film: V1 MAE **63.70 → 62.81**, SSIM **0.2293 →
0.2313** (wins 11 → 12/20), edges unchanged; the cross-game smoke stays 5/5.
A visible change that improves the grounded metric is the test an emitter's
completeness must pass — not the fact that the code compiles.

**The carrier ladder is one ladder.** A visibility query now selects its
carrier by what the world carries — the field's coarse stratum, the observed
triangles, the dense point support — and every emitter asks the same question:
`opaque_occlusion_dir` ends with the point-support march a sky ray already used.
Measured neutral on the film (lamps rarely meet a coarse support), and inert
elsewhere because the carrier is gated on the seed publishing one. The ladder
is a property of the world, not of the emitter that happens to be asking.

**Standing falsifiers.** (a) If a per-panel scalar ambient factor explains the
within-panel residual, the measure law is wrong; measured `r = +0.40 (n = 9)`,
so it is refuted. (b) If a page-carried seed improves when a second visibility
carrier is multiplied in, the face rule is wrong; measured neutral. (c) If the
emitter's per-panel delta does not follow the baked visibility ordering (open >
occluded), the quadrature or the face rule is wrong.

**Unification of `form` (v1 §15 → v2):**
Every consumer remains strictly **degree-0 in amplitude** (uniformly scaling radiance, height, stress, or density by $c$ leaves normalized form and `form_gain` invariant). In v2, the native form operator is no longer scattered across ad-hoc helpers:
- Scalar fields (water height, terrain, damage, medium density, strain): normalized curvature/gradient (`form::sample`).
- Refractive transport: curvature-derived inverse ray-bundle Jacobian $|\det D\Phi|^{-1}$, regularized by finite emitter solid angle and optical form $Q_{\text{opt}}$.
- Radiance cascade: directional coherence $|\mathbf{J}| / L_0$ and relative spectral contraction $a_{\max}^n < \varepsilon_{\text{rel}}$.

**D2 sync 2026-12-16 — one transport form and closures.** The five analytic
moments remain registered (`transport_moment.rs`, B1) with named fixed priors:
aerial haze, luminaire/trim `MaterialClosure`, and `LightingClosure` are
seed-derived; production applies seed lighting even when a stale bundle
`.fit.json` exists (fit lighting requires `RHEO_FIT_LIGHTING=1`; env overrides
still win). Observed ceiling-lamp emission gain (`4.0`) makes seed fixtures
participate in localized transport. Field-texture material pages choose tiles
from stable seed material luminance, preventing per-pixel swatch flipping.
B4 moment agreement passes probe-image, full-resolution 96×54 CPU image diff,
temporal drift and GPU cascade parity (1991/3200 cells, mean_abs 0.000878,
relative 0.001042 vs tol 0.020/0.25); B5 single-world static gate passes 9/9.
Remaining uncertainty: the CPU field transport is slower than the analytic
closures on the measured fixtures and remains a comparison oracle rather than
the production path.

#### 3.3.2 The Region-Integral Resolve Law: the pixel is a p-set

**The law.** The render's fundamental observable is not a point value; it is the
**p-set** of Bohm–Hiley (§15.10, eqs. 15.21–15.25): the integral of the
appearance field over an extended region, invariant under dual enfoldment of
field and region. A camera is an idempotent $P$ ($P^2=P$); the pixel is a
region $R$; its value is the Clifford trace

$$L_{\text{pixel}} = \frac{1}{|R|}\int_{R}\phi_{\text{appearance}}
   = \sum_i \text{cov}_i\,\phi_i, \qquad \text{cov}_i = \frac{|R \cap \text{surface}_i|}{|R|},$$

where $\text{cov}_i$ is the **fraction of the pixel footprint covered by
appearance $i$**. A boundary between two appearances is a **partition of
unity** — a pixel straddling a seam renders $f\,\phi_A + (1-f)\,\phi_B$ — not
a jump. The point sample is the degenerate limit $\text{cov}\in\{0,1\}$; the
sub-pixel shimmer is the error of that degenerate approximation at
discontinuities.

**In the algebra.** $\text{cov}$ is the grade-0 contraction of the projected
boundary wedge with the pixel cell — the projective *area* of the surface's
footprint $\cap$ the pixel region. It is the same object the trace extracts
(§2.3): grade 0 = fluence/coverage, grade 1 = flux/direction, grade 2 =
concentration/orientation. Form, not magnitude: the coverage is scale-invariant
exactly as $Q=-\nabla^2R/R$ is; and it is the **form term $Q_{\text{opt}}$ at
the resolve stage** — a seam is a miniature caustic fold, regularized by
coverage precisely as $Q_{\text{opt}}$ regularizes $1/J\to\infty$.

**Why one law suffices.** The measured decomposition of the OW interior wall
(sub-pixel phase variance, p99 over 8 phases) is:

| render | walls p99 |
|---|---:|
| constant shade (no lighting) | **0.0** |
| constant albedo 0.5 + lighting | 3.8 |
| constant albedo 0.1 + lighting | 12.1 |
| per-patch fitted albedo + lighting | **51.6** |

The physics is clean; the **discontinuity of the explicate representation** is
the artifact. The same law resolves every source at once, because they are one
source — a point projection of a discontinuous explicate:

| artifact | what it is | resolved by |
|---|---|---|
| page minification | sub-region texel detail | integral over $R$ |
| procedural micro-form | sub-pixel form | integral over $R$ (`detail_fade` is its scalar case) |
| patch-albedo seam | contact-matrix boundary jump | coverage blend over $R$ |
| specular lobe edge | high-$Q$ caustic fold | integral over $R$ |
| silhouette | geometric boundary | coverage over $R$ |

**Generator and render are the one generative pair.** The reconstruction *fits*
the field (implicate); the render *projects* it onto regions (explicate). The
seam exists only because the generator emits a **per-triangle mean** (a
piecewise-constant explicate) and the render **point-samples** it. The
unification is not a patch to either side; it is both sides speaking the
field–region duality: the generator emits a **continuous appearance field on the
one support**, keeping the patch identity as **provenance** (a contact-matrix
row, addressable for join/relight), never as a shading step; the render resolves
it by the region integral. Identity is provenance, not type.

**Falsifier.** If coverage-weighted resolve cannot reach walls p99 ≤ 12 (the
per-surface residual) without an analytic term, the boundary needs the
**projective area of the projected edge** — the full $C_{ij}$ contraction, not a
2–4 tap bundle. Measuring which was required is the test. The control is
constant shade at 0.0 (the physics floor); a value near it certifies that no
explicate seam remains.

**The law is confirmed by the brute-force integral.** `rheo-play --ssaa N`
(render at $N\times$, box-downsample) is the region integral made literal. On the
OW interior, 8 sub-pixel phases, luma variance p99 by band:

| integral | walls | ceiling | floor |
|---|---:|---:|---:|
| point sample ($1\times$) | **51.2** | 8.5 | 0.2 |
| $2\times2$ box | **18.0** (−65 %) | 6.0 | 0.2 |
| $3\times3$ box | **13.2** (−74 %) | 5.9 | 0.2 |

The residual at $3\times3$ is genuine sub-pixel detail, not a seam. So the
region integral is the correct law, and the remaining engineering is to make it
**adaptive** — fire the extra sub-region samples only where the footprint
straddles a boundary (Attack 2's silhouette refinement) — rather than $N^2$
rays everywhere. `--ssaa` is the shipped quality knob until that lands.

**Time law.** The resolve adds no per-object clock and no second support; it
reuses the footprint the shader already computes (`fwidth`/`dpdx`). The cold
compile and p95 are measured before and after each phase (`tasks.md` T0), so a
slow shader is caught at the change, not at the gate.

---

### 3.4 Modular Explication & Micro-Form (Solving CAD-Flatness & Shader Bloat)

In v1, `room.wgsl` combined primary ray tracing, visibility, 16-light shading, shadows, GI, scatter, caustics, glass, metal, and procedural brick relief into a single 4,384-line shader — causing register spilling and 412 s cold compiles.

Dzog v2 factors rendering strictly along Hiley's algebraic boundaries into **four tiny, independently cached WGSL modules** (<400–600 lines each):

1. **`visibility.wgsl` (Explicate Slice):** Rasterizes static observed leaves (`R32Uint` `holon_leaf_id`) + traces sparse dynamic/implicit leaves only on uncovered/closer pixels. Zero material or lighting code.
2. **`holon_mip.wgsl` (Hierarchical Renormalization):** Bottom-up dirty-brick aggregation of PGA plane $P_i$, distinction $[A, B]$, aperture, extinction, and emission.
3. **`radiance_cascade.wgsl` (Clifford Transport):** Coarse-to-fine directional Clifford Radiance Cascade across `HolonComplex` levels with two-sided distinction anti-leak, reflection/Snell versors, and Beer–Lambert media.
4. **`explicate_resolve.wgsl` (Boundary Form & Presentation):** Reads the resolved `holon_leaf_id` + `CliffordRadiance` + `MaterialSection` + `EnfoldedMemory`:
   - **Automatic Edge Bevel & Contact AO from $C_{ij}$:** Whenever two adjacent `HolonRegion`s meet at a non-zero dihedral angle ($P_i \wedge P_j \neq 0$), the wedge product $|P_i \wedge P_j|$ directly yields the geometric crease/corner edge and contact occlusion — **zero decals, zero screen-space SSAO halos!**
   - **Data-Driven Micro-Form:** Brick chamfer/mortar, cloth weave anisotropy, wood grain, and wear are evaluated as compact **Material Form Descriptors** (uniform data, zero per-material uber-branches) on un-tessellated regions, while displaced/tessellated observed regions disable redundant shader relief (one consumer of the height relation!).
   - **Single-Pass Volumetric Integration:** Marches the view ray through free-space `HolonRegion`s reading the exact same `CliffordRadiance` $\hat{\mathcal{L}}$ (automatic sun shafts, bulb halos, smoke absorption, and fire emission — no billboards, no separate scatter pass!).
   - **Provenance Output:** Writes the `Rgba8Uint` provenance channel strictly obeying the join lattice (`Observed` never upgraded; zero-contribution field never taints an observed pixel).

#### Measured cold-compile law: call-site multiplicity, not line count

The 2026-11-20 cold-cache profile changes the V2.0 shader law. The 4,469-line
module's deferred pipeline was **299.1 s of a 300.4 s cold compile (99.6%)**,
while every compute pipeline in the same module compiled in **9–226 ms**. The
cause is not line count or the 16-light loop: NVIDIA OCG statically inlines the
whole non-recursive call graph, and every duplicated call site duplicates the
observed-BVH stack loop. At `1897bf1`, `fs_deferred` expanded to **39× `shade`,
74× `trace`, and 458 BVH `stack[32]` loops**. Isolation probes measured the
decomposition: BVH and lights dead **3.85 s**; BVH dead, lights on **7.50 s**
(the entire 16-light loop is **3.65 s**); full **299.1 s**. Collapsing the
deferred to one `shade_hit`, one `surface_split`, one primary `trace`, one
`trace_observed`, and one traversal loop per BVH copy cut it to **35.9 s
(8.3×)**. A single data-dependent `observed_glass` thin/volume ray queue then
cut it to **22.34 s** (**13.4×** from 299.1; total cold **23.2 s**, **12.2×**
below 283.6; warm **188.5 ms**), with **0 px** fixture/bot image difference.
The design law is therefore:

1. The resolve keeps **one static call site per heavy kernel** (`trace`,
   `shade`, `trace_observed`); never duplicate it per material branch.
2. Secondary rays go through **one dynamic-count queue** or a stencil-gated
   secondary pass, not per-material copies.
3. Each BVH has **one traversal loop** with a dynamic slot count, not a paged
   and a single-root copy.

Moving `fs_deferred` to another file does nothing (Naga already dead-code
eliminates per entry point). The remaining glass/metal/sky copies belong to the
stencil-gated secondary pass (Stage B); the cold gate itself is met.
The first real module split has landed: the deferred pipeline compiles a
generated **resolve-only** module from the one `room.wgsl` (declarations +
helpers + `vs` + `fs_deferred`), while the full module remains for compute and
diagnostics. Source **129,247 vs 166,811 bytes (−22.5%)**, deferred warm
**72–77 ms**, total warm **214–218 ms**, cold **24.46 s** (≤28 s), fixture
parity 0. The transport leg has landed too: the nine compute pipelines compile
a generated transport module (same declarations/helpers + the compute entries),
**137,843 vs 166,811 bytes (−17.4%)**. The observed gbuffer uses
`room_observed.wgsl`; the capsule/sphere depth pipelines use a generated
visibility module (**131,553 B**), and the merged/base/trace/raster/debug
entries use an **opt-in diagnostic module** (**138,823 B**) created only by the
diagnostic/debug constructors. The product no longer creates the full module;
warm creation drops to **220.8 ms** (≤250 ms), combined cold remains **24.75 s**
(≤28 s), and `--e1` runs from the diagnostic module. The primary/secondary pass is now a **depth-mask gate**. A same-entry
`fs_deferred` primary with a fragment `discard` plus a stencil `Replace` fails
on this driver: the stencil write executes for discarded fragments (measured
bot diff 3764 px, GI control 3676 px). WGSL cannot write stencil from a
fragment, so a lazy `fs_secondary_mask` prepass writes **1.0** for opaque and
**0.5** for glass/metal; the full-screen vertex depth is **0.75**; the lazy
primary tests `Less`, the lazy secondary `Greater`. Bot image diff **0 px**,
`prov mismatch 0`; fixture parity 0; thin-wall/GI exact; stress **15.49 ms**;
breakout 1/49 p95 6.50; cold **23.85 s** (≤28); warm constructor **211–213 ms**
(≤250). `gi_update_sparse` compiles in **0.226 s** with six BVH loops; that is
the target size for the final transport resolve.

#### Measured micro-form law: the pitch is measured, the fallback is authored

The micro-form is one relation with two sources and one precedence. A material
form is `{kind, depth, scale, anisotropy}`; `scale` is **cycles per metre**, and
the brick pitch is its reciprocal. So the shader has exactly one pitch function:

```text
brick_width(form) = clamp(select(authored_pitch, 1 / form.scale, form.scale > 0), 0.08, 2.0)
```

No branch at a call site, no per-material table. An observed panel whose fit
declared a scale renders at the measured pitch; a panel with no measurement
(including every authored pattern-3 panel) keeps the authored pitch. The first
attempt read `1 / max(form.scale, 0.05)` unconditionally, which silently
re-sized every **authored** brick wall: the fixture caught it as
`base image mismatch 545144 px`. With the fallback restored, fixture parity and
base are **0 px**, and the observed wolf/film seeds keep their measured pitch.

The audit is the shader's own IR, not the driver's JIT: `scripts/timing.sh`
records `docs/ledgers/timing.tsv` from `examples/shader_cost` (naga module
lines/functions/expressions/statements + validate ms), the incremental build,
the fixture p95 and the breakout p95. Threading the pitch through
`brick_local`/`brick_cell`/`brick_chip`/`room_relief`/`brick_color` costs
**+42 expressions (+0.27%) and +16 statements (+0.2%)** over `HEAD`, inside the
+2% budget. The driver JIT is reported but never gated: it is a cache property,
not a code property.

---

### 3.5 World Simulator & Game Engine: Time, Memory, Groupoid, and Multi-Observer

A world simulator that only renders pretty static rooms is a tech demo, not an engine. Dzog v2 brings Hiley's process ontology all the way through **simulation, gameplay, AI planning, and multiplayer**:

#### 1. Time as a Moment (Enfolded Past + Adjacent Possible)
- **One Clock, Material Relaxation Spectra:** No object owns a timer. Every residual (heat, wetness, fuel, stress, acoustic tail, optical afterglow) decays analytically on the one clock via its `MaterialSection` relaxation time $\tau$.
- **Persistence Across Streaming (`Stale` Memory):** When a page leaves the `ActiveSet`, its sparse residual cells and support deltas (breaches, settled debris, scorched walls, wet floors) compress into the bounded `ResidualStore` keyed by section provenance. Revisiting that region 5 minutes later analytically advances `exp(-dt/tau)` and unfolds the exact decayed history — **a living world never resets when you look away.**
- **Counterfactual Branching (Adjacent Possible):** Forking the world to test 8 candidate bot actions or AI world-model interventions copies **only the compact `ActiveSet` delta** (copy-on-write over frozen pages), tagging the branch `Hypothesized` / `Predicted`. Both alternatives share the exact same observed present and hidden evidence — guaranteeing fair causal intervention comparisons (`docs/philosophy.md` §8).

#### 2. The Brandt Event Groupoid (Composition Without Scripts)
Every causal change in the world is an algebraic morphism in `EventGroupoid`:

```text
Process     { id, holon_key, material_id, provenance }
Transition  { source: ProcessId, target: ProcessId,
              relation: Contact | Impulse | Dent | Tear | Fracture |
                        Emit | Refract | Portal | Ignite | Wet | Dry |
                        Consume | Collapse | Spawn | Phase,
              clock, support_delta, provenance }
```

- **Partial & Associative:** `[A -> B] · [B -> C] = [A -> C]` iff target matches source.
**Bound pattern vs agentive process.** A wall torch and an enemy are not two
engine types. A torch is an emission residual bound to a fixed region support
with a steady or periodic transition. An enemy is a process whose support moves
and whose transitions are selected by a policy over its observations. The
difference is support ownership and agency, both carried by the `EventGroupoid`;
a torch knocked loose changes support ownership, not class. The renderer never
sees either name: it resolves geometry, appearance, and provenance. No
`AnimatedAsset`/`Actor` branch is permitted, and no policy layer lands until a
scene needs one.

- **Emergent Chains Without Per-Game Scripts:**
  - *Fire arrow hits wet cloth over a dry wooden bridge:* `Impulse` → `Tear` (opens aperture in `HolonComplex`, light/wind stream through) → `Heat/Fuel` deposit (blocked on wet cells, ignites dry wood once `heat >= 0.5 && wetness < 0.25 && fuel >= 0.05`) → burning wood cells emit into `CliffordRadiance` (casting dynamic flickering shadows & shafts!) → `Consume` erodes structural links → `Collapse` severs load path ($\kappa \to 0$) → bridge falls and promotes to static settled debris!
  - Zero `FireArrow`, `WetCloth`, `BurnableBridge`, or `Flame` engine types! Every transition is a lawful relation over `HolonRegion`, `MaterialSection`, and `EnfoldedMemory`.

#### 3. Conditioned World vs. Agentive Game Law (2D & 3D Generality)
- **The Field makes the world *conditioned*** (light, shadows, acoustics, material failure, wetness, fire, flow).
- **The Game Law (`field_law` + Program Store) makes it *agentive*** (rules, scoring, progression, NPC schedules/policies, player input, discrete block transitions).
- **Dynamics-Class Participation (Zero Genre Bias):** A discrete 2D game (Pac-Man, SMB3) runs on the exact same `HolonComplex` with $d_z = 0$ and dormant 3D cascade, passing rail and bot gates with 1:1 native pixel-art palette quantization; a field-rich 3D game (Quake 2, Doom 3, archery range, outdoor terrain) activates full 3D `CliffordRadiance` and continuum material projections. No game name ever appears in engine code.

#### 4. Multi-Observer & Multiplayer as Shadow Manifolds
- Every observer — player camera, split-screen viewport, AI vision sensor, or remote network client — is a **`FieldView`** (an observer idempotent $\varepsilon' = g \varepsilon g^{-1}$ over the one `HolonComplex`).
- **One simulation `ActiveSet`** per world replica covers the union of all observers; per-view frustum/importance culling restricts only **render residency**.
- Client prediction runs as a `Predicted` counterfactual branch reconciled against server authority via `SectionProvenance::join` (which never upgrades a prediction to `Observed`).

### 3.6 The Implicate Order as the Primary Constraint

Bohm & Hiley's implicate order is not a second field. It is the undivided whole
— the holomovement — in which every part enfolds the whole. The explicate order
is the relatively stable, divided order of forms in space and time. The book's
wavefunction, `Q`, `∇S`, the hologram and the ink drop are *representations* of
the implicate order; they are not the implicate itself. The caustic, the
refraction, the shadow and the particle path are explicate: divided, visible
forms. **The implicate has no division.**

The engine's one field is a classical *representation* of that order. Its chain
is:

> **implicate whole** (undivided) → **subtle representation** (the field's form:
> ψ, `Q`, `∇S`, the region/contact complex) → **explicate forms** (geometry,
> particle paths, light, caustics, refraction, shadows).

The renderer can show the *relationship*; it cannot show the implicate itself as
an image. A visible form is already explicate. The current one field is faithful
to the *order* of the whole (one support, one active set, one provenance, one
clock) and to the pilot-wave law (`bohm.rs`: guided fringe contrast **1.000** vs
classical **0.071**). Since 2026-12-11 the demo renderer also takes its coarse
support from the region/contact complex, not an authored support table:
`--prespace` and `--prespace-outdoor` reproduce the authored support
**bit-exactly** (7200 cells, 0 aperture difference, **921,600 / 921,600** pixels
identical). Observed bundles publish no pack, so their frame support is used
exactly; a unit test pins that fallback. The structural frame now also has an
explicit record: `EnfoldedFrame` owns the clock, support, aperture, pages,
brick stats, active set, probes, and page counts; `unfold` produces the
structural frame and `enfold` returns the record. The record is stamped by the
demo's `SimClock` (`prepare_at`: step **240**, dt **1/120**) and carries
per-region provenance: resident pages are observed, stale pages are labelled
stale, unknown pages are an absence. The remaining gap is the *movement*: one
3D `PilotField` law now guides the two-slit body, the capsule row, the swarm,
the projectile section, and the common-mode drift of bulk and cloth; per-node
flex under the field is the remaining refinement. Provenance now has a sparse
per-region record (origin, generation, last-used, age); parent chains and
residual decay history are the remaining provenance refinement, not a second
channel.

**The five elevation principles.**

1. **Pre-space primary.** The primary state is the region/contact/aperture
   complex (`HolonComplex` / Field–Region Complex); the support and cells are
   derived samplings. The renderer's field, light, and geometry are projections
   of the complex. A cut, a breach, or a tear is a relation in the pre-space,
   not a voxel edit. With the complex as authority there is no second support
   table to desync from physics or lighting: the same relations project to GI,
   optics, and fine supports at their own resolutions. The grid is a view, not
   the world; an exact continuous boundary is likewise a lawful explicate
   projection of the complex, never a second authority (§3.1.4).
2. **Unfold/enfold explicit.** The one generative pair (commutator /
   anticommutator) is the frame operator. The enfolded state is the observed
   pages + provenance + active set; the frame is its unfolding; the one clock is
   the unfold/enfold cadence. The past is enfolded in the record; the frame is
   the explicate present.
3. **Pilot wave for matter.** The field's form (`Q`, `∇S`, the phase) guides
   matter as well as light: bodies, capsules, cloth and beables ride the phase
   gradient; the field carries form only, and the bodies book their own power.
   The `Madelung`/GPE/`bohm.rs` law is the engine's guidance, not a probe beside
   it. **First increment:** one **3D** `PilotField` trait exposes `∇S`;
   `GuidedBody` RK2-advects in 3D, `TwoSlitPilot` executes the degree-0
   amplitude law, and `SwarmField` implements the same trait. The two 2D
   carriers are fixed-axis projections of the one 3D field, not a second body
   type. `ProjectileSection` carries a guidance velocity alongside its own
   velocity, and `FieldProjections` carries the optional pilot field, stamping
   every projectile's guidance each clock tick. Bulk bodies and shells are
   translated by `∇S` at their section centre, with positions and previous
   moving together so their internal velocity is unchanged. A projectile's
   energy remains its own while the field supplies direction. `--pilot-body`
   measures 240 capsules guided to the screen: fringe contrast **1.000** vs
   classical **0.000**. The matter loop now covers capsules, projectiles, bulk,
   cloth and the swarm; per-node flex under the field is the remaining
   refinement.
4. **Provenance as the enfolded record.** The provenance channel carries the
   whole's history and relations per region/pixel. The render is the unfolding;
   "observed never upgrades" is the implicate's discipline. A zero-contribution
   pixel stays `Observed`; an inference is labelled; the record is the enfolded
   past.
5. **Whole consistency as an invariant.** The contact algebra, the one support,
   the one provenance and the one clock enforce the whole; the local forms are
   derived. The nonlocal whole is the primary constraint, not an emergent
   accident. **Landed:** `HolonComplex::contacts` derives the face-adjacent
   relation (transmission, boundary, weaker provenance join) from the one
   complex; `contact_between` is symmetric; `contacts_at(scale)` is the coarse
   projection (minimum transmission, any boundary, weaker provenance join).
   The complex clock and the projection clock advance together. `--contacts`
   measures **24273** contacts, **64** blocked, **6008** coarse, provenance
   observed/inferred/other **24273/0/0**; outside-support, >4-plane and
   inferred→observed upgrades are rejected, while a weaker edit is accepted.

**One order, many lawful projections.** The undivided whole is not a grid; the
`HolonComplex` is its subtle address/contact representation, and the cell
lattice is only one explicate sampling of it. Many representational projections
may be derived from the same authority — exact continuous boundaries,
micro-forms, harmonic appearance, triangle carriers, GI probes — provided each
is generated from seed/complex invariants and its
support/contact/aperture/provenance agrees with the complex (§3.1.4). This is
the book's implicate/explicate relation applied to the generator: unity is in
the whole and its order, not in forcing every explicate form through one
discretization.

**The unfold/enfold record.** `EnfoldedFrame` is the structural state of one
moment: the one clock (`FieldFrame`), its cadence (`FrameMoment`: step and
dt), the support and aperture, the observed page snapshot, the per-region
provenance, the brick statistics, the active set, the probe section, and the
page counts. `EnfoldedFrame::unfold` materializes the structural frame;
`PreparedFrame::enfold` returns the record. `FieldScene::frame_from_table`
builds the record and unfolds it, so the frame is a view of the record rather
than the record being a copy of the frame. `FieldComplex::prepare_at` stamps
the record from the demo's `SimClock`; an observed-bundle caller without a
clock passes `None`, which is a labelled absence. Per-region provenance maps
resident pages to `Observed`, stale pages to `Stale`, and unknown pages to
`None` (absent), never to an inferred value. Observation sections (lights,
medium, materials, dynamic, shadow, meshes) attach to the unfolded frame and
are deliberately absent from the structural record; their absence is a
labelled `None`, not a default. `--enfold` measures the round-trip: clock
epoch, step/dt, support, aperture, pages, provenance, brick stats, probes,
page counts and the structural active set all match. The record is structural;
a full observation-section round-trip is not claimed.

**The provenance record.** The per-pixel channel is a projection, not the
source. `ProvenanceRecord` is the sparse per-region record:
`key`, `origin` (`Observed`/`Stale`/absent), `generation`, `last_used`, `age`,
and `parent`. `EnfoldedFrame` and `PreparedFrame` carry the records; resident
pages map to `Observed` with age 0, stale pages carry their age, unknown pages
are an absent origin. `parent` is `None` today, a labelled absence, not an
invented relation. `--enfold` reads generation 4, observed/stale/absent
**4/4/0** and max age 1; `--bot` keeps **prov mismatch 0** and the
zero-contribution frame clean with **921600** field-provenance pixels and
**108784** stale pixels. The record is current-generation; parent chains and
residual decay on return are the next refinement.

**Observer-attached substructures.** The HUD and the held viewmodel are
not world geometry and not mere cutout masks. They are observer-attached
Holomovement substructures carried by the same p-set/contact/material/page/
projection machinery as the world: viewport-attached UI regions and
camera-local held-item regions, each with its own observed/inferred invariants,
local motor/animation and alpha/coverage distinction, linked to the observer
frame by an explicit attachment relation (screen projection or camera-local
motor composed with the camera motor). One frame, one clock, one provenance
channel; they are composed by support transform and inferred occlusion order,
never by a renderer branch on UI/weapon type. Layer assignment (world-static,
HUD, viewmodel, dynamic-world, unknown) comes from a temporally linked
multi-cue observer model—motion hypotheses (including viewport identity and
camera-local motion), occlusion ordering, screen-space structure/alpha and
calibrated depth evidence—not from a single homography residual plus
temporal variance. The latter is a useful candidate generator only: it fails
under parallax, dominant moving content, animated/transparent HUD, viewmodel
sway/bob, and static cameras. Labels and confidence are preserved; ambiguity
is emitted as `unknown`, and observer-attached pixels never enter the world
seed geometry or pages.

**Observer face persists across carrier handoff (2026-12-19).** The measured
observer-attached pixels from the OBSV alpha mask (HUD, status, crosshair and
held viewmodel) stay screen-fixed over both the observed carrier and the
inferred continuation. They are composed after world exposure and handoff
afterglow, never written into world geometry, seed, pages, contacts or GI;
`RHEO_NO_OVERLAY` hides the overlay for the counterfactual parity control.
Measured on Raptor: overlay/hide frame delta mean 6.78 / max 229 with identical
seed and world digests, changed pixels 0.1195 matching the measured observer
mask fraction; the unit test pins world-pixel preservation, read-only source
appearance and hide/show enablement. `rheo_dzog::observer` materializes the
deterministic, idempotent `ObserverRecord`: ordered `ObserverFrame`s with the
PGA camera motor, coverage, capture-derived confidence, observer/HUD mask
summary, attention centroid and coarse optical-motion summary; consecutive
`ObserverInterval`s with mask provenance and continuity; route/cycle closure
with an explicit minimum-extent prior so a stationary jittering camera is not
mislabeled a loop; and refusal when capture evidence or world coverage is
absent. `dzog-seed::observer` adapts bundle OBSV/DNSV evidence (alpha mask,
observed frames, calibrated depth) and exposes `dzog-gen seed observe <bundle>
[--json] [--fps F]`. Measured: Q2 base 36 frames, coverage 0.8861, mask
coverage 0.1139, observability 0.844, route closure 1.04128, 35/35 continuous
intervals, refusal none; Wolf base 16 frames, coverage 0.7205, mask coverage
0.2795, observability 0.680, route closure 0.04125, cycle rejected (path
jitter 0.22 m extent), 15/15 continuous, refusal none; JSON deterministic.
This record currently carries a single observer/actor mask; C2b layer
inference and HUD/viewmodel substructures refine its masks without changing
the one-clock/one-provenance contract. The P1 refinement queue (non-tautological
projection-model hypothesis selection, whitened-Jacobian observability,
gauge-invariant loop residual and robust plane fitting) remains open.

**Explicit primitive provenance slice (2026-12-15, partial).** The common
projection primitive `ArchQuad` and its renderer carrier `ArchTriangle` now
carry an explicit `provenance: Origin`. The current hand-authored grammar
push sites label every emitted quad `Inferred`; triangulation preserves the
origin; a test asserts every production plan primitive is explicitly
inferred. `SeedFeature` now carries explicit `provenance: Origin` (legacy
feature-pad codec compatible: pad 0 decodes as `Inferred`); exact-architecture
`ObservedTriangle` carriers encode/decode origin in `p2.w`; the shadow
intersection excludes architecture from glass classification. Producer
relation/generation fields and an inferred-riding-observed rejection test
remain open (Workstream 0.4). `ProvenanceRecord { origin, producer,
generation }` with `ProducerRelation` now rides `ArchQuad`/`ArchTriangle`;
`SeedFeature` packs the record into its legacy pad (legacy zero ->
`InferredClosure`); and `architecture_triangles_to_observed` returns
`Result`, rejecting unlawful origin/producer pairs before encoding
provenance into the carrier sentinel. All production grammar primitives
validate as `Inferred` + `TemplateGrammar`; HolonRegion producer/generation
remains open.

**GPU cascade parity (2026-12-15; B3/B4 closed 2026-12-16).** `examples/gpu_cascade_parity.rs`
renders a fixed `16x10x20` GI room fixture through `RoomRenderer::new_reference`
+ `read_gi` and compares every supported cell against the CPU Neumann cascade
on the same support/aperture/albedo/lights (including Rgba16Float storage
quantization): 1991 cells, relative error `0.001042`, max abs `0.015625`
(tolerance `0.020`/`0.25`) -> PASS. `scripts/moment_agreement_gate.py` validates
this GPU parity check by default alongside the CPU moment gates. Together with
the fixed-seed `flux`/`flux_cascade` oracle this closes B3; analytic moments
remain labelled fast closures because the reference solve is slower.

**Full-resolution fixture image diff (2026-12-15).** The agreement gate
raycasts a fixed `96x54` camera through the same packed Holon support (DDA
occlusion, fixture lights, nearest-probe bounce) and records per-moment
normalized MAE and max pixel diff alongside probe-image and temporal metrics.
GPU cascade parity is closed by the separate 1991-cell fixture below (relative
error 0.001042 PASS).

**Moment agreement temporal/probe-image extension (2026-12-15).** The
same-support agreement gate now projects probes on a deterministic `4x3` image
lattice, records normalized max probe-image diff, and measures temporal drift of
the analytic/reference energy ratio over four flickered-light samples with a
declared temporal tolerance; a moment agrees only when both spatial and temporal
errors fit. Verdicts stay labelled (`agrees` / `retain_analytic`); full-size
image diff and GPU cascade parity later landed in `moment_agreement_gate.py`
(PASS; reference solve retained as the slower comparison oracle).

**Observer two-model world-flow hypotheses (C2b2, 2026-12-15).** The observer
layers fit an MLESAC-style two-model affine flow bank by residual-cluster
refitting (capped/deduplicated at two models) and assign each cell the minimum
residual across hypotheses, keeping independent planar motions instead of one
global average. Temporal linking/occlusion ordering and 3D held geometry remain
open.

**Observer shape/text cues and boundary matte (C2b2, 2026-12-15).** The
observer layers now include deterministic screen-space shape (edge) and
text/stroke cues in the viewport/held posterior, plus soft-alpha matte
refinement restricted to the one-cell attached-mask boundary band; world and
interior cells remain untouched. Multi-hypothesis/occlusion ordering and 3D
held geometry remain open.

**Single-world invariant (B5, 2026-12-15).** `rheo_dzog::single_world` audits
one packed Holon support through reference flux, moment shared-support rules,
material indices, and one clock/provenance over edit/evict/activate/advance.
`scripts/single_world_gate.py` enforces that flux, renderer support/GI upload,
walk, exact/Holon architecture, Holon clock/provenance and analytic moments
share that authority; surface moments must declare `reads_shared_support` and
must never claim observed provenance or instantiate a second support.

**Bounded observed-contact patches (2026-12-15).** Observed-contact cluster
growth caps spatial span at `OBSERVED_PATCH_MAX_SPAN_CELLS = 8` support cells
(min 1 m diagonal), preventing chain merges from crossing openings or forming
oversized projective planes. The coherence gate remains: patches must stay
within the seed bounds area reference to replace inferred closure.

**Observed-contact robust clustering and coherence gate (2026-12-15).**
Observed atom grouping uses spatial merge plus PCA plane residual over atom
positions (`fit_plane_positions`) instead of noisy raw-normal facing. This
covers observed atoms with multi-atom patches, but scattered atoms can form
oversized projective planes; the contact carrier is accepted only when total
patch area is within the seed bounds surface reference and no single patch
exceeds 5% of it. Otherwise the labelled inferred envelope closure remains
the production carrier.

**Room-slot feature separation and decal panels (2026-12-15).** Observed
room features project into distinct longitudinal slots within the motif pitch
instead of stacking at one v, and non-emissive feature quads carry
`ARCH_FORM_DECAL` matte panel shading rather than the beam streak law.

**Portrait 2D holdout framing (2026-12-16).** The D1 2D holdout still uses
the portrait aspect of the vertical onefield capture at a fitted camera,
making the rebuilt 2D planar surface coherent/framed; remaining edge patches
are source content overlap/clipping.

**Single-view planar capture enfoldment (2026-12-16).** The contact-field
seed builder caps the agreeing-view minimum by available observed views, so
single-view 2D planar captures enfold instead of refusing no-base-atom; the
same `--unfold-scene` path unfolds the Raptor observed capture to a labelled
inferred world.

**D1 held-out audit measurements (2026-12-16).** The D1 report records
seed holdout audits for Wolf3D, Q2 and the 2D rebuild (envelope coverage,
contact-sign agreement, plane RMS); current values are below the strict
thresholds and are tracked as explicit baseline gaps.

**D1 baseline/validation report (2026-12-16).** `scripts/d1_baseline_gate.py`
records one-path capture metrics, current-vs-archived clip luma, planar 2D
controls and single-frame timings for Wolf3D, Q2 and a 2D observed capture
under `/mnt/storage/opencode/d1_baseline/`.

**Inferred ceiling luminaires (2026-12-16).** Underdetermined closures add
ceiling luminaire panels per bay beside side-wall luminaires, all labelled
InferredClosure; Q2 renders visible warm ceiling/side fixtures with coherent
low-key lighting accepted by Rheo.

**Inferred side luminaires in underdetermined closures (2026-12-16).** When
a seed has no observed rooms or features, the labelled inferred surface
closure places seed-derived side-wall luminaire panels at each bay using
frame geometry and the brightest seed material (all `InferredClosure`), so
the inferred corridor carries real emitters in the same light transport.

**Seed lighting closure as production priority (2026-12-16).** Production
lighting balance comes from the seed `LightingClosure`; stale per-bundle
`.fit.json` lighting values require explicit `RHEO_FIT_LIGHTING=1`, while
explicit `RHEO_FIT_*` env overrides still win. Q2 default-path validation
improved foreground exposure from near-black to coherent visible corridors.

**Stable material-page selection on architecture (2026-12-15).** The
field-texture material page for architecture surfaces is selected from the
stable seed material luminance, not per-pixel procedural shading, so brick
mortar/bevel variation cannot switch swatch hue mid-surface or shimmer under
motion. Shader-module projection also strips comment identifiers before
helper-graph pruning.

**Named material priors (2026-12-16).** Every remaining role-luminance and
brick/wood shader constant is declared as a named WGSL constant and mirrored
in the moment registry, completing B2 alongside the seed-derived haze,
material, and lighting closures.

**Architecture material descriptors (2026-12-15).** Architecture quads carry
explicit material/form descriptors (`ARCH_FORM_WALL_MASONRY/TIMBER`,
`ARCH_FORM_CROWN_TRIM`, `ARCH_FORM_DARK_REVEAL`) instead of renderer role
10/11/12 semantic branches; projection parity validates the descriptor
relation and the legacy DDA path maps its role once at the call site. The
trim reflectance gain is a named prior in the moment registry.

**Calibrated essential hypothesis (2026-12-16).** Known per-view camera
intrinsics map the epipolar fit into a calibrated essential relation scored
by normalized Sampson error, adding a five-parameter-per-pair family to the
ranked hypothesis bank and bootstrap.

**Real-resolution multi-clip calibration (2026-12-16).** World-flow
hypothesis preference sets use 64-bit bitsets for T-Linkage Jaccard
distances, allowing observer extraction and shared attachment-page threshold
calibration across real capture bundles rather than only synthetic grids;
`dzog-gen seed observe-calibrate` aggregates held-out P/R and leak checks
over multiple series with contiguous train/held-out splits.

**2D temporal holdout audit (2026-12-16).** The D1 gate constructs a
two-frame temporal 2D capture from source video and applies the same fresh-seed
whole-view audit; envelope coverage and contact-sign priors pass (1.0/1.0),
while single-view 2D unfold/render content layout remains separate.

**Audit seed-bounds envelope (2026-12-16).** Held-out envelope visibility is
evaluated inside the seed's observed field support bounds, excluding outlier
depth samples outside fused field bounds that no seed atom could own; Wolf/Q2
fresh-seed envelope coverage and contact-sign priors now both pass, while 2D
single-view holdout remains unsupported.

**Audit per-cell OR coverage (2026-12-16).** Held-out audit aggregates cell
coverage with logical OR across all samples in a cell (rather than first
sample only); real Wolf/Q2 envelope coverage rises to 0.8790/0.8774 while
contact-sign remains passing and the 0.99 envelope prior remains open.

**Seed normal orientation and fresh-seed audit (2026-12-16).** Contact-field
atoms orient their surface normals toward the agreeing observed-view
directions; D1 audits rebuild the seed from each bundle before scoring.
Wolf/Q2 contact-sign agreement now pass 0.95 (0.9999/0.9961), while envelope
coverage remains below the 0.99 prior.

**Held-out audit nearest-atom ownership (2026-12-16).** Seed holdout audit
assigns each held-out sample to the nearest atom by reach-normalized distance
across scales rather than smallest scale priority; real contact-sign agreement
rises to ~0.92 (threshold 0.95), envelope coverage remains ~0.86-0.88, and 2D
holdout still has no agreeing observed views.

**Observed source camera path and seed-derived floor datum (2026-12-16).**
Render playback can interpolate the bundle's observed OBSV camera path
(`--poses evidence`); auto-loaded `.fit.json` geometry/lighting require
explicit opt-in (`RHEO_FIT_GEOMETRY` / `RHEO_FIT_LIGHTING`, or explicit
`RHEO_ARCH_FIT`). Architecture floor height derives from the lower envelope of
observed horizontal support planes, keeping camera eye height coherent with
source footage and avoiding stale fit floor overrides.

**Observed playback law (2026-12-16).** An observed view's alpha is its
provenance gate: masked observer/actor pixels keep their measured RGB and
alpha 0 (harmonic RGB fill smeared the mask into observed blits). Exact
observed-pose playback selects the nearest matching view when near-static
poses share matching tolerance, so each recorded frame replays in order
instead of borrowing the first tolerant view. Interpolated poses use
display-referred observed radiance: witness color texels are raw
`Rgba8Unorm` footage bytes and exposure is identity, avoiding a second
transfer curve. Actor separation uses the y-up backprojection, a depth
witness (>=2 views) and local foreground depth separation (component median
depth <=0.90x the local radius-4 non-candidate background median) so flush
animated world screens, panels and wall lights stay world (Q2 rebuilt
actor-masked frame-pixels 234,240 -> 0; Wolf 0). Measured Q2/Wolf 1280 clips
match source per frame (nearest-source MAE 2.11/1.59, all 16 own frames; D1
18/18 including 31-pose Q2 mid-pose brightness 41.5–49.53 vs exact
43.04–49.72).

**Infinite-world walk showcase + hidden-leaf trace gating (2026-12-16).**
Walk playback with the production mesh carrier stalled because a hidden
observed leaf still traversed its 627k-triangle BVH in shader trace/shadow
rays even though raster skipped it; zeroing the shader trace triangle/node
limits when `observed_hidden` leaves exact architecture raster intact and
restores full-mesh walk (Q2 24 frames 640x360 median 57.3 ms/frame; 16 frames
1280x720 median 93.2 ms/frame, total 5.58 s). Clean route goal `-2,0` (16
poses @ 8 fps, 1280x720, before the x<-2.3 dark-seam region) recorded
`out/1306_q2_infinite_world.mp4`; whole-clip Rheo reports no flicker,
popping, holes, tearing, seam artifacts or camera glitches, with flat
lighting and low-res brick/floor aliasing/shimmer remaining honestly. Wolf
goal `-3,0` restores its 6 m roundtrip path but retains dark ceiling
cutouts/flat lighting, kept as preview only.

**Walk showcase differentiation + coherent opening (2026-12-16, user-review
follow-up).** v4 walk showcases removed the source-splice opening and
distinguished wall skins by a provisional appearance-band frequency switch,
but **user review rejected v4 as still source-unlike**: Q2 remained a
procedural corridor sharing the doorway/floor/ceiling/lamp template with Wolf,
not the Q2 RTX console room; wall-skin differentiation is not enough to call
W5/W6 complete. The frequency-threshold panel selector was removed from the
working tree (non-lawful under §3.1.4 falsifiers 20/22/23). Root cause of the
broken scale was then found: `motor_chain` back-projected full-resolution
depth pixels with working-resolution intrinsics (480×270), shearing the
evidence cloud and making `scene from-evidence` fit gravity 7× too low (Q2
`frame_scale 0.141`). Normalized-frame back-projection restores Q2 gauge
0.775 and an ~11×3×10 m observed room; observer-mask, depth-fill, opaque
observed blit, witness mask-fill and observed-depth-over-inferred corrections
are in the W7 working pass. Review recorded under
`../implicatemodel/docs/brainstorming/2026-12-16-walk-showcase-v4-*`.

**Source-faithful observed-room pass (W7, 2026-12-16).** The scale root
cause was in `motor_chain`: it back-projected full-resolution DP2 depth pixels
through working-resolution (480×270) intrinsics, shearing the evidence point
cloud; `scene from-evidence` then fitted gravity 7× too low (Q2 `frame_scale
0.141`, ~2 m room). Back-projection now maps normalized coordinates through
the working frame and exports observations in full-frame pixels. Q2 gauge is
0.775 with an ~11×3×10 m observed room; the scene gauge is applied consistently
to dense ranges in seed/mesh/density/unfold and the witness pass defaults to
the bundle's `frame_scale` (`RHEO_OBSERVED_GAUGE` A/B override). Observer
detection now requires screen-stable glyphs to carry a spatial luma edge
(Q2 mask 14.8%→7.3%; Wolf 11.8%→11.6%), fully masked depth rows fill
vertically, and planar moving-camera captures skip 3-D actor reprojection
(Wolf actor-masked 1.56M→0 after the skip). Observed geometry is authoritative
over inference inside its support: `observed_depth_hit` no longer lets a
nearer inferred mesh block a measured crossing and no longer clamps the
witness radius to 0.25 m; observed-pose blits write opaque source RGB; witness
textures fill observer-masked pixels with the nearest observed radiance; the
screen-fixed observer face (weapon/HUD) is composited from the nearest
recorded view between poses; evidence playback never switches to an inferred
tube. `RHEO_STABILIZE_EVIDENCE=1` locks near-static observed runs (world-luma
change <8/255) to their median pose, removing monocular-baseline jitter and
drift. The default secondary pass uses the fast primary-hit entry because a
cold-cache full secondary entry can stall the NVIDIA compiler for minutes;
`DZOG_DEFERRED_SECONDARY=1`/`DZOG_FULL_SECONDARY=1` opt back in. Rebuilt
canonical bundles (`q2_rtx/gen_1280c/q2rtx_1280.lvl`,
`wolf_1280c/wolf3d_1280.lvl`) and recorded `out/1307_q2_rtx_observed_walk.mp4`
(1280×720, 24 frames, 8 fps, SSAA2; Q2 observed field projection with observer
face: luma 41.5–47.3, max clipped 0.0003%, nearest-source MAE mean 6.85 /
median 6.15, `brough` 0.31–0.34; temporal top-region frame delta drops to 0
after the forward move) and `out/1308_wolf3d_observed_walk.mp4` (1280×720,
16 frames, 6 fps; Wolf exact observed playback: luma 56.4–99.9, clipped
0.056%, source MAE 1.59). Rheo MCP second-opinion: Q2 clean/stable, no
vibration/smear/mask holes/clipping; Wolf source-exact pixel art (its temporal
scan flags source action/turn, not engine artifacts). Gates: observer-perfect
18/18, observed-contact 8/8 (`NOT PROMOTED`: Q2 residual 0.282, 29 supports,
mixed 18 quads / 0.17% envelope; Wolf refused with no planar supports), D1
baseline PASS, p1 refinement PASS; Rust suites `rheo-track`, `dzog-seed`,
`dzog-play` pass. Honest residuals: inferred continuation beyond the observed
envelope still reads as provisional generic architecture, not source-specific
Q2/Wolf biomes; Wolf is planar 2D observed playback (no novel 3-D view); the
unfolded Q2 frame audit still records the scene/walk floor datum mismatch and
narrow default-path clearance (8.5 m path reached, clearance 0.12 m).

**Holon-biome wall form + free-roam closure (W7 P0, 2026-12-16).** The video
observer now measures wall micro-form from the wall-band normalized luma
gradient (floored 8-bit contrast; texture cue, no colour): Q2 whole-video
re-observation marks both wall p-sets form 9 panel while Wolf masonry stays
rough; `material_form_descriptor` maps form 9 role-10 walls to explicit
`ARCH_FORM_WALL_PANEL`, rendered as coated industrial panel modules with
seams, painted rails, rivets and band-limited louver vents. The inferred
surface closure repeats the whole observed biome motif per bay by biome
weight (wall/floor/ceiling/accent themes) and dresses it only from seed
invariants: ribbed columns and ceiling cross-beams use the observed spatial
wall material p-set, display panels sample seed material p-sets by
deterministic hash (no palette-hue threshold), and hanging accent banners use
the observed wall-feature material. New descriptors
`ARCH_FORM_SCREEN`/`RIB`/`ACCENT` carry explicit per-quad provenance; every
dressing quad is `InferredClosure` and rides the one seed-unfoldment plan
into the Holon support and exact architecture carrier. Rebuilt canonical Q2
bundle (`q2_rtx/gen_1280c/q2rtx_1280.lvl`, SHA `a2f9374267b0`, 107,521
regions = 20,192 observed + 87,329 inferred, 1,108 FormSpec planes; backup
`q2rtx_1280_pre_p0.lvl`) and recorded
`out/1310_q2_holon_free_6s.mp4` (1280×720, 144 frames, 24 fps, 6 s, SSAA2,
pure inferred Holon carrier via `RHEO_HOLON_START=1`: ~19.3 m fast path with
lateral weave and yaw/pitch sweep through 3+ bays/portals; luma 62.5–77.4,
mean 68.0, all-channel clipped 0, frame-delta mean 9.35 / max 13.5; Rheo
advisory: coherent industrial sci-fi base with panels, louvers, screens,
banners, ribbed columns and tiled floor, no holes/tearing/clipping, only
minor screen brightness motion wobble). Gates: observer-perfect 18/18,
observed-contact 8/8 (Q2 residual 0.282, mixed 18 quads / 0.17% envelope;
Wolf refused with no planar supports), D1 baseline PASS, p1 refinement PASS,
lawful projection 33/33, holon conformance 9/9; Rust rheo-dzog 450,
rheo-dzog-render 231, dzog-seed 50, dzog-play 114 pass. Residual: inferred
continuation repeats simplified bay/portal geometry with procedural
screens/vents (seed-derived Q2 industrial base, not exact source-level
architecture); observed-room source fidelity remains 1307. Pending user
review before P1.

**Thick arched architecture, curved columns and shadowed spot lighting (W7
P0, 2026-12-16).** User review of 1310 found the lighting flat for the GI
system, walls paper-thin, and geometry all blocky. Fixed in P0: partition
walls are thick slabs (≈0.37 m) with front/back faces, vertical jamb reveals
and an 8-segment segmental arch intrados in the dark structural p-set; side
walls carry 0.42 m outer slabs; the square posts are replaced by 12-facet
ribbed cylindrical columns; ceiling cross-beams remain. Ceiling luminaires
moved into the open mid-bay (two per bay flanking the beam; side lamps off
the wall/partition junction) and emit as downward spots
(`ARCH_CEILING_SPOT_GAIN=5.0`, outer/inner cos 0.42/0.78). `holon_transmission`
now steps 512 half-cell steps instead of 96 (the 6 m cap never reached 8 m
ceiling lights, so architecture could not occlude them); exact-architecture
lighting applies named contrast priors around the seed LightingClosure
(ambient ×0.15, direct ×1.9), and screen emitter quads use emission 0.20.
Holon GPU/window capacity is raised to 262,144 regions / 524,288 planes
(`play_window` aligned). Canonical Q2 bundle rebuilt
(`q2_rtx/gen_1280c/q2rtx_1280.lvl`, SHA `72cd595bd5dd`, 136,183 regions =
20,192 observed + 115,991 inferred, 1,397 FormSpec planes; backups
`q2rtx_1280_holon_arch.lvl` and 1310's `q2rtx_1280_holon_panel.lvl`).
Recorded `out/1311_q2_holon_free_6s.mp4` (1280×720, 144 f, 24 fps, 6 s,
SSAA2, same ~19.3 m free path): luma 75.7–101.0 mean 87.3, all-channel
clipped max 1.10%, frame-delta mean 14.35 / max 23.75; Rheo clean —
lighting depth present (arch shadows, pillar highlights), wall thickness
visible at arches, angled/curved geometry present (arches, cylindrical
pillars), no motion artifacts. Follow-up shadow/light/AO pass recorded
`out/1315_q2_holon_free_6s.mp4` (same format/path): exact architecture BVH
ceiling-spot shadows, calibrated normal-hemisphere screen/wall spill
(gain 0.75/0.55), and continuous arch-BVH contact AO (8 cosine-weighted
short rays, radius 0.58 m, strength 0.86; coarse support-cell wedge removed
from exact surfaces). Fixed a degenerate `hemisphere_visibility` tangent
frame that produced a slide-time sky/floor blowout. 1315 metrics: luma
49.6–79.7 mean 65.6, all-channel clipped max 0.0015%, frame-delta mean
9.83 / p95 14.59 / max 17.58; Rheo reports lighting depth/shadows present,
contact AO smooth, no clipping; residual floor texture swimming/pop. Gates: observer-perfect 18/18,
observed-contact 8/8 (Q2 residual 0.282, mixed 18 quads / 0.17% envelope;
Wolf refused), p1 refinement PASS, D1 baseline PASS, lawful projection 33/33,
holon conformance 9/9; Rust rheo-dzog 450, rheo-dzog-render 231, dzog-seed 50,
dzog-play 114 pass. Residual: plan remains repeated orthogonal bays (curves
come from arched portals and faceted columns, not a fully varied floorplan);
bright display materials can clip highlights. Pending user review before P1.

**Q2 level-design closure + P0 evidence pass (2026-12-16).** The inferred
closure now consumes observed room/biome extents, neighbor transitions and
support-anchored features for a varied multi-room facility (variable chamber
width/length/height, open height-transition bays, wide/narrow arches, side
annexes, ribbed pylon console banks with sloped decks/screens/indicator bars,
monitor stacks, slatted vents, faceted service tubes/ducts, diagonal and
overhead braces; `ARCH_FORM_VENT`/`ARCH_FORM_MACHINE` shader forms). Exact
architecture uses its seed-material procedural forms instead of fragmented
field-texture tiles. `out/1318_q2_holon_free_6s.mp4` (1280×720, 144 f, 24 fps,
SSAA2): luma 33.5–51.2 mean 43.3, all-channel clipped max 0.21% (close
console frames only), frame-delta mean 6.66 / p95 8.84 / max 10.75; Rheo clip
verdict clean. P0 evidence: moment agreement gate PASS with contrast priors
frozen in `transport_moment`; screen spill A/B shows local colored lift
(MAE 5.41, ratio 1.042, 0% clipped, no global wash); shadow-mask frames show
column/console/portal occlusion parity.

**Observed-radiance display/exposure closure + material-form architecture
(2026-12-16).** Display identity is per-frame carrier state, not per-bundle:
frames carrying observed radiance keep identity (footage display-referred,
exposure 1), while inferred reflectance architecture takes the one filmic
display curve and sRGB encode. On the first inferred frame the engine closes
a per-bundle display exposure against the nearest observed view's central
world luminance (generic 10–90% x, 8–70% y band, alpha ≥ 128): three GI-settle
renders precede inverse-filmic exposure iterations (cold Q2 central luma
67→107→107.8 before the first probe), so exposure is calibrated to the steady
scene. Measured on the final closure bundles: Q2 settles exposure 0.398
(central 46.1 vs target 46.1), Wolf3D 1.295 (70.1 vs 71.3), both 0% clipped; diagnostic env overrides skip
the calibration. An enclosed roof (`has_ceiling`) blocks the direct sky
hemisphere in `sky_flux`: the support voxel grid is not a sky aperture (its
`sky_debug` showed rectangular cell leaks on smooth floors). Stone/wood
surfaces also read the trilinear global GI support instead of the sparse local
chart, removing cell-sized GI patches on unpatterned slabs. This replaces Q2-only brightness tuning with one
source-closed law. Architecture closure also branches only on observed seed
material form: panel p-sets keep the industrial chamber/annex/console/vents/
segmental-arch closure, while stone/wood p-sets use post-and-lintel openings,
no free-standing ribbed columns, a thin wall-material crown cornice, and
feature-driven banners/pilasters/plinth instead of consoles, screens or
service ducts. The same seed material-form family selects smooth cast floor
slabs and plain dark ceilings (with muted cloth accents) for stone/wood worlds
while panel worlds keep the tiled/coffered industrial floor and painted
accent law.

**Final Q2/Wolf P0 showcase clips + evidence (2026-12-16/17).**
`out/1319_q2_holon_free_6s.mp4` (1280×720, 144 f, 24 fps, 6 s, SSAA2,
exposure 0.398, final closure bundle): luma 54.9–72.6 mean 63.8, clipping
0.0%, frame-delta mean 7.46 / p95 10.62 / max 11.4; Rheo clip verdict
**clean** (industrial consoles/vents/columns/arches/lighting present; no
floating decks, lamps over doorways, clipping, holes, tearing or flicker;
advisory temporal scan notes fast close-console parallax deltas at 40–44 and
65–66, crops smooth). `out/1320_wolf3d_holon_free_6s.mp4` (same format,
exposure 1.295): luma 80.4–97.4 mean 84.9, clipping 0.0%, frame-delta mean
1.05 / p95 1.44 / max 1.53; Rheo clip verdict **clean** (temporal scan no
spikes). Walk eye height uses the certified observed-view median above the
shared floor (Wolf 2.44 m depth ray -> 2.05 m), removing the first-step
ceiling clip. Q2/Wolf closure fixes close the sloped console deck as a solid
wedge onto its cabinet+pylon and skip inferred side lamps where an annex
doorway opens. Canonical bundles rebuilt: Q2 `q2rtx_1280.lvl` SHA
`40c950f8db79` (124,284 regions / 2,870 FormSpec planes, seed SHA
`f84b7f64...` unchanged) and Wolf `wolf3d_1280.lvl` SHA `fffce6c62cef`
(38,266 regions / 573 FormSpec planes, seed SHA `f59849b1...` unchanged).
Neon source-clip review
(`../implicatemodel/docs/brainstorming/2026-12-17-walk-showcase-final-neon-{prompt,reply}.md`)
returns **PASS for P1 (W5/W6/W7 blockers cleared)** with clear Q2 industrial
vs Wolf stone/wood differentiation, coherent opening and seamless slides;
the two close-view defects it flagged are fixed in the final closure, and
Wolf accent-palette masking is carried as a P1 observer-mask check. Rerun P0
evidence: screen spill fixed-exposure A/B luma 54.20→56.36 / 66.51→67.87
(ratio 1.040/1.021), MAE 4.29/4.97, colored delta
`[2.88,2.54,1.75]`/`[1.48,1.57,0.53]`, 0% clipped; shadow mask lit/shadow
99.12/0.88% and 98.20/1.80%, background 0%; moment agreement gate PASS (Q2
contact_ao 0.0536, GPU cascade parity 0.001042).

**Wholeness observation channels (C2, 2026-12-17).** `rheo_dzog::wholeness`
fuses six channels over one observer support before a biome seed is formed:
geometry/contacts (rank, contact edges, aperture, plane normal), motion/
parallax (flow, dynamic fraction, route closure/cycle, continuity),
appearance/material/form (materials, rooms, bands, luma/chroma, panel/wood/
stone forms), observer/world separation (mask coverage, attachments, layer
coverage), persistent events (frames, intervals, observed pages, attention)
and temporal/structural recurrence (time step, room-neighbor edges, biome
contacts/motors). `fuse_wholeness_biome` validates causal frame order and
returns a `WholenessBiome` with channel/biome/combined digests; world-channel
ablations change the biome digest, while observer-attached and event-channel
ablations leave it unchanged (no leak into the world seed), and frame-order
shuffle is refused as non-causal. `dzog-gen seed wholeness` exposes the
projection; `scripts/wholeness_channel_gate.py` passes 11/11 on Q2+Wolf
(`/mnt/storage/opencode/wholeness_gate/`).

**Biome seed extraction and held-out biome unfold (C3/C5, 2026-12-17).**
`SeedBiome` binds the ordered whole-video p-set invariants (regions:
materials, plane family, extent, contact aperture, form/light/weight; contact
matrix edges; recurrent motors; source and observer digests) in SEED version
3 with legacy SEED2 decode unchanged. Production `--unfold-scene` fuses the
observer wholeness record; if a bundle carries no `observed/rooms` section it
extracts the biome directly from raw observed p-set atoms ordered by the
causal observer route (`wholeness::extract_biome_from_observer`), so the
legacy observed-room extractor is off the production path. The inference
closure walks the biome contact matrix deterministically
(`unfoldment::biome_theme_sequence`; `biome_continuation_report` /
`dzog-gen seed biome-unfold`) so bounded chambers follow observed region
transitions, visit held-out source regions with the source's global order,
and are not a periodic room/palette grammar. `scripts/biome_unfold_gate.py`
passes 13/13 on Q2+Wolf: held-out bays -32..128 follow 160/160 contacts with
0 breaks; Wolf 4/4 regions aperiodic; Q2 2-room single-edge alternation;
video-swap changes inferred continuation while preserving observed invariants;
static-clip control keeps motion rank 0 and a valid biome; raw observer p-set
fallback unfolds without `observed/rooms`.

**Observer world-frame overlay mask + unified corpus metrics (2026-12-17).**
`observed_level::observe_room_set` now filters screen-space non-world frames
using only generic image statistics over the central world window: spatial
luma standard deviation for flat frames, a 16-level coarse modal color share
with glyph-edge density or shared top/bottom background for UI/intermission/
high-score cards, and a transient single-channel dominance test against the
neighbouring sampled frames for damage/fade washes. On Wolf's whole-video
300-frame scan it keeps 286 frames (drops flat 4, border 2, card 6, overlay
2), preserving genuine world closeups while removing intermission/title/red-
flash contaminant frames; the remaining teal/blue observed materials are
confirmed authentic source world materials (blue stone rooms, teal steel
doors), not HUD/border leak. Architecture material-form family selection now
uses the weighted majority of observed room themes (`panel_weight >= 0.5 *
total_theme_weight`) so one minor panel-form room cannot flip a stone world
into the industrial closure. `capture_corpus_gate.py` emits a unified
`metrics_summary` (subspace counts, selected projection hypotheses,
confidence/incidence/motor/route residual quartiles, failure/refusal reasons,
source-video coverage/gap); latest gate 7/7 controls and 29/29 local bundles
assessed. The representative corpus gap is closed: `scripts/fetch_corpus_sources.py`
acquired 100 distinct low-res short gameplay clips stratified across six
genre strata (2D platformer, top-down, isometric, 2.5D, raycaster, 3D), and
`scripts/a3_corpus_gate.py` assessed them through the same motion →
groupoid-registration → whole-clip observed-room seed path plus static and
cross-source shuffle controls. Latest report: **9/9 checks PASS**, 100/100
clips <=720p, 95/100 motion candidates, registration 40/100 certified with
closure residual p50 0.42° / p90 9.75° and 60 explicit refusal reasons, seed
observer 69/100 assessed (31 explicit overlay-filter failures) with 69
distinct motif digests; full-length 4-source corpus plus 100 clips gives 104
representative sources (gap 0). Dense-depth `assess_capture` remains the
bundle path (29 local bundles) while short clips report registration closure
and seed-motif coverage.

**Rheo-gen integration diagnostics and whole-video theme lift (2026-12-17, in progress).** `rheo_dzog::world_report` / `dzog-gen world report <bundle|rooms.bin> [--json]` emits one structured seed/biome/rooms report: region weights/forms/extents/contacts, feature support counts/emission, theme entropy, effective themes, dominant weight, form weights and diagnostic warnings (single theme, dominance > 0.50, low feature support, uniform extents); `architecture_plan` also returns serializable `ProjectionDiagnostics` and `dzog-gen --unfold-scene ... --diagnostics FILE` writes `rheo-unfold-diagnostics/1` JSON (projection path/supports/coherence/mixed summary, regions, biome); `scripts/observed_contact_gate.py` now consumes that JSON with no log regex (8/8 PASS) and the partition banner feature fallback filters to the previous chamber's own room. Observed-room extraction now lifts encoded RGB (square root) before four-band 64-bin p-set extraction, assigns every valid frame by deterministic farthest-first k-means with a 0.05 near-duplicate merge floor and small-cluster merge, uses lifted material/feature colours with raw-luma emission, and reserves material slots (cap 248) for up to two features per support. Measured on the W8 bundle scans: Q2 215 valid frames → 14 themes / 136 materials / 80 features (entropy 3.12 bits, dominant 0.34), Wolf 286 → 15 / 145 / 85 (entropy 3.22, dominant 0.34); the canonical Q2 W8 bundle still reports the old 6-theme dominant 0.73 warning until the unified observer→biome path rebuilds it. **Closure chamber reports, per-chamber style and structural variants (2026-12-17).** `inferred_surface_closure` now records a serializable `ClosureReport` (per-chamber region/material-form/style/extents/portal/annex/feature supports/signature; distinct signatures, repeat ratio, style/variant counts, digest) inside `ProjectionDiagnostics`. Chamber width/length/height vary over wider observed-extent and seeded-jitter ranges (clamped to walkable/headroom bounds; portal door tops clear 2.35 m above the floor), and each multi-theme world distributes three structural kit variants across its observed regions. In a panel-majority world, per-chamber closure style follows that chamber's measured wall material form (Q2: 4 panel + 4 stone chambers; a stone/wood majority world stays stone/wood, one stray panel theme never flips it); wood-form themes keep timber walls. `scripts/world_diversity_gate.py` consumes `world report` + `--unfold-scene --diagnostics` and gates theme entropy/dominance, feature support, extent variance, closure signature diversity, variants, style/wood consistency and proportion variation (21/21 on the refreshed 14/15-theme canonical bundles: Q2 SHA `7a8823033d83...`,
102,358 regions / 14 themes; Wolf SHA `bece45863008...`, 38,254 regions / 15
themes; W8 bundles retained as `*_w8.lvl`; biome gate 13/13, observed-contact
8/8). The pure `ChamberSpec` extraction and automatic source-vs-chamber contact sheets remain open in I2.1/I2.4.

**One observed-world contract and single seed builder (2026-12-17).** `rheo_dzog::observed_world::ObservedWorld` (`rheo-observed-world/1` origin, now extended to `rheo-observed-world/2`, bundle section `observed/world`) is the single whole-video observation record: sampled-frame chronology with explicit `u16::MAX` refusals plus flat/border/card/overlay counts and unknown fraction; per region material p-sets/forms, normalized extents/aspect, measured openness, ceiling openness, aperture, portal width (longest wall-band gap share), wall-band light mean/contrast, feature support counts/emission, temporal weight/support/confidence, contact neighbours with transition weights; per-material support and merge count; deterministic 256-material merge policy (support-ranked retain, nearest-albedo/form merge) that never truncates silently. The legacy `observed/rooms` section is only `ObservedWorld::project_room_set()` diagnostics. `append_observed_world` binds the contract onto the enfolded seed with one provenance law; `wholeness::bind_observed_world_seed` fuses it through the six wholeness channels with the world digest as observer digest; `dzog-gen observe` writes the bundle, `dzog-gen seed build` binds and writes the seed, `--unfold-scene` consumes `observed/world` (legacy `observed/rooms` and raw observer p-set fallback remain labelled fallbacks for pre-contract bundles), and `world report` reads the same contract. Canonical rebuild: Q2 SHA `fe3274d8110b...` (102,358 regions / 1,707 planes; 14 regions, 215 valid / 85 unknown frames, world digest `f923b626...`), Wolf SHA `effaa8e2c3d8...` (38,254 regions / 410 planes; 15 regions, 286 valid / 14 unknown, world digest `a74a4c26...`). `scripts/observation_gate.py` (14/14) runs the synthetic controls (dark rooms, bright outdoor vs dark interior, repeated vs distinct spaces, wood/masonry/panel forms, refusal chronology, static motion, merge policy), frame-shuffle refusal, and single-chain digest binding; `world_diversity_gate.py` is extended to 29/29 checks including frame coverage/refusal accounting, material merge policy and rich region invariants.

**Closure ChamberSpec, feature relief, route report and runtime manifest (2026-12-17).** The closure now has a pure planner (`chamber_plan`) that derives a `ChamberSpec` per chamber from the biome region, predecessor transition and measured frame: extents/aspect/height/openness, portal kind/width/door top with the 2.35 m observer headroom, material/form style (panel vs stone/wood), structural variant, materials, annex, measured-luminaire evidence, owned feature indices, light cue and pylon side. The shell, partition, structure and feature emitters read this spec, so quads are emitted from the plan under one `InferredClosure` provenance law; `ClosureChamberReport` records predecessor/transition weight/openness/light alongside the signature; `closure_report` and `chamber_specs` expose the same plan to diagnostics and tests. Observed feature emission iterates only the owning region's feature list (no cross-room tiling) and adds shallow relief/object carriers sized by measured extent (floor plinth, wall/ceiling frame or housing, observed-luminaire ceiling housing) while inferred luminaires remain suppressed wherever the region has measured luminaire evidence; inferred faces never copy observed radiance. `RouteReport` (`rheo-route-report/1`) maps the same ordered chamber specs to route stops (region/predecessor/style/variant/signature/center/portal/observed luminaire/features/light) and derives walk speed from the observer record; `--unfold-scene --diagnostics` emits both `projection.closure` and `route`. `dzog-play` consumes the same `closure_report`/`route_report`, logs closure/route summaries and a `route visit` when the walk enters a new chamber, and calibrates exposure against world-biome luma over up to nine sampled route poses (walk routes included) rather than one camera. Runtime debugging uses `--trace FILE` (`rheo-play-trace/1` JSONL events: route, route_visit, lighting_closure, complete) and `--manifest FILE` (`rheo-run-manifest/1`: bundle SHA-256, source/observer/biome/closure/route digests, implicate SHA, visited stops, render settings/exposure, timings). `scripts/world_contact_sheets.py` builds deterministic source-region vs closed-chamber PNG sheets from the structured reports; `world_diversity_gate.py` is now 35/35 checks including route coverage/closure alignment and the contact sheets. `scripts/rebuild_world.py` is the manifest-driven rebuild command (`build_manifest.json` records steps, timings, artifact SHA-256 and the digest chain; artifacts stay under `/mnt/storage/opencode/world_build/<name>`).

**Integration showcase rebuilt (2026-12-17).** Canonical bundles and 6 s clips were rebuilt from the unified observed-world → seed → ChamberSpec closure → RouteReport path via `scripts/rebuild_world.py` (`RHEO_HOLON_START=1`, 144 frames, 1280×720, SSAA2, 24 fps): Q2 `q2rtx_1280.lvl` SHA `98b98c58b87c...` (102,358 regions / 1,707 planes; closure digest `6dae09bac3eb`, route `db7ed4954485`) and `out/1323_q2_holon_free_6s.mp4` (AV1 Main yuv420p 1280×720 24 fps + AAC-LC 44.1 kHz stereo; exposure 0.419, central luma 47.31 vs target 46.65; luma 31.62–99.62 mean 65.82; clip 0%; delta 11.21/28.89/34.83; 4 route visits r11/0/1/2); Wolf `wolf3d_1280.lvl` SHA `a35d1abff585...` (38,254 regions / 410 planes; closure `ddb221db61b1`, route `197eed202b0e`) and `out/1324_wolf3d_holon_free_6s.mp4` (same media spec; exposure 1.000, central luma 88.18 vs target 85.17; luma 63.58–144.13 mean 96.30; clip 0.0001%; delta 10.45/19.15/22.18; 5 route visits r0/1/3/4/2 with observed luminaire on r2). Source-region vs closed-chamber sheets (Q2 53 frames/8 chambers, Wolf 60 frames/8 chambers) and clip frame sheets show varied panel/stone/wood rooms, vents, banners, consoles, luminaire housings and relief carriers instead of one reskinned corridor bay. All standard gates (wholeness 11/11, biome 13/13, observation 17/17, observed-contact 8/8, conformance 25/25, diversity 35/35) plus lawful 33/33, single-world 9/9 and observer 18/18 remain green; `/mnt/storage/opencode` is 1.8 GiB.

**Cinematic walk camera and enriched procedural wall forms (2026-12-17).** The showcase walk no longer takes its yaw from the 4-neighbour planner tangent: `cinematic_walk_poses` resamples the planner path at 0.08 m, Gaussian-smooths the horizontal path (sigma 0.42 m) only when the eroded walkable support accepts each candidate, derives a look-ahead heading tangent (0.55 s lead), and tracks it with a damped rate-limited heading (`tau` 0.40 s, cap 1.15 rad/s, rate damping 0.10 s); the observed first view is exact at frame 0 and its height/pitch/xz-offset ease out over 0.55 s without a speed lurch. Capture/source-pose modes stay on the existing path. On Q2 the raw 235-pose grid walk (±0.18 rad waypoint clamps) becomes a 316-sample / 25.1 m path with equivalent max 2.74°/frame heading change (was ~10°/frame whips); the re-rendered `out/1325_q2_holon_free_6s.mp4` (SHA `3b3b2de2163e...`) cuts frame delta mean 11.21→8.49, p95 28.89→14.83, max 34.83→20.89 (luma 35.31–91.31 mean 64.64, central 44.73, clip 0.0001%, 84.1 s). Architecture wall forms (`q2_role_reflectance` → `ArchReflectance`) now return a relief-perturbed normal alongside reflectance: panel walls carry recessed frame shadows, layered grain/patina, seam chips, service bays, alternating sub-seams, bolted access plates and grime; masonry carries mortar/brick grain, pits, warmth variation, bevel highlights and floor grime; timber and floor/ceiling carry grain/knot normals. Relief heights (`arch_panel_height`, `arch_brick_height`) are footprint band-limited; architecture stays seed-procedural reflectance, with wall role 10 additionally modulated by band-limited monochrome de-lit source grain (never observed chroma or radiance on inferred geometry). Wolf polished clip `out/1326_wolf3d_holon_free_6s.mp4` (SHA `beb8234d5aba...`, luma 64.35–140.71 mean 95.73, central 87.70, clip 0.0001%, exposure 1.062) shows richer masonry/panel walls; both clips remain AV1 Main yuv420p 1280×720 24 fps + AAC-LC 44.1 kHz stereo.

**Whole-video observed rooms, source-paced walk, wall-form colour and route-calibrated exposure (2026-12-17).** The observed-level scan keeps dark gameplay frames (dark border/card gates), builds 512-bin wall p-sets with TV radius 0.40 and support floor `max(3, valid/64)`, caps projected feature emission at 0.18, and measures wall material form by wall-band texture detail (smooth panel < 0.18; flat-brick regression test keeps coarse masonry walls out of the panel form). Fine room clustering gives Q2 6 themes / 42 materials / 18 features and Wolf 11 / 76 / 32. The biome sequence starts at observed region 0 and follows the symmetric contact graph through unvisited regions in observation order before weighted transitions; chamber extents, partitions (incoming chamber material) and per-room inferred luminaires/features follow the room theme. Observed features are placed only on their own chamber's support surfaces (no cross-room motif tiling). Wall reflectance carries observed chromaticity in `role_luma_base` (ratio clamp 0.50–2.00, tint mix 0.55) so blue/cyan/brown source walls remain legible. Source-paced walking derives speed from the observer mean optical flow (`mean_flow * 1.68`, clamp 1–8 m/s, fallback route/default 2.0): Q2 ~5.0 m/s (21.3 m / 6 s of a 30 m support path), Wolf 4.04 m/s (24.3 m / 6 s generated-spine fallback; spine starts inside the first chamber at `v_anchor + wall_thickness/2 + 0.35 m` to avoid the entry partition header). Pose sequences are arc-length resampled to the source duration. Display exposure closes against the median observed-view central-world luma over up to nine evenly spaced clip poses (three GI-settle renders + inverse-filmic iterations): Q2 target 46.65 settles exposure 0.442; Wolf target 85.17 settles 1.299; display identity remains per-frame carrier state. Final W8 clips supersede 1319/1320: `out/1321_q2_holon_free_6s.mp4` (1280×720, 144 f, 24 fps, SSAA2, luma 23.6–82.6 mean 56.2, 0% clip, delta 9.22/22.94/31.33, AV1 Main yuv420p + AAC-LC 44.1 kHz stereo) and `out/1322_wolf3d_holon_free_6s.mp4` (luma 82.0–134.4 mean 99.5, 0.002% clip, delta 9.99/17.19/22.82, same media spec). Canonical bundles: Q2 `q2rtx_1280.lvl` SHA `471d49c0f156...` (115,892 regions: 20,192 observed / 95,700 inferred, 2,553 FormSpec planes), Wolf `wolf3d_1280.lvl` SHA `03823dbd05e5...` (36,687 regions: 322 / 36,365, 383 planes). Known limit carried into the integration plan: both clips still read as one repeated corridor/bay with theme reskinning; the remaining gap is the single corridor closure kit rather than whole-biome chamber structure.

**Held-out raw outlier coverage reporting (2026-12-16).** Holdout audits
separate raw uncovered-cell outliers and envelope-excluded cells (outside seed
views/bounds) from envelope-gated coverage, and the D1 baseline gate records
and validates these raw coverage identities per source.

**Mixed-closure support consolidation (2026-12-16).** Mixed observed supports
consolidate to one dominant material per support and close one-cell occupied
gaps, with envelope consonance requiring all four corners inside an inferred
quad; thin observed coverage keeps mixed closure opt-in behind the labelled
inferred closure.

**Reprojection-gated tracked landmarks (2026-12-16).** Pixel tracks retain
finished tracks and enter capture evidence only when their triangulation
reprojection RMS is within the named subpixel quality prior; known-pose
landmark prediction focuses matching within a 5 px search prior.

**Robust held-out camera localization (2026-12-16).** Held-out localize-only
PnP initializes with a redescending Cauchy IRLS fit to resist gross outlier
correspondences, then alternates an inlier gate (following the configured
outlier threshold) with unweighted pose refits; it reports inlier/outlier
fractions and inlier residual RMS and refuses claims above shared priors.

**Closed-form five-point essential solver (2026-12-16).** The calibrated
five-point family now solves the essential constraints algebraically: build
the 4D epipolar nullspace, expand det(E)=0 and the cubic singular-value
constraint into a 10x20 monomial matrix, eliminate to the 10x10 action matrix,
find its degree-10 spectrum, and reconstruct real essential matrices up to
scale. The numerical minimal solver remains a fallback only.

**Joint focal and radial intrinsics in the Schur graph (2026-12-16).** Up to
two shared intrinsic variables (log focal scale and radial distortion k1) can
be jointly refined with poses and landmarks through cross blocks, landmark
Schur coupling and adjusted observability rank; disabled by default.

**Rolling-shutter readout calibration (2026-12-16).** A deterministic outer
1D pattern search estimates the shared readout duration within one frame
interval by minimizing the unweighted full factor-graph reprojection cost;
real Q2 calibrates to zero readout (global shutter).

**Opt-in rolling-shutter observation model (2026-12-16).** Observations may
carry row-time pose interpolation between adjacent observed views scaled by
readout duration and frame interval, with chain-weighted pose/intrinsics
derivatives; global shutter remains the default.

**Joint focal-scale intrinsics in the Schur graph (2026-12-16).** The
factor graph can refine one shared log-focal-scale variable jointly with
poses and landmarks via cross blocks and Schur elimination, reporting
calibrated focal scale and adjusted observability rank; disabled by default.

**Robust held-out PnP localization (2026-12-16).** Held-out whole-view camera
localization applies iterative inlier-gated 6-DOF PnP and reports inlier/outlier
fractions and inlier RMS/median, refusing when outlier fraction exceeds the
shared prior or inlier residual exceeds the support floor.

**Shared focal and radial intrinsics calibration (2026-12-16).** Deterministic
outer pattern search calibrates shared focal scale and radial distortion k1
against the full factor graph's unweighted reprojection cost with outlier
gating disabled; synthetic distorted box recovers both parameters within 0.03.

**Explicit pose-graph loop-closure factors (2026-12-16).** Factor-graph
refinement accepts optional relative-pose loop measurements between views
(6-DOF rotation/translation residuals with information weight), adds their
Schur pose information and separate closure cost, and validates degenerate or
non-finite loop constraints.

**Incremental factor-graph smoothing (2026-12-16).** Growing view-prefix
batches refine incrementally with warm-started poses/landmarks and per-step
observability/residual/refusal diagnostics while preserving the pinned
first-view and monocular scale gauge.

**Held-out localize-only evaluation (2026-12-16).** The factor graph can
split whole views, refine only training views/landmarks, then localize each
held-out camera via 6-DOF PnP against fixed landmarks with explicit leak and
residual/refusal reporting; held-out view residuals are scored rather than
leaked into training.

**Supported real pose-landmark refinement (2026-12-16).** Forward-backward
patch consistency, prediction-distance scoring, bounded outlier rejection and
sparse-view pruning produce a supported, converged real Q2 capture refinement
(0.995 px RMS, 0.308 outlier fraction, full pose/depth observability) while
near-static Wolf evidence is refused for weak parallax.

**Prediction-penalized tracks and radial observation model (2026-12-16).**
Patch matching scores candidates by NCC minus a quadratic step from the
depth-predicted landmark, suppressing repeated-texture matches along the
epipolar line; the capture factor graph supports a fixed radial distortion
coefficient with analytic Jacobian for calibration probes.

**Minimal five-point essential solver (2026-12-16).** The calibrated
essential hypothesis bank uses a deterministic multi-start Gauss-Newton
minimal five-point solver over 5-DOF relative pose (rotation + translation
direction) and five Sampson epipolar equations with known intrinsics, with
the normalized eight-point estimate retained as fallback.

**Epipolar-guided pixel tracks (2026-12-16).** Feature matching constrains
the local patch search to the prev-current epipolar line when the observed
camera baseline exceeds the near-static prior, with full search fallback;
on pruned real Q2 evidence this reaches full pose/depth observability while
the residual support floor still governs refusal.

**Robust factor-graph weighting and outlier bounds (2026-12-16).** Pose-
landmark refinement uses Huber IRLS per-observation weights, prunes singular
landmarks before refinement, reports median/p90 residual and bounded outlier
removal with an explicit maximum outlier fraction; retained inlier RMS below
the support prior is still refused when too many observations must be
rejected or observability falls short.

**Dense pixel-track priors and support floor (2026-12-16).** Tracker priors
lower NCC acceptance to 0.5 with denser per-view features, reaching full
pose observability on a pruned real Q2 subset; the graph still refuses claims
whose real subpixel residual exceeds the 1 px support floor or whose egregious
landmarks lack depth observability.

**Direct observed pixel-feature tracks (2026-12-16).** Observed RGB frames
yield normalized-cross-correlation patch tracks with parabolic subpixel
peaks, depth-initialized landmarks and multi-view linear triangulation; sparse
views can be pruned with remapped landmarks, and the factor graph still
refuses partial-support real graphs until pose/depth observability is full.

**Reprojection-gated observed tracks (2026-12-16).** Landmark association
requires bidirectional reprojection consistency within a pixel prior before
depth-lifted observations from disjoint views may merge, rejecting false 3D
neighbors; the factor graph still refuses weak-parallax/underconstrained
real graphs rather than promoting them.

**Multi-view landmark association and observability refusal (2026-12-16).**
Depth-lifted per-view capture points are deterministically associated into
multi-view landmarks by centroid proximity with at most one observation per
view per landmark; the factor graph reports pose rank and depth-observable
landmark counts and refuses underconstrained or high-residual claims rather
than promoting them.

**Joint pose-landmark factor graph (2026-12-16).** Capture evidence can be
refined by a joint Schur-complement graph over view poses and landmark
positions with shared intrinsics, pinned first-view and monocular scale gauge
(7 DOF), Levenberg damping and pose observability rank/condition; graphs
without multi-view landmarks are refused with unchanged evidence rather than
claiming pose refinement.

**Mixed-closure envelope consonance qualification (2026-12-16).** Observed
support quads in a mixed closure must lie on an inferred envelope surface
(normal alignment, plane distance and in-plane pad priors); visual validation
still finds floating fragments on real seeds, so the mixed closure remains
opt-in and production stays on the labelled inferred envelope.

**Mixed observed+inferred closure (2026-12-16).** Coherent observed planar
supports above the support-atom floor can be combined with labelled
InferredClosure gap quads under a provenance/material/form/area parity gate;
real seeds currently reach only ~20-23% observed envelope area and remain
opt-in pending coverage/visual qualification.

**Observed planar-support closure gate (2026-12-16).** Observed contact
authority extracts deterministic RANSAC plane supports over atom positions
only, tiles each support's occupied in-plane cells into material-preserving
merged quads, never replicates observed patches along the module axis, and
accepts the observed carrier only when the uncovered residual-atom fraction is
below 5% alongside bounded envelope area and full projection parity; otherwise
the closure remains the labelled InferredClosure envelope.

**Planar-homography focal calibration (2026-12-16).** When the observed point
cloud is rank-2/planar, shared pinhole focal length is estimated from centered
image-coordinate homography constraints pooled across views; rank-3 captures
decline the constraint rather than reporting an unobservable focal.

**Bootstrap uncertainty for projection hypotheses (2026-12-16).** Held-out
RMS uncertainty is estimated by deterministic landmark-track bootstrap with
replacement over the capture evidence, reporting per-hypothesis mean and
central 95% intervals in `CaptureModel` and the assess CLI.

**Supported-hypothesis bootstrap and capture observability gating
(2026-12-16).** Perspective is scored only on multi-view tracks; families
that cannot fit are omitted (no sentinel 1000 px), and the deterministic
bootstrap resamples associated landmark tracks so CIs cover exactly the
supported families. `CaptureModel` adds measured `depth_spread_ratio`,
`baseline_ratio`, `multi_view_tracks` and `full3d_observable`; flat depth
floors confidence at 0.35 and `ProjectionSubspace` requires >=2 views,
multi-view tracks, motion, baseline >=0.05 and depth spread >=0.10 for
`Full3D`. Measured current bundles: Q2 `Full3D` conf 0.858; Wolf `Planar`
conf 0.564; single-view Raptor 2D `Planar` conf 0.342.
`p1_refinement_gate.py` 21/21; capture tests 33/33.

**Uncalibrated fundamental hypothesis (2026-12-16).** The capture
hypothesis bank adds a normalized 8-point fundamental matrix per view pair,
scored by Sampson distance on held-out correspondences; calibrated essential
and intrinsic estimation remain open.

**Whitened observability as model field (2026-12-15).** `CaptureModel`
carries the optional `WhitenedObservability` report populated by
`assess_capture` at the default pixel sigma; the assess CLI exposes rank,
singular values, condition, gauge dimension and observable covariance.

**Ranked projection hypotheses with held-out scoring (2026-12-15).** The
capture model ranks calibrated perspective, scaled-orthographic affine and
per-view planar homography hypotheses over the same observations using
held-out point RMS and BIC, preserving confidence/ambiguity rather than a
single RMS ratio. Essential/fundamental models and intrinsic estimation remain
open.

**Whitened-Jacobian observability (2026-12-15).** Pose observability is
computed from the whitened reprojection Jacobian `J_w = Sigma^{-1/2}
dr/dtheta`: singular values, condition number, pseudoinverse covariance on the
observable quotient, and explicit orthonormal gauge nullspace directions. This
separates measurement uncertainty from true rank deficiency; joint
intrinsics/depth/landmark marginalization and held-out bootstrap remain open.

**Robust capture normals from depth neighborhoods (2026-12-15).** Bundle
capture normal estimation fits a local PCA plane over the depth-lifted sample
neighborhood inside a depth band (rejecting discontinuities) instead of only
a raw neighbor cross; degenerate neighborhoods fall back to the cross. The
same capture model and subspace selector consume the fitted normals.

**Robust plane/contact estimation from noisy depth (2026-12-15).**
`rheo_dzog::plane_fit` fits planes deterministically by RANSAC and
covariance-weighted PCA over depth samples with per-sample sigma inliers and
coherent measured-normal orientation, then propagates normal/offset
uncertainty, span and confidence; plane pairs score acute dihedral angle,
contact side sign and confidence. Noisy planar wall, box and two-plane corner
fixtures certify the estimator; observer/capture wiring remains open.

**Unified capture corpus assessment (2026-12-15, partial).** One
`assess_capture` path reports the algebraic model, residuals, confidence,
selected subspace and refusal reasons over local reconstruction bundles and
synthetic 2D/2.5D/3D, frame-shuffle, static-clip and refusal controls; reports
land under `/mnt/storage/opencode/capture_model/`. Controls and 34 local
bundles pass; the 100+ game-source corpus remains open.

**Temporal linking of homography and depth-aware models (2026-12-16).**
Projective homography and inverse-depth affine flow fits join the temporal
tracker: each blends exponentially toward new observations and coasts for a
bounded number of occluded frames before retiring.

**Depth-aware parallax flow family (2026-12-16).** The layered observer
posterior also fits an affine-plus-inverse-depth flow model
(`median_depth / depth - 1`) per frame from measured depth, capturing
camera-translation parallax alongside affine and projective hypotheses.

**Projective homography flow family (2026-12-16).** The layered observer
posterior compares affine world-flow hypotheses with a fitted 8-parameter
projective homography flow model, covering rotational/planar projective
motion without forcing it through an affine approximation.

**MLESAC/T-Linkage world-flow model selection (2026-12-15).** World-flow
hypotheses are minimal affine fits from deterministic valid-cell triplets,
scored by a Gaussian+outlier mixture log-likelihood, deduplicated, clustered by
complete-linkage Jaccard preference distance, and refit by least squares on
each cluster's inliers, yielding up to three temporally linked models.

**Multi-clip observer calibration (2026-12-16).** The same held-out
calibration and leak checks aggregate over multiple observer records with a
shared contiguous train fraction, so named attachment cues are calibrated
across counterfactual clips rather than a single series.

**Observer held-out calibration and leak checks (2026-12-15).** Observer
records evaluate a contiguous held-out temporal block: attachment-page
confidence/alpha thresholds are calibrated on the train block, held-out
precision/recall is reported, and page, world-provenance, layer-coverage and
occlusion-order leaks are counted explicitly.

**Temporal world-flow linking and occlusion ordering (2026-12-15).** The
two-model world-flow hypothesis bank is linked across frames: observed affine
models associate to nearest unmatched tracks within a coefficient prior, blend
exponentially toward observations, and coast for a bounded number of occluded
frames before retiring. Each observer layer frame carries an explicit per-cell
occlusion order (viewport, held, dynamic world, static world, unknown) beside
class/confidence/provenance; validation enforces its extent and range.

**Measured 3D camera-local held support plane (2026-12-15).** Observer-held
attachment geometry is measured in the camera frame: held cells contribute
depth-lifted camera-local points accumulated as first/second moments, and the
support plane is fitted by covariance PCA (normal oriented into the +z camera
hemisphere, offset `-n·centroid`). The axis-aligned depth plane remains only
the <3-point/degenerate fallback. Temporal linking and occlusion ordering
remain open.

**Subspace-gated observed projection parity (2026-12-15).** The
observed-contact gate validates the selected `ProjectionSubspace` against the
projected seed support: planar captures require quads parallel to the assessed
plane normal; orthogonal-extrusion captures require normals orthogonal to the
extrusion span or aligned with the base plane normal; full-3D imposes no
orientation restriction; refused subspaces reject observed projection. A
subspace-gated observed-seed plan matches the `HolonComplex` with zero cell
mismatches.

**Capture assessment persistence and consumption (2026-12-15).** The bundle
schema includes `observed/assessment` carrying the serialized `CaptureModel`.
The generator assesses the finished bundle and persists the section;
`--unfold-scene` reads or computes it, selects `ProjectionSubspace`, and
carries it into `UnfoldOptions.capture_subspace`; the player reads the same
section into `WindowOptions.capture_subspace` before building the stream
window. One assessment, one subspace selection, one unfoldment path.

**Projection subspace selection from capture algebra (2026-12-15).**
`ProjectionSubspace::from_model` turns the measured `CaptureModel` into the
minimal lawful unfoldment subspace: `Planar` for coplanar geometry,
`OrthogonalExtrusion` for coplanar/layered captures with motion tangent or
parallel-plane normal, `Full3D` where rank supports it, and `Refused` on
assessment refusal or confidence below the named prior
(`SUBSPACE_CONFIDENCE_PRIOR = 0.02`, `EXTRUSION_TANGENT_PRIOR = 0.25`).
`UnfoldOptions.capture_subspace` carries the selection into the same
unfoldment/closure path (extrusion sets the continuation axis; refusal
suppresses inferred architecture closure). No game-type branch appears.
Remaining A4: persist the assessment in `observed/assessment` and consume it
end-to-end during bundle generation.

**Localized seed-lamp transport + floor contact AO (2026-12-15).** Observed
ceiling-feature emission carries a named luminaire flux gain
(`OBSERVED_LUMINAIRE_EMISSION_GAIN = 4.0`) so seed-placed fixtures participate
in localized transport/shadows rather than reading as flat decals. Floor
contact AO excludes doorway V thresholds and keeps only side-wall U contact;
per-tile variation fades into the derivative-antialiased grout band. Rheo now
reports localized lamp lighting/AO present and clean motion; residual brick
texture shimmer and edge aliasing stay open.

**Visible crown/lamp projection + brick edge AA (2026-12-15).** Emissive
feature lamps carry a seed-tinted warm-white core and depth/room-slot offset
from non-emissive ceiling decals; the inferred closure crown projects a real
cornice profile (wall band, underside soffit, inner fascia). Brick per-face
variation fades into the derivative-antialiased joint band. Direct-still and
clip Rheo reviews now report visible crown/lamps and clean motion; residual
floor/door aliasing and lamp shadow/falloff strength remain open.

**Feature frame placement and crown trim (2026-12-15).** Observed feature/lamp
quads are placed on the derived seed frame (corridor walls/floor/ceiling) so
fixtures/decor land inside the inferred surface envelope instead of raw seed
bounds. The inferred closure adds a seed-invariant crown/trim band (role 11,
accent material) with height derived from frame height × observed opening
share. Default Wolf now shows ceiling fixtures/wall signs/floor features and
remains clean in motion; residual texture/edge aliasing and lighting contrast
stay on the visual closure list.

**Observed-atom connectivity (2026-12-15).** Observed contact projection
clusters same-material atoms in a spatial grid when a fitted mean plane keeps
every member within a seed-residual-scaled tolerance, turning per-atom patches
into connected coplanar support patches (Wolf 3174→1559 for 3176 atoms; Q2
6174→1923 for 6186) while preserving parity. Only patches averaging ≥4 atoms
replace the closed inferred envelope; sparser certified patches remain labelled
support records plus the envelope closure.

**Grammar quarantine (2026-12-15).** `plan_masonry` and `plan_corridor` are
`#[cfg(test)]` only; production `architecture_plan` always uses observed
contact/feature projection plus `inferred_surface_closure`, and
`UnfoldOptions` defaults to the observed path. `scripts/holon_conformance_gate.py`
enforces the quarantine and default, failing on production grammar call sites
or TemplateGrammar fallback. Full observed atom surface connectivity remains
open.

**Inferred surface envelope closure (2026-12-15).** The observed production
branch no longer calls the archived `plan_masonry`/`plan_corridor` builders for
underdetermined surfaces; `inferred_surface_closure` derives floor/ceiling/side
walls and pitch-spaced portal walls (opening width/top from observed room
`opening_share`/materials, with two-bay continuation) purely from the seed
frame and labels every quad `InferredClosure`. Default output carries no
`TemplateGrammar` provenance; archived builders remain for diagnostics until
full quarantine.

**Observed production promotion (2026-12-15).** Observed-contact projection
now canonicalizes two-sided plane orientation and clusters with tight
normal/offset buckets; real Wolf seals cover all observed atoms (3174 contact
patches). Seed feature/lamp closure projection and parity gate certify every
feature record (material/form/emission/lamp role/provenance), and periodic
module tiling carries the closure into the render window. `dzog-play` defaults
to this production path (opt out with `RHEO_GRAMMAR_BASELINE=1`); connected
compact contact quads are the exact carrier, while sparse atom clouds whose
contacts do not determine closed surfaces use a labelled `InferredClosure`
surface envelope (0.3) plus observed feature/lamp closure rather than
`TemplateGrammar`. Full retirement of the archived grammar builders remains
open.

**Moment agreement gate (2026-12-15).** `rheo_dzog::agreement` projects fixed
Wolf/Q2 observed seeds into deterministic `24^3` Holon support fixtures and
compares every registered analytic moment against the same-support
`flux_cascade` by relative spatial error, energy bias, cost p50/p95 and a
declared per-moment tolerance, recording `agrees` or `retain_analytic`.
`scripts/moment_agreement_gate.py` validates both fixed fixtures; current
verdicts retain four analytic closures on each seed because the field solve
costs ~8-20k× more while some proxies disagree, so closures remain labelled
rather than deleted. Temporal stability, image-space diff and GPU cascade parity
remain open.

**Reference flux oracle on the Holon support (2026-12-15).**
`rheo_dzog::reference_flux` provides the CPU `flux(p,n)` / `flux_cascade`
reference path: opaque boundary cells from the packed Holon support become
occluders and the existing direct + one-bounce diffuse probe solver computes
visibility/direct/indirect/total with provenance. It shares the renderer's one
support and never creates a second geometry world; GPU cascade parity and the
B4 agreement gate are still open.

**Seed-derived lighting balance (2026-12-15).** `LightingClosure::from_seed`
derives ambient fill, luminaire gain, one-bounce gain and sky gain from seed
material luma and observed feature emission; it is the default when no
per-bundle `.fit.json` exists, with fit/env overrides still winning. Remaining
role branches and waveform priors are still open in B2.

**Seed-derived luminaire/trim closure (2026-12-15).** `MaterialClosure::
from_seed` closes shader lamp white mix/radiance and crown trim level/neutral
tint from seed material albedo luma/chroma and observed feature emission, passed
through `HolonParams.arch6` (`set_architecture_material`). Remaining
role/material/luminaire constants are named priors in the moment registry; a
shader token test gates the closure bindings.

**Procedural material/edge AA (2026-12-15).** Analytic role material waves,
grooves and grain are band-limited by screen-space derivatives; the ceiling
rib phase is continuous in world space (no per-panel discontinuity), joint and
seam AA widths derive from the pixel footprint, and brick faces/seams stay
crisp near while fading smoothly at range. Fresh direct-still and 4 s clip
reviews report clean edges/motion.

**Seed-derived aerial-haze closure (2026-12-15).** `AerialHazeClosure::from_seed`
replaces the four fixed aerial-haze shader literals with values measured from
the seed's recurrent motor path scale and aperture/opening share; the closure
passes to the exact-architecture shader through `HolonParams.arch5`
(`set_architecture_haze`), and its formula normalisation constants remain named
in the moment registry. Other moments' seed/prior conversions remain open.

**Transport moment registry (2026-12-15).** `rheo_dzog::transport_moment`
names the five active analytic closures (contact AO, aerial haze,
material/form reflectance, sky/ambient, luminaire flux) with measure, inputs,
provenance, default-enabled state, shared-support/seed-derived flags, named
fixed priors and unmeasured agreement tolerances. All remain enabled during
the one-field-transport experiment; B2/B4 replace fixed priors and gate each
moment against the reference field solve. `dzog-gen seed moments [--json]`
reports the registry.

**Floor contact AO removal (2026-12-15).** Horizontal floor contact AO is
removed in `q2_contact_ao`: periodic floor masks cannot distinguish open
doorway thresholds from solid walls and produce artificial bands. Wall and
ceiling seams retain strengthened contact AO; architectural default ambient
is lowered to `[0.04, 0.05, 0.035]` with luminaire gain `0.75`, restrained
seed-chroma ratio `[0.55, 1.38]`/tint mix 0.40, and warm-white lamp cores.
Demo `out/1183_wolf3d_floor_ao_clean.mp4` (4 s SSAA4) is clean motion; direct
still review reports natural AO/clean floor and crown visible, while aliasing
on thin ceiling strips/door edges and lighting calibration remain open.

**Observed-projection A/B production path (2026-12-15).**
`UnfoldOptions.observed_projection` selects the gated observed-contact
projection in `architecture_plan`; the parity gate rejects inconsistent
quads, and the same quads stamp Holon support. `RHEO_OBSERVED_PROJECTION=1`
exposes the A/B path in `dzog-play`; a Wolf A/B render exits 0 with 1042
observed / 0 inferred regions and zero plan-vs-complex plane mismatches.
It remains opt-in until observed projection covers the full architectural
feature/lamp closure; the default production/demo path is still the grammar
plan.

**Observed-projection parity gate (2026-12-15).** `ObservedProjectionParity`
and `observed_projection_gate(seed, quads)` certify the first observed-contact
projection slice against the observed seed: atom coverage, projected quad
count, plane RMS, material/form/provenance consistency and inferred-leak
count; rejection fails uncovered atoms, plane RMS over `0.05 * support_cell`,
material/form mismatches or any non-observed/non-`SeedContact` quad. It is a
gate on the A/B projection path; production selection remains on grammar
plans until the complex-parity promotion lands.

**Demo visual closure tuning + doorway AO fix (2026-12-15, provisional).**
Architectural role reflectance clamps seed chromatic ratios and mixes a muted
tint so saturated seed accents do not paint neon walls; luminaire role 8
removes world-height bezel banding and uses a warm-white core with restrained
tint. Contact AO no longer applies bay-boundary occlusion to horizontal floor
surfaces (V boundaries are open doorway planes), eliminating artificial dark
threshold bands under doorways while retaining side-wall floor contact and
wall seam contact. Rheo direct-still review confirms natural AO/no bands,
no over-saturation and no motion blur with crown present; residual flags are
ceiling-strip/door-frame aliasing and soft/flat lighting. `out/1180` clip is
clean motion/geometry; aliasing/lighting remain open in `tasks.md`.

**Observed-contact projection first slice (2026-12-15).**
`unfoldment::observed_contact_projection_plan` groups observed seed atoms by
material and canonical boundary-plane bucket, projects one exact planar quad
per observed support extent, and labels it `Observed` + `SeedContact` with
source material/form; inferred atoms are excluded. `HolonRegion` now carries
producer/generation in addition to origin, with validation and packed-header
encoding; all primitive/carrier provenance surfaces (ArchQuad, ArchTriangle,
SeedFeature, ObservedTriangle carrier sentinel, HolonRegion) are explicit.
The projection is not yet wired into production selection or contact-matrix
parity, so grammar plans remain the provisional production path.

**Demo rendering slice (2026-12-15, provisional).** Exact-architecture
emissive luminaires now declare themselves shadow casters (`shadows: true`)
so ceiling fixtures enter the structural shadow stratum instead of filling the
corridor as unshadowed ambient. The crown profile is deepened to 0.42 x 0.28 m
with a 0.12 m dark reveal and role-11 trim is a brighter warm-neutral painted
profile. Demo `out/1175_wolf3d_shadow_crown_wide.mp4` (6 s, 1280x720, 24 fps,
SSAA4, pitch +0.10, FOV 62) shows the crown molding as present in a fresh Rheo
review with clean motion; aliasing and flat lighting remain flagged and are
tracked in `tasks.md` Demo visual closure. No new foundation law is claimed
from this provisional rendering work.

**Observer-attached layered substructures (2026-12-15).** `ObserverRecord`
now carries `ObserverLayerFrame`s (per-cell class over world-static/viewport/
held/dynamic-world/unknown, quantized max posterior, per-cell provenance and
class coverage) and populated `ObserverAttachment`s with an explicit
`AttachmentRelation` (3x3 viewport transform or optional camera-local PGA
motor), per-frame `AttachmentPage`s, and an `AttachmentSupport` carrying
world-seed `SeedPlane`/`SeedMaterial`/`SeedFeature`/`SeedMotor`/
`SeedAppearanceBand` records built from observed color, bbox, depth and
centroid motion. The layered posterior combines mask membership, temporal-luma
stability, screen persistence, near-depth evidence and an explicit unknown
prior. Tests cover HUD on/off and near-depth viewmodel counterfactuals,
support non-emptiness, per-cell provenance and layer-to-support leakage.
Measured Q2 base: 1 viewport attachment (30 active pages mean coverage
0.0081), layers 36x160x90, first-frame world 0.914 / dynamic 0.086; Wolf
base: 2 attachments (viewport 16 pages 0.0484; held 10 pages 0.0189; each
support planes/materials/features/motors/bands 1), first-frame world 0.693 /
viewport 0.051 / dynamic 0.256. C2b2 progress adds a per-cell block-flow
field and world-affine macro-motion hypothesis fit on observed background
cells, screen-fixed and world-mismatch cues in the posterior, posterior-
weighted soft alpha and `ObservedPageRef` source-page carriers; Q2 now yields
viewport 29 pages 0.0034 + held 5 pages 0.0003, Wolf viewport 16 pages 0.0416
+ held 10 pages 0.0237 (first-frame unknown/dynamic coverage recorded).
Still open: shape/text cues, boundary-band matte refinement, multi-hypothesis
MLESAC/T-Linkage with explicit occlusion ordering, and 3D held support.

**Falsifiers.** Each principle carries a gate. (1) The support renders
bit-exactly when derived from the complex vs the authored support (**0** of
921,600 pixels differ, 0 aperture cells; temporal history isolated per pass); a
cut changes the complex first. (2) The structural frame round-trips through
`EnfoldedFrame` with the same clock, step/dt, pages, per-region provenance,
active set, support and probes (`--enfold` PASS: step 240, dt 1/120,
observed/stale/absent 4/4/0); an absent clock or section stays a labelled
`None`, and a full observation-section round-trip is not claimed. (3)
The two-slit guided/classical contrast (**1.000/0.071**), the ×2 amplitude
invariance (no path change), and a body guided by `∇S` under the same law
(`--pilot-body`: 240 capsules, guided **1.000** vs classical **0.000**;
`--swarm`: settled **1.000**, rms **0.0433**, intrusions **0**; projectile
guidance moves exactly `guidance*dt` while its own velocity is untouched, the
projection set stamps `∇S(position)` each tick, and a guided bulk body and
shell move by `∇S(centre)*dt` while their internal velocity is unchanged). (4)
Zero-contribution frames stay `Observed`; `--bot` mismatch is **0**; the
per-region record carries generation/age and an absent origin stays absent.
(5) The contact algebra's relations are the same at every scale; a local edit
that breaks the whole is rejected. Measured: **24273** symmetric contacts,
**64** blocked, **6008** coarse contacts, provenance observed/inferred/other
**24273/0/0**, holon/projection clock **240→241**; outside-support, >4-plane and
inferred→observed upgrades are rejected. The coarse projection is a block-face
aggregation of the same relation, not a second graph.

**Honest boundary.** This is a classical field/region system using the
Bohm–Hiley formalism; it is not a quantum simulation. The implicate order is
ontological; the engine is a representation. The elevation makes the
representation faithful — not the implicate itself.

**The demo.** Make the relationship visible: the whole (the pre-space/complex)
→ the subtle form (the field's phase/`Q`) → the explicate forms (the caustic,
the refraction, the particle paths). `out/1019_twoslit_story.mp4` is the first
public cut: a dark Q plate, one hero guided path, the two slits, the screen
fringe bars, the classical control and staged captions, with the measured
**1.000 / 0.071** contrast. `out/1020_glass_dark.png` is the second cut: the
same ring field with the dark glass form and with the form removed, so the
bending is the figure and the straight field is the control.
`out/1021_matter_light.png` is the third cut: matter as the dark silhouette
that occludes the rings, light as the same ring field with no object. The
public cut begins with `out/1022_field_window.mp4`: a fine grid is the only
visible thing; the glass form bends it, and removing the form leaves the grid
straight. This is active information in the book's sense — a weak form
in-forms a much larger field — without a quantum word on screen.
`out/1025_implicate.mp4` (39 s) joins the field window, **light in flight**
(a pulse through the demo3d room, revealed in time-of-flight order) and the
matter/light plate, and ends on the honest boundary: *The whole is inferred,
not shown.*

The public cut is the no-text `out/1031_light_tof.mp4` (30 s). It is one
first-arrival field on the demo3d room support: an eikonal solve where free
space advances at one metre per metre, dielectric cells at their index
(`n = 1.42` for the glass sphere), and opaque panels and capsules are not
paths. The field's iso-contours are drawn as latent blue phase lines; the
glass volume's internal phase lags by the optical path through its thickness.
The left lamp flashes; each visible surface answers only when the front
reaches its own arrival time; the front wraps around bodies. The steady room
holds, then the same wave runs back to the lamp: the room enfolds. No captions,
no end card. The text is not the demonstration; the change is.

The depth-edge `out/1029`, the three-act `out/1028`, and the captioned
`out/1025` remain as experiments; the pilot-inclusive 35 s cut remains for the
measured **1.000 / 0.071**. The viewer sees the chain; the implicate is the
whole, inferred, not a visible object. The arrival field is a scalar
first-arrival approximation, not a Maxwell solve: it has no reflection,
caustic focus, or diffraction. It is an illustration of the phase relation,
not the implicate order itself.

A companion experiment tests the book's holographic illustration:
`out/1036_hologram_room.mp4` (24 s) shows the room's Fourier plate beside its
reconstruction; a window shrunk to 4.5% of the frame still reconstructs the
whole room, blurred but recognizable. This is scalar Fourier optics, not the
quantum implicate order and not the engine's 3D light field. A guided-flow
control `out/1037_guided_flow.mp4` (8 s) draws the arrival gradient as a
moving screen-space LIC; it reads as moiré, not as guidance. The public cut
remains `1031`.

The split comparison was revised to a single view.
`out/1038_hologram_inline.mp4` (24 s) reconstructs the room through a
shrinking Fourier aperture and phase-locks fine fringes to the room's depth;
the world and the interference share every pixel. The fringes strengthen as
the aperture closes and fade as the world sharpens. It is a holographic
interferogram visualization of the rendered room, not a literal Fourier
reconstruction of a 3D field. `out/1039_guided_flow_wave.mp4` (30 s) keeps the
`1031` pulse as the base and shows the arrival-gradient flow only ahead of the
front, so the light radiates and the flow leads it. Neither replaces the
public cut yet. `1038` is cut: the inline hologram only blurs and sharpens,
without the plate, the illumination, or the whole-in-each-part. `1039` is
kept. The next step replaces its screen-space flow with a real 3D medium and
a phase-form counterfactual: the same pulse and medium with and without the
glass form, so the form's guidance is causal rather than a reversible effect.
That test is negative: the with/without-glass 3D fields differ at the
wavefront by 0.04% of pixels, because the glass only delays a local region.
A volumetric medium makes the light physical but cannot make the form-
dependence visible. The room's first-arrival field is a light-time phase, not
a quantum phase; it is the wrong field for active information. The next cut
moves 1039's visual grammar to the two-slit pilot-wave chamber, where the
one-slit/two-slit form changes the field and the guided paths globally.

The two-slit chamber demo starts at `./twodemo.sh`
(`scripts/twoslit_dust_demo.py`): a side-view chamber, a continuous 3D medium
whose density is the two-slit wave intensity, ray-marched with a slab profile,
and a screen carrying the same intensity as warm fringes.
`out/1044_twoslit_toggle.mp4` is 18 s, 1280x720, no text. The medium is
smooth interference bands, not a trajectory plaid; the thick slit wall and the
screen make the experiment legible. The timeline toggles two slits → one slit
→ two slits with a which-path detector. The one-slit wall really has one
aperture. In the which-path state the detector rings appear, the coherent
cross term is removed, and individual gold tracks pass through one slit or the
other; the screen loses its fringes. That is the form's effect visible without
labels, and the measurement case is explicit. The earlier `1042`/`1043`
single-state cuts remain for comparison. This is a Python
volumetric prototype, not the engine density march: in volumetric mode the
renderer's density pass replaces the scene with its own carrier, so it cannot
composite over room geometry. That is a measured design constraint for the
engine port, not a permanent limitation of the field.

The room's whole-field version is `out/1046_implicate_ambient.mp4` (30 s):
1039 with a 10% ambient whole-room base. The room is present before the pulse,
the wave unfolds it, and the return leaves the whole. This is the book's
light-field analogy: the order of the whole room is enfolded in each region,
and the pulse is the explication. The two-scale cut
`out/1045_implicate_two_scale.mp4` (36 s) joins the ambient room intro, the
two-slit toggle, and the room return. The room carries the whole-field
unfoldment; the chamber carries the form and the which-path measurement. The
implicate order itself remains inferred; these are lawful visualizations, not
a quantum simulation.

The level-first cut `out/1048_level_unfold.mp4` was **cut**: the warped depth
contours read as a compositor veneer, not the level's own implicate order. The
level-first direction is now the procedural forest, `out/1049_forest.mp4`
(8 s): a night clearing authored as a `HolonBlueprint` of 24 parts and
projected into 3,205 regions, 945 grass/trunk capsules, 89 foliage/rock
spheres, 15 lights, and 300 fireflies. It is the blueprint's first visual
proof, not a finished photoreal scene; the measured frame cost and the
region/support projection are recorded in §3.1.1.

---

## 4. Carmack × Hiley Critique: Hard Objections & Engineering Resolutions

Per [`docs/brainstorming.md`](./brainstorming.md), no architecture ships on elegance alone. Here are the five sharpest engineering attacks on Dzog v2 and how the design answers (or bounds) them:

### Attack 1 (Carmack): *"Won't a 3D Radiance Cascade blow the 16.7 ms budget and eat gigabytes of VRAM?"*
**Resolution:** Never allocate a dense 3D cascade!
- The `HolonComplex` is **strictly sparse** (active brick pool around camera/views/sources, identical to v1's bounded residency manager) with **floating-origin clipmap rings** for large/outdoor worlds.
- By **space–angle duality**, cascade level $\ell$ doubles cell spacing ($\frac{1}{8}$ the bricks in 3D!) while quadrupling directional probes ($4\times$ directions) — so memory and compute **shrink by $2\times$ at every coarser level**!
- Concrete working-set target (3D indoor/outdoor active neighborhood):
  - Level 0 (0.25 m near surfaces, ~4,096 active $4^3$ bricks = 262k cells × 64 B `HolonRegion`): **16.8 MB**
  - Level 0–4 `CliffordRadiance` cascade (sparse active bricks × directional probes in `FP16`): **~48–96 MB** (well inside v1's 512 MB total field budget!).
  - Total GPU bandwidth per cascade update (dirty + temporal amortization over 2–4 frames for far coarse levels, full-rate for near level 0–1): **~1.2–2.2 GB/frame ≈ 1.5–3.0 ms** on a 1 TB/s-class GPU.

### Attack 2 (Carmack): *"What about razor-sharp mirror reflections, tiny point-light shadow edges, and crisp glass caustics? A 0.25 m cascade cell cannot resolve a 2 mm silhouette!"*
**Resolution:** **Hybrid Explicate Refinement on the SAME `HolonComplex`** — never a second world!
- **Direct Shadow Silhouettes:** Most pixels are deep inside lit or fully shadowed zones (resolved in $O(1)$ directly from the cascade's directional visibility + `horizon_disp`). Only pixels where the hierarchical cone query detects a **boundary transition** ($\alpha \in (0, 1)$ or high visibility variance across neighbors) fire **one short leaf-level refinement query** against the exact `HolonComplex` leaf triangles! The **target** is a 70–85% cut compared with v1's every-pixel full-BVH trace; the edge-parity gate, not the target, decides when the exact ray is retired.
- **Mirrors ($\text{roughness} < 0.08$):** Trace one reflected ray $-P_i \omega P_i$ through the exact same `HolonComplex` (coarse-to-fine empty-space skip, leaf hit, then O(1) `CliffordRadiance` lookup at the reflected hit — no recursive lighting loop!).
- **Sharp Caustics (Glass Ball / Prism / Water):** Refractive boundaries with high curvature inject coherent flux bundles directly into the fine receiver level; where $|\det D\Phi|^{-1}$ exceeds the coarse grid's Nyquist limit, an **adaptive fine `HolonRegion` chart** (using the exact same `HolonRegion` / `CliffordRadiance` schema!) refines the focal receiver patch. One operator, zero shape-specific `if lens_radius > 0` branches!

### Attack 3 (Carmack): *"What about observed-video reconstruction (Rheo bundles)? A bundle gives you observed RGB pixels/cards/lightmaps — you must not destroy rail parity or re-light static observed ambient!"*
**Resolution:** Provenance remains the absolute boundary.
- Observed surfaces (`Provenance::Observed`) keep their bundle base appearance and observed lightmaps untouched as the base radiance.
- The `CliffordRadiance` cascade evaluates **dynamic / delta excitation** (moving lamps, burning cells, projectiles, opened doors, breaches) or full relighting *only* where declared, composing via `L_out = L_base + L_field_dynamic` and setting the `Inferred`/`Relit` provenance bit **iff** the quantized output differs from base.
- Zero-contribution field samples **never** taint an `Observed` pixel. In 2D pixel-art bundles ($d_z = 0$), shading runs at native chart resolution and quantizes to the observed palette before integer-nearest upscaling.

### Attack 4 (Hiley): *"Are you sneaking Cartesian atoms back in through the leaf triangles and brick grids?"*
**Resolution:** Keep the ontological hierarchy honest.
- Leaf triangles and $4^3$ bricks are **explicate discretizations / quadrature samples** of an underlying relational complex — just as Bohm & Hiley's discrete square contact matrix $C_{ij}$ (*The Undivided Universe* p. 376) is one locally connected representation of pre-space.
- No law in the engine branches on `Triangle` vs. `Brick` vs. `Voxel` vs. `ObjectType`; every transport, material, and event operator acts on **distinctions, apertures, boundary planes, material records, and provenance**.

### Attack 5 (Both): *"A full rewrite throws away 400 passing tests and a working 15.5 ms deferred renderer. How do you actually get from v1 to v2?"*
**Resolution:** **Zero big-bang rewrite.** Section 6 defines a 6-stage incremental migration ladder where every single stage keeps `demo3d --fixture` (0 px parity), `--bot` (`prov mismatch 0`), `rheo-breakout`, and the 1080p60 budget green!

---

## 5. Performance Budget & Hardware Analysis (Target: 1080p60 ≤ 16.7 ms)

All v1 figures below are **measured** (`tasks.md`, 2026-11-20); all v2 figures are **planning budgets to be verified by measured pass-partition gates**.

| Pipeline Stage | Dzog v1 Measured (1080p) | Dzog v2 Target (1080p) | Architectural Reason for Delta |
|---|---:|---:|---|
| **0. Frame / Active Residency** | ~0.3 ms | **0.2 ms** | Same idempotent `ActiveSet` + floating-origin PGA motor. |
| **1. Matter & Memory Step** | ~1.5–2.5 ms (active shots) | **2.2 ms** | Sparse GPE/MLS-MPM/Shell + 4-channel relaxation residuals on one support. |
| **2. `HolonComplex` Dirty Aggregation** | *(spread across 5 syncs)* | **0.6 ms** | Replaces separate BVH/support/aperture/optics/scatter CPU-GPU syncs with one GPU dirty-brick mip pass. |
| **3. Unified Clifford Radiance Cascade** | ~2.5–4.0 ms (GI + scatter + charts + shadow_field) | **3.0 ms** | Replaces 4 separate grid passes + 16-light direct accumulation with one directional space-angle cascade (**O(1) in light count**). |
| **4. Explicate Visibility** | **0.35 ms** (static raster) + trace fallback | **0.8 ms** | Same `R32Uint` visibility id raster + compact dynamic/implicit leaf resolve. |
| **5. Modular Surface–Medium–Form Resolve** | **~10–12 ms** (16-light loop + 3.3 ms BVH shadow + glass/relief) | **3.5 ms** | **Biggest win:** eliminates 16-light loop and cuts full-BVH shadow rays by ~75% via cascade + silhouette-only refinement; modular shader eliminates register spills. |
| **6. Acoustics (ROM) & Presentation** | ~0.5 ms (FXAA) | **1.0 ms** | Certified portal ROM + filmic/TAA/FXAA + bloom presentation. |
| **Total Frame (p95)** | **15.1–15.8 ms** (room), **17.6 ms** (old stress) | **~11.3 ms** (**5.4 ms headroom**) | Scales to 100+ dynamic lights (burning rooms, spells, explosions) without breaking 16.7 ms. |

**Shader & Codebase Hygiene Targets:**
- `room.wgsl` (4,384 lines, 46+ bindings, **283.6–412.7 s** cold compile measured) → **4 modular WGSL shaders** (≤600 lines each, ≤12 bindings each) with a **≥10× cold-compile reduction**, measured per module.
- `room.rs` (11,290 lines) → factored cleanly into `holon.rs`, `radiance_cascade.rs`, `visibility.rs`, `resolve.rs`, `micro_form.rs`.

---

## 6. Incremental Migration Roadmap (Dzog v1 → Dzog v2)

Every phase maps directly onto the existing workspace (`crates/rheo-algebra`, `crates/rheo-dzog`, `crates/rheo-dzog-render`, `crates/dzog-play`) and requires a passing measured gate before advancing:

| Phase | Milestone | Concrete Changes | Hard Falsifier / Gate |
|---|---|---|---|
| **V2.0** | **Modular Shader Split & `HolonRegion` Schema** | Add `HolonRegion` (64 B) & `CliffordRadiance` (32 B) POD types in `rheo-algebra` / `rheo-dzog`. Split `room.wgsl` into visibility, transport, and resolve modules without changing behavior; enforce one static call site per heavy resolve kernel and one traversal loop per BVH. | Fixture parity **0 px**, `prov mismatch 0`, cold pipeline compile drops >10×, p95 ≤ v1 baseline (**≤15.6 ms**). |
| **V2.1** | **Two-Sided Distinction & Dirty-Brick `HolonComplex`** | Unify `support_tex`, `gi_aperture_tex`, `optics_tex`, `scatter_support`, and `portals` into the hierarchical `HolonComplex` with a dominant PGA plane $P_i$, a **2–4 plane set at coarse levels**, and a two-sided `[A, B]` split. The coarse GI support is a projection of the same complex (`HolonPack::project_support`), reprojected on every holon upload. | **Zero light leak** across a 0-thickness opaque wall in a synthetic thin-wall test; cutting the brick wall updates shadows/GI/apertures in **one** dirty-brick mip pass (≤0.6 ms); `demo3d --wall` / `--support` / `--debris` pass. |
| **V2.2** | **Coarse Plane Set, Corners, and Contact AO** | Store a dominant plane plus a **2–4 plane set** with per-plane aperture/transmission at levels ≥1, or a directional visibility function; derive contact bevel/AO from adjacent plane wedges $|P_i \wedge P_j|$, never from a decal or screen-space halo; cover corner, wall/floor, and thin-wall-in-one-brick. | Corner + wall/floor + thin wall in one coarse region leak/smear **≤1 LSB**; bevel/AO A/B reads as geometry; no per-material shading branch; p95 ≤15.6 ms; fixture parity 0. The 0.083 m GI stair-step is removed by the sealed directional visibility; the contact-AO falloff/bevel and the full corner + wall/floor gate remain. |
| **V2.3** | **Clifford Radiance Cascade (Hybrid Prototype)** | Replace the isotropic `gi_cascade.wgsl` + `scatter_tex` + `FieldChart` atlas with the directional `CliffordRadiance` cascade; **keep the exact key-light ray** and the 16-light loop until the edge-parity gate. Retire them only after the next row. | **200 burning fire cells** render at **≤16.7 ms** (1080p) with O(1) resolve cost; **directional color bleed** (a white receiver beside a red wall carries the red-tinted bounce in the wall's direction, decreasing with distance; no isotropic gray, no per-material bleed branch) and portal shafts beat the v1 reference; scale-invariance test (`2×` emission leaves coherence/pass-count unchanged). |
| **V2.4** | **Retire the 16-Light Loop and Exact Key Ray** | Only after V2.3: remove the per-pixel light loop and the exact `shadow0` ray; keep glass/mirror refinement. | Per-pixel resolve flat as emitters go **8 → 128**; shadow-edge parity **0 px** on the fixture; 200 emitters ≤16.7 ms; p95 ≤15.6; no second world. |
| **V2.5** | **Unified Refractive & Specular Versors (Retiring `caustic_chart`)** | Implement Clifford reflection sandwich ($-P\hat{\mathcal{L}}P$) and Snell refraction versor + curvature Jacobian $|\det D\Phi|^{-1}$ with optical form regularization $Q_{\text{opt}}$ inside the cascade + adaptive fine receiver chart. | Delete `caustic_transport` and `if lens_radius > 0`; glass ball (`--look`), water pool (`--water-close`), and prism dispersion pass forward-splat reference gate within declared error. |
| **V2.6** | **Micro-Form & Contact-Bevel Explication** | Compute edge bevels and contact AO directly from adjacent plane wedges $|P_i \wedge P_j|$ in `HolonComplex`; wire data-driven micro-form (cloth weave, brick mortar, wear, volumetric fire) into `explicate_resolve.wgsl`. | Visual realism gates (V1–V8 in `tasks.md`) pass with zero bitmap assets, zero double-relief on tessellated meshes, and p95 ≤14 ms at 1080p. |
| **V2.7** | **Full World Simulator Proof (2D + 3D)** | Wire `EventGroupoid` ledger, `ResidualStore` persistence, copy-on-write `ActiveSet` counterfactual branching, and multi-view `FieldView` across: (1) 2D observed bundle (`rheo-breakout` / Pac-Man / Raptor), (2) 3D observed Quake 2 BSP with live destruction + fire + flooding, (3) 2-observer split-view parity test. | All three showcases pass with zero per-game branches, `prov mismatch 0`, leave/return persistence exact, 2-observer simulation digest bit-identical, and MP4 proof clips recorded in `out/`. |

**V2.1 measured refinement (2026-11-20).** The coarse GI support is a
projection of the one complex, not a parallel cache: `HolonPack::project_support`
maps every boundary region's fine cell into the GI grid (`1` free, `0` closed,
`2` transmissive, aperture = least plane transmission), and
`RoomRenderer::upload_holons` reprojects the stored base and rewrites the
support mask/aperture immediately; a generation change dirties the GI bricks
once. `upload_holons_support_only` separates the support projection from the
direct DDA, so the observed-BVH reference reads the same complex-derived
support while its direct shadow stays the observed leaf authority. A
0-thickness synthetic wall leaks **0 LSB** over 341,432 receiver pixels, cuts
to open in **one frame**, and moves **4,608 → 0** support cells for both the
observed and holon strata. With GI on, the two strata match (observed/holon
24.59, leak 0); the 32-frame cut converges to 225.77 vs open 225.52 (peak 5,
temporal field). The product `Scene` base support is now derived from the one complex:
`HolonComplex::stamp_shell` stamps the wood and brick shell triangles and the
floor into the complex, and `project_support` writes the `FieldSupport`. The
bot image is **0 px / peak 0** against the old scene-built support, `prov
mismatch 0`, and `--support`/`--debris` pass. The Scene also keeps the resident
`HolonComplex` and a cached `Arc<HolonPack>` in `RoomOptions`; the renderer
uploads only the tables when the pack changes, with the support already
projected and the plane-wedge AO gated by a 2+ plane region. A brick release
clears the complex and rebuilds the pack only on a real cell removal; the
physics support delta is mirrored. The product complex is **12 272 regions**
(32 768/65 536/192³ table); `--support` **11.41 ms**, `--debris`
**10.63/9.46/9.81/10.39 ms**, stress **15.07 ms**, warm **204–217 ms**. The post-cut physics support is now the same projection: the resident pack is
re-projected on the physics grid and only Blocked -> open cells change, so
breach apertures survive. Unifying portals/optics/scatter remains V2.1 work.

**V2.2 stair-step cause and the contact-AO slice.** The visible 0.083 m
stair-step in the GI clip is the binary coarse support cell, not a leak. A
fractional support aperture was implemented and measured; at 48×36×48 the wall
fully covers its coarse cells, so it was byte-identical and was reverted. The
directional visibility/contact term from adjacent plane wedges (`|P_i ∧ P_j|`)
is the V2.2 fix; it must add the missing direction, not merely smooth the cell.
Its first slice has landed: `holon_wedge_ao` reads the region's 2–4 plane set,
returns `1 - |dot(n0, n1)|`, and attenuates only the field term. The `--corner`
A/B (two-plane column, 0.2 m) changes **2168 px with peak 30** in a 35×178 px
corner strip; the flat floor is unchanged and a one-plane wall is a no-op. A
3×3×3 neighborhood with a `1 - d/(1.5 cell)` weight grades it into a **3212 px,
43×179** contact ring at the same peak. A 3-plane wall/floor corner base (two
walls + floor) then adds the geometric bevel: `holon_bevel_normal` turns the
surface normal toward the adjacent plane by up to half the wedge. With the AO
fixed, bevel on/off changes **3547 px, peak 30** (46×179); the AO-only slice is
3212/43×179. The product pack is 1-plane, so the bevel is a no-op there; stress
14.89. The 4-plane gate (`--corner-gate`) then puts two walls + floor + a
diagonal thin fillet in one corner brick: the 4-plane pack is resident (60 vs
31 planes) and the image is byte-identical (0 px >1 LSB, 0 smear outside the
projected footprint). The AO wedge is the dominant pair and the bevel can only
tie with a perpendicular wall, so extra planes cannot smear by construction.
The thin wall's room-corner brick now carries four planes (thin slab's two
faces + two room walls; 3202 planes) with direct leak 0, GI leak 0, edge 0/0/0,
and an exact direct cut. The sealed 5-ray GI visibility then
removes the 0.083 m stair-step: the thin-wall GI
shadow becomes the exact base (**24.59 → 11.00**), the edge profile goes
**170/5/13.75 → 0/0/0**, and the leak is 0. The cut's GI field keeps a 5 LSB
temporal residual while the direct cut is exact. The product/corner paths keep
the GI flag off until the pack is resident; the contact-AO distance falloff,
bevel, and the full 4-plane corner + wall/floor + thin-wall-in-one-region
smear/leak gate have landed.

**Scope note.** Counterfactual copy-on-write branching is a gameplay/AI track; it does not gate the renderer phases. The renderer v2 is the modular split, the region complex, the directional cascade, the refractive/form projections, and the observed provenance boundary.

### 6b. Scientific Generator Program (ECRS v2)

The generator pilot (2026-11-21) proved the plumbing — SfM, metric
rectification, the one renderer, a held-out window — but not the inference: its
family, bands and wall planes were hand-measured, its fit was a scalar
appearance score, and its 2D lift was synthetic. The next phase treats the
generator as a **probabilistic inverse projection**:

- **Evidence with covariance.** Camera poses, dense surfaces and fitted
  planes/lines/posts carry support sets and uncertainty. Observed sparse
  points stay distinct from inferred TSDF samples; each inferred sample carries
  a gradient normal, and occluded voxels are not fused. The TSDF is a
  measurement product, not a render surface. PGA3/CGA3 and Grassmann–Cayley
  algebra express incidence, motors and Euclidean relations; sparse nonlinear
  least squares remains the numerical backbone.
- **Hypothesis space.** A probabilistic relation grammar of support, repetition,
  symmetry, aperture and containment, with an MDL prior. Families are compared
  by marginal or held-out predictive likelihood, not by a residual on the
  fitting window. The current geometric graph classifies planes by gravity and
  emits parallel/orthogonal/equal-spacing repetition; its confidence ranks
  structure and is not a probability. Every support claim carries a
  structureless null, and single-fit plane inventory is not stable across
  resolutions — stability is measured, not assumed. Model count is selected by
  held-out MDL: planes are fitted on one hashed half and scored on the other
  against a uniform-volume Poisson background. On the film-run evidence this
  selects 6 dense planes, matching the seed quorum, and 0 under the null; the
  sparse split selects 6 against a quorum of 3. Cylinder MDL is null-clean but
  not yet admissible: a volume null does not preserve surface clustering, and
  coaxial shells inflate the count.
- **Calibrated posterior.** Predictive NLL, coverage at 68/95%, ECE and AUSE are
  reported separately from reprojection error. A flat posterior is `Unknown`.
  Observation-level calibration is now measured: a fit-residual scale is
  overconfident on independently registered holdout poses (68/95 coverage
  0.264/0.431). A split-conformal scale of 4.963 learned on half the holdout
  cameras reaches 0.786/0.907 on the other half, so one scalar nearly works
  but the residual law is not Rayleigh. A two-component Rayleigh mixture
  (0.679 at 0.680 px, 0.321 at 3.371 px) reaches 0.583/0.951 with NLL 1.756 on
  the untouched half, entering the 68% band by 0.003. The predictive law is a
  measured core+tail mixture, not a Gaussian; its quantile ECE is 0.0382
  against the 0.05 gate, and a 4× overconfident control reaches 0.3472.
  Active-view selection by pure new-point coverage is validated on a synthetic
  disjoint-visibility pool (1.000 vs 0.250 uniform, gain 0.750) but fails on
  the captured film-run camera pool (0.569 vs 0.526, gain 0.043; 0.011 under
  the old overlap-weighted score), because every view sees nearly the same
  points. A held-out film-run tail (18–24.7 s) gives frustum gain 0.003; two
  diagnostics (film-river 4–12 s, Q2 RTX 0–10 s) give 0.000 / 0.001. A TSDF
  raycast now replaces frustum visibility: dense MVS and a 384³ TSDF reduce
  the per-camera visible fraction to 0.234 (tail) and 0.142 (original), and
  the captured gains become 0.015 and 0.029. On a multi-room Q2 capture the
  5-view budget saturates at 0.894 vs 0.856 (gain 0.038), while 4/3/2 views
  pass at 0.224 / 0.161 / 0.426. A larger 12–32 s cave→outdoor→hall path
  (50/80 registered, 50/50 dense, 384³ at 0.530 m) gives only 0.009 at five
  views and 0.019/0.028/0.034 at four/three/two, so more rooms do not restore
  headroom. The fixed captured 5-view gate is accepted as **data-limited**: five uniform
  frames cover 0.66–0.86 of these paths, so 0.10 headroom is not a selector
  property. Synthetic and orbit validation stands. All of these projections
  are the one `CameraPose::project` observer relation, and the TSDF is an
  occlusion field on the same support. A real-geometry orbit
  pool with a 12 m range limit passes
  (0.524 vs 0.386, gain 0.138; on the new tail 0.412 vs 0.132, gain 0.280;
  shuffled 0.086–0.367), but that is synthetic-pose depth diversity, not
  captured occlusion. A 2D floor plan lifted to vertical 3D planes reproduces the
  same relation multiset, so the grammar is shared. Metric scale from a single
  global ground plane recovers a synthetic 2.0 m/unit but misses the film-run
  holdout by 19.7%. Per-segment observer-height interpolation (10 segments,
  at least three fit observers each) reduces the mean to 4.93% and passes the
  5% gate, but p90 is 10.6% and max 14.2%. A weighted local-linear height
  model (k=8) improves mean/max to 3.97%/11.77% and p90 to 8.30%, missing the
  pre-registered 8% p90 by 0.30. A Student-t IRLS variant reaches 3.83% mean
  but p90 8.52–8.62%: the tail is holdout per-observer bias, not fit-side
  outliers. A random-effect term would widen intervals, not reduce point
  error. Conditioning the local fit on conditional pose-covariance traces leaves
  the metrics identical (p90 8.30%) and the holdout error–trace correlation is
  0.005: registration covariance does not predict the tail. On a new unused
  film-run window (18–24.7 s; 54/54 registered, 53,167 holdout observations,
  median 0.331 px) the absolute gate passes with Student-t (mean 4.02%, p90
  7.29%, max 9.80%) and 10-segment interpolation (1.85/3.53/5.05%), while
  local-linear misses p90 at 8.19%. The window is nearly flat (segment scales
  0.611–0.616 m/unit), so shuffled-height (1.2–6.0%) and shuffled-segment
  (1.8–2.8%) controls include a value below the active model; spatial order is
  not discriminated. The local-linear diagnostic is p90 8.30%. The fit-residual and
  empirical-Bayes intervals fail (0.185/0.370 and 0.741/1.000). A conformal
  hierarchical interval (between-observer tau plus fit sigma, leave-one-out
  empirical quantiles) passes the original holdout at 0.700/0.950 and the new
  tail at 0.704/0.963; q68/q95 are 1.10/2.70 and 1.18/1.99. The leave-one-out interval gate is closed on both captures; an independent
  capture is still needed to confirm. An extrapolation-aware model (local
  linear inside the fit path, global linear trend outside anchored at the
  boundary) brings the end holdout to mean 4.48%, p90 **7.98%**, max 11.50%
  and the new tail to 1.31/2.54/3.91%; shuffled means are 5–6% and 1–2%. The
  5/8/12 point gate is met on both captures; the flat-tail control is
  non-discriminative. A spanning fold (film-run frames 8–19, 0.70 m height
  variation, fit on both sides) passes local-linear 0.68/1.43/1.68% and
  robust 0.54/1.06/1.23%; shuffled controls lose. The local-linear diagnostic
  remains 8.30% on the end holdout; the point tail was extrapolation-sensitive,
  not a universal scale error. Apertures are interval relations on a measured
  vertical plane; a wall segment with open ends is an edge, not a portal. A
  structure-preserving tangential null fills the sparse wall gap as often as
  the measured support does (true 5.5 m vs null 1.0–8.25 m), so no portal or
  closed observer region is admitted; both stay `Unknown`. Existing sources
  are exhausted: Q2 rooms/loop and UT99 add no bounded portal or closed region
  above the null, so real S2 is accepted data-limited; the synthetic doorway
  and solid-wall controls pass. The
- **A body is a surface with its own provenance.** A fitted capsule is not a
  nuisance to be excluded from the shell and forgotten: a point on a post is
  explained by the post, so the surface face accepts the body, and a point on a
  body's surface is its own first surface — the body cannot occlude it (the chord
  to a point on a post is shorter than the ray, so a naive first-hit test calls
  the post its own occluder). Measured on the pinned Quake seed: surface 0.858 →
  0.940, visibility 0.827 → 0.879 (268 of 271 "farther" misses lay within 0.06 m
  of a capsule surface). The same law on film: surface 0.280 → 0.507. The own-body
  test is the surface (`gap <= 0`), never a depth tolerance — a tolerance-wide
  version cost film 0.15.

- **A gate is pinned to its seed, and a control is hashed against its evidence.**
  A number measured on a seed the builder no longer produces is not a measurement
  of the builder, so the seed is rebuilt and hash-pinned (`scene from-evidence` is
  deterministic: three builds, one digest). Every null is generated and hashed in
  the gate harness; a control whose digest equals the evidence is void by
  construction (the v4 "wrong-pose" file was a byte-identical copy).

- **A gate that no capture can meet is a data requirement, not a failure.** Two
  gates are closed that way with their numbers rather than left open: V1's film
  SSIM (lattice period 10 px against 12.2 px of adjacent-frame motion — ratio 1.22,
  so correspondence is aliased; requirement ≈ half a period per frame) and V7's
  lamp (film contrast 3.6 against an instrument floor of 4.0; requirement: a
  capture with the lamps lit). Closing them this way keeps the ledger honest: the
  engine is not blamed for footage it cannot resolve, and the channel's own pass
  stands where the condition holds (Quake boxes, 97 % of the bound).

- **Correspondence itself needs motion below the period.** A band can be carried
  only where the structure's correspondence is unique: if adjacent frames move a
  periodic structure by more than one period, every carrier — a depth warp, an
  optical flow, a per-bar matcher — is aliased, and no accuracy in the surface
  model helps. Measured on the film corpus: lattice period **10 px**, adjacent-frame
  displacement **12.2 px median** (ratio 1.22), a fit-pair flow carrier registering
  at **−0.008**, and depth carriers at ≤0.09. A capture carries a periodic
  structure when the motion per frame is about half a period or less. Below that
  threshold the box corpus's behaviour returns (0.65–0.74 registration, 97 % of the
  bound). This is a capture requirement, in the same class as a lamp that is not lit.

- **A band is carryable only up to the structure's spatial period.** Carrying the
  observed high band through a depth needs the depth within about one pixel of the
  surface; at 3 m that is ~1 cm. A periodic structure adds a second bound: the
  lattice that dominates the film corpus has a period of **10 px** (bars and gaps
  ~5 px), so a depth error of a few pixels does not shift the band, it
  *phase-scrambles* it. Measured: fit-only MVS, a splat and the room's own panels
  all put the surface 0.5–1 m (5–20 px) from the truth, and the film carry
  registers at ≤0.09; the Quake boxes — large uniform surfaces — register at
  0.65–0.74 and reach 97 % of their bound with the same code. A corpus whose
  structure is periodic therefore needs a per-bar carrier (alignment or flow), not
  a finer surface model.

- **Thin structure is a symptom; surface accuracy is the cause.** The film
  corpus's roof lattice was modelled as a horizontal layer at its measured height
  (1.95 m, from 7,727 points) with its own coverage mask: it occupies only 8–10 %
  of the frame and leaves the carry registration unchanged (+0.033/−0.005/+0.069/
  +0.006). With the room's own *background* surfaces the registration is no better
  (≤0.09). So no representation of the film seed's surfaces is within the ~2 cm a
  carried band needs — panels are 1.23 m off in median, the splat over-covers, and
  the lattice is a tenth of the frame. The requirement is a centimetre
  reconstruction of the walkway's own surfaces, not a cleverer thin-structure
  patch. On the box corpus, where the surfaces are exact, the same code reaches
  0.65–0.74 registration.

- **A trellis is a layer, not a set of patches.** The film corpus's unsupported
  points (7,422 of 11,954) form four connected clusters whose largest spans the
  whole walkway (8.0 × 3.2 × 4.9 m), and their heights peak at 1.53–2.06 m with
  the camera at 1.49 m: the structure is a **roof lattice above the observer**.
  Patches (boxes) cannot represent it — a per-cluster box is a solid volume. It
  must be a horizontal *slatted* layer: a per-pixel coverage mask plus a depth.
  Choosing between the near and far layers by *range* agreement is degenerate
  (each hypothesis is self-consistent in the reference view; measured corr
  −0.005…+0.097); the choice has to be photometric.

- **A trellis defeats a single depth per pixel, and the plane fitter cannot see
  it.** On the film corpus the multi-view carry reaches 0.86 coverage and raises
  the rendered edge from 0.18 to 0.57 while the composite still loses SSIM: the
  band is carried to the wrong place. Pushing the depth by a global offset does
  not rescue it — the registration rises from 0.009 to a plateau of only ~0.07
  between +50 cm and +140 cm, against 0.65–0.74 on the Quake boxes. And the
  existing fitter yields **zero planes** on the film evidence when it is not
  given an inventory, so the thin structure is not recoverable by fitting planes.
  A corpus of thin structure therefore needs a **thin-structure fit stage** (slat
  clusters with their own depth) before its band can be carried; until then its
  SSIM clause is a composition limit, documented with these numbers.

- **One view is not a frame; the carry takes the nearest view that sees each
  pixel.** A single recorded view cannot cover the frame, because its edges fall
  outside the pose being rendered. Letting each pixel take the nearest of four
  recorded views (falling back from the splat's world point to the panel's) raises
  coverage from 0.88 to 0.96 and the Quake carry to SSIM 0.6966 — 97.1 % of the
  identity bound — with the carried edge *above* the bound's, so the residual is
  contrast, not structure. The selector for a panel's micro-form is the fit's own
  render-free structure tensor (`ReliefClass`), never a render-side score: on a
  panel where every candidate renders at or below zero agreement, importing that
  score into the fit would tune the fit to the renderer.

- **The splat refines the panels; it does not replace them.** A surfel buffer
  covers a quarter of the frame, so the carry's gain is carried by that quarter.
  Where the samples do not reach, the seed's own surfaces answer, and coverage
  rises from 0.21 to **0.86–0.95** on the Quake boxes — with registration at
  0.65–0.74 and SSIM 0.6919 against the shaded render's 0.6517 (96 % of the
  identity bound 0.7171). Depths are ranges everywhere: comparing an *axial*
  depth (20 % short at 40° off-axis) against a range buffer rejected 83 % of the
  frame as inconsistent and was the real coverage blocker.

- **The image-based channel works where the depth is valid, and the depth can be
  valid.** A normal-culled, footprint-limited oriented splat holds the surface
  within 2 cm at **0.67** of the observed points on a box corpus (Quake,
  frame_00001; 0.99 coverage, 10 % nearer), and with that depth the observed high
  band registers at correlation **0.66** and the composite beats the shaded
  render on SSIM at every pose (0.6657 vs 0.6517, bound 0.7171). The same code on
  the film trellis holds only 0.03–0.07 and registers at 0.01–0.48, because the
  points sit behind the trellis the footage shows. So the channel's precondition
  is a single-valued surface, and a trellis needs the thin structure modelled
  before its band can be carried — a composition limit, not a depth-code limit.

- **A point cloud cannot be validated as a depth by its own samples.** The test
  "does the buffer hold the point's own range at the point's own pixel" is not a
  depth test: on the film corpus both a normal-culled, footprint-limited splat
  and an independent photometric sweep put the surface 0.5–1 m *nearer* than the
  points (the points sit behind the trellis the footage shows), while on the
  Quake boxes the buffer sits *farther* (the splat misses interior props). What
  such a test measures is the scene's thin structures and the cloud's sampling,
  not the buffer's correctness. A depth stage must therefore be validated where
  the surface is single-valued (a box-like corpus) or against dense MVS with
  occlusion-aware matching — never against a sparse cloud in a trellis.

- **A splat is not a surface.** Discs sized by the reconstruction's 3-D spacing
  project large for near surfaces and then pass a 3-D proximity test for pixels
  whose true surface is metres behind, so a min-z point buffer manufactures
  nearer surfaces at almost every sample (measured at the points' own pixels:
  52 % nearer than the point for a plain splat, 100 % for an oriented one, and
  0–7 % matching within 2 cm). Depths are ranges along the ray, never axial
  depths (a 3 m point at 47° stores as 2.0 m). A surfel stage must cull by
  normal, reject edge-on discs, and limit coverage by the *pixel* footprint,
  otherwise it cannot be a depth at all — and a channel built on it measures
  the splat, not the seed.

- **A valid frame, not a small baseline, is what registers a carried band.** An
  oracle two-level plane sweep (<=1 cm depth, reading the scored view) raises the
  carried edge to 0.558 and registers the observed high band at correlation 0.48
  on the pose whose frame is fully valid, while poses with half their pixels
  excluded by the panel occlusion test or surfel holes stay at 0.01-0.03. The
  pose with the largest baseline (0.217 m, 31 px parallax) registers best; the
  smallest (0.080 m) does not. So the practical order of work for the image-based
  channel is: valid per-pixel depth over the whole frame first, then accuracy.
  Depth stages are labelled oracle until they read only the fit views.

- **Carrying a band through a parallax needs depth finer than the parallax is
  small.** The footage's high band is nearly view-independent: at the track's own
  correspondences (596 shared points between two adjacent views) the high-pass
  correlates **0.949**, while at the same pixels without correspondence it is
  **0.004**. The warp itself is exact — predicted displacement 12.4 px against
  the track's 12.2 px, residual 0.28 px, projection 0.3 px, rays 0.6° — and the
  carry still fails to register, because the depth *between* samples is uncertain
  by 5.9 cm = **8.5 px** at 3 m while the parallax it must undo is only 12.2 px
  (SNR ~1.4). Coverage can go 0.43 → 1.00 and the carried edge 0.167 → 0.46 with
  no change in registration. So this channel requires **depth resolution ≤ ~1 cm
  at 3 m**, about six times denser than the track, or an explicit 2D
  correspondence. The earlier "panel depth 1.23 m" reading was one instance of
  this law, not its cause.

- **Carrying a band costs depth, in millimetres.** The misregistration of a
  reprojected band is `(depth error / depth) · focal`: at 960×540 and 3 m, a 3-px
  band needs the surface within **2.1 cm** (1 px: 7 mm). Measured against that
  budget, the seed's panels are 1.23 m off (177 px) and the reconstruction's own
  sampling spacing is 5.9 cm (9 px at 3 m, 34 px at 0.75 m); a dense splat of the
  track raises coverage to 0.81 and the carried edge to 0.482 but leaves the
  registration at correlation 0.01–0.05. So the image-based channel is bound by
  **depth accuracy**, not by coverage, and V1's SSIM clause is a
  geometry-resolution clause until centimetre depth exists.

- **A room-scale seed cannot carry a capture-scale high band.** The seed's
  surfaces sit a median **1.23 m behind** the observed points on the film walk
  (p90 2.13 m) — the seed is a room-scale approximation of a detailed pergola, and
  the render's depth prepass draws those same surfaces. Warping the observed high
  band through that depth misses by ~170 px at 3 m, so the carried band registers
  at correlation 0.01–0.08 however the composite is tuned. Per-panel pages, the
  pose-matched carry and the render's own depth are all measured out; the
  remaining lever is a **dense per-pixel reconstruction depth** (surfels at
  capture resolution), and until it exists the V1 SSIM clause is a
  geometry-resolution gate rather than a shading gate. The sparse points are not
  that depth: 17 % coverage on a holdout frame.

- **The observed high band transfers only as finely as the depth is known.** A
  screen-space carry of the observed high-pass — unproject the pixel, project it
  into the nearest recorded view, replace the render's high band — doubles the
  rendered edge score at every novel pose (0.167 → 0.351 over eight holdout
  poses) and adds nothing to SSIM, because the seed's panel boxes place the
  surface 7-26 px off at 3 m while a 3-px-band high-pass needs about one pixel.
  The band's *energy* transfers; its *registration* does not. The carrier is
  therefore the depth prepass (per-pixel surfels), not the panel list — and at a
  recorded pose the same pass degenerates to the tautological bound (SSIM 0.588),
  which is observation memorised, not reconstruction: the gate for this channel
  must be a novel view.

- **A per-panel page cannot carry what the seed has no geometry for.** The seed
  already accepts an observed page per panel (`Panel.sample` → material texture →
  atlas tile), and it works: a synthetic stripe page raises the rendered edge IoU
  from 0.136 to 0.205. Baked from the track, the *observed* page is a measured
  negative (MAE 68.6 → 79.1, edge 0.127 → 0.081, render high-pass unchanged at
  12.6) — the footage's high frequency lives on structure the seed has not
  modelled (the pergola lattice and post edges against the sky), not on the
  panel's own albedo. The transplant bound (SSIM 0.637) is consequently a
  **view-level** bound: it is reachable only by screen-space/surfel reprojection
  of the observed view, which is the renderer's stated mode. A per-panel page
  stays the right carrier for *panel-local* reflectance form; it is the wrong one
  for missing geometry.

- **The render's missing channel has a measured bound before it is built.** The
  render keeps its low-pass and carries the source's high-pass — the upper bound
  of a source-texture reprojection. On the film gate it scores SSIM 0.637 and
  high-pass structure 0.844 against the styled seed's 0.246 / 0.317 and the
  authored control's 0.265 / 0.342, at every pose. So V1's SSIM clause is a
  capability gap with a stated headroom (+0.39 SSIM), not a metric artefact, and
  form permutation (2-8 of 20) already showed no form assignment can close it.

- **A patch's rim does not decide a ray.** A support patch's boundary is
  resolved only to its support quantum, so a ray that enters a patch inside its
  rim cannot be said to be occluded by it: the surface may end there. Measured on
  the Quake holdout: of 317 visibility misses, all 262 occlusions land within
  0.25 m of the occluder's rim (median 0.09 m). The verdict therefore asks two
  geometric questions — is a published surface (patch, body, or the point's own
  surface) at the point's own depth along its ray, and does any surface
  *interior* stand in front of it — and the seed carries each patch's margin.
  V4 P1 0.917 → 0.985 with the shuffled-xy cloud at 0.001 and the identity pose
  at 0.000; the film corpus is neutral (0.373 → 0.374). The form claim is
  separate and survives: the fitted form beats its own *permutation* on edge at
  every pose (20/19/20), while SSIM cannot be won by any form assignment at all.

- **An unidentifiable form must be reported unresolved, not fitted.** For the
  two panels that stay negative when flat, every candidate repair was tested and
  none closes the gap: a global mirror halves one panel's deficit (−0.188 →
  −0.080) and worsens the other's (−0.193 → −0.228); the renderer's anisotropy
  moves the statistic by 0.002 across 0.2–1.0; and one panel is *over*-structured
  (render/source edge energy 1.17) while negatively oriented. With 784 and 1,524
  pixels in the footage, the honest report is **unresolved**: a gate that keeps a
  panel fitted because a search returned some kind is measuring the search, not
  the footage.

- **One convention, one library.** Every gate needs the same frame, ray basis,
  projection, range-depth and exposure; each had grown its own copy, and the copies
  drifted. Two drifts were found by consolidating them: a *mirrored* ray basis in
  one gate (its masks flipped while it sampled evidence frames — which depressed
  that gate's per-panel numbers for several turns) and an *axial* depth compared
  against a range (a 3 m point at 47° has axial depth 2.0 m). A single
  `rheo_measure` module with a self-test that pins the identities (rays→basis,
  projection→rays, depth→range) prevents the class: the convention is stated once,
  checked once, and every gate inherits it.

- **A structure statistic is admissible per panel, not frame-wide.** The same
  doubled-angle orientation agreement that certifies a panel's form (styled +0.0537
  [+0.0186, +0.0876] against its shuffle, +0.0341 against the authored form) is
  *inadmissible* frame-wide: there the authored flat seed scores higher (+0.110 vs
  +0.057–0.092, styled wins 3/20), because the background and the large smooth
  gradients dominate the statistic. So a structure clause must name its support —
  panel pixels — or it measures the scene's smooth shading, not the seed's form.

- **A photometric gate is dominated by whatever occupies the frame.** On the film
  corpus the background is 96 % of the pixels and renders 0.81–0.96 of the source's
  brightness while the panels — all the fit measures — render 1.09–1.14. The
  residual SSIM gap is therefore a **regional** exposure split (sky too bright,
  panels too dark) that no global exposure can fix, and per-panel albedo passes
  stop paying because they touch the 4 % of the frame the gate barely weighs. The
  lever is a sky radiance anchor in the seed, calibrated against the observed sky;
  and a gate's median should be read beside its mean (the seed now wins the mean
  and a majority of poses).

- **Per-panel exposure and a global exposure are degenerate.** Calibrating each
  panel's albedo/page by its measured source/render ratio improves SSIM three times
  in a row (0.2295 → 0.2297 → 0.2310 → 0.2317) and MAE to 66.25, yet the ratios
  never converge below ~1.1: a per-panel gain and a global exposure trade off, so
  the loop chases its own re-normalisation. Closing the last 0.0024 of SSIM needs a
  brightness term that is fixed in the *seed* (a per-panel radiance anchor the gate
  does not rescale), not another pass of this loop.

- **An edge IoU measures low-frequency shading as much as texture.** On the film
  corpus the styled seed scores *higher* edge with its procedural relief removed
  (0.144 vs 0.127, both at 20/20 wins) while losing only 0.2 MAE, and it scores
  lower still with observed albedo pages that raise MAE and SSIM (0.099, SSIM
  0.2295). A page × pattern composite is a no-op there because the panels' forms
  are relief-only. The lesson is an instrument one: an edge gate rewards smooth
  shading gradients across large surfaces, so a seed that carries observed albedo
  cannot win it by construction — the gate and the pages measure different things.

- **A multi-view page is smooth by construction; an edge metric rewards
  sharpness.** Quadrupling a page's texel count (128 → 512) leaves the rendered
  edge statistic unchanged (0.100 → 0.099) while SSIM improves (0.2245 → 0.2295),
  because a page averaged over twenty views is smooth and a procedural pattern is
  sharp but wrong. The edge loss of a page-carried seed is therefore not a
  resolution defect and cannot be tuned away: restoring it needs a composite (the
  page's observed low frequency times the pattern's sharp modulation), or an edge
  gate that credits smooth observed structure.

- **A sampled page is an appearance, not a lightmap.** A panel's observed page is
  the same kind of record as a synthetic material's own albedo — the observed
  appearance — so the dynamic light applies to it once, later, exactly as it does
  to a procedural material. Multiplying the atlas sample by the observed lightmap
  (a branch the unsampled panels never take) rendered sampled panels at 0.49–0.60×
  their unsampled brightness, which cost V1 +9.7 MAE; removing that one multiply
  restores the seed **and** improves it: MAE 67.17 at 20/20 wins (better than the
  no-page 68.61), SSIM 0.2245, while V2's orientation statistic stays certified
  (+0.0481 [+0.0124, +0.0812]). One seed now satisfies both certification paths;
  the residual is V1's edge, the price of observed albedo over procedural edges.

- **Where the footage's structure is albedo, a normal perturbation cannot carry
  it.** Sweeping a panel's micro-form depth from 0.167 to 0.501 moved its
  orientation agreement from −0.071 to −0.051 and left the rendered/source edge
  ratio at **0.19** — the relief does not add the missing energy at all, so that
  panel's structure is albedo texture. An observed page (labelled `observed-page`)
  is the right carrier there, and it is chosen **per panel**: on the three panels
  where the render is under-structured a page lifts the pooled orientation
  agreement to **+0.0500 [+0.0143, +0.0837]** against the shuffle and +0.0298
  [+0.0087, +0.0525] against the authored form — the first V2 statistic to exclude
  zero against both controls — while on two other panels the same page *hurts*.
  A per-panel gate with a measured resolution floor is therefore not a
  convenience: it is the only form in which these statements are true.

- **A class→kind mapping must agree with the class it measured.** The fit reads a
  panel's relief class from its own structure tensor; a mapping that turns a
  *seam* field into a corrugated one above some coherence contradicts the
  measurement it just made. Removing that switch (a seam field is a panel field,
  drawn as brick) left the kinds consistent with their classes and improved the
  two problematic panels' absolute agreement by 0.06 (−0.107 → −0.042 and
  −0.168 → −0.106) without regressing any pooled interval. The panels still do not
  cross their shuffle controls and remain *resolution*-limited at 784 and 1,524
  pixels — the kind is not the lever there.

- **Instrument first: expose the fit's own measurement.** The fit chooses each
  panel's micro-form from a render-free structure tensor over the view pixels that
  the panel covers. When a downstream instrument disagrees, the question is not
  "which is right" but "are they measuring the same thing": exposing the fit's own
  `oriented_stats` per panel per view showed that the classifier, the seed and the
  gate are each self-consistent, and that the loose joint is *which view's
  classification wins* when a panel is seen in twenty of them (one view says
  brick, twenty say corrugated). Threshold changes were measured equal-or-worse
  and reverted, which is what an instrument-first answer looks like.

- **A negative panel with no form is a shading defect, not a form defect.**
  Selecting each panel's micro-form kind by signed-gradient agreement makes the
  pooled orientation statistic admissible against its shuffle (CI
  [+0.0041, +0.0589]) and fixes the panels whose negativity was the form. Panels
  that stay anti-correlated when set *flat* (measured: −0.19 and −0.23 against the
  shuffle) are not form defects at all — their shading or placement is wrong, and
  the kind search is the wrong instrument for them. The kind must be chosen in the
  fit over every view (a six-pose sample regressed one panel).

- **A pooled panel statistic is a mixture, not a verdict.** With 155 panel-pose
  samples the pooled orientation mean straddles zero, yet per panel it separates:
  +0.047 [+0.023, +0.069] and +0.144 [+0.102, +0.183] on two planes, −0.055
  [−0.136, +0.025] on the dominant plane, and −0.324 [−0.414, −0.246] on another —
  that form points the wrong way. The pooled edge statistic is admissible only by
  a hair (CI [+0.0001, +0.0166]). Form gates are therefore reported per panel with
  an interval, and a panel whose interval excludes zero *downwards* is a defect
  with a location, not noise to average away.

- **The sky's radiance is an observation, like a panel's albedo.** A regional
  exposure split — sky too bright, panels too dark, or the reverse — cannot be fixed
  by any global exposure; it is fixed in the seed by an observed anchor. Measured on
  the film corpus, the sky rendered **35 % too bright** (anchor 0.742, taken as the
  median ratio of observed to modelled sky over the fit poses where sky = rays that
  miss every panel), and correcting it in the seed moved V1's MAE from 67.38 to
  **63.70** at 20/20 wins and the mean SSIM difference to −0.0002. A smooth sky
  scores high in SSIM either way, so the residual median gap lives elsewhere.

- **A seed is a function of its inputs, and the instrument writes the record.**
  `profiles/<name>.json` pins the inputs and the decisions; one command builds the
  seed (scene → fit → pages → per-panel exposure → validation → assertions → pack)
  and two runs are byte-identical. The build's provenance carries the digests of
  evidence, primitives and frames, the code revision and every per-panel decision;
  a gate writes its own numbers into the registry stamped with the seed's digest,
  so a record cannot drift from the artifact it measured (a pruned artifact is
  reported stale, never silently trusted).

- **One appearance function, one rule.** A surface's appearance is one of three
  records — an observed page, a synthetic form, the bare colour — and the rule is
  the same for all: *albedo is reflectance; light applies once, later*. Extracting
  `appearance_albedo()` made the refactor behaviour-preserving (identical gate
  numbers and mission outcomes) and leaves no branch where a light may be applied
  twice.

- **A gate is a record with a domain, and its state is derived.** A statistic read
  as a failure outside its own domain is a category error, and the session paid for
  that repeatedly: an edge IoU where the seed carries albedo, a pooled correlation
  with 155 samples where 1000 are needed, a 785-px panel where every candidate form
  scores ≤ 0, a capture whose inter-frame motion exceeds the structure's period.
  The registry therefore stores each gate's statistic, controls, domain and measured
  numbers, and **derives** `pass` / `fail` / `inadmissible` / `data-requirement` from
  them: 22 gates resolve to 14 pass, 2 fail, 4 inadmissible and 2 data-requirements,
  each with its reason attached.

- **Assert that a field is drawn, not just packed.** Two silent no-ops in one day
  were packed fields that never reached the renderer. The standing check stripes
  every observed page coarsely, repacks, renders and requires the frame to change
  by at least 2 % — a live appearance channel cannot be a no-op. The probe's own
  pitfalls are instructive: a page is resampled to a fixed atlas tile, so a fine
  probe stripe averages away, and a single-panel stripe is ambiguous at one pose
  (through an aperture or behind a nearer surface); striping all pages changes 44 %
  of the frame and is decisive.

- **A statistic needs power before it needs tuning.** V2's panel statistics were
  compared by median and read as separated; under a paired bootstrap on 78
  panel-pose samples, the edge statistic's shuffle interval straddles zero
  (CI [−0.0043, +0.0198], wins 43/78) and the orientation statistic straddles zero
  against both controls (authored [−0.0363, +0.0421]; shuffled [−0.0385,
  +0.0765]). With paired-difference sds of 0.052 and 0.177, resolving the observed
  effects needs ≈160 and ≈330 samples — the corpus has 78. So the honest state is
  *under-powered*, not *certified*, and the largest panel (a real plane at 0.85 m
  whose inferred form is uncorrelated at these poses) is what drags the pooled
  mean toward zero. Instruments are reported per panel with an interval, never as
  a pooled mean.

- **A control must be shown to differ from the evidence before it certifies
  anything.** The v4 "wrong-pose" evidence file turned out byte-identical to the
  true evidence (same digest), so every wrong-pose claim resting on it was
  vacuous. A null that matches is dead — and so is a null that is a copy.

- **A shared-geometry control is not a form control.** When the styled and
  authored seeds share the same geometry, the authored (flat) panels carry only
  the geometry's edges in their high-pass, and those edges align with the source
  *by construction*; every procedural micro-form that the footage does not show at
  those pixels lowers the correlation. The derived lesson is measurable: the
  styled render is *flatter* than the footage (observed/rendered high-pass RMS
  1.0–2.4 on 6/7 panels), so an amplitude calibration cannot win the term, and the
  term's authored advantage is not evidence that the form is too strong. The
  per-panel orientation histogram is the form measure that separates them
  (styled 0.86 vs authored 0.76).

- **SSIM is not a low-frequency excuse: the form join adds structure the footage
  does not have.** Decomposing the V1 statistic on the same rendered pairs (styled
  vs the same geometry with authored form) shows the authored grey winning the
  *high-pass contrast-structure* term at **0/20** poses, not only the standard
  SSIM (5/20) or MS-SSIM (7/20). The styled seed's procedural micro-forms add
  high-frequency structure at pixels where the footage has none, so the loss is a
  **form** mismatch, not a DC-level one. The frame-level edge correlation behaves
  the same way — it *falls* (0.0126 → 0.0030) when the seed covers more of the
  frame, so it is a diagnostic, not a coverage instrument. The form measure is the
  per-panel instrument, whose small panels carry a real positive margin and whose
  large panels name the composition.

- **A wall bounds the room only at the data edge.** A fitted vertical plane with
  reconstructed points behind it is a *partition*: clamping the room to it cuts
  the observed geometry out of the seed (measured: a wall at z 1.41 hid points to
  z 4.61 and the seed explained 2.4 % of the observed edge energy). Requiring a
  boundary wall to sit within the seed's own pad of the data edge lifts the
  coverage from 0.396 to 0.588 of the frame, and the V1 per-pose gate becomes
  **MAE 20/20 and edge 20/20** against the authored control (absolute MAE 71.7
  → 68.6). SSIM still favours the authored flat grey: that is the metric's
  low-frequency bias, not a geometry miss.

- **The seed is the observed walk, not a percentile fragment.** A room clipped
  to a half-distance neighbourhood around the seed camera cuts away the very
  structures the footage shows — the walkway's ground, its posts, its soffit and
  its far wall — and leaves a close wall filling every fit pose. The room spans
  the observed extent (the trimmed bounds of the reconstruction unioned with the
  whole observer path), with the wall planes refining the faces and the panels
  still bounded by support. Measured: the absolute V1 MAE fell 78.0 → 71.7 and
  all three medians (MAE, edge, SSIM) favour the styled seed over the same
  geometry with authored form — the SSIM median flips for the first time.

- **Support is assigned by the surface that explains it, cylinders included.**
  A plane may not claim a point inside a fitted cylinder's radius: a dense post
  otherwise carries a plane through its tangent and the seed draws a slab where
  the footage has a post (measured: the cylinder exclusion removed 9 support
  rectangles and a spurious panel, 72 -> 63 and 11 -> 10). The assignment is the
  same minimum-residual law the plane set already uses, extended to every fitted
  primitive; the remaining dominant plane is a genuine one, so the residual there
  is the fragment's composition against the footage's depth, not a mis-claim.

- **De-lighting is closed against the renderer, not the lamps alone.** A
  surface's rendered radiance is `albedo × (direct + fill + sun + GI/sky)`, and a
  fit that divides by the direct lamps only cannot hold the observation: measured
  1.9–3.0× too bright, varying per panel. One closed-loop iteration — render at
  the fit views, measure the observed/rendered linear radiance inside each
  panel's mask, divide the albedo by the median ratio — cuts the photometric
  error (MAE 78.60 → 74.56, edge 0.099 → 0.138) and raises the per-panel form
  agreement (+0.094 → +0.105) with the shuffled control still collapsed. The
  correction is labelled on each panel; a fit-only scale was measured mixed and
  is not the law. Iterated to a fixed point it exposes the field's own limit: the
  tone converges where the render is albedo-driven (the floor: ratio 4.3 -> 1.3),
  but a panel whose rendered radiance is dominated by ambient/GI cannot be
  darkened by any albedo (ratio stuck at 0.4 with albedo at the physical floor).
  That is not a tone error but a *composition* error — the renderer is lighting a
  surface the footage does not show there — and no reflectance law can repair it.

- **A lamp is its pool.** A light's only face on a surface is the compact
  excess it leaves on that surface's radiance. The seed projects the footage's
  rays onto the support's own floor plane, removes the floor's smooth shading
  with a fitted plane, and reads the peak excess (contrast against the map's
  residual spread), the half-max spill radius and the pool's centre; nothing is
  read beyond the observed floor, because a ray landing elsewhere is another
  surface. A pool is admitted only when it stands clear of the dappled field
  (contrast 4), and a refused pool prints its own numbers. Magnitude is not
  identified (albedo and exposure are unknown), so the seed carries the pool's
  *share* of its own illumination, not a wattage. Measured: a synthetic pool
  recovers its centre and radius (contrast 8.4) and its light changes 5.44% of
  the rendered pixels with an unlit control of exactly 0.00%; the film's bulbs
  are off in daylight and its strongest floor excess (contrast 3.6) is refused.

- **A light has a colour, and the footage names it; the magnitude stays
  unidentified.** A generated white source greys a warm capture: the same room,
  geometry and albedo rendered under white lamps measured MAE 48.15 / SSIM
  0.303, while the footage's own chroma measured 39.49 / 0.320 on the fit poses
  and 66.80 / 0.309 on the holdout (white: 69.65 / 0.289). The estimate is one
  ratio, `rheo_ingest::illuminant::chroma`: the mean RGB of the lit mid-luma band
  (display-luma quantiles 0.20–0.90) over every readable fit frame, normalized so
  the brightest channel is 1. The band is the substance of the choice: the whole
  frame is pulled grey by sky, speculars and the HUD, and the brightest pixels
  are those faces, not the light; the dark tail carries no colour. Only a ratio
  is claimed — albedo and exposure are unidentifiable from an auto-exposed video
  — so every generated source inherits the hue and none inherits a wattage. The
  seed records `light_color` with provenance `observed-chroma`, or
  `unmeasured-white` when no frame could be read.

- **A body's reflectance is inferred from the space, not invented.** A fitted
  cylinder is geometry without an observed surface: no view masks it and no
  track states its material. The seed's former constant (0.45 beige) is brighter
  than every fitted surface in the Q2 room (panel albedo 0.016–0.094) and
  measured 48.15 MAE, while the same geometry with the room's own reflectance
  measured 36.80 under the same white light. The law is the per-channel median
  panel albedo, reapplied after the exposure calibration so a body follows the
  panels' final calibration; a body is a surface of the room, not a separate
  material. Labelled `inferred-space-reflectance`; a body that already carries
  an observed appearance is never overwritten. On the Q2 seed the law and the
  measured chroma together read 35.03 / 0.340 (from 39.49 / 0.320); the dimmer
  bodies also change the exposure and sky calibration, so the win includes that
  coupling rather than being a pure pixel tint.

- **A cover is read from the upper field, not assumed.** SfM cannot fit a lit
  ceiling: it is a large, untextured overhead plane, so the cloud leaves the box
  open and the render shows no roof where the footage has one. The frames carry
  the face. A cover is present when the upper field is markedly dark (under 0.6
  of the frame), or when the sky inference found no lobe (`explained < 0.2`) and
  the upper field's luma sits in `0.5-1.05` of the frame: a lit ceiling reflects
  the room, an overcast sky is brighter than the scene, and a night sky is under
  half of it. Q2's upper field is 0.856 of the frame with a lobe-free sky, so the
  seed completes one slab at the room's top and the style fit paints it from the
  footage. Measured: MAE 35.03 -> 34.23, SSIM 0.340 -> 0.353 at the calibrated
  exposure (31.79 at the seed's own), and the box now has the six faces the
  footage shows. The completion runs after the fitted-wall fallback, so adding a
  cover can never drop the walls the fit did produce.

- **An observed body is lifted by its pose, not invented in 3D.** The footage
  gives a body's screen centre and silhouette, never its depth. Discovery folds
  each entity's track, kind, mask and **its own provenance** into the seed (a
  silhouette-classified creature is `inferred`, not upgraded to `observed`); a
  registered pose turns a track sample into a world ray, and the gauge floor
  (`y = 0`, the plane the cameras stand on) fixes the distance, so the body
  stands where the footage showed it. The lift is `inferred-floor`, the body and
  its appearance stay the discovery's claim, and a track whose frames carry no
  registered camera is left unlifted rather than guessed. The body becomes the same capsule primitive a
  prop uses, with its observed height and mean-luma reflectance, so the renderer
  has one body path. Measured on Q2: discovery found 6 creatures and 11
  projectiles over 80 frames (HUD 0 %, items 0); 1 of the 6 has registered
  frames (the fit split), and that one lifts to the floor at 5.93 m with a 0.10 m
  radius — the other five live in frames 50–79, which the reconstruction never
  registered. The lift is unit-tested on a synthetic pose: a below-centre pixel
  lands at `z = 8.2` from a camera at `(0, 1.6, 5)`, and a frame with no
  registered camera is refused. The crops are the check on the discovery's own
  claim: Q2's six "creatures" crop to texture patches (grass, a wall edge, a
  bright wedge), i.e. parallax fragments, not a clear enemy or item. The seed
  carries them labelled `inferred`; a montage's motion is not an actor, and the
  engine must not invent one. The carry is profile-gated, and on Q2 it is left
  off: enabling it measured fit 34.23 / 0.353 → 34.29 / 0.330 and holdout
  61.10 → 62.55, a cost with no body worth showing.

- **A sprite is a body by its growth form, and its contact is the support.**
  Q2 enemies are billboards: a compact, coloured, humanoid silhouette that
  grows smoothly as the player approaches (perspective), not a white-hot flash
  that grows chaotically. Discovery classifies that form as a Creature; the
  viewport top/side bands stay vetoed. The support ray is the body's **bottom
  edge** (its contact), not its silhouette centre, which floats half a
  body-height above the floor. The held weapon is the observer's own
  appearance and is masked by the same slow stability law the overlay uses;
  an unmasked viewmodel merges with an enemy behind it (measured: the full Q2

  The observer mask is **local**: a weapon bobs and fires, so no pixel is stable
  across a long capture (measured: 7 % per windowed frame, empty intersection
  over 60 frames). Each frame's local mask masks its candidates; the track test
  uses only the intersection core, and the overlay falls back to the global mask
  when the local one is a wall line. The consensus silhouette's lowest row is
  the foot (a transient flash is averaged out), but a standing fight gives the

  The motion-decomposition viewmodel mask (screen-stable AND inconsistent with
  the camera warp) is implemented and unit-tested, but a global *translation*
  warp sees a large screen-fixed object only on its leading edge: the interior
  samples itself in the previous frame. The correct detector is a per-block flow
  field, where the viewmodel's flow is zero while the world carries the camera
  flow; it is implemented (`viewmodel_flow_mask`) and recovers a static textured
  square's interior. The regularisation is a **modal flow per block over the
  capture**: a block whose successful matches are at zero while the global flow
  is >1 votes, tolerating the weapon's animation. Measured on Q2 RTX it finds
  264 blocks / 14.7 %. The near world's modal flow is also ~0, so the raw mask
  is a lattice; its **largest component spans the frame**. The weapon is the
  **bottom-anchored compact cluster** (12 blocks, 80x64 px): selecting by place
  and size (`flow_block_candidate`, ≤ half the frame) recovers it, and the
  observed overlay is certified on Q2 RTX (silhouette **MAE 4.36 with vs 80.87
  without**, 3,072 px; `out/442`). The non-RTX overlay stays on the global
  stability mask (9,037 px).

  A candidate must be body-like: the aspect gate (width/height ≤ 10) rejects a
  full-width status strip (measured: a Quake 1 HUD row is 707×37, aspect 19)
  while the Q2 overlays (80×64 and 473×105) pass. Without it the HUD replaced
  the viewmodel.

  The complementary gate for a translating body is the **trajectory witness**:
  fit a constant-velocity 3-D track to the support points, hold each sample out,
  predict it and reproject through its own camera. A straight walk reprojects
  at < 0.5 px; a camera-riding point also fits (it is a track that moves with
  the observer), so the witness certifies coherence, not world membership; the
  ride and residual-flow tests remain the overlay discriminators.

- **The eye-height horizon is an in-shot ruler.** A body standing on the floor
  has its feet on the floor at the camera's eye-height horizon. With camera
  height `h` and focal `fy`, a floor point at distance `D` projects `fy*h/D`
  pixels below the horizon, so a body's metric height is
  `H = h*(v_feet-v_head)/(v_feet-v_horizon)` and its distance is
  `fy*h/(v_feet-v_horizon)`. Only the standing prior and the pose are needed —
  no SfM floor, no external game size. Measured on the Q2 RTX Berserker:
  **2.20 m tall at 6.28 m** (pitch 1.43°, horizon 140.36, feet offset 54.6 px).
  The cue assumes the feet are on the floor; a floating item or a bbox cut by
  the image edge violates it (the Q2 pickups' best frames are cut at the bottom).
  Applied to the pickups' **non-edge** frames it gives **0.47–0.57 m at 2.6–3.3 m**
  for one track and 0.34–0.74 m for two others — the ~0.5 m items, not the
  2.79 m that the unobserved-floor support distance implied.
  Applied to the pickups' **non-edge** frames it gives **0.47–0.57 m at 2.6–3.3 m**
  for one track and 0.34–0.74 m for two others — the ~0.5 m items, not the 2.79 m
  that the unobserved-floor support distance implied.

- **A mirror floor cannot be reconstructed as a support.** Q2 RTX's floor is a
  mirror. Dense MVS (58 depth maps, 81,560 points) puts 45,072 points below the
  cameras, but they form a volume, not a plane: the strongest slab's density
  continues upward (above-ratio 0.92), and a mirror-symmetry scan over candidate
  floor heights shows no peak (match 0.29–0.38, maximum at the lowest height).
  The reflected room is not recovered as a coherent mirror, so the floor offers
  no offset and the gauge stays on the standing prior. A dense reconstruction
  does not repair an unobserved support.

- **A semantic label is an inference face, and the crop is the evidence.** The
  discovery's `creature`/`item` kind is inferred from 2-D form; a local
  vision-language model's label is a second inference, recorded as
  `vlm-inference`. Neither upgrades the observed crop. Measured with a local
  Qwen3VL-8B: the Q2 "pickups" are a **health bar** and a **flickering light
  effect**, and the Q2 RTX full-window "creatures" are a gun, walls, a green
  display, a red ball, a cross and a bird. The earlier item-size claim is
  withdrawn; entity crops must be triaged before an item or enemy is stated.
  The one-command window audit (`scripts/window_audit.py`) runs the whole
  pipeline and, with `--vlm`, prints the crop labels beside the lift verdicts.

- **A novel pose is a projection of observed radiance through measured
  depth.** The player intersects the seed's raw fitted panel boxes (not the
  renderer's layered panels), projects the hit point into the nearest
  observed view, samples that view's pixels through its roll, and keeps the
  proxy render as the inferred fill. Measured on the Q1 holdout (30 poses):
  edge IoU **0.052 -> 0.081** median (**0.108** mean), MAE 20.38 -> 21.24,
  SSIM 0.457 -> 0.405. Edge structure comes from the observation; the
  photometric loss is the proxy depth (the arch is not in the panels) and
  the screen-fixed HUD. A reference probe with the exact per-frame
  intrinsics read 18.61 / 0.100 / 0.435, so the engine's remaining gap is
  plumbing, not the law.

- **Measured depth, not the plane proxy, is the reprojection depth.** With
  a per-view COLMAP PatchMatch depth map (Q1: 60 maps, 960x540, 6.1 min),
  the nearest three fit views are unprojected and forward-splatted into the
  held-out camera; the proxy render fills the disocclusions. Measured on the
  Q1 holdout (30 poses): **17.33 / 0.282 / 0.402** median (17.41 / 0.279 /
  0.411 mean) against the proxy **20.38 / 0.052 / 0.457**. MAE **-3.05** and
  edge IoU **0.052 -> 0.282 (5.4x)** both beat the proxy; SSIM is 0.055
  lower. The plane-proxy reprojection could not do this: it walked the wrong
  surface exactly where the arch is. The depth is measured, so it must be
  carried with the observed view, not re-derived from the form.

  The seed now does carry it: `evidence/dense`, the 30 fit views' PatchMatch
  maps at 240x135, beside `evidence/appearance`. The player forward-splats
  the nearest three views' measured points into the novel camera with a
  z-buffer and keeps the proxy render as the fill. Measured in the engine
  (Q1 holdout, 30 poses): **19.22 / 0.275 / 0.382** median (18.93 / 0.283 /
  0.380 mean) against the proxy **20.38 / 0.052 / 0.457**; MAE -1.16 and
  edge IoU **5.3x** both beat it, SSIM is 0.075 lower. At the nearest-held-out
  pose the warp reaches MAE 2.5. The remaining error is the splat's sparse
  coverage and the inferred fill, not the depth.

- **The fused field is the surface; the proxy is its fill.** Every observed
  view's measured depth is fused into voxels whose cell is the measurement's
  own resolution, derived from the depth grid: one texel at the median depth
  (`median_z * 2 tan(fov/2) / depth_height`; 0.078 m on the Q1 room). A finer
  cell fuses nothing — each sample sits alone and the field is a spray; a
  coarser one loses the surface. Each voxel carries its mean depth-tangent
  normal. The support is splatted as its true tangent ellipse with per-pixel
  plane depth and its own z-buffer; a 3x3 median removes the splat outliers.
  The radiance is read once for the whole frame: every covered pixel is
  unprojected through the fused depth and sampled from the nearest observed
  view at a mip matched to the surfel footprint. Sampling per surfel grains
  the frame, because overlapping patches read different texels. Measured on
  the Q1 holdout (30 poses): **19.11 / 0.206 / 0.409** median (18.14 / 0.220
  / 0.437 mean) against the 3-view warp **19.22 / 0.275 / 0.382**. MAE
  **-0.11** and SSIM **+0.027** beat the warp; edge IoU is 0.069 lower,
  because a 7.8 cm cell carries the room's form, not its finest trim. Six
  support refinements have now been measured — a voxel quorum, a
  visibility-skipped witness, a footprint mip chain, ray triangulation, a
  multi-view flux, and a witness snap — and all are neutral or negative. The
  grazing depth blocks are under-observed, not mis-fitted: the missing
  information is observations, and no statistic over the same observations
  recovers it. Carrying the source's own high-frequency detail over the fused
  surface (a full mip chain, the band chosen by incidence) reads 18.91 / 0.191
  / 0.417: MAE and SSIM improve, edge IoU falls 0.015. The alignment
  hypothesis is then tested directly: projecting every surfel into the views
  that measured it gives 408,811/410,159 witnessed, a median residual of 0
  (circular — the best view is the one that produced it), a mean of +0.273 m,
  a p90 of 0.2165 m (12.795 texels), and **76.9 % sub-texel**. The witness
  snap, which corrects the tail, is neutral. The edge loss is therefore the
  metric's preference for sharp aliasing, not a sub-texel support offset. At the
  nearest held-out pose the reconstruction reads 2.48 / 0.905 / 0.968; at a
  registered pose it is exact (0.00 / 1.000 / 1.000). The pass is opt-in
  (`RHEO_WARP_FUSION=1`) until the other seeds are re-scored.

- **A distinction is a plane; the support segments by orientation and
  offset.** The fused surfels are clustered by normal mode on the canonical
  hemisphere, then peaked by offset along each mode at the field's derived
  cell; each peak is a boundary plane with its support and tangent extents.
  A plane's occupancy is witnessed by the observers' own measured depth: a
  ray that stops at the plane is SOLID, a ray that passes through it to a
  deeper surface is OPEN, and a ray occluded before it is UNKNOWN — never an
  opening. The generative gate is scale-free: the dihedral-cosine signature,
  the log-proportions (with the horizontal pair sorted, so a mirror is not
  novelty), the class-conditioned palette, and the composition. Measured on
  On the **live** support (410,159 surfels, cell 0.064 m, 24 planes after
  robust extents and duplicate merge) the gate reads **plane-relation 0.1047
  FAIL** (limit 0.10) and proportions 0.0000 PASS. The source carries oblique
  facets — arch walls about 40 degrees off the axes — that the generator's
  axis-aligned box grammar does not produce; the earlier 0.0185 passed
  circularly because both sides used the same fitted boxes. A split grammar
  that admits oblique and curved facets is the next refinement. The oblique
  split is now in the program: two intersecting facets admit a plane from
  their pencil at a seeded dihedral fraction, and the source morphology can be
  rebuilt from the live segmented planes. The gate reads **plane-relation
  0.0048 PASS** and proportions 0.0000; the box grammar's 0.1047 is the
  negative control. The facet complex travels in `program.facets`; the
  renderable panels remain the AABB proxy until the renderer admits rotated
  facets. The render path is a triangle store, not a plane store: the level
  complex triangulates panels, and the holon plane table is shadow-only, so a
  facet is drawn only once it is clipped into triangles. `plane_box_polygon`
  and `facet_triangles` perform that exact clip and fan, and
  `from_scene_sections_with_facets` adds them to the one triangle store with an
  inward normal; `rheo-play` parses `program.facets` and the generator
  conjugates the source facets into the generated frame. The generated picture
  now carries the oblique distinctions (`out/471`), and the live gate reads
  plane-relation 0.0048 and proportions 0.0000. Structural novelty is the
  Chamfer distance between boundary samples, minimized over the
  gravity-preserving symmetries (yaw rotations and the mirror) and normalized
  by height: seeds 7/12/21/33/44 read a median **0.2967** and an inter-seed
  IQR of **0.3627**; a copy reads **0.0000**. The cross-family control now
  uses the Q2 seed: in-family Q1 -> generated passes all four gates; Q2 ->
  Q1-generated fails proportions (0.6287) and palette (0.8065) while the
  plane-relation signature passes (0.0296). A histogram of dihedral cosines is
  family-blind between box families; the gate is the conjunction. On the
  **live support** the control is decisive: a Q2 dense seed built from
  `t6137_q2fast` (20 views, 20 measured depth maps, 7 primitives) reads
  plane-relation **0.1247 FAIL** and proportions **0.4915 FAIL** against the
  Q1 generated level, while the in-family Q1 support reads 0.0457 / 0.0000.
  The recipe is pinned in `profiles/q2fast.json`. The facet set is now a split hierarchy, not
  an overlay: a six-plane orientation-diverse shell, an aperture (two jambs and
  a lintel) at the measured pitch, and a rim — ten facets. The live gate reads
  plane-relation 0.0440 and proportions 0.0000; novelty 0.2727 / IQR 0.2544.
  A facet now carries in-plane bounds and the builder clips its polygon to
  them; the lintel is bounded to the door width and the wall reveal, so the
  aperture frames an opening instead of slicing the room. The aperture is
  composed on the generated room's own far wall at the measured pitch (lintel
  plus two jambs), each with local bounds: it is a local relation, not a
  copied source plane. The far wall is split into two flanks and a lintel, and
  a niche behind the opening is the second region, so the doorway is a
  threshold into space rather than a frame on a closed face. The live gate
  reads plane-relation 0.0457, proportions 0.0000; novelty 0.2938 / IQR
  0.2329. A plane is unbounded; an opening needs a boundary in the plane, and
  a portal needs a region beyond it. The generated far wall now opens twice,
  with a corridor behind it joining the two portals: room -> corridor -> room
  is a closed cycle whose holonomy is flat by construction, and a unit test
  asserts both openings and the corridor's back wall. A second region of a
  different size unfolds through the corridor's portal wall, and the light
  relation is carried into it; a `regions` record lets the gates read the
  first region rather than the union box. The corridor render still shows a
  horizontal shelf was traced to the in-plane clip: the four half-planes were
  mapped to alternating axes (`edge % 2`) instead of u,u,v,v (`edge / 2`), so
  the upper bounds cut the wrong coordinate. With the axes fixed and the test
  asserting every vertex inside its bounds, the corridor is clean (`out/476`)
  and the second region is visible through the portal.

- **A level is re-seeded from its own relations, not its vertices.** The
  field program carries the level's generative seed: room proportions, the
  boundary planes with their materials, the light relation, the observer. The
  unfold applies one Split/Bind pair — mirror the horizontal extents, permute
  the wall materials, split a wall at the golden relation, reflect the light
  through the room centre — with a seed. The form is bound by the same plane
  relation as the material: `form/form_depth/form_scale/form_anisotropy` per
  plane kind, so a generated wall carries the source's relief (Q1: kind 6,
  depth 0.15, scales 1.0/3.37/2.0) without borrowing its pixels. The source's observed pixels are
  dropped: a generated level must not wear another room's appearance.
  Measured on the Q1 source: 6.60 x 2.10 x 3.74 -> 3.74 x 2.10 x 6.60, seven
  panels, floor albedo distance 0.0000, palette 0.0000-0.0007, light chroma
  0.0000, playable (`out/467`). The prototype is a JSON panel seed; the
  Cl(3,0,1) program and the support segmentation are the next refinement.

- **The world is gated by images and by walking, not only by counts.** Two
  gates now look at the explicate face. The rendered-image gate renders
  free-roam poses of the generated world and compares chromaticity, contrast,
  structure-tensor coherence and edge continuity with the source, using a
  foreign game and real film as controls: five seeds read 0.596-0.726 against
  Q2's 4.85-5.18 and film's 0.95-1.27, so the generated world is closer to its
  own source than a foreign game is (source-self 0.0000). The residual was a
  single statistic: the world rendered too red (chroma_r 0.72 against 0.53).
  The cause is a double count: the plane albedo is the *observed radiance*, so
  it already carries the light's warmth, and the render multiplied it by the
  same warm light again. Albedo and light are dual faces of one radiance;
  deconvolving the light from the albedo (`albedo' = albedo / light`) makes the
  product the observed radiance, not its square. The generated chroma reads
  0.52-0.57 against the source's 0.53 and the distance falls from 0.596-0.726
  to 0.321-0.418, while the level holdout stays 19.10 / 0.206 / 0.411. The
  residual was contrast, 0.16-0.23 high. It was part sampling and part real:
  four yaws per sampled region (a walkthrough, not one view per room) removed
  the sampling share, and the rest scaled with the room (falloff). A per-scene
  additive ambient on the reflectance path (`RoomOptions.ambient`, one camera
  uniform slot; observed faces bypass it, so the holdout is untouched) is set
  to the seed's own observed radiance: the p90 luminance of the observed views
  (0.220), a measured level, not a constant. Five seeds now read contrast
  0.43-0.60 against 0.52 and chroma 0.47-0.52 against 0.53; the distance falls
  to 0.28-0.37, with Q2 (5.06-5.19) and film (0.41-0.46) still farther. The
  holdout stays 19.10 / 0.206 / 0.411. The last gap was texture: the generated
  surfaces carried flat albedo while the source's high-frequency radiance is
  isotropic grain. The observed residual's coefficient of variation (0.221) is
  carried as `options.grain`, and the shader modulates the reflectance albedo
  by a 3-D value noise at that relative amplitude. Observed faces return before
  it, so the holdout is untouched. Every statistic of every seed now sits within
  0.12 of the source: coherence 0.571-0.607 against 0.564, contrast 0.44-0.61
  against 0.517, chroma 0.47-0.52 against 0.532, and the distance falls to
  0.205-0.294, with Q2 and film still farther. Carrying the source's *actual*
  texture by cropping a view patch and projecting it planar was tried and
  rejected: the crop streaks and repeats view features, and a floor needs a
  different UV than a wall. A view patch is not a material; the lawful carry is
  a per-plane orthographic bake with per-orientation UVs, not a planar crop.
  That bake now exists: `bake_material_tiles` projects a 0.5 m patch at each
  observed plane's centre through the views that face it, into floor, wall and
  ceiling tiles, mirror-tiled and normalised to unit mean. The shader samples
  the tile by the surface's own orientation (floor/ceiling in xz, walls in zy or
  xy), so a floor never wears a wall's projection. The patch is baked from the
  single view that faces it best, not averaged across views, so the tile keeps
  the source's brick and stone detail. The atlas carries four material tiles --
  floor, ceiling and three wall materials split by albedo -- made seamless by
  cross-fading opposite edges rather than mirroring, so the tile no longer
  kaleidoscopes. Each texel is sampled from **its most frontal view**, and only
  when that view is within 60 degrees of the plane normal: the bake returns the
  view/surface cosine and rejects a grazing sample, so the patch cannot smear;
  where no frontal view exists the flat material albedo stands. The shader picks
  floor and ceiling by orientation and the wall tile by the surface albedo
  against two thresholds. Five seeds read coherence 0.570-0.623 against 0.564
  (the value noise read 0.651), every statistic within 0.12, with the distance
  0.206-0.340;
  the holdout stays 19.10 / 0.206 / 0.411 because observed faces return before
  the texture. The level's trade-off is measured,
  not assumed: multi-scale SSIM (5 scales) is 0.445 for the fused surface and
  0.455 for the three-view warp, so the three-view still wins edge IoU and
  MS-SSIM while the fused surface wins MAE and single-scale SSIM. No structural
  metric tested makes the fused surface strictly better; the edge-IoU loss is
  real at multiple scales. Two attempts to close it are measured and rejected:
  an unsharp-mask sweep raises edge IoU from 0.206 to at most 0.235 but lowers
  SSIM and MS-SSIM, still short of the three-view's 0.275; and filling the
  bake's flat fallback with a Laplace solve removes the flat albedo but bands
  into low-frequency contrast (two seeds exceed the contrast limit). The flat
  material albedo. The flat fallback is now removed: where no frontal sample
  exists, the bake copies the **nearest observed texel** across the tile, a
  texture continuation rather than a smooth solve. It adds detail without the
  low-frequency banding that made the Laplace fill exceed the contrast limit;
  five seeds read coherence 0.584-0.635 against 0.564 and distance 0.211-0.296,
  every statistic within 0.12. A colour-extended surfel dump and a fill from the
  nearest surfel's colour were also built: the fused surfel radiance is
  *smoother* than the sharp texture copy, so it raised coherence (0.607-0.674)
  and the distance (0.233-0.334) and was rejected. The fill must keep the
  observed high frequency, and a fused surfel colour does not.
  The level itself is an accepted, measured trade-off: after the edge-aware
  fusion the fused surface wins MAE (19.07 against 19.22) and SSIM (0.411
  against 0.382); the three-view warp wins edge IoU (0.275 against 0.213) and
  MS-SSIM (0.455 against 0.448). This is formalized as a reproducible report
  (`scripts/tradeoff.py`), which runs both faces and prints the winner per
  metric: the result is 2-2, no face dominates, and it is recorded as an
  accepted trade-off, not an open defect. The per-surfel photometric refinement is at its optimum (a finer 9-step search raises MS-SSIM by 0.001 but costs 0.01 MAE); the level's reconstruction is saturated at 19.07 / 0.213 / 0.411. The bilateral closed part of the gap
  (edge IoU 0.206 -> 0.213) but not all of it. A resolution and sampling sweep
  confirms the gap is fundamental, not a filter choice: a finer fusion cell adds
  at most 0.002 edge IoU at a 0.07 MAE cost; a full-resolution bilinear flux
  raises edge IoU to 0.237 but costs 0.18 MAE, 0.005 SSIM and 0.003 MS-SSIM; an
  edge-adaptive blend lands between (edge 0.228, MAE 19.18, MS-SSIM 0.444). Each
  trades one face for the other. The fused surface is smooth and the three-view
  warp is aliased; edge IoU rewards the aliasing the fusion suppresses.
  The bot-traversal gate flood-fills free space on the observer's own eye
  plane, built from the scene's panels; a cell is a square, so a wall thinner
  than the grid step still blocks. Every region is reachable and every portal
  is crossed, and sealing one chain portal splits the world into two
  components. The gate found a real defect: a lintel at 0.65 of the height
  (1.37 m) sat below the 1.6 m eye, so the doorway was shorter than its
  observer. The lintel is now `eye + 0.15 * height` capped at `0.9 * height`,
  and a unit test asserts it clears the eye over sixteen seeds.

- **The world's connectivity is a measured object.** The generator records a
  `portals` array — each portal names the two regions it joins and its kind
  (`chain`, `return`, `branch`). The chain portals form a tree over the
  regions, so each return or branch portal closes exactly one independent
  loop: the region graph's cycle rank `E - V + C` must equal the loop-portal
  count. `generate verify` gates reachability (one component), that exact
  identity, a branching factor (a region on three or more portals) and
  positive-volume disjointness of the interiors. Seeds 7/12/21/33/44 draw
  5/4/5/6/3 regions and 3/4/3/2/3 loops; every world reads cycle rank equal to
  its loop portals and a branching factor of 4/5/4/3/4, with disjoint
  interiors. Two controls fail as required: the source's connectivity (the
  same rooms left isolated) has no cycle and no branch, and the chain alone
  (loops removed) has cycle rank zero. A unit test asserts the identity over
  24 seeds.

- **An observed crop is drawn by the scene, not composited on it.** The
  billboard is a camera-facing quad, alpha-blended and unlit (the crop already
  carries the footage's radiance), drawn after the display pass and
  depth-tested against the scene's G-buffer (load, Less, no write).
  `set_billboards` builds one padded RGBA8 atlas, a 64-byte view-projection
  uniform and a vertex buffer; the quads are oriented per observer. The
  support is derived, never tuned: the screen foot ray x the actor's own
  local support plane, and `height = distance * bbox_px / fy`. Measured on the
  Q1 Ogre: support 1.89 m, height 0.48 m; at a novel pose (f_0009 + 0.04 rad)
  the crop stands on the plinth (`out/465`). The appearance is observed; the
  support is a labelled inference, not a measured body.

- **The support is one, built once.** The fused support is
  camera-independent, so the field carries it: `ObservedField` stores the
  surfels (position, normal, observation count, agreement) and the derived
  cell, built at load. Each voxel keeps its own samples and chooses the point
  that the other views' measured depths confirm; the normal is the mean
  depth-tangent frame. The per-splat depth is filtered by a **depth bilateral**
  (3x3, range 3 % of depth): it averages outliers within one surface but leaves
  a depth jump untouched, so the fusion does not round off edges. Measured on
  the Q1 holdout: **19.07 / 0.213 / 0.410** median (18.09 / 0.226 / 0.437 mean);
  against the previous median filter the edge IoU rises 0.206 -> 0.213 and the
  MAE 19.10 -> 19.07, MS-SSIM 0.445 -> 0.446, SSIM 0.411. Each surfel then searches
  a small along-normal offset for the depth of least cross-view colour variance,
  so it lands on the photometric surface: MS-SSIM 0.446 -> 0.448, SSIM 0.410 ->
  0.411, MAE and edge IoU unchanged. A colour
  guide from the nearest view's luminance, added to the same bilateral, leaves
  the holdout bit-identical (19.07 / 0.213 / 0.410): once the depth range term
  is edge-aware, the colour guide adds nothing measurable, and it was reverted.
  The
  30-pose score runs end to end in **22 s**. Agreement refines an observation;
  it does not invent one: the grazing depth blocks survive inside the support.

- **The inferred face is the observed field continued.** Where the fused
  support has no surface, the fill is not a borrowed page from another
  surface: it is a coarse Laplace solve with the observed colours fixed
  (Dirichlet) and the proxy's own tone as the interior prior, lifted back to
  full resolution. Measured on the Q1 holdout: **19.06 / 0.206 / 0.412**
  median (18.12 / 0.220 / 0.439 mean) against **19.11 / 0.206 / 0.409**;
  every metric improves or holds. Rejecting observations instead (a voxel
  quorum, a source-visibility witness) loses on every metric — 19.43 /
  0.195 / 0.405 and 20.30 / 0.141 / 0.424 — because the proxy fill is worse
  than a wrong measured texel. Removing a part is not unifying the field.

- **Edge IoU rewards aliasing; it is not a fidelity target.** Measured on the
  Q1 holdout: the sharp 3-view warp reads edge IoU **0.275**, the fused
  surface **0.206**, a footprint-matched mip chain **0.171**, and
  full-resolution sampling **0.049**. Every smoothing step lowers the metric
  while MAE and SSIM improve (footprint mip 18.84 / 0.171 / 0.416 against
  19.11 / 0.206 / 0.409). The metric measures texture sharpness, not
  geometric fidelity; a generator must not sharpen to chase it.

- **At a registered pose the observed frame is the truth.** The seed carries
  the fit poses' source frames (`evidence/appearance`: pose + PNG). The
  player matches a registered pose and reproduces that frame exactly; a
  held-out pose is never allowed to borrow one. Measured on the Quake 1
  longplay (30 fit / 30 holdout): fit **0.00 / 1.000 / 1.000**, holdout
  **20.38 / 0.052 / 0.457** (MAE / edge IoU / SSIM). The blended median
  (1.24 / 0.953 / 0.984) is meaningless: the observed and inferred faces
  must be reported separately. The idempotence face is the anchor — the
  observed frame is exact by construction, and the holdout residual is the
  only number that measures the reconstruction.

- **A page is sampled through the observer's own frame map.** The observed page
  is the footage's appearance only if the ray that samples it is the ray the
  observer saw. The camera quaternion is evidence -> camera, so the world ->
  camera map is `quat @ frame.rotation.T`. With the transposed map
  (`quat.T`, no frame factor) panel centres fell in-frame for **0/30** fit
  cameras instead of **25-28/30**, and **82-100 %** of page texels were never
  written: the level was a flat plane box. After the fix the seen fraction is
  **0.32-1.00** and the sampled pages carry the source's brick and trim.
  Measured on the Quake 1 longplay (60 poses): edge IoU **0.050 -> 0.060**,
  and the render now shows the footage's own surfaces, not stand-in colours.
  A dead page is exactly constant (std 0); a dark observed wall is low-contrast
  but alive (0.0033-0.0039), so the page assert's floor is **0.0015**, not a
  contrast threshold on the scene.

- **A sky the capture never saw is not a sky.** The scene builder infers a
  dome from the rays that miss the panels. When that dome explains none of them
  (`explained` ~ 0) the space is enclosed and the dome is a failed inference:
  drawing it turns every opening into daylight. The seed drops it and the
  renderer's room background closes the unobserved exterior. Measured on the
  Quake 1 longplay (30-40 s): fit median MAE **31.98**, holdout **28.45** with
  the dome, against **18.98** over all 60 poses without it; SSIM **0.445 /
  0.439 -> 0.484**. The canonical Q2 RTX seed is
  unchanged because its rays never miss a panel, so the law is a per-capture
  fact, not a global switch.

- **A gait model cannot repair a depth that is not observed.** A periodic term
  (period searched 0.35-1.6 s) on the walking Ogre's centroid leaves the
  leave-one-out at **10.1 px** against the line's 9.2 px. The residual is the
  depth conditioning: the observer span over the track is 0.29 units and the
  parallax 12 px, so one pixel of ray noise is ~8 % depth. The body gate needs a
  larger perpendicular baseline, not a gait fit. A VLM sweep of the source frames
  locates the enemies (a Grunt at 39 s, Ogres at 8/21/30/36 s), so the missing
  piece is a reconstruction at the right instant with the observer translating.

- **The local support is a plane fitted near the foot rays.** The lift
  histograms the physical-up coordinate of the SfM points within 0.25 units of
  the foot rays and takes the strongest slab (>=24 inliers); its median is the
  plane offset. The support hit is the ray-plane intersection. Measured on the
  Quake 1 Ogre's plinth: **825 inliers, height -2.087**, support distance 2.64,
  parallax 11.97 px; the trajectory leave-one-out drops from **57.9 px** (room
  floor support) to **9.31 px**. The residual is the walking sprite's feet, so
  the track is a **near-body** (support + parallax + trajectory <=12 px), not a
  body; only `body` is placed and animated. The semantic crop remains the second
  face: a Q2 near-body whose crop the VLM calls a UI display is not a body.

- **A body's support is the nearest observed local surface, not the room's
  bottom floor.** A Quake 1 Ogre stands on a raised stone plinth. The foot rays
  miss the plinth (it is not a fitted room plane) and hit a room face, so the
  support lift reads surface, the support point moves 4× the camera and the
  body is refused — even though the crop is an unambiguous Ogre. The plinth is
  a *local* support: it must be fitted from the points near the foot ray (the
  same support law as a shelf or a table), not from the room's floor plane. The
  0-16 s window of the same footage is static and the flythrough's large
  candidates are level geometry, so this is the support law's gap, not a
  detection gap.

- **The floor is a slab away from the camera band with air above it.** A
  horizontal-constrained fit (normal = the observer's image-up, only the offset
  free) must reject the wall/ceiling band that hugs the cameras and require the
  support above the slab to be thinner than the slab. Q2 has no such slab: the
  floor is unobserved and the percentile gauge stands, labelled
  `unobserved-floor`. A weak outdoor ground candidate (82 points, 1.1 %) is
  below the support gate; a floor that sparse is not a measurement.

- **A lifted body's depth is only as good as the observer's parallax.** A
  floor/support lift is an assumption about which surface the body stands on;
  the assumption is *tested* only when the observer translates across the ray.
  The witness is the baseline perpendicular to the mean ray over the support
  distance, expressed in analysis pixels (`support_parallax_px`). A gauge
  rescales both lengths, so the ratio is scale-free; the pixel is the footage's
  own unit. Q2's two pickups measure **4.70 / 4.34 px** against a 6 px gate and
  are fragments: the 0.41 m baseline at 10.5 / 11.6 m cannot resolve a body.
  The earlier `0.25 m` world span was tuned to the wrong gauge and accepted
  them, and the earlier `0.00 px` reprojection was circular — a sample projected
  through the ray it was built from returns its own pixel by construction.
  Leave-one-out reprojection is the honest check: Q2's lifted samples read
  **13.0 / 25.2 px** median through the other cameras. Rotation-only motion, or
  translation along the ray, has zero perpendicular baseline and therefore no
  depth, whatever the absolute span. A support-lifted body must also stand on the **floor**: a ray that lands on a
  wall or ceiling face has found a surface feature (a doorway, a poster, a shelf
  edge), not a grounded silhouette. Measured: an Overwatch doorway passed the
  ride and parallax tests (0.37 ride, 8.1 px) but its crop is a portico and its
  support track leaves 20–23 px leave-one-out; the floor rule refuses it.

- **A reconstruction can be written back from its evidence.** The evidence is
  the claim: cameras with poses, points with tracks and colours. Recovery writes
  that claim as a COLMAP model — every keypoint of each registered image (COLMAP
  checks the model's 2D count against the database), each tracked observation
  mapped to its keypoint index, duplicate claims resolved with the first kept,
  and the legacy binary written directly (`model_converter` crashes on this
  build). Measured round trip on Q2: 50 cameras recovered with identical centres
  and quaternions (max difference 0.0), 3448 points, 11812 tracked observations,
  mean reprojection 0.487 px; `model_analyzer` certifies 50 images / 3448 points.
  With the model valid, exhaustive matching (3160 pairs) and three
  register/triangulate passes recovered **72 of 80** poses; a fresh mapper over
  all matches then recovered **79 of 80** (only frame 52, which has no matches),
  with 6196 points at 0.768 px. The mapper is a new reconstruction with its own
  gauge: as a pose set it is the full-coverage claim, as a level seed it scores
  worse on the original poses (fit 37.20, holdout 76.39), so it is not the same
  room and is not adopted. The metric gauge is the observer height above the observed
  floor, and the seed prints its inputs (floor, camera median, p05, scale): a
  gauge that collapses must be named by its numbers, not inferred from a room
  that is suddenly 200 m wide.

- **A triangulated point beyond the observer path is not a wall.** Registering
  frames triangulates new points, and a low-parallax triangulation can place
  support arbitrarily far. On Q2, 2 % of the 5628 points sat 150–340 units out
  and inflated the seed's box to 218 × 122 × 224 m. The room is measured from
  support within four camera-path diagonals of the camera centroid, so a point
  that far is not this space's surface. That bound is necessary but not
  sufficient: the remaining far points still made the 72-frame room 24 × 42 ×
  11.5 m, so that model is rejected for the seed and the 60-frame registered
  model (the original 3448 points) is the one that scores. The native far-point
  prune scales by the larger of the observer-path diagonal and the nearer
  quartile of finite point radii from the camera centroid: a rotation-only or
  2-D raycaster capture with a tiny baseline keeps its measured depth scene
  (metres away) while 1e12 triangulation artefacts are still dropped.

- **A record that carries the light it saw is the radiance; the face names it.**
  A page is one appearance record and its alpha is its face: `A = 1` means the
  page already carries the light (the observed radiance), `A = 0` means it is a
  high-passed reflectance detail whose light must be applied later. The shader
  applies the seed's light exactly to the reflectance face and returns the
  radiance face directly — one law, no material or panel-type branch. The seed's
  per-panel exposure calibration scales only reflectance pages; a radiance page
  is the observation and is left raw. The bake that makes a radiance page is the
  full observed radiance (`high_pass_radius = 0`); the high-pass page is the
  reflectance detail. Measured on Q2: the floor's radiance face reads fit
  **34.23 / 0.353 -> 32.96 / 0.365**, and the floor's per-pose source/render
  ratio spread falls **4.7 -> 3.27**. The high-pass page used as a radiance face
  scores slightly better (32.65 / 0.361) but is a category error — a detail
  without its light labelled as the light — and is refused. The residual floor
  spread is the footage's own per-pose exposure: its floor mean runs 34.5-76.8
  (a 2.23x swing) across the fit poses, so a static lightmap cannot reach the
  1.3 gate without a per-pose exposure (a camera face, not a scene light).

- **A page's face is the surface's measured view-dependence.** `page_quality.py`
  samples a panel's page and the source at the *same reconstructed points*, over
  the eight u/v orientations, and compares poses with each other at the same
  floor cells. Q2's floor is view-dependent: adjacent poses correlate only
  **0.29** (0 vs 3: 0.14) at the same floor cells, the multi-view page correlates
  **+0.12** at best with any pose (no orientation explains it — the UV is not
  transposed), and the rendered floor correlates **0.00** with the source. The
  floor is an RTX-reflective surface: its radiance depends on the view, so a
  single static page cannot reproduce it. The face law's content is therefore a
  *measurement*, not a preference: a surface whose views agree can carry the
  radiance face (unlit); a surface whose views disagree needs the reflectance
  face plus the dynamic light/specular (the field's delta). The 1.3 floor gate is
  not reachable by a static page; the measured floor view-dependence is the
  limit. The walls (diffuse) are the pages the radiance face can carry.

- **A body's support is the surface the footage showed; a silhouette's motion
  is not the body's.** An elevated item has no floor contact, so the lift takes
  the first observed surface along the ray (a wall, a shelf's plane, the room's
  face). The observer-translation witness still applies: the support hits must
  move with the *world*, not with the camera. But an animating body (a rotating
  pickup) has a silhouette centre that moves without the body; the discovery's
  periodic class is the footage's own statement of that animation, so it exempts
  the camera-ride test while keeping the translation witness. A registered pose
  whose consecutive step exceeds 50x the path's median step is a registration
  error, not an observation: both endpoints are dropped (Q2's 60-70 s window
  loses five cameras and its room becomes 11.3 x 6.7 x 8.4 m instead of 2.8 m).
  Measured: the two Q2 periodic pickups lift with 9/8 surface samples, camera
  spans 0.49/0.77 m and scene-like crops - the first confirmed game bodies from
  a translating capture. Their sizes are the support distance, not the pickup;
  the absolute size waits for a support (or prior) that knows the item's scale.

- **The observer's exposure is a face; the scene's light is not.** A capture's
  auto-exposure is part of the observation: one scalar per pose, fitted from the
  whole frame, not from the floor. The player accepts a per-pose `exposure` and
  the evaluator fits it (`seed_score --per-pose-exposure`), so the metric reads
  the scene after the capture's own swing is removed. Measured on Q2: fit
  **33.23 / 0.376 -> 31.26 / 0.367** at the per-pose face, and the floor's
  source/render spread **3.27 -> 2.38** (p95/p5 1.96 -> 1.58). The remaining
  2.38 is the scene's within-frame floor error (the page's spatial/UV match and
  per-cell view variance), not the capture exposure; the 1.3 gate is still open.

- **A world body is a 3-D track, not a silhouette.** The lift already asks
  whether a track's rays meet the floor; that test is now the discovery's
  verdict, persisted per entity (`world_test`: cameras, floor hits, upward,
  outside, `body`/`fragment`). A fragment is a screen-space event that cannot
  stand in the room, whatever its silhouette looks like. With 79/80 registered
  frames and all six tracks posed, the verdict is **1 body, 5 fragments** — the
  enemy/item/weapon the footage was hoped to contain is not there as a grounded
  body.

- **Triangulation strictness is the support filter, not a parallax cut.** A
  post-hoc "< 1 degree" observation-ray filter is inert on Q2: it removes **0 of
  5628** points, because the far points are not low-parallax (p1 1.70 degrees,
  median 2.8 degrees) — they are mis-matched at a shallow but nonzero angle with
  1.0-1.8 px error. The discriminator is the triangulation itself. Strict
  triangulation (1 px reprojection, 4 degree minimum angle) yields 3444 points
  at a **0.289 px** mean error; the extra 12 poses that a loose triangulation
  (4 px, 1.5 degrees, 0.73 px) had registered do not survive it. A registered
  pose that rests on rejected support is not a pose: the 60-frame model is the
  claim, and the 72-frame seed built on the loose points inflated the room to
  218 x 122 x 224 m.

- **The world's up is measurable, and the footage-based choice is not yet a
  win.** COLMAP's camera frame is y-down: projecting the evidence points through
  the written model reproduces their pixels at **0.29 px** with y-down and 182 px
  with y-up, so the camera's physical up is `R^T(0,-1,0)`. The seed's
  `observer_gravity` uses the opposite axis. A footage rule was implemented and
  measured: take the world up opposite the image-down when the frame's low-high
  luma contrast exceeds 0.10 (the floor is the bright low field, the ceiling the
  dark high field), else keep the camera axis. Q2 is decisive (43.0 upper /
  59.4 lower, contrast 0.28) and flipped: fit **34.23 / 0.353 -> 33.47 / 0.365**,
  vertical band error reduced, but canonical holdout **61.10 -> 63.84** and the
  strict seed's holdout **53.59 -> 59.16**. OW is ambiguous (88.5 / 90.3, 0.02)
  and keeps its axis, avoiding the forced flip's collapse (55.22 -> 78.14). The
  flip moves the gauge (Q2 scale 1.058 -> 0.866), so the sign is not separable
  from the scale. Three decoupling attempts were measured and refused: the
  support scale (Q2 1.91 / holdout 46.7 % under the current axis, 3.92 / 27.1 %
  under the physical axis; gate 5 %), the fitted plane's perpendicular distance
  (Q2 0.654; the OW planes span 0.17-4.49), and the per-camera plane height (Q2
  0.486 -> a 1.76 m room, implausible; OW 0.838). The confounder is the floor
  plane itself: the Q2 fit's normal is 0.863 in y, i.e. tilted ~30 degrees, so
  "the height above the floor" depends on where it is measured. A
  normal-constrained fit was then run: the fitted plane's inliers (support 1032)
  sit **above** the observers along the physical up (median up-coordinate 0.15
  against the cameras' 0.075), so the one horizontal plane Q2 reconstructed is
  the **ceiling**, not the floor. A support-density floor peak instead locks onto
  the walls near the camera height (a 49 x 20 x 82 m room), and the support-scale
  law's holdout error is 27-47 %. Q2's floor is **not observed**: the metric
  scale is the 1.6 m prior applied to a sparse support, uncertain by ~30 %, and
  the 2 % stability gate cannot be met. The physical up is confirmed (projection
  and the ceiling's position); the baseline's y = 0 plane is the physical
  ceiling. The current axis stands, and the sign/scale is blocked on a floor
  observation — photometric (the footage's bright low field) or denser support.
  The photometric instrument exists (`scripts/floor_photo.py`): it projects the
  room box's wall-base perimeter through every fit camera and scores the
  bright-below / dark-above luma step over a floor-height search. It is
  **invariant to the up convention** (physical and flipped up both read scale
  0.640) but its score is multi-peaked (0.640 at y -2.47, 0.924 at y -1.70)
  against the baseline 1.058, so the wall-base step alone does not identify the
  floor within the 5 % gate. The bright-floor mask's own upper boundary was then
  scored (2-means bright split, the bottom-connected run, and the boundary rays
  intersected with the candidate floor plane): the best is a floor 0.24 units
  below the cameras, i.e. the mask's boundary is the **lit walls**, not the
  floor base; the score falls monotonically toward the camera and has no floor
  peak. Q2's floor is **not photometrically separable by luma** in this footage
  (a bright floor, bright-lit walls, and a lit floor pool). The metric scale is
  therefore the 1.6 m prior with a measured band: photometric candidates
  0.64-0.92, baseline 1.058 — call it 0.6-1.1 m/unit. A 5 % decision is not
  available from these cues; the relative per-panel calibration (the lightmap)
  does not depend on the absolute scale and is the productive next step.

- **The light scale is the fitted panels' median — a room-centre variant was
  refused.** The style fit holds unit illuminance so a fitted albedo is a
  reflectance. A panel grid makes the panel-population median move (3x3 tiles
  shifted the lights 16.0 → 19.3), which suggested normalising on the room's
  centre instead. Measured: fit 34.23 → 34.81 and holdout 61.10 → 64.32, so the
  invariance is not worth the photometric cost and the panel median stays the
  measured law. The tile grid is refuted independently: with either scale, 3x3
  tiles measured 44.27 / 0.299, so a per-tile reflectance is the wrong
  separation — a wall's baked light changes with the view, and only a lightmap
  (Task 4.1) can carry that.

- **A pose is free space.** A fitted surface closer than the observer's body
  radius to a camera that observed a point cannot occlude that point: the pose
  stands in free space by construction, so a patch through it is a fit or
  registration margin, not a wall. Held-out coherence therefore tests two
  faces, and only one is admissible: the *visibility* face (the first surface
  along the held-out ray is at the point's depth) certifies against a broken
  pose (0.791 vs an identity-pose control of exactly 0.000), while the *surface*
  face (a published patch passes through the point) is pose-blind — it reads
  0.989 under the same broken control, so it is a dead metric and is not used
  to certify. Measured cause of the old misses: 1,748 of 4,107 rays crossed a
  fitted wall within 0.1 m of the eye. The analysis shell is a set of support
  rectangles, not one box per fitted plane: a plane's support is clustered on
  its own grid and decomposed into maximal occupied rectangles, so an opening
  stays a gap and a ray through it finds no surface (measured: 0.791 -> 0.917
  when the shell stopped spanning the openings, with the identity-pose control
  still 0.000 and the mission unchanged). The rendered panels are the coarser
  per-plane surfaces; the shell is the finer analysis bound, and the seed
  records both.

- **A body is its observation unfolded, placed by the same observer.** An
  observed actor enters the seed as a track and a silhouette mask; the body is
  inferred from the mask (no authored family is named), and its placement is the
  track's pixel mapped through the seed camera's own frustum onto the gaze face
  the observer looks at. Identity is the silhouette IoU against the carried
  mask (16 real discovered bodies: median 0.798, range 0.476–1.000), measured on
  the observation, not on seed screen space: a screen-space placement score
  would need the source camera's intrinsics, which an S2D seed does not carry.

- **The room box is the observer's domain, not a shell.** A face of the
  reconstructed box is a *surface* only where the observation put one; a face
  with no slab on it is an opening to the sky, and the renderer's aperture
  relation (`Portal`, `room_aperture`) is how light crosses it. Emitting only
  panels is not enough: the renderer draws the box, so a seed that omitted
  panels still rendered a sealed room and a moved sun changed 0.00% of its
  pixels. Measured on the film-run seed: three unsupported vertical faces
  become apertures, the render opens to the sky, and moving the inferred sun
  changes 1.75% of pixels at the median pose (max 5.43%) while a closed seed
  stays at exactly 0.00%. Composition and light are two faces of the same
  boundary: an unopened boundary cannot be relit.

- **A plane's quotient is a homography, and it must predict held-out tiles.**
  S2D ingest no longer divides the field by one shared shift. Each tile carries
  four quadrant correspondences; the plane's `current → previous` map is a
  homography fitted from them by weighted DLT, admitted only where the data
  constrains it (the perspective terms take a ridge relative to the translation
  block, so a fronto-parallel plane stays a translation instead of drifting in
  the unobservable null space). Tiles are scored on a checkerboard holdout: each
  tile by the plane fitted on the *other* fold, geometrically (does the plane
  predict this tile's measured motion) and photometrically (does its warp
  explain the pixels). A model scored on the points it was fitted to certifies
  itself; on shuffled frames the held-out fold is unrelated and the plane
  fails. The observer's own transform is measured once at frame scale by an
  exhaustive sampled search — a coarse stride can win the wrong cost basin on
  textured planes — and every tile refines around it. The texture scale is the
  field's **median** energy, not its brightest tile: a HUD's text otherwise sets
  the scale and the world reads as untextured. Measured: the world panel doubles
  (2 → 4 tiles), held-out residual 1.3–1.7 px against 2.1–2.4 for the shuffled
  control, whose stability collapses from 0.22–0.36 to 0.01–0.06.

- **One C-space for the field and the collision.** A geodesic field is only a
  route if its free space is the body's free space. The occupancy potential and
  `resolve_panels` must test the *same* swept box, with the same head quantum:
  a field that samples a disc, or ignores the vertical finish quantum, routes
  through jambs and under soffits the body cannot pass. Measured consequence on
  the dense Quake seed: three mismatches (a height-for-z index in the sight
  test, a five-point cross in `clear_at`, and a head test without the 0.12 m
  surface quantum) left only 154 of 957 nodes reachable and stalled the bot at
  the aperture; unifying them recovers 1029/1050 nodes and the mission
  completes (13.72 m, 3 interactions). The follower is the potential's first
  descent step, not a far lookahead: a lookahead can orbit a convex corner and
  its blocked fallback aims through the wall.

- **Light is a relation; direction is identified, magnitude is not.** The
  seed's sun is inferred from the capture's own sky, not placed by the author.
  Sky pixels are the rays the reconstruction left empty above the gravity
  horizon (an empty ray brighter than the frame's median empty ray is the open
  hemisphere, so the split self-tunes to exposure and weather); the radiance is
  modelled `L(d) = A + B·max(0, d·l)^k`, with `l, k` chosen by fit-camera
  variance and certified on holdout cameras against the dome control
  (`B = 0`, axis `up`). On film-run (40 frames, 20/20 fit/holdout) the lobe
  explains **0.31** of the holdout sky variance (16.6 -> 13.8 luma) at
  az 54.5°/el 43.5° in the gravity frame, directional share 0.19; shuffling the
  camera quaternions among the frames keeps every pixel and drops the gain to
  **0.03**, and a uniform synthetic sky makes the estimator refuse rather than
  invent a sun. Direction is scale-free and survives auto-exposure; absolute
  intensity does not, so the seed carries a presentation intensity plus the
  measured directional share, labelled `inferred-sky`. The relight lens moves
  that sun; on the roofed film fragment direct sun reaches no visible surface
  (0.00% pixels move), which is a **composition** limit of the recovered
  fragment, not a light-law limit.

  player shell loads a validated procedural bundle, derives a schematic room
  from its relations when no scene section exists, and records
  `RoomRenderer` frames directly to PNG/MP4; Bevy is not in the render path.
  A winit window gives WASD/arrow movement, yaw, play/pause and recording over
  the same renderer; derived panels are inset 0.05 m and observed pages are
  cached so camera motion does not flicker the walls. A glyph overlay is drawn
  as a blended quad over the renderer view; an in-window picker switches
  validated bundles, and movement uses a swept AABB test so the camera stops at
  the first wall. A session actor capsule spawns on the floor, moves under one
  fixed clock with a third-person follow camera, and records to AV1/AAC. Five
  objects carry `Toggle`/`Cycle`/`Pickup`/`Door` relations selected by
  proximity + `E`, and a goal-seeking bot turns, walks and activates all five
  under one clock. A pickup adds inventory, a door blocks passage until opened,
  and combat adds enemy/actor health. A straight projectile fires on the same
  clock (2 s life, 0.35 m hit radius, room-bound despawn); the bot holds range
  and three hits defeat the enemy (`out/309_rheoplay_projectile.mp4`). A weapon
  capsule extends from the hand and a muzzle flash appears for 0.18 s, driven
  by the combat phase rather than a per-object timer; the melee swing is
  `out/310_rheoplay_attack_anim.mp4`. A `Control` record carries continuous
  forward, strafe and turn; `step_control` applies it, a radial deadzone maps
  gamepad axes, and session mouse motion contributes yaw. Headless `--analog`
  records a smooth 240-frame path (`out/311_rheoplay_analog.mp4`). A
  distance-driven gait (1.4 m stride) supplies speed-scaled bob/sway and a
  1.6 m first-person observer (`out/312_rheoplay_gait.mp4`). A generic
  key→locked-door→enemy→exit mission completes under the bot in 420 frames,
  8.65 m, HP 3/3, enemy 0/3 (`out/313_rheoplay_mission.mp4`); no Doom branch,
  texture or sprite. A
  tabular Q-learning policy over the same relations plus the enemy completes a
  greedy episode in 241 steps (HP 2/3, 5/5, enemy 0) after 2,000 simulated
  episodes; exploration-inclusive training win is 0.79 and a uniform-random
  control wins 0.12 at the same 280-step budget, so learning buys completion
  under a tight budget, not the only viable path. The S5 local-linear diagnostic remains p90 8.30%; the
  extrapolation-aware point model reaches **7.98%**, and the conformal
  hierarchical interval passes 68/95 on both captures. The flat-tail control
  and an independent capture remain caveats. A scripted run switched from `derived.rheob` to
  `control.rheob` and stopped at z 7.75 against a wall at 8.05. Cylindrical structure survives a surface-preserving null on sparse
  evidence; with angular-coverage and height-extent terms, MDL selects one
  dominant cylinder (axis stable in 3/5 seeds, radius 0.242–0.272 m), and the
  surface null passes at 3.46×. A 0.076 m inner-arc outlier remains.
- **Dynamics.** Static relations are structure; movers are a symplectic/phase-
  space evolution layer. Animating level assets and agents are separated by
  intervention/controllability, not by a name. Motion form is classified from
  track samples (static, translation, periodic); `agent` requires an
  intervention record. The real-video tracker remains unadmitted: after
  occlusion-aware 2×2 piecewise affine compensation and coarse-cell
  components, a 64×64 checkerboard moving 20 px/frame is now isolated after a
  residual-order fix: 593 px of tracked path against 149 px on the unmodified
  clip and 157 px on the pan control. A velocity-continuity gate keeps the
  patch track long (26 samples, 428 px) but its net direction is still
  diagonal; the real clip's longest track is horizontal. Centroidsampled NCC
  at 0.3/0.45 and bbox edge NCC at 0.3/0.15 both rejected the mover's own
  links. A per-pixel Lucas-Kanade field with a robust quadratic camera model and
  direction-coherent components fails; residual-flow **mode peaks** succeed on
  the controlled patch: an 11-sample horizontal track at [142, -4], path 142 px,
  against real 44 px and pan 28 px. Motion form is admitted for the controlled
  patch (3.2× displacement, horizontal, translation). A Q2 RTX gameplay
  tracker run admits a real mover: best track motion [-34, 2] px, mean
  residual 6.76 px, **5.0×** > 3×, confidence 0.845, class
  `translation`/`animating_asset`. Film-run still has no mover. Agency remains
  `Unknown`; the class is an animating asset, not an agent.

  **Track space: the observation is field-space; the placement is a
  projection.** A discovered body's track is recorded in the field's own
  coordinates — the discovery's frame space, where the body was actually
  measured. World placement is an *inferred* projection that exists only when a
  reconstruction supplies the field→world transform; the seed carries the
  observed field-space track, the observed silhouette mask, and the motion
  class, never a world position the footage did not measure. The mock's
  ground-truth world pose (`wolf3d_synth --guard-patrol`) is the test oracle
  that certifies the projection, not an observed claim. This is the same law as
  S2D: a mover is a mode on the one support, so its track is a field relation
  first; a coordinate frame is a later explicate face. Containment and connectivity are free-space components: a
  component touching the measurement boundary is open and stays `Unknown`,
  never a room.
- **Doom second family.** A 10 s room→door→enemy slice (44–54 s, HUD
  cropped) registers **60/60** with 3,737 points and 0.570 px median; dense
  60/60 and a 384³ TSDF follow. The dense relation null finds **one bounded
  aperture of 2.00 m vs 0** — the first real S2 aperture pass — while
  containment/connectivity remain open and data-limited. Occlusion-aware
  active views give 0.013 at five views, so this segment has no S3 headroom.
  The Doom tracker admits a mover at [20, −18] px, 7.52 px residual,
  **3.58×**, confidence 0.909, class `animating_asset`; agency remains
  observational. Dense evidence is load-bearing: the bounded aperture is 0 on
  sparse and 2.00 m on dense. A generic key→locked-door→enemy→exit mission
  completes in 420 frames, 8.65 m, HP 3/3, enemy 0/3
  (`out/313_rheoplay_mission.mp4`). Packing the dense Doom relations into an
  inspired two-room/corridor scene (near room, partition/door, corridor, far
  room with red door, crates, pillars) and adding panel collision makes the
  same mission complete at 720 frames / 20.32 m
  (`out/315_rheoplay_doom_corridor.mp4`). A held-out SfM camera replay gives
  A wall-frame completion rotates the dominant 45° plane family into an
  axis-aligned frame: observed wall at Z=23.6, inferred opposite/side walls and
  ceiling around the camera envelope, partition/corridor, panel collision. The
  mission completes in 520 frames / 22.32 m
  (`out/316_rheoplay_doom_wall.mp4`). A hostile agent closes at 1.2 m/s with
  panel collision and contact damage; the chase pass completes at 560 frames /
  22.25 m, HP 2/3 (`out/317_rheoplay_doom_chase.mp4`); hostile ranged bolts
  give 600 frames, HP 1/3 (`out/318_rheoplay_doom_fire.mp4`). A surface/
  monster/weapon pass adds wall ribs, hazard strips, slime and screen panels,
  a procedural monster body (horns, emissive eyes, limbs) and a multi-part
  viewmodel; the mission completes in 480 frames, HP1/3
  (`out/320_rheoplay_doom_surface.mp4`). A 136-colour observed Doom palette
  with 4×4 Bayer dither produces `out/321_rheoplay_doom_style.mp4`; no bitmap
  is sampled. The HUD is composited after quantisation (hard 1-bit coverage,
  1 px black shadow), so dither never touches text. Sector floors are thin
  horizontal panels: the actor samples the highest panel under its footprint
  and steps up to `STEP_HEIGHT` 0.35 m; panels within that rise are walkable,
  not walls. Five 0.12 m stairs and a 0.62 m platform lift the actor from
  Y −0.15 to 0.42 in a 520-frame mission (`out/322_rheoplay_doom_sectors.mp4`);
  panel capacity is 128. Panels also carry analytic `MaterialForm` 5
  (corrugated sheet metal) and 6 (troweled concrete), sampled from world
  position: ten walls and five floors, no bitmap. A red sector light at the
  hazard door gives measured luma 53.79–128.27 (mean 85.05) against source
  57.35–111.52 (mean 93.55). A lethal hit runs a 0.9 s collapse on the same
  clock: the body relation rotates about the feet, falls away from the
  attacker, dims the eyes and remains as a corpse
  (`out/323_rheoplay_doom_death.mp4`). A weapon is one `WeaponSpec` record:
  PULSE is a 15-frame single bolt; SCATTER is a 36-frame three-pellet spread
  with its own barrel, muzzle and accent. Selection is data (`1`/`2`,
  `--weapon`), not a per-weapon render branch
  (`out/324_rheoplay_doom_scatter.mp4`). The creature body carries jaw, brow,
  shoulder spikes and claws; a hit raises a pain flash on skin and eyes, then
  decays on the combat clock (`out/325_rheoplay_doom_monster.mp4`). A bolt is a
  moving emitter: one `RoomLight` at its position (0.6 intensity, 2 m radius,
  yellow player / red hostile), so shots pool light on surfaces without a
  second lighting path (`out/326_rheoplay_doom_bolts.mp4`). The corrugated form
  adds world-space panel joints at 1.25 m and 2.4 m with a bevel highlight,
  so walls read as bolted techbase sheets
  (`out/327_rheoplay_doom_joints.mp4`). An optional seed `style` section
  supplies the runtime weapon table and creature colours/scale. The same
  corridor adapts to a green 0.8-scale creature and LANCE/HAMMER weapons
  (`out/328_rheoplay_doom_altstyle.mp4`); no engine branch names a game.
  The default body is leaner: 0.20 torso, 0.14 head, 0.018 eyes, split
  thigh/shin and upper-arm/forearm joints (`out/330_rheoplay_doom_lean.mp4`).
  Actor geometry is a `BodyPlan`: 29 data segments in Mass, Articulation,
  Armor, Surface and Marker layers, projected to capsules by one function with
  angular LOD (0.0016 rad). The armor layer adds a chest plate, two pauldrons
  and a belt; its timed p95 is 57.54 ms vs 55.07 ms without (+4.49%). A pickup and an anchored torch are plans through
  the same projector; the renderer sees sections, never a kind
  (`out/331_rheoplay_doom_plan.mp4`; armor/HUD
  `out/332_rheoplay_doom_armor.mp4`). A second family, `brute_creature`,
  reuses the same 36-segment topology and projector with wider mass, heavier
  armor and amber markers; p95 54.13 ms vs armor 57.54 ms, IoU >0.90, 23
  sections at 10 m (`out/333_rheoplay_doom_brute.mp4`). The family plan lives
  in the bundle `style` section (`style_brute.json` ->
  `doom_wall_brute.rheob`); the style clip is frame-identical and p95 53.73 ms
  (`out/334_rheoplay_doom_brute_style.mp4`). Scene data may pin mission
  key/door/enemy/exit anchors, and the enemy floor follows the sector height.
  Direct-seek failure is measured: an enemy inside a side alcove or a back
  room ends in HP 0 because the bot has no path planning around panels.
  `nav.rs` now projects a geodesic `NavField` over the same panels: one
  distance potential from the target, followed by its negative gradient, with
  a blocked-cell corner escape. The mission uses direct seek when the target
  is visible and the field otherwise; a `hold` guard keeps an alcove enemy in
  place until the actor closes. The default mission stays green (**22.25 m,
  HP 1/3, enemy 0/3, MISSION DONE**); the alcove mission completes (**28.56 m,
  HP 3/3, enemy 0/3, MISSION DONE**, p95 61.14 ms,
  `out/335_rheoplay_doom_alcove.mp4`). Level variety is a mission through a
  second sector. The scripted fight frames the threshold; a free-look frame
  from the same bundle shows the cyan screen, blue floor and blue-lit walls
  (`out/testing/blue_debug/frame_0000.png`), so the room is visually proven
  while scripted coverage remains partial. The mission clip is `out/339`
  (28.56 m, HP 3/3, enemy 0/3, p95 54.76 ms, luma 52.79–140.79, mean 86.22).
  Creature contrast is 36 sections with dark steel armor, amber eyes, 35% pain
  and a Detail layer of teeth and shoulder plates
  (`out/338_rheoplay_doom_detail.mp4`). The recorded HUD is a 36 px one-line
  status strip with a procedural face. Stronger blue-sector lighting was
  rejected: no blue-dominant mission frame, higher luma. A Wolf3D case runs
  through scene/style/palette data only: blue brick (material base/accent),
  cyan frames, pistol, HP10, green mutant, mission 15.51 m, HP3/10, enemy0/3,
  Done, p95 29.27 ms (`out/340_rheoplay_wolf3d_style.mp4`). No engine branch
  names Wolf. A Blake Stone case runs from the same data path: blue-grey
  tech walls, cyan frames, orange banners, pistol, HP100, green alien; mission
  15.51 m, HP93/100, enemy0/3, Done, p95 29.67 ms
  (`out/341_rheoplay_blake_stone_style.mp4`). No engine branch names Blake
  Stone. Wolf coherence adds a 19-segment guard (uniform, helmet, no
  horns/claws), cyan door trim, key plate and ceiling fixtures; mission
  15.51 m, HP3/10, Done, p95 28.49 ms (`out/342_rheoplay_wolf3d_guard.mp4`).
  A modern-port polish makes HUD colours style data, centres the pistol via
  `WeaponSpec.view_side/view_height`, and lightens floor/ceiling/pilasters for
  GI bounce; mission HP3/10, Done, p95 28.38 ms
  (`out/343_rheoplay_wolf3d_modern.mp4`). Doors render a nine-slat leaf that
  slides sideways with the interactable state; the Wolf mission completes at
  HP3/10, p95 36.68 ms (`out/344_rheoplay_wolf3d_door.mp4`). The guard gains
  a data-only rifle (`out/345`). Quake 1 runs from the same path: dark stone
  brick, torch sconces, shotgun, HP100, brown ogre and a 2.5D stair/platform;
  mission 14.90 m, HP95/100, enemy0/3, Done, p95 29.51 ms, luma 19.89–136.96
  (`out/346_rheoplay_quake1_style.mp4`).

  The potential is a holomorphic projection of the occupancy field, not a
  second structure. For each x/z column the vertical fiber is cut at every
  panel top that leaves body headroom; a cut is a surface, cuts closer than a
  finish quantum merge, and adjacent cuts are linked when the rise is within
  one step. A flat game is the one-cut slice; a crypt is many cuts on the same
  graph. A staircase is not an engine primitive: scene data declares a
  **terrace** (start/end, width, from/to) and the lift emits
  `ceil(rise / step)` solid treads, so the tread count follows the body, not
  the game. `out/347` is the first 3-D climb; with solid tops and one terrace
  the mission completes at 15.37 m, HP93/100, enemy0/3, p95 36.83 ms
  (`out/348_rheoplay_quake1_terraces.mp4`). Slopes, sky, jump/fall policy and
  vertical-only links (ladders) remain gaps.

  Presentation follows the same rule. A status bar is a layout over one
  `HudStatus`: `Classic` is a centred plaque with big health/ammo and a face;
  `Compact` is the strip. A weapon is a table of hand-local parts (offset,
  extent, radius, colour, emission) with an optional view cant; an empty table
  keeps the three-capsule relation, so a style chooses a silhouette without an
  engine branch. Stone ashlar is micro-form 7, one scale-driven block law for
  walls, floors and ceilings. Scene data carries exposure, GI albedo, medium,
  FOV and pitch, and the body spawns under the authored observer. The Quake
  crypt pass uses all of these: 12×6×18 m, pillars, beams, a corbel arch, an
  apse and one terrace dais; mission 15.92 m, HP98/100, enemy0/3, Done, p95
  31.88 ms, luma 37.08–70.87 (`out/349_rheoplay_quake1_crypt.mp4`). It is a
  style adaptation, not a Quake map: box geometry cannot produce the source's
  angled walls, true arches, sky/void and BSP plan variety. A prism/slope
  section is the next primitive, not more per-game tuning.

  A style is a lawful reading, not a copy. The modern Doom pass keeps the
  source's distinctions — vertical STARTAN modules with brown bands, tiled
  floor, ceiling fixtures, green barrel, blue sector, full status bar — and
  projects them through GI, soft bloom and a restrained palette dither. The
  tech-panel form is one scale-driven law (form 9); fixed props are the same
  capsule primitive as actors; the full bar is a layout over one status record
  with 5×7 pixel health/ammo and a centred face. Lift doors and door width are
  style data. The potential trace is string-pulled to the last clear probe,
  and an open door is a traversable relation. Doom's case completes at 21.27
  m, HP99/100, enemy0/3, 900 frames, p95 54.18 ms, luma 43.50–123.76
  (`out/350_rheoplay_doom_modern.mp4`). This is a spiritual successor, not a
  texture/sprite replica; the exact imp proportions, solid doors, sky and
  exact STARTAN art remain gaps.

  The creature is not a bag of capsules. `humanoid_plan(build)` derives 45
  sections from one upright skeleton: pelvis, abdomen, chest, shoulders, neck
  and skull; hip/knee/ankle and shoulder/elbow/wrist chains; feet, hands, jaw,
  brow, teeth, eyes, horns and armor as layers. Each segment names its parent;
  the projector carries a distal pose delta down the chain, so a forearm
  follows its upper arm and fingers follow the hand. Guard, demon and brute
  are data presets; `examples/creature_plan` emits the style JSON. The Doom
  brute is the new plan: 21.27 m, HP99/100, enemy0/3, 900 frames, p95 56.21
  ms, luma 43.50–123.76 (`out/351_rheoplay_doom_creature.mp4`). The
  guard/person build shares the topology, but the shipped Wolf guard still
  carries its old data; a re-render is owed.

  Content follows the same rule, and a single-frame HSV heuristic was
  falsified when it misidentified a Doom fireball explosion as a cacodemon
  (P4.23). Video entity discovery (`rheo-track::holo`, `rheo evaluate
  entities`) therefore separates patterns by temporal process and attachment
  relation, not colour: screen-locked HUD/borders and bobbing viewmodels are
  masked from zero-drift behaviour under camera flow; explosions and flashes
  are rejected as `TransientEffect` by area divergence, HSV Value, and high
  chroma; a `Creature` is a persistent region whose own displacement explains
  its patch materially better than the ring-matched local background — motion
  relative to its surround, not to a global camera model. On a Wolf3D window
  that removed the wall false positives but also suppressed the guard, because
  his box is merged with the wall behind him; the rule is held opt-in until the
  component is segmented (a wall region and a body in one box must not share a
  score). Compact world-anchored patterns become `Item` tracks. `dzog-play::unfold` folds each
  entity's aligned foreground mask and RGB field into a procedural `BodyPlan`
  using an exact metric 2-D Euclidean distance transform, 4-harmonic Fourier
  spine smoothing, residual articulation branches, $C\ell_{2,0}$
  orientation-tensor pursuit, and closed-loop silhouette IoU (e.g. Pac-Man
  Blinky 0.934 with unfolded eyes, Doom tech lamp 0.984). For 3-D humanoid
  enemies, one `HumanoidBuild` parameter space (`clothing`, `headgear`, `jaw`,
  `held_reach`, `hunch`, `armor`, `spikes`) projects the Wolf3D uniformed
  guard (`out/355`, 38 sections, p95 30.16 ms), Quake 1 armored ogre
  (`out/356`, 51 sections, p95 30.93 ms), and Doom bare imp (`out/352`, 44
  sections) through the same parent-linked skeleton with zero game branches.
  `orb_plan` (`out/354`) remains on the same projector for non-humanoid
  creatures.

  Two rules keep that fit honest across reports. **Identity is appearance, not
  the sample set:** a body's canonical digest hashes aspect and masked mean
  colour; the consensus mask area is reported but not hashed, because it is a
  sample-count artifact (measured on one body: 0.568 -> 0.003 across a split
  changed the old digest). **Shape agreement is spatial, not edge density:**
  edge agreement rewarded a spatially permuted mask (0.655 vs 0.247) because a
  random field has an edge at every cell; the term is now the correlation of
  distance-to-foreground fields, so a permuted mask has no interior distance to
  correlate (0.000 vs 0.111 on the same holdout). The P4 held-out table passes
  with both controls losing, thin on wolf (0.576 vs 0.548) because its holdout
  has two samples.

  Rigid hard-union capsules produced flat-shaded balloon-animal silhouettes
  because `implicit_capsule_hit` intersected at the centerline plane and
  lacked taper, blending, cavities, relief, and cavity occlusion. Extending
  the existing `capsules` buffer (`48 B → 64 B`, zero new GPU bindings) fixes
  exact front-surface hits for rigid elements (`blend == 0`) and adds
  tight-AABB sphere-traced **Holographic Field Bodies** (`trace_holon_field`,
  `blend != 0`): tapered rounded cones (`sd_round_cone`), polynomial `smin`
  superposition (`blend > 0`), negative cavity carving (`blend < 0`: eye
  sockets, fanged maws), 3-octave 3-D gyroid holographic relief + micro-tonal
  contrast, 4-tap tetrahedron gradient normals, 3-tap self-field cavity AO,
  and PBR metallic/roughness. `solve_hologram` (`dzog-play::unfold`) closes
  the generative loop by competing `MedialUnfold`, coordinate-descent-tuned
  `HumanoidParametric`, and `OrbParametric` against the observed target. All
  three 3-D games improve simultaneously from this one field law: Wolf3D
  (`out/357`, p95 35.65 ms), Quake 1 (`out/358`, p95 36.84 ms), and Doom
  (`out/359`, p95 54.70 ms); before/after comparison
  `out/testing/holon_field_before_after.png`; full workspace 714 passed.

  Capsule-only fields still limited anatomy to circular cross-sections.
  **Implicate Sculpting & Explicate Mesh Projection** (`dzog-play::sculpt`)
  unfolds one continuous 4-scale `FormGenome` field in body-local pre-space
  (anisotropic ellipsoids, quadratic-Bezier curved horns/spurs, beveled boxes,
  and body-offset armor shells) through a head-concentrated non-uniform
  Surface Nets projection + Newton zero-set snap + 6-tap SDF cavity AO and
  Laplacian curvature wear into smooth-shaded `ObservedTriangle`s, skinned per
  frame (<1.2 ms) by Clifford PGA ($C\ell_{3,0,1}$) motors on the existing
  `FieldScene::set_dynamic_mesh` path (`DynamicSlot` G-buffer draw-range
  fixed in `room.rs`). `solve_hologram` adds coarse-to-fine `SculptedHolon`
  as a fourth competing strategy. Across all three 3-D games (zero game
  branches), characters gain sculpted facial anatomy, helmets, body-hugging
  armor/uniforms, and angular weapons while cutting median frame time **2–5×**:
  Wolf3D (`out/360`, med 8.28 ms, p95 16.57 ms), Quake 1 (`out/361`, med
  13.21 ms, p95 41.50 ms), Doom (`out/362`, med 9.28 ms, p95 19.42 ms);
  studio & before/after comparisons `out/testing/sculpt_studio_v5.png` and
  `out/testing/sculpted_before_after.png`; full workspace 716 passed.
  Held-out replay gives SSIM 0.2163 / edge
  0.135 / RGB MAE 65.95; albedo fitting gives 0.165/0.191. The source camera
  looks away from the observed plane family and no texture/relation ground
  truth exists, so P4.7 is data-limited, accepted by the user on 2026-11-22. P4.6b is the
wall-frame completion pass. It is relationally
  Doom-like, not an exact Doom map. Doom relation F1 is data-limited: no
  relation ground truth exists. This is the P4 second-family pilot, not a Doom
  clone.
- **Benchmark.** Synthetic scenes with known relations debug the inference;
  `sources/film-run.mp4` is the real evidence (2–10 s fit, 10–18 s hold-out). The 2D
  game frame is deferred until permitted evidence exists.

**Motto conformance and renderer boundary.** The program is one evidence
record, one relation graph, one procedural scene and one provenance channel,
projected through one renderer. Crates are code seams, not separate worlds.
BA is inverse evidence, not a second generative pair; split/bind remains the
pair. Geometry and light are both evidence faces: the light/appearance relation
layer is a required S2 task, not optional polish. Metrics must be scale-
invariant in form (NLL, coverage, AUSE, ECE), not magnitude gains. Movers are
modes on the one support with one clock, never per-object timers. All pixels
come from `rheo-dzog-render`; the Bevy player is window/input/menu/video only.
The one-support, one-clock, provenance and light audits are tracked in
`tasks.md` S1–S5. The bundle is a compact **procedural seed** — evidence,
relations, family posterior, fidelity constraints — not a replay record. It
must build a closely-inspired level without frames, level/scenario records or
textures; dense evidence is external and content-addressed. Progress is the
**P0–P4 vector** in `tasks.md`: evidence fidelity, relational visual coherence,
playable coherence, dynamics/agency, generalization/cost. Every gate has a
negative control; frame parity is an observed-window diagnostic, not the
product. The bot task is the product.

**Falsifiers.** If Clifford algebra does not improve conditioning/accuracy at
equal compute, keep it only where it simplifies the code. If the automatic
pipeline cannot beat the fixed-family pilot on held-out predictive NLL and
calibration, the relation inference is not working: simplify, do not add another
hand constant. If the posterior over families is flat on synthetic ground truth,
the likelihood or priors are wrong.

#### 6b.1 The generative pair at every scale (`HolonTree`, 2026-11-23)

Split and bind are no longer only a scene grammar; they are the unfolder. An
entity is one recursive `HolonTree` in parent-relative $C\ell_{3,0,1}$ motors —
scale 0 core mass from the inscribed EDT peak, scale 1 principal-axis residual
branches, scale 2 `Offset` shells and `Carve` sockets, scale 3 harmonic
micro-form — evaluated by one continuous `sd_holon_atom` that interpolates
between a rounded box and a tapered ellipsoid. One primitive spans a plate, a
limb, a torso and an orb, so no species name reaches the renderer.

Three laws are confirmed by measurement, and each was bought by a regression:

- **Structure before detail, bounded by precision.** The root is fitted before
  branches exist, and a trial whose own projection leaves the observed
  silhouette (`precision < 0.96`) is rejected. Fitting the root afterwards
  inflated it until it covered the limbs; a larger core is not a better core.
- **Fold the residual under symmetry.** The residual folds onto one half and
  `mirror_x` supplies the conjugate side. Breaking on the first left-side
  component meant the arms were never fitted.
- **Split an elongated branch along its own axis.** A 2-D covariance axis plus
  the component's inscribed EDT radius gives direction and girth; one stretched
  ellipsoid smears a bent limb.

Synthetic humanoid: silhouette IoU **0.657 → 0.827**, missed pixels **175 → 11**.
Against the best of the four older strategies at `--grid 96` the tree wins Doom
0.724/0.709, Quake 1 0.669/0.663, Pac-Man creature 0.741/0.706 and item
0.761/0.738, and is within 0.025 on the Wolf3D guard crop at equal edge quality.

#### 6b.2 Style transfer is a provenance join, not an average (2026-11-23)

`rheo theme fit` projects every `scene.panels[i]` through a camera into an
observed frame and binds the fitted `MaterialForm` and colour pair back to that
panel, so the style fit changes pixels. Colour accumulates **per provenance
rank** and a panel reads the highest-confidence rank with evidence. Averaging
ranks was measured and rejected (`0.0400 → 0.0754`): a stand-in view dragged a
measured panel. An `Observed` view outranks a `Hypothesized` one; a hypothesized
view may only fill panels no observed view reached, and those panels are
labelled `inferred`. `rheo theme score` is the falsifier — pixel-weighted mean
`|ΔRGB|` against the observed frame — and a bundle styled from the wrong footage
scores 0.1547, worse than the authored 0.1271.

```text
Wolf3D  authored 0.1271 -> observed 0.0400 ; multi-view unknown 12 -> 8
Doom    authored 0.1418 -> observed 0.0393 ; multi-view unknown 62 -> 41
```

The observed score is unchanged under multi-view fill: added panels are
`Inferred` and cannot upgrade a measurement.

**Completion is relational, not invented.** A panel no observer reached is
filled from the panels that share its surface relation — same thin axis, same
side of the room — taking the best-supported member of that class and recording
`style_relation`. The result is a provenance partition, not a coverage number:
Wolf3D reaches 29/29 panels as `{17 observed, 12 inferred-relation}` and Doom
115/118 as `{56 observed, 59 inferred-relation}`. The three residual Doom panels
are a class with no observed exemplar and remain authored. A relation can
complete a surface it has seen; it cannot invent one it has not.

#### 6b.3 Capture is the limit, and it is measured (2026-11-23)

Whether a second *observed* viewpoint can be recovered is a property of
**surface detail and parallax**, not of medium. `rheo evaluate sfm-health`
reports registration, camera extent, cloud extent and a degenerate-gauge verdict:

```text
source                              registered   points   camera span   cloud span   verdict
film-run 2..12 s (phone)            40/40 100%    12,082        9.39        44.77    usable baseline
Overwatch 58..70 s (photoreal game) 35/36  97%     3,242       13.72        51.64    usable baseline
Quake 1 8..22 s  (2.5D game)        25/42  60%       721       31.73       387.34    usable baseline
Doom 44..56 s                       18/48  38%       207      1.1e7 (!)      1.75    DEGENERATE, gauge blown
Doom 10..30 s                        7/80   9%       425        9.92         0.00    DEGENERATE, no cloud extent
Wolf3D 20..38 s / 85..100 s           0/72 / 0/60     -           -            -    no initial image pair
```

Photographic and photoreal-game footage clear the same bar, so the earlier
framing of this as a "game footage" limit was wrong and is corrected here. What
separates the rows is unique high-gradient detail plus real translation:
sprite-era low-resolution flat-shaded walls give no initial pair, and a
near-stationary segment gives a blown gauge even when frames match.

HUD and viewmodel are observer-attached: their shape is *measured* from temporal
stability under camera motion and passed to COLMAP as an ignore mask, never
guessed as a rectangle. On Doom 44–56 s that mask lifts registration from
**18/48 (207 points, blown gauge)** to **43/48 (3,171 points, usable gauge)**.
The same mask leaves Wolf3D at **0/60**, which isolates the remaining cause: the
overlay is one term, the repeated single-tile texture is the other.

**The observer's own body is an observed overlay, not a world body.** The held
weapon holds still while the world moves; that observation is the whole
distinction. It travels in its own seed section (`overlay`) as the footage's
own pixels inside the measured screen-locked silhouette, labelled
`observed-overlay` / `observer-attached`, and the player composites it after
the 3-D render and the camera roll, before the HUD. The silhouette uses a
scale-free stability law (a pair moves when enough of the frame changes; a
pixel is locked when it stays put across the moving pairs), with full-width HUD
rows and sub-body specks removed. Measured on Q2: in the 9,037-px weapon
silhouette the observed overlay reads **0.26 MAE** against the source where the
same seed without it reads **57.36** (the world render is 81.4 mean against the
weapon's 24.9). The lift's refusal of the same element as a body is correct,
not a bug: one element, two lawful faces.

Registration is not reconstruction. That same masked Doom run registers 43/48
with 3,171 points and a sound scale ratio, yet one plane absorbs all 3,171 points
at tolerance 0.02 (residual 0.033 over a 30-unit span, normal `[0.10, 0.29, 0.95]`)
— a near-stationary player looking at one wall reconstructs that wall. Planarity
`λ_min/λ_max` separates the cases: film-run 0.810, Overwatch 0.651, Quake 1 0.345,
Doom-masked 0.104. A volumetric reconstruction is the precondition for treating
recovered poses as `Observed` viewpoints; Overwatch meets it, Doom does not.

Style panels that no observed view reaches stay `Inferred`; relation completion
fills them and labels them. On footage that does register, the remaining work is
to build the bundle in the SfM frame so poses apply directly — a
scene-construction task, not a capture task.

#### 6b.4 A seed built from the reconstruction (2026-11-23)

The generator can now build the scene from evidence rather than from an author.
`rheo scene from-evidence` turns a metric reconstruction into an
`ecrs/procedural/1` seed by one chain: cameras give gravity; gravity gives the
rotation that puts up on +Y; points give quantile extents; planes give the
support/cover census; one recovered pose becomes the seed camera; and the
standing-observer prior fixes the metric gauge, which SfM leaves free. The room
is the observer's own neighbourhood — sized by the median horizontal point
distance, extended to contain the camera, and left **open** unless a supported
horizontal plane clears the observer's head. Provenance is split accordingly:
the pose is `observed`, the completed room is `inferred`, and the frame that
supplied the pose travels with the seed.

On Overwatch 58–70 s (35/36 registered, 3,242 points) the chain yields a
20.8 × 4.5 × 30.3 m open room with the camera at 1.60 m, and the subsequent style
fit reaches **3 observed panels** from a pose it did not assume — the first time
that label has been earned by a recovered camera rather than a user-supplied one.
Score `0.1206 → 0.0643` (1.9×); the two remaining walls complete by relation and
the absent ceiling stays `Unknown`, which is the correct answer for an open space.

One relation refinement fell out: a horizontal normal separates a *support* from
a *cover*, but a vertical normal separates two walls of one enclosure, which
share a material family. Treating left and right walls as one class moved that
seed from 3 fitted / 3 unknown to 5 fitted / 1 unknown without touching the fit.

The shell is not the scene: a room with no interior cannot explain the points
inside it. The same chain now fits vertical cylinders by the generator's own post
law and carries them as `inferred` capsules. Cylinders are a relation to the
observer, not an upgrade: they stay `inferred`, like the completed panels.

Two laws complete the props, and both are physical relations, not thresholds.
**Gravity is the one support:** a measured vertical segment is a body resting on
the floor, so its lower end is anchored at 0 and its top clipped to the cover.
**A body cannot occupy a wall:** if a prop's surface crosses a wall's inner face,
its axis is shifted tangentially, bounded by its own radius. Measured on the film
seed: before, four capsules floated 0.95–2.55 m above the floor, two crossed the
ceiling and one was embedded 0.04 m in a wall; after, every capsule has floor gap
0, ceiling gap ≥ 0 and wall clearance ≥ radius. Held-out renders are closed (no
background pixel).

**The build and the evidence are split.** A bundle must be built from the fit
cameras only (`scene from-evidence --fit`); a held-out camera is only held out if
the build never saw it. This was violated and then measured: the first film
bundle chose a holdout seed (`f_0038`), which inflated the held-out relation
agreement to 0.817. The fit-only build (seed `f_0020`) gives 0.091 over 3
cameras, and the temporal split's halves do not overlap. An **interleaved
split** (alternate fit/holdout cameras) fixes the coverage: 9 holdout views
inside the shell, held-out renders closed, geometry clean. The scorer is then
anchored to the observation itself: the ray is the one the point's `uv` defines,
and the point must lie on it at the first surface's depth. True 0.708, shuffled
0.016 (old proximity 0.694) — the association null is rejected. A wrong session
still reached 0.795 because a corridor compressed into a six-panel box sits near
a face by construction. The representation was the limit, and the fix is the
**bounded shell**: the bundle records each fitted plane with its fit-visible
patch (centroid, in-plane basis, 1–99% extent), and a point belongs to a surface
only inside that patch, at the first surface's depth along its observed ray.
Measured: true **0.657**, shuffled **0.012**, wrong session **0.093** — all three
conditions hold, and P1 is closed on the film interleaved corpus. The same
interleaved split and shell on Overwatch (18 fit / 17 holdout) give true
**26/26**, shuffled **0**, wrong session **0** over 8 cameras; the sample is thin
because that reconstruction is sparse, but H6's render and geometry gates are met
there too (closed renders, floor-anchored and wall-tangent props). The shell is
analysis-only (the renderer still draws the box), and the patch extents are
fit-visible while the plane normals/offsets share the reconstruction. A split
leak is a provenance defect: the observed pose must not seed the room it is
later scored against.

Detail: [`docs/generator.md`](./generator.md),
[`docs/brainstorming/2026-11-22-scientific-ecrs.md`](./brainstorming/2026-11-22-scientific-ecrs.md).

**D2 sync 2026-12-16 — implicate-order observer/capture chain.** The observer
record is deterministic/idempotent (C1); the PGA capture assessor persists in
`observed/assessment` and derives `ProjectionSubspace` (`Planar` /
`OrthogonalExtrusion` / `Full3D` / `Refused`), whitened-Jacobian pose
observability (rank, singular values, covariance, gauge basis) and ranked
projection hypotheses (perspective / affine-orthographic / planar
homography with held-out points and BIC). Robust plane/contact estimation
(RANSAC + PCA, uncertainty, dihedral/contact sign) is wired into capture
normal estimation (5×5 depth-neighborhood PCA with depth band and raw-cross
fallback). C2b2 adds MLESAC + complete-linkage T-Linkage multi-model flow
selection (up to 3 models), temporal linking with 2-frame occlusion coasting,
per-cell occlusion order, boundary matte and held-out calibration/leak
checks. Remaining uncertainty: full factor graph over intrinsics/depth/
landmarks, essential/fundamental hypotheses, parametric bootstrap, depth/
homography flow families, multi-clip calibration, and a 100+ game corpus
(A3 currently 36 local bundles + 7 controls).

## 7. Standing Falsifiers (What Proves v2 Wrong)

Dzog v2 is rejected or must be revised if **any** of the following falsifiers triggers:

1. **Dual-World Regression:** Any feature requires adding a second spatial acceleration structure, a second active set, a second provenance channel, a room-id transport branch, or a manual sync hook between geometry and lighting.
2. **Thin-Wall Leak:** A two-sided opaque distinction ($T_{AB} = 0$) leaks >1 LSB of radiance across a thin wall at coarse cascade levels.
3. **Emitter Scaling Failure:** Increasing active dynamic emitters from 8 to 128 causes per-pixel resolve time to grow linearly rather than remaining flat ($O(1)$ per pixel).
4. **Magnitude Masquerading as Form:** Uniformly scaling emitter intensity by $2\times$ changes cascade pass count, normalized directional coherence $|\mathbf{J}|/L_0$, caustic focus shape, or `form_gain`.
5. **Observed Parity Regression:** Any observed bundle (`demo3d --fixture`, 2D pixel-art rail, Q2 BSP) loses base appearance fidelity or upgrades an `Inferred`/`Predicted`/`Stale` pixel to `Observed`.
6. **Budget Miss:** Native 1920×1080 p95 exceeds **16.7 ms** on the reference scene without dynamic downscaling hiding the cost.
7. **2D Divergence:** A 2D game requires a separate renderer or solver rather than the $d_z = 0$ plane section of `HolonComplex`.
8. **Empty Metaphor:** Any Clifford or groupoid abstraction fails to beat the simpler v1 implementation on a concrete metric (frame time, memory, leak error, visual reference residual, or code/binding simplicity).
9. **Corner Failure:** A coarse region containing a corner, a wall/floor junction, or a thin wall plus free space cannot represent the dominant planes; the corner/thin-wall test leaks or smears.
10. **One-Solver Overreach:** A stratum forced into another stratum's numerical kernel loses quality or performance. The generative pair is shared; the kernels need not be.
11. **Compile Regression:** A product change adds a static call site of
    `shade`, `trace`, or `trace_observed` in the resolve; or fails to cut the
    measured cold compile by at least 10×; or a product run recompiles
    diagnostic pipelines. The measured law: cold cost scales with flattened
    call-site/BVH-loop multiplicity, not shader line count. The resolve keeps
    one site per heavy kernel.
12. **Shadow-Edge Regression:** The cascade's silhouette refinement differs from the exact key-light ray on the fixture edge before the ray is retired.
13. **Soliton Dispersion (v3):** A soliton disperses like its linear control — the double solution is named, not implemented.
14. **Amplitude-Dependent Guidance (v3):** Any guidance or path changes under uniform amplitude scaling ×2 (extends #4 from light to matter).
15. **Whole Without a Pool (v3):** A swarm or fused body persists with no shared phase pool — factorization claims a whole the field does not hold.
16. **Density Parity Regression (v3):** Rendering dynamic bodies from field density regresses observed parity on any fixture.
17. **Field Budget Miss (v3):** The field step exceeds budget at 1.5 M active cells, or holds quality only with a dense volume.
18. **Clock Divergence (v3):** Windowed and headless runs diverge in scene state at equal steps (one clock, no exceptions — see P0).
19. **Projection Drift:** Any exact continuous or triangle projection disagrees with the unfolded Holon complex's support/contact/aperture projection (overlap parity, shared-face contact, or aperture open/closed parity), or the GI/shadow/walk support omits the projected boundary geometry (e.g. an empty sparse GI cavity while the visible carrier is closed).
20. **Second Grammar / Style Branch:** Extension or projection code selects a builder by a hand-set threshold on seed statistics (axis count, palette saturation), by video/style name, or emits a fixed grid/hash template; a seed swap or motor-blind control does not change continuation through the seed invariants. Palette-channel heuristics assign semantic material roles.
21. **Unlabelled Transport Closure:** An analytic bounce, sky, visibility or AO term uses fixed per-style constants not derived from the seed material/FormSpec/emissive record and the one `flux(p,n)` measure, lacks a convergence/agreement gate against the field solve where that measure is active, or remains after the cascade carries it.
22. **Synthetic Identity:** Renderer or generator semantics depend on synthetic handle ranges (`4099..4108`) or magic role values instead of explicit geometry, appearance relation, provenance and material/form records; material/form meaning is selected by RGB thresholds instead of spatial p-sets/FormSpec/emission.
23. **Magnitude Authoring:** Door width, brick pitch, luminaire size or room cell size is fixed in code in place of the seed's FormSpec scale, motor lattice, aperture histogram or emissive area; measured scale precedence (§3.4) is bypassed.

---

### Gate sync (2026-12-15/16)

| Falsifier | Current gate evidence | Status |
|---|---|---|
| 19 Projection drift | `lawful_projection_gate.py` 33/33; `observed_projection_gate_with_subspace`; observed plan vs Holon complex 0 mismatches | PASS |
| 20 Second grammar/style branch | `holon_conformance_gate.py` **25/25**; grammar builders `cfg(test)`; seed-invariant observed geometry + deterministic inferred closure + video-swap falsifiers (`conformance_` 2/2); biome contact-order gate 13/13 | PASS |
| 21 Unlabelled transport closure | `moment_agreement_gate.py` + GPU cascade parity; `single_world_gate.py` 9/9 | PASS |
| 22 Synthetic identity | role 10/11/12 branches replaced by `ARCH_FORM_*` descriptors; `architecture_role_10_11_12_branches_are_material_descriptors`; `lawful_projection_gate` 33/33 | PASS |
| 23 Magnitude authoring | luminaire/trim/lighting/feature scales derived from seed records or named in registry; `MaterialClosure`/`LightingClosure` tests | PASS (waveform/scale priors remain listed) |
| P1/B3 refinement | `p1_refinement_gate.py` 21/21 (supported-family track bootstrap, single-view/observability gating, whitened observability, controls); capture tests 33/33 incl. switchable loop; `moment_agreement_gate.py` PASS incl. GPU parity | PASS |
| 4/8 Magnitude/empty metaphor | agreement tolerance gates + objective alias metrics; D1 baseline report 18/18 including 31-pose mid-pose check | measured, demo still provisional |
| 5/7 Observed parity & 2D | capture corpus 7/7 controls, 36/39 bundles; single-view 2D holdout unfolds/renders framed plane; full 100+ corpus and 2D content layout open | partial |

Remaining demo uncertainty: closed coherent observed surfaces remain rejected
to inferred closure; Q2 default remains low-key (mean luma ~66 vs reference
~46, Rheo accepts coherent low-key corridor); residual static texture aliasing
and 2D holdout content overlap/clipping remain documented.

## 8. Primary References

1. **Hiley, B. J.** (2012). *Process, Distinction, Groupoids and Clifford Algebras: an Alternative View of the Quantum Formalism*. `arXiv:1211.2107` ([`docs/papers/procress clifford algebra-hiley-paper.pdf`](./papers/procress%20clifford%20algebra-hiley-paper.pdf)).
2. **Bohm, D. & Hiley, B. J.** (1993). *The Undivided Universe: An Ontological Interpretation of Quantum Theory*. Routledge ([`docs/papers/The_Undivided_universe.pdf`](./papers/The_Undivided_universe.pdf)).
3. **Dzog3d Engine v1 System Plan & Evidence:** [`README.md`](../README.md), [`docs/archive/dzogplan-2026-12-07-v1v2.md`](./archive/dzogplan-2026-12-07-v1v2.md) (v1/v2 plan, archived 2026-12-07), [`tasks.md`](../tasks.md), [`docs/philosophy.md`](./philosophy.md), [`docs/brainstorming/2026-11-16-hiley-fieldchart-groupoid-review.md`](./brainstorming/2026-11-16-hiley-fieldchart-groupoid-review.md), [`docs/brainstorming/2026-11-19-hiley-presearch-harmony.md`](./brainstorming/2026-11-19-hiley-presearch-harmony.md).

#### 6b.5 A frame is recorded, not inferred (2026-11-24)

A reconstruction has one frame, and a bundle that came from it must remember the
transform, not re-derive one per tool. `scene.observed.frame` carries
`world = scale * (rotation * p - origin)`; placing the frame that seeded a bundle
reproduces that bundle's camera exactly (measured: delta 0.000 on position, yaw,
pitch and fov). A pose from the same reconstruction is therefore `Observed` by
construction, and one from another session cannot be mistaken for it.

Two consequences follow, and both were potholes:

- The camera's `fov_deg` is the renderer's **vertical** half-angle, because the
  renderer applies the aspect to x. It must come from `fy`; storing the
  horizontal angle widened every observed projection by the aspect.
- A flat albedo per panel carries no spatial information, so a colour residual can
  never police a pose: a wrong session scored *better* (0.1216 against 0.1389).
  Coherence has to be asked spatially — do predicted panel boundaries land on
  image edges — which is the same rule the field already obeys: geometry is a
  distinction, and the image must show its flux.


**P0 measurement scope.** Conditional camera covariance ranks reprojection
residuals on shared observations; its AUSE is a consistency diagnostic, not a
pose-error measurement. Relation F1 joins independently labelled and predicted
typed edges on one indexed primitive inventory; it does not join separate fits
or promote inferred labels to ground truth.

#### 6b.6 Provenance bounds the field's contrast on a material (2026-11-24)

A light pool is a lawful projection of the field; a pool on a surface the footage
never showed is an invention. The two are separated by one number.

`MaterialSection.evidence` is `1` when a surface's shading was observed and `0`
when it never was. The level derives, per panel, the contrast the field would give
it (`p95/p5` of the direct irradiance over its face) and compares it with the
**median contrast of the scene's observed panels**. An inferred panel is then
compressed about its own mean irradiance until its contrast matches that class:

```text
direct' = ref + (direct - ref) * (c_observed - 1) / (c_panel - 1)
```

The mean is preserved by construction, so the room does not darken — only the
invented contrast goes. A scene with no observed panel has no class to calibrate
against and keeps `gain = 1`: the rule refuses to invent a bound, which is the
same discipline as *observed never upgrades; inference is labelled*.

Measured: Overwatch seed, observed class 6.91, an inferred ceiling at 23.45 gets
gain 0.263; its rendered contrast falls 0.401 → 0.178 for 38.2% of the frame when
the camera looks at it. `doom_modern`, which has no observed panel, is unchanged
to the pixel (max delta 0).

#### 6b.7 A panel is the field's quotient by the observer's own motion (S2D, 2026-11-24)

Sprite-era footage (Wolf3D, Doom, SMB3) carries flat tiles, few features and
little or no parallax. SfM is the wrong instrument there, and this is now
measured on a **mock with ground truth**, not only on real footage: the
Wolf3D-like room rendered from 60 exact poses around its textured brick corner
registers **0/60** in COLMAP (`no good initial image pair`), with only 234–794
SIFT features per 320×200 frame and exhaustive matching. The failure is the
repeating tile, not the capture.

The field-side law replaces the second pipeline. A capture is not a scene: it is
one field projected through an unknown observer. When parallax is absent the
depth gauge is unobservable, so the panel is defined by what the observer's own
motion leaves invariant:

> **A panel is the quotient of the observed field by the observer transform; a
> mover is the residual. Depth is the part of the field that transform cannot
> absorb.**

The estimator is whole-field, so tiling cannot alias it: the observer transform
`G_t` (2D similarity, or homography) is the one that stabilizes frame `t` onto
the accumulated panel field `P`; `P` is the running robust median of
`G_t · I_t`; panels are the connected stable regions of `P`, and everything left
in the residual is either a mover or parallax. This is the same two-face split
the 3D path uses: geometry (panel layout) and light (radiance) are the explicate
faces of one field, and the camera is an idempotent (`G_t · G_t⁻¹` is the
identity on `P`).

Measured boundary condition: a single **translation** per frame is not enough
when the camera also yaws — on the same 60-frame mock arc, whole-frame phase
correlation against the true per-frame translation gives only
`corr 0.06/0.01` (median 2 px). The transform must be allowed to be a similarity
or homography, and a panel is exactly a region where **one** transform suffices;
where it does not, the residual is either a mover (feeds the existing motion-form
classifier unchanged) or real parallax, which is the signal that SfM is now the
right instrument. That is the single rule that chooses the pipeline — a property
of the observation, never a game name.

Provenance: panel pixels and the fitted transform are `observed`; depth and any
completion are `inferred`/`unknown`. The inferred `MaterialForm` is fitted on the
stabilized radiance with the existing `oriented_stats`, so brick/tile/wood/weave
inference, provenance joins and the micro-form shader bind identically for 2D and
3D seeds.

**The estimator (2026-11-24).** `rheo_ingest::panel` is dependency-free: integer
shift per tile by mean-absolute difference (no features, so a repeating tile
cannot alias it), the frame transform is the median tile shift, and the search
bound is a *fraction of the tile* rather than a pixel budget
(`search_fraction`), because motion scales with the observation. The shift is
found coarse-to-fine: the **same full-resolution MAD** is sampled on a stride-4
lattice, then refined ±4 px around the best cell. The stride samples the same
relation rather than a downsampled field, so a repeating tile cannot alias the
way a low-res match (or SIFT) does; it is ~7× faster than the exhaustive
`O(search² · area)` sweep with a bit-identical result (measured on a 120-frame
Wolf3D clip: 11.7 s → 1.69 s). Unit gates: a repeating 16-px tile translated by
`[3, -2]` is recovered to ±1 px, and a tile whose content is not explained by
the shared transform is reported **free**, not as panel. On the 60-pose mock the
estimator returns one concrete panel (4/12 tiles, stability 0.79) and leaves
**8/12 tiles free** — the honest answer for a camera that both translates and
yaws, where one transform cannot absorb the field. A seed never invents a panel
to fill the frame.

**The seed (2026-11-24).** `rheo scene from-panels` closes the loop: the quotient
becomes an `ecrs/procedural/1` bundle. Depth is unobservable, so the room's depth
is the observed field's own extent (a relation), the camera sits at its frame's
centre, and each observed panel lands on the gaze plane's room-facing side — one
finish quantum in front of the inferred slab, or the depth tie goes to the slab.
Observed colour is **radiance**, not albedo, so it is divided by the seed's own
light field (`oriented::reflectance`, the law `theme fit` already uses). The
provenance section says exactly what each claim rests on: `panels: observed` (the
extent), `panel_appearance: fitted-form`, `panel_color: inferred-from-observed`,
`room: inferred`, `depth: unknown`. An observed panel must never be labelled as
observed *appearance* when what it shows is a fitted form.

Measured end to end on a flat-tiled Pac-Man clip (24 frames, 2 px/frame pan,
224×288): the estimator returns **1 panel with 9/12 tiles stable**. **The observed
field travels with the panel.** A panel may carry an `ObservedSample`
(display-encoded RGBA8 of the footage's own pixels); the level adapter gives it
its own atlas tile and texel UVs, and the shader resolves appearance as *sample
or form, never both* — a resident sample outranks the synthetic material record,
because the footage gave those pixels and a form may not replace them. A seeded
scenario with a sample therefore never labels fitted form as observed appearance.

Two measurements fix the mapping. `examples/panel_sample` places a four-colour
quadrant sample and a single corner marker: the marker lands at the panel's
top-left and the quadrants read red/green/blue/white in their screen positions,
so the texel-uv → atlas-tile mapping is single-scaled and upright. The Pac-Man
seed then renders the observed maze **filling its panel upright** from the seed's
own camera (`out/399_s2d_panel_seed.mp4`).

One recording convention, not a defect: `rheo-play` applies a default turntable
(`yaw = seed_yaw + frame * 0.01`) when no session actor exists, so a still of a
seed must be recorded with `RHEO_WARMUP=0` and few frames. An earlier reading
called the resulting off-centre framing a seed or UV fault; it was 0.9 rad of
warm-up yaw.

#### 6b.8 The reconstruction renders its field, not a mesh of it (2026-12-08)

Video-to-world bundles now carry the evolved surfel field itself as a
world-space density grid (`evidence/density`, DDENS2: per-cell linearized
color + coverage density μ = (1−e^(−count/cref))/voxel, cref ∝ voxel²).
`rheo-play` marches it perspectively (trilinear samples, front-to-back
compositing or first-crossing surface-cast on occ) — the renderer is the
observer projection of the one support, and every carrier boundary after
the field (TSDF mesh, surfel quads) measured as a loss: film-run full-tier
holdout MAE by carrier — panels 72.21, TSDF mesh 69.53→61.87 (mesh-opt),
quads 62.45 (fast), density surface-cast **35.58** in the RoomRenderer
product path (packed-verified; record-path march measured 39.35).
River honest density 72.08; coarse saturated grid 67.12 is a median
artifact, recorded as such. Two conventions are load-bearing and were
measured the hard way: reconstruction worlds are **Y-down** (evidence
frame), so the march's image-up is −`RoomCamera.up()` while the mesh
path's PGA motor basis is already correct — one convention per path,
never shared by assumption; and display encode is sRGB^1/2.2, pinned by
constant-color probe. Capture observability is now a dzog-gen gate
(depth-agreement relIQR: warn >0.35, refuse >1.5) — a trajectory that
cannot support a field fails at capture, as provenance, not at the gate.
The evidence split is a measurement designation, not a product
constraint: gate picks are path-spaced poses with exclusion windows
(the measurement bundle never fits within ±2 frames of a pick), while
product bundles fit every registered frame. A contiguous half-split
shipped as the product fit manufactured a coverage hole on Q2 (121
MAE at the hole pose); alternating-frame holdout fixed coverage but
made picks near-duplicates of fit neighbors. Protocol v2 closes both
(ledger 9.41).
The density march runs inside `RoomRenderer` (own tiny composite
module — `textureLoad` in the giant room shader explodes NVIDIA JIT,
measured) and is the default density path. One hit law for mesh and
density remains deferred by measurement: depth-ordering the composite
(density crossing vs traced `hit.t`, carried in provenance.w) gated
70.38 vs 35.58 — reconstruction bundles still carry dzog-gen scaffold
primitives that sit in front of the density surface, so carrier
precedence (density wins where present) is correct until traced
content is reconstruction-grade. Provenance is exact `Rgba32Uint`
(was clamped 8-bit).

#### 6b.9 Appearance is the field's surface, sampled by the footage — not a splat (2026-12-09)

The observed-radiance path was a point splat: each dense-depth pixel became a
surfel, splatted into the novel camera with an adaptive footprint. It filled the
frame, but it is the Cartesian atomism the book refuses — and it looked like a
point cloud, correctly. The law is the motto's duality, not a better splat:

> **Geometry is the density march's first crossing (one hit per ray). Radiance is
> the footage sampled at that crossing.** A view vouches for a surface point only
> where its own measured depth agrees with the projected range. Nothing is stored
> as a point, splatted, or rasterised; every output pixel that met the field gets
> one continuous projective sample.

This is a composite law, not a second renderer: the march already computes the
hit distance per ray (surface mode writes it into alpha). The player reads that
one texture, reconstructs the world crossing, projects it into the nearest
observed views, and samples radiance there. Pixels whose crossing no view
vouches for keep the field's own voxel colour — the inferred face stays labelled.

**The depth field's unit is not the pose world's unit.** Measured on film-run:
the observed dense depth (DepthPro2, metric) and the bundle's pose/density world
differ by a gauge of **1.690** (median of `zc/d` over ~30k in-bounds crossings).
Without it the depth test admits **0.7%** of samples; with it **1.28
projections per pixel** (56% of candidates) pass, and **64%** of the marched
surface is textured at gain −0.55. The gauge is a relation of the world, read
from the field itself (the density crossing against the view's depth claim), not
a constant and not derivable from the evidence scale alone: cyberpunk measures
**0.676** to film-run's 1.690 on the same law. A COLMAP model is scale-free, so
the bundle's gauge estimate and the monocular depth's metric prior meet at a
different ratio in every capture; the field measures it, and one number per
world is enough. That, not a shared constant, is why film-run and cyberpunk
both texture coherently.

**The interactive window runs this law on the GPU.** The room renders into an
offscreen target; the nearest recorded view's colour and depth are uploaded as
textures; a fullscreen pass takes the density crossing, solves the output ray
against that view's depth field by fixed point, and samples the radiance.
The pass carries up to **three witnesses**: the nearest converged surface wins
(visibility), and only witnesses within 2 cm that also agree photometrically are
averaged; a depth map's measurement holes fill from their own neighbourhood.
The witness uniform was briefly written per view while the WGSL declares
per-field arrays (`pos[3]`, `right[3]`, ...), which garbled every witness after
the first (60.9% bounds failures) and made an earlier "61% raw-depth" reading
wrong — the debug colours were also being read through a BGRA capture swap
(red recorded as blue, cyan as yellow). Fixed the layout, moved the uv probe
before the bounds break, and swapped R/B in the capture: bounds failures fell
to ~30% (genuine nearest-view out-of-frustum), and **three witnesses fill 0.83%
of hit pixels the nearest cannot project** (1-view control: 0.77% bounds
failures on the same frames). The GPU pass is the default again; the CPU
inverse warp is the A/B control. Frame rates: 17.6 fps (3-view) / 18.1 (1) at
640x360, 13.6 fps at 720p with the pass actually running. The earlier "blue
bench" was the capture swap, not the field; the grey patches that remain are
the density's own face. At 640x360 the one-view pass measured
**19.0 fps** against **11.9 fps** CPU — the gain is the removed readback and CPU
loop, not raw compute (the offscreen target is one extra full-frame render).
Both stills agree, including the density's voxel-colour fallback.

**Density misses are searched, not surrendered.** Where the march crosses
nothing (65504), the ray is searched against the nearest view's depth field:
a geometric scan for the first sign change of `t_q - t`, bisected, then seeded
into the same inverse warp. At film-run view 0001 coverage rises **92.6% ->
99.2%** and MAE falls **12.86 -> 11.49** (p90 36 -> 32); at novel pose 34 the
exact-background fraction falls **2.2% -> 0.43%**. The GPU pass runs the same
search: at the film-run window spawn pose exact-background falls **4.16% ->
1.09%** at 14.8 fps (only miss pixels pay for the scan) — window and video now
share the full law. Q2's novel pose is unchanged (0.0% background, no
regression).

**A registered pose is the calibration standard, and it exposed a double
roll.** A single-pixel dump showed the projection and the blit agree to the
pixel (fx 2.500 vs u 2.500), so the residual was not the ray map; the
appearance images are baked unrolled and the warp also mapped to rolled
coordinates while the player applies the roll after the warp. Removing the
sample-side roll: observed-pose MAE **13.90 -> 10.35**, pose-27 bench
**60.95 -> 50.43**, overall **44.13 -> 35.97** — most of the "bench tearing"
was the roll applied twice. Corroboration after the fix is neutral (observed
10.23, bench 51.45) and stays opt-in.

**Scored at an observed pose** (the identity blit removed, so only the
projection law runs): coverage **70.7%**, field-vs-source MAE **19.87** (p90
57.0) at the measured gauge; forcing gauge 1.0 drops coverage to **1.4%** and
MAE to **31.41** (p90 82.0). The gauge is not a tuning preference; it is the
difference between the field's face and a scatter.


**The observed depth field is the primary surface; the density crossing is the
fallback.** A depth map is already a field section, so the renderer solves the
output ray against it by fixed point (four iterations, nearest two views) and
takes the nearest converged surface outright — a projection of a field, not a
splat of points. Where the fixed point does not land, the density march's
crossing carries the pixel, and a depth map's own measurement holes fill from
its neighbourhood (median of the nearest valid samples), because a field's holes
are its continuity, not an absence. Measured at film-run view 0001: coverage
**92.6%**, field-vs-source MAE **12.2** (p90 36.0), against 70.7% / 19.87 for
the density-crossing-only law — and the grazing-angle siding streaks disappear
(`out/787`, `out/791`).

**A hole is the threshold's shadow, not missing geometry.** The surface-cast
threshold (`occ > −gain`) at −0.55 punches grazing-angle holes on the pavilion
columns; at −0.35 the same support textures **84%** of the marched surface and
the columns and path read continuously (`out/777`). The threshold is an
occupancy relation (the field's own blur radius), not a display knob. The window
loader ignored the headless override and rendered at the stored −0.55 for a
while: at 720p that measured **11.1% exact-background pixels** against **4.16%**
at −0.35, and loosening further to −0.12 (1.62%) inflates the canopy into a
false surface — −0.35 is the measured operating point, now honoured on every
path. Layer separation at the spawn pose (debug codes): {density misses 4.17%,
witness failures after fills 0.58%, extra-witness fills 1.07%} — the remaining
grey is density coverage, so the next law is a depth-field ray search for
misses, not a better threshold.

---

## One surface, and a join is a relation of identity

Two laws were established by probe and by render, and both are structural.

**A body is the frame's dynamic field section, never the level's mesh.** The
level's explicate pages are *static geometry*. A body moves and its surface is
the `smin` field, so baking it into the level pages draws a coarse triangle
projection of it instead. The renderer takes capsules only from
`PreparedFrame.dynamic`; the level complex is therefore built from the scene
*without* the bodies, and the bodies are added to the frame's dynamic section.
The law is the motto's: one surface, one hit. Measured by probe: a
`hit.color = red` inside `trace_holon_field` turned nothing red while the body
was baked (the eye saw kind-9 observed triangles), and turns the whole figure red
once the body is the frame's dynamic section. The same figure changes from a
faceted wedge to a smooth manifold with no other edit.

**A join is a relation of identity, not a magnitude.** Each plan segment has a
parent and a role. A part that continues its parent's role is the same mass, so
its authored blend rounds the seam. A part whose role differs is a
*distinction* -- skin under an armour helmet, a hand out of a sleeve, a boot
over a leg -- so the union is hard and the boundary is a crease. The material
superposition shares the same `smin` weight, so geometry and light are two faces
of one decision: the colour changes exactly at the distinction. Two magnitude
rules were tried first (a fillet of half, then a sixth, of the smaller radius) and
both produced a soft field with no distinctions -- "standing marshmallow men".
The relational law restores the helmet rim, the boot tops, the hands and the
weapon while leaving the masses smooth, and it reads `parent` and `role` from the
plan: composition by provenance, not by creature kind.

The glyph is the same one the level uses. A wall course is a distinction in the
brick law; a helmet rim is a distinction in the body law; both are the boundary
where one identity stops, and the field's flux is continuous across neither.

## A body plan is data, and cloth is volume

Two laws for the remaster, both measured this pass.

**The actor's form is data, so the generator is online.** `rheo-play --export-plan`
writes the body plan -- 45 `PlanSegment`s with parent, layer, role, radii, blends
and relief -- as JSON; `--plan` loads it. The loop is then edit -> run, with no
compiler between two observations: editing every radius by 12 % changed **7,355
pixels of a 204,000-pixel frame** with no rebuild, and one turn of the loop
(`scripts/plan_iterate.sh`) takes **1.0 s** warm. An incremental build, when code
does change, is **7.7 s**. Ten source games can be adapted at this cost.

**Cloth is volume, not paint.** A body-tight uniform of one albedo *is* a naked
figure; the VLM said so ("completely naked except for their helmets and boots").
The tunic is a shell wider than the body, hanging from the chest past the hips, so
the legs emerge from a hem; sleeves are a second shell over the upper arms ending
at a cuff. With them: "a soldier wearing a tunic, boots, and helmet -- the gray
armor and brown gear clearly indicate a uniformed combatant". The kit -- collar,
webbing, buckle, pouches, boot cuffs -- is the same law at a smaller scale: each is
a different role, so each is a hard union and reads as equipment.

The two compose: the plan is the generator's output, the shells are the form's
distinctions, and the field draws both as one surface.

## One surface, one hit: what the room shares with a body, and what it does not

The room, the bodies and the weapon already shade through one block: one `Hit`,
one `material_micro(p, family, base)`, one light field. The falsifier for the
"one unified field" claim is therefore not whether the room *can* take the
bodies' colour function — it does — but whether the **field record** carries the
room's surface without the observed page.

A shader-only probe (`RHEO_SHADER_DIR`, no rebuild) replaced the page with the
field's own material record (`synth_materials[slot].base.rgb * 6`), everything
else untouched:

| band | with the page | field record only |
| --- | --- | --- |
| floor | 0.384 | 0.525 |
| ceiling | 0.161 | 0.435 |
| brick | 0.102 | 0.584 |

The record lights the room and carries its **material**, but it carries no
**appearance**: the probe renders flat pale surfaces with no brick, no stone, no
panel detail. The distinction the eye reads on the room is the observed page;
the field record is uniform inference. That is the motto working as intended
(`observed never upgrades`), and it settles what the demo may claim:

- **Met:** one shading law, one material rule, one light field across room,
  bodies and weapon; the room's light is the field's (GI, shadows, class levels).
- **Not met:** one geometric representation. The room's distinction is an
  observed mesh hit; bodies and the weapon are analytic primitives. Drawing the
  room from its analytic panels instead renders near-black (0.133 / 0.004),
  because the field carries the light and the observed mesh carries the surface.

The gate is unaffected by the probe (mean 0.153, contrast gap 0.005, distance
0.483), and the shader suite passes. A "single field" claim that goes beyond one
shading law and one light field would need the field record itself to carry a
measured appearance — a per-cell form/albedo field — which is a research track,
not a lever on the current demo.

#### 6b.10 Support is certified by cycles; evidence is exported from the certified component (2026-12-09)

A chain is a claim that every consecutive pair is a link. One refused pair
fragments the world into segments, and an exporter that refuses a partial world
is right to refuse — but the chain is not the object. **The supported graph is.**
A capture can be fully connected through edges the chain never uses.

Two laws follow, and they retire the direct endpoint pair as the only closure:

> **Cycle closure.** Every skip-2 edge closes a triangle with its two
> consecutive edges. The median and p90 of the composed residual over admitted
> triangles certify the component. The test never touches a direct `0 -> N`
> estimate, so it certifies a component whose endpoints never see each other.
> Measured (480-wide): film-run **20/20 connected, 15 triangles, p90 1.03°**;
> raptor 19/20, p90 0.10°.

> **Export from the certified component, not the chain.** Place every camera on
> a spanning tree of the supported edges: rotors from the rotation average,
> baselines measured from the metric depth fields, centres by
> `c_v = c_from − R_v^T t_{from->v}`, then a Gauss-Seidel pass lets every edge
> pull the centres. The world is anchored at camera 0. Geometry is the depth
> field back-projected through those same poses, so upright/gauge/primitives
> read one continuous record (no second instrument, no point-cloud search).

**Native evidence is already metric.** Its depth fields are metres, so the
observer-height gauge law — which exists to scale *scale-free* COLMAP evidence —
would re-scale a measured world. It also misfires on open scenery, whose lowest
points are a distant valley rather than the floor the camera stands on. A native
bundle therefore keeps `scale_m_per_unit = 1.0`; the height law remains the
fallback for scale-free evidence.

Evidence requires both `fit` and `holdout` splits; a native export marks its
last views as holdout. Measured on film-run: exported rotors agree with the
oracle at **mean 0.58°, worst 1.06°** over 20 views; the native bundle renders
its registered poses at **MAE 3.07** against the source frames (miss search
off), and the full bundle assembles in **18 s**.

#### 6b.11 A plane world is a camera over a field (2026-12-09)

A top-down scroller contains no volume to reconstruct. Its motion is a camera
translating over a plane, so SfM is the wrong instrument (no parallax) and a
volume would be invented. The field law is the same one the 3D path obeys:

> **The world is the agreement of its observations; the entities are the
> residual.** Accumulate every observed frame into the plane and take the
> per-pixel median. Background is what all views agree on; moving sprites are
> what no two views agree on, so the median leaves them out. A bounded ring of
> the last *N* observations keeps memory flat for long clips, and the median of
> that ring is the local field.

**A plane is not a profile; it is the rank-1 solution of one field.** The plate
and its camera are one observation `(K, I)`; the density carries a single
occupied sheet at the solution depth; the appearance section carries that one
observation; the dense section its constant depth. The **ordinary field player**
then marches the sheet and samples the plate — no plane player, no
`plane/mosaic`, no `scene/plane`. Measured on the Diablo plate (960×461): the
exact pose renders at **MAE 0.0 / NCC 1.000**, and a camera translation of
`fx/d · s` shifts the image by exactly `s` pixels (+0.5 unit → 50 px, overlap
MAE 0.73; +0.2 unit → 20 px, MAE 0.64). Raptor's 348×2033 mosaic renders at
**NCC 1.000** the same way. The translation is the projection of a camera over
a sheet, not a screen-space crop, and the sheet's observed extent is the whole
world that may be claimed.

The plate itself is measured by agreement: a bounded ring of observed frames and
a per-pixel median; the median absolute deviation is the entity layer (Diablo
desert: **10.2 %** of pixels move by more than 20 grey levels), and a persistent
actor that never moves survives the median — the honest limit of a temporal
statistic. Raptor: scroll **4.92 px/frame**, world **348×2033 px**, coverage
**93.9 %**, **34 observations/pixel**, residual **6.21 grey levels**.

**Measured radius (2026-12-09, corrected in metres).** The world frame is not
metres: one world unit is `1/frame_scale` = **4.17 m** in the native film-run
bundle (`frame_scale` 0.2397; the path-length ratio reads 4.47 m/unit). The
earlier "1 cm" and "2 cm" shifts were therefore **4.2 cm**, and the "2 cm
holdout" sat at the **21 cm** view spacing. Re-measured in true metres at the
held-out pose: **1 cm 6.5 MAE / NCC 0.96, 2 cm 6.7 / 0.96, 4.5 cm 7.1 / 0.96** -
the <=20 bar at 2 cm is met. The honest radius is the view spacing: a single
view holdout at **21 cm** scores **23.1**, a three-view gap **30.6**, midpoints
between views **29.2**, tail 0.1-0.4 m **46-70**. No
compositor (average 33.2, vote 38.4, forward warp 38.7, confident synthesis
23.9) and no depth variant (per-view calibration 27.7, MVS 28.3, full-res 30.7,
finer voxels 29.5, and their combinations with synthesis 27.9-30.1) beats
single-witness selection at 2 cm. A 2 cm move shifts near surfaces by ~10 px
while the depth carries 3.5-10 cm of error; composition lands the wrong pixel
and selection is more stable. The 20 MAE bar at 2 cm therefore marks the edge of
what this capture and this depth model support, not a missing operator.

**Correction (same day): the registered-pose number was the identity control.**
The player blits the source frame when a pose matches an observed view
(`ObservedView::blit`), so an observed-pose MAE near 3 measures the resample,
not the field. Re-measured with `RHEO_FIELD_AT_OBSERVED=1`, the native film-run
field renders at **60–71 MAE**; a **1 cm** camera offset from an observed pose
(camera translation, no blit) jumps to **~89 MAE** on every axis. A density
rebuilt from the same evidence depth fields lands as a grey blur, and adjacent
views' back-projected depth clouds overlap at only **1–3%** of voxels under both
quaternion conventions. So the native export is a **certified pose set with
metric baselines**, not yet a coherent field: the relative translations (or the
depth-to-pose convention) do not co-register the measured surfaces. The held-out
cameras agree: tail holdout **86–140 MAE** (mean 103); evenly spaced interior
holdout **79–92** (mean 84). Until the co-registration is fixed, the honest
statement is that the native world's geometry is unproven, and only its support
graph and rotors are measured.

#### 6b.12 An isometric camera is a plane field (2026-12-09)

An isometric game never moves its camera; the world scrolls under a fixed
observer. SfM is therefore the wrong instrument (no parallax) and reports the
capture as stationary or fragmented — correctly, for a 3D reconstruction, but
irrelevantly for a plane. The plane law applies unchanged:

> **The ground is what every observation agrees on; the actors are the
> residual.** The per-pixel temporal median is the background plate; the median
> absolute deviation is the entity layer (measured on the Diablo II desert
> clip: 10.2% of pixels move by more than 20 grey levels).

The isometric motor is an affine, not a perspective: for a 2:1 projection,
`u = cx + (X − Y)`, `v = cy + 0.5 (X + Y)`. Inverting it rectifies the patch to
a top-down plane; free-roam is a virtual camera translating over that plane,
and the observed patch is its entire extent. A *persistent* actor that never
moves through the clip is not separable from the world by temporal statistics,
and the plate keeps it — the honest limit of a median, stated rather than
masked.

A fixed-camera source therefore yields a plane world, not a 3D one: one
observed patch, playable by translation, with the actors' ghosts where they
lingered.

#### 6b.13 One pulse, many projections (2026-12-12)

The courtyard demo adds one canonical excitation, not a per-material effect
system. `rheo_dzog::pulse::FieldPulse` is a scalar radial relation with an
origin, speed, width and form; `PulseSample` carries the signed front, phase,
arrival, strain and illumination at a point and the one clock. Amplitude is
normalized by construction (`sample` does not read it), so doubling the source
changes no sample. The two public bundles at amplitude 1 and 2 render
**120/120 pixel-identical frames, max diff 0.0**.

The renderer carries the same front as one uniform: `radius` is computed on the
CPU from the canonical `FieldPulse::radius(time)`, the WGSL shell adds the
emissive band, and the signed phase derivative scales boundary radiance by the
material's own form (`1 + 0.16 * strain * form`). Every surface reads one
`pulse_response`; there is no per-material timer. `out/1058_one_wave_front.mp4`
and `out/1066_one_wave_strain.mp4` show the front crossing tree, hedge, floor
and pavilion edge under a free camera orbit.

Cloth, glass/caustic, water, swarm and dust projections remain open. A capsule
dust layer was rejected: it reads as floating rocks and cost **6 min** for 240
frames at 720p. Dust is a volumetric/shader projection, not geometry placed in
the scene.

**Cloth/water static-panel test (2026-12-12, rejected).** `MaterialForm::WEAVE`
carries the pulse strain on the thread trains, and `MaterialForm::WATER` turns
the pulse phase into a radial height. Both read the canonical `pulse_response`,
so amplitude invariance still holds. But a static panel is not a material
projection: the close-up water renders as a black hole because the pool has no
reflection/refraction path of its own, and the cloth renders as a gray slab
because the weave is below the pixel footprint. The forms are correct; the
visible integration is not. The public One Wave shot will not use static
cloth/water panels. It needs a real water boundary (reflection/refraction and
the pulse-driven normal) and a dynamic cloth shell, or the projection is just a
painted rectangle.

#### 6b.14 Pavilion family as one Holon complex (2026-12-12)

The fitted pavilion is now also a Rust family. `rheo-dzog-render/src/pavilion.rs`
builds one `HolonBlueprint`: `Ground` is the shared floor, `Box` is wall, roof,
siding lap, hedge and bench, `Capsule` is post and beam. The bay is a
`Pga3::translator` orbit; the posts are `Line3`s carried by that orbit; the
siding laps are `Plane3::translated` offsets of the fitted wall. Nothing in the
family is a position table.

`pavilion_holon` writes the packed complex as a HOLN section
(**5852 regions, 5852 planes, dims [34, 18, 92], 880704 bytes**). `play.rs`
reads `holon` from the bundle and sets `RoomOptions.holon_pack`; the renderer's
`select_support_authority` uses the pack for GI and shadows. The frame audit
and observed parity remain **PASS / 0.0**, and the 36.0 m walk is unchanged.
The visible scene bundle is still the Python fit, and the walk support still
derives from the density grid. Those are the two remaining steps for the
one-support claim: project the visible panels from the Rust family, and make
the pack the walk's floor authority.

**Visible scene port (2026-12-12).** `pavilion_holon` now writes both the HOLN
pack and a scene record from the same Rust projection. `out/1082_pavilion_rust.rheob`
carries 24 panels, 62 capsules, 5 spheres, 8 lights and 7728 regions; the frame
audit is **PASS**, observed parity **0.0**. The pack is the walk authority at
its native 0.25 m cell: **44.0 m**, 2739 support cells, **1321 walkable**, 11
apertures, clearance 0.25, reached true. A floor is a support, not a wall: the
`Ground` plane carries transmission 1, and a path is a `Ground`, so the walker
is not blocked by the surface it stands on. A 0.5 m walk grid over the 0.25 m
complex merged post/bench cells into the corridor and eroded the path; the one
support is now read at the pack's own resolution.

`out/1084_one_wave_rust.mp4` is the 35 s front+strain cut of that Rust scene
with the pack; the amplitude A/B is 120/120 pixel-identical. The scene still
inherits sky and occupancy from the Python template, and the cloth/water/
material projections remain open.

**Water boundary (2026-12-12).** A flat transmissive panel did not reach the
water law: static level panels carry a material index in `hit.tex`, not a
`hit.synth` slot, so the panel's transmission never selected the boundary
path. The panel test is removed. The Rust courtyard now uses a transmissive
water **orb** on a stone pedestal, which the glass path already owns:
reflection/refraction through a real sphere, absorption over the chord, and a
normal bent by the same `pulse_response` strain
(`normal + strain * form * pulse_intensity`). The close-up shows the front
lighting the orb and the reflection changing; the amplitude A/B is
**120/120 pixel-identical**. `out/1088_one_wave_water.mp4` is the 35 s
courtyard cut. A pool needs a level material table or a dedicated water
section; the orb is a real boundary, not a flat painted panel.

**Cloth shell (2026-12-12).** Silk is a dynamic shell, not a panel. The player
reads a cloth record from the scene, builds a `Shell::slab` grid (10x12,
clamped top row) at the gate, and steps it under gravity with the one
`Shell::step_in_field` solver. The pulse strain at each vertex displaces the
sheet; the solver resolves the links, so the sheet billows and creases instead
of translating. The intact surface is published as the frame's dynamic mesh
(`ObservedTriangle` per face, one synthetic weave material), not a static
panel. The same pulse sample drives the water orb and the cloth; the amplitude
A/B is **120/120 pixel-identical**. `out/1090_one_wave_cloth.mp4` is the 35 s
cut: cloth at the gate, then the court orbit with the water orb. The cloth is
a first dynamic shell; a full silk tear/sheen model, glass/caustic, wood, swarm
and dust remain open.

**Wood beam → splintering plank (2026-12-12).** The first wood projection was
eight capsule segments bending with the pulse. It is now a `Shell` plank
(16×8) with wood stiffness, yield strain 0.006 and fracture energy 0.06,
clamped at both ends on the stone supports. The pulse strain drives the same
`UniaxialState` link failure as the silk; failed links split connectivity and
the dynamic mesh publishes intact and fragment triangles, so the plank
splinters and sheds shards. Wood/silk amplitude A/B is **300/300
pixel-identical**; `out/1096_one_wave_wood.mp4` is the 35 s cut with the
splintering plank. This is a splintering section, not merely a bending beam.

**Volumetric dust (2026-12-12).** The pulse is also integrated in air:
`pulse_air` marches the primary ray twelve steps, samples the same pulse band
at each point, and multiplies it by a procedural `value_noise3` mote field.
The term is added to surface hits and to sky misses, so the front is visible as
a soft warm haze around the court rather than only as a surface ring. It writes
no particle objects and has no per-mote timer; the amplitude A/B is
**120/120 pixel-identical**. `out/1092_one_wave_air.mp4` is the 35 s
cloth + water + wood + dust cut. The dust is a haze, not an organized swarm;
glass/caustic and swarm remain open.

**Swarm (2026-12-12).** The swarm is the front's nodal ring, not an agent
simulation. The scene carries a center, count, maximum radius, size, color and
emission. Each frame places `count` tiny emissive capsules at angle
`2πi/count + t·0.5`, with radius `min(FieldPulse::radius(t), max)`, and a small
vertical node wave; emission follows the node phase. The ring radius is the one
clock's front radius, so the swarm expands and contracts with the same event
as the water, cloth, wood and dust. Amplitude A/B is **120/120
pixel-identical**. `out/1093_one_wave_swarm.mp4` is the 35 s cut with all five
matter projections. Glass/caustic remains open.

**Glass caustic (2026-12-12).** `pulse_caustic` projects a transmissive sphere's
pulse focus onto horizontal surfaces. For each sphere with transmission, the
ring radius is `0.55 × sphere.radius`, its width `0.22 × sphere.radius`, and its
intensity is the pulse band sampled at the sphere center. The water orb is the
lens; the ring appears under it as the front reaches it. This is an analytic
projection of the one sample, not a traced `RefractiveChart`; a full chart
remains the physically complete path. The caustic amplitude A/B is
**120/120 pixel-identical**; `out/1094_one_wave_caustic.mp4` is the 35 s cut
with all projections. Cloth tear and wood splintering remain open.

**Silk tear (2026-12-12).** The cloth is now a damage-bearing Shell section. Its
material has a low yield strain and fracture energy, so the pulse strain drives
the Shell's own `UniaxialState` links to failure. Failed links split the
connectivity; the dynamic mesh publishes both the intact surface and the free
fragment triangles, so the sheet visibly tears and sheds shards. The tear is
driven by the same `pulse_response` strain as the water, wood, dust, swarm and
caustic; no per-material timer and no scripted tear frame. Silk tear amplitude
A/B is **240/240 pixel-identical**; `out/1095_one_wave_silk.mp4` is the 35 s
cut. A full anisotropic silk/sheen model remains open; the wood plank splinters through the same Shell damage law.

**Sub-cell aperture record (2026-12-17).** The one aperture relation is now a
sub-cell grid shared by GI and direct rays, not one scalar per coarse GI cell.
`APERTURE_SUB = 4`; `HolonPack::project_support_sub` projects every fine region
into the `4^3` sub-cells of each coarse cell (coarse support/aperture derived
from the sub-cell average; a fully blocked sub-cell layer remains a separating
wall, a wall cell with an opening becomes a directional aperture), and
`expand_aperture_sub` carries the frame/authored path. Dense and sparse
`gi_cascade.wgsl` read `boundary_transmission` (four patch rays x four segment
samples through the sub-cell grid, averaged; mirrored on CPU by
`aperture_transmission_between`); direct `aperture_fraction_at` and
`holon_transmission` read the same record. GPU cascade parity passes
(`mean_abs 0.000879`, `max_abs 0.015625`), the directional test distinguishes a
`0.5` coarse aperture into `1` through the opening and `0` through the solid
side, and demo3d's pack projection moves `949 blocked` to `925 blocked + 24
sub-cell apertures`; the fixture base was refreshed (`39,733` changed pixels
localized bottom-right, max delta `24`, p95 `8.99 ms`). The replacement leak gate is
`scripts/aperture_leak_gate.py` / `examples/aperture_leak`: a pinned 4x2x4
room with one 0.125 m wall hole gives CPU directional transmissions
`free->hole=0.25`, `hole->free=1.0`, `solid->hole=0.0` (sub-cell product
`0.25` vs scalar `0.586`), and far-side GI excess over a closed wall
`scalar=47.079` vs `subcell=0.137` (ratio `0.0029`); support uploads
dirty/restart the GI solve and scene keys key on support, aperture and pack
authority. The `GI aperture leak scale` accepted limit is therefore removed
(ontology witnesses `167 -> 166`). The `demo3d --wall` A/B remains masked by
pack authority and is not a gate.

**Floor-wall boundary flux and G7b gate (2026-12-17).** Blocked GI boundary
cells stored zero; the surface field sample at `p + n * 1.5 cells` therefore
landed in a blocked perpendicular layer at a floor-wall junction, collapsing
the wall-base/floor-edge GI contribution into a dark band and making its
edge flash under a smooth walk. Dense and sparse `gi_cascade.wgsl` now fill
each blocked cell with the mean incident free-neighbour flux weighted through
`boundary_transmission` (free cells still ignore blocked cells, so the free
field solve is unchanged; GPU cascade parity remains `mean_abs 0.000879`,
`max_abs 0.015625`). The pinned fixture `examples/floor_wall_band` (6x3x6
room, blocked boundary sheets, 24-frame 0.03 m/frame slide along the wall,
48-frame settle) and `scripts/floor_wall_band_gate.py` compare GI-on against
the `field_gain = 0` floor: before the fix dense/sparse `frame_ratio 1.1894`
(GI-on `1.0294` vs field0 `0.8655`) and `base_flux_ratio 0.503`; after it
`frame_ratio 0.7445` (GI-on `0.6444` vs field0 `0.8655`) and
`base_flux_ratio 1.1325/1.1323` (`gi_mid/base 23.63/27.04`, mean luma
`173.5 -> 176.1`, +1.6%), thresholds `frame_ratio <= 1.0` and
`base_flux_ratio >= 0.75`; artifact
`/mnt/storage/opencode/truth_closure/floor_wall_band.json`. The `GI field
band at the floor-wall junction` accepted limit is removed (ontology
witnesses `166 -> 165`; `gi_limit 1 -> 0`). The demo3d fixture baseline is
refreshed for the intended GI change (`163,755` changed pixels, p95
`8.52 ms`) and passes clean.

**Rust sky and occupancy (2026-12-12).** The pavilion exporter now writes the
scene's own sky and occupancy instead of inheriting them from the Python
template. The sky is the film-run fit carried in Rust: elevation 38°, azimuth
287°, sun color `[1.0, 0.86, 0.62]`, intensity 2.4, haze 0.004. The occupancy
is `HolonPack::project_support` at the pack's native 0.25 m cell: 1760 words,
dims `[34, 18, 92]`, marking the blocked support cells the sky emitter
marches. Style, frame and light-colour records still come from the template.
Rust sky/occupancy amplitude A/B is **300/300 pixel-identical**;
`out/1097_one_wave_rustsky.mp4` is the 35 s cut. P4 cost and the human retell
remain open.

**P4 render-scale closure (2026-12-12).** The 1080p interactive p95 was
18.44 ms at full scale, 16.89 ms in the current scene. `--render-scale 0.9`
renders 1728×972 internally and bilinearly resolves to a 1920×1080 output;
the stable scene measures **render+readback p95 14.57 ms** after the material
micro and sphere-window passes, under the 16.7 ms interactive target. The 1.0
control is 16.89 ms. The dynamic One Wave scene is
28.49 ms at 0.9 because the cloth/wood/dust simulation is CPU work; that scene
is the offline clip, not the interactive path. The recorded-frame p95 remains
159.77 ms because PNG save and the CPU resolve are included; the render-only
budget is the one the P4 gate names. The render-scale pass is a presentation
knob, not a second renderer.

**Support sweep and the P5 revision (2026-12-12).** A shell sample is a point on
the one support, not a private collision world. `Shell::resolve_support` marches
the frame's segment at a quarter cell, finds the first blocked sample, and
pushes it out through the face the cell index crossed. The entry face is read
from the cell change, not the nearest face: on a wide floor a near-side sample
would otherwise exit sideways and stay below the ground. The physics support is
the Holon pack at its native 0.25 m cell, with the measured ground layer added
because a horizontal floor plane falls between cell centres and can project to
no blocked cell. A shell that is already inside a cell leaves by its nearest
face. This is the same support the walker, projectiles and GI read; the silk
24×28 grid and the wood plank both step on it.

The pulse is applied only when `time >= start`; the ripple is multiplied by the
front band. A ripple outside the band displaced a resting sheet at t=0 and tore
it before the wave arrived. Silk fracture energy is 5.0e3 rather than 0.08: the
old value fragmented the sheet under gravity. The sheet now flexes against the
wall and floor instead of passing through them. Swarm motes are clamped to the
inner hedge faces, so the ring cannot leave the court.

The pavilion's visible detail is form, not a texture image: lap siding with
shadow gaps, concrete control joints, five-slat bench tops, iron post bands,
hedge clump rows, a four-clump tree crown with radial sphere surface detail, and
3-D bark/leaf micro-relief. The final revision cut is
`out/1101_one_wave_detail.mp4` (35 s, 720p, 24 fps, AV1/AAC); frame audit PASS,
pack walk 44.0 m, clearance 0.25 m; suites 105 / 328 / 217. The human retell
remains the P5 gate.

**One field, grown by observation (P7, 2026-12-12).** The fitted pavilion is a
one-shot explication: panels and capsules placed once, then shaded. It cannot
reach the source's visual density. The next law is analysis-by-synthesis over
the one field. Each observed view contributes a heat map (edge, saturation,
foliage green) and a PGA camera pose. The heat is back-projected through the
view's depth to a 3-D seed density; the seed density is the implicate field.
A growth law unfolds a seed into a stem, branches and leaf clumps; the same law
covers a vine, a root, a creeper and a canopy. The observed pages stay exact;
the seed cloud and every grown part are `Inferred`.

The loop is: render the field from each observed pose, project its edge and
coverage heat, compare with the source heat, and grow at the largest residual.
Stop on a coverage/edge gate or a seed budget. This is a fixed point between
the field and its observed projections, not a hand fit. The first components
are in place: `scripts/heat_seeds.py` produced 17,451 0.15 m clusters from 16
views of `984_pipeline_hfov96`; `HolonForm::Vine` is the recursive growth form;
the scene prototype has a field-body tree with gyroid bark, branch-grown leaf
clumps, a small-clump hedge, grass, flowers and litter; the sphere window is
512. The fitted family was **mirrored in x**: the observed page and the inferred
family had opposite chirality. `mirrored_params` mirrors the room, wall, post
rows and court before projection, so the pack, support, panels, capsules,
water, cloth, wood and swarm share the observed left/right; heat seeds were
re-registered on the mirrored scene (120 of the top 4,000 within 0.30 m, median
snap 0.148 m). The inferred pavilion now sits on the film's tan right-hand
siding and posts instead of their mirror image.

The first coupling is in: `pavilion_family_seeded` unfolds the top 12 attached
seeds as vines and 552 accumulated residual seeds as free foliage spheres,
capsule patches and crossed panel cards, plus roof rafters, field-body post bark,
extra grass and `surface_relief_gain` 1.5
(`HolonForm::Foliage`: visible leaves, free support cell). `heat_residual.py`
rasterises the scene silhouette at each OBSV pose, measures the heat coverage
and back-projects uncovered hot pixels; `merge_residual_seeds.py` accumulates
batches. Measured: mean coverage
**0.236 -> 0.354 -> 0.401 -> 0.446 -> 0.514 -> 0.547 -> 0.617 -> 0.661
-> 0.703 -> 0.742 -> 0.769 -> 0.794 -> 0.803 -> 0.808 -> 0.838** over
fourteen passes (24, 48, 72, 96 clumps, then 120, 168, 216, 264, 312, 360,
408, 456, 504 and 552: 96 spheres + 312 capsule patches + 144 crossed-card
clumps); the fourteenth pass leaves 200 seeds for the next batch.
`FoliagePatch` uses the capsule budget (970/1024); `FoliageCard` uses the panel
budget (374/1024). The material/density pass adds roof rafters, ceiling boards,
wall battens, field-body post bark, two grass patches and
`surface_relief_gain` 2.0. The
full 17k cloud and the repeated residual pass are next; the scene is a
diagnostic, not the finished field. The observed-page opening at OBSV
`0001.jpg` is exact and is the threshold the public cut should start on. The
mirrored walk re-baselines at 35.0 m / 1227 walkable / 3 apertures (the
unmirrored path was 44.0 m); frame audit PASS. This is a labelled experiment,
not a replacement of the P5 artifact.

**Sphere-path blocker (2026-12-12).** The observed page and the panel metal
path are not the weak link. A wet-floor test on the same scene reflects the
tree and posts correctly, but the water/glass sphere renders as a flat matte
disc with a horizon seam. The WGSL focus located `shade_hit:5458`; the glass
path owned every transmissive sphere, so the kind-7 metal branch was
unreachable. A per-sphere metal gate and `sphere_metal_surface` now use the
radial normal and a direct reflection trace. A mirror sphere still reflects a
flat inferred room; at the registered pose the observed page hides inferred
objects. The Rheo image review independently named the same defect. Card
coverage saturated at 0.838 (last batch +0.005), so more residual cards are not
the next move. The next visual step is a deliberate pivot (observed page +
field excitation, or a materially richer inferred room); the 1119 cut is not a
P5 candidate.

**Seed as level grammar (2026-12-12).** The video is a seed and a boundary
condition, not the level boundary. The world has three layers: the observed
envelope (exact registered pages, free-look at the source poses), a seam (the
shared floor, wall and post datum), and an inferred extension generated from
the seed's relations. Module 0 is the fitted pavilion/court; every later module
repeats the court boundary, gate, path, pergola and lantern relations at the
fitted court depth. The gate is not a special object: it is a gap in the same
hedge relation, framed by the same timber. Modules are added to one
`HolonBlueprint`, so they share one support, one pack and one provenance
channel; `PavilionParams.extension_courts` is the repeat count, not a position
table. The walker crosses the gate aperture and the pack extends with the
module. The public cut opens on the exact observed page and the One Wave field,
then reveals the generated extension; the observed page is never synthesized
outside its envelope. Gate: floor/path/post seam continuity, pack walk >= 60 m
through at least two generated courts at >= 0.25 m clearance, frame audit PASS.

The first generated extension is measured: two courts behind the fitted court,
**516 panels / 1000 capsules / 477 spheres / 14 lights**, pack dims
**[34, 18, 149]**. A goal walk from the observed start through both gates to
the second court measures **72.5 m**, 4168 support cells, **2054 walkable**, 13
apertures, **0.25 m** clearance, and reaches **z -35.42**; frame audit PASS.
The gate is a gap in the hedge relation, and the hedge's leaf clump row leaves
the same aperture. The remaining visual work is the extension reveal cut, not
the walk.

**Public field vs residual diagnostic (2026-12-12).** The residual clump cloud
is analysis-by-synthesis evidence, not reveal geometry: its free seeds were
back-projected where the observed heat landed, so in free roam they float as
cards and rock-like clumps. The reveal field is built with
`PAVILION_RESIDUAL=0`: the 12 attached vines, the material/density court and
the generated modules only (**152 panels / 688 capsules / 381 spheres / 14
lights**). The residual bundle stays the coverage diagnostic. The reveal tour
uses the farthest point from the start as its turnaround; a yaw-jump detector
truncated the first tour at a gate, so the presentation resampler now reads
the path's spatial extreme.

**Roof span and reveal materials (2026-12-12).** The fitted roof is the
walkway between the building wall and the outer post row, not the whole room.
Mirroring the family had built the roof from the mirrored court edge to the
wall, so it sat on the garden side and left the camera under open sky; the
rafters and ceiling boards followed. The roof now spans
`wall_x - 0.12 .. post_rows[1] + 0.4`, and the reveal's water orb and swarm are
removed: both read as bubbles at eye level, not water or motes. The generated
courts carry one tree and a grass patch each in the clean field; the residual
diagnostic omits that understory so its capsule budget is unchanged.

**Public candidate and sphere closure (2026-12-12).** The public field no
longer contains the water orb: the per-sphere metal path is a diagnostic, not
a public object, so the sphere blocker is closed without claiming the path
reflects a scene it does not. The public candidate
`out/1123_one_wave_seed_extension.mp4` holds the exact OBSV `0001.jpg` page
(**MAE 0.000000, max 0.000, NCC 1.000000, 0 differing pixels** at 1920x1080),
crossfades for 0.75 s into the inferred pavilion at the same observer, crosses
the pulse, walks both generated gates (**72.5 m**, 1867 walkable, 13
apertures, 0.25 m clearance), and ends on the generated colonnade. Frame audit
PASS; suites 105/328/219 plus the extension integration test. The P5 human
retell is the remaining gate.

**Implicate detail (proposed 2026-12-13).** The generated court still reads
as a part list because the generator is explicate: it places `Box`,
`Capsule` and `Sphere` forms, and the Holon field is downstream in GI, walk
and visibility. The book's order starts with p-sets (field integrals over
regions) and a contact matrix; the explicate order is the special case where
that matrix is locally connected, and curvature is a contact matrix that
cannot be reduced to local contact. The engine projection is therefore:
each support region carries a p-set (observed radiance, depth, heat, normal,
provenance); the contact matrix is built from observed co-visibility and
feature continuity, not Euclidean adjacency; an observer unfolds a locally
connected patch, whose **contact boundaries** are the visible surfaces. The
material is the p-set's reprojected radiance, not a per-object albedo. Detail
is the unfoldment's dislocations and anisotropy, not noise. The first two
steps are M1 (p-set radiance reprojection) and M2 (one contact-matrix hedge
shell); motor repetition is M3. Traditional procedural geometry is excluded:
no Perlin/WFC/L-system/heightmap source.

**Page-bake constraint (measured 2026-12-13).** The panel-page hook is real
(`Panel.sample` → atlas → `appearance_albedo`), but a 15.6 m wall baked as one
region at 64 or 256 texels is mostly unseen and reads as a flat tan gradient.
Observed radiance needs **observed-region granularity**: split the wall into
bay-sized p-sets before baking, or the page is a low-frequency smear. The
existing `panel_pages.py` also assumes a seed bundle (`--seed`) and fails on a
full scene bundle with `holon is not in the seed schema`; the full-scene path
needs a no-seed pack.

**Bay regions and direct-page coverage (measured 2026-12-13).** Splitting the
15.6 m wall into seven 2.24 m panels makes each panel a plausible p-set region,
and the old one-wall production now fails the bay-region test. But the first
two bays at 128 texels are **unseen** by all 16 fit views: the film does not
cover every wall bay directly. Direct observed pages therefore cover only the
seen bays; unseen bays must inherit a material p-set from a seen region (M2),
not a fabricated page. The page path is proven; the coverage law is the next
constraint.

**Material p-set is radiance and form (measured 2026-12-13).** A transferred
observed page alone renders as a low-frequency tan smear. The lap boards and
battens were placed on the wall’s **exterior** face, so the corridor wall had
no siding form at all. Moving the laps/battens to the corridor face and
transferring bay 22’s page to unseen bay 10 makes the unseen bay read as lap
siding. M2 therefore transfers the page and the form together; neither the
page nor the geometry alone is the material p-set.

Both transferred and source pages are **reflectance** (`alpha 0`), yet the
two-bay pair still differs in colour and shadow depth because the receiver’s
lighting and contact differ. The material p-set table must keep radiance and
reflectance separate; copying a lit page would bake the source bay’s light
into the receiver and call it material.

**Coverage-gated page transfer (measured 2026-12-13).** A page whose source
p-set is only 2% seen has a mean dominated by the 1.0 fill; transferring that
mean makes the whole corridor white/zebra. The form-only corridor — lap
geometry plus the fitted siding albedo — is the honest baseline. A page below
a coverage threshold is not an observation: transfer form/albedo only. The
SfM-evidence bake also marks the court path and floor unseen, so direct page
coverage for the generated level needs a render-frame OBSV baker before it can
scale.

**Lap scale and fill (measured 2026-12-13).** Deep lap protrusion (0.03 m) on
a dark, enclosed corridor produces a high-contrast zebra, not timber. At
0.012 m protrusion, 0.92 of the pitch per board, a warmer siding albedo and a
2.0 pavilion fill, the corridor reads as lit lap siding. The form and the
light are one material: the lap pitch is not enough without the fill that
matches the film’s open breezeway.

**OBSV coverage solved; composition is the next constraint (2026-12-13).**
The render-frame OBSV baker projects a panel's sample grid into the 16
registered pages and sees **14 of 15 wall bays** (bay 22 unseen, transferred
from 20); floor, path and wall means are available. Coverage is no longer the
blocker. A 1x1 mean **radiance** page on the lap geometry over-brightens the
corridor to white: the page and the form do not compose. The observed radiance
must be de-lit to reflectance with the scene's light at the panel (alpha 0)
before it is a material p-set. The form-only corridor remains the honest
baseline.

**Synthetic page face is the composition blocker (measured 2026-12-13).**
Closed-loop de-lighting — `rho = observed * albedo / form-only render` at a
0.25 m offset — still saturates the corridor white. The reason is not the
light estimate: `Panel.sample` on an **inferred** panel is treated as albedo,
and the direct light is added on top. The alpha/radiance face that observed
pages carry is not honoured for synthetic panels. The material p-set therefore
needs a synthetic-panel page face (radiance vs reflectance), or it must stay a
form+albedo material record. The form-only corridor remains the honest
baseline.

**Material p-set table (measured 2026-12-13).** The OBSV baker now produces a
material table, not per-bay pages. It groups panels by the fitted material
record (albedo, form, form depth), takes a channel median of the de-lit OBSV
samples, and keeps the observed median only when its normalized hue matches
the fitted material. Measured: wall `[0.3497, 0.3520, 0.3297]`, wood
`[0.3389, 0.2393, 0.1617]`, leaf `[0.0841, 0.1901, 0.1012]`; floor and path
are low-confidence and keep their fitted albedo. The wood and leaf groups
apply to every extension bench and hedge by material identity. Inferred panels
stay form + albedo: no page sample, no double light. A synthetic radiance page
remains a future option. The bay regions are table data; the visible wall is
continuous.

**ContactHedge first shell (2026-12-13).** `HolonForm::ContactHedge` is a 2D
relaxed contact footprint: the field is seeded on the footprint, relaxed with
clamped neighbors, and projected as tapered columns and crown clumps. It emits
no box panel. One 2.7 m extension hedge run replaces the boxed segment:
**177 panels / 818 capsules / 431 spheres**, walk **72.5 m / 1893**, audit
PASS; the silhouette is field-shaped rather than clipped. The field is
currently a uniform footprint + heat + seed phase; observed hedge p-set
positions/colors and full-run overlap are the next seed. The form is generic
data, not a film branch.

**Contact heat is observed, not authored (2026-12-13).**
`PAVILION_CONTACT_HEDGE=auto` computes the mean heat of the registered
clusters on the fitted court hedge (**0.405**) and passes it to the contact
shell. Heat shapes density and crown variation, not the boundary height; the
old per-segment clump row is skipped over the contact run, so no crown floats.
Full 7.2 m side run: 173 panels / 910 capsules / 459 spheres; support
coverage 0.88; walk 72.5 m / 1894, audit PASS. The form takes up to eight
normalized observed p-sets `[u, v, heat, r, g, b]`; this cloud contributes
one hedge p-set (heat 0.482), so the transfer is data-limited. The field uses
its position and colour, not just a scalar; half-stride crowns keep the sphere
budget.

**Contact edge coverage (measured 2026-12-13).** The contact field now takes
up to eight normalized observed hedge p-sets; both court sides contribute
(the right set is mirrored into the left run), giving **8 p-sets** at heat
**0.417**. Full 7.2 m run: 173 panels / 890 capsules / 499 spheres; support
coverage 0.88; walk 72.5 m / 1894, audit PASS. The presentation metric
`scripts/hedge_edge.py` measures contact **0.860** edge coverage, **0.936**
mean vertical continuity, **29.6 px** top variation across four angles; the
box control is **1.000 / 0.999 / 28.3 px**. The field body is continuous, but
the top still has gaps: the field shell is not yet better than the box in edge
continuity. Top fill is the next constraint.

**Top fill is a primitive boundary, not a seed problem (2026-12-13).** Four
top fills were measured on the full contact run: capsule patches **0.846**
edge coverage, free leaf cards **0.860**, a continuous top rail **0.860**, and
reduced top-height variation **0.815**. The best remains **0.860**; the box is
1.000. The gaps are the crown-primitive top boundary, not material or p-set
data. Closing them without flattening the field needs a continuous
ribbon/surfel top — a new visible primitive — rather than more spheres/cards.
The contact body stays continuous and field-shaped; the top is the measured
tradeoff.

**Field top accepted at 0.860 (2026-12-13).** A back ribbon was the last fill:
**0.858** edge coverage, no better than the field top. The remaining top gaps
are crown shading/facets, not open sky; a ribbon behind the crowns cannot
close a shading discontinuity. The contact hedge is therefore accepted at
**0.860** edge coverage (box 1.000) as the field-top tradeoff: the body is
field-shaped and continuous, the top remains primitive. A smooth ribbon/surfel
surface would be a new renderer primitive, not another layout tweak. Next is
posts/M4, not more crown primitives.

**Motor posts and M5 candidate (2026-12-13).** One helper, `push_line_post`,
emits a `Line3` carried by a `Pga3` translator for the fitted pavilion and every
generated court; material and provenance do not drift. The extension pergola
is now the same motor, phase-shifted half a bay in the second court
(`extension_courts_are_phase_shifted_on_the_motor`). Scene: 173 panels / 875
capsules / 499 spheres; walk 72.5 m / 1905, audit PASS; suites 105/328/224.
`out/1125_seed_extension_posts.mp4` is the M5 candidate: 31.75 s, 720p,
24 fps, AV1/AAC, exact observed page, 0.75 s dissolve, no pulse. The siding
periodic plane p-set motor and the P5 human retell remain open.

**Siding plane leaves (2026-12-13).** The wall face is a `Plane3` relation; the
bay motor carries it, and a z-periodic phase modulates each lap board's depth
and height. `siding_laps_are_periodic_plane_leaves` pins the varying offsets.
Scene: 413 panels / 875 capsules / 499 spheres; walk 72.5 m / 1905, audit
PASS; suites 105/328/225. `out/1126_seed_extension_siding.mp4` is the M5
candidate: 31.75 s, 720p, 24 fps, AV1/AAC, exact observed page, 0.75 s
dissolve, no pulse. The P5 human retell is the only remaining gate.

**P5 retell fail and rejected source crossfade (2026-12-13).** The viewer
reports 1126 reads as an old game, only loosely like the film, and the place
is not recognizable. The Rheo pair review names the missing film landmarks:
heavy log pillars, the Thoreau beam, benches, the lake and signage; the
inferred court also has flat foliage and lighting. A source-clip → generated
crossfade (1127) ghosted the lake/building into the pergola and is rejected.
The next pass is material, not presentation: per-texel OBSV pages with scene
occlusion and the observed-radiance face (the shader already checks
`appearance.a > 0.5`), plus lake/terrace/pillar/bench landmarks and a foliage/
lighting pass. 1126/1127 are prototypes, not the public artifact.

**Lakeside site relation and panel reflectance pages (2026-12-13).** The
generated extension is one site relation, not a prop list: `water_side` opens
the courts on one side, and the same relation yields the quay, rail, water,
far bank, autumn garden, glazed lodge wall, gate plaque and wayfinding shape.
The canopy is a solar-panel truss with crossed diagonals; the lodge wall is
tan siding with a window band and a cream door.

The room texture atlas was empty for fitted panels: `textures` on with no panel
page sampled the empty tile and drew white seam grids. Every fitted panel now
carries a one-texel albedo page (alpha 0, `fitted-albedo-page`), and the
generated scene turns `textures` on. That removes the empty-tile seams and
activates the structural light/shadow path: the canopy, posts and rail cast on
the terrace. This is a general scene rule, not a film branch. It is not a
substitute for true per-texel OBSV pages: the first 16x16/32x32 bake produced
projection streaks and needs calibrated panel-local UVs before it ships.

Measured lakeside scene: **635 panels / 889 capsules / 397 spheres**, 22,028
regions; walk **63.5 m / 7,287 walkable**, clearance 0.25 m, audit **PASS**;
suites **105 / 328 / 225** + integration. `out/1129_lit_loggia.mp4` is the
current candidate: **30.04 s**, 1280x720, 24 fps, AV1/AAC, film 0–10 s then
the generated loggia with the source ambience. The Rheo video review still
finds the cut does not read as the same place: the generated half loses
texture, lighting and geometry. 1129 is a prototype until the P5 retell and a
real texture/lighting pass.

**Observed field first (2026-12-13).** The unique high-quality path is the
registered density field with footage radiance reprojection, not a low-poly
inferred room. `981_pipeline_filmrun` carries the 16 film pages; a 64x64 frame
match places its first registered pose at film time **2.067 s** (MAE 5.75
against 11.6 for the next frame). `out/1132_observed_world.mp4` cuts from film
0–2.07 s into the field at that pose; the seam pair shows the same Thoreau
sign, posts, bench and path. The field then moves along the registered path to
x=1.509 for 12 s and stays photoreal. At x=1.975 the right edge smears into a
stretched wall/bench; x=2.5 breaks. Novel-pose radiance fill is the next law,
not a longer hold.

**Panel page mapping (2026-12-13).** The room panel page is upright and
single-scaled: a 2x2 red/green/blue/yellow page lands in the correct quadrants.
The exporter had set `textures: true` and then overwritten it with `false`; that
was the flat inferred half. With `textures` on, every fitted panel carries a
one-texel albedo page (alpha 0), which removes empty-atlas white seams and
activates the structural shade. Per-texel observed-radiance pages bake through
the same mapping; the source ground page is smooth concrete, so it does not by
itself add the film's detail. The inferred half still needs the observed p-sets
and a hybrid seam.

**1132 cut.** 26.08 s, 1280x720, 24 fps, AV1/AAC, 22.4 MB: film 0–2.07 s,
observed field 12 s, inferred loggia 12 s. The field→inferred seam at 14.07 s
is a hard spatial cut and the inferred half is visibly lower quality. Measured
inferred scene: 635 panels / 889 capsules / 397 spheres, 22,028 regions; walk
63.5 m / 7,287 walkable, audit PASS; suites 105 / 328 / 225. The P5 retell is
pending; 1132 is the current candidate, not a public artifact.

**Hybrid seam is one support, not a scene merge (2026-12-13).** Bringing the
inferred extension into the observed 981 frame by transforming its scene
panels/capsules/spheres and widening the room does not composite: beyond the
density grid the carrier returns beige fills, and the inferred panels are not
visible. Two carriers are two supports. The lawful next step is to transform
the inferred holon into the observed frame and voxelize its cells into the
same density/support grid the march reads. A 32x32 observed wall page transfers
to the matched inferred lodge wall, but at the viewing angle it is a smooth
mean; the inferred half's limit is geometry, not the page. `out/1132` remains
the observed-field cut; the inferred loggia is a labelled extension.

**Registered path is the calibration standard (2026-12-13).** A 12 s move
through the exact OBSV poses 0–5 (x/y/z/yaw/pitch from the bundle) measures
**MAE 0.0064** against held-out page 0006 at view 5, with **0.0%** of pixels
over 0.10. The same move at a fixed eye height measured 0.169; the off-path
camera, not the field, was the error. `out/1133_exact_field.mp4` is the cut:
26.08 s, 1280x720, 24 fps, AV1/AAC, 20.6 MB, film 0–2.07 s, exact observed path
12 s, inferred loggia 12 s. The field→inferred seam remains a hard cut; the
inferred half is the open quality gap.

**One-support hybrid (2026-12-13).** `scripts/hybrid_density.py` turns the
observed `DDENS2` grid and the inferred scene into one carrier: parse dims/lo/
voxel/gain and the rgb+mu cells, extend the grid, clear the observed cells
past the photoreal registered path, transform the inferred forms into the
observed frame (x=-z+shift, y=y+1.33, z=x), stamp them with w=1/voxel, bake
23,230 of 29,490 cells from four lit inferred reference views, and write one
DDENS2 section. The rerun is byte-identical. A 2 s camera move across the seam
is continuous with no cut or empty gap (Rheo video); the first defect is cell
melting and blocky texture. This is a diagnostic, not a public artifact: the
next law is density seam inpainting/blending and higher-resolution radiance.
`out/1133_exact_field.mp4` remains the observed-field cut.

**Mesh carrier is the clean recorded path (2026-12-13).** The headless density
carrier at the 3 s observed pose ghosted the beam text and bench legs: the
density's two depth layers and the witness projection disagreed. The window
path was clean because it uses the mesh carrier (314,842 tris) with the GPU
witness mesh. `RHEO_NO_DENSITY=1` selects the same mesh carrier in the headless
record; `out/1134_mesh_field.mp4` is the corrected cut. The density carrier is
kept for the one-support diagnostic, not for the public observed segment.

**Provenance is labelled in the review cut (2026-12-13).** The observed field
is near-identical to the source at a registered pose, so an unlabelled cut
cannot distinguish engine output from `film-run.mp4`. `out/1135_provenance_cut.mp4`
marks the source film, the Dzog observed field, and the inferred extension,
and inserts a same-pose A/B card at the handoff. The film is 0–2.07 s; the
field is engine output at the registered 981 poses; the inferred loggia is
generated, not observed.

**Panel transmission does not select the water boundary (2026-12-13).** A
lake panel with `transmission=1.0`, `ior=1.333`, absorption and roughness is
parsed by the scene loader but the rendered lake remains a flat plane. The
static panel carries its material index in `hit.tex`, not a synthetic slot, so
the glass/water boundary path is not selected. A real lake needs a dedicated
water section or the sphere/glass path, not a painted panel.

**720p is the presentation format (2026-12-13).** Per the user directive, all
video work stays at 1280x720. 1080p rendering is stopped; the observed 981
pages remain 1920x1080 evidence, but the cut is 720p.

**A sphere cap is not a lake (2026-12-13).** A 40 m transmissive sphere with
its cap at the lake surface, a dark bed, and the far bank restored still reads
as a pale flat void at grazing angles; the glass path reflects the sky and does
not give the water a body. Combined with the panel-transmission negative, the
next water law is a dedicated water section/level, not a painted panel and not
a sphere. Until then the lake is a labelled background, not a solved boundary.

**Lake boundary solved through the panel medium (2026-12-14).** The
panel-transmission negative is resolved: a transmissive material carries **no
observed page sample**, so its panel projects to a synthetic slot;
`apply_synthetic` marks the observed triangles glass and `watery` (pattern 5)
applies the water boundary normal, and the `observed_glass` secondary refracts
through the medium. The lake has a sand bed receiver 1.96 m below the surface.
The ripples are two equal orthogonal sinusoids with a low-frequency phase warp
at **0.25 m / 4.0 rad/m** and sun gain **0.8**; the chart is **128x128** with a
**0.25 m** receiver Jacobian, peak **8.12**, mean **1.16**. The grazing still
reads as a caustic to the image reviewer ("stylized white/gold streaks on the
water surface"). The top-down is now an irregular bright-cell/dark-knot web
(a flat-bed control is pixel-identical), but the reviewer still reads it as a
liquid/metallic surface rather than a caustic; the visual web is present and
the advisory semantic read is the remaining gate.
`out/1150_lake_boundary.mp4`, `out/1151_lake_caustic.mp4`.

**Source-accurate film-lake bed/stone check (2026-12-14).** On the real
pavilion lake (`out/1150`, `out/1151`), not the synthetic Q2 fixture, the
pavilion quay/terrace is **not exposure-clipped**: the 1150 bottom luma is
**0.878** (p99 **0.885**, max **0.889**) and the grazing bottom is **0.875**
(p99 **0.881**, max **0.881**), both **0% >= 0.99**. The top-down pavilion
stone reads luma **0.669** (p99 **0.880**). The top-down gold bed/caustic
region is warm **[0.478, 0.436, 0.312]**, luma **0.408**, std **0.162**; the
bed is under the dielectric. The reviewer still reads the top-down as a
**surface reflection/liquid-metallic ribbons** and the grazing water as an
opaque repeating plane with no visible lakebed; the stone is flat and
frame-cropped but not clipped. The synthetic Q2 stone was **0.962** luma with
p99 **0.983** and is refused as source evidence. A no-water control at the same
pose removes the water panel and leaves the gold sand bed (mean
**[0.555, 0.476, 0.288]**, luma **0.440**, std **0.115** vs the water top
**0.481 / 0.427 / 0.293**, luma **0.401**, std **0.162**); physical bed
transparency passes, while the water surface's advisory semantic read and the
top-down caustic web stay open. This is a template-lake boundary diagnostic,
not the seed-driven free-roam world.

**Observed mesh twitch is a surface pop, not the camera (2026-12-13).** A
96-frame field move measured frame differences mean **4.38**, max **17.05** at
frames 6/26/46/63/84. The period matches the **0.14 m** observed surface voxel;
witness-count and coverage controls were identical, so the camera and witness
selection are not the cause. A 5-frame temporal mix reduces the field to mean
**2.02**, max **4.74**; the inferred half gets a 3-frame mix. The root fix is
the depth-field primary surface in the headless record, not a temporal filter.
`out/1136_smooth_provenance.mp4` is the labelled 720p candidate: source film,
observed field, inferred extension, same-pose A/B.

**9 s observed-field stutter and 1137 (2026-12-13).** 1136's 5-frame mix still
left a field pop at ~9 s (7-11 s frame-diff max **4.65**, mean 1.58). A
13-frame Gaussian mix cuts it to max **2.03**, mean **1.18**; the inferred half
gets a 5-frame mix. `out/1137_stable_provenance.mp4` is the labelled 720p
candidate. The root remains the **0.14 m observed surface pop**; a temporal
filter is a stopgap, not the depth-field primary surface.

**Dedicated Q2 water level blocked on render time (2026-12-13).** A water-shore
Q2 level with a `watery` material, bed, quay and far bank compiled, but the
720p level/caustic render did not produce a frame within five minutes and was
stopped. The water boundary remains open; the next pass is a performance/debug
of the level renderer, not another painted panel or sphere.

**Q2 water-level timeout was the dense renderer (2026-12-13; re-checked
2026-12-14).** The dedicated water-shore Q2 level produced stage timings:
`LevelAdapter` 14–24 ms, device 180 ms, then `RoomRenderer::new` hung past five
minutes at 18 GB RSS. The product `RoomRenderer::new_sparse` builds the same
fixture in **368 ms** and renders a **1280x720 first frame in 381.8 ms** with
the 128x128 chart / 0.8 gain / 0.25 m Jacobian (`out/1152_q2_shore.png`; the
old 66.5 ms was the 64 chart). The water is still an **opaque blue plane**; the
caustic chart exists on the bed but is hidden. The Q2 material-pool bug is the
`LevelAdapter` constructor: it left `synthetic_materials` empty, so the water
never entered the pool (`probe synthetic 0`, water `normal.w 1`, `p2 -1`). The
fixture's zero UVs were also fixed, but they were not the hang. Filling the pool
(`probe 4`; water `normal.w -2`, `medium 1.0`, `pattern 5`) makes the
**synthetic water appearance** hang; the glass marker is not the cause (`p2 -1`
still hangs). UVs, micro-form, material slot and options are ruled out. The safe
default keeps the table empty; the opaque fixture renders **381.9 ms first /
1.0 ms steady**. The 2-triangle comparison found the path: with the pool
populated and the pattern-5 water, the FieldComplex water
(`from_scene_sections`/`new_with_lod_window_and_support` + `apply_synthetic`)
is `p0 1 / p2 -2 / normal -4 / medium 1.0 / pattern 5` and works; the direct
`LevelAdapter::new` water (`p0 1 / p2 -2 / normal -3 / medium 1.0 / pattern
5`) hangs. UVs, corner normals, page and lightmap fields match; the difference
is the constructor/page-GI-support/apply_synthetic path. The Q2 water/bed/bank/stone panels run as a bundle through **`rheo-play`**
(the field/player path): `out/1153_q2_shore_field.png` (window),
`out/1154_q2_shore_headless.png` (headless), `out/1155_q2_shore_field.mp4` (2 s,
720p AV1/AAC). Rheo image: the water is **transparent/refractive with a
caustic/ripple pattern**, not an opaque plane. The steady cost is
`(3891 - 1894)/59` = **33.85 ms/frame** at 720p. The stone foreground is
overexposed. This is a **diagnostic fixture, not a Q2 reconstruction**: every
panel is `sample: null` / inferred, and the run disables observed
field/witness/depth. The Q2 source `q2_panel.mp4` is a corridor with no
water/bed, and the Q2 demo pak is absent; the direct `LevelAdapter` BSP path
also remains opaque/hangs. The source-accurate transmissive water is the film
lake (`out/1150`, `out/1151`). The full Q2 level port is blocked until the Q2
source or pak is restored.

**Remove the image insert; source + inferred cut (2026-12-13).** The 1136 A/B
image card at 2 s and the 12 s moving observed-field segment were the artifact
sources: the exact OBSV path bobs in y (1.510→1.434→1.469→1.407→1.383) and
turns 7°, while off-path projections smear. `out/1140_source_inferred.mp4`
removes both: source film 0–10 s then the labelled inferred extension 12 s,
720p, 22 s. The observed field remains a QA still; a moving field cut needs the
depth-field primary surface, not another filter.

**Depth-field primary surface is a renderer port, not a filter (2026-12-13).**
The headless `project_field_observed` samples the footage's radiance at the
mesh/density hit; the visibility surface remains the 0.14 m mesh, so the hit
step survives. `RHEO_FADE=1` (the sub-voxel boundary blend) measured **worse**
raw: frame-diff max **9.73** against 4.65 without it. The clean depth-field
surface is the window's GPU witness pass (`play_window`), which solves the
output ray against the view depth; it must be ported to the headless record.
Temporal mixes are a stopgap. `out/1140_source_inferred.mp4` removes the image
insert and the moving-field segment until that port lands.

**Headless witness port is not a projector skip (2026-12-13).** The headless
player uploads witness views, then `project_field_observed` overwrites the
render with mesh/density-hit radiance. Skipping that projector
(`RHEO_NO_DENSE_APPEARANCE=1`) measured **max 15.65, mean 5.35** over the 4–12 s
window, worse than the projected 4.65/1.58: the window's GPU witness depth pass
is not invoked by the headless render. The port is an explicit witness
render-pass call in `play.rs`, not a flag skip. `out/1140_source_inferred.mp4`
remains the clean cut without the moving-field segment.

**The headless witness pass is present; the depth surface is missing
(2026-12-13).** `play.rs` uploads witness views at 9242 and sets witness slots
at 10117 before `render` at 10166. Skipping the CPU projector
(`RHEO_NO_DENSE_APPEARANCE=1`) leaves the witness-only render, which measured
worse: max 15.65/mean 5.35 over 4–12 s against 4.65/1.58 projected. The witness
pass colours the mesh; it does not replace the mesh geometry. The missing law
is a true depth-surface geometry pass in `RoomRenderer`, not a missing upload,
slot call, or projector skip.

**Forward synth is not the depth-field visibility pass (2026-12-13).**
`RHEO_FORWARD_SYNTH=1` measures mean **7.66**, max **15.86** over the 4–12 s
window, worse than the CPU projector's 1.58/4.65. Witness-only is 5.35/15.65.
Both existing passes colour or warp the mesh; neither replaces the visibility
hit. The missing law is a per-pixel depth-field intersection pass in
`RoomRenderer` writing hit/depth/provenance before shading. `out/1140` remains
the clean cut; P5 retell pending.

**Observed-depth primary pass lands; the surfel reprojector owned the image
(2026-12-13).** `RoomRenderer`'s primary ray now solves the nearest recorded
views' measured range images (march, axis-distance step, bisect the
front-to-back crossing), writes that crossing as the hit/t/page-sentinel before
shading, and samples the crossing point's own radiance from a fixed 8-slot pool
weighted by an unstructured-lumigraph compact support: the weight's radius is
the next slot's own distance, so a view entering or leaving the pool carries
exactly zero weight and no slot swap reaches a pixel. The pass is the
visibility answer: no mesh or density hit is consulted where a measured depth
crosses the ray. The previous measurements were not the renderer at all: the
legacy `reproject_observed` surfel warp ran after `render()` and painted over
it. Gated while the pass is armed, 640x360, no temporal mix: the 0–4 s move
measures **3.09 mean / 5.84 max**, the 4–12 s move **2.26 / 4.06** (the final
exact-pose frame is the idempotence blit, excluded), against **5.75 / 17.73**
for the CPU projector at the density hit and **3.59 / 6.80** for the fused mesh
+ witness. The quoted 1.58/4.65 is the 5-frame temporal-mix figure; no raw path
reproduces it. The residual mean is the per-view depth bias, which is the next
calibration (per-view gauge), not a support discontinuity: the fixed-view
control (3.22/3.46) bounds the motion floor.

**P5 retell fails on 1140 (2026-12-13).** At the 10 s cut the viewer sees the
film become a low-grade representation with only small similarities to the
source; the inferred loggia is not the same place. 1140 is not public. The
failure is the inferred extension, not the cut: another edit variant, the
depth-field pass, or temporal filtering cannot make a generic loggia into the
film's pavilion. The next block is the inferred world's observed
geometry/materials — heavy logs, glazing, lake, benches, signage — grown from
the observed p-sets. Water and the one-support seam follow that.

**The inferred world lacks the film's lake terrace (2026-12-13).** The P5 retell
fails because the cut does not change quality within one place; it changes
place. The film's last frame is a lake terrace: grass bank, curved concrete
path, stone retaining wall, outdoor tables, wide glazed lodge, bare trees,
autumn hills. The inferred lake side is an empty quay with a rail, flat water
and a fragment of canopy. No cut variant, depth pass or temporal filter can
supply those landmarks. The next block is the terrace/lodge geometry and
observed material p-sets, then the cut can start there.

**Film → open terrace-bay cut (2026-12-13).** `terrace_bay` is in the Rust
family and the pack: 650 panels/918 capsules/397 spheres, 28,350 regions, walk
77.5 m/9,307, audit PASS; the bay paving is raised 1.2 cm over the base ground.
`out/1142_film_terrace_bay.mp4` cuts source film 0–24.7 s into a 7 s open-bay
move: 31.64 s, 720p, AV1/AAC, labels only. The film's last frame (lake terrace)
and the bay share the layout: lake/grass left, open paving, heavy posts, tables,
glazing right. The bay remains low-poly; P5 retell pending.

**Unified grade-0 + grade-1 directional field resolve (2026-12-21, Steps 1–4).** Rather than adding a separate per-pixel shadow-ray loop or standalone AO pass (dual lighting), `gi_cascade.wgsl` (`gi_cascade` and `gi_cascade_sparse`) writes the full-luminance Eddington/Poynting flux vector `J` (`|J| / E ∈ [0, 1]`, scale-invariant under uniform emission scaling) into `moment_storage`. When `gi_moment = true` (`camera.moment_params.x > 0.5`), `ambient_field()` (`room.wgsl`) blends near/far trilinear fluence `E`, hardware-filtered trilinear flux `J` (`gi_moment_at`, binding 55 `Rgba8Unorm` `filterable: true`), and `∇E` of the same GI volume, modulates indirect bounce by tight 2-tap `aperture_trilinear()` contact openness (`0.12–0.28 m` on `gi_aperture_tex`), and **additively superposes** the top 1–2 dominant emitters tested via early-out `trace_observed_any()` (`stack[16]`, stops on first opaque blocker, `0.50 m` lantern-cage clearance, secondary ray smoothly faded) against the exact same `ObservedTri` BVH — yielding crisp real cast shadows from spheres, pedestals, crates, lanterns, doors, and falling bricks with zero contour discs and zero separate AO pass. `room.rs:stamp_dynamic_aperture_sub()` rasterises all opaque non-emissive `DynamicPiece` triangles and solid capsules into `gi_aperture`. Reflections and refractions share one non-recursive dielectric optics path (`match_glass_lens`, `shade_glass_lens_color` with deeper Beer-Lambert emerald absorption + subtle diffuse volume scatter, and derivative-free `fast_opaque_color`). `RoomOptions::default().gi_moment` stays `false` so certified headless gates stay bit-identical (`--fixture` `3.55/3.55 ms delta 0.75 parity 0 px chroma 0`). Interactive 1920×1080 runs at **21.8 FPS** (`render = 17.0 ms`; 12-ray BVH hemisphere AO was measured at `2.2 FPS / 386 ms` and rejected). Remaining refinement: split `room.wgsl` into smaller entry-point modules for fast cold NVIDIA JIT compiles.

**Enfold / Unfold lifecycle law for level geometry and destruction (2026-12-21, P1.1).** Every surface, door, prop, wall, and medium in a world shares one lifecycle on `HolonComplex` — no separate static vs. dynamic object engines or pre-cut "destructible" patches:
- **Enfolded (rest / idle):** geometry lives in static `HolonRegion` / `Panel` pages (or compact procedural/template seeds) paying zero CPU integration, zero dynamic upload, and zero physics cost.
- **Unfolded (active):** interaction, impulse, or a `FieldSupport` column wake-up transitions only the affected region/object into active motion (rigid `[pos, quat]` transform slot, `Shell` membrane, or closed-form wave seed) while preserving the **exact same `hit.synth` material slot and rest-space coordinate**.
- **Re-enfolded (settled):** once velocity, angular velocity, and pending waves settle below threshold, the object stamps its new pose/aperture back into `HolonComplex` / `FieldSupport` (updating shadows, GI, sightlines, and `destruction.rs` room acoustics together) and records a compact residual delta in `ResidualStore` so it persists across streaming and can unfold again on future contact. Re-enfoldment is amortized so settling never hitches the frame.
- **Zero-seam invariant (`corner0.w = 2.0`, P1.2):** `ObservedTriangle::corner_normals` encodes rest-space vertex positions when `corner0.w == 2.0` (`0.0` = flat face normal, `1.0` = smoothed per-corner normals). `evaluate_micro_surface` evaluates `material_pattern_color()` at interpolated `(p_rest, n_rest)` while keeping world `(p, n)` for lighting and shadows — guaranteeing **0 px** wake-up seam and zero texture swimming as doors swing or chunks tumble.

**Implicate fracture wave & running-bond 3D masonry holons (2026-12-21).** To break masonry realistically without a rigid-body engine or brick-brick contact solver, `crates/dzog-play/src/demo3d/masonry.rs` (`MasonryBay`) models a breachable wall section as a running-bond lattice of quantized 3D rectangular brick prisms matched to the shader's `BRICK_PITCH = 0.44` courses (`0.44 × 0.22 × 0.22 m` with `8 mm` shadowed mortar joints). A cannonball impact seeds one expanding anisotropic scalar wave `Φ(p, t)` along the mortar bed joints: while passing, `tri.albedo.w` carries a brief amber active-information glow on the wave front; on arrival, core bricks cleave into half-bricks and unfold into `Free` holons carrying shot momentum plus `∇Φ` and pure bivector torque `ω = κ(r × v̂)`. Free bricks resolve analytically against the single room floor (`y = 0`) with bounce, friction, and broad-face flattening, emitting one compact `DynamicPiece` (`normal.w = -1.0`) plus fine falling mortar-grit capsules. No brick-brick broadphase or constraint solver exists; every brick reads the one projected wave.

**Lazy whole-level region carving (2026-12-21, P2.1).** The hard-coded `MasonryBay` bay cutout is retired. `MasonryBay::new()` starts fully Enfolded (`0` bricks, `0` carved regions, `is_empty()`), and `room_scene()` leaves every original static wall panel and portal untouched before impact (pre-impact panels/portals identical to a non-carver baseline → 0 px). On projectile crossing of **any** carvable static wall face (`carvable_walls()`: dividing brick panels, side-room plain wall, left/right/front room-shell walls), `find_wall()` resolves the hit `(u, v)` and `ensure_region()` lazily unfolds a local running-bond patch (~3.5 × 2.9 m) snapped to the world brick grid so rest-anchored bricks (`corner0.w == 2.0`, per-style synthetic material slot for interior brick/shell brick/plain stone) blend seamlessly with the surrounding wall. Static `Panel`s are subtracted locally by `carve_static_panels()` (splitting into flush sub-panels around the hole) and room-shell faces are cut by lazily added `shell_portals()` portals; the shared `FieldSupport` opens only around the carved aperture so light and player traversal pass through the breach. Player collision (`Scene::move_player`) shares the same data: intact `static_wall_solids()` minus carved regions plus still-`Bound` bricks (`push_out_bound`), closed `ArticulatedDoor`, capsule posts, and live `GrandHall` props.

**Closed-form GPU fracture-wave debris (2026-12-21, P2.2).** `crates/rheo-dzog-render/src/fracture_wave.wgsl` evaluates every shard's `(pos, quat)` in closed form from a compact 64-byte `WaveSeedGpu` (`origin, direction, energy, material, t0, seed, wall plane`), clock time, and static 64-byte `ShardTemplateGpu` (`rest box, half extents, material/seed/wave index, law index, albedo`) — no per-shard CPU integration loop feeds the renderer. Two compute passes run per active frame: `expand_fracture_shards` writes 12 `ObservedTri` records per box directly into the dynamic triangle arena with rest-anchored corner positions (`corner0.w = 2.0`) and active-info wave glow; `refit_fracture_leaves` + per-level `refit_fracture_level` refit tight node bounds over a balanced BVH of 1-shard leaves. Analytic flight includes exponential horizontal drag, one closed-form floor landing, and quaternion settle; bound shards remain at their rest transform. `PreparedFrame::gpu_fracture` carries the section; `RoomRenderer::update_gpu_fracture()` uploads static buffers on generation change and registers one dynamic page root. `--fracture-bench` measures 1920×1080 at **100 / 2,000 / 8,000 shards = 30.8 / 23.8 / 9.9 FPS** (1.2k / 24k / 96k dynamic ray-traced triangles).

**Multi-material cleavage law (2026-12-21, P2.3).** `FractureLawGpu::from_material(&MaterialSection)` projects one 64-byte cleavage law from the shared material boundary record (form kind/pattern, metallic, transmission, anisotropy) with no material-identity branch in the shader. Seven laws: brick/stone (`BRICK`/`TILE`: running-bond radial anisotropy, threshold `0.94 + 0.34 j`, cleaved half-bricks), concrete (`CONCRETE`: jagged corner jitter `0.28`, radial chunks + spall cone), wood (`WOOD`: grain-aligned splinters `shape.x = 1.55 + 0.35·aniso`, `shape.y = 0.55 − 0.15·aniso`, low forward), drywall/plaster (plain pattern: low-energy punch-through threshold `0.50 + 0.16 j`, small chalk-flake shards, low gravity, high drag), fabric (`WEAVE`/cloth pattern: low gravity, high drag membrane), metal (`metallic > 0.5`/corrugated: low forward flight, high torque petals), and glass (`transmission > 0`: thin shards, low forward, caustic flash emission `0.28 e^{-2.5t}`). `fracture_wave.wgsl` binds the law table (`GpuFractureSection::laws`, indexed by `ShardTemplateGpu.params.w`) and applies radial wave weights, wave-speed/gravity/drag/spin scales, corner-jittered shape scaling, and flash emission to released shards; bound shards stay at their rest box and its tight AABB. `MasonryBay` stores a `CleavageLaws` table derived from the five canonical wall styles (`wall_section(WallStyle)`: brick, shell brick, plain plaster, corrugated metal, glass; `Scene::enable_showcase`), copies the law onto every `BrickHolon`, and `strike`/`step`/`gpu_fracture` read the same fields for CPU scheduling, velocities, drag, gravity, and emission — one law drives CPU lifecycle and GPU rendering. Plain walls map to low-energy punch-through (10 scheduled bricks vs 30 on brick walls).

**Verified:** `fracture_law_is_classified_data_driven_from_material_section`, `gpu_fracture_applies_material_cleavage_laws` (wood/brick/glass mean vertex radius ordering and glass flash), `masonry_cleavage_law_is_shared_by_cpu_schedule_and_gpu_templates`, `fracture_wave::tests` 4/4, `demo3d::*` 33/33; `--fracture-bench` 1920×1080 = **30.4 / 22.3 / 10.2 FPS** at 100 / 2,000 / 8,000 shards; `--showcase-shot` refreshed `out/1422_demo3d_wall_breach.png`.

**Fresh-cut interior material law & O(1) volumetric dust (2026-12-21, P2.4).** Fracture triangles carry one exterior vs. fresh-cut bit in the existing rest-anchored `corner0.w` channel: `2.0` = rest-anchored exterior (the two wall-facing box faces), `3.0` = rest-anchored fresh cut (the four lateral faces emitted by `fracture_wave.wgsl` from the wall plane). `room.wgsl` sets `Hit.fresh_cut` from `corner0.w == 3.0` and switches synthetic shading from `material_pattern_color()` to `fresh_cut_color()` projected from the same `SynthMaterial` record: raw clay with pores and grog for brick/tile, exposed aggregate for concrete, grain-aligned fiber for wood, pale gypsum chalk for plaster/stone, shear-bright brushed metal, conchoidal frost for glass, loose threads for weave; rest-space `p` keeps the cut anchored as shards tumble. `observed_glass()` returns early on `Hit.fresh_cut`, so glass fracture faces use the frosted `fresh_cut_color()` while intact dielectric faces keep refraction and absorption. Dust uses one bounded volumetric relation instead of motes: each impact stamps two analytic `DustCloud` plumes (O(1), ring capped at `2 × MAX_SCATTER_PUFFS = 8`; `masonry.dust_capsules()` and the opaque capsule upload are gone), colored by `CleavageLaws::dust_for_style` projected from the wall `MaterialSection` via `masonry_dust_albedo()` (mortar/clay, gypsum chalk, sawdust, aggregate, metal, glass). `Scene::local_scatter_with_dust()` sets `LocalScatter` bounds to the tight AABB union of up to four newest active puffs; `LocalScatter` now carries `ScatterPuff` center/radius/density/albedo uploaded to `CameraField::Dust*` (camera uniform 69 vec4 / 1104 B). `room.wgsl::scatter_update_local()` adds `local_dust_sample()` radial falloff × 3-D value-noise density scattered through the same `scatter_source_for()` light relation; the zero-puff path is guarded and bit-identical for the fixture. When dust expires, the authored local chart returns.

**Verified:** `fracture_wave::tests` 4/4 (per-face fresh-cut bit assertion), `demo3d::*` **35/35** (`masonry_dust_is_bounded_volumetric_puffs_with_material_colors`, `fracture_dust_publishes_tight_local_scatter_volume`), `renderer_constants` 4/4 (camera layout 69 fields / 1104 B), `--fixture` parity/base/stream/leave-return **0 px / 0 chroma 0**, `--fracture-bench` 1920×1080 = **29.9 / 22.5 / 10.4 FPS**, `--showcase-shot` refreshed `out/1422_demo3d_wall_breach.png` showing raw-clay fresh-cut edges and volumetric mortar dust.

**Structural support collapse (2026-12-21, P2.5).** `MasonryBay` now carries a coarse running-bond support lattice per carved region rather than treating every bound brick as permanently held. Each `BrickHolon` records its `(grid_col, grid_row)`, lattice adjacency (4-neighbour: horizontal ±1, shifted vertical neighbours per running-bond parity), and whether it is a `ground_anchor` (the lowest course of its carved patch, resting on floor or intact wall ledge); `ground_anchors()` exposes the anchor set. Whenever a brick releases from a wave, `detach_unsupported()` flood-fills from the remaining bound anchors; every bound brick disconnected from all anchors detaches and is scheduled down the cascade (`cascade_scheduled`, staggered `delay = 0.02 + 0.16·height + 0.04·j`, falling/outward impulse, tumbling torque, ~62% cleaving into half-bricks on release, one bounded dust cloud at the span centroid). Only the wave that schedules a brick owns its `wave_index`. GPU collapse mode: `ShardTemplateGpu.half.w` carries the wall plane (0=Z, 1=X) and `albedo.w` carries the collapse release clock + 1 (0 = wave-driven); `fracture_wave.wgsl` checks the collapse clock before wave release and evaluates a closed-form fall/tumble/floor-settle pose from rest, while wave-driven shards stay bound until their wave front arrives. `gpu_generation` bumps on cascade release so the shard buffer re-uploads with the release clock; renderer activity stays live for 2.6 s past the last cascade.

**Verified:** `structural_support_flood_fill_detaches_upper_span_after_cut` (narrow-threshold horizontal slit across a 3.52 m patch detaches the upper span, bottom anchors remain seated, cascade shards fall, GPU carries the release clock), `gpu_fracture_collapse_mode_falls_after_release_clock`, `fracture_wave::tests` **5/5**, `demo3d::*` **36/36**, `--fixture` parity/base/stream/leave-return **0 px / 0 chroma 0**, `--showcase-shot` refreshed.

**Bounded sedimentation & re-unfolding rubble (2026-12-21, P2.6).** `MasonryBay` bounds dynamic debris and re-enfolds settled bricks: `MAX_ACTIVE_DEBRIS = 256` limits live Free+Settled occupancy (settled bricks re-enfold immediately once no Free bricks remain or above the cap), and `ResidualStore` (capacity `MAX_RESIDUAL_RUBBLE = 384`) keeps compact `RubbleRecord { template_id, pose, rest_p, material_id }` entries referencing `RubbleTemplate` (half extents, style, cleavage law, wall plane, lattice cell, seed, albedo). Re-enfolding removes the brick from active GPU shards, stores its compact record, and regenerates static `Panel`s (`settled_panels()`) from residual AABBs; CPU settle and GPU settle both snap to the same quantized broad-face yaw so the AABB matches the box exactly. `Scene::sync_masonry_static()` overlays residual AABBs into the static `FieldSupport` (blocked cells) and `HolonComplex` (inferred boundary `HolonRegion`s, restoring prior support/region on eviction or re-unfold and repacking `holon_pack`), and invalidates the complex so settled rubble renders as static GI/shadow-active geometry while player collision stays walkable. Re-contacting settled rubble (`Scene::step` projectile → `MasonryBay::unfold_rubble_at`) removes up to 6 nearest compact residuals, restores active bricks with a scatter impulse + dust plume, and `fracture_wave.wgsl` adds kicked-rubble mode (`albedo.w = -(kick_clock + 1.5)`): launches from the settled rest pose with upward/lateral velocity, tumble, floor settle to quantized yaw, then the next settle re-enfolds again. `--destruction-bench` runs 50 destruction/settle/re-unfold cycles: **#1 157.98 ms (6.3 FPS) vs #50 117.73 ms (8.5 FPS)**, early-5 132.88 ms vs late-5 116.85 ms (ratio 0.88); final active shards 72, residual 57.

**Verified:** `bounded_sedimentation_and_reunfolding_survive_fifty_destructions` (50 cycles, bounded active debris ≤ 256, residual ≤ 384, static panels bounded, compact records finite), `settled_rubble_reenfolds_into_static_holons_and_reunfolds`, `structural_support_flood_fill_detaches_upper_span_after_cut` remains green, `rubble_records_are_compact_and_bounded`, `fracture_wave::tests` **5/5**, `demo3d::*` **38/38**, `--fixture` parity/base/stream/leave-return **0 px / 0 chroma 0**, `--destruction-bench` ratio **0.88**.

**Destructible terrace outbuildings (2026-12-21).** `crates/dzog-play/src/demo3d/outbuildings.rs` adds two independent buildings outside the starting hall on the terrace: the west brick outbuilding (`x ∈ [-8.4, -1.8]`, `z ∈ [27.8, 33.4]`, height 2.8, front doorway) and east plaster outbuilding (`x ∈ [10.2, 16.8]`, `z ∈ [29.2, 34.8]`, height 2.6, front doorway). Each spec generates solid box `Panel`s for walls with real door gaps, a terrain-fitted foundation plinth, overhanging roof, and chimney; a new `Panel.solid` flag renders all six box faces (normal thin sheets still collapse to two faces) and `FieldComplex` preserves solid panels through carving. `wall_specs()` feeds the same `WallStyle::Brick`/`Plain` records into `carvable_walls()` so `MasonryBay` carves them lazily into bricks, dust, collapse, and residual rubble; `WallSpec.portal_cut` keeps shell portals restricted to the starting hall's shell, and `carve_static_panels()` subtracts both Z-plane and X-plane solid panels whose thickness spans the `WallSpec.depth` (thin wall sheets and solid boxes such as the pillar). Showcase projectiles starting beyond the room-bounded `FieldSupport` grid stay aloft instead of embedding at the grid edge, and heavy crossed outbuilding wall faces call `find_wall` → `MasonryBay::strike` through the same external-wall branch; `static_wall_solids` makes the new walls collide with the player. **Verified:** `outbuildings` unit test, `outbuildings_are_rendered_carvable_and_destructible`, `cannonball_breaches_outbuilding_wall_through_scene_step` (cannonball carves front wall, X-plane side wall carves, solid panel cuts verified), `demo3d::*` **41/41**, `--fixture` parity/base/stream/leave-return **0 px / 0 chroma 0**; `--showcase-shot` renders `out/1423_demo3d_outbuildings.png` and `out/1423_demo3d_outbuildings_breach.png`.

**Multi-material terrace targets & Phase 2 showcase (2026-12-21, P2.7).** `crates/dzog-play/src/demo3d/targets.rs` adds three destructible terrace targets built from the same `WallStyle`/`WallSpec`/`Panel` records: a corrugated `Metal` sheet (`metallic 0.90`, `MaterialForm::CORRUGATED`, ductile-petal law), a solid `Glass` pane (`transmission 0.85`, IOR 1.48, dispersive absorption, radial spiderweb shards + caustic flash), and a load-bearing brick pillar (`Brick`, solid 0.66 × 0.66 × 1.9 m box; `WallSpec.depth` spans the box so a low cannonball cut removes all ground anchors and the upper courses cascade). `wall_section(style)` is the single material record for all five wall styles; static panels, settled rubble panels (marked `Panel.solid`), synthetic material slots, and `CleavageLaws` all project from it, so settled metal/glass rubble keeps its material record without minting per-brick slots. `Phase2Director` scripts one deterministic 30 s timeline shared by `--phase2-check` (11 rendered stills + assertions) and `--showcase-video`: cloth arrow rip → wood target splinter → interior brick breach → west outbuilding strip cut/cascade → east plaster punch → metal sheet dent → glass pane shatter → load-bearing pillar collapse → wide re-enfolded overview.

**Verified:** `targets::tests::material_targets_are_closed_carvable_panels_outside_the_hall`, `material_targets_carve_and_pillar_collapses_through_scene_step` (cannonball carves all three targets through `Scene::step`; carrier panels cut; upper pillar courses fall), `demo3d::*` **43/43**, `rheo-dzog-render` **297/297**, `--phase2-check` (`cloth_failed=64 wood_debris=27 wood_pieces=5`, all five wall styles carved, `west_fallen=53 metal_residual=19 glass_residual=40 pillar_residual=28 pillar_fallen=13`, `active_debris=0 residual=384 refolds=5 unfolded=0` at **~31–35 FPS** end frame), `--fixture` parity/base/stream **0 px / 0 chroma 0** (repeat timing jitter only under hot GPU P-state); video `out/1438_demo3d_phase2_destruction_30s.mp4` (720 frames, 1280×720, AV1 Main yuv420p 24 fps + AAC-LC stereo, 6.2 MB, ends `UNFOLDED 0 · REFOLDS 5`).

**Implicate structural coherence field, active-information collapse, and material realism polish (2026-12-22, P2.8).** Whole-building collapse runs through one general field operator (`crates/dzog-play/src/demo3d/structure.rs::StructureField`) with no per-building scripts or hardcoded HP:
- Any cluster of touching solid `Panel`s (excluding wide low plinths) is discretized onto a coarse 3D structural lattice (`CELL = 0.55 m`).
- The implicate coherence amplitude `R(x) ∈ [ε, 1]` relaxes (`24` Jacobi passes) from grounded foundation anchors (`R = 1`) around missing debris voids (`MasonryBay::released_voids()`, `R = ε`) with downward load flow and finite lateral arch transfer (`0.68`).
- Bohm–Hiley active information `Q(x) = -∇²R(x) / max(R(x), ε)` is strictly degree-0 (scale-invariant under `R ↦ c·R`); its peak locates the failing hinge/arch `locus_q`, and the upper/roof guidance field `-∇R` sets `tilt_dir`.
- Compromise uses dimensionless ratios against the intact baseline (`anchor_ratio < 0.72`, `support_ratio < 0.70`, `roof_support < 0.68`, or nonlocal roof-quadrant `corner_support < 0.62`); stressed transitions shed one warning dust puff at `locus_q` (calm damaged buildings still re-enfold to `UNFOLDED 0`). Compromised components unfold all remaining walls, roof slabs (`WallStyle::Roof`), and chimneys through `MasonryBay::collapse_structure()` on the exact same `WaveSeedGpu`/`fracture_wave.wgsl`/`ResidualStore` pipeline, radiating from `locus_q` biased along `tilt_dir`.
- **Non-brick material realism & fracture modes:** `FractureLawGpu.shape.w` selects closed-form GPU fracture mode (`0` brittle masonry, `1` ductile sheet-metal dent with overlapping buckled flaps around a punched core, `2` radial angular glass dagger wedges with cracked rim retained inside a steel frame, `3` compact jagged plaster punch). `room.wgsl` adds derivative-free `corrugated_normal()` (preserved in `evaluate_micro_surface`, `boundary_relief_normal`, and `metal_response` with `corrugated_surface`-tinted `f0` and rivets), opt-in mineral `stucco_surface()` (`form.depth > 0.0`, keeping fixture `PanelKind::Plain` bit-identical), and Fresnel reflection fallback in `observed_glass()` when thin tumbling shards hit TIR or miss exit. `rebuild_settled_panels()` preserves exterior terrace rubble at `floor_for_pos(x, z)` instead of clamping to `ROOM_MIN..ROOM_MAX`, and thin sheet shards (`min(hx, hz) < hy * 0.5`) flatten 90° onto their broad faces at settle.

**Verified:** `active_information_q_is_degree_zero_scale_invariant`, `implicate_field_detects_outbuilding_compromise_and_tilt_direction`, `fracture_wave` **5/5**, `rheo-dzog-render` **297/297**, `demo3d::*` **45/45**, `--phase2-check` (`west_collapsed=true east_collapsed=false west_fallen=31 metal_residual=46 glass_residual=50 pillar_residual=28 pillar_fallen=13 active_debris=0 residual=384 refolds=4 unfolded=0 end_ms=29.71 / 33.7 FPS`), `--fixture` `parity 0 px chroma 0, base 0 px, stream 0 px chroma 0` (repeat timing jitter only under hot GPU P-state); video `out/1439_demo3d_phase2_implicate_destruction_30s.mp4` (720 frames, 1280×720, AV1 Main yuv420p 24 fps + AAC stereo, 30.0 s, 7.0 MB, ends `UNFOLDED 0 · REFOLDS 4`).

**Zero-snap re-enfoldment, single-wall momentum transfer, and live building-collapse showcase (2026-12-22, P2.9).** Closed three defects found in P2.8 visual review:
- **Zero-snap GPU/CPU settle parity:** `MasonryBay::re_enfold_settled()` previously wrote CPU Euler-integrated positions (with bounce/wall clamping) into `RubbleRecord.pose` while `fracture_wave.wgsl` rendered closed-form drag-limited ballistic flight without bounce — causing a visible teleport on re-enfoldment. Added `settled_pose_matching_gpu()` mirroring `fracture_wave.wgsl::shard_pose()` at `t ≥ t_land` across wave, collapse (including height-proportional `-∇R` topple guidance when `wave.params.w < -0.5`), and kicked-rubble modes. Both paths now flatten thin X-plane slabs around Z and Z-plane slabs around X, land at `floor_y + flat_hy`, and keep bent metal flaps (`mode 1, r > 0.42·threshold`) and cracked glass rims (`mode 2, r > 0.72·threshold`) permanently anchored in their steel frames.
- **Single-wall momentum transfer:** `Scene::step()` now drains heavy projectile momentum on crossing/breaching a carvable wall (`Glass` retains `0.65`, solid masonry/metal/plaster stop immediately), so one cannonball breaches only the first wall without piercing a second wall behind it. Un-embedding for showcase shots outside the room-bounded support grid now checks X bounds as well as `+Z`, so side-angle terrace shots never embed in mid-air.
- **Foundation plinth & roof-slab separation:** `structure.rs::is_plinth()` accepts sloped-terrain plinths up to `1.2 m` tall (`form.depth == 0.0`) so `collapse_structure()` never shatters the foundation into white slabs; `WallStyle::Roof` uses `MaterialForm::WOOD` so top/fresh-cut faces shade as dark weathered timber/slate and land on `bmin[1]` (plinth top).
- **Verified:** `settled_pose_matches_gpu_fracture_wave_endpoint`, `cannonball_stops_at_first_solid_wall_and_spares_second_wall`, `fracture_wave` **5/5**, `rheo-dzog-render` **297/297**, `demo3d::*` **47/47**, `--phase2-check` (`05a_west_intact → 05b_west_falling → 05c_west_rubble`, `west_collapsed=true east_collapsed=false west_fallen=87 metal_residual=11 glass_residual=52 pillar_residual=29 pillar_fallen=14 active_debris=0 residual=384 refolds=6 unfolded=0 end_ms=30.10 / 33.2 FPS`), `--fixture` `parity 0 px chroma 0, base 0 px, stream 0 px chroma 0`; video `out/1440_demo3d_phase2_implicate_destruction_34s.mp4` (816 frames, 1280×720, AV1 Main `yuv420p` 24 fps + AAC stereo, 34.0 s, 6.8 MB, ends `UNFOLDED 0 · REFOLDS 6`; full collapse burst verified in `/tmp/opencode/p29_video/collapse_strip.png`).

**Outdoor sun shadows, GPU-settle completion gate, and arrow-wood beat (2026-12-22, P2.10).**
- **Outdoor sunlight shadows on the one `ObservedTri` BVH:** guarded by `camera.moment_params.x > 0.5 && camera.sky_sun.w > 0.5` (leaving `--fixture` bit-identical at `0 px / 0 chroma 0`), `room.wgsl::surface_split_mode()` traces one early-out `trace_observed_any(hit.p + normal * 0.05, sun_dir, 48.0)` ray for terrain (`hit.kind == 8u`, shadow floor `0.18`), and `ambient_field()` lights exterior points outside `room_min..room_max` from the outdoor sky + shadowed sun instead of clamping to the glowing interior hall border. `outdoor_sky()` sun angled to `[0.56, 0.58, 0.59]` for readable diagonal terrace shadows.
- **Settle-completion gate (zero mid-air pop):** `masonry.rs::settled_state_matching_gpu()` returns `(pos, quat, done_elapsed = t_land + 0.36)`; `step()` waits until `gpu_elapsed >= done_elapsed` (with `age > 3.5` fallback) before marking `BrickState::Settled` and re-enfolding. `unfold_rubble_at()` binds kicked rubble to a fresh `WaveSeedGpu` carrying `floor_for_pos(x, z)` instead of hardcoded `wave_index = 0` (`floor_y = 0`), with kicked emission softened `0.42 → 0.14`.
- **Showcase & docs:** left red wood target now takes arrows (`shoot_immediate(false)`) instead of cannonballs; `demo3d.sh` allows headless `--showcase-video`, `--phase2-check`, `--fixture`, and `--bench` runs without `WAYLAND_DISPLAY`/`DISPLAY`; `README.md` documents `./demo3d.sh --showcase-video`, `--phase2-check`, and `DEMO3D_SHOWCASE_*` overrides.
- **Verified:** `rheo-dzog-render` **297/297**, `demo3d::*` **47/47**, `./demo3d.sh --phase2-check` (`cloth_failed=65 wood_debris=0 wood_pieces=1`, `west_collapsed=true east_collapsed=false west_fallen=87 active_debris=0 residual=384 refolds=6 unfolded=0 end_ms=32.03 / 31.2 FPS`), `--fixture` `parity 0 px chroma 0, base 0 px, stream 0 px chroma 0`; recorded `out/1441_demo3d_phase2_outdoor_shadows_34s.mp4` via `./demo3d.sh --showcase-video` (816 frames, 1280×720, AV1 Main `yuv420p` 24 fps + AAC stereo, 34.0 s, 7.5 MB, ends `UNFOLDED 0 · REFOLDS 6`; contact sheet and pillar-settle strip inspected).

**One-representation Enfold ⇄ Unfold for fracture debris (2026-12-22, P2.11).** Retired the dual-representation handoff that previously swapped settled GPU shards (`ShardTemplateGpu`) into mismatched axis-aligned static `Panel` boxes:
- **Root causes eliminated:** (1) `re_enfold_settled()` previously dropped `corner_jitter`, radial glass taper, rotation, `fresh_cut` (`corner0.w = 3.0`), and rest-space `brick_color` by regenerating `Panel`s; (2) `masonry.rs::strike()` hashed `self.hits.wrapping_mul(0x9e37)` while `fracture_wave.wgsl` hashed `material_seed.y = self.hits`, leaving rim bricks frozen mid-air on GPU when CPU had already released them.
- **Unified representation:** `RubbleTemplate` retains `(wave_index, cascade_at, kick_at)` and `MasonryBay::gpu_fracture()` emits **both** active bricks (`Bound` + `Free`) and re-enfolded `ResidualStore` rubble through the same `push_shard` closure into `ShardTemplateGpu`. `Scene::room_scene()` skips duplicate `masonry.settled_panels()` in showcase GPU-fracture mode (no static BVH rebuild on settle; `FieldSupport` / `HolonComplex` still ingest `settled_solids()`). Once idle (`active == false`), `clock_t` latches at `settled_clock`, stopping GPU compute dispatches while the exact resting triangles stay resident.
- **Measured (`out/1442_demo3d_phase2_zero_snap_34s.mp4`, 816 frames, 1280×720, AV1/AAC, 34.0 s, 7.5 MB):** single-frame diff at former snap boundaries dropped from `p99.5 = 106.67` → **`0.000`** (`pillar`, `f=736→737`, `mean = 0.001`) and `50.00` → **`11.00`** (`glass`, `f=656→657`, triangular daggers preserved). `west_collapse` decays monotonically with zero floating rim bricks; `./demo3d.sh --phase2-check` end frame improved **`32.03 → 25.14–31.62 ms`** (`UNFOLDED 0 · REFOLDS 6`); `demo3d::*` **47/47**; `fracture_wave` **5/5**.

**One-field boundary lighting, shared rubble contact support, and cinematic showcase polish (2026-12-22, P2.12).**
- **Lighting/shadows are field boundary moments:** Exterior sky/sun lighting is no longer a separate render path. `room.wgsl::field_boundary_flux()` is the outdoor boundary moment of the same transport operator as the interior GI/moment field: sky diffuse plus directional sun flux resolved through the shared `ObservedTri` contact carrier by `field_boundary_visibility()` (four taps across the boundary's finite aperture; the same classical-limit contact operator the interior dominant emitters use). `ambient_field()` selects this boundary page where the interior support domain ends (outside `room_min..room_max` or outward shell faces), continuing to gate on `moment_params.x && sky_sun.w` so `--fixture` stays bit-identical; the classical-limit fallback in the same function is the moment-off boundary with no aperture integration. Terrain (`hit.kind == 8u`) now reads the same `field_boundary_flux()` instead of a private sun/sky formula. As `StructureField` unfolds/folds, the active-information projection updates the one shared support/aperture record (`FieldSupport`, `HolonComplex`, dynamic `ObservedTri` aperture stamps, `sync_masonry_static()`), so shadows follow the same unfolding whole.
- **One shared rubble contact support field:** Debris collision is a field contact relation, not per-object collision registries. `MasonryBay` maintains a 2D `SupportGrid` height field over the play area seeded from terrain/hall floor and plinth/foundation plates stamped by structural collapse. When shards are scheduled, `assign_pending_contacts()` stamps re-enfolded residual rubble and previously assigned shards into the field, then assigns each pending shard's `contact_y` in chronological landing order via `closed_form_settled_with_floor()` (shared by CPU re-enfold and GPU shader). Flight xz stays anchored to the wave base floor so stacking never pulls debris inward; resting height is `contact_y + flat_hy`, with `ShardTemplateGpu.rest.w` carrying the contact floor into `fracture_wave.wgsl`. Shards stack on settled neighbours instead of clipping through them; `RubbleTemplate` preserves `contact_y` across Enfold ⇄ Unfold.
- **Cinematic showcase polish:** golden-hour sky boundary projection with sun-side horizon glow and procedural cloud veil (guarded on `moment_params.x`), warm stone terrace stepping path and finished hall facade (brick veneer, stone base/cornice/door surround, low garden walls), cooler galvanized steel with a continuous ductile dent, finer near-terrain support, re-choreographed camera beats (clean pillar framing, centred final tableau), native-resolution 1080p30 video HUD with lower-third beat captions and live `UNFOLDED · REFOLDS` state (no interactive hint bar), and real-time per-frame stepping.
- **Verified:** `demo3d::*` **48/48** (including `shared_contact_support_stacks_collapse_rubble_without_sinking`), `fracture_wave` **5/5**, `rheo-dzog-render` **297/297**, `--phase2-check` green, `--fixture` parity `0 px / 0 chroma 0`, recorded `out/1443_demo3d_phase2_cinema_1080p_34s.mp4` (1020 frames, 1920×1080, 30 fps, AV1/AAC).

**Pure 3D `MatterField3D`, world-domain `HolonComplex`, and portal-coupled lighting (2026-12-22, P3.1).** Resolved all three honest classical-limit gaps identified in P2.13:
- **True 3D implicate matter field (`crates/rheo-dzog/src/matter_field.rs`):** Retired the 2.5D `SupportGrid` heightfield, `pack_plane_slope`, procedural `q_flat`/`rest_pose_quat`, and duplicate CPU/GPU `closed_form_settled_with_floor` mirror (`-429` lines in `masonry.rs`). `MatterField3D` is a sparse cell-keyed 3D field (`cell = 0.16 m`) where every dynamic shard deposits oriented-box shell sample points (inset radius `clamp(0.020, 0.055)`, spacing `≤ 1.9r`) into the common pool and reads back contacts (excluding self) for **real 3D mid-air linear & angular momentum exchange**, `1/N`-averaged multi-sample contact-manifold reactions across boundary/static/dynamic families (exact contact count, no `sqrt(N)` rebound amplification), symmetric two-body angular compliance (`k_n` includes both bodies' lever-arm inertia), body-center collision normals, Coulomb rolling/static-friction arrest, corner-torque tipping over tilted settled rubble, and zero mid-air force-freezing (`sleep` requires contact-supported equilibrium `disp_speed < 0.20 || (disp_speed < 0.36 && w < 2.2)`). Settled bodies enfold into `static_bodies` with zero step cost and prune on `ResidualStore` eviction.
- **One authoritative pose stream (`ShardPoseGpu`, binding 9):** Added `ShardPoseGpu` (32 B) to `field_scene.rs`, `fracture_wave.{rs,wgsl}`, and `room.rs`. When `GpuFractureSection::poses` is populated, `fracture_wave.wgsl::shard_pose()` reads `(pos, quat, emission, moving)` directly (`pos_emission.w < 0.0` marks bound rest shards), guaranteeing **0.000 px settle snap by mathematical identity**. Legacy closed-form mode remains only when `poses` is empty (`fracture_wave` unit tests / `--fracture-bench`). Pinned plastic metal dent flaps (`mode 1`) and cracked glass rims (`mode 2`) remain anchored in their frames (`detach_unsupported` skips `dent_active`).
- **World-domain `HolonComplex` & continuous interior ↔ exterior portal coupling:** Showcase `enable_showcase()` expands `HolonComplex` across the hall + terrace (`[-12..20, -0.5..5.5, -2..38]` at `0.25 m`, `128×24×160`), and `sync_masonry_static()` maps settled exterior/interior rubble directly into `holons.support` instead of clipping at `ROOM_MIN..ROOM_MAX`. `room.wgsl::field_boundary_flux()` adds sunlit meadow ground bounce plus open-portal GI spill outward from the north doorway; `ambient_field()` couples inward daylight near the doorway (`holon_gi_visibility` scoped to the interior GI volume). `Scene::new()` (`--fixture`) remains bit-identical.
- **Verified:** `rheo-dzog::matter_field` **2/2**, `rheo-dzog-render::fracture_wave` **5/5**, `dzog-play::demo3d::*` **48/48**, `--fixture` **PASS** (`p95 3.64/3.64 ms delta 1.28, parity 0 px chroma 0, base 0 px, stream 0 px chroma 0`), `--phase2-check` **PASS** (`west_collapsed=true west_fallen=88 metal_residual=15 glass_residual=52 pillar_residual=30 pillar_fallen=14 active_debris=0 residual=384 refolds=2 unfolded=0`).

**Disjoint slope-aligned rubble & sub-millimetre outdoor shadows (2026-12-22, P2.13).**
- **Natural disjoint debris rest poses:** Replaced `q_flat` (quantized 90° yaw, strictly horizontal pancake settle) and non-shortest-arc `mix` in `fracture_wave.wgsl` and `masonry.rs::closed_form_settled_with_floor()` with continuous yaw (`0..2π`), local rubble slope alignment (`quat_from_up`), tumble-derived disjoint cant, shortest-arc quaternion blending (`quat_blend_shortest`), and oriented plane-support offset (`oriented_support_hy`). `SupportGrid::fit_plane()` fits a damped least-squares plane `(h_center, slope_x, slope_z)` under each shard's footprint, and `SupportGrid::stamp_oriented()` stamps exact rotated-box top elevations per cell (real ramps instead of flat ceilings). `(is_x, slope_x, slope_z)` packs into existing `ShardTemplateGpu.half.w` via tag bit 30 (zero extra bytes, zero subnormals, `0.0` remains flat Z). CPU/GPU settle parity stays exact.
- **Smooth outdoor shadows & terrain accuracy:** Fixed `room.wgsl::trace_terrain()` where `tmax = 1e6` over the 4 km terrain box produced ~32 m march steps and 0.50 m quantized shadow shells: tightened `[t_near, t_far]` against the vertical height slab `[terrain_min.y - 0.1, terrain_max.y + 0.1]` and switched to adaptive geometric marching (`dt = clamp(0.08 + t*0.025, 0.08, 12.0)`, 160 steps, 9 bisections -> `< 0.5 mm` terrace precision). Switched `terrain_normal()` to symmetric central differences using the near layer's cell size inside the terrace. Replaced 4 unrolled `r = 0.036` ghost-shadow taps in `field_boundary_visibility()` with one 8-tap golden-angle Vogel-disk loop (`r = 0.011`, bias `0.02`).
- **Implicate-order honesty boundary (C audit):** `StructureField` (`R`, degree-0 `Q = -∇²R/R`, `-∇R` guidance), `ShardTemplateGpu` one-representation Enfold ⇄ Unfold, and shared-BVH visibility follow *The Undivided Universe*. Three explicit classical-limit / pragmatic gaps remain open: (1) interior GI+moment volume (`room_min..room_max`) vs. analytic exterior sky/sun boundary (no outdoor bounce/GI coupling yet); (2) `FieldSupport`/`HolonComplex`/`gi_aperture_tex` remain clamped to the starting hall bounds (`sync_masonry_static` skips exterior cells); (3) debris uses closed-form ballistic trajectories + a CPU 2.5D `SupportGrid` rather than continuous 3D mid-air debris-to-debris momentum exchange.
- **Verified:** `demo3d::*` **48/48**, `rheo-dzog-render` **297/297**, `--fixture` **PASS** (`p95 3.08/3.08 ms delta 2.49, parity 0 px chroma 0, base 0 px, stream 0 px chroma 0`), `--phase2-check` green (`west_collapsed=true west_fallen=87 active_debris=0 residual=384 refolds=6 unfolded=0 end_ms=31.43 / 31.8 FPS`).

**Implicate shell field operations for fabric disturbance and brittle breach (2026-12-21).** Three general field relations were added to `Shell` so matter deformation and failure stay projective rather than scripted:
- `impulse_wave(center, direction, radius, speed_impulse, dt)` injects a smooth Gaussian momentum pulse into unclamped samples through Verlet inertia (no position teleporting) and deposits elastic strain onto links inside the wave front, letting the shell constraint solver and `UniaxialState` damage law propagate billows, folds, and secondary strain.
- `nucleate_tear(center, direction, axis, slit_half_len, seed, dt)` fails structural/shear links along a single cell-bracketed woven seam chosen by degree-0 Bohm–Hiley active information `Q = -∇²R / R` (`active_information_tear_axis()`, matching `StructureField::active_information_q`) and parts the lips with smooth Gaussian-bell Verlet inertia and forward tent billowing (zero stair-stepped Z-tetris cutouts or asymmetric cross-nicks). Both showcase hanging banners (right cyan cloth and left crimson canvas) share one `strike_fabric_active()` law and report live `Enfolded ⇄ Unfolded → Re-enfolded` transitions into `unfold_telemetry()` via `UnfoldHandle` gated on `Shell::peak_speed()`.
- `fracture_spall(center, direction, hole_radius, spall_radius, push, eject_speed, seed, dt)` clears a radial-modulated jagged inner aperture, fails radial/concentric seams across the spall ring, unclamps those connected components, and seeds their Verlet momentum; `step_falls` then carries each rigid masonry chunk through the one support and floor law. `matter_mesh` skips phantom gap-spanning triangles and includes fall offsets in `DynamicPiece::generation` so GPU carriers update with the falling chunks.
This keeps geometry, damage, and presentation on one shell record: the showcase only supplies impact position/energy, never authored tear shapes or wall holes.

**Engine seam extraction — generic structure law, lifecycle and ZogCraft (2026-12-24, Z0.2).** The pure structural coherence law and the Enfold ⇄ Unfold lifecycle record moved out of demo code into the engine so game crates can consume them without reaching into `demo3d`:
- `crates/rheo-dzog/src/structure_field.rs`: `StructureField`, `StructuralMember { min, max, material, source_index }`, `StructureState`, `R` relaxation, degree-0 active information `Q = -∇²R / R`, `cohesion_gamma` and collapse ratios — zero renderer or game types. `crates/dzog-play/src/demo3d/structure.rs` is now a thin `Panel` → `StructuralMember` adapter over the engine copy (`panel_indices` → `member_indices`), with no duplicated law.
- `crates/rheo-dzog/src/unfold.rs`: generic `FoldState`, `UnfoldHandle`, `UnfoldTelemetry`; `demo3d/unfold.rs` re-exports them.
- `zogcraft/crates/zogcraft`: first game crate built on the public seams (`rheo_dzog::structure_field`, `matter_field`, `residual`, `unfold`) — valley seed with digest, fixed-clock command replay, Hearth/Loom structural castles, guidance units and field-interference combat, plus a minimal window and `zogcraft/scripts/zogate.py` foundation gate (all 8 checks pass; `cargo test -p zogcraft` 16/16). Engine crates never depend on `zogcraft`.
- **Verified:** `rheo_dzog::structure_field` 2/2, `rheo_dzog::unfold` 1/1, `demo3d::structure` adapter test pass, `zogcraft` 16/16, `python3 zogcraft/scripts/zogate.py` **pass** (`two_keeps_replay`, `idle_2min`, `living_war_replay`, `viewport_still`, `viewport_bench`, `boundaries`).

**ZogCraft viewport depth, Phase 1 destructibles and living-war video (2026-12-24, P4.1).**
- **One process projection (`rheo_dzog::process`):** ZogCraft units and castle Loom sources project into a single `ProcessSet` on a fixed-step `ProcessClock` (built provenance `NewInstance`/`TemplateGrammar`). `view::capsules_from_processes` maps that normal form into dynamic capsule bodies — humanoid silhouettes with gait phase from the one clock (Thrall spear, Sapper maul, Mender glowing staff) plus pulsing Loom orbs — so units leave the static panel list and the renderer sees geometry/material only.
- **GPU `fracture_wave` debris:** `view::fracture_section` builds one `GpuFractureSection` from authoritative `MatterField3D` bodies (`ShardPoseGpu`, bound rest poses for sleeping bodies, zero settle snap), `ShardTemplateGpu` per body with spawn rest center, palette material slot, `FractureLawGpu::from_material` law, and thin-axis plane code (rest-anchored brick/wood patterns stay on exterior wall faces). `WaveSeedGpu` records per-collapse/shatter origin+direction; `VideoView` renders headless 1080p frames and pipes AV1/yuv420p + silent AAC to ffmpeg.
- **Phase 1 destructibles on the one material record:** `MaterialKind` adds `Iron` (metallic corrugated), `Glass` (dielectric transmission/absorption), `Cloth` (two-sided weave) and `Earth` (concrete form); seed schema adds optional `roof_material` and non-structural `ornaments` (banner/window/gate/earth) plus valley `earth` blocks. Cut voids shatter a non-structural member once into material-law sub-shards (glass 6 wedges, cloth 3 strips, iron 4 chunks, earth 8 chunks; `PropBroken` event) with restitution/friction/drag read from the material section; digging earth carves the guidance blocker and opens a route; castle collapse spawns roof/ornament debris through the same `MatterField3D` with material-derived contact properties.
- **Verified:** `zogcraft` **22/22**, `zogate.py` **pass** (all 8 checks; `living_war_replay` Amber wins tick 1980); recorded `out/1453_zogcraft_living_war.mp4` (720 frames, 1920×1080 @ 30 fps, 24.0 s, AV1 Main yuv420p + AAC, 9.5 MB; 329 events, 8 `prop_broken`, 1 collapse tick 1980, 1 refold, 64 bodies, final digest `72965d0714ce562be8e8eab14ef9e5cddbbea9b6362871e73cdd388e766d5dbc`).

**ZogCraft presentation polish (2026-12-24, P4.2).** Added non-structural roof battlements (`Cornice`/`Merlon` ornament roles) to both keeps, replaced the flat ground with a deterministic rolling-hill valley `Terrain` heightfield (playable datum stays flat), a golden-hour sunset sky with cloud veil driven by the one grade-1 moment path (`gi_moment: true`, tuned sun/horizon/zenith/exposure and ground albedo), an 8-key cinematic showcase camera retimed to the player strikes and collapse, and an observer-viewport presenter HUD (`zogcraft::hud`: title, live tick/units/debris/collapse/refold telemetry, six lower-third beat captions) uploaded as `PresentationRecord` screen layers through `RoomRenderer::set_presentation` (never world geometry). `zogcraft::audio` synthesizes a deterministic procedural soundtrack from the match event ledger (wind/drone bed, glass/metal/cloth/earth/stone impact voices, collapse rumble + debris grains, mender chimes, refold swell, fades, soft limiter); `--video` runs a sim-only pass for the ledger, writes a 16-bit stereo 44.1 kHz WAV, muxes AAC 128 kbps and applies ffmpeg fade-in/out. Also fixed `MatterField3D::rebuild_static_hash` to iterate static bodies in sorted id order: `HashMap` iteration order is randomized per process, which made multi-body rubble settling replay-nondeterministic once body counts grew; added `static_rebuild_is_order_independent` (`matter_field` 6/6, `demo3d::masonry` 9/9). Also added an opening full-frame title card (`hud::title_layers`, fades out into the live HUD), a subtle ffmpeg color grade (`eq` contrast/saturation + soft vignette), a four-chord pad progression and soft low pulse under the procedural soundtrack, and retimed player strikes to follow the title. `cargo test -p zogcraft` **24/24**, `zogate.py` **pass** (all 8 checks; `two_keeps` digest `f88596ce…`, idle `4d556fcb…`, 640×360 p95 4.42 ms), recorded `out/1455_zogcraft_living_war_trailer.mp4` (1440 frames, 1920×1080 @ 60 fps, 24.0 s, AV1 Main yuv420p + AAC stereo 44.1 kHz, 16.2 MB; 310 events, 8 `prop_broken`, 1 collapse tick 1980, 1 refold, 64 bodies, final digest `a3559d97…`, audio mean `-19.6 dB` peak `-2.2 dB`).

**Full-journey observed field (2026-12-13).** The 96-view all-views bundle
hangs in the current renderer (density-only carrier, first frame never
returns). Packing the solvefield mesh into it
(`/mnt/storage/opencode/filmrun_sfm/filmrun_allviews_mesh.rheob`) renders the
whole registered journey photoreal via the witness warp; the observed-depth
pass breaks this bundle's gauge (faceted mesh), so the cut uses
`RHEO_NO_OBSERVED_DEPTH=1 RHEO_NO_DENSITY=1`. Measured at 320×180 every 1 s:
**MAE 1.68** against source; frame-diff 27.4/57.1 vs source 23.6/50.1. A
+2.1 m novel continuation past view 96 still reads photoreal.
`out/1145_full_journey.mp4` is 20.88 s, 720p: source film, observed journey,
novel continuation. The missing t≈18–24.7 s terrace frames are extracted
(0097–0136) for COLMAP registration into the same support. P5 retell pending.
