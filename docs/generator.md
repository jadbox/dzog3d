# Rheo Generator: worlds folded from a photograph

*Status: design paper for the generator. The `dzog-generators` umbrella was archived on 2026-11-22; active code lives in `rheo-evidence`, `rheo-geometry`, `rheo-relations`, `rheo-metrics`, `rheo-bundle` and `dzog-play`.*

> A photograph is a projection of a world. The generator is the inverse
> projection: a small grammar of lawful distinctions whose composition, when
> rendered by Dzog, lands on the image.

## 0. How we avoid fooling ourselves

Progress is the **P0–P4 vector**, not a still and not one scalar:

```text
P0 evidence fidelity      held-out NLL, coverage, ECE, AUSE, relation F1
P1 visual coherence       must-match relations, held-out cameras, free-roam
P2 playability            free body traverses, contacts, apertures, returns
P3 dynamics/agency        intervention separates animating asset from agent
P4 generalization/cost    second family, ablations, runtime, bundle size
```

The rules:

- **Pre-register** the gate, command, seed and expected result before the run.
- **Negative controls** beside every gate: fixed family, pilot, flat plane,
  replay, rail, animated prop, shuffled relations. If the control scores the
  same, the metric is dead.
- **Five seeds minimum**; report median/IQR, never the best seed.
- **Effect size and cost**, not only a win. A 10× cost for 1% is a trade.
- **Record losers** in [`docs/ledgers/progress.md`](./ledgers/progress.md);
  rejected hypotheses stay with their numbers.
- **No scalar total.** Report the vector and the control beside each number.
- **Frame parity is a diagnostic** for the observed window, not the product.
  A still is one projection; a coherence reel is several; a bot task is the
  world.
- **Visual review is artifact inspection only.** A reviewer's eye may find tears,
  seams, flicker, z-fighting, black frames or wrong aspect; it may not certify
  quality. Quality is the measured vector beside its control.
- **No new family** until P1 and P2 pass on the current one.
- **The bot task is the product.** If the body cannot walk, contact, pass an
  aperture and act, the prettiest still is not progress.

The full argument is
[`2026-11-22-progress-without-frame-parity.md`](./brainstorming/2026-11-22-progress-without-frame-parity.md).

## 1. The problem

A bitmap texture can make a wall *look* like brick, but it cannot make the wall
a wall: it has no thickness relation, no contact shadow, no response to a new
light, and it does not survive a new camera. A hand-built model is the opposite
extreme: expensive, static, and tied to one scene.

The generator takes a third path. It treats the image as **evidence of a
Field–Region Complex** and searches for the smallest procedural generator graph
whose Dzog projection matches that evidence. The output is not a mesh or a
texture: it is a seed for generators that emit sections, boundaries, materials,
and sources into the one Dzog scene.

## 1b. The measured inverse projection (ECRS)

The first full slice is the film-run pavilion. The generator is an **inverse
projection**, not a sampler:

```text
film-run 2-18 s
  -> COLMAP SfM: 64/64 frames, 19,854 points, 0.466 px median reprojection
  -> rectified metric cloud: 0.8369 m/unit, ground y=0, camera 1.6 m
  -> relation graph: support, post rows, aperture, observed albedo
  -> measured family: span 1.45 m, radius 0.30 m, walls 1.90 m, roof 3.12 m,
     path 2.60 m, fov 64.16 deg, yaw +5.5 deg, pitch -0.3 deg
  -> analysis-by-synthesis: 49 preview renders, 41/s, 24 ms each
  -> held-out 10-18 s: ground p90 0.197 m, posts 0.16 m, right facade 0.146 m
```

Provenance is per knob: `Observed`, `Inferred`, `Hypothesized`, `Unknown`. The
bay pitch is `Unknown` (four columns, near bays unreconstructed); the single
global wall plane is **rejected** by hold-out and replaced by a linear facade
relation. The family cannot leave its evidence bounds; a parameter without
evidence is not fitted.

The result is still a section family, not a mesh. The self-tuner proposes an
edit, renders through the one renderer, and accepts only a better relation
residual — no GUI, no manual sliders. The remaining gap is appearance: the
relation-class IoU is **0.036 -> 0.062** while RGB residual improves
**0.485 -> 0.407**; the renderer's material response, not the geometry, now
dominates the residual. That is the next fit, not a new hand constant.

## 1c. The 2D implicate lift

`lift.rs` is the side-view slice of the same inverse projection. It reads one
2D frame as evidence, not as a texture:

```text
colour-connected regions (Observed)
  -> kind/support/depth order (Inferred: ground, backdrop, platform, mover)
  -> frustum-scaled relief slabs (thickness Hypothesized)
  -> render through the source camera (projection) + a moved camera (parallax)
```

Each region's front face is scaled by `(D+z)/D`, so it re-projects to the
source bbox at any depth. The depth order is a relation, not a pixel map:
ground 0, movers supported on the ground or a platform just below, platforms
farther with screen height, backdrop 1. Ambiguity stays `Unknown`.

The permitted synthetic frame gives:

```text
regions                     19
source projection error     0.000 px
edge recall                 lift 0.607   flat plane 0.377
analytic parallax           lift 24.40 px  plane 0.00 px
ungraded render parallax    lift 23.50 px  plane 0.00 px
marked debug parallax       lift 23.50 px  plane 0.00 px
free-roam                   48 frames, 3.2 m lateral sweep
```

The flat-plane baseline matches the still by construction but has no depth
parallax; the lift wins the round-trip and the free-roam. No sprite or tile is
cut, no texture atlas is sampled, and no branch names a game. Real game frames
remain `Unknown` until a texture-free evidence frame exists.

**Superseded for sprite-era footage (2026-11-24).** A flat tile has no parallax
to lift, and SfM does not register it (Wolf3D 0/72, Doom 0/60, and a 60-pose
ground-truth mock 0/60). The instrument is now the field quotient: a panel is
what the observer's own motion leaves invariant, a mover is the residual, depth
is what the transform cannot absorb. `rheo ingest panel` estimates it without
features and `rheo scene from-panels` emits the seed; the law and its measured
limits are in [`whitepaper.md`](./whitepaper.md) §6b.7. An observed panel carries its
own field (`Panel.sample` -> atlas tile -> shader); appearance is a field sample
or a fitted form, never both, and the shader lets the sample win (see
[`accepted-limits.md`](./accepted-limits.md) for the remaining framing limit).

> **Next program (2026-11-22):** the ECRS pilot is frozen as a baseline. The
> scientific program — benchmark, covariance, probabilistic relation grammar,
> model selection, calibrated predictive likelihood, dynamics — is in
> [`brainstorming/2026-11-22-scientific-ecrs.md`](./brainstorming/2026-11-22-scientific-ecrs.md).

## 1d. From video to procedural generation: numerical BA

The pilot stopped at sparse SfM and a hand-measured family. The bridge to
procedural generation is a numerical evidence chain, not another hand fit:

```text
video
  -> deterministic frames (ffmpeg, names + timestamps)
  -> COLMAP SfM: cameras, points, matches
  -> sparse BA: points + cameras, robust loss, Schur, gauge fix
  -> covariance: 6x6 pose blocks, point/primitive covariance
  -> dense MVS/TSDF: depth confidence, normals, probabilistic surface
  -> primitives: planes, lines, posts/cylinders with support + covariance
  -> relation grammar: support, repetition, symmetry, aperture
  -> family posterior: MDL / marginal likelihood / held-out likelihood
  -> procedural sections: split/bind -> the one renderer
  -> held-out predictive NLL + calibration + free-roam
```

**Why BA is the bridge.** Sparse points alone cannot tell a wall from a post.
BA gives a jointly consistent camera/point estimate and, from the reduced
Hessian, a covariance. Dense MVS turns the points into a surface with
confidence. Primitive fitting then has a noise model: a plane is a hypothesis
with support and uncertainty, not a colour band.

**BA requirements.**

- **Sparse BA:** points + cameras, Huber/Cauchy loss, Schur elimination,
  explicit gauge (first camera or similarity). Reproduce the film-run **64/64**
  registration and **0.8369 m/unit** gauge.
- **Structural factors:** points, lines, planes and cylinders in one problem;
  residuals in metres/radians; analytic or autodiff Jacobians.
- **Covariance:** invert the reduced camera Hessian; report rotation and
  translation blocks separately; propagate to primitives and relations. Test
  empirical 68/95% coverage on synthetic ground truth.
- **Model selection:** the number of planes/lines/posts by MDL or held-out
  likelihood, not a hand threshold.
- **GA layer:** PGA3 for points/planes/lines/motors and incidence; CGA3 for
  spheres/circles/planes and distance; Grassmann–Cayley for multi-view
  invariants. Sparse LM remains the solver; a conventional parameterization is
  the mandatory baseline. If GA does not improve conditioning/accuracy at equal
  compute, keep it only where it simplifies the code.
- **No game record:** do not emit OWDP, frames, level/scenario, actors or
  atlases. Emit an `ecrs/procedural/1` **procedural seed**: evidence sections
  (poses, primitives, appearance, motion), `relations`, `family`,
  `constraints`, optional `scene`, `report`, `provenance`.
- **Bundle is not a replay:** the generator must build a closely-inspired
  level from the seed alone — no source video, no frame dump, no texture. The
  fidelity contract says which relations must match, which are free, and which
  are `Unknown`.

**The generator's job after BA.** `rheo-scene` consumes the evidence record and
emits sections; `rheo-relations` proposes support/repetition/aperture/symmetry;
`rheo-inference` computes a posterior over families and parameters. The
renderer is the forward model for the final validation, not the source of
geometry.

**Gates.**

```text
ingest        film-run SfM/scale reproduced
geometry      synthetic primitive recovery; covariance 68/95% within 5%
BA            structural factors improve held-out residual at <=1.5x runtime
relations     synthetic family recovery > 80%; flat posterior -> Unknown
prediction    held-out NLL beats fixed-family baseline; ECE < 0.05
views         occlusion-aware captured gain >= 0.10 at the pre-registered budget
scale         worst-case held-out p90 <= 8%; 68/95 interval coverage
```

**Migration.** The `implicatemodel` audit found reusable container, ingest,
metrics and player infrastructure. `migration.md` specifies the extraction:
keep the `.rheob` container mechanics, redesign its contents as the procedural
seed, keep COLMAP orchestration, frame/edge/SSIM metrics and the Bevy menu;
drop the replay sections (frames/level/actors/atlases) and the RRT/game
ontology.

## 1e. Motto conformance and renderer boundary

The plan is not allowed to become a Cartesian second world. Code is split into
crates for compile/test isolation; the scene is still one Field–Region Complex,
one support, one provenance channel and one clock.

| Motto clause | How the plan honours it | Open task |
| --- | --- | --- |
| One undivided pre-space | evidence → relations → scene are projections of one complex | one-support audit (S1) |
| One generative pair | BA is inverse evidence; split/bind remains the generator | — |
| Many lawful projections | family posterior, held-out views, 2D lift, free-roam | — |
| One frame/FRC/active set/provenance/clock | one evidence record, one scene, one renderer clock | S1/S4 gates |
| Geometry/light dual | observed albedo/material/illumination, no bitmap | light/appearance layer (S2) |
| Camera idempotent | BA pose + covariance + held-out observer | — |
| Form not magnitude | NLL, coverage, AUSE, ECE, relation F1 | scale-invariance audit (S3) |
| One support, no per-object timers | tracks are modes on the support | S4 |
| Relation, not per-game | relation grammar; migration drops game ontology | — |
| Identity = provenance | evidence schema/provenance; no actor types; style panels labelled `observed`/`inferred`/`authored` | — |
| Observed never upgrades | `Observed`/`Inferred`/`Hypothesized` audit; observed outranks hypothesized in the style join (§4b) | — |
| One renderer | `rheo-dzog-render` only | confirmed |

**Renderer boundary.** The plan exclusively uses `rheo-dzog-render`. The
existing Bevy `dzog-play` is a presentation shell: window, input, menu,
screenshot/video recording, consuming the renderer's RGBA. No Bevy render
pipeline, no `rheo` renderer, no `rheo-hd`, no second scene clock. `dzog-play`
absorbs the RheoPlay menu; it never becomes a second renderer.

The open items are tracked in `tasks.md` (S1, S2, S3, S4, S5); they are not
optional polish.

## 1f. Held-out visibility and scale (2026-11-22)

Two design facts are now measured, not assumed.

**One observer projection.** `CameraPose::project` is the sole quaternion and
pinhole projection in the evidence path. Reprojection, reprojection error,
active-view visibility, and TSDF occlusion masks all call it. The camera is an
observer idempotent; there is no second projection convention in the generator.

**Visibility is occlusion-aware.** Active views are selected by new visible
support under a measurement field, not by pixels or by frustum coverage alone.
Dense MVS produces a TSDF; `occlusion_masks` raycasts the segment from each
candidate to each evidence point; `select_active_views_masked` greedily
maximises new support. On a multi-room Q2 RTX capture (3–13 s, 48/60
registered, 48/48 dense, 384³ at 0.123 m) the captured pool gives:

```text
5 views   active 0.894   uniform 0.856   gain 0.038   pre-registered gate FAIL
4 views   active 0.884   uniform 0.660   gain 0.224   PASS
3 views   active 0.871   uniform 0.709   gain 0.161   PASS
2 views   active 0.818   uniform 0.392   gain 0.426   PASS
```

The 5-view budget saturates this 48-frame path; the selector itself is
validated at 4/3/2 views. A larger 12–32 s cave→outdoor→hall path
(50/80 registered, 50/50 dense, 384³ at 0.530 m) does not restore 5-view
headroom: active 0.674 vs uniform 0.664, gain 0.009; 4/3/2 views are
0.019/0.028/0.034, all below the gate. More rooms made the uniform sample
more diverse, not the selector more useful. The film-run pools remain below
the 5-view gate (0.015 tail, 0.029 original), and the synthetic-pose orbit
pool passes (0.138; 0.280 on the new tail). The fixed captured 5-view gate is accepted as **data-limited**; synthetic and
orbit validation stands. No per-game branch was added.

**Scale is capture-dependent.** On the unused film-run 18–24.7 s window
(54/54 registered, 16,232 points, 53,167 holdout observations) the absolute
5/8/12 gate passes with Student-t (mean 4.02%, p90 7.29%, max 9.80%) and
10-segment interpolation (1.85/3.53/5.05%); local-linear misses p90 at 8.19%.
The original holdout still has local p90 8.30% and segment p90 10.60%. The new
window is nearly flat (segment scales 0.611–0.616 m/unit), so its shuffled
controls are non-discriminative. The fit-residual and empirical-Bayes intervals fail 0.185/0.370 and
0.741/1.000. A conformal hierarchical interval (between-observer tau plus fit
sigma, leave-one-out empirical quantiles) passes the original holdout
0.700/0.950 and the new tail 0.704/0.963; q68/q95 are 1.10/2.70 and 1.18/1.99.
The leave-one-out interval gate is closed on both captures; independent
confirmation is pending. The point scale was extrapolation-sensitive: local
linear remained at p90 8.30% on the end holdout. An **extrapolation-aware**
model — local linear inside the fit path, global linear trend outside anchored
at the nearest fit boundary — reaches mean 4.48%, p90 **7.98%**, max 11.50% on
the end holdout and 1.31/2.54/3.91% on the tail; shuffled means are 5–6% and
1–2%. The 5/8/12 point gate is met on both captures. A spanning fold (film-run
frames 8–19, 0.70 m variation, fit on both sides) also passes local-linear
0.68/1.43/1.68% and robust 0.54/1.06/1.23%. The flat-tail control is
non-discriminative; an independent varied capture is the remaining
confirmation.

## 1g. Doom second-family audit (2026-11-22)

`sources/doom_gameplay_raw.webm` (70 s, 854×480) supplies a room→door→enemy
slice at 44–54 s. Cropping the HUD/weapon to the top 360 rows gives a clean
SfM run: **60/60** frames, 3,737 points, median 0.570 px / p90 1.544; dense
60/60 at 854×360; TSDF 384³ at 0.182 m. The dense relation null finds **one
bounded aperture of 2.00 m against 0 in the structure-preserving null**; this
is the first real S2 aperture pass. Containment/connectivity remain open
(data-limited). The occlusion-aware active-view gain is 0.013 at five views,
so this segment has no S3 headroom. The Doom tracker admits a real mover:
motion [20, −18] px, residual 7.52 px, **3.58×** > 3×, confidence 0.909,
`translation`/`animating_asset`. Agency remains observational.

The next Doom gate is a generic room→door→key→enemy level on the one support,
with no Doom branch, texture or sprite. The source is a second family, not a
new renderer. That mission now completes in the generic room (420 frames, 8.65 m, HP 3/3,
enemy 0/3, `out/313_rheoplay_mission.mp4`) and in a Doom-derived inspired
two-room/corridor scene (720 frames, 20.32 m,
`out/315_rheoplay_doom_corridor.mp4`). The latter packs dense Doom relations
into an `ecrs/procedural/1` seed with a 20×20 m room, red door frame,
partition/gap and crates; panel collision makes the partition a real barrier.

The wall-frame completion (P4.6b) goes further: the dominant 45° plane family
is rotated into its own frame, the observed wall is Z=23.6, and the opposite
wall, sides and ceiling are inferred from the camera envelope and plane
support. A partition/corridor closes the unseen room; panel collision applies.
The mission completes in 520 frames / 22.32 m
(`out/316_rheoplay_doom_wall.mp4`). A hostile agent now closes on the player at
1.2 m/s with panel collision and contact damage; the corridor mission completes
at 560 frames / 22.25 m with HP 2/3
(`out/317_rheoplay_doom_chase.mp4`); hostile ranged bolts give 600 frames,
HP 1/3 (`out/318_rheoplay_doom_fire.mp4`). A style pass adds 38 panels with
wall ribs, hazard strips, slime, screens and emissive ceiling strips; the
enemy is a procedural torso/head/horns/eyes/limbs body and the weapon is a
barrel/receiver/sight viewmodel. Mission: 480 frames, HP1/3
(`out/320_rheoplay_doom_surface.mp4`). A 136-colour observed Doom palette with
4×4 Bayer dither gives the style clip `out/321_rheoplay_doom_style.mp4`
(480 frames, 640×360, HP1/3); no bitmap is sampled. The HUD is composited
after quantisation with hard 1-bit glyphs and a 1 px black shadow, so text stays
crisp. A 2.5D sector pass adds five 0.12 m stairs, a 0.62 m platform, hazard
nosing and a lit exit door; the actor climbs Y −0.15 → 0.42 and finishes in
520 frames (`out/322_rheoplay_doom_sectors.mp4`). Panels may name analytic
forms: ten walls use corrugated sheet metal and five floors troweled concrete,
both sampled from world position with no bitmap. A red light at the hazard door
adds a saturated sector; measured luma is **53.79–128.27, mean 85.05** against
source **57.35–111.52, mean 93.55**. A lethal hit now collapses the monster away
from the attacker and leaves a corpse (`out/323_rheoplay_doom_death.mp4`).
Weapons are data: PULSE is a 15-frame single bolt; SCATTER is a 36-frame
three-pellet spread with a shorter, wider viewmodel. Select with `1`/`2` or
`--weapon 1`; the scatter mission is `out/324_rheoplay_doom_scatter.mp4`. The
monster gains a jaw, brow, shoulder spikes and claws, plus a pain flash on the
same body (`out/325_rheoplay_doom_monster.mp4`). Each bolt carries a 0.6
intensity, 2 m `RoomLight`, so shots pool yellow/red light on nearby surfaces
(`out/326_rheoplay_doom_bolts.mp4`). Corrugated walls add 1.25 m horizontal
and 2.4 m vertical panel joints with a bevel, reading as bolted techbase
panels (`out/327_rheoplay_doom_joints.mp4`). An optional bundle `style`
section supplies the weapon table and creature colours/scale; the same
corridor renders a green 0.8-scale creature with LANCE/HAMMER weapons
(`out/328_rheoplay_doom_altstyle.mp4`), and the default final clip is
`out/329_rheoplay_doom_final.mp4`. The HUD keeps seven status lines. The creature body is leaner: 0.20 torso,
0.14 head, 0.018 eyes, split thigh/shin and upper-arm/forearm joints
(`out/330_rheoplay_doom_lean.mp4`). Actor geometry is a data `BodyPlan` in
`body.rs`: 29 segments across Mass, Articulation, Armor, Surface and Marker
layers, projected by one function with angular LOD. Armor adds chest,
pauldrons and belt; the HUD is two lines. `pickup_plan` and `torch_plan` use
the same projector (`out/331_rheoplay_doom_plan.mp4`; armor
`out/332_rheoplay_doom_armor.mp4`). A second family, `brute_creature`, uses
the same 29-segment topology with heavier armor and shorter horns
(`out/333_rheoplay_doom_brute.mp4`). The 36-segment brute topology is carried in
the bundle `style` section (`out/334_rheoplay_doom_brute_style.mp4`). Mission
anchors and a `hold` guard are scene data. `nav.rs` projects a geodesic
`NavField` over the same panels; the mission uses direct seek when visible and
the field otherwise. The default mission stays green, and the alcove mission
completes (28.56 m, HP3/3, enemy0/3, Done, `out/339`). Level variety is a
mission through a second sector; free-look from the same bundle shows the
blue room, while the scripted fight frames the threshold. Creature
contrast uses darker skin, dark steel armor, amber eyes and a 35% pain flash
(`out/336_rheoplay_doom_creature_contrast.mp4`); a Detail layer adds teeth and
shoulder plates (`out/338_rheoplay_doom_detail.mp4`). Stronger blue-sector
tuning was rejected for no visible blue read. The recorded HUD is a 36 px
one-line status strip with a procedural face (`out/337`/`out/338`/`out/339`).
A Wolf3D case runs from scene/style/palette data only: blue brick (material
base/accent), cyan frames, pistol, HP10 and a green mutant
(`out/340_rheoplay_wolf3d_style.mp4`). A Blake Stone case adds blue-grey tech
walls, orange banners, HP100 and a green alien
(`out/341_rheoplay_blake_stone_style.mp4`). Wolf coherence uses a 19-segment
guard, cyan trim, key plate and ceiling fixtures
(`out/342_rheoplay_wolf3d_guard.mp4`). A modern-port pass adds `HudStyle`
colours, centred viewmodel placement and lighter GI surfaces
(`out/343_rheoplay_wolf3d_modern.mp4`); doors emit a nine-slat sliding leaf
(`out/344_rheoplay_wolf3d_door.mp4`); the guard carries a data-only rifle
(`out/345`). A Quake 1 case adds dark stone brick, torch sconces, shotgun,
HP100, brown ogre and a stair/platform (`out/346`). The scene lift takes a
coarse **terrace** (start/end, width, from/to) and emits
`ceil(rise / step)` solid treads; the potential then cuts every panel top with
body headroom, so no staircase is authored tread by tread (`out/348`). A
presentation pass adds a centred classic status plaque, data weapon parts and a
scale-driven ashlar form; the crypt is 12×6×18 m with pillars, beams and an
apse (`out/349`). A modern Doom pass adds tech-panel form 9, scene capsules,
a full pixel HUD, lift doors and GI (`out/350`); a humanoid skeleton generator
with parent-following pose replaces the capsule blob (`out/351`). A single-frame HSV scan was falsified on a fireball and replaced by
process-first discovery (`rheo-track::holo`, `rheo evaluate entities`) plus
coarse-to-fine holographic unfolding (`dzog-play::unfold`, metric EDT +
Fourier spine + closed-loop IoU). One `HumanoidBuild` generator with `clothing`/`headgear`/`jaw`/`held_reach`
projects Wolf3D (`out/357`), Quake 1 (`out/358`), and Doom (`out/359`)
through a single tight-AABB sphere-traced **Holographic Field Body**
(`trace_holon_field`: tapered cones, `smin`, negative carving, 3-octave gyroid
relief, 3-tap cavity AO, PBR metallic/roughness), and `dzog-play::sculpt` unfolds one 4-scale implicate `FormGenome` field via
head-concentrated Surface Nets + Clifford PGA ($C\ell_{3,0,1}$) motor skinning
onto `FieldScene::set_dynamic_mesh` (Wolf3D `out/360`, Quake 1 `out/361`,
Doom `out/362` — 2–5× faster than raymarched capsules), while `solve_hologram`
competes `MedialUnfold`, `HumanoidParametric`, `OrbParametric`, and
coarse-to-fine `SculptedHolon` against the observed target.
Dense evidence is load-bearing: the
bounded aperture is 0 on sparse and 2.00 m on dense. Held-out replay gives
SSIM 0.2163 / edge 0.135 / RGB MAE 65.95 (albedo fit 0.165/0.191); the source
camera looks away from the observed plane family and there is no texture,
sprite or Doom relation ground truth. P4.7 is data-limited and accepted by the
user on 2026-11-22; P4.6b is the completion pass.

## 1h. Capture viability for observed style (2026-11-23, revised)

Observed style transfer needs a second *viewpoint*. Whether that viewpoint can
be recovered is a property of **surface detail and parallax**, not of medium:
photographic footage and photoreal game footage behave alike, and the failure
mode is sparse or ambiguous texture, not "it is a game". Instrument:
`rheo evaluate sfm-health --evidence <json> [--frames n]`.

```text
source                              registered   points   camera span   cloud span   verdict
film-run 2..12 s (phone)            40/40 100%    12,082        9.39        44.77    usable baseline
Overwatch 58..70 s (1280x600)       35/36  97%     3,242       13.72        51.64    usable baseline
Overwatch turn (640x360)           120/120 100%    7,517       11.70        41.57    strips, not usable (below)
Quake 1 8..22 s  (854x384)          25/42  60%       721       31.73       387.34    usable baseline
Doom 44..56 s    (854x300)          18/48  38%       207      1.1e7 (!)      1.75    DEGENERATE, gauge blown
Doom 10..30 s    (854x300)           7/80   9%       425        9.92         0.00    DEGENERATE, no cloud extent
Wolf3D 20..38 s  (320x150)           0/72   0%         -           -            -    no initial image pair
Wolf3D 85..100 s (320x150)           0/60   0%         -           -            -    no initial image pair
```

**The screen-locked silhouette, not a guessed crop.** HUD and viewmodel are
observer-attached: they hold still while the world moves, so their shape is
*measured* (`rheo ingest hud-mask`, the same stability law as entity discovery)
and passed to COLMAP as an ignore mask. A fixed rectangle both over-crops world
pixels and under-crops the viewmodel. On Doom 44–56 s the difference is decisive:

```text
Doom 44..56 s   fixed 854x300 crop      18/48   38%      207    gauge blown   DEGENERATE
Doom 44..56 s   full frame + silhouette 43/48   90%    3,171    span 2.2e6 vs 2.1e6   usable
```

The mask is not a cure-all, and it isolates the real cause rather than hiding it:

```text
Wolf3D 85..100 s  fixed 320x150 crop     0/60    0%      -     no initial pair
Wolf3D 85..100 s  full frame + silhouette 0/60   0%      -     no initial pair
```

Wolf3D fails with or without the mask, so for that footage the blocker is surface
texture (one repeated tile), not the overlay. The mask neutralises the overlay
term; what remains is the texture term.

**What separates the rows.** Unique, high-gradient surface detail plus real
translation gives a healthy gauge — phone footage and photoreal games both clear
it, and Quake 1's 2.5D architecture clears it at lower support. Sprite-era
low-resolution flat-shaded walls (Wolf3D, one repeated tile) yield no initial
pair at all, and a near-stationary segment (Doom 44–56 s) yields a blown gauge
even when frames match. The Doom result is a segment and era property, not a
statement about id Tech: Quake 1 in the same pipeline registers.

**Registration is not reconstruction.** A high registration count on a thin
cloud still yields no second viewpoint. The decisive test is not the gauge but
whether one plane absorbs the cloud:

```text
doom 44..56 s, masked   43/48, 3,171 pts   one plane absorbs 3171/3171 at tolerance 0.02,
                                          residual 0.033 over a 30-unit span; normal [0.10,0.29,0.95]
planarity (l_min/l_max) film-run 0.810 | Overwatch 0.651 | Quake 1 0.345 | Doom-masked 0.104
```

A near-stationary player looking at one wall reconstructs that wall. `sfm-health`
therefore reports planarity beside the gauge: a cloud collapsed onto a plane has
a sound-looking scale ratio and no 3-D structure.

**Planarity is necessary, not sufficient (2026-11-24).** A rotation-only capture
can clear the planarity verdict and still carry no surface. On an Overwatch
camera turn (120/120 registered, 7,517 points) the planarity is 0.366 — above
the 0.01 cutoff — yet the plain 0.05 m fit's dominant plane has 2,845 inliers
that project to a thin band, and the top view shows every plane's support as a
1-D strip or arc. `stable-primitives` (5 seeds, quorum 3) rejects the dominant
fit and keeps two car-side strips, a façade strip, the ground, and one building
edge. The cause is the missing baseline: a turn in place triangulates the same
features to arcs at arbitrary depth, and a plane is tangent to an arc. The
discriminator is the shape of each plane's own inlier set (area patch vs strip),
not the cloud's global eigenvalue ratio. Such a window is unusable for a seed,
for relation labels, or for a second viewpoint.

**Consequence for the generator.** Where poses exist, `--view <png>@<pose.json>`
takes them as `Observed`; where they do not, relation completion (§4b) fills the
residual panels as `Inferred`. Both labels are earned, and neither is invented.
Building a bundle *in the SfM frame* needs a volumetric reconstruction — Overwatch
clears it, Doom does not — and an Overwatch seed does not exist yet, so the
blocker there is scene construction, not capture.

## 2. The generative pair

Every generator is a composition of two operations:

- **Split** — a region is distinguished into subregions by a boundary plane
  (a wall into bays, a ceiling into ribs, a floor into slabs, a facade into a
  window opening).
- **Bind** — a material, emitter, or medium is bound to a boundary (red enamel
  to the sign wall, glass to the window, concrete to the floor, a sun direction
  to the sky boundary).

Split and bind are the one generative pair. A generator is a *section function*
`G(seed) -> SectionProjection`; it does not add a second object registry. The
seed is a short vector of field quantities — dimensions, pitches, depths,
roughness, reflectance, emitter intensity, sun angles — not vertices.

Surface quality repeats the pair at micro scale. A material form is a height
relation plus a secondary tone (`base` paint, `accent` weather): trapezoidal
steel ribs, concrete aggregate, paint wear, seams, rust, and cracks are all
evaluated from world position and the boundary normal. The record carries
`kind, depth, scale, anisotropy`; it never carries a bitmap or an identity.

The grammar is small and compositional:

```text
World     := Corridor | Hall | Street | ...
Corridor  := Room × Ceiling × Floor × Wall × Wall × Sources
Ceiling   := Slab [Rib]*
Wall      := Bay [Window | Sign | Cage | Panel]*
Floor     := Slab [Joint | Threshold]*
Sources   := Sky [Lamp]*
```

The same generator can build a Quake corridor, a supermarket aisle, or a
container walkway. No generator knows a game.

## 2c. Observed scene construction (`scene from-evidence`)

A seed can be built from a reconstruction instead of an author. `rheo scene
from-evidence` takes a metric evidence record and its fitted planes and emits an
`ecrs/procedural/1` bundle whose room, panels and camera come from the footage.

The chain is one observer and one prior:

```text
cameras        -> gravity (mean camera up vector)
gravity        -> rotation A that puts up on +Y
points         -> quarter-quantile extents (trim = 0.02 by default)
planes         -> horizontal / vertical census; support and cover chosen by
                  largest support on each side of the observer path
seed camera    -> recovered pose nearest the median eye height, then nearest
                  the room centre (never a rooftop)
gauge          -> scale = eye_height / (median camera height above floor)
room           -> the observer's own neighbourhood, sized by the median
                  horizontal point distance; the box is extended to contain
                  the camera and padded by 5% of its extent
roof           -> only if a supported horizontal plane clears the observer
                  head; otherwise the open family, as the generator already
                  models an apertured shell
lights         -> a grid at the room's own spacing, intensity ∝ spacing²,
                  radius ∝ spacing: illuminance is held, not the bulb
```

Provenance is split by what each claim rests on: the camera pose is
`observed`, the completed room and its six slabs are `inferred`, the frame that
supplied the pose travels with the seed (`scene.observed.seed_frame`) so a style
fit can observe it later.

Measured on Overwatch 58–70 s (35/36 registered, 3,242 points):

```text
rheo scene from-evidence  -> room 20.8 x 4.5 x 30.3 m, camera 1.60 m,
                             2 horizontal / 4 vertical planes, roofed
rheo theme fit (seed frame) -> 5 fitted: 3 observed + 2 inferred-relation, 1 unknown
rheo theme score            -> authored 0.1206 -> observed 0.0643  (1.9x)
clip                        -> out/375_overwatch_observed_seed.mp4
```

Three panels earn `observed` from a recovered pose on observed geometry — the
first time the style fit has been fed a pose it did not assume. The other two
walls complete by relation; the ceiling stays `Unknown` because the room is
open, which is the correct answer rather than a gap.

**Relation classes, refined.** A horizontal normal separates a *support* from a
*cover* — floor and ceiling are different functions and keep their side. A
vertical normal separates two walls of the same enclosure, which share a
material family, so left and right walls are one class. That single change took
the Overwatch seed from 3 fitted / 3 unknown to 5 fitted / 1 unknown without
touching the fit itself.

**The interior is fitted, not empty (2026-11-24).** A shell alone cannot explain
the points inside it. `scene from-evidence` therefore fits vertical cylinders
with the same law and options as `rheo evaluate cylinders` (radial tolerance
0.05 m, support >= 48, radius 0.05–0.5 m, height <= 6 m) and carries them as
`inferred` capsules. Cylinders passed in `--primitives` are kept too. On the
film-run seed (12,082 points, 40 cameras) this finds four posts and moves the
holdout relation agreement from **0.063 to 0.752** (112/1765 -> 1328/1765) with
no other change; a shuffled cloud scores 0.618, so the scorer's own tolerance
(10 cm + 3% of distance) still explains most arbitrary interior points. The
improvement is real, the P1 gate is not: the cylinders are fitted on all points,
not fit-split points, and the tolerance is 3–5x the fitted residual. The next
row is a pre-registered residual-scaled tolerance sweep with the same null.


**The frame is recorded, and the fov convention is the renderer's (2026-11-24).**
The seed has always been built through `world = scale * (A p - [0, y0, 0])` and
never said so, which is why a camera from the same reconstruction could not be
placed afterwards. The transform is now written into
`scene.observed.frame = {rotation, scale, origin}`, and placing the frame that
seeded a bundle reproduces that bundle's camera **exactly**:

```text
place: f_0018.png -> pos [1.060,1.600,-0.364] yaw 0.8718 pitch -0.5188 fov 32.25
       bundle     -> pos [1.060,1.600,-0.364] yaw 0.8718 pitch -0.5188 fov 32.25
       delta      -> dx 0.000 dy 0.000 dz 0.000 |dyaw| 0.0000 |dpitch| 0.0000 |dfov| 0.00
```

The stored `fov_deg` was also wrong for any non-square sensor. The renderer's
`fov_deg` is **vertical** and it applies the aspect to x, so matching intrinsic
pixel `x` requires `tan(fov/2) * aspect = width/(2 fx)`, i.e.
`tan(fov/2) = height/(2 fy)`. Storing `width/(2 fx)` put the horizontal angle in a
vertical slot — 63.3° instead of 32.2° on the 1280x600 Overwatch sensor — which
widened every observed mask by the aspect.

`rheo theme fit --evidence <json>` now places each `--view` camera by frame name
through that recorded transform, and is `Observed` when it does.

**The colour score cannot police a pose.** `score_scene_style` is a
pixel-weighted mean |dRGB| of panel albedo against the pixels that land on it, so
any projection averages to the frame's global colour and looks fine. Measured on
Overwatch holdout frames, a fit from a **different session** (Quake 1 poses with
the same frame names) scored *better* than the correct one:

```text
ow-session fit   holdout mean |dRGB| 0.1389
q1-session fit   holdout mean |dRGB| 0.1216     <- wrong session wins
```

So pose discrimination needs a spatial statistic. `boundary_coherence` asks the
one question a flat panel can answer: predicted panel boundaries must fall on
luminance edges. Paired per frame, correct vs wrong session: **4 wins, 1 loss,
3 frames unpaired** — directionally right and not significant at n = 5, which is
what a 3,242-point seed fragment can support.


## 3. The image is an observer

A camera is an observer idempotent. The target image supplies:

- **structural evidence** — vanishing lines, horizon, aperture rectangles, the
  repetition pitch of ribs, slabs, and windows;
- **photometric evidence** — region colours, the warm/cool split, the sun's
  stripe direction and softness, contact shadows;
- **provenance** — what is observed in the image, what the generator infers,
  and what the user constrains.

Edges are read as boundaries, not as texture. A repeated stripe is a *source
plus an occluder pitch*, not a painted gradient. A red region is a *material
bound* to a plane, not a decal.

## 2b. The holographic fractal unfolder (`HolonTree`)

An entity is one recursive **`HolonTree`**: the same Split/Bind pair repeated at
every scale, in parent-relative $C\ell_{3,0,1}$ motors
(`crates/dzog-play/src/holon_tree.rs`). There is no species registry and no
`if actor.kind` anywhere on the path.

```text
Scale 0  root core      inscribed EDT peak, observed roundness, symmetry
Scale 1  branches       principal-axis split of the residual
Scale 2  shells/carves  `Offset` armour, `Carve` sockets, emissive markers
Scale 3  micro-form     `sd_holon_atom` taper + harmonic relief + PBR
```

A node is `{motor, scale, shape[roundness, taper, shell], op: Union | Carve |
Offset, blend_k, mirror_x, material, relief, motion}`. `sd_holon_atom`
interpolates continuously between a rounded box and an ellipsoid, tapered along
its own axis, so one primitive spans a plate, a limb, a torso and an orb.

**Three laws, each bought with a measurement.**

1. **Structure before detail, with a precision floor.** The root must be fitted
   *before* branches exist, and a trial is rejected when its own projection
   leaves the observed silhouette (`precision < 0.96`). Fitting the root after
   the limbs inflated it until it covered them and the residual had nothing left
   to unfold — a bigger core is not a better core.
2. **Fold the residual under symmetry.** A symmetric target folds its residual
   onto one half and `mirror_x` supplies the conjugate side. Breaking out of the
   loop on the first left-side component meant the arms were never fitted.
3. **Split an elongated branch along its own principal axis.** One stretched
   ellipsoid smears a bent limb; a 2-D covariance axis plus the component's
   inscribed EDT radius gives the segment direction and girth, split into
   `round(half_len / minor)` pieces.

On a synthetic humanoid these three laws took silhouette IoU **0.657 -> 0.827**
and missed foreground pixels **175 -> 11**.

`GeneratorStrategy::FractalHolon` competes with the older strategies inside
`solve_hologram`; the winner keeps its tree in `UnfoldResult.holon_tree`, and
`CreatureSpec.holon_tree` renders it in-engine via `to_sculpted_body` (shared
Surface Nets + Newton projection + PGA bone binding). Measured against the best
of the other four strategies at `--grid 96`: Doom creature **0.724 vs 0.709**,
Quake 1 **0.669 vs 0.663**, Pac-Man creature **0.741 vs 0.706**, Pac-Man item
**0.761 vs 0.738**, Wolf3D guard crop 0.747 vs 0.772 (fewer nodes, equal edge).

## 4. Assembly as a search

```
image ──analyse──▶ constraints ──propose──▶ generator graph + seed
   ▲                                              │
   └──────── compare ◀── Dzog render ◀────────────┘
```

The renderer is the oracle. The fit is coarse-to-fine:

1. **Structure.** Measure the room extent and observer offset from the frame's
   vanishing geometry. Structure is evidence, not a free parameter: the fit
   changes style and light inside the measured room, and moves the observer
   laterally within it (`camera_x`) to match the near-wall weight. A projective
   line-meet camera recovers yaw/pitch from the corridor z vanishing point;
   fov requires a finite orthogonal (transverse) family. A one-point walkway
   leaves fov underdetermined, so it keeps a 70° prior rather than inventing a
   measurement.
2. **Repetition.** Fit rib/slab/window pitches by autocorrelation along the
   image's projective axes.
3. **Appearance proposal.** Project saturated region pixels onto their wall
   plane to propose a material segment: the red enamel's start, length, and
   colour. The proposal is observed evidence: its start, length, and hue are
   pinned, and the fit may only scale its reflectance (`sign_gain`). If the
   segment is slightly misaligned, an unconstrained colour fit would collapse
   the enamel to gray rather than correct the boundary.
4. **Light.** Fit the sun azimuth/elevation/intensity and the lamp set from the
   stripe direction, shadow length, and highlight placement.
5. **Detail.** Add or remove generator nodes (a sign band, a plant, a chipped
   edge) only when the structural metric asks for them.

The base room shell is the support, not a competing surface: `Portal` apertures
cut its faces, and authored panels bind material sections over it. Bloom and
mirror metal are evidence-gated too; the reference walkway is matte and has no
halation, so the generator leaves both off until an image asks for them.

Surface pitch is proposed before the fit. An oriented structure tensor returns
one Clifford object per surface mask: scalar gradient energy, a trace-free
bivector whose angle is the gradient orientation, coherence as the
bivector/scalar ratio, and a projected-autocorrelation pitch. The right wall's
measured pitch becomes `CorridorSeed::surface_pitch`; the fit does not rotate
that observed value, and the material form uses it for every container skin.

The scoring function is deliberately simple and inspectable:

```text
E = w_rgb · MAE(rgb) + w_edge · MAE(sobel) + w_chroma · chroma distance
```

A low-resolution render (320×180) drives the search; the final frame is
rendered at production size. The search is black-box and derivative-free
(coordinate descent with shrinking steps). A differentiable renderer is a later
refinement, not a requirement.

**Provenance is part of the result.** Every fitted parameter carries
`Observed` (measured from the image), `Inferred` (a prior chosen to close an
ambiguity), or `User` (a deliberate choice). The fit never upgrades an
inference to observation.

## 4b. Observed style transfer and its provenance join

The generator must replicate the *style* of the footage, not only its geometry.
`rheo theme fit` binds the style fit to the bundle's own scene, so the fit
changes pixels instead of producing a report.

**One observer per view, one projection.** Every `scene.panels[i]` is projected
through a camera into an observed frame; the pixels that land on it are its
observed mask, and `fit_surface_material` returns `albedo`, `accent`, `form`,
`form_scale`, `form_depth`, `form_anisotropy`, `roughness`, `metallic`. Panels
with no observed support keep their authored values and are counted `Unknown`.

**The projection is a join, not an average.** Colour accumulates per provenance
rank and a panel reads the highest-confidence rank with any evidence. Averaging
the ranks was measured and rejected: a stand-in view dragged a measured panel
from **0.0400 to 0.0754**. So a view from a reconstruction-grade pose is
`Observed`; a view from a supplied stand-in pose is `Hypothesized`, and it may
**only fill panels that no observed view reached** — and those panels are
labelled `inferred`. Observed never upgrades.

`rheo theme score` is the falsifier: pixel-weighted mean `|ΔRGB|` between each
panel's stored albedo and the observed mean of the pixels landing on it. A
bundle styled from the wrong footage must lose, and does:

```text
Wolf3D  authored 0.1271 | observed 0.0400 (3.2x) | wrong footage 0.1547 (worse than authored)
Doom    authored 0.1418 | observed 0.0393 (3.6x)
```

Multi-view fill holds the observed score bit-identical while shrinking the
unknown set: Wolf3D **12 -> 8** panels, Doom **62 -> 41**. After the Wolf3D
two-view fit the provenance partition is `{observed: 17, inferred: 4,
authored: 8}` — each label carrying exactly the evidence it earned.

**Unobserved panels are completed by relation, not by invention.** A panel no
observer reached still belongs to a surface relation: its thin axis (the normal
direction) and its side of the room. Panels of the same class share a style, so
the best-supported member speaks for the class — observed outranks
hypothesized, then the best-resolved patch wins. The filled panel is labelled
`inferred` and records `style_relation: "axis<k>:side<±1>"`. A relation with no
observed exemplar is not a licence: that panel keeps its authored style and
stays `Unknown`, because a relation cannot invent what no observation supports.

```text
Wolf3D  29/29 panels   17 observed + 12 inferred-relation + 0 unknown   |dRGB| 0.0400
Doom   115/118 panels  56 observed + 59 inferred-relation + 3 unknown   |dRGB| 0.0393
```

The three residual Doom panels are the +Z far wall, a class with no observed
member. They stay authored, which is the correct answer rather than a gap.

**Reflectance, not radiance — and the limit of a per-panel fit (2026-11-23).**
`fit_surface_material` returns the observed RGB as the albedo. That is a
*radiance*, not a *reflectance*: it already contains the source's own
illumination, and the field then lights it again. The correct relation is
`albedo = srgb_linear(observed) / E`, with `E` the same direct term the field
applies. `fit_surface_material_lit(..., Some(E))` implements it and a round-trip
test holds the identity `shade(fit(observed, E), E) = observed`. The un-de-litted
variant is retained as the default because the de-lit fit is only usable where a
reflectance can vary.

It cannot vary here. Panels are one flat albedo each, and the Doom ceiling is a
single 29 m slab, so an invented light pool lies *inside* one panel and a constant
reflectance cannot cancel it. Measured on `doom_modern`, applying the exact
de-lighting transform with the bundle's own lights and re-lighting it:

```text
                    plume   ceiling away   ratio   frame
as fitted           131.4       28.8        4.6     60.6
de-lit per panel     97.6       11.8        8.3     35.5
```

Worse on every line: the pool survives, the contrast rises, the frame darkens.
So de-lighting belongs at **per-pixel** granularity — the observed texture pages
the engine already carries (`page_snapshot`, `room_observed.wgsl`) — not per
panel. Until the fit returns a spatial albedo, the honest answer for a hot pool
on a flat dark panel is either that texture path or bounding the source's form in
the field; a per-panel constant cannot represent it.

## 5. The corrugated walkway

The reference image decomposes into a short graph:

| Evidence | Generator | Seed relation |
|---|---|---|
| narrow receding walkway | `Corridor` | length, width, height (vanishing geometry) |
| observer nearer the right wall | `RoomCamera` | `camera_x` |
| ribbed metal ceiling | `Ceiling::Ribs` + `CORRUGATED` | rib pitch, depth, paint wear |
| bright stripes on the floor | `Sky` sun + ribs/mullions | sun azimuth, elevation, intensity |
| window bays on the left | `Wall::Windows` | bay pitch, opening width, mullion depth |
| outdoor houses/street | `Sky` + outdoor ground/houses | horizon, ground albedo |
| gray corrugated container near the camera | `Wall::Panel` + `CORRUGATED` | steel albedo, measured surface pitch, rust accent |
| oriented surface evidence | `rheo-algebra::oriented` | scalar energy, bivector orientation, coherence, pitch |
| camera pose | `rheo-algebra::{Line2, Point2}` + Hough/VP | z VP, orthogonal pair, one-point fov prior |
| wall layer stack | `rheo-algebra::Plane3` | one base plane; steel, enamel, rib, cage, rail depths |
| red enamel segment behind it | `Wall::Sign` + `Wall::Cage` | proposed enamel colour, bar pitch, rails |
| troweled concrete floor | `Floor::Slabs` + `CONCRETE` | aggregate, mottle, stains, hairline cracks |
| tactile threshold and drain | `Floor::Threshold` | band width, bump pitch, grate pitch |
| caged lamps on the right | `Lamp` | spacing, intensity, colour |

The target is underdetermined: many worlds project to similar pixels. The
generator returns a **family**, and the user resolves the ambiguity by adding
or removing nodes, or by pinning a parameter. That is the "interactive" part:
the search proposes, the human composes.

## 6. What the engine gains

- **Worlds from evidence, not assets.** A photograph becomes a seed; the seed
  emits sections into the one `FieldComplex`. No bitmap, no imported model.
- **Relighting by construction.** Because the output is a section/material/
  source scene, moving the sun, opening a window, or changing the wall colour
  is a parameter edit, not a re-bake.
- **Surface as form, not paint.** Steel ribs, paint wear, concrete aggregate,
  stains, cracks, and the cage's occlusion are world-space height/tone
  relations on the same material record. They respond to light and survive a
  new camera without a bitmap.
- **Reuse across games.** Corridors, halls, streets, and facades are relations,
  not genres. The same `Corridor` generator serves Quake, a supermarket, or a
  container walkway.
- **Honest inference.** The metric, the seed, and the provenance labels are
  saved next to the render. A failed fit is a labelled family, not a fake.

## 7. Crate shape (scientific target)

The generator is split along the inference pipeline, not by game type. Existing
crates keep their names; no second algebra or player is created.

```text
rheo-algebra          PGA/CGA/groupoid/cl4/spectral/oriented (exists)
rheo-evidence         poses, points, depth, primitives, covariance, provenance
rheo-ingest           frames, COLMAP SfM/MVS, numerical BA, dense evidence
rheo-geometry         primitive fitting, motors, incidence, Grassmann-Cayley
rheo-relations        relation grammar, factor graph, MDL, model selection
rheo-inference        posterior, calibration, active views
rheo-scene            family/seed -> procedural sections (split/bind)
rheo-bundle           procedural seed container: evidence/relations/family/constraints; legacy reader
rheo-metrics          RGB/edge IoU, SSIM, NLL, coverage, AUSE, ECE
rheo-bench            synthetic ground truth + film-run annotations + harness
dzog-play             existing Bevy player; absorbs RheoPlay menu/config/load/record
rheo-cli              thin ingest/bundle/fit/evaluate commands;
                      `theme fit|score` (observed style) and `evaluate sfm-health`
archived               `docs/archive/dzog-generators-2026-11-22` (M5); modules migrated
rheo-dzog-render      the one renderer
```

Dependency direction:

```text
algebra -> evidence -> geometry -> relations -> inference -> scene/render
             |                                  ^
             +-> ingest                         |
bundle, metrics, player, bench, cli at the edges
```

The `dzog-generators` staging crate is archived. Its useful modules were migrated
or superseded by `rheo-evidence`, `rheo-geometry`, `rheo-relations`,
`rheo-metrics`, `rheo-bundle` and `dzog-play` as their APIs stabilized. The corpus and player depend on the small crates, not on the
umbrella.

## 8. Walking the level

The pilot `demo-gen1.sh` is archived with the umbrella. The active player is
`rheo-play`; the renderer demo is `demo3d`.

The demo writes `out/generator/fitted_seed.txt`, a complete seed record: room
extent, observed sign segment, colour proposal, and fitted style/light. The
walker parses that record, calls `observe_scene` once, and moves only the
camera over the resulting Field–Region Complex. It does not refit, re-observe
per frame, or author a second scene. Controls: WASD, mouse look, R reset, Esc.

## 9. Acceptance

Progress is a vector, not a still: **P0** evidence fidelity (held-out NLL,
coverage, relation F1), **P1** relational visual coherence (must-match
relations, held-out cameras, free-roam no collapse), **P2** playable coherence
(free body traverses, contacts, passes an aperture, returns), **P3** dynamics
and agency (intervention separates animating asset from agent), **P4**
generalization and cost. Every gate has a negative control; frame parity is an
observed-window diagnostic, not the product. The bot task is the product. See
[`tasks.md`](../tasks.md) and
[`docs/brainstorming/2026-11-22-progress-without-frame-parity.md`](./brainstorming/2026-11-22-progress-without-frame-parity.md).

Scientific acceptance (current program):

`rheo evaluate covariance --split fit|holdout` reports discrete normalized AUSE
against mean per-camera reprojection residual, using conditional translation
sigma as the ranking score. It averages retained mean-error gaps to the oracle,
normalized by full-set mean error. Uniform and reversed rankings are controls;
rescaling sigma does not change AUSE. Covariance uses the same observations, so
this diagnostic does not certify independent pose accuracy.

`rheo evaluate relations --primitives FIT.json --reference LABELS.json` reports
typed, undirected edge F1 and TP/FP/FN. Supply an independently labelled,
exhaustive edge list (`[{"a":0,"b":1,"kind":"orthogonal"}]`) over the exact same
primitive indices. An index is not a correspondence across separate fits.
For partial review use `{"pairs":[[0,1]],"labels":[...]}`: only those pairs
count, and an empty scope has no score. Report the scope alongside F1.

- The automatic evidence pipeline reproduces the film-run SfM/scale and
  synthetic ground-truth primitives within tolerance.
- Covariance is calibrated: 68/95% coverage within 5%; AUSE improves with
  uncertainty.
- The relation posterior recovers the generating family on synthetic >80%; a
  flat posterior is reported `Unknown`.
- Held-out predictive NLL beats the fixed-family pilot; ECE < 0.05.
- The scene is ordinary Dzog: sections, materials, sources; no second renderer,
  no bitmap, no per-game branch.
- A scene builds from the bundle alone; no frames, level record or texture is
  required.
- The evidence record/fit metadata are written to `out/` with an MP4
  checkpoint.

Pilot acceptance (frozen, for comparison):

- The fitted image improves the structural + photometric metric over the
  initial seed by a measured margin.
- The seed round-trips through a scene and renders deterministically.
- The target, initial, fitted and metric history are written to `out/`.

The generator does not claim to recover the photograph's unique world. It
claims something more useful for an engine: a lawful, editable world that the
image constrains, with calibrated uncertainty and a measured gap when it does
not.
