# Tasks — Scientific ECRS Program

**Active plan, 2026-11-22.** The ECRS pilot is archived at
[`docs/archive/tasks-2026-11-22-ecrs-pilot.md`](docs/archive/tasks-2026-11-22-ecrs-pilot.md).
The pre-migration snapshot is
[`docs/archive/tasks-2026-11-22-pre-migration.md`](docs/archive/tasks-2026-11-22-pre-migration.md).
The generator is now a **probabilistic inverse projection**: evidence with
covariance → relation grammar → posterior over families → held-out predictive
likelihood. Read
[`docs/brainstorming/2026-11-22-scientific-ecrs.md`](docs/brainstorming/2026-11-22-scientific-ecrs.md),
[`docs/brainstorming/2026-11-21-evidence-constrained-generator.md`](docs/brainstorming/2026-11-21-evidence-constrained-generator.md),
and [`migration.md`](migration.md).

The pilot proved the plumbing. It did not prove the inference: the family,
bands and wall planes were hand-measured, the fit was a scalar appearance
score, the wall family was changed after seeing the failure, and the 2D lift
was synthetic. No more hand-fit constants.

## C0 — Checkpoint (done 2026-11-22)

- Workspace green: `cargo fmt --check` clean; **21** generator tests pass.
- Pre-migration task list archived; source `implicatemodel` frozen at
  `b2a8a652`; migration proposal committed.
- Tag: `pre-migration-2026-11-22`.
- No code moved yet. The checkpoint is the rollback point before M1.

## Gate status (2026-11-22, current source corpus)

```text
S2  real aperture/containment/connectivity   data-limited accepted
S3  fixed captured 5-view active-view gate   data-limited accepted;
    synthetic/orbit/4-view validation PASS
S4  real mover detection                     PASS on Q2 gameplay (5.0x residual);
    agency data-limited (no intervention source)
S5  point 5/8/12                             PASS (7.98% / 2.54%);
    interval 68/95                            PASS on both (LOO);
    independent capture                       data-limited
M4  player shell and feature set              complete
M5  failed-stack retirement                   complete; umbrella archived
P4  Doom second family                        complete; data limits accepted
    P4.0/P4.1/P4.4/P4.6/P4.6b/P4.6c/P4.6d/P4.6e/P4.6f/P4.6g/P4.6h/P4.6i/P4.6j/P4.6k/P4.6l/P4.6m/P4.6n/P4.6o PASS; P4.6p free-roam variant; P4.6q/P4.6r/P4.6s/P4.6u/P4.6v/P4.6w/P4.6x/P4.6y PARTIAL; P4.9/P4.10/P4.11/P4.12/P4.13/P4.14/P4.15/P4.16/P4.17/P4.18/P4.19/P4.20/P4.21/P4.22/P4.24/P4.25/P4.26/P4.27/P4.28 PASS (P4.23 falsified); P4.2 aperture PASS,
    containment/S3 data-limited; P4.3 mover PASS,
    agency data-limited; P4.5 dense ablation PASS,
    relation F1 data-limited; P4.7 visual F1 data-limited
```

No further source data is available; the data-limited gates are closed as
explicit limits, not as passes. Synthetic and controlled negative controls
remain the admitted evidence where real data is absent.

## Baseline (pilot, frozen)

- `sources/film-run.mp4` SfM: **64/64** frames, **19,854** points, **0.466 px** median;
  gauge **0.8369 m/unit**, camera 1.6 m.
- Pavilion: hold-out ground p90 **0.197 m**, posts **0.160 m**, right facade
  **0.146 m**; left facade and roof `Unknown`.
- Fit: 41 evals/s, 24 ms/candidate; held-out still/walk.
- Synthetic side-view lift: projection **0.000 px**, edge recall **0.607** vs
  plane **0.377**, parallax **24.4 px** analytic / **23.5 px** rendered vs
  **0.00**.
- `CORPUS-1`: 2 pass, 5 `Unknown` (single-view/packed evidence gaps). Parked.

## Progress contract (P0–P4)

Guardrails: [`docs/generator.md`](docs/generator.md) §0. These are gates, not
advice. Frame parity is a diagnostic for the observed window, not the product.
Progress is a vector. Full note:
[`docs/brainstorming/2026-11-22-progress-without-frame-parity.md`](docs/brainstorming/2026-11-22-progress-without-frame-parity.md).

- **P0 Evidence fidelity** — held-out predictive NLL, coverage 68/95%, ECE,
  AUSE, relation F1; controls: fixed-family, pilot, flat plane.
- **P1 Relational visual coherence** — must-match relations, held-out cameras,
  free-roam no void/float/penetration; control: replay/textured plane.
- **P2 Playable coherence** — free body traverses, contacts, passes an
  aperture, reaches a second region, returns; control: rail/static demo.
- **P3 Dynamics/agency** — movers as modes on one support; intervention
  separates animating asset from agent; control: animated prop.
- **P4 Generalization/cost** — second family, ablations, runtime/bundle size;
  control: shuffled relations/wrong family.

A phase is done when the gate and the negative control **separate**. No scalar
total score. No new family until P1 and P2 pass.

**Crosswalk:** S0 produces the P0 baseline and controls; S1–S3 feed P0/P1; S4
produces P2/P3; S5 produces P4.

## Progress ledger

Every change records, **before** the run:

```text
date | question | change | pre-registered gate | baseline | command | seed
     | result | verdict | artifact | next
```

A task without a falsifier is not a task. No moving the gate after seeing the
result. Rejected hypotheses stay in the ledger. The live ledger is
[`docs/ledgers/progress.md`](docs/ledgers/progress.md).

## Coherence reel

Human-review material, never the gate:

```text
source | generated from held-out camera | relation overlay
free-roam 10 s | action/counterfactual sequence | failure montage
```

The reviewer scores coherence (support, traversal, occlusion, action response),
not similarity. Blinded A/B against the replay/plane baseline catches metric
blind spots.

## Migration ladder (M0–M5)

Source snapshot: `implicatemodel` `b2a8a652`. Proposal:
[`migration.md`](migration.md).

- **M0 — Audit/freeze — done 2026-11-22.** Keep/adapt/drop table,
  dependency/license appendix, and legacy bundle fixtures in `migration.md`.
  Source recorded read-only at `b2a8a652`; no code moved.
- **M1 — Bundle, metrics, CLI — done 2026-11-22.** Extract `rheo-bundle`,
  `rheo-metrics`, and the thin `rheo-cli`. Player migration moves to M4.
- **M2 — Ingest + numerical BA (S1).** `rheo-evidence`, COLMAP evidence,
  sparse SfM, true fit-only/registration and dense MVS done. Independent
  holdout: 32 fit, 20/32 registered, 5,012 observations, median 1.199 px /
  mean 1.933 / p90 4.574; shuffled supports mean 1,094.8. Conditional pose
  covariance done; full Schur-complement BA covariance done (9,257 points,
  51,731 fit observations; gauge camera/point fixed); plane primitives done
  (6 planes, support 252–1,053, residual 0.019–0.030 m). TSDF evidence,
  normals and the dominant cylinder are done; line primitives have no stable
  real support above the null and are data-limited; S2 real relations are
  accepted data-limited.
- **M3 — Geometry + relations (S1/S2).** Extract plane/primitive fitting into
  `rheo-geometry`; relation grammar into `rheo-relations`.
- **M4 — Player + scene migration (S2/S3).** Expand `dzog-play` with the
  RheoPlay menu/config/load/record shell. The `ecrs`/`fit`/`lift`
  responsibilities were migrated; the umbrella was archived in M5.
  - **Shell — done (headless).** `rheo-play` loads and validates an
    `ecrs/procedural/1` bundle, prints the menu/config (schema, fidelity,
    sections, family/relations/constraints), parses a `scene` section into a
    renderer room, and records PNG/MP4 through `RoomRenderer`. Bevy is not in
    the render path. Evidence: pavilion seed with 4 panels and 2 lights;
    320×180 frame; 4-frame AV1/AAC clip `out/298_rheoplay_shell.mp4`; cold
    176 s, warm 1.0 s.
  - **Windowed path — done.** winit + wgpu front end over the same derived
    scene and `RoomRenderer`: WASD/arrows move, Q/E yaw, space or left-click
    play/pause, R record, F reset, Esc quit; the title shows play/record state.
    `--frames N` auto-records N frames and exits; `--record-video` encodes
    AV1/AAC. Fixed wall flicker during motion by insetting derived panels 0.05 m
    inside the room AABB and caching observed geometry pages instead of
    rebuilding page residency every frame. 24-frame window clip at 480×270
    (`out/300_rheoplay_window.mp4`); mixed-size frames occur only when the
    window is resized live.
  - **Overlay + picker + swept collision — done.** An `ab_glyph` menu panel is
    drawn as a blended wgpu quad over the renderer view (headless path too):
    bundle/state, controls, frame count. `B` opens an in-window bundle picker
    (`--bundles <dir>`, up/down/enter/esc); loading rebuilds the relation scene,
    field complex and camera. Movement uses a swept AABB test (slab method), so
    a large step stops at the first wall instead of clamping through it.
    Overlay scales down inside small windows. Headless verification:
    `out/testing/overlay3/frame_0000.png`; picker scan and swept-collision tests
    pass.
  - **End-to-end scripted window — PASS mechanics.** One approved 15 s run:
    picker opened showing `control / > derived / pavilion`, selected
    `control.rheob` (different from the loaded `derived.rheob`), rebuilt the
    wider room, walked +z into the wall, and stopped at **z 7.75 against wall
    8.05** (0.30 radius). 55 frames recorded, AV1/AAC
    `out/testing/picker2.mp4`; stills `picker_list.png` and
    `picker_loaded.png`. The picker list and bundle switch are visible; the
    first run's missing-list caveat is closed.
  - **Scene-from-relations — done (schematic).** A bundle without `scene`
    derives a room from its `relations` graph: ground is required, the roof is
    the lowest horizontal plane above it, vertical half-spaces clip a 10 m
    footprint, and `evidence/poses` centers the camera. Synthetic derived
    bundle: 6 panels, 1 light, room `[-5,0,-4]..[5,4,4]`, 320×180 frame in
    0.93 s; 4-frame AV1/AAC `out/299_rheoplay_relations.mp4`. Control with
    roof 6 / walls ±8 gives `[-8,0,-8]..[8,6,8]`; a graph without ground is
    rejected. This is a lawful schematic, not a reconstruction.
  - **Game session — done (movement).** `--session` spawns a rendered actor
    capsule on the room floor, uses a third-person follow camera, swept
    collision, one fixed 1/60 s clock, and free-roam keys (W/S forward,
    A/D turn, Q/E yaw). Headless evidence: 20 frames, actor travels **1.33 m**,
    camera follows, capsule and shadow visible; AV1/AAC
    `out/302_rheoplay_session.mp4`. Window evidence: 8 frames, actor 0.27 m.
    No actions, interaction, bot or physics beyond movement yet. A one-frame
    black room appeared at frame 23 of a 24-frame run (page residency); the
    shipped clip ends at 20 and the artifact is recorded.
  - **General proximity/action + bot — done.** Three rendered objects, two
    action kinds (`Toggle`, `Cycle`), nearest-in-range selection, one session
    interaction cooldown. `E` applies the nearest action; the goal-seeking bot
    turns toward the nearest inactive object, walks, and applies in range.
    Headless bot: **3/3** interactions at frames 5 / 61 / 166, 6.68 m traveled,
    240 frames AV1/AAC `out/304_rheoplay_bot.mp4`. Window bot, 20 frames:
    `INTERACT 1/3 TOGGLE` (walking speed needs ~166 frames for all three).
  - **Pickup/inventory — done.** A fourth object carries `Pickup`; applying it
    removes the object from the rendered set and increments an inventory count.
    Headless bot: **4/4** interactions at frames 5 / 23 / 87 / 176, 8.25 m
    traveled, inventory 1, 340 frames AV1/AAC
    `out/305_rheoplay_pickup.mp4`. Window supports the same nearest-object `E`.
  - **Door/portal open-closed — done.** A fifth object carries `Door`; closed it
    blocks crossing its z plane within a 2.4 m span; open it slides aside and
    turns green. The bot prioritizes the door whenever a target lies beyond a
    closed door. Session: **5/5** interactions at frames 5 / 13 / 31 / 105 /
    186, 9.22 m traveled, inventory 1, 400 frames AV1/AAC
    `out/306_rheoplay_door.mp4`. Closed/open collision is unit-tested.
  - **Combat/damage — done.** Enemy capsule with health 3, actor health 3,
    explicit `X` attack in range, contact damage on one clock. Bot closes and
    attacks; session defeats the enemy with actor HP 2/3 in 180 frames,
    AV1/AAC `out/307_rheoplay_combat.mp4`.
  - **Projectile — done.** `G` fires a straight bolt on the one clock:
    2 s life, 0.35 m hit radius, room-bound despawn, 1 damage. The bot holds
    4.5 m and fires; 3 hits defeat the enemy. Window binds `G`; headless
    `--projectile`. Session: HP 3/3, enemy 0/3, 180 frames AV1/AAC
    `out/309_rheoplay_projectile.mp4`. Motion/hit unit-tested.
  - **Attack animation — done.** A weapon capsule extends from the actor's
    hand and a muzzle flash appears for 0.18 s, driven by the combat phase
    (one clock, not a per-object timer). Projectile session: HP 3/3, enemy
    0/3, 180 frames `out/309_rheoplay_projectile.mp4`; melee swing: HP 2/3,
    enemy 0/3, 180 frames `out/310_rheoplay_attack_anim.mp4`. Weapon
    extension/flash unit-tested; combat dynamic objects now render outside
    the interaction set.
  - **Continuous control — done.** A `Control` record carries forward,
    strafe and turn. `SessionActor::step_control` uses it; a radial deadzone
    maps gamepad axes (left stick move/strafe, right stick turn) and session
    mouse motion. Keyboard remains the fallback. Headless `--analog` drives a
    smooth sinusoid for 240 frames, 8.29 m traveled, 3 interactions, AV1/AAC
    `out/311_rheoplay_analog.mp4`. Deadzone and half-throttle/strafe deltas
    unit-tested.
  - **Learned policy — done.** Tabular Q-learning over the five relation
    targets plus the enemy; state is actor HP, enemy alive, door open and
    completed count; completed targets are masked. 2,000 simulated episodes,
    train win **0.79** (exploration-inclusive); greedy episode **241 steps**,
    HP **2/3**, **5/5** relations, enemy **0**, 241 frames AV1/AAC
    `out/308_rheoplay_learned.mp4`. Negative control: uniform random valid
    actions win **0.12** at the same 280-step budget (median 272 steps), so the
    learned gain is completion under a tight budget, not the only way to
    finish. Deterministic policy path unit-tested; the enemy spawns in the
    forward view so it no longer sits between the actor and the follow camera.
    Visual QA: 241 frames, mean luma 142–155, no black frames or single-frame
    spikes. The controller is fixed; only target selection is learned.
  - Remaining polish: a windowed menu, individual wall panels (the builder
    uses the clipped AABB) and non-+Y gravity. These are presentation limits,
    not active gates.
- **M5 — Retire the failed stack — done 2026-11-22.** `crates/dzog-generators`
  moved to `docs/archive/dzog-generators-2026-11-22`; `demo-gen1.sh` archived
  beside it. The workspace has 14 members, no umbrella; the failed
  `rheo`/`rheo-learning`/`rheo-hd`/game code is absent. History remains in git;
  the full workspace test gate is green after the removal.

## P4 — Doom second-family pilot (planned)

Source: `sources/doom_gameplay_raw.webm` (70 s, 854×480, 29.97 fps). It has
rooms, corridors, doors, dark areas, enemies and projectile combat, with HUD
and weapon overlay. The target is **relationally coherent and procedurally
Doom-like**, not a pixel/sprite clone.

- **P4.0 Gait / observer locomotion — done.** Distance-driven gait phase
  (1.4 m stride), speed-scaled bob/sway, and a 1.6 m first-person observer
  (fov 70°) on the one clock. `V` toggles first person in the window;
  `--first-person` in the headless path. Clip: 240 frames, 8.29 m,
  3 interactions, `out/312_rheoplay_gait.mp4`. No per-object timer, no Doom
  branch.
- **P4.1 Source audit — done.** Doom 44–54 s, cropped to the top 360 rows
  (HUD/weapon removed): **60/60** registered, 3,737 points, median 0.570 px /
  p90 1.544; dense 60/60 at 854×360; TSDF 384³ at 0.182 m. Four stable sparse
  planes (three vertical + floor) and six dense planes. Viable second family.
- **P4.2 S2/S3 evidence — done; containment/S3 data-limited.** Dense Doom gives **1 bounded aperture
  of 2.00 m vs 0 in the structure-preserving null**; this is a real S2
  aperture PASS. Containment/connectivity remain open (`Unknown`, data-limited).
  Occlusion-aware active views: 5-view 0.665 vs 0.652, gain 0.013; no S3
  headroom in this segment.
- **P4.3 S4 evidence — done; agency data-limited.** Doom tracker: 5 samples,
  `translation`/`animating_asset`, motion [20, −18] px, residual 7.52 px,
  **3.58×** > 3×, confidence 0.909. A second real family admits the same mover
  form; agency remains observational/data-limited.
- **P4.4 M4 level — done.** Generic key→locked-door→enemy→exit mission on
  the one support: `Pickup`, locked `Door` (span 5.0 m, radius 1.5 m),
  `Projectile` combat, `Exit`. First-person gait. Bot completes in **420
  frames**, 8.65 m, 3 interactions, HP 3/3, enemy 0/3, AV1/AAC
  `out/313_rheoplay_mission.mp4`. Locked-door key test; no Doom-specific
  branch, texture or sprite.
- **P4.6 Doom-derived two-room/corridor — done.** Dense Doom relations
  (`relations_dense`) packed as an `ecrs/procedural/1` seed with an explicit
  inspired scene: near room, 20×20 m shell, partition/door at z−1, corridor
  z−1→−5, far room to the red door, wall ribs, crates, pillars, three coloured
  lights. Panel collision (`resolve_panels`) makes the partitions real
  barriers. First-person mission completes: **720 frames, 20.32 m, 3
  interactions, HP 3/3, enemy 0/3** `out/315_rheoplay_doom_corridor.mp4`.
  No texture or sprite. The visual pass includes a first-person viewmodel
  (the same weapon relation, closer to the eye).
- **P4.6b Dense-wall completion — done.** The dominant vertical family is a
  45° plane repeated at offsets −24.5…−22.9 with a floor. Rotating to that wall
  frame makes the observed wall Z=23.6; the camera envelope and plane support
  infer the opposite wall at Z=−5.9, sides X=−5.2…4.2 and a 3.2 m ceiling.
  The room is closed by an inferred partition/corridor, not an explicit box.
  Panel collision applies. Mission: **520 frames, 22.32 m, 3 interactions,
  HP 3/3, enemy 0/3**, `out/316_rheoplay_doom_wall.mp4`. This is the generator
  completing unseen closure from seen structure; provenance remains
  `inferred`/`inspired`.
- **P4.6c Hostile agent chase — done.** The enemy now closes on the actor at
  1.2 m/s with panel collision and contact damage, all on the combat clock.
  The wall-frame corridor mission completes in **560 frames, 22.25 m,
  HP 2/3, enemy 0/3** `out/317_rheoplay_doom_chase.mp4`. The player takes one
  contact hit before the projectile kill; combat is no longer a static target.
- **P4.6d Hostile ranged fire — done.** The enemy fires a hostile bolt on the
  same clock (90-frame cadence, 1 damage) and bolts collide with panels before
  hitting the actor. HUD tracks `INCOMING`. Wall-frame mission: **600 frames,
  22.25 m, HP 1/3, enemy 0/3** `out/318_rheoplay_doom_fire.mp4`. The player
  barely survives; combat now has both approach and ranged pressure.
- **P4.6e Surface/monster/weapon style pass — done.** The wall-frame
  corridor now has 38 panels: wall ribs, hazard stripes before the door, a
  green slime pool, computer-screen emissive panels, red door frame, crates
  and ceiling light strips. The enemy is a procedural body (torso, head, horns,
  emissive eyes, arms, gait legs, attack lift), not a capsule. The first-person
  weapon is a barrel/receiver/sight/flash viewmodel. Mission: **480 frames,
  22.25 m, HP 1/3, enemy 0/3** `out/320_rheoplay_doom_surface.mp4`. No
  texture, sprite or per-game branch.
- **P4.6f Palette/dither presentation — done.** `--palette` loads an observed
  136-colour Doom palette (128 median-cut colours plus red/green/hazard accent
  anchors) and quantises the rendered frame with a 4×4 Bayer dither. No bitmap
  is sampled. The HUD is composited after quantisation with hard 1-bit glyph
  coverage and a one-pixel black shadow, so dither never touches text. Clip: 480 frames, 640×360,
  HP 1/3, enemy 0/3, `out/321_rheoplay_doom_style.mp4`; luma 38.96–109.45,
  no dark frames, max delta 13.61. Quantisation unit-tested.
- **P4.6g 2.5D sector geometry — done.** Floors are thin horizontal panels;
  the actor reads the highest one under its footprint and steps up to
  `STEP_HEIGHT` (0.35 m). Panels whose top is within step height no longer
  block collision. The wall-frame corridor gains five 0.12 m stairs, a 0.62 m
  platform, hazard nosing, side skirts and a lit exit door. Panel capacity is
  now 128 (was 64), so the scene carries 83 panels and 5 lights. The bot
  climbs from Y −0.15 to Y 0.42 and completes the mission: **520 frames,
  22.25 m, HP 1/3, enemy 0/3** `out/322_rheoplay_doom_sectors.mp4`.
  Luma 69.49–151.99 (mean 104.78), no dark frames, max delta 19.51; the
  source is 57.35–111.52, so the new sector is somewhat brighter than source.
  Unit tests cover step height and low-panel collision.
- **P4.6h Analytic panel forms and red sector light — done.** `PanelJson`
  now carries `form`, `accent`, `metallic` and `roughness`, so a panel's one
  `MaterialSection` can name corrugated sheet metal (form 5) or troweled
  concrete (form 6). Ten walls are ribbed metal and five horizontal surfaces
  are concrete; the patterns come from world position, not a bitmap. Base
  lights are dimmed and a red light at the hazard door makes a saturated
  sector. Measured: forms-only **59.45–144.67 luma, mean 93.99**; forms plus
  red sector **53.79–128.27, mean 85.05**, dark 0, max delta 20.13. The Doom
  source is **57.35–111.52, mean 93.55**, so the clip is slightly darker and
  more contrasty than source. Mission: 520 frames, 22.25 m, HP 1/3, enemy 0/3.
- **P4.6i Monster death collapse — done.** A lethal hit sets a 0.9 s collapse
  clock. The same body relation rotates about the feet, falls away from the
  attacker, dims the emissive eyes and remains as a corpse. Unit tests cover
  the collapsed silhouette and eye fade. Clip `out/323_rheoplay_doom_death.mp4`
  shows the kill, collapse and corpse. Full workspace: **674 passed, 0 failed**.
- **P4.6j Weapon family — done.** `WeaponSpec` is one data record for
  viewmodel proportions, colour, cadence, damage, speed, pellet count and
  spread. PULSE fires one bolt every 15 frames; SCATTER fires three spread
  bolts every 36 frames with a shorter, wider barrel and orange accent.
  Select with `1`/`2` in the window or `--weapon 1` headless; HUD names the
  active weapon. Scatter clip: **520 frames, luma 54.0–128.25, mean 85.0,
  HP 1/3, enemy 0/3**, `BOLTS 3`, `out/324_rheoplay_doom_scatter.mp4`.
  Cadence/barrel unit test; full workspace **675 passed, 0 failed**.
- **P4.6k Monster anatomy and pain flash — done.** The body gains a jaw, a
  brow, shoulder spikes and three claws per hand; a hit raises a pain flash
  that brightens the skin and eyes, then decays on the combat clock. Clip:
  **520 frames, luma 53.91–128.11, mean 85.15, HP 1/3, enemy 0/3**,
  `out/325_rheoplay_doom_monster.mp4`. Pain and silhouette unit tests; full
  workspace **676 passed, 0 failed**.
- **P4.6l Projectile light — done.** Each bolt contributes one `RoomLight`
  at its position: intensity 0.6, radius 2 m, yellow for the player and red
  for hostiles. The first pass (3.0/4 m) whitewashed the corridor; the
  localized value keeps luma at **54.57–128.75, mean 85.73**, dark 0, max
  delta 19.74. Scatter mission: 520 frames, HP 1/3, enemy 0/3,
  `out/326_rheoplay_doom_bolts.mp4`. `projectile_light` unit-tested; full
  workspace **677 passed, 0 failed**.
- **P4.6m Corrugated panel joints — done.** The sheet-metal form adds
  horizontal joints every 1.25 m, stronger vertical joints every 2.4 m and a
  bevel highlight, so walls read as bolted techbase panels rather than noise.
  Same material record and world-space sample; no bitmap. Clip: **520 frames,
  luma 54.58–128.67, mean 85.6, HP 1/3, enemy 0/3**,
  `out/327_rheoplay_doom_joints.mp4`. Full workspace **677 passed, 0 failed**.
- **P4.6n Bundle style data — done.** The seed schema accepts an optional
  `style` section. `WeaponSpec` is runtime data (label, barrel, muzzle,
  colour, cadence, damage, speed, pellets, spread); `CreatureSpec` carries
  skin/dark/bone/eye colours, eye emission and scale. Defaults preserve the
  PULSE/SCATTER brown creature; a second bundle with a green 0.8-scale
  creature and blue LANCE (8-frame) / HAMMER (28-frame, 2-pellet) proves the
  same corridor adapts with no engine branch. Alt clip: **luma 53.34–128.13,
  mean 84.15, HP 3/3**, `out/328_rheoplay_doom_altstyle.mp4`. The HUD is
  trimmed to seven status lines and the pain flash keeps 45% of the base
  skin; default clip `out/329_rheoplay_doom_final.mp4`, luma 53.38–128.23,
  mean 84.9, HP 1/3. Full workspace **678 passed, 0 failed**.
- **P4.6o Lean creature silhouette — done.** Torso radius drops 0.28 → 0.20,
  head 0.18 → 0.14, eyes 0.03 → 0.018; thighs/shins and upper arms/forearms
  are split joints, spikes and claws are smaller. The hit flash keeps 45% of
  the base skin so limbs stay readable. Clip: **520 frames, luma
  53.38–128.23, mean 84.94, HP 1/3, enemy 0/3**,
  `out/330_rheoplay_doom_lean.mp4`. Close-up comparison
  `out/testing/monster_compare.png`; full workspace **678 passed, 0 failed**.
- **P4.6p Level alcove variant — available; free-roam only.** A 2×2 m blue
  side room sits behind the left wall at z 2–4: raised concrete floor, blue
  screen, threshold strip, crate and two blue lights (90 panels, 8 lights,
  `doom_wall_side.rheob`). The room is verified from inside
  (`out/testing/doom_debug/frame_0000.png`), but the scripted mission camera
  passes at too shallow an angle to see through the frame. The main bundle is
  restored to 83 panels / 6 lights so the mission clip keeps its measured luma
  (53.38–128.23, mean 84.94); the side-variant clip is brighter
  (63.8–144.86, mean 97.39) and is not shipped as the main style evidence.
- **P4.6q Layered body plan — done.** `crates/dzog-play/src/body.rs` holds a
  36-segment `BodyPlan` in six data layers: Mass (3), Articulation (8),
  Armor (4), Surface (12), Detail (7), Marker (2). One `project_plan` applies phase,
  attack, death, pain, crest colours and angular LOD (0.0016 rad), then emits
  capsules. At 10 m the six claws fall below one pixel (23 sections) while
  silhouette IoU stays >0.90 at 2/5/10 m. `pickup_plan` and `torch_plan` use
  the same projector; no renderer branch sees a type. Clip
  `out/331_rheoplay_doom_plan.mp4` is visually identical to the lean clip
  (mean RGB difference 0.06), luma 53.37–128.21, mean 84.84. Full workspace
  **681 passed, 0 failed**. Gate: plan layers, LOD IoU, two non-creature uses.
- **P4.6r Armor layer and compact HUD — done.** Four steel sections (chest,
  two pauldrons, belt) form the Armor layer; the far LOD keeps them and drops
  claws. The HUD is two lines: `HP/ENEMY/WEAPON/BOLTS/IN` and
  `MISSION/EXIT/distance/interact`. Armor clip: **520 frames, luma
  51.87–128.08, mean 83.75**. Timed A/B at 640×360: armor p95 **57.54 ms**,
  no-armor p95 **55.07 ms**, **+4.49%**, inside the +5% gate
  (`out/332_rheoplay_doom_armor.mp4`; baseline `--no-armor`). Silhouette
  comparison `out/testing/armor_hud_compare.png`.
- **P4.6s Second creature family — done.** `brute_creature()` reuses the
  same 36-segment topology and projector: wider torso, heavier armor,
  shorter horns, thicker claws, amber markers, scale 1.08. Same full 29
  sections, 23 at 10 m; silhouette IoU >0.90 and family difference <0.98.
  Timed at 640×360: brute p95 **54.13 ms** vs armor **57.54 ms** (noise, not
  a regression). Clip `out/333_rheoplay_doom_brute.mp4`, luma
  51.87–128.07, mean 83.45; side-by-side
  `out/testing/family_compare.png`. The family is now **bundle-driven**:
  `style_brute.json` carries the 29-segment plan and colours, packed into
  `doom_wall_brute.rheob`; the `--brute` demo flag is removed. The style clip
  is frame-identical to the flag clip at 265/275/300, p95 **53.73 ms**, luma
  51.87–128.07, mean 83.45 (`out/334_rheoplay_doom_brute_style.mp4`). Full
  workspace **683 passed, 0 failed**.
- **P4.6t Mission anchors and enemy floor — done; level routing failed.**
  Scene JSON may pin `key`, `door`, `enemy` and `exit`; the enemy now follows
  `scene_floor_at` instead of the room base. Anchor parsing and floor tests
  pass. Two level-variety experiments failed: placing the enemy inside the
  blue alcove and opening a back room both ended at **HP 0, enemy 3,
  MISSION ENEMY** because the bot has no path planning around panels. The
  failing clips are `out/testing/doom_mission` and `out/testing/doom_backroom`
  (luma 88.2 / 80.2). The main bundle and the shipped style clips are
  unchanged. Do not claim level variety until navigation exists.
- **P4.9 Bot path planning — field follower integrated.** `nav.rs` keeps one
  geodesic potential (`NavField`); the mission uses direct seek when the target
  is visible and the potential otherwise, with an 8-step gradient lookahead.
  No per-waypoint state. The unchanged default mission is green (**22.25 m,
  HP 1/3, enemy 0/3, MISSION DONE**). The alcove mission completes:
  **28.56 m, HP 3/3, enemy 0/3, MISSION DONE**, p95 61.14 ms, 700 frames,
  `out/335_rheoplay_doom_alcove.mp4`. Level variety is now proven as a
  **mission through a second sector**; the blue-room screen is still not
  dominant in the recorded view (debug still `out/testing/doom_debug`).
- **P4.6u Guard hold and alcove mission — done.** `mission.hold` keeps an
  anchored enemy in place until the actor closes within 2.5 m. The field
  follower enters the alcove, kills the guard, returns through the door and
  reaches the exit. Luma 54.86–145.85, mean 88.92; sections 29; full workspace
  **691 passed, 0 failed**. Caveat: the mission camera enters the sector but
  the blue wall does not read strongly in the shipped frames.
- **P4.6v Creature contrast — done.** Default skin darkens to `[0.50,0.26,0.14]`,
  armor to `[0.15,0.17,0.21]`, eyes become amber `[1.0,0.35,0.08]` at 3.5
  emission, and the body pain flash drops from 55% to 35%. A chest ember was
  tried and removed: it read as a white pill, not a core. The plan is back to
  **36 sections**; body tests 8, silhouette IoU >0.90, workspace **692 passed,
  0 failed**. Close-up: `out/336_rheoplay_doom_creature_contrast.mp4`
  (320 frames, luma 52.49–128.08, mean 83.10); comparison
  `out/testing/creature_contrast_compare2.png`. p95 was not separately timed
  for the 320-frame excerpt; the 30-section mission measured 55.60 ms, so the
  29-section body does not add cost.
- **Blue-sector tuning — rejected.** Stronger blue end walls, floor wash and
  1.5× sector lights produced no blue-dominant frame and raised mission luma
  to 56.03–151.85, mean 92.42. Do not ship the contrast mission; `out/335`
  remains the level-variety evidence.
- **P4.6w Status bar — done.** The recorded HUD is a one-line 640×36 bottom
  strip (10% of the frame): procedural face, `HP`, `ENEMY`, `BOLTS`,
  `WEAPON`, `MISSION`, distance.
  It is rasterized after palette quantisation with hard glyph edges and a
  one-pixel shadow, so dither never touches text. Clip
  `out/337_rheoplay_doom_statusbar.mp4` (320 frames, 10.67 s). Full-frame luma
  48.57–110.39, mean 71.97; scene-only rows 0–280: 54.30–127.69, mean 81.30;
  p95 51.16 ms; workspace **692 passed, 0 failed**. The windowed menu text is
  unchanged; the status bar is the recorded game HUD.
- **P4.6x Detail layer — done.** A sixth data layer adds five teeth and two
  shoulder plates. Full plan **36 sections**; at 10 m the teeth and claws fall
  below one pixel (25 sections) while the plates remain. Body tests 8,
  silhouette IoU >0.90, workspace **692 passed, 0 failed**. Close-up:
  `out/338_rheoplay_doom_detail.mp4` (320 frames, luma 50.37–119.67, mean
  77.56; scene rows 0–320 52.99–127.45, mean 81.85). Comparison
  `out/testing/detail_compare.png`.
- **P4.6y Blue room visual and camera cue — partial.** A scene-data `look`
  cue turns the recording camera toward the blue wall when the actor is near
  it, without changing the actor's yaw or policy. The 700-frame mission
  completes: **28.56 m, HP 3/3, enemy 0/3, MISSION DONE**, p95 54.76 ms, luma
  52.79–140.79, mean 86.22 (`out/339_rheoplay_doom_alcove.mp4`). The scripted
  fight still happens at the threshold, so the mission frames do not show the
  blue wall clearly. A free-look frame from the same bundle
  (`out/testing/blue_debug/frame_0000.png`) shows the cyan screen, blue floor
  and blue-lit walls, proving the second room visually. Treat level variety as
  **geometry + free-look proven**, scripted-camera coverage still open.
- **P4.10 Wolf3D second style case — done.** A real Wolf3D case from the
  existing 120/100/120-frame imports: 69-colour Wolf palette, blue brick
  corridor, cyan door frames, pistol viewmodel, green mutant and HP 10, all
  scene/style/palette data. No engine branch names Wolf. The case exposed and
  fixed a real generality bug: `brick_color` hardcoded fired-clay brown and now
  uses the material base/accent. `PanelJson.pattern` and
  `style.player_health` are data. Mission: **15.51 m, HP 3/10, enemy 0/3,
  MISSION DONE**, 520 frames, p95 29.27 ms, luma 39.56–112.10, mean 70.76
  (`out/340_rheoplay_wolf3d_style.mp4`). Comparison
  `out/testing/wolf_compare.png`. This is style adaptation, not a Wolf
  reconstruction; no Wolf relation ground truth.
- **P4.11 Generator primitive audit — done.** No production Rust path names a
  game or ships a named family: the brute constructor is now test-only and the
  shipped family lives in `style_brute.json`. `docs/generator-primitives.md`
  records the primitive inventory and the honest case matrix: Doom and Wolf3D
  run from scene/style/palette data; Quake needs 3-D nav/vertical links;
  BioShock needs abilities/events; Overwatch needs team policies/hero data.
  Next primitives are `AbilitySpec`, `TeamPolicy`, layered `NavField`,
  `MovingSection`, `Trigger` — each with a second-use test and no renderer
  branch.
- **P4.12 Blake Stone third style case — done.** Downloaded 80 s of
  *Blake Stone: Planet Strike* gameplay with `yt-dlp`
  (`sources/blake_stone_gameplay.mp4`, 720p), extracted 80 frames and a
  69-colour palette. The same engine renders blue-grey tech walls, cyan door
  frames, orange banners/lighting, pistol, HP 100 and a green alien from
  scene/style/palette data only. No engine branch names Blake Stone. Mission:
  **15.51 m, HP 93/100, enemy 0/3, MISSION DONE**, 520 frames, p95 29.67 ms,
  luma 44.02–117.94, mean 66.41
  (`out/341_rheoplay_blake_stone_style.mp4`). Comparison
  `out/testing/blake_compare.png`. This is style adaptation, not a Blake Stone
  reconstruction; no relation ground truth.
- **P4.13 Wolf3D visual coherence — done.** A 19-segment guard family
  (test fixture serialized into style JSON) replaces the horned mutant:
  uniform, helmet, eyes, no horns/claws/teeth. Scene data adds cyan door trim,
  a yellow key/lock plate, wall trim strips and ceiling fixtures. Mission:
  **15.51 m, HP 3/10, enemy 0/3, MISSION DONE**, 520 frames, p95 28.49 ms,
  luma 34.17–170.24, mean 78.64
  (`out/342_rheoplay_wolf3d_guard.mp4`). Comparison
  `out/testing/wolf_guard_compare.png`. No engine branch names Wolf; the guard
  plan lives in style data.
- **P4.14 Wolf3D modern-port polish — done.** HUD colours are style data
  (`hud.accent/background/text`); weapon viewmodel side/height are
  `WeaponSpec` data (Wolf pistol centred at 0.0/1.02). The Wolf scene uses
  lighter floor/ceiling for GI bounce, gray pilasters, extra ceiling fixtures
  and a blue fill, preserving blue brick/cyan trim. Mission: **15.51 m,
  HP 3/10, enemy 0/3, MISSION DONE**, 520 frames, p95 28.38 ms, luma
  33.41–175.36, mean 86.83 (`out/343_rheoplay_wolf3d_modern.mp4`). Comparison
  `out/testing/wolf_modern_compare.png`. No engine branch names Wolf.
- **P4.15 Visible sliding door — done.** `Interactable::capsules` emits a
  nine-slat ribbed leaf for any Door action and slides it by `span × 1.3` when
  open; the collision plane stays the same interactable state. Unit test
  covers nine slats and the 2.86 m slide. Wolf mission: **15.51 m, HP 3/10,
  enemy 0/3, MISSION DONE**, p95 36.68 ms, luma 33.41–175.36, mean 90.15
  (`out/344_rheoplay_wolf3d_door.mp4`). Comparison
  `out/testing/wolf_door_compare.png`. Generic primitive, no Wolf branch.
- **P4.16 Wolf guard rifle — done.** The guard plan gains a 22-segment
  silhouette with stock, barrel and muzzle in style data. Mission remains
  **15.51 m, HP 3/10, enemy 0/3, MISSION DONE**; 520 frames, p95 35.60 ms,
  luma 33.41–175.36, mean 90.15 (`out/345_rheoplay_wolf3d_rifle.mp4`).
- **P4.17 Quake 1 style case — done.** From `sources/quake_gameplay_raw.webm`
  frames and a 69-colour palette: dark stone brick, torch sconces, low warm
  lights, shotgun, HP100, brown ogre, and a three-step stone stair plus raised
  exit platform. Door colour is `style.door` (Doom red default, Wolf cyan,
  Blake blue, Quake brown), not a branch. Mission: **14.90 m, HP 95/100,
  enemy 0/3, MISSION DONE**, 520 frames, p95 29.51 ms, luma 19.89–136.96,
  mean 55.71 (`out/346_rheoplay_quake1_style.mp4`). Comparison
  `out/testing/quake1_compare.png`. Quake verticality is 2.5D stairs/platform;
  true slopes, sky and 3-D navigation remain gaps.
- **P4.18 3D nav field — done.** `NavField` is now a surface graph: one
  walkable node per level per x/z column, connected across columns and within
  stacked treads, with step links sized by body radius. Flat/2.5D scenes are
  the one-level slice. `step_floor` folds from the base so the actor can
  descend as well as climb. Unit test climbs a 0.8 m platform over three
  treads. Quake 1 now has four solid steps to a **1.2 m** raised exit platform;
  the mission completes: **15.78 m, HP 93/100, enemy 0/3, MISSION DONE**,
  520 frames, p95 29.63 ms, luma 16.31–136.71, mean 56.81
  (`out/347_rheoplay_quake1_3d.mp4`). Comparison
  `out/testing/quake3d_compare.png`. Slopes, sky and jump/fall policy remain
  gaps.
- **P4.19 Terrace lift and body-column tests — done.** Every panel top with
  body headroom is a candidate surface, so a solid box needs no cap; cuts
  closer than a finish quantum merge. `clear_segment`, reach and support share
  the same body quanta (step height, body height), so a low tread is walked
  and a high lintel is walked under in 2-D and 3-D. Scene data can declare a
  **terrace** (start/end, width, from/to); the lift cuts it into
  `ceil(rise / STEP_HEIGHT)` lawful solid treads, so the count is derived, not
  authored. Quake 1's stair is now one terrace: **15.37 m, HP 93/100, enemy
  0/3, MISSION DONE**, 520 frames, p95 36.83 ms, luma 15.20–136.74, mean
  55.90 (`out/348_rheoplay_quake1_terraces.mp4`). Slopes, sky, jump/fall
  policy and vertical-only links (ladders) remain gaps.
- **P4.20 Presentation as data and the crypt pass — done.** The classic
  status bar is a `HudLayout::Classic` plaque (big health/ammo, face, mission
  line) over the same status record; the compact strip is unchanged. A weapon
  may declare hand-local **parts** (offset, extent, radius, colour, emission);
  empty keeps the three-capsule relation. Ammo is a real resource (one round
  per trigger pull). Stone ashlar is micro-form 7: one scale-driven block law
  for floors, walls and ceilings, no cap. Scene data carries `exposure`,
  `gi_albedo`, `volumetric`; the player uses the authored camera FOV and pitch
  and starts under the authored observer. Quake's crypt is rebuilt at
  12×6×18 m with pillars, beams, a corbel arch, an apse and one terrace dais:
  **15.92 m, HP 98/100, enemy 0/3, MISSION DONE**, 320 frames, p95 31.88 ms,
  luma 37.08–70.87, mean 49.38 (`out/349_rheoplay_quake1_crypt.mp4`). The
  geometry is still boxes; slopes, true arches, sky/void and BSP-like plan
  variety remain the gap to Quake's silhouette.
- **P4.21 Modern Doom techbase — done.** The style generator gains a
  scale-driven **tech-panel** micro-form (form 9: vertical modules, upper and
  lower accent bands, kick plate, seams, rivets), fixed **scene capsules** for
  barrels/pipes, and a full-width status bar with a centred face and 5×7 pixel
  health/ammo. Presentation data carries lift doors (`door_motion`), scene door
  width (`door_span`), dither gain, bloom, shadow budget, GI and exposure. The
  field trace is string-pulled to the last clear probe; an open door is a
  traversable relation. Doom is a modern spiritual successor, not a pixel
  replica: STARTAN-like panels, tiled floor, recessed lights, terminal
  platform, crates, nukage barrels, blue sector and a brown demon. Mission
  **21.27 m, HP 99/100, enemy 0/3, MISSION DONE**, 900 frames, 30.0 s, p95
  **54.18 ms**, luma 43.50–123.76, mean 84.01
  (`out/350_rheoplay_doom_modern.mp4`). Still missing: exact imp
  proportions, solid doors, sky/courtyard and exact STARTAN art.
- **P4.22 Humanoid creature generator — done.** `humanoid_plan(build)` derives
  45 sections from one upright skeleton: pelvis, abdomen, chest, shoulders,
  neck and skull; hip/knee/ankle and shoulder/elbow/wrist chains; feet, hands,
  jaw, brow, teeth, eyes, horns, armor and claws as layers. `PlanSegment.parent`
  names the proximal joint; the projector carries each distal pose delta down
  the chain, so a forearm follows its upper arm and fingers follow the hand.
  Presets are guard (hornless), demon and hulking brute; `examples/creature_plan`
  emits the style JSON. The Doom brute is the new 45-section plan: **21.27 m,
  HP 99/100, enemy 0/3, MISSION DONE**, 900 frames, p95 **56.21 ms**, luma
  43.50–123.76, mean 83.88 (`out/351_rheoplay_doom_creature.mp4`). Comparison
  `out/testing/doom_creature_compare.png`. The guard/person build shares the
  topology; the shipped Wolf guard clip still carries its old 22-segment data.
- **P4.23 Monster close-up mining — FALSIFIED (fireball misidentified as
  cacodemon).** `scripts/monster_scan.py` segmented single frames by HSV
  colour with a 2.5× red boost and ignored temporal divergence, so frame 109
  (a fireball/explosion) scored as a cacodemon. Superseded by P4.25.
- **P4.24 Orb creature plan — done.** The body generator gains `orb_plan`: a
  red two-capsule mass, one yellow eye in a dark socket, a wide mouth with ten
  teeth, two horns and side spikes. The Doom style uses the 20-section plan;
  the in-game enemy now matches the source reference (red orb, one eye,
  toothy mouth). Mission **21.27 m, HP 99/100, enemy 0/3, Done**, 900 frames,
  p95 **56.27 ms**, luma 43.50–123.76, mean 83.89
  (`out/354_rheoplay_doom_cacodemon.mp4`). Comparison
  `out/testing/monster_orb_compare.png`. Humanoid imp/guard plans remain on
  the same layer/projector path.
- **P4.25 Process-first holomovement entity discovery and unfolding — done.**
  `crates/rheo-track/src/holo.rs` (`rheo evaluate entities`) replaces
  single-frame colour heuristics with phase-space invariants: automatic
  screen-locked HUD/viewmodel masking (Doom 24.5%, Pac-Man 4.4%, Blake Stone
  51.4%), camera-compensated dynamic residual + motion-seed foreground
  flood-fill, local spatial saliency for world-anchored items, and HSV-Value /
  divergence / chroma transient rejection (4 synthetic control tests:
  expanding explosion, pure-red flash + bobbing viewmodel, moving humanoid,
  world-anchored pickup). `crates/dzog-play/src/unfold.rs`
  (`examples/unfold_entity`) unfolds any discovered `EntityHologram` into a
  procedural `BodyPlan` via exact metric 2-D EDT, 4-harmonic Fourier spine
  smoothing, residual articulation branches, $C\ell_{2,0}$ orientation-tensor
  pursuit, and closed-loop silhouette IoU (real video: Pac-Man Blinky 0.934
  with eyes, Pinky 0.903, Pac-Man 0.906, Doom tech lamp 0.984; 3 unit tests).
  Design note: `docs/brainstorming/2026-11-22-holomovement-entity-discovery.md`.
- **P4.26 Unified 3-D humanoid generator across Wolf3D, Quake 1, and Doom — done.**
  `HumanoidBuild` gains four generic morphological parameters (`clothing`,
  `headgear`, `jaw`, `held_reach`) over the one parent-linked upright
  skeleton, projecting uniformed soldiers, heavy armored brutes, and bare
  demons with zero game branches. Shipped 3-D examples: Wolf3D guard (38
  sections, tan uniform, steel helmet/boots, right-hand rifle; **11.58 m,
  HP 8/10, enemy 0/3, Done**, p95 **30.16 ms**, luma 35.39–117.82 mean 60.39,
  `out/355_rheoplay_wolf3d_humanoid.mp4`); Quake 1 armored ogre (51 sections,
  iron helm/cheek-guards, pauldrons, fierce jaw, heavy held weapon; **15.92 m,
  HP 98/100, enemy 0/3, Done**, p95 **30.93 ms**, luma 37.11–70.87 mean 49.53,
  `out/356_rheoplay_quake1_ogre.mp4`). Side-by-side showcase:
  `out/testing/generator_3d_showcase.png`. Full workspace **713 passed, 0 failed**.
- **P4.27 Holographic Field Bodies & closed-loop solver — done.** Fixed the
  latent centerline-plane ray-capsule bug in `room.wgsl:implicit_capsule_hit`
  (true front-surface depth and normals for rigid capsules) and extended the
  existing `capsules` buffer (`48 B → 64 B`, zero new GPU bindings) with
  taper (`radius_b`), smooth-minimum superposition / negative carving
  (`blend`), 3-octave 3-D gyroid holographic relief (`relief`), and PBR
  `metallic`/`roughness`. Tight-AABB sphere-traced `trace_holon_field` renders
  blended bodies with 4-tap tetrahedron gradient normals, 3-tap self-field
  cavity AO, and Fresnel metallic rim highlights. `humanoid_plan` now scales
  all facial, headgear, and cuirass depth strictly to `head_r`/`chest_r`,
  carves real 3-D eye sockets and fanged maws, and seats recessed eyes inside
  them. `dzog-play::unfold::solve_hologram` (`unfold_entity --solve`) competes
  `MedialUnfold`, coordinate-descent-tuned `HumanoidParametric`, and
  `OrbParametric` against the observed target (`0.65·IoU + 0.35·(1-MAE)`).
  Shipped before/after comparison: `out/testing/holon_field_before_after.png`.
  All three 3-D missions pass: Wolf3D **11.58 m, HP 8/10, Done, p95 35.65 ms**
  (`out/357_rheoplay_wolf3d_holon.mp4`); Quake 1 **15.92 m, HP 98/100, Done,
  p95 36.84 ms** (`out/358_rheoplay_quake1_holon.mp4`); Doom **21.27 m,
  HP 99/100, Done, p95 54.70 ms** (`out/359_rheoplay_doom_holon.mp4`). Full
  workspace **714 passed, 0 failed**. Design note:
  `docs/brainstorming/2026-11-22-holographic-field-bodies.md`.
- **P4.28 Implicate Sculpting (`sculpt.rs`) & Explicate Dynamic Mesh Projection — done.**
  Replaced rigid/blended enemy capsule blobs with one 4-scale implicate
  `HolonField` (`crates/dzog-play/src/sculpt.rs`: `sd_ellipsoid`,
  `sd_round_cone`, `sd_bezier_cone`, `sd_oriented_box`, plane-clipped armor
  offset law, smooth/chamfer/carve algebra, body-local micro-grain, 6-tap SDF
  cavity AO, Laplacian curvature wear) projected once via non-uniform
  head-concentrated Surface Nets + Newton zero-set projection into smooth-shaded
  `ObservedTriangle` meshes (`13k–22k` tris) and skinned per frame (<1.2 ms)
  via Clifford PGA ($C\ell_{3,0,1}$) motors on `FieldScene::set_dynamic_mesh`.
  Fixed a general-purpose `DynamicSlot` G-buffer draw-range bug in
  `crates/rheo-dzog-render/src/room.rs` (draw each live slot's exact
  `tri_base..tri_base+tri_count`, reclaim replaced slots, extend
  `triangle_limit` to `dynamic_next_tri`). Added `rheo-play --sculpt-studio`
  2-second 4-angle turntable (`out/testing/sculpt_studio_v5.png`) and
  `GeneratorStrategy::SculptedHolon` coarse-to-fine candidate in
  `unfold::solve_hologram`. Shipped before/after comparison:
  `out/testing/sculpted_before_after.png`. All three 3-D missions run **2–5×
  faster** than raymarched capsules with zero dark frames: Wolf3D **median
  8.28 ms, p95 16.57 ms, HP 8/10, Done** (`out/360_rheoplay_wolf3d_sculpted.mp4`);
  Quake 1 **median 13.21 ms, p95 41.50 ms, HP 98/100, Done**
  (`out/361_rheoplay_quake1_sculpted.mp4`); Doom **median 9.28 ms, p95 19.42 ms,
  HP 99/100, Done** (`out/362_rheoplay_doom_sculpted.mp4`). Full workspace
  **716 passed, 0 failed**.
- **P4.8 Layered generator law — standing.** A procedural geometry generator
  is a **plan** (relations/topology data) plus a **layer table** (detail data)
  projected to sections or records. The renderer never learns a kind. Apply
  where a generator has repeated parts or several detail scales: actors,
  items, anchored assets (done); weapon viewmodels, wall bays/trim, foliage
  (candidates). Do not apply it to a single primitive where one record is
  enough (a light, one panel, one sphere) — layers without a plan are
  ceremony. Gate for every new generator:
  1. plan/layers deserialize from data; default plan is deterministic;
  2. one projector emits at least two uses (e.g. creature + pickup + torch);
  3. full vs LOD silhouette/coverage IoU ≥0.90 at 2/5/10 m, with fewer or
     equal sections at distance;
  4. no new renderer branch and no `Creature`/`Item`/`Actor` name in the
     render path;
  5. section count ≤ the hand-built baseline; p95 measured separately if the
     count rises.
  Failure mode: a layer table with no plan becomes a part registry; a plan
  with no angular gate becomes section bloat.

- **P4.7 Visual/relation acceptance — data-limited.** A held-out SfM camera
  (`00059`) replayed against the wall-aligned completion gives **SSIM 0.2163,
  edge IoU 0.135, RGB MAE 65.95** on 480×202, versus 0.203/0.146/63.6 for the
  explicit box. Albedo fitting to holdout `00059` gives 0.165 (fit) / 0.191
  (holdout 00031). The source camera looks away from the observed plane family
  and there is no texture/sprite or Doom relation ground truth, so this is a
  diagnostic, not a pass. **P4.7 and the remaining Doom gates are accepted
  as explicit data limits (user decision, 2026-11-22).** The wall-frame
  completion P4.6b is the pass; no more source data is available.
- **P4.5 Generalization — done; relation F1 data-limited.** Doom is a second family
  (60/60 sparse, 60/60 dense). Dense ablation flips the bounded aperture from
  **0 (sparse) to 1 (2.00 m)**, so dense evidence is doing real work. Cost:
  SfM 0.54 min; dense 3.75 min; audit 569 MB (sparse 1.8 MB, dense 12 MB,
  TSDF 217 MB). No Doom relation ground truth exists, so relation F1 on Doom
  is data-limited; the generic mission supplies free-roam/gait evidence, not
  a Doom relation score. No second-family posterior is claimed.

Negative controls: Quake/UT99 through the same pipeline, shuffled relations,
synthetic room. The pilot is one bounded attempt; Doom’s repetitive textures,
HUD and sprites may make it data-limited.

### M1 detail

- **`rheo-bundle` — done (M1a):** the container (52-byte header, SHA-256,
  section table, zstd streaming) plus the `ecrs/procedural/1` **seed** schema:
  `evidence/poses|primitives|appearance|motion`, `relations`, `family`,
  `constraints`, `scene`, `report`, `provenance`. Legacy reader +
  **decoded-section** round-trip; seed validation rejects replay sections
  (`frames`, `level`, `scenario`, `actors`, `texture:*`, `atlas`, `rrt`,
  `shape`, `matte`, `hud`). **9 tests pass.**
- **`rheo-metrics` — done (M1b):** `frame_parity`, `frame_diff_regions`,
  mask/mean IoU, SSIM/MAE, `MetricTag`/claim audit, gate-report shape. Pure
  functions; no game/actor/HUD masks. **5 tests pass.**
- **`rheo-cli` — done (M1c):** thin `bundle pack|unpack|manifest|inspect` for
  seed and legacy containers. **3 tests pass.** `ingest`/`fit`/`evaluate` come
  with their crates, not as empty stubs.
- **Renderer boundary:** all pixels come from `rheo-dzog-render`. Bevy owns
  window/input/menu/video only; do not migrate the `rheo` renderer, `rheo-hd`,
  Bevy render pipelines, or a second scene clock.
- **Drop:** RRT/learning, `rheo`/`rheo-hd`, actor/shape/matte/HUD, atlases,
  game sessions, Burn/ONNX.

**Gate:** passed. Legacy fixture reads; decoded sections round-trip; seed
validation rejects replay sections; `rheo-cli` packs/unpacks/inspects both seed
and legacy containers; metrics tests pass; no migrated crate imports
`rheo`/`rheo-session`/Burn. Scene-from-seed and player recording move to S2/M4.
**Falsifier:** a module pulled the game runtime with it; split again or drop it.

## S0 — Benchmark and baseline (week 1)

- Synthetic scene schema + **20** scenes from the relation grammar.
- Film-run annotations for held-out **10–18 s** frames; annotations never used
  for fitting.
- Annotation protocol and license: who labelled, what relation, confidence,
  and how ambiguity is marked `Unknown`.
- One-command harness: predictive NLL, geometry error, relation F1, calibration,
  runtime, deterministic seeds, and median/IQR over at least five seeds.
- **P0 negative control — done:** `rheo-bench` compares true vs shuffled
  supports. Film-run all-frame holdout mean **0.605 px** vs shuffled
  **35.632 px**; independent fit-only holdout **1.933** vs **1,094.8**.
  Median is not a valid control.
- **Synthetic suite — 20/20 PASS:** 20 deterministic geometry scenes with
  known cameras/points and truth JSON annotations. Noise↔mean error Pearson
  **0.996** / Spearman **0.998**; covariance traces are confounded by
  camera/point counts. Rows in
  [`docs/ledgers/s0-synthetic-calibration.md`](docs/ledgers/s0-synthetic-calibration.md).
  Empirical 68/95 coverage is measured in the calibration harness
  (0.264/0.431; fit residuals are not predictive); rendered annotations are
  not a gate.
- Baseline: the frozen ECRS pilot, fixed-family least squares, and the
  flat-plane 2D baseline.
- Provenance audit: observed pixels/points never become inferred surfaces;
  inference and hypotheses are labelled; one provenance channel.
- Negative controls: fixed-family, frozen pilot, flat plane, replay.
- Progress-ledger schema, first pre-registered entries, and the
  five-seed/no-cherry-pick rule.
- Coherence-reel protocol and the first bot-task definition.
- A deliberately wrong family must lose.

**Gate:** one command produces the baseline report; the benchmark separates a
correct from a deliberately wrong family.
**Falsifier:** if a wrong family scores as well as the generating family, it is
not a benchmark.

## S1 — Evidence and numerical BA (weeks 2–4)

The bridge from video to procedural sections is one evidence record, not a game
record.

- **Ingest:** extract `rheo-session::ingest` COLMAP/SfM/MVS into `rheo-ingest`;
  remove OWDP/game assumptions; deterministic frame names/time.
- **COLMAP reader + evidence — done:** `rheo-ingest::evidence_from_model`
  sorts frames by name, emits `ecrs/evidence/1`, and splits fit/holdout
  chronologically (64 cameras, 19,854 points, 111,415 observations on
  film-run). `rheo evaluate reprojection` gives fit 0.500 px / holdout
  0.432 px median; this is **consistency, not independent holdout**, because
  COLMAP fitted all frames.
- **Sparse SfM — done:** video → frames → COLMAP feature/match/map → typed
  evidence. Full `sources/film-run.mp4` run: **64/64** registered,
  **19,845** points; fit/holdout sorted. Dense MVS, BA and covariance were
  completed in M2c.
- **Sparse BA first:** points + cameras, robust loss, Schur elimination,
  explicit gauge fix. Reproduce the film-run 64/64 registration and 0.8369
  m/unit gauge before adding complexity.
- **Independent holdout — done:** fit 32 frames, register 32, 20 register;
  holdout median 1.199 px / mean 1.933 / p90 4.574 on 5,012 observations.
- **Pose covariance — done:** conditional 6×6 local Hessian and full BA
  Schur covariance with point blocks marginalized (gauge camera/point fixed).
- **Covariance:** reduced camera Hessian → 6×6 pose covariance (rotation and
  translation blocks separately); propagate to points/planes/posts; report
  empirical coverage, not just residuals.
- **Dense MVS/TSDF:** COLMAP PatchMatch/CUDA dense depth with confidence; a
  probabilistic surface (TSDF/GP/Laplace SDF) and normals, not sparse points
  alone.
  - dense MVS — done: 32/32 maps, 960×540, GPU 0, 3.2 min, 340 MB.
  - TSDF — done: 384³, 2,784,352 observed voxels, 0.148 m voxel, 217 MB;
    occluded voxels skipped; 64³/256³ runs retained for scale comparison.
  - TSDF evidence sampling / normals — done: 75,931 inferred samples with
    gradient normals at 384³; 85,188-point dense evidence record. Sparse-point
    agreement: median |TSDF| 0.155 m (1.05 voxel), 80% within 0.30 m.
- **Structural BA:** add line/plane/cylinder factors in metres/radians; robust
  losses; compare against points-only BA.
- **Primitives:** sequential RANSAC / J-Linkage / MDL for planes, lines and
  posts; each with support set, residual, covariance and provenance. No colour
  bands.
  - planes — done: 6 on sparse fit evidence (support 252–1,053, residual
    0.019–0.030 m); 10 on dense TSDF evidence (support 1,772–5,405,
    residual 0.114–0.121 m at 0.2 m tolerance). Local-cell RANSAC sampling
    so dense floors do not hide sparse walls.
  - cylinders — fitted: vertical-axis circle RANSAC with radial normals,
    compact height and coaxial suppression; MDL count exists but is
    unconfirmed (surface-preserving null needed).
  - lines — data-limited: no stable real line support above the null; not
    admitted.
  - MDL planes — done: held-out Poisson criterion selects 6 dense (= quorum)
    and 6 sparse; nulls select 0.
- **GA layer:** PGA3 primitives/motors/incidence, CGA3 spheres/circles/planes,
  Grassmann–Cayley invariants; conventional parameterization is the mandatory
  baseline.
- **Evidence schema:** `ecrs/procedural/1` in `rheo-bundle`; evidence payloads
  (poses, points, depth, normals, primitives, appearance, motion), covariance,
  provenance. No OWDP/actors/frames. Add a legacy-reader compatibility test.
- **Procedural seed:** `relations` + `family` + `constraints` are the product;
  evidence is for fitting/audit. `rheo-scene` builds a closely-inspired level
  from the seed alone; the staging umbrella was archived in M5.
- **Fidelity contract:** must-match / free / unknown per relation; exact pixel
  cloning is not a goal.
- **One support, one clock, one provenance:** evidence/relations/scene share
  one Field–Region Complex and one provenance channel; the renderer owns the
  clock; no per-object timers.
- **Storage:** dense evidence under `/mnt/storage/opencode`; prune after each
  gate; never commit bundles.

**Gate:** film-run SfM/scale reproduced; synthetic primitive recovery within
tolerance; covariance coverage 68/95% within 5%; runtime within 1.5× the
conventional BA; no hand colour bands.
**Falsifier:** if GA does not improve conditioning/accuracy at equal compute,
keep it only where it simplifies the code; if dense evidence cannot support the
primitives, stop and fix capture before relations.

## S2 — Relation grammar and model selection (weeks 4–5)

- Plane relation graph — done: gravity, support/boundary/parallel/
  orthogonal/repetition; confidence + provenance; no named objects.
- Factor graph for support, repetition, symmetry, aperture, containment,
  connectivity (rooms/portals/traversal).
- Geometry/light dual: observed albedo, material form and illumination
  relations; no bitmap textures; light is a relation, not a display gain.
- MDL prior and a fixed-family least-squares baseline.
- Marginal/held-out likelihood for at least three wall families: parallel,
  angled and segmented. Include the segmentation as a hypothesis.
- Bundle output: level-family grammar + parameter mean/covariance + fidelity
  constraints; optional posterior samples. No exact level record.
- Run on synthetic ground truth and film-run; report posteriors, not a winner.

**Gate:** synthetic family recovery **>80%**; film-run posterior reported with
uncertainty; no hand-chosen winner; `rheo-scene` builds a test level from the
new bundle alone (no frames/textures).
**Falsifier:** if the posterior is flat on synthetic ground truth, the factors
or priors are wrong; stop and fix them.

## S3 — Calibrated inference and active views (weeks 6–8)

- **Observation-level calibration harness — done; gate FAILS.** Fit-split
  Rayleigh scale 0.401 px (51,731 observations); independent holdout 5,012
  observations, median 1.199 px; 68/95% radial coverage **0.264 / 0.431**
  against 0.68/0.95; mean NLL **25.857** vs expected **1.010**; standardized
  squared residual **25.85**; 10× overconfident control 0.006. Fit residuals
  are not predictive for newly registered holdout poses. Synthetic tests:
  matching noise calibrates; 6× holdout noise is detected. Next: propagate
  pose/point covariance to image residuals; never tune sigma on holdout.
- **Split-conformal scale — rejected baseline, superseded.** Inflation learned on even holdout
  cameras and tested on odd: 2,750 calibration / 2,262 test observations;
  inflation **4.963**, sigma **1.990 px**; test coverage 68/95%
  **0.786 / 0.907**; NLL 4.323 vs expected 4.214; standardized 1.109;
  uncalibrated 68% 0.218. 95% passes, 68% misses the pre-registered ±0.10
  band by 0.006. The later conformal hierarchical interval passes both
  captures; this split scale remains as a rejected baseline. The residual law
  is not Rayleigh (over-covered core,
  under-covered tail); one scale is insufficient.
- **Rayleigh-mixture predictive — PASS (narrow).** Two components fitted on the
  even holdout cameras: weight **0.679**, core **0.680 px**, tail **3.371 px**.
  Odd-camera test (2,262 observations): 68/95% coverage **0.583 / 0.951**;
  NLL **1.756** (single scale 4.323); single-scale 68/95 0.786/0.907. The 68%
  point enters the ±0.10 band with 0.003 margin; 95% is inside.
- **ECE — PASS.** Quantile calibration over 10 predicted quantiles on the
  odd-camera test: **ECE 0.0382 < 0.05**; the 4× overconfident mixture gives
  **0.3472**, so the metric rejects miscalibration. Mixture predictive is
  admitted for this holdout.
- **Active views — selector PASS synthetic, real FAIL.** Greedy new-point
  coverage on a synthetic four-band occluded pool (20 candidates, 5 selected):
  active **1.000**, uniform **0.250**, gain **0.750**; shuffled 0.50–0.75.
  The selector now maximizes **pure new-point gain**; the old 0.25 overlap
  bonus is removed. On the film-run holdout pool: active **0.569**, uniform
  0.526, gain **0.043** (0.011 under the old bonus); shuffled 0.197–0.517.
  Every real camera sees nearly the same points, so no captured 0.10 gain is
  claimed.
- **Real-geometry orbit pool — PASS with depth diversity.** Cameras in the
  real evidence frame on a 10 m orbit (12 directions), range-limited to 12 m,
  scored on the real 3D points: active **0.524** vs uniform **0.386**, gain
  **0.138**; shuffled 0.319–0.401, active above the best shuffle by 0.123.
  This is **range/depth diversity**, not captured occlusion. Sensitivity:
  8 directions at 8 m gives **0.101** (pass), 12 at 8 m 0.122, 8 at 10 m 0.285
  but the best shuffle 0.466 nearly matches the active 0.475.
- **New captured pools — still no gain.** The gate pool is the held-out
  film-run tail 18–24.7 s (54/54, holdout median 0.331 px, p90 0.938): active
  0.603 vs uniform 0.600, gain **0.003**. Two diagnostics agree: film-river
  4–12 s (48/48, 0.368 px) gain 0.000, Q2 RTX 0–10 s (60/60, 0.307 px) gain
  0.001. Union coverage saturates at 0.60–0.97, shuffled 0.43–0.85. The
  real-geometry orbit pool on the new tail passes strongly:
  **0.412 vs 0.132, gain 0.280**, shuffled 0.086–0.367. Captured S3 remains
  data-limited.
- **Occlusion-aware visibility — implemented, still no 0.10 gain.** Dense MVS
  for the held-out tail: 54/54 depth maps at 960×540, TSDF 384³ (voxel
  0.316 m, 186,174 observed voxels). The original film-run TSDF is 384³ at
  0.148 m. TSDF raycasts reduce the visible fraction to **0.234** (tail) and
  **0.142** (original). Tail active **0.498** vs uniform **0.482**, gain
  **0.015**; original **0.474** vs **0.445**, gain **0.029**. Margins
  0.1–1.2 m give 0.013–0.020 (tail) and 0.025–0.033 (original), all below
  0.10. Diagnostics: Q2 RTX 0.934 vs 0.920 (gain 0.014), film-river 0.401 vs
  0.353 (gain 0.058); both below 0.10. The measured headroom is at most 0.058
  at 5 views; these captured pools do not expose 0.10 of active-view gain.
  Command:
  `rheo evaluate active-views-occluded --evidence … --tsdf … --tsdf-scale 1`.
- **Captured 5-view gate — accepted as data-limited (2026-11-22).** The
  selector passes the synthetic disjoint pool (0.750), the real-geometry orbit
  pool (0.138; 0.280 on the new tail), and the 3–13 s multi-room pool at
  4/3/2 views (0.224/0.161/0.426). The fixed 5-view captured gate is retired:
  five uniform frames already cover 0.66–0.86 of these paths, so 0.10 headroom
  is not a property of the selector. Keep the synthetic/orbit validation;
  report captured 5-view numbers as data-limited, not as a tuning target.
- **Multi-room captured pool — gain at a tighter budget.** Q2 RTX 3–13 s
  (48/60 registered, 48/48 dense, TSDF 384³ at 0.123 m, visible fraction
  0.362). At the pre-registered 5 views: active **0.894** vs uniform **0.856**,
  gain **0.038**, still FAIL. At **4 views**: 0.884 vs 0.660, gain **0.224
  PASS**; 3 views 0.161, 2 views 0.426. The 5-view budget saturates this
  48-frame path; the selector is validated at 4/3/2 views. The captured
  5-view gate stays open until a pool with more disjoint support, or a budget
  tied to scene complexity, is pre-registered.
- **Larger multi-room loop — no headroom.** Q2 RTX 12–32 s
  (50/80 registered, 50/50 dense, TSDF 384³ at 0.530 m, visible fraction
  0.316): 5-view active **0.674** vs uniform **0.664**, gain **0.009**; 4 views
  0.019, 3 views 0.028, 2 views 0.034, all FAIL. More rooms did not restore
  5-view headroom; the uniform sample is already diverse. The 3–13 s 4-view
  pass (0.224) is a tight-budget regime, not a 5-view resolution.
- Laplace/MCMC/nested sampling; posterior predictive NLL and coverage.
- Active keyframe selection by expected information gain.
- P1: held-out cameras, relation-mask/edge agreement, free-roam path with no
  void/float/penetration; replay/plane control must fail.
- Form-not-magnitude audit: relative/scale-invariant thresholds; no display
  gain as a scene parameter; NLL/coverage/AUSE/ECE.
- Posterior predictive checks and ablations: no uncertainty, fixed family,
  no GA, no dense evidence.

**Gate:** held-out NLL beats the fixed-family baseline by a pre-registered
margin; **ECE < 0.05** (mixture passes at 0.0382); active views beat uniform
frames at equal compute (synthetic pool passes 0.750; captured film-run pool
fails at 0.043 frustum / 0.029 occlusion-aware).
**Falsifier:** if the posterior predictive is worse than the baseline, the extra
structure is not paying rent. Simplify.

## S4 — Dynamics and agency (weeks 9–12)

- **Track classifier and agency gate — done; real mover admitted on Q2;
  agency data-limited.** Static,
  translation and periodic tracks are distinguished from measured samples;
  `agent` requires an intervention record, otherwise a mover is
  `animating_asset`. Synthetic tests cover all four labels.
- **Video tracker — occlusion-aware piecewise attempt, control still FAILS.**
  Block SAD + robust **2×2 piecewise affine** camera compensation + warp
  difference + coarse-cell components + path metric, on `film-run` (2–10 s,
  10 fps, 81 frames at 480×270).
  - Synthetic sequence (static textured background + moving checkerboard):
    longest track ≥20 frames and >100 px path → **PASS**. The tracker works
    when camera parallax is absent.
  - Real: 17 tracks, longest 11, max path **111.0 px**, valid 0.32, mean
    residual 5.72 px.
  - Structure-preserving pan: 17 tracks, longest 8, max path 87.0 px.
  - **Residual-order bug found and fixed:** the link branch updated
    `last_centroid` before subtracting it, so every residual became
    `-background`. After the fix, the 20 px/frame patch (3.5× the 5.72 px
    residual) gives longest **31** samples, max path **593.0 px**, against
    real 11/148.6 and pan 8/157.2. The injected mover is now **isolated by
    path length (≈4× controls)**.
  - Trajectory form is still noisy: the long track’s net motion is diagonal,
    not the injected horizontal, so it classifies `unknown`; isolation is a
    detection result, not a clean motion-form result.
  **Real mover admitted on Q2 RTX.** Tracker on Q2 3–13 s sparse frames:
  60 frames, 24 detections, 4 tracks; two are `translation`/`animating_asset`.
  Best track motion **[-34, 2] px**, mean residual **6.76 px**, ratio
  **5.0×** > 3×, confidence 0.845, path 47.4 px. This is a real gameplay
  mover, not the controlled patch. Film-run still has no mover; the class is
  `animating_asset`, not `agent`; agency is data-limited because no
  intervention source exists. The tracker is admitted for movers at ≥3×
  residual scale.
  - **Per-pixel flow modes — controlled motion form PASS.** Block-initialized
    dense Lucas-Kanade flow, robust quadratic camera model, then residual-flow
    **mode peaks** (2 px bins, top 3 modes) instead of spatially connected
    cells. Patch: an 11-sample horizontal track with motion **[142, -4]** and
    class `translation`, path 142 px. Real: longest 12 samples, max motion
    **44 px**; pan: 8 samples, **28 px**. The patch is a 3.2× displacement
    outlier and is horizontal, so motion form is admitted **for the controlled
    patch**. Real movers are admitted separately on Q2 (5.0× residual); the
    film-run clips have none above the control scale. The direction-aware mode
    is the active flow path.
  - **Edge-aware template gate — fail.** Templates are now 32×32 Sobel edge
    patches taken at the diff component's bounding-box center, combined with
    velocity continuity. Edge NCC at 0.3 and 0.15 both rejected the synthetic
    mover's own links; velocity-only is active. Results: patch longest 26
    samples, path 428 px, net motion **[-30, 131]** → `unknown`; real longest
    14 samples, path 255 px, motion **[182, -15]** → `translation`; pan longest
    8, path 60 px. The patch is still diagonal and does not beat the real
    horizontal track on direction. The edge-template motion form remains
    unadmitted; the per-pixel mode and Q2 real mover are the active evidence.
    The edge patch and NCC are retained as a rejected gate.
- Track movers; fit phase-space/Hamiltonian or switching state-space models.
- Bundle output: motion relations, period/agency hypotheses and confidence —
  not exact per-frame actor records or masks.
- Memory on one support: movers are modes on the same Field–Region Complex,
  driven by one clock; no per-object timers or per-object worlds.
- P2: free body task — traverse, contact, pass an aperture, reach a second
  region, return. Tasks defined by relations, not frames; rail/static control
  must fail.
- P3: intervention/controllability tests — animating level asset vs agent;
  animated-prop control must fail.
- Free-roam camera and free-action probes on synthetic videos and film-run:
  move, look, interact, and compare the counterfactual relation outcome.
- A single policy drives the reconstructed scene; no per-game action script.
- Report failures and `Unknown`s, not only successes.

**Gate:** tracking/agency on synthetic **>90%**; real video reported with
uncertainty and failure cases.
**Falsifier:** if agency needs a per-game rule or a named object, the
representation is wrong.

## S5 — Scale and 2D/3D unification (after S4)

Corpus of videos and permitted 2D frames; one relation grammar, one lift, no
per-game branches. The corpus is a test set, not a source of constants.

- P4: second family, ablations (no uncertainty/fixed family/no GA/no dense),
  runtime and bundle size; shuffled-relation/wrong-family control must lose.
- Bot/free-roam coherence: one policy drives the reconstruction and is scored
  against observed relations, not exact frames.
- **Scale — synthetic PASS; single plane FAIL; per-segment PASS (mean).**
  Synthetic cameras 0.8/0.81 units recover **2.0 m/unit** with <2% held-out
  error. Film-run dense stable ground plane: single global plane **0.6613
  m/unit**, held-out error **19.71%**. Segmenting the path and interpolating
  per-segment scales (≥3 fit observers/segment → 10 segments) gives:
  **4→6.84%, 6→5.96%, 8→5.47%, 10→4.93% PASS, 12→4.81%**. At 10 segments the
  median is 4.26%, p90 **10.60%**, max **14.21%**; the mean gate passes, the
  tail does not. Shuffled segment scales give 4.9–35.2% (one permutation
  matches), so spatial order is not uniquely validated. A vertical-plane
  reference gives 180.66%.
- **Local-linear scale — mean/max pass, p90 fails by 0.30.** Weighted local
  linear height regression (k=8 nearest fit observers) gives mean **3.97%**,
  median 3.72%, p90 **8.30%**, max **11.77%** against the pre-registered
  5/8/12% gate; single plane 19.71%, shuffled-height control 10.0–54.9%.
  The mean and max pass; p90 misses by 0.30. k=6/10/12 give p90 8.52/8.83/9.22,
  so this is not a bandwidth artifact.
- **Student-t robust scale — still fails p90.** Student-t IRLS (ν=2/4/8) on
  k=8: mean **3.83%**, median 3.36%, p90 **8.52–8.62%**, max 11.96–12.07%,
  fit sigma 0.0093. Downweighting fit outliers improves the mean slightly but
  makes p90 worse than local-linear least squares (8.30%). The remaining tail
  is **holdout per-observer bias**, not a fit-side outlier: a random-effect
  term widens the predictive interval but does not reduce point error. The
  pre-registered 5/8/12 gate is met by the extrapolation-aware model; local
  linear remains the diagnostic point model.
- **Covariance covariate — no signal.** Weighted local-linear fit with inverse
  conditional pose-covariance traces. Metrics are identical to local linear
  (mean 3.97%, p90 8.30%, max 11.77%); the holdout error–trace correlation is
  **0.005**. Registration covariance does not predict the tail.
- **Per-camera RMS covariate — rejected.** RMS reprojection as a third local
  feature gives mean 9.56%, p90 15.01%, max 19.72%, error–RMS correlation
  **-0.014**; shuffled RMS controls 3.5–8.0% are better. The covariate is noise
  and the 3-parameter fit is unstable.
- **Predictive intervals — fail.** Fit-residual Student-t interval: sigma
  0.0089 m, 95% width 0.029 m, coverage **0.000/0.150**. Holdout-level
  empirical-Bayes interval: sigma 0.165 m, 95% width 0.506 m, coverage
  **0.850/1.000** (68% over-covers by 0.17). Neither meets 0.68/0.95.
- **Extrapolation-aware scale — PASS on original and tail.** Local-linear
  interpolation inside the fit path, global linear trend outside anchored at
  the nearest fit boundary. Original end holdout: mean **4.48%**, p90
  **7.98%**, max **11.50%**, single plane 19.71%; shuffled means 5–6% lose.
  New held-out tail: mean **1.31%**, p90 **2.54%**, max **3.91%**; shuffled
  means 1–2% (one below active; the flat control is non-discriminative).
  Spanning fold: **0.68/1.43/1.68%**. Worst-case p90 is now **7.98%**, so the
  5/8/12 point gate is met on both captures; the flat-tail control and an
  independent capture remain caveats.
- **Conformal hierarchical interval — PASS on both captures (LOO).** Between-
  observer variance `tau` plus local-fit variance, with leave-one-out
  empirical quantiles of the standardized errors. Original film-run holdout:
  **0.700/0.950 PASS** (tau 0.0788 m, fit sigma 0.0050 m, q68 **1.10**, q95
  **2.70**, mean 95% width 0.427 m); point p90 **8.30%**. New held-out tail:
  **0.704/0.963 PASS** (tau 0.0895 m, fit sigma 0.0127 m, q68 **1.18**, q95
  **1.99**, width 0.361 m); point p90 **8.19%**. The per-capture quantiles
  absorb the different residual shapes; the interval gate is closed on both
  in leave-one-out. An independent capture is still needed to confirm.
  The local-linear point diagnostic remains p90 **8.30%**; the
  extrapolation-aware model below is the active point gate.
- **New held-out window — absolute and extrapolation pass.** Film-run
  18–24.7 s was unused by fit, holdout and dense runs; 54/54 registered,
  16,232 points, 53,167 holdout observations, median 0.331 px, p90 0.938.
  Stable ground plane 5/5 seeds (normal 0.998 Y, residual 0.0236). Single
  plane **1.98%**; local-linear k=8 mean **4.62%**, median 4.08%, p90
  **8.19%**, max 10.72% (p90 misses by 0.19); Student-t ν=4 mean **4.02%**,
  p90 **7.29%**, max **9.80%** **PASS**; 10-segment mean **1.85%**, p90
  **3.53%**, max **5.05%** **PASS**. But the window is nearly flat (segment
  scales 0.611–0.616 m/unit); shuffled-height controls give 1.2–6.0% (local)
  and 1.3–5.8% (robust), and shuffled segment scales give 1.8–2.8%. Each set
  includes a value below the active model, so
  spatial order is not discriminated. The original holdout still has local
  p90 **8.30%**, segment p90 **10.60%**; the extrapolation-aware model brings
  the end holdout to **7.98%** and the tail to **2.54%**. The conformal
  hierarchical interval passes both 0.700/0.950 and 0.704/0.963. The interval
  gate is closed; the flat-tail control is the remaining caveat.
- **Spanning varied fold — PASS, not the worst case.** Frames 8–19 (4–8 s)
  held out; the fit includes 2–4 s and 8–18 s, so the model interpolates a
  block with **0.70 m** of real height variation. Local-linear: mean **0.68%**,
  p90 **1.43%**, max **1.68%** **PASS**; Student-t ν=4: **0.54/1.06/1.23
  PASS**; shuffled controls 3.2–13.4% / 3.6–13.4% lose. This is an internal
  held-out split, not an independent capture: frames 8–19 were in the original
  fit. The original end holdout is an **extrapolation** after the fit path;
  the local-linear diagnostic is p90 **8.30%**, while the extrapolation-aware
  model brings it to **7.98%**. The tail is extrapolation-sensitive, not a
  universal local-scale error.
- **Tail status — point gate PASS (absolute), control caveat.** The
  extrapolation-aware model meets the 5/8/12 gate on the original end holdout
  (p90 **7.98%**) and the new tail (p90 **2.54%**); the conformal hierarchical
  interval passes 68/95 on both. The flat tail's shuffled control is
  non-discriminative, and an independent capture is still needed for
  confirmation. The worst-case point p90 is no longer 8.30%; the local-linear
  diagnostic remains 8.30% on the original end holdout.
- **2D/3D unification — PASS.** A 2D floor plan (5 lines) lifted to vertical
  3D planes produces the **same relation multiset** as the 2D grammar
  (parallel, orthogonal, equal-spacing repetition). Control: a horizontal 3D
  plane has no lossless 2D image and appears as a `Horizontal` node only.
- 2D and 3D share the grammar/lift; no second runtime.
- Motto audit: one pre-space/FRC/active set/provenance/clock, geometry-light
  dual, form not magnitude, memory on one support, one renderer.
- Land confirmed laws in the whitepaper/generator docs in the same work; no
  docs lag.

## First ten working days

```text
1-2  C0/M0 checkpoint + audit; benchmark schema; pre-registered gates
3-5  M1 rheo-bundle + rheo-metrics; decoded-section round-trip; pilot baseline
6-8  S0 20 synthetic scenes + film-run annotations; baseline NLL/calibration
9-10 S1 extract ingest; reproduce film-run SfM/scale; evidence schema v1
```

The first table is still automatic-vs-hand-vs-ground-truth. The migration is
infrastructure; it does not replace the inference.

## Standing falsifiers

1. **GA must pay rent.** No improvement at equal compute → use it only where it
   simplifies the representation.
2. **Predictive loss is the gate.** If the automatic pipeline cannot beat the
   fixed-family pilot on held-out NLL and calibration, simplify; do not add
   another constant.
3. **Flat posterior on synthetic ground truth** → likelihood/priors wrong.
4. **2D requires sprite extraction or a per-game branch** → not the theory.
5. **A benchmark that cannot reject a wrong family** is not a benchmark.
6. **Bundle round-trip fails** → the migration is unsafe; fix the container.
7. **Ingest does not reproduce film-run SfM/scale** → do not build relations on
   it; fix capture/BA first.
8. **A migrated module imports the game runtime** (`rheo`, `rheo-session`,
   Burn) → it is not isolated; split or drop it.
9. **Old parity metrics become the gate** without predictive likelihood and
   calibration → the pilot's error is back.

## Evidence and scope

- `sources/film-run.mp4` is the one real video evidence source. The real 2D game frame
  is deferred; the user cannot provide it. The synthetic lift is a capability
  test, not a corpus result.
- Frame parity is an observed-window diagnostic, not the product gate. A still
  is one projection; a coherence reel is several; a bot task is the world.
- The corpus `Unknown`s are parked evidence gaps, not unfinished code paths.
  They do not gate S0–S4.
- Migration keeps the bundle container/metrics/ingest/player infrastructure but
  **redesigns the bundle contents** as a procedural seed: evidence → relations
  → family posterior → fidelity constraints → scene. It is not a replay record.
- No bitmap textures, actor atlases, imported models, sprite cuts or per-game
  branches.
- Synthetic scenes are the debugger, never the product.

## Completed (archived)

- **C0 checkpoint** — 2026-11-22: workspace green, 21 generator tests, snapshot
  archived, source frozen, tag `pre-migration-2026-11-22`.
- **M1** — `rheo-bundle` (9 tests), `rheo-metrics` (6 tests), `rheo-cli`
  (3 tests) extracted; legacy fixture reads; replay sections rejected; seed
  pack/unpack works.
- **M2a** — `rheo-evidence` typed record (4 tests): poses/covariance, points,
  primitives, appearance, motion; Observed/Inferred/Hypothesized/Unknown;
  both fit and holdout required.
- **S0a** — `rheo-bench` P0 harness and shuffled-support control;
  film-run all-frame 0.605 px vs 35.632 shuffled; independent fit-only
  1.933 vs 1,094.8.
- **S0b** — 20 synthetic geometry scenes + truth annotations; 20/20 P0 PASS;
  noise↔error 0.996 Pearson / 0.998 Spearman; BA covariance rows.
  Empirical coverage is reported; rendered annotations are not a gate.
- **S2a — done** — generic plane relation graph: gravity from observer
  poses; `Horizontal`/`Vertical`/`Oblique` node classes; parallel, orthogonal
  and equal-spacing repetition relations; confidence and provenance.
  - Sparse fit: 6 planes, 11 relations, ground `None` (horizontal planes above
    cameras) — recorded as `Unknown`.
  - Dense TSDF fit: 10 planes, 26 relations, **ground `Some(0)`**; support
    5,405. Null control (uniform points in the observed box): shuffled ground
    supports `[893, 0, 1025, 0, 1021]`, ratio **5.27×**, PASS at the
    pre-registered 4× threshold.
  - **Instability, not hidden:** plane inventory and the vertical wall change
    with TSDF resolution and sampling (384³: 10 horizontal; one 256³ run found
    a 3,329-support vertical wall).
  - **Multi-seed stability — dense:** 5 seeds, 3/5 quorum; per-seed 8/7/6/7/7
    planes; 6 survive: roof 5/5 (support 6,624), ground 4/5 (5,405), a second
    lower surface 4/5 (4,319), three horizontal layers at 3/5. Stable graph:
    ground `Some(1)`, 15 relations, no repetition at 5% tolerance. **No
    vertical plane reaches quorum on dense TSDF.**
  - **Vertical-aware fitting — sparse:** the same quorum on sparse SfM
    evidence (3 planes) keeps a `Vertical` plane at 3/5 (support 265,
    normal [-0.214, 0.152, 0.965]); ground is `None` because both horizontal
    planes are above the cameras.
  - **Normal-gated planes — rejected:** `normal_cos 0.5` yields 5 stable
    dense planes, still no vertical, and halves ground support to 2,650;
    structureless-control ratio falls to **2.59× < 4×**. The gate is opt-in
    (`--normal-cos`), default 0. Recorded as a negative result.
  - **Aperture/portal relations — implemented, `Unknown` on film-run:** plane
    support is binned along the observer path; a bounded empty interval with
    wall on both sides is an aperture, an end interval is an edge. Synthetic
    wall with a 2 m gap: detected `[-1.0, 1.0]`; filled-wall control: none.
    Real sparse vertical plane: support 234 in the observer band, occupied
    `[-1.00, 0.50]`, **0 bounded apertures**, boundary gaps to both extent
    ends. Dense TSDF has no vertical plane at quorum.
  - **Structure-preserving aperture/region null — `Unknown` stands.** The null
    keeps each point's plane and resamples its tangential coordinates uniformly
    over the measured extent, preserving wall points/density but filling gaps.
    Sparse MDL: true bounded aperture **5.50 m**; null widths
    **1.00–8.25 m** (null as large or larger), so the gap is not significant.
    Dense: 0 true, 0 null. Regions: true and null are both open on all axes
    with one observer region. No closed observer region or bounded portal
    survives; S2 aperture/containment/connectivity remains **Unknown**.
  - **S2 real evidence — accepted data-limited (2026-11-22).** Existing
    sources exhausted: film-run is open; Q2 RTX 3–13 s has 2 bounded apertures
    totalling 5.50 m against a 1.00–1.75 m structure-preserving null, and Q2
    12–32 s has 1.50 m against a 5.25 m null; both remain open with no closed
    observer region. UT99 room SfM registered only 16/40 frames and 419 points,
    too weak for a relation. The synthetic doorway (1 closed observer region)
    and solid-wall null (2 regions) still pass, but no real source supplies a
    bounded doorway or closed room above the null. Real S2 stays `Unknown`,
    accepted data-limited.
  - **Cylinders/posts — implemented, unconfirmed:** vertical-axis circle
    RANSAC with radial-normal gating, compact-height constraint and coaxial
    suppression. Dense TSDF: **0** cylinders within 6 m (candidates span
    6–10 m, i.e. tubes, not posts). Sparse SfM: 1 candidate at min support 64
    (radius 0.395 m, support 652); a 0.254 m coaxial fit also survives at lower
    support, so radius is ambiguous. Uniform-point null: 0 cylinders. Not yet
    admitted to the structural inventory.
  - **Held-out MDL model count — planes PASS.** Fit on a hashed point split,
    score on the other half against a uniform-volume Poisson background.
    Dense: selected **6** planes, matching the 5-seed quorum (6); held-out
    supports 1,514–3,456 vs background 239–325. Dense null: **0** (all k>0
    bits negative). Sparse: selected **6** (supports 145–429 vs background
    2–6), while the strict quorum kept 3; the extra planes are the two
    additional vertical walls and one horizontal layer. Sparse null: **0**.
    MDL is the count criterion; the quorum remains a stability check.
  - **Containment/connectivity — implemented; real evidence `Unknown`.**
    Plane support marks occupied voxels; free space is flood-filled from the
    observer path. A closed component containing observers is a contained
    region; two observer components are disconnected; a component touching the
    grid boundary is open, not a room.
    - Synthetic two-room test: doorway → 1 closed observer region
      (`contained true, connected true`); solid-wall null (same supports, no
      gap) → 2 closed observer regions (`contained true, connected false`).
    - Film-run sparse: 1 free region, 465,520 cells, open on axes [0,1,2] →
      **Unknown**. Dense: 1 free region, 461,758 cells, open on [0,1,2] →
      **Unknown**. The walkway has no closed boundary; no portal claim.
  - **MDL cylinders — structure confirmed, count still model-dependent.**
    Sparse: 7 selected (supports 439/95/49/39/27/28/24 vs background ≤0.4);
    dense: 2 selected (413/52), one at axis [-6.163, 1.502, 1.026], radius
    0.176 m, 6.5 m span. Uniform null: 0 in both. Surface-preserving null
    (horizontal coordinates permuted within 0.1 m height bands, keeping each
    plane's points and density): sparse true support **1,027** vs shuffled
    max **263**, ratio **3.9× PASS** at the pre-registered 3× gate; dense true
    0 vs 0. Cylindrical structure is real on sparse evidence.
  - **Coverage/height terms — dominant cylinder resolved.** Fits now require
    ≥50% of 12 angular bins and ≥0.5 m height; a 60° partial arc is rejected.
    With the same ≥64 support floor as planes, MDL selects **1** cylinder
    (was 7 without the floor). Five seeds: the dominant axis
    `[-5.9, 1.7, 1.3]` appears in 3/5 with radius **0.242–0.272 m**
    (mean 0.252, 12% spread); one seed fits a 0.076 m inner arc, one finds
    none. Secondary 38–58 support fits are unstable. Surface-preserving null:
    true weighted support **799.5** vs null max **231.0**, ratio **3.46×**
    (the normal-shuffle control is now useless: it returns 799.5 every time).
    The cylinder item is closed as **one dominant cylinder, radius
    0.24–0.27 m**; the thin outlier and count threshold are documented.
- **M2c — done** — fit-only 32/32; holdout registration 20/32; independent
  holdout median 1.199 px, mean 1.933, p90 4.574; `rheo-bench` shuffled-support
  control mean 1,094.8; dense MVS 32/32 depth maps at 960×540 on GPU; TSDF
  384³ with 2,784,352 observed voxels (0.148 m voxel); conditional 6×6 pose
  covariance; full BA Schur covariance (9,257 points, 51,731 observations);
  structural planes (stable: 3 sparse incl. one vertical, 6 dense; MDL: 6
  dense, 6 sparse, 0 under both nulls); TSDF
  evidence with normals (75,931 samples at 384³); dense relation graph with
  ground support and a 5.27× null control; vertical-axis cylinder RANSAC with
  a sparse post candidate (null 0). Vertical dense planes have no plane at
  quorum and are data-limited; the cylinder count is one dominant 0.24–0.27 m
  post; MDL planes are done.
- **M2b — done** — `rheo-ingest` COLMAP reader + evidence conversion
  (6 tests; 64 cameras, 19,854 points, 111,415 observations; chronological
  fit/holdout), sparse SfM orchestration, `rheo ingest {evidence,sfm}`,
  `rheo evaluate reprojection`. Full video run: 64/64, 19,845 points.
  Reprojection consistency (COLMAP fitted on all frames): fit median 0.500 px,
  holdout 0.432 px, p90 1.335. Dense MVS, independent BA holdout and
  covariance were completed in M2c.
- **ECRS pilot E0–E6** — frozen baseline; archive
  [`docs/archive/tasks-2026-11-22-ecrs-pilot.md`](docs/archive/tasks-2026-11-22-ecrs-pilot.md).
- **Migration audit (M0)** — keep/adapt/drop table, dependency/license
  appendix, legacy bundle fixtures and extraction boundaries in
  [`migration.md`](migration.md).
- **Pre-ECRS history** —
  [`docs/archive/tasks-2026-11-21-pre-ecrs.md`](docs/archive/tasks-2026-11-21-pre-ecrs.md).
