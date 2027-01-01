use crate::mesh::*;
use glam::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub road: usize,
    pub start: f32,
    pub len: f32,
    pub h_a: f32,
    pub h_b: f32,
}
impl Segment {
    pub fn dir(self) -> Vec2 {
        (self.b - self.a) / self.len
    }
    pub fn closest(self, p: Vec2) -> Vec2 {
        let d = self.dir();
        self.a + d * (p - self.a).dot(d).clamp(0., self.len)
    }
}
pub struct World {
    pub name: String,
    pub city: bool,
    pub worldcover: bool,
    pub roads: Vec<String>,
    /// Permitted OSM travel direction along each road path: +1 forward, -1
    /// backward, 0 for ordinary two-way streets.
    pub oneway: Vec<i8>,
    /// Controlled-access roads and ramps are reserved for the player.
    pub freeway: Vec<bool>,
    pub road_len: Vec<f32>,
    pub seg: Vec<Segment>,
    pub meshes: HashMap<(i32, i32), Mesh>,
    pub large: Mesh,
    pub route_len: f32,
    pub start: Vec2,
    /// Ground-following pedestrian-only promenades and verified beach paths.
    pub walk_paths: Vec<Vec<Vec2>>,
    pub solids: Vec<(Vec2, f32)>,
    walls: HashMap<(i32, i32), Vec<(Vec2, Vec2, Vec2)>>,
    road_cells: HashMap<(i32, i32), Vec<usize>>,
    pub center: Option<(f64, f64)>,
    // Real-world terrain elevation grid (row-major, +y south), when loaded.
    pub elev: Option<Vec<f32>>,
    pub elev_n: usize,
    pub elev_step: f32,
    pub sea: f32,
}
pub fn sample_grid(g: &[f32], n: usize, step: f32, p: Vec2) -> f32 {
    let half = step * (n as f32 - 1.) * 0.5;
    let x = ((p.x + half) / step).clamp(0., n as f32 - 1.001);
    let y = ((p.y + half) / step).clamp(0., n as f32 - 1.001);
    let ix = x.floor() as usize;
    let iy = y.floor() as usize;
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let at = |i: usize, j: usize| g[j.min(n - 1) * n + i.min(n - 1)];
    at(ix, iy) * (1. - fx) * (1. - fy)
        + at(ix + 1, iy) * fx * (1. - fy)
        + at(ix, iy + 1) * (1. - fx) * fy
        + at(ix + 1, iy + 1) * fx * fy
}
pub const CELL: f32 = 100.;
pub fn island(p: Vec2) -> f32 {
    let x = p.x;
    let z = p.y;
    let shore = (x + 27. + 10. * (z * 0.014).sin()).min(0.);
    let t = (x / 370.).clamp(0., 1.);
    let hill = t * t * (3. - 2. * t);
    2.8 * (z * 0.009).sin()
        + 1.6 * (x * 0.02 + z * 0.011).cos()
        + 0.014 * (x + 18.).max(0.)
        + shore * 0.58
        + hill * (12. + 10. * (x * 0.008 + z * 0.006).sin() + 7. * (z * 0.011).cos())
}
impl World {
    pub fn new(name: &str, city: bool) -> Self {
        Self {
            name: name.to_owned(),
            city,
            worldcover: false,
            roads: vec![],
            oneway: vec![],
            freeway: vec![],
            road_len: vec![],
            seg: vec![],
            meshes: HashMap::new(),
            large: Mesh::default(),
            route_len: 0.,
            solids: vec![],
            walls: HashMap::new(),
            road_cells: HashMap::new(),
            start: Vec2::ZERO,
            walk_paths: vec![],
            center: None,
            elev: None,
            elev_n: 0,
            elev_step: 1.,
            sea: 0.,
        }
    }
    pub fn ground(&self, p: Vec2) -> f32 {
        let terrain = if self.city {
            match &self.elev {
                Some(g) => sample_grid(g, self.elev_n.max(2), self.elev_step, p),
                None => 0.,
            }
        } else {
            island(p)
        };
        let Some(indices) = self.road_cells.get(&wall_cell(p)) else {
            return terrain;
        };
        let mut nearest = None;
        for &index in indices {
            let Some(segment) = self.seg.get(index) else {
                continue;
            };
            let q = segment.closest(p);
            let distance = q.distance(p);
            if distance <= segment.width * 0.5 + 0.2
                && nearest.is_none_or(|(best, _): (f32, f32)| distance < best)
            {
                let t = ((p - segment.a).dot(segment.dir()) / segment.len).clamp(0., 1.);
                nearest = Some((distance, segment.h_a + (segment.h_b - segment.h_a) * t));
            }
        }
        nearest.map_or(terrain, |(_, height)| height)
    }
    pub fn surface(&self, p: Vec2) -> Vec3 {
        xyz(p, self.ground(p) + 0.115)
    }
    pub fn building_walls(&mut self, ring: &[Vec2]) {
        let edges = ring.iter().zip(ring.iter().cycle().skip(1));
        let area: f32 = edges.clone().map(|(&a, &b)| a.perp_dot(b)).sum();
        for (&a, &b) in edges {
            let outward = -right((b - a).normalize_or_zero()) * area.signum();
            let lo = a.min(b) - Vec2::splat(1.5);
            let hi = a.max(b) + Vec2::splat(1.5);
            let (lo, hi) = (wall_cell(lo), wall_cell(hi));
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    self.walls.entry((x, y)).or_default().push((a, b, outward));
                }
            }
        }
    }
    pub fn wall_contact(&self, p: Vec2) -> Option<(Vec2, Vec2)> {
        let mut closest = 1.05f32.powi(2);
        let mut hit = None;
        for &(a, b, outward) in self.walls.get(&wall_cell(p))? {
            let ab = b - a;
            let along = ((p - a).dot(ab) / ab.length_squared().max(0.001)).clamp(0., 1.);
            let q = a + ab * along;
            let d = p.distance_squared(q);
            if d < closest {
                closest = d;
                let normal = if (p - q).dot(outward) > 0. {
                    (p - q).normalize_or(outward)
                } else {
                    outward
                };
                hit = Some((q + normal * 1.06, normal));
            }
        }
        hit
    }
    pub fn mesh(&mut self, p: Vec2) -> &mut Mesh {
        self.meshes
            .entry(((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32))
            .or_default()
    }
    pub fn near(&self, p: Vec2) -> (Segment, Vec2, f32) {
        let mut best = (self.seg[0], self.seg[0].a, f32::INFINITY);
        for &s in &self.seg {
            let q = s.closest(p);
            let d = q.distance_squared(p);
            if d < best.2 {
                best = (s, q, d)
            }
        }
        best.2 = best.2.sqrt();
        best
    }
    pub fn along(&self, d: f32) -> (Vec2, Vec2) {
        let d = d.rem_euclid(self.route_len);
        let k = self
            .seg
            .partition_point(|s| s.road == 0 && s.start + s.len <= d);
        let s = self.seg[k.min(self.seg.len() - 1)];
        (s.a + s.dir() * (d - s.start), s.dir())
    }
    /// Position, travel direction and width at `s` metres along a road path.
    pub fn lane_at(&self, road: usize, s: f32) -> Option<(Vec2, Vec2, f32)> {
        let len = *self.road_len.get(road)?;
        if len <= 0. {
            return None;
        }
        let s = s.rem_euclid(len);
        let k = self
            .seg
            .partition_point(|x| x.road < road || (x.road == road && x.start + x.len <= s + 1e-4));
        let seg = *self.seg.get(k)?;
        if seg.road != road {
            return None;
        }
        let d = seg.dir();
        Some((seg.a + d * (s - seg.start).clamp(0., seg.len), d, seg.width))
    }
    /// Roads with at least `min_len` metres of path, nearest to `p` first:
    /// (road id, distance, length).
    pub fn road_candidates(&self, p: Vec2, min_len: f32) -> Vec<(usize, f32, f32)> {
        let mut out: Vec<(usize, f32, f32)> = self
            .road_len
            .iter()
            .enumerate()
            .filter(|(_, l)| **l >= min_len)
            .map(|(id, &l)| (id, f32::MAX, l))
            .collect();
        for s in &self.seg {
            if let Some(c) = out.iter_mut().find(|c| c.0 == s.road) {
                c.1 = c.1.min(s.closest(p).distance(p));
            }
        }
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }
    pub fn road(&mut self, name: &str, pts: &[Vec2], width: f32, mark: bool) {
        self.road_with_rules(name, pts, width, mark, 0, false);
    }
    pub fn is_freeway(&self, road: usize) -> bool {
        self.freeway.get(road).copied().unwrap_or(false)
    }
    pub fn road_with_rules(
        &mut self,
        name: &str,
        pts: &[Vec2],
        width: f32,
        mark: bool,
        flow: i8,
        freeway: bool,
    ) {
        let clean = clean_polyline(pts);
        let pts = clean.as_slice();
        if pts.len() < 2 {
            return;
        }
        let id = self.roads.len();
        self.roads.push(name.to_owned());
        self.oneway.push(flow);
        self.freeway.push(freeway);
        self.road_len.push(0.);
        let mut length = 0.;
        let mut path = vec![];
        for pp in pts.windows(2) {
            let d = pp[1] - pp[0];
            let n = if self.city {
                // Tile polylines can run hundreds of metres between points;
                // subdivide so the ribbon follows terrain instead of cutting
                // through it on one long chord.
                (d.length() / 8.).ceil().max(1.) as usize
            } else {
                (d.length() / 4.).ceil() as usize
            };
            for j in 0..n {
                let p = pp[0] + d * (j as f32 / n as f32);
                if path.last().is_none_or(|q: &Vec2| q.distance(p) > 0.05) {
                    path.push(p)
                }
            }
        }
        if let Some(&p) = pts.last() {
            path.push(p)
        }
        let mut dash = 0.;
        let offset = |i: usize| {
            let p = path[i];
            let closed = path.len() > 3 && path.first() == path.last();
            let prev = if i > 0 {
                path[i - 1]
            } else if closed {
                path[path.len() - 2]
            } else {
                p
            };
            let next = path
                .get(i + 1)
                .copied()
                .unwrap_or_else(|| if closed { path[1] } else { p });
            let a = (p - prev).normalize_or_zero();
            let b = (next - p).normalize_or_zero();
            let normal = (a + b).normalize_or(a);
            right(normal) / normal.dot(if i == 0 { b } else { a }).max(0.72)
        };
        let city = self.city;
        let elev_data = self.elev.clone();
        let (elev_n, elev_step) = (self.elev_n, self.elev_step);
        for i in 1..path.len() {
            let (a, b) = (path[i - 1], path[i]);
            let len = a.distance(b);
            if len < 0.05 {
                continue;
            }
            let base_ground = |p: Vec2| {
                if city {
                    match &elev_data {
                        Some(g) => sample_grid(g, elev_n.max(2), elev_step, p),
                        None => 0.,
                    }
                } else {
                    island(p)
                }
            };
            let seg = Segment {
                a,
                b,
                width,
                road: id,
                start: length,
                len,
                h_a: base_ground(a),
                h_b: base_ground(b),
            };
            let seg_index = self.seg.len();
            self.seg.push(seg);
            let pad = Vec2::splat(width * 0.5 + 0.2);
            let lo = wall_cell(a.min(b) - pad);
            let hi = wall_cell(a.max(b) + pad);
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    self.road_cells.entry((x, y)).or_default().push(seg_index);
                }
            }
            length += len;
            let (na, nb) = (offset(i - 1), offset(i));
            let (pa, pb) = (xyz(a, seg.h_a + 0.115), xyz(b, seg.h_b + 0.115));
            let m = self.mesh(a);
            m.model = Mat4::IDENTITY;
            let mut band = |l: f32, r: f32, h: f32, c: u32, k: f32| {
                m.kind = k;
                let at = |p: Vec2, n: Vec2, t: f32| {
                    let v = p + n * t;
                    xyz(
                        v,
                        if city {
                            (match &elev_data {
                                Some(g) => sample_grid(g, elev_n.max(2), elev_step, v),
                                None => 0.,
                            }) + 0.115
                                + h
                        } else {
                            island(v) + 0.115 + h
                        },
                    )
                };
                let steps = if city {
                    1
                } else {
                    ((r - l) / 2.5).ceil() as i32
                };
                for k in 0..steps {
                    let u = l + (r - l) * k as f32 / steps as f32;
                    let v = l + (r - l) * (k + 1) as f32 / steps as f32;
                    m.quad(at(a, na, u), at(a, na, v), at(b, nb, v), at(b, nb, u), c);
                    m.map_quad(u, v, seg.start, length);
                }
            };
            let hw = width * 0.5;
            band(
                -hw - 0.55,
                hw + 0.55,
                -0.028,
                if city { 0xb9b7aa } else { 0xbba68a },
                GRAVEL,
            );
            if city && !freeway {
                for side in [-1., 1.] {
                    let a = side * (hw + 0.1);
                    let b = side * (hw + 1.58);
                    band(a.min(b), a.max(b), -0.045, 0xbab6a9, 14.);
                }
            }
            band(-hw, hw, 0., 0x484c56, ASPHALT);
            if mark {
                for t in [hw - 0.33, -hw + 0.33] {
                    band(t - 0.075, t + 0.075, 0.014, 0xfff8dd, STRIPE)
                }
                if freeway {
                    // Multi-lane freeway: solid white shoulder lines plus
                    // evenly spaced dashed lane separators, all aligned to
                    // the road's accumulated distance so joints stay seamless.
                    for t in [-hw + 0.55, hw - 0.55] {
                        band(t - 0.045, t + 0.045, 0.018, 0xf4f1df, STRIPE);
                    }
                    let axis = seg.dir();
                    let normal = right(axis);
                    let mut at = 8. - seg.start.rem_euclid(8.);
                    while at < len {
                        let a = pa.lerp(pb, at / len) + Vec3::Y * 0.02;
                        let b = pa.lerp(pb, ((at + 3.2) / len).min(1.)) + Vec3::Y * 0.02;
                        for t in [-width / 6., width / 6.] {
                            let offset = xyz(normal * t, 0.);
                            m.kind = STRIPE;
                            m.quad(
                                a + offset - xyz(normal * 0.055, 0.),
                                a + offset + xyz(normal * 0.055, 0.),
                                b + offset + xyz(normal * 0.055, 0.),
                                b + offset - xyz(normal * 0.055, 0.),
                                0xf4f1df,
                            );
                        }
                        at += 8.;
                    }
                } else if !city {
                    for t in [-0.135, 0.135] {
                        band(t - 0.061, t + 0.061, 0.015, 0xffc14e, STRIPE)
                    }
                } else {
                    let v = xyz(right(seg.dir()) * 0.085, 0.);
                    m.kind = STRIPE;
                    while dash < len {
                        let a = pa.lerp(pb, dash / len) + Vec3::Y * 0.015;
                        let b = pa.lerp(pb, ((dash + 3.) / len).min(1.)) + Vec3::Y * 0.015;
                        m.quad(
                            a - v,
                            a + v,
                            b + v,
                            b - v,
                            if flow != 0 { 0xf1efdf } else { 0xffdc83 },
                        );
                        dash += 8.;
                    }
                    dash -= len;
                }
            }
            m.kind = 0.;
            if city && len > 20. {
                for p in [pa, pb] {
                    m.cone(p - Vec3::Y * 0.025, hw, hw, 0.022, 10, 0x484c56);
                }
            }
        }
        self.road_len[id] = length;
        if id == 0 {
            self.route_len = length;
        }
    }
    /// Remove curb sheets and road stripes that cut across another road's
    /// pavement. Use a small spatial index instead of scanning every road for
    /// every triangle; the actual asphalt surface is never removed.
    pub fn clean_road_surfaces(&mut self) {
        let mut grid: HashMap<(i32, i32), Vec<Segment>> = HashMap::new();
        for &s in &self.seg {
            let pad = Vec2::splat(s.width * 0.5 + 2.);
            let lo = ((s.a.min(s.b) - pad) / 32.).floor().as_ivec2();
            let hi = ((s.a.max(s.b) + pad) / 32.).floor().as_ivec2();
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    grid.entry((x, y)).or_default().push(s);
                }
            }
        }
        for mesh in self.meshes.values_mut() {
            let old = std::mem::take(&mut mesh.vs);
            for triangle in old.chunks_exact(3) {
                let kind = triangle[0].kind;
                let mut keep = true;
                if kind == STRIPE || kind == 14. {
                    let a = flat(Vec3::from(triangle[0].pos));
                    let b = flat(Vec3::from(triangle[1].pos));
                    let c = flat(Vec3::from(triangle[2].pos));
                    let center = (a + b + c) / 3.;
                    let key = (center / 32.).floor().as_ivec2();
                    let edges = [b - a, c - b, a - c];
                    let axis = edges
                        .into_iter()
                        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
                        .unwrap()
                        .normalize_or(Vec2::X);
                    if let Some(roads) = grid.get(&(key.x, key.y)) {
                        keep = !roads.iter().any(|s| {
                            let within = s.closest(center).distance(center) < s.width * 0.5 - 0.12;
                            within && (kind == 14. || axis.dot(s.dir()).abs() < 0.90)
                        });
                    }
                }
                if keep {
                    mesh.vs.extend_from_slice(triangle);
                }
            }
        }
    }
}
/// Remove zero-length points and tiny out-and-back survey spikes, not genuine
/// bends or long hairpins.
pub fn clean_polyline(points: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::new();
    for &p in points {
        if !p.is_finite() || out.last().is_some_and(|q| q.distance_squared(p) < 0.0225) {
            continue;
        }
        if out.len() >= 2
            && out[out.len() - 2].distance_squared(p) < 0.0625
            && out.last().unwrap().distance(p) < 2.5
        {
            out.pop();
            continue;
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod road_appearance_tests {
    use super::*;

    #[test]
    fn freeways_render_extra_white_lane_and_shoulder_markings() {
        let points = [vec2(-80., 0.), vec2(80., 0.)];
        let mut freeway = World::new("Freeway", true);
        freeway.road_with_rules("Motorway", &points, 13., true, 1, true);
        let stripes = freeway
            .meshes
            .values()
            .flat_map(|mesh| &mesh.vs)
            .filter(|vertex| vertex.kind == STRIPE)
            .count();
        let mut local = World::new("Local", true);
        local.road_with_rules("Street", &points, 8., true, 0, false);
        let local_stripes = local
            .meshes
            .values()
            .flat_map(|mesh| &mesh.vs)
            .filter(|vertex| vertex.kind == STRIPE)
            .count();
        assert!(stripes > local_stripes, "{stripes} vs {local_stripes}");
    }

    #[test]
    fn car_ground_uses_the_road_deck_after_terrain_benching() {
        let mut world = World::new("Deck", true);
        world.elev_n = 9;
        world.elev_step = 25.;
        world.elev = Some(vec![2.; 81]);
        world.road("Road", &[vec2(-80., 0.), vec2(80., 0.)], 12., true);
        world.elev = Some(vec![20.; 81]);
        assert!((world.ground(Vec2::ZERO) - 2.).abs() < 0.01);
        assert!((world.ground(vec2(0., 20.)) - 20.).abs() < 0.01);
    }
}
fn wall_cell(p: Vec2) -> (i32, i32) {
    let cell = (p / 24.).floor().as_ivec2();
    (cell.x, cell.y)
}

pub fn smooth(nodes: &[Vec2]) -> Vec<Vec2> {
    let n = nodes.len();
    let mut path = vec![];
    for i in 0..n {
        let (a, b, c, d) = (
            nodes[(i + n - 1) % n],
            nodes[i],
            nodes[(i + 1) % n],
            nodes[(i + 2) % n],
        );
        let steps = (b.distance(c) / 5.).ceil() as usize;
        for j in 0..steps {
            let t = j as f32 / steps as f32;
            path.push(
                0.5 * ((2. * b)
                    + (-a + c) * t
                    + (2. * a - 5. * b + 4. * c - d) * t * t
                    + (-a + 3. * b - 3. * c + d) * t * t * t),
            );
        }
    }
    path.push(nodes[0]);
    path
}
pub fn tree(m: &mut Mesh, p: Vec3, size: f32, pine: bool, rng: &mut Rng) {
    m.model = Mat4::IDENTITY;
    m.kind = 0.;
    m.cone(
        p - Vec3::Y,
        size * 0.038,
        size * 0.021,
        size * 0.62 + 1.,
        6,
        0x654939,
    );
    let quarter = if pine {
        (rng.f() * 2.).floor()
    } else if rng.f() < 0.24 {
        3.
    } else {
        2.
    };
    let scale = rng.range(0.83, 1.14);
    let start = rng.range(0., 3.14);
    m.kind = LEAVES;
    let base = p - Vec3::Y * 0.16;
    for i in 0..3 {
        let dir = xyz(fwd(start + i as f32 * std::f32::consts::PI / 3.), 0.)
            * size
            * scale
            * if pine { 0.32 } else { 0.46 };
        let top = base + Vec3::Y * size;
        m.quad(base - dir, base + dir, top + dir, top - dir, 0xffffff);
        m.map_quad(quarter * 0.25, (quarter + 1.) * 0.25, 1., 0.);
    }
    m.kind = 0.;
}
fn chalet(m: &mut Mesh, pos: Vec3, yaw: f32, rng: &mut Rng) {
    let c = rng.pick(&[0xc8bfa7, 0xbeb1a2, 0xb29a82, 0xd3c5b8, 0xaca59a]);
    let roof = rng.pick(&[0x6f4234, 0x993d22, 0x424052, 0x60473e]);
    let pose = Mat4::from_translation(pos) * Mat4::from_rotation_y(-yaw);
    crate::houses::draw(
        m,
        pose,
        vec3(
            rng.range(9.5, 11.5),
            rng.range(7.4, 8.4),
            rng.range(7.4, 8.5),
        ),
        c,
        roof,
    );
}
/// Deterministic physical barrier for crash-regression captures.
pub fn crash_test() -> World {
    let mut w = World::new("Crash test", true);
    w.road("Test lane", &[vec2(0., 100.), vec2(0., -100.)], 10., true);
    w.large.kind = GROUND;
    w.large.quad(
        vec3(-150., -0.03, -150.),
        vec3(150., -0.03, -150.),
        vec3(150., -0.03, 150.),
        vec3(-150., -0.03, 150.),
        0x6e7b68,
    );
    w.building_walls(&[
        vec2(-7., -14.),
        vec2(7., -14.),
        vec2(7., -15.),
        vec2(-7., -15.),
    ]);
    let m = w.mesh(vec2(0., -14.));
    m.kind = WALL;
    m.block(vec3(0., 0.8, -14.5), vec3(14., 1.6, 1.), 0x9d9e98);
    m.kind = DARK;
    for i in -9..10 {
        m.block(
            vec3(i as f32 * 0.7, 1.18, -13.985),
            vec3(0.27, 0.30, 0.025),
            if i % 2 == 0 { 0xe9b83b } else { 0x1c2731 },
        );
    }
    m.kind = 0.;
    w
}
pub fn coast() -> World {
    let mut w = World::new("Azure Pass", false);
    let mut rng = Rng(987654);
    let route = smooth(&[
        vec2(0., 0.),
        vec2(0., -100.),
        vec2(38., -210.),
        vec2(20., -340.),
        vec2(98., -495.),
        vec2(125., -695.),
        vec2(48., -890.),
        vec2(190., -1130.),
        vec2(490., -1220.),
        vec2(766., -1140.),
        vec2(990., -1180.),
        vec2(1160., -990.),
        vec2(935., -855.),
        vec2(800., -765.),
        vec2(935., -630.),
        vec2(1160., -565.),
        vec2(1270., -290.),
        vec2(1130., -45.),
        vec2(885., -70.),
        vec2(680., 60.),
        vec2(530., 225.),
        vec2(285., 155.),
        vec2(82., 210.),
        vec2(0., 110.),
    ]);
    w.road("Azure Pass", &route, 10.8, true);
    let fork = smooth(&[
        vec2(98., -495.),
        vec2(315., -548.),
        vec2(430., -455.),
        vec2(590., -420.),
        vec2(795., -490.),
        vec2(935., -630.),
        vec2(555., -1020.),
    ]);
    let end = fork
        .iter()
        .position(|p| p.distance(vec2(935., -630.)) < 1.)
        .unwrap();
    w.road("Mill Creek", &fork[..=end], 8.7, true);
    w.road(
        "Pine Row",
        &[
            vec2(490., -1220.),
            vec2(512., -880.),
            vec2(507., -432.),
            vec2(530., 225.),
        ],
        8.6,
        true,
    );

    w.large.kind = WATER;
    // A shoreline promenade on the dry strip between the pass and the lake.
    // Its own path keeps beach walkers off the vehicle road.
    w.walk_paths.push(
        (0..=30)
            .map(|i| {
                let y = -180. + i as f32 * 10.;
                vec2(-17. + 2. * (y * 0.02).sin(), y)
            })
            .collect(),
    );
    w.large.quad(
        vec3(-3100., -6., -3200.),
        vec3(-3100., -6., 2600.),
        vec3(3600., -6., 2600.),
        vec3(3600., -6., -3200.),
        0x309dac,
    );
    for i in -1..18 {
        for j in -17..7 {
            let base = vec2(i as f32, j as f32) * CELL;
            let m = w.mesh(base);
            m.kind = GROUND;
            for a in 0..20 {
                for b in 0..20 {
                    let point = |a: i32, b: i32| {
                        let p = base + vec2(a as f32, b as f32) * 5.;
                        xyz(p, island(p))
                    };
                    m.quad(
                        point(a, b),
                        point(a, b + 1),
                        point(a + 1, b + 1),
                        point(a + 1, b),
                        0x819751,
                    );
                }
            }
        }
    }
    w.large.kind = 0.;
    for _ in 0..7800 {
        let p = vec2(rng.range(-22., 1630.), rng.range(-1580., 540.));
        let (_, _, d) = w.near(p);
        if d < 11. || (d > 135. && rng.f() > 0.43) || (p.x < 0. && p.y > -400.) {
            continue;
        }
        let pine = rng.f() < 0.74;
        tree(
            w.mesh(p),
            xyz(p, island(p)),
            rng.range(5., 16.),
            pine,
            &mut rng,
        );
        if d < 64. {
            w.solids.push((p, 0.4))
        }
    }
    let mut last = None;
    for i in 0..(w.route_len / 8.) as usize {
        let s = i as f32 * 8.;
        let (p, d) = w.along(s);
        let r = right(d);
        if (485.0..560.0).contains(&s)
            || (p.x - 510.).abs() < 26.
            || p.distance(vec2(935., -630.)) < 40.
        {
            last = None;
            continue;
        }
        if p.x < 150. || (p.x > 760. && i % 53 < 34) {
            let a = p - r * 6.12;
            let post = w.surface(a);
            let m = w.mesh(a);
            m.kind = METAL;
            m.block(post + Vec3::Y * 0.3, vec3(0.16, 1.36, 0.16), 0x677075);
            if let Some(prev) = last {
                m.beam(
                    prev + Vec3::Y * 0.72,
                    post + Vec3::Y * 0.72,
                    0.15,
                    0.29,
                    0x959697,
                );
                for y in [0.6, 0.79] {
                    m.beam(
                        prev + Vec3::Y * y,
                        post + Vec3::Y * y,
                        0.22,
                        0.047,
                        0xbfc0bb,
                    );
                }
            }
            m.kind = LIGHT;
            m.block(post + Vec3::Y * 0.99, vec3(0.18, 0.12, 0.18), 0xffbe36);
            m.kind = 0.;
            last = Some(post);
        } else {
            last = None
        }
        if i % 3 == 1 {
            let pos = p + r * 6.08;
            let pt = w.surface(pos);
            let m = w.mesh(pos);
            m.place(pt, angle(d));
            m.block(vec3(0., 0.44, 0.), vec3(0.18, 1.29, 0.18), 0xf4e9d7);
            m.block(vec3(0., 0.8, 0.), vec3(0.2, 0.27, 0.2), 0x22232b);
            m.kind = LIGHT;
            m.block(vec3(0., 0.81, 0.111), vec3(0.12, 0.13, 0.02), 0xff6e33);
            m.kind = 0.;
            m.model = Mat4::IDENTITY;
        }
        let village =
            (72.0..340.).contains(&s) || (p.x > 375. && p.x < 760.) || (p.y > -420. && p.x > 980.);
        if village && i % 3 == 2 {
            for side in [1., -1.] {
                if side < 0. && p.x < 130. {
                    continue;
                }
                let q = p + r * side * rng.range(19., 33.);
                if w.near(q).2 < 13. {
                    continue;
                }
                chalet(
                    w.mesh(q),
                    xyz(q, island(q)),
                    angle(d) - side * std::f32::consts::FRAC_PI_2,
                    &mut rng,
                );
                w.solids.push((q, 5.8));
            }
        }
        if (village || s < 76.) && i % 3 == 0 {
            let pos = p + r * rng.range(9.2, 13.);
            tree(
                w.mesh(pos),
                xyz(pos, island(pos)),
                rng.range(8., 16.),
                i % 2 == 0,
                &mut rng,
            );
            w.solids.push((pos, 0.35));
        }
        if village && i % 5 == 3 {
            let pos = p + r * 7.05;
            let m = w.mesh(pos);
            m.place(xyz(pos, island(pos)), angle(d));
            m.cone(Vec3::ZERO, 0.13, 0.065, 6., 7, 0x303942);
            m.beam(
                vec3(0., 5.92, 0.),
                vec3(-1.7, 6.25, 0.),
                0.12,
                0.12,
                0x303942,
            );
            m.block(vec3(-1.82, 6.25, 0.), vec3(1., 0.16, 0.43), 0x303942);
            m.kind = LIGHT;
            m.block(vec3(-1.82, 6.16, 0.), vec3(0.87, 0.052, 0.38), 0xffebb1);
            m.kind = 0.;
            m.model = Mat4::IDENTITY;
        }
    }
    // Broken grass and meadow flowers along the shoulders.
    for j in 0..(w.route_len * 2.) as i32 {
        let (p, d) = w.along(j as f32 * 0.5);
        for side in [-1., 1.] {
            let q = p + right(d) * rng.range(6.05, 10.5) * side;
            if w.near(q).2 < 6. {
                continue;
            }
            let m = w.mesh(q);
            m.model = Mat4::IDENTITY;
            m.kind = 0.;
            for _ in 0..9 {
                let a = q + vec2(rng.range(-0.45, 0.45), rng.range(-0.45, 0.45));
                let base = xyz(a, island(a) - 0.06);
                let tip = base
                    + vec3(
                        rng.range(-0.11, 0.11),
                        rng.range(0.14, 0.48),
                        rng.range(-0.1, 0.1),
                    );
                let side = xyz(fwd(rng.f() * 6.28), 0.) * 0.044;
                m.tri(
                    base - side,
                    base + side,
                    tip,
                    rng.pick(&[0x737837, 0x8b8c45, 0x5b612d, 0x9f984d]),
                );
                if rng.f() < 0.05 {
                    m.tri(tip - side, tip + side, tip + Vec3::Y * 0.06, 0xf4df91);
                }
            }
        }
    }
    for _ in 0..9 {
        let p = vec2(rng.range(-420., -92.), rng.range(-1000., 184.));
        let m = w.mesh(p);
        m.place(xyz(p, -5.95), 0.);
        m.taper(Vec3::ZERO, vec3(8., 1.6, 2.2), 1.22, 0xece5d1);
        m.block(vec3(0., 6., 0.), vec3(0.14, 13., 0.14), 0x594d41);
        m.tri(
            vec3(0., 12., 0.),
            vec3(0., 1.3, 0.),
            vec3(4., 1.3, 0.),
            0xfff9e8,
        );
        m.tri(
            vec3(-0.3, 10., 0.),
            vec3(-0.3, 1.3, 0.),
            vec3(-4., 1.3, 0.),
            0xe85a38,
        );
        m.model = Mat4::IDENTITY;
    }
    crate::dressing::streets(&mut w);
    w
}
