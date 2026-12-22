#[derive(Clone, Debug)]
pub struct LogMesh {
    pub step: f64,
    pub radii: Vec<f64>,
}

impl LogMesh {
    pub fn for_nucleus(charge: f64, points: usize) -> Self {
        Self::spanning(1e-6 / charge, 80.0, points)
    }

    pub fn spanning(first: f64, last: f64, points: usize) -> Self {
        let step = (last / first).ln() / (points - 1) as f64;
        let radii = (0..points).map(|i| first * (step * i as f64).exp()).collect();
        Self { step, radii }
    }

    pub fn len(&self) -> usize {
        self.radii.len()
    }

    pub fn is_empty(&self) -> bool {
        self.radii.is_empty()
    }

    pub fn integrate(&self, integrand: impl Fn(usize) -> f64) -> f64 {
        self.step * (0..self.len()).map(|i| integrand(i) * self.radii[i]).sum::<f64>()
    }

    pub fn cumulative(&self, integrand: impl Fn(usize) -> f64) -> Vec<f64> {
        let n = self.len();
        let f: Vec<f64> = (0..n).map(|i| integrand(i) * self.radii[i]).collect();
        let mut total = 0.0;
        let mut result = vec![0.0; n];
        for i in 1..n {
            total += if i == 1 || i == n - 1 {
                0.5 * (f[i - 1] + f[i])
            } else {
                (13.0 * (f[i - 1] + f[i]) - f[i - 2] - f[i + 1]) / 24.0
            };
            result[i] = self.step * total;
        }
        result
    }
}

#[derive(Clone, Debug)]
pub struct BoundState {
    pub energy: f64,
    pub reduced: Vec<f64>,
}

enum Trial {
    TooHigh,
    TooLow,
    Correction(f64, Vec<f64>),
}

pub fn bound_state(mesh: &LogMesh, potential: &[f64], n: u32, l: u32, guess: Option<f64>) -> Option<BoundState> {
    let deepest = (0..mesh.len())
        .map(|i| potential[i] + 0.5 * (f64::from(l) + 0.5).powi(2) / mesh.radii[i].powi(2))
        .fold(f64::INFINITY, f64::min);
    let (mut low, mut high) = (deepest, -1e-7);
    if low >= high {
        return None;
    }
    let mut energy = guess.filter(|e| (low..high).contains(e)).unwrap_or(0.5 * (low + high));
    for _ in 0..400 {
        match attempt(mesh, potential, n - l - 1, l, energy) {
            Trial::TooHigh => high = energy,
            Trial::TooLow => low = energy,
            Trial::Correction(shift, reduced) => {
                if shift.abs() < 1e-12 * energy.abs().max(1e-2) {
                    return Some(BoundState { energy, reduced });
                }
                if shift > 0.0 {
                    low = energy;
                } else {
                    high = energy;
                }
                let next = energy + shift;
                if next > low && next < high {
                    energy = next;
                    continue;
                }
            }
        }
        if high - low < 1e-14 * low.abs() {
            return None;
        }
        energy = if low < 0.0 && high < 0.0 && low / high > 4.0 { -(low * high).sqrt() } else { 0.5 * (low + high) };
    }
    None
}

fn attempt(mesh: &LogMesh, potential: &[f64], nodes: u32, l: u32, energy: f64) -> Trial {
    let barrier = (f64::from(l) + 0.5).powi(2);
    let curvature: Vec<f64> =
        mesh.radii.iter().zip(potential).map(|(r, v)| barrier + 2.0 * r * r * (v - energy)).collect();
    let Some(turning) = curvature.iter().rposition(|&q| q < 0.0) else {
        return Trial::TooLow;
    };
    let decay = (-2.0 * energy).sqrt();
    let reach = mesh.radii[turning] + 36.0 / decay;
    let last = mesh.radii.partition_point(|&r| r < reach).min(mesh.len() - 1);
    let matching = turning.clamp(2, last.saturating_sub(3).max(2));
    let h2 = mesh.step * mesh.step;
    let factor = |i: usize| 1.0 - h2 * curvature[i] / 12.0;

    let mut wave = vec![0.0; mesh.len()];
    let power = f64::from(l) + 0.5;
    wave[0] = 1.0;
    wave[1] = (power * mesh.step).exp();
    let mut crossings = 0;
    for i in 1..matching {
        wave[i + 1] = ((12.0 - 10.0 * factor(i)) * wave[i] - factor(i - 1) * wave[i - 1]) / factor(i + 1);
        if wave[i + 1] * wave[i] < 0.0 {
            crossings += 1;
        }
        if wave[i + 1].abs() > 1e200 {
            wave[..=i + 1].iter_mut().for_each(|w| *w *= 1e-200);
        }
    }
    if crossings > nodes {
        return Trial::TooHigh;
    }
    if crossings < nodes {
        return Trial::TooLow;
    }
    let outward = wave[matching];
    wave[last] = 0.0;
    wave[last - 1] = 1e-30;
    for i in (matching + 1..last).rev() {
        wave[i - 1] = ((12.0 - 10.0 * factor(i)) * wave[i] - factor(i + 1) * wave[i + 1]) / factor(i - 1);
    }
    let scale = outward / wave[matching];
    wave[matching..=last].iter_mut().for_each(|w| *w *= scale);

    let squared = mesh.step * wave.iter().zip(&mesh.radii).map(|(w, r)| (w * r).powi(2)).sum::<f64>();
    let kink = factor(matching + 1) * wave[matching + 1] + factor(matching - 1) * wave[matching - 1]
        - (12.0 - 10.0 * factor(matching)) * wave[matching];
    let shift = -kink * wave[matching] / (2.0 * mesh.step * squared);
    let sign = if wave[0] < 0.0 { -1.0 } else { 1.0 };
    let norm = sign / squared.sqrt();
    let reduced = wave.iter().zip(&mesh.radii).map(|(w, r)| norm * w * r.sqrt()).collect();
    Trial::Correction(shift, reduced)
}
