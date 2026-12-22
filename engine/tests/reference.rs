use std::f64::consts::PI;

use orbital_engine::hydrogen::HydrogenRadial;
use orbital_engine::legendre::Legendre;
use serde::Deserialize;

#[derive(Deserialize)]
struct Reference {
    harmonics: Vec<HarmonicValue>,
    radials: Vec<RadialValue>,
}

#[derive(Deserialize)]
struct HarmonicValue {
    degree: u32,
    order: u32,
    theta: f64,
    value: f64,
}

#[derive(Deserialize)]
struct RadialValue {
    n: u32,
    l: u32,
    r: f64,
    value: f64,
}

fn reference() -> Reference {
    serde_json::from_str(include_str!("reference_values.json")).expect("valid reference file")
}

#[test]
fn legendre_functions_match_high_precision_values() {
    let mut worst = (0.0, 0, 0, 0.0);
    for item in reference().harmonics {
        let scale = (f64::from(2 * item.degree + 1) / (4.0 * PI)).sqrt();
        let error = (Legendre::new(item.degree, item.order).sample(item.theta).value - item.value).abs() / scale;
        if error > worst.0 {
            worst = (error, item.degree, item.order, item.theta);
        }
    }
    println!("largest error relative to the peak at the pole: {worst:?}");
    assert!(worst.0 < 1e-10, "{worst:?}");
}

#[test]
fn radial_functions_match_high_precision_values() {
    let mut worst = (0.0, 0, 0, 0.0);
    for item in reference().radials {
        let value = HydrogenRadial::new(item.n, item.l, 1.0).unwrap().value(item.r);
        let error = item.r * (value - item.value).abs();
        if error > worst.0 {
            worst = (error, item.n, item.l, item.r);
        }
    }
    println!("largest absolute error of r R(r): {worst:?}");
    assert!(worst.0 < 1e-12, "{worst:?}");
}
