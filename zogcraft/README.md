# ZogCraft

*A living-world sandbox built on the Dzog implicate-order (Holomovement) field engine.*

**Status:** playable living diorama (2026-12-24): two keeps at war under a golden-hour sky on a rolling valley terrain; field-combat and unit forms (Thrall/Sapper/Mender), Phase 1 destructibles (timber roofs, cloth banners, iron gates, glass windows, diggable earth), roof battlements, GPU fracture debris, presenter HUD and two-key player craft (`F` Strike, `R` Mend). Z0 foundations, window viewport, headless 1080p60 video with procedural soundtrack are complete. See [`zogtasks.md`](./zogtasks.md) and [`ENGINE_SEAMS.md`](./ENGINE_SEAMS.md). This folder is a dedicated home for game logic; the engine crates stay general purpose.

## Charter

- **Game logic lives here.** Rules, faction policies, unit forms, tools, scenarios, UI and assets belong in this folder (later a `zogcraft` crate/workspace member).
- **The engine stays generic.** `crates/rheo-holomovement`, `crates/rheo-dzog`, `crates/rheo-dzog-render`, and `dzog-play` must not gain ZogCraft branches. The renderer branches only on geometry, appearance relation, and provenance.
- **No second physics or lighting authority.** ZogCraft reads and edits the one `HolonComplex` / field state through public engine APIs.
- **Honest naming.** The core is a classical implicate-order field realization inspired by Bohm–Hiley, not a quantum simulation. Keep "quantum" out of public technical claims.

## Pitch

Two living castles grow armies from one valley. Every hill, wall, bridge, banner and soldier is a pattern in one field of matter — no blocks, no HP bars, no separate mob world. Cut a support and the span falls; open a breach and light, smoke and sappers pour through. Both castles keep sending units that read the field to find where the other castle is weakest. You are the third hand in the valley: reinforce what holds, or cut what does not, and tip the balance.

## Four laws that fix Minecraft's assumptions

| Minecraft | ZogCraft |
|---|---|
| World is a grid of blocks; physics is cosmetic | Matter is continuous material law; structures carry load. Nothing floats; temporary scaffolds can be kicked away; collapse is real |
| Breaking a block is local and meaningless | A wall is a whole support pattern. Break a footing, undermine a pier, hit the field-computed hinge — the building answers. The same field shows where (the "grain") |
| Mobs pathfind on a grid and ignore the world | Units live in the same support field and guidance potential. They take openings that were just blown open, climb rubble, get crushed by falling spans, and fight in the same 3D contact field |
| Light from torches, probes, shadow maps | One deterministic GI cascade: any breach, fire, glass lens or moving lamp re-lights the space causally, noise-free |
| Infinite world as streaming templates; nothing remembers | Dormant regions are enfolded at zero cost; approach unfolds them seamlessly; leaving re-enfolds them with scars, ash, wetness and stress that decay on one clock |
| Building is placing thousands of cubes | Build with structural gestures — wall, arch, bridge, buttress, tower — from a small material palette; the engine unfolds the coherent form |

## The game

### Setting

One valley (a single streamed region at first): a gorge or terraced basin, two castles built from different material recipes, a bridge, and natural approaches. Everything — ground, masonry, timber, roofs, cloth banners, bridges, terrain — is destructible. No bedrock, no protected props.

### The two castles are living wholes

Each castle has a **Hearth** (its grounded root/anchor) and a **Loom** (where units condense from the valley's residual matter). Production rate and unit robustness scale with the castle's structural coherence, not an HP counter. Damage the Loom and waves stop; cut the foundation and the whole castle weakens, sags, and can fall — taking its remaining units' resolve with it. To win, make the enemy Hearth lose support and collapse.

Both castles keep producing and attacking even when the player does nothing, so a match is a perpetual stress test.

### Units are field processes, not classes

- **Thralls** march on the guidance field and pull down loose matter and defenders.
- **Sappers** read the enemy structure's active-information peak — the hinge — and cut, burn or undermine it.
- **Menders** carry material to their own castle's weakest load path.

One process record, one support, one clock. Roles are policy and material, not engine types. When a wall falls, every guidance field updates automatically: the breach becomes a road. Unit bodies, debris, and castle stones share the same 3D contact field.

### Your craft: two keys

The war runs itself. You only nudge it:

- **Strike (`F`)** — hit what you aim at. A wall base, a breach, or settled rubble enters the one structural field and answers through support/coherence.
- **Mend (`R`)** — refill the nearest cut at your aim from residual matter, giving your chosen keep another breath.

That is the whole player toolset: no inventory, no hotbar, no build menu, no material book. Move with `WASD/QE`, look with the arrow keys, `F` to strike, `R` to mend, `Esc` to quit.

### The living diorama

Open the window and the two castles are already at war: Thralls break walls, Sappers strike the active-information hinge, Menders refill cuts, and opposing fields dissolve outnumbered units back into residual matter. You move, aim, and choose what to break or preserve.

Record the living war headlessly (1080p60, 2 ticks/frame, AV1 + procedural soundtrack):

```bash
cargo run -p zogcraft --profile fast --bin zogcraft -- \
  --scenario zogcraft/scenarios/two_keeps_v0/seed.json \
  --script zogcraft/scenarios/two_keeps_v0/war_showcase_script.json \
  --video out/1454_zogcraft_living_war_1080p60.mp4 --frames 1440 --fps 60 --width 1920 --height 1080
```

## How Dzog carries it

- **World from a seed:** the valley is a compact relation recipe (planes, contacts, rhythms, material p-sets) that unfolds into terrain, keeps, bridge and props; shareable digest, deterministic rebuild.
- **Everything destructible:** `StructureField` relaxes support `R` from grounded anchors around voids; active information locates the hinge; `fracture_wave` releases GPU shards; `MatterField3D` gives real debris and unit contacts; settled rubble re-enfolds into static support and new `HolonComplex` regions; `ResidualStore` remembers the scars.
- **One support for light, collision, navigation, AI:** the same complex answers GI, shadows, physics, walking and task guidance; a faction's guidance potential is just another field on it.
- **Enfolded ⇄ Unfolded → Re-enfolded:** distant regions cost nothing; active ones unfold; wreckage settles back to static; revisiting finds history decayed analytically, not reset.
- **No game branches in the engine:** castles, units and tools live in a thin `zogcraft` game-law crate over the Holo core; the renderer still sees only geometry, appearance relation, and provenance.

## Build plan

> **Simplified 2026-12-24.** The player surface is the two-key craft above
> (Strike/Mend); Shape, Kindle, material menus and build-mode UIs are cut from
> the game scope. The older phase notes below are retained as historical
> intent; build only what sharpens the live diorama.

### Phase 0 — "Two Keeps" vertical slice

One valley cell (~64×64 m), two small keeps, a bridge, two castle recipes, one unit form per side, cut + shape + reinforce tools, win on Hearth collapse, plus spectator mode. Reuse `demo3d`'s `StructureField`, `MatterField3D`, `fracture_wave`, and GI where they fit; wire them through engine APIs, not copies.

**Gate:** no HP branches, no NavMesh; breaching a wall reroutes units without a script; collapse follows the hinge; deterministic match from the seed; measured p95 at 1080p (slice target 30 ms, stretch 16.7 ms).

### Phase 1 — Everything destructible

Generalize support/fracture/cleavage to terrain, timber roofs, cloth, glass and iron; tunneling and undermining; fire/wetness residuals; bounded 50-collapse sedimentation/re-unfold test.

**Gate:** every object cuttable, no floating bodies, residual stays bounded, return visit shows decayed history.

### Phase 2 — Living castles and war

Hearth/Loom production tied to coherence, guidance potentials over the shared support, active-information targeting, unit fighting through `MatterField3D`, Menders, balance tuning, allegiance and win conditions.

**Gate:** 10-minute idle diorama with no stall or leak; destroying the Loom stops production; a unit's path changes immediately after a breach; deterministic replay; no per-unit timers.

### Phase 3 — Craft, share, show

Structural-gesture building UI with load preview, material palette, temporary scaffolds, photo/spectator mode, shareable seed+history, trailer and playable build.

**Gate:** built forms re-enfold; no second physics; recorded full match with real player intervention and measured counters.

## Anti-goals and risks

- **Scope.** One valley, three materials, two unit forms first. Prove the loop — *two castles, real structure, real light, units that read the field* — before adding biomes, factions, or multiplayer.
- **No scripted gameplay shortcuts.** No hidden HP, no waypoint lists, no set-piece anims substituting for field cause.
- **The physics is the game.** Do not bury it under content or a block-building UI.

## Layout (planned)

```text
zogcraft/
├── README.md        plan + charter
├── zogtasks.md      Z0 task board and measured evidence
├── ENGINE_SEAMS.md  public engine APIs ZogCraft uses
├── scripts/         zogate.py foundation gate
├── crates/zogcraft/ game-law crate over the Holo core (src: seed, guidance, law, sim, view, window, CLI)
├── scenarios/       two_keeps_v0 seed, script, expected digests
└── assets/          audio, UI, presentation assets (later)
```
