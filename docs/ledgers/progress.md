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
| 2026-11-22 | Does the reprojection metric reject shuffled associations? | `rheo-bench` P0 control | true mean <= 0.1 * shuffled mean; p90 true <= shuffled | all-frame COLMAP | `rheo-bench run --cases film_bench.json` | film-run | true mean 0.605, shuffled 35.632; p90 1.335 vs 79.847; median 0.432 vs 0.537 (weak) | pass with mean/p90; median rejected as control | `/tmp/opencode/film_bench_report.json` | S0 synthetic cases |
| 2026-11-22 | Does COLMAP evidence support projection? | `rheo-evidence` + observations + reprojection | median reprojection consistency | all-frame COLMAP | `rheo ingest evidence`; `rheo evaluate reprojection` | film-run | fit 0.500 px / holdout 0.432 px, p90 1.335 | partial: consistency, not independent holdout | `/tmp/opencode/film_eval.json` | BA/refit S1 |

## P0–P4 dashboard

| gate | latest | control | verdict |
| --- | --- | --- | --- |
| P0 evidence fidelity | partial: film-run holdout mean 0.605 px, median 0.432, p90 1.335 | shuffled observations mean 35.632, p90 79.847 | pass on control; 20 synthetic scenes/calibration pending |
| P1 relational visual coherence | pending S1–S3 | replay / textured plane | pending |
| P2 playable coherence | pending S4 | rail / static demo | pending |
| P3 dynamics/agency | pending S4 | animated prop | pending |
| P4 generalization/cost | pending S5 | shuffled relations / wrong family | pending |

See [`docs/brainstorming/2026-11-22-progress-without-frame-parity.md`](../brainstorming/2026-11-22-progress-without-frame-parity.md).
