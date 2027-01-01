//! User-initiated place search and local OpenMapTiles geometry.
use crate::{mesh::*, world::*};
use glam::*;
use prost::Message;
use serde_json::Value as Json;
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::PathBuf,
    process::Command,
    sync::mpsc,
    time::{Duration, Instant},
};
#[derive(Clone, PartialEq, Message)]
struct Tile {
    #[prost(message, repeated, tag = "3")]
    layers: Vec<Layer>,
}
#[derive(Clone, PartialEq, Message)]
struct Layer {
    #[prost(string, tag = "1")]
    name: String,
    #[prost(message, repeated, tag = "2")]
    features: Vec<Feature>,
    #[prost(string, repeated, tag = "3")]
    keys: Vec<String>,
    #[prost(message, repeated, tag = "4")]
    values: Vec<Value>,
    #[prost(uint32, tag = "5")]
    extent: u32,
}
#[derive(Clone, PartialEq, Message)]
struct Feature {
    #[prost(uint32, repeated, tag = "2")]
    tags: Vec<u32>,
    #[prost(uint32, tag = "3")]
    kind: u32,
    #[prost(uint32, repeated, tag = "4")]
    geometry: Vec<u32>,
}
#[derive(Clone, PartialEq, Message)]
struct Value {
    #[prost(string, tag = "1")]
    s: String,
    #[prost(float, tag = "2")]
    f: f32,
    #[prost(double, tag = "3")]
    d: f64,
    #[prost(int64, tag = "4")]
    i: i64,
    #[prost(uint64, tag = "5")]
    u: u64,
    #[prost(sint64, tag = "6")]
    z: i64,
    #[prost(bool, tag = "7")]
    b: bool,
}
fn tile_flag(v: &Value) -> bool {
    v.b || v.i != 0 || v.z != 0 || v.u != 0 || matches!(v.s.as_str(), "true" | "yes" | "1")
}
fn tile_flow(v: &Value) -> i8 {
    if v.z != 0 {
        v.z.signum() as i8
    } else if v.i != 0 {
        v.i.signum() as i8
    } else if v.s == "-1" {
        -1
    } else if tile_flag(v) {
        1
    } else {
        0
    }
}
fn building_kind(layer: &Layer, feature: &Feature) -> u8 {
    let values = ["building", "subclass", "type", "kind", "class"]
        .into_iter()
        .filter_map(|key| layer.get(feature, key))
        .map(|value| value.s.to_ascii_lowercase())
        .collect::<Vec<_>>();
    if values.iter().any(|v| {
        matches!(
            v.as_str(),
            "house" | "detached" | "detached_house" | "bungalow" | "cabin" | "farmhouse"
        )
    }) {
        1 // detached / single-family house
    } else if values.iter().any(|v| {
        matches!(
            v.as_str(),
            "residential"
                | "apartments"
                | "apartment"
                | "dormitory"
                | "terrace"
                | "semidetached_house"
        )
    }) {
        2 // multi-unit residential building
    } else {
        0
    }
}
impl Layer {
    fn get<'a>(&'a self, f: &Feature, k: &str) -> Option<&'a Value> {
        f.tags.chunks_exact(2).find_map(|t| {
            if self.keys.get(t[0] as usize)? == k {
                self.values.get(t[1] as usize)
            } else {
                None
            }
        })
    }
}
struct StreetName {
    a: Vec2,
    b: Vec2,
    text: String,
}
// OpenMapTiles keeps labels in `transportation_name`, separately from the
// unlabelled `transportation` geometry. Match by proximity AND direction;
// choosing the nearest name alone labels parallel avenues incorrectly.
fn apply_street_names(w: &mut World, labels: &[StreetName]) {
    const CELL: f32 = 48.;
    let mut index: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, label) in labels.iter().enumerate() {
        let lo = label.a.min(label.b) - Vec2::splat(12.);
        let hi = label.a.max(label.b) + Vec2::splat(12.);
        for y in (lo.y / CELL).floor() as i32..=(hi.y / CELL).floor() as i32 {
            for x in (lo.x / CELL).floor() as i32..=(hi.x / CELL).floor() as i32 {
                index.entry((x, y)).or_default().push(i);
            }
        }
    }
    // Each named road can span multiple vector-tile fragments. Vote by length
    // so a short crossing label cannot rename a whole road.
    let mut votes: HashMap<usize, HashMap<&str, f32>> = HashMap::new();
    for s in &w.seg {
        let p = (s.a + s.b) * 0.5;
        let cell = ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32);
        let Some(near) = index.get(&cell) else {
            continue;
        };
        let mut best = None;
        let mut distance = (s.width * 0.7).clamp(4., 11.);
        for &i in near {
            let label = &labels[i];
            let d = label.b - label.a;
            let length = d.length();
            if length < 1. || (d / length).dot(s.dir()).abs() < 0.82 {
                continue;
            }
            let q = label.a + d * ((p - label.a).dot(d) / d.length_squared()).clamp(0., 1.);
            let gap = p.distance(q);
            if gap < distance {
                distance = gap;
                best = Some(label.text.as_str());
            }
        }
        if let Some(name) = best {
            *votes.entry(s.road).or_default().entry(name).or_default() += s.len;
        }
    }
    for (road, choices) in votes {
        if let Some((name, _)) = choices.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
            w.roads[road] = name.to_owned();
        }
    }
}
const COUNT: f64 = 16384.;
const ERR: &str = "Map service unavailable. Retry or press Tab for offline.";
type Res<T> = Result<T, &'static str>;
fn get(url: &str) -> Res<Vec<u8>> {
    get_range(url, None)
}
pub(crate) fn get_range(url: &str, range: Option<&str>) -> Res<Vec<u8>> {
    let mut curl = Command::new("/usr/bin/curl");
    curl.args([
        "-q",
        "--fail",
        "--silent",
        "--compressed",
        "--max-filesize",
        "8388608",
        "--connect-timeout",
        "4",
        "--max-time",
        "10",
        "--user-agent",
        "Roadbound3D/0.3 (Mac driving game)",
    ]);
    if let Some(range) = range {
        curl.args(["--range", range]);
    }
    let out = curl.arg(url).output().map_err(|_| ERR)?;
    if !out.status.success() {
        return Err(ERR);
    }
    Ok(out.stdout)
}
pub(crate) fn cache() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("HOME")?).join("Library/Caches/Roadbound3D");
    fs::create_dir_all(&p).ok()?;
    Some(p)
}
fn lookup(q: &str) -> Res<(f64, f64)> {
    if let Some((a, b)) = q.split_once(',')
        && let (Ok(lat), Ok(lon)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>())
    {
        return if lat.abs() <= 84. && lon.abs() <= 180. {
            Ok((lat, lon))
        } else {
            Err("Choose coordinates within the Web Mercator map.")
        };
    }
    if q.trim().is_empty() {
        return Err("Type a place name first.");
    }
    let encoded: String = q.bytes().map(|b| format!("%{b:02X}")).collect();
    let file = cache().map(|p| p.join(format!("geo-{encoded}.json")));
    let result = if let Some(bytes) = file.as_ref().and_then(|p| fs::read(p).ok()) {
        bytes
    } else {
        static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
        let mut time = LAST.lock().map_err(|_| ERR)?;
        if let Some(t) = *time {
            std::thread::sleep(Duration::from_millis(1100).saturating_sub(t.elapsed()));
        }
        *time = Some(Instant::now());
        let bytes = get(&format!(
            "https://nominatim.openstreetmap.org/search?q={encoded}&format=jsonv2&limit=1"
        ))?;
        if let Some(p) = file {
            let _ = fs::write(p, &bytes);
        }
        bytes
    };
    let j: Json = serde_json::from_slice(&result).map_err(|_| ERR)?;
    let key = |k: &str| {
        j[0][k]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .ok_or("Place not found. Add the state or country.")
    };
    let p = (key("lat")?, key("lon")?);
    if p.0.abs() > 84. {
        return Err("Try a place farther from the poles.");
    }
    Ok(p)
}
fn source() -> Res<String> {
    let file = cache().map(|p| p.join("planet.json"));
    let saved = file.as_ref().and_then(|p| fs::read(p).ok());
    let fresh = file
        .as_ref()
        .and_then(|p| fs::metadata(p).ok()?.modified().ok()?.elapsed().ok())
        .is_some_and(|t| t.as_secs() < 43200);
    let buf = if fresh {
        saved.ok_or(ERR)?
    } else {
        match get("https://tiles.openfreemap.org/planet") {
            Ok(v) => {
                if let Some(p) = file {
                    let _ = fs::write(p, &v);
                }
                v
            }
            Err(_) => saved.ok_or(ERR)?,
        }
    };
    let j: Json = serde_json::from_slice(&buf).map_err(|_| ERR)?;
    let u = j["tiles"][0]
        .as_str()
        .filter(|s| s.starts_with("https://tiles.openfreemap.org/planet/"))
        .ok_or(ERR)?;
    Ok(u.to_owned())
}
fn fetch(template: &str, x: i32, y: i32) -> Res<Tile> {
    let name = template
        .split('/')
        .nth(4)
        .unwrap_or("")
        .replace(|c: char| !c.is_ascii_alphanumeric(), "");
    let file = cache().map(|p| p.join(format!("{name}-14-{x}-{y}.pbf")));
    let mut data = if let Some(v) = file.as_ref().and_then(|p| fs::read(p).ok()) {
        v
    } else {
        let data = get(&template
            .replace("{z}", "14")
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string()))?;
        if let Some(p) = file.as_ref() {
            let _ = fs::write(p, &data);
        }
        data
    };
    if data.starts_with(&[31, 139]) {
        let mut out = vec![];
        flate2::read::GzDecoder::new(&data[..])
            .take(16 << 20)
            .read_to_end(&mut out)
            .map_err(|_| ERR)?;
        data = out;
    }
    Tile::decode(&*data).map_err(|_| ERR)
}
fn lines(geom: &[u32], origin: Vec2, scale: f32) -> Vec<Vec<Vec2>> {
    let mut paths = Vec::<Vec<Vec2>>::new();
    let mut it = geom.iter();
    let mut p = Vec2::ZERO;
    let unzig = |v: u32| ((v >> 1) as i32 ^ -((v & 1) as i32)) as f32;
    while let Some(&cmd) = it.next() {
        match cmd & 7 {
            1 | 2 => {
                for _ in 0..cmd >> 3 {
                    let (Some(&a), Some(&b)) = (it.next(), it.next()) else {
                        return paths;
                    };
                    p += vec2(unzig(a), unzig(b));
                    if cmd & 7 == 1 {
                        paths.push(vec![]);
                    }
                    if let Some(last) = paths.last_mut() {
                        last.push(origin + p * scale);
                    }
                }
            }
            7 => {}
            _ => break,
        }
    }
    paths
}
fn flat_fill(m: &mut Mesh, ps: &[Vec2], holes: &[usize], y: impl Fn(Vec2) -> f32, color: u32) {
    let v: Vec<f64> = ps.iter().flat_map(|v| [v.x as f64, v.y as f64]).collect();
    if let Ok(indices) = earcutr::earcut(&v, holes, 2) {
        for abc in indices.chunks_exact(3) {
            m.tri(
                xyz(ps[abc[0]], y(ps[abc[0]])),
                xyz(ps[abc[1]], y(ps[abc[1]])),
                xyz(ps[abc[2]], y(ps[abc[2]])),
                color,
            );
        }
    }
}
fn parking_lot(w: &mut World, ring: &[Vec2]) {
    if ring.len() < 4 || area(ring).abs() < 50. {
        return;
    }
    let center = ring.iter().copied().sum::<Vec2>() / ring.len() as f32;
    let heights: Vec<_> = ring.iter().map(|&p| w.ground(p) + 0.15).collect();
    let axis = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
        .map(|(a, b)| *b - *a)
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .unwrap_or(Vec2::X)
        .normalize_or(Vec2::X);
    let side = right(axis);
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(-f32::MAX);
    for &p in ring {
        let q = vec2(p.dot(axis), p.dot(side));
        lo = lo.min(q);
        hi = hi.max(q);
    }
    let span = hi - lo;
    let mut lines = vec![];
    if span.x >= 12. && span.y >= 10. {
        let aisle = (lo.y + hi.y) * 0.5;
        let step = 2.65;
        let mut x = lo.x + step;
        while x < hi.x - step {
            for (a, b) in [(lo.y + 0.35, aisle - 2.6), (aisle + 2.6, hi.y - 0.35)] {
                let pa = axis * x + side * a;
                let pb = axis * x + side * b;
                if inside(pa, ring) && inside(pb, ring) && inside((pa + pb) * 0.5, ring) {
                    lines.push((pa, pb));
                }
            }
            x += step;
        }
    }
    let line_mesh: Vec<_> = lines
        .into_iter()
        .map(|(a, b)| (xyz(a, w.ground(a) + 0.18), xyz(b, w.ground(b) + 0.18)))
        .collect();
    let mesh = w.mesh(center);
    mesh.model = Mat4::IDENTITY;
    mesh.kind = ASPHALT;
    flat_fill(
        mesh,
        ring,
        &[],
        |p| {
            let i = ring
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
                .map_or(0, |(i, _)| i);
            heights[i]
        },
        0x343a40,
    );
    mesh.kind = STRIPE;
    for (a, b) in line_mesh {
        let normal = xyz(right(flat(b) - flat(a)) * 0.045, 0.);
        mesh.quad(a - normal, a + normal, b + normal, b - normal, 0xe3e2d9);
    }
    mesh.kind = 0.;
}
/// Sutherland-Hodgman clip of a polygon ring to the elevation grid square,
/// so regional land-use polygons can't stretch clamped edge heights across
/// the city as giant sheets.
fn clip_ring(ps: &[Vec2]) -> Vec<Vec2> {
    let mut cur: Vec<Vec2> = ps.to_vec();
    for pass in 0..4 {
        if cur.is_empty() {
            break;
        }
        let inside = |p: Vec2| match pass {
            0 => p.x >= -950.,
            1 => p.x <= 950.,
            2 => p.y >= -950.,
            _ => p.y <= 950.,
        };
        let inter = |a: Vec2, b: Vec2| {
            let t = match pass {
                0 => (-950. - a.x) / (b.x - a.x),
                1 => (950. - a.x) / (b.x - a.x),
                2 => (-950. - a.y) / (b.y - a.y),
                _ => (950. - a.y) / (b.y - a.y),
            };
            a.lerp(b, t.clamp(0., 1.))
        };
        let mut out = vec![];
        let mut prev = *cur.last().unwrap();
        let mut pin = inside(prev);
        for &p in &cur {
            let inn = inside(p);
            if inn {
                if !pin {
                    out.push(inter(prev, p));
                }
                out.push(p);
            } else if pin {
                out.push(inter(prev, p));
            }
            prev = p;
            pin = inn;
        }
        cur = out;
    }
    cur
}
fn lerp_col(a: u32, b: u32, t: f32) -> u32 {
    let ch = |x: u32, y: u32| -> u32 {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0., 255.) as u32
    };
    (ch(a >> 16 & 255, b >> 16 & 255) << 16)
        | (ch(a >> 8 & 255, b >> 8 & 255) << 8)
        | ch(a & 255, b & 255)
}
fn shade(c: u32, f: f32) -> u32 {
    let s = |v: u32| -> u32 { ((v as f32 * f).round().clamp(0., 255.)) as u32 };
    (s(c >> 16 & 255) << 16) | (s(c >> 8 & 255) << 8) | s(c & 255)
}
fn tile_colour(v: &Value) -> Option<u32> {
    let s = v.s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}
fn landuse_style(layer: &str, class: &str) -> (u32, f32) {
    // (colour, height offset layering: landcover < landuse < park)
    match layer {
        "park" => (0x67984f, 0.05),
        "landcover" => (
            match class {
                "forest" => 0x49693a,
                "grass" => 0x7aa356,
                "beach" => 0xe6d6a8,
                "rock" => 0x8d8d85,
                "glacier" => 0xeef2f2,
                "farmland" => 0xb9c78d,
                "scrub" => 0x93a06b,
                _ => 0x8fa06a,
            },
            0.02,
        ),
        _ => (
            match class {
                "residential" => 0xd6cbb2,
                "commercial" | "retail" => 0xbfb7a9,
                "industrial" | "quarry" => 0xababa5,
                "farmland" => 0xbcc98c,
                "forest" => 0x4d6f3e,
                "grass" | "meadow" => 0x7fae5e,
                "cemetery" => 0x71835f,
                "park" => 0x6da355,
                "pitch" => 0x63a654,
                "beach" => 0xe6d6a8,
                "military" => 0x9aa48c,
                _ => 0xb5b09c,
            },
            0.035,
        ),
    }
}
fn area(ps: &[Vec2]) -> f32 {
    ps.iter()
        .zip(ps.iter().cycle().skip(1))
        .map(|(a, b)| a.perp_dot(*b))
        .sum()
}
fn inside(point: Vec2, ps: &[Vec2]) -> bool {
    let mut hit = false;
    for (&a, &b) in ps.iter().zip(ps.iter().cycle().skip(1)) {
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            hit = !hit;
        }
    }
    hit
}
fn inside_poly(point: Vec2, ps: &[Vec2], holes: &[usize]) -> bool {
    let outer = holes.first().copied().unwrap_or(ps.len());
    if !inside(point, &ps[..outer]) {
        return false;
    }
    for (i, &start) in holes.iter().enumerate() {
        let end = holes.get(i + 1).copied().unwrap_or(ps.len());
        if inside(point, &ps[start..end]) {
            return false;
        }
    }
    true
}
fn building(w: &mut World, ps: &[Vec2], h: f32, base: f32, c: u32, tagged_kind: u8, rng: &mut Rng) {
    let n = ps.len();
    let p = ps.iter().copied().sum::<Vec2>() / n as f32;
    let signed = area(ps);
    let sgn = if signed >= 0. { 1. } else { -1. };
    // Prefer explicit map classification; use height and footprint only when
    // upstream tiles don't distinguish a house from residential apartments.
    let area_m2 = signed.abs() * 0.5;
    let residential_kind = if tagged_kind != 0 {
        tagged_kind
    } else if area_m2 <= 250. && h <= 11.5 {
        1
    } else if area_m2 <= 1100. && h <= 24. {
        2
    } else {
        0
    };
    if residential_kind != 0 && (3.8..=24.).contains(&h) && (25. ..=1100.).contains(&area_m2) {
        let edge = ps
            .iter()
            .zip(ps.iter().cycle().skip(1))
            .take(n)
            .map(|(a, b)| *b - *a)
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .unwrap_or(Vec2::X)
            .normalize_or(Vec2::X);
        let side = right(edge);
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(-f32::MAX);
        for &point in ps {
            let q = vec2(point.dot(edge), point.dot(side));
            lo = lo.min(q);
            hi = hi.max(q);
        }
        let span = hi - lo;
        if span.min_element() > 4. && area_m2 / (span.x * span.y) > 0.92 {
            let middle = (lo + hi) * 0.5;
            let center = edge * middle.x + side * middle.y;
            let pose = Mat4::from_translation(xyz(center, base + 0.4))
                * Mat4::from_rotation_y(-edge.y.atan2(edge.x));
            let roof = rng.pick(&[0x69534a, 0x555b60, 0x7c4e39, 0x5b6156]);
            let mesh = w.mesh(center);
            let size = vec3(span.x, h, span.y);
            if residential_kind == 1 {
                crate::houses::draw(mesh, pose, size, c, roof);
            } else {
                crate::houses::draw_residential(mesh, pose, size, c, roof);
            }
            return;
        }
    }
    // Facade class: masonry (brick/stone/plaster), glazed curtain wall, or
    // concrete ribbon-window offices. Taller buildings lean modern.
    let r = rng.f();
    let style: u8 = if h >= 32. {
        if r < 0.58 {
            1
        } else if r < 0.86 {
            2
        } else {
            0
        }
    } else if h >= 14. {
        if r < 0.22 {
            1
        } else if r < 0.58 {
            2
        } else {
            0
        }
    } else if r < 0.10 && h > 9. {
        2
    } else {
        0
    };
    let kind = match style {
        1 => FACADE,
        2 => RIBBON,
        _ => WALL,
    };
    // Tint drives the shader's facade material: real wall colour for masonry,
    // a cooler glass tone for towers, pale concrete for ribbon offices.
    let tint = match style {
        1 => lerp_col(c, 0x3d5a72, 0.56),
        2 => lerp_col(c, 0x9d9e99, 0.34),
        _ => c,
    };
    let trim = match style {
        1 => lerp_col(tint, 0x5e666d, 0.45),
        2 => lerp_col(tint, 0xbcb8ad, 0.34),
        _ => lerp_col(c, 0xb8b1a3, 0.42),
    };
    let roof_c = shade(lerp_col(c, 0x66686a, 0.62), 0.82);
    let top = base + h;
    let parapet = match style {
        1 => 0.32,
        2 => 0.42,
        _ => 0.5,
    };
    let m = w.mesh(p);
    m.model = Mat4::IDENTITY;
    m.kind = ROOF;
    flat_fill(m, ps, &[], |_| top, roof_c);

    for i in 0..n {
        let (a, b) = (ps[i], ps[(i + 1) % n]);
        let len = a.distance(b);
        if len < 0.25 {
            continue;
        }
        let d = (b - a) / len;
        // Outward horizontal normal for this footprint ring.
        let out = vec2(d.y, -d.x) * sgn;
        let ao = a + out * 0.07;
        let bo = b + out * 0.07;
        // Facade. UV is local metres along the wall and metres above base;
        // walls run 3 m below grade so footprints sit into sloped terrain.
        let u_off = rng.range(0., 3.);
        m.kind = kind;
        m.quad(
            xyz(a, base - 3.),
            xyz(b, base - 3.),
            xyz(b, top),
            xyz(a, top),
            tint,
        );
        m.map_quad(u_off, u_off + len, -3., h);

        // Stone plinth.
        let plinth = shade(lerp_col(trim, 0x6b675f, 0.35), 0.86);
        m.kind = STONE;
        m.quad(
            xyz(ao, base - 3.),
            xyz(bo, base - 3.),
            xyz(bo, base + 0.56),
            xyz(ao, base + 0.56),
            plinth,
        );

        // Projecting cornice just below the parapet, with a shadowed soffit.
        let co = out * 0.2;
        let a_c = a + co;
        let b_c = b + co;
        m.quad(
            xyz(a_c, top - 0.4),
            xyz(b_c, top - 0.4),
            xyz(b_c, top),
            xyz(a_c, top),
            trim,
        );
        m.quad(
            xyz(a, top - 0.4),
            xyz(b, top - 0.4),
            xyz(b_c, top - 0.4),
            xyz(a_c, top - 0.4),
            shade(trim, 0.68),
        );

        // Roof parapet: outer face, inner face and coping stone on top.
        let ph = parapet + rng.range(-0.035, 0.035);
        let pt = top + ph;
        let th = 0.25;
        let ai = a - out * th;
        let bi = b - out * th;
        let pcol = if style == 1 { shade(trim, 0.88) } else { trim };
        m.quad(xyz(a, top), xyz(b, top), xyz(b, pt), xyz(a, pt), pcol);
        m.quad(
            xyz(bi, top),
            xyz(ai, top),
            xyz(ai, pt),
            xyz(bi, pt),
            shade(pcol, 0.8),
        );
        m.quad(
            xyz(a, pt),
            xyz(b, pt),
            xyz(bi, pt),
            xyz(ai, pt),
            shade(pcol, 1.05),
        );

        // Striped fabric awning over some shopfronts.
        if style != 1 && h > 4.5 && len > 5.5 && rng.f() < 0.62 {
            let aw = rng.range(3.0, (len - 1.4).min(5.2));
            let u0 = rng.range(0.5, len - aw - 0.5);
            let u1 = u0 + aw;
            let accent = rng.pick(&[
                0xb63a32, 0x2f5d50, 0x2b466d, 0xc79a4a, 0x7a3e56, 0xd9d2c0, 0x39424b,
            ]);
            let pa = a + d * u0;
            let pb = a + d * u1;
            let ya = base + 3.12;
            let yb = ya - 0.46;
            let oa = pa + out * 1.25;
            let ob = pb + out * 1.25;
            m.kind = AWNING;
            m.quad(xyz(pa, ya), xyz(pb, ya), xyz(ob, yb), xyz(oa, yb), accent);
            m.map_quad(u0, u1, 0., 1.);
            m.quad(
                xyz(oa, yb),
                xyz(ob, yb),
                xyz(ob, yb - 0.25),
                xyz(oa, yb - 0.25),
                accent,
            );
            m.map_quad(u0, u1, 1., 2.);
        }

        // Balconies on masonry apartments, aligned with the shader's window
        // bays (2.9 m) and upper floor slabs (4.2 m ground, 3.2 m floors).
        if style == 0 && (8. ..=34.).contains(&h) && len > 7. {
            let nfloors = ((h - 4.2) / 3.2).floor() as i32;
            let bays = (len / 2.9).floor() as i32;
            if nfloors >= 1 && bays >= 1 && rng.f() < 0.5 {
                let k = (rng.range(0., bays as f32) as i32).min(bays - 1);
                let cu = u_off + (k as f32 + 0.5) * 2.9;
                if cu >= 1.05 && cu <= len - 1.05 {
                    let ce = a + d * cu;
                    let halfw = 0.92;
                    let wallp = ce - out * 0.01;
                    let front = ce + out * 0.86;
                    let railc = 0x282b30;
                    let mut built = 0;
                    for f in 1..=nfloors.min(4) {
                        if built >= 2 || (f > 1 && rng.f() < 0.42) {
                            continue;
                        }
                        built += 1;
                        let yb = base + 4.2 + (f - 1) as f32 * 3.2;
                        m.kind = STONE;
                        m.beam(
                            xyz(wallp, yb),
                            xyz(front, yb),
                            halfw * 2.,
                            0.09,
                            shade(trim, 0.95),
                        );
                        m.kind = METAL;
                        // Front handrail, side returns, posts and a few bars.
                        m.beam(
                            xyz(front - d * halfw, yb + 0.94),
                            xyz(front + d * halfw, yb + 0.94),
                            0.05,
                            0.065,
                            railc,
                        );
                        for s in [-1f32, 1.] {
                            let e = ce + d * (s * halfw) + out * 0.86;
                            m.beam(xyz(wallp, yb + 0.9), xyz(e, yb + 0.9), 0.05, 0.06, railc);
                            m.beam(xyz(e, yb + 0.06), xyz(e, yb + 0.94), 0.045, 0.05, railc);
                        }
                        for j in [-2., 2.] {
                            let q = front + d * (j * 0.31);
                            m.beam(xyz(q, yb + 0.07), xyz(q, yb + 0.94), 0.042, 0.042, railc);
                        }
                    }
                }
            }
        }
    }

    // Rooftop plant: HVAC boxes, stair bulkhead, skylights, water tank, mast.
    let roof_area = signed.abs() * 0.5;
    let roof_point = |rng: &mut Rng, spread: f32| -> Vec2 {
        for _ in 0..4 {
            let v = ps[(rng.f() * n as f32) as usize % n];
            let at = p.lerp(v, rng.range(0.06, spread));
            if inside(at, ps) {
                return at;
            }
        }
        p
    };
    if roof_area > 45. && h > 5. {
        let units = (1. + (roof_area / 240.).min(3.)) as usize;
        for _ in 0..units {
            let at = roof_point(rng, 0.5);
            let (bw, bd, bh) = (
                rng.range(1.4, 3.2),
                rng.range(1.1, 2.4),
                rng.range(0.7, 1.6),
            );
            m.kind = DARK;
            m.block(
                xyz(at, top + bh * 0.5 + 0.08),
                vec3(bw, bh, bd),
                rng.pick(&[0x747a80, 0x686e74, 0x82878b, 0x5f666c]),
            );
            // Dark fan grille on top.
            m.block(
                xyz(at, top + bh + 0.11),
                vec3(bw * 0.62, 0.05, bd * 0.62),
                0x343a40,
            );
        }
        if roof_area > 110. {
            let at = roof_point(rng, 0.42);
            m.kind = STONE;
            m.block(xyz(at, top + 1.1), vec3(2.4, 2.2, 2.3), shade(trim, 0.86));
            m.kind = ROOF;
            m.block(
                xyz(at, top + 2.25),
                vec3(2.62, 0.11, 2.5),
                shade(roof_c, 1.05),
            );
        }
        if roof_area > 140. && style != 1 {
            for _ in 0..1 + (rng.f() * 1.5) as usize {
                let at = roof_point(rng, 0.55);
                m.kind = METAL;
                m.block(xyz(at, top + 0.1), vec3(1.55, 0.2, 1.2), 0x4a5158);
                m.kind = GLASS;
                m.block(xyz(at, top + 0.24), vec3(1.34, 0.14, 1.0), 0x3d6178);
            }
        }
        if style == 0 && roof_area > 64. && h > 9. && rng.f() < 0.34 {
            let at = roof_point(rng, 0.4);
            m.kind = METAL;
            for (sx, sz) in [(-0.55, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55)] {
                m.block(
                    xyz(at + vec2(sx, sz), top + 0.36),
                    vec3(0.1, 0.72, 0.1),
                    0x3a3f45,
                );
            }
            m.kind = WOOD;
            m.cone(xyz(at, top + 0.62), 0.86, 0.86, 2.15, 10, 0x6d5744);
            m.kind = METAL;
            m.cone(xyz(at, top + 2.77), 0.92, 0., 0.56, 10, 0x555b60);
        }
        if h > 34. {
            let at = roof_point(rng, 0.3);
            m.kind = METAL;
            m.block(xyz(at, top + 3.4), vec3(0.085, 6.2, 0.085), 0x8b9298);
            m.block(xyz(at, top + 5.0), vec3(1.1, 0.05, 0.05), 0x8b9298);
            m.kind = LIGHT;
            m.block(xyz(at, top + 6.55), vec3(0.17, 0.17, 0.17), 0xff4a32);
        }
    }
    m.kind = 0.;
}
/// Real terrain elevation from AWS/Mapzen terrarium PNG tiles (z14, ~7 m/px
/// at the equator), cached next to the vector tiles. Returns
/// (grid, n, step, sea-level-relative-height centre offset). Any failure
/// yields None and the city stays flat, as before.
fn elevation(lat: f64, lon: f64) -> Option<(Vec<f32>, usize, f32, f32)> {
    let zoom: u32 = 14;
    let nt = (1u32 << zoom) as f64;
    let width_m = 40075016.69 * lat.to_radians().cos() / nt;
    let fx = (lon + 180.) / 360. * nt;
    let fy = (1. - lat.to_radians().tan().asinh() / std::f64::consts::PI) * nt / 2.;
    let (cx, cy) = (fx * 256., fy * 256.);
    let ppm = 256. / width_m; // pixels per metre
    let step = (width_m / 256.) as f32;
    let n = (1900. / step as f64).round() as usize + 1;
    if !(80..=600).contains(&n) {
        return None;
    }
    let half = step as f64 * (n - 1) as f64 * 0.5;
    let radius = half * ppm + 0.01;
    let tx0 = ((cx - radius) / 256.).floor() as i32;
    let tx1 = ((cx + radius) / 256.).floor() as i32;
    let ty0 = ((cy - radius) / 256.).floor() as i32;
    let ty1 = ((cy + radius) / 256.).floor() as i32;
    if ty0 < 0 || ty1 >= nt as i32 {
        return None;
    }
    let mut tiles: Vec<(i32, i32, image::RgbImage)> = vec![];
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            let wx = tx.rem_euclid(nt as i32);
            let file = cache().map(|p| p.join(format!("elev-14-{wx}-{ty}.png")));
            let data = match file.as_ref().and_then(|p| fs::read(p).ok()) {
                Some(v) if v.len() > 1000 => v,
                _ => {
                    let v = get(&format!(
                        "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/14/{wx}/{ty}.png"
                    ))
                    .ok()?;
                    if let Some(p) = &file {
                        let _ = fs::write(p, &v);
                    }
                    v
                }
            };
            let img = image::load_from_memory(&data).ok()?.to_rgb8();
            tiles.push((tx, ty, img));
        }
    }
    let px = |x: f64, y: f64| -> f32 {
        let (tx, ty) = (x.div_euclid(256.) as i32, y.div_euclid(256.) as i32);
        let img = tiles
            .iter()
            .find(|t| t.0 == tx && t.1 == ty)
            .map(|t| &t.2)
            .expect("tile");
        // Bilinear over neighbouring pixels of this tile (edges clamp).
        let getp = |px: u32, py: u32| {
            let p = img.get_pixel(px.min(255), py.min(255)).0;
            p[0] as f32 * 256. + p[1] as f32 + p[2] as f32 / 256. - 32768.
        };
        let ix = (x.floor() as i32).rem_euclid(256) as u32;
        let iy = (y.floor() as i32).rem_euclid(256) as u32;
        let dx = x - x.floor();
        let dy = y - y.floor();
        let x1 = if ix >= 255 { ix } else { ix + 1 };
        let y1 = if iy >= 255 { iy } else { iy + 1 };
        getp(ix, iy) * (1. - dx) as f32 * (1. - dy) as f32
            + getp(x1, iy) * dx as f32 * (1. - dy) as f32
            + getp(ix, y1) * (1. - dx) as f32 * dy as f32
            + getp(x1, y1) * dx as f32 * dy as f32
    };
    let mut grid = vec![0f32; n * n];
    for iy in 0..n {
        for ix in 0..n {
            let dx = -half + ix as f64 * step as f64;
            let dy = -half + iy as f64 * step as f64;
            grid[iy * n + ix] = px(cx + dx * ppm, cy + dy * ppm);
        }
    }
    // Two separable box-blur passes (radius 3 samples ~21 m) so roads draped
    // over the grid don't catch pixel-scale spikes.
    for _ in 0..2 {
        let mut tmp = grid.clone();
        for pass in 0..2 {
            for iy in 0..n {
                for ix in 0..n {
                    let mut sum = 0f32;
                    let mut cnt = 0f32;
                    for k in -3i32..=3 {
                        let (sx, sy) = if pass == 0 {
                            (ix as i32 + k, iy as i32)
                        } else {
                            (ix as i32, iy as i32 + k)
                        };
                        if sx >= 0 && sy >= 0 && sx < n as i32 && sy < n as i32 {
                            sum += tmp[sy as usize * n + sx as usize];
                            cnt += 1.;
                        }
                    }
                    grid[iy * n + ix] = sum / cnt;
                }
            }
            tmp.copy_from_slice(&grid);
        }
    }
    let centre = sample_grid(&grid, n, step, Vec2::ZERO);
    for v in &mut grid {
        *v -= centre;
    }
    Some((grid, n, step, -centre))
}
pub fn moved((lat, lon): (f64, f64), shift: Vec2) -> (f64, f64) {
    let metres = 111319.49079;
    let cos = lat.to_radians().cos();
    let y = lat.to_radians().tan().asinh() - shift.y as f64 / (6378137. * cos);
    (
        y.sinh().atan().to_degrees(),
        lon + shift.x as f64 / (metres * cos),
    )
}
pub fn positioned((lat, lon): (f64, f64), (to_lat, to_lon): (f64, f64)) -> Vec2 {
    let scale = 6378137. * lat.to_radians().cos();
    let east = (to_lon - lon + 180.).rem_euclid(360.) - 180.;
    vec2(
        (east.to_radians() * scale) as f32,
        ((lat.to_radians().tan().asinh() - to_lat.to_radians().tan().asinh()) * scale) as f32,
    )
}
pub struct Route {
    pub name: String,
    pub distance: f64,
    pub duration: f64,
    pub points: Vec<(f64, f64)>,
    pub maneuvers: Vec<Maneuver>,
}
pub struct Maneuver {
    pub position: (f64, f64),
    pub text: String,
    pub direction: Turn,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Left,
    Right,
    Ahead,
    Arrive,
}
pub struct Guidance {
    pub instruction: String,
    pub metres_to_turn: f32,
    pub metres_left: f32,
    pub eta_minutes: u32,
    pub off_route: bool,
    pub arrived: bool,
    pub direction: Turn,
}
fn turn(step: &Json) -> Turn {
    if step["maneuver"]["type"] == "arrive" {
        Turn::Arrive
    } else {
        match step["maneuver"]["modifier"].as_str().unwrap_or("") {
            "left" | "slight left" | "sharp left" => Turn::Left,
            "right" | "slight right" | "sharp right" => Turn::Right,
            _ => Turn::Ahead,
        }
    }
}
fn maneuver_text(step: &Json) -> String {
    let action = &step["maneuver"];
    let name = step["name"].as_str().unwrap_or("").trim();
    let road = if name.is_empty() { "the road" } else { name };
    match action["type"].as_str().unwrap_or("") {
        "depart" => format!("Head onto {road}"),
        "arrive" => "You have arrived".to_owned(),
        "roundabout" | "rotary" => format!("Take the roundabout onto {road}"),
        "merge" => format!("Merge onto {road}"),
        "on ramp" => format!("Take the ramp onto {road}"),
        "off ramp" => format!("Exit onto {road}"),
        "fork" => format!(
            "Keep {} onto {road}",
            action["modifier"].as_str().unwrap_or("ahead")
        ),
        "continue" | "new name" => format!("Continue onto {road}"),
        _ => match action["modifier"].as_str().unwrap_or("") {
            "left" | "slight left" | "sharp left" => format!("Turn left onto {road}"),
            "right" | "slight right" | "sharp right" => format!("Turn right onto {road}"),
            "uturn" => format!("Make a U-turn onto {road}"),
            _ => format!("Continue onto {road}"),
        },
    }
}
fn parse_route(json: &Json, name: String) -> Res<Route> {
    let r = &json["routes"][0];
    let distance = r["distance"]
        .as_f64()
        .ok_or("No driving route to that destination.")?;
    let duration = r["duration"].as_f64().unwrap_or(distance / 10.);
    let points: Vec<_> = r["geometry"]["coordinates"]
        .as_array()
        .ok_or("No route geometry returned.")?
        .iter()
        .filter_map(|p| Some((p[1].as_f64()?, p[0].as_f64()?)))
        .filter(|(lat, lon)| lat.abs() <= 84. && lon.abs() <= 180.)
        .collect();
    if points.len() < 2 {
        return Err("Destination is already here or has no road access.");
    }
    let maneuvers = r["legs"][0]["steps"]
        .as_array()
        .map(|steps| {
            steps
                .iter()
                .filter_map(|step| {
                    let coord = step["maneuver"]["location"].as_array()?;
                    Some(Maneuver {
                        position: (coord.get(1)?.as_f64()?, coord.first()?.as_f64()?),
                        text: maneuver_text(step),
                        direction: turn(step),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Route {
        name,
        distance,
        duration,
        points,
        maneuvers,
    })
}
/// Snap the car and each turn to route distance, not direct-line distance.
/// Forward matching avoids returning to an earlier maneuver on looped roads.
pub fn guidance(route: &Route, here: (f64, f64)) -> Option<Guidance> {
    let origin = route.points[0];
    let here = positioned(origin, here);
    let mut length = 0.;
    let mut best = (f32::MAX, 0.);
    let mut maneuvers = Vec::with_capacity(route.maneuvers.len());
    let mut next = 0;
    for points in route.points.windows(2) {
        let a = positioned(origin, points[0]);
        let b = positioned(origin, points[1]);
        let d = b - a;
        let len = d.length();
        if len < 0.001 {
            continue;
        }
        let t = ((here - a).dot(d) / d.length_squared()).clamp(0., 1.);
        let gap = here.distance(a + d * t);
        if gap < best.0 {
            best = (gap, length + len * t);
        }
        while next < route.maneuvers.len() {
            let p = positioned(origin, route.maneuvers[next].position);
            let along = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
            if p.distance(a + d * along) > 3. {
                break;
            }
            maneuvers.push(length + len * along);
            next += 1;
        }
        length += len;
    }
    let remaining = (length - best.1).max(0.);
    let arrived = remaining < 18. && best.0 < 35.;
    let next = maneuvers
        .iter()
        .enumerate()
        .find(|(i, m)| *i > 0 && **m > best.1 + 6.);
    let (instruction, to_turn, direction) = if arrived {
        ("You have arrived".to_owned(), 0., Turn::Arrive)
    } else if let Some((i, &m)) = next {
        (
            route.maneuvers[i].text.clone(),
            (m - best.1).max(0.),
            route.maneuvers[i].direction,
        )
    } else {
        (
            format!("Follow route to {}", route.name),
            remaining,
            Turn::Ahead,
        )
    };
    Some(Guidance {
        instruction: if best.0 > 40. {
            "Return to the highlighted route".to_owned()
        } else {
            instruction
        },
        metres_to_turn: to_turn,
        metres_left: remaining,
        eta_minutes: ((route.duration * (remaining as f64 / route.distance.max(1.))) / 60.).ceil()
            as u32,
        off_route: best.0 > 40.,
        arrived,
        direction,
    })
}
pub fn route(start: (f64, f64), name: String) -> mpsc::Receiver<Res<Route>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let (lat, lon) = lookup(&name)?;
            let (from_lat, from_lon) = start;
            let from_lon = (from_lon + 180.).rem_euclid(360.) - 180.;
            let url = format!(
                "https://routing.openstreetmap.de/routed-car/route/v1/driving/{from_lon:.6},{from_lat:.6};{lon:.6},{lat:.6}?overview=full&geometries=geojson&steps=true"
            );
            let bytes = get(&url).map_err(|_| "OSRM could not load a driving route.")?;
            let json: Json =
                serde_json::from_slice(&bytes).map_err(|_| "Invalid OSRM response.")?;
            parse_route(&json, name)
        })();
        let _ = tx.send(result);
    });
    rx
}

#[derive(Clone, Copy)]
pub struct Weather {
    pub temperature: f64,
    pub clouds: f32,
    pub wet: bool,
    pub rain: f32,
    pub description: &'static str,
}
pub fn weather((lat, lon): (f64, f64)) -> mpsc::Receiver<Option<Weather>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let lon = (lon + 180.).rem_euclid(360.) - 180.;
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,precipitation,weather_code,cloud_cover"
            );
            let json: Json = serde_json::from_slice(&get(&url).ok()?).ok()?;
            let current = &json["current"];
            let code = current["weather_code"].as_u64()?;
            let precipitation = current["precipitation"].as_f64()?;
            let description = match code {
                0 => "Clear",
                1..=3 => "Cloudy",
                45 | 48 => "Fog",
                51..=57 => "Drizzle",
                61..=67 | 80..=82 => "Rain",
                71..=77 | 85 | 86 => "Snow",
                95..=99 => "Thunderstorm",
                _ => "Weather",
            };
            Some(Weather {
                temperature: current["temperature_2m"].as_f64()?,
                clouds: (current["cloud_cover"].as_f64()? * 0.01).clamp(0., 1.) as f32,
                wet: precipitation > 0. || code >= 51,
                rain: if matches!(code, 51..=67 | 80..=82 | 95..=99) {
                    (0.16 + precipitation as f32 * 0.19).min(1.)
                } else {
                    0.
                },
                description,
            })
        })();
        let _ = tx.send(result);
    });
    rx
}
type RoadEdge = ((i32, i32), (i32, i32));
fn footprint_key(points: &[Vec2]) -> Vec<(i32, i32)> {
    let mut key: Vec<_> = points
        .iter()
        .filter(|p| p.is_finite())
        .map(|p| {
            let q = (*p * 2.).round().as_ivec2();
            (q.x, q.y)
        })
        .collect();
    key.sort_unstable();
    key.dedup();
    key
}
fn unique_road_paths(
    points: &[Vec2],
    seen: &mut std::collections::HashSet<RoadEdge>,
) -> Vec<Vec<Vec2>> {
    let points = clean_polyline(points);
    let mut paths = Vec::new();
    let mut run = Vec::new();
    for pair in points.windows(2) {
        let key = |p: Vec2| {
            let p = (p * 2.).round().as_ivec2();
            (p.x, p.y)
        };
        let a = key(pair[0]);
        let b = key(pair[1]);
        let edge = if a <= b { (a, b) } else { (b, a) };
        if a != b && seen.insert(edge) {
            if run.is_empty() {
                run.push(pair[0]);
            }
            run.push(pair[1]);
        } else {
            if run.len() >= 2 {
                paths.push(std::mem::take(&mut run));
            }
            run.clear();
        }
    }
    if run.len() >= 2 {
        paths.push(run);
    }
    paths
}
pub fn city(q: &str, at: Option<(f64, f64)>) -> Res<World> {
    let (lat, lon) = if let Some(p) = at { p } else { lookup(q)? };
    let mut w = World::new(q, true);
    w.center = Some((lat, lon));
    let cover_job = std::thread::spawn(move || crate::worldcover::Cover::load((lat, lon)));
    if let Some((g, nn, step, sea)) = elevation(lat, lon) {
        w.elev_n = nn;
        w.elev_step = step;
        w.sea = sea;
        w.elev = Some(g);
    }

    let cx = (lon + 180.) / 360. * COUNT;
    let cy = (1. - lat.to_radians().tan().asinh() / std::f64::consts::PI) * COUNT / 2.;
    let width = 40075016.69 * lat.to_radians().cos() / COUNT;
    let mut rng = Rng(881);
    let url = source()?;
    let mut buildings: Vec<(Vec<Vec2>, f32, u32, u8)> = vec![];
    let mut parkings: Vec<Vec<Vec2>> = vec![];
    let mut water: Vec<(Vec<Vec2>, Vec<usize>)> = vec![];
    let mut beaches: Vec<Vec<Vec2>> = vec![];
    let mut names = Vec::<StreetName>::new();
    // (points with hole starts, colour, layer height offset)
    let mut lands: Vec<(Vec<Vec2>, Vec<usize>, u32, f32)> = vec![];
    let half = 880. / width;
    let mut ok = 0;
    let mut seen = std::collections::HashSet::new();
    let mut seen_buildings = std::collections::HashSet::new();
    for x in (cx - half).floor() as i32..=(cx + half).floor() as i32 {
        for y in (cy - half).floor() as i32..=(cy + half).floor() as i32 {
            let origin = vec2(
                ((x as f64 - cx) * width) as f32,
                ((y as f64 - cy) * width) as f32,
            );
            let Ok(tile) = fetch(&url, x.rem_euclid(COUNT as i32), y) else {
                continue;
            };
            ok += 1;
            for l in &tile.layers {
                if !matches!(
                    l.name.as_str(),
                    "transportation"
                        | "transportation_name"
                        | "water"
                        | "building"
                        | "landuse"
                        | "landcover"
                        | "park"
                ) {
                    continue;
                }
                let scale = width as f32 / l.extent.max(1) as f32;
                for f in &l.features {
                    let class = l.get(f, "class").map(|v| v.s.as_str()).unwrap_or("");
                    let width = match class {
                        "motorway" | "trunk" | "motorway_link" | "trunk_link" => 13.,
                        "primary" | "secondary" => 11.4,
                        "tertiary" => 9.8,
                        "minor" | "residential" | "unclassified" | "living_street" => 8.,
                        "service" => 5.8,
                        _ => 0.,
                    };
                    if l.name == "transportation"
                        && (f.kind != 2
                            || width == 0.
                            // We cannot render or drive underground yet. A
                            // tunnel drawn on the hillside is a false street
                            // and makes geocoded locations look unrelated.
                            || l.get(f, "brunnel").is_some_and(|v| v.s == "tunnel"))
                    {
                        continue;
                    }
                    if l.name == "transportation_name" {
                        if f.kind == 2
                            && let Some(name) = l.get(f, "name").map(|v| v.s.trim())
                            && !name.is_empty()
                        {
                            for path in lines(&f.geometry, origin, scale) {
                                for pair in path.windows(2) {
                                    if pair[0].distance_squared(pair[1]) > 1.
                                        && pair[0].min(pair[1]).max_element() < 1100.
                                        && pair[0].max(pair[1]).min_element() > -1100.
                                    {
                                        names.push(StreetName {
                                            a: pair[0],
                                            b: pair[1],
                                            text: name.to_owned(),
                                        });
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    let mut land_started = false;
                    for pts in lines(&f.geometry, origin, scale) {
                        if pts.len() < 2 {
                            continue;
                        }
                        let a = pts[0];
                        if l.name != "water"
                            && !pts.iter().any(|p| p.length_squared() < 882. * 882.)
                        {
                            continue;
                        }
                        match l.name.as_str() {
                            "transportation" => {
                                let paths = unique_road_paths(&pts, &mut seen);
                                if paths.is_empty() {
                                    continue;
                                }
                                let subclass =
                                    l.get(f, "subclass").map(|v| v.s.as_str()).unwrap_or("");
                                let freeway = matches!(
                                    class,
                                    "motorway" | "trunk" | "motorway_link" | "trunk_link"
                                ) || matches!(
                                    subclass,
                                    "motorway" | "trunk" | "motorway_link" | "trunk_link"
                                ) || l.get(f, "ramp").is_some_and(tile_flag);
                                // Signed flow is relative to the digitized line.
                                let flow = l.get(f, "oneway").map_or(0, tile_flow);
                                for path in paths {
                                    w.road_with_rules(
                                        match class {
                                            "motorway" => "Motorway",
                                            "primary" | "trunk" => "Main route",
                                            "secondary" | "tertiary" => "Avenue",
                                            "service" => "Access road",
                                            _ => "Local street",
                                        },
                                        &path,
                                        width,
                                        width > 8.,
                                        flow,
                                        freeway,
                                    );
                                }
                            }
                            "building"
                                if pts.len() >= 3
                                    && a.length() < 730.
                                    && buildings.len() < 4900 =>
                            {
                                // Tile buffers repeat complete footprints. Rendering
                                // both copies with different random facades causes
                                // depth fighting and whole-building flashes.
                                if area(&pts) <= 1. || !seen_buildings.insert(footprint_key(&pts)) {
                                    continue;
                                }
                                let h = l
                                    .get(f, "render_height")
                                    .map(|v| {
                                        v.f + (v.d + v.u as f64 + v.z as f64 + v.i as f64) as f32
                                    })
                                    .unwrap_or(0.);
                                // Real facade colour from the tile when present,
                                // else a palette stable for this footprint.
                                let cen = pts.iter().copied().sum::<Vec2>() / pts.len() as f32;
                                let colour = l
                                    .get(f, "colour")
                                    .or_else(|| l.get(f, "building:colour"))
                                    .and_then(tile_colour)
                                    .unwrap_or_else(|| {
                                        const PAL: [u32; 6] = [
                                            0xe2c69c, 0xeadcc3, 0xe0a77e, 0xdec8b5, 0xc9c9be,
                                            0xb9ccd1,
                                        ];
                                        let hs = (cen.x.round() as i64).wrapping_mul(73856093)
                                            ^ (cen.y.round() as i64).wrapping_mul(19349663);
                                        PAL[hs.rem_euclid(6) as usize]
                                    });
                                buildings.push((
                                    pts,
                                    if h >= 3. {
                                        h.min(210.)
                                    } else {
                                        rng.range(5., 15.)
                                    },
                                    colour,
                                    building_kind(l, f),
                                ));
                            }
                            "landuse" | "landcover" | "park"
                                if pts.len() > 2 && lands.len() < 900 =>
                            {
                                let is_parking = class == "parking"
                                    || l.get(f, "amenity").is_some_and(|v| v.s == "parking");
                                if is_parking && pts.len() >= 4 && parkings.len() < 500 {
                                    parkings.push(pts.clone());
                                }
                                let (colour, off) = landuse_style(&l.name, class);
                                let ring = clip_ring(&pts);
                                if class == "beach" && ring.len() >= 3 && area(&ring) > 0. {
                                    beaches.push(ring.clone());
                                }
                                // Earcut only uses boundary vertices: long triangles
                                // across a big polygon interpolate perimeter heights
                                // over the interior and sheet across the terrain.
                                // Small block/park polygons only; the draped base
                                // grid carries broad areas.
                                let diag = ring
                                    .iter()
                                    .fold((Vec2::splat(1e9), Vec2::splat(-1e9)), |a, p| {
                                        (a.0.min(*p), a.1.max(*p))
                                    });
                                if ring.len() < 3 || (diag.1 - diag.0).length() > 260. {
                                    // fully outside the loaded grid
                                } else if area(&ring) > 0. {
                                    lands.push((ring, vec![], colour, off));
                                    land_started = true;
                                } else if land_started {
                                    if let Some((ps, holes, _, _)) = lands.last_mut() {
                                        holes.push(ps.len());
                                        ps.extend(ring);
                                    }
                                }
                            }
                            "water" if pts.len() > 2 => {
                                if area(&pts) > 0. {
                                    water.push((pts, vec![]));
                                } else if let Some((ps, holes)) = water.last_mut() {
                                    holes.push(ps.len());
                                    ps.extend(pts)
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    if ok == 0 {
        return Err(ERR);
    }
    if w.seg.is_empty() {
        return Err("No drivable streets nearby. Try another spot.");
    }
    w.clean_road_surfaces();
    apply_street_names(&mut w, &names);
    // Look for a road that continues ahead of the car. A geocoder can
    // return a civic plaza right by the closed end of a service driveway.
    let mut candidates = w
        .seg
        .iter()
        .map(|s| {
            let p = s.closest(Vec2::ZERO).lerp((s.a + s.b) * 0.5, 0.18);
            let score =
                p.length() + if s.width < 7. { 110. } else { 0. } + (11. - s.width).max(0.) * 2.;
            (score, p, s.dir())
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = f32::MAX;
    for &(base, p, d) in candidates.iter().take(32) {
        let mut score = base;
        for j in 1..=6 {
            let (s, _, dist) = w.near(p + d * 10. * j as f32);
            if dist > s.width * 0.42 || s.dir().dot(d).abs() < 0.69 {
                score += 36.;
            }
        }
        if score < best {
            w.start = p;
            best = score;
        }
    }
    // Bench the elevation grid to each road ribbon near the roads, so the
    // terrain mesh (15 m cells) and the road mesh (tile-point chords) lie in
    // the same plane there instead of the terrain poking through the road
    // on crests and side-slopes. The sim drives on this same grid.
    let mut clear_grid: Option<Vec<f32>> = None;
    if let Some(grid) = &mut w.elev {
        let old = grid.clone();
        let (n, step) = (w.elev_n, w.elev_step);
        let half = step * (n as f32 - 1.) * 0.5;
        let mut clearance = vec![1e9f32; n * n];
        for seg in &w.seg {
            let hw = seg.width * 0.5;
            let dir = seg.dir();
            let normal = vec2(-dir.y, dir.x);
            let mn = seg.a.min(seg.b) - Vec2::splat(hw + 9.);
            let mx = seg.a.max(seg.b) + Vec2::splat(hw + 9.);
            let ix0 = (((mn.x + half) / step).floor() as i32).clamp(0, n as i32 - 1);
            let ix1 = (((mx.x + half) / step).ceil() as i32).clamp(0, n as i32 - 1);
            let iy0 = (((mn.y + half) / step).floor() as i32).clamp(0, n as i32 - 1);
            let iy1 = (((mx.y + half) / step).ceil() as i32).clamp(0, n as i32 - 1);
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    let p = vec2(-half + ix as f32 * step, -half + iy as f32 * step);
                    let q = seg.closest(p);
                    let rel = p - q;
                    let dist = rel.length();
                    if dist > hw + 7. {
                        continue;
                    }
                    let lat = rel.dot(normal).clamp(-hw, hw);
                    let hl = sample_grid(&old, n, step, q - normal * hw);
                    let hr = sample_grid(&old, n, step, q + normal * hw);
                    let rib = hl + (hr - hl) * ((lat + hw) / (2. * hw));
                    let wgt = 0.92 * (1. - ((dist - hw) / 7.).clamp(0., 1.));
                    let idx = iy as usize * n + ix as usize;
                    grid[idx] += (rib - grid[idx]) * wgt;
                    clearance[idx] = clearance[idx].min(dist - hw);
                }
            }
        }
        clear_grid = Some(clearance);
    }
    let elev_clone = w.elev.clone();
    let (en, estep) = (w.elev_n, w.elev_step);
    let ground_at = |p: Vec2| -> f32 {
        match &elev_clone {
            Some(g) => sample_grid(g, en.max(2), estep, p),
            None => 0.,
        }
    };
    // Sea bodies sit at sea level; inland lakes just above their lowest shore.
    let water_ys: Vec<f32> = water
        .iter()
        .map(|(ps, holes)| {
            if w.elev.is_none() {
                return 0.044;
            }
            let outer = &ps[..holes.first().copied().unwrap_or(ps.len())];
            // Only in-grid shore points may set the level (far points would
            // clamp to distant edge heights and float the pond).
            let near: Vec<Vec2> = outer
                .iter()
                .copied()
                .filter(|q| q.x.abs() <= 980. && q.y.abs() <= 980.)
                .collect();
            if near.is_empty() {
                return w.sea + 0.05;
            }
            let cen = near.iter().copied().sum::<Vec2>() / near.len() as f32;
            if w.ground(cen) < w.sea + 1.2 {
                w.sea + 0.05
            } else {
                near.iter()
                    .map(|&q| w.ground(q))
                    .fold(f32::INFINITY, f32::min)
                    + 0.05
            }
        })
        .collect();
    let cover = cover_job.join().unwrap_or_default();
    w.worldcover = !cover.is_empty();
    // Land-use colours are rasterised into the terrain grid instead of drawn
    // as separate draped polygons. Coarse earcut sheets could bridge over a
    // road on slopes and leave grass, park or farmland patches on asphalt.
    let (half, cell, far) = (950f32, 15f32, 4500f32);
    let cnt = (2. * half / cell).round() as usize;
    let mut land_cells = vec![0u32; cnt * cnt];
    if elev_clone.is_some() {
        for (ps, holes, colour, _) in &lands {
            let (lo, hi) = ps
                .iter()
                .fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |a, p| {
                    (a.0.min(*p), a.1.max(*p))
                });
            let ix0 = (((lo.x + half) / cell).floor() as i32).clamp(0, cnt as i32 - 1);
            let ix1 = (((hi.x + half) / cell).ceil() as i32).clamp(0, cnt as i32 - 1);
            let iy0 = (((lo.y + half) / cell).floor() as i32).clamp(0, cnt as i32 - 1);
            let iy1 = (((hi.y + half) / cell).ceil() as i32).clamp(0, cnt as i32 - 1);
            for j in iy0..=iy1 {
                for i in ix0..=ix1 {
                    let p = vec2(
                        -half + (i as f32 + 0.5) * cell,
                        -half + (j as f32 + 0.5) * cell,
                    );
                    if inside_poly(p, ps, holes) {
                        land_cells[j as usize * cnt + i as usize] = *colour;
                    }
                }
            }
        }
    }
    let m = &mut w.large;
    m.kind = LANDUSE;
    if elev_clone.is_some() {
        // Draped terrain grid over the loaded area plus an apron to the horizon.
        let pt = |x: f32, z: f32| {
            let p = vec2(x, z);
            // Dip the terrain mesh toward the analytic surface near roads so
            // mesh chords between cells can never cover the road ribbon.
            let low = match &clear_grid {
                Some(cg) => 0.46 * (1. - (sample_grid(cg, en.max(2), estep, p) / 7.).clamp(0., 1.)),
                None => 0.,
            };
            xyz(p, ground_at(p) - 0.04 - low)
        };
        for j in 0..cnt {
            for i in 0..cnt {
                let (x0, z0) = (-half + i as f32 * cell, -half + j as f32 * cell);
                let (a, b, c, d) = (
                    pt(x0, z0),
                    pt(x0 + cell, z0),
                    pt(x0 + cell, z0 + cell),
                    pt(x0, z0 + cell),
                );
                // Broad ground tint by elevation (urban -> hillside -> rock).
                let e = (a.y + c.y) * 0.5;
                let mut col = lerp_col(0x9aa08e, 0x6d7f56, (e / 26.).clamp(0., 1.));
                col = lerp_col(col, 0x8d8a7d, ((e - 42.) / 30.).clamp(0., 1.));
                if let Some(cover_col) = crate::worldcover::tint(
                    cover.at(moved((lat, lon), vec2(x0 + cell * 0.5, z0 + cell * 0.5))),
                ) {
                    col = lerp_col(col, cover_col, 0.75);
                }
                let land = land_cells[j * cnt + i];
                if land != 0 {
                    col = lerp_col(col, land, 0.88);
                }
                let hsh = (x0 * 12.9898 + z0 * 78.233).sin().abs();
                col = shade(col, 0.92 + 0.16 * hsh);
                m.quad(a, b, c, d, col);
            }
        }
        for i in 0..cnt {
            let x0 = -half + i as f32 * cell;
            let z0 = -half + i as f32 * cell;
            m.quad(
                pt(x0, -half),
                pt(x0 + cell, -half),
                pt(x0 + cell, -far),
                pt(x0, -far),
                0x9aa08e,
            );
            m.quad(
                pt(x0, far),
                pt(x0 + cell, far),
                pt(x0 + cell, half),
                pt(x0, half),
                0x9aa08e,
            );
            m.quad(
                pt(-far, z0),
                pt(-half, z0),
                pt(-half, z0 + cell),
                pt(-far, z0 + cell),
                0x9aa08e,
            );
            m.quad(
                pt(half, z0 + cell),
                pt(half, z0),
                pt(far, z0),
                pt(far, z0 + cell),
                0x9aa08e,
            );
        }
        for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
            m.quad(
                pt(sx * half, sz * half),
                pt(sx * far, sz * half),
                pt(sx * far, sz * far),
                pt(sx * half, sz * far),
                0x9aa08e,
            );
        }
    } else {
        m.quad(
            vec3(-2500., -0.03, -2500.),
            vec3(2500., -0.03, -2500.),
            vec3(2500., -0.03, 2500.),
            vec3(-2500., -0.03, 2500.),
            0x9aa08e,
        );
    }
    m.kind = WATER;
    for ((ps, holes), y) in water.iter().zip(&water_ys) {
        flat_fill(m, ps, holes, |_| *y, 0x438fa6);
    }
    for ring in parkings {
        parking_lot(&mut w, &ring);
    }
    for (ps, h, colour, kind) in buildings {
        let p = ps.iter().copied().sum::<Vec2>() / ps.len() as f32;
        if p.distance(w.start) < 9. || p.distance(ps[0]) > 140. {
            continue;
        }
        w.building_walls(&ps);
        let base = ps
            .iter()
            .map(|&q| w.ground(q))
            .fold(f32::INFINITY, f32::min)
            - 0.4;
        building(&mut w, &ps, h, base, colour, kind, &mut rng);
    }
    for _ in 0..1600 {
        let p = vec2(rng.range(-780., 780.), rng.range(-780., 780.));
        let land = cover.at(moved((lat, lon), p));
        if let Some(class) = land {
            if !matches!(class, 10 | 95)
                && (class != 20 || rng.f() > 0.21)
                && (class != 50 || rng.f() > 0.035)
            {
                continue;
            }
        } else if rng.f() > 0.26 {
            continue;
        }
        let (s, _, d) = w.near(p);
        if d < s.width * 0.5 + 2.
            || (!matches!(land, Some(10 | 95)) && d > 26.)
            || w.wall_contact(p).is_some()
            || water
                .iter()
                .any(|(ps, h)| inside(p, &ps[..h.first().copied().unwrap_or(ps.len())]))
        {
            continue;
        }
        let gy = w.ground(p);
        tree(
            w.mesh(p),
            xyz(p, gy - 0.05),
            rng.range(5., 10.),
            false,
            &mut rng,
        );
        w.solids.push((p, 0.34));
    }
    // Generate walks only within mapped beach polygons and outside water,
    // buildings and road ribbons. Split at gaps rather than bridging obstacles.
    for ring in &beaches {
        let lo = ring.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
        let hi = ring.iter().copied().fold(Vec2::splat(-f32::MAX), Vec2::max);
        let along_x = hi.x - lo.x > hi.y - lo.y;
        let mid = (lo + hi) * 0.5;
        let mut run = Vec::new();
        for i in 1..80 {
            let t = i as f32 / 80.;
            let p = if along_x {
                vec2(lo.x + (hi.x - lo.x) * t, mid.y)
            } else {
                vec2(mid.x, lo.y + (hi.y - lo.y) * t)
            };
            let (road, _, gap) = w.near(p);
            let safe = inside(p, ring)
                && gap > road.width * 0.5 + 2.
                && w.wall_contact(p).is_none()
                && !water.iter().any(|(ps, holes)| {
                    inside(p, &ps[..holes.first().copied().unwrap_or(ps.len())])
                });
            if safe {
                run.push(p);
            }
            if !safe || i == 79 {
                if run.len() >= 4 && run[0].distance(*run.last().unwrap()) > 12. {
                    w.walk_paths.push(std::mem::take(&mut run));
                }
                run.clear();
            }
        }
    }
    crate::dressing::streets(&mut w);
    Ok(w)
}
pub struct Job {
    pub rx: mpsc::Receiver<Res<(World, crate::render::Scene)>>,
    pub shift: Option<Vec2>,
}
pub fn load(q: String, shift: Option<(Vec2, (f64, f64))>) -> Job {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = if q.is_empty() {
            Ok(coast())
        } else {
            city(&q, shift.map(|(d, c)| moved(c, d)))
        };
        let _ = tx.send(result.map(|mut w| {
            let scene = crate::render::Scene::prepare(&mut w);
            (w, scene)
        }));
    });
    Job {
        rx,
        shift: shift.map(|v| v.0),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn building_tags_separate_detached_homes_from_apartments() {
        let layer = Layer {
            name: "building".into(),
            features: vec![],
            keys: vec!["building".into()],
            values: vec![Value {
                s: "house".into(),
                ..Default::default()
            }],
            extent: 4096,
        };
        let feature = Feature {
            tags: vec![0, 0],
            ..Default::default()
        };
        assert_eq!(building_kind(&layer, &feature), 1);
        let apartments = Layer {
            values: vec![Value {
                s: "apartments".into(),
                ..Default::default()
            }],
            ..layer
        };
        assert_eq!(building_kind(&apartments, &feature), 2);
    }
    #[test]
    fn mapped_parking_lots_get_draped_pavement_and_bay_lines() {
        let mut world = World::new("Parking", true);
        let ring = [
            vec2(-24., -12.),
            vec2(24., -12.),
            vec2(24., 12.),
            vec2(-24., 12.),
        ];
        parking_lot(&mut world, &ring);
        let vertices: Vec<_> = world.meshes.values().flat_map(|m| &m.vs).collect();
        assert!(vertices.iter().any(|v| v.kind == ASPHALT));
        assert!(vertices.iter().any(|v| v.kind == STRIPE));
        assert!(vertices.iter().all(|v| v.pos.iter().all(|p| p.is_finite())));
    }
    #[test]
    fn small_rectangular_city_homes_use_residential_geometry() {
        let mut w = World::new("Homes", true);
        let ring = [vec2(0., 0.), vec2(10., 0.), vec2(10., 8.), vec2(0., 8.)];
        building(&mut w, &ring, 7.5, 0., 0xc8bba1, 1, &mut Rng(42));
        let vertices: Vec<_> = w.meshes.values().flat_map(|m| &m.vs).collect();
        assert!(vertices.iter().any(|v| v.kind == HOUSE));
        assert!(vertices.iter().any(|v| v.kind == GLASS));
        assert!(vertices.iter().all(|v| v.pos.iter().all(|p| p.is_finite())));
    }
    #[test]
    fn repeated_building_footprints_have_one_stable_identity() {
        let a = vec![vec2(0., 0.), vec2(12., 0.), vec2(12., 9.), vec2(0., 9.)];
        let mut b = a.clone();
        b.reverse();
        b.rotate_left(1);
        b.push(b[0]);
        assert_eq!(footprint_key(&a), footprint_key(&b));
    }
    #[test]
    fn road_rules_accept_boolean_unsigned_and_signed_tile_properties() {
        assert!(tile_flag(&Value {
            b: true,
            ..Default::default()
        }));
        assert_eq!(
            tile_flow(&Value {
                u: 1,
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            tile_flow(&Value {
                z: -1,
                ..Default::default()
            }),
            -1
        );
        assert_eq!(
            tile_flow(&Value {
                s: "-1".into(),
                ..Default::default()
            }),
            -1
        );
        assert_eq!(tile_flow(&Value::default()), 0);
    }
    #[test]
    fn road_cleanup_deduplicates_reversed_and_partial_tile_edges() {
        let mut seen = std::collections::HashSet::new();
        let points = [vec2(0., 0.), vec2(10., 0.), vec2(20., 0.)];
        assert_eq!(unique_road_paths(&points, &mut seen).len(), 1);
        let reversed = [points[2], points[1], points[0]];
        assert!(unique_road_paths(&reversed, &mut seen).is_empty());
        let extended = [points[1], points[2], vec2(30., 0.)];
        assert_eq!(
            unique_road_paths(&extended, &mut seen),
            vec![vec![points[2], vec2(30., 0.)]]
        );
    }
    #[test]
    fn junction_cleanup_removes_crossing_paint_but_never_asphalt() {
        let mut w = World::new("Junction", true);
        w.road("A", &[vec2(-30., 0.), vec2(30., 0.)], 10., true);
        w.road("B", &[vec2(0., -30.), vec2(0., 30.)], 10., true);
        let count = |w: &World, kind: f32| {
            w.meshes
                .values()
                .flat_map(|m| &m.vs)
                .filter(|v| v.kind == kind)
                .count()
        };
        let asphalt = count(&w, ASPHALT);
        let stripes = count(&w, STRIPE);
        let sidewalk = count(&w, 14.);
        w.clean_road_surfaces();
        assert_eq!(count(&w, ASPHALT), asphalt);
        assert!(count(&w, STRIPE) < stripes);
        assert!(count(&w, 14.) < sidewalk);
    }
    #[test]
    fn coordinate_input_and_reprojection() {
        let center = lookup("43.73, 7.42").unwrap();
        let next = moved(center, vec2(490., -20.));
        assert!(next.0 > center.0 && next.1 > center.1);
        let old = moved(next, vec2(-490., 20.));
        assert!((old.0 - center.0).abs() < 0.000001 && (old.1 - center.1).abs() < 0.000001);
        assert!(positioned(center, next).distance(vec2(490., -20.)) < 0.01);
        assert!(lookup("95, 20").is_err());
    }
    #[test]
    fn cove_is_not_filled() {
        let polygon = [
            vec2(0., 0.),
            vec2(5., 0.),
            vec2(5., 5.),
            vec2(3., 1.),
            vec2(0., 5.),
        ];
        let mut m = Mesh::default();
        flat_fill(&mut m, &polygon, &[], |_| 0., 0xffffff);
        assert_eq!(m.vs.len(), 9);
        let sum: f32 =
            m.vs.chunks_exact(3)
                .map(|t| {
                    area(
                        &t.iter()
                            .map(|v| flat(Vec3::from_array(v.pos)))
                            .collect::<Vec<_>>(),
                    )
                    .abs()
                })
                .sum();
        assert!((sum - area(&polygon)).abs() < 0.00001);
    }
    #[test]
    fn street_names_do_not_jump_to_crossing_or_parallel_roads() {
        let mut w = World::new("Test", true);
        for (y, name) in [(0., "Local street"), (24., "Avenue")] {
            w.road(name, &[vec2(0., y), vec2(80., y)], 8., false);
        }
        let labels = [
            StreetName {
                a: vec2(0., 0.),
                b: vec2(80., 0.),
                text: "Main Street".to_owned(),
            },
            StreetName {
                a: vec2(39., -10.),
                b: vec2(39., 34.),
                text: "Cross Street".to_owned(),
            },
            StreetName {
                a: vec2(0., 24.),
                b: vec2(80., 24.),
                text: "North Road".to_owned(),
            },
        ];
        apply_street_names(&mut w, &labels);
        assert_eq!(w.roads, ["Main Street", "North Road"]);
    }
    #[test]
    fn osrm_turns_follow_road_distance_and_detect_deviation() {
        let start = (40., -73.);
        let turn = moved(start, vec2(0., -100.));
        let end = moved(start, vec2(100., -100.));
        let json = serde_json::json!({
            "routes": [{
                "distance": 200, "duration": 120,
                "geometry": {"coordinates": [
                    [start.1, start.0], [turn.1, turn.0], [end.1, end.0]
                ]},
                "legs": [{"steps": [
                    {"name":"Main Street","maneuver":{"type":"depart","location":[start.1,start.0]}},
                    {"name":"East Street","maneuver":{"type":"turn","modifier":"right","location":[turn.1,turn.0]}},
                    {"name":"","maneuver":{"type":"arrive","location":[end.1,end.0]}}
                ]}]
            }]
        });
        let route = parse_route(&json, "Test destination".to_owned()).unwrap();
        let g = guidance(&route, moved(start, vec2(0., -30.))).unwrap();
        assert!(
            g.instruction.contains("right onto East Street"),
            "{}",
            g.instruction
        );
        assert!((g.metres_to_turn - 70.).abs() < 1.);
        assert!((g.metres_left - 170.).abs() < 1.);
        assert!(
            guidance(&route, moved(start, vec2(60., -20.)))
                .unwrap()
                .off_route
        );
        assert!(guidance(&route, end).unwrap().arrived);
    }
}
