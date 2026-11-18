# dzog3d

Dzog continuum field engine: the GPU field renderer, the material/process
runtime, and the playable demos.

## Crates

| Crate | Role |
|---|---|
| `rheo-dzog` | field state, equations, sparse bricks, material process, GPU pipelines |
| `rheo-dzog-render` | observed-field renderer, GI cascade, dynamic sections |
| `dzog-play` | Bevy player binaries, including `rheo-breakout` |

`rheo-algebra` stays in the `implicatemodel` workspace and is linked here:
both projects read the same algebra and the same `MaterialSection` record.

## Demos

```bash
cargo run -p rheo-dzog-render --profile fast --example demo3d -- --bench
cargo run -p rheo-dzog-render --profile fast --example demo3d
cargo run -p dzog-play --profile fast --bin rheo-breakout -- --bot
```

`demo3d` owns the field-cloth/wood/brick range. `rheo-breakout` is the Bevy
window over the same renderer.

## Design and tasks

The design and task ladder remain with the main project:

- `../implicatemodel/docs/dzogplan.md`
- `../implicatemodel/tasksdz.md`
- `../implicatemodel/docs/ledgers/`

Rendered review media stays in `../implicatemodel/out/`; this project writes
new captures to its own ignored `out/`.
