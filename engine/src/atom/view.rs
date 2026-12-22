use std::str::FromStr;
use std::sync::Arc;

use crate::atom::elements::{Element, Subshell};
use crate::atom::scf::{solve, Energies};
use crate::atom::schrodinger::LogMesh;
use crate::atom::slater;
use crate::error::EngineError;
use crate::harmonics::Basis;
use crate::orbital::{Orbital, Radial, RadialTable};
use crate::sampling::{check_points, draw_parallel, radius_quantile, Sampler};

const CURVE_POINTS: usize = 320;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    SelfConsistent,
    Slater,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filling {
    Averaged,
    Orbitals,
}

impl FromStr for Model {
    type Err = EngineError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "scf" => Ok(Self::SelfConsistent),
            "slater" => Ok(Self::Slater),
            _ => Err(EngineError::UnknownOption { kind: "model", value: value.to_owned() }),
        }
    }
}

impl FromStr for Filling {
    type Err = EngineError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "averaged" => Ok(Self::Averaged),
            "orbitals" => Ok(Self::Orbitals),
            _ => Err(EngineError::UnknownOption { kind: "filling", value: value.to_owned() }),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SubshellView {
    pub subshell: Subshell,
    pub energy: f64,
    pub mean_radius: f64,
    pub effective_charge: f64,
    pub radial: Arc<RadialTable>,
}

#[derive(Clone, Debug)]
pub struct AtomView {
    pub element: Element,
    pub subshells: Vec<SubshellView>,
    pub energies: Option<Energies>,
    pub iterations: usize,
}

#[derive(Clone, Debug)]
pub struct AtomCloud {
    pub positions: Vec<f32>,
    pub subshell: Vec<f32>,
    pub extent: f64,
}

#[derive(Clone, Debug)]
pub struct RadialCurves {
    pub radii: Vec<f64>,
    pub subshells: Vec<Vec<f64>>,
}

impl AtomView {
    pub fn build(atomic_number: u32, model: Model) -> Result<Self, EngineError> {
        let element = Element::new(atomic_number)?;
        let screened = slater::orbitals(&element);
        match model {
            Model::SelfConsistent => {
                let solution = solve(atomic_number)?;
                let subshells = solution
                    .subshells
                    .iter()
                    .zip(&screened)
                    .map(|(solved, simple)| SubshellView {
                        subshell: solved.subshell,
                        energy: solved.energy,
                        mean_radius: solved.mean_radius(&solution.mesh),
                        effective_charge: simple.effective_charge,
                        radial: solved.radial_table(&solution.mesh),
                    })
                    .collect();
                Ok(Self { element, subshells, energies: Some(solution.energies), iterations: solution.iterations })
            }
            Model::Slater => {
                let mesh = LogMesh::for_nucleus(f64::from(atomic_number), 4000);
                let subshells = screened
                    .iter()
                    .map(|orbital| SubshellView {
                        subshell: orbital.subshell,
                        energy: orbital.energy(),
                        mean_radius: orbital.mean_radius(),
                        effective_charge: orbital.effective_charge,
                        radial: Arc::new(RadialTable {
                            first: mesh.radii[0],
                            step: mesh.step,
                            values: mesh.radii.iter().map(|&r| orbital.reduced(r) / r).collect(),
                            angular: orbital.subshell.l,
                            extent: orbital.mean_radius() + 11.0 / orbital.exponent,
                        }),
                    })
                    .collect();
                Ok(Self { element, subshells, energies: None, iterations: 0 })
            }
        }
    }

    pub fn find(&self, n: u32, l: u32) -> Result<&SubshellView, EngineError> {
        self.subshells.iter().find(|view| view.subshell.n == n && view.subshell.l == l).ok_or_else(|| {
            let letter = ["s", "p", "d", "f"].get(l as usize).copied().unwrap_or("?");
            EngineError::EmptySubshell(format!("{n}{letter}"))
        })
    }

    pub fn orbital(&self, n: u32, l: u32, m: i32, basis: Basis) -> Result<Orbital, EngineError> {
        Orbital::new(Radial::Table(self.find(n, l)?.radial.clone()), basis, l, m)
    }

    pub fn cloud(&self, filling: Filling, points: usize, seed: u64) -> Result<AtomCloud, EngineError> {
        check_points(points)?;
        let mut choices: Vec<(u32, usize, Sampler)> = Vec::new();
        let mut electrons = 0;
        for (index, view) in self.subshells.iter().enumerate() {
            let radial = Radial::Table(view.radial.clone());
            match filling {
                Filling::Averaged => {
                    electrons += view.subshell.electrons;
                    choices.push((electrons, index, Sampler::spherical(&radial)));
                }
                Filling::Orbitals => {
                    for (m, count) in view.subshell.orbital_occupations() {
                        if count > 0 {
                            let orbital = Orbital::new(radial.clone(), Basis::Real, view.subshell.l, m)?;
                            electrons += count;
                            choices.push((electrons, index, Sampler::new(&orbital)));
                        }
                    }
                }
            }
        }
        let drawn = draw_parallel(points, seed, |random| {
            let electron = random.uniform() * f64::from(electrons);
            let slot = choices.partition_point(|(upper, _, _)| f64::from(*upper) <= electron);
            let (_, index, sampler) = &choices[slot.min(choices.len() - 1)];
            (*index, sampler.draw(random))
        });
        let positions: Vec<f32> = drawn.iter().flat_map(|(_, point)| point.map(|v| v as f32)).collect();
        let extent = radius_quantile(&positions, 0.998);
        Ok(AtomCloud { extent, positions, subshell: drawn.iter().map(|(index, _)| *index as f32).collect() })
    }

    pub fn curves(&self, limit: f64) -> RadialCurves {
        let radii: Vec<f64> =
            (0..CURVE_POINTS).map(|i| limit * (i as f64 / (CURVE_POINTS - 1) as f64).powi(2)).collect();
        let subshells = self
            .subshells
            .iter()
            .map(|view| {
                let radial = Radial::Table(view.radial.clone());
                radii.iter().map(|&r| f64::from(view.subshell.electrons) * (r * radial.value(r)).powi(2)).collect()
            })
            .collect();
        RadialCurves { radii, subshells }
    }
}
