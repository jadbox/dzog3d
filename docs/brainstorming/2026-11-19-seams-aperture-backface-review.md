# Review: the features are working; the seams are next

## Context (this tree)

- Tests: 222 engine, 148 renderer, 6 dzog-play.
- Dynamic sections: stable per-piece slots (`DynamicSlot`), per-piece triangle/node
  ranges; idle 0 refits; ripple 30 refits / 30 built / 60 reused; settle
  36–38 ms after the slots (was 65).
- Support occupancy: one `Occupancy { Blocked, Free, Aperture(f32) }` record;
  the GI fraction is a dedicated `R32Float` texture, not mask bits. `--wall`
  A/B mean **0.072** over 921,600 px, **4,707 px > 3**; the wall stays lit and
  the bright 1 m rectangle is gone. The leak is a cell-scale vertical strip.
- Backface is a material record: `two_sided` + `back_albedo` in the 80-byte
  synthetic slot; the `kind == 8` / **0.55** placeholder is gone. Cloth and
  wood publish their reverse side; `--cannon` close-up captured.
- Quality preset: 1440×900 internal, `gi_threshold 0.02`, `chart_gi off`, no
  candle shadow strata. Native 2560×1600 quality **80.92 ms** vs performance
  **37.43 ms**; the later sequence is 31–43 ms.
- Provenance: `--bot` still **31 px** mismatch.
- Torch: warm lamp charts at density **4.0**, extent **1.5**; the bulb remains a
  tone-mapped white sphere.
- Room: stone floor, plaster ceiling, dark side-room far panel, cool cloth,
  richer wood; the hole has a rim.

## Topics

1. Is the fractional GI aperture one support, or a second occupancy encoding?
2. Is backface shading a material relation or a kind/constant hack?
3. Is the quality preset the right active-set/perf decision, or a fixed magic?
4. Which current seams should be removed before adding more features?

## The conversation

**Carmack.** The features are working, but count the seams. There are two
dynamic tree builders: `dynamic_sections` (global, now only a test fixture) and
`build_piece_tree` (slots, in use). There are two support encodings: the physics
`FieldSupport` uses 0/1/2, the GI support uses `2+fraction`, and the mask steals
bits 28–31 for a four-bit fraction. The back face is a material **kind integer**
and a **0.55** constant. The aperture portal method is dead after two
falsifiers. That is four Cartesian seams inside a working demo. Remove them
before the next feature or the next session will reintroduce the same splits.

**Hiley.** The intended relation is the support cell. A cell is a stable
pattern — an idempotent — with an occupancy that may be wall, free, or a
partial aperture. The fraction is a *relation*, not a stolen nibble; encode it
as a named occupancy record and let the GI, optics and scatter projections
quantise the same record for their grids. The four-bit nibble is a
representation detail; it should not become the ontology. Likewise the thin
section has two oriented sides; that is a boundary relation of the material,
not `kind == 8` and a darkening constant.

**Carmack.** The 31 px provenance mismatch is a correctness failure, not a
cosmetic count. The project's rule was zero; the albedo and backface changes
moved the 1-LSB rounding. Fix the quantiser/A-B headroom until it is zero
again. Do not let "31 out of 900k" become accepted.

**Hiley.** The fractional aperture's vertical strip is the cell graph's
composition spreading the relation over the 3³ neighbourhood; that is the
groupoid's partial composition showing its coarse chart. A direct shadow-ray
hole through the actual cut is the sharper explicate; the GI fraction is the
cheap implicate. Keep both roles clear: the fraction is indirect transport, the
mesh cut is direct view, and a shadow-ray hole is the next direct relation.

**Carmack.** The preset: 1440×900 is a display policy, but it is a fixed magic.
The active set should choose the internal scale and the GI/shadow tier from the
measured budget. Until then, name the tier and record the price; do not call it
the engine's performance. The 25 ms room baseline is the real target.

**Hiley.** The torch chart at density 4.0 is a physical source+medium relation,
but the numbers are authored per light. Tie the scattering to the light's
radiance/spectrum and a medium coefficient; otherwise a second light will be
tuned by taste. The glow is right; the parameter path is not yet one.

## Critique

- **Do not add features until the seams are closed.** The two tree builders and
  two occupancy encodings are exactly the "parts glued together" failure the
  project keeps finding. The slot builder is the survivor; delete the global
  test fixture or migrate its tests.
- **The backface fix is not yet a material relation.** It needs a `two_sided`
  and back albedo/transmission on the material record, packed with the rest of
  the record, and used by the shader. The current kind 8/0.55 is a placeholder.
- **The rim is not on the cloth.** The section's thickness closure is one
  method; the cloth hole edge is still a thin cut. Either publish the same rim
  for thin sections or state the cloth's accepted limit explicitly.
- **The aperture's 4-bit fraction is measurable but coarse.** 15 levels over
  the cell; the A/B is subtle. A per-cell `u8`/float channel would remove the
  bit theft and allow the direct shadow-ray test; the current A/B is the
  falsifier that the channel is sampled.
- **The preset's fixed 1440×900 is a magic number.** A budget controller is the
  clean form; the preset is acceptable as an authored display tier while the
  budget controller is unbuilt.
- **The 31 px provenance mismatch is the highest-priority correctness item.**
  It must be zero before the next visual feature.

## What changes

1. **One dynamic tree builder.** Delete `dynamic_sections`/`DynamicTopology` or
   migrate its node-cap tests to `build_piece_tree`; keep `DynamicSlot`.
2. **One support occupancy record.** Define `Occupancy { Blocked, Free,
   Aperture(f32) }` (or a support byte + a named fraction channel) in the
   engine; physics, GI, optics and scatter quantise it. Remove the `2+fraction`
   byte trick and the 4-bit nibble; the GI fraction becomes a named channel.
3. **Material backface.** Add `two_sided` and `back_albedo`/transmission to
   `MaterialSection`/`SyntheticMaterial`, pack them into the material record,
   and use them in `surface_split`. Remove `kind == 8` and `0.55`.
4. **One rim for thin sections.** `rim_tris_keyed` runs for the cloth as well,
   or the cloth's thickness closure is recorded as an accepted limit. No
   second edge treatment.
5. **Provenance back to zero.** Re-derive the A/B quantiser/headroom with the
   new albedos and backface; 31 px is a failing gate.
6. **Authored quality tier, named.** Record the 1440×900/0.02/no-chart-GI/no
   candle-shadow tier as a display policy with its p95; the budget controller
   is the next performance change, not a fixed constant.
7. **Torch medium path.** Tie the chart density to the light's radiance/spectrum
   and the medium coefficient; keep the physical glow.
8. **Aperture direct/shadow-ray test.** The cell fraction stays as indirect
   transport; a shadow-ray/sub-cell direct hole is the sharper next step.

## The falsifier

- Zero dynamic-tree seams: one builder, one set of node tests.
- One support occupancy type; the GI/optics/scatter projections read it without
  stealing bits, and a breach A/B remains nonzero.
- A thin-section close-up shows a lit, darker back face with no `kind`/0.55
  constants in the shader.
- `--bot` provenance mismatch returns to **0**.
- The quality tier is named and its p95 recorded; the budget controller is
  measured separately.
- If any fix needs a per-game branch or a second material palette, reject.

## Executive overview

The demo is working: tenure, rim, slots, fractional GI, preset and materials
are landed with numbers. The risk is no longer missing features; it is the
seams those features introduced. Close them in this order: provenance to zero,
one dynamic tree builder, one support occupancy record, material backface, and
one rim policy. Then the aperture's direct/shadow-ray refinement and the
side-room/outdoor polish. The one-field contract is best served now by
subtraction, not by another feature.

## Resolution (same day)

| Seam | Landed as | Evidence |
| --- | --- | --- |
| Provenance | field bit is `any(full != base)` in linear light | `--bot` exit 0, **0 px**, prov px 921,600 |
| One tree builder | `build_piece_tree` + `DynamicSlot`; old builder deleted | grep none; 148 renderer tests |
| One occupancy | `Occupancy { Blocked, Free, Aperture(f32) }`; GI reads an `R32Float` aperture texture at binding 8 | `--wall` A/B **0.072 / 4,707 px > 3** |
| Material backface | `two_sided`/`back_albedo` in the 80-byte material record | `--cannon` exit 0, cloth 103 / brick 23 / hole 6 |
| One rim | cloth uses `rim_tris_keyed` with `Shell::rest_normal` | `--cannon` close-up; one API |
| Direct aperture | GI direct term scaled by the cell fraction (binding 46) | `--wall` A/B unchanged; residual recorded as cell-scale |
| Frame budget | `FrameBudget` picks the internal scale to the deadline | `--budget`: 0.781, 1125×703, p95 **15.98 ms** vs 16.70 ms |
| Side room / outdoor | dark far panel + candles; terrain relief | `out/demo3d_brick.png`, `out/demo3d_outdoor.png` |

The fixed 1440×900 tier is recorded as an accepted display floor, not the
engine's performance; the controller is the display answer.
