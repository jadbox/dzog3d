//! ZogCraft valley seed schema (`zogcraft-valley/1`) and deterministic unfold.
//!
//! A valley is a compact recipe of relations — valley bounds, two castle
//! recipes, a bridge — never a mesh. `unfold_seed` derives one deterministic
//! world record of structural members and castle anchors from it.

use crate::digest::json_digest;
use rheo_dzog::material::{MaterialForm, MaterialSection};
use serde::{Deserialize, Serialize};

pub const VALLEY_SCHEMA: &str = "zogcraft-valley/1";
pub const WORLD_SCHEMA: &str = "zogcraft-world/1";
pub const BRIDGE_ROLE_NAME: &str = "bridge";

/// The two warring valley factions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Faction {
    Amber,
    Cobalt,
}

impl Faction {
    pub fn enemy(self) -> Self {
        match self {
            Self::Amber => Self::Cobalt,
            Self::Cobalt => Self::Amber,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Amber => "amber",
            Self::Cobalt => "cobalt",
        }
    }
}

/// Small material palette for the valley. Every property stays in one
/// `MaterialSection`; structure, optics and fracture read that record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialKind {
    Stone,
    Brick,
    Timber,
    Iron,
    Glass,
    Cloth,
    Earth,
}

impl MaterialKind {
    /// Fixed palette order; debris synthetic slots and fracture laws index it.
    pub const ALL: [MaterialKind; 7] = [
        Self::Stone,
        Self::Brick,
        Self::Timber,
        Self::Iron,
        Self::Glass,
        Self::Cloth,
        Self::Earth,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Stone => 0,
            Self::Brick => 1,
            Self::Timber => 2,
            Self::Iron => 3,
            Self::Glass => 4,
            Self::Cloth => 5,
            Self::Earth => 6,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stone => "stone",
            Self::Brick => "brick",
            Self::Timber => "timber",
            Self::Iron => "iron",
            Self::Glass => "glass",
            Self::Cloth => "cloth",
            Self::Earth => "earth",
        }
    }

    /// Recover the palette kind from a material record (section equality over
    /// the fixed palette; the world stores sections, not parallel kind tags).
    pub fn from_section(section: &MaterialSection) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.section() == *section)
            .unwrap_or(Self::Stone)
    }

    pub fn section(self) -> MaterialSection {
        match self {
            Self::Stone => MaterialSection {
                albedo: [0.47, 0.46, 0.44],
                accent: [0.30, 0.29, 0.27],
                pattern: 2,
                pattern_scale: 0.0,
                density: 2300.0,
                cohesion: 2.4e6,
                stiffness: 3.0e10,
                damping: 0.04,
                restitution: 0.10,
                friction: 0.72,
                roughness: 0.82,
                ..Default::default()
            },
            Self::Brick => MaterialSection {
                albedo: [0.52, 0.29, 0.22],
                accent: [0.33, 0.31, 0.29],
                pattern: 3,
                pattern_scale: 0.44,
                density: 1900.0,
                cohesion: 1.8e6,
                stiffness: 2.2e10,
                damping: 0.05,
                restitution: 0.12,
                friction: 0.68,
                roughness: 0.78,
                ..Default::default()
            },
            Self::Timber => MaterialSection {
                albedo: [0.42, 0.29, 0.17],
                accent: [0.25, 0.17, 0.10],
                pattern: 0,
                pattern_scale: 0.0,
                density: 650.0,
                cohesion: 8.0e5,
                stiffness: 1.2e10,
                damping: 0.06,
                restitution: 0.16,
                friction: 0.62,
                roughness: 0.74,
                form: MaterialForm {
                    kind: MaterialForm::WOOD,
                    depth: 0.65,
                    scale: 6.0,
                    anisotropy: 0.85,
                },
                ..Default::default()
            },
            Self::Iron => MaterialSection {
                albedo: [0.37, 0.39, 0.43],
                accent: [0.19, 0.21, 0.25],
                pattern: 2,
                pattern_scale: 0.0,
                metallic: 0.86,
                roughness: 0.34,
                density: 7800.0,
                cohesion: 3.6e7,
                stiffness: 2.1e11,
                damping: 0.08,
                restitution: 0.22,
                friction: 0.55,
                form: MaterialForm {
                    kind: MaterialForm::CORRUGATED,
                    depth: 0.45,
                    scale: 9.0,
                    anisotropy: 0.65,
                },
                ..Default::default()
            },
            Self::Glass => MaterialSection {
                albedo: [0.72, 0.86, 0.90],
                accent: [0.92, 0.98, 1.0],
                pattern: 2,
                pattern_scale: 0.0,
                transmission: 0.92,
                ior: 1.5,
                dispersion: 0.02,
                absorption: [0.35, 0.06, 0.02],
                optical_density: 0.35,
                density: 2500.0,
                cohesion: 6.0e5,
                stiffness: 7.0e10,
                damping: 0.03,
                restitution: 0.14,
                friction: 0.42,
                roughness: 0.05,
                two_sided: true,
                ..Default::default()
            },
            Self::Cloth => MaterialSection {
                albedo: [0.68, 0.18, 0.14],
                accent: [0.86, 0.78, 0.66],
                pattern: 1,
                pattern_scale: 0.0,
                form: MaterialForm {
                    kind: MaterialForm::WEAVE,
                    depth: 0.40,
                    scale: 42.0,
                    anisotropy: 0.60,
                },
                two_sided: true,
                back_albedo: [0.42, 0.12, 0.10],
                density: 140.0,
                cohesion: 1.0e5,
                stiffness: 5.0e8,
                damping: 0.25,
                restitution: 0.05,
                friction: 0.60,
                roughness: 0.90,
                ..Default::default()
            },
            Self::Earth => MaterialSection {
                albedo: [0.28, 0.22, 0.15],
                accent: [0.20, 0.16, 0.10],
                pattern: 2,
                pattern_scale: 0.0,
                form: MaterialForm {
                    kind: MaterialForm::CONCRETE,
                    depth: 0.85,
                    scale: 1.0,
                    anisotropy: 0.0,
                },
                density: 1600.0,
                cohesion: 9.0e5,
                stiffness: 4.0e8,
                damping: 0.14,
                restitution: 0.05,
                friction: 0.78,
                roughness: 0.94,
                ..Default::default()
            },
        }
    }
}

/// Bridge record: one deck member in the world, plus the recipe relation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BridgeRecipe {
    pub center: [f32; 2],
    pub half_extent: [f32; 2],
    pub thickness: f32,
    pub deck_y: f32,
    pub material: MaterialKind,
}

/// One faction castle recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CastleRecipe {
    pub faction: Faction,
    /// Valley x/z of the keep center.
    pub center: [f32; 2],
    /// Half extents of the keep footprint in x/z (wall outer faces).
    pub half_extent: [f32; 2],
    pub wall_height: f32,
    pub wall_thickness: f32,
    pub roof_thickness: f32,
    pub roof_overhang: f32,
    pub material: MaterialKind,
    /// Optional roof material (defaults to the wall material).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_material: Option<MaterialKind>,
    /// Optional non-structural ornaments (banners, windows, gates) attached to
    /// this castle's ledger; cut voids shatter them into material-law debris.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ornaments: Vec<OrnamentRecipe>,
    /// Unit direction from this castle toward the enemy (x/z).
    pub facing: [f32; 2],
    /// Full footprint of the Hearth foundation slab (must meet the walls).
    pub hearth_size: [f32; 2],
    pub hearth_height: f32,
    /// Full footprint of the Loom column rising above the Hearth.
    pub loom_size: [f32; 2],
    /// Distance outside the facing outer wall where units condense.
    pub spawn_offset: f32,
}

/// One optional ornament recipe (non-structural cloth/glass/iron/earth).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrnamentRecipe {
    pub role: OrnamentRole,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub material: MaterialKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrnamentRole {
    Banner,
    Window,
    Gate,
    Earth,
    Cornice,
    Merlon,
}

impl OrnamentRole {
    pub fn member_role(self) -> MemberRole {
        match self {
            Self::Banner => MemberRole::Banner,
            Self::Window => MemberRole::Window,
            Self::Gate => MemberRole::Gate,
            Self::Earth => MemberRole::Earth,
            Self::Cornice => MemberRole::Cornice,
            Self::Merlon => MemberRole::Merlon,
        }
    }
}

/// One optional valley earth block (diggable terrain / berm).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EarthRecipe {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// One valley seed (`zogcraft-valley/1`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValleySeed {
    pub schema: String,
    pub seed: u64,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub ground_y: f32,
    pub bridge: BridgeRecipe,
    pub castles: Vec<CastleRecipe>,
    /// Optional diggable valley earth blocks (not part of any castle).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earth: Vec<EarthRecipe>,
}

impl ValleySeed {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != VALLEY_SCHEMA {
            return Err(format!(
                "seed schema must be {VALLEY_SCHEMA}, got {}",
                self.schema
            ));
        }
        for v in self
            .bounds_min
            .iter()
            .chain(self.bounds_max.iter())
            .chain(std::iter::once(&self.ground_y))
        {
            if !v.is_finite() {
                return Err("valley bounds and ground must be finite".into());
            }
        }
        if (0..3).any(|k| self.bounds_min[k] >= self.bounds_max[k]) {
            return Err("bounds_min must be below bounds_max on every axis".into());
        }
        if self.ground_y <= self.bounds_min[1] || self.ground_y >= self.bounds_max[1] {
            return Err("ground_y must lie inside valley bounds".into());
        }
        validate_bridge(&self.bridge, self)?;
        if self.castles.len() != 2 {
            return Err(format!(
                "a valley needs exactly two castles, got {}",
                self.castles.len()
            ));
        }
        if self.castles[0].faction == self.castles[1].faction {
            return Err("castles must have opposite factions".into());
        }
        for castle in &self.castles {
            validate_castle(castle, self)?;
        }
        for block in &self.earth {
            if block.min.iter().chain(block.max.iter()).any(|v| !v.is_finite())
                || (0..3).any(|k| block.min[k] >= block.max[k])
            {
                return Err("earth block bounds are invalid".into());
            }
            if !inside_bounds(block.min, block.max, self) {
                return Err("earth block falls outside valley bounds".into());
            }
        }
        let a = basement(&self.castles[0], self.ground_y);
        let b = basement(&self.castles[1], self.ground_y);
        if aabb_overlap(a, b) {
            return Err("castle footprints overlap".into());
        }
        Ok(())
    }

    pub fn digest(&self) -> String {
        json_digest(self)
    }

    /// Unfold the seed into one deterministic world record.
    pub fn unfold(&self) -> Result<World, String> {
        self.validate()?;
        let mut members: Vec<WorldMember> = Vec::new();
        let mut castles: Vec<CastleSeedData> = Vec::new();
        for recipe in &self.castles {
            let material = recipe.material.section();
            let roof_material = recipe.roof_material.unwrap_or(recipe.material).section();
            let cx = recipe.center[0];
            let cz = recipe.center[1];
            let hx = recipe.half_extent[0];
            let hz = recipe.half_extent[1];
            let x0 = cx - hx;
            let x1 = cx + hx;
            let z0 = cz - hz;
            let z1 = cz + hz;
            let y0 = self.ground_y;
            let y1 = self.ground_y + recipe.wall_height;
            let t = recipe.wall_thickness;
            let owner = Some(recipe.faction);

            let mut push = |min: [f32; 3],
                            max: [f32; 3],
                            role: MemberRole,
                            mat: MaterialSection,
                            structural: bool|
             -> usize {
                let index = members.len();
                members.push(WorldMember {
                    min,
                    max,
                    material: mat,
                    role,
                    owner,
                    structural,
                });
                index
            };
            let wall_n = push([x0, y0, z0], [x1, y1, z0 + t], MemberRole::WallNorth, material, true);
            let wall_s = push([x0, y0, z1 - t], [x1, y1, z1], MemberRole::WallSouth, material, true);
            let wall_w = push([x0, y0, z0 + t], [x0 + t, y1, z1 - t], MemberRole::WallWest, material, true);
            let wall_e = push([x1 - t, y0, z0 + t], [x1, y1, z1 - t], MemberRole::WallEast, material, true);
            let roof = push(
                [
                    x0 - recipe.roof_overhang,
                    y1,
                    z0 - recipe.roof_overhang,
                ],
                [
                    x1 + recipe.roof_overhang,
                    y1 + recipe.roof_thickness,
                    z1 + recipe.roof_overhang,
                ],
                MemberRole::Roof,
                roof_material,
                true,
            );
            let hs = [recipe.hearth_size[0] * 0.5, recipe.hearth_size[1] * 0.5];
            let hearth = push(
                [cx - hs[0], y0, cz - hs[1]],
                [cx + hs[0], y0 + recipe.hearth_height, cz + hs[1]],
                MemberRole::Hearth,
                material,
                true,
            );
            let ls = [recipe.loom_size[0] * 0.5, recipe.loom_size[1] * 0.5];
            let loom = push(
                [cx - ls[0], y0 + recipe.hearth_height, cz - ls[1]],
                [cx + ls[0], y1, cz + ls[1]],
                MemberRole::Loom,
                material,
                true,
            );
            let mut ornaments = Vec::with_capacity(recipe.ornaments.len());
            for ornament in &recipe.ornaments {
                let index = push(
                    ornament.min,
                    ornament.max,
                    ornament.role.member_role(),
                    ornament.material.section(),
                    false,
                );
                ornaments.push(index);
            }
            let flen = (recipe.facing[0] * recipe.facing[0] + recipe.facing[1] * recipe.facing[1])
                .sqrt()
                .max(1.0e-6);
            let facing = [recipe.facing[0] / flen, recipe.facing[1] / flen];
            let reach = if facing[0].abs() > facing[1].abs() {
                hx + t
            } else {
                hz + t
            };
            let spawn = [
                cx + facing[0] * (reach + recipe.spawn_offset),
                y0,
                cz + facing[1] * (reach + recipe.spawn_offset),
            ];
            castles.push(CastleSeedData {
                faction: recipe.faction,
                center: recipe.center,
                half_extent: recipe.half_extent,
                wall_height: recipe.wall_height,
                facing,
                spawn,
                members: CastleMembers {
                    walls: [wall_n, wall_s, wall_w, wall_e],
                    roof,
                    hearth,
                    loom,
                },
                ornaments,
            });
        }
        let bridge_index = members.len();
        members.push(WorldMember {
            min: [
                self.bridge.center[0] - self.bridge.half_extent[0],
                self.bridge.deck_y - self.bridge.thickness,
                self.bridge.center[1] - self.bridge.half_extent[1],
            ],
            max: [
                self.bridge.center[0] + self.bridge.half_extent[0],
                self.bridge.deck_y,
                self.bridge.center[1] + self.bridge.half_extent[1],
            ],
            material: self.bridge.material.section(),
            role: MemberRole::Bridge,
            owner: None,
            structural: true,
        });
        for block in &self.earth {
            members.push(WorldMember {
                min: block.min,
                max: block.max,
                material: MaterialKind::Earth.section(),
                role: MemberRole::Earth,
                owner: None,
                structural: false,
            });
        }
        Ok(World {
            schema: WORLD_SCHEMA.to_string(),
            seed: self.seed,
            bounds_min: self.bounds_min,
            bounds_max: self.bounds_max,
            ground_y: self.ground_y,
            members,
            bridge: bridge_index,
            castles,
        })
    }
}

fn validate_bridge(bridge: &BridgeRecipe, seed: &ValleySeed) -> Result<(), String> {
    for v in bridge
        .center
        .iter()
        .chain(bridge.half_extent.iter())
        .chain([bridge.thickness, bridge.deck_y].iter())
    {
        if !v.is_finite() {
            return Err("bridge recipe values must be finite".into());
        }
    }
    if bridge.half_extent[0] <= 0.0 || bridge.half_extent[1] <= 0.0 || bridge.thickness <= 0.0 {
        return Err("bridge extents and thickness must be positive".into());
    }
    let min = [
        bridge.center[0] - bridge.half_extent[0],
        bridge.deck_y - bridge.thickness,
        bridge.center[1] - bridge.half_extent[1],
    ];
    let max = [
        bridge.center[0] + bridge.half_extent[0],
        bridge.deck_y,
        bridge.center[1] + bridge.half_extent[1],
    ];
    if !inside_bounds(min, max, seed) {
        return Err("bridge falls outside valley bounds".into());
    }
    Ok(())
}

fn validate_castle(castle: &CastleRecipe, seed: &ValleySeed) -> Result<(), String> {
    for v in castle
        .center
        .iter()
        .chain(castle.half_extent.iter())
        .chain(castle.facing.iter())
        .chain(castle.hearth_size.iter())
        .chain(castle.loom_size.iter())
        .chain([
            &castle.wall_height,
            &castle.wall_thickness,
            &castle.roof_thickness,
            &castle.roof_overhang,
            &castle.hearth_height,
            &castle.spawn_offset,
        ])
    {
        if !v.is_finite() {
            return Err(format!("{}: castle recipe values must be finite", castle.faction.as_str()));
        }
    }
    if castle.half_extent[0] <= 0.0
        || castle.half_extent[1] <= 0.0
        || castle.wall_height <= 0.0
        || castle.wall_thickness <= 0.0
        || castle.roof_thickness <= 0.0
        || castle.roof_overhang < 0.0
        || castle.hearth_height <= 0.0
        || castle.spawn_offset <= 0.0
    {
        return Err(format!("{}: castle dimensions must be positive", castle.faction.as_str()));
    }
    let t = castle.wall_thickness;
    if t * 2.0 >= castle.half_extent[0].min(castle.half_extent[1]) * 2.0 {
        return Err(format!("{}: wall thickness leaves no interior", castle.faction.as_str()));
    }
    if (castle.facing[0] * castle.facing[0] + castle.facing[1] * castle.facing[1]).sqrt() < 0.1
    {
        return Err(format!("{}: facing direction is zero", castle.faction.as_str()));
    }
    if castle.hearth_size[0] <= 0.0 || castle.hearth_size[1] <= 0.0 {
        return Err(format!("{}: hearth size must be positive", castle.faction.as_str()));
    }
    if castle.hearth_size[0] > castle.half_extent[0] * 2.0 - 2.0 * t + 1.0e-3
        || castle.hearth_size[1] > castle.half_extent[1] * 2.0 - 2.0 * t + 1.0e-3
    {
        return Err(format!("{}: hearth does not fit the keep interior", castle.faction.as_str()));
    }
    if castle.loom_size[0] <= 0.0 || castle.loom_size[1] <= 0.0 {
        return Err(format!("{}: loom size must be positive", castle.faction.as_str()));
    }
    if castle.loom_size[0] > castle.hearth_size[0] || castle.loom_size[1] > castle.hearth_size[1]
    {
        return Err(format!("{}: loom footprint exceeds the hearth", castle.faction.as_str()));
    }
    if castle.hearth_height >= castle.wall_height {
        return Err(format!("{}: hearth reaches above the walls", castle.faction.as_str()));
    }
    let min = [
        castle.center[0] - castle.half_extent[0] - castle.roof_overhang,
        seed.ground_y,
        castle.center[1] - castle.half_extent[1] - castle.roof_overhang,
    ];
    let max = [
        castle.center[0] + castle.half_extent[0] + castle.roof_overhang,
        seed.ground_y + castle.wall_height + castle.roof_thickness,
        castle.center[1] + castle.half_extent[1] + castle.roof_overhang,
    ];
    if !inside_bounds(min, max, seed) {
        return Err(format!("{}: keep falls outside valley bounds", castle.faction.as_str()));
    }
    let flen = (castle.facing[0] * castle.facing[0] + castle.facing[1] * castle.facing[1]).sqrt();
    let facing = [castle.facing[0] / flen, castle.facing[1] / flen];
    let reach = if facing[0].abs() > facing[1].abs() {
        castle.half_extent[0] + t
    } else {
        castle.half_extent[1] + t
    };
    let spawn = [
        castle.center[0] + facing[0] * (reach + castle.spawn_offset),
        castle.center[1] + facing[1] * (reach + castle.spawn_offset),
    ];
    if spawn[0] < seed.bounds_min[0]
        || spawn[0] > seed.bounds_max[0]
        || spawn[1] < seed.bounds_min[2]
        || spawn[1] > seed.bounds_max[2]
    {
        return Err(format!("{}: spawn point falls outside valley bounds", castle.faction.as_str()));
    }
    for ornament in &castle.ornaments {
        if ornament.min.iter().chain(ornament.max.iter()).any(|v| !v.is_finite())
            || (0..3).any(|k| ornament.min[k] >= ornament.max[k])
        {
            return Err(format!("{}: ornament bounds are invalid", castle.faction.as_str()));
        }
        if !inside_bounds(ornament.min, ornament.max, seed) {
            return Err(format!("{}: ornament falls outside valley bounds", castle.faction.as_str()));
        }
    }
    Ok(())
}

fn basement(castle: &CastleRecipe, ground_y: f32) -> ([f32; 3], [f32; 3]) {
    (
        [
            castle.center[0] - castle.half_extent[0],
            ground_y,
            castle.center[1] - castle.half_extent[1],
        ],
        [
            castle.center[0] + castle.half_extent[0],
            ground_y + castle.wall_height,
            castle.center[1] + castle.half_extent[1],
        ],
    )
}

fn inside_bounds(min: [f32; 3], max: [f32; 3], seed: &ValleySeed) -> bool {
    (0..3).all(|k| min[k] >= seed.bounds_min[k] && max[k] <= seed.bounds_max[k])
}

fn aabb_overlap(a: ([f32; 3], [f32; 3]), b: ([f32; 3], [f32; 3])) -> bool {
    (0..3).all(|k| a.0[k] < b.1[k] && b.0[k] < a.1[k])
}

/// Role of one world member; the engine law never reads this role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRole {
    WallNorth,
    WallSouth,
    WallWest,
    WallEast,
    Roof,
    Hearth,
    Loom,
    Bridge,
    Banner,
    Window,
    Gate,
    Earth,
    Cornice,
    Merlon,
}

fn default_true() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

/// One unfolded solid member in game-world coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldMember {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub material: MaterialSection,
    pub role: MemberRole,
    pub owner: Option<Faction>,
    /// Whether this member carries structural load (ornaments and earth do not).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub structural: bool,
}

impl WorldMember {
    pub fn center(&self) -> [f32; 3] {
        [
            0.5 * (self.min[0] + self.max[0]),
            0.5 * (self.min[1] + self.max[1]),
            0.5 * (self.min[2] + self.max[2]),
        ]
    }

    pub fn half_extent(&self) -> [f32; 3] {
        [
            0.5 * (self.max[0] - self.min[0]),
            0.5 * (self.max[1] - self.min[1]),
            0.5 * (self.max[2] - self.min[2]),
        ]
    }

    pub fn volume(&self) -> f32 {
        let h = self.half_extent();
        8.0 * h[0] * h[1] * h[2]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastleMembers {
    /// North (-z), South (+z), West (-x), East (+x) wall member indices.
    pub walls: [usize; 4],
    pub roof: usize,
    pub hearth: usize,
    pub loom: usize,
}

impl CastleMembers {
    pub fn all(&self) -> [usize; 7] {
        [
            self.walls[0],
            self.walls[1],
            self.walls[2],
            self.walls[3],
            self.roof,
            self.hearth,
            self.loom,
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CastleSeedData {
    pub faction: Faction,
    pub center: [f32; 2],
    pub half_extent: [f32; 2],
    pub wall_height: f32,
    pub facing: [f32; 2],
    pub spawn: [f32; 3],
    pub members: CastleMembers,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ornaments: Vec<usize>,
}

/// Deterministic unfolded valley record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub schema: String,
    pub seed: u64,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub ground_y: f32,
    pub members: Vec<WorldMember>,
    pub bridge: usize,
    pub castles: Vec<CastleSeedData>,
}

impl World {
    pub fn digest(&self) -> String {
        json_digest(self)
    }

    pub fn castle(&self, faction: Faction) -> Option<&CastleSeedData> {
        self.castles.iter().find(|c| c.faction == faction)
    }

    pub fn member(&self, index: usize) -> Option<&WorldMember> {
        self.members.get(index)
    }

    /// Map structural world members into the engine structural-member law.
    pub fn structural_members(&self) -> Vec<rheo_dzog::structure_field::StructuralMember> {
        self.members
            .iter()
            .enumerate()
            .filter(|(_, m)| m.structural)
            .map(|(source_index, m)| rheo_dzog::structure_field::StructuralMember {
                min: m.min,
                max: m.max,
                material: m.material,
                source_index,
            })
            .collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn two_keeps_seed() -> ValleySeed {
        ValleySeed {
            schema: VALLEY_SCHEMA.to_string(),
            seed: 1,
            bounds_min: [-24.0, -1.0, -24.0],
            bounds_max: [24.0, 12.0, 24.0],
            ground_y: 0.0,
            bridge: BridgeRecipe {
                center: [0.0, 0.0],
                half_extent: [1.5, 3.0],
                thickness: 0.4,
                deck_y: 0.0,
                material: MaterialKind::Timber,
            },
            earth: Vec::new(),
            castles: vec![
                CastleRecipe {
                    faction: Faction::Amber,
                    center: [-14.0, 0.0],
                    half_extent: [3.0, 3.0],
                    wall_height: 4.0,
                    wall_thickness: 0.5,
                    roof_thickness: 0.35,
                    roof_overhang: 0.3,
                    material: MaterialKind::Stone,
                    roof_material: None,
                    ornaments: Vec::new(),
                    facing: [1.0, 0.0],
                    hearth_size: [2.5, 2.5],
                    hearth_height: 0.9,
                    loom_size: [1.5, 1.5],
                    spawn_offset: 2.0,
                },
                CastleRecipe {
                    faction: Faction::Cobalt,
                    center: [14.0, 0.0],
                    half_extent: [3.0, 3.0],
                    wall_height: 4.0,
                    wall_thickness: 0.5,
                    roof_thickness: 0.35,
                    roof_overhang: 0.3,
                    material: MaterialKind::Brick,
                    roof_material: None,
                    ornaments: Vec::new(),
                    facing: [-1.0, 0.0],
                    hearth_size: [2.5, 2.5],
                    hearth_height: 0.9,
                    loom_size: [1.5, 1.5],
                    spawn_offset: 2.0,
                },
            ],
        }
    }

    #[test]
    fn seed_roundtrip_and_digest_are_deterministic() {
        let seed = two_keeps_seed();
        seed.validate().unwrap();
        let json = serde_json::to_string(&seed).unwrap();
        let again: ValleySeed = serde_json::from_str(&json).unwrap();
        assert_eq!(seed, again);
        assert_eq!(seed.digest(), again.digest());
        let world_a = seed.unfold().unwrap();
        let world_b = seed.unfold().unwrap();
        assert_eq!(world_a, world_b);
        assert_eq!(world_a.digest(), world_b.digest());
    }

    #[test]
    fn changing_one_recipe_relation_changes_digest() {
        let a = two_keeps_seed();
        let mut b = a.clone();
        b.castles[0].wall_height += 0.25;
        assert_ne!(a.digest(), b.digest());
        assert_ne!(a.unfold().unwrap().digest(), b.unfold().unwrap().digest());
    }

    #[test]
    fn validation_rejects_bad_seeds() {
        let mut seed = two_keeps_seed();
        seed.castles[0].center[0] = f32::NAN;
        assert!(seed.validate().is_err());

        let mut seed = two_keeps_seed();
        seed.castles[1].faction = Faction::Amber;
        assert!(seed.validate().is_err());

        let mut seed = two_keeps_seed();
        seed.castles[0].center = [15.0, 0.0];
        assert!(seed.validate().is_err());
    }

    #[test]
    fn unfold_builds_two_keep_components_and_member_roles() {
        let world = two_keeps_seed().unfold().unwrap();
        assert_eq!(world.members.len(), 15);
        assert_eq!(world.castles.len(), 2);
        assert_eq!(world.castles[0].members.all().len(), 7);
        let members = world.structural_members();
        let field = rheo_dzog::structure_field::StructureField::from_members(&members);
        let states = field.evaluate(&[]);
        assert_eq!(states.len(), 2, "two keeps are discovered as components");
        for state in &states {
            assert!(state.anchor_ratio > 0.99);
            assert!(state.support_ratio > 0.99);
            assert!(!state.compromised);
        }
    }
}
