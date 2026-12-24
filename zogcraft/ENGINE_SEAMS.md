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
| Process normal form (`ProcessRecord`, `ProcessClock`) | `crates/rheo-dzog/src/process.rs` | Game unit records are still local `law::Unit`; moving them through this normal form is a later step. |

## Game-law owned (not engine)

- `zogcraft::seed` — valley recipe schema and deterministic unfold.
- `zogcraft::guidance` — per-faction guidance potential over the shared support.
- `zogcraft::law` — Hearth/Loom castle state and unit records.
- `zogcraft::sim` — fixed clock, command log, causal event ledger, replay evidence.
- `zogcraft::view` — `RoomScene` / `FieldComplex` projection, headless still,
  `ViewBench`, and the `aim_strike` tool command.
- `zogcraft::window` — minimal winit window over `RoomRenderer`, free camera,
  `F` strike tool.

Engine API used by the viewport: `rheo_dzog_render::level::FieldComplex::from_scene_sections`,
`FieldComplex::observed_geometry_pages`, `RoomRenderer::new_sparse`,
`RoomRenderer::update_with_frame`, `RoomRenderer::render`.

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
  Finer tactical policies/formations and visual unit capsules are next.
- Units and debris project as solid panels; a projected `FieldScene` dynamic
  section for capsules arrives with the richer viewport.
- `ProcessRecord` integration for units and castles is not wired yet.
- Fracture visuals / GPU fracture wave are not wired into the loop yet;
  collapse uses `MatterField3D` bodies + `ResidualStore` re-enfold.
- Window tool smoke is manual; automated gate covers the shared tool/script
  command ledger and headless still/bench.
