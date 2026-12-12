# Realtime, precise iteration after the carrier blocker

**Date:** 2026-12-12. **Status:** process proposal; measured context below.

## What is true now

- `scripts/frame_audit.py out/1050_pavilion_mesh.rheob` → **PASS**.
- Observed pose parity → **MAE 0.0000 / max 0.0**.
- Support union, synthetic extension: **210 cells / 105 walkable / 14.0 m**
  vs observed-only **160 / 77 / 9.0 m**.
- Scene-only/no-appearance extension renders the pavilion (posts, benches,
  roof, floor).
- Default court pose still reads as observed dots/smear: the observed
  surfel/dense base wins over the inferred mesh.
- Suites **105 / 319 / 215**.

The failure is not a missing model. It is a **carrier stack**:

1. observed surfels / dense appearance (radiance base),
2. observed mesh / DMESH4 (geometry and depth),
3. scene panels / capsules (inferred extension).

Each layer is a separate representation with its own resolve. `play.rs` then
tries to mask one over another. Every fix adds a condition; the court still
shows the oldest carrier. This is Cartesian atomism: the layers were built as
independent things and glued after the fact. The implicate order says the
whole is primary; observed and inferred are **provenance faces of one record**,
not two images to composite.

## What the book changes

- **Implicate/explicate (`UU` 15.3–15.5).** A stable form is a recurrent
  pattern of the whole, not an object placed beside another. The pavilion and
  its courtyard should be two unfoldings of one region/field record. A separate
  observed carrier plus a separate inferred carrier is an explicate
  decomposition that has become the authority.
- **Holomovement (`UU` 15.3).** The extension must be a stable pattern of the
  same movement. The pavilion family is that pattern; it should project once,
  not three times into three carriers.
- **Active information (`UU` 3.2).** The form, not the magnitude, organizes the
  response. Our process should be driven by relation residuals and provenance
  coverage, not by a brighter screenshot or a bigger mesh.
- **Pre-space / p-sets (`UU` 15.10).** The natural record is a region/hit
  integral with provenance, not a stack of image layers. One hit record is the
  p-set projection.
- **Order of orders (`UU` 15.6).** Evaluate at the lowest level where the
  failure appears. Do not judge the final clip while the hit record is split.

## The loop

### 1. One warm session, not a batch run

Use one `rheo-play` process:

- `RHEO_CONTROL` for poses/shots (`pose`, `shot`, `quit`).
- `RHEO_SHADER_DIR=crates/rheo-dzog-render/src` so a WGSL edit is a restart,
  not a rebuild.
- A fixed pose grid around the gate/court, one process, many shots.
- Precompile the pipelines once, then measure p95 **after warm-up**.

The 7-minute court render was a cold-pipeline event, not render cost. A process
that takes minutes to answer one pose cannot be the iteration loop. Keep the
player warm; reserve cold runs for a gate.

### 2. One hit record

Add a debug `SurfaceHit` view and, eventually, one hit buffer:

```text
position, normal, depth,
carrier: observed_mesh | density | scene_panel | background,
provenance: observed | inferred | unknown,
page, confidence
```

The current gbuffer visibility id covers observed triangles only. Scene panels
and density never enter that id, so the observed appearance paints over them.
The hit record makes the winner explicit per pixel. Color it:

- green = observed mesh,
- cyan = density,
- magenta = scene panel,
- yellow = inferred mesh,
- black = background.

Gate G0: at the court, inferred/scene coverage > 60% and observed coverage 0%
outside the gate; at the observed pose, observed coverage is unchanged and
parity remains 0.0.

### 3. One projection

The pavilion family emits **one record** (forms, relations, provenance). The
observed seed and the inferred courtyard are two provenance regions of that
record. Projection adapters may still produce mesh/panels for the current
renderer, but they must not be authored as separate worlds. The product path
resolves the closest hit once and shades it with its provenance; the diagnostic
masks (`RHEO_NO_DENSITY`, `RHEO_NO_DENSE_APPEARANCE`, id masks) stay controls,
never the product.

### 4. The form vector

Change one relation at a time. Record the vector and the control:

| Field | Meaning |
|---|---|
| `observed_parity` | MAE/NCC at the 16 observed poses (must stay 0.0) |
| `coverage` | observed / inferred / unknown % at gate and court |
| `floor_step` | scene floor vs walk floor; boundary step |
| `post_spacing` | measured vs generated bay residual |
| `wall_plane` | boundary plane residual |
| `support` | union cells / walkable / path vs observed-only control |
| `p95` | warm frame cost |
| `seam` | contact-sheet difference across the gate |

No total score. A change that improves `coverage` but moves `observed_parity`
is rejected. This is active information at the process level: the form vector
organizes the next action; the screenshot does not.

### 5. Gates in order

- **G0 hit/carrier:** one winner per pixel; observed only on observed pages.
- **G1 boundary:** floor step < 0.01 m; post spacing/wall < 0.02 m; roof line.
- **G2 support/walk:** observed pose → gate → courtyard → return; > 20 m;
  clearance/step/aperture; observed-only control.
- **G3 visual:** contact sheets, edge/SSIM at the gate, eyes for holes/seams/
  floating/stretch.
- **G4 public:** 30–45 s free-roam clip, no text.

A failure at G0 stops the line. Do not polish the courtyard while the carrier
is split.

## Next three experiments

1. **E1 — hit view.** Add `RHEO_HIT_VIEW` (carrier/provenance per pixel) without
   changing shading. Shoot the fixed gate/court grid. Expected: the court is
   mostly observed/density today; the extension is a minority. This is the
   evidence that the layer order, not the geometry, is wrong.
2. **E2 — one hit buffer.** Put scene panels, observed mesh, and density into
   one depth/id target; shade the closest hit with its provenance. Remove the
   observed-over-inferred masks from the product path. Gate G0.
3. **E3 — warm free-roam.** Use one control session to walk the P3 route and
   measure path/clearance/return; then G3/G4.

## What not to do

- No more masks on the product path. A mask is a diagnostic, not a carrier.
- No more separate extension descriptions (scene panels + mesh + DMESH4) as
  peer authorities. One record, many projections.
- No cold builds or cold shader runs for a single pose.
- No visual judgment before G0. A pretty courtyard on a split carrier is the
  forest failure again.
