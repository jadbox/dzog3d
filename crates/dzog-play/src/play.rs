//! RheoPlay bundle shell: load a procedural seed, show a menu, render with
//! `rheo-dzog-render`, and record frames. Bevy is presentation only; this
//! headless binary owns no scene pixels.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::process::Command;

use rheo_bundle::{read_manifest, read_section};
use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog::unfoldment::UnfoldOptions as WindowOptions;
use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::room::{Occupancy, 
    Capsule, Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
};
use rheo_relations::{PlaneClass, RelationGraph};

use crate::body::{CreatureSpec, enemy_body};
use crate::unfold::{HologramInput, UnfoldOptions, solve_hologram, unfold_hologram};
use crate::learn;
use crate::nav::{BODY_HEIGHT, STEP_HEIGHT};
use serde::Deserialize;

use crate::config::{ResolvedConfig, RunConfig};
use rheo_dzog::implicate::SeedBiomeMethods as _;
use crate::scene_runtime::{
    DEFAULT_STREAM_STEP, DEFAULT_WALK_SPEED, FIELD_COMPLEX_BOUNCES, FIELD_COMPLEX_RADIUS,
    GI_DIMS,
};

/// The seed's playable extent: its own span, not a target.
///
/// A mission chain shorter than the body's diameter cannot be walked, only
/// stood on, so the seed is not a candidate for P2. Everything is measured from
/// the scene the bundle already carries: the chain the mission would ask for,
/// the free span of the room, and the clearance at the seed camera.
fn report_extent(scene: &RoomScene, walked: f32) -> bool {
    let layout = Interactable::mission_layout(scene);
    let chain = [layout.key, layout.door, layout.enemy, layout.exit];
    let span: f32 = chain
        .windows(2)
        .map(|w| {
            let d = [w[1][0] - w[0][0], w[1][2] - w[0][2]];
            (d[0] * d[0] + d[1] * d[1]).sqrt()
        })
        .sum();
    let (dx, dz) = (
        scene.room_max[0] - scene.room_min[0],
        scene.room_max[2] - scene.room_min[2],
    );
    let diagonal = (dx * dx + dz * dz).sqrt();
    let clearance = [
        scene.camera.position[0] - scene.room_min[0],
        scene.room_max[0] - scene.camera.position[0],
        scene.camera.position[2] - scene.room_min[2],
        scene.room_max[2] - scene.camera.position[2],
    ]
    .into_iter()
    .fold(f32::INFINITY, f32::min);
    const BODY_RADIUS: f32 = 0.4;
    // The floor is the body's own width: shorter than that the body stood on the
    // chain rather than walking it. Nothing above it is a target.
    let minimum = 2.0 * BODY_RADIUS;
    let qualified = walked >= minimum && clearance + 1.0e-3 >= BODY_RADIUS;
    println!(
        "extent: walked {walked:.2} m of room {dx:.2} x {dz:.2} (diagonal {diagonal:.2}), \
         mission chain {span:.2} m, camera clearance {clearance:.2} m, floor {minimum:.2} m -> {}",
        if qualified { "QUALIFIED" } else { "UNQUALIFIED" }
    );
    qualified
}

/// Player options.
#[derive(Clone, Debug)]
pub struct PlayOptions {
    pub bundle: PathBuf,
    pub play: bool,
    pub frames: u32,
    pub width: u32,
    pub height: u32,
    pub record: Option<PathBuf>,
    pub record_video: Option<PathBuf>,
    /// Fast preview directory: renders a small frame set without AV1 encoding.
    /// Preview warm-up defaults to 8 frames unless `diagnostic.warmup` is set.
    pub preview: Option<PathBuf>,
    /// When set with `--preview`, sample this many evenly spaced poses across
    /// the full `--frames` timeline instead of rendering every frame.
    pub preview_samples: Option<u32>,
    /// Runtime measured-appearance overlay (observed-world v2 JSON or
    /// field-materials JSON) applied to the loaded bundle without repacking.
    pub appearance_overlay: Option<PathBuf>,
    /// Persistent control-file studio: render on `shot`/`pose` commands without
    /// restarting the process (control JSON path from `--studio-control` /
    /// `control.path`).
    pub studio: bool,
    pub studio_control: Option<PathBuf>,
    /// Render a still from this pose instead of the bundle camera. The pose is
    /// `{position, yaw, pitch, fov_deg}`; it is an observer projection, not a
    /// second camera type.
    pub pose: Option<PathBuf>,
    /// A list of poses to render in one process: the renderer, the uploads and
    /// the field solve are paid once for the batch, not once per observer.
    /// The camera is an observer idempotent; the field does not depend on it.
    /// The sentinel `evidence` interpolates the bundle's observed OBSV camera
    /// path over the requested frame count.
    pub poses: Option<PathBuf>,
    pub fps: f32,
    pub window: bool,
    pub bundles: Option<PathBuf>,
    pub session: bool,
    pub bot: bool,
    pub combat: bool,
    pub learned: bool,
    pub projectile: bool,
    pub analog: bool,
    pub first_person: bool,
    pub mission: bool,
    /// Print the seed's playable extent and stop: the gate that decides whether
    /// P2 can be asked of this scene at all.
    pub extent: bool,
    /// Walk the field's own support (B1): the same occupancy the density march
    /// reads becomes the standing surface. The tour is the gate that look and
    /// touch are one surface.
    pub walk: bool,
    pub weapon: usize,
    pub no_armor: bool,
    pub palette: Option<PathBuf>,
    /// Internal render scale before the final recorded size. `1.0` renders at
    /// the full output resolution; `0.9` renders 90% and bilinearly resolves
    /// to the output. A presentation/cost knob, not a second renderer.
    pub render_scale: f32,
    /// Supersample factor for the recorded image: render at `ssaa x` and box
    /// filter down. This is the one measured remedy for edge aliasing; `1`
    /// keeps the native cost.
    pub ssaa: u32,
    /// Temporal blend weight for the recorded image, `0` (off) to `0.9`. The
    /// recorded frame is `mix(previous, current, 1 - temporal)`, so a sub-pixel
    /// camera step no longer reaches the file at full amplitude. Presentation
    /// only; the scene clock is untouched.
    pub temporal: f32,
    /// Clamp the history into the current 3x3 colour range before blending.
    /// On: no trail, less smoothing at edges. Off: stronger smoothing, visible trail.
    pub temporal_clamp: bool,
    /// Enable the sky as one emitter in the active set (the constant-measure
    /// case of the one visibility operator). Off by default: a page-carried
    /// seed already carries the sky it saw.
    pub sky_emitter: bool,
    /// A body plan as data: the actor's form, loaded from JSON. A generator is
    /// online when its output is data, so the loop is edit -> run, no rebuild.
    pub plan: Option<PathBuf>,
    /// Write the default plan here and stop: the editable start of that loop.
    pub export_plan: Option<PathBuf>,
    /// Deterministic run manifest with source/observer/biome/closure/route/
    /// render digests, route visits, timings and render settings.
    pub manifest: Option<PathBuf>,
    /// Unified runtime trace (JSONL events): route visits, lighting closure
    /// and completion, replacing ad-hoc debug environment switches.
    pub trace: Option<PathBuf>,
    /// Parameters JSON layer; precedence is bundle/config < params < CLI < run.
    pub params: Option<PathBuf>,
    /// Explicit CLI config overlay (only flags actually provided).
    pub cli_config: RunConfig,
}

/// Inferred exact-architecture lighting contrast. The seed LightingClosure
/// supplies the measured ambient/direct balance; measured field/texture
/// shading flatness then selects how much of that balance remains as light
/// pools versus flat ambient fill. No fixed style contrast survives (G6).
fn architecture_contrast_law(
    lighting: Option<&rheo_dzog::transport_moment::LightingClosure>,
    flatness: Option<f32>,
) -> (f32, f32) {
    let light_gain = lighting.map_or(0.5, |closure| closure.light_gain);
    let flat = flatness.map_or(0.0, |value| value.clamp(0.0, 1.0));
    let pool = 1.0 - flat;
    let ambient = 1.0 + 0.5 * pool;
    let direct = (9.2 * light_gain * pool.powi(3)).max(0.001);
    (ambient, direct)
}

/// One excitation read from the scene record. The radius is the canonical
/// `rheo_dzog::pulse::FieldPulse::radius` value on the delivered-frame clock.
#[derive(Clone, Copy, Debug)]
pub struct PulseSpec {
    pub origin: [f32; 3],
    pub speed: f32,
    pub width: f32,
    pub intensity: f32,
    pub color: [f32; 3],
    pub start: f32,
    pub end: f32,
    pub form: f32,
    /// Volumetric dust/air gain for the same front.
    pub air: f32,
    /// Source magnitude. Normalized out of every projection: the response is
    /// form, not force. Carried so the scientist cut can print the
    /// counterfactual; `frame` never reads it as a gain.
    pub amplitude: f32,
}

impl PulseSpec {
    fn frame(&self, time: f32) -> Option<rheo_dzog_render::room::PulseFrame> {
        if time < self.start || time > self.end {
            return None;
        }
        let pulse = rheo_dzog::FieldPulse::new(self.origin, self.speed, self.width)
            .with_form(self.form);
        Some(rheo_dzog_render::room::PulseFrame {
            origin: self.origin,
            radius: pulse.radius(time - self.start),
            width: self.width,
            intensity: self.intensity,
            color: self.color,
            form: self.form,
            air: self.air,
        })
    }
}

/// A dynamic silk lattice: vertical and horizontal capsules whose control
/// points are displaced by the same `PulseSample` strain. This is geometry,
/// not a static panel; the renderer's dynamic capsule section carries it.
#[derive(Clone, Copy, Debug)]
pub struct ClothSpec {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub columns: u32,
    pub rows: u32,
    pub radius: f32,
    pub color: [f32; 3],
    pub amplitude: f32,
}

impl ClothSpec {
    fn shell(&self) -> rheo_dzog::shell::Shell {
        let material = rheo_dzog::material::MaterialSection {
            albedo: self.color,
            roughness: 0.60,
            accent: [0.45, 0.40, 0.33],
            form: rheo_dzog::material::MaterialForm {
                kind: rheo_dzog::material::MaterialForm::WEAVE,
                depth: 0.020,
                scale: 12.0,
                anisotropy: 0.7,
            },
            stiffness: 45.0,
            damping: 0.10,
            damage: rheo_dzog::material::MaterialDamage {
                // Silk is strong in tension: it flexes and recovers long
                // before it tears. A 0.4% yield made every collision event a
                // fragmentation event.
                shear: 18.0,
                yield_strain: 0.020,
                hardening: 0.0,
                fracture_energy: 5.0e3,
                ..Default::default()
            },
            ..Default::default()
        };
        let extent = [self.max[0] - self.min[0], self.max[1] - self.min[1]];
        let mut shell = rheo_dzog::shell::Shell::slab(
            material,
            [self.columns as usize, self.rows as usize],
            extent,
            0.01,
        );
        for (index, point) in shell.positions.iter_mut().enumerate() {
            let column = index % self.columns as usize;
            let row = index / self.columns as usize;
            point[0] = self.min[0] + column as f32 * extent[0] / (self.columns - 1).max(1) as f32;
            point[1] = self.min[1] + row as f32 * extent[1] / (self.rows - 1).max(1) as f32;
            point[2] = self.min[2];
        }
        shell.rest = shell.positions.clone();
        shell.previous = shell.positions.clone();
        for row in 0..self.rows as usize {
            if row + 1 == self.rows as usize {
                for column in 0..self.columns as usize {
                    shell.clamped[row * self.columns as usize + column] = true;
                }
            }
        }
        shell
    }
}

fn step_shell(
    shell: &mut rheo_dzog::shell::Shell,
    amplitude: f32,
    time: f32,
    pulse: Option<&PulseSpec>,
    support: Option<&rheo_dzog::projection::FieldSupport>,
) {
    if let Some(p) = pulse.filter(|p| time >= p.start) {
        let field = rheo_dzog::FieldPulse::new(p.origin, p.speed, p.width).with_form(p.form);
        let local = time - p.start;
        for (point, previous) in shell.positions.iter_mut().zip(shell.previous.iter_mut()) {
            let sample = field.sample(*point, local);
            // The ripple is a modulation of the front, not a second world
            // clock: without the band it displaces the whole scene at t=0 and
            // tears a resting sheet before the wave has arrived.
            let ripple = (point[0] * 4.0 + point[1] * 3.0 + time * 2.0).sin();
            let offset = amplitude * (sample.strain + 0.18 * ripple * sample.band);
            point[2] += offset;
            previous[2] += offset;
        }
    }
    shell.step_in_field(
        1.0 / 24.0,
        [0.0, -9.81, 0.0],
        &rheo_dzog::flow::VelocityField::default(),
        support,
    );
}
fn cloth_mesh(
    shell: &rheo_dzog::shell::Shell,
    material_index: usize,
    albedo: [f32; 3],
) -> (Vec<rheo_dzog_render::room::ObservedTriangle>, [f32; 3], [f32; 3]) {
    let mut faces = shell.surface_tris();
    faces.extend(shell.fragment_tris());
    let mut triangles = Vec::with_capacity(faces.len());
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for [a, b, c] in faces {
        for point in [a, b, c] {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
        triangles.push(rheo_dzog_render::room::ObservedTriangle {
            p0: [a[0], a[1], a[2], 0.0],
            p1: [b[0], b[1], b[2], 0.0],
            p2: [c[0], c[1], c[2], -1.0],
            normal: [
                n[0] / length,
                n[1] / length,
                n[2] / length,
                -2.0 - material_index as f32,
            ],
            albedo: [albedo[0], albedo[1], albedo[2], 0.0],
            uv0: [0.0, 0.0, a[0], a[1]],
            uv1: [0.0, 0.0, b[0], b[1]],
            uv2: [0.0, 0.0, c[0], c[1]],
            corner_normals: [[0.0; 4]; 3],
        });
    }
    // A sheet shades as one skin: weld shared corners and average face normals,
    // so folds read as curvature, not a grid of flat quads.
    rheo_dzog_render::room::smooth_observed_normals(&mut triangles);
    (triangles, min, max)
}

/// A pulse-driven wood plank: a Shell section with wood stiffness and a low
/// fracture energy. The pulse strain drives link failure; fragments publish as
/// dynamic mesh triangles.
#[derive(Clone, Copy, Debug)]
pub struct WoodSpec {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub columns: u32,
    pub rows: u32,
    pub thickness: f32,
    pub color: [f32; 3],
    pub amplitude: f32,
}

impl WoodSpec {
    fn shell(&self) -> rheo_dzog::shell::Shell {
        let material = rheo_dzog::material::MaterialSection {
            albedo: self.color,
            roughness: 0.8,
            form: rheo_dzog::material::MaterialForm {
                kind: rheo_dzog::material::MaterialForm::WOOD,
                depth: 0.012,
                scale: 6.0,
                anisotropy: 0.8,
            },
            stiffness: 200.0,
            damage: rheo_dzog::material::MaterialDamage {
                shear: 30.0,
                yield_strain: 0.010,
                hardening: 0.0,
                // Self-weight is below the splinter threshold; the pulse is
                // above it. The old 0.06 broke the plank during warm-up.
                fracture_energy: 5.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let extent = [self.max[0] - self.min[0], self.max[1] - self.min[1]];
        let mut shell = rheo_dzog::shell::Shell::slab(
            material,
            [self.columns as usize, self.rows as usize],
            extent,
            self.thickness.max(0.005),
        );
        for (index, point) in shell.positions.iter_mut().enumerate() {
            let column = index % self.columns as usize;
            let row = index / self.columns as usize;
            point[0] = self.min[0] + column as f32 * extent[0] / (self.columns - 1).max(1) as f32;
            point[1] = self.min[1] + row as f32 * extent[1] / (self.rows - 1).max(1) as f32;
            point[2] = self.min[2];
        }
        shell.rest = shell.positions.clone();
        shell.previous = shell.positions.clone();
        for row in 0..self.rows as usize {
            for column in [0usize, self.columns as usize - 1] {
                shell.clamped[row * self.columns as usize + column] = true;
            }
        }
        shell
    }
}

/// A pulse-driven swarm: motes organize on the front's nodal ring. The ring
/// radius is the canonical `FieldPulse::radius`; no agent steers another.
#[derive(Clone, Copy, Debug)]
pub struct SwarmSpec {
    pub center: [f32; 3],
    pub count: u32,
    pub radius: f32,
    pub size: f32,
    pub color: [f32; 3],
    pub emission: f32,
    /// Court bounds `[min_x, min_z, max_x, max_z]`; the nodal ring is confined
    /// to the room, never outside its walls.
    pub bounds: [f32; 4],
}

impl SwarmSpec {
    fn capsules(&self, time: f32, pulse: Option<&PulseSpec>) -> Vec<rheo_dzog_render::room::Capsule> {
        let count = self.count.clamp(1, 128);
        let radius = pulse.map_or(time * 0.3, |p| {
            let local = (time - p.start).max(0.0);
            rheo_dzog::FieldPulse::new(p.origin, p.speed, p.width).with_form(p.form).radius(local)
        });
        let ring = radius.min(self.radius).max(0.35);
        let rx = (self.bounds[2] - self.center[0])
            .min(self.center[0] - self.bounds[0])
            .max(0.35);
        let rz = (self.bounds[3] - self.center[2])
            .min(self.center[2] - self.bounds[1])
            .max(0.35);
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let angle = i as f32 / count as f32 * std::f32::consts::TAU + time * 0.5;
            let node = 0.5 + 0.5 * (angle * 3.0 + time * 1.7).sin();
            let y = self.center[1] + 0.30 * (angle * 3.0 + time * 1.7).sin();
            let x = self.center[0] + ring.min(rx) * angle.cos();
            let z = self.center[2] + ring.min(rz) * angle.sin();
            let mut capsule = rheo_dzog_render::room::Capsule::new(
                [x, y, z],
                [x, y + 0.01, z],
                self.size,
                self.color,
                self.emission * (0.55 + 0.45 * node),
            );
            capsule.material.roughness = 0.4;
            out.push(capsule);
        }
        out
    }
}

#[derive(Deserialize)]
struct SwarmJson {
    center: [f32; 3],
    #[serde(default = "swarm_count")]
    count: u32,
    #[serde(default = "swarm_radius")]
    radius: f32,
    #[serde(default = "swarm_size")]
    size: f32,
    #[serde(default = "swarm_color")]
    color: [f32; 3],
    #[serde(default = "swarm_emission")]
    emission: f32,
    #[serde(default = "swarm_bounds")]
    bounds: [f32; 4],
}

fn swarm_count() -> u32 { 48 }
fn swarm_radius() -> f32 { 4.0 }
fn swarm_size() -> f32 { 0.018 }
fn swarm_color() -> [f32; 3] { [0.75, 0.95, 0.55] }
fn swarm_emission() -> f32 { 1.2 }
fn swarm_bounds() -> [f32; 4] { [-4.06, -22.06, 3.66, -15.54] }

fn load_swarm_spec(path: &Path) -> Option<SwarmSpec> {
    let bytes = std::fs::read(path).ok()?;
    let section = read_section(&bytes, "scene").ok()?;
    let json: serde_json::Value = serde_json::from_slice(&section).ok()?;
    let swarm: SwarmJson = serde_json::from_value(json.get("swarm")?.clone()).ok()?;
    Some(SwarmSpec {
        center: swarm.center,
        count: swarm.count,
        radius: swarm.radius,
        size: swarm.size,
        color: swarm.color,
        emission: swarm.emission,
        bounds: swarm.bounds,
    })
}

#[derive(Deserialize)]
struct WoodJson {
    min: [f32; 3],
    max: [f32; 3],
    #[serde(default = "wood_columns")]
    columns: u32,
    #[serde(default = "wood_rows")]
    rows: u32,
    #[serde(default = "wood_thickness")]
    thickness: f32,
    #[serde(default = "wood_color")]
    color: [f32; 3],
    #[serde(default = "wood_amplitude")]
    amplitude: f32,
}

fn wood_columns() -> u32 { 16 }
fn wood_rows() -> u32 { 4 }
fn wood_thickness() -> f32 { 0.03 }
fn wood_color() -> [f32; 3] { [0.30, 0.20, 0.12] }
fn wood_amplitude() -> f32 { 0.45 }

fn load_wood_spec(path: &Path) -> Option<WoodSpec> {
    let bytes = std::fs::read(path).ok()?;
    let section = read_section(&bytes, "scene").ok()?;
    let json: serde_json::Value = serde_json::from_slice(&section).ok()?;
    let wood: WoodJson = serde_json::from_value(json.get("wood")?.clone()).ok()?;
    Some(WoodSpec {
        min: wood.min,
        max: wood.max,
        columns: wood.columns,
        rows: wood.rows,
        thickness: wood.thickness,
        color: wood.color,
        amplitude: wood.amplitude,
    })
}

#[derive(Deserialize)]
struct ClothJson {
    min: [f32; 3],
    max: [f32; 3],
    #[serde(default = "cloth_columns")]
    columns: u32,
    #[serde(default = "cloth_rows")]
    rows: u32,
    #[serde(default = "cloth_radius")]
    radius: f32,
    #[serde(default = "cloth_color")]
    color: [f32; 3],
    #[serde(default = "cloth_amplitude")]
    amplitude: f32,
}

fn cloth_columns() -> u32 { 12 }
fn cloth_rows() -> u32 { 10 }
fn cloth_radius() -> f32 { 0.012 }
fn cloth_color() -> [f32; 3] { [0.62, 0.57, 0.49] }
fn cloth_amplitude() -> f32 { 0.18 }

fn load_cloth_spec(path: &Path) -> Option<ClothSpec> {
    let bytes = std::fs::read(path).ok()?;
    let section = read_section(&bytes, "scene").ok()?;
    let json: serde_json::Value = serde_json::from_slice(&section).ok()?;
    let cloth: ClothJson = serde_json::from_value(json.get("cloth")?.clone()).ok()?;
    Some(ClothSpec {
        min: cloth.min,
        max: cloth.max,
        columns: cloth.columns,
        rows: cloth.rows,
        radius: cloth.radius,
        color: cloth.color,
        amplitude: cloth.amplitude,
    })
}

impl Default for PlayOptions {
    fn default() -> Self {
        Self {
            bundle: PathBuf::new(),
            play: false,
            frames: 1,
            width: 640,
            height: 360,
            record: None,
            record_video: None,
            preview: None,
            preview_samples: None,
            appearance_overlay: None,
            studio: false,
            studio_control: None,
            pose: None,
            poses: None,
            fps: 30.0,
            window: false,
            bundles: None,
            session: false,
            bot: false,
            combat: false,
            learned: false,
            projectile: false,
            analog: false,
            first_person: false,
            mission: false,
            extent: false,
            walk: false,
            weapon: 0,
            no_armor: false,
            palette: None,
            render_scale: 1.0,
            ssaa: 1,
            temporal: 0.0,
            temporal_clamp: true,
            sky_emitter: false,
            plan: None,
            export_plan: None,
            manifest: None,
            trace: None,
            params: None,
            cli_config: RunConfig::default(),
        }
    }
}

/// Run the shell: menu only, or play/render.
pub fn run(options: &PlayOptions) -> Result<(), String> {
    // The generator's output as data: the editable start of the online loop.
    if let Some(path) = options.export_plan.as_ref() {
        let plan = crate::body::humanoid_plan(crate::body::HumanoidBuild::guard());
        let text = serde_json::to_string_pretty(&plan)
            .map_err(|error| format!("plan: {error}"))?;
        std::fs::write(path, text).map_err(|error| format!("plan: {error}"))?;
        println!("plan: {}", path.display());
        return Ok(());
    }
    if options.bundle.as_os_str().is_empty() {
        return Err("play: --bundle is required".into());
    }
    set_actor_plan(options.plan.as_deref());
    // Resolve the typed config before any scene/support/density/field load so
    // bundle config, params, CLI and compatibility env agree on one result.
    let resolved = crate::config::resolve_run_config(
        &options.bundle,
        options.params.as_deref(),
        &options.cli_config,
    )
    .map_err(|error| error.to_string())?;
    let (manifest, scene, derived, bodies) =
        load_scene_with_config(&options.bundle, &resolved.config)?;
    if !options.play {
        println!(
            "{}",
            menu_report(&options.bundle, &manifest, scene.as_ref(), derived)
        );
        return Ok(());
    }
    let mut scene = scene.ok_or(
        "play: bundle has neither a usable `scene` section nor a relation graph with a ground plane. Run --menu to inspect.",
    )?;
    let mut options = options.clone();
    if let Some(enabled) = resolved.config.walk.enabled {
        options.walk = enabled;
    }
    resolved
        .config
        .render
        .apply_to_room_options(&mut scene.options);
    if options.sky_emitter {
        scene.options.sky_emitter = true;
    }
    if options.window {
        return crate::play_window::run(&options, scene, &resolved);
    }
    record(&scene, &bodies, &options, &resolved)
}

#[derive(serde::Deserialize)]
struct PaletteJson {
    colors: Vec<[u8; 3]>,
}

/// Ordered 4×4 Bayer threshold in [-0.5, 0.5].
const BAYER4: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

fn load_palette(path: &Path) -> Result<Vec<[u8; 3]>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let palette: PaletteJson =
        serde_json::from_str(&text).map_err(|error| format!("palette: {error}"))?;
    if palette.colors.is_empty() || palette.colors.len() > 256 {
        return Err("palette needs 1..=256 colours".into());
    }
    Ok(palette.colors)
}

/// Quantise the RGBA frame to an observed palette with ordered dithering.
/// This is a presentation law: no bitmap is sampled.
pub fn quantize_rgba(rgba: &mut [u8], width: u32, height: u32, palette: &[[u8; 3]], dither: f32) {
    if palette.is_empty() {
        return;
    }
    for y in 0..height {
        for x in 0..width {
            let index = ((y * width + x) * 4) as usize;
            if index + 2 >= rgba.len() {
                continue;
            }
            let threshold =
                (BAYER4[(y % 4) as usize][(x % 4) as usize] / 16.0 - 0.5) * 22.0 * dither;
            let mut best = palette[0];
            let mut best_distance = u32::MAX;
            let pixel = [
                (rgba[index] as f32 + threshold).clamp(0.0, 255.0) as u8,
                (rgba[index + 1] as f32 + threshold).clamp(0.0, 255.0) as u8,
                (rgba[index + 2] as f32 + threshold).clamp(0.0, 255.0) as u8,
            ];
            for colour in palette {
                let dr = pixel[0] as i32 - colour[0] as i32;
                let dg = pixel[1] as i32 - colour[1] as i32;
                let db = pixel[2] as i32 - colour[2] as i32;
                let distance = (dr * dr + dg * dg + db * db) as u32;
                if distance < best_distance {
                    best_distance = distance;
                    best = *colour;
                }
            }
            rgba[index..index + 3].copy_from_slice(&best);
        }
    }
}

/// Validate a bundle and return its manifest, scene (explicit or derived), and
/// whether the scene was derived from relations.
/// The bodies the player animates: a discovered capsule plus its observed
/// world track. Built from the same scene section the renderer loads.
fn parse_bodies(bytes: &[u8]) -> Result<Vec<BodyTrack>, String> {
    let json: SceneJson = serde_json::from_slice(bytes)
        .map_err(|error| format!("scene bodies: {error}"))?;
    let mut bodies = Vec::new();
    for actor in &json.actors {
        let Some(world) = actor.world.as_ref() else {
            continue;
        };
        let Some(capsule) = json
            .capsules
            .iter()
            .position(|capsule| capsule.body == Some(actor.id))
        else {
            continue;
        };
        let track: Vec<(f32, [f32; 3])> = world
            .track
            .iter()
            .map(|point| (point.t, point.position))
            .collect();
        if track.len() < 2 {
            continue;
        }
        bodies.push(BodyTrack {
            capsule,
            height: world.height.max(0.05),
            floor: world.support.as_deref() != Some("surface"),
            pickup: actor.kind.as_deref() == Some("item"),
            track,
        });
    }
    Ok(bodies)
}

/// The observer's own screen-locked appearance (the held weapon or hands).
///
/// It is not a world body: the seed carries it in its own section with the
/// `observed-overlay` relation, and the player composites it as the observer's
/// face after the 3-D render (and after the roll) and before the HUD.
pub struct PlayOverlay {
    /// Normalized `[x0, y0, x1, y1]` in the source frame.
    pub rect: [f32; 4],
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// The world's door relations: an aperture, and the leaf that closes it. The
/// generator cuts the opening in a wall and names its support; the session is what
/// opens it.
/// The actor's form, from data when a plan is given, else the engine's build.
///
/// A body is a plan: segments with a parent, a layer, a role, radii and blends.
/// Keeping it in JSON makes the generator online -- the loop is edit, run -- and
/// keeps every extraction, fit and material as data rather than as code that
/// needs a compiler between two observations.
/// The one body plan of this run, with the file it came from and that file's
/// timestamp: the online loop watches the plan, so an edit reaches the frame
/// without a restart.
struct PlanState {
    path: std::path::PathBuf,
    modified: Option<std::time::SystemTime>,
    plan: crate::body::BodyPlan,
}

static PLAN: std::sync::Mutex<Option<PlanState>> = std::sync::Mutex::new(None);

/// A body's palette is an observation of its own crop, so it is data like the
/// form. The plan JSON may carry `palette` (radiance, as photographed); the
/// engine converts it to albedo with the same radiance relation the fit uses.
/// Without it the palette comes from the observed hologram, which is a room when
/// the detector cropped a wall -- measured: a guard rendered 0.161/0.169/0.212
/// against a source 0.533/0.388/0.263.
static PLAN_PALETTE: std::sync::Mutex<Option<[f32; 15]>> = std::sync::Mutex::new(None);

fn read_plan(path: &Path) -> Option<(crate::body::BodyPlan, Option<std::time::SystemTime>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    if let Some(palette) = value.get("palette") {
        let channel = |name: &str| -> Option<[f32; 3]> {
            let array = palette.get(name)?.as_array()?;
            Some([
                array.first()?.as_f64()? as f32,
                array.get(1)?.as_f64()? as f32,
                array.get(2)?.as_f64()? as f32,
            ])
        };
        if let (Some(skin), Some(dark), Some(bone), Some(armor), Some(eye)) = (
            channel("skin"),
            channel("dark"),
            channel("bone"),
            channel("armor"),
            channel("eye"),
        ) {
            let mut flat = [0.0f32; 15];
            flat[0..3].copy_from_slice(&skin);
            flat[3..6].copy_from_slice(&dark);
            flat[6..9].copy_from_slice(&bone);
            flat[9..12].copy_from_slice(&armor);
            flat[12..15].copy_from_slice(&eye);
            if let Ok(mut slot) = PLAN_PALETTE.lock() {
                *slot = Some(flat);
            }
        }
    }
    let plan: crate::body::BodyPlan = match serde_json::from_str(&text) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("plan: {error}");
            return None;
        }
    };
    let modified = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    Some((plan, modified))
}

/// Load the actor's plan from JSON into the run. Call once, before the scene.
pub fn set_actor_plan(path: Option<&Path>) {
    let Some(path) = path else { return };
    let Some((plan, modified)) = read_plan(path) else { return };
    if let Ok(mut slot) = PLAN.lock() {
        *slot = Some(PlanState {
            path: path.to_path_buf(),
            modified,
            plan,
        });
    }
}

/// Re-read the plan when the file changed. Returns true when the form moved,
/// so the caller can rebuild the body it already placed.
pub fn poll_actor_plan() -> bool {
    let Ok(mut slot) = PLAN.lock() else { return false };
    let Some(state) = slot.as_mut() else { return false };
    let modified = std::fs::metadata(&state.path).ok().and_then(|m| m.modified().ok());
    if modified == state.modified {
        return false;
    }
    let Some((plan, modified)) = read_plan(&state.path) else { return false };
    state.plan = plan;
    state.modified = modified;
    true
}

pub(crate) fn actor_plan() -> crate::body::BodyPlan {
    PLAN.lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(|state| state.plan.clone()))
        .unwrap_or_else(|| crate::body::humanoid_plan(crate::body::HumanoidBuild::guard()))
}

/// The spec the actor bodies were built from, so a plan edit can be reprojected
/// without re-parsing the scene.
static ACTOR_SPEC: std::sync::Mutex<Option<crate::body::CreatureSpec>> =
    std::sync::Mutex::new(None);



/// A body's capsules are the ones inside its own support's reach.
///
/// The level's explicate mesh bakes everything else; a body is not baked, because
/// it moves and because its surface is the smin field, not a coarse triangle
/// projection of it. The reach is the figure's own -- a fraction of its measured
/// height -- so no absolute metre is invented.
fn belongs_to_body(capsule: &rheo_dzog_render::room::Capsule, supports: &[([f32; 3], f32)]) -> bool {
    supports.iter().any(|(support, height)| {
        let reach = 0.35 * height;
        (capsule.a[0] - support[0]).abs() <= reach
            && (capsule.a[2] - support[2]).abs() <= reach
            && capsule.a[1] <= support[1] + height + 0.35 * reach
    })
}
/// Turn each body to face the observer. A body was observed from one side; a
/// single view cannot say what is behind it, so the realised field presents the
/// side the observation saw. The rotation is the relation between the seed
/// camera (which set the body's yaw) and the observer now.
fn faced_bodies(
    capsules: &[rheo_dzog_render::room::Capsule],
    supports: &[([f32; 3], f32)],
    built: &[f32],
    eye: [f32; 3],
) -> Vec<rheo_dzog_render::room::Capsule> {
    capsules
        .iter()
        .map(|capsule| {
            let Some(index) = supports
                .iter()
                .position(|(support, height)| {
                    belongs_to_body(capsule, &[(*support, *height)])
                })
            else {
                return capsule.clone();
            };
            let support = supports[index].0;
            let desired = (eye[0] - support[0]).atan2(eye[2] - support[2]);
            let (sin, cos) = (desired - built[index]).sin_cos();
            let turn = |p: [f32; 3]| {
                let dx = p[0] - support[0];
                let dz = p[2] - support[2];
                [support[0] + dx * cos + dz * sin, p[1], support[2] - dx * sin + dz * cos]
            };
            let mut turned = capsule.clone();
            turned.a = turn(capsule.a);
            turned.b = turn(capsule.b);
            turned
        })
        .collect()
}
pub fn load_doors(path: &Path) -> Vec<([f32; 3], f32, u32)> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let Ok(scene) = read_section(&bytes, "scene") else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&scene) else {
        return Vec::new();
    };
    value
        .get("doors")
        .and_then(|doors| doors.as_array())
        .map(|doors| {
            doors
                .iter()
                .filter_map(|door| {
                    let at = door.get("position")?.as_array()?;
                    if at.len() < 3 {
                        return None;
                    }
                    let position = [0, 1, 2].map(|axis| at[axis].as_f64().unwrap_or(0.0) as f32);
                    let span = door.get("span")?.as_f64()? as f32;
                    let axis = door.get("axis").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
                    Some((position, span, axis))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The field atlas section: production bundles carry a structured
/// `rheo-field-materials/1` material->tile map and a 16x16 tile atlas; legacy
/// bundles carry only a 640x128 five-tile role swatch row and thresholds.
/// Measured observed material p-set carried by the field-material metadata.
/// Albedo/optics/spatial form are measurements, not descriptor priors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObservedMaterialPset {
    pub albedo: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub emission: f32,
    pub coverage: f32,
    pub confidence: f32,
    pub spatial: Option<rheo_dzog::observed_world::SpatialFormStats>,
    pub order: rheo_dzog::observed_world::AppearanceOrder,
}

pub struct FieldTextureUpload {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub thresholds: [f32; 2],
    /// Legacy five-tile bundle layout (fallback input only, never production).
    pub legacy: bool,
    /// Seed material index -> field atlas tile, loaded from structured metadata.
    pub material_tiles: Vec<Option<u32>>,
    /// Seed material index -> measured observed p-set (spatial form, coverage).
    pub observed_psets: Vec<Option<ObservedMaterialPset>>,
}

impl FieldTextureUpload {
    pub(crate) fn tile_for_material(&self, material: usize) -> Option<u32> {
        self.material_tiles.get(material).copied().flatten()
    }

    pub(crate) fn observed_pset(&self, material: usize) -> Option<ObservedMaterialPset> {
        self.observed_psets.get(material).copied().flatten()
    }
}

fn field_thresholds(meta: Option<&serde_json::Value>) -> Option<[f32; 2]> {
    meta.and_then(|value| value.get("thresholds")?.as_array().cloned())
        .map(|values| {
            let at = |index: usize| values.get(index).and_then(|v| v.as_f64()).unwrap_or(0.1) as f32;
            [at(0), at(1)]
        })
}

fn parse_field_material_tiles(meta: Option<&serde_json::Value>) -> Vec<Option<u32>> {
    let Some(meta) = meta else {
        return Vec::new();
    };
    let capacity = rheo_dzog_render::room::FIELD_ATLAS_SLOTS;
    if let Some(map) = meta.get("material_tile_map").and_then(|v| v.as_array()) {
        return map
            .iter()
            .map(|value| {
                value
                    .as_u64()
                    .map(|tile| tile as u32)
                    .filter(|tile| (*tile as usize) < capacity)
            })
            .collect();
    }
    if let Some(entries) = meta.get("materials").and_then(|v| v.as_array()) {
        let mut tiles: Vec<Option<u32>> = Vec::new();
        for entry in entries {
            let Some(material) = entry.get("material").and_then(|v| v.as_u64()) else {
                continue;
            };
            let material = material as usize;
            if material >= rheo_dzog::implicate::MAX_SEED_MATERIALS * 4 {
                continue;
            }
            if tiles.len() <= material {
                tiles.resize(material + 1, None);
            }
            tiles[material] = entry
                .get("tile")
                .and_then(|v| v.as_u64())
                .map(|tile| tile as u32)
                .filter(|tile| (*tile as usize) < capacity);
        }
        return tiles;
    }
    Vec::new()
}

fn parse_spatial_form_stats(
    value: Option<&serde_json::Value>,
) -> Option<rheo_dzog::observed_world::SpatialFormStats> {
    let value = value?;
    let bands = value.get("band_energy")?.as_array()?;
    if bands.len() < 4 {
        return None;
    }
    let number = |key: &str| {
        value
            .get(key)
            .and_then(|item| item.as_f64())
            .map(|item| item as f32)
            .unwrap_or(0.0)
    };
    let band = |index: usize| {
        bands[index]
            .as_f64()
            .map(|item| item as f32)
            .unwrap_or(0.0)
            .max(0.0)
    };
    let stats = rheo_dzog::observed_world::SpatialFormStats {
        band_energy: [band(0), band(1), band(2), band(3)],
        orientation_anisotropy: number("orientation_anisotropy"),
        edge_density: number("edge_density").max(0.0),
        contrast: number("contrast").max(0.0),
        periodicity_scale: number("periodicity_scale").max(0.0),
        component_size_mean: number("component_size_mean").max(0.0),
        relief: number("relief").max(0.0),
        roughness: number("roughness").max(0.0),
    };
    stats.validate().ok()?;
    Some(stats)
}

fn parse_appearance_order(
    value: Option<&serde_json::Value>,
) -> rheo_dzog::observed_world::AppearanceOrder {
    let Some(value) = value else {
        return rheo_dzog::observed_world::AppearanceOrder::default();
    };
    match serde_json::from_value::<rheo_dzog::observed_world::AppearanceOrder>(value.clone()) {
        Ok(order) if order.validate().is_ok() => order,
        _ => rheo_dzog::observed_world::AppearanceOrder::default(),
    }
}

fn parse_field_material_psets(
    meta: Option<&serde_json::Value>,
) -> Vec<Option<ObservedMaterialPset>> {
    let Some(entries) = meta
        .and_then(|value| value.get("materials"))
        .and_then(|value| value.as_array())
    else {
        return Vec::new();
    };
    let mut psets: Vec<Option<ObservedMaterialPset>> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let material = entry
            .get("material")
            .and_then(|value| value.as_u64())
            .map(|value| value as usize)
            .unwrap_or(index);
        if material >= rheo_dzog::implicate::MAX_SEED_MATERIALS * 4 {
            continue;
        }
        if psets.len() <= material {
            psets.resize(material + 1, None);
        }
        let Some(observed) = entry.get("observed_pset").filter(|value| value.is_object()) else {
            continue;
        };
        let rgb = |key: &str| -> [f32; 3] {
            let array = entry
                .get(key)
                .and_then(|value| value.as_array())
                .or_else(|| observed.get(key).and_then(|value| value.as_array()));
            let Some(array) = array else {
                return [0.0; 3];
            };
            [0, 1, 2].map(|channel| {
                array
                    .get(channel)
                    .and_then(|value| value.as_f64())
                    .map(|value| value as f32)
                    .unwrap_or(0.0)
            })
        };
        let scalar = |key: &str, fallback: f32| {
            observed
                .get(key)
                .and_then(|value| value.as_f64())
                .or_else(|| entry.get(key).and_then(|value| value.as_f64()))
                .map(|value| value as f32)
                .unwrap_or(fallback)
        };
        psets[material] = Some(ObservedMaterialPset {
            albedo: rgb("albedo"),
            roughness: scalar("roughness", 0.5),
            metallic: scalar("metallic", 0.0),
            emission: scalar("emission", 0.0),
            coverage: scalar("coverage", 1.0),
            confidence: scalar("confidence", 1.0),
            spatial: parse_spatial_form_stats(observed.get("spatial_form")),
            order: parse_appearance_order(observed.get("order")),
        });
    }
    psets
}

/// Load the overlay section, if the seed carries one. A seed without it (every
/// world-only reconstruction) is unchanged.
/// The baked per-material field atlas (de-lit reflectance detail tiles).
pub(crate) fn load_field_texture_bytes(bytes: &[u8]) -> Option<FieldTextureUpload> {
    let png = read_section(bytes, "field_texture").ok()?;
    let image = image::load_from_memory(&png).ok()?.to_rgba8();
    let meta = read_section(bytes, "field_materials")
        .ok()
        .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok());
    let structured = meta.as_ref().is_some_and(|value| {
        value.get("schema").and_then(|v| v.as_str()) == Some("rheo-field-materials/1")
            || value.get("layout").is_some()
            || value.get("material_tile_map").is_some()
    });
    let thresholds = field_thresholds(meta.as_ref()).unwrap_or(if structured {
        [0.20, 0.36]
    } else {
        [0.08, 0.16]
    });
    if structured {
        let tile_size = meta
            .as_ref()
            .and_then(|v| v.get("layout")?.get("tile_size")?.as_u64())
            .unwrap_or(rheo_dzog_render::room::FIELD_TILE_SIZE as u64)
            as u32;
        let columns = meta
            .as_ref()
            .and_then(|v| v.get("layout")?.get("columns")?.as_u64())
            .unwrap_or(rheo_dzog_render::room::FIELD_ATLAS_COLUMNS as u64)
            as u32;
        let rows = meta
            .as_ref()
            .and_then(|v| v.get("layout")?.get("rows")?.as_u64())
            .unwrap_or(rheo_dzog_render::room::FIELD_ATLAS_ROWS as u64)
            as u32;
        if columns == 0 || rows == 0 || tile_size == 0 {
            return None;
        }
        let width = columns * tile_size;
        let height = rows * tile_size;
        if width > rheo_dzog_render::room::FIELD_ATLAS_SIZE as u32
            || height > rheo_dzog_render::room::FIELD_ATLAS_SIZE as u32
        {
            return None;
        }
        let image = if image.width() == width && image.height() == height {
            image
        } else {
            image::imageops::resize(
                &image,
                width,
                height,
                image::imageops::FilterType::Triangle,
            )
        };
        return Some(FieldTextureUpload {
            rgba: image.into_raw(),
            width,
            height,
            thresholds,
            legacy: false,
            material_tiles: parse_field_material_tiles(meta.as_ref()),
            observed_psets: parse_field_material_psets(meta.as_ref()),
        });
    }
    let image = image::imageops::resize(&image, 640, 128, image::imageops::FilterType::Triangle);
    Some(FieldTextureUpload {
        rgba: image.into_raw(),
        width: 640,
        height: 128,
        thresholds,
        legacy: true,
        material_tiles: Vec::new(),
        observed_psets: Vec::new(),
    })
}

pub fn load_overlay(path: &Path) -> Result<Option<PlayOverlay>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let Some(png) = read_section(&bytes, "overlay").ok() else {
        return Ok(None);
    };
    let Some(scene_bytes) = read_section(&bytes, "scene").ok() else {
        return Ok(None);
    };
    let scene: serde_json::Value =
        serde_json::from_slice(&scene_bytes).map_err(|error| format!("scene: {error}"))?;
    let Some(rect) = scene
        .get("overlay")
        .and_then(|overlay| overlay.get("rect"))
        .and_then(|rect| rect.as_array())
    else {
        return Ok(None);
    };
    if rect.len() != 4 {
        return Err("overlay: rect needs four numbers".into());
    }
    let mut values = [0.0f32; 4];
    for (index, value) in rect.iter().enumerate() {
        values[index] = value
            .as_f64()
            .ok_or("overlay: rect needs four numbers")? as f32;
    }
    let image = image::load_from_memory(&png)
        .map_err(|error| format!("overlay: {error}"))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    Ok(Some(PlayOverlay {
        rect: values,
        width: width as usize,
        height: height as usize,
        rgba: image.into_raw(),
    }))
}

/// The observed radiance of one registered pose: the source frame itself.
///
/// At a pose the footage took, the observed ray is the truth; the renderer's
/// proxy is an inference. Carrying the observed frame makes the idempotence law
/// measurable (`fit` MAE -> 0) and leaves the held-out poses as the true test
/// of the reconstruction. The section is `evidence/appearance`, one binary:
/// magic, count, then per view the pose (6 f32), size (2 u32), PNG length and
/// the PNG bytes.
pub struct ObservedView {
    pub name: String,
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
    pub roll: f32,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// Measured dense depth (PatchMatch), downsampled. Empty when absent.
    pub depth_width: usize,
    pub depth_height: usize,
    pub depth: Vec<f32>,
    /// Build-time temporal excitation (grayscale, aligned to this view's
    /// image): how much this surface moved while observed. Empty unless the
    /// bundle carries an `evidence/excitation` section for this view.
    pub excitation: Vec<u8>,
    pub excitation_width: usize,
    pub excitation_height: usize,
}

impl ObservedView {
    /// A pose match is exact within float round-trip, not a nearest neighbour:
    /// an observed frame may not be borrowed by a pose the footage did not take.
    pub fn matches(&self, camera: &rheo_dzog_render::room::RoomCamera) -> bool {
        self.match_distance(camera).is_some()
    }

    /// Distance to `camera` when it lies inside the observed tolerance, else
    /// `None`. Several recorded views can share a near-static camera pose
    /// (small baselines); ranking the matches keeps the exact view instead of
    /// borrowing the first one in file order.
    pub fn match_distance(&self, camera: &rheo_dzog_render::room::RoomCamera) -> Option<f32> {
        let tolerance = 2.0e-3;
        let near = |a: f32, b: f32| (a - b).abs() <= tolerance;
        let yaw_delta = (self.yaw - camera.yaw + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        if !(near(self.position[0], camera.position[0])
            && near(self.position[1], camera.position[1])
            && near(self.position[2], camera.position[2])
            && near(yaw_delta, 0.0)
            && near(self.pitch, camera.pitch)
            && near(self.fov_deg, camera.fov_deg))
        {
            return None;
        }
        let dx = self.position[0] - camera.position[0];
        let dy = self.position[1] - camera.position[1];
        let dz = self.position[2] - camera.position[2];
        let dyaw = yaw_delta;
        let dpitch = self.pitch - camera.pitch;
        let dfov = self.fov_deg - camera.fov_deg;
        Some(dx * dx + dy * dy + dz * dz + dyaw * dyaw + dpitch * dpitch + dfov * dfov)
    }

    pub fn blit(&self, rgba: &mut [u8], width: usize, height: usize) {
        if width == 0 || height == 0 || self.width == 0 || self.height == 0 {
            return;
        }
        // Bilinear resample. Nearest-neighbour at 1920->640 is a 5.7-count
        // error on detailed frames and reads as jagged stair-steps; the
        // source is exact (0.08 vs the gold frame) once the resample is.
        let sx_scale = self.width as f32 / width as f32;
        let sy_scale = self.height as f32 / height as f32;
        for y in 0..height {
            let fy = (y as f32 + 0.5) * sy_scale - 0.5;
            let y0 = fy.floor().max(0.0) as usize;
            let y1 = (y0 + 1).min(self.height - 1);
            let ty = (fy - y0 as f32).clamp(0.0, 1.0);
            for x in 0..width {
                let fx = (x as f32 + 0.5) * sx_scale - 0.5;
                let x0 = fx.floor().max(0.0) as usize;
                let x1 = (x0 + 1).min(self.width - 1);
                let tx = (fx - x0 as f32).clamp(0.0, 1.0);
                let target = (y * width + x) * 4;
                for c in 0..3 {
                    let at = |px: usize, py: usize| {
                        self.rgba[(py * self.width + px) * 4 + c] as f32
                    };
                    let top = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
                    let bottom = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
                    rgba[target + c] =
                        (top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8;
                }
                // The observer mask lives in OBSV alpha for world projection;
                // a direct observed-pose playback is the whole recorded frame,
                // opaque, including the observer's own face.
                rgba[target + 3] = 255;
            }
        }
    }
}

/// Motif-mode appearance field consumed by the planar chart carrier. Each
/// observed motif centroid is a measured appearance p-set (palette + local
/// field statistics); closed bands predict motif-mode p-sets beyond the fit
/// span via the core chart field closure. Optional finer appearance-order
/// prototypes (8x8 color p-sets) are selected by local coarse contact context.
/// No observed source page is sampled: pixels are synthesized from measured
/// motif order modes.
#[derive(Clone, Debug)]
struct MotifPlanarChart {
    fit_width: usize,
    height: usize,
    world_width: usize,
    dictionary_rgb: Vec<[f32; 3]>,
    dictionary_quadrants: Vec<[f32; 4]>,
    dictionary_luma: Vec<f32>,
    unknown_color: [f32; 3],
    coarse_world: Vec<Option<usize>>,
    appearance_prototypes: Vec<Vec<[f32; 3]>>,
    appearance_world: Vec<Option<usize>>,
}

fn quantize_appearance_prototype(row: &[f64]) -> Option<Vec<[f32; 3]>> {
    if row.len() != 8 * 8 * 3 {
        return None;
    }
    let samples: Vec<Vec<f64>> = row
        .chunks_exact(3)
        .map(|pixel| {
            vec![
                pixel[0].clamp(0.0, 1.0),
                pixel[1].clamp(0.0, 1.0),
                pixel[2].clamp(0.0, 1.0),
            ]
        })
        .collect();
    let (centers, labels) = rheo_dzog::holomovement_bridge::deterministic_kmeans(&samples, 4)
        .ok()?;
    Some(
        labels
            .iter()
            .map(|&label| {
                let center = centers.get(label)?;
                Some([
                    center[0] as f32,
                    center[1] as f32,
                    center[2] as f32,
                ])
            })
            .collect::<Option<Vec<_>>>()?,
    )
}

impl MotifPlanarChart {
    fn build(charts: &[rheo_dzog::holomovement_bridge::MotifChartExtraction]) -> Option<Self> {
        let mut best: Option<&rheo_dzog::holomovement_bridge::MotifChartExtraction> = None;
        for chart in charts {
            if chart.validate().is_err()
                || chart.rank != 2
                || chart.sweep_axis != 0
                || chart.shape[0] == 0
                || chart.shape[1] == 0
                || chart.dictionary.is_empty()
                || chart.bands.is_empty()
            {
                continue;
            }
            let score = (chart.closed_lines, chart.bands.len());
            if best.is_none_or(|current| score > (current.closed_lines, current.bands.len()))
            {
                best = Some(chart);
            }
        }
        let chart = best?;
        let fit_width = chart.shape[0];
        let height = chart.shape[1];
        let world_width = fit_width.saturating_mul(2).max(fit_width + 1);
        let motif_count = chart.dictionary.len();
        let mut dictionary_rgb = Vec::with_capacity(motif_count);
        let mut dictionary_quadrants = Vec::with_capacity(motif_count);
        let mut dictionary_luma = Vec::with_capacity(motif_count);
        for row in &chart.dictionary {
            if row.len() < 8 {
                return None;
            }
            let rgb = [
                row[0].clamp(0.0, 1.0) as f32,
                row[1].clamp(0.0, 1.0) as f32,
                row[2].clamp(0.0, 1.0) as f32,
            ];
            let luma = row[3].clamp(0.0, 1.0) as f32;
            let quads = if row.len() >= 12 {
                [
                    row[8].clamp(0.0, 1.0) as f32,
                    row[9].clamp(0.0, 1.0) as f32,
                    row[10].clamp(0.0, 1.0) as f32,
                    row[11].clamp(0.0, 1.0) as f32,
                ]
            } else {
                [luma; 4]
            };
            dictionary_rgb.push(rgb);
            dictionary_quadrants.push(quads);
            dictionary_luma.push(luma);
        }
        let mut sum = [0.0f32; 3];
        for rgb in &dictionary_rgb {
            for c in 0..3 {
                sum[c] += rgb[c];
            }
        }
        let inv = 1.0 / dictionary_rgb.len() as f32;
        let unknown_color = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
        let mut row_bands = vec![None; height];
        let mut fields = Vec::with_capacity(chart.bands.len());
        for band in &chart.bands {
            let band_index = fields.len();
            let start = band.transverse_start;
            let len = band.transverse_len;
            if start + len > height || len == 0 {
                continue;
            }
            for local in 0..len {
                row_bands[start + local] = Some((band_index, local));
            }
            fields.push(band.extension.field.clone());
        }
        if fields.is_empty() {
            return None;
        }
        let mut coarse_world = vec![None; height * world_width];
        for y in 0..height {
            for x in 0..world_width {
                let mode = if x < fit_width {
                    chart
                        .cell_modes
                        .get(y * fit_width + x)
                        .copied()
                        .filter(|mode| *mode < motif_count)
                } else if let Some((band_index, local_transverse)) = row_bands[y] {
                    let field = fields.get(band_index)?;
                    let h = (x - fit_width + 1) as f64;
                    field
                        .predict([0, local_transverse as i32, 0], h)
                        .ok()
                        .and_then(|values| {
                            values
                                .iter()
                                .enumerate()
                                .max_by(|a, b| a.1.norm().total_cmp(&b.1.norm()))
                                .map(|(mode, _)| mode)
                        })
                        .filter(|mode| *mode < motif_count)
                } else {
                    None
                };
                coarse_world[y * world_width + x] = mode;
            }
        }
        let mut appearance_prototypes = Vec::new();
        let mut appearance_world = vec![None; height * world_width];
        let appearance_ready = !chart.appearance_dictionary.is_empty()
            && chart.appearance_cell_modes.len() == fit_width * height;
        if appearance_ready {
            if let Some(prototypes) = chart
                .appearance_dictionary
                .iter()
                .map(|row| quantize_appearance_prototype(row))
                .collect::<Option<Vec<_>>>()
            {
                if !prototypes.is_empty()
                    && chart
                        .appearance_cell_modes
                        .iter()
                        .all(|mode| *mode < prototypes.len())
                {
                    appearance_prototypes = prototypes;
                    for y in 0..height {
                        for x in 0..fit_width {
                            appearance_world[y * world_width + x] =
                                Some(chart.appearance_cell_modes[y * fit_width + x]);
                        }
                    }
                    let context_at = |grid: &[Option<usize>], x: usize, y: usize| -> [usize; 9] {
                        let mut out = [usize::MAX; 9];
                        let mut slot = 0usize;
                        for dy in -1i32..=1 {
                            for dx in -1i32..=1 {
                                let xx = x as i32 + dx;
                                let yy = y as i32 + dy;
                                if xx >= 0
                                    && yy >= 0
                                    && (xx as usize) < world_width
                                    && (yy as usize) < height
                                {
                                    if let Some(mode) =
                                        grid[yy as usize * world_width + xx as usize]
                                    {
                                        out[slot] = mode;
                                    }
                                }
                                slot += 1;
                            }
                        }
                        out
                    };
                    let mut observed_context: Vec<(usize, [usize; 9], usize)> = Vec::new();
                    for y in 0..height {
                        for x in 0..fit_width {
                            if let Some(center) = coarse_world[y * world_width + x] {
                                let fine = chart.appearance_cell_modes[y * fit_width + x];
                                observed_context.push((
                                    center,
                                    context_at(&coarse_world, x, y),
                                    fine,
                                ));
                            }
                        }
                    }
                    for y in 0..height {
                        for x in fit_width..world_width {
                            let Some(center) = coarse_world[y * world_width + x] else {
                                continue;
                            };
                            let context = context_at(&coarse_world, x, y);
                            let mut best_distance = usize::MAX;
                            let mut candidates: Vec<usize> = Vec::new();
                            for (observed_center, observed, fine) in &observed_context {
                                if *observed_center != center {
                                    continue;
                                }
                                let distance = observed
                                    .iter()
                                    .zip(&context)
                                    .filter(|(a, b)| a != b)
                                    .count();
                                if distance < best_distance {
                                    best_distance = distance;
                                    candidates.clear();
                                    candidates.push(*fine);
                                } else if distance == best_distance {
                                    candidates.push(*fine);
                                }
                            }
                            candidates.sort_unstable();
                            candidates.dedup();
                            if !candidates.is_empty() {
                                appearance_world[y * world_width + x] =
                                    Some(candidates[(x + y) % candidates.len()]);
                            }
                        }
                    }
                }
            }
        }
        Some(Self {
            fit_width,
            height,
            world_width,
            dictionary_rgb,
            dictionary_quadrants,
            dictionary_luma,
            unknown_color,
            coarse_world,
            appearance_prototypes,
            appearance_world,
        })
    }

    fn color_for_quadrant(&self, mode: usize, quadrant: usize) -> [f32; 3] {
        let base = self.dictionary_rgb[mode];
        let luma = self.dictionary_luma[mode];
        let q = self.dictionary_quadrants[mode][quadrant];
        let scale = if luma > 0.02 {
            (q / luma).clamp(0.25, 2.0)
        } else {
            1.0
        };
        [
            (base[0] * scale).clamp(0.0, 1.0),
            (base[1] * scale).clamp(0.0, 1.0),
            (base[2] * scale).clamp(0.0, 1.0),
        ]
    }

    fn render(
        &self,
        motion: f32,
        rgba: &mut [u8],
        out_w: usize,
        out_h: usize,
    ) -> bool {
        if out_w == 0 || out_h == 0 || rgba.len() < out_w * out_h * 4 {
            return false;
        }
        let scroll_max = self.world_width.saturating_sub(self.fit_width) as f32;
        let scroll_x = motion.clamp(0.0, 1.0) * scroll_max;
        for y in 0..out_h {
            let cell_y_f = (y as f32 + 0.5) * self.height as f32 / out_h as f32;
            let cell_y = (cell_y_f.floor() as usize).min(self.height - 1);
            let within_y = cell_y_f.fract();
            let sub_y = if within_y >= 0.5 { 2 } else { 0 };
            for x in 0..out_w {
                let world_x =
                    scroll_x + (x as f32 + 0.5) * self.fit_width as f32 / out_w as f32;
                let cell_x = world_x.floor().max(0.0) as usize;
                let within_x = world_x.fract();
                let color = if cell_x < self.world_width {
                    let index = cell_y * self.world_width + cell_x;
                    if let Some(fine) = self.appearance_world[index]
                        && let Some(prototype) = self.appearance_prototypes.get(fine)
                    {
                        let px = ((within_x * 8.0).floor() as usize).min(7);
                        let py = ((within_y * 8.0).floor() as usize).min(7);
                        prototype[py * 8 + px]
                    } else if let Some(mode) = self.coarse_world[index] {
                        let quadrant = sub_y + if within_x >= 0.5 { 1 } else { 0 };
                        self.color_for_quadrant(mode, quadrant)
                    } else {
                        self.unknown_color
                    }
                } else {
                    self.unknown_color
                };
                let target = (y * out_w + x) * 4;
                rgba[target] = (color[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                rgba[target + 1] = (color[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                rgba[target + 2] = (color[2] * 255.0).round().clamp(0.0, 255.0) as u8;
                rgba[target + 3] = 255;
            }
        }
        true
    }
}

/// Intrinsic 2D planar-chart carrier for flat observed sheets (arcade screens,
/// side-scrollers). A flat capture has rank 2, not a 3D room: the observed fit
/// views form one planar chart sampled at a sequence of clocks. Learn their
/// 2D content flow, keep the union of observed chart regions in chart pixels,
/// and project bounded chart windows for free-roam (or extrapolate the fit-only
/// flow for novel observed-playback poses). Exact observed poses still blit
/// their own view; outside the observed chart the carrier refuses rather than
/// substituting closure-kit geometry.
#[derive(Clone, Debug)]
struct PlanarChart {
    width: usize,
    height: usize,
    /// Content displacement of each observed view relative view 0 (source pixels).
    offsets: Vec<[f32; 2]>,
    qmin: [f32; 2],
    qmax: [f32; 2],
    /// Predicted next-clock content displacement and its per-clock change.
    flow_step: [f32; 2],
    flow_slope: [f32; 2],
    spatial_chart: bool,
    base_index: Option<usize>,
    start_position: Option<[f32; 3]>,
    start_yaw: f32,
    motion_range: f32,
    last_match_view: Option<usize>,
    novel_counter: u32,
    pose_cache: Vec<([f32; 5], usize, [f32; 2])>,
    motif: Option<MotifPlanarChart>,
}

impl PlanarChart {
    fn build(views: &[ObservedView]) -> Option<Self> {
        if views.len() < 2 {
            return None;
        }
        let width = views[0].width;
        let height = views[0].height;
        if width < 8 || height < 8 {
            return None;
        }
        if views.iter().any(|view| {
            view.width != width
                || view.height != height
                || view.rgba.len() != width * height * 4
        }) {
            return None;
        }
        // Coarse 320-wide luma/mask grids keep the flow search small at startup.
        let gw = 320usize.min(width);
        let gh = ((height * gw) / width).max(2);
        let mut lumas = Vec::with_capacity(views.len());
        let mut masks = Vec::with_capacity(views.len());
        for view in views {
            let mut luma = vec![0.0f32; gw * gh];
            let mut mask = vec![false; gw * gh];
            for gy in 0..gh {
                let sy = ((((gy as f32 + 0.5) * height as f32) / gh as f32) as usize)
                    .min(height - 1);
                for gx in 0..gw {
                    let sx = ((((gx as f32 + 0.5) * width as f32) / gw as f32) as usize)
                        .min(width - 1);
                    let at = (sy * width + sx) * 4;
                    let rgba = &view.rgba;
                    luma[gy * gw + gx] = 0.2126 * rgba[at] as f32
                        + 0.7152 * rgba[at + 1] as f32
                        + 0.0722 * rgba[at + 2] as f32;
                    mask[gy * gw + gx] = rgba[at + 3] >= 128;
                }
            }
            lumas.push(luma);
            masks.push(mask);
        }
        let y0 = (gh / 12).max(1);
        let y1 = ((gh * 7) / 10).min(gh.saturating_sub(1));
        if y1 <= y0 + 4 {
            return None;
        }
        let max_dx = (gw as i32 / 12).max(8);
        let max_dy = (gh as i32 / 30).max(2);
        let sad_at = |a: &[f32],
                      b: &[f32],
                      ma: &[bool],
                      mb: &[bool],
                      dx: i32,
                      dy: i32|
         -> (f32, usize) {
            let mut sum = 0.0f64;
            let mut count = 0usize;
            for y in (y0..y1).step_by(2) {
                let yy = y as i32 + dy;
                if yy < 0 || yy >= gh as i32 {
                    continue;
                }
                let ya = y * gw;
                let yb = yy as usize * gw;
                let x_start = (-dx).max(0);
                let x_end = (gw as i32 - dx).min(gw as i32);
                let mut xx = x_start;
                while xx < x_end {
                    let xa = (xx + dx) as usize;
                    let xb = xx as usize;
                    if ma[ya + xa] && mb[yb + xb] {
                        sum += (a[ya + xa] - b[yb + xb]).abs() as f64;
                        count += 1;
                    }
                    xx += 2;
                }
            }
            ((sum / count.max(1) as f64) as f32, count)
        };
        let scale_x = width as f32 / gw as f32;
        let scale_y = height as f32 / gh as f32;
        let mut offsets = Vec::with_capacity(views.len());
        offsets.push([0.0f32, 0.0f32]);
        for index in 1..views.len() {
            let a = &lumas[index - 1];
            let b = &lumas[index];
            let ma = &masks[index - 1];
            let mb = &masks[index];
            let mut best = (f32::INFINITY, 0i32, 0i32);
            for dy in -max_dy..=max_dy {
                for dx in -max_dx..=max_dx {
                    let (value, count) = sad_at(a, b, ma, mb, dx, dy);
                    if count > 64 && value < best.0 {
                        best = (value, dx, dy);
                    }
                }
            }
            if !best.0.is_finite() {
                offsets.push(*offsets.last().unwrap());
                continue;
            }
            let (center, _) = sad_at(a, b, ma, mb, best.1, best.2);
            let (less, _) = sad_at(a, b, ma, mb, best.1 - 1, best.2);
            let (more, _) = sad_at(a, b, ma, mb, best.1 + 1, best.2);
            let denom = less - 2.0 * center + more;
            let sub = if denom.abs() > 1.0e-6 {
                (0.5 * (less - more) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            // B(x) ≈ A(x + dx) means content moved left by dx: displacement = -dx.
            let displacement = [
                -(best.1 as f32 + sub) * scale_x,
                -(best.2 as f32) * scale_y,
            ];
            let previous = *offsets.last().unwrap();
            offsets.push([
                previous[0] + displacement[0],
                previous[1] + displacement[1],
            ]);
        }
        let mut deltas = Vec::with_capacity(offsets.len().saturating_sub(1));
        for index in 1..offsets.len() {
            deltas.push([
                offsets[index][0] - offsets[index - 1][0],
                offsets[index][1] - offsets[index - 1][1],
            ]);
        }
        let mut flow_step = [0.0f32; 2];
        let mut flow_slope = [0.0f32; 2];
        let window = deltas.len().min(6);
        if window >= 2 {
            let start = deltas.len() - window;
            let mean_x = (window - 1) as f32 / 2.0;
            for axis in 0..2 {
                let max_step = deltas[start..]
                    .iter()
                    .map(|delta| delta[axis].abs())
                    .fold(0.0f32, f32::max);
                if max_step < 0.25 {
                    continue;
                }
                let mean_y = deltas[start..]
                    .iter()
                    .map(|delta| delta[axis])
                    .sum::<f32>()
                    / window as f32;
                let mut cov = 0.0f32;
                let mut var = 0.0f32;
                for j in 0..window {
                    let dx = j as f32 - mean_x;
                    cov += dx * (deltas[start + j][axis] - mean_y);
                    var += dx * dx;
                }
                let slope = if var > 1.0e-6 { cov / var } else { 0.0 };
                let intercept = mean_y - slope * mean_x;
                let next = intercept + slope * window as f32;
                let cap = (max_step * 1.5).max(1.0);
                flow_step[axis] = next.clamp(-cap, cap);
                flow_slope[axis] = slope.clamp(-cap, cap);
            }
        }
        let mut qmin = [f32::INFINITY; 2];
        let mut qmax = [f32::NEG_INFINITY; 2];
        for offset in &offsets {
            qmin[0] = qmin[0].min(-offset[0]);
            qmax[0] = qmax[0].max(width as f32 - 1.0 - offset[0]);
            qmin[1] = qmin[1].min(-offset[1]);
            qmax[1] = qmax[1].max(height as f32 - 1.0 - offset[1]);
        }
        let extra_x = (qmax[0] - qmin[0]) - (width as f32 - 1.0);
        let extra_y = (qmax[1] - qmin[1]) - (height as f32 - 1.0);
        let spatial_chart =
            extra_x > width as f32 * 0.02 || extra_y > height as f32 * 0.02;
        Some(Self {
            width,
            height,
            offsets,
            qmin,
            qmax,
            flow_step,
            flow_slope,
            spatial_chart,
            base_index: None,
            start_position: None,
            start_yaw: 0.0,
            motion_range: 1.0,
            last_match_view: None,
            novel_counter: 0,
            pose_cache: Vec::new(),
            motif: None,
        })
    }

    fn attach_motif_charts(
        &mut self,
        charts: &[rheo_dzog::holomovement_bridge::MotifChartExtraction],
    ) {
        self.motif = MotifPlanarChart::build(charts);
    }

    fn has_motif(&self) -> bool {
        self.motif.is_some()
    }

    fn ensure_start(
        &mut self,
        views: &[ObservedView],
        observed_idx: Option<usize>,
        camera: &rheo_dzog_render::room::RoomCamera,
        walk_poses: &[rheo_dzog_render::room::RoomCamera],
    ) {
        if self.base_index.is_some() {
            return;
        }
        let base = observed_idx
            .unwrap_or(0)
            .min(views.len().saturating_sub(1));
        self.base_index = Some(base);
        self.start_position = Some(camera.position);
        self.start_yaw = camera.yaw;
        let right = [camera.yaw.cos(), 0.0, -camera.yaw.sin()];
        let mut range = 0.0f32;
        for pose in walk_poses {
            let dx = pose.position[0] - camera.position[0];
            let dz = pose.position[2] - camera.position[2];
            range = range.max((dx * right[0] + dz * right[2]).abs());
        }
        self.motion_range = if range.is_finite() && range > 0.05 {
            range
        } else {
            1.0
        };
    }

    fn note_observed_match(&mut self, index: usize) {
        self.last_match_view = Some(index);
        self.novel_counter = 0;
    }

    fn temporal_cycle(&self) -> bool {
        !self.spatial_chart
    }

    fn sample_rgb(view: &ObservedView, sx: f32, sy: f32) -> [u8; 3] {
        let w = view.width;
        let h = view.height;
        let fx = sx.clamp(0.0, (w - 1) as f32);
        let fy = sy.clamp(0.0, (h - 1) as f32);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(w - 1);
        let y1 = (y0 + 1).min(h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let rgba = &view.rgba;
        let mut out = [0u8; 3];
        for channel in 0..3 {
            let at = |px: usize, py: usize| {
                rgba[(py * w + px) * 4 + channel] as f32
            };
            let top = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
            let bottom = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
            out[channel] = (top * (1.0 - ty) + bottom * ty)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
        out
    }

    fn render_observed_start(
        &self,
        views: &[ObservedView],
        rgba: &mut [u8],
        out_w: usize,
        out_h: usize,
    ) -> bool {
        if views.is_empty() {
            return false;
        }
        let base = self.base_index.unwrap_or(0).min(views.len() - 1);
        self.render_shifted(views, base, [0.0, 0.0], rgba, out_w, out_h);
        true
    }

    fn render_shifted(
        &self,
        views: &[ObservedView],
        view_index: usize,
        displacement: [f32; 2],
        rgba: &mut [u8],
        out_w: usize,
        out_h: usize,
    ) {
        if out_w == 0 || out_h == 0 || view_index >= views.len() {
            return;
        }
        let view = &views[view_index];
        for y in 0..out_h {
            let sy = (y as f32 + 0.5) * view.height as f32 / out_h as f32 - 0.5
                - displacement[1];
            for x in 0..out_w {
                let sx = (x as f32 + 0.5) * view.width as f32 / out_w as f32 - 0.5
                    - displacement[0];
                let color = Self::sample_rgb(view, sx, sy);
                let target = (y * out_w + x) * 4;
                rgba[target] = color[0];
                rgba[target + 1] = color[1];
                rgba[target + 2] = color[2];
                rgba[target + 3] = 255;
            }
        }
    }

    fn render_chart(
        &self,
        views: &[ObservedView],
        base_index: usize,
        center: [f32; 2],
        zoom: f32,
        rgba: &mut [u8],
        out_w: usize,
        out_h: usize,
    ) {
        if out_w == 0 || out_h == 0 || views.is_empty() {
            return;
        }
        let mut order: Vec<usize> = (0..views.len())
            .filter(|&index| {
                views[index].width == self.width && views[index].height == self.height
            })
            .collect();
        order.sort_by_key(|&index| {
            ((index as isize - base_index as isize).abs(), index)
        });
        let base = base_index.min(views.len() - 1);
        let zoom = zoom.max(1.0);
        let width = self.width as f32;
        let height = self.height as f32;
        for y in 0..out_h {
            let src_y = (y as f32 + 0.5) * height / out_h as f32;
            let qy = center[1] + (src_y - height * 0.5) / zoom;
            for x in 0..out_w {
                let src_x = (x as f32 + 0.5) * width / out_w as f32;
                let qx = center[0] + (src_x - width * 0.5) / zoom;
                let mut color = None;
                for &index in &order {
                    let px = qx + self.offsets[index][0];
                    let py = qy + self.offsets[index][1];
                    if px >= 0.0
                        && px <= width - 1.0
                        && py >= 0.0
                        && py <= height - 1.0
                    {
                        color = Some(Self::sample_rgb(&views[index], px, py));
                        break;
                    }
                }
                let color = color.unwrap_or_else(|| {
                    let px = qx + self.offsets[base][0];
                    let py = qy + self.offsets[base][1];
                    Self::sample_rgb(&views[base], px, py)
                });
                let target = (y * out_w + x) * 4;
                rgba[target] = color[0];
                rgba[target + 1] = color[1];
                rgba[target + 2] = color[2];
                rgba[target + 3] = 255;
            }
        }
    }

    fn render_observed_novel(
        &mut self,
        views: &[ObservedView],
        camera: &rheo_dzog_render::room::RoomCamera,
        rgba: &mut [u8],
        out_w: usize,
        out_h: usize,
    ) -> bool {
        if views.is_empty() {
            return false;
        }
        // Planar chart clock continuation applies only to cameras close to the
        // observed planar pose track. A free-look rotation or unrelated custom
        // pose remains with the 3D observer carrier.
        let aligned = views.iter().any(|view| {
            let dx = view.position[0] - camera.position[0];
            let dy = view.position[1] - camera.position[1];
            let dz = view.position[2] - camera.position[2];
            let yaw = (view.yaw - camera.yaw + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            let pitch = view.pitch - camera.pitch;
            dx * dx + dy * dy + dz * dz <= 6.25 && yaw.abs() <= 0.12 && pitch.abs() <= 0.12
        });
        if !aligned {
            return false;
        }
        let key = [
            camera.position[0],
            camera.position[1],
            camera.position[2],
            camera.yaw,
            camera.pitch,
        ];
        for (cached, base, displacement) in &self.pose_cache {
            let same_pose = (0..5).all(|index| {
                let delta = (cached[index] - key[index]).abs();
                if index >= 3 {
                    let wrapped = delta.min(std::f32::consts::TAU - delta);
                    wrapped <= 2.0e-3
                } else {
                    delta <= 2.0e-3
                }
            });
            if same_pose {
                self.render_shifted(views, *base, *displacement, rgba, out_w, out_h);
                return true;
            }
        }
        let base = self
            .last_match_view
            .or_else(|| nearest_observer_view(views, camera))
            .unwrap_or(0)
            .min(views.len() - 1);
        self.novel_counter = self.novel_counter.saturating_add(1);
        let k = self.novel_counter as f32;
        let mut displacement = [0.0f32; 2];
        for axis in 0..2 {
            displacement[axis] = k * self.flow_step[axis]
                + 0.5 * self.flow_slope[axis] * k * (k - 1.0);
        }
        if self.pose_cache.len() >= 64 {
            self.pose_cache.remove(0);
        }
        self.pose_cache.push((key, base, displacement));
        self.render_shifted(views, base, displacement, rgba, out_w, out_h);
        true
    }

    fn render_free_roam(
        &mut self,
        views: &[ObservedView],
        camera: &rheo_dzog_render::room::RoomCamera,
        frame_index: usize,
        rgba: &mut [u8],
        out_w: usize,
        out_h: usize,
    ) -> bool {
        if views.is_empty() {
            return false;
        }
        let base = self
            .base_index
            .unwrap_or(0)
            .min(views.len() - 1);
        let start = self.start_position.unwrap_or(camera.position);
        let right = [self.start_yaw.cos(), 0.0, -self.start_yaw.sin()];
        let dx = camera.position[0] - start[0];
        let dz = camera.position[2] - start[2];
        let motion = dx * right[0] + dz * right[2];
        let mv = (motion.abs() / self.motion_range.max(1.0e-3)).clamp(0.0, 1.0);
        if let Some(motif) = self.motif.as_ref() {
            return motif.render(mv, rgba, out_w, out_h);
        }
        if !self.spatial_chart {
            // Static observed chart (no scroll): bounce through the observed
            // temporal sequence; every frame is a certified observed chart
            // state and the bounce avoids a wrap-around jump in the handoff.
            let count = views.len();
            let index = if count <= 1 {
                0
            } else {
                let period = 2 * (count - 1);
                let phase = ((frame_index as isize - base as isize)
                    .rem_euclid(period as isize)) as usize;
                if phase <= count - 1 {
                    phase
                } else {
                    period - phase
                }
            };
            self.render_shifted(views, index, [0.0, 0.0], rgba, out_w, out_h);
            return true;
        }
        let base_offset = self.offsets[base];
        let width = self.width as f32;
        let height = self.height as f32;
        let center_x0 = width * 0.5 - base_offset[0];
        let center_y0 = height * 0.5 - base_offset[1];
        let zoom = 1.0 + 0.04 * mv;
        let half_w = width / (2.0 * zoom);
        let half_h = height / (2.0 * zoom);
        let min_cx = self.qmin[0] + half_w;
        let max_cx = self.qmax[0] - half_w;
        let min_cy = self.qmin[1] + half_h;
        let max_cy = self.qmax[1] - half_h;
        let margin_pos = (max_cx - center_x0).max(0.0);
        let margin_neg = (center_x0 - min_cx).max(0.0);
        let cx = if margin_pos >= margin_neg {
            center_x0 + margin_pos * mv
        } else {
            center_x0 - margin_neg * mv
        };
        let margin_up = (max_cy - center_y0).max(0.0);
        let margin_down = (center_y0 - min_cy).max(0.0);
        let cy = if margin_up >= margin_down {
            center_y0 + margin_up * mv
        } else {
            center_y0 - margin_down * mv
        };
        self.render_chart(views, base, [cx, cy], zoom, rgba, out_w, out_h);
        true
    }
}

/// Evidence-pose playback maps recorded frame `frame - warmup` to its own
/// OBSV view when the run renders one frame per observed view, so duplicate
/// near-static poses still show each observation's own source frame.
pub(crate) fn evidence_playback_view_index(
    sequence: bool,
    frame: usize,
    warmup: usize,
    views: usize,
) -> Option<usize> {
    (sequence && views > 0)
        .then(|| frame.saturating_sub(warmup).min(views - 1))
}

pub fn nearest_matching_view(
    views: &[ObservedView],
    camera: &rheo_dzog_render::room::RoomCamera,
) -> Option<usize> {
    views
        .iter()
        .enumerate()
        .filter_map(|(index, view)| view.match_distance(camera).map(|distance| (distance, index)))
        // Ties are views recorded at the same near-static pose: prefer the
        // latest observation so a stationary capture does not borrow its
        // oldest frame's observer face.
        .min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|(_, index)| index)
}

/// Nearest recorded observer face for a continuous camera path. The face is
/// screen-fixed (weapon/HUD), not world geometry: at a pose between recorded
/// views the nearest view's masked pixels are composited after the world so
/// the observer's own appearance stays exact rather than being reprojected
/// onto a surface.
fn nearest_observer_view(
    views: &[ObservedView],
    camera: &rheo_dzog_render::room::RoomCamera,
) -> Option<usize> {
    views
        .iter()
        .enumerate()
        .filter(|(_, view)| !view.rgba.is_empty())
        .min_by(|(_, a), (_, b)| {
            let score = |view: &ObservedView| -> f32 {
                let dx = view.position[0] - camera.position[0];
                let dy = view.position[1] - camera.position[1];
                let dz = view.position[2] - camera.position[2];
                let yaw = (view.yaw - camera.yaw + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                let pitch = view.pitch - camera.pitch;
                dx * dx + dy * dy + dz * dz + 0.25 * (yaw * yaw + pitch * pitch)
            };
            score(a).total_cmp(&score(b))
        })
        .map(|(index, _)| index)
}

/// The measured observer-attached face is composed unless the exact source
/// frame already carries it (observed blit) or the hide control is active.
fn observer_face_overlay_enabled(observed_blitted: bool, no_overlay: Option<bool>) -> bool {
    !observed_blitted && no_overlay != Some(true)
}

/// Source-space bounding box of the observer mask (alpha < 128), expanded by
/// one sample so every output pixel with a masked bilinear footprint is kept.
fn observer_face_mask_bounds(view: &ObservedView) -> Option<(usize, usize, usize, usize)> {
    let (vw, vh) = (view.width, view.height);
    if vw == 0 || vh == 0 || view.rgba.len() != vw * vh * 4 {
        return None;
    }
    let src = &view.rgba;
    let mut top = None;
    let mut bottom = 0usize;
    for sy in 0..vh {
        let row = &src[sy * vw * 4..(sy + 1) * vw * 4];
        if row.chunks_exact(4).any(|p| p[3] < 128) {
            if top.is_none() {
                top = Some(sy);
            }
            bottom = sy;
        }
    }
    let top = top?;
    let mut left = vw;
    let mut right = 0usize;
    for sy in top..=bottom {
        let row = &src[sy * vw * 4..(sy + 1) * vw * 4];
        for sx in 0..vw {
            if row[sx * 4 + 3] < 128 {
                left = left.min(sx);
                right = right.max(sx);
            }
        }
    }
    Some((
        left.saturating_sub(1),
        (right + 1).min(vw - 1),
        top.saturating_sub(1),
        (bottom + 1).min(vh - 1),
    ))
}

/// Composite the observer's own masked pixels (source alpha < 128) from one
/// recorded view, opaque and screen-fixed, bilinear-resampled to the output.
fn composite_observer_face(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    view: &ObservedView,
) {
    let Some(bounds) = observer_face_mask_bounds(view) else {
        return;
    };
    composite_observer_face_bounded(rgba, width, height, view, bounds);
}

struct ObserverFaceOverlay {
    view: usize,
    width: usize,
    height: usize,
    /// Per output row: `(byte column offset within the row, source RGB)` for
    /// masked observer pixels.
    rows: Vec<Vec<(u32, [u8; 3])>>,
}

fn apply_observer_face_overlay(rgba: &mut [u8], overlay: &ObserverFaceOverlay) {
    use rayon::prelude::*;
    let out_rows = overlay.width * 4;
    if out_rows == 0 || rgba.len() != out_rows * overlay.height {
        return;
    }
    rgba.par_chunks_mut(out_rows)
        .zip(overlay.rows.par_iter())
        .for_each(|(row, pixels)| {
            for &(column, rgb) in pixels {
                let at = column as usize;
                if at + 4 <= row.len() {
                    row[at..at + 3].copy_from_slice(&rgb);
                    row[at + 3] = 255;
                }
            }
        });
}

fn build_observer_face_overlay(
    view_index: usize,
    width: usize,
    height: usize,
    view: &ObservedView,
    (bx0, bx1, by0, by1): (usize, usize, usize, usize),
) -> ObserverFaceOverlay {
    let mut overlay = ObserverFaceOverlay {
        view: view_index,
        width,
        height,
        rows: (0..height).map(|_| Vec::new()).collect(),
    };
    if width == 0 || height == 0 || view.width == 0 || view.height == 0 {
        return overlay;
    }
    let (vw, vh) = (view.width, view.height);
    let src = &view.rgba;
    let sx_scale = vw as f32 / width as f32;
    let sy_scale = vh as f32 / height as f32;
    let mut xs = Vec::with_capacity(width);
    for x in 0..width {
        let fx = (x as f32 + 0.5) * sx_scale - 0.5;
        let x0 = (fx.floor().max(0.0) as usize).min(vw - 1);
        let x1 = (fx.floor().max(0.0) as usize + 1).min(vw - 1);
        let tx = (fx - x0 as f32).clamp(0.0, 1.0);
        xs.push((x0 * 4, x1 * 4, tx, 1.0 - tx));
    }
    let mut ys = Vec::with_capacity(height);
    for y in 0..height {
        let fy = (y as f32 + 0.5) * sy_scale - 0.5;
        let y0 = fy.floor().max(0.0) as usize;
        let y1 = (y0 + 1).min(vh - 1);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        ys.push((y0 * vw * 4, y1 * vw * 4, ty, 1.0 - ty));
    }
    let x_lo = xs
        .iter()
        .position(|&(c0, c1, _, _)| (c0 / 4) <= bx1 && (c1 / 4) >= bx0)
        .unwrap_or(width);
    let x_hi = xs
        .iter()
        .rposition(|&(c0, c1, _, _)| (c0 / 4) <= bx1 && (c1 / 4) >= bx0)
        .unwrap_or(0);
    let y_lo = ys
        .iter()
        .position(|&(row0, row1, _, _)| (row0 / (vw * 4)) <= by1 && (row1 / (vw * 4)) >= by0)
        .unwrap_or(height);
    let y_hi = ys
        .iter()
        .rposition(|&(row0, row1, _, _)| (row0 / (vw * 4)) <= by1 && (row1 / (vw * 4)) >= by0)
        .unwrap_or(0);
    if x_lo > x_hi || y_lo > y_hi {
        return overlay;
    }
    use rayon::prelude::*;
    overlay.rows[y_lo..=y_hi]
        .par_iter_mut()
        .enumerate()
        .for_each(|(offset, row_pixels)| {
            let y = y_lo + offset;
            let &(row0, row1, ty, omy) = &ys[y];
            let s0 = &src[row0..row0 + vw * 4];
            let s1 = &src[row1..row1 + vw * 4];
            let mut pixels = Vec::new();
            for x in x_lo..=x_hi {
                let (c0, c1, tx, omx) = xs[x];
                let (alpha, rgb) = unsafe {
                    let top3 = (*s0.get_unchecked(c0 + 3) as f32) * omx
                        + (*s0.get_unchecked(c1 + 3) as f32) * tx;
                    let bottom3 = (*s1.get_unchecked(c0 + 3) as f32) * omx
                        + (*s1.get_unchecked(c1 + 3) as f32) * tx;
                    let alpha = top3 * omy + bottom3 * ty;
                    let mut rgb = [0u8; 3];
                    if alpha < 128.0 {
                        for c in 0..3 {
                            let top = (*s0.get_unchecked(c0 + c) as f32) * omx
                                + (*s0.get_unchecked(c1 + c) as f32) * tx;
                            let bottom = (*s1.get_unchecked(c0 + c) as f32) * omx
                                + (*s1.get_unchecked(c1 + c) as f32) * tx;
                            rgb[c] = (top * omy + bottom * ty).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                    (alpha, rgb)
                };
                if alpha < 128.0 {
                    pixels.push(((x * 4) as u32, rgb));
                }
            }
            *row_pixels = pixels;
        });
    overlay
}

fn composite_observer_face_bounded(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    view: &ObservedView,
    bounds: (usize, usize, usize, usize),
) {
    let overlay = build_observer_face_overlay(0, width, height, view, bounds);
    apply_observer_face_overlay(rgba, &overlay);
}

fn parse_observed_views(bytes: &[u8]) -> Option<Vec<ObservedView>> {
    if bytes.len() < 8 || &bytes[0..4] != b"OBSV" {
        return None;
    }
    struct Entry<'a> {
        name: String,
        position: [f32; 3],
        yaw: f32,
        pitch: f32,
        fov_deg: f32,
        roll: f32,
        width: usize,
        height: usize,
        png: &'a [u8],
    }
    let count = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    let mut offset = 8usize;
    let mut entries: Vec<Entry> = Vec::with_capacity(count);
    for _ in 0..count {
        if offset + 32 > bytes.len() {
            return None;
        }
        let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let u = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let position = [f(offset), f(offset + 4), f(offset + 8)];
        let yaw = f(offset + 12);
        let pitch = f(offset + 16);
        let fov_deg = f(offset + 20);
        let roll = f(offset + 24);
        let name_len = u(offset + 28);
        let name_start = offset + 32;
        if name_start + name_len + 12 > bytes.len() {
            return None;
        }
        let name = String::from_utf8_lossy(&bytes[name_start..name_start + name_len]).to_string();
        let width = u(name_start + name_len);
        let height = u(name_start + name_len + 4);
        let length = u(name_start + name_len + 8);
        let png_start = name_start + name_len + 12;
        if png_start + length > bytes.len() {
            return None;
        }
        entries.push(Entry {
            name,
            position,
            yaw,
            pitch,
            fov_deg,
            roll,
            width,
            height,
            png: &bytes[png_start..png_start + length],
        });
        offset = png_start + length;
    }
    // PNG decode is the startup's dominant cost (measured: 34 s of a 40 s
    // startup for 96 720p views, single-threaded). Decode in parallel across
    // all cores: the result is identical, only the wall time changes.
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(entries.len().max(1));
    let chunk = entries.len().div_ceil(threads).max(1);
    let mut decoded: Vec<Option<(Vec<u8>, usize, usize)>> = vec![None; entries.len()];
    std::thread::scope(|scope| {
        for (chunk_entries, chunk_out) in
            entries.chunks(chunk).zip(decoded.chunks_mut(chunk))
        {
            scope.spawn(move || {
                for (entry, slot) in chunk_entries.iter().zip(chunk_out.iter_mut()) {
                    if let Ok(image) = image::load_from_memory(entry.png) {
                        let image = image.to_rgba8();
                        if image.width() as usize == entry.width
                            && image.height() as usize == entry.height
                        {
                            *slot = Some((image.into_raw(), entry.width, entry.height));
                        }
                    }
                }
            });
        }
    });
    let mut views = Vec::with_capacity(entries.len());
    for (entry, decoded) in entries.into_iter().zip(decoded) {
        let (rgba, width, height) = decoded?;
        views.push(ObservedView {
            name: entry.name,
            position: entry.position,
            yaw: entry.yaw,
            pitch: entry.pitch,
            fov_deg: entry.fov_deg,
            roll: entry.roll,
            width,
            height,
            rgba,
            depth_width: 0,
            depth_height: 0,
            depth: Vec::new(),
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        });
    }
    Some(views)
}

fn parse_dense(bytes: &[u8]) -> Vec<(String, usize, usize, Vec<f32>)> {
    if bytes.len() < 8 || &bytes[0..4] != b"DNSV" {
        return Vec::new();
    }
    let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let mut offset = 8usize;
    let mut views = Vec::with_capacity(count);
    for _ in 0..count {
        if offset + 4 > bytes.len() {
            break;
        }
        let name_len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        if offset + name_len + 8 > bytes.len() {
            break;
        }
        let name = String::from_utf8_lossy(&bytes[offset..offset + name_len]).to_string();
        offset += name_len;
        let width = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let height = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        offset += 8;
        let count = width * height;
        if offset + count * 4 > bytes.len() {
            break;
        }
        let mut depth = Vec::with_capacity(count);
        for index in 0..count {
            let at = offset + index * 4;
            depth.push(f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()));
        }
        offset += count * 4;
        views.push((name, width, height, depth));
    }
    views
}

/// The observed radiance plus the seed's own proxy boxes. The renderer layers
/// and extends its panels for the raster pass; the reprojection must use the
/// seed's original fitted boxes, or it walks a different surface than the one
/// the pages were baked on (measured: holdout edge IoU 0.056 vs the raw-box
/// probe's 0.100).
pub struct ObservedField {
    pub views: Vec<ObservedView>,
    pub panels: Vec<([f32; 3], [f32; 3])>,
    /// The fused support: camera-independent, refined once at load.
    pub surfels: Vec<Surfel>,
    /// The support cell, derived from the depth grid (one texel at the median
    /// depth). Zero when the seed carries no measured depth.
    pub cell: f32,
}

/// One surface element of the fused field. Geometry is the only cached face;
/// the radiance stays the nearest view's flux, sampled per observer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Surfel {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// How many observations made this voxel.
    pub count: u32,
    /// How many views agree with the chosen point (its own view included).
    pub agreement: u32,
}

/// The generator's facet complex from the scene's program: boundary planes
/// `[nx, ny, nz, d]` that the level build clips into the triangle store.
fn load_facets(
    bundle: &Path,
    config: &crate::config::FacetConfig,
) -> Vec<rheo_dzog_render::level::FacetPlane> {
    if config.no_facets == Some(true) {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(bundle) else {
        return Vec::new();
    };
    let Ok(scene) = read_section(&bytes, "scene") else {
        return Vec::new();
    };
    let Ok(scene) = serde_json::from_slice::<serde_json::Value>(&scene) else {
        return Vec::new();
    };
    facets_from_scene(&scene, config)
}

fn facets_from_scene(
    scene: &serde_json::Value,
    config: &crate::config::FacetConfig,
) -> Vec<rheo_dzog_render::level::FacetPlane> {
    if config.no_facets == Some(true) {
        return Vec::new();
    }
    // The shell facets belong to the first region; without bounds they would
    // clip to the union box and slice the corridor and the second region.
    let region = scene.get("regions").and_then(|regions| regions.get(0));
    let at = |value: &serde_json::Value, index: usize| {
        value[index].as_f64().unwrap_or(0.0) as f32
    };
    let region_min = region.map(|region| {
        [at(&region["min"], 0), at(&region["min"], 1), at(&region["min"], 2)]
    });
    let region_max = region.map(|region| {
        [at(&region["max"], 0), at(&region["max"], 1), at(&region["max"], 2)]
    });
    let debug = config.debug == Some(true);
    let limit: Option<usize> = config.max;
    scene
        .get("program")
        .and_then(|program| program.get("facets"))
        .and_then(|facets| facets.as_array())
        .map(|facets| {
            facets
                .iter()
                .filter_map(|facet| {
                    let normal = facet.get("normal")?.as_array()?;
                    let bounds = facet
                        .get("bounds")
                        .and_then(|bounds| bounds.as_array())
                        .filter(|bounds| bounds.len() == 4)
                        .map(|bounds| {
                            [
                                bounds[0].as_f64().unwrap_or(f64::NEG_INFINITY) as f32,
                                bounds[1].as_f64().unwrap_or(f64::INFINITY) as f32,
                                bounds[2].as_f64().unwrap_or(f64::NEG_INFINITY) as f32,
                                bounds[3].as_f64().unwrap_or(f64::INFINITY) as f32,
                            ]
                        })
                        .unwrap_or([
                            f32::NEG_INFINITY,
                            f32::INFINITY,
                            f32::NEG_INFINITY,
                            f32::INFINITY,
                        ]);
                    let normal = [
                        normal.first()?.as_f64()? as f32,
                        normal.get(1)?.as_f64()? as f32,
                        normal.get(2)?.as_f64()? as f32,
                    ];
                    let offset = facet.get("offset")?.as_f64()? as f32;
                    let mut bounds = bounds;
                    if bounds.iter().any(|value| value.is_infinite()) {
                        if let (Some(min), Some(max)) = (region_min, region_max) {
                            let polygon = rheo_dzog_render::level::plane_box_polygon(
                                normal, offset, min, max,
                            );
                            if polygon.len() < 3 {
                                return None;
                            }
                            let reference = if normal[2].abs() < 0.9 {
                                [0.0, 0.0, 1.0]
                            } else {
                                [1.0, 0.0, 0.0]
                            };
                            let unit = |value: [f32; 3]| {
                                let length = (value[0] * value[0]
                                    + value[1] * value[1]
                                    + value[2] * value[2])
                                    .sqrt()
                                    .max(1e-9);
                                [value[0] / length, value[1] / length, value[2] / length]
                            };
                            let u = unit([
                                normal[1] * reference[2] - normal[2] * reference[1],
                                normal[2] * reference[0] - normal[0] * reference[2],
                                normal[0] * reference[1] - normal[1] * reference[0],
                            ]);
                            let v = [
                                normal[1] * u[2] - normal[2] * u[1],
                                normal[2] * u[0] - normal[0] * u[2],
                                normal[0] * u[1] - normal[1] * u[0],
                            ];
                            let mut umin = f32::INFINITY;
                            let mut umax = f32::NEG_INFINITY;
                            let mut vmin = f32::INFINITY;
                            let mut vmax = f32::NEG_INFINITY;
                            for point in polygon {
                                let pu = point[0] * u[0] + point[1] * u[1] + point[2] * u[2];
                                let pv = point[0] * v[0] + point[1] * v[1] + point[2] * v[2];
                                umin = umin.min(pu);
                                umax = umax.max(pu);
                                vmin = vmin.min(pv);
                                vmax = vmax.max(pv);
                            }
                            bounds = [umin, umax, vmin, vmax];
                        }
                    }
                    if debug {
                        eprintln!(
                            "facet n [{:+.2},{:+.2},{:+.2}] d {:+.2} bounds {:?}",
                            normal[0], normal[1], normal[2], offset, bounds
                        );
                    }
                    Some(rheo_dzog_render::level::FacetPlane { normal, offset, bounds })
                })
                .collect::<Vec<rheo_dzog_render::level::FacetPlane>>()
        })
        .unwrap_or_default()
        .into_iter()
        .take(limit.unwrap_or(usize::MAX))
        .collect()
}

/// Write the fused support for the generator:/// Write the fused support for the generator: `SURF`, cell, count, then per
/// surfel position (3 f32), normal (3 f32), count (u32), agreement (u32).
fn dump_surfels(path: &Path, field: &ObservedField) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    out.write_all(b"SURF")?;
    out.write_all(&field.cell.to_le_bytes())?;
    out.write_all(&(field.surfels.len() as u32).to_le_bytes())?;
    for surfel in &field.surfels {
        for value in surfel.position.iter().chain(surfel.normal.iter()) {
            out.write_all(&value.to_le_bytes())?;
        }
        out.write_all(&surfel.count.to_le_bytes())?;
        out.write_all(&surfel.agreement.to_le_bytes())?;
    }
    out.flush()
}

/// Load the observed views and the seed's fitted panel boxes. A seed without/// Load the observed views and the seed's fitted panel boxes. A seed without
/// the section is unchanged: the proxy render is the only face.
pub fn load_observed_field(path: &Path) -> ObservedField {
    let Ok(bytes) = std::fs::read(path) else {
        return ObservedField {
            views: Vec::new(),
            panels: Vec::new(),
            surfels: Vec::new(),
            cell: 0.0,
        };
    };
    let config = crate::config::env_patch();
    load_observed_field_bytes_with_config(&bytes, &config)
}

#[allow(dead_code)]
pub(crate) fn load_observed_field_bytes(bytes: &[u8]) -> ObservedField {
    let config = crate::config::env_patch();
    load_observed_field_bytes_with_config(bytes, &config)
}

pub(crate) fn load_observed_field_bytes_with_config(
    bytes: &[u8],
    config: &RunConfig,
) -> ObservedField {
    let mut views = read_section(bytes, "evidence/appearance")
        .ok()
        .and_then(|section| parse_observed_views(&section))
        .unwrap_or_default();
    // Measured depth travels beside the appearance, keyed by the observed view.
    if let Ok(section) = read_section(bytes, "evidence/dense") {
        for (name, depth_width, depth_height, depth) in parse_dense(&section) {
            if let Some(view) = views.iter_mut().find(|view| view.name == name) {
                view.depth_width = depth_width;
                view.depth_height = depth_height;
                view.depth = depth;
            }
        }
    }
    // Build-time excitation (temporal residual authored per view when the
    // field was built): either a single PNG aligned to the first view
    // (rank-1 sources) or an EXC1 container of per-view PNGs keyed by name.
    if let Ok(section) = read_section(bytes, "evidence/excitation") {
        let attach = |view: &mut ObservedView, png: &[u8]| {
            if let Ok(img) = image::load_from_memory(png) {
                let rgb = img.to_rgb8();
                view.excitation_width = rgb.width() as usize;
                view.excitation_height = rgb.height() as usize;
                view.excitation = rgb.into_raw();
            }
        };
        if section.len() >= 4 && &section[..4] == b"EXC1" {
            let mut off = 8usize;
            let count = u32::from_le_bytes(section[4..8].try_into().unwrap_or([0; 4])) as usize;
            for _ in 0..count {
                if off + 4 > section.len() { break; }
                let nl = u32::from_le_bytes(section[off..off + 4].try_into().unwrap()) as usize;
                off += 4;
                if off + nl + 4 > section.len() { break; }
                let name = String::from_utf8_lossy(&section[off..off + nl]).into_owned();
                off += nl;
                let pl = u32::from_le_bytes(section[off..off + 4].try_into().unwrap()) as usize;
                off += 4;
                if off + pl > section.len() { break; }
                let png = &section[off..off + pl];
                off += pl;
                if let Some(view) = views.iter_mut().find(|v| v.name == name) {
                    attach(view, png);
                }
            }
        } else if let Some(view) = views.first_mut() {
            attach(view, &section);
        }
    }
    let panels = read_section(bytes, "scene")
        .ok()
        .and_then(|section| serde_json::from_slice::<serde_json::Value>(&section).ok())
        .and_then(|scene| {
            let boxes = scene.get("panels")?.as_array()?;
            let mut out = Vec::with_capacity(boxes.len());
            for panel in boxes {
                let min = panel.get("min")?.as_array()?;
                let max = panel.get("max")?.as_array()?;
                if min.len() < 3 || max.len() < 3 {
                    continue;
                }
                let at = |v: &[serde_json::Value], i: usize| v[i].as_f64().unwrap_or(0.0) as f32;
                out.push((
                    [at(min, 0), at(min, 1), at(min, 2)],
                    [at(max, 0), at(max, 1), at(max, 2)],
                ));
            }
            Some(out)
        })
        .unwrap_or_default();
    // The fused surfel support is only needed for the fusion warp; the
    // per-view depth warp does not use it. RHEO_SKIP_SURFELS skips the
    // minutes-long voxelisation at load (the window path).
    // The fused surfel support is only consumed by the fusion warp
    // (RHEO_WARP_FUSION); the field-surface appearance path never reads it.
    // Voxelising 12M depth samples cost 30 s of a 40 s startup, so it is
    // built only when a caller asks for fusion (or the window's legacy path
    // via RHEO_BUILD_SURFELS).
    let need_surfels = config.warp.fusion == Some(true)
        || config.warp.build_surfels == Some(true);
    let (surfels, cell) = if !need_surfels {
        // Cell from the depth median only (the warp's footprint law needs
        // it); the voxelisation itself is skipped.
        let mut samples: Vec<f32> = views
            .iter()
            .filter(|v| v.depth_width > 0)
            .flat_map(|v| v.depth.iter().step_by(32).copied())
            .filter(|z| *z > 0.05)
            .collect();
        let cell = if samples.is_empty() || views.is_empty() {
            0.0
        } else {
            samples.sort_by(f32::total_cmp);
            let median_depth = samples[samples.len() / 2];
            let dh = views.iter().filter(|v| v.depth_height > 0).map(|v| v.depth_height).min().unwrap_or(1) as f32;
            let tan_half = (0.5 * views[0].fov_deg.to_radians()).tan();
            (median_depth * 2.0 * tan_half / dh.max(1.0)).clamp(0.02, 0.25)
        };
        (Vec::new(), cell)
    } else {
        build_surfels(&views)
    };
    ObservedField {
        views,
        panels,
        surfels,
        cell,
    }
}

/// Fuse every observed view's measured depth into one support, then refine
/// each voxel by cross-view agreement: the chosen point is the sample the
/// other views' own measured depths confirm. A voxel seen by one view is a
/// claim; a point confirmed by several is a surface. The support is
/// camera-independent, so it is built once and carried by the seed's field.
fn build_surfels(views: &[ObservedView]) -> (Vec<Surfel>, f32) {
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f32; 3]| {
        let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
        [a[0] / n, a[1] / n, a[2] / n]
    };
    let basis = |yaw: f32, pitch: f32| {
        let forward = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
        let right = unit(cross([0.0, 1.0, 0.0], forward));
        let up = cross(right, forward);
        (forward, right, up)
    };
    struct ViewProj<'a> {
        view: &'a ObservedView,
        forward: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        fx: f32,
        cx: f32,
        cy: f32,
        roll_sin: f32,
        roll_cos: f32,
    }
    let proj: Vec<ViewProj> = views
        .iter()
        .filter(|view| {
            view.depth_width > 0
                && view.depth_height > 0
                && view.depth.len() == view.depth_width * view.depth_height
        })
        .map(|view| {
            let (forward, right, up) = basis(view.yaw, view.pitch);
            let (roll_sin, roll_cos) = view.roll.sin_cos();
            ViewProj {
                view,
                forward,
                right,
                up,
                fx: (view.height as f32 * 0.5)
                    / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6),
                cx: view.width as f32 * 0.5,
                cy: view.height as f32 * 0.5,
                roll_sin,
                roll_cos,
            }
        })
        .collect();
    if proj.is_empty() {
        return (Vec::new(), 0.0);
    }
    // The support cell is the measurement's own resolution: one depth texel at
    // the median depth. Derived, never tuned.
    let mut samples: Vec<f32> = proj
        .iter()
        .flat_map(|view| view.view.depth.iter().step_by(32).copied())
        .filter(|z| *z > 0.05)
        .collect();
    if samples.is_empty() {
        return (Vec::new(), 0.0);
    }
    samples.sort_by(f32::total_cmp);
    let median_depth = samples[samples.len() / 2];
    let dh = proj[0].view.depth_height.max(1) as f32;
    let tan_half = (0.5 * proj[0].view.fov_deg.to_radians()).tan();
    let cell = (median_depth * 2.0 * tan_half / dh).clamp(0.02, 0.25);

    let unproject = |view: &ObservedView, dx: usize, dy: usize, z: f32| -> [f32; 3] {
        let vw = view.width as f32;
        let vh = view.height as f32;
        let vfx = (vh * 0.5) / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6);
        let vcx = vw * 0.5;
        let vcy = vh * 0.5;
        let u = (dx as f32 + 0.5) * vw / view.depth_width as f32;
        let v = (dy as f32 + 0.5) * vh / view.depth_height as f32;
        let (uu, vv) = if view.roll.abs() < 1e-6 {
            (u, v)
        } else {
            let (rs, rc) = view.roll.sin_cos();
            let rx = u - vcx;
            let ry = v - vcy;
            (vcx + rc * rx - rs * ry, vcy + rs * rx + rc * ry)
        };
        let x = (uu - vcx) / vfx;
        let y = -(vv - vcy) / vfx;
        let (vf, vr, vu) = basis(view.yaw, view.pitch);
        [
            view.position[0] + z * (vr[0] * x + vu[0] * y + vf[0]),
            view.position[1] + z * (vr[1] * x + vu[1] * y + vf[1]),
            view.position[2] + z * (vr[2] * x + vu[2] * y + vf[2]),
        ]
    };

    struct Voxel {
        count: u32,
        points: [[f32; 3]; 4],
        normal: [f32; 3],
    }
    let mut voxels: std::collections::HashMap<[i32; 3], Voxel> =
        std::collections::HashMap::new();
    for view in views {
        let (dw, dhv) = (view.depth_width, view.depth_height);
        if dw == 0 || dhv == 0 || view.depth.len() != dw * dhv {
            continue;
        }
        for dy in 0..dhv {
            for dx in 0..dw {
                let z = view.depth[dy * dw + dx];
                if !(z > 0.05) {
                    continue;
                }
                let point = unproject(view, dx, dy, z);
                let key = [
                    (point[0] / cell).floor() as i32,
                    (point[1] / cell).floor() as i32,
                    (point[2] / cell).floor() as i32,
                ];
                let entry = voxels.entry(key).or_insert(Voxel {
                    count: 0,
                    points: [[0.0f32; 3]; 4],
                    normal: [0.0f32; 3],
                });
                if (entry.count as usize) < 4 {
                    entry.points[entry.count as usize] = point;
                }
                entry.count += 1;
                if dx + 1 < dw && dy + 1 < dhv {
                    let zr = view.depth[dy * dw + dx + 1];
                    let zd = view.depth[(dy + 1) * dw + dx];
                    if zr > 0.05 && zd > 0.05 {
                        let pr = unproject(view, dx + 1, dy, zr);
                        let pd = unproject(view, dx, dy + 1, zd);
                        let normal = unit(cross(
                            [pr[0] - point[0], pr[1] - point[1], pr[2] - point[2]],
                            [pd[0] - point[0], pd[1] - point[1], pd[2] - point[2]],
                        ));
                        entry.normal[0] += normal[0];
                        entry.normal[1] += normal[1];
                        entry.normal[2] += normal[2];
                    }
                }
            }
        }
    }

    let agrees = |point: [f32; 3], view: &ViewProj| -> bool {
        let vo = [
            point[0] - view.view.position[0],
            point[1] - view.view.position[1],
            point[2] - view.view.position[2],
        ];
        let vz = dot(vo, view.forward);
        if vz <= 0.05 {
            return false;
        }
        let u = view.cx + view.fx * dot(vo, view.right) / vz;
        let v = view.cy - view.fx * dot(vo, view.up) / vz;
        let (su, sv) = if view.view.roll.abs() < 1e-6 {
            (u, v)
        } else {
            let dx = u - view.cx;
            let dy = v - view.cy;
            (
                view.cx + view.roll_cos * dx + view.roll_sin * dy,
                view.cy - view.roll_sin * dx + view.roll_cos * dy,
            )
        };
        if su < 0.0 || sv < 0.0 || su >= view.view.width as f32 - 1.0 || sv >= view.view.height as f32 - 1.0
        {
            return false;
        }
        let (dw, dhv) = (view.view.depth_width, view.view.depth_height);
        let dx = ((su * dw as f32 / view.view.width as f32) as usize).min(dw - 1);
        let dy = ((sv * dhv as f32 / view.view.height as f32) as usize).min(dhv - 1);
        let witness = view.view.depth[dy * dw + dx];
        witness > 0.05 && (witness - vz).abs() <= 0.03 * vz + 2.0 * cell
    };

    let mut surfels = Vec::with_capacity(voxels.len());
    for voxel in voxels.values() {
        let n = (voxel.count as usize).min(4);
        let mut best = 0usize;
        let mut best_agreement = 0u32;
        for (index, point) in voxel.points[..n].iter().enumerate() {
            let agreement = proj
                .iter()
                .filter(|view| agrees(*point, view))
                .count() as u32;
            if agreement > best_agreement {
                best_agreement = agreement;
                best = index;
            }
        }
        let normal = unit(voxel.normal);
        // Photometric refinement: the true surface depth is the one where the
        // views agree in colour. Search a small along-normal offset and keep
        // the minimum cross-view colour variance, so a surfel lands on the
        // photometric surface rather than the voxel centre.
        let sample = |point: [f32; 3], view: &ViewProj| -> Option<([f32; 3], f32)> {
            let vo = [
                point[0] - view.view.position[0],
                point[1] - view.view.position[1],
                point[2] - view.view.position[2],
            ];
            let vz = dot(vo, view.forward);
            if vz <= 0.05 {
                return None;
            }
            let u = view.cx + view.fx * dot(vo, view.right) / vz;
            let v = view.cy - view.fx * dot(vo, view.up) / vz;
            let (su, sv) = if view.view.roll.abs() < 1e-6 {
                (u, v)
            } else {
                let dx = u - view.cx;
                let dy = v - view.cy;
                (
                    view.cx + view.roll_cos * dx + view.roll_sin * dy,
                    view.cy - view.roll_sin * dx + view.roll_cos * dy,
                )
            };
            if su < 0.0 || sv < 0.0 || su >= view.view.width as f32 - 1.0 || sv >= view.view.height as f32 - 1.0 {
                return None;
            }
            let length = (vo[0] * vo[0] + vo[1] * vo[1] + vo[2] * vo[2]).sqrt().max(1e-6);
            let cosine = -(normal[0] * vo[0] + normal[1] * vo[1] + normal[2] * vo[2]) / length;
            if cosine <= 0.3 {
                return None;
            }
            let at = ((sv as usize) * view.view.width + su as usize) * 4;
            if at + 2 >= view.view.rgba.len() {
                return None;
            }
            Some((
                [
                    view.view.rgba[at] as f32 / 255.0,
                    view.view.rgba[at + 1] as f32 / 255.0,
                    view.view.rgba[at + 2] as f32 / 255.0,
                ],
                cosine,
            ))
        };
        let mut best_variance = f32::INFINITY;
        let mut best_offset = 0.0f32;
        for step in -2i32..=2 {
            let offset = step as f32 * 0.5 * cell;
            let probe = [
                voxel.points[best][0] + normal[0] * offset,
                voxel.points[best][1] + normal[1] * offset,
                voxel.points[best][2] + normal[2] * offset,
            ];
            let mut colours: Vec<[f32; 3]> = Vec::new();
            for view in &proj {
                if let Some((colour, _)) = sample(probe, view) {
                    colours.push(colour);
                    if colours.len() >= 6 {
                        break;
                    }
                }
            }
            if colours.len() < 2 {
                continue;
            }
            let n = colours.len() as f32;
            let mut mean = [0.0f32; 3];
            for colour in &colours {
                for channel in 0..3 {
                    mean[channel] += colour[channel];
                }
            }
            for channel in 0..3 {
                mean[channel] /= n;
            }
            let mut variance = 0.0f32;
            for colour in &colours {
                for channel in 0..3 {
                    variance += (colour[channel] - mean[channel]) * (colour[channel] - mean[channel]);
                }
            }
            variance /= n;
            if variance < best_variance {
                best_variance = variance;
                best_offset = offset;
            }
        }
        let position = [
            voxel.points[best][0] + normal[0] * best_offset,
            voxel.points[best][1] + normal[1] * best_offset,
            voxel.points[best][2] + normal[2] * best_offset,
        ];
        surfels.push(Surfel {
            position,
            normal,
            count: voxel.count,
            agreement: best_agreement,
        });
    }
    (surfels, cell)
}

/// Forward warp from measured per-view depth. Each valid depth texel is a
/// measured 3-D point; its observed colour is splatted into the novel camera
/// with a z-buffer. The `rgba` already holds the proxy render, which stays as
/// the inferred fill where no measured point lands.
fn forward_warp_observed(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    camera: &rheo_dzog_render::room::RoomCamera,
    views: &[ObservedView],
    surfels: &[Surfel],
    cell: f32,
    config: &RunConfig,
) -> Vec<f32> {
    if width < 2 || height < 2 || rgba.len() < width * height * 4 {
        return Vec::new();
    }
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f32; 3]| {
        let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
        [a[0] / n, a[1] / n, a[2] / n]
    };
    let basis = |yaw: f32, pitch: f32| {
        let forward = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
        let right = unit(cross([0.0, 1.0, 0.0], forward));
        let up = cross(right, forward);
        (forward, right, up)
    };
    let (nf, nr, nu) = basis(camera.yaw, camera.pitch);
    let ntan = (0.5 * camera.fov_deg.to_radians()).tan();
    let nfx = (height as f32 * 0.5) / ntan.max(1e-6);
    let ncx = width as f32 * 0.5;
    let ncy = height as f32 * 0.5;
    let mut order: Vec<usize> = (0..views.len()).collect();
    order.sort_by(|&a, &b| {
        let da = [
            views[a].position[0] - camera.position[0],
            views[a].position[1] - camera.position[1],
            views[a].position[2] - camera.position[2],
        ];
        let db = [
            views[b].position[0] - camera.position[0],
            views[b].position[1] - camera.position[1],
            views[b].position[2] - camera.position[2],
        ];
        dot(da, da).total_cmp(&dot(db, db))
    });
    let mut zbuf = vec![f32::INFINITY; width * height];
    let debug = config.diagnostic.warp_debug == Some(true);
    let coverage_priority = config.warp.coverage == Some(true);
    // Fusion is the whole field: every observed view is one support. The
    // fused surface is the measured face; the proxy render stays the fill.
    let fuse = config.warp.fusion == Some(true);
    let view_count: usize = config.warp.views.unwrap_or(3).max(1);
    let warp_count = if fuse { 0 } else { view_count };
    for &index in order.iter().take(warp_count) {
        let view = &views[index];
        let (dw, dh) = (view.depth_width, view.depth_height);
        if dw == 0 || dh == 0 || view.depth.len() != dw * dh {
            continue;
        }
        let vw = view.width as f32;
        let vh = view.height as f32;
        let vtan = (0.5 * view.fov_deg.to_radians()).tan();
        let vfx = (vh * 0.5) / vtan.max(1e-6);
        let vcx = vw * 0.5;
        let vcy = vh * 0.5;
        let (vf, vr, vu) = basis(view.yaw, view.pitch);
        let (roll_sin, roll_cos) = view.roll.sin_cos();
        for dy in 0..dh {
            for dx in 0..dw {
                let z = view.depth[dy * dw + dx];
                if !(z > 0.05) {
                    continue;
                }
                let u = (dx as f32 + 0.5) * vw / dw as f32;
                let v = (dy as f32 + 0.5) * vh / dh as f32;
                // The source image is rolled; the depth pixel is in it. Sample
                // the colour at (u,v) and unproject through the unrolled basis.
                let (uu, vv) = if view.roll.abs() < 1e-6 {
                    (u, v)
                } else {
                    let rx = u - vcx;
                    let ry = v - vcy;
                    (vcx + roll_cos * rx - roll_sin * ry, vcy + roll_sin * rx + roll_cos * ry)
                };
                let x = (uu - vcx) / vfx;
                let y = -(vv - vcy) / vfx;
                let point = [
                    view.position[0] + z * (vr[0] * x + vu[0] * y + vf[0]),
                    view.position[1] + z * (vr[1] * x + vu[1] * y + vf[1]),
                    view.position[2] + z * (vr[2] * x + vu[2] * y + vf[2]),
                ];
                let off = [
                    point[0] - camera.position[0],
                    point[1] - camera.position[1],
                    point[2] - camera.position[2],
                ];
                let zc = dot(off, nf);
                if zc <= 0.05 {
                    continue;
                }
                let sx = ncx + nfx * dot(off, nr) / zc;
                let sy = ncy - nfx * dot(off, nu) / zc;
                if sx < 0.0 || sy < 0.0 || sx >= width as f32 - 1.0 || sy >= height as f32 - 1.0 {
                    continue;
                }
                // Bilinear colour at the observed pixel.
                let su = u.clamp(0.0, vw - 1.001);
                let sv = v.clamp(0.0, vh - 1.001);
                let x0 = su.floor() as usize;
                let y0 = sv.floor() as usize;
                let fx = su - x0 as f32;
                let fy = sv - y0 as f32;
                let at = |px: usize, py: usize, channel: usize| {
                    view.rgba[(py * view.width + px) * 4 + channel] as f32
                };
                let mut colour = [0u8; 3];
                for channel in 0..3 {
                    let top = at(x0, y0, channel) * (1.0 - fx) + at(x0 + 1, y0, channel) * fx;
                    let bottom = at(x0, y0 + 1, channel) * (1.0 - fx) + at(x0 + 1, y0 + 1, channel) * fx;
                    colour[channel] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
                }
                // Adaptive footprint: a surfel of size `cell` at depth zc
                // projects to nfx*cell/zc pixels. Fixed 2x2 splats separate
                // into dots as the camera moves off the recorded views;
                // the footprint grows with magnification so the surface
                // stays healed (density fill shows only where no surfel is).
                let foot = ((nfx * cell / zc).round() as i32).clamp(2, 6);
                let sx0 = sx.round() as i32 - foot / 2;
                let sy0 = sy.round() as i32 - foot / 2;
                for oy in 0..foot {
                    for ox in 0..foot {
                        let xx = (sx0 + ox).clamp(0, width as i32 - 1) as usize;
                        let yy = (sy0 + oy).clamp(0, height as i32 - 1) as usize;
                        let at_pixel = yy * width + xx;
                        // Coverage priority keeps the nearest view's appearance
                        // and lets farther views only fill its holes; depth
                        // priority lets any view win per pixel (interleaves).
                        let take = if coverage_priority {
                            !zbuf[at_pixel].is_finite()
                        } else {
                            zc < zbuf[at_pixel]
                        };
                        if take {
                            zbuf[at_pixel] = zc;
                            let target = at_pixel * 4;
                            rgba[target..target + 3].copy_from_slice(&colour);
                            rgba[target + 3] = 255;
                        }
                    }
                }
            }
        }
    }
    if debug {
        let filled = zbuf.iter().filter(|value| value.is_finite()).count();
        eprintln!(
            "warp: {} views, filled {:.3}",
            warp_count.min(order.len()),
            filled as f32 / (width * height).max(1) as f32
        );
    }
    if fuse {
        fuse_light_field(rgba, width, height, camera, views, surfels, cell, &mut zbuf, debug);
    }
    zbuf
}

/// The one support: fuse the observed depths into voxels, carry each voxel's
/// mean normal, then give the fused geometry the nearest view's radiance.
/// Geometry and light are the two faces: the support is the surface, the
/// nearest view is its flux. Runs after the warp, so it refines the measured
/// surface and only wins where it is nearer; the proxy stays the fill.
fn fuse_light_field(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    camera: &rheo_dzog_render::room::RoomCamera,
    views: &[ObservedView],
    surfels: &[Surfel],
    cell: f32,
    zbuf: &mut [f32],
    debug: bool,
) {
    if views.is_empty() || width < 2 || height < 2 || rgba.len() < width * height * 4 {
        return;
    }
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f32; 3]| {
        let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
        [a[0] / n, a[1] / n, a[2] / n]
    };
    let basis = |yaw: f32, pitch: f32| {
        let forward = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
        let right = unit(cross([0.0, 1.0, 0.0], forward));
        let up = cross(right, forward);
        (forward, right, up)
    };
    let (nf, nr, nu) = basis(camera.yaw, camera.pitch);
    let tan_half = (0.5 * camera.fov_deg.to_radians()).tan().max(1e-6);
    let nfx = height as f32 * 0.5 / tan_half;
    let ncx = width as f32 * 0.5;
    let ncy = height as f32 * 0.5;
    let _unproject = |view: &ObservedView, dx: usize, dy: usize, z: f32| -> [f32; 3] {
        let vw = view.width as f32;
        let vh = view.height as f32;
        let vfx = (vh * 0.5) / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6);
        let vcx = vw * 0.5;
        let vcy = vh * 0.5;
        let u = (dx as f32 + 0.5) * vw / view.depth_width as f32;
        let v = (dy as f32 + 0.5) * vh / view.depth_height as f32;
        let (uu, vv) = if view.roll.abs() < 1e-6 {
            (u, v)
        } else {
            let (rs, rc) = view.roll.sin_cos();
            let rx = u - vcx;
            let ry = v - vcy;
            (vcx + rc * rx - rs * ry, vcy + rs * rx + rc * ry)
        };
        let x = (uu - vcx) / vfx;
        let y = -(vv - vcy) / vfx;
        let (vf, vr, vu) = basis(view.yaw, view.pitch);
        [
            view.position[0] + z * (vr[0] * x + vu[0] * y + vf[0]),
            view.position[1] + z * (vr[1] * x + vu[1] * y + vf[1]),
            view.position[2] + z * (vr[2] * x + vu[2] * y + vf[2]),
        ]
    };
    // The support is camera-independent: it was fused and refined once at
    // load. This pass only projects it; the warp is the fill.
    let mut fused_depth = vec![f32::INFINITY; width * height];
    let mut order: Vec<usize> = (0..views.len()).collect();
    order.sort_by(|&a, &b| {
        let da = [
            views[a].position[0] - camera.position[0],
            views[a].position[1] - camera.position[1],
            views[a].position[2] - camera.position[2],
        ];
        let db = [
            views[b].position[0] - camera.position[0],
            views[b].position[1] - camera.position[1],
            views[b].position[2] - camera.position[2],
        ];
        dot(da, da).total_cmp(&dot(db, db))
    });
    let nearest = &views[order[0]];
    let nvw = nearest.width as f32;
    let nvh = nearest.height as f32;
    let nvfx = (nvh * 0.5) / (0.5 * nearest.fov_deg.to_radians()).tan().max(1e-6);
    let nvcx = nvw * 0.5;
    let nvcy = nvh * 0.5;
    let (nvf, nvr, nvu) = basis(nearest.yaw, nearest.pitch);
    let (nrs, nrc) = nearest.roll.sin_cos();
    for surfel in surfels {
        let point = surfel.position;
        let normal = &surfel.normal;
        let off = [
            point[0] - camera.position[0],
            point[1] - camera.position[1],
            point[2] - camera.position[2],
        ];
        let zc = dot(off, nf);
        let dist = dot(off, off).sqrt();
        if zc <= 0.05 || dist < 0.3 {
            continue;
        }
        let sx = ncx + nfx * dot(off, nr) / zc;
        let sy = ncy - nfx * dot(off, nu) / zc;
        if sx < 0.0 || sy < 0.0 || sx >= width as f32 - 1.0 || sy >= height as f32 - 1.0 {
            continue;
        }
        // The footprint is the surfel's own cell on its tangent plane: a cell
        // projects as an oriented ellipse, not a screen disk.
        let nl = dot(*normal, *normal).sqrt();
        if nl < 1e-6 {
            continue;
        }
        let n = [normal[0] / nl, normal[1] / nl, normal[2] / nl];
        let base = if n[0].abs() < n[1].abs() && n[0].abs() < n[2].abs() {
            [1.0, 0.0, 0.0]
        } else if n[1].abs() < n[2].abs() {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let t1 = unit(cross(n, base));
        let t2 = cross(n, t1);
        let scale = (width as f32 * 0.5) / tan_half * (cell * 0.7) / zc;
        let a1 = scale * dot(t1, nr);
        let a2 = -scale * dot(t1, nu);
        let b1 = scale * dot(t2, nr);
        let b2 = -scale * dot(t2, nu);
        let det = a1 * b2 - a2 * b1;
        if det.abs() < 1e-4 {
            continue;
        }
        let reach = ((a1.abs() + b1.abs()).max(a2.abs() + b2.abs()).ceil() as i32).min(6);
        let sx0 = sx.round() as i32;
        let sy0 = sy.round() as i32;
        for oy in -reach..=reach {
            for ox in -reach..=reach {
                let ex = (b2 * ox as f32 - b1 * oy as f32) / det;
                let ey = (-a2 * ox as f32 + a1 * oy as f32) / det;
                if ex * ex + ey * ey > 1.0 {
                    continue;
                }
                let xx = (sx0 + ox).clamp(0, width as i32 - 1) as usize;
                let yy = (sy0 + oy).clamp(0, height as i32 - 1) as usize;
                let at_pixel = yy * width + xx;
                // The surfel is a plane, so its depth is resolved per pixel,
                // not at the centre: a flat depth makes grazing splats fight
                // every pixel and the field becomes a stipple.
                let rx = (xx as f32 - ncx) / nfx;
                let ry = -(yy as f32 - ncy) / nfx;
                let dir = [
                    nf[0] + nr[0] * rx + nu[0] * ry,
                    nf[1] + nr[1] * rx + nu[1] * ry,
                    nf[2] + nr[2] * rx + nu[2] * ry,
                ];
                let denom = dot(n, dir);
                if denom.abs() < 1e-6 {
                    continue;
                }
                let t = dot(n, [point[0] - camera.position[0], point[1] - camera.position[1], point[2] - camera.position[2]]) / denom;
                let depth = t * dot(dir, nf);
                if depth <= 0.05 || depth >= fused_depth[at_pixel] {
                    continue;
                }
                // The support is the surface; its flux is sampled once for the
                // whole frame (below), so overlapping splats cannot grain it.
                fused_depth[at_pixel] = depth;
                zbuf[at_pixel] = depth;
            }
        }
    }
    // The support is a surface, not a spray. A depth bilateral filter removes
    // the per-splat outliers *within* a surface while leaving a discontinuity
    // (a depth jump) untouched, so the fusion does not round off edges.
    let mut smooth = fused_depth.clone();
    for yy in 0..height {
        for xx in 0..width {
            let centre = fused_depth[yy * width + xx];
            if !centre.is_finite() {
                continue;
            }
            let sigma_r = 0.03 * centre;
            let inv_r = 1.0 / (2.0 * sigma_r * sigma_r).max(1e-9);
            let mut sum = 0.0f32;
            let mut weight_sum = 0.0f32;
            for oy in -1i32..=1 {
                for ox in -1i32..=1 {
                    let sx = (xx as i32 + ox).clamp(0, width as i32 - 1) as usize;
                    let sy = (yy as i32 + oy).clamp(0, height as i32 - 1) as usize;
                    let value = fused_depth[sy * width + sx];
                    if !value.is_finite() {
                        continue;
                    }
                    let spatial = (-(ox * ox + oy * oy) as f32 * 0.5).exp();
                    let range = (-(value - centre) * (value - centre) * inv_r).exp();
                    let weight = spatial * range;
                    sum += value * weight;
                    weight_sum += weight;
                }
            }
            if weight_sum > 0.0 {
                smooth[yy * width + xx] = sum / weight_sum;
            }
        }
    }
    fused_depth = smooth;
    // The source is sampled at the band the point grid can carry: a 2x2 box
    // mip. Full-resolution sampling aliases into stipple (measured: edge IoU
    // 0.049); a coarser band loses the texture (0.171).
    let (mw, mh) = ((nearest.width / 2).max(1), (nearest.height / 2).max(1));
    let mut mip = vec![0u8; mw * mh * 3];
    for my in 0..mh {
        for mx in 0..mw {
            for channel in 0..3 {
                let mut sum = 0u32;
                for sy in 0..2 {
                    for sx in 0..2 {
                        let px = (2 * mx + sx).min(nearest.width - 1);
                        let py = (2 * my + sy).min(nearest.height - 1);
                        sum += nearest.rgba[(py * nearest.width + px) * 4 + channel] as u32;
                    }
                }
                mip[(my * mw + mx) * 3 + channel] = (sum / 4) as u8;
            }
        }
    }
    // One flux for the whole fused surface: every covered pixel is unprojected
    // through its own depth and sampled from the nearest view. The colour is
    // then a continuous function of the destination pixel, not a mosaic of
    // per-surfel samples.
    for yy in 0..height {
        for xx in 0..width {
            let at_pixel = yy * width + xx;
            let depth = fused_depth[at_pixel];
            if !depth.is_finite() {
                continue;
            }
            let rx = (xx as f32 - ncx) / nfx;
            let ry = -(yy as f32 - ncy) / nfx;
            let dir = [
                nf[0] + nr[0] * rx + nu[0] * ry,
                nf[1] + nr[1] * rx + nu[1] * ry,
                nf[2] + nr[2] * rx + nu[2] * ry,
            ];
            let scale = depth / dot(dir, nf);
            let q = [
                camera.position[0] + dir[0] * scale,
                camera.position[1] + dir[1] * scale,
                camera.position[2] + dir[2] * scale,
            ];
            let vo = [
                q[0] - nearest.position[0],
                q[1] - nearest.position[1],
                q[2] - nearest.position[2],
            ];
            let vz = dot(vo, nvf);
            if vz <= 0.05 {
                continue;
            }
            let vu_pix = nvcx + nvfx * dot(vo, nvr) / vz;
            let vv_pix = nvcy - nvfx * dot(vo, nvu) / vz;
            let (su, sv) = if nearest.roll.abs() < 1e-6 {
                (vu_pix, vv_pix)
            } else {
                let dx = vu_pix - nvcx;
                let dy = vv_pix - nvcy;
                (nvcx + nrc * dx + nrs * dy, nvcy - nrs * dx + nrc * dy)
            };
            if su < 0.0 || sv < 0.0 || su >= nvw - 1.0 || sv >= nvh - 1.0 {
                continue;
            }
            let mu = (su * 0.5).min(mw as f32 - 1.001).max(0.0);
            let mv = (sv * 0.5).min(mh as f32 - 1.001).max(0.0);
            let x0 = mu.floor() as usize;
            let y0 = mv.floor() as usize;
            let fx = mu - x0 as f32;
            let fy = mv - y0 as f32;
            let at = |px: usize, py: usize, channel: usize| {
                mip[(py * mw + px) * 3 + channel] as f32
            };
            let mut colour = [0u8; 3];
            for channel in 0..3 {
                let top = at(x0, y0, channel) * (1.0 - fx) + at(x0 + 1, y0, channel) * fx;
                let bottom =
                    at(x0, y0 + 1, channel) * (1.0 - fx) + at(x0 + 1, y0 + 1, channel) * fx;
                colour[channel] =
                    (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
            }
            let target = at_pixel * 4;
            rgba[target..target + 3].copy_from_slice(&colour);
            rgba[target + 3] = 255;
        }
    }
    // The observed face does not stop at its boundary: the unobserved pixels
    // are the same field continued. Solve Laplace on a coarse grid with the
    // observed colours fixed (Dirichlet) and the proxy's own tone as the
    // interior prior, then lift it back. No borrowed page, no block.
    const COARSE: usize = 4;
    let cw = (width / COARSE).max(1);
    let ch = (height / COARSE).max(1);
    let mut grid = vec![[0.0f32; 3]; cw * ch];
    let mut observed_sum = vec![[0.0f32; 3]; cw * ch];
    let mut proxy_sum = vec![[0.0f32; 3]; cw * ch];
    let mut observed_count = vec![0u32; cw * ch];
    let mut proxy_count = vec![0u32; cw * ch];
    let mut fixed = vec![false; cw * ch];
    for y in 0..height {
        let cy = (y / COARSE).min(ch - 1);
        for x in 0..width {
            let cx = (x / COARSE).min(cw - 1);
            let cell = cy * cw + cx;
            let at = (y * width + x) * 4;
            if fused_depth[y * width + x].is_finite() {
                for channel in 0..3 {
                    observed_sum[cell][channel] += rgba[at + channel] as f32;
                }
                observed_count[cell] += 1;
            } else {
                for channel in 0..3 {
                    proxy_sum[cell][channel] += rgba[at + channel] as f32;
                }
                proxy_count[cell] += 1;
            }
        }
    }
    for cell in 0..cw * ch {
        if observed_count[cell] > 0 {
            fixed[cell] = true;
            for channel in 0..3 {
                grid[cell][channel] =
                    observed_sum[cell][channel] / observed_count[cell] as f32;
            }
        } else if proxy_count[cell] > 0 {
            for channel in 0..3 {
                grid[cell][channel] = proxy_sum[cell][channel] / proxy_count[cell] as f32;
            }
        }
    }
    for _ in 0..32 {
        let previous = grid.clone();
        for y in 0..ch {
            for x in 0..cw {
                let cell = y * cw + x;
                if fixed[cell] {
                    continue;
                }
                let mut sum = [0.0f32; 3];
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let nx = (x as i32 + dx).clamp(0, cw as i32 - 1) as usize;
                    let ny = (y as i32 + dy).clamp(0, ch as i32 - 1) as usize;
                    let neighbour = previous[ny * cw + nx];
                    for channel in 0..3 {
                        sum[channel] += neighbour[channel];
                    }
                }
                for channel in 0..3 {
                    grid[cell][channel] = sum[channel] / 4.0;
                }
            }
        }
    }
    for y in 0..height {
        for x in 0..width {
            if fused_depth[y * width + x].is_finite() {
                continue;
            }
            let fx = (x as f32 + 0.5) / COARSE as f32 - 0.5;
            let fy = (y as f32 + 0.5) / COARSE as f32 - 0.5;
            let x0 = fx.floor().clamp(0.0, cw as f32 - 1.0) as usize;
            let y0 = fy.floor().clamp(0.0, ch as f32 - 1.0) as usize;
            let x1 = (x0 + 1).min(cw - 1);
            let y1 = (y0 + 1).min(ch - 1);
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
            let ty = (fy - y0 as f32).clamp(0.0, 1.0);
            let a = grid[y0 * cw + x0];
            let b = grid[y0 * cw + x1];
            let c = grid[y1 * cw + x0];
            let d = grid[y1 * cw + x1];
            let target = (y * width + x) * 4;
            for channel in 0..3 {
                let top = a[channel] * (1.0 - tx) + b[channel] * tx;
                let bottom = c[channel] * (1.0 - tx) + d[channel] * tx;
                rgba[target + channel] =
                    (top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8;
            }
            rgba[target + 3] = 255;
        }
    }
    if debug {
        let filled = zbuf.iter().filter(|value| value.is_finite()).count();
        let fused = fused_depth.iter().filter(|value| value.is_finite()).count();
        eprintln!(
            "warp: fused {} surfels, filled {:.3}, support {:.3}",
            surfels.len(),
            filled as f32 / (width * height).max(1) as f32,
            fused as f32 / (width * height).max(1) as f32
        );
    }
}


/// Bilinear depth at a view pixel; where the measurement is invalid, the field
/// fills from its own neighbourhood (median of the nearest valid samples). A
/// depth map is a field section, so its holes are the field's continuity, not
/// an absence to be splatted over.
fn sample_depth_field(view: &ObservedView, dx: f32, dy: f32) -> Option<f32> {
    let (dw, dh) = (view.depth_width, view.depth_height);
    if dw < 3 || dh < 3 {
        return None;
    }
    let dx = dx.clamp(0.0, dw as f32 - 1.001);
    let dy = dy.clamp(0.0, dh as f32 - 1.001);
    let x0 = dx.floor() as usize;
    let y0 = dy.floor() as usize;
    let fx = dx - x0 as f32;
    let fy = dy - y0 as f32;
    let at = |px: usize, py: usize| view.depth[py * dw + px];
    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let bot = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    let d = top * (1.0 - fy) + bot * fy;
    if d.is_finite() && d > 0.05 && d < 1000.0 {
        return Some(d);
    }
    let cx = dx.round() as i64;
    let cy = dy.round() as i64;
    let mut vals = [0.0f32; 25];
    let mut count = 0usize;
    for oy in -2i64..=2 {
        for ox in -2i64..=2 {
            let px = cx + ox;
            let py = cy + oy;
            if px < 0 || py < 0 || px >= dw as i64 || py >= dh as i64 {
                continue;
            }
            let v = at(px as usize, py as usize);
            if v.is_finite() && v > 0.05 && v < 1000.0 {
                vals[count] = v;
                count += 1;
            }
        }
    }
    if count == 0 {
        return None;
    }
    let slice = &mut vals[..count];
    slice.sort_by(f32::total_cmp);
    Some(slice[count / 2])
}

/// Field-surface appearance: the density march gave one surface crossing per
/// ray; the observed views give its radiance. Each crossing point is projected
/// into the nearest views and the footage is sampled where that view's own
/// measured depth agrees with the projected range (a visibility claim, not a
/// search). Radiance is weighted by that agreement. Nothing is splatted: the
/// surface is the field's, the light is the footage's, and every output pixel
/// that met the field gets one continuous sample.
#[allow(clippy::too_many_arguments)]
pub(crate) fn project_field_observed(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    hits: &[f32],
    right: [f32; 3],
    up: [f32; 3],
    forward: [f32; 3],
    camera: &rheo_dzog_render::room::RoomCamera,
    views: &[ObservedView],
    config: &RunConfig,
) -> f32 {
    if width < 2 || height < 2 || rgba.len() < width * height * 4 || hits.len() != width * height {
        return 0.0;
    }
    let field = &config.field;
    let debug = config.diagnostic.warp_debug == Some(true);
    // Witness slack: the depth-agreement tolerance is a measurement (0.12 m +
    // 4%), not a law. Widening it trades a looser visibility claim for radiance
    // where the fused surface is a voxel or two off the view's own depth.
    let witness_slack: f32 = field.witness_slack.unwrap_or(1.0_f32).clamp(0.25, 16.0);
    // Synthesis mode: even pixels the single-view inverse path filled also
    // gather every depth-warped view that vouches, so the result is a blend
    // rather than one witness's warp.
    let synth = config.legacy.field_synth == Some(true);
    // Provenance view: tint every pixel by how its radiance was earned -
    // observed (a view's depth vouches for the surface point: inverse-warp
    // landing or a depth-agreeing fallback sample), inferred (radiance
    // borrowed by warp where depth disagrees), hypothesised (the field
    // alone, no view vouches). Rendered from the same counts the appearance
    // law already computes; no second pass over the scene.
    let prov_view = field.provenance_view == Some(true);
    let mut prov_map: Vec<u8> = if prov_view { vec![0u8; width * height] } else { Vec::new() };
    // Excitation view: cross-view temporal variance at the surface point.
    // Luminance variance = flicker (animated texture); chromaticity variance
    // = a different surface stood there in another view (a moving entity).
    let excite = field.excitation_view == Some(true);
    let mut exc_map: Vec<[f32; 2]> = if excite { vec![[0.0f32; 2]; width * height] } else { Vec::new() };
    let mut exc_sec: Vec<[f32; 3]> = if excite { vec![[0.0f32; 3]; width * height] } else { Vec::new() };
    let exc_owner: Option<usize> = if excite {
        views.iter().position(|v| !v.excitation.is_empty())
    } else {
        None
    };
    if excite && debug {
        eprintln!(
            "excitation: owner {:?} views {} exc lens {:?}",
            exc_owner,
            views.len(),
            views.iter().map(|v| v.excitation.len()).collect::<Vec<_>>()
        );
    }
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f32; 3]| {
        let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
        [a[0] / n, a[1] / n, a[2] / n]
    };
    // One frame per observed view that carries a measured depth field.
    struct ViewFrame {
        index: usize,
        forward: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        focal: f32,
        cx: f32,
        cy: f32,
        roll_sin: f32,
        roll_cos: f32,
        distance: f32,
    }
    // Holdout instrument: exclude one named view from witnessing (its depth
    // and radiance cannot be borrowed), so a pose it took becomes a true
    // held-out test without rebuilding the bundle.
    let exclude_view: Vec<String> = field.exclude_view.clone().unwrap_or_default();
    let mut frames: Vec<ViewFrame> = views
        .iter()
        .enumerate()
        .filter(|(_, view)| {
            !exclude_view.iter().any(|x| x == &view.name)
                && view.depth_width > 0
                && view.depth_height > 0
                && view.depth.len() == view.depth_width * view.depth_height
        })
        .map(|(index, view)| {
            let forward_v = [
                view.yaw.sin() * view.pitch.cos(),
                view.pitch.sin(),
                view.yaw.cos() * view.pitch.cos(),
            ];
            let right_v = unit(cross([0.0, 1.0, 0.0], forward_v));
            let up_v = cross(right_v, forward_v);
            let d = [
                view.position[0] - camera.position[0],
                view.position[1] - camera.position[1],
                view.position[2] - camera.position[2],
            ];
            let (roll_sin, roll_cos) = view.roll.sin_cos();
            ViewFrame {
                index,
                forward: forward_v,
                right: right_v,
                up: up_v,
                focal: (view.height as f32 * 0.5)
                    / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6),
                cx: view.width as f32 * 0.5,
                cy: view.height as f32 * 0.5,
                roll_sin,
                roll_cos,
                distance: dot(d, d),
            }
        })
        .collect();
    // The nearest views are the same surface seen recently; a distant view is
    // a different face, not a second opinion.
    frames.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let keep: usize = field.field_views.unwrap_or(3).clamp(1, 6);
    frames.truncate(keep);
    if frames.is_empty() {
        return 0.0;
    }
    if debug {
        let view = &views[frames[0].index];
        let mut vals: Vec<f32> = view.depth.iter().copied().filter(|d| d.is_finite()).collect();
        vals.sort_by(f32::total_cmp);
        let at = |q: f32| vals.get(((vals.len().saturating_sub(1)) as f32 * q) as usize).copied().unwrap_or(0.0);
        eprintln!(
            "field appearance: view {} depth n {} p10 {:.2} p50 {:.2} p90 {:.2} in0.2-80 {:.3}, hit t p50 {:.2}",
            view.name,
            vals.len(),
            at(0.1),
            at(0.5),
            at(0.9),
            vals.iter().filter(|d| **d > 0.2 && **d < 80.0).count() as f32 / vals.len().max(1) as f32,
            {
                let mut h: Vec<f32> = hits.iter().copied().filter(|t| t.is_finite()).collect();
                h.sort_by(f32::total_cmp);
                h.get(h.len() / 2).copied().unwrap_or(f32::NAN)
            },
        );
    }
    let tan_half = (0.5 * camera.fov_deg.to_radians()).tan();
    let aspect = width as f32 / height as f32;
    // Measured appearance gauge: the observed depth field carries its own
    // unit (a monocular metric prior), the pose/density world carries the
    // bundle's. The relation is one scalar per world — read from the field
    // itself as the median ratio of the depth the nearest view claims for a
    // surface to the range at which the density crossing put it. Not a
    // constant, and not a per-game guess: the footage measures it.
    // One gauge per world: the depth field's unit against the pose world's.
    // It is a property of the capture, so it is measured once (from the first
    // frame with enough crossings) and then reused; a per-frame estimate
    // drifts with the nearest view and ghosts the radiance.
    static WORLD_GAUGE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    let mut ratios: Vec<f32> = Vec::new();
    let mut gauge = field
        .field_gauge
        .or_else(|| WORLD_GAUGE.get().copied())
        .unwrap_or(0.0);
    for frame in frames.iter() {
        if gauge > 0.0 || ratios.len() > 4000 {
            break;
        }
        let view = &views[frame.index];
        let (dw, dh) = (view.depth_width, view.depth_height);
        for y in (0..height).step_by(3) {
            let gy = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * tan_half;
            for x in (0..width).step_by(3) {
                let t = hits[y * width + x];
                if !(t.is_finite() && t > 0.0 && t < 65000.0) {
                    continue;
                }
                let gx = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0) * tan_half * aspect;
                let dir = unit([
                    forward[0] + gx * right[0] + gy * up[0],
                    forward[1] + gx * right[1] + gy * up[1],
                    forward[2] + gx * right[2] + gy * up[2],
                ]);
                let point = [
                    camera.position[0] + dir[0] * t,
                    camera.position[1] + dir[1] * t,
                    camera.position[2] + dir[2] * t,
                ];
                let off = [
                    point[0] - view.position[0],
                    point[1] - view.position[1],
                    point[2] - view.position[2],
                ];
                let zc = dot(off, frame.forward);
                if zc <= 0.1 {
                    continue;
                }
                let su = frame.cx + frame.focal * dot(off, frame.right) / zc;
                let sv = frame.cy - frame.focal * dot(off, frame.up) / zc;
                if su < 1.0 || sv < 1.0 || su >= view.width as f32 - 2.0 || sv >= view.height as f32 - 2.0
                {
                    continue;
                }
                let dx = (su / view.width as f32 * dw as f32 - 0.5).clamp(0.0, dw as f32 - 1.001);
                let dy = (sv / view.height as f32 * dh as f32 - 0.5).clamp(0.0, dh as f32 - 1.001);
                if let Some(d) = sample_depth_field(view, dx, dy) {
                    ratios.push(d / zc);
                }
            }
        }
    }
    if gauge <= 0.0 && ratios.len() > 4000 {
        // The clean surface is a *mode*, not a median. An occluder only ever
        // lies nearer than the crossing, so it skews the distribution but does
        // not move its peak; log-distance bins keep the mode scale-free.
        const LOW: f32 = 0.15;
        const HIGH: f32 = 6.0;
        const BINS: usize = 96;
        let at = |index: usize| LOW * (HIGH / LOW).powf(index as f32 / (BINS - 1) as f32);
        let mut bins = [0usize; BINS];
        for &ratio in &ratios {
            if ratio > LOW && ratio < HIGH {
                let t = (ratio / LOW).ln() / (HIGH / LOW).ln();
                bins[((t * (BINS - 1) as f32) as usize).min(BINS - 1)] += 1;
            }
        }
        let mut peak = 1usize;
        let mut best = 0usize;
        for index in 1..BINS - 1 {
            let count = bins[index - 1] + 2 * bins[index] + bins[index + 1];
            if count > best {
                best = count;
                peak = index;
            }
        }
        // Refine inside the peak's neighbourhood with the mean of its ratios.
        let (lo, hi) = (at(peak.saturating_sub(1)), at((peak + 1).min(BINS - 1)));
        let mut sum = 0.0f32;
        let mut count = 0usize;
        for &ratio in &ratios {
            if ratio >= lo && ratio <= hi {
                sum += ratio;
                count += 1;
            }
        }
        let ratio = if count > 0 { sum / count as f32 } else { at(peak) };
        gauge = (1.0 / ratio).clamp(0.2, 8.0);
        let _ = WORLD_GAUGE.set(gauge);
        if debug {
            eprintln!(
                "field gauge: mode bin {peak} ratio {ratio:.3} from {count} of {} samples -> gauge {gauge:.3}",
                ratios.len()
            );
        }
    }
    if gauge <= 0.0 {
        gauge = 1.0;
    }
    let inverse_views = field.field_noinverse != Some(true);
    // Only the nearest view inverse-warps by default: a second view landing
    // closer along the ray with a wrong depth steals the pixel (measured on
    // the native bundle: 21 cm holdout 22.9 -> 18.7, true 2 cm 6.7 -> 3.5
    // with take=1; the 96-view product is neutral, 23.0 -> 23.9). When the
    // nearest view does not land, the depth-vouched fallback still gathers
    // the other views, so coverage is preserved.
    let inverse_take: usize = field.inverse_views.unwrap_or(1).clamp(0, 6);
    let mut filled = 0usize;
    let mut inverse_filled = 0usize;
    let mut finite_hits = 0usize;
    let mut miss_filled = 0usize;
    let mut edge_hits = 0usize;
    let mut corroborated_hits = 0usize;
    let mut identity_hits = 0usize;
    let mut pixels_covered = 0usize;
    let mut pixels_fallback = 0usize;
    let mut warp_fallback = 0usize;
    let mut scan_reseeds = 0usize;
    let mut in_bounds = 0usize;
    let mut depth_ok = 0usize;
    let mut err_sum = 0.0f32;
    let mut err_n = 0usize;
    let skip_depth = field.field_nodepth == Some(true);
    let no_miss = field.field_nomiss == Some(true);
    let scan_on = field.scan_seed == Some(true);
    let guard_on = field.edge_guard == Some(true);
    let corroborate = field.corroborate == Some(true);
    let fade = field.fade == Some(true);
    let pixel_debug = field.pixel_debug == Some(true);
    let no_warp_fallback = field.no_warp_fallback == Some(true);
    for y in 0..height {
        let gy = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * tan_half;
        let row = y * width;
        for x in 0..width {
            let mut t = hits[row + x];
            let gx = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0) * tan_half * aspect;
            let dir = unit([
                forward[0] + gx * right[0] + gy * up[0],
                forward[1] + gx * right[1] + gy * up[1],
                forward[2] + gx * right[2] + gy * up[2],
            ]);
            // 65504 is Rgba16Float's max normal and the march's miss marker.
            // A miss is a threshold shadow, not empty space: search the
            // nearest view's depth field along this ray for its first
            // crossing (residual sign change), then let the inverse warp seed
            // from it. Gated by RHEO_FIELD_NOMISS for the A/B control.
            if !(t.is_finite() && t > 0.0 && t < 65000.0) {
                if no_miss || frames.is_empty() {
                    continue;
                }
                let frame = &frames[0];
                let view = &views[frame.index];
                let (dw, dh) = (view.depth_width, view.depth_height);
                let residual = |tt: f32| -> Option<f32> {
                    let point = [
                        camera.position[0] + dir[0] * tt,
                        camera.position[1] + dir[1] * tt,
                        camera.position[2] + dir[2] * tt,
                    ];
                    let off = [
                        point[0] - view.position[0],
                        point[1] - view.position[1],
                        point[2] - view.position[2],
                    ];
                    let zc = dot(off, frame.forward);
                    if zc <= 0.05 {
                        return None;
                    }
                    let su = frame.cx + frame.focal * dot(off, frame.right) / zc;
                    let sv = frame.cy - frame.focal * dot(off, frame.up) / zc;
                    if su < 1.0
                        || sv < 1.0
                        || su >= view.width as f32 - 2.0
                        || sv >= view.height as f32 - 2.0
                    {
                        return None;
                    }
                    let dx = (su / view.width as f32 * dw as f32 - 0.5)
                        .clamp(0.0, dw as f32 - 1.001);
                    let dy = (sv / view.height as f32 * dh as f32 - 0.5)
                        .clamp(0.0, dh as f32 - 1.001);
                    let d = sample_depth_field(view, dx, dy)?;
                    let world = d * gauge;
                    let px = (su - frame.cx) / frame.focal;
                    let py = -(sv - frame.cy) / frame.focal;
                    let q = [
                        view.position[0]
                            + world
                                * (frame.right[0] * px + frame.up[0] * py + frame.forward[0]),
                        view.position[1]
                            + world
                                * (frame.right[1] * px + frame.up[1] * py + frame.forward[1]),
                        view.position[2]
                            + world
                                * (frame.right[2] * px + frame.up[2] * py + frame.forward[2]),
                    ];
                    Some(
                        dot(
                            [
                                q[0] - camera.position[0],
                                q[1] - camera.position[1],
                                q[2] - camera.position[2],
                            ],
                            dir,
                        ) - tt,
                    )
                };
                let mut found_t: Option<f32> = None;
                let mut prev: Option<(f32, f32)> = None;
                let mut tt = 0.4f32;
                for _ in 0..56 {
                    match residual(tt) {
                        Some(f) => {
                            if let Some((pt, pf)) = prev {
                                if pf > 0.0 && f <= 0.0 {
                                    let (mut lo, mut hi) = (pt, tt);
                                    for _ in 0..8 {
                                        let mid = 0.5 * (lo + hi);
                                        match residual(mid) {
                                            Some(mf) if mf > 0.0 => lo = mid,
                                            Some(_) => hi = mid,
                                            None => break,
                                        }
                                    }
                                    found_t = Some(0.5 * (lo + hi));
                                    break;
                                }
                            }
                            prev = Some((tt, f));
                        }
                        None => prev = None,
                    }
                    tt *= 1.14;
                    if tt > 400.0 {
                        break;
                    }
                }
                match found_t {
                    Some(ft) => {
                        t = ft;
                        miss_filled += 1;
                    }
                    None => continue,
                }
            }
            finite_hits += 1;
            let point = [
                camera.position[0] + dir[0] * t,
                camera.position[1] + dir[1] * t,
                camera.position[2] + dir[2] * t,
            ];
            if excite {
                let oi = frames
                    .first()
                    .map(|f| f.index)
                    .filter(|&i| !views[i].excitation.is_empty())
                    .or(exc_owner);
                if let Some(oi) = oi {
                    if let Some(of) = frames.iter().find(|f| f.index == oi) {
                        let ov = &views[oi];
                        let off = [
                            point[0] - ov.position[0],
                            point[1] - ov.position[1],
                            point[2] - ov.position[2],
                        ];
                        let zc = dot(off, of.forward);
                        if zc > 0.05 {
                            let su = of.cx + of.focal * dot(off, of.right) / zc;
                            let sv = of.cy - of.focal * dot(off, of.up) / zc;
                            if su >= 0.0 && sv >= 0.0 && su < ov.width as f32 && sv < ov.height as f32 {
                                let eu = su * ov.excitation_width as f32 / ov.width as f32 - 0.5;
                                let ev = sv * ov.excitation_height as f32 / ov.height as f32 - 0.5;
                                let x0 = eu.floor().max(0.0) as usize;
                                let y0 = ev.floor().max(0.0) as usize;
                                let fx2 = (eu - x0 as f32).clamp(0.0, 1.0);
                                let fy2 = (ev - y0 as f32).clamp(0.0, 1.0);
                                let ew = ov.excitation_width;
                                let eh = ov.excitation_height;
                                let at = |px: usize, py: usize, ch: usize| {
                                    ov.excitation[(py.min(eh - 1) * ew + px.min(ew - 1)) * 3 + ch] as f32
                                };
                                for ch in 0..3 {
                                    let top = at(x0, y0, ch) * (1.0 - fx2) + at(x0 + 1, y0, ch) * fx2;
                                    let bot = at(x0, y0 + 1, ch) * (1.0 - fx2) + at(x0 + 1, y0 + 1, ch) * fx2;
                                    exc_sec[row + x][ch] = (top * (1.0 - fy2) + bot * fy2) / 255.0;
                                }
                            }
                        }
                    }
                }
            }
            let mut weight_sum = 0.0f32;
            let mut agree = 0u32;
            let mut acc = [0.0f32; 3];
            // (A) Inverse warp on the observed depth fields. A depth map is a
            // field section, so solving the output ray against it (fixed
            // point) is a projection of the surface, not a splat of points: no
            // gap, no dot, and no grazing-angle voxel aliasing. The nearest
            // converged surface wins outright (visibility, no blending).
            let mut nearest_t = f32::INFINITY;
            for frame in frames.iter().take(if inverse_views { inverse_take } else { 0 }) {
                let view = &views[frame.index];
                let (dw, dh) = (view.depth_width, view.depth_height);
                // First crossing of this view's depth field along the ray
                // (the miss-search scan, generalized to any seed purpose):
                // used to reseed edge-suspect landings on the foreground side.
                let first_crossing = |frame: &ViewFrame, view: &ObservedView| -> Option<f32> {
                    let (dw, dh) = (view.depth_width, view.depth_height);
                    let residual = |tt: f32| -> Option<f32> {
                        let point = [
                            camera.position[0] + dir[0] * tt,
                            camera.position[1] + dir[1] * tt,
                            camera.position[2] + dir[2] * tt,
                        ];
                        let off = [
                            point[0] - view.position[0],
                            point[1] - view.position[1],
                            point[2] - view.position[2],
                        ];
                        let zc = dot(off, frame.forward);
                        if zc <= 0.05 {
                            return None;
                        }
                        let su = frame.cx + frame.focal * dot(off, frame.right) / zc;
                        let sv = frame.cy - frame.focal * dot(off, frame.up) / zc;
                        if su < 1.0
                            || sv < 1.0
                            || su >= view.width as f32 - 2.0
                            || sv >= view.height as f32 - 2.0
                        {
                            return None;
                        }
                        let dx = (su / view.width as f32 * dw as f32 - 0.5)
                            .clamp(0.0, dw as f32 - 1.001);
                        let dy = (sv / view.height as f32 * dh as f32 - 0.5)
                            .clamp(0.0, dh as f32 - 1.001);
                        let d = sample_depth_field(view, dx, dy)?;
                        let world = d * gauge;
                        let px = (su - frame.cx) / frame.focal;
                        let py = -(sv - frame.cy) / frame.focal;
                        let q = [
                            view.position[0]
                                + world * (frame.right[0] * px + frame.up[0] * py + frame.forward[0]),
                            view.position[1]
                                + world * (frame.right[1] * px + frame.up[1] * py + frame.forward[1]),
                            view.position[2]
                                + world * (frame.right[2] * px + frame.up[2] * py + frame.forward[2]),
                        ];
                        Some(
                            dot(
                                [
                                    q[0] - camera.position[0],
                                    q[1] - camera.position[1],
                                    q[2] - camera.position[2],
                                ],
                                dir,
                            ) - tt,
                        )
                    };
                    let mut found_t: Option<f32> = None;
                    let mut prev: Option<(f32, f32)> = None;
                    let mut tt = 0.4f32;
                    for _ in 0..56 {
                        match residual(tt) {
                            Some(f) => {
                                if let Some((pt, pf)) = prev {
                                    if pf > 0.0 && f <= 0.0 {
                                        let (mut lo, mut hi) = (pt, tt);
                                        for _ in 0..8 {
                                            let mid = 0.5 * (lo + hi);
                                            match residual(mid) {
                                                Some(mf) if mf > 0.0 => lo = mid,
                                                Some(_) => hi = mid,
                                                None => break,
                                            }
                                        }
                                        found_t = Some(0.5 * (lo + hi));
                                        break;
                                    }
                                }
                                prev = Some((tt, f));
                            }
                            None => prev = None,
                        }
                        tt *= 1.14;
                        if tt > 400.0 {
                            break;
                        }
                    }
                    found_t
                };
                let run_fixed = |seed: f32| -> Option<(f32, f32, f32)> {
                let mut trace = seed;
                let mut landed: Option<(f32, f32, f32)> = None;
                for _ in 0..4 {
                    let p = [
                        camera.position[0] + dir[0] * trace,
                        camera.position[1] + dir[1] * trace,
                        camera.position[2] + dir[2] * trace,
                    ];
                    let off = [
                        p[0] - view.position[0],
                        p[1] - view.position[1],
                        p[2] - view.position[2],
                    ];
                    let zc = dot(off, frame.forward);
                    if zc <= 0.05 {
                        break;
                    }
                    let su = frame.cx + frame.focal * dot(off, frame.right) / zc;
                    let sv = frame.cy - frame.focal * dot(off, frame.up) / zc;
                    if su < 1.0
                        || sv < 1.0
                        || su >= view.width as f32 - 2.0
                        || sv >= view.height as f32 - 2.0
                    {
                        break;
                    }
                    let dx = (su / view.width as f32 * dw as f32 - 0.5).clamp(0.0, dw as f32 - 1.001);
                    let dy = (sv / view.height as f32 * dh as f32 - 0.5).clamp(0.0, dh as f32 - 1.001);
                    let Some(d) = sample_depth_field(view, dx, dy) else { break };
                    let world = d * gauge;
                    let px = (su - frame.cx) / frame.focal;
                    let py = -(sv - frame.cy) / frame.focal;
                    let q = [
                        view.position[0]
                            + world * (frame.right[0] * px + frame.up[0] * py + frame.forward[0]),
                        view.position[1]
                            + world * (frame.right[1] * px + frame.up[1] * py + frame.forward[1]),
                        view.position[2]
                            + world * (frame.right[2] * px + frame.up[2] * py + frame.forward[2]),
                    ];
                    let t_next = dot(
                        [q[0] - camera.position[0], q[1] - camera.position[1], q[2] - camera.position[2]],
                        dir,
                    );
                    if t_next <= 0.05 {
                        break;
                    }
                    let residual = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                    let miss = dot(residual, residual).sqrt();
                    if miss < 0.01 + 0.01 * world && (t_next - trace).abs() < 0.02 + 0.02 * world {
                        landed = Some((t_next, su, sv));
                        break;
                    }
                    trace = t_next;
                }
                landed
                };
                let witness_distance = {
                    let d = [
                        view.position[0] - camera.position[0],
                        view.position[1] - camera.position[1],
                        view.position[2] - camera.position[2],
                    ];
                    dot(d, d).sqrt()
                };
                // Registered pose: the witness IS the camera, so the ray-to-pixel
                // map is the identity. Sampling the view's own pixel directly is
                // exact; running a fixed point from a coarse density seed is not
                // (measured: observed-pose MAE 13.93 vs a blit of ~0).
                let landed = if witness_distance < 0.05 {
                    identity_hits += 1;
                    if pixel_debug {
                        static ONCE: std::sync::Once = std::sync::Once::new();
                        ONCE.call_once(|| {
                            let sx_scale = view.width as f32 / width as f32;
                            let fx = (x as f32 + 0.5) * sx_scale - 0.5;
                            eprintln!(
                                "pixel debug ({x},{y}) out {width}x{height}, view {}x{}: blit fx {fx:.3} x0 {} frac {:.3}; projection su {:.3} sv {:.3} (identity) -> u {:.3} v {:.3}",
                                view.width,
                                view.height,
                                fx.floor(),
                                fx - fx.floor(),
                                ((x as f32 + 0.5) / width as f32 * view.width as f32),
                                ((y as f32 + 0.5) / height as f32 * view.height as f32),
                                ((x as f32 + 0.5) / width as f32 * view.width as f32) - 0.5,
                                ((y as f32 + 0.5) / height as f32 * view.height as f32) - 0.5
                            );
                        });
                    }
                    let su = (x as f32 + 0.5) / width as f32 * view.width as f32;
                    let sv = (y as f32 + 0.5) / height as f32 * view.height as f32;
                    let dx = (su / view.width as f32 * dw as f32 - 0.5)
                        .clamp(0.0, dw as f32 - 1.001);
                    let dy = (sv / view.height as f32 * dh as f32 - 0.5)
                        .clamp(0.0, dh as f32 - 1.001);
                    match sample_depth_field(view, dx, dy) {
                        Some(d) => Some((d * gauge, su, sv)),
                        None => run_fixed(if t.is_finite() { t } else { frame.distance.sqrt() + 1.0 }),
                    }
                } else {
                    let seed = if t.is_finite() { t } else { frame.distance.sqrt() + 1.0 };
                    run_fixed(seed)
                };
                let Some((mut landed_t, mut su, mut sv)) = landed else { continue };
                if landed_t >= nearest_t {
                    continue;
                }
                // Edge-aware seeding: at a depth discontinuity the fixed
                // point can converge onto the wrong side of the edge (the
                // bench slat tearing). Raw depth neighbourhoods (not the
                // filled field) detect it. Response, in order: reseed from
                // the first depth-field crossing along this ray (scan-seed,
                // opt-in via RHEO_SCAN_SEED=1: measured neutral on the bench,
                // where the witness depth ramp itself is the limiter); only
                // if that fails does
                // the opt-in guard (RHEO_EDGE_GUARD=1) reject the view.
                {
                    if scan_on || guard_on {
                        let dx = (su / view.width as f32 * dw as f32 - 0.5)
                            .clamp(0.0, dw as f32 - 1.001);
                        let dy = (sv / view.height as f32 * dh as f32 - 0.5)
                            .clamp(0.0, dh as f32 - 1.001);
                        let cx = dx.round() as i64;
                        let cy = dy.round() as i64;
                        let raw_at = |px: i64, py: i64| -> Option<f32> {
                            if px < 0 || py < 0 || px >= dw as i64 || py >= dh as i64 {
                                return None;
                            }
                            let v = view.depth[py as usize * dw + px as usize];
                            (v.is_finite() && v > 0.05 && v < 1000.0).then_some(v)
                        };
                        let edge_suspect =
                            if let Some(centre) = raw_at(cx, cy) {
                                let mut lo = centre;
                                let mut hi = centre;
                                for (ox, oy) in [(-2, 0), (2, 0), (0, -2), (0, 2), (-2, -2), (2, 2), (-2, 2), (2, -2)] {
                                    if let Some(v) = raw_at(cx + ox, cy + oy) {
                                        lo = lo.min(v);
                                        hi = hi.max(v);
                                    }
                                }
                                (hi - lo) * gauge > 0.06 + 0.03 * (centre * gauge)
                            } else {
                                false
                            };
                        if edge_suspect {
                            edge_hits += 1;
                            let mut reseeded = false;
                            if scan_on {
                                if let Some(ts) = first_crossing(frame, view) {
                                    if (ts - landed_t).abs() > 1e-6 {
                                        if let Some((rt, rsu, rsv)) = run_fixed(ts) {
                                            landed_t = rt;
                                            su = rsu;
                                            sv = rsv;
                                            reseeded = true;
                                            scan_reseeds += 1;
                                        }
                                    }
                                }
                            }
                            if !reseeded && guard_on {
                                continue;
                            }
                        }
                    }
                }
                // Independent-witness corroboration (not a threshold/resolution
                // knob): the landed surface point must be supported by another
                // view at that same point. A witness that only one view can see
                // is the tell-tale of a discontinuity jump; the density face is
                // the safer face there. RHEO_NO_CORROBORATE=1 is the control.
                // A witness that IS the camera (registered pose) needs no
                // second opinion: it is the same ray. Corroboration there only
                // rejects the best sample (measured: observed-pose MAE 14.01 ->
                // 17.12 before this exemption).
                let witness_distance = {
                    let d = [
                        view.position[0] - camera.position[0],
                        view.position[1] - camera.position[1],
                        view.position[2] - camera.position[2],
                    ];
                    dot(d, d).sqrt()
                };
                if corroborate
                    && frames.len() > 1
                    && witness_distance > 0.05
                {
                    let point = [
                        camera.position[0] + dir[0] * landed_t,
                        camera.position[1] + dir[1] * landed_t,
                        camera.position[2] + dir[2] * landed_t,
                    ];
                    let mut corroborated = false;
                    for other in frames.iter().take(2) {
                        if other.index == frame.index {
                            continue;
                        }
                        let ov = &views[other.index];
                        let off = [
                            point[0] - ov.position[0],
                            point[1] - ov.position[1],
                            point[2] - ov.position[2],
                        ];
                        let zc = dot(off, other.forward);
                        if zc <= 0.1 {
                            continue;
                        }
                        let osu = other.cx + other.focal * dot(off, other.right) / zc;
                        let osv = other.cy - other.focal * dot(off, other.up) / zc;
                        if osu < 1.0
                            || osv < 1.0
                            || osu >= ov.width as f32 - 2.0
                            || osv >= ov.height as f32 - 2.0
                        {
                            continue;
                        }
                        let odx = (osu / ov.width as f32 * ov.depth_width as f32 - 0.5)
                            .clamp(0.0, ov.depth_width as f32 - 1.001);
                        let ody = (osv / ov.height as f32 * ov.depth_height as f32 - 0.5)
                            .clamp(0.0, ov.depth_height as f32 - 1.001);
                        if let Some(od) = sample_depth_field(ov, odx, ody) {
                            if (od * gauge - zc).abs() < witness_slack * (0.12 + 0.04 * zc) {
                                corroborated = true;
                                break;
                            }
                        }
                    }
                    if !corroborated {
                        corroborated_hits += 1;
                        continue;
                    }
                }
                // The nearest view that saw the surface owns the pixel; a
                // farther view cannot reveal a nearer face without parallax,
                // and blending two parallax faces is the ghost we removed.
                // The appearance images are baked unrolled: the player applies
                // the camera roll after the warp. Sampling at the rolled
                // coordinate applied the roll twice (measured: observed-pose
                // MAE 13.90 -> 10.35 with the sample-side roll removed).
                let (u, v) = (su, sv);
                // Pixel centres are at i+0.5 in the continuous coordinates;
                // bilinear samples at integer indices. Without the -0.5 the
                // sample lands half a pixel off (measured: observed-pose MAE
                // 13.94 vs the blit's 3.69).
                let u_raw = u;
                let u = (u - 0.5).clamp(0.0, view.width as f32 - 1.001);
                let v = (v - 0.5).clamp(0.0, view.height as f32 - 1.001);
                if pixel_debug
                    && (x == 0 || x == width - 1)
                    && y == height / 2
                {
                    static EDGE: [std::sync::Once; 2] = [std::sync::Once::new(), std::sync::Once::new()];
                    let slot = if x == 0 { 0 } else { 1 };
                    EDGE[slot].call_once(|| {
                        let x0 = u.floor() as usize;
                        let y0 = v.floor() as usize;
                        let at = |px: usize, py: usize, c: usize| view.rgba[(py * view.width + px) * 4 + c];
                        eprintln!(
                            "edge x={x}: su {u_raw:.3} -> u {u:.3} x0 {x0} fx {:.3} | source {}x{} bytes [{},{},{}] at ({x0},{y0})",
                            u - x0 as f32,
                            view.width, view.height, at(x0, y0, 0), at(x0, y0, 1), at(x0, y0, 2)
                        );
                    });
                }
                let x0 = u.floor() as usize;
                let y0 = v.floor() as usize;
                // Alpha 0 is the observer/actor mask: skip this view so an
                // unoccluded view supplies real world tiles instead of smear.
                if view.rgba[(y0 * view.width + x0) * 4 + 3] < 128 {
                    continue;
                }
                let fx = u - x0 as f32;
                let fy = v - y0 as f32;
                for channel in 0..3 {
                    let at = |px: usize, py: usize| view.rgba[(py * view.width + px) * 4 + channel] as f32;
                    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
                    let bot = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
                    acc[channel] = top * (1.0 - fy) + bot * fy;
                }
                // Boundary interpolation with a sub-voxel surface: fit the
                // local density surface (a plane through the hit and its four
                // neighbours), intersect the ray with it, then sample both
                // adjacent views at that refined point and blend by distance
                // *only* near the Voronoi boundary. The plane averages the
                // voxel quantisation, so the two projections agree and the
                // boundary stops popping without ghosting the cell interior.
                if fade && frames.len() > 1 && !synth {
                    let t_at = |xx: isize, yy: isize| -> Option<f32> {
                        if xx < 0 || yy < 0 || xx >= width as isize || yy >= height as isize {
                            return None;
                        }
                        let t = hits[yy as usize * width + xx as usize];
                        (t.is_finite() && t > 0.0 && t < 65000.0).then_some(t)
                    };
                    let p_of = |t: f32| {
                        [
                            camera.position[0] + dir[0] * t,
                            camera.position[1] + dir[1] * t,
                            camera.position[2] + dir[2] * t,
                        ]
                    };
                    let mut refined = point;
                    if let (Some(txm), Some(txp), Some(tym), Some(typ)) = (
                        t_at(x as isize - 1, y as isize),
                        t_at(x as isize + 1, y as isize),
                        t_at(x as isize, y as isize - 1),
                        t_at(x as isize, y as isize + 1),
                    ) {
                        let gx = [
                            p_of(txp)[0] - p_of(txm)[0],
                            p_of(txp)[1] - p_of(txm)[1],
                            p_of(txp)[2] - p_of(txm)[2],
                        ];
                        let gy = [
                            p_of(typ)[0] - p_of(tym)[0],
                            p_of(typ)[1] - p_of(tym)[1],
                            p_of(typ)[2] - p_of(tym)[2],
                        ];
                        // The local surface as a PGA plane (the join of the
                        // central-difference tangents), met with the ray.
                        // Algebraically the former cross/dot form; one law
                        // for planes in any dimension instead of hand-rolled
                        // vectors. Degenerate joins keep the voxel hit.
                        let raw_n = cross(gx, gy);
                        if let Some(plane) =
                            rheo_algebra::pga::Plane3::new(raw_n, -dot(raw_n, point))
                        {
                            let denom = dot(plane.normal, dir);
                            if denom.abs() > 0.15 {
                                let t2 = -(dot(plane.normal, camera.position)
                                    + plane.offset)
                                    / denom;
                                if t2 > 0.1 && t2 < 65000.0 {
                                    refined = p_of(t2);
                                }
                            }
                        }
                    }
                    let d0 = ((refined[0] - view.position[0]).powi(2)
                        + (refined[1] - view.position[1]).powi(2)
                        + (refined[2] - view.position[2]).powi(2))
                    .sqrt();
                    let other = &frames[1];
                    let ov = &views[other.index];
                    let d1 = ((refined[0] - ov.position[0]).powi(2)
                        + (refined[1] - ov.position[1]).powi(2)
                        + (refined[2] - ov.position[2]).powi(2))
                    .sqrt();
                    if (d0 - d1).abs() <= 0.30 * d0.max(d1) {
                        let mut blended = [0.0f32; 3];
                        let mut taps = 0.0f32;
                        for (fi, frame_ref) in frames.iter().take(2).enumerate() {
                            let v2 = &views[frame_ref.index];
                            let ox = [
                                refined[0] - v2.position[0],
                                refined[1] - v2.position[1],
                                refined[2] - v2.position[2],
                            ];
                            let z2 = dot(ox, frame_ref.forward);
                            if z2 <= 0.1 {
                                continue;
                            }
                            let su3 = frame_ref.cx + frame_ref.focal * dot(ox, frame_ref.right) / z2;
                            let sv3 = frame_ref.cy - frame_ref.focal * dot(ox, frame_ref.up) / z2;
                            if su3 < 1.0
                                || sv3 < 1.0
                                || su3 >= v2.width as f32 - 2.0
                                || sv3 >= v2.height as f32 - 2.0
                            {
                                continue;
                            }
                            let (ru, rv) = if v2.roll.abs() < 1.0e-6 {
                                (su3, sv3)
                            } else {
                                let (rs, rc) = v2.roll.sin_cos();
                                let rx = su3 - frame_ref.cx;
                                let ry = sv3 - frame_ref.cy;
                                (frame_ref.cx + rc * rx - rs * ry, frame_ref.cy + rs * rx + rc * ry)
                            };
                            let u3 = (ru - 0.5).clamp(0.0, v2.width as f32 - 1.001);
                            let v3 = (rv - 0.5).clamp(0.0, v2.height as f32 - 1.001);
                            let x3 = u3.floor() as usize;
                            let y3 = v3.floor() as usize;
                            let fx3 = u3 - x3 as f32;
                            let fy3 = v3 - y3 as f32;
                            let weight = if fi == 0 { d1 } else { d0 };
                            for c in 0..3 {
                                let at = |px: usize, py: usize| {
                                    v2.rgba[(py * v2.width + px) * 4 + c] as f32
                                };
                                let top = at(x3, y3) * (1.0 - fx3) + at(x3 + 1, y3) * fx3;
                                let bot = at(x3, y3 + 1) * (1.0 - fx3) + at(x3 + 1, y3 + 1) * fx3;
                                blended[c] += (top * (1.0 - fy3) + bot * fy3) * weight;
                            }
                            taps += weight;
                        }
                        if taps > 1.0e-6 {
                            for c in 0..3 {
                                acc[c] = blended[c] / taps;
                            }
                        }
                    }
                }
                weight_sum = 1.0;
                if synth {
                    // Synthesis owns the pixel: the inverse fill is only a
                    // candidate, not the answer.
                    weight_sum = 0.0;
                    acc = [0.0; 3];
                }
                inverse_filled += 1;
                agree += 1;
                nearest_t = landed_t;
            }
            // (B) Fallback: the density crossing, textured by the nearest
            // views where their depth vouches for it.
            let mut votes: Vec<(f32, [f32; 3])> = Vec::new();
            if weight_sum == 0.0 || synth || excite {
                pixels_fallback += 1;
            // Coverage-aware warp fallback: remember the nearest in-bounds
            // projection even when its depth disagrees. If no view vouches by
            // depth, that projection still carries the footage's radiance --
            // the field owns the geometry, the view lends the light. The
            // all-or-nothing RHEO_FIELD_NODEPTH switch is the old control.
            let mut guess: Option<(f32, usize, f32, f32)> = None;
            for frame in &frames {
                let view = &views[frame.index];
                let off = [
                    point[0] - view.position[0],
                    point[1] - view.position[1],
                    point[2] - view.position[2],
                ];
                let zc = dot(off, frame.forward);
                if zc <= 0.1 {
                    continue;
                }
                let su = frame.cx + frame.focal * dot(off, frame.right) / zc;
                let sv = frame.cy - frame.focal * dot(off, frame.up) / zc;
                if su < 1.0 || sv < 1.0 || su >= view.width as f32 - 2.0 || sv >= view.height as f32 - 2.0
                {
                    continue;
                }
                in_bounds += 1;
                // The view's measured depth vouches for the surface point.
                let (dw, dh) = (view.depth_width, view.depth_height);
                let dx = (su / view.width as f32 * dw as f32 - 0.5).clamp(0.0, dw as f32 - 1.001);
                let dy = (sv / view.height as f32 * dh as f32 - 0.5).clamp(0.0, dh as f32 - 1.001);
                let Some(d) = sample_depth_field(view, dx, dy) else { continue };
                // Same edge guard as the inverse warp: a straddled
                // discontinuity must not supply the pixel here either (the
                // unguarded fallback was measurably worse on the bench).
                if guard_on {
                    let cx = dx.round() as i64;
                    let cy = dy.round() as i64;
                    let raw_at = |px: i64, py: i64| -> Option<f32> {
                        if px < 0 || py < 0 || px >= dw as i64 || py >= dh as i64 {
                            return None;
                        }
                        let v = view.depth[py as usize * dw + px as usize];
                        (v.is_finite() && v > 0.05 && v < 1000.0).then_some(v)
                    };
                    if let Some(centre) = raw_at(cx, cy) {
                        let mut lo = centre;
                        let mut hi = centre;
                        for (ox, oy) in [(-2, 0), (2, 0), (0, -2), (0, 2), (-2, -2), (2, 2), (-2, 2), (2, -2)] {
                            if let Some(v) = raw_at(cx + ox, cy + oy) {
                                lo = lo.min(v);
                                hi = hi.max(v);
                            }
                        }
                        if (hi - lo) * gauge > 0.06 + 0.03 * (centre * gauge) {
                            continue;
                        }
                    }
                }
                let err = (d * gauge - zc).abs();
                if debug {
                    err_sum += err;
                    err_n += 1;
                    if err_n <= 4 {
                        eprintln!(
                            "field sample: view {} su {:.1} sv {:.1} zc {:.2} d {:.2} err {:.2} point {:?}",
                            view.name, su, sv, zc, d, err, point
                        );
                    }
                }
                // The projection is in bounds: keep the best (lowest range
                // error) candidate as the warp fallback, before the depth
                // gate can reject it.
                let (gu, gv) = if view.roll.abs() < 1.0e-6 {
                    (su, sv)
                } else {
                    let rx = su - frame.cx;
                    let ry = sv - frame.cy;
                    (
                        frame.cx + frame.roll_cos * rx - frame.roll_sin * ry,
                        frame.cy + frame.roll_sin * rx + frame.roll_cos * ry,
                    )
                };
                let gx0 = (gu - 0.5).clamp(0.0, view.width as f32 - 1.001).floor() as usize;
                let gy0 = (gv - 0.5).clamp(0.0, view.height as f32 - 1.001).floor() as usize;
                if view.rgba[(gy0 * view.width + gx0) * 4 + 3] >= 128
                    && guess.map_or(true, |(best, _, _, _)| err < best)
                {
                    guess = Some((err, frame.index, gu, gv));
                }
                if err > witness_slack * (0.12 + 0.03 * zc) && !skip_depth {
                    continue;
                }
                depth_ok += 1;
                agree += 1;
                // The source image is rolled; the camera basis is unrolled.
                let (u, v) = if view.roll.abs() < 1e-6 {
                    (su, sv)
                } else {
                    let rx = su - frame.cx;
                    let ry = sv - frame.cy;
                    (
                        frame.cx + frame.roll_cos * rx - frame.roll_sin * ry,
                        frame.cy + frame.roll_sin * rx + frame.roll_cos * ry,
                    )
                };
                // Pixel centres are at i+0.5 in the continuous coordinates;
                // bilinear samples at integer indices. Without the -0.5 the
                // sample lands half a pixel off (measured: observed-pose MAE
                // 13.94 vs the blit's 3.69).
                let u = (u - 0.5).clamp(0.0, view.width as f32 - 1.001);
                let v = (v - 0.5).clamp(0.0, view.height as f32 - 1.001);
                let x0 = u.floor() as usize;
                let y0 = v.floor() as usize;
                if view.rgba[(y0 * view.width + x0) * 4 + 3] < 128 {
                    continue;
                }
                let fx = u - x0 as f32;
                let fy = v - y0 as f32;
                let weight = 1.0 / ((0.02 + err * err * 4.0) * (0.25 + frame.distance));
                let mut cand = [0.0f32; 3];
                for channel in 0..3 {
                    let at = |px: usize, py: usize| view.rgba[(py * view.width + px) * 4 + channel] as f32;
                    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
                    let bot = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
                    cand[channel] = top * (1.0 - fy) + bot * fy;
                    acc[channel] += cand[channel] * weight;
                }
                if synth || excite {
                    // Consistency vote: keep the candidate's own projected
                    // range, so the vote can prefer agreement in depth, not
                    // just colour.
                    votes.push((zc, cand));
                }
                weight_sum += weight;
            }
            if weight_sum == 0.0
                && !no_warp_fallback
                && let Some((_, index, gu, gv)) = guess
            {
                let view = &views[index];
                let u = (gu - 0.5).clamp(0.0, view.width as f32 - 1.001);
                let v = (gv - 0.5).clamp(0.0, view.height as f32 - 1.001);
                let x0 = u.floor() as usize;
                let y0 = v.floor() as usize;
                let fx = u - x0 as f32;
                let fy = v - y0 as f32;
                for channel in 0..3 {
                    let at = |px: usize, py: usize| {
                        view.rgba[(py * view.width + px) * 4 + channel] as f32
                    };
                    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
                    let bot = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
                    acc[channel] += top * (1.0 - fy) + bot * fy;
                }
                weight_sum = 1.0;
                warp_fallback += 1;
            }
            if synth && !votes.is_empty() {
                // Median vote by the candidates' own projected ranges: the
                // face most views agree on wins, a lone misregistered view
                // cannot ghost the pixel. This is composition, not averaging.
                votes.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (_, colour) = votes[votes.len() / 2];
                acc = colour;
                weight_sum = 1.0;
            }
            if excite && votes.len() >= 2 {
                let n = votes.len() as f32;
                let mut mean = [0.0f32; 3];
                for (_, c) in &votes { for ch in 0..3 { mean[ch] += c[ch]; } }
                for ch in 0..3 { mean[ch] /= n; }
                let lum_mean = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
                let sum_mean = mean[0] + mean[1] + mean[2] + 1.0e-6;
                let mut var_lum = 0.0f32;
                let mut var_chr = 0.0f32;
                for (_, c) in &votes {
                    let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                    var_lum += (lum - lum_mean) * (lum - lum_mean);
                    let sum = c[0] + c[1] + c[2] + 1.0e-6;
                    for ch in 0..3 {
                        let d = c[ch] / sum - mean[ch] / sum_mean;
                        var_chr += d * d;
                    }
                }
                exc_map[row + x] = [(var_lum / n).sqrt(), (var_chr / n).sqrt()];
            }
            }
            if weight_sum > 0.0 {
                pixels_covered += 1;
                if prov_view {
                    prov_map[row + x] = if agree >= 1 { 2 } else { 1 };
                }
                let target = (row + x) * 4;
                for channel in 0..3 {
                    rgba[target + channel] =
                        (acc[channel] / weight_sum).round().clamp(0.0, 255.0) as u8;
                }
                rgba[target + 3] = 255;
                if pixel_debug
                    && (x == 0 || x == width - 1)
                    && y == height / 2
                {
                    static OUT: [std::sync::Once; 2] = [std::sync::Once::new(), std::sync::Once::new()];
                    let slot = if x == 0 { 0 } else { 1 };
                    OUT[slot].call_once(|| {
                        eprintln!(
                            "edge x={x}: written [{},{},{}]",
                            rgba[target], rgba[target + 1], rgba[target + 2]
                        );
                    });
                }
                filled += 1;
            }
        }
    }
    if prov_view {
        for k in 0..width * height {
            let i = k * 4;
            let lum = 0.2126 * rgba[i] as f32 + 0.7152 * rgba[i + 1] as f32 + 0.0722 * rgba[i + 2] as f32;
            let tint = match prov_map[k] {
                2 => [0.25f32, 1.0, 0.45],
                1 => [1.0, 0.85, 0.15],
                _ => [1.0, 0.32, 0.28],
            };
            rgba[i] = (lum * tint[0]).round().clamp(0.0, 255.0) as u8;
            rgba[i + 1] = (lum * tint[1]).round().clamp(0.0, 255.0) as u8;
            rgba[i + 2] = (lum * tint[2]).round().clamp(0.0, 255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    if excite && !exc_map.is_empty() {
        // Scale-invariant thresholds: the p90 of each score over this frame.
        let mut lums: Vec<f32> = exc_map.iter().map(|v| v[0]).collect();
        let mut chrs: Vec<f32> = exc_map.iter().map(|v| v[1]).collect();
        lums.sort_by(f32::total_cmp);
        chrs.sort_by(f32::total_cmp);
        let at = |v: &[f32], q: f32| v.get(((v.len() - 1) as f32 * q) as usize).copied().unwrap_or(0.0);
        let (lp90, cp90) = (at(&lums, 0.9).max(1.0e-6), at(&chrs, 0.9).max(1.0e-6));
        if debug {
            eprintln!(
                "excitation: lum p50 {:.2} p90 {:.2}; chroma p50 {:.4} p90 {:.4}",
                at(&lums, 0.5), lp90, at(&chrs, 0.5), cp90
            );
        }
        let sampled = exc_sec.iter().filter(|v| v[0] > 0.0 || v[1] > 0.0).count();
        if debug {
            eprintln!("excitation: sampled {} pixels from the section", sampled);
        }
        for k in 0..width * height {
            let i = k * 4;
            let lum = 0.2126 * rgba[i] as f32 + 0.7152 * rgba[i + 1] as f32 + 0.0722 * rgba[i + 2] as f32;
            let flicker = (exc_map[k][0] / lp90).clamp(0.0, 1.0);
            let motion = (exc_map[k][1] / cp90).clamp(0.0, 1.0);
            let (flicker, motion) = if exc_sec[k][0] > 0.0 || exc_sec[k][1] > 0.0 {
                (exc_sec[k][1].clamp(0.0, 1.0), exc_sec[k][0].clamp(0.0, 1.0))
            } else {
                (flicker, motion)
            };
            let (alpha, tint) = if motion >= flicker {
                (motion * 0.85, [1.0f32, 0.3, 1.0])
            } else {
                (flicker * 0.85, [0.25f32, 0.9, 1.0])
            };
            if alpha > 0.02 {
                for ch in 0..3 {
                    let tinted = lum * tint[ch] * 1.4;
                    rgba[i + ch] = (rgba[i + ch] as f32 * (1.0 - alpha) + tinted * alpha)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
                rgba[i + 3] = 255;
            }
        }
    }
    if debug {
        eprintln!(
            "field appearance stats (gauge {:.3}): inverse {:.3}, identity {}, covered {:.3}, fallback {:.3}, warp-fallback {:.3}, miss-filled {:.3}, edge {} (reseeds {}), uncorroborated {}, hits {:.3}, in-bounds {:.3}, depth-ok {:.3}, err mean {:.3} (n {})",
            gauge,
            inverse_filled as f32 / (width * height).max(1) as f32,
            identity_hits,
            pixels_covered as f32 / (width * height).max(1) as f32,
            pixels_fallback as f32 / (width * height).max(1) as f32,
            warp_fallback as f32 / (width * height).max(1) as f32,
            miss_filled as f32 / (width * height).max(1) as f32,
            edge_hits,
            scan_reseeds,
            corroborated_hits,
            finite_hits as f32 / (width * height).max(1) as f32,
            in_bounds as f32 / (width * height).max(1) as f32,
            depth_ok as f32 / (width * height).max(1) as f32,
            if err_n > 0 { err_sum / err_n as f32 } else { 0.0 },
            err_n,
        );
    }
    filled as f32 / (width * height).max(1) as f32
}

/// Novel-pose reprojection: the proxy is the depth instrument, the observed
/// views are the radiance. For each output ray, intersect the proxy panels,
/// project the hit point into the nearest observed view, and sample that view's
/// own pixels (through the view's roll). Pixels with no hit or no view sample
/// keep the proxy render: the inferred fill. The result is unrolled; the
/// caller's roll rotation then applies the current camera's face.
pub(crate) fn reproject_observed(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    panels: &[([f32; 3], [f32; 3])],
    camera: &rheo_dzog_render::room::RoomCamera,
    views: &[ObservedView],
    surfels: &[Surfel],
    cell: f32,
    config: &RunConfig,
) -> Option<Vec<f32>> {
    if views.is_empty() || width < 2 || height < 2 {
        return None;
    }
    if rgba.len() < width * height * 4 {
        return None;
    }
    // Measured depth travels with the views; when present it is the reprojection
    // depth and the proxy boxes are only the fallback.
    if views.iter().any(|view| {
        view.depth_width > 0
            && view.depth_height > 0
            && view.depth.len() == view.depth_width * view.depth_height
    }) {
        return Some(forward_warp_observed(rgba, width, height, camera, views, surfels, cell, config));
    }
    if panels.is_empty() {
        return None;
    }
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f32; 3]| {
        let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
        [a[0] / n, a[1] / n, a[2] / n]
    };
    let mut best = 0usize;
    let mut best_d = f32::INFINITY;
    for (index, view) in views.iter().enumerate() {
        let d = [
            view.position[0] - camera.position[0],
            view.position[1] - camera.position[1],
            view.position[2] - camera.position[2],
        ];
        let distance = dot(d, d);
        if distance < best_d {
            best_d = distance;
            best = index;
        }
    }
    let view = &views[best];
    let forward = [
        camera.yaw.sin() * camera.pitch.cos(),
        camera.pitch.sin(),
        camera.yaw.cos() * camera.pitch.cos(),
    ];
    let right = unit(cross([0.0, 1.0, 0.0], forward));
    let up = cross(right, forward);
    let tan_half = (0.5 * camera.fov_deg.to_radians()).tan();
    let aspect = width as f32 / height as f32;
    let view_forward = [
        view.yaw.sin() * view.pitch.cos(),
        view.pitch.sin(),
        view.yaw.cos() * view.pitch.cos(),
    ];
    let view_right = unit(cross([0.0, 1.0, 0.0], view_forward));
    let view_up = cross(view_right, view_forward);
    let view_f = (view.height as f32 * 0.5) / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6);
    let vcx = view.width as f32 * 0.5;
    let vcy = view.height as f32 * 0.5;
    let (roll_sin, roll_cos) = view.roll.sin_cos();
    for y in 0..height {
        let gy = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * tan_half;
        for x in 0..width {
            let gx = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0) * tan_half * aspect;
            let dir = unit([
                forward[0] + gx * right[0] + gy * up[0],
                forward[1] + gx * right[1] + gy * up[1],
                forward[2] + gx * right[2] + gy * up[2],
            ]);
            // Nearest proxy panel along the ray (slab intersection).
            let mut hit = f32::INFINITY;
            for (panel_min, panel_max) in panels {
                let mut near = 0.0f32;
                let mut far = f32::INFINITY;
                let mut misses = false;
                for axis in 0..3 {
                    let d = dir[axis];
                    let o = camera.position[axis];
                    if d.abs() < 1e-9 {
                        if o < panel_min[axis] || o > panel_max[axis] {
                            misses = true;
                            break;
                        }
                        continue;
                    }
                    let inv = 1.0 / d;
                    let t0 = (panel_min[axis] - o) * inv;
                    let t1 = (panel_max[axis] - o) * inv;
                    near = near.max(t0.min(t1));
                    far = far.min(t0.max(t1));
                    if far < near {
                        misses = true;
                        break;
                    }
                }
                if !misses && near > 1e-4 && near < hit {
                    hit = near;
                }
            }
            if !hit.is_finite() {
                continue;
            }
            let point = [
                camera.position[0] + hit * dir[0],
                camera.position[1] + hit * dir[1],
                camera.position[2] + hit * dir[2],
            ];
            let offset = [
                point[0] - view.position[0],
                point[1] - view.position[1],
                point[2] - view.position[2],
            ];
            let depth = dot(offset, view_forward);
            if depth <= 1e-3 {
                continue;
            }
            let u = vcx + view_f * dot(offset, view_right) / depth;
            let v = vcy + view_f * dot(offset, view_up) / depth;
            if u < 0.0 || v < 0.0 || u >= view.width as f32 - 1.0 || v >= view.height as f32 - 1.0 {
                continue;
            }
            let (su, sv) = if view.roll.abs() < 1e-6 {
                (u, v)
            } else {
                let dx = u - vcx;
                let dy = v - vcy;
                (vcx + roll_cos * dx - roll_sin * dy, vcy + roll_sin * dx + roll_cos * dy)
            };
            if su < 0.0 || sv < 0.0 || su >= view.width as f32 - 1.0 || sv >= view.height as f32 - 1.0 {
                continue;
            }
            let x0 = su.floor() as usize;
            let y0 = sv.floor() as usize;
            let fx = su - x0 as f32;
            let fy = sv - y0 as f32;
            let at = |px: usize, py: usize, channel: usize| {
                view.rgba[(py * view.width + px) * 4 + channel] as f32
            };
            let target = (y * width + x) * 4;
            for channel in 0..3 {
                let top = at(x0, y0, channel) * (1.0 - fx) + at(x0 + 1, y0, channel) * fx;
                let bottom = at(x0, y0 + 1, channel) * (1.0 - fx) + at(x0 + 1, y0 + 1, channel) * fx;
                rgba[target + channel] = (top * (1.0 - fy) + bottom * fy)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
    }
    None
}

/// Composite the observer's own appearance into the rendered frame.
///
/// The rect is normalized to the output frame, so one seed serves every output
/// size. The overlay is screen-fixed by definition; it must not be rolled with
/// the world.
#[cfg(test)]
fn composite_overlay(frame: &mut [u8], width: usize, height: usize, overlay: &PlayOverlay) {
    composite_overlay_at(frame, width, height, overlay, overlay.rect, 1.0);
}

#[allow(dead_code)]
fn composite_overlay_at(
    frame: &mut [u8],
    width: usize,
    height: usize,
    overlay: &PlayOverlay,
    rect: [f32; 4],
    opacity: f32,
) {
    let opacity = opacity.clamp(0.0, 1.0);
    if width == 0 || height == 0 || overlay.width == 0 || overlay.height == 0 || opacity <= 0.0 {
        return;
    }
    let x0 = (rect[0] * width as f32).round().clamp(0.0, width as f32) as usize;
    let y0 = (rect[1] * height as f32).round().clamp(0.0, height as f32) as usize;
    let x1 = (rect[2] * width as f32).round().clamp(0.0, width as f32) as usize;
    let y1 = (rect[3] * height as f32).round().clamp(0.0, height as f32) as usize;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    for y in y0..y1 {
        let sy = ((y - y0) as f32 / (y1 - y0) as f32 * overlay.height as f32) as usize;
        if sy >= overlay.height {
            continue;
        }
        for x in x0..x1 {
            let sx = ((x - x0) as f32 / (x1 - x0) as f32 * overlay.width as f32) as usize;
            if sx >= overlay.width {
                continue;
            }
            let source = (sy * overlay.width + sx) * 4;
            let alpha = ((overlay.rgba[source + 3] as f32) * opacity).round() as u32;
            if alpha == 0 {
                continue;
            }
            let target = (y * width + x) * 4;
            for channel in 0..3 {
                let under = frame[target + channel] as u32;
                let over = overlay.rgba[source + channel] as u32;
                frame[target + channel] = ((over * alpha + under * (255 - alpha)) / 255) as u8;
            }
            frame[target + 3] = 255;
        }
    }
}

/// The bundle's seed frame scale (world units per evidence metre), read from
/// the scene section. `None` for authored scenes, whose units are metres.
pub fn bundle_frame_scale(path: &Path) -> Option<f32> {
    let bytes = std::fs::read(path).ok()?;
    let scene = read_section(&bytes, "scene").ok()?;
    let value: serde_json::Value = serde_json::from_slice(&scene).ok()?;
    value
        .get("frame_scale")
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
        .filter(|v| *v > 0.0)
}

/// Read the scene's one excitation without re-parsing the whole scene.
fn load_pulse_spec(path: &Path) -> Option<PulseSpec> {
    let bytes = std::fs::read(path).ok()?;
    let section = read_section(&bytes, "scene").ok()?;
    let json: serde_json::Value = serde_json::from_slice(&section).ok()?;
    let pulse: PulseJson = serde_json::from_value(json.get("pulse")?.clone()).ok()?;
    Some(PulseSpec {
        origin: pulse.origin,
        speed: pulse.speed,
        width: pulse.width,
        intensity: pulse.intensity,
        color: pulse.color,
        start: pulse.start,
        end: pulse.end,
        form: pulse.form,
        amplitude: pulse.amplitude,
        air: pulse.air,
    })
}

pub fn load_scene(path: &Path) -> Result<(serde_json::Value, Option<RoomScene>, bool, Vec<BodyTrack>), String> {
    let resolved = crate::config::resolve_run_config(path, None, &RunConfig::default())
        .map_err(|error| error.to_string())?;
    load_scene_with_config(path, &resolved.config)
}

pub fn load_scene_with_config(
    path: &Path,
    config: &RunConfig,
) -> Result<(serde_json::Value, Option<RoomScene>, bool, Vec<BodyTrack>), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    scene_from_bundle_bytes_with_config(&bytes, config)
}

#[allow(dead_code)]
pub(crate) fn scene_from_bundle_bytes(
    bytes: &[u8],
) -> Result<(serde_json::Value, Option<RoomScene>, bool, Vec<BodyTrack>), String> {
    let resolved = crate::config::resolve_bundle_bytes_config(
        bytes,
        None,
        Some(RunConfig::default()),
        Some(crate::config::env_patch()),
        None,
    )
    .map_err(|error| error.to_string())?;
    scene_from_bundle_bytes_with_config(bytes, &resolved.config)
}

pub(crate) fn scene_from_bundle_bytes_with_config(
    bytes: &[u8],
    config: &RunConfig,
) -> Result<(serde_json::Value, Option<RoomScene>, bool, Vec<BodyTrack>), String> {
    let manifest = read_manifest(bytes)?;
    rheo_bundle::seed::validate(&manifest)?;
    let scene_json = read_section(bytes, "scene").ok();
    let derived = scene_json.is_none();
    let bodies = match &scene_json {
        Some(bytes) => parse_bodies(bytes)?,
        None => Vec::new(),
    };
    let mut scene = match &scene_json {
        Some(bytes) => Some(parse_scene_with_config(bytes, config)?),
        None => {
            let relations = read_section(bytes, "relations")?;
            let poses = read_section(bytes, "evidence/poses").ok();
            scene_from_relations(&relations, poses.as_deref()).ok()
        }
    };
    // The region/contact complex is the support authority. A bundle may carry
    // one HOLN section; the renderer then projects support, GI and shadows from
    // the same complex the visible panels were projected from.
    if config.legacy.no_holon != Some(true)
        && let (Some(pack_bytes), Some(scene)) = (read_section(bytes, "holon").ok(), scene.as_mut())
    {
        match rheo_dzog::holon::HolonPack::from_bytes(&pack_bytes) {
            Ok(pack) => {
                eprintln!(
                    "holon: {} regions, {} planes, dims {:?}",
                    pack.region_count, pack.plane_count, pack.dims
                );
                scene.options.holon_pack = Some(std::sync::Arc::new(pack));
            }
            Err(error) => eprintln!("holon section: {error}"),
        }
    }
    Ok((manifest, scene, derived, bodies))
}

/// Optional bundle `style` section: weapons and creature family. Absent
/// sections keep the authored defaults; no game name is consulted.
#[derive(Clone, Debug, Default)]
pub struct StyleData {
    pub weapons: Vec<WeaponSpec>,
    pub creature: CreatureSpec,
    pub player_health: Option<i32>,
    pub hud: crate::overlay::HudStyle,
    pub door: [f32; 3],
    pub door_motion: DoorMotion,
    /// Observed crops placed at their measured supports. Provenance is
    /// `inferred-support`: the appearance is the footage's, the position is an
    /// inference from the support plane and the screen box.
    pub billboards: Vec<Billboard>,
}

#[derive(Clone, Debug, Default)]
pub struct Billboard {
    pub position: [f32; 3],
    pub up: [f32; 3],
    pub height: f32,
    pub width: f32,
    pub rgba: Vec<u8>,
    pub width_px: usize,
    pub height_px: usize,
    pub provenance: String,
}

/// How a door leaf clears its opening. One state relation, two projections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DoorMotion {
    #[default]
    Slide,
    Lift,
}

#[derive(serde::Deserialize, Default)]
struct StyleJson {
    #[serde(default)]
    weapons: Vec<WeaponSpec>,
    #[serde(default)]
    creature: Option<CreatureSpec>,
    #[serde(default)]
    player_health: Option<i32>,
    #[serde(default)]
    hud: Option<crate::overlay::HudStyle>,
    #[serde(default)]
    door: Option<[f32; 3]>,
    #[serde(default)]
    door_motion: DoorMotion,
    #[serde(default)]
    billboards: Vec<BillboardJson>,
}

#[derive(serde::Deserialize, Default)]
struct BillboardJson {
    #[serde(default)]
    position: [f32; 3],
    #[serde(default)]
    up: [f32; 3],
    #[serde(default)]
    height: f32,
    #[serde(default)]
    width: f32,
    /// Row-major RGBA8, `width_px` by `height_px`.
    #[serde(default)]
    width_px: usize,
    #[serde(default)]
    height_px: usize,
    #[serde(default)]
    rgba: Vec<u8>,
    #[serde(default)]
    provenance: String,
}

pub fn load_style(path: &Path) -> Result<StyleData, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    // A style section is optional: a generated bundle carries its style in the
    // scene record, beside the level it dresses. One place for one relation.
    let style_bytes = read_section(&bytes, "style").ok().or_else(|| {
        let scene = read_section(&bytes, "scene").ok()?;
        let value: serde_json::Value = serde_json::from_slice(&scene).ok()?;
        value.get("style").map(|style| serde_json::to_vec(style).ok()).flatten()
    });
    let Some(raw) = style_bytes else {
        return Ok(StyleData {
            weapons: default_weapons(),
            creature: CreatureSpec::default(),
            player_health: None,
            hud: crate::overlay::HudStyle::default(),
            door: [0.60, 0.08, 0.06],
            door_motion: DoorMotion::default(),
            billboards: Vec::new(),
        });
    };
    let json: StyleJson =
        serde_json::from_slice(&raw).map_err(|error| format!("style: {error}"))?;
    Ok(StyleData {
        weapons: if json.weapons.is_empty() {
            default_weapons()
        } else {
            json.weapons
        },
        creature: json.creature.unwrap_or_default(),
        player_health: json.player_health,
        hud: json.hud.unwrap_or_default(),
        door: json.door.unwrap_or([0.60, 0.08, 0.06]),
        door_motion: json.door_motion,
        billboards: json
            .billboards
            .into_iter()
            .filter(|b| {
                b.height > 0.01
                    && b.width > 0.01
                    && b.width_px > 0
                    && b.height_px > 0
                    && b.rgba.len() == b.width_px * b.height_px * 4
            })
            .map(|b| Billboard {
                position: b.position,
                up: if b.up == [0.0, 0.0, 0.0] { [0.0, 1.0, 0.0] } else { b.up },
                height: b.height,
                width: b.width,
                rgba: b.rgba,
                width_px: b.width_px,
                height_px: b.height_px,
                provenance: if b.provenance.is_empty() {
                    "inferred-support".into()
                } else {
                    b.provenance
                },
            })
            .collect(),
    })
}

/// Optional scene anchors for the generic mission. The generator supplies
/// positions; the mission policy stays the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissionAnchors {
    pub key: Option<[f32; 3]>,
    pub door: Option<[f32; 3]>,
    pub enemy: Option<[f32; 3]>,
    pub exit: Option<[f32; 3]>,
    pub hold: bool,
    /// Recording-only head glance toward an interesting sector point.
    pub look_at: Option<[f32; 3]>,
    pub look_radius: f32,
    pub look_weight: f32,
    /// Width of the mission door leaf. Scene data may match a wider opening;
    /// absent keeps the compact 2.2 m leaf.
    pub door_span: Option<f32>,
}

pub fn parse_mission(bytes: &[u8]) -> Result<MissionAnchors, String> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| format!("mission: {error}"))?;
    let Some(mission) = value.get("mission") else {
        return Ok(MissionAnchors::default());
    };
    let point = |key: &str| -> Result<Option<[f32; 3]>, String> {
        let Some(array) = mission.get(key) else {
            return Ok(None);
        };
        let array = array
            .as_array()
            .ok_or_else(|| format!("mission.{key} must be [x,y,z]"))?;
        if array.len() != 3 {
            return Err(format!("mission.{key} must be [x,y,z]"));
        }
        let mut point = [0.0; 3];
        for (axis, value) in array.iter().enumerate() {
            point[axis] = value
                .as_f64()
                .ok_or_else(|| format!("mission.{key} must be numeric"))?
                as f32;
        }
        Ok(Some(point))
    };
    Ok(MissionAnchors {
        key: point("key")?,
        door: point("door")?,
        enemy: point("enemy")?,
        exit: point("exit")?,
        hold: mission
            .get("hold")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        door_span: mission
            .get("door_span")
            .and_then(serde_json::Value::as_f64)
            .map(|span| span as f32),
        look_at: mission
            .get("look")
            .and_then(|look| look.get("at"))
            .and_then(|at| at.as_array())
            .and_then(|at| {
                if at.len() != 3 {
                    return None;
                }
                Some([
                    at[0].as_f64()? as f32,
                    at[1].as_f64()? as f32,
                    at[2].as_f64()? as f32,
                ])
            }),
        look_radius: mission
            .get("look")
            .and_then(|look| look.get("radius"))
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32,
        look_weight: mission
            .get("look")
            .and_then(|look| look.get("weight"))
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32,
    })
}

pub fn load_mission(path: &Path) -> Result<MissionAnchors, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let Some(raw) = read_section(&bytes, "scene").ok() else {
        return Ok(MissionAnchors::default());
    };
    parse_mission(&raw)
}

fn menu_report(
    path: &Path,
    manifest: &serde_json::Value,
    scene: Option<&RoomScene>,
    derived: bool,
) -> String {
    let sections: Vec<String> = manifest["sections"]
        .as_array()
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value["name"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let mut out = String::new();
    out.push_str("RheoPlay\n");
    out.push_str(&format!("  bundle:   {}\n", path.display()));
    out.push_str(&format!(
        "  schema:   {} ({})\n",
        manifest["schema"].as_str().unwrap_or("?"),
        manifest["fidelity"].as_str().unwrap_or("?")
    ));
    out.push_str(&format!("  sections: {}\n", sections.join(", ")));
    for name in ["family", "relations", "constraints"] {
        if let Ok(bytes) = read_section(&std::fs::read(path).unwrap_or_default(), name) {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                out.push_str(&format!("  {name}: {}\n", summarize(&value)));
            }
        }
    }
    match scene {
        Some(scene) => out.push_str(&format!(
            "  scene:    {} ({} panels, {} lights, room {:?}..{:?})\n  play:     --window --record <dir>  (WASD move, Q/E yaw, space play/pause, R record)\n",
            if derived {
                "derived from relations"
            } else {
                "explicit section"
            },
            scene.panels.len(),
            scene.lights.len(),
            scene.room_min,
            scene.room_max,
        )),
        None => out.push_str(
            "  scene:    absent — no relation graph with a ground plane and no scene section\n",
        ),
    }
    out
}

fn summarize(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            let keys: Vec<&str> = map.keys().map(String::as_str).take(6).collect();
            format!("{} field(s): {}", map.len(), keys.join(", "))
        }
        serde_json::Value::Array(values) => format!("{} entries", values.len()),
        other => other.to_string(),
    }
}

#[derive(Deserialize)]
struct SphereJson {
    center: [f32; 3],
    radius: f32,
    #[serde(default = "white")]
    albedo: [f32; 3],
    #[serde(default)]
    emission: f32,
    #[serde(default = "default_roughness")]
    roughness: f32,
    #[serde(default)]
    metallic: f32,
    #[serde(default)]
    transmission: f32,
    #[serde(default = "default_ior")]
    ior: f32,
    #[serde(default)]
    dispersion: f32,
    #[serde(default = "default_density")]
    density: f32,
    #[serde(default)]
    absorption: [f32; 3],
    /// Radial boundary detail: amplitude, frequency, phase. Zero amplitude
    /// keeps the exact sphere the optical path expects.
    #[serde(default)]
    surface_amplitude: f32,
    #[serde(default)]
    surface_frequency: f32,
    #[serde(default)]
    surface_phase: f32,
    #[serde(default = "default_surface_axis")]
    surface_axis: [f32; 3],
}

fn default_surface_axis() -> [f32; 3] { [0.0, 1.0, 0.0] }

fn default_roughness() -> f32 { 0.2 }
fn default_ior() -> f32 { 1.333 }
fn default_density() -> f32 { 1.0 }

#[derive(Deserialize)]
struct SceneJson {
    room: RoomBox,
    camera: CameraJson,
    /// Measured floor datum in the observed/density frame. When present, the
    /// seed's scene geometry is shifted so its floor lands here; the observed
    /// field stays authoritative. A missing datum keeps the seed as authored.
    #[serde(default)]
    floor: Option<f32>,
    /// The authored scene floor the datum is relative to. Extending the room
    /// bounds must not move this; a missing value falls back to room.min.y.
    #[serde(default)]
    floor_scene: Option<f32>,
    #[serde(default)]
    lights: Vec<LightJson>,
    #[serde(default)]
    pages: Vec<PageJson>,
    #[serde(default)]
    panels: Vec<PanelJson>,
    /// Coarse rises. The scene lift cuts each into the fewest lawful treads.
    #[serde(default)]
    terraces: Vec<TerraceJson>,
    /// Fixed cylinders: barrels, pipes, bollards. The same primitive the
    /// actors use; no prop type is named.
    #[serde(default)]
    capsules: Vec<CapsuleJson>,
    #[serde(default)]
    spheres: Vec<SphereJson>,
    #[serde(default)]
    options: SceneOptionsJson,
    /// The environment boundary for an open seed. A closed room omits it; the
    /// room's own slabs are the boundary then.
    #[serde(default)]
    sky: Option<SkyJson>,
    /// Faces of the room box that no observed surface supports: the box is the
    /// observer's domain, not a sealed shell. Each is an aperture to the sky.
    #[serde(default)]
    apertures: Vec<ApertureJson>,
    /// Observed bodies at their observed tracks (the V6 seam). Each carries a
    /// screen track and its silhouette mask; the body is unfolded from the
    /// mask and placed on the track.
    #[serde(default)]
    actors: Vec<ActorJson>,
    #[serde(default)]
    observed: Option<ObservedJson>,
    /// The point support's occupancy, baked at seed time (one bit per cell).
    #[serde(default)]
    occupancy: Option<OccupancyJson>,
}

#[derive(serde::Deserialize)]
struct OccupancyJson {
    cell: f32,
    /// Packed bits, x fastest, then y, then z.
    words: Vec<u32>,
}

#[derive(serde::Deserialize, Default)]
struct ObservedJson {
    /// The source frame's pixel size, so a screen track has a frame.
    #[serde(default)]
    frame_size: Option<[u32; 2]>,
}

#[derive(Clone, serde::Deserialize, Default)]
#[allow(dead_code)] // bundle schema mirror; not every field is read
struct ActorJson {
    #[serde(default)]
    id: usize,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    motion_class: Option<String>,
    #[serde(default)]
    track: Vec<TrackJson>,
    /// The observed silhouette, row-major, `grid x grid` (48 by default).
    #[serde(default)]
    mask: Vec<f32>,
    /// The confirmed 3-D body: its support and the observed world track.
    #[serde(default)]
    world: Option<ActorWorldJson>,
    /// The observed pixels the body wore: `{width, height, rgba}`. The unfold
    /// fits its palette from these, so a body is dressed in what was seen
    /// rather than in a grey that stands in for it.
    #[serde(default)]
    sample: Option<serde_json::Value>,
}

/// The body's own pixels on the mask's grid. The page is the observation; the
/// grid is the unfold's quantum. Without a page there is no colour to fit, and
/// the caller falls back to a stand-in.
/// Trim a square mask (and its colours) to the figure's own bounds.
///
/// The crop is square because the crop was cut square; the figure inside it is
/// not. Every projection is an orthographic mapping of the grid onto a world box,
/// so a square grid with a tall figure in it measures a fat body. The bounds are
/// the observation's own aspect, and the same pixels are kept -- nothing is
/// resampled, so no detail is invented or lost.
fn trim_to_bounds(
    mask: &[f32],
    rgb: &[[f32; 3]],
    side: usize,
) -> Option<(Vec<f32>, Vec<[f32; 3]>, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (side, side, 0usize, 0usize);
    for y in 0..side {
        for x in 0..side {
            if mask[y * side + x] >= 0.40 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut out_mask = Vec::with_capacity(w * h);
    let mut out_rgb = Vec::with_capacity(w * h);
    for y in y0..y1 {
        for x in x0..x1 {
            out_mask.push(mask[y * side + x]);
            out_rgb.push(rgb[y * side + x]);
        }
    }
    Some((out_mask, out_rgb, w as u32, h as u32))
}

fn actor_pixels(actor: &ActorJson, side: u32) -> Option<Vec<[f32; 3]>> {
    let page = actor.sample.as_ref()?;
    let width = page.get("width")?.as_u64()? as usize;
    let height = page.get("height")?.as_u64()? as usize;
    let rgba = page.get("rgba")?.as_array()?;
    if width == 0 || height == 0 {
        return None;
    }
    let side = side as usize;
    let mut rgb = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let sx = x * width / side;
            let sy = y * height / side;
            let at = (sy * width + sx) * 4;
            let channel = |i: usize| rgba.get(at + i)?.as_u64().map(|v| v as f32 / 255.0);
            rgb.push([channel(0)?, channel(1)?, channel(2)?]);
        }
    }
    Some(rgb)
}

#[derive(Clone, serde::Deserialize, Default)]
struct ActorWorldJson {
    #[serde(default)]
    height: f32,
    #[serde(default)]
    support: Option<String>,
    #[serde(default)]
    track: Vec<WorldPointJson>,
}

#[derive(Clone, serde::Deserialize, Default)]
struct WorldPointJson {
    #[serde(default)]
    t: f32,
    #[serde(default)]
    position: [f32; 3],
}

/// A body the player animates along its observed track: the capsule to move and
/// the samples. Composition by the actor's own record, not a second body type.
pub struct BodyTrack {
    capsule: usize,
    height: f32,
    floor: bool,
    /// The world named this body an item: a support to take, not a stander.
    pickup: bool,
    track: Vec<(f32, [f32; 3])>,
}

impl BodyTrack {
    fn at(&self, time: f32) -> Option<[f32; 3]> {
        if self.track.is_empty() {
            return None;
        }
        if time <= self.track[0].0 {
            return Some(self.track[0].1);
        }
        for pair in self.track.windows(2) {
            let (t0, p0) = pair[0];
            let (t1, p1) = pair[1];
            if time <= t1 && t1 > t0 {
                let f = ((time - t0) / (t1 - t0)).clamp(0.0, 1.0);
                return Some([
                    p0[0] + (p1[0] - p0[0]) * f,
                    p0[1] + (p1[1] - p0[1]) * f,
                    p0[2] + (p1[2] - p0[2]) * f,
                ]);
            }
        }
        Some(self.track[self.track.len() - 1].1)
    }
}

#[derive(Clone, serde::Deserialize, Default)]
#[allow(dead_code)] // bundle schema mirror; not every field is read
struct TrackJson {
    #[serde(default)]
    t: f32,
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
}

#[derive(serde::Deserialize)]
struct ApertureJson {
    /// `x`, `y` or `z`: the face's normal axis.
    axis: String,
    min: [f32; 3],
    max: [f32; 3],
}

#[derive(serde::Deserialize, Default)]
struct SkyJson {
    sun_direction: Option<[f32; 3]>,
    sun_color: Option<[f32; 3]>,
    sun_intensity: Option<f32>,
    horizon_color: Option<[f32; 3]>,
    zenith_color: Option<[f32; 3]>,
    ground_color: Option<[f32; 3]>,
    haze: Option<f32>,
    /// Observed sky radiance anchor (1.0 = the model's own mean).
    radiance_scale: Option<f32>,
}

#[derive(Deserialize)]
struct CapsuleJson {
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    /// Distal radius. `0` or absent keeps a uniform capsule.
    #[serde(default)]
    radius_b: f32,
    /// Smooth-union radius; 0 is a rigid analytic boundary.
    #[serde(default)]
    blend: f32,
    /// Holographic surface relief in metres.
    #[serde(default)]
    relief: f32,
    #[serde(default = "grey")]
    color: [f32; 3],
    #[serde(default)]
    emission: f32,
    #[serde(default)]
    metallic: f32,
    #[serde(default)]
    roughness: Option<f32>,
    /// Analytic micro-form: 0 none, 1 wood, 2 weave, 3 brick, 4 tile,
    /// 5 corrugated, 6 concrete.
    #[serde(default)]
    form: u32,
    #[serde(default)]
    form_scale: f32,
    #[serde(default)]
    form_depth: f32,
    #[serde(default)]
    form_anisotropy: f32,
    /// The discovered body this capsule represents, when it is one. The
    /// player animates it from the actor's world track; a prop has none.
    #[serde(default)]
    body: Option<usize>,
}

/// Presentation data: contrast, medium and filter are scene choices, not a
/// second renderer path.
#[derive(Deserialize, Default)]
struct SceneOptionsJson {
    gi_albedo: Option<f32>,
    ambient: Option<[f32; 3]>,
    grain: Option<f32>,
    /// Field contribution gain: the switch that actually removes the GI/field
    /// term. `gi_albedo` is only the non-resident-brick fallback colour.
    field_gain: Option<f32>,
    volumetric: Option<bool>,
    no_shell: Option<bool>,
    scene_base: Option<bool>,
    fxaa: Option<bool>,
    exposure: Option<f32>,
    display_gain: Option<f32>,
    bloom: Option<bool>,
    bloom_strength: Option<f32>,
    dither: Option<f32>,
    shadow_light_budget: Option<u32>,
    textures: Option<bool>,
    surface_relief: Option<bool>,
    surface_relief_gain: Option<f32>,
    caustics: Option<bool>,
    metal_reflections: Option<bool>,
    taa: Option<bool>,
}

#[derive(Deserialize)]
struct RoomBox {
    min: [f32; 3],
    max: [f32; 3],
}

#[derive(Deserialize)]
struct CameraJson {
    position: [f32; 3],
    #[serde(default = "default_yaw")]
    yaw: f32,
    #[serde(default)]
    pitch: f32,
    #[serde(default = "default_fov")]
    fov_deg: f32,
}

fn default_yaw() -> f32 {
    std::f32::consts::PI
}

fn default_fov() -> f32 {
    60.0
}

#[derive(Deserialize)]
struct LightJson {
    position: [f32; 3],
    #[serde(default = "white")]
    color: [f32; 3],
    #[serde(default = "default_intensity")]
    intensity: f32,
    #[serde(default)]
    radius: f32,
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

fn default_intensity() -> f32 {
    20.0
}

#[derive(Deserialize)]
struct PanelJson {
    min: [f32; 3],
    max: [f32; 3],
    #[serde(default = "grey")]
    albedo: [f32; 3],
    #[serde(default)]
    emission: f32,
    #[serde(default)]
    accent: Option<[f32; 3]>,
    /// Analytic micro-form: 0 none, 5 sheet-metal ribs, 6 troweled concrete.
    #[serde(default = "plain_pattern")]
    pattern: u32,
    #[serde(default)]
    form: u32,
    #[serde(default)]
    form_scale: f32,
    /// `observed` means the surface's shading came from footage; anything else
    /// carries no observed shading.
    #[serde(default)]
    style_provenance: Option<String>,
    #[serde(default)]
    form_depth: f32,
    #[serde(default)]
    form_anisotropy: f32,
    #[serde(default)]
    metallic: f32,
    #[serde(default)]
    roughness: Option<f32>,
    #[serde(default)]
    transmission: f32,
    #[serde(default = "default_ior")]
    ior: f32,
    #[serde(default)]
    dispersion: f32,
    #[serde(default = "default_density")]
    density: f32,
    #[serde(default)]
    absorption: [f32; 3],
    /// Observed appearance: the footage's own RGBA8 pixels for this panel.
    /// Absent keeps appearance as a fitted form.
    #[serde(default)]
    /// Either an inline `{width,height,rgba}` record or the name of a page in
    /// `SceneJson::pages` -- one record, many wearers.
    sample: Option<serde_json::Value>,
}

#[derive(serde::Deserialize)]
struct SampleJson {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// One field excitation in the scene record: a source, one clock, one front.
#[derive(Deserialize)]
struct PulseJson {
    origin: [f32; 3],
    #[serde(default = "pulse_speed")]
    speed: f32,
    #[serde(default = "pulse_width")]
    width: f32,
    #[serde(default = "pulse_intensity")]
    intensity: f32,
    #[serde(default = "pulse_color")]
    color: [f32; 3],
    #[serde(default)]
    start: f32,
    #[serde(default = "pulse_end")]
    end: f32,
    #[serde(default = "pulse_form")]
    form: f32,
    #[serde(default = "pulse_amplitude")]
    amplitude: f32,
    #[serde(default = "pulse_air_gain")]
    air: f32,
}

fn pulse_speed() -> f32 { 2.0 }
fn pulse_width() -> f32 { 0.35 }
fn pulse_intensity() -> f32 { 1.5 }
fn pulse_color() -> [f32; 3] { [1.0, 0.62, 0.30] }
fn pulse_end() -> f32 { 24.0 }
fn pulse_form() -> f32 { 0.6 }
fn pulse_amplitude() -> f32 { 1.0 }
fn pulse_air_gain() -> f32 { 0.25 }

/// An observed page recorded **once** in the scene and referenced by name from any
/// panel that wears it. Inline per-panel samples duplicate the bitmap once per panel
/// (14 copies for one wall), which is what capped the page at 128 px.
#[derive(Deserialize)]
struct PageJson {
    name: String,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// A slab that rises from `from` to `to` along its centreline. The lift
/// subdivides it by the body step; no tread count is authored.
#[derive(Deserialize)]
struct TerraceJson {
    start: [f32; 2],
    end: [f32; 2],
    #[serde(default = "default_width")]
    width: f32,
    from: f32,
    to: f32,
    #[serde(default = "grey")]
    albedo: [f32; 3],
    #[serde(default)]
    emission: f32,
    #[serde(default)]
    accent: Option<[f32; 3]>,
    #[serde(default = "plain_pattern")]
    pattern: u32,
}

fn default_width() -> f32 {
    2.0
}

fn grey() -> [f32; 3] {
    [0.5; 3]
}

fn plain_pattern() -> u32 {
    2
}

fn panel_from_json(panel: &PanelJson, pages: &[PageJson]) -> Panel {
    let mut authored = Panel::new(
        panel.min,
        panel.max,
        PanelKind::Plain,
        panel.albedo,
        panel.albedo,
        0.0,
    );
    authored.material.emission = panel.emission;
    if let Some(accent) = panel.accent {
        authored.material.accent = accent;
    }
    authored.material.pattern = panel.pattern;
    // The inferred micro-form selects the micro-form the shader's pattern
    // dispatch draws: `base.w` branches on this `pattern` for brick/tile/wood/
    // weave, and on `form.x` for corrugation/concrete. `theme fit` records the
    // form, not the pattern, so a plain panel that the fit read as brick must
    // reach the brick branch instead of rendering flat.
    if panel.pattern == 2 {
        authored.material.pattern = match panel.form {
            1 => 0, // wood grain
            2 => 1, // cloth weave
            3 => 3, // brick chamfer
            4 => 4, // checker/tile
            _ => panel.pattern,
        };
    }
    authored.material.form = rheo_dzog_render::material::MaterialForm {
        kind: panel.form,
        depth: panel.form_depth,
        scale: panel.form_scale,
        anisotropy: panel.form_anisotropy,
    };
    // A brick *form* is the brick *pattern*: the courses are one law, reached by
    // one entry. The form record then only carries its pitch, depth and
    // directionality, and the shader keeps a single call site for it.
    if panel.form == rheo_dzog_render::material::MaterialForm::BRICK {
        authored.material.pattern = rheo_dzog_render::material::MaterialForm::BRICK;
    }
    authored.material.metallic = panel.metallic;
    authored.material.transmission = panel.transmission;
    authored.material.ior = panel.ior;
    authored.material.dispersion = panel.dispersion;
    authored.material.density = panel.density;
    authored.material.absorption = panel.absorption;
    authored.material.evidence = f32::from(panel.style_provenance.as_deref() == Some("observed"));
    // A page is looked up by name when the reference is a string, or read inline
    // when it is an object. One record, many wearers.
    if let Some(reference) = &panel.sample {
        let sample = match reference {
            serde_json::Value::String(name) => pages.iter().find(|page| &page.name == name),
            _ => None,
        };
        let inline = match reference {
            serde_json::Value::Object(_) => serde_json::from_value::<SampleJson>(reference.clone()).ok(),
            _ => None,
        };
        if let Some(sample) = sample
            .map(|page| (page.width, page.height, &page.rgba))
            .or_else(|| inline.as_ref().map(|s| (s.width, s.height, &s.rgba)))
        {
            let (width, height, rgba) = sample;
            if width > 0 && height > 0 && rgba.len() == width * height * 4 {
                authored.sample = Some(rheo_dzog_render::room::ObservedSample {
                    width,
                    height,
                    rgba: std::sync::Arc::new(rgba.clone()),
                });
            }
        }
    }
    if let Some(roughness) = panel.roughness {
        authored.material.roughness = roughness;
    }
    authored
}

/// One finish quantum. Larger than the worst-case depth-buffer step at the far
/// edge of a room (about a millimetre at 30 m) and far below any visible offset.
const LAYER_QUANTUM: f32 = 0.012;

/// Separate coplanar boundaries in depth.
///
/// Two surfaces at the same depth are not ordered by geometry; the winner is a
/// floating-point accident that changes with the camera, which is exactly the
/// shimmer that appears only in motion. A surface stack must be layered — the
/// same law the wall stacks already follow — so any pair that shares a plane is
/// pushed apart by one finish quantum, base outward, in place.
pub fn layer_coplanar(panels: &mut [Panel], room_min: [f32; 3], room_max: [f32; 3]) {
    let thin = |p: &Panel| -> (usize, f32) {
        let e = [
            p.max[0] - p.min[0],
            p.max[1] - p.min[1],
            p.max[2] - p.min[2],
        ];
        let axis = (0..3).min_by(|a, b| e[*a].total_cmp(&e[*b])).unwrap_or(0);
        (axis, e[axis])
    };
    let face_overlap = |a: &Panel, b: &Panel, axis: usize| -> f32 {
        let mut area = 1.0f32;
        for k in 0..3 {
            if k == axis {
                continue;
            }
            let ov = a.max[k].min(b.max[k]) - a.min[k].max(b.min[k]);
            if ov <= 0.0 {
                return 0.0;
            }
            area *= ov;
        }
        area
    };
    for _ in 0..4 {
        let mut moved = false;
        for i in 0..panels.len() {
            for j in 0..panels.len() {
                if i == j {
                    continue;
                }
                let (ai, ti) = thin(&panels[i]);
                let (aj, tj) = thin(&panels[j]);
                if ai != aj {
                    continue;
                }
                // Only the thinner (detail) surface yields; the base keeps its place.
                if ti > tj + 1.0e-6 {
                    continue;
                }
                if face_overlap(&panels[i], &panels[j], ai) < 0.02 {
                    continue;
                }
                let gap = panels[i].min[ai].max(panels[j].min[ai])
                    - panels[i].max[ai].min(panels[j].max[ai]);
                if gap.abs() >= LAYER_QUANTUM * 0.5 || gap < -LAYER_QUANTUM {
                    continue;
                }
                // A panel that spans its boundary cannot move outward; take the
                // direction that keeps it inside the room, and skip if neither does.
                let fits = |p: &Panel, shift: f32| -> bool {
                    let lo = p.min[ai] + shift;
                    let hi = p.max[ai] + shift;
                    lo >= room_min[ai] - 1.0e-5 && hi <= room_max[ai] + 1.0e-5
                };
                let preferred = if gap > 0.0 {
                    LAYER_QUANTUM
                } else {
                    -LAYER_QUANTUM
                };
                let shift = if fits(&panels[i], preferred) {
                    preferred
                } else if fits(&panels[i], -preferred) {
                    -preferred
                } else {
                    continue;
                };
                panels[i].min[ai] += shift;
                panels[i].max[ai] += shift;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

/// Unfold each observed actor from its own silhouette mask and place the body
/// at its track. The mask is the observation; the body is inferred from it, so
/// no authored creature family is named here.
///
/// The track is in the source frame's pixels. The pixel's ray through the seed
/// camera meets a plane facing the observer; that point is where the observed
/// body stood. The silhouette IoU is measured on the mask the body was unfolded
/// from (identity), not in seed screen space: a screen-space placement score
/// would need the source camera's intrinsics, which the seed does not carry.
fn actor_bodies(
    scene: &RoomScene,
    actors: &[ActorJson],
    frame_size: [u32; 2],
    actor_config: &crate::config::ActorConfig,
) -> Vec<([f32; 3], CreatureSpec, f32)> {
    let (width, height) = (frame_size[0].max(1) as f32, frame_size[1].max(1) as f32);
    // `fov_deg` is the renderer's full vertical field of view.
    let half = (scene.camera.fov_deg.to_radians() * 0.5).tan();
    let aspect = width / height;
    let pitch_cos = scene.camera.pitch.cos();
    let forward = [
        scene.camera.yaw.sin() * pitch_cos,
        scene.camera.pitch.sin(),
        scene.camera.yaw.cos() * pitch_cos,
    ];
    let right = [-scene.camera.yaw.cos(), 0.0, scene.camera.yaw.sin()];
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    // The gaze plane is the room face the observer looks at, perpendicular to
    // the camera's dominant horizontal axis. One depth, because one
    // observation: the observed body's depth is unknown, and the surface it
    // was seen against is the only depth the seed has.
    let axis = if forward[0].abs() > forward[2].abs() { 0 } else { 2 };
    let plane = if forward[axis] < 0.0 {
        scene.room_min[axis]
    } else {
        scene.room_max[axis]
    };
    let mut bodies = Vec::new();
    for actor in actors {
        // The mask is square; its side is the raster's own quantum.
        let side = (actor.mask.len() as f64).sqrt().round() as u32;
        if side < 8 || (side * side) as usize != actor.mask.len() {
            continue;
        }
        let mask = actor.mask.clone();
        // The colour is the body's own pixels when the world carries them, and a
        // labelled grey stand-in otherwise.
        let observed_pixels = actor_pixels(actor, side);
        let rgb = observed_pixels.clone().unwrap_or_else(|| {
            mask.iter()
                .map(|m| if *m > 0.5 { [0.55, 0.50, 0.45] } else { [0.10, 0.10, 0.12] })
                .collect()
        });
        let input = HologramInput {
            grid_w: side,
            grid_h: side,
            aspect: 1.0,
            mask,
            rgb,
            is_item: actor.kind.as_deref() == Some("item"),
            depth: None,
            depth_provenance: None,
        };
        let result = unfold_hologram(&input, UnfoldOptions::default());
        if actor.track.is_empty() {
            continue;
        }
        // The median sample is the track's own centre: one pixel per actor,
        // robust to the first frame's detection noise.
        let mut samples = actor.track.iter().map(|s| [s.x, s.y]).collect::<Vec<_>>();
        samples.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
        let sample = samples[samples.len() / 2];
        let u = (sample[0] / width - 0.5) * 2.0 * half * aspect;
        let v = (0.5 - sample[1] / height) * 2.0 * half;
        let direction = [
            forward[0] + right[0] * u + up[0] * v,
            forward[1] + right[1] * u + up[1] * v,
            forward[2] + right[2] * u + up[2] * v,
        ];
        let length = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-4);
        let direction = [
            direction[0] / length,
            direction[1] / length,
            direction[2] / length,
        ];
        if direction[axis].abs() < 1.0e-4 {
            continue;
        }
        let t = (plane - scene.camera.position[axis]) / direction[axis];
        if t <= 0.0 || !t.is_finite() {
            continue;
        }
        let hit = [
            scene.camera.position[0] + direction[0] * t,
            scene.camera.position[1] + direction[1] * t,
            scene.camera.position[2] + direction[2] * t,
        ];
        // Feet on the floor: a body stands, it does not float on the ray. A
        // ray that leaves the room lands on the room's face instead.
        let clamp = |value: f32, axis: usize| {
            value.clamp(scene.room_min[axis] + 0.3, scene.room_max[axis] - 0.3)
        };
        let position = [clamp(hit[0], 0), scene.room_min[1], clamp(hit[2], 2)];
        bodies.push((position, result.spec, result.silhouette_iou));
    }
    if actor_config.iou == Some(true) && !bodies.is_empty() {
        let mut ious: Vec<f32> = bodies.iter().map(|(_, _, iou)| *iou).collect();
        ious.sort_by(f32::total_cmp);
        let median = ious[ious.len() / 2];
        eprintln!(
            "actor: {} placed from masks, silhouette IoU min {:.3} median {:.3} max {:.3}",
            bodies.len(),
            ious[0],
            median,
            ious[ious.len() - 1]
        );
        for (position, spec, iou) in &bodies {
            eprintln!(
                "  actor at [{:.2},{:.2}] iou {:.3} scale {:.2} segments {}",
                position[0],
                position[2],
                iou,
                spec.scale,
                spec.plan.segments.len()
            );
        }
    }
    bodies
}

/// Parse the bundle `scene` section into the renderer's scene using the
/// explicit typed config. `parse_scene` is the legacy compatibility wrapper.
pub fn parse_scene(bytes: &[u8]) -> Result<RoomScene, String> {
    let config = crate::config::env_patch();
    parse_scene_with_config(bytes, &config)
}

pub fn parse_scene_with_config(bytes: &[u8], config: &RunConfig) -> Result<RoomScene, String> {
    let mut json: SceneJson =
        serde_json::from_slice(bytes).map_err(|error| format!("scene: {error}"))?;
    // The observed/density frame measured the floor; the seed scene may have
    // been authored with its own floor datum. One datum, applied to every
    // scene projection; the observed field is untouched.
    let authored_floor = json.floor_scene.unwrap_or(json.room.min[1]);
    let datum = json.floor.unwrap_or(authored_floor);
    let shift = datum - authored_floor;
    if shift.abs() > 1.0e-6 {
        json.room.min[1] += shift;
        json.room.max[1] += shift;
        json.camera.position[1] += shift;
        for panel in &mut json.panels {
            panel.min[1] += shift;
            panel.max[1] += shift;
        }
        for capsule in &mut json.capsules {
            capsule.a[1] += shift;
            capsule.b[1] += shift;
        }
        for light in &mut json.lights {
            light.position[1] += shift;
        }
        for aperture in &mut json.apertures {
            aperture.min[1] += shift;
            aperture.max[1] += shift;
        }
        for terrace in &mut json.terraces {
            terrace.from += shift;
            terrace.to += shift;
        }
    }
    let mut panels: Vec<Panel> = json
        .panels
        .iter()
        .map(|panel| panel_from_json(panel, &json.pages))
        .collect();
    layer_coplanar(&mut panels, json.room.min, json.room.max);
    for terrace in &json.terraces {
        let dx = terrace.end[0] - terrace.start[0];
        let dz = terrace.end[1] - terrace.start[1];
        let length = (dx * dx + dz * dz).sqrt();
        if length < 1.0e-4 {
            continue;
        }
        let count = ((terrace.to - terrace.from).abs() / crate::nav::STEP_HEIGHT)
            .ceil()
            .max(1.0) as usize;
        let run = length / count as f32;
        let (ux, uz) = (dx / length, dz / length);
        // Perpendicular across the centreline; width is the slab's breadth.
        let (px, pz) = (-uz * terrace.width * 0.5, ux * terrace.width * 0.5);
        for index in 0..count {
            let near = index as f32 * run;
            let far = (index + 1) as f32 * run;
            let top =
                terrace.from + (terrace.to - terrace.from) * (index + 1) as f32 / count as f32;
            let corners = [
                (
                    terrace.start[0] + ux * near + px,
                    terrace.start[1] + uz * near + pz,
                ),
                (
                    terrace.start[0] + ux * near - px,
                    terrace.start[1] + uz * near - pz,
                ),
                (
                    terrace.start[0] + ux * far + px,
                    terrace.start[1] + uz * far + pz,
                ),
                (
                    terrace.start[0] + ux * far - px,
                    terrace.start[1] + uz * far - pz,
                ),
            ];
            let min_x = corners
                .iter()
                .map(|corner| corner.0)
                .fold(f32::INFINITY, f32::min);
            let max_x = corners
                .iter()
                .map(|corner| corner.0)
                .fold(f32::NEG_INFINITY, f32::max);
            let min_z = corners
                .iter()
                .map(|corner| corner.1)
                .fold(f32::INFINITY, f32::min);
            let max_z = corners
                .iter()
                .map(|corner| corner.1)
                .fold(f32::NEG_INFINITY, f32::max);
            panels.push(panel_from_json(&PanelJson {
                min: [min_x, terrace.from, min_z],
                max: [max_x, top, max_z],
                albedo: terrace.albedo,
                emission: terrace.emission,
                accent: terrace.accent,
                pattern: terrace.pattern,
                form: 0,
                form_scale: 0.0,
                form_depth: 0.0,
                form_anisotropy: 0.0,
                metallic: 0.0,
                roughness: None,
                transmission: 0.0,
                ior: default_ior(),
                dispersion: 0.0,
                density: default_density(),
                absorption: [0.0; 3],
                style_provenance: None,
                sample: None,
            }, &json.pages));
        }
    }
    let lights = json
        .lights
        .iter()
        .map(|light| RoomLight {
            position: light.position,
            color: light.color,
            intensity: light.intensity,
            radius: light.radius,
            shadows: true,
            ..Default::default()
        })
        .collect();
    // One body, one carrier. A silhouette is unfolded into a figure; its support
    // capsule would then stand inside that figure as a column, so the figure
    // replaces it. A body with no silhouette keeps its column as its appearance.
    let unfolded: std::collections::HashSet<usize> = json
        .actors
        .iter()
        .filter(|actor| !actor.mask.is_empty())
        .map(|actor| actor.id)
        .collect();
    let mut scene = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: json.camera.position,
            yaw: json.camera.yaw,
            pitch: json.camera.pitch,
            fov_deg: json.camera.fov_deg,
        },
        room_min: json.room.min,
        room_max: json.room.max,
        lights,
        panels,
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: json.options.fxaa.unwrap_or(true),
            no_shell: json.options.no_shell.unwrap_or(false),
            scene_base: json.options.scene_base.unwrap_or(false),
            gi_albedo: json.options.gi_albedo.unwrap_or(0.7),
            ambient: json.options.ambient.unwrap_or([0.025, 0.025, 0.03]),
            grain: json.options.grain.unwrap_or(0.0),
            field_gain: json.options.field_gain.unwrap_or(1.0),
            gi_threshold: 0.002,
            volumetric: json.options.volumetric.unwrap_or(true),
            exposure: json.options.exposure.unwrap_or(0.75),
            display_gain: json.options.display_gain.unwrap_or(1.0),
            bloom: json.options.bloom.unwrap_or(true),
            bloom_strength: json.options.bloom_strength.unwrap_or(0.35),
            dither: json.options.dither.unwrap_or(1.0),
            shadow_light_budget: json.options.shadow_light_budget.unwrap_or(4),
            textures: json.options.textures.unwrap_or(true),
            surface_relief: json.options.surface_relief.unwrap_or(true),
            surface_relief_gain: json.options.surface_relief_gain.unwrap_or(1.0),
            caustics: json.options.caustics.unwrap_or(true),
            metal_reflections: json.options.metal_reflections.unwrap_or(true),
            taa: json.options.taa.unwrap_or(false),
            occupancy: json
                .occupancy
                .map(|grid| Occupancy { cell: grid.cell, words: grid.words }),
            ..RoomOptions::default()
        },
        spheres: json
            .spheres
            .iter()
            .map(|sphere| rheo_dzog_render::room::Sphere {
                center: sphere.center,
                radius: sphere.radius,
                material: rheo_dzog::material::MaterialSection {
                    albedo: sphere.albedo,
                    emission: sphere.emission,
                    roughness: sphere.roughness,
                    metallic: sphere.metallic,
                    transmission: sphere.transmission,
                    ior: sphere.ior,
                    dispersion: sphere.dispersion,
                    density: sphere.density,
                    absorption: sphere.absorption,
                    ..Default::default()
                },
                surface: (sphere.surface_amplitude.abs() > 1.0e-6).then_some(
                    rheo_dzog::optics::SurfaceDetail {
                        axis: sphere.surface_axis,
                        amplitude: sphere.surface_amplitude.clamp(-0.4, 0.4),
                        frequency: sphere.surface_frequency.max(0.0),
                        phase: sphere.surface_phase,
                    },
                ),
            })
            .collect(),
        capsules: json
            .capsules
            .iter()
            .filter(|capsule| !capsule.body.is_some_and(|id| unfolded.contains(&id)))
            .map(|capsule| {
                let mut body = rheo_dzog_render::room::Capsule::new(
                    capsule.a,
                    capsule.b,
                    capsule.radius,
                    capsule.color,
                    capsule.emission,
                );
                body.radius_b = if capsule.radius_b > 0.0 {
                    capsule.radius_b
                } else {
                    capsule.radius
                };
                body.blend = capsule.blend;
                body.relief = capsule.relief;
                body.material.metallic = capsule.metallic;
                if let Some(roughness) = capsule.roughness {
                    body.material.roughness = roughness;
                }
                body.material.form = rheo_dzog::material::MaterialForm {
                    kind: capsule.form,
                    depth: capsule.form_depth,
                    scale: capsule.form_scale,
                    anisotropy: capsule.form_anisotropy,
                };
                body
            })
            .collect(),
        side_room: None,
        portal: None,
        sectors: vec![(json.room.min, json.room.max)],
        portals: json
            .apertures
            .iter()
            .filter_map(|aperture| {
                let axis = match aperture.axis.as_str() {
                    "x" => rheo_dzog_render::room::PortalAxis::X,
                    "y" => rheo_dzog_render::room::PortalAxis::Y,
                    "z" => rheo_dzog_render::room::PortalAxis::Z,
                    _ => return None,
                };
                Some(rheo_dzog_render::room::Portal {
                    min: aperture.min,
                    max: aperture.max,
                    openness: 1.0,
                    axis,
                })
            })
            .collect(),
        sky: json.sky.as_ref().map(|sky| {
            let default = rheo_dzog_render::room::Sky::default();
            rheo_dzog_render::room::Sky {
                sun_direction: sky.sun_direction.unwrap_or(default.sun_direction),
                sun_color: sky.sun_color.unwrap_or(default.sun_color),
                sun_intensity: sky.sun_intensity.unwrap_or(default.sun_intensity),
                radiance_scale: sky.radiance_scale.unwrap_or(1.0),
                horizon_color: sky.horizon_color.unwrap_or(default.horizon_color),
                zenith_color: sky.zenith_color.unwrap_or(default.zenith_color),
                ground_color: sky.ground_color.unwrap_or(default.ground_color),
                haze: sky.haze.unwrap_or(default.haze),
            }
        }),
        terrain: None,
        page_snapshot: None,
    };
    config.render.apply_to_room_options(&mut scene.options);
    // V7 relight lens: override the seed's sun so the same scene can be rendered
    // under a moved sun. `RHEO_SUN_DIR=x,y,z` (world direction) or azimuth+alt
    // in degrees `RHEO_SUN_AZ`, `RHEO_SUN_ALT` (elevation). A diagnostic, not a
    // second light law.
    if let Some(sky) = scene.sky.as_mut() {
        if let Some(dir) = config.diagnostic.sun_dir {
            sky.sun_direction = dir;
        }
        let (az, alt) = (config.diagnostic.sun_az, config.diagnostic.sun_alt);
        if let (Some(az), Some(alt)) = (az, alt) {
            let (az, alt) = (az.to_radians(), alt.to_radians());
            sky.sun_direction = [
                az.cos() * alt.cos(),
                alt.sin(),
                az.sin() * alt.cos(),
            ];
        }
    }
    // Observed bodies: unfold each from its mask and stand it on its track.
    // The body joins the scene's capsules, so every render path (still,
    // session, level) draws the same placed actor.
    if !json.actors.is_empty() {
        let frame_size = json
            .observed
            .as_ref()
            .and_then(|observed| observed.frame_size)
            .unwrap_or([320, 200]);
        // An actor with a world track is placed by its track, and only by it.
        // The screen-projection path is for actors that have no world support;
        // running both drew every tracked actor twice, and the second body was
        // the unfolded silhouette itself -- a faceted mass over the figure.
        let placed: Vec<ActorJson> = json
            .actors
            .iter()
            .filter(|actor| actor.world.is_none())
            .cloned()
            .collect();
        let bodies = actor_bodies(&scene, &placed, frame_size, &config.actor);
        for (position, spec, _) in &bodies {
            let dx = scene.camera.position[0] - position[0];
            let dz = scene.camera.position[2] - position[2];
            let yaw = dx.atan2(dz);
            scene
                .capsules
                .extend(enemy_body(*position, yaw, 0.0, 0.0, 0.0, 0.0, spec));
        }
    }
    // A world actor that carries a silhouette gets the same unfold as a screen
    // actor: the mask is a body, not a pillow of grey. This is the actor path
    // applied to a world support -- no world panel, no billboard quad.
    for actor in &json.actors {
        let Some(world) = actor.world.as_ref() else { continue };
        let mask = &actor.mask;
        if mask.is_empty() {
            continue;
        }
        let side = (mask.len() as f64).sqrt().round() as u32;
        if side < 8 || (side * side) as usize != mask.len() {
            continue;
        }
        let observed_pixels = actor_pixels(actor, side);
        let sampled = observed_pixels.clone().unwrap_or_else(|| {
            mask.iter()
                .map(|m| if *m > 0.5 { [0.55, 0.50, 0.45] } else { [0.10, 0.10, 0.12] })
                .collect()
        });
        // The figure's own bounds give the aspect. A square grid holding a tall
        // figure projects into a tall box, so without this every body is measured
        // fat and every hypothesis is scored in the wrong frame.
        let Some((mask, rgb, grid_w, grid_h)) =
            trim_to_bounds(mask, &sampled, side as usize)
        else {
            continue;
        };
        let input = HologramInput {
            grid_w,
            grid_h,
            aspect: grid_h as f32 / grid_w as f32,
            mask,
            rgb,
            is_item: actor.kind.as_deref() == Some("item"),
            depth: None,
            depth_provenance: None,
        };
        // The field is not assumed. Five generative hypotheses -- a medial
        // unfold, a parametric humanoid, an orb, a sculpted holon, a fractal
        // holon -- are projected against the observed silhouette and scored; the
        // winner is the actor's form and every loser is recorded. A single-view
        // mask can only say so much, so what it endorses is kept and what it does
        // not is not invented on top.
        let solved = solve_hologram(&input, UnfoldOptions::default());
        let winner = format!("{:?}", solved.winner);
        let score = solved.score;
        let solved_candidates = solved.candidates.clone();
        let result = solved.result;
        let Some(point) = world.track.first() else { continue };
        let position = point.position;
        let dx = scene.camera.position[0] - position[0];
        let dz = scene.camera.position[2] - position[2];
        let yaw = dx.atan2(dz);
        // Form is the build the silhouette fits, the palette is the observation,
        // and the magnitude is the measurement. The plan is a shape at its own unit
        // height, so it is scaled until the body it projects spans the height the
        // cue measured -- no prior is needed to know by how much.
        let measured_plan = result.spec.plan.clone();
        let mut spec = result.spec;
        // An observed palette is radiance, not reflectance: the crop was already
        // lit when it was photographed. Using it as albedo lights the figure a
        // second time -- the uniform rendered at 0.75 display where the footage's
        // own grey is 0.39. The factor is that relation, taken in the display
        // curve the renderer applies (gain 2.33, encode), not a taste.
        const RADIANCE_TO_ALBEDO: f32 = 0.24;
        for channel in [
            &mut spec.skin,
            &mut spec.dark,
            &mut spec.bone,
            &mut spec.armor,
            &mut spec.eye,
        ] {
            for value in channel.iter_mut() {
                *value *= RADIANCE_TO_ALBEDO;
            }
        }
        // A palette the plan states is the observation of its own crop, so it
        // replaces the hologram's (which is a wall when the crop went wrong).
        if let Some(p) = PLAN_PALETTE.lock().ok().and_then(|slot| *slot) {
            let albedo = |i: usize| [p[i] * RADIANCE_TO_ALBEDO, p[i + 1] * RADIANCE_TO_ALBEDO, p[i + 2] * RADIANCE_TO_ALBEDO];
            spec.skin = albedo(0);
            spec.dark = albedo(3);
            spec.bone = albedo(6);
            spec.armor = albedo(9);
            spec.eye = albedo(12);
        }
        // Form is composed, not chosen. The anatomy is inference -- one view
        // cannot see depth, the far limbs, or what stands behind -- so the plan
        // is the humanoid. The proportions are observation: the silhouette's own
        // width at each height refines that plan. A single-view silhouette is a
        // poor basis for *topology* (a blob scores well) but a good basis for
        // *width*, which is what it actually measures.
        spec.plan = actor_plan();
        let inferred = spec.plan.clone();
        let fit = if config.legacy.no_fit == Some(true) {
            crate::body::SilhouetteFit {
                height: 0.0,
                bands: 0,
                clamped: 0,
            }
        } else {
            crate::body::fit_to_silhouette(
                &mut spec.plan,
                &input.mask,
                input.grid_w as usize,
                input.grid_h as usize,
            )
        };
        // A mask that demands more than the anatomy can bend is not this body's
        // silhouette. The fit is refused, not averaged: the anatomy is inference
        // and the disagreement is reported, so a crop of something else cannot
        // dress itself as the actor.
        let mut fitted = fit.height;
        if fit.bands > 0 && fit.clamped * 2 > fit.bands {
            spec.plan = inferred;
            fitted = 0.0;
            if config.actor.debug == Some(true) {
                eprintln!(
                    "  silhouette refused: {}/{} bands beyond the anatomy",
                    fit.clamped, fit.bands
                );
            }
        }
        if config.actor.solve == Some(true) {
            // A diagnostic: the silhouette's own winning hypothesis, kept so the
            // measured alternative can be inspected rather than argued about.
            spec.plan = measured_plan;
        }
        let spans = |spec: &crate::body::CreatureSpec| {
            let parts = enemy_body(position, yaw, 0.0, 0.0, 0.0, 0.0, spec);
            let top = parts
                .iter()
                .map(|c| c.a[1].max(c.b[1]) + c.radius)
                .fold(f32::NEG_INFINITY, f32::max);
            let bottom = parts
                .iter()
                .map(|c| c.a[1].min(c.b[1]) - c.radius)
                .fold(f32::INFINITY, f32::min);
            top - bottom
        };
        // A fixed point, not a tuned constant: the projection does not scale
        // every length by `scale` alike (radii are metres), so one correction is
        // not exact. Iterate until the projected body is the measured height.
        for _ in 0..8 {
            let span = spans(&spec);
            if span <= 0.05 || world.height <= 0.05 {
                break;
            }
            let next = (spec.scale * world.height / span).clamp(0.25, 4.0);
            if (next - spec.scale).abs() < 1e-3 {
                break;
            }
            spec.scale = next;
        }
        if let Ok(mut slot) = ACTOR_SPEC.lock() {
            *slot = Some(spec.clone());
        }
        let body = if config.actor.nocap == Some(true) {
            Vec::new()
        } else {
            enemy_body(position, yaw, 0.0, 0.0, 0.0, 0.0, &spec)
        };
        if config.actor.head_debug == Some(true) {
            for capsule in body.iter().filter(|c| c.a[1] > 1.9 || c.b[1] > 1.9) {
                eprintln!(
                    "  head capsule a {:?} r {:.3} b {:?} rb {:.3} blend {:.3}",
                    capsule.a.map(|v| (v * 1000.0).round() / 1000.0),
                    capsule.radius,
                    capsule.b.map(|v| (v * 1000.0).round() / 1000.0),
                    capsule.radius_b,
                    capsule.blend
                );
            }
        }
        if config.actor.debug == Some(true) {
            let top = body.iter().map(|c| c.b[1]).fold(f32::NEG_INFINITY, f32::max);
            let bottom = body.iter().map(|c| c.a[1]).fold(f32::INFINITY, f32::min);
            eprintln!(
                "actor: {} capsules at {:?}, y {bottom:.2}..{top:.2}, scale {:.2}",
                body.len(),
                position,
                spec.scale
            );
            eprintln!(
                "  winner {winner} score {score:.3} silhouette {:.3} segments {} fitted height {fitted:.2}",
                result.silhouette_iou, result.segments
            );
            let mut candidates = solved_candidates.clone();
            candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
            for candidate in &candidates {
                eprintln!(
                    "    {:?} score {:.3} iou {:.3} edge {:.3} colour {:.3} segments {}",
                    candidate.strategy,
                    candidate.score,
                    candidate.silhouette_iou,
                    candidate.edge_iou,
                    candidate.color_mae,
                    candidate.segments
                );
            }
            eprintln!(
                "  pixels {} skin {:?} dark {:?} armor {:?} bone {:?}",
                if observed_pixels.is_some() { "observed" } else { "fallback" },
                spec.skin.map(|v| (v * 100.0).round() / 100.0),
                spec.dark.map(|v| (v * 100.0).round() / 100.0),
                spec.armor.map(|v| (v * 100.0).round() / 100.0),
                spec.bone.map(|v| (v * 100.0).round() / 100.0),
            );
        }
        scene.capsules.extend(body);
    }
    // Isolation switches: each removes exactly one light path so a gate gap can be
    // assigned to a path instead of remaining unattributed. Diagnostics, not tuning.
    if config.legacy.no_lamp == Some(true) {
        scene.lights.clear();
    }
    if config.legacy.no_sun == Some(true) {
        scene.sky = None;
    }
    // A world scene may exceed the renderer's fixed arrays; the window player
    // culls it to a resident band. Everything else validates at load.
    if config.window.scene_window != Some(true) {
        scene.validate()?;
    }
    Ok(scene)
}

/// Derive a schematic room from a relation graph.
///
/// The ground node is required. The roof is the lowest horizontal plane above
/// the floor. Vertical half-spaces clip a 12 m schematic footprint. Missing
/// axes use that footprint, and the result is labelled schematic by the menu.
/// This is not a reconstruction; it is a lawful reading of the measured
/// relations.
pub fn scene_from_relations(relations: &[u8], poses: Option<&[u8]>) -> Result<RoomScene, String> {
    let graph: RelationGraph =
        serde_json::from_slice(relations).map_err(|error| format!("relations: {error}"))?;
    let gravity_length = (graph.gravity[0] * graph.gravity[0]
        + graph.gravity[1] * graph.gravity[1]
        + graph.gravity[2] * graph.gravity[2])
        .sqrt();
    if gravity_length < 1.0e-6 {
        return Err("relations: zero gravity".into());
    }
    let gravity = [
        graph.gravity[0] / gravity_length,
        graph.gravity[1] / gravity_length,
        graph.gravity[2] / gravity_length,
    ];
    if gravity[1].abs() < 0.9 {
        return Err("relations: room builder needs gravity near +Y".into());
    }
    let ground_index = graph.ground.ok_or("relations: no ground node")?;
    let ground = graph
        .nodes
        .get(ground_index)
        .ok_or("relations: ground index out of range")?;
    if ground.class != PlaneClass::Horizontal {
        return Err("relations: ground node is not horizontal".into());
    }
    let floor_y = -ground.offset * ground.normal[1];
    let roof_y = graph
        .nodes
        .iter()
        .filter(|node| {
            node.class == PlaneClass::Horizontal
                && node.camera_side < 0.0
                && -node.offset * node.normal[1] > floor_y + 0.5
        })
        .map(|node| -node.offset * node.normal[1])
        .min_by(f32::total_cmp)
        .unwrap_or(floor_y + 3.2);
    let centers: Vec<[f32; 3]> = poses
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
        .map(|value| {
            let cameras = value
                .get("cameras")
                .and_then(|cameras| cameras.as_array())
                .or_else(|| value.as_array());
            cameras
                .into_iter()
                .flatten()
                .filter_map(|camera| {
                    let center = camera.get("center")?.as_array()?;
                    Some([
                        center.first()?.as_f64()? as f32,
                        center.get(1)?.as_f64()? as f32,
                        center.get(2)?.as_f64()? as f32,
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let center = if centers.is_empty() {
        let point = [
            -ground.offset * ground.normal[0],
            floor_y,
            -ground.offset * ground.normal[2],
        ];
        point
    } else {
        let sum = centers.iter().fold([0.0f32; 3], |mut sum, center| {
            sum[0] += center[0];
            sum[1] += center[1];
            sum[2] += center[2];
            sum
        });
        [
            sum[0] / centers.len() as f32,
            floor_y,
            sum[2] / centers.len() as f32,
        ]
    };
    let walls: Vec<&rheo_relations::PlaneNode> = graph
        .nodes
        .iter()
        .filter(|node| node.class == PlaneClass::Vertical)
        .collect();
    let mut min = [center[0] - 10.0, floor_y, center[2] - 10.0];
    let mut max = [center[0] + 10.0, roof_y, center[2] + 10.0];
    let mut count = 0usize;
    let mut sampled_min = [f32::INFINITY; 3];
    let mut sampled_max = [f32::NEG_INFINITY; 3];
    let mut x = center[0] - 10.0;
    while x <= center[0] + 10.0 {
        let mut z = center[2] - 10.0;
        while z <= center[2] + 10.0 {
            let inside = walls.iter().all(|wall| {
                let side = if wall.camera_side >= 0.0 { 1.0 } else { -1.0 };
                side * (wall.normal[0] * x
                    + wall.normal[1] * floor_y
                    + wall.normal[2] * z
                    + wall.offset)
                    >= -0.05
            });
            if inside {
                count += 1;
                sampled_min[0] = sampled_min[0].min(x);
                sampled_min[2] = sampled_min[2].min(z);
                sampled_max[0] = sampled_max[0].max(x);
                sampled_max[2] = sampled_max[2].max(z);
            }
            z += 0.25;
        }
        x += 0.25;
    }
    if count >= 16 && !walls.is_empty() {
        min[0] = sampled_min[0];
        min[2] = sampled_min[2];
        max[0] = sampled_max[0];
        max[2] = sampled_max[2];
    }
    if max[0] - min[0] < 1.0 || max[2] - min[2] < 1.0 {
        return Err("relations: derived footprint is degenerate".into());
    }
    let center = [
        0.5 * (min[0] + max[0]),
        0.5 * (min[1] + max[1]),
        0.5 * (min[2] + max[2]),
    ];
    // The panels sit inside the room AABB by one epsilon; placing them exactly
    // on the boundary z-fights with the field boundary and flickers in motion.
    let room_min = [min[0] - 0.05, floor_y - 0.05, min[2] - 0.05];
    let room_max = [max[0] + 0.05, roof_y + 0.05, max[2] + 0.05];
    let mut panels = Vec::new();
    let albedo = [0.52, 0.47, 0.40];
    panels.push(Panel::new(
        [min[0], floor_y, min[2]],
        [max[0], floor_y + 0.05, max[2]],
        PanelKind::Plain,
        albedo,
        albedo,
        0.0,
    ));
    panels.push(Panel::new(
        [min[0], roof_y - 0.05, min[2]],
        [max[0], roof_y, max[2]],
        PanelKind::Plain,
        [0.62, 0.60, 0.56],
        [0.62, 0.60, 0.56],
        0.0,
    ));
    for (a, b) in [
        ([min[0], floor_y, min[2]], [min[0] + 0.05, roof_y, max[2]]),
        ([max[0] - 0.05, floor_y, min[2]], [max[0], roof_y, max[2]]),
        ([min[0], floor_y, min[2]], [max[0], roof_y, min[2] + 0.05]),
        ([min[0], floor_y, max[2] - 0.05], [max[0], roof_y, max[2]]),
    ] {
        panels.push(Panel::new(a, b, PanelKind::Plain, albedo, albedo, 0.0));
    }
    let scene = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [center[0], floor_y + 1.6, max[2] - 0.8],
            yaw: std::f32::consts::PI,
            pitch: -0.05,
            fov_deg: 62.0,
        },
        room_min,
        room_max,
        lights: vec![RoomLight {
            position: [center[0], roof_y - 0.3, center[2]],
            color: [1.0, 0.92, 0.78],
            intensity: 30.0,
            radius: 0.25,
            shadows: true,
            ..Default::default()
        }],
        panels,
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: true,
            gi_albedo: 0.7,
            gi_threshold: 0.002,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![(room_min, room_max)],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    scene.validate()?;
    Ok(scene)
}

/// Continuous control: throttle, lateral strafe, and turn rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct Control {
    pub forward: f32,
    pub strafe: f32,
    pub turn: f32,
}

/// Radial deadzone with a linear response outside it.
pub fn analog_axis(value: f32, deadzone: f32) -> f32 {
    let value = value.clamp(-1.0, 1.0);
    let deadzone = deadzone.clamp(0.0, 0.95);
    if value.abs() <= deadzone {
        0.0
    } else {
        (value.abs() - deadzone) / (1.0 - deadzone) * value.signum()
    }
}

fn control_delta(yaw: f32, control: Control, speed: f32, dt: f32) -> [f32; 3] {
    let direction = [yaw.sin(), 0.0, yaw.cos()];
    let right = [direction[2], 0.0, -direction[0]];
    [
        (direction[0] * control.forward + right[0] * control.strafe) * speed * dt,
        0.0,
        (direction[2] * control.forward + right[2] * control.strafe) * speed * dt,
    ]
}

/// One controlled actor: position on the floor, yaw, and a rendered capsule.
#[derive(Clone, Debug)]
pub struct SessionActor {
    pub position: [f32; 3],
    pub yaw: f32,
    pub radius: f32,
    pub distance: f32,
    pub speed: f32,
}

impl SessionActor {
    pub fn spawn(scene: &RoomScene) -> Self {
        // The authored camera is an observer; the body starts under it. One
        // observer idempotent, not a second spawn point.
        let x = scene.camera.position[0].clamp(scene.room_min[0] + 0.35, scene.room_max[0] - 0.35);
        let z = scene.camera.position[2].clamp(scene.room_min[2] + 0.35, scene.room_max[2] - 0.35);
        Self {
            position: [x, scene_floor_at(scene, x, z), z],
            yaw: scene.camera.yaw,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        }
    }

    pub fn capsule(&self) -> Capsule {
        Capsule::new(
            [self.position[0], self.position[1] + 0.9, self.position[2]],
            [self.position[0], self.position[1] + 1.45, self.position[2]],
            self.radius,
            [0.85, 0.32, 0.18],
            0.0,
        )
    }

    pub fn follow_camera(&self, scene: &RoomScene) -> RoomCamera {
        let forward = [self.yaw.sin(), 0.0, self.yaw.cos()];
        let mut position = [
            self.position[0] - forward[0] * 3.5,
            self.position[1] + 2.1,
            self.position[2] - forward[2] * 3.5,
        ];
        for axis in 0..3 {
            position[axis] =
                position[axis].clamp(scene.room_min[axis] + 0.25, scene.room_max[axis] - 0.25);
        }
        let (bob, sway) = self.gait_offsets();
        let right = [forward[2], 0.0, -forward[0]];
        position[1] += bob;
        position[0] += right[0] * sway;
        position[2] += right[2] * sway;
        let target = [self.position[0], self.position[1] + 1.1, self.position[2]];
        let delta = [
            target[0] - position[0],
            target[1] - position[1],
            target[2] - position[2],
        ];
        let horizontal = (delta[0] * delta[0] + delta[2] * delta[2]).sqrt();
        RoomCamera {
            position,
            yaw: delta[0].atan2(delta[2]),
            pitch: (delta[1] / horizontal.max(1.0e-3)).atan(),
            fov_deg: scene.camera.fov_deg,
        }
    }

    /// Gait phase is a function of distance traveled, not a per-object timer.
    pub fn gait_phase(&self) -> f32 {
        const STRIDE_M: f32 = 1.4;
        (self.distance / STRIDE_M * std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU)
    }

    fn gait_offsets(&self) -> (f32, f32) {
        let amount = (self.speed / 2.0).clamp(0.0, 1.0);
        let phase = self.gait_phase();
        (
            0.025 * amount * (2.0 * phase).sin(),
            0.012 * amount * phase.sin(),
        )
    }

    /// First-person observer at eye height, with the same gait offsets.
    pub fn first_person_camera(&self, scene: &RoomScene) -> RoomCamera {
        let actor = crate::config::env_patch().actor;
        self.first_person_camera_with_config(scene, &actor)
    }

    pub fn first_person_camera_with_config(
        &self,
        scene: &RoomScene,
        actor: &crate::config::ActorConfig,
    ) -> RoomCamera {
        let forward = [self.yaw.sin(), 0.0, self.yaw.cos()];
        let right = [forward[2], 0.0, -forward[0]];
        let (bob, sway) = self.gait_offsets();
        let eye_y = actor
            .camera_y
            .unwrap_or(self.position[1] + 1.6 + bob);
        let position = [
            (self.position[0] + right[0] * sway)
                .clamp(scene.room_min[0] + 0.25, scene.room_max[0] - 0.25),
            eye_y,
            (self.position[2] + right[2] * sway)
                .clamp(scene.room_min[2] + 0.25, scene.room_max[2] - 0.25),
        ];
        RoomCamera {
            position,
            yaw: self.yaw,
            // A body's gaze is level. The authored camera's pitch is the pose the
            // seed was built from (here -0.68 rad, the tilted up axis of the
            // capture), not the direction a player walks.
            pitch: 0.0,
            fov_deg: scene.camera.fov_deg,
        }
    }

    /// Move with the one clock; `turn` is radians per second.
    pub fn step(&mut self, scene: &RoomScene, forward: f32, turn: f32, dt: f32) {
        let walk = crate::config::env_walk();
        self.step_config(scene, forward, turn, dt, &walk);
    }

    pub fn step_config(
        &mut self,
        scene: &RoomScene,
        forward: f32,
        turn: f32,
        dt: f32,
        walk: &crate::config::WalkConfig,
    ) {
        self.step_control_config(
            scene,
            Control {
                forward,
                strafe: 0.0,
                turn,
            },
            dt,
            walk,
        );
    }

    pub fn step_control(&mut self, scene: &RoomScene, control: Control, dt: f32) {
        let walk = crate::config::env_walk();
        self.step_control_config(scene, control, dt, &walk);
    }

    pub fn step_control_config(
        &mut self,
        scene: &RoomScene,
        control: Control,
        dt: f32,
        walk: &crate::config::WalkConfig,
    ) {
        self.yaw += control.turn * dt;
        let control = Control {
            forward: control.forward.clamp(-1.0, 1.0),
            strafe: control.strafe.clamp(-1.0, 1.0),
            turn: control.turn,
        };
        let max_speed = walk.speed.unwrap_or(DEFAULT_WALK_SPEED).max(0.1);
        let fixed_step = walk.autowalk_step;
        let (speed, dt) = match fixed_step {
            Some(step) => (1.0, step),
            None => (max_speed, dt),
        };
        self.speed = (control.forward.hypot(control.strafe) * speed).min(speed);
        let delta = control_delta(self.yaw, control, speed, dt);
        let before = self.position;
        let current_floor = self.position[1];
        swept_move(
            &mut self.position,
            delta,
            scene.room_min,
            scene.room_max,
            self.radius + 0.05,
        );
        if walk.no_collision != Some(true) {
            resolve_panels(
                &mut self.position,
                self.radius + 0.05,
                current_floor,
                &scene.panels,
            );
        }
        self.position[1] = step_floor(
            scene.room_min[1],
            current_floor,
            self.position[0],
            self.position[2],
            &scene.panels,
        );
        if let Some(floor) = walk.floor {
            self.position[1] = floor[0];
        }
        self.distance += ((self.position[0] - before[0]).powi(2)
            + (self.position[2] - before[2]).powi(2))
        .sqrt();
    }

    /// Spawn the body on the one field support: nearest walkable cell to the
    /// authored observer, foot on the measured floor.
    pub fn spawn_on_support(
        scene: &RoomScene,
        support: &crate::nav::FieldSupport,
        yaw: f32,
    ) -> Self {
        let (sx, sz) = if support.spawn[0] != 0.0 || support.spawn[2] != 0.0 {
            (support.spawn[0], support.spawn[2])
        } else {
            (scene.camera.position[0], scene.camera.position[2])
        };
        let mut best: Option<(usize, usize, f32)> = None;
        for iz in 0..support.height {
            for ix in 0..support.width {
                if !support.walkable[iz * support.width + ix] {
                    continue;
                }
                let x = support.min_x + (ix as f32 + 0.5) * support.cell;
                let z = support.min_z + (iz as f32 + 0.5) * support.cell;
                let d = (x - sx).hypot(z - sz);
                if best.map_or(true, |(_, _, bd)| d < bd) {
                    best = Some((ix, iz, d));
                }
            }
        }
        let (x, z) = match best {
            Some((ix, iz, _)) => (
                support.min_x + (ix as f32 + 0.5) * support.cell,
                support.min_z + (iz as f32 + 0.5) * support.cell,
            ),
            None => (sx, sz),
        };
        Self {
            position: [x, support.ground_at(x, z).unwrap_or(support.floor_y), z],
            yaw: if support.spawn_yaw != 0.0 { support.spawn_yaw } else { yaw },
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        }
    }

    /// Move on the field support: the walkable mask is the collision; the
    /// floor is the measured plane. No seed panel is consulted.
    pub fn step_control_on_support(
        &mut self,
        support: &crate::nav::FieldSupport,
        control: Control,
        dt: f32,
    ) {
        let walk = crate::config::env_walk();
        self.step_control_on_support_config(support, control, dt, &walk);
    }

    pub fn step_control_on_support_config(
        &mut self,
        support: &crate::nav::FieldSupport,
        control: Control,
        dt: f32,
        walk: &crate::config::WalkConfig,
    ) {
        let actor = crate::config::env_patch().actor;
        self.step_control_on_support_typed_config(support, control, dt, walk, &actor);
    }

    pub fn step_control_on_support_typed_config(
        &mut self,
        support: &crate::nav::FieldSupport,
        control: Control,
        dt: f32,
        walk: &crate::config::WalkConfig,
        actor_config: &crate::config::ActorConfig,
    ) {
        self.yaw += control.turn * dt;
        let control = Control {
            forward: control.forward.clamp(-1.0, 1.0),
            strafe: control.strafe.clamp(-1.0, 1.0),
            turn: control.turn,
        };
        let max_speed = walk.speed.unwrap_or(DEFAULT_WALK_SPEED).max(0.1);
        let fixed_step = walk.autowalk_step;
        let (speed, dt) = match fixed_step {
            Some(step) => (1.0, step),
            None => (max_speed, dt),
        };
        self.speed = (control.forward.hypot(control.strafe) * speed).min(speed);
        let delta = control_delta(self.yaw, control, speed, dt);
        let (x, z) = (self.position[0], self.position[2]);
        // The support is a ground function, not a plane: a body can mount a
        // tread within one step and cannot mount a wall taller than one. The
        // same quantum descends, so an edge is not a fall.
        let foot = support.ground_at(x, z).unwrap_or(self.position[1]);
        let ok = |px: f32, pz: f32| {
            support.walkable_at(px, pz)
                && support
                    .ground_at(px, pz)
                    .is_some_and(|ground| (ground - foot).abs() <= crate::nav::STEP_HEIGHT)
        };
        if actor_config.debug == Some(true) {
            eprintln!(
                "actor step pos {:?} yaw {:.3} control {:?} delta {:?} ok {}",
                self.position,
                self.yaw,
                control,
                delta,
                ok(x + delta[0], z + delta[2])
            );
        }
        let (mut nx, mut nz) = (x, z);
        if ok(x + delta[0], z + delta[2]) {
            nx = x + delta[0];
            nz = z + delta[2];
        } else if ok(x + delta[0], z) {
            nx = x + delta[0];
        } else if ok(x, z + delta[2]) {
            nz = z + delta[2];
        } else {
            self.speed = 0.0;
        }
        let before = self.position;
        // The ground is per-cell: a stair or raised tier lifts the actor.
        let ground = support.ground_at(nx, nz).unwrap_or(support.floor_y);
        self.position = [nx, ground, nz];
        self.distance += ((self.position[0] - before[0]).powi(2)
            + (self.position[1] - before[1]).powi(2)
            + (self.position[2] - before[2]).powi(2))
        .sqrt();
    }

    /// Eye above the measured floor along the support's up direction (the
    /// reconstruction world is Y-down: floor - down*eye).
    pub fn first_person_camera_on_support(
        &self,
        scene: &RoomScene,
        support: &crate::nav::FieldSupport,
        eye: f32,
    ) -> RoomCamera {
        // Height and pitch follow the nearest recorded view (the footage's
        // own gaze at this place); yaw is the player's.
        let nearest = support.capture.iter().min_by(|a, b| {
            (a.0[0] - self.position[0]).hypot(a.0[2] - self.position[2])
                .total_cmp(&(b.0[0] - self.position[0]).hypot(b.0[2] - self.position[2]))
        });
        // Eye height follows the actor's own ground, not the base floor: a
        // raised tier must lift the camera with the body.
        let (_, pitch) = match nearest {
            Some((_, _, p)) => (0.0, *p),
            None => (0.0, 0.0),
        };
        let y = self.position[1] - support.down_y * eye;
        let _ = nearest;
        RoomCamera {
            position: [self.position[0], y, self.position[2]],
            yaw: self.yaw,
            pitch,
            fov_deg: scene.camera.fov_deg,
        }
    }
}

/// Push the actor out of vertical panels by the smallest horizontal overlap.
/// This is the collision relation that makes a partitioned room a room, not a
/// painted background. Thin steps prevent tunneling; the one clock owns it.
pub(crate) fn resolve_panels(
    position: &mut [f32; 3],
    radius: f32,
    floor: f32,
    panels: &[rheo_dzog_render::room::Panel],
) {
    let body_low = floor + 0.2;
    // The same vertical quantum as the field: grazing a soffit at head height
    // is passing under it, not a wall.
    let body_high = floor + BODY_HEIGHT - crate::nav::SURFACE_QUANTUM;
    for panel in panels {
        // Same law as `NavField`'s clearance: a panel whose bottom is at or
        // above the head is overhead (a lintel, a platform top), never a wall.
        // The strict `>` let an exactly-head-height slab fence the aperture in
        // collision while the field already walked through it.
        if is_floor_panel(panel)
            || panel.max[1] <= floor + STEP_HEIGHT
            || panel.max[1] < body_low
            || panel.min[1] >= body_high
        {
            continue;
        }
        let min_x = panel.min[0] - radius;
        let max_x = panel.max[0] + radius;
        let min_z = panel.min[2] - radius;
        let max_z = panel.max[2] + radius;
        if position[0] <= min_x
            || position[0] >= max_x
            || position[2] <= min_z
            || position[2] >= max_z
        {
            continue;
        }
        let left = position[0] - min_x;
        let right = max_x - position[0];
        let back = position[2] - min_z;
        let front = max_z - position[2];
        let nearest = left.min(right).min(back).min(front);
        if nearest == left {
            position[0] = min_x;
        } else if nearest == right {
            position[0] = max_x;
        } else if nearest == back {
            position[2] = min_z;
        } else {
            position[2] = max_z;
        }
    }
}

fn panel_contains(
    position: [f32; 3],
    floor: f32,
    panels: &[rheo_dzog_render::room::Panel],
) -> bool {
    panels.iter().any(|panel| {
        panel.min[1] <= position[1]
            && panel.max[1] >= position[1]
            && position[0] >= panel.min[0]
            && position[0] <= panel.max[0]
            && position[2] >= panel.min[2]
            && position[2] <= panel.max[2]
            && panel.max[1] > floor + 0.1
    })
}

/// How far a body reaches for a support: one arm's length.
const PICKUP_REACH: f32 = 1.2;

/// Authored scene points may name an upper level; snap them to the highest
/// surface within this reach of the room floor.
const SURFACE_REACH: f32 = 2.0;

fn is_floor_panel(panel: &rheo_dzog_render::room::Panel) -> bool {
    panel.max[1] - panel.min[1] <= 0.12
}

fn floor_at(base: f32, x: f32, z: f32, panels: &[rheo_dzog_render::room::Panel]) -> f32 {
    panels
        .iter()
        .filter(|panel| {
            panel.max[1] <= base + SURFACE_REACH
                && x >= panel.min[0]
                && x <= panel.max[0]
                && z >= panel.min[2]
                && z <= panel.max[2]
        })
        .map(|panel| panel.max[1])
        .fold(base, f32::max)
}

fn step_floor(
    base: f32,
    current: f32,
    x: f32,
    z: f32,
    panels: &[rheo_dzog_render::room::Panel],
) -> f32 {
    // Highest support within one step of the current foot, or the base floor.
    // Folding from the base lets the actor descend stairs and platform edges.
    panels
        .iter()
        .filter(|panel| {
            panel.max[1] <= current + STEP_HEIGHT
                && x >= panel.min[0]
                && x <= panel.max[0]
                && z >= panel.min[2]
                && z <= panel.max[2]
        })
        .map(|panel| panel.max[1])
        .fold(base, f32::max)
}

/// Floor height under a world position, using thin horizontal platform panels.
pub fn scene_floor_at(scene: &RoomScene, x: f32, z: f32) -> f32 {
    floor_at(scene.room_min[1], x, z, &scene.panels)
}

/// Action attached to an interactable object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Toggle,
    Cycle,
    Pickup,
    Door,
    Exit,
}

/// Positions for the generic key → door → enemy → exit mission.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MissionLayout {
    pub key: [f32; 3],
    pub door: [f32; 3],
    pub enemy: [f32; 3],
    pub exit: [f32; 3],
}

/// One interactable object: proximity plus an explicit action changes state.
#[derive(Clone, Debug)]
pub struct Interactable {
    pub position: [f32; 3],
    pub radius: f32,
    pub action: ActionKind,
    pub state: u32,
    pub span: f32,
}

impl Interactable {
    /// The interaction set is the world's own supports. A body the world names an
    /// item is a thing to take, at its own support; a world that names none has
    /// nothing to take, and the observer's generic devices stand in only then.
    pub fn from_supports(supports: &[[f32; 3]]) -> Option<Vec<Self>> {
        if supports.is_empty() {
            return None;
        }
        Some(
            supports
                .iter()
                .map(|position| Self {
                    position: [position[0], position[1], position[2]],
                    radius: PICKUP_REACH,
                    action: ActionKind::Pickup,
                    state: 0,
                    span: 0.0,
                })
                .collect(),
        )
    }

    /// The world's supports when it names any, otherwise the observer's devices.
    pub fn for_world(scene: &RoomScene, supports: &[[f32; 3]]) -> Vec<Self> {
        Self::from_supports(supports).unwrap_or_else(|| Self::generic_interactables(scene))
    }

    /// A world with no named support gets the observer's own devices.
    pub fn spawn_all(scene: &RoomScene) -> Vec<Self> {
        Self::for_world(scene, &[])
    }

    /// The observer's own devices for a world that names no support: a switch, a
    /// cycle, a second switch, a pickup and a door, at room-relative stations.
    fn generic_interactables(scene: &RoomScene) -> Vec<Self> {
        let cx = 0.5 * (scene.room_min[0] + scene.room_max[0]);
        let cz = 0.5 * (scene.room_min[2] + scene.room_max[2]);
        let floor = scene.room_min[1];
        vec![
            Self {
                position: [cx, floor, cz - 1.5],
                radius: 1.5,
                action: ActionKind::Toggle,
                state: 0,
                span: 0.0,
            },
            Self {
                position: [cx + 2.2, floor, cz],
                radius: 1.4,
                action: ActionKind::Cycle,
                state: 0,
                span: 0.0,
            },
            Self {
                position: [cx - 2.2, floor, cz + 1.2],
                radius: 1.4,
                action: ActionKind::Toggle,
                state: 0,
                span: 0.0,
            },
            Self {
                position: [cx + 0.8, floor, cz - 3.0],
                radius: 1.4,
                action: ActionKind::Pickup,
                state: 0,
                span: 0.0,
            },
            Self {
                position: [cx, floor, cz - 2.0],
                radius: 1.5,
                action: ActionKind::Door,
                state: 0,
                span: 1.2,
            },
        ]
    }

    /// Generic mission layout scaled to the room: near key, centre door,
    /// far enemy and exit. One relation set, no per-level branch.
    pub fn mission_layout(scene: &RoomScene) -> MissionLayout {
        let cx = 0.5 * (scene.room_min[0] + scene.room_max[0]);
        let cz = 0.5 * (scene.room_min[2] + scene.room_max[2]);
        let floor = scene.room_min[1];
        let width = scene.room_max[0] - scene.room_min[0];
        let depth = scene.room_max[2] - scene.room_min[2];
        let key = [cx - 0.25 * width, floor, cz + 0.15 * depth];
        let door = [cx, floor, cz - 0.05 * depth];
        let enemy = [cx + 0.12 * width, floor, cz - 0.30 * depth];
        let exit = [cx, floor, cz - 0.44 * depth];
        MissionLayout {
            key: [key[0], scene_floor_at(scene, key[0], key[2]), key[2]],
            door: [door[0], scene_floor_at(scene, door[0], door[2]), door[2]],
            enemy: [
                enemy[0],
                scene_floor_at(scene, enemy[0], enemy[2]),
                enemy[2],
            ],
            exit: [exit[0], scene_floor_at(scene, exit[0], exit[2]), exit[2]],
        }
    }

    pub fn spawn_mission(scene: &RoomScene, anchors: &MissionAnchors) -> Vec<Self> {
        let mut layout = Self::mission_layout(scene);
        for (slot, anchor) in [
            (&mut layout.key, anchors.key),
            (&mut layout.door, anchors.door),
            // The enemy is evidence too: a bundle that names it places it, and a
            // bundle that names none has none (see the combat gate below).
            (&mut layout.enemy, anchors.enemy),
            (&mut layout.exit, anchors.exit),
        ] {
            if let Some(p) = anchor {
                *slot = [p[0], scene_floor_at(scene, p[0], p[2]), p[2]];
            }
        }
        vec![
            Self {
                position: layout.key,
                radius: 1.3,
                action: ActionKind::Pickup,
                state: 0,
                span: 0.0,
            },
            Self {
                position: layout.door,
                radius: 1.5,
                action: ActionKind::Door,
                state: 2,
                span: anchors.door_span.unwrap_or(2.2),
            },
            Self {
                position: layout.exit,
                radius: 1.0,
                action: ActionKind::Exit,
                state: 0,
                span: 0.0,
            },
        ]
    }

    /// A door leaf is a row of slats, not one rod. It slides sideways when
    /// open; the collision plane is the same interactable state.
    pub fn capsules(&self, base: [f32; 3], motion: DoorMotion) -> Vec<Capsule> {
        // A pickup is not a second object beside the world's own: the world placed
        // it, and taking it removes that capsule. A door and a switch are state
        // the world does not carry on its own, so they are projected here.
        if matches!(self.action, ActionKind::Pickup | ActionKind::Door) {
            // A pickup is the world's own object; a door is a leaf the frame loop
            // places as a slab in its aperture. Neither is a row of capsules.
            return Vec::new();
        }
        if self.action != ActionKind::Door {
            return vec![self.capsule()];
        }
        let open = self.state % 2 == 1;
        let (offset_x, offset_y) = if open {
            match motion {
                DoorMotion::Slide => (self.span * 1.3, 0.0),
                DoorMotion::Lift => (0.0, self.span * 1.1),
            }
        } else {
            (0.0, 0.0)
        };
        let color = if open {
            [base[0] + 0.05, base[1] + 0.08, base[2] + 0.05]
        } else {
            base
        };
        (0..9)
            .map(|slat| {
                let x =
                    self.position[0] - self.span * 0.5 + slat as f32 * self.span / 8.0 + offset_x;
                Capsule::new(
                    [x, self.position[1] + 0.1 + offset_y, self.position[2]],
                    [x, self.position[1] + 2.1 + offset_y, self.position[2]],
                    0.18,
                    color,
                    0.25,
                )
            })
            .collect()
    }

    pub fn capsule(&self) -> Capsule {
        let (color, emission) = match self.action {
            ActionKind::Toggle => {
                if self.state % 2 == 0 {
                    ([0.20, 0.45, 1.0], 0.0)
                } else {
                    ([1.0, 0.55, 0.15], 1.4)
                }
            }
            ActionKind::Cycle => match self.state % 3 {
                0 => ([0.20, 0.45, 1.0], 0.4),
                1 => ([0.25, 0.95, 0.45], 0.9),
                _ => ([1.0, 0.30, 0.55], 1.3),
            },
            ActionKind::Pickup => {
                if self.state == 0 {
                    ([0.70, 0.50, 0.10], 0.3)
                } else {
                    ([0.3, 0.3, 0.3], 0.0)
                }
            }
            ActionKind::Door => {
                if self.state % 2 == 1 {
                    ([0.15, 0.85, 0.35], 0.6)
                } else if self.state == 2 {
                    ([0.45, 0.10, 0.10], 0.0)
                } else {
                    ([0.85, 0.15, 0.15], 0.0)
                }
            }
            ActionKind::Exit => {
                if self.state == 0 {
                    ([0.20, 0.90, 0.75], 1.0)
                } else {
                    ([0.95, 0.95, 0.95], 2.0)
                }
            }
        };
        let offset = if self.action == ActionKind::Door && self.state % 2 == 1 {
            1.4
        } else {
            0.0
        };
        // A pickup is a small object on the floor, not a waist-high monolith.
        // The shape follows the action relation, not the item name.
        let (low, high, radius) = if self.action == ActionKind::Pickup {
            (0.45, 0.72, 0.10)
        } else {
            (0.4, 1.1, 0.16)
        };
        Capsule::new(
            [
                self.position[0] + offset,
                self.position[1] + low,
                self.position[2],
            ],
            [
                self.position[0] + offset,
                self.position[1] + high,
                self.position[2],
            ],
            radius,
            color,
            emission,
        )
    }

    pub fn near(&self, actor: &SessionActor) -> bool {
        let dx = actor.position[0] - self.position[0];
        let dz = actor.position[2] - self.position[2];
        // Reach is a body column, not a footprint: the object must lie between
        // one step below the feet and head height. Flat scenes sit at dy = 0.
        let dy = self.position[1] - actor.position[1];
        (dx * dx + dz * dz).sqrt() <= self.radius && dy >= -STEP_HEIGHT && dy <= BODY_HEIGHT
    }

    pub fn label(&self) -> &'static str {
        match self.action {
            ActionKind::Toggle => "TOGGLE",
            ActionKind::Cycle => "CYCLE",
            ActionKind::Pickup => "PICKUP",
            ActionKind::Door if self.state == 2 => "LOCKED",
            ActionKind::Door => "DOOR",
            ActionKind::Exit => "EXIT",
        }
    }

    pub fn apply(&mut self) {
        self.try_apply(true);
    }

    /// Apply the relation; a state-2 door needs the key (inventory).
    pub fn try_apply(&mut self, has_key: bool) -> bool {
        if self.action == ActionKind::Door && self.state == 2 {
            if !has_key {
                return false;
            }
            self.state = 1;
            return true;
        }
        self.state = self.state.wrapping_add(1);
        true
    }

    pub fn active(&self) -> bool {
        self.state > 0
    }

    /// Collected pickups leave the rendered set but stay in the relation list.
    pub fn visible(&self) -> bool {
        !(self.action == ActionKind::Pickup && self.state > 0)
    }
}

/// A closed door blocks crossing its z plane within its x span.
pub fn door_block(actor: &mut SessionActor, interactables: &[Interactable]) {
    if let Some(door) = interactables
        .iter()
        .find(|object| object.action == ActionKind::Door)
        && door.state % 2 == 0
        && (actor.position[0] - door.position[0]).abs() <= door.span
        && actor.position[2] < door.position[2] + 0.35
    {
        actor.position[2] = door.position[2] + 0.35;
    }
}

#[derive(Clone, Debug)]
pub struct SessionBot {
    pub target: usize,
    pub done: Vec<bool>,
    pub cooldown: u32,
    pub interactions: u32,
}

impl SessionBot {
    pub fn new(count: usize) -> Self {
        Self {
            target: 0,
            done: vec![false; count],
            cooldown: 0,
            interactions: 0,
        }
    }

    pub fn step(
        &mut self,
        actor: &mut SessionActor,
        interactables: &mut [Interactable],
        scene: &RoomScene,
        dt: f32,
    ) -> bool {
        if self.cooldown > 0 {
            self.cooldown -= 1;
        }
        if self.done.iter().all(|done| *done) || interactables.is_empty() {
            return false;
        }
        if self.target >= interactables.len() || self.done[self.target] {
            self.target = (0..interactables.len())
                .filter(|index| !self.done[*index])
                .min_by(|left, right| {
                    let distance = |index: usize| {
                        let dx = actor.position[0] - interactables[index].position[0];
                        let dz = actor.position[2] - interactables[index].position[2];
                        dx * dx + dz * dz
                    };
                    distance(*left).total_cmp(&distance(*right))
                })
                .unwrap_or(0);
        }
        if let Some((door_index, door)) = interactables
            .iter()
            .enumerate()
            .find(|(_, object)| object.action == ActionKind::Door)
            && door.state % 2 == 0
            && let Some(target) = interactables.get(self.target)
            && target.position[2] < door.position[2]
            && actor.position[2] > door.position[2]
        {
            self.target = door_index;
        }
        let target = &interactables[self.target];
        let dx = target.position[0] - actor.position[0];
        let dz = target.position[2] - actor.position[2];
        let distance = (dx * dx + dz * dz).sqrt();
        let desired = dx.atan2(dz);
        let mut error = desired - actor.yaw;
        while error > std::f32::consts::PI {
            error -= std::f32::consts::TAU;
        }
        while error < -std::f32::consts::PI {
            error += std::f32::consts::TAU;
        }
        let turn = (error * 2.5).clamp(-1.0, 1.0);
        let forward = if error.abs() > 0.8 { 0.25 } else { 1.0 };
        actor.step(scene, forward, turn, dt);
        if distance <= target.radius * 0.8 && self.cooldown == 0 {
            interactables[self.target].apply();
            self.done[self.target] = true;
            self.interactions += 1;
            self.cooldown = 8;
            return true;
        }
        false
    }
}

/// Mission controller: key → locked door → enemy → exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionPhase {
    Key,
    Door,
    Enemy,
    Exit,
    Done,
}

impl MissionPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Key => "KEY",
            Self::Door => "DOOR",
            Self::Enemy => "ENEMY",
            Self::Exit => "EXIT",
            Self::Done => "DONE",
        }
    }
}

#[derive(Clone, Debug)]
pub struct MissionBot {
    pub phase: MissionPhase,
    pub interactions: u32,
    pub done: bool,
    field: Option<crate::nav::NavField>,
    field_goal: Option<[f32; 3]>,
}

impl MissionBot {
    pub fn new() -> Self {
        Self {
            phase: MissionPhase::Key,
            interactions: 0,
            done: false,
            field: None,
            field_goal: None,
        }
    }

    fn seek(
        &mut self,
        actor: &mut SessionActor,
        target: [f32; 3],
        stop: f32,
        scene: &RoomScene,
        dt: f32,
    ) {
        let dx = target[0] - actor.position[0];
        let dz = target[2] - actor.position[2];
        let distance = (dx * dx + dz * dz).sqrt();
        let desired = dx.atan2(dz);
        let mut error = desired - actor.yaw;
        while error > std::f32::consts::PI {
            error -= std::f32::consts::TAU;
        }
        while error < -std::f32::consts::PI {
            error += std::f32::consts::TAU;
        }
        let forward = if distance > stop && error.abs() < 0.8 {
            1.0
        } else if distance > stop {
            0.25
        } else {
            0.0
        };
        actor.step_control(
            scene,
            Control {
                forward,
                strafe: 0.0,
                turn: (error * 2.5).clamp(-1.0, 1.0),
            },
            dt,
        );
    }

    /// Follow a short lookahead trace of the potential, not the local cell.
    /// The trace bends around a doorway before the body reaches the corner.
    fn seek_field(
        &mut self,
        actor: &mut SessionActor,
        target: [f32; 3],
        stop: f32,
        scene: &RoomScene,
        dt: f32,
    ) {
        let stale = self.field_goal.map_or(true, |goal| {
            (goal[0] - target[0]).hypot(goal[2] - target[2]) > 0.5
        });
        if stale || self.field.is_none() {
            self.field = crate::nav::NavField::new(
                scene.room_min,
                scene.room_max,
                &scene.panels,
                target,
                actor.radius + 0.05,
                STEP_HEIGHT,
            );
            self.field_goal = Some(target);
        }
        // Steer along the potential's own descent, not at a far lookahead.
        // A lookahead point can orbit a convex corner (the body cuts the
        // corner, the field bends back, the target swings behind it) and its
        // blocked fallback aims straight through the wall. One descent step is
        // a local relation the collision can slide along.
        let probe = match self
            .field
            .as_ref()
            .and_then(|field| field.direction_from(actor.position, field.potential()))
        {
            Some(dir) => [
                actor.position[0] + dir[0] * 0.6,
                actor.position[1],
                actor.position[2] + dir[2] * 0.6,
            ],
            None => target,
        };
        let dx = probe[0] - actor.position[0];
        let dz = probe[2] - actor.position[2];
        let distance = (dx * dx + dz * dz).sqrt();
        let desired = dx.atan2(dz);
        let mut error = desired - actor.yaw;
        while error > std::f32::consts::PI {
            error -= std::f32::consts::TAU;
        }
        while error < -std::f32::consts::PI {
            error += std::f32::consts::TAU;
        }
        let target_distance = (target[0] - actor.position[0]).hypot(target[2] - actor.position[2]);
        let forward = if target_distance > stop && error.abs() < 0.8 {
            1.0
        } else if target_distance > stop {
            0.25
        } else {
            0.0
        };
        actor.step_control(
            scene,
            Control {
                forward,
                strafe: 0.0,
                turn: (error * 2.5).clamp(-1.0, 1.0),
            },
            dt,
        );
        let _ = distance;
    }

    pub fn step(
        &mut self,
        actor: &mut SessionActor,
        interactables: &mut [Interactable],
        combat: &mut Combat,
        scene: &RoomScene,
        dt: f32,
    ) {
        if self.done {
            return;
        }
        let key_active = interactables
            .iter()
            .any(|object| object.action == ActionKind::Pickup && object.active());
        match self.phase {
            MissionPhase::Key => {
                if let Some(index) = interactables
                    .iter()
                    .position(|object| object.action == ActionKind::Pickup && !object.active())
                {
                    let radius = interactables[index].radius;
                    if interactables[index].near(actor) {
                        interactables[index].try_apply(true);
                        self.interactions += 1;
                        self.phase = MissionPhase::Door;
                    } else {
                        // The potential routes around walls and through an
                        // aperture; the follower is its own descent step.
                        let target = interactables[index].position;
                        self.seek_field(actor, target, radius * 0.8, scene, dt);
                    }
                } else {
                    self.phase = MissionPhase::Door;
                }
                combat.tick(actor, scene, dt);
            }
            MissionPhase::Door => {
                if let Some(index) = interactables
                    .iter()
                    .position(|object| object.action == ActionKind::Door)
                {
                    if interactables[index].state % 2 == 1 {
                        self.phase = MissionPhase::Enemy;
                    } else if interactables[index].near(actor) {
                        if interactables[index].try_apply(key_active) {
                            self.interactions += 1;
                            self.phase = MissionPhase::Enemy;
                        }
                    } else {
                        let target = interactables[index].position;
                        if crate::nav::clear_segment(
                            actor.position,
                            target,
                            &scene.panels,
                            actor.radius + 0.04,
                        ) {
                            self.seek(actor, target, 1.2, scene, dt);
                        } else {
                            self.seek_field(actor, target, 1.2, scene, dt);
                        }
                    }
                } else {
                    self.phase = MissionPhase::Enemy;
                }
                combat.tick(actor, scene, dt);
            }
            MissionPhase::Enemy => {
                // An open door is a traversable relation. When the target is
                // beyond it and the body is off the opening, aim for the
                // opening before the target; the collision then slides along
                // the jamb instead of pinning the body to it.
                let pass_through = interactables.iter().find(|object| {
                    object.action == ActionKind::Door
                        && object.state % 2 == 1
                        && (actor.position[2] - object.position[2])
                            * (combat.enemy_position[2] - object.position[2])
                            < 0.0
                        && (actor.position[0] - object.position[0]).abs()
                            > object.span * 0.5 - actor.radius
                });
                if let Some(door) = pass_through {
                    self.seek(actor, door.position, 0.45, scene, dt);
                    combat.tick(actor, scene, dt);
                    return;
                }
                let target = combat.enemy_position;
                let direct = crate::nav::clear_segment(
                    actor.position,
                    target,
                    &scene.panels,
                    actor.radius + 0.04,
                );
                if direct || combat.distance(actor) <= 1.2 {
                    combat.bot_step(actor, scene, dt);
                } else {
                    self.seek_field(actor, target, 1.2, scene, dt);
                    combat.tick(actor, scene, dt);
                    if combat.distance(actor) < 8.0 {
                        combat.fire(actor);
                    }
                }
                if combat.enemy_health <= 0 {
                    self.phase = MissionPhase::Exit;
                }
            }
            MissionPhase::Exit => {
                if let Some(index) = interactables
                    .iter()
                    .position(|object| object.action == ActionKind::Exit)
                {
                    if interactables[index].near(actor) {
                        interactables[index].try_apply(true);
                        self.interactions += 1;
                        self.phase = MissionPhase::Done;
                        self.done = true;
                    } else {
                        let target = interactables[index].position;
                        let direct = (target[1] - actor.position[1]).abs() <= STEP_HEIGHT
                            && crate::nav::clear_segment(
                                actor.position,
                                target,
                                &scene.panels,
                                actor.radius + 0.04,
                            );
                        if direct {
                            self.seek(actor, target, 0.4, scene, dt);
                        } else {
                            self.seek_field(actor, target, 0.4, scene, dt);
                        }
                    }
                } else {
                    self.done = true;
                    self.phase = MissionPhase::Done;
                }
                combat.tick(actor, scene, dt);
            }
            MissionPhase::Done => self.done = true,
        }
    }
}

/// Straight-moving bolt: one support, one clock, no per-game branch.
#[derive(Clone, Debug)]
pub struct Projectile {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub life: f32,
    pub damage: i32,
    pub hostile: bool,
}

impl Projectile {
    pub fn new(position: [f32; 3], velocity: [f32; 3]) -> Self {
        Self {
            position,
            velocity,
            life: 2.0,
            damage: 1,
            hostile: false,
        }
    }

    pub fn hostile(position: [f32; 3], velocity: [f32; 3]) -> Self {
        Self {
            hostile: true,
            ..Self::new(position, velocity)
        }
    }

    pub fn advance(&mut self, dt: f32) {
        for axis in 0..3 {
            self.position[axis] += self.velocity[axis] * dt;
        }
        self.life -= dt;
    }

    pub fn hits(&self, enemy: [f32; 3], radius: f32) -> bool {
        let dx = self.position[0] - enemy[0];
        let dy = self.position[1] - enemy[1];
        let dz = self.position[2] - enemy[2];
        dx * dx + dy * dy + dz * dz <= radius * radius
    }
}

/// A bolt is a moving emitter: the same light record as a lamp, placed on the
/// projectile each frame. Colour follows the shot relation, not a weapon.
pub fn projectile_light(bolt: &Projectile) -> RoomLight {
    let color = if bolt.hostile {
        [1.0, 0.15, 0.10]
    } else {
        [1.0, 0.85, 0.25]
    };
    RoomLight {
        position: bolt.position,
        color,
        intensity: 0.6,
        radius: 2.0,
        shadows: false,
        ..RoomLight::default()
    }
}

/// One weapon family record: viewmodel proportions, fire cadence and shot
/// relation. The renderer and combat read data, never a per-weapon branch.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct WeaponSpec {
    pub label: String,
    pub receiver: f32,
    pub barrel: f32,
    pub muzzle: f32,
    pub body: [f32; 3],
    pub accent: [f32; 3],
    pub cooldown: u32,
    pub damage: i32,
    pub speed: f32,
    pub pellets: usize,
    pub spread: f32,
    #[serde(default = "default_view_side")]
    pub view_side: f32,
    #[serde(default = "default_view_height")]
    pub view_height: f32,
    /// Inward cant of the first-person model, radians. Zero keeps the world
    /// weapon aligned with the aim.
    #[serde(default)]
    pub view_cant: f32,
    /// Data-only construction parts. Empty keeps the default three-capsule
    /// relation; a style may shape a stock, barrel, pump and hands.
    #[serde(default)]
    pub parts: Vec<WeaponPart>,
    /// Rounds available when the weapon is equipped. One trigger pull spends
    /// one round, however many pellets it throws.
    #[serde(default = "default_ammo")]
    pub ammo: i32,
}

fn default_ammo() -> i32 {
    999
}

/// One weapon part in hand-local metres: side, up, forward. The capsule spans
/// `offset` to `offset + extent`; no part names a weapon family.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct WeaponPart {
    pub offset: [f32; 3],
    pub extent: [f32; 3],
    pub radius: f32,
    pub color: [f32; 3],
    #[serde(default)]
    pub emission: f32,
}

fn default_view_side() -> f32 {
    0.25
}

fn default_view_height() -> f32 {
    1.2
}

/// Default arsenal for an authored scene. A bundle `style` section replaces
/// this table; the engine carries no game-specific choice.
pub fn default_weapons() -> Vec<WeaponSpec> {
    vec![
        WeaponSpec {
            label: "PULSE".into(),
            receiver: 0.22,
            barrel: 0.35,
            muzzle: 0.040,
            body: [0.18, 0.19, 0.21],
            accent: [0.10, 0.85, 0.40],
            cooldown: 15,
            damage: 1,
            speed: 8.0,
            pellets: 1,
            spread: 0.0,
            view_side: 0.22,
            view_height: 1.38,
            view_cant: 0.0,
            parts: vec![
                WeaponPart {
                    offset: [0.0, -0.105, -0.015],
                    extent: [0.0, -0.095, 0.020],
                    radius: 0.030,
                    color: [0.16, 0.15, 0.14],
                    emission: 0.0,
                },
                WeaponPart {
                    offset: [0.0, 0.0, 0.020],
                    extent: [0.0, 0.0, 0.200],
                    radius: 0.028,
                    color: [0.18, 0.19, 0.21],
                    emission: 0.0,
                },
                WeaponPart {
                    offset: [0.0, 0.010, 0.200],
                    extent: [0.0, 0.006, 0.220],
                    radius: 0.014,
                    color: [0.22, 0.23, 0.25],
                    emission: 0.0,
                },
                WeaponPart {
                    offset: [0.0, 0.034, 0.120],
                    extent: [0.0, 0.012, 0.030],
                    radius: 0.009,
                    color: [0.10, 0.85, 0.40],
                    emission: 0.8,
                },
                WeaponPart {
                    offset: [0.0, -0.004, 0.070],
                    extent: [0.0, 0.0, 0.060],
                    radius: 0.021,
                    color: [0.10, 0.85, 0.40],
                    emission: 0.6,
                },
            ],
            ammo: 999,
        },
        WeaponSpec {
            label: "SCATTER".into(),
            receiver: 0.18,
            barrel: 0.24,
            muzzle: 0.080,
            body: [0.30, 0.22, 0.14],
            accent: [1.0, 0.45, 0.10],
            cooldown: 36,
            damage: 1,
            speed: 7.0,
            pellets: 3,
            spread: 0.060,
            view_side: 0.22,
            view_height: 1.38,
            view_cant: 0.0,
            parts: Vec::new(),
            ammo: 999,
        },
    ]
}

/// Weapon relation: a short hand-to-tip capsule that extends during an attack,
/// plus a muzzle flash at full extension. Driven by the combat phase, not a
/// per-object timer.
pub fn weapon_capsules_for(actor: &SessionActor, phase: f32, spec: &WeaponSpec) -> Vec<Capsule> {
    weapon_capsules_at(actor, phase, spec, 0.15, 0.5, 1.15, 0.0)
}

/// First-person viewmodel: the same weapon relation, closer to the eye, with
/// the style's inward cant so the barrel reads in profile.
pub fn viewmodel_capsules_for(actor: &SessionActor, phase: f32, spec: &WeaponSpec) -> Vec<Capsule> {
    weapon_capsules_at(
        actor,
        phase,
        spec,
        0.60,
        spec.view_side,
        spec.view_height,
        spec.view_cant,
    )
}

/// One hand/support point for the weapon relation. The viewmodel process and
/// the rendered capsules share this transform; no second support path exists.
pub(crate) fn weapon_hand_point(
    actor: &SessionActor,
    phase: f32,
    forward_offset: f32,
    side_offset: f32,
    height: f32,
    cant: f32,
) -> [f32; 3] {
    let phase = phase.clamp(0.0, 1.0);
    let yaw = actor.yaw + cant;
    let forward = [yaw.sin(), 0.0, yaw.cos()];
    let right = [forward[2], 0.0, -forward[0]];
    // Recoil is one relation: the whole weapon kicks back and lifts with the
    // fire phase, whether it is a pistol, a shotgun or a pulse rifle.
    let kick = 0.06 * phase;
    [
        actor.position[0] + right[0] * side_offset + forward[0] * (forward_offset - kick),
        actor.position[1] + height + 0.015 * phase,
        actor.position[2] + right[2] * side_offset + forward[2] * (forward_offset - kick),
    ]
}

fn weapon_capsules_at(
    actor: &SessionActor,
    phase: f32,
    spec: &WeaponSpec,
    forward_offset: f32,
    side_offset: f32,
    height: f32,
    cant: f32,
) -> Vec<Capsule> {
    let phase = phase.clamp(0.0, 1.0);
    let yaw = actor.yaw + cant;
    let forward = [yaw.sin(), 0.0, yaw.cos()];
    let right = [forward[2], 0.0, -forward[0]];
    let hand = weapon_hand_point(
        actor,
        phase,
        forward_offset,
        side_offset,
        height,
        cant,
    );
    if !spec.parts.is_empty() {
        let mut capsules = Vec::new();
        let mut muzzle_end = None;
        let mut furthest = f32::NEG_INFINITY;
        for part in &spec.parts {
            let a = [
                hand[0] + right[0] * part.offset[0] + forward[0] * part.offset[2],
                hand[1] + part.offset[1],
                hand[2] + right[2] * part.offset[0] + forward[2] * part.offset[2],
            ];
            let b = [
                a[0] + right[0] * part.extent[0] + forward[0] * part.extent[2],
                a[1] + part.extent[1],
                a[2] + right[2] * part.extent[0] + forward[2] * part.extent[2],
            ];
            capsules.push(Capsule::new(a, b, part.radius, part.color, part.emission));
            let end = part.offset[2] + part.extent[2];
            if end > furthest {
                furthest = end;
                muzzle_end = Some(b);
            }
        }
        if phase > 0.0
            && let Some(tip) = muzzle_end
        {
            capsules.push(Capsule::new(
                tip,
                [
                    tip[0] + forward[0] * 0.08,
                    tip[1],
                    tip[2] + forward[2] * 0.08,
                ],
                spec.muzzle + 0.08 * phase,
                spec.accent,
                3.0 * phase,
            ));
        }
        return capsules;
    }
    let receiver_end = [
        hand[0] + forward[0] * spec.receiver,
        hand[1],
        hand[2] + forward[2] * spec.receiver,
    ];
    let reach = spec.barrel * (0.55 + 0.45 * phase);
    let tip = [
        receiver_end[0] + forward[0] * reach,
        receiver_end[1] + 0.05 * phase,
        receiver_end[2] + forward[2] * reach,
    ];
    let mut capsules = vec![
        Capsule::new(receiver_end, tip, spec.muzzle * 0.85, spec.body, 0.0),
        Capsule::new(hand, receiver_end, 0.075, spec.body, 0.0),
        Capsule::new(
            [hand[0], hand[1] + 0.09, hand[2]],
            [receiver_end[0], receiver_end[1] + 0.09, receiver_end[2]],
            0.022,
            spec.accent,
            0.6,
        ),
    ];
    if phase > 0.0 {
        capsules.push(Capsule::new(
            tip,
            [
                tip[0] + forward[0] * 0.08,
                tip[1],
                tip[2] + forward[2] * 0.08,
            ],
            spec.muzzle + 0.08 * phase,
            spec.accent,
            3.0 * phase,
        ));
    }
    capsules
}

/// Hostile relation: an enemy capsule with health; contact damages the actor,
/// an explicit attack reduces enemy health.
#[derive(Clone, Debug)]
pub struct Combat {
    pub actor_health: i32,
    pub actor_max: i32,
    pub enemy_health: i32,
    pub enemy_max: i32,
    pub enemy_position: [f32; 3],
    pub enemy_yaw: f32,
    pub enemy_distance: f32,
    pub enemy_animation: f32,
    /// Remaining collapse time after a lethal hit; 0 is a settled corpse.
    pub enemy_death: f32,
    /// Hit flash on the same body; decays on the combat clock.
    pub enemy_pain: f32,
    /// Anchored guard: holds ground until the actor is close.
    pub enemy_hold: bool,
    pub weapons: Vec<WeaponSpec>,
    pub creature: CreatureSpec,
    /// Cached explicate sculpted mesh projected once from `creature` and
    /// skinned per frame with Clifford PGA motors.
    pub sculpted: Option<crate::sculpt::SculptedBody>,
    pub weapon: usize,
    pub attack_cooldown: u32,
    pub damage_cooldown: u32,
    pub enemy_fire_cooldown: u32,
    pub projectiles: Vec<Projectile>,
    pub projectile: bool,
    pub animation: f32,
    /// Rounds for the equipped weapon; the one resource the trigger spends.
    pub ammo: i32,
}

impl Combat {
    pub fn new(scene: &RoomScene) -> Self {
        Self {
            actor_health: 3,
            actor_max: 3,
            enemy_health: 3,
            enemy_max: 3,
            enemy_position: [
                0.5 * (scene.room_min[0] + scene.room_max[0]),
                scene.room_min[1],
                0.5 * (scene.room_min[2] + scene.room_max[2]) - 2.5,
            ],
            enemy_yaw: 0.0,
            enemy_distance: 0.0,
            enemy_animation: 0.0,
            enemy_death: 0.0,
            enemy_pain: 0.0,
            enemy_hold: false,
            weapons: default_weapons(),
            creature: CreatureSpec::default(),
            sculpted: None,
            weapon: 0,
            attack_cooldown: 0,
            damage_cooldown: 0,
            enemy_fire_cooldown: 0,
            projectiles: Vec::new(),
            projectile: false,
            animation: 0.0,
            ammo: default_weapons()[0].ammo,
        }
    }

    pub fn projectile(scene: &RoomScene) -> Self {
        let mut combat = Self::new(scene);
        combat.projectile = true;
        combat
    }

    /// Skin the explicate sculpted enemy mesh for the current frame using
    /// Clifford PGA motors (extracts once from `creature`, then <1 ms/frame).
    pub fn enemy_mesh(
        &mut self,
    ) -> (
        Vec<rheo_dzog_render::room::ObservedTriangle>,
        [f32; 3],
        [f32; 3],
    ) {
        if self.sculpted.is_none() {
            self.sculpted = Some(match self.creature.holon_tree.as_ref() {
                Some(tree) => tree.to_sculpted_body(40, 68, 38),
                None => {
                    let genome = crate::sculpt::FormGenome::infer_from_spec(&self.creature);
                    crate::sculpt::SculptedBody::from_genome(genome)
                }
            });
        }
        let body = self.sculpted.as_ref().unwrap();
        let phase =
            (self.enemy_distance / 1.4 * std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU);
        let death = if self.enemy_health > 0 {
            0.0
        } else {
            1.0 - self.enemy_death
        };
        let stride = if self.enemy_health > 0 && !self.enemy_hold {
            1.0
        } else {
            0.15
        };
        body.skin_to_triangles(
            self.enemy_position,
            self.enemy_yaw,
            phase,
            stride,
            self.enemy_animation,
            self.enemy_pain,
            death,
            1.0,
        )
    }

    pub fn enemy_capsules(&self, viewer: [f32; 3]) -> Vec<Capsule> {
        let phase =
            (self.enemy_distance / 1.4 * std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU);
        let death = if self.enemy_health > 0 {
            0.0
        } else {
            1.0 - self.enemy_death
        };
        let dx = viewer[0] - self.enemy_position[0];
        let dz = viewer[2] - self.enemy_position[2];
        let distance = (dx * dx + dz * dz).sqrt();
        crate::body::project_plan(
            &self.creature.plan,
            self.enemy_position,
            self.enemy_yaw,
            phase,
            self.enemy_animation,
            death,
            self.enemy_pain,
            &self.creature,
            distance,
        )
    }

    pub fn distance(&self, actor: &SessionActor) -> f32 {
        let dx = actor.position[0] - self.enemy_position[0];
        let dz = actor.position[2] - self.enemy_position[2];
        (dx * dx + dz * dz).sqrt()
    }

    pub fn attack(&mut self, actor: &SessionActor) -> bool {
        if self.enemy_health <= 0 || self.attack_cooldown > 0 || self.distance(actor) > 1.3 {
            return false;
        }
        self.enemy_health -= 1;
        self.enemy_pain = 1.0;
        if self.enemy_health <= 0 {
            self.enemy_death = 1.0;
        }
        self.attack_cooldown = 12;
        self.animation = 1.0;
        true
    }

    pub fn weapon(&self) -> &WeaponSpec {
        &self.weapons[self.weapon.min(self.weapons.len() - 1)]
    }

    pub fn select_weapon(&mut self, weapon: usize) {
        if !self.weapons.is_empty() {
            self.weapon = weapon.min(self.weapons.len() - 1);
            self.ammo = self.weapons[self.weapon].ammo;
        }
    }

    pub fn cycle_weapon(&mut self) {
        if !self.weapons.is_empty() {
            self.weapon = (self.weapon + 1) % self.weapons.len();
            self.ammo = self.weapons[self.weapon].ammo;
        }
    }

    /// Replace the default table and creature with bundle style data.
    pub fn set_style(&mut self, weapons: Vec<WeaponSpec>, creature: CreatureSpec) {
        if !weapons.is_empty() {
            self.weapons = weapons;
            self.weapon = self.weapon.min(self.weapons.len() - 1);
            self.ammo = self.weapons[self.weapon].ammo;
        }
        self.creature = creature;
        self.sculpted = None;
    }

    pub fn fire(&mut self, actor: &SessionActor) -> bool {
        if self.enemy_health <= 0 || self.attack_cooldown > 0 || self.ammo <= 0 {
            return false;
        }
        let spec = self.weapon().clone();
        self.ammo -= 1;
        for pellet in 0..spec.pellets {
            let centered = pellet as f32 - (spec.pellets as f32 - 1.0) * 0.5;
            let angle = actor.yaw + centered * spec.spread;
            let forward = [angle.sin(), 0.0, angle.cos()];
            let mut bolt = Projectile::new(
                [
                    actor.position[0] + forward[0] * 0.6,
                    actor.position[1] + 1.0,
                    actor.position[2] + forward[2] * 0.6,
                ],
                [forward[0] * spec.speed, 0.0, forward[2] * spec.speed],
            );
            bolt.damage = spec.damage;
            self.projectiles.push(bolt);
        }
        self.attack_cooldown = spec.cooldown;
        self.animation = 1.0;
        true
    }

    pub fn projectile_capsules(&self) -> Vec<Capsule> {
        self.projectiles
            .iter()
            .map(|bolt| {
                Capsule::new(
                    bolt.position,
                    [bolt.position[0], bolt.position[1] + 0.08, bolt.position[2]],
                    0.06,
                    if bolt.hostile {
                        [1.0, 0.15, 0.10]
                    } else {
                        [1.0, 0.85, 0.25]
                    },
                    2.0,
                )
            })
            .collect()
    }

    pub fn weapon_capsules(&self, actor: &SessionActor) -> Vec<Capsule> {
        weapon_capsules_for(actor, self.animation, self.weapon())
    }

    pub fn viewmodel_capsules(&self, actor: &SessionActor) -> Vec<Capsule> {
        viewmodel_capsules_for(actor, self.animation, self.weapon())
    }

    /// Hostile agent relation: close on the actor at a fixed speed, then
    /// contact damage is handled by the same tick. No per-object timer.
    pub fn enemy_step(&mut self, actor: &SessionActor, scene: &RoomScene, dt: f32) {
        if self.enemy_health <= 0 {
            return;
        }
        let dx = actor.position[0] - self.enemy_position[0];
        let dz = actor.position[2] - self.enemy_position[2];
        let distance = (dx * dx + dz * dz).sqrt();
        if distance > 1.0e-6 {
            self.enemy_yaw = dx.atan2(dz);
        }
        if distance < 8.0 && self.enemy_fire_cooldown == 0 && distance > 1.0e-6 {
            let velocity = [dx / distance * 5.0, 0.0, dz / distance * 5.0];
            self.projectiles.push(Projectile::hostile(
                [
                    self.enemy_position[0],
                    self.enemy_position[1] + 0.9,
                    self.enemy_position[2],
                ],
                velocity,
            ));
            self.enemy_fire_cooldown = 90;
            self.enemy_animation = 1.0;
        }
        if self.enemy_hold && distance > 2.5 {
            return;
        }
        if distance <= 1.0 || distance < 1.0e-6 {
            return;
        }
        let speed = 1.2 * dt;
        let delta = [dx / distance * speed, 0.0, dz / distance * speed];
        let mut position = self.enemy_position;
        swept_move(&mut position, delta, scene.room_min, scene.room_max, 0.25);
        resolve_panels(&mut position, 0.25, self.enemy_position[1], &scene.panels);
        position[1] = scene_floor_at(scene, position[0], position[2]);
        let moved = ((position[0] - self.enemy_position[0]).powi(2)
            + (position[2] - self.enemy_position[2]).powi(2))
        .sqrt();
        self.enemy_distance += moved;
        self.enemy_position = position;
    }

    /// One clock: projectiles, enemy contact, then cooldowns.
    pub fn tick(&mut self, actor: &SessionActor, scene: &RoomScene, dt: f32) {
        let enemy = [
            self.enemy_position[0],
            self.enemy_position[1] + 0.9,
            self.enemy_position[2],
        ];
        let actor_center = [
            actor.position[0],
            actor.position[1] + 0.9,
            actor.position[2],
        ];
        self.projectiles.retain_mut(|bolt| {
            bolt.advance(dt);
            if bolt.life <= 0.0
                || bolt.position[0] < scene.room_min[0]
                || bolt.position[0] > scene.room_max[0]
                || bolt.position[2] < scene.room_min[2]
                || bolt.position[2] > scene.room_max[2]
                || panel_contains(bolt.position, scene.room_min[1], &scene.panels)
            {
                return false;
            }
            if bolt.hostile {
                if bolt.hits(actor_center, 0.35) {
                    self.actor_health = (self.actor_health - bolt.damage).max(0);
                    self.damage_cooldown = 30;
                    return false;
                }
            } else if self.enemy_health > 0 && bolt.hits(enemy, 0.35) {
                self.enemy_health = (self.enemy_health - bolt.damage).max(0);
                self.enemy_pain = 1.0;
                if self.enemy_health <= 0 {
                    self.enemy_death = 1.0;
                }
                return false;
            }
            true
        });
        self.enemy_step(actor, scene, dt);
        self.animation = (self.animation - dt / 0.18).max(0.0);
        self.enemy_animation = (self.enemy_animation - dt / 0.24).max(0.0);
        self.enemy_death = (self.enemy_death - dt / 0.9).max(0.0);
        self.enemy_pain = (self.enemy_pain - dt / 0.22).max(0.0);
        if self.attack_cooldown > 0 {
            self.attack_cooldown -= 1;
        }
        if self.enemy_fire_cooldown > 0 {
            self.enemy_fire_cooldown -= 1;
        }
        if self.damage_cooldown > 0 {
            self.damage_cooldown -= 1;
        } else if self.enemy_health > 0 && self.distance(actor) < 1.0 {
            self.actor_health = (self.actor_health - 1).max(0);
            self.damage_cooldown = 30;
        }
    }

    /// Bot control: face the enemy, close in, attack in range.
    pub fn bot_step(&mut self, actor: &mut SessionActor, scene: &RoomScene, dt: f32) {
        if self.enemy_health <= 0 {
            return;
        }
        let dx = self.enemy_position[0] - actor.position[0];
        let dz = self.enemy_position[2] - actor.position[2];
        let desired = dx.atan2(dz);
        let mut error = desired - actor.yaw;
        while error > std::f32::consts::PI {
            error -= std::f32::consts::TAU;
        }
        while error < -std::f32::consts::PI {
            error += std::f32::consts::TAU;
        }
        let distance = self.distance(actor);
        let approach = if self.projectile {
            distance > 4.5
        } else {
            true
        };
        actor.step(
            scene,
            if approach { 1.0 } else { 0.0 },
            (error * 2.5).clamp(-1.0, 1.0),
            dt,
        );
        self.tick(actor, scene, dt);
        if self.projectile {
            if distance < 8.0 {
                self.fire(actor);
            }
        } else if distance < 1.2 {
            self.attack(actor);
        }
    }
}


/// Runtime ablation of any `RoomOptions` field, by environment: `RHEO_OPT_bloom=0`,
/// `RHEO_OPT_bloom_strength=0.05`. A diagnostic lens for finding which pass owns a
/// visible feature, so no per-scene edit and repack is needed. Never a product path.
/// Parsed through the typed config compatibility layer (`config.rs`).
#[allow(dead_code)]
fn apply_option_env(options: &mut RoomOptions) {
    crate::config::env_render().apply_to_room_options(options);
}

pub(crate) fn swept_move(
    position: &mut [f32; 3],
    delta: [f32; 3],
    min: [f32; 3],
    max: [f32; 3],
    radius: f32,
) {
    let mut t = 1.0f32;
    for axis in 0..3 {
        let low = min[axis] + radius;
        let high = max[axis] - radius;
        if delta[axis] > 1.0e-6 {
            t = t.min(((high - position[axis]) / delta[axis]).max(0.0));
        } else if delta[axis] < -1.0e-6 {
            t = t.min(((low - position[axis]) / delta[axis]).max(0.0));
        }
    }
    let t = t.clamp(0.0, 1.0);
    for axis in 0..3 {
        position[axis] =
            (position[axis] + delta[axis] * t).clamp(min[axis] + radius, max[axis] - radius);
    }
}


/// Fill alpha-0 observer pixels from the nearest alpha-1 observed neighbour,
/// then mark them opaque for the witness texture (inferred continuation of
/// surrounding measured radiance; direct playback keeps the source frame).
fn fill_observer_mask_rgb(img: &mut image::RgbaImage) {
    let width = img.width() as usize;
    let height = img.height() as usize;
    let count = width * height;
    let mut filled = vec![false; count];
    let mut queue = std::collections::VecDeque::new();
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let pixel = img.get_pixel(x as u32, y as u32);
            if pixel[3] >= 128 {
                filled[index] = true;
                queue.push_back(index);
            }
        }
    }
    // Multi-source BFS gives each masked pixel the nearest observed world
    // colour; distance ties resolve by the source pixel's row-major order.
    while let Some(index) = queue.pop_front() {
        let x = index % width;
        let y = index / width;
        let color = *img.get_pixel(x as u32, y as u32);
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                continue;
            }
            let ni = ny as usize * width + nx as usize;
            if filled[ni] {
                continue;
            }
            filled[ni] = true;
            img.put_pixel(nx as u32, ny as u32, image::Rgba([color[0], color[1], color[2], 255]));
            queue.push_back(ni);
        }
    }
}

/// Upload the bundle's depth-carrying views into the renderer's witness
/// arrays (colour resampled to the fixed dims, depth nearest-resampled).
/// Layer order is bundle order over depth-carrying views, capped at the
/// array size — `witness_slots` recomputes the same ranks per frame.
pub fn upload_witness_views(
    renderer: &mut rheo_dzog_render::room::RoomRenderer,
    queue: &wgpu::Queue,
    views: &[ObservedView],
) {
    use rheo_dzog_render::room::{
        WitnessUpload, WITNESS_COLOR_H, WITNESS_COLOR_W, WITNESS_DEPTH_H, WITNESS_DEPTH_W,
        WITNESS_LAYERS,
    };
    let mut uploads = Vec::new();
    for view in views {
        if uploads.len() >= WITNESS_LAYERS as usize {
            break;
        }
        if view.depth_width == 0
            || view.depth.len() != view.depth_width * view.depth_height
            || view.width == 0
            || view.rgba.len() != view.width * view.height * 4
        {
            continue;
        }
        let mut img = image::RgbaImage::from_raw(
            view.width as u32,
            view.height as u32,
            view.rgba.clone(),
        );
        let Some(mut img) = img.take() else { continue };
        // The witness texture carries world radiance only. Observer-masked
        // pixels (alpha 0) are filled from their nearest unmasked observed
        // neighbour so the measured surface does not punch a hole through the
        // room; the original source RGB stays untouched for direct playback.
        fill_observer_mask_rgb(&mut img);
        let resized = image::imageops::resize(
            &img,
            WITNESS_COLOR_W,
            WITNESS_COLOR_H,
            image::imageops::FilterType::Triangle,
        );
        let mut depth = vec![0.0f32; (WITNESS_DEPTH_W * WITNESS_DEPTH_H) as usize];
        for dy in 0..WITNESS_DEPTH_H as usize {
            let sy = (dy * view.depth_height / WITNESS_DEPTH_H as usize)
                .min(view.depth_height - 1);
            for dx in 0..WITNESS_DEPTH_W as usize {
                let sx = (dx * view.depth_width / WITNESS_DEPTH_W as usize)
                    .min(view.depth_width - 1);
                depth[dy * WITNESS_DEPTH_W as usize + dx] =
                    view.depth[sy * view.depth_width + sx];
            }
        }
        uploads.push(WitnessUpload {
            color_rgba: resized.into_raw(),
            depth,
        });
    }
    eprintln!("witness warp: {} views uploaded", uploads.len());
    renderer.upload_witness_views(queue, &uploads);
}

/// Nearest depth-carrying views to `camera`, as renderer witness slots
/// (≤3, nearest first). Same basis law as the CPU warp.
pub fn witness_slots(
    views: &[ObservedView],
    camera: [f32; 3],
) -> Vec<rheo_dzog_render::room::WitnessSlot> {
    use rheo_dzog_render::room::WitnessSlot;
    let mut ranked: Vec<(f32, usize, usize)> = Vec::new();
    let mut layer = 0usize;
    for (index, view) in views.iter().enumerate() {
        if view.depth_width == 0 || view.depth.len() != view.depth_width * view.depth_height {
            continue;
        }
        let d = [
            view.position[0] - camera[0],
            view.position[1] - camera[1],
            view.position[2] - camera[2],
        ];
        // Only resident layers may be slotted: the upload caps at
        // WITNESS_LAYERS, so a view beyond the cap has no texture to sample.
        if layer < rheo_dzog_render::room::WITNESS_LAYERS as usize {
            ranked.push((d[0] * d[0] + d[1] * d[1] + d[2] * d[2], index, layer));
        }
        layer += 1;
    }
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    ranked.truncate(rheo_dzog_render::room::MAX_WITNESS_SLOTS);
    ranked
        .iter()
        .map(|&(_, index, layer)| {
            let view = &views[index];
            let (sy, cy) = view.yaw.sin_cos();
            let (sp, cp) = view.pitch.sin_cos();
            let fwd = [sy * cp, sp, cy * cp];
            let right0 = [cy, 0.0, -sy];
            let up0 = [
                fwd[1] * right0[2] - fwd[2] * right0[1],
                fwd[2] * right0[0] - fwd[0] * right0[2],
                fwd[0] * right0[1] - fwd[1] * right0[0],
            ];
            let (sr, cr) = view.roll.sin_cos();
            let right = [
                right0[0] * cr + up0[0] * sr,
                right0[1] * cr + up0[1] * sr,
                right0[2] * cr + up0[2] * sr,
            ];
            let up = [
                -right0[0] * sr + up0[0] * cr,
                -right0[1] * sr + up0[1] * cr,
                -right0[2] * sr + up0[2] * cr,
            ];
            WitnessSlot {
                layer,
                position: view.position,
                right,
                up,
                fwd,
                focal: (view.height as f32 * 0.5) / (0.5 * view.fov_deg.to_radians()).tan(),
                cx: view.width as f32 * 0.5,
                cy: view.height as f32 * 0.5,
                src_size: [view.width as f32, view.height as f32],
            }
        })
        .collect()
}

fn clone_mesh_geometry(
    g: &rheo_dzog_render::room::ObservedGeometry,
) -> rheo_dzog_render::room::ObservedGeometry {
    use rheo_dzog_render::room::ObservedGeometry;
    ObservedGeometry {
        triangles: g.triangles.clone(),
        vertex_indices: g.vertex_indices.clone(),
        nodes: g.nodes.clone(),
        lightmaps: g.lightmaps.clone(),
        caustic: g.caustic.clone(),
        page_roots: g.page_roots.clone(),
        page_tri_base: g.page_tri_base.clone(),
        page_tri_count: g.page_tri_count.clone(),
        page_resident: g.page_resident.clone(),
        base_page: g.base_page,
        generation: g.generation,
        geometry_generation: g.geometry_generation,
        textures: g.textures.clone(),
        texture_hash: g.texture_hash,
        material_textures: g.material_textures.clone(),
        synthetic: g.synthetic.clone(),
    }
}

/// True when a world x/z point lies on an observed-support obstacle. Cells
/// outside the observed support footprint are left to the seed's pack.
fn observed_support_obstacle(
    observed: &crate::nav::FieldSupport,
    observed_max_x: f32,
    observed_max_z: f32,
    wx: f32,
    wz: f32,
) -> bool {
    if wx < observed.min_x || wx >= observed_max_x || wz < observed.min_z || wz >= observed_max_z {
        return false;
    }
    let oix = ((wx - observed.min_x) / observed.cell)
        .floor()
        .clamp(0.0, (observed.width - 1) as f32) as usize;
    let oiz = ((wz - observed.min_z) / observed.cell)
        .floor()
        .clamp(0.0, (observed.height - 1) as f32) as usize;
    let index = oiz * observed.width + oix;
    if observed.blocked[index] {
        return true;
    }
    // A ground hole is an obstacle only when it is enclosed by observed
    // ground on all four sides. Open unobserved regions at the footprint
    // edge must not seal inferred portals (treating every missing ground cell
    // as a wall trapped the walker in one observed room).
    if observed.ground[index].is_none() {
        let ix = oix as i32;
        let iz = oiz as i32;
        let some_ground = |x: i32, z: i32| -> bool {
            if x < 0 || z < 0 || x >= observed.width as i32 || z >= observed.height as i32 {
                return false;
            }
            observed.ground[z as usize * observed.width + x as usize].is_some()
        };
        return some_ground(ix - 1, iz)
            && some_ground(ix + 1, iz)
            && some_ground(ix, iz - 1)
            && some_ground(ix, iz + 1);
    }
    false
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn apply_holon_support(
    pack: &rheo_dzog::holon::HolonPack,
    support: &mut crate::nav::FieldSupport,
    floor_y: f32,
) -> Result<(), String> {
    let observed = support.clone();
    apply_holon_support_with_observed(pack, support, floor_y, &observed, false)
}

/// Merge the seed Holon support into the one walk support while keeping the
/// measured observed field authoritative inside its own walk envelope.
pub(crate) fn apply_holon_support_with_observed(
    pack: &rheo_dzog::holon::HolonPack,
    support: &mut crate::nav::FieldSupport,
    floor_y: f32,
    observed: &crate::nav::FieldSupport,
    exclude_observed: bool,
) -> Result<(), String> {
    let dims = [
        pack.dims[0] as usize,
        pack.dims[1] as usize,
        pack.dims[2] as usize,
    ];
    if dims.contains(&0) {
        return Ok(());
    }
    let cells = dims[0] * dims[1] * dims[2];
    let mut open = vec![1u8; cells];
    let mut aperture = vec![1.0f32; cells];
    let max = [
        pack.support_origin[0] + dims[0] as f32 * pack.support_cell,
        pack.support_origin[1] + dims[1] as f32 * pack.support_cell,
        pack.support_origin[2] + dims[2] as f32 * pack.support_cell,
    ];
    if exclude_observed {
        pack.project_support_inferred(dims, pack.support_origin, max, &mut open, &mut aperture)?;
    } else {
        pack.project_support(dims, pack.support_origin, max, &mut open, &mut aperture)?;
    }
    // Walk at the pack's own resolution. A 0.5 m walk grid over a 0.25 m
    // complex merged the post/bench cells into the path and eroded the
    // corridor away; the one support is read at its native cell.
    let width = dims[0];
    let height = dims[2];
    // The pack's floor datum comes from the seed plan; the runtime walk floor
    // comes from measured depth. They can differ by a room height on scanned
    // worlds, so derive the pack floor from the modal lowest solid cell per
    // column instead of assuming the measured datum matches the pack.
    let mut floor_counts = vec![0usize; dims[1]];
    let mut column_base = vec![None::<usize>; width * height];
    for iz in 0..height {
        for ix in 0..width {
            let index = iz * width + ix;
            for py in 0..dims[1] {
                let at = (iz * dims[1] + py) * width + ix;
                if open[at] == 0 {
                    column_base[index] = Some(py);
                    floor_counts[py] += 1;
                    break;
                }
            }
        }
    }
    let floor_py = floor_counts
        .iter()
        .enumerate()
        .max_by_key(|(py, count)| (**count, std::cmp::Reverse(*py)))
        .map(|(py, _)| py)
        .unwrap_or_else(|| {
            (((floor_y - pack.support_origin[1]) / pack.support_cell).floor().max(0.0) as usize)
                .min(dims[1] - 1)
        });
    let pack_floor_y =
        pack.support_origin[1] + (floor_py as f32 + 0.5) * pack.support_cell;
    // Headroom band starts above the pack's own floor slab while walls and
    // props still block.
    let iy0 = ((pack_floor_y + 0.5 - pack.support_origin[1]) / pack.support_cell).ceil() as i32;
    let iy1 = iy0 + 3;
    // Keep observed-density obstacles already measured in the incoming
    // support: the pack's observed projection can omit sparse/contactless
    // colliders (Q2 pack was 152x152 fully open), so replacing it let the
    // walk path pass straight through the source machinery. Map the observed
    // grid into the pack's native support cell; outside the observed envelope
    // the seed's inferred pack remains the authority.
    let observed_max_x = observed.min_x + observed.width as f32 * observed.cell;
    let observed_max_z = observed.min_z + observed.height as f32 * observed.cell;
    let mut next = crate::nav::FieldSupport {
        min_x: pack.support_origin[0],
        min_z: pack.support_origin[2],
        cell: pack.support_cell,
        width,
        height,
        ground: vec![None; width * height],
        walkable: vec![false; width * height],
        blocked: vec![false; width * height],
        floor_y,
        down_y: support.down_y,
        spawn: support.spawn,
        spawn_yaw: support.spawn_yaw,
        capture: support.capture.clone(),
    };
    for iz in 0..height {
        for ix in 0..width {
            let index = iz * width + ix;
            let wx = pack.support_origin[0] + (ix as f32 + 0.5) * pack.support_cell;
            let wz = pack.support_origin[2] + (iz as f32 + 0.5) * pack.support_cell;
            let observed_index = if wx >= observed.min_x
                && wx < observed_max_x
                && wz >= observed.min_z
                && wz < observed_max_z
            {
                let oix = ((wx - observed.min_x) / observed.cell)
                    .floor()
                    .clamp(0.0, (observed.width - 1) as f32) as usize;
                let oiz = ((wz - observed.min_z) / observed.cell)
                    .floor()
                    .clamp(0.0, (observed.height - 1) as f32) as usize;
                Some(oiz * observed.width + oix)
            } else {
                None
            };
            let observed_obstacle = !exclude_observed
                && observed_support_obstacle(
                    observed,
                    observed_max_x,
                    observed_max_z,
                    wx,
                    wz,
                );
            // Inside the observed envelope the measured support is the
            // authority: a cell with observed floor and no measured obstacle
            // stays open even when the inferred pack would wall or floor it
            // differently. Outside the envelope the seed pack owns the cell.
            // For a strongly planar sheet capture the observed leaf is withheld
            // as soon as the walker moves, so its planar obstacles cannot block
            // the inferred continuation while its measured floor still anchors
            // spawn.
            let near_observed_envelope = support.capture.iter().any(|(p, _, _)| {
                (wx - p[0]).powi(2) + (wz - p[2]).powi(2) <= 5.0 * 5.0
            });
            let observed_open_floor = near_observed_envelope
                && observed_index
                    .is_some_and(|oi| {
                        observed.walkable[oi] && (exclude_observed || !observed_obstacle)
                    });
            let mut blocked = false;
            if !observed_open_floor {
                for py in iy0..=iy1 {
                    if py < 0 || py >= dims[1] as i32 {
                        continue;
                    }
                    let at = (iz * dims[1] + py as usize) * dims[0] + ix;
                    if open[at] == 0 {
                        blocked = true;
                    }
                }
                if !blocked && observed_obstacle {
                    blocked = true;
                }
            }
            next.blocked[index] = blocked;
            let has_floor = observed_open_floor
                || column_base[index].is_some_and(|base| base.abs_diff(floor_py) <= 1);
            if !blocked && has_floor {
                next.ground[index] = Some(floor_y);
            }
        }
    }
    next.recompute_walkable();
    let _ = next.keep_spawn_connected();
    *support = next;
    Ok(())
}


/// The visible ground is the largest horizontal panel: the support relation
/// the whole court stands on. Its top face is the floor datum physics uses.
pub(crate) fn ground_plane_y(scene: &RoomScene) -> Option<f32> {
    // The visible ground is the largest horizontal panel: the support
    // relation the whole court stands on. A raised step or a lake bed is a
    // local surface, not the court datum.
    scene
        .panels
        .iter()
        .filter(|panel| panel.max[1] - panel.min[1] <= 0.12)
        .max_by(|left, right| {
            let area = |panel: &rheo_dzog_render::room::Panel| {
                (panel.max[0] - panel.min[0]) * (panel.max[2] - panel.min[2])
            };
            area(left).total_cmp(&area(right))
        })
        .map(|panel| panel.max[1])
}

/// The same pack projection physics reads: one 3-D occupancy support for the
/// shells, at the pack's native cell. A sheet sample that enters a blocked
/// cell leaves through the face it entered, so cloth cannot pass a wall.
fn holon_field_support(
    pack: &rheo_dzog::holon::HolonPack,
    floor_y: f32,
    matter_trace: bool,
) -> Result<rheo_dzog::projection::FieldSupport, String> {
    let dims = [
        pack.dims[0] as usize,
        pack.dims[1] as usize,
        pack.dims[2] as usize,
    ];
    let mut support = rheo_dzog::projection::FieldSupport::new(
        dims,
        pack.support_origin,
        pack.support_cell,
    )?;
    let cells = dims[0] * dims[1] * dims[2];
    let mut open = vec![1u8; cells];
    let mut aperture = vec![1.0f32; cells];
    let max = [
        pack.support_origin[0] + dims[0] as f32 * pack.support_cell,
        pack.support_origin[1] + dims[1] as f32 * pack.support_cell,
        pack.support_origin[2] + dims[2] as f32 * pack.support_cell,
    ];
    pack.project_support(dims, pack.support_origin, max, &mut open, &mut aperture)?;
    for (index, cell) in support.cells.iter_mut().enumerate() {
        *cell = rheo_dzog::projection::Occupancy::from_projection(open[index], aperture[index]);
    }
    // The fitted complex is surfaces, not a solid: a horizontal floor plane
    // falls between cell centres and can project to no blocked cell. The
    // ground is a support relation, so block the layer at and below the
    // measured floor across the whole support. Debris then rests instead of
    // falling out of the world.
    let ground_cells = ((floor_y + 0.05 - pack.support_origin[1]) / pack.support_cell)
        .floor()
        .max(0.0) as usize;
    for iy in 0..ground_cells.min(dims[1]) {
        for iz in 0..dims[2] {
            for ix in 0..dims[0] {
                support.set_blocked([ix, iy, iz], true);
            }
        }
    }
    if matter_trace {
        for iy in 0..dims[1] {
            let blocked = (0..dims[2])
                .flat_map(|iz| (0..dims[0]).map(move |ix| (ix, iz)))
                .filter(|(ix, iz)| support.cells[(iz * dims[1] + iy) * dims[0] + ix].byte() == 0)
                .count();
            eprintln!(
                "shell support y {iy} world {:.2} blocked {blocked}",
                pack.support_origin[1] + iy as f32 * pack.support_cell
            );
        }
    }
    Ok(support)
}

/// Resolve one observed architecture triangle's field atlas tile from the one
/// seed material p-set table. Inferred carriers never receive a field tile;
/// legacy five-tile bundles map observed carriers to the old tile 0.
fn architecture_material_field_tile(
    t: &rheo_dzog::unfoldment::ArchTriangle,
    seed: Option<&ImplicateSeed>,
    field: &FieldTextureUpload,
) -> Option<u32> {
    if !t.provenance.origin.writes_evidence() {
        return None;
    }
    if field.legacy {
        return Some(0);
    }
    // The measured seed-material index carried by the projected quad is the
    // authoritative map key; identical albedo/roughness p-sets keep distinct
    // tiles.
    if let Some(tile) = field.tile_for_material(t.material as usize) {
        return Some(tile);
    }
    let seed = seed?;
    let mut fallback = None;
    for (index, material) in seed.materials.iter().enumerate() {
        let Some(tile) = field.tile_for_material(index) else {
            continue;
        };
        if material.albedo == t.color && material.roughness == t.roughness {
            return Some(tile);
        }
        // Descriptor matching is role-free: map the carrier descriptor back
        // to its canonical material form and compare against the measured
        // seed material form; decal carriers accept any same-roughness form.
        let material_form = rheo_dzog::surface_form::surface_form_prior(t.form)
            .map_or(t.form, |prior| prior.material_form);
        let descriptor_matches = material_form == material.form
            || t.form == rheo_dzog::unfoldment::ARCH_FORM_DECAL;
        if fallback.is_none() && material.roughness == t.roughness && descriptor_matches {
            fallback = Some(tile);
        }
    }
    fallback
}

/// Convert neutral exact architecture triangles into the renderer's
/// inferred carrier layout: p2.w marks inferred (skipped by observed
/// projection), normal.w encodes the material role, albedo carries the
/// seed-derived material essence, and lamp emission is preserved.
#[cfg(test)]
fn architecture_triangles_to_observed(
    tris: &[rheo_dzog::unfoldment::ArchTriangle],
) -> Result<Vec<rheo_dzog_render::room::ObservedTriangle>, String> {
    Ok(architecture_triangles_to_observed_with_fields(tris, None, None)?.0)
}

/// Same conversion, returning the parallel per-triangle field atlas tiles for
/// the one SurfaceForm table (observed carriers only; `SURFACE_ATLAS_NONE`
/// elsewhere).
fn architecture_triangles_to_observed_with_fields(
    tris: &[rheo_dzog::unfoldment::ArchTriangle],
    seed: Option<&ImplicateSeed>,
    field: Option<&FieldTextureUpload>,
) -> Result<(Vec<rheo_dzog_render::room::ObservedTriangle>, Vec<u32>), String> {
    use rheo_dzog_render::room::{ObservedTriangle, SURFACE_ATLAS_NONE};
    // Raster visibility culls back faces, so every continuous planar
    // primitive is emitted in both windings; shading orients the normal
    // toward the ray (two-sided contact boundary).
    let mut out = Vec::with_capacity(tris.len() * 2);
    let mut tiles = Vec::with_capacity(tris.len() * 2);
    for t in tris {
        t.provenance.validate()?;
        let field_tile = field
            .and_then(|field| architecture_material_field_tile(t, seed, field))
            .unwrap_or(SURFACE_ATLAS_NONE);
        for rev in [false, true] {
            let (i0, i1, i2) = if rev { (2, 1, 0) } else { (0, 1, 2) };
            out.push(ObservedTriangle {
                p0: [t.positions[i0][0], t.positions[i0][1], t.positions[i0][2], 0.0],
                p1: [t.positions[i1][0], t.positions[i1][1], t.positions[i1][2], 0.0],
                p2: [
                    t.positions[i2][0],
                    t.positions[i2][1],
                    t.positions[i2][2],
                    rheo_dzog_render::room::encode_architecture_provenance(t.provenance.origin),
                ],
                normal: [
                    t.normal[0],
                    t.normal[1],
                    t.normal[2],
                    -(4100.0 + t.role as f32),
                ],
                albedo: [t.color[0], t.color[1], t.color[2], t.emission],
                // Arch primitives carry the seed Holon material record's
                // reflectance roughness (z) and metallic weight (w) here;
                // they have no texture UV. All corners carry the constant
                // record so barycentric interpolation returns the material.
                // Texture uv carries (roughness, metallic); the arch lightmap
                // slot carries the measured FormSpec micro-scale.
                uv0: [t.form_scale, t.form as f32, t.roughness, t.metallic],
                uv1: [t.form_scale, t.form as f32, t.roughness, t.metallic],
                uv2: [t.form_scale, t.form as f32, t.roughness, t.metallic],
                corner_normals: [[t.normal[0], t.normal[1], t.normal[2], 0.0]; 3],
            });
            tiles.push(field_tile);
        }
    }
    Ok((out, tiles))
}

/// Ground inferred continuation materials in the measured observed-start
/// room's material p-sets (wall/accent/floor/ceiling). The first room is the
/// certified observed seed place; later whole-video regions are remote
/// structural evidence and must not import a different palette into the
/// immediate continuation. Role selects the observed-start p-set; no game or
/// palette-hue branches.
/// Remote observed decal/feature carriers measured from whole-video regions
/// outside the observed-start room are withheld from the immediate
/// continuation: their geometry belongs to a different structural place and
/// they read as detached yellow-green patches on the start-room walls. Only
/// decals grounded in the observed-start room p-sets are retained.
fn cull_remote_observed_decals(
    tris: Vec<rheo_dzog::unfoldment::ArchTriangle>,
    seed: &ImplicateSeed,
) -> Vec<rheo_dzog::unfoldment::ArchTriangle> {
    let Some(room) = seed.rooms.first() else {
        return tris;
    };
    let room_materials = [room.wall, room.accent, room.floor, room.ceiling];
    tris.into_iter()
        .filter(|tri| {
            !(tri.provenance.origin.writes_evidence()
                && tri.role == 6
                && !room_materials.contains(&tri.material))
        })
        .collect()
}

fn ground_inferred_materials_in_observed_start(
    tris: &mut [rheo_dzog::unfoldment::ArchTriangle],
    seed: &ImplicateSeed,
) {
    let Some(room) = seed.rooms.first() else {
        return;
    };
    for tri in tris.iter_mut() {
        if tri.provenance.origin.writes_evidence() {
            continue;
        }
        let target = match tri.role {
            1 | 9 => room.floor,
            3 => room.ceiling,
            6 | 13 => room.accent,
            _ => room.wall,
        };
        if let Some(material) = seed.materials.get(target as usize) {
            tri.material = target;
            tri.color = material.albedo;
            let carrier_descriptor = tri.form;
            tri.form = if carrier_descriptor == rheo_dzog::unfoldment::ARCH_FORM_LAMP {
                // Luminaire closure is a carrier identity independent of the
                // grounded wall p-set form.
                carrier_descriptor
            } else if material.form != 0 {
                material.form
            } else {
                // Keep the explicit carrier descriptor produced by the engine;
                // grounding changes the p-set, not the carrier class.
                carrier_descriptor
            };
            tri.roughness = material.roughness;
            tri.spatial = None;
        }
    }
}

/// Convert exact-architecture/object triangles into direct CPU
/// `rheo_dzog::surface_form::SurfaceForm` rows plus carrier triangles. All
/// rendering data flows through one compiled SurfaceForm table; no renderer
/// role/descriptor prior is re-derived at upload.
pub(crate) fn architecture_triangles_to_surface_form_carriers(
    tris: &[rheo_dzog::unfoldment::ArchTriangle],
    seed: Option<&ImplicateSeed>,
    field: Option<&FieldTextureUpload>,
    appearance_config: &rheo_dzog::tuning::AppearanceConfig,
    core_material: Option<&rheo_dzog::transport_moment::MaterialClosure>,
) -> Result<
    (
        Vec<rheo_dzog::surface_form::SurfaceForm>,
        Vec<rheo_dzog_render::room::SurfaceFormCarrierTriangle>,
    ),
    String,
> {
    use rheo_dzog_render::room::{
        ArchitectureSurfaceInput, SURFACE_ATLAS_NONE, SurfaceFormCarrierTriangle,
    };
    let (triangles, tiles) = architecture_triangles_to_observed_with_fields(tris, seed, field)?;
    let closure = core_material
        .map(|closure| closure.to_uniform())
        .or_else(|| {
            seed.map(|seed| {
                rheo_dzog::transport_moment::MaterialClosure::from_seed(seed).to_uniform()
            })
        })
        .unwrap_or([0.12, 0.88, 1.0, 0.38]);
    let mut forms = Vec::with_capacity(tris.len());
    for t in tris {
        t.provenance.validate()?;
        let field_tile = field
            .and_then(|field| architecture_material_field_tile(t, seed, field))
            .unwrap_or(SURFACE_ATLAS_NONE);
        if t.provenance.origin.writes_evidence() {
            // Observed support: compile the measured material record directly
            // instead of running the descriptor prior over it. Albedo, spatial
            // form, coverage, confidence and producer provenance survive.
            use rheo_dzog::observed_world::{AppearanceFace, AppearanceRecord};
            use rheo_dzog::surface_form::{SurfaceCarrierSample, SurfaceForm};
            let pset = field.and_then(|field| field.observed_pset(t.material as usize));
            let material_form = rheo_dzog::surface_form::surface_form_prior(t.form)
                .map_or(t.form, |prior| prior.material_form);
            let spatial = pset
                .and_then(|pset| pset.spatial)
                .or(t.spatial)
                .or_else(|| {
                    rheo_dzog::surface_form::surface_form_prior(t.form).map(|prior| prior.spatial)
                });
            let material_albedo = seed
                .and_then(|seed| seed.materials.get(t.material as usize))
                .map_or(t.color, |material| material.albedo);
            let coverage = pset.map_or(1.0, |pset| pset.coverage.clamp(0.0, 1.0));
            let confidence = pset.map_or(1.0, |pset| pset.confidence.clamp(0.0, 1.0));
            let emission = t.emission.max(pset.map_or(0.0, |pset| pset.emission.max(0.0)));
            let appearance = AppearanceRecord {
                face: AppearanceFace::Reflectance,
                coverage,
                uv_u: [1.0, 0.0, 0.0],
                uv_v: [0.0, 1.0, 0.0],
                atlas_owner: t.material,
                atlas_slot: if field_tile != SURFACE_ATLAS_NONE {
                    field_tile as u16
                } else {
                    rheo_dzog_render::room::FIELD_ATLAS_SLOTS as u16
                },
                mip_owner: 0,
                sample_before_form: true,
            };
            let order = pset.map(|pset| pset.order).unwrap_or_default();
            let sample = SurfaceCarrierSample {
                slot: t.material,
                role: t.role,
                material_form,
                descriptor: Some(t.form),
                albedo: material_albedo,
                roughness: t.roughness,
                metallic: t.metallic,
                emission,
                form_scale: t.form_scale,
                spatial,
                order: Some(order),
                appearance: Some(appearance),
                coverage: Some(coverage),
                confidence: Some(confidence),
                provenance: t.provenance,
            };
            let mut form = SurfaceForm::from_carrier(&sample);
            if !order.is_identity() {
                form.order_style = appearance_config.style;
            }
            forms.push(form);
        } else {
            let pset = field.and_then(|field| field.observed_pset(t.material as usize));
            let order = pset.map(|pset| pset.order).unwrap_or_default();
            let spatial = pset.and_then(|pset| pset.spatial).or(t.spatial);
            let input = ArchitectureSurfaceInput {
                material_form: t.form,
                form_scale: t.form_scale,
                roughness: t.roughness,
                metallic: t.metallic,
                albedo: t.color,
                emission: t.emission,
                origin: t.provenance.origin,
                generation: t.provenance.generation,
                closure,
                field_atlas: None,
                spatial,
                order: Some(order),
            };
            forms.push(
                rheo_dzog_render::room::architecture_surface_form_with_appearance(
                    &input, appearance_config,
                )?,
            );
        }
    }
    let mut carriers = Vec::with_capacity(triangles.len());
    for (index, triangle) in triangles.iter().copied().enumerate() {
        let source = index / 2;
        let tile = tiles.get(index).copied().unwrap_or(SURFACE_ATLAS_NONE);
        carriers.push(SurfaceFormCarrierTriangle {
            triangle,
            form_row: source as u32,
            provenance: tris[source].provenance,
            field_tile: (tile != SURFACE_ATLAS_NONE).then_some(tile),
        });
    }
    Ok((forms, carriers))
}

fn support_carrier_from_forms(
    seed: &ImplicateSeed,
    forms: &[rheo_dzog::unfoldment::FormSpec],
) -> (Vec<rheo_dzog::unfoldment::ArchTriangle>, serde_json::Value) {
    let triangles = rheo_dzog::unfoldment::support_form_triangles(seed, forms);
    let observed_forms = forms
        .iter()
        .filter(|form| form.provenance.writes_evidence())
        .count();
    let observed_triangles = triangles
        .iter()
        .filter(|triangle| triangle.provenance.origin.writes_evidence())
        .count();
    let summary = serde_json::json!({
        "active": true,
        "requested": true,
        "forms": forms.len(),
        "observed_forms": observed_forms,
        "inferred_forms": forms.len().saturating_sub(observed_forms),
        "triangles": triangles.len(),
        "observed_triangles": observed_triangles,
        "inferred_triangles": triangles.len().saturating_sub(observed_triangles),
    });
    (triangles, summary)
}

fn support_carrier_capture_allowed(options: &WindowOptions) -> bool {
    !matches!(
        options.capture_subspace.map(|subspace| subspace.kind),
        Some(rheo_dzog::capture::ProjectionSubspaceKind::Planar)
            | Some(rheo_dzog::capture::ProjectionSubspaceKind::Refused)
    )
}

fn capture_subspace_label(options: &WindowOptions) -> &'static str {
    match options.capture_subspace.map(|subspace| subspace.kind) {
        Some(rheo_dzog::capture::ProjectionSubspaceKind::Planar) => "planar",
        Some(rheo_dzog::capture::ProjectionSubspaceKind::OrthogonalExtrusion) => {
            "orthogonal_extrusion"
        }
        Some(rheo_dzog::capture::ProjectionSubspaceKind::Full3D) => "full_3d",
        Some(rheo_dzog::capture::ProjectionSubspaceKind::Refused) => "refused",
        None => "unspecified",
    }
}

#[cfg(test)]
mod support_carrier_tests {
    use super::{capture_subspace_label, support_carrier_capture_allowed};
    use rheo_dzog::capture::{ProjectionSubspace, ProjectionSubspaceKind};
    use rheo_dzog::unfoldment::UnfoldOptions;

    #[test]
    fn support_carrier_capture_gate_refuses_planar_and_refused() {
        let mut options = UnfoldOptions::default();
        assert!(support_carrier_capture_allowed(&options));
        assert_eq!(capture_subspace_label(&options), "unspecified");
        for (kind, allowed, label) in [
            (ProjectionSubspaceKind::Planar, false, "planar"),
            (ProjectionSubspaceKind::Refused, false, "refused"),
            (ProjectionSubspaceKind::Full3D, true, "full_3d"),
            (ProjectionSubspaceKind::OrthogonalExtrusion, true, "orthogonal_extrusion"),
        ] {
            options.capture_subspace = Some(ProjectionSubspace {
                kind,
                confidence: 1.0,
                plane_normal: [0.0, 0.0, 1.0],
                extrusion_axis: [0.0, 0.0, 1.0],
                plane_rank: 2,
                geometry_rank: 3,
                motion_rank: 1,
            });
            assert_eq!(support_carrier_capture_allowed(&options), allowed);
            assert_eq!(capture_subspace_label(&options), label);
        }
    }
}

struct StreamState {
    step: f32,
    seed: ImplicateSeed,
    options: WindowOptions,
    pack: Arc<rheo_dzog::holon::HolonPack>,
    slides: usize,
    route: rheo_dzog::unfoldment::RouteReport,
    observed_surface_triangles: usize,
    inferred_surface_triangles: usize,
}

/// Copy the rendered color texture into a readback buffer and resample it to
/// the recorded resolution. Used once per visible pass; the observed->inferred
/// cross-fade renders the inferred carrier into a second reference frame.
fn readback_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    readback: &wgpu::Buffer,
    render_w: u32,
    render_h: u32,
    padded: u32,
    options: &PlayOptions,
    ssaa: u32,
) -> Result<Vec<u8>, String> {
    readback_rgba_with_stats(
        device,
        queue,
        texture,
        readback,
        render_w,
        render_h,
        padded,
        options,
        ssaa,
        None,
    )
    .map(|(rgba, _)| rgba)
}

#[allow(clippy::too_many_arguments)]
fn readback_rgba_with_stats(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    readback: &wgpu::Buffer,
    render_w: u32,
    render_h: u32,
    padded: u32,
    options: &PlayOptions,
    ssaa: u32,
    stats_buffer: Option<&wgpu::Buffer>,
) -> Result<(Vec<u8>, Option<f32>), String> {
            let stats_offset = u64::from(padded * render_h);
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog-play copy"),
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(render_h),
                    },
                },
                wgpu::Extent3d {
                    width: render_w,
                    height: render_h,
                    depth_or_array_layers: 1,
                },
            );
            if let Some(stats) = stats_buffer {
                encoder.copy_buffer_to_buffer(stats, 0, readback, stats_offset, 16);
            }
            queue.submit(Some(encoder.finish()));
            let slice = readback.slice(..);
            let (sender, receiver) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| format!("GPU poll: {error}"))?;
            receiver
                .recv()
                .map_err(|error| format!("map channel: {error}"))?
                .map_err(|error| format!("map: {error}"))?;
            let mapped = slice
                .get_mapped_range()
                .map_err(|error| format!("map range: {error}"))?;
            let unprojected_mean = stats_buffer.map(|_| {
                let at = stats_offset as usize;
                f32::from_le_bytes([
                    mapped[at],
                    mapped[at + 1],
                    mapped[at + 2],
                    mapped[at + 3],
                ])
            });
            // Box filter the supersampled image down to the recorded size. The HUD
            // and the palette quantiser run after this, so text stays crisp.
            let mut rgba = Vec::with_capacity((options.width * options.height * 4) as usize);
            let resampled = render_w != options.width * ssaa || render_h != options.height * ssaa;
            if resampled {
                // Internal render scale: bilinear resolve to the recorded size.
                // This is presentation, not a second geometry pass.
                for y in 0..options.height {
                    let fy = ((y as f32 + 0.5) * render_h as f32 / options.height as f32 - 0.5)
                        .clamp(0.0, (render_h - 1) as f32);
                    let y0 = fy.floor() as usize;
                    let y1 = (y0 + 1).min(render_h as usize - 1);
                    let ty = fy - y0 as f32;
                    for x in 0..options.width {
                        let fx = ((x as f32 + 0.5) * render_w as f32 / options.width as f32 - 0.5)
                            .clamp(0.0, (render_w - 1) as f32);
                        let x0 = fx.floor() as usize;
                        let x1 = (x0 + 1).min(render_w as usize - 1);
                        let tx = fx - x0 as f32;
                        let at = |px: usize, py: usize, c: usize| {
                            mapped[py * padded as usize + px * 4 + c] as f32
                        };
                        for c in 0..4 {
                            let top = at(x0, y0, c) * (1.0 - tx) + at(x1, y0, c) * tx;
                            let bottom = at(x0, y1, c) * (1.0 - tx) + at(x1, y1, c) * tx;
                            rgba.push((top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8);
                        }
                    }
                }
            } else if ssaa == 1 {
                for row in 0..options.height {
                    let start = (row * padded) as usize;
                    rgba.extend_from_slice(&mapped[start..start + (options.width * 4) as usize]);
                }
            } else {
                let n = (ssaa * ssaa) as u32;
                for y in 0..options.height {
                    for x in 0..options.width {
                        let mut acc = [0u32; 4];
                        for sy in 0..ssaa {
                            let row = (y * ssaa + sy) as usize;
                            let base = row * padded as usize;
                            for sx in 0..ssaa {
                                let col = ((x * ssaa + sx) * 4) as usize;
                                let p = base + col;
                                for c in 0..4 {
                                    acc[c] += mapped[p + c] as u32;
                                }
                            }
                        }
                        for c in 0..4 {
                            rgba.push((acc[c] / n) as u8);
                        }
                    }
                }
            }
            drop(mapped);
            readback.unmap();
    Ok((rgba, unprojected_mean))
}

/// Mean luma change between two observed world images (alpha>=128 only).
fn observed_world_change(
    a: &dzog_seed::evidence::ObservedView,
    b: &dzog_seed::evidence::ObservedView,
) -> f32 {
    let width = a.width.min(b.width) as usize;
    let height = a.height.min(b.height) as usize;
    if width == 0 || height == 0 {
        return f32::INFINITY;
    }
    let (mut sum, mut count) = (0.0f32, 0usize);
    let luma = |view: &dzog_seed::evidence::ObservedView, index: usize| -> f32 {
        let rgb = view.rgb[index];
        0.2126 * rgb[0] as f32 + 0.7152 * rgb[1] as f32 + 0.0722 * rgb[2] as f32
    };
    for y in (0..height).step_by(4) {
        for x in (0..width).step_by(4) {
            let ia = y * a.width as usize + x;
            let ib = y * b.width as usize + x;
            if a.alpha[ia] < 128 || b.alpha[ib] < 128 {
                continue;
            }
            sum += (luma(a, ia) - luma(b, ib)).abs();
            count += 1;
        }
    }
    if count == 0 { f32::INFINITY } else { sum / count as f32 }
}

/// Stabilize near-static observed runs: when the camera barely moves, the
/// monocular baseline solver is noise-dominated and both position and small
/// rotation jitter while the image stays still. Replace that run with its
/// median observed pose; moving runs keep their measured path.
fn stabilize_evidence_positions(views: &mut [dzog_seed::evidence::ObservedView]) {
    const QUIESCENT_LUMA: f32 = 8.0;
    let n = views.len();
    if n < 2 {
        return;
    }
    let mut start = 0usize;
    while start < n {
        let mut end = start;
        while end + 1 < n
            && observed_world_change(&views[end], &views[end + 1]) < QUIESCENT_LUMA
        {
            end += 1;
        }
        if end > start {
            let mut xs: Vec<f32> = (start..=end).map(|i| views[i].position[0]).collect();
            let mut ys: Vec<f32> = (start..=end).map(|i| views[i].position[1]).collect();
            let mut zs: Vec<f32> = (start..=end).map(|i| views[i].position[2]).collect();
            let yaw0 = views[start].yaw;
            let mut yaws: Vec<f32> = (start..=end)
                .map(|i| {
                    yaw0 + (views[i].yaw - yaw0 + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI
                })
                .collect();
            let mut pitches: Vec<f32> = (start..=end).map(|i| views[i].pitch).collect();
            let mut rolls: Vec<f32> = (start..=end).map(|i| views[i].roll).collect();
            xs.sort_by(f32::total_cmp);
            ys.sort_by(f32::total_cmp);
            zs.sort_by(f32::total_cmp);
            yaws.sort_by(f32::total_cmp);
            pitches.sort_by(f32::total_cmp);
            rolls.sort_by(f32::total_cmp);
            let mid = (end - start) / 2;
            let anchor = [xs[mid], ys[mid], zs[mid]];
            let (yaw, pitch, roll) = (yaws[mid], pitches[mid], rolls[mid]);
            for view in &mut views[start..=end] {
                view.position = anchor;
                view.yaw = yaw;
                view.pitch = pitch;
                view.roll = roll;
            }
        }
        start = end + 1;
    }
}

fn interpolate_evidence_poses(
    views: &[dzog_seed::evidence::ObservedView],
    frames: usize,
) -> Vec<rheo_dzog_render::room::RoomCamera> {
    if views.is_empty() || frames == 0 {
        return Vec::new();
    }
    let last = views.len().saturating_sub(1) as f32;
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let mut out = Vec::with_capacity(frames);
    for frame in 0..frames {
        let t = if frames <= 1 {
            0.0
        } else {
            frame as f32 * last / (frames - 1) as f32
        };
        let i0 = (t.floor() as usize).min(views.len() - 1);
        let i1 = (i0 + 1).min(views.len() - 1);
        let alpha = t - i0 as f32;
        let a = &views[i0];
        let b = &views[i1];
        let yaw_delta = (b.yaw - a.yaw + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        out.push(rheo_dzog_render::room::RoomCamera {
            position: [
                lerp(a.position[0], b.position[0], alpha),
                lerp(a.position[1], b.position[1], alpha),
                lerp(a.position[2], b.position[2], alpha),
            ],
            yaw: a.yaw + yaw_delta * alpha,
            pitch: lerp(a.pitch, b.pitch, alpha),
            fov_deg: lerp(a.fov_deg, b.fov_deg, alpha),
        });
    }
    out
}

/// Central world band of an observed frame (same generic border/UI prior as
/// `observed_level::world_bounds`): the screen chrome and bottom observer/UI
/// band are not world evidence. Returns the mean display luma (0..255) of
/// world pixels (alpha >= 128 when the observer mask is present).
fn observed_view_central_luma(
    rgba: &[u8],
    width: usize,
    height: usize,
) -> Option<f32> {
    if width < 16 || height < 16 || rgba.len() != width * height * 4 {
        return None;
    }
    let x0 = (width as f32 * 0.10).floor() as usize;
    let x1 = (width as f32 * 0.90).ceil().min(width as f32) as usize;
    let y0 = (height as f32 * 0.08).floor() as usize;
    let y1 = (height as f32 * 0.70).ceil().min(height as f32) as usize;
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (y * width + x) * 4;
            if rgba[at + 3] < 128 {
                continue;
            }
            sum += 0.2126 * rgba[at] as f64
                + 0.7152 * rgba[at + 1] as f64
                + 0.0722 * rgba[at + 2] as f64;
            count += 1;
        }
    }
    (count > 0).then(|| (sum / count as f64) as f32)
}

/// Masked central RGB mean over one observed view (same crop as
/// `observed_view_central_luma`), used for the ambient tint closure so inferred
/// continuation lighting inherits the observed room colour cast.
fn observed_view_central_rgb(
    rgba: &[u8],
    width: usize,
    height: usize,
) -> Option<[f32; 3]> {
    if width < 16 || height < 16 || rgba.len() != width * height * 4 {
        return None;
    }
    let x0 = (width as f32 * 0.10).floor() as usize;
    let x1 = (width as f32 * 0.90).ceil().min(width as f32) as usize;
    let y0 = (height as f32 * 0.08).floor() as usize;
    let y1 = (height as f32 * 0.70).ceil().min(height as f32) as usize;
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    let mut sum = [0.0f64; 3];
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (y * width + x) * 4;
            if rgba[at + 3] < 128 {
                continue;
            }
            for c in 0..3 {
                sum[c] += rgba[at + c] as f64;
            }
            count += 1;
        }
    }
    (count > 0).then(|| {
        [
            (sum[0] / count as f64) as f32,
            (sum[1] / count as f64) as f32,
            (sum[2] / count as f64) as f32,
        ]
    })
}

/// Bundle-level observed world luma: the median central-world luma over all
/// observed views. Exposure is one observation-domain property of the bundle,
/// not a pose-local nearest-frame lookup; a single dark or bright capture
/// view must not swing the entire inferred world's display exposure.
/// Measured world luminance from the seed's observed biome detail: coverage-
/// weighted region wall-band light, converted to the 0..255 display scale the
/// calibration probe reads. Falls back to observed views when no biome detail.
fn seed_world_luma(seed: Option<&ImplicateSeed>) -> Option<f32> {
    let biome = seed?.biome.as_ref()?;
    let mut sum = 0.0f64;
    let mut weight_sum = 0.0f64;
    for region in &biome.regions {
        let Some(detail) = region.detail.as_ref() else {
            continue;
        };
        let luma = detail.measured_light[0];
        if !luma.is_finite() || luma <= 0.0 {
            continue;
        }
        let weight = region.weight.max(0.0) as f64;
        if weight <= 0.0 {
            continue;
        }
        sum += weight * luma as f64;
        weight_sum += weight;
    }
    (weight_sum > 1.0e-6 && sum > 1.0e-6).then(|| (sum / weight_sum) as f32 * 255.0)
}

/// Measured shading contrast of the observed world: weighted low-frequency
/// order-field std divided by measured surface texture contrast. A fullbright
/// flat-lit source (many textured surfaces, near-uniform field) scores low and
/// selects ambient-dominant architecture lighting; a source with real light
/// pools / gradients scores high and keeps the direct-light contrast. Returns
/// `(ratio, flatness in [0, 1])`.
fn measured_shading_flatness(
    seed: &ImplicateSeed,
    field: Option<&FieldTextureUpload>,
) -> Option<(f32, f32)> {
    let field = field?;
    let mut ratio_sum = 0.0f64;
    let mut weight_sum = 0.0f64;
    for (index, material) in seed.materials.iter().enumerate() {
        let weight = material.weight.max(0.0) as f64;
        if weight <= 0.0 {
            continue;
        }
        let Some(pset) = field.observed_pset(index) else {
            continue;
        };
        let order = pset.order;
        if order.is_identity() || order.structure[2] <= 0.0 {
            continue;
        }
        let count = 16.0f32;
        let mean = order.field.iter().flatten().sum::<f32>() / count;
        let variance = order
            .field
            .iter()
            .flatten()
            .map(|value| (*value - mean).powi(2))
            .sum::<f32>()
            / count;
        let field_std = variance.max(0.0).sqrt();
        let texture = order.texture[1].max(0.05);
        ratio_sum += weight * f64::from(field_std / texture);
        weight_sum += weight;
    }
    if weight_sum <= 1.0e-6 {
        return None;
    }
    let ratio = (ratio_sum / weight_sum) as f32;
    let flatness = ((0.95 - ratio) / 0.70).clamp(0.0, 1.0);
    Some((ratio, flatness))
}

/// Chromaticity tint of the ambient fill from one measured observed RGB
/// mean. Total ambient energy is preserved; only the channel mix moves toward
/// the observed room's colour cast.
fn observed_ambient_tint(base: [f32; 3], rgb: Option<[f32; 3]>) -> [f32; 3] {
    let Some(rgb) = rgb else {
        return base;
    };
    let target_sum = rgb[0] + rgb[1] + rgb[2];
    let base_sum: f32 = base.iter().sum();
    if !(target_sum > 1.0e-4 && base_sum > 1.0e-4) {
        return base;
    }
    let mut tinted = base;
    for c in 0..3 {
        let target_share = (rgb[c] / target_sum).max(1.0e-4);
        let base_share = (base[c] / base_sum).max(1.0e-4);
        tinted[c] = base[c] * (target_share / base_share).clamp(0.25, 4.0);
    }
    let tuned_sum: f32 = tinted.iter().sum();
    if tuned_sum > 1.0e-6 {
        let scale = base_sum / tuned_sum;
        for value in &mut tinted {
            *value *= scale;
        }
    }
    tinted
}

fn observed_bundle_world_luma(views: &[ObservedView]) -> Option<f32> {
    let mut lumas: Vec<f32> = views
        .iter()
        .filter_map(|view| {
            (view.width >= 16 && view.height >= 16 && view.rgba.len() == view.width * view.height * 4)
                .then(|| observed_view_central_luma(&view.rgba, view.width, view.height))
                .flatten()
        })
        .collect();
    if lumas.is_empty() {
        return None;
    }
    lumas.sort_by(f32::total_cmp);
    Some(lumas[lumas.len() / 2])
}

fn rgba_central_luma(rgba: &[u8], width: usize, height: usize) -> Option<f32> {
    if width < 16 || height < 16 || rgba.len() != width * height * 4 {
        return None;
    }
    let x0 = (width as f32 * 0.10).floor() as usize;
    let x1 = (width as f32 * 0.90).ceil().min(width as f32) as usize;
    let y0 = (height as f32 * 0.08).floor() as usize;
    let y1 = (height as f32 * 0.70).ceil().min(height as f32) as usize;
    let rows = y1 - y0;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(rows.max(1));
    let chunk = rows.div_ceil(threads).max(1);
    let scan = |y_start: usize, y_end: usize| -> (f64, u64) {
        let mut sum = 0.0f64;
        let mut count = 0u64;
        for y in y_start..y_end {
            let row = &rgba[y * width * 4..(y + 1) * width * 4];
            for x in x0..x1 {
                let at = x * 4;
                sum += 0.2126 * row[at] as f64
                    + 0.7152 * row[at + 1] as f64
                    + 0.0722 * row[at + 2] as f64;
                count += 1;
            }
        }
        (sum, count)
    };
    let partials: Vec<(f64, u64)> = if threads <= 1 {
        vec![scan(y0, y1)]
    } else {
        use rayon::prelude::*;
        (0..rows.div_ceil(chunk))
            .into_par_iter()
            .map(|part| {
                let start = y0 + part * chunk;
                let end = (start + chunk).min(y1);
                scan(start, end)
            })
            .collect()
    };
    let sum: f64 = partials.iter().map(|p| p.0).sum();
    let count: u64 = partials.iter().map(|p| p.1).sum();
    (count > 0).then(|| (sum / count as f64) as f32)
}

fn srgb_decode_unit(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Inverse of the display pass filmic curve (fxaa.wgsl `tonemap`).
fn inverse_filmic(y: f32) -> f32 {
    let y = y.clamp(0.0, 1.0);
    if y <= 1.0e-5 {
        return 0.0;
    }
    let a = 2.51f32;
    let b = 0.03f32;
    let c = 2.43f32;
    let d = 0.59f32;
    let e = 0.14f32;
    let qa = y * c - a;
    let qb = y * d - b;
    let qc = y * e;
    if qa.abs() < 1.0e-7 {
        return (-qc / qb).clamp(0.0, 64.0);
    }
    let disc = (qb * qb - 4.0 * qa * qc).max(0.0).sqrt();
    let r0 = (-qb + disc) / (2.0 * qa);
    let r1 = (-qb - disc) / (2.0 * qa);
    let mut best = f32::INFINITY;
    for root in [r0, r1] {
        if root.is_finite() && root > 0.0 {
            best = best.min(root);
        }
    }
    if best.is_finite() { best.min(64.0) } else { 0.0 }
}

/// Display luminance (0..255) -> linear scene radiance before `tonemap`/sRGB.
fn display_luma_radiance(luma: f32) -> f32 {
    let encoded = (luma / 255.0).clamp(0.0, 1.0);
    let linear_display = srgb_decode_unit(encoded);
    inverse_filmic(linear_display)
}

/// Damped per-frame auto-exposure closure for the inferred carrier: move the
/// exposure toward the observed-start luma target in display-radiance space.
fn damped_inferred_exposure(exposure: f32, target_luma: f32, measured_luma: f32) -> f32 {
    let want = display_luma_radiance(target_luma);
    let have = display_luma_radiance(measured_luma);
    if !(exposure.is_finite() && want > 0.0 && have > 1.0e-5) {
        return exposure;
    }
    let ratio = (want / have).clamp(0.25, 4.0);
    let damped = 1.0 + (ratio - 1.0) * 0.35;
    (exposure * damped).clamp(0.02, 8.0)
}

/// Core-projection mean/contrast level law derived from the source seed's
/// p-set weighted light channels. Strength `0.4` is a bounded projection
/// correction: it preserves the observed face (composed later) and keeps the
/// temporal handoff/black limits. The WGSL projection shader implements the
/// same law; this reference checks the bounded projection test.
#[cfg(test)]
fn core_display_level(
    target_luma: f32,
    target_contrast: f32,
    measured_luma: f32,
    measured_contrast: f32,
    strength: f32,
) -> (f32, f32) {
    let strength = strength.clamp(0.0, 1.0);
    let mean = measured_luma + strength * (target_luma - measured_luma);
    let target_std = target_contrast * 0.75;
    let ratio = target_std / measured_contrast.max(3.0);
    let contrast = (1.0 + strength * (ratio - 1.0)).clamp(0.7, 2.0);
    (mean, contrast)
}

/// Measure the central world window luma mean/std (10..90% x, 8..70% y) used
/// by the core display projection. The pixel transform itself lives in the
/// renderer's GPU holomovement texture projection pass.
#[cfg(test)]
fn measure_core_display_stats(rgba: &[u8], width: usize, height: usize) -> Option<(f32, f32)> {
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let x0 = (width as f32 * 0.10).floor() as usize;
    let x1 = (width as f32 * 0.90).ceil().min(width as f32) as usize;
    let y0 = (height as f32 * 0.08).floor() as usize;
    let y1 = (height as f32 * 0.70).ceil().min(height as f32) as usize;
    if x1 <= x0 + 4 || y1 <= y0 + 4 {
        return None;
    }
    let rows = y1 - y0;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(rows.max(1));
    let chunk = rows.div_ceil(threads).max(1);
    let scan = |y_start: usize, y_end: usize| -> (f64, f64, u64) {
        let mut sum = 0.0f64;
        let mut sum_sq = 0.0f64;
        let mut count = 0u64;
        for y in y_start..y_end {
            let row = &rgba[y * width * 4..(y + 1) * width * 4];
            for x in x0..x1 {
                let at = x * 4;
                let luma = 0.2126 * row[at] as f64
                    + 0.7152 * row[at + 1] as f64
                    + 0.0722 * row[at + 2] as f64;
                sum += luma;
                sum_sq += luma * luma;
                count += 1;
            }
        }
        (sum, sum_sq, count)
    };
    let partials: Vec<(f64, f64, u64)> = if threads <= 1 {
        vec![scan(y0, y1)]
    } else {
        use rayon::prelude::*;
        (0..rows.div_ceil(chunk))
            .into_par_iter()
            .map(|part| {
                let start = y0 + part * chunk;
                let end = (start + chunk).min(y1);
                scan(start, end)
            })
            .collect()
    };
    let sum: f64 = partials.iter().map(|p| p.0).sum();
    let sum_sq: f64 = partials.iter().map(|p| p.1).sum();
    let count: u64 = partials.iter().map(|p| p.2).sum();
    if count == 0 {
        return None;
    }
    let mean = (sum / count as f64) as f32;
    let variance = (sum_sq / count as f64) - (mean as f64) * (mean as f64);
    Some((mean, variance.max(0.0).sqrt() as f32))
}

fn evidence_pose_sequence(
    bundle: &std::path::Path,
    frames: usize,
    config: &RunConfig,
) -> Result<Vec<rheo_dzog_render::room::RoomCamera>, String> {
    let bytes = std::fs::read(bundle).map_err(|error| format!("evidence poses: {error}"))?;
    let raw = read_section(&bytes, "evidence/appearance")
        .map_err(|error| format!("evidence poses: no evidence/appearance section: {error}"))?;
    let mut views = dzog_seed::evidence::parse_obsv(&raw)
        .map_err(|error| format!("evidence poses: {error}"))?;
    if config.field.stabilize_evidence == Some(true) {
        stabilize_evidence_positions(&mut views);
    }
    let poses = interpolate_evidence_poses(&views, frames);
    if poses.is_empty() {
        return Err("evidence poses: bundle has no observed views".into());
    }
    Ok(poses)
}

/// Measured floor datum from the first observed view carrying dense depth:
/// bottom-centre depth rays hit the floor below the camera. Returns
/// `(floor_y, down_sign, eye_height_m)`.
#[allow(dead_code)]
pub(crate) fn measured_walk_floor(views: &[ObservedView]) -> Option<(f32, f32, f32)> {
    let debug = crate::config::env_walk().debug == Some(true);
    measured_walk_floor_with_debug(views, debug)
}

pub(crate) fn measured_walk_floor_with_debug(
    views: &[ObservedView],
    debug: bool,
) -> Option<(f32, f32, f32)> {
    let v = views
        .iter()
        .find(|v| v.depth_width > 0 && v.depth_height > 0 && !v.depth.is_empty())?;
    let fwd = [
        v.yaw.sin() * v.pitch.cos(),
        v.pitch.sin(),
        v.yaw.cos() * v.pitch.cos(),
    ];
    let right = [v.yaw.cos(), 0.0, -v.yaw.sin()];
    let up = [
        fwd[1] * right[2] - fwd[2] * right[1],
        fwd[2] * right[0] - fwd[0] * right[2],
        fwd[0] * right[1] - fwd[1] * right[0],
    ];
    let aspect = v.width as f32 / v.height.max(1) as f32;
    let tan = (0.5 * v.fov_deg.to_radians()).tan();
    let mut ys: Vec<f32> = Vec::new();
    let mut depths: Vec<f32> = Vec::new();
    // Scan the observed lower-world band, skipping screen-attached masks
    // (observer/HUD/weapon) so an unmasked HUD strip cannot lift the floor
    // datum and crush the walker's eye height.
    let masked = v.rgba.len() == v.width * v.height * 4;
    for iv in 0..7 {
        for iu in 0..7 {
            let u = 0.35 + 0.05 * iu as f32;
            let vv = 0.76 + 0.02 * iv as f32;
            let x = ((u * v.depth_width as f32) as usize).min(v.depth_width - 1);
            let y = ((vv * v.depth_height as f32) as usize).min(v.depth_height - 1);
            if masked {
                let vx = ((u * v.width as f32) as usize).min(v.width - 1);
                let vy = ((vv * v.height as f32) as usize).min(v.height - 1);
                if v.rgba[(vy * v.width + vx) * 4 + 3] < 128 {
                    continue;
                }
            }
            let d = v.depth[y * v.depth_width + x];
            if !(d.is_finite() && d > 0.2 && d < 80.0) {
                continue;
            }
            depths.push(d);
            let ray = [
                fwd[0] + right[0] * (2.0 * u - 1.0) * tan * aspect
                    + up[0] * (1.0 - 2.0 * vv) * tan,
                fwd[1] + right[1] * (2.0 * u - 1.0) * tan * aspect
                    + up[1] * (1.0 - 2.0 * vv) * tan,
                fwd[2] + right[2] * (2.0 * u - 1.0) * tan * aspect
                    + up[2] * (1.0 - 2.0 * vv) * tan,
            ];
            let denom = ray[0] * fwd[0] + ray[1] * fwd[1] + ray[2] * fwd[2];
            if denom <= 1.0e-4 {
                continue;
            }
            let t = d / denom;
            ys.push(v.position[1] + ray[1] * t);
        }
    }
    if ys.is_empty() {
        return None;
    }
    // A flat depth field (e.g. screen-space raycast captures) has no
    // measured floor plane; let the authored room datum stand instead of
    // inventing a tilted plane from nearly constant depth.
    if depths.len() >= 8 {
        let mut sorted_depths = depths.clone();
        sorted_depths.sort_by(f32::total_cmp);
        let dmed = sorted_depths[sorted_depths.len() / 2];
        let dspan = sorted_depths[sorted_depths.len() - 1] - sorted_depths[0];
        if dmed > 0.0 && dspan / dmed < 0.08 {
            return None;
        }
    }
    ys.sort_by(f32::total_cmp);
    if debug {
        let n = ys.len();
        eprintln!(
            "walk: floor samples n {n} min {:.2} p25 {:.2} p50 {:.2} p75 {:.2} max {:.2}",
            ys[0], ys[n / 4], ys[n / 2], ys[(3 * n) / 4], ys[n - 1]
        );
    }
    let floor_y = ys[ys.len() / 2];
    let down = if floor_y >= v.position[1] { 1.0 } else { -1.0 };
    let eye = (floor_y - v.position[1]).abs();
    (0.6..=2.6).contains(&eye).then_some((floor_y, down, eye))
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn load_observer_record(bundle: &Path) -> Option<rheo_dzog::observer::ObserverRecord> {
    let bytes = std::fs::read(bundle).ok()?;
    dzog_seed::observer::observe_bundle(
        &bytes,
        &dzog_seed::observer::ObserverOptions::default(),
    )
    .ok()
}

/// Unified runtime trace: one JSONL facility for route/lighting/completion
/// events instead of ad-hoc debug environment switches.
struct RuntimeTrace {
    file: Option<std::fs::File>,
}

impl RuntimeTrace {
    fn new(path: Option<&Path>) -> Self {
        let file = path.and_then(|path| {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::File::create(path).ok()
        });
        Self { file }
    }

    fn event(&mut self, kind: &str, fields: serde_json::Value) {
        let Some(file) = self.file.as_mut() else {
            return;
        };
        use std::io::Write as _;
        let mut event = serde_json::Map::new();
        event.insert("schema".into(), serde_json::json!("rheo-play-trace/1"));
        event.insert("event".into(), serde_json::json!(kind));
        if let Some(object) = fields.as_object() {
            for (key, value) in object {
                event.insert(key.clone(), value.clone());
            }
        }
        let _ = writeln!(file, "{}", serde_json::Value::Object(event));
    }
}

/// Cinematic first-person walk camera shaping.
///
/// The walk planner returns a 4-neighbour grid path: its raw per-cell tangent
/// alternates in 90° steps and a per-waypoint yaw clamp turns that into
/// back-and-forth whip. The camera is not the planner: it samples a smoothed
/// path with forward look-ahead and a damped, rate-limited heading (one
/// continuous physical law, no per-game branch). Positions stay on walkable
/// support cells; the initial observed view blends out over a short intro.
const WALK_POSITION_SMOOTH_M: f32 = 0.42;
const WALK_CAMERA_SAMPLE_M: f32 = 0.08;
/// Door-form chambers frame their measured accent leaf off-center toward the
/// approach-side flank (radians), keeping wall/corridor context beside the door.
const DOOR_FORM_FRAME_OFFSET: f32 = -0.30;
const WALK_YAW_LOOKAHEAD_S: f32 = 0.55;
const WALK_YAW_TAU_S: f32 = 0.40;
const WALK_YAW_RATE_TAU_S: f32 = 0.10;
const WALK_YAW_RATE_LIMIT: f32 = 1.15;
const WALK_INTRO_BLEND_S: f32 = 0.55;

fn wrap_angle(angle: f32) -> f32 {
    let mut out = angle;
    while out > std::f32::consts::PI {
        out -= std::f32::consts::TAU;
    }
    while out < -std::f32::consts::PI {
        out += std::f32::consts::TAU;
    }
    out
}

fn polyline_cumulative(points: &[[f32; 2]]) -> (Vec<f32>, f32) {
    let mut cumulative = Vec::with_capacity(points.len());
    cumulative.push(0.0f32);
    for pair in points.windows(2) {
        let d = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        cumulative.push(cumulative.last().copied().unwrap_or(0.0) + d);
    }
    let total = cumulative.last().copied().unwrap_or(0.0);
    (cumulative, total)
}

fn sample_polyline(points: &[[f32; 2]], cumulative: &[f32], s: f32) -> [f32; 2] {
    if points.is_empty() {
        return [0.0, 0.0];
    }
    if s <= 0.0 || cumulative.len() <= 1 {
        return points[0];
    }
    let total = *cumulative.last().unwrap_or(&0.0);
    if s >= total {
        return *points.last().unwrap_or(&points[0]);
    }
    let mut lo = 0usize;
    let mut hi = cumulative.len() - 1;
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if cumulative[mid] <= s {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let span = (cumulative[hi] - cumulative[lo]).max(1.0e-9);
    let t = ((s - cumulative[lo]) / span).clamp(0.0, 1.0);
    [
        points[lo][0] + (points[hi][0] - points[lo][0]) * t,
        points[lo][1] + (points[hi][1] - points[lo][1]) * t,
    ]
}

/// True when the straight camera chord crosses only physically free support
/// cells (not the eroded body mask, not blocked/void cells). Used to cap the
/// look-ahead at the farthest path point in line of sight.
fn walk_los_clear(
    support: &crate::nav::FieldSupport,
    from: [f32; 2],
    to: [f32; 2],
) -> bool {
    let dx = to[0] - from[0];
    let dz = to[1] - from[1];
    let distance = dx.hypot(dz);
    if distance <= 1.0e-4 {
        return true;
    }
    let cell = support.cell.max(1.0e-4);
    let steps = ((distance / (cell * 0.5)).ceil() as usize).max(1);
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let x = from[0] + dx * t;
        let z = from[1] + dz * t;
        let ix = ((x - support.min_x) / cell).floor();
        let iz = ((z - support.min_z) / cell).floor();
        if !ix.is_finite()
            || !iz.is_finite()
            || ix < 0.0
            || iz < 0.0
            || ix >= support.width as f32
            || iz >= support.height as f32
        {
            return false;
        }
        let index = iz as usize * support.width + ix as usize;
        if support.blocked[index] || support.ground[index].is_none() {
            return false;
        }
    }
    true
}

fn cinematic_walk_poses(
    raw_path: &[[f32; 3]],
    support: &crate::nav::FieldSupport,
    eye: f32,
    speed: f32,
    fov_deg: f32,
    roll: f32,
    first_view: Option<&ObservedView>,
) -> Vec<rheo_dzog_render::room::RoomCamera> {
    let mut raw: Vec<[f32; 2]> = Vec::new();
    for point in raw_path {
        if !point[0].is_finite() || !point[2].is_finite() {
            continue;
        }
        if raw
            .last()
            .is_none_or(|last| (point[0] - last[0]).hypot(point[2] - last[1]) > 1.0e-4)
        {
            raw.push([point[0], point[2]]);
        }
    }
    if raw.is_empty() {
        return Vec::new();
    }
    let speed = speed.max(0.2);
    // 1) Uniform arc sampling of the planner path, then a Gaussian smooth of
    // the horizontal path accepted only where the support remains walkable.
    let (raw_cum, raw_total) = polyline_cumulative(&raw);
    let raw_count = ((raw_total / WALK_CAMERA_SAMPLE_M).ceil() as usize).max(1) + 1;
    let raw_uniform: Vec<[f32; 2]> = (0..raw_count)
        .map(|i| sample_polyline(&raw, &raw_cum, i as f32 * WALK_CAMERA_SAMPLE_M))
        .collect();
    let sigma = WALK_POSITION_SMOOTH_M;
    let radius = ((3.0 * sigma / WALK_CAMERA_SAMPLE_M).ceil() as usize).max(1);
    let mut smooth = Vec::with_capacity(raw_uniform.len());
    for i in 0..raw_uniform.len() {
        if i == 0 || i + 1 == raw_uniform.len() {
            smooth.push(raw_uniform[i]);
            continue;
        }
        let mut sum = [0.0f64; 2];
        let mut total_w = 0.0f64;
        for offset in -(radius as i32)..=(radius as i32) {
            let j = (i as i32 + offset).clamp(0, raw_uniform.len() as i32 - 1) as usize;
            let d = offset as f32 * WALK_CAMERA_SAMPLE_M;
            let w = (-0.5 * (d / sigma).powi(2)).exp() as f64;
            sum[0] += raw_uniform[j][0] as f64 * w;
            sum[1] += raw_uniform[j][1] as f64 * w;
            total_w += w;
        }
        let avg = [
            (sum[0] / total_w) as f32,
            (sum[1] / total_w) as f32,
        ];
        // Preserve collision clearance: accept the smoothed point when the
        // eroded walkable support allows it, else blend back toward the raw
        // planner cell (never step through a wall for a prettier curve).
        let mut accepted = raw_uniform[i];
        for alpha in [1.0f32, 0.65, 0.35] {
            let candidate = [
                raw_uniform[i][0] + (avg[0] - raw_uniform[i][0]) * alpha,
                raw_uniform[i][1] + (avg[1] - raw_uniform[i][1]) * alpha,
            ];
            if support.walkable_at(candidate[0], candidate[1]) {
                accepted = candidate;
                break;
            }
        }
        smooth.push(accepted);
    }
    // 2) Re-sample the smoothed path at a fine uniform arc step for the
    // camera; ground height comes from the support so eye height is constant.
    let (smooth_cum, smooth_total) = polyline_cumulative(&smooth);
    let sample_count = ((smooth_total / WALK_CAMERA_SAMPLE_M).ceil() as usize).max(1) + 1;
    let mut positions: Vec<[f32; 2]> = Vec::with_capacity(sample_count);
    let mut camera_y: Vec<f32> = Vec::with_capacity(sample_count);
    let mut arcs: Vec<f32> = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let s = (i as f32 * WALK_CAMERA_SAMPLE_M).min(smooth_total);
        let point = sample_polyline(&smooth, &smooth_cum, s);
        positions.push(point);
        arcs.push(s);
    }
    // Start the camera path on the observed first view's xz (a cell-centre
    // offset at most); translate the whole path only when every shifted sample
    // remains on walkable support, else decay the small offset over the intro.
    let mut start_offset = [0.0f32; 2];
    if let Some(first) = first_view {
        let dx = first.position[0] - positions[0][0];
        let dz = first.position[2] - positions[0][1];
        let shifted: Vec<[f32; 2]> = positions
            .iter()
            .map(|point| [point[0] + dx, point[1] + dz])
            .collect();
        if shifted
            .iter()
            .all(|point| support.walkable_at(point[0], point[1]))
        {
            positions = shifted;
        } else {
            start_offset = [dx, dz];
        }
    }
    for point in &positions {
        let ground = support
            .ground_at(point[0], point[1])
            .unwrap_or(support.floor_y);
        camera_y.push(ground - support.down_y * eye);
    }
    // 3) Heading target: look-ahead tangent (leads into a turn instead of
    // snapping at the corner), then a critically damped rate-limited tracker.
    // Look ahead far enough to lead room openings; line-of-sight caps the
    // target before a blocking wall or corner.
    let lookahead = (speed * WALK_YAW_LOOKAHEAD_S).clamp(2.0, 3.2);
    let mut targets = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let s = arcs[i];
        let max_ahead = (s + lookahead).min(smooth_total);
        let pa = positions[i];
        let mut ahead = s;
        let steps = ((max_ahead - s) / WALK_CAMERA_SAMPLE_M).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let cursor = if k == steps {
                max_ahead
            } else {
                (s + k as f32 * WALK_CAMERA_SAMPLE_M).min(max_ahead)
            };
            let candidate = sample_polyline(&smooth, &smooth_cum, cursor);
            if walk_los_clear(support, pa, candidate) && cursor > ahead {
                ahead = cursor;
            }
        }
        let pb = sample_polyline(&smooth, &smooth_cum, ahead);
        let (mut dx, mut dz) = (pb[0] - pa[0], pb[1] - pa[1]);
        if dx.hypot(dz) < 0.02 {
            let behind = (s - lookahead * 0.5).max(0.0);
            let p0 = sample_polyline(&smooth, &smooth_cum, behind);
            dx = pa[0] - p0[0];
            dz = pa[1] - p0[1];
        }
        if dx.hypot(dz) >= 1.0e-4 {
            targets.push(dx.atan2(dz));
        } else if let Some(previous) = targets.last().copied() {
            targets.push(previous);
        } else {
            targets.push(0.0);
        }
    }
    let mut yaws = vec![targets[0]; sample_count];
    // When starting on an observed view, its recorded heading is the initial
    // camera state; the rate-limited tracker smoothly turns onto the path.
    let mut yaw = first_view.map_or(targets[0], |first| first.yaw);
    yaws[0] = yaw;
    let mut rate = 0.0f32;
    for i in 1..sample_count {
        let dt = ((arcs[i] - arcs[i - 1]) / speed).max(1.0e-4);
        let error = wrap_angle(targets[i] - yaw);
        let desired_rate =
            (error / WALK_YAW_TAU_S).clamp(-WALK_YAW_RATE_LIMIT, WALK_YAW_RATE_LIMIT);
        let alpha = 1.0 - (-dt / WALK_YAW_RATE_TAU_S).exp();
        rate += (desired_rate - rate) * alpha;
        rate = rate.clamp(-WALK_YAW_RATE_LIMIT, WALK_YAW_RATE_LIMIT);
        yaw = wrap_angle(yaw + rate * dt);
        yaws[i] = yaw;
    }
    // 4) Build camera poses. When a measured first view exists (forward
    // showcase), start on it and blend to the smoothed walk camera over the
    // intro; this removes the old first-frame position/yaw pop while keeping
    // the observed start pose exact for capture playback.
    let mut poses = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let t = arcs[i] / speed;
        let w = if first_view.is_some() {
            let u = (t / WALK_INTRO_BLEND_S).clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        } else {
            1.0
        };
        let mut pose = rheo_dzog_render::room::RoomCamera {
            position: [
                positions[i][0] + start_offset[0] * (1.0 - w),
                camera_y[i],
                positions[i][1] + start_offset[1] * (1.0 - w),
            ],
            yaw: yaws[i],
            pitch: 0.0,
            fov_deg,
        };
        if let Some(first) = first_view {
            // At sample 0 this is exactly the observed view (start offset and
            // height/pitch ease out over the intro; no speed lurch).
            pose.position[1] = first.position[1] + (pose.position[1] - first.position[1]) * w;
            pose.pitch = first.pitch * (1.0 - w);
            pose.fov_deg = first.fov_deg + (fov_deg - first.fov_deg) * w;
        }
        poses.push(pose);
        let _ = roll;
    }
    poses
}

/// Blend a route-fallback path from the certified first observed view into the
/// route spine over the same intro window as the support walk. Frame 0 is the
/// exact observed start pose; the route pose is recovered by the end of the
/// intro. This keeps showcase/free-roam clips from bypassing the observed seed
/// when the collision support path is too short for the support walk.
fn blend_route_observed_start(
    poses: &mut [rheo_dzog_render::room::RoomCamera],
    first: Option<&ObservedView>,
    speed: f32,
) {
    let Some(first) = first else { return };
    let Some(origin) = poses.first() else { return };
    let offset = [
        first.position[0] - origin.position[0],
        first.position[1] - origin.position[1],
        first.position[2] - origin.position[2],
    ];
    let speed = speed.max(0.2);
    let mut arc = 0.0f32;
    let mut previous = origin.position;
    for pose in poses.iter_mut() {
        let base_yaw = pose.yaw;
        let base_pitch = pose.pitch;
        let base_fov = pose.fov_deg;
        let step = [
            pose.position[0] - previous[0],
            pose.position[1] - previous[1],
            pose.position[2] - previous[2],
        ];
        arc += step[0].hypot(step[1]).hypot(step[2]);
        previous = pose.position;
        let u = (arc / speed / WALK_INTRO_BLEND_S).clamp(0.0, 1.0);
        let w = u * u * (3.0 - 2.0 * u);
        pose.position[0] += offset[0] * (1.0 - w);
        pose.position[1] += offset[1] * (1.0 - w);
        pose.position[2] += offset[2] * (1.0 - w);
        pose.yaw = wrap_angle(first.yaw + wrap_angle(base_yaw - first.yaw) * w);
        pose.pitch = first.pitch * (1.0 - w) + base_pitch * w;
        pose.fov_deg = first.fov_deg + (base_fov - first.fov_deg) * w;
    }
}

fn source_walk_speed(
    bundle: &Path,
    record: Option<&rheo_dzog::observer::ObserverRecord>,
    override_speed: Option<f32>,
) -> f32 {
    if let Some(speed) = override_speed.filter(|speed| speed.is_finite() && *speed > 0.0) {
        return speed;
    }
    if let Some(record) = record {
        return rheo_dzog::observer::observer_walk_speed(record);
    }
    std::fs::read(bundle)
        .ok()
        .and_then(|bytes| {
            dzog_seed::observer::observe_bundle(
                &bytes,
                &dzog_seed::observer::ObserverOptions::default(),
            )
            .ok()
        })
        .map(|record| rheo_dzog::observer::observer_walk_speed(&record))
        .unwrap_or(rheo_dzog::observer::SOURCE_WALK_FALLBACK_SPEED)
}

fn record(
    authored: &RoomScene,
    bodies: &[BodyTrack],
    options: &PlayOptions,
    config: &ResolvedConfig,
) -> Result<(), String> {
    let record_start = std::time::Instant::now();
    let profile_timing = config.config.diagnostic.startup_timing == Some(true);
    let profile = |label: &str, at: std::time::Instant| {
        if profile_timing {
            eprintln!("profile: {label} at {:.2} s", at.elapsed().as_secs_f32());
        }
    };
    let mut trace = RuntimeTrace::new(options.trace.as_deref());
    trace.event("config", config.manifest_json());
    let observer_record = load_observer_record(&options.bundle);
    let scene_base = authored.options.scene_base;
    // One runtime adapter for every bundle input: scene/observed/mesh/density/
    // support/field atlas are decoded by the same code the window uses.
    let runtime = crate::scene_runtime::headless_scene_runtime(
        &options.bundle,
        Some(authored.clone()),
        config,
    )?;
    profile("scene_runtime loaded", record_start);
    let crate::scene_runtime::SceneRuntime {
        observed: runtime_observed,
        mesh: runtime_mesh,
        density: runtime_density,
        support: runtime_support,
        field_texture: runtime_field_texture,
        seed: runtime_seed,
        carrier: runtime_carrier,
        config: _,
        frame_scale: _,
        bundle: _,
        scene: _,
        walk_cell: _,
        scene_floor: runtime_scene_floor,
        scene_floor_source: runtime_scene_floor_source,
        processes: mut process_timeline,
    } = runtime;
    let observed_world_for_core = std::fs::read(&options.bundle)
        .ok()
        .and_then(|bytes| {
            read_section(&bytes, rheo_dzog::observed_world::OBSERVED_WORLD_SECTION).ok()
        })
        .and_then(|raw| rheo_dzog::observed_world::ObservedWorld::decode(&raw).ok());
    // Core-seed bundles use the propagated core observer projection; legacy
    // bundles keep the direct projection and byte-identical evidence.
    let has_core_holomovement = std::fs::read(&options.bundle)
        .ok()
        .is_some_and(|bytes| read_section(&bytes, "holomovement").is_ok());
    let core_motif_charts: Vec<rheo_dzog::holomovement_bridge::MotifChartExtraction> =
        std::fs::read(&options.bundle)
            .ok()
            .and_then(|bytes| read_section(&bytes, "holomovement").ok())
            .map(|raw| {
                let seed = if raw.starts_with(b"HSEED4\x00\x01") {
                    rheo_dzog::holomovement_bridge::CoreSeed::decode_hseed4(&raw).ok()
                } else {
                    std::str::from_utf8(&raw).ok().and_then(|text| {
                        rheo_dzog::holomovement_bridge::CoreSeed::decode_json(text).ok()
                    })
                };
                seed.map(|seed| seed.motif_charts).unwrap_or_default()
            })
            .unwrap_or_default();
    let mut core_display_target = observed_world_for_core.as_ref().and_then(|world| {
        if has_core_holomovement {
            rheo_dzog::holomovement_bridge::core_display_target_propagated_from_observed_world(
                world,
                1.0 / options.fps.max(1.0) as f64,
                1,
            )
            .ok()
        } else {
            rheo_dzog::holomovement_bridge::core_display_target_from_observed_world(world).ok()
        }
    });
    let core_render_projection = observed_world_for_core.as_ref().and_then(|world| {
        rheo_dzog::holomovement_bridge::core_render_projection_from_observed_world(
            world,
            1.0 / options.fps.max(1.0) as f64,
            1,
        )
        .ok()
    });
    let core_lighting_calibration = core_render_projection
        .as_ref()
        .map(|projection| projection.lighting_calibration());
    let core_material_closure = runtime_seed.as_ref().and_then(|seed| {
        rheo_dzog::holomovement_bridge::core_material_closure_from_seed(seed)
            .ok()
            .map(|closure| {
                rheo_dzog::transport_moment::MaterialClosure::from_core_material(&closure)
            })
    });

    let mut core_intervention_beable = if has_core_holomovement {
        observed_world_for_core.as_ref().and_then(|world| {
            rheo_dzog::holomovement_bridge::intervention_beable_from_observed_world(
                world,
                1.0 / options.fps.max(1.0) as f64,
            )
            .ok()
        })
    } else {
        None
    };
    let diagnostics = &config.config.diagnostic;
    let field_config = &config.config.field;
    let actor_config = &config.config.actor;
    let observed_first_pose = runtime_observed
        .views
        .first()
        .map(|view| (view.position, view.yaw, view.pitch, view.fov_deg));
    // Views are needed even on the scene base: they are the camera envelope
    // that builds walk support, and the registered pose still blits its own
    // frame (the identity control). Only the reprojection *appearance* is
    // disabled, below.
    let observed_field = if config.config.carrier.observed_field == Some(false) {
        ObservedField {
            views: Vec::new(),
            panels: Vec::new(),
            surfels: Vec::new(),
            cell: 0.0,
        }
    } else {
        runtime_observed
    };
    // The field is camera-independent; a dump lets the generator segment the
    // live support outside the player (measurement, not eyesight).
    if let Some(path) = diagnostics.dump_surfels.as_deref() {
        if let Err(error) = dump_surfels(path, &observed_field) {
            eprintln!("surfel dump: {error}");
        }
    }
    let stream_disabled = config.config.stream.disable == Some(true)
        || config.config.legacy.no_holon == Some(true);
    // One field atlas load feeds both the architecture form compile (per
    // material field tile) and the renderer texture upload.
    let mut field_texture_upload = runtime_field_texture;
    if let Some(path) = options.appearance_overlay.as_deref() {
        let field = field_texture_upload
            .as_mut()
            .ok_or("appearance overlay requires a bundle field_materials section")?;
        let applied = apply_appearance_overlay(field, &options.bundle, path)?;
        eprintln!("appearance overlay: {applied} material p-sets from {}", path.display());
    }
    let seed_lighting = if let Some(projection) = core_render_projection.as_ref() {
        Some(rheo_dzog::transport_moment::LightingClosure::from_core_projection(projection))
    } else {
        runtime_seed
            .as_ref()
            .map(rheo_dzog::transport_moment::LightingClosure::from_seed)
    };
    let mut measured_flatness = 0.0f32;
    let mut contrast_flatness: Option<f32> = None;
    if let Some((ratio, flatness)) = runtime_seed
        .as_ref()
        .and_then(|seed| measured_shading_flatness(seed, field_texture_upload.as_ref()))
    {
        measured_flatness = flatness;
        contrast_flatness = Some(flatness);
        let (ambient, direct) =
            architecture_contrast_law(seed_lighting.as_ref(), contrast_flatness);
        eprintln!(
            "measured shading: field/texture ratio {ratio:.2} -> flatness {flatness:.2}; architecture ambient contrast {ambient:.2}, light contrast {direct:.2}"
        );
    }
    let (adaptive_ambient_contrast, adaptive_light_contrast) =
        architecture_contrast_law(seed_lighting.as_ref(), contrast_flatness);
    // Flat/fullbright captures carry display-referred order palettes; keep
    // measured absolute palette brightness there, normalized reflectance for
    // lit captures with real light pools.
    let mut appearance_runtime = config.config.appearance.clone();
    appearance_runtime.order_palette_absolute = measured_flatness >= 0.99;
    // Per-seed solver result lives next to the bundle (`<stem>.fit.json`) or
    // at RHEO_ARCH_FIT; env RHEO_FIT_* overrides still win for solver trials.
    let mut bundle_arch_fit = rheo_dzog::unfoldment::ArchFit::default();
    let mut fit_ambient_r: Option<f32> = None;
    let mut fit_ambient_g: Option<f32> = None;
    let mut fit_ambient_b: Option<f32> = None;
    let mut fit_light_gain: Option<f32> = None;
    let mut fit_bounce_gain: Option<f32> = None;
    let mut fit_sky_gain: Option<f32> = None;
    let fit_cfg = &config.config.fit;
    {
        let explicit_fit = fit_cfg.path.is_some();
        let allow_fit_geometry = explicit_fit || fit_cfg.geometry.unwrap_or(false);
        let allow_fit_lighting = explicit_fit || fit_cfg.lighting.unwrap_or(false);
        let fit_path = fit_cfg
            .path
            .clone()
            .unwrap_or_else(|| options.bundle.with_extension("fit.json"));
        if let Ok(text) = std::fs::read_to_string(&fit_path)
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
            && let Some(params) = value.get("params").and_then(|v| v.as_object())
        {
            let get = |k: &str| params.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
            // Production geometry comes from the seed-derived frame. Stale
            // per-bundle fit geometry/lighting requires explicit opt-in (or an
            // explicit RHEO_ARCH_FIT path for solver trials).
            if allow_fit_geometry {
                if let Some(v) = get("stage_fraction") { bundle_arch_fit.stage_fraction = v; }
                if let Some(v) = get("half_width") { bundle_arch_fit.half_width = Some(v); }
                if let Some(v) = get("floor_y") { bundle_arch_fit.floor_y = Some(v); }
                if let Some(v) = get("ceil_y") { bundle_arch_fit.ceil_y = Some(v); }
                if let Some(v) = get("door_bottom") { bundle_arch_fit.door_bottom = v; }
                if let Some(v) = get("door_top") { bundle_arch_fit.door_top = v; }
                if let Some(v) = get("panel_offset") { bundle_arch_fit.panel_offset = v; }
                if let Some(v) = get("panel_half") { bundle_arch_fit.panel_half = v; }
                if let Some(v) = get("lamp_y_offset") { bundle_arch_fit.lamp_y_offset = v; }
            }
            if allow_fit_lighting {
                if let Some(v) = get("gain") { bundle_arch_fit.gain = v; }
                if let Some(v) = get("wall_gain") { bundle_arch_fit.wall_gain = v; }
                if let Some(v) = get("floor_gain") { bundle_arch_fit.floor_gain = v; }
                if let Some(v) = get("facade_gain") { bundle_arch_fit.facade_gain = v; }
                if let Some(v) = get("stone_gain") { bundle_arch_fit.stone_gain = v; }
                if let Some(v) = get("ambient_r") { fit_ambient_r = Some(v); }
                if let Some(v) = get("ambient_g") { fit_ambient_g = Some(v); }
                if let Some(v) = get("ambient_b") { fit_ambient_b = Some(v); }
                if let Some(v) = get("light_gain") { fit_light_gain = Some(v); }
                if let Some(v) = get("bounce_gain") { fit_bounce_gain = Some(v); }
                if let Some(v) = get("sky_gain") { fit_sky_gain = Some(v); }
                if let Some(v) = get("sky_visual_gain") { bundle_arch_fit.sky_visual_gain = v; }
            }
            if allow_fit_geometry || allow_fit_lighting {
                eprintln!("architecture fit loaded from {}", fit_path.display());
            }
        }
        fit_cfg.apply_to_arch_fit(&mut bundle_arch_fit);
    }
    let measured_floor = if options.walk {
        runtime_support.as_ref().map(|runtime| {
            (
                runtime.support.floor_y,
                runtime.support.down_y,
                runtime.eye,
            )
        })
    } else {
        None
    };
    let env_walk_floor = config
        .config
        .walk
        .floor
        .map(|floor| (floor[0], floor[1]));
    let mut walk_summary = serde_json::json!({
        "schema": "rheo-walk-summary/1",
        "enabled": options.walk,
        "scene_floor": runtime_scene_floor,
        "scene_floor_source": runtime_scene_floor_source,
    });
    if options.walk
        && env_walk_floor.is_none()
        && let Some((floor_y, down, eye)) = measured_floor
    {
        let view = observed_field
            .views
            .iter()
            .find(|v| v.depth_width > 0 && v.depth_height > 0 && !v.depth.is_empty())
            .map(|v| v.name.as_str())
            .unwrap_or("view");
        if let Some(object) = walk_summary.as_object_mut() {
            object.insert("floor".into(), serde_json::json!(floor_y));
            object.insert("floor_down".into(), serde_json::json!(down));
            object.insert("floor_eye".into(), serde_json::json!(eye));
            object.insert("floor_view".into(), serde_json::json!(view));
        }
        eprintln!(
            "walk: floor from {view} depth: y {floor_y:.2}, down {down:+.0}, eye {eye:.2} m"
        );
    }
    let mut closure_digest: Option<String> = None;
    let mut closure_summary: Option<serde_json::Value> = None;
    let mut route_digest: Option<String> = None;
    let mut route_visited: Vec<usize> = Vec::new();
    let mut support_carrier_summary: Option<serde_json::Value> = None;
    let (
        mut stream_state,
        mut architecture_forms,
        mut architecture_carriers,
        mut architecture_metrics,
    ) = if !stream_disabled
        && authored.options.holon_pack.is_some()
        && let Ok(bytes) = std::fs::read(&options.bundle)
        && let Some(seed) = runtime_seed.clone()
    {
        let capture_subspace = read_section(
            &bytes,
            rheo_dzog::capture::ASSESSMENT_SECTION,
        )
        .ok()
        .and_then(|raw| rheo_dzog::capture::decode_assessment(&raw).ok())
        .map(|model| rheo_dzog::capture::ProjectionSubspace::from_model(&model));
        if let Some(subspace) = &capture_subspace {
            eprintln!(
                "capture subspace {:?} confidence {:.3}",
                subspace.kind, subspace.confidence
            );
        }
        let lighting = seed_lighting
            .unwrap_or_else(|| rheo_dzog::transport_moment::LightingClosure::from_seed(&seed));
        bundle_arch_fit.ambient = lighting.ambient;
        bundle_arch_fit.light_gain = lighting.light_gain;
        bundle_arch_fit.bounce_gain = lighting.bounce_gain;
        bundle_arch_fit.sky_gain = lighting.sky_gain;
        if fit_cfg.lighting == Some(true) {
            if let Some(v) = fit_ambient_r { bundle_arch_fit.ambient[0] = v; }
            if let Some(v) = fit_ambient_g { bundle_arch_fit.ambient[1] = v; }
            if let Some(v) = fit_ambient_b { bundle_arch_fit.ambient[2] = v; }
            if let Some(v) = fit_light_gain { bundle_arch_fit.light_gain = v; }
            if let Some(v) = fit_bounce_gain { bundle_arch_fit.bounce_gain = v; }
            if let Some(v) = fit_sky_gain { bundle_arch_fit.sky_gain = v; }
        }
        if let Some(core) = core_lighting_calibration.as_ref() {
            let ambient = core.ambient_scale as f32;
            let direct = core.direct_scale as f32;
            let material = core.material_scale as f32;
            for channel in &mut bundle_arch_fit.ambient {
                *channel *= ambient;
            }
            bundle_arch_fit.light_gain *= direct;
            bundle_arch_fit.bounce_gain *= 0.5 + 0.5 * material;
            bundle_arch_fit.sky_gain *= 0.5 + 0.5 * ambient;
        }
        // Configured fit overrides still win for solver trials.
        fit_cfg.apply_to_arch_fit(&mut bundle_arch_fit);
        let step: f32 = config
            .config
            .stream
            .step
            .filter(|v: &f32| v.is_finite() && *v >= 1.0)
            .unwrap_or(DEFAULT_STREAM_STEP);
        let pack = authored.options.holon_pack.as_ref().unwrap().clone();
        // One floor datum for walk support and architecture: the measured
        // depth floor (or explicit RHEO_WALK_FLOOR) feeds derive_seed_frame
        // so camera eye height and rendered floor planes agree.
        let floor = if options.walk {
            env_walk_floor
                .map(|(y, _)| y)
                .or_else(|| measured_floor.map(|(y, _, _)| y))
        } else {
            None
        };
        // The progression frame is the certified first observed view's camera
        // basis — the same basis `dzog-gen --unfold-scene` used to unfold the
        // seed — not the authored scene camera (their yaw conventions differ).
        let first_view = observed_first_pose;
        let progression_axis = Some(first_view.map_or(
            [
                authored.camera.yaw.sin(),
                0.0,
                authored.camera.yaw.cos(),
            ],
            |(_position, yaw, _pitch, _fov)| [yaw.sin(), 0.0, yaw.cos()],
        ));
        let progression_origin = Some(first_view.map_or(
            [authored.camera.position[0], authored.camera.position[2]],
            |(position, _yaw, _pitch, _fov)| [position[0], position[2]],
        ));
        let mut window_dims = [
            pack.dims[0] as usize,
            pack.dims[1] as usize,
            pack.dims[2] as usize,
        ];
        let mut window_origin = pack.support_origin;
        if options.walk {
            // Size the resident window to the whole source-paced walk span so
            // recording never recenters mid-clip (recentering re-uploads the
            // GI/shadow support and pops lighting for one frame).
            let speed = source_walk_speed(
                &options.bundle,
                observer_record.as_ref(),
                config.config.walk.speed,
            );
            let span = (speed * options.frames.max(1) as f32 / options.fps.max(1.0e-3))
                .clamp(4.0, 64.0);
            let axis = first_view.map_or(
                [authored.camera.yaw.sin(), authored.camera.yaw.cos()],
                |(_position, yaw, _pitch, _fov)| [yaw.sin(), yaw.cos()],
            );
            let start = progression_origin.unwrap_or([0.0, 0.0]);
            let end = [start[0] + axis[0] * span, start[1] + axis[1] * span];
            // Forward/back margin along the source progression plus a lateral
            // apron so a curved collision-free or spine path never crosses the
            // window edge mid-recording.
            let along = 2.0f32;
            let lateral = 6.0f32;
            let perp = [-axis[1], axis[0]];
            let fwd0 = [start[0] - axis[0] * along, start[1] - axis[1] * along];
            let fwd1 = [end[0] + axis[0] * along, end[1] + axis[1] * along];
            let corners = [
                [fwd0[0] + perp[0] * lateral, fwd0[1] + perp[1] * lateral],
                [fwd0[0] - perp[0] * lateral, fwd0[1] - perp[1] * lateral],
                [fwd1[0] + perp[0] * lateral, fwd1[1] + perp[1] * lateral],
                [fwd1[0] - perp[0] * lateral, fwd1[1] - perp[1] * lateral],
            ];
            let min_x = corners.iter().map(|c| c[0]).fold(f32::INFINITY, f32::min);
            let max_x = corners.iter().map(|c| c[0]).fold(f32::NEG_INFINITY, f32::max);
            let min_z = corners.iter().map(|c| c[1]).fold(f32::INFINITY, f32::min);
            let max_z = corners.iter().map(|c| c[1]).fold(f32::NEG_INFINITY, f32::max);
            let cell = pack.support_cell.max(1.0e-4);
            let need_x = ((max_x - min_x) / cell).ceil() as usize;
            let need_z = ((max_z - min_z) / cell).ceil() as usize;
            window_dims[0] = need_x.clamp(window_dims[0], 256);
            window_dims[2] = need_z.clamp(window_dims[2], 256);
            window_origin[0] = min_x;
            window_origin[2] = min_z;
        }
        let win_options = WindowOptions {
            dims: window_dims,
            cell: pack.support_cell,
            motor_min_scale: 0,
            max_regions: 250_000,
            max_breadth: 6,
            progression_axis,
            progression_origin,
            toroidal_period_m: config.config.stream.toroidal_period_m,
            periodic_tiling: config.config.legacy.periodic == Some(true),
            observed_only: config.config.generator.observed_only == Some(true),
            // Production default: observed-contact projection (with observed
            // feature/lamp closure and periodic seed-motor continuation) is
            // the exact architecture path; RHEO_GRAMMAR_BASELINE=1 keeps the
            // archived grammar plan for A/B comparison.
            observed_projection: config.config.legacy.grammar_baseline != Some(true),
            closure_dressing: config.config.appearance.closure_dressing,
            feature_carriers: config.config.appearance.feature_carriers,
            feature_wall_depth: config.config.appearance.feature_wall_depth,
            arch_fit: bundle_arch_fit,
            capture_subspace,
            origin: Some(window_origin),
            floor,
            ..WindowOptions::default()
        };
        // The resident Holon complex is the projection of the same
        // seed-unfoldment plan as the exact carrier (one support authority).
        let phase = std::time::Instant::now();
        let pack = if options.walk {
            let initial_unfold = rheo_dzog::unfoldment::unfold_brick(
                &seed,
                rheo_dzog::unfoldment::BrickKey::new(0, 0, 0),
                win_options,
            )?;
            profile("unfold_brick", phase);
            std::sync::Arc::new(initial_unfold.complex.pack())
        } else {
            // A static still already carries the bundle's seed unfold in the
            // `holon` section. Reuse that same pack for the one support rather
            // than re-running the 60 s unfold per process; walk/stream still
            // recomputes its recentred window.
            profile("unfold_brick reused bundle holon pack", phase);
            authored.options.holon_pack.as_ref().unwrap().clone()
        };
        eprintln!(
            "stream: toroidal HolonComplex window active (step {step:.1} m, dims {:?}, origin {:?}, {} regions)",
            pack.dims,
            pack.support_origin,
            pack.region_count
        );
        let phase = std::time::Instant::now();
        let (arch_quads, arch_metrics) =
            rheo_dzog::unfoldment::planar_architecture_quads(&seed, win_options);
        profile("planar_architecture_quads", phase);
        let arch = rheo_dzog::unfoldment::triangulate_architecture_quads(&arch_quads);
        let support_carrier_requested =
            config.config.carrier.support_splat_carrier == Some(true);
        let support_carrier_allowed =
            support_carrier_requested && support_carrier_capture_allowed(&win_options);
        let arch = if support_carrier_allowed {
            let forms = rheo_dzog::unfoldment::support_forms_from_quads(&arch_quads);
            let (mut triangles, mut summary) = support_carrier_from_forms(&seed, &forms);
            triangles = cull_remote_observed_decals(triangles, &seed);
            ground_inferred_materials_in_observed_start(&mut triangles, &seed);
            let observed_triangles = triangles
                .iter()
                .filter(|triangle| triangle.provenance.origin.writes_evidence())
                .count();
            summary["triangles"] = serde_json::json!(triangles.len());
            summary["observed_triangles"] = serde_json::json!(observed_triangles);
            summary["inferred_triangles"] =
                serde_json::json!(triangles.len().saturating_sub(observed_triangles));
            eprintln!(
                "support carrier: {} forms ({} observed), {} triangles",
                summary["forms"], summary["observed_forms"], summary["triangles"]
            );
            support_carrier_summary = Some(summary);
            triangles
        } else {
            if support_carrier_requested {
                let capture = capture_subspace_label(&win_options);
                eprintln!("support carrier refused: {capture} capture keeps architecture");
                support_carrier_summary = Some(serde_json::json!({
                    "active": false,
                    "requested": true,
                    "reason": "capture_subspace_keeps_architecture",
                    "capture_subspace": capture,
                    "forms": 0,
                    "triangles": 0,
                }));
            }
            let mut arch = cull_remote_observed_decals(arch, &seed);
            ground_inferred_materials_in_observed_start(&mut arch, &seed);
            arch
        };
        let phase = std::time::Instant::now();
        let (arch_forms, arch_carriers) = architecture_triangles_to_surface_form_carriers(
            &arch,
            Some(&seed),
            field_texture_upload.as_ref(),
            &appearance_runtime,
            core_material_closure.as_ref(),
        )?;
        profile("architecture carriers", phase);
        eprintln!(
            "exact architecture carrier: {} triangles, {} direct SurfaceForm rows",
            arch_carriers.len(),
            arch_forms.len()
        );
        let observed_surface_triangles = arch_carriers
            .iter()
            .filter(|carrier| carrier.provenance.origin.writes_evidence())
            .count();
        let inferred_surface_triangles = arch_carriers
            .len()
            .saturating_sub(observed_surface_triangles);
        let diag_origin = win_options.origin.unwrap_or(seed.bounds.min);
        let diag_high = [
            diag_origin[0] + win_options.dims[0] as f32 * win_options.cell,
            diag_origin[1] + win_options.dims[1] as f32 * win_options.cell,
            diag_origin[2] + win_options.dims[2] as f32 * win_options.cell,
        ];
        let phase = std::time::Instant::now();
        let closure =
            rheo_dzog::unfoldment::closure_report(&seed, win_options, diag_origin, diag_high);
        profile("closure_report", phase);
        let phase = std::time::Instant::now();
        let route_input = crate::scene_runtime::RouteInput {
            seed: seed.clone(),
            options: win_options,
            origin: diag_origin,
            high: diag_high,
        };
        let route = route_input.report(observer_record.as_ref());
        profile("route_report", phase);
        closure_digest = Some(closure.digest.clone());
        closure_summary = Some(serde_json::json!({
            "schema": "rheo-closure-summary/1",
            "digest": closure.digest,
            "chambers": closure.chambers.len(),
            "edges": closure.edges.len(),
            "branches": closure.branches,
            "loops": closure.loops,
            "components": closure.components,
            "levels": closure.levels,
            "distinct_signatures": closure.distinct_signatures,
            "repeated_ratio": closure.repeated_ratio,
            "style_counts": closure.style_counts,
            "variant_counts": closure.variant_counts,
        }));
        route_digest = Some(route.digest.clone());
        eprintln!(
            "closure: {} chambers, {} distinct signatures, repeat {:.2}, styles {:?}, variants {:?}, digest {}",
            closure.chambers.len(),
            closure.distinct_signatures,
            closure.repeated_ratio,
            closure.style_counts,
            closure.variant_counts,
            &closure.digest[..closure.digest.len().min(12)]
        );
        eprintln!(
            "route: {} stops across {}/{} biome regions (coverage {:.2}), {} portals, {} observed luminaires, {} features, source speed {:.2} m/s, digest {}",
            route.stops.len(),
            route.distinct_regions,
            route.biome_regions,
            route.route_theme_coverage,
            route.portal_count,
            route.observed_luminaires,
            route.feature_count,
            route.walk_speed_mps,
            &route.digest[..route.digest.len().min(12)]
        );
        trace.event(
            "route",
            serde_json::json!({
                "digest": route.digest,
                "stops": route.stops.len(),
                "distinct_regions": route.distinct_regions,
                "biome_regions": route.biome_regions,
                "coverage": route.route_theme_coverage,
                "portals": route.portal_count,
                "observed_luminaires": route.observed_luminaires,
                "features": route.feature_count,
                "walk_speed_mps": route.walk_speed_mps,
                "source_frames": route.source_frames,
                "path_steps": route.path.len(),
                "edges": route.edges.len(),
                "branches": route.branches,
                "loops": route.loops,
                "levels": route.levels,
                "components": route.components,
                "closure_digest": closure.digest,
            }),
        );
        (
            Some(StreamState {
                step,
                seed,
                options: win_options,
                pack,
                slides: 0,
                route,
                observed_surface_triangles,
                inferred_surface_triangles,
            }),
            arch_forms,
            arch_carriers,
            arch_metrics,
        )
    } else {
        (
            None,
            Vec::new(),
            Vec::new(),
            rheo_dzog::unfoldment::ArchMetrics::default(),
        )
    };
    let architecture_haze = core_render_projection
        .as_ref()
        .map(|projection| {
            rheo_dzog::transport_moment::AerialHazeClosure::from_core_projection(projection)
                .to_uniform()
        })
        .or_else(|| {
            stream_state.as_ref().map(|state| {
                rheo_dzog::transport_moment::AerialHazeClosure::from_seed(&state.seed).to_uniform()
            })
        })
        .unwrap_or([1.8, 0.070, 0.62, 0.42]);
    let architecture_material = core_material_closure
        .map(|closure| closure.to_uniform())
        .or_else(|| {
            stream_state.as_ref().map(|state| {
                rheo_dzog::transport_moment::MaterialClosure::from_seed(&state.seed).to_uniform()
            })
        })
        .unwrap_or([0.12, 0.88, 1.0, 0.38]);
    let mut architecture_uploaded = false;
    // One validated carrier registry for the five renderer carrier classes.
    // Exact architecture/object rows come from the same compiled SurfaceForm
    // table the direct renderer upload consumes (digest/tile/provenance
    // parity); the remaining classes come from the shared SceneRuntime inputs.
    let exact_architecture = (!architecture_carriers.is_empty()).then_some(
        crate::carriers::ExactArchitectureCarriers {
            forms: &architecture_forms,
            carriers: &architecture_carriers,
        },
    );
    let carrier_sources = crate::carriers::CarrierSources {
        observed: &observed_field,
        mesh: runtime_mesh.as_ref(),
        density: runtime_density.as_ref(),
        seed: runtime_seed.as_ref(),
        field_texture: field_texture_upload.as_ref(),
        scene: authored,
        support: runtime_support.as_ref(),
        exact_architecture,
    };
    let phase = std::time::Instant::now();
    let mut carrier_records = crate::carriers::build_carrier_records(&carrier_sources)?;
    let mut carrier_dispatch = crate::carriers::build_carrier_dispatch(&carrier_records)?;
    let mut exact_carrier_records = crate::carriers::exact_architecture_carrier_records(
        &architecture_forms,
        &architecture_carriers,
    )?;
    profile("carrier records", phase);
    let pulse_spec = load_pulse_spec(&options.bundle);
    let cloth_spec = load_cloth_spec(&options.bundle);
    let wood_spec = load_wood_spec(&options.bundle);
    let swarm_spec = load_swarm_spec(&options.bundle);
    let startup = std::time::Instant::now();
    let timing = diagnostics.startup_timing == Some(true);
    let style = load_style(&options.bundle)?;
    // The observer's face is measured but its identity is not settled: on Doom
    // the extractor picks a region that reads as the status bar, whose black UI
    // paints blotches onto the floor. Withheld by default; `RHEO_OVERLAY=1`
    // turns it on for the A/B gate.
    let overlay = if config.config.legacy.overlay == Some(true)
        && config.config.legacy.no_overlay != Some(true)
    {
        load_overlay(&options.bundle)?
    } else {
        None
    };
    // The appearance section has two jobs: the material bake reads it, the
    // player consumes it as the observed field. They are separable, and this
    // switch separates them so the bake can keep the pixels while the render
    // path stays exactly as measured without them.
    if timing {
        eprintln!("profile: style+bundle tail at {:.2} s (total {:.2} s)", startup.elapsed().as_secs_f32(), record_start.elapsed().as_secs_f32());
    }
    let mesh_total_triangles = runtime_mesh
        .as_ref()
        .map_or(0, |carrier| carrier.geometry.triangles.len());
    let mesh_inferred_triangles = runtime_mesh.as_ref().map_or(0, |carrier| {
        carrier.inferred_triangles.min(mesh_total_triangles)
    });
    let mesh_observed_triangles = mesh_total_triangles.saturating_sub(mesh_inferred_triangles);
    let mesh_geometry = if authored.options.scene_base
        || config.config.carrier.mesh == Some(false)
    {
        None
    } else {
        runtime_mesh.map(|carrier| carrier.geometry)
    };
    let observed_views = &observed_field.views;
    let architecture_axis = observed_views
        .first()
        .map(|v| [v.yaw.sin(), v.yaw.cos()])
        .unwrap_or([0.0, 1.0]);
    let anchors = load_mission(&options.bundle)?;
    if timing {
        eprintln!("startup: observed field loaded at {:.2} s", startup.elapsed().as_secs_f32());
    }
    let (device, queue) = headless_device()?;
    if timing {
        eprintln!("startup: device at {:.2} s", startup.elapsed().as_secs_f32());
    }
    // Field-native density carrier (prototype): when RHEO_DENSITY_FILE
    // names a DDENS1 grid section, recorded frames are perspective
    // density marches of the evolved field instead of mesh renders.
    // Gate-compatible (same PNG output); acceptance is the same
    // holdout gate. Env: RHEO_DENSITY_GAIN, RHEO_DENSITY_BG="r,g,b".
    struct DensityCarrier {
        march: rheo_dzog_render::topology::DensityMarch,
        cells: wgpu::Buffer,
        cells_hi: wgpu::Buffer,
        split_z: u32,
        out_img: wgpu::Texture,
        out_view: wgpu::TextureView,
        staging: wgpu::Buffer,
        lo: [f32; 3],
        dims: [u32; 3],
        voxel: f32,
        gain: f32,
        bg: [f32; 3],
    }
    let mut density_grid: Option<(crate::scene_runtime::DensityGrid, f32)> = None;
    // RHEO_NO_DENSITY: score the mesh carrier (evidence/mesh) headless
    // without the density march shadowing it.
    let density_cfg = &config.config.density;
    let density_source = if density_cfg.disable == Some(true) {
        None
    } else if let Some(path) = density_cfg.file.as_ref() {
        let raw = std::fs::read(path).map_err(|e| format!("density {}: {e}", path.display()))?;
        Some(
            crate::scene_runtime::decode_density(&raw)
                .map_err(|error| format!("density {}: {error}", path.display()))?,
        )
    } else {
        runtime_density
    };
    let density_carrier: Option<DensityCarrier> = match density_source {
        Some(grid) => {
            let dims = grid.grid_dims();
            let layer = (dims[0] * dims[1]) as usize;
            let split_z = if (dims[0] as u64 * dims[1] as u64 * dims[2] as u64) * 16 > 1_900_000_000 {
                dims[2] / 2
            } else {
                dims[2]
            };
            let cut = split_z as usize * layer * 4;
            let gain = grid.gain_with(density_cfg.gain);
            // A density field coarser than the shared support lattice is an
            // envelope prior, not an authoritative visible surface: exact
            // architecture stays primary instead of being shadowed by the
            // coarse march. High-resolution observed fields (voxel <= support
            // cell) keep their existing carrier precedence.
            let support_cell = authored
                .options
                .holon_pack
                .as_ref()
                .map(|pack| pack.support_cell)
                .filter(|cell| cell.is_finite() && *cell > 0.0);
            let coarse_density = support_cell.is_some_and(|cell| grid.voxel > cell * 1.01);
            if coarse_density {
                eprintln!(
                    "density carrier: voxel {:.3} coarser than support cell {:.3}; exact architecture remains primary",
                    grid.voxel,
                    support_cell.unwrap_or(0.0)
                );
            }
            if density_cfg.bypass != Some(true) {
                if !coarse_density {
                    density_grid = Some((grid, gain));
                }
                None
            } else {
                let all_f32 = &grid.data;
                let cells = rheo_dzog_render::topology::upload_density_grid(&device, &all_f32[..cut]);
                let cells_hi = rheo_dzog_render::topology::upload_density_grid(
                    &device,
                    if cut < all_f32.len() {
                        &all_f32[cut..]
                    } else {
                        &[0.0f32; 4]
                    },
                );
                let npix = (options.width * options.height) as usize;
                let out_tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("density march out"),
                    size: wgpu::Extent3d {
                        width: options.width,
                        height: options.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let out_view = out_tex.create_view(&wgpu::TextureViewDescriptor::default());
                Some(DensityCarrier {
                    march: rheo_dzog_render::topology::DensityMarch::new(&device),
                    cells,
                    cells_hi,
                    split_z,
                    out_img: out_tex,
                    out_view,
                    staging: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("density march staging"),
                        size: (npix * 16) as u64,
                        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    lo: grid.lo,
                    dims,
                    voxel: grid.voxel,
                    gain,
                    bg: density_cfg.background.unwrap_or([0.42, 0.46, 0.48]),
                })
            }
        }
        None => None,
    };
    // Stage B1: the field's own support is the standing surface. The poses are
    // computed once from the same occupancy the density march reads, then the
    // normal record loop renders them (one surface, one hit).
    // The observed density's far end is the camera-envelope threshold for
    // the first base carrier switch: inside it the observed carrier is the
    // base; beyond it the scene/field panels are the base. Per-pixel resolve
    // is the next gate.
    let observed_far_z = std::fs::read(&options.bundle)
        .ok()
        .and_then(|bytes| read_section(&bytes, "evidence/density").ok())
        .and_then(|raw| {
            (raw.len() >= 30).then(|| {
                f32::from_le_bytes([raw[26], raw[27], raw[28], raw[29]])
            })
        })
        .unwrap_or_else(|| {
            observed_views
                .iter()
                .map(|v| v.position[2])
                .fold(f32::INFINITY, f32::min)
                - 5.0
        });
    let mut walk_poses: Vec<rheo_dzog_render::room::RoomCamera> = Vec::new();
    let mut walk_rolls: Vec<f32> = Vec::new();
    let mut walk_roll = 0.0f32;
    let mut walk_speed = DEFAULT_WALK_SPEED;
    if options.walk {
        // Source-paced showcase walk: derive camera speed from the measured
        // observer optical-flow pace (fallback route speed/default), not a
        // fixed creep. `walk.speed` overrides for experiments.
        walk_speed = source_walk_speed(
            &options.bundle,
            observer_record.as_ref(),
            config.config.walk.speed,
        );
        if config.config.walk.speed.is_none()
            && let Some(stream) = stream_state.as_ref()
        {
            walk_speed *= rheo_dzog::unfoldment::planar_flat_footprint_scale(&stream.seed);
        }
        let walk_duration = options.frames.max(1) as f32 / options.fps.max(1.0e-3);
        // One support authority for headless and window: SceneRuntime already
        // merged density field + observed envelope + scene floor + Holon pack.
        match runtime_support.as_ref() {
            Some(runtime) => {
                let mut support = runtime.support.clone();
                let floor_y = support.floor_y;
                let down_y = support.down_y;
                let eye = runtime.eye;
                walk_roll = config.config.walk.roll.unwrap_or(0.0);
                if let Some(object) = walk_summary.as_object_mut() {
                    object.insert("support_authority".into(), serde_json::json!(runtime.source));
                    object.insert(
                        "support".into(),
                        serde_json::json!({
                            "source": runtime.source,
                            "width": support.width,
                            "height": support.height,
                            "cell": support.cell,
                            "floor_y": floor_y,
                            "down_y": down_y,
                            "eye": eye,
                        }),
                    );
                    object.insert("walk_speed_mps".into(), serde_json::json!(walk_speed));
                }
                eprintln!(
                    "walk: support authority {} ({}x{} cell {:.2} floor {:.2} down {:+.0} eye {:.2})",
                    runtime.source,
                    support.width,
                    support.height,
                    support.cell,
                    floor_y,
                    down_y,
                    eye
                );
                if config.config.walk.debug == Some(true) {
                    eprintln!(
                        "walk: camera Y {:.2} room {:?}..{:?}",
                        authored.camera.position[1], authored.room_min, authored.room_max
                    );
                    eprintln!(
                        "walk map support: min_x {:.4} min_z {:.4} cell {:.4} width {} height {} spawn {:?}",
                        support.min_x,
                        support.min_z,
                        support.cell,
                        support.width,
                        support.height,
                        support.spawn
                    );
                    let hs: Vec<f32> = support.ground.iter().flatten().copied().collect();
                    if let (Some(lo_y), Some(hi_y)) = (
                        hs.iter().copied().reduce(f32::min),
                        hs.iter().copied().reduce(f32::max),
                    ) {
                        eprintln!("walk map: ground Y {lo_y:.2}..{hi_y:.2}");
                    }
                    for iz in 0..support.height {
                        let row: String = (0..support.width)
                            .map(|ix| {
                                let i = iz * support.width + ix;
                                match support.ground[i] {
                                    None => '.',
                                    Some(_) if support.walkable[i] => '#',
                                    Some(_) => '+',
                                }
                            })
                            .collect();
                        eprintln!("walk map {row}");
                    }
                }
                if let Some(count) = config.config.walk.tile
                    && count > 1
                {
                    let step = config
                        .config
                        .walk
                        .tile_step
                        .unwrap_or([0.0, 0.0, support.cell * 32.0]);
                    let before = support.height;
                    support = support.tiled(count, step);
                    eprintln!(
                        "walk support tiled: {count} windows, {before} -> {} cells deep, step {:?}",
                        support.height, step
                    );
                }
                let _ = (floor_y, down_y, eye);
                let (walk_start, observed_end) = match (observed_views.first(), observed_views.last()) {
                    (Some(a), Some(b)) => (a.position, b.position),
                    _ => (authored.camera.position, authored.camera.position),
                };
                // Explicit goal override: x,z or x,y,z. Otherwise walk forward
                // along the first certified camera's progression axis into the
                // observed world / inferred extension instead of following a
                // near-static end pose or walking backward out of the frustum.
                let goal_override = config.config.walk.goal;
                let duration = walk_duration;
                let mut default_distance = (walk_speed * duration).clamp(4.0, 64.0);
                // Keep the observed-start walk inside the measured observed
                // view envelope until a lawful continuation connects the
                // observed support to the seed chamber; an explicit
                // walk.distance/goal still overrides for free-roam probes.
                if config.config.walk.distance.is_none()
                    && let Some(first) = observed_views.first()
                {
                    let radius = observed_views
                        .iter()
                        .map(|view| {
                            (view.position[0] - first.position[0]).powi(2)
                                + (view.position[1] - first.position[1]).powi(2)
                                + (view.position[2] - first.position[2]).powi(2)
                        })
                        .fold(0.0f32, f32::max)
                        .sqrt()
                        .max(0.85)
                        - 0.35;
                    default_distance = default_distance.min(radius);
                }
                let route_portal_goal = if config.config.walk.distance.is_none()
                    && config.config.walk.goal.is_none()
                {
                    stream_state
                        .as_ref()
                        .and_then(|s| s.route.stops.get(1).map(|stop| stop.center))
                } else {
                    None
                };
                let forward_goal = route_portal_goal.unwrap_or_else(|| {
                    observed_views.first().map_or(observed_end, |first| {
                        let distance = config
                            .config
                            .walk
                            .distance
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .unwrap_or(default_distance);
                        [
                            walk_start[0] + first.yaw.sin() * distance,
                            0.0,
                            walk_start[2] + first.yaw.cos() * distance,
                        ]
                    })
                });
                let forward_default = goal_override.is_none();
                let walk_goal = goal_override.unwrap_or(forward_goal);
                if let Some(steps) = config.config.walk.stream
                    && steps > 0
                {
                    let step = config.config.walk.stream_step.unwrap_or(8.0);
                    let stream = crate::nav::stream_walk(support.clone(), walk_start, steps, step);
                    eprintln!(
                        "walk stream: {} steps x {:.2} m = {:.1} m forward, planner {:.1} m, apertures {}, reached {}",
                        stream.steps,
                        step,
                        stream.steps as f32 * step,
                        stream.length_m,
                        stream.apertures,
                        stream.reached
                    );
                }
                match crate::nav::field_walk(&support, walk_start, walk_goal) {
                    Some(walk) => {
                        let all = walk.path.len();
                        // The showcase walks outbound: the closed-tour return
                        // half re-traverses the same corridor backwards.
                        let n = if forward_default { (all + 1) / 2 } else { all };
                        let cinematic = config.config.walk.capture != Some(true)
                            && config.config.walk.source_pos != Some(true);
                        if cinematic {
                            let forward_path = &walk.path[..n.min(walk.path.len())];
                            let fov = observed_views
                                .first()
                                .map_or(62.0, |view| view.fov_deg);
                            walk_poses = cinematic_walk_poses(
                                forward_path,
                                &support,
                                eye,
                                walk_speed,
                                fov,
                                walk_roll,
                                if forward_default {
                                    observed_views.first()
                                } else {
                                    None
                                },
                            );
                            walk_rolls = vec![walk_roll; walk_poses.len()];
                        } else {
                        for i in 0..n {
                            let p = walk.path[i];
                            let q = walk.path[(i + 1).min(n - 1)];
                            let yaw = if i + 1 < n {
                                (q[0] - p[0]).atan2(q[2] - p[2])
                            } else {
                                walk_poses.last().map_or(0.0, |c: &rheo_dzog_render::room::RoomCamera| c.yaw)
                            };
                            // Eye is above the floor along the up direction
                            // (down_y = +1 means the floor is at larger Y).
                            let eye_y = p[1] - support.down_y * eye;
                            // Capture-follow: the recorded viewpoint at the
                            // nearest view carries the tour, so the observed
                            // radiance reprojection has a source pose to
                            // unfold. Free-look is the interactive step.
                            let capture = if config.config.walk.capture == Some(true) {
                                observed_views
                                    .iter()
                                    .min_by(|a, b| {
                                        (a.position[0] - p[0]).hypot(a.position[2] - p[2])
                                            .total_cmp(&(b.position[0] - p[0]).hypot(b.position[2] - p[2]))
                                    })
                            } else {
                                None
                            };
                            // Source-pose walk: at each waypoint use the
                            // recorded view's own position *and* orientation,
                            // so the frame is measured against the exact source
                            // view (a capture replay). The free-roam novelty
                            // stays the coverage gate; this proves the product
                            // is source-faithful along the path.
                            let source_pos = config.config.walk.source_pos == Some(true);
                            let (pos, cam_yaw, cam_pitch, cam_roll, cam_fov) = match capture {
                                // The OBSV is already in the renderer frame
                                // (rewritten through pose_of); no second
                                // negation or the pitch flips.
                                Some(v) if source_pos => {
                                    (v.position, v.yaw, v.pitch, v.roll, v.fov_deg)
                                }
                                Some(v) => ([p[0], v.position[1], p[2]], v.yaw, v.pitch, v.roll, v.fov_deg),
                                None => (
                                    [p[0], eye_y, p[2]],
                                    yaw,
                                    0.0,
                                    walk_roll,
                                    observed_views.first().map_or(62.0, |v| v.fov_deg),
                                ),
                            };
                            // Default forward walk begins at the exact first
                            // observed view so frame 0 is the measured capture
                            // carrier (and exact observed-pose blit), then
                            // proceeds along the support path into the world.
                            if i == 0
                                && forward_default
                                && capture.is_none()
                                && let Some(first) = observed_views.first()
                            {
                                walk_poses.push(rheo_dzog_render::room::RoomCamera {
                                    position: first.position,
                                    yaw: first.yaw,
                                    pitch: first.pitch,
                                    fov_deg: first.fov_deg,
                                });
                                walk_rolls.push(first.roll);
                                continue;
                            }
                            let mut pose_yaw = cam_yaw;
                            if forward_default
                                && i > 0
                                && let Some(prev) = walk_poses.last()
                            {
                                // Never whip the view: the path tangent turns
                                // at most ~10 degrees per recorded pose.
                                let delta = (pose_yaw - prev.yaw + std::f32::consts::PI)
                                    .rem_euclid(std::f32::consts::TAU)
                                    - std::f32::consts::PI;
                                pose_yaw = prev.yaw + delta.clamp(-0.18, 0.18);
                            }
                            walk_poses.push(rheo_dzog_render::room::RoomCamera {
                                position: pos,
                                yaw: pose_yaw,
                                pitch: cam_pitch,
                                fov_deg: cam_fov,
                            });
                            walk_rolls.push(cam_roll);
                        }
                        }
                        if cinematic {
                            let yaw_changes = walk_poses
                                .windows(2)
                                .filter(|pair| {
                                    wrap_angle(pair[1].yaw - pair[0].yaw).abs() > 1.0e-4
                                })
                                .count();
                            eprintln!(
                                "walk: cinematic camera path {} samples, {} turning segments (damped look-ahead, rate limit {:.2} rad/s)",
                                walk_poses.len(),
                                yaw_changes,
                                WALK_YAW_RATE_LIMIT
                            );
                        }
                        if let Some(object) = walk_summary.as_object_mut() {
                            object.insert("cells".into(), serde_json::json!(walk.support_cells));
                            object.insert("walkable".into(), serde_json::json!(walk.walkable_cells));
                            object.insert("path".into(), serde_json::json!(walk.length_m));
                            object.insert("max_step".into(), serde_json::json!(walk.max_step));
                            object.insert("clearance".into(), serde_json::json!(walk.min_clearance));
                            object.insert("apertures".into(), serde_json::json!(walk.apertures));
                            object.insert("reached".into(), serde_json::json!(walk.reached));
                            object.insert("poses".into(), serde_json::json!(walk_poses.len()));
                            object.insert("authority".into(), serde_json::json!("support"));
                        }
                        eprintln!(
                            "walk: support {} cells, walkable {}, path {:.1} m, max step {:.2} m, min clearance {:.2} m, apertures {}, reached {}",
                            walk.support_cells, walk.walkable_cells, walk.length_m,
                            walk.max_step, walk.min_clearance, walk.apertures, walk.reached
                        );
                        if let Some(path) = config.config.walk.poses_path.as_ref() {
                            let values: Vec<serde_json::Value> = walk_poses
                                .iter()
                                .map(|c| {
                                    serde_json::json!({
                                        "position": c.position,
                                        "yaw": c.yaw,
                                        "pitch": c.pitch,
                                        "roll": walk_roll,
                                        "fov_deg": c.fov_deg
                                    })
                                })
                                .collect();
                            let _ = std::fs::write(
                                path,
                                serde_json::to_string_pretty(&values).unwrap_or_default(),
                            );
                        }
                    }
                    None => {
                        if let Some(object) = walk_summary.as_object_mut() {
                            object.insert(
                                "error".into(),
                                serde_json::json!("no walkable support found"),
                            );
                        }
                        eprintln!("walk: no walkable support found");
                    }
                }
                // Source-paced spine showcase: when the collision support
                // exposes only a small observed pocket (flat/short captures),
                // walk the generated level's chamber spine through the portal
                // centers at the measured source speed. The support walk
                // remains the default whenever it covers the pace distance.
                if forward_default {
                    let available: f32 = walk_poses
                        .windows(2)
                        .map(|w| {
                            let d = [
                                w[1].position[0] - w[0].position[0],
                                w[1].position[1] - w[0].position[1],
                                w[1].position[2] - w[0].position[2],
                            ];
                            d[0].hypot(d[1]).hypot(d[2])
                        })
                        .sum();
                    let target = walk_speed * walk_duration;
                    let force_spine = config.config.walk.spine == Some(true);
                    if force_spine || available < 1.0 {
                        if let Some(stream) = stream_state.as_ref() {
                            let opts = stream.options;
                            let origin = opts.origin.unwrap_or(stream.seed.bounds.min);
                            let high = [
                                origin[0] + opts.dims[0] as f32 * opts.cell,
                                origin[1] + opts.dims[1] as f32 * opts.cell,
                                origin[2] + opts.dims[2] as f32 * opts.cell,
                            ];
                            let route_input = crate::scene_runtime::RouteInput {
                                seed: stream.seed.clone(),
                                options: opts,
                                origin,
                                high,
                            };
                            let waypoints = route_input.walk_path();
                            if waypoints.len() >= 2 {
                                let mut cumulative = Vec::with_capacity(waypoints.len());
                                cumulative.push(0.0f32);
                                for pair in waypoints.windows(2) {
                                    let d = [
                                        pair[1].position[0] - pair[0].position[0],
                                        pair[1].position[1] - pair[0].position[1],
                                        pair[1].position[2] - pair[0].position[2],
                                    ];
                                    cumulative.push(
                                        cumulative.last().copied().unwrap_or(0.0)
                                            + d[0].hypot(d[1]).hypot(d[2]),
                                    );
                                }
                                let available_path = cumulative.last().copied().unwrap_or(0.0);
                                if available_path > 0.05 {
                                    let traversed = target.min(available_path);
                                    let mut segment_yaw = Vec::with_capacity(waypoints.len() - 1);
                                    let mut last_yaw = observed_views
                                        .first()
                                        .map_or(0.0, |v| v.yaw);
                                    for pair in waypoints.windows(2) {
                                        let dx = pair[1].position[0] - pair[0].position[0];
                                        let dz = pair[1].position[2] - pair[0].position[2];
                                        if dx.hypot(dz) > 1.0e-4 {
                                            last_yaw = dx.atan2(dz);
                                        }
                                        segment_yaw.push(last_yaw);
                                    }
                                    let step = 0.10f32;
                                    let count = ((traversed / step).ceil() as usize).max(2);
                                    let mut poses = Vec::with_capacity(count + 1);
                                    let fov = observed_views
                                        .first()
                                        .map_or(60.0, |v| v.fov_deg);
                                    let mut segment = 0usize;
                                    for index in 0..=count {
                                        let s = traversed * index as f32 / count as f32;
                                        while segment + 2 < waypoints.len()
                                            && cumulative[segment + 1] < s
                                        {
                                            segment += 1;
                                        }
                                        let a = waypoints[segment];
                                        let b = waypoints[segment + 1];
                                        let span =
                                            (cumulative[segment + 1] - cumulative[segment])
                                                .max(1.0e-6);
                                        let t = ((s - cumulative[segment]) / span).clamp(0.0, 1.0);
                                        let x = a.position[0] + (b.position[0] - a.position[0]) * t;
                                        let z = a.position[2] + (b.position[2] - a.position[2]) * t;
                                        let floor = a.floor_y + (b.floor_y - a.floor_y) * t;
                                        let yaw = segment_yaw
                                            .get(segment)
                                            .copied()
                                            .unwrap_or(last_yaw);
                                        poses.push(rheo_dzog_render::room::RoomCamera {
                                            position: [
                                                x,
                                                floor - support.down_y * eye,
                                                z,
                                            ],
                                            yaw,
                                            pitch: 0.0,
                                            fov_deg: fov,
                                        });
                                    }
                                    // Look ahead along the route polyline with the
                                    // same damped heading law as the cinematic walk:
                                    // segment-only yaw snaps toward a wall while
                                    // detouring around a column instead of toward
                                    // the upcoming doorway.
                                    if poses.len() > 1 {
                                        let mut arc = vec![0.0f32; poses.len()];
                                        for i in 1..poses.len() {
                                            let a = poses[i - 1].position;
                                            let b = poses[i].position;
                                            arc[i] = arc[i - 1]
                                                + (b[0] - a[0]).hypot(b[1] - a[1]).hypot(b[2] - a[2]);
                                        }
                                        let total_arc = arc.last().copied().unwrap_or(0.0);
                                        let sample_at = |s: f32| -> [f32; 3] {
                                            let s = s.clamp(0.0, total_arc);
                                            let mut segment = 0usize;
                                            while segment + 2 < poses.len()
                                                && arc[segment + 1] < s
                                            {
                                                segment += 1;
                                            }
                                            let span =
                                                (arc[segment + 1] - arc[segment]).max(1.0e-6);
                                            let t = ((s - arc[segment]) / span).clamp(0.0, 1.0);
                                            let a = poses[segment].position;
                                            let b = poses[segment + 1].position;
                                            [
                                                a[0] + (b[0] - a[0]) * t,
                                                a[1] + (b[1] - a[1]) * t,
                                                a[2] + (b[2] - a[2]) * t,
                                            ]
                                        };
                                        let lookahead =
                                            (walk_speed * WALK_YAW_LOOKAHEAD_S).clamp(1.2, 3.2);
                                        let mut targets = Vec::with_capacity(poses.len());
                                        for i in 0..poses.len() {
                                            let s = arc[i];
                                            let pa = sample_at(s);
                                            let pb = sample_at(s + lookahead);
                                            let (dx, dz) = (pb[0] - pa[0], pb[2] - pa[2]);
                                            if dx.hypot(dz) >= 1.0e-4 {
                                                targets.push(dx.atan2(dz));
                                            } else if let Some(previous) = targets.last().copied()
                                            {
                                                targets.push(previous);
                                            } else {
                                                targets.push(poses[i].yaw);
                                            }
                                        }
                                        // Keep the exact first-route tangent at the
                                        // opening frame, then damp toward the look-ahead.
                                        let mut yaw = poses[0].yaw;
                                        let mut rate = 0.0f32;
                                        for i in 1..poses.len() {
                                            let dt = ((arc[i] - arc[i - 1])
                                                / walk_speed.max(0.2))
                                                .max(1.0e-4);
                                            let error = wrap_angle(targets[i] - yaw);
                                            let desired = (error / WALK_YAW_TAU_S)
                                                .clamp(-WALK_YAW_RATE_LIMIT, WALK_YAW_RATE_LIMIT);
                                            let alpha =
                                                1.0 - (-dt / WALK_YAW_RATE_TAU_S).exp();
                                            rate += (desired - rate) * alpha;
                                            rate = rate.clamp(
                                                -WALK_YAW_RATE_LIMIT,
                                                WALK_YAW_RATE_LIMIT,
                                            );
                                            yaw = wrap_angle(yaw + rate * dt);
                                            poses[i].yaw = yaw;
                                        }
                                        // Door-form chambers frame their measured
                                        // accent door near the chamber center without
                                        // perturbing the tracked route heading.
                                        for pose in &mut poses {
                                            let pa = pose.position;
                                            if let Some((focus, dist, radius)) = waypoints
                                                .iter()
                                                .filter_map(|w| {
                                                    let focus = w.focus?;
                                                    if w.focus_radius <= 0.0 {
                                                        return None;
                                                    }
                                                    let d = (w.position[0] - pa[0])
                                                        .hypot(w.position[2] - pa[2]);
                                                    (d < w.focus_radius)
                                                        .then_some((focus, d, w.focus_radius))
                                                })
                                                .min_by(|a, b| a.1.total_cmp(&b.1))
                                            {
                                                let fx = focus[0] - pa[0];
                                                let fz = focus[2] - pa[2];
                                                if fx.hypot(fz) >= 0.25 {
                                                    let focus_yaw = fx.atan2(fz)
                                                        + DOOR_FORM_FRAME_OFFSET;
                                                    let t = 1.0 - (dist / radius).clamp(0.0, 1.0);
                                                    let w = t * t * (3.0 - 2.0 * t);
                                                    pose.yaw = wrap_angle(
                                                        pose.yaw
                                                            + w * wrap_angle(
                                                                focus_yaw - pose.yaw,
                                                            ),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    blend_route_observed_start(
                                        &mut poses,
                                        observed_views.first(),
                                        walk_speed,
                                    );
                                    let start = poses[0].clone();
                                    eprintln!(
                                        "walk: source-paced route fallback ({:.1} m support path < {:.1} m target), {:.1} m over {} waypoints ({} nodes, portals via {})",
                                        available,
                                        target,
                                        traversed,
                                        waypoints.len(),
                                        stream.route.stops.len(),
                                        stream.route.portal_count,
                                    );
                                    if config.config.walk.debug == Some(true) {
                                        eprintln!(
                                            "walk: route start {:?} yaw {:.2} pitch {:.2} -> origin {:?} floor {:.2}",
                                            start.position,
                                            start.yaw,
                                            start.pitch,
                                            waypoints[0].position,
                                            waypoints[0].floor_y
                                        );
                                    }
                                    walk_poses = poses;
                                    walk_rolls = vec![walk_roll; walk_poses.len()];
                                    if let Some(object) = walk_summary.as_object_mut() {
                                        object.insert("authority".into(), serde_json::json!("route_fallback"));
                                        object.insert("route_fallback".into(), serde_json::json!(true));
                                        object.insert("route_target_m".into(), serde_json::json!(target));
                                        object.insert("route_traversed_m".into(), serde_json::json!(traversed));
                                    }
                                    if let Some(path) = config.config.walk.poses_path.as_ref() {
                                        let values: Vec<serde_json::Value> = walk_poses
                                            .iter()
                                            .map(|c| {
                                                serde_json::json!({
                                                    "position": c.position,
                                                    "yaw": c.yaw,
                                                    "pitch": c.pitch,
                                                    "roll": walk_roll,
                                                    "fov_deg": c.fov_deg
                                                })
                                            })
                                            .collect();
                                        let _ = std::fs::write(
                                            path,
                                            serde_json::to_string_pretty(&values)
                                                .unwrap_or_default(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            None => {
                if let Some(object) = walk_summary.as_object_mut() {
                    object.insert(
                        "error".into(),
                        serde_json::json!("needs shared support authority (no measured floor)"),
                    );
                }
                eprintln!("walk: needs shared support authority (no measured floor)");
            }
        }
    }
    if options.walk {
        trace.event("walk", walk_summary.clone());
    }
    if density_carrier.is_some() {
        eprintln!("density carrier: perspective march active (RHEO_DENSITY_FILE)");
    }
    let gi_period: u32 = config.config.render.gi_period.unwrap_or(1);
    if timing {
        eprintln!("profile: pre-renderer total at {:.2} s", record_start.elapsed().as_secs_f32());
    }
    let (gi_dims, optics_dims, scatter_dims, local_dims) =
        crate::scene_runtime::render_dims_for(&config.config.render);
    let mut renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        gi_dims,
        optics_dims,
        scatter_dims,
        local_dims,
    )?;
    renderer.set_gi_period(gi_period);
    // Gated HM5 core pre-space radiance path: project region p-sets onto the
    // chart quadrature bounds for bundles carrying the core seed section.
    let upload_core_regions = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                               seed: &ImplicateSeed,
                               options: WindowOptions,
                               pack_origin: [f32; 3],
                               pack_dims: [u32; 3],
                               pack_cell: f32| {
        let Some(projection) = core_render_projection.as_ref() else {
            return;
        };
        let origin = options.origin.unwrap_or(pack_origin);
        let dims = options.dims;
        let cell = options.cell.max(1.0e-4);
        let high = [
            origin[0] + dims[0] as f32 * cell,
            origin[1] + dims[1] as f32 * cell,
            origin[2] + dims[2] as f32 * cell,
        ];
        let _ = (pack_dims, pack_cell);
        let bounds = rheo_dzog::unfoldment::region_spatial_bounds(seed, options, origin, high);
        let mut regions = Vec::new();
        for bound in bounds {
            if let Some(row) = projection
                .regions
                .iter()
                .find(|row| row.region.0 == bound.region as u64)
            {
                regions.push(rheo_dzog_render::room::CorePreSpaceRegion {
                    min: bound.min,
                    max: bound.max,
                    radiance: row.radiance as f32,
                    visibility: row.visibility as f32,
                    material_luma: row.material_luma as f32,
                    saturation: row.saturation as f32,
                    contact_support: row.contact_support as f32,
                    observed: row.observed,
                });
            }
        }
        let local_lights: Vec<f32> = projection
            .regions
            .iter()
            .filter(|row| row.visibility > 1.0e-6)
            .map(|row| (row.radiance / row.visibility) as f32)
            .collect();
        let region_contrast = if local_lights.is_empty() {
            0.0f32
        } else {
            let mean = local_lights.iter().sum::<f32>() / local_lights.len() as f32;
            let var = local_lights
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f32>()
                / local_lights.len() as f32;
            if mean > 1.0e-6 { var.sqrt() / mean } else { 0.0 }
        };
        renderer.set_core_pre_space_regions(
            &queue,
            &regions,
            projection.luma_mean as f32,
            region_contrast,
        );
    };
    if let Some(stream) = stream_state.as_ref() {
        upload_core_regions(
            &mut renderer,
            &stream.seed,
            stream.options,
            stream.pack.support_origin,
            stream.pack.dims,
            stream.pack.support_cell,
        );
    }
    if let Some(lighting) = seed_lighting.as_ref() {
        renderer.set_render_calibration(
            &queue,
            rheo_dzog_render::room::RenderCalibration::from_lighting(lighting),
        );
    }
    // Witness-warp appearance and observed-depth flags are one runtime
    // decision shared with the window adapter.
    let crate::scene_runtime::ObservedCarrier {
        has_depth_views: _,
        flat_depth,
        planar_sheet,
        witness_warp,
        observed_depth_pass,
    } = crate::scene_runtime::apply_common_presentation(
        &mut renderer,
        &queue,
        runtime_carrier,
        &observed_field,
        field_texture_upload.as_ref(),
        &config.config.carrier,
    );
    let mut planar_chart = if planar_sheet {
        PlanarChart::build(&observed_field.views)
    } else {
        None
    };
    if config.config.carrier.motif_charts == Some(true)
        && let Some(chart) = planar_chart.as_mut()
    {
        chart.attach_motif_charts(&core_motif_charts);
    }
    // Register every carrier class into the GPU table atomically; the exact
    // architecture/object row/tile additionally takes the direct upload path
    // so it is never bootstrap-only.
    renderer
        .upload_surface_carrier_dispatch(&queue, &carrier_dispatch)
        .map_err(|error| format!("surface carrier dispatch: {error}"))?;
    if !exact_carrier_records.is_empty() {
        renderer
            .update_surface_carriers_atomic(&queue, &exact_carrier_records)
            .map_err(|error| format!("exact architecture carriers: {error}"))?;
    }
    // Display identity is per-frame carrier state: observed-radiance frames
    // are display-referred footage; inferred reflectance frames take the one
    // filmic display curve and linear radiance.
    renderer.set_shadow_mask(diagnostics.shadow_mask == Some(true));
    // The fused surface's own quantisation, read from the support the bundle
    // carries: a depth crossing within two cells of the mesh is the same
    // surface, so the crossing (not the quantised mesh) is the hit.
    let support_slack = density_grid
        .as_ref()
        .map(|(grid, _)| grid.voxel * 2.0)
        .unwrap_or(0.2);
    if let Some((grid, gain)) = density_grid
        && !scene_base
    {
        crate::scene_runtime::upload_runtime_density_with_gain(
            &mut renderer,
            &device,
            &queue,
            &grid,
            "headless",
            gain,
        );
        eprintln!("density carrier: in-renderer march active");
    }
    // Seed harmonic appearance bands: per-pixel evaluation on inferred Holon
    // surfaces through the same seed that drove unfoldment.
    if let Ok(bytes) = std::fs::read(&options.bundle) {
        if let Ok(section) = read_section(&bytes, "implicate") {
            if let Ok(seed) = ImplicateSeed::decode(&section) {
                renderer.set_holon_bands(&queue, &seed.appearance);
            }
        }
    }
    // The observed crops are drawn by the renderer's own depth-tested pass.
    // Appearance is observed; the support remains a labelled inference. The
    // sprite list is uploaded through the composed PresentationFrame below
    // (one process support transform/alpha/provenance path, no raw shortcut).
    // Diagnostic: per-frame page residency. A non-zero `pending` or `stale`
    // count under motion means a surface is sampling a fallback page.
    let page_stats = diagnostics.page_stats == Some(true);
    // Diagnostic: `RHEO_OPT_shadow_field=0` drops the coarse shadow stratum so
    // its contribution can be ablated against the exact rays.
    if config.config.render.shadow_field == Some(false) {
        renderer.set_shadow_field(false);
    }
    let ssaa = options.ssaa.max(1);
    let render_scale = options.render_scale.clamp(0.25, 1.0);
    let render_w = ((options.width as f32 * ssaa as f32 * render_scale).round() as u32).max(1);
    let render_h = ((options.height as f32 * ssaa as f32 * render_scale).round() as u32).max(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("dzog-play output"),
        size: wgpu::Extent3d {
            width: render_w,
            height: render_h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[wgpu::TextureFormat::Rgba8Unorm],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let texture_unorm_view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("dzog-play readback unorm view"),
        format: Some(wgpu::TextureFormat::Rgba8Unorm),
        ..Default::default()
    });
    let padded = (render_w * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("dzog-play readback"),
        size: u64::from(padded * render_h) + 16,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let core_projection_gpu = if core_display_target.is_some() {
        Some(
            rheo_dzog_render::holomovement_texture_projection::HolomovementProjectionGpu::new(
                &device,
                &queue,
                &texture_unorm_view,
                render_w,
                render_h,
            )?,
        )
    } else {
        None
    };
    // HM5 sparse active pre-space atlas: bundles carrying the core seed section
    // upload one GPU p-set/contact atlas alongside the projection pass. Legacy
    // bundles without that section keep the byte-identical render path.
    let core_atlas_gpu = if has_core_holomovement {
        std::fs::read(&options.bundle)
            .ok()
            .and_then(|bytes| read_section(&bytes, "holomovement").ok())
            .and_then(|raw| {
                let seed = if raw.starts_with(b"HSEED4\x00\x01") {
                    rheo_dzog::holomovement_bridge::CoreSeed::decode_hseed4(&raw).ok()?
                } else {
                    std::str::from_utf8(&raw)
                        .ok()
                        .and_then(|text| {
                            rheo_dzog::holomovement_bridge::CoreSeed::decode_json(text).ok()
                        })?
                };
                let atlas = rheo_dzog_render::holomovement_atlas::CoreAtlas::from_seed(&seed).ok()?;
                rheo_dzog_render::holomovement_atlas::CoreAtlasGpu::upload(&device, &queue, &atlas)
                    .ok()
            })
    } else {
        None
    };
    let mut core_transport_gpu_result = None;
    if let Some(atlas) = core_atlas_gpu.as_ref() {
        let transport = rheo_dzog_render::core_transport::CoreTransportGpu::new(&device);
        if let Ok(result) = transport.project(&device, &queue, atlas, 0.35) {
            core_display_target = Some(rheo_dzog::holomovement_bridge::CoreDisplayTarget {
                luma_mean: result.luma_mean * 255.0,
                luma_contrast: result.luma_contrast * 255.0,
                saturation: result.saturation,
            });
            core_transport_gpu_result = Some(result);
        }
    }
    let _ = core_transport_gpu_result;
    let mut previous: Option<Vec<u8>> = None;
    // Control protocol: one running player, many experiments. A JSON file
    // named by RHEO_CONTROL carries {pose, shot, quit}; the apply is read only
    // when the file changes, so tuning costs a render, not a rebuild.
    let control = config
        .config
        .control
        .path
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    if options.studio && control.is_none() {
        return Err("studio: --studio-control <control.json> (or control.path) is required".into());
    }
    let mut control_last = String::new();
    let mut controlled: Option<rheo_dzog_render::room::RoomCamera> = None;
    let mut pending_shot: Option<String> = None;
    // `--record-video` owns its frames: an explicit `--record` may name them,
    // otherwise they live in a sibling `.frames` directory that is removed once
    // the encode is done (`RHEO_KEEP_FRAMES=1` keeps them for a QA diff).
    let preview_mode = options.preview.is_some();
    let record_dir = options
        .preview
        .clone()
        .or_else(|| options.record.clone())
        .or_else(|| {
            options.record_video.as_ref().map(|video| {
                let mut dir = video.clone().into_os_string();
                dir.push(".frames");
                PathBuf::from(dir)
            })
        });
    if let Some(dir) = record_dir.as_ref() {
        std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    }
    let facets = load_facets(&options.bundle, &config.config.facets);
    // The level's explicate mesh is static geometry. A body is not: it moves, it
    // is a field, and baking it into the level pages drew it from a coarse
    // triangle mesh -- the figure the eye saw was the mesh, not the smin field.
    // The complex therefore sees the level without the bodies; the bodies are
    // traced analytically from scene.capsules, where their field lives.
    let body_supports: Vec<([f32; 3], f32)> = bodies
        .iter()
        .filter_map(|body| body.at(0.0).map(|point| (point, body.height)))
        .collect();
    let mut static_scene = authored.clone();
    static_scene.observed = None;
    static_scene
        .capsules
        .retain(|capsule| !belongs_to_body(capsule, &body_supports));
    // The bodies are the frame's dynamic section, not the level's pages: the
    // renderer traces them as their field, which is what a body is.
    let mut body_capsules: Vec<rheo_dzog_render::room::Capsule> = authored
        .capsules
        .iter()
        .filter(|capsule| belongs_to_body(capsule, &body_supports))
        .cloned()
        .collect();
    let seed_eye = authored.camera.position;
    let built_yaws: Vec<f32> = body_supports
        .iter()
        .map(|(support, _)| (seed_eye[0] - support[0]).atan2(seed_eye[2] - support[2]))
        .collect();
    if actor_config.debug == Some(true) {
        eprintln!(
            "  bodies {} supports {:?} capsules {} body capsules {}",
            bodies.len(),
            body_supports
                .iter()
                .map(|(p, h)| (p.map(|v| (v * 100.0).round() / 100.0), *h))
                .collect::<Vec<_>>(),
            authored.capsules.len(),
            body_capsules.len()
        );
    }
    let mut complex = FieldComplex::from_scene_sections_with_facets(
        &static_scene,
        &facets,
        FIELD_COMPLEX_RADIUS,
        FIELD_COMPLEX_BOUNCES,
        GI_DIMS,
    )?;
    let cloth_material = cloth_spec.as_ref().map(|cloth| {
        let material = rheo_dzog::material::MaterialSection {
            albedo: cloth.color,
            roughness: 0.9,
            form: rheo_dzog::material::MaterialForm {
                kind: rheo_dzog::material::MaterialForm::WEAVE,
                depth: 0.008,
                scale: 8.0,
                anisotropy: 0.5,
            },
            ..Default::default()
        };
        complex.push_synthetic_material(rheo_dzog_render::level::SyntheticMaterial::from_section(&material))
    });
    let mut cloth_shell = cloth_spec.as_ref().map(|cloth| cloth.shell());
    let wood_material = wood_spec.as_ref().map(|wood| {
        let material = rheo_dzog::material::MaterialSection {
            albedo: wood.color,
            roughness: 0.8,
            form: rheo_dzog::material::MaterialForm {
                kind: rheo_dzog::material::MaterialForm::WOOD,
                depth: 0.012,
                scale: 6.0,
                anisotropy: 0.8,
            },
            ..Default::default()
        };
        complex.push_synthetic_material(rheo_dzog_render::level::SyntheticMaterial::from_section(&material))
    });
    let mut wood_shell = wood_spec.as_ref().map(|wood| wood.shell());
    let shell_support = authored
        .options
        .holon_pack
        .as_deref()
        .map(|pack| {
            holon_field_support(
                pack,
                ground_plane_y(&authored).unwrap_or(authored.room_min[1]),
                config.config.diagnostic.matter_trace == Some(true),
            )
        })
        .transpose()?;
    let base_yaw = authored.camera.yaw;
    let still_pose = options.pose.as_ref().map(|path| {
        let text = std::fs::read_to_string(path).expect("pose json");
        let pose: serde_json::Value = serde_json::from_str(&text).expect("pose json");
        rheo_dzog_render::room::RoomCamera {
            position: [
                pose["position"][0].as_f64().unwrap_or(0.0) as f32,
                pose["position"][1].as_f64().unwrap_or(0.0) as f32,
                pose["position"][2].as_f64().unwrap_or(0.0) as f32,
            ],
            yaw: pose["yaw"].as_f64().unwrap_or(0.0) as f32,
            pitch: pose["pitch"].as_f64().unwrap_or(0.0) as f32,
            fov_deg: pose["fov_deg"].as_f64().unwrap_or(60.0) as f32,
        }
    });
    // Reconstruction bundles live in a Y-down world (the evidence frame
    // is y-down; the recorded frame rotation is proper, mapping
    // ev-down to world +Y). RoomCamera's basis assumes Y-up, so pose
    // pitch/roll from pose_of (Y-down basis) render vertically
    // mirrored. Negating pitch+roll exactly mirrors the camera into
    // the mirrored world (measured: density gate 53.79 -> 39.13).
    // A pose may carry its own exposure: the camera's exposure is part of the
    // observation (a capture's auto-exposure), not the scene's light. The
    // evaluation fits it per pose; the player leaves it to the seed by default.
    let (mut still_poses, mut still_exposures, mut still_rolls): (Vec<rheo_dzog_render::room::RoomCamera>, Vec<Option<f32>>, Vec<f32>) = if options
        .poses
        .as_deref()
        == Some(std::path::Path::new("evidence"))
    {
        let poses = evidence_pose_sequence(
            &options.bundle,
            options.frames.max(1) as usize,
            &config.config,
        )?;
        let count = poses.len();
        (poses, vec![None; count], vec![0.0; count])
    } else {
        options
            .poses
            .as_ref()
            .map(|path| {
                let text = std::fs::read_to_string(path).expect("poses json");
                let values: Vec<serde_json::Value> =
                    serde_json::from_str(&text).expect("poses json");
                let poses = values
                    .iter()
                    .map(|pose| rheo_dzog_render::room::RoomCamera {
                        position: [
                            pose["position"][0].as_f64().unwrap_or(0.0) as f32,
                            pose["position"][1].as_f64().unwrap_or(0.0) as f32,
                            pose["position"][2].as_f64().unwrap_or(0.0) as f32,
                        ],
                        yaw: pose["yaw"].as_f64().unwrap_or(0.0) as f32,
                        pitch: pose["pitch"].as_f64().unwrap_or(0.0) as f32,
                        fov_deg: pose["fov_deg"].as_f64().unwrap_or(60.0) as f32,
                    })
                    .collect();
                let exposures = values
                    .iter()
                    .map(|pose| pose.get("exposure").and_then(|v| v.as_f64()).map(|v| v as f32))
                    .collect();
                let rolls = values
                    .iter()
                    .map(|pose| pose.get("roll").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32)
                    .collect();
                (poses, exposures, rolls)
            })
            .unwrap_or_default()
    };
    if !walk_poses.is_empty() {
        if options.frames >= 2 && walk_poses.len() > 1 {
            let target = options.frames as usize;
            let duration = target as f32 / options.fps.max(1.0e-3);
            let mut cumulative = Vec::with_capacity(walk_poses.len());
            cumulative.push(0.0f32);
            for pair in walk_poses.windows(2) {
                let d = [pair[1].position[0] - pair[0].position[0],
                         pair[1].position[1] - pair[0].position[1],
                         pair[1].position[2] - pair[0].position[2]];
                cumulative.push(cumulative.last().copied().unwrap_or(0.0) + d[0].hypot(d[1]).hypot(d[2]));
            }
            let available = cumulative.last().copied().unwrap_or(0.0);
            let traversed = (walk_speed * duration).min(available).max(1.0e-4);
            let mut resampled = Vec::with_capacity(target);
            let mut segment = 0usize;
            for k in 0..target {
                let s = if target > 1 {
                    traversed * k as f32 / (target - 1) as f32
                } else {
                    0.0
                };
                while segment + 2 < walk_poses.len() && cumulative[segment + 1] < s {
                    segment += 1;
                }
                let a = &walk_poses[segment];
                let b = &walk_poses[segment + 1];
                let span = (cumulative[segment + 1] - cumulative[segment]).max(1.0e-6);
                let t = ((s - cumulative[segment]) / span).clamp(0.0, 1.0);
                let mut yaw_delta = b.yaw - a.yaw;
                while yaw_delta > std::f32::consts::PI {
                    yaw_delta -= std::f32::consts::TAU;
                }
                while yaw_delta < -std::f32::consts::PI {
                    yaw_delta += std::f32::consts::TAU;
                }
                resampled.push(rheo_dzog_render::room::RoomCamera {
                    position: [
                        a.position[0] + (b.position[0] - a.position[0]) * t,
                        a.position[1] + (b.position[1] - a.position[1]) * t,
                        a.position[2] + (b.position[2] - a.position[2]) * t,
                    ],
                    yaw: a.yaw + yaw_delta * t,
                    pitch: a.pitch + (b.pitch - a.pitch) * t,
                    fov_deg: a.fov_deg + (b.fov_deg - a.fov_deg) * t,
                });
            }
            eprintln!(
                "walk: source-paced {:.2} m/s, available {:.1} m, traversed {:.1} m in {:.2} s (actual {:.2} m/s)",
                walk_speed,
                available,
                traversed,
                duration,
                traversed / duration.max(1.0e-6)
            );
            walk_poses = resampled;
            walk_rolls = vec![walk_roll; target];
        }
        still_rolls = if walk_rolls.len() == walk_poses.len() {
            walk_rolls
        } else {
            vec![walk_roll; walk_poses.len()]
        };
        still_exposures = vec![None; walk_poses.len()];
        still_poses = walk_poses;
    }
    // Preview sampling keeps the full timeline (and therefore the route/walk
    // span) while rendering only N evenly spaced poses across it.
    let mut preview_delivered: Option<usize> = None;
    if preview_mode {
        if let Some(samples) = options.preview_samples.filter(|n| *n > 0) {
            let samples = samples as usize;
            if still_poses.len() > 1 {
                let desired = samples.min(still_poses.len()).max(1);
                let pick = |i: usize| -> usize {
                    if desired <= 1 {
                        0
                    } else {
                        i * (still_poses.len() - 1) / (desired - 1)
                    }
                };
                let poses: Vec<rheo_dzog_render::room::RoomCamera> =
                    (0..desired).map(|i| still_poses[pick(i)].clone()).collect();
                let rolls: Vec<f32> = (0..desired)
                    .map(|i| still_rolls.get(pick(i)).copied().unwrap_or(0.0))
                    .collect();
                let exposures: Vec<Option<f32>> = (0..desired)
                    .map(|i| still_exposures.get(pick(i)).copied().flatten())
                    .collect();
                still_poses = poses;
                still_rolls = rolls;
                still_exposures = exposures;
                preview_delivered = Some(desired);
            } else {
                preview_delivered = Some(samples.max(1));
            }
        }
    }
    let mut actor = options.session.then(|| match runtime_support.as_ref() {
        Some(runtime) => SessionActor::spawn_on_support(
            authored,
            &runtime.support,
            authored.camera.yaw,
        ),
        None => SessionActor::spawn(authored),
    });
    // A body the world names an item is a support to take, at its own position.
    let supports: Vec<[f32; 3]> = bodies
        .iter()
        .filter(|body| body.pickup)
        .filter_map(|body| body.track.first().map(|(_, point)| *point))
        .map(|point| [point[0], authored.room_min[1], point[2]])
        .collect();
    let mut interactables = if options.mission {
        Some(Interactable::spawn_mission(authored, &anchors))
    } else {
        (options.session && !options.combat && !options.learned)
            .then(|| Interactable::for_world(authored, &supports))
    };
    if diagnostics.session_debug == Some(true) {
        for (index, object) in interactables.iter().flatten().enumerate() {
            eprintln!(
                "session: interactable {index} {:?} at {:?} radius {:.2}",
                object.action, object.position, object.radius
            );
        }
        eprintln!(
            "session: actor at {:?} yaw {:.2}",
            actor.as_ref().map(|a| a.position),
            actor.as_ref().map_or(0.0, |a| a.yaw)
        );
    }
    // A door is a relation on an aperture the world cut, not a prop: the session
    // finds it by its support and opens the leaf the aperture carries.
    if let Some(set) = interactables.as_mut() {
        for (position, span, _axis) in load_doors(&options.bundle) {
            set.push(Interactable {
                position,
                radius: 1.8,
                action: ActionKind::Door,
                state: 0,
                span,
            });
        }
    }
    let mut interactions = 0u32;
    let mut bot = (options.session && options.bot)
        .then(|| SessionBot::new(interactables.as_ref().map_or(0, Vec::len)));
    let mut combat = if options.mission {
        let mut combat = Combat::projectile(authored);
        combat.enemy_position = Interactable::mission_layout(authored).enemy;
        // A hostile must be declared. On a bundle that names no enemy the
        // mission's enemy stage is already complete: inventing one at the room
        // centre killed the body in a room the evidence showed empty.
        if anchors.enemy.is_none() {
            combat.enemy_health = 0;
            combat.enemy_death = 1.0;
        }
        Some(combat)
    } else {
        (options.session && options.combat).then(|| {
            if options.projectile {
                Combat::projectile(authored)
            } else {
                Combat::new(authored)
            }
        })
    };
    if let Some(combat) = combat.as_mut() {
        combat.set_style(style.weapons.clone(), style.creature.clone());
        if options.no_armor {
            combat
                .creature
                .plan
                .segments
                .retain(|segment| segment.layer != crate::body::BodyLayer::Armor);
        }
        if let Some(enemy) = anchors.enemy {
            combat.enemy_position = enemy;
        }
        combat.enemy_hold = anchors.hold;
        if let Some(health) = style.player_health {
            combat.actor_max = health.max(1);
            combat.actor_health = combat.actor_max;
        }
        combat.select_weapon(options.weapon);
    }
    // Runtime actor/HUD/viewmodel/interactable/billboard/overlay/body-plan
    // layers collapse onto the one process normal form, shared with the window.
    let runtime_layers = crate::presentation::RuntimeLayerIds::ingest(
        &mut process_timeline,
        crate::presentation::RuntimeLayerInputs {
            style: Some(&style),
            actor: actor.as_ref(),
            interactables: interactables.as_deref().unwrap_or(&[]),
            overlay: overlay.as_ref(),
            width: options.width,
            height: options.height,
        },
    )
    .map_err(|error| format!("process layer: {error}"))?;
    trace.event("process", process_timeline.trace_fields());
    trace.event(
        "presentation",
        crate::presentation::PresentationFrame::compose(&process_timeline).trace_fields(),
    );
    let mut mission = options.mission.then(MissionBot::new);
    let learned = options.learned.then(|| {
        let spawned = Interactable::spawn_all(authored);
        learn::train_and_record(&spawned, authored.room_min, authored.room_max, 2000, 7)
    });
    if let Some((policy, episode)) = learned.as_ref() {
        println!(
            "learned: train win {:.2}, random win {:.2} (median {:.0} steps), episode win {}, hp {}, steps {}, reward {:.1}",
            policy.train_win_rate,
            policy.random_win_rate,
            policy.random_median_steps,
            episode.win,
            episode.hp,
            episode.steps,
            episode.reward
        );
    }
    let delivered_frames = preview_delivered.map(|n| n as u32).unwrap_or_else(|| {
        learned
            .as_ref()
            .map_or(options.frames.max(1), |(_, episode)| {
                episode.frames.len() as u32
            })
    });
    let total_frames = delivered_frames;
    let palette = options
        .palette
        .as_ref()
        .map(|path| load_palette(path))
        .transpose()?;
    let timing = diagnostics.timing == Some(true);
    let mut frame_times = Vec::new();
    let mut render_times = Vec::new();
    let props = authored.capsules.clone();
    // Pre-roll: the field starts cold, so the first second of a clip is its
    // convergence, not the scene. Step and render it before recording so the
    // delivered frames begin converged.
    let warmup = if options.studio {
        diagnostics.warmup.unwrap_or(8)
    } else if preview_mode {
        diagnostics.warmup.unwrap_or(8)
    } else if record_dir.is_some() || options.record_video.is_some() {
        diagnostics.warmup.unwrap_or(90)
    } else {
        0
    };
    let total_frames = if options.studio {
        u32::MAX / 2
    } else {
        total_frames + warmup
    };
    let mut mover_trace: Vec<(u32, [f32; 3], bool)> = Vec::new();
    let mut previous_enemy_health = i32::MAX;
    // The taken supports, so a sprite can leave with the thing it depicts.
    let mut taken_supports: Vec<[f32; 3]> = Vec::new();
    let mut billboards_uploaded = false;
    // The world's door leaves, read once: a leaf is a slab in an aperture.
    let door_leaves = load_doors(&options.bundle);
    let mut roll = 0.0f32;
    let mut last_route_stop: Option<usize> = None;
    let mut lighting_calibrated = false;
    let mut lighting_target: Option<f32> = None;
    let mut calibrated_ambient_fill: Option<[f32; 3]> = None;
    let mut inferred_exposure = config
        .config
        .render
        .exposure
        .filter(|v: &f32| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0);
    let mut clock = crate::scene_runtime::FrameClock::new(options.fps);
    let mut last_handoff = crate::scene_runtime::ObservedHandoff::default();
    let mut handoff_observed_hold: Option<Vec<u8>> = None;
    let mut handoff_afterglow_remaining: u8 = 0;
    let mut handoff_afterglow_start_weight = 1.0f32;
    let mut previous_handoff_hidden = false;
    let mut previous_handoff_transition = 0.0f32;
    let mut core_projection_frames: u32 = 0;
    let mut observed_frames = 0usize;
    let mut inferred_frames = 0usize;
    let bundled_frame_scale = bundle_frame_scale(&options.bundle);
    let observer_face_bounds: Vec<_> = observed_views
        .iter()
        .map(observer_face_mask_bounds)
        .collect();
    let mut observer_face_overlay: Option<ObserverFaceOverlay> = None;
    let mut stage_sums = [0.0f64; 5];
    let mut stage_frames = 0usize;
    for frame in 0..total_frames {
        // Studio: after the warm-up pre-roll, wait for a new control command
        // instead of burning frames. The command is applied by the shared
        // control block below; `shot` writes a still and `quit` exits.
        if options.studio && frame >= warmup {
            if let Some(path) = control.as_deref() {
                let ready_path = format!("{path}.ready");
                if frame == warmup {
                    let ready = serde_json::json!({
                        "ready": true,
                        "bundle": options.bundle.to_string_lossy(),
                        "frame": frame - warmup,
                        "width": options.width,
                        "height": options.height,
                        "ssaa": options.ssaa,
                    });
                    let _ = std::fs::write(
                        &ready_path,
                        serde_json::to_string_pretty(&ready).unwrap_or_default(),
                    );
                    eprintln!("studio: ready (control {path}, ready {ready_path})");
                }
                loop {
                    let text = std::fs::read_to_string(path).unwrap_or_default();
                    if !text.trim().is_empty() && text != control_last {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }
        }
        let dt = clock.advance();
        process_timeline
            .sync_frame_clock(&clock)
            .map_err(|error| format!("process clock: {error}"))?;
        let mut pose_exposure_override: Option<f32> = None;
        if let Some(path) = control.as_ref().filter(|_| !options.studio || frame >= warmup) {
            if let Ok(text) = std::fs::read_to_string(path) {
                if text != control_last {
                    control_last = text.clone();
                    if let Ok(command) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(pose) = command.get("pose") {
                            controlled = Some(rheo_dzog_render::room::RoomCamera {
                                position: [
                                    pose["position"][0].as_f64().unwrap_or(0.0) as f32,
                                    pose["position"][1].as_f64().unwrap_or(0.0) as f32,
                                    pose["position"][2].as_f64().unwrap_or(0.0) as f32,
                                ],
                                yaw: pose["yaw"].as_f64().unwrap_or(0.0) as f32,
                                pitch: pose["pitch"].as_f64().unwrap_or(0.0) as f32,
                                fov_deg: pose["fov_deg"].as_f64().unwrap_or(60.0) as f32,
                            });
                        }
                        if let Some(shot) = command.get("shot").and_then(|v| v.as_str()) {
                            pending_shot = Some(shot.to_string());
                        }
                        if command.get("quit").and_then(|v| v.as_bool()).unwrap_or(false) {
                            break;
                        }
                    }
                }
            }
        }
        // The plan is watched: an edit on disk reprojects the body before this
        // frame is drawn, so the loop needs no restart. The scene, the camera and
        // the field are untouched -- only the form moved.
        if poll_actor_plan() {
            if let Some(spec) = ACTOR_SPEC.lock().ok().and_then(|slot| slot.clone()) {
                let plan = actor_plan();
                body_capsules.clear();
                for (index, (support, _)) in body_supports.iter().enumerate() {
                    let mut rebuilt = spec.clone();
                    rebuilt.plan = plan.clone();
                    body_capsules.extend(enemy_body(
                        *support,
                        built_yaws.get(index).copied().unwrap_or(0.0),
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        &rebuilt,
                    ));
                }
            }
        }
        let frame_start = std::time::Instant::now();
        let mut stage_mark = frame_start;
        let mut stage_ms = [0.0f64; 5];
        let mut scene = authored.clone();
        if !observed_field.views.is_empty() {
            // Observed radiance is display-referred; the per-frame carrier
            // block below selects identity (observed) or the measured
            // inferred exposure (reflectance architecture).
            scene.options.exposure = 1.0;
        }
        // The exact architecture carrier is a reflectance world: its sky/sun,
        // GI and derived luminaire records light every frame, with the fitted
        // ambient fill unless a diagnostic env override is set.
        if !stream_disabled && authored.options.holon_pack.is_some() {
            scene.options.sky_emitter = true;
            if let Some(fill) = calibrated_ambient_fill {
                scene.options.ambient = fill;
            } else if config.config.render.ambient.is_none() {
                let ambient_contrast = config
                    .config
                    .fit
                    .ambient_contrast
                    .unwrap_or(adaptive_ambient_contrast);
                scene.options.ambient = [
                    bundle_arch_fit.ambient[0] * ambient_contrast,
                    bundle_arch_fit.ambient[1] * ambient_contrast,
                    bundle_arch_fit.ambient[2] * ambient_contrast,
                ];
            }
            if let Some(sky) = scene.sky.as_mut() {
                let gain = bundle_arch_fit.sky_gain;
                if gain.is_finite() && (gain - 1.0).abs() > 1.0e-4 {
                    for c in sky.horizon_color.iter_mut() {
                        *c *= gain;
                    }
                    for c in sky.zenith_color.iter_mut() {
                        *c *= gain;
                    }
                    for c in sky.ground_color.iter_mut() {
                        *c *= gain;
                    }
                }
                if architecture_metrics.has_ceiling {
                    // Interior world: stale/accent sky colours otherwise tint
                    // the corridor (Wolf aqua fill). Keep sky luminance but
                    // pull chroma 82% toward neutral.
                    for color in [
                        &mut sky.horizon_color,
                        &mut sky.zenith_color,
                        &mut sky.ground_color,
                    ] {
                        let luma = 0.2126 * color[0]
                            + 0.7152 * color[1]
                            + 0.0722 * color[2];
                        for channel in color.iter_mut() {
                            *channel = luma * 0.82 + *channel * 0.18;
                        }
                    }
                }
            }
        }
        // A leaf fills its aperture and lifts clear when opened. It is a slab of
        // the world -- a panel -- not a row of capsules, which reads as a pill.
        // Its colour is the room's own material, darkened: a door is made of what
        // the level is made of, not of a hue the footage never showed.
        let leaf = {
            let mut sum = [0.0f32; 3];
            let mut count = 0.0f32;
            for panel in &authored.panels {
                let size = [0, 1, 2].map(|axis| panel.max[axis] - panel.min[axis]);
                let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(1);
                if thin == 1 {
                    continue;
                }
                for channel in 0..3 {
                    sum[channel] += panel.material.albedo[channel];
                }
                count += 1.0;
            }
            if count > 0.0 {
                [0, 1, 2].map(|channel| 0.55 * sum[channel] / count)
            } else {
                style.door
            }
        };
        for (position, span, axis) in &door_leaves {
            let open = interactables.as_ref().is_some_and(|set| {
                set.iter().any(|object| {
                    object.action == ActionKind::Door
                        && object.state % 2 == 1
                        && (object.position[0] - position[0]).abs() < 0.01
                        && (object.position[2] - position[2]).abs() < 0.01
                })
            });
            let lift = if open { 2.6 } else { 0.0 };
            let thin = *axis as usize;
            let across = if thin == 0 { 2 } else { 0 };
            let mut min = [0.0f32; 3];
            let mut max = [0.0f32; 3];
            min[1] = position[1] + lift;
            max[1] = position[1] + lift + 2.2;
            min[thin] = position[thin] - 0.04;
            max[thin] = position[thin] + 0.04;
            min[across] = position[across] - 0.5 * span;
            max[across] = position[across] + 0.5 * span;
            scene.panels.push(rheo_dzog_render::room::Panel::new(
                min,
                max,
                rheo_dzog_render::room::PanelKind::Plain,
                leaf,
                [leaf[0] * 0.72, leaf[1] * 0.72, leaf[2] * 0.72],
                0.0,
            ));
        }
        let mut learned_actor = None;
        if let Some((_, episode)) = learned.as_ref() {
            let lf = &episode.frames[frame as usize];
            let actor = SessionActor {
                position: lf.actor,
                yaw: lf.yaw,
                radius: 0.3,
                distance: 0.0,
                speed: 0.0,
            };
            scene.camera = if options.first_person {
                actor.first_person_camera_with_config(&scene, &config.config.actor)
            } else {
                actor.follow_camera(&scene)
            };
            learned_actor = Some((lf, actor));
        } else if let Some(actor) = actor.as_mut() {
            if let (Some(mission), Some(interactables), Some(combat)) =
                (mission.as_mut(), interactables.as_mut(), combat.as_mut())
            {
                mission.step(actor, interactables, combat, &scene, dt);
                interactions = mission.interactions;
            } else if let Some(combat) = combat.as_mut() {
                combat.bot_step(actor, &scene, dt);
            } else if let (Some(bot), Some(interactables)) = (bot.as_mut(), interactables.as_mut())
            {
                if bot.step(actor, interactables, &scene, dt) {
                    interactions = bot.interactions;
                    eprintln!(
                        "session: bot interaction {interactions}/{} at frame {frame}",
                        interactables.len()
                    );
                }
            } else {
                let control = if options.analog {
                    let time = clock.time();
                    Control {
                        forward: 0.45 + 0.25 * (time * 0.9).sin(),
                        strafe: 0.35 * (time * 0.5).sin(),
                        turn: 0.9 * (time * 0.6).sin(),
                    }
                } else {
                    Control {
                        forward: 1.0,
                        strafe: 0.0,
                        turn: 0.0,
                    }
                };
                if let Some(runtime) = runtime_support.as_ref() {
                    actor.step_control_on_support_typed_config(
                        &runtime.support,
                        control,
                        dt,
                        &config.config.walk,
                        &config.config.actor,
                    );
                } else if options.analog {
                    actor.step_control_config(&scene, control, dt, &config.config.walk);
                } else {
                    actor.step_config(&scene, 1.0, 0.0, dt, &config.config.walk);
                }
                if let Some(interactables) = interactables.as_mut()
                    && let Some(interactable) = interactables
                        .iter_mut()
                        .find(|interactable| !interactable.active() && interactable.near(actor))
                {
                    interactable.apply();
                    interactions += 1;
                    eprintln!(
                        "session: interaction {interactions} ({}) at frame {frame}",
                        interactable.label()
                    );
                }
            }
            if let Some(interactables) = interactables.as_ref() {
                door_block(actor, interactables);
            }
            scene.camera = if options.first_person {
                match runtime_support.as_ref() {
                    Some(runtime) => actor.first_person_camera_on_support(
                        &scene,
                        &runtime.support,
                        runtime.eye,
                    ),
                    None => actor.first_person_camera_with_config(&scene, &config.config.actor),
                }
            } else {
                actor.follow_camera(&scene)
            };
            // An observer looks at what it is approaching. A floor support sits
            // below a level gaze, so a body walking straight at one never sees it:
            // the gaze takes the target's elevation, bounded to what a head can do.
            if options.first_person {
                if let Some(target) = interactables
                    .as_ref()
                    .and_then(|set| {
                        set.iter()
                            .filter(|object| !object.active() && object.action == ActionKind::Pickup)
                            .min_by(|a, b| {
                                let da = (a.position[0] - actor.position[0]).hypot(a.position[2] - actor.position[2]);
                                let db = (b.position[0] - actor.position[0]).hypot(b.position[2] - actor.position[2]);
                                da.total_cmp(&db)
                            })
                    })
                {
                    let dx = target.position[0] - actor.position[0];
                    let dz = target.position[2] - actor.position[2];
                    let reach = dx.hypot(dz).max(0.2);
                    let drop = target.position[1] - (actor.position[1] + 1.6);
                    let look = (drop / reach).atan().clamp(-0.9, 0.2);
                    // A body looks where it is going; it does not stare at its feet.
                    let near = (1.0 - (reach / 4.0).clamp(0.0, 1.0)).max(0.0);
                    scene.camera.pitch = look * near;
                }
            }
            if diagnostics.session_debug == Some(true) && frame % 30 == 0 {
                eprintln!(
                    "session: camera at {:?} yaw {:.2} pitch {:.2}",
                    scene.camera.position, scene.camera.yaw, scene.camera.pitch
                );
            }
        } else if !still_poses.is_empty() {
            // The warmup settles the field at the FIRST pose; the recorded
            // frames are then poses 0..N-1 in order. Indexing by `frame` alone
            // shifts every recorded pose by the warmup (a scoring bug measured:
            // the first recorded frame rendered pose 48, not pose 0).
            let pose_index = if frame < warmup { 0 } else { frame - warmup } as usize;
            scene.camera = still_poses[pose_index.min(still_poses.len() - 1)].clone();
            if let Some(exposure) = still_exposures.get(pose_index).copied().flatten() {
                pose_exposure_override = Some(exposure);
                scene.options.exposure = exposure;
            }
            roll = still_rolls.get(pose_index).copied().unwrap_or(0.0);
        } else if let Some(pose) = &still_pose {
            scene.camera = pose.clone();
        } else {
            scene.camera.yaw = base_yaw + frame as f32 * 0.01;
        }
        if let Some(pose) = controlled.as_ref() {
            scene.camera = pose.clone();
        }
        if let Some(stream) = stream_state.as_ref() {
            if let Some((index, stop)) = stream
                .route
                .stops
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    let da = (a.1.center[0] - scene.camera.position[0]).powi(2)
                        + (a.1.center[2] - scene.camera.position[2]).powi(2);
                    let db = (b.1.center[0] - scene.camera.position[0]).powi(2)
                        + (b.1.center[2] - scene.camera.position[2]).powi(2);
                    da.total_cmp(&db)
                })
            {
                if last_route_stop != Some(index) {
                    last_route_stop = Some(index);
                    route_visited.push(index);
                    let visit = serde_json::json!({
                        "frame": frame,
                        "stop": index,
                        "k": stop.k,
                        "region": stop.region,
                        "style": stop.style,
                        "variant": stop.variant,
                        "signature": stop.signature,
                        "portal_kind": stop.portal_kind,
                        "portal_open": stop.portal_open,
                        "observed_luminaire": stop.observed_luminaire,
                        "feature_count": stop.feature_count,
                        "chroma": stop.chroma,
                        "salience": stop.salience,
                        "landmark": stop.landmark,
                    });
                    trace.event("route_visit", visit);
                    eprintln!(
                        "route visit: frame {frame} stop {}/{} region {} style {} variant {} signature {} portal {:?} luminaire {} features {} salience {:.2} landmark {}",
                        index + 1,
                        stream.route.stops.len(),
                        stop.region,
                        stop.style,
                        stop.variant,
                        stop.signature,
                        stop.portal_kind,
                        stop.observed_luminaire,
                        stop.feature_count,
                        stop.salience,
                        stop.landmark
                    );
                }
            }
        }
        if let Some(stream) = stream_state.as_mut() {
            let cell = stream.pack.support_cell.max(1.0e-4);
            let half_x = stream.pack.dims[0] as f32 * cell * 0.5;
            let half_z = stream.pack.dims[2] as f32 * cell * 0.5;
            let edge_margin = stream.step.min(1.5).max(1.0);
            let min_x = stream.pack.support_origin[0] + edge_margin;
            let max_x = stream.pack.support_origin[0] + 2.0 * half_x - edge_margin;
            let min_z = stream.pack.support_origin[2] + edge_margin;
            let max_z = stream.pack.support_origin[2] + 2.0 * half_z - edge_margin;
            let cam_x = scene.camera.position[0];
            let cam_z = scene.camera.position[2];
            if cam_x < min_x || cam_x > max_x || cam_z < min_z || cam_z > max_z {
                let qx = (scene.camera.position[0] / cell).round() * cell - half_x;
                let qz = (scene.camera.position[2] / cell).round() * cell - half_z;
                let mut opts = stream.options;
                opts.origin = Some([qx, stream.pack.support_origin[1], qz]);
                match rheo_dzog::unfoldment::unfold_brick(
                    &stream.seed,
                    rheo_dzog::unfoldment::BrickKey::new(0, 0, 0),
                    opts,
                ) {
                    Ok(brick) => {
                        stream.pack = Arc::new(brick.complex.pack());
                        upload_core_regions(
                            &mut renderer,
                            &stream.seed,
                            opts,
                            stream.pack.support_origin,
                            stream.pack.dims,
                            stream.pack.support_cell,
                        );
                        let (quads, metrics) =
                            rheo_dzog::unfoldment::planar_architecture_quads(
                                &stream.seed,
                                opts,
                            );
                        let arch =
                            rheo_dzog::unfoldment::triangulate_architecture_quads(&quads);
                        let arch = if config.config.carrier.support_splat_carrier == Some(true)
                            && support_carrier_capture_allowed(&opts)
                        {
                            let forms =
                                rheo_dzog::unfoldment::support_forms_from_quads(&quads);
                            let (mut triangles, mut summary) =
                                support_carrier_from_forms(&stream.seed, &forms);
                            triangles = cull_remote_observed_decals(triangles, &stream.seed);
                            ground_inferred_materials_in_observed_start(
                                &mut triangles,
                                &stream.seed,
                            );
                            let observed_triangles = triangles
                                .iter()
                                .filter(|triangle| triangle.provenance.origin.writes_evidence())
                                .count();
                            summary["triangles"] = serde_json::json!(triangles.len());
                            summary["observed_triangles"] = serde_json::json!(observed_triangles);
                            summary["inferred_triangles"] = serde_json::json!(
                                triangles.len().saturating_sub(observed_triangles)
                            );
                            support_carrier_summary = Some(summary);
                            triangles
                        } else {
                            let mut arch = cull_remote_observed_decals(arch, &stream.seed);
                            ground_inferred_materials_in_observed_start(
                                &mut arch,
                                &stream.seed,
                            );
                            arch
                        };
                        let (next_forms, next_carriers) =
                            architecture_triangles_to_surface_form_carriers(
                                &arch,
                                Some(&stream.seed),
                                field_texture_upload.as_ref(),
                                &appearance_runtime,
                                core_material_closure.as_ref(),
                            )?;
                        let next_exact =
                            crate::carriers::replace_exact_architecture_records(
                                &mut carrier_records,
                                &next_forms,
                                &next_carriers,
                            )?;
                        architecture_forms = next_forms;
                        architecture_carriers = next_carriers;
                        architecture_metrics = metrics;
                        architecture_uploaded = false;
                        exact_carrier_records = next_exact;
                        carrier_dispatch =
                            crate::carriers::build_carrier_dispatch(&carrier_records)?;
                        renderer
                            .upload_surface_carrier_dispatch(&queue, &carrier_dispatch)
                            .map_err(|error| format!("surface carrier dispatch: {error}"))?;
                        if !exact_carrier_records.is_empty() {
                            renderer
                                .update_surface_carriers_atomic(&queue, &exact_carrier_records)
                                .map_err(|error| {
                                    format!("exact architecture carriers: {error}")
                                })?;
                        }
                        stream.slides += 1;
                        if let Err(error) = process_timeline.rebase_frame_clock(&clock) {
                            eprintln!("stream process rebase: {error}");
                        }
                        eprintln!(
                            "stream slide #{}: cam {{{:.1}, {:.1}, {:.1}}} -> origin {{{:.1}, {:.1}, {:.1}}}, {} regions ({} obs, {} inf)",
                            stream.slides,
                            scene.camera.position[0],
                            scene.camera.position[1],
                            scene.camera.position[2],
                            stream.pack.support_origin[0],
                            stream.pack.support_origin[1],
                            stream.pack.support_origin[2],
                            brick.complex.len(),
                            brick.stats.observed_regions,
                            brick.stats.inferred_regions,
                        );
                    }
                    Err(error) => eprintln!("stream unfold: {error}"),
                }
            }
            scene.options.holon_pack = Some(stream.pack.clone());
            // The GI/shadow support grid is the projection of the same Holon
            // window; align its bounds to the resident complex rather than the
            // authored observed room box (the 7 m box left most of the world
            // outside the cascade support).
            let pack_cell = stream.pack.support_cell.max(1.0e-4);
            let pack_dims = stream.pack.dims;
            let pack_origin = stream.pack.support_origin;
            scene.room_min = [pack_origin[0], pack_origin[1], pack_origin[2]];
            scene.room_max = [
                pack_origin[0] + pack_dims[0] as f32 * pack_cell,
                pack_origin[1] + pack_dims[1] as f32 * pack_cell,
                pack_origin[2] + pack_dims[2] as f32 * pack_cell,
            ];
            // Authored sector/portal boxes are the observed room's data; the
            // resident Holon window is the support authority for the unfolded
            // world, so stale boxes must not clip validation at a slide.
            scene.sectors.clear();
            scene.portals.clear();
        }
        // Confirmed bodies move along their observed world tracks: the capsule
        // is the body's own primitive, and the track is the footage's claim.
        if !bodies.is_empty() {
            let time = frame as f32 / options.fps.max(1.0);
            for body in bodies {
                let Some(point) = body.at(time) else {
                    continue;
                };
                let Some(capsule) = scene.capsules.get_mut(body.capsule) else {
                    continue;
                };
                let (a, b) = if body.floor {
                    (
                        [point[0], 0.0, point[2]],
                        [point[0], point[1].max(body.height), point[2]],
                    )
                } else {
                    let mid = (point[1] - 0.5 * body.height).max(0.0);
                    (
                        [point[0], mid, point[2]],
                        [point[0], (mid + body.height).min(authored.room_max[1]), point[2]],
                    )
                };
                capsule.a = a;
                capsule.b = b;
            }
        }
        if let Some(combat) = combat.as_ref() {
            // A bolt is a moving emitter: the same light record as a lamp,
            // placed on the projectile each frame. No per-weapon special case.
            for bolt in &combat.projectiles {
                scene.lights.push(projectile_light(bolt));
            }
        }
        // Intervention: a light the footage never had, travelling through the
        // observed world. The observed base is the radiance it was captured
        // with; this adds a new source to the same field, so the surface the
        // footage measured receives it and casts its shadow. Spec: six world
        // coordinates (start xyz, end xyz), optional 7th = intensity.
        if let Some(spec) = config.config.control.spawn_light.as_deref() {
            let v: Vec<f32> = spec
                .split(',')
                .filter_map(|x| x.trim().parse::<f32>().ok())
                .collect();
            if v.len() >= 6 {
                let t = if total_frames > 1 {
                    frame as f32 / (total_frames - 1) as f32
                } else {
                    0.0
                };
                let pos = [
                    v[0] + (v[3] - v[0]) * t,
                    v[1] + (v[4] - v[1]) * t,
                    v[2] + (v[5] - v[2]) * t,
                ];
                // The capture's own illumination lives inside the observed
                // radiance; transport must not add it again. Only introduced
                // lights are in the list during an intervention.
                let requested_intensity = v.get(6).copied().unwrap_or(4.0);
                let intervention_intensity = if let Some(state) = core_intervention_beable.as_mut() {
                    match rheo_dzog::holomovement_bridge::intervene_beable_light(
                        state,
                        requested_intensity,
                    ) {
                        Ok(gain) => requested_intensity * gain,
                        Err(_) => requested_intensity,
                    }
                } else {
                    requested_intensity
                };
                scene.lights.clear();
                scene.lights.push(rheo_dzog_render::room::RoomLight {
                    position: pos,
                    color: [1.0, 0.82, 0.55],
                    intensity: intervention_intensity,
                    radius: 0.06,
                    shadows: true,
                    ..Default::default()
                });
            }
        }
        if let (Some(actor), Some(look)) = (actor.as_ref(), anchors.look_at) {
            let distance = (look[0] - actor.position[0]).hypot(look[2] - actor.position[2]);
            if distance < anchors.look_radius && anchors.look_weight > 0.0 {
                let desired = (look[0] - actor.position[0]).atan2(look[2] - actor.position[2]);
                let mut error = desired - scene.camera.yaw;
                while error > std::f32::consts::PI {
                    error -= std::f32::consts::TAU;
                }
                while error < -std::f32::consts::PI {
                    error += std::f32::consts::TAU;
                }
                scene.camera.yaw += error * anchors.look_weight;
            }
        }
        complex.update(scene.camera.position, scene.camera.forward(), 64.0);
        complex.flush();
        let mut level_frame = complex.prepare(scene.camera.position);
        if let Some(actor) = actor.as_ref() {
            if let Err(error) = crate::presentation::refresh_runtime_layers(
                &mut process_timeline,
                &runtime_layers,
                Some(&style),
                Some(actor),
                interactables.as_deref().unwrap_or(&[]),
            ) {
                eprintln!("process layer refresh: {error}");
            }
        }
        let presentation = crate::presentation::PresentationFrame::compose(&process_timeline);
        let mut dynamic_capsule_entries: Vec<crate::presentation::ComposedCapsule> = Vec::new();
        if let Some((lf, actor)) = learned_actor.as_ref() {
            let mut bound: Vec<(u32, Vec<Capsule>)> = Vec::new();
            let mut unbound: Vec<Capsule> = Vec::new();
            if !options.first_person {
                match runtime_layers.actor {
                    Some(id) => {
                        let local =
                            presentation.local_capsules(id, &[actor.capsule()]);
                        bound.push((id, local));
                    }
                    None => unbound.push(actor.capsule()),
                }
            }
            for (position, kind, done) in &lf.objects {
                if let Some(capsule) = learn::object_capsule(*position, *kind, *done) {
                    unbound.push(capsule);
                }
            }
            if let Some((enemy, _)) = lf.enemy {
                unbound.push(Capsule::new(
                    [enemy[0], enemy[1] + 0.5, enemy[2]],
                    [enemy[0], enemy[1] + 1.3, enemy[2]],
                    0.22,
                    [0.95, 0.15, 0.15],
                    0.5,
                ));
            }
            unbound.extend(faced_bodies(
                &body_capsules,
                &body_supports,
                &built_yaws,
                scene.camera.position,
            ));
            let entries =
                crate::presentation::compose_capsules_with_processes(&presentation, &bound, &unbound);
            let dynamic: Vec<Capsule> = entries.iter().map(|entry| entry.capsule.clone()).collect();
            complex.set_dynamic(&mut level_frame, &dynamic);
            dynamic_capsule_entries = entries;
        } else if let Some(actor) = actor.as_ref() {
            let mut bound: Vec<(u32, Vec<Capsule>)> = Vec::new();
            let mut unbound: Vec<Capsule> = Vec::new();
            if !options.first_person {
                match runtime_layers.actor {
                    Some(id) => {
                        let local =
                            presentation.local_capsules(id, &[actor.capsule()]);
                        bound.push((id, local));
                    }
                    None => unbound.push(actor.capsule()),
                }
            }
            if let Some(set) = interactables.as_ref() {
                for (index, object) in set.iter().enumerate() {
                    if !object.visible() {
                        continue;
                    }
                    let capsules = object.capsules(style.door, style.door_motion);
                    if capsules.is_empty() {
                        continue;
                    }
                    match runtime_layers.interactables.get(index).copied() {
                        Some(id) => {
                            let local = presentation.local_capsules(id, &capsules);
                            bound.push((id, local));
                        }
                        None => unbound.extend(capsules),
                    }
                }
            }
            let taken: Vec<[f32; 3]> = interactables.as_ref().map_or_else(Vec::new, |set| {
                set.iter()
                    .filter(|object| object.action == ActionKind::Pickup && object.active())
                    .map(|object| object.position)
                    .collect()
            });
            unbound.extend(
                props
                    .iter()
                    .filter(|capsule| {
                        !taken.iter().any(|support| {
                            (support[0] - capsule.a[0]).abs() < 1.0e-3
                                && (support[2] - capsule.a[2]).abs() < 1.0e-3
                        })
                    })
                    .cloned(),
            );
            if let Some(combat) = combat.as_ref() {
                let hit = combat.enemy_health < previous_enemy_health;
                previous_enemy_health = combat.enemy_health;
                if combat.enemy_health > 0 || !mover_trace.is_empty() {
                    mover_trace.push((frame, combat.enemy_position, hit));
                }
            }
            if let Some(combat) = combat.as_mut() {
                // The enemy is its field capsules, like every other body: a baked
                // mesh is a second surface of the same thing.
                unbound.extend(combat.enemy_capsules(scene.camera.position));
                unbound.extend(combat.projectile_capsules());
                let held = if options.first_person {
                    combat.viewmodel_capsules(actor)
                } else {
                    combat.weapon_capsules(actor)
                };
                match runtime_layers.held.get(combat.weapon).copied() {
                    Some(id) if !held.is_empty() => {
                        let local = presentation.local_capsules(id, &held);
                        bound.push((id, local));
                    }
                    _ => unbound.extend(held),
                }
            }
            unbound.extend(faced_bodies(
                &body_capsules,
                &body_supports,
                &built_yaws,
                scene.camera.position,
            ));
            let entries =
                crate::presentation::compose_capsules_with_processes(&presentation, &bound, &unbound);
            let dynamic: Vec<Capsule> = entries.iter().map(|entry| entry.capsule.clone()).collect();
            complex.set_dynamic(&mut level_frame, &dynamic);
            dynamic_capsule_entries = entries;
        }
        // A body is the frame's dynamic section, however the mode reached this
        // loop: the renderer's implicit sections come from there, not from the
        // authored scene and not from the level's baked pages.
        if level_frame.field.dynamic.is_none() && !body_capsules.is_empty() {
            let faced = faced_bodies(
                &body_capsules,
                &body_supports,
                &built_yaws,
                scene.camera.position,
            );
            dynamic_capsule_entries = faced
                .iter()
                .cloned()
                .map(|capsule| crate::presentation::ComposedCapsule {
                    process_id: None,
                    capsule,
                })
                .collect();
            complex.set_dynamic(&mut level_frame, &faced);
        }
        let time = frame.saturating_sub(warmup) as f32 / options.fps.max(1.0);
        let mut matter_triangles = Vec::new();
        let mut matter_min = [f32::INFINITY; 3];
        let mut matter_max = [f32::NEG_INFINITY; 3];
        let mut matter_generation = 0u64;
        if let (Some(shell), Some(index), Some(cloth)) =
            (cloth_shell.as_mut(), cloth_material, cloth_spec.as_ref())
        {
            let cloth_support = if diagnostics.no_cloth_support == Some(true) {
                None
            } else {
                shell_support.as_ref()
            };
            step_shell(
                shell,
                cloth.amplitude,
                time,
                pulse_spec.as_ref(),
                cloth_support,
            );
            let (triangles, min, max) = cloth_mesh(shell, index, cloth.color);
            let shell_tris = triangles.len();
            matter_triangles.extend(triangles);
            for axis in 0..3 {
                matter_min[axis] = matter_min[axis].min(min[axis]);
                matter_max[axis] = matter_max[axis].max(max[axis]);
            }
            matter_generation ^= shell.content_generation();
            if diagnostics.matter_trace == Some(true) && frame % 6 == 0 {
                eprintln!("cloth frame {frame} t {time:.2} tris {shell_tris} min {:?} max {:?}", min, max);
            }
        }
        if let (Some(shell), Some(index), Some(wood)) =
            (wood_shell.as_mut(), wood_material, wood_spec.as_ref())
        {
            step_shell(
                shell,
                wood.amplitude,
                time,
                pulse_spec.as_ref(),
                shell_support.as_ref(),
            );
            let (triangles, min, max) = cloth_mesh(shell, index, wood.color);
            let shell_tris = triangles.len();
            matter_triangles.extend(triangles);
            for axis in 0..3 {
                matter_min[axis] = matter_min[axis].min(min[axis]);
                matter_max[axis] = matter_max[axis].max(max[axis]);
            }
            matter_generation = matter_generation.rotate_left(1) ^ shell.content_generation();
            if diagnostics.matter_trace == Some(true) && frame % 6 == 0 {
                eprintln!("wood frame {frame} t {time:.2} tris {shell_tris} min {:?} max {:?}", min, max);
            }
        }
        if diagnostics.matter_trace == Some(true) && frame % 6 == 0 {
            eprintln!(
                "matter frame {frame} t {time:.2} tris {} min {:?} max {:?}",
                matter_triangles.len(),
                matter_min,
                matter_max
            );
        }
        if !matter_triangles.is_empty() {
            level_frame
                .field
                .set_dynamic_mesh(matter_triangles, matter_min, matter_max, matter_generation)?;
        }
        if let Some(swarm) = swarm_spec.as_ref() {
            let mut entries = dynamic_capsule_entries.clone();
            entries.extend(swarm.capsules(time, pulse_spec.as_ref()).into_iter().map(|capsule| {
                crate::presentation::ComposedCapsule {
                    process_id: None,
                    capsule,
                }
            }));
            let matter: Vec<Capsule> = entries.iter().map(|entry| entry.capsule.clone()).collect();
            if !matter.is_empty() {
                complex.set_dynamic(&mut level_frame, &matter);
                dynamic_capsule_entries = entries;
            }
        }
        // The observed leaf is the capture's own projection around the first
        // certified view; once the walker moves into the unfolded Holon world,
        // the inferred architecture is the carrier and the shell is withheld
        // (its near-camera blobs and reprojected fragments are not evidence
        // for the new viewpoint).
        let moved_distance = observed_field
            .views
            .first()
            .map_or(0.0, |view| {
                let dx = scene.camera.position[0] - view.position[0];
                let dy = scene.camera.position[1] - view.position[1];
                let dz = scene.camera.position[2] - view.position[2];
                (dx * dx + dy * dy + dz * dz).sqrt()
            });
        let observed_inferred_world = stream_state.is_some();
        // Observed captures start visible and hand off to the inferred
        // continuation after walking past the observed envelope; the pure
        // inferred start remains an explicit diagnostic opt-in.
        let inferred_start = config.config.legacy.holon_start == Some(true)
            && field_config.observed_start != Some(true);
        // Registered evidence playback keeps observed traffic; explicit custom
        // pose files are free-roam and obey the shared distance handoff.
        let observed_playback = (options.poses.as_deref()
            == Some(std::path::Path::new("evidence"))
            || config.config.legacy.custom_poses_observed == Some(true))
            && options.poses.is_some()
            && !options.walk
            && config.config.legacy.holon_start != Some(true);
        let observed_envelope_m =
            crate::scene_runtime::observed_view_radius(&observed_field.views);
        let observed_envelope_m = if options.walk && config.config.walk.distance.is_none() {
            (observed_envelope_m - 0.35).max(0.5)
        } else {
            observed_envelope_m
        };
        let handoff = crate::scene_runtime::observed_handoff(
            moved_distance,
            observed_inferred_world,
            observed_playback,
            inferred_start,
            flat_depth,
            observed_envelope_m,
        );
        let observed_hidden = handoff.hidden;
        // No CPU alpha crossfade: double exposure of observed footage and
        // inferred architecture ghosts LEDs/monitors onto bricks. The depth
        // carrier is the continuous handoff.
        let observed_transition = handoff.transition > 0.0;
        last_handoff = handoff;
        trace.event(
            "handoff",
            serde_json::json!({
                "frame": frame,
                "position": scene.camera.position,
                "yaw": scene.camera.yaw,
                "moved_distance": handoff.moved_distance,
                "hidden": handoff.hidden,
                "transition": handoff.transition,
                "playback": handoff.playback,
            }),
        );
        if config.config.walk.debug == Some(true) {
            eprintln!(
                "frame {frame} moved {moved_distance:.3} flat_depth {flat_depth} stream {} hidden {observed_hidden} transition {observed_transition} obs_pass {observed_depth_pass}",
                observed_inferred_world
            );
        }
        let observed = match &mesh_geometry {
            Some(mesh) => clone_mesh_geometry(mesh),
            None => complex.observed_geometry_pages(&level_frame),
        };
        let base_scene = observed_hidden
            || scene_base
            || (config.config.legacy.base_scene == Some(true)
                && scene.camera.position[2] < observed_far_z - 0.05);
        // The base scene's panels/capsules are the complex pages; only the
        // observed mesh/field/density are disabled. The renderer hides the
        // observed leaf triangles when `observed_hidden` is set.
        scene.observed = Some(observed);
        renderer.set_observed_hidden(observed_hidden);
        if !observed_field.views.is_empty() {
            let display_identity = observed_playback || !observed_hidden;
            renderer.set_display_identity(display_identity);
            scene.options.exposure = if display_identity {
                1.0
            } else {
                pose_exposure_override.unwrap_or(inferred_exposure)
            };
        }
        if witness_warp || mesh_geometry.is_some() {
            // Witness radiance is declared only when witness slots actually
            // exist; with no slots the observed mesh must use its own carrier
            // form/pages rather than the fused-radiance sentinel.
            let slots = if witness_warp {
                witness_slots(&observed_field.views, scene.camera.position)
            } else {
                Vec::new()
            };
            // Measured ranges live in the capture's metric frame; the scene's
            // one gauge converts them to world units (same law as the seeds,
            // mesh and density). RHEO_OBSERVED_GAUGE is the A/B override.
            let gauge = field_config
                .observed_gauge
                .unwrap_or_else(|| bundled_frame_scale.unwrap_or(1.0));
            let has_witness = !slots.is_empty();
            renderer.set_witness_slots(
                &queue,
                &slots,
                gauge,
                has_witness,
                support_slack,
                observed_depth_pass && has_witness && !observed_hidden,
            );
        }
        scene.field_charts = complex.field_charts.clone();
        scene.panels.clear();
        scene.spheres.clear();
        scene.capsules.clear();
        let now = std::time::Instant::now();
        stage_ms[0] = (now - stage_mark).as_secs_f64() * 1000.0;
        stage_mark = now;
        renderer.update_with_frame(&queue, &scene, &level_frame.field)?;
        let now = std::time::Instant::now();
        stage_ms[1] = (now - stage_mark).as_secs_f64() * 1000.0;
        stage_mark = now;
        if !architecture_uploaded {
            renderer.set_architecture_axis(&queue, architecture_axis);
            renderer.set_architecture_metrics(
                &queue,
                [
                    architecture_metrics.floor_y,
                    architecture_metrics.ceil_y,
                    architecture_metrics.half_w,
                    if architecture_metrics.has_ceiling { 1.0 } else { 0.0 },
                    architecture_metrics.u_center,
                    architecture_metrics.v_stage,
                    architecture_metrics.pitch,
                    architecture_metrics.lamp_y_offset,
                ],
            );
            renderer.set_architecture_light_gain(
                bundle_arch_fit.light_gain
                    * config.config.fit.light_contrast.unwrap_or(adaptive_light_contrast),
            );
            renderer.set_architecture_bounce_gain(bundle_arch_fit.bounce_gain);
            renderer.set_architecture_sky_visual_gain(bundle_arch_fit.sky_visual_gain);
            renderer.set_architecture_haze(architecture_haze);
            renderer.set_architecture_material(architecture_material);
            if let Some(lighting) = seed_lighting.as_ref() {
                renderer.set_architecture_emitter_calibration(
                    lighting.emissive_gain,
                    lighting.ceiling_spot_gain,
                    lighting.screen_spill_gain,
                    lighting.wall_lamp_gain,
                );
            }
            let stone_surface_family = stream_state.as_ref().is_some_and(|stream| {
                // Same weighted-majority law as the closure: a minority of
                // panel motifs in a mostly masonry/timber observed level must
                // not flip the whole world into the industrial shader family.
                let panel_weight: f32 = stream
                    .seed
                    .materials
                    .iter()
                    .filter(|m| m.form == rheo_dzog::observed_level::MATERIAL_FORM_PANEL)
                    .map(|m| m.weight.max(0.0))
                    .sum();
                let total_weight: f32 = stream
                    .seed
                    .materials
                    .iter()
                    .map(|m| m.weight.max(0.0))
                    .sum();
                !(total_weight > 0.0 && panel_weight >= 0.5 * total_weight)
            });
            renderer.set_architecture_surface_family(&queue, stone_surface_family);
            renderer
                .set_architecture_triangles_with_surface_forms(
                    &queue,
                    &architecture_forms,
                    &architecture_carriers,
                )
                .map_err(|error| format!("architecture surface forms: {error}"))?;
            if let Some(stream) = stream_state.as_ref() {
                let sky_origin = stream.options.origin.unwrap_or(stream.seed.bounds.min);
                let sky_high = [
                    sky_origin[0] + stream.options.dims[0] as f32 * stream.options.cell,
                    sky_origin[1] + stream.options.dims[1] as f32 * stream.options.cell,
                    sky_origin[2] + stream.options.dims[2] as f32 * stream.options.cell,
                ];
                let source_gain = bundle_arch_fit.light_gain
                    * config.config.fit.light_contrast.unwrap_or(adaptive_light_contrast);
                let emissive_gain = seed_lighting
                    .as_ref()
                    .map_or(12.0, |closure| closure.emissive_gain);
                let sky_lights = rheo_dzog::unfoldment::open_sky_aperture_lights(
                    &stream.seed,
                    stream.options,
                    sky_origin,
                    sky_high,
                )
                .into_iter()
                .map(|sky| rheo_dzog_render::room::RoomLight {
                    position: sky.position,
                    color: sky.color,
                    intensity: sky.power
                        * emissive_gain
                        * source_gain
                        * rheo_dzog_render::room::ARCH_SKY_APERTURE_GAIN,
                    radius: sky.radius,
                    direction: [0.0, -1.0, 0.0],
                    outer_cos: rheo_dzog_render::room::ARCH_SKY_OUTER_COS,
                    inner_cos: rheo_dzog_render::room::ARCH_SKY_INNER_COS,
                    shadows: true,
                    caustics: false,
                    room: 4096 + 8,
                })
                .collect();
                renderer.set_architecture_sky_lights(sky_lights);
            }
            architecture_uploaded = true;
        }
        // A sprite is an appearance; its support is what the world can take. Once
        // the support is taken the picture goes with it -- otherwise the object is
        // picked up and stays visible, which is a lie the frame tells.
        if !style.billboards.is_empty() {
            let taken: Vec<[f32; 3]> = interactables.as_ref().map_or_else(Vec::new, |set| {
                set.iter()
                    .filter(|object| object.action == ActionKind::Pickup && object.active())
                    .map(|object| object.position)
                    .collect()
            });
            if !billboards_uploaded || taken != taken_supports {
                billboards_uploaded = true;
                taken_supports = taken;
                let billboards = presentation
                    .compose_billboards(&style, &runtime_layers, &taken_supports)
                    .map_err(|error| format!("presented billboards: {error}"))?;
                renderer
                    .set_presentation(
                        &device,
                        &queue,
                        rheo_dzog_render::room::PresentationUpload {
                            billboards: Some(&billboards),
                            screen_layers: None,
                            process_metadata: None,
                        },
                    )
                    .map_err(|error| format!("presented billboards: {error}"))?;
            }
        }
        if timing && frame == warmup {
        eprintln!("profile: first render at {:.2} s (total {:.2} s)", startup.elapsed().as_secs_f32(), record_start.elapsed().as_secs_f32());
    }
    if let Some(spec) = pulse_spec {
        let time = frame.saturating_sub(warmup) as f32 / options.fps.max(1.0);
        renderer.set_pulse(spec.frame(time));
    }
    // Observed-radiance closure: when the exact architecture carrier is the
    // frame, calibrate its display exposure against the observed world's
    // median central luminance over the poses the clip actually renders (the
    // walk route when present). Reflectance radiance takes the one filmic
    // display curve; exposure scales all inferred light uniformly without
    // touching observed-radiance playback (which keeps exposure 1 and display
    // identity). Diagnostic env overrides skip this.
    let calibration_allowed = frame == 0
        && !lighting_calibrated
        && !observed_playback
        && !stream_disabled
        && authored.options.holon_pack.is_some()
        && !observed_field.views.is_empty()
        && config.config.legacy.no_light_calib != Some(true)
        && config.config.render.ambient.is_none()
        && config.config.render.exposure.is_none()
        && config.config.fit.lighting.is_none()
        && diagnostics.arch_light_gain != Some(true)
        && config.config.fit.light_gain.is_none()
        && config.config.fit.ambient.is_none()
        && config.config.fit.ambient_r.is_none()
        && config.config.fit.ambient_g.is_none()
        && config.config.fit.ambient_b.is_none()
        && !still_exposures.iter().any(Option::is_some);
    if calibration_allowed
        && let Some(target) = observed_field
            .views
            .first()
            .and_then(|view| {
                observed_view_central_luma(&view.rgba, view.width, view.height)
            })
            .or_else(|| observed_bundle_world_luma(&observed_field.views))
            .or_else(|| seed_world_luma(runtime_seed.as_ref()))
    {
        let base_ambient = scene.options.ambient;
        let base_light = bundle_arch_fit.light_gain
            * config.config.fit.light_contrast.unwrap_or(adaptive_light_contrast);
        let target_rgb = observed_field.views.first().and_then(|view| {
            observed_view_central_rgb(&view.rgba, view.width, view.height)
        });
        let calibrated_ambient = observed_ambient_tint(base_ambient, target_rgb);
        let final_ambient = calibrated_ambient;
        if let Some(rgb) = target_rgb {
            eprintln!(
                "lighting closure: observed start RGB {:?} -> ambient tint {:?} (base {:?})",
                rgb, calibrated_ambient, base_ambient
            );
        }
        let mut exposure = 1.0f32;
        renderer.set_observed_hidden_now(&queue, true);
        renderer.set_display_identity(false);
        // Probe the route the clip will actually render, not only pose 0: a
        // walk through distinct observed rooms must not be exposed to one
        // dark room's brightness (or overcook brighter rooms). Up to nine
        // evenly spaced poses; a still clip probes its single camera.
        let calibration_camera = scene.camera.clone();
        let probe_source: Vec<rheo_dzog_render::room::RoomCamera> =
            if !still_poses.is_empty() {
                // Walk routes are resampled into still_poses above, so this
                // samples the actual route the clip renders (or the still pose
                // set when not walking).
                still_poses.clone()
            } else {
                vec![calibration_camera.clone()]
            };
        let probe_poses: Vec<rheo_dzog_render::room::RoomCamera> = {
            let n = probe_source.len();
            let count = n.min(9);
            (0..count)
                .map(|i| {
                    let index = if count > 1 {
                        i * (n - 1) / (count - 1)
                    } else {
                        0
                    };
                    probe_source[index].clone()
                })
                .collect()
        };
        // Settle the field's GI cascade before measuring: the first rendered
        // frames of a cold world are its convergence, not its scene (measured:
        // Q2 central luma 67 -> 107 -> 107.8 over three renders).
        scene.options.ambient = final_ambient;
        scene.options.exposure = exposure;
        renderer.set_architecture_light_gain(base_light);
        for _ in 0..3 {
            renderer.update_with_frame(&queue, &scene, &level_frame.field)?;
            let _ = renderer.render(&device, &queue, &view, render_w, render_h, &scene)?;
        }
        for iter in 0..5 {
            let mut sum = 0.0f32;
            for pose in &probe_poses {
                scene.camera = pose.clone();
                scene.options.ambient = final_ambient;
                scene.options.exposure = exposure;
                renderer.set_architecture_light_gain(base_light);
                renderer.update_with_frame(&queue, &scene, &level_frame.field)?;
                let _ = renderer.render(&device, &queue, &view, render_w, render_h, &scene)?;
                let probe = readback_rgba(
                    &device,
                    &queue,
                    &texture,
                    &readback,
                    render_w,
                    render_h,
                    padded,
                    options,
                    ssaa,
                )?;
                sum += rgba_central_luma(&probe, options.width as usize, options.height as usize)
                    .unwrap_or(0.0);
            }
            let measured = sum / probe_poses.len().max(1) as f32;
            eprintln!(
                "lighting closure: iter {iter} target {target:.2} probe {measured:.2} exposure {exposure:.3} ({} poses)",
                probe_poses.len()
            );
            if (measured - target).abs() <= 0.012 * target.max(1.0) {
                break;
            }
            let want = display_luma_radiance(target);
            let have = display_luma_radiance(measured);
            if have <= 1.0e-5 || want <= 0.0 {
                break;
            }
            let next = (exposure * (want / have)).clamp(0.02, 8.0);
            if (next - exposure).abs() <= 0.005 * exposure {
                break;
            }
            exposure = next;
        }
        scene.camera = calibration_camera;
        scene.options.ambient = final_ambient;
        calibrated_ambient_fill = Some(final_ambient);
        lighting_target = Some(target);
        inferred_exposure = exposure;
        let display_identity = observed_playback || !observed_hidden;
        scene.options.exposure = if display_identity {
            1.0
        } else {
            pose_exposure_override.unwrap_or(inferred_exposure)
        };
        renderer.set_observed_hidden_now(&queue, observed_hidden);
        renderer.set_display_identity(display_identity);
        lighting_calibrated = true;
        eprintln!("lighting closure: settled exposure {exposure:.3}");
        trace.event(
            "lighting_closure",
            serde_json::json!({
                "target_luma": target,
                "exposure": exposure,
                "probe_poses": probe_poses.len(),
                "world_biome_luma": target,
            }),
        );
    }
    let evidence_sequence = options
        .poses
        .as_deref()
        == Some(std::path::Path::new("evidence"))
        && options.frames.max(1) as usize == observed_views.len();
    let observed_idx = crate::play::evidence_playback_view_index(
        evidence_sequence,
        frame as usize,
        warmup as usize,
        observed_views.len(),
    )
    .filter(|&index| observed_views[index].matches(&scene.camera))
    .or_else(|| crate::play::nearest_matching_view(observed_views, &scene.camera));
    let observed = observed_idx.map(|index| &observed_views[index]);
        let (hp, hp_max, enemy, enemy_max, ammo, weapon) = if let Some(combat) = combat.as_ref() {
            (
                combat.actor_health,
                combat.actor_max,
                combat.enemy_health,
                combat.enemy_max,
                combat.ammo,
                combat.weapon().label.clone(),
            )
        } else if let Some((lf, _)) = learned_actor.as_ref() {
            (
                lf.hp,
                3,
                lf.enemy.map_or(0, |(_, hp)| hp),
                1,
                0,
                "LEARNED".to_string(),
            )
        } else {
            (3, 3, 3, 3, 0, "NONE".to_string())
        };
        let mission_text = if let Some(mission) = mission.as_ref() {
            format!(
                "{} {}",
                mission.phase.label(),
                if mission.done { "OPEN" } else { "LOCKED" }
            )
        } else if let Some((lf, _)) = learned_actor.as_ref() {
            format!("DONE {}/5", lf.done)
        } else {
            "FREE".to_string()
        };
        let status = crate::overlay::HudStatus {
            hp,
            hp_max,
            enemy,
            enemy_max,
            ammo,
            // What the body carries is what it took, not every relation it touched:
            // a door opens, an item is taken.
            items: interactables.as_ref().map_or(0, |set| {
                set.iter()
                    .filter(|object| object.action == ActionKind::Pickup && object.active())
                    .count() as u32
            }),
            weapon,
            mission: mission_text,
            distance: actor.as_ref().map_or(0.0, |actor| actor.distance),
            style: style.hud,
        };
    // Cross-fade reference: during the observed->inferred handoff, render the
    // pure inferred Holon carrier into a second frame so the observed frame
    // can dissolve into it over the transition interval instead of popping.
    let holon_reference = if observed_transition {
        renderer.set_observed_hidden_now(&queue, true);
        renderer.set_display_identity(false);
        let saved_exposure = scene.options.exposure;
        scene.options.exposure = inferred_exposure;
        let _ = renderer.render(&device, &queue, &view, render_w, render_h, &scene)?;
        let base = readback_rgba(
            &device,
            &queue,
            &texture,
            &readback,
            render_w,
            render_h,
            padded,
            options,
            ssaa,
        )?;
        renderer.set_observed_hidden_now(&queue, false);
        renderer.set_display_identity(true);
        scene.options.exposure = saved_exposure;
        Some(base)
    } else {
        None
    };
    // Observer HUD/overlay screen layers through the shared presentation
    // transport: rect/alpha/provenance come from the composed PresentationFrame,
    // form is an isolated reflectance placeholder (never an observed page).
    let mut screen_layers = Vec::new();
    if config.config.legacy.no_overlay != Some(true) {
        if let Some(overlay) = overlay.as_ref()
            && let Some(layer) = presentation.screen_layer(
                &runtime_layers,
                crate::presentation::PresentationRecordSource::Overlay(overlay),
                options.width,
                options.height,
            )?
        {
            screen_layers.push(layer);
        }
        if observed.is_none() && density_carrier.is_none() && !renderer.density_active() {
            if let Some(layer) = presentation.screen_layer(
                &runtime_layers,
                crate::presentation::PresentationRecordSource::Hud(&status),
                options.width,
                options.height,
            )? {
                screen_layers.push(layer);
            }
        }
    }
    // Dynamic capsule/sphere/panel process metadata rows indexed to the
    // renderer's dynamic arrays; observer rows keep their provenance explicit.
    let process_records = presentation.metadata_records(
        &dynamic_capsule_entries,
        scene.spheres.len(),
        scene.panels.len(),
    )
    .map_err(|error| format!("process metadata: {error}"))?;
    renderer
        .set_presentation(
            &device,
            &queue,
            rheo_dzog_render::room::PresentationUpload {
                billboards: None,
                screen_layers: Some(&screen_layers),
                process_metadata: Some(&process_records),
            },
        )
        .map_err(|error| format!("presentation: {error}"))?;
    let report = renderer.render(&device, &queue, &view, render_w, render_h, &scene)?;
    let now = std::time::Instant::now();
    stage_ms[2] = (now - stage_mark).as_secs_f64() * 1000.0;
    stage_mark = now;
    // One-hit provenance lens: the base field already resolved the closest
    // hit's page state. Product pixels with base/outside (3/4) are not
    // observed pages; the appearance projector must leave them to the base
    // scene. Diagnostic for now; a warm-session gate decides whether it
    // becomes the product path.
    let prov_mask = if diagnostics.prov_mask == Some(true) {
        crate::render::read_provenance(&device, &queue, &renderer, render_w, render_h).ok()
    } else {
        None
    };
        // Field-surface appearance: the density march is the geometry (one
        // surface crossing per ray); the footage is its radiance. Set when the
        // observed views have textured the field's own face this frame.
        let mut field_textured = false;
        if page_stats {
            eprintln!(
                "page: frame {frame} pages {}r/{}p/{}s bricks_dropped {} dirty {} obs_stale {} obs_overflow {} mats_dropped {} tex {}ev",
                complex.scene.resident_count(),
                complex.scene.pending_count(),
                complex.scene.stale_count(),
                report.gi_dropped_bricks,
                report.gi_dirty_bricks,
                report.observed_stale as u8,
                report.observed_overflow as u8,
                report.materials_dropped,
                report.textures_evicted
            );
        }
        // HM5 core display projection: unfold the observed seed's p-set light
        // target into the inferred carrier before readback. The GPU pass runs
        // on the rendered texture and writes its own display carrier; observed
        // playback never enters here.
        let projected_carrier = if observed_hidden && !observed_playback {
            if let (Some(target), Some(projection)) =
                (core_display_target.as_ref(), core_projection_gpu.as_ref())
            {
                let ramp = ((core_projection_frames as f32 + 1.0) / 6.0).clamp(0.0, 1.0);
                let reset_reference = core_projection_frames == 0;
                projection.apply(
                    &device,
                    &queue,
                    target.luma_mean,
                    target.luma_contrast,
                    0.55 * ramp,
                    target.saturation,
                    0.55,
                    reset_reference,
                )?;
                true
            } else {
                false
            }
        } else {
            false
        };
        if observed_hidden && !observed_playback {
            core_projection_frames = core_projection_frames.saturating_add(1);
        } else {
            core_projection_frames = 0;
        }
        let readback_texture = if projected_carrier {
            core_projection_gpu
                .as_ref()
                .map(|projection| projection.output_texture())
                .unwrap_or(&texture)
        } else {
            &texture
        };
        let projection_stats = if projected_carrier {
            core_projection_gpu
                .as_ref()
                .map(|projection| projection.stats_buffer())
        } else {
            None
        };
        let (mut rgba, unprojected_mean) = readback_rgba_with_stats(
            &device,
            &queue,
            readback_texture,
            &readback,
            render_w,
            render_h,
            padded,
            options,
            ssaa,
            projection_stats,
        )?;
        let now = std::time::Instant::now();
        stage_ms[3] = (now - stage_mark).as_secs_f64() * 1000.0;
        stage_mark = now;
        // The field's own surface, textured by the footage: every ray that met
        // the density crossing gets its radiance projected from the observed
        // views. This is the appearance law (surface from the field, light from
        // the source views), not a point splat. RHEO_WARP_SPLAT=1 restores the
        // old carrier for A/B measurement only.
        // Appearance belongs to the dense face. The near face (the fused
        // surface) answers "where did the ray stop" — its rasterized depth is
        // that answer — and the projector law samples the per-pixel depth
        // fields there, with its miss search. Shading the mesh's own
        // 12 cm-quantized colour instead measured 43.9 MAE at a midpoint
        // against 3.0 for this law (out/979), and six field ablations left
        // 43.90 unchanged, so the gap was the surface's quantization, not a
        // pass. RHEO_NO_DENSE_APPEARANCE restores the mesh shading for A/B.
        // When the renderer's own observed-depth pass is armed, it already
        // found the depth-field crossing and its measured radiance: this
        // projector is the older replacement and must not paint over it.
        let (dense_hits, hit_ids) = if base_scene
            || observed_depth_pass
            || field_config.no_dense_appearance == Some(true)
        {
            (None, None)
        } else if renderer.density_active() {
            (renderer.density_hits(&device, &queue), None)
        } else if mesh_geometry.is_some() {
            match renderer.observed_hits_with_ids(&device, &queue) {
                Some((width, height, depth, ids)) => (Some((width, height, depth)), Some(ids)),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        let hits_from_mesh = !renderer.density_active() && mesh_geometry.is_some();
        if !observed_depth_pass
            && !observed_views.is_empty()
            && field_config.warp_splat != Some(true)
        {
            if let Some((hit_w, hit_h, raw_hits)) = dense_hits {
                let centre = (ssaa / 2) as usize;
                let cam = &scene.camera;
                let tan_half = (0.5 * cam.fov_deg.to_radians()).tan();
                let aspect = options.width as f32 / options.height.max(1) as f32;
                let mut hits = Vec::with_capacity((options.width * options.height) as usize);
                for y in 0..options.height as usize {
                    let row = (y * ssaa as usize + centre).min(hit_h as usize - 1);
                    let gy = (1.0 - 2.0 * (y as f32 + 0.5) / options.height as f32) * tan_half;
                    for x in 0..options.width as usize {
                        let column = (x * ssaa as usize + centre).min(hit_w as usize - 1);
                        let mut t = raw_hits[row * hit_w as usize + column];
                        if hits_from_mesh && t.is_finite() {
                            // The depth attachment stores view-space z; the
                            // projector wants distance along the unit ray.
                            let gx = (2.0 * (x as f32 + 0.5) / options.width as f32 - 1.0)
                                * tan_half
                                * aspect;
                            t *= (1.0 + gx * gx + gy * gy).sqrt();
                            // DMESH4 inferred triangles (page -3) are not
                            // observed; a non-finite hit makes the appearance
                            // projector leave the mesh/field shading intact.
                            if let Some(prov) = &prov_mask {
                                let at = row * render_w as usize + column;
                                if let Some(bits) = prov.get(at) {
                                    // Carrier id in w: 1 observed, 2 scene,
                                    // 4 inferred, 0 background. Observed
                                    // appearance belongs only on carrier 1.
                                    if bits[3] != 1 {
                                        t = f32::NAN;
                                    }
                                }
                            }
                            if let (Some(ids), Some(mesh)) = (&hit_ids, &mesh_geometry) {
                                let id = ids[row * hit_w as usize + column] as usize;
                                // id 0 is a scene/background hit, not an
                                // observed mesh surface. Inferred DMESH4
                                // triangles are page -3. Neither may take
                                // observed radiance; the base scene/field
                                // layer stays.
                                if id == 0 {
                                    t = f32::NAN;
                                } else if let Some(tri) = mesh.triangles.get(id - 1) {
                                    if tri.p2[3] < -2.5 {
                                        t = f32::NAN;
                                    }
                                } else {
                                    // Inferenced exact architecture carrier
                                    // tail: never takes observed radiance.
                                    t = f32::NAN;
                                }
                            }
                        }
                        hits.push(t);
                    }
                }
                let covered = project_field_observed(
                    &mut rgba,
                    options.width as usize,
                    options.height as usize,
                    &hits,
                    cam.right(),
                    [-cam.up()[0], -cam.up()[1], -cam.up()[2]],
                    cam.forward(),
                    cam,
                    observed_views,
                    &config.config,
                );
                if diagnostics.warp_debug == Some(true) {
                    eprintln!(
                        "field appearance: {:.3} of the marched surface textured from {} views",
                        covered,
                        observed_views.len()
                    );
                }
                field_textured = true;
            }
        }
        // Forward-warp synthesis (opt-in): each observed view pushes its own
        // depth and radiance into this camera; the target reconciles them by
        // occlusion and depth agreement, then fills holes. It composes a view
        // instead of selecting one.
        if config.config.legacy.forward_synth == Some(true) && !observed_views.is_empty() {
            let gauge: f32 = field_config.synth_gauge.unwrap_or(1.0);
            let views: usize = field_config.synth_views.unwrap_or(8);
            let stride: usize = field_config.synth_stride.unwrap_or(2);
            let filled = crate::synth::forward_synthesize(
                &mut rgba,
                options.width as usize,
                options.height as usize,
                &scene.camera,
                observed_views,
                gauge,
                views,
                stride,
            );
            if diagnostics.warp_debug == Some(true) {
                eprintln!("forward synth: {filled:.3} pixels written");
            }
        }
        if let Some(dc) = density_carrier.as_ref() {
            if frame >= warmup {
                let cam = &scene.camera;
                let (rs, rc) = roll.sin_cos();
                let right = cam.right();
                // Image-up is -cam.up() for reconstruction bundles
                // (Y-down evidence world vs Y-up renderer basis;
                // measured: this negation gates 39.13 vs 53.79).
                let up = [-cam.up()[0], -cam.up()[1], -cam.up()[2]];
                let right_r = [
                    right[0] * rc + up[0] * rs,
                    right[1] * rc + up[1] * rs,
                    right[2] * rc + up[2] * rs,
                ];
                let up_r = [
                    up[0] * rc - right[0] * rs,
                    up[1] * rc - right[1] * rs,
                    up[2] * rc - right[2] * rs,
                ];
                dc.march.dispatch(
                    &device,
                    &queue,
                    &dc.cells,
                    &dc.cells_hi,
                    dc.split_z,
                    &dc.out_view,
                    cam.position,
                    right_r,
                    up_r,
                    cam.forward(),
                    dc.lo,
                    dc.dims,
                    dc.voxel,
                    dc.gain,
                    (0.5 * cam.fov_deg.to_radians()).tan(),
                    options.width as f32 / options.height.max(1) as f32,
                    dc.bg,
                    options.width,
                    options.height,
                );
                let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("density copy"),
                });
                enc.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture: &dc.out_img,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: &dc.staging,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(options.width * 16),
                            rows_per_image: Some(options.height),
                        },
                    },
                    wgpu::Extent3d {
                        width: options.width,
                        height: options.height,
                        depth_or_array_layers: 1,
                    },
                );
                queue.submit(Some(enc.finish()));
                let slice = dc.staging.slice(..);
                let (tx, rx) = std::sync::mpsc::channel();
                slice.map_async(wgpu::MapMode::Read, move |r| {
                    let _ = tx.send(r);
                });
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .map_err(|error| format!("GPU poll: {error}"))?;
                rx.recv()
                    .map_err(|error| format!("map channel: {error}"))?
                    .map_err(|error| format!("map: {error}"))?;
                let mapped = slice
                    .get_mapped_range()
                    .map_err(|error| format!("map range: {error}"))?;
                rgba.clear();
                for px in mapped.chunks_exact(16) {
                    let rd = |c: usize| {
                        f32::from_le_bytes([px[4 * c], px[4 * c + 1], px[4 * c + 2], px[4 * c + 3]])
                    };
                    let a = rd(3);
                    let lin: [f32; 3] = if dc.gain < 0.0 {
                        // Surface: alpha = hit distance (65504 = miss -> bg).
                        if a < 65504.0 { [rd(0), rd(1), rd(2)] } else { dc.bg }
                    } else {
                        // Volumetric: alpha = transmittance over bg.
                        [rd(0) + a * dc.bg[0], rd(1) + a * dc.bg[1], rd(2) + a * dc.bg[2]]
                    };
                    for c in 0..3 {
                        rgba.push((lin[c].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
                    }
                    rgba.push(255);
                }
                drop(mapped);
                dc.staging.unmap();
            }
        }
        if density_carrier.is_none() {
            if let Some(palette) = palette.as_ref() {
            quantize_rgba(
                &mut rgba,
                options.width,
                options.height,
                palette,
                scene.options.dither,
            );
            }
        }
        if options.temporal > 0.0 {
            // Temporal filter with neighbourhood clamping — the part of TAA that
            // does the work without motion vectors. The history sample is first
            // clamped into the current 3x3 colour range, so a moving edge cannot
            // trail: only variation *within* the local range (flicker, aliasing)
            // survives the blend. This is what lets the weight be pushed.
            let keep = options.temporal.clamp(0.0, 0.95);
            let (w, h) = (options.width as usize, options.height as usize);
            if let Some(prev) = previous.as_mut() {
                if prev.len() == rgba.len() && w > 2 && h > 2 {
                    let cur = rgba.clone();
                    let at = |x: usize, y: usize, c: usize| cur[(y * w + x) * 4 + c] as f32;
                    for y in 0..h {
                        for x in 0..w {
                            let i = (y * w + x) * 4;
                            for c in 0..3 {
                                let (mut lo, mut hi) = (255.0f32, 0.0f32);
                                for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                                    for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                                        let v = at(xx, yy, c);
                                        lo = lo.min(v);
                                        hi = hi.max(v);
                                    }
                                }
                                let history = if options.temporal_clamp {
                                    (prev[i + c] as f32).clamp(lo, hi)
                                } else {
                                    prev[i + c] as f32
                                };
                                rgba[i + c] = (cur[i + c] as f32 * (1.0 - keep)
                                    + history * keep)
                                    .round()
                                    .clamp(0.0, 255.0) as u8;
                            }
                            rgba[i + 3] = 255;
                        }
                    }
                    prev.copy_from_slice(&rgba);
                } else {
                    previous = Some(rgba.clone());
                }
            } else {
                previous = Some(rgba.clone());
            }
        }
        // At a registered pose the observed frame is the truth; at a novel pose
        // the observed radiance is reprojected through the proxy depth, with the
        // proxy render as the inferred fill. The source radiance already carries
        // its own weapon and HUD, so the synthetic faces are skipped when the
        // observation is used directly.
        // A/B control for the mesh carrier: the surfel/panel reprojector is
        // the legacy appearance path and it paints over whatever the renderer
        // resolved. Measured: two different meshes (TSDF 481k tris, density
        // 1.3M) produced identical frames because this step overwrote them.
        // Set RHEO_NO_REPROJECT=1 to score the renderer's own surface.
        if observed.is_none()
            && !base_scene
            && !observed_views.is_empty()
            && !field_textured
            && !observed_depth_pass
            && field_config.no_reproject != Some(true)
        {
            reproject_observed(
                &mut rgba,
                options.width as usize,
                options.height as usize,
                &observed_field.panels,
                &scene.camera,
                observed_views,
                &observed_field.surfels,
                observed_field.cell,
                &config.config,
            );
        }
        if let Some(base) = holon_reference.as_ref() {
            let t = handoff.transition.clamp(0.0, 1.0);
            if base.len() == rgba.len() && t > 0.0 {
                for i in 0..rgba.len() {
                    rgba[i] = (rgba[i] as f32 * (1.0 - t) + base[i] as f32 * t)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
        }
        if roll.abs() > 1.0e-5 && field_config.no_roll_rot != Some(true) {
            rotate_rgba(&mut rgba, options.width as usize, options.height as usize, roll);
        }
        let mut observed_blitted = false;
        if let Some(view) = observed {
            // The blit is the identity control (a recorded pose shows its own
            // frame). RHEO_FIELD_AT_OBSERVED=1 removes it so the projection law
            // itself can be scored at an observed pose.
            if !observed_hidden && field_config.field_at_observed != Some(true) {
                view.blit(&mut rgba, options.width as usize, options.height as usize);
                observed_blitted = true;
            }
        }
        // Measured auto-exposure closure for inferred continuation frames:
        // keep the inferred carrier's masked central luma near the observed
        // start view target, with damped per-frame feedback so dark corridor
        // poses do not collapse to black while bright poses do not pop.
        if observed_hidden
            && !observed_playback
            && lighting_calibrated
            && config.config.render.exposure.is_none()
            && let Some(target) = lighting_target
            && let Some(measured) = unprojected_mean.or_else(|| {
                rgba_central_luma(&rgba, options.width as usize, options.height as usize)
            })
        {
            inferred_exposure = damped_inferred_exposure(inferred_exposure, target, measured);
        }
        // A fast planar walk can step across the whole distance transition in
        // one frame. Preserve the shared-clock handoff with a bounded fade of
        // the last plain observed frame over the first inferred frames.
        let observed_plain = !observed_field.views.is_empty()
            && !observed_playback
            && !observed_hidden
            && handoff.transition <= 0.0;
        if observed_plain {
            match handoff_observed_hold.as_mut() {
                Some(hold) if hold.len() == rgba.len() => hold.copy_from_slice(&rgba),
                _ => handoff_observed_hold = Some(rgba.clone()),
            }
        }
        if handoff_afterglow_remaining == 0
            && observed_hidden
            && !observed_playback
            && handoff.transition <= 0.0
            && !previous_handoff_hidden
            && handoff_observed_hold.is_some()
        {
            handoff_afterglow_remaining =
                crate::scene_runtime::observed_handoff_afterglow_frames(planar_sheet);
            handoff_afterglow_start_weight =
                1.0 - previous_handoff_transition.clamp(0.0, 1.0);
        }
        if handoff_afterglow_remaining > 0
            && observed_hidden
            && !observed_playback
            && let Some(hold) = handoff_observed_hold.as_ref()
            && hold.len() == rgba.len()
        {
            let weight = crate::scene_runtime::observed_handoff_afterglow_weight(
                handoff_afterglow_remaining,
                crate::scene_runtime::observed_handoff_afterglow_frames(planar_sheet),
            ) * handoff_afterglow_start_weight;
            if weight > 0.0 {
                for (out, observed) in rgba.iter_mut().zip(hold.iter()) {
                    *out = ((*out as f32) * (1.0 - weight)
                        + (*observed as f32) * weight)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
            handoff_afterglow_remaining -= 1;
            if handoff_afterglow_remaining == 0 {
                handoff_observed_hold = None;
            }
        }
        let mut planar_chart_rendered = false;
        let mut planar_motif_rendered = false;
        let planar_chart_allowed =
            !inferred_start && config.config.control.spawn_light.is_none();
        if planar_chart_allowed && let Some(chart) = planar_chart.as_mut() {
            if observed_playback {
                if let Some(index) = observed_idx {
                    chart.note_observed_match(index);
                } else if frame >= warmup
                    && chart.render_observed_novel(
                        observed_views,
                        &scene.camera,
                        &mut rgba,
                        options.width as usize,
                        options.height as usize,
                    )
                {
                    planar_chart_rendered = true;
                    observed_blitted = false;
                }
            } else {
                chart.ensure_start(observed_views, observed_idx, &scene.camera, &still_poses);
                if !observed_blitted && frame >= warmup {
                    let motif_available = chart.has_motif();
                    let recorded_index = frame.saturating_sub(warmup) as usize;
                    if motif_available && recorded_index == 0 {
                        if chart.render_observed_start(
                            observed_views,
                            &mut rgba,
                            options.width as usize,
                            options.height as usize,
                        ) {
                            planar_chart_rendered = true;
                        }
                    } else {
                        let rendered = chart.render_free_roam(
                            observed_views,
                            &scene.camera,
                            recorded_index,
                            &mut rgba,
                            options.width as usize,
                            options.height as usize,
                        );
                        if motif_available && rendered {
                            planar_motif_rendered = true;
                        } else if rendered {
                            planar_chart_rendered = true;
                            if chart.temporal_cycle() {
                                observed_blitted = true;
                            }
                        }
                    }
                }
            }
        }
        // The observer-attached face (measured HUD/held viewmodel pixels from
        // the OBSV alpha mask) stays screen-fixed over both observed and
        // inferred carriers. It is composed after world exposure/afterglow,
        // never stored in world geometry/pages/GI; RHEO_NO_OVERLAY hides it as
        // the counterfactual control.
        if observer_face_overlay_enabled(
            observed_blitted,
            config.config.legacy.no_overlay,
        ) && let Some(index) = nearest_observer_view(observed_views, &scene.camera)
            && let Some(bounds) = observer_face_bounds.get(index).copied().flatten()
        {
            let dims = (options.width as usize, options.height as usize);
            match observer_face_overlay.as_ref() {
                Some(overlay)
                    if overlay.view == index && (overlay.width, overlay.height) == dims =>
                {
                    apply_observer_face_overlay(&mut rgba, overlay);
                }
                _ => {
                    let overlay =
                        build_observer_face_overlay(index, dims.0, dims.1, &observed_views[index], bounds);
                    apply_observer_face_overlay(&mut rgba, &overlay);
                    observer_face_overlay = Some(overlay);
                }
            }
        }
        previous_handoff_hidden = observed_hidden;
        previous_handoff_transition = handoff.transition;
        if let (Some(dir), true) = (record_dir.as_ref(), frame >= warmup) {
            let path = dir.join(format!("frame_{:04}.png", frame - warmup));
            image::save_buffer(
                &path,
                &rgba,
                options.width,
                options.height,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("{}: {error}", path.display()))?;
        }
        if let Some(shot) = pending_shot.take() {
            image::save_buffer(
                &shot,
                &rgba,
                options.width,
                options.height,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("{shot}: {error}"))?;
            let status = serde_json::json!({
                "frame": frame,
                "shot": shot,
                "camera": {
                    "position": scene.camera.position,
                    "yaw": scene.camera.yaw,
                    "pitch": scene.camera.pitch,
                    "fov_deg": scene.camera.fov_deg,
                },
                "elapsed_s": startup.elapsed().as_secs_f32(),
            });
            let status_path = format!("{}.status", control.as_deref().unwrap_or("shot"));
            std::fs::write(&status_path, serde_json::to_string_pretty(&status).unwrap_or_default())
                .map_err(|error| format!("{status_path}: {error}"))?;
            eprintln!("control: shot {shot} at frame {frame} ({status_path})");
        }
        if frame >= warmup {
            if !observed_field.views.is_empty()
                && !planar_motif_rendered
                && (observed_playback || !observed_hidden || planar_chart_rendered)
            {
                observed_frames += 1;
            } else {
                inferred_frames += 1;
            }
            println!(
                "dzog-play: frame {} {}x{}",
                frame - warmup,
                options.width,
                options.height
            );
            let now = std::time::Instant::now();
            stage_ms[4] = (now - stage_mark).as_secs_f64() * 1000.0;
            for slot in 0..5 {
                stage_sums[slot] += stage_ms[slot];
            }
            stage_frames += 1;
            frame_times.push(frame_start.elapsed().as_secs_f32() * 1000.0);
        }
    }
    if timing && !frame_times.is_empty() {
        frame_times.sort_by(f32::total_cmp);
        let p50 = frame_times[frame_times.len() / 2];
        let p95 = frame_times[(frame_times.len() * 95 / 100).min(frame_times.len() - 1)];
        println!(
            "timing: frames {}, median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            frame_times.len(),
            p50,
            p95,
            frame_times[frame_times.len() - 1]
        );
        if !render_times.is_empty() {
            render_times.sort_by(f32::total_cmp);
            let r50 = render_times[render_times.len() / 2];
            let r95 = render_times[(render_times.len() * 95 / 100).min(render_times.len() - 1)];
            println!(
                "timing: render+readback frames {}, median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
                render_times.len(),
                r50,
                r95,
                render_times[render_times.len() - 1]
            );
        }
    }
    if timing && stage_frames > 0 {
        let avg = |slot: usize| stage_sums[slot] / stage_frames as f64;
        println!(
            "timing: stages avg ms pre {:.2} update {:.2} submit {:.2} readback {:.2} post {:.2}",
            avg(0),
            avg(1),
            avg(2),
            avg(3),
            avg(4)
        );
    }
    println!("field: gi_updates {} (settled)", renderer.gi_updates());
    if let Some(actor) = actor.as_ref() {
        println!(
            "session: actor final {:.2},{:.2}, distance {:.2} m, interactions {interactions}, hp {}, enemy {}, mission {}",
            actor.position[0],
            actor.position[2],
            actor.distance,
            combat.as_ref().map_or(3, |combat| combat.actor_health),
            combat.as_ref().map_or(0, |combat| combat.enemy_health),
            mission
                .as_ref()
                .map_or("none".to_string(), |mission| format!("{:?}", mission.phase))
        );
    }
    // A scene-level mover trace: what moved, frame by frame, and whether it was
    // answered. This is the evidence P3 asks for; a bundle carries none today.
    if let Some(path) = diagnostics.mover_trace.as_deref() {
        let mut out = String::new();
        for (frame, xyz, hit) in mover_trace.iter() {
            out.push_str(&format!(
                "{{\"frame\":{frame},\"x\":{:.4},\"y\":{:.4},\"z\":{:.4},\"hit\":{hit}}}\n",
                xyz[0], xyz[1], xyz[2]
            ));
        }
        std::fs::write(path, out).map_err(|e| format!("mover trace: {e}"))?;
    }
    if options.extent {
        if let Some(actor) = actor.as_ref() {
            report_extent(&authored, actor.distance);
        } else {
            let dx = authored.room_max[0] - authored.room_min[0];
            let dz = authored.room_max[2] - authored.room_min[2];
            println!(
                "extent: seed room {dx:.2} x {dz:.2} (diagonal {:.2}), no mission chain; \
                 observed-only extent",
                (dx * dx + dz * dz).sqrt()
            );
        }
    }
    if let (Some(dir), Some(video)) = (record_dir.as_ref(), options.record_video.as_ref()) {
        if preview_mode {
            eprintln!("preview: kept {} frames without encode", delivered_frames);
        } else {
            encode_video(dir, video, options.fps)?;
            if diagnostics.keep_frames != Some(true) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
    if preview_mode {
        if let Some(dir) = record_dir.as_ref() {
            println!("preview: {} frames -> {}", delivered_frames, dir.display());
        }
    }
    let bundle_bytes = std::fs::read(&options.bundle).ok();
    let bundle_sha256 = bundle_bytes.as_deref().map(sha256_hex).unwrap_or_default();
    let bundle_manifest = bundle_bytes
        .as_deref()
        .and_then(|bytes| read_manifest(bytes).ok());
    let fidelity_summary = serde_json::json!({
        "schema": "rheo-fidelity-summary/1",
        "label": bundle_manifest.as_ref().and_then(|manifest| manifest.get("fidelity")).cloned().unwrap_or(serde_json::Value::Null),
        "bundle_schema": bundle_manifest.as_ref().and_then(|manifest| manifest.get("schema")).cloned().unwrap_or(serde_json::Value::Null),
        "sections": bundle_manifest.as_ref().and_then(|manifest| manifest.get("sections")).and_then(|sections| sections.as_array()).map(|sections| sections.len()),
    });
    let mut world_summary = match bundle_bytes.as_deref().and_then(|bytes| {
        read_section(bytes, rheo_dzog::observed_world::OBSERVED_WORLD_SECTION).ok()
    }) {
        Some(raw) => match rheo_dzog::observed_world::ObservedWorld::decode(&raw) {
            Ok(world) => {
                let digest = world
                    .digest()
                    .map(|digest| digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>())
                    .unwrap_or_default();
                serde_json::json!({
                    "schema": "rheo-world-summary/1",
                    "present": true,
                    "world_schema": world.schema,
                    "digest": digest,
                    "frames": world.frame_count,
                    "valid_frames": world.valid_frames,
                    "unknown_frames": world.unknown_frames,
                    "unknown_fraction": world.unknown_fraction,
                    "dropped_frames": world.dropped_frames,
                    "regions": world.regions.len(),
                    "materials": world.materials.len(),
                    "features": world.features.len(),
                    "contacts": world.contacts.len(),
                    "residual": world.residual,
                })
            }
            Err(error) => serde_json::json!({
                "schema": "rheo-world-summary/1",
                "present": true,
                "error": error,
            }),
        },
        None => serde_json::json!({
            "schema": "rheo-world-summary/1",
            "present": false,
        }),
    };
    if let Some(raw) = bundle_bytes
        .as_deref()
        .and_then(|bytes| read_section(bytes, "holomovement").ok())
    {
        let decoded_seed = if raw.starts_with(b"HSEED4\x00\x01") {
            rheo_dzog::holomovement_bridge::CoreSeed::decode_hseed4(&raw)
        } else {
            std::str::from_utf8(&raw)
                .map_err(|error| error.to_string())
                .and_then(rheo_dzog::holomovement_bridge::CoreSeed::decode_json)
        };
        let holomovement_summary = match decoded_seed
            .and_then(|seed| rheo_dzog::holomovement_bridge::core_seed_summary(&seed))
        {
            Ok(summary) => serde_json::json!({
                "schema": "rheo-holomovement-seed/1",
                "present": true,
                "digest": summary.digest,
                "regions": summary.regions,
                "contacts": summary.contacts,
                "channels": summary.channels,
                "observations": summary.observations,
                "dual_transform_invertible": summary.dual_transform_invertible,
            }),
            Err(error) => serde_json::json!({
                "schema": "rheo-holomovement-seed/1",
                "present": true,
                "error": error,
            }),
        };
        if let Some(object) = world_summary.as_object_mut() {
            object.insert("holomovement".into(), holomovement_summary);
        }
    }
    let seed_summary = match runtime_seed.as_ref() {
        Some(seed) => serde_json::json!({
            "schema": "rheo-seed-summary/1",
            "present": true,
            "source_digest": seed.source_digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
            "observer_digest": seed.biome.as_ref().map(|biome| biome.observer_digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>()).unwrap_or_default(),
            "levels": seed.levels,
            "support_cell": seed.support_cell,
            "bounds_min": seed.bounds.min,
            "bounds_max": seed.bounds.max,
            "atoms": seed.atoms.len(),
            "motors": seed.motors.len(),
            "materials": seed.materials.len(),
            "features": seed.features.len(),
            "rooms": seed.rooms.len(),
        }),
        None => serde_json::json!({
            "schema": "rheo-seed-summary/1",
            "present": false,
        }),
    };
    let route_visit_detail: Vec<serde_json::Value> = route_visited
        .iter()
        .filter_map(|&index| {
            stream_state
                .as_ref()
                .and_then(|stream| stream.route.stops.get(index))
                .map(|stop| {
                    serde_json::json!({
                        "stop": index,
                        "node": stop.node,
                        "k": stop.k,
                        "region": stop.region,
                        "layer": stop.layer,
                        "floor_y": stop.floor_y,
                        "sky_openness": stop.sky_openness,
                        "signature": stop.signature,
                        "portal_kind": stop.portal_kind,
                        "observed_luminaire": stop.observed_luminaire,
                        "feature_count": stop.feature_count,
                        "chroma": stop.chroma,
                        "salience": stop.salience,
                        "landmark": stop.landmark,
                    })
                })
        })
        .collect();
    let process_manifest = process_timeline.manifest_json();
    let presentation_manifest =
        crate::presentation::PresentationFrame::compose(&process_timeline).manifest_json();
    let closure_manifest = closure_summary.unwrap_or_else(|| {
        serde_json::json!({
            "schema": "rheo-closure-summary/1",
            "digest": closure_digest,
        })
    });
    let (
        visited_distinct_stops,
        visited_distinct_regions,
        landmark_regions,
        landmark_regions_visited,
        landmark_coverage,
        visited_salience_share,
    ) = match stream_state.as_ref() {
        Some(stream) => {
            let route = &stream.route;
            let mut unique = route_visited.clone();
            unique.sort_unstable();
            unique.dedup();
            let mut regions: Vec<usize> = unique
                .iter()
                .filter_map(|&index| route.stops.get(index).map(|stop| stop.region))
                .collect();
            regions.sort_unstable();
            regions.dedup();
            let landmarks = route.stops.iter().filter(|stop| stop.landmark).count();
            let landmarks_visited = unique
                .iter()
                .filter_map(|&index| route.stops.get(index))
                .filter(|stop| stop.landmark)
                .count();
            let total_salience: f32 = route.stops.iter().map(|stop| stop.salience).sum();
            let visited_salience: f32 = unique
                .iter()
                .filter_map(|&index| route.stops.get(index))
                .map(|stop| stop.salience)
                .sum();
            let landmark_coverage = if landmarks > 0 {
                landmarks_visited as f32 / landmarks as f32
            } else {
                0.0
            };
            let salience_share = if total_salience > 1.0e-6 {
                (visited_salience / total_salience).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (
                unique.len(),
                regions.len(),
                landmarks,
                landmarks_visited,
                landmark_coverage,
                salience_share,
            )
        }
        None => (0, 0, 0, 0, 0.0, 0.0),
    };
    let observed_span_m: f32 = observed_field
        .views
        .windows(2)
        .map(|pair| {
            let d = [
                pair[1].position[0] - pair[0].position[0],
                pair[1].position[1] - pair[0].position[1],
                pair[1].position[2] - pair[0].position[2],
            ];
            d[0].hypot(d[1]).hypot(d[2])
        })
        .sum();
    let source_frames = stream_state
        .as_ref()
        .map_or(0, |stream| stream.route.source_frames);
    let (architecture_observed_surfaces, architecture_inferred_surfaces) = stream_state
        .as_ref()
        .map_or((0, 0), |stream| {
            (
                stream.observed_surface_triangles,
                stream.inferred_surface_triangles,
            )
        });
    let observed_surface_triangles =
        mesh_observed_triangles + architecture_observed_surfaces;
    let inferred_surface_triangles =
        mesh_inferred_triangles + architecture_inferred_surfaces;
    let observed_share = crate::scene_runtime::observed_share_summary(
        observed_field.views.len(),
        source_frames,
        observed_span_m,
        observed_frames,
        inferred_frames,
        observed_surface_triangles,
        inferred_surface_triangles,
    );
    let route_manifest = match stream_state.as_ref() {
        Some(stream) => {
            let route = &stream.route;
            serde_json::json!({
                "schema": "rheo-route-summary/1",
                "digest": route_digest,
                "visited_stops": route_visit_detail,
                "stops": route.stops.len(),
                "path_steps": route.path.len(),
                "edges": route.edges.len(),
                "branches": route.branches,
                "loops": route.loops,
                "levels": route.levels,
                "components": route.components,
                "distinct_regions": route.distinct_regions,
                "biome_regions": route.biome_regions,
                "coverage": route.route_theme_coverage,
                "portals": route.portal_count,
                "observed_luminaires": route.observed_luminaires,
                "feature_count": route.feature_count,
                "walk_speed_mps": route.walk_speed_mps,
                "source_frames": route.source_frames,
                "mean_salience": route.mean_salience,
                "landmark_regions": landmark_regions,
                "visited_distinct_stops": visited_distinct_stops,
                "visited_distinct_regions": visited_distinct_regions,
                "landmark_regions_visited": landmark_regions_visited,
                "landmark_coverage": landmark_coverage,
                "visited_salience_share": visited_salience_share,
            })
        }
        None => serde_json::json!({
            "schema": "rheo-route-summary/1",
            "digest": route_digest,
            "visited_stops": route_visit_detail,
            "stops": 0,
            "path_steps": 0,
            "edges": 0,
            "branches": 0,
            "loops": 0,
            "levels": 0,
            "components": 0,
            "mean_salience": 0.0,
            "landmark_regions": 0,
            "visited_distinct_stops": 0,
            "visited_distinct_regions": 0,
            "landmark_regions_visited": 0,
            "landmark_coverage": 0.0,
            "visited_salience_share": 0.0,
        }),
    };
    let (source_digest, observer_digest, biome_digest, implicate_sha256) =
        if let Some(stream) = stream_state.as_ref() {
            let seed = &stream.seed;
            (
                seed.source_digest
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>(),
                seed.biome
                    .as_ref()
                    .map(|biome| {
                        biome
                            .observer_digest
                            .iter()
                            .map(|byte| format!("{byte:02x}"))
                            .collect::<String>()
                    })
                    .unwrap_or_default(),
                seed.biome
                    .as_ref()
                    .and_then(|biome| serde_json::to_vec(biome).ok())
                    .map(|bytes| sha256_hex(&bytes))
                    .unwrap_or_default(),
                seed.encode().map(|bytes| sha256_hex(&bytes)).unwrap_or_default(),
            )
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };
    let mut sorted_frame_times = frame_times.clone();
    sorted_frame_times.sort_by(f32::total_cmp);
    let frame_ms_p50 = if sorted_frame_times.is_empty() {
        None
    } else {
        Some(sorted_frame_times[sorted_frame_times.len() / 2])
    };
    let frame_ms_p95 = if sorted_frame_times.is_empty() {
        None
    } else {
        Some(sorted_frame_times[(sorted_frame_times.len() * 95 / 100).min(sorted_frame_times.len() - 1)])
    };
    let mut manifest = serde_json::json!({
        "schema": "rheo-run-manifest/2",
        "reports": {
            "schema": "rheo-report-chain/1",
            "world": { "field": "world", "schema": "rheo-world-summary/1" },
            "seed": { "field": "seed", "schema": "rheo-seed-summary/1" },
            "closure": { "field": "closure", "schema": "rheo-closure-summary/1" },
            "route": { "field": "route", "schema": "rheo-route-summary/1" },
            "fidelity": { "field": "fidelity", "schema": "rheo-fidelity-summary/1" },
            "config": { "field": "config", "schema": crate::config::CONFIG_SCHEMA },
            "process": { "field": "processes", "schema": process_manifest["schema"] },
            "walk": { "field": "walk", "schema": "rheo-walk-summary/1" },
        },
        "source": {
            "bundle": options.bundle,
            "bundle_sha256": bundle_sha256,
            "source_digest": source_digest,
            "config_digest": config.digest(),
        },
        "observer": {
            "digest": observer_digest,
            "frames": observer_record.as_ref().map_or(0, |record| record.frames.len()),
        },
        "biome": { "digest": biome_digest },
        "world": world_summary,
        "seed": seed_summary,
        "fidelity": fidelity_summary,
        "config": config.manifest_json(),
        "closure": closure_manifest,
        "route": route_manifest,
        "implicate_sha256": implicate_sha256,
        "processes": process_manifest,
        "handoff": last_handoff,
        "observed_share": observed_share,
        "presentation": presentation_manifest,
        "walk": walk_summary,
        "render": {
            "width": options.width,
            "height": options.height,
            "frames": options.frames,
            "fps": options.fps,
            "ssaa": options.ssaa,
            "render_scale": options.render_scale,
            "walk": options.walk,
            "play": options.play,
            "record": options.record,
            "record_video": options.record_video,
            "exposure": inferred_exposure,
            "lighting_calibrated": lighting_calibrated,
        },
        "timings": {
            "total_seconds": record_start.elapsed().as_secs_f64(),
            "recorded_frames": frame_times.len(),
            "frame_ms_p50": frame_ms_p50,
            "frame_ms_p95": frame_ms_p95,
        },
    });
    if let Some(summary) = support_carrier_summary.as_ref() {
        if let Some(object) = manifest.as_object_mut() {
            object.insert("support_splat_carrier".into(), summary.clone());
        }
    }
    if config.config.carrier.support_splat == Some(true) {
        const SUPPORT_SPLAT_MIN_SPREAD: f64 = 0.15;
        const GENERATED_SPLAT_SPACING: f32 = 0.2;
        let diagnostic = std::fs::read(&options.bundle)
            .ok()
            .and_then(|bytes| read_section(&bytes, "holomovement").ok())
            .and_then(|raw| {
                if raw.starts_with(b"HSEED4\x00\x01") {
                    rheo_dzog::holomovement_bridge::CoreSeed::decode_hseed4(&raw).ok()
                } else {
                    std::str::from_utf8(&raw)
                        .ok()
                        .and_then(|text| rheo_dzog::holomovement_bridge::CoreSeed::decode_json(text).ok())
                }
            })
            .map(|seed| {
                let Some(chart) = seed.support_splat_charts.first() else {
                    return serde_json::json!({
                        "enabled": true, "available": false, "reason": "no_support_splat_chart"
                    });
                };
                let field = rheo_dzog::holomovement_bridge::SupportSplatField::from_chart(chart);
                match field {
                    Ok(field) => {
                        let spread = field.normal_spread();
                        let structured = spread >= SUPPORT_SPLAT_MIN_SPREAD;
                        let lattice = field.infer_lattice();
                        let lattice_cell_radius = 2i32;
                        let camera_pose = still_poses.first().cloned().or_else(|| {
                            observed_views.first().map(|view| rheo_dzog_render::room::RoomCamera {
                                position: view.position,
                                yaw: view.yaw,
                                pitch: view.pitch,
                                fov_deg: view.fov_deg,
                            })
                        });
                        let (generated_window, generated_error) = match stream_state.as_ref() {
                            Some(state) => match rheo_dzog::holomovement_bridge::generated_support_splat_from_window(
                                &state.seed,
                                state.options,
                                GENERATED_SPLAT_SPACING,
                            ) {
                                Ok(Some(window)) => (Some(window), None),
                                Ok(None) => (None, Some("no_generated_forms".to_string())),
                                Err(error) => (None, Some(error)),
                            },
                            None => (None, Some("no_stream_state".to_string())),
                        };
                        let generated_field = generated_window
                            .as_ref()
                            .and_then(|window| window.generated.field(0.0).ok().flatten());
                        let generated_spread = generated_field
                            .as_ref()
                            .map(|field| field.normal_spread())
                            .unwrap_or(0.0);
                        let generated_structured = generated_spread >= SUPPORT_SPLAT_MIN_SPREAD;
                        let mut angle_coverage = serde_json::Map::new();
                        let mut coverage = 0.0f64;
                        let mut rays = 0usize;
                        let mut generated_angle_coverage = serde_json::Map::new();
                        let mut generated_coverage = 0.0f64;
                        let mut generated_rays = 0usize;
                        if (structured || generated_structured)
                            && let Some(camera) = camera_pose.as_ref()
                        {
                            let aspect = options.width as f64 / options.height.max(1) as f64;
                            let tan_half = (f64::from(camera.fov_deg).to_radians() * 0.5).tan();
                            for (angle_label, yaw_offset, pitch_offset) in [
                                ("center", 0.0f32, 0.0f32),
                                ("yaw_left", -0.5, 0.0),
                                ("yaw_right", 0.5, 0.0),
                                ("pitch_up", 0.0, 0.25),
                                ("pitch_down", 0.0, -0.25),
                            ] {
                                let yaw = camera.yaw + yaw_offset;
                                let pitch = (camera.pitch + pitch_offset).clamp(-1.4, 1.4);
                                let (sy, cy) = yaw.sin_cos();
                                let (sp, cp) = pitch.sin_cos();
                                let forward = [sy * cp, sp, cy * cp];
                                let mut right = [forward[2], 0.0, -forward[0]];
                                let right_len = (right[0] * right[0] + right[2] * right[2]).sqrt().max(1.0e-6);
                                right = [right[0] / right_len, 0.0, right[2] / right_len];
                                let up = [
                                    forward[1] * right[2] - forward[2] * right[1],
                                    forward[2] * right[0] - forward[0] * right[2],
                                    forward[0] * right[1] - forward[1] * right[0],
                                ];
                                let mut directions = Vec::with_capacity(33 * 19);
                                for gy in 0..19usize {
                                    let ny = 1.0 - 2.0 * (gy as f64 + 0.5) / 19.0;
                                    for gx in 0..33usize {
                                        let nx = 2.0 * (gx as f64 + 0.5) / 33.0 - 1.0;
                                        let sx = nx * tan_half * aspect;
                                        let sy = ny * tan_half;
                                        directions.push([
                                            f64::from(forward[0]) + sx * f64::from(right[0]) + sy * f64::from(up[0]),
                                            f64::from(forward[1]) + sx * f64::from(right[1]) + sy * f64::from(up[1]),
                                            f64::from(forward[2]) + sx * f64::from(right[2]) + sy * f64::from(up[2]),
                                        ]);
                                    }
                                }
                                let origin = [
                                    f64::from(camera.position[0]),
                                    f64::from(camera.position[1]),
                                    f64::from(camera.position[2]),
                                ];
                                let angle_rays = directions.len();
                                if structured {
                                    let hits = if let Some(lattice) = lattice.as_ref() {
                                        field
                                            .project_depth_lattice(
                                                origin,
                                                &directions,
                                                lattice,
                                                lattice_cell_radius,
                                            )
                                            .iter()
                                            .filter(|hit| hit.is_some())
                                            .count()
                                    } else {
                                        field
                                            .project_depth(origin, &directions)
                                            .iter()
                                            .filter(|hit| hit.is_some())
                                            .count()
                                    };
                                    let angle_cov = hits as f64 / angle_rays.max(1) as f64;
                                    angle_coverage.insert(
                                        angle_label.into(),
                                        serde_json::json!({"hits": hits, "rays": angle_rays, "coverage": angle_cov}),
                                    );
                                    if angle_label == "center" {
                                        rays = angle_rays;
                                        coverage = angle_cov;
                                    }
                                }
                                if generated_structured && let Some(generated) = generated_field.as_ref() {
                                    let generated_hits = generated
                                        .project_depth(origin, &directions)
                                        .iter()
                                        .filter(|hit| hit.is_some())
                                        .count();
                                    let generated_cov = generated_hits as f64 / angle_rays.max(1) as f64;
                                    generated_angle_coverage.insert(
                                        angle_label.into(),
                                        serde_json::json!({"hits": generated_hits, "rays": angle_rays, "coverage": generated_cov}),
                                    );
                                    if angle_label == "center" {
                                        generated_rays = angle_rays;
                                        generated_coverage = generated_cov;
                                    }
                                }
                            }
                        }
                        let generated_diag = match generated_window.as_ref() {
                            Some(window) => serde_json::json!({
                                "enabled": true,
                                "available": true,
                                "forms": window.forms,
                                "observed_regions": window.observed_regions,
                                "inferred_regions": window.inferred_regions,
                                "sampled_forms": window.generated.sampled_forms,
                                "observed_forms": window.generated.observed_forms,
                                "inferred_forms": window.generated.inferred_forms,
                                "points": window.generated.chart.points.len(),
                                "clips": window.generated.clips.len(),
                                "splat_radius": window.generated.chart.splat_radius,
                                "normal_spread": generated_spread,
                                "structured_gate": generated_structured,
                                "rays": generated_rays,
                                "coverage": generated_coverage,
                                "angle_coverage": generated_angle_coverage,
                            }),
                            None => serde_json::json!({
                                "enabled": true,
                                "available": false,
                                "reason": generated_error,
                            }),
                        };
                        serde_json::json!({
                            "enabled": true,
                            "available": true,
                            "points": field.points.len(),
                            "normal_spread": spread,
                            "structured_gate": structured,
                            "lattice": lattice,
                            "lattice_cell_radius": lattice_cell_radius,
                            "rays": rays,
                            "coverage": coverage,
                            "angle_coverage": angle_coverage,
                            "generated_biome": generated_diag,
                        })
                    }
                    Err(error) => serde_json::json!({
                        "enabled": true, "available": false, "error": format!("{error:?}")
                    }),
                }
            })
            .unwrap_or_else(|| serde_json::json!({
                "enabled": true, "available": false, "reason": "no_core_seed"
            }));
        if let Some(object) = manifest.as_object_mut() {
            object.insert("support_splat".into(), diagnostic);
        }
    }
    if let Some(path) = options.manifest.as_ref() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(
            path,
            serde_json::to_string_pretty(&manifest).unwrap_or_default(),
        )
        .map_err(|error| format!("{}: {error}", path.display()))?;
        eprintln!("manifest: {}", path.display());
    }
    trace.event("process_complete", process_timeline.trace_fields());
    trace.event(
        "complete",
        serde_json::json!({
            "bundle_sha256": bundle_sha256,
            "source_digest": manifest["source"]["source_digest"],
            "observer_digest": manifest["observer"]["digest"],
            "biome_digest": manifest["biome"]["digest"],
            "closure_digest": manifest["closure"]["digest"],
            "route_digest": manifest["route"]["digest"],
            "visited_stops": route_visited.len(),
            "observed_frame_share": observed_share.observed_frame_share,
            "observed_surface_share": observed_share.observed_surface_share,
            "total_seconds": record_start.elapsed().as_secs_f64(),
            "process_world": process_timeline.summary().world,
            "process_observer_attached": process_timeline.summary().observer_attached,
            "process_free": process_timeline.summary().free,
            "process_epoch": process_timeline.set.clock.epoch,
        }),
    );
    Ok(())
}


/// Apply a runtime measured-appearance overlay to the loaded field material
/// p-sets without repacking the bundle. Supports either an observed-world v2
/// JSON (mapped through the bundle's `field_materials.observed_material`) or a
/// `rheo-field-materials/1` JSON. Inferred carriers still synthesize from the
/// measured order and never sample an observed page.
pub(crate) fn apply_appearance_overlay(
    field: &mut FieldTextureUpload,
    bundle: &Path,
    path: &Path,
) -> Result<usize, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if value.get("schema").and_then(|v| v.as_str()) == Some("rheo-field-materials/1") {
        field.observed_psets = parse_field_material_psets(Some(&value));
        return Ok(field.observed_psets.iter().flatten().count());
    }
    let world = rheo_dzog::observed_world::ObservedWorld::decode(&bytes)
        .map_err(|error| format!("appearance overlay: {error}"))?;
    let bundle_bytes = std::fs::read(bundle)
        .map_err(|error| format!("appearance overlay bundle {}: {error}", bundle.display()))?;
    let meta = read_section(&bundle_bytes, "field_materials")
        .ok()
        .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok());
    let mut mapped = false;
    let mut applied = 0usize;
    if let Some(entries) = meta
        .as_ref()
        .and_then(|value| value.get("materials"))
        .and_then(|value| value.as_array())
    {
        for (index, entry) in entries.iter().enumerate() {
            let seed_material = entry
                .get("material")
                .and_then(|value| value.as_u64())
                .map(|value| value as usize)
                .unwrap_or(index);
            let Some(world_material) = entry
                .get("observed_material")
                .and_then(|value| value.as_u64())
                .map(|value| value as usize)
            else {
                continue;
            };
            let Some(material) = world.materials.get(world_material) else {
                continue;
            };
            let Some(appearance) = material.appearance.as_ref() else {
                continue;
            };
            if field.observed_psets.len() <= seed_material {
                field.observed_psets.resize(seed_material + 1, None);
            }
            let entry_pset = field.observed_psets[seed_material].get_or_insert(ObservedMaterialPset {
                albedo: material.albedo,
                roughness: material.roughness,
                metallic: appearance.metallic,
                emission: appearance.emission,
                coverage: appearance.coverage,
                confidence: appearance.confidence,
                spatial: Some(appearance.spatial_form),
                order: appearance.order,
            });
            entry_pset.albedo = material.albedo;
            entry_pset.roughness = material.roughness;
            entry_pset.metallic = appearance.metallic;
            entry_pset.emission = appearance.emission;
            entry_pset.coverage = appearance.coverage;
            entry_pset.confidence = appearance.confidence;
            entry_pset.spatial = Some(appearance.spatial_form);
            entry_pset.order = appearance.order;
            mapped = true;
            applied += 1;
        }
    }
    if !mapped {
        // Fallback for bundles without the structured material map: align by
        // material index up to the world's material count.
        for (index, material) in world.materials.iter().enumerate() {
            let Some(appearance) = material.appearance.as_ref() else {
                continue;
            };
            if field.observed_psets.len() <= index {
                field.observed_psets.resize(index + 1, None);
            }
            let entry_pset = field.observed_psets[index].get_or_insert(ObservedMaterialPset {
                albedo: material.albedo,
                roughness: material.roughness,
                metallic: appearance.metallic,
                emission: appearance.emission,
                coverage: appearance.coverage,
                confidence: appearance.confidence,
                spatial: Some(appearance.spatial_form),
                order: appearance.order,
            });
            entry_pset.albedo = material.albedo;
            entry_pset.roughness = material.roughness;
            entry_pset.metallic = appearance.metallic;
            entry_pset.emission = appearance.emission;
            entry_pset.coverage = appearance.coverage;
            entry_pset.confidence = appearance.confidence;
            entry_pset.spatial = Some(appearance.spatial_form);
            entry_pset.order = appearance.order;
            applied += 1;
        }
        if world.materials.is_empty() {
            return Err("appearance overlay world has no materials".into());
        }
    }
    Ok(applied)
}

pub(crate) fn encode_video(dir: &Path, video: &Path, fps: f32) -> Result<(), String> {
    if let Some(parent) = video.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-framerate",
            &fps.to_string(),
            "-i",
            &format!("{}/frame_%04d.png", dir.display()),
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=44100:cl=stereo",
            "-c:v",
            "av1_nvenc",
            // Quality is a delivery constant: CQ 22 keeps brick joints and
            // mortar from turning into crawling blocks. NVENC p6 measured
            // equal/better SSIM than SVT-AV1 preset 6 CRF 22 on fresh engine
            // frames while encoding ~2.4x faster on the RTX 4090.
            "-preset",
            "p6",
            "-rc",
            "vbr",
            "-cq",
            "22",
            "-b:v",
            "0",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            video.to_str().ok_or("record-video: non-UTF8 path")?,
        ])
        .status()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    if !status.success() {
        return Err(format!("ffmpeg failed with {status}"));
    }
    Ok(())
}

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    // The room renderer's content-addressed pipeline cache needs this; without
    // it every pipeline is recompiled in every process.
    let features = if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        wgpu::Features::PIPELINE_CACHE
    } else {
        wgpu::Features::empty()
    };
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("dzog-play"),
        required_features: features,
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

/// Fast 3-point studio turntable rendering Front, 3/4, Side, and Close-Up Bust
/// views of sculpted `FormGenome` archetypes through `RoomRenderer::new_sparse`.
pub fn render_sculpt_studio(out_path: &Path) -> Result<(), String> {
    use crate::sculpt::{FormGenome, SculptedBody};
    use rheo_dzog_render::level::observe_scene;
    use std::time::Instant;

    const TILE: u32 = 384;
    let mut options = RoomOptions::default();
    options.fxaa = true;
    let authored = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.0, 2.6],
            yaw: std::f32::consts::PI,
            pitch: 0.0,
            fov_deg: 46.0,
        },
        room_min: [-3.5, 0.0, -3.5],
        room_max: [3.5, 3.6, 4.5],
        lights: vec![
            RoomLight {
                position: [1.9, 2.7, 2.3],
                color: [1.0, 0.93, 0.82],
                intensity: 24.0,
                radius: 0.65,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: true,
                caustics: false,
                room: 0,
            },
            RoomLight {
                position: [-2.0, 2.4, -1.8],
                color: [0.55, 0.74, 1.0],
                intensity: 22.0,
                radius: 0.5,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: false,
                caustics: false,
                room: 0,
            },
            RoomLight {
                position: [-1.8, 1.3, 2.2],
                color: [0.85, 0.88, 0.96],
                intensity: 8.5,
                radius: 0.7,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: false,
                caustics: false,
                room: 0,
            },
        ],
        panels: Vec::new(),
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options,
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    let (mut scene, mut frame) = observe_scene(&authored, 4.0, 16, GI_DIMS)?;
    let (device, queue) = headless_device()?;
    let studio_config = crate::config::env_render();
    let gi_period: u32 = studio_config.gi_period.unwrap_or(1);
    let (gi_dims, optics_dims, scatter_dims, local_dims) =
        crate::scene_runtime::render_dims_for(&studio_config);
    let mut renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        gi_dims,
        optics_dims,
        scatter_dims,
        local_dims,
    )?;
    renderer.set_gi_period(gi_period);
    // Diagnostic: `RHEO_OPT_shadow_field=0` drops the coarse shadow stratum so
    // its contribution can be ablated against the exact rays.
    if studio_config.shadow_field == Some(false) {
        renderer.set_shadow_field(false);
    }

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("studio target"),
        size: wgpu::Extent3d {
            width: TILE,
            height: TILE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let row_bytes = TILE * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = row_bytes.div_ceil(align) * align;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("studio readback"),
        size: u64::from(padded * TILE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let look_at = |pos: [f32; 3], tgt: [f32; 3], fov_deg: f32| -> RoomCamera {
        let dx = tgt[0] - pos[0];
        let dy = tgt[1] - pos[1];
        let dz = tgt[2] - pos[2];
        let horiz = (dx * dx + dz * dz).sqrt().max(1.0e-6);
        RoomCamera {
            position: pos,
            yaw: dx.atan2(dz),
            pitch: dy.atan2(horiz),
            fov_deg,
        }
    };

    let archetypes = [
        ("soldier", FormGenome::soldier_seed()),
        ("brute", FormGenome::brute_seed()),
        ("demon", FormGenome::demon_seed()),
    ];
    let cols = 4u32;
    let rows = archetypes.len() as u32;
    let sheet_w = TILE * cols;
    let sheet_h = TILE * rows;
    let mut sheet = vec![16u8; (sheet_w * sheet_h * 4) as usize];
    let mut generation = 1u64;

    for (row, (name, genome)) in archetypes.iter().enumerate() {
        let t0 = Instant::now();
        let body = SculptedBody::from_genome(*genome);
        let extract_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = Instant::now();
        let (tris, bmin, bmax) =
            body.skin_to_triangles([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
        let skin_ms = t1.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{name}: {} verts, {} tris, extract {extract_ms:.1} ms, skin {skin_ms:.2} ms, height {:.2} m",
            body.vertex_count(),
            body.triangle_count(),
            bmax[1] - bmin[1]
        );
        frame.field.set_dynamic_mesh(tris, bmin, bmax, generation)?;
        generation += 1;

        let h = body.anchors.h;
        let head_y = body.anchors.head_c[1];
        let views = [
            look_at([0.0, h * 0.54, 2.45], [0.0, h * 0.52, 0.0], 45.0),
            look_at([1.65, h * 0.58, 1.85], [0.0, h * 0.54, 0.0], 45.0),
            look_at([2.40, h * 0.54, 0.10], [0.0, h * 0.52, 0.0], 45.0),
            look_at(
                [0.24, head_y - 0.01, 0.86],
                [0.0, head_y - 0.06, 0.05],
                40.0,
            ),
        ];

        for (col, cam) in views.iter().enumerate() {
            scene.camera = *cam;
            renderer.update_with_frame(&queue, &scene, &frame.field)?;
            renderer.render(&device, &queue, &view, TILE, TILE, &scene)?;
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &target,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(TILE),
                    },
                },
                wgpu::Extent3d {
                    width: TILE,
                    height: TILE,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit(Some(encoder.finish()));
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|e| format!("GPU poll: {e}"))?;
            {
                let mapped = slice.get_mapped_range().map_err(|e| format!("map: {e}"))?;
                for y in 0..TILE as usize {
                    let dst_y = row * TILE as usize + y;
                    let dst_x = col * TILE as usize;
                    let dst_off = (dst_y * sheet_w as usize + dst_x) * 4;
                    let src_off = y * padded as usize;
                    sheet[dst_off..dst_off + row_bytes as usize]
                        .copy_from_slice(&mapped[src_off..src_off + row_bytes as usize]);
                }
            }
            readback.unmap();
        }
    }

    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
    }
    image::save_buffer(out_path, &sheet, sheet_w, sheet_h, image::ColorType::Rgba8)
        .map_err(|e| format!("save: {e}"))?;
    println!("saved {} ({sheet_w}x{sheet_h})", out_path.display());
    Ok(())
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    #[test]
    fn palette_quantisation_is_deterministic_and_nearest() {
        let palette = [[0u8, 0, 0], [255, 255, 255]];
        let mut a = vec![10u8, 20, 30, 255, 240, 230, 220, 255];
        let mut b = a.clone();
        quantize_rgba(&mut a, 2, 1, &palette, 1.0);
        quantize_rgba(&mut b, 2, 1, &palette, 1.0);
        assert_eq!(a, b);
        assert_eq!(&a[0..3], &[0, 0, 0]);
        assert_eq!(&a[4..7], &[255, 255, 255]);
        assert_eq!(a[3], 255);
        assert_eq!(a[7], 255);
    }
}

/// The one support loader, shared by the headless walk and the window player.
pub fn build_support_for_bundle(
    bundle: &Path,
    cell: f32,
) -> Option<(crate::nav::FieldSupport, f32)> {
    let runtime = crate::scene_runtime::load_support_for_bundle(bundle, cell)?;
    Some((runtime.support, runtime.eye))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_field_fuses_the_support_and_carries_the_nearest_radiance() {
        let view = ObservedView {
            name: "synthetic".into(),
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 90.0,
            roll: 0.0,
            width: 64,
            height: 36,
            rgba: [120u8, 40, 200, 255].repeat(64 * 36),
            depth_width: 64,
            depth_height: 36,
            depth: vec![4.0; 64 * 36],
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        };
        let camera = rheo_dzog_render::room::RoomCamera {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 90.0,
        };
        let (surfels, cell) = build_surfels(std::slice::from_ref(&view));
        let mut target = vec![0u8; 64 * 36 * 4];
        let mut zbuf = vec![f32::INFINITY; 64 * 36];
        fuse_light_field(
            &mut target,
            64,
            36,
            &camera,
            std::slice::from_ref(&view),
            &surfels,
            cell,
            &mut zbuf,
            false,
        );
        let centre = 18 * 64 + 32;
        assert!((zbuf[centre] - 4.0).abs() < 0.1, "depth {}", zbuf[centre]);
        assert_eq!(&target[centre * 4..centre * 4 + 3], &[120, 40, 200]);
    }

    fn relation_graph(roof: f32, wall: f32, ground: bool) -> Vec<u8> {
        let node = |id: usize, normal: [f32; 3], offset: f32, class: &str, side: f32| {
            serde_json::json!({
                "id": id,
                "normal": normal,
                "offset": offset,
                "support": 500,
                "residual": 0.01,
                "class": class,
                "camera_side": side,
                "confidence": 0.9,
                "provenance": "inferred"
            })
        };
        let mut nodes = vec![
            node(0, [0.0, 1.0, 0.0], 0.0, "horizontal", 1.6),
            node(1, [0.0, 1.0, 0.0], -roof, "horizontal", 1.6 - roof),
            node(2, [1.0, 0.0, 0.0], wall, "vertical", wall),
            node(3, [-1.0, 0.0, 0.0], wall, "vertical", wall),
            node(4, [0.0, 0.0, 1.0], wall, "vertical", wall),
            node(5, [0.0, 0.0, -1.0], wall, "vertical", wall),
        ];
        if !ground {
            nodes.remove(0);
        }
        serde_json::to_vec(&serde_json::json!({
            "gravity": [0.0, 1.0, 0.0],
            "ground": if ground { serde_json::Value::from(0) } else { serde_json::Value::Null },
            "nodes": nodes,
            "relations": []
        }))
        .unwrap()
    }

    #[test]
    fn relation_graph_builds_a_room_and_follows_its_planes() {
        let poses = br#"[{"center":[0.0,1.6,0.0]}]"#;
        let scene = scene_from_relations(&relation_graph(4.0, 5.0, true), Some(poses)).unwrap();
        assert!(
            (scene.room_max[1] - 4.0).abs() < 0.1,
            "{:?}",
            scene.room_min
        );
        assert!(
            (scene.room_min[0] + 5.0).abs() < 0.3,
            "{:?}",
            scene.room_min
        );
        assert!(
            (scene.room_max[0] - 5.0).abs() < 0.3,
            "{:?}",
            scene.room_max
        );

        // Structure-preserving control: same topology, taller/wider planes.
        let scene = scene_from_relations(&relation_graph(6.0, 8.0, true), Some(poses)).unwrap();
        assert!(
            (scene.room_max[1] - 6.0).abs() < 0.1,
            "{:?}",
            scene.room_max
        );
        assert!(
            (scene.room_min[0] + 8.0).abs() < 0.3,
            "{:?}",
            scene.room_min
        );
        assert!(
            (scene.room_max[2] - 8.0).abs() < 0.3,
            "{:?}",
            scene.room_max
        );
    }

    #[test]
    fn a_relation_graph_without_ground_is_rejected() {
        assert!(scene_from_relations(&relation_graph(4.0, 5.0, false), None).is_err());
    }

    #[test]
    fn a_scene_floor_datum_shifts_every_scene_projection() {
        // The observed field measured the floor lower than the authored seed;
        // one datum moves the room, camera and panels, not the observed field.
        let json = serde_json::json!({
            "room": {"min": [-2.0, -2.0, -2.0], "max": [2.0, 2.0, 2.0]},
            "camera": {"position": [0.0, 0.5, 0.0], "yaw": 0.0, "pitch": 0.0, "fov_deg": 60.0},
            "floor": -3.0,
            "panels": [
                {"min": [-2.0, -2.0, -2.0], "max": [2.0, -1.9, 2.0]}
            ]
        });
        let scene = parse_scene(&serde_json::to_vec(&json).unwrap()).expect("scene");
        assert!((scene.room_min[1] + 3.0).abs() < 1.0e-5, "{:?}", scene.room_min);
        assert!((scene.camera.position[1] + 0.5).abs() < 1.0e-5);
        assert!((scene.panels[0].min[1] + 3.0).abs() < 1.0e-5);

        // Without a datum the seed is unchanged.
        let mut plain = json.clone();
        plain.as_object_mut().unwrap().remove("floor");
        let scene = parse_scene(&serde_json::to_vec(&plain).unwrap()).expect("scene");
        assert!((scene.room_min[1] + 2.0).abs() < 1.0e-5);
        assert!((scene.camera.position[1] - 0.5).abs() < 1.0e-5);
    }

    #[test]
    fn coplanar_panels_are_layered_out_of_the_same_depth_plane() {
        // Two parallel slabs at exactly the same depth, one covering the other.
        let json = serde_json::json!({
            "room": {"min": [-4.0, 0.0, -4.0], "max": [4.0, 3.0, 4.0]},
            "camera": {"position": [0.0, 1.6, 3.0], "yaw": 3.1415927, "fov_deg": 70.0},
            "panels": [
                {"min": [-2.0, 0.0, -2.0], "max": [2.0, 0.04, 2.0], "albedo": [0.5, 0.5, 0.5]},
                {"min": [-1.0, 0.0, -1.0], "max": [1.0, 0.04, 1.0], "albedo": [0.2, 0.6, 0.9]},
                // Control: a third slab far away in depth must not move.
                {"min": [-1.0, 1.0, -1.0], "max": [1.0, 1.04, 1.0], "albedo": [0.9, 0.2, 0.2]}
            ]
        });
        let scene = parse_scene(&serde_json::to_vec(&json).unwrap()).expect("scene");
        assert_eq!(scene.panels.len(), 3);
        // The thinner (or later, equal-thickness) detail panel leaves the base plane.
        let a = &scene.panels[0];
        let b = &scene.panels[1];
        let gap = (b.min[1] - a.max[1]).abs().max((a.min[1] - b.max[1]).abs());
        assert!(
            gap >= LAYER_QUANTUM * 0.5,
            "coplanar pair must be separated: gap {gap:.4}"
        );
        // The distant control keeps its authored depth.
        assert!((scene.panels[2].min[1] - 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn scene_section_builds_a_room_and_rejects_missing_camera() {
        let json = br#"{
            "room": {"min":[-6,0,-6], "max":[6,3,6]},
            "camera": {"position":[0,1.6,4], "yaw":3.14, "fov_deg":60},
            "lights": [{"position":[0,2.8,0], "intensity":25, "radius":0.2}],
            "panels": [{"min":[-6,0,-6], "max":[6,0.05,6], "albedo":[0.5,0.45,0.4], "emission":2.0}]
        }"#;
        let scene = parse_scene(json).unwrap();
        assert_eq!(scene.panels.len(), 1);
        assert!((scene.panels[0].material.emission - 2.0).abs() < 1.0e-6);
        assert_eq!(scene.lights.len(), 1);
        assert!(parse_scene(b"{}").is_err());
    }

    #[test]
    fn a_door_leaf_is_a_slab_of_the_world_not_a_row_of_capsules() {
        // A leaf drawn as nine capsules merges into a rounded lozenge at any
        // distance -- a red pill, not a door. The leaf is placed as a panel in its
        // aperture by the frame loop (`door_leaves`), so the interaction adds no
        // geometry of its own.
        let mut door = Interactable {
            position: [0.0, 0.0, 2.0],
            radius: 1.5,
            action: ActionKind::Door,
            state: 2,
            span: 2.2,
        };
        let cyan = [0.05, 0.55, 0.65];
        assert!(door.capsules(cyan, DoorMotion::Slide).is_empty());
        door.apply();
        assert_eq!(door.state, 1, "a locked leaf unlocks to one, it does not count up");
        assert!(door.capsules(cyan, DoorMotion::Lift).is_empty());
    }

    #[test]
    fn a_terrace_lift_cuts_the_rise_into_lawful_treads() {
        let json = br#"{
            "room": {"min": [0.0, 0.0, 0.0], "max": [10.0, 4.0, 10.0]},
            "camera": {"position": [5.0, 2.0, 9.0]},
            "options": {"gi_albedo": 0.45, "volumetric": true},
            "capsules": [{"a": [1.0, 0.1, 1.0], "b": [1.0, 0.9, 1.0],
                          "radius": 0.3, "color": [0.2, 0.5, 0.1]}],
            "terraces": [{
                "start": [5.0, 8.0], "end": [5.0, 2.0], "width": 2.0,
                "from": 0.0, "to": 1.2, "albedo": [0.2, 0.18, 0.15]
            }]
        }"#;
        let scene = parse_scene(json).unwrap();
        assert!((scene.options.gi_albedo - 0.45).abs() < 1.0e-6);
        assert_eq!(scene.capsules.len(), 1);
        assert_eq!(scene.panels.len(), 4, "1.2 m takes four 0.3 m treads");
        let mut last = 0.0;
        for panel in &scene.panels {
            let rise = panel.max[1] - last;
            assert!(
                rise > 0.0 && rise <= crate::nav::STEP_HEIGHT + 1.0e-5,
                "unlawful rise {rise}"
            );
            last = panel.max[1];
        }
        assert!((last - 1.2).abs() < 1.0e-5);
        let mut spans: Vec<(f32, f32)> = scene
            .panels
            .iter()
            .map(|panel| (panel.min[2], panel.max[2]))
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in spans.windows(2) {
            assert!((pair[0].1 - pair[1].0).abs() < 1.0e-5, "gap {pair:?}");
        }
    }

    #[test]
    fn mission_anchors_are_data_and_optional() {
        let anchors =
            parse_mission(br#"{"mission":{"enemy":[-2.8,0.12,2.5],"exit":[-0.5,0.42,-4.1]}}"#)
                .unwrap();
        assert_eq!(anchors.enemy, Some([-2.8, 0.12, 2.5]));
        assert_eq!(anchors.exit, Some([-0.5, 0.42, -4.1]));
        assert!(!anchors.hold);
        let held = parse_mission(
            br#"{"mission":{"enemy":[-4.2,0.12,3.0],"hold":true,
                "look":{"at":[-5.1,1.6,3.0],"radius":3.0,"weight":0.8}}}"#,
        )
        .unwrap();
        assert!(held.hold);
        assert_eq!(held.look_at, Some([-5.1, 1.6, 3.0]));
        assert!((held.look_radius - 3.0).abs() < 1.0e-6);
        assert!((held.look_weight - 0.8).abs() < 1.0e-6);
        assert_eq!(parse_mission(b"{}").unwrap(), MissionAnchors::default());
        assert!(parse_mission(br#"{"mission":{"enemy":[1,2]}}"#).is_err());
    }

    #[test]
    fn panel_forms_are_data_not_a_second_material() {
        let json = br#"{
            "room": {"min":[-6,0,-6], "max":[6,3,6]},
            "camera": {"position":[0,1.6,4], "yaw":3.14, "fov_deg":60},
            "lights": [],
            "panels": [{
                "min":[-6,0,-6], "max":[-5.95,3,6],
                "albedo":[0.24,0.27,0.24], "pattern":3, "form":5, "form_scale":0.18,
                "form_depth":0.35, "form_anisotropy":0.45,
                "accent":[0.30,0.20,0.14], "metallic":0.30, "roughness":0.62
            }]
        }"#;
        let scene = parse_scene(json).unwrap();
        let material = scene.panels[0].material;
        assert_eq!(material.pattern, 3);
        assert_eq!(material.form.kind, 5);
        assert!((material.form.scale - 0.18).abs() < 1.0e-6);
        assert!((material.form.anisotropy - 0.45).abs() < 1.0e-6);
        assert_eq!(material.accent, [0.30, 0.20, 0.14]);
        assert!((material.metallic - 0.30).abs() < 1.0e-6);
        assert!((material.roughness - 0.62).abs() < 1.0e-6);
    }
}

#[cfg(test)]
mod sector_tests {
    use super::*;
    use rheo_dzog_render::room::{Panel, PanelKind};

    fn floor_panel(a: [f32; 3], b: [f32; 3]) -> Panel {
        Panel::new(a, b, PanelKind::Plain, [0.4; 3], [0.4; 3], 0.0)
    }

    #[test]
    fn low_steps_do_not_block_and_walls_do() {
        let step = floor_panel([-0.5, -0.2, -0.5], [0.5, 0.1, 0.5]);
        let wall = floor_panel([1.0, -0.2, -0.5], [2.0, 2.0, 0.5]);
        let panels = [step, wall];
        let mut position = [0.0, -0.16, 0.0];
        resolve_panels(&mut position, 0.3, -0.16, &panels);
        assert!((position[0]).abs() < 1.0e-6 && (position[2]).abs() < 1.0e-6);
        let mut blocked = [1.4, -0.16, 0.0];
        resolve_panels(&mut blocked, 0.3, -0.16, &panels);
        assert!((blocked[0] - 0.7).abs() < 1.0e-6, "{blocked:?}");
    }

    #[test]
    fn a_ceiling_is_not_a_floor() {
        let panels = [
            floor_panel([-1.0, 0.0, -1.0], [1.0, 0.05, 1.0]),
            floor_panel([-1.0, 2.95, -1.0], [1.0, 3.0, 1.0]),
        ];
        assert!((floor_at(0.0, 0.0, 0.0, &panels) - 0.05).abs() < 1.0e-6);
    }

    #[test]
    fn step_floor_honours_the_step_height() {
        let panels = [
            floor_panel([-1.0, 0.0, -1.0], [1.0, 0.04, 1.0]),
            floor_panel([-0.5, 0.58, -0.5], [0.5, 0.60, 0.5]),
        ];
        assert!((floor_at(0.0, 0.0, 0.0, &panels) - 0.6).abs() < 1.0e-6);
        assert!((step_floor(0.0, 0.0, 0.0, 0.0, &panels) - 0.04).abs() < 1.0e-6);
        assert!((step_floor(0.0, 0.4, 0.0, 0.0, &panels) - 0.6).abs() < 1.0e-6);
        assert!((step_floor(0.0, 0.6, 2.0, 0.0, &panels) - 0.0).abs() < 1.0e-6);
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;
    use rheo_dzog_render::room::{Panel, PanelKind};

    #[test]
    fn a_vertical_panel_pushes_the_actor_out() {
        let panel = Panel::new(
            [-0.05, 0.0, -5.0],
            [0.05, 3.0, 5.0],
            PanelKind::Plain,
            [0.3; 3],
            [0.3; 3],
            0.0,
        );
        let mut position = [0.2, 0.0, 0.0];
        resolve_panels(&mut position, 0.35, 0.0, &[panel]);
        assert!((position[0] - 0.4).abs() < 1.0e-5, "{position:?}");
    }
}

#[cfg(test)]
mod gait_tests {
    use super::*;

    #[test]
    fn gait_phase_is_distance_driven_and_speed_scaled() {
        let mut actor = SessionActor {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            radius: 0.3,
            distance: 0.0,
            speed: 2.0,
        };
        assert_eq!(actor.gait_phase(), 0.0);
        actor.distance = 0.7;
        assert!((actor.gait_phase() - std::f32::consts::PI).abs() < 1.0e-4);
        let (bob, sway) = actor.gait_offsets();
        assert!(bob.abs() < 1.0e-5, "{bob}");
        assert!(sway.abs() > 0.0, "{sway}");
        actor.speed = 0.0;
        assert_eq!(actor.gait_offsets(), (0.0, 0.0));
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;

    #[test]
    fn analog_axis_has_a_deadzone_and_reaches_the_ends() {
        assert_eq!(analog_axis(0.0, 0.15), 0.0);
        assert_eq!(analog_axis(0.1, 0.15), 0.0);
        assert!((analog_axis(1.0, 0.15) - 1.0).abs() < 1.0e-6);
        assert!((analog_axis(-1.0, 0.15) + 1.0).abs() < 1.0e-6);
        assert!(analog_axis(0.5, 0.15) > 0.0);
    }

    #[test]
    fn continuous_control_moves_half_as_far_as_full_throttle() {
        let full = control_delta(
            0.0,
            Control {
                forward: 1.0,
                strafe: 0.0,
                turn: 0.0,
            },
            2.0,
            0.5,
        );
        let half = control_delta(
            0.0,
            Control {
                forward: 0.5,
                strafe: 0.0,
                turn: 0.0,
            },
            2.0,
            0.5,
        );
        assert!((full[2] - 1.0).abs() < 1.0e-6, "{full:?}");
        assert!((half[2] - 0.5).abs() < 1.0e-6, "{half:?}");
        let side = control_delta(
            0.0,
            Control {
                forward: 0.0,
                strafe: 1.0,
                turn: 0.0,
            },
            2.0,
            0.5,
        );
        assert!(side[0].abs() > 0.99, "{side:?}");
        assert!(side[2].abs() < 1.0e-6, "{side:?}");
    }
}

#[cfg(test)]
mod weapon_tests {
    use super::*;

    #[test]
    fn weapon_extends_and_flashes_with_the_attack_phase() {
        let actor = SessionActor {
            position: [0.0, 0.0, 0.0],
            yaw: std::f32::consts::PI,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let specs = default_weapons();
        let rest = weapon_capsules_for(&actor, 0.0, &specs[0]);
        let strike = weapon_capsules_for(&actor, 1.0, &specs[0]);
        // The weapon's body is its parts: a field body with a barrel, not a
        // single stick. The strike adds exactly one capsule, the muzzle flash.
        assert_eq!(rest.len(), specs[0].parts.len());
        assert_eq!(strike.len(), rest.len() + 1);
        assert!(
            strike.last().unwrap().material.emission > 0.0,
            "the strike flashes"
        );
        let span = |capsules: &[Capsule]| {
            capsules
                .iter()
                .map(|c| {
                    ((c.b[0] - c.a[0]).powi(2)
                        + (c.b[1] - c.a[1]).powi(2)
                        + (c.b[2] - c.a[2]).powi(2))
                    .sqrt()
                    + c.radius
                })
                .fold(0.0f32, f32::max)
        };
        assert!(span(&rest) > 0.2, "the weapon has a body: {rest:?}");
    }

    #[test]
    fn weapon_parts_shape_the_viewmodel_from_data() {
        let spec: WeaponSpec = serde_json::from_str(
            r#"{
                "label": "SHOTGUN", "receiver": 0.18, "barrel": 0.3,
                "muzzle": 0.07, "body": [0.2,0.2,0.2], "accent": [0.9,0.5,0.1],
                "cooldown": 32, "damage": 1, "speed": 9.0, "pellets": 5,
                "spread": 0.08,
                "parts": [
                    {"offset":[0,0,0],"extent":[0,0,0.3],"radius":0.05,
                     "color":[0.2,0.21,0.23]},
                    {"offset":[0,-0.05,0.3],"extent":[0,0,0.16],"radius":0.04,
                     "color":[0.3,0.18,0.09]}
                ]
            }"#,
        )
        .unwrap();
        let actor = SessionActor {
            position: [0.0, 0.0, 0.0],
            yaw: std::f32::consts::PI,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let rest = viewmodel_capsules_for(&actor, 0.0, &spec);
        assert_eq!(rest.len(), 2);
        let reach = (rest[1].b[2] - rest[0].a[2]).abs();
        assert!((reach - 0.46).abs() < 1.0e-4, "{reach}");
        let strike = viewmodel_capsules_for(&actor, 1.0, &spec);
        assert_eq!(strike.len(), 3, "the muzzle flash is one more capsule");
        // Recoil pulls the hand back toward the observer.
        assert!(
            rest[0].a[2] < strike[0].a[2],
            "{:?}",
            (rest[0].a, strike[0].a)
        );
    }

    #[test]
    fn a_bolt_carries_a_local_light_of_its_own_colour() {
        let player = projectile_light(&Projectile::new([1.0, 1.0, 1.0], [0.0; 3]));
        let hostile = projectile_light(&Projectile::hostile([1.0, 1.0, 1.0], [0.0; 3]));
        assert!((player.intensity - 0.6).abs() < 1.0e-6);
        assert!((player.radius - 2.0).abs() < 1.0e-6);
        assert!(player.color[1] > player.color[2] * 2.0);
        assert!(hostile.color[0] > hostile.color[1] * 2.0);
        assert!(!player.shadows);
    }

    #[test]
    fn style_json_drives_the_arsenal_and_creature() {
        let json: StyleJson = serde_json::from_str(
            r#"{
                "weapons": [{
                    "label": "LANCE", "receiver": 0.24, "barrel": 0.48,
                    "muzzle": 0.03, "body": [0.12,0.16,0.28],
                    "accent": [0.2,0.55,1.0], "cooldown": 8, "damage": 1,
                    "speed": 14.0, "pellets": 1, "spread": 0.0
                }],
                "creature": {
                    "skin": [0.25,0.45,0.30], "dark": [0.08,0.16,0.10],
                    "bone": [0.7,0.85,0.7], "eye": [0.3,1.0,0.4],
                    "eye_emission": 4.0, "scale": 0.8
                }
            }"#,
        )
        .unwrap();
        assert_eq!(json.weapons[0].label, "LANCE");
        assert!((json.weapons[0].view_side - 0.25).abs() < 1.0e-6);
        assert!((json.weapons[0].view_height - 1.2).abs() < 1.0e-6);
        assert!((json.weapons[0].cooldown as i32 - 8).abs() == 0);
        let creature = json.creature.unwrap();
        assert!((creature.scale - 0.8).abs() < 1.0e-6);
        assert_eq!(creature.skin, [0.25, 0.45, 0.30]);
        assert_eq!(json.player_health, None);
    }

    #[test]
    fn weapon_family_changes_barrel_and_cadence() {
        let specs = default_weapons();
        let pulse = &specs[0];
        let scatter = &specs[1];
        assert!(scatter.cooldown > pulse.cooldown);
        assert!(scatter.pellets > pulse.pellets);
        assert!(scatter.muzzle > pulse.muzzle);
        let actor = SessionActor {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let pulse_view = viewmodel_capsules_for(&actor, 1.0, pulse);
        let scatter_view = viewmodel_capsules_for(&actor, 1.0, scatter);
        assert!(scatter_view[3].radius > pulse_view[3].radius);
    }
}

#[cfg(test)]
mod enemy_tests {
    use super::*;

    #[test]
    fn enemy_seek_uses_the_one_clock() {
        let target: [f32; 3] = [3.0, 0.0, 0.0];
        let mut enemy: [f32; 3] = [0.0, 0.0, 0.0];
        let dt = 1.0 / 30.0;
        for _ in 0..15 {
            let dx = target[0] - enemy[0];
            let dz = target[2] - enemy[2];
            let distance = (dx * dx + dz * dz).sqrt();
            let speed = 1.2 * dt;
            enemy[0] += dx / distance * speed;
            enemy[2] += dz / distance * speed;
        }
        assert!((enemy[0] - 0.6).abs() < 1.0e-4, "{enemy:?}");
        assert!(enemy[2].abs() < 1.0e-4, "{enemy:?}");
    }

    #[test]
    fn monster_body_has_a_silhouette_and_emissive_eyes() {
        let body = enemy_body(
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &CreatureSpec::default(),
        );
        assert!(body.len() >= 10);
        assert!(body.iter().any(|capsule| capsule.material.emission > 1.0));
        assert!(body.iter().any(|capsule| capsule.radius >= 0.19));
    }

    #[test]
    fn death_collapses_the_body_and_dims_the_eyes() {
        let alive = enemy_body(
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &CreatureSpec::default(),
        );
        let dead = enemy_body(
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            &CreatureSpec::default(),
        );
        let alive_top = alive
            .iter()
            .flat_map(|capsule| [capsule.a[1], capsule.b[1]])
            .fold(0.0f32, f32::max);
        let dead_top = dead
            .iter()
            .flat_map(|capsule| [capsule.a[1], capsule.b[1]])
            .fold(0.0f32, f32::max);
        assert!(dead_top < alive_top * 0.5, "{alive_top} {dead_top}");
        assert!(dead.iter().all(|capsule| capsule.material.emission < 0.1));
    }

    #[test]
    fn pain_flashes_the_body_and_eyes() {
        let calm = enemy_body(
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            &CreatureSpec::default(),
        );
        let hurt = enemy_body(
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            &CreatureSpec::default(),
        );
        let eye = |body: &[Capsule]| {
            body.iter()
                .filter(|capsule| capsule.material.emission > 0.0)
                .map(|capsule| capsule.material.emission)
                .fold(0.0f32, f32::max)
        };
        assert!(eye(&hurt) > eye(&calm) + 1.0);
        assert!(hurt.iter().any(|capsule| capsule.material.albedo[0] > 0.8));
    }
}

#[cfg(test)]
mod projectile_tests {
    use super::*;

    #[test]
    fn bolt_advances_and_hits() {
        let mut bolt = Projectile::new([0.0, 1.0, 0.0], [8.0, 0.0, 0.0]);
        for _ in 0..15 {
            bolt.advance(1.0 / 30.0);
        }
        assert!(
            (bolt.position[0] - 4.0).abs() < 1.0e-4,
            "{:?}",
            bolt.position
        );
        assert!(bolt.hits([4.0, 1.0, 0.0], 0.35));
        assert!(!bolt.hits([4.0, 2.0, 0.0], 0.35));
        assert!(bolt.life > 1.0);
        let hostile = Projectile::hostile([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(hostile.hostile);
        assert!(!bolt.hostile);
    }
}

#[cfg(test)]
mod reach_tests {
    use super::*;

    #[test]
    fn reach_is_a_body_column_not_a_footprint() {
        let object = Interactable {
            position: [0.0, 2.4, 0.0],
            radius: 2.0,
            action: ActionKind::Exit,
            state: 0,
            span: 0.0,
        };
        let mut actor = SessionActor {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        assert!(!object.near(&actor), "above the head");
        actor.position[1] = 1.2;
        assert!(object.near(&actor));
        actor.position[1] = 3.2;
        assert!(!object.near(&actor), "more than a step below the feet");
    }
}

#[cfg(test)]
mod door_tests {
    use super::*;

    #[test]
    fn locked_door_requires_the_key() {
        let mut door = Interactable {
            position: [0.0, 0.0, -1.0],
            radius: 1.5,
            action: ActionKind::Door,
            state: 2,
            span: 5.0,
        };
        assert!(!door.try_apply(false));
        assert_eq!(door.state, 2);
        assert!(door.try_apply(true));
        assert_eq!(door.state, 1);
    }

    #[test]
    fn closed_door_blocks_and_open_door_passes() {
        let mut actor = SessionActor {
            position: [0.0, 0.0, -0.8],
            yaw: std::f32::consts::PI,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let mut door = Interactable {
            position: [0.0, 0.0, -1.0],
            radius: 1.5,
            action: ActionKind::Door,
            state: 0,
            span: 1.2,
        };
        door_block(&mut actor, &[door.clone()]);
        assert!(
            (actor.position[2] + 0.65).abs() < 1.0e-4,
            "{:?}",
            actor.position
        );
        door.state = 1;
        actor.position[2] = -0.8;
        door_block(&mut actor, &[door]);
        assert!(
            (actor.position[2] + 0.8).abs() < 1.0e-4,
            "{:?}",
            actor.position
        );
    }

    #[test]
    fn an_observed_actor_unfolds_and_stands_at_its_track() {
        // A 16x16 silhouette with a head-and-body mass. The mask is the only
        // observation; the body is inferred from it and placed on the track.
        let mut mask = vec![0.0f32; 16 * 16];
        for y in 4..14 {
            for x in 5..11 {
                mask[y * 16 + x] = 1.0;
            }
        }
        let scene_json = serde_json::json!({
            "room": {"min": [-3.0, 0.0, -3.0], "max": [3.0, 3.0, 3.0]},
            "camera": {"position": [0.0, 1.6, 2.0], "yaw": 3.14159, "pitch": 0.0, "fov_deg": 60.0},
            "actors": [{
                "id": 7,
                "kind": "creature",
                "motion_class": "translation",
                "provenance": "observed",
                "track": [{"t": 0.0, "x": 160.0, "y": 100.0}, {"t": 1.0, "x": 168.0, "y": 104.0}],
                "mask": mask
            }],
            "observed": {"frame_size": [320, 200]}
        });
        let scene = parse_scene(scene_json.to_string().as_bytes()).expect("scene");
        assert!(
            !scene.capsules.is_empty(),
            "the unfolded body is a capsule set"
        );
        // Feet on the floor and inside the room: a body stands at the track,
        // it does not float on the ray or leave the seed.
        for capsule in &scene.capsules {
            assert!(capsule.a[1] >= -1.0e-4 && capsule.b[1] <= 3.0 + 1.0e-3);
            assert!(capsule.a[0] >= -3.0 && capsule.a[0] <= 3.0);
        }
    }
}

/// Rotate the rendered image by the observer's roll about the principal point.
///
/// A pinhole camera roll is an image-plane rotation: the unrolled render is
/// sampled at R(+roll) of each output pixel, so the result is the rotated
/// camera's image without touching the 3-D basis or any shader uniform.
fn rotate_rgba(rgba: &mut [u8], width: usize, height: usize, angle: f32) {
    if width < 2 || height < 2 || rgba.len() < width * height * 4 || angle.abs() < 1.0e-6 {
        return;
    }
    let (sin, cos) = angle.sin_cos();
    // Pixel indices are the samples' centres, so a zero roll is the identity
    // and the rotation is about the principal point between the corner pixels.
    let cx = 0.5 * (width as f32 - 1.0);
    let cy = 0.5 * (height as f32 - 1.0);
    let source = rgba.to_vec();
    let sample = |x: f32, y: f32, channel: usize| -> f32 {
        let x = x.clamp(0.0, width as f32 - 1.001);
        let y = y.clamp(0.0, height as f32 - 1.001);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let at = |px: usize, py: usize| {
            source[(py * width + px) * 4 + channel] as f32
        };
        let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
        let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
        top * (1.0 - fy) + bottom * fy
    };
    for y in 0..height {
        for x in 0..width {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let sx = cx + cos * dx - sin * dy;
            let sy = cy + sin * dx + cos * dy;
            let index = (y * width + x) * 4;
            for channel in 0..3 {
                rgba[index + channel] = sample(sx, sy, channel).round().clamp(0.0, 255.0) as u8;
            }
            rgba[index + 3] = 255;
        }
    }
}


#[cfg(test)]
mod roll_tests {
    use super::rotate_rgba;

    /// A pinhole roll is an image rotation: a known corner must land where the
    /// rotation says, and the identity must be a no-op.
    #[test]
    fn a_quarter_roll_moves_a_corner_to_the_next_edge() {
        let (w, h) = (4usize, 4usize);
        let mut image = vec![0u8; w * h * 4];
        for pixel in image.chunks_exact_mut(4) {
            pixel[3] = 255;
        }
        // Mark the top-left pixel red.
        image[0] = 255;
        let original = image.clone();
        rotate_rgba(&mut image, w, h, 0.0);
        assert_eq!(image, original, "a zero roll is the identity");
        // +90 degrees of sampling rotates the content by -90: the top-left
        // corner moves to the bottom-left (pixel row 3, column 0 -> index 12).
        rotate_rgba(&mut image, w, h, std::f32::consts::FRAC_PI_2);
        let red = image
            .chunks_exact(4)
            .enumerate()
            .max_by_key(|(_, pixel)| pixel[0])
            .map(|(index, _)| index)
            .unwrap();
        // Tolerate the bilinear edge (the sample lands between pixels).
        assert!(red == 12 || red == 11 || red == 14 || red == 15, "red moved to {red}");
    }
}

#[cfg(test)]
mod overlay_tests {
    use super::{
        composite_observer_face, composite_overlay, observer_face_overlay_enabled, ObservedView,
        PlayOverlay,
    };

    #[test]
    fn observer_face_overlay_is_isolated_and_has_hide_show_parity() {
        let view = ObservedView {
            name: "observer".into(),
            position: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
            roll: 0.0,
            width: 2,
            height: 2,
            rgba: vec![
                10, 20, 30, 255, // world pixel
                200, 100, 50, 0, // observer-attached pixel
                40, 50, 60, 255, // world pixel
                70, 80, 90, 255, // world pixel
            ],
            depth_width: 0,
            depth_height: 0,
            depth: Vec::new(),
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        };
        let mut shown = vec![100u8, 100, 100, 255].repeat(4);
        let hidden = shown.clone();
        assert!(observer_face_overlay_enabled(false, None));
        assert!(!observer_face_overlay_enabled(true, None));
        assert!(!observer_face_overlay_enabled(false, Some(true)));
        composite_observer_face(&mut shown, 2, 2, &view);
        assert_eq!(&shown[0..4], &[100, 100, 100, 255], "world pixel preserved");
        assert_eq!(&shown[4..8], &[200, 100, 50, 255], "observer face composited");
        assert_eq!(&shown[8..12], &[100, 100, 100, 255]);
        assert_eq!(&shown[12..16], &[100, 100, 100, 255]);
        assert_eq!(hidden, vec![100u8, 100, 100, 255].repeat(4));
        assert_eq!(view.rgba[7], 0, "source observer appearance is read-only");
    }

    /// An opaque overlay pixel replaces the frame; a transparent one is a no-op.
    #[test]
    fn only_the_silhouette_composites() {
        let overlay = PlayOverlay {
            rect: [0.0, 0.0, 0.5, 0.5],
            width: 2,
            height: 2,
            // Top-left opaque red; the rest transparent.
            rgba: vec![
                255, 0, 0, 255, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0,
            ],
        };
        let mut frame = vec![0u8; 4 * 4 * 4];
        for pixel in frame.chunks_exact_mut(4) {
            pixel[3] = 255;
        }
        composite_overlay(&mut frame, 4, 4, &overlay);
        assert_eq!(&frame[0..4], &[255, 0, 0, 255], "the opaque pixel lands");
        assert_eq!(&frame[4..8], &[0, 0, 0, 255], "transparent leaves the frame");
    }
    #[test]
    fn field_material_map_parses_structured_metadata_and_legacy_fallback() {
        let meta = serde_json::json!({
            "schema": "rheo-field-materials/1",
            "material_tile_map": [0, 7, null, 300],
            "layout": {"tile_size": 128, "columns": 16, "rows": 16}
        });
        assert_eq!(
            super::parse_field_material_tiles(Some(&meta)),
            vec![Some(0), Some(7), None, None]
        );
        let legacy = serde_json::json!({"thresholds": [0.1, 0.2]});
        assert!(super::parse_field_material_tiles(Some(&legacy)).is_empty());
    }

    #[test]
    fn architecture_field_tiles_follow_material_map_for_observed_only() {
        use crate::play::{
            architecture_triangles_to_observed_with_fields, FieldTextureUpload,
        };
        use rheo_dzog::implicate::{ImplicateSeed, SeedBounds, SeedMaterial};
        use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
        use rheo_dzog::unfoldment::ArchTriangle;

        let bounds = SeedBounds::new([-1.0; 3], [1.0; 3]).expect("bounds");
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [0u8; 32]).expect("seed");
        let material = SeedMaterial {
            albedo: [0.5, 0.25, 0.125],
            roughness: 0.42,
            form: 3,
            weight: 1.0,
        };
        seed.push_material(material).expect("material");
        let make = |provenance| ArchTriangle {
            positions: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normal: [0.0, 0.0, 1.0],
            color: material.albedo,
            emission: 0.0,
            role: 10,
            material: 0,
            roughness: material.roughness,
            metallic: 0.0,
            form_scale: 0.0,
            form: rheo_dzog::unfoldment::material_form_descriptor(material.form),
            spatial: None,
            provenance,
        };
        let field = FieldTextureUpload {
            rgba: Vec::new(),
            width: 2048,
            height: 2048,
            thresholds: [0.2, 0.36],
            legacy: false,
            material_tiles: vec![Some(7)],
            observed_psets: Vec::new(),
        };
        let observed = make(ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            3,
        ));
        let inferred = make(ProvenanceRecord::template_grammar(0));
        let (tris, tiles) = architecture_triangles_to_observed_with_fields(
            &[observed, inferred],
            Some(&seed),
            Some(&field),
        )
        .expect("convert");
        assert_eq!(tris.len(), 4);
        assert_eq!(tiles, vec![7, 7, u32::MAX, u32::MAX]);
        let legacy = FieldTextureUpload {
            rgba: Vec::new(),
            width: 640,
            height: 128,
            thresholds: [0.1, 0.2],
            legacy: true,
            material_tiles: Vec::new(),
            observed_psets: Vec::new(),
        };
        let (_, legacy_tiles) = architecture_triangles_to_observed_with_fields(
            &[observed, inferred],
            Some(&seed),
            Some(&legacy),
        )
        .expect("legacy");
        assert_eq!(legacy_tiles[..2], [0, 0]);
        assert_eq!(legacy_tiles[2..], [u32::MAX, u32::MAX]);
    }

    #[test]
    fn field_material_pset_parses_measured_spatial_form() {
        let meta = serde_json::json!({
            "materials": [{
                "material": 2,
                "albedo": [0.2, 0.4, 0.6],
                "roughness": 0.7,
                "observed_pset": {
                    "coverage": 0.35,
                    "confidence": 0.8,
                    "metallic": 0.25,
                    "emission": 0.1,
                    "spatial_form": {
                        "band_energy": [0.1, 0.2, 0.3, 0.4],
                        "orientation_anisotropy": 0.5,
                        "edge_density": 0.15,
                        "contrast": 0.2,
                        "periodicity_scale": 0.3,
                        "component_size_mean": 0.4,
                        "relief": 0.25,
                        "roughness": 0.6
                    }
                }
            }]
        });
        let psets = super::parse_field_material_psets(Some(&meta));
        let pset = psets[2].expect("material 2 p-set");
        assert_eq!(pset.albedo, [0.2, 0.4, 0.6]);
        assert!((pset.coverage - 0.35).abs() < 1.0e-6);
        assert!((pset.confidence - 0.8).abs() < 1.0e-6);
        assert!((pset.metallic - 0.25).abs() < 1.0e-6);
        let spatial = pset.spatial.expect("measured spatial form");
        assert_eq!(spatial.band_energy, [0.1, 0.2, 0.3, 0.4]);
        assert!((spatial.orientation_anisotropy - 0.5).abs() < 1.0e-6);
        assert!(psets[0].is_none());
    }

    #[test]
    fn observed_carrier_keeps_measured_appearance_and_material_identity() {
        use crate::play::{
            architecture_triangles_to_observed_with_fields,
            architecture_triangles_to_surface_form_carriers, FieldTextureUpload,
            ObservedMaterialPset,
        };
        use rheo_dzog::implicate::{ImplicateSeed, SeedBounds, SeedMaterial};
        use rheo_dzog::observed_world::{AppearanceOrder, SpatialFormStats};
        use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
        use rheo_dzog::unfoldment::ArchTriangle;

        let bounds = SeedBounds::new([-1.0; 3], [1.0; 3]).expect("bounds");
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [0u8; 32]).expect("seed");
        for index in 0..2 {
            seed.push_material(SeedMaterial {
                albedo: [0.42, 0.31, 0.17],
                roughness: 0.55,
                form: 3,
                weight: 1.0,
            })
            .expect("material");
            let _ = index;
        }
        let spatial = SpatialFormStats {
            band_energy: [0.15, 0.25, 0.35, 0.25],
            orientation_anisotropy: 0.4,
            edge_density: 0.18,
            contrast: 0.22,
            periodicity_scale: 0.5,
            component_size_mean: 0.6,
            relief: 0.3,
            roughness: 0.5,
        };
        let order = AppearanceOrder {
            palette: [
                [0.4, 0.31, 0.17],
                [0.5, 0.4, 0.2],
                [0.3, 0.2, 0.1],
                [0.1, 0.1, 0.1],
            ],
            weights: [0.6, 0.2, 0.15, 0.05],
            structure: [1.5, 0.5, 0.1, 0.2],
            texture: [0.2, 0.4, 0.1, 0.2],
            ..AppearanceOrder::default()
        };
        let pset = ObservedMaterialPset {
            albedo: [0.42, 0.31, 0.17],
            roughness: 0.55,
            metallic: 0.1,
            emission: 0.0,
            coverage: 0.6,
            confidence: 0.75,
            spatial: Some(spatial),
            order,
        };
        let field = FieldTextureUpload {
            rgba: Vec::new(),
            width: 2048,
            height: 2048,
            thresholds: [0.2, 0.36],
            legacy: false,
            material_tiles: vec![Some(3), Some(9)],
            observed_psets: vec![Some(pset), Some(pset)],
        };
        let make = |material: u16, provenance: ProvenanceRecord| ArchTriangle {
            positions: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normal: [0.0, 0.0, 1.0],
            color: seed.materials[material as usize].albedo,
            emission: 0.0,
            role: 10,
            material,
            roughness: 0.55,
            metallic: 0.1,
            form_scale: 0.0,
            form: rheo_dzog::unfoldment::material_form_descriptor(3),
            spatial: None,
            provenance,
        };
        let observed = make(
            1,
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 2),
        );
        let inferred = make(1, ProvenanceRecord::inferred_closure(2));
        // Identical albedo/roughness materials keep distinct field tiles by
        // their carried seed-material index.
        let (_, tiles) = architecture_triangles_to_observed_with_fields(
            &[observed, inferred],
            Some(&seed),
            Some(&field),
        )
        .expect("tiles");
        assert_eq!(tiles, vec![9, 9, u32::MAX, u32::MAX]);

        let (forms, carriers) = architecture_triangles_to_surface_form_carriers(
            &[observed, inferred],
            Some(&seed),
            Some(&field),
            &Default::default(),
            None,
        )
        .expect("forms");
        assert_eq!(forms.len(), 2);
        assert_eq!(carriers.len(), 4);
        let observed_form = &forms[0];
        assert_eq!(observed_form.albedo, [0.42, 0.31, 0.17]);
        assert_eq!(observed_form.spatial, spatial);
        assert_eq!(observed_form.provenance.origin, Origin::Observed);
        assert_eq!(observed_form.provenance.producer, ProducerRelation::SeedContact);
        assert_eq!(observed_form.appearance.atlas_owner, 1);
        assert_eq!(observed_form.observed_page_slot(), Some(9));
        assert!((observed_form.coverage - 0.6).abs() < 1.0e-6);
        let inferred_form = &forms[1];
        assert_eq!(inferred_form.provenance.origin, Origin::Inferred);
        assert_eq!(inferred_form.observed_page_slot(), None);
        assert!(inferred_form.appearance.atlas_slot >= rheo_dzog_render::room::FIELD_ATLAS_SLOTS as u16);
        // Inferred closure carries the measured material spatial/order data,
        // not a role prior or empty order.
        assert_eq!(inferred_form.spatial.orientation_anisotropy, spatial.orientation_anisotropy);
        assert_eq!(inferred_form.spatial.roughness, spatial.roughness);
        assert!(inferred_form.spatial.relief >= spatial.relief);
        assert_eq!(inferred_form.order.weights, order.weights);
        assert_eq!(inferred_form.order.structure, order.structure);
        assert_eq!(inferred_form.order.texture, order.texture);
    }

    #[test]
    fn inferred_materials_inherit_observed_start_room_psets() {
        use rheo_dzog::implicate::{ImplicateSeed, SeedBounds, SeedMaterial, SeedRoom};
        use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
        use rheo_dzog::unfoldment::ArchTriangle;
        let bounds = SeedBounds::new([-1.0; 3], [1.0; 3]).expect("bounds");
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [0u8; 32]).expect("seed");
        for (i, form) in [0u32, 0, 0, 0, 9].into_iter().enumerate() {
            seed.push_material(SeedMaterial {
                albedo: [0.1 * (i as f32 + 1.0), 0.2, 0.3],
                roughness: 0.5,
                form,
                weight: 1.0,
            })
            .expect("material");
        }
        seed.rooms.push(SeedRoom {
            wall: 0,
            accent: 1,
            floor: 2,
            ceiling: 3,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.1,
            neighbors: [u16::MAX; 4],
        });
        let make = |role: u32, material: u16, provenance: ProvenanceRecord| ArchTriangle {
            positions: [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normal: [0.0, 0.0, 1.0],
            color: seed.materials[material as usize].albedo,
            emission: 0.0,
            role,
            material,
            roughness: 0.5,
            metallic: 0.0,
            form_scale: 0.0,
            form: 9,
            spatial: None,
            provenance,
        };
        let inferred = ProvenanceRecord::new(Origin::Inferred, ProducerRelation::InferredClosure, 0);
        let observed = ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0);
        let mut tris = vec![
            make(10, 4, inferred),
            make(15, 4, inferred),
            make(1, 4, inferred),
            make(3, 4, inferred),
            make(13, 4, inferred),
            make(10, 4, observed),
        ];
        let mut tris_with_decal = tris.clone();
        tris_with_decal.push(make(6, 4, observed));
        tris_with_decal.push(make(6, 0, observed));
        tris_with_decal =
            crate::play::cull_remote_observed_decals(tris_with_decal, &seed);
        assert_eq!(tris_with_decal.len(), tris.len() + 1, "remote decal culled, grounded kept");
        assert_eq!(tris_with_decal.last().unwrap().role, 6);
        assert_eq!(tris_with_decal.last().unwrap().material, 0);
        crate::play::ground_inferred_materials_in_observed_start(&mut tris, &seed);
        assert_eq!(tris[0].material, 0);
        assert_eq!(tris[1].material, 0, "wall accent role falls back to wall p-set");
        assert_eq!(tris[2].material, 2);
        assert_eq!(tris[3].material, 3);
        assert_eq!(tris[4].material, 1);
        assert_eq!(tris[5].material, 4, "observed material must stay untouched");
        assert_eq!(tris[5].color, seed.materials[4].albedo);
    }

    #[test]
    fn architecture_provenance_rejects_unlawful_pair_and_round_trips_carrier() {
        use crate::play::architecture_triangles_to_observed;
        use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
        use rheo_dzog::unfoldment::ArchTriangle;
        let make = |provenance| ArchTriangle {
            positions: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normal: [0.0, 0.0, 1.0],
            color: [0.5, 0.5, 0.5],
            emission: 0.0,
            role: 10,
            material: 0,
            roughness: 0.5,
            metallic: 0.0,
            form_scale: 0.0,
            form: 0,
            spatial: None,
            provenance,
        };
        let inferred = make(ProvenanceRecord::template_grammar(0));
        let tris = architecture_triangles_to_observed(&[inferred]).unwrap();
        assert_eq!(tris.len(), 2);
        assert_eq!(
            rheo_dzog_render::room::decode_architecture_provenance(tris[0].p2[3]),
            Some(Origin::Inferred)
        );
        let bad = make(ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::TemplateGrammar,
            0,
        ));
        assert!(architecture_triangles_to_observed(&[bad]).is_err());
        let observed = make(ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObservedEvidence,
            3,
        ));
        let tris = architecture_triangles_to_observed(&[observed]).unwrap();
        assert_eq!(
            rheo_dzog_render::room::decode_architecture_provenance(tris[0].p2[3]),
            Some(Origin::Observed)
        );
    }

    #[test]
    fn evidence_pose_interpolation_follows_observed_camera_path() {
        let view = |position: [f32; 3], yaw: f32, pitch: f32, fov_deg: f32| {
            dzog_seed::evidence::ObservedView {
                name: "v".into(),
                position,
                yaw,
                pitch,
                fov_deg,
                roll: 0.0,
                width: 1,
                height: 1,
                rgb: vec![[0, 0, 0]],
                alpha: vec![255],
            }
        };
        let views = vec![
            view([0.0, 1.7, 0.0], 3.1, -0.1, 58.0),
            view([2.0, 1.5, 0.0], -3.1, 0.1, 62.0),
        ];
        let poses = crate::play::interpolate_evidence_poses(&views, 5);
        assert_eq!(poses.len(), 5);
        assert_eq!(poses[0].position, [0.0, 1.7, 0.0]);
        assert_eq!(poses[4].position, [2.0, 1.5, 0.0]);
        assert!((poses[2].position[0] - 1.0).abs() < 1.0e-6);
        assert!((poses[2].pitch).abs() < 1.0e-6);
        assert!((poses[2].fov_deg - 60.0).abs() < 1.0e-6);
        assert!((poses[2].yaw.abs() - std::f32::consts::PI).abs() < 0.03);
        assert!(crate::play::interpolate_evidence_poses(&[], 5).is_empty());
        assert!(crate::play::interpolate_evidence_poses(&views, 0).is_empty());
    }

    #[test]
    fn nearest_observed_view_wins_when_near_static_poses_share_tolerance() {
        let view = |x: f32, dyaw: f32| crate::play::ObservedView {
            name: format!("v{x}"),
            position: [x, 1.6, 0.0],
            yaw: 1.5 + dyaw,
            pitch: 0.0,
            fov_deg: 90.0,
            roll: 0.0,
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 255],
            depth_width: 0,
            depth_height: 0,
            depth: Vec::new(),
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        };
        let views = vec![view(0.0, 0.0), view(0.001, 0.0008), view(0.003, 0.0)];
        let camera = rheo_dzog_render::room::RoomCamera {
            position: [0.001, 1.6, 0.0],
            yaw: 1.5 + 0.0008,
            pitch: 0.0,
            fov_deg: 90.0,
        };
        assert_eq!(
            crate::play::nearest_matching_view(&views, &camera),
            Some(1)
        );
        let third = rheo_dzog_render::room::RoomCamera {
            position: [0.003, 1.6, 0.0],
            yaw: 1.5,
            ..camera
        };
        assert_eq!(
            crate::play::nearest_matching_view(&views, &third),
            Some(2)
        );
    }

    #[test]
    fn evidence_playback_maps_each_recorded_frame_to_its_own_view() {
        assert_eq!(crate::play::evidence_playback_view_index(true, 0, 4, 3), Some(0));
        assert_eq!(crate::play::evidence_playback_view_index(true, 4, 4, 3), Some(0));
        assert_eq!(crate::play::evidence_playback_view_index(true, 5, 4, 3), Some(1));
        assert_eq!(crate::play::evidence_playback_view_index(true, 6, 4, 3), Some(2));
        assert_eq!(crate::play::evidence_playback_view_index(true, 7, 4, 3), Some(2));
        assert_eq!(crate::play::evidence_playback_view_index(false, 5, 4, 3), None);
        assert_eq!(crate::play::evidence_playback_view_index(true, 5, 4, 0), None);
    }

    #[test]
    fn nearest_observed_view_tie_prefers_latest_shared_pose() {
        let view = |name: &str| crate::play::ObservedView {
            name: name.to_string(),
            position: [0.0, 1.6, 0.0],
            yaw: 1.5,
            pitch: 0.0,
            fov_deg: 90.0,
            roll: 0.0,
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 255],
            depth_width: 0,
            depth_height: 0,
            depth: Vec::new(),
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        };
        let views = vec![view("early"), view("late")];
        let camera = rheo_dzog_render::room::RoomCamera {
            position: [0.0, 1.6, 0.0],
            yaw: 1.5,
            pitch: 0.0,
            fov_deg: 90.0,
        };
        assert_eq!(
            crate::play::nearest_matching_view(&views, &camera),
            Some(1)
        );
    }

    #[test]
    fn spawn_support_prunes_disconnected_ground_islands() {
        let mut support = crate::nav::FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell: 1.0,
            width: 5,
            height: 1,
            ground: vec![Some(0.0); 5],
            walkable: vec![true, false, false, false, true],
            blocked: vec![false; 5],
            floor_y: 0.0,
            down_y: -1.0,
            spawn: [0.5, 0.0, 0.5],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        };
        let pruned = support.keep_spawn_connected();
        assert_eq!(pruned, 1);
        assert!(support.walkable[0]);
        assert!(!support.walkable[4]);
        assert_eq!(support.ground[4], Some(0.0), "island remains labelled ground");
    }

    #[test]
    fn captured_sparse_support_bridges_missing_ground_components() {
        let mut ground = vec![None; 14];
        for iz in 0..2 {
            for ix in [0usize, 1, 5, 6] {
                ground[iz * 7 + ix] = Some(0.0);
            }
        }
        let mut walkable = vec![false; 14];
        for iz in 0..2 {
            for ix in [0usize, 1, 5, 6] {
                walkable[iz * 7 + ix] = true;
            }
        }
        let mut support = crate::nav::FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell: 1.0,
            width: 7,
            height: 2,
            ground,
            walkable,
            blocked: vec![false; 14],
            floor_y: 0.0,
            down_y: -1.0,
            spawn: [0.5, 0.0, 0.5],
            spawn_yaw: 0.0,
            capture: vec![([0.5, 0.0, 0.5], 0.0, 0.0)],
        };
        let pruned = support.keep_spawn_connected();
        assert_eq!(pruned, 0);
        assert!(support.walkable[5], "the distant observed floor remains connected");
        assert!(support.walkable[3], "the missing-support gap is bridged");
        assert!(support.ground[3].is_some(), "the bridge is grounded");
    }

    #[test]
    fn observed_support_obstacles_survive_holon_walk_merge() {
        let support = crate::nav::FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell: 0.5,
            width: 4,
            height: 4,
            ground: vec![Some(1.0); 16],
            walkable: vec![true; 16],
            blocked: {
                let mut blocked = vec![false; 16];
                blocked[5] = true;
                blocked
            },
            floor_y: 1.0,
            down_y: 1.0,
            spawn: [0.25, 1.2, 0.25],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        };
        // A blocked observed cell (x 0.5..1.0, z 0.5..1.0) stays an obstacle;
        // open and out-of-footprint cells do not.
        assert!(crate::play::observed_support_obstacle(&support, 2.0, 2.0, 0.75, 0.75));
        assert!(!crate::play::observed_support_obstacle(&support, 2.0, 2.0, 0.25, 0.25));
        assert!(!crate::play::observed_support_obstacle(&support, 2.0, 2.0, 2.5, 0.75));
        let mut hole = support.clone();
        hole.blocked[9] = false;
        hole.ground[9] = None;
        assert!(crate::play::observed_support_obstacle(&hole, 2.0, 2.0, 0.75, 1.25));
    }
}

#[cfg(test)]
mod architecture_carrier_tests {
    use super::*;
    use rheo_dzog::implicate::{
        BiomeObject, ImplicateSeed, SeedBiome, SeedBounds, SeedFeature, SeedHeat, SeedMaterial,
        SeedPlane, SeedRoom,
    };
    use rheo_dzog::observed_world::{ObjectAttachment, TemporalMode};
    use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
    use rheo_dzog::unfoldment::{
        ArchTriangle, BrickKey, UnfoldOptions, ARCH_FORM_DECAL, ARCH_FORM_DOOR,
        ARCH_FORM_MACHINE,
    };
    use rheo_dzog_render::room::{decode_architecture_provenance, SURFACE_ATLAS_NONE};

    fn feature_seed_with_objects() -> (ImplicateSeed, u16) {
        let bounds = SeedBounds::new([-2.0; 3], [2.0; 3]).expect("bounds");
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [7u8; 32]).expect("seed");
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.6, 0.55, 0.5],
                roughness: 0.7,
                form: 0,
                weight: 1.0,
            })
            .expect("material");
        for (x, y) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
            seed.push_atom(rheo_dzog::implicate::SeedAtom {
                position: [x, y, 1.0],
                plane: SeedPlane::new([0.0, 0.0, 1.0], -1.0, 1.0, 0.0).expect("plane"),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.7, 0.5, 0.2, 0.4).expect("heat"),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            })
            .expect("atom");
        }
        seed.rooms.push(SeedRoom {
            wall: material,
            accent: material,
            floor: material,
            ceiling: material,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.1,
            neighbors: [u16::MAX; 4],
        });
        seed.features.clear();
        let observed = ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0);
        let inferred = ProvenanceRecord::inferred_closure(1);
        for (anchor, provenance) in [
            ([-0.22, 0.35], observed),
            ([0.22, 0.35], inferred),
        ] {
            seed.features.push(SeedFeature {
                room: 0,
                support: 1,
                material,
                anchor,
                half_extent: [0.05, 0.08],
                emission: 0.0,
                weight: 1.0,
                provenance,
            });
        }
        let mut biome = SeedBiome::from_implicate(&seed, [3u8; 32]).expect("biome");
        let object = |anchor: [f32; 2], provenance: ProvenanceRecord| BiomeObject {
            region: 0,
            support: 1,
            material,
            anchor,
            half_extent: [0.05, 0.08],
            emission: 0.0,
            weight: 1.0,
            support_count: 8,
            confidence: 0.9,
            anchor_world: None,
            orientation: Some([1.0, 0.0, 0.0]),
            extent_world: Some([0.08, 0.22, 0.07]),
            depth: Some(1.0),
            relief: Some(0.35),
            attachment: ObjectAttachment::Surface,
            temporal: TemporalMode::Static,
            lifetime_s: Some([0.0, 4.0]),
            cadence_hz: None,
            observer_attached: false,
            provenance,
            silhouette: None,
        };
        biome.objects = vec![
            object([-0.22, 0.35], observed),
            object([0.22, 0.35], inferred),
        ];
        seed.biome = Some(biome);
        (seed, material)
    }

    fn carrier_seed() -> (ImplicateSeed, u16, u16, u16, FieldTextureUpload) {
        let bounds = SeedBounds::new([-1.0; 3], [1.0; 3]).expect("bounds");
        let mut seed = ImplicateSeed::new(0.25, bounds, 1, [0u8; 32]).expect("seed");
        let decal = seed
            .push_material(SeedMaterial {
                albedo: [0.5, 0.25, 0.125],
                roughness: 0.42,
                form: 0,
                weight: 1.0,
            })
            .expect("decal material");
        let door = seed
            .push_material(SeedMaterial {
                albedo: [0.42, 0.42, 0.42],
                roughness: 0.41,
                form: rheo_dzog::observed_level::MATERIAL_FORM_DOOR,
                weight: 1.0,
            })
            .expect("door material");
        let machine = seed
            .push_material(SeedMaterial {
                albedo: [0.2, 0.3, 0.4],
                roughness: 0.55,
                form: 0,
                weight: 1.0,
            })
            .expect("machine material");
        let field = FieldTextureUpload {
            rgba: Vec::new(),
            width: 2048,
            height: 2048,
            thresholds: [0.2, 0.36],
            legacy: false,
            material_tiles: vec![Some(3), Some(7), Some(11)],
            observed_psets: Vec::new(),
        };
        (seed, decal, door, machine, field)
    }

    #[test]
    fn feature_and_object_carriers_survive_conversion_with_provenance_and_tiles() {
        let (seed, decal, door, machine, field) = carrier_seed();
        let make = |role: u32,
                    form: u32,
                    material: u16,
                    roughness: f32,
                    provenance: ProvenanceRecord| -> ArchTriangle {
            let color = seed.materials[material as usize].albedo;
            ArchTriangle {
                positions: [[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 0.5, 0.0]],
                normal: [0.0, 0.0, 1.0],
                color,
                emission: 0.0,
                role,
                material,
                roughness,
                metallic: 0.0,
                form_scale: 0.0,
                form,
                spatial: None,
                provenance,
            }
        };
        let observed =
            || ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0);
        let inferred = || ProvenanceRecord::inferred_closure(0);
        let tris = vec![
            make(6, ARCH_FORM_DECAL, decal, 0.42, observed()),
            make(6, ARCH_FORM_DECAL, decal, 0.42, inferred()),
            make(6, ARCH_FORM_DOOR, door, 0.41, observed()),
            make(6, ARCH_FORM_DOOR, door, 0.41, inferred()),
            make(17, ARCH_FORM_MACHINE, machine, 0.55, observed()),
            make(17, ARCH_FORM_MACHINE, machine, 0.55, inferred()),
        ];
        let (converted, tiles) =
            architecture_triangles_to_observed_with_fields(&tris, Some(&seed), Some(&field))
                .expect("convert");
        assert_eq!(converted.len(), tris.len() * 2, "no carrier is dropped");
        let expected = [
            3,
            SURFACE_ATLAS_NONE,
            7,
            SURFACE_ATLAS_NONE,
            11,
            SURFACE_ATLAS_NONE,
        ];
        for (index, tri) in tris.iter().enumerate() {
            for out in &converted[index * 2..(index + 1) * 2] {
                assert_eq!(decode_architecture_provenance(out.p2[3]), Some(tri.provenance.origin));
                assert_eq!(
                    out.uv0,
                    [tri.form_scale, tri.form as f32, tri.roughness, tri.metallic],
                    "material/form descriptor survives conversion"
                );
            }
            assert_eq!(tiles[index * 2], expected[index]);
            assert_eq!(tiles[index * 2 + 1], expected[index]);
        }
        // Decal carriers stay in the active set with observed provenance.
        assert_eq!(
            decode_architecture_provenance(converted[0].p2[3]),
            Some(Origin::Observed)
        );
    }

    #[test]
    fn feature_object_carriers_enter_support_and_walk_geometry() {
        let (seed, _material) = feature_seed_with_objects();
        let options = UnfoldOptions {
            dims: [16, 16, 16],
            cell: 0.25,
            max_regions: 4096,
            max_breadth: 3,
            origin: Some([-2.0, -2.0, -2.0]),
            floor: Some(0.0),
            observed_projection: true,
            ..UnfoldOptions::default()
        };
        let (arch, metrics) =
            rheo_dzog::unfoldment::planar_architecture_triangles(&seed, options);
        let role6: Vec<_> = arch.iter().filter(|tri| tri.role == 6).collect();
        assert!(
            role6.len() >= 20,
            "feature/object volumes must emit role-6 carrier triangles, got {}",
            role6.len()
        );
        assert!(role6.iter().all(|tri| {
            tri.provenance.origin == Origin::Inferred
                && tri.provenance.producer == ProducerRelation::InferredClosure
        }));
        let field = FieldTextureUpload {
            rgba: Vec::new(),
            width: 2048,
            height: 2048,
            thresholds: [0.2, 0.36],
            legacy: false,
            material_tiles: vec![Some(5)],
            observed_psets: Vec::new(),
        };
        let (converted, tiles) =
            architecture_triangles_to_observed_with_fields(&arch, Some(&seed), Some(&field))
                .expect("convert");
        assert_eq!(converted.len(), arch.len() * 2);
        let mut observed_carriers = 0usize;
        let mut inferred_carriers = 0usize;
        for (index, tri) in converted.iter().enumerate() {
            let role = (-tri.normal[3] - 4100.0).round().max(0.0) as u32;
            if role != 6 {
                continue;
            }
            match decode_architecture_provenance(tri.p2[3]) {
                Some(Origin::Observed) => {
                    observed_carriers += 1;
                    assert_eq!(tiles[index], 5);
                    assert_eq!(
                        tri.uv0[1],
                        ARCH_FORM_DECAL as f32
                    );
                }
                Some(Origin::Inferred) => {
                    inferred_carriers += 1;
                    assert_eq!(tiles[index], SURFACE_ATLAS_NONE);
                }
                other => panic!("unexpected carrier provenance {other:?}"),
            }
        }
        assert_eq!(
            observed_carriers,
            role6
                .iter()
                .filter(|tri| tri.provenance.origin == Origin::Observed)
                .count()
                * 2
        );
        assert_eq!(
            inferred_carriers,
            role6
                .iter()
                .filter(|tri| tri.provenance.origin == Origin::Inferred)
                .count()
                * 2
        );
        assert_eq!(observed_carriers, 0, "zero-owned fallback is labelled inferred");
        assert!(inferred_carriers > 0);

        // The same plan quads stamp the Holon complex/support: carrier cells
        // remain covered by the walk support projection.
        let brick = rheo_dzog::unfoldment::unfold_brick(&seed, BrickKey::new(0, 0, 0), options)
            .expect("unfold brick");
        let pack = brick.complex.pack();
        let carrier_cells: Vec<[i32; 3]> = brick
            .complex
            .cells()
            .copied()
            .filter(|cell| {
                brick
                    .complex
                    .get(*cell)
                    .is_some_and(|region| region.memory_slot == 6)
            })
            .collect();
        assert!(
            !carrier_cells.is_empty(),
            "feature/object carrier quads must stamp support geometry"
        );
        let dims = [
            pack.dims[0] as usize,
            pack.dims[1] as usize,
            pack.dims[2] as usize,
        ];
        let mut support = crate::nav::FieldSupport {
            min_x: pack.support_origin[0],
            min_z: pack.support_origin[2],
            cell: pack.support_cell,
            width: dims[0],
            height: dims[2],
            ground: vec![Some(metrics.floor_y); dims[0] * dims[2]],
            walkable: vec![true; dims[0] * dims[2]],
            blocked: vec![false; dims[0] * dims[2]],
            floor_y: metrics.floor_y,
            down_y: 1.0,
            spawn: [0.0, metrics.floor_y, 0.0],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        };
        crate::play::apply_holon_support(&pack, &mut support, metrics.floor_y)
            .expect("apply holon support");
        let headroom_lo = metrics.floor_y + 0.5;
        let headroom_hi = metrics.floor_y + 0.5 + 3.0 * pack.support_cell;
        let covered = carrier_cells.iter().any(|cell| {
            let wy = pack.support_origin[1] + (cell[1] as f32 + 0.5) * pack.support_cell;
            let ix = cell[0] as usize;
            let iz = cell[2] as usize;
            wy >= headroom_lo
                && wy <= headroom_hi
                && ix < dims[0]
                && iz < dims[2]
                && support.blocked[iz * dims[0] + ix]
        });
        if !covered {
            let blocked_count = support.blocked.iter().filter(|b| **b).count();
            let ys: Vec<f32> = carrier_cells
                .iter()
                .map(|c| pack.support_origin[1] + (c[1] as f32 + 0.5) * pack.support_cell)
                .collect();
            panic!(
                "walk support must block an object carrier cell: floor {} headroom {}..{} cell_y {:?} blocked {}",
                metrics.floor_y, headroom_lo, headroom_hi, ys, blocked_count
            );
        }
    }
}

#[cfg(test)]
mod lighting_closure_tests {
    use super::*;

    #[test]
    fn inverse_filmic_round_trips_the_display_curve() {
        let curve = |x: f32| {
            let v = x.max(0.0);
            clamp_f((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14), 0.0, 1.0)
        };
        for target in [0.005f32, 0.02, 0.08, 0.2, 0.5, 0.85, 0.99] {
            let x = inverse_filmic(target);
            assert!((curve(x) - target).abs() < 2.0e-3, "target {target} x {x} curve {}", curve(x));
        }
        assert!(display_luma_radiance(46.0) > 0.0);
        assert!(display_luma_radiance(71.0) > display_luma_radiance(46.0));
    }

    #[test]
    fn seed_world_luma_weights_measured_region_detail_light() {
        use rheo_dzog::implicate::{SeedBounds, SeedMaterial, SeedRoom, SeedBiome};
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds { min: [-1.0; 3], max: [1.0; 3] },
            1,
            [0u8; 32],
        )
        .unwrap();
        seed.materials.push(SeedMaterial {
            albedo: [0.5; 3],
            roughness: 0.5,
            form: 0,
            weight: 1.0,
        });
        let room = SeedRoom {
            wall: 0,
            accent: 0,
            floor: 0,
            ceiling: 0,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.1,
            neighbors: [u16::MAX; 4],
        };
        seed.rooms.push(room.clone());
        seed.rooms.push(room);
        seed.biome = Some(SeedBiome::from_implicate(&seed, [7u8; 32]).unwrap());
        let biome = seed.biome.as_mut().unwrap();
        assert!(biome.regions.len() >= 2);
        let observed = rheo_dzog::provenance::ProvenanceRecord::new(
            rheo_dzog::provenance::Origin::Observed,
            rheo_dzog::provenance::ProducerRelation::ObservedEvidence,
            0,
        );
        let make_detail = |light: [f32; 2], materials: [u16; 4]| {
            rheo_dzog::implicate::BiomeRegionDetail {
                openness: 0.1,
                ceiling_openness: 0.0,
                sky_openness: 0.0,
                portal_width: 0.2,
                portal_height: 0.3,
                portal_offset: 0.0,
                aspect: 1.0,
                confidence: 0.8,
                support_count: 4,
                contact_weights: [0.0; 4],
                forms: [0, 0, 0, 0],
                support_materials: [materials[2], materials[0], materials[3]],
                floor_level: None,
                ceiling_level: None,
                measured_light: light,
                features_by_support: [0, 0, 0],
                max_feature_emission: 0.0,
                plane_family: [0.0, 0.0, 1.0],
                provenance: observed,
                support_radiance: [None; 3],
                support_spatial: [None; 3],
                support_frames: [None; 3],
            }
        };
        biome.regions[0].weight = 0.75;
        biome.regions[0].detail = Some(make_detail([0.3, 0.1], biome.regions[0].materials));
        biome.regions[1].weight = 0.25;
        biome.regions[1].detail = Some(make_detail([0.1, 0.1], biome.regions[1].materials));
        let luma = seed_world_luma(Some(&seed)).expect("weighted world luma");
        assert!((luma - 0.25 * 255.0).abs() < 1.0e-2, "luma {luma}");
        assert!(seed_world_luma(None).is_none());
        seed.biome = None;
        assert!(seed_world_luma(Some(&seed)).is_none());
    }

    #[test]
    fn observed_world_luma_uses_central_band_and_ignores_masked_pixels() {
        let (w, h) = (32usize, 32usize);
        let mut rgba = vec![0u8; w * h * 4];
        // World central band (x 10..29, y 3..23) at 128; outside is chrome 255.
        for y in 0..h {
            for x in 0..w {
                let at = (y * w + x) * 4;
                let central = x >= 3 && x < 29 && y >= 2 && y < 23;
                let v = if central { 128 } else { 255 };
                rgba[at] = v;
                rgba[at + 1] = v;
                rgba[at + 2] = v;
                rgba[at + 3] = 255;
            }
        }
        let luma = observed_view_central_luma(&rgba, w, h).expect("central luma");
        assert!((luma - 128.0).abs() < 0.5, "luma {luma}");
        // Mask one central pixel block as observer; it is excluded.
        for y in 10..14 {
            for x in 10..14 {
                let at = (y * w + x) * 4;
                rgba[at + 3] = 0;
                rgba[at] = 255;
                rgba[at + 1] = 255;
                rgba[at + 2] = 255;
            }
        }
        let masked = observed_view_central_luma(&rgba, w, h).expect("masked luma");
        assert!((masked - 128.0).abs() < 0.5, "masked luma {masked}");
    }

    #[test]
    fn damped_inferred_exposure_tracks_observed_luma_target() {
        let target = 35.55;
        let same = damped_inferred_exposure(1.0, target, target);
        assert!((same - 1.0).abs() < 0.01, "same luma should hold exposure: {same}");
        let dark = damped_inferred_exposure(1.0, target, 10.0);
        assert!(dark > 1.0, "dark frame must raise exposure: {dark}");
        let bright = damped_inferred_exposure(1.0, target, 80.0);
        assert!(bright < 1.0, "bright frame must lower exposure: {bright}");
        assert!(dark.is_finite() && bright.is_finite());
        assert_eq!(damped_inferred_exposure(1.0, target, 0.0), 1.0);
    }

    #[test]
    fn core_display_projection_tracks_core_mean_contrast_and_measurement_window() {
        let (mean, contrast) = core_display_level(20.0, 40.0, 40.0, 20.0, 0.4);
        assert!(mean < 40.0 && mean > 20.0);
        assert!(contrast > 1.0);
        let mut rgba = vec![0u8; 4 * 64];
        for (index, pixel) in rgba.chunks_exact_mut(4).enumerate() {
            let value = if index == 0 { 0 } else { 40 };
            pixel[0] = value;
            pixel[1] = value;
            pixel[2] = value;
            pixel[3] = 255;
        }
        let (measured_mean, measured_std) =
            measure_core_display_stats(&rgba, 8, 8).expect("central stats");
        assert!(measured_mean > 0.0 && measured_mean < 40.0);
        assert!(measured_std > 0.0);
        let (new_mean, new_contrast) =
            core_display_level(20.0, 40.0, measured_mean, measured_std, 0.4);
        assert!(new_mean < measured_mean);
        assert!(new_contrast.is_finite() && new_contrast > 0.0);
    }

    #[test]
    fn observed_ambient_tint_preserves_energy_and_follows_observed_chroma() {
        let base = [0.04, 0.05, 0.035];
        let rgb = [30.0, 36.0, 41.0];
        let tinted = observed_ambient_tint(base, Some(rgb));
        let base_sum: f32 = base.iter().sum();
        let tinted_sum: f32 = tinted.iter().sum();
        assert!((tinted_sum - base_sum).abs() < 1.0e-5);
        assert!(tinted[2] > base[2], "blue ambient must rise for a cool source");
        assert!(tinted[0] < base[0], "red ambient must fall for a cool source");
        assert_eq!(observed_ambient_tint(base, None), base);
        let (w, h) = (32usize, 32usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let at = (y * w + x) * 4;
                rgba[at] = 30;
                rgba[at + 1] = 36;
                rgba[at + 2] = 41;
                rgba[at + 3] = 255;
            }
        }
        let measured = observed_view_central_rgb(&rgba, w, h).expect("central rgb");
        assert!((measured[0] - 30.0).abs() < 0.5);
        assert!((measured[1] - 36.0).abs() < 0.5);
        assert!((measured[2] - 41.0).abs() < 0.5);
    }

    #[test]
    fn measured_shading_flatness_separates_flat_source_from_light_pools() {
        use rheo_dzog::implicate::{SeedBounds, SeedMaterial};
        use rheo_dzog::observed_world::AppearanceOrder;
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds { min: [-1.0; 3], max: [1.0; 3] },
            1,
            [0u8; 32],
        )
        .unwrap();
        for _ in 0..2 {
            seed.materials.push(SeedMaterial {
                albedo: [0.4; 3],
                roughness: 0.5,
                form: 0,
                weight: 1.0,
            });
        }
        let order_with_field = |field: [[f32; 4]; 4]| AppearanceOrder {
            palette: [[0.4; 3]; 4],
            weights: [0.5, 0.2, 0.1, 0.2],
            field,
            structure: [1.3, 0.5, 0.1, 0.2],
            texture: [0.15, 0.2, 0.05, 0.0],
            ..AppearanceOrder::default()
        };
        let pset = |order| ObservedMaterialPset {
            albedo: [0.4; 3],
            roughness: 0.5,
            metallic: 0.0,
            emission: 0.0,
            coverage: 1.0,
            confidence: 1.0,
            spatial: None,
            order,
        };
        let flat = FieldTextureUpload {
            rgba: Vec::new(),
            width: 0,
            height: 0,
            thresholds: [0.0; 2],
            legacy: false,
            material_tiles: Vec::new(),
            observed_psets: vec![Some(pset(order_with_field([[1.0; 4]; 4])))],
        };
        let (_, flatness) = measured_shading_flatness(&seed, Some(&flat)).expect("flat ratio");
        assert!(flatness > 0.99, "flat source flatness {flatness}");
        let pooled = FieldTextureUpload {
            observed_psets: vec![Some(pset(order_with_field([
                [0.5, 1.4, 1.1, 0.7],
                [0.6, 1.5, 1.2, 0.8],
                [0.5, 1.3, 1.0, 0.7],
                [0.4, 1.2, 1.1, 0.6],
            ])))],
            ..flat
        };
        let (ratio, flatness) = measured_shading_flatness(&seed, Some(&pooled)).expect("pooled ratio");
        assert!(ratio > 1.0 && flatness == 0.0, "pooled ratio {ratio} flatness {flatness}");
    }

    fn clamp_f(v: f32, lo: f32, hi: f32) -> f32 {
        v.max(lo).min(hi)
    }


}

#[cfg(test)]
mod walk_camera_tests {
    use super::*;

    fn flat_support(width: usize, height: usize, cell: f32) -> crate::nav::FieldSupport {
        crate::nav::FieldSupport {
            min_x: -10.0,
            min_z: -10.0,
            cell,
            width,
            height,
            ground: vec![Some(0.0); width * height],
            walkable: vec![true; width * height],
            blocked: vec![false; width * height],
            floor_y: 0.0,
            down_y: -1.0,
            spawn: [0.0; 3],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        }
    }

    fn max_frame_yaw_step(poses: &[rheo_dzog_render::room::RoomCamera], speed: f32, fps: f32) -> f32 {
        let frame_ds = speed / fps;
        let mut max_step = 0.0f32;
        for pair in poses.windows(2) {
            let d = (pair[1].position[0] - pair[0].position[0])
                .hypot(pair[1].position[2] - pair[0].position[2]);
            if d <= 1.0e-4 {
                continue;
            }
            // Convert the dense sample yaw rate to a per-frame change at fps.
            let span = (WALK_CAMERA_SAMPLE_M / frame_ds).max(1.0);
            let _ = span;
            max_step = max_step.max(wrap_angle(pair[1].yaw - pair[0].yaw).abs());
        }
        // dense samples span 0.08 m; per frame travel is speed / fps;
        // scaling gives the equivalent frame-to-frame yaw step.
        max_step * (speed / fps) / WALK_CAMERA_SAMPLE_M
    }

    #[test]
    fn cinematic_walk_smooths_grid_corner_turning() {
        let support = flat_support(80, 80, 0.5);
        // A 4-neighbour planner path with a hard 90-degree corner.
        let mut raw = Vec::new();
        for k in 0..10 {
            raw.push([-4.0 + k as f32 * 0.5, 0.0, -2.0]);
        }
        for k in 1..10 {
            raw.push([1.0, 0.0, -2.0 + k as f32 * 0.5]);
        }
        let poses = cinematic_walk_poses(&raw, &support, 1.6, 3.55, 80.0, 0.0, None);
        assert!(poses.len() > 100);
        let max_step = max_frame_yaw_step(&poses, 3.55, 24.0);
        assert!(
            max_step <= WALK_YAW_RATE_LIMIT / 24.0 * 1.35,
            "camera yaw turn too harsh: {:.3} rad/frame (limit {:.3})",
            max_step,
            WALK_YAW_RATE_LIMIT / 24.0
        );
        // Dense sample angular rate is bounded by the named rate limit.
        for pair in poses.windows(2) {
            let ds = (pair[1].position[0] - pair[0].position[0])
                .hypot(pair[1].position[2] - pair[0].position[2]);
            if ds > 1.0e-4 {
                let dt = (ds / 3.55).max(1.0e-4);
                let rate = wrap_angle(pair[1].yaw - pair[0].yaw).abs() / dt;
                assert!(
                    rate <= WALK_YAW_RATE_LIMIT * 1.25,
                    "angular rate {rate:.2} exceeds cinematic limit"
                );
            }
        }
        // Smoothed positions stay on the walkable support and eye height is
        // consistent (no vertical stair-step jump along the flat floor).
        for pose in &poses {
            assert!(support.walkable_at(pose.position[0], pose.position[2]));
            assert!((pose.position[1] - 1.6).abs() < 0.02);
            assert!(pose.pitch.abs() < 1.0e-5);
        }
    }

    #[test]
    fn cinematic_walk_lookahead_stays_in_line_of_sight_around_corner() {
        let (width, height, cell) = (60usize, 60usize, 0.25f32);
        let mut support = crate::nav::FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell,
            width,
            height,
            ground: vec![Some(0.0); width * height],
            walkable: vec![false; width * height],
            blocked: vec![true; width * height],
            floor_y: 0.0,
            down_y: -1.0,
            spawn: [0.0; 3],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        };
        for iz in 0..height {
            for ix in 0..width {
                let x = (ix as f32 + 0.5) * cell;
                let z = (iz as f32 + 0.5) * cell;
                let free = (z >= 1.5 && z <= 2.5 && x >= 0.5 && x <= 8.5)
                    || (x >= 7.5 && x <= 8.5 && z >= 1.5 && z <= 8.5);
                let index = iz * width + ix;
                support.walkable[index] = free;
                support.blocked[index] = !free;
            }
        }
        let mut raw = Vec::new();
        for k in 0..=28 {
            raw.push([1.0 + k as f32 * 0.25, 0.0, 2.125]);
        }
        for k in 1..=24 {
            raw.push([8.125, 0.0, 2.125 + k as f32 * 0.25]);
        }
        let poses = cinematic_walk_poses(&raw, &support, 1.6, 6.5, 80.0, 0.0, None);
        let near_corner: Vec<_> = poses
            .iter()
            .filter(|pose| pose.position[0] >= 6.75 && pose.position[0] <= 7.6 && pose.position[2] <= 2.6)
            .collect();
        assert!(!near_corner.is_empty(), "poses should traverse the corner approach");
        for pose in &near_corner {
            let yaw = wrap_angle(pose.yaw);
            assert!(
                (yaw - std::f32::consts::FRAC_PI_2).abs() < 0.22,
                "lookahead aimed through the blocked corner: yaw {yaw:.3} at {:?}",
                pose.position
            );
            assert!(support.walkable_at(pose.position[0], pose.position[2]));
        }
    }

    #[test]
    fn route_fallback_blends_from_exact_observed_start() {
        use rheo_dzog_render::room::RoomCamera;
        let first = ObservedView {
            name: "first".into(),
            position: [0.0, 0.864, 0.0],
            yaw: 1.719,
            pitch: 0.025,
            fov_deg: 58.7,
            roll: 0.0,
            width: 0,
            height: 0,
            rgba: Vec::new(),
            depth_width: 0,
            depth_height: 0,
            depth: Vec::new(),
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        };
        let base_yaw = 0.25f32;
        let mut poses: Vec<RoomCamera> = (0..90)
            .map(|k| RoomCamera {
                position: [0.8 + k as f32 * 0.1, 0.396, -0.12],
                yaw: base_yaw,
                pitch: 0.0,
                fov_deg: 60.0,
            })
            .collect();
        let route_start = poses[0].position;
        blend_route_observed_start(&mut poses, Some(&first), 5.0);
        assert_eq!(poses[0].position, first.position);
        assert!((poses[0].yaw - first.yaw).abs() < 1.0e-6);
        assert!((poses[0].pitch - first.pitch).abs() < 1.0e-6);
        assert!((poses[0].fov_deg - first.fov_deg).abs() < 1.0e-6);
        let mut max_step = 0.0f32;
        for pair in poses.windows(2) {
            let d = [
                pair[1].position[0] - pair[0].position[0],
                pair[1].position[1] - pair[0].position[1],
                pair[1].position[2] - pair[0].position[2],
            ];
            max_step = max_step.max(d[0].hypot(d[1]).hypot(d[2]));
        }
        // 0.1 m spine steps plus the decaying start offset stay well below a
        // visible pop (the support-walk test uses 0.12 at a slower speed).
        assert!(max_step < 0.20, "observed intro popped: {max_step}");
        // Past the intro arc the route spine pose is exact again.
        let end = poses.last().unwrap();
        assert!((end.position[0] - (route_start[0] + 89.0 * 0.1)).abs() < 1.0e-4);
        assert!((end.position[1] - route_start[1]).abs() < 1.0e-4);
        assert!((end.position[2] - route_start[2]).abs() < 1.0e-4);
        assert!((end.yaw - base_yaw).abs() < 1.0e-4);
        assert!(end.pitch.abs() < 1.0e-4);
        assert!((end.fov_deg - 60.0).abs() < 1.0e-4);
    }

    #[test]
    fn cinematic_walk_blends_observed_first_view_without_a_pop() {
        let support = flat_support(80, 80, 0.5);
        let raw: Vec<[f32; 3]> = (0..30)
            .map(|k| [k as f32 * 0.25, 0.0, 0.0])
            .collect();
        let first = ObservedView {
            name: "first".into(),
            position: [0.0, 2.05, 0.0],
            yaw: 0.35,
            pitch: 0.12,
            fov_deg: 66.4,
            roll: 0.0,
            width: 0,
            height: 0,
            rgba: Vec::new(),
            depth_width: 0,
            depth_height: 0,
            depth: Vec::new(),
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        };
        let poses = cinematic_walk_poses(&raw, &support, 1.6, 3.55, 66.4, 0.0, Some(&first));
        assert!(poses.len() > 30);
        // Frame 0 is the exact observed view (no pop at clip start).
        assert_eq!(poses[0].position, first.position);
        assert!((poses[0].yaw - first.yaw).abs() < 1.0e-5);
        assert!((poses[0].pitch - first.pitch).abs() < 1.0e-5);
        // The intro blends pitch to level and position to the constant-eye
        // walk height without any large single-step jump.
        let mut max_pitch_step = 0.0f32;
        let mut max_pos_step = 0.0f32;
        for pair in poses.windows(2) {
            max_pitch_step = max_pitch_step.max((pair[1].pitch - pair[0].pitch).abs());
            max_pos_step = max_pos_step.max(
                (pair[1].position[0] - pair[0].position[0])
                    .hypot(pair[1].position[1] - pair[0].position[1])
                    .hypot(pair[1].position[2] - pair[0].position[2]),
            );
        }
        assert!(max_pitch_step < 0.02, "pitch popped: {max_pitch_step}");
        assert!(max_pos_step < 0.12, "position popped: {max_pos_step}");
        assert!(poses.last().unwrap().pitch.abs() < 1.0e-4);
        assert!((poses.last().unwrap().position[1] - 1.6).abs() < 0.05);
    }
}

#[cfg(test)]
mod typed_config_behavior_tests {
    use super::*;
    use crate::config::{ActorConfig, DiagnosticConfig, FacetConfig, RunConfig};

    #[test]
    fn typed_config_drives_facets_sun_and_camera_without_env_reads() {
        let facet_scene = serde_json::json!({
            "program": {
                "facets": [
                    {"normal": [1.0, 0.0, 0.0], "offset": 0.5, "bounds": [-2.0, 2.0, -2.0, 2.0]},
                    {"normal": [0.0, 1.0, 0.0], "offset": 0.5, "bounds": [-2.0, 2.0, -2.0, 2.0]}
                ]
            }
        });
        let scene_json = br#"{
            "room": {"min": [-6.0, 0.0, -6.0], "max": [6.0, 3.0, 6.0]},
            "camera": {"position": [0.0, 1.6, 4.0], "yaw": 0.0, "pitch": 0.0, "fov_deg": 60.0},
            "sky": {}
        }"#;
        crate::config::with_env_switches(
            &[
                ("RHEO_NO_FACETS", "1"),
                ("RHEO_DEBUG_FACETS", "1"),
                ("RHEO_FACETS_MAX", "1"),
                ("RHEO_SUN_DIR", "1,0,0"),
                ("RHEO_SUN_AZ", "0"),
                ("RHEO_SUN_ALT", "0"),
                ("RHEO_CAMERA_Y", "9.5"),
            ],
            || {
                // Typed facet values drive the facet plane set; the conflicting
                // environment switches above are not consulted.
                let all = facets_from_scene(&facet_scene, &FacetConfig::default());
                assert_eq!(all.len(), 2);
                let limited = facets_from_scene(
                    &facet_scene,
                    &FacetConfig {
                        max: Some(1),
                        ..Default::default()
                    },
                );
                assert_eq!(limited.len(), 1);
                let disabled = facets_from_scene(
                    &facet_scene,
                    &FacetConfig {
                        no_facets: Some(true),
                        ..Default::default()
                    },
                );
                assert!(disabled.is_empty());

                // Typed sun override drives the sky, not RHEO_SUN_*.
                let mut config = RunConfig::default();
                config.diagnostic = DiagnosticConfig {
                    sun_az: Some(90.0),
                    sun_alt: Some(0.0),
                    ..Default::default()
                };
                let scene = parse_scene_with_config(scene_json, &config).expect("scene");
                let sky = scene.sky.expect("sky");
                assert!(sky.sun_direction[0].abs() < 1.0e-5, "{:?}", sky.sun_direction);
                assert!(sky.sun_direction[1].abs() < 1.0e-5, "{:?}", sky.sun_direction);
                assert!(
                    (sky.sun_direction[2] - 1.0).abs() < 1.0e-5,
                    "{:?}",
                    sky.sun_direction
                );
                let mut dir_config = RunConfig::default();
                dir_config.diagnostic.sun_dir = Some([0.0, 1.0, 0.0]);
                let scene =
                    parse_scene_with_config(scene_json, &dir_config).expect("scene");
                assert_eq!(scene.sky.unwrap().sun_direction, [0.0, 1.0, 0.0]);

                // Typed actor camera height drives the first-person observer;
                // the conflicting RHEO_CAMERA_Y above is not consulted.
                let actor = SessionActor {
                    position: [0.0, 0.0, 0.0],
                    yaw: 0.0,
                    radius: 0.3,
                    distance: 0.0,
                    speed: 0.0,
                };
                let scene = parse_scene_with_config(scene_json, &RunConfig::default())
                    .expect("scene");
                let camera = actor.first_person_camera_with_config(
                    &scene,
                    &ActorConfig {
                        camera_y: Some(2.25),
                        ..Default::default()
                    },
                );
                assert!((camera.position[1] - 2.25).abs() < 1.0e-5);
                let default_camera =
                    actor.first_person_camera_with_config(&scene, &ActorConfig::default());
                assert!(
                    (default_camera.position[1] - 1.6).abs() < 1.0e-5,
                    "env camera height leaked into typed path: {}",
                    default_camera.position[1]
                );
            },
        );
    }

    #[test]
    fn holon_support_uses_pack_floor_and_keeps_gap_unwalkable() {
        let bundle_path =
            std::path::Path::new("/mnt/storage/opencode/world_build/q2_x5_scan/unfolded.lvl");
        let Ok(bundle) = std::fs::read(bundle_path) else {
            return;
        };
        let Ok(pack_bytes) = read_section(&bundle, "holon") else {
            return;
        };
        let pack = rheo_dzog::holon::HolonPack::from_bytes(&pack_bytes)
            .expect("scan bundle holon pack decodes");
        let mut support = crate::nav::FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell: 0.1,
            width: 1,
            height: 1,
            ground: vec![Some(0.0)],
            walkable: vec![true],
            blocked: vec![false],
            floor_y: -0.711034,
            down_y: -1.0,
            spawn: [0.0, 0.0, 0.0],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        };
        apply_holon_support(&pack, &mut support, -0.711034).expect("apply holon support");
        let ix = ((-1.4375 - support.min_x) / support.cell).floor() as usize;
        let iz = ((2.65625 - support.min_z) / support.cell).floor() as usize;
        let index = iz * support.width + ix;
        assert!(
            support.ground[index].is_none(),
            "gap outside the floor footprint must not get synthetic ground"
        );
        assert!(
            support.nearest_walkable(0.0, 0.0).is_some(),
            "observed start should remain on a real floor cell"
        );
    }

    #[test]
    fn planar_chart_learns_scroll_flow_and_predicts_next_clock() {
        let width = 320usize;
        let height = 180usize;
        let extra = 320usize;
        let mut views = Vec::new();
        for frame in 0..6usize {
            let shift = frame * 12;
            let mut rgba = vec![0u8; width * height * 4];
            for y in 0..height {
                for x in 0..width {
                    let sx = x + shift;
                    let dst = (y * width + x) * 4;
                    if sx < width + extra {
                        // High-contrast deterministic strip shifted left by 12 px
                        // per observed clock; rows below 70% are observer HUD.
                        let value = if y < height * 7 / 10 {
                            let cell = ((sx / 13) * 3 + (y / 11) * 5) % 7;
                            let streak = if (sx + 2 * y) % 29 < 4 { 90 } else { 0 };
                            (40 + cell * 28 + streak).min(255) as u8
                        } else {
                            12
                        };
                        rgba[dst] = value;
                        rgba[dst + 1] = value.wrapping_mul(3).wrapping_add(40);
                        rgba[dst + 2] = value / 2;
                        rgba[dst + 3] = if y < height * 82 / 100 { 255 } else { 0 };
                    }
                }
            }
            views.push(ObservedView {
                name: format!("{frame:04}"),
                position: [0.0; 3],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 60.0,
                roll: 0.0,
                width,
                height,
                rgba,
                depth_width: 32,
                depth_height: 18,
                depth: vec![1.0; 32 * 18],
                excitation: Vec::new(),
                excitation_width: 0,
                excitation_height: 0,
            });
        }
        let chart = PlanarChart::build(&views).expect("planar chart");
        for (frame, offset) in chart.offsets.iter().enumerate() {
            let expected = -(frame as f32) * 12.0;
            assert!(
                (offset[0] - expected).abs() <= 1.2,
                "frame {frame} offset {} should track {expected}",
                offset[0]
            );
        }
        assert!(chart.spatial_chart, "scroll union is a spatial chart");
        assert!(
            (chart.flow_step[0] + 12.0).abs() <= 1.5,
            "next-clock flow {} should predict about -12 px",
            chart.flow_step[0]
        );
        // A chart projection covers the expanded union with observed views.
        let mut out = vec![0u8; 64 * 36 * 4];
        chart.render_chart(&views, 0, [chart.width as f32 * 0.5 + 24.0,
            chart.height as f32 * 0.5], 1.0, &mut out, 64, 36);
        assert!(out.iter().any(|&v| v != 0));
    }

    #[test]
    fn motif_planar_chart_synthesizes_generated_sweep() {
        let feature = |class: usize| -> Vec<f64> {
            let rgb = match class {
                0 => [0.1, 0.3, 0.6],
                1 => [0.8, 0.2, 0.1],
                _ => [0.2, 0.8, 0.3],
            };
            let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
            vec![
                rgb[0],
                rgb[1],
                rgb[2],
                luma,
                0.1,
                0.2,
                0.05,
                0.05,
                luma,
                luma,
                luma,
                luma,
            ]
        };
        let mut features = Vec::new();
        for y in 0..2 {
            for x in 0..8 {
                let class = if y == 0 { x % 3 } else { x % 2 };
                features.push(feature(class));
            }
        }
        let config = rheo_dzog::holomovement_bridge::ClosureConfig::for_rank(2).unwrap();
        let extraction = rheo_dzog::holomovement_bridge::extract_motif_charts(
            2,
            [8, 2, 1],
            &features,
            0,
            4,
            3,
            &config,
        )
        .unwrap();
        extraction.validate().unwrap();
        assert!(!extraction.bands.is_empty());
        let motif = MotifPlanarChart::build(&[extraction]).unwrap();
        assert_eq!(motif.fit_width, 8);
        assert_eq!(motif.height, 2);
        let mut first = vec![0u8; 64 * 36 * 4];
        let mut second = vec![0u8; 64 * 36 * 4];
        assert!(motif.render(0.0, &mut first, 64, 36));
        assert!(motif.render(0.5, &mut second, 64, 36));
        assert!(first.iter().any(|&value| value != 0));
        assert_ne!(first, second, "camera motion must unfold new motif columns");
    }
}
