use std::f64::consts::PI;
use std::sync::Arc;

use rayon::prelude::*;

use crate::atom::elements::{Element, Subshell};
use crate::atom::exchange::local_density;
use crate::atom::schrodinger::{bound_state, BoundState, LogMesh};
use crate::error::EngineError;
use crate::orbital::RadialTable;

const MESH_POINTS: usize = 4000;
const MAX_ITERATIONS: usize = 400;
const TOLERANCE: f64 = 1e-8;
const HISTORY: usize = 6;
const MIXING: f64 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Energies {
    pub total: f64,
    pub kinetic: f64,
    pub coulomb: f64,
    pub nuclear: f64,
    pub exchange_correlation: f64,
}

#[derive(Clone, Debug)]
pub struct SolvedSubshell {
    pub subshell: Subshell,
    pub energy: f64,
    pub reduced: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct AtomSolution {
    pub element: Element,
    pub mesh: LogMesh,
    pub subshells: Vec<SolvedSubshell>,
    pub energies: Energies,
    pub iterations: usize,
}

impl SolvedSubshell {
    pub fn mean_radius(&self, mesh: &LogMesh) -> f64 {
        mesh.integrate(|i| self.reduced[i].powi(2) * mesh.radii[i])
    }

    pub fn radial_table(&self, mesh: &LogMesh) -> Arc<RadialTable> {
        let inside = mesh.cumulative(|i| self.reduced[i].powi(2));
        let edge = inside.partition_point(|&charge| charge < 1.0 - 1e-7).min(mesh.len() - 1);
        Arc::new(RadialTable {
            first: mesh.radii[0],
            step: mesh.step,
            values: self.reduced.iter().zip(&mesh.radii).map(|(u, r)| u / r).collect(),
            angular: self.subshell.l,
            extent: mesh.radii[edge],
        })
    }
}

impl AtomSolution {
    pub fn find(&self, n: u32, l: u32) -> Option<&SolvedSubshell> {
        self.subshells.iter().find(|solved| solved.subshell.n == n && solved.subshell.l == l)
    }
}

pub fn solve(atomic_number: u32) -> Result<AtomSolution, EngineError> {
    let element = Element::new(atomic_number)?;
    let charge = f64::from(atomic_number);
    let mesh = LogMesh::for_nucleus(charge, MESH_POINTS);
    let mut potential: Vec<f64> =
        mesh.radii.iter().map(|r| -(1.0 + (charge - 1.0) / (1.0 + 0.72 * r * charge.cbrt()).powi(2)) / r).collect();
    let mut guesses: Vec<Option<f64>> = vec![None; element.subshells.len()];
    let mut history: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    let mut last_bound: Option<Vec<f64>> = None;

    for iteration in 1..=MAX_ITERATIONS {
        let states: Option<Vec<BoundState>> = element
            .subshells
            .par_iter()
            .zip(&guesses)
            .map(|(subshell, guess)| bound_state(&mesh, &potential, subshell.n, subshell.l, *guess))
            .collect();
        let Some(states) = states else {
            let safe = last_bound.as_ref().ok_or(EngineError::NotConverged(atomic_number))?;
            potential.iter_mut().zip(safe).for_each(|(new, old)| *new = 0.25 * *new + 0.75 * old);
            history.clear();
            continue;
        };
        last_bound = Some(potential.clone());
        guesses = states.iter().map(|state| Some(state.energy)).collect();
        let shell_density: Vec<f64> = (0..mesh.len())
            .map(|i| {
                let electrons = element.subshells.iter().zip(&states);
                electrons.map(|(subshell, state)| f64::from(subshell.electrons) * state.reduced[i].powi(2)).sum()
            })
            .collect();
        let (hartree, local) = field(&mesh, &shell_density);
        let output: Vec<f64> =
            (0..mesh.len()).map(|i| hartree[i] + local[i].potential - charge / mesh.radii[i]).collect();
        let residual: Vec<f64> =
            output.iter().zip(&potential).zip(&mesh.radii).map(|((new, old), r)| (new - old) * r).collect();
        let error = residual.iter().fold(0.0, |worst: f64, value| worst.max(value.abs()));
        if error < TOLERANCE {
            let band: f64 =
                element.subshells.iter().zip(&states).map(|(s, state)| f64::from(s.electrons) * state.energy).sum();
            let kinetic = band - mesh.integrate(|i| shell_density[i] * potential[i]);
            let coulomb = 0.5 * mesh.integrate(|i| shell_density[i] * hartree[i]);
            let nuclear = -charge * mesh.integrate(|i| shell_density[i] / mesh.radii[i]);
            let exchange_correlation = mesh.integrate(|i| shell_density[i] * local[i].energy);
            return Ok(AtomSolution {
                energies: Energies {
                    total: kinetic + coulomb + nuclear + exchange_correlation,
                    kinetic,
                    coulomb,
                    nuclear,
                    exchange_correlation,
                },
                subshells: element
                    .subshells
                    .iter()
                    .zip(states)
                    .map(|(&subshell, state)| SolvedSubshell { subshell, energy: state.energy, reduced: state.reduced })
                    .collect(),
                element,
                mesh,
                iterations: iteration,
            });
        }
        let scaled: Vec<f64> = potential.iter().zip(&mesh.radii).map(|(v, r)| v * r).collect();
        history.push((scaled, residual));
        if history.len() > HISTORY {
            history.remove(0);
        }
        let mixed = anderson(&mesh, &history);
        potential = mixed.iter().zip(&mesh.radii).map(|(value, r)| value / r).collect();
    }
    Err(EngineError::NotConverged(atomic_number))
}

fn field(mesh: &LogMesh, shell_density: &[f64]) -> (Vec<f64>, Vec<crate::atom::exchange::ExchangeCorrelation>) {
    let enclosed = mesh.cumulative(|i| shell_density[i]);
    let outer = mesh.cumulative(|i| shell_density[i] / mesh.radii[i]);
    let total = outer[mesh.len() - 1];
    let hartree = (0..mesh.len()).map(|i| enclosed[i] / mesh.radii[i] + total - outer[i]).collect();
    let local = (0..mesh.len()).map(|i| local_density(shell_density[i] / (4.0 * PI * mesh.radii[i].powi(2)))).collect();
    (hartree, local)
}

fn anderson(mesh: &LogMesh, history: &[(Vec<f64>, Vec<f64>)]) -> Vec<f64> {
    let (input, residual) = &history[history.len() - 1];
    let previous = &history[..history.len() - 1];
    let size = previous.len();
    let differences: Vec<Vec<f64>> =
        previous.iter().map(|(_, old)| residual.iter().zip(old).map(|(a, b)| a - b).collect()).collect();
    let dot = |a: &[f64], b: &[f64]| mesh.integrate(|i| a[i] * b[i] / (1.0 + mesh.radii[i].powi(2)));
    let mut matrix = vec![vec![0.0; size + 1]; size];
    for i in 0..size {
        for j in 0..size {
            matrix[i][j] = dot(&differences[i], &differences[j]);
        }
        matrix[i][i] *= 1.0 + 1e-10;
        matrix[i][size] = dot(&differences[i], residual);
    }
    let weights = solve_linear(matrix);
    (0..mesh.len())
        .map(|k| {
            let mut best_input = input[k];
            let mut best_residual = residual[k];
            for ((weight, (old, _)), difference) in weights.iter().zip(previous).zip(&differences) {
                best_input -= weight * (input[k] - old[k]);
                best_residual -= weight * difference[k];
            }
            best_input + MIXING * best_residual
        })
        .collect()
}

fn solve_linear(mut matrix: Vec<Vec<f64>>) -> Vec<f64> {
    let size = matrix.len();
    for column in 0..size {
        let pivot = (column..size).max_by(|&a, &b| matrix[a][column].abs().total_cmp(&matrix[b][column].abs()));
        let Some(pivot) = pivot.filter(|&row| matrix[row][column].abs() > 1e-300) else {
            return vec![0.0; size];
        };
        matrix.swap(column, pivot);
        for row in 0..size {
            if row != column {
                let above = matrix[column].clone();
                let ratio = matrix[row][column] / above[column];
                matrix[row].iter_mut().zip(&above).for_each(|(value, other)| *value -= ratio * other);
            }
        }
    }
    (0..size).map(|i| matrix[i][size] / matrix[i][i]).collect()
}
