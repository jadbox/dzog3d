//! The pavilion bay as a PGA motor orbit.
//!
//! The depth fit gives floor/wall/roof planes and post lines. A bay is the
//! same distinction transported by one motor; a colonnade is the orbit, and a
//! closed courtyard is a motor composition that returns. This is the
//! "similar differences" order from the book, expressed in `rheo-algebra`.

use rheo_algebra::pga::{Line3, Pga3, Plane3};

#[test]
fn floor_wall_roof_and_posts_are_one_pga_relation() {
    // Fitted from the DepthPro2 film-run cloud.
    let floor = Plane3::new([0.0, 1.0, 0.0], 1.365).expect("floor");
    let wall = Plane3::new([1.0, 0.0, 0.0], -1.475).expect("wall");
    let roof = Plane3::new([0.0, 1.0, 0.0], -2.288).expect("roof");

    // The wall/floor meet is the line the colonnade sits on.
    let edge = floor.meet(&wall).expect("wall/floor line");
    let direction = edge.direction();
    assert!(
        direction[2].abs() > 0.99,
        "edge should run along the path: {direction:?}"
    );

    // A post is a line from floor to roof at the fitted column seed.
    let post = Line3::through([-1.06, -1.365, -1.92], [-1.06, 2.288, -1.92])
        .expect("post");
    assert!((post.unit_direction()[1].abs() - 1.0).abs() < 1.0e-5);

    // One bay is a translator along the path; the next post is its sandwich.
    let bay = Pga3::translator([0.0, 0.0, -2.5]).expect("bay motor");
    let next = bay.transform_line(&post).expect("transported post");
    let base = post.closest_point([0.0, -1.365, 0.0]);
    let next_base = next.closest_point([0.0, -1.365, 0.0]);
    assert!((next_base[2] - (base[2] - 2.5)).abs() < 1.0e-3, "{next_base:?}");
    assert!((next.unit_direction()[1].abs() - 1.0).abs() < 1.0e-5);

    // Four bays close the courtyard loop; the inverse motor returns the post.
    let mut orbit = Pga3::translator([0.0, 0.0, 0.0]).expect("identity");
    for _ in 0..4 {
        orbit = orbit.geo_mul(&bay);
    }
    let far = orbit.transform_line(&post).expect("fourth bay");
    let home = Pga3::translator([0.0, 0.0, 10.0])
        .expect("inverse")
        .transform_line(&far)
        .expect("closed");
    let home_base = home.closest_point([0.0, -1.365, 0.0]);
    assert!((home_base[2] - base[2]).abs() < 1.0e-3, "{home_base:?}");
}
