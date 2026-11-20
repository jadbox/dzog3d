# Tasks

Open work only. The full ladder to this point, closed evidence included, is
archived in [`tasks_backup_2026-11-19b.md`](./tasks_backup_2026-11-19b.md).
Earlier lists: `tasks_backup_2026-11-17.md`, `-18`, `-19`. Accepted limits:
[`docs/accepted-limits.md`](./docs/accepted-limits.md). Future work:
[`docs/future-work.md`](./docs/future-work.md).

**State.** One `FieldFrame`, one `FieldSupport`, one active set, one provenance
channel, one clock. 231 engine / 169 renderer / 7 dzog-play tests green.
`--bot` exit 0, 18 spheres, `prov mismatch 0`, medium t **0.06/0.97/0.35**;
`--breach` ceiling
**51**; `--wall` **7.986**; `--mist` form A/B **134,815 px**, p95 **16.33 ms**;
`--water-close` p95 **10.11 ms**, caustic **81,576 px**, A/B **10.36**;
breakout p95 **13.15 ms**. `--look` close glass p95 **31.09 ms** at 1920×1080
(room baseline **35.27 ms**); `--look --performance` **20.52 ms** at 1440×810;
`FrameBudget` holds **16.7 ms** at scale **0.781**. Two structural shadow BVH
rays cost **12.5 ms** of the room frame. Renderer surface: `room.rs` **11,290**
lines, `room.wgsl` **3,565** lines.

**Motto.** One evolving field, many lawful projections: one `FieldFrame`, one
`FieldSupport`, one active set, one provenance channel, one clock. Form, not
magnitude. Memory on the one support, not per-object timers. Composition by
relation, not per-game branches. Identity is provenance, not type. Observed
never upgrades; inference is labelled.

**Order.** Measure and freeze first; split the 41 ms pass; make the support the
shadow authority; then demo3d core rendering and the arrow/cloth/destructible
physics; then the observed-bundle proofs. Game mechanics — heat, fire, wetness,
fuel, agentic response, living worlds — are on hold in the backlog.

## P0 — 1080p60 foundation (measure, freeze, split, shadows)

The close view is **1.9×** over the 16.7 ms gate. Surface work waits until the
partition is measured.

1. **Frozen reference scene — landed.** `demo3d --fixture` fixes the camera on
   the intact observed brick wall; `--fixture --cut` proves the same wall is
   cuttable. Evidence: 1280x720 p95 15.49/16.76 ms (delta 1.27, declared noise
   2.00), repeat parity 0 px, stored base-image parity 0 px; cut hits 1, hole
   (23, 1784, 4, 6); `out/demo3d_fixture.png`,
   `out/demo3d_fixture_base.png`, `out/demo3d_fixture_baseline.txt`. The
   leave/return path is **open** at 224,343 px / 211,367 chroma; it is the
   first F2.2/F4.2 persistence gate (on hold).
2. **Pass partition — landed with a coverage gap.** `demo3d --partition`
   measures the close 1080p view by one-feature-off ablations. Two runs:
   total **38.24/38.23 ms**; top **shadow 11.52/11.15**; scatter
   **9.10/6.40**; reflection **3.52/2.39**; relief **2.01/1.59**; caustic
   **1.75/1.83**; chart GI **1.79/-0.29**; GI **1.67/0.96**; sphere optics
   **1.01/0.64**; gain-0 **2.52/1.65**. Field sum **20.86/13.82**; **E1-first**
   in both runs, matching the 22.77/28.67 non-shadow arithmetic. Coverage is
   **91.25/69.61%**; the 5% sum gate is not met by ablation because the merged
   shader overlaps features and primary/observed-glass refraction are not
   separable. The ablation order said E1-first; the direct base-only split
   corrected it: **E2-first**. Report `out/demo3d_partition.txt`.
3. **E2 — field-accelerated shadows + `Aperture(f32)` — partially landed
   (scatter field shadow).** The scatter source now uses one field-visibility
   lookup per scatter light instead of an exact BVH shadow ray per cell. The
   direct `shadow0` ray stays exact and still attenuates
   `aperture_fraction_at(blocked.p)` (the same 50% path; the direct term is
   unchanged). Evidence: shadow **11.52/11.15 → 6.35 ms**, total
   **38.24/38.23 → 33.51 ms**; `--wall` A/B **7.979 / 240,354 px > 3**, hole
   (23, 1784, 4, 6) unchanged; `--mist` form **131,580 px**, p95 **12.07 ms**;
   `--fire` A/B **73.481**, p95 **11.87 ms**; `--bot` **prov mismatch 0**;
   fixture p95 **12.02/10.64**, parity 0. The **≤4 ms gate is open**; the
   remaining 6.35 ms is the exact direct ray, and the support-grid skip is not
   yet measured.
4. **E1 — deferred visibility + field resolve — open (image near-parity).**
   The deferred path is **20–22 ms** vs merged **30 ms**. Against the merged
   frame it differs in **0.18 %** of pixels by >12/255 (mean |diff| 0.12). The
   mirror ball is **exact**; the glass ball is **0.65 %** of its box; the
   residual is a thin sliver at the tripod apex where a synthetic-material
   surface shades differently (**3.58 %** of the strut box). Room, walls, floor,
   posters and lamp match. Fixture parity 0, `prov mismatch 0`. The product
   stays merged; the combined p95 is **~30 ms**, over **≤16.7 ms**. Report
   `out/demo3d_e1.txt`, `out/demo3d_e1_merged.png`,
   `out/demo3d_e1_deferred.png`.
5. **E1.1 — base-shade partition — landed (before E1.2).** Base-shade
   **20.64 ms** = observed-glass **6.83 ms** (top) + direct shadow **6.35 ms**
   + surface remainder **~7.46 ms**. The partition's no-glass row read
   **8.75 ms**, shadow **7.60 ms**. E1.2 then cut glass to **1.15 ms**; the
   current base shade is 17.65 ms. Report `out/demo3d_e1.txt` +
   `out/demo3d_partition.txt`.
6. **E1.2 — glass/refraction budget — landed.** The green marble's thick
   transmission/reflection now uses one room-ambient transmission and no second
   BVH reflection trace. Glass **6.83 → 1.15 ms** (gate ≤3.5); merged
   **33.41 → 29.99 ms**, base **25.94 ms**, base-shade **17.65 ms**, trace
   **8.29 ms**, field **4.05 ms**. `--look` p95 **31.09 ms**, caustic
   **5,654 px**; see-through green body/rim preserved; `--water-close` A/B
   **10.36**, caustic **81,576 px**; `--bot` **prov mismatch 0**; fixture p95
   **12.23/10.80**, parity 0. The remaining base shade is surface **~10.15**
   (top), shadow **6.35**, glass **1.15**.
7. **E1.3 — surface + primary partition — landed (instrumentation).** At
   total **29.99–30.35 ms**: trace **8.29** (top single), surface
   direct-light/specular remainder **~6.5**, shadow **5.89**, field **4.05**,
   glass **1.15**. Surface sub-deltas: caustic **1.05**, relief **0.40**,
   no_texture **0.23**; the texture atlas is not the cost. The partition's top
   row is shadow 5.89; the `--e1` trace 8.29 is the largest single item.
   Report `out/demo3d_e1.txt` + `out/demo3d_partition.txt`.
8. **E1.4 — raster visibility probe — landed; replacement open.** A full-res
   static observed color/depth raster is **0.31–0.49 ms** (trace
   **7.94–9.45 ms**). The probe is not the product replacement: it has no
   G-buffer/deferred shading and excludes dynamic sections. A free trace would
   leave ~**22 ms** because the base shade is **16.94–17.40 ms**; the base shade
   is the blocker. Report `out/demo3d_e1.txt`.
9. **E1.5 — deferred G-buffer / surface target — open (image near-parity).**
   Two passes over one 64-byte/pixel G-buffer and one depth support. Fragment
   storage effects are **not** depth-gated, so a visibility prepass resolves the
   nearest section and pass two admits exactly the owning fragment by comparing
   its window depth with the stored depth. Findings that fixed the image: sky
   triangles must be skipped (`p1.w > 0.5`), dynamic matter sections carry the
   poster rings, the ball is observed glass (not a `Sphere`), and the tripod
   struts are **kind-6 implicit capsules**. Rasterising the capsules into cells
   stippled the struts: two kind-6 records meet at a tube intersection with
   equal depth but different normals, and the raster and the trace disagree on
   the tie. The rule is now: **implicit sections own visibility in the prepass
   but leave the cell invalid, so the one trace shades them** (they are ~1 % of
   pixels). That took the image diff from **1.25 % → 0.47 %** (mean 0.52 →
   0.20). The glass residual then traced to the observed raster itself: corner 0
   of a smoothed triangle interpolated the **face** normal while corners 1–2
   used their boundary normals, so the raster normal blended the wrong field.
   Using `corner0.xyz` (face normal only when `corner0.w == 0`) took the diff to
   **0.18 %** (mean 0.12), the ball box to **0.65 %** and the mirror ball to
   **0.00 %**. Deferred **19.4–20.4 ms** vs merged **29.4–30.0 ms**. Residual: a
   thin apex sliver where a synthetic-material surface shades differently
   (**3.58 %** of the strut box). Fixture parity **0 px**, `--bot`
   **prov mismatch 0**. Gate: image parity + combined **≤16.7**; no regression.
   **Base-shade attack (measured).** The partition deltas are mostly compute
   passes, not fragment terms: disabling `capsule_shadow` is **0 ms**, and
   `SCATTER_STEPS` 24→12 is **0 ms**. The fragment cost is the **16-light loop**:
   forcing `count = 2` gives merged **25.06 ms**, base-shade **13.15 ms** and
   deferred **15.25 ms — under the gate**. A per-pixel source floor
   (`strongest × 1e-3`, direct and fill both counted) measured **net 0**: the
   pre-pass costs what it saves at 16 lights, so the set must be **baked per
   support cell**, not derived per pixel. The chart `sources` mask is
   **per-medium (one bit each)**, so it cannot prune surface lights without
   darkening; it is not the relation. Landed: an exact spot-cone early-out
   (direct and fill both carry the spot), image unchanged (**0.182 %**).
   **Per-cell source-set bake — built, measured, reverted.** `light_mask_update`
   (4×4×4 over the GI grid) baked a 32-bit source mask per support cell from the
   same portal + cone law into a storage buffer, read once per shaded pixel in
   the shadow-selection, caustic and main loops. Three runs each: merged
   **28.99** with the mask vs **29.33** without (**0.3 ms**, not the 4.6 ms the
   2-light diagnostic suggested). The image moved on **22.7 %** of pixels at the
   cell centre and **0.71 %** (max 40) with a 9-sample corner union: the portal
   relation is a **segment/portal crossing**, not a per-point predicate, so no
   finite per-cell sample set is a superset. Reverted — a regression for 0.3 ms
   is not a trade. The bake cannot pay because the per-pixel `portal_visible`
   test is cheap and the expensive per-light work already runs only for the
   **~4.5 lights that pass** (measured: 1 light 11 %, 2 lights 19 %, 3 lights
   13 %, 4 lights 10 %, 5–6 lights 19 %, ≥7 lights 29 %). The 4.6 ms belongs to
   the **magnitude** cut to 2 lights. Also negative: disabling the glass
   secondary fog marches is **≤0.8 ms**, inside noise.
   **Magnitude light set — measured, reverted.** With the one-pass `strongest`
   weight and a source floor: **1e-2** keeps 99.955 % of pixels within 4/255
   (max 27) and saves nothing measurable; **1e-1** saves ~0.8 ms and moves
   **9.8 %** of pixels by >12/255. Reverted: the 2-light diagnostic's 4.6 ms
   costs ~10 % of the image, so it is not a gate route.
   **Measurement fix (landed).** The GPU idles downclocked between runs, so p95
   over a 10-frame warmup varied ±1.0–1.5 ms — larger than every A/B above.
   Warmup raised to 40 frames: the shadow delta spread went **1.87 ms → 0.33 ms**
   (5.08–5.41) and `--e1` merged went **±0.06 ms** (29.53/29.62/29.64). Earlier
   sub-millisecond claims (the 0.3 ms bake) were inside the old noise; they were
   rejected on the image, not the time.
   **E2 shadow located.** With warmup 40 the shadow delta was **5.18 ms** vs the
   **≤4 ms** gate. Turning off the `shadow0` occlusion ray drops it to
   **0.68 ms**, so **4.5 ms of the 5.18 is the one closest-hit BVH ray per
   pixel**; `capsule_shadow` is ~0.2 ms.
   **Hit passed by pointer (landed).** `observed_intersect` copied the ~100-byte
   `Hit` in and out for every triangle test; it now mutates a
   `ptr<function, Hit>`. Image is **bit-identical** (0 differing pixels vs the
   previous frame), and it pays in both paths: `--e1` merged **29.6 → 28.8 ms**,
   partition total **29.6 → 28.8 ms**, and the E2 shadow delta
   **5.18 → 4.37 ms** (runs 4.05/4.37/4.66) — within 0.4 ms of the ≤4 gate.
   Near-child-first traversal ordering was also tried and is neutral
   (5.11 vs 5.18), because the builder's split axis is not recoverable from the
   node AABB; reverted.
   **Traversal stack 64 → 32 (landed).** The 64-entry stack array spilled to
   local memory. MAX_OBSERVED_TRIS / BVH_LEAF_SIZE is 175k leaves, so the
   deepest median-split tree is 19 levels and 32 entries always hold the
   frontier. Image **bit-identical**; `--e1` merged **28.8 → 25.3 ms**,
   partition total **28.8 → 25.4**, and the E2 shadow delta
   **4.37 → 3.30 ms (3.27/3.30/3.54) — E2's ≤4 ms gate is now met.**
   With both fixes the deferred path measures **15.87–16.01 ms**, which is
   **under the ≤16.7 ms E1 gate**; merged is 25.3–26.1.
   **Residual: diagnosis narrowed, two hypotheses disproven.** Making
   synth-material cells take the one trace makes the deferred frame
   **bit-exact — 0.000 %** — but that is *trivial* (it evaluates the same
   expression as merged) and it costs the whole win: deferred **25.5–26.0 ms**
   vs **15.6–15.9 ms** with cells. So the residual is *inside the cell path*,
   not a trace error. Two candidate causes are ruled out:
   (a) **duplicate dynamic matter** — dropping the dynamic triangle range from
   the cell pass changes the diff by nothing (still 0.182 %) and costs
   **15.9 → 21.2 ms** because the cells become invalid and fall back to the
   trace; (b) **trace coverage** — `page_tri_base`/`page_tri_count` cover
   **8140 / 8140 triangles, 0 uncovered, 9 pages, 9 roots**. The residual is
   now localised to **one object**: 64-px cluster blocks (896–1024 × 640–1024),
   the tripod apex, where the merged frame is white and the deferred cell is
   dark — the cell holds a synth-material observed triangle the trace does not
   pick at that pixel.
   **Root cause found (second opinion) and fixed: a depth-convention bug.**
   `vs_observed_gbuffer` emits `clip.z / clip.w` and wgpu maps clip z straight
   to [0,1], so the shell writes `d ≈ 1.001 − 0.10005/z`. `window_depth` added
   the OpenGL half-scale (`*0.5 + 0.5`), so every implicit-section depth was
   inflated by ~0.02 and lost `Less` against shells up to **2× its depth**
   behind it. That is exactly the apex symptom, and it explains why forcing the
   capsule depth to `0.0` fixed it while `LessEqual` and quad inflation did not.
   With `window_depth` using the shell's own quotient (clamped), the
   deferred-vs-merged diff goes **0.182 % → 0.0062 %** (mean 0.0034):
   >0 0.42 %, >4 0.025 %, >12 **128 px**, >20 31 px, max 45, all scattered on
   edges. The merged product frame is **bit-identical** (0 differing pixels), so
   this is a deferred-path correctness fix only. Deferred **15.7–16.2 ms**,
   merged **25.3–25.5 ms**, partition total **25.2–25.7**, E2 shadow
   **3.18–3.70 ms**. A bounding-volume claim was also tried and reached only
   0.047 % at 16.6 ms; it is structurally rejected (it puts a phantom volume
   into the one visibility support).
   **Adoption attempt 1 (measured, reverted).** With the storage-buffer cell and
   the epsilon admission, the product gates fail: `--fixture` reports **repeat
   parity 8 px / 8 chroma** — two identical renders differ — because fragment
   storage effects are not depth-gated, so the admission cannot remove the race.
   **Visibility id (landed).** The four RGBA32Float cell attachments became **one
   `R32Uint` attachment storing `tri_id + 1`**; `fs_deferred` re-intersects that
   single triangle with `observed_intersect`, so the hit is the trace's own —
   bit-exact `p`, `n`, `uv` — with no packed material decode and 4 B/px instead
   of 64. Deferred **15.34 ms**. Residual **83 → 45 → 41 px**; the final 41 were
   later proven **coplanar tie-break inversions**, not shared edges (see the
   single-pass `Less` note below). Sustained fire **17.57 → 15.94 ms**, met
   (see item 10).
   **Single-pass `Less` visibility (landed).** The doorway lintel panel's back
   face at `z = 24.0` is bit-identical to the shell. Pass 1 (`Less`) kept the
   brick; Pass 2 (`Equal`, depth-write off) let the tan panel overwrite the id
   (last-wins), while the trace keeps the first. Folding both passes into **one
   `depth_compare: Less` pass with depth write** (implicit capsules/spheres
   write `0u` only when strictly closer and `discard` on miss), slimming
   `vs_observed_gbuffer` to clip + flat id, and pushing `node.right` before
   `node.first` so both paths order ties by ascending triangle id gives
   **deferred-vs-merged 0 px (max 12)** at **15.11 ms**. A neighbour-id vote had
   changed nothing and a shading-discontinuity trace fixed only 6 px at
   **+5.2 ms**; both were reverted after Neon's inspection proved the coplanar
   cause. Fixture parity 0 px, stress worst **15.62 ms**, `prov mismatch 0`,
   **267 tests**.
   **Adoption attempt 2 — MRT cells + hardware `Equal` (landed).** The cell is
   now **four RGBA32Float colour attachments** (`p`, `n`, `albedo`, `uv`) with
   the prepass depth attached `Load`/`Equal`/no-write, so the hardware picks the
   single writer: no epsilon, no storage buffer, no race. The dead capsule and
   sphere *cell* pipelines are gone (implicit sections are depth-only; their
   pixels keep the cleared cell and take the trace). Results:
   `--e1` **deferred 15.50–15.57 ms** vs merged 25.45–25.58; deferred-vs-merged
   **83 px >12/255** (0.0040 %, max 52); `--fixture` **parity 0 px, base 0 px,
   repeat parity 0**, p95 7.47 ms (720p); `--bot` **prov mismatch 0**; E2 shadow
   **3.40–3.46 ms**. **The product default is now the deferred path.**
   **Measurement bug found and fixed.** After the default flip, `run_e1`'s
   "merged" reference renderer inherited `deferred = true`, so `--e1` compared
   the deferred path *against itself* and reported a false **0 px parity**. The
   reference now calls `set_deferred(false)` explicitly; the true residual is
   **83 px**.
   Two cuts measured and rejected this pass: trimming `trace` (skip the glass
   pass when there is no transmissive sphere; drop the per-instance dead
   `empty_hit`) costs **+0.9 ms** (15.6 → 16.5), and folding the visibility
   prepass into the cell pass with `LessEqual` is neutral-to-worse
   (15.8–16.0 vs 15.6–15.7). Both reverted.
10. **Sustained fire — met.** Per-piece validity, stable
   slots and content-addressed generation landed. This pass added **slot
   reclamation** (identities that leave the frame return their range to a free
   list instead of leaking) and sized the arena for the live sustained set:
   `MAX_DYNAMIC_TRIS` 12288 → **65536**, `MAX_DYNAMIC_NODES` 512 → **69632**
   (2·leaves−1 for the whole arena). Before that, `--stress 2` failed with
   "dynamic slots exceed 12288 triangles", then "exceed 512 nodes"; 8 shots could
   not run at all. Gate measured with `STRESS_HD=1 --stress 1|2|4|8` at
   1920×1080 and asserted in the harness (no monotonic p95 growth):
   4 shots 25.80/26.62/25.91, 8 shots 26.22/27.05/25.81/26.23/25.87/25.80/25.99
   with the merged product — **no monotonic growth**; cloth 3845→3794 intact,
   65 failed links, 3→4 pieces. With the deferred product now adopted the same
   runs measure **4 shots 17.86/17.31/17.63** and **8 shots
   17.57/16.97/17.51/16.60/16.45/16.53/17.07**, still no growth: the timing half
   moved from 26–27 ms to **17.57 ms worst** — **five of seven warm shots are
   already under 16.7** (16.45–16.60) and the worst is **0.87 ms over**. The
   remaining deficit was then measured and falsified as the base shade: the
   **stress harness itself** allocated a 1080p texture, an 8 MB readback buffer
   and copied 8 MB of rows every frame, when only the last PNG was needed. A
   reusable `FrameTarget` with a lazy readback removes that CPU copy from the
   timed loop; the render path is unchanged. Gate now **warm p95
   [15.85, 15.94, 15.64, 15.40, 14.97, 15.27, 15.20], worst 15.94 ms — met**,
   no monotonic growth, with a 40-frame warm-up so shot 1 is measured warm
   (16.21). After the single-pass `Less` visibility fold the warm p95 is
   **[15.40, 15.62, 15.00, 14.84, 14.57, 14.70, 14.83], worst 15.62 ms**.
   Fixture parity **0 px**, residual **0 px**.
   Two cleanups landed with it: the shadow field hash now covers only what the
   kernel reads (implicit sections + qualifying capsules + every selected
   light), so cloth `Mesh` motion no longer dispatches it; and the shadow ray
   reads 4 `vec4`s instead of copying the full 176-byte triangle. A capsule LOD
   (analytic shadows only for the dominant light) saved 0.3–0.4 ms but changed
   **287 fixture pixels**, so it was **reverted** — the gate does not need a
   visual loss.

## Correctness hygiene — form bug, F0, and the remaining folds

1. **Form focus bug — landed.** `form.rs:43` now uses the signed weight
   `(1.0 + curvature).clamp(0.25, 2.0)`: concentrating curvature brightens,
   diverging dims. Tests `concentrating_curvature_brightens_focus` and
   `diverging_curvature_dims_focus` pass; 6/6 form tests. Evidence:
   `--water-close` p95 **10.11 ms**, caustic **81,576 px**, A/B **10.36**;
   `--look` glass caustic **5,654 px**, p95 **39.55 ms**; `--bot` exit 0,
   `prov mismatch 0`. The old weight was trapped in [0.5, 1.0].
2. **F0 — idempotent projection audit — partially landed.** Make every selector
   explicitly a projection: active set, residency, chart weights, support
   projection, provenance join. Tests: `select(select(S)) = select(S)`; chart
   overlap is order/priority independent and weights sum to one; `project_to`
   twice at the same resolution is unchanged. Gate: synthetic three-section
   overlap; a priority permutation cannot move the composed field.
   **Residency selection was not a projection (fixed).** `Residency::select`
   sorted *and truncated* its candidate vector, so the labelled fallback was
   destroyed and a later, larger budget could only ever see the survivors. It
   now sorts, dedups and records an `active` count, exposing `active()` and
   `fallback()`; the eviction sites read the full candidate set and are
   unchanged. Two audit tests land with it:
   `selection_is_idempotent_and_reprojectable` (`select(select(S)) = select(S)`
   and `select(4)` after `select(2)` equals a direct `select(4)`) and
   `one_order_is_total_so_a_permutation_cannot_move_the_set` (the order is total
   in `priority, stamp, kind, key`, so a permutation cannot change the selected
   set). **Support projection audited too:**
   `project_to_same_resolution_is_idempotent` in `rheo-dzog/src/projection.rs`
   projects a support with blocked and aperture cells at its own resolution
   (2 blocked, 1 aperture preserved), rebuilds a support from those bytes and
   projects again — identical. **Chart weights need no normalisation:** overlap
   is a one-hot winner by the same total order (`FieldChart::priority`, highest
   containing chart wins), not a weighted blend, so "weights sum to one" holds
   by construction and there is no weighted path to test. F0's three stated
   properties are therefore all discharged.
   **Test suite unblocked.** `caustic.rs`'s own fixture had been missing nine
   `RefractiveChart` fields and failed to compile, which blocked the whole
   `rheo-dzog-render --lib` target, not just its own tests. Completed with the
   neutral values (no glass lens). The suite now runs: **171 passed, 0 failed,
   280 s** — the cost is the run, not the compile.
3. **Fold 4 — body identity — landed.** Slots keyed on `(key, occurrence)`, and
   the occurrence was an array ordinal, so a reordering could hand one body's
   slot to another. `DynamicPiece` now carries a **minted `body` identity**
   (the fall, the pool, one recovered fragment) separate from the component
   `key`; producers mint it (cloth: the two shell bodies; wood: one per intact
   component). `dynamic_piece_identity` keys on `body` when present and falls
   back to `(key, occurrence)` only for pieces that did not mint one, so the
   occurrence is the safety net it was meant to be. Three audit tests:
   `body_identity_is_unique_and_order_independent` (duplicate key, distinct
   bodies, identity stable under array reversal),
   `body_identity_falls_back_to_the_occurrence`, and
   `a_tear_does_not_move_the_other_body` (a neighbour's tear and generation
   bump leave the intact body's identity unchanged). Suite **174 passed,
   0 failed** in 1.84 s; product gates unchanged — fixture parity **0 px**,
   `prov mismatch 0`, deferred **15.62 ms**, residual **83 px**.
4. **Fold 5 — ground — landed.** The terrace was a hard step: `terrain_height_at`
   returned `-0.2` for `z < 24` and a different function above it, so the door
   joined two definitions. The cold path is gone. The field is now defined for
   all `z` (the rise starts at the door via `max(d, 0)`), and the terrace is the
   **flattening patch** where the field meets `TERRACE_LEVEL` — flat up to the
   door, then eight metres of smoothstep blend into the hills. The pool basin is
   cut *after* the blend, so the basin floor is exactly the receiver.
   Gate, measured: `--outdoor` door A/B **920 624 → 920 623 px** (sky A/B
   unchanged at 901 490, p95 9.71 → 9.47 ms); `--water-close` A/B mean |d|
   **20.57 → 18.98** over 691 200 px (p95 4.38 → 4.47 ms), caustic 94 692 →
   94 789 px, form 124 882 → 130 092, normal 121 505 → 126 661 — the approach to
   the pool moved, the pool itself did not; `--look` relief **332 105 → 332 107
   px**. Two unit tests hold the invariants: `terrace_is_flat_inside_and_the_pool_
   is_not_lifted` (flat at z=18 and z=22, pool centre exactly 0) and
   `the_door_is_a_blend_not_a_step` (|h(23.9) − h(24.1)| < 0.05 and the field
   still rises with distance). Fixture parity **0 px**, `prov mismatch 0`.

Fold 3 (aperture) and Fold 6 (gust margin) are folded into E2; their gates are
measured there, not duplicated here.

## demo3d core rendering — after the budget

The renderer is the first product gate. These tasks run after P0's E1/E2; they
are not a second renderer.

1. **E4 — one boundary-transport operator — open.** Replace the nine `lens_*`
   fields and the `if lens_radius > 0` shape branch with one chart relation:
   entry/exit normal, IOR, `n(λ)` dispersion, Beer–Lambert, finite emitter,
   receiver section, and inverse-Jacobian focus. Replace the fabricated
   `lens_form()` `FormSample` (`caustic.rs:221`) with
   `|det DΦ|^-1 = dA_entry / dA_receiver`, regularized by the finite emitter;
   do not feed a Jacobian through `form::sample`. Gate: no shape-specific
   branch; one chart array; zero dispersion within **1 LSB** of the RGB path;
   the focus brightens at a concentrating emitter and dims when diverging.
2. **Forward-splat reference gate — open.** Bake the sphere-lens forward splat
   (light -> entry -> exit -> receiver) and gate the chart against it, the way
   `reference` gates the water `build`. The bake is the gate, not a second
   runtime pass. Gate: chart vs reference residual reported; one
   `receiver_caustic`.
3. **Energy and colour from the relation — open.** Integrate the finite emitter
   and Beer–Lambert absorption over the in-glass path; `n(λ)` dispersion
   supplies the blue-violet edge. No `focus * gain` substitute. Gate: one white
   source gives a green body, violet rim and one green focus; radiance monotone
   in source intensity.
4. **Receiver measurement, not relocation — open.** Measure chart on/off where
   the physical receiver lands (close view: **5,658 px** / chroma **2,802**).
   Moving the chart to a wall the light does not focus on is a fake receiver.
   Gate: caustic A/B px/chroma in the close view; p95 inside the budget;
   capture.
5. **Retire `caustic_transport` — open.** It reads **0 px** under `--bot`, but it
   is still called in the direct and scatter paths. Delete only after the chart
   covers the close-view receiver (**5,658 px**) and the frozen-reference A/B
   shows no loss. It is not zero-cost.
6. **True displacement — open.** Tessellate the synthetic brick/tile/ceiling
   triangles in place, displace vertices by the same `room_relief` height,
   rebuild face normals and the BVH; keep the page key, UVs, lightmap
   block/UVs, material and provenance. Do not start until E1/E2 hold the budget;
   report the triangle delta. Gate: silhouette A/B against the flat section; the
   wall/floor join shows no crack; `prov mismatch 0`; p95 inside budget.
7. **One consumer of the height relation — open.** Once a section is
   tessellated, the shader normal/cavity must not re-apply the same relief on
   that geometry. Keep it only where geometry is not displaced (dynamic,
   un-tessellated). Gate: an A/B with no double relief and no lost cavity where
   the geometry is now real.
8. **Recorded loser — do not retry unchanged.** The per-ray displaced hit
   produced edge artifacts at the wall/floor joins. It is depth, not a
   silhouette, and it fights the section boundary. Reopen only with a solution
   to the boundary discontinuity.

## demo3d core physics — arrow, cloth, destructible

The field makes the world conditioned; the game law makes it agentive. This is
what demo3d proves now: the arrow/cloth/wood/brick material ladder, support
mutation, load/collapse, and debris. Heat, wetness, fuel, fire, and agentic
response are on hold in *Game Mechanics Backlog*.

Land order: the material ladder first; then F3.2 + F4.2 as one support pair;
then F3.3 debris; F3.1/F4.1 ledger alongside.

1. **Material ladder — landed.** The arrow pulls and tears the cloth, sinks
   into wood, the cannonball fractures brick; one `MaterialSection`, one active
   set, one provenance. No new solver and no scripted hole/dent/tear: every
   failure below is a contact or support consequence. Measured:
   `--bot` **18 spheres, `prov mismatch 0`, settle peak 0.0598 → tail
   0.0346 m/s** (cloth hits 1, holes 8; wood hits 2, cannon hits 1, tear 10,
   debris 10); `--cloth` **tear 9 failed links, hole 0.151 m, 2 fragments,
   |z| 0.5998, p95 15.02 ms at 1920×1080**; `--cannon` **cloth failed 106,
   brick failed 23, hole faces 6, p95 10.15 ms at 1280×720**; `--breach`
   **ceiling 51, release y 0.20/0.82**. The product p95 is 7.47 ms
   (`--fixture`); the worst measured ladder p95 is the cloth's **15.02 ms**,
   inside 16.7. Fixture parity 0 px, `prov mismatch 0`, **267 tests**.
2. **F3.1 — one kappa (demo3d materials) — landed.** `Shell::coherence` is one
   relation over states the engine already owns: `kappa = (1 − damage) ×
   supported`, where damage is the maximum accumulated damage of the sample's
   structural links and `supported` is the F3.2 load path (0 for a released
   component). The same function answers all three impacts; only the anchors and
   the measurement patch differ. Gate `demo3d --kappa` (patch 0.8 m, centred on
   the most damaged sample): **cannon/brick patch 0.839 (section 0.995, maximum
   link damage 1.000); arrow/wood 1.000 (1.000, 0.000 — elastic); arrow/cloth
   0.982 (0.997, 1.000)**. The order **brick < cloth < wood** is the blend from
   debris through shard to the held continuum, and every value is in [0,1]. The
   three sections read their existing `MaterialSection` records (yield
   0.006/0.020/0.050, fracture 4e4/6e5/1e6); the path adds no type and no
   per-material branch. Fixture parity 0 px, `prov mismatch 0`, **267 tests**.
3. **F3.2 — load and collapse — landed; debris residency is F3.3.**
   `shell::Support` is one sparse load/connectivity relation over the section's
   own structural graph: intact links carry load, a component is supported when
   it reaches an anchor (`Shell::ground_anchors` is the section's own lowest
   row), `kappa` is the intact fraction of its structural links (0 when
   unanchored), and the consequence is labelled — `Observed` when held,
   `Inferred` when released. `Shell::sever` cuts every link that crosses a
   plane; it divides the section, it does not erase the cut line. The fall
   reuses the wood's `step_falls` law: an unanchored component accelerates
   under the one gravity, resolves against the one support, and settles on the
   floor. Gate `demo3d --support` on the 40×24 brick wall: **anchors 40; before
   1 component kappa 1.000 Observed; the cut severs 198 links into 2 components;
   the released 480-sample top half has kappa 0.000 and origin Inferred; the
   supported half stays kappa 1.000 Observed; the span drops 2.41 m (release
   2.61 → settle 0.20)**; render p95 **8.71 ms**, inside budget;
   `out/demo3d_support_{before,after}.png`. The authored static set now follows
   the cut: `prepare_room` rebuilds the complex when its panel cardinality
   changes, so a cut in play does not leave the old wall behind. One material
   record (yield strain 0.006, fracture energy 40 000), no script.
   `--fixture --cut` still cuts (hits 1, hole 23/1784/4/6); fixture parity 0 px;
   `prov mismatch 0`; **266 tests**.
4. **F3.3 — debris residency — landed.** `ComponentFall` is the one fall slot.
   `Scene::promote_settled_brick` turns a span that has come to rest into
   authored static support (`SettledSpan`), frees its dynamic slot, and
   `matter_mesh` stops emitting it. `FieldSupport::clear_shell_component` frees
   the released component's own occupancy, so debris falls into the room instead
   of through its former wall plane, and the vertical resolve reads only the
   piece's bottom band, so a mid-height prop cannot lift a slab. Gate
   `demo3d --debris` on the 40×24 wall: **the cut severs 546+192 links and
   releases 4 then 4 columns; all 8 settle at floor_y 0.20 (4/4 position-stable
   over 32 clocks); promoted 4+4 = 8, dynamic slots 4→0→4→0; p95 before 8.44,
   settled 8.68, final 8.81, return 9.01 ms (not monotonic, inside budget);
   after leaving the room and returning, settled 8, dynamic 0, authored panels
   13→13.** Images `out/demo3d_debris_{before,settled,final,return}.png`; the
   return frame's GI state differs, so the image diff is not the persistence
   gate — the authored support and the dynamic slot count are. Fixture parity
   0 px; `prov mismatch 0`; **266 tests**.
5. **F4.1 — transition ledger (core) — open.** Wire
   `rheo_dzog::event::EventGroupoid` into the demo/diagnostic and renderer
   provenance. Contact, impulse, dent, tear, fracture, light, portal, spawn,
   phase are partial relations; shoot -> impact -> light -> fracture is
   composed, not scripted. The `Ignite`/`Wet`/`Dry`/`Consume` living transitions
   are on hold. Gate: associative composition, no cross-source transition,
   provenance never upgraded, one reported sequence.
6. **F4.2 — support mutation — open.** A cut removes support from the observed
   section as a sparse support delta, not a bundle rewrite or a second support;
   the same event updates the BVH, GI, optics, scatter, pages, and the E2
   occupancy/aperture cache. Use the tiered rebuild (§3.5), not a full scene
   rebuild. The delta and debris are `Inferred`; the delta persists across
   eviction, so a revisited page keeps the breach. Gate: cut the frozen
   fixture's observed wall first, then Q2; not only a synthetic shell;
   shadows/GI/shafts update; no stale shadow; leave/return keeps the breach;
   p95 inside budget.

## Generality proof — after demo3d

Every milestone is validated on at least one observed bundle, not only the
synthetic room. These gates follow the demo3d rendering and physics work.

1. **2D observed showcase — open.** Breakout or Pac-Man with the F4.1 ledger
   (no heat; heat is on hold); proves generality and provenance honesty on
   observed game law with no per-game branch. A 2D slice has a dormant global
   GI stratum and no 3D shafts/apertures, so it is the first observed gate, not
   the 3D proof. Gate: one field, one support, no per-game branch,
   `prov mismatch 0`; p95 inside budget; MP4 in `out/`.
2. **3D destructible world — open.** First on the frozen 3D reference scene at
   1080p60, then on the observed **Q2 BSP** level. One unscripted chain: cut ->
   load -> collapse -> debris -> simultaneous support/aperture/shadow/GI/shaft/
   provenance change. Gate: one composed sequence, no per-game branch, no
   null-control gain, `prov mismatch 0`, p95 **≤16.7 ms** on the frozen scene;
   MP4 in `out/`.
3. **Second game family — open.** Doom corridor or Pac-Man slice, no per-game
   branch, after the Q2 proof.
4. **F5 — space-time harmony audit — open.** One frame, one clock, one support,
   one active set; views are projections; pages/charts/portals are sections and
   overlaps; support mutation invalidates transport. Gate: camera fly-through
   and page/chart/portal transitions with no second frame/clock; labels stay
   `Stale`/`Unknown` honestly. Memory persistence is audited when the Game
   Mechanics Backlog reopens.

## Core Backlog (prioritized; kept until started)

1. **Scenic waterfall (P1) — physics slice landed, scenic open.** The sheet,
   pool, flow and contact relations run (`--waterfall` p95 **10.70 ms**, water
   A/B **0.45**, not idle-certified). Open: the page's GI boundary; a room/chart
   GI perf decision (chart GI off passes p95 **16.45** but removes the mist,
   rejected as an empty metric); caustics on the pool; a lit cliff backdrop. No
   scrolling normal maps, no billboard spray, no water-only shader.
2. **Wind demo (P1) — gate measured.** One `FlowChart` moves the cloth **1.889
   m** and it settles when removed; the bot-settle gate is green (peak 0.0428,
   exit 0). Open: idle p95 inside the active-set budget; capture.
3. **Contact-local tear (P2).** Sub-cell failure samples at the contact; the
   round hole without the 48x40 cost.
4. **Terrain LOD (P2).** Heightfield/material bands.
5. **Conditional:** shadow slots beyond four, GI seeding for sub-probe
   emitters. Rigid fragments are now part of F3.3.

## Recorded losers — do not retry unchanged

- **Per-ray displaced hit:** wall/floor edge artifacts; reverted (`f42db34`).
  Depth, not a silhouette; it fights the section boundary.
- **Support portals:** a 1 m cluster and a 0.4 m failed-hole portal both
  darkened the wall and produced a bright rectangle
  (`out/demo3d_brick_aperture_falsified.png`).
- **`medium_density` as extinction:** collapsed the bot GI delta to **42 px**;
  the separate `medium_extinction` channel is the fix.
- **Chart at the waterfall:** selected at priority 2.0, A/B stayed **0.50**,
  p95 **23.65**; an outdoor chart has no global GI boundary or view medium.
  Removed.
- **Chart GI off:** p95 **16.45** passes but removes the mist; an empty metric.
- **Frame-only matter clamp:** released 156 overlapping wood spalls that
  tunneled; the per-section `Boundary` is the fix.
- **Caustic chart relocation:** moving the glass chart to a wall the light does
  not focus is a fake receiver, not a caustic improvement.
- **Top-8 direct-light cap:** the per-pixel insertion sort cost more than the
  dropped lights; merged **29.99 → 31.12**, base **25.94 → 27.23**. Reverted.
- **Camera-importance top-8 light cap:** merged **29.99 → 29.08** but relief
  A/B **227,262 → 155,333** and visible wall/floor darkening. Reverted; the
  light field is not a free variable.

## Game Mechanics Backlog (on hold)

Reopen after the demo3d rendering and physics gates. These are channels and
content on the one support, not engine types.

**Deeper correction.** A static world is a persistence + reactivity + legibility
problem. Persistence: residual and support state survive eviction as `Stale`.
Reactivity: transitions read the residual and write the next state. Legibility:
the renderer projects the same residual into appearance. The field makes the
world **conditioned**; the game law makes it **agentive**. NPC response,
schedules, quests, and day/night stay in `field_law`/program. Channels are data
(heat, wetness, fuel, stress, damage, charge, radiation); the material/world
record declares which exist and how they transport. Content budget is real: the
mechanism is cheap, the content is not.

1. **F2.1 — heat + conduction — law and harness landed; appearance A/B open.**
   `rheo_dzog::heat` adds the channel: a residual per support cell, analytic
   decay `exp(-dt/tau)`, and one sparse six-neighbour exchange per step. The
   exchange is the **Fourier number from the material rate**,
   `alpha·dt/cell²`, not a per-step fraction — the harness caught the difference
   immediately (a per-step 0.15 drained a 30 s cell to 0.2 % in 4 s at 60 Hz),
   and `the_same_time_carries_the_same_heat_at_any_rate` holds 60 Hz and 30 Hz to
   within 1 %. Five tests: a hot cell warms a neighbour, decay follows `tau`,
   one step reaches only the six neighbours, the same time carries the same heat
   at any rate, and the field cannot grow (convex exchange, stability limit
   included). Harness `demo3d --heat` over the renderer's own support
   (24×10×30, cell 0.678 m): 240 steps at 1/60 s, tau 30, alpha 5e-3 m²/s →
   source **0.8380**, neighbour **0.0061** (warmed from 0), two cells away
   0.000022, total 0.8765, **step p95 0.106 ms**.
   **Appearance projection landed (one relation, every channel).**
   `rheo_dzog::appearance` maps a normalized residual to an emission addition and
   an albedo multiplier through an `AppearanceLaw` that is *data*: heat, wetness
   and damage differ only in the law, so no channel adds a shading branch. Five
   tests: zero residual is the identity, monotone and saturating, one law serving
   two channels, the hidden law, and `apply` staying inside albedo/emission.
   **Heat A/B measured** by projecting the residual onto the observed surfaces
   and rendering with and without it: **153 254 px** changed >12/255, chroma
   **13.88**, peak **116** at 1280×720 (`out/demo3d_heat.png`).
   **Limitation, stated plainly:** the sampling is *per-triangle centroid*, so
   the largest surface takes the whole patch — one projected surface produced
   those 153 k pixels. The relation is right; the sampling is coarse. A per-pixel
   projection needs the residual in a texture the shader samples at the hit
   point, which is the F2.3/F4.1 legibility step, not a heat branch.
   Fixture parity 0 px, `prov mismatch 0`, `rheo-dzog` **244 tests**.
2. **F2.2 — persistence across eviction — landed.** `rheo_dzog::residual` adds
   a **compact store keyed by the scene's own section identity** (the page root
   the active set already provides): sparse `cell → value` records with a
   priority, a `Stale` label, and a clock step. It holds *data only* — no roots,
   no selection — so it cannot become a second active set. Eviction only sets
   `Stale`; the same clock decays it analytically, and returning re-observes the
   decayed value instead of ambient. Bounded by a cell budget, evicting the
   lowest priority then the larger key (the active set's total order), and
   decayed cells below `1e-4` are reclaimed so the record does not grow.
   Harness `demo3d --residual` against the scene's **9 real page roots**:
   leave/return start **0.900**, `stale_after_evict true`, kept **0.8144**,
   analytic **0.8144** (exact), alive before and after return, capacity 64 with
   **57 cells / 8 sections / 33 dropped**, clock 180, `bounded true`.
   Five tests: leave/return does not reset, an evicted record keeps a clock,
   the store is bounded by its cell budget with priority eviction, decayed cells
   are reclaimed, plus the store's own checks. `rheo-dzog` **248 tests**.
   Fixture parity 0 px, `prov mismatch 0`. Not yet projected through the
   renderer — that is F2.3's per-pixel legibility step.
3. **F2.3 — wetness, fuel, stress, damage — all four channels landed.**
   The residual store now carries **four channels on one record and one clock**:
   the key is `(channel, cell)`, and `ChannelLaws` gives each channel its own
   `tau` (heat 30 s, wetness 8 s, fuel 6 s, stress 12 s) applied by the same
   step — a new channel extends a list and a law, not a code path. `IgnitionLaw` is the
   transition predicate over the residuals (`heat ≥ 0.5`, `wetness < 0.25`,
   `fuel ≥ 0.05`): a transition reads residuals and owns no timer.
   Gate, measured with `demo3d --residual` against the scene's 9 page roots:
   `channels 4 dry_ignites true wet_ignites false wetness_after_15s 0.1227
   dried_ignites true` — **water blocks ignition, and the same cell ignites once
   it dries**. Fuel burns down analytically (`fuel_burns_down`:
   `1 → exp(−3/6) = 0.606`). Eight residual tests including
   `channels_share_the_store_without_mixing` (one record, two channels, wetness
   decays faster than heat on the same clock). `rheo-dzog` **251 tests**.
   Fixture parity 0 px, `prov mismatch 0`.
   **Wetness spreading landed.** The transport is now a **per-channel field**
   (`heat::ChannelField`): `[Vec<f32>; Channel::COUNT]` on one support, one
   step, and each
   channel's own `tau` and Fourier number `alpha·dt/cell²`. `Channel`,
   `ChannelLaws` and `HeatLaw` moved into the transport module; the store imports
   them, so there is one vocabulary and no second exchange. Gate
   `a_wet_cell_spreads`: a wet cell raises its neighbour from 0, and it carries
   **further than heat at the same instant** (alpha_wetness 2e-2 vs alpha_heat
   5e-3). Measured in `--heat`: wetness spread **0.014864** at the same neighbour
   where heat spread **0.0061**; wetness total 0.6101; step p95 0.222 ms for
   three channels (0.106 ms for one). `channels_do_not_mix` and
   `no_channel_can_grow` cover the pair on one clock.
   **Per-pixel legibility landed.** The residual is uploaded as an `Rg8Unorm` 3D
   texture (heat in `r`, wetness in `g`) on the renderer's own support, plus a
   uniform carrying the appearance laws; `residual_appearance(p)` samples at the
   shaded hit point and applies `base = base·tint + emission` after the surface
   split, so every path (observed, glass, metal, terrain) is covered by one
   relation. The law is uniforms, not a branch: heat and wetness differ only in
   `emission/tint/floor/gain`. Gate `demo3d --legible` at **1920×1080**: a
   heat/wetness A/B of **2331 px** (>12/255), chroma 0.09, peak **191**, render
   14.48 ms (`out/demo3d_legible.png`) — the patch is smooth and round, not the
   blocky per-triangle bake.
   **Stress feeds the material's damage (landed).** `Channel::Stress` is the
   fourth residual on the same support (`tau` 12 s, diffusivity 1e-3).
   `UniaxialState::load` is the one relation from a cell's load to the material
   record it already shares: strain above `MaterialDamage::yield_strain` does
   plastic work, `dissipation / fracture_energy` is damage, and a failed support
   stops carrying load. Gate `demo3d --load`, at the cell a real arrow lands in
   (`[8,3,29]`) and on the wood's own record (`yield_strain 0.02000`,
   `fracture_energy 600000`): **0.5× yield → damage 0.000, failed false, plastic
   0.000000; 2.0× yield → damage 1.000, failed true, failed_at step 8**. The
   same load on a 10× tougher record stays below 1.0, so the record owns the
   threshold. F2.3 is complete; `rheo-dzog` **264 tests**. Fixture parity 0 px,
   `prov mismatch 0`, showcase numbers unchanged.
4. **F4.1 — living transitions — transitions landed; light/shafts open.**
   `rheo_dzog::transition` is the transition set over the three residuals:
   `is_burning` is the F2.3 `IgnitionLaw` applied to a cell (the predicate *is*
   the state), `wet`/`dry` write the wetness channel, and one `step` collects
   every write before applying it, so the result does not depend on iteration
   order. `transition::step(field, laws, transitions, dt)` is the one order:
   **transport, then transitions**. A burning cell is a dry, fuelled, hot cell —
   a source on the existing heat channel — so it warms its six neighbours and
   consumes its own fuel. There is no `Flame` or `Water` type in the path.
   Gate, measured: `demo3d fire: f4.1 fire_spreads true fuel_after 0.0428
   wet_blocks true dried_burns true`. Five tests: fire spreads along fuel;
   fire stops at a wet cell **and the predicate holds as soon as it dries**;
   fuel is consumed and the burn dies when it runs out; `wet`/`dry` move one
   channel; and transport-then-transitions can extinguish a cell by cooling it.
   Note learned twice: a thin fuel load burns out in seconds, so the gate is
   *took* (ignited and consumed fuel), not *still alight*.
   **Light and shafts follow — landed.** `rheo_dzog::burn` derives a pure source
   per burning cell through the *same* appearance relation (residual → emission,
   then emission over one cell's area), and `room::burn_lights` converts it to the
   renderer's existing `RoomLight` — the same record a candle's boundary becomes,
   with no shadow stratum and no caustic lens. No new light type exists.
   Five tests: a cold field has no sources, a burning cell is one source at its
   centre with one cell face's area and the law's hue, the source scales with the
   residual, several cells give several sources, and the floor decides what counts.
   Gate, measured with `demo3d --burn`: 6 sources at strongest intensity 8.54,
   lights 16 → 22, **shaft A/B 829 617 px, chroma 28.34, peak 217** at 1280×720,
   render 10.13 ms (`out/demo3d_burn.png`).
   Two harness findings: the **frame's light section wins over `scene.lights`**, so
   the burn has to be added there (a 0 px A/B until fixed), and a cell whose
   centre sits inside the wall it belongs to emits nothing — the burn is placed on
   the floor so its centre is above the surface.
   **Arrow charges (landed).** An arrow's "type" is the charge it deposits at the
   impact cell: `ArrowCharge::{REGULAR, FIRE, WATER}` with `SPLASH_RADIUS = 1`.
   The engine never learns an arrow kind — `apply_charge` writes heat/fuel/wetness
   and the existing predicate decides. A water charge has **negative heat**: it
   wets *and* absorbs, so a doused burn goes dark instead of leaving a glowing
   patch. Every channel clamps to the normalized `RESIDUAL_CEILING = 1.0`, which
   fixed `heat_max` **12.09 → 0.779**. Four-shot headless matrix
   (`demo3d --arrows`, aimed at the range's wood target): **fire peak 18 and it
   ignites; water-then-fire peak 0 (blocked); fire-then-water burning before and
   not after; regular heat 0.000; gate spread true, blocked true, extinguished
   true, noop true.** F4.1 is complete.
5. **3D living world showcase — met.** `demo3d --living` renders 240 frames at
   1280×720 and pipes raw RGBA straight into ffmpeg (AV1 Main, yuv420p, AAC
   stereo) at **`out/304_demo3d_living.mp4`** (883 KB, 10.0 s, 240 frames).
   Fuel is the scene's own: every `DynamicPiece` whose minted key is cloth
   (`0x1…`) or wood (`0x2…`) contributes a cell — **5418 cells** — and the
   ignition is the combustible cell nearest the camera (`[11,7,23]`). The store's
   identity is that piece's own key (`2000004e00000000`), not a constant. A water
   charge douses at frame 120. Measured: **burning_peak 29, wet_ignitions 0,
   extinguished_at Some(121), heat_max 0.859**. **Leave/return:** the camera walks
   out through the doorway, crossing `room_min`/`room_max` at frame **181**, and
   the section is evicted; the store steps on the same clock while away; on
   re-entry at frame **228** it samples **0.87268** against the field's
   **0.87247** (2×10⁻⁴ apart), re-deposits, and `alive_again true`. **Render p50
   9.49, p95 11.97, worst 22.22 ms** (first-frame warm-up), so the **≤16.7 ms
   gate is met**; the earlier 24 ms was the per-frame PNG encode between renders,
   not the frame. `--arrows` still passes (spread/blocked/extinguished/noop true)
   and takes the impact from the projectile (`[8,3,29]`). Fixture parity 0 px,
   `--bot` prov mismatch 0, 263 tests.
6. **Agentic response — open.** NPC trip/slip, schedules, quests. The field
   supplies wet/solid/weak conditions; `field_law`/program supplies the
   response. Gate: no `Trip`/`Flame`/`Water` engine type; the same conditions
   drive the same response.
7. **Rain/puddles and space/vacuum — open.** Rain is a wetness source; puddles
   are wetness + flow; space uses radiative heat and no atmosphere assumption.
   Gate: a wet patch evaporates and persists; a vacuum channel has no
   conduction/water.
8. **Return trigger.** After the demo3d rendering, material ladder,
   load/collapse, debris, and support-mutation gates. First heat, then
   wetness/fuel, then the living showcase.

## Visual realism — engine projections

Visual review of `demo3d_bot`, `living` 5 s, `cannon_close`, `cloth_hole`,
`stress_08`, `fixture_cut`: light transport and composition read, but surfaces
are CAD-flat. Every item below is an engine projection of the existing
`MaterialSection`, support, and field; **no bitmap textures and no imported
models**. Land order: V1, V2, V3, then V4–V8.

1. **V1 — surface relief v2 — blocked by the NVIDIA cold compiler.** The
   analytic and 4-sample wall relief both produced the intended look
   (`out/demo3d_cannon_close.png`: a real 2 cm chamfer, per-brick height, mortar
   cavity), but cost **+1.4–1.7 ms** in `--stress 8` (16.98–17.59 ms) and then
   wedged `libnvidia-gpucomp` for >30 min even on the committed shader.
   Reverted to the committed relief; the gain is now a `RoomOptions` uniform.
   Reopen with a cheaper formulation (3 tangent samples or a precomputed brick
   normal) after the pipeline split has reduced the cold set.
2. **V2 — edge and contact AO — open.** A boundary-distance bevel/AO for panels
   and a support-contact term at wall/floor and under props. One relation, not a
   decal. Gate: contact darkening measured, no halos, p95 inside budget.
3. **V3 — display response — open.** Engine-wide bloom on emissives/lights plus
   an exposure/contrast check on the existing filmic curve. Presentation only;
   no transport change. Gate: bulb/fire halo A/B, no clipped highlights,
   fixture repeat parity 0.
4. **V4 — cloth presence — open.** Weave normal, anisotropic sheen, two-sided
   translucency, rest sag, and a frayed tear edge; all from the strain form and
   material record. Gate: banner A/B, tear reads as fabric, p95 inside budget.
5. **V5 — glass — open.** Smooth refraction from the chart field, dispersion,
   a floor/wall caustic, and a sharp lamp highlight. Gate: green-ball A/B,
   caustic measured, no blocky interior facets.
6. **V6 — fire as a volume — open.** Emissive participating medium with
   procedural noise, heat shimmer, and smoke absorption; wire the existing burn
   lights. Gate: living MP4, spread/wet-block/extinguish unchanged.
7. **V7 — atmosphere — open.** Doorway sun shaft, procedural dust, exterior sky
   gradient, haze, and terrain color variation from the existing heightfield.
   Gate: terrace A/B, p95 inside budget.
8. **V8 — simple props and wear — open.** Beveled primitive props, chipped
   bricks, soot, a baseboard, and a worn floor path. Composition by relation;
   no complex model. Gate: scale/occlusion review, no per-game branch.
9. **V9 — temporal AA / supersampling — open.** FXAA leaves mortar stair-steps
   at 720p; temporal jitter or still-frame supersampling. Gate: edge A/B, p95
   inside budget.

## Pipeline cache — landed

1. **Relief gain is a uniform.** `RoomOptions::surface_relief_gain`; no shader
   edit to tune the strength.
2. **Debug pipelines are opt-in.** `RoomRenderer::new_sparse_debug` builds the
   G-buffer debug pipeline; product renderers skip that cold compile.
3. **The observed-shell visibility is its own module** (`room_observed.wgsl`).
   A material change no longer invalidates the visibility pipeline.
4. **Diagnostics are opt-in.** `new_sparse` builds the deferred product only;
   `new_sparse_full` adds merged/base/trace/raster for `--e1` and
   `partition_measure`. Cold product **283.6 s** vs **412.7 s** full;
   diagnostics add **104.3 s** once. Warm product **194–212 ms**, full
   **325–374 ms**. `DZOG_PIPELINE_TIME=1` logs pipeline creation.

**Measured and verified.** Cold pipeline creation after a driver-cache reset
**412.7 s** once; subsequent renderers **0.36–0.38 s** (the driver cache hits).
The earlier >30 min readings were a stale demo binary panicking on an invalid
split module, with the panic hidden by a grep filter — not a wedged driver. The
observed module now contains only `Camera`, `ObservedTri`, the two bindings, and
the visibility entry points. Gates: fixture parity **0 px**, `--stress 8` worst
**15.94 ms**, `prov mismatch 0`, **267 + 174 tests**, `--e1` residual **0 px**,
deferred **15.40 ms**. The renderer test suite is still a cold **378.8 s** when
it builds the dense/full set; the product demo path is the 283.6 s set above. The 1.5 GB driver cache backup at
`/mnt/storage/opencode/nvidia-glcache-backup-20261120` can be deleted.

## Rules

A task is done only when its gate is measured and its evidence is recorded. No
per-game branches; every mesh follows the one section policy. Accepted limits
are not silent failures: they carry a price and a reopen trigger.

The form law is **degree-0 amplitude invariance**: a response operator is
unchanged by a uniform scaling of its relation's amplitude. Each stratum
projects its native normalized operator: scalar fields use `form::sample`
(curvature/gradient); refractive transport uses the inverse ray-bundle Jacobian
`|det DΦ|^-1`; the GI cascade uses relative spectral contraction. Do not force a
Jacobian or a spectral contraction through `form::sample`; that is a category
error, not a stronger unification. A display gain is not a form; a new pass is
not a form.

The field makes the world conditioned; the game law makes it agentive. Heat,
wetness, fuel, fire, and agentic response are channels/content on the one
support, not engine types. They live in *Game Mechanics Backlog* until the
demo3d rendering and physics gates pass.
