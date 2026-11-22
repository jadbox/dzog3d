# Progress ledger

Every row is written **before** the run. The gate is not moved after seeing the
result. A rejected hypothesis stays here with its number.

```text
date | question | change | pre-registered gate | baseline | command | seed
     | result | verdict | artifact | next
```

Rules:

- one question, one change, one gate per row;
- baseline and negative control on the same seeds/resolution/budget;
- at least five seeds for stochastic steps; median/IQR, never the best seed;
- report effect size and cost, not only a win;
- no scalar total; the P0–P4 vector is the result;
- promote only when the gate and its control separate; otherwise revert.

## Entries

| date | question | change | gate | baseline | command | seed | result | verdict | artifact | next |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-22 | Is the workspace green before migration? | C0 checkpoint | `cargo fmt --check`; 21 generator tests | previous commit | `cargo fmt --check`; `cargo test -p rheo-generator --lib` | n/a | fmt clean; 21/21 pass | promote | `a1e5f58`, tag `pre-migration-2026-11-22` | M0 |
| 2026-11-22 | Can the legacy container be extracted safely? | M0 audit | legacy bundle reads; manifest/section hashes; licenses permissive | replay container | Python header/manifest parser on two `.rheob` fixtures | n/a | header/manifest/section hashes valid; zstd recompression differs | gate corrected to decoded sections + manifest | `migration.md` §M0; `/mnt/storage/opencode/migration_fixtures` | M1 |
| 2026-11-22 | Does the new bundle seed build a scene without a replay record? | bundle redesign | scene builds from seed alone; no frames/textures | legacy replay bundle | pending M1 | pending | pending | pending | `migration.md` §5 | M1 |
| 2026-11-22 | Does a fit-only model predict independent holdout? | fit 32 → register 32 | independent holdout median/mean/p90; shuffled-support control | all-frame COLMAP | `rheo ingest evidence --fit-model`; `rheo evaluate reprojection`; `rheo-bench` | film-run | 20/32 registered; 5,012 obs; median 1.199, mean 1.933, p90 4.574; shuffled mean 1,094.8 | partial: passes error/control, registration 62.5%; TSDF/full BA pending | `/tmp/opencode/migration_fit/evidence_fit_holdout2.json` | TSDF/full BA |
| 2026-11-22 | Does dense MVS run on the fit model? | `rheo ingest dense` | 32 images, 32 depth maps, 960×540, GPU | sparse-only fit model | `colmap image_undistorter` + `patch_match_stereo` | 32 fit frames | 3.2 min, 340 MB | pass for MVS | `/mnt/storage/opencode/migration_fit/dense.json` | TSDF |
| 2026-11-22 | Does sparse evidence yield a support relation? | `rheo-relations` plane graph | ground plane with cameras above | raw planes | `rheo evaluate relations` | fit-only evidence | 6 planes, 11 relations, ground None | **Unknown**: horizontal planes are above cameras; dense TSDF needed | `/tmp/opencode/migration_fit/relations.json` | TSDF evidence |
| 2026-11-22 | Are structural planes stable enough for relations? | `rheo-geometry::primitives` sequential RANSAC | support >=64, residual | raw points | `rheo evaluate primitives` | fit-only evidence | 6 planes, support 252–1,053, residual 0.019–0.030 m | partial: planes pass structural sanity; no semantic relation yet | `/tmp/opencode/migration_fit/primitives.json` | S2 labels/model count |
| 2026-11-22 | Does a 20-scene synthetic suite separate true from shuffled? | `rheo-bench synthetic` + run | 20/20 PASS; noise↔error positive | shuffled supports | 20 scenes | 20/20 PASS; mean true 0.741 px vs shuffled 461.4; noise↔error 0.996 Pearson | pass control; covariance trace confounded by camera/point counts | `docs/ledgers/s0-synthetic-calibration.md` | empirical coverage/pose estimator |
| 2026-11-22 | Does full BA marginalize point uncertainty? | `rheo-geometry::ba` Schur covariance | finite camera covariance; full >= conditional | conditional pose covariance | `rheo evaluate ba-covariance` | fit-only evidence | 9,257 points, 51,731 obs; camera 10 translation trace 6.35e-4 m² vs 4e-6 conditional | pass structural; empirical calibration S0 | `/tmp/opencode/migration_fit/evidence_fit_holdout2.json` | S0 calibration |
| 2026-11-22 | Does dense depth fuse into a TSDF? | `rheo ingest tsdf` | non-empty observed voxels; finite bounds | dense depth maps | CPU voxel fusion | 32 fit frames | 64³, 176,169 observed, 0.889 m voxel, 1.1 MB | pass coarse; evidence sampling/normals pending | `/mnt/storage/opencode/migration_fit/tsdf64.bin` | normals/evidence |
| 2026-11-22 | Does TSDF sampling produce surface points with normals? | `rheo ingest tsdf-points` | samples with unit normals; finite positions | sparse points only | TSDF zero crossings + gradient | 32 fit frames | 75,931 inferred samples at 384³ (0.148 m voxel); sparse-point median \|TSDF\| 0.155 m (1.05 voxel), 80% within 0.30 m | pass sampling; coarse fusion, not a high-precision surface | `/mnt/storage/opencode/migration_fit/evidence_dense384.json` | support relation |
| 2026-11-22 | Does dense evidence recover support? | `rheo evaluate relations` + `relation-control` | ground plane with cameras above; true support >= 4× uniform null | sparse `ground None` | local-cell RANSAC + relation graph | 32 fit frames | 10 planes, 26 relations, ground `Some(0)` support 5,405; null \[893,0,1025,0,1021\], ratio 5.27 | pass support control; plane inventory unstable across resolutions | `/mnt/storage/opencode/migration_fit/relations_dense384.json` | multi-seed stability |
| 2026-11-22 | Does normal gating recover vertical planes? | `--normal-cos 0.5` | vertical plane at quorum; control >=4× | geometry-only fit | local-cell RANSAC + normals | dense TSDF | 5 stable planes, all horizontal; ground support 2,650 vs null 1,025; ratio 2.59 | **rejected**: no vertical recovery and control fails; gate opt-in only | `/mnt/storage/opencode/migration_fit/stability384_normal.json` | sparse vertical / cylinders |
| 2026-11-22 | Do vertical walls reach quorum? | `fit_planes_stable` dense vs sparse | plane class `Vertical`, seeds >=3/5 | horizontal-only inventory | stable-primitives | dense 384³; sparse SfM | dense: 6 planes, no vertical; sparse: 3 planes incl. vertical 3/5 (support 265); sparse ground None | partial: vertical supported by sparse SfM only | `/mnt/storage/opencode/migration_fit/primitives_stable_sparse.json` | apertures/portals |
| 2026-11-22 | Do apertures appear as bounded gaps in the vertical plane? | `rheo-relations::apertures` | synthetic gap found; filled-wall control none; real bounded gap | open wall assumed | interval segmentation along observer path | sparse stable vertical plane | synthetic 2 m gap → `[-1.0,1.0]`; control 0; real support 234, occupied `[-1.00,0.50]`, 0 apertures, 2 boundary gaps | **Unknown**: real wall is a 1.5 m segment with open ends, not a portal | `/mnt/storage/opencode/migration_fit/apertures_sparse.json` | denser vertical evidence |
| 2026-11-22 | Does a Rayleigh mixture calibrate the heavy-tailed residuals? | `split_mixture_calibration` | 68/95 coverage within 0.10/0.05 on odd cameras | single-scale split | two-component Rayleigh EM on even cameras | 2,750 calibration / 2,262 test obs | weight 0.679, core 0.680 px, tail 3.371 px; test 68/95 0.583/0.951; NLL 1.756 vs single 4.323 | **PASS (narrow)**: 68% margin 0.003; 95% inside; model is core+tail, not Gaussian | `/tmp/opencode/migration_fit/evidence_fit_holdout2.json` | ECE / active views |
| 2026-11-22 | Does a split-conformal scale calibrate unseen frames? | `split_predictive_calibration` | 68/95 coverage within 0.10/0.05 on odd cameras | fit-residual scale | scale from even holdout cameras | 2,750 calibration / 2,262 test obs | inflation 4.963, sigma 1.990 px; test 68/95 0.786/0.907; NLL 4.323 vs 4.214; uncalibrated 68% 0.218 | **partial/FAIL**: 95% passes, 68% misses by 0.006; residual law not Rayleigh | `/tmp/opencode/migration_fit/evidence_fit_holdout2.json` | mixture predictive |
| 2026-11-22 | Is the fit-residual noise model calibrated on independent holdout? | `rheo-metrics::predictive_calibration` | 68/95 coverage within 0.10/0.05; NLL near expected | holdout unknown | Rayleigh scale from fit residuals | film-run fit 51,731 / holdout 5,012 obs | sigma 0.401 px; holdout median 1.199; coverage 0.264/0.431; NLL 25.857 vs 1.010; standardized 25.85; overconfident control 0.006 | **FAIL**: fit scale is overconfident for registered holdout poses | `/tmp/opencode/migration_fit/evidence_fit_holdout2.json` | covariance-aware scale |
| 2026-11-22 | Are posts resolved as compact cylinders? | `fit_vertical_cylinders` | support >=64; height <=6 m; null 0 | no cylinders | vertical-axis circle RANSAC | dense TSDF; sparse SfM; uniform null | dense: 0 within 6 m (candidates span 6–10 m); sparse: 1 at r 0.395 m support 652 (r 0.254 also fits at lower support); null 0 | **unconfirmed**: compact candidate exists, radius ambiguous | `/tmp/opencode/migration_fit/evidence_fit_holdout2.json` | cylinder model count |
| 2026-11-22 | Is the plane inventory stable across seeds? | `rheo-geometry::primitives::fit_planes_stable` | planes persist in >=3/5 seeds | single-seed fit | `rheo evaluate stable-primitives` | dense TSDF evidence | per-seed 8/7/6/7/7; 6 stable under 0.99/4×tol matching: roof 5/5 support 6,624, ground 4/5 support 5,405, lower surface 4/5 support 4,319, three layers 3/5; ground `Some(1)`, no repetition | partial: roof/ground stable; no dense vertical plane at quorum | `/mnt/storage/opencode/migration_fit/primitives_stable384.json` | vertical recovery / MDL |
| 2026-11-22 | Does the reprojection metric reject shuffled associations? | `rheo-bench` P0 control | true mean <= 0.1 * shuffled mean; p90 true <= shuffled | all-frame COLMAP | `rheo-bench run --cases film_bench.json` | film-run | true mean 0.605, shuffled 35.632; p90 1.335 vs 79.847; median 0.432 vs 0.537 (weak) | pass with mean/p90; median rejected as control | `/tmp/opencode/film_bench_report.json` | S0 synthetic cases |
| 2026-11-22 | Does COLMAP evidence support projection? | `rheo-evidence` + observations + reprojection | median reprojection consistency | all-frame COLMAP | `rheo ingest evidence`; `rheo evaluate reprojection` | film-run | fit 0.500 px / holdout 0.432 px, p90 1.335 | partial: consistency, not independent holdout | `/tmp/opencode/film_eval.json` | BA/refit S1 |

## P0–P4 dashboard

| gate | latest | control | verdict |
| --- | --- | --- | --- |
| P0 evidence fidelity | partial: film-run 0.605/1.933 mean; synthetic 20/20, noise↔error 0.996 | shuffled supports 35.6/1,094.8; synthetic >390 | pass controls; empirical 68/95 coverage pending |
| P1 relational visual coherence | pending S1–S3 | replay / textured plane | pending |
| P2 playable coherence | pending S4 | rail / static demo | pending |
| P3 dynamics/agency | pending S4 | animated prop | pending |
| P4 generalization/cost | pending S5 | shuffled relations / wrong family | pending |

See [`docs/brainstorming/2026-11-22-progress-without-frame-parity.md`](../brainstorming/2026-11-22-progress-without-frame-parity.md).
