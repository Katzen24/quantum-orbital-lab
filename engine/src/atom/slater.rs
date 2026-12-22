use crate::atom::elements::{Element, Subshell};

const EFFECTIVE_PRINCIPAL: [f64; 7] = [1.0, 2.0, 3.0, 3.7, 4.0, 4.2, 4.3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlaterOrbital {
    pub subshell: Subshell,
    pub effective_charge: f64,
    pub exponent: f64,
    pub power: f64,
    log_norm: f64,
}

impl SlaterOrbital {
    pub fn reduced(&self, r: f64) -> f64 {
        (self.log_norm + self.power * r.ln() - self.exponent * r).exp()
    }

    pub fn energy(&self) -> f64 {
        -0.5 * self.exponent * self.exponent
    }

    pub fn mean_radius(&self) -> f64 {
        (2.0 * self.power + 1.0) / (2.0 * self.exponent)
    }
}

fn group(subshell: &Subshell) -> (u32, u32) {
    (subshell.n, subshell.l.max(1))
}

pub fn effective_charge(element: &Element, target: &Subshell) -> f64 {
    let own = group(target);
    let screening: f64 = element
        .subshells
        .iter()
        .map(|other| {
            let same = (other.n, other.l) == (target.n, target.l);
            let electrons = f64::from(other.electrons - u32::from(same));
            let theirs = group(other);
            let share = if theirs == own {
                if target.n == 1 {
                    0.30
                } else {
                    0.35
                }
            } else if theirs > own {
                0.0
            } else if target.l <= 1 && other.n + 1 == target.n {
                0.85
            } else {
                1.0
            };
            share * electrons
        })
        .sum();
    f64::from(element.atomic_number) - screening
}

pub fn orbitals(element: &Element) -> Vec<SlaterOrbital> {
    element
        .subshells
        .iter()
        .map(|subshell| {
            let effective_charge = effective_charge(element, subshell);
            let power = EFFECTIVE_PRINCIPAL[subshell.n as usize - 1];
            let exponent = effective_charge / power;
            let log_norm = 0.5 * ((2.0 * power + 1.0) * (2.0 * exponent).ln() - ln_gamma(2.0 * power + 1.0));
            SlaterOrbital { subshell: *subshell, effective_charge, exponent, power, log_norm }
        })
        .collect()
}

fn ln_gamma(x: f64) -> f64 {
    let mut shift = 0.0;
    let mut z = x;
    while z < 15.0 {
        shift += z.ln();
        z += 1.0;
    }
    let inverse = 1.0 / (z * z);
    let series = (1.0 / 12.0 - inverse * (1.0 / 360.0 - inverse * (1.0 / 1260.0 - inverse / 1680.0))) / z;
    (z - 0.5) * z.ln() - z + 0.5 * (2.0 * std::f64::consts::PI).ln() + series - shift
}
