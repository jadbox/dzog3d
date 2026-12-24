//! Archery-range scene built from engine primitives.

use std::sync::Arc;

use rheo_dzog::FieldFrame;
use rheo_dzog::gi::flicker;
use rheo_dzog::holon::{HolonComplex, HolonPack, HolonPlane, HolonRegion, HolonSupport};
use rheo_dzog::material::{MaterialDamage, MaterialForm, MaterialSection};
use rheo_dzog::optics::OpticalField;
use rheo_dzog::projectile::{CoherentMode, ContactTarget, ProjectileSection};
use rheo_dzog::projection::{FieldProjections, FieldSupport, Occupancy, Projection, SimClock};
use rheo_dzog::provenance::Origin;
use rheo_dzog::shell::Shell;
use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::caustic::{
    CAUSTIC_DIMS, CAUSTIC_SOURCE_SUN, MAX_CAUSTIC_CHARTS, RefractiveChart,
};
use rheo_dzog_render::field_scene::{FieldView, FractureLawGpu, ViewSet};
use rheo_dzog_render::level::{FieldComplex, SyntheticMaterial};
use rheo_dzog_render::room::{
    Capsule, FieldChart, LocalScatter, MAX_CAPSULES, Panel, PanelKind, PhysicalMaterial, Portal,
    PortalAxis, RoomCamera, RoomLight, RoomOptions, RoomScene, Sky, Sphere, Terrain,
    TerrainLayer,
};

/// Showcase realism switches (env-gated A/B; unset = product defaults,
/// gates untouched): sky-emitter light through portals and relief-
/// perturbed metallic reflections, plus exposure. Cached on first read.
/// Tri-state env flag: unset → product default, "0" → off, anything
/// else → on. (Presence-only reads would force the field off whenever
/// the env is absent, silently overriding flipped defaults.)
fn demo_flag(name: &'static str, default: bool) -> bool {
    use std::sync::OnceLock;
    static SKY: OnceLock<bool> = OnceLock::new();
    static RELIEF: OnceLock<bool> = OnceLock::new();
    let read = |name: &str| match rheo_env::var(name) {
        Ok(v) => v != "0",
        Err(_) => default,
    };
    match name {
        "DEMO3D_SKY_EMITTER" => *SKY.get_or_init(|| read(name)),
        "DEMO3D_RELIEF_REFLECTIONS" => *RELIEF.get_or_init(|| read(name)),
        _ => read(name),
    }
}

fn demo_exposure() -> Option<f32> {
    use std::sync::OnceLock;
    static EXPOSURE: OnceLock<Option<f32>> = OnceLock::new();
    *EXPOSURE.get_or_init(|| {
        rheo_env::var("DEMO3D_EXPOSURE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
    })
}

pub const ROOM_MIN: [f32; 3] = [-8.0, 0.0, -2.0];
pub const ROOM_MAX: [f32; 3] = [8.0, 5.0, 24.0];
pub const SIDE_MIN: [f32; 3] = [-8.0, 0.0, 20.0];
pub const SIDE_MAX: [f32; 3] = [8.0, 5.0, 24.0];
pub const PORTAL_MIN: [f32; 3] = [4.8, 0.0, 20.0];
pub const PORTAL_MAX: [f32; 3] = [7.2, 2.8, 20.0];
pub const OUTDOOR_PORTAL_MIN: [f32; 3] = [5.0, 0.0, 24.0];
pub const OUTDOOR_PORTAL_MAX: [f32; 3] = [7.0, 2.6, 24.0];
pub const SIDE_DOOR_MIN: [f32; 3] = [8.0, 0.0, 14.0];
pub const SIDE_DOOR_MAX: [f32; 3] = [8.0, 2.6, 17.0];
pub const TERRACE_MIN: [f32; 3] = [-2000.0, -4.0, 0.0];
pub const TERRACE_MAX: [f32; 3] = [2000.0, 30.0, 4096.0];
pub const CLOTH_MIN: [f32; 3] = [1.0, 1.2, 19.2];
pub const CLOTH_MAX: [f32; 3] = [4.5, 4.2, 19.2];
/// The cloth's quadrature: one sample grid over the same 3D section.
pub const CLOTH_GRID: [usize; 2] = [48, 42];
pub const WOOD_MIN: [f32; 3] = [-4.5, 1.0, 19.5];
pub const WOOD_MAX: [f32; 3] = [-0.5, 3.8, 19.5];
pub const WOOD_CENTER: [f32; 3] = [-2.5, 2.4, 19.5];

/// A ceiling matter patch: the same slab as the wall, framed in XZ.
pub const CEIL_MIN: [f32; 3] = [-4.0, 4.94, 14.0];
pub const CEIL_MAX: [f32; 3] = [0.0, 4.94, 16.4];

/// One matter frame: which axes carry the target UV, the support plane and its
/// normal, and the push a breach uses. The wall and the ceiling are two frames.
struct MatterFrame {
    uv_axes: [usize; 2],
    uv_origin: [f32; 3],
    uv_extent: [f32; 2],
    normal_axis: usize,
    plane: f32,
    push: [f32; 3],
    /// Handedness of the second UV axis (ceiling maps local +y to world -z).
    v_sign: f32,
    /// Seeded geometric bites on the section outline; zero disables them.
    chip_depth: f32,
    chip_seed: u32,
}

const WOOD_FRAME: MatterFrame = MatterFrame {
    uv_axes: [0, 1],
    uv_origin: WOOD_MIN,
    uv_extent: [4.0, 2.8],
    normal_axis: 2,
    plane: WOOD_MIN[2],
    push: [0.0, 0.0, 0.6],
    v_sign: 1.0,
    chip_depth: 0.0,
    chip_seed: 0,
};

/// The back brick wall, the same slab policy as the wood and ceiling. The
/// static brick panel is removed once the section is breached; the section is
/// the visible boundary.
pub const BRICK_MIN: [f32; 3] = [-8.0, 0.0, 19.96];
pub const BRICK_MAX: [f32; 3] = [4.8, 5.0, 19.96];

const CEIL_FRAME: MatterFrame = MatterFrame {
    uv_axes: [0, 2],
    uv_origin: CEIL_MIN,
    uv_extent: [4.0, 2.4],
    normal_axis: 1,
    plane: CEIL_MIN[1],
    push: [0.0, 0.6, 0.0],
    v_sign: -1.0,
    chip_depth: 0.0,
    chip_seed: 0,
};

const BRICK_FRAME: MatterFrame = MatterFrame {
    uv_axes: [0, 1],
    uv_origin: BRICK_MIN,
    uv_extent: [BRICK_MAX[0] - BRICK_MIN[0], BRICK_MAX[1] - BRICK_MIN[1]],
    normal_axis: 2,
    plane: BRICK_MIN[2],
    push: [0.0, 0.0, 0.6],
    v_sign: 1.0,
    chip_depth: 0.045,
    chip_seed: 0x51A7_2026,
};
pub const ARROW_SPEED: f32 = 26.0;
/// The heavy alt-fire section: more coherent mass, lower speed.
pub const CANNON_SPEED: f32 = 17.0;
pub const GI_DIMS: [usize; 3] = [24, 10, 30];
pub const OPTICS_MIN: [f32; 3] = [-3.2, 1.8, 16.4];
pub const OPTICS_MAX: [f32; 3] = [-1.2, 3.6, 18.4];
pub const OPTICS_DIMS: [usize; 3] = [24, 24, 24];
pub const SCATTER_DIMS: [usize; 3] = [48, 24, 48];
pub const LOCAL_SCATTER_DIMS: [usize; 3] = [64, 64, 64];
pub const SCATTER_DENSITY: f32 = 0.035;
pub const SPHERE_CENTER: [f32; 3] = [-2.2, 2.7, 17.4]; // raised: transmitted rays clear the shelf plank and hit the ring target, so refraction reads // in front of the red wood target: high-contrast rings behind glass read as refraction, pale cloth did not
pub const SPHERE_RADIUS: f32 = 0.7;

#[derive(Clone, Copy, Debug)]
pub struct Flying {
    pub previous: [f32; 3],
    pub position: [f32; 3],
    pub direction: [f32; 3],
    /// The projectile's speed is the coherent section's momentum speed after
    /// every contact; it is not a second kinematic constant.
    pub speed: f32,
    /// Set on the first frame the shaft meets the cloth.
    pub contacted: bool,
    /// True when the heavy section is in flight.
    pub heavy: bool,
}

#[derive(Clone, Debug)]
pub struct Lamp {
    pub post: [f32; 2],
    pub light: RoomLight,
    pub base_intensity: f32,
    pub seed: f32,
}

#[derive(Clone, Debug)]
pub struct Pyramid {
    pub center: [f32; 3],
    pub base_radius: f32,
    pub height: f32,
    pub phase: f32,
}

impl Pyramid {
    pub fn edges_at(&self, phase: f32) -> Vec<Capsule> {
        let [cx, cy, cz] = self.center;
        let mut base = [[0.0f32; 3]; 4];
        for (index, corner) in base.iter_mut().enumerate() {
            let angle = phase + index as f32 * std::f32::consts::FRAC_PI_2;
            *corner = [
                cx + self.base_radius * angle.cos(),
                cy,
                cz + self.base_radius * angle.sin(),
            ];
        }
        let apex = [cx, cy + self.height, cz];
        let color = [0.20, 0.21, 0.23];
        let mut edges = Vec::with_capacity(8);
        for index in 0..4 {
            edges.push(Capsule::new(
                base[index],
                base[(index + 1) % 4],
                0.03,
                color,
                0.0,
            ));
            edges.push(Capsule::new(base[index], apex, 0.03, color, 0.0));
        }
        edges
    }

    pub fn edges(&self) -> Vec<Capsule> {
        self.edges_at(self.phase)
    }
}

pub struct Scene {
    pub camera: RoomCamera,
    pub sky: Sky,
    pub terrain: Terrain,
    pub complex: Option<FieldComplex>,
    /// The resident product Field–Region Complex and its cached pack. The
    /// support and the renderer's plane tables are projections of this record.
    pub holons: Option<HolonComplex>,
    pub holon_pack: Option<std::sync::Arc<HolonPack>>,
    pub views: Option<ViewSet>,
    pub outdoor_open: bool,
    /// Whether the GPU cloth-expansion path is eligible for this scene. A
    /// diagnostic A/B can disable it per scene instead of mutating the process
    /// environment.
    pub cloth_gpu: bool,
    stale_door: bool,
    /// One material process: bulk, shell, and projectile share this set's
    /// support, clock, and provenance. The cloth is the shell projection.
    pub projections: FieldProjections,
    /// The observed BVH slots this section's intact and debris materials
    /// occupy.
    cloth_material: usize,
    /// Cardinality of the authored static set the complex was built from. A
    /// cut removes a panel, and the observed support must follow it.
    authored_panels: usize,
    /// Last masonry static panel/residual generation synced into the static
    /// HolonComplex and FieldSupport overlay.
    masonry_static_generation: u64,
    /// Coarse cells currently blocked by re-enfolded rubble, with the prior
    /// support/holon state restored on eviction or re-unfolding.
    rubble_cell_counts: std::collections::HashMap<[i32; 3], u32>,
    rubble_prior_support: std::collections::HashMap<[i32; 3], Occupancy>,
    rubble_prior_holon: std::collections::HashMap<[i32; 3], Option<HolonRegion>>,
    pub optics: OpticalField,
    pub scatter: ParticipatingMedium,
    pub local_scatter: LocalScatter,
    pub field_charts: Vec<FieldChart>,
    pub spheres: Vec<Sphere>,
    pub lamps: Vec<Lamp>,
    pub candles: Vec<Lamp>,
    pub spot: RoomLight,
    pub spot_base_intensity: f32,
    pub posts: Vec<Capsule>,
    pub pyramid: Pyramid,
    pub pyramid_edges: Vec<Capsule>,
    pub arrows: Vec<Capsule>,
    pub flying: Option<Flying>,
    /// Where the last projectile came to rest: the impact cell a charge is
    /// deposited into. The arrow carries a payload; the field receives it.
    pub last_impact: Option<[f32; 3]>,
    pub wood_hits: u32,
    pub cannon_hits: u32,
    wood: Shell,
    ceiling: Shell,
    cloth_lifecycle: super::unfold::UnfoldHandle,
    canvas_lifecycle: super::unfold::UnfoldHandle,
    wood_falls: Vec<ComponentFall>,
    brick_falls: Vec<ComponentFall>,
    /// V3 P4: emitted dynamic pieces cached by content generation. A resting
    /// section re-emits identical pieces every frame; the cache serves the
    /// clone until the section's content (or a fall offset) actually moves.
    wood_mesh_cache: Option<(
        u64,
        Vec<rheo_dzog_render::field_scene::DynamicPiece>,
    )>,
    ceiling_mesh_cache: Option<(
        u64,
        Vec<rheo_dzog_render::field_scene::DynamicPiece>,
    )>,
    brick_mesh_cache: Option<(
        u64,
        Vec<rheo_dzog_render::field_scene::DynamicPiece>,
    )>,
    /// Last `prepare_room` phase costs (ms): dynamic-piece emission, complex
    /// update/prepare, observed-page build. Read by the window ledger.
    pub prepare_mesh_ms: f64,
    pub prepare_complex_ms: f64,
    pub prepare_observed_ms: f64,
    /// Last `cloth_mesh` emission cost (ms) within the mesh span.
    pub prepare_cloth_ms: f64,
    settled_brick: Vec<SettledSpan>,
    brick: Shell,
    ceiling_material: usize,
    ceiling_hits: u32,
    brick_material: usize,
    pub brick_hits: u32,
    flow: rheo_dzog::flow::VelocityField,
    water: Option<WaterSection>,
    /// The outdoor page is a property of the scene, not of the section: the
    /// A/B removes the water but keeps the same page and chart-GI policy.
    water_page: bool,
    /// Cached pool caustic chart: boundary focus grids are static (pool is
    /// clamped, sky fixed), only light gains flicker — refreshed per
    /// prepare via `refresh_gains` (ledger 8.61). Invalidated with the
    /// water section itself.
    water_chart: Option<RefractiveChart>,
    /// The gust view uses the same cheap local chart cascade as the water
    /// page; the room scenes keep the full cascade.
    gust_page: bool,
    shot_x: f32,
    pub wood_material: usize,
    pub cloth_hits: u32,
    pub stuck_arrows: u32,
    pub time: f32,
    performance: bool,
    /// Shadow strata selected per frame; the performance preset lowers this.
    shadow_light_budget: u32,
    /// Windowed auto-rebase anchor: the camera's page key at the last
    /// rebase epoch. `None` until the complex exists (first prepare).
    rebase_anchor_key: Option<[i32; 3]>,
    /// Live Bohm–Hiley active-information visualization mode (toggled by Space).
    pub active_info: bool,
    /// Optional showcase apparatus/field state (only active in `./demo3d.sh`
    /// and `--showcase-*` modes; headless certified gates leave this `None`).
    pub showcase: Option<super::showcase::ShowcaseState>,
    /// Live 3D running-bond brick bay driven by a single expanding fracture wave
    /// (showcase mode only; `Scene::new()` keeps certified gates unchanged).
    pub masonry: Option<super::masonry::MasonryBay>,
    /// Synthetic material slot matching `PanelKind::Brick` exactly (zero seam).
    masonry_material: usize,
    /// Synthetic material slots matching shell brick & plain stone walls.
    masonry_shell_material: usize,
    masonry_plain_material: usize,
    /// Synthetic material slots matching the metal sheet, glass pane & roof slate.
    masonry_metal_material: usize,
    masonry_glass_material: usize,
    masonry_roof_material: usize,
    /// Implicate structural coherence field powering whole-building collapse.
    pub structure: Option<super::structure::StructureField>,
    pub structure_states: Vec<super::structure::StructureState>,
    structure_last_gen: u64,
    structure_last_stress: Vec<(bool, f32)>,
    /// Authored static panel/portal counts for complex rebuild on lazy carving.
    authored_portals: usize,
    /// Articulated paneled oak double door in `PORTAL_MIN..PORTAL_MAX` (showcase).
    pub door: Option<super::door::ArticulatedDoor>,
    /// Warm oak synthetic slot used by rest-anchored door leaves/frame.
    door_wood_material: usize,
    /// Enfolded Grand Hall architectural trim, lanterns, target frames & prop stack.
    pub grand_hall: Option<super::architecture::GrandHall>,
}

/// One clamped membrane record. Bulk, shell, and contact read the same fields;
/// the numbers below are the section's material, not a cloth type.
fn cloth_material() -> MaterialSection {
    MaterialSection {
        albedo: [0.60, 0.66, 0.70],
        pattern: 8,
        accent: [0.10, 0.30, 0.36],
        pattern_scale: 3.0,
        form: MaterialForm {
            kind: MaterialForm::WEAVE,
            depth: 0.45,
            scale: 48.0,
            // A woven cloth's strand tangent is anisotropic; the shader uses
            // it as the sheen weight, not a cloth type.
            anisotropy: 0.65,
        },
        two_sided: true,
        back_albedo: [0.33, 0.36, 0.39],
        // Areal density ~0.55 kg/m²: a light fabric that answers an arrow
        // instead of behaving like a plate. Damping is the material's, read by
        // the shell; it is air/fiber loss, not a solver constant.
        density: 25.0,
        stiffness: 0.5e9,
        damping: 0.9,
        damage: MaterialDamage {
            shear: 0.2e9,
            // Tough woven fabric: the ball punches a local hole; the tear
            // does not run the length of the sheet from one edge shot.
            yield_strain: 0.05,
            hardening: 1.0e7,
            fracture_energy: 1.0e6,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Brittle brick: much stiffer than the fabric and a low fracture energy, so
/// the ball opens a hole at the contact and the crack does not run the wall.
/// Canonical material records for the six carvable/collapse wall styles:
/// interior brick, shell brick, plain stucco plaster, corrugated metal, glass, and roof slate.
fn masonry_wall_sections() -> [MaterialSection; 6] {
    use super::masonry::{WallStyle, wall_section};
    [
        wall_section(WallStyle::Brick),
        wall_section(WallStyle::ShellBrick),
        wall_section(WallStyle::Plain),
        wall_section(WallStyle::Metal),
        wall_section(WallStyle::Glass),
        wall_section(WallStyle::Roof),
    ]
}

/// Powder/dust reflectance of a wall material: raw clay/mortar for brick and
/// tile, gypsum chalk for plaster, aggregate for concrete, fiber for wood.
fn masonry_dust_albedo(section: &MaterialSection) -> [f32; 3] {
    let base = section.albedo;
    let mix3 = |a: [f32; 3], b: [f32; 3], t: f32| {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    if section.transmission > 0.05 {
        [0.76, 0.84, 0.82]
    } else if section.metallic > 0.5 || section.form.kind == MaterialForm::CORRUGATED {
        [0.48, 0.48, 0.50]
    } else if section.form.kind == MaterialForm::WOOD || section.pattern == 0 {
        [0.58, 0.45, 0.30]
    } else if section.form.kind == MaterialForm::CONCRETE {
        [0.54, 0.52, 0.47]
    } else if section.form.kind == MaterialForm::BRICK
        || section.form.kind == MaterialForm::TILE
        || section.pattern == 3
        || section.pattern == 4
    {
        mix3([0.64, 0.56, 0.48], base, 0.18)
    } else {
        mix3(base, [0.78, 0.76, 0.70], 0.75)
    }
}

/// Cleavage laws projected from the canonical wall material records.
fn masonry_cleavage_laws() -> super::masonry::CleavageLaws {
    let [brick, shell, plain, metal, glass, roof] = masonry_wall_sections();
    super::masonry::CleavageLaws {
        brick: FractureLawGpu::from_material(&brick),
        shell: FractureLawGpu::from_material(&shell),
        plain: FractureLawGpu::from_material(&plain),
        metal: FractureLawGpu::from_material(&metal),
        glass: FractureLawGpu::from_material(&glass),
        roof: FractureLawGpu::from_material(&roof),
        dust_brick: masonry_dust_albedo(&brick),
        dust_shell: masonry_dust_albedo(&shell),
        dust_plain: masonry_dust_albedo(&plain),
        dust_metal: masonry_dust_albedo(&metal),
        dust_glass: masonry_dust_albedo(&glass),
        dust_roof: [0.34, 0.32, 0.30],
    }
}

fn brick_section() -> MaterialSection {
    MaterialSection {
        albedo: [0.42, 0.24, 0.16],
        pattern: 3,
        accent: [0.42, 0.24, 0.16],
        form: MaterialForm {
            kind: MaterialForm::BRICK,
            depth: 1.0,
            scale: 1.0,
            anisotropy: 0.0,
        },
        density: 1800.0,
        stiffness: 20.0e9,
        damping: 0.3,
        damage: MaterialDamage {
            shear: 8.0e9,
            yield_strain: 0.006,
            hardening: 2.0e7,
            fracture_energy: 4.0e4,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The projectile projection: a relaxed 3D saturable soliton brick whose
/// mass is the field's own `rho * norm * thickness`. The same section
/// answers every shot. (V3 P1c: dims/params are the `--soliton`-validated
/// 3D mode — g=2, saturation 0.5, norm 20 — replacing the 2D axial slice.)
fn arrow_section() -> Result<ProjectileSection, String> {
    let material = MaterialSection {
        albedo: [0.16, 0.1, 0.06],
        density: 700.0,
        // The arrow's own boundary record. The pair projection with the
        // target's record yields the contact restitution; no argument.
        restitution: 0.2,
        ..Default::default()
    };
    let mode = CoherentMode::relaxed(
        [32, 24, 24],
        [0.5, 0.5, 0.5],
        0.02,
        2.0,
        0.5,
        [8.0, 6.0, 6.0],
        2.0,
        0.5,
        20.0,
        800,
    )?;
    let target = ContactTarget {
        mass: 1.0,
        // The section owns no second target; the cloth contact calls
        // `contact_with` with the patch mass.
        position: [1.0e9, 0.0, 0.0],
        velocity: [0.0; 3],
        material: MaterialSection::default(),
    };
    Ok(
        ProjectileSection::new(material, mode, [0.0; 3], ARROW_SPEED, 0.004, target)
            .with_cross_section(0.03),
    )
}

/// The alt-fire section. Same `ProjectileSection`, contact, material, and
/// support as the arrow; a larger coherent mode and slab make the momentum.
fn cannon_section() -> Result<ProjectileSection, String> {
    let material = MaterialSection {
        albedo: [0.12, 0.11, 0.10],
        density: 2400.0,
        restitution: 0.05,
        ..Default::default()
    };
    let mode = CoherentMode::relaxed(
        [24, 24, 1],
        [0.5, 0.5, 0.5],
        0.02,
        1.0,
        1.0,
        [12.0, 12.0, 0.0],
        2.0,
        0.5,
        30.0,
        1200,
    )?;
    let target = ContactTarget {
        mass: 1.0,
        position: [1.0e9, 0.0, 0.0],
        velocity: [0.0; 3],
        material: MaterialSection::default(),
    };
    Ok(
        ProjectileSection::new(material, mode, [0.0; 3], CANNON_SPEED, 0.02, target)
            .with_cross_section(0.2),
    )
}

impl Scene {
    pub fn new() -> Result<Self, String> {
        Self::build(false)
    }

    /// The same room, material, support, and clock with the cloth clamped on
    /// its columns: the 2D `d_z = 0` banner section.
    pub fn new_banner() -> Result<Self, String> {
        Self::build(true)
    }

    fn build(banner: bool) -> Result<Self, String> {
        let specs = [
            ([-6.8, 18.6], [1.0, 0.55, 0.22], 10.0),
            ([6.8, 18.6], [1.0, 0.55, 0.22], 15.0),
            ([-6.8, 12.0], [1.0, 0.70, 0.35], 14.0),
            ([6.8, 12.0], [1.0, 0.70, 0.35], 14.0),
            ([-6.8, 5.0], [0.45, 0.70, 1.0], 13.0),
            ([6.8, 5.0], [0.45, 0.70, 1.0], 13.0),
            ([5.6, 14.0], [1.0, 0.66, 0.30], 24.0),
        ];
        let lamps: Vec<Lamp> = specs
            .iter()
            .enumerate()
            .map(|(index, (post, color, intensity))| Lamp {
                post: *post,
                light: RoomLight {
                    position: [post[0], 2.88, post[1]],
                    color: *color,
                    intensity: *intensity,
                    radius: 0.40,
                    direction: [0.0; 3],
                    outer_cos: -1.0,
                    inner_cos: -1.0,
                    shadows: true,
                    caustics: true,
                    room: 0,
                },
                base_intensity: *intensity,
                seed: index as f32 * 2.37 + 0.5,
            })
            .collect();
        let candle_specs = [
            ([-7.0, 21.2], [1.0, 0.55, 0.20], 12.0),
            ([7.0, 21.2], [1.0, 0.52, 0.18], 12.8),
            ([-7.0, 23.2], [1.0, 0.60, 0.24], 14.0),
            ([7.0, 23.2], [1.0, 0.58, 0.22], 14.4),
            ([-3.5, 22.0], [1.0, 0.62, 0.25], 16.0),
            ([3.5, 22.0], [1.0, 0.60, 0.22], 16.8),
            ([-3.5, 23.2], [1.0, 0.55, 0.20], 12.0),
            ([3.5, 23.2], [1.0, 0.58, 0.24], 12.8),
        ];
        let candles: Vec<Lamp> = candle_specs
            .iter()
            .enumerate()
            .map(|(index, (post, color, intensity))| Lamp {
                post: *post,
                light: RoomLight {
                    position: [post[0], 0.44, post[1]],
                    color: *color,
                    intensity: *intensity,
                    radius: 0.10,
                    direction: [0.0; 3],
                    outer_cos: -1.0,
                    inner_cos: -1.0,
                    shadows: true,
                    caustics: false,
                    room: 1,
                },
                base_intensity: *intensity,
                seed: 20.0 + index as f32 * 3.11,
            })
            .collect();
        let mut posts: Vec<Capsule> = Vec::with_capacity(lamps.len() * 3 + candles.len() * 2 + 4);
        for lamp in &lamps {
            let [x, z] = lamp.post;
            posts.push(Capsule::new(
                [x, 0.0, z],
                [x, 0.12, z],
                0.24,
                [0.08, 0.075, 0.07],
                0.0,
            ));
            posts.push(Capsule::new(
                [x, 0.12, z],
                [x, 2.58, z],
                0.055,
                [0.10, 0.095, 0.09],
                0.0,
            ));
            posts.push(Capsule::new(
                [x, 2.58, z],
                [x, 2.72, z],
                0.10,
                [0.22, 0.18, 0.12],
                0.0,
            ));
        }
        for candle in &candles {
            let [x, z] = candle.post;
            posts.push(Capsule::new(
                [x, 0.0, z],
                [x, 0.10, z],
                0.12,
                [0.12, 0.10, 0.08],
                0.0,
            ));
            posts.push(Capsule::new(
                [x, 0.10, z],
                [x, 0.34, z],
                0.035,
                [0.22, 0.18, 0.12],
                0.0,
            ));
        }
        posts.push(Capsule::new(
            [SPHERE_CENTER[0], 0.0, SPHERE_CENTER[2]],
            [SPHERE_CENTER[0], SPHERE_CENTER[1] - SPHERE_RADIUS + 0.05, SPHERE_CENTER[2]],
            0.09,
            [0.16, 0.14, 0.12],
            0.0,
        ));
        posts.push(Capsule::new(
            [-2.6, 0.0, 14.0],
            [-2.6, 0.12, 14.0],
            0.24,
            [0.10, 0.10, 0.11],
            0.0,
        ));
        posts.push(Capsule::new(
            [-2.6, 0.12, 14.0],
            [-2.6, 1.30, 14.0],
            0.06,
            [0.18, 0.19, 0.21],
            0.0,
        ));
        posts.push(Capsule::new(
            [0.0, 0.0, 12.8],
            [0.0, 0.12, 12.8],
            0.20,
            [0.10, 0.10, 0.11],
            0.0,
        ));
        posts.push(Capsule::new(
            [0.0, 0.12, 12.8],
            [0.0, 1.50, 12.8],
            0.055,
            [0.18, 0.19, 0.21],
            0.0,
        ));
        let pyramid = Pyramid {
            center: [2.2, 1.25, 15.8],
            base_radius: 0.36,
            height: 0.65,
            phase: 0.0,
        };
        let pyramid_edges = pyramid.edges();
        posts.push(Capsule::new(
            [2.2, 0.0, 15.8],
            [2.2, 0.12, 15.8],
            0.16,
            [0.10, 0.10, 0.11],
            0.0,
        ));
        posts.push(Capsule::new(
            [2.2, 0.12, 15.8],
            [2.2, 1.25, 15.8],
            0.045,
            [0.18, 0.19, 0.21],
            0.0,
        ));
        posts.push(Capsule::new(
            [0.0, 4.77, 11.5],
            [0.0, 4.97, 11.5],
            0.12,
            [0.08, 0.08, 0.09],
            0.0,
        ));
        // The spot hangs behind the glass ball, aimed through its centre:
        // the ball backlights (transmitted glow toward camera) and its
        // caustic pool lands on the open floor in front of it, where a
        // camera actually sees it — not occluded behind the stand.
        let spot_target = [-2.2, 2.5, 17.2];
        let spot_offset: [f32; 3] = [
            spot_target[0] - (-2.2),
            spot_target[1] - 4.9,
            spot_target[2] - 20.0,
        ];
        let spot_length: f32 = (spot_offset[0] * spot_offset[0]
            + spot_offset[1] * spot_offset[1]
            + spot_offset[2] * spot_offset[2])
            .sqrt();
        let spot = RoomLight {
            position: [-2.2, 4.9, 20.0],
            color: [1.0, 0.85, 0.65],
            intensity: 200.0,
            radius: 0.20,
            direction: [
                spot_offset[0] / spot_length,
                spot_offset[1] / spot_length,
                spot_offset[2] / spot_length,
            ],
            outer_cos: 14.0f32.to_radians().cos(),
            inner_cos: 7.0f32.to_radians().cos(),
            shadows: true,
            caustics: true,
            room: 0,
        };
        let spot_base_intensity = spot.intensity;
        let mut field_charts = Vec::with_capacity(lamps.len() + candles.len() + 2);
        let bulbs: Vec<([f32; 3], [f32; 3])> = lamps
            .iter()
            .chain(&candles)
            .map(|lamp| (lamp.light.position, lamp.light.color))
            .chain(std::iter::once((spot.position, spot.color)))
            .collect();
        for (index, (bulb, color)) in bulbs.into_iter().enumerate() {
            let extent = 1.5;
            let mut min = [0.0; 3];
            let mut max = [0.0; 3];
            for axis in 0..3 {
                min[axis] = (bulb[axis] - extent).max(ROOM_MIN[axis]);
                max[axis] = (bulb[axis] + extent).min(ROOM_MAX[axis]);
            }
            field_charts.push(FieldChart {
                min,
                max,
                sources: 1u32 << index,
                priority: 1.0,
                medium_density: if index < lamps.len() + candles.len() {
                    4.00
                } else {
                    0.0
                },
                medium_radius: extent,
                medium_albedo: color,
                medium_extinction: 0.0,
                medium_form: true,
                gi_albedo: [0.6; 3],
            });
        }
        // A low-priority duplicate exercises the bounded atlas: the active set
        // keeps the 16 source charts and evicts this one to the global field.
        let mut auxiliary = field_charts[0];
        auxiliary.priority = 0.25;
        field_charts.push(auxiliary);

        let mut spheres = vec![
            Sphere {
                center: SPHERE_CENTER,
                radius: SPHERE_RADIUS,
                material: PhysicalMaterial {
                    // Green glass you can see through: the filter is the
                    // absorption, not a surface paint — but absorption × albedo
                    // tint double-filtered the background to flat green, and
                    // roughness above ~0.1 scatters the transmitted image
                    // away. Keep both light: the rings behind the ball stay
                    // readable (refracted), tinted green, and the caustic
                    // pool on the floor reads green without going opaque.
                    albedo: [0.30, 0.62, 0.34],
                    emission: 0.0,
                    transmission: 0.95,
                    ior: 1.42,
                    metallic: 0.0,
                    roughness: 0.05,
                    absorption: [2.2, 0.02, 0.80],
                    // The mass density is physical; the optical density is the
                    // multiplier that makes the body a green filter. Zero here
                    // left the ball surface-tinted but perfectly clear inside.
                    density: 1.0,
                    optical_density: 0.55,
                    ..Default::default()
                },
                // The optics/caustic lens is the clean sphere; the observed
                // glass mesh is the visible body.
                surface: None,
            },
            Sphere {
                center: [-2.6, 1.85, 14.0],
                radius: 0.55,
                material: PhysicalMaterial {
                    albedo: [0.56, 0.58, 0.62],
                    emission: 0.0,
                    transmission: 0.0,
                    ior: 2.5,
                    metallic: 1.0,
                    roughness: 0.04,
                    absorption: [0.0; 3],
                    density: 0.0,
                    ..Default::default()
                },
                surface: None,
            },
        ];
        for lamp in &lamps {
            spheres.push(Sphere {
                center: lamp.light.position,
                radius: 0.16,
                material: PhysicalMaterial {
                    albedo: lamp.light.color,
                    emission: 0.8,
                    transmission: 0.0,
                    ior: 1.0,
                    metallic: 0.0,
                    roughness: 0.0,
                    absorption: [0.0; 3],
                    density: 0.0,
                    ..Default::default()
                },
                surface: None,
            });
        }
        for candle in &candles {
            spheres.push(Sphere {
                center: candle.light.position,
                radius: 0.07,
                material: PhysicalMaterial {
                    albedo: candle.light.color,
                    emission: 0.85,
                    transmission: 0.0,
                    ior: 1.0,
                    metallic: 0.0,
                    roughness: 0.0,
                    absorption: [0.0; 3],
                    density: 0.0,
                    ..Default::default()
                },
                surface: None,
            });
        }
        spheres.push(Sphere {
            center: [-2.2, 4.8, 20.0],
            radius: 0.16,
            material: PhysicalMaterial {
                albedo: spot.color,
                emission: 1.0,
                transmission: 0.0,
                ior: 1.0,
                metallic: 0.0,
                roughness: 0.0,
                absorption: [0.0; 3],
                density: 0.0,
                ..Default::default()
            },
            surface: None,
        });
        let mut optics = OpticalField::new(OPTICS_MIN, OPTICS_MAX, OPTICS_DIMS)?;
        for sphere in &spheres {
            sphere.stamp_medium(&mut optics)?;
        }
        // One material process: the cloth is the shell projection of the same
        // clamped material record. Its support, clock, and provenance are the
        // frame's; it is not a heightfield with a private solver.
        let mut cloth = Shell::hanging_rect(
            cloth_material(),
            CLOTH_GRID,
            [CLOTH_MAX[0] - CLOTH_MIN[0], CLOTH_MAX[1] - CLOTH_MIN[1]],
        );
        if banner {
            // A banner hangs from its columns, not its top edge. Same section,
            // same material, same shell; only the boundary changes.
            cloth.clamped.fill(false);
            cloth.clamp_columns();
        }
        // The section lives in the frame's world coordinates, like the wood
        // and the ceiling: one space for every projection, so the flow, the
        // support and the renderer sample the same points.
        for point in cloth
            .positions
            .iter_mut()
            .chain(cloth.previous.iter_mut())
            .chain(cloth.rest.iter_mut())
        {
            for axis in 0..3 {
                point[axis] += CLOTH_MIN[axis];
            }
        }
        // One support for the scene, at physics resolution: the room boundary
        // and the wood panel are blocked cells; the projectile reads the same
        // cells as the bulk/shell projections.
        let physics_dims = [
            ((ROOM_MAX[0] - ROOM_MIN[0]) / 0.2) as usize,
            ((ROOM_MAX[1] - ROOM_MIN[1]) / 0.2) as usize,
            ((ROOM_MAX[2] - ROOM_MIN[2]) / 0.2) as usize,
        ];
        let sectors = [
            (ROOM_MIN, [ROOM_MAX[0], ROOM_MAX[1], SIDE_MIN[2]]),
            (SIDE_MIN, SIDE_MAX),
        ];
        let (mut cells, _, mut aperture) =
            rheo_dzog_render::room::build_gi_support(rheo_dzog_render::room::SupportSpec {
                room_min: ROOM_MIN,
                room_max: ROOM_MAX,
                sectors: &sectors,
                portals: &[],
                side_room: Some((SIDE_MIN, SIDE_MAX)),
                legacy_portal: None,
                dims: physics_dims,
                enabled: true,
                aperture: true,
                apertures: &[],
                fractional_apertures: &[],
            });
        let wood = wood_shell();
        let ceiling = ceiling_shell();
        let brick = brick_shell();
        // The base support is a projection of the one HolonComplex. The shell
        // triangles and the floor are stamped into the complex; the support
        // bytes are not a second geometry cache.
        let mut complex = HolonComplex::new(HolonSupport::new(physics_dims, ROOM_MIN, 0.2)?);
        complex.stamp_shell(&wood, 0, Origin::Observed)?;
        complex.stamp_shell(&brick, 0, Origin::Observed)?;
        let floor_plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).ok_or("floor plane")?;
        let floor_region = HolonRegion::from_planes(&[floor_plane], 0, Origin::Observed)?;
        for z in 0..physics_dims[2] {
            for x in 0..physics_dims[0] {
                complex.insert([x as i32, 0, z as i32], floor_region)?;
            }
        }
        let pack = complex.pack();
        pack.project_support(physics_dims, ROOM_MIN, ROOM_MAX, &mut cells, &mut aperture)?;
        let mut support = FieldSupport::new(physics_dims, ROOM_MIN, 0.2)?;
        support.cells = cells
            .iter()
            .zip(&aperture)
            .map(|(open, fraction)| Occupancy::from_projection(*open, *fraction))
            .collect();
        let clock = SimClock::new(FieldFrame::identity(3)?, 1.0 / 120.0)?;
        let mut projections = FieldProjections::new(support, clock, [0.0, -9.81, 0.0]);
        projections.add_shell(cloth);
        // The arrow is the coherent projectile projection: one relaxed mode,
        // reused per shot, its velocity set by the contact outcome.
        projections.add_projectile(arrow_section()?);
        projections.add_projectile(cannon_section()?);
        // Settle the hanging section before the first frame so the cloth starts
        // in its rest configuration, as the observed scene shows it.
        for _ in 0..240 {
            projections.step()?;
            complex.advance(projections.clock.dt);
        }
        let scatter = ParticipatingMedium {
            density: SCATTER_DENSITY,
            albedo: [1.0; 3],
        };
        let local_scatter = LocalScatter {
            min: [1.7, 1.0, 15.3],
            max: [2.7, 2.0, 16.3],
            ..Default::default()
        };

        Ok(Self {
            camera: RoomCamera {
                position: [0.0, 1.7, 2.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
            },
            sky: outdoor_sky(),
            terrain: outdoor_terrain(),
            holons: Some(complex),
            holon_pack: Some(std::sync::Arc::new(pack)),
            complex: None,
            views: None,
            outdoor_open: true,
            cloth_gpu: true,
            stale_door: false,
            projections,
            cloth_material: usize::MAX,
            authored_panels: 0,
            authored_portals: 0,
            masonry_static_generation: 0,
            rubble_cell_counts: std::collections::HashMap::new(),
            rubble_prior_support: std::collections::HashMap::new(),
            rubble_prior_holon: std::collections::HashMap::new(),
            optics,
            scatter,
            local_scatter,
            field_charts,
            spheres,
            lamps,
            candles,
            spot,
            spot_base_intensity,
            posts,
            pyramid,
            pyramid_edges,
            arrows: Vec::new(),
            flying: None,
            last_impact: None,
            wood_hits: 0,
            cannon_hits: 0,
            wood,
            ceiling,
            cloth_lifecycle: super::unfold::UnfoldHandle::new(1.25),
            canvas_lifecycle: super::unfold::UnfoldHandle::new(1.25),
            wood_falls: Vec::new(),
            brick_falls: Vec::new(),
            wood_mesh_cache: None,
            ceiling_mesh_cache: None,
            brick_mesh_cache: None,
            prepare_mesh_ms: 0.0,
            prepare_complex_ms: 0.0,
            prepare_observed_ms: 0.0,
            prepare_cloth_ms: 0.0,
            settled_brick: Vec::new(),
            brick,
            ceiling_material: usize::MAX,
            ceiling_hits: 0,
            brick_material: usize::MAX,
            brick_hits: 0,
            flow: rheo_dzog::flow::VelocityField::default(),
            water: None,
            water_page: false,
            water_chart: None,
            gust_page: false,
            shot_x: 0.0,
            wood_material: usize::MAX,
            cloth_hits: 0,
            stuck_arrows: 0,
            time: 0.0,
            performance: false,
            shadow_light_budget: 4,
            rebase_anchor_key: None,
            active_info: false,
            showcase: None,
            masonry: None,
            masonry_material: usize::MAX,
            masonry_shell_material: usize::MAX,
            masonry_plain_material: usize::MAX,
            masonry_metal_material: usize::MAX,
            masonry_glass_material: usize::MAX,
            masonry_roof_material: usize::MAX,
            structure: None,
            structure_states: Vec::new(),
            structure_last_gen: 0,
            structure_last_stress: Vec::new(),
            door: None,
            door_wood_material: usize::MAX,
            grand_hall: None,
        })
    }

    pub fn shoot(&mut self) {
        self.fire(false);
    }

    /// Alt-fire: the heavier coherent section, same contact law.
    pub fn shoot_heavy(&mut self) {
        self.fire(true);
    }

    /// Replace any current projectile so scripted demo beats fire cleanly on cue.
    pub fn shoot_immediate(&mut self, heavy: bool) {
        self.flying = None;
        self.fire(heavy);
    }

    fn fire(&mut self, heavy: bool) {
        if self.flying.is_some() {
            return;
        }
        let forward = self.camera.forward();
        let origin = [
            self.camera.position[0] + forward[0] * 0.5,
            self.camera.position[1] + forward[1] * 0.5,
            self.camera.position[2] + forward[2] * 0.5,
        ];
        let speed = if heavy { CANNON_SPEED } else { ARROW_SPEED };
        self.projectile_at_mut(heavy).set_speed(speed);
        self.flying = Some(Flying {
            previous: origin,
            position: origin,
            direction: forward,
            speed,
            contacted: false,
            heavy,
        });
    }

    /// The wood's tear: failed structural links and released components. A
    /// clamped wall has no displacement, so the hole is the tear, not a dent.
    pub fn wood_tear(&self) -> (usize, usize) {
        (self.wood_debris(), self.wood.released_components().len())
    }

    /// The wood's published pieces: its intact components.
    pub fn wood_pieces(&self) -> usize {
        if self.wood_material == usize::MAX {
            return 0;
        }
        self.wood_mesh(self.wood_material).len()
    }

    /// The brick wall's emitted surface and its lost faces. The loss is the
    /// hole, measured on the section, not on the static panel.
    pub fn apertures(&self) -> usize {
        self.projections.support.apertures()
    }

    /// The section is the visible boundary once a structural link is cut. A
    /// projectile hit is one way to cut; the condition is the section's own.
    pub fn brick_is_boundary(&self) -> bool {
        self.brick.failed_links() > 0
    }

    /// The brick wall section: the same record the support relation reads.
    pub fn brick(&self) -> &Shell {
        &self.brick
    }

    pub fn brick_mut(&mut self) -> &mut Shell {
        &mut self.brick
    }

    /// Promote every brick span that has come to rest: its triangles become
    /// authored static panels, and its dynamic fall body is freed. Returns how
    /// many slots moved to static support.
    pub fn promote_settled_brick(&mut self) -> usize {
        let mut promoted = 0usize;
        let mut index = 0usize;
        while index < self.brick_falls.len() {
            let fall = &self.brick_falls[index];
            // A promoted span has actually fallen; a piece that never moved is
            // still the section's dynamic body. The caller waits for position
            // stability before promoting.
            if fall.offset[1] < -0.5 {
                let fall = self.brick_falls.remove(index);
                self.settled_brick.push(SettledSpan {
                    key: fall.key,
                    min: [fall.min[0], fall.min[1] + fall.offset[1], fall.min[2]],
                    max: [fall.max[0], fall.max[1] + fall.offset[1], fall.max[2]],
                });
                promoted += 1;
            } else {
                index += 1;
            }
        }
        promoted
    }

    pub fn settled_brick(&self) -> usize {
        self.settled_brick.len()
    }

    /// The authored static set size: settled debris is in it.
    pub fn authored_panels(&self) -> usize {
        self.authored_panels
    }

    /// The dynamic fall slots: `(key, current lowest y, speed)`.
    pub fn brick_falls_state(&self) -> Vec<(usize, f32, f32)> {
        self.brick_falls
            .iter()
            .map(|fall| {
                let speed = (fall.velocity[0] * fall.velocity[0]
                    + fall.velocity[1] * fall.velocity[1]
                    + fall.velocity[2] * fall.velocity[2])
                    .sqrt();
                (fall.key, fall.min[1] + fall.offset[1], speed)
            })
            .collect()
    }

    fn promoted_brick(&self) -> Vec<usize> {
        self.settled_brick.iter().map(|span| span.key).collect()
    }

    /// The released brick spans: how many, and their lowest point at release
    /// and now. One number for the collapse claim.
    pub fn brick_collapse(&self) -> (usize, f32, f32) {
        let release = self
            .brick_falls
            .iter()
            .map(|fall| fall.min[1])
            .fold(f32::INFINITY, f32::min);
        let current = self
            .brick_falls
            .iter()
            .map(|fall| fall.min[1] + fall.offset[1])
            .fold(f32::INFINITY, f32::min);
        (self.brick_falls.len(), release, current)
    }

    pub fn brick_hole(&self) -> (usize, usize, usize, usize) {
        let (intact, fragments) = self.brick.surface_and_fragments();
        let full = (self.brick.cols - 1) * (self.brick.rows - 1) * 2;
        (
            self.brick.failed_links(),
            intact.len(),
            fragments.len(),
            full.saturating_sub(intact.len() + fragments.len()),
        )
    }

    /// Failed structural links: the tear's length.
    pub fn wood_debris(&self) -> usize {
        self.wood
            .links
            .iter()
            .filter(|link| link.failed && link.kind == rheo_dzog::shell::LinkKind::Structural)
            .count()
    }

    /// Step each released component as one rigid translation. The shell is
    /// still clamped (the wall is the boundary); the piece's motion is its
    /// component offset, not free-vertex integration, which diverged.
    fn step_wood(&mut self, dt: f32) {
        let released = self.wood.released_components();
        Self::step_falls(
            &self.wood,
            &mut self.wood_falls,
            &released,
            [0.0, -0.05, -0.25],
            self.projections.gravity,
            &self.flow,
            &self.projections.support,
            dt,
        );
    }

    /// Derive the post-cut physics support from the resident Field–Region
    /// Complex. The pack is the boundary authority; the physics mirror opens
    /// exactly the cells the new pack no longer bounds, and preserves any
    /// breach aperture that was already open.
    fn mirror_support_from_pack(&mut self) -> Result<(), String> {
        let Some(pack) = self.holon_pack.clone() else {
            return Ok(());
        };
        let support = &self.projections.support;
        let dims = support.dims;
        let origin = support.origin;
        let cell = support.cell;
        let max = [
            origin[0] + dims[0] as f32 * cell,
            origin[1] + dims[1] as f32 * cell,
            origin[2] + dims[2] as f32 * cell,
        ];
        let count = dims[0] * dims[1] * dims[2];
        let mut open = vec![1u8; count];
        let mut aperture = vec![1.0f32; count];
        pack.project_support(dims, origin, max, &mut open, &mut aperture)?;
        for (index, occupancy) in self.projections.support.cells.iter_mut().enumerate() {
            if !occupancy.is_open() && open[index] != 0 {
                *occupancy = Occupancy::from_projection(open[index], aperture[index]);
            }
        }
        Ok(())
    }

    /// A brick span leaves its load path when a cut divides the wall: the
    /// support relation, not a script, decides which component falls.
    fn step_brick(&mut self, dt: f32) -> Result<(), String> {
        let anchors = self.brick.ground_anchors();
        let promoted = self.promoted_brick();
        let released: Vec<_> = self
            .brick
            .support(&anchors)
            .released()
            .into_iter()
            .filter(|component| {
                let key = component.iter().copied().min().unwrap_or(usize::MAX);
                !promoted.contains(&key)
            })
            .collect();
        // The cut span leaves the support: its former wall cells are free, and
        // it falls into the room, not through its own plane.
        for component in &released {
            if let Some(holons) = &mut self.holons {
                // The released component is re-offered on later steps; only a
                // real cell removal changes the resident pack.
                if holons.clear_shell_component(&self.brick, component) > 0 {
                    self.holon_pack = Some(std::sync::Arc::new(holons.pack()));
                }
            }
        }
        // The post-cut physics support is the complex's own projection: the
        // pack no longer bounds the released cells, so they open in the one
        // support. No second sphere clear, no per-object record.
        self.mirror_support_from_pack()?;
        Self::step_falls(
            &self.brick,
            &mut self.brick_falls,
            &released,
            [0.0, 0.0, -0.35],
            self.projections.gravity,
            &self.flow,
            &self.projections.support,
            dt,
        );
        Ok(())
    }

    /// One fall law for every section: an unanchored component accelerates by
    /// gravity, resolves against the one support, and settles on the floor.
    fn step_falls(
        shell: &Shell,
        falls: &mut Vec<ComponentFall>,
        released: &[Vec<usize>],
        initial: [f32; 3],
        gravity: [f32; 3],
        flow: &rheo_dzog::flow::VelocityField,
        support: &rheo_dzog::projection::FieldSupport,
        dt: f32,
    ) {
        if dt <= 0.0 {
            return;
        }
        for component in released {
            let key = component.iter().copied().min().unwrap_or(usize::MAX);
            if falls.iter().any(|fall| fall.key == key) {
                continue;
            }
            let (min, max) = shell.piece_bounds(component);
            let mut center = [0.0f32; 3];
            let mut vel = [0.0f32; 3];
            let inv_n = 1.0 / component.len().max(1) as f32;
            let inv_dt = 1.0 / dt;
            for &index in component {
                for axis in 0..3 {
                    center[axis] += shell.positions[index][axis] * inv_n;
                    vel[axis] += (shell.positions[index][axis] - shell.previous[index][axis])
                        * inv_dt
                        * inv_n;
                }
            }
            let has_vel = vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2] > 1.0e-3;
            for v in &mut vel {
                *v = v.clamp(-9.0, 9.0);
            }
            falls.push(ComponentFall {
                key,
                min,
                max,
                center,
                offset: if has_vel { [0.0; 3] } else { initial },
                velocity: if has_vel { vel } else { [0.0; 3] },
            });
        }
        let cell = support.cell;
        for fall in falls.iter_mut() {
            fall.velocity[1] += gravity[1] * dt;
            let center = [
                fall.center[0] + fall.offset[0],
                fall.center[1] + fall.offset[1],
                fall.center[2] + fall.offset[2],
            ];
            fall.velocity = flow.advect(center, fall.velocity, dt);
            // The component's fall is CFL-bounded to half a support cell per
            // frame, so a fast piece cannot tunnel through the floor cell the
            // support query would catch.
            let max_fall = -0.5 * cell / dt;
            if fall.velocity[1] < max_fall {
                fall.velocity[1] = max_fall;
            }
            for axis in 0..3 {
                fall.offset[axis] += fall.velocity[axis] * dt;
            }
            let Some(component) = released
                .iter()
                .find(|component| component.iter().copied().min() == Some(fall.key))
            else {
                continue;
            };
            // Per-vertex support contact on the rigid component: every sample
            // is queried, and the offset is lifted/pushed by the deepest
            // contact. The shell solver is not run on free vertices (that
            // trial diverged); the projection keeps the component rigid while
            // the contact is the one support.
            let mut lift = 0.0f32;
            let mut push = [0.0f32; 3];
            // Only the piece's bottom band resolves vertically: a prop at
            // mid-height must not lift a falling slab.
            let piece_low = component
                .iter()
                .map(|&index| shell.positions[index][1])
                .fold(f32::INFINITY, f32::min)
                + fall.offset[1];
            for &index in component {
                let point = shell.positions[index];
                let world = [
                    point[0] + fall.offset[0],
                    point[1] + fall.offset[1],
                    point[2] + fall.offset[2],
                ];
                let cell_index = [
                    ((world[0] - support.origin[0]) / cell).floor() as i32,
                    ((world[1] - support.origin[1]) / cell).floor() as i32,
                    ((world[2] - support.origin[2]) / cell).floor() as i32,
                ];
                if cell_index.iter().any(|value| *value < 0)
                    || cell_index[0] as usize >= support.dims[0]
                    || cell_index[1] as usize >= support.dims[1]
                    || cell_index[2] as usize >= support.dims[2]
                {
                    continue;
                }
                if !support.blocked(cell_index) {
                    continue;
                }
                if world[1] <= piece_low + cell {
                    let top =
                        support.origin[1] + (cell_index[1] as f32 + 1.0) * cell + cell * 1.0e-3;
                    lift = lift.max(top - world[1]);
                }
                // Horizontal escape along the shallowest x/z face, so a wall
                // hit pushes the sample out instead of lifting it.
                let min = [
                    support.origin[0] + cell_index[0] as f32 * cell,
                    support.origin[1] + cell_index[1] as f32 * cell,
                    support.origin[2] + cell_index[2] as f32 * cell,
                ];
                for axis in [0usize, 2] {
                    let low = world[axis] - min[axis];
                    let high = min[axis] + cell - world[axis];
                    if low < high {
                        push[axis] = push[axis].min(-low - cell * 1.0e-3);
                    } else {
                        push[axis] = push[axis].max(high + cell * 1.0e-3);
                    }
                }
            }
            if lift > 0.0 {
                fall.offset[1] += lift;
                fall.velocity[1] = 0.0;
            }
            for axis in [0usize, 2] {
                fall.offset[axis] += push[axis];
            }
            // The floor is the room boundary. The shell's free samples may
            // run ahead of the rigid presentation; the current component's low
            // point (plus the offset) is the bound that keeps the visible
            // shard on the room plane.
            let low = component
                .iter()
                .map(|&index| shell.positions[index][1])
                .fold(f32::INFINITY, f32::min)
                + fall.offset[1];
            let room_floor = ROOM_MIN[1] + 0.15;
            if low < room_floor {
                fall.offset[1] += room_floor - low;
                fall.velocity[1] = 0.0;
            }
        }
        // Contact is only the one support: a released piece's offset resolves
        // against blocked cells and the room floor. There is no second
        // collision world; components are disjoint cell sets at release and
        // the shared clock keeps them so.
    }

    /// Bounds of the released pieces, in their current translation.
    pub fn debris_bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        if self.wood_material == usize::MAX {
            return None;
        }
        self.wood_mesh(self.wood_material)
            .into_iter()
            .filter(|piece| piece.bounds_min[2] < WOOD_MIN[2] - 0.1)
            .fold(None, |acc, piece| {
                Some(match acc {
                    None => (piece.bounds_min, piece.bounds_max),
                    Some((mut min, mut max)) => {
                        for axis in 0..3 {
                            min[axis] = min[axis].min(piece.bounds_min[axis]);
                            max[axis] = max[axis].max(piece.bounds_max[axis]);
                        }
                        (min, max)
                    }
                })
            })
    }

    /// Triangles the brick wall contributes after its first breach.
    pub fn brick_triangles(&self) -> usize {
        if self.brick_material == usize::MAX || !self.brick_is_boundary() {
            return 0;
        }
        self.matter_mesh(
            &self.brick,
            self.brick_material,
            &BRICK_FRAME,
            &self.brick_falls,
            &self.promoted_brick(),
        )
        .iter()
        .map(|piece| piece.triangles.len())
        .sum()
    }

    /// Triangles the ceiling contributes to the one dynamic section.
    pub fn ceiling_triangles(&self) -> usize {
        if self.ceiling_material == usize::MAX {
            return 0;
        }
        self.ceiling_mesh(self.ceiling_material)
            .iter()
            .map(|piece| piece.triangles.len())
            .sum()
    }

    /// The ceiling's breach: heavy hits and failed links.
    pub fn ceiling_breach(&self) -> (u32, usize) {
        (self.ceiling_hits, self.ceiling.failed_links())
    }

    /// The heavy section's presentation radius, for the report.
    pub fn cannon_radius(&self) -> f32 {
        self.projectile_at(true).cross_section
    }

    /// Triangles the wood contributes to the one dynamic section.
    pub fn wood_triangles(&self) -> usize {
        if self.wood_material == usize::MAX {
            return 0;
        }
        self.wood_mesh(self.wood_material)
            .iter()
            .map(|piece| piece.triangles.len())
            .sum()
    }

    /// The one shell projection.
    /// The wood is a matter section with the same damage record as the cloth.
    pub fn wood(&self) -> &Shell {
        &self.wood
    }

    /// The cloth's one material record, mutable for a measured A/B. The
    /// renderer never learns the word cloth.
    /// Rebuild the one complex from the authored scene. A teleport/return
    /// restores the field from its source instead of trusting transient
    /// residency state; the rebuild is deterministic.
    pub fn reset_complex(&mut self) {
        self.complex = None;
    }

    pub fn cloth(&self) -> &Shell {
        self.projections
            .projections
            .iter()
            .find_map(|projection| match projection {
                Projection::Shell(shell) => Some(shell),
                _ => None,
            })
            .expect("the scene carries one shell projection")
    }

    // Test-only handle in the lib build (the damage-form test drives it).
    #[allow(dead_code)]
    fn cloth_mut(&mut self) -> &mut Shell {
        self.projections
            .projections
            .iter_mut()
            .find_map(|projection| match projection {
                Projection::Shell(shell) => Some(shell),
                _ => None,
            })
            .expect("the scene carries one shell projection")
    }

    /// Index 0 is the arrow, index 1 the cannon. Both are the same projection
    /// type and share the one clock and support.
    fn projectile_at(&self, heavy: bool) -> &ProjectileSection {
        self.projections
            .projections
            .iter()
            .filter_map(|projection| match projection {
                Projection::Projectile(section) => Some(section),
                _ => None,
            })
            .nth(usize::from(heavy))
            .expect("the scene carries both projectile sections")
    }

    fn projectile_at_mut(&mut self, heavy: bool) -> &mut ProjectileSection {
        self.projections
            .projections
            .iter_mut()
            .filter_map(|projection| match projection {
                Projection::Projectile(section) => Some(section),
                _ => None,
            })
            .nth(usize::from(heavy))
            .expect("the scene carries both projectile sections")
    }

    /// The contact footprint's mass: the same material record and thickness the
    /// shell carries. Not a tuned projectile constant.
    fn cloth_patch_mass(&self, radius: f32) -> f32 {
        let cloth = self.cloth();
        cloth.material.density * std::f32::consts::PI * radius * radius * cloth.thickness
    }

    /// GPU-path cloth inputs (v3 P4, env `RHEO_CLOTH_GPU=1`): indexed held/free
    /// surface topology + per-sample arrays for renderer-side expansion, and
    /// CPU rim pieces (rim corners are interpolated cut points, not samples,
    /// so they keep the CPU record builder). Mirrors `cloth_mesh`'s
    /// partition and body minting exactly.
    fn cloth_gpu_inputs(
        &self,
    ) -> Option<(
        rheo_dzog_render::field_scene::GpuClothSection,
        Vec<rheo_dzog_render::field_scene::DynamicPiece>,
    )> {
        let material = self.cloth_material;
        if material == usize::MAX {
            return None;
        }
        let cloth = self.cloth();
        let connectivity = cloth.connectivity();
        let mut held_indices: Vec<u32> = Vec::new();
        let mut free_indices: Vec<u32> = Vec::new();
        let mut held_bounds = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut free_bounds = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for (key, faces, bounds) in cloth.piece_face_indices_keyed_with(&connectivity) {
            let label = connectivity.labels[key];
            let held = label != usize::MAX && connectivity.held[label];
            let (indices, union) = if held {
                (&mut held_indices, &mut held_bounds)
            } else {
                (&mut free_indices, &mut free_bounds)
            };
            for face in faces {
                indices.extend(face.iter().map(|&i| i as u32));
            }
            for axis in 0..3 {
                union.0[axis] = union.0[axis].min(bounds.0[axis]);
                union.1[axis] = union.1[axis].max(bounds.1[axis]);
            }
        }
        // Rim topology for GPU expansion (v3 P4): severed structural links
        // grouped by component key ascending, then link order — the CPU
        // `rim_tris_keyed` order — split held/free. The renderer expands
        // the records on GPU from positions/forms (parity-proven against
        // the CPU records this replaced, bvh_refit rim test); only the
        // per-tri bounds are derived here, from the same endpoints.
        let strain_form = cloth.strain_form();
        let generation = cloth.content_generation();
        let rim_normal = cloth.rest_normal();
        let rim_thickness = if cloth.thickness > 1.0e-6 {
            cloth.thickness
        } else {
            0.0
        };
        let mut rim_groups: std::collections::BTreeMap<usize, (bool, Vec<[u32; 2]>)> =
            std::collections::BTreeMap::new();
        if rim_thickness > 0.0 {
            for link in &cloth.links {
                if !link.failed || link.kind != rheo_dzog::shell::LinkKind::Structural {
                    continue;
                }
                let label = connectivity.labels[link.a];
                if label == usize::MAX || label != connectivity.labels[link.b] {
                    // The same open-cut rule as `rim_tris_keyed_with`: a band
                    // across separated bodies stretches into slivers.
                    continue;
                }
                let key = connectivity.components[label]
                    .iter()
                    .copied()
                    .min()
                    .unwrap_or(link.a);
                rim_groups
                    .entry(key)
                    .or_insert_with(|| (connectivity.held[label], Vec::new()))
                    .1
                    .push([link.a as u32, link.b as u32]);
            }
        }
        let mut rim_held_links: Vec<[u32; 2]> = Vec::new();
        let mut rim_free_links: Vec<[u32; 2]> = Vec::new();
        let mut rim_held_bounds: Vec<([f32; 3], [f32; 3])> = Vec::new();
        let mut rim_free_bounds: Vec<([f32; 3], [f32; 3])> = Vec::new();
        for (held, links) in rim_groups.into_values() {
            let (link_sink, bound_sink) = if held {
                (&mut rim_held_links, &mut rim_held_bounds)
            } else {
                (&mut rim_free_links, &mut rim_free_bounds)
            };
            for [a, b] in links {
                link_sink.push([a, b]);
                let p0 = cloth.positions[a as usize];
                let p1 = cloth.positions[b as usize];
                let q0 = [
                    p0[0] + rim_normal[0] * rim_thickness,
                    p0[1] + rim_normal[1] * rim_thickness,
                    p0[2] + rim_normal[2] * rim_thickness,
                ];
                let q1 = [
                    p1[0] + rim_normal[0] * rim_thickness,
                    p1[1] + rim_normal[1] * rim_thickness,
                    p1[2] + rim_normal[2] * rim_thickness,
                ];
                for tri in [[p0, p1, q1], [p0, q1, q0]] {
                    let mut lo = [f32::INFINITY; 3];
                    let mut hi = [f32::NEG_INFINITY; 3];
                    for point in tri {
                        for axis in 0..3 {
                            lo[axis] = lo[axis].min(point[axis]);
                            hi[axis] = hi[axis].max(point[axis]);
                        }
                    }
                    bound_sink.push((lo, hi));
                }
            }
        }
        // Carrier generation: content + failed-link set + material, the
        // renderer's upload/reuse key for both GPU pieces.
        let mut hash = generation;
        hash ^= (material as u64).wrapping_mul(0x9e37_79b1_85eb_ca87);
        hash = hash.wrapping_mul(1099511628211);
        hash ^= cloth.thickness.to_bits() as u64;
        hash = hash.wrapping_mul(1099511628211);
        for channel in cloth.material.albedo {
            hash ^= channel.to_bits() as u64;
            hash = hash.wrapping_mul(1099511628211);
        }
        for (index, link) in cloth.links.iter().enumerate() {
            if link.failed {
                hash ^= index as u64;
                hash = hash.wrapping_mul(1099511628211);
            }
        }
        Some((
            rheo_dzog_render::field_scene::GpuClothSection {
                positions: cloth.positions.clone(),
                rest: cloth.rest.clone(),
                forms: strain_form,
                held_indices,
                free_indices,
                held_bounds,
                free_bounds,
                held_body: 0x1000_0000_0000_0000,
                free_body: 0x1000_0000_0000_0001,
                rim_held_links,
                rim_free_links,
                rim_held_bounds,
                rim_free_bounds,
                rim_normal,
                rim_thickness,
                rim_held_body: 0x1000_0000_0000_0010,
                rim_free_body: 0x1000_0000_0000_0011,
                generation: hash,
                material_index: material as f32,
                cloth_min: [CLOTH_MIN[0], CLOTH_MIN[1]],
                cloth_extent: [
                    CLOTH_MAX[0] - CLOTH_MIN[0],
                    CLOTH_MAX[1] - CLOTH_MIN[1],
                ],
                albedo: cloth.material.albedo,
            },
            Vec::new(),
        ))
    }

    /// The shell's faces as observed triangles in the world frame: the intact
    /// surface and the tear's detached faces (its debris), each with its own
    /// material slot in the one dynamic page.
    /// Triangle records for cloth faces (corners + rest corners) at one
    /// material slot: face normals, rest-uv, crease form from `form_at`.
    /// Shared by the CPU emission (`cloth_mesh`) and the GPU path's rim
    /// records, so both build records identically.
    fn cloth_records(
        &self,
        faces: &[([[f32; 3]; 3], [[f32; 3]; 3])],
        material_index: usize,
        form_at: &std::collections::HashMap<[u32; 3], [f32; 3]>,
    ) -> (Vec<rheo_dzog_render::room::ObservedTriangle>, [f32; 3], [f32; 3]) {
        let cloth = self.cloth();
        let form_for = |point: [f32; 3]| -> [f32; 3] {
            let bits = |value: f32| if value == 0.0 { 0 } else { value.to_bits() };
            *form_at
                .get(&[bits(point[0]), bits(point[1]), bits(point[2])])
                .unwrap_or(&[0.0; 3])
        };
        // The material coordinate is read from the rest corner, not the
        // deformed world position: a torn flap keeps its ring pattern instead
        // of sliding the world-projected bullseye into flat colour blocks.

            let mut triangles = Vec::with_capacity(faces.len());
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for (corners, rest) in faces {
                let p = corners.map(|world| {
                    for axis in 0..3 {
                        min[axis] = min[axis].min(world[axis]);
                        max[axis] = max[axis].max(world[axis]);
                    }
                    world
                });
                let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
                let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
                let n = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
                let uv = rest.map(|point| {
                    [
                        (point[0] - CLOTH_MIN[0]) / (CLOTH_MAX[0] - CLOTH_MIN[0]).max(1.0e-6),
                        (point[1] - CLOTH_MIN[1]) / (CLOTH_MAX[1] - CLOTH_MIN[1]).max(1.0e-6),
                    ]
                });
                let corner_form = p.map(form_for);
                triangles.push(rheo_dzog_render::room::ObservedTriangle {
                    p0: [p[0][0], p[0][1], p[0][2], 0.0],
                    p1: [p[1][0], p[1][1], p[1][2], 0.0],
                    p2: [p[2][0], p[2][1], p[2][2], -1.0],
                    normal: [
                        n[0] / length,
                        n[1] / length,
                        n[2] / length,
                        -2.0 - material_index as f32,
                    ],
                    albedo: [
                        cloth.material.albedo[0],
                        cloth.material.albedo[1],
                        cloth.material.albedo[2],
                        0.0,
                    ],
                    // The first uv pair carries the one form's crease
                    // direction; the second pair is the material uv.
                    uv0: [corner_form[0][0], corner_form[0][1], uv[0][0], uv[0][1]],
                    uv1: [corner_form[1][0], corner_form[1][1], uv[1][0], uv[1][1]],
                    uv2: [corner_form[2][0], corner_form[2][1], uv[2][0], uv[2][1]],
                    corner_normals: [[0.0; 4]; 3],
                });
            }
            (triangles, min, max)
    }

    fn cloth_mesh(
        &self,
    ) -> Option<(
        Vec<rheo_dzog_render::field_scene::DynamicPiece>,
        usize,
        usize,
    )> {
        let material = self.cloth_material;
        if material == usize::MAX {
            return None;
        }
        let cloth = self.cloth();
        let t0 = std::time::Instant::now();
        // Fragment count starts at 0: the sole caller discards the counts
        // (prepare_room uses pieces only; `cloth_counts` is the counts API),
        // and the final fragment count below still takes the max with the
        // free-piece count. (An earlier draft called surface_and_fragments
        // here too — measured 0.089 ms/call for a discarded count.)
        let _fragments = 0usize;
        let generation = cloth.content_generation();
        let t_gen = t0.elapsed().as_secs_f64() * 1000.0;
        let strain_form = cloth.strain_form();
        let mut form_at: std::collections::HashMap<[u32; 3], [f32; 3]> =
            std::collections::HashMap::with_capacity(strain_form.len());
        for (point, value) in cloth.positions.iter().zip(&strain_form) {
            let bits = |value: f32| if value == 0.0 { 0 } else { value.to_bits() };
            form_at
                .entry([bits(point[0]), bits(point[1]), bits(point[2])])
                .or_insert(*value);
        }
        // One piece for the held body, one for every free shard. The piece
        // count is the section's tenure, not the number of islands a tear
        // happens to cut.
        let t_form = t0.elapsed().as_secs_f64() * 1000.0;
        let connectivity = cloth.connectivity();
        // The same rim policy as every thin section: a severed structural link
        // closes its cut with a thickness band, on the piece that owns it.
        let mut rims: std::collections::BTreeMap<usize, Vec<[[f32; 3]; 3]>> = cloth
            .rim_tris_keyed_with(&connectivity, cloth.rest_normal(), cloth.thickness)
            .into_iter()
            .collect();
        let mut held_faces = Vec::new();
        let mut free_faces = Vec::new();
        for (key, faces, _bounds) in cloth.piece_rest_tris_keyed_with(&connectivity) {
            let mut triangles = faces;
            if let Some(rim) = rims.remove(&key) {
                // A rim is a cut face, not a surface patch: its material
                // coordinate is its world position.
                triangles.extend(rim.into_iter().map(|triangle| (triangle, triangle)));
            }
            let label = connectivity.labels[key];
            if label != usize::MAX && connectivity.held[label] {
                held_faces.extend(triangles);
            } else {
                free_faces.extend(triangles);
            }
        }
        let t_topo = t0.elapsed().as_secs_f64() * 1000.0;
        let intact_faces = held_faces.len();
        let fragments = free_faces.len();
        let mut pieces = Vec::new();
        for (faces, material_index, key) in [
            (held_faces, material, 0x1000_0000_0000_0000u64),
            (free_faces, material, 0x1000_0000_0000_0001u64),
        ] {
            if faces.is_empty() || material_index == usize::MAX {
                continue;
            }
            let (emitted, min, max) = self.cloth_records(&faces, material_index, &form_at);
            if emitted.is_empty() {
                continue;
            }
            pieces.push(rheo_dzog_render::field_scene::DynamicPiece {
                // The two bodies of the shell: the intact fall and the freed
                // fragments. They are the identity; `key` stays the material
                // component.
                body: key,
                key,
                triangles: emitted,
                bounds_min: min,
                bounds_max: max,
                generation,
            });
        }
        let t_build = t0.elapsed().as_secs_f64() * 1000.0;
        let (_, free) = cloth.surface_and_fragments();
        let fragments = fragments.max(free.len());
        if pieces.is_empty() {
            return None;
        }
        if rheo_env::var_os("DEMO3D_CLOTH_TIMING").is_some() {
            eprintln!(
                "cloth-timing gen+form {:.3} topo {:.3} build+rest {:.3} ms",
                t_form - t_gen,
                t_topo - t_form,
                t_build - t_topo
            );
        }
        Some((pieces, intact_faces, fragments))
    }

    /// (intact faces, debris faces) of the shell section.
    pub fn cloth_counts(&self) -> (usize, usize) {
        let (intact, fragments) = self.cloth().surface_and_fragments();
        (intact.len(), fragments.len())
    }

    pub fn step(&mut self, dt: f32) -> Result<(), String> {
        if (dt - self.projections.clock.dt).abs() > 1.0e-6 {
            return Err("the scene advances on one fixed clock".into());
        }
        self.time += dt;
        if let Some(holons) = &mut self.holons {
            holons.advance(dt);
        }
        if let Some(showcase) = &mut self.showcase {
            showcase.step(dt);
        }
        if let Some(masonry) = &mut self.masonry {
            masonry.step(dt);
        }
        self.sync_structure_field();
        self.sync_masonry_static()?;
        if let Some(door) = &mut self.door {
            if door.step(dt) {
                self.sync_door_support();
            }
        }
        if let Some(hall) = &mut self.grand_hall {
            hall.step(dt);
        }
        self.projections.flow = self.flow.clone();
        if let Some(water) = &mut self.water {
            water.fall.step_in_field(
                dt,
                self.projections.gravity,
                &self.flow,
                Some(&self.projections.support),
            );
        }
        self.update_lamps();
        self.update_optics()?;
        self.pyramid.phase += 0.9 * dt;
        self.pyramid_edges = self.pyramid.edges();
        let Some(mut flying) = self.flying else {
            // One clock: the shell and the projectile's coherent mode advance
            // together even with no arrow in flight.
            self.projections.step()?;
            self.wood.release_detached_components();
            self.wood.step_in_field(
                dt,
                self.projections.gravity,
                &self.flow,
                Some(&self.projections.support),
            );
            self.ceiling.step_in_field(
                dt,
                self.projections.gravity,
                &self.flow,
                Some(&self.projections.support),
            );
            // In showcase mode, `self.brick` shards translate rigidly via
            // `brick_falls` from Verlet momentum; free-vertex integration on
            // unclamped spall edges stretches wall triangles into slivers.
            if self.showcase.is_none() {
                self.brick.step_in_field(
                    dt,
                    self.projections.gravity,
                    &self.flow,
                    Some(&self.projections.support),
                );
            }
            if self.showcase.is_none() {
                self.step_wood(dt);
            }
            self.tick_banner_lifecycles(dt);
            self.step_brick(dt)?;
            return Ok(());
        };
        let previous = flying.position;
        let speed = flying.speed;
        let mut position = [
            previous[0] + flying.direction[0] * speed * dt,
            previous[1] + flying.direction[1] * speed * dt,
            previous[2] + flying.direction[2] * speed * dt,
        ];
        if !self.flow.is_empty() {
            let flow = self.flow.flow_at(position);
            for axis in 0..3 {
                position[axis] += flow[axis] * dt;
            }
        }
        if previous[2] < 18.0 && position[2] >= 18.0 {
            self.shot_x = position[0];
        }
        flying.previous = previous;
        flying.position = position;
        if let Some(masonry) = &mut self.masonry
            && masonry.has_residual_rubble()
        {
            masonry.unfold_rubble_at(position, flying.direction, flying.speed);
        }
        let mut stopped = false;

        // The shaft's body overlaps the cloth for the time its length takes to
        // cross the plane; the contact stays live until it clears, so the
        // fabric keeps receiving momentum instead of one instantaneous tap.
        // The contact is live while the section's own body crosses the plane:
        // a ball is 0.32 m across, so its interaction is not one step.
        let reach = if flying.heavy { 0.55 } else { 0.25 };
        let near_cloth = (position[2] - CLOTH_MIN[2]).abs() <= reach
            || crossing(previous[2], position[2], CLOTH_MIN[2]);
        if near_cloth {
            let t = plane_t(previous, position, CLOTH_MIN[2])
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            let hit = [
                previous[0] + (position[0] - previous[0]) * t,
                previous[1] + (position[1] - previous[1]) * t,
                CLOTH_MIN[2],
            ];
            if in_rect(hit, CLOTH_MIN, CLOTH_MAX) {
                // Two scales, both the section's own: the shaft's
                // cross-section displaces fibers by its presentation radius,
                // and the momentum lives in the fiber patch it meets. A
                // cannonball is wide on both, so it tears a ball-sized hole.
                let section_radius = self.projectile_at(flying.heavy).cross_section;
                // One relation: the section's own contact radius and the patch
                // strain its energy gives.
                let radius = section_radius;
                let energy = 0.5 * self.projectile_at(flying.heavy).coherent_mass() * speed * speed;
                let patch = self.cloth_patch_mass(radius);
                let section = self.projectile_at_mut(flying.heavy);
                section.set_speed(speed);
                let contact = section.contact_with(patch, 0.0);
                flying.speed = contact.projectile_after.max(0.0);
                // The impulse is the section's own momentum change; the target
                // reaction alone is small when the cloth patch is light.
                let delta = (speed - contact.projectile_after).max(0.0);
                let impulse = contact.target_after + delta;
                let reaction = [
                    flying.direction[0] * impulse,
                    flying.direction[1] * impulse,
                    flying.direction[2] * impulse,
                ];
                // The cloth goes through the one strike law with its own
                // reaction; capture is the impulse exchange above, so it does
                // not open the support. Split borrow: the shell lives in the
                // projections vec, the support beside it.
                let projections = &mut self.projections;
                let cloth = projections
                    .projections
                    .iter_mut()
                    .find_map(|projection| match projection {
                        Projection::Shell(shell) => Some(shell),
                        _ => None,
                    })
                    .expect("the scene carries one shell projection");
                let showcase_on = self.showcase.is_some();
                let first_cloth_contact = !flying.contacted;
                let (strike_energy, strike_reaction) = if showcase_on {
                    (0.0, [0.0; 3])
                } else {
                    (energy, reaction)
                };
                strike_shell(
                    cloth,
                    &mut projections.support,
                    strike_energy,
                    radius,
                    previous,
                    position,
                    strike_reaction,
                    None,
                    false,
                    dt,
                );
                if showcase_on && first_cloth_contact {
                    strike_fabric_active(
                        cloth,
                        &mut self.cloth_lifecycle,
                        hit,
                        flying.direction,
                        flying.heavy,
                        self.cloth_hits.wrapping_mul(17) + 3,
                        dt,
                    );
                }
                if !flying.contacted {
                    flying.contacted = true;
                    self.cloth_hits += 1;
                }
                if flying.speed < 2.0 {
                    if flying.heavy {
                        let radius = self.projectile_at(true).cross_section;
                        self.arrows.push(Capsule::new(
                            position,
                            position,
                            radius,
                            [0.32, 0.30, 0.27],
                            0.0,
                        ));
                    } else {
                        self.push_arrow_at(position, flying.direction);
                    }
                    stopped = true;
                }
            }
        }
        // Showcase left red/white banner: same implicate hanging-fabric `Shell`
        // law as the right cyan banner — sways, ripples, and tears along the
        // sheet's active-information seam on arrow contact.
        if self.showcase.is_some() {
            let near_left_banner = (position[2] - WOOD_MIN[2]).abs() <= reach
                || crossing(previous[2], position[2], WOOD_MIN[2]);
            if near_left_banner {
                let t = plane_t(previous, position, WOOD_MIN[2])
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0);
                let hit = [
                    previous[0] + (position[0] - previous[0]) * t,
                    previous[1] + (position[1] - previous[1]) * t,
                    WOOD_MIN[2],
                ];
                if in_rect(hit, WOOD_MIN, WOOD_MAX) {
                    let section_radius = self.projectile_at(flying.heavy).cross_section;
                    let first_contact = !flying.contacted;
                    strike_shell(
                        &mut self.wood,
                        &mut self.projections.support,
                        0.0,
                        section_radius,
                        previous,
                        position,
                        [0.0; 3],
                        None,
                        false,
                        dt,
                    );
                    if first_contact {
                        strike_fabric_active(
                            &mut self.wood,
                            &mut self.canvas_lifecycle,
                            hit,
                            flying.direction,
                            flying.heavy,
                            self.wood_hits.wrapping_mul(19) + 7,
                            dt,
                        );
                        flying.contacted = true;
                        self.wood_hits += 1;
                    }
                    if flying.speed < 2.0 {
                        if !flying.heavy {
                            self.push_arrow_at(position, flying.direction);
                        }
                        stopped = true;
                    }
                }
            }
        }
        // Check cascading `FieldSupport` prop stack impact before wall/support tests.
        if let Some(hall) = &mut self.grand_hall
            && hall.strike_props(position, flying.direction, flying.speed) > 0
        {
            if !flying.heavy {
                stopped = true;
            }
        }
        // The projectile reads the one support: a blocked cell embeds it.
        let heavy = flying.heavy;
        let outside_support = {
            let support = &self.projections.support;
            let cell = [
                ((position[0] - support.origin[0]) / support.cell).floor() as i32,
                ((position[1] - support.origin[1]) / support.cell).floor() as i32,
                ((position[2] - support.origin[2]) / support.cell).floor() as i32,
            ];
            (0..3).any(|axis| cell[axis] < 0 || cell[axis] as usize >= support.dims[axis])
        };
        let saved_velocity = self.projectile_at(heavy).velocity;
        self.projectile_at_mut(heavy).position = position;
        self.projections.step()?;
        // The room-bounded support grid ends at the terrace door. Showcase
        // projectiles outside it (or through the open outdoor portal) keep
        // flying to the outbuildings instead of embedding on the grid edge.
        if outside_support
            && self.projectile_at(heavy).embedded
            && self.showcase.is_some()
            && (previous[2] > ROOM_MAX[2] + 0.05
                || previous[0] < ROOM_MIN[0] - 0.05
                || previous[0] > ROOM_MAX[0] + 0.05
                || self.outdoor_open)
        {
            let projectile = self.projectile_at_mut(heavy);
            projectile.embedded = false;
            projectile.velocity = saved_velocity;
        }
        let support_embedded = self.projectile_at(heavy).embedded;
        if support_embedded {
            let mut punched = false;
            // The support is the one boundary method: the wood is a blocked
            // region of it, so the counter is a classification, not a plane
            // test.
            let layer = self
                .projectile_at(heavy)
                .cross_section
                .max(self.projections.support.cell);
            if self.showcase.is_none()
                && in_rect([position[0], position[1], WOOD_MIN[2]], WOOD_MIN, WOOD_MAX)
                && (position[2] - WOOD_MIN[2]).abs() <= layer
            {
                // The same UniaxialState the cloth reads: the impact energy
                // density is the strain, the dent is the plastic response.
                let (energy, radius) = {
                    let section = self.projectile_at(heavy);
                    (
                        0.5 * section.coherent_mass() * flying.speed * flying.speed,
                        section.cross_section,
                    )
                };
                strike_shell(
                    &mut self.wood,
                    &mut self.projections.support,
                    energy,
                    radius,
                    previous,
                    position,
                    [0.0; 3],
                    None,
                    true,
                    dt,
                );
                if heavy {
                    self.cannon_hits += 1;
                } else {
                    self.wood_hits += 1;
                }
            }
            // The ceiling is the same matter section in its XZ frame.
            if heavy
                && (position[1] - CEIL_MIN[1]).abs() <= layer
                && position[0] >= CEIL_MIN[0]
                && position[0] <= CEIL_MAX[0]
                && position[2] >= CEIL_MIN[2]
                && position[2] <= CEIL_MAX[2]
            {
                let (energy, radius) = {
                    let section = self.projectile_at(true);
                    (
                        0.5 * section.coherent_mass() * flying.speed * flying.speed,
                        section.cross_section,
                    )
                };
                strike_shell(
                    &mut self.ceiling,
                    &mut self.projections.support,
                    energy,
                    radius,
                    previous,
                    position,
                    [0.0; 3],
                    Some([0.0, 0.6, 0.0]),
                    true,
                    dt,
                );
                self.ceiling_hits += 1;
            }
            // Lazy wall carving: any carvable static wall face (brick/stone/
            // shell) lazily unfolds only its impacted local patch. Non-showcase
            // `Scene::new()` keeps the legacy brick shell path unchanged.
            let wall_hit = self
                .masonry
                .as_ref()
                .and_then(|_| super::masonry::find_wall(position, 0.28));
            let legacy_brick = self.masonry.is_none()
                && in_rect(
                    [position[0], position[1], BRICK_MIN[2]],
                    BRICK_MIN,
                    BRICK_MAX,
                )
                && (position[2] - BRICK_MIN[2]).abs() <= layer;
            if heavy && (wall_hit.is_some() || legacy_brick) {
                let (energy, radius) = {
                    let section = self.projectile_at(true);
                    (
                        0.5 * section.coherent_mass() * flying.speed * flying.speed,
                        section.cross_section,
                    )
                };
                let first_breach = self.brick.failed_links() == 0;
                if let Some((spec, hit_u, hit_v)) = wall_hit {
                    let along_prev = match spec.plane {
                        super::masonry::WallPlane::Z => previous[2],
                        super::masonry::WallPlane::X => previous[0],
                    };
                    let along_pos = match spec.plane {
                        super::masonry::WallPlane::Z => position[2],
                        super::masonry::WallPlane::X => position[0],
                    };
                    let crossed = crossing(along_prev, along_pos, spec.front)
                        || crossing(along_prev, along_pos, spec.back());
                    if let Some(masonry) = &mut self.masonry {
                        if crossed {
                            let scheduled =
                                masonry.strike(position, flying.direction, flying.speed);
                            if scheduled > 0 {
                                self.brick_hits += 1;
                            }
                            // Open the one support around the carved hole.
                            let center_plane = spec.center_plane();
                            let support = &mut self.projections.support;
                            for z in 0..support.dims[2] {
                                let wz =
                                    support.origin[2] + (z as f32 + 0.5) * support.cell;
                                for y in 0..support.dims[1] {
                                    let wy =
                                        support.origin[1] + (y as f32 + 0.5) * support.cell;
                                    if (wy - hit_v).abs() > 0.85 {
                                        continue;
                                    }
                                    for x in 0..support.dims[0] {
                                        let wx = support.origin[0]
                                            + (x as f32 + 0.5) * support.cell;
                                        let inside = match spec.plane {
                                            super::masonry::WallPlane::Z => {
                                                (wz - center_plane).abs() <= 0.45
                                                    && (wx - hit_u).abs() <= 0.85
                                            }
                                            super::masonry::WallPlane::X => {
                                                (wx - center_plane).abs() <= 0.45
                                                    && (wz - hit_u).abs() <= 0.85
                                            }
                                        };
                                        if inside {
                                            support.set_aperture([x, y, z], true);
                                        }
                                    }
                                }
                            }
                            // Stop after breaching the first solid wall (glass retains speed).
                            let retain = match spec.style {
                                super::masonry::WallStyle::Glass => 0.65,
                                _ => 0.0,
                            };
                            flying.speed *= retain;
                            if flying.speed < 8.0 {
                                stopped = true;
                            }
                        }
                    }
                    punched = true;
                } else {
                    strike_shell(
                        &mut self.brick,
                        &mut self.projections.support,
                        energy,
                        radius,
                        previous,
                        position,
                        [0.0; 3],
                        Some(BRICK_FRAME.push),
                        true,
                        dt,
                    );
                    if first_breach {
                        self.brick_hits += 1;
                    }
                    punched = true;
                    stopped = true;
                }
            }
            if punched && !stopped {
                self.projectile_at_mut(true).set_speed(flying.speed);
            } else if !punched {
                if heavy {
                    let radius = self.projectile_at(true).cross_section;
                    self.arrows.push(Capsule::new(
                        position,
                        position,
                        radius,
                        [0.32, 0.30, 0.27],
                        0.0,
                    ));
                } else {
                    self.push_arrow_at(position, flying.direction);
                }
                stopped = true;
            }
        }
        // Outbuildings live outside the room-bounded physics support grid, so
        // a heavy projectile crossing a carvable wall face there still carves
        // through the same `find_wall`/`MasonryBay::strike` relation.
        if !stopped && heavy && !support_embedded {
            let wall_hit = self
                .masonry
                .as_ref()
                .and_then(|_| super::masonry::find_wall(position, 0.28));
            if let Some((spec, _hit_u, _hit_v)) = wall_hit {
                let along_prev = match spec.plane {
                    super::masonry::WallPlane::Z => previous[2],
                    super::masonry::WallPlane::X => previous[0],
                };
                let along_pos = match spec.plane {
                    super::masonry::WallPlane::Z => position[2],
                    super::masonry::WallPlane::X => position[0],
                };
                let crossed = crossing(along_prev, along_pos, spec.front)
                    || crossing(along_prev, along_pos, spec.back());
                if crossed
                    && let Some(masonry) = &mut self.masonry
                {
                    let scheduled = masonry.strike(position, flying.direction, flying.speed);
                    if scheduled > 0 {
                        self.brick_hits += 1;
                    }
                    // Same momentum-transfer law outside the hall: one shot
                    // breaches only the first solid wall it hits.
                    let retain = match spec.style {
                        super::masonry::WallStyle::Glass => 0.65,
                        _ => 0.0,
                    };
                    flying.speed *= retain;
                    if flying.speed < 8.0 {
                        stopped = true;
                    }
                }
            }
        }
        if stopped {
            // The impact point is the arrow's own position when it stops, not
            // the aim point the harness chose.
            self.last_impact = Some(flying.position);
        }
        self.flying = if stopped { None } else { Some(flying) };
        if self.showcase.is_some() {
            self.wood.step_in_field(
                dt,
                self.projections.gravity,
                &self.flow,
                Some(&self.projections.support),
            );
        } else {
            self.step_wood(dt);
        }
        self.tick_banner_lifecycles(dt);
        // A brick step that cannot advance is not a frame-wide failure, but it is
        // not nothing either: say so rather than dropping the error on the floor.
        if let Err(error) = self.step_brick(dt) {
            eprintln!("demo3d: brick step: {error}");
        }
        Ok(())
    }

    fn update_lamps(&mut self) {
        for lamp in &mut self.lamps {
            lamp.light.intensity = lamp.base_intensity * flicker(lamp.seed, self.time);
        }
        for candle in &mut self.candles {
            candle.light.intensity = candle.base_intensity * flicker(candle.seed, self.time);
        }
        self.spot.intensity = self.spot_base_intensity * flicker(7.3, self.time);
    }

    fn update_optics(&mut self) -> Result<(), String> {
        for sphere in &mut self.spheres {
            if let Some(surface) = &mut sphere.surface {
                surface.phase = self.time * 0.55;
            }
        }
        self.optics.clear();
        for sphere in &self.spheres {
            sphere.stamp_medium(&mut self.optics)?;
        }
        Ok(())
    }

    fn push_arrow_at(&mut self, hit: [f32; 3], direction: [f32; 3]) {
        let length = 0.5;
        let magnitude = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-6);
        let unit = [
            direction[0] / magnitude,
            direction[1] / magnitude,
            direction[2] / magnitude,
        ];
        let tip = [
            hit[0] - unit[0] * 0.03,
            hit[1] - unit[1] * 0.03,
            hit[2] - unit[2] * 0.03,
        ];
        let back = [
            tip[0] - unit[0] * length,
            tip[1] - unit[1] * length,
            tip[2] - unit[2] * length,
        ];
        let head_start = [
            tip[0] - unit[0] * 0.12,
            tip[1] - unit[1] * 0.12,
            tip[2] - unit[2] * 0.12,
        ];
        let fletch_back = [
            back[0] - unit[0] * 0.04,
            back[1] - unit[1] * 0.04,
            back[2] - unit[2] * 0.04,
        ];
        let fletch_tip = [
            back[0] + unit[0] * 0.16,
            back[1] + unit[1] * 0.16,
            back[2] + unit[2] * 0.16,
        ];
        self.arrows
            .push(Capsule::new(back, tip, 0.035, [0.82, 0.68, 0.42], 0.0));
        self.arrows
            .push(Capsule::new(head_start, tip, 0.09, [0.03, 0.03, 0.03], 0.0));
        self.arrows.push(Capsule::new(
            fletch_back,
            fletch_tip,
            0.08,
            [0.85, 0.12, 0.08],
            0.0,
        ));
        self.stuck_arrows += 1;
    }

    pub fn update_pages(&mut self) {
        if let Some(complex) = &mut self.complex {
            complex.update(self.camera.position, self.camera.forward(), 48.0);
        }
    }

    pub fn resident_count(&self) -> usize {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.resident_count())
            .unwrap_or(0)
    }

    pub fn pending_count(&self) -> usize {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.pending_count())
            .unwrap_or(0)
    }

    pub fn stream_latency(&self) -> u8 {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.stream_latency())
            .unwrap_or(0)
    }

    pub fn stale_count(&self) -> usize {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.stale_count())
            .unwrap_or(0)
    }

    pub fn page_key(&self, p: [f32; 3]) -> [i32; 3] {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.key_at(p))
            .unwrap_or([0; 3])
    }

    pub fn page_provenance(&self, key: [i32; 3]) -> rheo_dzog_render::pages::PageProvenance {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.provenance(key))
            .unwrap_or(rheo_dzog_render::pages::PageProvenance::Unknown)
    }

    pub fn toggle_outdoor(&mut self) {
        if let Some(door) = &mut self.door {
            door.toggle();
            self.outdoor_open = door.is_open_target;
            return;
        }
        self.complex = None;
        self.stale_door = true;
        self.outdoor_open = !self.outdoor_open;
    }

    /// Sync the doorway cells in the single `FieldSupport` volume to match the
    /// articulated door's openness (closed blocks rays/projectiles/walk).
    fn sync_door_support(&mut self) {
        let Some(door) = &self.door else {
            return;
        };
        let open = door.openness() >= 0.35;
        let support = &mut self.projections.support;
        for z in 0..support.dims[2] {
            let wz = support.origin[2] + (z as f32 + 0.5) * support.cell;
            if (wz - PORTAL_MIN[2]).abs() > 0.25 {
                continue;
            }
            for y in 0..support.dims[1] {
                let wy = support.origin[1] + (y as f32 + 0.5) * support.cell;
                if wy < PORTAL_MIN[1] || wy > PORTAL_MAX[1] {
                    continue;
                }
                for x in 0..support.dims[0] {
                    let wx = support.origin[0] + (x as f32 + 0.5) * support.cell;
                    if wx >= PORTAL_MIN[0] + 0.1 && wx <= PORTAL_MAX[0] - 0.1 {
                        support.set_aperture([x, y, z], open);
                    }
                }
            }
        }
    }

    /// Move the player camera horizontally with unified single-source collision
    /// against room walls, the live dividing wall (carved by `MasonryBay`
    /// breaches), `ArticulatedDoor` openness, `self.posts` (lamps, candles,
    /// pedestals, stand), table leg, and live `GrandHall` props.
    pub fn move_player(&mut self, forward: f32, strafe: f32, speed: f32, dt: f32) {
        const R: f32 = 0.28;
        const Y_MIN: f32 = 0.15;
        const Y_MAX: f32 = 1.65;
        let direction = self.camera.forward();
        let right = self.camera.right();
        let mut xz = [
            self.camera.position[0] + (direction[0] * forward + right[0] * strafe) * speed * dt,
            self.camera.position[2] + (direction[2] * forward + right[2] * strafe) * speed * dt,
        ];
        let push_box = |p: [f32; 2], bmin: [f32; 2], bmax: [f32; 2]| -> [f32; 2] {
            let cx = p[0].clamp(bmin[0], bmax[0]);
            let cz = p[1].clamp(bmin[1], bmax[1]);
            let dx = p[0] - cx;
            let dz = p[1] - cz;
            let d2 = dx * dx + dz * dz;
            if d2 >= R * R {
                return p;
            }
            if d2 > 1.0e-8 {
                let d = d2.sqrt();
                [p[0] + (dx / d) * (R - d), p[1] + (dz / d) * (R - d)]
            } else {
                let left = (p[0] - bmin[0]).abs();
                let right = (bmax[0] - p[0]).abs();
                let back = (p[1] - bmin[1]).abs();
                let front = (bmax[1] - p[1]).abs();
                let m = left.min(right).min(back).min(front);
                if m == left {
                    [bmin[0] - R, p[1]]
                } else if m == right {
                    [bmax[0] + R, p[1]]
                } else if m == back {
                    [p[0], bmin[1] - R]
                } else {
                    [p[0], bmax[1] + R]
                }
            }
        };
        let push_circle = |p: [f32; 2], c: [f32; 2], cr: f32| -> [f32; 2] {
            let dx = p[0] - c[0];
            let dz = p[1] - c[1];
            let min_d = R + cr;
            let d2 = dx * dx + dz * dz;
            if d2 >= min_d * min_d {
                return p;
            }
            if d2 > 1.0e-8 {
                let d = d2.sqrt();
                [c[0] + (dx / d) * min_d, c[1] + (dz / d) * min_d]
            } else {
                [p[0], p[1] - min_d]
            }
        };
        let wall_t = 0.08;
        let props = self
            .grand_hall
            .as_ref()
            .map_or_else(Vec::new, |hall| hall.prop_bounds());
        let door_closed = self.door.as_ref().is_some_and(|d| d.openness() < 0.45);
        for _ in 0..3 {
            // 1. All intact static wall segments (lazy carved holes subtracted)
            //    + live MasonryBay bound bricks + closed articulation door.
            if let Some(masonry) = &self.masonry {
                for (bmin, bmax) in masonry.static_wall_solids(Y_MIN, Y_MAX) {
                    xz = push_box(xz, bmin, bmax);
                }
                xz = masonry.push_out_bound(xz, R, Y_MIN, Y_MAX);
            } else {
                for spec in super::masonry::carvable_walls() {
                    if spec.v1 < Y_MIN || spec.v0 > Y_MAX {
                        continue;
                    }
                    let (bmin, bmax) = match spec.plane {
                        super::masonry::WallPlane::Z => (
                            [spec.u0, spec.plane_min()],
                            [spec.u1, spec.plane_max()],
                        ),
                        super::masonry::WallPlane::X => (
                            [spec.plane_min(), spec.u0],
                            [spec.plane_max(), spec.u1],
                        ),
                    };
                    xz = push_box(xz, bmin, bmax);
                }
            }
            if door_closed {
                let z_wall = PORTAL_MIN[2];
                xz = push_box(
                    xz,
                    [PORTAL_MIN[0], z_wall - wall_t],
                    [PORTAL_MAX[0], z_wall + wall_t],
                );
            }

            // 2. Solid capsules (lamps, candles, sphere pedestals, stand) overlapping body height.
            for cap in &self.posts {
                let cmin_y = cap.a[1].min(cap.b[1]) - cap.radius;
                let cmax_y = cap.a[1].max(cap.b[1]) + cap.radius;
                if cmax_y < Y_MIN || cmin_y > Y_MAX || cap.radius < 0.04 {
                    continue;
                }
                let cx = 0.5 * (cap.a[0] + cap.b[0]);
                let cz = 0.5 * (cap.a[2] + cap.b[2]);
                xz = push_circle(xz, [cx, cz], cap.radius);
            }

            // 4. Table leg and live GrandHall props (crates + amphora).
            xz = push_box(xz, [1.15, 18.7], [1.35, 18.95]);
            for (bmin, bmax) in &props {
                if bmax[1] < Y_MIN || bmin[1] > Y_MAX {
                    continue;
                }
                xz = push_box(xz, [bmin[0], bmin[2]], [bmax[0], bmax[2]]);
            }
        }
        xz[0] = xz[0].clamp(-40.0, 40.0);
        xz[1] = xz[1].clamp(ROOM_MIN[2] + R, 3800.0);
        self.camera.position[0] = xz[0];
        self.camera.position[2] = xz[1];
    }

    /// Aggregated `Enfolded ⇄ Unfolded` telemetry across all showcase subsystems.
    pub fn unfold_telemetry(&self) -> super::unfold::UnfoldTelemetry {
        let mut t = super::unfold::UnfoldTelemetry::default();
        if let Some(door) = &self.door {
            t.unfolded += usize::from(door.lifecycle.is_unfolded());
            t.wakes += door.lifecycle.wakes;
            t.refolds += door.lifecycle.refolds;
        }
        if let Some(masonry) = &self.masonry {
            t.unfolded += usize::from(masonry.lifecycle.is_unfolded());
            t.wakes += masonry.lifecycle.wakes;
            t.refolds += masonry.lifecycle.refolds;
        }
        if let Some(hall) = &self.grand_hall {
            t.unfolded += usize::from(hall.lifecycle.is_unfolded());
            t.wakes += hall.lifecycle.wakes;
            t.refolds += hall.lifecycle.refolds;
        }
        if self.showcase.is_some() {
            for life in [&self.cloth_lifecycle, &self.canvas_lifecycle] {
                t.unfolded += usize::from(life.is_unfolded());
                t.wakes += life.wakes;
                t.refolds += life.refolds;
            }
        }
        t
    }

    fn tick_banner_lifecycles(&mut self, dt: f32) {
        if self.showcase.is_none() {
            return;
        }
        let cloth_active = self.cloth().peak_speed(dt) > 0.14;
        self.cloth_lifecycle.tick(cloth_active, dt);
        let canvas_active = self.wood.peak_speed(dt) > 0.14;
        self.canvas_lifecycle.tick(canvas_active, dt);
    }

    /// Build or reuse the one structural complex, advance its active set, and
    /// return the observed scene plus its prepared frame. The authored arrays
    /// are not a renderer registry: panels/static capsules are projected, glass
    /// spheres are the complex's transmissive section, and only dynamic arrows
    /// remain per-frame capsules.
    /// Windowed auto-rebase (v3 P5): when the camera's page key drifts
    /// from the anchor set at the last epoch, rebase the one frame by
    /// exactly that drift — origin and every page key move together,
    /// the world does not. Returns true when an epoch fired. Called by
    /// the window loop before `prepare_room`, so the whole frame
    /// prepares in the new epoch; headless probes keep their authored
    /// epoch unless they rebase explicitly (`--rebase`).
    pub fn maybe_rebase_to_camera(&mut self) -> bool {
        let Some(key) = self
            .complex
            .as_ref()
            .map(|complex| complex.scene.key_at(self.camera.position))
        else {
            return false;
        };
        let Some(anchor) = self.rebase_anchor_key else {
            self.rebase_anchor_key = Some(key);
            return false;
        };
        let delta = [
            key[0] - anchor[0],
            key[1] - anchor[1],
            key[2] - anchor[2],
        ];
        if delta == [0, 0, 0] {
            return false;
        }
        self.complex
            .as_mut()
            .expect("complex read above")
            .rebase_pages(delta);
        true
    }

    /// The frame epoch of the resident complex (0 before it is built).
    pub fn frame_epoch(&self) -> u64 {
        self.complex
            .as_ref()
            .map_or(0, |complex| complex.scene.field_frame().epoch)
    }

    /// Re-evaluate the implicate structural coherence field when masonry
    /// changes; sheds warning dust at peak active-information `locus_q` when
    /// stressed and triggers whole-building collapse when compromised.
    fn sync_structure_field(&mut self) {
        let (Some(masonry), Some(structure)) = (&mut self.masonry, &mut self.structure) else {
            return;
        };
        let masonry_gen = masonry.generation();
        if masonry_gen == self.structure_last_gen {
            return;
        }
        self.structure_last_gen = masonry_gen;
        let voids = masonry.released_voids();
        if voids.is_empty() {
            return;
        }
        let states = structure.evaluate(&voids);
        let building_panels = super::outbuildings::panels();
        for state in &states {
            if state.collapsed {
                continue;
            }
            if state.compromised {
                structure.mark_collapsed(state.id);
                let comp_panels: Vec<Panel> = state
                    .member_indices
                    .iter()
                    .filter_map(|&idx| building_panels.get(idx).cloned())
                    .collect();
                masonry.collapse_structure(&comp_panels, state.locus_q, state.tilt_dir);
                self.complex = None;
            } else if state.stressed {
                let prev = self
                    .structure_last_stress
                    .get(state.id)
                    .copied()
                    .unwrap_or((false, 1.0));
                let newly_stressed = !prev.0 || prev.1 - state.support_ratio > 0.03;
                if newly_stressed {
                    let style = if state
                        .member_indices
                        .iter()
                        .any(|&i| building_panels.get(i).is_some_and(|p| p.material.pattern == 3))
                    {
                        super::masonry::WallStyle::Brick
                    } else {
                        super::masonry::WallStyle::Plain
                    };
                    masonry.push_stress_dust(state.locus_q, style);
                }
            }
        }
        self.structure_states = structure.evaluate(&voids);
        self.structure_last_stress = self
            .structure_states
            .iter()
            .map(|s| (s.stressed, s.support_ratio))
            .collect();
    }

    /// Project bounded re-enfolded masonry rubble into the static physics support
    /// and the one `HolonComplex` (walkable static geometry, GI/shadows active).
    fn sync_masonry_static(&mut self) -> Result<bool, String> {
        let Some(masonry) = &self.masonry else {
            return Ok(false);
        };
        let generation = masonry.static_generation();
        if generation == self.masonry_static_generation {
            return Ok(false);
        }
        let solids = masonry.settled_solids();
        self.masonry_static_generation = generation;
        if self.holons.is_none() {
            return Ok(false);
        }
        let (h_cell, h_origin, h_dims) = {
            let holons = self.holons.as_ref().expect("holons");
            (holons.support.cell, holons.support.origin, holons.support.dims)
        };
        let s_cell = self.projections.support.cell;
        let s_origin = self.projections.support.origin;
        let s_dims = self.projections.support.dims;
        let mut new_counts: std::collections::HashMap<[i32; 3], u32> =
            std::collections::HashMap::new();
        for (min, max) in &solids {
            let mut lo = [0usize; 3];
            let mut hi = [0usize; 3];
            for axis in 0..3 {
                lo[axis] = (((min[axis] - h_origin[axis]) / h_cell).floor().max(0.0) as usize)
                    .min(h_dims[axis].saturating_sub(1));
                hi[axis] = (((max[axis] - h_origin[axis]) / h_cell).ceil().max(0.0) as usize)
                    .min(h_dims[axis].saturating_sub(1));
            }
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        *new_counts
                            .entry([x as i32, y as i32, z as i32])
                            .or_insert(0) += 1;
                    }
                }
            }
        }
        let world_to_support = |hk: [i32; 3]| -> Option<[usize; 3]> {
            let wp = [
                h_origin[0] + (hk[0] as f32 + 0.5) * h_cell,
                h_origin[1] + (hk[1] as f32 + 0.5) * h_cell,
                h_origin[2] + (hk[2] as f32 + 0.5) * h_cell,
            ];
            let mut out = [0usize; 3];
            for a in 0..3 {
                let idx = ((wp[a] - s_origin[a]) / s_cell).floor() as i32;
                if idx < 0 || idx as usize >= s_dims[a] {
                    return None;
                }
                out[a] = idx as usize;
            }
            Some(out)
        };
        let old_cells: Vec<[i32; 3]> = self.rubble_cell_counts.keys().copied().collect();
        for cell_key in old_cells {
            let old = self.rubble_cell_counts.get(&cell_key).copied().unwrap_or(0);
            let new = new_counts.get(&cell_key).copied().unwrap_or(0);
            if old > 0 && new == 0 {
                self.rubble_cell_counts.remove(&cell_key);
                if let Some([x, y, z]) = world_to_support(cell_key)
                    && let Some(prior) = self.rubble_prior_support.remove(&cell_key)
                {
                    let index = (z * s_dims[1] + y) * s_dims[0] + x;
                    self.projections.support.cells[index] = prior;
                }
                if let Some(holons) = &mut self.holons
                    && let Some(prior) = self.rubble_prior_holon.remove(&cell_key)
                {
                    match prior {
                        Some(region) => {
                            let _ = holons.insert(cell_key, region);
                        }
                        None => {
                            holons.remove(cell_key);
                        }
                    }
                }
            }
        }
        for (&cell_key, &count) in &new_counts {
            let old = self.rubble_cell_counts.get(&cell_key).copied().unwrap_or(0);
            if old == 0 {
                if cell_key[0] < 0
                    || cell_key[1] < 0
                    || cell_key[2] < 0
                    || cell_key[0] as usize >= h_dims[0]
                    || cell_key[1] as usize >= h_dims[1]
                    || cell_key[2] as usize >= h_dims[2]
                {
                    continue;
                }
                if let Some([x, y, z]) = world_to_support(cell_key) {
                    let index = (z * s_dims[1] + y) * s_dims[0] + x;
                    self.rubble_prior_support
                        .insert(cell_key, self.projections.support.cells[index]);
                    self.projections.support.set_blocked([x, y, z], true);
                }
                if let Some(holons) = &mut self.holons {
                    let prior = holons.get(cell_key).copied();
                    self.rubble_prior_holon.insert(cell_key, prior);
                    let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0)
                        .ok_or("rubble plane")?;
                    let region = HolonRegion::from_planes(&[plane], 0, Origin::Inferred)?;
                    let _ = holons.insert(cell_key, region);
                }
            }
            self.rubble_cell_counts.insert(cell_key, count);
        }
        if let Some(holons) = &self.holons {
            self.holon_pack = Some(std::sync::Arc::new(holons.pack()));
        }
        Ok(true)
    }

    pub fn prepare_room(
        &mut self,
    ) -> Result<(RoomScene, rheo_dzog_render::level::LevelFrame), String> {
        if self.sync_masonry_static()? {
            self.complex = None;
        }
        let mut authored = self.room_scene();
        authored.options.holon_pack = self.holon_pack.clone();
        // The synthetic room authors its own baseboard; observed levels keep
        // their own trim and leave it off.
        authored.options.baseboard = true;
        let dynamic_capsules = self.dynamic_capsules();
        // A cut removes an authored panel; the observed support is a projection
        // of that set, so the one complex is rebuilt when its cardinality
        // changes. A panel is not a permanent registry entry.
        if authored.panels.len() != self.authored_panels
            || authored.portals.len() != self.authored_portals
        {
            self.authored_panels = authored.panels.len();
            self.authored_portals = authored.portals.len();
            self.complex = None;
        }
        let freshly_built = self.complex.is_none();
        if freshly_built {
            let mut complex = FieldComplex::from_scene_sections_with_support(
                &authored,
                16.0,
                12,
                GI_DIMS,
                Some(&self.projections.support),
            )?;
            complex.scene.set_stream_latency(3);
            // The cloth, wood, ceiling, brick, and water join the same
            // synthetic table. Each is one packed projection of its section's
            // material, not a separately authored record.
            self.cloth_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&self.cloth().material));
            self.wood_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&self.wood.material));
            self.ceiling_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&self.ceiling.material));
            self.brick_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&self.brick.material));
            // Exact match to `Panel::new(..., PanelKind::Brick, ...)` so
            // rest-anchored `MasonryBay` bricks blend seamlessly (0 px seam).
            let [masonry_brick, masonry_shell, masonry_plain, masonry_metal, masonry_glass, masonry_roof] =
                masonry_wall_sections();
            self.masonry_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&masonry_brick));
            self.masonry_shell_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&masonry_shell));
            self.masonry_plain_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&masonry_plain));
            self.masonry_metal_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&masonry_metal));
            self.masonry_glass_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&masonry_glass));
            self.masonry_roof_material = complex
                .push_synthetic_material(SyntheticMaterial::from_section(&masonry_roof));
            let mut oak = table_wood_section();
            oak.albedo = [0.34, 0.20, 0.10];
            oak.accent = [0.22, 0.12, 0.06];
            self.door_wood_material =
                complex.push_synthetic_material(SyntheticMaterial::from_section(&oak));
            if let Some(water) = &mut self.water {
                water.material = complex
                    .push_synthetic_material(SyntheticMaterial::from_section(&water.fall.material));
                water.pool_material = complex
                    .push_synthetic_material(SyntheticMaterial::from_section(&water.pool.material));
            }
            self.complex = Some(complex);
        }
        // The cloth's intact surface is the frame's dynamic mesh: one page of
        // the observed BVH whose generation is the one clock's step. It is read
        // before the complex is borrowed.
        let mesh_start = std::time::Instant::now();
        let cloth_start = std::time::Instant::now();
        // V3 P4: GPU-expanded cloth is the default path (measured gates in
        // tasks 8.26); RHEO_CLOTH_GPU=0 opts back into CPU emission for A/B.
        let cloth_gpu_on = self.cloth_gpu
            && !rheo_env::var_os("RHEO_CLOTH_GPU").is_some_and(|v| v == "0");
        let (cloth_pieces, gpu_cloth) = if cloth_gpu_on {
            match self.cloth_gpu_inputs() {
                Some((section, rims)) => (rims, Some(section)),
                None => (
                    self.cloth_mesh()
                        .map(|(pieces, ..)| pieces)
                        .unwrap_or_default(),
                    None,
                ),
            }
        } else {
            (
                self.cloth_mesh()
                    .map(|(pieces, ..)| pieces)
                    .unwrap_or_default(),
                None,
            )
        };
        self.prepare_cloth_ms = cloth_start.elapsed().as_secs_f64() * 1000.0;
        let wood_mesh = if self.wood_material == usize::MAX {
            Vec::new()
        } else {
            self.wood_mesh_cached(self.wood_material)
        };
        let ceiling_mesh = if self.ceiling_material == usize::MAX {
            Vec::new()
        } else {
            self.ceiling_mesh_cached(self.ceiling_material)
        };
        let brick_mesh = if self.brick_material == usize::MAX || !self.brick_is_boundary() {
            Vec::new()
        } else {
            self.brick_mesh_cached()
        };
        let mut water_pieces = Vec::new();
        if let Some(water) = &self.water {
            if water.material != usize::MAX {
                water_pieces.extend(self.matter_mesh(
                    &water.fall,
                    water.material,
                    &water.fall_frame,
                    &[],
                    &[],
                ));
                // Fall and pool are two shells sharing one material index:
                // matter_mesh mints body from (material, component key):
                // with one shared material index both shells minted
                // body(key 0) and collided in the renderer's piece cache
                // — the pool silently overwrote the fall (ledger 8.67).
                // The pool now registers its own material slot, so fall
                // and pool mint distinct bodies by construction.
                let pool_pieces = self.matter_mesh(
                    &water.pool,
                    water.pool_material,
                    &water.pool_frame,
                    &[],
                    &[],
                );
                water_pieces.extend(pool_pieces);
            }
        }
        self.prepare_mesh_ms = mesh_start.elapsed().as_secs_f64() * 1000.0;
        let complex_start = std::time::Instant::now();
        // The authored chart table is the one source. Resolve it into the
        // complex's material namespace every frame; unchanged charts reuse
        // their slot, so a runtime edit (density, colour) reaches the frame.
        let authored_charts = self.field_charts.clone();
        let complex = self.complex.as_mut().expect("complex");
        complex.set_field_charts(authored_charts);
        if let Some(views) = &self.views {
            // One simulation active set for every view; the views only add
            // selection rays. Fill the latency window once on a fresh complex.
            let passes = if freshly_built { 4 } else { 1 };
            for _ in 0..passes {
                complex.scene.update_views(&views.views);
            }
        } else if freshly_built {
            // Fill the stream-latency window once when the complex is built;
            // later frames keep the normal residency cadence.
            for _ in 0..4 {
                complex.update(self.camera.position, self.camera.forward(), 48.0);
            }
        } else {
            complex.update(self.camera.position, self.camera.forward(), 48.0);
        }
        if self.stale_door {
            let key = complex.scene.key_at([6.0, 0.0, 24.0]);
            complex.scene.pages.mark_stale(key);
            self.stale_door = false;
        }
        // The one clock stamps the unfolding. `prepare_at` carries the same
        // step/dt the projections advance with; no second frame counter.
        let moment = rheo_dzog_render::field_scene::FrameMoment {
            step: self.projections.clock.step,
            dt: self.projections.clock.dt,
        };
        let mut level_frame = complex.prepare_at(self.camera.position, Some(moment));
        level_frame.field.gpu_cloth = gpu_cloth;
        level_frame
            .field
            .set_lights(&authored.lights, self.camera.position);
        if let Some(optics) = &authored.optics {
            level_frame.field.set_medium(
                std::sync::Arc::new(optics.clone()),
                complex.page_size,
                rheo_dzog_render::field_scene::MediumProvenance::Observed,
            );
        }
        level_frame.field.set_scatter(authored.scatter);
        complex.set_dynamic(&mut level_frame, &dynamic_capsules);
        // The wood is a matter section with the same damage law as the cloth;
        // its dent is a refit of this dynamic range, not a rebuild.
        let mut pieces = cloth_pieces;
        if self.wood_material != usize::MAX {
            pieces.extend(wood_mesh);
            pieces.extend(ceiling_mesh);
            pieces.extend(brick_mesh);
            pieces.extend(water_pieces);
        }
        if !pieces.is_empty() {
            level_frame.field.set_dynamic_pieces(pieces)?;
        }
        if let Some(masonry) = &mut self.masonry {
            let mut all_pieces = level_frame
                .field
                .dynamic_mesh
                .as_ref()
                .map(|m| m.pieces.clone())
                .unwrap_or_default();
            let mats = super::masonry::MasonryMaterials {
                brick: (self.masonry_material != usize::MAX).then_some(self.masonry_material),
                shell: (self.masonry_shell_material != usize::MAX)
                    .then_some(self.masonry_shell_material),
                plain: (self.masonry_plain_material != usize::MAX)
                    .then_some(self.masonry_plain_material),
                metal: (self.masonry_metal_material != usize::MAX)
                    .then_some(self.masonry_metal_material),
                glass: (self.masonry_glass_material != usize::MAX)
                    .then_some(self.masonry_glass_material),
                roof: (self.masonry_roof_material != usize::MAX)
                    .then_some(self.masonry_roof_material),
            };
            let showcase_gpu_fracture = self.showcase.is_some();
            if !masonry.is_empty() {
                if showcase_gpu_fracture {
                    // Closed-form GPU debris: CPU publishes static wave seeds
                    // and shard templates; `fracture_wave.wgsl` evaluates every
                    // shard pose/record/node bound each active frame.
                    level_frame.field.gpu_fracture = masonry.gpu_fracture(mats);
                } else {
                    all_pieces.push(masonry.dynamic_piece(mats));
                }
            }
            if let Some(door) = &mut self.door {
                let dmat =
                    (self.door_wood_material != usize::MAX).then_some(self.door_wood_material);
                all_pieces.push(door.dynamic_piece(dmat));
            }
            if let Some(hall) = &mut self.grand_hall {
                let dmat =
                    (self.door_wood_material != usize::MAX).then_some(self.door_wood_material);
                let lamp_pts: Vec<[f32; 2]> = self.lamps.iter().map(|l| l.post).collect();
                let candle_pts: Vec<[f32; 2]> = self.candles.iter().map(|c| c.post).collect();
                all_pieces.push(hall.static_piece(dmat, &lamp_pts, &candle_pts));
                all_pieces.push(hall.props_piece(dmat));
            }
            level_frame.field.set_dynamic_pieces(all_pieces)?;
        } else if let Some(door) = &mut self.door {
            let mut all_pieces = level_frame
                .field
                .dynamic_mesh
                .as_ref()
                .map(|m| m.pieces.clone())
                .unwrap_or_default();
            let dmat = (self.door_wood_material != usize::MAX).then_some(self.door_wood_material);
            all_pieces.push(door.dynamic_piece(dmat));
            level_frame.field.set_dynamic_pieces(all_pieces)?;
        }
        self.prepare_complex_ms = complex_start.elapsed().as_secs_f64() * 1000.0;
        let observed_start = std::time::Instant::now();
        // Obs-span sub-timings (DEMO3D_OBS_TIMING=1): the water page cost
        // ~170 ms/frame here (ledger 8.56); these marks attribute it.
        let obs_timing = rheo_env::var_os("DEMO3D_OBS_TIMING").is_some();
        let mut observed = complex.observed_geometry_pages(&level_frame);
        let pages_ms = observed_start.elapsed().as_secs_f64() * 1000.0;
        let mut coarse = (*observed.caustic).clone();
        let chart_start = std::time::Instant::now();
        if let Some(water) = &self.water {
            if self.water_chart.is_none() {
                self.water_chart =
                    Some(water_caustic_chart(water, self.sky, &authored.lights));
            }
            let mut chart = self.water_chart.clone().expect("water chart cached above");
            chart.lights = authored
                .lights
                .iter()
                .filter(|light| light.caustics)
                .copied()
                .collect();
            chart.refresh_gains();
            coarse.push(chart);
        }
        let mut lens_chart = glass_caustic_chart(&self.spot);
        if self.showcase.is_some() {
            // Boost showcase floor caustic peak slightly so the real emerald
            // focused ring reads dramatically on the tiled floor.
            lens_chart = RefractiveChart::from_lens(
                0.0,
                SPHERE_CENTER,
                SPHERE_RADIUS,
                1.48,
                [1.35, 0.02, 0.55],
                0.9,
                self.spot.position,
                self.spot.radius.max(0.14),
                self.spot.color,
                280.0,
            );
        }
        coarse.push(lens_chart);
        let charts_ms = chart_start.elapsed().as_secs_f64() * 1000.0;
        let refine_start = std::time::Instant::now();
        // A fine chart is the same relation on a tighter receiver patch. It
        // goes ahead of its coarse chart so the shader's containment test
        // selects it first; the coarse chart remains the fallback.
        let mut charts = Vec::with_capacity(coarse.len() * 2 + 1);
        if rheo_env::var("DEMO3D_NO_FINE").is_ok() {
            // Diagnostic A/B: the same frame without the fine receiver chart.
            charts = coarse;
        } else {
            for chart in coarse {
                if let Some(fine) = chart.refine() {
                    charts.push(fine);
                }
                charts.push(chart);
            }
        }
        charts.truncate(MAX_CAUSTIC_CHARTS);
        if obs_timing {
            eprintln!(
                "obs span: pages {pages_ms:.2} ms, charts {charts_ms:.2} ms, refine {:.2} ms, water {}",
                refine_start.elapsed().as_secs_f64() * 1000.0,
                self.water.is_some()
            );
        }
        observed.caustic = Arc::new(charts);
        let mut glass = complex.transmissive_spheres().to_vec();
        if self.showcase.is_some() {
            // Pass showcase mirror spheres alongside transmissive lenses so
            // `shade_primary_hit` resolves infinite-precision analytic sphere
            // normals (no tessellation facets on the chrome ball).
            for sp in &self.spheres {
                if sp.material.metallic > 0.5 && sp.material.transmission <= 0.0 {
                    glass.push(sp.clone());
                }
            }
        }
        let mut room = authored;
        room.observed = Some(observed);
        // The complex's charts carry the registered material indices, not the
        // authored records.
        room.field_charts = complex.field_charts.clone();
        room.spheres = glass;
        room.panels.clear();
        room.capsules.clear();
        room.page_snapshot = None;
        self.prepare_observed_ms = observed_start.elapsed().as_secs_f64() * 1000.0;
        Ok((room, level_frame))
    }

    pub fn set_views(&mut self, views: ViewSet) {
        self.views = Some(views);
    }

    pub fn view_pages(&self, view: FieldView) -> Vec<[i32; 3]> {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.view_residency(view))
            .unwrap_or_default()
    }

    /// Rendered swarm agents (v3 P6): replace the stuck-arrow capsules with
    /// one rigid capsule per agent at its field position, plus an amber
    /// marker capsule for the obstacle disc when present. Probe-only path:
    /// the swarm's own formation gates run in `crate::swarm` tests.
    pub fn set_swarm_agents(
        &mut self,
        agents: &[[f32; 2]],
        origin: [f32; 3],
        obstacle: Option<([f32; 2], f32)>,
    ) {
        self.arrows.clear();
        for a in agents {
            let p = [origin[0] + a[0], origin[1], origin[2] + a[1]];
            self.arrows.push(Capsule::new(
                [p[0], p[1] + 0.02, p[2]],
                [p[0], p[1] + 0.9, p[2]],
                0.12,
                [0.25, 0.85, 0.75],
                0.0,
            ));
        }
        if let Some((c, r)) = obstacle {
            let p = [origin[0] + c[0], origin[1], origin[2] + c[1]];
            self.arrows.push(Capsule::new(
                [p[0], p[1] + 0.02, p[2]],
                [p[0], p[1] + 0.5, p[2]],
                r,
                [0.9, 0.6, 0.15],
                0.0,
            ));
        }
    }

    fn dynamic_capsules(&self) -> Vec<Capsule> {
        // The rotating pyramid is an animating asset: it is a boundary of the
        // dynamic section, not baked into the static observed complex. The
        // lamp posts stay observed; they do not move.
        let budget = MAX_CAPSULES.saturating_sub(self.pyramid_edges.len());
        let start = self.arrows.len().saturating_sub(budget);
        let mut capsules = self.arrows[start..].to_vec();
        if let Some(flying) = self.flying_arrow()
            && capsules.len() < MAX_CAPSULES
        {
            capsules.push(flying);
        }
        capsules.extend_from_slice(&self.pyramid_edges);
        if let Some(showcase) = &self.showcase {
            let samples = self.cloth_showcase_samples();
            let extra = showcase.capsules(&samples);
            let avail = MAX_CAPSULES.saturating_sub(capsules.len());
            capsules.extend(extra.into_iter().take(avail));
        }
        capsules
    }

    /// Sample the real implicate cloth `Shell` state on a clean 7×5 grid so
    /// Active Information needles ride the billowing fabric and blaze strictly
    /// along the true stress wave and rip edge.
    fn cloth_showcase_samples(&self) -> Vec<super::showcase::ClothFieldSample> {
        let cloth = self.cloth();
        let cols = cloth.cols;
        let rows = cloth.rows;
        if cols < 2 || rows < 2 || cloth.positions.is_empty() {
            return Vec::new();
        }
        let n = cloth.positions.len();
        let mut strain = vec![0.0f32; n];
        let mut failed = vec![false; n];
        for link in &cloth.links {
            if link.kind == rheo_dzog::shell::LinkKind::Bending {
                continue;
            }
            let s = link.state.strain.abs();
            if link.a < n {
                strain[link.a] = strain[link.a].max(s);
                if link.failed {
                    failed[link.a] = true;
                }
            }
            if link.b < n {
                strain[link.b] = strain[link.b].max(s);
                if link.failed {
                    failed[link.b] = true;
                }
            }
        }
        let gx = 7usize;
        let gy = 5usize;
        let mut out = Vec::with_capacity(gx * gy);
        for r in 0..gy {
            let row = ((r as f32 + 0.5) / gy as f32 * (rows - 1) as f32).round() as usize;
            for c in 0..gx {
                let col = ((c as f32 + 0.5) / gx as f32 * (cols - 1) as f32).round() as usize;
                let idx = row.min(rows - 1) * cols + col.min(cols - 1);
                let p = cloth.positions[idx];
                let q = cloth.rest[idx];
                let dx = p[0] - q[0];
                let dy = p[1] - q[1];
                let dz = p[2] - q[2];
                out.push(super::showcase::ClothFieldSample {
                    position: p,
                    displacement: (dx * dx + dy * dy + dz * dz).sqrt(),
                    strain: strain[idx],
                    failed: failed[idx],
                });
            }
        }
        out
    }

    pub fn flow_charts(&self) -> usize {
        self.flow.charts.len()
    }

    pub fn last_shot_x(&self) -> f32 {
        self.shot_x
    }

    /// Synthetic material slot matching `PanelKind::Brick` (available after
    /// the first `prepare_room` call; used by GPU fracture benchmarks).
    pub fn masonry_brick_material(&self) -> Option<usize> {
        (self.masonry_material != usize::MAX).then_some(self.masonry_material)
    }

    /// Add the scenic waterfall outside the door: a hanging sheet, a pool, and
    /// the downward flow chart that carries the fall.
    pub fn add_waterfall(&mut self) {
        self.water = Some(WaterSection::new());
        self.water_chart = None;
        self.water_page = true;
        // The lip throws the sheet toward the room; the fall carries it down.
        // Two charts, one field: the same priority rule the renderer uses.
        self.add_flow_chart(rheo_dzog::flow::FlowChart {
            min: [WATER_MIN[0], 3.4, WATER_MIN[2] - 0.4],
            max: [WATER_MAX[0], WATER_MAX[1], WATER_MIN[2] + 0.2],
            velocity: [0.0, 0.3, -1.0],
            buoyancy: 0.0,
            drag: 1.0,
            priority: 3.0,
        });
        self.add_flow_chart(rheo_dzog::flow::FlowChart {
            min: [WATER_MIN[0] - 0.5, 0.0, WATER_MIN[2] - 1.5],
            max: [WATER_MAX[0] + 0.5, 3.6, WATER_MIN[2] + 0.3],
            velocity: [0.0, -3.0, 0.0],
            buoyancy: 0.0,
            drag: 0.6,
            priority: 2.0,
        });
        // The fall's aeration is the same FieldChart medium as the room mist:
        // one chart record, no water-only pass. Bit 31 is the sky/sun source.
        self.field_charts.push(FieldChart {
            min: [WATER_MIN[0] - 0.6, 0.0, WATER_MIN[2] - 2.0],
            max: [WATER_MAX[0] + 0.6, 4.8, WATER_MIN[2] + 1.0],
            sources: 0x8000_0000,
            priority: WATER_CHART_PRIORITY,
            // The bounded medium march integrates the chart over its own
            // support; the old full-ray march undersampled it. The density is
            // calibrated to the corrected integral, not to the undercount.
            medium_density: 0.1,
            medium_radius: 2.2,
            medium_albedo: [0.94, 0.97, 1.0],
            medium_extinction: 0.04,
            medium_form: true,
            gi_albedo: [0.94, 0.97, 1.0],
        });
    }

    /// Drop the water section for an A/B capture; the rest of the field is
    /// untouched.
    pub fn clear_water(&mut self) {
        self.water = None;
        self.water_chart = None;
        self.field_charts
            .retain(|chart| chart.priority != WATER_CHART_PRIORITY);
    }

    /// Enable the uncluttered native-room Active Information showcase
    /// (`./demo3d.sh` and `--showcase-*`). Keeps the fast ~50 FPS room of
    /// `demo3d --bot` with crisp optical crystal & mirror chrome, rich
    /// warm-vs-cool lighting, and clean volumetric shafts.
    pub fn enable_showcase(&mut self) {
        self.showcase = Some(super::showcase::ShowcaseState::new());
        // Cinematic golden-hour exterior sky + richer meadow terrain for the
        // showcase (fixture `Scene::new()` keeps its original sky/terrain).
        // Sun sits front-right of the terrace so the active facades and targets
        // catch warm raking light while the hall's north wall stays in cool shade.
        self.sky = Sky {
            sun_direction: [0.68, 0.64, -0.36],
            sun_color: [1.0, 0.87, 0.68],
            sun_intensity: 3.1,
            horizon_color: [0.56, 0.52, 0.47],
            zenith_color: [0.028, 0.085, 0.30],
            ground_color: [0.14, 0.18, 0.12],
            haze: 0.0026,
            radiance_scale: 1.0,
        };
        let lush = [0.13, 0.205, 0.085];
        self.terrain.far.albedo = lush;
        self.terrain.far.roughness = 0.88;
        if let Some(near) = self.terrain.near.as_mut() {
            near.albedo = lush;
            near.roughness = 0.88;
        }
        // Expand the shared `HolonComplex` across the entire hall + terrace
        // world domain (`[-12..20, -0.5..5.5, -2..38]` at `0.25 m`) so
        // exterior collapsed buildings and rubble join the one complex instead
        // of being clipped at `ROOM_MIN..ROOM_MAX` (fixture `Scene::new()` is
        // untouched and stays bit-identical).
        if let Some(old_holons) = self.holons.take()
            && let Ok(world_support) = HolonSupport::new([128, 24, 160], [-12.0, -0.5, -2.0], 0.25)
        {
            let mut world = HolonComplex::new(world_support);
            let old_origin = old_holons.support.origin;
            let old_cell = old_holons.support.cell;
            let new_origin = world.support.origin;
            let new_cell = world.support.cell;
            let new_dims = world.support.dims;
            let cells: Vec<[i32; 3]> = old_holons.cells().copied().collect();
            for c in cells {
                if let Some(&region) = old_holons.get(c) {
                    let wp = [
                        old_origin[0] + (c[0] as f32 + 0.5) * old_cell,
                        old_origin[1] + (c[1] as f32 + 0.5) * old_cell,
                        old_origin[2] + (c[2] as f32 + 0.5) * old_cell,
                    ];
                    let nc = [
                        ((wp[0] - new_origin[0]) / new_cell).floor() as i32,
                        ((wp[1] - new_origin[1]) / new_cell).floor() as i32,
                        ((wp[2] - new_origin[2]) / new_cell).floor() as i32,
                    ];
                    if (0..3).all(|a| nc[a] >= 0 && (nc[a] as usize) < new_dims[a]) {
                        let _ = world.insert(nc, region);
                    }
                }
            }
            self.holon_pack = Some(std::sync::Arc::new(world.pack()));
            self.holons = Some(world);
        }
        // Upgrade the left red/white banner in showcase mode to the exact same
        // implicate hanging-fabric `Shell` law as the right cyan banner (top
        // edge clamped, free swaying canvas, active-information ripple & tear).
        // Non-showcase `Scene::new()` keeps its rigid wood slab bit-identical.
        {
            let mut red_fabric_mat = cloth_material();
            red_fabric_mat.albedo = [0.76, 0.72, 0.66];
            red_fabric_mat.accent = [0.68, 0.14, 0.10];
            red_fabric_mat.back_albedo = [0.42, 0.36, 0.32];
            let mut banner = Shell::hanging_rect(
                red_fabric_mat,
                [48, 40],
                [WOOD_MAX[0] - WOOD_MIN[0], WOOD_MAX[1] - WOOD_MIN[1]],
            );
            for point in banner
                .positions
                .iter_mut()
                .chain(banner.previous.iter_mut())
                .chain(banner.rest.iter_mut())
            {
                point[0] += WOOD_MIN[0];
                point[1] += WOOD_MIN[1];
                // Hang 4 cm clear in front of the trim plane so edge waves
                // never z-clip against the wooden border frame.
                point[2] += WOOD_MIN[2] - 0.04;
            }
            // Clear the old rigid wood slab's blocked cells from `FieldSupport`
            // and `HolonComplex` so arrows fly into the swaying canvas and
            // light passes through tears.
            let s_cell = self.projections.support.cell;
            let s_origin = self.projections.support.origin;
            let s_dims = self.projections.support.dims;
            for p in &self.wood.positions {
                let cx = ((p[0] - s_origin[0]) / s_cell).floor() as i32;
                let cy = ((p[1] - s_origin[1]) / s_cell).floor() as i32;
                let cz = ((p[2] - s_origin[2]) / s_cell).floor() as i32;
                if cx >= 0
                    && cy >= 0
                    && cz >= 0
                    && (cx as usize) < s_dims[0]
                    && (cy as usize) < s_dims[1]
                    && (cz as usize) < s_dims[2]
                {
                    let idx = (cz as usize * s_dims[1] + cy as usize) * s_dims[0] + cx as usize;
                    self.projections.support.cells[idx] =
                        rheo_dzog::projection::Occupancy::Free;
                }
            }
            if let Some(holons) = &mut self.holons {
                holons.clear_shell_component(
                    &self.wood,
                    &(0..self.wood.positions.len()).collect::<Vec<_>>(),
                );
            }
            // Apply the exact same showcase fabric law (damping, friction,
            // top edge + spaced side/corner grommets) before settling.
            banner.damping = 0.38;
            banner.material.damping = 0.38;
            banner.material.friction = 2.4;
            let b_cols = banner.cols;
            let b_rows = banner.rows;
            for row in 0..b_rows {
                if row % 6 == 0 || row == 0 {
                    banner.clamped[row * b_cols] = true;
                    banner.clamped[row * b_cols + (b_cols - 1)] = true;
                }
            }
            let dt_settle = self.projections.clock.dt;
            let grav = self.projections.gravity;
            for _ in 0..120 {
                banner.step_in_field(dt_settle, grav, &self.flow, Some(&self.projections.support));
            }
            self.wood = banner;
            self.wood_mesh_cache = None;
        }
        // Keep optical crystal lens and mirror chrome bright and jewel-like.
        if let Some(lens) = self.spheres.first_mut() {
            lens.material.albedo = [0.46, 0.94, 0.62];
            lens.material.transmission = 0.96;
            lens.material.ior = 1.48;
            lens.material.roughness = 0.02;
            lens.material.absorption = [1.35, 0.02, 0.55];
            lens.material.optical_density = 0.32;
        }
        if let Some(chrome) = self.spheres.get_mut(1) {
            if chrome.material.metallic > 0.5 {
                chrome.material.albedo = [0.92, 0.94, 0.98];
                chrome.material.roughness = 0.025;
            }
        }
        // Richer warm-vs-cool cinema lighting and crisp volumetric shafts.
        for (i, lamp) in self.lamps.iter_mut().enumerate() {
            let boost = match i {
                0 | 1 => 1.45, // warm amber back corners framing targets
                2 | 3 => 1.25, // mid-hall golden pools
                4 | 5 => 1.30, // cool sapphire front lamps for color contrast
                _ => 1.35,     // doorway accent spill
            };
            lamp.base_intensity *= boost;
            lamp.light.intensity = lamp.base_intensity;
        }
        self.spot_base_intensity = 300.0;
        self.spot.intensity = self.spot_base_intensity;
        // Showcase keeps the gravity-stable cloth strength law so nothing
        // self-tears under gravity. Pin top edge + spaced side/corner grommets
        // so arrow shots ripple like a taut archery banner without collapsing
        // into stretched hanging ribbons. `Scene::new()` gates stay identical.
        for projection in &mut self.projections.projections {
            if let Projection::Shell(shell) = projection {
                shell.damping = 0.38;
                shell.material.damping = 0.38;
                shell.material.friction = 2.4;
                let cols = shell.cols;
                let rows = shell.rows;
                for row in 0..rows {
                    if row % 6 == 0 || row == 0 {
                        shell.clamped[row * cols] = true;
                        shell.clamped[row * cols + (cols - 1)] = true;
                    }
                }
            }
        }
        let mut masonry = super::masonry::MasonryBay::new();
        masonry.set_laws(masonry_cleavage_laws());
        self.masonry_static_generation = masonry.static_generation();
        self.rubble_cell_counts.clear();
        self.rubble_prior_support.clear();
        self.rubble_prior_holon.clear();
        self.masonry = Some(masonry);
        let building_panels = super::outbuildings::panels();
        let structure = super::structure::StructureField::from_panels(&building_panels);
        self.structure_states = structure.evaluate(&[]);
        self.structure = Some(structure);
        self.structure_last_gen = 0;
        self.structure_last_stress.clear();
        self.door = Some(super::door::ArticulatedDoor::new());
        self.grand_hall = Some(super::architecture::GrandHall::new());
        self.outdoor_open = false;
        self.sync_door_support();
        // Brighten the warm amber chamber behind the back brick wall so a
        // cannonball breach visibly pours golden light through the hole.
        for candle in &mut self.candles {
            candle.base_intensity *= 2.8;
            candle.light.intensity = candle.base_intensity;
        }
        // Tighter haze so shafts read crisp instead of milky grey-green.
        self.scatter.density = 0.015;
        // Showcase hero camera: frames glass lens, chrome sphere, wood & cloth
        // targets, and the sunlit doorway terrace, aimed squarely at the
        // right-hand blue cloth target so Click/F/Arrow & E/RMB fire on it.
        self.camera = RoomCamera {
            position: [1.05, 1.98, 8.4],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
        };
        self.aim([2.75, 2.55, 19.2]);
    }

    /// Showcase uses pure room-native optics (no radial wall pulse ring).
    pub fn showcase_pulse(&self) -> Option<rheo_dzog_render::room::PulseFrame> {
        None
    }

    /// Toggle the room-native Snell lens rays & cloth strain overlay (**Space**).
    pub fn toggle_active_info(&mut self) {
        if let Some(showcase) = &mut self.showcase {
            showcase.toggle_overlay();
            self.active_info = showcase.overlay_on;
        } else {
            self.active_info = !self.active_info;
        }
    }

    /// Explicitly set the room-native optics/strain overlay (used by tour/shots/video).
    pub fn set_active_info(&mut self, enabled: bool) {
        if let Some(showcase) = &mut self.showcase {
            showcase.set_overlay(enabled);
        }
        self.active_info = enabled;
    }

    /// Author one flow chart: wind, water or fire as a state of the field.
    /// A brazier is not a Flame type: an emissive boundary, a warm medium
    /// chart (fuel/density) and an upward flow chart. The same relations as
    /// mist and wind.
    pub fn add_fire(&mut self) {
        self.spheres.push(Sphere {
            center: [6.0, 1.1, 14.0],
            radius: 0.18,
            material: PhysicalMaterial {
                albedo: [1.0, 0.55, 0.20],
                emission: 6.0,
                ..Default::default()
            },
            surface: None,
        });
        self.field_charts.push(FieldChart {
            min: [5.3, 0.6, 13.3],
            max: [6.7, 3.6, 14.7],
            sources: 0xFFFF,
            priority: 0.8,
            medium_density: 0.22,
            medium_radius: 1.2,
            medium_albedo: [1.0, 0.65, 0.35],
            medium_extinction: 0.03,
            medium_form: true,
            gi_albedo: [1.0, 0.65, 0.35],
        });
        self.add_flow_chart(rheo_dzog::flow::FlowChart {
            min: [5.3, 0.6, 13.3],
            max: [6.7, 3.6, 14.7],
            velocity: [0.0, 1.6, 0.0],
            buoyancy: 0.8,
            drag: 1.0,
            priority: 0.9,
        });
    }

    /// A gust across the cloth: one flow chart, no wind type. The cloth and
    /// the arrows sample the same field.
    pub fn add_gust(&mut self) {
        self.gust_page = true;
        self.add_flow_chart(rheo_dzog::flow::FlowChart {
            min: [0.5, 1.0, 18.3],
            max: [5.0, 4.5, 20.1],
            velocity: [0.0, 0.0, -7.0],
            buoyancy: 0.0,
            drag: 2.5,
            priority: 1.0,
        });
    }

    /// Still air: the field's empty state, not a second physics path.
    pub fn clear_flow(&mut self) {
        self.flow.charts.clear();
    }

    pub fn add_flow_chart(&mut self, chart: rheo_dzog::flow::FlowChart) {
        self.flow.charts.push(chart);
    }

    /// The demo's quality tier: fewer GI bounces, no chart GI refinement and
    /// no candle shadow strata. The direct field and lamp halos stay.
    pub fn set_performance(&mut self) {
        self.performance = true;
        self.shadow_light_budget = 2;
    }

    /// Scene quality/perf choice: one to four shadow strata.
    pub fn set_shadow_budget(&mut self, budget: u32) {
        self.shadow_light_budget = budget.clamp(1, 4);
    }

    /// A/B the chart medium without changing lights, geometry or materials.
    /// Zero density is "no participating medium", not a second light model.
    pub fn disable_chart_medium(&mut self) {
        for chart in &mut self.field_charts {
            chart.medium_density = 0.0;
        }
    }

    /// Tight local scatter chart around active volumetric fracture dust; falls
    /// back to the authored local chart when no dust is in flight.
    fn local_scatter_with_dust(&self) -> LocalScatter {
        let Some(masonry) = &self.masonry else {
            return self.local_scatter;
        };
        let puffs = masonry.dust_puffs();
        if puffs.is_empty() {
            return self.local_scatter;
        }
        let mut local = self.local_scatter;
        local.min = [f32::INFINITY; 3];
        local.max = [f32::NEG_INFINITY; 3];
        local.puff_count = 0;
        for (slot, puff) in puffs.into_iter().take(local.puffs.len()).enumerate() {
            local.puffs[slot] = puff;
            local.puff_count += 1;
            for axis in 0..3 {
                local.min[axis] = local.min[axis].min(puff.center[axis] - puff.radius);
                local.max[axis] = local.max[axis].max(puff.center[axis] + puff.radius);
            }
        }
        local
    }

    pub fn room_scene(&self) -> RoomScene {
        let mut capsules = self.posts.clone();
        // The pendant bulb hangs from the ceiling on its cord, not in mid-air.
        capsules.push(Capsule::new(
            [-2.2, 5.0, 20.0],
            [-2.2, 4.86, 20.0],
            0.012,
            [0.05, 0.05, 0.05],
            0.0,
        ));
        RoomScene {
            residual: None,
            observed: None,
            camera: self.camera,
            room_min: ROOM_MIN,
            // The water page admits the terrace to the fall; the certified room
            // scenes keep the room shell at ROOM_MAX.
            room_max: if self.water_page {
                [ROOM_MAX[0], ROOM_MAX[1], 36.0]
            } else {
                ROOM_MAX
            },
            lights: {
                let mut lights: Vec<RoomLight> = self
                    .lamps
                    .iter()
                    .chain(&self.candles)
                    .map(|lamp| lamp.light)
                    .chain(std::iter::once(self.spot))
                    .collect();
                if let Some(showcase) = &self.showcase {
                    lights.extend(showcase.lights());
                }
                if self.performance {
                    for light in &mut lights {
                        if light.room == 1 {
                            light.shadows = false;
                        }
                    }
                }
                lights
            },
            panels: {
                let mut panels = panels();
                // The wood is the dynamic section; lazy carving subtracts only
                // impacted local wall regions once a projectile hits them.
                panels.remove(0);
                if self.showcase.is_some() {
                    // Destructible outbuildings (filtering any component collapsed
                    // by the implicate StructureField) and framed material targets.
                    let building_panels = super::outbuildings::panels();
                    if let Some(structure) = &self.structure {
                        for (idx, panel) in building_panels.into_iter().enumerate() {
                            if !structure.is_panel_collapsed(idx) {
                                panels.push(panel);
                            }
                        }
                    } else {
                        panels.extend(building_panels);
                    }
                    panels.extend(super::targets::panels());
                    panels.extend(super::targets::terrace_panels());
                    panels.extend(super::targets::hall_facade_panels());
                }
                if let Some(masonry) = &self.masonry {
                    panels = masonry.carve_static_panels(panels);
                    // Showcase GPU fracture keeps re-enfolded rubble in the
                    // exact same `ShardTemplateGpu` representation (zero snap,
                    // zero Panel morph, zero static BVH rebuild on settle).
                    if self.showcase.is_none() {
                        panels.extend(masonry.settled_panels().iter().cloned());
                    }
                } else if self.brick_is_boundary() {
                    panels.remove(0);
                }
                // Settled spans are authored support, not dynamic bodies.
                for span in &self.settled_brick {
                    panels.push(Panel::new(
                        [span.min[0], span.min[1], 19.96],
                        [span.max[0], span.max[1], 20.04],
                        PanelKind::Brick,
                        [0.42, 0.24, 0.16],
                        [0.42, 0.24, 0.16],
                        0.0,
                    ));
                }
                panels
            },
            optics: Some(self.optics.clone()),
            scatter: if self.water_page || self.gust_page {
                None
            } else {
                Some(self.scatter)
            },
            local_scatter: Some(self.local_scatter_with_dust()),
            field_charts: self.field_charts.clone(),
            options: RoomOptions {
                shadow_light_budget: self.shadow_light_budget,
                // The chart GI is room-bounded; the water page's mist uses it
                // until the page owns a GI boundary. Turning it off would pass
                // p95 by deleting the mist, which is not a pass.
                outdoor_page: self.water_page,
                // Keep showcase fast at 0 extra chart bounces (matching --bot);
                // certified water/gust gates keep FIELD_CHART_BOUNCES unchanged.
                chart_bounces: if (self.water_page || self.gust_page) && self.showcase.is_none() {
                    rheo_dzog_render::room::FIELD_CHART_BOUNCES
                } else {
                    0
                },
                chart_gi_page_only: (self.water_page || self.gust_page) && self.showcase.is_none(),
                gi_threshold: if self.performance {
                    0.02
                } else {
                    RoomOptions::default().gi_threshold
                },
                gi_moment: self.showcase.is_some(),
                chart_gi: !self.performance,
                apertures: Vec::new(),
                sky_emitter: demo_flag("DEMO3D_SKY_EMITTER", false),
                relief_reflections: demo_flag(
                    "DEMO3D_RELIEF_REFLECTIONS",
                    RoomOptions::default().relief_reflections,
                ),
                exposure: demo_exposure().unwrap_or(if let Some(s) = &self.showcase {
                    s.room_mood().0
                } else {
                    RoomOptions::default().exposure
                }),
                field_gain: if let Some(s) = &self.showcase {
                    s.room_mood().1
                } else {
                    RoomOptions::default().field_gain
                },
                ambient: if let Some(s) = &self.showcase {
                    s.room_mood().2
                } else {
                    RoomOptions::default().ambient
                },
                ..RoomOptions::default()
            },
            spheres: self.spheres.clone(),
            capsules,
            side_room: Some((SIDE_MIN, SIDE_MAX)),
            portal: Some((PORTAL_MIN, PORTAL_MAX)),
            sectors: {
                let mut sectors = vec![
                    (ROOM_MIN, [ROOM_MAX[0], ROOM_MAX[1], SIDE_MIN[2]]),
                    (SIDE_MIN, SIDE_MAX),
                ];
                // The water page's terrace: the fall is at z=31.
                if self.water_page {
                    sectors.push((
                        [ROOM_MIN[0], ROOM_MIN[1], SIDE_MAX[2]],
                        [ROOM_MAX[0], ROOM_MAX[1], 36.0],
                    ));
                }
                sectors
            },
            portals: {
                let mut portals = vec![
                    Portal {
                        min: PORTAL_MIN,
                        max: PORTAL_MAX,
                        openness: self.door.as_ref().map_or(1.0, |d| d.openness()),
                        axis: PortalAxis::Z,
                    },
                    Portal {
                        min: OUTDOOR_PORTAL_MIN,
                        max: OUTDOOR_PORTAL_MAX,
                        openness: if self.outdoor_open { 1.0 } else { 0.0 },
                        axis: PortalAxis::Z,
                    },
                    Portal {
                        min: SIDE_DOOR_MIN,
                        max: SIDE_DOOR_MAX,
                        openness: 1.0,
                        axis: PortalAxis::X,
                    },
                ];
                if let Some(masonry) = &self.masonry {
                    portals.extend(masonry.shell_portals());
                }
                portals
            },
            sky: Some(self.sky),
            terrain: Some(self.terrain.clone()),
            page_snapshot: None,
        }
    }

    /// The bot's A/B control: the same scene without optical transport. The
    /// dynamic GI/scatter compute uses the same room and the disabled optics.
    pub fn optics_control(&self) -> Result<RoomScene, String> {
        let mut room = self.room_scene();
        room.optics = None;
        room.options.caustics = false;
        Ok(room)
    }

    pub fn check_optics(&self) -> Result<[f32; 3], String> {
        if self.optics.energy() <= 0.0 {
            return Err("optical medium is empty".into());
        }
        let sphere = self
            .spheres
            .iter()
            .find(|sphere| sphere.material.transmission > 0.0)
            .ok_or("no transmissive sphere")?;
        let from = [
            sphere.center[0] - sphere.radius - 0.7,
            sphere.center[1],
            sphere.center[2],
        ];
        let to = [
            sphere.center[0] + sphere.radius + 0.7,
            sphere.center[1],
            sphere.center[2],
        ];
        let t = self.optics.transmittance(from, to, 64);
        if t[0] > 0.35 || t[1] < 0.3 || t[2] < 0.2 {
            return Err(format!("sphere medium does not tint transport: {t:?}"));
        }
        Ok(t)
    }

    pub fn bot_shoot(&mut self) -> Result<(), String> {
        // Alt-fire first: the heavy section must reach the same wood target
        // through the one support and contact law.
        look_at(&mut self.camera, WOOD_CENTER);
        self.shoot_heavy();
        for _ in 0..240 {
            self.step(1.0 / 120.0)?;
        }
        if self.cannon_hits == 0 {
            return Err("cannon missed the wood target".into());
        }
        // The cannon has opened the centre; the arrows take the intact
        // left part of the same wall section.
        for target in [[-3.9, 1.7, 19.5], [-3.9, 3.1, 19.5]] {
            look_at(&mut self.camera, target);
            self.shoot();
            for _ in 0..100 {
                self.step(1.0 / 120.0)?;
            }
        }
        look_at(&mut self.camera, [3.4, 2.2, 19.2]);
        self.shoot();
        for _ in 0..120 {
            self.step(1.0 / 120.0)?;
        }
        // Every surface is a boundary: floor and side wall embed the arrow,
        // and the next shot is then possible.
        for target in [[0.0, 0.05, 12.0], [-7.8, 1.5, 12.0]] {
            look_at(&mut self.camera, target);
            self.shoot();
            for _ in 0..120 {
                self.step(1.0 / 120.0)?;
            }
            if self.flying.is_some() {
                return Err(format!("arrow did not embed at {target:?}"));
            }
        }
        self.camera.position = [0.0, 2.0, 10.5];
        look_at(&mut self.camera, [1.6, 2.4, 19.0]);
        if self.cloth_hits == 0 {
            return Err("bot missed the cloth".into());
        }
        if self.wood_hits < 2 {
            return Err("bot missed the wood target".into());
        }
        if self.cloth().failed_links() == 0 {
            return Err("cloth has no failed links".into());
        }
        Ok(())
    }

    /// A play probe: aim at the cloth, shoot, and advance a few frames so the
    /// captured frame shows the live arrow, the fresh hole, and the ripple.
    /// Aim at a world point; the caller shoots and advances the one clock.
    pub fn aim(&mut self, target: [f32; 3]) {
        look_at(&mut self.camera, target);
    }

    /// Aim at the cloth and release one arrow; the caller advances the one
    /// clock and renders.
    /// QA label: paint the cloth's reverse side magenta to identify which
    /// pixels read the back-face path. The material record is the one source,
    /// so this changes appearance only, never geometry.
    pub fn set_cloth_back_albedo(&mut self, back: [f32; 3]) {
        let index = self.cloth_material;
        if index == usize::MAX {
            return;
        }
        if let Some(complex) = &mut self.complex {
            if let Some(material) = complex.synthetic_materials.get_mut(index) {
                material.back_albedo = back;
            }
        }
    }

    /// The cloth's rim triangles: the cut faces the one rim policy publishes
    /// into its pieces. The section coverage gate must count them.
    pub fn cloth_rim_triangles(&self) -> usize {
        let cloth = self.cloth();
        cloth
            .rim_tris_keyed(cloth.rest_normal(), cloth.thickness)
            .iter()
            .map(|(_, triangles)| triangles.len())
            .sum()
    }

    pub fn cloth_shot(&mut self) {
        self.camera.position = [1.4, 2.1, 10.5];
        look_at(&mut self.camera, [3.4, 2.2, 19.2]);
        self.shoot();
    }

    pub fn cloth_probe(&mut self) -> Result<(), String> {
        self.camera.position = [1.4, 2.1, 10.5];
        look_at(&mut self.camera, [3.4, 2.2, 19.2]);
        self.shoot();
        // The cloth is 8.2 m downrange at 26 m/s: 38 frames to the plane, then
        // a few frames of visible ripple and hole growth.
        for _ in 0..44 {
            self.step(1.0 / 120.0)?;
        }
        Ok(())
    }

    pub fn bot_settle(&mut self) -> Result<(), String> {
        // A torn section is allowed to move; what must be true is that its
        // motion decays. The gate compares the tail of the settle window to
        // the peak it reached, not to a fixed speed.
        let dt = self.projections.clock.dt;
        let mut peak = 0.0f32;
        let mut tail = 0.0f32;
        for step in 0..600 {
            self.step(dt)?;
            let speed = self.cloth().max_held_speed(dt);
            peak = peak.max(speed);
            if step >= 540 {
                tail = tail.max(speed);
            }
        }
        println!("settle: peak {peak:.4} m/s tail {tail:.4} m/s");
        // 0.05 m/s is 0.4 mm per 120 Hz step: two orders below one pixel at
        // the cloth's distance. A torn flap that still micro-slips below this
        // is at rest for the field's own presentation.
        if tail > 0.05 {
            return Err(format!(
                "held body did not settle: tail {tail:.4} vs peak {peak:.4} m/s"
            ));
        }
        Ok(())
    }

    pub fn flying_arrow(&self) -> Option<Capsule> {
        self.flying.map(|flying| {
            if flying.heavy {
                // The heavy section is a ball, not a shaft: its presentation
                // radius is the section's own equal-mass sphere.
                let radius = self.projectile_at(true).cross_section;
                return Capsule::new(
                    flying.position,
                    flying.position,
                    radius,
                    [0.32, 0.30, 0.27],
                    0.0,
                );
            }
            let back = [
                flying.position[0] - flying.direction[0] * 0.45,
                flying.position[1] - flying.direction[1] * 0.45,
                flying.position[2] - flying.direction[2] * 0.45,
            ];
            Capsule::new(back, flying.position, 0.02, [0.16, 0.1, 0.06], 0.0)
        })
    }
}

/// The wood boundary record. The cloth, the wood, and the projectile share the
/// same `MaterialSection.damage` law; the wood is a matter section, not a
/// decorative panel.
fn wood_section() -> MaterialSection {
    MaterialSection {
        albedo: [0.40, 0.25, 0.12],
        pattern: 8,
        accent: [0.58, 0.10, 0.05],
        pattern_scale: 3.0,
        form: MaterialForm {
            kind: MaterialForm::WOOD,
            depth: 0.60,
            scale: 6.0,
            anisotropy: 0.8,
        },
        two_sided: true,
        back_albedo: [0.23, 0.14, 0.07],
        density: 700.0,
        stiffness: 1.0e10,
        damping: 0.2,
        damage: MaterialDamage {
            shear: 4.0e9,
            yield_strain: 0.02,
            hardening: 2.0e8,
            fracture_energy: 6.0e5,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A released wood component's rigid translation: one offset and velocity for
/// the whole component, stepped by the one clock. The shell keeps the samples
/// at rest (clamped), and the offset is applied when the piece is published.
/// A span that settled: its triangles leave the dynamic mesh and join the
/// authored panel set, so the body's dynamic slot is free and the debris is
/// static support that eviction cannot drop.
struct SettledSpan {
    key: usize,
    min: [f32; 3],
    max: [f32; 3],
}

struct ComponentFall {
    key: usize,
    min: [f32; 3],
    max: [f32; 3],
    /// The component's centroid at release: the projection point.
    center: [f32; 3],
    offset: [f32; 3],
    velocity: [f32; 3],
}

pub const WATER_MIN: [f32; 3] = [4.2, 0.15, 31.0];
pub const WATER_MAX: [f32; 3] = [7.2, 4.65, 31.0];
/// The fall's aeration chart is part of the water section, so the A/B drops it
/// with the water. The value is the chart's authored priority, not a switch.
pub const WATER_CHART_PRIORITY: f32 = 2.0;

/// The scenic water: a hanging sheet and a pool, both matter sections in their
/// own frames, plus the flow chart that will carry the fall.
struct WaterSection {
    fall: Shell,
    pool: Shell,
    material: usize,
    /// The pool's own material slot: standing water is near-opaque and
    /// calm where the fall is transmissive and aerated — one section law,
    /// two registered materials (ledger 8.70).
    pool_material: usize,
    fall_frame: MatterFrame,
    pool_frame: MatterFrame,
}

impl WaterSection {
    fn new() -> Self {
        let mut fall = Shell::hanging_rect(water_material(), [20, 24], [3.0, 4.5]);
        for point in fall
            .positions
            .iter_mut()
            .chain(fall.previous.iter_mut())
            .chain(fall.rest.iter_mut())
        {
            point[0] += WATER_MIN[0];
            point[1] += WATER_MIN[1];
            point[2] += WATER_MIN[2];
        }
        let mut pool = Shell::slab(pool_material(), [24, 16], [4.5, 5.0], 0.12);
        // The pool is the same section in the horizontal frame: its grid was
        // built in XY, so the plane is rotated (a rotation, not a new type).
        for point in pool
            .positions
            .iter_mut()
            .chain(pool.previous.iter_mut())
            .chain(pool.rest.iter_mut())
        {
            // The grid's second axis becomes world z; the slab is horizontal
            // in the frame's y plane.
            let depth = point[1];
            point[0] += 3.4;
            point[1] = 0.12;
            point[2] = depth + 28.5;
        }
        pool.clamped.fill(true);
        Self {
            fall,
            pool,
            material: usize::MAX,
            pool_material: usize::MAX,
            fall_frame: MatterFrame {
                uv_axes: [0, 1],
                uv_origin: WATER_MIN,
                uv_extent: [3.0, 4.5],
                normal_axis: 2,
                plane: WATER_MIN[2],
                push: [0.0, 0.0, 0.2],
                v_sign: 1.0,
                chip_depth: 0.0,
                chip_seed: 0,
            },
            pool_frame: MatterFrame {
                uv_axes: [0, 2],
                uv_origin: [3.4, 0.12, 28.5],
                uv_extent: [4.5, 5.0],
                normal_axis: 1,
                plane: 0.12,
                push: [0.0, 0.2, 0.0],
                v_sign: 1.0,
                chip_depth: 0.0,
                chip_seed: 0,
            },
        }
    }
}

/// Standing pool water: same section law as the fall, calm values — near
/// opaque so the slab reads as a surface, not a window onto the floor
/// tiles and caustic foci beneath it (the measured camo-blotch pool,
/// ledger 8.70).
fn pool_material() -> MaterialSection {
    MaterialSection {
        // Calm standing water, final tuning (8.71): opaque with a soft
        // specular sheen. Transmission let floor+caustics read through
        // as camo; low roughness mirrored the dark terrace in patches;
        // opaque+rough reads as a still surface under lamp light.
        transmission: 0.0,
        roughness: 0.32,
        albedo: [0.06, 0.26, 0.32],
        ..water_material()
    }
}

fn water_material() -> MaterialSection {
    MaterialSection {
        albedo: [0.22, 0.48, 0.54],
        pattern: 5,
        accent: [0.65, 0.85, 0.92],
        // Transmission/roughness tuned for a readable fall from the room
        // door: at 0.85/0.18 the sheet measured near-invisible against the
        // dark terrace (ledger 8.62 shots) — aerated falling water reads
        // brighter and more scattering than a still pool surface.
        transmission: 0.18,
        // A falling sheet is a boundary with two faces: from the room it
        // must not backface-cull away (measured invisible before, 8.62).
        two_sided: true,
        ior: 1.33,
        absorption: [0.22, 0.07, 0.05],
        density: 1000.0,
        optical_density: 1.0,
        roughness: 0.42,
        stiffness: 2.0e5,
        damping: 0.9,
        damage: MaterialDamage {
            shear: 8.0e8,
            yield_strain: 4.0,
            hardening: 1.0e6,
            fracture_energy: 1.0e9,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The pool's receiver caustic section. The boundary is the water material and
/// the source is the same sky/lights the renderer uses; the receiver is the
/// pool floor, not a hidden 64 m plane.
fn water_caustic_chart(water: &WaterSection, sky: Sky, lights: &[RoomLight]) -> RefractiveChart {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in &water.pool.rest {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let plane_y = max[1];
    let mut chart = RefractiveChart {
        min: [min[0], plane_y, min[2]],
        max: [max[0], plane_y, max[2]],
        plane_y,
        receiver_y: plane_y - water.pool.thickness.max(1.0e-4),
        form_focus: true,
        normal_form: true,
        normal: [0.0, 1.0, 0.0],
        material: water.pool.material,
        emitter_radius: 4.0,
        sun_direction: sky.sun_direction,
        sun_color: sky.sun_color,
        source_mask: CAUSTIC_SOURCE_SUN,
        wave_amplitude: 0.02,
        wave_frequency: 2.0,
        phase: 0.0,
        ior_rgb: [water.pool.material.ior; 3],
        prism: None,
        boundary: rheo_dzog_render::caustic::ChartBoundary::Surface,
        jacobian_span: 1.0,
        lens_center: [0.0; 3],
        lens_radius: 0.0,
        lens_ior: 1.0,
        lens_absorption: [0.0; 3],
        lens_density: 0.0,
        lens_light: [0.0; 3],
        lens_light_radius: 0.0,
        lens_light_color: [0.0; 3],
        lens_light_intensity: 0.0,
        lights: Vec::new(),
        caustic: vec![[1.0; 3]; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
        focus_sun: Vec::new(),
        focus_lights: Vec::new(),
    };
    chart.set_lights(
        lights
            .iter()
            .filter(|light| light.caustics)
            .copied()
            .collect(),
    );
    chart
}

/// One matter slab: `Shell::slab` in its `MatterFrame`. The wall and ceiling
/// differ only by the frame.
fn matter_shell(
    material: MaterialSection,
    frame: &MatterFrame,
    grid: [usize; 2],
    extent: [f32; 2],
    thickness: f32,
) -> Shell {
    let mut shell = Shell::slab(material, grid, extent, thickness);
    let (u, v) = (frame.uv_axes[0], frame.uv_axes[1]);
    let plane = frame.plane;
    for point in shell
        .positions
        .iter_mut()
        .chain(shell.previous.iter_mut())
        .chain(shell.rest.iter_mut())
    {
        let local = point[0];
        let across = point[1];
        let mut world = [0.0f32; 3];
        world[frame.normal_axis] = plane;
        world[u] = frame.uv_origin[u] + local;
        world[v] = frame.uv_origin[v]
            + if frame.v_sign >= 0.0 {
                across
            } else {
                extent[1] - across
            };
        *point = world;
    }
    // A matter slab is a rigid boundary: the frame holds it, and a detached
    // interior component is released by `connectivity.held`.
    shell.clamped.fill(true);
    shell
}

fn wood_shell() -> Shell {
    matter_shell(
        wood_section(),
        &WOOD_FRAME,
        [24, 20],
        WOOD_FRAME.uv_extent,
        0.15,
    )
}

/// The table is a wood section too: the existing eight-board shade, grain,
/// joint, and edge-wear relations, not a second table-only shader.
fn table_wood_section() -> MaterialSection {
    let mut section = wood_section();
    section.albedo = [0.46, 0.29, 0.15];
    section.accent = [0.62, 0.09, 0.05];
    section.pattern = 0;
    section.pattern_scale = 0.0;
    section.form = MaterialForm {
        kind: MaterialForm::WOOD,
        depth: 0.70,
        scale: 5.0,
        anisotropy: 0.85,
    };
    section.two_sided = false;
    section
}

fn table_leg_section() -> MaterialSection {
    let mut section = wood_section();
    section.albedo = [0.16, 0.10, 0.06];
    section.pattern = 2;
    section.pattern_scale = 0.0;
    section.form = MaterialForm {
        kind: MaterialForm::WOOD,
        depth: 0.40,
        scale: 8.0,
        anisotropy: 0.80,
    };
    section.two_sided = false;
    section
}

fn ceiling_section() -> MaterialSection {
    let mut section = wood_section();
    section.albedo = [0.62, 0.60, 0.56];
    section.pattern = 2;
    section.accent = [0.5; 3];
    section.pattern_scale = 0.0;
    section.form = MaterialForm::default();
    section.two_sided = false;
    section.back_albedo = [0.0; 3];
    section
}

fn brick_shell() -> Shell {
    matter_shell(
        brick_section(),
        &BRICK_FRAME,
        [40, 24],
        BRICK_FRAME.uv_extent,
        0.12,
    )
}

fn ceiling_shell() -> Shell {
    matter_shell(
        ceiling_section(),
        &CEIL_FRAME,
        [24, 16],
        CEIL_FRAME.uv_extent,
        0.12,
    )
}

/// A seeded notch on the slab's outer edge, in the wall plane. This changes
/// the emitted geometry, so the silhouette breaks; it is not a normal-map chip.
fn chip_boundary(point: [f32; 3], frame: &MatterFrame) -> [f32; 3] {
    if frame.chip_depth <= 0.0 {
        return point;
    }
    let ua = frame.uv_axes[0];
    let va = frame.uv_axes[1];
    let u = point[ua] - frame.uv_origin[ua];
    let v = point[va] - frame.uv_origin[va];
    let du = u.min(frame.uv_extent[0] - u);
    let dv = v.min(frame.uv_extent[1] - v);
    if du > 0.13 && dv > 0.13 {
        return point;
    }
    // Keep the floor contact: chips belong to the exposed top and side edges.
    if v < 0.10 {
        return point;
    }
    let (axis, inward) = if du < dv {
        (
            ua,
            if u < frame.uv_extent[0] * 0.5 {
                1.0
            } else {
                -1.0
            },
        )
    } else {
        (
            va,
            if v < frame.uv_extent[1] * 0.5 {
                1.0
            } else {
                -1.0
            },
        )
    };
    let cell = 0.12f32;
    let cu = (u / cell).floor() as i32;
    let cv = (v / cell).floor() as i32;
    let mut hash = (cu as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((cv as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add(frame.chip_seed);
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x7FEB_352D);
    hash ^= hash >> 15;
    let value = (hash & 0xFFFF) as f32 / 65535.0;
    if value < 0.42 {
        return point;
    }
    let depth = frame.chip_depth * (0.35 + 0.65 * value);
    let mut out = point;
    out[axis] += inward * depth;
    out
}

/// A seeded in-plane chip for a cut rim (the cannon hole). Outer-boundary
/// chips use `chip_boundary`; both alter emitted geometry, not a normal map.
fn chip_cut(point: [f32; 3], frame: &MatterFrame) -> [f32; 3] {
    if frame.chip_depth <= 0.0 {
        return point;
    }
    let ua = frame.uv_axes[0];
    let va = frame.uv_axes[1];
    let u = point[ua] - frame.uv_origin[ua];
    let v = point[va] - frame.uv_origin[va];
    let cell = 0.075f32;
    let cu = (u / cell).floor() as i32;
    let cv = (v / cell).floor() as i32;
    let mut hash = (cu as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((cv as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add(frame.chip_seed.rotate_left(9));
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x7FEB_352D);
    hash ^= hash >> 15;
    let value = (hash & 0xFFFF) as f32 / 65535.0;
    if value < 0.55 {
        return point;
    }
    let depth = frame.chip_depth * 0.55 * (0.25 + 0.75 * value);
    let mut out = point;
    out[ua] += if value > 0.78 { depth } else { -depth };
    out[va] += if value < 0.67 {
        depth * 0.6
    } else {
        -depth * 0.6
    };
    out
}

impl Scene {
    /// The wood's section pieces: one `DynamicPiece` per intact component,
    /// with the target's UV frame and the one synthetic material.
    /// Cache key for one section's emitted pieces: the shell's own content
    /// generation (positions quantized + failed links), the material slot,
    /// thickness, and every fall's key + offset bits. Identical key means
    /// identical pieces — the emission below is a pure function of these.
    fn matter_cache_key(
        shell: &Shell,
        material_index: usize,
        falls: &[ComponentFall],
    ) -> u64 {
        let mut hash = shell.content_generation();
        hash ^= (material_index as u64).wrapping_mul(0x9e37_79b1_85eb_ca87);
        hash = hash.wrapping_mul(1099511628211);
        hash ^= shell.thickness.to_bits() as u64;
        hash = hash.wrapping_mul(1099511628211);
        for fall in falls {
            hash ^= fall.key as u64;
            hash = hash.wrapping_mul(1099511628211);
            for axis in 0..3 {
                hash ^= fall.offset[axis].to_bits() as u64;
                hash = hash.wrapping_mul(1099511628211);
            }
        }
        hash
    }

    fn matter_mesh(
        &self,
        shell: &Shell,
        material_index: usize,
        frame: &MatterFrame,
        falls: &[ComponentFall],
        skip: &[usize],
    ) -> Vec<rheo_dzog_render::field_scene::DynamicPiece> {
        let extent = [
            frame.uv_extent[0].max(1.0e-6),
            frame.uv_extent[1].max(1.0e-6),
        ];
        let normal = {
            let length = (frame.push[0] * frame.push[0]
                + frame.push[1] * frame.push[1]
                + frame.push[2] * frame.push[2])
                .sqrt()
                .max(1.0e-9);
            [
                frame.push[0] / length,
                frame.push[1] / length,
                frame.push[2] / length,
            ]
        };
        let strain_form = shell.strain_form();
        let mut form_at: std::collections::HashMap<[u32; 3], [f32; 3]> =
            std::collections::HashMap::with_capacity(strain_form.len());
        for (point, value) in shell.positions.iter().zip(&strain_form) {
            let bits = |value: f32| if value == 0.0 { 0 } else { value.to_bits() };
            form_at
                .entry([bits(point[0]), bits(point[1]), bits(point[2])])
                .or_insert(*value);
        }
        let form_for = |point: [f32; 3]| -> [f32; 3] {
            let bits = |value: f32| if value == 0.0 { 0 } else { value.to_bits() };
            *form_at
                .get(&[bits(point[0]), bits(point[1]), bits(point[2])])
                .unwrap_or(&[0.0; 3])
        };
        let mut rims: std::collections::BTreeMap<usize, Vec<[[f32; 3]; 3]>> = shell
            .rim_tris_keyed(normal, shell.thickness)
            .into_iter()
            .collect();
        shell
            .piece_tris_keyed()
            .into_iter()
            .filter_map(|(key, triangles, (bounds_min, bounds_max))| {
                if skip.contains(&key) {
                    return None;
                }
                let mut triangles = triangles;
                if let Some(rim) = rims.remove(&key) {
                    triangles.extend(
                        rim.into_iter()
                            .map(|triangle| triangle.map(|point| chip_cut(point, frame))),
                    );
                }
                if triangles.is_empty() {
                    return None;
                }
                let offset = falls
                    .iter()
                    .find(|fall| fall.key == key)
                    .map(|fall| fall.offset)
                    .unwrap_or([0.0; 3]);
                let max_edge_sq = (shell.spacing * 2.1).powi(2);
                let mut emitted = Vec::with_capacity(triangles.len());
                for raw in triangles {
                    // Skip phantom bridge triangles spanning across a breached gap
                    // (e.g. from a pushed-back hole vertex to the intact wall rim).
                    let spans_gap = |a: [f32; 3], b: [f32; 3]| {
                        let dx = a[0] - b[0];
                        let dy = a[1] - b[1];
                        let dz = a[2] - b[2];
                        dx * dx + dy * dy + dz * dz > max_edge_sq
                    };
                    if spans_gap(raw[0], raw[1])
                        || spans_gap(raw[1], raw[2])
                        || spans_gap(raw[2], raw[0])
                    {
                        continue;
                    }
                    let corner_form = raw.map(form_for);
                    let p = raw.map(|point| {
                        let chipped = chip_boundary(point, frame);
                        [
                            chipped[0] + offset[0],
                            chipped[1] + offset[1],
                            chipped[2] + offset[2],
                        ]
                    });
                    let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
                    let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
                    let n = [
                        e1[1] * e2[2] - e1[2] * e2[1],
                        e1[2] * e2[0] - e1[0] * e2[2],
                        e1[0] * e2[1] - e1[1] * e2[0],
                    ];
                    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
                    let uv = p.map(|point| {
                        [
                            (point[frame.uv_axes[0]] - frame.uv_origin[frame.uv_axes[0]])
                                / extent[0],
                            (point[frame.uv_axes[1]] - frame.uv_origin[frame.uv_axes[1]])
                                / extent[1],
                        ]
                    });
                    emitted.push(rheo_dzog_render::room::ObservedTriangle {
                        p0: [
                            p[0][0],
                            p[0][1],
                            p[0][2],
                            if shell.material.transmission > 0.0 {
                                1.0
                            } else {
                                0.0
                            },
                        ],
                        p1: [p[1][0], p[1][1], p[1][2], 0.0],
                        p2: [
                            p[2][0],
                            p[2][1],
                            p[2][2],
                            if shell.material.transmission > 0.0 {
                                -2.0 - shell.thickness.max(1.0e-4)
                            } else {
                                -1.0
                            },
                        ],
                        normal: [
                            n[0] / length,
                            n[1] / length,
                            n[2] / length,
                            -2.0 - material_index as f32,
                        ],
                        albedo: [
                            shell.material.albedo[0],
                            shell.material.albedo[1],
                            shell.material.albedo[2],
                            0.0,
                        ],
                        // The first uv pair carries the one form's crease
                        // direction; the second pair is the material uv.
                        uv0: [corner_form[0][0], corner_form[0][1], uv[0][0], uv[0][1]],
                        uv1: [corner_form[1][0], corner_form[1][1], uv[1][0], uv[1][1]],
                        uv2: [corner_form[2][0], corner_form[2][1], uv[2][0], uv[2][1]],
                        corner_normals: [[0.0; 4]; 3],
                    });
                }
                let generation = Self::matter_cache_key(shell, material_index, falls);
                Some(rheo_dzog_render::field_scene::DynamicPiece {
                    // One body per intact wood component, minted here.
                    body: 0x2000_0000_0000_0000 | ((material_index as u64) << 32) | key as u64,
                    key: 0x2000_0000_0000_0000 | ((material_index as u64) << 32) | key as u64,
                    triangles: emitted,
                    bounds_min: [
                        bounds_min[0] + offset[0],
                        bounds_min[1] + offset[1],
                        bounds_min[2] + offset[2],
                    ],
                    bounds_max: [
                        bounds_max[0] + offset[0],
                        bounds_max[1] + offset[1],
                        bounds_max[2] + offset[2],
                    ],
                    generation,
                })
            })
            .collect()
    }
    fn wood_mesh(&self, material_index: usize) -> Vec<rheo_dzog_render::field_scene::DynamicPiece> {
        if self.showcase.is_some() {
            // Showcase left red/white banner is a swaying hanging canvas: map
            // bullseye UVs from rest coordinates so rings ride the ripples and
            // torn flaps with zero texture swimming.
            let shell = &self.wood;
            let extent = [
                (WOOD_MAX[0] - WOOD_MIN[0]).max(1.0e-6),
                (WOOD_MAX[1] - WOOD_MIN[1]).max(1.0e-6),
            ];
            let strain_form = shell.strain_form();
            let mut form_at: std::collections::HashMap<[u32; 3], [f32; 3]> =
                std::collections::HashMap::with_capacity(strain_form.len());
            for (point, value) in shell.positions.iter().zip(&strain_form) {
                let bits = |v: f32| if v == 0.0 { 0 } else { v.to_bits() };
                form_at
                    .entry([bits(point[0]), bits(point[1]), bits(point[2])])
                    .or_insert(*value);
            }
            let form_for = |point: [f32; 3]| -> [f32; 3] {
                let bits = |v: f32| if v == 0.0 { 0 } else { v.to_bits() };
                *form_at
                    .get(&[bits(point[0]), bits(point[1]), bits(point[2])])
                    .unwrap_or(&[0.0; 3])
            };
            let generation = shell.content_generation();
            return shell
                .piece_rest_tris_keyed()
                .into_iter()
                .filter_map(|(key, faces, (bounds_min, bounds_max))| {
                    if faces.is_empty() {
                        return None;
                    }
                    let mut triangles = Vec::with_capacity(faces.len());
                    for (corners, rest) in faces {
                        let e1 = [
                            corners[1][0] - corners[0][0],
                            corners[1][1] - corners[0][1],
                            corners[1][2] - corners[0][2],
                        ];
                        let e2 = [
                            corners[2][0] - corners[0][0],
                            corners[2][1] - corners[0][1],
                            corners[2][2] - corners[0][2],
                        ];
                        let n = [
                            e1[1] * e2[2] - e1[2] * e2[1],
                            e1[2] * e2[0] - e1[0] * e2[2],
                            e1[0] * e2[1] - e1[1] * e2[0],
                        ];
                        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2])
                            .sqrt()
                            .max(1.0e-9);
                        let uv = rest.map(|r| {
                            [
                                (r[0] - WOOD_MIN[0]) / extent[0],
                                (r[1] - WOOD_MIN[1]) / extent[1],
                            ]
                        });
                        let cf = corners.map(form_for);
                        triangles.push(rheo_dzog_render::room::ObservedTriangle {
                            p0: [corners[0][0], corners[0][1], corners[0][2], 0.0],
                            p1: [corners[1][0], corners[1][1], corners[1][2], 0.0],
                            p2: [corners[2][0], corners[2][1], corners[2][2], -1.0],
                            normal: [
                                n[0] / len,
                                n[1] / len,
                                n[2] / len,
                                -2.0 - material_index as f32,
                            ],
                            albedo: [
                                shell.material.albedo[0],
                                shell.material.albedo[1],
                                shell.material.albedo[2],
                                0.0,
                            ],
                            uv0: [cf[0][0], cf[0][1], uv[0][0], uv[0][1]],
                            uv1: [cf[1][0], cf[1][1], uv[1][0], uv[1][1]],
                            uv2: [cf[2][0], cf[2][1], uv[2][0], uv[2][1]],
                            corner_normals: [[0.0; 4]; 3],
                        });
                    }
                    Some(rheo_dzog_render::field_scene::DynamicPiece {
                        body: ((material_index as u64 + 1) << 40) ^ key as u64,
                        key: key as u64,
                        triangles,
                        bounds_min,
                        bounds_max,
                        generation,
                    })
                })
                .collect();
        }
        self.matter_mesh(
            &self.wood,
            material_index,
            &WOOD_FRAME,
            &self.wood_falls,
            &[],
        )
    }

    /// The frame's wood pieces through the content cache: identical pieces
    /// while the section rests, re-emitted the moment its content moves.
    /// Diagnostics keep the pure `wood_mesh` read above.
    fn wood_mesh_cached(
        &mut self,
        material_index: usize,
    ) -> Vec<rheo_dzog_render::field_scene::DynamicPiece> {
        // DEMO3D_EMIT_CACHE=0: A/B measurement bypass (always re-emit).
        if rheo_env::var_os("DEMO3D_EMIT_CACHE").is_some_and(|v| v == "0") {
            return self.wood_mesh(material_index);
        }
        let key = Self::matter_cache_key(&self.wood, material_index, &self.wood_falls);
        if let Some((cached_key, pieces)) = &self.wood_mesh_cache
            && *cached_key == key
        {
            return pieces.clone();
        }
        let pieces = self.wood_mesh(material_index);
        self.wood_mesh_cache = Some((key, pieces.clone()));
        pieces
    }

    fn ceiling_mesh(
        &self,
        material_index: usize,
    ) -> Vec<rheo_dzog_render::field_scene::DynamicPiece> {
        self.matter_mesh(&self.ceiling, material_index, &CEIL_FRAME, &[], &[])
    }

    /// Brick pieces through the cache: key adds the promoted-span skip set
    /// to the content key, since `matter_mesh` filters those components.
    fn brick_mesh_cached(&mut self) -> Vec<rheo_dzog_render::field_scene::DynamicPiece> {
        if rheo_env::var_os("DEMO3D_EMIT_CACHE").is_some_and(|v| v == "0") {
            return self.matter_mesh(
                &self.brick,
                self.brick_material,
                &BRICK_FRAME,
                &self.brick_falls,
                &self.promoted_brick(),
            );
        }
        let mut key =
            Self::matter_cache_key(&self.brick, self.brick_material, &self.brick_falls);
        for skipped in self.promoted_brick() {
            key ^= (skipped as u64).wrapping_mul(0x9e37_79b1_85eb_ca87);
            key = key.wrapping_mul(1099511628211);
        }
        if let Some((cached_key, pieces)) = &self.brick_mesh_cache
            && *cached_key == key
        {
            return pieces.clone();
        }
        let pieces = self.matter_mesh(
            &self.brick,
            self.brick_material,
            &BRICK_FRAME,
            &self.brick_falls,
            &self.promoted_brick(),
        );
        self.brick_mesh_cache = Some((key, pieces.clone()));
        pieces
    }

    fn ceiling_mesh_cached(
        &mut self,
        material_index: usize,
    ) -> Vec<rheo_dzog_render::field_scene::DynamicPiece> {
        if rheo_env::var_os("DEMO3D_EMIT_CACHE").is_some_and(|v| v == "0") {
            return self.ceiling_mesh(material_index);
        }
        let key = Self::matter_cache_key(&self.ceiling, material_index, &[]);
        if let Some((cached_key, pieces)) = &self.ceiling_mesh_cache
            && *cached_key == key
        {
            return pieces.clone();
        }
        let pieces = self.ceiling_mesh(material_index);
        self.ceiling_mesh_cache = Some((key, pieces.clone()));
        pieces
    }
}

/// The ceiling's support layer opens over the contact footprint, exactly like
/// the wall's: the hole is the section's body, not a cell.

/// One strike law for every shell section a projectile can meet (cloth,
/// wood, ceiling, brick): the impact energy density is the strain, the dent
/// is the plastic response, an optional breach push carries the crossed
/// samples along, and failed structural links open the one support where the
/// section's capture law says so. The reaction is the contact's own momentum
/// exchange (zero for a section the support simply stops). Per-target code
/// states only where the section sits (its rect test), its reaction, whether
/// it breaches or opens the support, and its counters.
/// One implicate-order strike law for every hanging fabric membrane: wakes
/// the membrane's shared `UnfoldHandle`, injects an elastic Verlet wave pulse,
/// and parts a woven seam oriented by degree-0 Bohm–Hiley active information
/// `Q = -∇²R / R`.
fn strike_fabric_active(
    shell: &mut Shell,
    lifecycle: &mut super::unfold::UnfoldHandle,
    hit: [f32; 3],
    direction: [f32; 3],
    heavy: bool,
    seed: u32,
    dt: f32,
) {
    lifecycle.wake();
    let wave_r = if heavy { 1.48 } else { 1.30 };
    let wave_v = if heavy { 17.8 } else { 16.0 };
    shell.impulse_wave(hit, direction, wave_r, wave_v, dt);
    let slit = if heavy { 0.32 } else { 0.16 };
    let tear_axis = shell.active_information_tear_axis(hit);
    shell.nucleate_tear(hit, direction, tear_axis, slit, seed, dt);
}

fn strike_shell(
    shell: &mut Shell,
    support: &mut FieldSupport,
    energy: f32,
    radius: f32,
    previous: [f32; 3],
    position: [f32; 3],
    reaction: [f32; 3],
    breach_push: Option<[f32; 3]>,
    open_support: bool,
    dt: f32,
) {
    let youngs = shell.material.youngs_modulus().max(1.0);
    let volume = (std::f32::consts::PI * radius * radius * shell.thickness).max(1.0e-6);
    let strain = (2.0 * energy / (youngs * volume)).sqrt().clamp(0.0, 1.0);
    shell.contact_capsule(previous, position, radius, reaction, strain, dt);
    if let Some(push) = breach_push {
        shell.breach(previous, position, radius, push);
    }
    if open_support {
        release_failed_cells(support, shell);
    }
}

/// Open the one support over the failed structural links themselves. The
/// breach is the failed support cells, not a radius footprint or a second AABB.
fn release_failed_cells(support: &mut FieldSupport, shell: &Shell) {
    for link in &shell.links {
        if !link.failed || link.kind != rheo_dzog::shell::LinkKind::Structural {
            continue;
        }
        for index in [link.a, link.b] {
            let point = shell.positions[index];
            let mut cell = [0usize; 3];
            let mut inside = true;
            for axis in 0..3 {
                let local = (point[axis] - support.origin[axis]) / support.cell;
                if local < 0.0 || local >= support.dims[axis] as f32 {
                    inside = false;
                    break;
                }
                cell[axis] = local.floor() as usize;
            }
            if inside {
                support.set_aperture(cell, true);
            }
        }
    }
}

fn panels() -> Vec<Panel> {
    let brick = [0.42, 0.24, 0.16];
    vec![
        // The cloth target is the SheetField section, not a flat panel: a
        // panel at the same plane would hide the deforming fabric and its
        // holes.
        Panel::new(
            WOOD_MIN,
            WOOD_MAX,
            PanelKind::Wood,
            [0.36, 0.21, 0.10],
            [0.68, 0.08, 0.06],
            3.0,
        ),
        Panel::new(
            [-8.0, 0.0, 19.96],
            [4.8, 5.0, 20.04],
            PanelKind::Brick,
            brick,
            brick,
            0.0,
        ),
        Panel::new(
            [4.8, 2.8, 19.96],
            [7.2, 5.0, 20.04],
            PanelKind::Brick,
            brick,
            brick,
            0.0,
        ),
        Panel::new(
            [7.2, 0.0, 19.96],
            [8.0, 5.0, 20.04],
            PanelKind::Brick,
            brick,
            brick,
            0.0,
        ),
        // The side room's far wall is a different material: a hole or the
        // door shows a darker room, not the same brick at a smaller scale.
        // The outdoor portal at x 5..7, y 0..2.6 is the terrace aperture.
        Panel::new(
            [-8.0, 0.0, 23.9],
            [5.0, 5.0, 24.0],
            PanelKind::Plain,
            [0.18, 0.16, 0.14],
            [0.18, 0.16, 0.14],
            0.0,
        ),
        Panel::new(
            [5.0, 2.6, 23.9],
            [7.0, 5.0, 24.0],
            PanelKind::Plain,
            [0.18, 0.16, 0.14],
            [0.18, 0.16, 0.14],
            0.0,
        ),
        Panel::new(
            [7.0, 0.0, 23.9],
            [8.0, 5.0, 24.0],
            PanelKind::Plain,
            [0.18, 0.16, 0.14],
            [0.18, 0.16, 0.14],
            0.0,
        ),
        // The glass sphere's focus lands 6 cm above this table top. The
        // receiver is the section's own surface, not a second chart plane.
        Panel {
            min: [0.0, 1.64, 17.8],
            max: [2.6, 1.70, 20.0],
            material: table_wood_section(),
            sample: None,
            solid: false,
        },
        Panel {
            min: [1.15, 0.0, 18.7],
            max: [1.35, 1.64, 18.95],
            material: table_leg_section(),
            sample: None,
            solid: false,
        },
    ]
}

fn outdoor_sky() -> Sky {
    Sky {
        sun_direction: [0.56, 0.58, 0.59],
        sun_color: [1.0, 0.88, 0.68],
        sun_intensity: 2.6,
        haze: 0.0022,
        ..Sky::default()
    }
}

/// The one ground. The terrace is not a plane beside this field: it is the
/// patch where the field flattens to the floor level at the door and then
/// rises with distance, so the door is a blend of one function rather than a
/// step between two.
const TERRACE_LEVEL: f32 = -0.2;

pub fn outdoor_height_at(x: f32, z: f32) -> f32 {
    terrain_height_at(x, z)
}

fn terrain_height_at(x: f32, z: f32) -> f32 {
    let d = z - 24.0;
    // The rise starts at the door and grows with distance. Below the door the
    // same field is the terrace, so it needs no separate definition.
    let rise_from = d.max(0.0);
    let near = (rise_from / 90.0).min(1.0);
    let rise = 0.045 * rise_from;
    let hills = near
        * (6.5 * (x * 0.013 + 0.4).sin() * (z * 0.010 + 0.7).cos()
            + 3.0 * (x * 0.034 - 0.8).sin() * (z * 0.025).sin());
    let far = 34.0 * (rise_from / 1200.0).powi(2);
    let terrace = 0.015 * (x * 0.8).sin() * (z * 0.8).cos();
    let field = rise + hills + far + terrace;
    // The flattening patch: inside the door the field is the terrace level,
    // outside it is the field. Continuous by construction.
    // Flat up to the door, then eight metres of blend: the room floor never
    // sees a lifted field, and the door is still a patch of one function.
    let t = ((d + 2.0) / 10.0).clamp(0.0, 1.0);
    let blend = t * t * (3.0 - 2.0 * t);
    let height = TERRACE_LEVEL + (field - TERRACE_LEVEL) * blend;
    // The pool is a basin, not a plane floating over the heightfield, and it is
    // cut after the blend so the basin floor is exactly the receiver.
    let dx = ((x - 5.65) / 2.6).abs();
    let dz = ((z - 31.0) / 3.0).abs();
    let basin = (1.0 - dx.max(dz)).clamp(0.0, 1.0);
    let basin = basin * basin * (3.0 - 2.0 * basin);
    height * (1.0 - basin)
}

fn terrain_layer(min: [f32; 3], max: [f32; 3], nx: usize, nz: usize) -> TerrainLayer {
    let mut heights = vec![0.0f32; nx * nz];
    for j in 0..nz {
        let z = min[2] + (j as f32 / (nz - 1) as f32) * (max[2] - min[2]);
        for i in 0..nx {
            let x = min[0] + (i as f32 / (nx - 1) as f32) * (max[0] - min[0]);
            heights[j * nx + i] = terrain_height_at(x, z);
        }
    }
    TerrainLayer {
        min,
        max,
        dims: [nx, nz],
        heights,
        albedo: [0.22, 0.30, 0.16],
        roughness: 0.8,
    }
}

/// The glass sphere as one local caustic chart. The receiver patch is the
/// spot's own light-lens axis, so the caustic lands where the source focuses
/// it rather than on an authored floor rectangle.
fn glass_caustic_chart(spot: &RoomLight) -> RefractiveChart {
    RefractiveChart::from_lens(
        // Receiver is the floor the ball stands over: the spot→lens axis
        // extended to y=0 lands the patch on the tiles in front of the
        // back wall, where a camera actually sees it. (At y=1.70 the
        // chart plane intersected no surface in the room.)
        0.0,
        SPHERE_CENTER,
        SPHERE_RADIUS,
        1.42,
        [2.2, 0.02, 0.80],
        1.4,
        spot.position,
        // The spot's own radius, not a widened blur: a 0.40 m emitter
        // washed the focused ring into a diffuse pool.
        spot.radius.max(0.15),
        spot.color,
        // Chart peak at 24 was 0.25 (invisible); 120 puts the focused ring
        // near display peak without blowing out the floor around it.
        120.0,
    )
}

fn outdoor_terrain() -> Terrain {
    // Layer resolution is fixed at TERRAIN_DIMS = 256x256; keep the near
    // terrace footprint tight so cells stay sub-metre around the buildings
    // and shadows read as smooth silhouettes rather than jagged facets.
    Terrain {
        far: terrain_layer(TERRACE_MIN, TERRACE_MAX, 256, 256),
        near: Some(terrain_layer(
            [-140.0, -4.0, TERRACE_MIN[2]],
            [140.0, 30.0, 190.0],
            256,
            256,
        )),
    }
}

pub fn move_camera(camera: &mut RoomCamera, forward: f32, strafe: f32, speed: f32, dt: f32) {
    let direction = camera.forward();
    let right = camera.right();
    camera.position[0] += (direction[0] * forward + right[0] * strafe) * speed * dt;
    camera.position[2] += (direction[2] * forward + right[2] * strafe) * speed * dt;
    let in_back_door =
        camera.position[0] >= OUTDOOR_PORTAL_MIN[0] && camera.position[0] <= OUTDOOR_PORTAL_MAX[0];
    let in_side_door =
        camera.position[2] >= SIDE_DOOR_MIN[2] && camera.position[2] <= SIDE_DOOR_MAX[2];
    if camera.position[0] > ROOM_MAX[0] {
        if in_side_door || camera.position[0] > ROOM_MAX[0] + 0.5 {
            camera.position[0] = camera.position[0].clamp(ROOM_MAX[0] + 0.2, 40.0);
            camera.position[2] = camera.position[2].clamp(0.4, 120.0);
            return;
        }
        camera.position[0] = ROOM_MAX[0] - 0.4;
    }
    if camera.position[0] > ROOM_MAX[0] - 0.4 && !in_side_door {
        camera.position[0] = ROOM_MAX[0] - 0.4;
    }
    if camera.position[2] < SIDE_MAX[2] {
        camera.position[0] = camera.position[0].clamp(ROOM_MIN[0] + 0.4, ROOM_MAX[0] - 0.4);
        if camera.position[2] > SIDE_MAX[2] - 0.4 && !in_back_door {
            camera.position[2] = SIDE_MAX[2] - 0.4;
        }
    } else {
        camera.position[0] = camera.position[0].clamp(-40.0, 40.0);
        camera.position[2] = camera.position[2].clamp(SIDE_MAX[2] + 0.2, 3800.0);
    }
}

pub fn look_at(camera: &mut RoomCamera, target: [f32; 3]) {
    let offset = [
        target[0] - camera.position[0],
        target[1] - camera.position[1],
        target[2] - camera.position[2],
    ];
    camera.yaw = offset[0].atan2(offset[2]);
    let horizontal = (offset[0] * offset[0] + offset[2] * offset[2]).sqrt();
    camera.pitch = offset[1].atan2(horizontal).clamp(-1.35, 1.35);
}

fn crossing(a: f32, b: f32, plane: f32) -> bool {
    (a < plane && b >= plane) || (a > plane && b <= plane)
}

fn plane_t(a: [f32; 3], b: [f32; 3], plane: f32) -> Option<f32> {
    let delta = b[2] - a[2];
    if delta.abs() <= 1.0e-9 {
        return None;
    }
    let t = (plane - a[2]) / delta;
    (0.0..=1.0).contains(&t).then_some(t)
}

fn in_rect(point: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    point[0] >= min[0] && point[0] <= max[0] && point[1] >= min[1] && point[1] <= max[1]
}

#[cfg(test)]
mod matter_tests {
    use super::*;

    fn tear_width(scene: &Scene) -> f32 {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for link in &scene.cloth().links {
            if !link.failed {
                continue;
            }
            // The tear's material extent: rest positions do not fall with the
            // debris, so the metric measures the hole, not where the shards
            // landed.
            let a = scene.cloth().rest[link.a];
            let b = scene.cloth().rest[link.b];
            let y = (a[1] + b[1]) * 0.5;
            min = min.min(y);
            max = max.max(y);
        }
        max - min
    }

    #[test]
    fn a_cannonball_tears_a_wider_cloth_hole_than_an_arrow() {
        let shoot = |heavy: bool| {
            let mut scene = Scene::new().expect("scene");
            scene.camera.position = [1.4, 2.1, 10.5];
            scene.aim([3.4, 2.2, 19.2]);
            if heavy {
                scene.shoot_heavy();
            } else {
                scene.shoot();
            }
            let radius = scene.projectile_at(heavy).rigid_radius();
            for _ in 0..160 {
                scene.step(1.0 / 120.0).expect("step");
            }
            (tear_width(&scene), scene.cloth().failed_links(), radius)
        };
        let (arrow_width, arrow_failed, arrow_radius) = shoot(false);
        let (ball_width, ball_failed, ball_radius) = shoot(true);
        assert!(arrow_failed > 0, "the arrow did not mark the cloth");
        assert!(ball_failed > 0, "the cannonball did not mark the cloth");
        assert!(
            ball_width > arrow_width * 1.2,
            "ball tear {ball_width:.3} / {ball_failed} links / r {ball_radius:.3} is not wider than arrow {arrow_width:.3} / {arrow_failed} links / r {arrow_radius:.3}"
        );
        assert!(
            ball_failed > arrow_failed * 5 / 4,
            "ball failed {ball_failed} links, arrow {arrow_failed}"
        );
    }

    #[test]
    fn the_damage_form_steers_the_cloth_crack_path() {
        let run = |crack_form: bool| {
            let mut scene = Scene::new().expect("scene");
            scene.cloth_mut().crack_form = crack_form;
            scene.cloth_shot();
            for _ in 0..80 {
                scene.step(1.0 / 120.0).expect("step");
            }
            let cloth = scene.cloth();
            let failed: Vec<usize> = cloth
                .links
                .iter()
                .enumerate()
                .filter(|(_, link)| link.failed)
                .map(|(index, _)| index)
                .collect();
            let form = cloth.damage_form();
            let peak = form
                .iter()
                .map(|value| {
                    (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt()
                })
                .fold(0.0f32, f32::max);
            (failed, peak)
        };
        let (on, on_peak) = run(true);
        let (off, off_peak) = run(false);
        assert!(!on.is_empty(), "the shot did not fail a link");
        assert!(on_peak > 0.0 && off_peak > 0.0, "the damage form vanished");
        assert_ne!(
            on, off,
            "the damage form did not steer the crack: on {on:?} off {off:?}"
        );
    }

    #[test]
    fn a_cannonball_opens_the_wood_shell() {
        let mut scene = Scene::new().expect("scene");
        scene.bot_shoot().expect("bot");
        assert!(scene.wood_debris() > 0, "the wood did not tear");
        scene.prepare_room().expect("frame");
        assert!(scene.wood_pieces() >= 1, "the wood published no piece");
        let (min, _) = scene.debris_bounds().expect("a released piece");
        assert!(
            min[1] < 2.0,
            "the released piece stayed in the wall: {min:?}"
        );
    }

    #[test]
    fn the_floor_under_the_wood_is_blocked() {
        let scene = Scene::new().expect("scene");
        let support = &scene.projections.support;
        let cell = [
            ((-2.3 - ROOM_MIN[0]) / 0.2) as i32,
            0,
            ((19.2 - ROOM_MIN[2]) / 0.2) as i32,
        ];
        assert!(support.blocked(cell), "floor cell {cell:?} is free");
        assert!(
            support.blocked([40, 0, 70]),
            "the room floor is not a boundary"
        );
    }

    #[test]
    fn a_released_fragment_lands_on_the_blocked_floor() {
        let mut scene = Scene::new().expect("scene");
        scene.bot_shoot().expect("bot");
        scene.prepare_room().expect("frame");
        let (min, max) = scene.debris_bounds().expect("a released piece");
        let support = &scene.projections.support;
        let cell = [
            (((min[0] + max[0]) * 0.5 - support.origin[0]) / support.cell).floor() as i32,
            0,
            (((max[2] + min[2]) * 0.5 - support.origin[2]) / support.cell).floor() as i32,
        ];
        assert!(support.blocked(cell), "the floor cell is free");
        assert!(
            min[1] < 0.4,
            "the fragment did not reach the floor: {min:?}"
        );
        // Per-vertex contact: no sample of any released piece is inside a
        // blocked cell once the piece has settled.
        for piece in scene.wood_mesh(scene.wood_material) {
            if piece.bounds_min[2] >= WOOD_MIN[2] - 0.1 {
                continue;
            }
            for triangle in piece.triangles {
                for point in [triangle.p0, triangle.p1, triangle.p2] {
                    let index = [
                        ((point[0] - support.origin[0]) / support.cell).floor() as i32,
                        ((point[1] - support.origin[1]) / support.cell).floor() as i32,
                        ((point[2] - support.origin[2]) / support.cell).floor() as i32,
                    ];
                    if index.iter().any(|value| *value < 0)
                        || index[0] as usize >= support.dims[0]
                        || index[1] as usize >= support.dims[1]
                        || index[2] as usize >= support.dims[2]
                    {
                        continue;
                    }
                    assert!(
                        !support.blocked(index),
                        "a released vertex is inside blocked cell {index:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn released_fragments_do_not_overlap() {
        let mut scene = Scene::new().expect("scene");
        scene.bot_shoot().expect("bot");
        scene.prepare_room().expect("frame");
        let pieces: Vec<_> = scene
            .wood_mesh(scene.wood_material)
            .into_iter()
            .filter(|piece| piece.bounds_min[2] < WOOD_MIN[2] - 0.1)
            .collect();
        assert!(pieces.len() > 1, "fewer than two released pieces");
        for left in 0..pieces.len() {
            for right in left + 1..pieces.len() {
                let a = &pieces[left];
                let b = &pieces[right];
                let separated = (0..3).any(|axis| {
                    a.bounds_max[axis] <= b.bounds_min[axis] + 1.0e-3
                        || b.bounds_max[axis] <= a.bounds_min[axis] + 1.0e-3
                });
                assert!(separated, "pieces {left}/{right} overlap");
            }
        }
    }

    #[test]
    fn the_ceiling_is_the_same_slab_in_a_rotated_frame() {
        let mut ceiling = ceiling_shell();
        assert!(
            ceiling
                .positions
                .iter()
                .all(|point| (point[1] - CEIL_MIN[1]).abs() < 1.0e-6
                    && point[0] >= CEIL_MIN[0] - 1.0e-5
                    && point[0] <= CEIL_MAX[0] + 1.0e-5
                    && point[2] >= CEIL_MIN[2] - 1.0e-5
                    && point[2] <= CEIL_MAX[2] + 1.0e-5),
            "the ceiling is not framed in XZ"
        );
        let failed = ceiling.breach(
            [CEIL_MIN[0] + 2.0, 4.8, CEIL_MIN[2] + 1.2],
            [CEIL_MIN[0] + 2.0, 5.2, CEIL_MIN[2] + 1.2],
            0.3,
            [0.0, 0.6, 0.0],
        );
        assert!(failed > 0, "the ceiling breach cleared no sample");
        assert!(
            ceiling
                .positions
                .iter()
                .any(|point| point[1] > CEIL_MAX[1] + 0.5),
            "no breached sample left the ceiling plane"
        );
        assert!(
            !ceiling.piece_tris().is_empty(),
            "the ceiling published no face"
        );
    }
}

#[cfg(test)]
mod terrain_tests {
    use super::*;

    /// Fold 5: the terrace is the flattening patch of the one heightfield.
    #[test]
    fn terrace_is_flat_inside_and_the_pool_is_not_lifted() {
        // Inside the door the field is the terrace level exactly.
        assert!((terrain_height_at(0.0, 18.0) - TERRACE_LEVEL).abs() < 1.0e-6);
        assert!((terrain_height_at(5.65, 22.0) - TERRACE_LEVEL).abs() < 1.0e-6);
        // The pool basin is the receiver: zero, not lifted by the hills.
        assert!(terrain_height_at(5.65, 31.0).abs() < 1.0e-6);
    }

    #[test]
    fn the_door_is_a_blend_not_a_step() {
        let inside = terrain_height_at(2.0, 23.9);
        let outside = terrain_height_at(2.0, 24.1);
        assert!(
            (inside - outside).abs() < 0.05,
            "door step {} -> {}",
            inside,
            outside
        );
        // And it still rises with distance, so the outdoor relief survives.
        assert!(terrain_height_at(2.0, 80.0) > terrain_height_at(2.0, 30.0));
    }
}

#[cfg(test)]
mod v28_tests {
    use super::*;

    #[test]
    fn table_is_a_wood_board_section() {
        let table = panels()
            .into_iter()
            .find(|panel| panel.min == [0.0, 1.64, 17.8])
            .expect("table panel");
        assert_eq!(table.material.pattern, 0, "table planks");
        assert_eq!(table.material.form.kind, MaterialForm::WOOD);
        assert!(table.material.form.depth > 0.5);
    }

    #[test]
    fn brick_chips_move_the_outline_but_not_the_floor() {
        let frame = &BRICK_FRAME;
        let mut side_moved = 0;
        for index in 0..40 {
            let v = 0.2 + index as f32 * 0.11;
            let p = [BRICK_MIN[0], BRICK_MIN[1] + v, BRICK_MIN[2]];
            let chipped = chip_boundary(p, frame);
            assert!(chipped[0] >= p[0] - 1.0e-6, "chip must move inward");
            if chipped[0] > p[0] + 1.0e-5 {
                side_moved += 1;
            }
        }
        assert!(side_moved >= 4, "side chips {side_moved}");
        let mut top_moved = 0;
        for index in 0..30 {
            let x = -7.8 + index as f32 * 0.4;
            let p = [x, BRICK_MAX[1] - 0.03, BRICK_MIN[2]];
            let chipped = chip_boundary(p, frame);
            if chipped[1] < p[1] - 1.0e-5 {
                top_moved += 1;
            }
        }
        assert!(top_moved >= 3, "top chips {top_moved}");
        let floor = [BRICK_MIN[0], BRICK_MIN[1] + 0.05, BRICK_MIN[2]];
        assert_eq!(chip_boundary(floor, frame), floor);
        let a = chip_boundary([BRICK_MIN[0], 2.4, BRICK_MIN[2]], frame);
        let b = chip_boundary([BRICK_MIN[0], 2.4, BRICK_MIN[2]], frame);
        assert_eq!(a, b, "chip field is deterministic");

        let mut cut_moved = 0;
        for index in 0..30 {
            let p = [-6.0 + index as f32 * 0.12, 1.7, BRICK_MIN[2]];
            let chipped = chip_cut(p, frame);
            if chipped != p {
                cut_moved += 1;
            }
        }
        assert!(cut_moved >= 3, "cut-rim chips {cut_moved}");
    }

    #[test]
    fn player_collision_blocks_lamps_closed_door_intact_wall_and_allows_open_door_and_breach() {
        let mut scene = Scene::build(false).expect("build scene");
        scene.enable_showcase();

        // 1. Blocked by floor lamp post.
        let lamp_xz = scene.lamps[0].post;
        scene.camera.position = [lamp_xz[0], 1.7, lamp_xz[1] - 0.6];
        scene.camera.yaw = 0.0;
        scene.camera.pitch = 0.0;
        for _ in 0..30 {
            scene.move_player(1.0, 0.0, 4.0, 1.0 / 60.0);
        }
        let d_lamp = ((scene.camera.position[0] - lamp_xz[0]).powi(2)
            + (scene.camera.position[2] - lamp_xz[1]).powi(2))
        .sqrt();
        assert!(d_lamp >= 0.30, "walked into lamp post (d={d_lamp:.3})");

        // 2. Blocked by closed articulated double oak door.
        let door_cx = 0.5 * (PORTAL_MIN[0] + PORTAL_MAX[0]);
        scene.camera.position = [door_cx, 1.7, 19.0];
        for _ in 0..45 {
            scene.move_player(1.0, 0.0, 4.0, 1.0 / 60.0);
        }
        assert!(
            scene.camera.position[2] < PORTAL_MIN[2] - 0.25,
            "walked through closed door (z={:.3})",
            scene.camera.position[2]
        );

        // 3. Opening the door lets player walk straight through into side room.
        scene.toggle_outdoor();
        for _ in 0..240 {
            scene.step(1.0 / 120.0).expect("step door open");
        }
        for _ in 0..45 {
            scene.move_player(1.0, 0.0, 4.0, 1.0 / 60.0);
        }
        assert!(
            scene.camera.position[2] > PORTAL_MIN[2] + 0.5,
            "blocked by open door (z={:.3})",
            scene.camera.position[2]
        );

        // 4. Blocked by intact MasonryBay brick wall.
        scene.camera.position = [-6.2, 1.7, 19.0];
        for _ in 0..45 {
            scene.move_player(1.0, 0.0, 4.0, 1.0 / 60.0);
        }
        assert!(
            scene.camera.position[2] < PORTAL_MIN[2] - 0.25,
            "walked through intact brick bay (z={:.3})",
            scene.camera.position[2]
        );

        // 5. After cannonball breach opens the brick bay, player walks right through.
        if let Some(masonry) = &mut scene.masonry {
            masonry.strike([-6.2, 1.1, 19.96], [0.0, 0.0, 1.0], 26.0);
            for _ in 0..200 {
                masonry.step(1.0 / 120.0);
            }
        }
        scene.camera.position = [-6.2, 1.7, 19.0];
        for _ in 0..55 {
            scene.move_player(1.0, 0.0, 4.0, 1.0 / 60.0);
        }
        assert!(
            scene.camera.position[2] > PORTAL_MIN[2] + 0.5,
            "blocked by breached brick hole (z={:.3})",
            scene.camera.position[2]
        );
    }

    #[test]
    fn showcase_projectile_lazily_breaches_wall_and_updates_room_panels() {
        let mut scene = Scene::build(false).expect("build scene");
        scene.enable_showcase();
        scene.camera.position = [-4.55, 2.15, 12.6];
        scene.aim([-5.55, 2.05, 19.96]);
        scene.shoot_immediate(true);
        for _ in 0..132 {
            scene.step(1.0 / 120.0).expect("step");
        }
        let m = scene.masonry.as_ref().expect("masonry");
        assert!(m.regions.len() >= 1, "projectile should lazily carve wall region(s)");
        assert!(m.total_count() >= 60);
        let region = m.regions[0].clone();
        assert!(
            (region.spec.front - 19.96).abs() < 1.0e-3,
            "first breach must be the dividing brick wall front face"
        );
        let room = scene.room_scene();
        let covered = room.panels.iter().any(|p| {
            p.min[0] <= region.u0 + 1.0e-3
                && p.max[0] >= region.u1 - 1.0e-3
                && p.min[1] <= region.v0 + 1.0e-3
                && p.max[1] >= region.v1 - 1.0e-3
                && (p.min[2] - region.spec.front).abs() < 0.02
        });
        assert!(!covered, "breach hole should cut static wall panel");
    }

    #[test]
    fn lazy_wall_carving_breaches_three_arbitrary_wall_locations_with_zero_precut() {
        let mut scene = Scene::build(false).expect("build scene");
        scene.enable_showcase();

        // Pre-impact: zero bricks, zero carved regions, and the original static
        // brick wall panel remains whole (no hard-coded bay pre-cut).
        let masonry = scene.masonry.as_ref().expect("showcase masonry");
        assert!(masonry.is_empty());
        assert!(masonry.regions.is_empty());
        let room = scene.room_scene();
        let full_brick_panel = room.panels.iter().any(|p| {
            (p.min[0] - (-8.0)).abs() < 1.0e-3
                && (p.max[0] - 4.8).abs() < 1.0e-3
                && (p.min[1] - 0.0).abs() < 1.0e-3
                && (p.max[1] - 5.0).abs() < 1.0e-3
                && (p.min[2] - 19.96).abs() < 1.0e-3
        });
        assert!(full_brick_panel, "pre-impact wall must remain whole (no precut bay)");
        assert!(!room.panels.iter().any(|p| {
            (p.min[0] - (-8.0)).abs() < 1.0e-3
                && (p.max[0] - crate::demo3d::masonry::BAY_MIN_X).abs() < 1.0e-3
        }), "pre-impact panels must not contain old bay surround");
        // Pre-impact A/B: lazy masonry path yields pixel-identical scene panels
        // to the baseline without any masonry carver at all.
        let mut baseline = Scene::build(false).expect("build baseline");
        baseline.enable_showcase();
        baseline.masonry = None;
        assert_eq!(room.panels, baseline.room_scene().panels);
        assert_eq!(room.portals, baseline.room_scene().portals);

        // Shoot three arbitrary locations across distinct walls/materials:
        // 1) left brick dividing wall, 2) right brick wall panel beside door,
        // 3) side-room far plain stone wall.
        let shots: [([f32; 3], [f32; 3], usize); 3] = [
            ([-6.4, 1.9, 19.96], [0.0, 0.0, 1.0], 30),
            ([6.0, 3.6, 19.96], [0.0, 0.0, 1.0], 20),
            ([-2.5, 2.0, 23.9], [0.0, 0.0, 1.0], 8),
        ];
        for (idx, (target, dir, expected_min)) in shots.into_iter().enumerate() {
            let masonry = scene.masonry.as_mut().expect("showcase masonry");
            let scheduled = masonry.strike(target, dir, 26.0);
            assert!(
                scheduled >= expected_min,
                "shot {idx} at {target:?} scheduled only {scheduled} bricks"
            );
            assert!(
                masonry.dust_puffs().len() >= 2,
                "shot {idx} stamps volumetric dust plumes"
            );
            if idx == 2 {
                // Plain/plaster wall maps to the low-energy punch-through law,
                // so its breach is smaller than a full brick-wall breach.
                assert!(
                    scheduled < 20,
                    "plain wall should punch a local hole, scheduled {scheduled}"
                );
            }
            assert_eq!(masonry.regions.len(), idx + 1, "shot {idx} lazily carved one region");
            let created = masonry.total_count();
            for _ in 0..240 {
                masonry.step(1.0 / 120.0);
            }
            assert!(
                masonry.bound_count() < created,
                "shot {idx} should release bound bricks"
            );
            assert!(
                masonry.residual_count() >= 6,
                "shot {idx} should produce settled residual debitage"
            );
            // Carved wall panel must be subtracted (no full original panel spanning the hole)
            let (hole_front, hole_u0, hole_u1, hole_v0, hole_v1) = {
                let masonry = scene.masonry.as_ref().expect("showcase masonry");
                let r = &masonry.regions[idx];
                (r.spec.front, r.u0, r.u1, r.v0, r.v1)
            };
            let room = scene.room_scene();
            let covered = room.panels.iter().any(|p| {
                p.min[0] <= hole_u0 + 1.0e-3
                    && p.max[0] >= hole_u1 - 1.0e-3
                    && p.min[1] <= hole_v0 + 1.0e-3
                    && p.max[1] >= hole_v1 - 1.0e-3
                    && (p.min[2] - hole_front).abs() < 0.02
            });
            assert!(!covered, "shot {idx} hole should cut the static wall panel");
        }
    }

    #[test]
    fn fracture_dust_publishes_tight_local_scatter_volume() {
        use rheo_dzog_render::room::MAX_SCATTER_PUFFS;
        let mut scene = Scene::build(false).expect("build");
        scene.enable_showcase();
        let base = scene.local_scatter;
        assert_eq!(scene.local_scatter_with_dust(), base);
        scene
            .masonry
            .as_mut()
            .expect("masonry")
            .strike([-6.4, 1.9, 19.96], [0.0, 0.0, 1.0], 26.0);
        let local = scene.local_scatter_with_dust();
        assert!(local.puff_count >= 2, "strike stamps dust puffs");
        assert!(local.puff_count as usize <= MAX_SCATTER_PUFFS);
        let brick_dust = masonry_cleavage_laws().dust_brick;
        for puff in &local.puffs[..local.puff_count as usize] {
            assert!(puff.radius > 0.0 && puff.density > 0.0);
            assert_eq!(puff.albedo, brick_dust);
            for axis in 0..3 {
                assert!(local.min[axis] <= puff.center[axis] - puff.radius + 1.0e-5);
                assert!(local.max[axis] >= puff.center[axis] + puff.radius - 1.0e-5);
            }
        }
        let extent = [
            local.max[0] - local.min[0],
            local.max[1] - local.min[1],
            local.max[2] - local.min[2],
        ];
        assert!(
            extent.iter().all(|e| *e < 4.0),
            "tight dust AABB: {extent:?}"
        );
        assert_eq!(scene.room_scene().local_scatter, Some(local));
        let before_caps = scene.dynamic_capsules().len();
        for _ in 0..260 {
            scene
                .masonry
                .as_mut()
                .expect("masonry")
                .step(1.0 / 120.0);
        }
        assert!(
            scene
                .masonry
                .as_ref()
                .expect("masonry")
                .dust_puffs()
                .is_empty(),
            "dust re-enfolds after its lifetime"
        );
        assert_eq!(scene.local_scatter_with_dust(), base);
        assert!(scene.dynamic_capsules().len() <= before_caps);
    }

    #[test]
    fn settled_rubble_reenfolds_into_static_holons_and_reunfolds() -> Result<(), String> {
        let mut scene = Scene::build(false)?;
        scene.enable_showcase();
        scene
            .masonry
            .as_mut()
            .expect("masonry")
            .strike([-6.4, 1.9, 19.96], [0.0, 0.0, 1.0], 26.0);
        for _ in 0..240 {
            scene
                .masonry
                .as_mut()
                .expect("masonry")
                .step(1.0 / 120.0);
        }
        let residual = scene.masonry.as_ref().expect("masonry").residual_count();
        assert!(residual >= 6, "settled bricks become residual rubble");
        assert_eq!(
            scene.masonry.as_ref().expect("masonry").settled_panels().len(),
            residual
        );
        let (_, frame) = scene.prepare_room()?;
        // Showcase GPU fracture keeps re-enfolded residual rubble in the exact
        // same `ShardTemplateGpu` buffer (no duplicate static Panel boxes).
        let gpu_shards = frame
            .field
            .gpu_fracture
            .as_ref()
            .expect("gpu fracture owns active and re-enfolded rubble")
            .shards
            .len();
        assert!(gpu_shards >= residual);
        assert!(
            !scene.rubble_cell_counts.is_empty(),
            "residual rubble blocks static FieldSupport cells"
        );
        assert!(
            scene.masonry_static_generation == scene.masonry.as_ref().expect("masonry").static_generation(),
            "static generation synced"
        );
        let before_unfold = scene.masonry.as_ref().expect("masonry").residual_count();
        let pose = scene.masonry.as_ref().expect("masonry").residual_rubble()[0].pose;
        let unfolded = scene.masonry.as_mut().expect("masonry").unfold_rubble_at(
            [pose[0], pose[1], pose[2]],
            [0.0, 1.0, 0.0],
            14.0,
        );
        assert!(unfolded >= 1, "shooting settled rubble unfolds bricks again");
        assert!(scene.masonry.as_ref().expect("masonry").residual_count() < before_unfold);
        let (_, _) = scene.prepare_room()?;
        assert!(
            scene.holons.is_some() && scene.holon_pack.is_some(),
            "static HolonComplex remains the support authority"
        );
        Ok(())
    }

    #[test]
    fn outbuildings_are_rendered_carvable_and_destructible() -> Result<(), String> {
        let mut scene = Scene::build(false)?;
        scene.enable_showcase();
        let room = scene.room_scene();
        let authored = crate::demo3d::outbuildings::panels().len();
        let outside = room
            .panels
            .iter()
            .filter(|panel| panel.max[2] > 24.0 && panel.min[2] > 24.0)
            .count();
        assert!(
            outside >= authored,
            "both outbuildings contribute static panels outside the hall: {outside} < {authored}"
        );
        let targets = crate::demo3d::outbuildings::strike_targets();
        for (index, (point, dir)) in targets.iter().enumerate() {
            let before = scene
                .masonry
                .as_ref()
                .expect("masonry")
                .regions
                .len();
            let scheduled = scene
                .masonry
                .as_mut()
                .expect("masonry")
                .strike(*point, *dir, 26.0);
            assert!(scheduled > 0, "outbuilding {index} wall must be carvable");
            let masonry = scene.masonry.as_ref().expect("masonry");
            assert_eq!(masonry.regions.len(), before + 1);
            let region = masonry.regions.last().expect("region");
            assert!(
                region.spec.front > 26.0,
                "outbuilding {index} region is outside the starting building"
            );
            for _ in 0..240 {
                scene
                    .masonry
                    .as_mut()
                    .expect("masonry")
                    .step(1.0 / 120.0);
            }
            assert!(
                scene.masonry.as_ref().expect("masonry").residual_count() > 0,
                "outbuilding {index} debris settles and re-enfolds"
            );
        }
        let (room, frame) = scene.prepare_room()?;
        assert!(room.validate().is_ok(), "exterior scene validates");
        assert!(frame.field.gpu_fracture.is_some());
        Ok(())
    }

    #[test]
    fn material_targets_carve_and_pillar_collapses_through_scene_step() -> Result<(), String> {
        let mut scene = Scene::build(false)?;
        scene.enable_showcase();
        let targets = crate::demo3d::targets::targets();
        for (idx, target) in targets.iter().enumerate() {
            scene.camera.position = [target.strike[0], target.strike[1], target.front - 2.4];
            scene.aim(target.strike);
            scene.shoot_immediate(true);
            for _ in 0..120 {
                scene.step(1.0 / 120.0)?;
            }
            let masonry = scene.masonry.as_ref().expect("masonry");
            let region = masonry
                .regions
                .iter()
                .find(|r| {
                    r.spec.style == target.style
                        && (r.spec.front - target.front).abs() < 0.05
                })
                .ok_or_else(|| {
                    format!(
                        "target {idx} {} was not carved; regions={:?} hits={}",
                        target.name,
                        masonry
                            .regions
                            .iter()
                            .map(|r| (r.spec.style, r.spec.front))
                            .collect::<Vec<_>>(),
                        scene.brick_hits
                    )
                })?;
            assert!(masonry.total_count() > 0);
            let (hole_front, hole_u0, hole_u1, hole_v0, hole_v1) =
                (region.spec.front, region.u0, region.u1, region.v0, region.v1);
            let room = scene.room_scene();
            let covered = room.panels.iter().any(|panel| {
                panel.min[0] <= hole_u0 + 1.0e-3
                    && panel.max[0] >= hole_u1 - 1.0e-3
                    && panel.min[1] <= hole_v0 + 1.0e-3
                    && panel.max[1] >= hole_v1 - 1.0e-3
                    && (panel.min[2] - hole_front).abs() < 0.02
            });
            assert!(!covered, "target {idx} {} panel must be carved", target.name);
            for _ in 0..300 {
                scene.step(1.0 / 120.0)?;
            }
            assert!(
                scene.masonry.as_ref().expect("masonry").residual_count() > 0,
                "target {idx} {} releases settled rubble",
                target.name
            );
        }
        let pillar = &targets[2];
        let fallen = scene
            .masonry
            .as_ref()
            .expect("masonry")
            .residual_rubble()
            .iter()
            .filter(|record| {
                let x = record.rest_p[0];
                let y = record.rest_p[1];
                let z = record.rest_p[2];
                x > pillar.x0 - 0.1
                    && x < pillar.x1 + 0.1
                    && z > pillar.front - 0.1
                    && z < pillar.front + pillar.depth + 0.1
                    && y > pillar.base + 0.8
                    && record.pose[1] < y - 0.35
            })
            .count();
        assert!(
            fallen >= 4,
            "load-bearing pillar upper courses collapse after the base cut: {fallen}"
        );
        let (room, frame) = scene.prepare_room()?;
        assert!(room.validate().is_ok());
        assert!(frame.field.gpu_fracture.is_some());
        Ok(())
    }

    #[test]
    fn cannonball_breaches_outbuilding_wall_through_scene_step() -> Result<(), String> {
        let mut scene = Scene::build(false)?;
        scene.enable_showcase();
        let target = crate::demo3d::outbuildings::strike_targets()[0].0;
        scene.camera.position = [target[0], target[1], target[2] - 2.4];
        scene.aim([target[0], target[1], target[2]]);
        scene.shoot_immediate(true);
        for _ in 0..90 {
            scene.step(1.0 / 120.0)?;
        }
        let masonry = scene.masonry.as_ref().expect("masonry");
        let region = masonry
            .regions
            .iter()
            .find(|region| region.spec.front > 27.0)
            .ok_or_else(|| {
                format!(
                    "cannonball should carve the outbuilding front wall; regions={:?} hits={} last={:?} flying={:?} target={target:?}",
                    masonry
                        .regions
                        .iter()
                        .map(|r| (r.spec.plane, r.spec.front, r.spec.style))
                        .collect::<Vec<_>>(),
                    scene.brick_hits,
                    scene.last_impact,
                    scene.flying.as_ref().map(|f| (f.position, f.heavy))
                )
            })?;
        assert_eq!(region.spec.style, crate::demo3d::masonry::WallStyle::Brick);
        assert!(masonry.total_count() > 0);
        let (hole_front, hole_u0, hole_u1, hole_v0, hole_v1) =
            (region.spec.front, region.u0, region.u1, region.v0, region.v1);
        let room = scene.room_scene();
        let covered = room.panels.iter().any(|panel| {
            panel.min[0] <= hole_u0 + 1.0e-3
                && panel.max[0] >= hole_u1 - 1.0e-3
                && panel.min[1] <= hole_v0 + 1.0e-3
                && panel.max[1] >= hole_v1 - 1.0e-3
                && (panel.min[2] - hole_front).abs() < 0.02
        });
        assert!(!covered, "outbuilding breach cuts the solid wall panel");
        // A side wall on an X plane also carves its solid panel.
        let side = crate::demo3d::masonry::carvable_walls()
            .into_iter()
            .find(|spec| {
                spec.plane == crate::demo3d::masonry::WallPlane::X && spec.front > 9.0
            })
            .ok_or("east outbuilding side wall")?;
        let side_point = [
            side.front,
            0.5 * (side.v0 + side.v1),
            0.5 * (side.u0 + side.u1),
        ];
        let scheduled = scene
            .masonry
            .as_mut()
            .expect("masonry")
            .strike(side_point, [1.0, 0.0, 0.0], 26.0);
        assert!(scheduled > 0, "outbuilding X-plane side wall carves");
        let (_, frame) = scene.prepare_room()?;
        assert!(frame.field.gpu_fracture.is_some());
        Ok(())
    }

    #[test]
    fn cannonball_stops_at_first_solid_wall_and_spares_second_wall() -> Result<(), String> {
        let mut scene = Scene::build(false)?;
        scene.enable_showcase();
        let west = &crate::demo3d::outbuildings::buildings()[0];
        let base_w = crate::demo3d::outbuildings::floor_height(west);
        let front_target = [-6.8, base_w + 1.2, west.z0];
        scene.camera.position = [front_target[0], front_target[1], front_target[2] - 2.6];
        scene.aim(front_target);
        scene.shoot_immediate(true);
        // Step long enough that an unstopped cannonball would cross the entire
        // building and breach the back wall too.
        for _ in 0..180 {
            scene.step(1.0 / 120.0)?;
        }
        assert!(
            scene.flying.is_none(),
            "cannonball must stop after breaching the first solid wall"
        );
        let masonry = scene.masonry.as_ref().expect("masonry");
        let hit_front = masonry
            .regions
            .iter()
            .any(|r| r.spec.plane == crate::demo3d::masonry::WallPlane::Z && (r.spec.front - west.z0).abs() < 0.05);
        let hit_back = masonry
            .regions
            .iter()
            .any(|r| r.spec.plane == crate::demo3d::masonry::WallPlane::Z && (r.spec.front - (west.z1 - crate::demo3d::masonry::BRICK_D)).abs() < 0.05);
        assert!(hit_front, "first wall must be breached");
        assert!(!hit_back, "second wall behind the first must remain intact");
        Ok(())
    }
}
