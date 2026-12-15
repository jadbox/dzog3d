//! World-space observed-page projection for the reconstructed surface.
//!
//! A DMESH4 carries vertex colors, not page UVs. Instead of inventing a UV,
//! project each scene-frame vertex back through the registration versor into
//! every observed camera, depth-test it, and bake the bilinear page sample into
//! the vertex color. The result is the observed radiance in world space, with
//! no normal-derived UV streak.

use std::collections::BTreeMap;

use rheo_dzog::frame::FrameVersor;
use rheo_dzog::unfoldment::{FormSpec, SeedMesh};

use crate::evidence::{DepthView, ObservedView, camera_basis};

/// A 2D field appearance page projected onto a `FormSpec` plane's `(u, v)`
/// tangent basis directly from depth-agreeing observed video views.
#[derive(Clone, Debug)]
pub struct FormFieldPage {
    pub width: u32,
    pub height: u32,
    /// Row-major RGBA8 pixels. Alpha 255 = observed from video, alpha 254 =
    /// inferred fill from the plane's own observed texels.
    pub rgba: Vec<u8>,
    /// Fraction of texels backed by at least one depth-agreeing observed view.
    pub observed_fraction: f32,
}

/// Project a `FormSpec` plane onto observed `OBSV`/`DNSV` views to synthesize
/// a unified field appearance page (zero game-specific logic).
///
/// Observed texels take the median depth-agreeing RGB across views; occluded
/// texels (e.g. behind a masked viewmodel) are filled from the plane's own
/// observed texels via iterative 2D diffusion so the page is continuous.
pub fn project_form_page(
    form: &FormSpec,
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    frame: &FrameVersor,
    fallback_albedo: [f32; 3],
    texels: u32,
) -> FormFieldPage {
    let size = texels.max(4) as usize;
    let inverse = frame.inverse();
    let mut rgb = vec![fallback_albedo; size * size];
    let mut observed = vec![false; size * size];
    let mut obs_count = 0usize;

    for iy in 0..size {
        let sv = ((iy as f32 + 0.5) / size as f32) * 2.0 - 1.0;
        for ix in 0..size {
            let su = ((ix as f32 + 0.5) / size as f32) * 2.0 - 1.0;
            let world = [
                form.center[0]
                    + form.tangent_u[0] * (su * form.half_extent[0])
                    + form.tangent_v[0] * (sv * form.half_extent[1]),
                form.center[1]
                    + form.tangent_u[1] * (su * form.half_extent[0])
                    + form.tangent_v[1] * (sv * form.half_extent[1]),
                form.center[2]
                    + form.tangent_u[2] * (su * form.half_extent[0])
                    + form.tangent_v[2] * (sv * form.half_extent[1]),
            ];
            let point = inverse.apply_point(world);
            let mut samples: Vec<[f32; 3]> = Vec::new();
            for view in views {
                let Some(depth) = depths.get(&view.name) else {
                    continue;
                };
                let (forward, right, up) = camera_basis(view);
                let delta = [
                    point[0] - view.position[0],
                    point[1] - view.position[1],
                    point[2] - view.position[2],
                ];
                let z = delta[0] * forward[0] + delta[1] * forward[1] + delta[2] * forward[2];
                if z <= 0.2 || z >= 25.0 {
                    continue;
                }
                let tan_half = (0.5 * view.fov_deg.to_radians()).tan();
                let aspect = view.width as f32 / view.height as f32;
                let x = delta[0] * right[0] + delta[1] * right[1] + delta[2] * right[2];
                let y = delta[0] * up[0] + delta[1] * up[1] + delta[2] * up[2];
                let sx = x / (z * tan_half * aspect);
                let sy = y / (z * tan_half);
                let px = (sx * 0.5 + 0.5) * view.width as f32;
                let py = (0.5 - sy * 0.5) * view.height as f32;
                if px < 0.0 || py < 0.0 || px >= view.width as f32 || py >= view.height as f32 {
                    continue;
                }
                let dx = px * depth.width as f32 / view.width as f32;
                let dy = py * depth.height as f32 / view.height as f32;
                let measured = depth.at(dx as usize, dy as usize);
                if !measured.is_finite() || (measured - z).abs() > 0.45 {
                    continue;
                }
                if !pixel_observed(view, px, py) {
                    continue;
                }
                samples.push(sample_rgb(view, px, py));
            }
            if !samples.is_empty() {
                let mut med = [0.0f32; 3];
                for ch in 0..3 {
                    let mut vals: Vec<f32> = samples.iter().map(|s| s[ch]).collect();
                    vals.sort_unstable_by(f32::total_cmp);
                    med[ch] = vals[vals.len() / 2];
                }
                rgb[iy * size + ix] = med;
                observed[iy * size + ix] = true;
                obs_count += 1;
            }
        }
    }

    // Fill unobserved texels from observed neighbours on the same plane via
    // iterative 2D diffusion (periodic wrap so the page stays tileable).
    if obs_count > 0 && obs_count < size * size {
        let mut known = observed.clone();
        for _ in 0..24 {
            let mut next_rgb = rgb.clone();
            let mut next_known = known.clone();
            let mut changed = false;
            for y in 0..size {
                for x in 0..size {
                    let idx = y * size + x;
                    if known[idx] {
                        continue;
                    }
                    let mut acc = [0.0f32; 3];
                    let mut cnt = 0.0f32;
                    for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                        let nx = (x as isize + dx).rem_euclid(size as isize) as usize;
                        let ny = (y as isize + dy).rem_euclid(size as isize) as usize;
                        let nidx = ny * size + nx;
                        if known[nidx] {
                            for ch in 0..3 {
                                acc[ch] += rgb[nidx][ch];
                            }
                            cnt += 1.0;
                        }
                    }
                    if cnt > 0.0 {
                        for ch in 0..3 {
                            next_rgb[idx][ch] = acc[ch] / cnt;
                        }
                        next_known[idx] = true;
                        changed = true;
                    }
                }
            }
            rgb = next_rgb;
            known = next_known;
            if !changed {
                break;
            }
        }
    }

    let mut rgba = Vec::with_capacity(size * size * 4);
    for (idx, c) in rgb.iter().enumerate() {
        rgba.push((c[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((c[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((c[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push(if observed[idx] { 255 } else { 254 });
    }
    FormFieldPage {
        width: size as u32,
        height: size as u32,
        rgba,
        observed_fraction: obs_count as f32 / (size * size) as f32,
    }
}

/// Bake observed page colors into the mesh vertex colors.
///
/// `blend` weights the page against the seed material field: 1.0 is the page,
/// 0.0 keeps the material. Vertices outside every observed frustum or behind
/// the measured depth keep their material color.
pub fn bake_world_pages(
    mesh: &mut SeedMesh,
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    frame: &FrameVersor,
    blend: f32,
    min_views: usize,
) {
    let _ = bake_world_pages_mask(mesh, views, depths, frame, blend, min_views);
}

/// Bake observed page colors and return which vertices received observed
/// samples (for diffusion fill of masked/occluded vertices).
pub fn bake_world_pages_mask(
    mesh: &mut SeedMesh,
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    frame: &FrameVersor,
    blend: f32,
    min_views: usize,
) -> Vec<bool> {
    let inverse = frame.inverse();
    let blend = blend.clamp(0.0, 1.0);
    let mut observed = vec![false; mesh.positions.len()];
    for vertex in 0..mesh.positions.len() {
        let point = inverse.apply_point(mesh.positions[vertex]);
        let material = mesh.colors[vertex];
        let mut samples: Vec<[f32; 3]> = Vec::new();
        for view in views {
            let Some(depth) = depths.get(&view.name) else {
                continue;
            };
            let (forward, right, up) = camera_basis(view);
            let delta = [
                point[0] - view.position[0],
                point[1] - view.position[1],
                point[2] - view.position[2],
            ];
            let z = delta[0] * forward[0] + delta[1] * forward[1] + delta[2] * forward[2];
            if z <= 0.2 || z >= 20.0 {
                continue;
            }
            let tan_half = (0.5 * view.fov_deg.to_radians()).tan();
            let aspect = view.width as f32 / view.height as f32;
            let x = delta[0] * right[0] + delta[1] * right[1] + delta[2] * right[2];
            let y = delta[0] * up[0] + delta[1] * up[1] + delta[2] * up[2];
            let sx = x / (z * tan_half * aspect);
            let sy = y / (z * tan_half);
            let px = (sx * 0.5 + 0.5) * view.width as f32;
            let py = (0.5 - sy * 0.5) * view.height as f32;
            if px < 0.0 || py < 0.0 || px >= view.width as f32 || py >= view.height as f32 {
                continue;
            }
            let dx = px * depth.width as f32 / view.width as f32;
            let dy = py * depth.height as f32 / view.height as f32;
            let measured = depth.at(dx as usize, dy as usize);
            if !measured.is_finite() || (measured - z).abs() > 0.4 {
                continue;
            }
            if !pixel_observed(view, px, py) {
                continue;
            }
            samples.push(sample_rgb(view, px, py));
        }
        if samples.len() >= min_views.max(1) {
            let mut page = [0.0f32; 3];
            for axis in 0..3 {
                let mut values: Vec<f32> = samples.iter().map(|color| color[axis]).collect();
                values.sort_unstable_by(f32::total_cmp);
                page[axis] = values[values.len() / 2];
            }
            for axis in 0..3 {
                mesh.colors[vertex][axis] = page[axis] * blend + material[axis] * (1.0 - blend);
            }
            observed[vertex] = true;
        }
    }
    observed
}

/// Fill unobserved vertex colors by diffusion from observed neighbours on
/// the mesh graph (masked observer/actor regions behind the filled depth
/// surface keep a continuous world colour, never a hard grey hole).
pub fn diffuse_unobserved_colors(mesh: &mut SeedMesh, observed: &[bool], passes: usize) {
    if observed.len() != mesh.positions.len() || mesh.positions.is_empty() {
        return;
    }
    let mut adjacency: Vec<Vec<u32>> = vec![Vec::new(); mesh.positions.len()];
    for triangle in &mesh.indices {
        for (a, b) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[0]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[1]),
            (triangle[2], triangle[0]),
            (triangle[0], triangle[2]),
        ] {
            if let Some(list) = adjacency.get_mut(a as usize) {
                if !list.contains(&b) {
                    list.push(b);
                }
            }
        }
    }
    let mut known = observed.to_vec();
    for _ in 0..passes.max(1) {
        let mut next = mesh.colors.clone();
        let mut next_known = known.clone();
        let mut changed = false;
        for vertex in 0..mesh.positions.len() {
            if known[vertex] {
                continue;
            }
            let mut sum = [0.0f32; 3];
            let mut count = 0.0f32;
            for &neighbor in &adjacency[vertex] {
                let neighbor = neighbor as usize;
                if known[neighbor] {
                    for channel in 0..3 {
                        sum[channel] += mesh.colors[neighbor][channel];
                    }
                    count += 1.0;
                }
            }
            if count > 0.0 {
                for channel in 0..3 {
                    next[vertex][channel] = sum[channel] / count;
                }
                next_known[vertex] = true;
                changed = true;
            }
        }
        mesh.colors = next;
        known = next_known;
        if !changed {
            break;
        }
    }
}

fn pixel_observed(view: &ObservedView, px: f32, py: f32) -> bool {
    let width = view.width as usize;
    let height = view.height as usize;
    if view.alpha.len() != width * height || width == 0 || height == 0 {
        return true;
    }
    let x = px.clamp(0.0, width as f32 - 1.001) as usize;
    let y = py.clamp(0.0, height as f32 - 1.001) as usize;
    view.alpha[y * width + x] >= 128
}

fn sample_rgb(view: &ObservedView, px: f32, py: f32) -> [f32; 3] {
    let width = view.width as usize;
    let height = view.height as usize;
    if width == 0 || height == 0 || view.rgb.len() != width * height {
        return [0.5; 3];
    }
    let x = px.clamp(0.0, width as f32 - 1.001);
    let y = py.clamp(0.0, height as f32 - 1.001);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let mut color = [0.0f32; 3];
    for channel in 0..3 {
        let a = view.rgb[y0 * width + x0][channel] as f32 / 255.0;
        let b = view.rgb[y0 * width + x1][channel] as f32 / 255.0;
        let c = view.rgb[y1 * width + x0][channel] as f32 / 255.0;
        let d = view.rgb[y1 * width + x1][channel] as f32 / 255.0;
        color[channel] = (a * (1.0 - tx) + b * tx) * (1.0 - ty) + (c * (1.0 - tx) + d * tx) * ty;
    }
    [
        color[0].clamp(0.0, 0.8),
        color[1].clamp(0.0, 0.8),
        color[2].clamp(0.0, 0.8),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::frame::CameraPose;
    use rheo_dzog::unfoldment::SeedMesh;

    fn solid_view(color: [u8; 3]) -> Vec<u8> {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"OBSV");
        raw.extend_from_slice(&1u32.to_le_bytes());
        for value in [0.0f32, 0.0, 0.0, 0.0, 0.0, 64.0, 0.0] {
            raw.extend_from_slice(&value.to_le_bytes());
        }
        raw.extend_from_slice(&3u32.to_le_bytes());
        raw.extend_from_slice(b"v00");
        for value in [2u32, 2] {
            raw.extend_from_slice(&value.to_le_bytes());
        }
        let mut png = Vec::new();
        for _ in 0..4 {
            png.extend_from_slice(&color);
        }
        let encoded = crate::evidence::encode_png(&png, 2, 2).unwrap();
        raw.extend_from_slice(&(encoded.len() as u32).to_le_bytes());
        raw.extend_from_slice(&encoded);
        raw
    }

    fn depth_map() -> BTreeMap<String, DepthView> {
        let mut map = BTreeMap::new();
        map.insert(
            "v00".into(),
            DepthView {
                width: 2,
                height: 2,
                depth: vec![2.0; 4],
            },
        );
        map
    }

    #[test]
    fn centre_vertex_takes_the_page_color() {
        let view = crate::evidence::parse_obsv(&solid_view([200, 40, 20])).unwrap();
        let mut mesh = SeedMesh {
            positions: vec![[0.0, 0.0, 2.0]],
            normals: vec![[0.0, 0.0, -1.0]],
            colors: vec![[0.1, 0.1, 0.1]],
            indices: Vec::new(),
            inferred: Vec::new(),
        };
        bake_world_pages(
            &mut mesh,
            &view,
            &depth_map(),
            &FrameVersor::identity(),
            1.0,
            1,
        );
        assert!(mesh.colors[0][0] > 0.7);
        assert!(mesh.colors[0][1] < 0.3);
    }

    #[test]
    fn outside_vertex_keeps_material() {
        let view = crate::evidence::parse_obsv(&solid_view([200, 40, 20])).unwrap();
        let mut mesh = SeedMesh {
            positions: vec![[0.0, 0.0, -2.0]],
            normals: vec![[0.0, 0.0, -1.0]],
            colors: vec![[0.1, 0.1, 0.1]],
            indices: Vec::new(),
            inferred: Vec::new(),
        };
        bake_world_pages(
            &mut mesh,
            &view,
            &depth_map(),
            &FrameVersor::identity(),
            1.0,
            1,
        );
        assert_eq!(mesh.colors[0], [0.1, 0.1, 0.1]);
    }

    #[test]
    fn registration_is_undone_before_projection() {
        let view = crate::evidence::parse_obsv(&solid_view([200, 40, 20])).unwrap();
        let frame = FrameVersor::from_cameras(
            CameraPose::new([0.0; 3], 0.0, 0.0),
            CameraPose::new([1.0, 0.0, 0.0], 0.0, 0.0),
        );
        let mut mesh = SeedMesh {
            positions: vec![[1.0, 0.0, 2.0]],
            normals: vec![[0.0, 0.0, -1.0]],
            colors: vec![[0.1, 0.1, 0.1]],
            indices: Vec::new(),
            inferred: Vec::new(),
        };
        bake_world_pages(&mut mesh, &view, &depth_map(), &frame, 1.0, 1);
        assert!(mesh.colors[0][0] > 0.7);
    }
}
