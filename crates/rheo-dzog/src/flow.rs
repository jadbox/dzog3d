//! One velocity field: charts of flow, buoyancy and drag.
//!
//! Fire, water and wind are states of the same continuum, not object types.
//! A chart declares a velocity over a box; shells, fragments and projectiles
//! sample it through the same active-set priority rule the renderer uses.

/// A box of moving medium. `velocity` is the medium's own motion; `drag`
/// couples a body to it; `buoyancy` is an upward acceleration (fire/steam).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowChart {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub velocity: [f32; 3],
    pub buoyancy: f32,
    pub drag: f32,
    pub priority: f32,
}

/// The one velocity field. Empty means still air.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VelocityField {
    pub charts: Vec<FlowChart>,
}

impl VelocityField {
    pub fn is_empty(&self) -> bool {
        self.charts.is_empty()
    }

    /// The active chart at a point: highest priority among the boxes that
    /// contain it. This is the same selection rule as the chart atlas, so a
    /// body and a light see the same flow.
    pub fn chart_at(&self, point: [f32; 3]) -> Option<&FlowChart> {
        self.charts
            .iter()
            .filter(|chart| {
                (0..3).all(|axis| {
                    point[axis] >= chart.min[axis] && point[axis] <= chart.max[axis]
                })
            })
            .max_by(|left, right| left.priority.total_cmp(&right.priority))
    }

    pub fn flow_at(&self, point: [f32; 3]) -> [f32; 3] {
        self.chart_at(point).map(|chart| chart.velocity).unwrap_or([0.0; 3])
    }

    /// One step of a body in the field: drag toward the medium velocity and
    /// buoyancy along +y. Returns the new velocity.
    pub fn advect(&self, point: [f32; 3], velocity: [f32; 3], dt: f32) -> [f32; 3] {
        let Some(chart) = self.chart_at(point) else {
            return velocity;
        };
        let mut next = velocity;
        for axis in 0..3 {
            next[axis] += (chart.velocity[axis] - velocity[axis])
                * chart.drag.clamp(0.0, 1.0)
                * dt;
        }
        next[1] += chart.buoyancy * dt;
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_active_chart_is_the_highest_priority_box() {
        let mut field = VelocityField::default();
        field.charts.push(FlowChart {
            min: [0.0; 3],
            max: [2.0; 3],
            velocity: [1.0, 0.0, 0.0],
            drag: 1.0,
            priority: 1.0,
            ..FlowChart::default()
        });
        field.charts.push(FlowChart {
            min: [1.0; 3],
            max: [3.0; 3],
            velocity: [0.0, 2.0, 0.0],
            drag: 1.0,
            priority: 2.0,
            ..FlowChart::default()
        });
        assert_eq!(field.flow_at([0.5; 3]), [1.0, 0.0, 0.0]);
        assert_eq!(field.flow_at([1.5; 3]), [0.0, 2.0, 0.0]);
        assert_eq!(field.flow_at([4.0; 3]), [0.0; 3]);
        let advected = VelocityField {
            charts: vec![FlowChart {
                min: [0.0; 3],
                max: [2.0; 3],
                velocity: [1.0, 0.0, 0.0],
                drag: 0.5,
                buoyancy: 2.0,
                priority: 1.0,
            }],
        }
        .advect([0.5; 3], [0.0; 3], 1.0);
        assert!((advected[0] - 0.5).abs() < 1.0e-6);
        assert!((advected[1] - 2.0).abs() < 1.0e-6);
    }
}
