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

---

## 8. Primary References

1. **Hiley, B. J.** (2012). *Process, Distinction, Groupoids and Clifford Algebras: an Alternative View of the Quantum Formalism*. `arXiv:1211.2107` ([`docs/papers/procress clifford algebra-hiley-paper.pdf`](./papers/procress%20clifford%20algebra-hiley-paper.pdf)).
2. **Bohm, D. & Hiley, B. J.** (1993). *The Undivided Universe: An Ontological Interpretation of Quantum Theory*. Routledge ([`docs/papers/The_Undivided_universe.pdf`](./papers/The_Undivided_universe.pdf)).
3. **Dzog3d Engine v1 System Plan & Evidence:** [`README.md`](../README.md), [`docs/dzogplan.md`](./dzogplan.md), [`tasks.md`](../tasks.md), [`docs/philosophy.md`](./philosophy.md), [`docs/brainstorming/2026-11-16-hiley-fieldchart-groupoid-review.md`](./brainstorming/2026-11-16-hiley-fieldchart-groupoid-review.md), [`docs/brainstorming/2026-11-19-hiley-presearch-harmony.md`](./brainstorming/2026-11-19-hiley-presearch-harmony.md).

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

[showing lines 2775-3516 of 3516; full output saved to /home/jdunlap/.local/share/opencode/shell/eb8f48970ac54aeaafc1a3c4308425c029e39bd0/sh_22425feb1001ZQbhtL1EmGwdV1.out]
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
