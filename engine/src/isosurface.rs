use rayon::prelude::*;

use crate::error::{check_range, EngineError};
use crate::harmonics::Basis;
use crate::orbital::Orbital;
use crate::sampling::sample_cloud;

const THRESHOLD_POINTS: usize = 60_000;
const THRESHOLD_SEED: u64 = 7;

#[derive(Clone, Debug, Default)]
pub struct Isosurface {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
    pub indices: Vec<u32>,
    pub threshold: f64,
    pub extent: f64,
}

struct Grid {
    cells: usize,
    half_width: f64,
}

impl Grid {
    fn step(&self) -> f64 {
        2.0 * self.half_width / self.cells as f64
    }

    fn coordinate(&self, index: usize) -> f64 {
        -self.half_width + index as f64 * self.step()
    }

    fn point(&self, [i, j, k]: [usize; 3]) -> [f64; 3] {
        [self.coordinate(i), self.coordinate(j), self.coordinate(k)]
    }

    fn corner(&self, [i, j, k]: [usize; 3]) -> usize {
        let side = self.cells + 1;
        (i * side + j) * side + k
    }

    fn cell(&self, [i, j, k]: [usize; 3]) -> usize {
        (i * self.cells + j) * self.cells + k
    }
}

pub fn build_isosurface(orbital: &Orbital, probability: f64, cells: usize) -> Result<Isosurface, EngineError> {
    check_range("probability", probability, 0.05, 0.99)?;
    check_range("cells", cells as f64, 24.0, 200.0)?;
    let cloud = sample_cloud(orbital, THRESHOLD_POINTS, THRESHOLD_SEED)?;
    let density = cloud.threshold(probability);
    let level = density.sqrt();
    let grid = Grid { cells, half_width: 1.12 * cloud.reach(density) };
    let side = cells + 1;
    let field: Vec<[f64; 2]> = (0..side * side * side)
        .into_par_iter()
        .map(|index| orbital.value(grid.point([index / (side * side), index / side % side, index % side])))
        .collect();

    let mut surface = Isosurface { threshold: density, ..Isosurface::default() };
    match orbital.basis {
        Basis::Complex => {
            let excess: Vec<f64> = field.iter().map(|[re, im]| re.hypot(*im) - level).collect();
            let probe = |p: [f64; 3]| {
                let [re, im] = orbital.value(p);
                re.hypot(im) - level
            };
            append_level_set(&mut surface, &grid, &excess, &probe);
        }
        Basis::Real => {
            for sign in [1.0, -1.0] {
                let excess: Vec<f64> = field.iter().map(|[re, _]| sign * re - level).collect();
                let probe = |p: [f64; 3]| sign * orbital.value(p)[0] - level;
                append_level_set(&mut surface, &grid, &excess, &probe);
            }
        }
    }
    let colours: Vec<[f64; 2]> = surface
        .positions
        .par_chunks_exact(3)
        .map(|p| {
            let [re, im] = orbital.value([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
            let size = re.hypot(im).max(f64::MIN_POSITIVE);
            [re / size, im / size]
        })
        .collect();
    surface.re = colours.iter().map(|value| value[0] as f32).collect();
    surface.im = colours.iter().map(|value| value[1] as f32).collect();
    surface.extent = surface.positions.chunks_exact(3).map(crate::sampling::norm).fold(0.0, f64::max);
    Ok(surface)
}

fn append_level_set(surface: &mut Isosurface, grid: &Grid, excess: &[f64], probe: &(dyn Fn([f64; 3]) -> f64 + Sync)) {
    let n = grid.cells;
    let found: Vec<(usize, [f64; 3])> = (0..n * n * n)
        .into_par_iter()
        .filter_map(|index| {
            let cell = [index / (n * n), index / n % n, index % n];
            crossing_centre(grid, excess, cell).map(|centre| (index, centre))
        })
        .collect();
    let base = surface.positions.len() / 3;
    let mut vertex_of = vec![u32::MAX; n * n * n];
    for (offset, (cell, _)) in found.iter().enumerate() {
        vertex_of[*cell] = (base + offset) as u32;
    }
    let refined: Vec<([f64; 3], [f64; 3])> =
        found.par_iter().map(|&(_, centre)| refine(centre, grid.step(), probe)).collect();
    for (position, normal) in refined {
        surface.positions.extend(position.map(|v| v as f32));
        surface.normals.extend(normal.map(|v| v as f32));
    }
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let here = [i, j, k];
                let inside = excess[grid.corner(here)] > 0.0;
                for axis in 0..3 {
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    if here[u] == 0 || here[v] == 0 {
                        continue;
                    }
                    let mut end = here;
                    end[axis] += 1;
                    if (excess[grid.corner(end)] > 0.0) == inside {
                        continue;
                    }
                    let quad = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(du, dv)| {
                        let mut cell = here;
                        cell[u] -= du;
                        cell[v] -= dv;
                        vertex_of[grid.cell(cell)]
                    });
                    let [a, b, c, d] = quad;
                    if inside {
                        surface.indices.extend([a, b, c, a, c, d]);
                    } else {
                        surface.indices.extend([a, c, b, a, d, c]);
                    }
                }
            }
        }
    }
}

fn crossing_centre(grid: &Grid, excess: &[f64], [i, j, k]: [usize; 3]) -> Option<[f64; 3]> {
    let corner = |c: usize| [i + (c & 1), j + (c >> 1 & 1), k + (c >> 2 & 1)];
    let values: [f64; 8] = std::array::from_fn(|c| excess[grid.corner(corner(c))]);
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    for a in 0..8usize {
        for axis in 0..3 {
            let b = a | 1 << axis;
            if a == b || (values[a] > 0.0) == (values[b] > 0.0) {
                continue;
            }
            let fraction = values[a] / (values[a] - values[b]);
            let (from, to) = (grid.point(corner(a)), grid.point(corner(b)));
            for d in 0..3 {
                sum[d] += from[d] + fraction * (to[d] - from[d]);
            }
            count += 1.0;
        }
    }
    (count > 0.0).then(|| sum.map(|v| v / count))
}

fn refine(start: [f64; 3], step: f64, probe: &(dyn Fn([f64; 3]) -> f64 + Sync)) -> ([f64; 3], [f64; 3]) {
    let mut point = start;
    let mut slope = gradient(point, step, probe);
    for _ in 0..3 {
        let squared: f64 = slope.iter().map(|v| v * v).sum();
        if squared == 0.0 {
            break;
        }
        let shift = probe(point) / squared;
        for axis in 0..3 {
            let moved = point[axis] - shift * slope[axis];
            point[axis] = moved.clamp(start[axis] - 0.5 * step, start[axis] + 0.5 * step);
        }
        slope = gradient(point, step, probe);
    }
    let length = slope.iter().map(|v| v * v).sum::<f64>().sqrt().max(f64::MIN_POSITIVE);
    (point, slope.map(|v| -v / length))
}

fn gradient(point: [f64; 3], step: f64, probe: &(dyn Fn([f64; 3]) -> f64 + Sync)) -> [f64; 3] {
    let offset = 0.02 * step;
    std::array::from_fn(|axis| {
        let (mut ahead, mut behind) = (point, point);
        ahead[axis] += offset;
        behind[axis] -= offset;
        (probe(ahead) - probe(behind)) / (2.0 * offset)
    })
}
