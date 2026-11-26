# Accepted limits and deferred work

This is the record of items that are **not** open tasks. Each is either a
deliberate design decision with a falsifier, or work that is out of the current
contract. `tasks.md` points here; the gates do not depend on these items.

| Item | Status | Why / evidence | Reopen when |
| --- | --- | --- | --- |
| Oblique fitted planes as panels | **Accepted limit** | The panel record is an axis-aligned box (min/max + pattern), so 2 of 8 fitted planes (ow2 evidence) cannot be a panel without oriented quads. Measured: with plane-inlier points only, the relational gate agrees 0.054. | A scene needs an oblique surface to occlude or support; then add oriented panels to the record, G-buffer and GI together. |
| Rigid released-fragment correction | **Accepted design** | A released wall chip is rigid; free-vertex shell integration diverged (y −8, p95 108 ms, recorded loser). Per-vertex support contact prevents a vertex resting in a blocked cell. | A scene needs a fragment to bend or stack with per-vertex deformation; then implement a support-projected deformable component. |
| Wood close-up p95 (35.5 ms) | **Accepted per camera** | Close-up panel-and-floor camera: room 21.95 + section 13.65. The 26–31 ms band belonged to the wider camera. 60 fps gate remains the room view (`--bot`/`--audit` 16–18 ms at 720p; `--outdoor` 1080p ≈16 ms). | A product scene runs at 60 fps with the close-up target; recover the section share in the chart/fog shading. |
| Terrain faceting / heightfield LOD | **Accepted LOD** | Terrain detail octave + smooth clump landed; faceting is the 256×256 heightfield's geometric normals. | A terrain-normal smoothing pass is scheduled as asset/LOD work. |
| Fog / room-shading headroom (≈5 ms) | **Deferred optimisation** | Not a correctness gate; the room views meet the budget. | A scene misses the frame budget with the field on. |
| q2 positions-only vertex fallback | **Accepted fallback** | Producers publish `LevelTriangle.vertices`; the exact-corner path is used only by positions-only producers (q2 loader) and is labelled. | The q2 loader publishes indices. |
| P4 event stream (projectile → sheet/bulk/GI/scatter/audio) | **Deferred feature** | The contact emits one two-way impulse; the renderer/GI projection exists. The multi-consumer event is a feature, not a contract gap. | Audio or light/impact events are scheduled. |
| GI aperture leak scale | **Accepted cell scale** | The fractional aperture is one GI cell; `--wall` A/B 0.072 with 4,707 px > 3. The structural shadow ray transmits the same fraction at the blocker, but the visible residual is the indirect 3³ composition. | A sub-cell GI representation (direct shadow-ray hole) is scheduled; then the leak must shrink, not merely move. |
| Fixed 1440×900 tier above 16.7 ms | **Accepted display policy** | The tier is an authored quality floor: 1440×900 reads ~26–27 ms. `--budget` picks the largest scale for the deadline and passes at 0.781 / p95 15.98 ms. | A scene needs 1440×900 at 16.7 ms without the controller; then cut per-pixel field cost. |
| Rigid tile rebuild | **Deferred optimisation** | Rebuild-all is correct and within budget for the demo sizes. | Tile edits grow large enough to matter. |
| ~~Interactive frame-path slowdown~~ **Recovered** | **Fixed** | The window now presents with `AutoNoVsync` and caps catch-up at 4 steps. 1280x720 probe: **render 10.2-10.9 ms**, steps/frame 2, **dropped 0** (was 41.8 ms, 56/60 dropped under Fifo). Engine terms: step 3.4, prepare 0.5, upload 1.5 ms. The stall was vsync-present blocking, not the field. | Reopen only if a compositor forces Fifo and the frame budget is missed. |
| GI field band at the floor-wall junction | **Accepted field-quality limit** | The 95 % surface fix leaves one residual: the GI field's bright band at the floor-wall junction flashes on a smooth walk (max frame-diff **13.43**, `field0` **1.56**). It is the field's **real** floor/wall GI difference, not convergence (`RHEO_GI_DEBUG`: settled, `any_dirty false`) and not the corner offset alone (offset 1.5→0.5 cells: 13.43→11.16; a field-boundary redefinition — solid boundary cells carrying their incident free-neighbour flux + a 0.5-cell sample — gave 13.43→**11.96** but brightened the GI 5 %). | A **finer GI field near the junction** (a local refinement of the band) must remove the spike to the `field0` level; the boundary redefinition is implemented and measured but not clean enough to land. |

**Acceptance:** the user accepted this record as the completion bar for the
current stage on 2026-11-18 and closed the stage on 2026-11-19, after the
ceiling breach landed as a framed matter section (wall + ceiling pass).

**Rule:** an accepted limit is not a silent failure. It has a reason, a number
where one exists, and a falsifier. Anything without those belongs in
`tasks.md`, not here.
