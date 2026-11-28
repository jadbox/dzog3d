# Quake 1 source regions (grounded, 2026-11-28)

Window: `/mnt/storage/opencode/q1long_w30` frames `f_0001..f_0060`, 960x540,
30 fps. Grounding: Qwen3VL-8B-Instruct (llama.cpp, CPU), boxes in the model's
0..1000 convention, converted by `scripts/ground_regions.py` (a 0..1000 box is a
fraction of the frame on each axis, not a pixel count).

Frame `f_0006.png`. Crops in `out/502_q1_regions/`, boxes and provenance in
`regions.json`.

| region | model box | pixels [x0,y0,x1,y1] | what the crop contains |
| --- | --- | --- | --- |
| enemy creature | [403,517,508,656] | [374,270,500,364] | a Quake 1 **Shambler**: tall furry body, pale head, long arms; a second smaller figure lower-left |
| player weapon | [427,785,556,997] | [395,410,549,540] | the **double-barrelled super shotgun**, seen from behind (two barrels) |
| pickup item | [596,556,687,656] | [561,293,671,361] | wall/crate region; no pickup is visible (the HUD says "You got the rockets", so the item was already taken) |
| red carpet | [447,617,606,687] | [410,328,601,376] | the patterned red rune carpet under the creature |

## Measured size class (inference, labelled)

`rheo evaluate floor-cue --frame f_0006.png --bbox 374,270,500,364`:

```
height_m 2.583   distance_m 9.068   feet_offset_px 58.2   horizon 305.8   pitch 6.19 deg
provenance: known-size-camera-height
```

The eye-height horizon + floor-standing prior puts the body at **2.58 m tall,
9.07 m away**. The reported **width 3.46 m is not a body measurement**: the box
is wider than the creature (it includes the second figure), so width is inflated
and is not used. This is the first metric reading of a Q1 enemy body from the
source.

## Limits (why this is not yet a 3-D body)

- The window's observer moves (frame-to-frame mean |Δ| 10-31 luma) while the
  creature stays near the same screen position, so the parallax baseline for a
  depth-independent lift is not separated from camera rotation.
- No silhouette is measured yet: the box is a bounding support, and a filled
  box would unfold into a 3.46 m blob. A mask must come from a segmentation or
  a background-subtraction stretch with a static camera.
- The pickup claim is **rejected**: the crop shows no item. `f_0001`-`f_0004`
  carry the "You got the rockets" message, so the pickup precedes this window.
