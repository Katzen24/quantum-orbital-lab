use std::f64::consts::PI;

use orbital_engine::harmonics::{Basis, Superposition, Term};
use orbital_engine::legendre::Legendre;
use orbital_engine::surface::{build_surface, Part, Shape};
use orbital_engine::validation::{addition_theorem_error, gram_error};
use orbital_engine::EngineError;

fn single(basis: Basis, degree: u32, order: i32) -> Superposition {
    Superposition::new(basis, &[Term::unit(degree, order)]).unwrap()
}

fn weighted(degree: u32, order: i32, amplitude: f64) -> Term {
    Term { degree, order, amplitude, phase: 0.0 }
}

#[test]
fn low_degrees_match_the_closed_forms() {
    let (theta, phi) = (0.7f64, 1.9f64);
    let (s, c) = theta.sin_cos();
    let cases = [
        (0, 0, 0.5 / PI.sqrt()),
        (1, 0, (3.0 / (4.0 * PI)).sqrt() * c),
        (1, 1, (3.0 / (4.0 * PI)).sqrt() * s * phi.cos()),
        (1, -1, (3.0 / (4.0 * PI)).sqrt() * s * phi.sin()),
        (2, 0, 0.25 * (5.0 / PI).sqrt() * (3.0 * c * c - 1.0)),
        (2, 1, 0.5 * (15.0 / PI).sqrt() * s * c * phi.cos()),
        (2, 2, 0.25 * (15.0 / PI).sqrt() * s * s * (2.0 * phi).cos()),
        (2, -2, 0.25 * (15.0 / PI).sqrt() * s * s * (2.0 * phi).sin()),
    ];
    for (degree, order, expected) in cases {
        let [value, _] = single(Basis::Real, degree, order).evaluate(theta, phi);
        assert!((value - expected).abs() < 1e-14, "l={degree} m={order}: {value} vs {expected}");
    }
}

#[test]
fn complex_harmonics_carry_the_condon_shortley_phase() {
    let (theta, phi) = (0.7f64, 1.9f64);
    let size = (3.0 / (8.0 * PI)).sqrt() * theta.sin();
    let [re, im] = single(Basis::Complex, 1, 1).evaluate(theta, phi);
    assert!((re + size * phi.cos()).abs() < 1e-14 && (im + size * phi.sin()).abs() < 1e-14);
    let [re, im] = single(Basis::Complex, 1, -1).evaluate(theta, phi);
    assert!((re - size * phi.cos()).abs() < 1e-14 && (im + size * phi.sin()).abs() < 1e-14);
}

#[test]
fn both_bases_are_orthonormal() {
    assert!(gram_error(Basis::Real, 12).unwrap() < 1e-13);
    assert!(gram_error(Basis::Complex, 12).unwrap() < 1e-13);
}

#[test]
fn addition_theorem_holds_at_high_degree() {
    assert!(addition_theorem_error(50) < 1e-12);
    assert!(addition_theorem_error(1000) < 1e-9);
}

#[test]
fn derivative_matches_finite_differences() {
    for (degree, order) in [(1, 0), (4, 0), (4, 1), (7, 5), (30, 12), (60, 60)] {
        let legendre = Legendre::new(degree, order);
        for theta in [0.3, 1.1, 1.57, 2.8] {
            let h = 1e-5;
            let numeric = (legendre.sample(theta + h).value - legendre.sample(theta - h).value) / (2.0 * h);
            let exact = legendre.sample(theta).theta_derivative;
            assert!((numeric - exact).abs() < 1e-4 * (1.0 + exact.abs()), "l={degree} m={order} theta={theta}");
        }
    }
}

#[test]
fn icosahedral_combination_is_equal_at_the_twelve_vertices() {
    let shape =
        Superposition::new(Basis::Real, &[weighted(6, 0, 11f64.sqrt() / 5.0), weighted(6, 5, -14f64.sqrt() / 5.0)])
            .unwrap();
    let top = shape.evaluate(0.0, 0.0)[0];
    let ring = 2f64.atan();
    let ring_values: Vec<f64> = (0..5).map(|k| shape.evaluate(ring, 2.0 * PI * f64::from(k) / 5.0)[0]).collect();
    let flipped: Vec<f64> = (0..5).map(|k| shape.evaluate(ring, 2.0 * PI * (f64::from(k) + 0.5) / 5.0)[0]).collect();
    let matches = |values: &[f64]| values.iter().all(|value| (value - top).abs() < 1e-12);
    assert!(matches(&ring_values) || matches(&flipped), "{top} {ring_values:?} {flipped:?}");
    assert!((shape.squared_norm() - 1.0).abs() < 1e-14);
}

#[test]
fn surface_is_scaled_and_has_outward_unit_normals() {
    let surface = build_surface(&single(Basis::Real, 3, 2), Part::Real, Shape::Relief(0.3), 48).unwrap();
    assert_eq!(surface.positions.len(), 3 * surface.rows * surface.columns);
    let mut widest = 0f32;
    for (p, n) in surface.positions.chunks_exact(3).zip(surface.normals.chunks_exact(3)) {
        let size = n.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((size - 1.0).abs() < 1e-5);
        assert!(p.iter().zip(n).map(|(a, b)| a * b).sum::<f32>() > 0.0);
        widest = widest.max(p.iter().map(|v| v * v).sum::<f32>().sqrt());
    }
    assert!(widest <= 1.0 + 1e-6 && widest > 0.99);
}

#[test]
fn surface_normals_are_perpendicular_to_the_mesh() {
    let surface = build_surface(&single(Basis::Real, 4, 2), Part::Real, Shape::Lobes, 256).unwrap();
    let vertex = |data: &[f32], i: usize, j: usize| {
        let at = 3 * (i * surface.columns + j % surface.columns);
        [f64::from(data[at]), f64::from(data[at + 1]), f64::from(data[at + 2])]
    };
    let mut checked = 0;
    for i in (20..surface.rows - 20).step_by(7) {
        for j in (0..surface.columns).step_by(5) {
            let value = surface.re[i * surface.columns + j].abs();
            if value < 0.3 {
                continue;
            }
            let normal = vertex(&surface.normals, i, j);
            for (a, b) in [((i - 1, j), (i + 1, j)), ((i, j + surface.columns - 1), (i, j + 1))] {
                let (p, q) = (vertex(&surface.positions, a.0, a.1), vertex(&surface.positions, b.0, b.1));
                let edge: [f64; 3] = std::array::from_fn(|k| q[k] - p[k]);
                let length = edge.iter().map(|v| v * v).sum::<f64>().sqrt();
                let tilt = edge.iter().zip(&normal).map(|(x, y)| x * y).sum::<f64>() / length;
                assert!(tilt.abs() < 0.02, "row {i} column {j}: {tilt}");
                checked += 1;
            }
        }
    }
    assert!(checked > 200);
}

#[test]
fn invalid_requests_are_rejected() {
    let fails = |basis, terms: &[Term]| Superposition::new(basis, terms).unwrap_err();
    assert_eq!(fails(Basis::Real, &[]), EngineError::NoTerms);
    assert_eq!(fails(Basis::Real, &[Term::unit(2, 3)]), EngineError::OrderOutOfRange { degree: 2, order: 3 });
    assert_eq!(fails(Basis::Real, &[Term { phase: 1.0, ..Term::unit(2, 1) }]), EngineError::PhaseInRealBasis);
    assert_eq!(fails(Basis::Real, &[weighted(1, 0, f64::NAN)]), EngineError::NotFinite("amplitude"));
    let cancelled = Superposition::new(Basis::Real, &[weighted(2, 0, 1.0), weighted(2, 0, -1.0)]).unwrap();
    let error = build_surface(&cancelled, Part::Real, Shape::Lobes, 32).unwrap_err();
    assert_eq!(error, EngineError::ZeroFunction);
}
