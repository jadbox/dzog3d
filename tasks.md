# Tasks — observed world: measured surfaces, organic shapes and visual identity

> Active plan updated 2026-12-19. **Authoritative core plan: Holomovement v2
> (HV2) below; execution detail [`plan.md`](plan.md), design truth
> [`docs/whitepaper.md`](docs/whitepaper.md) §"Holomovement v2".** Completed work is archived:
> - **Previous archive:** [`docs/tasks-archive-2026-12-17.md`](docs/tasks-archive-2026-12-17.md) (foundation W1–W8, I0–I4, C1–C3, F0–F6 session evidence before the 10x reset).
> - **Current archive:** [`docs/tasks-archive-2026-12-19.md`](docs/tasks-archive-2026-12-19.md) (X0–X6.1, F0–F6 plan, G0/G1/G2/G4/G7, 2026-12-18 status snapshot).
> Design truth: [`docs/whitepaper.md`](docs/whitepaper.md). Spirit and law:
> [`docs/brainstorming/2026-12-14-q2-infinite-video-world.md`](docs/brainstorming/2026-12-14-q2-infinite-video-world.md),
> [`../The_Undivided_universe.md`](../The_Undivided_universe.md) (ch. 15).
> Read `AGENTS.md`, the book, the whitepaper and the spirit document before a
> slice. Every landed law updates the whitepaper in the same work.


## Holomovement v2 (HV2) — faithful core plan (authoritative, 2026-12-19)

**Design truth:** [`docs/whitepaper.md`](docs/whitepaper.md) §"Holomovement v2 —
Faithful Core Plan". **Execution detail:** [`plan.md`](plan.md). **Book:**
[`../The_Undivided_universe.md`](../The_Undivided_universe.md), read in full
for this plan (especially §§3–15). **Measurement law:** source-seed coherence
instruments (C0–C4) and the existing nine-check free-roam gate remain mandatory
observation constraints; passing them is necessary, not sufficient for HV2.

### Resume state (2026-12-20, HEAD `16a5bf05`) — read this first after reboot

**Current direction.** The local pre-space closure foundation is mathematically
tested on exact/order-controlled charts and now reaches the renderer as a
motif-mode field, but it is **not yet a coherent generative world carrier**.
Raw observed screen/time p-sets mostly refuse the order law; coarse motif bands
exist only on 2D planar captures; fine appearance modes improve palette/organic
identity but do not preserve generated spatial structure (L3 fails). The next
work must therefore be **controlled representation/extraction experiments**,
not renderer polish, threshold tuning or showreel promotion.

**Green baseline to preserve.**
- Pure core: `cargo test --profile fast -p rheo-holomovement` = **99/99 pass**;
  `rheo-dzog` bridge tests pass; `observed_level` tile feature/appearance tests
  pass; `dzog-play` motif planar render test passes.
- Six canonical observed-span capture ledgers remain I1–I5 green; six canonical
  free-roam capability reports remain 9/9 (capability only, not coherence).
- Canonical Pac-Man free-roam gate rechecked after motif renderer wiring:
  checks identical 9/9.
- Last archived truth ledger: movement `372d80046f15`, 15 checks; only G3 and
  six-world multi-level continuation false (not refreshed after motif work).
- Closure probes: `/mnt/storage/opencode/chart_closure_probe/span_probe.json`
  (`d521caa21ae9`) and `motif_chart_probe.json` (`d19f7a6da6c5`) have passing
  synthetic controls and honest real-span refusal/coverage measurements.

**Measured state / blockers.**
- `closure.rs`: order/periodic closure with two-repeat minimum, centered
  amplitude, rolling persistence-control gate, holdout split/evaluation,
  `ObservedSpanChart` and `HolomovementSeed` optional chart/motif records.
- `motif.rs` / `observe.rs`: deterministic motif k-means, one-hot motif-mode
  contact chart, ordered-band extraction/validation, optional 8x8 appearance
  order prototypes (128 modes in `dzog-gen`), fit-view extraction wired into
  `dzog-gen` and `HolomovementSeed.motif_charts`.
- Raw observed-span probe: spatial rows close `30/540` SMB3, `105/540` Wolf32,
  zero elsewhere; temporal 15-channel features close `0–1/19` per world; zero
  periodic wins and no closed real group beats persistence. Raw screen/time
  fields are not a lawful local-order chart.
- Motif probe (first fit view): Pac-Man `14/22` closed lines / 3 bands / 112
  generated cells at tile8/k4; Raptor `4/22` / 2 bands / 32 cells; SMB3
  `4/22` / 1 band / 32 cells; Q2/Wolf/Doom **0 bands**.
- Renderer test bundle `chart_closure_probe/pacman_motif_test2.lvl` (view7
  tile8 k4, 14/22 closed lines, 4 bands, 128 fine appearance modes):
  manifest observed/inferred frames `1/95` (`inferred_share .9896`);
  multi-level report `/mnt/storage/opencode/coherence/levels/pacman_motif_probe.json`
  digest `ac6ca68e3b57`: L0 `.88067` pass, L1 pass, novelty pass; L2 visual
  `.7003` (<.72) though palette `.7457`, motif `.5002`, organic `.7948`,
  landmark `.8683` pass; L3 fails best I1 `.2338`, SSIM `.2055`, edge `.1696`
  (retention `.7335` passes).
- Still red: G3 (blocked on real paired observed counterfactuals), all six
  multi-level coherence reports, 3D Q2/Doom continuation (closure-kit rooms),
  planar generated structure/coverage, and unresolved HM5/HM6/HM7/HM8 debt
  (classical-limit oracle deletion, full inverse-generator production
  replacement, renderer consumption beyond planar motif carrier).
- **Phase E1 (completed, negative):** `motif_holdout_probe.py` +
  core `evaluate_motif_chart_holdout` on 196 real fit-view grids (Pac-Man/SMB3/
  Raptor, tile 8/16, k 4/8, fit 75% / holdout 25%) has passing synthetic
  controls; **0 grids/configs beat persistence or reversed-transverse controls**
  in feature error; candidate mode/feature errors are equal to or worse than
  persistence across all 12 aggregates. Current periodic/constant motif bands
  are rejected as a holdout-generative basis. Artifact
  `/mnt/storage/opencode/chart_closure_probe/motif_holdout_probe.json` digest
  `6548d3307c11`.
- **Phase E2 (prototype, modest signal):** core `overlap.rs`
  (`evaluate_overlap_motif_holdout`) implements deterministic per-row
  overlapping-context continuation with inner-validated stencil selection and
  backoff. `scripts/motif_overlap_holdout_probe.py` controls pass; overlap
  improves on persistence in **8/12** aggregates, up to 16/16 Pac-Man tile8/k8
  grids (feature error `.04515` vs `.05108`, 11.6% better), Raptor tile16/k4
  `.04791` vs `.05604` (14.5% better), SMB3 tile8/k8 `.06154` vs `.06161`
  (marginal), but degrades in Pac-Man tile16/k8 (`.03790` vs `.03195`) and is
  still far below the structural L3 requirement. Artifact
  `/mnt/storage/opencode/chart_closure_probe/motif_overlap_holdout_probe.json`
  digest `21caa43b0be0`.
- **Phase E2b (prototype, mixed):** core
  `evaluate_hierarchical_overlap_holdout` couples coarse overlap continuation
  to fine appearance modes via observed `(coarse target, fine left) -> fine`
  transitions with coarse-target row-prior backoff. Probe
  `hierarchical_overlap_holdout_probe.py` + example controls pass (synthetic
  hierarchical periodic exact). Real fit-view holdout (tile 8/16, coarse k4/8,
  fine k32): Pac-Man tile16/c4 improves persistence on `16/16` grids
  (`.05052` vs `.06104`, 17.2%) and control on `11/16`; Raptor tile16/c4
  improves persistence `15/16` (`.04748` vs `.06410`, 25.9%) but loses to
  reversed-fine-row control (`.04002`, only `1/16` control wins); SMB3
  tile8/c4 improves persistence `9/17` (`.07954` vs `.08095`) and control
  `17/17` (control `.36376`); other configs are mixed/degrade. Not promoted;
  row-reversal control is asymmetric across worlds and fine context needs
  stronger causal/contact conditioning. Artifact
  `/mnt/storage/opencode/chart_closure_probe/hierarchical_overlap_holdout_probe.json`
  digest `23ee4a49b2b9`.
- **Phase E3 (completed, mixed):** core `tangent.rs`
  (`fit_tangent_chart`, `evaluate_tangent_holdout`,
  `evaluate_tangent_chart_transfer`) + `scripts/tangent_chart_holdout_probe.py`
  on pose/depth 48×27 world grids (16 fit / 4 holdout views; Q2/Wolf/Doom plus
  2D Raptor control; 5×5 windows, depth-jump gate 0.35, planarity bounds
  0.02/0.05/0.10). Controls pass: tilted plane exact and beats persistence/
  best-axis, axis-aligned plane not promoted against axis control, rough
  non-planar surface refused (0 charts, 480 planarity refusals), step depth
  gated. **Local chart holdout** (outer ring fit, inner 3×3 held out) beats
  both nearest-fit-point persistence and best-axis plane in all 16 configs:
  at planarity 0.05 candidate RMS vs persistence/best-axis: Q2 `.0387` vs
  `.511`/`.201`, Doom `.0199` vs `.353`/`.0946`, Wolf `.00296` vs `.0897`/
  `.00442`, Raptor `.00216` vs `.1007`/`.00354`; chart coverage Q2
  `.16/.40/.48`, Doom `.16/.45/.56`, Wolf `.64/.80/.91`, Raptor
  `.89/1.0/1.0`. **Cross-view chart transfer rejected in 3D:** candidate
  plane RMS is worse than persistence and best-axis in Q2 (`.870` vs `.140`/
  `.324` at 0.05), Wolf (`.0308` vs `.0178`/`.0133`) and Doom (`.218` vs
  `.157`/`.131`); Raptor beats persistence (`.0146` vs `.0212`) but not axis
  (`.0080`). Local tangent closure is supported; dictionary lookup across
  views needs contact-conditioned association/segmentation. Artifact
  `/mnt/storage/opencode/chart_closure_probe/tangent_chart_holdout_probe.json`
  digest `d7e3f804588a`.
- **Phase E2c (completed, negative for promotion):** core `hierarchy.rs`
  (`FineContext`, `evaluate_context_coupled_holdout`) selects a fine appearance
  context on an inner fit/validation split and adds a deterministic within-row
  shuffled-association control preserving row marginals while breaking
  spatial/coarse-fine coupling. Probe
  `scripts/motif_context_coupled_probe.py` + example controls pass (synthetic
  recurrent fine structure exact). On the same 196 real fit-view grids,
  candidate beats persistence on up to 16/16 grids per config but row-prior-only
  beats/ties it on most configs (improved over row prior only 1–11/16 grids;
  e.g. Pac-Man tile8/c4 `.06520` vs prior `.06529`, Raptor tile8/c4 `.05433` vs
  prior `.05336`) and shuffled-association/reversed-row controls frequently
  beat it on tile8 (Pac-Man tile8/c8 candidate `.06791` vs shuffled `.06027`,
  reversed `.05982`). Inner selection mostly picks `target_coarse_left2_fine`.
  Current hierarchical fine-context class is rejected for renderer promotion.
  Artifact `/mnt/storage/opencode/chart_closure_probe/context_coupled_holdout_probe.json`
  digest `251539018a94`.
- **Phase E2d (completed, modest positive):** core `pattern.rs`
  (`evaluate_local_pattern_holdout`) carries the continuous order-aware 4x4
  RGB tile appearance vector (48-d) instead of quantized motif modes, continues
  held-out columns with causal kNN overlap (inner-selected context length 1–2
  and k 1/3/5), and compares against persistence, row mean, linear
  extrapolation, reversed fit rows and deterministic within-row shuffled
  association. Controls pass (synthetic alternating rows exact).
  `scripts/motif_local_pattern_probe.py` over 196 fit-view grids: candidate
  beats row mean, linear, shuffled and reversed controls broadly, and beats
  persistence on Pac-Man tile8/16 `16/16` (`.04502` vs `.07071`; `.05192` vs
  `.06151`), Raptor tile8 `13/16` (`.05744` vs `.06509`), SMB3 tile8 `13/17`
  (`.07600` vs `.07933`), but loses persistence on Raptor tile16 `6/16`
  (`.06723` vs `.06418`) and SMB3 tile16 `5/17` (`.08150` vs `.07269`);
  selected context/k is view-dependent. Not yet renderer-wired; needs L2/L3
  structural evidence. Artifact
  `/mnt/storage/opencode/chart_closure_probe/local_pattern_holdout_probe.json`
  digest `508e6ce72ec7`.
- **Phase E3b (completed, positive holdout):** core
  `extract_support_planes` / `evaluate_support_plane_transfer` extracts
  deterministic RANSAC support-plane regions from fit-view world point clouds
  and associates holdout points via the plane of their nearest fit support
  point (contact-conditioned association instead of nearest window origin).
  Probe `scripts/support_plane_holdout_probe.py` on 32×18 pose/depth grids
  (Q2/Wolf/Doom + 2D Raptor; tolerance = 0.5 and 1.0 × median nearest-neighbour
  fit spacing): controls pass (tilted two-plane exact and beats controls;
  axis-aligned plane not promoted vs best-axis). Candidate beats persistence,
  best-axis plane and shuffled-region-normal controls in all 8 real configs:
  ratio 0.5 coverage `.773/.812/.535/.990` and candidate vs persistence/axis/
  shuffled: Q2 `.1805` vs `.2835`/`6.77`/`6.33`; Wolf `.0140` vs `.0172`/
  `.0249`/`.0412`; Doom `.0421` vs `.1354`/`.665`/`1.75`; Raptor `.0099` vs
  `.0172`/`.0316`/`.0160`. This removes the E3 cross-view transfer failure at
  the cost of support coverage; not yet wired into `dzog-gen`/renderer, and
  needs integration parity/L2/L3 checks before consumption. Artifact
  `/mnt/storage/opencode/chart_closure_probe/support_plane_holdout_probe.json`
  digest `fed453e5362c`.
- **Phase E4 (completed, parity restored by opt-in gate):** clean rebuilds of
  canonical planar `pacman_30` and 3D `q2_clean3` through `rebuild_world.py`
  and current `dzog-gen observe` fit-view extraction under
  `/mnt/storage/opencode/e4_rebuild/`. Pac-Man produced 1 motif chart
  (14 closed lines, 4 bands), HSEED4 digest `d9ef39f2ed27` (sha256
  `7825d4fabc12`, 1,164,155 bytes), observed world `eaa79ed1105b` identical to
  canonical; Q2 produced 0 motif charts (3D), HSEED4 digest `d8a199b02fbe`
  (sha256 `e779baed3634`, 55,283 bytes), observed world `ed8a82472e5f`
  (current capture has 21 cameras vs old canonical 20). Both seeds pass
  byte-identical HSEED4 decode/re-encode and JSON roundtrip via
  `examples/hseed4_roundtrip.rs`. **Parity finding:** rebuilt Pac-Man with
  motif charts rendered by default failed free-roam `temporal_stability`
  (handoff adjacent MAE `11.454` > limit `5.0` at frame 1, observed start→motif
  jump; 8/9 checks). Motif chart rendering is now opt-in via
  `RHEO_MOTIF_CHARTS=1` (default off, `CarrierConfig.motif_charts`); rebuilt
  Pac-Man passes 9/9 with canonical temporal metrics (max adjacent MAE
  `.3.836`, handoff `0.0`), rebuilt Q2 passes 9/9 (max adjacent MAE `13.773`
  within limit `34.727`, handoff `5.718` within `16.925`). Report
  `/mnt/storage/opencode/e4_rebuild/e4_parity_report.json` sha256
  `346fb82ff8bc`. Motif renderer remains unpromoted by default.
- **Phase E3c (completed, integration parity):** `SupportPlaneChart` added to
  core seed (`HolomovementSeed.support_plane_charts`, validated, legacy bytes
  unchanged); `rheo-dzog` bridge `extract_fit_support_plane_chart` samples
  fit-only `ObserverView` pose/depth at 32×18 and runs deterministic E3b
  support-plane extraction (0.5× median fit spacing). `dzog-gen observe` packs
  the chart into HSEED4. Sandbox rebuilds under
  `/mnt/storage/opencode/e3c_rebuild/`: Pac-Man 32 planes / assigned `.951` /
  fit views 16; Q2 32 planes / assigned `.635` / fit views 17; payload digests
  `7439cf9c26b4` and `7cedeb1590d9`; both decode/re-encode byte-identically.
  Free-roam parity stays 9/9 on both rebuilt bundles (Pac-Man temporal max
  `3.836`/handoff `0.0`; Q2 `13.773`/`5.718`); motif rendering remains opt-in
  default-off. Report `/mnt/storage/opencode/e3c_rebuild/e3c_report.json`
  digest `0ad34e17d234`. Not yet consumed by geometry/renderer projection.
- **Phase E2e (completed, negative for carrier promotion):**
  `scripts/motif_local_pattern_render_probe.py` carries E2d continuous kNN
  local-pattern into a diagnostic 320×180 planar-chart scroll (view_07, tile8,
  48-d 4×4 RGB, inner-selected `ctx2_k1`) and scores with canonical L2/L3
  `coherence_levels_gate` evaluation, controls persistence/row-mean/shuffled.
  Local-pattern L2 passes (`.7483` visual; palette `.7379`, motif `.5218`,
  organic `.9582`, landmark `.9458`) but controls also pass (persistence
  `.7352`, row-mean `.7451`, shuffled `.7528`) and L3 fails (best_i1 `.3014`,
  SSIM `.3014`, edge `.1881` vs floors `.45/.50/.25); persistence/row-mean
  have equal/higher structural error (`.3088/.3129/.181`, `.3279/.3351/.1978`).
  No structural lift over controls; local-pattern arm rejected as renderer
  carrier. Artifact
  `/mnt/storage/opencode/chart_closure_probe/local_pattern_render_probe/report.json`
  digest `534aa4f37dfa`.
- **Synthetic unified-world sandbox (completed, toy pass):**
  `crates/rheo-holomovement/examples/synthetic_world_sandbox.rs` +
  `scripts/synthetic_world_sandbox.py`: one 7-region contact/order complex
  projected as paired planar-2D and perspective-3D seeds; both pass
  `TemporalEnfolder` held-out candidate/persistence/shuffled/order controls
  (candidate error ~`1e-17`). Shared-present beable branch edits one contact
  and diverges after 12 shared-clock steps (prob L1 delta `.0032`) with
  identical present snapshot, repeat determinism, conserved mass, aligned
  clock; clock-driven periodic level channel exact at period 6. Artifact
  `/mnt/storage/opencode/chart_closure_probe/synthetic_world_sandbox.json`
  digest `91e2df1c3d0f`. This is a toy law-consistency check, not a rendered
  2D/3D playable world; next sandbox expands it to raster projections with
  animated asset + roaming intervention response.
- **Phase E3d (completed, negative for geometry consumption):**
  `evaluate_support_plane_raycast` consumes E3c packed support-plane charts as
  geometry by casting held-out view rays (32×18) and scoring depth/normal/edge
  reconstruction against nearest-fit-view persistence and shuffled-normal
  planes. Probe `scripts/support_plane_raycast_probe.py` control passes, but
  real holdouts fail the falsifier: Q2 candidate depth MAE `30.85` vs
  persistence `15.78`, edge IoU `.294` vs `.738`, normal agreement `.518` vs
  shuffled `.512`; Pac-Man `.048` vs persistence `.042`, edges tie `1.0`.
  Infinite-plane nearest-hit raycasting picks false occluding planes; support
  regions need bounded support extent/visibility or TSDF, not infinite planes.
  Artifact
  `/mnt/storage/opencode/chart_closure_probe/support_plane_raycast_probe.json`
  digest `1fd66f5cc054`. Not wired.
- **Synthetic paired raster sandbox (completed, controlled pass):**
  `crates/rheo-holomovement/examples/synthetic_raster_sandbox.rs` +
  `scripts/synthetic_raster_sandbox.py` project the shared contact/order/beable
  law into paired 48×36 orthographic-2D and 64×48 perspective-3D raster frames
  with localized periodic level asset and roaming excitation. Model predicts
  16 held-out frames with MAE `0.0` and edge IoU `1.0` in both projections;
  persistence MAE `.119`/`.033`, shuffled-contact `.054`/`.016`; contact-edit
  intervention from the shared present keeps present unchanged, diverges
  raster MAE `.00284`, and branch prediction error `0.0`. Contact sheet
  `/mnt/storage/opencode/chart_closure_probe/synthetic_raster_frames/contact_sheet.png`;
  artifact digest `9ec00ad77d77`. Controlled synthetic law-consistency pass,
  not real-video/gameplay fidelity.
- **Phase E3e (completed, negative):** added `SupportPlane.support_radius`
  (inlier max radius, serde default 0); bounded-radius raycast probe
  `scripts/bounded_support_raycast_probe.py` control passes but Q2 still fails
  (coverage `1.0`, depth MAE `30.93` vs persistence `15.78`, normal `.489` vs
  shuffled `.591`, edge IoU `.206` vs `.738`); Pac-Man `.0479` vs persistence
  `.0417`. Radius bounds alone do not fix infinite-plane false occlusions;
  geometry consumption needs support connectivity/visibility or TSDF.
  Artifact digest `8b2c2df07d95`.
- **Synthetic partial-observation raster sandbox (completed, controlled pass):**
  `synthetic_partial_raster_sandbox.rs` observes paired 2D/3D rasters with
  deterministic 1/3 scattered occlusion and ±0.0015 noise, infers latent
  probabilities/phase by constrained least squares, fits contact rate and
  sinusoidal phase recurrence from the 12-frame prefix, and predicts 12
  held-out frames + contact-edit branch. Fitted rate `.2146/.2151` vs true
  `.22`; phase frequency `1.048` vs `2π/6=1.047`; candidate MAE `.00044`/
  `.000145` vs persistence `.0134`/`.0048`, replay `.0274`/`.0099`, shuffled
  contact `.0092`/`.0031`; edge IoU `.995`/`.999` vs persistence `.667`/`.848`.
  Contact-edit branch: truth delta `.00922`, model-vs-baseline error `.00934`
  → model edited error `.00034`. Artifact digest `02035fc60613`.
- **Planar order/contact-global sandbox (completed, negative):**
  `scripts/planar_order_field_probe.py` fits global 2D cosine/bandlimited
  field modes with inner-selected rank on the same 196 grids; synthetic
  cosine control exact, but real grid candidate loses row mean on all 6
  configs and loses persistence on SMB3/Raptor (e.g. SMB3 tile8 `.191` vs
  persistence `.079`/row-mean `.115`; Pac-Man tile8 `.066` vs row-mean `.062`).
  Reject global cosine modes as planar carrier; next planar law needs
  contact/order-conditioned field closure, not fixed basis extension. Artifact
  digest `1f54658e9223`.
- **Phase E3f (completed, positive 3D support-field signal):**
  `evaluate_support_splat_raycast` consumes oriented fit contact points with
  bounded tangent splats (`splat_radius = median fit spacing`) and nearest-hit
  raycasting; shuffled-normal cloud control. Probe
  `scripts/support_splat_raycast_probe.py` control passes. Real holdouts:
  Q2 depth MAE `1.178` vs persistence `13.148`/shuffled `15.786` at coverage
  `.483`, normal agreement `.953` vs `.230`; Doom `0.138` vs `.463`/`.185` at
  coverage `.852`, normal `.996` vs `.831`, edge IoU `.872` vs `.794`
  (all 4/4 views improved on persistence/shuffled/normal/edge). Wolf/Pac-Man
  near-planar/flat support still favor persistence (`.030` vs `.0275`;
  `.0474` vs `.0417`) though normals improve; Q2 edge IoU slightly trails
  persistence (`.834` vs `.882`). Support-splat field is the first geometry
  consumption to recover 3D structure (E3e Q2 MAE `30.9 -> 1.18`); remains
  sandbox-only pending coverage/visibility/edge closure. Artifact digest
  `93a5148ca9e3`.
- **Phase E3g (completed, negative):** dense 48×27/32×18 full-resolution
  depth-gradient normals with measured median/splat radius degraded Q2
  (`14.08` vs persistence `12.40`; E3f `1.18`) and shuffled-normal controls
  saturated on Doom/Pac-Man (`candidate == shuffled` `.133/.047`) because dense
  splats cover every ray; synthetic two-plane control passes. Keep E3f sparser
  32×18 grid normals; visibility/occlusion needs material/region-aware splat
  selection or TSDF, not dense cross-product splats. Artifact digest
  `a0d3e53673c6`.
- **Synthetic multi-entity/occlusion sandbox (completed, controlled pass):**
  `synthetic_multi_entity_sandbox.rs` + `synthetic_multi_entity_sandbox.py`:
  one 9-region contact field carries a localized two-region oscillating asset
  and a roaming 7-region ring; 3D panel uses depth-ordered occlusion
  compositing. Held-out 12 frames: model MAE `0.0` in 2D/3D vs persistence
  `.0232`/`.0123` and shuffled-contact `.0089`/`.0022`; edge nondegraded; 3D
  edge IoU `1.0` vs persistence `.083`/shuffled `.093`. Shared-present
  contact edit changes roaming probability `.0413` and raster MAE
  `.00327`/`.00073` while asset probability difference `0.0`. Artifact digest
  `06bb5ae551f9`. Video `out/1405_synthetic_multi_entity_world_4s.mp4` and
  contact sheet `out/1405_synthetic_multi_entity_world_contact.png` (4 panels:
  baseline vs edited branch × 2D/3D, shared-present intervention mid-clip);
  reproducible via `scripts/synthetic_multi_entity_sandbox.py`.
- **Visual milestone (2026-12-20):** `out/1404_synthetic_paired_world_4s.mp4`
  (4 s, 640×360, AV1 Main yuv420p + silent AAC 44.1 kHz) shows the controlled
  paired 2D/3D synthetic contact world with periodic level asset, roaming
  excitation and mid-clip contact intervention; contact sheet
  `out/1404_synthetic_paired_world_contact.png`; reproducible via
  `scripts/render_synthetic_world_video.py`. This is a synthetic law-consistency
  demo, not a real-video/gameplay claim.
- **Phase E3h (completed, integrated and parity-green):**
  `SupportSplatChart` added to core seed (`support_splat_charts`, validated,
  legacy bytes untouched); bridge `extract_fit_support_splat_chart` samples
  fit-only pose/depth 32×18 grids with grid-derived normals and radius = median
  nearest spacing; `dzog-gen observe` packs it into HSEED4. Sandbox rebuilds:
  Pac-Man 7,680 points / radius `.00138` / fit views 16, payload digest
  `71871ae72fad`; Q2 8,160 points / radius `.05422` / fit views 17, payload
  digest `0ead4748e90d`; both checksum-valid and free-roam **9/9** (temporal
  metrics byte-identical to canonical: Pac-Man `3.836`/`0.0`, Q2 `13.773`/
  `5.718`); motif default-off preserved. Visibility/occlusion core test passes
  (front/back wall nearest-hit and unsupported-ray refusal). Report
  `/mnt/storage/opencode/e3h_rebuild/e3h_report.json` digest `8f0b780ff83b`.
  Chart is packed but not yet consumed by renderer geometry.
- **Partial-observation multi-entity/occlusion sandbox (completed, controlled
  pass):** `synthetic_multi_entity_partial_sandbox.rs` + wrapper; 10-region
  linear contact transport with localized 3-cycle asset + 7-region roaming
  ring, paired 2D/3D depth-ordered occlusion, 1/5 scattered pixel occlusion and
  ±0.0015 noise over 24 prefix frames. Fitted asset rate `1.0` (true `1.0`),
  roam rate `.21934` (true `.22`); held-out 12-frame model MAE `.0000478`/
  `.0000160` vs persistence `.0112`/`.0089`, replay `.0216`/`.0157`, shuffled
  contact `.000209`/`.000049`; edge IoU `.999`/`.997` vs `.618`/`.638`.
  Contact-edit branch keeps asset difference `0.0`, changes roam `.0196`, and
  improves edited error `.000045` vs baseline `.000774`. Artifact digest
  `74bf07aead10`.
- **Phase E3i (completed, packed geometry consumption):** core
  `SupportSplatField::from_chart` consumes validated `SupportSplatChart`
  directly; `support_splat_chart_probe.rs` + wrapper load E3h HSEED4 charts
  (not raw evidence) for held-out raycast metrics and 4-panel depth diagnostics
  (observed / predicted / persistence / error). Control passes; Q2 reproduced
  depth MAE `1.1783` vs persistence `13.148`/shuffled `15.786`, normal `.953`
  vs `.230`, coverage `.483`; Pac-Man `.0474` vs `.0417` (flat-case caveat).
  Diagnostic video `out/1406_support_splat_q2_pacman_geometry_4s.mp4` and
  contact sheet `out/1406_support_splat_geometry_contact.png` (real Q2/Pac-Man
  held-out depth maps, side-by-side observed/support-field/persistence/error).
  Artifact digest `af776cd60528`.
- **Phase E3j (completed, synthetic projection sandbox):**
  `SupportSplatField::project_depth` consumes the packed chart in a bounded
  room with front occluder/back plane; synthetic projection sandbox tests
  visibility ordering (center front depth `1.5`, outer back depth `3.0`),
  horizon refusal (`4/4` unsupported rays refused), candidate RMSE `0.0` vs
  persistence `1.148`/shuffled-normal `.740`. Proves renderer-facing projection
  semantics before real engine consumption; flat real-video parity remains a
  caveat. Digest `e7fc96752a35`.
- **Phase E3k (completed, synthetic free-roam sweep):**
  `support_splat_projection_sandbox` extends E3j to 24 lateral free-roam camera
  frames: candidate RMSE `0.0` vs previous-frame persistence `.319`/shuffled
  `.732`, horizon refusal `108/108`, edge IoU `1.0` vs persistence `.184`.
  Validates renderer-facing projection/visibility/refusal under camera motion;
  still synthetic, needs real-bundle flat parity before engine consumption.
  Digest `f84f518d619c`.
- **Phase E3l (completed, structured-support gate):** core
  `SupportSplatField::normal_spread` (sqrt trace normal covariance) and
  `from_chart_if_structured(min_normal_spread)` refuse flat/near-planar support
  so structured splat geometry is consumed only where normals are diverse;
  bridge `support_splat_field_from_seed` exposes the gated renderer-facing
  field. Synthetic room spread `.685` accepted, flat plane refused; real E3h
  charts: Pac-Man spread `.0105` refused, Q2 spread `.8206` accepted (threshold
  `.15`, controls pass). Artifact digest `1904f1ba3caf`. This resolves the flat
  caveat operationally: flat worlds keep persistence/plane path.
- **Phase E3m (completed, opt-in player support path):** `CarrierConfig`
  `support_splat` / `RHEO_SUPPORT_SPLAT=1` loads the bundle HSEED4
  `SupportSplatChart` through `SupportSplatField`, applies the structured
  normal-spread gate (`.15`), projects a 32×18 camera-ray diagnostic and writes
  `support_splat` to the manifest only when enabled (default-off manifest
  unchanged). Q2: structured accepted, 8,160 points, spread `.821`, 576 rays,
  coverage `.064`; Pac-Man: flat refused, spread `.0105`, rays `0`. Opt-in
  free-roam gates remain **9/9** on both rebuilt bundles with canonical
  temporal metrics. Report `/mnt/storage/opencode/e3h_rebuild/e3m_player_report.json`
  digest `d18ebd71a2d3`. Low spawn-view coverage exposes the next geometry
  projection coverage work; no default behavior change.
- **Phase E3n (completed, multi-angle audit + frame diagnosis):** corrected
  player ray basis (`up = forward × right`) and extended support projection
  sandbox with yaw sweep `[-0.6, 0, 0.6]`: all 36 expected horizons refused,
  63/63 surface hits, RMSE `0.0` (digest `b4b6c9761c2e`). Critical audit of
  E3m's low Q2 coverage (`.064`): the packed chart is in native evidence
  coordinates (point bbox `[-102,110] × [-15,45] × [-3,124]`, camera centers
  `[-0.5,4.8]`), while the player camera is in the unfolded scene frame
  (observed-start pose `[0.046,1.6,0.132]`, yaw `1.58`). The low coverage is a
  **coordinate-frame mismatch**, not a support-field failure; support charts
  must be transformed into bundle/scene gauge before player consumption. Flat
  gate still refuses Pac-Man; default-off remains unchanged. Next **E3o**:
  align support-splat chart frame to bundle frame, then re-measure multi-angle
  coverage/parity in player.
- **Phase E3o (completed, scene-gauge alignment):** `SupportSplatChart::transformed`
  applies the bundle observed-frame similarity `world = scale*(R@p - origin)`
  to support points/normals/radius; `dzog-gen observe` reads the bundle scene
  `observed.frame` and packs aligned support charts. Rebuilt sandbox worlds:
  Q2 radius `.01356`, player 32×18 observed-start coverage **`.486`** (up from
  `.064`), structured gate accepted; Pac-Man flat gate refused; both opt-in
  free-roam **9/9** with canonical temporal metrics; HSEED4 checksum-valid.
  Report `/mnt/storage/opencode/e3o_rebuild/e3o_report.json` digest
  `cdf50fee0fe7`. Coverage is now meaningful but partial; next visual
  projection/coverage density work.
- **Phase E3p (completed, density/multi-angle coverage):** support radius now
  derives from the 4th-nearest local neighbor (closing single-view sampling
  gaps instead of duplicate-inflated nearest distance); player diagnostic
  reports multi-angle coverage. Rebuilt Q2/Pac-Man sandbox bundles: Q2 radius
  `.04495`, observed-start coverage **`.766`** (was `.486`), yaw ±.5 coverage
  `.349/.392`, pitch ±.25 `.339/.627`; scene-gauge holdout coverage `.714`,
  MAE `1.01` vs persistence `3.842`, normal `.906`, edge `.675`. Flat Pac-Man
  gate refused; both opt-in free-roam **9/9** canonical temporal. Report digest
  `9d93050c7436`. Next **E3q**: consume gated field in a sandbox visual
  geometry/support projection path with canonical parity + L2/L3 controls.
- **Phase E3q (completed, visual geometry projection + strict monitor):**
  `SupportSplatField::raycast_hit` exposes hit depth/normal; new sandbox
  example renders 48-frame yaw-sweep normal/depth-shaded support geometry
  from the E3p aligned Q2 chart: coverage mean `.402`, min `.358`, max `.447`,
  threshold pass. Visual milestone `out/1407_support_splat_geometry_sweep_2s.mp4`
  + contact sheet `out/1407_support_splat_geometry_sweep_contact.png`
  (script `support_splat_visual_video.py`, digest `3b45878cddcb`).
  `scripts/coherence_monitor.py` runs the synthetic suite and checks 13
  frozen thresholds (suite/core, Q2 center coverage >=`.60`, min angle
  >=`.30`, holdout coverage >=`.65`, MAE <= half persistence, normal >=`.85`,
  edge >=`.60`, flat Pac-Man refusal, opt-in 9/9 parity, visual pass/video
  exists): all pass, monitor digest `b27f0422c95f`. Report
  `/mnt/storage/opencode/coherence/levels/e3q_monitor.json`.
- **Phase E3r (completed, critical coherency correction):** visual review of
  full-res splats exposed four compounding bugs in the E3 support path:
  (1) extraction/probe unprojected image `y` with `(sy-cy)/fy` although bundle
  cameras are y-up; (2) extraction ignored the observer mask; (3) DepthPro2
  emitted ~100 m values on the Q2 HUD/viewmodel that passed as far geometry;
  (4) the splat rasterizer used a half-height vertical projection formula.
  Fixes: extraction uses `(cy-sy)/fy`, skips masked cells and depth above the
  shared `SKY_UNBOUNDED_DEPTH_M` 40 m sky gate; probe transforms holdout views
  into scene gauge with masks/unbounded gate; visual split uses correct
  `v = (0.5 - 0.5*y/tan_half)*height`. Rebuilt Q2: 7,140 points, radius
  `.04312`, normal spread `.7547`, bbox `[-0.59,-0.03,-3.45]..[6.49,3.79,3.99]`;
  Pac-Man 6,736 points, flat gate refused. Q2 honest holdout: coverage
  `.6363`, RMSE `.5173` vs persistence `.5380` (shuffled `.6142`), normal
  `.9085` vs `.3722`, edge `.6598` vs persistence `.7658`; Pac-Man RMSE
  `.0956` vs persistence `.0841`. E3p/E3q holdout claims were self-consistent
  with the mirrored convention and are **superseded**. Q2 opt-in parity
  remains 9/9; full-res visual `out/1408_support_splat_geometry_sweep_clear_2s.mp4`
  (`ae394f76d9d4`, coverage mean `.4767`, min `.3295`, depth `.70..6.94`);
  corrected probe video `out/1409_support_splat_probe_corrected_4s.mp4`
  (probe digest `7557120fda58`). Report
  `/mnt/storage/opencode/e3r_rebuild/e3r_report.json` digest
  `16683ef836e7`. Strict monitor now reads E3r and **fails 3 frozen checks**:
  min-angle coverage `.2726 < .30`, holdout coverage `.6363 < .65`, MAE not
  <= half persistence; monitor digest `ea57292d1bb9`. Support-splat remains
  sandbox-only/opt-in.
- **Phase E3s (completed, depth-consensus + non-aligned evaluation):**
  `support_splat_consensus_hit` requires >=3 tangent hits within one splat
  radius and returns their median depth (shared by `SupportSplatField::raycast_hit`
  and `evaluate_support_splat_raycast`), removing near-selection bias. Synthetic
  controls `support_splat_consensus_rejects_near_outlier_bias` and
  `support_splat_consensus_preserves_occlusion_order` pass; core **111/111**.
  Critical measurement fix: 32×18 holdout/player rays were aligned with the
  extraction grid, inflating coverage/persistence; probe and player diagnostic
  now use non-aligned 33×19 rays. Q2 honest holdout: coverage `.2751`, RMSE
  `.1955` vs persistence `.5976` (shuffled `.5180`, ratio `.327`), normal
  `.9384` vs `.1953`, edge `.6866` vs persistence `.7584`; flat Pac-Man rows
  refuse `EmptyHoldout` (4/4). Player non-aligned coverage collapses to
  `.0654` center (worst `.0383`), exposing true sparsity: chart is 15–16
  near-duplicate views (global 4nn radius `.043` Q2 / `.009` Pac-Man vs
  per-view spacing `.276`/`.177` scene). Opt-in free-roam parity remains 9/9.
  Probe digest `5ae3aed6baea`, report digest `bb11749cbb1c`; monitor digest
  `1b14d51502cf` fails only three frozen coverage checks (center/min-angle/
  holdout), passing MAE ratio, normal, edge, flat refusal and parity. Video
  `out/1410_support_splat_consensus_probe_4s.mp4`.
- **Phase E3t (completed, dedup + single-view spacing; mixed):** per-view
  median 4th-nearest spacing is measured before merge; `deduplicate_support_points`
  merges near-duplicate fit views within 0.25 single-view spacing and normal
  dot >=0.5 (running mean); final `splat_radius` is the unique post-dedup
  4th-nearest median. Synthetic `support_splat_dedup_merges_duplicate_views_and_preserves_spacing`
  passes; bridge **4/4**. Q2 chart 7,140→2,436 points, radius `.16794`, spread
  `.7918`; Pac-Man 6,736→842 points, radius `.17548`, spread `.0093`. Q2
  non-aligned holdout: coverage `.8186`, RMSE `.5474` vs persistence `.6163`
  (shuffled `.5224`), normal `.8495`, edge `.6345`; player coverage `.8262`
  center (worst `.6220`). Pac-Man holdout: coverage `.7352`, RMSE `.0551` vs
  persistence `.0841`, normal `.9913`, edge `1.0`. Flat player gate refused;
  opt-in parity 9/9 both. Probe digest `15f3c65309c5`, report digest
  `6434ffcfee63`; monitor digest `de2818e47768` fails only Q2 MAE-ratio and
  normal (`.8495 < .85`); coverage checks now pass. Video
  `out/1411_support_splat_dedup_probe_4s.mp4`. Diagnosis: unique-spacing radius
  fixes sparsity and Pac-Man, but Q2 depth-edge splats overshoot boundaries;
  next **E3u**: decouple support coverage radius from depth-edge splat extent
  (edge-aware visibility gating) before denser sampling. Support-splat stays
  sandbox-only/opt-in.
- **Phase E4a (completed, structural extension foundation):** `SupportSplatField::infer_lattice`
  infers shortest independent translations from repeated surface orientations
  (normal-bin validation, median refinement); `raycast_lattice_hit` streams
  coherent cells around arbitrary player coordinates with non-identity cells
  labelled inferred. Depth consensus now splits across surface-normal
  discontinuities, fixing corner blending. New `support_splat_infinite_sandbox`
  observes only a 2×2 periodic 3D hall patch, infers both `CELL=4` vectors
  (support `.583`, orthogonal), streams 3 remote player cells: coverage `1.0`,
  RMSE `0.0`, observed `25` / inferred `215`, far observed `0`; controls fail
  (no extension `2/240`, wrong lattice `140/240`, shuffled normals `240/240`).
  Suite digest `456c090dbdb9`; E4a report `1f96870738e6`; monitor `4203d1267fb7`
  fails only Q2 MAE ratio (normal `.8577` now passes). This is a controlled
  lattice-extension law, not yet integrated with real biome themes/streaming.
- **Phase E4b (completed, biome theme streaming + real-seed lattice audit):**
  lattice inference tightened (min support `.5`, reject vectors below matching
  tolerance) after real-seed audit exposed a spurious Q2 lattice; real Q2/Pac
  charts now correctly infer `None`. Opt-in player diagnostic consumes
  `infer_lattice` when present (reports `lattice` + `lattice_cell_radius`) and
  keeps parity 9/9; Q2 player coverage `.8102`. Added
  `raycast_support_biome_hit` + `support_splat_biome_sandbox`: three
  contact-linked themes (heights `2/3/4`) over a shared lattice, players in
  remote cells: coverage `1.0`, RMSE `0.0`, 3 themes seen, `360` rays,
  60 observed/300 inferred, wrong-theme control fails `300/360`; suite
  **8/8** digest `46c81ff3bbb5`. Report `1b19bac165aa`; monitor `c1ed265a48ea`
  fails only Q2 MAE ratio. Real seeds lack translational lattice, so next
  **E4c** wires `biome_theme_sequence`/per-theme support tiles around the player.
- **Phase E4c (completed probe, real generated biome stream):** bridge
  `support_splat_chart_from_forms` samples support splats from unfolded
  `FormSpec` patches with observed/inferred form counts; new `rheo-dzog`
  example streams real Q2 `ImplicateSeed` windows (`StreamWindow`, periodic
  tiling, 48 m period, 8 m steps) along observed player start path. Biome
  continuation: 10 regions, distinct 10, contact breaks 0. Four advances:
  forms 107/93/102/93, observed forms 14/0/0/0, inferred forms 93/93/102/93;
  support field matches generating forms on all truth hits (RMSE ≤ `1.5e-7`,
  max error ≤ `3.2e-7`, 0 missed, 0 deep false hits), 4 boundary-overhang
  hits within splat radius, seam overlap 1515/1523/1507 cells with 0 mismatch
  and offset error ≤`7.6e-6 m`; probe pass true. Without periodic tiling far
  Q2 windows went empty (`154/92/16/0` forms at 4 m steps); recorded as
  continuation limitation. Report `7361b8fb8d08`; monitor `c4d2b2ac908b`
  fails only Q2 MAE ratio; bridge 5/5. Production remains default-off.
- **Phase E4d (completed probe, clipped generated support stream):**
  `SupportSplatClip` clips each generated splat to its source form tangent
  patch; per-form samples stay owned by their source (no cross-form dedup), so
  clipping cannot lose adjacent-patch support. Q2 periodic stream: 2910/2680/
  2863/2644 points, RMSE ≤ `2.5e-8`, max ≤ `6.9e-8`, misses 0, false hits 0,
  boundary-overhang hits **0** (E4c had 4), seam mismatches 0; probe pass true
  with overhang required zero. Synthetic clip test proves unclipped overhang
  hit becomes a miss while interior hit remains (core 112/112, bridge 5/5).
  Report `cdc41a86d911`; monitor `efb2eb068c46` fails only Q2 MAE ratio.
  Production default-off.
- **Phase E4e (completed, real player diagnostic integration):** bridge
  `generated_support_splat_from_window` unfolds the active `StreamState`
  window and samples its clipped generated support field; synthetic bridge
  test covers mixed form provenance, clips, structure and field validation.
  `RHEO_SUPPORT_SPLAT=1` player manifest now reports `generated_biome` from the
  real bundle seed/options/camera alongside the fit chart. Q2: generated
  forms 1143 (17 observed/1126 inferred, regions 920/33235), points/clips
  25648, radius `.1616`, spread `.9928`, coverage `.8628` (min angle `.7464`);
  Pac-Man: forms 163 (1/162, regions 261/11881), points/clips 7279, radius
  `.1932`, spread `.9856`, coverage `.9107` (min `.8293`); seed chart still
  flat-refused on Pac-Man. Deterministic repeat, default-off, still+walk pixel
  parity and free-roam opt-in 9/9 parity all true. Canonical L2/L3 measured
  honestly: Q2 L2 visual `.6172` (<.72), L3 `best_i1 .3005`, SSIM `.3518`,
  edge `.1614` fail; Pac-Man L2/L3 pass (`.9621`; `.8827/.9372/.6833`) but
  novel continuation 0 inferred frames fails. Report `a8859e7d3e81`; monitor
  `d07856afaaa1` fails only Q2 MAE ratio; core 112/112, bridge 6/6, dzog-play
  lib 194/194. This is real player diagnostic integration, not renderer
  consumption.
- **Phase E4f (completed, opt-in renderer carrier consumption):**
  `support_form_triangles` keeps FormSpec material/provenance/winding and
  projects support patches into exact `ArchTriangle`s; `RHEO_SUPPORT_SPLAT_CARRIER=1`
  replaces the architecture carrier through the existing SurfaceForm path
  (headless, runtime, window) while default-off manifest/frame parity stays
  untouched. Q2: 1143 forms → 2286 triangles (34 observed/2252 inferred),
  still + hidden-pose frames change deterministically, free-roam 9/9 holds,
  L2 visual `.6306` (from `.6172`, still <.72), L3 `.2703/.3016/.1617` fail.
  Pac-Man: 163 forms → 326 triangles (2/324), observed-start frame unchanged
  (observed planar page), hidden pose changes deterministically; free-roam
  **8/9** (`free_actions` introduced-light delta `0.0` vs default `1.1717`),
  L2/L3 pass (`.9621`; `.8827/.9372/.6833`) but novel continuation still
  fails. Report `9dc8b6f63f8e`; monitor `a1e70b3bebe1` now fails
  `e4f_free_roam_parity_pass` in addition to Q2 MAE ratio; core 112/112,
  bridge 6/6, support-form test pass, dzog-play lib 194/194. Production
  default-off.
- **Phase E4g (completed, planar carrier refusal + L2/L3 probe):**
  support carrier is gated by measured capture subspace: non-planar/
  non-refused captures consume support forms (Q2 Full3D), while planar/refused
  captures keep the measured architecture carrier (Pac-Man Planar), wired
  through headless, runtime and window plus synthetic gate test. Rejected an
  orientation-role inferred-material grounding experiment (Q2 L2 visual
  `.6306`→`.6211`, landmark `.8111`→`.6928`; L3 improved but still failed) to
  stay concise. Final probe: Q2 active 1143 forms/2286 triangles, free-roam
  **9/9**, L2 visual `.6306` (L3 `.2703/.3016/.1617` still fail); Pac-Man
  planar refusal keeps architecture, free-roam **9/9**, L2/L3 `.9621` /
  `.8827/.9372/.6833` pass but novel continuation 0 inferred frames fails.
  Report `0d518eeab73f`; monitor `9b7ae38c4e9b` fails only Q2 MAE ratio; core
  112/112, bridge 6/6, support-form test pass, dzog-play lib 195/195.
  Production default-off.
- **Phase E4h (completed, rich support-form unification):** `FormSpec` carries
  optional `FormAppearance` closure; `ArchQuad::to_form_spec`,
  `planar_architecture_quads`, `support_forms_from_quads` and
  `triangulate_architecture_quads` let the support carrier and diagnostic share
  the exact architecture-quad primitive (with synthetic quad→form→triangle
  roundtrip equality test). Q2 rich carrier: 10143 forms (5825 observed/4318
  inferred) → 9596 triangles after cull/ground, still + hidden-pose frames
  **pixel-identical** to default (`d89a23ebb2ab` / `fca02b6660b4`), free-roam
  **9/9**; L2 `.6172`, L3 `.3005/.3518/.1614` recovered default baseline
  (still fail floors; prior sparse carrier `.6306/.2703`). Pac-Man planar
  refusal keeps architecture, free-roam **9/9**, L2/L3 `.9621` /
  `.8827/.9372/.6833` pass but novel continuation fails. Report
  `5c4bfce1a2be`; monitor `ba51d5c1b221` fails only Q2 MAE; core 112/112,
  bridge 6/6, rich roundtrip test pass, dzog-play lib 195/195.
- **Phase E4i (completed, texture/shape enrichment):** inferred architecture
  forms inherit measured material pset spatial/order form (the legacy
  `SeedAppearanceBand` table indexes initial quantizer materials, not observed
  material psets; dead seed-band packing removed). Flat single-cluster measured
  supports keep smooth-panel microrelief (detail gain 0.65, 12% measured
  palette/field tint) instead of flat slabs; inferred vertical quads carry
  size-derived chamfer/bevel panels while observed/evidenced and horizontal
  floor/ceiling/top quads stay exact so measured texture/contact planes never
  shift. Synthetic tests: bevel controls (inferred wall/step beveled; observed
  and horizontal quads exact; small quad skipped), inferred pset spatial/order
  propagation, flat-support shader law, render 291/291, core 606/606 (+ bridge
  6/6), dzog-play lib 195/195, sandbox suite `46c81ff3bbb5`. Carrier probe:
  Q2 12223 forms (5825 observed/6398 inferred) → 13756 triangles; default and
  carrier still/hidden frames pixel-identical (`dd5eecbca961` /
  `7603fb6de7a3`), free-roam 9/9; L2 `.6138` (palette `.6052`, organic
  `.6607`, landmark `.805`; honest slight dip from `.6172`, floors still red),
  L3 `.3018/.3551/.1605`; Pac-Man planar refusal keeps architecture, free-roam
  9/9, L2/L3 `.9621` / `.8827/.9372/.6833` pass but novel continuation fails.
  Report `46b0376c5782`; player probe `19055d548fdd`; monitor
  `3f91411c3084` fails only Q2 MAE. Production default-off; visual
  `out/1414_texture_shape_enrichment_contact.png` + `_review_4s.mp4`.
- **Concise synthetic progress dashboard:** `scripts/sandbox_suite.py` runs all
  eight synthetic controlled sandboxes + core tests and seals one digest:
  all pass, suite digest `46c81ff3bbb5`. Use this as the quick coherence check
  before any production integration; each sandbox remains independently
  replayable with its own digest/controls.
- **Harmonious path assertion (2026-12-20):** one contact/order field,
  projected into 2D/3D geometry, appearance and process; explicate charts
  (motif tiles, planes) are measurements/projections, not primitives. Synthetic
  exact + partial-observation raster tests prove the law projection/intervention
  protocol with controls; E3b/E3c prove fit-only support charts pack/parity;
  E3d/E3e prove geometry needs bounded visibility/contact connectivity/TSDF;
  E2c/E2e/order-field prove local/fixed-basis appearance interpolation fails L3.
  Keep production default-off until L2/L3 + parity + real counterfactual (G3).
- **Perplexity research input (2026-12-20):** recommended controlled candidates:
  hierarchical WaveFunction Collapse / overlapping WFC / model synthesis and
  SNESIM local conditional templates for contact-compatible coarse structure;
  multiscale image analogies / image quilting for appearance only (with
  copy-footprint controls and no observed-page memorization); graph harmonic
  extension, graph trend filtering, bandlimited graph modes, Prony/linear
  recurrence and connection/sheaf Laplacians for non-uniform local signal
  closure; depth-discontinuity-aware PCA tangent charts / TSDF / plane-sweep for
  3D surface chart extraction; strict spatial/temporal holdout, persistence,
  shuffle, factor-ablation and copied-patch footprint controls. Use these as
  experiment candidates, not promoted laws until fit/holdout controls pass.

**Course change (2026-12-20, sandbox-first).** Pause broad renderer work and
stop extending local grid predictors indefinitely. Local holdout prediction is
no longer the bottleneck: E2d is modest and loses persistence on two configs;
E3b is the clearest positive signal (contact-conditioned support-plane regions
beat persistence/best-axis/shuffled controls on all worlds) but planes are still
an explicate chart projection and have free fit parameters. Production parity
stays frozen (canonical bundles default-off for motif rendering; truth closure
unrefreshed until real gates pass). Run bounded sandbox experiments with
explicit world-level falsifiers before any mainline HM6/HM7/HM8 promotion:
- **E3c (primary):** export fit-only support-plane regions through
  `rheo-dzog` bridge, pack into sandbox HSEED4, report plane count/coverage,
  verify byte-identical roundtrip and canonical free-roam parity, and test
  held-out view geometry rather than only point residual. Falsifier: parity
  regression or no structural/held-out geometric gain.
- **E2e (bounded):** carry the E2d continuous local-pattern arm into a
  diagnostic planar-chart render and score L2/L3 against baseline `.7003`
  visual / `.2055` SSIM / `.1696` edge with copy-footprint/no-page-replay
  controls. Falsifier: no structural lift.
- **Synthetic unified-world sandbox:** a known-rule synthetic world with
  paired 2D/3D projections, an animated level asset and a roaming entity under
  interventions, testing one contact/order/beable law end-to-end (synthetic
  G3) before more real-video renderer work.
- **G3 data blocker:** acquire real paired observed intervention records;
  `predicted_only` cannot promote. Do not tune thresholds, do not chase
  showreel/performance, and record every sandbox loser with artifact + digest.

### Harmonious path assertion and next steps (2026-12-20)

**Assertion.** Inspired by `../The_Undivided_universe.md`: one undivided
pre-space contact/order field, many lawful projections. Geometry, appearance
and process are projections of the same contact/order state — not Cartesian
primitives. Explicate charts (motif bands, tangent/support planes, cosine
modes) are measurements/boundary conditions; never the generative law. The
synthetic exact and partial-observation raster sandboxes validate the
projection/intervention protocol (paired 2D/3D, periodic asset, roaming
excitation, contact-edit branch, fitted rate `.2146` vs true `.22`); E3b/E3c
validate fit-only support charts and deterministic HSEED4 parity; E3d/E3e
falsify infinite/radius planes; E2c/E2e/planar-order falsify local/fixed-basis
appearance. Therefore: geometry must come from a connected support/visibility
or TSDF contact field; appearance must come from global order-conditioned
field projection (not local patch/DCT interpolation); process is contact
transport on one shared clock; production stays default-off until L2/L3,
free-roam parity and real paired observed counterfactuals (G3) pass.

**Next controlled experiments (in order).**
1. **E4h — rich support-form unification (completed).**
   `ArchQuad` → rich `FormSpec` (`FormAppearance`) → support carrier now
   shares one exact primitive; Q2 10143 forms → 9596 triangles with exact
   default frame parity on still/hidden poses, free-roam 9/9 both worlds,
   L2/L3 at default baseline (floors still red). Report `5c4bfce1a2be`;
   monitor `ba51d5c1b221` fails only Q2 MAE; core 112/112, bridge 6/6,
   dzog-play lib 195/195. **E4i (completed)** propagates measured material
   pset spatial/order forms into inferred architecture, restores smooth-panel
   microrelief on flat single-cluster measured supports, and adds vertical
   inferred-quad bevel relief while keeping observed and horizontal supports
   exact; Q2 L2 `.6138`/L3 `.3018/.3551/.1605` (honest slight L2 dip, floors
   still fail), Pac refusal unchanged, report `46b0376c5782`, player
   `19055d548fdd`, monitor `3f91411c3084` fails only Q2 MAE. Keep off; next
   unresolved: global appearance/order structure for L2/L3 and G3 paired
   observed counterfactuals.
   **Plan adjustment (Bohm–Hiley §15.10 contact-matrix ontology, next):**
   Stop patching two Cartesian ontologies (observed shell vs generated room
   nodes). Compile one **ContactField** from seed/observed biome: extended
   regions carrying measured p-set invariants (plane geometry, materials,
   order, feature/radiance measures), sparse contact matrix `C_ij` with
   portal/extent/dihedral/level/motor transforms. Observed and inferred are
   projections/unfoldments of that one field: locally connected observed
   regions project measured shell; continuation unfolds connected regions
   through measured motors; incomplete/over-connected contacts become a
   labelled implicate horizon, never fabricated room boxes. Observer walk spine
   derives from the same field. Box-node centroid alignment is deprecated as
   primary fix (diagnostic only). Verification first: core contact-field
   unfold sandbox must pass exact irregular contact matrix/unfold, jitter
   within tolerance, and reject generic-room, shuffled-contact and dense
   enfolded-contact controls; dual field/region transform must roundtrip.
   **Verified direction (contact-field coherence sandbox, 2026-12-20):**
   `contact_field_unfold_sandbox` passes **9/9**, digest `d7b109249198`:
   exact irregular unfold center RMSE `4.4e-16`, yaw RMSE `1.6e-16`, p-set
   error `0`; coherent measured-noise field free-roam view MAE `.00115` vs
   recorded `.00076`, edge IoU `.769` vs `.889`; generic room-box fallback
   center RMSE `.553`, yaw `.314`, p-set `.178`, free-roam view MAE `.0733`,
   edge IoU `.024` (fails); observed-only replay free-roam MAE `.276`, edge
   IoU `0` (fails); shuffled motors refuse cyclic closure; dense/enfolded
   contact (`max_degree 7`) refuses chart/horizon; dual field/region transform
   round-trips contact/p-set at `~1e-15`. Synthetic suite `78d2d47270a1`
   (9 sandboxes); monitor `a1ad12e7550c` fails only Q2 MAE.
   **E4j–E4m coherence recovery ladder (next):**
   - **E4j — continuation coherence decomposition (completed):**
     `scripts/continuation_coherence_probe.py` (report
     `/mnt/storage/opencode/e4j_probe/e4j_report.json` digest
     `dec2537b6597`, synthetic selftest 10/10) labels canonical walk frames
     from the warmup-shifted trace handoff (Q2: 7 observed / 3 transition / 13
     inferred; gate sample 5/2/9 = 56% inferred; Pac: 0 observed / 23
     inferred). Q2 observed→inferred L2 visual `.706→.567`, L3 I1
     `.338→.269`; matched-source mean/std ratios fall from `.819/.789`
     observed to `.767/.389` inferred (transition `.945/.326`) — inferred
     frames are too dark and ~2.5x too flat. Q2 inferred best-match source
     indices stall at 0/1 (13 frames, 2 distinct). Dense manifest source pool
     (300 frames) control arm measures L2 `.6714`, L3
     `.3503/.4426/.1605`, retention `.959` vs sparse work-pool `.6138`,
     `.3018/.3551/.1605`, retention `.633`; the sparse `work/frames` pool
     understates identity/retention and must be kept distinct from dense
     source evaluation (do not change the frozen gate without a ledger
     control).
   - **E4k — contact-field continuation (in progress, supersedes box-node alignment):**
     `rheo_dzog::contact_field::compile_contact_field` now compiles the measured
     seed biome into one `PreSpaceComplex` with 16 measured p-set channels
     (extents/aperture/openness/portals/light/material luma+chroma/emission)
     and the measured adjacency/portal contact matrix; 2 unit tests pass
     (synthetic exact channels/contacts and canonical seed roundtrip). Probe
     `/mnt/storage/opencode/e4k_probe/contact_field_probe.json` digest
     `cd1ca46239b2`: Q2 10 regions / 40 directed entries (41 measured contact
     records), max degree 7, locally connected(8), 3 contact motors, 182 seed
     motors; Pac 3 regions / 1 contact relation (2 entries), degree 1,
     disconnected region 2 honestly refused as horizon. Critical finding:
     the existing spectral `local_chart` on the compiled Q2 contact graph
     returns dimension 1 (first nonzero Laplacian eigenvalue simple), not a
     3D spatial unfolding — spectral degeneracy is not a sufficient spatial
     unfold law; next must compose the measured transition motors/portal/
     dihedral transforms and region extents into the contact field rather
     than relying on Laplacian degeneracy. **Measured-unfold probe** (digest
     `bb6ac49fc7f9`, unit test synthetic motor unfolds 2 regions exactly and
     missing motor yields horizon): Q2 has only 3 measured contact motors,
     none incident to region 0, so measured-only unfold reaches 1/10 regions
     with 4 immediate horizon edges; Pac reaches 1/3 with 1 horizon edge
     (0 contact motors). This is the honest measurement gap: seed biome
     contacts lack spatial frame transforms for most edges; next extract
     measured region/contact frames (plane-normal/portal/extent/observer
     motion) at seed build, not synthesize them from Laplacian degeneracy.
     Then align observed shell atoms to ContactField regions and project
     continuation geometry/appearance from the same field;
     incomplete/over-connected contacts stay labelled horizon; remove generic
     room-box fallback. **Root measurement finding** (probe digest
     `b3718e48bd9e`): seed atom materials and biome/feature materials are
     disjoint (`atom_biome_material_overlap=0`; Q2 atoms 18 materials vs biome
     14, Pac 10 vs 10); Q2 measured motor edge coverage is only `3/31 =
     0.0968` (Pac `0/1`), so observed shell atoms cannot yet be assigned to
     ContactField regions or contact frames. **Material identity / atom
     support (probe digest `5aabe8eda570`):** measured appearance
     correspondence now maps every atom palette material to a measured biome
     material (Q2 18 mapped, squared albedo+form distance mean/max
     `.0286/.2243`; Pac 10, `.0181/.0553`), but material p-sets alone cannot
     localize shell atoms to video-theme regions: Q2 assigns `15` atoms /
     `1218` ambiguous / `10` unassigned; Pac assigns all `341` by unique
     material yet region centroids intermix (`rms 1.66–2.25` m within `~1` m
     of each other). Atom→region assignment therefore needs measured spatial
     frames, not material equality.
     **Contact graph, inverse law and cycle coherence (probe digest
     `5aabe8eda570`):** all measured biome contacts now enter the contact
     matrix symmetrically (legacy top-4 region slots no longer truncate the
     graph): Q2 has 41 measured pairs → 82 directed entries, max degree 9,
     which exceeds the local bound 8 and is honestly refused as an
     over-connected horizon (the earlier max-degree-7 result was a slot
     truncation artifact). Pac has 1 contact relation → 2 entries, max degree
     1, region 2 isolated/horizon. Fixed measured-motor inversion to
     `t_inv = -R(-yaw)t` (old sign error broke nonzero-yaw roundtrips) and
     added cycle-closure reporting (center/yaw error over already-posed
     edges). Q2 measured unfold from region 2 reaches `3/10` regions `{2,8,9}`
     with `18` horizon edges and `4` cycle checks at `0` center/yaw closure
     error; Pac still reaches `1/3` with `1` horizon edge. Real seed motor
     coverage remains `3/41` Q2, `0/1` Pac.
     **Production synthetic sandbox (verified):**
     `contact_field_coherence_sandbox` passes **12/12**, digest
     `2c589c291201`, through the actual production
     `compile_contact_field`/`unfold_measured_geometry` path with `4`
     recorded + `6` free-roam camera positions: exact center RMSE
     `2.83e-7`/max `4.60e-7`, yaw RMSE `1.21e-8`, pset error `1.24e-8`, `17`
     cycle checks max `9.83e-7`, horizon `0`; exact recorded/free view MAE
     `8.06e-9`/`1.53e-8`, edge IoU `1.0/1.0`; coherent measured noise
     recorded MAE `.000765`/IoU `.889` vs free `.001148`/`.769`; generic
     room-box center RMSE `.553`/yaw `.314`/pset `.178`, free MAE `.0733`/IoU
     `.0238`; observed-only replay reaches `1/8` with horizon `3`, free MAE
     `.276`/IoU `0`; missing incident motors reach `7/8` with horizon `3`;
     perturbed motor cycle measures center error `.500`; dense max degree 7
     refuses the local chart at bound 3; support frames (`24`) and a
     non-identity `BiomeFrame` (scale `.5`, 90° yaw, nonzero origin) carry
     exactly (`frame_center_extent_error 0`, `frame_normal_error 0`, gauged
     center max `2.67e-7`, yaw max `2.38e-8`, cycle center max `4.92e-7`);
     observed shell aligns to measured support frames (`32/32` atoms matched,
     plane distance max `2.18e-7`, normal angle max `0`, `4` atoms per region).
     **Measured support frames and scene gauge (canonical probe digest
     `fdbc80fb3f43`):** `BiomeRegionDetail.support_frames` now carries
     measured world-space support plane frames (center/normal/extent/material
     mapped through the explicit world material map) and `BiomeFrame` carries
     the measured evidence→scene similarity `scene = scale·(R·evidence −
     origin)` on the biome, populated from the bundle's `scene.observed.frame`
     during seed build/unfold; `ContactField` transforms support frames and
     measured motor translations into scene gauge so frames, motors and
     observed shell atoms share one frame. Rebuilt canonical Q2/Pac bundles
     use the fixed observer camera y-axis (`observer_view_pose` flips the
     camera y row because evidence quaternions carry +y up while pixel rows
     grow downward; synthetic unit test), the unified enfold reflectance law
     (`material_from_radiance` now applies the same `2.2` chroma expansion;
     Q2 56 materials / 38 world materials, material distance mean/max
     `.0326/.1507`), and deterministic dominant-wall RANSAC inlier selection
     (wall band `9` support frames across `3/10` regions `2,8,9`; Pac `0`
     planar). Production `shell_alignment` now aligns geometry-first (plane
     `.10 m`, normal `.30 rad`, inside measured extent) and reports material
     agreement separately: Q2 matches `38/1243` (`region 8:1`, `region 9:37`)
     with only `3` material-mapped matches, `1205` unmatched horizon; Pac
     matches `0/341`. Geometry-only best plane distance mean `.218 m`, normal
     angle `.964 rad`, in-extent `.402`. Remaining honest gap: support frames
     cover only `3/10` regions and one dominant plane per support, while
     material p-set correspondence still collapses atom palette entries, so
     observed-shell alignment and projection from this one field remain next.
     Canonical rebuild digests: Q2 observer/world `b9aa132e`, closure
     `84bdb69a`; Pac observer/world `e3de490e`, closure `9f3ae60c`. Diagnostic
     finding: forcing `residual_ok` alone yields `observed_nodes=0` (10203
     quads all inferred extension; L2 `.6171`, L3 `.2989/.3484/.1583`) — the
     dual ontology is the blocker, not the gate.
   - **E4l — measured global order/radiance closure (next):** build-time
     rectified `AppearanceOrder` grids/harmonics/palette/field for all observed
     materials (currently ~2/14 rich, rest flat); measured feature screen/
     emissive radiance and region light pools targeting matched-source
     mean/std ratios ~1 (not `.77/.39`); keep observed start untouched. Probe
     finding: `RHEO_FIT_LIGHT_CONTRAST` 5/20/50 and ambient 2 do not raise
     hidden contrast (`std 16.4→14.9` at lc5; lc20/50 refused) — contrast loss
     is structural/emissive radiance, not an exposure knob.
   - **E4m — synthetic coherence ladder (contact-field free-roam verified):**
     `contact_field_unfold_sandbox` 9/9 digest `d7b109249198`; production-path
     `contact_field_coherence_sandbox` 12/12 digest `2c589c291201` (4
     recorded + 6 free-roam cameras; exact, coherent-noise, generic,
     observed-only, missing-motor horizon, inconsistent-cycle,
     dense-contact and support-frame/gauge controls); suite includes both and
     passes digest `ec5e1cfb9a96`; `rheo-holomovement` 113/113, `rheo-dzog`
     615+11+1+1 pass, `dzog-play` lib 195/195; keep 9/9 free-roam and
     default/carrier parity green; no threshold lowering; G3 blocked.
     Review media: `out/1415_contact_field_coherence_contact.png`,
     `out/1415_contact_field_coherence_review_4s.mp4` (760×230, AV1 Main
     yuv420p + AAC stereo 44.1 kHz, 4.0 s).
2. **Partial-observation multi-entity/occlusion (completed).** Exact paired
   2D/3D controlled pass + video `1405`; partial/noisy/occluded 10-region
   fitted sandbox pass (`74bf07aead10`). Next add hostile/asset interaction
   controls and multi-entity hidden-state recovery to the video sample.
3. **Planar contact/order field closure (next unresolved).** Local kNN, global
   cosine and local 16×16 observed-tile sandbox (`L2 .792`, L3 SSIM `.311` /
   edge `.279`, still below `.50/.45` floors) fail render-level structure; next
   planar candidate must derive global contact/order structure rather than
   patch/basis interpolation.
4. **E4 — production seed rebuild and parity (completed).** Rebuilt Pac-Man and
   Q2 bundles pass HSEED4 roundtrip and free-roam 9/9 only with motif rendering
   opt-in; default-off gate preserves canonical parity. Refresh truth closure
   only after real evidence.
5. Keep G3 explicitly blocked until observed counterfactual pairs exist; no
   `predicted_only` promotion.

**Resume commands.**
`cargo test --profile fast -p rheo-holomovement`; `python3 scripts/chart_closure_span_probe.py`;
`python3 scripts/motif_chart_probe.py`; `python3 scripts/tangent_chart_holdout_probe.py`; `python3 scripts/motif_context_coupled_probe.py`; `python3 scripts/motif_local_pattern_probe.py`; `python3 scripts/support_plane_holdout_probe.py`;
`python3 scripts/coherence_levels_gate.py --world pacman_30 --frames-dir <run> --manifest <manifest> --ledger /mnt/storage/opencode/coherence/pacman_30/observed_span_full/ledger.json --out <json>`;
`python3 scripts/free_roam_gate.py --bundle <bundle> --manifest <manifest> --out <json>`.
Warm the GPU shader cache with `demo3d --fixture` before render tests if needed.

**Decision.** The current product is a classical-explicate prototype wearing
the book's vocabulary. `out/1395_q2_clean3_observer_face_6s.mp4` passes observed
coherence (Q2 ledger `257fabf54597`, I1–I5 green, free-roam reachable `1.0`,
nine checks) but is ~2 s observed-page playback followed by a dark generic
inferred room; X6.7d visual identity still fails (Q2 palette `.553`, motif
`.391`; Wolf visual `.462`). Measured root causes: `RoomRenderer` is
deferred/raster/BVH/GI over Cartesian primitives; `bohm.rs` is an unused
two-slit toy; `HolonRegion` is a cell/plane table; `C_ij` is distance-weighted
atom adjacency, not dual pre-space contact; `FieldFrame` defaults identity;
`dzog-gen` is 2D colour clustering plus a chamber/planar kit; the green
ontology sweep only greps removed role/transport branches. HV2 replaces the
foundation with the executable ontology/mathematics of the book: one
holomovement state, pre-space p-set/contact complex, Clifford density element,
one propagator/transformation algebra, active information/quantum potential,
whole configuration charts + super-implicate field functional, and observers as
idempotent projections. It is a discrete/GPU-effective realization at the
declared book level, not a claim of Planck-scale physics or consciousness.

**Core laws (all must become executable gates, not prose):**

- `ψ = R e^{iS/ħ}`; `Q = -(ħ²/2m)∇²R/R`; `p = ∇S`; continuity; `Q` and
  guidance form-invariant under `ψ→cψ`; energy belongs to beables (§3).
- joint configuration `Q`; common pool = objective whole; factorization
  separates `Q`; no collapse — empty channels/potentiality, channel
  bifurcations, limit-cycle families, capture/fission–fusion (§4–§6).
- nonlocal correlations without signalling; contextual spin current/Dirac
  density element; emergent classicality `Q→0` + decoherence; one preferred
  succession order for nonlocal beables, covariant manifest statistics (§7–§8,
  §10, §12); optional labelled stochastic osmotic/diffusion extension (§9).
- bosonic field beables `(φ,π)`, wave functional `Ψ[φ]=R e^{iS/ħ}`,
  super-quantum potential `Q[φ]`, normal-mode coupling, coherent-state
  classical limit, emergent quanta (§11, §15.11).
- propagator `K` more basic than differential equations; `T^n`/superposition/
  noncommuting generators; left/right ideal density element `ρ=ψ_L ε ψ_R`;
  idempotent propagated projections `P_R`, pure state stays pure; one clock
  (§15.3–15.9).
- pre-space p-sets `e_i^p=∫_{R_i}φ^p dμ` (15.21), dual field/region transforms
  (15.22–15.24) preserving invariant pairing (15.25), contact matrix `C_ij`
  complex under enfoldment, locally-connected reduction gives explicate
  geometry, irreducible/implicate `C` refuses forced local grid (§15.10).
- recursive order hierarchy (similar differences/different similarities) and
  two-way implicate-order hierarchy; limited mirror/no finality (§15.6, §15.11–13).

### HV2 phases (open until gate + seeded controls green)

- [x] **HM0 — Baseline audit and contract freeze.** Run/archive
  `holomovement_audit_gate.py` on current HEAD; freeze `out/1395` baseline
  (observed span, I1–I5, free-roam, visual identity fail, truth ledger);
  create `crates/rheo-holomovement` types and exact reference skeleton; add HV
  gates/ledger schema. *Gate:* audit lists every Cartesian/legacy authority and
  unbacked Holomovement claim with hashes; new conformance gate red with seeded
  mutants. *Falsifier:* relabeled current engine passes; claim lacks digest.
  *Progress (2026-12-19):* `scripts/holomovement_audit_gate.py` + baseline
  `/mnt/storage/opencode/truth_closure/holomovement_audit.json` (schema
  `rheo-holomovement-audit/1`): **red 15 legacy witnesses** across 7 categories
  (`cartesian_renderer` 4, `cell_plane_table` 3, `chamber_closure_kit` 1,
  `colour_clustering_world` 2, `identity_frame_default` 1, `seed_scene_record`
  2, `toy_quantum_potential` 2), digest `35ca53b4a6c8`; self-test kills every
  seeded category; baseline hashes frozen for `out/1395` (`6da1b474de66…`),
  Q2/Wolf/Doom/Raptor coherence, free-roam, visual identity, ontology sweep
  and truth ledger. New pure crate `crates/rheo-holomovement` added to the
  workspace; no legacy authority removed yet (by design). *Current audit after
  HM3 bohm product bridge:* legacy witnesses `15 -> 13`, digest
  `a1d681ddf2d8` (`toy_quantum_potential` witnesses removed).
- [x] **HM1 — Pre-space complex, p-sets and contact algebra.** Implement
  extended `RegionChart`, `PSet`, `ContactMatrix`, `DualTransform`,
  `OrderHierarchy`, locality/horizon reduction, projective→affine→metric chart
  extraction, deterministic codec. *Gate:* exact 15.21–15.25 dual invariance;
  locally-connected lattice recovers chart; irreducible/curved C refused;
  seeded mutants fail. *Falsifier:* contact table is decoration, points/grid
  remain primitive, nonlocal C forced local.
  *Progress (2026-12-19):* `rheo-holomovement` `prespace.rs`/`complex.rs`/
  `order.rs`/`projective.rs`/`propagator.rs`/`channel.rs`; **18/18 tests
  pass** (`cargo test --profile fast -p rheo-holomovement`). Exact dual pairing
  invariant under `α ⊗ M` (`<1e-10`), local 4×4 grid contact extracts a
  dimension-2 spectral chart (`neighbor_distance_cv` finite), all-to-all dense
  contact refuses with `NotLocallyConnected`, deterministic JSON codec round
  trips same digest, contact mutation moves digest, OrderHierarchy uniform/
  quadratic/scale-invariant tests pass. Projective ray/gauge tests, causal
  unfold/adjoint round-trip, and channel-dilation provenance schema tests also
  pass. *HM1 completion (2026-12-20):* `chart_geometry` extracts projective
  rank 3 -> affine dimension 2 -> positive-definite metric Gram form from the
  local grid chart; `DualTransform::apply_to_contact` yields `C' = M^-1 C
  M^-T` producing dense complex contact, and inverse transform restores local
  contact (`<1e-9`), with diagonal contact entries supported for duality;
  **54/54 core tests pass**. R1a connection/holonomy remains research lane.
- [x] **HM2 — Propagator, transformation algebra, Clifford density element.**
  Implement one `T`/Green propagator, partial groupoid composition,
  noncommuting generators, complex superposition/interference over left/right
  ideals, idempotent `P_R`, `unfold`/`enfold` adjoints, `ψ_L ε ψ_R` density
  element, observer idempotents, one clock. *Gate:* algebra identities,
  interference differs from mixture, `P²=P`, `T†T=I`, pure-state preservation,
  Clifford current/observables; seeded mutants fail. *Falsifier:* per-object
  update, probability-mixture proxy, collapse reset, identity frame default.
  *Progress (2026-12-19):* `Propagator` compose/unitary/`unfold`=`Tψ`/
  `enfold`=`T†ψ` with inner-product adjoint; `algebra.rs` partial `GroupoidElement`
  composition/associativity, noncommuting generator commutator, coherent
  superposition interference vs cancellation, idempotent `ProjectionOperator` +
  `ObserverIdempotent` and propagated `T P T†` pure-state check; `density.rs`
  `CliffordDensityElement` `ψ_L ε ψ_R` with validated idempotent epsilon,
  expectation/unitary propagation, and `DiracSpinor` timelike current/velocity;
  `clock.rs` one `HolomovementClock`. *HM2 completion (2026-12-20):*
  `clifford.rs` adds the full 16-blade Cl(3,0,1) `PgaDensityElement`
  (`ψ_L ε ψ_R`), idempotent `ε=(1+e1)/2`, rotor conjugation, grade-resolved
  observables and projective density/current `(scalar, grade-1)` recovery;
  coherent left/right ideal superposition is tested to differ from the
  positive mixture. `ContinuousGenerator` constructs Hermitian Cayley/Green
  propagators (`T†T=I`); semigroup powers `T^m T^n=T^{m+n}`, partial groupoid
  associativity, noncommuting order difference, interference vs cancellation,
  `P²=P` and propagated pure-state preservation all pass. **59/59 core tests
  pass**.
- [x] **HM3 — Active information and quantum potential core.** Implement state-
  derived `R,S,Q`, guidance/current, continuity/equivariance, spinor/Dirac
  current, form-not-amplitude scaling, node/density-phase handling,
  phase/AB-like topology, energy ledger, optional labelled stochastic osmotic/
  diffusion layer; replace toy `bohm.rs`/`pilot.rs` authority. *Gate:* two-slit
  bunching vs linear control; ×2 amplitude leaves paths/Q unchanged; phase
  topology moves interference; stochastic relaxation to `P=|ψ|²`; spinor/
  contextual singlet tests; no-signalling. *Falsifier:* Q/guidance amplitude-
  dependent or hand-supplied; phase dropped; collapse primitive.
  *Progress (2026-12-19):* `active.rs` `ComplexField` computes state-derived
  `ψ*∇ψ/|ψ|²` guidance, form-only `Q=-½∇²R/R` with relative node floor,
  osmotic `D∇ρ/ρ`; tests prove projective scale/phase invariance `<1e-10`,
  form sensitivity, phase-gradient match, zero-density safety, diffusion
  proportionality. `two_slit.rs` ports core reference: guided beables bunch
  (contrast `>0.45`, > linear control by `>0.25`) while linear control stays
  uniform; Q scale/phase invariant; AB flux is 2π-periodic and π shifts
  fringes. **Exact HM3 laws now green in core:** loop phase winding quantized
  (`0 / ±2π / ±4π`), stochastic finite-volume relaxation reaches `P→ρ=|ψ|²`
  with mass conserved `<1e-9` (initial→final L1 `<0.2×`), energy ledger
  `H = K_phase + V + Q` exact to test tolerance, two-qubit singlet contextual
  correlations `-a·b`, CHSH `>2.8`, isotropic marginals and local
  no-signalling `<1e-12`, conditional opposite-B context. Remaining:
  replace legacy `bohm.rs`/`pilot.rs` on product paths (HM5/HM6 integration).
  *Product bridge landed (2026-12-20):* `rheo-dzog::bohm` is a thin f32 adapter
  over `rheo-holomovement::two_slit`; `pilot.rs::TwoSlitPilot` now calls
  `rheo_holomovement::two_slit::guidance` directly (no local Q/pilot formula).
  `rheo-dzog` 603 tests pass, `dzog-play` 190 pass; all four canonical
  free-roam gates pass; audit witnesses `15 -> 13`. *HM3 completion
  (2026-12-20):* toy authority removed (`bohm.rs` only f32 adapter to core
  `two_slit`; `pilot.rs` calls core guidance directly), all exact active-info
  laws pass (two-slit bunching/linear control, projective Q/current scaling,
  node safety, AB phase/fringe topology, stochastic relaxation, energy ledger,
  contextual singlet/no-signalling/CHSH).
- [x] **HM4 — Whole configuration charts and super-implicate field functional.**
  Implement active `WholeChart` factors with coupling/separation tests and
  truncation bounds; normal-mode wave functional, `Q[φ]`, coherent/Gaussian/Fock
  sectors, classical field limit, higher-order two-way coupling hook. *Gate:*
  exact small-N entangled reference (correlations/no-signalling/contextual
  spin); factorization decouples only within bound; bosonic ground/coherent/
  classical limits and two-slit/Pfleegor interference; truncation error reported;
  seeded mutants fail. *Falsifier:* independent fields/per-object timers,
  rigid intrinsic spin, amplitude-threshold proxy, silent truncation.
  *Progress (2026-12-19, whole/gaussian/fock):* `whole.rs` `WholeChart` joint complex state over
  active configuration factors with split matrix, reduced density/purity,
  Schmidt rank, factorized detection, and explicit rank-k projection returning
  `TruncationBound { achieved_rank, residual_norm, relative_residual }`;
  tests pin product rank1/purity1 exact, Bell/GHZ rank2 with rank-1 residual
  `1/√2` and exact rank2, random state rank-1 residual equals actual projection
  error, rank-2 exact. `field_functional.rs` `ModeFieldFunctional` coherent/
  Gaussian normal modes: ground state static/local `Q=Σω/4`, zero momenta;
  coherent `|Q|/E` falls from `.167` at α=1 to `.000975` at α=16; invalid
  modes rejected. Core suite **45/45 tests pass**. Remaining HM4: explicit
  multi-mode super-Q nonlocal coupling, Pfleegor-Mandel/interference mode
  superposition, higher-order two-way coupling hook, and Fock/non-Gaussian
  sector with certified truncation.
  *Progress (2026-12-19, HM4 core laws complete):* `field_functional.rs` adds
  `GaussianFieldFunctional` with symmetric PD precision matrix and exact
  `Q=-½Σ[(Aq)_i²-A_ii]`; diagonal precision is additive/local, off-diagonal
  precision has nonzero mode coupling/mixed derivative and rejects non-PD
  mutants. `SingleQuantumMode` Pfleegor–Mandel superposition has total
  occupation 1, half/half occupations, detector phase interference `1/0.5/0`.
  `FockModeState` non-Gaussian/Fock superposition and coherent expansion with
  certified `FieldTruncationBound` (residual and relative residual; cutoff
  errors/zero-tail mutations rejected). `whole.rs` two-way `TwoWayCoupling`
  exchange hook validates both directions. **49/49 core tests pass**; HM4
  kernel is ready for HM5/HM6 integration.
- [~] **HM5 — Explicate projection renderer + GPU Holomovement kernel.**
  Implement sparse active pre-space `RegionChart` atlas, complex/Clifford p-set
  and mode storage, one propagator update, observer conditional-projection
  visibility/radiance/material/appearance; preserve observed face/pages on
  observed regions only; demote old renderer to `ClassicalLimitProjection`
  derived from same state, then delete separate authorities after parity.
  *Gate:* observed-pose `0 px` parity against frozen 1395/Q2 faces, fixture
  parity, classical-limit residual recorded, no second authority/role/identity
  default, p95 ≤16.7 ms at 1080p target, window/headless parity. *Falsifier:*
  old Cartesian pipeline writes independently; observed page leaks to inferred;
  projection is relabeled shader; cost scales with emitters/objects.
  *Progress (2026-12-20):* `dzog-play` reads a bundle `holomovement` section
  when present, decodes `HolomovementSeed`, and reports its digest/p-set
  summary in the world summary. **Rendered held-out projection pass landed:**
  `core_display_target_from_observed_world` projects the core p-set channels
  (weighted light mean/contrast) into a bounded display mean/contrast
  correction (`play.rs`, strength `0.55`, 6-frame inferred handoff ramp,
  observed playback untouched); `cargo test -p dzog-play` **191 tests pass**.
  Fresh canonical free-roam reports (backup
  `/mnt/storage/opencode/truth_closure/backup_freeroam_pre_core_projection/`)
  all pass nine checks and improve held-out continuation p-set similarity:
  Q2 `.7830 -> .7837`, Wolf `.8138 -> .8943`, Doom II `.8669 -> .9219`,
  Raptor `.7443 -> .7782` (average `.8020 -> .8445`). *Chroma p-set
  projection (2026-12-20):* bridge adds channel 10 = region material
  saturation (11 p-set channels); `CoreDisplayTarget.saturation` drives a
  first-frame domain-reference luma-preserving saturation projection (luma
  strength `0.55*ramp`, chroma `0.55`, no per-frame renormalization). Fresh
  canonical free-roam reports (backup
  `/mnt/storage/opencode/truth_closure/backup_freeroam_pre_chroma_projection/`)
  pass all nine checks and improve continuation p-set in **all four** domains:
  Q2 `.7837 -> .7843`, Wolf `.8943 -> .8976`, Doom II `.9219 -> .9233`,
  Raptor `.7782 -> .7954` (average `.8445 -> .8502`). *GPU projection pass
  (2026-12-20):* `rheo-dzog-render/src/holomovement_projection.{rs,wgsl}` owns
  the per-pixel core projection as a three-pass WGSL compute pipeline (core
  luma mean/contrast + saturation partial reduction, stable first-frame
  saturation reference/factor, luma-preserving saturation transform);
  `dzog-play` calls the GPU pass instead of the CPU pixel loop. All four
  canonical free-roam gates pass nine checks with portal frames byte-identical
  to the CPU path (max pixel diff `0`; fresh reports backed up under
  `/mnt/storage/opencode/truth_closure/backup_freeroam_pre_gpu_projection/`);
  `truth_closure` movement `c91bc58b6276`. *Explicit observer page frame
  (2026-12-20):* `FieldPageTable::new`/`FieldScene::new` now require an
  explicit data-anchored `FieldFrame` derived from the level bounds center;
  `pages.rs` no longer defaults an authoritative identity frame. Audit legacy
  witnesses drop **11 -> 10** (digest `225ef6e77947`). *Core observer
  projection (2026-12-20):* `rheo-holomovement/src/projection.rs`
  (`ObserverDisplayProjection`, `project_observer_display`,
  `pre_space_display_observer`) projects observer visibility, luma,
  contrast, material luma and saturation from the shared 11-channel p-set
  complex; `holomovement_bridge::core_display_target_from_observed_world`
  now consumes that core projection. Core suite **64/64 tests pass**; fresh
  canonical free-roam reports are byte-identical (all nine checks pass).
  *Per-region core surface projection (2026-12-20):* `ObserverDisplayProjection`
  now carries per-region `visibility`, `radiance`, `material_luma`,
  `saturation` and observer-weighted `contact_support` (`RegionProjection`)
  with contact-edit sensitivity tests; core suite **68/68 tests pass**.
  *HM6 contact-closure projection (2026-12-20):* the legacy
  `unfold_planar_continuation` wrapper is replaced by `unfold_contact_closure`;
  it projects the observed `SeedBiome` through `pre_space_from_biome` and core
  `project_observer_display`, using the core material gain for inferred
  luminaire accent and refusing invalid biome closure. Audit witnesses drop
  **10 -> 9** (digest `18936bb19d11`, `chamber_closure_kit` category removed);
  `rheo-dzog unfoldment` **95 tests pass**. Residual geometric plan stamping
  still uses the observed-contact region complex rather than full inverse
  geometry replacement. *Core cell/contact algebra (2026-12-20):* the pure
  provenance law (`Origin`/`ProducerRelation`/`ProvenanceRecord`) now lives in
  `rheo-holomovement::provenance` (re-exported at the legacy
  `rheo_dzog::provenance` path), and `HolonPlane`/`HolonRegion`/`HolonContact`
  plus wedge/subdivision algebra moved to `rheo-holomovement::cell` with core
  `RegionChart`/`PSet` projection bindings and contact-weight conversion.
  `holon.rs` re-exports the core types. Audit witnesses drop **9 -> 6**
  (digest `57f271c5bf2e`, `cell_plane_table` category removed); core suite
  **78/78 tests pass**, `rheo-dzog holon` **25 tests pass**. *Core seed atom
  migration (2026-12-20):* `SeedPlane`, `SeedHeat` and `SeedAtom` moved to
  `rheo-holomovement::atom` with validation/heat tests and are re-exported
  from `rheo_dzog::implicate`; audit witnesses drop **9 -> 5** (digest
  `18bebf02853d`, only `SeedBiome` remains in `seed_scene_record`). Core
  suite **79/79 tests pass**. *Propagated observer projection (2026-12-20):*
  core `project_observer_display_propagated` evolves the observer dual-pairing
  field through the shared contact Hermitian Cayley propagator before
  projecting visibility/radiance/material channels; tests cover `steps=0`
  parity, unitary evolution and contact-edit sensitivity. Core-seed bundles in
  `dzog-play` use the propagated display target (packed Q2 test bundle passes
  9/9 checks, p-set `.7843`, actions `16.413`); legacy bundles remain
  byte-identical (`b9d9eb2033e7`). Core suite **81/81 tests pass**. *HSEED4
  production packing (2026-12-20):* `dzog-gen observe` writes
  `work/holomovement_seed.hseed4` and packs the binary content-addressed
  envelope into the bundle `holomovement` section; `dzog-play` decodes both
  HSEED4 and legacy JSON seeds in its world summary. Packed-seed Q2 free-roam
  checks keep passing (`.7858`, actions `16.2172`). *Core biome container
  migration (2026-12-20):*
  `SeedBiome` is now the engine specialization of generic core
  `rheo-holomovement::biome::SeedBiome` (source/observer digests, p-set
  region/contact/motor/object records, merge policy, core summary and stable
  JSON shape); conversion/validation methods are `SeedBiomeMethods`. Audit
  witnesses drop **5 -> 4** (digest `b18db0c62c67`, all remaining are
  `cartesian_renderer`); core suite **80/80 tests pass**, `rheo-dzog
  implicate` **14 tests pass**, `dzog-play` **191 tests pass**. *Core GPU
  atlas (2026-12-20):*
  `rheo-dzog-render/src/holomovement_atlas.rs` packs `HolomovementSeed`
  region charts/p-sets/contacts into deterministic storage lanes and uploads
  `CoreAtlasGpu` buffers with digest/byte-size tests; `dzog-play` uploads the
  atlas for bundles carrying a core `holomovement` section (legacy bundles
  unchanged). *Classical-limit demotion (2026-12-20):* legacy
  `RoomRenderer` is demoted to `ClassicalLimitProjection` (compatibility alias
  retained), its primary pipeline field is renamed and WGSL entry points are
  `classical_limit_shade`/`fs_classical_limit_primary`; the core HM5 observer
  projection, GPU display pass and GPU atlas are the explicit pre-space path.
  Audit witnesses drop **4 -> 0** (`verdict=pass`, digest `7e6bf81ce6bb`);
  canonical free-roam reports stay byte-identical and all nine checks pass.
  *Core renderer projection gate (2026-12-20):* `render_projection.rs` adds
  `CoreRenderProjection` (propagated core visibility/radiance/material plus
  direct zero-contact-step classical-limit oracle and recorded residual);
  `dzog-gen holomovement-render` and `scripts/holomovement_renderer_gate.py`
  freeze `/mnt/storage/opencode/truth_closure/holomovement_renderer.json`
  (**pass**, residual `0.000001`, digest `b3058c2601b4`; all four worlds retain
  observed region provenance). Core suite **82/82 tests pass**; truth ledger
  adds the artifact check (movement `e426c09baa43`, 13 checks; only G3 false).
  *Core lighting calibration (2026-12-20):* `CoreRenderProjection::
  lighting_calibration` derives bounded ambient/direct/material scales from
  core luma/contrast/material; `dzog-play` applies them to the classical-limit
  renderer's architecture fit and `RenderCalibration` for core-seed bundles.
  Packed-seed Q2 passes 9/9 free-roam checks and improves continuation p-set
  `.7843 -> .7855` (actions `16.2621`); legacy canonical Q2 report remains
  byte-identical (`b9d9eb2033e7`). *All-bundle core closure (2026-12-20):*
  the core projection lighting closure now applies to **all** play bundles,
  not only bundles with a `holomovement` section. Fresh canonical free-roam
  gates pass 9/9 with all-domain continuation p-set improvements:
  Q2 `.7843 -> .7849`, Wolf `.8976 -> .8981`, Doom II `.9233 -> .9246`,
  Raptor `.7954 -> .8076` (backup
  `/tmp/opencode/canonical_free_roam_pre_allbundles/`; truth movement
  `8b7e249c21f4`, 14 checks). *Core RenderCalibration path (2026-12-20):*
  *Core GPU transport pass (2026-12-20):* `transport.rs` adds
  `CoreSurfaceTransport` direct-vs-contact-diffusion visibility/radiance/
  material projection; `rheo-dzog-render/src/core_transport.{rs,wgsl}` mirrors
  the same equation on the uploaded core atlas (`CoreTransportGpu`), with a
  GPU-vs-CPU parity test `<1e-4`. `dzog-play` runs the GPU transport pass for
  core-seed bundles and drives the display target from its result: packed
  HSEED4 Q2 passes 9/9 checks with continuation p-set `.7850`, actions
  `16.2534`; canonical Q2 report remains byte-identical (`b9d9eb2033e7`).
  Core suite **83/83 tests pass**. `RenderCalibration::from_core_projection`
  derives every renderer calibration gain directly from `CoreRenderProjection`;
  core-seed bundles use it instead
  of `LightingClosure::from_seed`; second, `LightingClosure::from_core_projection`
  derives the complete renderer lighting closure (ambient, direct, bounce, sky,
  emissive, panel, wall, detail, GI/dust/relief/AO gains) from core material
  luma/saturation/contrast, replacing seed-material lighting everywhere
  downstream on core-seed bundles. Packed Q2 passes 9/9 (continuation p-set
  `.7858`, actions `16.2172`); canonical reports remain byte-identical
  (`b9d9eb2033e7`). *Core pre-space aerial-haze transport (2026-12-20):*
  `ObserverDisplayProjection` now also projects p-set openness/aperture/
  region-scale channels (5/7/2) and `CoreRenderProjection::aerial_haze_closure`
  derives the renderer's aerial in-scatter closure from them; `play` uses
  `AerialHazeClosure::from_core_projection` for all observed-world bundles
  (seed closure only as no-world fallback), replacing the classical-limit seed
  haze authority. All four canonical free-roam reports stay byte-identical
  (`f7e9116fd52d`, `7232dd525c5b`, `1f5b7ea279ac`, `f216e26d425e`) and packed
  HSEED4 Q2 passes 9/9 (pset `.7840`); six-world renderer gate passes residual
  `0.000007`, digest `7694136499b8`; truth movement `c157ee7fe35b` (14 checks,
  only G3 false). Full deletion of the classical-limit oracle and remaining
  geometry/visibility/radiance/material replacement remain open for HM8.
  *Core pre-space material/surface-form closure (2026-12-20):* p-set channels
  11..14 now carry observed global material luma/chroma and feature emission
  mean/peak in both biome and observed-world pre-space records;
  `CoreRenderProjection::material_closure` derives the luminaire/trim closure
  and `play` routes architecture surface-form compilation and the material
  uniform through `CoreMaterialClosure` built from the seed's core pre-space
  projection. Core-vs-seed closure parity is exact across all six canonical
  worlds. Canonical free-roam reports stay byte-identical on all four domains
  and packed HSEED4 Q2 passes 9/9 (`.7840`); renderer gate passes residual
  `0.000005`, digest `e5c353612ae1`; six-world inverse gate passes expanded
  p-set panel aggregate `.04273`, digest `b1c0e79131f9`; truth movement
  `5afde3caec40` (14 checks, only G3 false).
  *Core pre-space GI radiance transport (2026-12-20):* `unfoldment::region_spatial_bounds`
  projects the chart-quadrature region plan nodes into world AABBs; the renderer
  `HolonParams` uniform grows to carry up to 16 core region p-sets (radiance,
  visibility, material luma, saturation, contact support), and
  `classical_limit_shade` uses the core region field via `core_pre_space_at`
  instead of the classical GI volume lookup when the gated core path is enabled
  (`core_params.y > 0.5`), normalizing core display radiance by the core
  `gi_display_gain`. Only core-seed bundles upload regions; canonical bundles
  fall back to the unchanged classical field. Packed HSEED4 Q2 passes 9/9 with
  continuation p-set **`.7840 -> .8276`** and actions `11.1736`; all four
  canonical free-roam reports remain byte-identical. *All-bundle core GI blend
  (2026-12-20):* the core pre-space region radiance path is now uploaded for all
  observed-world bundles and blended by the p-set regional light contrast
  (`region_contrast` in `core_params.w`; blend ramps from 0 at 0.22 to 1 at
  0.30), so flat p-sets keep the classical spatial residual while structured
  p-sets use core region radiance. All four canonical free-roam gates pass
  9/9 with continuation p-set: Q2 `.7849 -> .8276`, Wolf `.8981 -> .9000`,
  Doom II `.9246 -> .9246`, Raptor `.8076 -> .8646` (average `.8538 -> .8792`);
  packed HSEED4 Q2 passes 9/9 at `.8272`. *Core p-set contact visibility
  (2026-12-20):* `core_pre_space_at` now exposes the core region visibility and
  contact support channels, and `architecture_contact_ao` derives contact
  occlusion from the core p-set contact ratio (`contact_support / visibility`)
  under the core path instead of tracing the 8-ray architecture BVH stratum.
  All four canonical free-roam gates pass 9/9: Q2 `.8242`, Wolf `.9063`, Doom
  II `.9211`, Raptor `.8651` (average `.8792`, unchanged); packed HSEED4 Q2
  passes 9/9 at `.8235`. *Core field visibility replaces structural shadow
  rays (2026-12-20):* under the core p-set path (`core_params.y > 0.5`),
  `opaque_occlusion_dir` uses the shared holon-transmission/field-visibility
  stratum only and retires the classical `trace_observed_shadow` BVH ray for
  direct lights; all four canonical free-roam gates pass 9/9 with continuation
  p-set unchanged at 4 decimals (Q2 `.8242`, Wolf `.9063`, Doom II `.9211`,
  Raptor `.8651`, average `.8792`), packed HSEED4 Q2 passes 9/9 at `.8235`,
  and free-action deltas remain passing; truth movement `067dce0eea73`
  (14 checks, only G3 false). *Texture-resident display projection
  (2026-12-20):* the core display projection now runs directly over the
  rendered texture before readback (GPU luma/contrast stats, saturation
  reference init, steady single transform pass); the old separate upload/
  readback projection pass is deleted. The unprojected central luma rides the
  stats buffer into the frame readback so the exposure closure stays on the
  pre-projection carrier, and the observer face composes after projection so
  observed HUD/viewmodel pixels remain source truth. Inferred 1080p Q2
  60-frame median dropped from `22.8` to `17.8 ms`, p95 `25.4 -> 20.8 ms`
  (later runs `13.9-17.1 ms` median, `16.9-20.5 ms` p95; post avg
  `6.9 -> 0.5 ms`); canonical gates all pass 9/9 with Q2 `.8242`, Wolf `.9063`,
  Doom II `.9207`, Raptor `.8651` (average `.8791`), packed HSEED4 Q2 9/9 at
  `.8236`; truth movement `f2e0eed1fb3f` (14 checks, only G3 false).
  *Screen-space micro-height gradient (2026-12-20):* `evaluate_micro_surface`
  now derives the relief gradient from screen-space derivatives of the height
  field and pattern coordinate instead of two extra finite-difference
  `micro_terms` evaluations per pixel, reusing the base `micro_terms` result
  for h0. Measured GPU render p50 fell `11.6 -> 9.0 ms` (timestamp probe), and
  inferred 1080p Q2 100-frame runs measured median `11.2-11.4 ms`, p95
  `14.2-15.6 ms` (one 120-frame run `14.4 / 17.3 ms`, showing residual
  variance around the `16.7 ms` target); 640x360 frames differ MAE `~0.01`,
  max `3`. Canonical gates pass 9/9 with Q2 `.8242`, Wolf `.9063`, Doom II
  `.9207`, Raptor `.8651` (average `.8791`), packed HSEED4 Q2 9/9 at `.8236`;
  truth movement `6759f0814378` (14 checks, only G3 false).
  *Band-limited micro-term guards (2026-12-20):* `micro_terms` now skips
  sub-pixel wave octaves, grain, rivet, plate, streak and mottle evaluations
  whose `detail_fade` is zero. Canonical pset metrics remain unchanged to 4
  decimals (`.8242 / .9063 / .9207 / .8651`, average `.8791`), packed HSEED4 Q2
  `.8236`, and free-action deltas are effectively unchanged; clean embedded
  120-frame inferred 1080p Q2 timing measured median **`11.60 ms`**, p95
  **`14.43 ms`** (stage avg pre `0.24`, update `1.69`, submit `2.12`, readback
  `9.83`, post `0.51 ms`), now under the `16.7 ms` p95 target. Truth movement
  `90ac1018b147` (14 checks, only G3 false). Remaining oracle authority:
  geometry raster/observed pages/gbuffer and the low-contrast blend fallback.
  *Core pre-space observed-page provenance gate (2026-12-20):*
  `core_pre_space_at` now returns the region p-set `observed` provenance flag
  in `z`, and `hit_is_observed_support` refuses observed pages inside a core
  chart region whose provenance is inferred; points outside every projected
  core chart retain the legacy carrier-provenance fallback because the region
  AABBs do not cover every observed pixel. Canonical Q2/Wolf/Doom/Raptor
  reports remain byte-identical (hashes `23c032c2736a`, `d411ebcc7d2c`,
  `1f67d925edf0`, `c9a17809adf3`; psets `.8242/.9063/.9207/.8651`), packed
  HSEED4 Q2 passes 9/9 at `.8236`, and the new
  `core_pre_space_provenance_gates_observed_pages` test passes.
  *Low-contrast GI fallback probe (rejected):* replacing the contrast-gated
  blend with pure core region radiance regressed continuity coherence (avg
  `.8791 -> .8629`; Doom `.9207 -> .8634`, Wolf `.9063 -> .8928`), and adding
  holon appearance-luma modulation regressed further (avg `.8611`; Doom
  `.8497`, Wolf `.8893`). The classical spatial residual remains until a core
  p-set spatial transport preserves source detail.
- [~] **HM6 — Inverse generator (`dzog-gen` v2).** Observation operators
  (pose/mask/depth/appearance with covariance), variational envelope solver
  with `T†`/re-enfold, `HSEED4` codec, fit/holdout/controls, sparse active
  charts; rebuild canonical Q2/Wolf/Doom/Raptor/SMB3/Pac-Man/film seeds through
  core; promote multi-window X6.3 spans; replace colour-cluster/chamber-kit
  production assembly. *Gate:* deterministic seed; I1–I5 + free-roam pass;
  new held-out novel-view/future prediction + p-set/contact/order panel beats
  1395/closure by frozen margin; X6.7d + blind review pass; all controls fail;
  no source-type branch. *Falsifier:* inferred geometry samples observed pages;
  scene graph/kit; novel/continuation remains dark generic rooms; holdout leak.
  *Progress (2026-12-20):* `rheo-holomovement::seed` adds canonical
  `HolomovementSeed`/`ObservationOperator` projection with encode/decode/digest
  tests (51/51 core tests pass). `rheo-dzog::holomovement_bridge` maps every
  `ObservedWorld` measurement into pre-space extending regions, 10-channel
  p-sets, contact matrix `C_ij`, order hierarchies and chronology observer
  operators; `dzog-gen observe` now packs a validated `holomovement` section
  and writes `work/holomovement_seed.json`. `dzog-gen holomovement` converts
  canonical worlds: Q2 `d2eb5d1b3b5a` (10 regions/82 directed contacts/10
  channels/275 observations), Wolf `78643143ce32`, Doom II `9fb3f5c10260`,
  Raptor `9135d4d7cad6`; all dual-transform invertible.
  *HM6 observation-quantizer migration (2026-12-20):* the legacy local
  colour-cluster centroid and weighted palette quantizers moved into core
  `rheo-holomovement::observe` (`compact_cluster_centers`,
  `weighted_palette_p_set`) with deterministic core tests; `observed_level.rs`
  calls the core operators and no longer carries those local authorities.
  `holomovement_audit_gate.py` witnesses drop **13 -> 11** (digest
  `5a0d1a4c357f`, missing core laws `0`); `rheo-holomovement` **62/62 tests**
  and `rheo-dzog observed_level` **45 tests** pass. Full observed-world
  replacement (observation operators/inverse enfolder) remains open.
  *HM6 HSEED4 codec (2026-12-20):* `HolomovementSeed` now has a canonical
  content-addressed `HSEED4` binary envelope (magic/version, payload length,
  canonical JSON payload, embedded SHA-256 checksum) with corruption/version/
  truncation rejection; `dzog-gen holomovement <world> <out.hseed4>` emits it
  (Q2 `cc02f2582912` with 11 p-set channels). Core suite **60/60 tests pass**.
  *HM6 inverse panel (2026-12-20):* `rheo-holomovement/src/inverse.rs`
  `TemporalEnfolder` fits a contact/transition p-set propagator on train
  transitions (`frame % 4 != 3`, inner validation `%5 == 1`) and predicts
  held-out transitions (`frame % 4 == 3`) from the previous observed region;
  conservative inner-validation selection (half-SE preference for persistence)
  adds a persistence control; `dzog-gen holomovement-gate` emits per-world
  evaluations and `scripts/holomovement_inverse_gate.py` freezes the panel
  artifact `/mnt/storage/opencode/truth_closure/holomovement_inverse.json`
  (**pass**, aggregate improvement `0.03108`, digest `e542faddeb41`):
  Q2 baseline `.06583` -> candidate `.05064` (persistence `.05064`, shuffle
  `.07858`, alpha `0`, heldout `61`, seed `cc02f2582912`); Wolf `.06878` ->
  `.06621` (persistence `.07465`, shuffle `.07291`, alpha `.50`, `69`, seed
  `3d401b03da6a`); Doom II `.10444` -> `.05419` (persistence `.05419`, shuffle
  `.09930`, alpha `0`, `69`, seed `2ac265e7decc`); Raptor `.12517` -> `.06887`
  (persistence `.06887`, shuffle `.13913`, alpha `0`, `25`, seed
  `4b8f1fdbb6ac`); all four beat global closure, persistence and frame-shuffle
  controls. *Observation covariance contract (2026-12-20):*
  `ObservationCovariance` adds pose/mask/depth/appearance and per-channel
  diagonal variance validation + projected variance (`operators with no
  covariance stay byte-identical`); legacy seed digests unchanged.
  *Order panel (2026-12-20):* `InverseEvaluation` and
  `holomovement_inverse_gate.py` now enforce recursive similar-differences
  order-axis errors; candidate beats baseline and frame-shuffle controls on
  all four worlds (Q2 `.07044 < .08770/.11600`, Wolf `.06621 < .07685/.07833`,
  Doom II `.08379 < .15334/.14354`, Raptor `.11075 < .18890/.22161`), panel
  digest `88a6764bc48c`. Truth ledger carries the artifact and its check
  (12 checks; only G3 observed counterfactual remains false).
  *SMB3 and Pac-Man canonical seeds through core (2026-12-20):* rebuilt
  `smb3_90` (source `48ea9b919194`, observer/world `217d4a395712`, 5 regions,
  144/300 valid frames) from `sources/smb3_gameplay.mp4` at 90 s and
  `pacman_30` (source `22cadc5f17c5`, observer/world `eaa79ed1105b`, 3 regions,
  75/300 valid frames) from `sources/pacman_arcade.mp4` at 30 s through
  observe/world/seed/unfold; core `HSEED4` seeds `6611c0183fb8` (SMB3) and
  `ff495db71109` (Pac-Man). The held-out inverse panel now spans six canonical
  worlds and passes: SMB3 `.12541 -> .06670`, Pac-Man `.16657 -> .00000`
  (aggregate improvement `.03108 -> .05826`, digest `bfccd142ac30`); the
  renderer projection gate spans six worlds (`pass`, residual `0.000008`,
  digest `448f9e47a249`); truth movement `a83855e45ac5` (14 checks, only G3
  false). Remaining: full I1–I5/free-roam coherence ledgers for SMB3/Pac-Man
  and film seeds; replace legacy `observed_level`/closure production assembly
  with inverse enfolder fitting/holdout/controls and measure rendered pixel
  held-out coherence (this panel is p-set/contact prediction, not a
  rendered-clip coherence improvement).
  *Held-out rendered free-roam on SMB3 and Pac-Man (2026-12-20):* source-seed
  manifests were frozen for both genres (`smb3_90` digest `3ba9bd28cf45`,
  `pacman_30` digest `55a6835aa46c`) and the free-roam gate was run on their
  core-unfolded bundles. The temporal-stability check now calibrates its
  black-frame cap and jump bound to the source seed's own black fraction and
  adjacent-frame motion (`source_temporal_baseline`), removing the fixed
  dark-scene bias. **Pac-Man passes 9/9** (continuation p-set `.7646`,
  actions delta `1.3302`, black `.4705` under source-calibrated limit `.7082`);
  its report is archived as `free_roam_pacman` in truth closure. **SMB3**
  passes continuation coherence `.6671`, temporal stability (source p75
  `51.74` -> limit `56.914` vs measured `32.868`), clock, provenance,
  free-look and free-actions (`30.8259`), but still fails `one_support`
  (`walk.authority=route_fallback`, only `3/1866` support cells walkable) and
  `portal_traversal` (visited region only `[1]`): open generality blocker for
  2D platformer support/navigation. *Captured support bridging (2026-12-20):*
  `FieldSupport::keep_spawn_connected` now bridges disconnected floor
  components through the shortest unblocked missing-support gap when an
  observed capture trajectory exists, while supports without capture keep
  strict spawn-connected pruning (existing island test passes). **SMB3 now
  passes 9/9**: walk authority `support`, path `5.0 m`, visited regions
  `[0, 3, 0]`, continuation pset `.6671 -> .6859`, actions `36.9052`, support
  `132` walkable cells (was `3`); Pac-Man remains 9/9 `.7646`; canonical Q2/
  Wolf/Doom/Raptor remain 9/9 with identical pset/action metrics (Doom support
  walkable `5260 -> 5379`). Truth closure now archives **six** free-roam reports
  (movement `fa0e77a9a724`, 14 checks, only G3 false).
- [~] **HM7 — Live dynamics, interventions, capture/fission, free-roam.**
  Bodies/agents/props as conditional beables/excitations/limit cycles guided by
  core `∇S/current/Q`; contact/aperture/field edits (doors, lamps, tears,
  impacts), capture/fission–fusion, shared-present counterfactual branches;
  acquire paired observed intervention records for G3; delete per-object timers
  and actor/role policy authority. *Gate:* free-roam all nine checks; predicted
  vs observed interventions pass where observed data exists (`G3` true only with
  observed counterfactuals); one state/active-set/clock changes; window/headless
  parity; scripted/overlay/layer mutants fail. *Falsifier:* predicted_only,
  layer hack, scripted handlers, `agent` without intervention record.
  *Progress (2026-12-20):* core `beable.rs` lands `BeableExcitation` and
  `SharedBeableState`: contact-current guidance `J_ab=Im(conj(ψ_a) C_ab ψ_b)`
  and preferred-neighbor selection; one shared-clock Hermitian contact Cayley
  step; contact interventions edit the one contact matrix; capture/fission
  conserve probability mass; counterfactual branches reference the exact
  shared present and diverge after edit + step. Core suite **66/66 tests
  pass**. *Observed-world bridge (2026-12-20):*
  `holomovement_bridge::{intervention_beable_from_observed_world,
  intervene_beable_light}` constructs the shared core beable state from an
  observed world, injects intensity-scaled contact edits, advances one shared
  core clock and returns a bounded excitation gain; bridge tests pass. Product
  play wiring remains open (its prior trial changed `free_actions`/intervention
  artifact deltas and was reverted to preserve the frozen intervention
  evidence), observed counterfactual capture (G3), and removal of remaining
  per-object policy paths stay open. *Play wiring (2026-12-20):* the player
  now gates the beable intervention path on a bundle carrying the core
  `holomovement` section. Canonical bundles without that section remain
  byte-identical (Q2 report sha `b9d9eb2033e7`, `free_actions` delta
  `16.1981`); a Q2 bundle with a packed core seed section passes all nine
  free-roam checks with the shared-clock gain active (`mean_abs_delta`
  `16.413`). *G3 readiness (2026-12-20):* `intervention_gate.py` accepts an
  optional `rheo-observed-counterfactuals/1` manifest with validated
  world/light/intensity/base+intervened image pairs and provenance, scores
  predicted vs observed delta correlation/magnitude, and self-tests matched
  vs opposite outcomes; canonical captures still report G3 unavailable
  (`predicted_only`) until paired observed records are supplied.
- [~] **HM8 — Public scale, showreel promotion, archive.** *Progress
  (2026-12-20):* truth closure archives the passing `holomovement_audit`
  artifact alongside inverse/renderer/free-roam/coherence (movement
  `21346542e16a`, **14 checks**; only G3 false); storage is **3.2 GB** under
  the 10 GB budget. A cold 1080p Q2 timing probe measured p50 `164.8 ms`, p95
  `599.5 ms` (8 frames, cold pipelines), well above the 16.7 ms target, so
  performance optimization and deletion of the demoted classical-limit oracle
  remain open before showreel promotion. *Warm 1080p optimization (2026-12-20):*
  caching the bundle frame scale, mask-bounded parallel observer-face composite,
  and caching the holon-pack support projection cut the 1080p Q2 headless frame
  from median `105.3 ms` (p95 `114.1 ms`) to **median `29.4 ms`** (`31.4 ms`
  over 60 frames, p95 `53.8 ms`; stage avg update `~12 ms`, readback `~18 ms`,
  post `~5 ms`). Canonical Q2 free-roam report stays byte-identical
  (`f7e9116fd52d`). p95 is still well above the `16.7 ms` target, so GPU
  readback/update-path work remains open. *Rayon parallel CPU and projection
  buffer reuse (2026-12-20):* core display stats `4.2 -> 0.5 ms`,
  observer-face composite `4 -> 1.5-2.4 ms`, GPU projection apply
  `5 -> 3.2 ms` (in-place readback, no padded upload); inferred
  `RHEO_HOLON_START=1` 1080p post stage avg `18.0 -> 11.4 ms`. Frames remain
  byte-identical at 640x360 and canonical Q2 free-roam stays byte-identical
  (`f7e9116fd52d`, 9/9 checks, pset `.7849`). *Inferred post-path follow-up
  (2026-12-20):* `rgba_central_luma` inferred-exposure scan parallelized
  (pre-face `5.6 -> 1.0 ms`) and observer-face overlay cached per observed view
  (repeated views skip rebinding/bilinear); inferred 1080p post avg `~9-11 ms`.
  *Update-path cache (2026-12-20):* `SurfaceFormTable` now carries a monotone
  revision so `upload_surface_forms` uploads only on change, and the active
  material scan is cached on the observed/page/dynamic geometry key; update
  `rest` cost `8.5 -> 0.07 ms` at steady 1080p, inferred 25-frame median
  `48.4 -> 41.6 ms` and p95 `59.5 -> 48.0 ms` (still above `16.7 ms`). All four
  canonical reports remain byte-identical and inferred 640x360 frames
  byte-identical. Warm Q2 headless remains median `~30-33 ms` (inferred
  `~42 ms`), still above the `16.7 ms` target. *Parallel observer-face apply
  (2026-12-20):* overlay rows are now written in parallel (rayon), cutting
  inferred 1080p post avg `10.4 -> 6.5 ms` and 25-frame median `40.0 -> 35.3 ms`,
  p95 `48.3 -> 45.2 ms`; canonical and packed reports remain byte-identical
  (truth movement `62e80412bcdd`). *Core contact-visibility replacement
  (2026-12-20):* skipping the classical 8-ray architecture contact-AO stratum
  for core bundles cut inferred 1080p Q2 60-frame median to **`22.8 ms`** and
  p95 to **`30.0 ms`** (stage avg submit `5.4`, readback `14.3`, post `6.7 ms`;
  warmup spike remains); canonical gates all pass 9/9 at average `.8792`, packed
  HSEED4 Q2 9/9, truth movement `b409c64189fe` (only G3 false). *Core field
  occlusion replaces structural shadow rays (2026-12-20):* retiring the
  per-light `trace_observed_shadow` BVH ray under the core path cut inferred
  1080p Q2 60-frame median to **`22.8 ms`** and p95 to **`25.4 ms`** (stage avg
  submit `4.7`, readback `13.4`, post `6.9 ms`); canonical gates all 9/9 at
  average `.8792`, packed HSEED4 Q2 9/9, truth movement `067dce0eea73`
  (only G3 false). *Texture-resident projection (2026-12-20):* folding the core
  display projection into the rendered texture cut inferred 1080p Q2 60-frame
  median to **`17.8 ms`** and p95 to **`20.8 ms`** (post avg `6.9 -> 0.5 ms`,
  readback `13.4 -> 13.6 ms`); canonical gates 9/9 at average `.8791`, packed
  HSEED4 Q2 9/9 at `.8236`, truth movement `f2e0eed1fb3f` (only G3 false).
  *Screen-space micro-height gradient (2026-12-20):* replacing the two
  finite-difference relief evaluations with screen-space derivatives of h0/s
  cut GPU render p50 `11.6 -> 9.0 ms` and inferred 1080p Q2 100-frame median to
  `11.2-11.4 ms` with p95 `14.2-15.6 ms` (120-frame run `14.4 / 17.3 ms`);
  canonical gates 9/9 at average `.8791`, packed HSEED4 Q2 9/9 at `.8236`,
  truth movement `6759f0814378` (only G3 false). *Band-limited micro-term guards
  (2026-12-20):* skipping faded sub-pixel micro terms gave a clean embedded
  120-frame inferred 1080p Q2 median **`11.60 ms`**, p95 **`14.43 ms`** under
  the `16.7 ms` budget; canonical gates pass 9/9 at average `.8791`, packed
  HSEED4 Q2 9/9 at `.8236`, truth movement `90ac1018b147` (only G3 false).
  *4 s Q2 visual milestone (2026-12-20):* rendered
  `out/1397_q2_holomovement_4s.mp4` (1280x720, SSAA2, 24 fps, AV1 Main
  yuv420p + AAC-LC stereo, 4.000 s, 96 frames; walk authority `support`,
  path `10.25 m`, visited regions `2`, source digest `997ad5c2e5ab`, world
  digest `e990c01fd727`). Rheo advisory review of frames 12 and 72 described
  coherent Q2 industrial/stone scenes with weapon/UI overlay and no new
  host-authority leak; both frames were also checked for texture/geometry
  artifacts. Smooth core-region Gaussian interpolation (`core_pre_space_smooth`)
  was probed as a low-contrast GI fallback replacement and rejected: canonical
  psets regressed (Q2 `.7874`, Wolf `.8979`, Doom `.9120`, Raptor `.8443`)
  and free-action response was lost, so the contrast-gated spatial fallback
  remains. Tightening the blend ramp to `.22..0.26` raised Q2 `.8253`, Raptor
  `.8700`, and packed HSEED4 Q2 `.8246`, but regressed Wolf `.9063 -> .9052`
  and actions `44.3488 -> 44.1650`; the baseline `.22..0.30` law is retained.
  *Additional genre clips (2026-12-20):*
  `out/1398_pacman30_holomovement_4s.mp4` (640x360, SSAA2, 24 fps, 4.000 s,
  `support` walk 12.5 m, 2 visited regions; render mean 14.9 vs source 12.3)
  and `out/1399_smb3_holomovement_4s.mp4` (same media spec, `support` walk
  5.0 m, 2 visited regions; render mean 167.1 vs source 146.6). Rheo advisory
  review initially called these dark arcade/tiled silhouettes; direct image
  review and the multi-level gate below reject that framing.
  *Multi-level coherence reassessment (2026-12-20):* 1397/1398/1399 show the
  observed start then collapse into unrelated inferred geometry (Q2 stone
  corridors and black void; Pac-Man grey block and black void; SMB3 noisy
  beige wall) after handoff. New `scripts/coherence_levels_gate.py` measures
  L0 observed start (I1 against the best certified observed-span source view),
  L1 held-out observed-span ledger, L2 post-start continuation identity vs the
  observed-span source pool (palette/field, motif/edge, organic, landmark/
  chroma floors `.72/.58/.42/.50/.40` plus generic/rect controls and span
  p-set similarity), and L3 continuation structure (best-source I1/SSIM/edge
  and visual retention `>=.72`). Selftest is green; the archived clips fail:
  - `1397_q2`: L0 `.885` pass, L1 pass; L2 visual `.632` (palette `.622`,
    motif `.527`, organic `.684`, chroma `.797`), L3 best I1 `.291`, SSIM
    `.345`, edge `.162`, retention `.690` -> fail; digest `a8d16c2c68a7`.
  - `1398_pacman`: L0 `.834` pass, L1 pass (fresh `observed_span_full`
    ledger `fbebe07bb491`, I1–I5 pass; fit views exact, 4 heldout views MAE
    `.006`, SSIM `.980`); L2 visual `.495` (organic `.366` below floor), L3
    best I1 `.276`, SSIM `.260`, edge `.198`, retention `.554` -> fail;
    digest `6dd73a02a354`.
  - `1399_smb3`: L0 `.928` pass; L1 fail (fresh `observed_span_full` ledger
    `1fb6c5f7160c`: I1 pass, I2 heldout fails at MAE `.081 > .075`, luma
    corr `.604 < .86`, SSIM `.616 < .62`, I1 `.485`; fit views are exact
    blits); L2 visual `.506` (palette `.352` below floor), L3 best I1 `.208`,
    SSIM `.399`, edge `.220`, retention `.523` -> fail; digest
    `d73e89788599`.
  Six canonical 320x180/96-frame walk runs fail L2/L3 despite the free-roam
  gate reporting 9/9: Q2 visual `.629`, best I1 `.291`, retention `.649`;
  Wolf `.651/.282/.660`; Doom II `.607/.367/.631`; Raptor `.606/.311/.618`;
  Pac-Man `.582/.270/.605`; SMB3 `.515/.218/.522`. Measured root causes: the
  observed carrier is hidden at first hidden frame 42/1/6/1/1/19
  (Q2/Wolf/Doom/Raptor/Pac-Man/SMB3), after which classical closure-kit
  geometry writes the pixels; the HM5 core projection is scalar luma/contrast/
  saturation and cannot preserve spatial layout or motifs; planar-sheet
  captures (Pac-Man `flat_depth`+`planar_sheet`; SMB3 `planar_sheet` by robust
  depth spread) still walk a 3D floor/support into inferred walls; SMB3
  heldout observed-span projection already fails I2 and both SMB3/Pac-Man
  manifests point `source_frames_dir` at the whole-video scan. An
  observed-carrier-retained probe (`observed_hidden=false`) improved SMB3
  continuation identity `.471 -> .621` but left a noisy uncovered chart region
  and still failed.
  1397-1399 are demoted from visual milestones to failed coherence probes;
  continuation multi-level coherence is now the blocking gate before any new
  clip/showreel claim, and the next work is HM6/HM5 carrier replacement (core
  pre-space chart continuation/planar chart projection, local observed-span
  appearance), not scalar GI or performance polish.
  *Core planar-chart carrier (2026-12-20):* `observed_carrier` now classifies
  an observed planar chart from the robust depth spread with the measured
  2D pixel-art bias bound `.12` (SMB3 `.092`, Pac-Man `.029`, Wolf `.066`,
  Raptor `.048`; 3D Q2 `12.57`, Doom II `1.37`); unit test updated. New
  `PlanarChart` in `dzog-play/src/play.rs` learns 2D content flow between fit
  views (coarse luma SAD + subpixel parabola + recent-6 linear extrapolation),
  accumulates chart offsets, projects bounded chart windows for spatial scroll
  or bounce-cycles observed temporal views for static charts, extrapolates
  fit-only flow for novel observed-playback poses under an aligned-pose guard
  (exact fit poses still blit; repeated poses cached), keeps HUD overlay and
  refuses closure-kit substitution outside the observed chart. New Rust test
  `planar_chart_learns_scroll_flow_and_predicts_next_clock` passes.
  SMB3 held-out observed-span capture re-run improves holdout mean MAE
  `19.6 -> 6.54`, SSIM `.713 -> .893`, IoU `.470 -> .745`; **I2 now passes**
  and ledger `f6af1d87de19` passes I1–I5 (Pac-Man ledger `fbebe07bb491`
  passes I1–I5). All six free-roam gates pass 9/9; the multi-level gate now
  passes four worlds: Wolf visual `.971`/best I1 `.727`, Raptor `.940/.730`,
  Pac-Man `.966/.884`, SMB3 `.927/.762`; Q2 `.629/.291` and Doom II
  `.607/.367` remain fail because 3D pre-space continuation is not yet
  replaced. New 4 s 640x360 SSAA2 24 fps AV1/AAC clips:
  `out/1400_smb3_planar_chart_4s.mp4` (L2 `.908`, L3 best I1 `.745`),
  `out/1401_pacman_planar_chart_4s.mp4` (`.898/.833`),
  `out/1402_wolf30_planar_chart_4s.mp4` (`.935/.713`), and
  `out/1403_raptor124_planar_chart_4s.mp4` (`.867/.713`), all passing full
  L0–L3. Truth closure now includes six coherence ledgers (all pass) and six
  multi-level reports, **15 checks**. *Observed-page replay correction
  (2026-12-20):* direct human review found 1402/1403/1400 are static or
  slightly zoomed/panned images; the planar carriage is an observed-chart
  projection, not generative free-roam. `coherence_levels_gate.py` now
  requires a manifest `observed_share.inferred_frame_share >= 0.5`
  (`novel_continuation`) and rejects missing manifests; the four planar
  reports have inferred share `0.0` and fail, while Q2/Doom pass novelty
  (`.5625/.9375`) but fail L2/L3; all six multi-level reports fail again and
  1400–1403 are demoted to observed-chart playback probes. Truth movement
  `372d80046f15`; G3 and multi-level continuation remain false.
  *Local pre-space closure foundation (2026-12-20):* new core module
  `crates/rheo-holomovement/src/closure.rs`: scale-invariant recursive finite
  differences select the lowest uniform order or a periodic harmonic motif
  (`AxisClosure`), Newton/Fourier synthesis evaluates integer and continuous
  chart offsets, leave-one-out uncertainty is bounded, and inferred
  region/measure/contact values extend a locally connected contact line while
  observed provenance stays untouched; non-local contact, non-uniform order
  or excess uncertainty refuses instead of a kit. **2D/3D chart lift:** added
  fit-only `ObservedChartPatch` (rank 1–3 rectangular observed grid with strict
  local-contact validation), `ChartFieldClosure` (per-line palette/spectrum/
  motif p-set modes), and `extend_observed_chart` (generates inferred p-sets,
  continuous appearance field synthesis, region measure, sweep/transverse
  contact weights and boundary links). Refuses non-local/diagonal contact,
  missing samples, non-observed fit data, non-uniform order, excess
  uncertainty, degenerate (zero-crossing) contact and non-positive measure.
  Tests prove exact 2D/3D periodic-motif and quadratic/linear continuation,
  continuous harmonic/polynomial synthesis, complex gauge/phase and field-dual
  transform equivariance, provenance, horizon/refusal cases and
  persistence-control separation; core suite **93/93 tests pass**.
  **Observed-span fit/holdout extraction and seed wiring:** added
  `extract_observed_chart_fit` (drops holdout cells before closure),
  `evaluate_observed_chart_holdout` (scores inferred slices against held-out
  p-set/measure/contact truth with persistence and shuffled-order/transverse
  controls; mutating holdout cells leaves fit and predictions identical), and
  optional `ObservedSpanChart` in `HolomovementSeed` (legacy seeds unchanged
  via `skip_serializing_if`; tampered provenance rejected). Bridge
  `core_seed_with_observed_chart` validates and packs chart closure into a
  seed. Core suite **96/96**; bridge **3/3** pass. **Measured closure hardening
  (2026-12-20):** observed-span probes exposed two law defects: periodic fits
  accepted fewer than two complete repeats, and large DC offsets could mask
  non-periodic variation; forecasts were also not checked against persistence.
  `AxisClosure` now requires `2 * period <= n`, uses centered waveform
  amplitude for residual/uncertainty, and validates rolling one-step error
  against persistence (`ClosureConfig.persistence_margin` default `.05`,
  `PersistenceControlWins` refusal); `SeriesClosure` uses centered amplitude
  uncertainty and the same control. New `scripts/chart_closure_span_probe.py`
  + core `examples/closure_probe.rs` run the compiled law on six canonical
  observed spans: positive linear/periodic controls close and beat persistence,
  shuffled periodicity refuses; real raw spatial rows close `30/540` (SMB3)
  and `105/540` (Wolf32), zero elsewhere, with **zero periodic wins**; temporal
  15-channel view features close `0-1/19` per world; no closed real group
  beats persistence. Artifact `/mnt/storage/opencode/chart_closure_probe/span_probe.json`
  digest `d521caa21ae9`. Conclusion: raw screen/time p-sets are not a lawful
  observed local-order chart; the next extraction must operate on observed
  contact/order modes (motif/contact charts). **Motif-mode extraction
  (2026-12-20):** added `deterministic_kmeans` and `extract_motif_charts`:
  observed local cell features quantize into a deterministic motif dictionary,
  cells become one-hot motif-mode p-sets on a local contact chart, and only
  contiguous transverse bands whose motif sequences pass the hardened closure
  gate extend into inferred slices. `MotifChartExtraction::validate`,
  `HolomovementSeed.motif_charts` (empty seeds byte-identical), bridge
  `core_seed_with_motif_charts`, `observed_level::tile_feature_grid` (12
  observed cell statistics), and fit-only `dzog-gen` fit-view extraction
  (best lawful extraction over 8/16 px tiles × 4/8 motifs) are wired.
  `scripts/motif_chart_probe.py` + core `examples/motif_probe.rs` pass
  periodic/constant controls and shuffled-row rejection: Pac-Man fit view gives
  `14/22` closed lines / 3 bands / 112 generated cells at tile8/k4 (tile16:
  `7/11`, 2 bands), Raptor `4/22` / 2 bands / 32 cells (tile16 `2/11`), SMB3
  `4/22` / 1 band / 32 cells; Q2/Wolf/Doom yield zero bands (correct refusal).
  Artifact `/mnt/storage/opencode/chart_closure_probe/motif_chart_probe.json`
  digest `d19f7a6da6c5`; core suite **99/99** and bridge tests pass; `dzog-gen`
  compiles. **Motif renderer consumption (2026-12-20):** `PlanarChart` consumes
  `HolomovementSeed.motif_charts` via `MotifPlanarChart`: closure-generated
  coarse bands unfold new chart columns; optional 8x8 fine appearance-order
  prototypes (`attach_motif_appearance_order` + `observed_level::tile_appearance_grid`,
  128 palette-quantized modes in `dzog-gen`) are selected for generated cells
  by minimal 3x3 coarse-contact context. Pixels synthesize from motif order
  p-sets (no observed page sampling); first free-roam frame keeps exact
  observed start and subsequent frames count inferred. Measured on
  `chart_closure_probe/pacman_motif_test2.lvl` (view7 tile8 k4, 14/22 closed
  lines, 4 bands, 128 fine modes): manifest observed/inferred frames `1/95`
  (`inferred_share .9896`); multi-level report `ac6ca68e3b57` passes L0
  `.88067`, L1 and novelty; L2 visual `.7003` (<.72) but palette `.7457`,
  motif `.5002`, organic `.7948`, landmark `.8683` pass; L3 fails best_i1
  `.2338`, SSIM `.2055`, edge `.1696` (retention `.7335` passes). Canonical
  Pac-Man free-roam checks remain identical 9/9. Next: improve generated
  motif-field structure/coverage and close the L2 visual/L3 structure gap;
  no visual claim yet. R1
  assessment: the spike's `positive_gap 1.17e-15` is exact cubic symmetry
  degeneracy, not a doubler zero mode (lowest |eigen| `.4005` is the mass
  gap); Clifford-Dirac can later supply one propagator/connection/holonomy,
  but it is not the missing appearance/geometry generator. Next: extract
  local observed-span charts from real fit views into the seed and drive
  renderer chart geometry/appearance from `ChartClosureExtension`.
  X6.7i capture
  throughput, multi-window/long spans, full cross-domain re-gate, showreel MP4s
  in `out/` only after gates, update whitepaper/tasks/gates/truth ledger, delete
  legacy production paths, prune storage <10 GB. *Gate:* all HV + existing
  gates green (except explicitly data-blocked arms), blind review confirms same
  world/dynamics across observed+inferred, performance/storage budgets, no
  surviving parallel authority. *Falsifier:* claim without digest or old path
  still drives pixels.
- [~] **HM9 — Order of subtle levels (research, non-blocking).** Nested two-way
  active-information levels over the same state with measurable coupling and no
  decorative consciousness module. *Gate:* coupling changes dynamics, no
  hard-coded terminal level, mutants fail. *Progress (2026-12-20):*
  `levels.rs` adds `SubtleHierarchy`/`SubtleLevel` arbitrary-depth chains over
  one shared clock with symmetric two-way nearest-neighbor Hermitian coupling;
  tests prove coupling changes dynamics vs uncoupled/one-way mutants, norm
  conserved, depths 2/3/4 accepted without terminal-level special case. Core
  suite **70/70 tests pass**; production coupling remains research.

### HV2 research lane — mathematical extensions worth carrying (2026-12-19)

**Status: exploratory; no production code; first deterministic spike run.**
Script: [`scripts/holomovement_research_spike.py`](scripts/holomovement_research_spike.py).
Artifact: `/mnt/storage/opencode/holomovement_research/spike.json` (schema
`rheo-holomovement-research-spike/1`). Question: which proposed refinements of
the book's sketch make the core more robust without weakening faithfulness?
All candidates stay gated by the same rule: exact small-system law tests,
seeded mutants, and cost/benefit measurement before entering an HM phase.

- [~] **R1 — Discrete Clifford–Dirac pre-space complex (time-boxed spike;
  do not block HM1/HM2).** Formalize p-set/contact pre-space as a sparse
  Clifford-valued chain complex with a covariant Hermitian Dirac/Green operator
  `D = d_U + d_U† + m`, contact connection `U_ij`, and emergent chart/holonomy.
  *Initial spike:* 3D periodic `4×4×4` lattice with 4-component Clifford sector
  (`dim 256`, ~7 nnz/row) gives Hermitian error `0.0`, Cayley step unitary
  error `1.06e-14`, p-set dual pairing error `2.76e-16`, and flux holonomy
  `0.0` (zero flux) vs `0.23` (flux `0.23`). **Finding:** viable as a unifying
  sparse operator. Correction (2026-12-20): the `1.17e-15` positive-gap value
  is exact cubic-symmetry eigenvalue degeneracy, not a doubler zero mode (the
  lowest `|eigenvalue|` is `.4005`, the mass gap); Wilson/staggered terms are
  only needed to lift true fermion doublers in a massless spectrum.
  Clifford–Dirac remains a useful candidate propagator/connection/holonomy
  detector, but the missing generative step is order-conditioned appearance
  and geometry closure (now prototyped for contact lines in `closure.rs`),
  not a new Dirac operator. Sparse-memory estimate for `64³` cells at
  complex64/7 nnz is ~`88 MB` before hierarchy. *Disposition:* carry a
  time-boxed `R1a` proof against HM1/HM2 exact laws and budget, not yet a
  foundation.
- [~] **R2 — Projective/gauge-invariant active information (carry early into
  HM2/HM3 interfaces).** Store the state as a ray/density element modulo overall
  positive scale and phase; derive `Q`, guidance, current and order only from
  gauge-invariant projective form. *Spike:* scale ×4.7 plus global phase 1.9
  leaves `Q` at `8.1e-14` and current at `8.1e-16` relative error; changing
  spatial form moves `Q`/current by ~`1.0`. *Disposition:* low-cost, high-value;
  make gauge-quotient normalization part of HM2 state and HM3 law tests.
  *Landed (HM0/HM1):* `projective.rs` `canonical_ray`/`projective_distance`
  with scale/phase-invariance tests.
- [~] **R3 — Certified hierarchical whole algebra (carry into HM4).**
  Represent many-body/active wholes by conditional configuration charts /
  tensor-network-like decompositions with explicit coupling rank and truncation
  error. *Spike:* 8-qubit product/GHZ states have exact Schmidt rank 1/2
  (error `0` at rank 2); a random volume-law state has rank 16 with truncation
  error `0.60` at bond 4 and `0.33` at bond 8; for 16 sites dense complex64 is
  `524288 B` vs bond-4 MPS estimate `4096 B` (~128×). *Finding:* compression
  is real but not free/universal; every whole needs a certified truncation
  bound and `Unknown`/split behavior, never silent rank clipping.
  *Disposition:* required for HM4 tractability; gate exact small-N reference
  and area-law/volume-law controls.
- [~] **R4 — Two-sided causal unfold vs adjoint re-enfold (carry into
  HM2/HM6).** Keep forward causal propagator `T` on one succession order
  distinct from adjoint/variational `T†` used by observation and generator
  fitting. *Spike:* random Hermitian `dim 64` propagator unitary error
  `2.89e-15`; adjoint Wirtinger gradient matches finite difference at
  `2.0e-10`; local-unitary action on one half leaves other marginal invariant
  at `7.9e-17` (no-signalling discipline). *Finding:* low-risk formulation
  that supports inverse enfolding without retrocausal beable updates.
  *Disposition:* carry as an explicit type/operation distinction and gate;
  generator uses `T†`, beables use `T`.
  *Landed (HM0/HM1):* `propagator.rs` `Propagator::{unfold,enfold,compose}`
  and `inner_product` with adjoint/unitary tests.
- [~] **R5 — Channel dilation provenance (carry schema into HM2/HM3; full
  environment modes later).** Derive `Observed`/`Inferred`/potentiality from
  explicit system–apparatus–environment channel dilation instead of manual
  tags. *Spike:* 3-mode CNOT record dilation yields two orthogonal channels
  (overlap `0.0`, probabilities `.5/.5`) and a well-defined observed channel.
  *Finding:* gives provenance a structural definition and test; full
  environment-mode cost must be budgeted in HM5/HM6. *Disposition:* carry
  channel IDs/provenance derivation into core schema; defer full dilation
  simulation if cost exceeds budget, but never regress to untracked tags.
  *Landed (HM0/HM1):* `channel.rs` `ChannelDilation`/`ChannelRecord` schema and
  probability/kind validation tests; state-derived dilation remains for HM2/HM3.
- [~] **R6 — Super-implicate coherent/Gaussian field sector (carry into
  HM4/HM5 with bounded residual).** Represent the classical field sector as
  coherent/Gaussian modes and keep `Q[φ]`/non-Gaussian residual explicitly.
  *Spike:* coherent oscillator `mean|Q|/E` falls from `0.167` at α=1 to
  `0.000975` at α=16 (max-in-3σ ratio `1.17 → 0.0068`), so the classical field
  limit is quantitatively recoverable with a bounded correction. *Finding:*
  viable for light/audio/classical media; low-occupation/Fock/non-Gaussian
  fields still need an explicit mode sector; do not use coherent-only
  approximation silently. *Disposition:* carry coherent classical sector +
  certified residual/error into HM4/HM5.
- **Provisional carry order:** R2 + R4 + R5 (low-risk interface/schema
  discipline) into HM2/HM3; R3 + R6 into HM4/HM5; R1 time-boxed `R1a` against
  HM1/HM2 exact tests and GPU budget. Any candidate that cannot pass its
  seeded mutants or raises core cost without a measured capability win is
  dropped from the v2 evolution.

**Existing task relationship.** C0–C4 and canonical coherence/free-roam reports
stay in force as observation law. X6.2–X6.6/X6.7e/i are supervised deliverables
inside HM5–HM8 (observed span in HM6, visual identity in HM6, throughput in HM8);
they are not a parallel shader-polish queue. G3 stays open until HM7 acquires
observed counterfactuals; G8 extends from grep sweeps to executable HV
conformance; G9 archives HV evidence. No task is checked without code + gate +
controls + whitepaper/tasks evidence in the same commit.

## Governing reset (2026-12-19) — source-seed coherence instruments (observation law under HV2)

**Authoritative observation plan:**
[`docs/brainstorming/2026-12-19-source-seed-coherence-instruments-plan.md`](docs/brainstorming/2026-12-19-source-seed-coherence-instruments-plan.md).
Core foundation and execution authority: **HV2 section above** + [`plan.md`](plan.md).

- **Decision:** the source seed video is the scientific ground truth. No
  shader/grain/palette/sharpening tweak is accepted on aggregate scalar
  metrics again. `source_fidelity_gate.py` becomes a diagnostic; promotion
  requires the frozen source-seed coherence vector and controls (e.g.
  `scripts/coherence_gate.py`, schema `rheo-coherence-ledger/1`).
- **Rejected by this reset:** scalar probes `lum4`, `hf1`–`hf6`, and
  sharpening/grain simulations that raised aggregate surface/hf scores while
  the render still looked nothing like the source; old X6.7e scalar progress
  below is historical evidence, not promotion authority.
- **Instruments:** I1 observed-pose source-seed reconstruction over the whole
  certified span; I2 held-out source-seed projection + p-set conservation
  (`e_i^p = ∫_{R_i} φ^p dμ`, contact `C_ij`, motors/order/light/flow);
  I3 identity/order axes + adversarial gaming controls (unmeasured grain,
  unsharp, palette-only, generic closure, shuffled/other game); I4 100%
  free-roam capability/exploration gate (one support/clock/provenance,
  reachable coverage, portals, free-look/actions, window/headless parity,
  continuation coherence); I5 holomovement conformance (one seed/complex,
  field-region duality, groupoid motor closure, idempotent observer,
  maximum-entropy closure only in underdetermined slots, no game branches).
- **Clean start (2026-12-19):** `cargo clean`; old generated videos and `.lvl`
  level bundles removed; raw `sources/*.mp4` and source seed frames retained.
- **Standing directives (2026-12-19):** use Rheo MCP as primary read/review/
  image tool and log feedback in `../rheo-mcp/feedback.md`; rotate source seed
  videos frequently (never overtune to one game); seeds downloaded with
  `yt-dlp` live in `sources/` and are listed in `sources/manifest.json`;
  reconstructions may add better graphics (e.g. global illumination) when
  source-seed coherence controls still pass. **New seeds:** Raptor: Call of
  the Shadows (`sources/raptor_call_of_the_shadows.mp4`, 320x200, 30 fps),
  Super Mario Bros. 3 (`sources/smb3_gameplay.mp4`), Pac-Man
  (`sources/pacman_arcade.mp4`). Raptor 2D is no longer blocked; canonical
  clean window `raptor_124` (start 124.0 s, 0.65 s @ 30 fps) enters C1–C4.
- **Work order:** C0 freeze source-seed manifests + coherence ledger baseline
  (current canonical and rejected probes must fail I1/I2 if scalar rises);
  C1 truthful observed-span seed projection; C2 held-out/p-set coherence +
  seed-driven closure/HUD-viewmodel; C3 100% free-roam gate + free-roam clip
  from observed start; C4 cross-domain re-gate and promotion only when the
  whole vector improves with controls and free roam passes.

### C0–C4 — Source-seed coherence slices (complete)

- [x] **C0 — Coherence instrument panel + baseline ledger.** Implement
  `scripts/coherence_gate.py` and source-seed manifest builder; freeze Q2 /
  Wolf / Doom / Raptor manifests; record baseline and known-bad probes;
  publish vector/CIs/controls (no scalar override).
  *Progress (2026-12-19):* clean start landed — `cargo clean` removed 28,770
  files / 10.2 GiB; deleted 61 generated `out/*.mp4` clips, 197 `.lvl`
  bundles under `/mnt/storage/opencode`, and all generated probe videos
  (raw `sources/*.mp4` seeds and source seed frames retained). Added
  `scripts/coherence_gate.py` (`freeze`/`eval`/`selftest`, schema
  `rheo-source-seed/1` + `rheo-coherence-ledger/1`; I1 masked observed-pose
  reconstruction, I2 held-out projection + p-set similarity, I3 identity
  axes + adversarial grain/unsharp/palette/closure/grid controls, I4
  free-roam report validator, I5 holomovement conformance validator; bootstrap
  CIs, frozen threshold digest, deterministic digests). `selftest` passes
  10/10, proving synthetic true candidate passes all instruments while grain,
  unsharp, palette-only, generic closure, rectangular grid, and shuffled
  render controls never beat matched I1; held-out split and ledger digest
  deterministic. Frozen manifests: `q2_rtx` (300 frames, 75 heldout, source
  video sha `dcccb8418fe6…`, manifest digest `cf5c73c8…`), `wolf3d`
  (300/75, source `d82db504438c…`, digest `dd461dea…`), `doom2` (20 frames,
  5 heldout fallback, source `5a003312cdc7…`, digest `54507e10…`).
  Raptor source seed video was absent at clean start; downloaded 2026-12-19
  (`sources/raptor_call_of_the_shadows.mp4`) and frozen as `raptor_124`
  (manifest digest `999ee3640674…`). Cold build completed in 2m24s;
  `motor_chain` added. Fixed
  `rheo-track::observer::mask_frame_file` to decode image content by magic
  bytes (not `.jpg` extension); new integration test
  `frame_content_decode` confirmed red-before and green after via Rheo
  `change`. Pose maps now bind exact observed view/mask paths and heldout
  flags; added `scripts/observed_span_capture.py` to extract all bundle OBSV
  views and render at every certified pose. Q2 clean rebuild in progress
  (`world_build/q2_clean`).
- [x] **C1 — Observed-span source-seed reconstruction (I1).** Extend
  `observed_start_gate` to every certified observed pose/clock; render
  observed pages/geometry/light from the seed with masked pixel-aligned
  metrics; beat closure/shuffle/other-game controls; fix any path that
  displaces observed provenance or material/lighting linearity.
  *Progress (2026-12-19):* Q2 clean rebuild `world_build/q2_clean` from
  source seed succeeded (observe 100.6 s, unfold 8.9 s, clip 43.6 s; source
  digest `ec95d448a15d…`, world observer `1d4878af249a…`, closure
  `303eb28d3e9c…`; only 2 observed regions/11 materials/17 features from
  the retained 4 s snippet evidence). New `scripts/observed_span_capture.py`
  extracted all 16 OBSV views + masks and rendered at every certified pose.
  Coherence ledger `coherence/q2_rtx/observed_span/ledger.json`: **I1 pass**
  (16/16 pairs, matched MAE `.0054`, luma corr `.9986`, SSIM `.9877`,
  edge IoU `.8555`, I1 score `.9534`, pset `.9969`; all frame-shuffle/
  grain/unsharp/palette/closure/grid controls rejected; grain I1 margin
  `.024`, unsharp `.051`; source-vs-render view sheet
  `coherence/q2_rtx/observed_span/source_vs_render_00.png`; Rheo
  `inspect_media` verdict: clean, layout/materials/lighting/objects/HUD
  match). I2 honestly reports `pending_true_seed_holdout` (`seed_heldout
  false`; observed-span metrics .9693/.9992 are not held-out proof yet); I3
  axes .992 visual but other-game control pending Wolf rebuild; I4/I5
  pending reports. Critical negative evidence: free-walk clip frame 0 of
  `q2_clean` reviewed by Rheo is an abstract blocky wall with no coherent
  interior (the 2-region observed snippet seed is not a playable world yet).
  *C1/C2 follow-up (2026-12-19):* unified seed law landed — `dzog-gen`
  `observe_video_world` now uses the whole-video scan frames (300) as the
  appearance/place field and fit-split evidence views (16; holdout 4 excluded
  from seed) only as pose/depth scaffold; `structural_place_assignment`
  preserves whole-video structural places when observer views cover a sparse
  snippet, attaching each view to the nearest structural place (tested by
  `q2_clean3`: 300 frames, **10 regions / 35 materials / 201 features**).
  `rebuild_world.py` showcase/preview clips no longer force
  `RHEO_HOLON_START=1`; they start at the observed seed pose and hand off by
  distance. True held-out gate on `q2_clean3` (fit-only seed, holdout 4
  unseen): fit SSIM .9243 / MAE 3.45; **held-out SSIM .8601 / MAE 4.71**,
  composite gap **.1701**, tile-shuffle control gap .7282 (margin .5582),
  repeat delta 0; seed-control bundles pending after clean start.
  `q2_clean3` observed-span capture ledger:
  `coherence/q2_rtx/observed_span_clean3/ledger.json`: I1 pass again
  (16/16, MAE .0054, SSIM .9877, I1 .9534, pset .9969; controls rejected);
  I3 axes visual .992 (palette 1.0, motif .985, organic .985, landmark .999)
  but other-game control pending; I2/I4/I5 pending. Negative evidence: clip
  frame 0 still does not equal observed view 0 (Rheo: blocky voxel world vs
  source industrial machinery; `observed_frame_share 0.0`, walk
  `route_fallback true path 0.0`): route fallback bypasses the observed-start
  insertion and walks inferred palette rooms. Next C2/C3 work: make walk
  include observed seed start and seed-grounded observed rooms; replace
  palette-block inferred rooms with source-derived seed appearance/closure.
  *C1/C2/C3 follow-up (2026-12-19):* route fallback now blends from the exact
  certified first observed view over the shared intro window
  (`blend_route_observed_start`; test
  `route_fallback_blends_from_exact_observed_start`); rebuilt `q2_clean3`
  clip frame 0 matches source view 00 (MAE 1.37/255), `observed_frames`
  3/144 (`.0208`) with trace `hidden:false` at the start. True evidence
  holdout capture added (`scripts/heldout_span_capture.py`): verifies bundle
  OBSV names are fit-only (16; holdout 0017–0020 absent), binds holdout cameras
  through fit-only OBSV anchors, calibrates exposure on fit only, renders the
  4 unseen evidence holdout poses, and emits `seed_heldout:true` pose maps.
  New ledger `coherence/q2_rtx/observed_span_full/ledger.json` digest
  `e42a11974b67…`: **I1 pass** (20 pairs, MAE .0071, luma corr .9917, SSIM
  .9666, edge IoU .8323, I1 .9381, pset .9945; all six controls rejected),
  **I2 measured pass** (4 unseen evidence holdout cameras: MAE .0137, luma
  corr .9641, SSIM .8822, edge IoU .7393, I1 .8770, pset .9852; frame-shuffle
  control rejected), **I3 pass** (palette .9991, motif .9725, organic .9737,
  landmark .9982, visual .9859; all controls fail including other-game Wolf
  source frames margin .506), **I5 pass** (`holon_conformance_gate.py`
  29/29; coherence report `truth_closure/holon_conformance.json` all nine
  checks true; `lawful_projection_gate.py` now excludes the cfg(test) module
  from production hue scans after test-only luma/chroma helper calls caused a
  false failure; added contact-symmetry, motor-closure, observer-idempotence
  and renderer observed-page provenance tests). **I4 remains pending**:
  free-roam report not present; support walk still `route_fallback true` /
  `path 0.0`; negative evidence: handoff at 0.5 m still drops to blocky
  inferred order-palette rooms (Rheo sheet), and diagnostic handoff 2.6 m
  stayed coherent on observed frames 0–7 then opened black holes frames 8–14,
  proving the fallback route leaves observed geometry coverage. C2/C3 remains
  open on seed-grounded continuation appearance, free-roam coverage/actions,
  and I4 report.
  *C3 free-roam follow-up (2026-12-19):* measured observed support now merges
  with the Holon pack inside the 5 m observed envelope (measured walkable/
  ground stays authoritative there; pack owns outside), and headless/window
  handoff uses the measured observed view envelope (farthest certified view
  from the first, min 0.5 m; Q2 2.07 m) instead of the fixed 0.5 m pocket.
  Support walk is now the default whenever a non-trivial support path exists
  (route spine fallback only if support path < 1 m): new 320×180 144-frame
  walk on `q2_clean3` has `walk.authority=support`, `route_fallback=false`,
  `path=6.25 m`, `reached=true`, `clearance=.5625`, `poses=39`,
  `observed_frames=98/144 (.681)` with `handoff.hidden=true` at
  `moved_distance=2.07 m`. The I4 gate `scripts/free_roam_gate.py` now runs and
  emits `truth_closure/free_roam.json`: support grid 18,032 cells, walkable
  2,221, reachable 2,221 (**reachable_fraction 1.0**, single connected
  component, spawn `[.101,.094]`); checks true for one-support,
  clock-continuity, provenance-single-channel, free-look (means
  `[34.56,44.2,43.09]`, yaw deltas `[28.21,24.86]`), window-headless parity
  test; **false** for temporal-stability (handoff pop max adjacent MAE `25.57`
  vs median `10.0`), free-actions, portal-traversal, continuation-coherence
  (pending). Coherence ledger rerun with free-roam+conformance:
  `observed_span_full/ledger.json` digest `69f45610153a…` — I1/I2/I3/I5 pass,
  **I4 measured false**. Inference appearance: smooth panel gate widened to
  low-chroma supports with modest measured block-tone variation
  (`order_texture.x` .30–.55), turning the blue-gray Q2 wall from block mosaic
  to smooth panels (frames 24–100 MAE ~9.3 vs old; shader test passes), but
  Rheo review of observed f80 vs inferred f105 still reports the inferred side
  as incoherent vertical brown/black bars; route/support continuation still
  walks into mismatched seed chamber geometry and the handoff pop remains.
  Next C2/C3 work: align continuation geometry/lighting to the observed room
  and remove the handoff pop; wire headless actions/portal traversal and
  continuation p-set scoring into the I4 gate.
  *Lighting closure follow-up (2026-12-19):* inferred display exposure now
  calibrates to the first observed view's masked central luma instead of the
  whole-video biome median (Q2 target 35.55, settled exposure 1.018 vs old
  0.619 at target 21.99), and ambient fill chromaticity is tinted toward the
  first view's central RGB mean with energy preserved
  (observed [30.49,36.51,40.92] → ambient [0.0383,0.0458,0.0514] from gray
  base). At the 6 s clip handoff, frame mean luma now stays continuous:
  f97 observed mean 31.0 (RGB [26.3,31.5,35.3]) → f98 inferred mean 31.1
  (RGB [33.1,32.6,27.5]); previous old exposure dropped to mean 19.2. This
  removes the brightness pop but **not** the geometry/palette pop: inferred
  f98+ still shows warm vertical bars/close walls and frames 125–143 still
  enter mismatched geometry/noise (frame mean jumps 22.95→49.19 in the
  24-frame I4 temporal probe; max adjacent MAE 30.55). Re-ran free-roam gate:
  reachable_fraction 1.0, support walk authority support, one_support/clock/
  provenance/free-look/window parity true, **temporal_stability/free_actions/
  portal_traversal/continuation_coherence false**; coherence ledger digest
  unchanged `69f45610153a…`, I1/I2/I3/I5 pass, I4 measured false. Next work:
  align/cull inferred chamber walls and feature carriers where observed room
  is open (or add a lawful portal connecting observed support to the seed
  chamber), then re-run I4 temporal/continuation checks.
  *Continuation cull/portal attempt + bounded walk (2026-12-19):* culling
  inferred walls inside the 5 m observed-open support mask removed 1,565
  inferred triangles and opened a corridor, but exposed ~40% black void behind
  the root chamber wall (the seed continuation lies along -Z through its
  portal, not +X through the observed room wall); route-stop goal experiments
  left observed coverage early (22–24% black holes) and entered dark warm
  blocky chambers. Both reverted. Instead the default observed-start walk now
  targets the measured observed view envelope inset by the 0.35 m body radius
  (Q2 path 3.5 m, 23 poses, clearance 1.8125); 144-frame clip stays
  **144/144 observed frames**, handoff hidden false (moved 1.780 < envelope
  2.07), max adjacent MAE 5.58 vs median 2.43. Rheo review of f0 vs f143:
  same coherent industrial room, end frame motion-streaked but not blocky/
  void. I4 gate rerun: **temporal_stability now true** (max adjacent MAE
  11.20 vs median 8.15, max black .0184), reachable_fraction 1.0, support walk
  authority support; **free_actions, portal_traversal, continuation_coherence
  remain false**, I4 measured false. Ledger digest updated to
  `cd7a6d800c7e…` (I1/I2/I3/I5 pass). Next: build the lawful observed→seed
  chamber portal along -Z and re-enable continuation past the envelope.
  *Portal probe (2026-12-19):* dumped the 20,282 exact architecture triangles
  (8,632 inferred / 11,650 observed). First-view +X ray hits the inferred far
  wall at t=2.846/2.860 (seed mat21 accent + mat20 wall), matching the observed
  room's far wall; the seed portal corridor is open along -Z at x≈1.43 (no
  wall hit to -31 m). Routing the support walk to route stop 1
  `[1.43,0,-3.74]` gives a 10.25 m path (clearance 1.44, poses 62), but
  observed playback leaves coverage during the turn: black 3.6% at z=-0.91,
  6.8% at z=-1.08, 9.6% at z=-1.25, 21% at z=-1.42. With handoff at moved
  1.80 m: observed frames 66/144, handoff pop max adjacent MAE **29.18**, and
  inferred f70–143 show 10–19% black void with dark yellow blocky chambers;
  with measured envelope 2.07 m: observed 78/144 and 17–24% holes before
  handoff. Corridor/wall culling alone exposed ~40% void. All these probes
  reverted; default bounded observed walk retained (144/144 observed, temporal
  pass). A lawful portal requires closing/aligning the seed chamber gap beyond
  the doorway, not merely opening a wall. I4 still fails
  free_actions/portal_traversal/continuation_coherence.
  *Raycast correction + I4 probes (2026-12-19):* raycast against the dumped
  20,282 architecture triangles from portal poses f70–143 hits geometry on
  **100% of sampled rays (0% misses)**. The black region is therefore not a
  missing shell/void: pixels are inferred surfaces (mat0 role14/17) rendered
  near-black under the clip's 9-pose exposure (1.667); single-pose calibration
  raises exposure to 5.96 and fills the frame (mean 38.4). Tested high ambient
  at clip exposure (pose80 mean 12→34, black .19→0), but recalibrating
  exposure cancels the gain. The real continuation blocker is inferred
  surface lighting/material appearance, not a geometric gap.
  `free_roam_gate.py` now measures **portal traversal** and **continuation**
  explicitly: explicit stop-1 route goal visits regions `[0, 3, 0]` through
  `route_fallback=false` support path (10.25 m, 115 poses), **portal_traversal
  true**; continuation after hidden handoff (frame 28, 68 frames) measures max
  black fraction **.2486**, mean luma **21.87** → **continuation_coherence
  false** (threshold max black ≤.15, mean ≥18). I4 still false on
  free_actions + continuation_coherence; ledger digest updated to
  `8b948fd4c8cc…` (I1/I2/I3/I5 pass).
  *Ambient persistence + auto-exposure continuation (2026-12-19):* fixed a
  real lighting bug: `scene` is cloned each frame, so the calibrated ambient
  tint was being reset on every frame; `calibrated_ambient_fill` now persists.
  Added damped per-frame inferred auto-exposure
  (`damped_inferred_exposure`, test
  `damped_inferred_exposure_tracks_observed_luma_target`) toward the first
  observed view's central luma. Default observed-start walk now targets route
  stop 1 through the seed portal (10.25 m support path, 115 poses, clearance
  1.4375), with observed envelope inset by 0.35 body radius; handoff at frame
  63 (observed 63/144). On the 6 s clip, auto-exposure lifts the dark corridor:
  f63 mean 46.8 → f80 mean **29.6 / black .008** (was 12.1 / .192), f90
  33.7 / .002, f100 31.9 / .004, f120 28.4 / .021, f143 30.1 / .011; max
  adjacent MAE 29.2 at handoff remains. `free_roam_gate.py` rerun:
  **portal_traversal true** (regions [0,3,0]), **temporal_stability true**,
  **continuation_coherence true** (explicit portal probe after handoff: 74
  frames, max black **.0947** ≤ .15, mean luma **30.46** ≥ 18); only
  **free_actions false** remains, so I4 still false. Coherence ledger digest
  updated to `51accf142d33…` (I1/I2/I3/I5 pass). Rheo review of inferred
  f80/f100: no large missing shell but f80 still reads underexposed and walls
  remain golden-yellow block/grid mosaic; material coherence with the source
  industrial room is still open.
  *I4 free-action probe + ledger pass (2026-12-19):* added headless
  free-action/intervention probe to `free_roam_gate.py`: hidden portal pose
  rendered with deterministic introduced light `0,0.12,-0.12,0,0.12,-0.95,30`
  vs zero-intensity repeat control on the same source/world digest. Measured
  mean abs delta **1.221**, max abs delta **139.0**, zero control **0.0**,
  same world digest true → **free_actions true**. Full I4 report now
  **pass=true**, reachable_fraction 1.0, all nine checks true. Coherence ledger
  `observed_span_full/ledger.json` rerun: **pass=true**, I1/I2/I3/I4/I5 all
  true, digest `6a0b30b4f7d5e13e5c57a01d4e09715f23a02bac8b79fd3d816a6ec46e61e883`.
  Remaining critical gaps before C4 promotion: inferred material/tone still
  golden-yellow block/grid vs source industrial room, frame-63 handoff pop
  (6 s clip max adjacent MAE 29.2) remains, continuation probe uses basic
  black/luma envelope not full p-set scoring, and cross-domain I1–I5 re-gate
  (Wolf/Doom/Raptor/corpus) is not run.
  *Source-grounded continuation materials + handoff dissolve (2026-12-19):*
  inferred continuation triangles now inherit the observed-start room's
  wall/accent/floor/ceiling material p-sets by role
  (`ground_inferred_materials_in_observed_start`, test
  `inferred_materials_inherit_observed_start_room_psets`); golden-yellow
  block/grid walls in the portal corridor become blue-gray industrial
  materials. On the 6 s clip, inferred f63–143 RGB settles to ~[30,38,45]
  matching observed f62 [32.9,36.9,43.0], black ≤0.2%, mean luma 35–38. Added
  a bounded 0.30 m aligned cross-dissolve before the envelope boundary
  (`OBSERVED_HANDOFF_TRANSITION_M`, trace `handoff.transition`, holon
  reference rendered with inferred exposure); handoff adjacent MAE dropped
  **29.2 → 20.6 (materials) → 8.29 (dissolve)** vs median 3.77.
  `free_roam_gate.py` rerun: **pass=true**, all nine checks true, temporal max
  adjacent MAE 14.51 vs median 7.63, portal continuation 74 frames max black
  **.0198**, mean luma **37.26**, free-action delta **1.7308**, max 115, zero
  control 0.0. Coherence ledger remains **pass=true** I1–I5, digest
  `6a0b30b4f7d5…`. Rheo review of dissolve f61 vs inferred f63: transition
  coherent, no black void, industrial grey/blue palette; still reports blocky
  yellow/orange accent panels and flatter geometry than source. Remaining
  before C4: reduce accent panel blockiness, full p-set continuation scoring,
  cross-domain re-gate Wolf/Doom/Raptor/corpus.
  *Full p-set continuation scoring + accent trim (2026-12-19):*
  `free_roam_gate.py` now scores post-handoff continuation frames by the full
  frozen p-set vector against 64 sampled source-seed manifest frames
  (luma/chroma/orientation histograms, spectral bands, detail norm, coherence,
  luma std/mean; threshold `i2_pset_sim_min = 0.58`). Measured Q2 p-set
  similarity **0.7884** (luma_hist .7077, chroma_hist .6193, orientation .9812,
  spectral .9404, detail .8430, coherence .9915, luma_std .4355, luma_mean
  .5909), max black .018, mean luma 37.32; continuation_coherence passes on
  p-set scoring (not black/luma alone). Inferred wall accent role15 now falls
  back to observed-start wall p-set; only screen/decal roles 6/13 keep the
  observed-start accent p-set. Rheo review of grounded f63/f90: palette is
  now cool industrial grey/blue, but blocky yellow-green **Observed-origin**
  decal panels (seed material 34, role 6) remain focal; they are remote
  observed-projection carriers, not inferred palette cells. I4 remains
  pass=true all nine checks; ledger digest `6a0b30b4f7d5…`. C4 cross-domain
  block: manifests exist for Q2/Wolf/Doom, but clean-start captures/bundles
  for Wolf/Doom and Raptor are absent; Raptor source video is not in
  `sources/` (only `sources/corpus/` candidates; exact source seed video
  must be provided or identified by user).
  *C4 cross-domain clean re-gate (2026-12-19):* built clean Wolf and Doom
  workspaces (no clips) and captured fit 16 + holdout 4 evidence spans.
  **Wolf** (`world_build/wolf_clean/unfolded.lvl`, source `7a1474782caf…`,
  observer `500dad806515…`): I1 **false** — MAE .0463, luma corr **.8095**
  (< .86), SSIM .8154, edge .8304, I1 .8151, pset .9809; all controls rejected.
  I2 **false** — 4 unseen holdout: MAE .2313, corr .0475, SSIM .0768, edge
  .1521, I1 .0754, pset .9047; controls false. I3 **pass** visual .9098
  (palette .9079, motif .8926, organic .9654, landmark .8745; other-game
  control pass). I4 measured **false** — free_roam report reachable 5968/14569
  = **.4096**, temporal_stability false, continuation pset .7788/max black
  .0536. I5 pass. Ledger digest `7663b16ad6be…`.
  **Doom II** (`world_build/doom2_clean/unfolded.lvl`, source `1f5bbc71dd8d…`,
  observer `79c18fa8b102…`): I1 **pass** — 20 pairs MAE .0193, luma corr
  .8642, SSIM .857, edge .806, I1 .8526, pset .9931; controls rejected. I2
  **false** — after fixing explicit pose-map heldout precedence, 4 holdout:
  MAE .0933, corr .3213, SSIM .2875, I1 .2991, pset .9710; frame-shuffle
  pset margin .0088 < .015. I3 **pass** visual .9578 (palette .9599, motif
  .9453, organic .9587, landmark .9768; other-game pass). I4 measured
  **false** — reachable 12644/13022 = **.9709**, temporal false, continuation
  pset .7976/max black .2746. I5 pass. Ledger digest `13509fff71fd…`.
  Also fixed `coherence_gate.py` to trust explicit per-pair pose-map
  `heldout` flags over manifest scan-frame ordinals (short-video Doom
  collision had mislabeled 4 fit pairs as heldout).
  **Raptor 2D blocked:** `sources/raptor_320x240.mp4` is absent; only
  `sources/corpus/` candidates exist and the exact seed video must be
  supplied/identified by the user before a manifest or capture can be frozen.
  Q2 cross-check after remote observed-decal withholding: continuation pset
  .7687, max black .018, mean luma 37.75, temporal max 13.62/median 7.06;
  `free_roam_gate.py` remains pass=true all nine checks; Q2 ledger remains
  pass=true I1–I5 digest `6a0b30b4f7d5…`.
  *C4 clean source-window closure (2026-12-19):* rebuilt contiguous, certified
  windows from the raw seed videos, with evidence fit 16 + unseen holdout 4
  and final engine (identity evidence playback, spawn-connected support,
  scaled afterglow, pose-relative intervention light, planar-sheet support).
  **All four domains pass I1–I5.**
  **Q2** (`world_build/q2_clean3/unfolded.lvl`, manifest
  `coherence/q2_rtx/manifest.json`): I1 MAE .0027, corr .9928, SSIM .9764,
  edge .9479, I1 .9754, pset .9970, all six controls rejected (grain margin
  .0531); I2 4 holdout MAE .0137, corr .9641, SSIM .8822, edge .7393, I1
  .8770, pset .9852; I3 visual .9920; I4 pass all nine checks, support
  2221/2221 reachable (grid 25600, void ground 928), temporal 13.615/5.627
  (handoff 5.627/11.255), action delta 26.3898 (max 136, zero 0),
  continuation pset .7688 / black .018 / luma 39.65; I5 pass; ledger digest
  `eb9a3b0580e47f18…`.
  **Wolf 3D** (`world_build/wolf30_501/unfolded.lvl`, source 501.0 s, 0.65 s
  @ 30 fps; manifest `coherence/wolf30_501/manifest.json`): I1 MAE .0077, corr
  .9562, SSIM .9625, edge .9408, I1 .9475, pset .9987, controls rejected
  (grain margin .0716); I2 4 holdout MAE .0385, corr .7808, SSIM .8127, edge
  .7041, I1 .7376, pset .9936; I3 visual .9980; I4 pass all nine, support
  14716/14716 reachable (void 3933), temporal 15.785/7.77 (handoff
  9.497/15.539), action delta 48.8109 (max 162, zero 0), continuation pset
  .7814 / black .0014 / luma 94.14; I5 pass; ledger digest
  `e45d748810fec6c3…`.
  **Doom II** (`world_build/doom2_238/unfolded.lvl`, source 238.2 s, 0.325 s
  @ 60 fps; manifest `coherence/doom2_238/manifest.json`): I1 MAE .0036, corr
  .9745, SSIM .9579, edge .8737, I1 .9540, pset .9994, controls rejected
  (grain margin .0772); I2 4 holdout MAE .0178, corr .8726, SSIM .7893, edge
  .3685, I1 .7700, pset .9971; I3 visual .9957; I4 pass all nine, support
  5260/5260 reachable (void 4301), temporal 9.794/3.799 (handoff
  2.802/7.597), action delta 12.658 (max 71, zero 0), continuation pset .8686
  / black .3046 / luma 55.67; I5 pass; ledger digest `75ad8fc56a734b64…`.
  **Raptor 2D** (`sources/raptor_call_of_the_shadows.mp4`, sha
  `08ae8644440a…`, 320x200 @ 30 fps; clean window start 124.0 s, 0.65 s;
  manifest `coherence/raptor_124/manifest.json`, digest `999ee3640674…`;
  bundle `world_build/raptor_124/unfolded.lvl`): I1 MAE .0067, corr .9443,
  SSIM .9519, edge .9067, I1 .9372, pset .9965, all six controls rejected
  (additive grain margin .0512); I2 4 holdout MAE .0333, corr .7217, SSIM
  .7596, edge .5333, I1 .6859, pset .9827; I3 visual .9891 (palette .9940,
  motif .9787, organic .9911, landmark .9957; other-game .4956 rejected); I4
  pass all nine, support 3615/3615 reachable (grid 25600, void 2009), portal
  traversal visited regions [0,3] (extended 160-frame detour budget), temporal
  3.681/2.592 (handoff 2.638/5.184), action delta 19.1366 (max 201, zero 0),
  continuation pset .7445 / black .0032 / luma 25.95; I5 pass; ledger digest
  `da8a69585d17cdbb…`.
  Engine and instrument fixes landed: `prune_far_points` near-quartile scene
  scale for rotation-only/2D captures (`ccf710d4`); identity evidence playback
  for duplicate near-static poses; pose-relative intervention light; spawn-
  connected support with disconnected ground marked void (`02f8854b`);
  strongly planar sheet captures (`(p95-p05)/p50 <= 0.05`) exclude observed-
  provenance regions and measured planar obstacles from the Holon support
  projection (retaining observed floor spawn) and use a 12-step shared-clock
  handoff afterglow (normal captures keep 4 steps); adversarial grain is
  additive across the display range so pure-black pixels cannot evade the
  control; `free_roam_gate.py` parses only walk-map rows and extends the
  portal recording generically when a long support detour needs more frames,
  and checks the handoff boundary against median motion while overall motion
  uses the p75 baseline (so a static observer overlay cannot turn motion into
  a false instability; the 4-step Raptor pop still fails 9.49 > 7.34).
  Observer-attached OBSV face pixels now stay screen-fixed over inferred
  continuation after exposure/afterglow with `RHEO_NO_OVERLAY` parity and
  unchanged seed/world digests. `coherence_gate.py` explicit pose-map heldout
  flags precedence.
  `/mnt/storage/opencode` pruned to ~3.0 GB. New seeds downloaded and listed
  in `sources/manifest.json`: Raptor, SMB3, Pac-Man.
- [x] **C2 — Held-out projection, p-set conservation, and seed-driven
  continuation (I2/I3/I5).** Held-out chronological/regional projection;
  symmetric distribution distances for source-seed p-sets; frozen identity
  axes + adversarial controls; maximum-entropy closure from seed invariants
  only; observer-attached HUD/viewmodel (X6.7f) from measured attachments.
- [x] **C3 — 100% free-roam capability gate (I4).** One support/clock/
  provenance across walk/collision/visibility/GI/streaming/window/headless;
  explorer/bot reaches 100% of player-accessible support, portals and return
  loop; free-look/free actions/interventions; sampled free-roam poses pass
  I1–I3 and temporal stability; produce free-roam clip from observed start.
- [x] **C4 — Cross-domain re-gate + promotion.** Re-run I1–I5 across Q2,
  Wolf3D, Doom II, Raptor 2D and corpus controls; promote only when the
  source-seed coherence vector improves with controls and all free-roam/
  holomovement conformance gates pass; update whitepaper/tasks with evidence.

## Current status (2026-12-19)

- **Priority reset complete (2026-12-19):** `C0`–`C4` are closed on Q2,
  Wolf 3D, Doom II and Raptor 2D; all four pass I1–I5 and the nine-check
  free-roam gate (`sources/raptor_call_of_the_shadows.mp4` supplied, plus
  SMB3/Pac-Man seeds registered). Scalar X6.7e chasing remains superseded;
  secondary truth-closure leaves (G3/G5/G6/G8/G9) stay labelled open.
- **Top priority: source-seed coherence + true free roam** — one holomovement
  seed, observed-projection truth, held-out p-set conservation, 100%
  free-roam playability, and cross-domain generality. Public-use bar is far
  above the prior ~6% likeness: thousands of surfaces and world biomes must
  reproduce source likeness generically without game branches/templates.
- **Historical X6.7 status (kept for evidence):** measured surface order,
  organic surfaces/shapes, motif layout, feature silhouettes, observed
  span/start and the visual identity gate were developed before the reset;
  see the slices below and the archive. The current canonical artifacts were
  removed by the clean-start reset; do not promote old scalar probe clips.
- **X0–X6.1 closed and archived**; **F0–F6 closed and archived**; **G0/G1/G2/
  G4/G5/G6/G7 closed**; secondary truth closure leaves **G3 `[ ]`**,
  **G8/G9 `[~]`**.
- **X6.7a complete (commits `f90d926d`, `9815b60e`, `b07c64ea` + X6.7g/h/j):**
  run-level face palette + explicit dark mortar, zero-mean chroma gating,
  measured aspect/joint/width/course/tone/texture order, harmonic field basis
  + rectified 8x8 symbolic occupancy/edge/tone grid, bounded hash-grain
  fallback, flat measured floor/ceiling, adaptive architecture lighting
  contrast. Pinning tests separate Wolf-like blue block walls/cyan doors/flat
  supports from generic gray/teal, and Q2-like rusted riveted panels/orange
  trim from gray/teal controls; W5/order round-trip and provenance pinned.
  Wolf preview luma grey `.30` vs source `.30`, blue `.14-.16` vs source
  `.15-.20`; Q2 observer probe retains direct contrast (`ratio 2.52`).
- **X6.7g complete:** measured mortar-gap irregularity (`texture[3]`), organic
  domain warp/chipped rounded corners/displaced micro-relief with
  `style.organic_scale` control; clean-grid control stays rectangular.
- **X6.7h complete:** pose/depth support planes rectify sampled pixels into a
  measured 8x8 symbolic motif grid (void/mortar/face/edge class + 4-bit tone)
  and low-order harmonic basis (phase/orientation/amplitudes) per material
  order; planar captures keep periodic-statistics fallback. GPU SurfaceForm
  rows grow 320 -> 432 bytes; WGSL samples the grid for palette, joints,
  mortar/trim and relief plus harmonic modulation. Q2 observer probe measures
  2 rectified grids (`fill .30-.33`, `contrast 1.0`); observed pages stay
  provenance-gated so observed preview matches fallback exactly while inferred
  carriers synthesize the grid.
- **Cross-game grid polish (Doom II/Doom3 probes):** grid-active forms own
  measured alignment so synthetic warp/stagger/size jitter no longer destroys
  rectified panel grids; Doom II probe walls are now straight/aligned panel
  courses instead of wavy oversized blocks. Doom3 planar observer pass yields
  9 regions/31 materials/180 features (pose/depth refused on the selected
  window, so periodic fallback remains).
- **X6.7b complete:** feature/object p-sets carry compact measured 8x8
  silhouette masks, occupancy, aspect, orientation, signed attachment depth,
  bevel/recess allowance and outline cue; carriers emit mask-run outline
  faces and beveled sides bounded by declared depth/recess and wall caps.
  Doom II probe: 14/14 features measured silhouettes (`occupancy .33-.97`,
  `aspect .55-2.89`, depth `.013-.028 m`, bevel `>= depth`); invalid depth /
  occupancy / mask validation and legacy omission pinned.
- **X6.7c complete:** metric floor support patch sets region footprint aspect;
  `region_dims` applies measured aspect area-preservingly (square aspect keeps
  the prior square footprint); measured portal `height_share` feeds door
  headroom; route children order by subtree material-chroma/landmark/contrast
  salience (`RouteStop.chroma/salience/landmark`); `ObservedShare` reports
  views/source frames/span, observed-vs-inferred frame share and surface
  share; route manifest reports distinct visited stops/regions, landmark and
  salience coverage. Q2 preview manifest: `observed_span_m 2.155`, 13 stops,
  11 landmark regions, 4 visited landmarks (`coverage .364`, salience share
  `.387`).
- **X6.7j complete:** roofed nodes preserve observed ceilings, planar captures
  no longer promote ceiling-band heuristics into sky/portal apertures,
  roofed inferred closure uses ceiling fixtures instead of invented wall
  lamps, luminaire role owns its emitter closure independent of material
  form, and sky display exposure clamps at unit; Wolf preview has no white
  blank portals/ceiling gaps/wall panels.
- **X6.7d complete (gate live; current identity fail):**
  `scripts/x6_visual_identity_gate.py` emits paired source/render region
  sheets and measures X0 exact start, observed-vs-inferred share, palette/
  field, motif/edge occupancy, organic contour/bevel, contact/motor and
  landmark/high-chroma coverage; all five controls fail by margin and
  `--self-test` passes 11/11. Current canonical Q2/Wolf report is **fail**
  (24/27 checks): Q2 palette `.553 < .58`, motif `.391 < .42`, Wolf palette
  `.310 < .58`; Rheo blind advisory: not the same visual world. Promotion
  stays blocked pending X6.7e.
- **Open identity gaps:** matched visual identity floors/re-promotion
  (X6.7e), HUD/viewmodel support, public-scale throughput.

## Grand 10x visual improvement — observed Holomovement start → infinite (2026-12-18, TOP PRIORITY)

**Priority lock (subordinate to HV2).** HV2 HM0–HM8 is the core workstream;
this X6 queue is retained as observed-span/identity/throughput deliverables
inside HM5–HM8. No new shader/material polish lands as a substitute for the
faithful Holomovement core or for observed start/projection/pages progress.

**Why now.** Clip `out/1332_q2_holon_free_6s.mp4` is honest material/band polish
on a representation that is still only ~15% Quake-2-like: the walk path is
dominated by `inferred_surface_closure` boxes and fixed descriptor profiles
while the source's observed geometry/pages/light are not the visible world.
The direction is fixed by
[`docs/brainstorming/2026-12-14-q2-infinite-video-world.md`](docs/brainstorming/2026-12-14-q2-infinite-video-world.md):
**exact observed start first, then the same seed contact/motor/aperture grammar
unfolded to infinity.** No new game branch, no template kit, no splat/depth-warp
world, no observed page on inferred geometry.

**North-star statement.** Enfold the whole source video into one observed
Holomovement seed (p-sets, contacts, motors, apertures, material p-sets,
FormSpecs, harmonic appearance, lights, object/actor tracks). Render the exact
observed start from seed-derived observed projection and observed pages; extend
outside the observed envelope only by deterministic maximum-entropy closure
over those invariants in the one Holon support, judged by held-out source order,
contact sign, seam, memory and controls.

**Slices (work in this order; each lands with docs/whitepaper + gates):**


> **Closed:** X0–X6.1 are archived in
> [`docs/tasks-archive-2026-12-19.md`](docs/tasks-archive-2026-12-19.md).
> Remaining open slices start at X6.2 below.

### X6.2–X6.4 — Vision-true architectural queue (open)

- [ ] **X6.2 — Watertight `FormSpec` observed shells +
  `project_form_page`:** (observed rim only; does not address inferred
  visual identity) replace confetti `observed_contact` cell patches
  (`mean_patch_m2 = 0.05–0.09 m²`) with plane-intersection-clipped closed
  room polygons ($P_i \wedge P_j$) carrying alpha-aware observed pages on
  `Observed` quads only (`whitepaper.md` §3.1.4), eliminating the
  `0.50 m` leaf-vs-box cliff and `f=12` cutout tear without any alpha
  crossfade.
  - Progress (`X6.2a`, 2026-12-18, commit `5eb0c9b9`): added
    `observed_node_shell_quads` + `observed_shell_quads_for_world` in
    `unfoldment.rs` — fits observed planes, assigns node-local inlier
    support, clips inward floor/wall/ceiling faces against node
    boundaries, majority inlier material, `Observed + SeedContact`
    provenance; unit test `observed_node_shell_clips_six_watertight_inward_quads`
    pins 6 inward full-face quads (`rheo-dzog` 560/560 pass).
  - Coherence audit of `out/1372` (`t>1 s` switches from source Doom II
    leaf to inferred room): naive shell activation (replacing contact
    quads with node-box-clipped shells before page projection) was
    rejected — it produced a crude green stone box (node 0 box
    `4.1 × 10.7 × 5.1 m` clipped shell, 5 faces, 219 m²) with a white sky
    gap and occluded the observed leaf at frame 0; reverted. Temporary
    `OBSERVED_HANDOFF_END_M = 100` probe kept the source corridor coherent
    for all 6 s but exposed the raw HUD/weapon (observer-attached leaf),
    confirming the `0.50 m` handoff law stays and the true fix is
    page-projected observed shells + coherent inferred materials/lighting.
    Doom II x61 `observed_world`: all 3 regions measured `wall_form = 0`,
    material 0 grey-green `[0.41,0.43,0.36]` (`edge 0.02`,
    `aniso 0.03`), so inferred closure falls into generic stone bays
    instead of panel corridor + ceiling lights (`X6.4`). Rheo
    `inspect_media` on `1372` frame 0 vs frame 48 confirms source-like
    corridor (metal doors, yellow lights, white ceiling grid, HUD/weapon
    observer face) -> sterile grey industrial room (grey panels, bright
    floor, dim walls, no yellow ceiling lights), no black holes or
    z-fighting. Removing the observed-luminaire lamp suppression in
    `inferred_surface_closure_impl` added only 11 inferred lamp quads
    (`197 -> 208`) and looked identical, while breaking two inferred
    object-closure tests; reverted (`rheo-dzog` 560/560 pass). Observed
    wall detail measured `0.313–0.320` (> `0.18` panel prior), so
    DoomII's grooved panel corridor classifies as masonry — the panel
    vs masonry classifier is a detail-ratio heuristic, not enough for
    X6.4 material fidelity.
- [ ] **X6.3 — Multi-window certified `motor_chain` chaining (identity
  priority, 2026-12-19):** run
  overlapping observer-masked certified windows (`170ca99d`) stitched into
  one pose graph / `RegionComplexPlan` seed so worlds enfold multi-room
  walkthroughs instead of 0.5–0.8 s snippets. This is the existing task
  with the highest identity leverage because observed pages stay on
  observed geometry; it extends the exact-source span, not the inferred
  world. Run beside X6.7.
  - Progress (2026-12-19): `motor_chain --stitch-windows` runs overlapping
    certified windows (`chain` width, `max(4, window/3)` overlap) and aligns
    them by shared-frame rotation averaging plus metric scale/translation
    (overlap residuals reported); `dzog-gen observe` passes the flag so any
    capture longer than one chain window chains to one evidence graph.
    Unit test `stitch_windows_aligns_overlap_scale_rotation_and_holds_out_tail`
    pins exact similarity recovery. Raptor 1.3 s probe (39 frames, default
    chain 20 -> 3 windows, 39 cameras / 113412 points, overlap 0.003 m /
    0.07 deg) matches the single-chain 39-view graph to 7.8 mm max / 0.07 deg,
    rebuilds `world.lvl`/seed/`unfolded.lvl` with 30 OBSV views + 9 interior
    holdout and passes the full coherence vector: I1 39 pairs MAE `.0041`
    SSIM `.9727` I1 `.9612`, I2 9 unseen MAE `.0176` SSIM `.8816` I1 `.8319`
    pset `.9848`, I3 visual `.9876`, I4 free-roam all nine checks (support
    3615/3615, temporal 15.13/6.42, handoff 5.192/12.839), I5 pass; ledger
    `/mnt/storage/opencode/x63_probe_stitched/ledger.json` digest
    `a7f9aaebd901…`. Wolf 1.3 s stitched probe (40 frames, 3 windows) also
    certifies (overlap 0.011 m / 0.18 deg; window-2 depth scale 0.656
    normalized; relative pose error <= .25 deg vs single chain). Remaining:
    promote multi-window canonical windows across Q2/Wolf/Doom/Raptor so
    default showcases use the extended observed span.
- [ ] **X6.4 — Seed-measured lighting/material fidelity + cross-game
  re-gate:** route observed emissive features directly into
  `architecture_lights`, carry measured spectral/edge stats into inferred
  `SurfaceForm` rows, and re-gate Q2 + Doom II + Wolf3D together on
  `heldout_truth_gate`, `source_fidelity_gate` (`-> 0.85`), `x3/x4/x5`,
  and Rheo visual review.
  - Progress (`X6.4a`, 2026-12-18): `observed_level.rs`
    `intern_observed_material` now refuses to merge materials whose
    measured spatial forms differ (band-energy L1 `<= 0.25`, edge
    `<= 0.08`, contrast `<= 0.12`, anisotropy `<= 0.80`), with a
    near-budget albedo fallback so 64-region scan worlds stay within the
    256-material record bound. New test
    `material_interning_preserves_measured_spatial_form_differences`
    pins merge identical / keep distinct. `x5_biome_place_gate.py`
    7/7 pass (`q2_console` 18/24, `wolf3d_f6` 12/54, `raptor_2d_f6`
    4/14); clip90 `--observe-world` stays at 256/256. Doom II x61 still
    merges ceiling onto wall material (`materials [0,0,1,0]`): the
    top-10%-of-window ceiling band samples dark ceiling framing, not
    the bright light grid; `1372` look unchanged (honest).
  - Probes (2026-12-18, both reverted): widening the ceiling material
    band `10% -> 25%` passes 561 tests and X5 7/7 (Q2 18/26, Wolf 12/56,
    Raptor 4/13) but Doom II x61 still materializes `[0,0,1,0]` because
    `material_from_radiance` normalizes both wall and ceiling radiance
    to the same `0.42` reflectance with the same chromatic ratio, so no
    visual gain; raising `FEATURE_MAX_SHARE` `0.08 -> 0.25` cut features
    `14 -> 9` and emissive features `5 -> 1`, breaking the tracked
    object test. Long observed-leaf probe (Rheo `ll_02`/`ll_04`) stays a
    coherent Doom II corridor through 3 s, confirming the remaining
    cliff is the `0.50 m` handoff into inferred closure (whose albedo /
    emission / panel form differ from the source) plus missing observed
    page projection on plane shells (`X6.2b`).


### X6.4b–X6.5 — Seed-fidelity invariants + generic continuation (2026-12-18 decision)

**Decision.** The primary path to "any seed video -> infinite world" (2D
raycast/isometric, 3D game footage, real film) is **not** envelope handoff or
observed-shell page projection (those refine the observed rim only). It is to
complete the measured seed record (world-space support, dual appearance face,
emission/object p-sets) and make inferred continuation `U(S, b)` a pure,
template-free function of those invariants. One closure law must then serve all
capture subspaces (`Planar`, `OrthogonalExtrusion`, `Full3D` from
`CaptureModel`) without panel/stone game-style branches.

- [ ] **X6.4b — World-space support + dual appearance measurement.**
  Sample material/radiance statistics on pose/depth-lifted support patches
  (not fixed screen percentages). Each support patch records both de-lit
  reflectance p-set and measured world-space radiance (`MeasuredRadiance`:
  mean RGB, luma mean/std, sample count) so bright ceilings/lights/windows are
  not collapsed into wall reflectance by the `0.42` normalization; preserve
  2D/planar fallback when depth/pose is absent. Dual appearance fixes
  brightness/mood; identity requires the measured grammar of X6.7a.
  - Progress (2026-12-18): added `MeasuredRadiance` and optional
    `SurfacePatch.measured_radiance` (`observed_world.rs`, validated and
    serde legacy-safe); `attach_observer_support` accumulates world-space
    radiance from masked pose/depth views per region support in the same
    sample loop that lifts the support planes. Metric test asserts ceiling
    radiance `< 0.65 ×` wall/floor on the synthetic room and wall/floor luma
    tracks measured pixel colour (`rheo-dzog` 561/561, `dzog-seed` 50/50).
    Next: consume `MeasuredRadiance` in material/form split + closure lighting.
  - Progress (2026-12-18, radiance consumption): `BiomeRegionDetail.support_radiance`
    -> `RegionComplexNode.support_radiance` propagates measured floor/wall/
    ceiling radiance into the plan (`implicate.rs`, `unfoldment.rs`);
    `measured_ceiling_emission` drives an inferred ceiling light-panel field
    when measured ceiling luma ratio `>1.15`, luma `>0.25`, std `>0.03`.
    Doom II x61 (`work/doom2_x61_rad`, start 6.3 s / 0.5 s / 40 fps):
    measured ceiling/wall luma ratios `0.390/0.327`, `0.440/0.314`,
    `0.502/0.306` (std `0.12–0.23`); inferred closure `197 -> 210` quads
    (`+13` ceiling panels), settled exposure `0.571 -> 0.317`, ceiling now a
    bright white grid panel field (Rheo f48: black-framed skylight/ceiling
    panel, no holes/z-fighting/ghosting). New test
    `measured_ceiling_radiance_drives_inferred_ceiling_light_field`
    (`rheo-dzog` 562/562 pass); `source_fidelity_gate` pass=True (`0.7368`),
    `x5_biome_place_gate` 7/7. Remaining: walls still grey stone vs Doom II
    green panels; material/form split has not yet consumed radiance.
  - Progress (2026-12-18, measured wall-form refinement, X6.4c): `observed_level.rs`
    `refined_wall_form` overrides `wall_form=0` to `MATERIAL_FORM_PANEL` when
    measured spatial form has `edge_density < 0.045`, `contrast < 0.18`,
    `band_energy[3] >= 0.35` (wood/masonry preserved). Doom II x61 observed
    world `wall_form 0 -> 9` (3 regions, 14 materials) and inferred closure
    selects panel bays with ceiling light-panel grid; test
    `measured_spatial_form_refines_panel_versus_masonry` (`rheo-dzog`
    563/563, `dzog-seed` 50/50); `source_fidelity_gate` pass (`0.7368`),
    `x5_biome_place_gate` 7/7 (18/24, 12/54, 4/14). Probe
    `/tmp/opencode/doom2/sheet12_rad2.png`; Rheo f48: coherent industrial
    corridor with white tiled wall, cylindrical pillars and ceiling grid, no
    holes/ghosting/z-fighting; remaining mismatch: source green panels vs
    light grey panels and heavy columns (still template geometry).
  - Progress (2026-12-18, radiance-driven p-set split + raw chroma):
    `BandStat::measured_radiance` measures display-referred support-band
    RGB/luma/std; `intern_observed_material` now keeps equal-reflectance p-sets
    separate when measured radiance differs (luma mean tolerance `0.06`, std
    `0.10`, near-budget fallback preserved). Material colours now average the
    un-lifted source pixels of the selected modal bin, preserving chromatic
    ratio (`Doom II` wall albedo `[0.41,0.429,0.361]` -> `[0.403,0.436,0.311]`).
    Doom II x61 (`work/doom2_x61_rad4`): 3 regions, **16 materials** (ceiling
    p-sets split from wall/accent/floor in all regions: mats `[0,1,2,3]`,
    `[0,1,2,4]`, `[0,1,2,5]`); 6 s observed-start clip
    `out/1374_doom2_x61_seedclosure_6s.mp4` (180 frames, 30 fps, walk 0.64 m/s)
    and sheet `out/1375_doom2_x61_seedclosure_sheet.png`, settled exposure
    `0.264`. Rheo pair review (observed frame vs late inferred frame): inferred
    side coherent, no critical defects; residual mismatch is the minimalist
    light-grey tiled room vs gritty green/grey industrial corridor. Rheo
    `inspect_media` video mode hit its 16k-token server limit on 4 s / 2.5 s
    cuts, so review used a 2-frame pair and single frames. Tests
    `material_interning_preserves_measured_radiance_differences` added;
    `rheo-dzog` 564/564, `dzog-seed` 50/50, `x5_biome_place_gate` 7/7
    (`q2_console` 18/40, `wolf3d_f6` 12/69, `raptor_2d_f6` 4/17),
    `source_fidelity_gate` pass=True (`0.7368` Q2, `0.7174` Wolf).
  - Progress (2026-12-19, support-radiance chromaticity in inferred closure):
    `tint_inferred_support_radiance` blends inferred shell/wall quad
    chromaticity toward the node's measured `support_radiance[slot]` mean RGB
    (luma preserved, bounded `0.25..0.65` sample weight, low-sample/dark
    refused, lamp/emissive quads untouched); test
    `measured_support_radiance_tints_inferred_closure_chroma_without_changing_luma`.
    Canonical probes with metric support radiance (Q2 regions 2/8/9,
    Doom II region 7) carry the law; all four free-roam gates pass unchanged
    (Q2/Doom continuation pset `.7688/.8686`, temporal identical).
  - Progress (2026-12-18, measured spatial form into inferred SurfaceForm):
    `BiomeRegionDetail.support_spatial` (additive serde field) is populated
    from observed material appearances and flows to
    `RegionComplexNode.support_spatial`, `ArchQuad.spatial`/`ArchTriangle.spatial`
    (role/feature-support selected), `ArchitectureSurfaceInput.spatial`, and
    rendered `SurfaceForm` rows. `architecture_surface_form` preserves measured
    spatial basis + periodicity scale, and `ArchitectureFormKey` hashes spatial
    bits. Tests: `measured_node_closure_keeps_seed_feature_driven_dressing`,
    `architecture_surface_form_preserves_measured_spatial_form`, and
    `support_spatial` assertion in `observed_world` biome round-trip. Doom II
    x61 `doom2_x61_spatial` probe: 6 s clip
    `out/1376_doom2_x61_spatialform_6s.mp4` + sheet
    `out/1377_doom2_x61_spatialform_sheet.png`; walls now render measured
    olive-green pixel-grid panels with console banks and ceiling light panels
    (Rheo f120: coherent, no holes/z-fighting/ghosting/floating geometry,
    "olive-drab and grey palette", seated console and glowing ceiling panels).
- [ ] **X6.4c — Emissive/feature/object p-sets across domains.** Promote large
  structured bright residuals (ceiling light grids, wall strips, windows, 2D
  glow cards) into measured emissive/object records with deterministic budget
  policies instead of arbitrary area caps; replace the single wall-detail
  ratio form classifier with measured multi-statistic form classification
  (band energies, orientation, periodicity, component scale). Observer
  masks/actor separation stay enforced; no HUD/page leakage.
  Feature/object p-sets must carry measured silhouette/outline, aspect,
  orientation and support attachment depth (X6.7b); area/luma residuals alone
  produce floating rectangular panels, not objects.
  - Progress (2026-12-18): raised tracked residual cap
    `FEATURE_MAX_PER_SUPPORT` `6 -> 12` (materials stay interned under the
    256-material budget); `x5_biome_place_gate` 7/7 with
    `q2_console` 18/43, `wolf3d_f6` 12/72, `raptor_2d_f6` 4/17;
    `rheo-dzog` 565/565, `rheo-dzog-render` 283/283, `dzog-seed` 50/50,
    `dzog-play --lib` 174/175 (one pre-existing
    `feature_object_carriers_enter_support_and_walk_geometry` failure). Remaining:
    structured emissive/object p-set promotion and chronology/extents/portal
    fidelity for the source-fidelity 0.85 target.
  - Progress (2026-12-18, feature raw chroma): residual component tracks carry
    `mean_raw`/`colour_raw` beside lifted transport means; feature materials,
    overflow matching and object residual targets use un-lifted source colour
    so emissive/coloured object p-sets keep chromatic ratio
    (`feature_materials_preserve_un_lifted_chroma_ratio`, `rheo-dzog`
    567/567). Raw feature chroma initially raised p-set counts past the X5
    dedup bound (`q2_console` 48, `wolf3d` 89); normalized-reflectance interning
    tolerance `0.015 -> 0.04` restores deterministic dedup:
    `x5_biome_place_gate` 7/7 (`q2_console` 18/32, `wolf3d_f6` 12/57,
    `raptor_2d_f6` 4/16). Feature-material overflow fallback now compares
    `candidate_material.albedo` (normalized reflectance), not raw radiance.
  - Progress (2026-12-19, structured bright promotion): `observed_level.rs`
    measures support-band luma mean/std and promotes structured bright
    residuals above the 8% share cap up to a 35% structural budget when
    `mean_luma > 0.55` and `mean_luma > band_luma + max(0.12, 0.5*band_std)`,
    rejecting full-band washes while keeping large solid panels/windows and
    thin bright strips. Test
    `structured_bright_residual_promotes_large_light_panel`; `rheo-dzog`
    568/568, x5 7/7 (18/32, 12/57, 4/16). Doom II x61 `promo` probe: 3
    regions, 14 materials (dedup), 14 features / 5 emissive (unchanged from
    clean; no new >8% bright residual in that snippet) — promotion is
    video-measured, not template-driven.

- [ ] **X6.5 — Generic seed-driven inferred continuation.** Rewrite
  `inferred_surface_closure_on_plan` to emit shells, apertures, per-support
  materials/lighting and fixture placements strictly from seed invariants
  (`RegionComplexPlan`, contact/motor grammar, measured material p-sets,
  measured emission/light/object distributions, depth-gated sky). Delete the
  `panel_here`/stone-bay template branches; 2D planar, 3D game and film
  captures use the same closure law selected by `CaptureModel`.
  **Identity rule (2026-12-19):** inferred closure consumes the measured
  appearance grammar and carrier shapes of X6.7; stochastic hash grain/lattice
  and generic box shells are fallback only, never the primary wall/floor/door
  appearance. Coherent generic rooms are not a fidelity success.
  - Progress (2026-12-18, first cut): `template_dressing = !measured_node`
    gates fixed columns, ducts, racks, monitor stacks, vents, pipes and
    pilasters off whenever a node carries measured support radiance; measured
    worlds instead emit shell/portals/node materials/forms, measured ceiling
    light fields and seed feature/object carriers (features re-labelled
    `InferredClosure`; extension features enabled for measured worlds).
    Doom II x61 `rad4` clip `out/1374_doom2_x61_seedclosure_6s.mp4` is a clean
    column-free corridor continuation (sheet
    `out/1375_doom2_x61_seedclosure_sheet.png`; Rheo pair/frame review:
    coherent, no holes, floating geometry, z-fighting or ghosting). All 564
    `rheo-dzog` tests and X5 7/7 stay green. Remaining: legacy
    `panel_here`/stone-bay branches still exist for non-radiance seeds, and
    feature-driven bank/stack dressing is skipped on measured nodes; source
    green panel pattern/colour still differs from inferred light-grey tech
    panels (fidelity mismatch named by Rheo).
  - Progress (2026-12-18, seed-feature dressing retained): measured nodes now
    keep seed-feature-driven console banks, monitor stacks/screens, banners and
    floor feature boxes (`emit_console_banks`, `emit_monitor_stacks`,
    `emit_masonry_features`) while template pilasters/columns/ducts/pipes/vents
    stay legacy-only; a measured node with no wall/floor features fabricates no
    template machinery (asserted in
    `measured_node_closure_keeps_seed_feature_driven_dressing`). Doom II
    `spatial` probe shows console banks + monitor screens in the inferred
    continuation with measured spatial forms (sheet
    `out/1377_doom2_x61_spatialform_sheet.png`). Remaining: delete legacy
    `panel_here`/stone-bay branches entirely for non-radiance seeds, plus
    generic vent/lamp placement from measured features.
  - Progress (2026-12-18, template branches deleted): removed fixed
    columns/LEDs, ducts, vents, pipes/struts, pilasters, fallback console
    banks/monitor stacks/banner, stone-bay floor boxes and route column
    detours; unified portal law to post-and-lintel with role-10 reveals and
    unified crown trim. Floor features drive console banks and wall features
    drive banner/emblem dressing for all material forms; no features ⇒ no
    fabricated machinery (`inferred_closure_builds_seed_feature_driven_machinery_forms`,
    `inferred_closure_dressing_uses_seed_materials_and_inferred_provenance`,
    `inferred_wall_lamps_clear_pilasters`, `console_banks_choose_one_per_side_and_clamp_to_room_width`);
    `rheo-dzog` 567/567, `rheo-dzog-render` 283/283, `dzog-seed` 50/50.
    Doom II x61 template-free 6 s observed-start clip `out/1378_doom2_x61_cleanclosure_6s.mp4`
    + sheet `out/1379_doom2_x61_cleanclosure_sheet.png` (180 frames/30 fps,
    settled exposure `0.165`); Rheo f120: coherent olive-green tiled corridor,
    no holes/z-fighting/ghosting/floating geometry; remaining mismatch is
    sparse bare walls vs source panels/light strips. Restored seed-driven
    monitor stacks for form-unmeasured/panel wall features (banner dressing
    for measured door/timber forms): clip
    `out/1380_doom2_x61_seeddressing_6s.mp4` + sheet
    `out/1381_doom2_x61_seeddressing_sheet.png`, settled exposure `0.260`;
    Rheo f120: coherent reception desk/console, wall monitor stack with
    light stripes, ceiling light grid, no holes/z-fighting/ghosting/floating
    geometry (detail richness recovered vs clean clip). Added seed-driven floor
    plinths for non-bank floor features and recessed ceiling feature bezel
    frames (all material forms): clip
    `out/1382_doom2_x61_seeddressing_v2_6s.mp4` + sheet
    `out/1383_doom2_x61_seeddressing_v2_sheet.png`; Rheo f120 coherent
    corridor/reception desk, monitor stack/display unit, ceiling grid frame,
    no defects reported.
- [ ] **X6.6 — Cross-domain fidelity gates.** Re-gate Q2, Wolf3D, Raptor 2D
  and Doom II on `heldout_truth_gate`, `source_fidelity_gate` (target `>=0.85`
  on held-out source statistics, no observed pixels on inferred geometry),
  `x3_stream`, `x4_freeroam`, `x5_biome_place`, plus shuffled-motors/
  flat-heat/single-scale/observed-only controls and Rheo clip review.
  **Promotion rule (2026-12-19):** scalar source fidelity is necessary, not
  sufficient. Promotion also requires the visual identity gate X6.7d
  (region-matched palette/motif/layout evidence, landmark-room coverage and
  blind side-by-side recognizability review); a high score with generic rooms
  is a rejection.
  - Progress (2026-12-18, non-destructive Q2 probe): rebuilt
    `world_build/q2_x6_cur_probe` from `q2_x6_f6w_probe/fixed_base.lvl` with
    current code (`rebuild_world.py --clip`), isolated heldout
    (`heldout_q2_x6_cur_probe.json`, pass=True; Q2 holdout gap `0.17936`,
    controls margins `+0.0134/+0.0438/+0.0457/+0.0924`) and isolated
    source-fidelity probe: Q2 overall **0.7309** vs canonical **0.7368**
    (surface `0.7091` vs `0.7132`, objects `0.7211` vs `0.7361`); detail
    `0.821->0.859`, luma `0.526->0.584`, chroma `0.551->0.558`, coherence
    `0.848->0.884` improved, but `hf 0.404->0.292` and
    `render_density_similarity 0.673->0.613` regressed. Not promoted;
    canonical Q2 artifacts unchanged (`0.7368`, heldout `0.1793`). Doom II
    spatial clip reviewed and recorded (`out/1376`, `out/1377`).
  - Progress (2026-12-18, portal kind law + dimension probe rejected):
    `opening_width_share` derives effective opening width from measured
    aperture when no direct width exists, and `edge_portal_kind`/`portal_build`
    share it. Open-portal classification requires direct measured width/height
    so derived kinds never fabricate full-height openings; direct-gated law
    keeps q2_console seed-control margins green
    (`+0.0146/+0.0267/+0.0275/+0.0877`). Test
    `portal_kind_law_derives_width_from_aperture_without_fabricating_open`
    (`rheo-dzog` 567/567). A proportional one-scale chamber-dimension law was
    probed and reverted: extent_match `0.6336 -> 1.0`, but surface detail/hf
    collapsed (`0.821->0.614`, `0.404->0.079`) and matched control gap rose
    `0.6017 -> 0.6243` (margins `+0.0013/+0.0038/+0.0039` FAIL). Current
    template-free probe `world_build/q2_x6_cur_probe2` (frame dims, safe
    portal kind, template deletion + seed dressing + prior spatial envelope):
    heldout pass=True, Q2 gap `0.17930`, controls margins
    `+0.0234/+0.0350/+0.0357/+0.0966`; source fidelity Q2 **0.7454**
    (level `0.7671`, surface `0.7200`, objects `0.7496`, detail `0.942`,
    `density 0.727`, `hf 0.272`, portal_non_cyclic `0.6923`) vs canonical
    `0.7368` (template-free probe recovered `0.7179 -> 0.7222 -> 0.7454`).
    `architecture_surface_form` now keeps measured orientation/roughness/relief
    floor but uses the descriptor prior for band/edge/contrast and metric
    pitch (direct measured micro stats collapsed detail `0.77 -> 0.66` and
    `hf 0.20 -> 0.17`); test
    `architecture_surface_form_preserves_measured_spatial_form` updated.
    Probe target 0.85 is unmet, so canonical artifacts were not promoted.
    `rebuild_world.py` now inherits the unfolded seed/biome `source_digest`
    into `observed_report.json` before hashing; fresh `q2_x6_cur_probe2`
    rebuild now passes source-fidelity gate **pass=True** (all checks ok,
    Q2 **0.7494**, level `0.7722`, surface `0.7289`, objects `0.7468`,
    heldout gap `0.1793`, controls margins
    `+0.0229/+0.0352/+0.0360/+0.0966`). Height-spread calibration
    (`plan_region_dims`, mean-preserving measured height CV, width/length
    framing untouched) raised `extent_match 0.6336 -> 0.6758` and overall
    `0.7488 -> 0.7494`; test
    `plan_region_dims_calibrates_height_cv_without_moving_framing`;
    rheo-dzog 570/570.
    High-band descriptor profile rebalance (masonry `[.10,.20,.34,.36]`,
    panel `[.08,.16,.36,.40]`) recovered detail `0.942 -> 0.969`, hf
    `0.272 -> 0.279`, density `0.727 -> 0.741`, overall
    `0.7454 -> 0.7488`; renderer/rheo tests 283/568 pass. `surface_form.rs`
    descriptor priors (masonry/panel/screen/vent/machine) now mirror the same
    high-band envelope (test
    `descriptor_priors_share_high_band_architecture_envelope`; rheo-dzog
    569/569). Rejected probes: mild extent law (height CV norm + aspect alpha
    .25) raised extent_match `0.6336 -> 0.7325` but dropped overall
    `0.7454 -> 0.7401`; shader fine octave+tone `0.7446`; albedo saturation
    `0.7455`; ambient/light contrast retune `0.7456`; display toe/contrast
    curve `0.7478`; ssaa1/fps30 `0.7418`; stronger descriptor bands `0.7488`;
    default/trim profile boost `0.7487`; global exposure scale `<=0.7331`;
    per-node measured light emitter scaling `0.7477` (exposure closure
    neutralizes global mean). Doom II blend-envelope visual:
    `out/1384_doom2_x61_blendform_6s.mp4` + sheet
    `out/1385_doom2_x61_blendform_sheet.png`; Rheo f120 coherent
    corridor/counter/pillar/ceiling grid, no critical defects reported.
    Feature-material overflow fallback compares normalized reflectance albedo
    (`candidate_material.albedo`).
  - Progress (2026-12-19, X6.6 measured luminance + grain + square footprint):
    retained the measured-luminance law (exposure target from coverage-weighted
    `BiomeRegionDetail.measured_light[0]` = 20.38 instead of evidence-view median
    46.64; per-region luminance scaling of inferred closure albedo via
    `measured_region_luma_factors`; `architecture_albedo` preserves relative
    reflectance luminance `seed_luma/0.42` and full measured chroma tint) and a
    footprint-faded high-frequency micro grain octave (32/54/78 cycles/pitch,
    0.35/0.40/0.25 weights, contrast amplitude 5.2). With area-preserving
    square-footprint region dims (`width == depth == sqrt(width*length)` from
    the measured square extent aspect), `q2_x6_cur_probe2` re-gated at
    **overall 0.8021** (`level 0.8036`, `surface 0.8696`, `objects 0.7216`;
    detail `0.908`, hf `0.766`, luma `0.950`, `extent_match 0.9371`,
    `render_density_similarity 0.615`), source-fidelity **pass=True**
    (Q2 0.8021, Wolf 0.7174), held-out gap `0.1793`, controls margins
    `+0.0242/+0.0426/+0.0439/+0.0926`; tests: rheo-dzog 576, render 284,
    dzog-seed 50, dzog-play 175/176 (same pre-existing carrier failure), x5
    biome-place gate 7/7. New tests
    `measured_region_luma_factors_follow_weighted_world_light`,
    `architecture_albedo_preserves_measured_relative_luminance_and_chroma`,
    `seed_world_luma_weights_measured_region_detail_light`. Rejected probes:
    luma-only without micro grain (`detail 0.531`, overall `0.7258`),
    square-footprint with old coef (`overall 0.7338`), half aspect blend
    (`extent 0.7865`, `overall 0.7968`), saturation 1.4 (`overall 0.7988`),
    sky-aperture gain 0.5 (`overall 0.7912`), grain frequency/amplitude sweeps
    below retained (e.g. 24/44/68 coef 4.0 surface `0.8600`; 18/34/52 surface
    `0.8531`), and longer 10 s clip test (surface `0.8875` but route slice
    mismatch lowered density to `0.536`).
  - Progress (2026-12-19, X6.6 source-paced route coverage): calibrated
    `SOURCE_WALK_FLOW_GAIN 1.2 -> 1.68` (~5 m/s Q2 pace) so the 6 s showcase
    traverses red/dark/neutral measured regions instead of one warm branch;
    `q2_x6_cur_probe2` re-gated **overall 0.8220** (`level 0.8036`, `surface
    0.9118`, `objects 0.7388`; detail `0.993`, hf `0.881`, luma `0.955`,
    chroma `0.649`, density `0.684`), source-fidelity **pass=True**
    (Q2 0.8220, Wolf 0.7174), held-out gap `0.1793`, controls margins
    `+0.0242/+0.0426/+0.0439/+0.0926`; rheo-dzog 576, render 284, dzog-seed
    50, dzog-play 175/176 (pre-existing carrier failure), x5 7/7. Rejected
    probes: 6 m/s pacing overall `0.8178` (density `0.550`), lookahead clamp
    2.0 at 6 m/s `0.8131`, deepest-first route order `0.7666`, subtree-size
    coverage route order `0.8057` normal / `0.8147` at 5 m/s, and luma-residual
    feature mask (broke door-form test, reverted).
  - Progress (2026-12-19, X6.6 measured node lamp chromaticity): inferred
    closure role-8 luminaires now take the node's most chromatic measured
    support p-set chromaticity at the seed lamp luma
    (`measured_lamp_color`), with test
    `measured_lamp_color_preserves_brightness_and_follows_node_chroma`.
    `q2_x6_cur_probe2` re-gated at **overall 0.8239** (`level 0.8036`,
    `surface 0.9121`, `objects 0.7446`; detail `0.991`, hf `0.907`, luma
    `0.952`, chroma `0.625`, density `0.707`), source-fidelity **pass=True**
    (Q2 0.8239, Wolf 0.7174), held-out gap `0.1793`, controls margins
    `+0.0242/+0.0427/+0.0440/+0.0926`; rheo-dzog 577, render 284, dzog-seed 50,
    dzog-play 175/176 (pre-existing carrier failure), x5 7/7. Rejected
    probes: seed-coolest open-sky aperture light `0.8185` (chroma `0.530`,
    luma `0.915`), ambient/light contrast `1.2/6.0` `0.8211`; subagent
    analyses recorded density floor (`p95` residual below absolute `0.08` in
    dark slices), chroma ceiling (`~0.80` with current route's visited
    regions), and verified sentinel-contact edge artifact for graph `0.9608`.
  - Progress (2026-12-19, X6.6 sky-node overhead feature carriers): measured
    top-band features in open-sky nodes are emitted as carriers at the measured
    overhead height inside the node (parity gate counts support-2 features
    regardless of ceiling); Q2 feature-quad coverage `62/78 -> 78/78` and
    object closure recall `0.959 -> 1.0`. `q2_x6_cur_probe2` re-gated at
    **overall 0.8253** (`level 0.8036`, `surface 0.9078`, `objects 0.7545`;
    detail `0.981`, hf `0.886`, luma `0.956`, chroma `0.630`, density
    `0.706`), source-fidelity **pass=True** (Q2 0.8253, Wolf 0.7174),
    held-out gap `0.1793`, controls margins `+0.0242/+0.0427/+0.0440/+0.0926`;
    rheo-dzog 577, render 284, dzog-seed 50, dzog-play 175/176 (pre-existing
    carrier failure), x5 7/7; Rheo frame review of sky-node fixtures reports
    clean coherence (no floating geometry/holes/z-fighting). Rejected probes:
    grain coefficient `5.8` `0.8213` (hf .968, detail .928, density .678);
    measured-contrast envelope scaling `0.7989` (hf .629); earlier sky-cool /
    ambient-contrast probes. Pruned stale `/tmp/opencode/heldout_*` scratch
    (tmpfs had reached 100%); storage `/mnt/storage/opencode` 7.8G.
  - Probe notes (2026-12-19, X6.6 smoothing-window sweep): segmented
    majority radius 3 remains best (probe `.8366`); radius 2 `.8268`, r4
    `.8161`, r5 `.8221`; bridging smoothing across unknown gaps r3 `.8357`
    (lower density `.689`), r4 `.8114`, r5 `.8214`; island-fill and median
    variants `<= .8297`. Grain spectral redistribution: 24/44/68 cycles/pitch
    at coef 5.2 `.8362` (detail `.891`, hf `.965`, density `.774`), at coef
    4.7 `.8342` (detail `.951`, hf `.860`, density `.782`); retained
    32/54/78 coef 5.2 (`detail .981`, `hf .886`, `density .766`). Further
    gains require measured-contrast/regional light localization or coherent
    fresh-world rebuild, not these sweeps.
  - Progress (2026-12-19, X6.6 chronology persistence refinement): added
    `ObservedWorld::smooth_place_chronology` (gap-safe ±3 majority over valid
    place segments; ties keep current label, refused frames stay unknown) and
    `dzog-gen world smooth <in> <out> --radius N`, with test
    `smooth_place_chronology_keeps_segments_and_ties`. Refined base
    `world_build/q2_x6_f6w_probe/fixed_base_chrono3.lvl` (54 labels changed);
    `q2_x6_cur_probe2` rebuilt coherently from it and re-gated at **overall
    0.8366** (`level 0.8330` chron skill `0.2257`; `surface 0.9078`,
    `objects 0.7578` precision `.1978`, recall `.6835`, closure `1.0`,
    density `0.766`), source-fidelity **pass=True** (Q2 0.8366, Wolf 0.7174),
    held-out gap `0.1793`, controls margins `+0.0242/+0.0427/+0.0440/+
    0.0926`; rheo-dzog 578, render 284, dzog-seed 50, x5 7/7. Remaining gap
    to 0.85 is 0.0134 (chroma/full chroma ceiling ~0.80, density floor
    absolute residual, object precision/recall).
  - Progress (2026-12-19, X6 showcase closure — feature refresh + canonical
    promotion): added `observed_level::refresh_observed_world_features` and
    `dzog-gen world refresh-features <frames-dir> <in> <out> [--per-support N]`
    (re-extract tracked feature p-sets on the retained world's final
    chronology; regions/materials/extents/contacts untouched; dedup .08,
    per-support cap 12, new feature p-sets interned within 256 materials);
    `ObservedWorld::encode` now writes absent contacts as zero-weight self id
    and `decode` restores `u16::MAX` (no phantom 65535 edge); added
    `ObservedWorld::reconcile_feature_chronology` and invoked it from
    `world smooth`. Also fixed zero-owned observed-projection fallback: the
    inferred extension includes seed feature p-sets whenever features exist and
    relabels every extension carrier `InferredClosure`, so observed provenance
    never leaks onto inferred geometry while feature carriers still enter
    support/walk geometry; lowered the support-walk route-fallback threshold
    `0.75 -> 0.40` so valid support paths stay support-backed (x4 walk fixture
    ratio .495 -> support; Q2 route ratio .113 -> fallback). Rebuilt `world_build/q2_x6_refk12` from
    `fixed_base_chrono3_clean.lvl` + refreshed world (79 -> 191 features,
    131 -> 212 materials): canonical Q2 source-fidelity **pass=True**, Q2
    **overall 0.8551** (`level 0.8440`, `surface 0.9238`, `objects 0.7879`;
    detail `0.982`, hf `0.992`, luma `0.946`, chroma `0.614`, density
    `0.747`, precision `0.462`, recall `0.660`, closure `1.0`), Wolf `0.7174`;
    held-out Q2 gap **0.1793** (`<= 0.20`; Wolf `0.5430`, Raptor 2D `0.7045`),
    controls margins `+0.0242/+0.0427/+0.0440/+0.0926`; x3 21/21, x4 12/12
    (walk support authority), x5 7/7; Rheo frame-pair review of refreshed
    feature carriers reports **NONE** critical defects (no holes, z-fighting,
    ghosting, clipping or floating geometry). Promoted canonical artifacts:
    `q2_rtx/gen_1280c/q2rtx_1280.lvl` SHA `909451ff89ec…`, `out/1363_x6_q2_contact_order_6s.mp4`
    SHA `226c4da69e41…` (AV1 yuv420p + AAC-LC, 6 s) and showcase copy
    `out/1388_x6_q2_refreshed_features_6s.mp4`; backups under
    `truth_closure/backup_x6_canonical_before_refresh`. **x6_showcase_gate
    5/5 pass=True**; **X6 showcase closed**. Tests: rheo-dzog 581, render
    284, dzog-seed 50, dzog-play 176. Rejected probes: feature half-extent
    cap `0.32 -> 0.65` (`0.8393`), rare-place-preserving chronology (`0.8363`,
    density/form regression), prune-only unobserved features (`0.8401`),
    neutral sky-aperture illuminant (`0.8342`), sky-aperture gain `0.5/0.25`
    (`0.8399/0.8353`), FXAA off (`0.8402`). X6.2b/X6.4b/X6.4c/X6.5/X6.6 remain
    open for their deeper cross-domain/Doom II scope.
  - Cross-domain progress (2026-12-19, Wolf canonical promotion — density
    precedence + feature budget): diagnosed Wolf blank/frozen calibration:
    the coarse density grid (`[20,18,29]`, voxel `0.238`) shadowed the exact
    architecture carrier while `density_comp.wgsl` painted its constant
    background on every miss, so the lighting probe read `160.51` at every
    exposure. Fix: (1) density grids coarser than the shared support cell
    (`voxel > support_cell * 1.01`) are envelope priors and yield to exact
    architecture; (2) surface-mode density misses fall through to the traced
    scene instead of the constant background; (3) observed-contact extension
    adds its emitted feature count to `diagnostics.feature_quads` (closure
    recall `0.8 -> 1.0`); (4) added
    `ObservedWorld::retain_feature_confidence_share` + `dzog-gen world
    prune-features --keep SHARE` (top confidence fraction, deterministic ties,
    region support refs resynchronised; test
    `retain_feature_confidence_share_keeps_stable_tracks_and_resyncs_refs`).
    Fresh colour-aware Wolf re-observation (10 regions / 34 materials / 170
    features) + top `0.53` confidence budget (90 features) rebuilt as
    `world_build/wolf_x6_tc53`: source fidelity **pass=True**, Wolf **overall
    0.7863** (was canonical `0.7174`; `level 0.7970`, `surface 0.7636`,
    `objects 0.8002`; detail `0.842`, hf `0.474`, chroma `0.715`, luma
    `0.684`, form `.8`, precision `.247`, recall `.822`, density `.795`,
    closure `1.0`), controls margin `+0.0109`; held-out **pass=True** (Q2 gap
    `0.1793`, Wolf `0.5436`, Raptor 2D `0.7045`; seed controls
    `+0.0246/+0.0423/+0.0436/+0.0926`). **Visual promotion rejected:** user
    review of `pair.png` found it not close to Wolfenstein; the probe frames
    read as noisy gray/teal sci-fi concrete with flat mounted panels, route
    covers regions `0,3,5,6,4,9` and misses blue-brick `r1/r2/r7`, material
    albedos are mostly gray/teal (only `r1/r2` blue; `r6/r7` cyan), render
    chroma is 21.5% teal vs 2% source and hf is .474 of source. Canonical Wolf
    artifacts were restored from `truth_closure/backup_wolf_before_ca`
    (bundle old, clip old, source `0.7174`, heldout `0.5430`); probe retained
    only in `world_build/wolf_x6_tc53` as engine-fix/metric reference. Next
    Wolf work must target visual identity (block-texture blue/cyan walls,
    flat gray floor/ceiling, route coverage of blue regions) before
    re-promotion. Doom II seed-control bundles remain to add.
  - Cross-domain progress (2026-12-19, colour-aware wall classification):
    `observed_level::analysis_wall_texture` now measures texture detail per
    RGB channel against each channel's own floored std and lets the most
    textured channel decide (anisotropy from that channel), replacing the
    luma-only measure that discounted blue-channel brick contrast. Test
    `color_aware_wall_texture_classifies_blue_brick_as_textured` pins blue
    brick >= panel threshold and smooth blue panel below it. Fresh scan
    re-observation of Wolf3D (`wolf_1280c` 300 level_frames) yields 10 regions,
    34 materials, 170 features with `wall_forms [0,9,0,0,0,0,9,1,0,0]`
    (old world had `[9,9,9,...]` blue-brick regions classified panel);
    x5 7/7, rheo-dzog 582, dzog-play 176. However the rebuilt Wolf probe
    still collapses to source overall `0.6116` (render frames flat/blank
    ~160–179 luma, lighting calibration probe stuck at `160.51` across
    exposures and settling at floor `0.020`) on both the re-observed bundle
    and the canonical bundle rerun with current code; canonical artifact
    `out/1328` remains the old good clip. Next blocker is that render/
    calibration regression before Wolf can be re-gated or promoted.
  - Cross-domain probe (2026-12-19, Wolf3D/Doom II feature refresh rejected):
    `world refresh-features` on Wolf3D (`wolf_1280c`, 300 level_frames)
    raises feature p-sets `93 -> 242` and materials `157 -> 253` (offline
    source detector precision `.157 -> .417`, recall `.785 -> .802`), but the
    rebuilt probe collapsed: source fidelity **0.6113** (`surface 0.4179`,
    `detail .010`, `hf .047`, `luma .150`; `objects 0.6255`, closure `.8`,
    density `.210`; clip over-exposed/flat), because current seed rebuild from
    the refreshed world changed region-0 plan geometry and ownership
    (`observed_nodes 1 -> 0`) versus the canonical embedded seed. Probe
    rejected; canonical Wolf artifacts unchanged (source fidelity `0.7174`).
    Visual audit of Wolf source vs `out/1328`: source is saturated blue brick
    walls, cyan doors, flat gray floor/ceiling with black sky; render reads
    lavender/white tile and stone arches, and global HF/detail are low
    (`.142/.581`); blue-brick regions `r0..r2` classify as `wall_form=9`
    panel because `analysis_wall_texture` uses Rec.709 luma only (blue-channel
    texture contrast is discounted; luma detail ratios `.083..133 < .18`).
    Next generic cross-domain work: colour-aware texture-detail classification
    and coherent Wolf re-observation preserving real-3D GI closure/palette.
    Doom II clean held-out baseline: fit SSIM `0.9663`, held-out SSIM
    `0.5855`, gap `0.4657` (seed-control manifest lacks Doom II control
    bundles so full held-out gate is red on missing controls); feature refresh
    `14 -> 18` features / `17 -> 23` materials changed gap `0.4657 -> 0.4663`
    (no gain). `world refresh-features` now decodes frames by content
    (`image::load_from_memory`) so mislabeled Doom `work/frames` PNGs load.
  - Progress (2026-12-19, improved structural observer + richer fresh world):
    `observed_level.rs` now builds an 8x8 luminance/edge-magnitude/edge-density
    descriptor with deterministic farthest-first centroid clustering,
    sqrt-frame support floor, overflow folding (no valid-frame truncation),
    gap-safe chronological adjacency, anchor-deduped feature p-sets and a
    per-place 6-material budget (x5 7/7: q2_console 13/3, wolf3d 9/2, raptor
    9/2). Fresh 300-frame `dzog-gen --observe-world` yields 10 balanced regions
    (19-42 frames), 38 materials, 342 features, connected 41-contact graph,
    chronology skill `0.1118` (old `0.0419`); rebuilt probe scores **overall
    0.7839** (level **0.8211** with graph 1.0 / extent 0.9603, surface 0.8280,
    objects 0.6889; precision 0.682, recall 0.401, closure 0.787, density
    0.640). Feature cap/dedup sweeps: cap 6 -> overall 0.7808; cap 24 ->
    0.7874 (precision 0.821, recall 0.352); anchor dedup 0.08 -> 0.7867
    (precision/recall 0.547); fresh-world grain coef 7.0 -> surface 0.8424,
    overall 0.7892. Still below the old-world probe 0.8021 because the fresh
    world lacks luminaire feature slots (closure recall 0.787) and renders
    lower hf/chroma; fresh probe pruned, observer improvements retained.
  - Probe rejected (2026-12-19, fresh observe-world from scan frames):
    `dzog-gen --observe-world` over the 300 `level_frames` (no evidence
    views) now yields 64 regions / 256 materials / 313 features (15 emissive)
    because current place/feature extraction is richer than the old fixed
    13-region/79-feature world. Packed into `fixed_base` and rebuilt
    (`q2_x6_obs_v2_probe`), surface improved (`hf .272->.356`, precision
    `.192->.314`) but level regressed (`graph_jaccard .961->.559`,
    `chronology 0`, extent `.634->.554`) and objects recall/density fell
    (`recall .747->.473`, density `.741->.598`), overall `0.6809` vs
    `0.7488`; probe removed, old fixed observed world retained. Coarser
    `PLACE_STRUCTURE_TOLERANCE` sweep (0.006–0.4) found 0.012 yields 13
    regions/90 materials/90 features, but rebuilt probe scored overall
    `0.6529` (graph jaccard .538, chronology .011, precision .394, recall
    .478); tolerance restored to 0.005. New rich observed world remains
    future work for a coherent world/frame/truth rebuild, not a simple
    section swap.

- [ ] **X6.7 — Visual identity from measured appearance order + observed
  span (2026-12-19 decision, re-grounded in the 2026-12-14 plan and book
  ch. 15).** The Q2 (`0.8551`) and Wolf (`0.7863`) probes pass coherence and
  global-statistics gates yet read as only ~5% familiar to the source games.
  **Original plan alignment:** the 2026-12-14 spirit document already fixed
  the law: exact observed start first (masked source frame at source pose),
  observed pages pinned on observed regions only, then the *same seed
  contact/motor/aperture grammar* unfolded to infinity with the video's own
  materials and light; Workstream 0/C/G2 carries spatial material p-sets,
  FormSpec scales, harmonic appearance bands and the four distinction
  heatmaps (`H_geo/H_mat/H_ap/H_scale`); HUD/viewmodel are observer-attached
  substructures on their own support, never world surfaces. **Theory
  alignment (book ch. 15):** a p-set is a field integrated over an extended
  region (`e_i^p = ∫_{R_i} φ^p dμ`), field and region are dual, contact
  matrix `C_ij` defines explicate locality, and order is the recurrence of
  similar differences/different similarities. Inferred appearance must
  therefore unfold measured *order* over the support region (field basis,
  repeated cell/motif differences, palette field, contact/motor relation),
  not mint generic hash noise from eight scalar moments. X6.2b fixes the
  observed rim only; X6.4b/c add more moments; X6.5 removes templates but
  still invents generic rooms; X6.6 grades statistics. **Falsifier:** any
  promoted clip whose walls/floors/doors/motifs do not read as the source
  game in a blind side-by-side review; any inferred carrier that samples an
  observed page; any promotion from a score alone; any claimed identity
  carried only by scalar moments + procedural hash.
  - [x] **X6.7a — Measured appearance order/field over the support region.**
    *Progress 2026-12-19:* face palette is sampled per contiguous face run
    (area-weighted), with dark mortar separated at the 18% brightness quantile
    and explicit in slot 3; chroma-family gating uses zero-mean chroma so gray
    never enters cyan/blue walls. Order measures aspect, gap-derived joint
    half-width, width variation, course-height variation, block-tone and
    within-block texture contrast; smooth floor/ceiling bands stay flat when
    texture contrast is insufficient (no fake masonry). Inferred synthesis is
    a bonded, staggered ashlar field with separate width/course jitter,
    measured dark mortar, carved edge bevel and band-limited stone texture.
    Adaptive lighting: measured field/texture ratio selects ambient/direct
    contrast (Wolf ratio `0.14` -> flatness 1.0, ambient 1.0, light ~0;
    Q2 observer probe ratio `2.52` -> flatness 0.0, retained 1.5/4.63).
    Wolf adaptive preview luma: gray `.30` vs source `.30`, blue `.14-.16`
    vs source `.15-.20`; flat gray floor/ceiling now measured flat. Landed
    under X6.7h (symbolic motif grid + harmonic basis), X6.7g (organic
    surface/relief), X6.7j (portal/ceiling/exposure closure), X6.7b (feature
    silhouettes), X6.7c (proportions/observed share/salience routes) and X6.7d
    (paired visual identity gate). Remaining: public-scale capture (X6.7i),
    HUD/viewmodel support (X6.7f) and re-promotion (X6.7e). Pinning tests landed: `appearance_order_separates_wolf_blue_wall_door_and_flat_supports`
    and `appearance_order_measures_rusted_panel_rivets_and_orange_trim` separate
    blue-block/cyan-door/flat-supports and rusted-panel/orange-trim orders from
    gray/teal controls; `appearance_order_symbolic_grid_roundtrips_and_keeps_defaults_absent`
    pins invariants/wire round-trip and renderer provenance tests pin ownership.
    Cross-game probes: Q2 (2 grids, `fill .30-.33`), Doom II (3 grids,
    `fill .56-.72`; grid-active alignment polish removes wavy seams), Doom3
    planar fallback (9 regions/31 materials/180 features).
    Extend the material p-set / `SurfaceForm` from scalar moments to preserve
    the measured field order over the support: harmonic appearance bands /
    low-order field basis (`α(h_i, P_i)`), dominant palette clusters with area
    fractions, periodic cell/block pitch, joint/mortar width and colour,
    motif orientation/phase, small occupancy/edge-layout grid and per-cell
    tone distribution. The record stores measured invariants, never a source
    page; inferred carriers synthesize tiles from this order with
    `InferredClosure` provenance and replace hash-grain/lattice as the
    primary periodic-surface pattern. Test pinning: Wolf-like blue field with
    light mortar, cyan doors, flat gray floor/ceiling and black sky separate
    from a generic gray/teal surface; Q2-like dark rusted riveted panel layout
    and orange accents from synthetic patches; field/order round-trip and
    provenance validation.
  - [x] **X6.7b — Measured organic feature/object silhouette + flush
    attachment.** Feature/object p-sets carry a compact measured silhouette/
    occupancy mask, aspect, orientation, support-plane attachment depth and
    bevel/recess/outline cue for doors, lamps, banners, trim, fixtures and
    props. Renderer emits seated, flush or recessed carriers with the measured
    organic outline (rounded/chipped/irregular contours, measured fill and
    bevel) instead of protruding solid rectangles or blank panels; no floating
    panels. Test: attachment depth never exceeds the measured recess/bevel,
    silhouette occupancy matches the measured mask, and wall-mounted carriers
    cannot protrude beyond the declared depth.
    *Progress:* `FeatureSilhouette` on `ObjectDetail`/`BiomeObject` stores
    `mask[8]` row-bit occupancy, occupancy (matches mask popcount/64), aspect,
    orientation, signed `attachment_depth`, bevel/recess allowance `bevel`
    (`>= |attachment_depth|`, <= 0.25 m) and `outline` boundary irregularity,
    with serde-default skip and validation. `observed_level` rasterizes residual
    and mask components into 8x8 masks, aggregates track masks/aspect, derives
    depth/bevel/outline from measured relief/mask, and propagates through
    `SeedBiome::from_observed_world`. `feature_object_quads` emits one front
    quad per occupied mask row-run plus four beveled sides per run, seats the
    carrier on the support plane at signed depth (positive protrusion, negative
    recess, zero flush), clamps wall cap and declared depth/bevel; silhouette-
    free legacy objects keep the 5-quad box. Tests:
    `measured_feature_silhouette_preserves_mask_aspect_and_attachment_bounds`,
    `feature_silhouette_mask_drives_outline_and_bounds_attachment_depth`
    (cell-center occupancy parity, depth/bevel/wall-cap bounds, recessed case),
    `feature_silhouette_roundtrips_and_rejects_invalid_depth_occupancy`.
    Doom II probe: 14/14 features measured silhouettes (`occupancy .33-.97`,
    `aspect .55-2.89`, depth `.013-.028 m`); preview renders; `rheo-dzog` 595
    tests, workspace check and renderer/play targeted tests green.
  - [x] **X6.7c — Measured proportions + observed span + landmark route
    coverage.** Use measured room/corridor extents, portal
    width/height/offset and FormSpec scales for plan dimensions (revisit the
    square-footprint metric compromise where it harms identity); keep the
    exact observed start (X0 gate) and require showcase clips to report the
    observed-vs-inferred frame/surface share; choose routes by measured
    material/contact salience so representative high-chroma/landmark regions
    are visited (Wolf blue-brick `r1/r2/r7`; Q2 red/neutral/dark rooms).
    Selection is a generic salience law, never a game-name branch. Extend the
    observed span via X6.2b + X6.3 so more of the showcase is exact source,
    not inferred.
    *Progress:* `attach_observer_support` measures the floor support patch
    major/minor extent ratio into `ObservedRegion.aspect` (Q2 probe corridor
    aspect 3.5 -> plan 2.5 clamp; Doom II 1.49); `region_dims` preserves area
    while applying measured aspect instead of forcing square footprints;
    `portal_build` uses measured `height_share` for door headroom (clearance
    floor retained). Route salience: `material_chroma_spread` (channel-
    permutation/luma-scale invariant), `region_salience_row` combines measured
    chroma (0.55), landmark/luminaire/feature signal (0.25) and measured
    contrast/radiance/light (0.20); `RouteStop` carries `chroma`, `salience`
    and `landmark`; `route_path_steps_with_salience` orders child branches by
    max subtree salience before contact strength; plan/stops order unchanged.
    Observed span/share: `ObservedShare` reports views, source frames, metric
    observed span, observed/inferred frames share and observed/inferred
    surface carrier triangle share; play manifest emits `observed_share` and
    route summary emits distinct visited stops/regions, landmark regions
    visited/total/coverage and visited salience share. Tests:
    `route_salience_prefers_high_chroma_and_landmark_regions`,
    `region_dims_use_measured_footprint_aspect_preserving_area`,
    `portal_height_share_sets_measured_door_headroom`,
    `observer_depth_pose_views_lift_metric_support_planes_and_levels` aspect
    assertion, `observed_share_summary_reports_fractions_and_zero_denominators`.
    Q2 preview/playback manifests: 16 views / 16 source frames,
    `observed_span_m 2.155`; preview `observed_frame_share 0.0` (6 inferred
    frames), `observed_surface_share .997` (462596 observed / 1288 inferred
    carrier triangles); observed evidence playback `observed_frame_share 1.0`
    (2/2 frames), `observed_surface_share .991` (464156 / 4024). Route 13
    stops, 11 landmarks, 4 distinct visited regions, landmark coverage
    `.364`, visited salience share `.387`; `rheo-dzog` 598 tests, workspace
    check, renderer/play targeted tests green.
  - [x] **X6.7d — Visual identity gate.** Add a gate that produces matched
    source/render side-by-side sheets per region and measures exact
    observed-start error (X0 floor), observed-vs-inferred share,
    region-matched palette/field layout, structured tile/motif occupancy and
    edge-layout similarity, organic contour/bevel parity, contact/motor
    relation parity and landmark/high-chroma coverage, plus an advisory blind
    recognizability verdict (Rheo `inspect_media` + human review). Controls:
    frame-shuffled, single-region, generic closure, rectangular-grid-only and
    other-game renders must fail. Promotion requires this gate alongside
    `source_fidelity_gate`, which stays a necessary statistical check.
    *Progress:* `scripts/x6_visual_identity_gate.py` (schema
    `rheo-x6-visual-identity-gate/1`) consumes canonical
    `source_fidelity.json`, `observed_start.json`, fresh play manifests
    (`ObservedShare` + route landmark coverage) and region source/render
    frames; emits per-region side-by-side sheets + contact sheets under
    `/mnt/storage/opencode/x6_identity`, computes exact start floor/closure
    gap, observed frame/surface shares/page leak, 6x6x6 palette+4x4 field,
    8x8 edge occupancy + orientation + layout, organic contour/bevel,
    contact/motor components and landmark/high-chroma mix. Frozen weights/
    floors and five controls (frame-shuffled, single-region, generic closure,
    rectangular-grid-only, other-game) run through the same scorer; controls
    all fail (Q2 margins `.042/.298/.131/.018`, Wolf `.006/.103/.043/.101`
    with pairing-axis drops) and `--self-test` passes 11/11 semantic/control
    checks (analytic masked MAE, palette/field, motif/edge, organic/rect
    control, generic closure, determinism).
    Current report `/mnt/storage/opencode/truth_closure/x6_visual_identity.json`
    `pass=False` (24/27 checks): Q2 8 regions sheets visual `.550` (palette
    `.553<.58`, motif `.391<.42`), Wolf 4 regions visual `.462` (palette
    `.310<.58`); contact/motor `.938/.890`, landmark/chroma `.542/.459`,
    observed shares and page leak 0 pass. Advisory review JSON
    `/mnt/storage/opencode/truth_closure/x6_visual_identity_review.json`
    records Rheo `inspect_media` blind verdict “not same visual world”;
    human verdict null. Gate registered as `X6.7d.visual_identity` (verdict
    `fail`); `gates.py --check` has only pre-existing X3/X4/X5 artifact digest
    drift, new record schema valid. `source_fidelity_gate` remains required
    alongside.
  - [ ] **X6.7e — Re-gate and re-promote.** Rebuild Q2, Wolf3D, Raptor and
    Doom II with field/order + silhouette carriers, inspect pairs, and require
    the visual identity gate, source/held-out/controls and x3/x4/x5 all green
    before promoting any new canonical clip. Start with Wolf: blue block
    walls, cyan doors, gray floor/ceiling, black sky, real-3D GI closure and
    visited blue regions visible in the clip.
    *Progress 2026-12-19:* Closed-interior sky is now gated on measured
    area-weighted `BiomeRegionDetail.sky_openness` (zero-radiance boundary;
    fresh Q2/Wolf scan worlds measure 0.000, removing invented daylight
    desaturation); ambient fill is neutral; accent wall p-set selection now
    uses chromaticity separation so cyan door/trim survives beside blue
    walls; measured motif synthesis narrows joints and adds a signed bevel rim.
    Fresh 10-region scan probe (`wolf_x67e_final` / `q2_x67e_final`,
    isolated `RHEO_SCRATCH`, rebuilt clips): Q2 overall `.7811` surface
    `.8042`, identity palette `.581`/motif `.459`/organic `.734`/landmark
    `.735` (all axes pass); Wolf overall `.8017` surface `.8237`, identity
    palette `.638`/motif `.479`/organic `.763`/landmark `.519` (all axes
    pass). `x6_visual_identity_gate.py` on the probes: **27/27 checks pass**
    (`/mnt/storage/opencode/truth_closure/x6_visual_identity_x67e_final.json`),
    all five identity controls fail by margin. Drive fixes: smooth panel path
    gated on low measured palette chromaticity with observed-scale edge gate;
    planar masonry footprint scale `4.5` plus matching route pace gauge;
    door-form walls get full-height accent leaves with no synthesized console
    dressing and off-center approach framing; crown trim uses wall stock.
    Probe source-fidelity controls still fail frame-shuffle margins (Q2
    `.0078`, Wolf `-.0004` vs `.01`) and held-out binds canonical old bundles,
    so canonical promotion + held-out/start/x3/x4/x5 refresh remains blocked.
    Direct wall comparison
    (`/mnt/storage/opencode/x6_identity/wall_compare`): gray stone render
    improved to thin dark mortar and top-left bevel rim, but fixed brick rows
    stayed too geometric vs organic Wolf3D blocks (some tall, some small).
    Replaced the ashlar fallback with a generic measured motif partition:
    binary space subdivision driven by measured aspect and size variation
    (cells range from small units to tall/wide spans; no fixed brick
    rows/courses), measured joints/organic corner chips/bevel, and rectified
    8x8 grid/harmonic modulation when pose/depth exists; default
    `style.cell_scale` calibrated to 2.0. Measured accent p-set now also emits
    wall accent panels clear of portals and crown trim keeps accent without
    neutral wash. **Doom II stress probe** (`doom2_x67e`, 3 regions / 10
    materials / 14 features from 20 evidence views; pair sheet
    `/mnt/storage/opencode/x6_identity/doom2_compare/paired_sheet.png` and
    sheet under `/tmp/opencode/doom2_bspprev/`): source is a green riveted
    metal corridor with ceiling light grid and floor tiles; rectified grids
    measured only `confidence .15-.48` (low) and sampling them spatially
    produced a blocky checkerboard, while the ungridded motif partition
    produced a busy concrete-tile mosaic instead of smooth panels. Added
    measured flat-tone gate (`order_smooth` from order block-tone spread):
    smooth supports fade the discrete motif partition out and use the weighted
    measured palette/field as a tint over form-band plate seams/rivets/grain.
    Doom II preview now reads as green paneled metal (`/mnt/storage/opencode/
    x6_identity/doom2_compare/smooth_panel_compare.png`; Rheo advisory:
    “modern smooth-shaded reconstruction of the same space”); remaining
    mismatch is corridor perspective/lighting and sparse seam/rivet scale.
    Current quant metrics Q2/Wolf probe: palette `.581/.638`, motif
    `.459/.479`, organic `.734/.763`, landmark `.735/.519`. Tests:
    `rheo-dzog` lib 599;
    `dzog-play` lib 180; renderer surface_form 20; `x6_visual_identity_gate`
    27/27 pass; source-fidelity render checks pass except probe controls and
    old-bound held-out.
    *Promotion 2026-12-19:* `world smooth` now uses median-anchored two-pass
    consensus smoothing (`smooth_place_chronology_anchored`) preserving each
    region's representative median frame and unknowns. Rebuilt Q2/Wolf probes
    (`q2_x67e_smooth2`, `wolf_x67e_smooth2`): Q2 overall `.7989` (level
    `.8672`, surface `.7942`, objects `.7246`; chronology skill `.4013`),
    Wolf overall `.8326` (level `.8509`, surface `.8237`, objects `.8219`;
    skill `.4694`); identity unchanged (27/27, palette `.581/.638`, motif
    `.459/.479`, organic `.734/.763`); controls margins `.0227/.0343`.
    Promoted canonical bundles `q2rtx_1280.lvl` SHA `a12773e8d4fd…`,
    `wolf3d_1280.lvl` SHA `86d675c1de5e…`, clips
    `out/1391_q2_x67e_identity_6s.mp4`, `out/1392_wolf_x67e_identity_6s.mp4`
    (backup `truth_closure/backup_x6_canonical_before_x67e_promo`). Fresh
    canonical source-fidelity **pass=True** (`/mnt/storage/opencode/
    source_fidelity/source_fidelity.json`), held-out **pass=True** (gaps
    `.1793/.5425/.7033`, seed margins `.0162/.0307/.0320/.0976`),
    observed-start **pass=True** on new canonical Q2 (projection MAE `6.369`
    vs closure `28.472`), x6 identity **27/27 pass=True**
    (`truth_closure/x6_visual_identity.json`), x5 **7/7** on promoted clips.
    Note X6 showcase scalar target `>= .85` regressed on Q2 (old canonical
    `.8551` -> `.7989`); X6.6 cross-domain fidelity remains open.
    Footprint gating keeps metric captures unscaled (mixed metric/planar
    worlds like legacy `q2_console` stay gauge-free) while planar masonry
    uses its wall-height footprint; X3 re-gated **21/21 pass=True**
    (`shuffled_motors` divergence `.0153 >= .01`). Rejected Q2 planar
    footprint scales: `3.0` (X4 boundary luma `3.41`, walk route-fallback;
    identity rectangular-control margin `.009 < .01`), `4.0` (source
    overall `.7888`), `4.5` (X4 passed 12/12 but source controls margin
    `.0083 < .01`, overall `.7879`); canonical Q2 stays gauge-free.
    Rejected Q2 fidelity probes (2026-12-19): field-atlas tile `128 -> 256`
    (source `.7990`, hf `.417` unchanged, identity `.598` unchanged — page
    resolution is not the smoothness bottleneck); measured-shading flatness
    from field CV instead of field/texture ratio (Q2 flatness `.98 -> .30`;
    source `.7948`, palette `.561` fails `.58`, objects `.715`). Canonical Q2
    remains `.798866`; cross-domain `.85` recovery still needs a deeper
    material/lighting fix. Fresh Q2 deficit diagnosis: surface `.7942`
    (`hf .417`: render band `[.883,.112,.005]` vs source
    `[.829,.159,.012]`; render coherence `.651` vs source `.542`), objects
    `.7246` with `closure_recall .8` because fresh world has zero luminaire
    features (three emissive support-1 features at `.18` fail the `.25` rule;
    all 55 support-2 features measure emission `0`; old world had two
    support-2 `.18` luminaires). Identity 27/27 and source controls stay green.
    Emission source is `finalize_world_track`/`finalize_mask_process`
    `((mean_luma - 0.55) * 3.0).clamp(0, FEATURE_EMISSION_MAX)`; fresh
    support-2 residual components all fall below the `0.61` luma needed for
    the `.1` support-2 luminaire rule. **Luminaire recovery probe**
    (`q2_x67e_lum4`): feature emission cue remapped to
    `((mean_luma - 0.50) * 3).clamp(0, 0.30)` so the three measured region-2
    bright fixtures reach `0.30 > 0.25`, while closure flux saturates at the
    calibrated `0.18` cue (`OBSERVED_LUMINAIRE_EMISSION_CUE_MAX`) so lighting
    exposure stays stable. Result: Q2 overall `.8153` (+`.0164`), objects
    `.7833` with `closure_recall 1.0`, surface `.7908`, identity palette
    `.589`/motif `.435`/organic `.730` (all floors and five controls pass;
    source controls margin `.0234`). Still below `.85`; remaining gap is
    fresh surface fine-band/coherence fidelity (`.415` hf, `.886`
    coherence). Tests: observed_level 42 + new emission test, unfoldment 94.
    Probe not yet promoted to canonical pending surface recovery.
    Surface probes rejected: `OBSERVED_DETAIL_GAIN` `0.8 -> 1.8/4.0` and
    shader detail_only contrast stretch changed render bands by <=`.001`
    (surface `.7908/.7905`, hf `.415`), and forcing observed architecture page
    support produced zero frame diff — the fresh clip's low fine-band energy
    is dominated by the shared DMESH4 observed vertex-colour mesh / holon
    shading path, not field-atlas page sampling. Direct lighting probe
    (`RHEO_FIT_AMBIENT_CONTRAST=1.5 RHEO_FIT_LIGHT_CONTRAST=4.63`) dropped
    source to `.8084` (surface `.7769`, palette `.554`), so the flat-shading
    classification is not the fine-band lever.
    X4 boundary sweep now
    follows the certified route progression axis (toward route centroid from
    `diagnostics.json`) rather than assuming observed-start yaw equals the
    world axis; re-gated on promoted Q2 canonical **12/12 pass=True**
    (boundary luma `32.29..5.27`, walk support authority, handoff binary).
    Multi-game identity audit (`scripts/x6_identity_multigame_audit.py`,
    report `truth_closure/x6_identity_multigame.json`) on Q2/Wolf3D/Doom II/
    Raptor 2D: matched visual `.598/.597/.541/.436` vs worst cross-game source
    `.393/.413/.428/.272` (margins `.205/.184/.112/.164`); Doom II/Raptor fail
    palette floors (`.555/.291`). Critical axis result: palette separates
    strongly (`.31/.33` Q2/Wolf margins), organic/motif weakly (`.056/.037`,
    `.009/.030`), and raw chroma reverses on Wolf/Raptor (`-.012/-.125`);
    composite/cross-game controls are the evidence, not per-axis floors.
    X3/X4 fixtures still reference legacy `q2_console`/window limits; rebinding
    or extending them for the new Q2 canonical remains open under X6.6.
  - [x] **X6.7f — Observer-attached HUD/viewmodel support (original plan
    Workstream 0).** Render measured viewport HUD/crosshair/status bars and
    the held weapon/pistol as camera-local observer substructures with their
    own support, motors, appearance pages and provenance, composed over the
    world without `if HUD` / `if weapon` renderer branches. Never bake them
    into world seed geometry, pages, contacts or GI. This restores a major
    source-recognition cue without violating world/observer separation;
    tests pin zero world-seed/page/GI leakage and counterfactual HUD/viewmodel
    hide/show parity.
    *Progress (2026-12-19):* measured OBSV observer-face pixels (alpha < 128:
    HUD/status/crosshair/held viewmodel) stay screen-fixed over both observed
    and inferred carriers, composed after world exposure/afterglow; they never
    enter seed geometry, pages, contacts or GI. `observer_face_overlay_enabled`
    and `composite_observer_face` pass Rheo exact check; test
    `observer_face_overlay_is_isolated_and_has_hide_show_parity` pins world-pixel
    preservation, read-only source appearance and hide/show enablement. Raptor
    inferred-frame overlay-vs-hide counterfactual delta mean 6.78 / max 229,
    changed pixels .1195 (matching the measured observer mask), identical seed
    and world digests. Existing observer attachments/support/motors/pages and
    process `observer_attached` layers remain the provenance channel.
  - [x] **X6.7g — Organic surface geometry and relief (no clean angular
    lattice).** Measure mortar-gap/edge irregularity per material order
    (`texture[3]`), then synthesize organically: coherent domain warp bends
    courses and block boundaries, measured organic strength rounds/chips
    block corners and cuts non-rectangular face occupancy, and organic micro-
    relief displaces normals/height; `style.organic_scale` controls it
    (zero = rectangular control). The record stores invariants only (never a
    source page). Tests pin clean-grid vs ragged-mask organic metric and the
    compiled organic control; feature/object organic silhouettes live in
    X6.7b. Same law for 2D/3D stone/metal/wood.
    *Progress:* `appearance_order_measures_organic_gap_irregularity_over_clean_grid`
    (clean `<0.2`, ragged `> clean+0.15`), renderer
    `measured_order_organic_scale_round_trips_and_zero_is_rectangular_control`;
    Wolf preview shows hand-hewn wavy mortar/chipped stone borders with
    organic values `0.45-0.72`; shader parse/layout tests green.
  - [x] **X6.7h — Symbolic motif layout: harmonic bands + occupancy/edge
    grid.** For each material p-set recover the repeating motif in a rectified
    support frame where pose/depth exists (periodic statistics fallback
    otherwise): low-order harmonic field basis, phase/orientation and a
    compact 8x8/16x16 symbolic occupancy/edge/tone grid separating mortar,
    faces and voids. Store only symbolic classes/order, never source pixels;
    synthesize source-like tile layouts (blue block courses, riveted panels,
    doors/trim motifs) from grid + palette + relief.
    *Progress:* `AppearanceOrder` adds `harmonics[8]` (phase u/v, dominant
    gradient orientation cos/sin2θ, u/v/diagonal/fine amplitudes),
    `grid[8][8]` packed cell bytes (bits 6..7 class void/mortar/face/edge,
    bits 0..3 tone, reserved bits zero) and `grid_meta[4]` (fill, confidence,
    tone contrast, orientation strength), all serde-default/skip-identity.
    `attach_observer_support` retains rectified `(p, rgb)` support samples;
    `measure_rectified_motif_order` rasterizes the fitted plane tangent frame
    into the grid, classifies dark mortar/high-gradient edge/face/void cells,
    and computes harmonic phases/amplitudes + structure-tensor orientation.
    Planar captures keep zero grid (periodic statistics fallback); flat
    single-cluster orders still clear via `flatten_order`. Renderer packs grid
    as 16 u32 words, harmonics 2 vec4, meta vec4 (SurfaceForm row 320 -> 432
    bytes) and `architecture_form_key` includes order bits. WGSL
    `measured_grid_active/cell_byte/harmonic` sample the symbolic grid over
    block coordinates with measured phase/orientation, driving palette pick,
    mortar/void/edge joints/tone, relief and harmonic modulation with no role
    branches; observed pages remain provenance-gated so observed geometry uses
    its page path and inferred carriers synthesize the order. Tests:
    `rectified_observer_support_measures_symbolic_motif_grid`,
    `appearance_order_symbolic_grid_roundtrips_and_keeps_defaults_absent`,
    `measured_motif_grid_and_harmonics_pack_validate_and_drive_shader`,
    layout offsets/span 432 and shader parse/projection tests. Q2 observer
    probe measured 2 rectified grids (`fill .30-.33`, `contrast 1.0`);
    Q2 preview with grid overlay matches old observed-page preview exactly
    (`mean_abs 0.0`, provenance gate intact) and Rheo image review confirms
    coherent block/mortar tile layouts. Cross-game polish: Doom II probe
    measures 3 grids (`fill .56-.72`, `contrast .44-.78`); when grid is active
    WGSL suppresses synthetic organic warp (30%), running-bond stagger (10%)
    and width/row jitter (35%). Preview shows straight aligned panel courses
    (Rheo review: prior wavy/non-uniform block defects removed), while planar
    Wolf/Doom3 orders keep the ashlar/organic fallback.
  - [ ] **X6.7i — Public-scale surface/biome capture throughput.** Make
    dzog-gen observe and reproduce thousands of surfaces and many world biomes
    across videos with bounded per-surface order records, streaming atlas
    packing, parallel extraction and deterministic round-trip. Add corpus
    benchmarks (Wolf/Q2/Doom/Raptor/film): observed surfaces/materials, order
    memory footprint, generation time, free-roam walkability and identity
    checks; no game-name branches or template rooms.
  - [x] **X6.7j — Portal, ceiling and exposure closure.** Close bright blank
    portals, overexposed ceiling/sky apertures and white/default feature
    panels: measure and occlude apertures from observed geometry/depth, carry
    portal/ceiling/sky radiance through the one field lighting, calibrate
    per-route/source-room luma distributions, and ensure every carrier uses
    measured colour/silhouette/material order (no default white fallbacks).
    *Progress:* planar fallback no longer reuses top-band `ceiling_openness`
    as portal `open_sky_share`/`sky_openness`; depth-gated observer support
    measures unbounded overhead sky and updates contact sky shares; region
    complexes keep observed ceilings unless measured `sky_openness >= 0.5`;
    inferred side-wall luminaires are open/unroofed fallback only (roofed
    nodes use observed or ceiling fixtures); role-8 luminaire descriptor uses
    a dark emitter body + lamp closure independent of material form; sky miss
    exposure clamps at unit. Tests: planar portal/sky zero assertions,
    ceiling-band heuristic override control, roofed ceiling-fixture law,
    door-form lamp closure, sky clamp source pin. Wolf preview: no white
    blank portals/ceiling gaps/wall panels; Rheo image review confirms none
    remain.

**Do-not drift (hard falsifiers from the 2026-12-14 plan):** raw splats/depth
warp/view-dependent fragments as the world; observed pages/radiance on
inferred geometry; hand-authored/template room grammar or Minecraft grid;
fixed Q2/style constants or palette-hue roles; second support/transport path;
skipping the observed start gate to chase a pretty infinite clip.

**Efficiency/reuse.** X0 starts from existing `scripts/heldout_truth_gate.py`,
`source_fidelity_gate.py`, `observed_projection_gate`, `observed_contact_gate`
and the canonical Q2 bundle/work dirs. Keep heavy artifacts under
`/mnt/storage/opencode`, probes under `/tmp/opencode`; warm tests and review
media with Rheo.

## Mission

Close the measured source-fidelity gap in **surface details, materials, objects
and level structure** while collapsing the remaining parallel internal paths
into one lawful pipeline:

> **One undivided pre-space, one generative pair, many lawful projections.**
> One frame, one Field–Region Complex, one active set, one provenance channel,
> one clock.

The engine already has the right contracts: one observed-world record, a pure
closure planner, one Holon support, a deterministic rebuild chain. What remains
is that the record is still mostly 2D colour clustering, the closure is still a
linear chamber kit, materials are still role-branched procedural shaders, and
objects/actors still live outside the world record. This plan integrates those
systems rather than adding another layer onto them.

### Theory grounding (book → engine law)

- **Implicate/explicate order, holomovement.** One world record is enfolded
  from the whole source process; geometry, material, objects and level are
  lawful projections of it. Detail is recovered by **unfold → compare against
  observation → re-enfold residual** (analysis-by-synthesis), not by painted
  presets.
- **Form, not magnitude.** Material and level laws take their parameters from
  measured *form* (spatial structure, proportions, contact order, orientation,
  scale, topology), not from brightness/tint scaling or palette categories.
- **Process before objects.** An object/feature is a stable local p-set pattern
  supported by the world (or attached to the observer), with provenance and a
  temporal mode; it is not a primitive type branch. Fission/fusion and
  appearance/disappearance are recorded as uncertainty.
- **Field–region duality and the contact matrix.** Surface appearance and level
  geometry are two faces of the same p-set/contact complex. Locality is a
  *sparsity property* of the contact matrix, not an assumption; branches, loops,
  level changes and open-sky relations are ordinary contact relations that must
  not be forced into a corridor chain. Repeated motifs (orders of similar
  differences) become structure only where they make contact.
- **Wholeness is prior to parts.** A material p-set is radiance *and* form
  together; a level is its contact complex, not a catalog of room templates.

## Current diagnosis (measured 2026-12-17, commit `2f3766b3`)

**Visual audit (Rheo `inspect_media`, advisory local model; `reaper`
unavailable).** Paired source/render frames at 2.5 s confirm the measured gap
qualitatively:
- **Q2 pair:** source is a dark gritty industrial corridor — rusted riveted
  metal walls, orange-tinted vents/grating, high-contrast directional shadow,
  weapon/crosshair/HUD. Render is a clean, brighter olive/tan panel room with
  a dark brick wall not in the source, flatter uniform light, a domestic/office
  layout, and no weathered high-frequency detail or observer-attached weapon/HUD.
- **Wolf pair:** source has saturated blue block-stone walls, a cyan/teal door
  with keypad, green pendant lamp, grey floor, pistol and HUD bar. Render is a
  smooth teal-grey tiled corridor with a generic arch/doorway, flat blue banner
  panel and white floor; material, palette, doors/lamp and room structure do not
  match.
Treat the model read as advisory evidence only; the F0 gate supplies the
attested measurement.

1. **Observation is still 2D theme clustering, not one world on one support.**
   `observed_level.rs` clusters sampled frames by four-band 64-bin lifted colour
   histograms and derives extents/openness/portals from wall-band coverage.
   Q2: 215/300 valid frames → 14 regions / 136 observed materials / 80 features
   (world digest `f923b626…`); Wolf: 286/300 → 15 / 145 / 85 (`a74a4c26…`).
   Production still runs a separate ~1 fps, ≤320 px RGB scan (`work/level_frames`)
   disjoint from the 6 fps observer/evidence pass (`work/frames`, depth, masks),
   so regions/features are not aligned to poses, depth or actor layers. The
   separate `ObserverRecord` (poses, masks/layers, tracks), `capture` PGA
   assessment, robust plane/contact extractors and wholeness channels are not
   the source of region geometry, contacts or objects. `append_observed_world`
   appends materials without remapping atoms, so `SeedBiome::from_implicate`
   plane families mostly fall back; `wholeness` channels receive only material/
   region/edge counts. `project_room_set()` drops openness, ceiling openness,
   portal width, aspect, confidence, support counts, contact weights, light and
   non-wall forms; `observed/rooms` is still packed/read as a fallback and
   `lawful_projection_gate.py` still locks the legacy schema.
2. **Closure is still a linear room kit.** `chamber_plan` lays one-dimensional
   cells along one axis; portal kind is `k.rem_euclid(3)`, annexes/variants are
   hash thresholds, `ChamberStyle::{Panel,Stone}` branches on material form,
   and all chambers share one floor/ceiling frame. `ceiling_openness`,
   `portal_width`, `light` and `contact_weights` are discarded or unused; sky is
   guessed from the brightest material. The route visits 8 chambers across 7/14
   (Q2) and 7/15 (Wolf) regions; `closure_report`/`route_report` recompute the
   plan separately, and play uses the route mainly for tracing/fallback spine.
   Source-region sheets show sky, courtyards, corridors, doors, varied machinery
   and spaces; closed-chamber sheets show eight schematic boxes.
3. **Materials are split, role-branched and lossy.** Four-band colour histograms
   capture tint, not spatial structure. Observer roughness is fixed `0.75` and
   form is inferred only for the wall role (accent/floor/ceiling stay 0). The
   field-texture baker writes five fixed 128×128 luma swatches whose atlas
   origin collides with observed material tiles 0–4; shader sampling reaches
   only wall role 10 and a synth swatch. `SeedMaterial` / `ObservedMaterial` /
   `ArchQuad.form` / `ARCH_FORM_*` constants / WGSL role 1–17 and descriptor
   34–44 chains overlap. `surface_split_mode`, `q2_role_reflectance`,
   `appearance_albedo`, `synth_material_color`, `material_micro` and
   `holon_field_material` form multiple appearance laws; Q2 role priors, floor/
   ceiling gains and a green-marble branch hardcode form. `reproject_gate.py`
   shows source high-pass carries through recorded views (SSIM 0.7001 vs
   styled 0.6517), but that path is offline, not live architecture/wall shading.
4. **Objects and temporal processes are absent from the world record.**
   `ObservedFeature` is a normalized 2D anchor/half-extent from at most two
   colour-bin peaks per support (`FEATURE_MAX_PER_SUPPORT = 2`), stamped
   `inferred_closure(0)` even from observation; closure maps every feature to
   shallow relief boxes, banners, screens or lamp housings and re-labels emitted
   quads inferred; `play.rs` drops observed non-emissive decal features
   (`role == 6 && ARCH_FORM_DECAL`) from the rendered carrier. Observer actor
   masks are used only to exclude pixels from depth/frames. HUD/viewmodel,
   interactables, capsules, style billboards and `ActorJson`/`BodyTrack` bodies
   follow separate paths. Source crates, consoles, doors, switches, lamps,
   banners, furniture, machinery and enemies have no faithful p-set support,
   geometry or temporal mode.
5. **The one-support claim is still split by carrier, runtime and diagnostics.**
   Observed mesh/DMESH, density DDENS, witness depth, Holon DDA, exact
   architecture triangles and synth panels/capsules/spheres coexist with
   `RHEO_*` toggles; `play.rs` mesh loaders leave textures/material maps/
   synthetic data empty. Headless `play.rs` and interactive `play_window.rs` assemble different
   scene carriers (window lacks architecture stream, field texture, route and
   observed-depth setup). Navigation support has multiple builders (`NavField`,
   `FieldSupport`, `scene_support`, `build_support_for_bundle`, Holon/observed
   support helpers). ~218 unique `RHEO_*`/`DZOG_*` switches and partial config
   types (`RoomOptions`, `ArchFit`, `SceneOptionsJson`) have inconsistent
   precedence; WGSL constants/camera layout are hand-mirrored from Rust. The
   closure projects quads separately from the support compiler and loses fields
   in `ChamberSpec::as_room()`. Legacy `plan_corridor`/`plan_masonry` remain
   `cfg(test)` fixtures only.
6. **Fidelity is not measured.** Existing gates certify observer/world
   consistency, diversity, provenance and closure digests — not proximity to
   the source's surfaces, materials, objects or topology; `docs/gates.json` is
   stale and canonical artifact hashes shifted several times on 2026-12-17.
   Contact sheets are qualitative. Clips `out/1325_q2_holon_free_6s.mp4`
   (`3b3b2de2163e…`) and `out/1326_wolf3d_holon_free_6s.mp4`
   (`beb8234d5aba…`) still read as dark generic panel/stone boxes and pale
   generic blocks beside the source's detailed riveted metal, stone, doors,
   lamps, courtyard and machinery.

## Non-negotiable laws

- **One record.** Observer → seed → biome → unfoldment → route/play → reports
  read one versioned world record; legacy records are projections/tests only.
- **No branches on game/video/capture kind.** Observability (PGA capture
  subspace, depth/pose/plane evidence) decides what is measured vs inferred;
  one path handles 2D, 2.5D, raycast, isometric and 3D.
- **No palette-hue semantics, magic style thresholds, hash-picked kits, or
  hand-authored room/template grammar on the production path.** Priors must be
  named, seed-derived where measured, and labelled where unmeasured.
- **Observed never upgrades; inference is labelled.** Observed radiance/pages
  only on observed geometry; inferred surfaces get de-lit statistical form and
  albedo, never observed radiance copied; actors/HUD/viewmodel never enter
  world seed/pages/GI/features.
- **Form, not magnitude.** Surface/level/object parameters come from measured
  spatial form, proportions and contacts; no brightness-scaled pseudo-detail.
- **One support, one material law, one clock, one provenance channel.**
- **Every slice** lands code + focused tests + a structured gate/report +
  whitepaper law update; existing gates stay green; heavy artifacts under
  `/mnt/storage/opencode` (< 10 GB); `/tmp/opencode` throwaway only.


> **F0–F6 closed:** the complete F0–F6 plan and evidence are archived in
> [`docs/tasks-archive-2026-12-19.md`](docs/tasks-archive-2026-12-19.md).

## Truth closure plan G0–G9 (compatibility evidence under HV2)

> Under HV2, G5/G6/G8 remain hygiene; G8 is expanded by the executable
> `holomovement_conformance_gate` (HM1–HM4); G9 archives HV artifacts; G3
> requires observed counterfactual data acquired/validated in HM7.

> Two dual faces of one circuit: **observed → seed → complex → frame →
> observed**. G-A makes the field truthful to observation (epistemic truth:
> held-out evidence and interventions); G-B makes the renderer truthful to the
> field (ontological truth: deletion of every hidden second path). The work
> closes the distance between claim and measurement; no feature is added to
> make a gate pass.

### G-A — Inverse world-model: held-out views, residual, interventions

- [ ] **G3 — Intervention-faithful predictions.** Extend the same acceptance
  criterion from appearance to interventions: the world must predict held-out
  outcomes when a lamp moves, a door opens, or cloth tears (using the one
  complex, active set and clock). Score predicted vs observed change and
  reject a world that only renders a picture.
  **Falsifier:** the world cannot answer an intervention, returns an
  intervention-independent image, or mutates a separate presentation/layer
  rather than the one field.
  - Progress (2026-12-17): `scripts/intervention_gate.py` landed with
    `--self-test`; lamps on the digest-bound held-out evidence pose through
    the one `RHEO_SPAWN_LIGHT` field path (no overlay/density bypass):
    predicted delta Q2 mean_abs `5.16` / changed `134,084 px`, Wolf
    `26.32` / `142,789`, 2D `5.92` / `102,279`; repeat bit-exact; zero-
    intensity control delta `0.0000` (margins `5.16`/`26.32`/`5.92`); same
    bundle/clock/presentation world digest and only `control.spawn_light`
    differs in config. Artifact `/mnt/storage/opencode/truth_closure/interventions.json`.
    Honest open: canonical capture has no paired observed counterfactual
    frames and canonical bundles carry no doors/cloth records, so
    predicted-vs-observed, door and cloth arms remain unavailable and the
    gate reports `verdict=predicted_only`, `pass=false` (G3 stays unchecked).
  - Free roam makes interventions falsifiable: open a door, move the sun/lamp,
    tear cloth; compare predicted consequences with observed outcomes on
    held-out poses. For NPC/enemy reproduction, no enemy type exists: a torch
    and enemy differ by support ownership and agency carried by the
    `EventGroupoid`; observed actors enter as track + silhouette mask, bodies
    are inferred as `BodyPlan` data (29–51 segments in Mass/Articulation/Armor/
    Surface/Marker layers; one parameter space `clothing`, `headgear`, `jaw`,
    `held_reach`, `hunch`, `armor`, `spikes`; Wolf guard, Quake ogre, Doom imp,
    2D silhouette-IoU loop Blinky 0.934), motion class is static/translation/
    periodic, and `agent` requires an intervention record (Q2 mover currently
    `translation`/`animating_asset`, agency `Unknown` until P4 human retell and
    real-video tracker pass).
  - Reactive agency uses one field + `field_law`/Program Store: policy over
    observations selects `EventGroupoid` transitions (`Contact`, `Impulse`,
    `Tear`, `Fracture`, `Ignite`, `Portal`, `Consume`, `Collapse`, `Spawn`)
    composing partially/associatively; navigation geodesic `NavField` over the
    same support; tabular policy beats random 0.79 vs 0.12 on the same
    relations. Held-out behavior must predict observed actor response under the
    same perturbation; counterfactual branches share the exact present.

### G-B — Structural one-field ontology: parity, deletion, refinement

- [x] **G5 — Cascade edge parity to 0 px, then delete duplicate transport.**
  Pass the cascade edge-parity gate at 0 px; delete the exact key-light ray and
  the 16-light per-pixel loop; make emitter flatness and 2× scale invariance
  hold on the same path at 200 sources, with one resolve cost independent of
  emitter count.
  **Falsifier:** edge parity is nonzero, any per-pixel light loop or exact key
  ray remains, flatness/2× tests pass only on an alternate path, or 200 sources
  use a separate loop/cap.
  - Progress (2026-12-17): `demo3d --emitters` writes structured
    `out/demo3d_emitters_report.json` (width/height, key/field counts, exact vs
    refined mode, p95, bounce invariance, 2× field ratio);
    `scripts/cascade_parity_gate.py` compares exact vs refined pixels (`>2`
    px), 2× ratio within 2% of 2.0, pass invariance and p95. **Final G5 parity
    evidence:** `field_visibility_authoritative()` marks the shadow stratum
    non-authoritative for observed/Holon/architecture templates so both modes
    use the exact support ray (no missing-slot "visible" leak), and
    `run_emitters` isolates the 200 field emitters for the 2× readback after
    keyed parity capture. Gate is green: `0 px` (>2), ratio `1.9999`,
    `17 -> 17` passes, p95 `9.17 ms`; artifact
    `/mnt/storage/opencode/truth_closure/cascade_parity.json`; demo3d fixture
    baseline refreshed for the intended shadow shader change and `--fixture`
    passes clean.
  - Progress (2026-12-19, field-authoritative closure): deleted
    `RoomOptions::pixel_lights`, `key_ray_refine`, `key_refine_band`, the
    per-pixel light loop and exact key/architecture shadow rays from
    `shade`/the diagnostic mask; every active light enters the one field
    direct resolve (`LightSplit` carries the full active set and
    `ambient_field` supplies direct+indirect flux). `cascade_parity_gate.py`
    now verifies the single field path: deterministic edge parity `0 px`,
    field-only mode (no `pixel_lights`/exact/refined split), 2× ratio `2.0000`,
    pass count `17 -> 17`, p95 `3.64 ms`; flatness across 8/32/128/200 field
    sources p95 `3.68/3.51/5.05/3.65 ms` (update `0.056/0.050/0.109/0.055 ms`);
    200-source 2× ratio `2.000`. `demo3d --fixture` baseline refreshed
    (`0 px`); all four free-roam gates pass all nine checks (continuation pset
    Q2 `.7830`, Wolf `.8138`, Doom II `.8669`, Raptor `.7443`); all four
    observed-span ledgers have 20/20 byte-identical frames and unchanged I1–I5
    digests; ontology `light_loop` `6 -> 0`, red inventory `33 -> 27` (only
    `parallel_transport`), digest `5c5564ee90de`; four package test suites,
    lawful projection 34/34 and conformance 29/29 pass.
- [x] **G6 — One seed-derived material law; fold every transport into one
  complex/active set.** Collapse materials into one seed-derived material law
  with no role branch; fold billboards, HUD, query registries and environment
  switches into the same complex and active set. No fixed per-style constant
  may remain as a second transport.
  **Falsifier:** a grep/compile/gate sweep finds a per-role shading branch,
  descriptor/role chain, billboard/HUD transport, query-registry second set,
  runtime environment switch or fixed per-style constant; or two forms with
  the same seed-derived form law produce different results only by role.
  - Free roam exposes every split cache: opening a door or streaming a region
    must update geometry, GI support, collision, shadows and audio at once
    through one support/clock/provenance; no separate presentation/actor path.
    The `ProcessRecord` normal form and `ProcessClock` branch/restore carry
    observed/inferred objects and observer/free processes on the same complex;
    no per-object timers. An enemy is a pattern on the same support: casts GI,
    collides through the same apertures, tears cloth and burns/dampens via one
    `MaterialSection`, is seen by AI sensors as another `FieldView` projection.
  - Progress (2026-12-17): deleted raw `role` from `ArchitectureFormKey` and
    replaced it with a resolved `DescriptorProfileKey`; added
    `architecture_form_key_is_role_blind_for_measured_forms` parity test
    (`room.rs`). Role-branch sweep witnesses dropped 24→23; remaining:
    delete `ROLE_FALLBACK_PROFILES`/descriptor role branches, fold
    presentation/query/env paths into one complex/active set.
  - **Render regression fixed (2026-12-17, F2.2 correction):** the one
    SurfaceForm evaluator had dropped authored synthetic material pattern
    forms (brick courses, bullseye/wood/panel patterns), producing a patchwork
    surface in `demo3d --fixture`. `evaluate_micro_surface` now reads the
    material record's pattern/form data through the restored data-driven
    pattern functions (brick/wood/panel/bullseye/stone/tech/concrete/water;
    no role branch) and does not stack the generic lattice normal on authored
    patterns. Fixture baseline refreshed; `--fixture` passes clean; patchwork
    gone.
  - Progress (2026-12-19, G6/G8 slice): prod env access routed through one
    typed gateway (`crates/rheo-env`), diagnostics use scene state instead of
    env mutation, classifier law has no per-style contrast/gain constants;
    `LightingClosure` derives emitter gain, ceiling/screen/wall lobes,
    display/GI gains, observed-detail gain and contrast from measured material
    luma/chroma/emission and field/texture flatness, uploaded as
    `RenderCalibration` (`holon_params.arch7/arch8`). `demo3d --fixture` stays
    0 px; all four domains re-pass I1–I5 + nine-check free-roam gates;
    refreshed ledger digests: Q2 `257fabf54597…`, Wolf `1d87f0b930b1…`,
    Doom II `073ffe053014…`, Raptor `9c1859547060…`.
  - Progress (2026-12-19, role transport deletion): removed role-id branches
    from closure support-slot selection (orientation-driven), feature/luminaire
    coloring and decal classification (measured emission/support flags),
    architecture emitter lobe selection (measured emitting area smoothstep
    between compact sconce and display panel), and field-tile fallback
    (descriptor prior material-form mapping). `role_branch` witnesses
    `15 -> 4`; all four free-roam gates pass; canonical ledgers remain I1–I5
    green with unchanged digests.
  - Progress (2026-12-19, role-table deletion): removed
    `CARRIER_ROLE_SCALE_PRIORS`, `DESCRIPTOR_RULES` and the role-indexed
    `surface_form_descriptor`; `material_form_descriptor` maps measured
    forms only, producers pass explicit carrier descriptors (floor, ceiling,
    lamp, trim, reveal, decal, screen, rib, accent, vent, machine, wall stock)
    and named priors + renderer profiles preserve unmeasured-form carrier
    scales; `from_carrier` keeps measured door form authoritative. Sweep
    `role_branch` `4 -> 0`, red inventory `37 -> 33` (`light_loop` 6,
    `parallel_transport` 27), digest `a310f66343ec`; ontology/ledger
    self-tests pass, lawful projection 34/34, holon conformance 29/29;
    all four free-roam gates match stored nine-check reports and canonical
    ledgers remain I1–I5 green with unchanged digests.
  - Progress (2026-12-19, renderer role deletion): deleted
    `ROLE_FALLBACK_PROFILES` and the renderer `descriptor_profile` role
    argument; `ArchitectureSurfaceInput` carries only carrier data. The sweep
    role-branch rules now scan the real `room_surface_form.rs` and its seeded
    mutant self-test passes. The play grounding pass keeps each carrier's
    explicit descriptor (lamp closure included) and raw measured
    `material_form` identity instead of relying on renderer role fallback;
    continuation p-set improves Q2 `.7688 -> .7830`, Wolf `.7814 -> .8139`,
    Doom II `.8686`, Raptor `.7442`, all four free-roam reports pass all nine
    checks (temporal max `13.615` / `16.876` / `9.794` / `3.641`), canonical
    ledger digests stay `257fabf54597` / `1d87f0b930b1` / `073ffe053014` /
    `9c1859547060`; observed span frames are unchanged except Wolf holdout
    18–19 refreshed with identical I1/I2 metrics and ledger digest; lawful
    projection 34/34, holon conformance 29/29, all four package tests pass.
  - Progress (2026-12-19, transport registry fold): folded the standalone
    `SurfaceQueryRegistry` into `RoomSurfaceDispatch` with `SurfaceHit::select`
    as the one carrier-selection law; deleted the legacy `set_billboards`
    compatibility wrapper (demo diagnostics use presented billboards); folded
    `ProcessMetadataGpuTable` into process-metadata row helpers over the one
    bounded table. The presentation overlay helper is now private
    (`overlay_record`), and the duplicate billboard composers are one
    `compose_billboards` returning presented records; the three renderer
    upload methods are one `RoomRenderer::set_presentation` /
    `PresentationUpload` entrypoint. Runtime-layer ingest is
    `RuntimeLayerIds::ingest`, screen layers compose through one
    `PresentationFrame::screen_layer` over overlay/RGBA/HUD sources, and
    process metadata composes through `PresentationFrame::metadata_records`.
    Billboard and observer/UI screen shading now share one
    `presentation.wgsl` module, one camera/atlas/sampler layout, one 32-byte
    `PresentationVertex`, and one `vs_presentation`/`fs_presentation`
    composition law (`billboard.wgsl`/`screen.wgsl` deleted). Sweep
    `parallel_transport` `27 -> 3`, digest `52738de5fce7`.
  - Progress (2026-12-19, presentation record collapse — G6 closed):
    `ScreenLayer`, `PresentedBillboard` and `ProcessPresentationRecord` are
    one `PresentationRecord` (`PresentationRecordKind::{Screen, Billboard,
    Process}`) carrying shared provenance/alpha/composition/`SurfaceForm`;
    validation dispatches by payload kind and process metadata rows require a
    process record. Ontology sweep is **green: 0 witnesses** (digest
    `4f53cda18c2b`), all six seeded-mutant categories killed; all four
    free-roam gates remain byte-identical to canonical; lawful projection
    34/34, conformance 29/29, render/play tests pass.

- [~] **G8 — Enforce the ontology in the type system and gates.** Provenance
  cannot silently upgrade (compile/type error); adding a second carrier or a
  fixed per-style constant fails a sweep/gate; one clock and one support are
  invariants enforced by types plus sweep, not conventions. The sweep reports
  every remaining parallel transport path and per-role branch as red.
  **Falsifier:** a forbidden second path, role branch, style constant or
  provenance upgrade compiles and passes; or the grep/compile/gate sweep does
  not detect a seeded violation (mutant survives).
  - No renderer branch on `Actor`, `Enemy`, or `AnimatedAsset`; no
    game-specific policy/actor path survives. Deleting any policy or actor path
    that is game-specific must leave the gate green. Provenance cannot silently
    upgrade (no observed page on unobserved geometry; `agent` only from passed
    intervention record).
  - Progress (2026-12-17): added `scripts/ontology_sweep_gate.py` with seeded
    `--self-test` (kills all 6 categories), file/line/token witnesses and
    baseline mode; current baseline is red `165` witnesses (not yet in
    `STANDARD_GATES` until G5–G7 deletions land). Remaining: wire mutant gate
    into standard suite and enforce unrepresentable provenance/carrier/style
    invariants in types/tests.
  - Progress (2026-12-19): sweep strips `#[cfg(test)]` items and reports only
    production paths; direct env reads allowed only in `crates/rheo-env`;
    `--self-test`/`truth_closure_gate --self-test` wired into `scripts/qa.py`
    standard gate suite. Cleared `env_switch` (`83 -> 0`),
    `fixed_style_constant` (`25 -> 0`), `role_branch` (`4 -> 0`) and
    `light_loop` (`6 -> 0`); baseline green `0` witnesses
    (`parallel_transport` 3 -> 0), digest `4f53cda18c2b`; all six sweep
    categories green and the seeded-mutant self-test still kills each.

- [~] **G9 — Truth-closure ledger, whitepaper and archive.** Publish one
  structured ledger carrying held-out gap trajectory, residual accept/refuse
  causes, intervention outcomes, control margins, ontology sweep counts and
  bundle/clip digests; update whitepaper laws and `docs/gates.json`; archive
  closed G tasks only after evidence. No claim without a cited source/projection
  digest; volatile paths/timings do not enter the movement digest.
  **Falsifier:** any truth claim lacks a digest/measurement, a refused residual
  or control is hidden, or the ledger digest changes on volatile paths/timings.
  - The truth-closure ledger also records free-roam held-out views,
    unseen-continuation acceptance/Unknown/aperture counts, residual store decay
    and ActiveSet branch parity, process/body/policy reproduction scores,
    intervention records (including whether `agent` was earned), and the
    ontology sweep counts for presentation/actor paths.
  - Progress (2026-12-17): `scripts/truth_closure_gate.py` aggregates source
    fidelity, residual, held-out truth, ontology sweep, cascade parity and
    optional interventions into one ledger with artifact SHA-256 provenance and
    a semantic `movement_digest`; `--self-test` proves volatile path/timing
    stability and semantic sensitivity. Ledger now carries held-out composite
    gaps/controls, residual acceptance bindings and intervention outcomes;
    current ledger is `open` with cascade green, ontology red `165` witnesses
    and interventions `predicted_only` (observed counterfactuals unavailable).
    Remaining: wire green ontology/intervention artifacts and archive after
    G3/G6/G8 land. Refreshed 2026-12-19: ontology **green 0** witnesses,
    movement digest `a0c408ea5477`, all four source-seed ledgers still I1–I5
    green; only G3 observed counterfactuals and G9 truth-closure checks remain
    open.
  - Progress (2026-12-19, coherence-ledger integration): the truth ledger now
    hashes and summarizes all four source-seed coherence ledgers (I1
    matched/control, I2 held-out/p-set, I3 identity axes/controls, I4
    reachability/checks, I5 conformance) and all four free-roam capability
    reports (nine checks, continuation p-set/black/luma, temporal envelope,
    intervention delta); two new checks verify I1–I5 green across Q2/Wolf/
    Doom II/Raptor and all 36 free-roam capability checks green. Movement
    digest `2fc9e342ac2b`; only the explicit G3 intervention outcome check
    remains false (`predicted_only`, observed counterfactuals unavailable).
    `truth_closure_gate.py` now excludes volatile cascade `p95_ms` timing from
    the movement digest (self-test and repeated cascade reruns hold the digest
    stable).


## Verification ladder (each slice)

1. Warm targeted Rust tests (`python3 scripts/qa.py test` / `cargo test
   --profile fast -p ...`); run `demo3d --fixture` after shader edits.
2. New/updated structured gate with synthetic + real evidence and negative
   controls; existing gates green: wholeness, biome, observation,
   observed-contact, conformance, lawful projection, single-world, diversity;
   observer-perfect, D1 baseline, moment agreement and render suite as touched.
3. Store report JSON/digests under `/mnt/storage/opencode/...`; no gate passes
   on stderr/log wording.
4. Visual QA only after measured gates; source-vs-render crop/contact sheets
   and clip metrics attached to evidence; update whitepaper law in same work.

## Do Not

- No game/video/profile branches, no `if wolf`/`if q2`/`if 2d`, no palette-hue
  semantic thresholds, no hash-picked kit/style/variant, no hand-authored
  room/template grammar or fixed corridor spine on production paths.
- No separate world for 2D/2.5D/3D or for observed/inferred/objects/actors;
  observability selects measured vs labelled inferred fields in one record.
- No observed radiance/pages on inferred geometry; no actor/HUD/viewmodel
  baked into world seed, pages, GI or features.
- No silent truncation of materials/features/objects/regions; merge/budget
  decisions explicit and digest-bound.
- No second support/material/transport authority; no dead or stale toggle that
  silently changes world law; no gate that parses human log text.
- No fidelity claim from mean colour, diversity counts or a screenshot that is
  not backed by the measured source-fidelity report and controls.
- No visual-identity claim from a scalar source-fidelity score alone; promotion
  requires the X6.7d side-by-side identity gate, and a metric pass with generic
  rooms is a rejection.
