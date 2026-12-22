use crate::atom::view::AtomCloud;
use crate::error::EngineError;
use crate::isosurface::Isosurface;
use crate::sampling::Cloud;
use crate::surface::Surface;

pub type Rgb = [f32; 3];

const NEUTRAL: Rgb = [0.485, 0.521, 0.578];
const SHELLS: [&str; 7] = ["#338ced", "#e76624", "#00a888", "#d28e05", "#e24d8b", "#0aac23", "#9887ef"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colouring {
    Sign,
    Value,
    Phase,
}

#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub positive: Rgb,
    pub negative: Rgb,
    pub colouring: Colouring,
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
    pub indices: Vec<u32>,
    pub extent: f32,
}

#[derive(Clone, Debug)]
pub enum PointColour {
    Field(Vec<f32>, Vec<f32>),
    Groups(Vec<usize>),
}

#[derive(Clone, Debug)]
pub enum Scene {
    Mesh(Mesh),
    Points { positions: Vec<f32>, colour: PointColour, extent: f32, stretch: bool },
}

impl Paint {
    pub fn new(positive: &str, negative: &str, colouring: &str) -> Result<Self, EngineError> {
        let colouring = match colouring {
            "sign" => Colouring::Sign,
            "value" => Colouring::Value,
            "phase" => Colouring::Phase,
            _ => return Err(EngineError::UnknownOption { kind: "colouring", value: colouring.to_owned() }),
        };
        Ok(Self { positive: parse_hex(positive)?, negative: parse_hex(negative)?, colouring })
    }

    pub fn colour(&self, re: f32, im: f32) -> Rgb {
        if self.colouring == Colouring::Phase {
            let angle = im.atan2(re);
            return [0.0, -2.0944, 2.0944].map(|shift: f32| (0.56 + 0.4 * (angle + shift).cos()).powf(2.2));
        }
        let target = if re >= 0.0 { self.positive } else { self.negative };
        if self.colouring == Colouring::Sign {
            return target;
        }
        let amount = re.abs().min(1.0);
        std::array::from_fn(|i| NEUTRAL[i] + (target[i] - NEUTRAL[i]) * amount)
    }
}

pub fn shell_colour(index: usize) -> Rgb {
    parse_hex(SHELLS[index % SHELLS.len()]).unwrap_or(NEUTRAL)
}

fn parse_hex(value: &str) -> Result<Rgb, EngineError> {
    let unknown = || EngineError::UnknownOption { kind: "colour", value: value.to_owned() };
    let digits = value.strip_prefix('#').filter(|d| d.len() == 6 && d.is_ascii()).ok_or_else(unknown)?;
    let mut channels = [0.0; 3];
    for (i, channel) in channels.iter_mut().enumerate() {
        let byte = u8::from_str_radix(&digits[2 * i..2 * i + 2], 16).map_err(|_| unknown())?;
        *channel = (f32::from(byte) / 255.0).powf(2.2);
    }
    Ok(channels)
}

impl From<Surface> for Scene {
    fn from(surface: Surface) -> Self {
        let (rows, columns) = (surface.rows as u32, surface.columns as u32);
        let mut indices = Vec::with_capacity(6 * surface.rows * surface.columns);
        for i in 0..rows - 1 {
            for j in 0..columns {
                let next = (j + 1) % columns;
                let [a, b, c, d] =
                    [i * columns + j, (i + 1) * columns + j, (i + 1) * columns + next, i * columns + next];
                if i + 2 < rows {
                    indices.extend([a, b, c]);
                }
                if i > 0 {
                    indices.extend([a, c, d]);
                }
            }
        }
        Self::Mesh(Mesh {
            positions: surface.positions,
            normals: surface.normals,
            re: surface.re,
            im: surface.im,
            indices,
            extent: 1.0,
        })
    }
}

impl From<Isosurface> for Scene {
    fn from(surface: Isosurface) -> Self {
        Self::Mesh(Mesh {
            positions: surface.positions,
            normals: surface.normals,
            re: surface.re,
            im: surface.im,
            indices: surface.indices,
            extent: surface.extent as f32,
        })
    }
}

impl From<Cloud> for Scene {
    fn from(cloud: Cloud) -> Self {
        Self::Points {
            extent: cloud.extent as f32,
            positions: cloud.positions,
            colour: PointColour::Field(cloud.re, cloud.im),
            stretch: false,
        }
    }
}

impl Scene {
    pub fn atom(cloud: AtomCloud, groups: &[usize], stretch: bool) -> Self {
        let colour = PointColour::Groups(cloud.subshell.iter().map(|&s| groups[s as usize]).collect());
        Self::Points { extent: cloud.extent as f32, positions: cloud.positions, colour, stretch }
    }

    pub fn mesh(&self) -> Result<&Mesh, EngineError> {
        match self {
            Self::Mesh(mesh) => Ok(mesh),
            Self::Points { .. } => Err(EngineError::NoSurface),
        }
    }
}
