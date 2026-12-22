use orbital_engine::harmonics::Basis;
use orbital_engine::hydrogen::{energy, HydrogenRadial, HARTREE_EV};
use orbital_engine::isosurface::build_isosurface;
use orbital_engine::orbital::Orbital;
use orbital_engine::sampling::sample_cloud;
use orbital_engine::validation::{hydrogen_level_error, radial_orthonormality_error};

#[test]
fn energy_levels_follow_the_rydberg_formula() {
    assert!((energy(1, 1.0) * HARTREE_EV + 13.605_693).abs() < 1e-5);
    assert_eq!(energy(2, 2.0), energy(1, 1.0));
    assert!(hydrogen_level_error(5).unwrap() < 1e-8);
}

#[test]
fn ground_state_matches_the_closed_form() {
    let state = HydrogenRadial::new(1, 0, 3.0).unwrap();
    for r in [0.0f64, 0.1, 0.5, 2.0] {
        assert!((state.value(r) - 2.0 * 27f64.sqrt() * (-3.0 * r).exp()).abs() < 1e-13);
    }
}

#[test]
fn radial_functions_are_orthonormal() {
    assert!(radial_orthonormality_error(8).unwrap() < 1e-12);
}

#[test]
fn virial_moment_is_charge_over_n_squared() {
    for (n, l) in [(1, 0), (3, 1), (6, 5)] {
        let state = HydrogenRadial::new(n, l, 2.0).unwrap();
        assert!((state.moment(-1, &state) - 2.0 / f64::from(n * n)).abs() < 1e-12);
    }
}

#[test]
fn sampled_cloud_reproduces_the_mean_radius_and_the_angular_shape() {
    for (n, l, m) in [(1, 0, 0), (2, 1, 0), (4, 2, -1), (6, 3, 2)] {
        for basis in [Basis::Real, Basis::Complex] {
            let orbital = Orbital::hydrogen(n, l, m, 1.0, basis).unwrap();
            let cloud = sample_cloud(&orbital, 200_000, 11).unwrap();
            let expected = HydrogenRadial::new(n, l, 1.0).unwrap().mean_radius();
            assert!((cloud.mean_radius() / expected - 1.0).abs() < 0.005, "{n}{l}{m}");
            let (lf, mf) = (f64::from(l), f64::from(m));
            let squared_cosine = if l == 0 {
                1.0 / 3.0
            } else {
                (2.0 * lf * (lf + 1.0) - 2.0 * mf * mf - 1.0) / ((2.0 * lf - 1.0) * (2.0 * lf + 3.0))
            };
            let sampled = cloud
                .positions
                .chunks_exact(3)
                .map(|p| f64::from(p[2] * p[2] / (p[0] * p[0] + p[1] * p[1] + p[2] * p[2])))
                .sum::<f64>()
                / 200_000.0;
            assert!((sampled - squared_cosine).abs() < 0.004, "{n}{l}{m}: {sampled} vs {squared_cosine}");
        }
    }
}

#[test]
fn isosurface_vertices_sit_on_the_requested_density() {
    let orbital = Orbital::hydrogen(3, 2, 0, 1.0, Basis::Real).unwrap();
    let surface = build_isosurface(&orbital, 0.8, 72).unwrap();
    assert_eq!(surface.indices.len() % 3, 0);
    let close = surface
        .positions
        .chunks_exact(3)
        .filter(|p| {
            let [value, _] = orbital.value([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
            (value * value / surface.threshold - 1.0).abs() < 0.02
        })
        .count();
    let vertices = surface.positions.len() / 3;
    assert!(close as f64 > 0.98 * vertices as f64, "{close} of {vertices}");
}

#[test]
fn isosurface_is_closed_and_encloses_the_right_volume_for_1s() {
    let orbital = Orbital::hydrogen(1, 0, 0, 1.0, Basis::Real).unwrap();
    let surface = build_isosurface(&orbital, 0.9, 64).unwrap();
    assert!((surface.extent - 2.661).abs() < 0.03, "{}", surface.extent);
    let vertex = |i: u32| {
        let at = 3 * i as usize;
        [0, 1, 2].map(|k| f64::from(surface.positions[at + k]))
    };
    let volume: f64 = surface
        .indices
        .chunks_exact(3)
        .map(|t| {
            let [a, b, c] = [vertex(t[0]), vertex(t[1]), vertex(t[2])];
            (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum();
    let sphere = 4.0 / 3.0 * std::f64::consts::PI * surface.extent.powi(3);
    assert!((volume / sphere - 1.0).abs() < 0.02, "{volume} vs {sphere}");
}
