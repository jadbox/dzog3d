//! ZogCraft game law: castle coherence, Hearth/Loom anchors, and unit records.
//!
//! Castle strength is derived coherence, never a stored damage counter. A
//! castle is a structural component evaluated by the engine's `StructureField`;
//! its coherence is a derived summary of support and anchor ratios, and defeat
//! is collapse or a severed Hearth. Units are processes, not engine types.

use crate::seed::{CastleMembers, Faction, World, WorldMember};
use rheo_dzog::structure_field::StructureState;
use rheo_dzog::unfold::UnfoldHandle;
use serde::{Deserialize, Serialize};

/// Axis-aligned box in world coordinates: `(min, max)`.
pub type Aabb = ([f32; 3], [f32; 3]);

/// True when two boxes overlap with positive volume.
pub fn aabb_intersects(a: Aabb, b: Aabb) -> bool {
    (0..3).all(|k| a.0[k] < b.1[k] && b.0[k] < a.1[k])
}

/// True when a point lies strictly inside a box.
pub fn point_in_aabb(p: [f32; 3], aabb: Aabb) -> bool {
    (0..3).all(|k| p[k] > aabb.0[k] && p[k] < aabb.1[k])
}

/// True when any cut void overlaps this member.
pub fn voids_hit_member(member: &WorldMember, voids: &[Aabb]) -> bool {
    voids
        .iter()
        .any(|&v| aabb_intersects((member.min, member.max), v))
}

/// Derived castle coherence from the structural field outputs. This is a
/// summary of support, not an independently decremented resource.
pub fn castle_coherence(anchor: f32, support: f32, roof: f32, corner: f32) -> f32 {
    (0.35 * anchor.clamp(0.0, 1.0)
        + 0.35 * support.clamp(0.0, 1.0)
        + 0.20 * roof.clamp(0.0, 1.0)
        + 0.10 * corner.clamp(0.0, 1.0))
        .clamp(0.0, 1.0)
}

/// One living castle: a structural component plus its Hearth and Loom roles.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CastleState {
    pub faction: Faction,
    pub component_id: Option<usize>,
    pub member_indices: CastleMembers,
    pub coherence: f32,
    pub anchor_ratio: f32,
    pub support_ratio: f32,
    pub roof_support: f32,
    pub corner_support: f32,
    pub peak_q: f32,
    pub weakest_hinge: [f32; 3],
    pub tilt_dir: [f32; 3],
    pub stressed: bool,
    pub compromised: bool,
    pub collapsed: bool,
    pub loom_intact: bool,
    pub hearth_intact: bool,
    pub defeated: bool,
    pub collapse_announced: bool,
    pub defeat_announced: bool,
    pub lifecycle: UnfoldHandle,
}

impl CastleState {
    /// Build the initial castle record; structural values are filled by the
    /// first support evaluation.
    pub fn from_world(world: &World, faction: Faction, members: CastleMembers) -> Self {
        let center = world
            .castle(faction)
            .map(|c| [c.center[0], world.ground_y + 1.0, c.center[1]])
            .unwrap_or([0.0, world.ground_y, 0.0]);
        let _ = members;
        Self {
            faction,
            component_id: None,
            member_indices: members,
            coherence: 1.0,
            anchor_ratio: 1.0,
            support_ratio: 1.0,
            roof_support: 1.0,
            corner_support: 1.0,
            peak_q: 0.0,
            weakest_hinge: center,
            tilt_dir: [0.0, 0.0, -1.0],
            stressed: false,
            compromised: false,
            collapsed: false,
            loom_intact: true,
            hearth_intact: true,
            defeated: false,
            collapse_announced: false,
            defeat_announced: false,
            lifecycle: UnfoldHandle::new(0.5),
        }
    }

    /// Refresh all structural readings from the current component state and
    /// cut voids. Keeps the collapse/defeat flags monotone.
    pub fn refresh(&mut self, world: &World, state: Option<&StructureState>, voids: &[Aabb]) {
        if let Some(st) = state {
            self.component_id = Some(st.id);
            self.anchor_ratio = st.anchor_ratio;
            self.support_ratio = st.support_ratio;
            self.roof_support = st.roof_support;
            self.corner_support = st.corner_support;
            self.peak_q = st.peak_q;
            self.weakest_hinge = st.locus_q;
            self.tilt_dir = st.tilt_dir;
            self.stressed = st.stressed;
            self.compromised = st.compromised;
            self.collapsed |= st.collapsed;
        }
        self.coherence = if self.collapsed {
            0.0
        } else {
            castle_coherence(
                self.anchor_ratio,
                self.support_ratio,
                self.roof_support,
                self.corner_support,
            )
        };
        let loom = &world.members[self.member_indices.loom];
        let hearth = &world.members[self.member_indices.hearth];
        self.loom_intact = !self.collapsed && !voids_hit_member(loom, voids);
        self.hearth_intact = !self.collapsed && !voids_hit_member(hearth, voids);
        self.defeated |= self.collapsed || !self.hearth_intact;
    }

    /// The Hearth and Loom member indices for this castle.
    pub fn anchor_members(&self) -> (usize, usize) {
        (self.member_indices.hearth, self.member_indices.loom)
    }
}

/// Unit roles are forms (data), never engine types.
/// - `Thrall`: marches and breaks the nearest enemy wall.
/// - `Sapper`: reads the enemy's active-information hinge and strikes there.
/// - `Mender`: follows its own castle's weakest hinge and re-fills a cut void.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitForm {
    Thrall,
    Sapper,
    Mender,
}

impl UnitForm {
    /// Field weight (coherence/susceptibility): a form parameter, not a resource.
    pub fn coherence_weight(self) -> f32 {
        match self {
            Self::Thrall => 1.0,
            Self::Sapper => 0.90,
            Self::Mender => 0.80,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Thrall => "thrall",
            Self::Sapper => "sapper",
            Self::Mender => "mender",
        }
    }
}

/// One unit process on the one clock. No timers live on the record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub faction: Faction,
    pub target: Faction,
    pub form: UnitForm,
    pub pos: [f32; 3],
    pub speed: f32,
    pub at_target: bool,
    /// Last guidance cost in metres, for route-change evidence.
    pub last_route_cost: Option<f32>,
}

impl Unit {
    pub fn new(id: u32, faction: Faction, pos: [f32; 3], speed: f32, form: UnitForm) -> Self {
        Self {
            id,
            faction,
            target: faction.enemy(),
            form,
            pos,
            speed,
            at_target: false,
            last_route_cost: None,
        }
    }
}

/// Why the match ended, if it has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub winner: Option<Faction>,
    pub loser: Option<Faction>,
    pub reason: String,
    pub tick: u64,
}

