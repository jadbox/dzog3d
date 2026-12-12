# Tasks

> **Direction reset (2026-12-11): the faithful implicate order is the priority.**
> The engine's one field is a *representation* of the implicate order, not the
> implicate itself. The design truth is
> [`docs/whitepaper.md` §3.6](docs/whitepaper.md); the measured evidence is
> [`docs/ledgers/progress.md`](docs/ledgers/progress.md).
>
> The chain to make visible: **implicate whole → subtle representation (ψ, Q,
> ∇S, the region/contact complex) → explicate forms (geometry, particle paths,
> light, caustics, refraction).** The caustic and refraction are explicate; the
> implicate has no division. The demo shows the *relationship*, not the
> implicate itself.

## Mission

Elevate dzog from a classical one-field renderer into a faithful *representation*
of the implicate order: the pre-space primary, the unfold/enfold explicit, the
pilot wave guiding matter as well as light, provenance as the enfolded record,
and the whole's consistency as an invariant. Then make the relationship visible
in a demo a person can follow without the quantum apparatus.

## Done (2026-12-11)

- **Faithful pilot-wave law** `crates/rheo-dzog/src/bohm.rs`: the two-slit
  ψ = Σ e^{ikr}/√r, `Q = -(ℏ²/2m)(∇²R)/R`, `p = ∇S`, advected beables,
  fringe contrast. `--twoslit`: guided **1.000** vs classical **0.071**;
  `out/626_twoslit_q.png`.
- **Pilot-wave chamber** `--twoslit-chamber`: the Q field as the observed panel,
  the guided/classical beables over 8 s (192 frames), the one field;
  `out/1017_twoslit_chamber.mp4` (AV1 1920×1080, 8 s, AAC), still/strip
  `out/1017`/`out/1018`.
- **Plates**: the captured observed plate `out/1006`; the controlled join
  `out/1008`; the glass one-form `out/1014`; the word ONE `out/1016`; the
  capability reel `out/1004`, sheet `out/1003`, film `out/294`.
- **Pre-space primary (P0.1)**: the demo renderer derives its coarse support
  from the region/contact complex by default. `--prespace` and
  `--prespace-outdoor` are **bit-exact** (7200 cells, 0 aperture cells,
  0 / 921,600 pixels). Observed bundles publish no pack, so their frame support
  is used exactly; `support_authority_tests` pins that fallback.
- **Unfold/enfold (P0.2)**: `EnfoldedFrame` owns the clock, clock cadence,
  support, aperture, pages, per-region provenance, brick stats, active set,
  probes, and page counts. `prepare_at` stamps the SimClock **step 240 /
  dt 0.008333**; `PreparedFrame::enfold` / `EnfoldedFrame::unfold` round-trip;
  `LevelFrame.record` carries the record. `--enfold`: 8 pages, 8 active pages,
  99 bricks, provenance observed/stale/absent **4/4/0**.
- **Pilot guidance (P0.3 started)**: one **3D** `PilotField` law (`∇S`) serves
  the two-slit body, the guided capsule row, the swarm carrier, and the
  projectile section. `GuidedBody` RK2-advects in 3D; `TwoSlitPilot` and
  `SwarmField` are 2D carriers embedded as fixed-axis projections;
  `ProjectileSection` carries a guidance velocity alongside its own velocity.
  `FieldProjections` carries an optional `TwoSlitPilot`, stamps every
  projectile's guidance each clock tick, and applies common-mode `∇S`
  translation to bulk bodies and shells. `--pilot-body`: guided contrast
  **1.000** vs classical **0.000**, 240 capsules, `out/1023_pilot_body.png`.
  `--twoslit` **1.000/0.071**; `--swarm` settled **1.000**, rms **0.0433**,
  intrusions **0**; ×2 amplitude path unchanged (test).
- **Test iteration**: the 3D GPE soliton gate moved from 64×24×24 to 48×16×16
  with the same resolution, dt, 800-step propagation and the same measured
  invariant (widths 0.632→0.634, linear 6.90/2.24, velocity 0.182, norm drift
  -9.7e-6). The test went 19.7 s → 7.0 s; the `rheo-dzog` suite 17.2 s → 9.5 s.
- **Provenance record (P0.4)**: `ProvenanceRecord` is a sparse per-page
  record (origin, generation, last_used, age, parent). `--enfold` reads
  generation 4, observed/stale/absent **4/4/0**, max age 1; `--bot` stays
  **prov mismatch 0** and the zero-contribution frame stays clean.
- **Whole consistency (P0.5)**: `HolonComplex::contacts` derives the
  face-adjacent relation (transmission, boundary, weaker provenance join) from
  the one complex; `contact_between` is symmetric; `contacts_at(scale)` is the
  coarse projection. `--contacts`: **24273** contacts, **64** blocked, **6008**
  coarse, provenance observed/inferred/other **24273/0/0**; one clock
  **holon 240→241 / projection 240→241**; outside-support, >4-plane, and
  inferred→observed upgrades rejected.
- **Measured**: sweep **46/0**; suites **100 / 319 / 210**; fixture
  parity **0 px**; caustic A/B **319–711 px**; door A/B **921025 px**; swarm
  settled **1.000**, rms **0.0433**, intrusions **0**.
- **Engine repairs**: the pipeline cache key; the cloth cut rim; the material
  frame table; the holon cut removal; the provenance palette; the breakout and
  `rheo-play` devices now enable `PIPELINE_CACHE`.
- **Honest boundary**: the engine is a classical field/region system; the
  implicate order is ontological; the caustic/refraction are explicate.

## P0 — Faithful implicate order (the engine)

Each principle has a gate. Do them in order; do not skip a gate.

- [x] **P0.1 Pre-space primary.** The region/contact/aperture complex
  (`HolonComplex` / Field–Region Complex) is the primary state; the renderer
  derives the coarse support from it. `RoomRenderer::update_with_frame` reads
  the scene's `HolonPack` and projects it on an all-free grid; the authored
  frame support is the control/fallback (no pack, or a probe that clears it).
  - Files: `crates/rheo-dzog-render/src/room.rs` (`update_with_frame`),
    `crates/dzog-play/src/demo3d/diagnostics.rs` (`run_prespace`),
    `crates/rheo-dzog/src/holon.rs`.
  - Gate: the derived support vs the authored support renders **bit-exactly**
    (0 of 921,600 pixels, 0 aperture cells); a cut changes the complex first; the
    `--support` / `--debris` / `--holon` probes pass.
  - **Measured (2026-12-11): PASS.** `--prespace`: 7200 cells, **0 differing**,
    949 blocked both, **0 aperture cells**, **0 / 921,600 pixels**, max channel
    delta **0**. The earlier 2-LSB residual was **temporal history** leaking
    between the two passes, not aperture: two fresh renderers give exact parity.
    `--prespace-outdoor`: the same **7200 cells, 0 differing, 0 aperture cells,
    0 / 921,600 pixels**. The terrain heightfield is its own boundary section,
    not a blocked-cell table; the parity covers the support grid GI/physics
    consume. Observed bundles publish no `HolonPack`, so the observed frame
    support is the authority; `support_authority_tests` proves the no-pack path
    copies it exactly and the pack path takes precedence. `rheo-play` smoke:
    `out/915_diablo_onefield_standalone.rheob`, frame 0 at 320×180, exit 0.
  - `--support` (cut/release/collapse), `--debris` (8 settled, slots reused),
    `--holon` (wall/cut/restore) pass. Fixture parity **0 px**; sweep **46/0**;
    suites **100 / 319 / 210**.
  - Remaining: stamp the terrain heightfield into the complex so the terrain
    boundary is also a region projection; run one full observed-bundle smoke.
- [x] **P0.2 Unfold/enfold explicit.** The structural record is explicit:
  `EnfoldedFrame` owns the clock, clock cadence (`FrameMoment`), support,
  aperture, page snapshot, per-region provenance, brick stats, active set,
  probes, and page counts. `EnfoldedFrame::unfold` produces the structural
  frame; `PreparedFrame::enfold` is its inverse; `FieldScene::frame_from_table`
  builds the record and unfolds it. `LevelFrame.record` carries the record.
  `FieldComplex::prepare_at` stamps the record from the demo's `SimClock`;
  callers without a clock pass `None`, a labelled absence.
  - Files: `crates/rheo-dzog-render/src/field_scene.rs` (`FrameMoment`,
    `EnfoldedFrame`, `PreparedFrame::enfold`, `EnfoldedFrame::unfold`),
    `crates/rheo-dzog-render/src/level.rs` (`LevelFrame.record`,
    `prepare_at`), `crates/dzog-play/src/demo3d/scene.rs` (the SimClock stamp),
    `crates/dzog-play/src/demo3d/diagnostics.rs` (`run_enfold`).
  - **Measured (2026-12-11): `--enfold` PASS.** Clock epoch 0, **step 240,
    dt 0.008333**; 8 page records, 8 active pages, 99 bricks; per-region
    provenance observed/stale/absent **4/4/0**. Record → frame → record matches
    on clock, moment, support, aperture, pages, provenance, brick stats,
    probes, page counts, and the structural active set. Observation sections
    (medium, dynamic, shadow, lights, materials) are absent from the structural
    record and labelled as such; an absent clock is also labelled `None`
    (`an_absent_clock_and_sections_stay_labelled_absent`).
  - Scope: the record is structural; observation sections attach to the
    unfolded frame. A full section round-trip is intentionally not claimed.
  - Fixture parity **0 px**; sweep **46/0**; suites **100 / 319 / 210**.
- [x] **P0.3 Pilot wave for matter.** The field's phase/`Q`/`∇S` guides
  matter, not only the two-slit module. One **3D** `PilotField` trait serves the
  two-slit body, the guided capsule row, the swarm carrier, the projectile
  section, bulk bodies, and shells: `GuidedBody` RK2-advects in 3D;
  `TwoSlitPilot` and `SwarmField` are 2D carriers embedded as fixed-axis
  projections; `ProjectileSection` carries a guidance velocity alongside its
  own velocity; `FieldProjections::apply_pilot` translates bulk/shell sections
  by `∇S` at their centre, moving positions and previous together so internal
  velocity is unchanged.
  - Files: `crates/rheo-dzog/src/pilot.rs` (`PilotField`, `GuidedBody`,
    `TwoSlitPilot`, `guide_projectile`), `crates/rheo-dzog/src/bohm.rs`
    (`guidance_scaled`), `crates/rheo-dzog/src/projectile.rs` (guidance field),
    `crates/rheo-dzog/src/projection.rs` (`FieldProjections.pilot`),
    `crates/dzog-play/src/swarm.rs`, `crates/dzog-play/src/demo3d/mod.rs`
    (`run_pilot_body`).
  - **Measured first gate (2026-12-11): `--pilot-body` PASS.** 240 capsules
    guided from the slits to the screen: guided fringe contrast **1.000** vs
    classical **0.000**; `out/1023_pilot_body.png` (960×540). The guided row is
    visibly bunched; the classical row is uniform.
  - Projectile gate: `guidance_moves_the_projectile_without_changing_its_own_velocity`
    — guidance moves y/z by exactly `guidance*dt`, x is unchanged at zero own
    velocity, and the projectile's own `velocity` is untouched; non-finite
    guidance is rejected. `a_projectile_reads_the_projection_sets_pilot_field`
    proves the projection set stamps `section.guidance == ∇S(position)` on its
    clock tick.
  - `--twoslit` guided/classical **1.000/0.071**; `--swarm` settled **1.000**,
    rms **0.0433**, intrusions **0**; the ×2 amplitude path is unchanged
    (`doubling_the_amplitude_leaves_the_guided_path_unchanged`). Sweep **46/0**;
    suites **100 / 319 / 210**; fixture **0 px**.
  - Bulk/cloth gate: `pilot_advects_bulk_and_cloth_as_common_mode_guidance` —
    a guided bulk body and shell move by exactly `∇S(centre)*dt` against the
    control, while their internal velocity/relative motion is unchanged.
  - Scope: the section guidance is **common-mode**; per-node flex and a
    scene-driven bulk/cloth field are refinements, not the gate. The capsule,
    projectile, bulk and cloth projections now read the same 3D law.
  - Fixture **0 px**; sweep **46/0**; suites **100 / 319 / 210**.
- [x] **P0.4 Provenance as the enfolded record.** The per-pixel channel now
  has a sparse per-region source: `ProvenanceRecord` (page key, origin,
  generation, last_used, age, parent). `EnfoldedFrame` and `PreparedFrame`
  carry the records; the per-pixel bits are their unfolding. `parent` is `None`
  today (labelled absence), not an invented relation.
  - Files: `crates/rheo-dzog-render/src/field_scene.rs`
    (`ProvenanceRecord`, `provenance_records`),
    `crates/rheo-dzog-render/src/pages.rs` (`last_used`),
    `crates/dzog-play/src/demo3d/diagnostics.rs` (`run_enfold`).
  - **Measured (2026-12-11): PASS.** `--enfold`: records generation **4**,
    observed/stale/absent **4/4/0**, max age **1**, structural round-trip.
    `--bot`: **prov mismatch 0**, zero-contribution frame clean, field
    provenance **921600 px**, stale **108784 px**. Unit test
    `page_provenance_maps_resident_to_observed_and_unknown_to_absence` pins
    resident age 0, stale age 5, unknown age absent.
  - Scope: the record carries the current generation and age; a full historical
    decay/relation store (parent chains, residual age at return) is the next
    provenance refinement, not a second channel.
  - Fixture **0 px**; sweep **46/0**; suites **100 / 319 / 210**.
- [x] **P0.5 Whole consistency invariant.** The contact algebra, one support,
  one provenance, one clock enforce the whole; the local forms are derived; a
  local edit that breaks the whole is rejected.
  - Files: `crates/rheo-dzog/src/holon.rs` (`HolonContact`, `contacts`,
    `contacts_at`, `contact_between`, `edit`),
    `crates/dzog-play/src/demo3d/scene.rs` (holon clock),
    `crates/dzog-play/src/demo3d/diagnostics.rs` (`run_contacts`).
  - **Measured (2026-12-11): `--contacts` PASS.** **24273** face-adjacent
    contacts, **64** blocked, 0 partial, all boundary; **6008** coarse contacts
    at scale 2; provenance observed/inferred/other **24273/0/0**. Every
    relation is symmetric and inside the one support. One cadence:
    holon **240→241**, projection **240→241**; the warm-up advances both.
  - Breaking edits rejected: cell outside support, region with >4 planes, and a
    legal-cell inferred→observed upgrade; a weaker edit is accepted. The coarse
    projection aggregates fine contacts by block face (min transmission,
    weaker provenance join); it is a projection of the one relation, not a
    second graph.

## P1 — The relationship demo (the visible chain)

- [x] **P1.1 The pilot-wave story.** `out/1019_twoslit_story.mp4`: 20 s,
  1920×1080, 24 fps, AV1 yuv420p + AAC; 480 frames. The story is a dark Q
  plate with one hero path, a faint guided bundle, the two slits, the screen
  fringe bars (growing with the flight), a classical dashed control, and
  staged captions. Still
  `out/1019_twoslit_story.png`; raw plate `_plate.png`; camera still
  `_camera.png`. Measured **1.000 / 0.071**.
  - The old `out/1017` raw chamber remains the proof; the new cut is the
    public relationship story.
  make the story: one **hero beable** with a thick glowing trail, a **dark
  neutral chamber** (no brick), a **soft Q field** (dimmed, a few streamlines),
  **two slits**, a **screen** with accumulating fringe bars, the **classical
  control** (uniform band), and **plain staged captions** over ~20 s.
  - Chain labels: the whole (the field) → the subtle form (Q/∇S) → the explicate
    (the paths and fringes).
  - Rendered by `--twoslit-story` + `scripts/twoslit_story.py`.
- [x] **P1.2 The dark-room glass.** `out/1020_glass_dark.png`: a dark diptych
  of the same ring field **with the glass form** and **with the form removed**.
  The left rings bend through the ball; the right rings are straight. The
  object is a form, not a pigment; the light is the same. Engine renders:
  `_with.png` and `_field.png` (the field-only complex is rebuilt without the
  glass, so its observed mesh is truly removed); `scripts/glass_dark.py`
  composes the 1920×1080 plate.
  - The ball is not a painted silhouette; it is dark glass whose curvature
    bends the bright rings. The field-only plate is the control.
  - Video is optional for this step; the still is the gate artefact.
- [x] **P1.3 The one-field matter/light plate.** `out/1021_matter_light.png`:
  **MATTER — the form** (a dark silhouette that occludes the rings) beside
  **LIGHT — the flux** (the same ring field with no object). The caption is
  plain: *Matter is a distinction. Light is its flux. One form, two faces.*
  - Engine renders: `out/1021_matter.png` (opaque sphere) and
    `out/1020_glass_dark_field.png` (field alone); `scripts/matter_light.py`
    composes the 1920×1080 plate.
  - This is the P1 chain in one image: the whole is inferred; the subtle form
    is the field; the explicate faces are the silhouette and the rings.
- [x] **P1.4 The public cut.** `out/1025_implicate.mp4`: **39.0 s, 1920×1080,
  24 fps, AV1 yuv420p + AAC**, four acts:
  1. **Field window** (14 s): the grid is the only visible thing; the glass form
     bends it; remove the form and the grid is straight. *You do not see the
     ball. You see how it bends the field.* / *Active information: a weak form
     in-forms a much larger field.*
  2. **Light in flight** (12 s): a point source sends a pulse through the demo3d
     room; surfaces answer as the wavefront reaches their depth, and the steady
     render is the seen reality. *At light speed, each surface answers when the
     field reaches it.*
  3. **Matter/light** (8 s): the dark silhouette is the distinction; the same
     ring field is its flux. *One form, two faces.*
  4. **End card** (5 s): *The whole is inferred, not shown. One field. One
     clock. Many faces.*
  - Components: `out/1022_field_window.mp4`, `out/1024_light_flight.mp4`,
    `out/1021_matter_light.png`; assembled by `scripts/implicate_cut.py`.
  - **Public cut:** `out/1031_light_tof.mp4` (**30 s, no text**). Human
    review killed the field-window and glass/opaque loops: the first read as a
    crystal ball appearing/disappearing, the second as a meaningless black
    hole. The public cut is the demo3d slow lighting alone:
    - the left lamp bulb flashes in a dark room;
    - the room's **first-arrival field** is visible as cool blue phase
      contours, not depth edges;
    - the pulse expands; each visible surface answers only when the front
      reaches its own arrival time;
    - the glass sphere is a volume whose internal phase lags by the optical
      path through its thickness;
    - the steady room holds, then the same wave runs back to the lamp and the
      room enfolds.
    The source is the real left lamp bulb at `[-6.8, 2.88, 12.0]`. The field is
    an eikonal solve on a 0.08 m grid over the authored room: free space at one
    metre per metre, dielectric cells at `n = 1.42`, opaque panels and capsules
    excluded. A surface inside a thick boundary falls back to the direct chord,
    never a hole. The 28 s three-act `1028`, the depth-edge `1029` and the
    captioned `1025` remain as experiments for review. The specialist
    `out/1019_twoslit_story.mp4` holds the measured **1.000 / 0.071**.
  - **Unfoldment comparison:** `out/1036_hologram_room.mp4` (**24 s**) is the
    stronger candidate. The room's Fourier plate is shown beside the
    reconstruction; a window shrinks to 4.5% of the frame and still
    reconstructs the whole room, blurred but recognizable. This is scalar
    Fourier optics — the book's holographic illustration, not the quantum
    implicate order. `out/1037_guided_flow.mp4` (**8 s**) is the negative
    control: a phase-shifted LIC of the arrival gradient reads as screen-space
    moiré, not guidance. The public cut stays `1031` until a visual decision.
  - **Single-view revision:** `out/1038_hologram_inline.mp4` (**24 s**) merges
    the hologram into one frame: the Fourier reconstruction is seen through a
    depth-locked interferogram. The fringes strengthen as the aperture closes
    and fade as the world sharpens; the room and the interference share every
    pixel. `out/1039_guided_flow_wave.mp4` (**30 s**) uses the real `1031` pulse
    as the base and shows the arrival-gradient flow only ahead of the front,
    so the light radiates outward and the flow leads it. Both are candidates;
    the public cut remains `1031`.
  - **Decision:** `1038` is cut. The inline hologram only blurs and sharpens;
    it does not show the plate, the illumination, or the whole in each part in
    one view. `1039` is kept as the visual base. Next: replace the screen-space
    flow with a real 3D medium (volumetric dust/fog) and add a phase-form
    counterfactual — the same pulse and medium with and without the glass form
    — so the viewer sees the form directing the flow, not a reversal.
  - **Real-medium test (negative):** the with/without-glass 3D arrival fields
    differ at the wavefront by **0.04%** of pixels. The glass delays a small
    local region; it does not globally guide the field. A real dust volume
    makes the light physical, but it cannot make that form-dependence visible.
    The room's light-time field is the wrong field for active information.
  - **Next:** move 1039's visual grammar — radiating field, volumetric dust,
    cinematic motion, no text — to the **two-slit pilot-wave chamber**, the
    book's actual active-information experiment. The A/B is one slit vs two:
    the phase field and the guided paths change globally, and the fringes
    appear/disappear.
  - **Demo combined:** `./twodemo.sh` renders
    `out/1044_twoslit_toggle.mp4` (**18 s**): two slits → one slit → two slits
    with a which-path detector. The wall aperture closes/opens correctly in
    each state; the one-slit wall really has one aperture. The detector rings
    appear at both slits; the screen goes from fringes to a single lobe to an
    incoherent, particle-like distribution with individual gold tracks through
    one slit or the other. The smooth wave-intensity medium and warm screen
    keep the field legible. The earlier `1042`/`1043` single-state cuts remain
    for comparison. The medium is a real 3D volumetric field (ray-marched
    slab); the engine density pass still cannot composite over room geometry,
    so the prototype is Python.
  - **Whole-field room:** `out/1046_implicate_ambient.mp4` (**30 s**) is 1039
    with a 10% ambient whole-room base. The room is present as a whole before
    the pulse; the wave unfolds it; the return leaves the whole. This is the
    book's light-field analogy made visible: the order of the whole room is
    enfolded in each region, and the pulse explicates it.
  - **Two-scale cut:** `out/1045_implicate_two_scale.mp4` (**36 s**) joins the
    ambient room intro, the `1044` two-slit toggle, and the room return. The
    room carries the whole-field unfoldment; the chamber carries the form and
    the which-path measurement. `scripts/implicate_two_scale_cut.py` rebuilds
    it.
  - **Level-first contour cut (rejected):** `out/1048_level_unfold.mp4` is cut.
    The warped depth contours read as a filler veneer, not the level's own
    implicate order. The level-first direction moved to the forest blueprint.
  - **Holon-blueprint forest:** `out/1049_forest.mp4` (**8 s, 1280×720,
    24 fps, no text**). `run_forest` authors a `HolonBlueprint`: 24 parts
    (ground, a 14-slot recursive tree bank, one grass patch, one firefly
    swarm, eight rocks, one sky light) project into 3,205 `HolonRegion`s, 945 capsules, 89
    spheres, 15 lights, 300 fireflies, and a 353,392 B packed complex. A tree
    is one `HolonForm::Tree` part with a curved trunk, two branch levels, a
    crown clump, and leaf clumps at the tips; the projector expands it into
    tapered capsules with a smooth-union blend and bark relief. The complex
    projects 3,031 blocked cells into the GI support; the A/B against the
    triangle voxelization is visually identical at this scale. p50 **20.44
    ms**, p95 **23.14 ms**. The leaf vocabulary is still capsules and spheres;
    leaf cards, bark micro-form, and a terrain ground part are the next
    geometry rungs. The structural next step remains a curved-form plane set
    and a per-pixel complex resolve; today the complex is consumed through its
    coarse support, while fireflies remain `RoomLight` + billboard
    projections.

## P2 — Maintenance

- [ ] `DEMO3D_SWEEP_JOBS=1 ./scripts/demo3d_sweep.sh ./target/fast/demo3d 240`
  after every merge; record **51/0** (includes `--prespace`, `--prespace-outdoor`,
  `--enfold`, `--contacts`, `--pilot-body`, `--twoslit-story`, `--glass-dark`,
  `--matter-light`, `--field-window`, `--light-flight`). `JOBS=3` is not safe on
  this NVIDIA driver after a shader edit: `--audit`, `--cloth`, `--legible`,
  and `--horizon` deadlocked at 0% GPU; each passes solo in 5–12 s. The 51/0
  gate is 47 parallel passes plus those four solo passes on the same binary.
- [ ] Suites `dzog-play` / `rheo-dzog` / `rheo-dzog-render`; record
  **103 / 319 / 215**; fixture parity **0 px**. Warm times: **~8 / 9 / 4.5 s**.
  Target a module (e.g. `cargo test --profile fast -p rheo-dzog --lib bohm::`)
  for iteration; keep the full suites for the gate.
- [ ] Timing probes `--support`, `--debris`, `--material` warm 8 steady-state
  frames before the p95 sample; the gate stays 16.7 ms. This removed the
  post-clean clock-ramp flakes without lowering the budget.
- [ ] One ledger row per elevation/demo stage with the measured number and the
  artifact. Prune `/mnt/storage/opencode` and `/tmp/opencode`; keep the tree
  under 10 GB.

## Frozen

- Video→3D: pipeline + verifier kept, no new work.
- Open reconstruction items (reflectance channel, dynamic body in the observed
  path, cross-view blend) wait.
- No photorealism chase, no genre features, no new probes for their own sake.

## Resume here (after a power loss)

1. Build: `cargo build --profile fast -p dzog-play --bin demo3d`.
2. Read `docs/whitepaper.md` §3.6 and this file.
3. **P0.1 is done** for the support grid (room and outdoor bit-exact); the
   terrain heightfield into the complex is the remaining edge.
4. **P0.2 is done** for the structural record: the SimClock stamps the
   unfold, per-region provenance is carried, and absent clocks/sections are
   labelled.
5. **P0.3 is done** for the common-mode law: 3D `PilotField` guides capsules,
   projectiles, bulk, cloth and the swarm; internal velocity is preserved.
6. **P0.4 is done** for the current-generation record: per-region origin,
   generation, last_used, age; per-pixel projection; `--bot` mismatch 0.
7. **The P0 and P1 ladders are done.** The public cut is
   `out/1031_light_tof.mp4` (30 s, no text): the demo3d room's first-arrival
   phase contours, the lamp flash, the pulse crossing each surface in causal
   order, the glass volume lagging, the steady room, and the same wave running
   back to the lamp. The captioned `1025`, three-act `1028`, and depth-edge
   `1029` are review experiments; the specialist pilot story is
   `out/1019_twoslit_story.mp4`. Next: P2 maintenance and a one-person visual
   review of `1031`.
8. The demo P1.1 (the pilot-wave story) can proceed in parallel;
   it uses the existing `bohm.rs` and `--twoslit-chamber`.
9. The honest boundary: the implicate is not a visible form; the demo shows the
   relationship, not the implicate itself.
