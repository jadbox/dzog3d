# Generator field-solver plan — 2026-12-08

> Assessment and plan, per user request. North star: Bohm & Hiley,
> *The Undivided Universe* (local copy `../The_Undivided_universe.md`),
> read against `implicate_model_philosophy.md`. Numbers: tasks.md
> ledger 8.63–8.93. This doc adjusts tasks.md 10.9; it does not
> replace the 2026-12-08 carrier session's falsifier.

## 1. The book, as engineering requirements

From the chapters read (3, 4.2, 5.5, 6.2, 15.7, 15.10) and the
philosophy paper, five requirements — each already a falsifier
discipline in this repo, now applied to the generator itself:

1. **One support, transformations on it (§15.7).** The implicate
   algebra is successive transformations `Tⁿ` of one distribution;
   the generator's state must be one field on one support, and every
   improvement a transformation of that state — never a conversion
   between representations (points → planes → panels → mesh), each
   conversion being where measured fidelity went to die (38.5 → 72+).
2. **Regions first (§15.10 p-sets).** Support regions are integrals
   over extended regions. Voxel/page cells of the one support are
   the primary units; planes, boxes, triangles are projections of
   regions, chosen per consumer, never the record itself.
3. **Observation = idempotent projection (§15.7 P(z₀,Δz)).** A render
   is a projection operator applied to the field. Scoring happens
   only there — fit through the same projection the player uses, and
   judge on projections (poses) the solver never updated against.
4. **Form, not magnitude (§3.2, active information).** Energy terms
   are scale-free ratios (relative photometric error, depth-ratio
   consistency, normalized curvature), so the solver cannot "buy"
   score by inflating brightness/coverage. Unknown stays unknown:
   coverage the field cannot explain is reported, not filled.
5. **Anytime iterates (NeDO lesson, book §15.7).** Every iterate is a
   valid field and a valid bundle. More iterations buy accuracy;
   stop on plateau of the *holdout* projection error, never on
   training error.

## 2. Audit: where the current generator violates its own theory

| Principle | Current state | Cost measured |
|---|---|---|
| One support | Five representations (COLMAP points, DP2 surfels, TSDF grid, planes, panels/mesh) with lossy conversions | Field 37.8–38.5 → best bundle 69.7–72.2 |
| Transformations, not conversions | Extraction-first pipeline; evolution exists only in a Python probe | 3 extraction variants falsified (boxes 102.8, seeded seg 96.7, greedy triangles via planes 82.6) |
| Scoring by projection | Splat probe (38.5) and bundle gate (69.7+) measure different things; fit-pose renders reward memorization | Gate debugging cost half a day (warmup indexing, pose frames, caps) |
| Form, not magnitude | Scale guessed three ways (gauge 1.23, camera-height 0.72–0.76, DP2 anchor 0.736); mixed-scale mesh rendered confetti | River bundle geometry ~1.8× off scale |
| Unknown stays unknown | Panel trimming spans gaps (dense-trimming measured worse for exactly this, 8.84) | Fabricated surface penalized only by luck |
| Anytime iterates | Builds are monolithic ~5 min with no valid intermediate bundle | Iteration cycles dominated by theme fit (130 s) + exposure renders |

The pattern: every recorded loss (sign flip 91.3→80.2, scale mixing,
segmentation losers) is a *representation-boundary* bug. The book's
prescription is structural, not incremental: remove the boundaries.

## 3. The plan (order by leverage)

### Phase A — One field state in Rust (the solver core)
`rheo_fieldgen` (in rheo-ingest or new crate): `FieldState { support:
SurfelField (positions, colors, normals, confidence), cameras: motors
(Pga3), gauge: single scale }`. All observation enters as motors +
rays; all updates are whole-field transformations. Python remains
only where external tools live (COLMAP subprocess already wrapped by
rheo_ingest::sfm; DepthPro2 inference). This kills the conversion
bug class by construction: planes become `Plane3` duals derived from
the support, never a parallel record with its own offset convention.

### Phase B — Energy-as-loss iteration (NeDO shape, book form)
Energy over the one state, all terms form-scale-free:
- photometric: relative reprojection error through observer
  projections (renderer renders at fit poses, low-res for speed);
- depth: surfel depth vs DP2/COLMAP measured depth along rays
  (ratio form — the DP2 anchor already proved scale-free);
- smoothness: Laplacian on support neighbours (measured: helps,
  37.84, at coverage cost — weighted, with coverage reported);
- coverage honesty: unexplained pixels are a reported term, never
  silently filled (trimming law stays sparse-honest).
Update = projected gradient step expressed as one motor/field
transformation per round; every round emits a valid bundle
(mesh section projection) — anytime. Holdout projections score
rounds; plateau stops.

### Phase C — Carrier discipline
Bundle carries: the field record (surfel/TSDF support + provenance
per region), plus derived projections — mesh section (render),
occupancy (collision), panels (authored gameplay only). Projections
are regenerable from the field record; none is canonical. This is
10.9 track 2 with the mesh (track 1, landed, 69.7) as its first
projection rather than a rival architecture.

### Phase D — Speed by reuse, not by bigger hammers
- Digest-keyed stage cache (theme fit, exposure): inputs hashed
  (evidence+primitives+bundle digest); unchanged stages skipped.
  Theme fit is 130 s of every 5-min build and depends only on
  evidence+scene — cache hit rate should approach 100% across
  geometry-only iterations.
- Warm-start evolution from previous field (anytime property makes
  this correct by construction).
- Gate renders batched (done); DP2 video-batched (done, 21 s).
Target: geometry iteration ≤ 60 s end-to-end.

## 4. Falsifiers (one per phase, measured or it didn't happen)

- A: field-state round-trip (evidence → field → bundle → render)
  reproduces the current 69.7 bundle gate within noise — unification
  must not lose fidelity to gain structure.
- B: iterated rounds beat 37.84 holdout (surfel) toward the renderer
  gate; plateau declared only on holdout projections.
- C: mesh-from-field bundle ≤ 65 (vs 69.7 depth-TSDF mesh) — the
  carrier earns its place or panels stay canonical for bundles.
- D: repeat build with changed primitives only: ≤ 60 s wall.

## 5. What deliberately does not change

- Provenance tiers (Observed/Inferred/Stale) — the empty-wave
  discipline is the product, per §6.2.
- The holdout bundle gate as arbiter (8.81) — projections judge.
- Panels for authored gameplay (demo3d range) — classical limit,
  lawful per book ch. 8.
- No quantum claims: classical field system using the formalism
  (Hiley's own honesty boundary, whitepaper §honesty).

## 6. First concrete steps

1. `FieldState` + energy loop in Rust, seeded from existing
   field_evolved surfels; one round = one bundle emit + holdout gate.
2. Plane3-based primitive derivation from the support (replaces
   offset-sign-ambiguous JSON planes at the seam).
3. Theme/exposure digest cache in seed_build.
4. River second-video confirmation through the unified generator.

## 7. Renderer-contract compensation (measured 2026-12-08)

Before rewriting the solver in Rust, the existing mesh carrier was
re-gated through the exact observed-triangle response in
`room.wgsl`: slotless triangles return `color * 0.30` with alpha 1,
then the shader multiplies up-facing faces by 3.25 and down-facing
faces by 1.60 (clamped to 1.0). The mesh writer now supports
`--class-compensate`, pre-dividing per-face albedo by
`0.30 * class_factor` using world-space face normals. On film-run
this improved the renderer holdout gate from **67.04 to 62.69 MAE**
at the same gain/proximity settings. This is an interim carrier
correction, not the final FieldState architecture: it removes a
known double-darkening/clipping bias while the unified solver is
built. The gain‑1.0 compensated control was launched to separate
compensation from the earlier global-gain optimum.
