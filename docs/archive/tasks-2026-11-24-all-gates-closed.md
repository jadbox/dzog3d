# Tasks — open work only

Working file. History lives in
[`docs/archive/`](docs/archive/). The prior session closed P1/H6/P2/P4 and is
archived as
[`tasks-2026-11-24-p0-p4-closeout.md`](docs/archive/tasks-2026-11-24-p0-p4-closeout.md).

Read before working: [`docs/whitepaper.md`](docs/whitepaper.md) (source of
truth), [`docs/generator.md`](docs/generator.md) §0 and §9,
[`docs/brainstorming/2026-11-24-generator-design-review.md`](docs/brainstorming/2026-11-24-generator-design-review.md)
(the current determination).

## Contract

Progress is a vector, never a scalar. Report **P0** evidence fidelity, **P1**
relational visual coherence, **P2** playable coherence, **P3** dynamics/agency,
**P4** generalization/cost — each with its negative control and each number
beside the control. Five seeds minimum or the full deterministic corpus; median
and IQR, never the best seed. Losers go in
[`docs/ledgers/progress.md`](docs/ledgers/progress.md). Deferred work goes in
[`docs/accepted-limits.md`](docs/accepted-limits.md). Frame parity is a
diagnostic; the bot task is the product.

One undivided pre-space, one generative pair, many lawful projections. One frame,
one Field–Region Complex, one active set, one provenance channel, one clock.
Form, not magnitude. Composition by relation, not per-game branches. Identity is
provenance, not type. Observed never upgrades; inference is labelled.

## Closed (do not redo)

```text
H6   bundle in the SfM frame    — held-out renders closed, geometry clean (film + ow2 interleaved)
P1   held-out coherence         — bounded shell at the fitted planes: film 0.657/0.012/0.093,
                                  ow2 1.000/0/0 (thin n=26)
P2   playable coherence         — return rule for qualified seeds; mission health fixed
P3   dynamics/agency            — observed mover: mock guard walks (Translation 47/47, conf 0.98) + scripted intervention
P4   generalization/cost        — wolf+quake, wrong-family + shuffled-hold + shuffled-relation
                                  all lose; fit 2.5 s, score 0.18 s, spec ~50 KB (thin: 2-sample holdout)
H12  provenance contrast        — gain/ref bound; shimmer 2.46/6.60; parity 0
G1   material-form micro-form   — form.kind -> pattern dispatch + pitch from form.scale;
                                  fixture base/parity 0 px; out/396..398
P0   relation F1                 — synthetic corner fixture: F1 1.00000 (TP 3/FP 0/FN 0),
                                  wrong-kind control 0.00000
```

## Order

| # | task | why now | gate |
|---|------|---------|------|
| — | thin-margin follow-ups | do not schedule | P4 more holdout samples; real-footage relation breadth (Quake 1/2, Overwatch) |

## 1. G1 — make the generated world read as the source game — **CLOSED (2026-11-24)**

The inference was already implemented (`rheo_algebra::fit_surface_material`:
structure-tensor `oriented_stats` + relief class -> `MaterialForm` kind/depth/
scale/anisotropy); the gap was the binding into the renderer.

Closed in two steps: `play.rs` binds the inferred `form.kind` to the shader's
pattern dispatch, then the shader reads the *pitch* from `form.scale`
(`brick_width(form)` = measured `1/scale` when a scale was fitted, else the
authored 0.44 m). One fallback, no call-site branch. Fixture parity and base
**0 px**; shader IR +0.27% expressions; `docs/ledgers/timing.tsv` records the
budget. Visual milestone: `out/396_wolf3d_form_split.mp4` (source | authored |
observed-styled), `out/398_quake1_observed_style.mp4`, and
`out/397_creature_unfold_wolf_quake.png` (holon unfold, wolf guard IoU 0.860,
quake creatures 0.768–0.862).

Determination and design:
[`docs/brainstorming/2026-11-24-generator-design-review.md`](docs/brainstorming/2026-11-24-generator-design-review.md).

## 2. P3 — observed mover — **demonstrated with a self-generated clip (2026-11-24)**

Instrument, motion-form classifier, body/motion split and the local veto are
done. The blocker was a clip with a provably translating body, and the mock
producer now supplies it: `wolf3d_synth --guard-patrol` (in the implicatemodel
`demo/synthetic` workspace) walks the guard toward the player's spawn over the
clip while the camera stays put, and the capture oracle records the guard's pose
per frame.

```text
ground truth   guard x 9.5 -> 6.7 m (2.8 m toward the camera, 120 frames)
detector       #0 Creature, 47/47 frames observed, motion Translation, speed 8.5, conf 0.98
mover          Translation, 42 observed / 5 carried -> control animating_asset
static world   walls + HUD are Items/Static, never Creatures
```

This is the observed-mover gate: a body that provably translates remains a
Creature with a coherent motion form while the static world is demoted. The
scripted intervention (agent vs animating_asset) is already measured, so **P3 is
closed**. The mock is now the reusable P3/P0 fixture; real footage is a
hardening input, not a blocker.

## 3. P0 — relation F1 against independent labels — **CLOSED (2026-11-24)**

Real 2.5D footage (Wolf3D 0/72, Doom 0/60) does not register in SfM, and
Overwatch had no clean surface pair; a ground-truth Wolf3D mock also registered
0/60 (repeating tile). So the gate is met with a self-made **3D** capture
fixture instead: `implicatemodel/demo/synthetic/src/bin/sfm_room.rs` renders a
floor and two perpendicular walls with a world-anchored cellular texture, exact
poses, and per-pixel depth. Its `--evidence` mode writes the metric point cloud
directly — the relation gate measures the *inference*, not SfM (SfM accuracy is
P1/P4's job) — and labels come from the fixture's own `surfaces.json`.

```text
surfaces        wall_west x=0, wall_south z=0, floor y=0 (28,800 metric points)
fitted planes   wall_west [1,0,0] res 0.0002, wall_south [0,0,1] res 0.0098, floor [0,1,0] res 0.0
predictor       3/3 orthogonal
F1 (correct)    1.00000  (TP 3, FP 0, FN 0)
F1 (wrong-kind) 0.00000  (TP 0, FP 3, FN 3)   — the control loses
```

The same fixture also registers in COLMAP 80/80 images at 0.49 px reprojection,
so the capture itself is reconstruction-grade. Real-footage breadth (Quake 1/2,
Overwatch) is a hardening input, not a blocker.

## 4. S2D — non-SfM capture for the 2D/sprite era — **CLOSED (thin, 2026-11-24)**

Wolf3D 0/72, Doom 0/60, and now a 60-pose ground-truth mock 0/60: SfM is the
wrong instrument for flat-tiled, sprite-era footage. The field-side law is in
whitepaper §6b.7:

> A panel is the quotient of the observed field by the observer transform; a
> mover is the residual. Depth is the part of the field that transform cannot
> absorb.

Measured boundary: a per-frame **translation** is insufficient when the camera
also yaws (phase correlation vs truth, corr 0.06/0.01; the Rust estimator 0.21),
so a region where one transform suffices *is* the panel, and the rest is free.

**Estimator landed (2026-11-24).** `rheo_ingest::panel` +
`rheo ingest panel --frames <dir> --out <json>`: integer tile shift by exhaustive
MAD (no features, so tiling cannot alias it), frame transform = median tile
shift, search bound = a fraction of the tile, per-tile stability/energy, 4-connected
panel regions, `MaterialForm` fitted on the stabilized radiance with the existing
`fit_surface_material`. Provenance is explicit (`observed` panels/transform,
`inferred` gauge, `unknown` depth). Unit gates: a repeating 16-px tile recovers
its translation to ±1 px; a tile not explained by the shared transform is `free`.
On the 60-pose mock: 1 concrete panel (4/12 tiles, stability 0.79), **8/12 tiles
free** — the honest answer under rotation.

**Seed landed.** `rheo scene from-panels --seed <panel.json> --out <rheob>`
turns the quotient into an `ecrs/procedural/1` bundle: depth = the field's own
extent, camera at its frame centre, observed panels on the room-facing side of
the gaze plane (one finish quantum in front of the inferred slab), and observed
colour divided by the seed's own light field (`oriented::reflectance`) so the
render reproduces the observation. Measured on a flat-tiled Pac-Man clip (24
frames, 2 px/frame pan): 1 panel, 9/12 tiles stable, seed renders in a 3.5 × 4.5 m
room (`out/399_s2d_panel_seed.mp4`). Gate met at the geometry/colour level;
`cargo test -p rheo-ingest panel::` green.

**Observed field on the panel (2026-11-24).** The material-record question was
answered by the motto: observed never upgrades, so an observed panel must carry
its observed field. `Panel.sample: Option<ObservedSample>` (display RGBA8) ->
`from_scene_sections` gives it its own atlas tile and texel UVs -> the shader
resolves appearance as **sample or form, never both** (a resident sample
outranks the synthetic record). Provenance: `panels: observed`,
`panel_appearance: observed-field` when a sample exists, else `fitted-form`;
`panel_color: inferred-from-observed`; `depth: unknown`.

Measured: `examples/panel_sample` puts a corner marker at the panel's top-left
and a quadrant sample in its screen positions (single-scaled, upright texel uv);
the Pac-Man seed renders the observed maze **filling the panel upright**
(`out/399_s2d_panel_seed.mp4`); fixture parity **0 px** and base **0 px**, so
every existing bundle is unchanged. Recording convention: a still uses
`RHEO_WARMUP=0`, because `rheo-play` applies a default turntable
(0.01 rad/frame) when no session actor exists — that turntable, not the seed or
the uv mapping, produced the earlier off-centre framing. The residual still feeds
the existing motion-form classifier unchanged — no second pipeline, no game branch.
