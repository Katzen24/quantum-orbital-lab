use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};

use crate::atom::elements::{Element, MAX_ATOMIC_NUMBER};
use crate::atom::reliability::assess;
use crate::atom::view::{AtomView, Model};
use crate::error::EngineError;
use crate::harmonics::{Superposition, Term, MAX_DEGREE};
use crate::hydrogen::{HydrogenRadial, BOHR_PM, HARTREE_EV, MAX_PRINCIPAL};
use crate::isosurface::{build_isosurface, Isosurface};
use crate::model;
use crate::orbital::Orbital;
use crate::render::render;
use crate::sampling::{sample_cloud, Cloud};
use crate::scene::{Paint, Scene};
use crate::section::{atom_section, harmonic_outline, orbital_section, Plane, Section};
use crate::surface::{build_surface, Shape, MAX_SURFACE_DEGREE};
use crate::validation;

type RawTerm = (u32, i32, f64, f64);
type Payload<'py> = (Bound<'py, PyDict>, Bound<'py, PyBytes>);

impl From<EngineError> for PyErr {
    fn from(error: EngineError) -> Self {
        PyValueError::new_err(error.to_string())
    }
}

#[derive(Default)]
struct Buffers {
    layout: Vec<(&'static str, &'static str, usize)>,
    bytes: Vec<u8>,
}

impl Buffers {
    fn floats(mut self, name: &'static str, values: &[f32]) -> Self {
        self.layout.push((name, "f32", values.len()));
        self.bytes.reserve(4 * values.len());
        values.iter().for_each(|v| self.bytes.extend_from_slice(&v.to_le_bytes()));
        self
    }

    fn integers(mut self, name: &'static str, values: &[u32]) -> Self {
        self.layout.push((name, "u32", values.len()));
        self.bytes.reserve(4 * values.len());
        values.iter().for_each(|v| self.bytes.extend_from_slice(&v.to_le_bytes()));
        self
    }

    fn finish<'py>(self, py: Python<'py>, meta: Bound<'py, PyDict>) -> PyResult<Payload<'py>> {
        meta.set_item("layout", self.layout)?;
        Ok((meta, PyBytes::new(py, &self.bytes)))
    }
}

fn superposition(terms: Vec<RawTerm>, basis: &str) -> PyResult<Superposition> {
    let terms: Vec<Term> =
        terms.into_iter().map(|(degree, order, amplitude, phase)| Term { degree, order, amplitude, phase }).collect();
    Ok(Superposition::new(basis.parse()?, &terms)?)
}

fn plane_name(plane: Plane) -> (&'static str, f64) {
    match plane {
        Plane::Vertical(azimuth) => ("vertical", azimuth),
        Plane::Horizontal => ("horizontal", 0.0),
    }
}

fn section_payload(py: Python<'_>, section: Section) -> PyResult<Payload<'_>> {
    let meta = PyDict::new(py);
    meta.set_item("plane", plane_name(section.plane))?;
    Buffers::default().floats("re", &section.re).floats("im", &section.im).finish(py, meta)
}

fn cloud_payload(py: Python<'_>, cloud: Cloud) -> PyResult<Payload<'_>> {
    let meta = PyDict::new(py);
    meta.set_item("kind", "points")?;
    meta.set_item("extent", cloud.extent)?;
    meta.set_item("points", cloud.re.len())?;
    meta.set_item("sampled_mean_radius", cloud.mean_radius())?;
    Buffers::default()
        .floats("positions", &cloud.positions)
        .floats("re", &cloud.re)
        .floats("im", &cloud.im)
        .finish(py, meta)
}

fn isosurface_payload(py: Python<'_>, surface: Isosurface) -> PyResult<Payload<'_>> {
    let meta = PyDict::new(py);
    meta.set_item("kind", "mesh")?;
    meta.set_item("extent", surface.extent)?;
    meta.set_item("threshold", surface.threshold)?;
    meta.set_item("triangles", surface.indices.len() / 3)?;
    Buffers::default()
        .floats("positions", &surface.positions)
        .floats("normals", &surface.normals)
        .floats("re", &surface.re)
        .floats("im", &surface.im)
        .integers("indices", &surface.indices)
        .finish(py, meta)
}

#[pyfunction]
fn harmonic_surface<'py>(
    py: Python<'py>,
    terms: Vec<RawTerm>,
    basis: &str,
    part: &str,
    shape: &str,
    relief: f64,
    detail: usize,
) -> PyResult<Payload<'py>> {
    let harmonics = superposition(terms, basis)?;
    let part = part.parse()?;
    let shape = Shape::parse(shape, relief)?;
    let surface = py.detach(|| build_surface(&harmonics, part, shape, detail))?;
    let meta = PyDict::new(py);
    meta.set_item("kind", "grid")?;
    meta.set_item("extent", 1.0)?;
    meta.set_item("rows", surface.rows)?;
    meta.set_item("columns", surface.columns)?;
    meta.set_item("peak", surface.peak)?;
    meta.set_item("squared_norm", harmonics.squared_norm())?;
    meta.set_item("integrated_square", harmonics.integrated_square())?;
    Buffers::default()
        .floats("positions", &surface.positions)
        .floats("normals", &surface.normals)
        .floats("re", &surface.re)
        .floats("im", &surface.im)
        .finish(py, meta)
}

#[pyfunction]
fn harmonic_value(terms: Vec<RawTerm>, basis: &str, theta: f64, phi: f64) -> PyResult<(f64, f64)> {
    let [re, im] = superposition(terms, basis)?.evaluate(theta, phi);
    Ok((re, im))
}

#[pyfunction]
fn hydrogen_radial(n: u32, l: u32, charge: f64, r: f64) -> PyResult<f64> {
    Ok(HydrogenRadial::new(n, l, charge)?.value(r))
}

#[pyfunction]
fn hydrogen_facts(py: Python<'_>, n: u32, l: u32, charge: f64) -> PyResult<Bound<'_, PyDict>> {
    let radial = HydrogenRadial::new(n, l, charge)?;
    let limit = radial.extent();
    let radii: Vec<f64> = (0..400).map(|i| limit * f64::from(i) / 399.0).collect();
    let density: Vec<f64> = radii.iter().map(|&r| (r * radial.value(r)).powi(2)).collect();
    let facts = PyDict::new(py);
    facts.set_item("energy_hartree", radial.energy())?;
    facts.set_item("energy_ev", radial.energy() * HARTREE_EV)?;
    facts.set_item("mean_radius", radial.mean_radius())?;
    facts.set_item("radial_nodes", n - l - 1)?;
    facts.set_item("angular_nodes", l)?;
    facts.set_item("degeneracy", 2 * n * n)?;
    facts.set_item("radii", radii)?;
    facts.set_item("density", density)?;
    Ok(facts)
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn hydrogen_cloud<'py>(
    py: Python<'py>,
    n: u32,
    l: u32,
    m: i32,
    charge: f64,
    basis: &str,
    points: usize,
    seed: u64,
) -> PyResult<Payload<'py>> {
    let orbital = Orbital::hydrogen(n, l, m, charge, basis.parse()?)?;
    let cloud = py.detach(|| sample_cloud(&orbital, points, seed))?;
    cloud_payload(py, cloud)
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn hydrogen_isosurface<'py>(
    py: Python<'py>,
    n: u32,
    l: u32,
    m: i32,
    charge: f64,
    basis: &str,
    probability: f64,
    cells: usize,
) -> PyResult<Payload<'py>> {
    let orbital = Orbital::hydrogen(n, l, m, charge, basis.parse()?)?;
    let surface = py.detach(|| build_isosurface(&orbital, probability, cells))?;
    isosurface_payload(py, surface)
}

#[pyfunction]
fn harmonic_section<'py>(
    py: Python<'py>,
    terms: Vec<RawTerm>,
    basis: &str,
    part: &str,
    plane: &str,
) -> PyResult<Payload<'py>> {
    let harmonics = superposition(terms, basis)?;
    let part = part.parse()?;
    let plane = Plane::parse(plane)?;
    let section = py.detach(|| harmonic_outline(&harmonics, part, plane, 1440));
    section_payload(py, section)
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn hydrogen_section<'py>(
    py: Python<'py>,
    n: u32,
    l: u32,
    m: i32,
    charge: f64,
    basis: &str,
    plane: &str,
    size: usize,
    half_width: f64,
) -> PyResult<Payload<'py>> {
    let orbital = Orbital::hydrogen(n, l, m, charge, basis.parse()?)?;
    let plane = Plane::parse(plane)?;
    let section = py.detach(|| orbital_section(&orbital, plane, size, half_width))?;
    section_payload(py, section)
}

#[pyclass(frozen, name = "Scene")]
struct PyScene {
    scene: Scene,
}

#[pymethods]
impl PyScene {
    #[staticmethod]
    fn harmonic(
        py: Python<'_>,
        terms: Vec<RawTerm>,
        basis: &str,
        part: &str,
        shape: &str,
        relief: f64,
        detail: usize,
    ) -> PyResult<Self> {
        let harmonics = superposition(terms, basis)?;
        let part = part.parse()?;
        let shape = Shape::parse(shape, relief)?;
        Ok(Self { scene: py.detach(|| build_surface(&harmonics, part, shape, detail))?.into() })
    }

    #[staticmethod]
    fn hydrogen_cloud(
        py: Python<'_>,
        n: u32,
        l: u32,
        m: i32,
        charge: f64,
        basis: &str,
        points: usize,
    ) -> PyResult<Self> {
        let orbital = Orbital::hydrogen(n, l, m, charge, basis.parse()?)?;
        Ok(Self { scene: py.detach(|| sample_cloud(&orbital, points, 1))?.into() })
    }

    #[staticmethod]
    #[allow(clippy::too_many_arguments)]
    fn hydrogen_surface(
        py: Python<'_>,
        n: u32,
        l: u32,
        m: i32,
        charge: f64,
        basis: &str,
        probability: f64,
        cells: usize,
    ) -> PyResult<Self> {
        let orbital = Orbital::hydrogen(n, l, m, charge, basis.parse()?)?;
        Ok(Self { scene: py.detach(|| build_isosurface(&orbital, probability, cells))?.into() })
    }

    fn picture<'py>(
        &self,
        py: Python<'py>,
        positive: &str,
        negative: &str,
        colouring: &str,
        size: usize,
        cut: bool,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let paint = Paint::new(positive, negative, colouring)?;
        let pixels = py.detach(|| render(&self.scene, &paint, size, cut))?;
        Ok(PyBytes::new(py, &pixels))
    }

    fn stl<'py>(&self, py: Python<'py>, millimetres: f64) -> PyResult<Bound<'py, PyBytes>> {
        Ok(PyBytes::new(py, &model::stl(self.scene.mesh()?, millimetres)?))
    }

    fn glb<'py>(
        &self,
        py: Python<'py>,
        positive: &str,
        negative: &str,
        colouring: &str,
        name: &str,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let paint = Paint::new(positive, negative, colouring)?;
        Ok(PyBytes::new(py, &model::glb(self.scene.mesh()?, &paint, name)))
    }
}

#[pyclass(frozen)]
struct Atom {
    view: AtomView,
}

#[pymethods]
impl Atom {
    #[new]
    fn new(py: Python<'_>, atomic_number: u32, model: &str) -> PyResult<Self> {
        let model: Model = model.parse()?;
        Ok(Self { view: py.detach(|| AtomView::build(atomic_number, model))? })
    }

    fn summary<'py>(&self, py: Python<'py>, limit: f64) -> PyResult<Bound<'py, PyDict>> {
        let summary = element_dict(py, &self.view.element)?;
        let curves = self.view.curves(limit);
        let subshells = PyList::empty(py);
        for (view, density) in self.view.subshells.iter().zip(curves.subshells) {
            let entry = PyDict::new(py);
            entry.set_item("label", view.subshell.to_string())?;
            entry.set_item("n", view.subshell.n)?;
            entry.set_item("l", view.subshell.l)?;
            entry.set_item("electrons", view.subshell.electrons)?;
            entry.set_item("capacity", view.subshell.capacity())?;
            entry.set_item("energy_hartree", view.energy)?;
            entry.set_item("energy_ev", view.energy * HARTREE_EV)?;
            entry.set_item("mean_radius", view.mean_radius)?;
            entry.set_item("effective_charge", view.effective_charge)?;
            entry.set_item("density", density)?;
            subshells.append(entry)?;
        }
        summary.set_item("subshells", subshells)?;
        summary.set_item("radii", curves.radii)?;
        summary.set_item("iterations", self.view.iterations)?;
        if let Some(energies) = self.view.energies {
            let parts = PyDict::new(py);
            parts.set_item("total", energies.total)?;
            parts.set_item("kinetic", energies.kinetic)?;
            parts.set_item("coulomb", energies.coulomb)?;
            parts.set_item("nuclear", energies.nuclear)?;
            parts.set_item("exchange_correlation", energies.exchange_correlation)?;
            summary.set_item("energies", parts)?;
        } else {
            summary.set_item("energies", py.None())?;
        }
        Ok(summary)
    }

    fn cloud<'py>(&self, py: Python<'py>, filling: &str, points: usize, seed: u64) -> PyResult<Payload<'py>> {
        let filling = filling.parse()?;
        let cloud = py.detach(|| self.view.cloud(filling, points, seed))?;
        let meta = PyDict::new(py);
        meta.set_item("kind", "atom")?;
        meta.set_item("extent", cloud.extent)?;
        meta.set_item("points", cloud.subshell.len())?;
        Buffers::default().floats("positions", &cloud.positions).floats("subshell", &cloud.subshell).finish(py, meta)
    }

    #[allow(clippy::too_many_arguments)]
    fn section<'py>(
        &self,
        py: Python<'py>,
        filling: &str,
        plane: &str,
        size: usize,
        half_width: f64,
        stretch: bool,
    ) -> PyResult<Payload<'py>> {
        let filling = filling.parse()?;
        let plane = Plane::parse(plane)?;
        let section = py.detach(|| atom_section(&self.view, filling, plane, size, half_width, stretch))?;
        let meta = PyDict::new(py);
        meta.set_item("plane", plane_name(section.plane))?;
        Buffers::default().floats("strength", &section.strength).floats("subshell", &section.subshell).finish(py, meta)
    }

    #[allow(clippy::too_many_arguments)]
    fn orbital_section<'py>(
        &self,
        py: Python<'py>,
        n: u32,
        l: u32,
        m: i32,
        basis: &str,
        plane: &str,
        size: usize,
        half_width: f64,
    ) -> PyResult<Payload<'py>> {
        let orbital = self.view.orbital(n, l, m, basis.parse()?)?;
        let plane = Plane::parse(plane)?;
        let section = py.detach(|| orbital_section(&orbital, plane, size, half_width))?;
        section_payload(py, section)
    }

    fn scene(&self, py: Python<'_>, filling: &str, points: usize, by_type: bool, stretch: bool) -> PyResult<PyScene> {
        let filling = filling.parse()?;
        let group = |s: crate::atom::Subshell| if by_type { s.l as usize } else { s.n as usize - 1 };
        let groups: Vec<usize> = self.view.subshells.iter().map(|view| group(view.subshell)).collect();
        let cloud = py.detach(|| self.view.cloud(filling, points, 1))?;
        Ok(PyScene { scene: Scene::atom(cloud, &groups, stretch) })
    }

    fn orbital_cloud_scene(
        &self,
        py: Python<'_>,
        n: u32,
        l: u32,
        m: i32,
        basis: &str,
        points: usize,
    ) -> PyResult<PyScene> {
        let orbital = self.view.orbital(n, l, m, basis.parse()?)?;
        Ok(PyScene { scene: py.detach(|| sample_cloud(&orbital, points, 1))?.into() })
    }

    #[allow(clippy::too_many_arguments)]
    fn orbital_surface_scene(
        &self,
        py: Python<'_>,
        n: u32,
        l: u32,
        m: i32,
        basis: &str,
        probability: f64,
        cells: usize,
    ) -> PyResult<PyScene> {
        let orbital = self.view.orbital(n, l, m, basis.parse()?)?;
        Ok(PyScene { scene: py.detach(|| build_isosurface(&orbital, probability, cells))?.into() })
    }

    #[allow(clippy::too_many_arguments)]
    fn orbital_cloud<'py>(
        &self,
        py: Python<'py>,
        n: u32,
        l: u32,
        m: i32,
        basis: &str,
        points: usize,
        seed: u64,
    ) -> PyResult<Payload<'py>> {
        let orbital = self.view.orbital(n, l, m, basis.parse()?)?;
        let cloud = py.detach(|| sample_cloud(&orbital, points, seed))?;
        cloud_payload(py, cloud)
    }

    #[allow(clippy::too_many_arguments)]
    fn orbital_isosurface<'py>(
        &self,
        py: Python<'py>,
        n: u32,
        l: u32,
        m: i32,
        basis: &str,
        probability: f64,
        cells: usize,
    ) -> PyResult<Payload<'py>> {
        let orbital = self.view.orbital(n, l, m, basis.parse()?)?;
        let surface = py.detach(|| build_isosurface(&orbital, probability, cells))?;
        isosurface_payload(py, surface)
    }
}

fn element_dict<'py>(py: Python<'py>, element: &Element) -> PyResult<Bound<'py, PyDict>> {
    let assessment = assess(element);
    let entry = PyDict::new(py);
    entry.set_item("atomic_number", element.atomic_number)?;
    entry.set_item("symbol", element.symbol)?;
    entry.set_item("name", element.name)?;
    entry.set_item("configuration", element.configuration())?;
    entry.set_item("irregular", element.irregular)?;
    entry.set_item("level", assessment.level.name())?;
    entry.set_item("contraction", assessment.contraction)?;
    entry.set_item("reasons", assessment.reasons)?;
    Ok(entry)
}

#[pyfunction]
fn elements(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    (1..=MAX_ATOMIC_NUMBER).map(|z| element_dict(py, &Element::new(z)?)).collect()
}

#[pyfunction]
fn validate(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    let checks = py.detach(validation::run)?;
    checks
        .into_iter()
        .map(|check| {
            let entry = PyDict::new(py);
            entry.set_item("group", check.group)?;
            entry.set_item("name", &check.name)?;
            entry.set_item("error", check.error)?;
            entry.set_item("limit", check.limit)?;
            entry.set_item("passes", check.passes())?;
            Ok(entry)
        })
        .collect()
}

#[pymodule]
fn orbital_engine(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("MAX_DEGREE", MAX_DEGREE)?;
    module.add("MAX_SURFACE_DEGREE", MAX_SURFACE_DEGREE)?;
    module.add("MAX_PRINCIPAL", MAX_PRINCIPAL)?;
    module.add("MAX_ATOMIC_NUMBER", MAX_ATOMIC_NUMBER)?;
    module.add("BOHR_PM", BOHR_PM)?;
    module.add_class::<Atom>()?;
    module.add_class::<PyScene>()?;
    module.add_function(wrap_pyfunction!(harmonic_section, module)?)?;
    module.add_function(wrap_pyfunction!(hydrogen_section, module)?)?;
    module.add_function(wrap_pyfunction!(harmonic_surface, module)?)?;
    module.add_function(wrap_pyfunction!(harmonic_value, module)?)?;
    module.add_function(wrap_pyfunction!(hydrogen_radial, module)?)?;
    module.add_function(wrap_pyfunction!(hydrogen_facts, module)?)?;
    module.add_function(wrap_pyfunction!(hydrogen_cloud, module)?)?;
    module.add_function(wrap_pyfunction!(hydrogen_isosurface, module)?)?;
    module.add_function(wrap_pyfunction!(elements, module)?)?;
    module.add_function(wrap_pyfunction!(validate, module)?)?;
    Ok(())
}
