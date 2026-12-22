use rayon::prelude::*;

use crate::error::{check_range, EngineError};
use crate::scene::{shell_colour, Mesh, Paint, PointColour, Rgb, Scene};

const EYE: [f32; 3] = [1.334, -3.596, 1.566];
const FIELD_OF_VIEW: f32 = 0.588;
const SAMPLES: usize = 2;
const CENTRE: Rgb = [0.0105, 0.0168, 0.0356];
const EDGE: Rgb = [0.0018, 0.0026, 0.0060];

struct Camera {
    right: [f32; 3],
    up: [f32; 3],
    back: [f32; 3],
    distance: f32,
    focal: f32,
    side: usize,
}

#[derive(Clone, Copy, Default)]
struct Projected {
    x: f32,
    y: f32,
    depth: f32,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let length = dot(a, a).sqrt().max(f32::MIN_POSITIVE);
    a.map(|v| v / length)
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

impl Camera {
    fn new(side: usize) -> Self {
        let back = unit(EYE);
        let right = unit(cross([0.0, 0.0, 1.0], back));
        Self {
            right,
            up: cross(back, right),
            back,
            distance: dot(EYE, EYE).sqrt(),
            focal: 0.5 * side as f32 / (0.5 * FIELD_OF_VIEW).tan(),
            side,
        }
    }

    fn rotate(&self, v: [f32; 3]) -> [f32; 3] {
        [dot(v, self.right), dot(v, self.up), dot(v, self.back)]
    }

    fn project(&self, point: [f32; 3]) -> Projected {
        let [x, y, z] = self.rotate(point);
        let depth = self.distance - z;
        let centre = 0.5 * self.side as f32;
        Projected { x: centre + self.focal * x / depth, y: centre - self.focal * y / depth, depth }
    }
}

pub fn render(scene: &Scene, paint: &Paint, size: usize, cut: bool) -> Result<Vec<u8>, EngineError> {
    check_range("size", size as f64, 64.0, 1600.0)?;
    let side = size * SAMPLES;
    let camera = Camera::new(side);
    let mut picture = background(side);
    match scene {
        Scene::Mesh(mesh) => draw_mesh(&mut picture, &camera, mesh, paint, cut),
        Scene::Points { positions, colour, extent, stretch } => {
            let colours: Vec<Rgb> = match colour {
                PointColour::Field(re, im) => re.iter().zip(im).map(|(&re, &im)| paint.colour(re, im)).collect(),
                PointColour::Groups(groups) => groups.iter().map(|&group| shell_colour(group)).collect(),
            };
            draw_points(&mut picture, &camera, positions, &colours, *extent, *stretch, cut);
        }
    }
    Ok(shrink(&picture, size))
}

fn background(side: usize) -> Vec<Rgb> {
    let centre = 0.5 * side as f32;
    (0..side * side)
        .into_par_iter()
        .map(|index| {
            let (x, y) = ((index % side) as f32 - centre, (index / side) as f32 - centre);
            let amount = (x.hypot(y) / (1.25 * centre)).min(1.0);
            std::array::from_fn(|i| CENTRE[i] + (EDGE[i] - CENTRE[i]) * amount)
        })
        .collect()
}

fn draw_mesh(picture: &mut [Rgb], camera: &Camera, mesh: &Mesh, paint: &Paint, cut: bool) {
    let side = camera.side;
    let place = |data: &[f32], i: usize, scale: f32| [0, 1, 2].map(|axis| data[3 * i + axis] * scale);
    let vertices = mesh.positions.len() / 3;
    let projected: Vec<Projected> =
        (0..vertices).into_par_iter().map(|i| camera.project(place(&mesh.positions, i, 1.0 / mesh.extent))).collect();
    let mut nearest = vec![f32::INFINITY; side * side];
    let mut hit: Vec<(u32, f32, f32)> = vec![(u32::MAX, 0.0, 0.0); side * side];
    for (triangle, corner) in mesh.indices.chunks_exact(3).enumerate() {
        let [a, b, c] = [0, 1, 2].map(|k| projected[corner[k] as usize]);
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area.abs() < 1e-9 {
            continue;
        }
        let span = |p: f32, q: f32, r: f32| {
            let low = p.min(q).min(r).floor().max(0.0) as usize;
            let high = p.max(q).max(r).ceil().clamp(0.0, side as f32 - 1.0) as usize;
            low..=high
        };
        for y in span(a.y, b.y, c.y) {
            for x in span(a.x, b.x, c.x) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let v = ((px - a.x) * (c.y - a.y) - (c.x - a.x) * (py - a.y)) / area;
                let w = ((b.x - a.x) * (py - a.y) - (px - a.x) * (b.y - a.y)) / area;
                let u = 1.0 - v - w;
                if u < 0.0 || v < 0.0 || w < 0.0 {
                    continue;
                }
                let depth = u * a.depth + v * b.depth + w * c.depth;
                let pixel = y * side + x;
                if depth >= nearest[pixel] {
                    continue;
                }
                if cut {
                    let height = |k: usize| mesh.positions[3 * corner[k] as usize + 1];
                    if u * height(0) + v * height(1) + w * height(2) < 0.0 {
                        continue;
                    }
                }
                nearest[pixel] = depth;
                hit[pixel] = (triangle as u32, v, w);
            }
        }
    }
    picture.par_iter_mut().zip(&hit).for_each(|(pixel, &(triangle, v, w))| {
        if triangle == u32::MAX {
            return;
        }
        let corner = [0, 1, 2].map(|k| mesh.indices[3 * triangle as usize + k] as usize);
        let weights = [1.0 - v - w, v, w];
        let blend = |data: &[f32]| (0..3).map(|k| weights[k] * data[corner[k]]).sum::<f32>();
        let mix = |data: &[f32]| -> [f32; 3] {
            std::array::from_fn(|axis| (0..3).map(|k| weights[k] * data[3 * corner[k] + axis]).sum())
        };
        let position = mix(&mesh.positions).map(|v| v / mesh.extent);
        let normal = camera.rotate(unit(mix(&mesh.normals)));
        let [x, y, z] = camera.rotate(position);
        let eye = unit([-x, -y, camera.distance - z]);
        *pixel = shade(paint.colour(blend(&mesh.re), blend(&mesh.im)), normal, eye);
    });
}

fn shade(base: Rgb, normal: [f32; 3], eye: [f32; 3]) -> Rgb {
    let inside = dot(normal, eye) < 0.0;
    let facing = if inside { normal.map(|v| -v) } else { normal };
    let key = unit([-0.45, 0.65, 0.75]);
    let fill = unit([0.8, -0.2, 0.5]);
    let halfway = unit(std::array::from_fn(|i| key[i] + eye[i]));
    let diffuse = 0.8 * dot(facing, key).max(0.0) + 0.24 * dot(facing, fill).max(0.0);
    let sky = 0.5 + 0.5 * facing[1];
    let shine = dot(facing, halfway).max(0.0).powi(48);
    let rim = (1.0 - dot(facing, eye).max(0.0)).powi(3);
    let strength = 0.16 + 0.14 * sky + diffuse;
    base.map(|v| {
        let lit = v * strength + if inside { 0.0 } else { 0.2 * shine + rim * (0.22 * v + 0.05) };
        if inside {
            0.55 * lit
        } else {
            lit
        }
    })
}

fn draw_points(
    picture: &mut [Rgb],
    camera: &Camera,
    positions: &[f32],
    colours: &[Rgb],
    extent: f32,
    stretch: bool,
    cut: bool,
) {
    let side = camera.side as i32;
    let count = colours.len().max(1) as f32;
    let radius = (0.0021 * camera.side as f32 * (60_000.0 / count).cbrt().clamp(0.7, 1.8)).max(0.9);
    let reach = radius.ceil() as i32;
    let strength = (0.22 + 7000.0 / count).min(0.8);
    for (point, colour) in positions.chunks_exact(3).zip(colours) {
        if cut && point[1] < 0.0 {
            continue;
        }
        let scaled = [point[0] / extent, point[1] / extent, point[2] / extent];
        let shrink = if stretch { 1.0 / dot(scaled, scaled).sqrt().max(1e-9).sqrt() } else { 1.0 };
        let place = camera.project(scaled.map(|v| v * shrink));
        if place.depth <= 0.1 {
            continue;
        }
        for y in place.y as i32 - reach..=place.y as i32 + reach {
            for x in place.x as i32 - reach..=place.x as i32 + reach {
                if !(0..side).contains(&x) || !(0..side).contains(&y) {
                    continue;
                }
                let away = (x as f32 + 0.5 - place.x).hypot(y as f32 + 0.5 - place.y) / radius;
                let weight = strength * (1.0 - away * away).max(0.0);
                let pixel = &mut picture[(y * side + x) as usize];
                for (channel, value) in pixel.iter_mut().zip(colour) {
                    *channel += weight * (value - *channel * 0.55);
                }
            }
        }
    }
}

fn shrink(picture: &[Rgb], size: usize) -> Vec<u8> {
    let side = size * SAMPLES;
    (0..size * size)
        .into_par_iter()
        .flat_map_iter(|index| {
            let (x, y) = (index % size * SAMPLES, index / size * SAMPLES);
            let mut sum = [0.0f32; 3];
            for dy in 0..SAMPLES {
                for dx in 0..SAMPLES {
                    let sample = picture[(y + dy) * side + x + dx];
                    sum.iter_mut().zip(sample).for_each(|(total, v)| *total += v.clamp(0.0, 1.0));
                }
            }
            sum.map(|v| (255.0 * (v / (SAMPLES * SAMPLES) as f32).powf(1.0 / 2.2)).round() as u8)
        })
        .collect()
}
