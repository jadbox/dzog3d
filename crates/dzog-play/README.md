# dzog-play

`dzog-gen` turns a gameplay video into a field world bundle; `dzog-play`
free-roams it, records it, or drives it in a window. This README documents the
**no-recompile loop**: one running player, many poses, screenshots and clips —
driven through a control file instead of a rebuild.

## Build

```sh
cargo build --profile fast -p dzog-play
```

Binaries land in `target/fast/`:

| binary | role |
|---|---|
| `dzog-gen` | video → `*.rheob` world bundle (poses, support, density, appearance) |
| `dzog-play` | play a bundle headless or in a window; record stills and MP4 |

Startup is ~3 s for a 96-view bundle (the 34 s surfel voxelisation was made
lazy; the appearance path never reads it). `RHEO_STARTUP_TIMING=1` prints the
stage breakdown.

## Generate a bundle

```sh
target/fast/dzog-gen sources/walk.mp4 out/walk.rheob --work /mnt/storage/opencode/walk --dense
```

Options: `--work DIR` (frames, evidence, depth cache), `--dense` (DepthPro2
metric depth), `--start S --duration S`, `--fps N`, `--width PX`, `--hfov DEG`,
`--mask-bottom`, `--fast`.

Unified chain: `dzog-gen observe <video> <out.rheob>` writes the versioned
`observed/world` contract (legacy `observed/rooms` is diagnostic), then
`dzog-gen seed build <bundle> <out.seed>`, `dzog-gen --unfold-scene <bundle>
<out.lvl> --diagnostics diag.json`, and `dzog-gen world report <bundle|world.json>
[--json]` inspect the same contract. `--observe-world <video> <out.json>
[--work DIR]` emits only the observed-world JSON; `--observe-rooms` is kept
as a legacy diagnostic.

Player diagnostics: `dzog-play --manifest FILE` writes `rheo-run-manifest/1`
(source/observer/biome/closure/route/render digests, visited stops, render
settings, timings); `--trace FILE` writes `rheo-play-trace/1` JSONL events
(`route`, `route_visit`, `lighting_closure`, `complete`).

## The control file (no rebuild, no restart)

Set `RHEO_CONTROL=/path/control.json` on a headless player
(`--play` without `--window`). The player polls the file every frame; when it
changes it applies the command and writes `/path/control.json.status`.

```json
{
  "pose": { "position": [-6.81, 2.18, -5.85], "yaw": 0.34, "pitch": -0.02, "fov_deg": 66.4 },
  "shot": "/tmp/pose_a.png",
  "quit": false
}
```

- `pose` — camera for the next rendered frame (wins over `--poses`/`--walk`).
- `shot` — save the next rendered frame as PNG (RGBA8), then write `.status`.
- `quit` — stop the run (`true`).

`<control>.status` carries `frame`, `shot`, `camera`, `elapsed_s`.

### One process, many experiments

```sh
#!/usr/bin/env bash
set -euo pipefail
BUNDLE=/mnt/storage/opencode/filmrun_sfm/filmrun_allviews_dense.rheob
CTL=/tmp/control.json
rm -f "$CTL" "$CTL.status"

RHEO_CONTROL="$CTL" RHEO_DENSITY_GAIN=-0.35 RHEO_FIELD_GAUGE=1.69 \
  target/fast/dzog-play --bundle "$BUNDLE" --play --frames 600 \
  --width 1280 --height 720 &
PLAYER=$!

shoot() { # shoot <pose.json> <out.png>
  python3 - "$1" "$2" "$CTL" <<'PY'
import json, sys
pose = json.load(open(sys.argv[1]))
json.dump({"pose": pose, "shot": sys.argv[2]}, open(sys.argv[3], "w"))
PY
  for _ in $(seq 1 300); do [ -f "$2" ] && return 0; sleep 0.05; done
  echo "shot timed out: $2" >&2; return 1
}

sleep 4                    # load + first frame
shoot pose_a.json /tmp/a.png
shoot pose_b.json /tmp/b.png
echo '{"quit": true}' > "$CTL"
wait "$PLAYER"
```

Each extra pose costs a frame (~0.1-0.3 s), not a process start.

## Screenshots

Three ways, from cheapest to most controlled:

```sh
# 1. One frame per control command (above):
#    {"pose": {...}, "shot": "/tmp/a.png"}

# 2. A pose list, one PNG per pose, one process (no control file):
target/fast/dzog-play --bundle out/walk.rheob --play --poses poses.json --frames 240 --record /tmp/frames
#    poses.json: [{"position":[...],"yaw":0.3,"pitch":0.0,"fov_deg":66.4}, ...]

# 3. A single pose:
target/fast/dzog-play --bundle out/walk.rheob --play --pose one_pose.json --frames 1 --record /tmp/frames
```

`--record DIR` writes `frame_0000.png`, `frame_0001.png`, … (RGBA8). Registered
poses (`--poses` from the bundle's own evidence cameras) reproduce their source
frame exactly; novel poses are the inferred field.

## MP4 clips

`dzog-play` encodes straight to MP4 (AV1 Main + silent AAC-LC, yuv420p):

```sh
# A pose sequence: pose list -> 30 s clip at 12 fps
target/fast/dzog-play --bundle out/walk.rheob --play \
  --poses walk_poses.json --frames 360 --width 1280 --height 720 --fps 12 \
  --record-video out/walk.mp4

# A window session driven by the same Keys path as physical input
RHEO_WASD_SCRIPT="w:6,a:2,d:4,w:12" \
  target/fast/dzog-play --bundle out/walk.rheob --play --window --session \
  --first-person --width 1280 --height 720 --frames 480 --fps 30 \
  --record-video out/play.mp4
```

`--frames` counts recorded frames after the warm-up; `--fps` is the clip rate
(playback), not a render cap. Recording forces a warm-up so the first frame is
settled.

## Environment reference

| variable | effect |
|---|---|
| `RHEO_CONTROL` | control JSON path (headless player) |
| `RHEO_STARTUP_TIMING` | print startup stage times |
| `RHEO_FIELD_GAUGE` | depth-field → world scale (measured per world; film-run ≈1.69, cyberpunk ≈0.70, calibrated `metric_gauge.json` values are ~1.11/0.79) |
| `RHEO_DENSITY_GAIN` | surface threshold; `-0.35` heals grazing-angle holes, `-0.55` is sharper |
| `RHEO_WALK_CELL` | support cell in metres (cyberpunk 0.8, Q2 0.35, film-run 0.4) |
| `RHEO_WALK_FLOOR="y,down"` | measured floor datum when the seed plane is a scaffold |
| `RHEO_CPU_WARP=1` | window: force the CPU inverse warp (A/B control; the GPU pass is the default) |
| `RHEO_GPU_VIEWS=1..3` | window: witnesses for the GPU observed pass |
| `RHEO_GPU_DEBUG=1` | window: green = extra witness filled a disocclusion, magenta = none |
| `RHEO_GPU_STRIDE=N` | window: only every Nth view is a witness (simulates a sparser capture) |
| `RHEO_WARP_FUSION=1` | build the fused surfel support (otherwise skipped) |
| `RHEO_BUILD_SURFELS=1` | same, explicitly |
| `RHEO_SHADER_DIR=crates/rheo-dzog-render/src` | load WGSL from disk, so a shader edit costs a restart, not a rebuild |
| `RHEO_WASD_SCRIPT="w:6,a:2"` | window: scripted Keys (OS key injection is blocked on native Wayland) |

## Test scope

Test only with **film-run**, **Quake 2 RTX**, and the **Overwatch practice
range** (user directive). Current products:
film-run `filmrun_allviews_dense.rheob`, Q2 `meshpack/q2_density.rheob`.
The Overwatch bundle was pruned; regenerate it with `dzog-gen` from
`sources/overwatch_practice_range_raw.mp4`.

## Capture triage (seconds, not ingest)

Judge a clip before spending a rebuild on it:

```sh
scripts/triage_capture.sh sources/clip.mp4
# camera motion: median 70.67 px/s, p90 193.84 px/s
# support: segment 0001.png: 24 views, total rotation 52.56 deg (no oracle)
# VERDICT: INGEST — 24-view contiguous span recovered.
```

It reports camera motion (phase correlation across 1 s steps), the native
chain's largest contiguous support span, and exits `2` for stationary footage,
`3` for fragmented support, `0` when a >= 16-view span is recovered. Measured:
the Overwatch practice-range clip is refused as stationary in **0.6 s**;
film-run is accepted with a **24-view** span in **6.5 s**.

## Caveats

- The control file drives the **headless** player. The window is interactive
  (WASD/gamepad); use `RHEO_WASD_SCRIPT` for scripted window sessions.
- `pose` applies to the frame *after* the command is read; `shot` captures the
  first frame rendered after the pose, then reports `.status`.
- A miss in the density field returns the renderer's background (beige), not
  invented geometry.
