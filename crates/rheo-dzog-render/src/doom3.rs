//! Doom 3 `.proc` reader. The compiled world is a text model tree; it becomes
//! the same observed triangles, support, BVH, and pages as the Quake 2 path.
//!
//! Doom 3 has no baked lightmaps in `.proc`. The adapter therefore emits
//! geometry and materials only; the caller supplies its light rig. The format
//! is idTech4's `mapProcFile003` text output.

use std::collections::BTreeMap;

use crate::q2::{LevelLeaf, LevelMaterial, LevelTriangle, Q2Level, q2_to_y_up};

/// Parse a Doom 3 `.proc` file into the shared observed-level representation.
pub fn parse_proc(text: &str, name: &str) -> Result<Q2Level, String> {
    let mut lexer = Lexer::new(text);
    let header = lexer.next().ok_or("empty .proc")?;
    if header != "mapProcFile003" {
        return Err(format!("bad .proc header {header}"));
    }
    let mut triangles = Vec::new();
    let mut materials = Vec::new();
    let mut material_index = BTreeMap::new();
    let mut bounds_min = [f32::INFINITY; 3];
    let mut bounds_max = [f32::NEG_INFINITY; 3];
    while let Some(token) = lexer.next() {
        match token.as_str() {
            "model" | "shadowModel" => {
                let is_model = token == "model";
                lexer.expect("{")?;
                let _model_name = lexer.next().ok_or("model name")?;
                let surfaces = if is_model { lexer.parse_usize()? } else { 1 };
                if is_model {
                    for _ in 0..surfaces {
                        parse_surface(
                            &mut lexer,
                            &mut triangles,
                            &mut materials,
                            &mut material_index,
                            &mut bounds_min,
                            &mut bounds_max,
                        )?;
                    }
                } else {
                    skip_shadow_surface(&mut lexer)?;
                }
                lexer.expect("}")?;
            }
            "interAreaPortals" | "nodes" => skip_block(&mut lexer)?,
            other => return Err(format!("unexpected .proc token {other}")),
        }
    }
    if triangles.is_empty() {
        return Err("Doom 3 world has no surfaces".into());
    }
    Ok(Q2Level {
        name: name.to_string(),
        triangles,
        materials,
        bounds_min,
        bounds_max,
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::<LevelLeaf>::new(),
        textures: BTreeMap::new(),
    })
}

pub fn load_proc(path: impl AsRef<std::path::Path>, name: &str) -> Result<Q2Level, String> {
    let text = std::fs::read_to_string(path.as_ref())
        .map_err(|error| format!("read {}: {error}", path.as_ref().display()))?;
    parse_proc(&text, name)
}

fn parse_surface(
    lexer: &mut Lexer<'_>,
    triangles: &mut Vec<LevelTriangle>,
    materials: &mut Vec<LevelMaterial>,
    material_index: &mut BTreeMap<String, u32>,
    bounds_min: &mut [f32; 3],
    bounds_max: &mut [f32; 3],
) -> Result<(), String> {
    lexer.expect("{")?;
    let texture = lexer.next().ok_or("surface material")?;
    let vertex_count = lexer.parse_usize()?;
    let index_count = lexer.parse_usize()?;
    let material = *material_index.entry(texture.clone()).or_insert_with(|| {
        materials.push(LevelMaterial {
            texture: texture.clone(),
            flags: 0,
            albedo: doom3_albedo(&texture),
            watery: texture.contains("water") || texture.contains("slime"),
            sky: texture.contains("sky"),
        });
        materials.len() as u32 - 1
    });
    let mut positions = Vec::with_capacity(vertex_count);
    let mut texcoords = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    for _ in 0..vertex_count {
        lexer.expect("(")?;
        let values = lexer.parse_floats(8)?;
        lexer.expect(")")?;
        positions.push(q2_to_y_up([values[0], values[1], values[2]]));
        texcoords.push([values[3], values[4]]);
        let normal = q2_to_y_up([values[5], values[6], values[7]]);
        normals.push(normal);
    }
    let mut indices = Vec::with_capacity(index_count);
    for _ in 0..index_count {
        indices.push(lexer.parse_usize()?);
    }
    lexer.expect("}")?;
    if positions.is_empty() {
        return Ok(());
    }
    for index in 0..positions.len() {
        for axis in 0..3 {
            bounds_min[axis] = bounds_min[axis].min(positions[index][axis]);
            bounds_max[axis] = bounds_max[axis].max(positions[index][axis]);
        }
    }
    for triangle in indices.chunks_exact(3) {
        if triangle.iter().any(|&index| index >= positions.len()) {
            continue;
        }
        let p = [
            positions[triangle[0]],
            positions[triangle[1]],
            positions[triangle[2]],
        ];
        let uv = [
            texcoords[triangle[0]],
            texcoords[triangle[1]],
            texcoords[triangle[2]],
        ];
        let normal = normals[triangle[0]];
        if area(p) < 1.0e-6 {
            continue;
        }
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
    Ok(())
}

fn skip_shadow_surface(lexer: &mut Lexer<'_>) -> Result<(), String> {
    let _vertex_count = lexer.parse_usize()?;
    let _no_caps = lexer.parse_usize()?;
    let _no_front = lexer.parse_usize()?;
    let index_count = lexer.parse_usize()?;
    let _planes = lexer.parse_usize()?;
    for _ in 0.._vertex_count {
        lexer.expect("(")?;
        let _ = lexer.parse_floats(3)?;
        lexer.expect(")")?;
    }
    for _ in 0..index_count {
        let _ = lexer.parse_usize()?;
    }
    Ok(())
}

fn skip_block(lexer: &mut Lexer<'_>) -> Result<(), String> {
    lexer.expect("{")?;
    let mut depth = 1usize;
    while depth > 0 {
        let token = lexer.next().ok_or("unterminated .proc block")?;
        if token == "{" {
            depth += 1;
        } else if token == "}" {
            depth -= 1;
        }
    }
    Ok(())
}

fn doom3_albedo(material: &str) -> [f32; 3] {
    let name = material.to_ascii_lowercase();
    if name.contains("water") {
        [0.05, 0.10, 0.12]
    } else if name.contains("slime") {
        [0.08, 0.12, 0.04]
    } else if name.contains("rust") || name.contains("brown") {
        [0.22, 0.13, 0.08]
    } else if name.contains("light") || name.contains("emissive") {
        [0.8, 0.7, 0.5]
    } else if name.contains("metal") || name.contains("steel") {
        [0.18, 0.19, 0.20]
    } else if name.contains("floor") || name.contains("concrete") {
        [0.16, 0.15, 0.13]
    } else {
        [0.2, 0.19, 0.17]
    }
}

fn area(p: [[f32; 3]; 3]) -> f32 {
    let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    0.5 * (a[1] * b[2] - a[2] * b[1])
        .hypot(a[2] * b[0] - a[0] * b[2])
        .hypot(a[0] * b[1] - a[1] * b[0])
}

struct Lexer<'a> {
    tokens: Vec<String>,
    index: usize,
    _text: &'a str,
}

impl<'a> Lexer<'a> {
    fn new(text: &'a str) -> Self {
        let mut tokens = Vec::new();
        let mut current = String::new();
        let bytes = text.as_bytes();
        let mut index = 0usize;
        while index < bytes.len() {
            let byte = bytes[index] as char;
            if byte == '/' && index + 1 < bytes.len() && bytes[index + 1] == b'/' {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                continue;
            }
            if byte == '/' && index + 1 < bytes.len() && bytes[index + 1] == b'*' {
                index += 2;
                while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                {
                    index += 1;
                }
                index = (index + 2).min(bytes.len());
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                continue;
            }
            if byte.is_whitespace() {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                index += 1;
                continue;
            }
            if byte == '"' {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                index += 1;
                while index < bytes.len() && bytes[index] != b'"' {
                    current.push(bytes[index] as char);
                    index += 1;
                }
                index += 1;
                tokens.push(std::mem::take(&mut current));
                continue;
            }
            if "{}()".contains(byte) {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                tokens.push(byte.to_string());
                index += 1;
                continue;
            }
            current.push(byte);
            index += 1;
        }
        if !current.is_empty() {
            tokens.push(current);
        }
        Self {
            tokens,
            index: 0,
            _text: text,
        }
    }

    fn next(&mut self) -> Option<String> {
        let token = self.tokens.get(self.index)?.clone();
        self.index += 1;
        Some(token)
    }

    fn expect(&mut self, expected: &str) -> Result<(), String> {
        let token = self.next().ok_or("unexpected end of .proc")?;
        if token != expected {
            return Err(format!("expected {expected}, found {token}"));
        }
        Ok(())
    }

    fn parse_usize(&mut self) -> Result<usize, String> {
        self.next()
            .ok_or("missing integer")?
            .parse()
            .map_err(|_| "bad integer".into())
    }

    fn parse_floats(&mut self, count: usize) -> Result<Vec<f32>, String> {
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(
                self.next()
                    .ok_or("missing float")?
                    .parse()
                    .map_err(|_| "bad float".to_string())?,
            );
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_proc_surface() {
        let text = r#"
mapProcFile003

model { /* name = */ "corridor"
1
{
textures/base_wall/concrete
4
6
( 0 0 0 0 0 0 0 1 )
( 64 0 0 1 0 0 0 1 )
( 64 0 64 1 1 0 0 1 )
( 0 0 64 0 1 0 0 1 )
0 1 2 0 2 3
}
}
"#;
        let level = parse_proc(text, "corridor").expect("proc");
        assert_eq!(level.triangles.len(), 2);
        assert_eq!(level.materials.len(), 1);
        assert!(level.bounds_max[1] > 0.0);
    }
}

/// One Doom 3 map light from the `.map` entity text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doom3Light {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub radius: f32,
}

/// Player start and lights from the `.map` entity text. `.proc` carries no
/// entities; this is the observed authoring data next to the geometry.
#[derive(Clone, Debug, Default)]
pub struct Doom3MapInfo {
    pub player_start: Option<[f32; 3]>,
    pub player_angle: Option<f32>,
    pub lights: Vec<Doom3Light>,
    /// First `func_cameraview` and its resolved `target_null`, in renderer
    /// space. This is the map's own authored camera move.
    pub camera_path: Option<([f32; 3], [f32; 3])>,
}

pub fn parse_map_entities(text: &str) -> Doom3MapInfo {
    let mut info = Doom3MapInfo::default();
    let mut names: std::collections::BTreeMap<String, [f32; 3]> = std::collections::BTreeMap::new();
    let mut views: Vec<([f32; 3], String)> = Vec::new();
    for block in text.split('}') {
        let mut classname = None;
        let mut name = None;
        let mut target = None;
        let mut origin = None;
        let mut angle = None;
        let mut color = [1.0, 1.0, 1.0];
        let mut radius = 0.0f32;
        for line in block.lines() {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() < 4 {
                continue;
            }
            let key = parts[1];
            let value = parts[3];
            match key {
                "classname" => classname = Some(value),
                "name" => name = Some(value.to_string()),
                "target" => target = Some(value.to_string()),
                "origin" => {
                    let values = parse_floats(value);
                    if values.len() >= 3 {
                        origin = Some(q2_to_y_up([values[0], values[1], values[2]]));
                    }
                }
                "angle" => angle = parse_floats(value).first().copied(),
                "_color" => {
                    let values = parse_floats(value);
                    if values.len() >= 3 {
                        color = [values[0], values[1], values[2]];
                    }
                }
                "light_radius" => {
                    let values = parse_floats(value);
                    radius = values.iter().copied().fold(0.0, f32::max);
                }
                _ => {}
            }
        }
        if let (Some(name), Some(origin)) = (name.as_ref(), origin) {
            names.insert(name.clone(), origin);
        }
        match classname {
            Some("info_player_start") if origin.is_some() => {
                info.player_start = origin;
                info.player_angle = angle;
            }
            Some("light") if origin.is_some() && radius > 0.0 => {
                info.lights.push(Doom3Light {
                    position: origin.unwrap(),
                    color,
                    radius,
                });
            }
            Some("func_cameraview") => {
                if let (Some(origin), Some(target)) = (origin, target) {
                    views.push((origin, target));
                }
            }
            _ => {}
        }
    }
    info.camera_path = views.iter().find_map(|(origin, target)| {
        names
            .get(target)
            .copied()
            .map(|target_origin| (*origin, target_origin))
    });
    info
}

fn parse_floats(text: &str) -> Vec<f32> {
    text.split_whitespace()
        .filter_map(|value| value.parse().ok())
        .collect()
}

#[cfg(test)]
mod map_tests {
    use super::*;

    #[test]
    fn parses_player_start_and_a_light() {
        let text = r#"
// entity 1
{
"classname" "info_player_start"
"origin" "10 20 30"
"angle" "90"
}
{
"classname" "light"
"origin" "4 5 6"
"_color" "1 0.5 0.25"
"light_radius" "32 64 16"
}
"#;
        let info = parse_map_entities(text);
        assert_eq!(info.player_start, Some([10.0, 30.0, -20.0]));
        assert_eq!(info.player_angle, Some(90.0));
        assert_eq!(info.lights.len(), 1);
        assert_eq!(info.lights[0].radius, 64.0);
    }
}
