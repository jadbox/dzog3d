//! Authored sections and their one compile step.
//!
//! A seed or an agent program emits sections; this module carries each
//! section's activity and compiles the set into the one `RoomScene`. No GPU,
//! image, fit, or scene grammar belongs here.

use rheo_dzog_render::material::MaterialSection;
use rheo_dzog_render::room::{Capsule, Panel, Portal, RoomLight, RoomScene, Sphere};

pub(crate) fn panel(min: [f32; 3], max: [f32; 3], material: MaterialSection) -> Panel {
    Panel { min, max, material }
}

/// The authored sections of one seed, before they become a `RoomScene`.
/// Compilation is one place: section lists, shell bounds, and the observed
/// side sign meet here. A future pursuit adds sections to this set without
/// touching the renderer or the fit.
pub struct SectionSet {
    /// Authoring activity in [0, 1]; each section carries the value at
    /// insertion. Compilation keeps positive sections, so a family is a level
    /// set of the support fields, not a branch.
    activity: f32,
    side: f32,
    panels: Vec<(f32, Panel)>,
    capsules: Vec<(f32, Capsule)>,
    spheres: Vec<(f32, Sphere)>,
    lights: Vec<(f32, RoomLight)>,
    portals: Vec<Portal>,
    sectors: Vec<([f32; 3], [f32; 3])>,
}

impl SectionSet {
    pub(crate) fn new(side: f32) -> Self {
        Self {
            activity: 1.0,
            side,
            panels: Vec::new(),
            capsules: Vec::new(),
            spheres: Vec::new(),
            lights: Vec::new(),
            portals: Vec::new(),
            sectors: Vec::new(),
        }
    }

    pub(crate) fn set_activity(&mut self, activity: f32) {
        self.activity = activity.clamp(0.0, 1.0);
    }

    pub(crate) fn panel(&mut self, panel: Panel) {
        self.panels.push((self.activity, panel));
    }

    pub(crate) fn capsule(&mut self, capsule: Capsule) {
        self.capsules.push((self.activity, capsule));
    }

    pub(crate) fn sphere(&mut self, sphere: Sphere) {
        self.spheres.push((self.activity, sphere));
    }

    pub(crate) fn light(&mut self, light: RoomLight) {
        self.lights.push((self.activity, light));
    }

    pub(crate) fn relations(
        &mut self,
        portals: Vec<Portal>,
        sectors: Vec<([f32; 3], [f32; 3])>,
    ) {
        self.portals = portals;
        self.sectors = sectors;
    }

    pub(crate) fn compile(self, mut scene: RoomScene) -> RoomScene {
        // A section's activity is its presence. Full sections are solid;
        // fractions become the same support aperture the GI probes read, with
        // the section's area scaled by the fraction.
        let mut panels = Vec::new();
        let mut apertures = Vec::new();
        for (activity, panel) in self.panels {
            if activity >= 0.999 {
                panels.push(panel);
            } else if activity > 0.0 {
                let mut min = panel.min;
                let mut max = panel.max;
                let mut axis = 0usize;
                let mut extent = 0.0f32;
                for index in 0..3 {
                    let length = max[index] - min[index];
                    if length > extent {
                        extent = length;
                        axis = index;
                    }
                }
                max[axis] = min[axis] + extent * activity.clamp(0.0, 1.0);
                apertures.push((min, max, activity.clamp(0.0, 1.0)));
            }
        }
        scene.panels = panels;
        scene.options.fractional_apertures.extend(apertures);
        scene.capsules = self
            .capsules
            .into_iter()
            .filter(|(activity, _)| *activity > 0.0)
            .map(|(_, capsule)| capsule)
            .collect();
        scene.spheres = self
            .spheres
            .into_iter()
            .filter(|(activity, _)| *activity > 0.0)
            .map(|(_, sphere)| sphere)
            .collect();
        scene.lights = self
            .lights
            .into_iter()
            .filter(|(activity, _)| *activity > 0.0)
            .map(|(_, light)| light)
            .collect();
        scene.portals = self
            .portals
            .into_iter()
            .filter(|portal| portal.openness > 0.0)
            .collect();
        scene.sectors = self.sectors;
        if self.side < 0.0 {
            mirror_scene(&mut scene);
        }
        scene
    }
}

/// One proposed section: a thin patch on an existing surface, with observed
/// colour and inferred depth. The pursuit appends these to the authored set.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub albedo: [f32; 3],
    /// An oriented stroke (ivy, branch, slat) instead of a flat slab.
    pub stroke: Option<([f32; 3], [f32; 3], f32)>,
    /// The hit surface's material form, so a patch continues the surface
    /// instead of reading as a flat tile.
    pub material: Option<MaterialSection>,
}

/// Reflect the complex in x about the corridor centreline: an isometry, not a
/// second grammar. The red region's wall is observed, so the same sections can
/// sit on either side while identity stays provenance.
pub(crate) fn mirror_scene(scene: &mut RoomScene) {
    let centre = (scene.room_min[0] + scene.room_max[0]) * 0.5;
    let flip = |x: f32| 2.0 * centre - x;
    let bounds = |min: &mut [f32; 3], max: &mut [f32; 3]| {
        let a = flip(min[0]);
        let b = flip(max[0]);
        min[0] = a.min(b);
        max[0] = a.max(b);
    };
    for panel in &mut scene.panels {
        bounds(&mut panel.min, &mut panel.max);
    }
    for light in &mut scene.lights {
        light.position[0] = flip(light.position[0]);
        light.direction[0] = -light.direction[0];
    }
    for sphere in &mut scene.spheres {
        sphere.center[0] = flip(sphere.center[0]);
    }
    for capsule in &mut scene.capsules {
        capsule.a[0] = flip(capsule.a[0]);
        capsule.b[0] = flip(capsule.b[0]);
    }
    scene.camera.position[0] = flip(scene.camera.position[0]);
    scene.camera.yaw = -scene.camera.yaw;
    let (mut lo, mut hi) = (scene.room_min, scene.room_max);
    bounds(&mut lo, &mut hi);
    scene.room_min = lo;
    scene.room_max = hi;
    for (min, max) in &mut scene.sectors {
        bounds(min, max);
    }
    for portal in &mut scene.portals {
        bounds(&mut portal.min, &mut portal.max);
    }
    if let Some(sky) = &mut scene.sky {
        sky.sun_direction[0] = -sky.sun_direction[0];
    }
}

