use crate::error::{check_range, EngineError};
use crate::quadrature::GaussLegendre;

pub const MAX_PRINCIPAL: u32 = 60;
pub const MAX_CHARGE: f64 = 118.0;
pub const HARTREE_EV: f64 = 27.211_386_245_981;
pub const BOHR_PM: f64 = 52.917_721_054_4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HydrogenRadial {
    n: u32,
    l: u32,
    charge: f64,
    log_norm: f64,
}

impl HydrogenRadial {
    pub fn new(n: u32, l: u32, charge: f64) -> Result<Self, EngineError> {
        if !(1..=MAX_PRINCIPAL).contains(&n) {
            return Err(EngineError::PrincipalOutOfRange { n, limit: MAX_PRINCIPAL });
        }
        if l >= n {
            return Err(EngineError::AngularOutOfRange { n, l });
        }
        if check_range("charge", charge, 1.0, MAX_CHARGE).is_err() {
            return Err(EngineError::ChargeOutOfRange { charge, low: 1.0, high: MAX_CHARGE });
        }
        let factorial_ratio: f64 = (n - l..=n + l).map(|k| f64::from(k).ln()).sum();
        let principal = f64::from(n);
        let log_norm = 0.5 * (3.0 * (2.0 * charge / principal).ln() - (2.0 * principal).ln() - factorial_ratio);
        Ok(Self { n, l, charge, log_norm })
    }

    pub fn value(&self, r: f64) -> f64 {
        let rho = 2.0 * self.charge * r / f64::from(self.n);
        let power = if self.l == 0 { 0.0 } else { f64::from(self.l) * rho.ln() };
        if power == f64::NEG_INFINITY {
            return 0.0;
        }
        (self.log_norm - 0.5 * rho + power).exp() * laguerre(self.n - self.l - 1, 2 * self.l + 1, rho)
    }

    pub fn energy(&self) -> f64 {
        energy(self.n, self.charge)
    }

    pub fn mean_radius(&self) -> f64 {
        let (n, l) = (f64::from(self.n), f64::from(self.l));
        (3.0 * n * n - l * (l + 1.0)) / (2.0 * self.charge)
    }

    pub fn extent(&self) -> f64 {
        let n = f64::from(self.n);
        (2.0 * n * n + 13.0 * n) / self.charge
    }

    pub fn moment(&self, power: i32, other: &Self) -> f64 {
        let limit = self.extent().max(other.extent()) * 1.6;
        let panels = (self.n.max(other.n) as usize) * 2 + 6;
        let rule = GaussLegendre::new(24);
        let width = limit / panels as f64;
        (0..panels)
            .map(|panel| {
                let centre = (panel as f64 + 0.5) * width;
                rule.nodes
                    .iter()
                    .zip(&rule.weights)
                    .map(|(x, weight)| {
                        let r = centre + 0.5 * width * x;
                        0.5 * width * weight * self.value(r) * other.value(r) * r.powi(2 + power)
                    })
                    .sum::<f64>()
            })
            .sum()
    }
}

pub fn energy(n: u32, charge: f64) -> f64 {
    -0.5 * (charge / f64::from(n)).powi(2)
}

pub fn laguerre(degree: u32, alpha: u32, x: f64) -> f64 {
    let alpha = f64::from(alpha);
    let mut previous = 0.0;
    let mut current = 1.0;
    for k in 1..=degree {
        let k = f64::from(k);
        let next = ((2.0 * k - 1.0 + alpha - x) * current - (k - 1.0 + alpha) * previous) / k;
        previous = current;
        current = next;
    }
    current
}
