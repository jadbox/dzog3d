# rheo-dzog

Dzog continuum field layer above [`rheo-algebra`](../rheo-algebra). This crate is
isolated from the Rheo engine while P0 lands; it owns reference equations,
schemas, and fixtures, not the GPU pipeline.

## Modules

| Module | Contents |
|---|---|
| `gpe` | complex GPE/Madelung primary field: conservative saturable nonlinearity, RK4, normalized imaginary-time, 1D/2D soliton fixtures |
| `gpe_gpu` | `gpu` feature: headless WGSL RK4, form probe, velocity, reduce, and luminescence passes with CPU parity |
| `field` | CPU acoustic `Field`, `FieldConfig`, per-cell material/provenance (linear/hydrodynamic limit) |
| `equations` | material/Fresnel, CFL, energy, nonlinearity, form probe, guidance, Doppler |
| `ref_kernel` | collocated first-order acoustic reference, a fixture only |
| `continuum` | `rheo.continuum/1` schema and validation; full section ↔ `GpeField` mapping, hydrodynamic-limit material names |
| `event` | `rheo.event/1` groupoid/transition schema and composition |
| `audio` | 48 kHz field probe, material pitch, silent-first PCM, FFT spectrum |
| `destruction` | topology-first tiers, Δλ/λ, stale budget, one acoustics/GI event |
| `gi` | diffuse radiosity, occlusion, one bounce, observed-radiance discipline, CPU `ProbeVolume` reference, spot lights; the renderer recomputes GI per frame |
| `volumetric` | single-scattering `ParticipatingMedium`/`ScatterVolume` CPU reference; the renderer updates the same field dynamically on GPU |
| `multi_view` | one field, plural bodies/views, NewInstance provenance, deterministic digest |
| `portal` | sector RT60/modes, portal transmission, two-room IR, Schroeder RT60 |
| `provenance` | origin → authority rule |
| `rrt_fit` | offline event-groupoid parameter fit, frozen priors, held-out baseline |
| `sheet` | dynamic cloth/banner sheet: displacement field, holes, impulses, settling |
| `rom` | POD/rational/balanced fits; pack-vs-regenerate; IR/modes assembly with same-topology patch; certificates; bundle load budget |
| `breadth` | synthetic blast/torch/door smoke, no progression token |
| `corpus` | offline three-axis/form-gain verdict aggregation, no game token |
| `coupling` | `ContinuumCoupling` record (`Source`/`Boundary`/`Probe`/`Dynamic`), authority validation |
| `snapshot` | diagnostic snapshot, branch action log, canonical digest |
| `teacher` | counterfactual state/action/response dataset, Inferred-only, offline |
| `topology` | room/portal complex, Betti numbers, harmonic cycles, persistent bars, stability, topology hash |
| `brick` | 2D 16x16 active-brick table, prefix-sum compaction, dense/active field parity, sleep/wake |
| `brick3` | 3D 8x8x8 table, prefix-sum compaction, decay, coldest eviction, moving capsule set/pool |
| `brick3_gpu` | `gpu` feature: 3D active-brick field kernel, cell-map and halo-buffer variants, active-list compaction |
| `brick_gpu` | `gpu` feature: prefix-sum compaction, indirect dispatch, active-brick field kernel, cell-map halo/indirection, activity decay, coldest eviction |
| `fit` | decay/arrival/yield/impedance fixtures, synthetic harness, hash cache, measured cost, GPE `g`/`sigma` recovery |

## Field decision

The primary local continuum is the complex field in `gpe`
(`../../../implicatemodel/docs/dzogplan.md` §3.8):

```text
i ∂ψ/∂t = -½ ∇²ψ + V(x) ψ - g |ψ|² / (1 + σ |ψ|²) ψ
```

The nonlinear term derives from a potential, so it conserves energy. The real
acoustic `p/v` system is the hydrodynamic (Madelung) reading of the same field,
kept as the linear-limit fixture set. A schema migration to density/phase is P1
(T1.7 in `../../../implicatemodel/tasksdz.md`).

## Boundaries

- No Bevy, wgpu, `rheo`, or `rheo-session` dependency.
- No direct `clifford`/`faer`/`sprs` use; those stay in `rheo-algebra` features.
- Reference kernels are not a runtime pipeline; production GPU stepping is P1.
- `rheo.continuum/1` and `rheo.event/1` carry no game name and no per-game
  constant.

## Status

P0 is complete. T0.2's 2D soliton gate passes on the complex field (1D/2D shape
and velocity over 1,000 steps, norm/energy conserved). T0.6 (synthetic fit,
cache, cost) and T0.9 (math bake-off) are complete. Evidence:
[`docs/ledgers/2026-11-16-rheo-dzog-p0.md`](../../../implicatemodel/docs/ledgers/2026-11-16-rheo-dzog-p0.md).

T1.1 is complete for the isolated kernels: RK4 (32-step 2.98e-8, 1,000-step
3.28e-7), form probe (2.79e-6, amplitude-invariant), velocity (5.96e-7),
reduce, and luminescence (1.86e-9), plus a golden digest. T1.2 is complete for
the isolated reference: 16x16 brick table, CPU/GPU multi-block prefix-sum
compaction, active-vs-dense parity, indirect dispatch, cell-map
halo/indirection including partial edges, activity decay, and coldest eviction.
Frame/no-readback consumption is T1.3/T1.4. T1.7's crate-level schema gate
is complete; engine bundle seeding is T1.3. T3.1 is complete for the isolated 3D bricks: 8x8x8 table, CPU/GPU active-list
compaction, decay, eviction, moving capsule set, cell-map field kernel (1.5M
cells p95 0.094 ms), and a halo-buffer bake-off (cell map selected; halo is the
memory-favorable loser). T3.4 is complete for the isolated topology layer:
room/portal complex, Betti numbers, harmonic cycle forms, persistent bars,
stability window, and a topology hash. T3.5/T3.6 have isolated POD, rational Krylov, and balanced-truncation fits,
pack-vs-regenerate, declared domain/error/fallback, IR/modes assembly with
same-topology patch, POD/rational/balanced/assembly certificates, and a bundle
load budget; engine transport wiring remains.

## Demos

- `demos/breakout`: isolated field-carried Breakout. The ball is a GPE packet;
  bricks break only when field density overlaps them. Keyboard TUI, or
  `--bot --headless` for automation.

```bash
cargo run -p rheo-dzog --release --example breakout
cargo run -p rheo-dzog --release --example breakout -- --bot --headless --frames 20000
```

```bash
cargo test -p rheo-dzog
cargo test -p rheo-dzog --features gpu
cargo clippy -p rheo-dzog --all-targets -- -D warnings
```
