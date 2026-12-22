use std::f64::consts::{PI, TAU};

use rayon::prelude::*;

use crate::atom::schrodinger::{bound_state, LogMesh};
use crate::atom::solve;
use crate::error::EngineError;
use crate::harmonics::{Basis, Superposition, Term, MAX_DEGREE};
use crate::hydrogen::{energy, HydrogenRadial, MAX_PRINCIPAL};
use crate::legendre::Legendre;
use crate::quadrature::GaussLegendre;

pub const NIST_LDA_TOTALS: [(u32, f64); 14] = [
    (1, -0.445671),
    (2, -2.834836),
    (6, -37.425749),
    (10, -128.233481),
    (18, -525.946195),
    (24, -1042.030238),
    (26, -1261.093056),
    (29, -1637.785861),
    (36, -2750.147940),
    (54, -7228.856107),
    (60, -9280.311037),
    (70, -13388.048594),
    (79, -17860.790943),
    (92, -25658.417889),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub group: &'static str,
    pub name: String,
    pub error: f64,
    pub limit: f64,
}

impl Check {
    pub fn passes(&self) -> bool {
        self.error <= self.limit
    }
}

pub fn gram_error(basis: Basis, max_degree: u32) -> Result<f64, EngineError> {
    let rule = GaussLegendre::new(max_degree as usize + 1);
    let columns = 2 * max_degree as usize + 2;
    let modes: Vec<(u32, i32)> = (0..=max_degree).flat_map(|l| (-(l as i32)..=l as i32).map(move |m| (l, m))).collect();
    let sampled: Vec<(Vec<f64>, Vec<f64>)> = modes
        .par_iter()
        .map(|&(l, m)| {
            let harmonic = Superposition::new(basis, &[Term::unit(l, m)])?;
            let table = harmonic.trig_table(columns);
            let mut re = Vec::with_capacity(columns * rule.nodes.len());
            let mut im = Vec::with_capacity(columns * rule.nodes.len());
            for (&x, &weight) in rule.nodes.iter().zip(&rule.weights) {
                let row = harmonic.row(x, ((1.0 - x) * (1.0 + x)).sqrt(), &table);
                let scale = (weight * TAU / columns as f64).sqrt();
                re.extend(row.re.iter().map(|v| v * scale));
                im.extend(row.im.iter().map(|v| v * scale));
            }
            Ok((re, im))
        })
        .collect::<Result<_, EngineError>>()?;
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let worst = (0..modes.len())
        .into_par_iter()
        .map(|i| {
            (0..=i)
                .map(|j| {
                    let ((ar, ai), (br, bi)) = (&sampled[i], &sampled[j]);
                    let expected = f64::from(u8::from(i == j));
                    let re = dot(ar, br) + dot(ai, bi) - expected;
                    let im = dot(ai, br) - dot(ar, bi);
                    re.hypot(im)
                })
                .fold(0.0, f64::max)
        })
        .reduce(|| 0.0, f64::max);
    Ok(worst)
}

pub fn addition_theorem_error(degree: u32) -> f64 {
    let expected = f64::from(2 * degree + 1) / (4.0 * PI);
    let angles = [0.0, 1e-3, 0.1, 0.5, 1.0, 1.4, PI / 2.0, 2.5, 3.1];
    let sums = (0..=degree)
        .into_par_iter()
        .map(|m| {
            let legendre = Legendre::new(degree, m);
            let copies = if m == 0 { 1.0 } else { 2.0 };
            angles.map(|theta| copies * legendre.sample(theta).value.powi(2))
        })
        .reduce(|| [0.0; 9], |a, b| std::array::from_fn(|i| a[i] + b[i]));
    sums.iter().map(|sum| (sum / expected - 1.0).abs()).fold(0.0, f64::max)
}

pub fn high_degree_norm_error(degree: u32) -> f64 {
    let rule = GaussLegendre::new(degree as usize + 1);
    [0, 1, degree / 4, degree / 2, degree - 1, degree]
        .into_par_iter()
        .map(|order| {
            let legendre = Legendre::new(degree, order);
            let total: f64 = rule
                .nodes
                .iter()
                .zip(&rule.weights)
                .map(|(&x, w)| w * legendre.sample_at(x, ((1.0 - x) * (1.0 + x)).sqrt()).value.powi(2))
                .sum();
            (TAU * total - 1.0).abs()
        })
        .reduce(|| 0.0, f64::max)
}

pub fn radial_orthonormality_error(max_n: u32) -> Result<f64, EngineError> {
    let mut worst = 0.0f64;
    for l in 0..max_n {
        let states: Vec<HydrogenRadial> =
            (l + 1..=max_n).map(|n| HydrogenRadial::new(n, l, 1.0)).collect::<Result<_, _>>()?;
        for (i, a) in states.iter().enumerate() {
            for (j, b) in states.iter().enumerate().take(i + 1) {
                let expected = f64::from(u8::from(i == j));
                worst = worst.max((a.moment(0, b) - expected).abs());
            }
        }
    }
    Ok(worst)
}

pub fn mean_radius_error(max_n: u32) -> Result<f64, EngineError> {
    let mut worst = 0.0f64;
    for n in 1..=max_n {
        for l in 0..n {
            let state = HydrogenRadial::new(n, l, 1.0)?;
            worst = worst.max((state.moment(1, &state) / state.mean_radius() - 1.0).abs());
        }
    }
    Ok(worst)
}

pub fn hydrogen_level_error(max_n: u32) -> Option<f64> {
    let extent = f64::from(4 * max_n * max_n + 40 * max_n);
    let mesh = LogMesh::spanning(1e-6, extent, 4000);
    let potential: Vec<f64> = mesh.radii.iter().map(|r| -1.0 / r).collect();
    let mut worst = 0.0f64;
    for n in 1..=max_n {
        for l in 0..n {
            let state = bound_state(&mesh, &potential, n, l, None)?;
            worst = worst.max((state.energy / energy(n, 1.0) - 1.0).abs());
        }
    }
    Some(worst)
}

pub fn atomic_energy_error() -> Result<f64, EngineError> {
    NIST_LDA_TOTALS
        .par_iter()
        .map(|&(z, reference)| Ok((solve(z)?.energies.total - reference).abs()))
        .try_reduce(|| 0.0, |a, b| Ok(a.max(b)))
}

pub fn run() -> Result<Vec<Check>, EngineError> {
    let check = |group, name: String, error, limit| Check { group, name, error, limit };
    Ok(vec![
        check(
            "Harmonics",
            "Orthonormality of all 625 real harmonics up to l = 24".to_owned(),
            gram_error(Basis::Real, 24)?,
            1e-12,
        ),
        check(
            "Harmonics",
            "Orthonormality of all 625 complex harmonics up to l = 24".to_owned(),
            gram_error(Basis::Complex, 24)?,
            1e-12,
        ),
        check(
            "Harmonics",
            format!("Norm of six harmonics at l = {MAX_DEGREE}, from m = 0 to m = l"),
            high_degree_norm_error(MAX_DEGREE),
            1e-9,
        ),
        check(
            "Harmonics",
            format!("Addition theorem at l = {MAX_DEGREE}, relative error"),
            addition_theorem_error(MAX_DEGREE),
            1e-9,
        ),
        check(
            "Hydrogen",
            "Orthonormality of the radial functions up to n = 12".to_owned(),
            radial_orthonormality_error(12)?,
            1e-11,
        ),
        check(
            "Hydrogen",
            format!("Norm and mean radius up to n = {MAX_PRINCIPAL}, relative error"),
            mean_radius_error(MAX_PRINCIPAL)?,
            1e-10,
        ),
        check(
            "Hydrogen",
            "Numerical energy levels against -1/(2n^2) up to n = 7, relative error".to_owned(),
            hydrogen_level_error(7).unwrap_or(f64::INFINITY),
            1e-8,
        ),
        check(
            "Atoms",
            format!("Total energy of {} atoms against the NIST tables, hartree", NIST_LDA_TOTALS.len()),
            atomic_energy_error()?,
            2e-6,
        ),
    ])
}
