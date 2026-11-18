use rheo_dzog::{GpeConfig, GpeField, GpeIntegrator};

/// Golden digest for the fixture below: 2D saturable soliton after relaxation,
/// boosted by 0.2, then 1,000 RK4 steps at dt = 0.02.
const GOLDEN: u64 = 0x948d_b525_a07a_7e31;

fn fixture() -> GpeField {
    let mut config = GpeConfig::new([64, 64, 1], [0.5, 0.5, 0.5], 0.02, 1.0).unwrap();
    config.sigma = 1.0;
    let mut field = GpeField::new(config).unwrap();
    for index in 0..field.len() {
        let (x, y, _) = field.coords(index);
        let dx = x as f32 * 0.5 - 16.0;
        let dy = y as f32 * 0.5 - 16.0;
        let r2 = dx * dx + dy * dy;
        field.re[index] = (1.0 - r2 / 16.0).max(0.0) * 0.5;
        field.im[index] = 0.0;
    }
    let mut integrator = GpeIntegrator::new(field.len());
    integrator.relax_normalized(&mut field, 20.0, 3000).unwrap();
    field
}

#[test]
fn long_horizon_preserves_invariants_and_golden_digest() {
    let mut field = fixture();
    field.boost([0.2, 0.0, 0.0]);
    let width_x0 = field.width(0);
    let width_y0 = field.width(1);
    let centroid0 = field.centroid(0);
    let norm0 = field.norm();
    let energy0 = field.energy();
    let mut integrator = GpeIntegrator::new(field.len());
    for _ in 0..1000 {
        integrator.step(&mut field).unwrap();
    }
    let velocity = (field.centroid(0) - centroid0) / (1000.0 * field.config.dt);
    let digest = field.digest();
    println!(
        "long horizon: width x {width_x0:.3}->{:.3} y {width_y0:.3}->{:.3}, \
         velocity {velocity:.3}, norm drift {:.1e}, energy {energy0:.6}->{:.6}, digest {digest:016x}",
        field.width(0),
        field.width(1),
        field.norm() / norm0 - 1.0,
        field.energy()
    );
    assert!(
        (field.width(0) / width_x0 - 1.0).abs() < 0.05,
        "x width drift"
    );
    assert!(
        (field.width(1) / width_y0 - 1.0).abs() < 0.05,
        "y width drift"
    );
    assert!((velocity - 0.2).abs() < 0.02, "velocity {velocity}");
    assert!((field.norm() / norm0 - 1.0).abs() < 1.0e-5, "norm drift");
    assert!(
        (field.energy() - energy0).abs() < 1.0e-3 * (energy0.abs() + 1.0),
        "energy drift"
    );
    assert_eq!(digest, GOLDEN, "golden digest changed");
}
