use orbital_engine::atom::view::{AtomView, Filling, Model};
use orbital_engine::harmonics::{Basis, Superposition, Term};
use orbital_engine::isosurface::build_isosurface;
use orbital_engine::model::{glb, stl};
use orbital_engine::orbital::Orbital;
use orbital_engine::render::render;
use orbital_engine::sampling::sample_cloud;
use orbital_engine::scene::{Paint, Scene};
use orbital_engine::section::{atom_section, harmonic_outline, orbital_section, Plane};
use orbital_engine::surface::{build_surface, Part, Shape};
use orbital_engine::EngineError;
use std::collections::HashMap;

fn harmonic(degree: u32, order: i32) -> Superposition {
    Superposition::new(Basis::Real, &[Term::unit(degree, order)]).unwrap()
}

fn paint() -> Paint {
    Paint::new("#3366ff", "#ffcc33", "sign").unwrap()
}

fn relief() -> Scene {
    build_surface(&harmonic(3, 2), Part::Real, Shape::Relief(0.3), 48).unwrap().into()
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[test]
fn printable_model_is_closed_and_has_the_requested_size() {
    let file = stl(relief().mesh().unwrap(), 80.0).unwrap();
    let count = word(&file, 80) as usize;
    assert_eq!(file.len(), 84 + 50 * count);
    let mut edges: HashMap<([u32; 3], [u32; 3]), i32> = HashMap::new();
    let mut widest = 0f32;
    let mut volume = 0f64;
    for facet in file[84..].chunks_exact(50) {
        let corner = |k: usize| [0, 1, 2].map(|axis| word(facet, 12 + 12 * k + 4 * axis));
        let place = |k: usize| corner(k).map(f32::from_bits);
        let (a, b, c) = (place(0).map(f64::from), place(1).map(f64::from), place(2).map(f64::from));
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
        for k in 0..3 {
            widest = widest.max(place(k).iter().map(|v| v * v).sum::<f32>().sqrt());
            let key = |p: [u32; 3]| p.map(|bits| if f32::from_bits(bits) == 0.0 { 0 } else { bits });
            let (from, to) = (key(corner(k)), key(corner((k + 1) % 3)));
            *edges.entry((from, to)).or_default() += 1;
            *edges.entry((to, from)).or_default() -= 1;
        }
    }
    assert!(edges.values().all(|&balance| balance == 0));
    assert!((widest - 40.0).abs() < 0.1, "{widest}");
    assert!(volume > 0.0);
}

#[test]
fn coloured_model_follows_the_container_layout() {
    let scene = relief();
    let mesh = scene.mesh().unwrap();
    let file = glb(mesh, &paint(), "Y \"3,2\"");
    assert_eq!(&file[..4], b"glTF");
    assert_eq!(word(&file, 8) as usize, file.len());
    let size = word(&file, 12) as usize;
    let json: serde_json::Value = serde_json::from_slice(&file[20..20 + size]).unwrap();
    assert_eq!(json["accessors"][3]["count"].as_u64().unwrap() as usize, mesh.indices.len());
    assert_eq!(word(&file, 20 + size) as u64, json["buffers"][0]["byteLength"].as_u64().unwrap());
    assert_eq!(json["nodes"][0]["name"], "Y 32");
}

#[test]
fn clouds_have_no_surface_to_export() {
    let orbital = Orbital::hydrogen(2, 1, 0, 1.0, Basis::Real).unwrap();
    let scene: Scene = sample_cloud(&orbital, 1000, 1).unwrap().into();
    assert_eq!(scene.mesh().unwrap_err(), EngineError::NoSurface);
}

#[test]
fn picture_shows_both_signs_on_a_dark_background() {
    let orbital = Orbital::hydrogen(2, 1, 0, 1.0, Basis::Real).unwrap();
    let scene: Scene = build_isosurface(&orbital, 0.9, 48).unwrap().into();
    let size = 200;
    let pixels = render(&scene, &paint(), size, false).unwrap();
    assert_eq!(pixels.len(), 3 * size * size);
    let at = |x: usize, y: usize| &pixels[3 * (y * size + x)..3 * (y * size + x) + 3];
    let (top, bottom, corner) = (at(100, 65), at(100, 135), at(2, 2));
    assert!(top[2] > top[0], "{top:?}");
    assert!(bottom[0] > bottom[2], "{bottom:?}");
    assert!(corner.iter().all(|&v| v < 40), "{corner:?}");
    assert!(render(&scene, &paint(), 5000, false).is_err());
}

#[test]
fn automatic_plane_goes_through_a_lobe() {
    for (degree, order) in [(2, -2), (3, -2), (3, 3), (5, 0)] {
        let outline = harmonic_outline(&harmonic(degree, order), Part::Real, None, 720);
        let peak = outline.re.iter().fold(0f32, |best, v| best.max(v.abs()));
        let surface = build_surface(&harmonic(degree, order), Part::Real, Shape::Lobes, 180).unwrap();
        assert!((f64::from(peak) / surface.peak - 1.0).abs() < 0.01, "{degree} {order}");
        let orbital = Orbital::hydrogen(degree + 1, degree, order, 1.0, Basis::Real).unwrap();
        let section = orbital_section(&orbital, None, 96, 60.0).unwrap();
        assert!(section.re.iter().any(|v| v.abs() > 0.3));
    }
    let empty = harmonic_outline(&harmonic(2, -2), Part::Real, Some(Plane::Vertical(0.0)), 90);
    assert!(empty.re.iter().all(|v| v.abs() < 1e-6));
}

#[test]
fn atom_section_orders_the_shells_from_the_nucleus_outwards() {
    let argon = AtomView::build(18, Model::SelfConsistent).unwrap();
    let size = 128;
    let section = atom_section(&argon, Filling::Averaged, None, size, 3.0, true).unwrap();
    let shells: Vec<u32> =
        (size / 2..size).map(|x| argon.subshells[section.subshell[size / 2 * size + x] as usize].subshell.n).collect();
    assert_eq!((shells[0], shells[size / 2 - 1]), (1, 3));
    assert!(shells.windows(2).all(|pair| pair[1] >= pair[0]), "{shells:?}");
}
