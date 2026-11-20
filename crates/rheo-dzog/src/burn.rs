//! A burning residual as an emissive source.
//!
//! A burning cell is not a light type. It is a residual that the appearance
//! relation projects to emission, and an emissive patch of area becomes a source
//! by the same law a candle's boundary already uses. This module derives the
//! pure source list; the renderer converts it to its own light record, so no
//! channel ever learns the renderer's types.

use crate::appearance::{project, AppearanceLaw};
use crate::heat::{Channel, ChannelField};

/// One derived source: where the burn is, what it emits, and how strongly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurnSource {
    /// Cell centre in world space.
    pub position: [f32; 3],
    /// Emitted colour at the residual.
    pub color: [f32; 3],
    /// Emitted radiance, before the renderer's area and gain terms.
    pub emission: f32,
    /// One cell face's area in m².
    pub area: f32,
}

/// Derive a source per burning cell. A cold cell yields nothing, so a scene
/// with no heat costs nothing and adds no lights.
pub fn derive_sources(
    field: &ChannelField,
    law: AppearanceLaw,
    floor: f32,
) -> Vec<BurnSource> {
    let [nx, ny, nz] = field.dims;
    let cell_area = field.cell * field.cell;
    let mut sources = Vec::new();
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let cell = [x, y, z];
                let residual = field.get(Channel::Heat, cell);
                if residual <= floor {
                    continue;
                }
                let appearance = project(residual, law);
                let emission =
                    (appearance.emission[0] + appearance.emission[1] + appearance.emission[2])
                        / 3.0;
                if emission <= 0.0 {
                    continue;
                }
                sources.push(BurnSource {
                    position: [
                        field.origin[0] + (x as f32 + 0.5) * field.cell,
                        field.origin[1] + (y as f32 + 0.5) * field.cell,
                        field.origin[2] + (z as f32 + 0.5) * field.cell,
                    ],
                    color: appearance.emission,
                    emission,
                    area: cell_area,
                });
            }
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> ChannelField {
        ChannelField::new([4, 4, 4], [0.0; 3], 0.5).unwrap()
    }

    fn law() -> AppearanceLaw {
        AppearanceLaw::heat([2.0, 0.8, 0.2], [1.0; 3])
    }

    #[test]
    fn a_cold_field_has_no_sources() {
        let field = field();
        assert!(derive_sources(&field, law(), 0.05).is_empty());
    }

    #[test]
    fn a_burning_cell_is_one_source_at_its_centre() {
        let mut field = field();
        field.set(Channel::Heat, [1, 2, 3], 1.0);
        let sources = derive_sources(&field, law(), 0.05);
        assert_eq!(sources.len(), 1);
        let source = sources[0];
        assert_eq!(source.position, [0.75, 1.25, 1.75]);
        assert!(source.emission > 0.0);
        assert!((source.area - 0.25).abs() < 1.0e-6, "one cell face");
        assert!(source.color[0] > source.color[1], "the law's hue");
    }

    #[test]
    fn the_source_scales_with_the_residual() {
        let mut warm = field();
        warm.set(Channel::Heat, [2, 2, 2], 0.4);
        let mut hot = field();
        hot.set(Channel::Heat, [2, 2, 2], 1.0);
        let warm = derive_sources(&warm, law(), 0.05);
        let hot = derive_sources(&hot, law(), 0.05);
        assert_eq!(warm.len(), 1);
        assert!(hot[0].emission > warm[0].emission);
    }

    #[test]
    fn several_burning_cells_are_several_sources() {
        let mut field = field();
        field.set(Channel::Heat, [0, 0, 0], 0.8);
        field.set(Channel::Heat, [3, 3, 3], 0.9);
        assert_eq!(derive_sources(&field, law(), 0.05).len(), 2);
    }

    #[test]
    fn the_floor_decides_what_counts_as_burning() {
        let mut field = field();
        field.set(Channel::Heat, [1, 1, 1], 0.3);
        assert!(derive_sources(&field, law(), 0.5).is_empty());
        assert_eq!(derive_sources(&field, law(), 0.05).len(), 1);
    }
}
