# Generator design review — closing the visual gap (2026-11-24)

## What the last weeks closed, and what they did not move

The recent sessions closed the *evidence* gates — H6 (held-out renders), P1
(relational coherence via the bounded fitted-plane shell), P2 (playable
coherence), P4 (generalization controls and cost) — and earlier work landed the
renderer's *foundations*: the `HolonComplex`, the Clifford radiance cascade,
provenance-bound contrast (H12), and the `HolonTree` unfolder. All of it is
measured, and all of it is *scaffolding*.

None of it changes how a generated room *looks*. A Wolf3D seed still renders as a
flat-shaded box because `theme fit` binds only per-panel albedo, roughness and
metal. The micro-form descriptors — brick chamfer/mortar, weave anisotropy, wood
grain, relief amplitude — exist in the shader but are authored defaults, never
inferred from the footage. The seed contract forbids per-texel bitmaps, so the
only route to texture-level feel is **procedural micro-form synthesized from the
observed frame's spatial statistics**.

The visual milestone the metric work never produced is the next one.

## The determination

Style transfer is a provenance join, not an average (§6b.2). It has been a join
at the *colour* level. The elegant next step is the same join at the *form*
level: infer each observed panel's material form from the statistics of the
pixels that project onto it, and bind that form to the panel's micro-form
descriptor. One relation — statistics to descriptor — not a texture asset and
not a per-material branch.

`theme fit` already projects every panel through the observed camera and
accumulates colour per provenance rank. The same pass can accumulate **form
statistics**, per panel:

| statistic (computed on the projected patch) | material form it evidences |
|---|---|
| 1-D spatial periodicity along the two tangential axes (FFT peak + spacing) | brick / tile: `form = brick`, `form_scale = spacing` |
| periodicity direction relative to the panel basis | mortar/grout axis (the `brick_local` grid rotation) |
| grain anisotropy (directional variance ratio) | wood / cloth weave |
| high-frequency isotropic energy vs. low-frequency contrast | stucco/plaster (high HF) vs. smooth metal (low HF) |
| edge density / contrast of the patch | relief depth `form_depth` |

These map onto the existing `MaterialForm` (`form` kind, `form_depth`,
`form_scale`, frequency) that `room.wgsl` already evaluates. Inferred form is
`Observed` and outranks authored, exactly as colour does; a panel with no
observed patch keeps its authored form.

Why this is elegant rather than more machinery:

1. **One law, one descriptor.** The shader already has `brick_local`,
   relief and weave; they are *parameterised by the form descriptor*, not by new
   code. The inference only writes the descriptor.
2. **Form, not magnitude.** The classifier reasons about *periodicity*,
   *anisotropy*, *spectral energy* — shapes of the signal, not pixel values.
   It is the same "distinction" logic the rest of the engine uses.
3. **No per-game branch.** Wolf3D stone/brick, Doom tech panels, Quake 1/2 metal
   and grates are all *form classes* the same classifier reaches; the game only
   changes the observed statistics, never a code path.
4. **Provenance is preserved.** Inferred form is labelled; it never upgrades a
   panel that was never observed.

## Concretely, per target

- **Wolf3D** — brick/stone walls: strong 1-D periodicity → brick descriptor with
  the measured spacing; mortar at the observed contrast. The "stone dungeon"
  read comes out of the statistics, not an authored palette.
- **Doom** — techbase panels: low-frequency contrast + sharp edges → panel seams
  as a coarse tile form; emissive strips stay the authored lights.
- **Quake 1 / Quake 2 RTX** — metal panels, grates, pipes: anisotropy → brushed
  metal or grate weave; the H12 contrast bound and the field's specular already
  supply the lighting; the form supplies the surface structure.

## Measurement and proof

1. `theme score` must not regress (the colour join is unchanged).
2. A **form-consistency metric**: per observed panel, the predicted micro-form's
   statistics (periodicity, anisotropy, energy) vs the observed patch's, as a
   dimensionless distance. Certifies the form join the way `theme score`
   certifies the colour join.
3. **Visual milestone** (the one that has been missing): side-by-side MP4s in
   `out/` — source frame | authored seed | observed-styled seed — for Wolf3D and
   Quake 1, continuing the index. A passing form metric must be visible.

## Falsifiers

- If the form inference produces a descriptor that *lowers* `theme score` or the
  form metric, the join is wrong and must be reverted.
- If two panels with the same colour get the same form but should differ, the
  statistics are too coarse (anisotropy/spacing are the discriminators; revisit
  the patch resolution before adding a class).
- If a panel's inferred form oscillates across views (periodicity measured from
  an unstable patch), the form must be accumulated and ranked exactly like
  colour, never averaged.

## Ordering (see `tasks.md`)

1. G1 material-form inference → micro-form synthesis (the visual win; no new
   footage — uses the existing observed style fits).
2. P3 observed mover (needs the body-dominant clip).
3. P0 relation F1 (needs the two-surface clip).
4. S2D non-SfM capture (field-side panel definition).
