use std::hint::black_box;
use std::time::Instant;

use orbital_engine::harmonics::{Basis, Superposition, Term};
use orbital_engine::legendre::Legendre;

fn best_of(runs: usize, mut work: impl FnMut() -> f64) -> (f64, f64) {
    let mut best = f64::INFINITY;
    let mut checksum = 0.0;
    for _ in 0..runs {
        let start = Instant::now();
        checksum = black_box(work());
        best = best.min(start.elapsed().as_secs_f64() * 1e3);
    }
    (best, checksum)
}

fn main() {
    let functions: Vec<Legendre> = (1..=300).map(|m| Legendre::new(300, m)).collect();
    let (time, checksum) = best_of(15, || {
        let mut sum = 0.0;
        for i in 1..200 {
            let theta = std::f64::consts::PI * f64::from(i) / 200.0;
            for function in &functions {
                let sample = function.sample(theta);
                sum += sample.value * sample.value + 1e-3 * sample.theta_derivative;
            }
        }
        sum
    });
    println!("legendre,{time:.3},{checksum:.9}");

    let harmonic = Superposition::new(Basis::Real, &[Term::unit(100, 50)]).unwrap();
    let table = harmonic.trig_table(800);
    let (time, checksum) = best_of(15, || {
        let mut sum = 0.0;
        for i in 1..1200 {
            let (sine, cosine) = (std::f64::consts::PI * f64::from(i) / 1200.0).sin_cos();
            let row = black_box(harmonic.row(cosine, sine, &table));
            sum += row.re[3] + 1e-3 * row.re_theta[5] + 1e-3 * row.re_phi[7];
        }
        sum
    });
    println!("grid,{time:.3},{checksum:.9}");
}
