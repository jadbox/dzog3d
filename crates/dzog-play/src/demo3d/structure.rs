//! Demo adapter mapping renderer `Panel`s onto the engine structure law.
//!
//! The active-information law itself lives in `rheo_dzog::structure_field`;
//! this module only supplies the demo's plinth filter and panel-to-member
//! mapping so `demo3d` and ZogCraft share one authority.

use rheo_dzog::structure_field::{StructuralMember, StructureField as EngineField};
use rheo_dzog_render::room::Panel;

pub use rheo_dzog::structure_field::{StructureState, active_information_q};

/// Demo-facing wrapper over the engine structure law, keeping the historical
/// panel-index API used by `demo3d`.
#[derive(Clone, Debug, Default)]
pub struct StructureField {
    inner: EngineField,
}

fn is_plinth(panel: &Panel) -> bool {
    let sx = panel.max[0] - panel.min[0];
    let sy = panel.max[1] - panel.min[1];
    let sz = panel.max[2] - panel.min[2];
    // Wide, low slabs with default `form.depth == 0.0` are grounded
    // foundation plinths (roofs carry `WallStyle::Roof` with `form.depth > 0`).
    sy <= 1.2
        && sx >= 2.0
        && sz >= 2.0
        && panel.material.pattern == 2
        && panel.material.form.depth <= 0.0
}

impl StructureField {
    /// Discover connected structural components from solid panels (skipping
    /// foundation plinths) and solve each component's intact baseline amplitude.
    pub fn from_panels(panels: &[Panel]) -> Self {
        let members: Vec<StructuralMember> = panels
            .iter()
            .enumerate()
            .filter(|(_, p)| p.solid && !is_plinth(p))
            .map(|(source_index, p)| StructuralMember {
                min: p.min,
                max: p.max,
                material: p.material,
                source_index,
            })
            .collect();
        Self {
            inner: EngineField::from_members(&members),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn evaluate(&self, voids: &[([f32; 3], [f32; 3])]) -> Vec<StructureState> {
        self.inner.evaluate(voids)
    }

    pub fn mark_collapsed(&mut self, id: usize) {
        self.inner.mark_collapsed(id);
    }

    pub fn is_panel_collapsed(&self, panel_index: usize) -> bool {
        self.inner.is_member_collapsed(panel_index)
    }

    pub fn is_member_collapsed(&self, source_index: usize) -> bool {
        self.inner.is_member_collapsed(source_index)
    }

    pub fn collapsed_panel_indices(&self) -> Vec<usize> {
        self.inner.collapsed_member_indices()
    }

    pub fn collapsed_member_indices(&self) -> Vec<usize> {
        self.inner.collapsed_member_indices()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo3d::outbuildings;

    #[test]
    fn implicate_field_detects_outbuilding_compromise_and_tilt_direction() {
        let panels = outbuildings::panels();
        let field = StructureField::from_panels(&panels);
        assert_eq!(field.evaluate(&[]).len(), 2, "two outbuildings discovered automatically");

        let intact = field.evaluate(&[]);
        for state in &intact {
            assert!((state.anchor_ratio - 1.0).abs() < 1.0e-4);
            assert!((state.support_ratio - 1.0).abs() < 1.0e-4);
            assert!(!state.compromised);
        }

        // One small breach stresses near the hole without collapsing the building.
        let west = &outbuildings::buildings()[0];
        let base_w = outbuildings::floor_height(west);
        let small = [
            ([west.x0 + 0.5, base_w + 0.4, west.z0 - 0.1], [west.x0 + 1.1, base_w + 1.0, west.z0 + 0.4]),
            ([west.x0 + 0.5, base_w + 0.4, west.z0 - 0.1], [west.x0 + 1.1, base_w + 1.0, west.z0 + 0.4]),
        ];
        let partial = field.evaluate(&small);
        assert!(!partial[0].compromised, "small hole must not drop the whole building");
        assert!(partial[0].peak_q > 0.0, "active information spikes at the breach");
        assert!(!partial[1].stressed, "east building remains calm and isolated");

        // Blasting out the front wall + west side base compromises support and
        // tilts guidance (-grad R) forward/west toward the blown-out corner.
        let mut voids = Vec::new();
        for x in 0..8 {
            let fx = west.x0 + x as f32 * 0.45;
            for y in 0..5 {
                let fy = base_w + y as f32 * 0.35;
                for _ in 0..2 {
                    voids.push(([fx, fy, west.z0 - 0.08], [fx + 0.42, fy + 0.30, west.z0 + 0.32]));
                }
            }
        }
        for z in 0..6 {
            let fz = west.z0 + z as f32 * 0.45;
            for y in 0..5 {
                let fy = base_w + y as f32 * 0.35;
                for _ in 0..2 {
                    voids.push(([west.x0 - 0.08, fy, fz], [west.x0 + 0.32, fy + 0.30, fz + 0.42]));
                }
            }
        }
        let failing = field.evaluate(&voids);
        assert!(
            failing[0].compromised,
            "severing front+side foundation compromises building: anchor={} support={} roof={} corner={}",
            failing[0].anchor_ratio, failing[0].support_ratio, failing[0].roof_support, failing[0].corner_support
        );
        assert!(
            failing[0].tilt_dir[2] < 0.0,
            "roof/upper guidance should tilt toward the missing front wall (-z): {:?}",
            failing[0].tilt_dir
        );
        assert!(!failing[1].compromised, "untouched east building stays standing");
    }
}
