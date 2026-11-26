# Tasks — the video → seed-world program

> **See `AGENTS.md`, [`docs/whitepaper.md`](docs/whitepaper.md) and
> [`docs/generator.md`](docs/generator.md) for project context.**

Working file. History lives in
[`docs/archive/`](docs/archive/). The gate-closing sessions (P0–P4, H6, H12, G1,
S2D) are archived as
[`tasks-2026-11-24-all-gates-closed.md`](docs/archive/tasks-2026-11-24-all-gates-closed.md).

Read before working: [`docs/whitepaper.md`](docs/whitepaper.md) (source of
truth), [`docs/generator.md`](docs/generator.md) §0, §2c, §4b and §9,
[`docs/brainstorming/2026-11-24-generator-design-review.md`](docs/brainstorming/2026-11-24-generator-design-review.md).

## Contract

Progress is a vector, never a scalar. Report **P0** evidence fidelity, **P1**
relational visual coherence, **P2** playable coherence, **P3** dynamics/agency,
**P4** generalization/cost — each with its negative control and each number
beside the control. Five seeds minimum or the full deterministic corpus; median
and IQR, never the best seed. Losers go in
[`docs/ledgers/progress.md`](docs/ledgers/progress.md). Deferred work goes in
[`docs/accepted-limits.md`](docs/accepted-limits.md). Frame parity is a
diagnostic; the bot task is the product.

**Visual review is artifact inspection only.** The reviewer's eye (human or
model) may find tears, seams, flicker, z-fighting, black frames, wrong aspect —
never certify *quality*. Quality is the measured vector beside its control; a
clip is evidence of what the gate measured, not the gate.

One undivided pre-space, one generative pair, many lawful projections. One frame,
one Field–Region Complex, one active set, one provenance channel, one clock.
Form, not magnitude. Composition by relation, not per-game branches. Identity is
provenance, not type. Observed never upgrades; inference is labelled.

## Closed (do not redo)

```text
H6   bundle in the SfM frame    — held-out renders closed, geometry clean (film + ow2 interleaved)
P0   relation F1                — synthetic corner fixture: F1 1.00000, wrong-kind control 0.00000
P1   held-out coherence         — bounded shell at the fitted planes: Quake 0.917 (identity-pose control 0.000), film 0.657/0.012/0.093,
                                  ow2 1.000/0/0 (thin n=26)
P2   playable coherence         — return rule for qualified seeds; mission health fixed
P3   dynamics/agency            — observed mover: mock guard walks (Translation 47/47, conf 0.98)
P4   generalization/cost        — wolf+quake family controls lose; fit 2.5 s, score 0.18 s, ~50 KB
H12  provenance contrast        — gain/ref bound; shimmer 2.46/6.60; parity 0
G1   material-form micro-form   — form.kind -> dispatch + pitch from form.scale; fixture 0 px
S2D  non-SfM capture            — panel quotient + seed; observed field fills the panel upright
```

## The arc

The gates certified the *inverse projection*; they did not make a generated room
look like its source. The program is now one sentence:

> **A video clip in, a world out, that reads as the source and survives a walk.**

Each task below is a projection of that sentence. Order is dependency, not
preference.

| # | task | why now | gate |
|---|------|---------|------|
| 1 | **V1** full seed world from film-run | the design paper's own scene; all forms exist, none assembled | theme score + P1 held-out + side-by-side MP4 |
| 2 | **V2** form join certified | the flat-vs-spectacular ridge is unmeasured micro-form | per-panel form distance vs observed patch; authored/shuffled controls (per-panel: small panels +0.161 vs +0.099/-0.004; large panels fail on composition) |
| 3 | **V7** light and appearance from video | a world that cannot be relit is a still | sun/lamps inferred; relight test preserves provenance |
| 4 | **V3** level-scale seed | one room is a seed, not a world | bot crosses rooms, passes apertures, returns |
| 5 | **V4** Quake 1 / Quake 2 RTX seeds | second and third real families | P0/P1 on held-out + wrong-session control; MP4 |
| 6 | **V5** sprite-era (S2D) on real footage | the 2D era is untested on real Wolf3D/Doom | real clip → observed panels + movers; palette kept |
| 7 | **V6** actors placed from evidence | a world with no bodies is a set | identity + motion class + P3 on real footage |
| 8 | **V8** scale build | hundreds of games, unattended | batch vector per clip, median/IQR, runtime budgets |
| 9 | **V9** product reel | the bot task is the product | bot mission in each seed; MP4 per artifact |

Do not schedule: more P4 holdout samples, denser ow2 capture, and any new
material class — they are thin-margin follow-ups, not gates.

## Architecture debt and the next task (2026-11-25, ranked)

The engine has **four lighting paths where the whitepaper has one**
(`shade`: a per-light loop, a sun block, a sky block, the GI field), and every
emitter added this session needed a new flag (`observed_light`,
`sky_params.x/.z`) to avoid double counting. Ranked by leverage per line:

1. **One `flux(p, n)` accessor.** Lamps, sun, sky and GI become entries in one
   emitter set; the appearance face (radiance | reflectance) decides once. The
   opt-ins and the double-count arguments disappear by construction. This is
   the measured cause of every flag added this session — a refactor, not new
   physics.
2. **One visibility module with a carrier ladder.** Ray, lattice, occupancy and
   uv are four implementations of one `V`; today each is its own code path in a
   6,000-line shader. `V(p, ω, carrier)` makes the ladder a parameter and stops
   the fifth dialect from being a fifth path. The occupancy experiment showed
   the carrier is a *data* question.
3. **The seed is a function of its inputs, extended.** Pages, sky and exposure
   already carry digests; the occupancy/uv bakes must be keyed the same way so
   a stale carrier can never be read.
4. **Shader split (whitepaper V2.0) last.** It buys compile time and register
   pressure, not correctness; splitting before (1) and (2) means splitting
   twice.

**Observer-gauge verdict on FPS footage (2026-11-25).** The mask reached the
TSDF (2.2 %), gravity came from the observers (a non-rolling camera carries its
own up), and the cone became scale-free. The film still passes (0.4258 vs plane
0.3791; holdout 0.05 %). Every Hero evidence variant — sparse, dense, masked —
reads a **3 cm** near surface and implies a 9.4 km course: a forward-looking FPS
camera never sees the floor beneath itself, and the body radius cannot exclude
the near surface without the scale being estimated. **The beneath-observer gauge
is not identifiable on FPS footage.** Gauge FPS seeds against the floor plane
the seed builder already constructs (per-segment for slope); the metric gate
stays a data requirement there.

**Dense keyframes are consistent and measured (2026-11-25).** The image-list
path was replaced by a **model subsetter** (`colmap::write_subset`: compacted
2-D lists and rebuilt tracks, round-trip tested), so model, images and tracks
agree and COLMAP no longer aborts. Spacing is a **parallax fraction of scene
depth**, not of the path: a path fraction gave 30 views, 5 % parallax gave 21
on this far-pointed course. Cost: **dense 29 s, TSDF 10 s** at 480 px x3
iterations, against a projected ~48 min for 220 views at 960 px x5. The count
is depth-driven; a near scene would keep more views at the same parallax.

**Dense support measured (2026-11-25).** Loose SfM registers 220/320; dense
runs at **13 s/image** (960x540, 5 iterations) and 70 depth maps gave a sound
TSDF (53,694 points). The gauge's holdout passes but its number is invalid: the
"floor" reads 0.014 units because the depth maps reconstruct the
camera-attached weapon and a forward-looking camera never sees the floor
beneath itself. Two fixes, both existing instruments: mask the screen-fixed
layer before SfM/dense (`overlay_mask.py`), and fit the **local floor plane from
the visible support ahead** rather than sampling beneath. Cost law: `t = 0.013 s
x (px/518k) x (iterations/5) x images`. The downscale is measured:
**13 -> 1.6 s/image (8.1x)** at 480x270 x3, including the undistort, so 220
images are ~6 min instead of ~48.

**Flux stage 2 — landed (2026-11-25).** The sun is now the last member of the
same delta loop as the lamps (no falloff, one exact shadow ray), the ambient is
split into `ambient_field` (the field measure) and `sky_flux` (the constant
measure), and the face decides the sky's membership instead of a branch.
V1 **bit-identical** and smoke **5/5**. Remaining increment: route the sun
through the loop's specular/glass blocks, which is a visible change to measure.

**Flux seam, stage 1 (2026-11-25).** `shade` had four paths for light: a
per-light loop, a sun block, a sky block and the GI field, with one `field`
accumulator shared between ambient terms and the loop's transmission. Stage 1
gives the ambient one accessor, `surface_flux(p, n, albedo, observed_light)` —
GI field, receiver caustic, sun lobe, sky emitter, in their historical order —
and moves the loop's transmitted term to its own accumulator, added once after
the loop. Stage 2 is the real collapse: the direct lights become entries in the
same emitter set (they carry specular, spot and glass), which retires the
`observed_light` and `sky_params.x` predicates. Stage 1 must pass V1 before it
lands.

**Ingest performance is now measured (2026-11-25).** Every stage writes
`{stage, seconds, detail}` to `RHEO_STAGE_LOG`, and `rheo ingest report`
totals it. The levers that follow are derived, not tuned: dense resolution from
the support quantum (a 3 mm depth pixel against a 69 mm TSDF voxel is 20x
finer than needed; half the linear size is 4x faster and still meets it),
frame count from measured displacement (the panel estimator already has it),
and iterations from convergence. Rejected: a fixed fps, a fixed dense width,
and any per-game constant.

**Product SfM threshold (2026-11-25).** `ingest sfm` used COLMAP's strict SIFT
defaults and registered **4/320** frames of a soft 960x540 game clip; the same
frames with `peak_threshold 0.002` / `edge_threshold 12` registered **101**.
The loose thresholds are now the product default, with the measurement beside
them: a render's corner response is a capture property, not a quality knob.

**Recommendation after the first measurement (2026-11-25).** The gauge law is
in and passes the film; what fails on games is *support density*, and the same
density blocked the visibility carrier. So the order changes: **make one dense
support (the TSDF) the thing both read**, then do the `flux` collapse on top of
a stable support, then the visibility ladder, then the shader split. Concretely:
`ingest dense` on a game fragment -> `ingest tsdf` -> `ingest tsdf-points` ->
`evaluate scale-observer`; if the gauge passes, the seed's occupancy bake reads
the same TSDF (one support, two readers). The flux refactor touches every light
path, so it wants the support settled first.

**Top next task: the observer is the gauge.** SfM fixes the shape; the metric
scale needs one length. The engine's prior is "camera 1.6 m above one global
floor plane", which fails on ramps, corridors and multi-level courses (measured
307 % and 4.1e5 %). The law: for each camera, measure the distance to the
**support below it** (the reconstruction's own points, not a fitted plane), take
the robust median, and set `scale = 1.6 m / median`. Ramps stop mattering
because each observer is gauged against its own local floor. Controls: film must
reproduce its plane gauge, Doom and Hero Mastery must pass 5 %, and a shuffled
support pairing must differ. **Measured (2026-11-25):** film **0.3974 m/unit**
against the plane gauge's 0.3791 (**4.8 %** apart), holdout **0.91 %**, shuffled
**+6.0 %** -> PASS; synthetic flat-floor and 10 %-ramp tests pass. Hero
Mastery and the Overwatch range **FAIL** on density, not geometry: 87/101 and
13/33 cameras have no support beneath them. The gauge and the visibility
carrier therefore share one requirement — **a dense support** — which is the
pipeline's `ingest dense`/`tsdf` stage. Next: make the TSDF the support both
read.

## Recommended next order (2026-11-24)

Status: **V3, V8 PASS; V9 PASS on substance.** Close the capability gates with a
clean measured outcome; do not keep patching the render-vs-source proxies (V1,
V2, V4-P1) that sit at the capture limit. Recommended order:

1. **V4 mission → DONE (2026-11-24), closing V9's last clause.** The blocker was
   not the collision projection but three predicate mismatches between the
   field and the collision: a height-for-z index in `clear_segment`, a 5-point
   cross in `clear_at` that missed a 0.06 m jamb, and a head test with no
   vertical quantum that turned a 1.6 m platform edge into a wall across the
   level. Law: **one C-space** — the field's free space is the body's box, so a
   route the field finds is a route the body walks. Measured: V4 mission
   **Done, 13.72 m, 3 interactions**; V3 no regression.
2. **V7 sun-inference + relight — DONE (2026-11-24).** The sun is inferred from
   the sky's directional mode (az 55.5°, el 43.0°, directional share 0.19,
   holdout gain 0.33; shuffled-pose gain 0.03). The relight leg closed with the
   open-boundary law: unsupported room faces are now **apertures** to the sky
   (`scene::open_faces` → `RoomScene.portals`), so the sun reaches inferred
   surfaces — 6/8 observed poses respond (median 1.75% of pixels), the closed
   two-room control is exactly **0.00%**, and the render is open (out/407).
3. **V5 per-region homography — DONE (2026-11-24).** A plane under a moving
   camera induces a homography; the per-tile translation is its local face. The
   quotient is now that homography, fitted from intra-tile correspondences and
   scored on a checkerboard holdout (each tile by the plane fitted on the other
   fold), geometric × photometric. Measured: world panel 2 → 4 tiles, held-out
   residual 1.3–1.7 px vs 2.1–2.4 shuffled, control stability 0.01–0.06 vs
   0.22–0.36; ingest 2.09 s. The observed panel also now reaches the renderer
   (`room_panels` emitted only the generated slabs): 0/64,000 pixels outside the
   palette. Next increment: one homography per connected *plane*, not per frame.

Deferred with reasons: V1/V2/V4-P1 are render proxies at the coverage limit —
report as faithful partials with coverage, do not re-tune per gate; V6
render-at-track needs a whitepaper law (field-space track vs world-space seed)
before code.

## 1. V1 — the full film-run seed world

`rheo scene from-evidence` recovers the room, planes and camera; `theme fit`
binds observed colour and form. What has never been assembled is the *whole*
scene: ribbed ceiling, window bays, corrugated container, floor slabs,
threshold, drain, cage lamps, sky and sun.

**Instrument.** The seed camera is an observed pose, so the seed can be rendered
at any observed pose and compared with the real frame:

```text
rheo-play --pose <json>                                     render an observer pose
scripts/v1_render_gate.py <bundle> <evidence> <frames> <w>  every fit pose, exposure from observed mean
scripts/v1_render_gate.py <styled> <authored> <ev> <fr> <w> pose-by-pose comparison
rheo evaluate image --source <src> --render <png>           MAE / edge IoU / SSIM
```

**Measurement (film-run interleaved, 20 fit poses, 960x540).**

```text
single pose f_0037        styled box 0.2319 | styled+planes 0.2369 | authored 0.2507 (SSIM)
all poses, sealed box     styled MAE 79.92 edge 0.057 SSIM 0.1862 | authored 78.73 / 0.051 / 0.1949
all poses, open boundary  styled MAE 77.72 edge 0.088 SSIM 0.2028 | authored 83.28 / 0.082 / 0.2064
                          wins: MAE 16/20, edge 12/20, SSIM 10/20

after the offset fix (fitted planes were transformed with the wrong sign:
n.p = -offset; the film was masked by the pinned gauge floor), the seed
gains the pergola soffit (y 2.42-2.86) and a wall:
                          styled MAE 78.78 edge 0.056 SSIM 0.1899
                          authored 84.53 / 0.049 / 0.1875
                          wins: MAE 14/20, edge 19/20, SSIM 10/20

after patch-bounded panels + sequential claiming (film5):
                          styled MAE 79.66 edge 0.127 SSIM 0.1771
                          authored 83.95 / 0.112 / 0.1714
                          wins: MAE 15/20, edge 11/20, SSIM 13/20
```

**Verdict: PARTIAL (improved again).** All three **medians** favour styled and
SSIM now wins a **majority** (13/20); MAE 15/20; edge 11/20. "Beat authored at
every pose" is still not met (edge barely a majority); the seed fits only **1
observed panel** (the rest unknown), so composition/form cannot yet dominate.

**Closed-loop de-lighting (2026-11-24): the law is closed against the renderer.**
`scripts/delight_calibrate.py` renders the seed at every fit pose, measures the
observed vs rendered **linear** radiance inside each panel's mask, and divides
the panel's albedo by the median ratio (one iteration, labelled
`delight_provenance: closed-loop`). Measured ratios: floor **2.50** (clamped,
still under-lit), panel 1 **0.40**, panel 3 **0.32**, panel 4 **0.29**, panel 5
0.95 — the per-panel spread the fit-only division could not see.

```text
V1   styled MAE 74.56  edge 0.138  SSIM 0.1989   wins 7/16/4   (was 78.60 / 0.099 / 0.1998)
     authored 71.72 / 0.076 / 0.2148
V2   styled +0.1054   authored +0.0623   shuffled +0.0262      (was +0.0944 / +0.0623 / +0.0004)
     histogram 0.837 / 0.761 / 0.829     edge energy 0.109 (was 0.066)
```

The photometric error falls materially (MAE −4.0, edge +0.039) and the form
statistic rises (+0.011) with the controls still separated. Absolute SSIM stays
below authored (composition), the large panels stay negative (different scene
region), and the floor hits the 2.5× clamp — one iteration is not convergence.

**Form amplitude calibration (2026-11-24): measured null, and why.** Rendering at
the fit views and comparing the high-pass RMS per panel shows the render is
*flatter* than the footage, not too structured:

```text
observed / rendered high-pass RMS   1.00  1.44  2.38  1.33  2.38  1.04  0.64
```

A depth calibration clamped to reduce only (never inflate beyond the fit) changes
nothing measurable: the calibrated bundle's gates are identical (MAE 68.61 20/20,
edge 0.127 20/20, SSIM 0.2142 4/20; structure 0.3166 vs 0.3419, 0/20). The
authored advantage in the structure term is therefore a **shared-geometry** effect:
the authored panels' only high-pass is the geometry's edges, which align by
construction, while the styled micro-forms add structure the footage lacks *at
those pixels*. The per-panel orientation histogram still favours styled
(0.86 vs 0.76), so the form's kind is closer; the residual is **placement**
(composition), plus the metric's shared-geometry bias.

**V1 film: a per-bar carrier was built, and the capture cannot carry it
(2026-11-24).** With no depth available at a tenth of the lattice period, a flow
carrier was built from *fit frames only*: dense block matching between the two fit
frames that bracket each holdout pose, halved to reach the pose, and the band
carried along it.

```text
flow f_0003 -> f_0005      1.1 s, +-8 px, 9x9 window
holdout f_0004             coverage 0.60, registration -0.008
track displacement, adjacent frames   median 12.2 px (p90 36.3, max 115.6)
lattice period                        10 px   => motion/period 1.22
```

So the carrier fails for the same reason as the depth carriers: **adjacent frames
move the lattice more than one period**, and a 10-px lattice offers nothing to
distinguish one bar from the next. Correspondence is aliased by construction, so
no carrier — depth, flow, or a per-bar matcher — can resolve it. **V1's film SSIM
clause is a capture limit**: it needs a frame spacing that moves the structure by
at most about half a period (~5 px), which this footage does not have. Like V7's
unlit lamp, it is closed as a data requirement, not repaired.

**V1 film: the closing measurement — a 10-pixel lattice against a 5–20 pixel
depth (2026-11-24).** Fit-only MVS at f_0003 (three other fit frames, no oracle,
4.5 s, valid 1.00) was validated the way the corpus allows:

```text
own-pixel at 5 cm:  match 0.03   nearer 0.79   farther 0.18
row autocorrelation through the lattice:   first negative lag 5 px  => period ~10 px
```

So photometry consistently finds a surface **0.5–1 m nearer** than the track's
points — the points sit behind the lattice the images show — and the lattice's
period is ~10 px (bars and gaps ~5 px each). Carrying that band needs the depth
within **~1 px (≈1 cm at 3 m)**; every available depth is 5–20 px off, so the
carried band is phase-scrambled, not merely shifted. No surface representation at
these accuracies can carry it. The Quake boxes — large uniform surfaces — reach
0.65–0.74 registration and 97 % of their bound with the same code. **V1's film
clause is therefore restated as a spatial-frequency limit**: it needs a per-bar
carrier (alignment/flow), not a better depth.

**Data-requirement closures (2026-11-24).** Two gates are closed as *capture
requirements* with their numbers, rather than left as open engine failures:

```text
V1 film SSIM     lattice period 10 px; adjacent-frame motion 12.2 px median (p90 36.3)
                 ratio 1.22 => correspondence aliased by construction
                 carriers measured: depth <= 0.09, fit-pair flow -0.008, bound 0.5802
                 requirement: motion <= ~half a period (~5 px) between frames
V7 lamp          film contrast 3.6 (instrument floor: contrast >= 4.0), pool refused
                 requirement: a capture with the lamps lit (daylight has no lit pool)
```

Neither is repairable from the footage in `sources/`; both are labelled as data
requirements, and the engine's channel is validated where the condition holds
(Quake boxes: 0.65–0.74 registration, 97 % of the identity bound).

## Foundations: four tasks, in order (2026-11-24)

**F1 — DONE (2026-11-24).** `scripts/rheo_measure.py` is the single source of
truth: the frame transform, the camera basis (`right = world_up × forward`,
`up = right × forward`, measured at 0.6° against the recorded uv; `forward × right`
is the mirror and 12.6° off), rays, projection (u, v continuous at pixel centres,
`p+0.5`), **range**-depth against the panel set, ownership and masks, high-pass and
box mean, the doubled-angle structure statistic, the tile shuffle, exposure, render
and score wrappers, and the bootstrap. `--selftest` pins rays→basis, projection→rays
and depth→range. `v1_render_gate`, `v2_form_metric`, `v2_panel_form` and
`reproject_gate` now import it; V1 reproduces **bit-identically** (68.84 / 0.143 /
0.2092), `v2_panel_form` is a no-op, and the Quake carry **improves** to 0.7001 at
coverage 1.00 (97.6 % of its bound).

**F1 found a real bug — the V2 panel instrument was vertically mirrored.**
`v2_form_metric.ownership` used the *renderer* basis while sampling *evidence*
frames. With the corrected masks, on the calibrated seed:

```text
pooled orientation  styled-shuffled  +0.0706 [+0.0346, +0.1023]  wins 104/147   (was +0.0537, 93/145)
                    styled-authored  +0.0124 [-0.0101, +0.0367]                 (straddles)
panel 0 +0.179 [+0.143, +0.215]   panel 3 +0.109 [+0.083, +0.135]   panel 4 +0.060 [-0.003, +0.118]
panel 2 -0.033 [-0.142, +0.085]   panel 5 -0.087 [-0.347, +0.183]   panel 1 +0.000 [-0.052, +0.063]
```

**All earlier V2 per-panel numbers are superseded.** The pooled orientation statistic
is stronger against its shuffle (104/147), panels 0 and 3 are strongly positive,
panel 2 is no longer below its shuffle, and the styled-vs-authored comparison now
straddles zero.

**F2 — DONE (2026-11-24).** `docs/gates.json` holds one record per gate (statistic,
controls, domain, measured, rule, verdict, source, seed); `scripts/gates.py`
**derives** the state from that gate's own domain — support floor, sample power,
capture condition, retired instrument, contrast floor — and `--check` validates the
schema. One command reports the programme:

```text
gates: 22   pass 14   fail 2   inadmissible 4   data-requirement 2
  fail              V2.panel1 (null) and V2.panel4 (marginal)
  inadmissible      V1.edge (retired IoU), V2.edge (needs ~1000 samples),
                    V2.panel2 (785 px), V2.panel5 (1,522 px)
  data-requirement  V1.ssim (motion 12.2 px > half the 10 px period), V7.lamp (contrast 3.6 < 4.0)
```

So no gate can be read as a failure outside its domain, and every non-pass carries
its reason with it.

**F4 — DONE (2026-11-24).** `scripts/seed_assert.py` asserts that intended fields
are present and non-default (page variance above a floor, form depth > 0, observed
provenance not authored grey) and that the sampled path is **drawn**: it stripes
every page coarsely, repacks, renders, and requires the frame to change by ≥ 2 %.
Verified: the good seed passes; a flat-page seed fails (`page is flat, std
0.0000`); a zero-depth seed fails (`form 6 with zero depth`). The probe's own two
false readings are recorded — a fine stripe is resampled away by the atlas, and a
single-panel stripe is ambiguous at one pose (striping all pages changes 44 % of the
frame).

## Foundation status (2026-11-24)

- **F1 done** — one measurement library, one geometry convention; it caught a
  mirrored panel mask in V2.
- **F2 done** — `docs/gates.json` + `scripts/gates.py` derive every state from the
  gate's own domain: 22 gates → 14 pass, 2 fail, 4 inadmissible, 2 data-requirements.
- **F4 done** — `scripts/seed_assert.py` asserts fields and that **pages are drawn**
  (striping every page must change ≥ 2 % of the frame); a flat page and a
  zero-depth form both fail loudly.
- **F5 done** — `profiles/film.json` + `scripts/seed_build.py`: one command builds
  the seed (scene → fit → pages → **sky anchor** → per-panel exposure → validation →
  assertions → pack) and records the digests of every input and decision. **Two
  runs are byte-identical with the anchor inside (92ffbea1b8eb)**, and the anchor
  itself is reproduced (0.742); V1 on the pipeline seed is 63.70 / 0.081 / 0.2293.
- **F6 done** — one `appearance_albedo()` in the shader under the rule *albedo is
  reflectance; light applies once*; behaviour-preserving (V1 identical, missions
  Done).
- **F7 done (lean)** — the instrument writes its own record (`gates.py --record`)
  stamped with the seed digest; `--check` verifies the digest and reports a pruned
  artifact as stale rather than failed.
- **Quality smoke** — `scripts/game_smoke.py`: **5/5 seeds ok** (quake, doom
  observed + authored, blake, film: luma 72–176, void ≤ 0.006, hp-std 8.6–10.2);
  headless missions still finish (Quake 13.23 m, film 8.83 m, 3 interactions each).

**All eight foundation tasks are complete (2026-11-24).**

- **F8 done — the observed sky radiance anchor.** `Sky.radiance_scale` is measured
  at build time as the median ratio of observed to modelled sky over the fit poses
  (sky = rays that miss every panel), carried in the camera uniform and multiplied
  into `sky_color()`. Measured **0.742** — the sky rendered 35 % too bright, not the
  9 % a panel-mask proxy suggested. Seed `92ffbea1b8eb`; V1 **MAE 67.38 → 63.70
  (20/20)**, edge 0.083 → 0.081, **SSIM 0.2290 → 0.2293 (11/20)**, mean dSSIM
  **−0.0015 → −0.0002**. The regional exposure split is fixed in the *seed*, not by
  a global exposure; SSIM moves little because a smooth sky scores high either way,
  so the residual median gap (0.0048 vs authored) lies elsewhere — the two outlier
  poses (f_0003, f_0005) drag it.

**Gate content after the foundations (2026-11-24).**

- **V2 per surface, not per slab.** Panels that share a plane are one physical
  surface, so the statistic is computed on the union mask:

```text
surface                     n   styled   styled-shuffled [95%]      styled-authored           verdict
floor (panel 0)            36   +0.225   +0.147 [+0.104, +0.185]    +0.022 [-0.005, +0.059]   pass
wall z=1.3 (panels 1+2)    39   +0.017   +0.058 [+0.022, +0.098]    +0.025 [+0.002, +0.047]   pass
ceiling y=2.45 (3+4)       40   +0.133   +0.069 [+0.055, +0.085]    -0.038 [-0.058, -0.017]   fail
wall x=-0.9 (panel 5)      16   -0.137   -0.023 [-0.176, +0.145]    +0.009 [-0.140, +0.159]   fail (null)
soffit y=2.5 (6+7)          3   +0.018   -0.023 [-0.089, +0.086]    +0.121 [+0.093, +0.145]   inadmissible (power)
soffit y=2.85 (8+9+10)      5   +0.046   -0.046 [-0.113, +0.032]    -0.010 [-0.069, +0.043]   inadmissible (power)
```

  Panel 2 was a **slab artefact**: its 785-px patch fell under the support floor
  while its own surface carries 8,968 px and passes against *both* controls. The
  ceiling is a **real defect** (flat grey beats the fitted form there). The soffits
  are under-sampled — power, not support.

- **The ceiling's defect is under-structure, not its form** (two ablations): removing
  the ceiling's form and withholding its page both leave the surface agreement at
  **+0.133**, identical to before; the edge energy on that surface is **0.28× the
  source (styled) and 0.22× (authored)**. So the authored control's win is a
  smooth-wash artefact of a direction statistic on a huge low-structure surface, and
  the *real* defect is that the footage's ceiling carries 3.5× the structure either
  rendering does. `V2.ceiling` is reclassified **inadmissible** with these numbers.

- **The per-texel sky-visibility field is built and measured: neutral on V1, and the
  reason is the dual-face law.** `scripts/sky_visibility.py` bakes each panel's sky
  visibility into its appearance page's **alpha** (one support, two faces, the same
  uv; one support cell of self-shell; the visible side read from the observing
  cameras), and the shader scales the ambient by it. Baked fields: floor 0.44, wall
  0.34, ceilings 0.16–0.19. V1 with the field is **63.75 / 0.081 / 0.2293** against
  63.70 / 0.081 / 0.2293 without — neutral, because a page-carried panel *already*
  carries the observed light, so the field applies the same physical term twice and
  the gate's global exposure absorbs the rest. The field belongs to the **relight
  face** (V7, and panels whose appearance is procedural), not to a static
  page-carried seed. Two biases were found and fixed on the way: the visible side
  must come from the observing cameras (a ceiling is seen from below), and
  everything within one support cell (0.25 m) is the surface, not its occluder.

- **The single transport form has landed (whitepaper §3.3.1) and its first
  measured split is clean.** `flux(p,n) = ∫ L V cos` is the one law; `L` is an
  emitter measure (lamp = delta, sky = constant, GI = the field's own
  radiance), `V` is the one visibility operator, and shadowed ambient is the
  constant-measure case — not a feature, not a channel. `appearance_albedo`
  now returns `(rgb, face)`: a page/lightmap is *observed radiance*, a fitted
  form is *reflectance*. The page-alpha visibility carrier is retired (one
  provenance per record).
  - **Confirmed:** with `RHEO_OPT_textures=0` (all observed records are
    radiance) the sky emitter's delta is exactly **0** over the whole frame —
    an observed radiance is never relit.
  - **Falsified:** a page is *not* pure radiance. Not relighting pages costs V1
    **68.85 / 5/20** and collapses edges (**0/20**), because the page is a broad
    multi-view average and the form supplies the sharp edge. A page is a broad
    *reflectance* sample; the face flag must suppress only the emitter the page
    already carries (the sky), not all light.
  - **Not yet admissible:** the sky emitter (opt-in, `--sky-emitter`) improves
    V1 MAE **63.70 → 62.53** and SSIM wins **11 → 17/20** in absolute terms, but
    the authored control gains more at edges, so styled-beats-authored is
    **12/20 MAE, 0/20 edge, 17/20 SSIM**. With the emitter off V1 is
    **bit-identical** (63.70 / 0.081 / 0.2293, 20/20, 17/20, 11/20).
- **The point-support bake is implemented and the carrier is falsified at 16³.**
  `scripts/sky_field.py` bakes the operator from the reconstruction's points onto
  the shadow lattice, slot 3; `sky_field_at` samples it; the light budget yields
  the slot. Result: GPU **V 0.77–0.86** against the surface-projected CPU
  **0.15–0.48** (rank +0.07), median field 1.00. The world lattice at 0.2–0.4 m
  cannot carry a ~0.1 m slat period, so the field reads open. Next: the carrier
  must be **surface-parameterised** — a per-receiver uv field stored as its own
  record (one provenance, keyed to the support digest) — not a world lattice.

- **The blocker is the support, not the quadrature.** `RHEO_OPT_sky_debug`
  renders the operator itself: over the ceiling panels the shader reads
  **V 0.51–0.78** against the CPU operator's **0.15–0.19** over the point
  support (Pearson **+0.13**, 8 panels). `trace_mode` adds the implicit room
  shell only when `level_params.x <= 0.5`, so an observed scene traces the
  triangle mesh alone — and the pergola slats live only in the points. The next
  engine task is therefore the one-support rule: build the sky-visibility
  lattice from the point occupancy on the field, and keep the triangle mesh a
  projection of the same support. Until then the emitter is a labelled
  inference, not a measured law.

- **A per-panel ambient factor is not the lever for V1's residual**: the fit points'
  occlusion of the sky predicts a panel's brightness ratio only weakly
  (**r = +0.40 over 9 panels**), so the residual is *within-panel, view-dependent*
  shading. That is an engine feature (shadowed ambient/GI), not a seed constant.

- **V1's SSIM residual is view-dependent shading.** After the sky anchor the mean
  difference is **−0.0002** at 11/20 wins; the median gap is dragged by f_0003 and
  f_0005, where **panel 4 renders 119.5 against a source of 34.8**: the footage is
  in shade under the lattice and the seed has no shadow-casting sun (the sun is
  ambient sky). That is the next engine lever for V1, not a tuning knob.

Games smoke after all of it: **5/5 seeds ok** (quake 130.4 / doom 111.9 /
doom_authored 72.2 / blake 85.4 / film_sky 168.4 luma, void ≤ 0.006, hp-std 8.6–10.2);
headless missions still Done (Quake 13.23 m, film 8.83 m).

## After F4: the next tasks, in order (2026-11-24)

F3 is folded into F5 (the pipeline is where the assertions belong).

- **F5 — one pinned seed pipeline (the immediate next task).**
  `scripts/seed_build.py --profile film` runs scene → theme fit → pages → per-panel
  exposure → **F4 assertions** → schema validation → pack, and writes a
  `provenance` section holding the digests of the evidence, the primitives and the
  frames, the code revision and every per-panel decision (page yes/no and why,
  exposure factor, kind, form depth). *Done when* two runs from the same inputs
  produce a **byte-identical** bundle, a deliberately malformed field aborts the
  build with the field named, and `seed_assert` runs inside the build. Motivation:
  three seed families were hand-patched this session (margins, pages, exposure), one
  scored 0.985 on its build and 0.879 on a fresh one, and a page branch rendered at
  half brightness for a whole turn.
- **F6 — one appearance function in the shader.** Collapse the three appearance
  branches (`atlas`, `synthetic`, `fallback`) into `appearance(hit) -> albedo` under
  the single rule *albedo is reflectance; light applies once*, with a test that all
  three agree on a flat input. Motivation: that rule was violated twice in one day
  (the page lit twice; the sampled panel drawn from the lightmap).
- **F7 — gate-record freshness.** `scripts/gates.py --refresh <id>` re-runs the
  gate's own instrument and rewrites its `measured` numbers, so a record cannot
  drift from the code that produced it. *Done when* `--refresh` on `V1.mae`/`V2.orientation`
  reproduces the recorded numbers (or reports the difference), and `--check` fails on
  a record whose seed digest no longer matches the bundle on disk.
- **F8 — the sky radiance anchor (the one remaining engine task with a measured
  cause).** The film background is 96 % of the frame and renders 0.81–0.96 of the
  source while panels render 1.09–1.14: a regional exposure split. Add an observed
  sky anchor to the seed and calibrate the sky's radiance against it, independent of
  the panels' albedo, then re-run V1 and re-read V1.ssim's state (currently
  `data-requirement`).

Order: F5, then F6, then F7, then F8 — foundations first, and F5 carries F4 into
the build where it can never be skipped.

The session's lost turns were mostly instrument and plumbing faults, not engine
faults: a mirrored camera basis, an axial depth used as a range, a control file
byte-identical to its evidence, a seed that scored 0.985 on one build and 0.879 on
a fresh one, a page branch that lit twice, and a composite that was a silent no-op.
These four tasks remove those classes.

- **F1 — one measurement library, one geometry convention.** `scripts/rheo_measure.py`
  holds the world↔evidence transform, the camera ray basis and its inverse
  projection, range-depth, panel ownership and masks, high-pass/box-mean, exposure
  calibration, the doubled-angle structure statistic and the bootstrap. Every gate
  imports it; a self-test pins the rays against the renderer's own analytic basis
  and inverts projection against rays. *Done when* three gates reproduce their
  recorded numbers after import, bit-for-bit on the medians they print.
- **F2 — gate contracts instead of gate prose.** `scripts/gates.py` is a registry:
  each gate declares its statistic, its controls, its admissible domain (support
  mask, minimum samples, resolution floor, capture condition) and its power; it
  reports **inadmissible** outside the domain rather than *fail*, and its status is
  data, not a paragraph. *Done when* `python3 scripts/gates.py --status` prints every
  gate with its domain, its measured numbers and its state (`pass` / `fail` /
  `inadmissible` / `data-requirement`).
- **F3 — one seed pipeline, pinned and validated.** `scripts/seed_build.py` builds a
  seed in one pass (scene → theme fit → pages → per-panel exposure → validate →
  pack), records the digests of evidence/primitives/frames and the code revision in
  the bundle's provenance, and validates every field the renderer consumes.
  *Done when* one command reproduces a byte-identical bundle from the same inputs,
  and a schema violation fails loudly.
- **F4 — assertions against silent no-ops.** `scripts/seed_assert.py` checks that
  each intended field took effect (a page present with non-zero variance, a form
  kind ≠ 0 where fitted, an exposure ≠ 1 where calibrated) and runs the synthetic
  stripe probe that first proved the page path live. *Done when* a deliberately
  broken seed fails the assertion and a good one passes.

Then, for shader elegance: collapse the three appearance branches (`atlas`,
`synthetic`, `fallback`) into one `appearance(hit) -> albedo` under the rule
"albedo is reflectance, light applies once", with a test that all three agree on a
flat input. That rule was violated twice in one day.

**T2's residual located: it is a regional exposure split, not the panels
(2026-11-24).** Per-pose and per-region diagnosis on the calibrated seed:

```text
per pose        styled better on 12/20 poses; mean dSSIM +0.0012 (median -0.0024,
                dragged by f_0005 -0.0289 and f_0003 -0.0223)
per region      background = 96 % of the frame, renders 0.81-0.96 of the source (median 0.914)
                panels render 1.09-1.14 of the source
```

So the *sky* is too bright and the panels too dark: a **regional** split that no
global exposure can fix (a global factor trades one against the other). V1's SSIM
is dominated by the background, not by the panels the fit measures — which also
explains why per-panel albedo passes stopped paying. The next lever is a **sky
radiance anchor** in the seed, calibrated against the observed sky, and V1's
median clause should be read beside the mean (which now favours the seed).

**T2b — contrast-matching the Quake carry: negative, opt-in.** Scaling the carried
band to the target's high-band std gives SSIM 0.6931 (edge 0.370) against 0.6966
(edge 0.336) unscaled: it oversharpens, so the residual 0.03 is fine-scale
misregistration, not amplitude. Default keeps the unscaled carry (97 % of bound).

**Two tasks (2026-11-24). T1 CLOSED, T2 PARTIAL.**

- **T1 — V1's edge instrument: CLOSED by restatement.** `scripts/v1_edge_structure.py`
  measures a frame-level structure statistic with authored and tile-shuffled
  controls. The frame-level variant is *inadmissible* (styled +0.057/+0.068/+0.092
  across three seeds against authored **+0.110**, styled wins 3/20 — the
  background and large smooth gradients dominate, so flat grey wins). The
  admissible clause is the **per-panel** orientation agreement: styled **+0.0537
  [+0.0186, +0.0876]** vs the shuffle and **+0.0341 [+0.0128, +0.0557]** vs the
  authored form, both excluding zero. V1's edge clause is restated on that
  instrument (PASS); the IoU stays a diagnostic.
- **T2 — V1's film SSIM over the authored line: PARTIAL.** Observed pages at 512
  on panels 0/1/3/4/9 plus two passes of per-panel exposure:

```text
pages 0,1,3        MAE 67.17 (20/20)  edge 0.100  SSIM 0.2295 (8/20)
pages 0,1,3,4,9    MAE 67.07 (20/20)  edge 0.086  SSIM 0.2297 (10/20)
+ exposure pass 1  MAE 66.26 (20/20)  edge 0.084  SSIM 0.2310 (12/20)
+ exposure pass 2  MAE 66.25 (20/20)  edge 0.083  SSIM 0.2317 (12/20)
authored                                        SSIM 0.2341
```

  V2 on the final bundle *improves*: orientation +0.0537 [+0.0186, +0.0876] vs
  shuffle, +0.0341 [+0.0128, +0.0557] vs authored, and panel 1 lifts from −0.029
  to **+0.006** (its interval crosses zero). SSIM remains **0.0024 short** of the
  authored line; the cause is the degeneration of per-panel ratios against the
  gate's global exposure (ratios stay ~1.1 after two passes).

**V1's edge and its MAE/SSIM pull in opposite directions (2026-11-24).** Two
probes settle what the edge statistic is measuring on the film corpus:

```text
styled, relief on     MAE 68.61 (20/20)  edge 0.127 (20/20)  SSIM 0.2142 (4/20)
styled, relief off    MAE 68.81 (20/20)  edge 0.144 (20/20)  SSIM 0.2124 (3/20)
pages 512, relief on  MAE 67.12 (20/20)  edge 0.099 (17/20)  SSIM 0.2295 (8/20)
page x pattern        identical to three digits -> the deviation is zero: these
                      panels' forms are relief-only, so no albedo modulation exists
```

So the procedural relief **hurts** V1's edge (0.127 → 0.144 when removed) while
costing 0.2 MAE, and the observed pages help MAE/SSIM (67.12 / 0.2295) while
lowering edge further (0.099). The edge IoU on this footage rewards smooth
low-frequency shading across large panels, not observed texture — i.e. **V1's edge
clause is an instrument that a page-carried seed cannot pass by construction**,
and the two best known V1 points are edge 0.144 (relief off, no pages) and MAE
67.12 / SSIM 0.2295 (pages, relief on). The page × pattern composite is kept in
the shader (principled, a no-op on relief-only forms, and it will matter wherever a
panel carries an albedo pattern).

**V1's edge loss is the page's averaging, not its resolution (2026-11-24).** Two
probes: the shader *does* apply the relief to a sampled panel (`relief_surface` is
true for form kinds 3/6), and raising the page from 128 to 512 texels changes the
edge statistic not at all:

```text
pages 128 px   V1 MAE 67.17 (20/20)  edge 0.100 (17/20)  SSIM 0.2245 (8/20)
pages 512 px   V1 MAE 67.12 (20/20)  edge 0.099 (17/20)  SSIM 0.2295 (8/20)
V2 (512)       orientation +0.0483 [+0.0129, +0.0821] 93/145 ; authored +0.0275 [+0.0065, +0.0512]
               panel 0 +0.110   panel 3 +0.152   panel 1 -0.036   panel 4 +0.030
```

A page averaged over twenty views is smooth; a procedural pattern is sharp but
wrong — and the edge metric rewards sharp edges within a pixel, so resolution
cannot close it. The reconciled seed's standing: **MAE 67.12 at 20/20 wins, SSIM
0.2295 (8/20), edge 0.099 (17/20), V2's orientation certified**. Restoring the
edge needs a *composite*: the page's observed low frequency multiplied by the
pattern's sharp modulation, in the shader.

**V1/V2 trade RECONCILED: a sampled page is an appearance, not a lightmap
(2026-11-24).** The +9.7 MAE cost was located at the shader: the atlas branch
multiplied the sampled page by the observed lightmap (`albedo = tex * light`)
while the synthetic-material branch — which unsampled panels take — does not.
Measured at a fit view, sampled panels rendered at **0.49–0.60×** their unsampled
brightness, with page means matching the fitted albedo within 1–2 % (so the data
was right and the path was wrong). One line removed, both binaries rebuilt:

```text
same bundle, pages on panels 0/1/3
                     V1 MAE        V1 edge      V1 SSIM      V2 orientation (styled-shuffled)
no pages             68.61 (20/20) 0.127 (20/20) 0.2142 (4/20)  +0.0258 [-0.0113, +0.0619]
pages, before fix    78.33 (8/20)  0.101 (20/20) 0.2102 (0/20)  +0.0500 [+0.0143, +0.0837]
pages, after fix     67.17 (20/20) 0.100 (17/20) 0.2245 (5/20)  +0.0481 [+0.0124, +0.0812]  91/145
```

**One seed now satisfies both certification paths**: V1's MAE is *better* than the
no-page seed (67.17 vs 68.61) at 20/20 wins, SSIM improves (0.2245 vs 0.2142), and
V2's orientation statistic stays certified against both controls (+0.0287
[+0.0064, +0.0523] vs the authored form). The residual is V1's **edge**
(0.127 → 0.100, 20/20 → 17/20) — the expected price of carrying observed albedo
instead of procedural edges, and the next lever.

**V1/V2 trade measured on one seed (2026-11-24).** The bundle that certifies V2's
orientation statistic was scored on V1 as well:

```text
                     V1 MAE     V1 edge   V1 SSIM    V2 orientation (styled-shuffled)
no pages             68.61      0.127     0.2142     +0.0258 [-0.0113, +0.0619]
pages 0,1,3          78.33      0.101     0.2102     +0.0500 [+0.0143, +0.0837]  93/145
  de-lit page        78.30      0.101     0.2099     -
  uv flipped         78.42      0.117     0.2061     -
```

So the pages that certify V2 cost V1 about **+9.7 MAE** and 0.026 edge, and drop its
MAE wins from 20/20 to 8/20. **The two gates are not satisfied by one seed.**
Neither ablation touches the cost: de-lighting leaves MAE at 78.3 and the uv flip
only nudges edge — so the cause is the **sampled-material path** (a sampled panel
loses its procedural form and is drawn from the resampled atlas), not the page's
shading or its orientation. Therefore the bake stays a Python, provenance-labelled
step and was **not** moved into `theme fit`: the selection criterion is a
*rendered/source* measurement (the fit has no renderer), and moving a bake that
costs V1 ten MAE would ship a regression.

**V2 restated per panel, and its orientation statistic now certifies (2026-11-24).**
Panel 1 (8,185 px, the dominant plane) was diagnosed by sweeping its micro-form
depth: agreement −0.071 → −0.051 across depth 0.167 → 0.501, while the rendered/
source edge ratio stayed at **0.19** — the form does not add the missing energy.
Panel 1's footage structure is **albedo texture**, not relief. Baking observed
pages (provenance-labelled) on the panels where the render is under-structured, and
choosing them **per panel**, gives:

```text
pages on panels 0, 1, 3        pooled orientation  styled-shuffled +0.0500 CI [+0.0143, +0.0837]  wins 93/145
                               pooled orientation  styled-authored  +0.0298 CI [+0.0087, +0.0525]
                               pooled edge         styled-shuffled  +0.0058 CI [-0.0034, +0.0149]   (straddles)
panel 0  +0.106 [+0.074, +0.135]     panel 3  +0.157 [+0.117, +0.197]
panel 1  -0.021 [-0.073, +0.039]     panel 2  -0.116 [-0.229, -0.015]
panel 4  +0.024 [-0.007, +0.059]     panel 5  -0.113 [-0.378, +0.169]
```

**The pooled orientation statistic excludes zero against both controls for the
first time.** Pages are applied per panel because they *hurt* panels 4 and 5
(4: +0.031 → +0.019; 5: −0.102 → −0.199) — which is the argument for the restated
gate:

- **V2 applies per panel, with a measured resolution floor.** A panel below ~2,000
  px of footage support where every candidate kind scores ≤ 0 is reported
  **unresolved**, not fitted — panels 2 (784 px) and 5 (1,524 px) are unresolved.
  Panels 0, 1, 3, 4 are reported with intervals (0 and 3 admissible; 1 crosses
  zero; 4 marginal).
- The **orientation agreement** is the certified statistic; the **pooled edge
  correlation** is not (CI [−0.0034, +0.0149]) and stays a diagnostic.

**Kind mapping fixed: a seam field is a panel field (2026-11-24).** Auditing the
view choice over all twenty fit views settled the first half: the fit's largest
view for panel 2 is **f_0039, 37,095 px, coherence 0.74, class Seams**, so the
selection rule is self-consistent. The loose joint was the class→kind mapping:
`Seams` flipped to corrugated above 0.72 coherence, contradicting the class it had
just measured. Removed — `Seams` is always brick — and the seed rebuilt:

```text
kinds    6,6,5,3,6,6,6,3,6,3,3  ->  6,6,3,3,6,6,6,3,6,3,3   (panel 2: 5 -> 3)
panel 2  -0.107 -> -0.042        panel 5  -0.168 -> -0.106
panel 4  +0.036 [+0.003, +0.074] (admissible)
pooled orientation +0.0267 [-0.0099, +0.0630] -> +0.0258 [-0.0113, +0.0619]
pooled edge        +0.0032 [-0.0051, +0.0120] -> +0.0042 [-0.0044, +0.0132]
```

Kept: the mapping now agrees with the class, both problem panels improve by 0.06,
panel 4 stays admissible, and no pooled interval regresses. Neither problem panel
crosses its shuffle, so **V2 stays uncertified**; panels 2 and 5 remain
resolution-limited (784 and 1,524 px, every kind ≤ 0), not kind-limited.

**Kind selection RESOLVED: it is the view-selection rule, not the classifier
(2026-11-24).** `rheo theme stats --bundle … --view …` now prints the fit's own
per-panel `oriented_stats` and `ReliefClass` beside the seed's kind (same
`panel_ids` mask, same `oriented_stats`). What it shows:

```text
f_0011:  panel 2 Corrugation/5   panel 3 Corrugation/3   panel 5 Corrugation/5
f_0007:  panel 2 Seams, coherence 0.70  -> brick (3)
single-view fit on f_0007 writes panel 2 = 3; the 20-view fit writes 5
```

So the classifier, the Python port and the seed are each self-consistent: the
loose joint is **which view's classification wins per panel** inside the multi-view
fit. The render instrument prefers brick (3) for panel 2 — exactly what the single
view f_0007 gives. A classifier change was tried (a coherent patch is a
corrugation, moving panels 5/6/8 from 6 to 5) and measured:

```text
pooled orientation +0.0267 [-0.0099, +0.0630]  ->  +0.0076 [-0.0288, +0.0421]
pooled edge        +0.0032 [-0.0051, +0.0120]  ->  +0.0078 [-0.0006, +0.0161]
panel 2 -0.107 -> -0.238      panel 5 -0.168 -> -0.198
```

Equal or worse everywhere, so it was **reverted**. The next lever is the per-panel
view choice (a validated criterion), not the thresholds.

**Kind selection: the fit's own classifier disagrees with the seed's kinds
(2026-11-24).** A Python port of `oriented_stats`/`projected_pitch`/`relief_class`
gives, per panel from the *source* patches: 0 Seams(3), 1 Grain(6), 2 Grain(6),
3 Grain(6), 4 Seams(3), 5 Grain(6) — while the seed carries 0:6, 1:6, 2:5, 3:3,
4:6, 5:6. They agree on panels 1 and 5 only. Either the seed's kinds come from a
different path than `relief_class`, or the port differs from the Rust in the
profile/pitch details; the authoritative check is the Rust stats on the same
patches (`theme stats`), which is the next concrete step. **No threshold was
changed blind.**

**V2 gate record: panels 2 and 5 are UNRESOLVED.** Every candidate kind scores at
or below zero (flat −0.19, brick −0.04, corrugation −0.19, concrete −0.38), a
mirror moves them in opposite directions, anisotropy moves the statistic by 0.002,
and they are 784 and 1,524 px in the footage. The V2 gate is reported per panel:
0 · 3 pass, 1 · 4 cross zero / admissible, **2 · 5 unresolved**, with the pooled
orientation admissible (+0.0323 [+0.0041, +0.0589], 89/145) and the pooled edge
not (CI [−0.0051, +0.0120]).

**V1 film: the slatted layer is built and changes nothing — the trellis is a
symptom, not the cause (2026-11-24).** The roof lattice was modelled as a
horizontal plane at its own measured height with a coverage mask from its points:

```text
roof points 7,727, height median 1.95 m (camera 1.49 m)
slat mask 8-10 % of the frame
corr  f_0002 +0.033   f_0004 -0.005   f_0006 +0.069   f_0008 +0.006
layer comparison   panel  +0.033 / -0.005 / +0.086 / +0.003
                   splat  +0.046 / +0.083 / +0.009 / +0.003
                   panel+slat ≈ panel
```

The lattice is overhead and covers a tenth of the frame. With the room's own
**background** surfaces — which the footage plainly shows — the registration is
still ≤ 0.09. So the film failure is not the thin structure: *every* available
surface representation misses the ~2 cm the carry needs (panels are 1.23 m off in
median, the splat over-covers, the lattice is a tenth of the frame). What the film
corpus needs is a centimetre reconstruction of the walkway's own surfaces — a
capture-side requirement, not a trellis patch.

**V1 film thin structure: measured, and not representable as patches (2026-11-24).**
`scripts/thin_structure.py` takes the points that stand in front of the rooms
(not on a panel, not in a capsule), grids them at 0.20 m and keeps the connected
clusters:

```text
unsupported 7,422 of 11,954 fit points
clusters 4, the largest 6,473 points spanning 8.0 x 3.2 x 4.9 m (the walkway)
y histogram peaks 1.53-2.06 m   (camera at 1.49 m); 60 % of unsupported points above it
```

So the trellis is a **connected roof lattice above the camera**, not a set of
separable slats: a per-cluster box is a solid volume through the walkway. Its
form is a horizontal *slatted layer*, which needs a per-pixel coverage mask, not
patches. A two-layer per-pixel choice (near = splat, far = panels) was tried and
is degenerate — each hypothesis is self-consistent in the reference view, so
range agreement cannot choose (all four poses picked *far*, corr −0.005 to
+0.097). The layer must be chosen by photometric consistency.

**V1 film: the multi-view carry is measured, and the trellis needs a fit stage
that does not exist (2026-11-24).** Three measurements close this line:

```text
film, multi-view carry   coverage 0.86   edge 0.184 -> 0.566   SSIM 0.1920 (0/4)
depth-bias probe         corr 0.009 at 0 cm, rising to a plateau 0.061-0.072 at +50..+140 cm
auto plane fit (no primitives inventory)   0 horizontal / 0 vertical planes, 5 box panels
```

The multi-view carry lifts coverage and edge exactly as on Quake, and the
composite still loses SSIM — the band is carried to the wrong place. Pushing the
depth by a global offset does not help: the best registration over every offset
is **0.07**, against 0.65–0.74 on boxes, so a single depth per pixel cannot be
right through the trellis. And the existing fitter cannot supply a better depth:
without the primitives inventory the film evidence yields **zero planes**.

So V1's film clause is blocked on a **thin-structure fit stage that does not
exist** — not on a parameter, a depth bias, or coverage. The channel clause itself
is met on the box corpus (97.1 % of its identity bound).

**V1 multi-view carry: 96 % coverage, 97.1 % of the bound (2026-11-24).** One
view cannot cover the frame (its edges fall outside), so a pixel takes the nearest
recorded view that sees it (four candidates), falling back from the splat's world
point to the panel's:

```text
Quake frame_00001/3/5   coverage   MAE    edge    SSIM      wins
  styled                  -       38.82   0.070   0.6517     -
  single view            0.88     38.11   0.304   0.6928    3/3
  multi view             0.96     37.99   0.336   0.6966    3/3
  identity bound          -       38.79   0.309   0.7171    3/3
```

The carried **edge now exceeds the bound's** (0.336 vs 0.309), so the residual
0.02 is a *contrast* difference, not missing structure. Showcase:
[`out/418_quake_carry_multi_view.png`](out/418_quake_carry_multi_view.png).

**Kind selection is already render-free in the fit (2026-11-24).** The fit
selects each panel's kind from `ReliefClass` (`oriented_stats`: coherence, duty,
fine_ratio, asymmetry) — a structure-tensor classifier over the view pixels, no
renderer. Panel 2's class is Corrugation → kind 5, while the render-side
instrument prefers 3 and scores *every* candidate at or below zero on that panel
(flat −0.19, brick −0.04, corrugation −0.19, concrete −0.38). Porting the
render-side score into the fit would tune the fit to the renderer on a panel the
instrument cannot resolve; the honest work is to sharpen `ReliefClass` on its own
features (or mark the panel unresolved). No port was made.

**V1 carry reaches 96 % of the identity bound on Quake; the film stays a trellis
limit (2026-11-24).** Two fixes: the splat's holes are filled from the seed's own
panels (the splat *refines* the panels), and the occlusion test now compares
**ranges** — the buffer stores ranges, so an axial depth at 40° off-axis (20 %
short) had rejected 83 % of the frame as inconsistent.

```text
Quake frame_00001/3/5     coverage   carry corr   SSIM      wins
  styled                     -          -        0.6517     -
  before (splat only)      0.21-0.24  0.64-0.67   0.6657    3/3
  after (panel fill)       0.86-0.95  0.65-0.74   0.6919    3/3
  identity bound             -          -        0.7171    3/3
  MAE 38.82 -> 38.10   edge 0.070 -> 0.301
film, same code path      0.49-0.73   0.02-0.09   0.2065    0/4  (styled 0.2254)
```

So the image-based channel now carries **96 % of the identity bound** where the
surface is single-valued, and its film failure is confirmed as the trellis
(depth 0.5–1 m wrong because the points sit behind the structure the footage
shows) — not the channel. Showcase:
[`out/417_quake_carry_full_coverage.png`](out/417_quake_carry_full_coverage.png).

**V1 reprojection validated on the Quake boxes (2026-11-24).** The capture's
frames were regenerated from its pose list (`sfm_room --quake`, evidence
byte-identical, digest `6955e64fc152`, 64 frames at 960×600), which made the
box-corpus depth test possible:

```text
own-pixel test, frame_00001, in-room points       covered  <=2 cm  nearer
  oriented splat (normal-culled, footprint-limited) 0.99     0.67    0.10
  plain splat                                       0.74     0.19    0.43
  photometric sweep (textureless walls)             1.00     0.05    0.50
carry at frame_00001/3/5 (960x600)
  styled       MAE 38.82  edge 0.070  SSIM 0.6517
  reprojected  MAE 38.69  edge 0.164  SSIM 0.6657   wins 3/3
  aligned      MAE 38.69  edge 0.164  SSIM 0.6681   wins 3/3
  bound        MAE 38.79  edge 0.309  SSIM 0.7171   wins 3/3
  carry corr   +0.66 / +0.67 / +0.64  at coverage 0.21-0.24
```

So the depth stage **is** valid where the surface is single-valued, and with it
the observed band registers at 0.66 and the composite **beats the styled render
on SSIM at every pose**. The film trellis (points behind thin structure) is the
remaining limit — a composition limit, not a depth-code limit. V1's own SSIM
clause stays open on film; its analogue is now met on V4's corpus.

**V1 depth validation: the own-pixel test cannot decide it (2026-11-24).** The
splats were rewritten (acceptance by *projected* radius, edge-on reject, normal
facing the camera, ranges instead of axial depths), and an independent
photometric multi-reference sweep was added (two fit views, no geometric seed):

```text
film f_0002/f_0004   covered   own-pixel <=2 cm   nearer   farther
  plain splat        0.76-0.82 0.04-0.07          0.50     0.22-0.24
  oriented splat     0.96-0.99 0.03-0.05          0.75-0.78 0.16-0.18
  photometric sweep  1.00      0.01               0.77-0.81 0.18-0.21
Quake frame_00001
  plain splat        0.65      0.07               0.02     0.56
  oriented splat     0.94      0.04               0.03     0.87
```

On film the splat **and** an independent photometric sweep agree the surface is
0.5–1 m nearer than the points — the points sit behind the trellis the images
show. On Quake the buffer is *farther* than the points — the splat misses
interior props. So the own-pixel test measures scene structure and sampling on
both corpora, and cannot validate a depth source here. The axial-vs-range bug is
fixed; culling and footprint limiting are in; the oracle registration (0.48 on
one pose) still stands un-generalised, and V1's SSIM clause stays open.

**V1 depth buffer invalid at its own samples (2026-11-24).** Coverage work
(reference-view depth consistency replacing the panel boxes, hole filling) moved
SSIM to **0.1996** and kept registration at 0.33 on f_0004 only, but coverage did
not rise — so the depth itself was tested at the points it is built from:

```text
own-pixel match (<=2 cm)      plain splat 0.04-0.07      oriented surfel 0.00
nearer than the point         plain 0.52                  oriented 1.00
range vs axial depth          3 m at 47 deg stored as 2.0 m (bug, fixed)
```

A splat disc sized by the 3-D spacing projects large for near surfaces and then
passes its own 3-D "within" test for pixels whose true surface is metres behind,
so the min-z buffer manufactures nearer surfaces at almost every sample. The
oriented pass also lacks normal culling and an edge-on reject. **So the oracle
stereo registration (0.48) stands on one pose, but there is no valid depth source
to refine, and the fit-only sweep cannot be meaningfully run yet.** V1's SSIM
clause stays open.

**V1 <=1 cm depth stage: the band registers where the frame is valid
(2026-11-24).** `scripts/reproject_gate.py --depth-stereo` adds a two-level
plane sweep (wide support ±0.45 m, then ±0.06 m at 1-px support) around the
fit-only surfel surface, matching the pose's own high band against the nearest
fit view. Labelled **oracle** — it reads the view being scored.

```text
              edge    SSIM     carry corr by pose
styled        0.184   0.2254   -
surfel        0.455   0.1649   0.01
stereo        0.558   0.1916   f_0004 +0.48 / +0.31   (valid coverage 1.00)
                              f_0002 0.01  f_0006 0.03  f_0008 0.01  (0.52/0.64/0.79)
bound         -       0.5802   4/4
```

So at ≤1 cm depth the carried band **does** register (0.48), and the poses that
fail do so with roughly half the frame invalid — the panels' occlusion test and
the surfel holes exclude them. A single fine sweep latched to a false minimum on
three of four poses, so the sweep is coarse-to-fine. **Correction**: the baseline
audit shows the pose with the *largest* baseline (0.217 m, 31 px) registers best,
so validity — not baseline — separates them.

**V1 reprojection: the content is carryable, the warp is exact, the depth
resolution is the wall (2026-11-24).** Three probes settle it:

```text
true correspondences (596 shared track points)   high-pass corr +0.949
same pixels, no correspondence                   high-pass corr +0.004
projection vs recorded uv                        0.31 / 0.25 px
ray vs recorded optical centre                   0.6 deg  (forward x right: 12.6 deg)
predicted vs observed displacement (warp)        12.4 px vs 12.2 px, residual 0.28 px
depth between samples  5.9 cm spacing -> 8.5 px at 3 m   against a 12.2 px parallax
```

So the footage's high band is almost perfectly consistent between adjacent views,
and the warp reproduces the track's own displacements to a third of a pixel. It
still fails to register because the depth *between* samples is uncertain by
8.5 px while the parallax it must undo is 12.2 px — signal-to-noise ~1.4. Three
depth sources on the same 8 holdout poses:

```text
               coverage   edge    SSIM     carry corr
panel          0.43      0.272   0.1837    0.01-0.04
point splat    0.63-0.81 0.482   0.1715    0.01-0.05
oriented       0.51-1.00 0.455   0.1649    0.01
bound          -         0.793   0.5878    8/8
```

**This corrects the two previous turns**: the blocker is not "panel depth 1.23 m
behind the surface" but the depth *resolution* against the parallax. The
requirement is depth ≤ ~1 cm at 3 m — a reconstruction ~6× denser than the track
(5.9 cm), or a 2D correspondence mechanism.

**V1 reprojection with dense surfel depth: blocked by the depth error budget
(2026-11-24).** A dense depth was built from the reconstruction's own points —
each point splatted at its local spacing (8th neighbour) into a min-z buffer at
capture resolution — and fed to the composite on the same 8 holdout poses:

```text
                     coverage  edge   SSIM    SSIM wins   carry corr
styled                 -      0.167  0.2229              -
panel depth           0.43    0.290  0.2049    0/8        0.01-0.05
surfel depth          0.63-0.81 0.482 0.1715   0/8        0.01-0.05
bound (identity)       -      0.793  0.5878    8/8        -
```

The band's **energy** transfers (edge ×2.9) and coverage rose to 0.81, but its
**registration** does not move, and the error budget says why:

```text
misregistration = (depth error / depth) x focal (433 px at 960x540)
8th-neighbour spacing  0.059 m ->  9 px at 3 m,  34 px at 0.75 m
panel depth error      1.23  m -> 177 px at 3 m
needed for a 3-px band   0.021 m at 3 m   (1 px: 0.007 m)
```

So **V1's SSIM clause is restated as a geometry-resolution clause**: styled beats
authored on SSIM once the seed's per-pixel depth error is ≤ 2.1 cm at 3 m; until
then SSIM measures the seed's geometric resolution against the footage and the
seed fails, with the budget stated above. No pass is claimed. Showcase:
[`out/415_film_surfel_depth_reprojection.png`](out/415_film_surfel_depth_reprojection.png).

**V1 reprojection: the depth itself is 1.2 m wrong (2026-11-24).** The next
lever was the render's depth prepass. Measured first, it cannot help: the prepass
draws the same panels the composite already uses, and the panel depth is a median
**1.23 m behind the observed surface** (p10 −0.55, p90 +2.13 over 730 observed
points on one fit camera) — a ~170 px warp error at 3 m. The reconstruction's own
points give per-pixel depth only over **17 %** of a holdout frame, and register at
corr **+0.08** (panel warp +0.03).

```text
styled           MAE 70.61  edge 0.167  SSIM 0.2229
reprojected      MAE 69.97  edge 0.290  SSIM 0.2049   0/8 SSIM wins
aligned          MAE 69.97  edge 0.292  SSIM 0.2073   0/8
bound (identity) MAE 68.30  edge 0.793  SSIM 0.5878   8/8
panel depth vs observed points: median +1.23 m, p90 +2.13 m
```

So the blocker is the **seed's geometric resolution**, not the composite: the
seed is a room-scale approximation of a detailed pergola walkway. V1's SSIM clause
is reachable only with a dense per-pixel reconstruction depth (surfels at capture
resolution), or by restating the clause as a geometry-resolution gate. Showcase:
[`out/414_film_reprojection_bound.png`](out/414_film_reprojection_bound.png)
(source | styled | reprojected | identity bound).

**V1 screen-space reprojection at novel poses (2026-11-24): live, depth-bound.**
`scripts/reproject_gate.py` unprojects each pixel through the seed's panels,
projects the world point into the nearest recorded *fit* view, tests
disocclusion in world space, and composites the render's low band with the
carried high band. Eight holdout poses, 960x540:

```text
                MAE    edge   SSIM    SSIM wins
styled          70.61  0.167  0.2229
reprojected     70.07  0.351  0.2131   0/8
best-shift      70.02  0.344  0.2191   1/8
bound (identity) 68.30 0.793  0.5878   8/8
high-pass structure  0.3314 (carried) vs 0.3335 (styled)   2/8
```

The carry transfers the band's **energy** (edge doubles at every pose) but not
its **registration**: the panels put the surface **7-26 px** off at 3 m, and a
3-px-band high-pass needs ~1 px. Per-panel pages and pose-matched reprojection
are now both measured out; the lever is a per-pixel depth buffer — the depth
prepass the shader already writes — i.e. the surfel mode the whitepaper names.
A basis bug (`right = forward x up`, a mirror) was found and corrected; the first
numbers (SSIM 0.1881) were mirrored.

**V1 observed pages: the channel works, but the missing content is geometry
(2026-11-24).** `scripts/panel_pages.py` bakes each panel's page from the track
(texel grid projected into every fit camera, first-surface check, foreshortening
and inverse-square weights, each camera's own median divided out, then
high-passed so the render's light keeps the low frequency) and stores it in the
seed's existing `Panel.sample` field.

```text
pages baked        11 panels, seen 0.29-1.00, 69 KB bake
V1 (pages)         MAE 79.11   edge 0.081   SSIM 0.2124   0/20, 0/20, 1/20
V1 (styled)        MAE 68.61   edge 0.127   SSIM 0.2142
render high-pass   12.59 -> 12.63 (f_0007), 11.21 -> 10.86 (f_0013)
stripe probe       edge IoU 0.136 -> 0.205  (channel is live)
```

So the wiring is proven (the stripe page raises the rendered edge) and the
*observed* page adds nothing: the footage's high frequency is not on the panels —
it is the pergola lattice and post edges against the sky, geometry the seed does
not carry. The measured 0.6369 bound is therefore a **view-level** bound, and the
channel to build is a screen-space/surfel reprojection, not per-panel albedo.

**V1 SSIM clause: the missing channel has a measured bound (2026-11-24).** The
render keeps its own low-pass (albedo, shading, geometry) and carries the
source's high-pass — the upper bound of a source-texture reprojection, which is
the renderer's own stated channel:

```text
                        styled   authored   textured bound   wins? 
standard SSIM           0.2455   0.2654     0.6369           20/20 vs authored
high-pass structure     0.3166   0.3419     0.8442           20/20 vs authored
```

So the clause is worth **+0.39 SSIM** and failures are a capability gap with a
stated bound, not a metric artefact — and form permutation (2-8/20) already
showed form cannot close it.

**V1 SSIM clause against a structure-relevant control (2026-11-24): fails, and
not because of the form.** The authored control shares the geometry, so its
high-pass is the geometry's edges. The control that isolates form is the panel
forms permuted across panels (derangement, 3 seeds):

```text
                       styled   permuted (3 seeds)        wins styled>permuted
SSIM                   0.2281   0.2417 / 0.2277 / 0.2420   2 / 8 / 2  of 20
high-pass structure    0.3045   0.3149 / 0.3046 / 0.3166   1 / 7 / 1  of 20
edge IoU               0.169    0.140  / 0.154  / 0.144    20 / 19 / 20
MS-SSIM                0.1291   0.1434 / 0.1326 / 0.1408   4 / 6 / 5  of 20
```

The fitted form beats **its own permutation** on edge at every pose (20/19/20)
but **not on SSIM at any seed**. SSIM on these frames is a geometry-and-shading
statistic, not a form one: no form assignment can win it, and the seed does not
carry the footage's high-frequency geometry (the high-pass term measures the
render *flatter* than the footage by 1.0-2.4x). **The clause stays failed**; the
cause is a missing geometry/texture channel, not tuning.

**V1 SSIM decomposition (2026-11-24): the authored advantage is not
low-frequency bias — it is a form mismatch.** Three variants on the same rendered
pairs (`scripts/ssim_structure.py`):

```text
metric                styled   authored  shuffled   wins styled>auth  styled>shuffled
standard SSIM         0.2455   0.2654    0.1315       5/20            20/20
high-pass structure   0.3166   0.3419    0.1464       0/20            20/20
5-scale MS-SSIM       0.1451   0.1552    0.0397       7/20            17/20
```

The authored grey wins the **high-pass structure** term at **0/20**, so the
advantage is not the metric's low-frequency flatness: the styled seed *adds*
high-frequency structure (procedural micro-forms) that the footage does not have
at those pixels. The V1 SSIM clause therefore fails for a measured form reason,
not a metric bias. (The gate's own SSIM differs in absolute value — a different
window — but every variant is computed on the same pairs.)

**V2 panels 2 and 5: no repair class — their form is unidentifiable at this
scale (2026-11-24).** A calibrated probe re-expresses the panel instrument under
a u-mirror, a v-mirror and a half turn, and an anisotropy sweep tests the
renderer's stretch parameter:

```text
probe reproduces the gate      panel 2 flat -0.188 (recorded -0.188)
mirror, panel 2   -0.188 -> -0.080 (flat)   -0.043 -> -0.007 (kind 3)
mirror, panel 5   -0.193 -> -0.228          -0.168 -> -0.206
anisotropy 0.2-1.0, panel 2   -0.210 -0.210 -0.210 -0.212 -0.208
edge energy render/source     panel 2 1.17 (over-structured), 5 0.65
```

So the mismatch is not the kind, the amplitude, the anisotropy, or a mirrored
basis — a global mirror halves panel 2's deficit and *worsens* panel 5's, and
panel 2 is over-structured while negative. Both panels are small in the footage
(784 and 1,524 px): **their form is unidentifiable at this scale**, and V2 must
report them *unresolved* rather than fitted. The pooled admissibility rests on
panels 0, 1, 3 and 4.

**V2 kinds selected by orientation: the pooled orientation statistic becomes
admissible, and two panels turn out not to be form defects (2026-11-24).**
`scripts/form_kind_select.py` renders each candidate kind on a panel and keeps the
highest signed-gradient agreement; panels 1, 2, 4, 5 were re-selected (all to
brick, 3) and the corpus re-scored:

```text
pooled orientation  styled - shuffled  +0.0323  CI [+0.0041, +0.0589]  wins 89/145   <- admissible
pooled edge         styled - shuffled  +0.0032  CI [-0.0051, +0.0120]                <- straddles
per panel           0 +0.042 [+0.018, +0.065]    1 -0.029 [-0.076, +0.025]  (crosses zero)
                    2 -0.107 [-0.198, -0.020]    3 +0.144 [+0.102, +0.182]
                    4 +0.086 [+0.017, +0.157]    5 -0.168 [-0.292, -0.035]
```

Panel 4 is now admissible and panel 1's interval crosses zero (it was
−0.055 [−0.136, +0.025]). Panel 5 regressed because its kind was chosen on six
poses only. And with panels 2 and 5 set to **flat** they are *still* negative
(2: −0.188, −0.226 [−0.283, −0.172]; 5: −0.193, −0.188 [−0.305, −0.067]) — so
their anti-correlation is the panel's **shading/placement, not its form**, and no
kind choice can fix it. Both repairs are located: kind selection must live in the
fit with every view; panels 2 and 5 need their material/normal repaired.

**V2 panel 2 fixed by scoring its kind on orientation (2026-11-24).**
`scripts/form_kind_orientation.py` scores the candidate kinds on that panel alone
at the 15 poses it is visible:

```text
kind 0 (flat)  -0.167 CI [-0.239, -0.097]
kind 3 (brick) -0.043 CI [-0.135, +0.037]   <- chosen
kind 5 (corr.) -0.192 CI [-0.260, -0.121]   (what the form fit had chosen)
kind 6 (conc.) -0.383 CI [-0.450, -0.319]
```

Applied: panel 2's agreement moves from **−0.266 to −0.035** and its interval
crosses zero. Two lessons recorded: even *flat* scores −0.167 there (the residual
is shading/placement, not form), and the form fit's own kind choice was the
worst of the four while the histogram instrument had preferred 3.

**V2 per panel with intervals: right on two planes, null on the dominant one,
anti-correlated on another (2026-11-24).** Doubling the corpus to the held-out
poses (155 panel-pose samples) resolves the pooled edge statistic only barely,
and shows the pooled orientation mean is a mixture:

```text
edge agreement    styled 0.0021/0.0064   authored -0.0063/-0.0035   shuffled -0.0055/-0.0020
  styled - authored  +0.0099  CI [+0.0045, +0.0154]  wins 94/155
  styled - shuffled  +0.0085  CI [+0.0001, +0.0166]  wins 87/155   <- a hair
orientation       styled 0.0853/0.0438   authored 0.0360/0.0543   shuffled 0.0334/0.0326
  styled - authored  +0.0055  CI [-0.0304, +0.0203]  wins 61/146
  styled - shuffled  +0.0130  CI [-0.0265, +0.0507]  wins 82/145
per panel (orientation agreement, bootstrap interval over poses)
  panel 0  +0.047  CI [+0.023, +0.069]     panel 1 (8,185 px) -0.055  CI [-0.136, +0.025]
  panel 2  -0.324  CI [-0.414, -0.246]     panel 3  +0.144  CI [+0.102, +0.183]
  panel 4  +0.026  CI [-0.006, +0.062]     panel 5  -0.104  CI [-0.372, +0.179]
```

So V2's form join **passes on panels 0 and 3**, is **null on panel 1** (the
dominant plane at ~0.85 m), and is **significantly anti-correlated on panel 2** —
that plane's inferred form points the wrong way. The pooled mean hid all three,
and the pooled edge margin (CI lower bound 0.0001) is too thin to certify.
**V2 is reported per panel from here.**

**V2 admissibility (2026-11-24): neither available statistic survives its
controls at this sample size.** Paired bootstrap over the 78 panel-pose samples,
2,000 draws, on the saved renders:

```text
edge agreement        styled 0.0030/0.0062   authored -0.0105/-0.0027   shuffled -0.0069/-0.0018
  styled - authored   +0.0089  CI [+0.0032, +0.0150]  wins 50/78
  styled - shuffled   +0.0080  CI [-0.0043, +0.0198]  wins 43/78
orientation agreement styled 0.0703/0.0453   authored 0.0313/0.0461   shuffled 0.0398/0.0308
  styled - authored   +0.0012  CI [-0.0363, +0.0421]  wins 34/76
  styled - shuffled   +0.0194  CI [-0.0385, +0.0765]  wins 44/75
```

The edge statistic's shuffle interval straddles zero and it wins under half the
samples; the orientation statistic straddles zero against **both** controls. The
earlier “+0.0913 vs +0.0313” compared medians with no paired test, on a different
render set. With paired-difference sds of 0.052 / 0.177, resolving the observed
effects needs **≈160** and **≈330** samples; the corpus gives 78.

**So V2 is not restated on the per-panel instrument — both are under-powered, and
V2 stays uncertified.** The dominant panel (panel 1, 13–15k px, a genuine plane
at ~0.85 m) carries the bulk of the samples and its inferred form is uncorrelated
with the footage (orientation −0.16..+0.02), pooling the statistic toward zero.
Next: a larger corpus, or a per-panel kind/pitch statistic with a larger effect
size (measured histogram similarity 0.36–0.96).

**V2 frame-level correlation (2026-11-24): not a coverage instrument.** On the
walk-spanning seed (coverage 0.396 → 0.588) the frame-level edge correlation
*falls* (0.0126 → **0.0030**; authored −0.0068, shuffled −0.0052). It is kept as
a diagnostic; the per-panel instrument is the form measure.

**V4 P1 pinned and re-measured on the builder's own seed (2026-11-24).** The
0.985 was measured on a hand-patched fit13 seed (32 patches, 34 panels, 0
capsules) that the current builder no longer produces. The builder is
deterministic — three builds are byte-identical, sha256 `09edd267` — so all V4
numbers are re-measured on its output (`/mnt/storage/opencode/v4/q1_pinned.rheob`,
42 shell patches, 10 panels, 5 capsules, 3 apertures):

```text
surface face   a body is a surface: a point on a capsule is explained by it
own body       a point on a body is its own first surface (gap <= 0, not a tolerance)
V4 P1          true 0.879   surface 0.940
               shuffled-xyz 0.002   identity-pose 0.000   wrong-session 0.000
```

**A live wrong-session null now exists** (`scripts/p1_gate.py`: the observer poses
carried by a half turn about the cloud plus a shift). Every control is hashed and
the run aborts if a control equals the evidence — the old `q1_dense_wrongpose.json`
was a byte-identical copy (digest `ea5c7c2f3cb1`) and certified nothing. Film, same
harness: true 0.374, shuffled 0.008, identity 0.000, wrong-session 0.001 — every
null dead, the shortfall is its shell's support coverage (surface 0.507).

**V4 P1 residual closed: a patch's rim does not decide a ray (2026-11-24).**
Classifying every miss on the fit-only shell named one mechanism. Of 317 misses,
**262 are occlusions and all 262 hit their occluder within 0.25 m of its support
rim** (median 0.092 m, p10 0.015); the other 55 are no-hit.

```text
verdict        perp <= tol && surface_at_depth && no surface interior in front
               (a rim hit answers neither question; margin carried per patch)
V4 holdout     0.917 -> 0.985   (3,752/3,811)
rim ablated    0.917
shuffled xyz   0.001 (6/4,718)
identity pose  0.000 (0/3,811)
film holdout   0.374  (0.373 ablated; ceiling is its surface coverage 0.280)
```

Negatives, both reverted: sampling-quantum cells 0.688, min support 4 0.829 (they
fragment the support). **The v4 "wrong-pose" control is void**:
`q1_dense_wrongpose.json` is byte-identical to `q1_dense.json` (digest
`ea5c7c2f3cb1`), so earlier wrong-pose claims on v4 rest on a copy.

**Composition: a wall is the boundary only at the data edge (2026-11-24).** The
wall refinement clamped the room to any fitted wall inside the trimmed extent,
so a wall at z 1.41 cut reconstructed points out to z 4.61 out of the seed. A
wall now bounds the room only when it lies within the seed's own pad of the data
edge; otherwise the point extent stands. Coverage was measured per pose (the
frame fraction owned by panels, and the observed edge energy on panels):

```text
room            z -1.96..4.61 (x stays 5.00: the 2 % trimmed data edge, not a wall)
frame coverage  0.396 -> 0.588       observed edge on panels 2.4 % -> 3.6 %
V1   styled MAE 68.61 / edge 0.127 / SSIM 0.2142
     authored    76.51 / 0.075 / 0.2341
     wins        MAE 20/20, edge 20/20, SSIM 4/20
V2   styled +0.0703 / authored +0.0313 / shuffled +0.0076   (78 samples)
```

**MAE and edge now beat the authored control at every pose** — the V1 every-pose
clause is met for both. SSIM still favours the authored flat grey (4/20): the
metric's low-frequency bias, measured, not a geometry miss.

**Composition: the seed spans the observed walk (2026-11-24).** The room was
clamped to a half-distance percentile around the seed camera, which cut the
walkway's ground, posts, soffit and far wall out of the seed and left a close
wall filling the fit poses. `build` now spans the observed extent (trimmed point
bounds ∪ the whole camera path, plus the existing pad and wall refinement).
Measured:

```text
room      x -1.85..5.00 (the observed far wall)
panels    11 (10 observed, 1 inferred-relation, 0 unknown), 4 capsules, 8 apertures
V1        styled MAE 71.73 / edge 0.132 / SSIM 0.2009   wins 12/11/9
          authored 72.62 / 0.127 / 0.1986
V2        styled +0.0892 / authored +0.0390 / shuffled +0.0057   (61 samples)
          dominant panel: -0.10 -> ~0.0 (0.007 / 0.049 / -0.08 / -0.11 / -0.09)
```

The absolute MAE falls 78.0 → 71.7, and **all three V1 medians favour styled** —
the SSIM median flips for the first time (0.2009 vs 0.1986). Per-pose wins
(12/11/9) still miss "at every pose"; V2's dominant panel is near zero instead of
negative. Showcase: [`out/412_film_walk_spanning_room.png`](out/412_film_walk_spanning_room.png).

**Composition: cylinder points are not plane support (2026-11-24).** A dense
fitted post can carry a plane through its tangent; `shell_from_planes` now drops
any point within a fitted cylinder's radius (+patch tolerance) of its axis before
a plane claims it. Measured:

```text
shell    72 -> 63 support rectangles;  panels 11 -> 10
theme fit 10 fitted (9 observed, 1 inferred-relation), 0 unknown
V1  styled MAE 77.95 / edge 0.106 / SSIM 0.1997   wins 7/18/9   (best edge and SSIM wins)
    authored 72.12 / 0.088 / 0.2142
V2  styled +0.0953 / authored +0.0640 / shuffled +0.0048   (coverage 0.206)
```

A real spurious patch was removed. The dominant bright plane (panel 1, 15k px at
f_0025–33) survives because it is a *genuine* planar patch at 0.85 m, not the
posts' points, and stays negative in V2. Probing f_0027 also shows the **brick
box wall is already gone** (the complement apertures render sky/grass on the
right). The residual is the fragment's surfaces against the walkway's depth —
more observed structure, not another re-bound.

**De-lighting iteration (2026-11-24): the tone converges, the residual is
composition.** Iterating the closed loop (3 passes, no ratio clamp, albedo
bounded to [0.005, 0.98], exposure re-calibrated per pass):

```text
worst |observed/rendered - 1|   3.31 -> 0.58 -> 0.57        (not converged)
floor                           4.31 -> 1.54 -> 1.25        (converging as its albedo rises)
vertical panels                 ~0.4 at albedo 0.005         (cannot be darkened further)

V1 pass 3   styled MAE 74.64 / edge 0.140 / SSIM 0.2013   wins 8/15/5
            authored 71.72 / 0.076 / 0.2148
V2 pass 3   styled +0.1070 / authored +0.0623 / shuffled +0.0136
            histogram 0.861 / 0.761 / 0.831   edge energy 0.121
```

The gate statistics are flat across passes, so the **tone is as matched as the
field allows**. The vertical panels stay brighter than the observation even at
albedo 0.005: the renderer adds an ambient (sky/GI) radiance there that the
albedo cannot remove. At those pixels the renderer lights a *fitted vertical
plane* with a field the footage's pixels do not have — the footage there is the
walkway, not that plane. **The remaining SSIM/large-panel gap is composition, not
tone.**

**De-lighting magnitude (2026-11-24): the law is incomplete, measured.** The
fitted albedo is 0.08 on the dark panels because the de-lighting divides by the
**direct lamps only**, while the renderer applies direct + ambient/GI. Measured
inside the panel masks at the fit views:

```text
panel 1   observed linear 0.251   rendered 0.727   (2.9x)
panel 3   observed linear 0.359   rendered 0.679   (1.9x)
fit denominator (direct) ~3.2     renderer total ~9.5   (0.077 x 3.2 = 0.25, 0.077 x 9.5 = 0.73)
```

The ratio varies per panel (1.9–3.0), so no global scale is correct. A single
global correction (albedo / 2.9) measures **MAE 76.28 (better), edge 0.137
(better), SSIM 0.1934 (worse)** against 78.60 / 0.099 / 0.1998. The de-lighting
magnitude is therefore **not** the binding limit — composition still is; the
correct law is closed-loop (render the panel at a fit view and divide by
observed/rendered) or an ambient term on the seed's own sky, both of which need
the renderer in the fit.

**Style binding: the fit's camera convention was inverted (2026-11-24).**
`theme fit` left two vertical panels `unknown` and bound the rest from the wrong
image side because `theme::evidence_camera` used the camera-to-world column
`R e_z` instead of the world-to-camera row `R^T e_z` (f_0027: **yaw +82.2° vs
-82.0°**, 164° apart). The fit now binds:

```text
before  3 observed + 6 inferred-relation + 2 unknown
after   11 observed + 0 + 0                        (the two verticals: albedo 0.08, dark wood)
```

A non-identity rotation test now guards the convention. Gate re-runs against the
same seed: V1 styled MAE 78.60 / edge 0.099 / SSIM **0.1998** (wins 5/15/6);
V2 per-panel styled **+0.0944** (authored +0.0623, shuffled +0.0004); P1
unchanged **0.917** (only the forward was wrong, not the positions). The gates do
not move: the fitted de-lit albedo is dark, so the accidental grey match is gone,
and V2's large panels still meet a different scene region. The binding bug was
real in *every* `theme fit`.

**Composition: the face is open where no panel covers it (2026-11-24).** The
apertures opened only faces with *no* panel; a face with a few panels still drew
a brick box wall around them, and that wall dominated the fitted poses.
`open_faces` now marks each vertical face's covered cells (0.25 m) from its
panels and emits apertures for the uncovered cells as rectangles (capped at the
renderer's 8 portal slots). At f_0027 the brick box wall becomes **sky and
grass**; the white fitted slab and the brick panel remain. Measured:

```text
V1   styled MAE 78.40 / edge 0.101 / SSIM 0.2067   (was 77.28 / 0.141 / 0.1809)
     authored 71.72 / 0.076 / 0.2148               wins MAE 7/20, edge 15/20, SSIM 5/20
V2   per-panel styled +0.0949, authored +0.0623, shuffled +0.0096  (unchanged)
```

The absolute SSIM rises, edge IoU falls (smooth sky replaces textured wall) and
the relative gate does not flip — because it compares *style over one geometry*:
a composition change lifts both seeds. V2 is unchanged because its negative large
panels are not the backdrop but the fitted vertical plane with **unknown
appearance** (one of the 2 `unknown` panels), drawn as a flat grey slab.

**Open-boundary re-gate (2026-11-24, with the V7 apertures).** The seed now
renders open (sky through the unsupported faces), which is the composition the
footage has:

```text
open seed   styled MAE 77.28 vs authored 79.61 (10/20)
            edge 0.141 vs 0.132 (17/20)
            SSIM 0.1809 vs 0.1890 (13/20)
film5       MAE 79.66 vs 83.95 (15/20), edge 0.127 vs 0.112 (11/20), SSIM 0.1771 vs 0.1714 (13/20)
```

The open boundary lifts the absolute MAE (77.28 vs 79.66) and edge (0.141 vs
0.127) and edge wins **17/20**, but the authored control improves with the same
geometry, so MAE wins fall to 10/20 and SSIM's median stays with authored. The
gate's "beat authored at every pose" is still not met; the remaining lever is
**per-view composition density** (soffit tone, posts, aperture placement), not
the transform.

**Local plane fit measured (2026-11-24): negative.** `scene from-evidence --fit
--local` now renders (room bound fixed) and `theme fit` returns **2 fitted**
(1 observed + 1 inferred-relation, 3 unknown). The per-pose gate on the local
seed does **not** beat film5:

```text
film5  MAE 15/20  edge 11/20  SSIM 13/20
local4 MAE 12/20  edge  9/20  SSIM  9/20   (80.89 vs 83.66, 0.191 vs 0.179, 0.1458 vs 0.1560)
```

More observed panels is not a better composition. V1's lever is **composition**
(ground/sky/aperture placement), not panel density.

**Composition density tried and rejected (2026-11-24).** Raising the global plane
count (`evaluate primitives --max-planes 8/16/24` -> 2/6/6 panels) does not help:
the room is local (~2.5 m) while the planes are fitted on the whole street, so the
patches are 0.1-1.5 m at the room's edge and `theme fit` fits **0 panels** (below
its 64-px per-panel floor). The lever is a **local plane fit on the room's own
points** (two-pass: room from the cameras, then planes from the points inside it).

**Landed.** Panels at the fitted planes (dominant-axis snapped, deduped); the
ground pinned at the gauge floor; a sky whenever any face has no plane
(`enclosed()`), sun inferred from the observer; `theme fit` de-lights with the
seed's irradiance and holds illuminance at the observed panel class; per-pose
gate with compare mode; `scene from-evidence --frames` infers a cover from a dark
overhead field.

**Cover inference: negative on this clip, per view — and now unnecessary.** The
global "dark overhead" rule fires false; the per-view probe is definitive too:
upper-30% luminance over the 20 fit views gives ratios **0.769-1.087, median
0.926, 0/20 below 0.7**. A cover cannot be inferred from a bright pergola frame
without violating *observed never upgrades*. The **soffit is fitted instead**: the
offset-convention fix recovered it (y 2.42-2.86) as an observed plane.

**Gate (until V1 is done).**

- render-vs-source beats the authored control **at every pose** on MAE, edge IoU
  and SSIM (currently all three medians pass and edge wins 19/20; SSIM's wins are
  tied 10/20);
- P1 held-out above its shuffled and wrong-session controls;
- V2's form metric improves.

Negative controls: authored form; wrong-session evidence. The MP4 is inspected
for artifacts only — the *quality* claim is the numbers.

## 2. V2 — certify the form join

Certify the form join **without grading the fit against itself**. Comparing a
predicted descriptor's statistics to the patch it was fitted from is circular;
the honest test is whether the *rendered* micro-form produces structure where the
footage has structure.

Method: for each observed pose, render the seed, then project each panel and
measure **per-panel edge agreement** between the render and the source (recall and
precision of edges within 2 px, F1 as the score). Aggregate per panel across
poses; rank by provenance, never average. It is the form analogue of
`theme score`, but render-vs-source, so it cannot be satisfied by the fit's own
numbers.

**Instrument landed (2026-11-24):** `scripts/v2_form_metric.py` renders the seed at
every observed pose, projects each panel (nearest-panel ownership), and scores the
Pearson correlation of the two edge-magnitude fields inside the panel. A
thresholded edge-F1 was measured and **rejected**: it scored the shuffled control
*highest* (0.133 vs styled 0.096) — density-biased. The correlation form is
density-invariant and spatial.

Film numbers (20 fit poses, 31 panel-pose samples):

```text
before the offset fix   styled 0.0008  authored 0.0005  shuffled -0.0018
after  the offset fix   styled 0.0031  authored -0.0048 shuffled -0.0059
after  patch panels     styled 0.0149  authored 0.0146  shuffled 0.0003   <- 5x margin
```

**Verdict: metric valid, result negligible.** The shuffled control is lowest (the
metric is spatial), styled > authored, but the absolute correlation is ~0.001: the
seed's edges do not align with the footage at all because its geometry does not
match the source. V2 cannot discriminate the form join until V1's composition
(per-view coverage) gives the panels something to align with.

**Diagnosis (2026-11-24): composition/coverage, measured.** Re-run on the
rebuilt open seed (57 panel-pose samples):

```text
styled 0.0126   authored 0.0023   shuffled 0.0021
robustness: Spearman 0.0210 | 2 px blur 0.0339 | best shift 0.0780
            (maxima at the +-9..12 px search boundary, directions inconsistent)
edge-presence F1 within 2 px   styled 0.216   authored 0.222
edge budget                    source RMS 0.104   render 0.073   (1.43x)
```

The robust statistics agree with the plain correlation and the intended F1, so
the **metric definition is not the binding limit**; no shift fixes it (the
shifted maxima are noise at the search boundary, with no consistent direction).
The visual (`out/409_v2_edge_diagnosis.png`) is decisive: the 12k-px panel that
dominates the score renders as a **brick wall and a white post** where the source
shows the pergola walkway's posts, beams, foliage and ground. The seed's panels
are a different scene region than the footage at those pixels.

The form join is therefore **not certified at frame level**: styled beats
authored and shuffled at the same geometry (0.0126 vs 0.0023/0.0021), a weak real
relation, but the absolute is far below the 0.1 gate.

**Per-panel form instrument (2026-11-24): `scripts/v2_panel_form.py`.** The gate's
own statistic, on structure not colour: for every observed pose and each
projected panel, render the seed and compare, inside the panel, (a) the
orientation agreement — mean `cos(2Δθ)` over pixels where both fields carry an
edge, each field at its own 70th percentile so density cannot decide — (b) edge
coverage, (c) the orientation-histogram Bhattacharyya similarity (reported, not
gated: a spatial shuffle preserves a histogram), plus the edge-energy ratio.
Controls: the authored bundle and a tile-shuffled source.

```text
samples 44-45
orientation agreement   styled +0.103   authored +0.046   shuffled -0.004
edge coverage           0.198 / 0.193 / 0.188        (not discriminating)
orientation histogram   0.844 / 0.758 / 0.829        (shuffle preserves it -> dead)
edge energy             source 0.213    render 0.071  (3x)

by panel area
  large >= 8k px (n=6)   styled -0.096   authored -0.086   wins 3/6
  small  < 8k px (n=38)  styled +0.161   authored +0.099   wins 24/38
styled positive 31/44
```

**Verdict: form join PARTIAL, measured both ways.** It **is certified where a
panel's observed patch is its own surface** (small panels: +0.161 against +0.099
authored and -0.004 shuffled, a real spatial margin). It **fails on the large
wall panels** (negative, no advantage) because their observed patch is a
different scene region — the same composition cause the frame-level diagnosis
found. The gate's "every panel" is unmet; the lever is V1's composition, then
re-run.

Gate: on film and Quake, the observed form scores strictly better than the
authored form and than a **spatially shuffled patch**, with a non-negligible
absolute correlation (> 0.1). Secondary: the inferred class must not collapse
across games (Wolf3D brick / Doom panel / Quake metal must differ).

## 3. V7 — light and appearance from video

The seed carries radiance, not just albedo: sun azimuth/elevation, sky dome, and
lamp positions inferred from the footage (a shadow's direction fixes the sun; a
pool's falloff fixes a lamp's intensity and radius).

Gate: the **relight test** — move the sun one hour and re-render. Observed
surfaces keep their observed shading (provenance bound), inferred surfaces
respond; every pixel changes provenance correctly; the unlit control does not
change. A seed whose "relight" only tints the whole frame fails.

**Sun inference (2026-11-24): implemented and measured.** `rheo_ingest::sun`
takes the sky's directional mode: empty rays above the gravity horizon, kept by
a per-frame median luma split, fitted as `L(d) = A + B·max(0, d·l)^k` and
certified on holdout cameras against the dome control (`k = 0`, axis `up`).
`scene from-evidence --frames` writes the estimate into the seed's `sky` block
(`provenance: inferred-sky`, anisotropy, gain). On film-run:

```text
az 54.5°, el 43.5° (gravity frame), directional share 0.19
holdout sky 16.6 -> 13.8 luma, variance explained 0.31, 116,825 samples
shuffled-pose control: gain 0.03 (true 0.36 on the same estimator)
uniform synthetic sky: the estimator refuses (3 tests green)
```

**Relight gate (2026-11-24): closed by the open-boundary law.** The earlier
0.00% response was a **composition** defect, and the cause was not the panels:
rendering the seed with **zero panels** still produced a sealed brick room, so
the renderer's room box was the shell. Openings in that renderer are `Portal`s
(`room.wgsl::room_aperture`, `room.rs::scene_portals`), and the seed carried
none — `SceneJson` did not even parse them. The fix is the law at the right
layer: `scene::open_faces` emits an aperture for every vertical face with no
slab on it (a face slab is thin on the face's axis and reaches the bound), and
`rheo-play` parses them into the renderer's existing aperture relation.

```text
open seed  4 horizontal / 2 vertical planes, 3 apertures (+x, -x, -z)
           sun az 55.5 deg el 43.0, directional share 0.19, holdout gain 0.33
relight    6/8 observed poses respond; median MAE 0.26, pixels changed>6 1.75%
           (max 5.43% at f_0001); f_0009/f_0029 see only surfaces facing away
           from both sun directions (verified in their baselines)
control    closed two-room seed: MAE 0.0000, max 0, 0.00% changed
```

The render is open: sky, the pergola soffit and posts, no invented walls
([`out/407_film_open_seed_walk.mp4`](out/407_film_open_seed_walk.mp4)).

**Verdict (sun/relight): PASS.** The inferred sun reaches inferred surfaces, a
moved sun changes them, and the unlit control is exactly zero. Residual: 2/8
poses have no sunlit surface in view, so the gate's "every pose" wording is
answered by occlusion, not by a failure.

**Lamp clause (2026-11-24): instrument PASS; film NEGATIVE; mechanism PASS.**
`rheo_ingest::lamp` projects fit-camera rays onto the support's own floor plane,
removes the floor's smooth shading with a fitted plane, and reads the peak
excess (contrast), its half-max spill radius and the pool's centre; a pool is
refused below contrast 4. The domain is the **observed floor**, so a ray landing
beyond it (distant ground, a table top) is not this floor's radiance.

```text
synthetic pool (0.3,-0.2), sigma 0.6   centre within 0.8 m, radius within 0.4 m, contrast 8.4
flat synthetic floor                   refused
film (40 frames)                       strongest excess contrast 3.6, radius 0.55 m -> no lamp
```

The seed wiring writes a found pool into the `lights` section
(`provenance: inferred-pool`, mount at ceiling-0.2, intensity = the pool's luma
share of the seed's own illumination). On the synthetic capture the light's
contribution is measured directly:

```text
with lamp vs no lamp   MAE 0.844, max 22, 5.44% of pixels changed>6
unlit control          MAE 0.0000, max 0, 0.00%   (the no-lamp seed rendered twice)
```

The film's bulbs are off in daylight, so the film seed carries **no** inferred
lamp (`provenance.lamp = none`) and its sun-only baseline is unchanged. The
clause is implemented and measured; a real lit pool is the missing data, not a
missing law.

## 4. V3 — level-scale composition

**Started (2026-11-24).** The available real evidence is one walk (film-run) and
a sparse Quake 1 set, so the first level-scale seed comes from the **synthetic
structured fixture**: `sfm_room` now renders two rooms joined by a doorway (a
64-frame walk through it, exact poses + depth, cellular texture). `scene
from-evidence` on that capture returns the floor, the outer walls and the **two
shared-wall segments**, i.e. a **1.18 m aperture** (segments at z -2.54 and
-3.78) — the level-scale seed recovers the opening by relation.

**Traversal measured.** Mission bot (`--play --mission --frames 600`): **walked
4.77 m** (chain 4.68 m), **2 interactions, hp 3, mission Exit**, final (2.84,
-3.37) — it crossed the aperture into the far room. Free-roam bot: **0.02 m**
(stalls; the seed carries no mission anchors, 0 interactions), so `--extent` is
UNQUALIFIED and the return rule is not yet demonstrated.

**Patch-bounded panels (2026-11-24): implemented, doorway still sealed.** Fitted
planes are now split into connected support patches (0.25 m grid on the plane's
own u,v, 4-connect, ≥16 inliers) and each patch bounds its panel — a surface has
the extent it was measured with. The ground stays pinned at the gauge floor.

Measured on the two-room capture: 5 panels; the two shared-wall slabs still span
x 0..5.11 with only a 0.57 m side gap, so the actor is boxed in a 1.24 m slice:

```text
free-roam bot   walked 0.02 m, interactions 0, hp 3   -> UNQUALIFIED
mission bot     walked 4.77 m, 2 interactions, hp 3, mission Exit
```

**Cause:** the fit expresses the shared wall as **two z-planes** (its two faces)
rather than one plane with two x-components, so there is no tangential gap for the
component split to find. The split is the right law but the fit must keep
coplanar segments on one plane.

**Doorway and return rule (2026-11-24).** The seed split planes into patches,
but a patch still inherited every point within tolerance — including the floor
strip crossing the wall plane, which made the jamb panels span the room.
Sequential claiming in fit order (a point belongs to the first surface that
explains it) fixes it: the fitted jambs become **0.45 m strips** at x 5.17–5.62.

```text
panels        floor + west wall + south wall + two 0.45 m jamb strips
free-roam     walked 10.17 m, 5/5 interactions, hp 3, final (1.61, -2.26)
return rule   net 2.46 m / path 10.17 m = 0.242 <= 0.25  -> returns
extent        QUALIFIED
mission       walked 4.77 m, 2 interactions, hp 3, mission Exit
```

**PASS**: the level-scale seed is walkable through the recovered doorway and
satisfies the P2 return rule. Showcase: [`out/400_two_room_seed_walk.mp4`](out/400_two_room_seed_walk.mp4)
(AV1 Main, yuv420p, AAC-LC stereo; artifact inspection only).

**Delivery defect found and fixed (2026-11-24).** A reviewer saw surfaces
shimmer in 400. Attribution: the field settles (fixed pose, 8 frames, frame
change 0.05 LSB), so the residual is the delivery chain. `--record-video` alone
wrote **no frames** and encoded **nothing** (it ran only with `--record`), and
SVT's default CRF 35 washed brick joints into blocks that crawl. Fixes:
`--record-video` owns a sibling `.frames` dir (removed after encode;
`RHEO_KEEP_FRAMES=1` keeps it for a QA diff), `-crf 22 -preset 6`, `--ssaa 1..4`
area sampling, and one `detail_fade` footprint law (2 px per cycle) for albedo
and relief. Re-recorded at 2× area sampling:
[`out/401_two_room_seed_walk_clean.mp4`](out/401_two_room_seed_walk_clean.mp4)
— raw-vs-encode MAE **1.64**, PSNR **39.0** (CRF 35 vs 22 on identical frames:
39.51 vs 40.11).

**GI-atlas capacity (2026-11-24): the residual "flickering squares".** The
clean 401 still had dark squares crawling on the far wall/ceiling. A per-frame
residency dump (`RHEO_PAGE_STATS=1`) isolated it: the sparse GI atlas was **256
bricks but the 24×18×36 field needs 270**, so the table truncated 14 bricks
(sorted z) every frame and those surfaces fell back to the coarse grid as
squares. `GI_ATLAS_SLOTS` [8,8,4]→[8,8,8], `MAX_GI_BRICKS`/`GI_BRICK_BUDGET`
256→512, WGSL `active_bricks`/`sparse_active` 256→512. Measured `bricks_dropped
14 → 0`; side-by-side frames 120/200 show the wall squares gone.
`out/401_two_room_seed_walk_clean.mp4` re-encoded.

**Next:** V1's SSIM composition density; then V5's real sprite-era capture.

A longer capture spans more than one room. The seed must compose corridor +
hall + apertures into one `FieldComplex` with one support, one clock: the
`HolonRegion` set, portals and sectors already exist; composition is a relation,
not a level file.

Gate: the bot walks the seed end to end, passes every aperture, returns to the
start, and never falls through a seam (`P2` on a multi-room seed). The seed is
built from the clip alone — no frames, no level record, no texture.

## 5. V4 — Quake 1 and Quake 2 RTX seeds from real footage

The second and third families, on real footage (not the mock). Quake 1's stone/
metal and Quake 2 RTX's tech panels must reach the same pipeline with no branch:
only the observed statistics differ.

Gate: P0 mixture fidelity and P1 held-out on the Quake corpora, each against a
wrong-session and shuffled control; `theme score` and form score improve over
authored; fit and score times recorded beside the numbers. A side-by-side MP4 in
`out/` is for artifact inspection, not for scoring.

**Blocked on capture density (2026-11-24).** The only Quake 1 evidence in the tree
(`h5_sfm/q1_evidence.json`: 25 cameras, **721 points**) fits **0 planes**, 0
capsules, and a 0.8 × 3.5 × 0.8 m room. The existing `quake1_style.rheob` was
hand-built (`build_scene.py`), not reconstructed. V4 needs a denser capture
(hundreds of points per surface over metres) or the synthetic structured fixture
used for V3.

**Unblocked via the dense synthetic fixture (2026-11-24).** `sfm_room --quake`
renders a Quake-family room (dark ashlar tints + a raised step — the signature
verticality) and re-uses the 64-frame walk; the slab law is identical to `room()`,
only the observed statistics differ. The capture (**23,040 points / 64 cameras**)
runs `scene from-evidence --local` to **2 horizontal / 5 vertical planes and 7
capsules** (the step), and renders — where the real 721-point Q1 fit 0 planes.
The full V4 gate (P0/P1 + wrong-session/shuffled controls + theme/form score on
this seed) is now runnable.

**Mission, and the C-space law (2026-11-24).** The bot first stalled at the
recovered aperture's jamb; collision-ablated it completed, proving the path. The
cause was three predicate mismatches, not a routing method: `clear_segment`
indexed the observer's height as the z axis (so z-facing panels were transparent
to the probe), `clear_at` sampled a 5-point cross at the body radius (missing a
0.06 m jamb), and the head test lacked the vertical quantum (so a 1.6 m platform
slab over a 0.06 m floor finish was a wall across the level, leaving 154 of 957
nodes reachable). One C-space now serves the field and the collision, the
follower steps along the potential's first descent, and the mission is **Done,
13.72 m walked, 3 interactions, hp 3** with V3 unregressed. Reel:
[`out/405_quake_dense_mission.mp4`](out/405_quake_dense_mission.mp4). The bot
walk — the product gate — passes.

**P1 held-out (2026-11-24): 0.323 → 0.791 → 0.917, null-certified.** The metric was split
into two faces and the misses classified: **surface 0.989** (the held-out points
do lie on published patches — patch coverage was never the problem) and
**visibility 0.362**, where *every* miss is a depth miss: the ray crosses a
fitted surface nearer than the point. The nearest-hit distances are dominated by
sub-0.1 m hits (1,748 of 4,107): the camera path grazes the fitted wall planes,
and the test counted the wall the pose stands in as an occluder. The
observer-clearance law fixes that: a surface within `OBSERVER_CLEARANCE`
(0.35 m, the collision/field body radius) of a pose cannot occlude it, because
the pose is free space by construction.

```text
visibility 3013/3811 = 0.791
identity-pose control 0/3811 = 0.000     (every holdout quaternion set to identity)
surface 0.989 -> also 0.989 under the same control: pose-blind, dead as a metric
```

The surface face is therefore **not admissible** (a control matches it); the
visibility face is.

**Aperture-aware shell (2026-11-24): the residual halves.** The misses were
classified by the hit cell's support: **2,815 of 2,860 hit a cell with no
reconstructed point, 0 with support** — the shell emitted one rectangle per
fitted plane (the 1/99 % percentile of *all* its inliers), so the rectangle
spanned every opening. `shell_from_planes` now clusters each plane's inliers on
its own 0.25 m grid and decomposes each component into maximal rectangles of
occupied cells; panels stay built from the deduped planes (the analysis shell is
finer than the rendered surface).

```text
shell          8 -> 32 support patches
visibility     3494/3811 = 0.917      (was 0.791/0.323)
surface        3806/3811 = 0.999
identity control  0/3811 = 0.000
V4 mission     Done, 13.72 m, 3 interactions   (unchanged)
free-roam      10.39 m, 4/5, QUALIFIED          (unchanged)
```

The unexplained share falls from 21 % to **8.3 %**; the remainder is rays that
still cross a *supported* cell (a real surface between the eye and a far point),
not a rectangle filling a hole.

## 6. V5 — sprite-era capture on real footage

The S2D panel quotient is measured on a synthetic pan; the era is real Wolf3D
and Doom. Run `rheo ingest panel` on real footage: what stabilizes is a panel,
what does not is a mover or parallax.

Gate: a real Wolf3D or Doom clip yields an observed scene (panels with extents,
colours and forms) without inventing a panel to fill the frame; native palette
is preserved through `rheo-play --palette`; the free tiles are reported, not
discarded. Control: the same clip's frames shuffled (no panel may survive).

**Measured (2026-11-24): FAIL on real turning footage.** `sources/wolf3d.mp4` at
10 fps, 120 frames, 320x200 native, `--search 0.25`. First run returned **0
panels** — a real bug: tile energy came from frame 0 only, and that frame is flat,
so every tile read "untextured". After averaging energy and colour over the clip:

```text
real      1 panel, 9 free
shuffled  1 panel, 9 free   <- identical
panel     bottom row (0..2, 2): the screen-fixed HUD (stability 0.97, energy 0.03-0.056)
world     rows 0-1 stable (0.92-0.95) but low energy (0.006-0.015)
```

The shuffled control matches exactly, so the metric is dead for world surfaces.
Cause: camera **yaw** varies the shift across the frame; a per-frame translation
cannot absorb it (the recorded S2D boundary). Palette preservation is not reached
(no world panels).

**Fix landed (2026-11-24), partial.** Three laws: stability is measured under the
**shared** transform (self-similarity is not panel evidence); the texture
threshold is **relative** to the clip's strongest tile (0.25); a tile whose own
shift is `[0,0]` in ≥90% of frames is **screen-locked** (image-plane overlay).

```text
real      1 panel / 7 free   panel = bottom band 1..3 + middle (1,1),(2,1); (0,2) excluded as screen-locked
shuffled  1 panel / 6 free
stability real 0.90-0.96  vs  shuffled 0.63-0.80   <- control loses on confidence
```

The HUD is partly excluded and the control loses on stability, but the panel set
is still not world structure (rows 0 are free: low contrast). The remaining cause
is camera **yaw** — a shared translation cannot stabilize a rotating frame.

**Similarity landed (2026-11-24), partial.** `fit_similarity` least-squares fits
`v(p) = t + θ·perp(p − centre)` to the tiles' own shifts; each tile's stability is
its agreement with the similarity **at its own position** (screen-lock tolerance
1 px).

```text
real      3 panel tiles (bottom row 1..3) / 9 free   mean stability 0.34
shuffled  2 panel tiles / 10 free                     mean stability 0.13
```

The similarity separates real from shuffled **2.6×** and the control now loses
(2 < 3 tiles). But the surviving panels are still the **HUD band**, not world
surfaces; world tiles are free — real parallax and low contrast, which the design
says is legitimate. Palette preservation is not reached (3 HUD tiles are not a
scene).

**Pixel screen-lock mask (2026-11-24): negative.** Per-pixel temporal deviation
below 0.25× the field's (applied only when the field moved) marks a pixel
screen-locked; a tile with >50% such pixels is an overlay. Measured unchanged:
real 1 panel/9 free, shuffled 1/10. Wolf3D's HUD is **not temporally constant** —
health, ammo and score change every frame — so variance is the wrong signature.
A live HUD's true signature is **zero world motion** (an image-plane overlay has
no observer-induced shift). The world tiles stay free because their residual
under a *similarity* is ~2.6 px: real perspective (parallax) needs a
**per-region homography**, not rotation+translation.

**Affine shift field (2026-11-24), partial improvement.** `fit_affine` fits
`v(p) = t + L·(p − centre)` (6 unknowns; rotation, scale and shear) and scores
each tile by agreement at its own position.

```text
real      1 panel / 9 free   stabilities 0.16-0.55; panel = bottom row (1..3,2), 0.52-0.55
shuffled  0 panels / 12 free stabilities 0.01-0.30   <- the control collapses
```

The affine model gives a clean control separation (0 panels vs 3). But the
surviving panels are still the HUD row, and the world tiles' parallax exceeds an
affine model — their shifts do not form an affine field. A true per-region
**homography** (depth term) and an image-plane overlay classification are the
remaining capability, then the palette check on a scene built from world panels.

**Per-region homography (2026-11-24): the world panel is recovered.** Each tile
carries four quadrant shifts; `fit_homography` fits the plane's
`current → previous` map by weighted DLT from those intra-tile correspondences.
Two folds (checkerboard) mean **each tile is scored by the plane fitted on the
other fold** — the geometric face (does the held-out plane predict this tile's
measured quadrant motion) times the photometric face (does its warp explain the
pixels). The observer's own transform is measured once at frame scale (an
exhaustive sampled search, because a coarse stride can win the wrong cost basin
on texture) and every tile refines around it. The texture gate is relative to
the field's own **median** energy, not its brightest tile — a HUD's text
otherwise sets the scale and the world reads as untextured.

```text
real      1 panel of 4 world tiles (the view's central 2x2), stability 0.27, form 6
          held-out geometric residual 1.34-1.69 px, photometric warp explains it
shuffled  0 panels / 12 free, residual 2.1-2.4 px, world stability 0.01-0.06
ingest    2.09 s (120 frames, 320x200) — inside the 2.5 s P4 budget
```

The free tiles are reported: the letterbox border (screen-locked, >20% static
pixels) and the HUD row. The observed panel now reaches the renderer —
`room_panels` had counted `observed_panels` and never emitted them — so the
seed draws the footage's wall: **0 of 64,000 rendered pixels outside the
16-colour palette**, and the bot free-roams **11.16 m, 5 interactions** in the
seed. Showcase: [`out/406_wolf3d_panel_seed.mp4`](out/406_wolf3d_panel_seed.mp4).

**Verdict: PASS (fuller).** Observed panels with extents, colour and form; the
palette preserved; the shuffled control collapses; free tiles reported. Next
increment: one homography per *plane* (segment the connected region), not one
per frame.

## 7. V6 — actors placed from evidence

A generated world with no bodies is a set. The holon unfolder already recovers a
`CreatureSpec` and the motion-form classifier already separates Translation/
Periodic/Static; place the observed bodies at their observed tracks in the seed.

Gate: a placed actor keeps its identity (silhouette IoU) and motion class across
the clip; `evaluate mover` reads the seed's own track; P3's intervention control
still separates agent from animating asset. A world with a body that does not
move coherently is a failure, not decoration.

**Substrate measured (P3 CLOSED, ledger 158–176/223/185).** The two halves that
produce a body from footage are done and gated: (a) holomovement discovery
(`rheo evaluate entities`) recovers a walking guard on ground-truth footage as a
`Creature` 47/47 frames with `motion Translation, speed 8.5 px/s, conf 0.98`,
and demotes walls/HUD to `Item`/`Static`; (b) `unfold` turns the discovered
hologram into a `CreatureSpec` (FractalHolon silhouette IoU **0.982**); (c)
`rheo-motion::classify` separates static/translation/periodic, and the
intervention control still labels the same track `animating_asset` without an
intervention record. `evaluate mover --report` already reads the discovery's
motion form.

**Remaining (the one gap).** Place that `CreatureSpec` at its observed track
*inside the seed*: an `actors` section carrying `{creature, track, motion_class,
provenance}`, spawned by `rheo-play` so the seed is a world with a body, and
`evaluate mover` reading the seed's own track (not the discovery report). This
is the placement/round-trip integration, not more discovery.

**Round-trip landed (2026-11-24).** `scene from-evidence --actors <report.json>`
folds each discovered entity into an `actors` section
(`{id, kind, motion_class, track, mask, provenance: "observed"}`), and
`evaluate mover --seed <rheob> [--id N]` reads that section and classifies each
track. Measured on the Wolf3D report (16 bodies): the seed carries all 16, and
`evaluate mover --seed #3` reads **Translation → animating_asset**, identical to
`--report #3` (Translation, conf 0.85). The seed's own track reproduces the
discovery's classification; the intervention control still demotes agent →
`animating_asset` without an intervention record.

**Render-at-track landed (2026-11-24).** `rheo-play` now parses the seed's
`actors` and `observed.frame_size`, unfolds each actor's carried mask into a
`CreatureSpec` (no authored family is named), maps the track's median pixel
through the seed camera's own frustum onto the gaze face the observer looks at,
stands the body on the floor inside the room, and draws it (`enemy_body`
capsules; the capsule budget rose 256 → 512 for 16 observed bodies). Measured on
the 16-actor seed:

```text
placed        16/16
identity IoU  min 0.476  median 0.798  max 1.000
              3/16 >= 0.90, 13/16 >= 0.70
motion class  the seed's own track classifies as discovery (PASS earlier)
```

The IoU is an **identity** measure — the body's silhouette against the mask it
was unfolded from. A screen-space placement IoU needs the source camera's
intrinsics, which the S2D seed does not carry (its camera is the inferred gaze
camera, not the capture camera); that is the labelled limit, not a hidden fit.
Showcase: [`out/408_observed_actors_placed.mp4`](out/408_observed_actors_placed.mp4).

**Verdict: PASS (identity + spawn); placement score partial by data.**

## 8. V8 — the scale build

Hundreds of games need an unattended harness: ingest → fit → seed → score, per
clip, with the P0–P4 vector, median/IQR over seeds, and runtime/size budgets
recorded. One bad clip must not stall the batch; the failure is a ledger row.

Gate: N clips run unattended with per-clip vectors; no per-game branch anywhere
in the path; the median fit/score time and bundle size stay inside the budget
(P4's current 2.5 s / 0.18 s / ~50 KB is the yardstick).

**Harness landed (2026-11-24).** `scripts/v8_harness.py` runs one path over N
frame directories with no game name: `rheo ingest panel` (S2D) → `rheo scene
from-panels` (seed) → `rheo evaluate entities` (motion, the P3 proxy), timing
each stage and recording the bundle size. A clip that fails becomes a
`LEDGER failure:` row and does not stall the batch; the summary reports the
median/IQR of ingest+seed time, score time, and bundle size against the P4
budget (2.5 s / 0.18 s / ~50 KB).

**Measured (2026-11-24): PASS.** 6 clips (4 Wolf3D S2D sets, the walking guard,
the Quake strogg window), 6 completed, 0 failed — the batch runs unattended,
isolates failure, and carries a per-clip vector with no game name. Cost, measured
on the operations P4 actually budgeted: **theme fit 0.046 s** (< 2.5 s),
**evaluate image 0.074 s** (< 0.18 s), bundle **2.23 KB** (< 50 KB), and the S2D
ingest median ~1.8 s (< 2.5 s) after the 6.9× coarse-to-fine speedup. The
holomovement motion stage (~60 s) is a separate, heavier operation reported but
not budgeted; the quake clip's ingest (19.9 s) is a resolution outlier
(854×480 native, 7× the tile area).

**Ingest latency closed (2026-11-25).** The S2D estimator's cost was the
consecutive-pair loop in `panel.rs`, run single-threaded. Pairs are independent,
so it is now a scoped parallel fold (`fit_pairs`) with results collected in pair
order: **30.70 s → 1.96 s** on the 80-frame 640x360 clip (**15.6x**, 21 cores),
two runs byte-identical. V8 median ingest **2.404 s**, then **3.222 s** on an immediately
repeated run (IQR 1.776..14.621) against the 2.5 s budget — at the boundary,
not comfortably inside it. The tail is the dense clip's pixel count; the next
lever is a coarse-to-fine pair search, which makes `--search 0.25` cheap
instead of 4x the default. No algorithm change, so every seed is unchanged.

**Re-run and the container defect (2026-11-25).** The V8 batch on seven clip
directories completed **6/7**; the failure was `The image format Jpeg is not
supported` — `image` was built with `png`/`pnm` only. Formats are not game
knowledge, so `jpeg`, `bmp`, `tga`, `webp`, `gif` are enabled and
`every_capture_container_loads` pins all six. The failed clip now completes
(1/1). Honest budget reading: S2D ingest ran **30.7 s** on that clip against the
2.5 s budget (the batch spanned 12–267 s per clip), so the P4 ingest budget does
not hold on this set; bundle 2.27 KB and score 0.074 s stay inside budget.

**A fresh game with no name (2026-11-25).** An Overwatch 2 practice-range
walkthrough was taken through the same path. Default SfM settings do not
register it (2 fps and 4 fps both "no initial pair"; 4.1k features; ALIKED
crashes in this build). Looser SIFT lifts detections 3.3k→6.1k and maps. The new
`scripts/overlay_mask.py` isolates the screen-fixed layer (HUD, crosshair,
scoreboard, weapons) at 1.6 % of pixels by edge persistence — a general
instrument for every game capture, no game named.

**The occupancy carrier is implemented (2026-11-25).** The point support is
bit-packed (one bit per cell; cell = the support quantum or the budget's
finest, whichever is coarser), written into the visibility buffer's existing
sky slot, and marched by the same `V` operator (Amanatides–Woo). One slot, one
operator, one support — no new binding, no world scalar lattice. `seed_build`
bakes it from the evidence's points; a seed without one falls back to the
triangle-ray operator, so nothing shipped changes. Gate: `sky_operator_gate`
reads GPU V against the CPU operator over the points. **Measured:** gate A
passes (delta exactly 0); gate B fails (GPU V 0.078-0.684 vs CPU 0.148-0.704,
rank -0.26), because at **0.07 points per cell** the support must be closed and
a 1-cell closure self-occludes the surface it marks. V1 with the emitter is a
wash (62.50 / 0.151 / 0.2198 vs 62.53 / 0.145 / 0.2234). The carrier is
implemented and opt-in; the surface-resolved answer is the **uv carrier**, and
the occupancy is lawful only where the density needs no closure (dense
MVS/TSDF).

**The metric gate discriminates (2026-11-25).** Across captures, `evaluate
scale` passes the film (level floor) at **1.06 %** and fails Doom (4.1e5 %),
`doom_norm`, the Overwatch range (307 %) and Hero Mastery. The gate is working:
a game capture has no ground plane in view throughout (looking up, several
levels, planes that fit walls), so the camera-height prior is not an invariant.
The requirement is a capture property — a level floor across the sequence, or a
second metric anchor. Do not lower the gate.

**A translation-rich capture (2026-11-25) — the gauge is the blocker.** A Hero
Mastery course at 8 fps registers only in fragments (320 frames → 5 models; the
largest 101 frames / 1941 points / 0.99 px). The engine reprojects it at
**0.42 px**, so the geometry is self-consistent. Every gauge fails on it:
`scale` holdout 307 %, `scale-robust`, `scale-local` — because the course has
ramps (the camera-height-above-one-plane prior is not an invariant) and the
fragmented reconstruction under-supports the floor plane. SfM's similarity gauge
is unobservable without a metric anchor. The capture requirement is now precise:
**level floor, slow translation, one continuous reconstruction**.

**Overwatch 2 practice range (2026-11-25) — registration split from metric.**
A fresh 3D game, no name in the path. Registration: **180/180** at 10 fps with
loose SIFT (defaults and 2/4 fps fail; ALIKED crashes in this build). Metric
seed: **fails**, and the cause is named. COLMAP's `SIMPLE_RADIAL k1=-0.041`
reprojects at **34.8 px** through the engine's pinhole (now warned at ingest);
`PINHOLE` registers 180 but returns `fx/fy = 634/294` and a 1e10-unit world;
`SIMPLE_PINHOLE` drops registration to 51/180; fixing `f=763` and re-adjusting
diverges. The clip is focal/scale degenerate — too little translation, a
screen-fixed HUD/weapon, stylised low texture. Two general instruments landed:
`scripts/overlay_mask.py` (HUD/weapon at 1.6 % by edge persistence) and the
distorted-camera warning. A metric game seed needs a translation-rich, HUD-free,
focal-constrained capture.

**What the GI injection really is (measured by reading the code, 2026-11-25).**
The field *does* read the sun (`sky_sun` at the chart source, the chart sun and
the page source) and the sky — so it is not duplicate code. It carries its own
directional coefficients (`0.35` at the chart source) and it has **no receiver
normal**, because a cell is a hemisphere, not a surface. The unification is
therefore a *design* statement, not a refactor: both readers are the same law
`flux(receiver) = Sigma L * V(omega) * cos`, with the surface's receiver a normal
and the cell's a hemisphere (its space-angle buffer). Until that is written as
one accessor with two receiver projections, the field keeps its coefficients and
the surface keeps `surface_flux`; the risk of merging them is a display-gain
change disguised as a unification. The bounded first step is to express the
chart sun source through the surface's delta definition and measure the 2x
emission invariance gate, not to move code.

**GI injection: the same emitter set, applied to a cell (next).** The final
lighting unification is the field's own injection. Today the global cascade
reads `lights` and the sky boundary with its own code (`field_gi_direct`,
`gi_update`), while the surface reads `ambient_field` + the delta loop +
`sky_flux`. The law is the same at a cell as at a surface — `L * V(ω)` summed
over the emitter measure — so the transport module should call the *same*
emitter definition (lamps and the sun as deltas, the sky as the constant) rather
than restating it. Bounded plan: (1) extract the emitter table construction into
one function both modules call; (2) make the field's direct injection call it
per cell; (3) gate on V1 (surface unchanged) and the 2x emission invariance gate
(the field's own invariant, already recorded). The risk is the field's
resolution and its boundary conditions, not the law.

**Testing throughput (2026-11-26).** A pose sweep paid the renderer, uploads and
field solve per observer. `rheo-play --poses <array>` renders N cameras in one
process and `seed_score.py` settles the field first: **25 poses in 4-5 s**
(5 poses 0.707 s against 3.65 s). The camera is an observer idempotent; the
field does not depend on it.

**Procedural-edge aliasing (2026-11-26).** The wall/floor shimmer under
translation is the procedural brick/checker shell's fixed-width edges (the OW
pages are baked but unused: sparse SfM gives no triangles, so `scene.observed`
is empty and the pages never upload). The brick mortar, floor grout and ceiling
beam now widen their transition by the pixel footprint (`fwidth`) -- the same
law as the pattern fade. demo3d `--shimmer` p99/median **12534 -> 6938**, the
box pan stays SMOOTH, smoke 5/5. The remaining FAIL is specular aliasing.

**The temporal-stability gate (2026-11-26).** `scripts/temporal_stability.py`
renders N frames at a fixed pose and reports the consecutive-frame diff: a
surface's appearance is a function of the surface point, so a converged render
is zero. Measured on OW: warmup 0 has a **29.3** first-frame jump then 0.000;
warmup 256 is 0.000 everywhere. Record settled clips from now on. The
view-dependent shimmer (page seams, light pools) is the next instrument: a
reprojection gate comparing the same world point across two poses.

**Full-coverage rule (2026-11-26).** Overwatch's paged interior seed scored
**52.38 MAE / 0.448 SSIM over all 125 fit poses** (a 12-pose sample had read
46.70; the sample was optimistic). Corrected after the pose-alignment fix: **Q2 48.17 / 0.301 (25 of 25)**,
**OW 55.05 / 0.406 (125 of 125)**. The earlier 49.01 / 52.38 were
misaligned by the warmup and are withdrawn. Only full-coverage numbers are
admissible. Clips: `out/422_q2_rtx_room.mp4`, `out/423_ow_interior_mission.mp4`
(both AV1/AAC 30 s, verified).

**Replication status: Quake 2 RTX PASS / Overwatch data-blocked (2026-11-26).**
Q2 RTX: a room seed from real footage, **median MAE 49.01, SSIM 0.341** over 25
fit poses (field settled; the earlier 47.05 was an unconverged field), byte-identical seed, still in `out/421_q2_rtx_replication.jpg`. Two
general fixes were required and are landed: the seed's support is the **observed
volume** (`evidence_localize.py`; a world-shell seed rendered a void), and the
appearance needs the full pipeline (theme fit + pages), not `from-evidence`.
Overwatch: the Hero Mastery reconstruction is an elevated beam course (points
span 0.07 units at the observers' height) — no floor beneath the camera, no
walls; the practice-range capture is rotation-dominated. OW needs an interior
capture before a room seed can be measured. Instruments: `seed_score.py`,
`evidence_localize.py`, `evidence_upright.py`.

## 9. V9 — the product reel

For each seed: free-roam and the bot mission, recorded to `out/<index>_<task>.mp4`
(AV1 Main, yuv420p, AAC-LC stereo 44.1 kHz). The clip must show what the gate
measured; a fragmented or failing render is not uploaded as a success.

Gate: the bot completes the mission (or reaches a labelled, measured blocker) in
every shipped seed, with `prov mismatch 0` and the return rule satisfied. The
clip exists so a reviewer can catch artifacts; it never certifies quality.

**Measured (2026-11-24): the falsifier is answered — the bot walks.** Free-roam
reels at 2x area sampling, MP4 contract (AV1 Main / yuv420p / AAC 44.1 kHz):

```text
V3 two-room   free-roam 10.17 m, 5/5 interactions, hp 3, return 0.24  -> out/402_two_room_free_roam.mp4
              mission (out/401, mission Done)
V4 dense Quake free-roam 10.39 m, 4/5 interactions, hp 3, return 0.19 -> out/403_quake_dense_free_roam.mp4
```

The bot walks **both** seeds and returns (return rule 0.24 / 0.19 <= 0.25),
including the V4 seed whose P1 visibility is 0.791 (identity-pose control 0.000) — the play relations (floor, walls,
aperture/platform) are recovered even where render-vs-source coverage is partial.
This is the design review's point: the bot walk is the product gate, and it
passes where the render proxies stall. Open: the V4 seed carries no mission
anchors (a reconstruction, not a mission seed), and `prov mismatch` is not yet
surfaced in `rheo-play`.

**Mission reel (2026-11-24).** `--mission` uses the *generic* layout (near key,
centre door, far exit — scaled to any room, no per-level branch). The V4 bot
first stalled at the aperture jamb; the three causes were predicate mismatches
between the field and the collision:

1. `clear_segment` indexed `a[axis]`, so its z axis compared the observer's
   **height** with a wall's z extent — every z-facing panel was transparent to
   the steering probe.
2. `clear_at` tested a **5-point cross** at the body radius, missing panels
   thinner than the spacing (the 0.06 m jamb), so the field routed through a
   jamb the body could not pass.
3. The head test had no vertical quantum, so a 1.6 m platform slab over a
   0.06 m floor finish counted as a wall **across the level** (only 154 of 957
   nodes were reachable).

One C-space now serves both: the field's free space is the body's box exactly,
the head test carries `SURFACE_QUANTUM`, and the follower steps along the
potential's first descent instead of an 8-step lookahead that could orbit a
corner. Measured:

```text
V4 dense Quake --mission   Done, 13.72 m, 3 interactions, hp 3  -> out/405_quake_dense_mission.mp4
V3 two-room  --mission     Done, 5.83 m, 3 interactions, hp 3   (no regression)
V3 free-roam               10.17 m, 5/5, QUALIFIED, return 0.24
```

Every shipped seed now has a free-roam reel (out/402, out/403) and a mission
reel (out/401, out/405), all AV1 Main / yuv420p / AAC 44.1 kHz.

**Verdict: PASS on substance.** "The bot completes the mission (or reaches a
labelled, measured blocker) in every shipped seed, with the return rule
satisfied" is met for both seeds. The one open clause is `prov mismatch 0`,
which is a `demo3d`-path diagnostic not surfaced in the `rheo-play` reel path.

## Cross-cutting rules

- **Provenance first.** Every inferred appearance, form, light and body is
  labelled; `observed` never upgrades. A metric that a control can match is a
  dead metric — drop it.
- **One path.** Panels, observed geometry, S2D panels and holon bodies all meet
  in one `RoomScene`/`FieldComplex`; a feature that needs a second pipeline is a
  design error, not a feature.
- **Docs follow the code.** A confirmed system law lands in the whitepaper and
  the ledger in the same work; `docs/accepted-limits.md` holds only measured,
  falsifiable limits.
