# ZogCraft tasks — Z0 foundations

> Started 2026-12-24. Game plan: [`README.md`](./README.md).
> Engine design truth: [`../docs/whitepaper.md`](../docs/whitepaper.md).
> Engine contract: [`../AGENTS.md`](../AGENTS.md).
> Engine ledger: [`../tasks.md`](../tasks.md).
> Engine seams: [`ENGINE_SEAMS.md`](./ENGINE_SEAMS.md).

**Mission (Z0).** Stand up ZogCraft as its own game crate over the one field, extract the minimum engine-generic seams that today live in demo code, and prove one deterministic headless causal loop on a single valley cell:

> cut → support/coherence change → active-information hinge → collapse → settle / re-enfold → guidance update.

No polish, no content pack, no new engine ontology. Z0 ends when that loop runs from a seed and a command log, and a fresh gate proves it.

**Rules checked on every slice**

- Engine crates never depend on `zogcraft`; `zogcraft` never imports `dzog-play::demo3d`.
- Game logic, policies, tools and scenario data live under `zogcraft/`.
- The renderer sees geometry, material and provenance — never `Castle`, `Unit`, `Hearth`, `Loom` or `Thrall`.
- No HP/health/damage-point field for structures or castles; collapse is support.
- One clock; no per-object timers; one support for physics, light, walk and guidance.
- Honest labels: observed / inferred / built provenance stays distinct; no "quantum simulation" copy.

## Tasks

### Z0.1 — Crate scaffold and dependency charter

- [x] Create package `zogcraft` at `zogcraft/crates/zogcraft` (lib + bin) and add it to the root workspace members.
- [x] Depend on engine crates only (`rheo-holomovement`, `rheo-dzog`, `rheo-dzog-render`; any generic presentation dependency only after Z0.8).
- [x] Module skeleton: `digest`, `seed`, `guidance`, `law`, `sim`; binary `zogcraft`; scenario assets under `zogcraft/scenarios/two_keeps_v0/`.
- [x] Gate: `cargo build -p zogcraft` and `cargo test -p zogcraft` pass; `cargo tree -p zogcraft` has no cycle; `rg 'demo3d' zogcraft/crates` is empty; no engine crate lists `zogcraft` as a dependency.

### Z0.2 — Engine seam extraction (generic, no ZogCraft names)

Current problem: the structural coherence law and lifecycle record live in demo code (`crates/dzog-play/src/demo3d/structure.rs`, `.../unfold.rs`) and read the renderer's `Panel`. ZogCraft must not import demo3d.

- [x] Move the pure structure law into `rheo-dzog` (`structure_field.rs`) over `StructuralMember { min, max, material, source_index }`, keeping `StructureState`, the `R` relaxation, degree-0 active-information `Q`, `cohesion_gamma` and the dimensionless collapse ratios.
- [x] Move `UnfoldHandle` / `FoldState` / `UnfoldTelemetry` into `rheo-dzog::unfold` as a generic lifecycle record.
- [x] Adapt `demo3d` to call the engine copy (thin panel adapter in `demo3d/structure.rs`, re-export in `demo3d/unfold.rs`; no duplicated law).
- [x] Record the public engine API list ZogCraft may use in `zogcraft/ENGINE_SEAMS.md`; mark gaps instead of reaching into demo modules.
- [x] Gate: the extracted law has no `Panel` / renderer dependency; the extracted `StructureField` and `active_information_q` tests live and pass in `rheo-dzog`; `demo3d::structure::tests::implicate_field_detects_outbuilding_compromise_and_tilt_direction` passes through the adapter.

### Z0.3 — Valley seed and scenario schema v0

- [x] `zogcraft::seed`: `ValleySeed` v0 as serde JSON — bounds, ground datum, two `CastleRecipe`s (Hearth and Loom anchors, wall/roof/hearth/loom parameters, material palette), bridge, facing, seed; content-addressed digest (`sha256`).
- [x] Deterministic initial unfold into game-world records: structural members, material sections, support anchors, spawn points.
- [x] Commit `zogcraft/scenarios/two_keeps_v0/seed.json` and its golden digest in `expected.json`.
- [x] Gate: same seed → byte-identical world digest; changing one recipe relation changes the digest; non-finite, out-of-bounds or overlapping anchors refuse; no mesh asset dependency.

### Z0.4 — One clock, commands, deterministic replay

- [x] `MatchClock` with fixed simulation dt (`1/120 s`); `Command` list (Cut, Strike; Shape/Reinforce placeholders returning `CommandRejected`); authoritative state digest per tick (`zogcraft-match/1`).
- [x] Headless mode: `zogcraft --scenario two_keeps_v0/seed.json --script script.json --ticks N --manifest out.json`. Seed + command log is the whole replay; no wall-clock reads in `law`/`sim`.
- [x] Gate: two runs of the same seed + script produce identical digest chains and event ledgers; manifest round-trips; 14,400-tick idle replay with no drift or panic; `Instant|SystemTime|rand` absent from non-bin source.

### Z0.5 — Castle structural law (Hearth/Loom, no HP)

- [x] Game-level `CastleState`: faction, `Hearth` / `Loom` member indices, castle component linkage; `coherence` is a derived summary of `StructureState` (`anchor_ratio`, `support_ratio`, `roof_support`, `corner_support`).
- [x] `weakest_hinge` carries the field's `locus_q` and `tilt_dir`; support edits recompute it. Loom destruction stops production; Hearth loss is defeat.
- [x] Gate: stable keep stands indefinitely (2-minute idle, 14,400 ticks); cutting a footing moves the hinge toward the void and schedules collapse; no HP/health symbol in `zogcraft/crates/zogcraft/src`; collapse happens only through the support law, never a timer.

### Z0.6 — Guidance field and unit kernel (headless)

- [x] One guidance potential per faction over the shared support from own spawn to the enemy's weakest hinge, recomputed when support changes. Units are field processes on the one clock: faction, form/material, position, guidance follower; spawn from the Loom through game law.
- [x] No waypoint list or pathfinding mesh; movement follows the negative guidance gradient plus support/collision. Reachable-component goal snapping prevents an interior pocket from capturing the goal.
- [x] Gate: barrier blocks the route; a breach opens a route through it after the next support recompute; units stay on reachable support cells (unit/unit and unit/debris physical contact deferred to Phase 2); no per-unit timers; deterministic from seed + script.

### Z0.7 — Two Keeps headless causal loop

- [x] Scripted `two_keeps_v0` scenario: idle keeps stand; a cut on one footing opens a void → support relax → hinge moves → collapse → `MatterField3D` settle → residual re-enfold → guidance updates → enemy unit route updates → Hearth collapse ends the match.
- [x] Wire through public engine APIs (`rheo_dzog::structure_field`, `rheo_dzog::matter_field`, `rheo_dzog::residual`, `rheo_dzog::unfold`) — no copied demo implementation.
- [x] Gate: event ledger records each link (`cut`, `support_delta`, `hinge_moved`, `collapse`, `defeat`, `guidance_update`, `refold`); 2-minute idle run stays standing; a short cut moves the hinge without collapse; deterministic replay green; metrics recorded. (Unit attacks and non-structural ornaments are Phase 2 content.)

### Z0.8 — First viewport and player tool hook

- [x] Minimal `zogcraft` window over the one field renderer (`RoomRenderer` / `FieldComplex` projection + GI) on `two_keeps_v0`: WASD/QE free camera, arrow-key look, `F` strike tool injecting the same `Command` as a script, `Esc` close. No `demo3d` modules imported. Headless still path uses the same `build_scene` + `prepare_view`.
- [x] Gate: `view::tests::authored_scene_validates_and_has_both_keeps`; `view::tests::aim_strike_projects_a_command_that_matches_script_replay` proves the tool command and scripted replay share one event ledger and digest; stills captured `out/1448_zogcraft_two_keeps_first_view.png` (intact) and `out/1449_zogcraft_two_keeps_collapsed.png` (after collapse); window smoke launch (`timeout 3s ... --window`) stayed alive without errors; first bench p95 2.58 ms at 1280×720 and 2.38 ms at 1920×1080 (headless `ViewBench`, measurement only).

### Z0.9 — Foundation gate and ledger

- [x] Add `zogcraft/scripts/zogate.py`: `cargo test -p zogcraft --profile fast`, headless replay determinism, Two Keeps expected digests/event order, 2-minute idle replay, viewport still + bench, boundary greps, and a JSON report under `/mnt/storage/opencode/zogcraft/foundations_gate.json`.
- [x] Update the status table below with measured evidence; list gaps honestly.
- [x] Gate: one command (`python3 zogcraft/scripts/zogate.py`) returns green including the viewport still/bench from a warm checkout; report `foundations_gate.json` is `pass: true`.

## Z0 evidence (2026-12-24)

Gate report: `/mnt/storage/opencode/zogcraft/foundations_gate.json` — **pass** for `cargo_test` (24 tests), `build`, `two_keeps_replay`, `idle_2min`, `living_war_replay`, `viewport_still`, `viewport_bench`, `boundaries`.

```text
seed_digest    1e5cf9beb95575ee9fc7c17d8ea00413bc916641587df4e6f3e24c52d5723c03
world_digest   022896350ee229e6c4f259bda5ef82545cf7a4c6681e88a9e1a6e7e560680803
script_digest  be0f8358136e53b5762a0a0f79187541318097107f58f0a8791a9f4510de2a52
final_digest   f88596ce8a68772feae05e61091b1d1b06480c329cba28ee47985a83e46db82d
two_keeps      events: unit_spawn×2, cut, support_delta, hinge_moved, collapse,
               support_delta, defeat, unit_dissolved, guidance_update, refold
               outcome: Cobalt wins, tick 1; residual_rubble 23; collapses 1; refolds 1
idle_2min      ticks 14400; deterministic; outcome none; collapses 0; refolds 0; units_spawned 6
               final_digest 4d556fcb562f6d7204c6d2aa32712c80ae8a0eb6a193de631df83903e9a3e4e0
zogcraft tests 22 passed; demo3d structure adapter test passed
viewport       still: out/1448_zogcraft_two_keeps_first_view.png (intact),
               out/1449_zogcraft_two_keeps_collapsed.png (after collapse)
               bench: 640x360 p50 4.19 / p95 4.42 ms (10 frames)
window         smoke launch 3 s no error; tool/script ledger equality unit test
```

Measured `ms_per_tick`: ~0.15–0.56 ms depending on active body count (400-tick scripted run, warm fast build), ~0.006 ms (14,400-tick idle run). Viewport bench numbers exclude first-frame shader/JIT warm-up; they are warm steady-state measurements, not a cold-start claim.

## Status

| Task | State | Evidence |
|---|---|---|
| Z0.1 crate scaffold | [x] | `cargo test -p zogcraft` (10 tests), workspace member added, no demo3d imports |
| Z0.2 engine seams | [x] | `rheo-dzog::structure_field`, `rheo-dzog::unfold`; demo adapter test passes |
| Z0.3 valley seed | [x] | `seed.json`, `expected.json`, deterministic digest round-trip |
| Z0.4 clock/replay | [x] | fixed 1/120 dt; identical tick digests + events; 14,400-tick idle replay |
| Z0.5 castle law | [x] | derived coherence; hinge movement; collapse; no HP field; adapter test |
| Z0.6 guidance/units | [x] | barrier/breach guidance test; unit spawn/guidance; deterministic routes |
| Z0.7 causal loop | [x] | `final_digest 1688…`; ordered chain incl. refold at tick 313 |
| Z0.8 first viewport | [x] | stills 1448/1449; window smoke; shared tool/script ledger test; p95 recorded |
| Z0.9 gate/ledger | [x] | `zogate.py` green including viewport still + bench; report pass |

## Post-Z0 — Living war + field combat (2026-12-24)

- [x] `MatchRules` passive/war rules; unit attack cadence derived from the one global tick and unit id (no per-unit timer).
- [x] **Unit forms as field roles:** Thrall strikes the nearest enemy wall; Sapper reads enemy active-information `weakest_hinge` and strikes the wall nearest that hinge; Mender follows its own castle's weakest hinge and fills a cut void via `Command::Reinforce`.
- [x] Units act through the same `Command` → `apply_command` path as script/player; support, voids, event ledger, guidance and `world_revision` all flow through the one field.
- [x] **Field-interference combat:** a unit's coherence is derived from its castle's structural coherence (`R`) × form weight × local friendly support; enemy coherence pressure within the contact radius cancels the weaker excitation, which re-enfolds into `ResidualStore` (no stored damage counter).
- [x] **Whole-coherence cascade:** when a castle falls, its remaining units lose their coherence source and re-enfold (`UnitDissolved`).
- [x] Wall-breach guidance test: a breach through the enemy wall changes the snapped target and recomputes the route (`wall_breach_opens_a_route_through_the_enemy_wall`).
- [x] `--war` CLI mode; window steps simulation one tick per redraw and rebuilds the view scene on `world_revision` (attacks/collapses/unit changes show up).
- [x] Living-war replay gate: both factions land ≥2 strikes, Reinforce occurs, units dissolve, forms cover Thrall/Sapper/Mender, one castle collapses, rubble re-enfolds, identical digest chain/events on repeat.
- [x] War stills: `out/1450_zogcraft_war_collapsed.png`, `out/1451_zogcraft_war_forms.png`.

**Measured evidence (war, 3000 ticks, empty script):** outcome **Amber wins**, Cobalt's Hearth fell at tick **1980**; 236 events; 17 cuts; 11 reinforces; **4 unit_dissolved** (1 field-combat + 3 whole-coherence collapse cascade); 7 units_spawned (Thrall/Sapper/Mender cycle); residual_rubble 11; final digest `9361bc9bafba7e50ba0019204794cf5c55c6d1ba61928f58c71eaaad6407ca36`; deterministic repeat. `zogate.py` includes `living_war_replay` (pass) and all 8 checks pass; `cargo test -p zogcraft` **15 passed**.

### Simplification pass — two keys (2026-12-24)

- [x] Player craft is now exactly two aimed actions: `F` Strike (`aim_strike` → `Command::Strike`) and `R` Mend (`aim_reinforce` → `Command::Reinforce`). No inventory, hotbar, build menu or material book.
- [x] Window opens directly into the living war (`--window` defaults to war rules), shows outcome/controls in the title, steps the simulation each frame, and rebuilds the scene on `world_revision`.
- [x] Tests: 16 passed (`aim_mend_emits_the_reinforce_command` added); window smoke alive 3 s; `zogate.py` all checks pass.
- [x] README/build plan marked simplified: Shape/Kindle/material UIs are cut from player scope; only what sharpens the live diorama stays.

### Viewport depth, Phase 1 destructibles & showcase video (2026-12-24)

- [x] **ProcessRecord integration + capsule viewport:** `zogcraft::process` projects every unit (free actor, `Moving`, deterministic gait phase from `ProcessClock`) and each intact castle's Loom (`Animated` emitter) into one validated `ProcessSet` with explicit built provenance (`NewInstance`/`TemplateGrammar`). `view::capsules_from_processes` paints humanoid capsule silhouettes (Thrall spear, Sapper maul, Mender glowing staff) plus Loom orbs; units/debris leave the static panel list. `ProcessSet` encode/decode/replay test passes.
- [x] **GPU `fracture_wave` debris in the loop:** `view::fracture_section` builds one `GpuFractureSection` from authoritative `MatterBody` poses (`ShardPoseGpu`), `ShardTemplateGpu` per body (spawn rest center, material-law index, synthetic material slot, thin-axis plane code so rest-anchored patterns stay on wall faces), `WaveSeedGpu` per shatter/collapse and `FractureLawGpu::from_material` for the palette. Sleeping bodies use bound rest poses (zero snap).
- [x] **Phase 1 destructibles (one material record):** `MaterialKind` adds `Iron`, `Glass`, `Cloth`, `Earth` sections (metal, dielectric, weave, concrete forms); seed schema adds optional `roof_material`, non-structural `ornaments` (`banner`/`window`/`gate`/`earth`) and valley `earth` blocks. `two_keeps_v0` now has timber roofs, 3 ornaments per keep and 2 earth berms. Any cut void hitting a non-structural prop shatters it once into material-law sub-shards (`PropBroken` event; `spawn_prop_debris`: glass 6 wedges, cloth 3 strips, iron 4 chunks, earth 8 chunks) with material-derived restitution/friction/drag; earth digging carves the guidance blocker and opens the route. Collapse bodies include roof/ornaments and read the same material contact fields.
- [x] **Showcase video recorder:** `zogcraft --scenario ... --script ... --video out.mp4 [--frames N] [--fps 30] [--width W] [--height H]` renders headless frames through `VideoView` (ProcessSet capsules + GPU fracture, rebuilds static complex only on world revision) with a smooth 8-key `showcase_camera` and pipes AV1/yuv420p + silent AAC to ffmpeg. Script `scenarios/two_keeps_v0/war_showcase_script.json` adds 8 player strikes (2 earth, 2 windows, 2 gates, 2 banners).
- [x] **Verified:** `cargo test -p zogcraft` **22/22** (new `process_projection_validates_encodes_and_replays_deterministically`, `fracture_section_projects_authoritative_matter_bodies_and_process_set_validates`, `destructible_materials_shatter_and_earth_dig_opens_route`, `collapse_debris_carries_roof_and_ornament_materials`, `hud::tests::*`), `python3 zogcraft/scripts/zogate.py` **pass** (all 8 checks; `two_keeps` final digest `f88596ce…`, `living_war_replay` Amber wins tick 1980 final digest `ac3df1e0…`, 640×360 p95 3.56 ms). Recorded `out/1453_zogcraft_living_war.mp4` (720 frames, 1920×1080 @ 30 fps, 24.0 s, AV1 Main yuv420p + AAC stereo, 9.5 MB; 329 events, 8 `prop_broken`, 1 collapse tick 1980, 1 refold, 64 bodies, final digest `72965d0714ce562be8e8eab14ef9e5cddbbea9b6362871e73cdd388e766d5dbc`; frames `t0.4`, `t3.0`, `t8.4`, `t11.5`, `t16.6`, `t20.5`, `t23.4` inspected).

- **ZogCraft presentation polish (2026-12-24):** added roof battlements (`Cornice`/`Merlon` non-structural ornaments on both keeps), a deterministic rolling-hill valley `Terrain` heightfield replacing the flat ground panel, golden-hour sky/cloud veil via `gi_moment` + tuned sky/exposure, retimed 8-key showcase camera, an observer-viewport HUD (`zogcraft::hud`: title, live tick/units/debris/collapse/refold telemetry, lower-third beat captions) uploaded through `PresentationRecord` screen layers, and a deterministic procedural soundtrack (`zogcraft::audio`: wind/drone bed, per-material impact voices, collapse rumble, mender chimes, refold swell, fades/limiter) synthesized from the event ledger and muxed as AAC 128 kbps with ffmpeg fade-in/out. Fixed engine `MatterField3D::rebuild_static_hash` to iterate sorted static body ids (HashMap seed caused cross-process replay nondeterminism with larger debris counts; new `static_rebuild_is_order_independent`, `matter_field` 6/6, `demo3d::masonry` 9/9). Also added an opening full-frame title card (`hud::title_layers`, fades out into the live HUD), a subtle ffmpeg color grade (`eq` contrast/saturation + soft vignette), a four-chord pad progression with a soft low pulse under the procedural soundtrack, and retimed player strikes to start after the title. `cargo test -p zogcraft` **24/24** (audio, HUD + title-card tests), `zogate.py` **pass** (640×360 p95 4.42 ms); recorded `out/1455_zogcraft_living_war_trailer.mp4` (1440 frames, 1920×1080 @ 60 fps, 24.0 s, AV1 Main yuv420p + AAC stereo 44.1 kHz, 16.2 MB; 310 events, 8 `prop_broken`, 1 collapse tick 1980, 1 refold, 64 bodies, final digest `a3559d9780732e16f8c14a7527e0eaceac94eb9e54140285022a4efbe31e6efe`; audio mean `-19.6 dB`, peak `-2.2 dB`; title card + frames `t1.35`, `t4.2`, `t11.6`, `t16.6`, `t20.5` inspected).

## Deferred beyond Z0 / war slice

- Fire / wetness / quench, shared cloth-shell deformation and wetness residuals.
- Unit-vs-unit physical contact through `MatterField3D`, finer tactical policies/formations, 10-minute idle diorama soak (Phase 2).
- Structural-gesture build UI, seed sharing, multiplayer, infinite streaming (Phase 2/3).
- Any engine semantics change beyond extracting the generic laws already installed.

## Reference API map

- `rheo_dzog::matter_field::MatterField3D` — 3D debris/unit contacts.
- `rheo_dzog::process::ProcessRecord` — process normal form (not yet wired into ZogCraft units).
- `rheo_dzog::material::MaterialSection` — material law (structure, optics, fracture).
- `rheo_dzog::structure_field::{StructureField, StructuralMember, StructureState, active_information_q}` — structure law.
- `rheo_dzog::unfold::{FoldState, UnfoldHandle, UnfoldTelemetry}` — lifecycle law.
- `rheo_dzog::residual::{ResidualStore, RubbleRecord}` — bounded re-enfold records.
- `rheo_dzog_render::level::FieldComplex` — panels-to-observed projection for the viewport.
- `rheo_dzog_render::room::{Panel, RoomScene, RoomRenderer}` — render carrier (Z0.8).
