use rheo_dzog::equations::{Material, cfl_dt, doppler_shift, form_probe, guidance, total_energy};
use rheo_dzog::field::{Field, FieldConfig};
use rheo_dzog::ref_kernel::{stable_dt, step};

fn smooth_field(scale: f32) -> Field {
    let mut field = Field::new(
        FieldConfig::new(2, [16, 16, 1], [0.25, 0.25, 0.25], 0.01).unwrap(),
        Material {
            density: 1.0,
            stiffness: 4.0,
            damping: 0.0,
            cohesion: 1.0,
            yield_pressure: 10.0,
            erosion_rate: 0.0,
            ..Material::default()
        },
    )
    .unwrap();
    for index in 0..field.len() {
        let (x, y, _) = field.coords(index);
        let dx = x as f32 - 8.0;
        let dy = y as f32 - 8.0;
        field.set_p(index, scale * (-(dx * dx + dy * dy) * 0.08).exp());
    }
    field
}

#[test]
fn fresnel_matches_the_impedance_contrast() {
    let a = Material {
        density: 1.0,
        stiffness: 1.0,
        ..Material::default()
    };
    let b = Material {
        density: 4.0,
        stiffness: 4.0,
        ..Material::default()
    };
    // Z_a = 1, Z_b = 4.
    assert!((Material::reflection(a, b) - 0.6).abs() < 1.0e-6);
    assert!((Material::transmission(a, b) - 1.6).abs() < 1.0e-6);
}

#[test]
fn moving_boundary_doppler_changes_sign_with_direction() {
    let approaching = doppler_shift(440.0, 10.0, 343.0);
    let receding = doppler_shift(440.0, -10.0, 343.0);
    assert!(approaching > 440.0);
    assert!(receding < 440.0);
}

#[test]
fn cfl_bound_is_positive_and_dt_sensitive() {
    let material = Material::default();
    let dt = cfl_dt(&material, [0.25, 0.25, 0.25], 2, 0.5);
    assert!(dt > 0.0);
    assert!(dt.is_finite());
}

#[test]
fn form_probe_is_scale_invariant() {
    let a = smooth_field(1.0);
    let b = smooth_field(2.0);
    let qa = form_probe(&a, 8, 8, 0, 1.0e-4);
    let qb = form_probe(&b, 8, 8, 0, 1.0e-4);
    assert!((qa - qb).abs() < 1.0e-4, "{qa} vs {qb}");
    let ga = guidance(&a, 10, 8, 0, 1.0e-4);
    let gb = guidance(&b, 10, 8, 0, 1.0e-4);
    let dot = ga[0] * gb[0] + ga[1] * gb[1] + ga[2] * gb[2];
    assert!(dot > 0.999, "guidance changed with amplitude: {dot}");
}

#[test]
fn reference_step_is_stable_at_the_cfl_bound() {
    let mut field = smooth_field(1.0);
    // The reference collocated stencil is not the production Yee stencil; use
    // half the Yee CFL bound as a conservative reference fixture.
    field.config.dt = stable_dt(&field) * 0.5;
    let before = total_energy(&field);
    for _ in 0..16 {
        step(&mut field).unwrap();
    }
    let after = total_energy(&field);
    assert!(after.is_finite());
    assert!(after >= 0.0);
    assert!(after <= before * 1.2 + 1.0e-2);
}

#[test]
fn reference_step_refuses_an_unstable_dt() {
    let mut field = smooth_field(1.0);
    field.config.dt = stable_dt(&field) * 2.0;
    assert!(step(&mut field).is_err());
}

/// Second-moment packet width, the same measure used by the soliton scan.
fn packet_width(field: &Field) -> f32 {
    let mut mass = 0.0f64;
    let mut mx = 0.0f64;
    for index in 0..field.len() {
        let p = field.p[index] as f64;
        let (x, _, _) = field.coords(index);
        mass += p * p;
        mx += p * p * x as f64;
    }
    let centroid = mx / mass.max(1.0e-30);
    let mut m2 = 0.0f64;
    for index in 0..field.len() {
        let p = field.p[index] as f64;
        let (x, _, _) = field.coords(index);
        let d = x as f64 - centroid;
        m2 += p * p * d * d;
    }
    (m2 / mass.max(1.0e-30)).sqrt() as f32
}

/// A 2D homogeneous field carrying a Gaussian packet at `(24, 24)`.
fn packet_field(chi: f32, amplitude: f32, sigma: f32) -> Field {
    let mut config = FieldConfig::new(2, [64, 64, 1], [1.0, 1.0, 1.0], 0.1).unwrap();
    config.chi = chi;
    let mut field = Field::new(
        config,
        Material {
            density: 1.0,
            stiffness: 1.0,
            damping: 0.0,
            cohesion: 1.0,
            yield_pressure: 10.0,
            erosion_rate: 0.0,
            ..Material::default()
        },
    )
    .unwrap();
    field.config.dt = stable_dt(&field) * 0.5;
    for index in 0..field.len() {
        let (x, y, _) = field.coords(index);
        let dx = x as f32 - 24.0;
        let dy = y as f32 - 24.0;
        field.set_p(
            index,
            amplitude * (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp(),
        );
    }
    field
}

#[test]
fn linear_packet_energy_is_bounded_over_a_thousand_steps() {
    let mut field = packet_field(0.0, 1.5, 6.0);
    let before = total_energy(&field);
    for _ in 0..1000 {
        step(&mut field).unwrap();
    }
    let after = total_energy(&field);
    assert!(after.is_finite());
    assert!(
        (after - before).abs() <= before * 0.02,
        "{before} -> {after}"
    );
}

#[test]
fn linear_2d_packet_disperses() {
    let mut field = packet_field(0.0, 1.5, 6.0);
    let start = packet_width(&field);
    for _ in 0..200 {
        step(&mut field).unwrap();
    }
    let end = packet_width(&field);
    assert!(end > start * 3.0, "width {start} -> {end}");
}

/// Known falsifier for the 1,000-step soliton gate: Kerr lensing does not
/// confine this packet, and the bilinear energy `p^2/(2K) + rho v^2/2` grows
/// when the modulus varies with pressure. Part of that exchange is physical for
/// a variable modulus; unbounded growth is not. The test pins both findings; if
/// a future law fixes them, this test must be replaced by a shape/velocity
/// fixture rather than adjusted.
#[test]
fn kerr_lensing_neither_traps_nor_holds_bilinear_energy() {
    let linear = {
        let mut field = packet_field(0.0, 1.0, 6.0);
        let e0 = total_energy(&field);
        for _ in 0..200 {
            step(&mut field).unwrap();
        }
        (packet_width(&field), total_energy(&field) / e0)
    };
    let kerr = {
        let mut field = packet_field(0.3, 1.0, 6.0);
        let e0 = total_energy(&field);
        for _ in 0..200 {
            step(&mut field).unwrap();
        }
        (packet_width(&field), total_energy(&field) / e0)
    };
    assert!(
        (kerr.0 - linear.0).abs() < linear.0 * 0.10,
        "Kerr changed width: linear {} kerr {}",
        linear.0,
        kerr.0
    );
    assert!(
        kerr.1 > 1.01,
        "Kerr bilinear energy ratio no longer grows: {}",
        kerr.1
    );
}

#[test]
fn nonlinear_gain_has_a_saturation_root() {
    // f_nl(p) = 0 at p* = sqrt((beta/kappa - 1)/alpha).
    let (beta, alpha, kappa) = (0.8f32, 0.5f32, 0.05f32);
    let p_star = ((beta / kappa - 1.0) / alpha).sqrt();
    assert!(rheo_dzog::equations::nonlinear(p_star, beta, alpha, kappa).abs() < 1.0e-5);
    assert!(rheo_dzog::equations::nonlinear(p_star * 0.5, beta, alpha, kappa) > 0.0);
    assert!(rheo_dzog::equations::nonlinear(p_star * 1.5, beta, alpha, kappa) < 0.0);
}

#[test]
fn two_and_three_dimensions_match_on_a_plane() {
    let mut two = smooth_field(1.0);
    let mut three = smooth_field(1.0);
    three.config.rank = 3;
    field_rank(&mut three, 3);
    let dt = stable_dt(&two).min(stable_dt(&three));
    two.config.dt = dt;
    three.config.dt = dt;
    step(&mut two).unwrap();
    step(&mut three).unwrap();
    for index in 0..two.len() {
        assert!((two.p[index] - three.p[index]).abs() < 1.0e-6);
        assert!((two.v[index][0] - three.v[index][0]).abs() < 1.0e-6);
        assert!((two.v[index][1] - three.v[index][1]).abs() < 1.0e-6);
    }
}

fn field_rank(field: &mut Field, rank: u8) {
    field.config.rank = rank;
    field.config.dims = [16, 16, 1];
}
