# Generality: 3D and isometric are different projections (2026-12-09)

The mission is a general game-world reproducer: 2D, 2.5D, isometric, and 3D on
one field. The engine's motto already says *one field, many lawful
projections*. The question is not whether isometric belongs — it does — but
whether it is the same test as the 3D field, and whether to run it now.

## They are not the same projection

| | 3D perspective | Isometric / 2.5D |
|---|---|---|
| Observer | free, moves through the volume | fixed relative to the ground; the *character* moves |
| Depth | a real volume; DP2/mm gives surfaces | a ground plane + sprite layers; depth is nearly degenerate |
| Camera | PINHOLE with parallax | near-orthographic/affine, weak parallax |
| Novel view | a new camera pose | the same projection over a new map region |
| Playability | support, apertures, free roam | map tiles, walkability, actor/sprite separation |
| Failure mode | disocclusion / capture holes | mistaking sprites for geometry; planar depth |

The current `dzog-gen` assumes a PINHOLE camera and a 3D depth volume. On an
isometric clip the camera-follow translation over a plane is close to
orthographic; COLMAP can register it but the depth is degenerate, and the
character/monsters are sprites whose pixels have the *background's* depth. The
3D density/support gate would report a failure that belongs to the profile,
not to the engine.

This is the "metrics certify a reconstruction, not a scene" lesson again. An
isometric bundle is a **map with layers and a fixed observer**, not a 3D
volume observed from anywhere. Its honest gates are map/tile coverage,
character support on the plane, sprite/actor provenance, and navigation — not
novel 3D-view MAE.

## Order (best judgment)

1. **Lock the 3D general case first.** Cyberpunk walk (primary) and Doom
   (playability/aperture control) with the current pipeline: registration,
   relIQR < 0.35, all-views appearance + depths, novel coverage gate. This is
   the case the field was built for and the one the coverage law just proved.
2. **Then add an isometric/2.5D profile** (`dzog-gen --ortho` or equivalent):
   affine/orthographic camera model, ground-plane prior, sprite/actor
   separation with provenance, 2D navigation on the plane, and a map-coverage
   gate. Candidate: Diablo2 desert (isometric, revisit 0.49, texture 675);
   Blake Stone is 2.5D first-person (flat walls), a separate control.
3. **Unify only after both pass**, on the shared support and provenance. The
   renderer already supports 2D slices and billboards; the gap is the
   generator's camera/depth profile, not the field.

## Why not test both now

The 3D case is one confirmation away (the cyberpunk probe); the isometric case
needs a new camera model, a sprite/actor layer, and a different gate. Running
isometric now with the 3D gate would produce a negative that says more about
the profile than the engine, and it would split the current coverage work. The
wise order is to finish the 3D general case, then build the isometric profile
deliberately, with its own falsifiers.

## The test that would settle it (when taken)

Diablo2 desert, 20 s: `dzog-gen --ortho --dense`; gate = registered views,
ground-plane reprojection error, sprite/actor separation F1 against a hand
mask, and a character-walk traversal over the map. If the map walks and the
sprites stay actors (not geometry), the projection is real; if the sprites
become walls, the profile is wrong.
