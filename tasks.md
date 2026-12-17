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

- [ ] **I0.1 — Freeze the W8 baseline.** Record the W8 bundle/clip hashes,
  archive old completed tasks, keep a clean baseline commit before structural
  changes; quarantine/restore the lifted-kmeans prototype into the unified
  path rather than leaving a half-wired alternative.
- [ ] **I0.2 — One observed-world contract.** Define one versioned
  `ObservedWorld` / `WorldBiome` schema (regions, materials/forms, features,
  contacts/chronology, extents/openness, light/flux cues, digests, refusal)
  shared by observer, seed, unfoldment, and play. `observed/rooms` becomes a
  diagnostic projection of it, not a production input; remove the manual
  `bundle set` step from the canonical path.
- [ ] **I0.3 — Structured diagnostics + `world report`.** Introduce
  serializable report structs (coverage/unknowns, region table with support,
  materials/forms/features, closure chamber specs/signatures, route coverage,
  digests) and `dzog-gen world report <bundle|source> --json [--out FILE]`.
  Gates and scripts consume JSON/diagnostics instead of parsing stderr text.
- [ ] **I0.4 — Diversity gate and debug contact sheets.** Add
  `scripts/world_diversity_gate.py`: observer coverage/unknown fraction,
  region entropy/dominance, material/form/feature distribution, closure
  chamber-signature diversity, route theme coverage, repeated-chamber ratio,
  and automatic source-region vs closed-chamber contact sheets. Falsifiers:
  static clip, frame shuffle, video swap, seed swap. Existing conformance,
  lawful, single-world, wholeness, biome, observed-contact gates stay green.

### I1 — Whole-video observer → world-biome seed

- [ ] **I1.1 — Whole-video causal observation.** Extend the observer record
  over the complete source at a deterministic causal cadence: masks/layers,
  motion/flow, appearance/material/form (lifted/linearised colours, texture
  structure/block scale, spatial bands), persistent events, temporal/structural
  recurrence, uncertainty and explicit unknown/refusal. Every valid observed
  frame is assigned to a region or explicit unknown — no silent singleton
  drops and no dark-frame collapse.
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
- [ ] **I2.2 — Meaningful level geometry.** Widen measured extent ranges,
  vary room height/openness and portal headroom; per-chamber wall-form style
  follows that region's observed form (no global boolean reskin); route walks
  observed region/contact order and supports branches/annexes where contact
  evidence permits. Keep the walkable spine/portals connected.
- [ ] **I2.3 — Per-region features and relief.** Place each region's features
  only in its own chambers on that chamber's support surfaces (no cross-room
  tiling), with relief/object carriers where supports justify them; inferred
  luminaires only where the region lacks measured luminaire evidence; no
  observed radiance on inferred geometry.
- [ ] **I2.4 — Structural diversity gate.** Closure report records chamber
  signatures; gate requires distinct signatures/route theme coverage and
  catches repeated-kit regression before rendering.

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
