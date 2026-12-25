# ZogCraft engine seams

**Purpose:** the public engine APIs ZogCraft may use, and the gaps still open.
Game logic stays under `zogcraft/`; engine crates never depend on it.

## Extracted in Z0.2

| Law | Engine home | Notes |
|---|---|---|
| Implicate structure law (`StructureField`, `StructuralMember`, `StructureState`, `active_information_q`, `cohesion_gamma`) | `crates/rheo-dzog/src/structure_field.rs` | No renderer or game type. `demo3d/structure.rs` is now a thin panel-index adapter over it. |
| Lifecycle record (`FoldState`, `UnfoldHandle`, `UnfoldTelemetry`) | `crates/rheo-dzog/src/unfold.rs` | `demo3d/unfold.rs` re-exports it. |
| 3D matter field (`MatterField3D`, `MatterBody`, `BoundaryContact`) | `crates/rheo-dzog/src/matter_field.rs` | Debris/unit contacts; floor boundary closure supplied by the game. |
| Residual rubble store (`ResidualStore`, `RubbleRecord`) | `crates/rheo-dzog/src/residual.rs` | Bounded re-enfold records. |
| Material law (`MaterialSection`) | `rheo_dzog::material` (re-export of `rheo-algebra`) | One record for structure, optics, density and fracture. |
| Process normal form (`ProcessRecord`, `ProcessSet`, `ProcessClock`) | `crates/rheo-dzog/src/process.rs` | ZogCraft units and Loom sources project into one `ProcessSet`; `view` derives humanoid capsules from it. |
| GPU fracture wave (`GpuFractureSection`, `ShardTemplateGpu`, `ShardPoseGpu`, `FractureLawGpu`) | `crates/rheo-dzog-render/src/field_scene.rs` + `fracture_wave.wgsl` | ZogCraft debris renders through the one compute wave with authoritative `MatterField3D` poses. |

## Game-law owned (not engine)

- `zogcraft::seed` — valley recipe schema and deterministic unfold.
- `zogcraft::guidance` — per-faction guidance potential over the shared support.
- `zogcraft::law` — Hearth/Loom castle state and unit records.
- `zogcraft::process` — projects units and Loom sources into engine `ProcessSet` records.
- `zogcraft::hud` — observer-viewport presenter screen layers for video capture.
- `zogcraft::audio` — deterministic procedural soundtrack synthesized from the event ledger.
- `zogcraft::sim` — fixed clock, command log, causal event ledger, replay evidence.
- `zogcraft::view` — `RoomScene` / `FieldComplex` projection, ProcessSet capsules,
  GPU fracture wave section, headless still, `ViewBench`, `VideoView`, and the
  `aim_strike` / `aim_reinforce` tools.
- `zogcraft::window` — minimal winit window over `RoomRenderer`, free camera,
  `F` strike / `R` mend tools.

Engine API used by the viewport: `rheo_dzog_render::level::FieldComplex::from_scene_sections`,
`FieldComplex::observed_geometry_pages`, `FieldComplex::set_dynamic`,
`RoomRenderer::new_sparse`, `RoomRenderer::update_with_frame`,
`RoomRenderer::set_presentation`, `RoomRenderer::render`.

## Deliberate gaps after Z0

- Player surface is two keys: `F` Strike and `R` Mend. The CLI still carries
  `Shape` as a rejected placeholder, but it is cut from player scope.
  `Reinforce` is live for Menders and the player Mend tool (removes
  intersecting cut voids).
- Unit attacks are in (`--war`): Thralls strike the nearest enemy wall base,
  Sappers target the active-information hinge wall, Menders repair a cut void
  through `Command::Reinforce`. Combat is field-interference coherence (castle
  `R` × form × local friendly support vs enemy pressure); losing units
  re-enfold into `ResidualStore`. A fallen castle dissolves its remaining units.
  Finer tactical policies/formations and unit-vs-unit physical contact through
  `MatterField3D` are next.
- Phase 1 destructibles are in: `MaterialKind::{Iron, Glass, Cloth, Earth}`
  sections; castles carry optional timber `roof_material` and non-structural
  `ornaments` (banner/window/gate/earth) shattered by cut voids into material-law
  sub-shards; valley `earth` blocks are diggable and carve guidance routes.
  Fire/wetness/quench and shared `Shell` cloth deformation remain open.
- Units project through the `ProcessSet` capsule carrier (one `ProcessRecord`
  per free unit and Loom source); debris projects through the GPU
  `fracture_wave` compute section with authoritative `MatterField3D` poses.
  Static observed topology still rebuilds on `world_revision` rather than
  incremental carving.
- Window tool smoke is manual; automated gate covers the shared tool/script
  command ledger, headless still/bench and the `--video` recorder path via a
  recorded showcase clip.
