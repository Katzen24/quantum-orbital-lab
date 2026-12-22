use std::f64::consts::{SQRT_2, TAU};
use std::str::FromStr;

use crate::error::EngineError;
use crate::legendre::Legendre;
use crate::quadrature::GaussLegendre;

pub const MAX_DEGREE: u32 = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    Real,
    Complex,
}

impl FromStr for Basis {
    type Err = EngineError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "real" => Ok(Self::Real),
            "complex" => Ok(Self::Complex),
            _ => Err(EngineError::UnknownOption { kind: "basis", value: value.to_owned() }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Term {
    pub degree: u32,
    pub order: i32,
    pub amplitude: f64,
    pub phase: f64,
}

impl Term {
    pub fn unit(degree: u32, order: i32) -> Self {
        Self { degree, order, amplitude: 1.0, phase: 0.0 }
    }
}

#[derive(Clone, Debug)]
struct Mode {
    legendre: Legendre,
    order: i32,
    weight: [f64; 2],
    cosine: [f64; 2],
    sine: [f64; 2],
}

#[derive(Clone, Debug)]
pub struct Superposition {
    modes: Vec<Mode>,
}

#[derive(Clone, Debug, Default)]
pub struct FieldRow {
    pub re: Vec<f64>,
    pub im: Vec<f64>,
    pub re_theta: Vec<f64>,
    pub im_theta: Vec<f64>,
    pub re_phi: Vec<f64>,
    pub im_phi: Vec<f64>,
}

impl FieldRow {
    fn zeros(columns: usize) -> Self {
        let empty = vec![0.0; columns];
        Self {
            re: empty.clone(),
            im: empty.clone(),
            re_theta: empty.clone(),
            im_theta: empty.clone(),
            re_phi: empty.clone(),
            im_phi: empty,
        }
    }
}

pub struct TrigTable {
    columns: usize,
    rows: Vec<(Vec<f64>, Vec<f64>)>,
}

impl Superposition {
    pub fn new(basis: Basis, terms: &[Term]) -> Result<Self, EngineError> {
        if terms.is_empty() {
            return Err(EngineError::NoTerms);
        }
        let mut modes: Vec<Mode> = Vec::with_capacity(terms.len());
        for term in terms {
            if term.degree > MAX_DEGREE {
                return Err(EngineError::DegreeTooHigh { degree: term.degree, limit: MAX_DEGREE });
            }
            if term.order.unsigned_abs() > term.degree {
                return Err(EngineError::OrderOutOfRange { degree: term.degree, order: term.order });
            }
            if !term.amplitude.is_finite() {
                return Err(EngineError::NotFinite("amplitude"));
            }
            if !term.phase.is_finite() {
                return Err(EngineError::NotFinite("phase"));
            }
            if basis == Basis::Real && term.phase != 0.0 {
                return Err(EngineError::PhaseInRealBasis);
            }
            let weight = [term.amplitude * term.phase.cos(), term.amplitude * term.phase.sin()];
            match modes.iter_mut().find(|mode| mode.legendre.degree() == term.degree && mode.order == term.order) {
                Some(mode) => {
                    mode.weight[0] += weight[0];
                    mode.weight[1] += weight[1];
                }
                None => modes.push(Mode {
                    legendre: Legendre::new(term.degree, term.order.unsigned_abs()),
                    order: term.order,
                    weight,
                    cosine: [0.0; 2],
                    sine: [0.0; 2],
                }),
            }
        }
        for mode in &mut modes {
            let [re, im] = mode.weight;
            match (basis, mode.order.signum()) {
                (_, 0) => mode.cosine = [re, im],
                (Basis::Real, 1) => mode.cosine = [SQRT_2 * re, 0.0],
                (Basis::Real, _) => mode.sine = [SQRT_2 * re, 0.0],
                (Basis::Complex, 1) => {
                    let sign = if mode.order % 2 == 0 { 1.0 } else { -1.0 };
                    mode.cosine = [sign * re, sign * im];
                    mode.sine = [-sign * im, sign * re];
                }
                (Basis::Complex, _) => {
                    mode.cosine = [re, im];
                    mode.sine = [im, -re];
                }
            }
        }
        Ok(Self { modes })
    }

    pub fn max_degree(&self) -> u32 {
        self.modes.iter().map(|mode| mode.legendre.degree()).max().unwrap_or(0)
    }

    pub fn orders(&self) -> Vec<u32> {
        let mut orders: Vec<u32> = self.modes.iter().map(|mode| mode.legendre.order()).collect();
        orders.sort_unstable();
        orders.dedup();
        orders
    }

    pub fn squared_norm(&self) -> f64 {
        self.modes.iter().map(|mode| mode.weight[0].powi(2) + mode.weight[1].powi(2)).sum()
    }

    pub fn integrated_square(&self) -> f64 {
        let degree = self.max_degree() as usize;
        let rule = GaussLegendre::new(degree + 1);
        let table = self.trig_table(2 * degree + 2);
        let step = TAU / table.columns as f64;
        rule.nodes
            .iter()
            .zip(&rule.weights)
            .map(|(&x, &weight)| {
                let row = self.row(x, ((1.0 - x) * (1.0 + x)).sqrt(), &table);
                let ring: f64 = row.re.iter().zip(&row.im).map(|(re, im)| re * re + im * im).sum();
                weight * step * ring
            })
            .sum()
    }

    pub fn trig_table(&self, columns: usize) -> TrigTable {
        let rows = self
            .modes
            .iter()
            .map(|mode| {
                let m = mode.legendre.order() as usize;
                (0..columns)
                    .map(|j| {
                        let (sine, cosine) = (TAU * ((j * m) % columns) as f64 / columns as f64).sin_cos();
                        (cosine, sine)
                    })
                    .unzip()
            })
            .collect();
        TrigTable { columns, rows }
    }

    pub fn row(&self, cosine: f64, sine: f64, table: &TrigTable) -> FieldRow {
        let mut row = FieldRow::zeros(table.columns);
        for (mode, (cosines, sines)) in self.modes.iter().zip(&table.rows) {
            let sample = mode.legendre.sample_at(cosine, sine);
            let m = f64::from(mode.legendre.order());
            accumulate(
                &mut row.re,
                &mut row.re_theta,
                &mut row.re_phi,
                (cosines, sines),
                [mode.cosine[0], mode.sine[0]],
                [sample.value, sample.theta_derivative, m * sample.value_over_sine],
            );
            if mode.cosine[1] != 0.0 || mode.sine[1] != 0.0 {
                accumulate(
                    &mut row.im,
                    &mut row.im_theta,
                    &mut row.im_phi,
                    (cosines, sines),
                    [mode.cosine[1], mode.sine[1]],
                    [sample.value, sample.theta_derivative, m * sample.value_over_sine],
                );
            }
        }
        row
    }

    pub fn evaluate(&self, theta: f64, phi: f64) -> [f64; 2] {
        let (sine, cosine) = theta.sin_cos();
        self.evaluate_at(cosine, sine, phi)
    }

    pub fn evaluate_at(&self, cosine: f64, sine: f64, phi: f64) -> [f64; 2] {
        self.modes.iter().fold([0.0; 2], |[re, im], mode| {
            let value = mode.legendre.sample_at(cosine, sine).value;
            let (s, c) = (f64::from(mode.legendre.order()) * phi).sin_cos();
            [re + value * (mode.cosine[0] * c + mode.sine[0] * s), im + value * (mode.cosine[1] * c + mode.sine[1] * s)]
        })
    }
}

fn accumulate(
    value: &mut [f64],
    theta: &mut [f64],
    phi: &mut [f64],
    (cosines, sines): (&[f64], &[f64]),
    [a, b]: [f64; 2],
    [p, dp, q]: [f64; 3],
) {
    let columns = value.iter_mut().zip(theta).zip(phi).zip(cosines.iter().zip(sines));
    for (((value, theta), phi), (&c, &s)) in columns {
        let angular = a * c + b * s;
        *value += p * angular;
        *theta += dp * angular;
        *phi += q * (b * c - a * s);
    }
}
