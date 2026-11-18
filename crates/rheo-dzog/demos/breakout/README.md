# dzog Breakout

Breakout over one dzog GPE field. The game law lives in
`rheo_dzog::breakout`; presentation is separate.

## Bevy showcase

```bash
cargo run -p dzog-play --profile fast --bin rheo-breakout
cargo run -p dzog-play --profile fast --bin rheo-breakout -- --bot
cargo run -p dzog-play --profile fast --bin rheo-breakout -- --bot --capture out/breakout_bevy.png --frames 300
cargo run -p dzog-play --profile fast --bin rheo-breakout -- --bot --record /tmp/opencode/breakout_frames --frames 360
```

The Bevy window presents a 3D Breakout arena rendered by
`rheo-dzog-render::room`:

- 50 live bricks are plain colored panels; the dark board, brick walls, and
  checker floor are the same one support field.
- The ball is an emissive sphere plus a moving cyan point light and a local
  GI/scatter chart. A trail of small emissive spheres follows it.
- The paddle is a capsule with a warm point light and its own chart.
- A spot and a cool fill light shape the board; the GI cascade and the
  participating medium carry the ball/paddle/impact light across it.
- Brick hits spawn a short yellow flash light, chart, and emissive sphere.
- Space launches, A/D or arrows move, R resets, Esc quits.

`--capture` writes the last rendered RGBA frame. `--record` writes each frame
for ffmpeg. `--bot` uses the deterministic paddle policy.

The TUI example remains as the headless reference:

```bash
cargo run -p rheo-dzog --release --example breakout -- --bot --headless --frames 20000
```

## Headless reference

`--bot --headless` prints one stats line: 0 = all bricks cleared, 1 = lost,
3 = frame limit. The field bot wins 50/50 bricks at 120 Hz.

## Field mechanics

- The ball is a `GpeField` wave packet, re-seeded each tick to keep the demo
  playable while the packet is stepped through the real GPE integrator.
- A brick breaks only when the ball's AABB overlaps it **and** the field density
  inside the brick exceeds a threshold. Destruction removes the brick's field
  support.
- The paddle and walls are field-probed the same way; the paddle adds angle from
  the hit offset.
- 50 bricks, 3 lives, deterministic 120 Hz timestep.
