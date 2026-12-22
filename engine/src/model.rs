use crate::error::{check_range, EngineError};
use crate::scene::{Mesh, Paint};

const GLB_MAGIC: u32 = 0x4654_6c67;
const JSON_CHUNK: u32 = 0x4e4f_534a;
const BINARY_CHUNK: u32 = 0x004e_4942;

fn vertex(mesh: &Mesh, index: u32, scale: f32) -> [f32; 3] {
    let at = 3 * index as usize;
    [0, 1, 2].map(|axis| mesh.positions[at + axis] * scale)
}

pub fn stl(mesh: &Mesh, millimetres: f64) -> Result<Vec<u8>, EngineError> {
    check_range("millimetres", millimetres, 5.0, 1000.0)?;
    let scale = millimetres as f32 / (2.0 * mesh.extent);
    let mut facets = Vec::with_capacity(50 * mesh.indices.len() / 3);
    let mut count = 0u32;
    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|index| vertex(mesh, index, scale));
        let u: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
        let v: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
        let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let length = cross.iter().map(|x| x * x).sum::<f32>().sqrt();
        if length <= f32::MIN_POSITIVE {
            continue;
        }
        for value in cross.iter().map(|x| x / length).chain(a).chain(b).chain(c) {
            facets.extend(value.to_le_bytes());
        }
        facets.extend([0, 0]);
        count += 1;
    }
    let mut file = vec![0u8; 80];
    let title = b"quantum-orbital-lab, units in millimetres";
    file[..title.len()].copy_from_slice(title);
    file.extend(count.to_le_bytes());
    file.extend(facets);
    Ok(file)
}

pub fn glb(mesh: &Mesh, paint: &Paint, name: &str) -> Vec<u8> {
    let scale = 1.0 / mesh.extent;
    let positions: Vec<f32> = mesh.positions.iter().map(|v| v * scale).collect();
    let colours: Vec<f32> = mesh.re.iter().zip(&mesh.im).flat_map(|(&re, &im)| paint.colour(re, im)).collect();
    let bounds = |pick: fn(f32, f32) -> f32, start: f32| -> [f32; 3] {
        positions.chunks_exact(3).fold([start; 3], |best, p| std::array::from_fn(|i| pick(best[i], p[i])))
    };
    let (low, high) = (bounds(f32::min, f32::INFINITY), bounds(f32::max, f32::NEG_INFINITY));
    let vertices = positions.len() / 3;
    let block = 12 * vertices;
    let label: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || " -_".contains(*c)).collect();
    let mut json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0","generator":"quantum-orbital-lab"}},"scene":0,"scenes":[{{"nodes":[0]}}],"#,
            r#""nodes":[{{"mesh":0,"name":"{label}","rotation":[-0.70710678,0,0,0.70710678]}}],"#,
            r#""materials":[{{"doubleSided":true,"pbrMetallicRoughness":{{"metallicFactor":0,"roughnessFactor":0.35}}}}],"#,
            r#""meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"COLOR_0":2}},"indices":3,"material":0}}]}}],"#,
            r#""accessors":[{{"bufferView":0,"componentType":5126,"count":{vertices},"type":"VEC3","min":{low:?},"max":{high:?}}},"#,
            r#"{{"bufferView":1,"componentType":5126,"count":{vertices},"type":"VEC3"}},"#,
            r#"{{"bufferView":2,"componentType":5126,"count":{vertices},"type":"VEC3"}},"#,
            r#"{{"bufferView":3,"componentType":5125,"count":{indices},"type":"SCALAR"}}],"#,
            r#""bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{block},"target":34962}},"#,
            r#"{{"buffer":0,"byteOffset":{second},"byteLength":{block},"target":34962}},"#,
            r#"{{"buffer":0,"byteOffset":{third},"byteLength":{block},"target":34962}},"#,
            r#"{{"buffer":0,"byteOffset":{fourth},"byteLength":{index_bytes},"target":34963}}],"#,
            r#""buffers":[{{"byteLength":{total}}}]}}"#
        ),
        label = label,
        vertices = vertices,
        low = low,
        high = high,
        indices = mesh.indices.len(),
        block = block,
        second = block,
        third = 2 * block,
        fourth = 3 * block,
        index_bytes = 4 * mesh.indices.len(),
        total = 3 * block + 4 * mesh.indices.len(),
    )
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut binary = Vec::with_capacity(3 * block + 4 * mesh.indices.len());
    for value in positions.iter().chain(&mesh.normals).chain(&colours) {
        binary.extend(value.to_le_bytes());
    }
    for index in &mesh.indices {
        binary.extend(index.to_le_bytes());
    }
    let mut file = Vec::with_capacity(28 + json.len() + binary.len());
    for word in [GLB_MAGIC, 2, (28 + json.len() + binary.len()) as u32, json.len() as u32, JSON_CHUNK] {
        file.extend(word.to_le_bytes());
    }
    file.extend(json);
    file.extend((binary.len() as u32).to_le_bytes());
    file.extend(BINARY_CHUNK.to_le_bytes());
    file.extend(binary);
    file
}
