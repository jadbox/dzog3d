# One Wave: a public demo plan

**Date:** 2026-12-12. **Status:** proposal, not a confirmed design.
**Inputs read:** Bohm & Hiley, *The Undivided Universe* (chs. 3, 15);
`README.md`; `docs/whitepaper.md` §3.6 and the public-demo record.

## 1. Why the forest failed

The forest is not a rendering failure. It is a **subject failure**.

- The viewer sees capsules, spheres, a flat ground, and a few lights. That is
  the vocabulary of any low-poly engine. The blueprint, the regions, and the
  one support are invisible.
- The demo's uniqueness is an authoring property, not a phenomenon. "One part
  expands into many leaves" is interesting to us; it does not read on screen.
- The subject has no necessary relation to the implicate order. A forest can be
  made by a conventional engine. The demo must show something a conventional
  engine cannot: **one field, many lawful projections, one clock, one support,
  and a camera that can move freely through the result.**

Keep the blueprint and recursive tree work. Change the subject and the visual
language.

## 2. The unique power to show

The book's load-bearing ideas are visual, not verbal:

- **Holomovement.** Explicate forms are relatively stable patterns sustained by
  a continual unfoldment/enfoldment. A form is not an object placed in space; it
  is a recurrent stable pattern of the whole (`Undivided Universe`, 15.3).
- **Active information.** A weak form organizes a much larger activity; the
  effect depends on the form, not the amplitude (`UU`, 3.2). The quantum
  potential is invariant under `R -> cR`.
- **The whole in each part.** The hologram and the ink-droplet model: each
  region enfolds the whole; the explicate image is an unfoldment (`UU`, 15.3–15.4).
- **Pre-space.** Fields and regions are dual; the explicate order is a special
  case of a deeper implicate order; there can be a horizon where local space
  dissolves (`UU`, 15.10).
- **Order of orders.** Similar differences and different similarities; a
  hierarchy of orders, not a single scale (`UU`, 15.6).
- **Nonlocal wholeness.** An experiment is one undivided whole; distant features
  can in-form the local motion without a mechanical signal (`UU`, 3.2, 7).

The engine's honest boundary: it is a classical field/region system using this
formalism, not a quantum simulation (whitepaper §3.6). The demo shows the
**relationship**: whole -> subtle form -> explicate forms. It does not show the
implicate itself.

The demo must therefore be a **causal phenomenon**, not a prettier scene:

> One field excitation passes through one continuous body. Light, cloth, glass,
> wood, water, dust, and a guided swarm answer from the same phase. The camera
> moves freely through the response. At the end, the whole is visibly changed
> by one event.

## 3. The concept: **One Wave**

Working title: **One Wave**. Output: `out/1050_one_wave.mp4`.

A single continuous camera move through a dark, field-grown hall. A small warm
seed at the centre releases one wave. The wave is not a particle effect: it is a
field excitation with a phase front. The hall, the materials, the light, and the
swarm are projections of the same field.

The public read, with no text:

1. Something small releases a wave.
2. The wave reveals the hall as it passes.
3. Everything the wave touches answers: silk tears, glass focuses and cracks,
   wood splinters, water ripples, dust lights, motes organize.
4. The wave returns; the hall settles; the damage/ripples/dust form one coherent
   ring. One event changed the whole.

This is the book's active information made visible at architectural scale: the
wave's **form** in-forms a much larger scene. The wave's amplitude is not the
story; its shape is.

## 4. The shot

One continuous camera move, 35–45 s, 24 fps, no cuts, no text. Slow motion:
simulate at 120 Hz, present at 24 fps.

| Time | Beat | Visual |
|---|---|---|
| 0–4 s | Stillness | Near-black hall; a warm seed; dust; a low pulse. |
| 4–8 s | Release | The wave expands; ribs, arches, and a shallow pool emerge in the mist. Camera drifts forward. |
| 8–14 s | Silk | A hanging silk curtain ripples, stretches, tears along the front. Camera passes through the tear. |
| 14–20 s | Glass | A large glass lens/orb focuses the wave into caustics; the fracture follows the front. Camera orbits. |
| 20–26 s | Water | The wave crosses a black pool; ripples and reflections; camera skims the surface. |
| 26–32 s | Swarm | Luminous motes organize into a nodal ring; the camera passes through; no agent steers another. |
| 32–38 s | Return | The wave reflects from the far wall; dust settles; camera pulls back. |
| 38–45 s | Whole | The hall is still, changed: one ring of tears, cracks, ripples, and settled dust. Hold, fade. |

Visual language:

- Deep teal/blue shadows, warm amber pulse, pale green bioluminescence.
- Volumetric mist and shafts; caustics; bloom; high contrast; filmic grade.
- Close enough to see material relief (silk weave, glass thickness, stone grain,
  wood fiber). The forest failed partly because the camera was far from
  untextured primitives.
- The hall is organic, not Cartesian: ribs, arches, pores, tendrils, a black
  pool. It is one continuous field body, not boxes with props.
- The camera passes **through** the scene, through a tear/aperture. This proves
  the support is coherent from arbitrary views, not a canned camera.

## 5. Technical design

### 5.1 One excitation, many projections

Add a general `FieldPulse`/`PulseSection` to `rheo-dzog`:

- A scalar radial excitation on the one support: phase, arrival, front width,
  gradient, and a form parameter.
- The amplitude is normalized; doubling it must change no material response,
  no path, and no tear. This is the active-information gate.
- A `PulseSample` at a surface/body carries arrival, front normal, and local
  strain/illumination. Every projection reads the same sample.

Projections:

| Projection | Reads | Result |
|---|---|---|
| Volumetric | pulse density/emission | visible front, mist, shafts |
| Cloth shell | pulse gradient/strain | ripple, stretch, tear |
| Glass section | pulse tensile front | crack, caustic change |
| Wood section | pulse strain | splinter, fracture |
| Water | pulse pressure/height | ripples, reflection |
| Swarm | pulse phase gradient | nodal organization |
| GI/light | pulse emission + glass | caustics, moving light |
| Dust | pulse density + settle | persistent memory on the floor |

The same clock and support drive every row. No per-material timers.

### 5.2 The hall

Extend `HolonForm` with a field-grown architecture form:

- A recursive `FieldBody`/`Colony` of tapered capsules with smooth-union blends
  (`blend > 0`) and carves (`blend < 0`) for arches, windows, pores, and ribs.
- One part -> one continuous field body -> many surface cells. The forest's
  `HolonForm::Tree` is the first recursive form; the hall is the same grammar at
  architectural scale.
- The hall is a **seed**: a few generators and a growth rule, not hundreds of
  authored primitives. The implicate layer is the seed; the explicate is the
  field's iso-surface.

Performance risk: `holon_field_dist` loops over field capsules per ray. Budget
the hall at ≤200 field capsules and measure at 1080p. If the SDF path misses
budget, build an observed mesh from the field at load time and keep the field
for light/response; the visual is the same, the live-field claim is weaker.
Stage this as a measured fallback, not a silent change.

### 5.3 Materials and light

- Use the existing `MaterialSection` micro-form: silk weave, wood fiber, stone
  grain, glass absorption, water. Add an art pass only where the camera looks.
- The wave is emissive in the medium; the glass focuses it; the pool reflects it;
  the dust scatters it. This is one light field, not a particle system plus a
  light rig.
- Keep a warm/cool key and a dark surround. Avoid flat exposure; the forest's
  flat green wash was a lighting failure as much as a geometry one.

### 5.4 Camera and support

- One `RoomCamera` path through the hall, with the wave as the guide.
- The hall's support/pages must be resident along the path; no LOD pop, no cuts.
- A free-roam build (`demo3d --one-wave`) should exist alongside the directed
  clip. The public MP4 is the directed shot; the engine demo is the proof that
  the camera can move anywhere and the field stays coherent.

## 6. Staged plan

Smallest tests first. Do not build the hall before the wave coupling reads.

| Stage | Work | Artifact | Gate |
|---|---|---|---|
| 0 | Beauty frame in the existing hall; palette, shot list, exposure. | still | A viewer wants to see more; p95 at 1080p measured. |
| 1 | `FieldPulse` + volumetric front + silk only. | 8 s clip | Amplitude ×2 changes no response; one clock; the tear follows the front. |
| 2 | Add glass/caustics, wood, water. | 20 s clip | All responses share one front radius/time within tolerance; no per-material timers. |
| 3 | Field-grown hall or art-directed hall; integrate; free-roam build. | 40 s clip + window | 1080p p95 ≤ 16.7 ms interactive, ≤ 41.7 ms for 24 fps; no LOD pop. |
| 4 | Swarm, dust memory, return/enfold, final pull-back. | `out/1050_one_wave.mp4` | The final ring is coherent; the viewer can retell the causal chain without text. |
| 5 | Scientist cut: amplitude ×2, aperture removed, provenance overlay. | 15 s A/B | The form, not the amplitude, changes the response; the whole changes when one relation changes. |

Suggested order: Stage 0 and 1 before committing to the hall. If the silk wave
does not read, the hall will not save it.

## 7. Falsifiers

- **Per-material scripting.** If each material needs its own timer or keyframe to
  follow the wave, the demo fails the thesis. Stop and generalize the pulse.
- **Amplitude dependence.** If doubling the pulse changes the tear/paths, it is a
  force, not active information. The gate fails.
- **Incoherent front.** If the cloth tears at radius 4 m while the water ripples
  at 7 m and the glass cracks at 2 m with no shared phase, the "one wave" is a
  montage. The gate fails.
- **Basic geometry.** If the hall still reads as capsules/spheres with a dark
  grade, the geometry answer failed. The field-body/carve path or the material
  art pass must carry the close-ups.
- **Canned camera.** If the only proof is a directed MP4, the free-roam claim is
  untested. The window build must show the same coherence under arbitrary view.
- **Cryptic public read.** If a viewer cannot say "a wave went through and
  changed everything" without text, the cut is too abstract.

## 8. Alternatives considered

- **Field-grown cathedral / continuous zoom.** The most direct answer to "basic
  geometry": one organic SDF structure; camera zooms from the whole hall into a
  pore and the same branching pattern reappears. Strong, but higher technical
  risk; it is Stage 3 of One Wave, not a separate detour.
- **One impact, one body.** A cannon/arrow into a complex target; the existing
  cloth/wood/glass/water systems respond. More achievable, less explicitly
  implicate; it can be the scientist cut or the fallback.
- **Observed room free-roam.** Video -> world; unique provenance, but not a
  visual spectacle; keep as a separate product demo.
- **Two-slit chamber.** Keep for scientists; too cryptic for the public hook.
- **Screen-space hologram / depth warp.** Rejected. A representation of the
  implicate order that is only a compositor effect is the 1048 failure again.

## 9. Recommendation

Build **One Wave** in a **field-grown hall**, staged through the existing hall:

1. Stage 0 beauty frame now.
2. Stage 1 silk-only wave, 8 s, with the amplitude and one-clock gates.
3. If it reads, Stage 2 materials, then Stage 3 hall.
4. Public artifact: `out/1050_one_wave.mp4`, 35–45 s, 1080p/24, AV1 + AAC,
   no text. Scientist cut with the counterfactuals.

The demo's claim is narrow and honest: **one field excitation, many lawful
projections, one coherent whole, under a free camera.** If the viewer sees a
beautiful wave pass through a strange hall and cannot tell where the cloth ends
and the light begins, the engine has shown its unique power. If they see a
low-poly hall with a firework, it has not.

## 10. Book and whitepaper anchors

- Hologram / whole-in-each-part: `UU` 15.3.
- Ink droplet / enfoldment-unfoldment: `UU` 15.4.
- Holomovement / stable patterns: `UU` 15.3.
- Active information / form not magnitude: `UU` 3.2.
- Pre-space / field-region duality: `UU` 15.10.
- Order of orders: `UU` 15.6.
- Nonlocal wholeness: `UU` 3.2, 7.
- Engine honesty boundary and the five elevation principles:
  whitepaper §3.6.
- One field, many projections; apertures as relations; one material record:
  `README.md`, "What makes it special".
