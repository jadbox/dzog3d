//! Windowed RheoPlay front end: winit + wgpu, same relation-derived scene and
//! `RoomRenderer` as the headless shell. Presentation only; no scene pixels are
//! authored here.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::room::{RoomRenderer, RoomScene};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::config::{ResolvedConfig, RunConfig};
use crate::nav::field_walk;
use crate::play::{
    ActionKind, Combat, Control, Interactable, PlayOptions, SessionActor, SessionBot, analog_axis,
    door_block,
};

use crate::scene_runtime::{
    DEFAULT_WALK_SPEED, FIELD_COMPLEX_BOUNCES, FIELD_COMPLEX_RADIUS, FrameClock, GI_DIMS,
    SCENE_WALK_SPEED_SCALE, WINDOW_STREAM_STEP,
};

pub fn run(options: &PlayOptions, authored: RoomScene, config: &ResolvedConfig) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|error| format!("event loop: {error}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        state: None,
        options: options.clone(),
        authored,
        config: config.clone(),
        started: Instant::now(),
        close_deadline: config
            .config
            .window
            .close_ms
            .map(std::time::Duration::from_millis),
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| format!("event loop: {error}"))
}

struct App {
    state: Option<WindowState>,
    options: PlayOptions,
    authored: RoomScene,
    config: ResolvedConfig,
    started: Instant,
    close_deadline: Option<std::time::Duration>,
}

impl App {
    fn close(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_mut() {
            state.finish_recording();
        }
        // Wayland surface teardown deadlocks in this driver stack; the
        // compositor reclaims the seat after process exit.
        unsafe { libc::_exit(0) };
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            match WindowState::new(event_loop, &self.options, &self.authored, &self.config) {
                Ok(state) => self.state = Some(state),
                Err(error) => {
                    eprintln!("dzog-play window: {error}");
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(event, WindowEvent::CloseRequested | WindowEvent::Destroyed) {
            self.close(event_loop);
            return;
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                if let Err(error) = state.render() {
                    eprintln!("dzog-play window: {error}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if state.picker_open {
                    match event.physical_key {
                        PhysicalKey::Code(KeyCode::ArrowUp) if pressed => {
                            state.picker_index = state.picker_index.saturating_sub(1);
                        }
                        PhysicalKey::Code(KeyCode::ArrowDown) if pressed => {
                            state.picker_index =
                                (state.picker_index + 1).min(state.bundles.len() - 1);
                        }
                        PhysicalKey::Code(KeyCode::Enter) if pressed => {
                            if let Some(path) = state.bundles.get(state.picker_index).cloned() {
                                match state.load_bundle(&path) {
                                    Ok(()) => {
                                        state.picker_open = false;
                                        state.error = None;
                                    }
                                    Err(error) => state.error = Some(error),
                                }
                            }
                        }
                        PhysicalKey::Code(KeyCode::Escape) if pressed => {
                            state.picker_open = false;
                        }
                        PhysicalKey::Code(KeyCode::KeyB) if pressed => {
                            state.picker_open = false;
                        }
                        _ => {}
                    }
                    state.update_title();
                    return;
                }
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) | PhysicalKey::Code(KeyCode::ArrowUp) => {
                        state.keys.forward = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyS) | PhysicalKey::Code(KeyCode::ArrowDown) => {
                        state.keys.back = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyA) | PhysicalKey::Code(KeyCode::ArrowLeft) => {
                        state.keys.left = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyD) | PhysicalKey::Code(KeyCode::ArrowRight) => {
                        state.keys.right = pressed
                    }
                    PhysicalKey::Code(KeyCode::KeyQ) => state.keys.yaw_left = pressed,
                    PhysicalKey::Code(KeyCode::KeyE) => {
                        if state.session {
                            if pressed
                                && let Some(actor) = state.actor.as_ref()
                                && let Some(interactable) = state
                                    .interactables
                                    .iter_mut()
                                    .find(|interactable| interactable.near(actor))
                            {
                                interactable.apply();
                                state.interactions += 1;
                            }
                        } else {
                            state.keys.yaw_right = pressed;
                        }
                    }
                    PhysicalKey::Code(KeyCode::Space) if pressed => {
                        state.playing = !state.playing;
                        state.update_title();
                    }
                    PhysicalKey::Code(KeyCode::KeyR) if pressed => {
                        state.toggle_recording();
                    }
                    PhysicalKey::Code(KeyCode::KeyV) if pressed => {
                        state.first_person = !state.first_person;
                    }
                    PhysicalKey::Code(KeyCode::KeyX) if pressed => {
                        if let (Some(combat), Some(actor)) =
                            (state.combat.as_mut(), state.actor.as_ref())
                        {
                            combat.attack(actor);
                        }
                    }
                    PhysicalKey::Code(KeyCode::Digit1) if pressed => {
                        if let Some(combat) = state.combat.as_mut() {
                            combat.select_weapon(0);
                        }
                    }
                    PhysicalKey::Code(KeyCode::Digit2) if pressed => {
                        if let Some(combat) = state.combat.as_mut() {
                            combat.select_weapon(1);
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyG) if pressed => {
                        if let (Some(combat), Some(actor)) =
                            (state.combat.as_mut(), state.actor.as_ref())
                        {
                            combat.fire(actor);
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyB) if pressed => {
                        state.picker_open = true;
                        state.update_title();
                    }
                    PhysicalKey::Code(KeyCode::KeyF) if pressed => {
                        state.scene.camera = state.authored.camera.clone();
                        if let Some(first) = state.observed.views.first() {
                            state.scene.camera.position = first.position;
                            state.scene.camera.yaw = first.yaw;
                            state.scene.camera.pitch = first.pitch;
                            state.scene.camera.fov_deg = first.fov_deg;
                        }
                        if state.session {
                            state.actor = Some(SessionActor::spawn(&state.authored));
                            state.interactables = Interactable::spawn_all(&state.authored);
                            state.interactions = 0;
                            state.bot = state
                                .session
                                .then(|| SessionBot::new(state.interactables.len()));
                            if let Some(combat) = state.combat.as_ref() {
                                state.combat = Some(if combat.projectile {
                                    Combat::projectile(&state.authored)
                                } else {
                                    Combat::new(&state.authored)
                                });
                            }
                        }
                    }
                    PhysicalKey::Code(KeyCode::Escape) => {
                        self.close(event_loop);
                        return;
                    }
                    _ => {}
                }
            }
            WindowEvent::MouseInput {
                state: btn_state, ..
            } => {
                state.mouse_look = btn_state == ElementState::Pressed;
            }
            WindowEvent::Focused(false) => {
                state.keys = Keys::default();
                state.mouse_look = false;
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        if let DeviceEvent::MouseMotion { delta } = event {
            if !state.mouse_look {
                return;
            }
            if state.session {
                state.mouse_turn += delta.0 as f32 * 0.0025;
            } else {
                state.scene.camera.yaw += delta.0 as f32 * 0.0025;
                state.scene.camera.pitch =
                    (state.scene.camera.pitch - delta.1 as f32 * 0.0025).clamp(-1.3, 1.3);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(millis) = self.close_deadline
            && self.started.elapsed() >= millis
        {
            self.close(event_loop);
            return;
        }
        if let Some(state) = self.state.as_ref() {
            if state.finished {
                self.close(event_loop);
                return;
            }
            state.window.request_redraw();
        }
    }
}

fn log_runtime_diagnostics(runtime: &crate::scene_runtime::SceneRuntime) {
    if let Some(diagnostics) = runtime.route_closure_diagnostics() {
        if let (Some(route), Some(closure)) = (
            diagnostics.get("route"),
            diagnostics.get("closure"),
        ) {
            eprintln!(
                "window route: {} stops across {}/{} biome regions, {} portals, {} features, digest {}",
                route["stops"],
                route["distinct_regions"],
                route["biome_regions"],
                route["portals"],
                route["features"],
                route["digest"].as_str().unwrap_or("").chars().take(12).collect::<String>(),
            );
            eprintln!(
                "window closure: {} chambers, {} edges, {} branches, {} loops, digest {}",
                closure["chambers"],
                closure["edges"],
                closure["branches"],
                closure["loops"],
                closure["digest"].as_str().unwrap_or("").chars().take(12).collect::<String>(),
            );
        }
    }
}

#[derive(Default)]
struct Keys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    yaw_left: bool,
    yaw_right: bool,
}

struct WindowState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: RoomRenderer,
    complex: FieldComplex,
    authored: RoomScene,
    /// The full authored world when the scene is larger than the renderer's
    /// arrays; `authored` is the resident window on it.
    world_scene: Option<RoomScene>,
    scene: RoomScene,
    bundle: PathBuf,
    bundles: Vec<PathBuf>,
    picker_open: bool,
    picker_index: usize,
    error: Option<String>,
    script: bool,
    script_frame: u32,
    keys: Keys,
    actor: Option<SessionActor>,
    /// The one field support (measured floor/eye, walkable, blocked), shared
    /// with the headless walk. None falls back to the seed actor.
    support: Option<(crate::nav::FieldSupport, f32)>,
    observed: crate::play::ObservedField,
    observed_gpu: Option<ObservedGpu>,
    gpu_observed_frames: u32,
    observed_hidden: bool,
    handoff: crate::scene_runtime::ObservedHandoff,
    started: std::time::Instant,
    clock: FrameClock,
    /// One runtime process channel (world + observer-attached/free layers).
    processes: crate::process_runtime::ProcessTimeline,
    runtime_layers: crate::presentation::RuntimeLayerIds,
    /// Resolved config for the resident bundle; refreshed when the picker
    /// switches bundles.
    resolved_config: ResolvedConfig,
    params: Option<PathBuf>,
    cli_config: RunConfig,
    style: Option<crate::play::StyleData>,
    billboards_uploaded: bool,
    billboard_taken: Vec<[f32; 3]>,
    carrier: crate::scene_runtime::ObservedCarrier,
    carrier_dispatch: rheo_dzog_render::room::RoomSurfaceDispatch,
    walk_speed: f32,
    walk_speed_override: Option<f32>,
    stream_step: Option<f32>,
    stream_min_z: f32,
    stream_offset: f32,
    stream_pack: Option<Arc<rheo_dzog::holon::HolonPack>>,
    stream_path: Vec<[f32; 3]>,
    stream_waypoint: usize,
    /// Seed/options/carriers retained so a stream slide re-unfolds the same
    /// world-fixed Holon window as headless instead of shifting stale packs.
    seed: Option<rheo_dzog::implicate::ImplicateSeed>,
    field_texture: Option<crate::play::FieldTextureUpload>,
    carrier_records: Vec<rheo_dzog_render::surface_query::SurfaceCarrierRecord>,
    walk_cell: f32,
    scene_floor: f32,
    /// Decoded density grid for camera collision and renderer upload. One
    /// shared decoder with the headless carrier.
    density_grid: Option<crate::scene_runtime::DensityGrid>,
    /// Fused-surface collision (exact triangles); None without a mesh.
    mesh_collider: Option<MeshCollider>,
    /// Seed frame scale (world units per evidence metre), when the bundle
    /// carries one. This is also the GPU warp's depth gauge: witness depth
    /// is in evidence metres, hit distances are in world units.
    frame_scale: Option<f32>,
    /// Mesh carrier present: witness-warp appearance is wired per frame.
    witness_mesh: bool,
    interactables: Vec<Interactable>,
    interactions: u32,
    bot: Option<SessionBot>,
    combat: Option<Combat>,
    gamepad: Option<gilrs::Gilrs>,
    pad: Control,
    mouse_turn: f32,
    /// Mouse-look is drag-look only: held while a button is down. Ungated
    /// motion turned the camera whenever the cursor crossed the window
    /// (reported as the view spinning on its own).
    mouse_look: bool,
    session: bool,
    first_person: bool,
    playing: bool,
    recording: bool,
    record_dir: Option<PathBuf>,
    record_video: Option<PathBuf>,
    frame_index: u32,
    record_limit: u32,
    finished: bool,
    /// Control protocol (headless parity): a JSON file named by RHEO_CONTROL
    /// carries {pose, shot, quit}; read only when it changes.
    control_path: Option<PathBuf>,
    control_last: String,
    pend_shot: Option<String>,
    readback: wgpu::Buffer,
    padded: u32,
    _instance: wgpu::Instance,
}

/// One panel window of an authored world. The pavilion is a repeated court
/// family; the renderer's arrays are fixed, so the band follows the walker
/// and the long floor/wall panels are clipped to it. Geometry is the same
/// world at every window: only the resident slab changes.
fn cull_scene(scene: &RoomScene, center_z: f32, ahead: f32, behind: f32) -> RoomScene {
    let lo = center_z - ahead;
    let hi = center_z + behind;
    let mut out = scene.clone();
    out.panels.retain_mut(|panel| {
        if panel.max[2] < lo || panel.min[2] > hi {
            return false;
        }
        panel.min[2] = panel.min[2].max(lo);
        panel.max[2] = panel.max[2].min(hi);
        panel.max[2] - panel.min[2] > 1e-4
    });
    out.capsules.retain(|capsule| {
        let z = 0.5 * (capsule.a[2] + capsule.b[2]);
        z >= center_z - behind.max(10.0) && z <= center_z + behind.max(10.0)
            && (capsule.a[2] - capsule.b[2]).abs() <= 8.0
    });
    out.capsules.truncate(1000);
    out.spheres.retain(|sphere| {
        sphere.center[2] >= center_z - 12.0
            && sphere.center[2] <= center_z + 12.0
            && sphere.radius <= 3.0
    });
    out.spheres.truncate(500);
    out.lights.retain(|light| {
        light.position[2] >= lo - 8.0 && light.position[2] <= hi + 8.0
    });
    out.room_min[2] = lo;
    out.room_max[2] = hi;
    // One open volume per resident band: world sectors/portals that span the
    // full authored world are no longer valid on a slab.
    out.sectors.clear();
    out.portals.clear();
    out.side_room = None;
    out.portal = None;
    out.terrain = None;
    out
}


/// Auto-walk goal. `RHEOPLAY_AUTOWALK_ZIGZAG` targets alternating lanes at the
/// court entry so the actor exercises x and z together, not one corridor.
fn autowalk_goal(
    actor: [f32; 3],
    spawn_x: f32,
    step: f32,
    frame_index: u32,
    autowalk: &crate::config::AutowalkConfig,
) -> [f32; 3] {
    let x = if autowalk.zigzag == Some(true) {
        // The lane half-width is a walk parameter: a court with a stair tower
        // must place both lanes on treads, not on the eroded wall margin.
        let lane = autowalk.lane.unwrap_or(2.5).abs();
        let side = if (frame_index / 120) % 2 == 0 { lane } else { -lane };
        spawn_x + side
    } else {
        actor[0]
    };
    [x, actor[1], actor[2] - step]
}
/// Diagnostic: count the observed triangles that entered the glass path.
fn glass_debug(label: &str, scene: &RoomScene, debug: bool) {
    if !debug {
        return;
    }
    if let Some(observed) = scene.observed.as_ref() {
        let glass = observed.triangles.iter().filter(|t| t.p2[3] <= -1.5).count();
        let water = observed.triangles.iter().filter(|t| t.p0[3] > 0.5).count();
        let medium = observed
            .synthetic
            .iter()
            .filter(|material| material.transmission > 0.0)
            .count();
        let max = observed
            .synthetic
            .iter()
            .map(|material| material.transmission)
            .fold(0.0f32, f32::max);
        eprintln!(
            "glass debug {label}: tris {} glass {} water {} medium slots {} max transmission {:.2} caustic charts {} enabled {}",
            observed.triangles.len(),
            glass,
            water,
            medium,
            max,
            observed.caustic.len(),
            scene.options.caustics
        );
        for chart in observed.caustic.iter().take(2) {
            let peak = chart
                .caustic
                .iter()
                .map(|value| value[0].max(value[1]).max(value[2]))
                .fold(0.0f32, f32::max);
            let mean = chart
                .caustic
                .iter()
                .map(|value| (value[0] + value[1] + value[2]) / 3.0)
                .sum::<f32>()
                / chart.caustic.len().max(1) as f32;
            eprintln!(
                "caustic chart: plane {:.2} receiver {:.2} bounds [{:.1},{:.1}]..[{:.1},{:.1}] wave {:.2}/{:.3} peak {:.3} mean {:.3} lights {}",
                chart.plane_y,
                chart.receiver_y,
                chart.min[0],
                chart.min[2],
                chart.max[0],
                chart.max[2],
                chart.wave_amplitude,
                chart.wave_frequency,
                peak,
                mean,
                chart.lights.len()
            );
        }
    } else {
        eprintln!("glass debug {label}: no observed geometry");
    }
}

/// Mesh collision: uniform-grid hash over the fused surface triangles.
/// The density grid is sparse where the splat is thin (camera clipped
/// into pillars, out/958 frames 3-4); the mesh is the actual surface, so
/// collision against it needs no threshold tuning.
struct MeshCollider {
    tris: Vec<[[f32; 3]; 3]>,
    grid: std::collections::HashMap<(i32, i32, i32), Vec<u32>>,
    cell: f32,
}

impl MeshCollider {
    fn build(geo: &rheo_dzog_render::room::ObservedGeometry) -> Self {
        let cell = 0.15f32;
        let mut tris = Vec::with_capacity(geo.triangles.len());
        let mut grid: std::collections::HashMap<(i32, i32, i32), Vec<u32>> =
            std::collections::HashMap::new();
        for (i, t) in geo.triangles.iter().enumerate() {
            let tri = [
                [t.p0[0], t.p0[1], t.p0[2]],
                [t.p1[0], t.p1[1], t.p1[2]],
                [t.p2[0], t.p2[1], t.p2[2]],
            ];
            // A zero-area triangle makes the closest-point law divide by
            // zero; the pipeline's contact surface can contain a few. Skip
            // them: they enclose no volume to collide with.
            let e1 = [
                tri[1][0] - tri[0][0],
                tri[1][1] - tri[0][1],
                tri[1][2] - tri[0][2],
            ];
            let e2 = [
                tri[2][0] - tri[0][0],
                tri[2][1] - tri[0][1],
                tri[2][2] - tri[0][2],
            ];
            let cr = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            if cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2] < 1.0e-14 {
                continue;
            }
            let lo = [
                tri.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min),
                tri.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min),
                tri.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min),
            ];
            let hi = [
                tri.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max),
                tri.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max),
                tri.iter().map(|p| p[2]).fold(f32::NEG_INFINITY, f32::max),
            ];
            let a = [
                (lo[0] / cell).floor() as i32,
                (lo[1] / cell).floor() as i32,
                (lo[2] / cell).floor() as i32,
            ];
            let b = [
                (hi[0] / cell).floor() as i32,
                (hi[1] / cell).floor() as i32,
                (hi[2] / cell).floor() as i32,
            ];
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        grid.entry((x, y, z)).or_default().push(i as u32);
                    }
                }
            }
            tris.push(tri);
        }
        Self { tris, grid, cell }
    }

    /// Push `pos` out of every triangle within `radius`, horizontally
    /// only (two relaxation passes; closest-point-on-triangle, Ericson).
    /// Eye height is the observed views' business (room clamp), not the
    /// collider's: a spherical pushout fights floor/roof clearance in
    /// covered walkways and drags the camera off its measured height.
    fn push_out(&self, pos: &mut [f32; 3], radius: f32) {
        for _ in 0..2 {
            let lo = [
                ((pos[0] - radius) / self.cell).floor() as i32,
                ((pos[1] - radius) / self.cell).floor() as i32,
                ((pos[2] - radius) / self.cell).floor() as i32,
            ];
            let hi = [
                ((pos[0] + radius) / self.cell).floor() as i32,
                ((pos[1] + radius) / self.cell).floor() as i32,
                ((pos[2] + radius) / self.cell).floor() as i32,
            ];
            let mut best: Option<([f32; 3], f32)> = None;
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        let Some(ids) = self.grid.get(&(x, y, z)) else {
                            continue;
                        };
                        for &id in ids {
                            let tri = &self.tris[id as usize];
                            let c = closest_point_on_triangle(*pos, tri[0], tri[1], tri[2]);
                            let d3 = (pos[0] - c[0]).powi(2)
                                + (pos[1] - c[1]).powi(2)
                                + (pos[2] - c[2]).powi(2);
                            if d3 >= radius * radius {
                                continue;
                            }
                            let hd2 = (pos[0] - c[0]).powi(2) + (pos[2] - c[2]).powi(2);
                            // Wall-like contact only: floor/roof triangles
                            // sit above/below the eye (|dy| dominates) and
                            // must not shove the camera sideways.
                            let dy = (pos[1] - c[1]).abs();
                            if dy * dy >= hd2 {
                                continue;
                            }
                            if best.is_none_or(|(_, bd)| hd2 < bd) {
                                best = Some((c, hd2));
                            }
                        }
                    }
                }
            }
            let Some((c, _)) = best else { return };
            // Horizontal distance only: a triangle directly overhead or
            // underfoot must not shove the eye off its measured height.
            let dx = pos[0] - c[0];
            let dz = pos[2] - c[2];
            let d = (dx * dx + dz * dz).sqrt();
            if d >= radius || d <= 1.0e-7 {
                return;
            }
            let s = (radius - d) / d;
            pos[0] += dx * s;
            pos[2] += dz * s;
        }
    }
}

/// Closest point on triangle abc to p (Ericson, Real-Time Collision Detection 5.1.5).
fn closest_point_on_triangle(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let sub = |u: [f32; 3], v: [f32; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let add = |u: [f32; 3], v: [f32; 3]| [u[0] + v[0], u[1] + v[1], u[2] + v[2]];
    let mul = |u: [f32; 3], s: f32| [u[0] * s, u[1] * s, u[2] * s];
    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return add(a, mul(ab, v));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return add(a, mul(ac, w));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return add(b, mul(sub(c, b), w));
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = va * denom;
    add(a, add(mul(ab, v), mul(ac, w)))
}

impl WindowState {
    fn new(
        event_loop: &ActiveEventLoop,
        options: &PlayOptions,
        authored: &RoomScene,
        run_config: &ResolvedConfig,
    ) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title("RheoPlay")
            .with_inner_size(LogicalSize::new(options.width, options.height));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|error| format!("window: {error}"))?,
        );
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|error| format!("surface: {error}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("no GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog-play window"),
            required_features: if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
                wgpu::Features::PIPELINE_CACHE
            } else {
                wgpu::Features::empty()
            },
            required_limits: adapter.limits(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| format!("no GPU device: {error}"))?;
        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(capabilities.formats[0]);
        let mut config = surface
            .get_default_config(&adapter, options.width.max(1), options.height.max(1))
            .ok_or_else(|| "surface has no default config".to_string())?;
        config.format = format;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let runtime = crate::scene_runtime::window_scene_runtime(
            &options.bundle,
            Some(authored.clone()),
            run_config,
        )?;
        log_runtime_diagnostics(&runtime);
        let (arch_forms, arch_carriers, arch_metrics) =
            runtime.architecture_surface_form_carriers_with_metrics()?;
        let exact_arch = (!arch_carriers.is_empty()).then_some(
            crate::carriers::ExactArchitectureCarriers {
                forms: &arch_forms,
                carriers: &arch_carriers,
            },
        );
        let carrier_records = crate::carriers::runtime_carrier_records(&runtime, exact_arch)?;
        let exact_carrier_records =
            crate::carriers::exact_architecture_carrier_records(&arch_forms, &arch_carriers)?;
        let carrier_dispatch = crate::carriers::build_carrier_dispatch(&carrier_records)?;
        let crate::scene_runtime::SceneRuntime {
            scene: _,
            observed,
            mesh: mesh_carrier,
            density,
            support: runtime_support,
            field_texture,
            seed,
            frame_scale,
            carrier,
            config: _,
            walk_cell,
            bundle: _,
            scene_floor,
            scene_floor_source: _,
            processes: process_timeline,
        } = runtime;
        let (gi_dims, optics_dims, scatter_dims, local_dims) =
            crate::scene_runtime::render_dims_for(&run_config.config.render);
        let mut renderer = RoomRenderer::new_sparse(
            &device,
            &queue,
            format,
            gi_dims,
            optics_dims,
            scatter_dims,
            local_dims,
        )?;
        // A fused mesh section (`evidence/mesh`) is world geometry: coherent
        // from any angle. When present it replaces both the density march
        // and the GPU witness warp, which fit observed views and melt off
        // them (measured: window W-walk clean at spawn, melted by x=1.0).
        let applied_carrier = crate::scene_runtime::apply_common_presentation(
            &mut renderer,
            &queue,
            carrier,
            &observed,
            field_texture.as_ref(),
            &run_config.config.carrier,
        );
        renderer
            .upload_surface_carrier_dispatch(&queue, &carrier_dispatch)
            .map_err(|error| format!("window surface carriers: {error}"))?;
        if !exact_carrier_records.is_empty() {
            renderer
                .update_surface_carriers_atomic(&queue, &exact_carrier_records)
                .map_err(|error| format!("window exact carriers: {error}"))?;
        }
        if !arch_carriers.is_empty() {
            let axis = observed
                .views
                .first()
                .map(|view| [view.yaw.sin(), view.yaw.cos()])
                .unwrap_or([0.0, 1.0]);
            renderer.set_architecture_axis(&queue, axis);
            renderer.set_architecture_metrics(
                &queue,
                [
                    arch_metrics.floor_y,
                    arch_metrics.ceil_y,
                    arch_metrics.half_w,
                    if arch_metrics.has_ceiling { 1.0 } else { 0.0 },
                    arch_metrics.u_center,
                    arch_metrics.v_stage,
                    arch_metrics.pitch,
                    arch_metrics.lamp_y_offset,
                ],
            );
            renderer
                .set_architecture_triangles_with_surface_forms(
                    &queue,
                    &arch_forms,
                    &arch_carriers,
                )
                .map_err(|error| format!("window architecture carriers: {error}"))?;
        }
        let mesh_geometry = mesh_carrier.map(|carrier| carrier.geometry);
        if mesh_geometry.is_none()
            && let Some(grid) = density.as_ref()
        {
            crate::scene_runtime::upload_runtime_density(
                &mut renderer,
                &device,
                &queue,
                grid,
                "window",
                &run_config.config.density,
            );
        }
        let mut world_scene = None;
        let mut authored_window = None;
        if run_config.config.window.scene_window == Some(true) && authored.panels.len() > 900 {
            world_scene = Some(authored.clone());
            authored_window = Some(cull_scene(authored, authored.camera.position[2], 22.0, 6.0));
            eprintln!(
                "window scene: {} panels of {} resident",
                authored_window.as_ref().map_or(0, |scene| scene.panels.len()),
                authored.panels.len()
            );
        }
        let authored = authored_window.as_ref().unwrap_or(authored);
        let mut complex =
            FieldComplex::from_scene_sections(authored, FIELD_COMPLEX_RADIUS, FIELD_COMPLEX_BOUNCES, GI_DIMS)?;
        complex.update(authored.camera.position, authored.camera.forward(), 64.0);
        complex.flush();
        let mut scene = authored.clone();
        scene.panels.clear();
        scene.spheres.clear();
        scene.capsules.clear();
        // Observed geometry is static. Rebuilding page residency every frame
        // produces temporal flicker on the walls as the camera moves; cache it
        // once, as the breakout reference path does.
        let level_frame = complex.prepare(authored.camera.position);
        scene.observed = Some(complex.observed_geometry_pages(&level_frame));
        glass_debug("load", &scene, run_config.config.window.glass_debug == Some(true));
        let has_mesh = mesh_geometry.is_some();
        if has_mesh {
            renderer.set_display_identity(true);
            scene.options.exposure = 1.0;
        }
        let mesh_collider = mesh_geometry.as_ref().map(MeshCollider::build);
        if let Some(mesh) = mesh_geometry {
            scene.observed = Some(mesh);
        }
        scene.field_charts = complex.field_charts.clone();
        let padded = (config.width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog-play window readback"),
            size: u64::from(padded * config.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let bundle_dir = options
            .bundles
            .clone()
            .or_else(|| options.bundle.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let mut bundles: Vec<PathBuf> = std::fs::read_dir(&bundle_dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "rheob")
            })
            .collect();
        bundles.sort();
        if !bundles.contains(&options.bundle) {
            bundles.insert(0, options.bundle.clone());
        }
        let picker_index = bundles
            .iter()
            .position(|path| path == &options.bundle)
            .unwrap_or(0);
        let style = crate::play::load_style(&options.bundle).ok();
        let support = runtime_support.map(|runtime| (runtime.support, runtime.eye));
        let actor_init = if options.session {
            match support.as_ref() {
                Some((field_support, _)) => Some(SessionActor::spawn_on_support(
                    authored,
                    field_support,
                    authored.camera.yaw,
                )),
                None => Some(SessionActor::spawn(authored)),
            }
        } else {
            None
        };
        let mut initial_stream_path = Vec::new();
        if run_config.config.autowalk.path == Some(true)
            && let (Some((support, _)), Some(actor)) = (support.as_ref(), actor_init.as_ref())
            && let Some(walk) = field_walk(
                support,
                actor.position,
                autowalk_goal(
                    actor.position,
                    support.spawn[0],
                    8.0,
                    0,
                    &run_config.config.autowalk,
                ),
            )
        {
            let mut path = walk.path;
            path.truncate((path.len() + 1) / 2);
            initial_stream_path = path;
        }
        // Witness-warp appearance on the mesh carrier (see play.rs): the same
        // observed-depth carrier decision as the headless path, applied by
        // `apply_common_presentation`.
        let witness_mesh = has_mesh && applied_carrier.witness_warp;
        // Spawn at the first observed view, in its own convention. The
        // authored seed camera sits at eye height in the room frame and
        // looks out of the density grid (measured: uniform grey at spawn
        // headless and window alike, at 876x471 and 640x360).
        let mut scene = scene;
        if let Some(first) = observed.views.first() {
            scene.camera.position = first.position;
            scene.camera.yaw = first.yaw;
            scene.camera.pitch = first.pitch;
            scene.camera.fov_deg = first.fov_deg;
        }
        let density_grid = density;
        let stream_step = run_config
            .config
            .stream
            .step
            .or(run_config.config.stream.scene_step)
            .or_else(|| world_scene.as_ref().map(|_| WINDOW_STREAM_STEP));
        let stream_min_z = run_config.config.stream.min_z.unwrap_or_else(|| {
            if world_scene.is_some() {
                actor_init
                    .as_ref()
                    .map_or(scene.room_min[2] + 0.35, |actor| {
                        actor.position[2] - stream_step.unwrap_or(WINDOW_STREAM_STEP)
                    })
            } else {
                scene.room_min[2] + 0.35
            }
        });
        let stream_pack = scene.options.holon_pack.clone();
        if let Some(pack) = scene.options.holon_pack.as_ref()
            && (pack.dims.iter().any(|dim| *dim as usize > 192) || pack.region_count > 262144)
        {
            eprintln!(
                "window: pack {:?} / {} regions is support-only; render falls back to the scene",
                pack.dims, pack.region_count
            );
            scene.options.holon_pack = None;
        }
        let mut state = Self {
            window,
            surface,
            config,
            device,
            queue,
            renderer,
            complex,
            authored: authored.clone(),
            world_scene,
            scene,
            bundle: options.bundle.clone(),
            bundles,
            picker_open: false,
            picker_index,
            error: None,
            script: run_config.config.window.script.as_deref() == Some("picker"),
            script_frame: 0,
            keys: Keys::default(),
            actor: actor_init,
            support,
            observed,
            observed_gpu: None,
            gpu_observed_frames: 0,
            observed_hidden: false,
            handoff: crate::scene_runtime::ObservedHandoff::default(),
            started: std::time::Instant::now(),
            clock: FrameClock::new(options.fps),
            processes: process_timeline,
            runtime_layers: crate::presentation::RuntimeLayerIds::default(),
            resolved_config: run_config.clone(),
            params: options.params.clone(),
            cli_config: options.cli_config.clone(),
            style: style.clone(),
            billboards_uploaded: false,
            billboard_taken: Vec::new(),
            carrier: applied_carrier,
            carrier_dispatch,
            stream_step,
            stream_min_z,
            stream_offset: 0.0,
            stream_pack,
            stream_path: initial_stream_path,
            stream_waypoint: 0,
            seed,
            field_texture,
            carrier_records,
            walk_cell,
            scene_floor,
            walk_speed: frame_scale
                .map(|scale| SCENE_WALK_SPEED_SCALE * scale)
                .unwrap_or(DEFAULT_WALK_SPEED),
            walk_speed_override: run_config.config.walk.speed,
            density_grid,
            mesh_collider,
            frame_scale,
            witness_mesh,
            interactables: if options.mission {
                Interactable::spawn_mission(
                    authored,
                    &crate::play::load_mission(&options.bundle).unwrap_or_default(),
                )
            } else if options.session && !options.combat {
                Interactable::spawn_all(authored)
            } else {
                Vec::new()
            },
            interactions: 0,
            bot: (options.session && options.bot && !options.mission).then(|| SessionBot::new(3)),
            combat: {
                let mut combat = if options.mission {
                    let mut combat = Combat::projectile(authored);
                    combat.enemy_position = Interactable::mission_layout(authored).enemy;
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
                if let (Some(combat), Some(style)) = (combat.as_mut(), style.as_ref()) {
                    combat.set_style(style.weapons.clone(), style.creature.clone());
                }
                combat
            },
            gamepad: gilrs::Gilrs::new().ok(),
            pad: Control::default(),
            mouse_turn: 0.0,
            mouse_look: false,
            session: options.session,
            first_person: options.first_person || stream_step.is_some(),
            playing: false,
            recording: options.record.is_some() || options.record_video.is_some(),
            record_dir: options.record.clone().or_else(|| {
                options.record_video.as_ref().map(|video| {
                    let mut dir = video.clone().into_os_string();
                    dir.push(".frames");
                    PathBuf::from(dir)
                })
            }),
            record_video: options.record_video.clone(),
            frame_index: 0,
            record_limit: if options.frames > 1 {
                options.frames
            } else {
                120
            },
            finished: false,
            control_path: run_config.config.control.path.clone(),
            control_last: String::new(),
            pend_shot: None,
            readback,
            padded,
            _instance: instance,
        };
        state.ingest_runtime_processes();
        state.upload_runtime_billboards(&[]);
        if run_config.config.diagnostic.warp_debug == Some(true) {
            eprintln!(
                "window spawn: camera pos {:?} yaw {:.3} pitch {:.3} fov {:.2} actor {}",
                state.scene.camera.position,
                state.scene.camera.yaw,
                state.scene.camera.pitch,
                state.scene.camera.fov_deg,
                state.actor.is_some()
            );
        }
        state.update_title();
        if state.world_scene.is_some()
            && let Err(error) = state.rebuild_scene_window()
        {
            eprintln!("window scene warm: {error}");
        }
        Ok(state)
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.padded = (width * 4).div_ceil(256) * 256;
        self.readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog-play window readback"),
            size: u64::from(self.padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.surface.configure(&self.device, &self.config);
    }

    /// Slide the resident panel band to the walker. The world does not move:
    /// the window is one slab of the same authored pavilion.
    fn rebuild_scene_window(&mut self) -> Result<(), String> {
        let Some(world) = self.world_scene.as_ref() else {
            return Ok(());
        };
        let center = self
            .actor
            .as_ref()
            .map(|actor| actor.position[2])
            .unwrap_or(self.scene.camera.position[2]);
        let next = cull_scene(world, center, 22.0, 6.0);
        let (eye, forward) = match (self.actor.as_ref(), self.support.as_ref()) {
            (Some(actor), Some((support, height))) => (
                [
                    actor.position[0],
                    support.floor_y - support.down_y * height,
                    actor.position[2],
                ],
                [actor.yaw.sin(), 0.0, actor.yaw.cos()],
            ),
            _ => (self.scene.camera.position, self.scene.camera.forward()),
        };
        let mut complex = FieldComplex::from_scene_sections(
            &next,
            FIELD_COMPLEX_RADIUS,
            FIELD_COMPLEX_BOUNCES,
            GI_DIMS,
        )?;
        complex.update(eye, forward, 64.0);
        complex.flush();
        let level_frame = complex.prepare(eye);
        let observed = complex.observed_geometry_pages(&level_frame);
        self.scene.observed = Some(observed);
        glass_debug(
            "slide",
            &self.scene,
            self.resolved_config.config.window.glass_debug == Some(true),
        );
        self.scene.field_charts = complex.field_charts.clone();
        self.scene.room_min = next.room_min;
        self.scene.room_max = next.room_max;
        self.authored = next;
        self.complex = complex;
        Ok(())
    }

    fn update_title(&self) {
        let name = self
            .bundle
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("bundle");
        self.window.set_title(&format!(
            "RheoPlay — {name} [{}] [{}]",
            if self.playing { "play" } else { "pause" },
            if self.recording { "recording" } else { "idle" }
        ));
    }

    fn toggle_recording(&mut self) {
        self.recording = !self.recording;
        if self.recording {
            if let Some(dir) = self.record_dir.as_ref() {
                if let Err(error) = std::fs::create_dir_all(dir) {
                    eprintln!("dzog-play record: {error}");
                    self.recording = false;
                }
            } else {
                let dir = std::env::temp_dir().join("dzog-play-record");
                let _ = std::fs::create_dir_all(&dir);
                self.record_dir = Some(dir);
            }
            self.frame_index = 0;
        }
        self.update_title();
    }

    fn density_occupied(&self, pos: [f32; 3]) -> bool {
        self.density_grid
            .as_ref()
            .is_some_and(|grid| grid.occupied_at(pos))
    }

    fn render(&mut self) -> Result<(), String> {
        let autowalk = self.resolved_config.config.autowalk.clone();
        let window_debug = self.resolved_config.config.window.window_debug == Some(true);
        let warp_debug = self.resolved_config.config.diagnostic.warp_debug == Some(true);
        let wasd_script = self.resolved_config.config.control.wasd_script.clone();
        let depth_readback = self.resolved_config.config.window.depth_readback == Some(true);
        if self.script {
            self.script_frame += 1;
            match self.script_frame {
                10 => {
                    self.picker_open = true;
                    eprintln!("rheoplay script: picker open");
                }
                25 => {
                    self.picker_index = self
                        .bundles
                        .iter()
                        .position(|path| path != &self.bundle)
                        .unwrap_or(0);
                    eprintln!("rheoplay script: select {}", self.picker_index);
                }
                40 => {
                    if let Some(path) = self.bundles.get(self.picker_index).cloned() {
                        match self.load_bundle(&path) {
                            Ok(()) => {
                                self.picker_open = false;
                                self.scene.camera.yaw = 0.0;
                                self.scene.camera.position[2] = self.scene.room_max[2] - 0.31;
                                self.keys.forward = true;
                                eprintln!(
                                    "rheoplay script: loaded {} at z {:.2} (wall {:.2})",
                                    path.display(),
                                    self.scene.camera.position[2],
                                    self.scene.room_max[2]
                                );
                            }
                            Err(error) => self.error = Some(error),
                        }
                    }
                }
                55 => {
                    eprintln!(
                        "rheoplay script: final z {:.2}, wall {:.2}",
                        self.scene.camera.position[2], self.scene.room_max[2]
                    );
                    self.finished = true;
                }
                _ => {}
            }
            self.update_title();
        }
        // Control protocol: pose/shot/quit from RHEO_CONTROL (same file the
        // headless record loop reads). Applies before the movement step so a
        // shot names the camera of the frame it captures.
        if let Some(path) = self.control_path.as_deref() {
            if let Ok(text) = std::fs::read_to_string(path) {
                if text != self.control_last {
                    self.control_last = text.clone();
                    if let Ok(command) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(pose) = command.get("pose") {
                            self.scene.camera.position = [
                                pose["position"][0].as_f64().unwrap_or(0.0) as f32,
                                pose["position"][1].as_f64().unwrap_or(0.0) as f32,
                                pose["position"][2].as_f64().unwrap_or(0.0) as f32,
                            ];
                            self.scene.camera.yaw = pose["yaw"].as_f64().unwrap_or(0.0) as f32;
                            self.scene.camera.pitch = pose["pitch"].as_f64().unwrap_or(0.0) as f32;
                            self.scene.camera.fov_deg =
                                pose["fov_deg"].as_f64().unwrap_or(60.0) as f32;
                        }
                        if let Some(shot) = command.get("shot").and_then(|v| v.as_str()) {
                            self.pend_shot = Some(shot.to_string());
                        }
                        if command
                            .get("quit")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false)
                        {
                            self.finished = true;
                        }
                    }
                }
            }
        }
        // One fixed frame clock shared with headless playback: no wall-clock
        // dt nondeterminism between frames or between adapters.
        let dt = self.clock.advance();
        if let Err(error) = self.processes.sync_frame_clock(&self.clock) {
            eprintln!("window process clock: {error}");
        }
        // Walking speed in world units/s (1.4 m/s through the bundle's frame
        // scale, cached at creation; authored scenes keep 2 units/s).
        let walk_speed = self.walk_speed;
        // NOTE: `playing` must never move the camera. It used to auto-yaw
        // 0.25 rad/s, so a click (which toggled it) set the view spinning on
        // its own - reported from the window. The camera moves only from
        // keys, gamepad, scripted Keys, or a control pose.
        if autowalk.enabled == Some(true) {
            self.keys.forward = true;
            if autowalk.path == Some(true) {
                if let (Some(actor), Some((support, _))) =
                    (self.actor.as_mut(), self.support.as_ref())
                {
                    if self.stream_waypoint >= self.stream_path.len()
                        && let Some(walk) = field_walk(
                            support,
                            actor.position,
                            autowalk_goal(
                                actor.position,
                                support.spawn[0],
                                8.0,
                                (self.clock.time() * 30.0) as u32,
                                &autowalk,
                            ),
                        )
                    {
                        let mut path = walk.path;
                        path.truncate((path.len() + 1) / 2);
                        self.stream_path = path;
                        self.stream_waypoint = 0;
                    }
                    while let Some(waypoint) = self.stream_path.get(self.stream_waypoint).copied() {
                        let dx = waypoint[0] - actor.position[0];
                        let dz = waypoint[2] - actor.position[2];
                        if dx.hypot(dz) < 0.35 {
                            self.stream_waypoint += 1;
                            continue;
                        }
                        let yaw = dx.atan2(dz);
                        actor.yaw = yaw;
                        self.scene.camera.yaw = yaw;
                        break;
                    }
                }
            }
            if autowalk.straight != Some(true) {
                self.scene.camera.yaw += 0.0008;
                self.mouse_turn += 0.0012;
            }
        }
        // Scripted WASD (same Keys path as physical input): comma segments
        // key:seconds starting at t=8s (after load), e.g. "w:6,a:2,d:4,s:2".
        // Synthetic OS keys cannot reach a native Wayland window here (no
        // virtual-keyboard protocol), so the schedule drives Keys directly.
        if let Some(spec) = wasd_script.as_deref() {
            let t = self.clock.time();
            let mut acc = 8.0f32;
            self.keys.forward = false;
            self.keys.back = false;
            self.keys.left = false;
            self.keys.right = false;
            self.keys.yaw_left = false;
            self.keys.yaw_right = false;
            for seg in spec.split(',') {
                let Some((k, dur)) = seg.split_once(':') else {
                    continue;
                };
                let Some(dur) = dur.trim().parse::<f32>().ok() else {
                    continue;
                };
                if t >= acc && t < acc + dur {
                    match k.trim() {
                        "w" => self.keys.forward = true,
                        "s" => self.keys.back = true,
                        "a" => self.keys.left = true,
                        "d" => self.keys.right = true,
                        "q" => self.keys.yaw_left = true,
                        "e" => self.keys.yaw_right = true,
                        _ => {}
                    }
                    break;
                }
                acc += dur;
            }
        }
        let forward = [
            self.scene.camera.yaw.sin(),
            0.0,
            self.scene.camera.yaw.cos(),
        ];
        let right = [forward[2], 0.0, -forward[0]];
        let speed = self
            .walk_speed_override
            .map(|value| value * dt)
            .unwrap_or(walk_speed * dt);
        if let Some(gamepad) = self.gamepad.as_mut() {
            while let Some(event) = gamepad.next_event() {
                match event.event {
                    gilrs::EventType::AxisChanged(gilrs::Axis::LeftStickX, value, _) => {
                        self.pad.strafe = analog_axis(value, 0.15);
                    }
                    gilrs::EventType::AxisChanged(gilrs::Axis::LeftStickY, value, _) => {
                        self.pad.forward = -analog_axis(value, 0.15);
                    }
                    gilrs::EventType::AxisChanged(gilrs::Axis::RightStickX, value, _) => {
                        self.pad.turn = analog_axis(value, 0.15);
                    }
                    _ => {}
                }
            }
        }
        if let Some(actor) = self.actor.as_mut() {
            if let Some(bot) = self.bot.as_mut() {
                bot.step(actor, &mut self.interactables, &self.scene, dt);
                self.interactions = bot.interactions;
            } else {
                let move_forward = f32::from(self.keys.forward) - f32::from(self.keys.back);
                let turn = f32::from(self.keys.right) - f32::from(self.keys.left)
                    + f32::from(self.keys.yaw_right)
                    - f32::from(self.keys.yaw_left);
                let control = Control {
                    forward: move_forward + self.pad.forward,
                    strafe: self.pad.strafe,
                    turn: turn + self.pad.turn + self.mouse_turn,
                };
                if let Some((field_support, _)) = self.support.as_ref() {
                    actor.step_control_on_support_config(
                        field_support,
                        control,
                        dt,
                        &self.resolved_config.config.walk,
                    );
                    if self.resolved_config.config.actor.debug == Some(true) {
                        eprintln!("after support step {:?}", actor.position);
                    }
                } else {
                    actor.step_control_config(
                        &self.scene,
                        control,
                        dt,
                        &self.resolved_config.config.walk,
                    );
                }
                self.mouse_turn = 0.0;
            }
            if autowalk.enabled == Some(true) {
                for door in self.interactables.iter_mut() {
                    if door.action == ActionKind::Door && door.state % 2 == 0 && door.near(actor) {
                        door.apply();
                    }
                }
            }
            if autowalk.enabled != Some(true) {
                door_block(actor, &self.interactables);
            }
            if let Some(combat) = self.combat.as_mut() {
                combat.tick(actor, &self.scene, dt);
            }
            if self.resolved_config.config.control.session_interact == Some(true)
                && let Some(interactable) = self
                    .interactables
                    .iter_mut()
                    .find(|interactable| !interactable.active() && interactable.near(actor))
            {
                interactable.apply();
                self.interactions += 1;
            }
            self.scene.camera = if self.first_person {
                match self.support.as_ref() {
                    Some((field_support, eye)) => {
                        actor.first_person_camera_on_support(&self.scene, field_support, *eye)
                    }
                    None => actor.first_person_camera(&self.scene),
                }
            } else {
                actor.follow_camera(&self.scene)
            };
        } else {
            let move_forward = f32::from(self.keys.forward) - f32::from(self.keys.back);
            let move_right = f32::from(self.keys.right) - f32::from(self.keys.left);
            let fixed_step = self.resolved_config.config.walk.autowalk_step;
            let mut delta = [0.0f32; 3];
            for axis in 0..3 {
                delta[axis] = (forward[axis] * move_forward + right[axis] * move_right)
                    * fixed_step.unwrap_or(speed);
            }
            // Shared support collision: the free camera reads the same
            // FieldSupport as the headless walk (density/observed/Holon pack
            // authority). Density collision remains only when no support was
            // built (e.g. a scene-only bundle).
            if let Some((support, eye)) = self.support.as_ref() {
                for axis in [0usize, 2usize] {
                    let mut trial = self.scene.camera.position;
                    trial[axis] += delta[axis];
                    if fixed_step.is_some() || support.walkable_at(trial[0], trial[2]) {
                        self.scene.camera.position[axis] = trial[axis];
                    }
                }
                if let Some(ground) =
                    support.ground_at(self.scene.camera.position[0], self.scene.camera.position[2])
                {
                    self.scene.camera.position[1] = ground - support.down_y * *eye;
                }
            } else {
                for axis in 0..3 {
                    let mut trial = self.scene.camera.position;
                    trial[axis] += delta[axis];
                    if fixed_step.is_some() || !self.density_occupied(trial) {
                        self.scene.camera.position = trial;
                    }
                }
                if fixed_step.is_none() {
                    for axis in 0..3 {
                        self.scene.camera.position[axis] = self.scene.camera.position[axis].clamp(
                            self.scene.room_min[axis] + 0.3,
                            self.scene.room_max[axis] - 0.3,
                        );
                    }
                }
            }
            // Exact surface collision: never inside the fused mesh.
            if fixed_step.is_none()
                && let Some(collider) = self.mesh_collider.as_ref()
            {
                // Radius from measured clearance: observed cameras pass
                // 0.185u from the surface; 0.25 wedged the camera off its
                // own path. 0.12 still forbids interior views.
                let before = self.scene.camera.position;
                collider.push_out(&mut self.scene.camera.position, 0.12);
                // A collision step may never publish a broken camera: a NaN
                // here used to end the session ("camera is invalid").
                if !self.scene.camera.position.iter().all(|v| v.is_finite()) {
                    self.scene.camera.position = before;
                }
            }
            self.scene.camera.yaw +=
                (f32::from(self.keys.yaw_right) - f32::from(self.keys.yaw_left)) * 1.2 * dt;
        }
        if window_debug && self.frame_index % 30 == 0 {
            let (actor_debug, support_debug) = match (self.actor.as_ref(), self.support.as_ref()) {
                (Some(actor), Some((support, _))) => (
                    format!(
                        "actor {:?} yaw {:.2} dist {:.1} current {} goal {} path {} wp {} target {:?}",
                        actor.position,
                        actor.yaw,
                        actor.distance,
                        support.walkable_at(actor.position[0], actor.position[2]),
                        support.walkable_at(actor.position[0], actor.position[2] - 0.5),
                        self.stream_path.len(),
                        self.stream_waypoint,
                        self.stream_path.get(self.stream_waypoint).copied()
                    ),
                    format!(
                        "support min_z {:.2} height {} walkable_at_min {}",
                        support.min_z,
                        support.height,
                        support.walkable_at(actor.position[0], support.min_z + 0.5)
                    ),
                ),
                (Some(actor), None) => (format!("actor {:?} no support", actor.position), String::new()),
                _ => (String::from("no actor"), String::new()),
            };
            eprintln!(
                "window debug frame {} camera {:?} yaw {:.3} {actor_debug} {support_debug}",
                self.frame_index, self.scene.camera.position, self.scene.camera.yaw
            );
        }
        if let Some(step) = self.stream_step {
            let trigger = self
                .actor
                .as_ref()
                .map(|actor| actor.position[2])
                .unwrap_or(self.scene.camera.position[2]);
            if trigger < self.stream_min_z {
                if self.world_scene.is_some() {
                    // The authored pavilion is the world; only the resident
                    // panel band moves. No camera/support/pack shift, so the
                    // walker never leaves the visual room.
                    if let Err(error) = self.rebuild_scene_window() {
                        eprintln!("window scene slide: {error}");
                    }
                    self.stream_offset -= step;
                    self.stream_min_z -= step;
                    if let Err(error) = self.processes.rebase_frame_clock(&self.clock) {
                        eprintln!("window process rebase: {error}");
                    }
                    eprintln!(
                        "window scene slide: offset {:.2} m, camera {:.2}",
                        self.stream_offset, self.scene.camera.position[2]
                    );
                    if let Some(step) = self.stream_step
                        && self.stream_min_z > self.scene.camera.position[2]
                    {
                        self.stream_min_z = self.scene.camera.position[2] - step;
                    }
                } else {
                // World-fixed slide: re-unfold the Holon window around the
                // camera with the same seed/options the headless stream uses,
                // rebuild exact carriers and the shared FieldSupport, and keep
                // the camera/actor in world coordinates. No pack/scene/support
                // treadmill shift.
                self.stream_offset -= step;
                if let Err(error) = self.processes.rebase_frame_clock(&self.clock) {
                    eprintln!("window process rebase: {error}");
                }
                if let Some(seed) = self.seed.clone() {
                    if let Some(pack) = self.stream_pack.clone() {
                        let cell = pack.support_cell.max(1.0e-4);
                        let half_x = pack.dims[0] as f32 * cell * 0.5;
                        let half_z = pack.dims[2] as f32 * cell * 0.5;
                        let cam = self.scene.camera.position;
                        let qx = (cam[0] / cell).round() * cell - half_x;
                        let qz = (cam[2] / cell).round() * cell - half_z;
                        let mut opts = rheo_dzog::unfoldment::UnfoldOptions::default();
                        opts.dims = [pack.dims[0] as usize, pack.dims[1] as usize, pack.dims[2] as usize];
                        opts.cell = cell;
                        opts.origin = Some([qx, pack.support_origin[1], qz]);
                        opts.progression_axis = self
                            .observed
                            .views
                            .first()
                            .map(|view| [view.yaw.sin(), 0.0, view.yaw.cos()]);
                        opts.progression_origin = self
                            .observed
                            .views
                            .first()
                            .map(|view| [view.position[0], view.position[2]]);
                        opts.toroidal_period_m = self.resolved_config.config.stream.toroidal_period_m;
                        opts.periodic_tiling = self.resolved_config.config.legacy.periodic == Some(true);
                        opts.observed_only = self.resolved_config.config.generator.observed_only == Some(true);
                        opts.observed_projection =
                            self.resolved_config.config.legacy.grammar_baseline != Some(true);
                        match (
                            rheo_dzog::unfoldment::unfold_brick(
                                &seed,
                                rheo_dzog::unfoldment::BrickKey::new(0, 0, 0),
                                opts,
                            ),
                            rheo_dzog::unfoldment::planar_architecture_quads(&seed, opts),
                        ) {
                            (Ok(brick), (quads, metrics)) => {
                                let next_pack = Arc::new(brick.complex.pack());
                                let arch =
                                    rheo_dzog::unfoldment::triangulate_architecture_quads(&quads);
                                let arch = if self
                                    .resolved_config
                                    .config
                                    .carrier
                                    .support_splat_carrier
                                    == Some(true)
                                    && !self.carrier.planar_sheet
                                    && !self.carrier.flat_depth
                                {
                                    let forms =
                                        rheo_dzog::unfoldment::support_forms_from_quads(&quads);
                                    rheo_dzog::unfoldment::support_form_triangles(
                                        &seed,
                                        &forms,
                                    )
                                } else {
                                    arch
                                };
                                let (next_forms, next_carriers) =
                                    crate::play::architecture_triangles_to_surface_form_carriers(
                                        &arch,
                                        Some(&seed),
                                        self.field_texture.as_ref(),
                                        &self.resolved_config.config.appearance,
                                        None,
                                    )?;
                                let mut records = self.carrier_records.clone();
                                let next_exact = crate::carriers::replace_exact_architecture_records(
                                    &mut records,
                                    &next_forms,
                                    &next_carriers,
                                )?;
                                let dispatch = crate::carriers::build_carrier_dispatch(&records)?;
                                self.renderer
                                    .upload_surface_carrier_dispatch(&self.queue, &dispatch)
                                    .map_err(|error| format!("window surface carriers: {error}"))?;
                                if !next_exact.is_empty() {
                                    self.renderer
                                        .update_surface_carriers_atomic(&self.queue, &next_exact)
                                        .map_err(|error| format!("window exact carriers: {error}"))?;
                                }
                                if !next_carriers.is_empty() {
                                    let axis = self
                                        .observed
                                        .views
                                        .first()
                                        .map(|view| [view.yaw.sin(), view.yaw.cos()])
                                        .unwrap_or([0.0, 1.0]);
                                    self.renderer.set_architecture_axis(&self.queue, axis);
                                    self.renderer.set_architecture_metrics(
                                        &self.queue,
                                        [
                                            metrics.floor_y,
                                            metrics.ceil_y,
                                            metrics.half_w,
                                            if metrics.has_ceiling { 1.0 } else { 0.0 },
                                            metrics.u_center,
                                            metrics.v_stage,
                                            metrics.pitch,
                                            metrics.lamp_y_offset,
                                        ],
                                    );
                                    self.renderer
                                        .set_architecture_triangles_with_surface_forms(
                                            &self.queue,
                                            &next_forms,
                                            &next_carriers,
                                        )
                                        .map_err(|error| format!("window architecture carriers: {error}"))?;
                                }
                                self.carrier_records = records;
                                self.carrier_dispatch = dispatch;
                                self.stream_pack = Some(next_pack.clone());
                                self.scene.options.holon_pack = Some(next_pack.clone());
                                let cell = next_pack.support_cell.max(1.0e-4);
                                let dims = next_pack.dims;
                                let origin = next_pack.support_origin;
                                self.scene.room_min = [origin[0], origin[1], origin[2]];
                                self.scene.room_max = [
                                    origin[0] + dims[0] as f32 * cell,
                                    origin[1] + dims[1] as f32 * cell,
                                    origin[2] + dims[2] as f32 * cell,
                                ];
                                self.scene.sectors.clear();
                                self.scene.portals.clear();
                                if let Some(runtime) = crate::scene_runtime::build_support_with_config(
                                    &self.scene,
                                    self.density_grid.as_ref(),
                                    &self.observed,
                                    self.walk_cell,
                                    Some((self.scene_floor, -1.0)),
                                    &self.resolved_config.config,
                                ) {
                                    self.support = Some((runtime.support, runtime.eye));
                                    if let Some(actor) = self.actor.as_mut() {
                                        let support = &self.support.as_ref().unwrap().0;
                                        if !support.walkable_at(actor.position[0], actor.position[2])
                                            && let Some((x, z)) = support.nearest_walkable(actor.position[0], actor.position[2])
                                        {
                                            actor.position[0] = x;
                                            actor.position[2] = z;
                                        }
                                    }
                                }
                                eprintln!(
                                    "window stream slide: origin {{{:.1}, {:.1}, {:.1}}}, {} regions ({} obs, {} inf)",
                                    origin[0], origin[1], origin[2], brick.complex.len(),
                                    brick.stats.observed_regions, brick.stats.inferred_regions
                                );
                            }
                            (Err(error), _) => eprintln!("window stream unfold: {error}"),
                        }
                    }
                } else {
                    eprintln!("window stream slide skipped: no seed");
                }
                self.stream_min_z = trigger - step;
                }
            }
        }
        if let Err(error) = crate::presentation::refresh_runtime_layers(
            &mut self.processes,
            &self.runtime_layers,
            self.style.as_ref(),
            self.actor.as_ref(),
            &self.interactables,
        ) {
            eprintln!("window process layer refresh: {error}");
        }
        let overlay_layer = self.overlay_layer();
        if let Err(error) = crate::presentation::refresh_overlay_layer(
            &mut self.processes,
            self.runtime_layers.overlay,
            &overlay_layer,
            self.config.width,
            self.config.height,
        ) {
            eprintln!("window overlay process refresh: {error}");
        }
        let presentation = crate::presentation::PresentationFrame::compose(&self.processes);
        if self
            .style
            .as_ref()
            .is_some_and(|style| !style.billboards.is_empty())
        {
            let taken: Vec<[f32; 3]> = self
                .interactables
                .iter()
                .filter(|object| object.action == ActionKind::Pickup && object.active())
                .map(|object| object.position)
                .collect();
            if !self.billboards_uploaded || taken != self.billboard_taken {
                self.upload_runtime_billboards(&taken);
            }
        }
        let moved_distance = self
            .observed
            .views
            .first()
            .map_or(0.0, |view| {
                let dx = self.scene.camera.position[0] - view.position[0];
                let dy = self.scene.camera.position[1] - view.position[1];
                let dz = self.scene.camera.position[2] - view.position[2];
                (dx * dx + dy * dy + dz * dz).sqrt()
            });
        let inferred_start = self.resolved_config.config.legacy.holon_start == Some(true);
        let observed_envelope_m =
            crate::scene_runtime::observed_view_radius(&self.observed.views);
        let handoff = crate::scene_runtime::observed_handoff(
            moved_distance,
            !self.observed.views.is_empty(),
            false,
            inferred_start,
            false,
            observed_envelope_m,
        );
        self.handoff = handoff;
        self.observed_hidden = handoff.hidden;
        if !self.observed.views.is_empty() {
            self.renderer.set_observed_hidden(handoff.hidden);
            self.renderer.set_display_identity(!handoff.hidden);
        }
        let mut level_frame = self.complex.prepare(self.scene.camera.position);
        let mut dynamic_capsule_entries: Vec<crate::presentation::ComposedCapsule> = Vec::new();
        if let Some(actor) = self.actor.as_ref() {
            let mut bound: Vec<(u32, Vec<rheo_dzog_render::room::Capsule>)> = Vec::new();
            let mut unbound: Vec<rheo_dzog_render::room::Capsule> = Vec::new();
            if !self.first_person {
                match self.runtime_layers.actor {
                    Some(id) => {
                        let local =
                            presentation.local_capsules(id, &[actor.capsule()]);
                        bound.push((id, local));
                    }
                    None => unbound.push(actor.capsule()),
                }
            }
            for (index, object) in self.interactables.iter().enumerate() {
                if !object.visible() {
                    continue;
                }
                let capsules = object.capsules([0.60, 0.08, 0.06], crate::play::DoorMotion::Slide);
                if capsules.is_empty() {
                    continue;
                }
                match self.runtime_layers.interactables.get(index).copied() {
                    Some(id) => {
                        let local = presentation.local_capsules(id, &capsules);
                        bound.push((id, local));
                    }
                    None => unbound.extend(capsules),
                }
            }
            if let Some(combat) = self.combat.as_mut() {
                let eye = self.scene.camera.position;
                unbound.extend(combat.enemy_capsules(eye));
                unbound.extend(combat.projectile_capsules());
                let held = if self.first_person {
                    combat.viewmodel_capsules(actor)
                } else {
                    combat.weapon_capsules(actor)
                };
                match self.runtime_layers.held.get(combat.weapon).copied() {
                    Some(id) if !held.is_empty() => {
                        let local = presentation.local_capsules(id, &held);
                        bound.push((id, local));
                    }
                    _ => unbound.extend(held),
                }
            }
            let entries =
                crate::presentation::compose_capsules_with_processes(&presentation, &bound, &unbound);
            let dynamic: Vec<rheo_dzog_render::room::Capsule> =
                entries.iter().map(|entry| entry.capsule.clone()).collect();
            self.complex.set_dynamic(&mut level_frame, &dynamic);
            dynamic_capsule_entries = entries;
        }
        if self.carrier.witness_warp || self.mesh_collider.is_some() {
            let slots = if self.carrier.witness_warp {
                crate::play::witness_slots(&self.observed.views, self.scene.camera.position)
            } else {
                Vec::new()
            };
            let gauge = self.frame_scale.unwrap_or(1.0);
            let support_slack = self
                .density_grid
                .as_ref()
                .map(|grid| grid.voxel * 2.0)
                .unwrap_or(0.2);
            let has_witness = !slots.is_empty() && !self.observed_hidden;
            self.renderer.set_witness_slots(
                &self.queue,
                &slots,
                gauge,
                has_witness,
                support_slack,
                self.carrier.observed_depth_pass && !self.observed_hidden,
            );
        }
        let mut lines = menu_lines(
            &self.bundle,
            self.frame_index,
            self.config.width,
            self.config.height,
            self.playing,
            self.recording,
            self.error.as_deref(),
            if self.picker_open {
                Some((&self.bundles, self.picker_index))
            } else {
                None
            },
        );
        if self.first_person {
            lines.push("FIRST PERSON".to_string());
        }
        if let Some(combat) = self.combat.as_ref() {
            lines.push(format!(
                "HP {}/3   ENEMY {}/{}   X ATTACK   G FIRE   {}",
                combat.actor_health,
                combat.enemy_health,
                combat.enemy_max,
                combat.weapon().label
            ));
        }
        if let Some(_) = self.gamepad.as_ref() {
            lines.push(format!(
                "PAD {:+.2} {:+.2} {:+.2}",
                self.pad.forward, self.pad.strafe, self.pad.turn
            ));
        }
        if let Some(actor) = self.actor.as_ref() {
            lines.push(format!(
                "ACTOR {:.2},{:.2} Y {:.2}  DIST {:.2} m",
                actor.position[0], actor.position[2], actor.position[1], actor.distance
            ));
            if !self.interactables.is_empty() {
                let active = self
                    .interactables
                    .iter()
                    .filter(|interactable| interactable.active())
                    .count();
                let ready = self
                    .interactables
                    .iter()
                    .find(|interactable| interactable.near(actor))
                    .map(Interactable::label)
                    .unwrap_or("");
                let inventory = self
                    .interactables
                    .iter()
                    .filter(|interactable| {
                        interactable.action == ActionKind::Pickup && interactable.active()
                    })
                    .count();
                lines.push(format!(
                    "INTERACT {active}/{}  INVENTORY {inventory}  {ready}",
                    self.interactables.len()
                ));
            }
        }
        // Observer text overlay through the shared screen-layer transport:
        // composed rect/alpha/provenance, isolated reflectance form, drawn by
        // the renderer's final screen pass (no separate overlay pass).
        let mut screen_layers = Vec::new();
        if self.resolved_config.config.legacy.no_overlay != Some(true) {
            let image = crate::overlay::rasterize(&lines);
            if let Some(mut layer) = presentation.screen_layer(
                &self.runtime_layers,
                crate::presentation::PresentationRecordSource::Rgba {
                    rgba: image,
                    width: crate::overlay::WIDTH,
                    height: crate::overlay::HEIGHT,
                },
                self.config.width,
                self.config.height,
            )? {
                layer.alpha = (layer.alpha
                    * presentation.viewport_opacity(&self.runtime_layers))
                .clamp(0.0, 1.0);
                screen_layers.push(layer);
            }
        }
        let process_records = presentation.metadata_records(
            &dynamic_capsule_entries,
            self.scene.spheres.len(),
            self.scene.panels.len(),
        )
        .map_err(|error| format!("window process metadata: {error}"))?;
        self.renderer
            .set_presentation(
                &self.device,
                &self.queue,
                rheo_dzog_render::room::PresentationUpload {
                    billboards: None,
                    screen_layers: Some(&screen_layers),
                    process_metadata: Some(&process_records),
                },
            )
            .map_err(|error| format!("window presentation: {error}"))?;
        self.renderer
            .upload_surface_carrier_dispatch(&self.queue, &self.carrier_dispatch)
            .map_err(|error| format!("window surface carriers: {error}"))?;
        self.renderer
            .update_with_frame(&self.queue, &self.scene, &level_frame.field)?;
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.surface.configure(&self.device, &self.config);
                frame
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                match self.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                    _ => return Ok(()),
                }
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("surface validation failed".into());
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        // Field-surface appearance on the GPU: the density crossing is the
        // geometry, the nearest recorded view's depth field is solved for the
        // output ray, and its colour is the radiance. RHEO_CPU_WARP=1 restores
        // the CPU composite for A/B measurement.
        let (width, height) = (self.config.width, self.config.height);
        // Field-surface appearance on the GPU: verified after the witness
        // uniform was corrected to per-field arrays (the per-view layout had
        // garbled every witness after the first: 61% bounds failures). With
        // three witnesses the extra ones fill 0.83% of hit pixels the nearest
        // cannot project (1-view control: 0.77% bounds failures). The CPU
        // inverse warp remains the A/B control (RHEO_CPU_WARP=1).
        let want_gpu = !self.observed.views.is_empty()
            && !self.observed_hidden
            && self.renderer.density_active()
            && self.resolved_config.config.field.cpu_warp != Some(true)
            && self.resolved_config.config.field.warp_splat != Some(true);
        let mut gpu_observed = false;
        if want_gpu {
            if self.observed_gpu.is_none() {
                self.observed_gpu = Some(ObservedGpu::new(
                    &self.device,
                    &self.queue,
                    self.config.format,
                ));
            }
            // The nearest three witnesses that carry a depth field. A lateral
            // pose disoccludes what one view saw; three can vouch for more.
            let mut candidates: Vec<(f32, usize)> = Vec::new();
            // RHEO_GPU_STRIDE simulates a sparser capture: only every Nth view
            // is a witness, so the nearest one is N times farther away.
            let stride: usize = self
                .resolved_config
                .config
                .field
                .gpu_stride
                .unwrap_or(1)
                .max(1);
            for (index, observed) in self.observed.views.iter().enumerate() {
                if stride > 1 && index % stride != 0 {
                    continue;
                }
                if observed.depth_width == 0
                    || observed.depth.len() != observed.depth_width * observed.depth_height
                {
                    continue;
                }
                let d = [
                    observed.position[0] - self.scene.camera.position[0],
                    observed.position[1] - self.scene.camera.position[1],
                    observed.position[2] - self.scene.camera.position[2],
                ];
                candidates.push((d[0] * d[0] + d[1] * d[1] + d[2] * d[2], index));
            }
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
            let witnesses: usize = self
                .resolved_config
                .config
                .field
                .gpu_views
                .unwrap_or(3)
                .clamp(1, 3);
            candidates.truncate(witnesses);
            if !candidates.is_empty() {
                let indices: Vec<usize> = candidates.iter().map(|c| c.1).collect();
                let og = self.observed_gpu.as_mut().unwrap();
                og.ensure_scene(&self.device, width, height, self.config.format);
                og.ensure_views(
                    &self.device,
                    &self.queue,
                    &indices,
                    &self.observed.views,
                    window_debug,
                    depth_readback,
                );
                let scene_view = og
                    .scene
                    .as_ref()
                    .unwrap()
                    .0
                    .create_view(&wgpu::TextureViewDescriptor::default());
                self.renderer.render(
                    &self.device,
                    &self.queue,
                    &scene_view,
                    width,
                    height,
                    &self.scene,
                )?;

                let cam = &self.scene.camera;
                let right = cam.right();
                let up = [-cam.up()[0], -cam.up()[1], -cam.up()[2]];
                let forward = cam.forward();
                let tan_half = (0.5 * cam.fov_deg.to_radians()).tan();
                let aspect = width as f32 / height as f32;
                // Depth gauge: witness metres -> world units. The headless
                // projector measures this from the field (mode bin); the
                // window used to default to 1.0, which for a bundle whose
                // world unit is 4.17 m means witnesses never agree at novel
                // poses and the frame falls back to raw voxel surface -
                // the melted walk. The bundle's own frame scale is that
                // gauge by construction (world = frame_scale * evidence).
                let gauge: f32 = self
                    .resolved_config
                    .config
                    .field
                    .field_gauge
                    .or(self.frame_scale)
                    .unwrap_or(1.0);
                let mut params = [0.0f32; 84];
                let mut put = |slot: usize, value: [f32; 4]| {
                    params[slot * 4..slot * 4 + 4].copy_from_slice(&value);
                };
                put(
                    0,
                    [cam.position[0], cam.position[1], cam.position[2], gauge],
                );
                put(1, [right[0], right[1], right[2], tan_half * aspect]);
                put(2, [up[0], up[1], up[2], tan_half]);
                put(3, [forward[0], forward[1], forward[2], 0.0]);
                put(4, [width as f32, height as f32, 0.0, 0.0]);
                let debug_level: f32 =
                    self.resolved_config.config.field.gpu_debug.unwrap_or(0.0);
                static DEBUG_ONCE: std::sync::Once = std::sync::Once::new();
                DEBUG_ONCE.call_once(|| {
                    if window_debug {
                        eprintln!("gpu observed: debug level {debug_level}");
                    }
                });
                put(5, [indices.len() as f32, debug_level, 0.0, 0.0]);
                let cross = |a: [f32; 3], b: [f32; 3]| {
                    [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ]
                };
                let unit = |a: [f32; 3]| {
                    let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
                    [a[0] / n, a[1] / n, a[2] / n]
                };
                for (slot, &index) in indices.iter().enumerate() {
                    let observed = &self.observed.views[index];
                    let vf = [
                        observed.yaw.sin() * observed.pitch.cos(),
                        observed.pitch.sin(),
                        observed.yaw.cos() * observed.pitch.cos(),
                    ];
                    let vr = unit(cross([0.0, 1.0, 0.0], vf));
                    let vu = cross(vr, vf);
                    let focal = (observed.height as f32 * 0.5)
                        / (0.5 * observed.fov_deg.to_radians()).tan().max(1e-6);
                    // The WGSL declares arrays per field: pos[3], right[3],
                    // up[3], fwd[3], size[3]. Writing the five vectors
                    // contiguously per view garbled every view after the
                    // first (measured: 61% bounds failures).
                    put(
                        6 + slot,
                        [
                            observed.position[0],
                            observed.position[1],
                            observed.position[2],
                            focal,
                        ],
                    );
                    put(9 + slot, [vr[0], vr[1], vr[2], observed.width as f32 * 0.5]);
                    put(
                        12 + slot,
                        [vu[0], vu[1], vu[2], observed.height as f32 * 0.5],
                    );
                    put(15 + slot, [vf[0], vf[1], vf[2], observed.roll]);
                    put(
                        18 + slot,
                        [
                            observed.width as f32,
                            observed.height as f32,
                            observed.depth_width as f32,
                            observed.depth_height as f32,
                        ],
                    );
                }
                {
                    let og = self.observed_gpu.as_mut().unwrap();
                    let mut bytes = Vec::with_capacity(84 * 4);
                    for value in params.iter() {
                        bytes.extend_from_slice(&value.to_le_bytes());
                    }
                    self.queue.write_buffer(&og.params, 0, &bytes);
                }
                let og = self.observed_gpu.as_ref().unwrap();
                let scene_view = og
                    .scene
                    .as_ref()
                    .unwrap()
                    .0
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let pick_colour = |slot: usize| og.colour.get(slot).unwrap_or(&og.dummy_colour);
                let pick_depth = |slot: usize| og.depth.get(slot).unwrap_or(&og.dummy_depth);
                if let Some(density_view) = self.renderer.density_texture_view() {
                    let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("observed comp bind"),
                        layout: &og.layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&scene_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(density_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::TextureView(pick_colour(0)),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: wgpu::BindingResource::TextureView(pick_colour(1)),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: wgpu::BindingResource::TextureView(pick_colour(2)),
                            },
                            wgpu::BindGroupEntry {
                                binding: 5,
                                resource: wgpu::BindingResource::TextureView(pick_depth(0)),
                            },
                            wgpu::BindGroupEntry {
                                binding: 6,
                                resource: wgpu::BindingResource::TextureView(pick_depth(1)),
                            },
                            wgpu::BindGroupEntry {
                                binding: 7,
                                resource: wgpu::BindingResource::TextureView(pick_depth(2)),
                            },
                            wgpu::BindGroupEntry {
                                binding: 8,
                                resource: og.params.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 9,
                                resource: wgpu::BindingResource::Sampler(&og.sampler),
                            },
                        ],
                    });
                    let mut encoder =
                        self.device
                            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                label: Some("observed comp pass"),
                            });
                    {
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("observed comp"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                    store: wgpu::StoreOp::Store,
                                },
                                depth_slice: None,
                            })],
                            depth_stencil_attachment: None,
                            timestamp_writes: None,
                            occlusion_query_set: None,
                            multiview_mask: None,
                        });
                        pass.set_pipeline(&og.pipeline);
                        pass.set_bind_group(0, &bind, &[]);
                        pass.draw(0..3, 0..1);
                    }
                    self.queue.submit(Some(encoder.finish()));
                    gpu_observed = true;
                    self.gpu_observed_frames += 1;
                }
            }
        }
        if !gpu_observed {
            self.renderer.render(
                &self.device,
                &self.queue,
                &view,
                self.config.width,
                self.config.height,
                &self.scene,
            )?;
        }
        // Observed warp: the density is the fill; the footage's own radiance
        // is the face wherever a recorded view can see. Copy the frame,
        // warp on CPU, write back. Bgra surfaces swap R/B around the warp.
        if !self.observed.views.is_empty() && !gpu_observed && !self.observed_hidden {
            let (w, h) = (self.config.width, self.config.height);
            let bgra = matches!(
                self.config.format,
                wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm
            );
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("dzog-play window warp copy"),
                });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &frame.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &self.readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(self.padded),
                        rows_per_image: Some(h),
                    },
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            self.queue.submit(Some(encoder.finish()));
            let slice = self.readback.slice(..);
            let (sender, receiver) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| {
                let _ = sender.send(r);
            });
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|e| format!("GPU poll: {e}"))?;
            if receiver.recv().is_ok() {
                let mapped = slice.get_mapped_range().map_err(|e| format!("map: {e}"))?;
                let mut rgba: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
                for row in 0..h {
                    let start = (row * self.padded) as usize;
                    rgba.extend_from_slice(&mapped[start..start + (w * 4) as usize]);
                }
                drop(mapped);
                self.readback.unmap();
                if bgra {
                    for px in rgba.chunks_exact_mut(4) {
                        px.swap(0, 2);
                    }
                }
                let cam = self.scene.camera;
                let matched_idx = crate::play::nearest_matching_view(&self.observed.views, &cam);
                if let Some(vi) = matched_idx {
                    let view = &self.observed.views[vi];
                    view.blit(&mut rgba, w as usize, h as usize);
                } else if !self.observed.views.is_empty() {
                    // Field-surface appearance: the density march's crossing
                    // is the geometry, the footage is its radiance. The splat
                    // warp is the fallback only when no field is carried.
                    let mut textured = false;
                    if self.renderer.density_active()
                        && self.resolved_config.config.field.warp_splat != Some(true)
                    {
                        if let Some((hit_w, hit_h, hits)) =
                            self.renderer.density_hits(&self.device, &self.queue)
                        {
                            if hit_w == w && hit_h == h {
                                let covered = crate::play::project_field_observed(
                                    &mut rgba,
                                    w as usize,
                                    h as usize,
                                    &hits,
                                    cam.right(),
                                    [-cam.up()[0], -cam.up()[1], -cam.up()[2]],
                                    cam.forward(),
                                    &cam,
                                    &self.observed.views,
                                    &self.resolved_config.config,
                                );
                                textured = covered > 0.0;
                            }
                        }
                    }
                    if !textured {
                        let _ = crate::play::reproject_observed(
                            &mut rgba,
                            w as usize,
                            h as usize,
                            &self.observed.panels,
                            &cam,
                            &self.observed.views,
                            &self.observed.surfels,
                            self.observed.cell,
                            &self.resolved_config.config,
                        );
                    }
                }
                if bgra {
                    for px in rgba.chunks_exact_mut(4) {
                        px.swap(0, 2);
                    }
                }
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &frame.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: Some(h),
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        if self.recording {
            if let Some(dir) = self.record_dir.clone() {
                let _ = std::fs::create_dir_all(&dir);
                let mut encoder =
                    self.device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("dzog-play window copy"),
                        });
                encoder.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture: &frame.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: &self.readback,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(self.padded),
                            rows_per_image: Some(self.config.height),
                        },
                    },
                    wgpu::Extent3d {
                        width: self.config.width,
                        height: self.config.height,
                        depth_or_array_layers: 1,
                    },
                );
                self.queue.submit(Some(encoder.finish()));
                let slice = self.readback.slice(..);
                let (sender, receiver) = std::sync::mpsc::channel();
                slice.map_async(wgpu::MapMode::Read, move |result| {
                    let _ = sender.send(result);
                });
                self.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .map_err(|error| format!("GPU poll: {error}"))?;
                if receiver.recv().is_ok() {
                    let mapped = slice
                        .get_mapped_range()
                        .map_err(|error| format!("map range: {error}"))?;
                    let mut rgba =
                        Vec::with_capacity((self.config.width * self.config.height * 4) as usize);
                    for row in 0..self.config.height {
                        let start = (row * self.padded) as usize;
                        rgba.extend_from_slice(
                            &mapped[start..start + (self.config.width * 4) as usize],
                        );
                    }
                    drop(mapped);
                    self.readback.unmap();
                    // The surface is BGRA; the PNG/MP4 writer wants RGBA. The
                    // CPU warp swaps around its write-back, but the GPU pass
                    // writes the surface directly, so the capture must swap.
                    // Measured: a shader returning red recorded as blue.
                    if matches!(
                        self.config.format,
                        wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm
                    ) {
                        for pixel in rgba.chunks_exact_mut(4) {
                            pixel.swap(0, 2);
                        }
                    }
                    let path = dir.join(format!("frame_{:04}.png", self.frame_index));
                    if let Err(error) = image::save_buffer(
                        &path,
                        &rgba,
                        self.config.width,
                        self.config.height,
                        image::ColorType::Rgba8,
                    ) {
                        eprintln!("dzog-play record {}: {error}", path.display());
                    }
                    self.frame_index += 1;
                    if window_debug && self.frame_index % 30 == 0 {
                        let elapsed = self.started.elapsed().as_secs_f32().max(1e-3);
                        eprintln!(
                            "window: frame {} at {:.1} fps ({:.1}% GPU observed)",
                            self.frame_index,
                            self.frame_index as f32 / elapsed,
                            100.0 * self.gpu_observed_frames as f32 / self.frame_index as f32
                        );
                    }
                    if self.frame_index >= self.record_limit {
                        self.recording = false;
                        self.finished = true;
                        self.update_title();
                    }
                }
            }
        }
        // Shot capture must precede present (present consumes the frame):
        // copy the surface into the readback now, present next.
        if self.pend_shot.is_some() {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("dzog-play window shot copy"),
                });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &frame.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &self.readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(self.padded),
                        rows_per_image: Some(self.config.height),
                    },
                },
                wgpu::Extent3d {
                    width: self.config.width,
                    height: self.config.height,
                    depth_or_array_layers: 1,
                },
            );
            self.queue.submit(Some(encoder.finish()));
        }
        self.queue.present(frame);
        // Shot: save the surface of the frame just presented. The readback for
        // this frame is done in the record block above; here we always read
        // back afresh when a shot is pending so it works with or without a
        // record session.
        if let Some(shot) = self.pend_shot.take() {
            if warp_debug {
                eprintln!(
                    "shot {} camera pos {:?} yaw {:.3} pitch {:.3} keys fwd {} yawr {} actor {} session {}",
                    shot,
                    self.scene.camera.position,
                    self.scene.camera.yaw,
                    self.scene.camera.pitch,
                    self.keys.forward,
                    self.keys.yaw_right,
                    self.actor.is_some(),
                    self.session
                );
            }
            let slice = self.readback.slice(..);
            let (sender, receiver) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| format!("GPU poll: {error}"))?;
            if receiver.recv().is_ok() {
                let mapped = slice
                    .get_mapped_range()
                    .map_err(|error| format!("map: {error}"))?;
                let row = self.config.width as usize * 4;
                let mut rgba = Vec::with_capacity(row * self.config.height as usize);
                for y in 0..self.config.height as usize {
                    let start = y * self.padded as usize;
                    rgba.extend_from_slice(&mapped[start..start + row]);
                }
                drop(mapped);
                self.readback.unmap();
                if matches!(
                    self.config.format,
                    wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm
                ) {
                    for pixel in rgba.chunks_exact_mut(4) {
                        pixel.swap(0, 2);
                    }
                }
                image::save_buffer(
                    &shot,
                    &rgba,
                    self.config.width.max(1),
                    self.config.height.max(1),
                    image::ColorType::Rgba8,
                )
                .map_err(|error| format!("{shot}: {error}"))?;
            }
        }
        Ok(())
    }

    fn load_bundle(&mut self, path: &Path) -> Result<(), String> {
        let resolved = crate::config::resolve_run_config(
            path,
            self.params.as_deref(),
            &self.cli_config,
        )
        .map_err(|error| error.to_string())?;
        let runtime = crate::scene_runtime::window_scene_runtime(path, None, &resolved)?;
        log_runtime_diagnostics(&runtime);
        let (arch_forms, arch_carriers, arch_metrics) =
            runtime.architecture_surface_form_carriers_with_metrics()?;
        let exact_arch = (!arch_carriers.is_empty()).then_some(
            crate::carriers::ExactArchitectureCarriers {
                forms: &arch_forms,
                carriers: &arch_carriers,
            },
        );
        let carrier_records = crate::carriers::runtime_carrier_records(&runtime, exact_arch)?;
        let exact_carrier_records =
            crate::carriers::exact_architecture_carrier_records(&arch_forms, &arch_carriers)?;
        let carrier_dispatch = crate::carriers::build_carrier_dispatch(&carrier_records)?;
        let crate::scene_runtime::SceneRuntime {
            mut scene,
            observed,
            mesh: mesh_carrier,
            density,
            support: runtime_support,
            field_texture,
            seed,
            frame_scale,
            carrier,
            config: _,
            walk_cell,
            bundle: _,
            scene_floor,
            scene_floor_source: _,
            processes: process_timeline,
        } = runtime;
        let applied_carrier = crate::scene_runtime::apply_common_presentation(
            &mut self.renderer,
            &self.queue,
            carrier,
            &observed,
            field_texture.as_ref(),
            &resolved.config.carrier,
        );
        self.renderer
            .upload_surface_carrier_dispatch(&self.queue, &carrier_dispatch)
            .map_err(|error| format!("window surface carriers: {error}"))?;
        if !exact_carrier_records.is_empty() {
            self.renderer
                .update_surface_carriers_atomic(&self.queue, &exact_carrier_records)
                .map_err(|error| format!("window exact carriers: {error}"))?;
        }
        if !arch_carriers.is_empty() {
            let axis = observed
                .views
                .first()
                .map(|view| [view.yaw.sin(), view.yaw.cos()])
                .unwrap_or([0.0, 1.0]);
            self.renderer.set_architecture_axis(&self.queue, axis);
            self.renderer.set_architecture_metrics(
                &self.queue,
                [
                    arch_metrics.floor_y,
                    arch_metrics.ceil_y,
                    arch_metrics.half_w,
                    if arch_metrics.has_ceiling { 1.0 } else { 0.0 },
                    arch_metrics.u_center,
                    arch_metrics.v_stage,
                    arch_metrics.pitch,
                    arch_metrics.lamp_y_offset,
                ],
            );
            self.renderer
                .set_architecture_triangles_with_surface_forms(
                    &self.queue,
                    &arch_forms,
                    &arch_carriers,
                )
                .map_err(|error| format!("window architecture carriers: {error}"))?;
        }
        let mut complex = FieldComplex::from_scene_sections(
            &scene,
            FIELD_COMPLEX_RADIUS,
            FIELD_COMPLEX_BOUNCES,
            GI_DIMS,
        )?;
        complex.update(scene.camera.position, scene.camera.forward(), 64.0);
        complex.flush();
        let level_frame = complex.prepare(scene.camera.position);
        scene.observed = Some(complex.observed_geometry_pages(&level_frame));
        let mesh_geometry = mesh_carrier.map(|carrier| carrier.geometry);
        let has_mesh = mesh_geometry.is_some();
        self.renderer.set_display_identity(has_mesh);
        if has_mesh {
            scene.options.exposure = 1.0;
        }
        let mesh_collider = mesh_geometry.as_ref().map(MeshCollider::build);
        if let Some(mesh) = mesh_geometry {
            scene.observed = Some(mesh);
        }
        scene.field_charts = complex.field_charts.clone();
        self.authored = scene.clone();
        if let Some(first) = observed.views.first() {
            scene.camera.position = first.position;
            scene.camera.yaw = first.yaw;
            scene.camera.pitch = first.pitch;
            scene.camera.fov_deg = first.fov_deg;
        }
        scene.panels.clear();
        scene.spheres.clear();
        scene.capsules.clear();
        self.scene = scene;
        self.complex = complex;
        self.bundle = path.to_path_buf();
        self.world_scene = None;
        self.support = runtime_support.map(|runtime| (runtime.support, runtime.eye));
        self.observed = observed;
        self.mesh_collider = mesh_collider;
        self.witness_mesh = has_mesh && applied_carrier.witness_warp;
        self.carrier = applied_carrier;
        self.carrier_dispatch = carrier_dispatch;
        self.seed = seed;
        self.field_texture = field_texture;
        self.carrier_records = carrier_records;
        self.walk_cell = walk_cell;
        self.scene_floor = scene_floor;
        if has_mesh {
            self.density_grid = density;
        } else {
            if let Some(grid) = density.as_ref() {
                crate::scene_runtime::upload_runtime_density(
                    &mut self.renderer,
                    &self.device,
                    &self.queue,
                    grid,
                    "window",
                    &resolved.config.density,
                );
            }
            self.density_grid = density;
        }
        self.frame_scale = frame_scale;
        self.resolved_config = resolved;
        self.walk_speed = frame_scale
            .map(|scale| SCENE_WALK_SPEED_SCALE * scale)
            .unwrap_or(DEFAULT_WALK_SPEED);
        self.walk_speed_override = self.resolved_config.config.walk.speed;
        self.actor = if self.session {
            match self.support.as_ref() {
                Some((field_support, _)) => Some(SessionActor::spawn_on_support(
                    &self.scene,
                    field_support,
                    self.scene.camera.yaw,
                )),
                None => Some(SessionActor::spawn(&self.scene)),
            }
        } else {
            None
        };
        self.interactables = if self.session {
            Interactable::spawn_all(&self.scene)
        } else {
            Vec::new()
        };
        self.interactions = 0;
        self.bot = (self.session && !self.interactables.is_empty())
            .then(|| SessionBot::new(self.interactables.len()));
        self.combat = (self.session && self.combat.is_some()).then(|| Combat::new(&self.scene));
        self.processes = process_timeline;
        self.style = crate::play::load_style(path).ok();
        self.billboards_uploaded = false;
        self.billboard_taken.clear();
        self.runtime_layers = crate::presentation::RuntimeLayerIds::default();
        self.ingest_runtime_processes();
        self.upload_runtime_billboards(&[]);
        Ok(())
    }

    fn overlay_layer(&self) -> crate::play::PlayOverlay {
        crate::play::PlayOverlay {
            rect: crate::overlay::layout_rect(self.config.width, self.config.height),
            width: crate::overlay::WIDTH as usize,
            height: crate::overlay::HEIGHT as usize,
            rgba: Vec::new(),
        }
    }

    /// Collapse runtime actor/HUD/viewmodel/interactable/billboard/overlay/
    /// body-plan layers onto the one process normal form, shared with headless.
    fn ingest_runtime_processes(&mut self) {
        let overlay = self.overlay_layer();
        match crate::presentation::RuntimeLayerIds::ingest(
            &mut self.processes,
            crate::presentation::RuntimeLayerInputs {
                style: self.style.as_ref(),
                actor: self.actor.as_ref(),
                interactables: &self.interactables,
                overlay: Some(&overlay),
                width: self.config.width,
                height: self.config.height,
            },
        ) {
            Ok(ids) => self.runtime_layers = ids,
            Err(error) => eprintln!("window process layer: {error}"),
        }
    }

    /// Compose world billboards through the shared PresentationFrame support
    /// transform/alpha/provenance path and upload them with the presented
    /// billboard transport (alpha stays in the record, crop RGBA unpremultiplied).
    fn upload_runtime_billboards(&mut self, taken: &[[f32; 3]]) {
        let billboards = match self.style.as_ref() {
            Some(style) if !style.billboards.is_empty() => {
                let presentation =
                    crate::presentation::PresentationFrame::compose(&self.processes);
                presentation.compose_billboards(style, &self.runtime_layers, taken)
            }
            _ => Ok(Vec::new()),
        };
        match billboards {
            Ok(billboards) => {
                if let Err(error) = self.renderer.set_presentation(
                    &self.device,
                    &self.queue,
                    rheo_dzog_render::room::PresentationUpload {
                        billboards: Some(&billboards),
                        screen_layers: None,
                        process_metadata: None,
                    },
                ) {
                    eprintln!("window presented billboards: {error}");
                }
            }
            Err(error) => eprintln!("window presented billboards: {error}"),
        }
        self.billboards_uploaded = true;
        self.billboard_taken = taken.to_vec();
    }

    fn finish_recording(&mut self) {
        if let (Some(dir), Some(video)) = (self.record_dir.as_ref(), self.record_video.as_ref())
            && self.frame_index > 0
        {
            if let Err(error) = crate::play::encode_video(dir, video, 30.0) {
                eprintln!("dzog-play video: {error}");
            }
        }
    }
}

fn menu_lines(
    bundle: &Path,
    frame: u32,
    width: u32,
    height: u32,
    playing: bool,
    recording: bool,
    error: Option<&str>,
    picker: Option<(&[PathBuf], usize)>,
) -> Vec<String> {
    let mut lines = vec![
        format!(
            "RHEOPLAY  {}",
            bundle
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("bundle")
        ),
        format!("FRAME {frame}   {width}x{height}"),
        "WASD/ARROWS MOVE   Q/E YAW".to_string(),
        "SPACE PLAY/PAUSE   R RECORD".to_string(),
        "B BUNDLES   F RESET   ESC QUIT".to_string(),
        format!(
            "{}   {}",
            if playing { "PLAY" } else { "PAUSE" },
            if recording { "RECORDING" } else { "IDLE" }
        ),
    ];
    if let Some(error) = error {
        lines.push(format!(
            "ERROR: {}",
            error.chars().take(64).collect::<String>()
        ));
    }
    if let Some((bundles, selected)) = picker {
        lines.push("BUNDLES  UP/DOWN  ENTER LOAD  ESC CLOSE".to_string());
        for (index, path) in bundles
            .iter()
            .enumerate()
            .skip(selected.saturating_sub(2))
            .take(7)
        {
            let name = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("?");
            lines.push(format!(
                "{} {}",
                if index == selected { ">" } else { " " },
                name.chars().take(40).collect::<String>()
            ));
        }
    }
    lines
}

#[allow(dead_code)] // exercised by the bundle-picker test
fn scan_bundles(dir: &Path) -> Vec<PathBuf> {
    let mut bundles: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "rheob")
        })
        .collect();
    bundles.sort();
    bundles
}

#[cfg(test)]
fn swept_move(position: &mut [f32; 3], delta: [f32; 3], min: [f32; 3], max: [f32; 3], radius: f32) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_menu_lists_and_marks_the_selected_bundle() {
        let bundles = vec![
            PathBuf::from("a.rheob"),
            PathBuf::from("b.rheob"),
            PathBuf::from("c.rheob"),
        ];
        let lines = menu_lines(
            Path::new("a.rheob"),
            3,
            480,
            270,
            false,
            false,
            None,
            Some((&bundles, 1)),
        );
        assert!(lines.iter().any(|line| line.contains("BUNDLES")));
        assert!(lines.iter().any(|line| line == "  a"));
        assert!(lines.iter().any(|line| line == "> b"));
    }

    #[test]
    fn bundle_picker_scans_only_rheob_files() {
        let dir = std::env::temp_dir().join(format!("rheo-picker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.rheob"), b"x").unwrap();
        std::fs::write(dir.join("a.rheob"), b"x").unwrap();
        std::fs::write(dir.join("note.txt"), b"x").unwrap();
        let bundles = scan_bundles(&dir);
        assert_eq!(bundles.len(), 2, "{bundles:?}");
        assert!(bundles[0].ends_with("a.rheob"));
        assert!(bundles[1].ends_with("b.rheob"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn window_adapter_shares_carrier_support_density_and_process_digests() {
        let bytes = crate::scene_runtime::tests::test_bundle();
        let path = crate::scene_runtime::tests::temp_bundle(&bytes);
        let headless = crate::scene_runtime::load_headless_runtime(&path).unwrap();
        let window = crate::scene_runtime::load_window_runtime(&path).unwrap();
        assert_eq!(headless.scene_digest(), window.scene_digest());
        assert_eq!(headless.carrier, window.carrier);
        assert_eq!(headless.effective_carrier(), window.effective_carrier());
        assert_eq!(headless.density_digest(), window.density_digest());
        assert_eq!(headless.support_digest(), window.support_digest());
        assert_eq!(headless.mesh_digest(), window.mesh_digest());
        assert_eq!(headless.observed_digest(), window.observed_digest());
        assert_eq!(
            headless.field_texture_digest(),
            window.field_texture_digest()
        );
        assert_eq!(headless.scene_floor, window.scene_floor);
        assert_eq!(headless.processes, window.processes);
        assert_eq!(
            headless.processes.manifest_json(),
            window.processes.manifest_json()
        );
        assert_eq!(
            headless.route_closure_diagnostics(),
            window.route_closure_diagnostics()
        );
        // Runtime layers ingested by the window presentation share the same
        // process normal form and world digest as the headless path.
        let style = crate::play::load_style(&path).unwrap();
        let actor = crate::play::SessionActor {
            position: [0.25, 0.0, -0.25],
            yaw: 0.4,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let items = vec![Interactable {
            position: [0.5, 0.0, -0.5],
            radius: 1.2,
            action: ActionKind::Pickup,
            state: 0,
            span: 0.0,
        }];
        let mut h = headless.processes.clone();
        let mut w = window.processes.clone();
        let ids_h = crate::presentation::RuntimeLayerIds::ingest(
            &mut h,
            crate::presentation::RuntimeLayerInputs {
                style: Some(&style),
                actor: Some(&actor),
                interactables: &items,
                overlay: None,
                width: 640,
                height: 360,
            },
        )
        .unwrap();
        let ids_w = crate::presentation::RuntimeLayerIds::ingest(
            &mut w,
            crate::presentation::RuntimeLayerInputs {
                style: Some(&style),
                actor: Some(&actor),
                interactables: &items,
                overlay: None,
                width: 640,
                height: 360,
            },
        )
        .unwrap();
        assert_eq!(ids_h, ids_w);
        let frame_h = crate::presentation::PresentationFrame::compose(&h);
        let frame_w = crate::presentation::PresentationFrame::compose(&w);
        assert_eq!(frame_h.world_digest(), frame_w.world_digest());
        assert_eq!(frame_h.recorded_json(), frame_w.recorded_json());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn swept_move_stops_at_the_wall_without_tunneling() {
        let mut position = [0.0, 1.0, 0.0];
        swept_move(
            &mut position,
            [100.0, 0.0, 100.0],
            [-5.0, 0.0, -4.0],
            [5.0, 4.0, 4.0],
            0.3,
        );
        // The nearer wall (z) limits the diagonal; x stops at 3.7 too.
        assert!((position[0] - 3.7).abs() < 1.0e-4, "{position:?}");
        assert!((position[2] - 3.7).abs() < 1.0e-4, "{position:?}");

        let mut position = [0.0, 1.0, 0.0];
        swept_move(
            &mut position,
            [100.0, 0.0, 0.0],
            [-5.0, 0.0, -4.0],
            [5.0, 4.0, 4.0],
            0.3,
        );
        assert!((position[0] - 4.7).abs() < 1.0e-4, "{position:?}");
    }
}

#[allow(dead_code)]
fn _path_type(_: &Path) {}

/// The GPU observed-radiance pass: the density crossing is the geometry and
/// the nearest recorded views' depth fields are solved for the output ray.
/// This replaces the CPU inverse warp in the interactive window.
struct ObservedGpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    sampler: wgpu::Sampler,
    scene: Option<(wgpu::Texture, u32, u32)>,
    indices: Vec<usize>,
    colour: Vec<wgpu::TextureView>,
    depth: Vec<wgpu::TextureView>,
    sizes: Vec<(u32, u32, u32, u32)>,
    dummy_colour: wgpu::TextureView,
    dummy_depth: wgpu::TextureView,
}

impl ObservedGpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("observed comp"),
            source: wgpu::ShaderSource::Wgsl(include_str!("observed_comp.wgsl").into()),
        });
        let texture = |binding: u32, filterable: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("observed comp layout"),
            entries: &[
                texture(0, true),
                texture(1, true),
                texture(2, true),
                texture(3, true),
                texture(4, true),
                texture(5, false),
                texture(6, false),
                texture(7, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("observed comp pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("observed comp pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("observed comp params"),
            size: 16 * 21,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("observed comp sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let dummy = |format: wgpu::TextureFormat| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("observed comp dummy"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &[0u8; 8],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: Some(1),
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            pipeline,
            layout,
            params,
            sampler,
            scene: None,
            indices: Vec::new(),
            colour: Vec::new(),
            depth: Vec::new(),
            sizes: Vec::new(),
            dummy_colour: dummy(wgpu::TextureFormat::Rgba8UnormSrgb),
            dummy_depth: dummy(wgpu::TextureFormat::R32Float),
        }
    }

    fn ensure_scene(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) {
        let sized = matches!(&self.scene, Some((_, w, h)) if *w == width && *h == height);
        if !sized {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("observed comp scene"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.scene = Some((texture, width, height));
        }
    }

    fn ensure_views(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        indices: &[usize],
        views: &[crate::play::ObservedView],
        window_debug: bool,
        depth_readback: bool,
    ) {
        if self.indices == indices {
            return;
        }
        self.indices = indices.to_vec();
        self.colour.clear();
        self.depth.clear();
        self.sizes.clear();
        for &index in indices {
            let view = &views[index];
            if window_debug {
                let valid = view.depth.iter().filter(|d| **d > 0.05).count();
                eprintln!(
                    "gpu observed: {} depth {}x{} valid {:.3} ({} samples)",
                    view.name,
                    view.depth_width,
                    view.depth_height,
                    valid as f32 / view.depth.len().max(1) as f32,
                    view.depth.len()
                );
            }
            let colour = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("observed comp colour"),
                size: wgpu::Extent3d {
                    width: view.width as u32,
                    height: view.height as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &colour,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &view.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(view.width as u32 * 4),
                    rows_per_image: Some(view.height as u32),
                },
                wgpu::Extent3d {
                    width: view.width as u32,
                    height: view.height as u32,
                    depth_or_array_layers: 1,
                },
            );
            let depth = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("observed comp depth"),
                size: wgpu::Extent3d {
                    width: view.depth_width as u32,
                    height: view.depth_height as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            // Rows must be 256-byte aligned for the copy; 360*4 = 1440 is
            // not, and the unpadded upload produced a mostly-zero depth
            // texture (measured: 61% of hit pixels had no witness depth).
            let row_bytes = view.depth_width * 4;
            let padded_row = row_bytes.div_ceil(256) * 256;
            let mut bytes = vec![0u8; padded_row * view.depth_height];
            for (y, line) in view.depth.chunks(view.depth_width).enumerate() {
                for (x, value) in line.iter().enumerate() {
                    let at = y * padded_row + x * 4;
                    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &depth,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row as u32),
                    rows_per_image: Some(view.depth_height as u32),
                },
                wgpu::Extent3d {
                    width: view.depth_width as u32,
                    height: view.depth_height as u32,
                    depth_or_array_layers: 1,
                },
            );
            if depth_readback {
                let read = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("depth readback"),
                    size: (padded_row * view.depth_height) as u64,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let mut encoder =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                encoder.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture: &depth,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: &read,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(padded_row as u32),
                            rows_per_image: Some(view.depth_height as u32),
                        },
                    },
                    wgpu::Extent3d {
                        width: view.depth_width as u32,
                        height: view.depth_height as u32,
                        depth_or_array_layers: 1,
                    },
                );
                queue.submit(Some(encoder.finish()));
                let slice = read.slice(..);
                let (tx, rx) = std::sync::mpsc::channel();
                slice.map_async(wgpu::MapMode::Read, move |r| {
                    let _ = tx.send(r);
                });
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                if let Ok(Ok(())) = rx.recv() {
                    let mapped = slice.get_mapped_range().unwrap();
                    let at = |x: usize, y: usize| {
                        f32::from_le_bytes([
                            mapped[y * padded_row + x * 4],
                            mapped[y * padded_row + x * 4 + 1],
                            mapped[y * padded_row + x * 4 + 2],
                            mapped[y * padded_row + x * 4 + 3],
                        ])
                    };
                    let mut valid = 0usize;
                    for y in 0..view.depth_height {
                        for x in 0..view.depth_width {
                            if at(x, y) > 0.05 {
                                valid += 1;
                            }
                        }
                    }
                    eprintln!(
                        "depth readback {}x{}: valid {:.3}, centre {:.3}, first {:.3}",
                        view.depth_width,
                        view.depth_height,
                        valid as f32 / (view.depth_width * view.depth_height) as f32,
                        at(view.depth_width / 2, view.depth_height / 2),
                        at(10, 10)
                    );
                    drop(mapped);
                    read.unmap();
                }
            }
            self.colour
                .push(colour.create_view(&wgpu::TextureViewDescriptor::default()));
            self.depth
                .push(depth.create_view(&wgpu::TextureViewDescriptor::default()));
            self.sizes.push((
                view.width as u32,
                view.height as u32,
                view.depth_width as u32,
                view.depth_height as u32,
            ));
        }
    }
}
