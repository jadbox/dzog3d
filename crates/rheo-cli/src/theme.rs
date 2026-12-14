//! Observed style transfer: fit procedural surface materials from one source
//! frame and bind them to the bundle's own `scene` panels.
//!
//! The camera is an observer idempotent: each panel is projected through the
//! bundle's authored camera, the pixels that land on it become an observed
//! mask, and `rheo_algebra::fit_surface_material` returns the `MaterialForm`
//! and colour pair. Panels with no observed pixels keep their authored values
//! and are reported `Unknown`. No game name, no per-panel authoring.

use std::path::Path;

use serde_json::{Map, Value};

#[derive(Clone, Debug)]
struct Panel {
    min: [f32; 3],
    max: [f32; 3],
    index: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    position: [f32; 3],
    yaw: f32,
    pitch: f32,
    fov_deg: f32,
}

impl Camera {
    pub fn position(&self) -> [f32; 3] {
        self.position
    }

    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    pub fn fov_deg(&self) -> f32 {
        self.fov_deg
    }

    fn basis(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let forward = [sy * cp, sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [
            right[1] * forward[2] - right[2] * forward[1],
            right[2] * forward[0] - right[0] * forward[2],
            right[0] * forward[1] - right[1] * forward[0],
        ];
        (forward, right, up)
    }
}

fn vec3(v: &Value) -> Option<[f32; 3]> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()? as f32,
        a.get(1)?.as_f64()? as f32,
        a.get(2)?.as_f64()? as f32,
    ])
}

/// The camera a scene names, for callers that score through it directly.
pub fn parse_camera_public(scene: &Value) -> Option<Camera> {
    parse_camera(scene)
}

fn parse_camera(scene: &Value) -> Option<Camera> {
    let cam = scene.get("camera")?;
    Some(Camera {
        position: vec3(cam.get("position")?)?,
        yaw: cam.get("yaw")?.as_f64()? as f32,
        pitch: cam.get("pitch").and_then(Value::as_f64).unwrap_or(0.0) as f32,
        fov_deg: cam.get("fov_deg").and_then(Value::as_f64).unwrap_or(70.0) as f32,
    })
}

/// Mean direct irradiance at a panel from the seed's own lights. The same law
/// the renderer applies (inverse-square with the 0.6 m softening floor) sampled
/// over the face, so the fit and the render agree.
fn panel_irradiance(panel: &Panel, lights: &[([f32; 3], f32)]) -> f32 {
    // No light field means no de-lighting claim: the fit is the identity.
    if lights.is_empty() {
        return 1.0;
    }
    let extent = [
        panel.max[0] - panel.min[0],
        panel.max[1] - panel.min[1],
        panel.max[2] - panel.min[2],
    ];
    let axis = (0..3)
        .min_by(|a, b| extent[*a].total_cmp(&extent[*b]))
        .unwrap_or(1);
    let (u_axis, v_axis) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let mut total = 0.0f32;
    let mut samples = 0.0f32;
    for u in 0..5 {
        for v in 0..5 {
            let mut p = [0.0f32; 3];
            p[axis] = (panel.min[axis] + panel.max[axis]) * 0.5;
            p[u_axis] = panel.min[u_axis] + extent[u_axis] * (u as f32 + 0.5) / 5.0;
            p[v_axis] = panel.min[v_axis] + extent[v_axis] * (v as f32 + 0.5) / 5.0;
            for (position, intensity) in lights {
                let d = [position[0] - p[0], position[1] - p[1], position[2] - p[2]];
                let d2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(0.25);
                let ndotl = (d[axis] / d2.sqrt()).abs();
                total += intensity * ndotl / (0.6 + d2);
            }
            samples += 1.0;
        }
    }
    (total / samples).max(1.0e-3)
}

fn parse_panels(scene: &Value) -> Vec<Panel> {
    let Some(list) = scene.get("panels").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .enumerate()
        .filter_map(|(index, p)| {
            Some(Panel {
                min: vec3(p.get("min")?)?,
                max: vec3(p.get("max")?)?,
                index,
            })
        })
        .collect()
}

/// Slab test: distance along `dir` to the first hit inside `[min, max]`.
fn slab(o: [f32; 3], d: [f32; 3], min: [f32; 3], max: [f32; 3]) -> Option<f32> {
    let mut t0 = 0.0f32;
    let mut t1 = f32::INFINITY;
    for i in 0..3 {
        if d[i].abs() < 1.0e-8 {
            if o[i] < min[i] || o[i] > max[i] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / d[i];
        let mut ta = (min[i] - o[i]) * inv;
        let mut tb = (max[i] - o[i]) * inv;
        if ta > tb {
            std::mem::swap(&mut ta, &mut tb);
        }
        t0 = t0.max(ta);
        t1 = t1.min(tb);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// One observed frame and the camera it was taken from.
///
/// The camera is `Provenance::Observed` when it comes from reconstruction
/// (COLMAP / bundle), and `Provenance::Hypothesized` when the caller supplies a
/// stand-in viewpoint. The distinction is written per panel, never upgraded.
pub struct View<'a> {
    pub image: &'a image::RgbImage,
    pub camera: Camera,
    pub provenance: &'static str,
}

impl<'a> View<'a> {
    pub fn observed(image: &'a image::RgbImage, camera: Camera) -> Self {
        Self {
            image,
            camera,
            provenance: "observed",
        }
    }

    pub fn hypothesized(image: &'a image::RgbImage, camera: Camera) -> Self {
        Self {
            image,
            camera,
            provenance: "inferred",
        }
    }
}

/// Per-panel evidence accumulated across every observer.
#[derive(Clone, Debug)]
pub struct PanelEvidence {
    /// Pixel-weighted mean observed colour across all views.
    pub color: [f32; 3],
    pub accent: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    /// Best-conditioned single view: `(kind, depth, scale, anisotropy, pitch_m)`.
    pub form: (u32, f32, f32, f32, f32),
    pub pixels: usize,
    pub views: usize,
    pub provenance: &'static str,
}

/// Project every panel through every observer and fit each visible surface.
///
/// Colour is a scalar per panel, so it is averaged across all observers weighted
/// by observed pixel count. Pitch/anisotropy need a well-resolved patch, so they
/// come from the single best-conditioned view. A panel seen only from a
/// hypothesized viewpoint is recorded `inferred`; a panel seen from any
/// observed viewpoint is `observed`.
pub fn fit_scene_style(
    scene: &mut Value,
    views: &[View<'_>],
    px_per_metre: f32,
) -> Result<StyleFitReport, String> {
    if views.is_empty() {
        return Err("theme fit needs at least one view".into());
    }
    let panels = parse_panels(scene);
    if panels.is_empty() {
        return Err("scene has no panels".into());
    }
    let mut lights: Vec<([f32; 3], f32)> = scene
        .get("lights")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|light| {
                    let position = vec3(light.get("position")?)?;
                    let intensity = light.get("intensity").and_then(Value::as_f64)? as f32;
                    Some((position, intensity))
                })
                .collect()
        })
        .unwrap_or_default();
    // Hold the illuminance, not the bulb: scale the seed's own sources so the
    // observed panel class receives unit irradiance. The fit then writes a
    // reflectance near the observed radiance, and re-lighting reproduces the
    // observation instead of adding a second exposure.
    //
    // The measure is the median over the fitted panels. A room-centre variant
    // was tried to make the scale invariant to a panel grid; it measured fit
    // 34.23 -> 34.81 and holdout 61.10 -> 64.32, so the panel median is the
    // measured law and the tile grid it would have protected is refuted.
    if !lights.is_empty() && !panels.is_empty() {
        let mut values: Vec<f32> = panels
            .iter()
            .map(|panel| panel_irradiance(panel, &lights))
            .collect();
        values.sort_by(f32::total_cmp);
        let median = values[values.len() / 2].max(1.0e-3);
        let gain = 1.0 / median;
        for (_, intensity) in lights.iter_mut() {
            *intensity *= gain;
        }
        if let Some(entries) = scene.get_mut("lights").and_then(Value::as_array_mut) {
            for entry in entries.iter_mut() {
                if let Some(value) = entry.get("intensity").and_then(Value::as_f64) {
                    entry["intensity"] = serde_json::json!(value as f32 * gain);
                }
            }
        }
    }

    // Separate accumulators per provenance rank. Observed evidence outranks
    // inferred: a hypothesized view may only fill panels that no observed view
    // reached. Averaging the two together would let a guess degrade a
    // measurement (measured: 0.0400 -> 0.0754 before this split).
    let mut colour_sum = [[0.0f32; 3]; 2].map(|c| vec![c; panels.len()]);
    let mut accent_sum = [[0.0f32; 3]; 2].map(|c| vec![c; panels.len()]);
    let mut rough_sum = [vec![0.0f32; panels.len()], vec![0.0f32; panels.len()]];
    let mut metal_sum = [vec![0.0f32; panels.len()], vec![0.0f32; panels.len()]];
    let mut weight = [vec![0.0f32; panels.len()], vec![0.0f32; panels.len()]];
    let mut best = vec![None::<PanelEvidence>; panels.len()];
    // Rank: an observed view always outranks a hypothesized one; within the
    // same provenance the best-resolved patch wins.
    let mut best_rank = vec![(0u8, 0usize); panels.len()];
    let mut seen = vec![false; panels.len()];
    let mut observed_seen = vec![false; panels.len()];

    for view in views {
        let (w, h) = (view.image.width() as usize, view.image.height() as usize);
        let rgb: Vec<[f32; 3]> = view
            .image
            .pixels()
            .map(|p| {
                [
                    p[0] as f32 / 255.0,
                    p[1] as f32 / 255.0,
                    p[2] as f32 / 255.0,
                ]
            })
            .collect();
        let owner = panel_ids(&view.camera, &panels, w, h);
        let mut votes: Vec<Vec<usize>> = vec![Vec::new(); panels.len()];
        for (i, &o) in owner.iter().enumerate() {
            if o != u32::MAX {
                votes[o as usize].push(i);
            }
        }
        for (i, pixels) in votes.iter().enumerate() {
            if pixels.len() < 64 {
                continue;
            }
            seen[i] = true;
            if view.provenance == "observed" {
                observed_seen[i] = true;
            }
            let mut mask = vec![false; w * h];
            for &p in pixels {
                mask[p] = true;
            }
            // De-light: the fitted colour is a reflectance, so it must be the
            // observed radiance divided by the light that produced it. Without
            // this the fit re-counts the source's illumination, a shaded surface
            // becomes near-black paint, and the field's own lights paint a pool
            // on it that the footage never had.
            // De-light with the seed's own light field at this panel: the
            // fitted colour is reflectance = observed radiance / irradiance,
            // so re-lighting it reproduces the observation. Fitting the
            // radiance as albedo double-counts light and over-brightens.
            let irradiance = panel_irradiance(&panels[i], &lights);
            let Some(fit) =
                rheo_algebra::fit_surface_material_lit(&rgb, w, h, &mask, px_per_metre, irradiance)
            else {
                continue;
            };
            let rank = if view.provenance == "observed" {
                0usize
            } else {
                1usize
            };
            let n = pixels.len() as f32;
            for k in 0..3 {
                colour_sum[rank][i][k] += fit.base[k] * n;
                accent_sum[rank][i][k] += fit.accent[k] * n;
            }
            rough_sum[rank][i] += fit.roughness * n;
            metal_sum[rank][i] += fit.metallic * n;
            weight[rank][i] += n;
            let candidate = (
                if view.provenance == "observed" {
                    1u8
                } else {
                    0u8
                },
                pixels.len(),
            );
            if candidate > best_rank[i] {
                best_rank[i] = candidate;
                best[i] = Some(PanelEvidence {
                    color: fit.base,
                    accent: fit.accent,
                    roughness: fit.roughness,
                    metallic: fit.metallic,
                    form: (
                        fit.form.kind,
                        fit.form.depth,
                        fit.form.scale,
                        fit.form.anisotropy,
                        fit.pitch_m,
                    ),
                    pixels: pixels.len(),
                    views: 1,
                    provenance: view.provenance,
                });
            }
        }
    }

    let mut report = StyleFitReport::default();
    for (i, panel) in panels.iter().enumerate() {
        let Some(evidence) = best[i].as_ref() else {
            continue;
        };
        // Projection: choose the highest-confidence rank with any evidence.
        let rank = if weight[0][i] > 0.0 { 0 } else { 1 };
        let inv = 1.0 / weight[rank][i].max(1.0e-6);
        let Some(entry) = scene
            .get_mut("panels")
            .and_then(Value::as_array_mut)
            .and_then(|a| a.get_mut(panel.index))
            .and_then(Value::as_object_mut)
        else {
            report.unknown += 1;
            continue;
        };
        write_color(
            entry,
            "albedo",
            [
                colour_sum[rank][i][0] * inv,
                colour_sum[rank][i][1] * inv,
                colour_sum[rank][i][2] * inv,
            ],
        );
        write_color(
            entry,
            "accent",
            [
                accent_sum[rank][i][0] * inv,
                accent_sum[rank][i][1] * inv,
                accent_sum[rank][i][2] * inv,
            ],
        );
        entry.insert("form".into(), Value::from(evidence.form.0));
        entry.insert("form_depth".into(), Value::from(evidence.form.1));
        entry.insert("form_scale".into(), Value::from(evidence.form.2));
        entry.insert("form_anisotropy".into(), Value::from(evidence.form.3));
        entry.insert("roughness".into(), Value::from(rough_sum[rank][i] * inv));
        entry.insert("metallic".into(), Value::from(metal_sum[rank][i] * inv));
        entry.insert(
            "style_provenance".into(),
            Value::from(if rank == 0 { "observed" } else { "inferred" }),
        );
        if rank == 0 {
            report.observed += 1;
        } else {
            report.hypothesized += 1;
        }
        let _ = (seen[i], evidence.views);
    }

    // Relation propagation. A panel no observer reached still belongs to a
    // surface relation: same thin axis, same side of the room. Fill it from the
    // panels of its own class and label it `inferred`. Composition by relation
    // is the lawful completion; inventing a camera would not be.
    let room_mid = scene
        .get("room")
        .and_then(|r| Some((vec3(r.get("min")?)?, vec3(r.get("max")?)?)))
        .map(|(lo, hi)| {
            [
                0.5 * (lo[0] + hi[0]),
                0.5 * (lo[1] + hi[1]),
                0.5 * (lo[2] + hi[2]),
            ]
        })
        .unwrap_or([0.0; 3]);
    let classes: Vec<PanelClass> = panels
        .iter()
        .map(|p| panel_class(p.min, p.max, room_mid))
        .collect();
    let mut class_style: Vec<Option<PanelEvidence>> = vec![None; panels.len()];
    for (i, panel) in panels.iter().enumerate() {
        let Some(evidence) = best[i].as_ref() else {
            continue;
        };
        let rank = if weight[0][i] > 0.0 { 0 } else { 1 };
        let inv = 1.0 / weight[rank][i].max(1.0e-6);
        let candidate = PanelEvidence {
            color: [
                colour_sum[rank][i][0] * inv,
                colour_sum[rank][i][1] * inv,
                colour_sum[rank][i][2] * inv,
            ],
            accent: [
                accent_sum[rank][i][0] * inv,
                accent_sum[rank][i][1] * inv,
                accent_sum[rank][i][2] * inv,
            ],
            roughness: rough_sum[rank][i] * inv,
            metallic: metal_sum[rank][i] * inv,
            form: evidence.form,
            pixels: evidence.pixels,
            views: evidence.views,
            provenance: if rank == 0 { "observed" } else { "inferred" },
        };
        // Best-supported member of the class speaks for it: observed outranks
        // hypothesized, then the best-resolved patch wins.
        let slot = &mut class_style[panel.index];
        let replace = match slot.as_ref() {
            None => true,
            Some(current) => {
                (candidate.provenance == "observed" && current.provenance != "observed")
                    || (candidate.provenance == current.provenance
                        && candidate.pixels > current.pixels)
            }
        };
        if replace {
            *slot = Some(candidate);
        }
        let _ = classes[i];
    }
    for (i, panel) in panels.iter().enumerate() {
        if best[i].is_some() {
            continue;
        }
        let class = classes[i];
        let source = panels.iter().enumerate().find_map(|(j, other)| {
            if classes[j] != class {
                return None;
            }
            class_style[other.index].clone()
        });
        let Some(style) = source else {
            report.unknown += 1;
            continue;
        };
        let Some(entry) = scene
            .get_mut("panels")
            .and_then(Value::as_array_mut)
            .and_then(|a| a.get_mut(panel.index))
            .and_then(Value::as_object_mut)
        else {
            report.unknown += 1;
            continue;
        };
        write_color(entry, "albedo", style.color);
        write_color(entry, "accent", style.accent);
        entry.insert("form".into(), Value::from(style.form.0));
        entry.insert("form_depth".into(), Value::from(style.form.1));
        entry.insert("form_scale".into(), Value::from(style.form.2));
        entry.insert("form_anisotropy".into(), Value::from(style.form.3));
        entry.insert("roughness".into(), Value::from(style.roughness));
        entry.insert("metallic".into(), Value::from(style.metallic));
        entry.insert("style_provenance".into(), Value::from("inferred"));
        entry.insert(
            "style_relation".into(),
            Value::from(format!("axis{}:side{}", class.axis, class.side)),
        );
        report.propagated += 1;
    }
    let summary = if observed_seen.iter().any(|&s| s) {
        "observed_frame"
    } else {
        "inferred_frame"
    };
    fit_body_colors(scene);
    if let Some(obj) = scene.as_object_mut() {
        obj.insert("style_provenance".into(), Value::from(summary));
    }
    Ok(report)
}

/// A body's reflectance is not observed: no view masks a cylinder's surface and
/// no track states its material. It takes the space's own fitted reflectance —
/// the per-channel median panel albedo — because a body is a surface of the same
/// room, not a separate material. The alternative is an invented constant, and
/// a beige one measured 14 MAE worse than the room it stands in. A body that
/// already carries an observed appearance is never overwritten.
fn fit_body_colors(scene: &mut Value) {
    let Some(panels) = scene.get("panels").and_then(Value::as_array) else {
        return;
    };
    let mut channels: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for panel in panels {
        let Some(albedo) = panel.get("albedo").and_then(Value::as_array) else {
            continue;
        };
        for (channel, value) in channels.iter_mut().zip(albedo) {
            if let Some(value) = value.as_f64() {
                channel.push(value as f32);
            }
        }
    }
    let mut color = [0.0f32; 3];
    for (values, channel) in channels.iter_mut().zip(color.iter_mut()) {
        if values.is_empty() {
            return;
        }
        values.sort_by(f32::total_cmp);
        *channel = values[values.len() / 2];
    }
    let Some(bodies) = scene.get_mut("capsules").and_then(Value::as_array_mut) else {
        return;
    };
    for body in bodies {
        // A body that states its own appearance (an observed crop) is never
        // overwritten by the room's fallback. The fallback itself is re-derived
        // on every pass, so a body follows the panels' final calibration.
        match body.get("appearance_provenance").and_then(Value::as_str) {
            None | Some("inferred-space-reflectance") => {}
            Some(_) => continue,
        }
        body["color"] = Value::Array(vec![
            Value::from(round3(color[0])),
            Value::from(round3(color[1])),
            Value::from(round3(color[2])),
        ]);
        body["appearance_provenance"] = Value::from("inferred-space-reflectance");
    }
}

/// Which surface relation a panel belongs to, read from its own geometry and
/// its side of the room. This is a relation, not a category: two panels share a
/// class when they are thin along the same axis and sit on the same side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelClass {
    /// Index of the thin axis (the surface normal direction).
    pub axis: usize,
    /// `-1` or `+1`: which side of the room centre the panel sits on.
    pub side: i8,
}

/// Classify a panel from its AABB and the room it belongs to.
pub fn panel_class(min: [f32; 3], max: [f32; 3], room_mid: [f32; 3]) -> PanelClass {
    let ext = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let mut axis = 0usize;
    for i in 1..3 {
        if ext[i] < ext[axis] {
            axis = i;
        }
    }
    let mid = 0.5 * (min[axis] + max[axis]);
    // A horizontal normal separates a support from a cover: floor and ceiling are
    // different functions and keep their side. A vertical normal separates two
    // walls of the same enclosure, which share a material family.
    let side = if axis == 1 {
        if mid >= room_mid[axis] { 1 } else { -1 }
    } else {
        0
    };
    PanelClass { axis, side }
}

/// What the fit actually achieved, split by how each panel earned its style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleFitReport {
    /// Panels with direct observed pixel evidence.
    pub observed: usize,
    /// Panels with direct but hypothesized pixel evidence.
    pub hypothesized: usize,
    /// Panels with no direct evidence, filled from their surface relation.
    pub propagated: usize,
    /// Panels with neither evidence nor a supported relation.
    pub unknown: usize,
}

impl StyleFitReport {
    pub fn fitted(&self) -> usize {
        self.observed + self.hypothesized + self.propagated
    }
}

fn write_color(entry: &mut Map<String, Value>, key: &str, c: [f32; 3]) {
    entry.insert(
        key.into(),
        Value::Array(vec![
            Value::from(round3(c[0])),
            Value::from(round3(c[1])),
            Value::from(round3(c[2])),
        ]),
    );
}

fn round3(v: f32) -> f64 {
    ((v.clamp(0.0, 1.0) as f64) * 1000.0).round() / 1000.0
}

/// Project every panel through one camera; each pixel carries the index of the
/// nearest panel it hits (`u32::MAX` for free space). One observer, one pass.
fn panel_ids(camera: &Camera, panels: &[Panel], w: usize, h: usize) -> Vec<u32> {
    let (forward, right, up) = camera.basis();
    let tan_half = (camera.fov_deg.to_radians() * 0.5).tan();
    let aspect = w as f32 / h as f32;
    let mut owner = vec![u32::MAX; w * h];
    for y in 0..h {
        let v = (1.0 - 2.0 * (y as f32 + 0.5) / h as f32) * tan_half;
        for x in 0..w {
            let u = (2.0 * (x as f32 + 0.5) / w as f32 - 1.0) * tan_half * aspect;
            let mut ray = [
                forward[0] + right[0] * u + up[0] * v,
                forward[1] + right[1] * u + up[1] * v,
                forward[2] + right[2] * u + up[2] * v,
            ];
            let len = (ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2]).sqrt();
            if len < 1.0e-6 {
                continue;
            }
            for c in &mut ray {
                *c /= len;
            }
            let mut best = f32::INFINITY;
            let mut hit = u32::MAX;
            for (i, panel) in panels.iter().enumerate() {
                if let Some(t) = slab(camera.position, ray, panel.min, panel.max) {
                    if t > 1.0e-4 && t < best {
                        best = t;
                        hit = i as u32;
                    }
                }
            }
            owner[y * w + x] = hit;
        }
    }
    owner
}

/// The bundle's own camera, exposed so a view with no supplied pose can use it.
pub fn bundle_camera(scene: &Value) -> Option<Camera> {
    parse_camera(scene)
}

/// Load an observer pose: `{position:[x,y,z], yaw, pitch?, fov_deg?}`.
///
/// This is the schema of every camera the generator already writes (bundle
/// `scene.camera`, `ecrs/evidence` poses), so no second convention exists.
/// Does the seed's geometry explain what one camera actually saw?
///
/// For every reconstructed point this camera observed, cast the ray from the
/// camera through the point and ask the seed's panels whether the point is the
/// **first surface** along that ray. A registered pose *predicts* its own points;
/// a wrong pose sends the rays past them and mismatches.
///
/// This is the texture-free gate P1 needs. A panel is one flat albedo, so no
/// statistic computed from colour is pose-sensitive (measured: a wrong session
/// scored *better* on colour, 0.1216 vs 0.1389). Geometry is: the point sets and
/// the panels are both in the same recorded frame, and only a correct pose makes
/// them agree.
/// The observer's body radius. A fitted surface closer than this to a pose
/// cannot occlude it: the pose stands in free space, so the patch is inside the
/// observer, which is a fit/registration margin.
const OBSERVER_CLEARANCE: f32 = 0.35;

pub fn point_panel_consistency(
    scene: &Value,
    camera: &Camera,
    frame: &SceneFrame,
    evidence: &Value,
    camera_name: &str,
    planes: &[([f32; 3], f32, f32)],
) -> (usize, usize, usize) {
    let panels = parse_panels(scene);
    // The analysis shell: fitted planes with their measured patches, in evidence
    // coordinates, re-expressed in the bundle's frame. This is the richer shell:
    // a point belongs to a surface only inside that surface's patch, so a
    // different corridor's points cannot pass by sitting near a box face.
    let shell: Vec<(
        [f32; 3],
        f32,
        f32,
        [f32; 3],
        [f32; 3],
        [f32; 3],
        [f32; 2],
        [f32; 2],
        f32,
    )> = scene
        .get("shell")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|plane| {
                    Some((
                        vec3(plane.get("normal")?)?,
                        plane.get("offset")?.as_f64()? as f32,
                        plane.get("residual")?.as_f64()? as f32,
                        vec3(plane.get("centroid")?)?,
                        vec3(plane.get("u")?)?,
                        vec3(plane.get("v")?)?,
                        [
                            plane.get("min_uv")?.as_array()?[0].as_f64()? as f32,
                            plane.get("min_uv")?.as_array()?[1].as_f64()? as f32,
                        ],
                        [
                            plane.get("max_uv")?.as_array()?[0].as_f64()? as f32,
                            plane.get("max_uv")?.as_array()?[1].as_f64()? as f32,
                        ],
                        plane.get("margin").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let shell_world: Vec<(
        [f32; 3],
        f32,
        [f32; 3],
        [f32; 3],
        [f32; 3],
        [f32; 2],
        [f32; 2],
        f32,
        f32,
    )> = shell
        .iter()
        .map(
            |(normal, offset, residual, centroid, u, v, lo, hi, margin)| {
                let nw = frame.direction(*normal);
                let dw = frame.scale
                    * (nw[0] * frame.origin[0]
                        + nw[1] * frame.origin[1]
                        + nw[2] * frame.origin[2]
                        + *offset);
                (
                    nw,
                    dw,
                    frame.point(*centroid),
                    frame.direction(*u),
                    frame.direction(*v),
                    [lo[0] * frame.scale, lo[1] * frame.scale],
                    [hi[0] * frame.scale, hi[1] * frame.scale],
                    margin * frame.scale,
                    residual * frame.scale,
                )
            },
        )
        .collect();
    // Interior bodies are surfaces too. The seed now carries the fit's cylinders
    // as capsules, so a point on a crate is explained by a body rather than read
    // as shell incoherence.
    let props: Vec<([f32; 3], [f32; 3], f32)> = scene
        .get("capsules")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|c| {
                    Some((
                        vec3(c.get("a")?)?,
                        vec3(c.get("b")?)?,
                        c.get("radius")?.as_f64()? as f32,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    // The realised space is the fragment the seed built, not the whole
    // reconstruction: a point outside the room's shell cannot be explained by a
    // panel and is not evidence about this scene.
    let room = (
        scene.get("room").and_then(|r| vec3(r.get("min")?)),
        scene.get("room").and_then(|r| vec3(r.get("max")?)),
    );
    let (Some(room_min), Some(room_max)) = room else {
        return (0, 0, 0);
    };
    // Inset, not padded: a shell is a few centimetres thick, so a padded domain
    // admits points just behind a wall, which then read as a miss for the right
    // pose. A point has to be inside the realised space to be evidence about it.
    let margin = -0.05;
    let inside =
        |p: [f32; 3]| (0..3).all(|i| p[i] >= room_min[i] - margin && p[i] <= room_max[i] + margin);
    let Some(points) = evidence.get("points").and_then(Value::as_array) else {
        return (0, 0, 0);
    };
    // The observed uv defines the ray; the point must lie on it at the first
    // surface's depth. A shuffled coordinate no longer shares the observation's
    // ray, so the null cannot pass by being near some face. `RHEO_REL_RAY=0`
    // restores the old point-ray proximity for the ablation.
    let ray_frame = if std::env::var("RHEO_REL_RAY")
        .map(|value| value != "0")
        .unwrap_or(true)
    {
        let intrinsic = evidence.get("intrinsics").and_then(|k| {
            Some([
                k.get("fx")?.as_f64()? as f32,
                k.get("fy")?.as_f64()? as f32,
                k.get("cx")?.as_f64()? as f32,
                k.get("cy")?.as_f64()? as f32,
            ])
        });
        let rotation = evidence
            .get("cameras")
            .and_then(Value::as_array)
            .and_then(|list| {
                list.iter()
                    .find(|c| c.get("name").and_then(Value::as_str) == Some(camera_name))
            })
            .and_then(|c| c.get("quaternion"))
            .and_then(Value::as_array)
            .and_then(|q| {
                if q.len() != 4 {
                    return None;
                }
                let w = q[0].as_f64()? as f32;
                let x = q[1].as_f64()? as f32;
                let y = q[2].as_f64()? as f32;
                let z = q[3].as_f64()? as f32;
                Some([
                    [
                        1.0 - 2.0 * (y * y + z * z),
                        2.0 * (x * y - w * z),
                        2.0 * (x * z + w * y),
                    ],
                    [
                        2.0 * (x * y + w * z),
                        1.0 - 2.0 * (x * x + z * z),
                        2.0 * (y * z - w * x),
                    ],
                    [
                        2.0 * (x * z - w * y),
                        2.0 * (y * z + w * x),
                        1.0 - 2.0 * (x * x + y * y),
                    ],
                ])
            });
        intrinsic.zip(rotation)
    } else {
        None
    };
    // Two faces of coherence, because a shell can be right about *where* a
    // surface is and wrong about whether it occludes the observer. The
    // first-hit face asks for visibility; the surface face asks whether a
    // published patch passes through the held-out point, at the reconstruction's
    // own noise scale. A camera path that grazes a fitted wall plane (by a few
    // centimetres) fails the first and passes the second, and that failure is
    // about the camera's margin, not about the surface.
    let surface_hit = |point: [f32; 3], tolerance: f32| {
        shell_world
            .iter()
            .any(|(normal, offset, centroid, u, v, lo, hi, _, _)| {
                let normal_distance =
                    (normal[0] * point[0] + normal[1] * point[1] + normal[2] * point[2] + offset)
                        .abs();
                if normal_distance > tolerance {
                    return false;
                }
                let delta = [
                    point[0] - centroid[0],
                    point[1] - centroid[1],
                    point[2] - centroid[2],
                ];
                let hu = delta[0] * u[0] + delta[1] * u[1] + delta[2] * u[2];
                let hv = delta[0] * v[0] + delta[1] * v[1] + delta[2] * v[2];
                hu >= lo[0] && hu <= hi[0] && hv >= lo[1] && hv <= hi[1]
            })
    };
    // A body is a surface too. The seed carries the fit's posts as capsules, and
    // a point on a post is excluded from plane support by the cylinder law, so
    // without this the surface face reads every post as unexplained (measured:
    // film surface 0.280 -> ... and v4 0.999 -> 0.858 when the capsules landed).
    // A body's surface is the set `gap == 0`: measured to the segment, less the
    // radius. A point on a body is explained by it, and the same body cannot
    // occlude it (the chord to a point on a post is shorter than the ray).
    let gap = |point: [f32; 3], body: &([f32; 3], [f32; 3], f32)| -> f32 {
        let (a, b, radius) = *body;
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ap = [point[0] - a[0], point[1] - a[1], point[2] - a[2]];
        let length = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
        let s = if length < 1.0e-9 {
            0.0
        } else {
            ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / length).clamp(0.0, 1.0)
        };
        let near = [a[0] + ab[0] * s, a[1] + ab[1] * s, a[2] + ab[2] * s];
        let d = [point[0] - near[0], point[1] - near[1], point[2] - near[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - radius
    };
    let body_distance = |point: [f32; 3]| -> f32 {
        props
            .iter()
            .map(|body| gap(point, body))
            .fold(f32::INFINITY, f32::min)
    };
    let (mut agree, mut total) = (0usize, 0usize);
    let mut surface = 0usize;

    for point in points {
        let seen_uv = point
            .get("observations")
            .and_then(Value::as_array)
            .and_then(|list| {
                list.iter()
                    .find(|o| o.get("camera").and_then(Value::as_str) == Some(camera_name))
            })
            .and_then(|o| o.get("uv"))
            .and_then(Value::as_array)
            .and_then(|uv| Some([uv.first()?.as_f64()? as f32, uv.get(1)?.as_f64()? as f32]));
        let Some(uv) = seen_uv else {
            continue;
        };
        let Some(xyz) = point.get("xyz").and_then(vec3) else {
            continue;
        };
        let world = frame.point(xyz);
        if !inside(world) {
            continue;
        }
        // Provenance, not tolerance: a point is shell evidence only when it is an
        // inlier of a *plane* the fit published, at that plane's own residual. A
        // crate or a pillar is a cylinder, not a plane, so it leaves the set —
        // which is the honest reason to exclude it, and it stops a legitimate
        // object from reading as shell incoherence.
        if !planes.is_empty() {
            let ev_xyz = xyz;
            let is_plane_inlier = planes.iter().any(|(normal, offset, residual)| {
                let d = (normal[0] * ev_xyz[0]
                    + normal[1] * ev_xyz[1]
                    + normal[2] * ev_xyz[2]
                    + offset)
                    .abs();
                d <= residual.max(1.0e-3)
            });
            if !is_plane_inlier {
                continue;
            }
        }
        let offset = [
            world[0] - camera.position()[0],
            world[1] - camera.position()[1],
            world[2] - camera.position()[2],
        ];
        let distance =
            (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
        if distance < 1.0e-3 {
            continue;
        }
        let mut ray = [
            offset[0] / distance,
            offset[1] / distance,
            offset[2] / distance,
        ];
        let mut along = distance;
        let mut perp = 0.0f32;
        let mut ray_anchored = false;
        if let Some(([fx, fy, cx, cy], rotation)) = ray_frame {
            let dc = [(uv[0] - cx) / fx, (uv[1] - cy) / fy, 1.0];
            // R^T * dc: the camera's own ray, expressed in the evidence frame.
            let de = [
                rotation[0][0] * dc[0] + rotation[1][0] * dc[1] + rotation[2][0] * dc[2],
                rotation[0][1] * dc[0] + rotation[1][1] * dc[1] + rotation[2][1] * dc[2],
                rotation[0][2] * dc[0] + rotation[1][2] * dc[1] + rotation[2][2] * dc[2],
            ];
            let dw = frame.direction(de);
            let n = (dw[0] * dw[0] + dw[1] * dw[1] + dw[2] * dw[2])
                .sqrt()
                .max(1.0e-9);
            ray = [dw[0] / n, dw[1] / n, dw[2] / n];
            along = offset[0] * ray[0] + offset[1] * ray[1] + offset[2] * ray[2];
            perp = ((offset[0] - along * ray[0]).powi(2)
                + (offset[1] - along * ray[1]).powi(2)
                + (offset[2] - along * ray[2]).powi(2))
            .sqrt();
            ray_anchored = true;
        }
        total += 1;
        let capsule_hit = |segment: &([f32; 3], [f32; 3], f32), ray: [f32; 3]| -> Option<f32> {
            let (a, b, radius) = *segment;
            let origin = camera.position();
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let ao = [origin[0] - a[0], origin[1] - a[1], origin[2] - a[2]];
            let abab: f32 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
            let abd: f32 = ab[0] * ray[0] + ab[1] * ray[1] + ab[2] * ray[2];
            let abao: f32 = ab[0] * ao[0] + ab[1] * ao[1] + ab[2] * ao[2];
            let dao: f32 = ray[0] * ao[0] + ray[1] * ao[1] + ray[2] * ao[2];
            let denom = abab - abd * abd;
            let s = if denom.abs() < 1.0e-6 {
                0.0
            } else {
                ((abao - abd * dao) / denom).clamp(0.0, 1.0)
            };
            let t = (s * abd - dao).max(0.0);
            let seg = [a[0] + ab[0] * s, a[1] + ab[1] * s, a[2] + ab[2] * s];
            let ray_p = [
                origin[0] + ray[0] * t,
                origin[1] + ray[1] * t,
                origin[2] + ray[2] * t,
            ];
            let gap = ((ray_p[0] - seg[0]).powi(2)
                + (ray_p[1] - seg[1]).powi(2)
                + (ray_p[2] - seg[2]).powi(2))
            .sqrt();
            (gap <= radius).then_some(t)
        };
        // The tolerance is the reconstruction's own noise scale, widened for
        // distance: 10 cm at 2 m, 25 cm at 5 m.
        let tolerance = 0.1 + 0.03 * along.abs();
        let depth = if ray_anchored { along } else { distance };
        // On a body (inside its own radius) is on a published surface.
        let own_body_near = props.iter().any(|body| gap(world, body) <= 0.0);
        // Two questions, both geometric: does a published surface sit at the
        // point's own depth along this ray, and does any surface *interior*
        // stand in front of it? A rim hit answers neither, because a patch's rim
        // is resolved only to its support quantum.
        let mut patch_at_depth = false;
        let mut nearest_core = f32::INFINITY;
        let (nearest_panel_hit, nearest_panel, nearest_edge) = if shell_world.is_empty() {
            panels
                .iter()
                .enumerate()
                .filter_map(|(i, panel)| {
                    slab(camera.position(), ray, panel.min, panel.max)
                        .map(|t| (t, i, f32::INFINITY))
                })
                // A surface inside the observer's own body radius is the
                // observer, not an occluder: the pose is free space by
                // construction, so a patch that passes through it is a fit
                // margin, not a wall in front of the eye. The clearance is the
                // same body radius collision and the field use.
                .filter(|(t, _, _)| *t > OBSERVER_CLEARANCE)
                .fold((f32::INFINITY, usize::MAX, f32::INFINITY), |best, next| {
                    if next.0 < best.0 { next } else { best }
                })
        } else {
            let pos = camera.position();
            shell_world
                .iter()
                .enumerate()
                .filter_map(
                    |(i, (normal, offset, centroid, u, v, lo, hi, margin, residual))| {
                        let denom = normal[0] * ray[0] + normal[1] * ray[1] + normal[2] * ray[2];
                        if denom.abs() < 1.0e-9 {
                            return None;
                        }
                        let t = -(normal[0] * pos[0]
                            + normal[1] * pos[1]
                            + normal[2] * pos[2]
                            + *offset)
                            / denom;
                        // The clearance is the observer's body, measured to the
                        // *surface*: a plane a centimetre from the eye cannot occlude,
                        // however far down a grazing ray its intersection slides. The
                        // camera path walks 1 cm from a wall plane, and a hit at 0.65 m
                        // along a grazing ray made a point 10 m away read as occluded
                        // (measured: 0.917 -> 0.980 when the incidence is carried).
                        // `RHEO_REL_RAY_CLEARANCE=0` restores the ray-parameter test.
                        let ray_only = std::env::var("RHEO_REL_RAY_CLEARANCE")
                            .map(|value| value == "0")
                            .unwrap_or(false);
                        if t <= OBSERVER_CLEARANCE
                            || (!ray_only && t * denom.abs() <= OBSERVER_CLEARANCE)
                        {
                            return None;
                        }
                        let hit = [
                            pos[0] + ray[0] * t,
                            pos[1] + ray[1] * t,
                            pos[2] + ray[2] * t,
                        ];
                        let hu = (hit[0] - centroid[0]) * u[0]
                            + (hit[1] - centroid[1]) * u[1]
                            + (hit[2] - centroid[2]) * u[2];
                        let hv = (hit[0] - centroid[0]) * v[0]
                            + (hit[1] - centroid[1]) * v[1]
                            + (hit[2] - centroid[2]) * v[2];
                        // A point belongs to a surface inside its measured patch. The
                        // full plane (RHEO_REL_FULL_PLANE=1) is the ablation that
                        // separates patch-coverage misses from a frame/ray error.
                        let full = std::env::var("RHEO_REL_FULL_PLANE").is_ok();
                        // The patch's rim is resolved only to its support quantum, so
                        // a hit inside the rim does not decide the ray: the surface
                        // may end there. Measured: all 262 occlusion misses land
                        // within one cell of the occluder's rim (median 0.09 m).
                        // `RHEO_REL_RIM=0` is the ablation.
                        let rim = if std::env::var("RHEO_REL_RIM").is_ok_and(|value| value == "0") {
                            0.0
                        } else {
                            *margin
                        };
                        let in_patch =
                            full || (hu >= lo[0] && hu <= hi[0] && hv >= lo[1] && hv <= hi[1]);
                        // The patch's *interior*: what a ray needs to hit for the
                        // surface to decide it. Its rim is resolved only to the
                        // support quantum (all 262 occlusion misses land within one
                        // cell of the occluder's rim, median 0.09 m), so a rim hit
                        // does not occlude. `RHEO_REL_RIM=0` is the ablation.
                        let in_core = full
                            || (hu >= lo[0] + rim
                                && hu <= hi[0] - rim
                                && hv >= lo[1] + rim
                                && hv <= hi[1] - rim);
                        // A surface decides the ray when the ray enters its support
                        // *interior*, or when it is the surface the point itself
                        // belongs to (a surface cannot occlude a point on itself).
                        let on_own_surface = (normal[0] * world[0]
                            + normal[1] * world[1]
                            + normal[2] * world[2]
                            + *offset)
                            .abs()
                            <= *residual;
                        if in_patch && (t - depth).abs() <= tolerance {
                            patch_at_depth = true;
                        }
                        if in_core || on_own_surface {
                            nearest_core = nearest_core.min(t);
                        }
                        // How far inside the patch's own support boundary the hit
                        // lands: an edge decides a ray only as finely as the support
                        // resolves it, so the margin is what the probe measures.
                        let edge = (hu - lo[0]).min(hi[0] - hu).min(hv - lo[1]).min(hi[1] - hv);
                        in_patch.then_some((t, i, edge))
                    },
                )
                .fold((f32::INFINITY, usize::MAX, f32::INFINITY), |best, next| {
                    if next.0 < best.0 { next } else { best }
                })
        };
        // The tolerance is the reconstruction's own noise scale, widened for
        // distance: 10 cm at 2 m, 25 cm at 5 m.
        // A point *on* a body's surface is its own first surface, and that body
        // cannot occlude it. The test is the surface itself (`gap <= 0`), not the
        // depth tolerance: a point 0.2 m from a post is not on it (measured: a
        // tolerance-wide test costs the film corpus 0.15).
        let own_body = |body: &([f32; 3], [f32; 3], f32)| gap(world, body) <= 0.0;
        let nearest = props
            .iter()
            .filter(|body| !own_body(body))
            .filter_map(|prop| capsule_hit(prop, ray))
            .fold(nearest_panel_hit, f32::min);
        // The depth test is two-sided: the first *deciding* surface must be at
        // the observed point's own depth. A body (capsule) is a radius, not a
        // support raster, so its rim carries no margin.
        let occluder = props
            .iter()
            .filter(|body| !own_body(body))
            .filter_map(|prop| capsule_hit(prop, ray))
            .fold(nearest_core, f32::min);
        // A body at the point's depth answers the same question as a patch: the
        // observer's surface is there. So does the body the point lies on — that
        // is the surface being observed.
        let at_depth = patch_at_depth || (nearest - depth).abs() <= tolerance || own_body_near;
        let ok = perp <= tolerance && at_depth && occluder >= depth - tolerance;
        if ok {
            agree += 1;
        }
        if surface_hit(world, tolerance) || body_distance(world) <= tolerance {
            surface += 1;
        }

        if std::env::var("RHEO_REL_DEBUG").is_ok() && !ok {
            eprintln!(
                "rel-miss: {camera_name} d {distance:.2} along {along:.2} perp {perp:.3} nearest {nearest:.2} patch {nearest_panel} diff {:+.2} tol {tolerance:.2} edge {nearest_edge:.3} anchored {ray_anchored}",
                nearest - distance
            );
        }
    }
    (agree, surface, total)
}

/// The frame a seed was built in. One transform, recorded in the bundle:
/// `world = scale * (rotation * p - origin)`.
#[derive(Clone, Copy, Debug)]
pub struct SceneFrame {
    pub rotation: [[f32; 3]; 3],
    pub scale: f32,
    pub origin: [f32; 3],
}

impl SceneFrame {
    pub fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let r = [
            self.rotation[0][0] * p[0] + self.rotation[0][1] * p[1] + self.rotation[0][2] * p[2],
            self.rotation[1][0] * p[0] + self.rotation[1][1] * p[1] + self.rotation[1][2] * p[2],
            self.rotation[2][0] * p[0] + self.rotation[2][1] * p[1] + self.rotation[2][2] * p[2],
        ];
        [
            (r[0] - self.origin[0]) * self.scale,
            (r[1] - self.origin[1]) * self.scale,
            (r[2] - self.origin[2]) * self.scale,
        ]
    }

    /// A direction rotates, it does not translate or scale.
    pub fn direction(&self, d: [f32; 3]) -> [f32; 3] {
        [
            self.rotation[0][0] * d[0] + self.rotation[0][1] * d[1] + self.rotation[0][2] * d[2],
            self.rotation[1][0] * d[0] + self.rotation[1][1] * d[1] + self.rotation[1][2] * d[2],
            self.rotation[2][0] * d[0] + self.rotation[2][1] * d[1] + self.rotation[2][2] * d[2],
        ]
    }
}

/// Read the seed's recorded frame. Absent means the bundle predates it.
pub fn scene_frame(scene: &Value) -> Option<SceneFrame> {
    let frame = scene.get("observed")?.get("frame")?;
    let rotation = frame.get("rotation")?.as_array()?;
    let mut rows = [[0.0f32; 3]; 3];
    for (row, values) in rows.iter_mut().zip(rotation.iter()) {
        let cells = values.as_array()?;
        for (cell, value) in row.iter_mut().zip(cells.iter()) {
            *cell = value.as_f64()? as f32;
        }
    }
    Some(SceneFrame {
        rotation: rows,
        scale: frame.get("scale")?.as_f64()? as f32,
        origin: vec3(frame.get("origin")?)?,
    })
}

/// A camera recovered from the reconstruction, expressed in the bundle's frame.
///
/// This is the whole of `Observed` for a pose: the evidence names the frame, the
/// frame names the camera, and the bundle's recorded transform places it. Nothing
/// is typed by hand, so a pose cannot silently drift from the geometry it saw.
pub fn evidence_camera(frame: &SceneFrame, evidence: &Value, name: &str) -> Option<Camera> {
    let camera = evidence
        .get("cameras")?
        .as_array()?
        .iter()
        .find(|c| c.get("name").and_then(Value::as_str) == Some(name))?;
    let centre = frame.point(vec3(camera.get("center")?)?);
    let q = camera.get("quaternion")?.as_array()?;
    let q: Vec<f32> = q
        .iter()
        .filter_map(|v| v.as_f64().map(|x| x as f32))
        .collect();
    if q.len() != 4 {
        return None;
    }
    let [w, x, y, z] = [q[0], q[1], q[2], q[3]];
    // COLMAP cameras look along +Z in their own frame, so the world direction is
    // R^T (0,0,1): the third *row* of the world-to-camera rotation. (The
    // camera-to-world column `R e_z` is the inverse rotation; using it put every
    // fitted view 164 deg from the pose the render gates use, so the fit bound
    // panels from the wrong image regions and left two of them unknown.)
    let forward = frame.direction([
        2.0 * (x * z - w * y),
        2.0 * (y * z + w * x),
        1.0 - 2.0 * (x * x + y * y),
    ]);
    let len = (forward[0] * forward[0] + forward[1] * forward[1] + forward[2] * forward[2])
        .sqrt()
        .max(1.0e-9);
    let forward = [forward[0] / len, forward[1] / len, forward[2] / len];
    // `Camera` holds `fov_deg` as the vertical half-angle, matching the renderer.
    let fov_deg = evidence
        .get("intrinsics")
        .and_then(|k| {
            let height = k.get("height")?.as_f64()? as f32;
            let fy = k.get("fy")?.as_f64()? as f32;
            Some((2.0 * (height / (2.0 * fy.max(1.0))).atan()).to_degrees())
        })
        .unwrap_or(70.0);
    Some(Camera {
        position: centre,
        yaw: forward[0].atan2(forward[2]),
        pitch: forward[1].clamp(-1.0, 1.0).asin(),
        fov_deg,
    })
}

pub fn load_pose(path: &Path) -> Result<Camera, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("pose: {e}"))?;
    parse_camera(&serde_json::json!({ "camera": value }))
        .ok_or_else(|| format!("pose {} has no position/yaw", path.display()))
}

/// Load an observed frame for style fitting.
///
/// The file's bytes decide the format, not its extension: an evidence frame
/// may be written as RGBA PNG (observer alpha) under its original `.jpg`
/// name. Decoding by extension made theme fit reject the masked Q2 frames.
pub fn load_frame(path: &Path) -> Result<image::RgbImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(image::load_from_memory(&bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgb8())
}

/// Score a bundle's appearance against one observed frame.
///
/// Projects every panel through the bundle's own camera, takes the observed
/// mean colour of the pixels that land on it, and reports the pixel-weighted
/// mean absolute RGB error between that observation and the panel's stored
/// albedo. A bundle fitted from the wrong footage must score worse.
/// Do the surfaces the camera predicts land on structure in the frame?
///
/// A flat albedo per panel is a *mean*: it carries no spatial information, so a
/// colour score cannot tell a registered pose from an arbitrary one — measured,
/// a fit from a different session scored *better* (0.1216) than the right one
/// (0.1389) because any projection averages to the frame's global colour. This
/// metric asks the only question a flat panel can answer: the boundaries between
/// panels are geometric predictions, and they must fall on luminance edges.
///
/// Returns `(boundary_gain, boundary_pixels, panels_seen)`, where the gain is the
/// mean gradient on predicted boundaries over the frame's mean gradient. `1` is
/// "no better than anywhere else".
///
/// **Falsified as a pose discriminator (2026-11-24).** Paired against a different
/// session's poses it went 4 correct / 1 wrong on Overwatch (n=5) and 5 correct /
/// 6 wrong on film-run — no separation. A flat albedo per panel is a mean, so no
/// statistic computed from it is pose-sensitive. Keep as a diagnostic of panel
/// alignment; do not gate on it.
pub fn boundary_coherence(
    scene: &Value,
    camera: &Camera,
    image: &image::RgbImage,
) -> (f32, usize, usize) {
    let panels = parse_panels(scene);
    let (w, h) = (image.width() as usize, image.height() as usize);
    if panels.is_empty() || w < 3 || h < 3 {
        return (1.0, 0, 0);
    }
    let owner = panel_ids(camera, &panels, w, h);
    let luma = |x: usize, y: usize| -> f32 {
        let p = image.get_pixel(x as u32, y as u32);
        0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32
    };
    let gradient = |x: usize, y: usize| -> f32 {
        ((luma(x + 1, y) - luma(x - 1, y)).powi(2) + (luma(x, y + 1) - luma(x, y - 1)).powi(2))
            .sqrt()
    };
    let (mut boundary_sum, mut boundary_n, mut all_sum, mut all_n) =
        (0.0f32, 0usize, 0.0f32, 0usize);
    let mut seen = vec![false; panels.len()];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let g = gradient(x, y);
            all_sum += g;
            all_n += 1;
            let o = owner[y * w + x];
            if o == u32::MAX {
                continue;
            }
            seen[o as usize] = true;
            let edge = owner[y * w + x - 1] != o
                || owner[y * w + x + 1] != o
                || owner[(y - 1) * w + x] != o
                || owner[(y + 1) * w + x] != o;
            if edge {
                boundary_sum += g;
                boundary_n += 1;
            }
        }
    }
    let frame_mean = all_sum / all_n.max(1) as f32;
    let boundary_mean = if boundary_n > 0 {
        boundary_sum / boundary_n as f32
    } else {
        frame_mean
    };
    (
        boundary_mean / frame_mean.max(1.0e-3),
        boundary_n,
        seen.iter().filter(|s| **s).count(),
    )
}

pub fn score_scene_style(
    scene: &Value,
    image: &image::RgbImage,
) -> Result<(f32, f32, usize, usize), String> {
    let camera = parse_camera(scene).ok_or("scene has no usable camera")?;
    let panels = parse_panels(scene);
    if panels.is_empty() {
        return Err("scene has no panels".into());
    }
    let lights: Vec<([f32; 3], f32)> = scene
        .get("lights")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|light| {
                    let position = vec3(light.get("position")?)?;
                    let intensity = light.get("intensity").and_then(Value::as_f64)? as f32;
                    Some((position, intensity))
                })
                .collect()
        })
        .unwrap_or_default();
    let (w, h) = (image.width() as usize, image.height() as usize);
    let rgb: Vec<[f32; 3]> = image
        .pixels()
        .map(|p| {
            [
                p[0] as f32 / 255.0,
                p[1] as f32 / 255.0,
                p[2] as f32 / 255.0,
            ]
        })
        .collect();
    let owner = panel_ids(&camera, &panels, w, h);
    let panel_list = scene
        .get("panels")
        .and_then(Value::as_array)
        .ok_or("scene has no panels array")?;
    let mut sum = [0.0f32; 3];
    let mut count = [0u32; 1];
    let mut weighted_err = 0.0f32;
    let mut total = 0.0f32;
    let mut scored = 0usize;
    for (i, panel) in panels.iter().enumerate() {
        let mut acc = [0.0f32; 3];
        let mut n = 0.0f32;
        for (px, &o) in owner.iter().enumerate() {
            if o == i as u32 {
                acc[0] += rgb[px][0];
                acc[1] += rgb[px][1];
                acc[2] += rgb[px][2];
                n += 1.0;
            }
        }
        if n < 64.0 {
            continue;
        }
        let observed = [acc[0] / n, acc[1] / n, acc[2] / n];
        let authored = panel_list
            .get(panel.index)
            .and_then(|p| p.get("albedo"))
            .and_then(vec3)
            .unwrap_or([0.0; 3]);
        let err = (observed[0] - authored[0]).abs()
            + (observed[1] - authored[1]).abs()
            + (observed[2] - authored[2]).abs();
        weighted_err += err / 3.0 * n;
        total += n;
        sum[0] += observed[0];
        sum[1] += observed[1];
        sum[2] += observed[2];
        count[0] += 1;
        scored += 1;
    }
    if total <= 0.0 {
        return Err("no panel is visible from the scene camera".into());
    }
    let _ = (sum, count);
    Ok((weighted_err / total, total, scored, panels.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_panel_scene() -> Value {
        serde_json::json!({
            "room": {"min": [-4.0, 0.0, -4.0], "max": [4.0, 3.0, 4.0]},
            "camera": {"position": [0.0, 1.5, 3.0], "yaw": 3.1415927, "pitch": 0.0, "fov_deg": 70.0},
            "panels": [
                {"min": [-4.0, 0.0, -4.0], "max": [-0.2, 3.0, -3.8], "albedo": [0.5, 0.5, 0.5]},
                {"min": [0.2, 0.0, -4.0], "max": [4.0, 3.0, -3.8], "albedo": [0.5, 0.5, 0.5]}
            ]
        })
    }

    /// Paint the observed frame with one colour per visible panel.
    fn frame_for(scene: &Value, colours: &[[u8; 3]], w: u32, h: u32) -> image::RgbImage {
        frame_from(scene, &parse_camera(scene).expect("camera"), colours, w, h)
    }

    fn frame_from(
        scene: &Value,
        camera: &Camera,
        colours: &[[u8; 3]],
        w: u32,
        h: u32,
    ) -> image::RgbImage {
        let panels = parse_panels(scene);
        let owner = panel_ids(camera, &panels, w as usize, h as usize);
        let mut img = image::RgbImage::from_pixel(w, h, image::Rgb([0, 0, 0]));
        for (i, &o) in owner.iter().enumerate() {
            if o == u32::MAX {
                continue;
            }
            let c = colours[o as usize];
            img.put_pixel(
                (i % w as usize) as u32,
                (i / w as usize) as u32,
                image::Rgb(c),
            );
        }
        img
    }

    fn three_class_scene() -> Value {
        // Left and right walls (thin in Z, same side of the room), plus one
        // floor panel behind the camera that no observer can reach.
        serde_json::json!({
            "room": {"min": [-4.0, 0.0, -4.0], "max": [4.0, 3.0, 4.0]},
            "camera": {"position": [0.0, 1.5, 3.0], "yaw": 3.1415927, "pitch": 0.0, "fov_deg": 70.0},
            "panels": [
                {"min": [-4.0, 0.0, -4.0], "max": [-0.2, 3.0, -3.8], "albedo": [0.5, 0.5, 0.5]},
                {"min": [0.2, 0.0, -4.0], "max": [4.0, 3.0, -3.8], "albedo": [0.5, 0.5, 0.5]},
                {"min": [-2.0, 0.0, 3.6], "max": [2.0, 0.05, 4.0], "albedo": [0.5, 0.5, 0.5]}
            ]
        })
    }

    #[test]
    fn relation_propagation_fills_same_class_and_never_guesses_an_unseen_class() {
        let mut scene = three_class_scene();
        let cam = bundle_camera(&scene).expect("camera");
        // A narrow observer aimed at the left wall only.
        let mut narrow = cam;
        narrow.yaw = cam.yaw + 0.45;
        narrow.fov_deg = 22.0;
        let frame = frame_from(
            &scene,
            &narrow,
            &[[230, 26, 26], [26, 51, 230], [26, 230, 26]],
            160,
            120,
        );
        let report =
            fit_scene_style(&mut scene, &[View::observed(&frame, narrow)], 64.0).expect("fit");
        assert_eq!(report.observed, 1, "only the left wall is observed");
        assert_eq!(
            report.propagated, 1,
            "the right wall shares the left's class"
        );
        assert_eq!(report.unknown, 1, "the floor class has no observed member");
        assert_eq!(report.fitted(), 2);

        // The propagated panel takes the observed relation and says so.
        let right = scene["panels"][1].clone();
        assert_eq!(right["style_provenance"].as_str(), Some("inferred"));
        assert!(right["style_relation"].as_str().is_some());
        assert!(
            right["albedo"].as_array().unwrap()[0].as_f64().unwrap() > 0.7,
            "propagated wall takes the observed red: {right:?}"
        );

        // The panel whose relation class was never observed keeps its authored
        // style: a relation cannot invent what no observation supports.
        let floor = scene["panels"][2].clone();
        assert_eq!(floor["style_provenance"].as_str(), None);
        assert_eq!(
            floor["albedo"].as_array().unwrap()[1].as_f64().unwrap(),
            0.5
        );
    }

    #[test]
    fn observed_fit_beats_authored_and_wrong_footage_loses() {
        let mut scene = two_panel_scene();
        let truth = [[0.9, 0.1, 0.1], [0.1, 0.2, 0.9]];
        let truth_u8 = [[230u8, 26, 26], [26, 51, 230]];
        let frame = frame_for(&scene, &truth_u8, 160, 120);
        let (before, _pixels, scored, _total) = score_scene_style(&scene, &frame).expect("score");
        assert!(scored >= 2, "both panels must be visible: {scored}");
        assert!(
            before > 0.2,
            "authored grey must be far from the observation: {before:.3}"
        );

        let cam = bundle_camera(&scene).expect("camera");
        let views = [View::observed(&frame, cam)];
        let report = fit_scene_style(&mut scene, &views, 64.0).expect("fit");
        assert_eq!(report.unknown, 0, "both panels have observed support");
        assert_eq!(report.observed, 2);
        let (after, _pixels, _, _) = score_scene_style(&scene, &frame).expect("score");
        assert!(
            after < before * 0.35,
            "observed fit must close most of the gap: {before:.3} -> {after:.3}"
        );
        for (i, want) in truth.iter().enumerate() {
            let got = scene["panels"][i]["albedo"].as_array().expect("albedo");
            for k in 0..3 {
                let got = got[k].as_f64().unwrap() as f32;
                assert!(
                    (got - want[k]).abs() < 0.18,
                    "panel {i} channel {k}: {got:.3} vs {:.3}",
                    want[k]
                );
            }
        }

        // Multi-view: a hypothesized view may fill a panel that no observed
        // view reached, but it must never overwrite an observed one.
        let mut scene_mv = two_panel_scene();
        let cam_a = bundle_camera(&scene_mv).expect("camera");
        // A narrow observer aimed at the left panel only.
        let mut narrow = cam_a;
        narrow.yaw = cam_a.yaw + 0.45;
        narrow.fov_deg = 22.0;
        let frame_narrow = frame_from(
            &scene_mv,
            &narrow,
            &[[230, 26, 26], [26, 51, 230]],
            160,
            120,
        );
        let frame_full = frame_for(&scene_mv, &[[230, 26, 26], [26, 51, 230]], 160, 120);
        let views = [
            View::observed(&frame_narrow, narrow),
            View::hypothesized(&frame_full, cam_a),
        ];
        let mv = fit_scene_style(&mut scene_mv, &views, 64.0).expect("multi fit");
        assert_eq!(mv.fitted(), 2, "both panels get evidence");
        assert_eq!(mv.unknown, 0);
        assert_eq!(mv.observed, 1, "only the narrow observer is observed");
        assert_eq!(mv.hypothesized, 1);
        let left = scene_mv["panels"][0].clone();
        assert_eq!(left["style_provenance"].as_str(), Some("observed"));
        assert!(
            left["albedo"].as_array().unwrap()[0].as_f64().unwrap() > 0.7,
            "observed left panel must stay red: {left:?}"
        );
        // Filled only from the hypothesized observer: labelled, never upgraded.
        let right = scene_mv["panels"][1].clone();
        assert_eq!(right["style_provenance"].as_str(), Some("inferred"));
        assert!(
            right["albedo"].as_array().unwrap()[2].as_f64().unwrap() > 0.7,
            "inferred right panel takes the hypothesized blue: {right:?}"
        );

        // Negative control: fit from the wrong observation and the score on the
        // *true* frame must get worse, not better.
        let mut wrong_scene = two_panel_scene();
        let wrong_frame = frame_for(&wrong_scene, &[[26, 230, 26], [240, 240, 20]], 160, 120);
        let wcam = bundle_camera(&wrong_scene).expect("camera");
        fit_scene_style(
            &mut wrong_scene,
            &[View::observed(&wrong_frame, wcam)],
            64.0,
        )
        .expect("wrong fit");
        let (wrong, _pixels, _, _) = score_scene_style(&wrong_scene, &frame).expect("score");
        assert!(
            wrong > after + 0.05,
            "wrong footage must lose: correct {after:.3} vs wrong {wrong:.3}"
        );
    }

    /// The recorded frame is the whole of `Observed` for a pose: a camera from
    /// the reconstruction must land on the bundle camera it seeded, exactly.
    #[test]
    fn evidence_pose_lands_on_the_seed_camera() {
        let frame = SceneFrame {
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            scale: 2.0,
            origin: [0.0, 0.5, 0.0],
        };
        let evidence = serde_json::json!({
            "intrinsics": {"width": 1280, "height": 600, "fx": 1037.7625, "fy": 1037.7625,
                           "cx": 640.0, "cy": 300.0},
            "cameras": [{
                "name": "f_0001.png",
                "center": [1.0, 2.0, 3.0],
                "quaternion": [1.0, 0.0, 0.0, 0.0]
            }]
        });
        let camera = evidence_camera(&frame, &evidence, "f_0001.png").expect("placed");
        // world = scale * (p - origin): identity rotation, so the mapping is a
        // shift and a scale, both checkable by hand.
        assert!((camera.position()[0] - 2.0).abs() < 1.0e-5);
        assert!((camera.position()[1] - 3.0).abs() < 1.0e-5);
        assert!((camera.position()[2] - 6.0).abs() < 1.0e-5);
        // Identity quaternion looks along +z.
        assert!(camera.yaw().abs() < 1.0e-5);
        assert!(camera.pitch().abs() < 1.0e-5);
        assert!((camera.fov_deg() - 32.26).abs() < 0.05);
        // A frame the evidence does not name is not observed.
        assert!(evidence_camera(&frame, &evidence, "f_9999.png").is_none());
    }

    #[test]
    fn evidence_camera_uses_the_world_to_camera_row_not_its_inverse() {
        let frame = SceneFrame {
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            scale: 1.0,
            origin: [0.0, 0.0, 0.0],
        };
        // A 90 deg rotation about +y, stored world-to-camera (COLMAP). The
        // camera's forward is `R^T e_z` = the third *row* of R = (-1, 0, 0):
        // it looks along -x, so yaw is -90 deg. The camera-to-world column
        // `R e_z` would say +90 deg — the fit would bind every panel from the
        // wrong image side (measured: 164 deg from the render gates' poses).
        let evidence = serde_json::json!({
            "intrinsics": {"width": 64, "height": 48, "fx": 40.0, "fy": 40.0, "cx": 32.0, "cy": 24.0},
            "cameras": [{
                "name": "f_0001.png",
                "center": [0.0, 0.0, 0.0],
                "quaternion": [0.70710678, 0.0, 0.70710678, 0.0]
            }]
        });
        let camera = evidence_camera(&frame, &evidence, "f_0001.png").expect("placed");
        assert!(
            (camera.yaw() + std::f32::consts::FRAC_PI_2).abs() < 1.0e-4,
            "yaw {} (the inverse convention gives +90 deg)",
            camera.yaw().to_degrees()
        );
        assert!(camera.pitch().abs() < 1.0e-4);
    }
}

/// Per-panel structure-tensor readout for one view.
///
/// The fit chooses each panel's micro-form kind from `ReliefClass` over the very
/// pixels the view gives that panel. This prints the same measurement so the
/// seed's recorded kind can be compared with the classifier's own answer —
/// without a renderer, and without guessing which path produced the kind.
pub fn view_panel_stats(
    scene: &Value,
    view: &View<'_>,
) -> Vec<(
    usize,
    rheo_algebra::OrientedStats,
    rheo_algebra::ReliefClass,
    usize,
)> {
    let panels = parse_panels(scene);
    let (w, h) = (view.image.width() as usize, view.image.height() as usize);
    let owner = panel_ids(&view.camera, &panels, w, h);
    let luma: Vec<f32> = view
        .image
        .pixels()
        .map(|p| (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0)
        .collect();
    let mut out = Vec::new();
    for (index, _) in panels.iter().enumerate() {
        let mut mask = vec![false; w * h];
        let mut count = 0usize;
        for (at, &o) in owner.iter().enumerate() {
            if o == index as u32 {
                mask[at] = true;
                count += 1;
            }
        }
        if count < 256 {
            continue;
        }
        if let Some(stats) = rheo_algebra::oriented_stats(&luma, w, h, &mask) {
            let class = stats.relief_class();
            out.push((index, stats, class, count));
        }
    }
    out
}
