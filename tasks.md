# Tasks — dzog3d

> Fresh task list started **2026-12-21**.
>
> **Last archive:** [`docs/tasks-archive-2026-12-21.md`](docs/tasks-archive-2026-12-21.md) (3,930 lines — Holomovement v2 / E1–E4k checkpoint, contact-field probes, and prior resume state through `d707b800`).
> Earlier archives:
> - [`docs/tasks-archive-2026-12-19.md`](docs/tasks-archive-2026-12-19.md)
> - [`docs/tasks-archive-2026-12-17.md`](docs/tasks-archive-2026-12-17.md)
> - [`docs/tasks-archive-2026-12-13.md`](docs/tasks-archive-2026-12-13.md)
>
> Design truth: [`docs/whitepaper.md`](docs/whitepaper.md). Theory source: [`../The_Undivided_universe.md`](../The_Undivided_universe.md).

## Current focus — `./demo3d.sh` native-room Active Information showcase

### Completed (2026-12-21)
- [x] **Native-room Active Information toggle (`Space`)** in `crates/dzog-play/src/demo3d/{showcase.rs,scene.rs,window.rs,mod.rs}` — replaced the removed double-slit apparatus with overlays directly on `demo3d`'s own physics (no clutter, instant toggle, zero complex rebuild):
  - Snell refraction rays (`n = 1.50`) from the pendant spotlight through the green glass sphere onto the floor caustic pool.
  - 6×5 cloth target strain needles responding to `cloth_hits`.
  - Cyan flow streamlines across the hall.
  - Low hovering Chladni nodal swarm (`SwarmField`, `p -= α∇S`) with `-∇S` guidance ticks.
  - HUD via `PresentationRecord::screen` (title, `PRESS SPACE` prompt, top-right live FPS/ms meter with cached font bytes).
- [x] **Foreground dynamic capsule visibility fix** (`crates/rheo-dzog-render/src/room.wgsl`, `trace_mode`): primary rays compete dynamic capsules/spheres by distance against observed mesh leaves instead of discarding them behind background walls; non-primary observed leaves keep precedence.
- [x] **Textured observed panel provenance & slot fix** (`crates/rheo-dzog-render/src/room.rs`, `room.wgsl`): textured observed panels enter `material_pool` with `Origin::Observed` / `ProducerRelation::ObservedEvidence`, and `surface_form_for_hit` resolves `hit.tex` when `hit.synth` is unset.
- [x] **Glass refraction & chrome reflection in fast resolve path** (`crates/rheo-dzog-render/src/room.wgsl`, `shade_primary_hit`): loop-free single-bounce `fast_bounce_color()` handles both `hit.kind == 7u` and tessellated `hit.kind == 9u` transmissive glass (works even when `room.spheres` is empty) and `metallic > 0.5` chrome reflection without triggering the `DZOG_DEFERRED_SECONDARY=1` NVIDIA JIT stall (>180 s).
- [x] **397× faster `update_inner` / 64× faster showcase FPS** (`crates/rheo-dzog-render/src/caustic.rs:set_lights`, `room.rs:14302`): preserve cached `self.caustic_charts` on light-flicker updates and linearly rescale `ChartBoundary::Lens` radiance when only intensity/color changes.
  - Measured (`--showcase-bench`, `--profile fast`): `1920x1080` went from `upd 1144.8 ms`, `total 1249.7 ms` (**0.8 FPS**) to `upd 2.90 ms`, `total 19.47 ms` (**51.4 FPS** off) / `upd 3.26 ms`, `total 21.15 ms` (**47.3 FPS** on).
- [x] **Showcase lighting restored** after `0083980a` (`field_gain: 2.4`, `ambient: [0.075, 0.070, 0.068]`, `exposure: 1.15` in showcase mode; `Scene::new()` untouched).
- [x] **Verified baseline**:
  - `target/fast/demo3d --fixture`: passed (`1280x720 p95 3.81/3.81 ms`, `delta 0.55`, `parity 0 px chroma 0`, `base 0 px`, `stream 0 px chroma 0`, `leave/return clean 0 px / 0 chroma`).
  - `cargo test --profile fast -p rheo-dzog-render --lib caustic::tests`: 18/18 passed.
  - `cargo test --profile fast -p rheo-dzog-render --lib carrier_registry_tests`: 3/3 passed.
  - `cargo test --profile fast -p rheo-dzog-render --lib surface_form_tests`: 20/20 passed.
  - `cargo test --profile fast -p dzog-play --lib demo3d::showcase`: 3/3 passed.
  - Stills inspected: `out/1417_demo3d_native_{off,on,lens_on,cloth_on}.png`.
- [x] **Showcase polish pass (`./demo3d.sh`, 2026-12-21)** — visual & renderer review fixing the root optical/presentation defects from `out/1417_demo3d_native_*.png`:
  - **Mirror chrome sphere fixed (`room.wgsl`, `level.rs`, `scene.rs`)**: `shade_primary_hit` previously missed `hit.kind == 6u` (analytical opaque spheres from `trace_sphere`), shading the chrome ball diffuse grey with vertex pinpricks, and `level.rs` tessellated large opaque spheres at only `8×16`. Now `hit.kind == 6u || hit.kind == 7u` resolves smooth analytic mirror reflections with `refl_bias = 0.03` (zero facets/seams/pinpricks), loop-free O(1) lookups keeping NVIDIA register pressure low (`--fixture` dropped from `6.94 ms` back to `3.35 ms`). Large opaque spheres raised to `28×56`.
  - **Emerald crystal lens optical fix (`room.wgsl`, `scene.rs`)**: removed double-tinting of neutral Fresnel reflections, lowered Beer-Lambert chord attenuation (`0.72 -> 0.42`), brightened lens crystal (`ior: 1.48`, `transmission: 0.96`, `optical_density: 0.32`), and boosted showcase floor caustic peak (`280.0`).
  - **Unified `FieldPulse` wavefront (`showcase.rs`, `scene.rs`, `window.rs`, `mod.rs`)**: wired the engine's existing `rheo_dzog::pulse::FieldPulse` (`renderer.set_pulse(...)`) on the one clock when Active Information is ON (`intensity: 0.16`, `width: 0.34`, `air: 0.06`, sapphire-cyan `[0.12, 0.76, 1.0]`), radiating across brick, tile, cloth strain, volumetric dust, and the glass caustic ring.
  - **Clean single-representation Chladni swarm & Active Info craft (`showcase.rs`)**: removed murky fog-washing room point lights (replaced by one tight `r=0.28` emerald floor caustic bounce), fixed invisible static `spheres()` by rendering live dynamic zero-length `a == b` spherical capsules (`sd_round_cone`, `r=0.056`) + `-∇S` guidance ticks, added a 14-segment glowing floor caustic focus ring, refined Snell refraction rays, harmonic 7×5 cloth strain needles, curved multi-segment flow ribbons, and compact translucent editorial HUD badges.
  - **Framing, attract tour & FPS recovery (`scene.rs`, `window.rs`, `mod.rs`)**: framed hero shot at `[0.35, 1.85, 5.8]`, lowered showcase haze (`0.035 -> 0.015`), lifted showcase contrast (`ambient [0.068, 0.064, 0.070]`, `exposure 1.28`, `field_gain 2.85`), removed `add_waterfall()` (which boxed the terrace in dark brick and halved FPS `51 -> 21`), replaced pose 6 with Chladni swarm + doorway hero shot.
  - **Measured verification**:
    - `target/fast/demo3d --fixture`: passed (`1280x720 p95 3.35/3.35 ms`, `delta 2.66`, `noise 3.00`, `parity 0 px chroma 0`, `base 0 px`, `stream 0 px chroma 0`, `leave/return clean 0 px / 0 chroma`).
    - `target/fast/demo3d --showcase-bench`: `1280x720` `ren 11.42 ms` (**35.1 FPS** off) / `12.06 ms` (**41.1 FPS** on); `1920x1080` `ren 12.86 ms` (**39.7 FPS** off) / `13.73 ms` (**36.7 FPS** on).
    - Unit tests: `caustic::tests` 18/18, `carrier_registry_tests` 3/3, `surface_form_tests` 20/20, `demo3d::showcase` 3/3.
    - Stills & MP4 inspected: `out/1418_demo3d_{off,on,lens_on,chrome_off,cloth_on,swarm_on}.png` and `out/1418_demo3d_showcase_8s.mp4` (`1.9 MB`, AV1 Main `1280x720` `yuv420p` 24 fps + AAC stereo 44.1 kHz, luma `48.59..80.6` mean `60.88`, clip `0.0106%`).
- [x] **Guided 4-Act Bohm–Hiley & Clifford–Dirac unfoldment showcase (`./demo3d.sh`, 2026-12-21)** — replaced the confusing binary Spacebar dump with a progressive 5-state (`0/4..4/4`) story powered by the real `rheo-holomovement` crate:
  - Added `ChartBoundary::FieldGrid` (`RefractiveChart::from_field_grid`) in `crates/rheo-dzog-render/src/caustic.rs` and hashed `chart.phase`/`wave_frequency` in `room.rs` (`caustic_hash`) so `128×128` live `ψ`, `Q`, and classical-mixture floor holograms ride `receiver_caustic` at zero extra shader/register cost.
  - Added `rheo-holomovement` dependency to `crates/dzog-play/Cargo.toml` and wired `two_slit_psi_flux`, `quantum_potential`, `guidance`, `advect_to_screen` (18 real Bohmian paths), `DiracSpinor` (`v = j/ρ`), and `CliffordDensityElement` (`ρ = ψ_L ε ψ_R`, unitary `ρ' = T ρ T†`) directly into `crates/dzog-play/src/demo3d/showcase.rs`.
  - **Interactive controls**: `Space` cycles Acts `0 → 4` (`EXPLICATE` → `IMPLICATE WAVE (ψ)` → `ACTIVE INFORMATION (Q, ∇S) + Dirac spin helix` → `GUIDED UNFOLDMENT` → `WHOLE & PARTS TOGETHER`), `G` toggles `ψ → 2ψ` amplitude gauge proof (intensity jumps, paths stay frozen), `M` toggles Clifford–Dirac coherent `ρ = ψ_L ε ψ_R` vs classical diagonal mixture `|ψ₁|²+|ψ₂|²` (fringes collapse), `P` toggles Auto-Play story mode.
  - **Measured verification**:
    - Unit tests: `demo3d::showcase` 5/5 (incl. amplitude invariance, coherence vs mixture contrast, Dirac unit-trace preservation & `|v| ≤ 1`), `caustic::tests` 18/18, `rheo_holomovement::density::tests` 4/4.
    - `target/fast/demo3d --fixture`: passed (`1280×720 p95 3.13/3.13 ms`, `delta 2.41`, `noise 3.00`, `parity 0 px chroma 0`, `base 0 px`, `stream 0 px chroma 0`, `leave/return clean 0 px / 0 chroma`).
    - `target/fast/demo3d --showcase-bench`: `1280×720` `ren 11.54 ms` (**42.8 FPS** off) / `13.95 ms` (**37.4 FPS** on). Note: GPU briefly sat in idle P8 (`210 MHz` SM / `405 MHz` mem) during the 6-frame `1920×1080` sample.
    - Stills & 15 s story MP4 inspected: `out/1419_act{0_explicate,1_implicate_wave,2_active_info,3_guided_bohm,3_proof_2x_amp,3_proof_classical_mix,4_whole_and_parts}.png` and `out/1419_demo3d_unfoldment_story_15s.mp4` (`2.9 MB`, AV1 Main `1280×720` `yuv420p` 24 fps + AAC stereo 44.1 kHz, luma `49.69..95.35` mean `69.07`, clip `0.0123%`).
- [x] **Minimalist single-mode Projected Wave showcase (`./demo3d.sh`, 2026-12-21)** — sharpened the 4-Act sequence down to **one serene, uncluttered mode** after user review found multiple modes and expanding rings confusing:
  - Removed the competing radial `FieldPulse` rings on walls/ceiling, floating Dirac helix, cloth dashes, Snell stick bundle, and Chladni orb scatter (`crates/dzog-play/src/demo3d/{showcase,scene,window,mod}.rs`).
  - Kept one live gently-propagating `rheo_holomovement::two_slit::two_slit_psi_flux` interference wave flowing smoothly across the dark tiled floor (`ChartBoundary::FieldGrid`, 24-bin quantized travelling phase) with delicate `advect_to_screen` Bohmian streamlines and gliding particle pearls — reflected cleanly inside the smooth mirror chrome sphere.
  - Controls: `Space` toggles the projected wave ON/OFF; `G` toggles `ψ → 2ψ` amplitude gauge proof (floor brightens, paths stay frozen); `M` toggles coherent `ρ = ψ_L ε ψ_R` vs classical diagonal mixture `|ψ₁|² + |ψ₂|²` (interference bands collapse).
  - Unit tests: `demo3d::showcase` 3/3 passed (amplitude invariance, coherence vs mixture contrast, clean single-mode toggle with zero pulse/extra lights).
  - `target/fast/demo3d --fixture`: pixel parity clean (`1280×720 p95 2.94/2.94 ms`, `parity 0 px chroma 0`, `base 0 px`, `stream 0 px chroma 0`); repeat-pass timing spiked once (`19.30 ms` P-state wake).
  - Stills & 12 s serene AV1 MP4 inspected: `out/1420_demo3d_{room_clean,one_wave,one_wave_close,one_wave_mix}.png` and `out/1420_demo3d_one_wave_12s.mp4` (`4.1 MB`, AV1 Main `1280×720` `yuv420p` 24 fps + AAC stereo 44.1 kHz, luma `49.56..63.62` mean `56.0`, clip `0.1087%`).
- [x] **Pure room-native Field Optics & Matter showcase (`./demo3d.sh`, 2026-12-21)** — final polish per user choice (no double-slit wave, no mystery particles, no blooming rings):
  - Removed the double-slit wave, floor hologram, Bohmian trajectories, extra `rheo-holomovement` direct dep from `crates/dzog-play/Cargo.toml`, and `G`/`M`/`P` keys (`crates/dzog-play/src/demo3d/{showcase,scene,window,mod}.rs`).
  - `Space` now toggles **only** physically grounded overlays directly on visible room objects: Snell refraction rays (`n = 1.48`) from the real overhead spotlight bulb through the emerald crystal lens onto the floor caustic focus ring, plus live harmonic strain needles across the real blue cloth target (flaring magenta-amber when struck).
  - Clean mirror chrome sphere (`hit.kind == 6u || 7u`), clear emerald crystal lens, warm rich room lighting, and sleek minimal HUD.
  - **Measured verification**:
    - Unit tests: `demo3d::showcase` 2/2 passed (exact Snell ray trace + clean OFF / exact 78-capsule ON layout).
    - `target/fast/demo3d --fixture`: passed (`1280×720 p95 3.07/3.07 ms`, `delta 1.28`, `noise 3.00`, `parity 0 px chroma 0`, `base 0 px`, `stream 0 px chroma 0`, `leave/return clean 0 px / 0 chroma`).
    - Stills & 12 s AV1 MP4 inspected: `out/1421_demo3d_{clean,lens_rays,chrome,cloth_strain}.png` and `out/1421_demo3d_native_optics_12s.mp4` (`2.0 MB`, AV1 Main `1280×720` `yuv420p` 24 fps + AAC stereo 44.1 kHz, luma `49.59..67.04` mean `58.07`, clip `0.0124%`).
- [x] **Field-driven fabric billow/rips & brittle wall breach (`./demo3d.sh`, 2026-12-21)** — general implicate-field shell operations in `crates/rheo-dzog/src/shell.rs` (`Shell::impulse_wave`, `Shell::nucleate_tear`, `Shell::fracture_spall`) plus `scene.rs` wiring:
  - `impulse_wave` injects elastic Verlet momentum + wavestrain into unclamped cloth samples; `nucleate_tear` fails a jagged slit along the shell's strain plane and parts the lips; cloth gravity/damping stays stable (`Scene::new()` gates untouched).
  - `fracture_spall` clears a jagged inner breach aperture, splits the surrounding spall ring into connected radial/ring masonry chunks that `release_detached_components()` frees, and `step_falls` carries their Verlet momentum out through the one support law; `matter_mesh` drops phantom gap-spanning triangles and keys `DynamicPiece::generation` by fall offsets so falling chunks update each frame.
  - **Showcase camera & video**: `enable_showcase()` and attract pose 0 now aim squarely at the right-hand blue cloth target (interactive `Click/F` arrow & `E/RMB` cannonball hit it directly); `--showcase-video` stages the right-hand cloth billow/rip (2 arrows) then a final cannonball blowing through the brick wall (`out/1422_demo3d_cloth_rip_wall_breach_12s.mp4`, 12 s, AV1 Main `1280x720` `yuv420p` 24 fps + AAC-LC stereo 44.1 kHz).
  - **Active Info needles now ride real Shell samples**: `ShowcaseState::capsules` consumes 7×5 `ClothFieldSample`s from `Scene::cloth_showcase_samples()` (true sample position, displacement, strain, failed-link flag), flaring amber/magenta on real stress and rips.
  - **Verified**: `target/fast/demo3d --fixture` passed (`p95 2.84/2.84 ms delta 2.68 noise 3.00 parity 0 px chroma 0 base 0 px stream 0 px chroma 0 leave/return clean 0 px / 0 chroma`); `--breach` & `--wall` passed; `--showcase-bench` 1280×720 38.1/37.4 FPS off/on, 1920×1080 35.4/35.9 FPS off/on; interactive window 1920×1080 **63.0 FPS · 15.9 ms** (`out/1422_demo3d_live_fps.png`); `cargo test --profile fast -p rheo-dzog --lib shell::tests` 29/29, `demo3d::showcase` 2/2, `caustic::tests` 18/18 passed; stills `out/1422_demo3d_{cloth_rip,wall_breach,live_fps}.png` and `out/1422_demo3d_cloth_rip_wall_breach_12s.mp4` inspected.
- [x] Logged Rheo MCP findings in `../rheo-lde/feedback.md`.

### Open
- [ ] Fix pre-existing `HEAD` failure in `target/fast/demo3d --bot` (`GI cascade changed only 0 pixels`).
- [ ] Resume/prioritize open HV2 / real-video reconstruction items from [`docs/tasks-archive-2026-12-21.md`](docs/tasks-archive-2026-12-21.md) as needed (Q2 chroma regression from `3991eb9d`, G3 paired observed counterfactuals, HM5–HM8 debt).
