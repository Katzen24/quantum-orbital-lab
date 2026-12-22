use std::sync::Arc;

use crate::error::EngineError;
use crate::harmonics::{Basis, Superposition, Term};
use crate::hydrogen::HydrogenRadial;

#[derive(Clone, Debug)]
pub enum Radial {
    Hydrogen(HydrogenRadial),
    Table(Arc<RadialTable>),
}

#[derive(Clone, Debug)]
pub struct RadialTable {
    pub first: f64,
    pub step: f64,
    pub values: Vec<f64>,
    pub angular: u32,
    pub extent: f64,
}

impl RadialTable {
    fn value(&self, r: f64) -> f64 {
        if r <= self.first {
            return if self.angular == 0 { self.values[0] } else { 0.0 };
        }
        let position = (r / self.first).ln() / self.step;
        let index = position as usize;
        if index + 1 >= self.values.len() {
            return 0.0;
        }
        let fraction = position - index as f64;
        self.values[index] * (1.0 - fraction) + self.values[index + 1] * fraction
    }
}

impl Radial {
    pub fn value(&self, r: f64) -> f64 {
        match self {
            Self::Hydrogen(radial) => radial.value(r),
            Self::Table(table) => table.value(r),
        }
    }

    pub fn extent(&self) -> f64 {
        match self {
            Self::Hydrogen(radial) => radial.extent(),
            Self::Table(table) => table.extent,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Orbital {
    pub radial: Radial,
    pub angular: Superposition,
    pub basis: Basis,
    pub l: u32,
    pub m: i32,
}

impl Orbital {
    pub fn new(radial: Radial, basis: Basis, l: u32, m: i32) -> Result<Self, EngineError> {
        let angular = Superposition::new(basis, &[Term::unit(l, m)])?;
        Ok(Self { radial, angular, basis, l, m })
    }

    pub fn hydrogen(n: u32, l: u32, m: i32, charge: f64, basis: Basis) -> Result<Self, EngineError> {
        Self::new(Radial::Hydrogen(HydrogenRadial::new(n, l, charge)?), basis, l, m)
    }

    pub fn value(&self, [x, y, z]: [f64; 3]) -> [f64; 2] {
        let across = x.hypot(y);
        let r = across.hypot(z);
        let (cosine, sine) = if r > 0.0 { (z / r, across / r) } else { (1.0, 0.0) };
        let radial = self.radial.value(r);
        let [re, im] = self.angular.evaluate_at(cosine, sine, y.atan2(x));
        [radial * re, radial * im]
    }
}
