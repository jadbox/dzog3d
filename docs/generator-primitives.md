# Generator primitives, not game branches

## Rule

A game is assembled from a bundle:

```text
scene / style / palette + evidence sections
```

The engine supplies **primitives**. No Rust file may check a game name, and no
production family may exist only as a named function. The shipped brute family
already lives in `style_brute.json`; its Rust constructor is now test-only.

## Primitive inventory

| primitive | data | used by |
|---|---|---|
| Field–Region Complex | scene panels, lights, rooms | all |
| `MaterialSection` + `MaterialForm` | albedo, accent, pattern, form | Doom corrugated/concrete, Wolf brick |
| palette + dither | colour list | Doom, Wolf |
| `BodyPlan` + layers | segments, joints, parents, markers; humanoid and orb generators | creatures, guards, pickups, torches |
| `rheo-track::holo` | auto HUD/viewmodel mask, camera-residual + local saliency tracking, transient rejection | 2-D and 3-D video entity discovery |
| `dzog-play::unfold` | metric EDT, 4-harmonic Fourier spine, residual limbs, $C\ell_{2,0}$ pursuit, IoU gate | video hologram → procedural `BodyPlan` |
| `HumanoidBuild` | `clothing`, `headgear`, `jaw`, `held_reach`, `hunch`, `armor`, `spikes` scaled to `head_r`/`chest_r` | Wolf3D guard, Quake ogre/knight, Doom imp |
| `HolonField` (`room.wgsl`) | tapered `sd_round_cone`, `smin` blend, negative cavity carve, 3-octave gyroid relief, 3-tap cavity AO, PBR metallic/roughness | sculpted 3-D creatures & unfolded entities |
| `SculptedBody` (`sculpt.rs`) | 4-scale implicate SDF (`FormGenome`, non-uniform Surface Nets, 6-tap SDF AO, curvature wear, $C\ell_{3,0,1}$ PGA motor skinning) | sculpted 3-D soldiers, armored knights/ogres, horned demons |
| `solve_hologram` | multi-strategy analysis-by-synthesis (`MedialUnfold` vs `HumanoidParametric` vs `OrbParametric` vs coarse-to-fine `SculptedHolon`) | automatic generator strategy selection |
| `CreatureSpec` | colours, scale, plan | Doom demon, Wolf mutant |
| `WeaponSpec` | barrel, cadence, pellets, spread | pulse/scatter, pistol |
| `MissionAnchors` + `hold` | key/door/enemy/exit, guard | Doom, Wolf |
| `NavField` | occupancy, step height | both |
| `player_health` | integer | Doom 3, Wolf 10 |
| status bar | HP/enemy/bolts/weapon/mission + `HudStyle` colours | Doom amber, Wolf blue |
| viewmodel placement | `view_side`/`view_height` | Doom side, Wolf centred |
| door leaf | 9-slat capsule row, state slide, `style.door` colour | Doom/Wolf/Blake/Quake doors |
| 3-D nav | surface cuts at every panel top with headroom, radius step links, base-fold support | flat rooms, platforms, solid stairs |
| terrace lift | coarse start/end/width/from/to -> `ceil(rise / step)` solid treads | authored stairs, platforms, ramps-as-steps |
| stone ashlar | micro-form 7, scale-driven block pitch, beveled face and joint | crypt/keep walls, floors, ceilings |
| classic HUD | centred plaque, big health/ammo, face, mission line | Doom/Quake-style bars over one status record |
| weapon parts | hand-local offset/extent/radius/colour/emission; optional view cant | shotgun/pistol/rifle silhouettes |
| tech panel | micro-form 9: scale-driven modules, accent bands, kick plate, seams, rivets | Doom-style techbase walls |
| scene capsules | fixed a..b cylinders with colour/emission | barrels, pipes, bollards |
| full status bar | full-width plate, centred face, 5×7 pixel health/ammo | Doom-style HUD |
| lift door | `door_motion: lift`, scene `door_span` | Doom/techbase doors |

## Case matrix

| game | proven now | missing primitives |
|---|---|---|
| Doom | modern techbase: STARTAN panels, full HUD, lift door, pistol/shotgun parts, barrels/crates, blue sector | imp sprite language, solid doors, sky/courtyard, exact STARTAN art |
| Wolf3D | brick corridor, cyan frames, pistol, HP10, 19-segment guard (helmet/uniform), key plate, ceiling fixtures | none for this slice |
| Blake Stone | blue-grey tech corridor, cyan frames, orange banners, HP100, alien | none for this slice |
| Quake | free-look camera, ashlar crypt, torches, classic HUD, data shotgun, 3-D NavField, 1.4 m terrace dais | slopes, true arches, sky/void, BSP-like plan variety |
| BioShock | first-person scene, weapons, lights | abilities/plasmids, upgrades, scripted events, audio cues |
| Overwatch | projectiles, agents, palette | team policies, ability cooldowns, hero data, vertical movement, objective modes |

The table is the honesty boundary: the engine is a general **corridor-shooter
field engine** today, not a universal game engine.

## Next primitives

Add only when a case needs them, with the same gate discipline:

1. **`AbilitySpec`** — cooldown, aim, projectile/area, cost. Replaces
   per-hero functions.
2. **`TeamPolicy`** — target selection, formation, retreat, objective. One
   policy table, not an `Enemy` type.
3. **`MovingSection`** — platform/lift phase on the one clock.
4. **`Trigger`** — event relation (area, key, timer) firing scene state.
5. **Slope** — continuous rise between cuts; the graph carries the endpoints,
   so a ramp is an interpolation, not a second path.

Each new primitive needs a unit test, a second-use demonstration, and no
renderer branch. If a game needs a Rust `match` on its name, the primitive is
missing, not the game.
