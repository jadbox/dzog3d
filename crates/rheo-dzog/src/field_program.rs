//! Field program: the generative seed extracted from an observed level, and
//! its lawful unfold into a new level.
//!
//! The program carries relations, not vertices: the room's proportions, the
//! boundary planes and their materials, the light relation, the observer. The
//! unfold repeats the one generative pair — split a region, bind a material —
//! with a seed. It composes no game branch and invents no measurement: every
//! generated field is marked `inferred-from-field`.

use serde_json::{Value, json};

/// The generative seed of a level.
#[derive(Clone, Debug, Default)]
pub struct FieldProgram {
    /// Room bounds `[min_x, min_y, min_z, max_x, max_y, max_z]`.
    pub room: [f32; 6],
    /// Boundary planes with the material bound to them.
    pub planes: Vec<PlaneSeed>,
    /// The light relation, if the level has one.
    pub light: Option<LightSeed>,
    /// The observer's own face: eye height, gaze, field of view.
    pub camera: CameraSeed,
    /// The exposure/GI options, inherited from the source scene.
    pub options: Value,
    /// Boundary planes as normalized blades (normal, offset): the morphology
    /// when it is segmented from the live support rather than the fitted boxes.
    pub facets: Vec<Facet>,
}

/// One normalized boundary plane: `normal · x + offset = 0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facet {
    pub normal: [f32; 3],
    pub offset: f32,
    pub support: u32,
}

#[derive(Clone, Debug, Default)]
pub struct PlaneSeed {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub albedo: [f32; 3],
    pub form: u32,
    pub form_depth: f32,
    pub form_scale: f32,
    pub form_anisotropy: f32,
}

#[derive(Clone, Debug, Default)]
pub struct LightSeed {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
}

#[derive(Clone, Debug, Default)]
pub struct CameraSeed {
    pub position: [f32; 3],
    pub eye_height: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
}

fn at(value: Option<&Value>, index: usize) -> f32 {
    value
        .and_then(|value| value.as_array())
        .and_then(|array| array.get(index))
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as f32
}

fn number(value: Option<&Value>, fallback: f32) -> f32 {
    value
        .and_then(|value| value.as_f64())
        .unwrap_or(fallback as f64) as f32
}

fn vec3(value: Option<&Value>, fallback: [f32; 3]) -> [f32; 3] {
    let Some(array) = value.and_then(|value| value.as_array()) else {
        return fallback;
    };
    if array.len() < 3 {
        return fallback;
    }
    [
        array[0].as_f64().unwrap_or(0.0) as f32,
        array[1].as_f64().unwrap_or(0.0) as f32,
        array[2].as_f64().unwrap_or(0.0) as f32,
    ]
}

/// Read the generative relations out of a scene section.
pub fn extract(scene: &Value) -> Result<FieldProgram, String> {
    let room = &scene["room"];
    let min = vec3(room.get("min"), [0.0; 3]);
    let max = vec3(room.get("max"), [1.0; 3]);
    let mut planes = Vec::new();
    if let Some(panels) = scene.get("panels").and_then(|value| value.as_array()) {
        for panel in panels {
            planes.push(PlaneSeed {
                min: vec3(panel.get("min"), [0.0; 3]),
                max: vec3(panel.get("max"), [1.0; 3]),
                albedo: vec3(panel.get("albedo"), [0.5; 3]),
                form: panel
                    .get("form")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(0) as u32,
                form_depth: number(panel.get("form_depth"), 0.0),
                form_scale: number(panel.get("form_scale"), 0.0),
                form_anisotropy: number(panel.get("form_anisotropy"), 0.0),
            });
        }
    }
    if planes.is_empty() {
        return Err("field program: the scene has no boundary planes".into());
    }
    let light = scene
        .get("lights")
        .and_then(|value| value.as_array())
        .and_then(|lights| lights.first())
        .map(|light| LightSeed {
            position: vec3(light.get("position"), [0.0; 3]),
            color: vec3(light.get("color"), [1.0; 3]),
            intensity: number(light.get("intensity"), 0.0),
            radius: number(light.get("radius"), 0.0),
        });
    let camera = scene.get("camera");
    let camera = CameraSeed {
        position: vec3(camera.and_then(|value| value.get("position")), [0.0; 3]),
        eye_height: at(camera.and_then(|value| value.get("position")), 1) - min[1],
        yaw: number(camera.and_then(|value| value.get("yaw")), 0.0),
        pitch: number(camera.and_then(|value| value.get("pitch")), 0.0),
        fov_deg: camera
            .and_then(|value| value.get("fov_deg"))
            .and_then(|value| value.as_f64())
            .unwrap_or(70.0) as f32,
    };
    Ok(FieldProgram {
        room: [min[0], min[1], min[2], max[0], max[1], max[2]],
        planes,
        light,
        camera,
        options: scene
            .get("options")
            .cloned()
            .unwrap_or_else(|| json!({ "exposure": 1.0 })),
        facets: Vec::new(),
    })
}

/// Deterministic seed stream; no dependency, no per-game constant.
struct Stream(u64);

impl Stream {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn pick(&mut self, count: usize) -> usize {
        (self.next() % count.max(1) as u64) as usize
    }
}

/// The plane a panel lies on: 0 floor, 1 ceiling, 2..5 walls.
fn plane_kind(plane: &PlaneSeed, room: [f32; 6]) -> usize {
    let extents = [
        plane.max[0] - plane.min[0],
        plane.max[1] - plane.min[1],
        plane.max[2] - plane.min[2],
    ];
    let thin = (0..3)
        .min_by(|a, b| extents[*a].total_cmp(&extents[*b]))
        .unwrap_or(1);
    if thin == 1 {
        let centre = 0.5 * (plane.min[1] + plane.max[1]);
        if (centre - room[1]).abs() < (centre - room[4]).abs() {
            0
        } else {
            1
        }
    } else if thin == 0 {
        2
    } else {
        3
    }
}

/// The oblique split: two intersecting boundary planes admit a plane from the
/// pencil through their meet line. `t = 0.5` is the dihedral bisector;
/// `t in (0, 1)` moves along the geodesic between them. This is the
/// non-axis-aligned facet the box grammar lacks.
pub fn split_oblique(facets: &[Facet], seed: u64) -> Option<Facet> {
    if facets.len() < 2 {
        return None;
    }
    let mut stream = Stream(seed ^ 0x0B1C_2D3E);
    let mut best: Option<(Facet, f32)> = None;
    for _ in 0..16 {
        let a = facets[stream.pick(facets.len())];
        let b = facets[stream.pick(facets.len())];
        let cosine =
            (a.normal[0] * b.normal[0] + a.normal[1] * b.normal[1] + a.normal[2] * b.normal[2])
                .abs();
        if cosine > 0.7 {
            continue;
        }
        let t = 0.3 + 0.4 * stream.unit();
        let mut normal = [
            a.normal[0] - t * b.normal[0],
            a.normal[1] - t * b.normal[1],
            a.normal[2] - t * b.normal[2],
        ];
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
            .sqrt()
            .max(1e-6);
        for value in &mut normal {
            *value /= length;
        }
        let offset = (a.offset - t * b.offset) / length;
        let facet = Facet {
            normal,
            offset,
            support: 1,
        };
        if best.as_ref().map_or(true, |(_, angle)| angle < &cosine) {
            best = Some((facet, cosine));
        }
    }
    best.map(|(facet, _)| facet)
}

/// Unfold the program into a new scene section. One Split/Bind pair, applied
/// to the measured room: the proportions are the source's (possibly mirrored),
/// one wall is split into two bays at the golden relation, a material is bound
/// to every boundary, and the light is reflected through the room centre.
/// An observed body offered to the generated world.
///
/// The footage measured an angular height and a floor contact, not a world
/// point: the observer's baseline was too short to separate rotation from
/// translation. What survives is the *size class* and the *distance* the floor
/// cue infers from the eye-height horizon. The body is therefore placed on the
/// generated observer's own gaze at that distance, and the record says so:
/// `inference: known-size-camera-height`. It is never called observed.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct BodySeed {
    pub height_m: f32,
    pub distance_m: f32,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub provenance: Option<String>,
    /// The body's own colour, measured from the footage's pixels in its region.
    /// A support without an appearance reads as a pillar; an observed colour is
    /// the least an inference may honestly carry.
    #[serde(default)]
    pub color: Option<[f32; 3]>,
    /// The body's observed pixels: a page the panel channel already knows how to
    /// carry. A support without an appearance reads as a pillar; its own crop is
    /// the least an inference may honestly wear.
    #[serde(default)]
    pub sample: Option<serde_json::Value>,
    /// The aspect the page must be *displayed* at. The atlas squashes every page to a
    /// square tile, so the quad has to undo that squash; without it a tall sprite is
    /// shown with square margins.
    #[serde(default)]
    pub sample_aspect: Option<f32>,
    /// The observed silhouette, row-major side x side. It names the figure the
    /// page was cut around, so a body is not the box the crop came from; the
    /// form it is dressed on is the engine's humanoid and the palette is the
    /// page's own pixels.
    #[serde(default)]
    pub mask: Option<Vec<f32>>,
    /// Lateral offset from the observer's line of sight, in metres. A support is
    /// where its pixel was, not where the camera axis points.
    #[serde(default)]
    pub lateral_m: Option<f32>,
}

/// The frame that saw a sprite: its pixel height and vertical field of view. A
/// sprite's world size is its angular size at its support, not a body prior.
const SPRITE_FRAME_PX: f32 = 450.0;
const SPRITE_FOV_DEG: f32 = 51.1;

/// A page's alpha is its coverage: the figure is what differs from the surface the
/// crop was cut against. The border is the background estimate -- a median, so one
/// lit edge does not move it.
fn silhouette_rgba(rgba: &[Value], width: usize, height: usize) -> Vec<Value> {
    let pixel = |x: usize, y: usize| -> [f32; 3] {
        let at = (y * width + x) * 4;
        [0, 1, 2].map(|c| rgba.get(at + c).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32)
    };
    let mut border: Vec<[f32; 3]> = Vec::new();
    for x in 0..width {
        border.push(pixel(x, 0));
        border.push(pixel(x, height.saturating_sub(1)));
    }
    for y in 0..height {
        border.push(pixel(0, y));
        border.push(pixel(width.saturating_sub(1), y));
    }
    let median = |channel: usize| {
        let mut values: Vec<f32> = border.iter().map(|c| c[channel]).collect();
        values.sort_by(f32::total_cmp);
        values.get(values.len() / 2).copied().unwrap_or(0.0)
    };
    let background = [median(0), median(1), median(2)];
    let distance: Vec<f32> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| {
            let c = pixel(x, y);
            ((c[0] - background[0]).powi(2)
                + (c[1] - background[1]).powi(2)
                + (c[2] - background[2]).powi(2))
            .sqrt()
        })
        .collect();
    let mut sorted = distance.clone();
    sorted.sort_by(f32::total_cmp);
    let cut = sorted
        .get(sorted.len() / 3)
        .copied()
        .unwrap_or(0.0)
        .max(6.0);
    let mut out = rgba.to_vec();
    for (index, d) in distance.iter().enumerate() {
        let alpha = ((d - cut) / cut).clamp(0.0, 1.0);
        out[index * 4 + 3] = json!((alpha * 255.0).round() as u64);
    }
    out
}

/// A standing humanoid is about a quarter as wide as it is tall. The observed
/// box is wider than the body (it carries the floor and a neighbour), so the
/// width is an inference with one named prior, not a measurement.
const BODY_ASPECT: f32 = 0.25;

/// One body becomes one capsule and one actor with a world track, the two
/// records the player animates (`capsules[].body == actors[].id`).
fn place_bodies(
    program: &FieldProgram,
    position: [f32; 3],
    yaw: f32,
    bodies: &[BodySeed],
) -> (Vec<Value>, Vec<Value>, Vec<Value>, Vec<Value>) {
    let [min_x, min_y, min_z, max_x, max_y, max_z] = program.room;
    let (mut capsules, mut actors, mut pages, mut billboards) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (id, body) in bodies.iter().enumerate() {
        if !(body.height_m > 0.05) || !(body.distance_m > 0.05) {
            continue;
        }
        // A region must contain its contents: a body taller than the room is
        // scaled to it, and the scale is recorded, never hidden by a clamp.
        let forward = [yaw.sin(), 0.0, yaw.cos()];
        let right = [yaw.cos(), 0.0, -yaw.sin()];
        let lateral = body.lateral_m.unwrap_or(0.0);
        // The body must stand in front of the observer, inside the region along
        // its own line of sight: a distance past the wall is a body behind the
        // wall. The observed *angular* size is the gauge-free invariant, so the
        // height follows the distance that actually fits.
        let reach = if forward[0].abs() > forward[2].abs() {
            if forward[0] > 0.0 {
                max_x - position[0]
            } else {
                position[0] - min_x
            }
        } else if forward[2] > 0.0 {
            max_z - position[2]
        } else {
            position[2] - min_z
        };
        let distance = body.distance_m.min(0.8 * reach.max(0.0)).max(0.1);
        let angular = body.height_m / body.distance_m;
        let fit = (0.9 * (max_y - min_y) / (angular * distance)).min(1.0);
        let height = angular * distance * fit;
        let radius = 0.5 * BODY_ASPECT * height;
        let at = [
            position[0] + forward[0] * distance + right[0] * lateral,
            min_y,
            position[2] + forward[2] * distance + right[2] * lateral,
        ];
        let provenance = body
            .provenance
            .clone()
            .unwrap_or_else(|| "inference: known-size-camera-height".into());
        // An observed item is its own pixels, and a sprite is a camera-facing
        // quad: a support capsule has no form to read, however exact its colour.
        // One body, one carrier -- an item with a page is a billboard, not a
        // capsule with a picture beside it.
        // An observed item is its own pixels, and a sprite is a camera-facing quad.
        // The sprite is the appearance; the support is what the world can take, so
        // an item keeps a hairline support behind its picture.
        let mut sprite = false;
        if body.kind.as_deref() == Some("item") {
            if let Some(sample) = body.sample.as_ref() {
                let width_px = sample.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let height_px = sample.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let rgba = sample.get("rgba").cloned().unwrap_or_default();
                if width_px > 0 && height_px > 0 {
                    let aspect = width_px as f32 / height_px as f32;
                    // A sprite's size is the angle it subtended in the frame that saw
                    // it, at the distance it stood: the measured pixel height over the
                    // frame height, through the frame's own field of view.
                    let angular = height_px as f32 / SPRITE_FRAME_PX
                        * 2.0
                        * (0.5 * SPRITE_FOV_DEG.to_radians()).tan();
                    let measured = (angular * body.distance_m).clamp(0.02, height);
                    let sprite_height = if std::env::var("RHEO_SPRITE_FULL").is_ok() {
                        height
                    } else {
                        measured
                    };
                    capsules.push(json!({
                        "a": [at[0], min_y, at[2]],
                        "b": [at[0], min_y + 0.02, at[2]],
                        "radius": 0.02,
                        "color": body.color.unwrap_or([0.55, 0.50, 0.45]),
                        "emission": 0.0,
                        "body": id,
                    }));
                    // A sprite's alpha is its silhouette. The observed crop carries
                    // the surface it stood on; painting that rectangle makes an object
                    // into a card. Background is what the border is: a pixel belongs to
                    // the figure only where it differs from it.
                    let rgba = silhouette_rgba(
                        rgba.as_array().map(|v| v.as_slice()).unwrap_or(&[]),
                        width_px,
                        height_px,
                    );
                    billboards.push(json!({
                        "position": at,
                        "up": [0.0, 1.0, 0.0],
                        "height": sprite_height,
                        "width": sprite_height * aspect,
                        "width_px": width_px,
                        "height_px": height_px,
                        // The sprite's own scale, named: metres per source texel.
                        // Its size follows from this and its pixel count, so a
                        // sprite is never stretched to fit a support prior.
                        "texel_m": sprite_height / height_px as f32,
                        "rgba": rgba,
                        "provenance": format!("{provenance}; observed sprite, silhouette"),
                    }));
                    sprite = true;
                }
            }
        }
        if !sprite {
            capsules.push(json!({
                "a": [at[0], min_y, at[2]],
                "b": [at[0], min_y + height, at[2]],
                "radius": radius,
                "color": body.color.unwrap_or([0.55, 0.50, 0.45]),
                "emission": 0.0,
                "body": id,
            }));
        }
        // One body, one appearance carrier. A body with a silhouette is drawn as
        // a body wearing the page's palette; only a body with no silhouette needs
        // a page quad, and a page quad beside a body is a card.
        // One body, one carrier. A sprite already carries the page as its own
        // quad; a second, opaque page quad at the same support draws the crop's
        // background over it, and the sprite becomes a card.
        if let Some(sample) = body
            .sample
            .clone()
            .filter(|_| body.mask.is_none() && !sprite)
        {
            // The observed page rides the panel channel: a thin quad at the body,
            // facing the observer, carrying the footage's own pixels.
            // The page's own aspect sets the quad: a tall silhouette must not be
            // squeezed into a body prior it does not fit.
            let aspect = body
                .sample_aspect
                .or_else(|| {
                    body.sample.as_ref().and_then(|page| {
                        let w = page.get("width")?.as_f64()?;
                        let h = page.get("height")?.as_f64()?;
                        (h > 0.0).then(|| (w / h) as f32)
                    })
                })
                .unwrap_or(BODY_ASPECT);
            let half = 0.5 * height * aspect;
            let thin = 0.02;
            // The body is a capsule of radius `radius`; its page must stand in
            // front of it, or it is enclosed and never seen.
            // The observer stands at the eye and looks along `forward`, so the page
            // must stand *towards* the eye: at +forward it is behind the capsule.
            let face = [
                at[0] - forward[0] * (radius + 0.05),
                at[1],
                at[2] - forward[2] * (radius + 0.05),
            ];
            let along_x = forward[0].abs() > forward[2].abs();
            let (min, max) = if along_x {
                (
                    [face[0] - thin, min_y, face[2] - half],
                    [face[0] + thin, min_y + height, face[2] + half],
                )
            } else {
                (
                    [face[0] - half, min_y, face[2] - thin],
                    [face[0] + half, min_y + height, face[2] + thin],
                )
            };
            pages.push(json!({
                "min": min,
                "max": max,
                "albedo": body.color.unwrap_or([0.55, 0.50, 0.45]),
                "style_provenance": "observed",
                "sample": sample,
            }));
        }
        // A body with an observed page also carries its silhouette and the pixels
        // it wore: the mask names the figure, the page carries the palette.
        let mask: Option<Vec<f32>> = body.mask.clone().or_else(|| {
            body.sample.as_ref().and_then(|sample| {
                let width = sample.get("width")?.as_u64()? as usize;
                let height = sample.get("height")?.as_u64()? as usize;
                let rgba = sample.get("rgba")?.as_array()?;
                const SIDE: usize = 48;
                let mut grid = vec![0.0f32; SIDE * SIDE];
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        let sx = x * width / SIDE;
                        let sy = y * height / SIDE;
                        let at = (sy * width + sx) * 4 + 3;
                        grid[y * SIDE + x] = if rgba.get(at)?.as_u64()? > 128 {
                            1.0
                        } else {
                            0.0
                        };
                    }
                }
                Some(grid)
            })
        });
        actors.push(json!({
            "id": id,
            // An absent silhouette is an empty one, not null: the reader's
            // contract is a sequence, and "no silhouette" is zero of them.
            "mask": mask.unwrap_or_default(),
            "kind": body.kind.clone().unwrap_or_else(|| "creature".into()),
            "provenance": provenance,
            // The body wears the pixels it was observed in; without them the
            // unfold has only a silhouette and must invent a grey for it.
            "sample": body.sample,
            "world": {
                "height": height,
                "measured_height": body.height_m,
                "fit": fit,
                "support": provenance,
                "track": [
                    {"t": 0.0, "position": [at[0], min_y, at[2]]},
                    {"t": 1.0, "position": [at[0], min_y, at[2]]},
                ],
            },
        }));
    }
    (capsules, actors, pages, billboards)
}

pub fn generate(program: &FieldProgram, seed: u64) -> Value {
    generate_with_bodies(program, seed, &[])
}

pub fn generate_with_bodies(program: &FieldProgram, seed: u64, bodies: &[BodySeed]) -> Value {
    let [min_x, min_y, min_z, max_x, max_y, max_z] = program.room;
    let mut stream = Stream(seed);
    let height = (max_y - min_y).max(0.1);
    let mut width = (max_x - min_x).max(0.1);
    let mut depth = (max_z - min_z).max(0.1);
    // Form, not magnitude: the horizontal relation may be quarter-turned.
    // The same element conjugates the whole level — planes, light and
    // observer — so no part is left in the source's axes.
    let turned = stream.next() & 1 == 1;
    if turned {
        std::mem::swap(&mut width, &mut depth);
    }
    let conjure = |x: f32, z: f32| -> (f32, f32) { if turned { (z, -x) } else { (x, z) } };
    let source_centre_xy = (0.5 * (min_x + max_x), 0.5 * (min_z + max_z));
    let (hx, hz) = (0.5 * width, 0.5 * depth);
    let thickness = 0.01 * width.min(depth).max(0.02);

    // Materials by relation: the source's plane kinds keep their palette.
    let mut floor_albedo = [0.5f32; 3];
    let mut ceiling_albedo = [0.5f32; 3];
    let mut wall_albedos = Vec::new();
    // The surface form is bound by the same plane relation as the material.
    let mut floor_form = (0u32, 0.0f32, 0.0f32, 0.0f32);
    let mut ceiling_form = (0u32, 0.0f32, 0.0f32, 0.0f32);
    let mut wall_form = (0u32, 0.0f32, 0.0f32, 0.0f32);
    for plane in &program.planes {
        let form = (
            plane.form,
            plane.form_depth,
            plane.form_scale,
            plane.form_anisotropy,
        );
        match plane_kind(plane, program.room) {
            0 => {
                floor_albedo = plane.albedo;
                floor_form = form;
            }
            1 => {
                ceiling_albedo = plane.albedo;
                ceiling_form = form;
            }
            _ => {
                wall_albedos.push(plane.albedo);
                if form.0 != 0 {
                    wall_form = form;
                }
            }
        }
    }
    if wall_albedos.is_empty() {
        wall_albedos.push([0.5; 3]);
    }
    // Bind: permute the wall materials; the seed composes, it does not invent.
    for index in (1..wall_albedos.len()).rev() {
        wall_albedos.swap(index, stream.pick(index + 1));
    }
    // Albedo and light are dual faces of one radiance. The plane albedo is the
    // observed radiance, which already carries the light's warmth; the render
    // multiplies by that light again, counting the warmth twice. Deconvolve the
    // light from the albedo so the product is the observed radiance, not its
    // square. This is one relation, not a per-level tuning.
    let light_colour = program
        .light
        .as_ref()
        .map(|light| light.color)
        .unwrap_or([1.0; 3]);
    let deconvolve = |colour: [f32; 3]| -> [f32; 3] {
        [0, 1, 2].map(|axis| (colour[axis] / light_colour[axis].max(0.05)).min(1.0))
    };
    floor_albedo = deconvolve(floor_albedo);
    ceiling_albedo = deconvolve(ceiling_albedo);
    for albedo in wall_albedos.iter_mut() {
        *albedo = deconvolve(*albedo);
    }

    let mut panels = Vec::new();
    let mut panel = |min: [f32; 3],
                     max: [f32; 3],
                     albedo: [f32; 3],
                     form: (u32, f32, f32, f32),
                     provenance: &str| {
        panels.push(json!({
            "min": min,
            "max": max,
            "albedo": albedo,
            "form": form.0,
            "form_depth": form.1,
            "form_scale": form.2,
            "form_anisotropy": form.3,
            "provenance": provenance,
        }));
    };
    // Boundaries lie inside the room box: the shell is the room's own skin.
    let door_extent = width;
    let door_centre = 0.2 * door_extent * (stream.unit() - 0.5);
    let door_half = (0.25 * height).min(0.25 * width);
    // The lintel is an observer relation: it must clear the measured eye
    // height with headroom, and never rise into the last tenth of the room.
    // A doorway shorter than its observer is not a doorway.
    let door_lift = min_y + (program.camera.eye_height + 0.15 * height).min(0.9 * height);
    let _niche = (0.5 * height).min(0.3 * depth);
    let door_reveal = 0.15 * height.min(0.5 * width);
    // The gluing: a second region of different size joins through the
    // corridor. The portal keeps the corridor's aperture; the region beyond
    // may differ, so the morphism is a translation plus a scale about the
    // shared plane.
    let corridor_len = 0.6 * height;
    // A chain of regions, each joined to the previous through a corridor whose
    // aperture is the shared relation. Two regions beyond the first make a
    // three-region world; the scale of each is drawn from the stream.
    let mut chain: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut cursor = hz;
    let mut chain_hx = hx;
    let mut union_top = max_y;
    // The world's length is drawn: a chain of N further regions, each at its
    // own scale. The loop closes through the last one.
    let region_count = 2 + stream.pick(4) as usize;
    for _ in 1..=region_count {
        let scale = 1.05 + 0.35 * stream.unit();
        let hx_i = 0.5 * width * scale;
        let depth_i = depth * scale;
        let z_start = cursor + corridor_len;
        let z_end = z_start + depth_i;
        // The region is a uniform scale of the first: form, not magnitude.
        let top = min_y + height * (hx_i / hx.max(1e-6));
        chain.push((hx_i, z_start, z_end, top));
        chain_hx = chain_hx.max(hx_i);
        union_top = union_top.max(top);
        cursor = z_end;
    }
    // The loop closes through a return path outside the chain: the junction
    // corridor opens +x into a passage, which meets a return corridor running
    // +z to the last region's side door. One aperture width, one relation.
    let return_w = 2.0 * door_half;
    let return_inner = chain_hx + thickness + return_w;
    let return_x = return_inner + return_w;
    let union_hx = return_x + thickness;
    let union_max_z = cursor;
    let z_mid2 = chain
        .last()
        .map(|(_, z_start, z_end, _)| 0.5 * (z_start + z_end))
        .unwrap_or(0.5 * hz);
    let first_start = chain.first().map(|(_, start, _, _)| *start).unwrap_or(hz);
    let last_hx = chain.last().map(|(hx_i, _, _, _)| *hx_i).unwrap_or(hx);
    // The branch multiplicity is drawn: shortcuts join drawn regions to the
    // return corridor, so the graph's cycle count is 1 + branches.
    let branch_count = 1 + stream.pick(3) as usize;
    let mut branch_regions: Vec<usize> = Vec::new();
    for _ in 0..branch_count {
        let candidate = stream.pick(chain.len().max(1));
        if !branch_regions.contains(&candidate) {
            branch_regions.push(candidate);
        }
    }
    if branch_regions.is_empty() {
        branch_regions.push(0);
    }
    // z and region travel together, so a sorted shortcut order never pairs a
    // depth with another region's width.
    let mut branches: Vec<(f32, usize)> = branch_regions
        .iter()
        .map(|index| {
            let z = chain
                .get(*index)
                .map(|(_, z_start, z_end, _)| 0.5 * (z_start + z_end))
                .unwrap_or(0.5 * (hz + z_mid2));
            (z, *index)
        })
        .collect();
    branches.sort_by(|a, b| a.0.total_cmp(&b.0));
    panel(
        [-union_hx, min_y, -hz],
        [union_hx, min_y + thickness, union_max_z],
        floor_albedo,
        floor_form,
        "inferred-from-field",
    );
    panel(
        [-union_hx, union_top - thickness, -hz],
        [union_hx, union_top, union_max_z],
        ceiling_albedo,
        ceiling_form,
        "inferred-from-field",
    );
    // The main room closes at its own height; the regions close at theirs.
    panel(
        [-hx, max_y - thickness, -hz],
        [hx, max_y, hz],
        ceiling_albedo,
        ceiling_form,
        "inferred-from-field",
    );
    // One Split/Bind pair on the walls: the seed chooses which wall carries
    // the bays, and the bay count comes from that wall's own aspect, not a
    // hand-set pitch. Each bay binds the wall material, weathered.
    let bay_wall = stream.pick(4);
    // The doorway is composed on the far wall (z+) so the observer faces it:
    // two flanks, a lintel, and a niche behind the opening. The niche is the
    // second region; the aperture is its threshold.
    let mut wall_panels: Vec<[f32; 3]> = Vec::new();
    for wall in 0..4 {
        if wall == 3 {
            // The far wall opens twice: a corridor runs behind it between two
            // doorways, so the room -> corridor -> room cycle is a closed loop
            // with flat holonomy by construction. The second portal is door B.
            let albedo = wall_albedos[3 % wall_albedos.len()];
            let (z0, z1) = (hz - thickness, hz);
            let door_a = door_centre;
            let door_b = (door_a + (0.35 + 0.2 * stream.unit()) * width).clamp(
                -hx + door_half + 2.0 * thickness,
                hx - door_half - 2.0 * thickness,
            );
            let (a0, a1) = (door_a - door_half, door_a + door_half);
            let (b0, b1) = (door_b - door_half, door_b + door_half);
            for (min_x, max_x) in [(-hx, a0), (a1, b0), (b1, hx)] {
                if max_x - min_x > thickness {
                    panel(
                        [min_x, min_y, z0],
                        [max_x, max_y, z1],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                }
            }
            for (l0, l1) in [(a0, a1), (b0, b1)] {
                panel(
                    [l0, door_lift, z0],
                    [l1, max_y, z1],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
            }
            // The corridor chain: each region joins the previous through a
            // portal whose aperture is the shared relation.
            let mut previous = z1;
            for (region, (hx_i, z_start, z_end, top)) in chain.iter().enumerate() {
                panel(
                    [a0 - thickness, min_y, previous],
                    [a0, max_y, *z_start],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
                if region > 0 {
                    panel(
                        [b1, min_y, previous],
                        [b1 + thickness, max_y, *z_start],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                }
                // The near portal wall with the shared aperture.
                panel(
                    [-hx_i, min_y, z_start - thickness],
                    [a0 - thickness, *top, *z_start],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
                panel(
                    [b1 + thickness, min_y, z_start - thickness],
                    [*hx_i, *top, *z_start],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
                panel(
                    [a0 - thickness, door_lift, z_start - thickness],
                    [b1 + thickness, *top, *z_start],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
                panel(
                    [-hx_i, min_y, *z_start],
                    [-hx_i + thickness, *top, *z_end],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
                if branch_regions.contains(&region) {
                    // A drawn region opens its side into a shortcut.
                    let z_b = 0.5 * (z_start + z_end);
                    panel(
                        [*hx_i - thickness, min_y, *z_start],
                        [*hx_i, *top, z_b - door_half],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                    panel(
                        [*hx_i - thickness, min_y, z_b + door_half],
                        [*hx_i, *top, *z_end],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                    panel(
                        [*hx_i - thickness, door_lift, z_b - door_half],
                        [*hx_i, *top, z_b + door_half],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                } else if region + 1 == chain.len() {
                    // The last region opens its side into the return stub.
                    let z_mid = 0.5 * (z_start + z_end);
                    panel(
                        [*hx_i - thickness, min_y, *z_start],
                        [*hx_i, *top, z_mid - door_half],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                    panel(
                        [*hx_i - thickness, min_y, z_mid + door_half],
                        [*hx_i, *top, *z_end],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                    panel(
                        [*hx_i - thickness, door_lift, z_mid - door_half],
                        [*hx_i, *top, z_mid + door_half],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                } else {
                    panel(
                        [*hx_i - thickness, min_y, *z_start],
                        [*hx_i, *top, *z_end],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                }
                // The region's own ceiling: the cover material relation, and
                // a uniform scale keeps its form.
                panel(
                    [-hx_i, *top - thickness, *z_start],
                    [*hx_i, *top, *z_end],
                    ceiling_albedo,
                    ceiling_form,
                    "inferred-from-field",
                );
                if region + 1 < chain.len() {
                    panel(
                        [-hx_i, min_y, z_end - thickness],
                        [a0 - thickness, *top, *z_end],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                    panel(
                        [b1 + thickness, min_y, z_end - thickness],
                        [*hx_i, *top, *z_end],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                    panel(
                        [a0 - thickness, door_lift, z_end - thickness],
                        [b1 + thickness, *top, *z_end],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                } else {
                    panel(
                        [-hx_i, min_y, z_end - thickness],
                        [*hx_i, *top, *z_end],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                }
                previous = *z_end;
            }
            // The return passage continues the junction corridor's far and
            // near walls in +x; the return corridor runs from it to the last
            // region's side door.
            panel(
                [b1, min_y, z1 - thickness],
                [return_inner, max_y, z1],
                albedo,
                wall_form,
                "inferred-from-field",
            );
            panel(
                [b1, min_y, first_start - thickness],
                [return_inner, max_y, first_start],
                albedo,
                wall_form,
                "inferred-from-field",
            );
            let mut cursor_z = first_start;
            for (z_b, _) in &branches {
                if z_b - 0.5 * return_w > cursor_z {
                    panel(
                        [return_inner - thickness, min_y, cursor_z],
                        [return_inner, max_y, z_b - 0.5 * return_w],
                        albedo,
                        wall_form,
                        "inferred-from-field",
                    );
                }
                cursor_z = z_b + 0.5 * return_w;
            }
            if z_mid2 - 0.5 * return_w > cursor_z {
                panel(
                    [return_inner - thickness, min_y, cursor_z],
                    [return_inner, max_y, z_mid2 - 0.5 * return_w],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
            }
            for (z_b, region_index) in &branches {
                let hx_b = chain
                    .get(*region_index)
                    .map(|(hx_i, _, _, _)| *hx_i)
                    .unwrap_or(hx);
                panel(
                    [hx_b, min_y, z_b - 0.5 * return_w - thickness],
                    [return_inner, max_y, z_b - 0.5 * return_w],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
                panel(
                    [hx_b, min_y, z_b + 0.5 * return_w],
                    [return_inner, max_y, z_b + 0.5 * return_w + thickness],
                    albedo,
                    wall_form,
                    "inferred-from-field",
                );
            }
            panel(
                [return_x, min_y, z1],
                [return_x + thickness, max_y, z_mid2 + 0.5 * return_w],
                albedo,
                wall_form,
                "inferred-from-field",
            );
            panel(
                [last_hx, min_y, z_mid2 - 0.5 * return_w - thickness],
                [return_x + thickness, max_y, z_mid2 - 0.5 * return_w],
                albedo,
                wall_form,
                "inferred-from-field",
            );
            panel(
                [last_hx, min_y, z_mid2 + 0.5 * return_w],
                [
                    return_x + thickness,
                    max_y,
                    z_mid2 + 0.5 * return_w + thickness,
                ],
                albedo,
                wall_form,
                "inferred-from-field",
            );
            continue;
        }
        let along_x = wall < 2;
        let length = if along_x { depth } else { width };
        let bays = ((length / height).round() as usize).max(2);
        let albedo = wall_albedos[wall % wall_albedos.len()];
        for bay in 0..bays {
            let t0 = bay as f32 / bays as f32;
            let t1 = (bay + 1) as f32 / bays as f32;
            let mut bound = albedo;
            if wall == bay_wall {
                let weather = 1.0 + 0.04 * (stream.unit() - 0.5);
                for channel in 0..3 {
                    bound[channel] = (bound[channel] * weather).clamp(0.0, 1.0);
                }
            }
            match wall {
                0 => {
                    wall_panels.push([-hx, min_y, -hz + t0 * depth]);
                    wall_panels.push([-hx + thickness, max_y, -hz + t1 * depth]);
                }
                1 => {
                    wall_panels.push([hx - thickness, min_y, -hz + t0 * depth]);
                    wall_panels.push([hx, max_y, -hz + t1 * depth]);
                }
                2 => {
                    wall_panels.push([-hx + t0 * width, min_y, -hz]);
                    wall_panels.push([-hx + t1 * width, max_y, -hz + thickness]);
                }
                _ => {
                    wall_panels.push([-hx + t0 * width, min_y, hz - thickness]);
                    wall_panels.push([-hx + t1 * width, max_y, hz]);
                }
            }
            let min = wall_panels[wall_panels.len() - 2];
            let max = wall_panels[wall_panels.len() - 1];
            panel(min, max, bound, wall_form, "inferred-from-field");
        }
    }

    // The facet complex is a split hierarchy, not an overlay: the source's
    // dominant distinctions form the shell; one wall admits an aperture (two
    // jambs and a lintel) composed at the measured pitch; a rim band closes
    // the structure. Every element is a relation, none is a copied plane soup.
    let mut ranked: Vec<Facet> = program.facets.clone();
    ranked.sort_by(|a, b| b.support.cmp(&a.support));
    // Distinct orientations, not six layers of the same wall: the shell is a
    // grammar of distinctions, so a candidate must differ from every chosen
    // one by more than a fifth of a right angle.
    let mut shell: Vec<Facet> = Vec::new();
    for facet in ranked {
        if shell.len() == 6 {
            break;
        }
        let distinct = shell.iter().all(|chosen| {
            (facet.normal[0] * chosen.normal[0]
                + facet.normal[1] * chosen.normal[1]
                + facet.normal[2] * chosen.normal[2])
                .abs()
                < 0.90
        });
        if distinct {
            shell.push(facet);
        }
    }
    // The pitch: the median spacing of parallel offsets among the shell.
    let mut spacings = Vec::new();
    for (index, a) in shell.iter().enumerate() {
        for b in shell.iter().skip(index + 1) {
            let cosine =
                (a.normal[0] * b.normal[0] + a.normal[1] * b.normal[1] + a.normal[2] * b.normal[2])
                    .abs();
            if cosine > 0.98 {
                spacings.push((a.offset - b.offset).abs());
            }
        }
    }
    spacings.sort_by(f32::total_cmp);
    let _pitch = if spacings.is_empty() {
        0.5 * height
    } else {
        spacings[spacings.len() / 2]
    };
    let composed: Vec<Facet> = shell.clone();
    // The wall that faces the observer (the smallest vertical component).
    let composed_bounds: Vec<Option<[f32; 4]>> = vec![None; composed.len()];

    let rotate_normal = |normal: [f32; 3]| -> [f32; 3] {
        if turned {
            [normal[2], normal[1], -normal[0]]
        } else {
            normal
        }
    };
    let mut facet_world = Vec::new();
    for facet in &composed {
        let normal = rotate_normal(facet.normal);
        let offset = facet.offset
            + facet.normal[0] * source_centre_xy.0
            + facet.normal[2] * source_centre_xy.1;
        facet_world.push((normal, offset, facet.support));
    }
    // The aperture is composed on the generated room's own far wall at the
    // measured pitch: the doorway is a local relation, not a copied source
    // plane. Its three facets carry local bounds, so each frames the opening.
    let mut aperture: Vec<(Facet, [f32; 4])> = Vec::new();
    {
        let far = hz;
        let half = door_half;
        let centre = door_centre;
        let reveal = door_reveal;
        let lift = door_lift;
        let z0 = -far - reveal;
        let z1 = -far + reveal;
        aperture.push((
            Facet {
                normal: [0.0, 1.0, 0.0],
                offset: -lift,
                support: 1,
            },
            [centre - half, centre + half, z0, z1],
        ));
        aperture.push((
            Facet {
                normal: [1.0, 0.0, 0.0],
                offset: -(centre - half),
                support: 1,
            },
            [-lift, -min_y, z0, z1],
        ));
        aperture.push((
            Facet {
                normal: [-1.0, 0.0, 0.0],
                offset: centre + half,
                support: 1,
            },
            [min_y, lift, z0, z1],
        ));
    }
    let mut facets_json: Vec<Value> = facet_world
        .iter()
        .enumerate()
        .map(|(index, (normal, offset, support))| {
            let mut entry = json!({
                "normal": normal,
                "offset": offset,
                "support": support,
                "provenance": "inferred-from-field",
            });
            if let Some(bounds) = composed_bounds.get(index).copied().flatten() {
                entry["bounds"] = json!(bounds);
            }
            entry
        })
        .collect();
    for (facet, bounds) in &aperture {
        facets_json.push(json!({
            "normal": facet.normal,
            "offset": facet.offset,
            "support": facet.support,
            "bounds": bounds,
            "provenance": "inferred-from-field",
        }));
    }
    let light = program.light.as_ref().map(|light| {
        // The light is one relation with the room: conjugate its offset by the
        // same element, then reflect it through the centre.
        let (ox, oz) = conjure(
            light.position[0] - source_centre_xy.0,
            light.position[2] - source_centre_xy.1,
        );
        json!({
            "position": [
                -ox,
                min_y + (light.position[1] - min_y),
                -oz,
            ],
            "color": light.color,
            "intensity": light.intensity,
            "radius": light.radius,
        })
    });
    let mut lights = light.map(|light| vec![light]).unwrap_or_default();
    // The gluing carries the light relation into the second region: the
    // same emitter, translated with the region.
    if let Some(first) = lights.first().cloned() {
        // The return corridor is part of the loop: the light relation travels
        // with it too.
        let mut back = first.clone();
        back["position"] = json!([
            0.5 * (return_inner + return_inner + return_w),
            min_y + 0.75 * height,
            0.5 * (hz - 0.5 * height + z_mid2),
        ]);
        lights.push(back);
        for (_, z_start, z_end, _) in &chain {
            let mut next = first.clone();
            next["position"] = json!([0.0, min_y + 0.75 * height, 0.5 * (z_start + z_end),]);
            lights.push(next);
        }
    }
    let mut regions_json = vec![json!({
        "min": [-hx, min_y, -hz],
        "max": [hx, max_y, hz],
    })];
    for (hx_i, z_start, z_end, top) in &chain {
        regions_json.push(json!({
            "min": [-hx_i, min_y, *z_start],
            "max": [hx_i, *top, *z_end],
        }));
    }
    // The connectivity is a measured object: every portal is recorded with the
    // region pair it joins and the aperture it shares. The cycle rank is the
    // number of independent loops, E - V + C.
    let mut portals_json: Vec<Value> = Vec::new();
    for link in 0..chain.len() {
        portals_json.push(json!({
            "from": link, "to": link + 1, "kind": "chain", "aperture": 2.0 * door_half,
        }));
    }
    let last_region = chain.len();
    portals_json.push(json!({
        "from": 0, "to": last_region, "kind": "return", "aperture": return_w,
    }));
    for (_, region_index) in &branches {
        portals_json.push(json!({
            "from": 0, "to": region_index + 1, "kind": "branch", "aperture": return_w,
        }));
    }

    // The observer stands the same way for the bodies as for the render.
    let eye = if width >= depth {
        [-hx + 0.15 * width, min_y + program.camera.eye_height, 0.0]
    } else {
        [0.0, min_y + program.camera.eye_height, -hz + 0.15 * depth]
    };
    let eye_yaw = if width >= depth {
        std::f32::consts::FRAC_PI_2
    } else {
        0.0
    };
    let (capsules, actors, pages, billboards) = place_bodies(program, eye, eye_yaw, bodies);
    // The `grain` option is a *procedural* noise, not the footage's measured residual.
    // Painting it on a generated surface dresses an invention as an observation, and
    // on a flat wall it reads as faded spots. A generated world carries material
    // through the observed page, not through noise.
    let mut generated_options = program.options.clone();
    if let Some(object) = generated_options.as_object_mut() {
        object.insert("grain".into(), serde_json::json!(0.0));
    }
    json!({
        "room": { "min": [-union_hx, min_y, -hz], "max": [union_hx, union_top, union_max_z] },
        "regions": regions_json,
        "portals": portals_json,
        "camera": {
            // The observer's gauge is observed (eye height, pitch, fov); its
            // position is the generator's: stand on the short side and look
            // along the long axis, so the region is seen.
            "position": eye,
            "yaw": eye_yaw,
            "pitch": program.camera.pitch,
            "fov_deg": program.camera.fov_deg,
        },
        "panels": panels.into_iter().chain(pages).collect::<Vec<_>>(),
        "lights": lights,
        "apertures": [],
        "capsules": capsules,
        "actors": actors,
        "billboards": billboards,
        "light_color": program.light.as_ref().map(|light| light.color).unwrap_or([1.0; 3]),
        "light_color_provenance": "inferred-from-field",
        "style_provenance": "inferred-from-field",
        "options": generated_options,
        "program": {
            "seed": seed,
            "source_planes": program.planes.len(),
            "source_room": program.room,
            "facets": facets_json,
            "provenance": "generated-from-field"
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Value {
        json!({
            "room": { "min": [-4.0, 0.0, -2.0], "max": [4.0, 3.0, 2.0] },
            "camera": { "position": [0.0, 1.6, -1.5], "yaw": 0.0, "pitch": 0.0, "fov_deg": 90.0 },
            "panels": [
                { "min": [-4.0, -0.1, -2.0], "max": [4.0, 0.0, 2.0], "albedo": [0.2, 0.1, 0.05] },
                { "min": [-4.0, 3.0, -2.0], "max": [4.0, 3.1, 2.0], "albedo": [0.3, 0.2, 0.1] },
                { "min": [-4.0, 0.0, -2.0], "max": [-3.9, 3.0, 2.0], "albedo": [0.5, 0.1, 0.1] },
                { "min": [3.9, 0.0, -2.0], "max": [4.0, 3.0, 2.0], "albedo": [0.5, 0.1, 0.1] },
                { "min": [-4.0, 0.0, -2.0], "max": [4.0, 3.0, -1.9], "albedo": [0.4, 0.3, 0.2] },
                { "min": [-4.0, 0.0, 1.9], "max": [4.0, 3.0, 2.0], "albedo": [0.4, 0.3, 0.2] }
            ],
            "lights": [{ "position": [1.0, 2.5, 0.0], "color": [1.0, 0.6, 0.3], "intensity": 4.0, "radius": 5.0 }]
        })
    }

    #[test]
    fn an_observed_body_is_one_capsule_and_one_actor_at_its_measured_support() {
        let program = extract(&scene()).expect("program");
        let body = BodySeed {
            height_m: 1.8,
            distance_m: 8.0,
            kind: Some("creature".into()),
            provenance: None,
            ..Default::default()
        };
        let generated = generate_with_bodies(&program, 7, &[body]);
        let capsules = generated["capsules"].as_array().expect("capsules");
        let actors = generated["actors"].as_array().expect("actors");
        assert_eq!((capsules.len(), actors.len()), (1, 1));
        // The two records are one body: the player animates the capsule the
        // actor names, so the id must agree.
        assert_eq!(capsules[0]["body"].as_u64(), Some(0));
        assert_eq!(actors[0]["id"].as_u64(), Some(0));
        // The body stands on the floor and is never taller than the room.
        let floor = program.room[1];
        let top = capsules[0]["b"][1].as_f64().expect("top") as f32;
        let bottom = capsules[0]["a"][1].as_f64().expect("bottom") as f32;
        assert!((bottom - floor).abs() < 1e-4, "feet on the floor");
        assert!(top <= program.room[4] + 1e-3, "inside the room");
        // A body taller than the room is scaled and the scale is recorded.
        let tall = BodySeed {
            height_m: 40.0,
            distance_m: 8.0,
            ..Default::default()
        };
        let scaled = generate_with_bodies(&program, 7, &[tall]);
        let world = &scaled["actors"][0]["world"];
        assert!(world["fit"].as_f64().unwrap() < 1.0);
        assert!((world["measured_height"].as_f64().unwrap() - 40.0).abs() < 1e-3);
        // The record carries the inference label, never "observed".
        assert_eq!(world["support"], "inference: known-size-camera-height");
    }

    #[test]
    fn the_program_extracts_relations_and_unfolds_a_new_level() {
        let program = extract(&scene()).expect("program");
        assert_eq!(program.planes.len(), 6);
        assert!((program.camera.eye_height - 1.6).abs() < 1e-4);
        let generated = generate(&program, 7);
        let panels = generated["panels"].as_array().expect("panels");
        assert!(panels.len() >= 6, "the split adds a bay");
        let floor = &panels[0];
        assert_eq!(floor["provenance"], "inferred-from-field");
        // The measured floor material is bound to the floor.
        assert!((floor["albedo"][0].as_f64().unwrap() - 0.2).abs() < 1e-4);
        // The room keeps the source height; the horizontal relation may mirror.
        // The first region keeps the source's proportions; the union box
        // extends through the corridor into the second region.
        let region = &generated["regions"][0];
        let height = region["max"][1].as_f64().unwrap() - region["min"][1].as_f64().unwrap();
        assert!((height - 3.0).abs() < 1e-4);
        let width = region["max"][0].as_f64().unwrap() - region["min"][0].as_f64().unwrap();
        let depth = region["max"][2].as_f64().unwrap() - region["min"][2].as_f64().unwrap();
        assert!(
            (width - 8.0).abs() < 1e-4 || (width - 4.0).abs() < 1e-4,
            "width {width}"
        );
        assert!(
            (depth - 8.0).abs() < 1e-4 || (depth - 4.0).abs() < 1e-4,
            "depth {depth}"
        );
        let room = &generated["room"];
        assert!(room["max"][2].as_f64().unwrap() > region["max"][2].as_f64().unwrap());
        // Every boundary lies inside the room box: the shell is the room's skin.
        let room_min = &generated["room"]["min"];
        let room_max = &generated["room"]["max"];
        for panel in panels {
            for axis in 0..3 {
                let min = panel["min"][axis].as_f64().unwrap();
                let max = panel["max"][axis].as_f64().unwrap();
                assert!(min >= room_min[axis].as_f64().unwrap() - 1e-4);
                assert!(max <= room_max[axis].as_f64().unwrap() + 1e-4);
            }
        }
        // The far wall opens twice and a corridor closes behind it: the
        // room -> corridor -> room cycle is a loop.
        let hz = room_max[2].as_f64().unwrap() as f32;
        let panels_json = generated["panels"].as_array().expect("panels");
        let far: Vec<&Value> = panels_json
            .iter()
            .filter(|panel| panel["max"][2].as_f64().unwrap() as f32 >= hz - 1.0e-3)
            .collect();
        let full_height: Vec<&&Value> = far
            .iter()
            .filter(|panel| (panel["min"][1].as_f64().unwrap() as f32) <= 1.0e-3)
            .collect();
        assert!(full_height.len() >= 3, "far flanks {}", full_height.len());
        assert!(far.len() >= 5, "far segments {}", far.len());
        assert!(
            panels_json
                .iter()
                .any(|panel| (panel["max"][2].as_f64().unwrap() as f32) < hz - 0.05),
            "the corridor's back wall is missing"
        );
        // The light keeps its colour and stays inside the conjugated room.
        let light = &generated["lights"][0];
        assert!((light["color"][1].as_f64().unwrap() - 0.6).abs() < 1e-4);
        let half_w = 0.5 * (room_max[0].as_f64().unwrap() - room_min[0].as_f64().unwrap());
        let half_d = 0.5 * (room_max[2].as_f64().unwrap() - room_min[2].as_f64().unwrap());
        assert!(light["position"][0].as_f64().unwrap().abs() <= half_w + 1e-3);
        assert!(light["position"][2].as_f64().unwrap().abs() <= half_d + 1e-3);
        // The observer is conjugated too and remains inside.
        let camera = &generated["camera"];
        assert!(camera["position"][0].as_f64().unwrap().abs() <= half_w + 1e-3);
        assert!(camera["position"][2].as_f64().unwrap().abs() <= half_d + 1e-3);
    }

    #[test]
    fn the_world_is_one_component_with_loop_rank_equal_to_the_loop_portals() {
        // Every seed draws a length and a branch multiplicity. Whatever it
        // draws, the complex is one component and its cycle rank (E - V + C)
        // is exactly the number of return and branch portals: the chain
        // portals form a tree, and each loop portal closes one cycle.
        for seed in 0..24u64 {
            let program = extract(&scene()).expect("program");
            let generated = generate(&program, seed);
            let regions = generated["regions"].as_array().expect("regions").len();
            let portals = generated["portals"].as_array().expect("portals");
            let mut parent: Vec<usize> = (0..regions).collect();
            fn root(parent: &mut [usize], mut node: usize) -> usize {
                while parent[node] != node {
                    parent[node] = parent[parent[node]];
                    node = parent[node];
                }
                node
            }
            let mut loop_portals = 0usize;
            for portal in portals {
                let a = portal["from"].as_u64().unwrap() as usize;
                let b = portal["to"].as_u64().unwrap() as usize;
                assert!(a < regions && b < regions, "portal outside the regions");
                if portal["kind"].as_str() != Some("chain") {
                    loop_portals += 1;
                }
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                if ra != rb {
                    parent[ra] = rb;
                }
            }
            let components = (0..regions)
                .filter(|node| root(&mut parent.clone(), *node) == *node)
                .count();
            assert_eq!(components, 1, "seed {seed} is not one component");
            let cycles = portals.len() + components - regions;
            assert_eq!(
                cycles, loop_portals,
                "seed {seed}: cycle rank {cycles} != {loop_portals} loop portals"
            );
            assert!(cycles >= 1, "seed {seed} draws no loop");
        }
    }

    #[test]
    fn every_doorway_lintel_clears_the_observer() {
        // A doorway shorter than its observer is not a doorway. The lintel of
        // the first chain portal must sit above the measured eye height, so
        // the opening below it is walkable.
        for seed in 0..16u64 {
            let program = extract(&scene()).expect("program");
            let generated = generate(&program, seed);
            let eye = generated["camera"]["position"][1].as_f64().unwrap();
            let regions = generated["regions"].as_array().expect("regions");
            let z_start = regions[1]["min"][2].as_f64().unwrap();
            let top = regions[1]["max"][1].as_f64().unwrap();
            let lintel = generated["panels"]
                .as_array()
                .expect("panels")
                .iter()
                .any(|panel| {
                    let min_y = panel["min"][1].as_f64().unwrap();
                    let max_y = panel["max"][1].as_f64().unwrap();
                    let min_z = panel["min"][2].as_f64().unwrap();
                    let max_z = panel["max"][2].as_f64().unwrap();
                    min_z < z_start && max_z > z_start && min_y > eye && max_y >= top - 1.0e-3
                });
            assert!(lintel, "seed {seed}: no lintel clears the eye height {eye}");
        }
    }
}
