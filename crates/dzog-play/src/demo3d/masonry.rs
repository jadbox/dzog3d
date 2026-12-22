//! Implicate-order masonry fracture bay for `demo3d` showcase mode.
//!
//! No rigid-body engine, no constraint solver, no brick-brick broadphase:
//! - One expanding scalar fracture wave `Φ(p, t)` sweeps outward from the
//!   cannonball impact along mortar-anisotropic running-bond courses.
//! - Each real 3D rectangular brick holon reads that wave and unfolds from
//!   `Bound` into `Free` with momentum transfer from the shot + `∇Φ`, and
//!   angular velocity from the PGA bivector torque `r × v̂`.
//! - A brief amber active-information glow rides the wave front via
//!   `tri.albedo.w` (emission), rendered by the exact same BVH/raytracer.
//! - Free bricks resolve analytically against the single room floor `y = 0`
//!   with bounce, friction, and broad-face flattening, settling cleanly.

use rheo_dzog::material::{MaterialForm, MaterialSection};
use rheo_dzog::residual::{ResidualStore, RubbleRecord};
use rheo_dzog_render::field_scene::{
    DynamicPiece, FractureLawGpu, GpuFractureSection, ShardTemplateGpu, WaveSeedGpu,
};
use rheo_dzog_render::room::{
    ObservedTriangle, Panel, PanelKind, Portal, PortalAxis, MAX_SCATTER_PUFFS, ScatterPuff,
};

use super::unfold::UnfoldHandle;

/// Exact match to `room.wgsl`'s `BRICK_PITCH = 0.44` running-bond courses.
pub const BRICK_W: f32 = 0.44;
pub const BRICK_H: f32 = 0.22;
pub const BRICK_D: f32 = 0.22;
/// Zero mortar gap on rest-anchored bricks: `room.wgsl`'s `brick_color()`
/// draws the exact mortar joints so intact bricks vanish seamlessly into the wall.
const MORTAR_GAP_X: f32 = 0.0;
const MORTAR_GAP_Y: f32 = 0.0;

/// Active dynamic debris ring bound (Free + Settled bricks). Above it settled
/// bricks re-enfold immediately into bounded static memory.
pub const MAX_ACTIVE_DEBRIS: usize = 256;
/// Bounded residual rubble records kept for later re-unfolding.
pub const MAX_RESIDUAL_RUBBLE: usize = 384;

/// Legacy bay constants kept for regression assertions of the retired pre-cut bay.
#[allow(dead_code)]
pub const BAY_MIN_X: f32 = -7.92;
#[allow(dead_code)]
pub const BAY_MAX_X: f32 = -4.52;
#[allow(dead_code)]
pub const BAY_MIN_Y: f32 = 0.0;
#[allow(dead_code)]
pub const BAY_MAX_Y: f32 = 3.52; // 16 exact courses
#[allow(dead_code)]
pub const BAY_CENTER_Z: f32 = 20.07;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrickState {
    Bound,
    Free,
    Settled,
}

/// Wall orientation: `Z` spans `(x, y)` at fixed `z`; `X` spans `(z, y)` at
/// fixed `x`. `u` is the horizontal world coordinate on the wall face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallPlane {
    Z,
    X,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallStyle {
    /// Interior dividing brick wall (`PanelKind::Brick`).
    Brick,
    /// Room shell vertical face rendered by `level.rs` with brick pattern.
    ShellBrick,
    /// Plain plaster / stucco wall (`PanelKind::Plain`, side-room & east building).
    Plain,
    /// Corrugated galvanized sheet-metal barrier; ductile dent + curled petals.
    Metal,
    /// Solid architectural glass pane; radial angular wedges + caustic flash.
    Glass,
    /// Weathered dark slate / timber roof slab (structural collapse debris).
    Roof,
}

/// Floor height under a world `(x, z)` point: `0.0` inside the starting hall,
/// smooth terrain heightfield outside on the terrace.
#[inline]
pub fn floor_for_pos(x: f32, z: f32) -> f32 {
    use super::scene::{ROOM_MAX, ROOM_MIN, outdoor_height_at};
    if x >= ROOM_MIN[0] && x <= ROOM_MAX[0] && z >= ROOM_MIN[2] && z <= ROOM_MAX[2] {
        0.0
    } else {
        outdoor_height_at(x, z)
    }
}

/// Canonical material record for every carvable wall style. Static panels,
/// settled rubble, synthetic slots, and cleavage laws all project from this.
pub fn wall_section(style: WallStyle) -> MaterialSection {
    match style {
        WallStyle::Brick => Panel::new(
            [0.0; 3],
            [0.0; 3],
            PanelKind::Brick,
            [0.42, 0.24, 0.16],
            [0.42, 0.24, 0.16],
            0.0,
        )
        .material,
        WallStyle::ShellBrick => {
            let mut shell = Panel::new(
                [0.0; 3],
                [0.0; 3],
                PanelKind::Plain,
                [0.30, 0.30, 0.30],
                [0.30, 0.30, 0.30],
                0.0,
            )
            .material;
            shell.pattern = 3;
            shell
        }
        WallStyle::Plain => {
            // Opt-in exterior mineral stucco (`form.depth > 0.0`) so fixture
            // `PanelKind::Plain` (`form.depth == 0.0`) remains bit-identical.
            let mut section = Panel::new(
                [0.0; 3],
                [0.0; 3],
                PanelKind::Plain,
                [0.44, 0.41, 0.36],
                [0.28, 0.25, 0.21],
                0.0,
            )
            .material;
            section.form = MaterialForm {
                kind: MaterialForm::NONE,
                depth: 0.35,
                scale: 3.0,
                anisotropy: 0.1,
            };
            section
        }
        WallStyle::Metal => MaterialSection {
            albedo: [0.36, 0.44, 0.54],
            accent: [0.12, 0.16, 0.22],
            pattern: 6,
            metallic: 0.92,
            roughness: 0.16,
            form: MaterialForm {
                kind: MaterialForm::CORRUGATED,
                depth: 0.78,
                scale: 0.20,
                anisotropy: 0.55,
            },
            density: 7800.0,
            stiffness: 200.0e9,
            damping: 0.2,
            cohesion: 2.0e8,
            restitution: 0.15,
            friction: 0.4,
            ..Default::default()
        },
        WallStyle::Glass => MaterialSection {
            albedo: [0.80, 0.93, 0.95],
            accent: [0.55, 0.76, 0.80],
            pattern: 6,
            transmission: 0.90,
            ior: 1.52,
            dispersion: 0.018,
            absorption: [1.2, 0.28, 0.20],
            optical_density: 0.65,
            roughness: 0.012,
            metallic: 0.0,
            density: 2500.0,
            stiffness: 70.0e9,
            damping: 0.05,
            cohesion: 1.0e6,
            restitution: 0.05,
            friction: 0.1,
            ..Default::default()
        },
        WallStyle::Roof => {
            let mut section = Panel::new(
                [0.0; 3],
                [0.0; 3],
                PanelKind::Plain,
                [0.14, 0.12, 0.10],
                [0.07, 0.06, 0.05],
                0.0,
            )
            .material;
            // Use WOOD form so top/fresh-cut roof faces shade as dark weathered
            // timber/slate instead of bright gypsum chalk.
            section.form = MaterialForm {
                kind: MaterialForm::WOOD,
                depth: 0.45,
                scale: 2.2,
                anisotropy: 0.5,
            };
            section
        }
    }
}

/// One carvable static wall face in the level. A local `CarvedRegion` is
/// unfolded lazily on impact; no bay is pre-cut in advance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallSpec {
    pub plane: WallPlane,
    /// Front (visible) face coordinate along the wall normal axis.
    pub front: f32,
    /// Extrusion direction (+1 or -1) from the front face into wall thickness.
    pub inward: f32,
    pub depth: f32,
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
    pub style: WallStyle,
    /// Cut room-shell portals for this face (shell walls only, not outbuildings).
    pub portal_cut: bool,
}

impl WallSpec {
    pub fn back(&self) -> f32 {
        self.front + self.inward * self.depth
    }
    pub fn plane_min(&self) -> f32 {
        self.front.min(self.back())
    }
    pub fn plane_max(&self) -> f32 {
        self.front.max(self.back())
    }
    pub fn center_plane(&self) -> f32 {
        0.5 * (self.front + self.back())
    }
    pub fn center_of(&self, u: f32, v: f32) -> [f32; 3] {
        match self.plane {
            WallPlane::Z => [u, v, self.center_plane()],
            WallPlane::X => [self.center_plane(), v, u],
        }
    }
    pub fn half_of(&self, hu: f32, hv: f32) -> [f32; 3] {
        match self.plane {
            WallPlane::Z => [hu, hv, self.depth * 0.5],
            WallPlane::X => [self.depth * 0.5, hv, hu],
        }
    }
}

/// A lazily unfolded local wall patch (only the impacted sub-region).
#[derive(Clone, Debug)]
pub struct CarvedRegion {
    pub spec: WallSpec,
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
}

/// Per-style synthetic material slots matching static wall records exactly so
/// rest-anchored bricks render with **0 px** seam against intact walls.
#[derive(Clone, Copy, Default)]
pub struct MasonryMaterials {
    pub brick: Option<usize>,
    pub shell: Option<usize>,
    pub plain: Option<usize>,
    pub metal: Option<usize>,
    pub glass: Option<usize>,
    pub roof: Option<usize>,
}

/// Per-style cleavage laws projected from the wall `MaterialSection`s. The
/// CPU lifecycle and GPU shader read the same `FractureLawGpu` fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CleavageLaws {
    pub brick: FractureLawGpu,
    pub shell: FractureLawGpu,
    pub plain: FractureLawGpu,
    pub metal: FractureLawGpu,
    pub glass: FractureLawGpu,
    pub roof: FractureLawGpu,
    pub dust_brick: [f32; 3],
    pub dust_shell: [f32; 3],
    pub dust_plain: [f32; 3],
    pub dust_metal: [f32; 3],
    pub dust_glass: [f32; 3],
    pub dust_roof: [f32; 3],
}

impl CleavageLaws {
    pub fn for_style(&self, style: WallStyle) -> FractureLawGpu {
        match style {
            WallStyle::Brick => self.brick,
            WallStyle::ShellBrick => self.shell,
            WallStyle::Plain => self.plain,
            WallStyle::Metal => self.metal,
            WallStyle::Glass => self.glass,
            WallStyle::Roof => self.roof,
        }
    }

    pub fn dust_for_style(&self, style: WallStyle) -> [f32; 3] {
        match style {
            WallStyle::Brick => self.dust_brick,
            WallStyle::ShellBrick => self.dust_shell,
            WallStyle::Plain => self.dust_plain,
            WallStyle::Metal => self.dust_metal,
            WallStyle::Glass => self.dust_glass,
            WallStyle::Roof => self.dust_roof,
        }
    }
}

impl Default for CleavageLaws {
    fn default() -> Self {
        Self {
            brick: FractureLawGpu::default(),
            shell: FractureLawGpu::default(),
            plain: FractureLawGpu::default(),
            metal: FractureLawGpu::default(),
            glass: FractureLawGpu::default(),
            roof: FractureLawGpu::default(),
            dust_brick: [0.62, 0.46, 0.36],
            dust_shell: [0.62, 0.46, 0.36],
            dust_plain: [0.78, 0.75, 0.69],
            dust_metal: [0.50, 0.52, 0.56],
            dust_glass: [0.80, 0.89, 0.90],
            dust_roof: [0.34, 0.32, 0.30],
        }
    }
}

/// All carvable static wall faces of `demo3d`. No hard-coded bay: any impact
/// on any of these faces lazily carves a local region around the hit.
pub fn carvable_walls() -> Vec<WallSpec> {
    use super::scene::{
        OUTDOOR_PORTAL_MAX, OUTDOOR_PORTAL_MIN, PORTAL_MAX, PORTAL_MIN, ROOM_MAX, ROOM_MIN,
        SIDE_DOOR_MAX, SIDE_DOOR_MIN,
    };
    let mut walls = vec![
        // 1. Dividing brick wall at z = 19.96 facing the main gallery (-z).
        WallSpec {
            plane: WallPlane::Z,
            front: 19.96,
            inward: 1.0,
            depth: BRICK_D,
            u0: ROOM_MIN[0],
            u1: PORTAL_MIN[0],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::Brick,
            portal_cut: false,
        },
        WallSpec {
            plane: WallPlane::Z,
            front: 19.96,
            inward: 1.0,
            depth: BRICK_D,
            u0: PORTAL_MIN[0],
            u1: PORTAL_MAX[0],
            v0: PORTAL_MAX[1],
            v1: ROOM_MAX[1],
            style: WallStyle::Brick,
            portal_cut: false,
        },
        WallSpec {
            plane: WallPlane::Z,
            front: 19.96,
            inward: 1.0,
            depth: BRICK_D,
            u0: PORTAL_MAX[0],
            u1: ROOM_MAX[0],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::Brick,
            portal_cut: false,
        },
        // 2. Side-room far plain stone wall at z = 23.9..24.0.
        WallSpec {
            plane: WallPlane::Z,
            front: 23.9,
            inward: 1.0,
            depth: 0.10,
            u0: ROOM_MIN[0],
            u1: OUTDOOR_PORTAL_MIN[0],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::Plain,
            portal_cut: true,
        },
        WallSpec {
            plane: WallPlane::Z,
            front: 23.9,
            inward: 1.0,
            depth: 0.10,
            u0: OUTDOOR_PORTAL_MIN[0],
            u1: OUTDOOR_PORTAL_MAX[0],
            v0: OUTDOOR_PORTAL_MAX[1],
            v1: ROOM_MAX[1],
            style: WallStyle::Plain,
            portal_cut: true,
        },
        WallSpec {
            plane: WallPlane::Z,
            front: 23.9,
            inward: 1.0,
            depth: 0.10,
            u0: OUTDOOR_PORTAL_MAX[0],
            u1: ROOM_MAX[0],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::Plain,
            portal_cut: true,
        },
        // 3. Room shell vertical walls rendered by `level.rs` (`pattern = 3`).
        WallSpec {
            plane: WallPlane::X,
            front: ROOM_MIN[0],
            inward: 1.0,
            depth: BRICK_D,
            u0: ROOM_MIN[2],
            u1: ROOM_MAX[2],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::ShellBrick,
            portal_cut: true,
        },
        WallSpec {
            plane: WallPlane::X,
            front: ROOM_MAX[0],
            inward: -1.0,
            depth: BRICK_D,
            u0: ROOM_MIN[2],
            u1: SIDE_DOOR_MIN[2],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::ShellBrick,
            portal_cut: true,
        },
        WallSpec {
            plane: WallPlane::X,
            front: ROOM_MAX[0],
            inward: -1.0,
            depth: BRICK_D,
            u0: SIDE_DOOR_MAX[2],
            u1: ROOM_MAX[2],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::ShellBrick,
            portal_cut: true,
        },
        WallSpec {
            plane: WallPlane::Z,
            front: ROOM_MIN[2],
            inward: 1.0,
            depth: BRICK_D,
            u0: ROOM_MIN[0],
            u1: ROOM_MAX[0],
            v0: ROOM_MIN[1],
            v1: ROOM_MAX[1],
            style: WallStyle::ShellBrick,
            portal_cut: true,
        },
    ];
    walls.extend(super::outbuildings::wall_specs());
    walls.extend(super::targets::wall_specs());
    walls
}

/// Find the carvable wall face nearest to a projectile impact position.
pub fn find_wall(pos: [f32; 3], pad: f32) -> Option<(WallSpec, f32, f32)> {
    let mut best: Option<(f32, WallSpec, f32, f32)> = None;
    for spec in carvable_walls() {
        let (u, v, along) = match spec.plane {
            WallPlane::Z => (pos[0], pos[1], pos[2]),
            WallPlane::X => (pos[2], pos[1], pos[0]),
        };
        if u < spec.u0 - pad || u > spec.u1 + pad || v < spec.v0 - pad || v > spec.v1 + pad {
            continue;
        }
        if along < spec.plane_min() - pad || along > spec.plane_max() + pad {
            continue;
        }
        let dist = (along - spec.front).abs();
        if best.as_ref().is_none_or(|(bd, ..)| dist < *bd) {
            best = Some((
                dist,
                spec,
                u.clamp(spec.u0, spec.u1),
                v.clamp(spec.v0, spec.v1),
            ));
        }
    }
    best.map(|(_, spec, u, v)| (spec, u, v))
}

#[derive(Clone, Copy, Debug)]
struct BrickHolon {
    center: [f32; 3],
    /// Original rest-space center so `room.wgsl` (`corner0.w == 2.0`) anchors
    /// procedural `brick_color()` to the brick as it flies and tumbles.
    rest_center: [f32; 3],
    half: [f32; 3],
    plane: WallPlane,
    style: WallStyle,
    wave_index: u32,
    /// Cleavage law shared with the GPU shader for this brick.
    law: FractureLawGpu,
    /// Lattice cell in its region (running-bond grid).
    grid_col: i32,
    grid_row: i32,
    /// Bottom course of its carved patch: the floor/ledge structural anchor.
    anchor: bool,
    /// Scheduled by the support flood-fill (not the impact wave).
    cascade_scheduled: bool,
    /// Clock time the collapse released this brick (0 = wave-driven).
    cascade_at: f32,
    /// Clock time a kicked settled-rubble brick re-unfolded (0 = not kicked).
    kick_at: f32,
    /// Unit quaternion `[x, y, z, w]`.
    quat: [f32; 4],
    vel: [f32; 3],
    omega: [f32; 3],
    albedo: [f32; 3],
    state: BrickState,
    /// Arrival delay (s) from the active fracture wave, or `f32::INFINITY`.
    trigger_time: f32,
    /// Time elapsed since release (drives active-info wave-front emission).
    age: f32,
    /// Pending impact impulse applied when the wave unlocks this brick.
    pending_vel: [f32; 3],
    pending_omega: [f32; 3],
    /// Core bricks cleave into 2-3 chipped half-bricks on release.
    cleave_on_release: bool,
    /// Shared rubble support height at this shard's landing footprint (one
    /// contact field; set before release so the closed-form landing rests on
    /// already-settled neighbours instead of clipping through them).
    contact_y: f32,
    slope_x: f32,
    slope_z: f32,
    contact_assigned: bool,
    emission: f32,
    seed: u32,
}

#[derive(Clone, Copy, Debug)]
struct DustCloud {
    pos: [f32; 3],
    vel: [f32; 3],
    radius0: f32,
    growth: f32,
    density0: f32,
    age: f32,
    life: f32,
    color: [f32; 3],
    seed: u32,
}

/// Geometry/appearance template referenced by compact `RubbleRecord`s.
/// Carries the exact GPU fracture binding `(wave_index, cascade_at, kick_at)`
/// so a re-enfolded shard stays visually **bit-identical** to its unfolded
/// GPU representation — zero `Panel` morph, zero position/color/shape snap.
#[derive(Clone, Copy, Debug)]
struct RubbleTemplate {
    half: [f32; 3],
    style: WallStyle,
    law: FractureLawGpu,
    plane: WallPlane,
    grid_col: i32,
    grid_row: i32,
    seed: u32,
    albedo: [f32; 3],
    wave_index: u32,
    cascade_at: f32,
    kick_at: f32,
    contact_y: f32,
    slope_x: f32,
    slope_z: f32,
}

fn template_visual_half(template: &RubbleTemplate) -> [f32; 3] {
    let s = template.law.shape;
    match template.plane {
        WallPlane::Z => [
            template.half[0] * s[0],
            template.half[1] * s[1],
            template.half[2] * s[2],
        ],
        WallPlane::X => [
            template.half[0] * s[2],
            template.half[1] * s[1],
            template.half[2] * s[0],
        ],
    }
}

fn residual_aabb(record: &RubbleRecord, template: &RubbleTemplate) -> ([f32; 3], [f32; 3]) {
    let [x, y, z, qx, qy, qz, qw] = record.pose;
    let basis = quat_basis([qx, qy, qz, qw]);
    let h = template_visual_half(template);
    let ext = [
        basis[0][0].abs() * h[0]
            + basis[1][0].abs() * h[1]
            + basis[2][0].abs() * h[2],
        basis[0][1].abs() * h[0]
            + basis[1][1].abs() * h[1]
            + basis[2][1].abs() * h[2],
        basis[0][2].abs() * h[0]
            + basis[1][2].abs() * h[1]
            + basis[2][2].abs() * h[2],
    ];
    ([x - ext[0], y - ext[1], z - ext[2]], [x + ext[0], y + ext[1], z + ext[2]])
}

#[derive(Clone, Copy, Debug)]
struct FractureWave {
    origin: [f32; 3],
    plane: WallPlane,
    center_plane: f32,
    age: f32,
    speed: f32,
}

/// Real 3D running-bond brick bay driven by a single expanding fracture wave.
pub struct MasonryBay {
    pub lifecycle: UnfoldHandle,
    pub regions: Vec<CarvedRegion>,
    laws: CleavageLaws,
    clock: f32,
    gpu_generation: u64,
    /// Bounded rubble-velocity wave seeds, one per impact.
    wave_seeds: Vec<WaveSeedGpu>,
    bricks: Vec<BrickHolon>,
    waves: Vec<FractureWave>,
    dust: Vec<DustCloud>,
    last_cascade_clock: f32,
    /// Latched clock time once all waves/bricks settle so idle GPU fracture
    /// skips compute dispatches while keeping exact frozen shards resident.
    settled_clock: f32,
    residuals: ResidualStore,
    rubble_templates: Vec<RubbleTemplate>,
    settled_panels: Vec<Panel>,
    /// Static foundation/plinth plates stamped into the shared rubble contact
    /// field (`[x0, z0]`, `[x1, z1]`, top y).
    support_plates: Vec<([f32; 2], [f32; 2], f32)>,
    static_generation: u64,
    cleaved_events: usize,
    generation: u64,
    dirty: bool,
    hits: u32,
}

/// Shared rubble contact support grid (one height field over the play area).
/// Debris lands on this field and raises it; overlapping shards stack instead
/// of clipping through each other. No per-object collision registry.
const SUPPORT_CELL: f32 = 0.15;
const SUPPORT_MIN: [f32; 2] = [-16.0, 0.0];
const SUPPORT_NX: usize = 240;
const SUPPORT_NZ: usize = 280;

struct SupportGrid {
    heights: Vec<f32>,
}

impl SupportGrid {
    fn cell_range(x: f32, z: f32, ex: f32, ez: f32) -> (usize, usize, usize, usize) {
        let x0 = (((x - ex - SUPPORT_MIN[0]) / SUPPORT_CELL).floor() as i32).clamp(0, SUPPORT_NX as i32 - 1) as usize;
        let x1 = (((x + ex - SUPPORT_MIN[0]) / SUPPORT_CELL).floor() as i32).clamp(0, SUPPORT_NX as i32 - 1) as usize;
        let z0 = (((z - ez - SUPPORT_MIN[1]) / SUPPORT_CELL).floor() as i32).clamp(0, SUPPORT_NZ as i32 - 1) as usize;
        let z1 = (((z + ez - SUPPORT_MIN[1]) / SUPPORT_CELL).floor() as i32).clamp(0, SUPPORT_NZ as i32 - 1) as usize;
        (x0.min(x1), x0.max(x1), z0.min(z1), z0.max(z1))
    }

    fn query(&self, x: f32, z: f32, ex: f32, ez: f32) -> f32 {
        let (x0, x1, z0, z1) = Self::cell_range(x, z, ex, ez);
        let mut h = f32::NEG_INFINITY;
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                h = h.max(self.heights[iz * SUPPORT_NX + ix]);
            }
        }
        h
    }

    /// Least-squares plane fit `(base_y, slope_x, slope_z)` across the shared
    /// rubble support field under footprint `(x ± ex, z ± ez)`. Tilted rubble
    /// mounds produce real slopes so fallen slabs rest flush instead of
    /// hovering horizontally off one high corner.
    fn fit_plane(&self, x: f32, z: f32, ex: f32, ez: f32) -> (f32, f32, f32) {
        let (x0, x1, z0, z1) = Self::cell_range(x, z, ex, ez);
        let mut count = 0.0f64;
        let mut sum_h = 0.0f64;
        let mut sum_x = 0.0f64;
        let mut sum_z = 0.0f64;
        let mut h_max = f32::NEG_INFINITY;
        for iz in z0..=z1 {
            let cz = SUPPORT_MIN[1] + (iz as f32 + 0.5) * SUPPORT_CELL - z;
            for ix in x0..=x1 {
                let cx = SUPPORT_MIN[0] + (ix as f32 + 0.5) * SUPPORT_CELL - x;
                let h = self.heights[iz * SUPPORT_NX + ix];
                h_max = h_max.max(h);
                count += 1.0;
                sum_h += h as f64;
                sum_x += cx as f64;
                sum_z += cz as f64;
            }
        }
        if count < 1.0 {
            return (0.0, 0.0, 0.0);
        }
        let mean_h = sum_h / count;
        let mean_x = sum_x / count;
        let mean_z = sum_z / count;
        let mut sxx = 0.0f64;
        let mut szz = 0.0f64;
        let mut sxz = 0.0f64;
        let mut sxh = 0.0f64;
        let mut szh = 0.0f64;
        for iz in z0..=z1 {
            let dz = (SUPPORT_MIN[1] + (iz as f32 + 0.5) * SUPPORT_CELL - z) as f64 - mean_z;
            for ix in x0..=x1 {
                let dx = (SUPPORT_MIN[0] + (ix as f32 + 0.5) * SUPPORT_CELL - x) as f64 - mean_x;
                let dh = self.heights[iz * SUPPORT_NX + ix] as f64 - mean_h;
                sxx += dx * dx;
                szz += dz * dz;
                sxz += dx * dz;
                sxh += dx * dh;
                szh += dz * dh;
            }
        }
        // Small ridge damping keeps tiny 1-cell footprints flat without NaN.
        let reg = 0.04;
        let a = sxx + reg;
        let d = szz + reg;
        let det = a * d - sxz * sxz;
        let (sx, sz) = if det.abs() > 1.0e-6 {
            (
                ((d * sxh - sxz * szh) / det) as f32,
                ((a * szh - sxz * sxh) / det) as f32,
            )
        } else {
            (0.0, 0.0)
        };
        let sx = sx.clamp(-0.75, 0.75);
        let sz = sz.clamp(-0.75, 0.75);
        let h_center = (mean_h as f32 - sx * mean_x as f32 - sz * mean_z as f32)
            .min(h_max);
        // Gentle blend toward upper support capped at +0.08 m so broad slabs
        // seat across the mound without floating on one spike.
        let lift = (h_max - h_center).clamp(0.0, 0.08) * 0.45;
        (h_center + lift, sx, sz)
    }

    /// Stamp the actual top surface elevation of a rotated box into the shared
    /// rubble support field (vertical ray vs. oriented box slab test per cell),
    /// so tilted debris writes a real ramp instead of a flat pancake ceiling.
    fn stamp_oriented(&mut self, pos: [f32; 3], quat: [f32; 4], vh: [f32; 3]) {
        let (ex, ey, ez) = pose_extents(quat, vh);
        let (x0, x1, z0, z1) = Self::cell_range(pos[0], pos[2], ex, ez);
        let b = quat_basis(quat);
        // Inverse-rotated `+Y` direction in box local coordinates.
        let dy = [b[0][1], b[1][1], b[2][1]];
        for iz in z0..=z1 {
            let cz = SUPPORT_MIN[1] + (iz as f32 + 0.5) * SUPPORT_CELL - pos[2];
            for ix in x0..=x1 {
                let cx = SUPPORT_MIN[0] + (ix as f32 + 0.5) * SUPPORT_CELL - pos[0];
                let o = [
                    b[0][0] * cx + b[0][2] * cz,
                    b[1][0] * cx + b[1][2] * cz,
                    b[2][0] * cx + b[2][2] * cz,
                ];
                let mut tmin = -ey - 0.02;
                let mut tmax = ey + 0.02;
                let mut hit = true;
                for axis in 0..3 {
                    if dy[axis].abs() < 1.0e-5 {
                        if o[axis].abs() > vh[axis] {
                            hit = false;
                            break;
                        }
                    } else {
                        let inv = 1.0 / dy[axis];
                        let mut t0 = (-vh[axis] - o[axis]) * inv;
                        let mut t1 = (vh[axis] - o[axis]) * inv;
                        if t0 > t1 {
                            std::mem::swap(&mut t0, &mut t1);
                        }
                        tmin = tmin.max(t0);
                        tmax = tmax.min(t1);
                        if tmax < tmin {
                            hit = false;
                            break;
                        }
                    }
                }
                if hit {
                    let top = pos[1] + tmax;
                    let slot = &mut self.heights[iz * SUPPORT_NX + ix];
                    *slot = slot.max(top);
                }
            }
        }
    }
}

fn pose_extents(quat: [f32; 4], half: [f32; 3]) -> (f32, f32, f32) {
    let b = quat_basis(quat);
    let ex = (b[0][0] * half[0]).abs() + (b[1][0] * half[1]).abs() + (b[2][0] * half[2]).abs();
    let ey = (b[0][1] * half[0]).abs() + (b[1][1] * half[1]).abs() + (b[2][1] * half[2]).abs();
    let ez = (b[0][2] * half[0]).abs() + (b[1][2] * half[1]).abs() + (b[2][2] * half[2]).abs();
    (ex, ey, ez)
}

fn flat_half_height(half: [f32; 3]) -> f32 {
    let thin_x = half[0] < half[2] && half[0] < half[1] * 0.5;
    let thin_z = !thin_x && half[2] < half[1] * 0.5;
    if thin_x || thin_z {
        half[0].min(half[2])
    } else {
        half[1]
    }
}

fn visual_half(plane: WallPlane, half: [f32; 3], law: FractureLawGpu) -> [f32; 3] {
    let s = law.shape;
    match plane {
        WallPlane::Z => [half[0] * s[0], half[1] * s[1], half[2] * s[2]],
        WallPlane::X => [half[0] * s[2], half[1] * s[1], half[2] * s[0]],
    }
}

fn push_circle_out_aabb_xz(
    mut xz: [f32; 2],
    radius: f32,
    bmin: [f32; 2],
    bmax: [f32; 2],
) -> [f32; 2] {
    let cx = xz[0].clamp(bmin[0], bmax[0]);
    let cz = xz[1].clamp(bmin[1], bmax[1]);
    let dx = xz[0] - cx;
    let dz = xz[1] - cz;
    let d2 = dx * dx + dz * dz;
    if d2 >= radius * radius {
        return xz;
    }
    if d2 > 1.0e-8 {
        let d = d2.sqrt();
        let push = radius - d;
        xz[0] += (dx / d) * push;
        xz[1] += (dz / d) * push;
    } else {
        // Inside the box: push out through the nearest face.
        let left = (xz[0] - bmin[0]).abs();
        let right = (bmax[0] - xz[0]).abs();
        let back = (xz[1] - bmin[1]).abs();
        let front = (bmax[1] - xz[1]).abs();
        let m = left.min(right).min(back).min(front);
        if m == left {
            xz[0] = bmin[0] - radius;
        } else if m == right {
            xz[0] = bmax[0] + radius;
        } else if m == back {
            xz[1] = bmin[1] - radius;
        } else {
            xz[1] = bmax[1] + radius;
        }
    }
    xz
}

/// Pack wall plane bit and signed local rubble slope `(is_x, sx, sz)` into
/// one `f32` matching `fracture_wave.wgsl::unpack_plane_slope()`. Flat Z stays
/// exact `0.0`; non-zero values set tag bit 30 so no subnormals are ever emitted.
fn pack_plane_slope(plane: WallPlane, slope_x: f32, slope_z: f32) -> f32 {
    let is_x = matches!(plane, WallPlane::X);
    let qx = (slope_x.clamp(-1.0, 1.0) * 2047.0).round() as i32;
    let qz = (slope_z.clamp(-1.0, 1.0) * 2047.0).round() as i32;
    if !is_x && qx == 0 && qz == 0 {
        return 0.0;
    }
    let bits = 0x4000_0000u32
        | u32::from(is_x)
        | (((qx & 0x0fff) as u32) << 1)
        | (((qz & 0x0fff) as u32) << 13);
    f32::from_bits(bits)
}

fn quat_axis_angle(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if len < 1.0e-6 || angle.abs() < 1.0e-6 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let s = (angle * 0.5).sin() / len;
    [axis[0] * s, axis[1] * s, axis[2] * s, (angle * 0.5).cos()]
}

fn rest_pose_quat(
    half: [f32; 3],
    seed_bits: u32,
    slope_x: f32,
    slope_z: f32,
    tumble_axis: [f32; 3],
    is_collapse: bool,
) -> [f32; 4] {
    let thin_x = half[0] < half[2] && half[0] < half[1] * 0.5;
    let thin_z = !thin_x && half[2] < half[1] * 0.5;
    let thin_sheet = thin_x || thin_z;
    let yaw = hash_f32(seed_bits ^ 0x555) * std::f32::consts::TAU;
    let q_yaw = quat_axis_angle([0.0, 1.0, 0.0], yaw);
    let flat_axis = if thin_x { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let q_base = if thin_sheet {
        quat_mul(q_yaw, quat_axis_angle(flat_axis, std::f32::consts::FRAC_PI_2))
    } else {
        q_yaw
    };
    let n_len = (slope_x * slope_x + 1.0 + slope_z * slope_z).sqrt();
    let n_s = [-slope_x / n_len, 1.0 / n_len, -slope_z / n_len];
    let q_slope = quat_norm([n_s[2], 0.0, -n_s[0], 1.0 + n_s[1]]);
    let slope_mag = (slope_x * slope_x + slope_z * slope_z).sqrt();
    let roughness = (slope_mag * 2.0).clamp(0.0, 1.0);
    let cant_rand = 0.45 + 0.55 * hash_f32(seed_bits ^ 0x717);
    let cant = if is_collapse {
        let t = roughness.max(0.35);
        (0.16 + (0.56 - 0.16) * t) * cant_rand
    } else if thin_sheet {
        roughness * 0.34 * hash_f32(seed_bits ^ 0x717)
    } else if slope_mag > 0.02 {
        (0.06 + (0.42 - 0.06) * roughness) * cant_rand
    } else {
        0.0
    };
    let mut h_axis = [tumble_axis[0], 0.0, tumble_axis[2]];
    if h_axis[0] * h_axis[0] + h_axis[2] * h_axis[2] < 1.0e-5 {
        h_axis = [(yaw + 1.1).cos(), 0.0, (yaw + 1.1).sin()];
    }
    let q_cant = quat_axis_angle(h_axis, cant);
    quat_norm(quat_mul(quat_mul(q_slope, q_cant), q_base))
}

fn oriented_support_hy(quat: [f32; 4], half: [f32; 3], n_s: [f32; 3]) -> f32 {
    let b = quat_basis(quat);
    let dot_abs = |c: [f32; 3]| (c[0] * n_s[0] + c[1] * n_s[1] + c[2] * n_s[2]).abs();
    let d_plane = dot_abs(b[0]) * half[0] + dot_abs(b[1]) * half[1] + dot_abs(b[2]) * half[2];
    d_plane / n_s[1].max(0.5)
}

/// Closed-form landing state mirroring `fracture_wave.wgsl::shard_pose()`.
/// Returns `(pos, quat, t_land, done_elapsed)`; `floor_y` and `(slope_x, slope_z)`
/// come from the shared rubble contact support plane. `force_cascade` evaluates
/// a scheduled collapse shard's landing before its release clock has ticked.
fn closed_form_settled_with_floor(
    brick: &BrickHolon,
    wave: Option<&WaveSeedGpu>,
    floor_y: f32,
    slope_x: f32,
    slope_z: f32,
    force_cascade: bool,
) -> ([f32; 3], [f32; 4], f32, f32) {
    let rest = brick.rest_center;
    let seed = brick.seed;
    let law = brick.law;
    let is_x = matches!(brick.plane, WallPlane::X);
    let lateral = if is_x { [0.0f32, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let normal = if is_x { [1.0f32, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let gravity = wave
        .map_or(9.81, |w| w.params[1])
        .mul_add(law.motion[0], 0.0)
        .max(0.01);
    let thin_x = brick.half[0] < brick.half[2] && brick.half[0] < brick.half[1] * 0.5;
    let thin_z = !thin_x && brick.half[2] < brick.half[1] * 0.5;
    let thin_sheet = thin_x || thin_z;
    let flat_hy = if thin_sheet {
        brick.half[0].min(brick.half[2])
    } else {
        brick.half[1]
    };
    let is_collapse = brick.cascade_at > 0.0 || force_cascade;
    let is_kick = brick.kick_at > 0.0 && !force_cascade && brick.cascade_at <= 0.0;
    let base_floor = wave.map_or_else(|| floor_for_pos(rest[0], rest[2]), |w| w.params[2]) + flat_hy;
    let contact_floor = floor_y + flat_hy;
    let floor = if is_kick { contact_floor } else { base_floor };

    let (vel, tumble_axis) = if is_collapse {
        let j = hash_f32(seed ^ 0xca5c_ade1);
        let side = (hash_f32(seed ^ 0x91) - 0.5) * 0.85;
        let (gx, gz) = if let Some(w) = wave
            && w.params[3] < -0.5
        {
            let h_rel = ((rest[1] - floor_y) / 2.8).clamp(0.15, 1.25);
            let scale = 0.65 + 1.55 * h_rel;
            (w.dir_t0[0] * scale, w.dir_t0[2] * scale)
        } else {
            (0.0, 0.0)
        };
        let axis = [
            hash_f32(seed ^ 0x11) - 0.5,
            (hash_f32(seed ^ 0x47) - 0.5) * 0.6,
            hash_f32(seed ^ 0x83) - 0.5,
        ];
        (
            [
                lateral[0] * side + normal[0] * ((hash_f32(seed ^ 0x3b) - 0.5) * 0.22) + gx,
                -0.30 - 0.55 * j,
                lateral[2] * side + normal[2] * ((hash_f32(seed ^ 0x3b) - 0.5) * 0.22) + gz,
            ],
            axis,
        )
    } else if brick.kick_at > 0.0 {
        let j = hash_f32(seed ^ 0x4b1c_4b1c);
        let side = (hash_f32(seed ^ 0x9b) - 0.5) * 1.8;
        let axis = [
            hash_f32(seed ^ 0x23) - 0.5,
            (hash_f32(seed ^ 0x61) - 0.5) * 0.5,
            hash_f32(seed ^ 0xa7) - 0.5,
        ];
        (
            [
                lateral[0] * side + normal[0] * ((hash_f32(seed ^ 0x37) - 0.5) * 1.2),
                1.45 + 1.35 * j,
                lateral[2] * side + normal[2] * ((hash_f32(seed ^ 0x37) - 0.5) * 1.2),
            ],
            axis,
        )
    } else if let Some(w) = wave {
        let u_rest = if is_x { rest[2] } else { rest[0] };
        let u_origin = if is_x {
            w.origin_energy[2]
        } else {
            w.origin_energy[0]
        };
        let rx = u_rest - u_origin;
        let ry = rest[1] - w.origin_energy[1];
        let aniso_r = ((rx * law.radial[0]) * (rx * law.radial[0])
            + (ry * law.radial[1]) * (ry * law.radial[1]))
            .sqrt();
        let wave_seed = w.material_seed[1].to_bits();
        let j = hash_f32(seed ^ wave_seed);
        let spread = w.params[3];
        let threshold_r = if spread > 0.5 {
            spread
        } else {
            law.fracture[0] + law.fracture[1] * j
        };
        let rlen = (rx * rx + ry * ry).sqrt().max(0.08);
        let ux = rx / rlen;
        let uy = ry / rlen;
        let core_w = (1.0 - (aniso_r / threshold_r).clamp(0.0, 1.0)).powf(0.85);
        let back_spill = aniso_r > 0.46 && j > 0.56;
        let z_sign = if back_spill { -1.0 } else { 1.0 };
        let shot_scale = (w.origin_energy[3] / 17.0).clamp(0.6, 1.8);
        let thru = if back_spill {
            (1.1 + 1.5 * j) * shot_scale
        } else {
            (2.2 + 5.8 * core_w + 1.4 * j) * shot_scale
        } * law.radial[2];
        let radial = (1.0 + 2.4 * core_w) * (0.65 + 0.7 * j) * shot_scale * law.radial[3];
        let n_dir = if is_x { [1.0f32, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let n_speed = w.dir_t0[0] * n_dir[0] + w.dir_t0[1] * n_dir[1] + w.dir_t0[2] * n_dir[2];
        let n_sign = if n_speed < 0.0 { -1.0 } else { 1.0 };
        let spin_scale = law.motion[2];
        let tscale = (2.6 + 5.2 * core_w) * shot_scale * spin_scale;
        let omega = [
            ry * n_sign * z_sign * tscale + (hash_f32(seed ^ 0x31) - 0.5) * 3.8 * spin_scale,
            -rx * n_sign * z_sign * tscale + (hash_f32(seed ^ 0x73) - 0.5) * 3.8 * spin_scale,
            (rx * uy - ry * ux) * 1.4 * spin_scale + (hash_f32(seed ^ 0xa9) - 0.5) * 3.0 * spin_scale,
        ];
        (
            [
                w.dir_t0[0] * thru * z_sign + lateral[0] * (ux * radial),
                w.dir_t0[1] * thru * z_sign + (uy * radial * 0.72 + 0.65 + 1.2 * core_w),
                w.dir_t0[2] * thru * z_sign + lateral[2] * (ux * radial),
            ],
            omega,
        )
    } else {
        return (brick.center, brick.quat, 0.0, 0.0);
    };

    let t_land = if rest[1] > floor {
        let disc = (vel[1] * vel[1] + 2.0 * gravity * (rest[1] - floor)).max(0.0);
        ((vel[1] + disc.sqrt()) / gravity).max(0.0)
    } else {
        0.0
    };
    let drag_c = law.motion[1];
    let drag = if drag_c > 1.0e-4 {
        (1.0 - (-drag_c * t_land).exp()) / drag_c
    } else {
        t_land
    };
    let quat = rest_pose_quat(brick.half, seed, slope_x, slope_z, tumble_axis, is_collapse);
    let n_len = (slope_x * slope_x + 1.0 + slope_z * slope_z).sqrt();
    let n_slope = [-slope_x / n_len, 1.0 / n_len, -slope_z / n_len];
    let rest_hy = oriented_support_hy(quat, brick.half, n_slope);
    let raw_y = rest[1] + vel[1] * t_land - 0.5 * gravity * t_land * t_land;
    let pos = [
        rest[0] + vel[0] * drag,
        raw_y.max(floor_y + rest_hy),
        rest[2] + vel[2] * drag,
    ];
    (pos, quat, t_land, t_land + 0.36)
}

/// Exact CPU mirror of `fracture_wave.wgsl::shard_pose()` evaluated at rest
/// (`t >= t_land`), returning `(pos, quat, done_elapsed)` where `done_elapsed`
/// is the closed-form time (`t_land + 0.36`) after which the GPU shard is
/// completely motionless at `(pos, quat)` — zero visual snap on re-enfold.
fn settled_state_matching_gpu(
    brick: &BrickHolon,
    wave: Option<&WaveSeedGpu>,
) -> ([f32; 3], [f32; 4], f32) {
    let rest = brick.rest_center;
    let (floor_y, sx, sz) = if brick.contact_assigned {
        (brick.contact_y, brick.slope_x, brick.slope_z)
    } else {
        (
            wave.map_or_else(|| floor_for_pos(rest[0], rest[2]), |w| w.params[2]),
            0.0,
            0.0,
        )
    };
    let (pos, quat, _, done) =
        closed_form_settled_with_floor(brick, wave, floor_y, sx, sz, false);
    (pos, quat, done)
}

fn settled_pose_matching_gpu(brick: &BrickHolon, wave: Option<&WaveSeedGpu>) -> ([f32; 3], [f32; 4]) {
    let (pos, quat, _) = settled_state_matching_gpu(brick, wave);
    (pos, quat)
}

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn hash_f32(seed: u32) -> f32 {
    (hash_u32(seed) & 0x00ff_ffff) as f32 / 0x0100_0000 as f32
}

fn quat_norm(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3])
        .sqrt()
        .max(1.0e-8);
    [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_integrate(q: [f32; 4], omega: [f32; 3], dt: f32) -> [f32; 4] {
    let dq = quat_mul([omega[0], omega[1], omega[2], 0.0], q);
    quat_norm([
        q[0] + 0.5 * dq[0] * dt,
        q[1] + 0.5 * dq[1] * dt,
        q[2] + 0.5 * dq[2] * dt,
        q[3] + 0.5 * dq[3] * dt,
    ])
}

/// Rotation matrix columns `(rx, ry, rz)` from a unit quaternion.
fn quat_basis(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [x, y, z, w] = q;
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;
    [
        [1.0 - 2.0 * (yy + zz), 2.0 * (xy + wz), 2.0 * (xz - wy)],
        [2.0 * (xy - wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz + wx)],
        [2.0 * (xz + wy), 2.0 * (yz - wx), 1.0 - 2.0 * (xx + yy)],
    ]
}

fn brick_albedo(col: i32, row: i32) -> [f32; 3] {
    let base = [0.30f32, 0.17, 0.115];
    let id = ((col as u32).wrapping_mul(73856093)) ^ ((row as u32).wrapping_mul(19349663));
    let tone = if hash_f32(id) > 0.5 { 0.78 } else { 0.56 };
    let overfired = if hash_f32(id ^ 0x53a1) > 0.85 { 0.58 } else { 1.0 };
    let warm = hash_f32(id ^ 0x91e7);
    let tint = [
        0.88 + 0.26 * warm,
        0.96 - 0.08 * warm,
        1.06 - 0.24 * warm,
    ];
    let grain = 0.90 + 0.20 * hash_f32(id ^ 0xc77d);
    [
        (base[0] * tone * overfired * tint[0] * grain).clamp(0.04, 0.90),
        (base[1] * tone * overfired * tint[1] * grain).clamp(0.03, 0.80),
        (base[2] * tone * overfired * tint[2] * grain).clamp(0.02, 0.70),
    ]
}

fn subtract_panel_rect_x(
    panel: &Panel,
    hu0: f32,
    hu1: f32,
    hv0: f32,
    hv1: f32,
    out: &mut Vec<Panel>,
) {
    let z0 = panel.min[2];
    let z1 = panel.max[2];
    let y0 = panel.min[1];
    let y1 = panel.max[1];
    if hu1 <= z0 || hu0 >= z1 || hv1 <= y0 || hv0 >= y1 {
        out.push(panel.clone());
        return;
    }
    let mut push_rect = |rz0: f32, rz1: f32, ry0: f32, ry1: f32| {
        if rz1 - rz0 < 1.0e-4 || ry1 - ry0 < 1.0e-4 {
            return;
        }
        let mut sub = panel.clone();
        sub.min[2] = rz0;
        sub.max[2] = rz1;
        sub.min[1] = ry0;
        sub.max[1] = ry1;
        out.push(sub);
    };
    if hu0 > z0 {
        push_rect(z0, hu0.min(z1), y0, y1);
    }
    if hu1 < z1 {
        push_rect(hu1.max(z0), z1, y0, y1);
    }
    let cz0 = hu0.max(z0);
    let cz1 = hu1.min(z1);
    if hv0 > y0 {
        push_rect(cz0, cz1, y0, hv0.min(y1));
    }
    if hv1 < y1 {
        push_rect(cz0, cz1, hv1.max(y0), y1);
    }
}

fn subtract_panel_rect(
    panel: &Panel,
    hu0: f32,
    hu1: f32,
    hv0: f32,
    hv1: f32,
    out: &mut Vec<Panel>,
) {
    let x0 = panel.min[0];
    let x1 = panel.max[0];
    let y0 = panel.min[1];
    let y1 = panel.max[1];
    if hu1 <= x0 || hu0 >= x1 || hv1 <= y0 || hv0 >= y1 {
        out.push(panel.clone());
        return;
    }
    let mut push_rect = |rx0: f32, rx1: f32, ry0: f32, ry1: f32| {
        if rx1 - rx0 < 1.0e-4 || ry1 - ry0 < 1.0e-4 {
            return;
        }
        let mut sub = panel.clone();
        sub.min[0] = rx0;
        sub.max[0] = rx1;
        sub.min[1] = ry0;
        sub.max[1] = ry1;
        out.push(sub);
    };
    if hu0 > x0 {
        push_rect(x0, hu0.min(x1), y0, y1);
    }
    if hu1 < x1 {
        push_rect(hu1.max(x0), x1, y0, y1);
    }
    let cx0 = hu0.max(x0);
    let cx1 = hu1.min(x1);
    if hv0 > y0 {
        push_rect(cx0, cx1, y0, hv0.min(y1));
    }
    if hv1 < y1 {
        push_rect(cx0, cx1, hv1.max(y0), y1);
    }
}

impl MasonryBay {
    pub fn new() -> Self {
        Self {
            lifecycle: UnfoldHandle::new(0.25),
            regions: Vec::new(),
            laws: CleavageLaws::default(),
            clock: 0.0,
            gpu_generation: 1,
            wave_seeds: Vec::new(),
            bricks: Vec::new(),
            waves: Vec::new(),
            dust: Vec::new(),
            last_cascade_clock: f32::NEG_INFINITY,
            settled_clock: 0.0,
            residuals: ResidualStore::new(MAX_RESIDUAL_RUBBLE),
            rubble_templates: Vec::new(),
            settled_panels: Vec::new(),
            support_plates: Vec::new(),
            static_generation: 1,
            cleaved_events: 0,
            generation: 1,
            dirty: true,
            hits: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
            && self.bricks.is_empty()
            && self.waves.is_empty()
            && self.dust.is_empty()
    }

    fn base_floor_at(&self, x: f32, z: f32) -> f32 {
        let mut height = floor_for_pos(x, z);
        for &(lo, hi, top) in &self.support_plates {
            if x >= lo[0] && x <= hi[0] && z >= lo[1] && z <= hi[1] {
                height = height.max(top);
            }
        }
        height
    }

    fn support_grid(&self) -> SupportGrid {
        let mut heights = Vec::with_capacity(SUPPORT_NX * SUPPORT_NZ);
        for iz in 0..SUPPORT_NZ {
            let z = SUPPORT_MIN[1] + (iz as f32 + 0.5) * SUPPORT_CELL;
            for ix in 0..SUPPORT_NX {
                let x = SUPPORT_MIN[0] + (ix as f32 + 0.5) * SUPPORT_CELL;
                heights.push(self.base_floor_at(x, z));
            }
        }
        SupportGrid { heights }
    }

    /// Assign the shared rubble contact height to newly scheduled shards.
    /// Existing residual rubble and already-landed shards raise one 2D support
    /// field; pending shards land in chronological order on top of it, so
    /// debris stacks instead of clipping through neighbours.
    fn assign_pending_contacts(&mut self) {
        let pending: Vec<usize> = self
            .bricks
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                !b.contact_assigned
                    && (b.state != BrickState::Bound
                        || b.cascade_scheduled
                        || b.trigger_time.is_finite())
            })
            .map(|(i, _)| i)
            .collect();
        if pending.is_empty() {
            return;
        }
        let mut grid = self.support_grid();
        for record in self.residuals.rubble() {
            let Some(template) = self.rubble_templates.get(record.template_id as usize) else {
                continue;
            };
            let quat = [
                record.pose[3],
                record.pose[4],
                record.pose[5],
                record.pose[6],
            ];
            let vh = visual_half(template.plane, template.half, template.law);
            grid.stamp_oriented([record.pose[0], record.pose[1], record.pose[2]], quat, vh);
        }
        for brick in &self.bricks {
            if !brick.contact_assigned {
                continue;
            }
            let wave = self.wave_seeds.get(brick.wave_index as usize).copied();
            let (pos, quat, _, _) = closed_form_settled_with_floor(
                brick,
                wave.as_ref(),
                brick.contact_y,
                brick.slope_x,
                brick.slope_z,
                false,
            );
            let vh = visual_half(brick.plane, brick.half, brick.law);
            grid.stamp_oriented(pos, quat, vh);
        }
        let mut order: Vec<(f32, u32, usize)> = pending
            .iter()
            .map(|&i| {
                let brick = &self.bricks[i];
                let wave = self.wave_seeds.get(brick.wave_index as usize).copied();
                let force_cascade =
                    brick.cascade_scheduled && brick.cascade_at <= 0.0 && brick.kick_at <= 0.0;
                let floor = self.base_floor_at(brick.rest_center[0], brick.rest_center[2]);
                let (_, _, t_land, _) = closed_form_settled_with_floor(
                    brick,
                    wave.as_ref(),
                    floor,
                    0.0,
                    0.0,
                    force_cascade,
                );
                let release = if brick.kick_at > 0.0 {
                    brick.kick_at
                } else if brick.cascade_at > 0.0 {
                    brick.cascade_at
                } else if brick.cascade_scheduled {
                    self.clock + brick.trigger_time.max(0.0)
                } else {
                    wave.map_or(self.clock, |w| w.dir_t0[3])
                };
                (release + t_land, brick.seed, i)
            })
            .collect();
        order.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        for (_, _, idx) in order {
            let mut brick = self.bricks[idx];
            let wave = self.wave_seeds.get(brick.wave_index as usize).copied();
            let force_cascade =
                brick.cascade_scheduled && brick.cascade_at <= 0.0 && brick.kick_at <= 0.0;
            let mut contact = self.base_floor_at(brick.rest_center[0], brick.rest_center[2]);
            let mut sx = 0.0f32;
            let mut sz = 0.0f32;
            let vh = visual_half(brick.plane, brick.half, brick.law);
            let is_kick =
                brick.kick_at > 0.0 && !force_cascade && brick.cascade_at <= 0.0;
            if is_kick {
                let mut guess = contact;
                for _ in 0..4 {
                    let (pos, quat, _, _) = closed_form_settled_with_floor(
                        &brick,
                        wave.as_ref(),
                        guess,
                        sx,
                        sz,
                        false,
                    );
                    let (ex, _, ez) = pose_extents(quat, vh);
                    let (fit_y, fsx, fsz) = grid.fit_plane(pos[0], pos[2], ex * 0.75, ez * 0.75);
                    let next = fit_y.max(self.base_floor_at(pos[0], pos[2]));
                    sx = fsx;
                    sz = fsz;
                    if (next - guess).abs() < 0.002 {
                        contact = next;
                        break;
                    }
                    guess = next;
                    contact = next;
                }
            } else {
                let (pos, quat, _, _) = closed_form_settled_with_floor(
                    &brick,
                    wave.as_ref(),
                    0.0,
                    0.0,
                    0.0,
                    force_cascade,
                );
                let (ex, _, ez) = pose_extents(quat, vh);
                let base_here = self.base_floor_at(pos[0], pos[2]);
                let (fit_y, fsx, fsz) = grid.fit_plane(pos[0], pos[2], ex * 0.75, ez * 0.75);
                let cap = (brick.rest_center[1] - flat_half_height(brick.half)).max(base_here);
                contact = fit_y.max(base_here).min(cap);
                sx = fsx;
                sz = fsz;
            }
            brick.contact_y = contact;
            brick.slope_x = sx;
            brick.slope_z = sz;
            brick.contact_assigned = true;
            self.bricks[idx] = brick;
            let (pos, quat, _, _) = closed_form_settled_with_floor(
                &brick,
                wave.as_ref(),
                contact,
                sx,
                sz,
                force_cascade,
            );
            grid.stamp_oriented(pos, quat, vh);
        }
        self.gpu_generation = self.gpu_generation.wrapping_add(1);
    }

    /// Bound bricks carrying load to the floor or intact ledge beneath their
    /// carved patch: the structural support flood-fill's ground anchors.
    pub fn ground_anchors(&self) -> Vec<usize> {
        self.bricks
            .iter()
            .enumerate()
            .filter(|(_, brick)| brick.state == BrickState::Bound && brick.anchor)
            .map(|(index, _)| index)
            .collect()
    }

    /// Install the cleavage laws derived from the wall material sections.
    /// Re-labels any already-carved bricks so CPU motion and GPU shards agree.
    pub fn set_laws(&mut self, laws: CleavageLaws) {
        if self.laws == laws {
            return;
        }
        self.laws = laws;
        for brick in &mut self.bricks {
            brick.law = laws.for_style(brick.style);
        }
        self.gpu_generation = self.gpu_generation.wrapping_add(1);
        self.dirty = true;
    }

    /// Lazily carve the impacted local patch around `(u, v)` if no existing
    /// region on the same wall face already covers it. Returns its index.
    fn ensure_region(&mut self, spec: WallSpec, u: f32, v: f32) -> usize {
        if let Some(idx) = self.regions.iter().position(|r| {
            r.spec.plane == spec.plane
                && (r.spec.front - spec.front).abs() < 1.0e-3
                && u >= r.u0 - 0.05
                && u <= r.u1 + 0.05
                && v >= r.v0 - 0.05
                && v <= r.v1 + 0.05
        }) {
            return idx;
        }
        // Tessellation cell size & stagger projected from the material style:
        // brick keeps exact running-bond courses for 0 px seams; metal/glass
        // cover the whole sheet/pane with finer shards; plaster uses smaller
        // staggered gypsum chunks.
        let (cell_w, cell_h, stagger, half_u, half_v) = match spec.style {
            WallStyle::Brick | WallStyle::ShellBrick => (BRICK_W, BRICK_H, true, 1.76, 1.43),
            WallStyle::Plain => (0.28, 0.22, true, 1.35, 1.25),
            WallStyle::Metal => (0.25, 0.25, false, 2.0, 2.0),
            WallStyle::Glass => (0.26, 0.26, false, 2.0, 2.0),
            WallStyle::Roof => (0.55, 0.22, false, 2.0, 1.4),
        };
        let u_lo = (((u - half_u).max(spec.u0) / cell_w).floor() * cell_w).max(spec.u0);
        let u_hi = (((u + half_u).min(spec.u1) / cell_w).ceil() * cell_w).min(spec.u1);
        let v_lo = (((v - half_v).max(spec.v0) / cell_h).floor() * cell_h).max(spec.v0);
        let v_hi = (((v + half_v).min(spec.v1) / cell_h).ceil() * cell_h).min(spec.v1);
        let seed = hash_u32(
            ((spec.front.to_bits() >> 8) ^ (spec.plane as u32).wrapping_mul(0x9e37_79b9))
                ^ self.regions.len() as u32 ^ 0x501c_2026,
        );
        let region = CarvedRegion {
            spec,
            u0: u_lo,
            u1: u_hi,
            v0: v_lo,
            v1: v_hi,
        };
        let row0 = (v_lo / cell_h).floor() as i32;
        let row1 = (v_hi / cell_h).ceil() as i32;
        let law = self.laws.for_style(spec.style);
        let first_new = self.bricks.len();
        let mut min_row = i32::MAX;
        for row in row0..row1 {
            let cy = (row as f32 + 0.5) * cell_h;
            if cy < v_lo || cy > v_hi || cy < spec.v0 || cy > spec.v1 {
                continue;
            }
            let row_offset = if stagger && row.rem_euclid(2) != 0 {
                cell_w * 0.5
            } else {
                0.0
            };
            let col_start = ((u_lo - row_offset) / cell_w).floor() as i32 - 1;
            let col_end = ((u_hi - row_offset) / cell_w).ceil() as i32 + 1;
            for col in col_start..=col_end {
                let x0 = (col as f32 * cell_w + row_offset)
                    .max(u_lo)
                    .max(spec.u0);
                let x1 = ((col + 1) as f32 * cell_w + row_offset)
                    .min(u_hi)
                    .min(spec.u1);
                if x1 - x0 < 0.06 {
                    continue;
                }
                let cx = 0.5 * (x0 + x1);
                let hu = ((x1 - x0) * 0.5 - MORTAR_GAP_X * 0.5).max(0.02);
                let hv = cell_h * 0.5 - MORTAR_GAP_Y * 0.5;
                let vertex_seed = hash_u32(
                    ((col as u32) << 8) ^ (row as u32) ^ 0x4b1c_2026 ^ seed,
                );
                let albedo = match spec.style {
                    WallStyle::Plain | WallStyle::Metal | WallStyle::Glass | WallStyle::Roof => {
                        wall_section(spec.style).albedo
                    }
                    WallStyle::Brick | WallStyle::ShellBrick => brick_albedo(col, row),
                };
                let center = spec.center_of(cx, cy);
                let half = spec.half_of(hu, hv);
                self.bricks.push(BrickHolon {
                    center,
                    rest_center: center,
                    half,
                    plane: spec.plane,
                    style: spec.style,
                    wave_index: 0,
                    law,
                    grid_col: col,
                    grid_row: row,
                    anchor: false,
                    cascade_scheduled: false,
                    cascade_at: 0.0,
                    kick_at: 0.0,
                    quat: [0.0, 0.0, 0.0, 1.0],
                    vel: [0.0; 3],
                    omega: [0.0; 3],
                    albedo,
                    state: BrickState::Bound,
                    trigger_time: f32::INFINITY,
                    age: 0.0,
                    pending_vel: [0.0; 3],
                    pending_omega: [0.0; 3],
                    cleave_on_release: false,
                    contact_y: 0.0,
                    slope_x: 0.0,
                    slope_z: 0.0,
                    contact_assigned: false,
                    emission: 0.0,
                    seed: vertex_seed,
                });
                min_row = min_row.min(row);
            }
        }
        for brick in &mut self.bricks[first_new..] {
            brick.anchor = brick.grid_row == min_row;
        }
        self.regions.push(region);
        self.dirty = true;
        self.generation = self.generation.wrapping_add(1);
        self.gpu_generation = self.gpu_generation.wrapping_add(1);
        self.regions.len() - 1
    }

    /// Subtract every carved local region from static wall panels on the same
    /// face. Pre-impact (`regions` empty) returns the panels untouched => 0 px
    /// difference.
    pub fn carve_static_panels(&self, panels: Vec<Panel>) -> Vec<Panel> {
        if self.regions.is_empty() {
            return panels;
        }
        let mut out = Vec::with_capacity(panels.len() + self.regions.len() * 3);
        for panel in panels {
            let mut pieces = vec![panel];
            for region in &self.regions {
                let mut next = Vec::with_capacity(pieces.len() + 3);
                for piece in pieces {
                    let piece_style_ok = match region.spec.style {
                        WallStyle::Brick => {
                            piece.material.pattern == 3
                                && piece.material.metallic <= 0.5
                                && piece.material.transmission <= 0.0
                        }
                        WallStyle::Plain => {
                            piece.material.pattern == 2
                                && piece.material.metallic <= 0.5
                                && piece.material.transmission <= 0.0
                        }
                        WallStyle::ShellBrick => false,
                        WallStyle::Metal => {
                            piece.material.metallic > 0.5
                                || piece.material.form.kind == MaterialForm::CORRUGATED
                        }
                        WallStyle::Glass => piece.material.transmission > 0.05,
                        WallStyle::Roof => false,
                    };
                    if !piece_style_ok {
                        next.push(piece);
                        continue;
                    }
                    // A carvable face is a wall-thickness (or solid-column)
                    // box whose front face sits on the spec plane.
                    match region.spec.plane {
                        WallPlane::Z => {
                            let spans_depth = (piece.max[2] - piece.min[2]).abs()
                                <= region.spec.depth + 1.0e-3;
                            let plane_match =
                                (piece.min[2] - region.spec.front).abs() < 1.0e-3;
                            if spans_depth && plane_match {
                                subtract_panel_rect(
                                    &piece,
                                    region.u0,
                                    region.u1,
                                    region.v0,
                                    region.v1,
                                    &mut next,
                                );
                            } else {
                                next.push(piece);
                            }
                        }
                        WallPlane::X => {
                            let spans_depth = (piece.max[0] - piece.min[0]).abs()
                                <= region.spec.depth + 1.0e-3;
                            let plane_match =
                                (piece.min[0] - region.spec.front).abs() < 1.0e-3;
                            if spans_depth && plane_match {
                                subtract_panel_rect_x(
                                    &piece,
                                    region.u0,
                                    region.u1,
                                    region.v0,
                                    region.v1,
                                    &mut next,
                                );
                            } else {
                                next.push(piece);
                            }
                        }
                    }
                }
                pieces = next;
            }
            out.extend(pieces);
        }
        out
    }

    /// Portals encoding lazily carved holes in room-shell faces (`level.rs`
    /// shell builder cuts portals out of shell geometry). Pre-impact empty.
    pub fn shell_portals(&self) -> Vec<Portal> {
        let mut out = Vec::new();
        for region in &self.regions {
            if !region.spec.portal_cut {
                continue;
            }
            match region.spec.plane {
                WallPlane::X => {
                    let x0 = region.spec.plane_min();
                    let x1 = region.spec.plane_max();
                    out.push(Portal {
                        min: [x0, region.v0, region.u0],
                        max: [x1, region.v1, region.u1],
                        openness: 1.0,
                        axis: PortalAxis::X,
                    });
                }
                WallPlane::Z => {
                    let z0 = region.spec.plane_min();
                    let z1 = region.spec.plane_max();
                    out.push(Portal {
                        min: [region.u0, region.v0, z0],
                        max: [region.u1, region.v1, z1],
                        openness: 1.0,
                        axis: PortalAxis::Z,
                    });
                }
            }
        }
        out
    }

    /// Intact static wall segments as XZ boxes for player collision. Carved
    /// local regions are removed (their still-`Bound` bricks are pushed out
    /// separately by `push_out_bound`).
    pub fn static_wall_solids(&self, y_min: f32, y_max: f32) -> Vec<([f32; 2], [f32; 2])> {
        let mut out = Vec::new();
        for spec in carvable_walls() {
            if spec.v1 < y_min || spec.v0 > y_max {
                continue;
            }
            let mut rects: Vec<(f32, f32, f32, f32)> = vec![(spec.u0, spec.u1, spec.v0, spec.v1)];
            for region in &self.regions {
                if region.spec.plane != spec.plane
                    || (region.spec.front - spec.front).abs() > 1.0e-3
                    || (region.spec.back() - spec.back()).abs() > 1.0e-3
                {
                    continue;
                }
                let (hu0, hu1) = (region.u0, region.u1);
                let (hv0, hv1) = (region.v0, region.v1);
                let mut next = Vec::new();
                for (u0, u1, v0, v1) in rects {
                    if hu1 <= u0 || hu0 >= u1 || hv1 <= v0 || hv0 >= v1 {
                        next.push((u0, u1, v0, v1));
                        continue;
                    }
                    if hu0 > u0 {
                        next.push((u0, hu0.min(u1), v0, v1));
                    }
                    if hu1 < u1 {
                        next.push((hu1.max(u0), u1, v0, v1));
                    }
                    let cu0 = hu0.max(u0);
                    let cu1 = hu1.min(u1);
                    if hv0 > v0 {
                        next.push((cu0, cu1, v0, hv0.min(v1)));
                    }
                    if hv1 < v1 {
                        next.push((cu0, cu1, hv1.max(v0), v1));
                    }
                }
                rects = next;
            }
            for (u0, u1, v0, v1) in rects {
                if v1 < y_min || v0 > y_max {
                    continue;
                }
                match spec.plane {
                    WallPlane::Z => out.push(([u0, spec.plane_min()], [u1, spec.plane_max()])),
                    WallPlane::X => out.push(([spec.plane_min(), u0], [spec.plane_max(), u1])),
                }
            }
        }
        out
    }

    /// Push a player circle `(x, z, radius)` spanning `[y_min, y_max]` out of
    /// every still-`Bound` brick in the bay. Once a cannonball opens a hole
    /// wide and tall enough for the capsule, the player walks straight through.
    pub fn push_out_bound(
        &self,
        mut xz: [f32; 2],
        radius: f32,
        y_min: f32,
        y_max: f32,
    ) -> [f32; 2] {
        for b in &self.bricks {
            if b.state != BrickState::Bound {
                continue;
            }
            if b.center[1] + b.half[1] < y_min || b.center[1] - b.half[1] > y_max {
                continue;
            }
            xz = push_circle_out_aabb_xz(
                xz,
                radius,
                [b.center[0] - b.half[0], b.center[2] - b.half[2]],
                [b.center[0] + b.half[0], b.center[2] + b.half[2]],
            );
        }
        xz
    }

    #[allow(dead_code)]
    pub fn hits(&self) -> u32 {
        self.hits
    }

    pub fn bound_count(&self) -> usize {
        self.bricks
            .iter()
            .filter(|b| b.state == BrickState::Bound)
            .count()
    }

    #[allow(dead_code)]
    pub fn total_count(&self) -> usize {
        self.bricks.len()
    }

    pub fn free_count(&self) -> usize {
        self.bricks
            .iter()
            .filter(|b| b.state == BrickState::Free)
            .count()
    }

    pub fn settled_count(&self) -> usize {
        self.bricks
            .iter()
            .filter(|b| b.state == BrickState::Settled)
            .count()
    }

    /// Seed one expanding implicate fracture wave from a projectile impact.
    /// Resolves the nearest carvable wall face and lazily carves its impacted
    /// local region if none exists yet. Returns scheduled brick count.
    pub fn strike(&mut self, origin: [f32; 3], direction: [f32; 3], speed: f32) -> usize {
        let Some((spec, hit_u, hit_v)) = find_wall(origin, 0.35) else {
            return 0;
        };
        let law = self.laws.for_style(spec.style);
        self.lifecycle.wake();
        self.hits += 1;
        let region_idx = self.ensure_region(spec, hit_u, hit_v);
        let _region_bounds = {
            let r = &self.regions[region_idx];
            (r.u0, r.u1, r.v0, r.v1)
        };
        let dlen = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-6);
        let dir = [direction[0] / dlen, direction[1] / dlen, direction[2] / dlen];
        let base_wave_speed = 9.2f32;
        let wave_speed = base_wave_speed * law.motion[3].max(0.1);
        let wave_idx = self.wave_seeds.len() as u32;
        let world_origin = match spec.plane {
            WallPlane::Z => [hit_u, hit_v, spec.front],
            WallPlane::X => [spec.front, hit_v, hit_u],
        };
        let floor_y = floor_for_pos(world_origin[0], world_origin[2]);
        self.wave_seeds.push(WaveSeedGpu {
            origin_energy: [world_origin[0], world_origin[1], world_origin[2], speed],
            dir_t0: [dir[0], dir[1], dir[2], self.clock],
            material_seed: [
                0.0,
                f32::from_bits(self.hits),
                match spec.plane {
                    WallPlane::Z => 0.0,
                    WallPlane::X => 1.0,
                },
                spec.center_plane(),
            ],
            params: [base_wave_speed, 9.81, floor_y, 0.0],
        });
        self.gpu_generation = self.gpu_generation.wrapping_add(1);
        self.waves.push(FractureWave {
            origin: [hit_u, hit_v, 0.0],
            plane: spec.plane,
            center_plane: spec.center_plane(),
            age: 0.0,
            speed: wave_speed,
        });
        let (u_dir, v_dir, n_dir) = match spec.plane {
            WallPlane::Z => ([1.0f32, 0.0, 0.0], [0.0f32, 0.0, 0.0], [0.0f32, 0.0, 1.0]),
            WallPlane::X => ([0.0f32, 0.0, 1.0], [0.0f32, 1.0, 0.0], [1.0f32, 0.0, 0.0]),
        };
        let n_speed = dir[0] * n_dir[0] + dir[1] * n_dir[1] + dir[2] * n_dir[2];
        let n_sign = if n_speed < 0.0 { -1.0 } else { 1.0 };
        let mut scheduled = 0usize;
        let shot_scale = (speed / 17.0).clamp(0.6, 1.8);
        for brick in &mut self.bricks {
            if brick.state != BrickState::Bound
                || brick.plane != spec.plane
                || brick.cascade_scheduled
            {
                continue;
            }
            let bp = match spec.plane {
                WallPlane::Z => brick.center[2],
                WallPlane::X => brick.center[0],
            };
            if (bp - spec.center_plane()).abs() > 0.45 {
                continue;
            }
            let rx = match spec.plane {
                WallPlane::Z => brick.center[0] - hit_u,
                WallPlane::X => brick.center[2] - hit_u,
            };
            let ry = brick.center[1] - hit_v;
            // One cleavage law per material record drives both the CPU
            // lifecycle and the GPU shard shader.
            let aniso_r = ((rx * law.radial[0]) * (rx * law.radial[0])
                + (ry * law.radial[1]) * (ry * law.radial[1]))
                .sqrt();
            let j = hash_f32(brick.seed ^ self.hits);
            let threshold_r = law.fracture[0] + law.fracture[1] * j;
            if aniso_r > threshold_r {
                continue;
            }
            // Keep plastic metal dent flaps (`mode 1`) and cracked glass rim
            // wedges (`mode 2`) permanently attached in their frames — matching
            // `fracture_wave.wgsl` so they never vanish or snap to the floor.
            let mode = law.shape[3];
            if mode > 0.5 && mode < 1.5 && aniso_r > threshold_r * 0.42 {
                brick.wave_index = wave_idx;
                scheduled += 1;
                continue;
            }
            if mode > 1.5 && mode < 2.5 && aniso_r > threshold_r * 0.72 {
                brick.wave_index = wave_idx;
                scheduled += 1;
                continue;
            }
            let delay = (aniso_r / wave_speed).max(0.0);
            if delay >= brick.trigger_time {
                continue;
            }
            // Only the wave that actually schedules a brick owns its wave index
            // (the GPU evaluates release/pose from that wave seed).
            brick.wave_index = wave_idx;
            brick.trigger_time = delay;

            let rlen = (rx * rx + ry * ry).sqrt().max(0.08);
            let ux = rx / rlen;
            let uy = ry / rlen;
            let core_w = (1.0 - (aniso_r / threshold_r).clamp(0.0, 1.0)).powf(0.85);
            let back_spill = aniso_r > 0.46 && j > 0.56;
            let z_sign = if back_spill { -1.0 } else { 1.0 };
            let thru = if back_spill {
                (1.1 + 1.5 * j) * shot_scale
            } else {
                (2.2 + 5.8 * core_w + 1.4 * j) * shot_scale
            } * law.radial[2];
            let radial = (1.0 + 2.4 * core_w) * (0.65 + 0.7 * j) * shot_scale * law.radial[3];
            let forward = [dir[0] * thru * z_sign, dir[1] * thru * z_sign, dir[2] * thru * z_sign];
            let vel = [
                forward[0] + u_dir[0] * ux * radial,
                forward[1] + v_dir[1] * (uy * radial * 0.72 + 0.65 + 1.2 * core_w),
                forward[2] + u_dir[2] * ux * radial,
            ];
            let spin = law.motion[2];
            let tscale = (2.6 + 5.2 * core_w) * shot_scale * spin;
            let omega = [
                (ry * n_sign * z_sign) * tscale + (hash_f32(brick.seed ^ 0x31) - 0.5) * 3.8 * spin,
                (-rx * n_sign * z_sign) * tscale + (hash_f32(brick.seed ^ 0x73) - 0.5) * 3.8 * spin,
                (rx * uy - ry * ux) * 1.4 * spin + (hash_f32(brick.seed ^ 0xa9) - 0.5) * 3.0 * spin,
            ];
            brick.pending_vel = vel;
            brick.pending_omega = omega;
            brick.cleave_on_release = aniso_r < 0.52;
            scheduled += 1;
        }

        // Stamp O(1) analytic volumetric dust plumes into the local scatter
        // chart (no mote geometry). Color comes from the same wall material.
        let dust_color = self.laws.dust_for_style(spec.style);
        let n_off = match spec.plane {
            WallPlane::Z => [0.0, 0.0, spec.inward],
            WallPlane::X => [spec.inward, 0.0, 0.0],
        };
        let base = spec.center_of(hit_u, hit_v);
        let cloud_seed = hash_u32(self.hits.wrapping_mul(0x85eb_ca6b) ^ 0x7d0f_4a11);
        let lateral = [
            u_dir[0] * (0.20 + 0.25 * hash_f32(cloud_seed)),
            0.0,
            u_dir[2] * (0.20 + 0.25 * hash_f32(cloud_seed)),
        ];
        // Main impact cloud + rising chalk/dust plume.
        self.dust.push(DustCloud {
            pos: [
                base[0] + n_off[0] * 0.22,
                base[1] + 0.05,
                base[2] + n_off[2] * 0.22,
            ],
            vel: [
                n_off[0] * 0.55 + lateral[0],
                0.28,
                n_off[2] * 0.55 + lateral[2],
            ],
            radius0: 0.30,
            growth: 0.48,
            density0: 0.85,
            age: 0.0,
            life: 1.75,
            color: dust_color,
            seed: cloud_seed,
        });
        self.dust.push(DustCloud {
            pos: [
                base[0] + n_off[0] * 0.16 - lateral[0] * 0.5,
                base[1] + 0.22,
                base[2] + n_off[2] * 0.16 - lateral[2] * 0.5,
            ],
            vel: [
                -lateral[0] * 0.3 + n_off[0] * 0.25,
                0.62,
                -lateral[2] * 0.3 + n_off[2] * 0.25,
            ],
            radius0: 0.20,
            growth: 0.34,
            density0: 0.55,
            age: 0.0,
            life: 1.35,
            color: dust_color,
            seed: cloud_seed ^ 0x51a7,
        });
        // Bounded cloud ring: O(1) in mote count, never grows with hits.
        if self.dust.len() > MAX_SCATTER_PUFFS * 2 {
            let excess = self.dust.len() - MAX_SCATTER_PUFFS * 2;
            self.dust.drain(..excess);
        }
        self.dirty = true;
        self.assign_pending_contacts();
        scheduled
    }

    /// Coarse structural support flood-fill over the running-bond lattice.
    /// Bound bricks disconnected from every `ground_anchors()` brick detach
    /// and cascade downward as falling, cleaving rubble plus one dust plume.
    fn detach_unsupported(&mut self) -> usize {
        use std::collections::{HashMap, HashSet, VecDeque};
        let bound: Vec<usize> = self
            .bricks
            .iter()
            .enumerate()
            .filter(|(_, b)| b.state == BrickState::Bound)
            .map(|(index, _)| index)
            .collect();
        if bound.is_empty() {
            return 0;
        }
        let key = |b: &BrickHolon| -> (u8, i32, i32, i32) {
            let plane_coord = match b.plane {
                WallPlane::Z => b.center[2],
                WallPlane::X => b.center[0],
            };
            (
                match b.plane {
                    WallPlane::Z => 0,
                    WallPlane::X => 1,
                },
                (plane_coord * 1000.0).round() as i32,
                b.grid_row,
                b.grid_col,
            )
        };
        let mut grid: HashMap<(u8, i32, i32, i32), Vec<usize>> = HashMap::new();
        for &index in &bound {
            grid.entry(key(&self.bricks[index])).or_default().push(index);
        }
        let mut supported: HashSet<usize> = HashSet::new();
        let mut queue = VecDeque::new();
        for index in self.ground_anchors() {
            if supported.insert(index) {
                queue.push_back(index);
            }
        }
        while let Some(index) = queue.pop_front() {
            let brick = self.bricks[index];
            let (plane, coord, row, col) = key(&brick);
            let mut neighbors = Vec::with_capacity(6);
            neighbors.push((plane, coord, row, col - 1));
            neighbors.push((plane, coord, row, col + 1));
            // Running bond: even courses offset by half a brick relative to
            // odd courses, so vertical neighbours sit at shifted columns.
            let (shift_a, shift_b) = if row.rem_euclid(2) == 0 {
                (-1, 0)
            } else {
                (0, 1)
            };
            for dr in [-1, 1] {
                neighbors.push((plane, coord, row + dr, col + shift_a));
                neighbors.push((plane, coord, row + dr, col + shift_b));
            }
            for neighbor in neighbors {
                if let Some(list) = grid.get(&neighbor) {
                    for &next in list {
                        if supported.insert(next) {
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
        let unsupported: Vec<usize> = bound
            .into_iter()
            .filter(|index| {
                let brick = &self.bricks[*index];
                !supported.contains(index)
                    && !brick.cascade_scheduled
                    && !brick.trigger_time.is_finite()
            })
            .collect();
        if unsupported.is_empty() {
            return 0;
        }
        let min_y = unsupported
            .iter()
            .map(|i| self.bricks[*i].center[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = unsupported
            .iter()
            .map(|i| self.bricks[*i].center[1])
            .fold(f32::NEG_INFINITY, f32::max);
        let span = (max_y - min_y).max(0.05);
        let mut centroid = [0.0f32; 3];
        let style = self.bricks[unsupported[0]].style;
        for &index in &unsupported {
            let brick = &mut self.bricks[index];
            let j = hash_f32(brick.seed ^ 0x9e37_79b9);
            let height = ((brick.center[1] - min_y) / span).clamp(0.0, 1.0);
            // Staggered fall: the row at the cut drops first, upper rows follow.
            let delay = 0.02 + 0.16 * height + 0.04 * j;
            brick.cascade_scheduled = true;
            brick.cascade_at = 0.0;
            brick.trigger_time = delay;
            brick.pending_vel = [
                (hash_f32(brick.seed ^ 0x31) - 0.5) * 0.35,
                -0.25 - 0.35 * j,
                (hash_f32(brick.seed ^ 0x73) - 0.5) * 0.35,
            ];
            brick.pending_omega = [
                (hash_f32(brick.seed ^ 0xa9) - 0.5) * 4.5,
                (hash_f32(brick.seed ^ 0x5b) - 0.5) * 3.0,
                (hash_f32(brick.seed ^ 0xdd) - 0.5) * 4.5,
            ];
            // Most detached bricks shatter into half-bricks on release.
            brick.cleave_on_release = j < 0.62;
            centroid[0] += brick.center[0];
            centroid[1] += brick.center[1];
            centroid[2] += brick.center[2];
        }
        let n = unsupported.len() as f32;
        centroid = [centroid[0] / n, centroid[1] / n, centroid[2] / n];
        let color = self.laws.dust_for_style(style);
        let seed = hash_u32(
            self.hits
                .wrapping_mul(0x85eb_ca6b)
                ^ unsupported.len() as u32
                ^ 0x0c01_1a95,
        );
        self.dust.push(DustCloud {
            pos: centroid,
            vel: [0.0, -0.15, 0.0],
            radius0: 0.42,
            growth: 0.38,
            density0: 0.62,
            age: 0.0,
            life: 1.7,
            color,
            seed,
        });
        if self.dust.len() > MAX_SCATTER_PUFFS * 2 {
            let excess = self.dust.len() - MAX_SCATTER_PUFFS * 2;
            self.dust.drain(..excess);
        }
        self.dirty = true;
        unsupported.len()
    }

    /// Produce static AABBs of re-enfolded rubble for HolonComplex/FieldSupport.
    pub fn settled_solids(&self) -> Vec<([f32; 3], [f32; 3])> {
        self.residuals
            .rubble()
            .iter()
            .filter_map(|record| {
                let template = self.rubble_templates.get(record.template_id as usize)?;
                Some(residual_aabb(record, template))
            })
            .collect()
    }

    pub fn residual_count(&self) -> usize {
        self.residuals.rubble_len()
    }

    pub fn has_residual_rubble(&self) -> bool {
        self.residuals.rubble_len() > 0
    }

    pub fn static_generation(&self) -> u64 {
        self.static_generation
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn settled_panels(&self) -> &[Panel] {
        &self.settled_panels
    }

    pub fn residual_rubble(&self) -> &[RubbleRecord] {
        self.residuals.rubble()
    }

    pub fn cleaved_count(&self) -> usize {
        self.cleaved_events
    }

    /// Free + settled dynamic bricks (the bounded ring's live occupancy).
    pub fn active_debris_count(&self) -> usize {
        self.bricks
            .iter()
            .filter(|b| matches!(b.state, BrickState::Free | BrickState::Settled))
            .count()
    }

    /// Rest-space AABBs of all released/missing bricks (and collapsed structural
    /// fragments) consumed by the implicate `StructureField`.
    pub fn released_voids(&self) -> Vec<([f32; 3], [f32; 3])> {
        let mut out = Vec::new();
        for brick in &self.bricks {
            if brick.state != BrickState::Bound || brick.cascade_scheduled {
                let c = brick.rest_center;
                let h = brick.half;
                out.push(([c[0] - h[0], c[1] - h[1], c[2] - h[2]], [c[0] + h[0], c[1] + h[1], c[2] + h[2]]));
            }
        }
        for record in self.residuals.rubble() {
            let Some(template) = self.rubble_templates.get(record.template_id as usize) else {
                continue;
            };
            let c = record.rest_p;
            let h = template.half;
            out.push(([c[0] - h[0], c[1] - h[1], c[2] - h[2]], [c[0] + h[0], c[1] + h[1], c[2] + h[2]]));
        }
        out
    }

    /// Push one subtle stress dust puff at a failing structural hinge (`locus_q`).
    pub fn push_stress_dust(&mut self, pos: [f32; 3], style: WallStyle) {
        let color = self.laws.dust_for_style(style);
        let seed = hash_u32(self.hits.wrapping_mul(0x9e37_79b9) ^ self.dust.len() as u32 ^ 0x57e5_5001);
        self.dust.push(DustCloud {
            pos,
            vel: [0.0, -0.25, 0.0],
            radius0: 0.34,
            growth: 0.32,
            density0: 0.52,
            age: 0.0,
            life: 1.5,
            color,
            seed,
        });
        if self.dust.len() > MAX_SCATTER_PUFFS * 2 {
            let excess = self.dust.len() - MAX_SCATTER_PUFFS * 2;
            self.dust.drain(..excess);
        }
        self.lifecycle.wake();
        self.dirty = true;
    }

    /// Whole-building structural collapse driven by the implicate `StructureField`:
    /// releases remaining bound bricks and unfolds intact walls/roof/chimney panels
    /// into closed-form tumbling collapse shards radiating from `locus_q` (peak
    /// active information `Q`) and biased along `tilt_dir` (`-∇R`).
    pub fn collapse_structure(
        &mut self,
        panels: &[Panel],
        locus_q: [f32; 3],
        tilt_dir: [f32; 3],
    ) -> usize {
        if panels.is_empty() {
            return 0;
        }
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for p in panels {
            for k in 0..3 {
                bmin[k] = bmin[k].min(p.min[k]);
                bmax[k] = bmax[k].max(p.max[k]);
            }
        }
        let tlen = (tilt_dir[0] * tilt_dir[0] + tilt_dir[2] * tilt_dir[2]).sqrt();
        let (tx, tz) = if tlen > 1.0e-4 {
            (tilt_dir[0] / tlen, tilt_dir[2] / tlen)
        } else {
            (0.0, -1.0)
        };
        // Use the building's own plinth/base height so fallen walls and dark
        // timber roof slabs pile cleanly on top of the foundation instead of
        // sinking inside the plinth slab.
        let floor_y = bmin[1].max(floor_for_pos(
            0.5 * (bmin[0] + bmax[0]),
            0.5 * (bmin[2] + bmax[2]),
        ));
        self.support_plates
            .push(([bmin[0] - 0.05, bmin[2] - 0.05], [bmax[0] + 0.05, bmax[2] + 0.05], floor_y));
        let wave_idx = self.wave_seeds.len() as u32;
        self.hits = self.hits.wrapping_add(1);
        self.wave_seeds.push(WaveSeedGpu {
            origin_energy: [locus_q[0], locus_q[1], locus_q[2], 18.0],
            dir_t0: [tx, -0.35, tz, self.clock],
            material_seed: [0.0, f32::from_bits(self.hits), 0.0, 0.0],
            // `params.w = -1.0` activates `-∇R` topple guidance in both GPU and CPU.
            params: [8.0, 9.81, floor_y, -1.0],
        });
        let mut count = 0usize;
        // 1. Release all remaining bound bricks inside the collapsing building footprint.
        for brick in &mut self.bricks {
            if brick.state != BrickState::Bound {
                continue;
            }
            let c = brick.rest_center;
            if c[0] >= bmin[0] - 0.35
                && c[0] <= bmax[0] + 0.35
                && c[1] >= bmin[1] - 0.35
                && c[1] <= bmax[1] + 0.35
                && c[2] >= bmin[2] - 0.35
                && c[2] <= bmax[2] + 0.35
            {
                let d = ((c[0] - locus_q[0]).powi(2)
                    + (c[1] - locus_q[1]).powi(2)
                    + (c[2] - locus_q[2]).powi(2))
                .sqrt();
                let j = hash_f32(brick.seed ^ 0xc011_a95e);
                brick.wave_index = wave_idx;
                brick.cascade_scheduled = true;
                brick.cascade_at = 0.0;
                brick.trigger_time = (0.06 + d * 0.12 + 0.06 * j).min(0.95);
                let out = 0.8 + 1.3 * j;
                brick.pending_vel = [
                    tx * out + (hash_f32(brick.seed ^ 0x31) - 0.5) * 0.8,
                    -0.35 - 0.65 * j,
                    tz * out + (hash_f32(brick.seed ^ 0x73) - 0.5) * 0.8,
                ];
                brick.pending_omega = [
                    tz * (2.6 + 2.4 * j) + (hash_f32(brick.seed ^ 0xa9) - 0.5) * 2.5,
                    (hash_f32(brick.seed ^ 0x5b) - 0.5) * 2.0,
                    -tx * (2.6 + 2.4 * j) + (hash_f32(brick.seed ^ 0xdd) - 0.5) * 2.5,
                ];
                brick.cleave_on_release = false;
                count += 1;
            }
        }
        // 2. Break remaining intact static panels (walls, roof slab, chimney)
        //    into coarse collapse chunks — skipping cells already carved.
        let existing_regions = self.regions.clone();
        for p in panels {
            let sx = p.max[0] - p.min[0];
            let sy = p.max[1] - p.min[1];
            let sz = p.max[2] - p.min[2];
            let is_roof = sy <= 0.45 && sx >= 2.0 && sz >= 2.0;
            let style = if is_roof {
                WallStyle::Roof
            } else if p.material.pattern == 3 {
                WallStyle::Brick
            } else if p.material.metallic > 0.5 {
                WallStyle::Metal
            } else if p.material.transmission > 0.05 {
                WallStyle::Glass
            } else {
                WallStyle::Plain
            };
            let law = self.laws.for_style(style);
            let plane = if sz <= sx { WallPlane::Z } else { WallPlane::X };
            let (nx, ny, nz) = if is_roof {
                (
                    (sx / 1.35).ceil().clamp(2.0, 5.0) as usize,
                    1usize,
                    (sz / 1.35).ceil().clamp(2.0, 4.0) as usize,
                )
            } else {
                (
                    (sx / 0.85).ceil().clamp(1.0, 4.0) as usize,
                    (sy / 0.72).ceil().clamp(1.0, 3.0) as usize,
                    (sz / 0.85).ceil().clamp(1.0, 4.0) as usize,
                )
            };
            for iz in 0..nz {
                let z0 = p.min[2] + sz * iz as f32 / nz as f32;
                let z1 = p.min[2] + sz * (iz + 1) as f32 / nz as f32;
                for iy in 0..ny {
                    let y0 = p.min[1] + sy * iy as f32 / ny as f32;
                    let y1 = p.min[1] + sy * (iy + 1) as f32 / ny as f32;
                    for ix in 0..nx {
                        let x0 = p.min[0] + sx * ix as f32 / nx as f32;
                        let x1 = p.min[0] + sx * (ix + 1) as f32 / nx as f32;
                        let center = [0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1)];
                        // Skip wall sub-chunks already covered by a carved region.
                        if !is_roof
                            && existing_regions.iter().any(|r| {
                                let (u, v, along) = match r.spec.plane {
                                    WallPlane::Z => (center[0], center[1], center[2]),
                                    WallPlane::X => (center[2], center[1], center[0]),
                                };
                                along >= r.spec.plane_min() - 0.12
                                    && along <= r.spec.plane_max() + 0.12
                                    && u >= r.u0
                                    && u <= r.u1
                                    && v >= r.v0
                                    && v <= r.v1
                            })
                        {
                            continue;
                        }
                        let seed = hash_u32(
                            (ix as u32).wrapping_mul(73856093)
                                ^ (iy as u32).wrapping_mul(19349663)
                                ^ (iz as u32).wrapping_mul(83492791)
                                ^ self.hits.wrapping_mul(0x9e37),
                        );
                        let j = hash_f32(seed);
                        let d = ((center[0] - locus_q[0]).powi(2)
                            + (center[1] - locus_q[1]).powi(2)
                            + (center[2] - locus_q[2]).powi(2))
                        .sqrt();
                        let albedo = if style == WallStyle::Brick {
                            brick_albedo(ix as i32 + iz as i32, iy as i32)
                        } else {
                            wall_section(style).albedo
                        };
                        let half = [
                            0.5 * (x1 - x0) * 0.96,
                            0.5 * (y1 - y0) * 0.96,
                            0.5 * (z1 - z0) * 0.96,
                        ];
                        let out = if is_roof { 1.4 + 1.1 * j } else { 0.8 + 1.2 * j };
                        self.bricks.push(BrickHolon {
                            center,
                            rest_center: center,
                            half,
                            plane,
                            style,
                            wave_index: wave_idx,
                            law,
                            grid_col: ix as i32,
                            grid_row: iy as i32,
                            anchor: false,
                            cascade_scheduled: true,
                            cascade_at: 0.0,
                            kick_at: 0.0,
                            quat: [0.0, 0.0, 0.0, 1.0],
                            vel: [0.0; 3],
                            omega: [0.0; 3],
                            albedo,
                            state: BrickState::Bound,
                            trigger_time: (if is_roof { 0.22 } else { 0.08 } + d * 0.12 + 0.06 * j).min(1.05),
                            age: 0.0,
                            pending_vel: [
                                tx * out + (hash_f32(seed ^ 0x31) - 0.5) * 0.7,
                                -0.30 - 0.5 * j,
                                tz * out + (hash_f32(seed ^ 0x73) - 0.5) * 0.7,
                            ],
                            pending_omega: [
                                tz * (2.2 + 2.0 * j) + (hash_f32(seed ^ 0xa9) - 0.5) * 1.8,
                                (hash_f32(seed ^ 0x5b) - 0.5) * 1.4,
                                -tx * (2.2 + 2.0 * j) + (hash_f32(seed ^ 0xdd) - 0.5) * 1.8,
                            ],
                            cleave_on_release: false,
                            contact_y: 0.0,
                            slope_x: 0.0,
                            slope_z: 0.0,
                            contact_assigned: false,
                            emission: 0.0,
                            seed,
                        });
                        count += 1;
                    }
                }
            }
        }
        // 3. Billowing collapse dust across the footprint (bounded ring).
        let center = [
            0.5 * (bmin[0] + bmax[0]),
            bmin[1] + 0.85,
            0.5 * (bmin[2] + bmax[2]),
        ];
        let dust_style = if panels.iter().any(|p| p.material.pattern == 3) {
            WallStyle::Brick
        } else {
            WallStyle::Plain
        };
        let dust_color = self.laws.dust_for_style(dust_style);
        let lateral = [-tz, 0.0, tx];
        let puffs: [([f32; 3], [f32; 3], f32, f32, f32, f32); 4] = [
            (
                [center[0] - tx * 0.85, center[1], center[2] - tz * 0.85],
                [-tx * 0.55, 0.28, -tz * 0.55],
                0.72,
                0.64,
                0.95,
                2.7,
            ),
            (
                [center[0] + tx * 0.85, center[1], center[2] + tz * 0.85],
                [tx * 0.60, 0.34, tz * 0.60],
                0.68,
                0.60,
                0.94,
                2.8,
            ),
            (
                [center[0] + lateral[0] * 0.95, center[1] + 0.30, center[2] + lateral[2] * 0.95],
                [lateral[0] * 0.38, 0.45, lateral[2] * 0.38],
                0.62,
                0.58,
                0.86,
                2.5,
            ),
            (
                [center[0], center[1] + 0.92, center[2]],
                [tx * 0.25, -0.10, tz * 0.25],
                0.80,
                0.74,
                1.05,
                3.1,
            ),
        ];
        for (k, (pos, vel, radius0, growth, density0, life)) in puffs.into_iter().enumerate() {
            self.dust.push(DustCloud {
                pos,
                vel,
                radius0,
                growth,
                density0,
                age: 0.0,
                life,
                color: dust_color,
                seed: hash_u32(self.hits ^ (k as u32 + 1) * 0x51a7),
            });
        }
        if self.dust.len() > MAX_SCATTER_PUFFS * 2 {
            let excess = self.dust.len() - MAX_SCATTER_PUFFS * 2;
            self.dust.drain(..excess);
        }
        // Ensure `gpu_fracture()` stays active even if no prior region existed.
        if self.regions.is_empty() {
            self.regions.push(CarvedRegion {
                spec: WallSpec {
                    plane: WallPlane::Z,
                    front: bmin[2],
                    inward: 1.0,
                    depth: BRICK_D,
                    u0: bmin[0],
                    u1: bmax[0],
                    v0: bmin[1],
                    v1: bmax[1],
                    style: dust_style,
                    portal_cut: false,
                },
                u0: bmin[0],
                u1: bmax[0],
                v0: bmin[1],
                v1: bmax[1],
            });
        }
        self.last_cascade_clock = self.clock;
        self.lifecycle.wake();
        self.assign_pending_contacts();
        self.gpu_generation = self.gpu_generation.wrapping_add(1);
        self.generation = self.generation.wrapping_add(1);
        self.dirty = true;
        count
    }

    fn rebuild_settled_panels(&mut self) {
        use super::scene::{ROOM_MAX, ROOM_MIN};
        self.settled_panels.clear();
        for record in self.residuals.rubble() {
            let Some(template) = self.rubble_templates.get(record.template_id as usize) else {
                continue;
            };
            let (min, max) = residual_aabb(record, template);
            let cx = 0.5 * (min[0] + max[0]);
            let cz = 0.5 * (min[2] + max[2]);
            let inside_room = cx >= ROOM_MIN[0]
                && cx <= ROOM_MAX[0]
                && cz >= ROOM_MIN[2]
                && cz <= ROOM_MAX[2];
            let (mut lo, mut hi) = (min, max);
            if inside_room {
                for axis in 0..3 {
                    lo[axis] = min[axis].max(ROOM_MIN[axis]);
                    hi[axis] = max[axis].min(ROOM_MAX[axis]);
                }
            } else {
                let ground = floor_for_pos(cx, cz);
                if lo[1] < ground {
                    let lift = ground - lo[1];
                    lo[1] += lift;
                    hi[1] += lift;
                }
            }
            if (0..3).any(|axis| hi[axis] - lo[axis] < 1.0e-3) {
                continue;
            }
            // Share canonical wall materials instead of minting a unique
            // material slot per settled brick; exterior rubble stays visible
            // where it landed on the terrace/plinth.
            let section = wall_section(template.style);
            let mut panel = Panel::new(
                lo,
                hi,
                PanelKind::Plain,
                section.albedo,
                section.accent,
                section.pattern_scale,
            );
            panel.material = section;
            panel.solid = true;
            self.settled_panels.push(panel);
        }
        self.static_generation = self.static_generation.wrapping_add(1);
    }

    /// Re-enfold every settled brick into a compact `RubbleRecord` (+ template)
    /// and static panels, freeing its active dynamic slot.
    fn re_enfold_settled(&mut self) -> usize {
        let mut removed = 0usize;
        let mut index = 0usize;
        while index < self.bricks.len() {
            if self.bricks[index].state != BrickState::Settled {
                index += 1;
                continue;
            }
            let brick = self.bricks.remove(index);
            let wave = self.wave_seeds.get(brick.wave_index as usize);
            // Match the exact closed-form GPU landing pose (zero snap on re-enfold).
            let (settled_pos, settled_quat) = settled_pose_matching_gpu(&brick, wave);
            let template_id = self.rubble_templates.len() as u32;
            self.rubble_templates.push(RubbleTemplate {
                half: brick.half,
                style: brick.style,
                law: brick.law,
                plane: brick.plane,
                grid_col: brick.grid_col,
                grid_row: brick.grid_row,
                seed: brick.seed,
                albedo: brick.albedo,
                wave_index: brick.wave_index,
                cascade_at: brick.cascade_at,
                kick_at: brick.kick_at,
                contact_y: brick.contact_y,
                slope_x: brick.slope_x,
                slope_z: brick.slope_z,
            });
            let material_id = match brick.style {
                WallStyle::Brick => 0,
                WallStyle::ShellBrick => 1,
                WallStyle::Plain => 2,
                WallStyle::Metal => 3,
                WallStyle::Glass => 4,
                WallStyle::Roof => 5,
            };
            self.residuals.push_rubble(RubbleRecord {
                template_id,
                pose: [
                    settled_pos[0],
                    settled_pos[1],
                    settled_pos[2],
                    settled_quat[0],
                    settled_quat[1],
                    settled_quat[2],
                    settled_quat[3],
                ],
                rest_p: brick.rest_center,
                material_id,
            });
            removed += 1;
        }
        if removed > 0 {
            self.rebuild_settled_panels();
            self.gpu_generation = self.gpu_generation.wrapping_add(1);
            self.generation = self.generation.wrapping_add(1);
            self.dirty = true;
        }
        removed
    }

    /// Re-contact settled rubble: remove matching compact residuals from storage
    /// and unfold the bricks back into the active dynamic ring with a kick.
    pub fn unfold_rubble_at(
        &mut self,
        position: [f32; 3],
        direction: [f32; 3],
        speed: f32,
    ) -> usize {
        if self.residuals.rubble_len() == 0 {
            return 0;
        }
        let mut matches: Vec<(f32, usize)> = Vec::new();
        for (index, record) in self.residuals.rubble().iter().enumerate() {
            let Some(template) = self.rubble_templates.get(record.template_id as usize) else {
                continue;
            };
            let (min, max) = residual_aabb(record, template);
            let dx = position[0].clamp(min[0], max[0]) - position[0];
            let dy = position[1].clamp(min[1], max[1]) - position[1];
            let dz = position[2].clamp(min[2], max[2]) - position[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= 0.80 * 0.80 {
                matches.push((d2, index));
            }
        }
        if matches.is_empty() {
            return 0;
        }
        matches.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut chosen: Vec<usize> = matches.iter().take(6).map(|(_, i)| *i).collect();
        chosen.sort_unstable_by(|a, b| b.cmp(a));
        let dlen = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-6);
        let dir = [direction[0] / dlen, direction[1] / dlen, direction[2] / dlen];
        let mut unfolded = 0usize;
        let hit_seed = self.hits.wrapping_mul(0x9e37_79b9);
        // Bind kicked rubble to a wave seed carrying its actual terrain floor
        // height rather than hardcoded `wave_index = 0` (interior floor y=0).
        let kick_floor = floor_for_pos(position[0], position[2]);
        let kick_wave_idx = self.wave_seeds.len() as u32;
        self.wave_seeds.push(WaveSeedGpu {
            origin_energy: [position[0], position[1], position[2], speed],
            dir_t0: [dir[0], dir[1], dir[2], self.clock],
            material_seed: [0.0, f32::from_bits(hit_seed), 0.0, 0.0],
            params: [9.2, 9.81, kick_floor, 0.0],
        });
        for index in chosen {
            let Some(record) = self.residuals.remove_rubble(index) else {
                continue;
            };
            let Some(template) = self.rubble_templates.get(record.template_id as usize).copied()
            else {
                continue;
            };
            let center = [record.pose[0], record.pose[1], record.pose[2]];
            let quat = [record.pose[3], record.pose[4], record.pose[5], record.pose[6]];
            let j = hash_f32(template.seed ^ hit_seed ^ index as u32);
            self.bricks.push(BrickHolon {
                center,
                rest_center: center,
                half: template.half,
                plane: template.plane,
                style: template.style,
                wave_index: kick_wave_idx,
                law: template.law,
                grid_col: template.grid_col,
                grid_row: template.grid_row,
                anchor: false,
                cascade_scheduled: false,
                cascade_at: 0.0,
                kick_at: self.clock,
                quat,
                vel: [
                    dir[0] * speed * 0.22 + (hash_f32(template.seed ^ 0x31) - 0.5) * 0.9,
                    1.35 + 1.35 * j + dir[1] * speed * 0.10,
                    dir[2] * speed * 0.22 + (hash_f32(template.seed ^ 0x73) - 0.5) * 0.9,
                ],
                omega: [
                    (hash_f32(template.seed ^ 0xa9) - 0.5) * 6.0,
                    (hash_f32(template.seed ^ 0x5b) - 0.5) * 3.0,
                    (hash_f32(template.seed ^ 0xdd) - 0.5) * 6.0,
                ],
                albedo: template.albedo,
                state: BrickState::Free,
                trigger_time: f32::INFINITY,
                age: 0.0,
                pending_vel: [0.0; 3],
                pending_omega: [0.0; 3],
                cleave_on_release: false,
                contact_y: 0.0,
                slope_x: 0.0,
                slope_z: 0.0,
                contact_assigned: false,
                emission: 0.14,
                seed: template.seed,
            });
            unfolded += 1;
            if unfolded == 1 {
                let color = self.laws.dust_for_style(template.style);
                let cloud_seed = hash_u32(hit_seed ^ index as u32 ^ 0x51a7_0f0f);
                self.dust.push(DustCloud {
                    pos: [center[0], center[1] + 0.15, center[2]],
                    vel: [0.0, 0.35, 0.0],
                    radius0: 0.24,
                    growth: 0.30,
                    density0: 0.45,
                    age: 0.0,
                    life: 1.15,
                    color,
                    seed: cloud_seed,
                });
                if self.dust.len() > MAX_SCATTER_PUFFS * 2 {
                    let excess = self.dust.len() - MAX_SCATTER_PUFFS * 2;
                    self.dust.drain(..excess);
                }
            }
        }
        if unfolded > 0 {
            self.hits = self.hits.wrapping_add(1);
            self.lifecycle.wake();
            self.last_cascade_clock = self.clock;
            self.assign_pending_contacts();
            self.rebuild_settled_panels();
            self.gpu_generation = self.gpu_generation.wrapping_add(1);
            self.generation = self.generation.wrapping_add(1);
            self.dirty = true;
        }
        unfolded
    }

    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        self.clock += dt;
        let mut any_moved = false;
        let mut released_any = false;
        let mut cascade_released = false;
        let mut cleaved: Vec<BrickHolon> = Vec::new();
        for wave in &mut self.waves {
            wave.age += dt;
        }

        // 1. Check active-information wave front glow & unlock scheduled bricks.
        for brick in &mut self.bricks {
            if brick.state != BrickState::Bound {
                continue;
            }
            let mut glow = 0.0f32;
            for wave in &self.waves {
                if wave.plane != brick.plane {
                    continue;
                }
                let bp = match wave.plane {
                    WallPlane::Z => brick.center[2],
                    WallPlane::X => brick.center[0],
                };
                if (bp - wave.center_plane).abs() > 0.45 {
                    continue;
                }
                let rx = match wave.plane {
                    WallPlane::Z => brick.center[0] - wave.origin[0],
                    WallPlane::X => brick.center[2] - wave.origin[0],
                };
                let ry = brick.center[1] - wave.origin[1];
                let d = ((rx * brick.law.radial[0]) * (rx * brick.law.radial[0])
                    + (ry * brick.law.radial[1]) * (ry * brick.law.radial[1]))
                    .sqrt();
                let front = wave.age * wave.speed;
                let band = (d - front).abs();
                if band < 0.36 && wave.age < 0.42 {
                    let w = 1.0 - band / 0.36;
                    let fade = (1.0 - wave.age / 0.42).max(0.0);
                    glow = glow.max(w * w * fade * 0.55);
                }
            }
            if (glow - brick.emission).abs() > 0.01 {
                brick.emission = glow;
                any_moved = true;
            }
            if brick.trigger_time.is_finite() {
                brick.trigger_time -= dt;
                if brick.trigger_time <= 0.0 {
                    brick.state = BrickState::Free;
                    brick.trigger_time = f32::INFINITY;
                    brick.vel = brick.pending_vel;
                    brick.omega = brick.pending_omega;
                    brick.age = 0.0;
                    brick.emission = 0.14;
                    any_moved = true;
                    released_any = true;
                    if brick.cascade_scheduled {
                        brick.cascade_at = self.clock;
                        cascade_released = true;
                    }

                    // Core bricks cleave cleanly into 2 chipped half-bricks so
                    // the breach core feels shattered rather than purely whole blocks.
                    let split_axis = if brick.half[0] >= brick.half[2] { 0usize } else { 2usize };
                    if brick.cleave_on_release && brick.half[split_axis] > 0.12 {
                        let h = brick.half[split_axis];
                        let split_c = h * (0.42 + 0.18 * hash_f32(brick.seed ^ 0x99));
                        let left_h = split_c - 0.004;
                        let right_h = h - split_c - 0.004;
                        if left_h > 0.05 && right_h > 0.05 {
                            let orig_c = brick.center[split_axis];
                            let orig_rc = brick.rest_center[split_axis];
                            let mut shard = *brick;
                            brick.half[split_axis] = left_h;
                            let dl = (brick.half[split_axis] + 0.008) * 0.5;
                            brick.center[split_axis] = orig_c - dl;
                            brick.rest_center[split_axis] = orig_rc - dl;
                            brick.vel[split_axis] -= 0.7;
                            shard.half[split_axis] = right_h;
                            let dr = (shard.half[split_axis] + 0.008) * 0.5;
                            shard.center[split_axis] = orig_c + dr;
                            shard.rest_center[split_axis] = orig_rc + dr;
                            shard.vel[split_axis] += 0.85;
                            shard.vel[1] += 0.45;
                            shard.omega[0] += 2.2;
                            shard.omega[2] -= 2.4;
                            shard.cleave_on_release = false;
                            shard.seed = hash_u32(brick.seed ^ 0xdead_beef);
                            shard.albedo = shard.albedo.map(|c| (c * 0.86).max(0.05));
                            cleaved.push(shard);
                            self.cleaved_events = self.cleaved_events.wrapping_add(1);
                            brick.contact_assigned = false;
                            if let Some(last) = cleaved.last_mut() {
                                last.contact_assigned = false;
                            }
                        }
                        brick.cleave_on_release = false;
                    }
                }
            }
        }
        let had_cleaved = !cleaved.is_empty();
        self.bricks.extend(cleaved);
        if cascade_released {
            self.last_cascade_clock = self.clock;
        }
        if had_cleaved || cascade_released {
            self.gpu_generation = self.gpu_generation.wrapping_add(1);
        }
        if released_any {
            self.detach_unsupported();
            any_moved = true;
        }
        if released_any || had_cleaved {
            self.assign_pending_contacts();
        }

        // 2. Integrate free 3D bricks with analytic floor bounce & broad-face settle.
        for brick in &mut self.bricks {
            if brick.state != BrickState::Free {
                continue;
            }
            any_moved = true;
            brick.age += dt;
            let law = brick.law;
            let flash = law.fracture[3] * (-brick.age * 2.5).exp();
            brick.emission = (0.14 * (1.0 - brick.age * 2.8).clamp(0.0, 1.0)).max(flash);
            brick.vel[1] -= 9.81 * law.motion[0] * dt;
            let drag = (-law.motion[1].max(0.0) * dt).exp();
            brick.vel[0] *= drag;
            brick.vel[2] *= drag;
            brick.center[0] += brick.vel[0] * dt;
            brick.center[1] += brick.vel[1] * dt;
            brick.center[2] += brick.vel[2] * dt;
            brick.quat = quat_integrate(brick.quat, brick.omega, dt);

            // Keep rubble inside the room side walls when inside the hall;
            // exterior terrace rubble tumbles freely over the heightfield.
            let inside_hall = brick.rest_center[2] <= 24.0
                && brick.rest_center[0] >= -8.0
                && brick.rest_center[0] <= 8.0;
            if inside_hall {
                if brick.center[0] < -7.75 {
                    brick.center[0] = -7.75;
                    brick.vel[0] = -brick.vel[0] * 0.35;
                }
                if brick.center[2] > 23.65 {
                    brick.center[2] = 23.65;
                    brick.vel[2] = -brick.vel[2] * 0.32;
                }
            }

            // Analytic floor/terrain contact using rotated box lowest extent `hy`.
            let floor_y = if inside_hall {
                0.0
            } else {
                floor_for_pos(brick.center[0], brick.center[2])
            };
            let basis = quat_basis(brick.quat);
            let hy = basis[0][1].abs() * brick.half[0]
                + basis[1][1].abs() * brick.half[1]
                + basis[2][1].abs() * brick.half[2];
            if brick.center[1] - hy < floor_y {
                brick.center[1] = floor_y + hy;
                if brick.vel[1] < 0.0 {
                    if brick.vel[1].abs() > 0.75 {
                        brick.vel[1] = -brick.vel[1] * 0.26;
                        brick.vel[0] *= 0.64;
                        brick.vel[2] *= 0.64;
                        brick.omega[0] *= 0.56;
                        brick.omega[1] *= 0.56;
                        brick.omega[2] *= 0.56;
                    } else {
                        brick.vel[1] = 0.0;
                        brick.vel[0] *= 0.72;
                        brick.vel[2] *= 0.72;
                        brick.omega[0] *= 0.65;
                        brick.omega[1] *= 0.65;
                        brick.omega[2] *= 0.65;
                        // Gentle flattening torque pulls settled bricks onto a broad face.
                        let tilt_x = basis[1][1];
                        if tilt_x.abs() < 0.96 {
                            brick.quat[0] *= 0.88;
                            brick.quat[2] *= 0.88;
                            brick.quat = quat_norm(brick.quat);
                        }
                    }
                }
                let speed2 = brick.vel[0] * brick.vel[0]
                    + brick.vel[1] * brick.vel[1]
                    + brick.vel[2] * brick.vel[2];
                let spin2 = brick.omega[0] * brick.omega[0]
                    + brick.omega[1] * brick.omega[1]
                    + brick.omega[2] * brick.omega[2];
                // Wait until the closed-form GPU shard has completed both
                // flight AND its 0.35 s flat-blend before re-enfolding to a
                // static Panel — zero mid-air pop or teleport.
                let wave = self.wave_seeds.get(brick.wave_index as usize);
                let (settled_pos, settled_quat, done_elapsed) =
                    settled_state_matching_gpu(brick, wave);
                let gpu_elapsed = if brick.kick_at > 0.0 {
                    self.clock - brick.kick_at
                } else if brick.cascade_at > 0.0 {
                    self.clock - brick.cascade_at
                } else {
                    brick.age
                };
                if speed2 < 0.04
                    && spin2 < 0.16
                    && brick.age > 0.45
                    && (gpu_elapsed >= done_elapsed || brick.age > 3.5)
                {
                    brick.vel = [0.0; 3];
                    brick.omega = [0.0; 3];
                    brick.emission = 0.0;
                    brick.center = settled_pos;
                    brick.quat = settled_quat;
                    brick.state = BrickState::Settled;
                }
            }
        }

        // 2b. Bounded sedimentation: settled bricks re-enfold into compact
        // ResidualStore records + static panels/Holons, freeing dynamic slots.
        let settled_count = self
            .bricks
            .iter()
            .filter(|b| b.state == BrickState::Settled)
            .count();
        let free_count = self
            .bricks
            .iter()
            .filter(|b| b.state == BrickState::Free)
            .count();
        if settled_count > 0
            && (free_count == 0
                || settled_count >= MAX_ACTIVE_DEBRIS
                || free_count + settled_count >= MAX_ACTIVE_DEBRIS)
        {
            self.re_enfold_settled();
            any_moved = true;
        }

        // 3. Advect bounded analytic dust plumes (no mote geometry).
        if !self.dust.is_empty() {
            any_moved = true;
            for cloud in &mut self.dust {
                cloud.age += dt;
                cloud.pos[0] += cloud.vel[0] * dt;
                cloud.pos[1] += cloud.vel[1] * dt;
                cloud.pos[2] += cloud.vel[2] * dt;
                let drag = (-1.1 * dt).exp();
                cloud.vel[0] *= drag;
                cloud.vel[2] *= drag;
                cloud.vel[1] = cloud.vel[1] * (-0.6 * dt).exp() + 0.10 * dt;
            }
            self.dust.retain(|p| p.age < p.life);
        }

        self.waves.retain(|w| w.age < 0.55);
        let active = !self.waves.is_empty()
            || !self.dust.is_empty()
            || self.bricks.iter().any(|b| b.state == BrickState::Free);
        if active {
            self.settled_clock = self.clock;
        }
        let _refolded = self.lifecycle.tick(active, dt);
        if any_moved {
            self.generation = self.generation.wrapping_add(1);
            self.dirty = true;
        }
    }

    /// Build the closed-form GPU fracture section for **both** active bricks
    /// (`Bound` + `Free`) **and** re-enfolded residual rubble (`ResidualStore`).
    /// One representation owns both unfolded and settled states so settling
    /// produces zero position, rotation, shape, or `fresh_cut` snap. When idle
    /// (`active == false`), `clock_t` freezes at `settled_clock` so GPU compute
    /// drops to zero while the exact resting triangles remain resident.
    pub fn gpu_fracture(&self, mats: MasonryMaterials) -> Option<GpuFractureSection> {
        if self.regions.is_empty()
            || (self.bricks.is_empty() && self.residuals.rubble_len() == 0)
            || self.wave_seeds.is_empty()
        {
            return None;
        }
        let mut shards = Vec::with_capacity(self.bricks.len() + self.residuals.rubble_len());
        let mut laws: Vec<FractureLawGpu> = Vec::new();
        let mut push_shard = |rest_center: [f32; 3],
                              half: [f32; 3],
                              plane: WallPlane,
                              style: WallStyle,
                              law: FractureLawGpu,
                              seed: u32,
                              wave_index: u32,
                              albedo: [f32; 3],
                              cascade_at: f32,
                              kick_at: f32,
                              contact_y: f32,
                              slope_x: f32,
                              slope_z: f32| {
            let slot = match style {
                WallStyle::Brick => mats.brick,
                WallStyle::ShellBrick => mats.shell,
                WallStyle::Plain => mats.plain,
                WallStyle::Metal => mats.metal,
                WallStyle::Glass => mats.glass,
                WallStyle::Roof => mats.roof,
            };
            let law_index = if let Some(index) = laws.iter().position(|l| *l == law) {
                index as f32
            } else {
                laws.push(law);
                (laws.len() - 1) as f32
            };
            let encoded = slot.map_or(-1.0, |idx| -2.0 - idx as f32);
            let plane_slope = pack_plane_slope(plane, slope_x, slope_z);
            let mode_clock = if kick_at > 0.0 {
                -(kick_at + 1.5)
            } else if cascade_at > 0.0 {
                cascade_at + 1.0
            } else {
                0.0
            };
            shards.push(ShardTemplateGpu {
                rest: [rest_center[0], rest_center[1], rest_center[2], contact_y],
                half: [half[0], half[1], half[2], plane_slope],
                params: [encoded, f32::from_bits(seed), wave_index as f32, law_index],
                albedo: [albedo[0], albedo[1], albedo[2], mode_clock],
            });
        };
        for brick in &self.bricks {
            let (contact_y, sx, sz) = if brick.contact_assigned {
                (brick.contact_y, brick.slope_x, brick.slope_z)
            } else {
                (
                    self.base_floor_at(brick.rest_center[0], brick.rest_center[2]),
                    0.0,
                    0.0,
                )
            };
            push_shard(
                brick.rest_center,
                brick.half,
                brick.plane,
                brick.style,
                brick.law,
                brick.seed,
                brick.wave_index,
                brick.albedo,
                brick.cascade_at,
                brick.kick_at,
                contact_y,
                sx,
                sz,
            );
        }
        // Re-enfolded residual rubble stays in the exact same GPU template
        // form: zero conversion to mismatched axis-aligned Panels on settle.
        for record in self.residuals.rubble() {
            let Some(template) = self.rubble_templates.get(record.template_id as usize) else {
                continue;
            };
            push_shard(
                record.rest_p,
                template.half,
                template.plane,
                template.style,
                template.law,
                template.seed,
                template.wave_index,
                template.albedo,
                template.cascade_at,
                template.kick_at,
                template.contact_y,
                template.slope_x,
                template.slope_z,
            );
        }
        let latest_t0 = self
            .wave_seeds
            .iter()
            .map(|w| w.dir_t0[3])
            .fold(f32::NEG_INFINITY, f32::max);
        let active = !latest_t0.is_finite()
            || self.clock - latest_t0 < 2.6
            || self.clock - self.last_cascade_clock < 2.6
            || self.bricks.iter().any(|b| b.state == BrickState::Free);
        let clock_t = if active { self.clock } else { self.settled_clock };
        Some(GpuFractureSection {
            waves: self.wave_seeds.clone(),
            shards,
            laws,
            clock_t,
            active,
            generation: self.gpu_generation,
        })
    }

    /// Active volumetric dust plumes projected into the local scatter chart.
    /// At most `MAX_SCATTER_PUFFS` newest clouds; analytic density, no motes.
    pub fn dust_puffs(&self) -> Vec<ScatterPuff> {
        self.dust
            .iter()
            .rev()
            .take(MAX_SCATTER_PUFFS)
            .map(|p| {
                let t = (p.age / p.life).clamp(0.0, 1.0);
                let fade = 1.0 - t;
                ScatterPuff {
                    center: p.pos,
                    radius: p.radius0 + p.growth * p.age,
                    density: p.density0 * fade * fade * (0.86 + 0.14 * hash_f32(p.seed ^ 0x5a5a)),
                    albedo: p.color,
                }
            })
            .filter(|p| p.density > 0.01)
            .collect()
    }

    /// Pack all 3D bricks (Bound + Free + Settled) into a single `DynamicPiece`.
    /// Each style selects its matching synthetic material slot (`MasonryMaterials`)
    /// and stores rest-space corners in `corner_normals` (`corner0.w == 2.0`) so
    /// unfolded bricks blend seamlessly with their host static wall.
    pub fn dynamic_piece(&mut self, mats: MasonryMaterials) -> DynamicPiece {
        let mut tris = Vec::with_capacity(self.bricks.len() * 12);
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for brick in &self.bricks {
            let mat = match brick.style {
                WallStyle::Brick => mats.brick,
                WallStyle::ShellBrick => mats.shell,
                WallStyle::Plain => mats.plain,
                WallStyle::Metal => mats.metal,
                WallStyle::Glass => mats.glass,
                WallStyle::Roof => mats.roof,
            };
            let normal_w = mat.map_or(-1.0, |idx| -2.0 - idx as f32);
            let use_rest = mat.is_some();
            let basis = quat_basis(brick.quat);
            let [hx, hy, hz] = brick.half;
            let c = brick.center;
            let rc = brick.rest_center;
            let corner = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
                [
                    c[0] + basis[0][0] * sx * hx + basis[1][0] * sy * hy + basis[2][0] * sz * hz,
                    c[1] + basis[0][1] * sx * hx + basis[1][1] * sy * hy + basis[2][1] * sz * hz,
                    c[2] + basis[0][2] * sx * hx + basis[1][2] * sy * hy + basis[2][2] * sz * hz,
                ]
            };
            let rest_corner = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
                [rc[0] + sx * hx, rc[1] + sy * hy, rc[2] + sz * hz]
            };
            let v = [
                corner(-1.0, -1.0, -1.0), // 0
                corner(1.0, -1.0, -1.0),  // 1
                corner(1.0, 1.0, -1.0),   // 2
                corner(-1.0, 1.0, -1.0),  // 3
                corner(-1.0, -1.0, 1.0),  // 4
                corner(1.0, -1.0, 1.0),   // 5
                corner(1.0, 1.0, 1.0),    // 6
                corner(-1.0, 1.0, 1.0),   // 7
            ];
            let rv = [
                rest_corner(-1.0, -1.0, -1.0),
                rest_corner(1.0, -1.0, -1.0),
                rest_corner(1.0, 1.0, -1.0),
                rest_corner(-1.0, 1.0, -1.0),
                rest_corner(-1.0, -1.0, 1.0),
                rest_corner(1.0, -1.0, 1.0),
                rest_corner(1.0, 1.0, 1.0),
                rest_corner(-1.0, 1.0, 1.0),
            ];
            for p in &v {
                for a in 0..3 {
                    bmin[a] = bmin[a].min(p[a]);
                    bmax[a] = bmax[a].max(p[a]);
                }
            }
            // Outward face quads `(i0, i1, i2, i3, local_normal_axis, sign, shade)`.
            let faces: [([usize; 4], usize, f32, f32); 6] = [
                ([0, 3, 2, 1], 2, -1.0, 1.00), // front (-z facing main hall)
                ([4, 5, 6, 7], 2, 1.0, 0.96),  // back (+z facing golden room)
                ([0, 4, 7, 3], 0, -1.0, 0.84), // left (-x cut end-cap)
                ([1, 2, 6, 5], 0, 1.0, 0.84),  // right (+x cut end-cap)
                ([3, 7, 6, 2], 1, 1.0, 0.92),  // top (+y bed face)
                ([0, 1, 5, 4], 1, -1.0, 0.72), // bottom (-y bed face)
            ];
            for (idx, axis, sign, shade) in faces {
                let n = [
                    basis[axis][0] * sign,
                    basis[axis][1] * sign,
                    basis[axis][2] * sign,
                ];
                let col = [
                    brick.albedo[0] * shade,
                    brick.albedo[1] * shade,
                    brick.albedo[2] * shade,
                ];
                let em = brick.emission;
                for tri in [[idx[0], idx[1], idx[2]], [idx[0], idx[2], idx[3]]] {
                    let p0 = v[tri[0]];
                    let p1 = v[tri[1]];
                    let p2 = v[tri[2]];
                    let corner_normals = if use_rest {
                        let r0 = rv[tri[0]];
                        let r1 = rv[tri[1]];
                        let r2 = rv[tri[2]];
                        [
                            [r0[0], r0[1], r0[2], 2.0],
                            [r1[0], r1[1], r1[2], 0.0],
                            [r2[0], r2[1], r2[2], 0.0],
                        ]
                    } else {
                        [[0.0; 4]; 3]
                    };
                    tris.push(ObservedTriangle {
                        p0: [p0[0], p0[1], p0[2], 0.0],
                        p1: [p1[0], p1[1], p1[2], 0.0],
                        p2: [p2[0], p2[1], p2[2], -1.0],
                        normal: [n[0], n[1], n[2], normal_w],
                        albedo: [col[0], col[1], col[2], em],
                        uv0: [0.0; 4],
                        uv1: [0.0; 4],
                        uv2: [0.0; 4],
                        corner_normals,
                    });
                }
            }
        }
        self.dirty = false;
        DynamicPiece {
            body: 0x3000_0000_0000_0000,
            key: 0x3000_0000_0000_0000,
            triangles: tris,
            bounds_min: bmin,
            bounds_max: bmax,
            generation: self.generation,
        }
    }
}

impl Default for MasonryBay {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masonry_bay_builds_running_bond_lattice_and_breaches_into_settling_3d_bricks() {
        let mut bay = MasonryBay::new();
        assert!(bay.is_empty(), "lazy carver starts fully enfolded");
        assert_eq!(bay.bound_count(), 0);
        let scheduled = bay.strike([-6.0, 1.85, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0);
        assert!(scheduled >= 12, "expected radial breach to schedule >= 12 bricks, got {scheduled}");
        assert_eq!(bay.regions.len(), 1, "impact lazily unfolded one local patch");
        let created = bay.bricks.len();
        assert!(created >= 60, "expected >= 60 local running-bond bricks, got {created}");
        for _ in 0..240 {
            bay.step(1.0 / 120.0);
        }
        assert!(bay.bound_count() < created);
        assert!(bay.cleaved_count() > 0, "core bricks should cleave into half-bricks");
        assert!(
            bay.residual_count() >= 6,
            "bricks should settle and re-enfold into residual rubble"
        );
        assert!(
            bay.bricks
                .iter()
                .all(|b| b.center[1] >= 0.04 && b.center.iter().all(|v| v.is_finite()))
        );
        assert!(
            bay.residual_rubble()
                .iter()
                .all(|r| r.rest_p.iter().all(|v| v.is_finite()))
        );
        let piece = bay.dynamic_piece(MasonryMaterials {
            brick: Some(3),
            ..Default::default()
        });
        assert_eq!(piece.triangles.len(), bay.bricks.len() * 12);
        assert_eq!(piece.triangles[0].corner_normals[0][3], 2.0);
        assert_eq!(piece.triangles[0].normal[3], -5.0);
    }

    #[test]
    fn masonry_cleavage_law_is_shared_by_cpu_schedule_and_gpu_templates() {
        use rheo_dzog::material::MaterialSection;
        let drywall = FractureLawGpu::from_material(&MaterialSection {
            pattern: 2,
            ..Default::default()
        });
        let mut brick_bay = MasonryBay::new();
        let brick_scheduled = brick_bay.strike([-2.5, 2.0, 23.9], [0.0, 0.0, 1.0], 26.0);
        let mut bay = MasonryBay::new();
        bay.set_laws(CleavageLaws {
            brick: FractureLawGpu::default(),
            shell: FractureLawGpu::default(),
            plain: drywall,
            ..Default::default()
        });
        let scheduled = bay.strike([-2.5, 2.0, 23.9], [0.0, 0.0, 1.0], 26.0);
        assert!(
            scheduled > 0 && scheduled < brick_scheduled,
            "drywall punch-through must be smaller than a brick breach: {scheduled} vs {brick_scheduled}"
        );
        assert!(
            bay.bricks
                .iter()
                .all(|b| b.style == WallStyle::Plain && b.law == drywall),
            "plain-wall bricks carry the drywall law"
        );
        let gpu = bay
            .gpu_fracture(MasonryMaterials::default())
            .expect("gpu fracture");
        assert_eq!(gpu.laws, vec![drywall]);
        assert!(gpu.shards.iter().all(|s| s.params[3] == 0.0));
    }

    #[test]
    fn masonry_dust_is_bounded_volumetric_puffs_with_material_colors() {
        let mut bay = MasonryBay::new();
        let laws = CleavageLaws::default();
        let expected = laws.dust_brick;
        bay.set_laws(laws);
        assert!(bay.dust_puffs().is_empty());
        bay.strike([-6.0, 1.85, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0);
        let puffs = bay.dust_puffs();
        assert_eq!(puffs.len(), 2);
        assert!(
            puffs
                .iter()
                .all(|p| p.density > 0.0 && p.radius >= 0.2 && p.albedo == expected)
        );
        let before = puffs[0];
        for _ in 0..30 {
            bay.step(1.0 / 120.0);
        }
        let later = bay.dust_puffs();
        assert!(later[0].radius > before.radius);
        assert!(later[0].density < before.density);
        // Many rapid impacts keep the ring bounded (O(1) puff count).
        for hit in 0..12 {
            let x = -6.0 + hit as f32 * 0.15;
            bay.strike([x, 1.85, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0);
        }
        assert!(bay.dust.len() <= MAX_SCATTER_PUFFS * 2);
        assert!(bay.dust_puffs().len() <= MAX_SCATTER_PUFFS);
        for _ in 0..320 {
            bay.step(1.0 / 120.0);
        }
        assert!(
            bay.dust_puffs().is_empty(),
            "dust re-enfolds after its lifetime"
        );
    }

    #[test]
    fn structural_support_flood_fill_detaches_upper_span_after_cut() {
        let mut laws = CleavageLaws::default();
        // Narrow wave threshold so only the cut strip releases from the wave;
        // the upper span must fall because the support flood-fill loses its
        // path to the ground anchors.
        laws.brick = FractureLawGpu {
            fracture: [0.26, 0.04, 0.0, 0.0],
            ..laws.brick
        };
        let mut bay = MasonryBay::new();
        bay.set_laws(laws);
        // First strike opens the region; the rest cut a horizontal slit across
        // its full 3.52 m width near the base.
        let mut cut = bay.strike([0.0, 2.25, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0);
        for i in 0..17 {
            let x = -1.7 + i as f32 * 0.21;
            cut += bay.strike([x, 2.25, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0);
        }
        assert!(cut >= 12, "cut strip scheduled bricks: {cut}");
        assert!(!bay.ground_anchors().is_empty(), "bottom course anchors");
        let mut cascade_seen = false;
        let mut gpu_collapse = false;
        for _ in 0..220 {
            bay.step(1.0 / 120.0);
            cascade_seen |= bay.bricks.iter().any(|b| b.cascade_at > 0.0);
            if !gpu_collapse && bay.bricks.iter().any(|b| b.cascade_at > 0.0) {
                if let Some(gpu) = bay.gpu_fracture(MasonryMaterials::default()) {
                    gpu_collapse = gpu.shards.iter().any(|s| s.albedo[3] > 0.5);
                }
            }
        }
        assert!(cascade_seen, "upper span must detach through support flood-fill");
        assert!(gpu_collapse, "GPU carries collapse release clock");
        let dropped = bay
            .residual_rubble()
            .iter()
            .filter(|r| r.rest_p[1] > 2.6 && r.pose[1] < r.rest_p[1] - 0.2)
            .count();
        assert!(
            dropped >= 8,
            "upper span should fall and re-enfold as settled rubble: {dropped}"
        );
        let anchors_bound = bay
            .bricks
            .iter()
            .filter(|b| b.anchor && b.state == BrickState::Bound)
            .count();
        assert!(anchors_bound > 0, "bottom anchors remain seated");
        let gpu = bay
            .gpu_fracture(MasonryMaterials::default())
            .expect("gpu fracture");
        assert!(gpu.shards.iter().all(|s| {
            let bits = s.half[3].to_bits();
            bits == 0 || (bits & 1) == 0
        }));
    }

    #[test]
    fn bounded_sedimentation_and_reunfolding_survive_fifty_destructions() {
        let mut bay = MasonryBay::new();
        let mut first_shards = 0usize;
        let mut last_shards = 0usize;
        let mut peak_active = 0usize;
        for cycle in 0..50 {
            if cycle == 0 {
                assert!(bay.strike([-6.0, 1.85, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0) > 0);
            } else {
                let target = bay
                    .residual_rubble()
                    .first()
                    .map(|record| [record.pose[0], record.pose[1], record.pose[2]])
                    .expect("residual rubble to unfold");
                assert!(
                    bay.unfold_rubble_at(target, [0.0, 1.0, 0.0], 14.0) > 0,
                    "cycle {cycle} should unfold settled rubble"
                );
            }
            for _ in 0..600 {
                bay.step(1.0 / 120.0);
                peak_active = peak_active.max(
                    bay.bricks
                        .iter()
                        .filter(|b| matches!(b.state, BrickState::Free | BrickState::Settled))
                        .count(),
                );
                if !bay
                    .bricks
                    .iter()
                    .any(|b| matches!(b.state, BrickState::Free | BrickState::Settled))
                {
                    break;
                }
            }
            assert!(bay.residual_count() <= MAX_RESIDUAL_RUBBLE);
            assert!(bay.settled_panels().len() <= MAX_RESIDUAL_RUBBLE);
            assert!(bay.bricks.len() <= 512, "active bricks bounded: {}", bay.bricks.len());
            assert!(
                bay.bricks
                    .iter()
                    .all(|b| b.state == BrickState::Bound || b.state == BrickState::Free),
                "settled bricks re-enfold when the cycle settles"
            );
            for record in bay.residual_rubble() {
                assert!(record.template_id as usize <= bay.rubble_templates.len());
                assert!(record.pose.iter().all(|v| v.is_finite()));
                assert!(record.rest_p.iter().all(|v| v.is_finite()));
                assert!(record.material_id <= 2);
            }
            let shards = bay
                .gpu_fracture(MasonryMaterials {
                    brick: Some(3),
                    ..Default::default()
                })
                .map_or(0, |gpu| gpu.shards.len());
            if cycle == 0 {
                first_shards = shards;
            } else if cycle == 49 {
                last_shards = shards;
            }
        }
        assert!(peak_active <= MAX_ACTIVE_DEBRIS, "peak active debris {peak_active}");
        assert!(
            last_shards <= first_shards + 16,
            "destruction #50 shard count must stay bounded: #1 {first_shards}, #50 {last_shards}, peak {peak_active}"
        );
        assert!(bay.residual_count() >= 6);
    }

    #[test]
    fn settled_pose_matches_gpu_fracture_wave_endpoint() {
        let mut bay = MasonryBay::new();
        let scheduled = bay.strike([-6.0, 1.85, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0);
        assert!(scheduled > 0);
        let wave = bay.wave_seeds[0];
        let brick = bay
            .bricks
            .iter()
            .find(|b| b.trigger_time.is_finite())
            .expect("scheduled brick")
            .clone();
        let (pos, quat) = settled_pose_matching_gpu(&brick, Some(&wave));
        assert!(pos.iter().all(|v| v.is_finite()));
        assert!((pos[1] - (wave.params[2] + brick.half[1])).abs() < 1.0e-5);
        let qlen = (quat[0] * quat[0] + quat[1] * quat[1] + quat[2] * quat[2] + quat[3] * quat[3]).sqrt();
        assert!((qlen - 1.0).abs() < 1.0e-5);

        // Thin sheet glass/metal shard settles flat onto `min(hx, hz)`.
        let mut glass = brick;
        glass.half = [0.13, 0.13, 0.03];
        glass.style = WallStyle::Glass;
        let (gpos, gquat) = settled_pose_matching_gpu(&glass, Some(&wave));
        assert!(
            (gpos[1] - (wave.params[2] + 0.03)).abs() < 1.0e-5,
            "thin shard must lie flat at floor_y + thickness, got y={}",
            gpos[1]
        );
        let basis = quat_basis(gquat);
        assert!(basis[1][1].abs() < 1.0e-4, "thin shard local +y axis lies horizontal when flat");

        // After settling & re-enfolding, stored RubbleRecord matches the exact analytic pose.
        let mut bay2 = MasonryBay::new();
        let west = &crate::demo3d::outbuildings::buildings()[0];
        let base_w = crate::demo3d::outbuildings::floor_height(west);
        bay2.strike([-6.0, base_w + 1.2, west.z0], [0.0, 0.0, 1.0], 17.0);
        for _ in 0..400 {
            bay2.step(1.0 / 120.0);
        }
        assert!(bay2.residual_count() > 0);
        let first = &bay2.residual_rubble()[0];
        let tmpl = &bay2.rubble_templates[first.template_id as usize];
        let expected_floor = bay2.wave_seeds[0].params[2];
        assert!(
            first.pose[1] >= expected_floor + tmpl.half[0].min(tmpl.half[1]).min(tmpl.half[2]) - 1.0e-3,
            "re-enfolded exterior rubble sits cleanly on wave floor_y={expected_floor}, got y={}",
            first.pose[1]
        );
    }

    #[test]
    fn shared_contact_support_stacks_collapse_rubble_without_sinking() {
        let mut bay = MasonryBay::new();
        let west = &crate::demo3d::outbuildings::buildings()[0];
        let base_w = crate::demo3d::outbuildings::floor_height(west);
        let west_panels: Vec<Panel> = crate::demo3d::outbuildings::panels()
            .into_iter()
            .filter(|p| p.max[0] < 2.0)
            .collect();
        let count = bay.collapse_structure(
            &west_panels,
            [-5.0, base_w + 0.7, west.z0],
            [0.0, 0.0, -1.0],
        );
        assert!(count > 20, "west collapse should release shards: {count}");
        let mut peak_stack = 0.0f32;
        for _ in 0..900 {
            bay.step(1.0 / 120.0);
            for record in bay.residual_rubble() {
                let Some(t) = bay.rubble_templates.get(record.template_id as usize) else {
                    continue;
                };
                peak_stack = peak_stack.max(t.contact_y - bay.base_floor_at(record.pose[0], record.pose[2]));
            }
        }
        assert!(bay.residual_count() > 20);
        assert!(
            peak_stack > 0.05,
            "some rubble must land on previously settled neighbours: stack={peak_stack}"
        );
        for record in bay.residual_rubble() {
            let t = &bay.rubble_templates[record.template_id as usize];
            assert!(t.contact_y.is_finite());
            let hy = flat_half_height(t.half);
            assert!(
                record.pose[1] >= t.contact_y + hy - 1.0e-3,
                "settled shard {:.3} sank below shared contact floor {:.3} + {:.3}",
                record.pose[1],
                t.contact_y,
                hy
            );
        }
        // Collapse rubble settles at disjoint continuous yaws & tilts, not flat 90° pancakes.
        let tilted = bay
            .residual_rubble()
            .iter()
            .filter(|r| {
                let b = quat_basis([r.pose[3], r.pose[4], r.pose[5], r.pose[6]]);
                b[1][1].abs() < 0.98
            })
            .count();
        assert!(
            tilted > bay.residual_count() / 2,
            "expected majority of collapse debris tilted, got {tilted}/{}",
            bay.residual_count()
        );
        // pack_plane_slope stays bit-exact for flat Z and avoids subnormals when non-zero.
        assert_eq!(pack_plane_slope(WallPlane::Z, 0.0, 0.0).to_bits(), 0);
        let packed = pack_plane_slope(WallPlane::X, 0.42, -0.31).to_bits();
        assert_ne!(packed & 0x4000_0000, 0);
        assert_eq!(packed & 1, 1);
    }
}
