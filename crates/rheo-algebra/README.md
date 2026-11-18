# rheo-algebra

Reusable algebra, geometry, discrete-topology, and offline-solver primitives for
Rheo. This crate is deliberately independent of Bevy, wgpu, `rheo`, and
`rheo-session`; it is the math and material seam under the Dzog project (`../dzog3d`).

## Modules

| Module | Contents |
|---|---|
| `pga` | `Cℓ(3,0,1)` motors, planes, Plücker lines/rays, 2D `d_z = 0` section |
| `cl4` | `Cℓ(4,0)` multivectors, bivectors, rotors |
| `cga` | minimal conformal point/sphere query and operation cost |
| `frame` | shared `FieldFrame` and fixed-layout `GpuFieldFrame` |
| `idempotent` | projector/idempotent predicate |
| `material` | shared `MaterialSection`: Fresnel, impedance, extinction, refraction |
| `sparse` | deterministic CSR assembly, SpMV, rank, product |
| `hodge` | chain complex, boundary/incidence, Betti numbers, `∂∂ = 0`, serde |
| `spectral` | linear-operator trait, Rayleigh quotient, power iteration |
| `groupoid` | finite groupoid/arrow composition |
| `graph` | compact runtime adjacency and components |
| `control` | `PerturbationSignal` |

## Feature gates

None of these are runtime dependencies. They exist for offline work, oracles,
and the T0.9 bake-off; each is tested on its own.

| Feature | Crates | Use |
|---|---|---|
| `reference` | `clifford` 0.3 | GA oracle only, never a GPU buffer |
| `small-dense` | `nalgebra` 0.35 | small fixed dense convenience |
| `dense` | `faer` 0.24 | offline dense eigen/SVD |
| `sparse` | `sprs` 0.11 (`serde`) | sparse assembly/operators |
| `topology` | `dexterior` 0.4, `petgraph` 0.8 | DEC prototype, graph tooling |
| `offline` | `dense` + `sparse` + `rayon` + `rustfft` | offline spectral work |

`dexterior` pins `nalgebra` 0.32; `small-dense` uses 0.35. Both can appear in the
lockfile when those features are combined; neither is linked into the engine.

## Dependency law

- Runtime GPU buffers use only fixed `#[repr(C)]` POD types (`Pga3`, `Cl4_0`,
  `FieldFrame`, ...). Do not upload generic library types, dynamic matrices, or
  sparse structures.
- `clifford`, `faer`, `sprs`, `dexterior`, and `petgraph` stay behind the
  features above. They do not run in the frame loop.
- The crate has no Bevy, wgpu, `rheo`, or `rheo-session` dependency.

## Status

T0.0/T0.0a–d and T0.9 are complete. The bake-off selected `faer` for dense
eigen, `sprs` for assembly, the custom cubical complex for topology, and the
in-house fixed `Pga3` for runtime GA. `clifford` is an oracle; `dexterior` stays
an optional prototype. Evidence:
[`docs/ledgers/2026-11-16-math-library-bakeoff.md`](../../docs/ledgers/2026-11-16-math-library-bakeoff.md).

```bash
cargo test -p rheo-algebra
cargo test -p rheo-algebra --features reference --lib
cargo bench -p rheo-algebra --features reference,small-dense,dense,sparse,topology
cargo clippy -p rheo-algebra --all-targets --features topology -- -D warnings
```
