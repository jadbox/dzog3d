# Review: demo3d speed, torch glow, and cannonball artifacts

## Context (this tree)

- 1920×1080 `--look`: p95 **48.25 ms** with the wood section (47.75 before the glow); 1280×720
  `--audit`: **27.59 ms**. `--wood` at 1080p: **38.99 ms** total, room only
  **25.02 ms**, section share **13.96 ms**.
- The room carries 16 charts, 16 lights, 4 shadow strata, 7,200 GI probes,
  13 cascade bounces; the dynamic section is **5,418–5,424 triangles** in
  3–6 pieces, 3,616 cloth samples. Pages 8, resident 4, stale 4.
- `Shell::content_generation` now hashes quantized positions + severed
  topology; `--look` did **not** improve (47.75 vs 47.30 before). The fixed
  frame is not upload-bound. A resting cloth can now keep a generation; a
  moving cloth still changes it.
- Torch lamp charts were white, density **0.18**, extent 0.65. They are now
  the lamp's warm colour, density **4.0**, extent **1.5**; the halo is visible
  on the wall/air, p95 **48.25 ms**. The bulb itself is still a white,
  tone-mapped sphere.
- Cannonball artifact: the cloth target's rings are intact at close crop; the
  free shards now use the **cloth material** (one material per section) instead
  of the dark debris material. The visible dark pieces are the rim/ball/hole
  edges, not a second texture. The user saw artifacts; the remaining suspects
  are rim winding, the stuck ball capsule, and the black side of a shard.

## Topics

1. Why is demo3d slow at the player's resolution, and which layer is load-bearing?
2. Is the torch glow a fake or a source+medium relation?
3. What are the cannonball artifacts, and what is the one material rule?
4. What is the next perf change that preserves one field/support/active set?

## The conversation

**Carmack.** The content hash is right but it did not move the fixed frame:
47.30 to 47.75. So the upload is not the bottleneck. The room alone is 25 ms
at 1080p; the section adds 14 ms. The dynamic section is 5.4k triangles, which
is nothing; the cost is per-pixel field work — 16 charts, 13 bounces, four
shadow strata. The player is likely at native 1440p/1600p, where 43 ms becomes
90 ms. Two levers: a quality preset that spends less GI/shadow per pixel, and
an internal render scale with a present upscale. That is standard rendering
policy, not a game branch.

**Hiley.** The deeper split is that the wall is a stable pattern and the cloth
is a moving one. One combined dynamic generation means the wall is reprojected
because the cloth moved. That is atomism: the active set is a projection, but
its validity must be per-piece. A static piece's generation should be an
idempotent; the moving cloth is the only changed arrow. Give the dynamic page
per-piece generations and refit only changed pieces. The content hash is the
first half; the per-piece cache is the whole.

**Carmack.** Cost the per-piece cache: `set_dynamic_pieces` already receives
per-piece bounds/generations, but it hashes them into one combined value and
the room compares one generation. The room's dynamic page can keep the static
pieces and refit the dirty range; the BVH refit is the expensive part, so the
cache must be at the piece range, not just the upload. Measure with a mesh
motion A/B: idle, one moving cloth, after 4 shots. If the wall's generation is
stable, the current skip should already help; it did not, because the cloth's
generation still changes while it ripples. A real per-piece split would still
refit the whole page for one moving piece unless the page is split. So the
cheapest real win is a quality preset, not a cache.

**Hiley.** Then be honest: the content hash helps only a truly resting section.
The demo's cloth never rests exactly, so the renderer keeps paying. Do not
market the hash as a perf win. The glow is the clean case: the lamp chart is a
source+medium relation; the halo is in-scattering, not a sprite. Increase the
medium and let the scatter carry it. The white bulb is exposure; the halo's
warmth is the physical part. If the bulb needs a softer edge, it is a source
profile in the same medium, not a bloom pass.

**Carmack.** The cannonball artifacts: the cloth target rings are intact; the
dark material was the free shard using the debris material. That is now one
material, which is the right rule. The rims are new: a rim quad's winding can
face away, and a backface reads black. Add a two-sided rim (or emit both
windings) and inspect a close-up; the wall thickness should read dark but not
broken. The stuck ball at the wall is a presentation of an embedded projectile;
it is not debris. Keep it small or hide it in the wall; do not fake the hole.

**Hiley.** The one material rule and the one rim rule are the same closure:
the section's thickness belongs to the section's material. A shard must not
switch to a second palette. The artifact was a second material, not a lighting
bug; removing it is a true unification.

**Carmack.** The aperture portal was falsified at 1 m GI resolution: it
darkened the wall and produced a lit rectangle. Do not retry it at the same
resolution. A local GI leak at the support cell, or a side-room light, is the
honest path; the side-room panel already gives the hole a different far side.

## Critique

- **Do not claim the content hash fixed performance.** The fixed p95 is flat.
  It is a correctness/validity change; the gate must be a **settle sequence**
  (idle vs one ripple vs after shots), not the static look.
- **The quality preset is the real lever.** 25 ms room-only at 1080p is the
  floor; the demo can render at 1080p internally and present at native. A
  preset is a display policy, not a scene branch.
- **The 16 charts are both the glow and the cost.** The torch halo is physical,
  but each chart adds scatter work. Measure the delta with the halo on/off; do
  not let the atmosphere eat the frame budget.
- **The rim fix is cheap but must be tested at the hole.** A two-sided rim or
  both windings doubles a few hundred triangles; the cap is 8,192. The dark
  rim is desirable; black shards are not.
- **The aperture is not a portal at GI resolution.** The 1 m rectangle is a
  resolution mismatch, not a reason to abandon the support aperture.

## What changes

1. **Performance preset — landed for `--look`.** Quality vs performance:
   1920×1080 **47.21 → 34.40 ms**, native 2560×1600 **80.92 → 37.43 ms**;
   internal 1440×900, filtered present, `gi_threshold 0.02`, `chart_gi off`,
   no candle shadow strata. The capture present is CPU-only; a player GPU
   blit is the display path. Gate still open for 16.7 ms; the room baseline
   is 25 ms.
2. **Per-piece validity and stable slots — landed.** `DynamicPiece.key` plus
   persistent `DynamicSlot` triangle/node ranges. A tear allocates a slot for
   the new piece; the static wall keeps its range and is not rewritten.
   Sequence at 1440×900: idle **0** refits; ripple **30** with **30/60**
   pieces; shot **33.12 ms**, **65/120**; settle **36.48 ms**, **348/366**
   (the wall reused; the cloth pieces refit); idle after **0/0**. Update p95
   1.8–4.3 ms. The render is 31–36 ms, not 16.7; a `--look` after sustained
   load read 76.62 ms (thermal). Do not claim it as the final win.
3. **Torch medium.** Keep the warm chart; tune density/radius with a visual
   A/B and p95. The bulb is exposure; the halo is the medium. No bloom/sprite.
4. **One shard material.** Free cloth shards use the cloth material (landed).
   Rim: two-sided or both windings; close-up capture.
5. **Aperture — fractional GI transmission landed.** The 1 m and 0.4 m
   portals are the falsifiers. The landed channel is a per-GI-cell fraction
   from the failed-hole box: `RoomOptions.apertures` → `build_gi_support`
   `2 + area` → mask bits 28–31 → `gi_cascade` neighbour transmission (dense
   and sparse). `--wall` A/B mean 0.073 / 4,745 px > 3; the wall stays lit and
   the bright rectangle is gone. The leak is a cell-scale subtle GI column;
   a direct/shadow-ray sub-cell aperture is the sharper next step.

## The falsifier

- The demo holds the frame budget at the player's resolution with the preset,
  and the room-only cost is recorded honestly.
- The idle/ripple/shot sequence shows where generation changes; a truly resting
  section stops rebaking.
- A torch A/B with the medium off shows the halo is in-scattering, not a sprite.
- A cannonball close-up has no black shards and no second material; the rim is
  dark thickness, the hole shows the side room.
- If the fix needs a per-game branch, a bloom sprite, or a second material for
  shards, reject.

## Executive overview

The slow frame is not the dynamic mesh upload; it is the per-pixel field budget
and the room's 25 ms baseline. The content hash is correct but does not move a
fixed frame; the next real lever is a display/quality preset and, if it can be
measured, a per-piece dynamic range. The glow is the medium's in-scattering,
not a fake; the warm lamp charts are the natural path, and their cost is part of
the 16-chart budget. The cannonball artifact was a second material on free
shards; the one-material rule fixes it, and the rim needs a two-sided close-up.
The aperture remains a local GI relation, not a 1 m portal. The order is:
preset and measurement, then the per-piece range if it proves out, then the
rim/glow polish.
