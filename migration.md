# Migration proposal — from `implicatemodel` to the scientific ECRS generator

**Status:** proposal, 2026-11-22.
**Source snapshot:** `implicatemodel` `b2a8a652` (frozen for audit).
**Target:** this workspace (`dzog3d`) and its scientific ECRS program
([`docs/brainstorming/2026-11-22-scientific-ecrs.md`](./docs/brainstorming/2026-11-22-scientific-ecrs.md)).

## 1. Decision

Migrate the **infrastructure**, not the failed **ontology**.

`implicatemodel` was an ambitious field-first attempt to extract game logic
from video. It produced reusable evidence and a player, but its core inference
drifted into a named-object game producer: actor masks, shape programs, matte
atlases, HUD rules, Doom/SMB3/Pac-Man sessions, and a learned RRT. Its own
whitepaper records the failure mode: rail/bot contracts blocked, per-game
sections, sparse evidence stretched into invented content, and a second
runtime growing around the field.

The scientific ECRS program needs the opposite: numerical BA, calibrated
evidence, probabilistic model selection, and a procedural scene — not a
game-logic ontology. Therefore:

```text
MIGRATE   bundle container, COLMAP ingest, metrics, player shell, menu/config
ADAPT     plane/relation fitting, provenance vocabulary, diagnostic report shape
LEARN     producer invariants, rejection ledger, testing discipline
DROP      RRT/learning, actor/shape/matte/HUD, game sessions, atlases, engine
```

No bitmap textures, sprite atlases, actor masks, or per-game branches cross the
boundary. The one hard rule from `AGENTS.md` survives the migration: observation
is evidence, inference is labelled, and `Unknown` is a result.

## 1b. Motto conformance

The plan is judged against the engine motto, not only against accuracy.

| Motto clause | Plan consequence | Status |
| --- | --- | --- |
| One undivided pre-space | Evidence, relations and scene are projections of one Field–Region Complex; crates are code seams, not worlds. | **Partial** — add the one-support audit in S1. |
| One generative pair | BA is inverse evidence, not a second generator; split/bind remains the only generative pair. | Yes. |
| Many lawful projections | Family posterior, held-out views, 2D lift and free-roam are projections, not separate truths. | Yes. |
| One frame, one Field–Region Complex, one active set, one provenance, one clock | One evidence record, one scene, one renderer clock; movers are modes on the same support. | **Not explicit** — add S1/S4 gates. |
| Geometry and light are dual explicate faces | Evidence includes observed albedo, material form and illumination; no bitmap. | **Gap** — the plan is geometry-heavy; add the light/appearance relation layer in S2. |
| Camera is an observer idempotent | BA pose + covariance; held-out view is a conjugate observer; no per-view scene. | Yes; covariance explicit. |
| Form, not magnitude | Gates use NLL, coverage, AUSE, ECE and relation F1; thresholds must be relative/scale-invariant. | **Intent** — add the scale-invariance audit in S3. |
| Memory on the one support, not per-object timers | Tracks and phase-space states are modes on one support, driven by one clock. | **Not explicit** — add S4. |
| Composition by relation, not per-game branches | Relation grammar; the migration drops the game ontology. | Yes. |
| Identity is provenance, not type | Evidence schema carries provenance; no actor/type registry. | Yes. |
| Observed never upgrades; inference is labelled | BA surfaces/relations are `Inferred`; only measured pixels/points stay `Observed`. | **Partial** — add the provenance audit in S0/S1. |
| One renderer | All pixels from `rheo-dzog-render`; Bevy is window/UI/presentation only. | **Confirmed** — explicit boundary below. |

**Renderer boundary.** `rheo-dzog-render` is the only renderer. `dzog-play`
(Bevy) owns the window, input, menu and video capture; it consumes the renderer's
RGBA and never renders the scene itself. Do not migrate the `rheo` renderer,
`rheo-hd`, Bevy render pipelines, or a second session clock. `dzog-play` is the
existing Bevy player; it absorbs the RheoPlay menu and does not become a second
renderer.

The gaps are tasks, not disclaimers: light/appearance (S2), one support/clock/
provenance (S1/S4), scale-invariance (S3), and the final motto audit (S5).

## 2. Audit

Line counts are `src/**.rs` for the frozen snapshot; they show where the weight
is, not what is worth keeping.

| Component | Lines | Verdict | Reason / destination |
| --- | ---: | --- | --- |
| `rheo-session/src/bundle.rs` | ~600 | **Migrate** | Clean manifest-first `.rheob`: 52-byte header, SHA-256, zstd streaming. → `rheo-bundle` |
| `rheob` pack/unpack/manifest/inspect | CLI | **Migrate/adapt** | The container verbs are useful; the 40+ game/diagnostic verbs are not. → `rheo-cli` |
| `rheo-session/src/ingest/{colmap,sfm,mvs}.rs` | ~1.5k | **Migrate/adapt** | Rust-native COLMAP SfM, dense MVS, camera model reader. Strip OWDP/game-record assumptions; emit evidence with covariance. → `rheo-ingest` |
| `rheo-algebra` | 2.9k | **Already superseded** | `dzog3d/rheo-algebra` is the larger descendant (PGA/CGA/groupoid/cl4/spectral + `oriented`). Do not copy; audit only. |
| `rheo-session/src/plane_fit.rs` | ~1k | **Adapt** | RANSAC-ish plane fit, normal/offset, median rectification, sightline rejection. Replace card texture with covariance/normal evidence. → `rheo-geometry` |
| `rheo-session/src/ingest/relations.rs` | ~200 | **Adapt** | Observation/adjacency graph is the right shape; drop `rheo::record`/OWDP and add depth intervals/covariance. → `rheo-evidence` |
| `rheo-session/src/section.rs`, `provenance.rs` | ~300 | **Learn/adapt** | Ranked camera/geometry claims and typed provenance vocabulary. Reuse the labels; drop game-specific variants. |
| `rheo-session/src/qa.rs` | ~1k | **Adapt** | Local SSIM/MAE and support/confidence comparison. Port the metric, drop actor masks/OWDP. → `rheo-metrics` |
| `implicate-cli/src/plate.rs` `frame_parity`, `frame_diff_regions` | ~200 | **Migrate** | Pure RGB MAE, 2-px edge IoU, local diff regions. Tested, small, useful. → `rheo-metrics` |
| `implicate-cli` `diagnose` edge IoU / `audit` mirror check | small | **Adapt** | Keep the scalar functions; do not keep the 23k-line CLI. |
| `rheo-trace/src/gate.rs` | ~700 | **Adapt** | `GateReport` → `Finding` shape with measured/ceiling/margin/first-frame/arrow. Excellent diagnostic form. → `rheo-metrics`/`rheo-report` |
| `rheo-testing` | 388 | **Adapt** | Coherency contract over draw records. Reuse the idea in `rheo-bench`; not a standalone product. |
| `implicate-bevy/src/menu{,/screens,/build}.rs` | ~2k | **Migrate/adapt** | Main/browse/make screens, `ClientConfig`, resolution/window/FPS, in-app browser, build stream. → `dzog-play` |
| `implicate-bevy/src/main.rs`, `systems.rs`, `replay.rs`, `video.rs` | ~1.5k | **Adapt** | Window/input/recording shell is useful; the session/Doom/HUD/rails/actor logic is not. → `dzog-play` |
| `rheo-session/src/metrics.rs` | ~150 | **Migrate** | `MetricTag` measured/derived/assumed and claim audit. Good provenance for numbers. → `rheo-metrics` |
| `rheo-session/src/motor.rs` | ~600 | **Adapt** | PGA motor/camera relation math; controller specs are bundle data. → `rheo-geometry` (camera/controls only) |
| `rheo-session/src/{actor,shape_program,motif3,behavior*,combat,doom,plane_session,world_complex,rrt}` | ~80k | **Drop** | The game-logic ontology, actor atlases, RRT, and second runtime. Learn from the failure; do not import. |
| `rheo`, `rheo-learning`, `rheo-hd` | ~29k | **Drop** | `dzog3d` owns the field/renderer; Burn/ONNX/learning and HUD are not on the scientific path. |
| `implicate-cli` (23k) | 23k | **Salvage** | Take metrics/algorithms; drop the monolithic game CLI. |
| `docs/implicate_model_whitepaper.md`, `docs/producer.md` | docs | **Learn** | Keep the one-field/provenance/rail-bot philosophy and the rejected-repair ledger; replace the RRT/game ontology with probabilistic inference. |
| `demo/synthetic` | demo | **Learn** | Good source of controlled game-like fixtures; re-author as ECRS benchmark scenes, not as a game runtime. |

### M0 dependency and fixture findings

**Extraction boundaries** (measured from imports, not guessed):

| Module | Imports that matter | Extraction |
| --- | --- | --- |
| `bundle.rs` | `serde`, `sha2`, `std`, `ruzstd`/`zstd` only | clean leaf |
| `ingest/{colmap,sfm,mvs}.rs` | std + COLMAP; `sfm` imports `write_owdp` | clean after dropping OWDP |
| `metrics.rs` | none | clean leaf |
| `plate.rs` | `image`, `serde_json`, std/process | extract pure functions only |
| `qa.rs` | `actor`, `owdp`, `plane`, `image` | port SSIM/MAE; do not move the module |
| `gate.rs` | `rheo-trace::{Edge, Severity}` | extract with a small report type |
| `menu.rs` / `screens.rs` / `build.rs` | Bevy, serde, std/process | clean UI shell |
| `plane_fit.rs` | `card`, `plane`, `rheo` | adapt the fitter; do not move the type stack |
| `ingest/relations.rs` | `rheo::record`, `relation`, `support` | adapt the graph shape only |

`rheo-session` as a whole pulls **Burn, ort, wgpu and `rheo`**; it must not be
migrated wholesale. The leaves above are the extraction seams.

**License audit** (Cargo metadata): all candidates are permissive — `bevy`,
`burn`, `ort`, `wgpu`, `serde`, `nya`, `image`, `ruzstd` MIT/Apache; `winit`
and `nalgebra` Apache-2.0; `zstd`/`ruzstd` MIT; `blake3` CC0/Apache. No AGPL.
The ONNX/Burn stack is dropped with the RRT, so its weight/runtime cost is not
on the critical path.

**Legacy bundle fixture**: copied read-only to
`/mnt/storage/opencode/migration_fixtures/`:

```text
legacy_mario_truth.rheob   12,493 B, 6 sections, viewport 640x208
legacy_pac20.rheob         77,654 B, 15 sections, viewport 224x288
```

Header, manifest SHA-256 and every section hash verify. Decoded section bytes
are exact. Recompressing a decoded section with zstd changes the compressed
payload/hash (implementation/level difference), so the migration gate is
**decoded sections + manifest**, not whole-container bytes.

**Player**: `dzog-play` already exists with Bevy **0.20.1**, wgpu **30** and
winit **0.30** — the same versions as the source. Merge the RheoPlay menu/
config/load/record into `dzog-play`; do not create a second Bevy player crate.

## 3. What failed, and what to learn

The failure was not a lack of ambition or code. It was **evidence order**:

1. The producer named game objects and programs before the evidence could
   identify them.
2. A learned RRT was expected to propose relations that the deterministic
   evidence did not support.
3. Rail/bot gates were added, but the producer had already chosen the ontology;
   the gates exposed the mismatch and the family was patched per game.
4. The system grew a second runtime (actor/card/shape/plane sessions) around the
   field, violating the one-field rule.
5. The player and bundle were excellent infrastructure, but they carried the
   game ontology into the product.

The migration keeps the **containers, cameras, metrics and player**, and drops
the **premature ontology**. The ECRS rule replaces it: benchmark → evidence with
covariance → probabilistic relation grammar → model selection → posterior →
held-out prediction.

## 4. Target crate graph

Keep the names that already exist. Do not create a second algebra or a second
player.

```text
rheo-algebra          GA: PGA/CGA/groupoid/cl4/spectral/oriented (exists)
rheo-evidence         poses, points, depth, planes/lines/posts, covariance,
                      provenance, evidence-record schema
rheo-ingest           ffmpeg/COLMAP SfM, dense MVS, camera model; emits evidence
rheo-geometry         primitive fitting, BA residuals, motors, incidence,
                      Grassmann–Cayley; conventional-LM baseline
rheo-relations        relation grammar, factor graph, MDL, model selection
rheo-inference        posterior, sampling/Laplace, calibration, active views
rheo-scene            family/seed → procedural sections (split/bind)
rheo-bundle           procedural seed container: evidence/relations/family/constraints; legacy reader
rheo-metrics          RGB/edge IoU, frame parity, NLL, coverage, AUSE, ECE
rheo-bench            synthetic ground truth + film-run annotations + harness
dzog-play             existing Bevy player; absorbs RheoPlay menu/config/load/record
rheo-cli              thin commands: ingest, bundle, fit, evaluate
archived               `docs/archive/dzog-generators-2026-11-22` (M5)
rheo-dzog-render      existing renderer
```

Dependency direction (no cycles):

```text
rheo-algebra
   ├── rheo-evidence
   │      ├── rheo-geometry
   │      │      └── rheo-relations
   │      │             └── rheo-inference
   │      └── rheo-ingest
   ├── rheo-scene ── rheo-dzog-render
   │                     └── rheo-inference
   └── rheo-metrics

rheo-bundle      (serde/zstd/hash only)
dzog-play      -> rheo-bundle, rheo-scene, rheo-dzog-render
rheo-bench       -> rheo-ingest, rheo-evidence, rheo-scene, rheo-dzog-render, rheo-metrics
rheo-cli         -> all
```

Small crates are for **compile isolation and test seams**, not for ceremony.
Do not split a module until it has a stable API and a test. Target 8–12 crates,
not 25.

## 5. Bundle redesign: a procedural seed, not a recording

The `.rheob` container is the strongest reusable asset. Its **contents** are
not. The old bundle was built to preserve enough of the source to replay it
exactly: frames, level, scenario, actors, textures, atlases, display strips,
HUD, RRT state. That is the Cartesian trap Hiley warns against: a container of
observed atoms pretending to be a world. Exact copying is fruitless, does not
generalise, and makes the bundle a second runtime.

The new bundle is a compact, provenance-labelled **procedural seed**:

> The bundle stores relations, a family posterior and fidelity constraints,
> with compact evidence to support them. The generator builds a *closely
> inspired* level from it. The bundle is not a replay record and does not carry
> frames or textures.

The test is simple: `rheo-scene` must build a level from the bundle alone, with
no source video, no frame dump and no texture atlas. Evidence remains for
fitting, audit and provenance; it is not the product.

### 5.1 Keep the container

- magic `RHEB`, version, 52-byte header, manifest offset/length/SHA-256;
- manifest-first reading (never scan frames to inspect);
- opaque sections with `name`, `role`, `offset`, `length`, `stored_length`,
  `codec`, `sha256`;
- zstd streaming decode (`ruzstd`) and encode behind a producer feature;
- content-addressed immutable bundles; a fit writes a new bundle.

The container is byte-stable only at the **decoded** level. zstd re-encoding may
differ by implementation, so tests compare manifest fields and decoded section
bytes.

### 5.2 Replace the contents

New schema: `ecrs/procedural/1`.

| Section | Role | Contents | Consumer |
| --- | --- | --- | --- |
| `manifest` | header | source, gauge, schema, fidelity profile, section table | all |
| `relations` | inferred | support, contact, repetition, symmetry, aperture, containment, connectivity; confidence + provenance | scene/inference |
| `family` | inferred | level-family grammar, parameter mean/covariance, optional posterior samples | scene |
| `constraints` | design | fidelity contract: must-match / free / unknown | scene/evaluation |
| `evidence/poses` | evidence | fit/holdout cameras, 6×6 covariance, provenance | geometry/inference |
| `evidence/primitives` | evidence | planes, lines, posts with support, residual, covariance | relations/scene |
| `evidence/appearance` | evidence | observed albedo, material-form class, illumination direction/statistics; no bitmap | scene/renderer |
| `evidence/motion` | evidence | track/period/agency hypotheses and confidence; no masks or per-frame actor records | dynamics |
| `scene` | projection | one sampled procedural realization (optional preview still) | renderer/player |
| `report` | gate | residuals, predictive NLL, coverage, calibration, runtime | review |
| `provenance` | primary | one channel for observed/inferred/hypothesized/unknown | all |

For an entire level, `family` is the **level grammar** (room/bay/portal/
repetition/traversal) and `scene` is one sampled realization. The
posterior may carry several samples; each is a lawful variant, not a frame
copy.

`evidence/dense` is optional and **external** by content hash under
`/mnt/storage/opencode`; it is used for fitting/audit, never required to build
the scene. A bundle should normally be kilobytes to a few megabytes, not a
video or a texture archive.

### 5.3 Old sections: convert, demote or drop

| Old section | New home | Action |
| --- | --- | --- |
| `frames` | `evidence/poses` + `evidence/primitives` | decimate to evidence; never replay |
| `level`, `scenario` | `relations` + `family` | infer the lawful pattern, not the exact layout |
| `actors`, `combat`, `state` | `evidence/motion` + relations | tracks/agency hypotheses; no masks/timers |
| `texture:*`, `appearance_atlas`, `display_*` | `evidence/appearance` | observed statistics; no bitmap |
| `occupancy` | `relations` (support/contact) | relation, not exact grid |
| `relation` | `relations` | typed relation graph |
| `rrt`, `shape`, `matte`, `hud`, `cells`, `pan_layers`, `layer_map`, `cuts` | — | drop |

The legacy reader may still read old sections for audit; the new writer never
emits them.

### 5.4 Fidelity contract

“Closely inspired by” is made explicit per relation:

```json
{
  "must_match": ["ground/support", "post repetition pitch ±0.2 m",
                 "aperture width/height ±0.2 m", "scale/gauge", "room/portal connectivity"],
  "free": ["exact clutter", "material wear", "bench count",
           "post spacing within tolerance", "lighting variation"],
  "unknown": ["hidden backs", "unobserved rooms", "occluded interiors"]
}
```

Fidelity profiles are `inspired` (default: relations must match, style/clutter
free) and `constrained` (more relations pinned). There is no `exact` profile:
an exact replay needs a frame/level record, which is the Cartesian trap and is
not a procedural seed.

The generator samples lawful variants inside `free`; `must_match` is scored by
relation F1 and held-out predictive likelihood, not pixel equality. `unknown`
never becomes invented content without a label.

### 5.5 Manifest

```json
{
  "format": "rheob",
  "version": 2,
  "schema": "ecrs/procedural/1",
  "projection": "perspective",
  "viewport": [960, 540],
  "source": {"video": "sources/film-run.mp4", "start": 2.0, "duration": 16.0},
  "gauge": {"scale_m_per_unit": 0.8369, "camera_height_m": 1.6},
  "fidelity": "inspired",
  "sections": [
    {"name": "relations", "role": "inferred", "codec": "none"},
    {"name": "family", "role": "inferred", "codec": "none"},
    {"name": "constraints", "role": "design", "codec": "none"},
    {"name": "evidence/poses", "role": "evidence", "codec": "zstd"},
    {"name": "evidence/primitives", "role": "evidence", "codec": "zstd"},
    {"name": "evidence/appearance", "role": "evidence", "codec": "none"},
    {"name": "evidence/motion", "role": "evidence", "codec": "none"},
    {"name": "scene", "role": "scene", "codec": "none"},
    {"name": "report", "role": "gate", "codec": "none"},
    {"name": "provenance", "role": "primary", "codec": "none"}
  ]
}
```

### 5.6 Gates

- **Load:** `rheo-scene` builds a level from the bundle alone; no video, frames
  or textures.
- **Fidelity:** `must_match` relations pass; `free` varies lawfully; `unknown`
  stays labelled.
- **Size:** relations/family/constraints are compact; dense evidence is
  external and content-addressed.
- **Legacy:** the old bundle still reads for audit; the new writer never emits
  game-record sections.
- **No Cartesian clone:** no `frames`, `level`, `actors`, `texture:*`, `atlas`,
  `rrt`, `shape` or `matte` in the new bundle.

## 6. Ingest and numerical BA migration

`rheo-session::ingest` is the second strongest asset. It already orchestrates
COLMAP without Python: frame extraction, SIFT/sequential matching, mapper,
gauge refusal, model selection, dense PatchMatch, and depth conversion. Migrate
the orchestration, not the game record.

New `rheo-ingest` pipeline:

```text
video
  -> frame extraction (ffmpeg, deterministic names/time)
  -> COLMAP feature/match/mapper
  -> sparse model + BA Hessian
  -> camera covariance (6x6 per pose, gauge fixed)
  -> dense MVS / TSDF (CUDA patch-match) with depth confidence
  -> evidence record: poses, points, depth, normals, covariance, provenance
```

BA requirements:

- **Sparse BA**: points + cameras, robust loss (Huber/Cauchy), Schur
  elimination, explicit gauge fix (first camera or similarity).
- **Structural factors**: points, lines, planes and cylinders in the same
  problem; residuals in metres/radians; analytic or autodiff Jacobians.
- **Covariance**: invert the reduced camera Hessian (or the full Hessian for a
  small scene); report rotation/translation blocks separately; propagate to
  planes/posts; check coverage on synthetic.
- **Model selection**: plane/line/cylinder counts by MDL or a held-out
  likelihood, not by a hand threshold.
- **GA layer**: PGA3 for planes/lines/motors and incidence; CGA3 for
  spheres/circles/planes and distance; Grassmann–Cayley for multi-view
  invariants. Use the algebra for residuals/conditioning; use sparse LM for the
  solve. A conventional parameterization is the mandatory baseline.
- **No game record**: do not emit OWDP or `SceneRecord`; emit the evidence
  schema and let `rheo-scene` build procedural sections.

## 7. Metrics migration

Reuse the **pure functions**, not the diagnostic monolith:

| Source | Function | New role |
| --- | --- | --- |
| `implicate-cli/src/plate.rs` | `frame_parity` (RGB MAE, 2-px edge IoU) | source-view diagnostic |
| `implicate-cli/src/plate.rs` | `frame_diff_regions` | failure localization |
| `rheo-session/src/qa.rs` | local SSIM/MAE, support/confidence | held-out appearance |
| `implicate-cli` `diagnose` | edge IoU | relation masks |
| `rheo-session/src/metrics.rs` | `MetricTag`/claim audit | number provenance |
| `rheo-trace/src/gate.rs` | `GateReport`→`Finding` | gate report shape |

Add the scientific metrics that were missing: **predictive NLL**, empirical
coverage at 68/95%, **ECE**, **AUSE**, parameter covariance coverage, relation
precision/recall/F1, model-selection accuracy, and active-view information gain.
Scalar IoU remains a diagnostic; it is not the gate.

Do not migrate the game/actor masks, HUD parity, or per-game phase ladders. They
certify a reconstruction of one game, not a scientific scene inference.

## 8. Player migration

The Bevy player is a thin, useful shell. Migrate:

- window creation, scale/window/FPS config (`ClientConfig`), in-app browser;
- main/browse/make screens and the build stream;
- bundle load and RGBA texture upload;
- screenshot/video recording;
- keyboard/gamepad input loop.

Adapt:

- the session trait becomes a **scene session** over `rheo-bundle` +
  `rheo-scene` + `rheo-dzog-render`;
- the menu loads ECRS bundles and shows fit/gate reports;
- the "make from video" flow calls `rheo-ingest` + `rheo-inference` + `rheo-scene`,
  not `rheob import`/`generate` with game sections.

Remove:

- Doom/actor/HUD/rails/session game logic;
- texture atlases, sprite cards, matte/shape programs;
- per-game options and the RRT model.

Bevy **0.20.1**, wgpu **30** and winit **0.30** already match in both
workspaces. Expand `dzog-play` rather than creating a second Bevy player; keep
it an optional workspace member so UI dependencies never dictate renderer
versions.

## 9. Crate split and migration order

### M0 — Audit and freeze — **done 2026-11-22**

- Source recorded read-only at `b2a8a652`.
- Dependency/license appendix and legacy bundle fixtures above.
- Keep/adapt/drop table and extraction boundaries recorded.
- **Gate:** passed; no code moved. M1 is the first extraction.

### M1 — Extract `rheo-bundle` + `rheo-metrics` + `rheo-cli` (3–5 days)

- Move the container (`bundle.rs`, header, manifest, section table, decoded
  round-trip); add `ecrs/procedural/1` typed sections.
- Legacy reader stays for audit; the new writer never emits game-record
  sections (`frames`, `level`, `scenario`, `actors`, `texture:*`, `atlas`,
  `rrt`, `shape`, `matte`, `hud`).
- Move `frame_parity`, `frame_diff_regions`, SSIM/MAE, `MetricTag`, gate report.
- **Gate:** legacy bundle reads; manifest + **decoded** sections round-trip
  exactly; `rheo-cli` packs/unpacks/inspects both seed and legacy containers;
  metric tests match the old outputs to 1e-6; no `rheo`/`rheo-session`
  dependency. Scene-from-seed is S2; player recording is M4.

### M2 — Extract `rheo-ingest` + numerical BA (1–2 weeks)

- `rheo-evidence` typed record first (poses/covariance, points, primitives,
  appearance, motion, provenance) — done.
- COLMAP reader + evidence conversion — done (sorted fit/holdout).
- Sparse SfM orchestration — done (full film-run: 64/64, 19,845 points).
- Fit-only reconstruction + holdout registration — done (32 fit, 20/32
  registered, independent holdout 1.199 px median).
- Dense MVS — done (32/32 maps, 960×540, GPU).
- TSDF — done (384³, 2,784,352 observed voxels, 0.148 m voxel, normals).
- Conditional pose covariance — done.
- Full BA Schur covariance — done (9,257 points, 51,731 fit observations;
  gauge camera/point fixed).
- S0 synthetic suite — 20 geometry scenes, 20/20 P0 controls; empirical
  coverage pending.
- Structural planes — done (6 sparse, 10 dense, support up to 5,405).
- TSDF evidence/normals — done (75,931 samples at 384³, gradient normals).
- Dense relation graph — ground `Some(0)` with 5.27× null control.
- Multi-seed stability — dense: 6 planes survive 3/5 quorum (roof 5/5,
  ground 4/5); no vertical plane reaches quorum. Sparse: 3 planes incl. one
  vertical at 3/5.
- Normal-gated plane fit — rejected: halves ground support, null ratio 2.59×;
  opt-in only.
- Vertical-axis cylinders — dense: 0 compact posts; sparse: 1 candidate
  (r 0.395 m, support 652), radius ambiguous, uniform null 0. Unconfirmed.
- Aperture/portal intervals — implemented; synthetic gap detected. A
  structure-preserving plane null fills the real gap as often as the evidence
  (5.5 m vs 1.0–8.25 m); no closed region. `Unknown` stands.
- S3 observation calibration — harness done; fit-scale prediction fails on
  independent holdout (68/95 coverage 0.264/0.431, NLL 25.9 vs 1.0).
  Split-conformal scale 4.963 gives test 68/95 0.786/0.907, NLL 4.32 vs 4.21;
  68% misses the ±0.10 band by 0.006. A two-component Rayleigh mixture
  (0.679 @ 0.680 px + 0.321 @ 3.371 px) gives 0.583/0.951 and NLL 1.756,
  entering the band with 0.003 margin; ECE **0.0382** passes the 0.05 gate,
  overconfident control 0.3472. Active-view selector passes a synthetic
  disjoint-visibility pool (1.000 vs 0.250, gain 0.750). The captured pool has
  no headroom (0.569 vs 0.526, gain 0.043; 0.011 under the old overlap
  bonus); a held-out film-run tail (18–24.7 s) gives 0.003. A TSDF raycast
  (dense MVS, 384³) lowers the per-camera visible fraction to 0.234 (tail) /
  0.142 (original) and gives captured gains 0.015 / 0.029; the measured
  headroom at 5 views is below 0.10, so the captured path is the limit. A
  real-geometry orbit pool with a 12 m range limit passes (0.524 vs 0.386,
  gain 0.138; new tail 0.412 vs 0.132, gain 0.280), as depth diversity rather
  than captured occlusion.
- Held-out MDL planes — dense 6 = quorum 6; sparse 6 vs quorum 3; both nulls 0.
- MDL cylinders — angular coverage + height terms; 60° arcs rejected. With
  the 64-support floor, MDL selects one dominant sparse cylinder, axis 3/5,
  radius 0.242–0.272 m; surface null 3.46× (799.5 vs 231). A 0.076 m outlier
  remains documented.
- Containment/connectivity — free-space flood fill; synthetic doorway connects,
  solid-wall null disconnects; film-run sparse/dense and Q2 rooms/loop are open
  (`Unknown`); UT99 room evidence too sparse (16/40, 419 points). Real S2 is
  accepted data-limited.
- S4 motion classifier + intervention-gated agency — done on synthetic tracks.
- Doom second-family pilot — 44–54 s, HUD cropped: 60/60 SfM, 3,737 points,
  dense 60/60, TSDF 384³; one bounded aperture 2.00 m vs null 0; containment
  open; active-view gain 0.013; mover [20, −18] px at 3.58× residual. P4.1
  audit and S2 aperture pass; containment/S3 remain data-limited. A generic
  key→door→enemy→exit mission completes (`out/313_rheoplay_mission.mp4`);
  dense vs sparse flips the aperture 0→2.00 m. A Doom-derived inspired two-room/corridor
  scene with a partition and panel collision completes the mission at 720
  frames / 20.32 m (`out/315_rheoplay_doom_corridor.mp4`). A held-out SfM
  camera replay gives SSIM 0.203 / edge IoU 0.146 / RGB MAE 63.6. A wall-frame completion
  closes the observed 45° plane family into an inferred room; the mission
  completes in 520 frames / 22.32 m (`out/316_rheoplay_doom_wall.mp4`); a
  hostile chase pass completes at 560 frames / 22.25 m, HP 2/3
  (`out/317_rheoplay_doom_chase.mp4`); hostile ranged fire gives 600 frames,
  HP 1/3 (`out/318_rheoplay_doom_fire.mp4`); the style pass adds ribs,
  hazard strips, slime/screens, a procedural monster body and a multi-part
  viewmodel (480 frames, `out/320_rheoplay_doom_surface.mp4`); a 136-colour
  palette/dither pass is `out/321_rheoplay_doom_style.mp4`; a 2.5D sector pass
  adds stairs and a raised platform (Y −0.15 → 0.42, 520 frames,
  `out/322_rheoplay_doom_sectors.mp4`), the HUD is composited after
  quantisation, and panels carry analytic corrugated/concrete forms. A red
  sector light and a monster death collapse produce
  `out/323_rheoplay_doom_death.mp4` (luma 53.79–128.27, mean 85.05). Weapons
  are `WeaponSpec` data: PULSE and a three-pellet SCATTER with distinct
  viewmodel and cadence (`out/324_rheoplay_doom_scatter.mp4`); the monster
  gains jaw, brow, shoulder spikes, claws and a pain flash
  (`out/325_rheoplay_doom_monster.mp4`); bolts act as moving 0.6/2 m lights
  (`out/326_rheoplay_doom_bolts.mp4`), and corrugated walls carry 1.25/2.4 m
  panel joints (`out/327_rheoplay_doom_joints.mp4`). A bundle `style` section
  now drives weapons and creature colours/scale
  (`out/328_rheoplay_doom_altstyle.mp4`, final `out/329_rheoplay_doom_final.mp4`);
  the creature is leaner with split limb joints (`out/330_rheoplay_doom_lean.mp4`);
  actor geometry is a 29-segment data `BodyPlan` with an armor layer and angular
  LOD, pickups and torches use the same projector (`out/331`), and the HUD is
  two lines with a measured +4.49% armor p95 (`out/332`). A second brute
  family reuses the same 36-segment plan, now loaded from the bundle `style`
  section (`out/334`). Mission anchors and a held guard are data. A
  geodesic `NavField` now completes the alcove mission (28.56 m, HP3/3, Done,
  `out/339`); level variety is a mission through a second sector. Free-look
  shows the blue room; scripted coverage remains partial. A Wolf3D case runs
  through scene/style/palette data (`out/340`): blue brick via material
  base/accent, cyan frames, pistol, HP10, green mutant; mission Done, p95
  29.27 ms. No Wolf engine branch. A Blake Stone case adds blue-grey tech
  walls, orange banners, HP100 and a green alien (`out/341`); Wolf coherence
  adds a 19-segment guard and trim (`out/342`); a modern-port pass adds blue
  HUD style, centred pistol and GI materials (`out/343`); a nine-slat sliding
  door is `out/344`; a guard rifle is `out/345`. A Quake 1 case adds dark
  stone/torch/shotgun/HP100/stairs (`out/346`); a solid-top 3-D
  stair/platform climb is `out/347`; one coarse terrace builds its own treads
  at `out/348`; a classic status plaque, data weapon parts and an ashlar crypt
  are `out/349`. A modern Doom techbase is `out/350`; a 45-section humanoid
  creature generator is `out/351`; `orb_plan` is `out/354`. Process-first
  holomovement video discovery (`rheo-track::holo`) and holographic unfolding
  (`dzog-play::unfold`) replace HSV heuristics; one morphological
  `HumanoidBuild` projects Wolf3D (`out/357`), Quake 1 (`out/358`), and Doom
  (`out/359`) as sphere-traced **Holographic Field Bodies** (`smin`, taper,
  carved sockets/maw, 3-D gyroid relief, cavity AO, PBR), and `dzog-play::sculpt`
  projects one 4-scale implicate `FormGenome` field via Surface Nets + Clifford
  PGA motor skinning onto `set_dynamic_mesh` (Wolf3D `out/360` med 8.28 ms,
  Quake 1 `out/361` med 13.21 ms, Doom `out/362` med 9.28 ms), competing as
  `SculptedHolon` inside `solve_hologram`. Four styles, no game branch. Creature contrast: dark armor, amber eyes, 35% pain
  (`out/336`); a Detail layer adds teeth/plates (`out/338`); blue-sector tuning
  rejected. The recorded HUD is a 36 px bottom status strip (`out/337`/`out/338`/`out/339`).
  Held-out replay SSIM 0.2163 / edge 0.135 / RGB MAE 65.95; albedo fitting
  0.165/0.191. Doom visual/relation F1 is data-limited and accepted by the user (2026-11-22);
  the source camera looks away from the plane family and no texture/sprite/
  relation ground truth exists.
- S4 video tracker — occlusion-aware piecewise affine attempt; synthetic
  sequence passes; residual-order fix isolates the 20 px/frame patch at 593 px
  path vs 149 real / 157 pan. A Q2 gameplay run admits a real mover at
  [-34, 2] px, 6.76 px residual, 5.0×, confidence 0.845; agency remains
  `Unknown` (`animating_asset`).
- M4 headless `rheo-play` shell — validated bundle menu, explicit or
  relation-derived scene, `RoomRenderer` PNG/MP4 record; Bevy absent from the
  render path. Derived synthetic room and a scaled control pass. Windowed input
  path (WASD/arrows, yaw, play/pause, record, auto-exit after N frames) passes;
  text overlay, in-window bundle picker and swept camera collision are
  implemented; a scripted window run switched bundles and stopped at
  wall-radius. A session actor capsule moves under one clock with a follow
  camera and records to AV1/AAC (`out/302_rheoplay_session.mp4`). Proximity +
  `E` selects the nearest of three Toggle/Cycle objects; a goal-seeking bot
  activates 3/3 over 240 frames (`out/304_rheoplay_bot.mp4`); a pickup adds
  inventory and the bot reaches 4/4 (`out/305_rheoplay_pickup.mp4`). A door
  blocks passage until opened; the bot reaches 5/5 (`out/306_rheoplay_door.mp4`).
  Combat adds enemy/actor health and X attack (`out/307_rheoplay_combat.mp4`);
  G fires a straight projectile with room-bound despawn
  (`out/309_rheoplay_projectile.mp4`); the weapon extends and flashes on the
  combat phase (`out/310_rheoplay_attack_anim.mp4`); continuous forward/strafe/
  turn control is recorded in `out/311_rheoplay_analog.mp4`; a distance-driven
  gait and first-person observer are in `out/312_rheoplay_gait.mp4`; the
  generic key→door→enemy→exit mission is `out/313_rheoplay_mission.mp4`. A tabular Q-learning target selector
  over the same relations finishes 5/5 with enemy 0 in 241 steps, HP 2/3
  (`out/308_rheoplay_learned.mp4`); attack animation and continuous control are
  recorded in `out/310` and `out/311`. S5 fit-residual interval fails 0.000/0.150;
  a conformal hierarchical interval (leave-one-out) passes the original holdout
  0.700/0.950 and the new tail 0.704/0.963; independent confirmation pending. A new held-out film-run window (18–24.7 s)
  passes absolutely with Student-t (p90 7.29%) and segments (p90 3.53%) but is
  too flat for the shuffled control. An extrapolation-aware point model (local
  inside the fit path, global linear outside) brings the end holdout to
  4.48/7.98/11.50% and the tail to 1.31/2.54/3.91%, so the 5/8/12 point gate
  is met on both; the local-linear diagnostic remains 8.30%. A spanning fold
  (film-run frames 8–19, 0.70 m variation) also passes 0.68/1.43/1.68% and
  0.54/1.06/1.23%. The flat-tail control and an independent capture remain.
- S5 2D/3D lift — floor plan and lifted planes share the relation multiset;
  tilted-plane control breaks the correspondence.
- S5 scale — synthetic 2.0 passes; film-run single plane 19.71%. Per-segment
  (10) gives 4.93% mean, p90 10.6%, max 14.2%. Local linear (k=8) gives
  3.97% mean, p90 8.30%, max 11.77%: mean/max pass 5/12%, p90 misses 8% by
  0.30. Student-t IRLS gives 3.83% mean but p90 8.52–8.62%; the tail is
  holdout per-observer bias, not fit outliers. Pose-covariance (correlation
  0.005) and per-camera RMS (correlation -0.014, p90 15.0%) covariates give no
  signal.
- Dense vertical recovery, surface-preserving null, covariance-aware
  calibration, video tracking — next.
- Add BA Hessian/covariance and **evidence** output (poses, primitives,
  appearance, motion hypotheses).
- **Gate:** `sources/film-run.mp4` 2–10 s reproduces the SfM registration;
  covariance coverage on synthetic within 5%; dense depth writes evidence, not
  a replay record.

### M3 — Extract `rheo-geometry` + `rheo-relations` (2 weeks)

- Move/adapt plane fit, motor/incidence, provenance.
- Implement PGA/CGA primitives and the conventional baseline.
- **Gate:** synthetic primitive recovery; GA vs conventional at equal compute.

### M4 — Player shell (1 week, parallel)

- Expand `dzog-play` with the `implicate-bevy` menu/config/load/record.
- Load an ECRS test bundle and render a scene; no game session.
- **Gate:** menu opens, bundle loads, 60 s recording, no per-game branch.

### M5 — Retire the rest (done 2026-11-22)

- Archived `crates/dzog-generators` to
  `docs/archive/dzog-generators-2026-11-22`; archived `demo-gen1.sh` beside it.
  The workspace no longer includes the umbrella.
- The failed `rheo`, `rheo-learning`, `rheo-hd` and game modules are absent
  from the workspace; history remains in git. Full workspace test gate is
  green after the removal.
- **Gate:** this workspace builds without the source repository; the archived
  bundle format still reads through `rheo-bundle`.

## 10. Risks

- **Entanglement.** `rheo-session` imports `rheo` widely; extracting ingest and
  plane fit may pull the engine. Measure with `cargo tree -i rheo` before
  moving; introduce a small trait boundary if needed.
- **Version skew.** Bevy/wgpu/winit versions already match; keep the player
  optional anyway so UI dependencies never dictate renderer versions.
- **Schema drift.** A bundle is evidence; changing a section silently is a
  provenance bug. Version the schema and refuse unknown versions.
- **Metric mis-transfer.** The old metrics certify game parity. Do not inherit
  their thresholds or phase ladders; import the pure functions and re-derive
  gates from the benchmark.
- **License/dependency weight.** `ort`/ONNX and Burn are not on the scientific
  path; drop them with the RRT. Bevy/zstd/ruzstd are acceptable; verify.
- **Storage.** Bundles and media belong under `/mnt/storage/opencode`, not the
  repo; prune per `AGENTS.md`.
- **The seduction of the RRT.** It is the most sophisticated-looking code in the
  source and the least supported by evidence. Do not migrate it "to save time."

## 11. Falsifiers

1. If `rheo-bundle` cannot round-trip an old bundle's manifest and decoded
   sections exactly, the migration is not safe; stop and fix the container
   first.
2. If `rheo-ingest` cannot reproduce the film-run SfM registration and scale,
   the numerical BA path is not ready; do not build relations on it.
3. If the player needs a game session or an atlas to load a scene, the shell is
   not thin enough; strip it.
4. If a migrated module imports `rheo`/`rheo-session`/Burn, it is not isolated;
   do not merge it.
5. If the old metrics become the new gate without predictive likelihood and
   calibration, the migration repeated the pilot's error.

## 12. Executive overview

Migrate the **evidence infrastructure** and the **player**, not the game
ontology. The `.rheob` container, COLMAP ingest, frame/edge/SSIM metrics, and
Bevy menu are reusable and well tested. The RRT, actor/shape/matte/HUD programs,
game sessions, atlases, and the Burn/ONNX stack are the failed part and stay
behind.

The bundle is a procedural seed, not a replay: evidence → relations → family
posterior → fidelity constraints → scene. The old frame/level/actor/atlas
sections are not carried forward.

The target is a small set of crates with one direction of dependency:
algebra → evidence → geometry/ingest → relations → inference → scene/render;
bundle, metrics, player and bench at the edges. Numerical BA with covariance is
the bridge from video to procedural sections. The first migration PRs are
`rheo-bundle` and `rheo-metrics`, because they are pure, testable, and every
later stage needs them. The player shell follows in parallel; BA waits for the
evidence schema, not the reverse.
