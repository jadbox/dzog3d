# Tasks — Rheo-gen integration: one observer → one biome seed → one contact closure

> **Before working a slice:** read `AGENTS.md`, *The Undivided Universe*
> (`../The_Undivided_universe.md`), `docs/whitepaper.md`, and
> [`docs/brainstorming/2026-12-14-q2-infinite-video-world.md`](docs/brainstorming/2026-12-14-q2-infinite-video-world.md).
>
> **Historical completed work:** archived in
> [`docs/tasks-archive-2026-12-17.md`](docs/tasks-archive-2026-12-17.md)
> (previous archive:
> [`docs/tasks-archive-2026-12-13.md`](docs/tasks-archive-2026-12-13.md);
> earlier history under [`docs/archive/`](docs/archive/)).
> The archive records the W1–W8 showcase passes, foundation gates, and the
> final W8 clips `out/1321_q2_holon_free_6s.mp4` /
> `out/1322_wolf3d_holon_free_6s.mp4` with their honest residual.

## Mission

Make the generator path (video → observed world → seed → unfold → play)
one coherent, observable, robust pipeline in the spirit of the 2026-12-14
Q2 infinite-video-world plan:

- **The observer is the measurer of the holomovement.** The whole source
  video is one continuous process; its biome is enfolded from observer
  dynamics and wholeness channels, not frame-local colour heuristics.
- **Observed never upgrades; inference is labelled.** Observed p-sets/planes/
  contacts/motors/apertures/FormSpec/bands are primary; only underdetermined
  slots use the labelled closure.
- **One seed-unfoldment law.** Contact-matrix unfoldment, not a hand-authored
  grid/template or per-game branch. Geometry, light, and materials are
  projections of the same seed.
- **One support, one clock, one provenance, one observable path.** Debugging
  and gates read structured diagnostics, not brittle log text or duplicated
  side paths.

## Current failure diagnosis (2026-12-17)

1. **Dual observation paths drift.** Production `--unfold-scene` consumes
   `observed/rooms` from a separate 300-frame 2D scan (`observe_room_set`),
   while `observer`/`wholeness` builds another biome path from 16 registered
   views. `observed/rooms` is frame-local wall-colour k-means/leader
   clustering; dark Q2 gameplay collapsed 202/300 frames into one bin/theme
   (6 Q2 themes with one at 70% weight) despite 20 min of distinct spaces.
   A lifted-colour prototype recovers 14 Q2 / 15 Wolf themes covering all
   valid frames, but that alone does not fix the closure.
2. **Closure is one corridor-bay kit reskinned.** `inferred_surface_closure`
   emits a linear chain of chambers with the same partition/portal/pylon/
   column/annex kit; theme variation is mostly material tint and weak
   extents (`room_ceil` clamps every chamber to the same minimum height).
   Observed contact topology, openness, room proportions, aperture relations
   and multi-feature object ecology do not determine chamber form. Both Q2
   and Wolf therefore read as a single screenshot / repeating room.
3. **Integration/debug friction.** Feature placement exists in more than one
   path; env flags and ad-hoc `eprintln!` diagnostics are scattered; gates
   parse log strings (an observed-contact gate broke when a debug line changed
   wording); there is no automated "single-screenshot" diversity detector or
   source-region vs closed-chamber contact sheet. Heavy artifacts belong
   under `/mnt/storage/opencode` (< 10 GB); `/tmp/opencode` is throwaway.

## Working rules

- No game-specific/profile branches, no palette-hue semantic role thresholds,
  no hand-authored room/template grammar on the production path.
- Every slice lands code + focused unit tests + a measured gate/ledger entry
  and updates `docs/whitepaper.md` when it changes design law.
- Prefer structured reports/digests over new env flags. Keep existing public
  gates green; new gates must be deterministic and cheap enough for warm QA.
- Reuse the one support authority; never upload observed radiance on inferred
  geometry; preserve provenance on every primitive.

## Improved integration plan

### I0 — Freeze baseline, one contract, structured diagnostics

- [x] **I0.0 — QA / review / storage housekeeping.** Added `scripts/qa.py`
  (`build|warm|test|gates|clip|storage`, shell-free exit-code propagation),
  `scripts/review_clip.py` (ffprobe media spec, luma/clip/frame-delta JSON,
  frame sheet, source-vs-render pair, preview clip) and
  `scripts/storage_status.py` (dry-run capacity/prune report). Cleaned
  compiler/test warnings across touched crates (`rheo-dzog`, `dzog-play`,
  `dzog-seed`, `rheo-track`, `rheo-dzog-render`, bins) so new warnings stand
  out; pruned 4.7 GiB of stale `/mnt/storage/opencode/tmp/pack_*` scratch
  (storage 8.62 → 3.88 GiB / 10 GiB); README QA section added. Verified
  `review_clip.py` reproduces Q2 W8 metrics (luma 23.63–82.56 mean 56.24,
  0% clip, delta 9.223/22.937/31.332), `qa.py test --packages dzog-seed`
  passes and `qa.py gates --only lawful_projection_gate.py` passes 33/33.

- [x] **I0.1 — Freeze the W8 baseline.** Record the W8 bundle/clip hashes,
  archive old completed tasks, keep a clean baseline commit before structural
  changes; quarantine/restore the lifted-kmeans prototype into the unified
  path rather than leaving a half-wired alternative.
  **Evidence:** completed tasks archived to
  [`docs/tasks-archive-2026-12-17.md`](docs/tasks-archive-2026-12-17.md)
  (W8 addendum records clips `out/1321`/`out/1322`, bundle SHAs
  `471d49c0f156...` / `03823dbd05e5...`, suite/gate counts); baseline commit
  `cb72d259`; W8 whitepaper law recorded. The lifted whole-video clustering
  experiment was saved and restored only under I1.1.
- [ ] **I0.2 — One observed-world contract.** Define one versioned
  `ObservedWorld` / `WorldBiome` schema (regions, materials/forms, features,
  contacts/chronology, extents/openness, light/flux cues, digests, refusal)
  shared by observer, seed, unfoldment, and play. `observed/rooms` becomes a
  diagnostic projection of it, not a production input; remove the manual
  `bundle set` step from the canonical path.
- [x] **I0.3a — Structured world report.** `rheo_dzog::world_report` +
  `dzog-gen world report <bundle.lvl|rooms.bin> [--json] [--out FILE]`
  serializes seed/biome/observed-room summaries: region weights/forms/extents/
  contacts, feature support counts/emission, theme entropy/effective themes/
  dominant weight, form weights, synthetic contact symmetry and diagnostic
  warnings (single theme, dominance > 0.50, low feature support, uniform
  extents). **Evidence:** two unit tests pass; reports written to
  `/mnt/storage/opencode/world_report/{q2,wolf}.json`; canonical Q2 report
  flags `dominant observed theme weight 0.73 exceeds 0.50`,
  `observed-room scan dominant cluster weight 0.73`, and non-reciprocal biome
  contact adjacency (Q2 3 warnings; Wolf 1 contact-symmetry warning, 11
  themes, entropy 2.56 bits, effective themes 5.91, dominant 0.46, forms
  default 0.86 / wood 0.14); observed-room bins report Q2 14
  themes/136 materials/80 features (entropy 3.12 bits, dominant 0.34) and
  Wolf 15/145/85 (entropy 3.22, dominant 0.34).
- [x] **I0.3b — Migrate gates to structured diagnostics.** `architecture_plan`
  now returns serializable `ProjectionDiagnostics` (support residual/parity,
  feature rejection, contact coherence, patches/atoms/quads, mixed-closure
  summary/refusal, path); `dzog-gen --unfold-scene ... --diagnostics FILE`
  (or `RHEO_UNFOLD_DIAGNOSTICS`) writes `rheo-unfold-diagnostics/1` JSON with
  projection, regions and biome summary. Rewrote
  `scripts/observed_contact_gate.py` to consume that JSON (no log regex):
  **8/8 PASS** (Q2 residual 0.301/26 supports, mixed 33 quads / 4.39 of
  1321.94 m² = 0.33%; Wolf no supports refused; repeat SHA
  `03823dbd05e5`; Q2 115892 vs Wolf 36687 regions).
- [ ] **I0.4 — Diversity gate and debug contact sheets.** Add
  `scripts/world_diversity_gate.py`: observer coverage/unknown fraction,
  region entropy/dominance, material/form/feature distribution, closure
  chamber-signature diversity, route theme coverage, repeated-chamber ratio,
  and automatic source-region vs closed-chamber contact sheets. Falsifiers:
  static clip, frame shuffle, video swap, seed swap. Existing conformance,
  lawful, single-world, wholeness, biome, observed-contact gates stay green.
  **Progress (2026-12-17):** `world_diversity_gate.py` landed with **21
  checks** over `world report` + unfold diagnostics (theme coverage/entropy/
  dominance, feature support, form spread, extent variance, closure signature
  diversity/variants/style/proportions) and passes 21/21 on canonical Q2+Wolf;
  wired into `qa.py gates`. Automatic per-region source-vs-chamber contact
  sheets and local falsifier controls remain to be folded in (currently
  delegated to wholeness/biome/observer gates and `review_clip.py`).

### I1 — Whole-video observer → world-biome seed

- [ ] **I1.1 — Whole-video causal observation.** Extend the observer record
  over the complete source at a deterministic causal cadence: masks/layers,
  motion/flow, appearance/material/form (lifted/linearised colours, texture
  structure/block scale, spatial bands), persistent events, temporal/structural
  recurrence, uncertainty and explicit unknown/refusal. Every valid observed
  frame is assigned to a region or explicit unknown — no silent singleton
  drops and no dark-frame collapse.
  **Progress (2026-12-17, first slice):** `observed_level` now extracts
  display-lifted four-band colour p-sets (sqrt-lifted RGB, 64 bins × 4 bands),
  deterministic farthest-first k-means assigning every valid frame to a theme
  (near-duplicate centroid merge at 0.05, small clusters merged to nearest),
  lifted material/feature colours with raw-luma emission, up to 2 features per
  support with a 248-material reservation cap. Measured with the observer
  debug report: Q2 215 valid frames → 14 themes/136 materials/80 features
  (entropy 3.12 bits, dominant 0.34, warnings none), Wolf 286 → 15/145/85
  (entropy 3.22, dominant 0.34); new test
  `dark_colored_rooms_stay_distinct_in_lifted_extraction` passes; `rheo-dzog`
  468 tests / `dzog-seed` 50 pass. Still open: unify with `ObserverRecord`/
  wholeness contract (I0.2/I1.3), full-frame unknown/refusal policy, and
  rebuild canonical bundles.
  **Canonical rebuild (2026-12-17):** Q2 `q2rtx_1280.lvl` SHA
  `7a8823033d83...` (102,358 regions / 1,707 FormSpec planes; 14 themes /
  158 materials / 80 features; biome 14/39/192); Wolf `wolf3d_1280.lvl` SHA
  `bece45863008...` (38,254 regions / 410 planes; 15 themes / 153 materials /
  85 features; biome 15/39/130); W8 bundles retained as
  `q2rtx_1280_w8.lvl` / `wolf3d_1280_w8.lvl`. Biome-unfold gate **13/13**
  (Q2 14/14 regions visited, Wolf 15/15, 160/160 contacts, 0 breaks,
  aperiodic) and observed-contact gate **8/8** pass on the rebuilt bundles.
- [ ] **I1.2 — Rich region invariants.** Per region carry material p-sets and
  forms, measured extents/aspect/height/openness/sky-ceiling evidence,
  aperture/portal evidence, multi-feature/object supports with anchors/sizes/
  emission, light/contrast distribution, temporal weight and contact
  neighbours. Add confidence/support counts and an explicit merge policy for
  the 256-material budget (no silent tail truncation).
- [ ] **I1.3 — Single seed builder.** Fuse the observer record through the
  wholeness channels into `ObservedWorldBiome`; `--observe-rooms`/legacy
  room-section extraction becomes diagnostic only. One CLI chain:
  `dzog-gen observe <video>` → `seed build` → `--unfold-scene` → `world report`.
- [ ] **I1.4 — Observation gates.** Synthetic/controlled coverage for dark
  rooms, bright outdoor/courtyard vs interior, repeated vs distinct spaces,
  wood/masonry/panel forms; video-swap and frame-shuffle controls; Q2/Wolf
  theme counts, frame coverage and digests recorded.

### I2 — Closure from biome/contact invariants (not a static kit)

- [ ] **I2.1 — `ChamberSpec` closure split.** Derive per-chamber specs from
  `(WorldBiome region, predecessor, transition)`: extents/aspect/height/
  openness, portal width/offset/type with observer headroom, material/form
  style, light/flux cues, feature supports. Emit quads from the spec with one
  provenance law; observed envelope and inferred continuation share the plan.
  **Progress (2026-12-17):** closure now records a serializable
  `ClosureChamberReport` per emitted chamber (region/form/style/variant/
  extents/portal/annex/features/luminaire/signature) and `ClosureReport`
  (distinct signatures/repeated ratio/style & variant counts/digest) inside
  `ProjectionDiagnostics`; pure `ChamberSpec` extraction is still inline.
- [ ] **I2.2 — Meaningful level geometry.** Widen measured extent ranges,
  vary room height/openness and portal headroom; per-chamber wall-form style
  follows that region's observed form (no global boolean reskin); route walks
  observed region/contact order and supports branches/annexes where contact
  evidence permits. Keep the walkable spine/portals connected.
  **Progress (2026-12-17):** width/length/height factors and jitter widened
  (width 3.3–4.6 m Wolf, 7.6–9.9 m Q2; length 4.6–7.5 / 3.6–10.5 m; height
  3.5–4.7 / 3.5–5.8 m); portal door-top clearance raised to 2.35 m above
  floor; per-chamber style follows measured wall form inside panel-majority
  worlds (Q2 4 panel + 4 stone chambers; stone/wood worlds stay stone/wood);
  three structural variants distribute kit presence (console/stack/vents/
  ducts/pilasters/plinth) across themed chambers. Test seed 468/468 pass;
  canonical bundles rebuilt (Q2 102,358 regions, 1,707 FormSpec planes; Wolf
  38,254 regions, 410 planes). `world_diversity_gate.py` confirms chamber
  proportions vary on canonical bundles (Q2 width 7.6–9.9 m, length 3.6–10.5 m,
  height 3.5–5.8 m; Wolf width 3.3–4.6 m, length 4.6–7.5 m, height 3.5–4.7 m).
- [ ] **I2.3 — Per-region features and relief.** Place each region's features
  only in its own chambers on that chamber's support surfaces (no cross-room
  tiling), with relief/object carriers where supports justify them; inferred
  luminaires only where the region lacks measured luminaire evidence; no
  observed radiance on inferred geometry.
  **Progress (2026-12-17):** fixed the partition banner fallback that scanned
  wall features across all rooms; it now filters to `theme_index_for(prev)`.
- [ ] **I2.4 — Structural diversity gate.** Closure report records chamber
  signatures; gate requires distinct signatures/route theme coverage and
  catches repeated-kit regression before rendering.
  **Progress (2026-12-17):** added `scripts/world_diversity_gate.py`
  (world report + unfold diagnostics, no log parsing): 21 checks covering
  theme coverage/entropy/dominance, feature support, form distribution,
  extent variance, closure signature diversity, >=2 variants, per-chamber
  style, wood-form presence and width/length/height variation. Passes
  **21/21** on the fresh diagnostic bundles (Q2 14 themes/entropy 3.12,
  Wolf 15/3.22; both 8/8 distinct chambers, repeat 0.00) and now passes
  **21/21 on rebuilt canonical bundles**; controls still delegated to
  wholeness/biome/observer gates.

### I3 — Runtime consumer and debugging integration

- [ ] **I3.1 — One consumer report.** `dzog-play` consumes the same
  `ClosureReport`/`RouteReport`: source-paced walk from observer motion,
  exposure calibration from world-biome luminance over sampled route poses,
  stream window and route order aligned with biome; log visited regions,
  signatures, portals, lights and features.
- [ ] **I3.2 — Unified trace and manifest.** Replace ad-hoc debug envs with
  one trace/profile facility; emit a deterministic run manifest with source →
  observer → biome → closure → render SHAs and timings. Remove duplicated
  feature-placement/debug paths.
- [ ] **I3.3 — Reproducible debug artifacts.** One manifest-driven command
  rebuilds observed report, seed, bundle, and contact sheets; keep artifacts
  under `/mnt/storage/opencode` and prune to < 10 GB.

### I4 — Validation and showcase

- [ ] **I4.1 — Q2/Wolf rebuild and visual review.** Rebuild canonical bundles
  and 6 s clips from the unified path; compare source vs render regions and
  frames, run Rheo/Neon review, verify AV1 Main yuv420p 1280×720 24 fps +
  AAC-LC 44.1 kHz stereo and zero clipping where source-faithful.
- [ ] **I4.2 — Docs and closure.** Update `docs/whitepaper.md` design law,
  restore/record evidence in `tasks.md` and ledgers, archive this plan when
  complete with a link from `tasks.md`.

## Verification ladder (each slice)

1. Warm unit tests for touched crates (`cargo test --profile fast -p ...`).
2. New/updated diversity or observation gate + existing conformance (25/25),
   lawful (33/33), single-world (9/9), wholeness (11/11), biome (13/13),
   observed-contact (8/8).
3. Report JSON + digest under `/mnt/storage/opencode/...` with measured
   numbers; no gate pass based on log text.
4. Visual QA only after the measured gate; contact sheets/Rheo review attached
   to evidence.

## Do Not

- No seed-statistic threshold selecting a hand-authored grammar, square-grid/
  hash room template, or RGB hue semantic role.
- No game-type/video-type profile branch; no `if wolf` / `if q2` / `if 2.5D`.
- No frame-local palette heuristic posing as the biome seed; no silent
  truncation of observed regions or features.
- No `.pak`, BSP, or hand-authored template on the production path; video in
  `sources/` is the only input.
- No observed page or `Observed` provenance on inferred geometry.
- No second transport/support world; no gate that parses human log wording
  when a structured diagnostic is available.
