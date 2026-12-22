//! Two destructible outbuildings on the terrace outside the main hall.
//!
//! Both are authored from one `BuildingSpec`: closed box walls with a door
//! opening, plinth, overhanging roof, and chimney. Walls use the same
//! `WallStyle` + material records as the main hall so `MasonryBay` carves and
//! replaces them with zero-seam bricks, dust, and collapse.

use super::masonry::{BRICK_D, WallPlane, WallSpec, WallStyle};
use super::scene::outdoor_height_at;
use rheo_dzog_render::room::{Panel, PanelKind};

const WALL_T: f32 = BRICK_D;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildingSpec {
    pub name: &'static str,
    pub style: WallStyle,
    pub x0: f32,
    pub x1: f32,
    pub z0: f32,
    pub z1: f32,
    pub height: f32,
    /// Front doorway `(u0, u1, height above floor)` on the `z0` face.
    pub door: Option<(f32, f32, f32)>,
}

pub fn buildings() -> [BuildingSpec; 2] {
    [
        BuildingSpec {
            name: "west-brick-outbuilding",
            style: WallStyle::Brick,
            x0: -8.4,
            x1: -1.8,
            z0: 27.8,
            z1: 33.4,
            height: 2.8,
            door: Some((-5.7, -4.5, 2.15)),
        },
        BuildingSpec {
            name: "east-plaster-outbuilding",
            style: WallStyle::Plain,
            x0: 10.2,
            x1: 16.8,
            z0: 29.2,
            z1: 34.8,
            height: 2.6,
            door: Some((12.9, 14.1, 2.05)),
        },
    ]
}

fn ground_range(spec: &BuildingSpec) -> (f32, f32) {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for j in 0..5 {
        let z = spec.z0 + (spec.z1 - spec.z0) * j as f32 / 4.0;
        for i in 0..5 {
            let x = spec.x0 + (spec.x1 - spec.x0) * i as f32 / 4.0;
            let height = outdoor_height_at(x, z);
            min = min.min(height);
            max = max.max(height);
        }
    }
    (min, max)
}

/// Top of the foundation plinth; wall bases sit on this plane.
pub fn floor_height(spec: &BuildingSpec) -> f32 {
    ground_range(spec).1 + 0.03
}

fn wall_panel(style: WallStyle, min: [f32; 3], max: [f32; 3]) -> Panel {
    let mut panel = match style {
        WallStyle::Brick | WallStyle::ShellBrick => Panel::new(
            min,
            max,
            PanelKind::Brick,
            [0.42, 0.24, 0.16],
            [0.42, 0.24, 0.16],
            0.0,
        ),
        WallStyle::Plain => Panel::new(
            min,
            max,
            PanelKind::Plain,
            [0.18, 0.16, 0.14],
            [0.18, 0.16, 0.14],
            0.0,
        ),
    };
    panel.solid = true;
    panel
}

/// Static box panels for both outbuildings (walls with door openings, plinths,
/// roofs, chimneys).
pub fn panels() -> Vec<Panel> {
    let mut out = Vec::new();
    for spec in buildings() {
        let (ground_min, _) = ground_range(&spec);
        let base = floor_height(&spec);
        let top = base + spec.height;
        let plinth_bottom = ground_min.min(base) - 0.15;
        let mut plinth = Panel::new(
            [spec.x0 - 0.08, plinth_bottom, spec.z0 - 0.08],
            [spec.x1 + 0.08, base, spec.z1 + 0.08],
            PanelKind::Plain,
            [0.16, 0.15, 0.14],
            [0.16, 0.15, 0.14],
            0.0,
        );
        plinth.solid = true;
        out.push(plinth);
        match spec.door {
            Some((dx0, dx1, dh)) => {
                out.push(wall_panel(
                    spec.style,
                    [spec.x0, base, spec.z0],
                    [dx0, top, spec.z0 + WALL_T],
                ));
                out.push(wall_panel(
                    spec.style,
                    [dx1, base, spec.z0],
                    [spec.x1, top, spec.z0 + WALL_T],
                ));
                if top - (base + dh) > 0.05 {
                    out.push(wall_panel(
                        spec.style,
                        [dx0, base + dh, spec.z0],
                        [dx1, top, spec.z0 + WALL_T],
                    ));
                }
            }
            None => out.push(wall_panel(
                spec.style,
                [spec.x0, base, spec.z0],
                [spec.x1, top, spec.z0 + WALL_T],
            )),
        }
        out.push(wall_panel(
            spec.style,
            [spec.x0, base, spec.z1 - WALL_T],
            [spec.x1, top, spec.z1],
        ));
        out.push(wall_panel(
            spec.style,
            [spec.x0, base, spec.z0 + WALL_T],
            [spec.x0 + WALL_T, top, spec.z1 - WALL_T],
        ));
        out.push(wall_panel(
            spec.style,
            [spec.x1 - WALL_T, base, spec.z0 + WALL_T],
            [spec.x1, top, spec.z1 - WALL_T],
        ));
        let mut roof = Panel::new(
            [spec.x0 - 0.28, top, spec.z0 - 0.28],
            [spec.x1 + 0.28, top + 0.22, spec.z1 + 0.28],
            PanelKind::Plain,
            [0.15, 0.14, 0.13],
            [0.15, 0.14, 0.13],
            0.0,
        );
        roof.solid = true;
        out.push(roof);
        let cx1 = spec.x1 - 0.9;
        out.push(wall_panel(
            spec.style,
            [cx1 - 0.32, top + 0.22, spec.z1 - 1.4],
            [cx1 + 0.32, top + 1.15, spec.z1 - 0.76],
        ));
    }
    out
}

/// Carvable wall faces of both outbuildings, sharing the main hall's
/// `WallStyle` records for bricks, law classification, dust color, and collapse.
pub fn wall_specs() -> Vec<WallSpec> {
    let mut out = Vec::new();
    for spec in buildings() {
        let base = floor_height(&spec);
        let top = base + spec.height;
        let style = spec.style;
        let mut push_wall = |plane: WallPlane,
                             front: f32,
                             u0: f32,
                             u1: f32,
                             v0: f32,
                             v1: f32| {
            if u1 - u0 <= 0.05 || v1 - v0 <= 0.05 {
                return;
            }
            out.push(WallSpec {
                plane,
                front,
                inward: 1.0,
                depth: WALL_T,
                u0,
                u1,
                v0,
                v1,
                style,
                portal_cut: false,
            });
        };
        match spec.door {
            Some((dx0, dx1, dh)) => {
                push_wall(WallPlane::Z, spec.z0, spec.x0, dx0, base, top);
                push_wall(WallPlane::Z, spec.z0, dx1, spec.x1, base, top);
                push_wall(WallPlane::Z, spec.z0, dx0, dx1, base + dh, top);
            }
            None => push_wall(WallPlane::Z, spec.z0, spec.x0, spec.x1, base, top),
        }
        push_wall(
            WallPlane::Z,
            spec.z1 - WALL_T,
            spec.x0,
            spec.x1,
            base,
            top,
        );
        let u0 = spec.z0 + WALL_T;
        let u1 = spec.z1 - WALL_T;
        push_wall(WallPlane::X, spec.x0, u0, u1, base, top);
        push_wall(WallPlane::X, spec.x1 - WALL_T, u0, u1, base, top);
    }
    out
}

/// One front-wall strike target `(point, direction)` per outbuilding for
/// tests and scripted showcase shots.
pub fn strike_targets() -> [([f32; 3], [f32; 3]); 2] {
    let specs = buildings();
    let target = |spec: &BuildingSpec| -> ([f32; 3], [f32; 3]) {
        let base = floor_height(spec);
        let x = match spec.door {
            Some((dx0, _, _)) => 0.5 * (spec.x0 + dx0),
            None => 0.5 * (spec.x0 + spec.x1),
        };
        ([x, base + 1.35, spec.z0], [0.0, 0.0, 1.0])
    };
    [target(&specs[0]), target(&specs[1])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_outbuildings_are_closed_carvable_structures_outside_the_hall() {
        let specs = buildings();
        assert_eq!(specs.len(), 2);
        for spec in &specs {
            assert!(spec.z0 > 24.0, "outside the starting building");
            assert!(spec.x1 > spec.x0 && spec.z1 > spec.z0);
            assert!(spec.height > 2.0);
        }
        assert_ne!(specs[0].x0, specs[1].x0);
        let panels = panels();
        let walls = wall_specs();
        assert!(panels.len() >= 2 * 8);
        assert!(walls.len() >= 2 * 5);
        for panel in &panels {
            assert!(panel.solid);
            for axis in 0..3 {
                assert!(panel.min[axis] < panel.max[axis]);
            }
        }
        for wall in &walls {
            assert!(!wall.portal_cut);
            assert!(wall.u1 > wall.u0 && wall.v1 > wall.v0);
            let belongs = specs.iter().any(|spec| match wall.plane {
                WallPlane::Z => wall.front >= spec.z0 - 1.0e-3 && wall.front <= spec.z1,
                WallPlane::X => wall.front >= spec.x0 - 1.0e-3 && wall.front <= spec.x1,
            });
            assert!(belongs, "wall lies on a building footprint: {wall:?}");
        }
        // Both styles are represented so brick and plaster/drywall cleavage
        // laws are both testable outside.
        assert!(specs.iter().any(|s| s.style == WallStyle::Brick));
        assert!(specs.iter().any(|s| s.style == WallStyle::Plain));
        let targets = strike_targets();
        for (point, dir) in targets {
            assert!(point[2] > 24.0);
            assert_eq!(dir, [0.0, 0.0, 1.0]);
        }
    }
}
