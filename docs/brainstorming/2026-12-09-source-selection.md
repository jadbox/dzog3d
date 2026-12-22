# Source selection for the next field bundle (2026-12-09)

River is a poor field case: fast drone, low texture (Laplacian 246 vs
film-run 1130), and almost no repeat coverage (revisit 0.01). The question is
which source to use next. Measured on 1 fps frames, central crop, bottom HUD
masked: `texture` = mean Laplacian variance, `motion` = mean |frame diff|,
`revisit` = fraction of frame pairs >=5 s apart with correlation > 0.80,
`maxr` = the best such correlation.

| video | fr | texture | motion | revisit | maxr |
|---|---|---|---|---|---|
| film-run (control good) | 25 | 1130 | 55.8 | 0.00 | 0.45 |
| film-river (control bad) | 24 | 246 | 39.9 | 0.01 | 0.83 |
| **cyberpunk_walk_raw** | 70 | **506** | **15.5** | 0.01 | 1.00 |
| **doom_gameplay_raw** | 70 | 272 | 19.6 | 0.01 | 1.00 |
| **ut99_deck16_walk** | 30 | 439 | 41.8 | 0.00 | 0.62 |
| overwatch_practice_range | 29 | 560 | 45.4 | 0.00 | 0.78 |
| q2_probe_10_11 | 60 | 185 | 25.1 | 0.00 | 0.64 |
| helldivers2_gameplay | 70 | 595 | 31.0 | 0.04 | 1.00 |
| **blake_stone_gameplay** | 80 | **3175** | **11.8** | **0.67** | 0.97 |
| diablo2_desert | 70 | 675 | 12.4 | **0.49** | 1.00 |
| ut99_deck16_dm_seg | 45 | 489 | 39.7 | 0.00 | 0.62 |
| quake_fly_seg | 45 | 451 | 46.0 | 0.00 | 0.63 |

Known audits: film-run 96/96 relIQR 0.168; river 84/84 relIQR 1.173; Q2
53/96 relIQR 0.280; Doom 44-54 s 60/60, one 2.00 m aperture, 3,737 points.

## Reading

- **Texture + depth matter most.** River's 246 texture is the failure; Q2's
  185 works because its geometry is close and structured. Cyberpunk (506),
  UT99 (439), Overwatch (560) are SfM-friendly.
- **All 3D games are one-way.** Revisit ~0 means novel lateral views are
  limited exactly as in film-run; the all-views protocol along the path is the
  coverage lever, not repeated passes.
- **The revisit-rich clips are 2.5D/isometric.** Blake Stone (0.67) and
  Diablo2 (0.49) see the same area twice, but their depth is a plane/sprites;
  DP2 gives no real 3D volume, so they test the 2D/2.5D unification, not the
  field's depth.
- **Doom is the playability case.** Audited 60/60, a room, a door, an enemy;
  the support/aperture law can be tested, but 854x480 and sprites limit the
  field's appearance.

## Recommendation

1. **Primary: `cyberpunk_walk_raw.webm`** — 1080p, slow (15.5), textured
   (506), 3D, 70 s. A new game family; the walk gives dense along-path views.
   Expected: strong SfM/depth; novel coverage near the path like film-run.
2. **Control A: `doom_gameplay_raw.webm` 44-54 s** — the playability/aperture
   control (room, door, enemy), already audited 60/60.
3. **Control B: `blake_stone_gameplay.mp4`** — the revisit/2.5D control
   (0.67 revisit, texture 3175); tests the 2D unification, not 3D depth.

If a capture can be made, the ideal for this stage is any 3D game **circling a
small room** (or walking a loop) at moderate speed: texture + parallax +
repeat coverage in one clip. None of the current sources has all three.

The decisive test is a short `dzog-gen --dense` probe on the primary
(registration count + relIQR < 0.35); the probe above ranks candidates, the
generator confirms.
