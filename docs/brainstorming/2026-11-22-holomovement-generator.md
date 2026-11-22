# 2026-11-22 — Holomovement as a generator ground

## Context

The renderer already has one support, one clock and one provenance channel.
Actors are a 36-segment `BodyPlan` in six layers; weapons and pickups are
data; surfaces use analytic `MaterialForm`; the palette is presentation. The
remaining generator risk is Cartesian atomism: a new asset becomes a new Rust
function, a new type name, or a hand-tuned part list.

The user's suggestion is to use the holomovement as a generator ground:
abstract form first, detail unfolded later, suitable for many games. This note
takes the useful part and rejects the rest.

## Useful

- **Ground is a relation field, not a registry.** A style is a small pool of
  relations: proportion, rhythm, material form, palette, articulation. A body,
  an item, a torch and a wall bay are plans over the same operators.
- **Implicate → explicate.** The plan is enfolded form (topology, joints,
  markers); the layers are unfolded projections (mass, armor, surface, marker,
  wear). The renderer sees only the explicate sections.
- **Holographic locality.** Every part expresses the whole style. A pauldron
  is not an independent object; it is the style's shoulder relation projected
  at a scale. A new family changes the pool, not the renderer.
- **Form, not magnitude.** Proportions and relations decide the read; colour
  and emission are display. LOD is by projected size, not by a magic constant
  per asset.
- **Process before objects.** A wall torch, a pickup and an enemy differ by
  support ownership and policy, not by geometry type.

## Not useful

- Simulating a quantum potential or claiming quantum behaviour. Hiley's own
  boundary is explicit: the algebraic structure is classical until more
  structure is added. The transfer is form/process, not physics.
- A layer for every named part. That is an object registry with extra steps.
- Detail without a projected-size gate. A claw at 10 m costs a section and
  changes nothing.

## Generator law

```text
style pool  = proportions × material forms × palette × policies
plan        = chain / branch / attach / taper / plate / marker
layer       = a data projection gated by projected size
output      = sections / records
```

A new game supplies a style pool and plans. If it needs a new Rust branch, the
design has failed.

## Next instances

1. **Wall bays/trim**: a surface plan (bay pitch, joint, trim, wear) projected
   as `MaterialForm` parameters and sparse panels; no per-room hand list.
2. **Weapon viewmodels**: a plan over receiver/barrel/sight/muzzle, with the
   same LOD and style pool.
3. **Foliage/anchored assets**: a branch plan plus a wind phase, as in the
   living-world note.

Each must pass: style-only new asset, no renderer branch, section count within
budget, projected-size LOD, silhouette/coverage gate.

## Executive conclusion

The BodyPlan is the first working instance of the holomovement idea in the
generator. Keep it. Do not add quantum machinery. The next generality win is to
move wall bays and weapon viewmodels onto the same plan/layer/style law, and to
keep the renderer section-only.

## Fractal detail check

Self-similarity is the generator's quality test. The same relation should
read at body, part, and pixel scale without a new branch:

- **body**: plan topology and joints;
- **part**: armor plate, tooth, trim, bay;
- **pixel**: material pattern and palette.

A detail is lawful when changing its scale changes only its projected size,
not its code path. A detail is a bug when it needs a named object or a new
shader branch.

The Wolf3D case exposed one such bug: `brick_color` hardcoded fired-clay
brown, so a blue-brick wall could not exist. The fix was to pass the
material's base and accent into the pattern. That is the fractal rule in
practice: the pattern is a projection of the material, not a fixed object.

The same audit applies to health, weapons and creatures: Wolf supplies
`player_health: 5`, a pistol and green mutant colours through `style` data.
No engine branch names Wolf. If a new game needs one, the generator is still
Cartesian.
