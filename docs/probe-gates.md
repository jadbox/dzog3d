# demo3d probe inventory → gate table (Phase 9.8a)

Every `run_*` probe dispatched from `demo3d` main, classified 2026-12-07.
**Gate** = a phase certification probe: never delete without a replacement
measurement. **Diagnostic** = visual/QA/timing aid: archive candidate for
9.8b (module split or deletion), in the order listed bottom-up by risk.
Modifiers (`--performance`, `--native`, `--heavy`, `--cut`) are not probes.

## Canonical gates (keep)

| Probe | Gate it certifies |
|---|---|
| `--fixture` (+`--fixture-reset` baseline writer) | P7 fixture parity + p95, stream leave/return |
| `--fixture-step` | Fixture per-phase cost (timing support for the above) |
| `--bot` | Mission measures, provenance mismatch 0, strain-form A/B |
| `--bench` | P7 production frame-cost gate (GPU timestamps) |
| `--budget` | Internal-scale budget: largest scale the measured frame allows |
| `--partition` | P7 ablation split (one-feature-off p95) |
| `--e1` / `--split` | Deferred split payoff measurement (merged vs base/visibility) |
| `--cloth` | P3/P4 cloth tear + GPU emission measures |
| `--banner` | P4 banner/cloth-membrane variant |
| `--wood` `--wall` `--breach` `--cannon` `--cannon-brick` | P3 one strike law per target kind |
| `--soliton` | P1 soliton vs linear dispersion contrast |
| `--swarm` | P6 shared-phase formation (numeric + rendered) |
| `--escorts` | 9.4 formation riding a moving leader (settled/RMS/intrusions) |
| `--rebase` | P5 epoch in prepare/render path (bit-identical frame) |
| `--glass-parity` | 9.9 deferred vs merged glass agreement |
| `--audit` | Provenance/support/clock audit on the drawn frame |
| `--arrows` | Projectile section measures (supporting P1/P3) |
| `--kappa` | Coherence-fraction relation across cannon/wood/cloth (P3 support) |
| `--load` | Material yield/fracture threshold reads (P3 support) |
| `--stress` | Interactive-path freeze timing (P0 support) |

## Diagnostics / visual QA (archive candidates for 9.8b)

| Probe | What it shows |
|---|---|
| `--film` | Cinematic capture path |
| `--outdoor` `--horizon` | Outdoor page / terrace views |
| `--look` | Free-look pose check |
| `--charts` | Field-chart overlay/counts |
| `--display` | Display/tonemap check |
| `--taa` | Temporal AA A/B |
| `--material` | Material close-up A/B |
| `--wear` `--realism` `--legible` | Appearance-legibility A/Bs |
| `--living` | Living-scene ambient motion |
| `--wind` `--gust` | Cloth/water flow-chart response |
| `--water-close` `--waterfall` | Waterfall section close-ups |
| `--emitters` | Emitter table check |
| `--moment` | Moment/GI probe readout |
| `--color-bleed` | Color bleeding A/B |
| `--corner` `--corner-gate` | Corner/edge gates (visual) |
| `--thin-wall` `--thin-wall-gi` | Thin-wall transport visuals |
| `--two-sided` | Two-sided aperture visual |
| `--support` | Support/coherence visual |
| `--debris` | Debris/fall visual |
| `--holon` | Holon field visual |
| `--pyramid` | Pyramid animation check |
| `--fire` `--burn` `--heat` | Burn/heat transition visuals |
| `--mist` | Mist/volumetric visual |
| `--shimmer` `--shimmer-warm` | Shimmer A/Bs |
| `--microform` | Micro-form close-up |
| `--residual` | Residual channel visual |
| `--sequence` | Scripted sequence capture |
| `--profile` | CPU flamegraph (`out/`) |
| `--qa-fabric` | Cloth close-up QA (rim/shards/back faces) |
| `--glass` | Glass ball close-up (pre-dates `--glass-parity`; visual) |

## Notes

- Extraction (9.8b) should move Diagnostics first, one probe family at a
  time, re-running the canonical spot-check set after each move:
  `--cloth`/`--bot`/`--fixture`/`--soliton`/`--swarm`/`--rebase`/`--escorts`/`--glass-parity`.
- `--fixture-reset` writes `out/demo3d_fixture_baseline.txt` + base PNG
  (ignored `out/`; regenerates on fresh checkout by design, ledger 8.32).
