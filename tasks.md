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

1. **GEN — Image-constrained procedural worlds — in progress.**
   **Crate:** `crates/rheo-generator`; paper
   [`docs/generator.md`](./docs/generator.md).
   **Goal:** a reference screenshot constrains a procedural generator graph.
   Generators split regions and bind materials, emitters, and media; the user
   composes nodes until the Dzog render matches the image. The output is an
   authored `RoomScene` / Field–Region Complex — no bitmap textures, no imported
   static models.
   **Reference:** `/home/jdunlap/Pictures/PXL_20261121_134809284.jpg`
   (corrugated container walkway: ribbed ceiling, window bays, red sign wall,
   concrete slabs, caged lamps).
   **Demo:** `rheo-generator-demo`. Without `--target` it renders a hidden
   reference seed through the same generator and recovers it (plumbing
   self-consistency); `--target <photo>` fits a real image.
   **Metric:** `MAE(rgb) + MAE(sobel) + chroma distance` at 320×180; the final
   frame at production size.
   **Fit:** derivative-free coordinate descent with shrinking steps, then a
   local random pass. Every parameter is labelled `Observed`, `Inferred`, or
   `User`; the fit never upgrades an inference.
   **Gate:** fitted metric improves over the neutral seed; deterministic seed
   round-trip (same seed → same scene → same pixels); `target`, `initial`,
   `fitted`, and `compare` images plus an MP4 in `out/`; `cargo test -p
   rheo-generator` green; no texture asset and no second renderer.
   **Status (2026-11-21):** first real-photo fit landed.
   `rheo-generator-demo --target
   /home/jdunlap/Pictures/PXL_20261121_134809284.jpg --passes 1`:
   initial total **0.3416** -> fitted **0.3224** (**+5.64%**, 6 accepted moves:
   rib_pitch, sign_r, sign_g, camera_height, camera_yaw, lamps). Fit at
   320×180; final 960×540; `out/generator/{target,initial,fitted,compare}.png`
   and `metrics.txt`; checkpoint `out/353`. Cold renderer compile **6:52**;
   warm fit about a minute.
   **Visual gap:** the corridor still exposes a default brick room shell and a
   panel-material binding mismatch at the left openings. Next: remove or
   override the base shell and bind the panel materials, then re-fit. The fit
   metric is real; the scene assembly is not yet the photograph.

2. **V2.8 — Realism follow-ups — open.**
   **Requires:** (a) a clean table-wood material — the table pose reads a plain
   dark slate slab; extend the shared per-board shade, grain, joint cavity, and
   wear relations to boards; (b) true silhouette chips via brick-section
   geometry — a seeded chip field on the brick section, not a material-form
   normal, so the outline breaks at grazing incidence.
   **Gate:** fixed-pose A/B through `--realism` with an objective
   edge/contrast/noise metric plus human review; chips change the silhouette;
   wood reads as boards at 0.5 m; p95 ≤15.6 ms; zero texture assets; no
   material-name branch.
   **Evidence:** brick high-pass std **2.85 LSB**, mortar outer **13.2 LSB/px**,
   floor grout **6.4 LSB/px**. The brick and floor silhouettes are still straight
   shell edges; the cannon hole is the only real break.

3. **Test budget — cold render suite vs the 5-minute gate — open.**
   **Requires:** the cold render suite is **388 s**, dominated by
   `shadow_slot_tests::two_shadow_lights_write_distinct_visibility_slots`
   constructing a `RoomRenderer` and compiling the pipelines through the NVIDIA
   JIT; warm is **1.91 s**. Add a shadow-only constructor/extraction harness so
   GPU tests warm the shader cache once in-process, or shard the GPU tests.
   **Gate:** default `cargo test` completes under **300 s** cold with no killed
   suite; warm render suite unchanged; no test logic weakened.

4. **V2.7 — Remaining watch items — no open engine gate.**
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

**Order:** GEN → V2.8 wood/chips → test cap → V2.7 watch.
