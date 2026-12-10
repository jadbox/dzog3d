# Tasks

> Direction reset (2026-12-10): **demo3d is the flagship.** Video→3D is frozen at
> its gate (one-command pipeline + `verify_world.py`, bundles out/981/984) and is
> not the main line. The world should see what the engine *is*, not what it can
> reconstruct. Design truth: [`docs/whitepaper.md`](docs/whitepaper.md);
> measured evidence: [`docs/ledgers/progress.md`](docs/ledgers/progress.md).

## Mission

Show, in one reel and a handful of probes, why dzog is not another renderer:
**one field** whose geometry and light are two faces; apertures as relations;
matter from the field; provenance per pixel; 1080p in budget. A viewer should
see a capability no splat, NeRF or path tracer has.

## Done (2026-12-10)

- **Film fixed three ways.** The provenance readback assumed 4 B/px on an
  Rgba32Uint target and panicked at the first read; the camera flew to 4 km and
  spent its last third on a flat horizon; it composed at 720p while claiming
  1080p and showed the shot's aftermath. Now: a loop (range → portal → terrain
  → back), 1920×1080, firing a heavy soliton on camera at 0.6 s and arrows at
  1.6 s, five sub-steps per frame on the fixed 1/120 clock.
  `out/294_demo3d_outdoor_4km.mp4` (AV1 1080p 24 fps), sheet out/1000.
- Gates green: `--fixture` parity 0 px, bench p95 16.62 ms at 1080p, suites
  100 + 205.

## P0 — Robustness (every probe must pass, and prove it)

1. **Probe sweep.** Run every demo3d mode (`--cloth`, `--glass`, `--soliton`,
   `--swarm`, `--wall`, `--waterfall`, `--wood`, `--banner`, `--breach`,
   `--wind`, `--escorts`, `--density`, `--emitters`, `--holon`, `--living`,
   `--sequence`, `--budget`, `--audit`, `--qa-fabric`, `--e1`) and record exit
   code + artifact + printed verdict. Fix anything that panics or reports
   failure. Gate: a sweep script that exits non-zero on any regression.
2. **Determinism:** `--fixture` twice must match (already 0 px); extend the same
   check to the film's first frame.

## P1 — The capability panel (one image, the whole claim)

3. **Aperture consequences.** One aperture record: block it and show light, GI
   and collision all change on the same frame (`--wall` already does the light
   A/B; extend to a doorway whose opening brightens the room and lets a body
   through). This is the README's strongest claim.
4. **Provenance reveal.** A frame tinted observed/inferred/stale over the
   authored scene, with the fractions printed.
5. **The "why different" sheet.** Four panels: one-field light+geometry, the
   aperture, field matter (soliton), provenance — each with its measured number.

## P2 — The reel

6. **Feature reel** from the probes above, cut together at 1080p, `out/` index.
7. **Budget line** printed on the reel: p95 ms at 1080p.

## Frozen

- Video→3D: pipeline + verifier kept, no new work. Bundles out/981/984 remain as
  the assimilation proof if asked for.
- Open reconstruction items (reflectance channel, dynamic body in the observed
  path, cross-view blend) are recorded in the ledger and wait.
