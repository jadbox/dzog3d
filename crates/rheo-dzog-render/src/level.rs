//! Production level adapter: observed BSP triangles become one support, one
//! active set, one BVH, and streamed lightmaps.
//!
//! The adapter does not introduce a room transport partition. Pages are world
//! cells; a triangle belongs to the page containing its centroid, and the same
//! page selection drives support bricks, geometry visibility, and lightmap
//! residency.

use std::collections::BTreeSet;

use crate::bvh::Bvh;
use crate::caustic::RefractiveChart;
use crate::field_scene::{EnfoldedFrame, FieldScene, FrameMoment, PreparedFrame};
use crate::pages::PageLod;
use crate::q2::{LevelMaterial, LevelTriangle, Q2Level};
use crate::room::RoomScene;
use crate::room::{
    GiBrickStats, MAX_OBSERVED_LIGHTMAPS, MAX_OBSERVED_NODES, MAX_OBSERVED_TRIS,
    OBSERVED_TEXTURE_SIZE, ObservedGeometry, ObservedNode, ObservedTexture, ObservedTriangle,
    build_gi_brick_table,
};
use rheo_dzog::projection::FieldSupport;

pub const LIGHTMAP_PAGE: usize = 128;
const LIGHTMAP_BYTES: usize = LIGHTMAP_PAGE * LIGHTMAP_PAGE * 3;

/// A sampled point on the observed boundary. Surfels are the adapter's
/// resolution-independent geometry sampling; the BVH remains the exact face
/// query for rays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surfel {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub albedo: [f32; 3],
    pub material: u32,
    pub page: [i32; 3],
}

/// One streamed lightmap page. `rgba` is 128×128 texels.
#[derive(Clone, Debug)]
pub struct LightmapPage {
    pub rgba: Vec<u8>,
    pub source_bytes: usize,
}

/// One observed light entity in renderer space (Y-up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
}

/// Parse Quake 2 light entities. Origins are converted to Y-up; the adapter
/// does not invent lights that are not in the BSP entity string.
pub fn parse_lights(entities: &str, limit: usize) -> Vec<LevelLight> {
    let mut lights = Vec::new();
    for block in entities.split('}') {
        let mut origin = None;
        let mut color = [1.0, 1.0, 1.0];
        let mut intensity = None;
        let mut classname = None;
        for line in block.lines() {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() < 4 {
                continue;
            }
            let key = parts[1];
            let value = parts[3];
            match key {
                "origin" => {
                    let values = parse_floats(value);
                    if values.len() >= 3 {
                        origin = Some(crate::q2::q2_to_y_up([values[0], values[1], values[2]]));
                    }
                }
                "_color" => {
                    let values = parse_floats(value);
                    if values.len() >= 3 {
                        color = [values[0], values[1], values[2]];
                    }
                }
                "light" => intensity = parse_floats(value).first().copied(),
                "classname" => classname = Some(value.to_string()),
                _ => {}
            }
        }
        if classname.as_deref() == Some("light")
            && let (Some(position), Some(intensity)) = (origin, intensity)
            && intensity > 0.0
        {
            lights.push(LevelLight {
                position,
                color,
                intensity,
            });
            if lights.len() == limit {
                break;
            }
        }
    }
    lights
}

fn parse_floats(text: &str) -> Vec<f32> {
    text.split_whitespace()
        .filter_map(|value| value.trim_matches('"').parse().ok())
        .collect()
}

/// One procedural observed material: the synthetic section's appearance
/// relation. The shader evaluates the pattern from world position and UV; this
/// is one material record, not a panel registry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SyntheticMaterial {
    pub base: [f32; 3],
    pub accent: [f32; 3],
    pub kind: u32,
    pub bullseye: f32,
    /// Dielectric medium: transmission, IOR, density.
    pub transmission: f32,
    pub ior: f32,
    pub density: f32,
    pub absorption: [f32; 3],
    /// Metal response of the same boundary. Zero keeps the diffuse section.
    pub metallic: f32,
    pub roughness: f32,
    /// The reverse side of the same boundary. `two_sided` publishes it; the
    /// back albedo is the appearance seen from behind, not a shaded guess.
    pub two_sided: bool,
    pub back_albedo: [f32; 3],
    /// Analytic micro-form: kind, depth, scale, anisotropy.
    pub form: [f32; 4],
    /// Spectral spread of the dielectric IOR.
    pub dispersion: f32,
    /// Contrast gain on the direct term, derived per frame from the scene's
    /// observed class. `1` is the identity: an observed material, or any scene
    /// with no observed class to calibrate against.
    pub evidence_gain: f32,
    /// Reference irradiance the gain compresses about, so the mean is kept.
    pub evidence_ref: f32,
}

impl SyntheticMaterial {
    /// Pack the one material record into the renderer's slot. Every optical
    /// and appearance field comes from `MaterialSection`; the slot is a
    /// projection, not a second material.
    pub fn from_section(section: &super::material::MaterialSection) -> Self {
        Self {
            base: section.albedo,
            accent: section.accent,
            kind: section.pattern,
            bullseye: section.pattern_scale,
            transmission: section.transmission,
            ior: section.ior,
            density: section.optical_density,
            absorption: section.absorption,
            metallic: section.metallic,
            roughness: section.roughness,
            two_sided: section.two_sided,
            back_albedo: section.back_albedo,
            form: section.form.packed(),
            dispersion: section.dispersion,
            evidence_gain: 1.0,
            evidence_ref: 0.0,
        }
    }
}

/// Page key reserved for geometry that spans more than one page.
pub const BASE_PAGE_KEY: [i32; 3] = [i32::MAX, i32::MAX, i32::MAX];

/// Per-frame projection of the level adapter.
#[derive(Clone, Debug)]
pub struct LevelFrame {
    pub field: PreparedFrame,
    /// The structural record the field was unfolded from. Optional observation
    /// sections attach to `field` after this record is enfolded.
    pub record: EnfoldedFrame,
    pub active_triangles: Vec<u32>,
    pub resident_lightmap_pages: Vec<u32>,
    pub resident_bytes: usize,
}

/// One page's mesh geometry. Fine and coarse meshes carry independent
/// triangle/node bases; selection never mixes bases across pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageMesh {
    pub tri_base: u32,
    pub node_base: u32,
    pub root: u32,
    pub triangle_count: u32,
    pub node_count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageGeometry {
    pub key: [i32; 3],
    pub fine: PageMesh,
    pub coarse: Option<PageMesh>,
}

/// One observed structural complex: the authority for support, ray geometry,
/// material relations, surfels, and page keys. `LevelAdapter` is the
/// compatibility name used by the current examples.
pub struct FieldComplex {
    pub level: Q2Level,
    pub bvh: Bvh,
    pub cell_size: f32,
    pub gi_min: [f32; 3],
    pub gi_max: [f32; 3],
    pub gi_dims: [usize; 3],
    pub support: Vec<u8>,
    pub support_counts: [usize; 3],
    /// The one fine support record when the scene publishes it.
    pub one_support: Option<std::sync::Arc<FieldSupport>>,
    pub surfels: Vec<Surfel>,
    pub lightmap_pages: Vec<LightmapPage>,
    pub caustics: Vec<RefractiveChart>,
    pub scene: FieldScene,
    pub page_size: f32,
    triangle_pages: Vec<[i32; 3]>,
    page_keys: Vec<[i32; 3]>,
    page_roots: Vec<u32>,
    page_tri_base: Vec<u32>,
    page_obs: std::sync::Arc<Vec<ObservedTriangle>>,
    page_vertex_indices: std::sync::Arc<Vec<[u32; 3]>>,
    page_obs_material: std::sync::Arc<Vec<u32>>,
    page_nodes: std::sync::Arc<Vec<ObservedNode>>,
    pub page_geometry: Vec<PageGeometry>,
    pub page_index: std::collections::BTreeMap<[i32; 3], usize>,
    /// Geometry too large to localize in one page: always resident. Its page
    /// key is the base page, and it is never evicted.
    pub base_geometry: Option<PageGeometry>,
    /// Per-material emission used by the observed shading projection.
    pub emission_slots: Vec<f32>,
    /// The authored field-chart set the frame's active set selects from. It is
    /// one section of the complex, not a per-frame room override.
    pub field_charts: Vec<crate::room::FieldChart>,
    /// The material slot each authored chart position registered. The authored
    /// table stays the source; this record makes registration idempotent so a
    /// sync never duplicates a chart material.
    /// Procedural materials and their per-material slots; -1 means textured
    /// or mean-colour observed geometry.
    pub synthetic_materials: Vec<SyntheticMaterial>,
    synthetic_slots: Vec<i32>,
    transmissive_spheres: Vec<crate::room::Sphere>,
    /// The observed support and its brick table are static; only the page
    /// filter changes per frame.
    brick_table: Vec<[u32; 3]>,
    brick_stats: GiBrickStats,
    /// Static hash of the per-triangle lightmap relation.
    lightmap_hash: u64,
    geometry_hash: u64,
    /// Material → atlas slot and the UV scale from texels to normalized space.
    texture_slots: Vec<i32>,
    material_uv_scale: Vec<[f32; 2]>,
    texture_atlas: std::sync::Arc<Vec<ObservedTexture>>,
    texture_hash: u64,
    cache: std::cell::RefCell<FrameCache>,
}

#[derive(Default)]
struct FrameCache {
    pages: Vec<[i32; 3]>,
    active_triangles: Vec<u32>,
    resident_lightmaps: Vec<u32>,
    resident_bytes: usize,
}

/// Compatibility alias. New code should name `FieldComplex`.
pub type LevelAdapter = FieldComplex;

/// Mean and contrast of the direct irradiance over one panel's face, using the
/// same law the shader applies (`intensity * ndotl / (0.6 + d^2)`).
///
/// Returns `(mean, p95/p5)`. The face normal is the panel's thinnest axis: a
/// slab is one surface, and `|ndotl|` avoids inventing a facing the fit does not
/// know.
fn panel_irradiance(scene: &RoomScene, min: [f32; 3], max: [f32; 3]) -> (f32, f32) {
    let extent = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let axis = (0..3)
        .min_by(|a, b| extent[*a].total_cmp(&extent[*b]))
        .unwrap_or(1);
    let (u_axis, v_axis) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let mut values = Vec::with_capacity(25);
    for u in 0..5 {
        for v in 0..5 {
            let mut p = [0.0f32; 3];
            p[axis] = (min[axis] + max[axis]) * 0.5;
            p[u_axis] = min[u_axis] + extent[u_axis] * (u as f32 + 0.5) / 5.0;
            p[v_axis] = min[v_axis] + extent[v_axis] * (v as f32 + 0.5) / 5.0;
            let mut e = 0.0f32;
            for light in &scene.lights {
                let d = [
                    light.position[0] - p[0],
                    light.position[1] - p[1],
                    light.position[2] - p[2],
                ];
                let d2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(0.25);
                let ndotl = (d[axis] / d2.sqrt()).abs();
                e += light.intensity * ndotl / (0.6 + d2);
            }
            values.push(e);
        }
    }
    values.sort_by(f32::total_cmp);
    let n = values.len();
    let mean = values.iter().sum::<f32>() / n as f32;
    let lo = values[n / 20].max(1.0e-3);
    let hi = values[(n * 19) / 20].max(lo);
    (mean, hi / lo)
}

/// The contrast the scene's **observed** panels exhibit. `None` when nothing in
/// the scene was observed: the rule then has no evidence and does nothing.
fn observed_contrast(scene: &RoomScene) -> Option<f32> {
    let mut contrasts: Vec<f32> = scene
        .panels
        .iter()
        .filter(|panel| panel.material.evidence >= 0.5)
        .map(|panel| panel_irradiance(scene, panel.min, panel.max).1)
        .collect();
    if contrasts.is_empty() {
        return None;
    }
    contrasts.sort_by(f32::total_cmp);
    Some(contrasts[contrasts.len() / 2])
}

/// The surface's own coordinate. One unit is the panel's v extent, so the field
/// page maps with square texels on any rectangular face. A normalized 0..1
/// stretches the page by the face's aspect on every panel that is not square
/// -- the tall bricks on the side walls.
fn panel_uv(size: [f32; 3], axis: usize) -> [[f32; 2]; 4] {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let aspect = size[u] / size[v].max(1.0e-4);
    [[0.0, 0.0], [aspect, 0.0], [aspect, 1.0], [0.0, 1.0]]
}

impl FieldComplex {
    pub fn new(level: Q2Level) -> Result<Self, String> {
        Self::new_with_pages(level, 768.0, 40)
    }

    /// One page manager with an explicit page size and budget. Chunked
    /// terrain uses this; there is still only one active set.
    pub fn new_with_pages(
        level: Q2Level,
        page_size: f32,
        page_budget: usize,
    ) -> Result<Self, String> {
        Self::new_with_lod(level, None, page_size, page_budget)
    }

    pub fn new_with_lod(
        level: Q2Level,
        coarse: Option<Q2Level>,
        page_size: f32,
        page_budget: usize,
    ) -> Result<Self, String> {
        Self::new_with_lod_window(level, coarse, page_size, page_budget, None, None)
    }

    /// A local GI/support window decoupled from the geometry bounds. A 12 km
    /// terrain would otherwise force 100 m GI cells and lose the room; the
    /// window keeps the active field at room scale while the coarse base still
    /// covers the rest.
    pub fn new_with_lod_window(
        level: Q2Level,
        coarse: Option<Q2Level>,
        page_size: f32,
        page_budget: usize,
        window: Option<([f32; 3], [f32; 3])>,
        window_dims: Option<[usize; 3]>,
    ) -> Result<Self, String> {
        Self::new_with_lod_window_and_support(
            level,
            coarse,
            page_size,
            page_budget,
            window,
            window_dims,
            None,
        )
    }

    pub fn new_with_lod_window_and_support(
        level: Q2Level,
        coarse: Option<Q2Level>,
        page_size: f32,
        page_budget: usize,
        window: Option<([f32; 3], [f32; 3])>,
        window_dims: Option<[usize; 3]>,
        one_support: Option<&FieldSupport>,
    ) -> Result<Self, String> {
        if level.triangles.is_empty() {
            return Err("level has no observed triangles".into());
        }
        let extent = [
            level.bounds_max[0] - level.bounds_min[0],
            level.bounds_max[1] - level.bounds_min[1],
            level.bounds_max[2] - level.bounds_min[2],
        ];
        let max_extent = extent[0].max(extent[1]).max(extent[2]).max(1.0);
        let default_cell = (max_extent / 60.0).max(16.0);
        let (gi_min, gi_max, dims, cell_size) = if let Some((min, max)) = window {
            let extent = [
                (max[0] - min[0]).max(1.0),
                (max[1] - min[1]).max(1.0),
                (max[2] - min[2]).max(1.0),
            ];
            let dims = window_dims
                .unwrap_or([96, 48, 96])
                .map(|value| value.clamp(1, 128));
            let cell = extent[0] / dims[0] as f32;
            (min, max, dims, cell)
        } else {
            let gi_min = [
                level.bounds_min[0] - default_cell,
                level.bounds_min[1] - default_cell,
                level.bounds_min[2] - default_cell,
            ];
            let gi_max = [
                level.bounds_max[0] + default_cell,
                level.bounds_max[1] + default_cell,
                level.bounds_max[2] + default_cell,
            ];
            let dims = [
                (((gi_max[0] - gi_min[0]) / default_cell).ceil() as usize).clamp(1, 96),
                (((gi_max[1] - gi_min[1]) / default_cell).ceil() as usize).clamp(1, 96),
                (((gi_max[2] - gi_min[2]) / default_cell).ceil() as usize).clamp(1, 96),
            ];
            (gi_min, gi_max, dims, default_cell)
        };
        let one_support = one_support.map(|section| std::sync::Arc::new(section.clone()));
        let (support, support_counts) = if let Some(one) = &one_support {
            one.project_to(gi_min, gi_max, dims)
        } else {
            voxelize_support(&level, gi_min, gi_max, dims, cell_size)
        };
        let bvh = Bvh::build(&level.triangles);
        let (brick_table, brick_stats) = build_gi_brick_table(&support, dims);
        let material_count = level.materials.len();
        let mut texture_slots = vec![-1i32; material_count];
        let mut material_uv_scale = vec![[0.0f32; 2]; level.materials.len()];
        let mut texture_atlas = Vec::new();
        let mut texture_hash = 1469598103934665603u64;
        for (index, material) in level.materials.iter().enumerate() {
            let Some(texture) = level.textures.get(&material.texture) else {
                continue;
            };
            if texture.width == 0 || texture.height == 0 {
                continue;
            }
            // Every textured material gets a stable texture index. The atlas
            // only holds OBSERVED_ATLAS_TILES tiles; the renderer maps
            // material -> resident tile per frame, so a level may carry more
            // textures than the atlas can hold at once.
            texture_slots[index] = texture_atlas.len() as i32;
            material_uv_scale[index] = [1.0 / texture.width as f32, 1.0 / texture.height as f32];
            for byte in &texture.rgba {
                texture_hash ^= u64::from(*byte);
                texture_hash = texture_hash.wrapping_mul(1099511628211);
            }
            texture_atlas.push(resample_texture(
                &texture.rgba,
                texture.width,
                texture.height,
            ));
        }
        let mut scene = FieldScene::new(page_size, page_budget)?;
        scene.set_stream_latency(3);
        let page_extent = (page_size * 0.5).max(1.0);
        let mut triangle_pages = Vec::with_capacity(level.triangles.len());
        let mut base_triangles = Vec::new();
        let mut is_base = vec![false; level.triangles.len()];
        for (index, triangle) in level.triangles.iter().enumerate() {
            let centroid = [
                (triangle.p[0][0] + triangle.p[1][0] + triangle.p[2][0]) / 3.0,
                (triangle.p[0][1] + triangle.p[1][1] + triangle.p[2][1]) / 3.0,
                (triangle.p[0][2] + triangle.p[1][2] + triangle.p[2][2]) / 3.0,
            ];
            let mut extent = 0.0f32;
            for axis in 0..3 {
                let min = triangle
                    .p
                    .iter()
                    .map(|p| p[axis])
                    .fold(f32::INFINITY, f32::min);
                let max = triangle
                    .p
                    .iter()
                    .map(|p| p[axis])
                    .fold(f32::NEG_INFINITY, f32::max);
                extent = extent.max(max - min);
            }
            if extent >= page_extent {
                base_triangles.push(*triangle);
                is_base[index] = true;
                triangle_pages.push(BASE_PAGE_KEY);
            } else {
                triangle_pages.push(scene.key_at(centroid));
            }
        }
        let mut grouped: std::collections::BTreeMap<[i32; 3], Vec<usize>> =
            std::collections::BTreeMap::new();
        for (index, key) in triangle_pages.iter().enumerate() {
            if is_base[index] {
                continue;
            }
            grouped.entry(*key).or_default().push(index);
        }
        let mut page_keys = Vec::with_capacity(grouped.len());
        let mut page_roots = Vec::with_capacity(grouped.len());
        let mut page_tri_base = Vec::with_capacity(grouped.len());
        let mut page_obs = Vec::new();
        let mut page_vertex_indices = Vec::new();
        let mut page_obs_material = Vec::new();
        let mut page_obs_lightmap = Vec::new();
        let mut page_nodes = Vec::new();
        let mut page_geometry = Vec::with_capacity(grouped.len());
        let mut page_index = std::collections::BTreeMap::new();
        for (key, indices) in grouped {
            let mesh = append_page_mesh(
                &level,
                indices
                    .iter()
                    .map(|index| level.triangles[*index])
                    .collect(),
                &mut page_obs,
                &mut page_vertex_indices,
                &mut page_obs_material,
                &mut page_obs_lightmap,
                &mut page_nodes,
                &texture_slots,
                &material_uv_scale,
            );
            page_keys.push(key);
            page_roots.push(mesh.root);
            page_tri_base.push(mesh.tri_base);
            page_index.insert(key, page_geometry.len());
            page_geometry.push(PageGeometry {
                key,
                fine: mesh,
                coarse: None,
            });
        }
        scene.pages.set_occupied(page_keys.iter().copied());
        let base_geometry = if base_triangles.is_empty() {
            None
        } else {
            let mesh = append_page_mesh(
                &level,
                base_triangles,
                &mut page_obs,
                &mut page_vertex_indices,
                &mut page_obs_material,
                &mut page_obs_lightmap,
                &mut page_nodes,
                &texture_slots,
                &material_uv_scale,
            );
            Some(PageGeometry {
                key: BASE_PAGE_KEY,
                fine: mesh,
                coarse: None,
            })
        };
        if let Some(coarse_level) = &coarse {
            // Coarse pages keep the mean colour: their own texture table is
            // not mixed with the fine atlas.
            let coarse_slots = vec![-1i32; coarse_level.materials.len()];
            let coarse_uv = vec![[0.0f32; 2]; coarse_level.materials.len()];
            let mut coarse_grouped: std::collections::BTreeMap<[i32; 3], Vec<usize>> =
                std::collections::BTreeMap::new();
            for (index, triangle) in coarse_level.triangles.iter().enumerate() {
                let centroid = [
                    (triangle.p[0][0] + triangle.p[1][0] + triangle.p[2][0]) / 3.0,
                    (triangle.p[0][1] + triangle.p[1][1] + triangle.p[2][1]) / 3.0,
                    (triangle.p[0][2] + triangle.p[1][2] + triangle.p[2][2]) / 3.0,
                ];
                coarse_grouped
                    .entry(scene.key_at(centroid))
                    .or_default()
                    .push(index);
            }
            for (key, indices) in coarse_grouped {
                let mesh = append_page_mesh(
                    coarse_level,
                    indices
                        .iter()
                        .map(|index| coarse_level.triangles[*index])
                        .collect(),
                    &mut page_obs,
                    &mut page_vertex_indices,
                    &mut page_obs_material,
                    &mut page_obs_lightmap,
                    &mut page_nodes,
                    &coarse_slots,
                    &coarse_uv,
                );
                if let Some(index) = page_index.get(&key) {
                    page_geometry[*index].coarse = Some(mesh);
                }
            }
        }
        crate::room::smooth_observed_normals(&mut page_obs);
        let mut geometry_hash = 1469598103934665603u64;
        for triangle in &page_obs {
            for value in
                bytemuck::cast_slice::<ObservedTriangle, u8>(std::slice::from_ref(triangle))
            {
                geometry_hash ^= u64::from(*value);
                geometry_hash = geometry_hash.wrapping_mul(1099511628211);
            }
        }
        for node in &page_nodes {
            for value in bytemuck::cast_slice::<ObservedNode, u8>(std::slice::from_ref(node)) {
                geometry_hash ^= u64::from(*value);
                geometry_hash = geometry_hash.wrapping_mul(1099511628211);
            }
        }
        let mut lightmap_hash = 1469598103934665603u64;
        for page in &page_obs_lightmap {
            lightmap_hash ^= u64::from(*page);
            lightmap_hash = lightmap_hash.wrapping_mul(1099511628211);
        }
        let surfels = sample_surfels(&level, &triangle_pages, cell_size);
        let lightmap_pages = pack_lightmaps(&level);
        let caustics =
            RefractiveChart::from_level_all(&level, [0.38, 0.82, 0.24], [1.0, 0.88, 0.68]);
        let synthetic_materials: Vec<SyntheticMaterial> = level
            .materials
            .iter()
            .map(|material| SyntheticMaterial::from_section(&material.section()))
            .collect();
        let synthetic_slots: Vec<i32> = (0..synthetic_materials.len() as i32).collect();
        let mut adapter = Self {
            level,
            bvh,
            cell_size,
            gi_min,
            gi_max,
            gi_dims: dims,
            support,
            support_counts,
            one_support,
            surfels,
            lightmap_pages,
            caustics,
            scene,
            page_size,
            triangle_pages,
            page_keys,
            page_roots,
            page_tri_base,
            page_vertex_indices: std::sync::Arc::new(
                if page_vertex_indices
                    .iter()
                    .any(|ids| ids.contains(&u32::MAX))
                {
                    // A producer that did not publish ids leaves the table empty:
                    // consumers fall back to exact corner identity, loudly.
                    Vec::new()
                } else {
                    page_vertex_indices
                },
            ),
            page_obs: std::sync::Arc::new(page_obs),
            page_obs_material: std::sync::Arc::new(page_obs_material),
            emission_slots: vec![0.0; material_count],
            field_charts: Vec::new(),
            synthetic_materials: Vec::new(),
            synthetic_slots: vec![-1; material_count],
            transmissive_spheres: Vec::new(),
            page_nodes: std::sync::Arc::new(page_nodes),
            page_geometry,
            page_index,
            base_geometry,
            brick_table,
            brick_stats,
            lightmap_hash,
            geometry_hash,
            texture_slots,
            material_uv_scale,
            texture_atlas: std::sync::Arc::new(texture_atlas),
            texture_hash,
            cache: std::cell::RefCell::new(FrameCache::default()),
        };
        adapter.apply_synthetic_pages();
        Ok(adapter)
    }

    /// Advance the one page stream. Call three times with latency 3 before the
    /// first frame; thereafter every frame advances the same queue.
    pub fn update(&mut self, camera: [f32; 3], forward: [f32; 3], radius: f32) {
        self.scene.update_pages(camera, forward, radius);
    }

    pub fn flush(&mut self) {
        self.scene.flush_pending();
    }

    /// Project a synthetic `RoomScene` into one observed complex: the room
    /// shell, panels (all four pattern kinds), opaque spheres, and capsules.
    /// Transmissive spheres stay a material section of the same complex and
    /// are returned for the renderer's refractive projection.
    pub fn from_scene_sections(
        scene: &RoomScene,
        page_size: f32,
        page_budget: usize,
        gi_dims: [usize; 3],
    ) -> Result<Self, String> {
        Self::build_complex(scene, &[], page_size, page_budget, gi_dims, None)
    }

    /// The same complex with the generator's facet complex: boundary planes
    /// clipped to the room and triangulated into the one triangle store. The
    /// facets are the program's distinctions; the box panels stay the proxy.
    pub fn from_scene_sections_with_facets(
        scene: &RoomScene,
        facets: &[FacetPlane],
        page_size: f32,
        page_budget: usize,
        gi_dims: [usize; 3],
    ) -> Result<Self, String> {
        Self::build_complex(scene, facets, page_size, page_budget, gi_dims, None)
    }

    /// Project the scene into the one complex, optionally consuming the one
    /// `FieldSupport`. The coarse GI support is a projection of that record,
    /// not a second triangle voxelization.
    pub fn from_scene_sections_with_support(
        scene: &RoomScene,
        page_size: f32,
        page_budget: usize,
        gi_dims: [usize; 3],
        support: Option<&FieldSupport>,
    ) -> Result<Self, String> {
        Self::build_complex(scene, &[], page_size, page_budget, gi_dims, support)
    }

    fn build_complex(
        scene: &RoomScene,
        facets: &[FacetPlane],
        page_size: f32,
        page_budget: usize,
        gi_dims: [usize; 3],
        support: Option<&FieldSupport>,
    ) -> Result<Self, String> {
        let mut triangles = Vec::new();
        let mut materials = Vec::new();
        let mut emissions = Vec::new();
        let mut synthetic = Vec::new();
        let glass = Vec::new();
        // Shared sections share one material slot. A cage's dozens of bars are
        // one material relation, not dozens of copies; the shader table stays
        // bounded while the geometry gets finer.
        let mut added_sections: Vec<crate::material::MaterialSection> = Vec::new();
        // Observed panel samples: the footage's own pixels, one texture per
        // sampled panel. A sampled panel is its own material slot because its
        // appearance is a field sample, not the shared section relation.
        let mut sample_textures: std::collections::BTreeMap<String, crate::q2::WalTexture> =
            std::collections::BTreeMap::new();
        let mut add_material = |section: &crate::material::MaterialSection,
                                bound: Option<(f32, f32)>,
                                texture: Option<&str>| {
            if texture.is_none() {
                if let Some(index) = added_sections
                    .iter()
                    .position(|existing| existing == section)
                {
                    return index as u32;
                }
            }
            let index = materials.len() as u32;
            let probe_albedo = if std::env::var("RHEO_SECTION_RED").is_ok() {
                [0.80, 0.0, 0.0]
            } else {
                section.albedo
            };
            materials.push(LevelMaterial {
                texture: texture.unwrap_or("synthetic").into(),
                flags: 0,
                albedo: probe_albedo,
                // Pattern 5 is the water distinction: the shader applies the
                // water boundary normal. It is a pattern, not a type.
                watery: section.pattern == 5,
                sky: false,
            });
            emissions.push(section.emission);
            synthetic.push(SyntheticMaterial::from_section(section));
            // A new section takes the provenance bound of the panel that
            // introduced it. A shared section keeps the first, because a
            // section is one relation and one slot.
            if let Some((gain, reference)) = bound {
                if let Some(slot) = synthetic.get_mut(index as usize) {
                    slot.evidence_gain = gain;
                    slot.evidence_ref = reference;
                    if std::env::var("RHEO_BOUND_DEBUG").is_ok() {
                        eprintln!(
                            "bound: applied slot {} gain {:.3} ref {:.3}",
                            index, gain, reference
                        );
                    }
                }
            }
            added_sections.push(*section);
            index
        };
        // The section publishes its own corner ids: a primitive's tessellation
        // shares an id per generated vertex, and the primitive counter keeps
        // two coincident props from ever sharing one.
        let primitive = std::cell::Cell::new(0u32);
        let mut next_vertex = 0u32;
        let mut vertex_ids: std::collections::HashMap<([u32; 3], u32), u32> =
            std::collections::HashMap::new();
        let mut push_triangle =
            |p: [[f32; 3]; 3], uv: [[f32; 2]; 3], normal: [f32; 3], material: u32| {
                let mut ids = [0u32; 3];
                for (slot, point) in p.iter().enumerate() {
                    let bits = |value: f32| {
                        if value == 0.0 { 0 } else { value.to_bits() }
                    };
                    let key = (
                        [bits(point[0]), bits(point[1]), bits(point[2])],
                        primitive.get(),
                    );
                    let id = *vertex_ids.entry(key).or_insert_with(|| {
                        let id = next_vertex;
                        next_vertex += 1;
                        id
                    });
                    ids[slot] = id;
                }
                triangles.push(LevelTriangle {
                    vertices: Some(ids),
                    p,
                    uv,
                    normal,
                    material,
                    face: triangles.len() as u32,
                    lightmap: None,
                    page: 0,
                });
            };
        let mut quad =
            |corners: [[f32; 3]; 4], uvs: [[f32; 2]; 4], normal: [f32; 3], material: u32| {
                push_triangle(
                    [corners[0], corners[1], corners[2]],
                    [uvs[0], uvs[1], uvs[2]],
                    normal,
                    material,
                );
                push_triangle(
                    [corners[0], corners[2], corners[3]],
                    [uvs[0], uvs[2], uvs[3]],
                    normal,
                    material,
                );
            };

        // The room shell is one structural section, not a hidden shader
        // fallback. Inward normals match the field boundary.
        let room_min = scene.room_min;
        let room_max = scene.room_max;
        let size = [
            room_max[0] - room_min[0],
            room_max[1] - room_min[1],
            room_max[2] - room_min[2],
        ];
        if !scene.options.no_shell {
        for axis in 0..3 {
            if size[axis] < 1.0e-5 {
                continue;
            }
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for sign in [0, 1] {
                let plane = if sign == 0 {
                    room_min[axis]
                } else {
                    room_max[axis]
                };
                let mut normal = [0.0f32; 3];
                normal[axis] = if sign == 0 { 1.0 } else { -1.0 };
                // Checker on horizontal faces, brick on vertical faces; the
                // shader's kind 3/4 evaluate from world position.
                let kind = if axis == 1 { 4 } else { 3 };
                // PROBE: is the shell the colour the eye sees on the floor?
                let base = if std::env::var("RHEO_SHELL_RED").is_ok() {
                    [0.80, 0.0, 0.0]
                } else {
                    [0.30, 0.30, 0.30]
                };
                let material = add_material(
                    &crate::material::MaterialSection {
                        albedo: base,
                        accent: base,
                        pattern: kind,
                        ..Default::default()
                    },
                    None,
                    None,
                );
                // Cut open apertures out of the shell face. A portal is a
                // rectangle on this plane; openness 0 keeps the wall solid.
                let tolerance = 1.0e-3;
                let mut rects = vec![(room_min[u], room_max[u], room_min[v], room_max[v])];
                for portal in &scene.portals {
                    if portal.axis as usize != axis || portal.openness < 0.5 {
                        continue;
                    }
                    if (portal.min[axis] - plane).abs() > tolerance
                        && (portal.max[axis] - plane).abs() > tolerance
                    {
                        continue;
                    }
                    let hu0 = portal.min[u].max(room_min[u]);
                    let hu1 = portal.max[u].min(room_max[u]);
                    let hv0 = portal.min[v].max(room_min[v]);
                    let hv1 = portal.max[v].min(room_max[v]);
                    if hu1 <= hu0 || hv1 <= hv0 {
                        continue;
                    }
                    let mut next = Vec::new();
                    for (u0, u1, v0, v1) in rects {
                        primitive.set(primitive.get() + 1);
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
                    if u1 - u0 < 1.0e-4 || v1 - v0 < 1.0e-4 {
                        continue;
                    }
                    let mut corners = [[0.0f32; 3]; 4];
                    for (corner, (du, dv)) in
                        corners
                            .iter_mut()
                            .zip([(u0, v0), (u1, v0), (u1, v1), (u0, v1)])
                    {
                        corner[axis] = plane;
                        corner[u] = du;
                        corner[v] = dv;
                    }
                    quad(corners, [[0.0; 2]; 4], normal, material);
                }
            }
        }

        }
        primitive.set(primitive.get() + 1);
        // One bound for the scene, read off the panels that were observed. With
        // none, nothing is compressed: the rule has no evidence to calibrate.
        let observed = observed_contrast(scene);
        if std::env::var("RHEO_BOUND_DEBUG").is_ok() {
            eprintln!(
                "bound: observed class {:?}, {} panels ({} observed)",
                observed,
                scene.panels.len(),
                scene.panels.iter().filter(|p| p.material.evidence >= 0.5).count()
            );
        }
        for (panel_index, panel) in scene.panels.iter().enumerate() {
            // An inferred material may not be painted at a contrast its
            // evidence never licensed: compress its direct term about its own
            // mean until its contrast matches the observed class.
            let force = std::env::var("RHEO_BOUND_FORCE").is_ok();
            let bound = if panel.material.evidence < 0.5 || force {
                observed.map(|observed| {
                    let (mean, contrast) = panel_irradiance(scene, panel.min, panel.max);
                    let gain = if contrast > observed + 1.0e-4 {
                        ((observed - 1.0) / (contrast - 1.0)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    // Diagnostic: force the extreme so the wire can be seen.
                    if std::env::var("RHEO_BOUND_FORCE").is_ok() {
                        (0.0, 0.0)
                    } else {
                        (gain, mean)
                    }
                })
            } else {
                None
            };
            if std::env::var("RHEO_BOUND_DEBUG").is_ok() {
                let (mean, contrast) = panel_irradiance(scene, panel.min, panel.max);
                eprintln!(
                    "bound: panel ev {:.0} mean {:.3} contrast {:.2} gain {:?}",
                    panel.material.evidence, mean, contrast, bound.map(|b| b.0)
                );
            }
            let sample_key = panel.sample.as_ref().map(|sample| {
                let name = format!("panel-sample/{panel_index}");
                sample_textures.insert(
                    name.clone(),
                    crate::q2::WalTexture {
                        width: sample.width,
                        height: sample.height,
                        rgba: (*sample.rgba).clone(),
                    },
                );
                name
            });
            let material = add_material(&panel.material, bound, sample_key.as_deref());
            let min = panel.min;
            let max = panel.max;
            let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
            let thin = (0..3)
                .min_by(|a, b| size[*a].total_cmp(&size[*b]))
                .unwrap_or(2);
            let flat = size[thin] <= 0.25 * size.iter().copied().fold(0.0, f32::max).max(1.0e-4);
            // A two-sided flat panel is a sheet: one face plus the material's
            // back albedo, not two coincident faces that would both be front.
            let sheet = flat && panel.material.two_sided;
            for axis in 0..3 {
                // A flat panel has no extent on its thin axis, but that is the
                // axis whose two faces are the visible front and back. The
                // zero-extent axis is a section, not an empty box.
                if flat {
                    if axis != thin {
                        continue;
                    }
                } else if size[axis] < 1.0e-5 {
                    continue;
                }
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let signs: &[usize] = if sheet { &[1] } else { &[0, 1] };
                for &sign in signs {
                    let plane = if sign == 0 { min[axis] } else { max[axis] };
                    let mut corners = [[0.0f32; 3]; 4];
                    for (corner, (du, dv)) in
                        corners.iter_mut().zip([(0, 0), (1, 0), (1, 1), (0, 1)])
                    {
                        corner[axis] = plane;
                        corner[u] = min[u] + du as f32 * size[u];
                        corner[v] = min[v] + dv as f32 * size[v];
                    }
                    let mut normal = [0.0f32; 3];
                    normal[axis] = if sign == 0 { -1.0 } else { 1.0 };
                    // A sampled panel's uv is in texels: the adapter scales
                    // by 1/texture size. An inferred panel keeps panel-local
                    // 0..1, which the shader's form evaluation reads.
                    // The sample is the field as the footage framed it: image
                    // row 0 is the top of the view and the viewer stands on the
                    // panel's +normal side, so both uv axes run opposite the
                    // panel's in-plane axes. One rotation, no per-face branch.
                    let uv = match panel.sample.as_ref() {
                        Some(sample) => {
                            let (w, h) = (sample.width as f32, sample.height as f32);
                            [[w, h], [0.0, h], [0.0, 0.0], [w, 0.0]]
                        }
                        None => panel_uv(size, axis),
                    };
                    quad(corners, uv, normal, material);
                }
            }
        }

        for sphere in &scene.spheres {
            primitive.set(primitive.get() + 1);
            let transmissive = sphere.material.transmission > 0.0;
            if sphere.radius <= 0.0 {
                return Err("sphere radius must be positive".into());
            }
            let mut section = sphere.material;
            section.pattern = if transmissive { 5 } else { 2 };
            let material = add_material(&section, None, None);
            // Small lamps and candles do not need the large-prop tessellation.
            let (stacks, slices) = if transmissive {
                // Refraction reads this surface, not only its shading. A
                // coarse mesh plus a face normal makes the interior angular.
                (32usize, 64usize)
            } else if sphere.radius < 0.2 {
                (6usize, 8usize)
            } else {
                (8usize, 16usize)
            };
            let point = |stack: usize, slice: usize| {
                let theta = std::f32::consts::PI * stack as f32 / stacks as f32;
                let phi = std::f32::consts::TAU * slice as f32 / slices as f32;
                let mut p = [
                    sphere.center[0] + sphere.radius * theta.sin() * phi.cos(),
                    sphere.center[1] + sphere.radius * theta.cos(),
                    sphere.center[2] + sphere.radius * theta.sin() * phi.sin(),
                ];
                if let Some(surface) = &sphere.surface {
                    let wave = surface.amplitude
                        * (surface.frequency
                            * (p[0] * surface.axis[0]
                                + p[1] * surface.axis[1]
                                + p[2] * surface.axis[2])
                            + surface.phase)
                            .sin();
                    let offset = [
                        p[0] - sphere.center[0],
                        p[1] - sphere.center[1],
                        p[2] - sphere.center[2],
                    ];
                    let length =
                        (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2])
                            .sqrt()
                            .max(1.0e-6);
                    for axis in 0..3 {
                        p[axis] += offset[axis] / length * wave;
                    }
                }
                p
            };
            for stack in 0..stacks {
                for slice in 0..slices {
                    let p00 = point(stack, slice);
                    let p01 = point(stack, slice + 1);
                    let p10 = point(stack + 1, slice);
                    let p11 = point(stack + 1, slice + 1);
                    for tri in [[p00, p10, p01], [p10, p11, p01]] {
                        let centroid = [
                            (tri[0][0] + tri[1][0] + tri[2][0]) / 3.0 - sphere.center[0],
                            (tri[0][1] + tri[1][1] + tri[2][1]) / 3.0 - sphere.center[1],
                            (tri[0][2] + tri[1][2] + tri[2][2]) / 3.0 - sphere.center[2],
                        ];
                        let length = (centroid[0] * centroid[0]
                            + centroid[1] * centroid[1]
                            + centroid[2] * centroid[2])
                            .sqrt()
                            .max(1.0e-6);
                        let normal = [
                            centroid[0] / length,
                            centroid[1] / length,
                            centroid[2] / length,
                        ];
                        // The boundary is a sphere, not its triangulation: keep
                        // the radial normal so refraction and its caustic read
                        // the round surface. Shading smooths the corners.
                        push_triangle(tri, [[0.0; 2]; 3], normal, material);
                    }
                }
            }
        }

        for capsule in &scene.capsules {
            primitive.set(primitive.get() + 1);
            if capsule.radius <= 0.0 {
                return Err("capsule radius must be positive".into());
            }
            let material = add_material(&capsule.material, None, None);
            let axis = [
                capsule.b[0] - capsule.a[0],
                capsule.b[1] - capsule.a[1],
                capsule.b[2] - capsule.a[2],
            ];
            let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2])
                .sqrt()
                .max(1.0e-6);
            let axis = [axis[0] / length, axis[1] / length, axis[2] / length];
            let helper = if axis[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let mut u = [
                axis[1] * helper[2] - axis[2] * helper[1],
                axis[2] * helper[0] - axis[0] * helper[2],
                axis[0] * helper[1] - axis[1] * helper[0],
            ];
            let ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1.0e-6);
            u = [u[0] / ul, u[1] / ul, u[2] / ul];
            let v = [
                axis[1] * u[2] - axis[2] * u[1],
                axis[2] * u[0] - axis[0] * u[2],
                axis[0] * u[1] - axis[1] * u[0],
            ];
            let slices = 12usize;
            let ring = |center: [f32; 3], scale: f32, angle: f32| {
                let c = angle.cos();
                let s = angle.sin();
                [
                    center[0] + capsule.radius * scale * (u[0] * c + v[0] * s),
                    center[1] + capsule.radius * scale * (u[1] * c + v[1] * s),
                    center[2] + capsule.radius * scale * (u[2] * c + v[2] * s),
                ]
            };
            let cap_a = [
                capsule.a[0] - axis[0] * capsule.radius,
                capsule.a[1] - axis[1] * capsule.radius,
                capsule.a[2] - axis[2] * capsule.radius,
            ];
            let cap_b = [
                capsule.b[0] + axis[0] * capsule.radius,
                capsule.b[1] + axis[1] * capsule.radius,
                capsule.b[2] + axis[2] * capsule.radius,
            ];
            for slice in 0..slices {
                let a0 = std::f32::consts::TAU * slice as f32 / slices as f32;
                let a1 = std::f32::consts::TAU * (slice + 1) as f32 / slices as f32;
                let a_start = ring(capsule.a, 1.0, a0);
                let a_end = ring(capsule.a, 1.0, a1);
                let b_start = ring(capsule.b, 1.0, a0);
                let b_end = ring(capsule.b, 1.0, a1);
                let normal = [
                    (a_start[0] + a_end[0] - capsule.a[0] * 2.0) / 2.0,
                    (a_start[1] + a_end[1] - capsule.a[1] * 2.0) / 2.0,
                    (a_start[2] + a_end[2] - capsule.a[2] * 2.0) / 2.0,
                ];
                let nl = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
                    .sqrt()
                    .max(1.0e-6);
                let normal = [normal[0] / nl, normal[1] / nl, normal[2] / nl];
                push_triangle([a_start, b_start, a_end], [[0.0; 2]; 3], normal, material);
                push_triangle([a_end, b_start, b_end], [[0.0; 2]; 3], normal, material);
                push_triangle(
                    [cap_a, a_end, a_start],
                    [[0.0; 2]; 3],
                    [-axis[0], -axis[1], -axis[2]],
                    material,
                );
                push_triangle([cap_b, b_start, b_end], [[0.0; 2]; 3], axis, material);
            }
        }

        // The facet complex: the generator's boundary planes, clipped to the
        // room and triangulated. One material, inward normals; the box panels
        // remain the proxy where they coincide.
        if !facets.is_empty() {
            let section = crate::material::MaterialSection {
                albedo: [0.30, 0.27, 0.25],
                accent: [0.30, 0.27, 0.25],
                pattern: 3,
                ..Default::default()
            };
            let facet_material = add_material(&section, None, None);
            let centre = [
                0.5 * (scene.room_min[0] + scene.room_max[0]),
                0.5 * (scene.room_min[1] + scene.room_max[1]),
                0.5 * (scene.room_min[2] + scene.room_max[2]),
            ];
            for (a, b, c) in facet_triangles(facets, scene.room_min, scene.room_max) {
                let edge1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let edge2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let mut normal = [
                    edge1[1] * edge2[2] - edge1[2] * edge2[1],
                    edge1[2] * edge2[0] - edge1[0] * edge2[2],
                    edge1[0] * edge2[1] - edge1[1] * edge2[0],
                ];
                let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
                    .sqrt()
                    .max(1e-9);
                for value in &mut normal {
                    *value /= length;
                }
                let toward = [centre[0] - a[0], centre[1] - a[1], centre[2] - a[2]];
                if normal[0] * toward[0] + normal[1] * toward[1] + normal[2] * toward[2] < 0.0 {
                    for value in &mut normal {
                        *value = -*value;
                    }
                }
                push_triangle(
                    [a, b, c],
                    [[0.0; 2]; 3],
                    normal,
                    facet_material,
                );
            }
        }
        if triangles.is_empty() {
            return Err("scene has no synthetic sections".into());
        }
        let level = Q2Level {
            name: "synthetic-sections".into(),
            triangles,
            materials,
            bounds_min: scene.room_min,
            bounds_max: scene.room_max,
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: sample_textures,
        };
        let mut complex = Self::new_with_lod_window_and_support(
            level,
            None,
            page_size,
            page_budget,
            Some((scene.room_min, scene.room_max)),
            Some(gi_dims),
            support,
        )?;
        complex.apply_synthetic(synthetic);
        complex.apply_emissions(emissions);
        complex.transmissive_spheres = glass;
        // The authored chart set is the one source. Resolve its records into
        // the complex's material namespace; the authored table is not copied
        // into a second, divergent authority.
        complex.set_field_charts(scene.field_charts.clone());
        Ok(complex)
    }

    /// The refractive material section of this complex. It remains one
    /// section of the same complex; the renderer projects it into its glass
    /// query rather than authoring a second scene.
    pub fn transmissive_spheres(&self) -> &[crate::room::Sphere] {
        &self.transmissive_spheres
    }

    /// Append one dynamic section's material to the one table and return its
    /// index. Static page triangles keep their slots; the dynamic section
    /// carries the returned index in its own triangle encoding.
    pub fn push_synthetic_material(&mut self, material: SyntheticMaterial) -> usize {
        let index = self.synthetic_materials.len();
        self.synthetic_materials.push(material);
        self.synthetic_slots.push(index as i32);
        index
    }

    /// The authored chart table is the one source. A chart's GI albedo is a
    /// color relation on the chart, not a second material record to register.
    pub fn set_field_charts(&mut self, charts: Vec<crate::room::FieldChart>) {
        self.field_charts = charts;
    }

    /// Attach the procedural material table and the per-material slots. The
    /// page triangles already carry the authored UVs; only the material index
    /// changes from texture slot (-1) to the synthetic encoding.
    fn apply_synthetic(&mut self, materials: Vec<SyntheticMaterial>) {
        self.synthetic_materials = materials;
        // Synthetic slots are material-index aligned.
        self.synthetic_slots = (0..self.synthetic_materials.len() as i32).collect();
        let per_triangle = self.page_obs_material.clone();
        let triangles = std::sync::Arc::make_mut(&mut self.page_obs);
        for (index, triangle) in triangles.iter_mut().enumerate() {
            let material = per_triangle.get(index).copied().unwrap_or(u32::MAX) as usize;
            if let Some(slot) = self.synthetic_slots.get(material) {
                // Appearance is a field sample or a fitted form. A material
                // with a resident observed sample keeps its texture encoding;
                // only an unsampled material is re-encoded as a synthetic form.
                let textured = self
                    .texture_slots
                    .get(material)
                    .is_some_and(|texture| *texture >= 0);
                if *slot >= 0 && !textured {
                    triangle.normal[3] = -(*slot as f32 + 2.0);
                    if self.synthetic_materials[*slot as usize].transmission > 0.0 {
                        triangle.p2[3] = -2.0;
                    }
                }
            }
        }
    }

    fn apply_emissions(&mut self, emissions: Vec<f32>) {
        self.emission_slots = emissions.clone();
        let materials = self.page_obs_material.clone();
        let triangles = std::sync::Arc::make_mut(&mut self.page_obs);
        for (index, triangle) in triangles.iter_mut().enumerate() {
            let material = materials.get(index).copied().unwrap_or(u32::MAX) as usize;
            triangle.albedo[3] = emissions.get(material).copied().unwrap_or(0.0);
        }
    }

    /// Rebase the observed complex and its page keys in one event. Geometry is
    /// unchanged; page keys shift by the integer page delta.
    pub fn rebase_pages(&mut self, delta_pages: [i32; 3]) {
        self.scene.rebase_pages(delta_pages);
        let shift = [-delta_pages[0], -delta_pages[1], -delta_pages[2]];
        for key in &mut self.triangle_pages {
            if *key == BASE_PAGE_KEY {
                continue;
            }
            for axis in 0..3 {
                key[axis] += shift[axis];
            }
        }
        for key in &mut self.page_keys {
            for axis in 0..3 {
                key[axis] += shift[axis];
            }
        }
        // The page lookup and each PageGeometry key must move with the frame,
        // or selection returns no roots after a rebase.
        for page in &mut self.page_geometry {
            for axis in 0..3 {
                page.key[axis] += shift[axis];
            }
        }
        self.page_index = self
            .page_geometry
            .iter()
            .enumerate()
            .map(|(index, page)| (page.key, index))
            .collect();
    }

    /// Project the current page selection into the renderer's one active set.
    /// Project the frame's dynamic capsules through the one activity decision.
    /// A frozen section stays at its last pose and is not selected for update.
    pub fn set_dynamic(&mut self, frame: &mut LevelFrame, capsules: &[crate::room::Capsule]) {
        let section = self.scene.update_dynamic(capsules);
        frame.field.active.dynamic = self.scene.dynamic_active();
        frame.field.dynamic = Some(section);
    }

    pub fn prepare(&self, camera: [f32; 3]) -> LevelFrame {
        self.prepare_at(camera, None)
    }

    /// Unfold one frame stamped by the one clock. `moment` is `None` where the
    /// caller has no clock; the record then labels the cadence absent rather
    /// than inventing a step.
    pub fn prepare_at(&self, camera: [f32; 3], moment: Option<FrameMoment>) -> LevelFrame {
        let mut field = self.scene.prepare_observed_frozen(
            self.support.clone(),
            self.support_counts,
            self.gi_dims,
            self.gi_min,
            self.gi_max,
            crate::room::field_chart_order(&self.field_charts),
            self.brick_table.clone(),
            self.brick_stats,
            camera,
            moment,
        );
        // The structural record is the source; the frame below is its unfolding.
        let record = field.enfold();
        field.support_section = self.one_support.clone();
        field.set_materials(self.synthetic_materials.clone());
        field.active.shadow = true;
        field.shadow = Some(crate::field_scene::ShadowField {
            dims: [32, 16, 32],
            provenance: crate::field_scene::ShadowProvenance::Inferred,
        });
        // The page set, active triangle list, and lightmap set are frozen
        // between residency changes. Only a changed page set rescans geometry.
        let pages: Vec<[i32; 3]> = field
            .page_snapshot
            .pages
            .iter()
            .map(|(key, _, _)| *key)
            .collect();
        let (active_triangles, resident_lightmap_pages, resident_bytes) = {
            let mut cache = self.cache.borrow_mut();
            if cache.pages != pages {
                let resident: BTreeSet<[i32; 3]> = field
                    .page_snapshot
                    .pages
                    .iter()
                    .filter(|(_, state, _)| *state != crate::room::PageState::Unknown)
                    .map(|(key, _, _)| *key)
                    .collect();
                let near: BTreeSet<[i32; 3]> = field
                    .page_snapshot
                    .pages
                    .iter()
                    .filter(|(_, state, lod)| {
                        *state != crate::room::PageState::Unknown && *lod == PageLod::Near
                    })
                    .map(|(key, _, _)| *key)
                    .collect();
                let mut active = Vec::new();
                let mut lightmaps = BTreeSet::new();
                for (index, triangle) in self.level.triangles.iter().enumerate() {
                    let page = self.triangle_pages[index];
                    if page == BASE_PAGE_KEY || resident.contains(&page) || near.contains(&page) {
                        active.push(index as u32);
                        if let Some(block) = triangle.lightmap {
                            lightmaps.insert(block.page);
                        }
                    }
                }
                let mut resident_lightmaps: Vec<u32> = lightmaps.into_iter().collect();
                if resident_lightmaps.is_empty() {
                    resident_lightmaps.push(0);
                }
                let bytes = active.len() * std::mem::size_of::<LevelTriangle>()
                    + resident_lightmaps.len() * LIGHTMAP_PAGE * LIGHTMAP_PAGE * 4;
                cache.pages = pages;
                cache.active_triangles = active;
                cache.resident_lightmaps = resident_lightmaps;
                cache.resident_bytes = bytes;
            }
            (
                cache.active_triangles.clone(),
                cache.resident_lightmaps.clone(),
                cache.resident_bytes,
            )
        };
        let _ = camera;
        // `record` is the structural source captured before observation
        // sections attach; sections extend the frame's active set afterwards.
        LevelFrame {
            field,
            record,
            active_triangles,
            resident_lightmap_pages,
            resident_bytes,
        }
    }

    /// The lightmap sample for a triangle at its first vertex. The streamed
    /// texture path uses per-vertex coordinates; the CPU reference uses this
    /// DC value to keep the gate independent of the sampler.
    pub fn triangle_lightmap(&self, triangle: &LevelTriangle) -> [f32; 3] {
        let Some(block) = triangle.lightmap else {
            return [0.25; 3];
        };
        let sample = block.base[1] as usize * LIGHTMAP_PAGE + block.base[0] as usize;
        let offset = block.page as usize * LIGHTMAP_BYTES + sample * 3;
        let Some(slice) = self.level.lighting.get(offset..offset + 3) else {
            return [0.25; 3];
        };
        [
            slice[0] as f32 / 255.0,
            slice[1] as f32 / 255.0,
            slice[2] as f32 / 255.0,
        ]
    }

    /// Per-vertex lightmap UV inside the 128×128 page. The shader adds no
    /// room-id or BSP branch; it samples the page the triangle names.
    pub fn lightmap_uv(&self, triangle: &LevelTriangle, vertex: usize) -> [f32; 2] {
        let Some(block) = triangle.lightmap else {
            return [0.5, 0.5];
        };
        let u = triangle.uv[vertex][0] / 16.0 - block.min_uv[0] + block.base[0] as f32;
        let v = triangle.uv[vertex][1] / 16.0 - block.min_uv[1] + block.base[1] as f32;
        [
            (u / LIGHTMAP_PAGE as f32).clamp(0.0, 1.0),
            (v / LIGHTMAP_PAGE as f32).clamp(0.0, 1.0),
        ]
    }

    /// Page-BVH projection: all page triangles/nodes are static; only the
    /// active page roots and streamed lightmap pages change per frame.
    pub fn observed_geometry_pages(&self, frame: &LevelFrame) -> ObservedGeometry {
        let active: BTreeSet<[i32; 3]> = if frame.active_triangles.is_empty() {
            self.page_keys.iter().copied().collect()
        } else {
            frame.field.active.pages.iter().copied().collect()
        };
        let lod_by_key: std::collections::BTreeMap<[i32; 3], PageLod> = frame
            .field
            .page_snapshot
            .pages
            .iter()
            .map(|(key, _, lod)| (*key, *lod))
            .collect();
        let state_by_key: std::collections::BTreeMap<[i32; 3], crate::room::PageState> = frame
            .field
            .page_snapshot
            .pages
            .iter()
            .map(|(key, state, _)| (*key, *state))
            .collect();
        let mut coarse_selected = 0usize;
        let mut page_roots = Vec::new();
        let mut page_tri_base = Vec::new();
        let mut page_tri_count = Vec::new();
        let mut page_resident = Vec::new();
        if let Some(base) = &self.base_geometry {
            page_roots.push(base.fine.root);
            page_tri_base.push(base.fine.tri_base);
            page_tri_count.push(base.fine.triangle_count);
            page_resident.push(true);
        }
        for key in active.iter() {
            let Some(index) = self.page_index.get(key) else {
                continue;
            };
            let page = &self.page_geometry[*index];
            let coarse = lod_by_key.get(key) == Some(&PageLod::Far);
            if coarse {
                coarse_selected += 1;
            }
            let mesh = if coarse {
                page.coarse.unwrap_or(page.fine)
            } else {
                page.fine
            };
            page_roots.push(mesh.root);
            page_tri_base.push(mesh.tri_base);
            page_tri_count.push(mesh.triangle_count);
            page_resident.push(
                state_by_key
                    .get(key)
                    .is_none_or(|state| *state == crate::room::PageState::Resident),
            );
        }
        if std::env::var("LOD_DEBUG").is_ok() {
            eprintln!(
                "LOD selected {} coarse of {} pages",
                coarse_selected,
                self.page_keys.len()
            );
            for key in active.iter() {
                let has_coarse = self
                    .page_index
                    .get(key)
                    .map(|index| self.page_geometry[*index].coarse.is_some())
                    .unwrap_or(false);
                if has_coarse {
                    eprintln!(
                        "  active coarse key {:?} lod {:?}",
                        key,
                        lod_by_key.get(key)
                    );
                }
            }
        }
        let mut generation = 1469598103934665603u64;
        for root in &page_roots {
            generation ^= u64::from(*root);
            generation = generation.wrapping_mul(1099511628211);
        }
        generation ^= self.lightmap_hash;
        generation = generation.wrapping_mul(1099511628211);
        // Page-path lightmaps are indexed by page id, so a triangle's page
        // number is stable and no per-frame remap is needed.
        let lightmaps = std::sync::Arc::new(
            self.lightmap_pages
                .iter()
                .take(MAX_OBSERVED_LIGHTMAPS)
                .map(|page| page.rgba.clone())
                .collect(),
        );
        ObservedGeometry {
            triangles: self.page_obs.clone(),
            vertex_indices: self.page_vertex_indices.clone(),
            nodes: self.page_nodes.clone(),
            lightmaps,
            caustic: std::sync::Arc::new(self.caustics.clone()),
            page_roots,
            page_tri_base,
            page_tri_count,
            page_resident,
            base_page: self.base_geometry.is_some(),
            generation,
            geometry_generation: self.geometry_hash,
            textures: self.texture_atlas.clone(),
            texture_hash: self.texture_hash,
            material_textures: std::sync::Arc::new(self.texture_slots.clone()),
            synthetic: std::sync::Arc::new(self.synthetic_materials.clone()),
        }
    }

    fn apply_synthetic_pages(&mut self) {
        let per_triangle = self.page_obs_material.clone();
        let triangles = std::sync::Arc::make_mut(&mut self.page_obs);
        for (index, triangle) in triangles.iter_mut().enumerate() {
            let material = per_triangle.get(index).copied().unwrap_or(u32::MAX) as usize;
            let Some(slot) = self.synthetic_slots.get(material).copied() else {
                continue;
            };
            let textured = self
                .texture_slots
                .get(material)
                .is_some_and(|texture| *texture >= 0);
            if slot >= 0 && !textured {
                triangle.normal[3] = -(slot as f32 + 2.0);
                if self.synthetic_materials[slot as usize].transmission > 0.0 {
                    triangle.p2[3] = -2.0;
                }
            }
        }
    }

    /// Build the GPU-visible observed geometry. Lightmaps are streamed: a
    /// triangle whose lightmap page is not resident names page `-1`, and the
    /// shader falls back to the material colour plus dynamic field light.
    pub fn observed_geometry(&self, frame: &LevelFrame) -> ObservedGeometry {
        self.observed_from(&self.level.triangles, &self.bvh, frame)
    }

    /// Geometry-streamed projection for chunked terrain. Only triangles whose
    /// world page is resident are uploaded; the BVH is rebuilt over that active
    /// set, so memory tracks the page selection rather than the whole level.
    pub fn observed_geometry_active(&self, frame: &LevelFrame) -> ObservedGeometry {
        let mut active = Vec::new();
        for &index in &frame.active_triangles {
            if let Some(triangle) = self.level.triangles.get(index as usize) {
                active.push(*triangle);
            }
        }
        if active.is_empty() {
            return self.observed_geometry(frame);
        }
        active.truncate(MAX_OBSERVED_TRIS);
        let bvh = Bvh::build(&active);
        self.observed_from(&active, &bvh, frame)
    }

    fn observed_from(
        &self,
        source: &[LevelTriangle],
        bvh: &Bvh,
        frame: &LevelFrame,
    ) -> ObservedGeometry {
        let resident: BTreeSet<u32> = frame.resident_lightmap_pages.iter().copied().collect();
        let page_slot: std::collections::BTreeMap<u32, u32> = frame
            .resident_lightmap_pages
            .iter()
            .enumerate()
            .map(|(slot, page)| (*page, slot as u32))
            .collect();
        let mut triangles = Vec::with_capacity(source.len().min(MAX_OBSERVED_TRIS));
        // Store triangles in BVH leaf order so a leaf range indexes the GPU
        // triangle buffer directly. The BVH's `first` is an index into this
        // same order, not into the source order.
        for &source_index in bvh.order.iter().take(MAX_OBSERVED_TRIS) {
            let triangle = &source[source_index as usize];
            let material = &self.level.materials[triangle.material as usize];
            let page_resident = triangle
                .lightmap
                .map(|block| resident.contains(&block.page))
                .unwrap_or(false);
            let page = if page_resident {
                page_slot
                    .get(&triangle.lightmap.unwrap().page)
                    .copied()
                    .unwrap_or(0) as f32
            } else {
                -1.0
            };
            let lm_uv = [
                self.lightmap_uv(triangle, 0),
                self.lightmap_uv(triangle, 1),
                self.lightmap_uv(triangle, 2),
            ];
            let material_index = triangle.material as usize;
            let slot = self
                .texture_slots
                .get(material_index)
                .copied()
                .unwrap_or(-1);
            let scale = self
                .material_uv_scale
                .get(material_index)
                .copied()
                .unwrap_or([0.0, 0.0]);
            let tex_uv = |vertex: usize| {
                if slot < 0 {
                    triangle.uv[vertex]
                } else {
                    [
                        triangle.uv[vertex][0] * scale[0],
                        triangle.uv[vertex][1] * scale[1],
                    ]
                }
            };
            triangles.push(ObservedTriangle {
                p0: [
                    triangle.p[0][0],
                    triangle.p[0][1],
                    triangle.p[0][2],
                    if material.watery { 1.0 } else { 0.0 },
                ],
                p1: [
                    triangle.p[1][0],
                    triangle.p[1][1],
                    triangle.p[1][2],
                    if material.sky { 1.0 } else { 0.0 },
                ],
                p2: [
                    triangle.p[2][0],
                    triangle.p[2][1],
                    triangle.p[2][2],
                    if self
                        .synthetic_slots
                        .get(material_index)
                        .is_some_and(|slot| {
                            *slot >= 0 && self.synthetic_materials[*slot as usize].kind == 5
                        })
                    {
                        -2.0
                    } else {
                        page
                    },
                ],
                normal: [
                    triangle.normal[0],
                    triangle.normal[1],
                    triangle.normal[2],
                    // Appearance is a field sample or a fitted form. A material
                    // with a resident sample names its texture (positive
                    // material index); only an unsampled material falls through
                    // to the synthetic form record.
                    if slot >= 0 {
                        material_index as f32
                    } else if let Some(synthetic) = self.synthetic_slots.get(material_index) {
                        if *synthetic >= 0 {
                            -(*synthetic as f32 + 2.0)
                        } else {
                            material_index as f32
                        }
                    } else {
                        material_index as f32
                    },
                ],
                albedo: [
                    material.albedo[0],
                    material.albedo[1],
                    material.albedo[2],
                    self.emission_slots
                        .get(material_index)
                        .copied()
                        .unwrap_or(0.0),
                ],
                uv0: [lm_uv[0][0], lm_uv[0][1], tex_uv(0)[0], tex_uv(0)[1]],
                uv1: [lm_uv[1][0], lm_uv[1][1], tex_uv(1)[0], tex_uv(1)[1]],
                uv2: [lm_uv[2][0], lm_uv[2][1], tex_uv(2)[0], tex_uv(2)[1]],
                corner_normals: [[0.0; 4]; 3],
            });
        }
        crate::room::smooth_observed_normals(&mut triangles);
        let mut nodes = Vec::with_capacity(bvh.nodes.len().min(MAX_OBSERVED_NODES));
        for node in bvh.nodes.iter().take(MAX_OBSERVED_NODES) {
            nodes.push(ObservedNode {
                min: [node.min[0], node.min[1], node.min[2], 0.0],
                max: [node.max[0], node.max[1], node.max[2], 0.0],
                first: node.first,
                right: node.right,
                count: node.count,
                pad: 0,
            });
        }
        let lightmaps = frame
            .resident_lightmap_pages
            .iter()
            .take(MAX_OBSERVED_LIGHTMAPS)
            .filter_map(|page| self.lightmap_pages.get(*page as usize))
            .map(|page| page.rgba.clone())
            .collect();
        ObservedGeometry {
            triangles: std::sync::Arc::new(triangles),
            vertex_indices: std::sync::Arc::new(Vec::new()),
            nodes: std::sync::Arc::new(nodes),
            lightmaps: std::sync::Arc::new(lightmaps),
            caustic: std::sync::Arc::new(self.caustics.clone()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 0,
            textures: self.texture_atlas.clone(),
            texture_hash: self.texture_hash,
            material_textures: std::sync::Arc::new(self.texture_slots.clone()),
            synthetic: std::sync::Arc::new(self.synthetic_materials.clone()),
        }
    }

    /// One pre-upload check that geometry and support agree. A triangle
    /// centroid must land in a wall/aperture cell (or an adjacent cell, for a
    /// face that straddles a cell boundary). This names the first broken
    /// relation instead of silently rendering a floating surface.
    pub fn validate(&self) -> Result<(), String> {
        if self.bvh.triangle_count() != self.level.triangles.len() {
            return Err("BVH triangle count disagrees with observed geometry".into());
        }
        for (index, triangle) in self.level.triangles.iter().enumerate() {
            let centroid = [
                (triangle.p[0][0] + triangle.p[1][0] + triangle.p[2][0]) / 3.0,
                (triangle.p[0][1] + triangle.p[1][1] + triangle.p[2][1]) / 3.0,
                (triangle.p[0][2] + triangle.p[1][2] + triangle.p[2][2]) / 3.0,
            ];
            if self.support_at(centroid) == 0 && !self.neighbor_support(centroid) {
                return Err(format!(
                    "observed triangle {index} has no support relation at {centroid:?}"
                ));
            }
        }
        Ok(())
    }

    pub fn support_at(&self, p: [f32; 3]) -> u8 {
        let dims = self.gi_dims;
        let mut cell = [0usize; 3];
        for axis in 0..3 {
            let extent = (self.gi_max[axis] - self.gi_min[axis]).max(1.0e-6);
            let value = ((p[axis] - self.gi_min[axis]) / extent * dims[axis] as f32).floor();
            if !(0.0..dims[axis] as f32).contains(&value) {
                return 0;
            }
            cell[axis] = value as usize;
        }
        self.support[(cell[2] * dims[1] + cell[1]) * dims[0] + cell[0]]
    }

    fn neighbor_support(&self, p: [f32; 3]) -> bool {
        let dims = self.gi_dims;
        let mut cell = [0usize; 3];
        for axis in 0..3 {
            let extent = (self.gi_max[axis] - self.gi_min[axis]).max(1.0e-6);
            let value = ((p[axis] - self.gi_min[axis]) / extent * dims[axis] as f32).floor();
            if !(-1.0..dims[axis] as f32).contains(&value) {
                return false;
            }
            cell[axis] = value.max(0.0) as usize;
        }
        for dz in -1i32..=1 {
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let x = cell[0] as i32 + dx;
                    let y = cell[1] as i32 + dy;
                    let z = cell[2] as i32 + dz;
                    if x < 0
                        || y < 0
                        || z < 0
                        || x >= dims[0] as i32
                        || y >= dims[1] as i32
                        || z >= dims[2] as i32
                    {
                        continue;
                    }
                    if self.support[(z as usize * dims[1] + y as usize) * dims[0] + x as usize] == 0
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn geometry(&self) -> &[LevelTriangle] {
        &self.level.triangles
    }

    pub fn support_bytes(&self) -> &[u8] {
        &self.support
    }

    /// Validate every fine/coarse page mesh: bases and leaf ranges must stay
    /// inside their page; selection may not mix page bases.
    pub fn validate_page_geometry(&self) -> Result<(), String> {
        for page in self.page_geometry.iter().chain(self.base_geometry.iter()) {
            validate_page_mesh(page.fine, &self.page_nodes, &self.page_obs, page.key)?;
            if let Some(coarse) = page.coarse {
                validate_page_mesh(coarse, &self.page_nodes, &self.page_obs, page.key)?;
            }
        }
        Ok(())
    }

    /// CPU mirror of the selected-page traversal. Returns `(page_slot,
    /// triangle_index, t)` for the nearest hit.
    pub fn observed_hit_cpu(
        &self,
        observed: &ObservedGeometry,
        origin: [f32; 3],
        dir: [f32; 3],
        tmax: f32,
    ) -> Option<(u32, u32, f32)> {
        let mut best = tmax;
        let mut result = None;
        let inv = [
            1.0 / (dir[0] + 1.0e-9),
            1.0 / (dir[1] + 1.0e-9),
            1.0 / (dir[2] + 1.0e-9),
        ];
        for (slot, root) in observed.page_roots.iter().enumerate() {
            let mut stack = vec![*root];
            while let Some(node_index) = stack.pop() {
                let node = observed.nodes[node_index as usize];
                let mut near = 0.0f32;
                let mut far = best;
                let mut inside = true;
                for axis in 0..3 {
                    let mut t0 = (node.min[axis] - origin[axis]) * inv[axis];
                    let mut t1 = (node.max[axis] - origin[axis]) * inv[axis];
                    if t0 > t1 {
                        std::mem::swap(&mut t0, &mut t1);
                    }
                    near = near.max(t0);
                    far = far.min(t1);
                    if near > far {
                        inside = false;
                        break;
                    }
                }
                if !inside {
                    continue;
                }
                if node.count > 0 {
                    let base = observed.page_tri_base[slot];
                    for offset in 0..node.count {
                        let index = base + node.first + offset;
                        if let Some(t) = observed_triangle_t(
                            &observed.triangles[index as usize],
                            origin,
                            dir,
                            best,
                        ) {
                            best = t;
                            result = Some((slot as u32, index, t));
                        }
                    }
                } else {
                    stack.push(node.first);
                    stack.push(node.right);
                }
            }
        }
        result
    }

    /// CPU mirror of the page-root traversal, for gate diagnostics only.
    pub fn page_hit_cpu(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        tmax: f32,
    ) -> Option<(u32, u32, f32)> {
        let mut best = tmax;
        let mut result = None;
        let inv = [
            1.0 / (dir[0] + 1.0e-9),
            1.0 / (dir[1] + 1.0e-9),
            1.0 / (dir[2] + 1.0e-9),
        ];
        for (page, &root) in self.page_roots.iter().enumerate() {
            let mut stack = vec![root];
            while let Some(node_index) = stack.pop() {
                let node = self.page_nodes[node_index as usize];
                let mut near = 0.0f32;
                let mut far = best;
                let mut inside = true;
                for axis in 0..3 {
                    let mut t0 = (node.min[axis] - origin[axis]) * inv[axis];
                    let mut t1 = (node.max[axis] - origin[axis]) * inv[axis];
                    if t0 > t1 {
                        std::mem::swap(&mut t0, &mut t1);
                    }
                    near = near.max(t0);
                    far = far.min(t1);
                    if near > far {
                        inside = false;
                        break;
                    }
                }
                if !inside {
                    continue;
                }
                if node.count > 0 {
                    let base = self.page_tri_base[page];
                    for offset in 0..node.count {
                        let index = base + node.first + offset;
                        if index as usize >= self.page_obs.len() {
                            break;
                        }
                        if let Some(t) =
                            observed_triangle_t(&self.page_obs[index as usize], origin, dir, best)
                        {
                            best = t;
                            result = Some((page as u32, index, t));
                        }
                    }
                } else {
                    stack.push(node.first);
                    stack.push(node.right);
                }
            }
        }
        result
    }

    pub fn water_triangle_count(&self) -> usize {
        self.level
            .triangles
            .iter()
            .filter(|triangle| self.level.materials[triangle.material as usize].watery)
            .count()
    }

    /// A water surface height near a point, used by the T3.33 caustic chart.
    pub fn water_height(&self, x: f32, z: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for triangle in &self.level.triangles {
            let material = &self.level.materials[triangle.material as usize];
            if !material.watery {
                continue;
            }
            let (a, b, c) = (triangle.p[0], triangle.p[1], triangle.p[2]);
            let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
            if area.abs() < 1.0e-6 {
                continue;
            }
            let w0 = ((b[0] - x) * (c[2] - z) - (c[0] - x) * (b[2] - z)) / area;
            let w1 = ((c[0] - x) * (a[2] - z) - (a[0] - x) * (c[2] - z)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                best = Some(w0 * a[1] + w1 * b[1] + w2 * c[1]);
            }
        }
        best
    }
}

fn voxelize_support(
    level: &Q2Level,
    min: [f32; 3],
    max: [f32; 3],
    dims: [usize; 3],
    cell: f32,
) -> (Vec<u8>, [usize; 3]) {
    let mut bytes = vec![1u8; dims[0] * dims[1] * dims[2]];
    let cell_size = [
        (max[0] - min[0]) / dims[0] as f32,
        (max[1] - min[1]) / dims[1] as f32,
        (max[2] - min[2]) / dims[2] as f32,
    ];
    let radius = cell * 0.55;
    for triangle in &level.triangles {
        let mut tri_min = [f32::INFINITY; 3];
        let mut tri_max = [f32::NEG_INFINITY; 3];
        for point in triangle.p {
            for axis in 0..3 {
                tri_min[axis] = tri_min[axis].min(point[axis]);
                tri_max[axis] = tri_max[axis].max(point[axis]);
            }
        }
        let lo = [
            (((tri_min[0] - radius - min[0]) / cell_size[0]).floor() as isize).max(0) as usize,
            (((tri_min[1] - radius - min[1]) / cell_size[1]).floor() as isize).max(0) as usize,
            (((tri_min[2] - radius - min[2]) / cell_size[2]).floor() as isize).max(0) as usize,
        ];
        let hi = [
            (((tri_max[0] + radius - min[0]) / cell_size[0]).ceil() as usize).min(dims[0] - 1),
            (((tri_max[1] + radius - min[1]) / cell_size[1]).ceil() as usize).min(dims[1] - 1),
            (((tri_max[2] + radius - min[2]) / cell_size[2]).ceil() as usize).min(dims[2] - 1),
        ];
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    let p = [
                        min[0] + (x as f32 + 0.5) * cell_size[0],
                        min[1] + (y as f32 + 0.5) * cell_size[1],
                        min[2] + (z as f32 + 0.5) * cell_size[2],
                    ];
                    if point_triangle_distance(p, triangle.p) < radius {
                        bytes[(z * dims[1] + y) * dims[0] + x] = 0;
                    }
                }
            }
        }
    }
    let mut counts = [0usize; 3];
    for &value in &bytes {
        match value {
            0 => counts[2] += 1,
            2 => counts[1] += 1,
            _ => counts[0] += 1,
        }
    }
    (bytes, counts)
}

fn sample_surfels(level: &Q2Level, pages: &[[i32; 3]], cell: f32) -> Vec<Surfel> {
    let mut surfels = Vec::new();
    for (index, triangle) in level.triangles.iter().enumerate() {
        let material = &level.materials[triangle.material as usize];
        let a = triangle.p[0];
        let b = triangle.p[1];
        let c = triangle.p[2];
        let edge = sub(b, a)
            .iter()
            .fold(0.0f32, |acc, value| acc.max(value.abs()));
        let edge2 = sub(c, a)
            .iter()
            .fold(0.0f32, |acc, value| acc.max(value.abs()));
        let steps = ((edge.max(edge2) / (cell * 0.5)).ceil() as usize).clamp(1, 8);
        for i in 0..=steps {
            for j in 0..=steps - i {
                let u = i as f32 / steps as f32;
                let v = j as f32 / steps as f32;
                let w = 1.0 - u - v;
                surfels.push(Surfel {
                    position: [
                        w * a[0] + u * b[0] + v * c[0],
                        w * a[1] + u * b[1] + v * c[1],
                        w * a[2] + u * b[2] + v * c[2],
                    ],
                    normal: triangle.normal,
                    uv: [
                        w * triangle.uv[0][0] + u * triangle.uv[1][0] + v * triangle.uv[2][0],
                        w * triangle.uv[0][1] + u * triangle.uv[1][1] + v * triangle.uv[2][1],
                    ],
                    albedo: material.albedo,
                    material: triangle.material,
                    page: pages[index],
                });
            }
        }
    }
    surfels
}

fn pack_lightmaps(level: &Q2Level) -> Vec<LightmapPage> {
    let pages = level.lighting.len().div_ceil(LIGHTMAP_BYTES);
    let mut output = Vec::with_capacity(pages);
    for page in 0..pages {
        let start = page * LIGHTMAP_BYTES;
        let end = (start + LIGHTMAP_BYTES).min(level.lighting.len());
        let mut rgba = vec![0u8; LIGHTMAP_PAGE * LIGHTMAP_PAGE * 4];
        for sample in 0..(end - start) / 3 {
            let source = start + sample * 3;
            let dest = sample * 4;
            rgba[dest] = level.lighting[source];
            rgba[dest + 1] = level.lighting[source + 1];
            rgba[dest + 2] = level.lighting[source + 2];
            rgba[dest + 3] = 255;
        }
        output.push(LightmapPage {
            rgba,
            source_bytes: end - start,
        });
    }
    output
}

fn point_triangle_distance(p: [f32; 3], tri: [[f32; 3]; 3]) -> f32 {
    let ab = sub(tri[1], tri[0]);
    let ac = sub(tri[2], tri[0]);
    let ap = sub(p, tri[0]);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return length(ap);
    }
    let bp = sub(p, tri[1]);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return length(bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return length(sub(
            p,
            [
                tri[0][0] + v * ab[0],
                tri[0][1] + v * ab[1],
                tri[0][2] + v * ab[2],
            ],
        ));
    }
    let cp = sub(p, tri[2]);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return length(cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return length(sub(
            p,
            [
                tri[0][0] + w * ac[0],
                tri[0][1] + w * ac[1],
                tri[0][2] + w * ac[2],
            ],
        ));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let edge = sub(tri[2], tri[1]);
        return length(sub(
            p,
            [
                tri[1][0] + w * edge[0],
                tri[1][1] + w * edge[1],
                tri[1][2] + w * edge[2],
            ],
        ));
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let point = [
        tri[0][0] + ab[0] * v + ac[0] * w,
        tri[0][1] + ab[1] * v + ac[1] * w,
        tri[0][2] + ab[2] * v + ac[2] * w,
    ];
    length(sub(p, point))
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inferred_panel_uv_is_physical_so_a_page_cannot_stretch() {
        // A side wall 6.0 m along u and 2.9 m along v (normal on z). The page
        // must cover the same number of metres per uv unit on both axes, or a
        // square page is painted as tall bricks.
        let size = [6.0f32, 2.9, 0.1];
        let uv = panel_uv(size, 2);
        let per_unit_u = size[0] / uv[1][0];
        let per_unit_v = size[1] / uv[2][1];
        assert!(
            (per_unit_u - per_unit_v).abs() < 1.0e-5,
            "u {per_unit_u} m/unit vs v {per_unit_v} m/unit"
        );
        assert!(uv[1][0] > 1.5, "the wide face must carry more u units");
    }

    #[test]
    fn synthetic_material_is_a_projection_of_the_one_record() {
        let section = crate::material::MaterialSection {
            albedo: [0.10, 0.32, 0.38],
            accent: [0.55, 0.78, 0.88],
            pattern: 5,
            transmission: 0.85,
            ior: 1.33,
            optical_density: 1.0,
            absorption: [0.22, 0.07, 0.05],
            roughness: 0.18,
            density: 1000.0,
            ..Default::default()
        };
        let packed = SyntheticMaterial::from_section(&section);
        assert_eq!(packed.transmission, section.transmission);
        assert_eq!(packed.ior, section.ior);
        assert_eq!(packed.density, section.optical_density);
        assert_eq!(packed.absorption, section.absorption);
        assert_eq!(packed.roughness, section.roughness);
        assert_ne!(
            packed.density, section.density,
            "mass is not optical density"
        );
    }

    #[test]
    fn bsp_voxel_support_and_bvh_agree() {
        let level = Q2Level {
            name: "fixture".into(),
            triangles: vec![LevelTriangle {
                vertices: None,
                p: [[0.0, 0.0, 0.0], [64.0, 0.0, 0.0], [0.0, 64.0, 0.0]],
                uv: [[0.0; 2]; 3],
                normal: [0.0, 0.0, 1.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            }],
            materials: vec![crate::q2::LevelMaterial {
                texture: "fixture".into(),
                flags: 0,
                albedo: [0.5; 3],
                watery: false,
                sky: false,
            }],
            bounds_min: [0.0; 3],
            bounds_max: [64.0; 3],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let adapter = LevelAdapter::new(level).expect("adapter");
        assert_eq!(
            adapter.support.iter().filter(|&&value| value == 0).count() > 0,
            true
        );
        assert_eq!(adapter.bvh.triangle_count(), 1);
        assert!(!adapter.surfels.is_empty());
    }

    #[test]
    fn page_lod_selects_fine_or_coarse_root_and_hits() {
        let material = crate::q2::LevelMaterial {
            texture: "fixture".into(),
            flags: 0,
            albedo: [0.5; 3],
            watery: false,
            sky: false,
        };
        let triangle = LevelTriangle {
            vertices: None,
            p: [[-10.0, -10.0, 10.0], [10.0, -10.0, 10.0], [0.0, 10.0, 10.0]],
            uv: [[0.0; 2]; 3],
            normal: [0.0, 0.0, 1.0],
            material: 0,
            face: 0,
            lightmap: None,
            page: 0,
        };
        let fine = Q2Level {
            name: "fine".into(),
            triangles: vec![triangle],
            materials: vec![material.clone()],
            bounds_min: [-10.0, -10.0, 9.0],
            bounds_max: [10.0, 10.0, 11.0],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let coarse = Q2Level {
            name: "coarse".into(),
            triangles: vec![triangle],
            materials: vec![material],
            bounds_min: [-10.0, -10.0, 9.0],
            bounds_max: [10.0, 10.0, 11.0],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let mut adapter = LevelAdapter::new_with_lod(fine, Some(coarse), 64.0, 4).expect("lod");
        adapter.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 64.0);
        adapter.flush();
        let mut frame = adapter.prepare([0.0, 0.0, 0.0]);
        let fine_root = adapter.page_geometry[0].fine.root;
        let coarse_root = adapter.page_geometry[0].coarse.expect("coarse").root;
        for (_, _, lod) in &mut frame.field.page_snapshot.pages {
            *lod = PageLod::Near;
        }
        let near = adapter.observed_geometry_pages(&frame);
        assert_eq!(near.page_roots, vec![fine_root]);
        for (_, _, lod) in &mut frame.field.page_snapshot.pages {
            *lod = PageLod::Far;
        }
        let far = adapter.observed_geometry_pages(&frame);
        assert_eq!(far.page_roots, vec![coarse_root]);
        for observed in [near, far] {
            let root = observed.page_roots[0] as usize;
            let node = observed.nodes[root];
            let index = observed.page_tri_base[0] as usize + node.first as usize;
            let hit = observed_triangle_t(
                &observed.triangles[index],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                100.0,
            );
            assert!(hit.is_some(), "page root did not hit the triangle");
        }
    }

    #[test]
    fn large_geometry_lands_in_the_base_page() {
        let material = crate::q2::LevelMaterial {
            texture: "fixture".into(),
            flags: 0,
            albedo: [0.5; 3],
            watery: false,
            sky: false,
        };
        // A wall wider than a page: its centroid is one page, but it must not
        // be evicted with that page.
        let wide = LevelTriangle {
            vertices: None,
            p: [[-3000.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [0.0, 2000.0, 0.0]],
            uv: [[0.0; 2]; 3],
            normal: [0.0, 0.0, 1.0],
            material: 0,
            face: 0,
            lightmap: None,
            page: 0,
        };
        let small = LevelTriangle {
            vertices: None,
            p: [[0.0, 0.0, 0.0], [8.0, 0.0, 0.0], [0.0, 8.0, 0.0]],
            uv: [[0.0; 2]; 3],
            normal: [0.0, 0.0, 1.0],
            material: 0,
            face: 0,
            lightmap: None,
            page: 0,
        };
        let level = Q2Level {
            name: "base".into(),
            triangles: vec![wide, small],
            materials: vec![material],
            bounds_min: [-3000.0, 0.0, 0.0],
            bounds_max: [3000.0, 2000.0, 1.0],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let mut adapter = LevelAdapter::new_with_pages(level, 64.0, 8).expect("adapter");
        let base = adapter.base_geometry.as_ref().expect("base page").clone();
        assert_eq!(base.key, BASE_PAGE_KEY);
        assert_eq!(base.fine.triangle_count, 1);
        adapter.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 64.0);
        adapter.flush();
        let mut frame = adapter.prepare([0.0, 0.0, 0.0]);
        // Evict every local page: the base geometry must still be selected.
        frame.field.active.pages.clear();
        let observed = adapter.observed_geometry_pages(&frame);
        assert_eq!(observed.page_roots.first(), Some(&base.fine.root));
        let hit = adapter.observed_hit_cpu(&observed, [0.0, 100.0, -100.0], [0.0, 0.0, 1.0], 1.0e6);
        assert_eq!(hit.map(|(_, index, _)| index), Some(base.fine.tri_base));
    }

    fn gi_wall() -> Q2Level {
        let material = crate::q2::LevelMaterial {
            texture: "wall".into(),
            flags: 0,
            albedo: [0.5; 3],
            watery: false,
            sky: false,
        };
        let triangle = |p: [[f32; 3]; 3]| LevelTriangle {
            vertices: None,
            p,
            uv: [[0.0; 2]; 3],
            normal: [0.0, 0.0, 1.0],
            material: 0,
            face: 0,
            lightmap: None,
            page: 0,
        };
        Q2Level {
            name: "gi wall".into(),
            triangles: vec![
                triangle([[-50.0, 0.0, 0.0], [50.0, 0.0, 0.0], [-50.0, 100.0, 0.0]]),
                triangle([[50.0, 0.0, 0.0], [50.0, 100.0, 0.0], [-50.0, 100.0, 0.0]]),
            ],
            materials: vec![material],
            bounds_min: [-50.0, 0.0, -1.0],
            bounds_max: [50.0, 100.0, 1.0],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        }
    }

    fn gi_scene(offset: [f32; 3]) -> RoomScene {
        RoomScene {
            residual: None,
            camera: crate::room::RoomCamera {
                position: [offset[0], offset[1] + 50.0, offset[2] - 100.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 60.0,
            },
            room_min: [offset[0] - 100.0, offset[1] - 100.0, offset[2] - 100.0],
            room_max: [offset[0] + 100.0, offset[1] + 200.0, offset[2] + 100.0],
            lights: vec![crate::room::RoomLight {
                position: [offset[0], offset[1] + 50.0, offset[2] - 50.0],
                color: [1.0, 0.95, 0.86],
                intensity: 1000.0,
                radius: 1.0,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: false,
                caustics: false,
                room: 0,
            }],
            panels: Vec::new(),
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: crate::room::RoomOptions::default(),
            spheres: Vec::new(),
            capsules: Vec::new(),
            side_room: None,
            portal: None,
            sectors: Vec::new(),
            portals: Vec::new(),
            sky: Some(crate::room::Sky {
                sun_direction: [0.0, 0.0, -1.0],
                sun_color: [1.0, 0.97, 0.9],
                sun_intensity: 2.0,
                horizon_color: [0.4, 0.4, 0.4],
                zenith_color: [0.2, 0.3, 0.5],
                ground_color: [0.1, 0.1, 0.1],
                haze: 0.0,
                radiance_scale: 1.0,
        }),
            terrain: None,
            page_snapshot: None,
            observed: None,
        }
    }

    #[test]
    fn validation_names_the_first_broken_relation() {
        // A panel outside the room is named before upload.
        let mut scene = gi_scene([0.0; 3]);
        scene.panels.push(crate::room::Panel::new(
            [-200.0, 0.0, -1.0],
            [-190.0, 4.0, 1.0],
            crate::room::PanelKind::Plain,
            [0.5; 3],
            [0.5; 3],
            0.0,
        ));
        let error = scene.validate().expect_err("outside panel");
        assert!(error.contains("outside the room"), "{error}");

        // A portal outside the room is named.
        let mut scene = gi_scene([0.0; 3]);
        scene.portals.push(crate::room::Portal {
            min: [50.0, 0.0, 150.0],
            max: [60.0, 2.0, 160.0],
            openness: 1.0,
            axis: crate::room::PortalAxis::Z,
        });
        let error = scene.validate().expect_err("outside portal");
        assert!(error.contains("invalid or outside the room"), "{error}");

        // An observed triangle with no support relation is named.
        let mut scene = gi_scene([0.0; 3]);
        scene.panels.push(crate::room::Panel::new(
            [-2.0, 1.0, 0.0],
            [2.0, 3.0, 0.0],
            crate::room::PanelKind::Plain,
            [0.5; 3],
            [0.5; 3],
            0.0,
        ));
        let mut complex =
            FieldComplex::from_scene_sections(&scene, 8.0, 8, [16, 16, 16]).expect("projection");
        complex.support.fill(0);
        let error = complex.validate().expect_err("unrelated triangle");
        assert!(error.contains("no support relation"), "{error}");
    }

    /// Direct GI is a relation over the observed support, not over a world
    /// origin. Translating geometry, light, sky, and query points together must
    /// leave every sample unchanged.
    #[test]
    fn direct_gi_is_invariant_under_world_translation() {
        let offset = [4096.0, -1024.0, 2048.0];
        let points = [[0.0, 50.0, 50.0], [80.0, 50.0, 50.0], [0.0, 50.0, -25.0]];
        let sample = |offset: [f32; 3]| -> Vec<[f32; 3]> {
            let level = transform_level(gi_wall(), offset, 1.0);
            let mut adapter = LevelAdapter::new(level).expect("adapter");
            let camera = [offset[0], offset[1] + 50.0, offset[2] - 100.0];
            adapter.update(camera, [0.0, 0.0, 1.0], 2000.0);
            adapter.flush();
            let frame = adapter.prepare(camera);
            let observed = adapter.observed_geometry_pages(&frame);
            let scene = gi_scene(offset);
            points
                .iter()
                .map(|point| {
                    let p = [
                        point[0] + offset[0],
                        point[1] + offset[1],
                        point[2] + offset[2],
                    ];
                    direct_gi_reference(&scene, &adapter, &observed, p)
                })
                .collect()
        };
        let origin = sample([0.0; 3]);
        let moved = sample(offset);
        // The occluded probe sees nothing; the open probes see light and sun.
        assert_eq!(origin[0], [0.0; 3]);
        assert!(origin[1][0] > 0.3, "open probe lost its light: {origin:?}");
        assert!(origin[2][0] > 0.3, "front probe lost its light: {origin:?}");
        let mut max_delta = 0.0f32;
        for (index, (a, b)) in origin.iter().zip(&moved).enumerate() {
            for axis in 0..3 {
                let delta = (a[axis] - b[axis]).abs();
                max_delta = max_delta.max(delta);
                assert!(
                    delta <= 2.0e-4,
                    "probe {index} axis {axis} moved: {a:?} vs {b:?} (delta {delta})"
                );
            }
        }
        println!(
            "direct_gi_translation offset {offset:?} max_delta {max_delta:.3e} origin {origin:?} moved {moved:?}"
        );
    }

    #[test]
    fn a_sampled_panel_gets_its_own_texture_slot_and_normalized_uvs() {
        // An observed panel carries the footage's pixels; the adapter must give
        // it its own texture slot and fold its texel uv back to 0..1.
        let mut scene = RoomScene {
            residual: None,
            observed: None,
            camera: crate::room::RoomCamera {
                position: [1.0, 1.0, 0.0],
                yaw: std::f32::consts::PI,
                pitch: 0.0,
                fov_deg: 70.0,
            },
            room_min: [0.0, 0.0, -2.0],
            room_max: [2.0, 3.0, 0.0],
            lights: Vec::new(),
            panels: vec![crate::room::Panel {
                min: [0.0, 0.0, -2.0],
                max: [2.0, 3.0, -1.9],
                material: crate::material::MaterialSection {
                    albedo: [0.5; 3],
                    pattern: 2,
                    evidence: 1.0,
                    ..Default::default()
                },
                sample: Some(crate::room::ObservedSample {
                    width: 4,
                    height: 2,
                    rgba: std::sync::Arc::new(vec![200u8; 4 * 2 * 4]),
                }),
            }],
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: crate::room::RoomOptions::default(),
            spheres: Vec::new(),
            capsules: Vec::new(),
            side_room: None,
            portal: None,
            sectors: vec![([0.0, 0.0, -2.0], [2.0, 3.0, 0.0])],
            portals: Vec::new(),
            sky: None,
            terrain: None,
            page_snapshot: None,
        };
        let complex = FieldComplex::from_scene_sections(&scene, 4.0, 8, [8, 8, 8]).expect("complex");
        let frame = complex.prepare([1.0, 1.0, 0.0]);
        let observed = complex.observed_geometry_pages(&frame);
        assert_eq!(observed.textures.len(), 1, "the sample must reach the atlas");
        assert!(
            observed.material_textures.iter().any(|slot| *slot >= 0),
            "a sampled panel material must name a texture slot: {:?}",
            observed.material_textures
        );
        let sampled = observed
            .triangles
            .iter()
            .find(|triangle| triangle.uv1[0] > 0.0 || triangle.uv1[1] > 0.0)
            .expect("a textured triangle");
        assert!(
            sampled.uv1[2] <= 1.0 + 1.0e-5 && sampled.uv1[2] >= -1.0e-5,
            "texel uv must fold to 0..1, got {:?}",
            sampled.uv1
        );
    }

    #[test]
    fn observed_triangles_carry_material_index_and_normalized_uvs() {
        let material = crate::q2::LevelMaterial {
            texture: "wall".into(),
            flags: 0,
            albedo: [0.5; 3],
            watery: false,
            sky: false,
        };
        let mut textures = std::collections::BTreeMap::new();
        textures.insert(
            "wall".into(),
            crate::q2::WalTexture {
                width: 4,
                height: 2,
                rgba: vec![255u8; 4 * 2 * 4],
            },
        );
        let level = Q2Level {
            name: "tex".into(),
            triangles: vec![LevelTriangle {
                vertices: None,
                p: [[0.0, 0.0, 0.0], [8.0, 0.0, 0.0], [0.0, 8.0, 0.0]],
                uv: [[0.0, 0.0], [4.0, 0.0], [0.0, 2.0]],
                normal: [0.0, 0.0, 1.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            }],
            materials: vec![material],
            bounds_min: [0.0; 3],
            bounds_max: [8.0; 3],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures,
        };
        let mut adapter = LevelAdapter::new_with_pages(level, 64.0, 4).expect("adapter");
        adapter.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 64.0);
        adapter.flush();
        let frame = adapter.prepare([0.0, 0.0, 0.0]);
        let observed = adapter.observed_geometry_pages(&frame);
        assert_eq!(observed.textures.len(), 1);
        assert_eq!(observed.triangles.len(), 1);
        let triangle = &observed.triangles[0];
        assert_eq!(triangle.normal[3], 0.0, "material index, not an atlas slot");
        assert_eq!(observed.material_textures.as_slice(), &[0]);
        assert!(
            (triangle.uv1[2] - 1.0).abs() < 1.0e-6,
            "uv1.z {} uv0 {:?} uv1 {:?}",
            triangle.uv1[2],
            triangle.uv0,
            triangle.uv1
        );
        assert!((triangle.uv2[3] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn patterned_panels_and_glass_project_as_sections() {
        let panel = |min: [f32; 3], max: [f32; 3], kind: crate::room::PanelKind, bullseye: f32| {
            crate::room::Panel::new(min, max, kind, [0.4, 0.3, 0.2], [0.7, 0.1, 0.1], bullseye)
        };
        let scene = crate::room::RoomScene {
            residual: None,
            observed: None,
            camera: crate::room::RoomCamera {
                position: [4.0, 3.0, 1.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
            },
            room_min: [0.0, 0.0, 0.0],
            room_max: [8.0, 6.0, 12.0],
            lights: Vec::new(),
            panels: vec![
                panel(
                    [1.0, 1.0, 3.0],
                    [3.0, 3.0, 3.05],
                    crate::room::PanelKind::Wood,
                    3.0,
                ),
                panel(
                    [4.0, 1.0, 3.0],
                    [6.0, 3.0, 3.05],
                    crate::room::PanelKind::Cloth,
                    3.0,
                ),
                panel(
                    [1.0, 4.0, 3.0],
                    [3.0, 5.0, 3.05],
                    crate::room::PanelKind::Brick,
                    0.0,
                ),
            ],
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: crate::room::RoomOptions::default(),
            spheres: vec![crate::room::Sphere {
                center: [5.0, 3.0, 6.0],
                radius: 0.5,
                material: crate::material::MaterialSection {
                    albedo: [0.35, 0.55, 0.45],
                    transmission: 1.0,
                    ior: 1.42,
                    ..crate::material::MaterialSection::default()
                },
                surface: None,
            }],
            capsules: Vec::new(),
            side_room: None,
            portal: None,
            sectors: Vec::new(),
            portals: Vec::new(),
            sky: None,
            terrain: None,
            page_snapshot: None,
        };
        let complex =
            FieldComplex::from_scene_sections(&scene, 4.0, 8, [8, 6, 12]).expect("projection");
        assert_eq!(complex.transmissive_spheres().len(), 0);
        // Identical sections share one material slot. This scene has six
        // unique synthetic records after dedup, including the glass section.
        assert_eq!(complex.synthetic_materials.len(), 6);
        let glass = complex
            .synthetic_materials
            .iter()
            .find(|material| material.kind == 5)
            .expect("observed glass material");
        assert_eq!(glass.ior, 1.42);
        assert_eq!(glass.transmission, 1.0);
        let kinds: Vec<u32> = complex.synthetic_materials.iter().map(|m| m.kind).collect();
        assert!(kinds.contains(&0));
        assert!(kinds.contains(&1));
        assert!(kinds.contains(&3));
        assert!(kinds.contains(&4));
        // Wood UVs survive the page projection.
        let wood = complex
            .synthetic_materials
            .iter()
            .position(|m| m.kind == 0)
            .expect("wood");
        let triangle = complex
            .page_obs
            .iter()
            .find(|triangle| triangle.normal[3] <= -2.0)
            .expect("synthetic triangle");
        assert!(triangle.normal[3].abs() >= 2.0);
        assert!(
            complex
                .page_obs
                .iter()
                .any(|triangle| triangle.normal[3] <= -2.0 - wood as f32)
        );
        assert!(complex.synthetic_materials.iter().any(|m| m.kind == 0));
    }

    #[test]
    fn synthetic_sections_project_to_one_observed_complex() {
        let scene = crate::room::RoomScene {
            residual: None,
            observed: None,
            camera: crate::room::RoomCamera {
                position: [4.0, 3.0, 1.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
            },
            room_min: [0.0, 0.0, 0.0],
            room_max: [8.0, 6.0, 12.0],
            lights: Vec::new(),
            panels: vec![crate::room::Panel::new(
                [1.0, 1.0, 3.0],
                [3.0, 3.0, 3.05],
                crate::room::PanelKind::Plain,
                [0.4, 0.6, 0.8],
                [0.4, 0.6, 0.8],
                0.0,
            )],
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: crate::room::RoomOptions::default(),
            spheres: vec![crate::room::Sphere {
                center: [5.0, 3.0, 6.0],
                radius: 0.5,
                material: crate::material::MaterialSection {
                    albedo: [1.0, 0.5, 0.2],
                    emission: 4.0,
                    ..crate::material::MaterialSection::default()
                },
                surface: None,
            }],
            capsules: vec![crate::room::Capsule::new(
                [2.0, 1.0, 8.0],
                [6.0, 1.0, 8.0],
                0.2,
                [0.2, 0.7, 1.0],
                0.0,
            )],
            side_room: None,
            portal: None,
            sectors: Vec::new(),
            portals: Vec::new(),
            sky: None,
            terrain: None,
            page_snapshot: None,
        };
        let mut complex =
            FieldComplex::from_scene_sections(&scene, 4.0, 8, [8, 6, 12]).expect("projection");
        // Identical sections share one material slot; five unique records.
        assert_eq!(complex.emission_slots.len(), 5);
        assert!(complex.emission_slots.iter().any(|value| *value == 4.0));
        assert!(
            complex
                .page_obs
                .iter()
                .any(|triangle| triangle.albedo[3] == 4.0)
        );
        assert!(!complex.support.iter().all(|value| *value == 0));
        complex.validate_page_geometry().expect("page geometry");
        complex.update([4.0, 3.0, 1.0], [0.0, 0.0, 1.0], 32.0);
        complex.flush();
        let frame = complex.prepare([4.0, 3.0, 1.0]);
        let observed = complex.observed_geometry_pages(&frame);
        assert!(observed.triangles.len() >= 12);
        assert!(!observed.page_roots.is_empty());
    }

    #[test]
    fn page_geometry_validates_fine_and_coarse() {
        let material = crate::q2::LevelMaterial {
            texture: "fixture".into(),
            flags: 0,
            albedo: [0.5; 3],
            watery: false,
            sky: false,
        };
        let triangle = |z: f32| LevelTriangle {
            vertices: None,
            p: [[0.0, 0.0, z], [64.0, 0.0, z], [0.0, 64.0, z]],
            uv: [[0.0; 2]; 3],
            normal: [0.0, 0.0, 1.0],
            material: 0,
            face: 0,
            lightmap: None,
            page: 0,
        };
        let fine = Q2Level {
            name: "fine".into(),
            triangles: vec![triangle(0.0), triangle(8.0)],
            materials: vec![material.clone()],
            bounds_min: [0.0; 3],
            bounds_max: [64.0; 3],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let coarse = Q2Level {
            name: "coarse".into(),
            triangles: vec![triangle(0.0)],
            materials: vec![material],
            bounds_min: [0.0; 3],
            bounds_max: [64.0; 3],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let adapter = LevelAdapter::new_with_lod(fine, Some(coarse), 1024.0, 4).expect("lod");
        adapter.validate_page_geometry().expect("page geometry");
        assert!(
            adapter
                .page_geometry
                .iter()
                .any(|page| page.coarse.is_some())
        );
    }

    #[test]
    fn page_rebase_preserves_world_bounds() {
        let level = Q2Level {
            name: "rebase".into(),
            triangles: vec![LevelTriangle {
                vertices: None,
                p: [[10.0, 10.0, 10.0], [14.0, 10.0, 10.0], [10.0, 14.0, 10.0]],
                uv: [[0.0; 2]; 3],
                normal: [0.0, 0.0, 1.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            }],
            materials: vec![crate::q2::LevelMaterial {
                texture: "fixture".into(),
                flags: 0,
                albedo: [0.5; 3],
                watery: false,
                sky: false,
            }],
            bounds_min: [0.0; 3],
            bounds_max: [32.0; 3],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let mut adapter = LevelAdapter::new_with_pages(level, 16.0, 4).expect("adapter");
        let p = [12.0, 12.0, 10.0];
        let key = adapter.scene.key_at(p);
        let (min, max) = adapter.scene.pages.bounds(key);
        let epoch = adapter.scene.field_frame().epoch;
        adapter.rebase_pages([2, -1, 0]);
        let new_key = adapter.scene.key_at(p);
        assert_eq!(new_key, [key[0] - 2, key[1] + 1, key[2]]);
        assert!(
            adapter.page_index.contains_key(&new_key),
            "page_index was not rebased"
        );
        let (new_min, new_max) = adapter.scene.pages.bounds(new_key);
        for axis in 0..3 {
            assert!((new_min[axis] - min[axis]).abs() < 1.0e-4);
            assert!((new_max[axis] - max[axis]).abs() < 1.0e-4);
        }
        assert_eq!(adapter.scene.field_frame().epoch, epoch + 1);
    }

    #[test]
    fn point_distance_is_zero_on_the_face() {
        let tri = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        assert!(point_triangle_distance([0.2, 0.2, 0.0], tri) < 1.0e-6);
        assert!((point_triangle_distance([0.2, 0.2, 2.0], tri) - 2.0).abs() < 1.0e-6);
    }

    #[test]
    fn chart_gi_albedo_is_one_color_relation() {
        let scene = crate::room::RoomScene {
            residual: None,
            observed: None,
            camera: crate::room::RoomCamera {
                position: [0.0, 1.6, -2.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 60.0,
            },
            room_min: [-2.0, 0.0, -2.0],
            room_max: [2.0, 3.0, 2.0],
            lights: Vec::new(),
            panels: Vec::new(),
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: vec![crate::room::FieldChart {
                min: [-1.0, 0.0, -1.0],
                max: [1.0, 2.0, 1.0],
                sources: 0,
                priority: 1.0,
                medium_density: 0.0,
                medium_radius: 1.0,
                medium_albedo: [1.0; 3],
                medium_extinction: 0.0,
                medium_form: true,
                gi_albedo: [0.2, 0.4, 0.6],
            }],
            options: crate::room::RoomOptions::default(),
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
        let mut complex =
            FieldComplex::from_scene_sections(&scene, 4.0, 8, [16, 8, 16]).expect("projection");
        assert_eq!(complex.field_charts[0].gi_albedo, [0.2, 0.4, 0.6]);
        let materials = complex.synthetic_materials.len();
        let mut edited = scene.field_charts.clone();
        edited[0].gi_albedo = [0.9, 0.1, 0.1];
        edited[0].medium_density = 0.5;
        complex.set_field_charts(edited);
        assert_eq!(complex.field_charts[0].gi_albedo, [0.9, 0.1, 0.1]);
        assert_eq!(complex.field_charts[0].medium_density, 0.5);
        assert_eq!(
            complex.synthetic_materials.len(),
            materials,
            "a chart colour must not register a second material"
        );
    }
}

fn observed_triangle_t(
    triangle: &ObservedTriangle,
    origin: [f32; 3],
    dir: [f32; 3],
    tmax: f32,
) -> Option<f32> {
    let p0 = [triangle.p0[0], triangle.p0[1], triangle.p0[2]];
    let p1 = [triangle.p1[0], triangle.p1[1], triangle.p1[2]];
    let p2 = [triangle.p2[0], triangle.p2[1], triangle.p2[2]];
    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
    let pvec = [
        dir[1] * e2[2] - dir[2] * e2[1],
        dir[2] * e2[0] - dir[0] * e2[2],
        dir[0] * e2[1] - dir[1] * e2[0],
    ];
    let det = e1[0] * pvec[0] + e1[1] * pvec[1] + e1[2] * pvec[2];
    if det.abs() < 1.0e-7 {
        return None;
    }
    let inv = 1.0 / det;
    let tvec = [origin[0] - p0[0], origin[1] - p0[1], origin[2] - p0[2]];
    let u = (tvec[0] * pvec[0] + tvec[1] * pvec[1] + tvec[2] * pvec[2]) * inv;
    if !(-1.0e-5..=1.00001).contains(&u) {
        return None;
    }
    let qvec = [
        tvec[1] * e1[2] - tvec[2] * e1[1],
        tvec[2] * e1[0] - tvec[0] * e1[2],
        tvec[0] * e1[1] - tvec[1] * e1[0],
    ];
    let v = (dir[0] * qvec[0] + dir[1] * qvec[1] + dir[2] * qvec[2]) * inv;
    if v < -1.0e-5 || u + v > 1.00001 {
        return None;
    }
    let t = (e2[0] * qvec[0] + e2[1] * qvec[1] + e2[2] * qvec[2]) * inv;
    (t > 1.0e-4 && t < tmax).then_some(t)
}

fn validate_page_mesh(
    mesh: PageMesh,
    nodes: &[ObservedNode],
    triangles: &[ObservedTriangle],
    key: [i32; 3],
) -> Result<(), String> {
    let node_end = mesh.node_base as usize + mesh.node_count as usize;
    let tri_end = mesh.tri_base as usize + mesh.triangle_count as usize;
    if node_end > nodes.len() || tri_end > triangles.len() {
        return Err(format!("page {key:?} mesh bases exceed buffers"));
    }
    if mesh.root < mesh.node_base || mesh.root >= node_end as u32 {
        return Err(format!("page {key:?} root is outside its node range"));
    }
    for node in &nodes[mesh.node_base as usize..node_end] {
        if node.count > 0 {
            if node.first as usize + node.count as usize > mesh.triangle_count as usize {
                return Err(format!("page {key:?} leaf exceeds its triangle range"));
            }
        } else if node.first < mesh.node_base
            || node.first >= node_end as u32
            || node.right < mesh.node_base
            || node.right >= node_end as u32
        {
            return Err(format!("page {key:?} child is outside its node range"));
        }
    }
    Ok(())
}

/// Nearest-neighbour resample into the fixed atlas layer. It preserves the
/// material's colours without inventing detail; the UV scale already maps the
/// original texel space onto the layer.
fn resample_texture(rgba: &[u8], width: usize, height: usize) -> ObservedTexture {
    let size = OBSERVED_TEXTURE_SIZE;
    let mut out = vec![0u8; size * size * 4];
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return ObservedTexture { rgba: out };
    }
    for y in 0..size {
        let sy = (y * height / size).min(height - 1);
        for x in 0..size {
            let sx = (x * width / size).min(width - 1);
            let source = (sy * width + sx) * 4;
            let target = (y * size + x) * 4;
            out[target..target + 4].copy_from_slice(&rgba[source..source + 4]);
        }
    }
    ObservedTexture { rgba: out }
}

fn append_page_mesh(
    level: &Q2Level,
    local: Vec<LevelTriangle>,
    page_obs: &mut Vec<ObservedTriangle>,
    page_vertex_indices: &mut Vec<[u32; 3]>,
    page_obs_material: &mut Vec<u32>,
    page_obs_lightmap: &mut Vec<u32>,
    page_nodes: &mut Vec<ObservedNode>,
    texture_slots: &[i32],
    uv_scale: &[[f32; 2]],
) -> PageMesh {
    let bvh = Bvh::build(&local);
    let tri_base = page_obs.len() as u32;
    let node_base = page_nodes.len() as u32;
    for &index in &bvh.order {
        let triangle = local[index as usize];
        let lightmap = triangle
            .lightmap
            .map(|block| block.page)
            .unwrap_or(u32::MAX);
        page_obs_material.push(triangle.material);
        page_obs_lightmap.push(lightmap);
        page_vertex_indices.push(triangle.vertices.unwrap_or([u32::MAX; 3]));
        page_obs.push(observed_triangle_from_level(
            level,
            &triangle,
            lightmap,
            texture_slots,
            uv_scale,
        ));
    }
    for node in &bvh.nodes {
        let mut observed = ObservedNode {
            min: [node.min[0], node.min[1], node.min[2], 0.0],
            max: [node.max[0], node.max[1], node.max[2], 0.0],
            first: node.first,
            right: node.right,
            count: node.count,
            pad: 0,
        };
        if node.count == 0 {
            observed.first += node_base;
            observed.right += node_base;
        }
        page_nodes.push(observed);
    }
    PageMesh {
        tri_base,
        node_base,
        root: node_base,
        triangle_count: bvh.order.len() as u32,
        node_count: bvh.nodes.len() as u32,
    }
}

fn observed_triangle_from_level(
    level: &Q2Level,
    triangle: &LevelTriangle,
    lightmap_page: u32,
    texture_slots: &[i32],
    uv_scale: &[[f32; 2]],
) -> ObservedTriangle {
    let material_index = triangle.material as usize;
    let material = level.materials[material_index].section();
    let slot = texture_slots.get(material_index).copied().unwrap_or(-1);
    let scale = uv_scale.get(material_index).copied().unwrap_or([0.0, 0.0]);
    let tex_uv = |vertex: usize| {
        if slot < 0 {
            // No diffuse texture: keep the authored UV. Synthetic materials
            // use panel-local 0..1 coordinates; Q2 triangles ignore it.
            triangle.uv[vertex]
        } else {
            [
                triangle.uv[vertex][0] * scale[0],
                triangle.uv[vertex][1] * scale[1],
            ]
        }
    };
    let lm_uv = [
        lightmap_uv_for(triangle, 0),
        lightmap_uv_for(triangle, 1),
        lightmap_uv_for(triangle, 2),
    ];
    ObservedTriangle {
        p0: [
            triangle.p[0][0],
            triangle.p[0][1],
            triangle.p[0][2],
            if level.materials[triangle.material as usize].watery {
                1.0
            } else {
                0.0
            },
        ],
        p1: [
            triangle.p[1][0],
            triangle.p[1][1],
            triangle.p[1][2],
            if level.materials[triangle.material as usize].sky {
                1.0
            } else {
                0.0
            },
        ],
        p2: [
            triangle.p[2][0],
            triangle.p[2][1],
            triangle.p[2][2],
            if lightmap_page == u32::MAX {
                -1.0
            } else {
                lightmap_page as f32
            },
        ],
        normal: [
            triangle.normal[0],
            triangle.normal[1],
            triangle.normal[2],
            // The material index, not an atlas slot: the frame's material ->
            // tile map resolves residence, so paging never re-encodes pages.
            material_index as f32,
        ],
        albedo: [
            material.albedo[0],
            material.albedo[1],
            material.albedo[2],
            0.0,
        ],
        uv0: [lm_uv[0][0], lm_uv[0][1], tex_uv(0)[0], tex_uv(0)[1]],
        uv1: [lm_uv[1][0], lm_uv[1][1], tex_uv(1)[0], tex_uv(1)[1]],
        uv2: [lm_uv[2][0], lm_uv[2][1], tex_uv(2)[0], tex_uv(2)[1]],
        corner_normals: [[0.0; 4]; 3],
    }
}

/// Direct-only GI reference at one cell: the same source relation the field
/// evaluates, but over the CPU observed BVH. Offline diagnostic, never the
/// frame loop.
pub fn direct_gi_reference(
    scene: &RoomScene,
    adapter: &LevelAdapter,
    observed: &crate::room::ObservedGeometry,
    p: [f32; 3],
) -> [f32; 3] {
    let mut value = [0.0f32; 3];
    for light in &scene.lights {
        let offset = [
            light.position[0] - p[0],
            light.position[1] - p[1],
            light.position[2] - p[2],
        ];
        let d2 = (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).max(0.25);
        let distance = d2.sqrt();
        let to_light = [
            offset[0] / distance,
            offset[1] / distance,
            offset[2] / distance,
        ];
        let origin = [
            p[0] + to_light[0] * 1.0e-3,
            p[1] + to_light[1] * 1.0e-3,
            p[2] + to_light[2] * 1.0e-3,
        ];
        let occluded = adapter
            .observed_hit_cpu(observed, origin, to_light, distance - 1.0e-3)
            .is_some();
        if occluded {
            continue;
        }
        let spot = 1.0;
        let attenuation = 1.0 / (0.6 + d2);
        for axis in 0..3 {
            value[axis] += light.color[axis] * light.intensity * attenuation * spot;
        }
    }
    if let Some(sky) = &scene.sky {
        let length = (sky.sun_direction[0] * sky.sun_direction[0]
            + sky.sun_direction[1] * sky.sun_direction[1]
            + sky.sun_direction[2] * sky.sun_direction[2])
            .sqrt()
            .max(1.0e-6);
        let sun = [
            sky.sun_direction[0] / length,
            sky.sun_direction[1] / length,
            sky.sun_direction[2] / length,
        ];
        let origin = [
            p[0] + sun[0] * 1.0e-3,
            p[1] + sun[1] * 1.0e-3,
            p[2] + sun[2] * 1.0e-3,
        ];
        if adapter
            .observed_hit_cpu(observed, origin, sun, 1.0e6)
            .is_none()
        {
            for axis in 0..3 {
                value[axis] += sky.sun_color[axis] * sky.sun_intensity * 0.35;
            }
        }
    }
    value
}

/// Offline one-bounce diffuse reference over the observed BVH. Cosine-weighted
/// hemisphere samples of the direct field, scaled by the surface albedo. This
/// is a reference, never a frame-loop path tracer.
pub fn one_bounce_gi_reference(
    scene: &RoomScene,
    adapter: &LevelAdapter,
    observed: &crate::room::ObservedGeometry,
    p: [f32; 3],
    n: [f32; 3],
    samples: usize,
) -> [f32; 3] {
    let direct = direct_gi_reference(scene, adapter, observed, p);
    let tangent = {
        let helper = if n[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let cross = [
            n[1] * helper[2] - n[2] * helper[1],
            n[2] * helper[0] - n[0] * helper[2],
            n[0] * helper[1] - n[1] * helper[0],
        ];
        let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2])
            .sqrt()
            .max(1.0e-6);
        [cross[0] / length, cross[1] / length, cross[2] / length]
    };
    let bitangent = [
        n[1] * tangent[2] - n[2] * tangent[1],
        n[2] * tangent[0] - n[0] * tangent[2],
        n[0] * tangent[1] - n[1] * tangent[0],
    ];
    let mut sum = [0.0f32; 3];
    let mut hit_count = 0usize;
    for sample in 0..samples {
        let u1 = (sample as f32 + 0.5) / samples as f32;
        let u2 = (sample as f32 * 0.61803398875) % 1.0;
        let radius = u1.sqrt();
        let phi = std::f32::consts::TAU * u2;
        let dir = [
            tangent[0] * radius * phi.cos()
                + bitangent[0] * radius * phi.sin()
                + n[0] * (1.0 - u1).sqrt(),
            tangent[1] * radius * phi.cos()
                + bitangent[1] * radius * phi.sin()
                + n[1] * (1.0 - u1).sqrt(),
            tangent[2] * radius * phi.cos()
                + bitangent[2] * radius * phi.sin()
                + n[2] * (1.0 - u1).sqrt(),
        ];
        let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2])
            .sqrt()
            .max(1.0e-6);
        let dir = [dir[0] / length, dir[1] / length, dir[2] / length];
        let origin = [
            p[0] + n[0] * 1.0e-2,
            p[1] + n[1] * 1.0e-2,
            p[2] + n[2] * 1.0e-2,
        ];
        let Some((_, index, t)) = adapter.observed_hit_cpu(observed, origin, dir, 512.0) else {
            continue;
        };
        let triangle = &observed.triangles[index as usize];
        let q = [
            origin[0] + dir[0] * t,
            origin[1] + dir[1] * t,
            origin[2] + dir[2] * t,
        ];
        let hit = direct_gi_reference(scene, adapter, observed, q);
        for axis in 0..3 {
            sum[axis] += triangle.albedo[axis] * hit[axis];
        }
        hit_count += 1;
    }
    let weight = if hit_count > 0 {
        1.0 / hit_count as f32
    } else {
        0.0
    };
    [
        direct[0] + sum[0] * weight,
        direct[1] + sum[1] * weight,
        direct[2] + sum[2] * weight,
    ]
}

fn lightmap_uv_for(triangle: &LevelTriangle, vertex: usize) -> [f32; 2] {
    let Some(block) = triangle.lightmap else {
        return [0.5, 0.5];
    };
    let u = triangle.uv[vertex][0] / 16.0 - block.min_uv[0] + block.base[0] as f32;
    let v = triangle.uv[vertex][1] / 16.0 - block.min_uv[1] + block.base[1] as f32;
    [
        (u / LIGHTMAP_PAGE as f32).clamp(0.0, 1.0),
        (v / LIGHTMAP_PAGE as f32).clamp(0.0, 1.0),
    ]
}

/// Project an authored `RoomScene` into one observed complex and return the
/// render scene with the complex's geometry. Panels, spheres, and capsules are
/// tessellated into the complex; the scene keeps only the non-geometric
/// sections (lights, support, portals, charts, options).
/// Observation radius is the authored scene's bounding sphere, not an
/// arbitrary world-space radius. A 4096 m select over a small room walks the
/// whole cubic page range and stalls the producer.
fn observation_radius(scene: &RoomScene, page_size: f32) -> f32 {
    let extent = [
        scene.room_max[0] - scene.room_min[0],
        scene.room_max[1] - scene.room_min[1],
        scene.room_max[2] - scene.room_min[2],
    ];
    let length = (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2]).sqrt();
    0.5 * length.max(page_size * 8.0) + page_size * 2.0
}

pub fn observe_scene(
    authored: &RoomScene,
    page_size: f32,
    page_budget: usize,
    gi_dims: [usize; 3],
) -> Result<(RoomScene, LevelFrame), String> {
    let mut complex = FieldComplex::from_scene_sections(authored, page_size, page_budget, gi_dims)?;
    for _ in 0..4 {
        complex.update(
            authored.camera.position,
            authored.camera.forward(),
            observation_radius(authored, page_size),
        );
    }
    complex.flush();
    let mut frame = complex.prepare(authored.camera.position);
    frame
        .field
        .set_lights(&authored.lights, authored.camera.position);
    if let Some(optics) = &authored.optics {
        frame.field.set_medium(
            std::sync::Arc::new(optics.clone()),
            page_size,
            crate::field_scene::MediumProvenance::Observed,
        );
    }
    frame.field.set_scatter(authored.scatter);
    let observed = complex.observed_geometry_pages(&frame);
    let mut scene = authored.clone();
    scene.observed = Some(observed);
    scene.field_charts = complex.field_charts.clone();
    // Static emissive sections are light sources too, derived once before
    // their geometry is projected away.
    let derived = crate::room::derived_scene_lights(&scene.spheres, &scene.capsules, &scene.lights);
    if !derived.is_empty() {
        scene.lights.extend(derived);
        frame
            .field
            .set_lights(&scene.lights, authored.camera.position);
    }
    scene.panels.clear();
    scene.spheres.clear();
    scene.capsules.clear();
    Ok((scene, frame))
}

/// Project an authored scene and force every page to `Stale`/`Far` before the
/// geometry projection. The coarse fallback then runs against the same complex
/// and page labels as production.
pub fn observe_scene_lod(
    authored: &RoomScene,
    page_size: f32,
    page_budget: usize,
    gi_dims: [usize; 3],
) -> Result<(RoomScene, LevelFrame), String> {
    let mut complex = FieldComplex::from_scene_sections(authored, page_size, page_budget, gi_dims)?;
    for _ in 0..4 {
        complex.update(
            authored.camera.position,
            authored.camera.forward(),
            observation_radius(authored, page_size),
        );
    }
    complex.flush();
    let mut frame = complex.prepare(authored.camera.position);
    for (_, state, lod) in &mut frame.field.page_snapshot.pages {
        *state = crate::room::PageState::Stale;
        *lod = PageLod::Far;
    }
    frame
        .field
        .set_lights(&authored.lights, authored.camera.position);
    let observed = complex.observed_geometry_pages(&frame);
    let mut scene = authored.clone();
    scene.observed = Some(observed);
    scene.field_charts = complex.field_charts.clone();
    let derived = crate::room::derived_scene_lights(&scene.spheres, &scene.capsules, &scene.lights);
    if !derived.is_empty() {
        scene.lights.extend(derived);
        frame
            .field
            .set_lights(&scene.lights, authored.camera.position);
    }
    scene.panels.clear();
    scene.spheres.clear();
    scene.capsules.clear();
    if let Some(snapshot) = &mut scene.page_snapshot {
        for (_, state, lod) in &mut snapshot.pages {
            *state = crate::room::PageState::Stale;
            *lod = PageLod::Far;
        }
    }
    Ok((scene, frame))
}

/// Transform an observed level into the frame used by another level.
pub fn transform_level(mut level: Q2Level, offset: [f32; 3], scale: f32) -> Q2Level {
    for triangle in &mut level.triangles {
        for point in &mut triangle.p {
            for axis in 0..3 {
                point[axis] = point[axis] * scale + offset[axis];
            }
        }
    }
    level.bounds_min = [
        level.bounds_min[0] * scale + offset[0],
        level.bounds_min[1] * scale + offset[1],
        level.bounds_min[2] * scale + offset[2],
    ];
    level.bounds_max = [
        level.bounds_max[0] * scale + offset[0],
        level.bounds_max[1] * scale + offset[1],
        level.bounds_max[2] * scale + offset[2],
    ];
    level
}

/// Merge two observed levels into one support/BVH/page set. Extra geometry is
/// uniformly scaled and translated; material and lightmap indices are offset.
pub fn merge_levels(mut base: Q2Level, extra: Q2Level, offset: [f32; 3], scale: f32) -> Q2Level {
    let material_offset = base.materials.len() as u32;
    let lightmap_offset = if base.lighting.is_empty() {
        0u32
    } else {
        base.lighting.len().div_ceil(LIGHTMAP_BYTES) as u32
    };
    base.materials.extend(extra.materials);
    for mut triangle in extra.triangles {
        for point in &mut triangle.p {
            for axis in 0..3 {
                point[axis] = point[axis] * scale + offset[axis];
            }
        }
        triangle.material += material_offset;
        if let Some(block) = &mut triangle.lightmap {
            block.page += lightmap_offset;
        }
        base.triangles.push(triangle);
    }
    base.bounds_min = [
        base.bounds_min[0].min(extra.bounds_min[0] * scale + offset[0]),
        base.bounds_min[1].min(extra.bounds_min[1] * scale + offset[1]),
        base.bounds_min[2].min(extra.bounds_min[2] * scale + offset[2]),
    ];
    base.bounds_max = [
        base.bounds_max[0].max(extra.bounds_max[0] * scale + offset[0]),
        base.bounds_max[1].max(extra.bounds_max[1] * scale + offset[1]),
        base.bounds_max[2].max(extra.bounds_max[2] * scale + offset[2]),
    ];
    base.lighting.extend(extra.lighting);
    base.entities.push_str(&extra.entities);
    base.textures.extend(extra.textures);
    base
}

/// Remove triangles whose centroid lies inside a world-space box. This is an
/// observed opening cut, not invented geometry: the remaining triangles are
/// untouched.
pub fn cut_opening(mut level: Q2Level, min: [f32; 3], max: [f32; 3]) -> Q2Level {
    level.triangles.retain(|triangle| {
        let centroid = [
            (triangle.p[0][0] + triangle.p[1][0] + triangle.p[2][0]) / 3.0,
            (triangle.p[0][1] + triangle.p[1][1] + triangle.p[2][1]) / 3.0,
            (triangle.p[0][2] + triangle.p[1][2] + triangle.p[2][2]) / 3.0,
        ];
        !(0..3).all(|axis| centroid[axis] >= min[axis] && centroid[axis] <= max[axis])
    });
    level
}

#[cfg(test)]
mod producer_id_tests {
    use super::*;

    #[test]
    fn producer_vertex_ids_reach_the_observed_geometry() {
        let level = Q2Level {
            name: "ids".into(),
            triangles: vec![LevelTriangle {
                vertices: Some([5, 6, 7]),
                p: [[0.0, 0.0, 0.0], [64.0, 0.0, 0.0], [0.0, 64.0, 0.0]],
                uv: [[0.0; 2]; 3],
                normal: [0.0, 0.0, 1.0],
                material: 0,
                face: 0,
                lightmap: None,
                page: 0,
            }],
            materials: vec![crate::q2::LevelMaterial {
                texture: "fixture".into(),
                flags: 0,
                albedo: [0.5; 3],
                watery: false,
                sky: false,
            }],
            bounds_min: [0.0; 3],
            bounds_max: [64.0; 3],
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::new(),
            textures: std::collections::BTreeMap::new(),
        };
        let mut complex = FieldComplex::new(level).expect("complex");
        complex.update([32.0, 32.0, 32.0], [0.0, 0.0, -1.0], 64.0);
        complex.flush();
        let frame = complex.prepare([32.0, 32.0, 32.0]);
        let observed = complex.observed_geometry_pages(&frame);
        assert!(
            observed.vertex_indices.iter().any(|ids| *ids == [5, 6, 7]),
            "the producer's ids did not reach the observed geometry"
        );
    }
}

/// One boundary facet: a plane, optionally bounded to a rectangle in the
/// plane's canonical tangent frame. An unbounded facet spans the room; a
/// bounded one is an opening's lintel or jamb, not a mid-room ledge.
#[derive(Clone, Copy, Debug)]
pub struct FacetPlane {
    pub normal: [f32; 3],
    pub offset: f32,
    /// In-plane bounds `[umin, umax, vmin, vmax]`; `f32::INFINITY` is unbounded.
    pub bounds: [f32; 4],
}

impl FacetPlane {
    pub fn unbounded(normal: [f32; 3], offset: f32) -> Self {
        Self {
            normal,
            offset,
            bounds: [
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
            ],
        }
    }
}

fn facet_basis(normal: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let reference = if normal[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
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
    let u = unit(cross(normal, reference));
    let v = cross(normal, u);
    (u, v)
}

/// Clip a polygon to a facet's in-plane bounds (Sutherland–Hodgman, four
/// half-planes).
fn clip_to_bounds(polygon: Vec<[f32; 3]>, facet: &FacetPlane) -> Vec<[f32; 3]> {
    if facet.bounds.iter().any(|value| value.is_infinite()) {
        return polygon;
    }
    let (u, v) = facet_basis(facet.normal);
    let project = |point: [f32; 3]| -> [f32; 2] {
        [
            point[0] * u[0] + point[1] * u[1] + point[2] * u[2],
            point[0] * v[0] + point[1] * v[1] + point[2] * v[2],
        ]
    };
    let mut points: Vec<[f32; 3]> = polygon;
    for edge in 0..4 {
        // Edges are (u >= umin, u <= umax, v >= vmin, v <= vmax).
        let axis = edge / 2;
        let limit = facet.bounds[edge];
        let keep_above = edge == 0 || edge == 2;
        let mut clipped = Vec::new();
        for index in 0..points.len() {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            let pa = project(a)[axis];
            let pb = project(b)[axis];
            let inside = |value: f32| if keep_above { value >= limit } else { value <= limit };
            if inside(pa) {
                clipped.push(a);
            }
            if inside(pa) != inside(pb) {
                let t = (limit - pa) / (pb - pa);
                clipped.push([
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ]);
            }
        }
        points = clipped;
        if points.is_empty() {
            return Vec::new();
        }
    }
    points
}

/// The polygon a boundary plane cuts through the room box: the facet's
/// visible extent. Exact edge-plane intersections, ordered around the
/// centroid, so a generated oblique distinction can be triangulated into the
/// level's one triangle store.
pub fn plane_box_polygon(
    normal: [f32; 3],
    offset: f32,
    min: [f32; 3],
    max: [f32; 3],
) -> Vec<[f32; 3]> {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if length <= 1.0e-6 {
        return Vec::new();
    }
    let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
    let offset = offset / length;
    let mut points: Vec<[f32; 3]> = Vec::new();
    // The 12 box edges: vary one axis, fix the other two at either bound.
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for i in 0..2 {
            for j in 0..2 {
                let mut a = [0.0f32; 3];
                let mut b = [0.0f32; 3];
                a[axis] = min[axis];
                b[axis] = max[axis];
                a[u] = if i == 0 { min[u] } else { max[u] };
                b[u] = a[u];
                a[v] = if j == 0 { min[v] } else { max[v] };
                b[v] = a[v];
                let da = normal[0] * a[0] + normal[1] * a[1] + normal[2] * a[2] + offset;
                let db = normal[0] * b[0] + normal[1] * b[1] + normal[2] * b[2] + offset;
                if da == 0.0 && db == 0.0 {
                    points.push(a);
                    points.push(b);
                } else if da * db < 0.0 {
                    let t = da / (da - db);
                    points.push([
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                    ]);
                }
            }
        }
    }
    // Deduplicate and order around the centroid in the plane.
    points.dedup_by(|a, b| {
        (a[0] - b[0]).abs() < 1.0e-5 && (a[1] - b[1]).abs() < 1.0e-5 && (a[2] - b[2]).abs() < 1.0e-5
    });
    if points.len() < 3 {
        return Vec::new();
    }
    let centroid = points.iter().fold([0.0f32; 3], |sum, point| {
        [sum[0] + point[0], sum[1] + point[1], sum[2] + point[2]]
    });
    let centroid = [
        centroid[0] / points.len() as f32,
        centroid[1] / points.len() as f32,
        centroid[2] / points.len() as f32,
    ];
    let reference = if normal[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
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
    let basis_u = unit(cross(normal, reference));
    let basis_v = cross(normal, basis_u);
    points.sort_by(|a, b| {
        let angle = |point: &[f32; 3]| {
            let rel = [point[0] - centroid[0], point[1] - centroid[1], point[2] - centroid[2]];
            (rel[0] * basis_v[0] + rel[1] * basis_v[1] + rel[2] * basis_v[2])
                .atan2(rel[0] * basis_u[0] + rel[1] * basis_u[1] + rel[2] * basis_u[2])
        };
        angle(a).total_cmp(&angle(b))
    });
    points
}

/// Fan-triangulate a facet polygon into the level's triangle store.
pub fn facet_triangles(
    facets: &[FacetPlane],
    min: [f32; 3],
    max: [f32; 3],
) -> Vec<([f32; 3], [f32; 3], [f32; 3])> {
    let mut triangles = Vec::new();
    for facet in facets {
        let polygon = plane_box_polygon(facet.normal, facet.offset, min, max);
        let raw = polygon.len();
        let polygon = clip_to_bounds(polygon, facet);
        if std::env::var("RHEO_FACET_DEBUG").is_ok() {
            let (mut lx, mut hx) = (f32::INFINITY, f32::NEG_INFINITY);
            let (mut lz, mut hz) = (f32::INFINITY, f32::NEG_INFINITY);
            for point in &polygon {
                lx = lx.min(point[0]); hx = hx.max(point[0]);
                lz = lz.min(point[2]); hz = hz.max(point[2]);
            }
            eprintln!(
                "facet n [{:+.2},{:+.2},{:+.2}] d {:+.2} bounds {:?} raw {raw} clipped {} x [{lx:.2},{hx:.2}] z [{lz:.2},{hz:.2}]",
                facet.normal[0], facet.normal[1], facet.normal[2], facet.offset, facet.bounds, polygon.len()
            );
        }
        for index in 1..polygon.len().saturating_sub(1) {
            triangles.push((polygon[0], polygon[index], polygon[index + 1]));
        }
    }
    triangles
}


#[cfg(test)]
mod facet_geometry_tests {
    use super::*;

    #[test]
    fn a_plane_through_the_box_cuts_its_polygon() {
        let min = [-1.0, -1.0, -1.0];
        let max = [1.0, 1.0, 1.0];
        let axis = plane_box_polygon([0.0, 0.0, 1.0], 0.0, min, max);
        assert_eq!(axis.len(), 4);
        // A corner-to-corner diagonal cuts four edges; an offset diagonal
        // cuts more. The polygon is planar and convex, so a fan is exact.
        let diagonal = plane_box_polygon([1.0, 0.0, 1.0], 0.0, min, max);
        assert_eq!(diagonal.len(), 4);
        let oblique = plane_box_polygon([1.0, 0.0, 1.0], -0.5, min, max);
        assert!(oblique.len() >= 4, "polygon {}", oblique.len());
        let mut bounded = FacetPlane::unbounded([1.0, 0.0, 1.0], -0.5);
        bounded.bounds = [-0.2, 0.2, -0.1, 0.1];
        let triangles = facet_triangles(&[bounded], min, max);
        assert!(triangles.len() >= 2, "bounded {}", triangles.len());
        // Every vertex lies inside the facet's in-plane bounds: the clip
        // applies each half-plane to its own axis.
        let (u, v) = facet_basis(bounded.normal);
        for (a, b, c) in &triangles {
            for point in [a, b, c] {
                let pu = point[0] * u[0] + point[1] * u[1] + point[2] * u[2];
                let pv = point[0] * v[0] + point[1] * v[1] + point[2] * v[2];
                assert!(pu >= -0.2001 && pu <= 0.2001, "u {pu}");
                assert!(pv >= -0.1001 && pv <= 0.1001, "v {pv}");
            }
        }
    }
}
