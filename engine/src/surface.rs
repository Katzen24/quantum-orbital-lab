use std::f64::consts::PI;
use std::str::FromStr;

use rayon::prelude::*;

use crate::error::{check_range, EngineError};
use crate::harmonics::{FieldRow, Superposition};

pub const MAX_SURFACE_DEGREE: u32 = 100;
const SAMPLES_PER_WAVE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Real,
    Imaginary,
    Magnitude,
    Density,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Lobes,
    Relief(f64),
    Sphere,
}

impl FromStr for Part {
    type Err = EngineError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "real" => Ok(Self::Real),
            "imaginary" => Ok(Self::Imaginary),
            "magnitude" => Ok(Self::Magnitude),
            "density" => Ok(Self::Density),
            _ => Err(EngineError::UnknownOption { kind: "part", value: value.to_owned() }),
        }
    }
}

impl Shape {
    pub fn parse(value: &str, relief: f64) -> Result<Self, EngineError> {
        match value {
            "lobes" => Ok(Self::Lobes),
            "relief" => {
                check_range("relief", relief, 0.0, 0.9)?;
                Ok(Self::Relief(relief))
            }
            "sphere" => Ok(Self::Sphere),
            _ => Err(EngineError::UnknownOption { kind: "shape", value: value.to_owned() }),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Surface {
    pub rows: usize,
    pub columns: usize,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
    pub peak: f64,
}

#[derive(Clone, Copy)]
struct Height {
    value: f64,
    theta: f64,
    phi: f64,
}

fn height(row: &FieldRow, j: usize, part: Part) -> Height {
    let (re, im) = (row.re[j], row.im[j]);
    let (re_t, im_t) = (row.re_theta[j], row.im_theta[j]);
    let (re_p, im_p) = (row.re_phi[j], row.im_phi[j]);
    match part {
        Part::Real => Height { value: re, theta: re_t, phi: re_p },
        Part::Imaginary => Height { value: im, theta: im_t, phi: im_p },
        Part::Density => Height {
            value: re * re + im * im,
            theta: 2.0 * (re * re_t + im * im_t),
            phi: 2.0 * (re * re_p + im * im_p),
        },
        Part::Magnitude => {
            let size = re.hypot(im);
            if size == 0.0 {
                Height { value: 0.0, theta: re_t.hypot(im_t), phi: re_p.hypot(im_p) }
            } else {
                Height { value: size, theta: (re * re_t + im * im_t) / size, phi: (re * re_p + im * im_p) / size }
            }
        }
    }
}

pub fn grid_size(harmonics: &Superposition, detail: usize) -> (usize, usize) {
    let degree = harmonics.max_degree() as usize;
    let orders = harmonics.orders();
    let highest = orders.last().copied().unwrap_or(0) as usize;
    let rows = detail.max(degree * SAMPLES_PER_WAVE / 2);
    let wanted = (2 * detail).max(highest * SAMPLES_PER_WAVE);
    let nonzero: Vec<usize> = orders.iter().map(|&m| m as usize).filter(|&m| m > 0).collect();
    let multiple = match nonzero.as_slice() {
        [single] => 4 * single,
        _ => 4,
    };
    (rows + 1, wanted.div_ceil(multiple) * multiple)
}

pub fn build_surface(
    harmonics: &Superposition,
    part: Part,
    shape: Shape,
    detail: usize,
) -> Result<Surface, EngineError> {
    check_range("detail", detail as f64, 16.0, 512.0)?;
    if harmonics.max_degree() > MAX_SURFACE_DEGREE {
        return Err(EngineError::DegreeTooHigh { degree: harmonics.max_degree(), limit: MAX_SURFACE_DEGREE });
    }
    let (rows, columns) = grid_size(harmonics, detail);
    let table = harmonics.trig_table(columns);
    let angles: Vec<(f64, f64)> = (0..rows)
        .map(|i| match i {
            0 => (0.0, 1.0),
            _ if i == rows - 1 => (0.0, -1.0),
            _ => (PI * i as f64 / (rows - 1) as f64).sin_cos(),
        })
        .collect();
    let fields: Vec<FieldRow> = angles.par_iter().map(|&(sine, cosine)| harmonics.row(cosine, sine, &table)).collect();
    let peak = fields
        .par_iter()
        .map(|row| (0..columns).map(|j| height(row, j, part).value.abs()).fold(0.0, f64::max))
        .reduce(|| 0.0, f64::max);
    if peak < 1e-12 {
        return Err(EngineError::ZeroFunction);
    }
    let magnitude_peak = fields
        .par_iter()
        .map(|row| row.re.iter().zip(&row.im).map(|(re, im)| re.hypot(*im)).fold(0.0, f64::max))
        .reduce(|| 0.0, f64::max);
    let circle: Vec<(f64, f64)> = (0..columns).map(|j| (2.0 * PI * j as f64 / columns as f64).sin_cos()).collect();

    let vertices = rows * columns;
    let mut positions = vec![0f32; 3 * vertices];
    let mut normals = vec![0f32; 3 * vertices];
    let mut re = vec![0f32; vertices];
    let mut im = vec![0f32; vertices];
    positions
        .par_chunks_mut(3 * columns)
        .zip(normals.par_chunks_mut(3 * columns))
        .zip(re.par_chunks_mut(columns).zip(im.par_chunks_mut(columns)))
        .zip(fields.par_iter().zip(&angles))
        .for_each(|(((positions, normals), (re, im)), (row, &(sine, cosine)))| {
            for (j, &(sin_phi, cos_phi)) in circle.iter().enumerate() {
                let field = height(row, j, part);
                let (radius, slope_theta, slope_phi) = match shape {
                    Shape::Lobes => {
                        let sign = if field.value < 0.0 { -1.0 } else { 1.0 };
                        let scale = sign / peak;
                        (field.value * scale, field.theta * scale, field.phi * scale)
                    }
                    Shape::Relief(depth) => {
                        let outer = 1.0 + depth;
                        let scale = depth / (peak * outer);
                        (1.0 / outer + field.value * scale, field.theta * scale, field.phi * scale)
                    }
                    Shape::Sphere => (1.0, 0.0, 0.0),
                };
                let radial = [sine * cos_phi, sine * sin_phi, cosine];
                let polar = [cosine * cos_phi, cosine * sin_phi, -sine];
                let azimuthal = [-sin_phi, cos_phi, 0.0];
                let mut normal = [0.0; 3];
                for axis in 0..3 {
                    normal[axis] = radius * radial[axis] - slope_theta * polar[axis] - slope_phi * azimuthal[axis];
                }
                let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
                if length < 1e-9 {
                    normal = radial;
                } else {
                    normal.iter_mut().for_each(|v| *v /= length);
                }
                for axis in 0..3 {
                    positions[3 * j + axis] = (radius * radial[axis]) as f32;
                    normals[3 * j + axis] = normal[axis] as f32;
                }
                match part {
                    Part::Real => re[j] = (row.re[j] / peak) as f32,
                    Part::Imaginary => re[j] = (row.im[j] / peak) as f32,
                    Part::Magnitude | Part::Density => {
                        re[j] = (row.re[j] / magnitude_peak) as f32;
                        im[j] = (row.im[j] / magnitude_peak) as f32;
                    }
                }
            }
        });
    Ok(Surface { rows, columns, positions, normals, re, im, peak })
}
