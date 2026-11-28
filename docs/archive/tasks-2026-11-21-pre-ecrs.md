# Tasks

> **One undivided pre-space, one generative pair, many lawful projections.**
> One frame, one Field–Region Complex, one active set, one provenance channel,
> one clock.
> Geometry and light are dual explicate faces: a surface is a distinction, a
> field is its flux, a camera is an observer idempotent.
> Form, not magnitude. Memory on the one support, not per-object timers.
> Composition by relation, not per-game branches. Identity is provenance, not
> type. Observed never upgrades; inference is labelled.

**Status (2026-11-21):** active-only list. The V2.0–V2.8 record and its measured
evidence are archived in
[`tasks_archive_2026-11-21.md`](./tasks_archive_2026-11-21.md). A task is done
only when its gate is measured; planning targets are labelled.

**Cross-cutting rules.** One Field–Region Complex; one clock. Provenance labels:
`Observed` never upgrades; inference is labelled. No per-game branches; no
bitmap textures or imported models. Fixture parity 0 px, `prov mismatch 0`, p95
inside 16.7 ms. Default `cargo test` inside the **5-minute** gate. Visual
checkpoints in `out/`.

## Active ladder

1. **GEN — Image-constrained procedural worlds — demo gate met (2026-11-21).**
   **Crate:** `crates/dzog-generators`; paper
   [`docs/generator.md`](./docs/generator.md).
   **Goal:** a reference screenshot constrains a procedural generator graph.
   Generators split regions and bind materials, emitters, and media; the user
   composes nodes until the Dzog render matches the image. The output is an
   authored `RoomScene` / Field–Region Complex — no bitmap textures, no imported
   static models.
   **Reference:** `/home/jdunlap/Pictures/PXL_20261121_134809284.jpg`
   (corrugated container walkway: ribbed ceiling, window bays, red sign wall,
   concrete slabs, caged lamps).
   **Demo:** `dzog-generators-demo`. Without `--target` it renders a hidden
   reference seed through the same generator and recovers it (plumbing
   self-consistency); `--target <photo>` fits a real image.
   **Metric:** `MAE(rgb) + MAE(sobel) + chroma distance` at 320×180; the final
   frame at production size.
   **Fit:** derivative-free coordinate descent with shrinking steps. Structure
   and appearance are `Observed` (vanishing geometry, proposed segment/hue);
   style and light are `Inferred`. The fit never upgrades an inference, and a
   scalar `sign_gain` cannot rotate the proposed enamel hue to gray.
   **Gate:** fitted metric improves over the neutral seed; deterministic seed
   round-trip (same seed → same scene → same pixels); `target`, `initial`,
   `fitted`, and `compare` images plus an MP4 in `out/`; `cargo test -p
   dzog-generators` green; no texture asset and no second renderer.
   **Status (2026-11-21): demo gate met.** Command:
   `target/fast/dzog-generators-demo --target
   /home/jdunlap/Pictures/PXL_20261121_134809284.jpg --passes 2`.
   Initial total **0.2854** -> fitted **0.2446** (**+14.30%**, 16 accepted
   moves); rgb **0.1956 -> 0.1623**, edge **0.1140 -> 0.1017**, chroma
   **0.0336 -> 0.0373**. Self-consistency (hidden reference):
   **0.1738 -> 0.1375** (**+20.91%**, 6 moves) in `out/generator_self/`.
   Second image (Pexels industrial corridor 34719130, local test copy):
   **0.3775 -> 0.3190** (**+15.50%**, 21 moves), wall coherence 0.188 so the
   probe declines a pitch. Crate tests **10/10**. Images/metrics in
   `out/generator/`, `out/generator_self/`, `out/generator_second/`;
   checkpoints **`out/356`**, **`out/358`**, **`out/359`**, **`out/360`**; walk
   still `out/357_dzog_generators_walk.png`.
   **Surface pass (2026-11-21):** `MaterialForm::{CORRUGATED, CONCRETE}` are
   world-space height/tone forms (trapezoidal ribs, paint wear, seams, rust,
   aggregate, stains, pits, hairline cracks); the generator binds them to
   steel, enamel, floor, road, and the grate. The red wall now carries a dense
   security cage, and the entrance carries a tactile band and drain. Bloom and
   mirror metal stay off. Surface hf (target/fitted) with C2's measured
   **0.536 m** pitch: gray steel 19.1/13.0, red+cage 126.3/61.1, concrete
   45.2/35.9, ceiling 111.3/36.2. The earlier hand-set 0.18 m pitch scored
   higher hf (14.3/63.5/34.3/35.0) but was the wrong visual scale; C2 trades
   hf proxy for measured pitch. This is an open quality gap, not a gate win.
   **Walk:** `./demo-gen1.sh [--fit]` fits if needed, writes
   `out/generator/fitted_seed.txt` (complete seed), and opens
   `dzog-generators-walk` on the one complex; WASD/mouse/R/Esc. The walker
   projects once with `observe_scene`, no per-frame re-observe.
   **Honest gap:** the ceiling and cage remain lower-frequency than the
   photograph; the render is a lawful family, not a copy. The metric certifies
   the reconstruction, not scene identity.
   **Third image — autumn path (2026-11-21).** Reference
   `~/Pictures/a2-autumn2.jpg` (1000×1000, EXIF upper-left; centre 16:9 crop).
   The corridor grammar first placed the red region on the right and scored
   **0.3681**. `red_segment` now reports the owning wall from red mass (left
   **59%**), and `CorridorSeed::mirror` reflects the whole complex in x — an
   isometry, not a second grammar. Autumn fitted **0.3848 → 0.3514**
   (**+8.69%**, 14 moves); the walkway seed is **pixel-identical** and still
   picks the right wall. An observed open-roof experiment (top-band luma
   **0.50**) regressed to **0.4282**: the target's top band is autumn foliage,
   not empty sky; it was reverted. **Outdoor section family (landed):** the
   observed open support apertures the shell with a full-height X portal and a
   Y roof portal, drops the ceiling/window wall, and adds a hedge, leaning
   trunk capsules, clustered foliage spheres and path lamp posts. Canopy and
   hedge albedos are observed from the top and lower bands. Autumn fitted
   **0.3705 → 0.3340** (mirrored corridor was **0.3514**); the walkway stays
   pixel-identical at **0.2388**. Rejected: flat leaf slabs (**0.3758**) and
   saturated-quartile foliage (**0.3424**). **Leaf-scale + fitted width
   (landed):** 14 mass spheres (32-sphere upload cap) plus 220 leaf panels;
   path width joins `FIT_PARAMS` at **[2.2, 6.5] m**. Autumn **0.3718 →
   0.3239**, fitted width **3.10 m**. Walkway fixed pose is bit-identical
   (13.6/69.6/36.3/54.2); a fresh walkway fit lands at **0.2391 / 2.65 m**, so
   the measured 2.8 m seed remains the better canonical state. The path is
   still narrower than the photograph; leaf panels are flat, not a full
   leaf-scale surface.
   **Section module split (landed 2026-11-21):** `section.rs` owns
   `SectionSet`, `Patch`, per-section activity, the panel helper, reflection
   and compile; `corridor.rs` is the grammar. Walkway and autumn render
   bit-identically through the split (diff 0).
   **Bounded residual pursuit (2026-11-21, gated experiment):** `--pursue`
   proposes up to 24 section groups on the first authored panel each residual
   cell's ray hits, with every fourth column held out. Variants measured:
   flat tiles **0.3239 → 0.2952**, hold-out **0.2526 → 0.2419**; mixed
   strokes **0.2991 / 0.2438**; strokes-only **0.3238 / 0.2523** (metric gate
   missed); material-matched patches **0.2983 / 0.2422**. **All visual gates
   rejected:** the accepted proposals read as coloured or textured cards on the
   path/wall/hedge (`out/generator-pursuit*/pursuit_compare.png`), not
   structure. The loop stays behind `--pursue` as a diagnostic and does not
   count toward the quality gate. The residual signal is real, but a proposal
   must change the support's form or geometry, not just its colour. New
   binaries pay a cold full-pipeline JIT (~5 min); the warm demo binary runs
   the pursuit via `--pursue`.

2. **GEN-C — Clifford surface evidence — open.**
   **Note:** [`docs/brainstorming/2026-11-21-generator-clifford-realism.md`](./docs/brainstorming/2026-11-21-generator-clifford-realism.md).
   **Goal:** replace the generator's remaining hand-set surface numbers with
   measured Clifford relations, without adding a second object system.
   **C2 (first) — landed 2026-11-21.** `rheo-algebra::oriented` returns
   scalar energy, the trace-free bivector, coherence, and projected pitch per
   mask. The walkway's right wall measures **bivector [0.943, 0.056]**,
   coherence **0.944**, gradient **0.029**, ridge **1.600** (**1.7°** from the
   image vertical), pitch **60 px / 0.536 m** (within **8%** of the 0.495 m
   near-wall geometry); the
   generator binds it to `surface_pitch` and every container
   `MaterialForm.scale`, replacing the hand-set 0.18/0.17/0.15 values. It is
   **not** in `FIT_PARAMS`: observed pitch is pinned. On the synthetic reference
   the wall probe returns 34 px / 0.304 m, coherence 0.850, and the
   self-consistency fit improves **0.1738 → 0.1371** (**+21.10%**). On the
   second real image the wall is not coherently corrugated (coherence **0.188**,
   pitch declined), so the prior is used; the fit still improves **0.3775 →
   0.3254** (**+13.82%**). Gate: orientation/pitch are measured and the
   hand-set constants are removed; **surface hf does not improve** at the true
   broad pitch (gray 11.8 vs 19.1, red 61.2 vs 126.3, floor 35.7 vs 45.2,
   ceiling 36.0 vs 111.3). C1 / detail is next; do not call C2 a full surface
   win.
   **C1 (second) — landed 2026-11-21.** `Line2`/`Point2` joins/meets and a
   Hough + vanishing-point camera solver are in `dzog-generators::camera`. A
   synthetic two-pencil 100° case recovers fov within **2°**, yaw 0.50 and
   pitch 0.05; the rendered reference recovers yaw 0.008 / pitch 0.016 against
   the known −0.02 / 0.015 (fov 70 prior). The walkway is **one-point**: the
   z-VP is `[507.9, 270.0]`, yaw −0.072 / pitch 0, but no finite orthogonal
   family exists, so fov is underdetermined and the proposal is declined. The
   photometric fit keeps yaw 0 / pitch −0.045 and improves structurally
   (edge 0.1140 → 0.1012). The second image also declines (fov prior, fit
   +13.62%). Gate: two-point fov pass; one-point photo is an honest prior, not
   a recovered fov.
   **C3 — landed 2026-11-21.** `Plane3` adds orientation/offset, line meet,
   three-plane point meet, and three-point join. `WallStack` is one base plane
   `x = x1` with steel/enamel/rib/cage/rail/near-rib depths; the panel code
   reads the stack instead of scattered offsets. The stack test proves **12
   distinct faces** and the wall/floor meet is the corridor z line. The diff
   adds/changes **no `panels.push`**; observed count stays **219**. Photo
   **0.2449 -> 0.2446** (non-regressing), second image **0.3261 -> 0.3190**,
   self **0.1371 -> 0.1375** (small noise). Gate met for coplanar ties and
   panel count; visual seams remain clean.
   **Deferred:** oriented material record / rotor in the 96-byte shader slot
   (DZOG-R1) only if a rotated-surface fixture fails; the cold-JIT budget comes
   first.

3. **V2.8 — Realism follow-ups — materials/chips + quality-scale p95 met.**
   **Table wood (landed 2026-11-21):** the table uses the shared plank section:
   pattern 0 (eight boards), `MaterialForm::WOOD` grain, joints, edge wear,
   warm albedo. The leg uses the same wood form in a darker plain section. No
   table-only shader, no texture.
   **Brick chips (landed 2026-11-21):** seeded geometry chips are emitted on
   both the outer brick outline and the cut rim (`chip_boundary`, `chip_cut`),
   not a material-form normal. The cannon hole silhouette breaks visibly.
   **Measured fixed-pose A/B (`--realism`, 1280×720):**
   table crop hf **41.67 → 44.80 LSB/px**, std **0.207 → 0.191**;
   hole crop hf **19.11 → 27.52 LSB/px**, std **0.134 → 0.169**, mean |Δ|
   **14.57 LSB**. Tests `v28_tests` **2/2**.
   **Performance:** `demo3d --bench` 1920×1080 streamed **19.55 ms/frame,
   p95 22.81 ms**, above the **15.6 ms** gate. Pass breakdown at 1080p
   (`--cloth`): room 17.55 ms, section 1.14 ms; **no shadows 13.65 ms** (the
   dominant pass, saves 3.9 ms), without fog 16.74, without charts 16.74,
   4 lights 16.86, base 16.46, one bounce 17.05. The V2.8 performance gate is
   **open**, not a pass.
   **Shadow budget (measured 2026-11-21):** `RoomOptions.shadow_light_budget`
   (1..4, default 4) and `select_shadow_lights_budgeted` are in the renderer;
   `Scene` carries the budget and the performance preset selects 2. The
   4-vs-2 fixed-pose A/B is **pixel-identical** (mean |Δ| **0.0**, max **0.0**
   on table/brick/corner/glass): this scene has only two shadow-casting
   lights, so 4 is already 2. The 1080p bench is **22.41 (4) → 22.34 (2)**
   ms; one stratum is **21.77 ms**, saving only 0.57. The shadow budget is not
   the full-gate fix.
   **Half-rate structural shadow A/B (rejected 2026-11-21):** a 2×2
   checkerboard between the exact ray and the 16³ field, behind `KEY_REFINE`,
   measured **22.22 ms** p95 vs **20.57** for `KEY_REFINE` and **22.1–22.7**
   baseline. The coarse field lookup is not cheaper than the exact ray at this
   resolution; reverted. A true half-resolution pass needs a deferred surface
   buffer (position/normal) and a separate visibility target, a larger renderer
   change than the current fragment path supports.
   **Full-internal light-count A/B (2026-11-21):** per-pixel key lights
   **4 → 22.10**, **3 → 21.93**, **2 → 20.38**, **1 → 19.12** p95. Real but
   insufficient; the product keeps 4. Half-resolution structural shadows are
   the only measured path to 15.6 and are a larger renderer change.
   **Red enamel fine-pitch A/B (rejected):** `0.15 · surface_pitch` gave red
   hf **69.3** vs **69.6**, total unchanged **0.2388**; reverted. Small
   material-octave changes no longer move the fixed-pose hf.
   **Full-internal profile (2026-11-21):** base **22.5–22.8**; no shadows
   **16.27** (dominant, **−6.5**); no field **20.97**; no GI **22.04**; no
   caustic **22.25**; performance preset **21.88**. `KEY_REFINE` with a
   0.010 m silhouette threshold reaches **20.57** against **21.25** base in
   the same pair; the threshold was reverted because it does not reach the
   gate and its visual effect is ungated. The bench hook stays. Full internal
   remains open; scale 0.75 (15.39) remains the product path.
   **Section IR + continuous support (landed 2026-11-21):** `build` compiles a
   `SectionSet`; `mirror` → `side`, `outdoor` → `roof`/`open_side` fields, and
   legacy keys still parse. Old vs new binary on the autumn seed: **pixel diff
   0**; walkway **diff 0**, **0.2388**, hf **13.6/69.6/36.3/54.2**. The
   level-set comparison remains where discrete sections meet a continuous
   aperture; per-section activity is the next IR step.
   **Quality scaling (decision 2026-11-21):** `DEMO3D_BENCH_SCALE` renders a
   smaller internal support and presents at 1920×1080. Full internal 1920×1080:
   **22.41 ms**; scale **0.75** → internal 1440×810, **p95 15.39 ms** (passes
   15.6); scale 0.70 → 1344×756, **p95 14.30 ms**. Fixed-pose `--realism`
   stays full resolution and is unchanged. CPU profile per frame: step 2.52,
   prepare 1.81, upload 2.71 ms. **Decision:** the product p95 gate is the
   1920×1080 output path with quality scale 0.75; full-internal resolution is
   a diagnostic, not a gate. Record the caveat where full-res is reported.
   **Surface hf re-check (generator):** gray 13.0/19.1, red+cage
   61.1/126.3, floor 35.9/45.2, ceiling 36.2/111.3. A fine secondary
   corrugation/aggregate octave was added to the shared world-space forms:
   fitted hf moves only gray **13.0→13.6**, red **61.1→61.7**, floor
   **35.9→36.3**, ceiling **36.2→36.2**; fit **0.2446→0.2445**. This is not
   enough; the gap needs geometry/detail, not another color octave.
   **Geometry detail A/B:** material dedup landed in observed projection
   (**227→18** material slots; 190 tests pass). Denser cage bars
   (96→160) and ceiling ribs (32→96) raised the scene to 265–309 panels, but
   fitted hf **regressed** (gray 10.3, red 55.5, floor 39.8, ceiling 38.8)
   even after brighter cage/rib contrast; the geometry experiment was reverted.
   The material dedup is kept.
   **High-contrast cage (landed):** keep the bar count, thicken each bar
   **0.035→0.060 m** and make it bright metal (`[0.46,0.46,0.48]`, metallic
   0.85). Fixed-pose hf: gray **13.6→15.4**, red+cage **61.7→66.1**,
   floor **36.3→34.1**, ceiling **36.2→35.6**; fit **0.2445→0.2444**.
   Red and gray improve; the floor/ceiling trade is small but real.
   **Thick measured-pitch ceiling rib (landed):** keep pitch 0.55 m; rib depth
   **0.12→0.20 m**, width **0.42·pitch** (0.16–0.26 m), plus a thin bright
   lower lip. The fit selects 0.24 m depth. Fixed-pose hf: ceiling
   **35.6→42.6**, red+cage **66.1→69.4**, floor **34.1→36.4**, gray
   **15.4→13.6**; fit **0.2444→0.2390**. The ceiling is still far from
   111.3; the geometry is thicker and the lip is a real silhouette edge, not
   just brightness. A deeper 0.40 m cap did not move the fitted optimum.
   **Tree branch law (landed 2026-11-21):** four trees are recursive capsule
   branches (depth 2, 7 capsules each) with 24 leaf panels per tip, one crown
   sphere for volume, and a 40-leaf overhang band. A fresh autumn fit reaches
   **0.3165** (was 0.3239), width **3.25 m**; the walkway is untouched. Colour
   A/B: orange sphere-free **0.3373**, moderate orange **0.3359**; tan leaves
   win on the metric. **Crown densification A/B (rejected):** 56 leaf panels
   per tree gave **0.3202**; 28 larger leaves **0.3193**; both above the
   **0.3165** gate. Reverted. The crown spheres remain visible; denser leaves
   cost edge error faster than they gain colour, so the next look step is a
   different canopy representation, not more leaf panels.
   **People section (landed 2026-11-21):** two walkers at the observed path
   end are capsule chains (torso, legs, arms) plus a head sphere; the gait is
   a phase field, static at `t = 0`. No mesh, no per-person timer. Autumn total
   is unchanged at **0.3239**; the walkway is untouched. Counts: 16/256
   capsules, 26/32 spheres. This is the first person section for the living
   world; the agent record and clock are the next step.
   **Naive half-res pass A/B (rejected 2026-11-21):** reusing the full-res
   G-buffer at 2×2 sample points, with a group-3 half texture sampled
   unconditionally in `fs_deferred`, measured **half-on p95 27.25 ms** and
   **half-off 30.70 ms** vs **22.11 ms** baseline. The unconditional sample and
   the extra pass cost more than the exact ray; reverted.
   **True half-res G-buffer A/B (rejected 2026-11-21):** half-on **27.82 ms**
   and half-off **30.64 ms** vs **22.11 ms** baseline. The off path regressed
   without running the pass: the extra half entries and bindings in the shared
   shader module cost occupancy. Reverted. A dedicated session would need a
   separate half shader module and pipeline, not a branch. The one-support
   fractional aperture remains the aligned path.
   **Aperture march A/B (rejected 2026-11-21):** a fixed-step support march
   behind `APERTURE_MARCH` measured **off 23.70 / on 23.48 ms** vs the
   **22.11 ms** baseline. The extra shader code cost occupancy; the product
   scene has no fractional sections, so the march buys nothing. Reverted. The
   scalar fractional aperture and GI record remain; a true support DDA on a
   fractional fixture is the next renderer step.
   **Per-section activity → aperture (landed 2026-11-21):** a fractional
   section (`0 < activity < 1`) omits its solid panel and stamps
   `RoomOptions.fractional_apertures` with the scalar; `build_gi_support`
   writes it into the one GI aperture texture. Tests:
   `fractional_aperture_stamps_a_half_support_cell`, the existing half-cell
   area test, and `half_activity_becomes_a_half_aperture_section`.
   **191 render + 12 generator tests pass.** Shell-attached sections now read
   the fraction in direct shadows (`aperture_fraction_at` at the blocker) and
   GI. A free-standing pure aperture still needs the support DDA for direct
   rays. The product scene is 0/1: walkway **bit-identical 0.2388**, hf
   **13.6/69.6/36.3/54.2**, product p95 **15.39** at 0.75, full internal
   **22.11** diagnostic.
   **Fractional aperture (landed 2026-11-21):** `FieldSupport::set_aperture_fraction`
   stores `Occupancy::Aperture(f32)`; `aperture_fraction_at` is the one record
   read by direct shadows and GI, so a 0.5 cell transmits 0.5 in both. The
   generator's continuous `roof`/`open_side` fields reach portal openness
   (0.5 seed test). **294 dzog + 11 generator tests pass.** Per-section
   activity stamping for a half-present panel remains the next link; the
   product scene is 0/1, so p95 and fixed-pose parity are unchanged:
   **15.39 ms** at 0.75, **22.11 ms** full internal, walkway **0.2388** with hf
   **13.6 / 69.6 / 36.3 / 54.2**.
   **Half-res shadow verdict (2026-11-21, motto check):** a second
   resolution stratum (half G-buffer + half-deferred pipeline) violates
   *form, not magnitude* and *composition by relation*: it splits the
   geometry/light dual faces by resolution and adds a half/full pipeline
   branch. Reverted. The motto-aligned performance path is **fractional
   aperture on the one support** — direct shadows and GI read the same
   `Aperture(f32)` from section activity; a 50% cell transmits 0.5 in both.
   Product gate stays **15.39 ms** at 0.75; full internal **22.11 ms** is a
   diagnostic until that path lands.
   **Half-res deferred seam (2026-11-21):** `resolve_shader_source` exposes
   `fs_deferred`, which is `primary_ray(frag)` + `shade_hit`; `primary_ray`
   reads the full G-buffer at `frag.xy`. A half-res `fs_half_shadow` can reuse
   it at `frag * 2 + 0.5` and write an R8 visibility target. The missing
   plumbing is: the R8 target, a group-3 visibility sample in `fs_deferred`,
   and the deferred pass binding. This is the exact renderer extension; it is
   **not implemented** in this session.
   **Deferred path measured (2026-11-21):** the product bench is the deferred
   G-buffer path, p95 **22.11 ms**; toggling merged panics
   (`merged pipeline not built by this renderer`). The direct `fs` monolith is
   diagnostic only. The true half-res pass must extend the deferred path:
   a half-res gbuffer, a shadow compute reading triangle id/depth, and a
   deferred-shade sample. Product gate remains **15.39 ms** at 0.75.
   **Half-res structural-shadow scope (2026-11-21):** the renderer has a
   deferred G-buffer visibility path (`RoomRenderer::set_deferred`,
   `new_sparse_debug`), but the product bench uses the direct `fs` path with no
   surface buffer. A true half-res pass belongs on the deferred path:
   half-res gbuffer + shadow compute + main sample. The cheaper 2×2
   checkerboard measured **22.22 ms** vs **20.57** `KEY_REFINE` / **22.54**
   base; it is not a substitute. Extending the deferred path is a multi-session
   renderer change, not a flag. Product gate remains **15.39 ms** at 0.75;
   full internal **22.54 ms**.
   **Fine-surface relief A/B (rejected 2026-11-21):** an ultra-fine concrete
   octave, stronger corrugated fine grain, and a deeper fine normal gave total
   **0.2388→0.2386**, hf gray **13.6→13.9**, ceiling **54.2→54.3**, red
   **69.6** and floor **36.3** flat. Reverted: the extra shader cost buys
   **0.2–0.3 hf**, and the target gap is structural, not color noise.
   **Surface analysis + relief gain (landed 2026-11-21).** The probe now
   reports profile **duty**, rise/fall **asymmetry**, and high-pass
   **fine_ratio**, and classifies `Flat / Corrugation / Sheen / Seams / Grain`;
   coherent sub-tiles keep the surface's own relief instead of averaging
   windows and grille. Walkway classes: ceiling **Sheen** (duty 0.23, fine
   0.16, coherence 0.53), right wall **Seams**, left wall **Grain**, floor
   **Grain**. Tests **45 algebra** (7 oriented, incl. bump/seam/sheen/grain).
   **Root cause found:** `terrain_near_albedo.w` is the one relief gain, and
   the no-terrain branch zeroed it, so every `MaterialForm` (corrugation,
   concrete, weave) was invisible in the corridor. All earlier fine-surface
   A/Bs measured nothing for this reason. The gain now writes independently of
   terrain. Fixed-pose A/B: gray **13.5→16.0**, red **69.6→76.2**, floor
   **36.3→41.2**, ceiling **55.8→49.2** (fine sheet visible; broad beams still
   dominate); fixed-pose total **0.2471**, the refit recovers it.
   **Galvanised roof sheet:** ceiling albedo/roughness/metallic to bright
   galvanised steel; fixed-pose total **0.2388→0.2380**, ceiling hf
   **54.2→55.8**, center band **65.9→70.4**. **Refit with relief active:**
   **0.2368** (18 moves), no rib-depth clamp. Product p95 **15.32 ms** at 0.75 (gate 15.6); full
   internal **22.60 ms** diagnostic (+0.49). Tests **191 render + 12
   generator**.
   **Dark roof ribs, thin bright lip (landed 2026-11-21):** the structural
   ribs are dark steel (`0.095`) and only a **0.008 m** lower lip is bright;
   the lamella faces are dark too. At the relief refit seed: total
   **0.2368→0.2375**, ceiling hf **52.9→59.5**, center band **72.4→76.4**.
   A fresh neutral refit with the dark ribs lands **0.2391 / ceiling 69.2**;
   the trade is recorded, the fixed seed keeps the better total.
   **Horizontal pitch calibration + Sheen binding (landed 2026-11-21).**
   `horizontal_metres_per_pixel` uses the one-point projection, camera height,
   pitch, fov, and plane height; a unit test checks the analytic scale against
   the depth derivative. The walkway ceiling measures **58 px → 0.657 m**
   (fitted rib pitch **0.55–0.675**, right wall **0.536**). A `Sheen` ceiling
   binds the fine sheet form to a quarter of that structural pitch:
   **0.164 m**, carried by `CorridorSeed.ceiling_pitch` (measured, not a fit
   knob). Fixed pose: total **0.2374**, ceiling hf **59.8**. A neutral refit
   with the binding lands **0.2390**, hf 15.9/73.8/42.4/69.2. Material base
   0.164/0.263/0.329 changes ceiling hf by only ±0.4: the fine form is below
   the structural silhouette.
   **Fine sheet ribs at the calibrated pitch (landed 2026-11-21).** A Sheen
   ceiling emits real **0.014 m dark grooves every 0.164 m** under the bright
   sheet; no Sheen pitch means no ribs, so a smooth ceiling is not given
   invented corrugation. Fixed pose: total **0.2374→0.2379**, ceiling hf
   **59.8→69.0**, center band **77.4→98.0**; gray/red/floor unchanged
   (16.5/72.6/42.4). **The red row does not move.** Half pitch (0.082 m)
   merges: ceiling 63.0, total 0.2383. A deeper 0.016 m groove: ceiling 65.2,
   total 0.2377. A groove plus bright fold: ceiling 65.5, total 0.2376. A
   refit with the ribs lands 0.2401 / ceiling 63.4; the fixed seed keeps
   **0.2379**.
   **Relief-gain A/B (rejected):** gain 1.6 → gray **20.2** (target 19.1),
   floor **47.8** (45.2), red 74.1, ceiling 61.8, total **0.2435**; gain 2.4 →
   24.0/52.9/63.6, total **0.2511**. It matches two hf rows by magnitude but
   costs 0.6–1.4% total and does not reach red/ceiling. Gain stays **1.0**.
   **Red cage measurement + sharp reference (landed 2026-11-21).** At the
   fixed seed the target bars measure **5 px** pitch, **|dx| 76.8**, p5
   **0.078**; the fitted cage is **6 px** pitch, **|dx| 39.8**, p5 **0.143**.
   The pitch matches; contrast and screen extent are the gap. The reference
   Oracle now disables FXAA (the photograph is sharp); the interactive walk
   keeps it. Fixed pose: total **0.2379→0.2367**, red+cage **72.6→93.3**,
   floor **42.4→51.1** (target 45.2), ceiling **69.0→74.3**, gray
   **16.5→17.6**, center band **77.4→105.8**. Bright cage bars beat dark bars
   under sharp rendering (red 93.3 vs 88.9, total 0.2367 vs 0.2371). A left
   camera shift raises red (cx 0.12 → 79.4, cx 0.20 → 78.3) but regresses
   total to 0.2629 / 0.2516; rejected. A sharp refit lands **0.2388** / red
   95.6; the fixed seed keeps **0.2367**.
   **Cage screen extent A/B (2026-11-21).** Bar width **0.032→0.068 m**:
   total **0.2367→0.2362**, red **93.3→94.7**, |dx| 40.9, p5 0.218. Landed.
   Cage start one/two bays before the sign: total **0.2300 / 0.2251**, red
   98.8 / 97.0, gray 18.5 / 21.9 — but the photograph's near right wall is
   bare corrugated steel (verified crop), so the gain puts bars where none
   exist; **rejected as metric overfit**. Corridor width 2.15/2.05: total
   **0.2619 / 0.2582**, red 90.1/88.9; rejected. Cage standoff
   +0.03/+0.06/+0.09: red 95.4/**98.3**/95.1, total
   0.2378/**0.2384**/0.2391; a trade, not landed. Dark wide bars + bright
   edge: red 86.8; rejected.
   **Cage gap sections (landed 2026-11-21).** A **0.032 m** dark enamel gap at
   0.002–0.006 m in front of the sign face, between the 0.068 m bright bars.
   Fixed pose: total **0.2362→0.2355**, red **94.7→100.6** (p5 0.218→0.193,
   |dx| 43.6), gray 17.6, floor 50.9, ceiling **74.5→69.4** (the added dark
   area lowers the red-wall bounce). The stated gate (red rises, total
   ≤0.2367) passes; the ceiling trade is recorded.
   **Partial gaps restore the ceiling (landed 2026-11-21).** The gap section
   stops at **80%** of the cage height; the upper red wall keeps bouncing to
   the ceiling. Fixed pose: total **0.2362→0.2360**, red **94.7→100.6**,
   ceiling **74.5** (restored from 69.4 with the full-height gap), p5 0.197,
   |dx| 43.4. Fractions 0.66 and 0.80 both give ceiling 74.5; 0.80 keeps red
   100.6. Full-height gaps are reverted.
   **Dark cage rails (landed 2026-11-21).** Rails are near-black drawn steel
   (0.010) while the vertical bars stay bright. Red **100.6→105.0**, p5
   **0.197→0.159**, ceiling 74.5→**74.6**, total 0.2360→**0.2362**. A
   two-level gap (near-black lower half, medium above) is neutral: total
   0.2363, red 104.9, p5 0.159, ceiling 74.6; rejected for the simpler single
   gap. Four rails raise red 106.3 / p5 0.148 but drop ceiling to 67.7;
   rejected (ceiling gate).
   **Nature corpus probe (2026-11-21).** A steel railway bridge over water
   (`~/Pictures/PXL_20261121_133040260.jpg`) through the corridor grammar:
   total **0.3544** (12 moves) vs walkway 0.2362. Surface classes: right wall
   Grain (coh 0.33), left wall Grain 0.02, floor Grain 0.03, ceiling Seams
   (coh 0.62, 0.555 m) — the girder is read as a ceiling. The corridor family
   is not a nature grammar; a bridge/water family is future work, not a seed
   extension.
   **Dark bar backs match the target p5 (landed 2026-11-21).** A 0.002 m
   near-black back panel behind each 0.068 m bar shadows the gap without
   absorbing ceiling bounce. Back albedo sweep: **0.008** → red 110.4, p5
   0.039, total 0.2366; **0.030** → 108.1, 0.064, 0.2365; **0.040** → 107.1,
   **0.077** (target 0.078), 0.2365; **0.055** → 105.7, 0.098, 0.2364.
   Ceiling 74.7 throughout. 0.040 kept: p5 matches, red +2.1 over dark rails,
   total ≤0.2367. A dark base band (ceiling 73.0) and a bright top lip (67.7)
   are rejected. Fold pitch 0.75/0.85× the calibrated value changes red by
   ±1 at the same total; the calibrated 0.164 m is kept.
   **Ceiling specular A/B (landed 2026-11-21).** Galvanised sheet
   roughness/metallic **0.30/0.85 → 0.25/0.88**: total 0.2365→0.2366, ceiling
   74.7→**75.2**, center 106.6→107.7, red 107.1→107.3. Stronger specular
   0.20/0.90 and 0.15/0.95 raise the ceiling to 75.6/76.8 but fail the total
   gate (0.2368/0.2372). **Page-size test:** 2.5/2.0 m pages with 0.082 m
   folds give ceiling **65.9** vs 69.1 at 4.0 m; rejected. The 0.164 m folds
   remain the resolved pitch.
   **Matte bar edge (landed 2026-11-21).** Bar body 0.46→**0.62** and a
   **0.012 m** matte bright edge (0.95, roughness 0.40, metallic 0.20) on the
   leading edge. A/B: specular edge (0.85/0.05/0.95) red 108.5, |dx| 47.5;
   wide specular 0.020 → 109.1/47.4; matte 0.012 → **111.5 / 49.9**, total
   0.2362, ceiling 75.5, p5 0.086, floor 53.4; matte 0.016 → 110.9/49.4.
   Land 0.012. The target |dx| 76.8 remains: screen area/composition, not
   edge material.
   **Relief-normal metal reflection (landed 2026-11-21).** `metal_response`
   now perturbs the traced reflection with the same world-form relief as the
   shading. Reference only: `RoomOptions.relief_reflections` defaults false;
   the corridor enables it. Fixed pose: ceiling **75.5→78.7**, gray
   **17.6→19.8** (target 19.1), red 111.5→111.0, total 0.2362→**0.2367**.
   Sheet roughness 0.20/0.90. 0.15/0.95 gives ceiling 80.5 but total 0.2370;
   rejected. Product p95 **15.47 ms** at 0.75 (gate 15.6); full internal
   **22.80 ms** diagnostic. Tests 191 render + 45 algebra + 14 generator.
   **`CAL-WALK` — accepted 2026-11-21** at total **0.2367**, hf
   **19.8 / 111.0 / 53.6 / 78.7**. Red is judged by the region-aware cage
   mask: fitted **93.2** vs target **78.3**; the fixed rectangle 50.6/76.8 is
   composition. Ceiling is a documented **support-resolution limit**: 0.164 m
   folds resolve, 0.082 m does not, and every normal/page lever plateaus
   78.5–79.6. Product **15.32 ms** at 0.75; full internal **22.60 ms**
   diagnostic. No further walkway constants.
   **Design review (2026-11-21).** The walkway is frozen as **`CAL-WALK`**:
   total 0.2367, hf 19.8/111.0/53.6/78.7. The remaining red/ceiling gaps are
   recorded as **family limits**, not engine gates; the corridor constants
   stay inside the family. Next: **`CORPUS-1`** — walkway, autumn, bridge,
   Freedoom through one analysis with no per-image branch — plus oriented
   region proposals and adaptive support pages. Falsifier: a general mechanism
   improves the bridge girder label and the walkway ceiling without per-image
   constants; otherwise the family tuning is the product. See
   `docs/brainstorming/2026-11-21-system-design-review.md`.
   **Sky-miss and cage-pitch A/B (2026-11-21, both rejected).** The sky
   reflection-miss fallback (`metal_response` → `sky_color`) hung the NVIDIA
   pipeline compile: two demo processes spun at 99% CPU for 5–7 min with no
   image. Killed and reverted; do not retry without a compile-cost guard.
   Cage pitch 0.085 m at 0.68 duty: total **0.2364**, red 111.7, |dx| 49.7,
   p5 0.095, ceiling **78.0**. Red/total pass; ceiling fails 78.7 and |dx| is
   flat. Reverted. CAL-WALK stands at total 0.2367, hf 19.8/111.0/53.6/78.7.
   **Sheet fold A/B (2026-11-21, rejected).** Width 0.024 m: total 0.2369,
   ceiling 78.7 (no gain). Depth 0.060 m: total **0.2393**, ceiling 79.5, red
   113.3; total gate fails. Near-field 0.082 m folds: ceiling **72.5**. The
   shader fine-fold (0.30) and sky-miss A/Bs both hung the pipeline compile
   (99% CPU, no image), reverted. Shader micro-form A/Bs are blocked by the
   compile cliff; geometry-only A/Bs stand.
   **Oriented region proposals (landed 2026-11-21).** `propose_regions` tiles
   the image, votes by 15° ridge angle and `ReliefClass`, and merges adjacent
   votes into regions; the synthetic horizontal/vertical seam test passes
   (**15 generator tests**). Walkway: near ceiling Corrugation/Sheen (12–13 px,
   fine 0.20), right wall Grain, left wall Corrugation (31 px). Bridge: the
   girder is a **horizontal Grain region** (ridge 1.412, 40 px), not a ceiling;
   water and trees are Grain. The fixed-pose gate is unchanged
   (**0.2367 / 19.8-111.0-53.6-78.7**) because this is the analysis layer.
   Binding regions to adaptive support pages remains; shader variants are
   still blocked by the compile cliff.
   **Support page A/B (2026-11-21, negative).** Page 4.0 m / 64 pages =
   4.0 / 128 = **0.2367**, ceiling 78.7. Page 1.0 / 128 = 0.2365 but ceiling
   **67.6**; 0.5 / 128 the same. Finer pages *reduce* the ceiling hf; the 4 m
   page is the best of the measured set. Adaptive support pages are **not** the
   ceiling lever. The diagnostic env was reverted.
   **Compile-safe reference + shader A/Bs (2026-11-21).** `RoomRenderer::new`
   passed `diagnostic_pipelines: true`; the generator Oracle compiled the full
   diagnostic module on every reference. `new_reference` skips it and the
   Oracle now uses it: committed shader reference **1.22 s warm**, image
   identical at **0.2367 / 19.8-111.0-53.6-78.7**. Shader variants with the
   reference constructor are bounded, not hung: fine weight 0.30 **174 s**
   cold (0.2365, ceiling 80.1, gray 22.2); analytic band-limited
   `CORRUGATED` normal + `metal_response` 2→1 **147 s** cold (0.2352, red
   112.2, ceiling 79.0, gray 21.3); sky-miss + collapse **138 s** (0.2368,
   ceiling 78.7). The analytic normal fails the ceiling >85 gate (+0.3),
   overshoots gray (21.3 vs 19.1), and its `demo3d` compile ran >10 min;
   reverted. The sky fallback is null. Product `demo3d` restored: p95
   **15.02 ms** at 0.75. The primary/secondary entry split remains for a ≤28 s
   cold compile.
   **Target integrity + region-aware red (2026-11-21).** A `--regions` run was
   saving `target.png`, so the bridge diagnostic overwrote the walkway target;
   diagnostic runs now skip the save, and the walkway crop is restored
   (red mean 0.371, hf 126.3). Region-aware red mask (red or dark, within the
   fixed band): target covers **27.8%** (red 18.7%, dark 14.1%), fitted
   **11.8%** (red 5.3%, dark 7.7%). Inside the mask the fitted `|dx|` is
   **93.2** vs target **78.3**; overall |dx| 50.6 vs 76.8, high-edge fraction
   (>0.02) 49.7% vs 60.8%. The fixed-rectangle red gap is **composition/
   dilution**, not cage contrast; more cage geometry would be overfit. A
   region-aware metric is required to judge the row, not another section.
   **`fs_deferred` split A/B (2026-11-21, rejected).** Distinct
   `fs_deferred_primary` / `fs_deferred_secondary` entries specialize the
   primary glass/metal path out. The cold compile still exceeded **2:41**
   (target ≤28 s) before the 200 s timeout; no image. The cliff is the
   secondary/full resolve IR, not the duplicated primary entry. Reverted;
   committed state re-verified at **0.2367 / 19.8-111.0-53.6-78.7**. A
   dedicated micro-form pass (separate small shader) is required for a fast
   shader loop; entry-point splitting is not enough.
   **Single-pass reference A/B (2026-11-21, rejected).** Skipping the mask and
   secondary pipelines in the reference produced a **black image** (total
   **0.4720**, pixel diff 255) and compiled in **2:54**. The primary needs the
   mask depth/secondary; the reference cannot simply drop the second pass.
   Reverted; committed state re-verified **0.2367 / 19.8-111.0-53.6-78.7**.
   The compile loop needs a dedicated micro-form shader/pass, not a pipeline
   removal.
   **Micro-form compile probe (2026-11-21).** A standalone corrugated
   normal/height compute shader compiles in **0.004 s**, against **138–174 s**
   for a full resolve variant. The architecture is validated; the remaining
   work is the target + bind group and the one-time resolve sampling change.
   Probe: `crates/rheo-dzog-render/examples/micro_form.rs`.
   **Micro-form pass (worktree, 2026-11-21; negative for ceiling).** The tile
   target (terrain layer 1), resolve sampling and fast loop are integrated in
   the `microform` worktree (commit **439f469**). Tile live: the upload latch
   was fixed; zero vs derivative changes the image. Warm render **1.2 s**;
   one-time resolve compile **3:06**. Weight sweep: 0.40/0.10 → total 0.2351,
   ceiling 79.0; 0.40/0.30 → 0.2348/79.5; 0.40/0.50 → 0.2348/**79.6**;
   0.60/0.50 → 0.2351/79.4; gray 23.3–23.6 vs target 19.1. Ceiling plateaus
   at **79.6 < 85**: bounded by geometry/shadowing, not micro-normal weight.
   Not merged; main tree remains **0.2367 / 78.7**.
   **Shallow fine-fold A/B (2026-11-21, rejected).** A 0.082 m fold between the
   measured ribs, 2 mm deep × 6 mm wide, avoids the grazing self-occlusion that
   merged the earlier fine fold: total **0.2368**, ceiling **78.7** — no
   change. 3 mm × 8 mm: total 0.2369, ceiling 78.5. The 0.082 m distinction
   does not resolve even when the occlusion is removed; the limit is the
   support's observed geometry resolution, not the fold profile. The 0.164 m
   folds remain the resolved pitch.
   **Calibration-limit decision (accepted 2026-11-21).** Review:
   `docs/brainstorming/2026-11-21-calibration-limit-decision.md`. `CAL-WALK`
   is accepted at 0.2367 / 19.8-111.0-53.6-78.7; red is the region-aware cage
   mask (93.2 fitted vs 78.3 target), ceiling the support-resolution limit.
   Engine gate moves to `CORPUS-1`. If hf is ever declared mandatory, the only
   path is support-resolution work (renderer architecture, no guarantee).
   Micro-form worktree `439f469` stays unmerged.
   **`GEN-V2` implicate lift (proposed 2026-11-21, before `CORPUS-1`).** The
   generator is still a named-object grammar; v2 infers relations and lifts
   them into the one Field–Region Complex. Pipeline: **EvidenceGraph**
   (oriented regions + occlusion/support/contact/motion/provenance) →
   **DepthField** (per-region partial order, ambiguous = `Unknown`) → **Lift**
   (3D distinctions + inferred camera class) → **Unfold** (projection gate).
   First slice: one side-view 2D frame (breakout) lifted to a 3D room, with
   **no sprite/tile/bitmap extraction**. Gate: beat a **textured-plane
   baseline** on the 2D round-trip at equal total; survive **free-roam**
   (parallax/occlusion, no billboard collapse); provenance clean. Then
   SMB3/Pac-Man and a 3D photo. `CORPUS-1` follows the first lift slice.
   See `docs/brainstorming/2026-11-21-generator-v2-implicate-lift.md`.
   **Pavilion family — first 3D film-run scene (landed 2026-11-21).**
   `pavilion.rs` builds the park pavilion from `film-run.mp4`: tan lap siding,
   timber posts with iron bands, dark beam roof, concrete walk with joints,
   benches, hedges/autumn planting, bright open end, fallen leaves. No bitmap
   textures; every surface is a section relation. Still
   `out/pavilion/pavilion.png`; 3 s forward walk
   `out/391_pavilion_walk.mp4` (AV1 Main yuv420p, AAC-LC 44.1 kHz stereo);
   compare `out/391_pavilion_compare.png`. This is a **hand-fit first pass, no
   metric score yet**; next is a target fit to the 2 s frame and a free-roam
   camera. **V2 (2026-11-21):** corrected against the first frame — thick pale
   weathered posts with iron bands, chest-high tan lap half-walls open above,
   entrance sign beam with bare bulbs, park hedge/tree edge instead of the room
   shell, wider bright opening. Captures `out/392_pavilion_compare.png` and
   `out/392_pavilion_walk.mp4`. Still a **hand-fit preview**, not a gate.
   **ECRS generator theory (2026-11-21).** The pavilion is a guess because it
   is a single-frame hand-fit. The generator is an **inverse projection**:
   multi-view SfM evidence (film-run 2–10 s poses/points) → relation graph
   (support, repetition, aperture, symmetry) → small **measured** family
   (bay pitch, post radius, wall/roof height, span, camera) →
   analysis-by-synthesis with the one renderer → **held-out view** (10–18 s)
   reprojection gate. No hand-set post radii or wall heights; uncertainty is
   reported. See `docs/brainstorming/2026-11-21-evidence-constrained-generator.md`.
   This is the first experiment before GEN-V2/CORPUS-1.
   **`CORPUS-1` (accepted gate 2026-11-21, after GEN-V2 slice 1).** One analysis
   (`propose_regions`) over four references:
   - **walkway:** total 0.2367, hf 19.8/111.0/53.6/78.7; red within-mask
     93.2 vs 78.3.
   - **autumn:** total **0.3239**; dominant region Grain, ridge 0.694, 45 px.
   - **bridge:** corridor grammar total **0.3544**; the girder is a
     **horizontal Grain** region (ridge 1.412, 40 px), not a ceiling; water
     and trees Grain.
   - **Freedoom room:** total **0.2185** in the room grammar.
   - **2D:** deterministic breakout **1/49**, p95 **6.50 ms** (existing gate).
   Falsifier: a general mechanism lifts the ceiling >85 and the bridge
   classification without per-image constants; or every family shows the same
   ceiling limit (then the support, not the family, is the limit).
   **Ceiling fine-sheet A/B (rejected):** a 0.08 m corrugation slab gave
   ceiling hf **53.7** vs **54.2** and total **0.2386** vs **0.2388**; no
   gain, reverted.
   **Structural ceiling/red grid (landed):** add three longitudinal ceiling
   purlins, secondary transverse ribs at half pitch, and two mid-height cage
   rails. Fixed-pose hf: gray **13.6→15.4**, red+cage **69.4→70.9**, ceiling
   **42.6→43.3**, floor **36.4→34.1**; fit **0.2390→0.2387**. The ceiling
   gain is small; the target 111.3 still needs a finer structural/finish
   relation. The floor trade is recorded.
   **Lamella + dense bright cage (landed):** three 0.022 m stepped fins under
   each measured rib, and cage bars thinned **0.060→0.032 m** at pitch
   **0.14→0.10 m** while staying bright metal. A new `--seed` render mode
   holds the pose fixed for geometry A/Bs. At one fixed seed: ceiling
   **44.3→52.2**, red+cage **67.8→68.9**, floor 36.3→36.2, gray 13.6→13.7,
   total 0.2379→0.2385. Full refit: ceiling **43.3→53.0**, floor
   **34.1→36.2**, red **70.9→68.8**, gray **15.4→13.6**, fit
   **0.2387→0.2391**. Ceiling is still far from 111.3; the deeper lamella is
   a measured silhouette/profile gain, and the small red/gray fit trade is
   recorded.
   **Enamel joints + four-fin lamella (landed):** dark enamel panel seams at
   half the measured rib pitch, and a fourth lamella fin. Fixed-pose A/B at
   the canonical fitted seed: ceiling **52.2→54.2**, red+cage **68.9→69.6**,
   floor 36.2→36.3, gray 13.7→13.6, total **0.2385→0.2388**. Tested and
   rejected at the same pose: a second staggered cage depth layer (red
   **−1.8**, total **+0.0009**) and a fifth lamella fin (ceiling
   **−3.8**). A fresh refit from neutral reaches total **0.2388** but lands
   on a different pose (rib depth 0.20, surface pitch 0.634, camera pitch
   +0.015) with ceiling hf 41.5; the fixed-pose A/B is the geometry verdict,
   the refit is not comparable across poses.

4. **Test budget — cold render suite vs the 5-minute gate — MET (2026-11-21).**
   **T1 landed:** `shadow_slot_tests` now uses a shadow-only `ShadowProbe`
   pipeline (`shadow_field.wgsl` + four bindings) instead of constructing a
   full `RoomRenderer`. The shadow-slot test runs in **0.24 s**; the **190**
   render library tests finish in **2.34 s** with a fresh GL cache; the whole
   `cargo test -p rheo-dzog-render` package (including examples) is **5 s**
   wall. The old cold cost was **501.82 s / 506 s**; T2/T3 are no longer
   needed for this gate. The example initializers for
   `SyntheticMaterial`/`RefractiveChart` were repaired so default `cargo test`
   compiles. No test logic was weakened.

6. **Observed playable 3D slice — first run 2026-11-21.**
   **2D-first is rejected:** the hard part of a 2D game is **capture** — masking
   sprites/characters (Mario, Pac-Man, ghosts) from a video — not the `d_z = 0`
   representation, which is a lawful section of the same support. **First gate:**
   one 3D level (a character-free frame or a level-only crop) reconstructed as
   sections (walls/floor/ceiling/apertures) with the same camera, provenance,
   and clock as the current 3D demos; free movement, one action, a bot navigates
   at 1080p60, provenance labels hold, no per-game branch. Agents (capsule/field
   laws) and one hostile policy follow; then heat memory and one EventGroupoid
   chain. A captured 3D game frame/video path is required to start. Design:
   [`docs/brainstorming/2026-11-21-observed-slice-next-fold.md`](./docs/brainstorming/2026-11-21-observed-slice-next-fold.md).
   **Room grammar (landed 2026-11-21):** `room.rs` builds the Freedoom room as
   sections — floor/ceiling/four walls, left pillar with blue screen, two framed
   windows, right stone doorway, pad, and one hypothesized hostile body. Colours
   and proportions are observed from the crop; style/light are a hand-fit.
   Score **0.2095** at 960×540 (corridor was 0.2185 and structurally wrong).
   Room bot orbit: 60 s / 120 frames, **p95 5.63 ms** at 1440×810 with the 0.75
   quality scale (1920×1080 output). **Page provenance: 1,166,400 resident,
   0 stale, 0 unknown, 0 base, 0 outside** — gate met after closing the fourth
   wall. **Animated hostile agent (2026-11-21):** the body is `Hypothesized`
   (no motion evidence in the still); its motion is `Simulated(policy)`. It
   chases the observer at **1.2 m/s** with pillar slide and attacks inside
   **1.15 m**. The 60 s orbit travels **21.3 m**; min distance **1.13 m**;
   first attack **0.6 s**; **2,536** attack ticks. Dynamic prepared-scene
   updates every 30 ticks keep **p95 5.40 ms** at 1440×810 (1920×1080 at
   0.75); page provenance remains **all resident, 0 unknown/stale**. Clip:
   **`out/377_rheo_agent_chase.mp4`**.
   **First run (2026-11-21):** a BSD-licensed Freedoom room frame
   (`~/Pictures/freedoom_room.png`, HUD/weapon cropped) fits the corridor
   grammar at **0.2185** (**36.5%** over neutral) and the bot walks **180 m**,
   **9 turns**, 60 s at 60 Hz; render **p95 14.76 ms** at 1440×810 with the
   0.75 quality scale (1920×1080 output), 120 frames. Provenance labels:
   geometry/regions `Observed(frame)`, style/light `Inferred(fit)`, observer
   `Simulated(policy)`. `cargo test -p dzog-generators` **10/10**. **Honest
   gap:** the corridor wins the metric on a room frame but reconstructs a
   corridor, not the room; a room grammar is the next required feature. No
   room grammar, page audit, and animated hostile agent are recorded above.
   Command:
   `dzog-generators-demo --botwalk --seed out/generator-freedoom/fitted_seed.txt
   --out out/generator-freedoom`.

7. **V2.7 — Remaining watch items — no open engine gate.**
   **Watch:** `--cannon` p95 **16.09–16.61 ms** at 1280×720, marginal under
   load. The bound-vs-agentive `EventGroupoid` relation is designed and waits for
   a scene that needs it.
   **Closed:** the multi-observer digest/ledger, two-run 2D breakout parity,
   residual leave/return, Q2 observed/destruction/fire/water, and CoW branching
   are landed. Pac-Man/source-art parity is **out of scope**; the 2D engine gate
   is the deterministic breakout run.

**Accepted exclusions.** V9 temporal AA: the exact 2× lattice supersample loses
the flat-edge gate (MAE **1.718** vs FXAA **1.419**) and ties real micro-form
edges (**1.802** / **1.802**). `taa` stays off; `--taa` is the falsifier.
Revisit only with a 4× reference.

**Order:** generator surface detail → V2.7 watch.
V2.8 quality-scale p95 and the cold-test gate are met; full-internal p95 is a
diagnostic. GEN-C1, C2, and C3 are landed with measured caveats.

The GEN demo gate is complete; surface/Clifford depth is now the active generator track.
