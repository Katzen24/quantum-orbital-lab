use std::f64::consts::TAU;

use rayon::prelude::*;

use crate::error::{check_range, EngineError};
use crate::harmonics::Basis;
use crate::legendre::Legendre;
use crate::orbital::{Orbital, Radial};

const RADIAL_NODES: usize = 6000;
const ANGULAR_NODES: usize = 4000;
const CHUNK: usize = 4096;
pub const MAX_POINTS: usize = 400_000;

#[derive(Clone, Copy, Debug)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Debug)]
pub struct InverseCdf {
    nodes: Vec<f64>,
    cumulative: Vec<f64>,
}

impl InverseCdf {
    pub fn new(nodes: Vec<f64>, density: impl Fn(f64) -> f64) -> Self {
        let mut cumulative = Vec::with_capacity(nodes.len());
        let mut total = 0.0;
        cumulative.push(0.0);
        for pair in nodes.windows(2) {
            let middle = density(0.5 * (pair[0] + pair[1]));
            total += (pair[1] - pair[0]) * (density(pair[0]) + 4.0 * middle + density(pair[1])) / 6.0;
            cumulative.push(total);
        }
        cumulative.iter_mut().for_each(|value| *value /= total);
        Self { nodes, cumulative }
    }

    pub fn draw(&self, random: &mut Random) -> f64 {
        let target = random.uniform();
        let upper = self.cumulative.partition_point(|&value| value <= target).clamp(1, self.nodes.len() - 1);
        let (low, high) = (self.cumulative[upper - 1], self.cumulative[upper]);
        let fraction = if high > low { (target - low) / (high - low) } else { 0.5 };
        self.nodes[upper - 1] + fraction * (self.nodes[upper] - self.nodes[upper - 1])
    }
}

#[derive(Clone, Debug)]
pub struct Sampler {
    radius: InverseCdf,
    cosine: Option<InverseCdf>,
    order: i32,
    basis: Basis,
}

impl Sampler {
    pub fn new(orbital: &Orbital) -> Self {
        let legendre = Legendre::new(orbital.l, orbital.m.unsigned_abs());
        let nodes = (0..=ANGULAR_NODES).map(|i| 2.0 * i as f64 / ANGULAR_NODES as f64 - 1.0).collect();
        let cosine =
            InverseCdf::new(nodes, |x| legendre.sample_at(x, ((1.0 - x) * (1.0 + x)).max(0.0).sqrt()).value.powi(2));
        Self { cosine: Some(cosine), order: orbital.m, basis: orbital.basis, ..Self::spherical(&orbital.radial) }
    }

    pub fn spherical(radial: &Radial) -> Self {
        let extent = radial.extent();
        let nodes = (0..=RADIAL_NODES).map(|i| extent * (i as f64 / RADIAL_NODES as f64).powi(2)).collect();
        let radius = InverseCdf::new(nodes, |r| (r * radial.value(r)).powi(2));
        Self { radius, cosine: None, order: 0, basis: Basis::Complex }
    }

    pub fn draw(&self, random: &mut Random) -> [f64; 3] {
        let r = self.radius.draw(random);
        let cosine = match &self.cosine {
            Some(table) => table.draw(random),
            None => 2.0 * random.uniform() - 1.0,
        };
        let phi = self.draw_azimuth(random);
        let sine = ((1.0 - cosine) * (1.0 + cosine)).max(0.0).sqrt();
        [r * sine * phi.cos(), r * sine * phi.sin(), r * cosine]
    }

    fn draw_azimuth(&self, random: &mut Random) -> f64 {
        if self.basis == Basis::Complex || self.order == 0 {
            return TAU * random.uniform();
        }
        let m = f64::from(self.order);
        loop {
            let phi = TAU * random.uniform();
            let wave = if self.order > 0 { (m * phi).cos() } else { (m * phi).sin() };
            if random.uniform() < wave * wave {
                return phi;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cloud {
    pub positions: Vec<f32>,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
    pub extent: f64,
    densities: Vec<f64>,
}

impl Cloud {
    pub fn threshold(&self, probability: f64) -> f64 {
        let mut sorted = self.densities.clone();
        sorted.sort_unstable_by(|a, b| b.total_cmp(a));
        let index = (probability * sorted.len() as f64) as usize;
        sorted[index.min(sorted.len() - 1)]
    }

    pub fn reach(&self, density: f64) -> f64 {
        self.positions
            .chunks_exact(3)
            .zip(&self.densities)
            .filter(|(_, &value)| value >= density)
            .flat_map(|(point, _)| point.iter().map(|v| f64::from(v.abs())))
            .fold(0.0, f64::max)
    }

    pub fn mean_radius(&self) -> f64 {
        let radii = self.positions.chunks_exact(3).map(norm);
        radii.sum::<f64>() / self.densities.len() as f64
    }
}

pub fn norm(point: &[f32]) -> f64 {
    point.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>().sqrt()
}

pub fn radius_quantile(positions: &[f32], fraction: f64) -> f64 {
    let mut radii: Vec<f64> = positions.chunks_exact(3).map(norm).collect();
    radii.sort_unstable_by(f64::total_cmp);
    radii[((radii.len() - 1) as f64 * fraction) as usize]
}

pub fn check_points(points: usize) -> Result<(), EngineError> {
    check_range("points", points as f64, 100.0, MAX_POINTS as f64)
}

pub fn draw_parallel<T: Send>(points: usize, seed: u64, draw: impl Fn(&mut Random) -> T + Sync) -> Vec<T> {
    (0..points.div_ceil(CHUNK))
        .into_par_iter()
        .flat_map_iter(|chunk| {
            let mut random = Random::new(Random::new(seed ^ (chunk as u64).wrapping_mul(0xa076_1d64_78bd_642f)).next());
            let count = CHUNK.min(points - chunk * CHUNK);
            (0..count).map(|_| draw(&mut random)).collect::<Vec<T>>()
        })
        .collect()
}

pub fn sample_cloud(orbital: &Orbital, points: usize, seed: u64) -> Result<Cloud, EngineError> {
    check_points(points)?;
    let sampler = Sampler::new(orbital);
    let drawn = draw_parallel(points, seed, |random| {
        let position = sampler.draw(random);
        (position, orbital.value(position))
    });
    let densities: Vec<f64> = drawn.iter().map(|(_, [re, im])| re * re + im * im).collect();
    let peak = densities.iter().copied().fold(0.0, f64::max).sqrt();
    let positions: Vec<f32> = drawn.iter().flat_map(|(point, _)| point.map(|v| v as f32)).collect();
    let extent = radius_quantile(&positions, 0.995);
    Ok(Cloud {
        re: drawn.iter().map(|(_, value)| (value[0] / peak) as f32).collect(),
        im: drawn.iter().map(|(_, value)| (value[1] / peak) as f32).collect(),
        positions,
        extent,
        densities,
    })
}
