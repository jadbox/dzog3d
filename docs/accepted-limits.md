# Accepted limits and deferred work

This is the record of items that are **not** open tasks. Each is either a
deliberate design decision with a falsifier, or work that is out of the current
contract. `tasks.md` points here; the gates do not depend on these items.

| Item | Status | Why / evidence | Reopen when |
| --- | --- | --- | --- |
| Rigid released-fragment correction | **Accepted design** | A released wall chip is rigid; free-vertex shell integration diverged (y −8, p95 108 ms, recorded loser). Per-vertex support contact prevents a vertex resting in a blocked cell. | A scene needs a fragment to bend or stack with per-vertex deformation; then implement a support-projected deformable component. |
| Wood close-up p95 (35.5 ms) | **Accepted per camera** | Close-up panel-and-floor camera: room 21.95 + section 13.65. The 26–31 ms band belonged to the wider camera. 60 fps gate remains the room view (`--bot`/`--audit` 16–18 ms at 720p; `--outdoor` 1080p ≈16 ms). | A product scene runs at 60 fps with the close-up target; recover the section share in the chart/fog shading. |
| Terrain faceting / heightfield LOD | **Accepted LOD** | Terrain detail octave + smooth clump landed; faceting is the 256×256 heightfield's geometric normals. | A terrain-normal smoothing pass is scheduled as asset/LOD work. |
| Fog / room-shading headroom (≈5 ms) | **Deferred optimisation** | Not a correctness gate; the room views meet the budget. | A scene misses the frame budget with the field on. |
| q2 positions-only vertex fallback | **Accepted fallback** | Producers publish `LevelTriangle.vertices`; the exact-corner path is used only by positions-only producers (q2 loader) and is labelled. | The q2 loader publishes indices. |
| P4 event stream (projectile → sheet/bulk/GI/scatter/audio) | **Deferred feature** | The contact emits one two-way impulse; the renderer/GI projection exists. The multi-consumer event is a feature, not a contract gap. | Audio or light/impact events are scheduled. |
| Rigid tile rebuild | **Deferred optimisation** | Rebuild-all is correct and within budget for the demo sizes. | Tile edits grow large enough to matter. |
| Interactive frame-path slowdown | **Measured, priced** | The window now logs per 60 frames: at 1280x720 the frame is step 6.5 + prepare 0.4 + upload 1.5 + **render/present 41.8 ms** with 1 piece; the engine terms stay flat as pieces grow (`--stress 8`: step 4-13, prepare 1-13, upload 2-6, render 11-23 at 640x360). The catch-up loop is capped at 4 steps/frame and drops the excess, so a slow frame cannot spiral. | A scene needs 60 fps in the window; recover the render/present term (resolution, vsync, GPU pass cost), not the field. |

**Rule:** an accepted limit is not a silent failure. It has a reason, a number
where one exists, and a falsifier. Anything without those belongs in
`tasks.md`, not here.
