# Fast iteration workflow

The inner loop is for look/measure; the full gate is for candidates.

## Build and test

- `target/fast` builds use `--profile fast` with incremental compilation enabled
  (`opt-level=1`, no debug/LTO, 256 codegen units, `lld`).
- Inner loop: `cargo check --profile fast -p <crate> --lib --bins`, then targeted
  `cargo test --profile fast -p <crate> --lib <test>`.
- Shader edits: `RHEO_SHADER_DIR=crates/rheo-dzog-render/src` avoids rebuilds.
  The driver's JIT cache is warm after one process; `scripts/qa-fast.sh` warms
  it via `demo3d --fixture`.
- Commit gate still runs the full crate tests and measured gates.

## Fast preview

```sh
target/fast/dzog-play --bundle <unfolded.lvl> --play --walk \
  --frames 6 --width 640 --height 360 --ssaa 1 \
  --preview /tmp/opencode/preview
```

- `--preview <dir>` renders `--frames` stills into `<dir>` with default warm-up
  8 frames and **no AV1 encode**.
- `--preview-samples N` keeps the full `--frames` timeline (route/walk span
  decisions unchanged) but renders only N evenly spaced poses into `<dir>`.
- `scripts/preview_world.py --bundle <unfolded.lvl> --frames 144 --samples 6`
  adds a contact sheet and `preview.json`.

## Runtime appearance overlay

```sh
target/fast/dzog-play --bundle <unfolded.lvl> --play --walk --frames 6 \
  --width 640 --height 360 --ssaa 1 --preview /tmp/opencode/preview \
  --appearance-overlay /path/to/observed_world.json
```

Accepts `observed-world/2` JSON (mapped through the bundle's
`field_materials.observed_material`) or `rheo-field-materials/1` JSON. Updates
measured p-sets/orders at load without repacking or rebuilding seed/unfold.

## Studio (persistent renderer)

```sh
target/fast/dzog-play --bundle <unfolded.lvl> --play --walk \
  --width 640 --height 360 --ssaa 1 \
  --studio-control /tmp/opencode/studio.json
```

After warm-up, the process waits for new JSON commands in the control file:
`{"pose": {...}, "shot": "/path/out.png"}` or `{"quit": true}`. A readiness
sidecar `<control>.ready` and `<control>.status` report state. One process
keeps the loaded bundle, renderer and GPU pipelines warm across shots.

## Rebuild stage cache

`scripts/rebuild_world.py` skips unchanged stages when command flags, semantic
environment, binary/script hashes, shader tree and input hashes match; output
hashes are rechecked before reuse.

- `--reuse-unfolded`: reuse earlier seed/unfold when observed world/seed/config
  did not change (even if the generator binary changed).
- `--from-unfolded <bundle>`: render/report from an existing unfolded bundle.
- `--preview` (plus `--preview-frames`, `--preview-size`, `--preview-ssaa`,
  `--preview-warmup`, `--preview-dir`): fast still preview instead of clip.
- `--no-cache`: force all stages.

## Runtime tuning config

`dzog-play --params <file>` and `dzog-gen --observe-world ... --params <file>`
accept a validated `RunConfig` JSON. Generic appearance-order knobs live under
`"appearance"`:

```json
{"appearance":{
  "order_filter_tolerance":55.0,
  "order_normalize_gain":[0.25,4.0],
  "order_contrast_min":0.05,
  "order_nonbase_min":0.10,
  "measured_order_direct_albedo":true,
  "wall_band":[0.30,0.70],
  "floor_band":[0.88,1.00],
  "ceiling_band":[0.00,0.10],
  "closure_dressing":true,
  "feature_carriers":true,
  "feature_wall_depth":0.06,
  "measured_spatial_blend":0.0,
  "roughness_min":0.0,
  "style":{
    "cell_scale":[1.0,1.0],
    "seam_darkening":0.72,
    "field_strength":1.0,
    "tone_mix":0.14,
    "pattern_gain":1.0,
    "texel_mix":0.0,
    "organic_scale":1.0
  }
}}
```

Defaults preserve the compiled behavior and are pinned in Rust tests. Values
are recorded in manifests with per-field provenance. Iteration examples:
- `closure_dressing:false` + `feature_wall_depth:0.012` isolates measured
  feature carriers (no generated console banks/monitor stacks).
- `style.cell_scale`/`seam_darkening`/`texel_mix`/`organic_scale` tune measured
  order synthesis without recompiling or rebuilding the world
  (`organic_scale:0` is the rectangular-grid control).
- `wall_band`/`floor_band`/`ceiling_band` tune support-band segmentation in
  `dzog-gen --observe-world --params <file>`.
- `feature_carriers:false` isolates measured surfaces from feature/luminaire
  carriers for diagnostics only (never for promotion).
- `fit.ambient_contrast` / `fit.light_contrast` override the adaptive
  architecture lighting contrast (measured order-field/texture ratio selects
  ambient-dominant vs direct-contrast defaults, up to 1.50/4.63) while keeping
  the lighting-closure exposure calibration. The chosen ratio/flatness is
  logged as `measured shading: ...`.

## Measured clip cost (1280x720, ssaa2, 6 s, 144 frames)

Measured on the Wolf probe build:

| Component | Time |
|---|---:|
| Pre-renderer startup | ~5.2 s |
| 90 dark pre-roll frames | ~11.9 s |
| 144 recorded frames (~168 ms each) | ~24–27 s |
| Other per-frame simulation/upload work | ~10–13 s |
| `av1_nvenc` encode + AAC + PNG decode | **~0.7 s (<2%)** |

Encode is not the bottleneck; lowering CQ/preset to save seconds would lose
delivery quality for <1 s. Use `--preview` / `RHEO_WARMUP` for iteration; full
recordings now use NVENC `preset p6 vbr cq 22 b:v 0` by default (measured
equal/better SSIM than SVT-AV1 preset 6 CRF 22 on fresh engine frames).
