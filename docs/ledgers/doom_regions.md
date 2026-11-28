# Doom source regions and the state of the Doom testbed (2026-11-28)

## Regions (grounded)

Frame `doom_walk/frames/f_049.png`, 854x480. Qwen3VL-8B boxes in its 0..1000
convention, converted by `scripts/ground_regions.py`. Crops:
`out/503_doom_regions/`, record in `regions.json`.

| region | pixels [x0,y0,x1,y1] | verdict |
| --- | --- | --- |
| player weapon | [335,309,508,415] | accepted: the first-person weapon at the bottom centre, two bright muzzle points |
| enemies | [94,249,203,334] | accepted: a red gory mass on the floor (a corpse or a dead enemy) |
| barrels | [47,209,101,310] | accepted in place, but the crop is wall: the box misses the barrel |
| pickup items | [154,240,321,423] | rejected: the crop is the HUD and the same red mass |

The model also marked "doors" as the whole frame, which is not a region.

## The testbed: every existing Doom reconstruction is degenerate

The seed builder needs a metric, upright, bounded point cloud. Measured on the
four Doom evidence sets on disk, and on a fresh run:

| evidence | cameras | points | room built | verdict |
| --- | --- | --- | --- | --- |
| `doom_rooms2/evidence.json` | 4 | 431 | 1.0 x 2.87 x 3.44 m | scale sane, appearance empty (`floor albedo 0.0000`), renders blank |
| `h5_sfm/doom_evidence.json` | 18 | 207 | 642 m wide | points span 0.29 x 0.10 x 1.75 while cameras span 1.1e7 |
| `h5_sfm/doom2_evidence.json` | 7 | 425 | 16 m wide, 2560 m tall | point span zero |
| `h5_sfm/doom_norm_evidence.json` | 43 | 3171 | 1.2 x 2560 x 1.25 m | half the points at exactly 0, cameras 0.7 units |
| `doom_test` (fresh, 48 frames) | 36 | 2182 | 15.8 x 1299.5 x 11.3 m | x/z in metres, y exploded: the gravity alignment is wrong |

Fresh SfM attempts (`rheo ingest sfm --images`):

| selection | frames | result |
| --- | --- | --- |
| `h5_sfm/doom_frames` | 48, all | 48/48 registered, 2182 points, **degenerate** (above) |
| `doom_walk` every 3rd | 60 | **no good initial image pair** |
| `doom_walk` first 60 consecutive | 60 | **no good initial image pair** |
| `doom_walk` 60..130 every 2nd (courtyard) | 35 | **no good initial image pair** |

The pattern: Doom's 2.5D geometry and low-resolution textures give COLMAP almost
no usable baseline (walls are vertical planes, sprites are screen-facing), and
the gravity fit that the seed uses to make a room upright is the part that
explodes when it does succeed.

## What the next step needs

A Doom capture with **translation and parallax**, ideally a `--video` so the
sampling can be dense and consecutive: 20-40 s of walking through a room at
60 fps, 1280x720 or better, no menu frames. The frame dumps on disk are
854x480 and mostly a slow pan, which is not enough for a metric seed.

Until then the measured-working generator loop is the Quake 1 seed; the Doom
regions above are captured and labelled but not placed.
