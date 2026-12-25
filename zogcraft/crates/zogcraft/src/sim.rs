//! Deterministic ZogCraft match simulation over the one field.
//!
//! One fixed-step clock advances support, castles, units, debris and residual
//! re-enfold. No wall-clock reads and no per-object timers live here. The
//! script is game law; engine `StructureField`, `MatterField3D`, `UnfoldHandle`
//! and `ResidualStore` remain the only physics/lifecycle authority.

use crate::digest::json_digest;
use crate::guidance::GuidanceField;
use crate::law::{
    Aabb, CastleState, Outcome, Unit, UnitForm, aabb_intersects, castle_coherence, point_in_aabb,
    voids_hit_member,
};
use crate::seed::{CastleMembers, Faction, MaterialKind, ValleySeed, World};
use rheo_dzog::matter_field::{BoundaryContact, MatterBody, MatterField3D};
use rheo_dzog::residual::{ResidualStore, RubbleRecord};
use rheo_dzog::structure_field::{StructureField, StructureState};
use serde::{Deserialize, Serialize};

pub const MATCH_SCHEMA: &str = "zogcraft-match/1";
pub const SCRIPT_SCHEMA: &str = "zogcraft-script/1";
pub const SIM_DT: f32 = 1.0 / 120.0;
pub const SPAWN_PERIOD_TICKS: u64 = 240;
pub const MAX_UNITS_PER_FACTION: usize = 3;
pub const UNIT_SPEED: f32 = 1.6;

/// Game-law rules for a match. `passive` keeps units walking only (foundation
/// replay); `war` lets units strike the nearest enemy wall through the same
/// `Command`/`apply_command` path a player or script uses.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchRules {
    pub units_attack: bool,
    pub attack_period_ticks: u64,
    pub attack_radius: f32,
    pub attack_reach: f32,
}

impl Default for MatchRules {
    fn default() -> Self {
        Self::passive()
    }
}

impl MatchRules {
    pub const fn passive() -> Self {
        Self {
            units_attack: false,
            attack_period_ticks: 60,
            attack_radius: 0.85,
            attack_reach: 5.5,
        }
    }

    pub const fn war() -> Self {
        Self {
            units_attack: true,
            attack_period_ticks: 90,
            attack_radius: 0.65,
            attack_reach: 5.5,
        }
    }
}

fn faction_index(faction: Faction) -> usize {
    match faction {
        Faction::Amber => 0,
        Faction::Cobalt => 1,
    }
}

fn faction_at(index: usize) -> Faction {
    match index {
        0 => Faction::Amber,
        _ => Faction::Cobalt,
    }
}

/// One game command (recorded input / script action).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    Cut {
        min: [f32; 3],
        max: [f32; 3],
    },
    Strike {
        at: [f32; 3],
        radius: f32,
    },
    Shape {
        min: [f32; 3],
        max: [f32; 3],
        material: MaterialKind,
    },
    Reinforce {
        min: [f32; 3],
        max: [f32; 3],
        material: MaterialKind,
    },
}

/// A command scheduled on the one timeline tick.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScheduledCommand {
    pub at_tick: u64,
    pub command: Command,
}

/// Command log: seed + this script is the whole deterministic replay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub schema: String,
    pub commands: Vec<ScheduledCommand>,
}

impl Script {
    pub fn empty() -> Self {
        Self {
            schema: SCRIPT_SCHEMA.to_string(),
            commands: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SCRIPT_SCHEMA {
            return Err(format!(
                "script schema must be {SCRIPT_SCHEMA}, got {}",
                self.schema
            ));
        }
        Ok(())
    }
}

/// Simulation event ledger. Every causal link is a named record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Cut {
        tick: u64,
        min: [f32; 3],
        max: [f32; 3],
    },
    CommandRejected {
        tick: u64,
        op: String,
        reason: String,
    },
    SupportDelta {
        tick: u64,
        faction: Faction,
        coherence: f32,
        anchor_ratio: f32,
        support_ratio: f32,
        roof_support: f32,
        corner_support: f32,
        hinge: [f32; 3],
        peak_q: f32,
    },
    HingeMoved {
        tick: u64,
        faction: Faction,
        from: [f32; 3],
        to: [f32; 3],
        peak_q: f32,
    },
    UnitSpawn {
        tick: u64,
        unit: u32,
        faction: Faction,
        form: UnitForm,
        pos: [f32; 3],
    },
    Reinforce {
        tick: u64,
        min: [f32; 3],
        max: [f32; 3],
        voids_removed: usize,
    },
    PropBroken {
        tick: u64,
        member: usize,
        role: crate::seed::MemberRole,
        pos: [f32; 3],
        shards: usize,
    },
    UnitDissolved {
        tick: u64,
        unit: u32,
        faction: Faction,
        form: UnitForm,
        pos: [f32; 3],
        coherence: f32,
        enemy_pressure: f32,
    },
    GuidanceUpdate {
        tick: u64,
        faction: Faction,
        route_before: Option<f32>,
        route_after: Option<f32>,
        target: [f32; 3],
    },
    Collapse {
        tick: u64,
        faction: Faction,
        hinge: [f32; 3],
        tilt: [f32; 3],
    },
    Refold {
        tick: u64,
        faction: Faction,
        rubble: usize,
        residual_rubble: usize,
        wakes: u64,
        refolds: u64,
    },
    Defeat {
        tick: u64,
        faction: Faction,
        winner: Option<Faction>,
        reason: String,
    },
}

/// One deterministic fracture wave seed (projected to the renderer's wave
/// table by the view). `origin` is the impact/shatter locus, `direction` the
/// guided break direction, `t0` the impact clock in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FractureWave {
    pub origin: [f32; 3],
    pub direction: [f32; 3],
    pub t0: f32,
    pub speed: f32,
    pub seed: u32,
}

/// Render/provenance metadata for one dynamic debris body (exposed so the view
/// projects the one matter field into GPU shard templates without duplicating
/// game state).
#[derive(Clone, Debug)]
pub struct DebrisMeta {
    pub owner: Option<Faction>,
    pub material_id: u32,
    pub kind: MaterialKind,
    pub rest_p: [f32; 3],
    pub spawn_center: [f32; 3],
    pub albedo: [f32; 3],
    pub wave_index: u32,
    pub seed: u32,
    pub spawn_tick: u64,
}

pub struct Match {
    pub seed: ValleySeed,
    pub world: World,
    pub structure: StructureField,
    pub rules: MatchRules,
    pub tick: u64,
    pub dt: f32,
    pub world_revision: u64,
    pub voids: Vec<Aabb>,
    pub castles: Vec<CastleState>,
    pub units: Vec<Unit>,
    pub spawned_by_faction: [u32; 2],
    pub next_unit_id: u32,
    pub next_body_id: u32,
    pub matter: MatterField3D,
    pub bodies: Vec<MatterBody>,
    pub debris_meta: Vec<DebrisMeta>,
    pub fracture_waves: Vec<FractureWave>,
    props_broken: Vec<bool>,
    pub residual: ResidualStore,
    pub guidance: [Option<GuidanceField>; 2],
    pub mender_guidance: [Option<GuidanceField>; 2],
    pub outcome: Option<Outcome>,
    pub events: Vec<Event>,
}

impl Match {
    pub fn new(seed: ValleySeed) -> Result<Self, String> {
        Self::new_with_rules(seed, MatchRules::default())
    }

    pub fn new_with_rules(seed: ValleySeed, rules: MatchRules) -> Result<Self, String> {
        seed.validate()?;
        let world = seed.unfold()?;
        let world_member_count = world.members.len();
        let structural = world.structural_members();
        let structure = StructureField::from_members(&structural);
        let mut castles = Vec::with_capacity(world.castles.len());
        for castle in &world.castles {
            castles.push(CastleState::from_world(&world, castle.faction, castle.members));
        }
        let mut game = Self {
            seed,
            world,
            structure,
            rules,
            tick: 0,
            dt: SIM_DT,
            world_revision: 0,
            voids: Vec::new(),
            castles,
            units: Vec::new(),
            spawned_by_faction: [0, 0],
            next_unit_id: 0,
            next_body_id: 0,
            matter: MatterField3D::new(0.5, 9.8),
            bodies: Vec::new(),
            debris_meta: Vec::new(),
            fracture_waves: Vec::new(),
            props_broken: vec![false; world_member_count],
            residual: ResidualStore::new(512),
            guidance: [None, None],
            mender_guidance: [None, None],
            outcome: None,
            events: Vec::new(),
        };
        game.recompute_structure(false);
        game.rebuild_guidance(false);
        for faction in [Faction::Amber, Faction::Cobalt] {
            if !game.castle(faction).defeated {
                game.spawn_unit(faction);
            }
        }
        game.rebuild_guidance(false);
        Ok(game)
    }

    pub fn castle(&self, faction: Faction) -> &CastleState {
        self.castles
            .iter()
            .find(|c| c.faction == faction)
            .expect("both factions have a castle")
    }

    /// Owner faction of a debris body by its body index / id.
    pub fn debris_owner(&self, index: usize) -> Option<Faction> {
        self.debris_meta.get(index).and_then(|m| m.owner)
    }

    /// Original material albedo of a debris body, so rubble keeps its material.
    pub fn debris_albedo(&self, index: usize) -> Option<[f32; 3]> {
        self.debris_meta.get(index).map(|m| m.albedo)
    }

    fn castle_mut(&mut self, faction: Faction) -> Option<&mut CastleState> {
        self.castles.iter_mut().find(|c| c.faction == faction)
    }

    fn find_component<'a>(states: &'a [StructureState], members: &CastleMembers) -> Option<&'a StructureState> {
        states
            .iter()
            .find(|s| s.member_indices.contains(&members.hearth))
    }

    fn spawn_unit(&mut self, faction: Faction) -> Option<u32> {
        let spawn = self.world.castle(faction)?.spawn;
        let fi = faction_index(faction);
        let form = match self.spawned_by_faction[fi] % 3 {
            0 => UnitForm::Thrall,
            1 => UnitForm::Sapper,
            _ => UnitForm::Mender,
        };
        self.spawned_by_faction[fi] = self.spawned_by_faction[fi].saturating_add(1);
        let id = self.next_unit_id;
        self.next_unit_id += 1;
        let unit = Unit::new(id, faction, spawn, UNIT_SPEED, form);
        self.units.push(unit);
        let tick = self.tick;
        self.events.push(Event::UnitSpawn {
            tick,
            unit: id,
            faction,
            form,
            pos: spawn,
        });
        Some(id)
    }

    /// Re-evaluate castle coils/structure after void changes.
    pub fn recompute_structure(&mut self, announce: bool) {
        let tick = self.tick;
        if announce {
            self.break_hit_props();
        }
        let prev: Vec<(Faction, f32, f32, f32, f32, [f32; 3])> = self
            .castles
            .iter()
            .map(|c| {
                (
                    c.faction,
                    c.anchor_ratio,
                    c.support_ratio,
                    c.roof_support,
                    c.corner_support,
                    c.weakest_hinge,
                )
            })
            .collect();
        let states = self.structure.evaluate(&self.voids);

        // Collect compromised components first, then mark and spawn debris.
        let mut collapses: Vec<(Faction, StructureState)> = Vec::new();
        for castle in &self.castles {
            if castle.collapsed {
                continue;
            }
            if let Some(st) = Self::find_component(&states, &castle.member_indices) {
                if !st.collapsed && st.compromised {
                    collapses.push((castle.faction, st.clone()));
                }
            }
        }
        let mut collapsed_now: Vec<Faction> = Vec::new();
        for (faction, st) in &collapses {
            // The pre-collapse support/hinge record is the causal evidence;
            // mark_collapsed happens only after it is recorded.
            if announce {
                if let Some((_, anchor_prev, support_prev, roof_prev, corner_prev, hinge_prev)) =
                    prev.iter().find(|p| p.0 == *faction)
                {
                    self.events.push(Event::SupportDelta {
                        tick,
                        faction: *faction,
                        coherence: castle_coherence(
                            st.anchor_ratio,
                            st.support_ratio,
                            st.roof_support,
                            st.corner_support,
                        ),
                        anchor_ratio: st.anchor_ratio,
                        support_ratio: st.support_ratio,
                        roof_support: st.roof_support,
                        corner_support: st.corner_support,
                        hinge: st.locus_q,
                        peak_q: st.peak_q,
                    });
                    let moved = dist3(st.locus_q, *hinge_prev);
                    let changed = (st.anchor_ratio - anchor_prev).abs() > 1.0e-5
                        || (st.support_ratio - support_prev).abs() > 1.0e-5
                        || (st.roof_support - roof_prev).abs() > 1.0e-5
                        || (st.corner_support - corner_prev).abs() > 1.0e-5;
                    if moved > 0.20 || changed {
                        self.events.push(Event::HingeMoved {
                            tick,
                            faction: *faction,
                            from: *hinge_prev,
                            to: st.locus_q,
                            peak_q: st.peak_q,
                        });
                    }
                }
            }
        }
        for (faction, st) in &collapses {
            let faction = *faction;
            let locus = st.locus_q;
            let tilt = st.tilt_dir;
            self.structure.mark_collapsed(st.id);
            if let Some(c) = self.castle_mut(faction) {
                c.collapsed = true;
                c.collapse_announced = true;
                c.lifecycle.wake();
            }
            self.spawn_collapse_bodies(faction, locus, tilt);
            collapsed_now.push(faction);
            if announce {
                self.events.push(Event::Collapse {
                    tick,
                    faction,
                    hinge: locus,
                    tilt,
                });
            }
        }

        let states = self.structure.evaluate(&self.voids);
        for i in 0..self.castles.len() {
            let members = self.castles[i].member_indices;
            let state = Self::find_component(&states, &members).cloned();
            let world = &self.world;
            let voids = &self.voids;
            self.castles[i].refresh(world, state.as_ref(), voids);
        }

        if announce {
            for (faction, anchor_prev, support_prev, roof_prev, corner_prev, hinge_prev) in prev {
                if collapsed_now.contains(&faction) {
                    continue;
                }
                let Some(c) = self.castles.iter().find(|c| c.faction == faction) else {
                    continue;
                };
                self.events.push(Event::SupportDelta {
                    tick,
                    faction,
                    coherence: c.coherence,
                    anchor_ratio: c.anchor_ratio,
                    support_ratio: c.support_ratio,
                    roof_support: c.roof_support,
                    corner_support: c.corner_support,
                    hinge: c.weakest_hinge,
                    peak_q: c.peak_q,
                });
                let moved = dist3(c.weakest_hinge, hinge_prev);
                let changed = (c.anchor_ratio - anchor_prev).abs() > 1.0e-5
                    || (c.support_ratio - support_prev).abs() > 1.0e-5
                    || (c.roof_support - roof_prev).abs() > 1.0e-5
                    || (c.corner_support - corner_prev).abs() > 1.0e-5;
                if (moved > 0.20 || changed) && !c.collapsed {
                    self.events.push(Event::HingeMoved {
                        tick,
                        faction,
                        from: hinge_prev,
                        to: c.weakest_hinge,
                        peak_q: c.peak_q,
                    });
                }
            }
        }

        // Outcome: a defeated castle loses the valley. Both falling is a draw.
        let amber_down = self.castle(Faction::Amber).defeated;
        let cobalt_down = self.castle(Faction::Cobalt).defeated;
        if self.outcome.is_none() && (amber_down || cobalt_down) {
            let (winner, loser, reason) = if amber_down && cobalt_down {
                (None, None, "both Hearths fell".to_string())
            } else if amber_down {
                (Some(Faction::Cobalt), Some(Faction::Amber), "Amber's Hearth fell".to_string())
            } else {
                (Some(Faction::Amber), Some(Faction::Cobalt), "Cobalt's Hearth fell".to_string())
            };
            if announce {
                for castle in &self.castles {
                    if castle.defeated && !castle.defeat_announced {
                        self.events.push(Event::Defeat {
                            tick,
                            faction: castle.faction,
                            winner,
                            reason: reason.clone(),
                        });
                    }
                }
            }
            for castle in &mut self.castles {
                if castle.defeated {
                    castle.defeat_announced = true;
                }
            }
            self.outcome = Some(Outcome {
                winner,
                loser,
                reason,
                tick,
            });
            // A castle is the coherence source of its units: when the whole
            // falls, its remaining excitations lose their source and re-enfold.
            let fallen: Vec<Faction> = self
                .castles
                .iter()
                .filter(|c| c.defeated)
                .map(|c| c.faction)
                .collect();
            for faction in fallen {
                self.dissolve_faction_units(faction, tick);
            }
        }
        if announce {
            self.rebuild_guidance(true);
        }
    }

    fn dissolve_faction_units(&mut self, faction: Faction, tick: u64) {
        let ids: Vec<u32> = self
            .units
            .iter()
            .filter(|u| u.faction == faction)
            .map(|u| u.id)
            .collect();
        for id in ids {
            let Some(idx) = self.units.iter().position(|u| u.id == id) else {
                continue;
            };
            let u = self.units.remove(idx);
            let pose = [u.pos[0], u.pos[1], u.pos[2], 0.0, 0.0, 0.0, 1.0];
            self.residual.push_rubble(RubbleRecord {
                template_id: 1000 + u.id,
                pose,
                rest_p: u.pos,
                material_id: 10 + u.form as u32,
            });
            self.events.push(Event::UnitDissolved {
                tick,
                unit: u.id,
                faction: u.faction,
                form: u.form,
                pos: u.pos,
                coherence: 0.0,
                enemy_pressure: 0.0,
            });
            self.world_revision = self.world_revision.wrapping_add(1);
        }
    }

    fn spawn_collapse_bodies(&mut self, faction: Faction, locus: [f32; 3], tilt: [f32; 3]) {
        let Some(castle) = self.world.castle(faction).cloned() else {
            return;
        };
        let ground = self.world.ground_y;
        let member_indices: Vec<usize> = castle
            .members
            .all()
            .into_iter()
            .chain(castle.ornaments.iter().copied())
            .collect();
        let wave_index = self.fracture_waves.len() as u32;
        let wave_seed = mix_u32(
            (self.tick as u32).wrapping_mul(0x9e37_79b9)
                ^ (faction_index(faction) as u32).wrapping_mul(0x85eb_ca6b)
                ^ 0x51a7_0f0f,
        );
        self.fracture_waves.push(FractureWave {
            origin: locus,
            direction: tilt,
            t0: self.tick as f32 * self.dt,
            speed: 9.2,
            seed: wave_seed,
        });
        for (order, member_idx) in member_indices.into_iter().enumerate() {
            let Some(member) = self.world.members.get(member_idx) else {
                continue;
            };
            if member.role == crate::seed::MemberRole::Bridge {
                continue;
            }
            let center = member.center();
            let half = member.half_extent();
            let id = self.next_body_id;
            self.next_body_id += 1;
            let volume = member.volume();
            let kind = MaterialKind::from_section(&member.material);
            let mass = (volume * member.material.density.max(100.0) * 0.01).max(1.0);
            let mut body = MatterBody::dynamic_box(
                id,
                center,
                [0.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                half,
                mass,
            );
            let mut dx = center[0] - locus[0];
            let mut dz = center[2] - locus[2];
            let len = (dx * dx + dz * dz).sqrt();
            if len > 1.0e-4 {
                dx /= len;
                dz /= len;
            } else {
                dx = 0.0;
                dz = 0.0;
            }
            let kick = 0.30 + 0.05 * order as f32;
            body.vel = [dx * kick + tilt[0] * 0.25, -0.1, dz * kick + tilt[2] * 0.25];
            body.omega = [
                0.15 * (order as f32 + 1.0),
                0.10 * (order as f32 + 1.0),
                0.12 * (order as f32 + 1.0),
            ];
            // Contact/material response comes from the one material record.
            body.restitution = member.material.restitution.clamp(0.05, 0.45);
            body.friction = member.material.friction.clamp(0.2, 0.95);
            body.drag = (0.16 + member.material.damping).min(0.7);
            if kind == MaterialKind::Cloth {
                body.gravity_scale = 0.35;
                body.drag = 1.4;
            }
            self.debris_meta.push(DebrisMeta {
                owner: Some(faction),
                material_id: role_material_id(member.role),
                kind,
                rest_p: [center[0], ground + half[1], center[2]],
                spawn_center: center,
                albedo: member.material.albedo,
                wave_index,
                seed: mix_u32(
                    (member_idx as u32).wrapping_mul(0x9e37_79b9)
                        ^ (self.tick as u32).wrapping_mul(0x85eb_ca6b)
                        ^ 0x31,
                ),
                spawn_tick: self.tick,
            });
            self.bodies.push(body);
        }
    }

    /// Shatter every non-structural ornament/earth member first hit by a cut
    /// void into material-law debris; deterministic, once per member.
    fn break_hit_props(&mut self) {
        let hits: Vec<(usize, [f32; 3])> = self
            .world
            .members
            .iter()
            .enumerate()
            .filter(|(i, m)| !m.structural && !self.props_broken[*i])
            .filter_map(|(i, m)| {
                let (vmin, vmax) = self
                    .voids
                    .iter()
                    .find(|&&(vmin, vmax)| aabb_intersects((m.min, m.max), (vmin, vmax)))?;
                Some((
                    i,
                    [
                        0.5 * (vmin[0] + vmax[0]),
                        0.5 * (vmin[1] + vmax[1]),
                        0.5 * (vmin[2] + vmax[2]),
                    ],
                ))
            })
            .collect();
        let tick = self.tick;
        for (idx, impact) in hits {
            self.props_broken[idx] = true;
            let shards = self.spawn_prop_debris(idx, impact);
            let (pos, role) = {
                let member = &self.world.members[idx];
                (member.center(), member.role)
            };
            self.events.push(Event::PropBroken {
                tick,
                member: idx,
                role,
                pos,
                shards,
            });
        }
    }

    fn spawn_prop_debris(&mut self, member_idx: usize, impact: [f32; 3]) -> usize {
        let Some(member) = self.world.members.get(member_idx).cloned() else {
            return 0;
        };
        let ground = self.world.ground_y;
        let kind = MaterialKind::from_section(&member.material);
        let dims = [
            member.max[0] - member.min[0],
            member.max[1] - member.min[1],
            member.max[2] - member.min[2],
        ];
        // Subdivision along axes ordered longest -> shortest by material law.
        let mut order = [0usize, 1, 2];
        order.sort_by(|&a, &b| dims[b].total_cmp(&dims[a]));
        let mut counts = [1usize; 3];
        match kind {
            MaterialKind::Glass => {
                counts[order[0]] = 3;
                counts[order[1]] = 2;
            }
            MaterialKind::Cloth => {
                counts[order[0]] = 3;
            }
            MaterialKind::Iron => {
                counts[order[0]] = 2;
                counts[order[1]] = 2;
            }
            MaterialKind::Earth => {
                counts[order[0]] = 2;
                counts[order[1]] = 2;
                if dims[order[2]] > 0.35 {
                    counts[order[2]] = 2;
                }
            }
            MaterialKind::Timber => {
                counts[order[0]] = 2;
            }
            _ => {
                counts[order[0]] = 2;
            }
        }
        let mut out_dir = [0.0f32; 3];
        let c = member.center();
        for k in 0..3 {
            out_dir[k] = c[k] - impact[k];
        }
        let olen = (out_dir[0] * out_dir[0] + out_dir[1] * out_dir[1] + out_dir[2] * out_dir[2])
            .sqrt()
            .max(1.0e-4);
        out_dir = [out_dir[0] / olen, out_dir[1] / olen, out_dir[2] / olen];
        let wave_seed = mix_u32(
            (member_idx as u32).wrapping_mul(0x9e37_79b9)
                ^ (self.tick as u32).wrapping_mul(0x85eb_ca6b)
                ^ 0x7d0f_4a11,
        );
        let wave_index = self.fracture_waves.len() as u32;
        self.fracture_waves.push(FractureWave {
            origin: impact,
            direction: [out_dir[0], 0.0, out_dir[2]],
            t0: self.tick as f32 * self.dt,
            speed: 9.2,
            seed: wave_seed,
        });
        let mut shards = 0usize;
        for ix in 0..counts[0] {
            for iy in 0..counts[1] {
                for iz in 0..counts[2] {
                    let cell = [
                        ix as f32 / counts[0] as f32,
                        iy as f32 / counts[1] as f32,
                        iz as f32 / counts[2] as f32,
                    ];
                    let cell_hi = [
                        (ix + 1) as f32 / counts[0] as f32,
                        (iy + 1) as f32 / counts[1] as f32,
                        (iz + 1) as f32 / counts[2] as f32,
                    ];
                    let mut center = [0.0f32; 3];
                    let mut half = [0.0f32; 3];
                    for k in 0..3 {
                        let lo = member.min[k] + dims[k] * cell[k];
                        let hi = member.min[k] + dims[k] * cell_hi[k];
                        center[k] = 0.5 * (lo + hi);
                        half[k] = (hi - lo) * 0.5;
                    }
                    let id = self.next_body_id;
                    self.next_body_id += 1;
                    let volume = 8.0 * half[0] * half[1] * half[2];
                    let mass = (volume * member.material.density * 0.01).clamp(0.3, 18.0);
                    let h = mix_u32(wave_seed ^ (shards as u32).wrapping_mul(0x9e37_79b9));
                    let r = |shift: u32| -> f32 {
                        (mix_u32(h ^ shift) & 0x00ff_ffff) as f32 / 16_777_216.0
                    };
                    let push = match kind {
                        MaterialKind::Glass => 1.15,
                        MaterialKind::Cloth => 0.28,
                        MaterialKind::Iron => 0.45,
                        MaterialKind::Earth => 0.55,
                        _ => 0.55,
                    };
                    let vel = [
                        out_dir[0] * push + (r(0x11) - 0.5) * 0.5,
                        0.25 + push * 0.35 + r(0x37) * 0.35,
                        out_dir[2] * push + (r(0x59) - 0.5) * 0.5,
                    ];
                    let omega = [
                        (r(0x71) - 0.5) * 5.0,
                        (r(0x83) - 0.5) * 4.0,
                        (r(0xa7) - 0.5) * 5.0,
                    ];
                    let mut body = MatterBody::dynamic_box(
                        id,
                        center,
                        [0.0, 0.0, 0.0, 1.0],
                        vel,
                        omega,
                        half,
                        mass,
                    );
                    body.restitution = member.material.restitution.clamp(0.05, 0.45);
                    body.friction = member.material.friction.clamp(0.2, 0.95);
                    body.drag = (0.16 + member.material.damping).min(0.7);
                    if kind == MaterialKind::Cloth {
                        body.gravity_scale = 0.35;
                        body.drag = 1.4;
                    }
                    self.debris_meta.push(DebrisMeta {
                        owner: member.owner,
                        material_id: role_material_id(member.role),
                        kind,
                        rest_p: [center[0], ground + half[1], center[2]],
                        spawn_center: center,
                        albedo: member.material.albedo,
                        wave_index,
                        seed: h,
                        spawn_tick: self.tick,
                    });
                    self.bodies.push(body);
                    shards += 1;
                }
            }
        }
        shards
    }

    /// Rebuild each faction's guidance potential from the current support.
    pub fn rebuild_guidance(&mut self, announce: bool) {
        let tick = self.tick;
        let collapsed = self.structure.collapsed_member_indices();
        let mut fields: [Option<GuidanceField>; 2] = [None, None];
        let mut mender_fields: [Option<GuidanceField>; 2] = [None, None];
        let mut goals = [[0.0f32; 3]; 2];
        let mut own_goals = [[0.0f32; 3]; 2];
        for fi in 0..2 {
            let faction = faction_at(fi);
            let enemy = faction.enemy();
            let enemy_castle = self.castle(enemy);
            let goal = if enemy_castle.defeated {
                let c = self.world.castle(enemy).map(|c| c.center).unwrap_or([0.0, 0.0]);
                [c[0], self.world.ground_y + 1.0, c[1]]
            } else {
                enemy_castle.weakest_hinge
            };
            goals[fi] = goal;
            let own_castle = self.castle(faction);
            let own_goal = if own_castle.defeated {
                let c = self.world.castle(faction).map(|c| c.center).unwrap_or([0.0, 0.0]);
                [c[0], self.world.ground_y + 1.0, c[1]]
            } else {
                own_castle.weakest_hinge
            };
            own_goals[fi] = own_goal;
            let from = self
                .world
                .castle(faction)
                .map(|c| c.spawn)
                .unwrap_or([0.0, self.world.ground_y, 0.0]);
            fields[fi] = Some(GuidanceField::build(
                &self.world,
                &self.voids,
                &collapsed,
                goal,
                from,
            ));
            mender_fields[fi] = Some(GuidanceField::build(
                &self.world,
                &self.voids,
                &collapsed,
                own_goal,
                from,
            ));
        }
        for fi in 0..2 {
            let faction = faction_at(fi);
            for unit in self.units.iter_mut().filter(|u| faction_index(u.faction) == fi) {
                let is_mender = unit.form == UnitForm::Mender;
                let field = if is_mender {
                    mender_fields[fi].as_ref()
                } else {
                    fields[fi].as_ref()
                };
                let Some(field) = field else {
                    continue;
                };
                let before = unit.last_route_cost;
                let after = field.remaining_cost(unit.pos);
                let at_target = field.direction(unit.pos).is_none();
                unit.last_route_cost = after;
                unit.at_target = at_target;
                if announce && route_changed(before, after) {
                    self.events.push(Event::GuidanceUpdate {
                        tick,
                        faction,
                        route_before: before,
                        route_after: after,
                        target: if is_mender { own_goals[fi] } else { goals[fi] },
                    });
                }
            }
        }
        self.guidance = fields;
        self.mender_guidance = mender_fields;
    }

    /// Apply one command; returns true when support changed.
    pub fn apply_command(&mut self, command: &Command) -> bool {
        let tick = self.tick;
        match command {
            Command::Cut { min, max } => {
                if !valid_bounds(*min, *max) {
                    self.events.push(Event::CommandRejected {
                        tick,
                        op: "cut".into(),
                        reason: "non-finite or inverted bounds".into(),
                    });
                    return false;
                }
                let aabb = (*min, *max);
                if self.voids.contains(&aabb) {
                    return false;
                }
                self.voids.push(aabb);
                self.world_revision = self.world_revision.wrapping_add(1);
                self.events.push(Event::Cut {
                    tick,
                    min: *min,
                    max: *max,
                });
                self.recompute_structure(true);
                true
            }
            Command::Strike { at, radius } => {
                if !at.iter().all(|v| v.is_finite()) || !radius.is_finite() || *radius <= 0.0 {
                    self.events.push(Event::CommandRejected {
                        tick,
                        op: "strike".into(),
                        reason: "bad strike point or radius".into(),
                    });
                    return false;
                }
                let min = [at[0] - radius, at[1] - radius, at[2] - radius];
                let max = [at[0] + radius, at[1] + radius, at[2] + radius];
                let aabb = (min, max);
                if self.voids.contains(&aabb) {
                    return false;
                }
                self.voids.push(aabb);
                self.world_revision = self.world_revision.wrapping_add(1);
                self.events.push(Event::Cut { tick, min, max });
                self.recompute_structure(true);
                true
            }
            Command::Shape { .. } => {
                self.events.push(Event::CommandRejected {
                    tick,
                    op: "shape".into(),
                    reason: "not implemented in Z0 foundations".into(),
                });
                false
            }
            Command::Reinforce { min, max, .. } => {
                if !valid_bounds(*min, *max) {
                    self.events.push(Event::CommandRejected {
                        tick,
                        op: "reinforce".into(),
                        reason: "non-finite or inverted bounds".into(),
                    });
                    return false;
                }
                let box_aabb = (*min, *max);
                let before = self.voids.len();
                self.voids
                    .retain(|&void| !aabb_intersects(void, box_aabb));
                let removed = before - self.voids.len();
                if removed == 0 {
                    return false;
                }
                self.world_revision = self.world_revision.wrapping_add(1);
                self.events.push(Event::Reinforce {
                    tick,
                    min: *min,
                    max: *max,
                    voids_removed: removed,
                });
                self.recompute_structure(true);
                true
            }
        }
    }

    fn production_step(&mut self) {
        if self.outcome.is_some() || self.tick == 0 || self.tick % SPAWN_PERIOD_TICKS != 0 {
            return;
        }
        for faction in [Faction::Amber, Faction::Cobalt] {
            let Some(castle) = self.castles.iter().find(|c| c.faction == faction) else {
                continue;
            };
            if castle.defeated || !castle.loom_intact {
                continue;
            }
            let count = self.units.iter().filter(|u| u.faction == faction).count();
            if count < MAX_UNITS_PER_FACTION {
                self.spawn_unit(faction);
            }
        }
    }

    fn move_units(&mut self) {
        let dt = self.dt;
        let ground = self.world.ground_y;
        let bmin = self.world.bounds_min;
        let bmax = self.world.bounds_max;
        for i in 0..self.units.len() {
            let faction = self.units[i].faction;
            let enemy = faction.enemy();
            let enemy_defeated = self.castle(enemy).defeated;
            if enemy_defeated {
                self.units[i].at_target = true;
                continue;
            }
            let fi = faction_index(faction);
            let is_mender = self.units[i].form == UnitForm::Mender;
            let dir = if is_mender {
                self.mender_guidance[fi]
                    .as_ref()
                    .and_then(|field| field.direction(self.units[i].pos))
            } else {
                self.guidance[fi]
                    .as_ref()
                    .and_then(|field| field.direction(self.units[i].pos))
            };
            let unit = &mut self.units[i];
            if let Some(d) = dir {
                unit.pos[0] = (unit.pos[0] + d[0] * unit.speed * dt).clamp(bmin[0], bmax[0]);
                unit.pos[2] = (unit.pos[2] + d[2] * unit.speed * dt).clamp(bmin[2], bmax[2]);
                unit.pos[1] = ground;
                unit.at_target = false;
            } else {
                unit.at_target = true;
            }
        }
    }

    fn step_matter(&mut self, dt: f32) {
        if self.bodies.is_empty() {
            return;
        }
        let ground = self.world.ground_y;
        let settled = {
            let matter = &mut self.matter;
            let bodies = &mut self.bodies;
            matter.step(bodies, dt, move |p, radius| {
                let bottom = p[1] - radius;
                if bottom < ground {
                    Some(BoundaryContact {
                        normal: [0.0, 1.0, 0.0],
                        depth: ground - bottom,
                    })
                } else {
                    None
                }
            })
        };
        let tick = self.tick;
        for id in settled {
            let Some(idx) = self.bodies.iter().position(|b| b.id == id) else {
                continue;
            };
            let body = self.bodies[idx].clone();
            let meta = self.debris_meta[idx].clone();
            self.matter.enfold_static(&body);
            let pose = [
                body.pos[0],
                body.pos[1],
                body.pos[2],
                body.quat[0],
                body.quat[1],
                body.quat[2],
                body.quat[3],
            ];
            self.residual.push_rubble(RubbleRecord {
                template_id: idx as u32,
                pose,
                rest_p: meta.rest_p,
                material_id: meta.material_id,
            });
        }
        // Advance each castle's re-enfold lifecycle on the one clock.
        for fi in 0..self.castles.len() {
            if !self.castles[fi].lifecycle.is_unfolded() {
                continue;
            }
            let faction = self.castles[fi].faction;
            let any_active = self
                .debris_meta
                .iter()
                .enumerate()
                .any(|(i, meta)| meta.owner == Some(faction) && !self.bodies[i].sleeping);
            let refolded = self.castles[fi].lifecycle.tick(any_active, dt);
            if refolded {
                let c = &self.castles[fi];
                let rubble = self
                    .debris_meta
                    .iter()
                    .filter(|m| m.owner == Some(faction))
                    .count();
                self.events.push(Event::Refold {
                    tick,
                    faction,
                    rubble,
                    residual_rubble: self.residual.rubble_len(),
                    wakes: c.lifecycle.wakes,
                    refolds: c.lifecycle.refolds,
                });
            }
        }
    }

    /// Living war attacks:
    /// - Thrall strikes the nearest enemy wall base.
    /// - Sapper reads the enemy's active-information hinge (`weakest_hinge`)
    ///   and strikes the wall nearest that hinge.
    /// - Mender fills its own castle's nearest cut void (Reinforce).
    /// Every action is the same `Command` path a script or player uses; cadence
    /// derives from the one global tick and unit id (no per-unit timer).
    fn unit_attacks(&mut self) {
        if !self.rules.units_attack || self.outcome.is_some() {
            return;
        }
        let tick = self.tick;
        let period = self.rules.attack_period_ticks.max(1);
        let radius = self.rules.attack_radius;
        let reach = self.rules.attack_reach;
        let ground = self.world.ground_y;
        let mut commands: Vec<Command> = Vec::new();
        for unit in &self.units {
            if unit.form == UnitForm::Mender {
                continue;
            }
            if self.castle(unit.target).defeated {
                continue;
            }
            let phase = tick.wrapping_add((unit.id as u64).wrapping_mul(31));
            if phase % period != 0 {
                continue;
            }
            let Some(enemy_seed) = self.world.castle(unit.target) else {
                continue;
            };
            let reference = if unit.form == UnitForm::Sapper {
                let hinge = self.castle(unit.target).weakest_hinge;
                [hinge[0], ground, hinge[2]]
            } else {
                unit.pos
            };
            let mut best: Option<(f32, [f32; 3])> = None;
            for &wall_idx in &enemy_seed.members.walls {
                let wall = &self.world.members[wall_idx];
                let roll = (tick / period).wrapping_add((unit.id as u64).wrapping_mul(2));
                let point = wall_strike_point(wall, ground, roll);
                let rx = point[0] - reference[0];
                let rz = point[2] - reference[2];
                let rd2 = rx * rx + rz * rz;
                if best.is_none_or(|(bd, _)| rd2 < bd) {
                    best = Some((rd2, point));
                }
            }
            let Some((_, point)) = best else {
                continue;
            };
            let dx = point[0] - unit.pos[0];
            let dz = point[2] - unit.pos[2];
            if dx * dx + dz * dz <= reach * reach {
                commands.push(Command::Strike {
                    at: point,
                    radius,
                });
            }
        }
        for command in commands {
            if self.outcome.is_some() {
                break;
            }
            self.apply_command(&command);
        }
    }

    /// Menders carry material back into their own weakest cut bound and fill
    /// the nearest cut void through `Command::Reinforce`.
    fn mender_actions(&mut self) {
        if !self.rules.units_attack || self.outcome.is_some() {
            return;
        }
        let tick = self.tick;
        let period = self.rules.attack_period_ticks.max(1);
        let reach = self.rules.attack_reach;
        let mut commands: Vec<Command> = Vec::new();
        for unit in &self.units {
            if unit.form != UnitForm::Mender {
                continue;
            }
            let Some(castle_seed) = self.world.castle(unit.faction) else {
                continue;
            };
            if self.castle(unit.faction).defeated {
                continue;
            }
            let phase = tick.wrapping_add((unit.id as u64).wrapping_mul(31));
            if phase % period != 0 {
                continue;
            }
            let mut best: Option<(f32, Aabb)> = None;
            for &member_idx in &castle_seed.members.all() {
                let member = &self.world.members[member_idx];
                let member_box = (member.min, member.max);
                for &void in &self.voids {
                    if !aabb_intersects(member_box, void) {
                        continue;
                    }
                    let center = [
                        0.5 * (void.0[0] + void.1[0]),
                        0.5 * (void.0[1] + void.1[1]),
                        0.5 * (void.0[2] + void.1[2]),
                    ];
                    let dx = center[0] - unit.pos[0];
                    let dz = center[2] - unit.pos[2];
                    let d2 = dx * dx + dz * dz;
                    if best.is_none_or(|(bd, _)| d2 < bd) {
                        best = Some((d2, void));
                    }
                }
            }
            if let Some((d2, void)) = best {
                if d2 <= reach * reach {
                    commands.push(Command::Reinforce {
                        min: void.0,
                        max: void.1,
                        material: MaterialKind::Stone,
                    });
                }
            }
        }
        for command in commands {
            if self.outcome.is_some() {
                break;
            }
            self.apply_command(&command);
        }
    }

    /// Field combat: a unit is a localized excitation with coherence derived
    /// from its castle's structural coherence and local friendly support; an
    /// enemy coherence pressure within the contact radius cancels the weaker
    /// excitation, which re-enfolds into `ResidualStore`. No damage counter is stored.
    fn field_combat(&mut self) {
        if !self.rules.units_attack || self.outcome.is_some() || self.units.len() < 2 {
            return;
        }
        const COMBAT_RADIUS: f32 = 2.5;
        const SUPPORT_RADIUS: f32 = 3.0;
        const COMBAT_MARGIN: f32 = 1.15;
        let snapshot: Vec<(u32, Faction, UnitForm, [f32; 3], f32)> = self
            .units
            .iter()
            .map(|u| (u.id, u.faction, u.form, u.pos, u.form.coherence_weight()))
            .collect();
        let castle_c: [f32; 2] = [
            self.castle(Faction::Amber).coherence,
            self.castle(Faction::Cobalt).coherence,
        ];
        let mut dissolved: Vec<(u32, f32, f32)> = Vec::new();
        for i in 0..snapshot.len() {
            let (_, faction, _, pos, weight) = snapshot[i];
            let own_coh = castle_c[faction_index(faction)] * weight;
            let mut friendly_sum = 0.0f32;
            let mut enemy_pressure = 0.0f32;
            for (j, &(_, other_faction, _, other_pos, other_weight)) in
                snapshot.iter().enumerate()
            {
                if i == j {
                    continue;
                }
                let dx = other_pos[0] - pos[0];
                let dz = other_pos[2] - pos[2];
                let d2 = dx * dx + dz * dz;
                if other_faction == faction {
                    if d2 <= SUPPORT_RADIUS * SUPPORT_RADIUS {
                        friendly_sum += other_weight;
                    }
                } else if d2 <= COMBAT_RADIUS * COMBAT_RADIUS {
                    enemy_pressure += castle_c[faction_index(other_faction)] * other_weight
                        / (1.0 + 0.75 * d2);
                }
            }
            let own = own_coh * (1.0 + 0.25 * friendly_sum.min(2.0));
            if enemy_pressure > own * COMBAT_MARGIN {
                dissolved.push((snapshot[i].0, own, enemy_pressure));
            }
        }
        if dissolved.is_empty() {
            return;
        }
        let tick = self.tick;
        let mut changed = false;
        for (id, coherence, pressure) in dissolved {
            let Some(idx) = self.units.iter().position(|u| u.id == id) else {
                continue;
            };
            let u = self.units.remove(idx);
            let pose = [u.pos[0], u.pos[1], u.pos[2], 0.0, 0.0, 0.0, 1.0];
            self.residual.push_rubble(RubbleRecord {
                template_id: 1000 + u.id,
                pose,
                rest_p: u.pos,
                material_id: 10 + u.form as u32,
            });
            self.events.push(Event::UnitDissolved {
                tick,
                unit: u.id,
                faction: u.faction,
                form: u.form,
                pos: u.pos,
                coherence,
                enemy_pressure: pressure,
            });
            changed = true;
        }
        if changed {
            self.world_revision = self.world_revision.wrapping_add(1);
        }
    }

    /// Advance one fixed-step tick with commands scheduled at the current tick.
    pub fn step(&mut self, commands: &[Command]) {
        for command in commands {
            self.apply_command(command);
        }
        if self.outcome.is_none() {
            self.production_step();
            self.move_units();
            self.field_combat();
            self.unit_attacks();
            self.mender_actions();
        }
        self.step_matter(self.dt);
        self.tick += 1;
    }

    /// Canonical digest of all authoritative state for replay evidence.
    pub fn state_digest(&self) -> String {
        #[derive(Serialize)]
        struct BodySnap {
            id: u32,
            pos: [f32; 3],
            quat: [f32; 4],
            vel: [f32; 3],
            sleeping: bool,
        }
        #[derive(Serialize)]
        struct Snapshot<'a> {
            tick: u64,
            outcome: &'a Option<Outcome>,
            voids: &'a [Aabb],
            castles: &'a [CastleState],
            units: &'a [Unit],
            spawned_by_faction: &'a [u32; 2],
            bodies: Vec<BodySnap>,
            residual_rubble: usize,
            events_len: usize,
        }
        let bodies = self
            .bodies
            .iter()
            .map(|b| BodySnap {
                id: b.id,
                pos: b.pos,
                quat: b.quat,
                vel: b.vel,
                sleeping: b.sleeping,
            })
            .collect();
        let snap = Snapshot {
            tick: self.tick,
            outcome: &self.outcome,
            voids: &self.voids,
            castles: &self.castles,
            units: &self.units,
            spawned_by_faction: &self.spawned_by_faction,
            bodies,
            residual_rubble: self.residual.rubble_len(),
            events_len: self.events.len(),
        };
        json_digest(&snap)
    }

    /// True if any cut void contains a member of this castle by role Loom.
    pub fn loom_cut(&self, faction: Faction) -> bool {
        let Some(castle) = self.world.castle(faction) else {
            return false;
        };
        let member = &self.world.members[castle.members.loom];
        self.voids
            .iter()
            .any(|v| aabb_intersects((member.min, member.max), *v))
            || self
                .voids
                .iter()
                .any(|v| point_in_aabb(member.center(), *v))
    }

    /// True if any cut void hits the Hearth member.
    pub fn hearth_cut(&self, faction: Faction) -> bool {
        let Some(castle) = self.world.castle(faction) else {
            return false;
        };
        let member = &self.world.members[castle.members.hearth];
        self.voids
            .iter()
            .any(|v| voids_hit_member(member, std::slice::from_ref(v)))
    }
}

fn wall_strike_point(member: &crate::seed::WorldMember, ground_y: f32, roll: u64) -> [f32; 3] {
    let center = member.center();
    let sx = member.max[0] - member.min[0];
    let sz = member.max[2] - member.min[2];
    let mut point = [center[0], ground_y + 0.5, center[2]];
    if sx >= sz {
        let span = sx.max(0.4);
        let step = span / 5.0;
        point[0] = (member.min[0] + step * (roll % 5) as f32 + step * 0.5)
            .clamp(member.min[0] + 0.1, member.max[0] - 0.1);
    } else {
        let span = sz.max(0.4);
        let step = span / 5.0;
        point[2] = (member.min[2] + step * (roll % 5) as f32 + step * 0.5)
            .clamp(member.min[2] + 0.1, member.max[2] - 0.1);
    }
    point
}

fn valid_bounds(min: [f32; 3], max: [f32; 3]) -> bool {
    min.iter().chain(max.iter()).all(|v| v.is_finite())
        && (0..3).all(|k| min[k] < max[k])
}

fn route_changed(before: Option<f32>, after: Option<f32>) -> bool {
    match (before, after) {
        (Some(a), Some(b)) => (a - b).abs() > 0.25,
        (None, Some(_)) | (Some(_), None) => true,
        (None, None) => false,
    }
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn mix_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn role_material_id(role: crate::seed::MemberRole) -> u32 {
    use crate::seed::MemberRole::*;
    match role {
        WallNorth | WallSouth | WallWest | WallEast => 1,
        Roof => 2,
        Hearth => 3,
        Loom => 4,
        Bridge => 5,
        Banner => 6,
        Window => 7,
        Gate => 8,
        Earth => 9,
        Cornice => 10,
        Merlon => 11,
    }
}

/// Deterministic evidence of one replay: digests and events, no wall-clock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayEvidence {
    pub schema: String,
    pub seed_digest: String,
    pub world_digest: String,
    pub script_digest: String,
    pub dt: f32,
    #[serde(default)]
    pub rules: MatchRules,
    pub ticks: u64,
    pub initial_digest: String,
    pub tick_digests: Vec<String>,
    pub final_digest: String,
    pub outcome: Option<Outcome>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunMetrics {
    pub ticks: u64,
    pub events: usize,
    pub units_spawned: u32,
    pub collapses: u32,
    pub refolds: u32,
    pub residual_rubble: usize,
    pub sim_ms: f64,
    pub ms_per_tick: f64,
}

impl Default for RunMetrics {
    fn default() -> Self {
        Self {
            ticks: 0,
            events: 0,
            units_spawned: 0,
            collapses: 0,
            refolds: 0,
            residual_rubble: 0,
            sim_ms: 0.0,
            ms_per_tick: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchManifest {
    #[serde(flatten)]
    pub replay: ReplayEvidence,
    pub events: Vec<Event>,
    pub metrics: RunMetrics,
}

/// Run a deterministic headless match with explicit rules and return both the
/// final game state (for a viewport projection) and its replay manifest.
pub fn run_script_with_match_rules(
    seed: ValleySeed,
    script: &Script,
    ticks: u64,
    rules: MatchRules,
) -> Result<(Match, MatchManifest), String> {
    seed.validate()?;
    script.validate()?;
    let mut game = Match::new_with_rules(seed.clone(), rules)?;
    let initial_digest = game.state_digest();
    let mut tick_digests = Vec::with_capacity(ticks as usize);
    for t in 0..ticks {
        let commands: Vec<Command> = script
            .commands
            .iter()
            .filter(|c| c.at_tick == t)
            .map(|c| c.command.clone())
            .collect();
        game.step(&commands);
        tick_digests.push(game.state_digest());
    }
    let final_digest = tick_digests
        .last()
        .cloned()
        .unwrap_or_else(|| initial_digest.clone());
    let collapses = game
        .events
        .iter()
        .filter(|e| matches!(e, Event::Collapse { .. }))
        .count() as u32;
    let refolds = game
        .events
        .iter()
        .filter(|e| matches!(e, Event::Refold { .. }))
        .count() as u32;
    let metrics = RunMetrics {
        ticks,
        events: game.events.len(),
        units_spawned: game.next_unit_id,
        collapses,
        refolds,
        residual_rubble: game.residual.rubble_len(),
        sim_ms: 0.0,
        ms_per_tick: 0.0,
    };
    let outcome = game.outcome.clone();
    let manifest = MatchManifest {
        replay: ReplayEvidence {
            schema: MATCH_SCHEMA.to_string(),
            seed_digest: seed.digest(),
            world_digest: game.world.digest(),
            script_digest: json_digest(script),
            dt: SIM_DT,
            rules,
            ticks,
            initial_digest,
            tick_digests,
            final_digest,
            outcome,
        },
        events: game.events.clone(),
        metrics,
    };
    Ok((game, manifest))
}

/// Run with the default (passive) foundation rules.
pub fn run_script_with_match(
    seed: ValleySeed,
    script: &Script,
    ticks: u64,
) -> Result<(Match, MatchManifest), String> {
    run_script_with_match_rules(seed, script, ticks, MatchRules::default())
}

/// Run a deterministic headless match from a seed and command script.
pub fn run_script(
    seed: ValleySeed,
    script: &Script,
    ticks: u64,
) -> Result<MatchManifest, String> {
    Ok(run_script_with_match(seed, script, ticks)?.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::tests::two_keeps_seed;

    fn guided_opening_cut() -> Command {
        Command::Cut {
            min: [-17.2, 0.0, 1.4],
            max: [-11.0, 2.0, 3.1],
        }
    }

    fn event_index(events: &[Event], pred: impl Fn(&Event) -> bool) -> Option<usize> {
        events.iter().position(pred)
    }

    #[test]
    fn match_initial_units_have_guidance_route() {
        let game = Match::new(two_keeps_seed()).unwrap();
        assert_eq!(game.units.len(), 2);
        for unit in &game.units {
            assert!(unit.last_route_cost.is_some(), "unit must have a route");
            assert!(!unit.at_target);
            let fi = faction_index(unit.faction);
            assert!(game.guidance[fi]
                .as_ref()
                .unwrap()
                .direction(unit.pos)
                .is_some());
        }
    }

    #[test]
    fn idle_match_stands_and_replays_identically() {
        let seed = two_keeps_seed();
        let script = Script::empty();
        let a = run_script(seed.clone(), &script, 2400).unwrap();
        let b = run_script(seed, &script, 2400).unwrap();
        assert_eq!(a.replay, b.replay);
        assert_eq!(a.events, b.events);
        assert!(a.replay.outcome.is_none(), "idle keeps must stand");
        assert_eq!(a.metrics.collapses, 0);
        assert_eq!(a.metrics.refolds, 0);
        assert!(a.metrics.units_spawned >= 4);
        assert_eq!(a.events.len(), a.metrics.events);
    }

    #[test]
    fn cut_footing_collapses_castle_and_refolds_rubble() {
        let seed = two_keeps_seed();
        let script = Script {
            schema: SCRIPT_SCHEMA.to_string(),
            commands: vec![ScheduledCommand {
                at_tick: 1,
                command: guided_opening_cut(),
            }],
        };
        let a = run_script(seed.clone(), &script, 400).unwrap();
        let b = run_script(seed, &script, 400).unwrap();
        assert_eq!(a.replay, b.replay, "same seed + script -> identical chain");
        assert_eq!(a.events, b.events, "same seed + script -> identical ledger");

        let outcome = a.replay.outcome.as_ref().expect("match must end");
        assert_eq!(outcome.winner, Some(Faction::Cobalt));
        assert_eq!(outcome.loser, Some(Faction::Amber));

        let cut = event_index(&a.events, |e| matches!(e, Event::Cut { .. })).unwrap();
        let pre_support = event_index(&a.events, |e| {
            matches!(e, Event::SupportDelta { faction: Faction::Amber, anchor_ratio, peak_q, .. } if *anchor_ratio < 0.95 && *peak_q > 0.0)
        })
        .expect("pre-collapse support delta with live hinge");
        let hinge = event_index(&a.events, |e| matches!(e, Event::HingeMoved { faction: Faction::Amber, .. }))
            .expect("hinge moved under the cut");
        let collapse = event_index(&a.events, |e| matches!(e, Event::Collapse { faction: Faction::Amber, .. }))
            .expect("support collapse");
        let defeat = event_index(&a.events, |e| matches!(e, Event::Defeat { faction: Faction::Amber, .. }))
            .expect("defeat follows collapse");
        let refold = event_index(&a.events, |e| matches!(e, Event::Refold { faction: Faction::Amber, .. }))
            .expect("rubble re-enfolds");
        assert!(cut < pre_support && pre_support < hinge && hinge < collapse);
        assert!(collapse < defeat && defeat < refold);
        assert!(a.metrics.collapses >= 1);
        assert!(a.metrics.refolds >= 1);
        assert_eq!(a.metrics.residual_rubble, 8, "7 castle bodies + 1 dissolved unit");

        let guidance_updates = a
            .events
            .iter()
            .filter(|e| matches!(e, Event::GuidanceUpdate { .. }))
            .count();
        assert!(guidance_updates >= 1, "support change recomputes guidance");
    }

    #[test]
    fn cutting_loom_stops_only_its_production() {
        let seed = two_keeps_seed();
        let world = seed.unfold().unwrap();
        let cobalt = world.castle(Faction::Cobalt).unwrap();
        let loom = &world.members[cobalt.members.loom];
        let c = loom.center();
        let cut = Command::Cut {
            min: [c[0] - 0.2, c[1] - 0.2, c[2] - 0.2],
            max: [c[0] + 0.2, c[1] + 0.2, c[2] + 0.2],
        };
        let script = Script {
            schema: SCRIPT_SCHEMA.to_string(),
            commands: vec![ScheduledCommand {
                at_tick: 1,
                command: cut,
            }],
        };
        let manifest = run_script(seed, &script, 720).unwrap();
        assert!(manifest
            .events
            .iter()
            .any(|e| matches!(e, Event::GuidanceUpdate { .. })));
        let cobalt_spawns = manifest
            .events
            .iter()
            .filter(|e| matches!(e, Event::UnitSpawn { faction: Faction::Cobalt, .. }))
            .count();
        let amber_spawns = manifest
            .events
            .iter()
            .filter(|e| matches!(e, Event::UnitSpawn { faction: Faction::Amber, .. }))
            .count();
        assert_eq!(cobalt_spawns, 1, "cut Loom stops Cobalt production");
        assert!(amber_spawns >= 2, "untouched Amber keeps producing");
    }

    #[test]
    fn living_war_units_attack_and_collapse_deterministically() {
        let seed = two_keeps_seed();
        let script = Script::empty();
        let (game_a, a) =
            run_script_with_match_rules(seed.clone(), &script, 2400, MatchRules::war()).unwrap();
        let (_game_b, b) =
            run_script_with_match_rules(seed, &script, 2400, MatchRules::war()).unwrap();
        assert_eq!(a.replay, b.replay, "living war replay must be deterministic");
        assert_eq!(a.events, b.events, "living war ledger must be deterministic");
        let manifest = a;
        assert!(manifest.replay.outcome.is_some(), "one castle must fall");
        assert!(manifest.metrics.collapses >= 1);
        assert!(manifest.metrics.refolds >= 1, "rubble must re-enfold");
        let cuts_amber = manifest
            .events
            .iter()
            .filter(|e| matches!(e, Event::Cut { min, max, .. } if 0.5 * (min[0] + max[0]) < 0.0))
            .count();
        let cuts_cobalt = manifest
            .events
            .iter()
            .filter(|e| matches!(e, Event::Cut { min, max, .. } if 0.5 * (min[0] + max[0]) > 0.0))
            .count();
        assert!(cuts_amber >= 2, "Cobalt units must strike Amber: {cuts_amber}");
        assert!(cuts_cobalt >= 2, "Amber units must strike Cobalt: {cuts_cobalt}");
        assert!(manifest
            .events
            .iter()
            .any(|e| matches!(e, Event::GuidanceUpdate { .. })));
        assert!(
            manifest
                .events
                .iter()
                .any(|e| matches!(e, Event::Reinforce { .. })),
            "Menders must repair a cut through the one Reinforce command path"
        );
        assert!(
            manifest
                .events
                .iter()
                .any(|e| matches!(e, Event::UnitDissolved { .. })),
            "field combat / whole-coherence loss must dissolve units into residual"
        );
        assert!(manifest
            .events
            .iter()
            .any(|e| matches!(e, Event::UnitSpawn { form: UnitForm::Sapper, .. })));
        assert!(manifest
            .events
            .iter()
            .any(|e| matches!(e, Event::UnitSpawn { form: UnitForm::Mender, .. })));
        let mut game = game_a;
        game.step(&[]);
        assert_eq!(game.tick, 2401);
    }

    #[test]
    fn field_combat_dissolves_outnumbered_excitation_into_residual() {
        let seed = two_keeps_seed();
        let mut game = Match::new_with_rules(seed, MatchRules::war()).unwrap();
        game.units.clear();
        game.units.push(Unit::new(
            10,
            Faction::Amber,
            [0.5, 0.0, 0.0],
            UNIT_SPEED,
            UnitForm::Thrall,
        ));
        game.units.push(Unit::new(
            11,
            Faction::Amber,
            [-0.5, 0.0, 0.0],
            UNIT_SPEED,
            UnitForm::Thrall,
        ));
        game.units.push(Unit::new(
            12,
            Faction::Cobalt,
            [0.0, 0.0, 0.0],
            UNIT_SPEED,
            UnitForm::Thrall,
        ));
        let before = game.residual.rubble_len();
        game.field_combat();
        assert_eq!(game.units.len(), 2, "the outnumbered Cobalt excitation dissolves");
        assert!(game.units.iter().all(|u| u.faction == Faction::Amber));
        assert!(game.events.iter().any(|e| matches!(
            e,
            Event::UnitDissolved {
                unit: 12,
                faction: Faction::Cobalt,
                ..
            }
        )));
        assert_eq!(game.residual.rubble_len(), before + 1);
        assert_eq!(game.world_revision, 1);
    }

    #[test]
    fn wall_breach_opens_a_route_through_the_enemy_wall() {
        let seed = two_keeps_seed();
        let game = Match::new(seed).unwrap();
        let from = game.world.castle(Faction::Amber).unwrap().spawn;
        let goal = game.castle(Faction::Cobalt).weakest_hinge;
        let intact = GuidanceField::build(&game.world, &[], &[], goal, from);
        let before = intact.remaining_cost(from).expect("intact route");
        let intact_goal = intact.snapped_goal();
        let breach = ([11.8, 0.0, -3.2], [13.4, 2.0, -2.2]);
        let open = GuidanceField::build(&game.world, &[breach], &[], goal, from);
        let after = open.remaining_cost(from).expect("breached route");
        let breached_goal = open.snapped_goal();
        assert_ne!(
            intact_goal, breached_goal,
            "a breach through the north wall must open the interior as the reachable target"
        );
        assert_ne!(after, before, "the guidance route must recompute after the breach");
        let dist = |p: [f32; 3]| ((p[0] - goal[0]).powi(2) + (p[2] - goal[2]).powi(2)).sqrt();
        assert!(
            dist(breached_goal) < dist(intact_goal),
            "the breached route must reach closer to the hinge: intact {intact_goal:?} ({}) vs breached {breached_goal:?} ({})",
            dist(intact_goal),
            dist(breached_goal)
        );
    }

    #[test]
    fn short_strike_on_support_moves_hinge_without_collapse() {
        let seed = two_keeps_seed();
        let script = Script {
            schema: SCRIPT_SCHEMA.to_string(),
            commands: vec![ScheduledCommand {
                at_tick: 1,
                command: Command::Cut {
                    min: [-17.0, 0.0, 2.4],
                    max: [-11.0, 1.0, 3.1],
                },
            }],
        };
        let manifest = run_script(seed, &script, 120).unwrap();
        assert!(manifest.replay.outcome.is_none());
        assert!(manifest
            .events
            .iter()
            .any(|e| matches!(e, Event::HingeMoved { faction: Faction::Amber, .. })));
        assert!(!manifest
            .events
            .iter()
            .any(|e| matches!(e, Event::Collapse { .. })));
    }

    fn scenario_seed() -> ValleySeed {
        serde_json::from_str(include_str!("../../../scenarios/two_keeps_v0/seed.json"))
            .expect("two_keeps_v0 seed parses")
    }

    #[test]
    fn destructible_materials_shatter_and_earth_dig_opens_route() {
        use crate::seed::MemberRole;
        let seed = scenario_seed();
        seed.validate().unwrap();
        let world = seed.unfold().unwrap();
        let field = StructureField::from_members(&world.structural_members());
        assert_eq!(field.evaluate(&[]).len(), 2, "ornaments/earth are non-structural");
        assert!(world
            .members
            .iter()
            .any(|m| m.role == MemberRole::Earth && !m.structural));
        assert!(world
            .members
            .iter()
            .any(|m| m.role == MemberRole::Window && !m.structural));
        assert!(world
            .members
            .iter()
            .any(|m| m.role == MemberRole::Roof && MaterialKind::from_section(&m.material) == MaterialKind::Timber));

        let mut game = Match::new_with_rules(seed.clone(), MatchRules::passive()).unwrap();
        let cobalt_spawn = world.castle(Faction::Cobalt).unwrap().spawn;
        let goal = [0.0, world.ground_y, 0.0];
        let intact = GuidanceField::build(&world, &[], &[], goal, cobalt_spawn);
        let route_before = intact
            .remaining_cost(cobalt_spawn)
            .expect("intact route around the earth berm");
        assert!(game.apply_command(&Command::Strike {
            at: [6.5, 0.6, 0.0],
            radius: 0.9,
        }));
        let dug = GuidanceField::build(&world, &game.voids, &[], goal, cobalt_spawn);
        let route_after = dug
            .remaining_cost(cobalt_spawn)
            .expect("route through the dug earth");
        assert!(
            route_after < route_before - 0.5,
            "digging the earth berm must open the route: {route_before} -> {route_after}"
        );
        assert!(
            !game.guidance[1].as_ref().unwrap().remaining_cost(cobalt_spawn).is_none(),
            "game guidance still resolves after the earth cut"
        );

        assert!(game.apply_command(&Command::Strike {
            at: [-11.54, 0.9, 0.0],
            radius: 0.5,
        }));
        assert!(game.apply_command(&Command::Strike {
            at: [-11.53, 2.8, -0.4],
            radius: 0.7,
        }));
        assert!(game.apply_command(&Command::Strike {
            at: [-15.3, 2.1, -3.04],
            radius: 0.6,
        }));

        let broken: Vec<(MemberRole, usize)> = game
            .events
            .iter()
            .filter_map(|e| match e {
                Event::PropBroken { role, shards, .. } => Some((*role, *shards)),
                _ => None,
            })
            .collect();
        assert!(broken
            .iter()
            .any(|(r, n)| *r == MemberRole::Earth && *n >= 4));
        assert!(broken.iter().any(|(r, n)| *r == MemberRole::Gate && *n == 4));
        assert!(broken.iter().any(|(r, n)| *r == MemberRole::Banner && *n == 3));
        assert!(broken.iter().any(|(r, n)| *r == MemberRole::Window && *n == 6));

        let kinds: Vec<MaterialKind> = game.debris_meta.iter().map(|m| m.kind).collect();
        for kind in [
            MaterialKind::Earth,
            MaterialKind::Iron,
            MaterialKind::Cloth,
            MaterialKind::Glass,
        ] {
            assert!(kinds.contains(&kind), "missing {kind:?} debris");
        }
        for (body, meta) in game.bodies.iter().zip(&game.debris_meta) {
            let section = meta.kind.section();
            assert!((body.restitution - section.restitution.clamp(0.05, 0.45)).abs() < 1.0e-5);
            assert!((body.friction - section.friction.clamp(0.2, 0.95)).abs() < 1.0e-5);
        }

        let commands = [
            Command::Strike {
                at: [6.5, 0.6, 0.0],
                radius: 0.9,
            },
            Command::Strike {
                at: [-11.54, 0.9, 0.0],
                radius: 0.5,
            },
            Command::Strike {
                at: [-11.53, 2.8, -0.4],
                radius: 0.7,
            },
            Command::Strike {
                at: [-15.3, 2.1, -3.04],
                radius: 0.6,
            },
        ];
        for _ in 0..600 {
            game.step(&[]);
        }
        assert!(
            game.residual.rubble_len() >= 14,
            "props settle into residual rubble: {}",
            game.residual.rubble_len()
        );
        let digest_a = game.state_digest();
        let mut game_b = Match::new_with_rules(seed, MatchRules::passive()).unwrap();
        for command in &commands {
            assert!(game_b.apply_command(command));
        }
        for _ in 0..600 {
            game_b.step(&[]);
        }
        assert_eq!(digest_a, game_b.state_digest());
    }

    #[test]
    fn collapse_debris_carries_roof_and_ornament_materials() {
        let seed = scenario_seed();
        let mut game = Match::new_with_rules(seed, MatchRules::passive()).unwrap();
        assert!(game.apply_command(&guided_opening_cut_cmd()));
        let kinds: Vec<MaterialKind> = game.debris_meta.iter().map(|m| m.kind).collect();
        for kind in [
            MaterialKind::Stone,
            MaterialKind::Timber,
            MaterialKind::Iron,
            MaterialKind::Cloth,
            MaterialKind::Glass,
        ] {
            assert!(kinds.contains(&kind), "collapse debris missing {kind:?}");
        }
        assert_eq!(
            game.events
                .iter()
                .filter(|e| matches!(e, Event::PropBroken { .. }))
                .count(),
            0,
            "castles collapse through StructureField, not prop hits"
        );
    }

    fn guided_opening_cut_cmd() -> Command {
        Command::Cut {
            min: [-17.2, 0.0, 1.4],
            max: [-11.0, 2.0, 3.1],
        }
    }
}
