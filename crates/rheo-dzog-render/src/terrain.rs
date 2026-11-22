//! WoW-like terrain adapter: a real SRTM heightfield becomes the same observed
//! triangles, support, BVH, and pages as the BSP paths.
//!
//! The tile is a 1° SRTM `.hgt` grid. A centred subregion is sampled to keep
//! the first path under the renderer's triangle cap; the sampler remains for
//! camera-height queries on the same observed field.

use std::collections::BTreeMap;

use crate::q2::{LevelLeaf, LevelMaterial, LevelTriangle, Q2Level};

#[derive(Clone, Debug)]
pub struct TerrainSampler {
    pub min: [f32; 2],
    pub spacing: f32,
    pub dims: usize,
    pub heights: Vec<f32>,
}

impl TerrainSampler {
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let u = ((x - self.min[0]) / self.spacing).clamp(0.0, (self.dims - 1) as f32);
        let v = ((z - self.min[1]) / self.spacing).clamp(0.0, (self.dims - 1) as f32);
        let x0 = u.floor() as usize;
        let z0 = v.floor() as usize;
        let x1 = (x0 + 1).min(self.dims - 1);
        let z1 = (z0 + 1).min(self.dims - 1);
        let fx = u - x0 as f32;
        let fz = v - z0 as f32;
        let h00 = self.heights[z0 * self.dims + x0];
        let h10 = self.heights[z0 * self.dims + x1];
        let h01 = self.heights[z1 * self.dims + x0];
        let h11 = self.heights[z1 * self.dims + x1];
        (h00 * (1.0 - fx) + h10 * fx) * (1.0 - fz) + (h01 * (1.0 - fx) + h11 * fx) * fz
    }
}

#[derive(Clone, Debug)]
pub struct TerrainChunk {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub tri_start: usize,
    pub tri_count: usize,
}

#[derive(Clone, Debug)]
pub struct TerrainLevel {
    pub level: Q2Level,
    pub sampler: TerrainSampler,
    pub chunks: Vec<TerrainChunk>,
}

impl TerrainLevel {
    /// Parse a big-endian SRTM `.hgt` square tile and sample a centred
    /// `region_metres` square at `grid`×`grid` vertices.
    pub fn from_hgt(
        bytes: &[u8],
        name: &str,
        grid: usize,
        region_metres: f32,
    ) -> Result<Self, String> {
        Self::from_hgt_chunked(bytes, name, grid, region_metres, 1)
    }

    /// Chunked terrain: each chunk is a contiguous triangle range; page
    /// assignment remains world-space, so chunk edges do not create a second
    /// active set.
    pub fn from_hgt_chunked(
        bytes: &[u8],
        name: &str,
        grid: usize,
        region_metres: f32,
        chunks_per_axis: usize,
    ) -> Result<Self, String> {
        if bytes.len() < 4 || bytes.len() % 2 != 0 {
            return Err("SRTM tile has an odd byte count".into());
        }
        let samples = ((bytes.len() / 2) as f64).sqrt() as usize;
        if samples * samples * 2 != bytes.len() {
            return Err("SRTM tile is not square".into());
        }
        let grid = grid.clamp(16, 256);
        let chunks = chunks_per_axis.clamp(1, 16);
        let chunk_cells = (grid - 1) / chunks;
        let grid = chunk_cells * chunks + 1;
        let tile_extent = 111_320.0f32;
        let spacing = region_metres / (grid - 1).max(1) as f32;
        let center = tile_extent * 0.5;
        let min_xz = [center - region_metres * 0.5, center - region_metres * 0.5];
        let mut heights = Vec::with_capacity(grid * grid);
        for z in 0..grid {
            for x in 0..grid {
                let tx = min_xz[0] + x as f32 * spacing;
                let tz = min_xz[1] + z as f32 * spacing;
                let u = (tx / tile_extent * (samples - 1) as f32).clamp(0.0, (samples - 1) as f32);
                let v = (tz / tile_extent * (samples - 1) as f32).clamp(0.0, (samples - 1) as f32);
                heights.push(sample_hgt(bytes, samples, u, v));
            }
        }
        let sampler = TerrainSampler {
            min: min_xz,
            spacing,
            dims: grid,
            heights: heights.clone(),
        };
        let materials = terrain_materials();
        let mut triangles = Vec::with_capacity((grid - 1) * (grid - 1) * 2);
        let mut terrain_chunks = Vec::with_capacity(chunks * chunks);
        let mut bounds_min = [f32::INFINITY; 3];
        let mut bounds_max = [f32::NEG_INFINITY; 3];
        for chunk_z in 0..chunks {
            for chunk_x in 0..chunks {
                let x_start = chunk_x * chunk_cells;
                let z_start = chunk_z * chunk_cells;
                let tri_start = triangles.len();
                let mut chunk_min = [f32::INFINITY; 3];
                let mut chunk_max = [f32::NEG_INFINITY; 3];
                for z in z_start..z_start + chunk_cells {
                    for x in x_start..x_start + chunk_cells {
                        let p00 = terrain_point(&sampler, x, z);
                        let p10 = terrain_point(&sampler, x + 1, z);
                        let p01 = terrain_point(&sampler, x, z + 1);
                        let p11 = terrain_point(&sampler, x + 1, z + 1);
                        for p in [p00, p10, p01, p11] {
                            for axis in 0..3 {
                                bounds_min[axis] = bounds_min[axis].min(p[axis]);
                                bounds_max[axis] = bounds_max[axis].max(p[axis]);
                                chunk_min[axis] = chunk_min[axis].min(p[axis]);
                                chunk_max[axis] = chunk_max[axis].max(p[axis]);
                            }
                        }
                        // One smooth normal per cell from the heightfield gradient:
                        // the two triangles shade with the surface, not the facet.
                        let normal = smooth_normal(&sampler, x, z);
                        for (p, uv) in [
                            ([p00, p10, p01], [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
                            ([p10, p11, p01], [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]),
                        ] {
                            let material =
                                terrain_material((p[0][1] + p[1][1] + p[2][1]) / 3.0, normal[1]);
                            triangles.push(LevelTriangle {
                                vertices: None,
                                p,
                                uv,
                                normal,
                                material,
                                face: triangles.len() as u32,
                                lightmap: None,
                                page: 0,
                            });
                        }
                    }
                }
                terrain_chunks.push(TerrainChunk {
                    min: chunk_min,
                    max: chunk_max,
                    tri_start,
                    tri_count: triangles.len() - tri_start,
                });
            }
        }
        let level = Q2Level {
            name: name.to_string(),
            triangles,
            materials,
            bounds_min,
            bounds_max,
            lighting: Vec::new(),
            entities: String::new(),
            leafs: Vec::<LevelLeaf>::new(),
            textures: BTreeMap::new(),
        };
        Ok(Self {
            level,
            sampler,
            chunks: terrain_chunks,
        })
    }
    /// Generic engine entry point: any height grid becomes chunked observed
    /// terrain. No game-format or SRTM dependency in the builder.
    pub fn from_heightfield(
        heights: Vec<f32>,
        dims: usize,
        min: [f32; 2],
        spacing: f32,
        name: &str,
        chunks_per_axis: usize,
    ) -> Result<Self, String> {
        if dims < 2 || heights.len() != dims * dims {
            return Err("heightfield dimensions do not match".into());
        }
        if !spacing.is_finite() || spacing <= 0.0 {
            return Err("heightfield spacing is invalid".into());
        }
        let chunks = chunks_per_axis.clamp(1, 16);
        let chunk_cells = (dims - 1) / chunks;
        if chunk_cells == 0 {
            return Err("heightfield is too small for the chunk count".into());
        }
        let used = chunk_cells * chunks + 1;
        let sampler = TerrainSampler {
            min,
            spacing,
            dims: used,
            heights: heights[..used * used].to_vec(),
        };
        let materials = terrain_materials();
        let mut triangles = Vec::with_capacity((used - 1) * (used - 1) * 2);
        let mut terrain_chunks = Vec::with_capacity(chunks * chunks);
        let mut bounds_min = [f32::INFINITY; 3];
        let mut bounds_max = [f32::NEG_INFINITY; 3];
        for chunk_z in 0..chunks {
            for chunk_x in 0..chunks {
                let x_start = chunk_x * chunk_cells;
                let z_start = chunk_z * chunk_cells;
                let tri_start = triangles.len();
                let mut chunk_min = [f32::INFINITY; 3];
                let mut chunk_max = [f32::NEG_INFINITY; 3];
                for z in z_start..z_start + chunk_cells {
                    for x in x_start..x_start + chunk_cells {
                        let p00 = terrain_point(&sampler, x, z);
                        let p10 = terrain_point(&sampler, x + 1, z);
                        let p01 = terrain_point(&sampler, x, z + 1);
                        let p11 = terrain_point(&sampler, x + 1, z + 1);
                        for p in [p00, p10, p01, p11] {
                            for axis in 0..3 {
                                bounds_min[axis] = bounds_min[axis].min(p[axis]);
                                bounds_max[axis] = bounds_max[axis].max(p[axis]);
                                chunk_min[axis] = chunk_min[axis].min(p[axis]);
                                chunk_max[axis] = chunk_max[axis].max(p[axis]);
                            }
                        }
                        for (p, uv) in [
                            ([p00, p10, p01], [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
                            ([p10, p11, p01], [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]),
                        ] {
                            let normal = face_normal(p);
                            let material =
                                terrain_material((p[0][1] + p[1][1] + p[2][1]) / 3.0, normal[1]);
                            triangles.push(LevelTriangle {
                                vertices: None,
                                p,
                                uv,
                                normal,
                                material,
                                face: triangles.len() as u32,
                                lightmap: None,
                                page: 0,
                            });
                        }
                    }
                }
                terrain_chunks.push(TerrainChunk {
                    min: chunk_min,
                    max: chunk_max,
                    tri_start,
                    tri_count: triangles.len() - tri_start,
                });
            }
        }
        Ok(Self {
            level: Q2Level {
                name: name.to_string(),
                triangles,
                materials,
                bounds_min,
                bounds_max,
                lighting: Vec::new(),
                entities: String::new(),
                leafs: Vec::<LevelLeaf>::new(),
                textures: BTreeMap::new(),
            },
            sampler,
            chunks: terrain_chunks,
        })
    }
}

fn sample_hgt(bytes: &[u8], samples: usize, u: f32, v: f32) -> f32 {
    let x0 = u.floor() as usize;
    let z0 = v.floor() as usize;
    let x1 = (x0 + 1).min(samples - 1);
    let z1 = (z0 + 1).min(samples - 1);
    let fx = u - x0 as f32;
    let fz = v - z0 as f32;
    let h00 = hgt_value(bytes, samples, x0, z0);
    let h10 = hgt_value(bytes, samples, x1, z0);
    let h01 = hgt_value(bytes, samples, x0, z1);
    let h11 = hgt_value(bytes, samples, x1, z1);
    (h00 * (1.0 - fx) + h10 * fx) * (1.0 - fz) + (h01 * (1.0 - fx) + h11 * fx) * fz
}

fn hgt_value(bytes: &[u8], samples: usize, x: usize, z: usize) -> f32 {
    let offset = (z * samples + x) * 2;
    let value = i16::from_be_bytes([bytes[offset], bytes[offset + 1]]);
    if value == -32768 { 0.0 } else { value as f32 }
}

/// Central-difference normal of the heightfield at a cell: smooth shading
/// without a per-vertex normal channel.
fn smooth_normal(sampler: &TerrainSampler, x: usize, z: usize) -> [f32; 3] {
    let (nx, nz) = (sampler.dims, sampler.dims);
    let xi = x.min(nx - 1);
    let zi = z.min(nz - 1);
    let left = terrain_point(sampler, xi.saturating_sub(1), zi);
    let right = terrain_point(sampler, (xi + 1).min(nx - 1), zi);
    let back = terrain_point(sampler, xi, zi.saturating_sub(1));
    let front = terrain_point(sampler, xi, (zi + 1).min(nz - 1));
    let dx = [right[0] - left[0], right[1] - left[1], right[2] - left[2]];
    let dz = [front[0] - back[0], front[1] - back[1], front[2] - back[2]];
    let n = [
        dx[1] * dz[2] - dx[2] * dz[1],
        dx[2] * dz[0] - dx[0] * dz[2],
        dx[0] * dz[1] - dx[1] * dz[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
    let mut normal = [-n[0] / l, -n[1] / l, -n[2] / l];
    if normal[1] < 0.0 {
        normal = normal.map(|v| -v);
    }
    normal
}

fn terrain_point(sampler: &TerrainSampler, x: usize, z: usize) -> [f32; 3] {
    [
        sampler.min[0] + x as f32 * sampler.spacing,
        sampler.heights[z * sampler.dims + x],
        sampler.min[1] + z as f32 * sampler.spacing,
    ]
}

fn face_normal(p: [[f32; 3]; 3]) -> [f32; 3] {
    let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let n = [
        -(a[1] * b[2] - a[2] * b[1]),
        -(a[2] * b[0] - a[0] * b[2]),
        -(a[0] * b[1] - a[1] * b[0]),
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
    [n[0] / len, n[1] / len, n[2] / len]
}

fn terrain_materials() -> Vec<LevelMaterial> {
    [
        ("terrain/grass", [0.30, 0.48, 0.16]),
        ("terrain/rock", [0.46, 0.41, 0.36]),
        ("terrain/snow", [0.92, 0.94, 0.98]),
        ("terrain/dirt", [0.42, 0.30, 0.16]),
    ]
    .into_iter()
    .map(|(texture, albedo)| LevelMaterial {
        texture: texture.into(),
        flags: 0,
        albedo,
        watery: false,
        sky: false,
    })
    .collect()
}

fn terrain_material(height: f32, up: f32) -> u32 {
    if height > 3300.0 {
        2
    } else if height > 2600.0 || up < 0.55 {
        1
    } else if height < 1000.0 {
        3
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_heightfield_builds_chunks() {
        let dims = 33;
        let mut heights = vec![0.0f32; dims * dims];
        for z in 0..dims {
            for x in 0..dims {
                heights[z * dims + x] =
                    (x as f32 * 0.2).sin() * 40.0 + (z as f32 * 0.13).cos() * 25.0;
            }
        }
        let terrain =
            TerrainLevel::from_heightfield(heights, dims, [-4000.0, -4000.0], 250.0, "field", 4)
                .expect("heightfield");
        assert_eq!(terrain.chunks.len(), 16);
        assert_eq!(terrain.level.triangles.len(), 32 * 32 * 2);
        assert!(terrain.sampler.height_at(0.0, 0.0).is_finite());
    }

    #[test]
    fn hgt_tile_becomes_observed_triangles() {
        let samples = 65usize;
        let mut bytes = vec![0u8; samples * samples * 2];
        for z in 0..samples {
            for x in 0..samples {
                let height = (x as i16 - 32) * 10 + (z as i16) * 2;
                let offset = (z * samples + x) * 2;
                bytes[offset..offset + 2].copy_from_slice(&height.to_be_bytes());
            }
        }
        let terrain = TerrainLevel::from_hgt(&bytes, "fixture", 32, 8000.0).expect("terrain");
        assert_eq!(terrain.level.triangles.len(), 31 * 31 * 2);
        assert_eq!(terrain.chunks.len(), 1);
        assert!(terrain.sampler.height_at(0.0, 0.0).is_finite());
        assert!(terrain.level.bounds_max[1] > terrain.level.bounds_min[1]);
    }
}
