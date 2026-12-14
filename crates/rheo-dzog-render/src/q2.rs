//! Quake 2 PAK/BSP reader: observed geometry for the production adapter.
//!
//! This module only reads the on-disk level. It does not shade, invent
//! geometry, or branch on a game mode. Faces become triangles with a material
//! and an optional lightmap block; support, surfels, and streaming live in
//! [`crate::level`].

use std::collections::BTreeMap;
use std::path::Path;

const LUMP_ENTITIES: usize = 0;
const LUMP_PLANES: usize = 1;
const LUMP_VERTEXES: usize = 2;
const LUMP_NODES: usize = 4;
const LUMP_TEXINFO: usize = 5;
const LUMP_FACES: usize = 6;
const LUMP_LIGHTING: usize = 7;
const LUMP_LEAFS: usize = 8;
const LUMP_LEAFFACES: usize = 9;
const LUMP_EDGES: usize = 11;
const LUMP_SURFEDGES: usize = 12;

const SURF_SKY: i32 = 0x4;
const SURF_WARP: i32 = 0x8;
const SURF_NODRAW: i32 = 0x80;

/// One file packed in a PAK archive.
#[derive(Clone, Debug)]
pub struct PakEntry {
    pub name: String,
    pub offset: usize,
    pub length: usize,
}

/// A Quake 2 PAK archive. Entry bytes are borrowed from the archive buffer.
#[derive(Clone, Debug)]
pub struct Pak {
    data: Vec<u8>,
    entries: BTreeMap<String, PakEntry>,
}

impl Pak {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let data = std::fs::read(path.as_ref())
            .map_err(|error| format!("read {}: {error}", path.as_ref().display()))?;
        Self::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self, String> {
        if data.len() < 12 || &data[0..4] != b"PACK" {
            return Err("not a Quake PAK archive".into());
        }
        let offset = le_i32(&data, 4)? as usize;
        let length = le_i32(&data, 8)? as usize;
        if offset
            .checked_add(length)
            .is_none_or(|end| end > data.len())
            || length % 64 != 0
        {
            return Err("PAK directory is outside the archive".into());
        }
        let mut entries = BTreeMap::new();
        for index in 0..length / 64 {
            let base = offset + index * 64;
            let name = read_cstr(&data[base..base + 56]);
            let entry_offset = le_i32(&data, base + 56)? as usize;
            let entry_length = le_i32(&data, base + 60)? as usize;
            if entry_offset
                .checked_add(entry_length)
                .is_none_or(|end| end > data.len())
            {
                return Err(format!("PAK entry {name} is outside the archive"));
            }
            entries.insert(
                name.clone(),
                PakEntry {
                    name,
                    offset: entry_offset,
                    length: entry_length,
                },
            );
        }
        Ok(Self { data, entries })
    }

    pub fn entries(&self) -> impl Iterator<Item = &PakEntry> {
        self.entries.values()
    }

    pub fn read(&self, name: &str) -> Option<&[u8]> {
        let entry = self.entries.get(name)?;
        Some(&self.data[entry.offset..entry.offset + entry.length])
    }
}

/// Material derived from a BSP `texinfo` entry.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelMaterial {
    pub texture: String,
    pub flags: i32,
    /// Linear 0..1 mean colour sampled from the WAL mip.
    pub albedo: [f32; 3],
    pub watery: bool,
    pub sky: bool,
}

impl LevelMaterial {
    /// The one material record for this observed surface. Water keeps the
    /// observed albedo but takes the water boundary relation; other surfaces
    /// use the observed albedo with neutral defaults.
    pub fn section(&self) -> crate::material::MaterialSection {
        if self.watery {
            crate::material::MaterialSection {
                albedo: self.albedo,
                pattern: 5,
                ..crate::material::water_section()
            }
        } else {
            crate::material::MaterialSection {
                albedo: self.albedo,
                ..crate::material::MaterialSection::default()
            }
        }
    }
}

/// One observed triangle. `uv` is in texture units, not normalized.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelTriangle {
    /// The producer's own corner ids, when the section publishes them.
    pub vertices: Option<[u32; 3]>,
    pub p: [[f32; 3]; 3],
    pub uv: [[f32; 2]; 3],
    pub normal: [f32; 3],
    pub material: u32,
    pub face: u32,
    pub lightmap: Option<LightmapBlock>,
    pub page: u32,
}

/// One face's lightmap block inside the BSP lighting lump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightmapBlock {
    pub offset: usize,
    pub width: usize,
    pub height: usize,
    pub min_uv: [f32; 2],
    /// 128×128 lightmap page containing the block.
    pub page: u32,
    /// Top-left sample of the block inside the page.
    pub base: [u32; 2],
}

/// One WAL texture decoded to mip 0. `rgba` is tightly packed.
#[derive(Clone, Debug)]
pub struct WalTexture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Parsed observed level geometry. This is the adapter's output, not a second
/// world: everything downstream consumes these triangles and their support.
#[derive(Clone, Debug)]
pub struct Q2Level {
    pub name: String,
    pub triangles: Vec<LevelTriangle>,
    pub materials: Vec<LevelMaterial>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub lighting: Vec<u8>,
    pub entities: String,
    pub leafs: Vec<LevelLeaf>,
    pub textures: BTreeMap<String, WalTexture>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelLeaf {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub contents: i32,
}

impl Q2Level {
    pub fn load_pak(pak_path: impl AsRef<Path>, map: &str) -> Result<Self, String> {
        let pak = Pak::open(pak_path)?;
        let name = if map.contains('/') || map.ends_with(".bsp") {
            map.to_string()
        } else {
            format!("maps/{map}.bsp")
        };
        let bytes = pak
            .read(&name)
            .ok_or_else(|| format!("{name} is not in the PAK"))?;
        let mut level = Self::from_bsp_with_pak(bytes, Some(&pak))?;
        level.name = name;
        let palette = pak
            .read("pics/colormap.pcx")
            .and_then(pcx_palette)
            .unwrap_or_else(|| vec![255u8; 768]);
        for material in &mut level.materials {
            let entry = format!("textures/{}.wal", material.texture);
            if let Some(bytes) = pak.read(&entry)
                && let Some(texture) = wal_texture(bytes, &palette)
            {
                material.albedo = mean_albedo(&texture);
                level.textures.insert(material.texture.clone(), texture);
            }
        }
        Ok(level)
    }

    pub fn from_bsp(data: &[u8]) -> Result<Self, String> {
        Self::from_bsp_with_pak(data, None)
    }

    fn from_bsp_with_pak(data: &[u8], _pak: Option<&Pak>) -> Result<Self, String> {
        if data.len() < 8 + 19 * 8 || &data[0..4] != b"IBSP" {
            return Err("not a Quake 2 BSP".into());
        }
        let version = le_i32(data, 4)?;
        if version != 38 {
            return Err(format!("BSP version {version}, expected 38"));
        }
        let lump = |index: usize| -> Result<&[u8], String> {
            let offset = le_i32(data, 8 + index * 8)? as usize;
            let length = le_i32(data, 12 + index * 8)? as usize;
            if offset
                .checked_add(length)
                .is_none_or(|end| end > data.len())
            {
                return Err(format!("BSP lump {index} is outside the file"));
            }
            Ok(&data[offset..offset + length])
        };
        let planes = lump(LUMP_PLANES)?;
        let vertices = lump(LUMP_VERTEXES)?;
        let texinfo = lump(LUMP_TEXINFO)?;
        let faces = lump(LUMP_FACES)?;
        let light = lump(LUMP_LIGHTING)?;
        let edges = lump(LUMP_EDGES)?;
        let surfedges = lump(LUMP_SURFEDGES)?;
        let leaf_data = lump(LUMP_LEAFS)?;
        let entities = String::from_utf8_lossy(lump(LUMP_ENTITIES)?).into_owned();
        // Touch the lumps the streaming adapter will use; their presence is a
        // format check even when the first renderer only needs faces.
        let _ = lump(LUMP_NODES)?;
        let _ = lump(LUMP_LEAFFACES)?;

        let vertex_size = 12;
        let plane_size = 20;
        let texinfo_size = 76;
        let face_size = 20;
        let edge_size = 4;
        let surfedge_size = 4;
        if vertices.len() % vertex_size != 0
            || planes.len() % plane_size != 0
            || texinfo.len() % texinfo_size != 0
            || faces.len() % face_size != 0
            || edges.len() % edge_size != 0
            || surfedges.len() % surfedge_size != 0
            || leaf_data.len() % 28 != 0
        {
            return Err("BSP lump has a partial record".into());
        }
        let vertex_count = vertices.len() / vertex_size;
        let plane_count = planes.len() / plane_size;
        let texinfo_count = texinfo.len() / texinfo_size;
        let edge_lump_count = edges.len() / edge_size;
        let surfedge_count = surfedges.len() / surfedge_size;

        let mut positions = Vec::with_capacity(vertex_count);
        for index in 0..vertex_count {
            let base = index * vertex_size;
            positions.push([
                le_f32(vertices, base)?,
                le_f32(vertices, base + 4)?,
                le_f32(vertices, base + 8)?,
            ]);
        }
        let mut infos = Vec::with_capacity(texinfo_count);
        for index in 0..texinfo_count {
            let base = index * texinfo_size;
            let s = [
                le_f32(texinfo, base)?,
                le_f32(texinfo, base + 4)?,
                le_f32(texinfo, base + 8)?,
                le_f32(texinfo, base + 12)?,
            ];
            let t = [
                le_f32(texinfo, base + 16)?,
                le_f32(texinfo, base + 20)?,
                le_f32(texinfo, base + 24)?,
                le_f32(texinfo, base + 28)?,
            ];
            let flags = le_i32(texinfo, base + 32)?;
            let texture = read_cstr(&texinfo[base + 40..base + 72]);
            infos.push((s, t, flags, texture));
        }
        let mut materials = Vec::new();
        let mut material_index = BTreeMap::new();
        let mut triangles = Vec::new();
        let mut bounds_min = [f32::INFINITY; 3];
        let mut bounds_max = [f32::NEG_INFINITY; 3];

        let mut next_vertex = 0u32;

        for face_index in 0..faces.len() / face_size {
            let base = face_index * face_size;
            let planenum = le_u16(faces, base)? as usize;
            let side = le_u16(faces, base + 2)?;
            let first_edge = le_i32(faces, base + 4)?;
            let face_edges = le_u16(faces, base + 8)? as usize;
            let tex = le_u16(faces, base + 10)? as usize;
            let lightofs = le_i32(faces, base + 16)?;
            if face_edges < 3 || planenum >= plane_count || tex >= texinfo_count {
                continue;
            }
            let plane_base = planenum * plane_size;
            let mut normal = [
                le_f32(planes, plane_base)?,
                le_f32(planes, plane_base + 4)?,
                le_f32(planes, plane_base + 8)?,
            ];
            if side != 0 {
                normal = [-normal[0], -normal[1], -normal[2]];
            }
            // Quake is Z-up; the renderer and support field are Y-up.
            normal = [normal[0], normal[2], -normal[1]];
            let (s_vec, t_vec, flags, texture) = &infos[tex];
            if invisible_material(texture, *flags) {
                continue;
            }
            let albedo = [0.45, 0.42, 0.38];
            let material = *material_index.entry(texture.clone()).or_insert_with(|| {
                materials.push(LevelMaterial {
                    texture: texture.clone(),
                    flags: *flags,
                    albedo,
                    watery: flags & SURF_WARP != 0,
                    sky: flags & SURF_SKY != 0,
                });
                materials.len() as u32 - 1
            });
            let mut face_positions = Vec::with_capacity(face_edges);
            let mut face_uvs = Vec::with_capacity(face_edges);
            let mut face_light_uv = Vec::with_capacity(face_edges);
            let mut valid = true;
            for corner in 0..face_edges {
                let surfedge = first_edge as isize + corner as isize;
                if surfedge < 0 || surfedge as usize >= surfedge_count {
                    valid = false;
                    break;
                }
                let edge = le_i32(surfedges, surfedge as usize * surfedge_size)?;
                let vertex_index = if edge >= 0 {
                    let edge_index = edge as usize;
                    if edge_index >= edge_lump_count {
                        valid = false;
                        break;
                    }
                    le_u16(edges, edge_index * edge_size)?
                } else {
                    let edge_index = (-edge) as usize;
                    if edge_index >= edge_lump_count {
                        valid = false;
                        break;
                    }
                    le_u16(edges, edge_index * edge_size + 2)?
                } as usize;
                if vertex_index >= vertex_count {
                    valid = false;
                    break;
                }
                let p = positions[vertex_index];
                let s = dot3(*s_vec, p) + s_vec[3];
                let t = dot3(*t_vec, p) + t_vec[3];
                face_positions.push(p);
                face_uvs.push([s, t]);
                face_light_uv.push([s / 16.0, t / 16.0]);
            }
            if !valid {
                continue;
            }
            let lightmap = face_lightmap(face_light_uv.as_slice(), lightofs, light.len());
            // The producer publishes its own corner ids: one vertex set per
            // BSP face fan, so adjacent triangles share ids without a downstream
            // position weld. Separate faces stay separate props.
            let vertex_base = next_vertex;
            next_vertex = next_vertex.saturating_add(face_positions.len() as u32);
            for triangle in 1..face_positions.len() - 1 {
                let p = [
                    q2_to_y_up(face_positions[0]),
                    q2_to_y_up(face_positions[triangle]),
                    q2_to_y_up(face_positions[triangle + 1]),
                ];
                let uv = [face_uvs[0], face_uvs[triangle], face_uvs[triangle + 1]];
                if triangle_area(p) < 1.0e-6 {
                    continue;
                }
                for point in p {
                    for axis in 0..3 {
                        bounds_min[axis] = bounds_min[axis].min(point[axis]);
                        bounds_max[axis] = bounds_max[axis].max(point[axis]);
                    }
                }
                triangles.push(LevelTriangle {
                    vertices: Some([
                        vertex_base,
                        vertex_base + triangle as u32,
                        vertex_base + triangle as u32 + 1,
                    ]),
                    p,
                    uv,
                    normal,
                    material,
                    face: face_index as u32,
                    lightmap,
                    page: 0,
                });
            }
        }
        if triangles.is_empty() {
            return Err("BSP has no usable faces".into());
        }
        if !bounds_min.iter().all(|value| value.is_finite())
            || !bounds_max.iter().all(|value| value.is_finite())
        {
            return Err("BSP bounds are not finite".into());
        }
        let mut leafs = Vec::new();
        for index in 0..leaf_data.len() / 28 {
            let base = index * 28;
            let min = [
                le_i16(leaf_data, base + 12)? as f32,
                le_i16(leaf_data, base + 14)? as f32,
                le_i16(leaf_data, base + 16)? as f32,
            ];
            let max = [
                le_i16(leaf_data, base + 18)? as f32,
                le_i16(leaf_data, base + 20)? as f32,
                le_i16(leaf_data, base + 22)? as f32,
            ];
            leafs.push(LevelLeaf {
                contents: le_i32(leaf_data, base)?,
                min: q2_to_y_up(min),
                max: q2_to_y_up(max),
            });
        }
        Ok(Self {
            name: String::new(),
            triangles,
            materials,
            bounds_min,
            bounds_max,
            lighting: light.to_vec(),
            entities,
            leafs,
            textures: BTreeMap::new(),
        })
    }
}

fn invisible_material(texture: &str, flags: i32) -> bool {
    if flags & SURF_NODRAW != 0 {
        return true;
    }
    let name = texture.to_ascii_lowercase();
    ["trigger", "clip", "hint", "skip", "areaportal", "nodraw"]
        .iter()
        .any(|needle| name.contains(needle))
}

pub fn q2_to_y_up(point: [f32; 3]) -> [f32; 3] {
    [point[0], point[2], -point[1]]
}

fn face_lightmap(uv: &[[f32; 2]], lightofs: i32, lighting_len: usize) -> Option<LightmapBlock> {
    if lightofs < 0 || uv.is_empty() {
        return None;
    }
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for point in uv {
        for axis in 0..2 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let mins = [min[0].floor(), min[1].floor()];
    let maxs = [max[0].ceil(), max[1].ceil()];
    let width = (maxs[0] - mins[0] + 1.0).max(1.0) as usize;
    let height = (maxs[1] - mins[1] + 1.0).max(1.0) as usize;
    let offset = lightofs as usize;
    let end = offset
        .checked_add(width * height * 3)
        .filter(|end| *end <= lighting_len)?;
    let _ = end;
    let page_samples = 128 * 128;
    let sample = offset / 3;
    Some(LightmapBlock {
        offset,
        width,
        height,
        min_uv: mins,
        page: (sample / page_samples) as u32,
        base: [
            (sample % page_samples % 128) as u32,
            (sample % page_samples / 128) as u32,
        ],
    })
}

/// Read the WAL mip-0 mean colour. Missing textures fall back to a neutral
/// concrete tone; the adapter never invents a texture name.
fn pcx_palette(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 769 || bytes[bytes.len() - 769] != 0x0c {
        return None;
    }
    Some(bytes[bytes.len() - 768..].to_vec())
}

fn mean_albedo(texture: &WalTexture) -> [f32; 3] {
    let count = texture.width * texture.height;
    let stride = (count / 4096).max(1);
    let mut sum = [0u64; 3];
    let mut sampled = 0u64;
    for index in (0..count).step_by(stride) {
        let pixel = index * 4;
        for channel in 0..3 {
            sum[channel] += u64::from(texture.rgba[pixel + channel]);
        }
        sampled += 1;
    }
    if sampled == 0 {
        return [0.45, 0.42, 0.38];
    }
    [
        sum[0] as f32 / sampled as f32 / 255.0,
        sum[1] as f32 / sampled as f32 / 255.0,
        sum[2] as f32 / sampled as f32 / 255.0,
    ]
}

fn wal_texture(bytes: &[u8], palette: &[u8]) -> Option<WalTexture> {
    if bytes.len() < 100 {
        return None;
    }
    let width = le_i32(bytes, 32).ok()? as usize;
    let height = le_i32(bytes, 36).ok()? as usize;
    let offset = le_i32(bytes, 40).ok()? as usize;
    let count = width.checked_mul(height)?;
    if width == 0 || height == 0 || offset + count > bytes.len() || palette.len() < 768 {
        return None;
    }
    let mut rgba = vec![255u8; count * 4];
    let pixels = &bytes[offset..offset + count];
    for (index, &pixel) in pixels.iter().enumerate() {
        let entry = pixel as usize * 3;
        rgba[index * 4] = palette[entry];
        rgba[index * 4 + 1] = palette[entry + 1];
        rgba[index * 4 + 2] = palette[entry + 2];
    }
    Some(WalTexture {
        width,
        height,
        rgba,
    })
}

fn triangle_area(p: [[f32; 3]; 3]) -> f32 {
    let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    0.5 * (a[1] * b[2] - a[2] * b[1])
        .hypot(a[2] * b[0] - a[0] * b[2])
        .hypot(a[0] * b[1] - a[1] * b[0])
}

fn dot3(a: [f32; 4], p: [f32; 3]) -> f32 {
    a[0] * p[0] + a[1] * p[1] + a[2] * p[2]
}

fn read_cstr(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn le_i16(bytes: &[u8], offset: usize) -> Result<i16, String> {
    bytes
        .get(offset..offset + 2)
        .map(|slice| i16::from_le_bytes([slice[0], slice[1]]))
        .ok_or_else(|| "BSP read out of bounds".into())
}

fn le_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    bytes
        .get(offset..offset + 2)
        .map(|slice| u16::from_le_bytes([slice[0], slice[1]]))
        .ok_or_else(|| "BSP read out of bounds".into())
}

fn le_i32(bytes: &[u8], offset: usize) -> Result<i32, String> {
    bytes
        .get(offset..offset + 4)
        .map(|slice| i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        .ok_or_else(|| "BSP read out of bounds".into())
}

fn le_f32(bytes: &[u8], offset: usize) -> Result<f32, String> {
    bytes
        .get(offset..offset + 4)
        .map(|slice| f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        .ok_or_else(|| "BSP read out of bounds".into())
}
