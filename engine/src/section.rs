use std::f64::consts::{FRAC_PI_2, PI, TAU};

use rayon::prelude::*;

use crate::atom::view::{AtomView, Filling};
use crate::error::{check_range, EngineError};
use crate::harmonics::{Basis, Superposition};
use crate::orbital::{Orbital, Radial};
use crate::surface::Part;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plane {
    Vertical(f64),
    Horizontal,
}

#[derive(Clone, Debug)]
pub struct Section {
    pub plane: Plane,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct ShellSection {
    pub plane: Plane,
    pub strength: Vec<f32>,
    pub subshell: Vec<f32>,
}

impl Plane {
    pub fn parse(value: &str) -> Result<Option<Self>, EngineError> {
        match value {
            "auto" => Ok(None),
            "xz" => Ok(Some(Self::Vertical(0.0))),
            "yz" => Ok(Some(Self::Vertical(FRAC_PI_2))),
            "xy" => Ok(Some(Self::Horizontal)),
            _ => Err(EngineError::UnknownOption { kind: "plane", value: value.to_owned() }),
        }
    }

    pub fn point(self, across: f64, up: f64) -> [f64; 3] {
        match self {
            Self::Vertical(azimuth) => [across * azimuth.cos(), across * azimuth.sin(), up],
            Self::Horizontal => [across, up, 0.0],
        }
    }

    fn direction(self, angle: f64) -> (f64, f64, f64) {
        let (sine, cosine) = angle.sin_cos();
        match self {
            Self::Vertical(azimuth) => (cosine, sine.abs(), if sine < 0.0 { azimuth + PI } else { azimuth }),
            Self::Horizontal => (0.0, 1.0, FRAC_PI_2 - angle),
        }
    }
}

fn strength(value: [f64; 2], part: Part) -> f64 {
    match part {
        Part::Real => value[0].abs(),
        Part::Imaginary => value[1].abs(),
        Part::Magnitude | Part::Density => value[0].hypot(value[1]),
    }
}

pub fn best_vertical(harmonics: &Superposition, part: Part) -> Plane {
    let steps = 180;
    let peak_at = |step: usize| {
        let plane = Plane::Vertical(PI * step as f64 / steps as f64);
        (0..180)
            .map(|i| {
                let (cosine, sine, phi) = plane.direction(TAU * f64::from(i) / 180.0);
                strength(harmonics.evaluate_at(cosine, sine, phi), part)
            })
            .fold(0.0, f64::max)
    };
    let peaks: Vec<f64> = (0..steps).into_par_iter().map(peak_at).collect();
    let highest = peaks.iter().copied().fold(0.0, f64::max);
    let step = peaks.iter().position(|&peak| peak >= highest * (1.0 - 1e-9)).unwrap_or(0);
    Plane::Vertical(PI * step as f64 / steps as f64)
}

pub fn harmonic_outline(harmonics: &Superposition, part: Part, plane: Option<Plane>, samples: usize) -> Section {
    let plane = plane.unwrap_or_else(|| best_vertical(harmonics, part));
    let values: Vec<[f64; 2]> = (0..samples)
        .into_par_iter()
        .map(|i| {
            let (cosine, sine, phi) = plane.direction(TAU * i as f64 / samples as f64);
            harmonics.evaluate_at(cosine, sine, phi)
        })
        .collect();
    Section {
        plane,
        re: values.iter().map(|v| v[0] as f32).collect(),
        im: values.iter().map(|v| v[1] as f32).collect(),
    }
}

fn natural_plane(orbital: &Orbital) -> Plane {
    if orbital.basis == Basis::Real && orbital.m < 0 {
        Plane::Vertical(FRAC_PI_2 / f64::from(orbital.m.unsigned_abs()))
    } else {
        Plane::Vertical(0.0)
    }
}

fn check(size: usize, half_width: f64) -> Result<(), EngineError> {
    check_range("size", size as f64, 32.0, 512.0)?;
    check_range("half width", half_width, 1e-4, 1e4)
}

fn grid(size: usize, half_width: f64, stretch: bool) -> impl Fn(usize) -> (f64, f64) + Sync {
    move |index| {
        let place = |i: usize| 2.0 * (i as f64 + 0.5) / size as f64 - 1.0;
        let (across, up) = (place(index % size), -place(index / size));
        let scale = if stretch { half_width * across.hypot(up) } else { half_width };
        (across * scale, up * scale)
    }
}

pub fn orbital_section(
    orbital: &Orbital,
    plane: Option<Plane>,
    size: usize,
    half_width: f64,
) -> Result<Section, EngineError> {
    check(size, half_width)?;
    let plane = plane.unwrap_or_else(|| natural_plane(orbital));
    let place = grid(size, half_width, false);
    let values: Vec<[f64; 2]> = (0..size * size)
        .into_par_iter()
        .map(|index| {
            let (across, up) = place(index);
            orbital.value(plane.point(across, up))
        })
        .collect();
    let scale = 1.0 / orbital_peak(orbital, half_width).max(f64::MIN_POSITIVE);
    Ok(Section {
        plane,
        re: values.iter().map(|v| (v[0] * scale) as f32).collect(),
        im: values.iter().map(|v| (v[1] * scale) as f32).collect(),
    })
}

fn orbital_peak(orbital: &Orbital, half_width: f64) -> f64 {
    let radial =
        (0..400).map(|i| orbital.radial.value(half_width * (f64::from(i) + 0.5) / 400.0).abs()).fold(0.0, f64::max);
    let angular = (0..=180)
        .map(|i| {
            let phi = match natural_plane(orbital) {
                Plane::Vertical(azimuth) => azimuth,
                Plane::Horizontal => 0.0,
            };
            let [re, im] = orbital.angular.evaluate(PI * f64::from(i) / 180.0, phi);
            re.hypot(im)
        })
        .fold(0.0, f64::max);
    radial * angular
}

pub fn atom_section(
    atom: &AtomView,
    filling: Filling,
    plane: Option<Plane>,
    size: usize,
    half_width: f64,
    stretch: bool,
) -> Result<ShellSection, EngineError> {
    check(size, half_width)?;
    let plane = plane.unwrap_or(Plane::Vertical(0.0));
    let place = grid(size, half_width, stretch);
    let radials: Vec<Radial> = atom.subshells.iter().map(|view| Radial::Table(view.radial.clone())).collect();
    let mut layers: Vec<(usize, f64, Option<Orbital>)> = Vec::new();
    for (index, view) in atom.subshells.iter().enumerate() {
        match filling {
            Filling::Averaged => layers.push((index, f64::from(view.subshell.electrons), None)),
            Filling::Orbitals => {
                for (m, count) in view.subshell.orbital_occupations() {
                    let orbital = Orbital::new(radials[index].clone(), Basis::Real, view.subshell.l, m)?;
                    layers.push((index, f64::from(count), Some(orbital)));
                }
            }
        }
    }
    let values: Vec<(f64, usize)> = (0..size * size)
        .into_par_iter()
        .map(|index| {
            let (across, up) = place(index);
            let point = plane.point(across, up);
            let r = across.hypot(up);
            let mut shares = vec![0.0; radials.len()];
            for (subshell, electrons, orbital) in &layers {
                shares[*subshell] += electrons
                    * match orbital {
                        None => (r * radials[*subshell].value(r)).powi(2),
                        Some(orbital) => 4.0 * PI * (r * orbital.value(point)[0]).powi(2),
                    };
            }
            let main = (0..shares.len()).max_by(|&a, &b| shares[a].total_cmp(&shares[b])).unwrap_or(0);
            (shares.iter().sum(), main)
        })
        .collect();
    let peak = values.iter().map(|(total, _)| *total).fold(f64::MIN_POSITIVE, f64::max);
    Ok(ShellSection {
        plane,
        strength: values.iter().map(|(total, _)| (total / peak) as f32).collect(),
        subshell: values.iter().map(|(_, main)| *main as f32).collect(),
    })
}
