//! The generated pavilion extension is one support: walls enclose, gates open.

use rheo_dzog_render::pavilion::{pavilion_family, pavilion_room, PavilionParams};

#[test]
fn generated_courts_extend_the_support_and_open_the_gate() {
    let params = PavilionParams::fitted().extended(2);
    let (room_min, _) = pavilion_room(&params);
    assert!(
        room_min[2] < -36.0,
        "the pack must reach both generated courts: {}",
        room_min[2]
    );
    let projection = pavilion_family(&params).expect("extended pavilion");
    let cell = |point: [f32; 3]| {
        let support = &projection.support;
        [
            ((point[0] - support.origin[0]) / support.cell).floor() as i32,
            ((point[1] - support.origin[1]) / support.cell).floor() as i32,
            ((point[2] - support.origin[2]) / support.cell).floor() as i32,
        ]
    };
    // The fitted far hedge opens into the first generated court.
    let gate = cell([0.0, params.floor + 0.1, params.court[1] + 0.17]);
    assert!(!projection.support.blocked(gate), "gate cell is sealed");
    // The mirrored second wall closes the pavilion's other long edge.
    let wall = cell([4.37, params.floor + 0.1, params.court[3] + 0.5]);
    assert!(projection.support.blocked(wall), "left wall cell is open");
    // The long walls are continuous; bay p-sets live in the material table.
    let wall_panels = projection
        .panels
        .iter()
        .filter(|panel| {
            panel.max[0] - panel.min[0] < 0.1
                && (((panel.min[0] + 1.475).abs() < 1.0e-3)
                    || ((panel.min[0] - 4.34).abs() < 1.0e-3))
        })
        .count();
    assert_eq!(wall_panels, 2, "wall panels: {wall_panels}");
}
