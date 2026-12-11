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
- **Pre-space primary (P0.1)**: the demo renderer now derives its coarse support
  from the region/contact complex by default; `--prespace` is **bit-exact**
  (7200 cells, 0 aperture cells, 0 / 921,600 pixels). The authored support is
  the control/fallback.
- **Measured**: sweep **42/0**; suites **100 / 312 / 205**; fixture
  parity **0 px**; caustic A/B **319–711 px**; door A/B **921025 px**; swarm
  settled **1.000**, rms **0.0433**, intrusions **0**.
- **Engine repairs**: the pipeline cache key; the cloth cut rim; the material
  frame table; the holon cut removal; the provenance palette.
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
    `--support` (cut/release/collapse), `--debris` (8 settled, slots reused),
    `--holon` (wall/cut/restore) pass. Fixture parity **0 px**; sweep **42/0**;
    suites **100 / 312 / 205**. `--prespace` is now in the sweep.
  - Remaining: extend the parity to the outdoor/terrain scene and to the
    observed-bundle path; then P0.2.
- [ ] **P0.2 Unfold/enfold explicit.** Introduce the one frame operator from the
  enfolded record: observed pages + provenance + active set + clock → the
  explicit frame → the record. The one clock is the unfold/enfold cadence.
  - Files: `crates/rheo-dzog-render/src/field_scene.rs` (`PreparedFrame`,
    sections, `set_dynamic_mesh`), `room.rs` (`update_with_frame`),
    `crates/rheo-dzog/src/provenance.rs` / `event.rs`.
  - Gate: the frame → record → frame round-trips with the same provenance and
    clock; a missing record is a labelled absence; the fixture parity stays 0 px.
- [ ] **P0.3 Pilot wave for matter.** The field's phase/`Q`/`∇S` guides the
  engine's matter (bodies, capsules, cloth, beables), not only the two-slit
  module. The `Madelung`/GPE/`bohm.rs` law becomes the guidance.
  - Files: `crates/rheo-dzog/src/bohm.rs`, `crates/dzog-play/src/swarm.rs`,
    `crates/dzog-play/src/demo3d/scene.rs` (`set_swarm_agents`), the field/GPE
    state.
  - Gate: the two-slit guided/classical **1.000/0.071**; the **×2 amplitude**
    leaves the path unchanged; a body guided by `∇S`; the `--swarm` settled
    **1.000**, rms **0.0433**, intrusions **0**.
- [ ] **P0.4 Provenance as the enfolded record.** The provenance channel carries
  the whole's history/relations per region/pixel; the observed never upgrades;
  an inference is labelled; a zero-contribution pixel stays `Observed`.
  - Files: `crates/rheo-dzog/src/provenance.rs`, `room.rs`, `field_scene.rs`.
  - Gate: mismatch **0**; the zero-contribution frame; `--bot` provenance; the
    record per region (not only per pixel).
- [ ] **P0.5 Whole consistency invariant.** The contact algebra, one support,
  one provenance, one clock enforce the whole; the local forms are derived; a
  local edit that breaks the whole is rejected.
  - Files: `crates/rheo-dzog/src/holon.rs`, `room.rs`, `field_scene.rs`.
  - Gate: the relations are the same at every scale; a breaking edit is
    rejected; the one support/clock parity.

## P1 — The relationship demo (the visible chain)

- [ ] **P1.1 The pilot-wave story.** The current `out/1017` is the raw proof;
  make the story: one **hero beable** with a thick glowing trail, a **dark
  neutral chamber** (no brick), a **soft Q field** (dimmed, a few streamlines),
  **two slits**, a **screen** with accumulating fringe bars, the **classical
  control** (uniform band), and **plain staged captions** over ~20 s.
  - Chain labels: the whole (the field) → the subtle form (Q/∇S) → the explicate
    (the paths and fringes).
  - Target: `out/1019_twoslit_story.mp4` (AV1 1920×1080, 24 fps, AAC).
- [ ] **P1.2 The dark-room glass.** Invert the light: the glass is a dark
  silhouette; the caustic, refraction, shadow and Q/phase are the only bright
  forms. Show the **field-only** plate (the object removed, the field kept).
  - The object is the window; the field is the reflection; the room is lit, the
    outside dark.
  - Target: `out/1020_glass_dark.mp4` / `.png`.
- [ ] **P1.3 The one-field matter/light plate.** Matter is the field's
  distinction; light is its flux. Show the **same form** as the object and as
  its light: the silhouette and the caustic/refraction; the one field.
  - Target: `out/1021_matter_light.png` (the chain: whole → subtle → explicate).
- [ ] **P1.4 The public cut.** The three demos with the honest narration:
  the implicate is the whole, inferred; the caustic/refraction are explicate;
  the field's form is the subtle representation. Keep every measured number on
  the captions.
  - Target: `out/1022_implicate.mp4` (AV1 1920×1080, AAC).

## P2 — Maintenance

- [ ] `DEMO3D_SWEEP_JOBS=3 ./scripts/demo3d_sweep.sh ./target/fast/demo3d 180`
  after every merge; record **42/0** (includes `--prespace`).
- [ ] Suites `dzog-play` / `rheo-dzog` / `rheo-dzog-render`; record
  **100 / 312 / 205**; fixture parity **0 px**.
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
3. Start **P0.1** (pre-space primary); the gate is 0 px derived-vs-authored.
4. Then **P0.3** (pilot wave for matter) and **P0.4** (provenance record).
5. The demo P1.1 (the pilot-wave story) can proceed in parallel with P0.1;
   it uses the existing `bohm.rs` and `--twoslit-chamber`.
6. The honest boundary: the implicate is not a visible form; the demo shows the
   relationship, not the implicate itself.
