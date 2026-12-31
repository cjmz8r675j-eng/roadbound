//! Bounded, local OBJ imports. A folder id is the garage's stable save key;
//! no model code, materials, scripts or external URLs are executed.
use crate::{garage::Vehicle, mesh::*};
use glam::*;
use serde_json::Value;
use std::{fs, path::PathBuf, sync::OnceLock};

pub struct CustomCar {
    pub id: String,
    pub name: String,
    pub base: Vehicle,
    pub eye_height: f32,
    vertices: Vec<Vertex>,
}
static CARS: OnceLock<Vec<CustomCar>> = OnceLock::new();
pub fn cars() -> &'static [CustomCar] {
    CARS.get_or_init(load)
}
fn folder() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("HOME")?)
            .join("Library/Application Support/Roadbound Ultra/Cars"),
    )
}
fn load() -> Vec<CustomCar> {
    let Some(dir) = folder() else { return vec![] };
    let _ = fs::create_dir_all(&dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return vec![];
    };
    let mut folders: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    folders.sort();
    let mut out = vec![];
    for path in folders {
        if out.len() >= 16 {
            break;
        }
        if !path.is_dir() || path.is_symlink() {
            continue;
        }
        let Some(id) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if id.is_empty()
            || id.len() > 40
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            continue;
        }
        let result = (|| {
            let manifest = fs::read(path.join("car.json")).map_err(|_| "missing car.json")?;
            if manifest.len() > 4096 {
                return Err("car.json is too large");
            }
            let model_path = path.join("model.obj");
            if fs::metadata(&model_path)
                .map_err(|_| "missing model.obj")?
                .len()
                > 4_000_000
            {
                return Err("model.obj exceeds 4 MB");
            }
            let model = fs::read_to_string(model_path).map_err(|_| "invalid model.obj")?;
            parse(id, &manifest, &model)
        })();
        match result {
            Ok(car) => out.push(car),
            Err(reason) => eprintln!("Custom car {id} skipped: {reason}"),
        }
    }
    out
}
fn obj_index(word: &str, len: usize) -> Result<usize, &'static str> {
    let n: i64 = word.parse().map_err(|_| "invalid OBJ index")?;
    let i = if n > 0 { n - 1 } else { len as i64 + n };
    if i < 0 || i >= len as i64 {
        return Err("OBJ index out of bounds");
    }
    Ok(i as usize)
}
fn parse(id: &str, manifest: &[u8], model: &str) -> Result<CustomCar, &'static str> {
    let doc: Value = serde_json::from_slice(manifest).map_err(|_| "invalid car.json")?;
    let name = doc["name"].as_str().ok_or("missing name")?.trim();
    if name.is_empty() || name.chars().count() > 24 || name.chars().any(char::is_control) {
        return Err("name must be 1–24 printable characters");
    }
    let base = Vehicle::ALL
        .into_iter()
        .find(|v| v.label() == doc["base"].as_str().unwrap_or("Coupe"))
        .ok_or("unknown base vehicle")?;
    let scale = doc["scale"].as_f64().unwrap_or(1.) as f32;
    let eye_height = doc["eye_height"]
        .as_f64()
        .unwrap_or(base.eye_height() as f64) as f32;
    if !scale.is_finite() || !(0.01..=10.).contains(&scale) {
        return Err("scale must be 0.01–10");
    }
    if !eye_height.is_finite() || !(0.6..=2.5).contains(&eye_height) {
        return Err("eye_height must be 0.6–2.5 metres");
    }
    let mut points = vec![];
    let mut normals = vec![];
    let mut vertices = vec![];
    let mut kind = PAINT;
    for line in model.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some(tag @ ("v" | "vn")) => {
                let nums: Result<Vec<_>, _> = words.take(3).map(str::parse::<f32>).collect();
                let nums = nums.map_err(|_| "invalid OBJ coordinate")?;
                if nums.len() != 3 || nums.iter().any(|n| !n.is_finite()) {
                    return Err("non-finite OBJ coordinate");
                }
                let p = vec3(nums[0], nums[1], nums[2]);
                if tag == "vn" {
                    normals.push(p.normalize_or_zero());
                } else {
                    let p = p * scale;
                    if p.x.abs() > 3.5 || p.z.abs() > 5.5 || !(-0.5..=4.).contains(&p.y) {
                        return Err("model must fit within vehicle dimensions (metres)");
                    }
                    points.push(p);
                }
                if points.len() > 100_000 || normals.len() > 100_000 {
                    return Err("too many OBJ vertices");
                }
            }
            Some("usemtl") => {
                kind = match words.next().unwrap_or("").to_ascii_lowercase().as_str() {
                    "glass" | "window" | "windows" => GLASS,
                    "metal" | "chrome" => METAL,
                    "tire" | "rubber" | "dark" | "interior" => DARK,
                    "light" | "lamps" => LIGHT,
                    _ => PAINT,
                };
            }
            Some("f") => {
                let refs: Vec<_> = words.collect();
                if !(3..=12).contains(&refs.len()) {
                    return Err("OBJ faces must have 3–12 vertices");
                }
                let mut corners = vec![];
                for part in refs {
                    let mut fields = part.split('/');
                    let p = obj_index(fields.next().unwrap_or(""), points.len())?;
                    let uv = fields.next();
                    let normal = fields
                        .next()
                        .filter(|n| !n.is_empty())
                        .map(|n| obj_index(n, normals.len()))
                        .transpose()?;
                    let _ = uv; // Texture coordinates are not yet supported.
                    corners.push((p, normal));
                }
                for j in 1..corners.len() - 1 {
                    let tri = [corners[0], corners[j], corners[j + 1]];
                    let a = points[tri[0].0];
                    let b = points[tri[1].0];
                    let c = points[tri[2].0];
                    let normal = (b - a).cross(c - a).normalize_or_zero();
                    if normal == Vec3::ZERO {
                        continue;
                    }
                    let rgb = col(match kind {
                        GLASS => 0x243c50,
                        METAL => 0x9ba8b1,
                        DARK => 0x20252b,
                        LIGHT => 0xe9e6d4,
                        _ => 0xffffff,
                    })
                    .to_array();
                    for (point, ni) in tri {
                        vertices.push(Vertex {
                            pos: points[point].to_array(),
                            normal: ni.map_or(normal, |i| normals[i]).to_array(),
                            color: rgb,
                            kind,
                            uv: [0.; 2],
                        });
                    }
                    if vertices.len() > 36_000 {
                        return Err("model exceeds 12,000 triangles");
                    }
                }
            }
            _ => {}
        }
    }
    if vertices.len() < 12 {
        return Err("model needs at least four triangles");
    }
    Ok(CustomCar {
        id: id.to_owned(),
        name: name.to_owned(),
        base,
        eye_height,
        vertices,
    })
}
pub fn draw(m: &mut Mesh, car: &CustomCar, pose: Mat4, paint: u32) {
    let tint = col(paint).to_array();
    m.vs.reserve(car.vertices.len());
    for v in &car.vertices {
        let mut v = *v;
        v.pos = pose.transform_point3(Vec3::from(v.pos)).to_array();
        v.normal = pose
            .transform_vector3(Vec3::from(v.normal))
            .normalize_or_zero()
            .to_array();
        if v.kind == PAINT {
            v.color = tint;
        }
        m.vs.push(v);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_faces_normals_and_materials() {
        let obj = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\nusemtl glass\nf 1//1 2//1 3//1 4//1\nusemtl paint\nf -4 -3 -2 -1\n";
        let car = parse("my-car", br#"{"name":"My car","base":"Sedan"}"#, obj).unwrap();
        assert_eq!(car.vertices.len(), 12);
        assert_eq!(car.vertices[0].kind, GLASS);
        assert_eq!(car.vertices[6].kind, PAINT);
        let mut mesh = Mesh::default();
        draw(&mut mesh, &car, Mat4::from_translation(Vec3::X), 0xff0000);
        assert_eq!(mesh.vs[6].color, col(0xff0000).to_array());
        assert_eq!(mesh.vs[0].pos[0], 1.);
    }
    #[test]
    fn rejects_oversized_and_invalid_models() {
        let json = br#"{"name":"Car"}"#;
        assert!(parse("bad", json, "v nan 0 0\nf 1 1 1").is_err());
        assert!(parse("bad", json, "v 4 0 0\nf 1 1 1").is_err());
        assert!(parse("bad", json, "v 0 0 0\nf 1 2 3").is_err());
    }
}
