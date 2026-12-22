//! Three destructible terrace material targets: corrugated metal sheet,
//! dielectric glass pane, and a load-bearing brick pillar.
//!
//! All three use the same `WallStyle`/`WallSpec`/`Panel` records as the hall
//! and outbuildings, so `MasonryBay` carves, cleaves, collapses, and re-enfolds
//! them through one material law.

use super::masonry::{WallPlane, WallSpec, WallStyle, wall_section};
use super::scene::outdoor_height_at;
use rheo_dzog::material::{MaterialForm, MaterialSection};
use rheo_dzog_render::room::{Panel, PanelKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TargetSpec {
    pub name: &'static str,
    pub style: WallStyle,
    /// Front (visible) face of the carvable wall along z.
    pub front: f32,
    /// Extrusion depth into +z.
    pub depth: f32,
    pub x0: f32,
    pub x1: f32,
    pub base: f32,
    pub height: f32,
    /// Strike point on the front face.
    pub strike: [f32; 3],
}

fn ground_top(x0: f32, x1: f32, z0: f32, z1: f32) -> f32 {
    let mut max = f32::NEG_INFINITY;
    for j in 0..3 {
        let z = z0 + (z1 - z0) * j as f32 / 2.0;
        for i in 0..3 {
            let x = x0 + (x1 - x0) * i as f32 / 2.0;
            max = max.max(outdoor_height_at(x, z));
        }
    }
    max + 0.03
}

fn target(
    name: &'static str,
    style: WallStyle,
    x0: f32,
    x1: f32,
    front: f32,
    depth: f32,
    height: f32,
    strike_x: f32,
    strike_height: f32,
) -> TargetSpec {
    let base = ground_top(x0, x1, front, front + depth);
    TargetSpec {
        name,
        style,
        front,
        depth,
        x0,
        x1,
        base,
        height,
        strike: [strike_x, base + strike_height, front],
    }
}

pub fn targets() -> [TargetSpec; 3] {
    let pillar_x = 4.45;
    let pillar_half = 0.33;
    [
        target(
            "metal-sheet",
            WallStyle::Metal,
            -0.95,
            0.55,
            27.45,
            0.06,
            2.0,
            -0.20,
            1.15,
        ),
        target(
            "glass-pane",
            WallStyle::Glass,
            1.35,
            2.85,
            27.55,
            0.06,
            1.75,
            2.10,
            1.05,
        ),
        target(
            "brick-pillar",
            WallStyle::Brick,
            pillar_x - pillar_half,
            pillar_x + pillar_half,
            27.45 - pillar_half,
            2.0 * pillar_half,
            1.9,
            pillar_x,
            0.55,
        ),
    ]
}

fn frame_bar(min: [f32; 3], max: [f32; 3]) -> Panel {
    let mut panel = Panel::new(
        min,
        max,
        PanelKind::Plain,
        [0.11, 0.12, 0.14],
        [0.06, 0.07, 0.08],
        0.0,
    );
    panel.material.metallic = 0.75;
    panel.material.roughness = 0.38;
    panel.solid = true;
    panel
}

pub fn panels() -> Vec<Panel> {
    let mut out = Vec::new();
    let list = targets();
    for t in &list {
        let section = wall_section(t.style);
        let mut panel = Panel::new(
            [t.x0, t.base, t.front],
            [t.x1, t.base + t.height, t.front + t.depth],
            PanelKind::Plain,
            section.albedo,
            section.accent,
            section.pattern_scale,
        );
        panel.material = section;
        panel.solid = true;
        out.push(panel);
        // Slim dark steel structural frame around the metal sheet and glass
        // pane so neither reads as a floating cutout, and cracked outer glass
        // wedges stay visibly framed after impact.
        let ft = 0.065;
        let z0 = t.front - 0.015;
        let z1 = t.front + t.depth + 0.015;
        match t.style {
            WallStyle::Metal => {
                out.push(frame_bar([t.x0 - ft, t.base, z0], [t.x0, t.base + t.height + 0.04, z1]));
                out.push(frame_bar([t.x1, t.base, z0], [t.x1 + ft, t.base + t.height + 0.04, z1]));
                out.push(frame_bar([t.x0 - ft, t.base - ft, z0 - 0.02], [t.x1 + ft, t.base, z1 + 0.02]));
            }
            WallStyle::Glass => {
                out.push(frame_bar([t.x0 - ft, t.base, z0], [t.x0, t.base + t.height + ft, z1]));
                out.push(frame_bar([t.x1, t.base, z0], [t.x1 + ft, t.base + t.height + ft, z1]));
                out.push(frame_bar([t.x0 - ft, t.base + t.height, z0], [t.x1 + ft, t.base + t.height + ft, z1]));
                out.push(frame_bar([t.x0 - ft, t.base - ft, z0 - 0.02], [t.x1 + ft, t.base, z1 + 0.02]));
            }
            _ => {}
        }
    }
    out
}

fn stone_section() -> MaterialSection {
    let mut section = Panel::new(
        [0.0; 3],
        [0.0; 3],
        PanelKind::Plain,
        [0.36, 0.32, 0.27],
        [0.21, 0.19, 0.16],
        0.0,
    )
    .material;
    section.roughness = 0.82;
    section.form = MaterialForm {
        kind: MaterialForm::NONE,
        depth: 0.35,
        scale: 2.6,
        anisotropy: 0.2,
    };
    section
}

/// Weathered stone stepping path from the terrace doorway across the yard to
/// the destruction targets — adds scale, leading lines, and cast shadows.
pub fn terrace_panels() -> Vec<Panel> {
    let section = stone_section();
    let slabs: [(f32, f32, f32, f32); 8] = [
        (5.90, 24.82, 1.30, 0.84),
        (5.22, 25.58, 1.08, 0.74),
        (4.40, 26.20, 1.00, 0.70),
        (3.52, 26.64, 1.06, 0.74),
        (2.62, 26.98, 0.94, 0.68),
        (1.58, 27.10, 0.84, 0.60),
        (3.46, 27.20, 0.88, 0.60),
        (-0.10, 27.04, 0.88, 0.60),
    ];
    slabs
        .iter()
        .map(|&(cx, cz, w, d)| {
            let (x0, x1) = (cx - w * 0.5, cx + w * 0.5);
            let (z0, z1) = (cz - d * 0.5, cz + d * 0.5);
            let mut hmin = f32::INFINITY;
            let mut hmax = f32::NEG_INFINITY;
            for &(sx, sz) in &[(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
                let h = outdoor_height_at(sx, sz);
                hmin = hmin.min(h);
                hmax = hmax.max(h);
            }
            let mut panel = Panel::new(
                [x0, hmin - 0.07, z0],
                [x1, hmax + 0.032, z1],
                PanelKind::Plain,
                section.albedo,
                section.accent,
                section.pattern_scale,
            );
            panel.material = section;
            panel.solid = true;
            panel
        })
        .collect()
}

/// Brick exterior veneer on the starting hall's north facade (skipping the
/// terrace doorway) with a stone base course, cornice, and door surround;
/// turns the flat backdrop into a finished building.
pub fn hall_facade_panels() -> Vec<Panel> {
    let mut brick = wall_section(WallStyle::Brick);
    brick.albedo = [0.31, 0.185, 0.135];
    brick.accent = [0.21, 0.12, 0.09];
    let stone = stone_section();
    let mut out = Vec::new();
    let mut push = |min: [f32; 3], max: [f32; 3], material: MaterialSection| {
        let mut panel = Panel::new(
            min,
            max,
            PanelKind::Brick,
            material.albedo,
            material.accent,
            material.pattern_scale,
        );
        panel.material = material;
        panel.solid = true;
        out.push(panel);
    };
    // Wall veneer around the terrace portal (`x = 5..7`, `y = 0..2.6`).
    let pieces: [(f32, f32, f32, f32); 3] = [
        (-8.0, 5.0, 0.0, 5.0),
        (5.0, 7.0, 2.6, 5.0),
        (7.0, 8.0, 0.0, 5.0),
    ];
    for &(x0, x1, y0, y1) in &pieces {
        push([x0, y0, 24.008], [x1, y1, 24.085], brick);
    }
    // Stone base course, cornice, and doorway surround.
    push([-8.04, 0.0, 24.008], [8.04, 0.44, 24.14], stone);
    push([-8.08, 4.68, 24.008], [8.08, 5.04, 24.18], stone);
    push([4.82, 0.0, 24.008], [5.02, 2.82, 24.15], stone);
    push([6.98, 0.0, 24.008], [7.18, 2.82, 24.15], stone);
    push([4.82, 2.60, 24.008], [7.18, 2.84, 24.15], stone);
    // Low terrace garden walls flanking the doorway add foreground depth.
    for (x0, x1) in [(-3.2, -1.0), (7.6, 9.8)] {
        push([x0, 0.0, 24.20], [x1, 0.58, 24.44], stone);
        push([x0 - 0.08, 0.58, 24.12], [x1 + 0.08, 0.72, 24.52], stone);
    }
    out
}

pub fn wall_specs() -> Vec<WallSpec> {
    targets()
        .iter()
        .map(|t| WallSpec {
            plane: WallPlane::Z,
            front: t.front,
            inward: 1.0,
            depth: t.depth,
            u0: t.x0,
            u1: t.x1,
            v0: t.base,
            v1: t.base + t.height,
            style: t.style,
            portal_cut: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_targets_are_closed_carvable_panels_outside_the_hall() {
        let targets = targets();
        let panels = panels();
        let walls = wall_specs();
        assert_eq!(targets.len(), 3);
        assert!(panels.len() >= 10, "targets include steel frame bars around metal & glass");
        assert_eq!(walls.len(), 3);
        assert_eq!(
            targets.iter().map(|t| t.style).collect::<Vec<_>>(),
            vec![WallStyle::Metal, WallStyle::Glass, WallStyle::Brick]
        );
        for (target, wall) in targets.iter().zip(&walls) {
            let panel = panels
                .iter()
                .find(|p| p.material == wall_section(target.style))
                .expect("target carvable panel");
            assert!(target.front > 26.0, "target outside the hall");
            assert!(target.base.is_finite() && target.height > 1.5);
            assert!(panel.solid);
            assert_eq!(wall.style, target.style);
            assert!(!wall.portal_cut);
            assert!(wall.u1 > wall.u0 && wall.v1 > wall.v0);
            assert!((wall.front - target.front).abs() < 1.0e-6);
            assert!((wall.depth - target.depth).abs() < 1.0e-6);
        }
        // Metal and glass carry the material fields their cleavage law reads.
        let metal = wall_section(WallStyle::Metal);
        assert!(metal.metallic > 0.5 && metal.form.kind == rheo_dzog::material::MaterialForm::CORRUGATED);
        let glass = wall_section(WallStyle::Glass);
        assert!(glass.transmission > 0.0 && glass.ior > 1.0);
    }
}
