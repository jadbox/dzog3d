# Video seed -> Holon level: plan and first audit

**Date:** 2026-12-12. **Status:** proposal + measured seed audit.
**Source:** `sources/film-run.mp4` (24.7 s, 1920x1080, 30 fps).
**Bundle:** `out/984_pipeline_hfov96.rheob` (39 MB; 16 observed views).

## 1. What the seed actually is

The film-run seed is a covered pavilion: wooden posts and beams, a board
ceiling, a sided wall, a concrete path, benches, planting, overcast sky.

Measured in the bundle and pipeline:

| Item | Measured |
|---|---|
| observed views | 16 |
| observed pose render | matches the footage; pavilion legible |
| observed-pose MAE / NCC | 4.02 / 0.991 (pipeline ledger) |
| midpoint MAE / NCC | 3.63 / 0.993 |
| carrier | 454,372-triangle contact surface + density march |
| observed points | 59,441 (scene count); 61,721 in evidence |
| scene room | `[-2.937, 0, -3.266] .. [1.344, 4.423, 0.400]` |
| scene camera | `[0.160, 1.600, -0.806]`, fov 64.17 |
| observed pose `0001` | `[0.000, 0.394, 0.000]`, fov 64.17 |
| walk support | 109 cells, **39 walkable**, **path 1.0 m** |
| walk floor | `y = -1.33`, eye 1.73 m |
| `--extent` | panic: density length 49,929,510 requested, 32,874,496 present |

The observed view is good. The world is a **narrow observed strip**, not a
level. The generator did not fail to reconstruct the pavilion; it failed to
have anywhere to go outside it.

## 2. The real blocker: two frames, two supports

The bundle currently carries:

- a **scene seed** (room, camera, panels) in one frame: floor `y = 0`, camera
  `y = 1.6`;
- an **observed field** (appearance, density, mesh) in another frame: floor
  `y = -1.33`, camera `y = 0.39`.

The walk uses the density/occupancy support; the scene panels are not the walk
support. The 1.0 m path is the observed density component, not a generator bug.
Adding Holon panels/capsules without unifying the frame would produce geometry
that renders beside the pavilion but is offset from it, and a walk that cannot
cross into it.

The first gate is therefore **one canonical frame and one support**, not a
prettier extension.

## 3. The extension concept: the pavilion courtyard

Do not generate a city around a 4 m corridor. Extend the video's own world
through a legitimate threshold:

- The observed pavilion is the **threshold**.
- The path continues through a **gate/arch** at the end of the observed strip.
- Beyond it: an inferred **courtyard** — the same colonnade wrapping a small
  pool/garden, benches, planting, a far wall, a return loop.
- All inferred parts are labelled `Inferred`; the observed pavilion is never
  upgraded or rewritten.
- The camera can walk from the observed pavilion through the gate, around the
  courtyard, and back. The threshold hides the photogrammetric/procedural seam:
  a gate is a legitimate aperture, not a texture blend.

This is the Holon layer doing real work: the video supplies the **relations**
(post rhythm, wall plane, roof height, path width, palette, sky), and the Holon
grammar supplies the **whole** that the observed strip is a part of.

## 4. The pavilion grammar

Parameters carried by the seed (from the generator's measured family and the
scene/evidence):

| Parameter | Seed value / source |
|---|---|
| bay span (post spacing) | ~1.45 m measured; use observed post row |
| post radius | ~0.30 m measured |
| wall height | ~1.90 m measured |
| roof height | ~3.12 m measured |
| path width | ~2.60 m measured |
| fov | 64.17 deg |
| floor | `y = 0` scene / `-1.33` density; canonicalize first |
| wall plane | `x = 1.344` scene; observed wall family |
| palette | observed panel albedo/accent; sky is observed-inferred |
| sky | observed sky section (`sun`, haze, dome) |

Grammar (`PavilionFamily`):

```text
seed -> floor/path plane
     -> post row at measured span, two sides
     -> beam + roof slat grid at measured height
     -> wall bays on the building side
     -> benches/planters at measured rhythm
     -> gate/arch at the observed end
     -> courtyard: colonnade loop, pool, planting, far wall
     -> return loop to the observed gate
```

Forms are the existing Holon primitives: `Panel` for floor/wall/roof/bench,
`Capsule` for posts/beams, `Sphere`/field body for planting. One grammar, N bays;
no per-game branch.

## 5. One support

The bundle must carry one `FieldSupport` in the canonical frame:

- **Observed component:** the measured density/occupancy and mesh.
- **Inferred component:** the generated floor/walls/posts, projected into the
  same support grid.
- **Union:** the walk/nav reads the union; the renderer reads the observed
  mesh/appearance where it exists and the generated scene elsewhere.
- **Provenance:** observed cells stay observed; generated cells are inferred;
  no local upgrade.

This is a general engine feature: **support from observed occupancy + scene
panels**, not a film-run special case. The current `nav` already walks a support
field; the missing piece is the union and the frame transform.

## 6. Gates and tests

Pre-register each gate; every metric has a negative control.

### P0 — Frame and support unification

- Scene floor vs density floor residual < 0.02 m.
- Scene camera vs nearest observed pose residual < 0.02 m (position and angle).
- Observed-pose MAE/NCC unchanged (4.02 / 0.991) after the transform.
- Control: the current split bundle, measured at the same poses.

### P1 — Observed envelope and provenance

- Generated geometry lies only outside the observed coverage.
- 100% of generated parts are `Inferred`; zero observed upgrades.
- Control: a flat extension with no grammar; it should be worse at the boundary.

### P2 — Boundary continuity

- Floor height step at the gate < 0.01 m.
- Post spacing residual < 0.02 m; wall plane residual < 0.02 m.
- Roof line continuous; no gap larger than one bay.
- Control: randomized bay spacing; it should fail the same metric.

### P3 — Free-roam

- Walk from an observed pose through the gate, around the courtyard, and back.
- Path length > 20 m; min clearance >= body radius; max step <= step height.
- Aperture pass and return true; no non-finite collision step.
- Control: observed-only support; it should still be 1.0 m.

### P4 — Visual coherence

- Contact sheets at the gate from both sides, four angles.
- Observed region diff; boundary edge/SSIM; material/light match.
- Eyes for obvious defects only: holes, seams, floating/sinking, z-fighting,
  texture stretch, wrong scale.
- Control: a hard cut with no gate; it should show the seam.

### P5 — Performance and cost

- 1080p p95 <= 16.7 ms interactive; <= 41.7 ms for 24 fps output.
- Bundle growth measured; extension support cells and regions reported.
- Control: observed-only bundle at the same pose.

### P6 — Public artifact

- Free-roam clip, 30-45 s, 1280x720 or 1080p, 24 fps, AV1 + AAC, no text.
- Starts in the observed pavilion, passes the gate, explores the courtyard,
  returns; the viewer can tell the world is larger than the footage.
- Optional: the One Wave pulse in the courtyard (separate artifact).

## 7. Scientific visual judgment

The eye is an artifact detector, not the quality gate.

1. **Metrics first.** Observed parity, boundary residuals, walk path, provenance,
   p95. Report the control beside each number.
2. **Fixed camera grid.** Render a 3x3 or 4x4 pose grid around the gate and the
   courtyard; difference images against the observed-only control.
3. **Geometry probes.** Fit floor/wall/roof planes; histogram post spacing;
   measure the floor step at the gate; check support/walkable cells.
4. **Contact sheets for obvious defects.** Look for holes, seams, floating,
   z-fighting, texture stretch, wrong scale. A defect found by eye becomes a
   metric if it can recur.
5. **Blind-ish review.** Show the free-roam clip without provenance overlays;
   ask a viewer to describe the world and the transition. If they cannot say
   "the pavilion continues through a gate into a courtyard," the cut failed.

## 8. Stages

| Stage | Work | Artifact | Gate |
|---|---|---|---|
| 0 | Frame/support audit; canonical frame; fix `--extent` length bug | audit + test | P0 |
| 1 | Observed envelope; choose gate; static pavilion extension | gate stills | P1/P2 |
| 2 | Support union; walk observed -> courtyard -> return | 15 s clip | P3 |
| 3 | Courtyard, pool, planting, materials/light match | 30 s clip | P2/P4 |
| 4 | Free-roam public clip | `out/1050_...` | P4/P5 |
| 5 | One Wave in the courtyard | `out/1051_...` | P6 |

Do not start Stage 3 before P0/P3. A beautiful courtyard in the wrong frame is
the same failure as the forest: a conventional scene with an invisible field.

## 9. Risks and fallbacks

- **Photogrammetric/procedural seam.** Hide it at a gate/arch; do not blend two
  surfaces. If the seam is still obvious, restrict the extension to the far side
  of an occluder and make the gate a real threshold.
- **Frame conventions.** The scene and density frames are already split. Make
  the observed appearance/density frame canonical, transform the scene seed into
  it, and test at an observed pose before adding geometry.
- **Support union.** The walk currently reads density only. The union with scene
  panels is a general nav change; gate it with the observed-only control.
- **Performance.** A colonnade of capsules/panels is cheap; the observed mesh
  and density still dominate. Measure p95 at 1080p.
- **Overclaiming.** The extension is inferred, not recovered. Provenance and
  the observed-only control keep the claim honest.

## 10. Why this is a massive win if it lands

The viewer starts in a real, recognizable pavilion reconstructed from a phone
video. They walk through a gate into a courtyard that was never in the footage,
but the posts, wall, roof, path, palette, and sky are the same world. The
engine did not replay the video or hallucinate a generic level; it inferred the
**whole** that the observed strip is a part of.

That is the Holon claim made visible: one seed, one support, one scene, with
observed and inferred forms composing into a world you can walk through. The
One Wave demo then has a real place to happen.
