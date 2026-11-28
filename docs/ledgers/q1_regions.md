# Quake 1 source regions (grounded, 2026-11-28)

Window: `/mnt/storage/opencode/q1long_w30` frames `f_0001..f_0060`, 960x540,
30 fps. Grounding: Qwen3VL-8B-Instruct (llama.cpp, CPU), boxes in the model's
0..1000 convention, converted by `scripts/ground_regions.py` (a 0..1000 box is a
fraction of the frame on each axis, not a pixel count).

Frame `f_0006.png`. Crops in `out/502_q1_regions/`, boxes and provenance in
`regions.json`.

| region | model box | pixels [x0,y0,x1,y1] | what the crop contains |
| --- | --- | --- | --- |
| enemy creature | [403,517,508,656] | [374,270,500,364] | **one** pale humanoid creature in ragged clothing **holding a shotgun** (Grunt-class soldier). A second reading is rejected; the model sees one creature, not two |
| player weapon | [427,785,556,997] | [395,410,549,540] | the **double-barrelled super shotgun**, seen from behind (two barrels) |
| pickup item | [596,556,687,656] | [561,293,671,361] | wall/crate region; no pickup is visible (the HUD says "You got the rockets", so the item was already taken) |
| red carpet | [447,617,606,687] | [410,328,601,376] | the patterned red rune carpet under the creature |

## Measured size class (inference, labelled)

`rheo evaluate floor-cue --frame f_0006.png --bbox 374,270,500,364`:

```
height_m 2.583   distance_m 9.068   feet_offset_px 58.2   horizon 305.8   pitch 6.19 deg
provenance: known-size-camera-height
```

The eye-height horizon + floor-standing prior puts the box at **2.58 m tall,
9.07 m away**. Two caveats, both labelled rather than tuned:

- A Grunt-class soldier is canonically ~1.8 m, so 2.58 m means the box is **loose**
  (it includes wall above the head or floor below the feet), or the 1.6 m
  camera-height prior is wrong for this capture. The cue is only as good as the
  silhouette; the box is not a silhouette.
- The reported **width 3.46 m** is the box, not the body, and is not used.

So: the *method* is validated on this frame (it returns a finite, plausible
distance), but the *body size* is not yet measured. The next measurement needs a
silhouette, not a box.

## Limits (why this is not yet a 3-D body)

- The window's observer moves (frame-to-frame mean |Δ| 10-31 luma) while the
  creature stays near the same screen position, so the parallax baseline for a
  depth-independent lift is not separated from camera rotation.
- No silhouette is measured yet: the box is a bounding support, and a filled
  box would unfold into a 3.46 m blob. A mask must come from a segmentation or
  a background-subtraction stretch with a static camera.
- The pickup claim is **rejected**: the crop shows no item. `f_0001`-`f_0004`
  carry the "You got the rockets" message, so the pickup precedes this window.

## Independent check of the crops

The same model, asked only about the crops (not the frame): "Zombie with pale,
decaying flesh, ragged clothing, holding a shotgun; no second creature visible."
and "No pickup item on floor -- it is wall/floor texture." So:

- the **enemy** reading is a shotgun-carrying humanoid, one creature;
- the **pickup** claim is **rejected** (as recorded above);
- the **weapon** reading holds (two barrels, super shotgun).

The earlier "Shambler / two creatures" reading in the first draft of this table
was wrong and is corrected here. Eyes are for artefacts, not for taxonomy.
