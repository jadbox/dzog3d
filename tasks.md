# Tasks — Pure Dzog Holon Foundation & Infinite Video World

> **Archive:** completed/superseded work through 2026-12-15 is in
> [`docs/archive/tasks-2026-12-15-pre-holon-plan.md`](docs/archive/tasks-2026-12-15-pre-holon-plan.md).
> **Authoritative plan:** [`docs/brainstorming/2026-12-14-q2-infinite-video-world.md`](docs/brainstorming/2026-12-14-q2-infinite-video-world.md)
> § *Formal 2026-12-15 foundation reset*; audit:
> [`docs/brainstorming/2026-12-15-holon-foundation-audit.md`](docs/brainstorming/2026-12-15-holon-foundation-audit.md).
> **Law:** one undivided pre-space, one generative pair, many lawful
> projections; one frame, one Field–Region Complex, one active set, one
> provenance channel, one clock. Geometry and light are dual explicate faces.
> Observed never upgrades; inference is labelled.
> **Current demo status:** provisional hybrid, not conformant. Keep the working
> demo and its analytic AO/haze/material-moment code while replacing the
> grammar-first foundation.
>
> **Book grounding:** *The Undivided Universe* ch. 15 — holomovement (§15.3,
> p. 357): fields have no persistent identity; order is the order of movement
> (§15.6, similar differences/different similarities); implicate order algebra
> of transformations $T$ (§15.7); pre-space p-sets and dual field/region
> transformations (§15.10, eqs. 15.21–15.25); contact matrix $C_{ij}$ defines
> local/explicate order; projective geometry as a distinguished special case of
> the implicate order (§15.10, p. 378).
>
> **Working contract:** read `AGENTS.md`, ch. 15 of the book, and the
> whitepaper before a slice; keep every change general (no game-name/video-type
> branch); update whitepaper §3.1.4/§3.3.1/§3.6/§7 with each landed law and
> record measured evidence here; heavy artifacts under
> `/mnt/storage/opencode`; run Rust tests with `--profile fast`; run the render
> suite warm (`target/fast/demo3d --fixture` after shader edits).

## Phase order (start here)

1. **P1 — Observer + PGA assessor:** A1–A2 landed; next C1 observer record
   and A3 corpus validation.
2. **P2 — Biome seed:** C2–C4.
3. **P3 — Observed projection:** Workstream 0, A4.
4. **P4 — Transport moments:** Workstream B.
5. **P5 — Integration/showcase:** Workstream D.

Each slice lands code + unit tests + a measured gate/ledger entry in one
commit. A slice is not done when it only compiles.

---

## 1. Workstream A — Clifford/PGA unified capture assessment (P1, no game-type profiles)

One projective geometric algebra layer `Cℓ(3,0,1)` (existing
`rheo_algebra::pga::{Pga3, Line3, Plane3, Ray3}`) assesses every capture
family: 2D, 2.5D, 3D, isometric, orthographic, perspective, raycast. No
`2D`/`2.5D`/`3D` enum branch and no per-game profile in `dzog-gen` or the
renderer.

- [x] **A1 — PGA representation layer + algebraic `CaptureModel` (landed 2026-12-15).**
  New module `crates/rheo-dzog/src/capture.rs`, exported from `lib.rs`.
  - Types: `CaptureView` (center, right/up/forward basis, fov_y, extent),
    `CapturePoint` (world xyz, optional unit normal, observations of
    `(view_index, pixel)`), `CaptureEvidence`, and serializable
    `CaptureModel`.
  - `view_motor(&CaptureView) -> Option<Pga3>`: rotor
    `R(right,up,forward)` composed with `translator(center)`; verify the
    sandwich maps a local Plücker ray to the world ray.
  - `assess_capture(&CaptureEvidence) -> CaptureModel` computes:
    - `perspective_rms_px` vs `affine_rms_px` (per-view least-squares parallel
      projection) and continuous `center_w` in `[0,1]` (1 finite perspective
      center, 0 ideal/parallel center; no enum);
    - Plücker ray incidence residual (`Line3::distance_to_point`);
    - plane-normal span rank/eigenvalues from observed normals;
    - geometry point-cloud rank/eigenvalues;
    - camera motion rank/span from center covariance;
    - motor closure residual from sequential relative motors and optional
      loop closure;
    - `depth_observability`, `confidence`, `provenance=Inferred`, and a
      `refusal: Option<String>` when observations/views are insufficient.
  - Unknowns captured as `Option`/refusal, never invented.
  - Gate: unit tests for (a) perspective box scene → finite center, plane and
    geometry rank 3, incidence and motor closure near zero; (b) planar
    orthographic scene → ideal center (`center_w` near 0), plane rank 1;
    (c) degenerate/empty evidence refuses; (d) motor-ray sandwich matches
    `Line3`, plus a no-branch check that no enum selects a geometry path.
    Run: `cargo test -q -p rheo-dzog --profile fast capture`.
    **Evidence:** `crates/rheo-dzog/src/capture.rs` added (`CaptureView`,
    `CapturePoint`, `CaptureEvidence`, `CaptureModel`, `view_motor`,
    `assess_capture`, `relative_view_motor`); 4/4 unit tests pass: perspective
    box (`center_w > 0.7`, plane/geometry rank 3, incidence/motor closure near
    zero), planar orthographic (`center_w < 0.3`, plane rank 1), refusal,
    motor-ray sandwich.
- [x] **A2 — Bundle adapter + `dzog-gen seed assess` (landed 2026-12-15).**
  `crates/dzog-seed/src/capture.rs`: `assess_views(&[ObservedView],
  &BTreeMap<String, DepthView>, options)` samples depth-lifted pixels with
  `alpha_observed_at` (observer/actor masked pixels excluded), estimates
  local normals from depth gradients, optionally calibrates depth, applies
  `rheo_dzog::capture::assess_capture`, and returns `CaptureModel + JSON`.
  Wire `dzog-gen seed assess <bundle> [--json]` in `dzog-seed/src/cli.rs`.
  - Gate: synthetic perspective/planar OBSV+DNSV tests; run on Q2 and Wolf
    bundles and record `center_w`, ranks, incidence, motor closure, refusal;
    deterministic repeat byte-identical.
  **Evidence:** `crates/dzog-seed/src/capture.rs` added + CLI
  `dzog-gen seed assess <bundle> [--json]`; 2/2 adapter tests pass; sampled
  Q2 (`q2_adaptive_base.lvl`, 600 pts): 36 views, 481 pts, `center_w 1.000`,
  perspective rms 0.00 px vs affine 182.71 px, incidence 0.0000 m, plane/
  geometry/motion rank 3/3/3, motor closure 0.00000, route closure 1.04128,
  confidence 0.952. Wolf (`wolf_observed_base.lvl`, 600 pts): 16 views,
  408 pts, `center_w 1.000`, affine 73.26 px vs perspective 0.00 px,
  incidence 0.0000 m, ranks 3/3/3, motor closure 0.00000, route closure
  0.04125, confidence 0.944. Both `refusal: none`, provenance inferred.
  JSON repeat is byte-identical.
- [ ] **A3 — Unified corpus assessment metrics.**
  Use the same assessor over a representative sample of the 100+ game sources
  (2D platformers, top-down, isometric, 2.5D, raycaster, 3D): report
  algebraic model + confidence + closure residuals + failure/refusal reasons
  under `/mnt/storage/opencode/capture_model/`. Include frame-shuffle, static
  clip, and different-game controls; 2D/2.5D/3D use one code path. No
  per-genre tuning.
- [ ] **A4 — Feed capture model into unfoldment.**
  Persist `CaptureModel` as bundle section `observed/assessment` (JSON or
  compact binary) and carry it into `ImplicateSeed`/`UnfoldOptions`. Select
  the minimal lawful projection/inference subspace from measured algebra:
  plane-normal span for planar capture, orthogonal extrusion along the motion
  span for affine/2.5D, full 3D where rank supports it, with continuous
  confidence and refusal fallback. Preserve one seed/one complex/one
  provenance channel. Gate: synthetic 2D/2.5D/3D captures each unfold through
  the same function without a game branch; observed-seed-only projection
  parity matches `HolonComplex`.

## 2. Workstream C — Holomovement observer & world-biome seed (P1–P2)

The observer is the measurer of the holomovement; the seed must carry the
whole scene's biome/order, not a single-frame palette heuristic.

- [ ] **C1 — Observer record (P1).**
  New `crates/rheo-dzog/src/observer.rs` (+ adapter in
  `crates/dzog-seed/src/observer.rs` reading `OBSV`/`DNSV` and
  `rheo_track::observer::{ObserverMasks, observer_masks}`).
  - `ObserverFrame` per view: PGA camera motor, projection model from
    `CaptureModel`, time/step, confidence/uncertainty, coverage, observer/HUD
    mask summary (not world surfaces), gaze/attention center, optical
    motion/flow summary.
  - `ObserverRecord`: ordered frames, global cycle/loop closure error,
    coverage/observability, causal continuity (mask/actor provenance per
    interval), refusal state when pose/coverage is unobservable.
  - Deterministic and idempotent (re-observing the same frames yields equal
    record); missing inputs stay `None`, never invented.
  - Gate: round-trip/equality/idempotence tests; Q2 and Wolf record summary
    with mask coverage, pose residual, loop closure, refusal reasons.
- [ ] **C2 — Wholeness observation channels (P2).**
  Fuse on one support (`rheo-dzog::observer` + `observed_level` replacement):
  geometry/contacts (planes, dihedrals, apertures), motion/parallax/flow,
  appearance/radiance/material/form/harmonic bands, observer/HUD/viewmodel vs
  actor/world separation with provenance, persistent object/support/track
  events, and long-range temporal/structural recurrences. No single-frame
  palette/room heuristic may feed the world seed. Gate: channel ablations
  change the biome seed; frame-shuffle control breaks the seed.
- [ ] **C3 — `SeedBiome` / `HolomovementSeed` (P2).**
  Extend `crates/rheo-dzog/src/implicate.rs` with a compact biome record and
  a new seed codec version that decodes legacy `SEED2` bundles unchanged:
  - `BiomeRegion`: observed p-set/plane-family/contact relation, aperture
    syntax, spatial extent/scale, material/form/light distribution, recurring
    dynamics/transition law, weight, provenance.
  - `BiomeContact` / `BiomeMotor`: contact matrix entries and recurrent
    projective motors, including the dual region/field symmetry (p-sets are
    field-region invariants; no hand-authored room template).
  - `SeedBiome`: ordered whole-video invariants with source/observer digests.
  Extraction from the observer record replaces `observed_level` room
  heuristics on the production path. Gate: encode/decode/validation tests;
  Q2/Wolf biome summaries differ by source; video-swap and static-clip
  controls behave.
- [ ] **C4 — Observer-perfect gates (P2).**
  Script/tests in `scripts/observer_perfect_gate.py` + Rust assertions:
  per-view pose/projection residuals, global cycle closure, mask/actor
  provenance (no HUD/weapon geometry in observed world), coverage/
  observability, held-out view/time prediction (fit/holdout split), biome-
  statistics parity against source, frame-shuffle/static/different-game
  controls. Deterministic/idempotent gate recorded in `tasks.md`.
- [ ] **C5 — Unfold the biome, not a palette (P2–P3).**
  Infinite continuation projects `SeedBiome` through the same Holon closure;
  validate held-out source regions/dynamics appear with the source's global
  order (not a repeated room/palette grammar). Replace production
  `plan_masonry`/`plan_corridor` input with biome invariants; keep A/B
  baselines archived.

## 3. Workstream 0 — Make the observed Holon order primary (P3)

- [ ] **0.1 — Observed-contact authority (remove grammar authority).**
  Derive exact boundary quads directly from observed seed p-sets:
  - Input: `SeedAtom` plane fields, `SeedPlane.aperture/transmission`,
    `SeedHeat` distinctions, spatial material records, recurrent `SeedMotor`s.
  - Implementation target: new pure projection function
    `observed_projection_plan(seed, origin, high)` (likely
    `crates/rheo-dzog/src/unfoldment.rs` or a new `projection_plan.rs`) that
    clusters observed plane families by normal/offset/material, traces
    connected patch outlines from support-atom occupancy, intersects adjacent
    planes for exact corners, cuts apertures where atoms are free-space/
    high-aperture, and emits `ArchQuad`s with provenance from the source
    regions. It must not consult fixed cell/room ratios.
  - `HolonComplex` remains the subtle authority; exact quads are its
    projection (or refined primitives rebuilt into the complex and
    re-verified). Order: seed/complex → projection, never grammar → complex.
  - Gate: observed-seed-only projection parity equals the observed complex;
    changing seed planes/apertures changes quads; no `cell_u`/`cell_v`/
    `door_half`/`trim` fixed-template constants on path.
- [ ] **0.2 — Retire grammar-first production path.**
  Quarantine `plan_masonry`/`plan_corridor` as test/diagnostic fixtures only
  (module-gated or moved), remove their use from `architecture_plan`,
  `unfold_brick` production path, and `dzog-gen`. No style-threshold builder
  selection and no per-video profile.
  - Gate: `scripts/holon_conformance_gate.py` fails if production references
    the quarantined builders; source diff shows only projection path.
- [ ] **0.3 — Inference closure only where underdetermined.**
  Implement $U(\mathcal S,b)$ as a deterministic maximum-entropy closure over
  seed invariants for unobserved cells/slots: sample from observed room/
  plane/aperture/material/feature distributions keyed by support coordinates,
  use only named generic priors (symmetry/minimality/smoothness), label every
  inferred primitive `Inferred`, never overwrite or borrow observed pages.
  - Gate: observed geometry unchanged under different seeds; unobserved slots
    deterministic; video-swap changes inferred world; no `(i+j) mod N`
    periodicity.
- [ ] **0.4 — Explicit provenance on every primitive.**
  Add explicit provenance record (origin, producer relation, generation,
  material/form reference) to `ArchQuad`, `ArchTriangle`, feature carriers
  and Holon regions. `architecture_triangles_to_observed` must reject or
  relabel any non-`Observed` origin; renderer may debug on ids but never
  branch on types. Tests at carrier boundary (inferred cannot ride observed
  provenance).
- [ ] **0.5 — Conformance gates replace token checks.**
  New `scripts/holon_conformance_gate.py` (keep `lawful_projection_gate.py`
  as regression): falsifiers that fail on a hand-authored cell/tile grammar,
  observed-seed-only projection ≠ observed complex, any primitive without
  provenance, any inferred geometry in observed carrier, any role/type branch
  in renderer, or visibility/shadow/GI/walk/edit reading a second support.
  Whitepaper §3.1.4/§7 updated with the measured results.

## 4. Workstream B — One field transport, analytic moments retained (P4)

Keep AO, haze, material/form/micro-form shading: it looks good and is
valuable. Formalize it as labelled fast moments of the one transport, not a
second shading world.

- [ ] **B1 — Moment registry.**
  New `crates/rheo-dzog/src/transport_moment.rs` (or existing `optics.rs`/
  `radiance.rs` if cleaner): named `TransportMoment` records for contact AO
  (`q2_contact_ao`), aerial haze/medium, role/material-form/decal
  reflectance, sky/ambient hemisphere, luminaire flux. Each record declares
  measure/inputs/support ids/provenance and default-enabled state. Wire a
  registry report into CLI/diagnostics. Keep all current moments enabled by
  default during the experiment.
- [ ] **B2 — Same seed/material support.**
  `crates/rheo-dzog-render/src/room.wgsl` moments read the same Holon support,
  seed material/form/emission/sky/medium records and lights. Replace semantic
  `role == 10/11/12` branches with material/form/decal descriptors where
  measurable; convert fixed constants (`*0.070` haze, role-11 brightness,
  wood/brick shader constants) to seed-derived values or explicitly named
  priors in the registry. Gate: renderer fixture + token scan for unlabelled
  role branches; material changes propagate from seed.
- [ ] **B3 — Reference field transport.**
  Implement one `flux(p,n)` / cascade reference path on the same support
  (CPU oracle + existing GPU cascade where available) that computes
  visibility/direct/bounce response to compare against moments. It shares
  support/clock/provenance, never a second geometry world.
- [ ] **B4 — Agreement gates.**
  `scripts/moment_agreement_gate.py`: compare each analytic moment against
  the reference field solve on Q2/Wolf fixed fixtures by spatial image diff,
  energy/visibility bias, temporal stability, and cost (p50/p95 ms).
  Record tolerance and verdict per moment; if the field experiment loses on
  quality or cost, retain the analytic moment as the labelled closure rather
  than deleting it. Experiments run on the same support/seed.
- [ ] **B5 — Single-world invariant.**
  Test/gate that visibility, shadow, GI, walk and edits all read one support
  authority, one clock, one provenance channel, one material law; analytic
  fallback moments never create a divergent physics/transport world.

## 5. Workstream D — Integration, validation, communication (P5)

- [ ] **D1 — Rebuild Q2, Wolf3D, and a 2D holdout** on the new seed/closure
  path; compare against archived baselines for quality, timing and held-out
  prediction; record in `tasks.md` and `out/` evidence only after the
  foundation gates pass.
- [ ] **D2 — Whitepaper sync:** update §3.1.4/§3.3.1/§3.6/§7 with each landed
  law, measured gate, and remaining uncertainty; keep book law primary and
  demo labelled provisional until conformance gates close.
- [ ] **D3 — Final showcase + human review** only after foundation gates pass.
  Prefer `dzog-play --record-video`; MP4 next index in `out/`; Rheo visual
  second opinion recorded honestly.

## Carried open items (detail in archived tasks)

- [ ] Q2 start-bay architecture fit to masked source frame (portal distance/
  proportions, corridor width/height, side lamps, floor tile grid, facade
  panel spacing, exposure/contrast/haze) — re-target under Workstream 0 once
  observed projection lands.
- [ ] Same-essence material/light from Holon material records interacting with
  real lights/sky/GI (not only baked radiance) — track under B1–B4.
- [ ] Verify generated Holon world as primary start-frame surface; observed
  leaf only as fit evidence/valid radiance (never HUD/weapon geometry) —
  track under C1–C2 and 0.1.
- [ ] Re-render and Rheo-review 4 s start free-look, boundary transition and
  >200 m clips at SSAA2; pass G1/G2/G3 visual checks.
- [ ] Wire `dzog-gen --unfold-scene` + pure-pose gate; re-run projective TSDF
  contact-field coherence measurement.
- [ ] Subdivision operator $\ell \to \ell-1$ conditioned on $(\mathbf h_i,
  |P_i \wedge P_j|)$.
- [ ] Toroidal sliding window in `dzog-play`; contact-matrix breadth
  propagation enforcing walkable apertures/connected $C_{ij}$.
- [ ] G4: 720p AV1 Main yuv420p + AAC-LC stereo showcase only after visual
  gates; rerun zero-branch film seed and standing suites; final P5 human
  review.

## 6. Do Not

- No seed-statistic threshold selecting a hand-authored grammar, square-grid/
  hash room template, or RGB hue semantic role.
- No game-type/video-type profile branch; no `if wolf`/`if q2`/`if 2.5D`.
- No deleting the working analytic AO/haze/material moments before the field
  transport experiment has measured better quality/cost and passed agreement
  gates.
- No observing frame-local colors/features in place of the holomovement
  observer/biome seed.
- No `.pak`, BSP, or hand-authored template on the production path; video in
  `sources/` is the only input.
- No observed page or `Observed` provenance on inferred geometry.
- Do not call the provisional hybrid demo conformant until the audit blockers
  and gates close.
