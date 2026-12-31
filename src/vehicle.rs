//! Shared coupe-derived sculpting for the selectable road-car classes.
//! Every non-coupe body starts from the original coupe's smooth spline shell,
//! glazing, lamps and wheels, then gets a class-specific proportional and
//! roofline transformation. This keeps the same surface quality across the
//! garage instead of mixing one detailed body with simple box-built panels.
use crate::{garage::Vehicle, mesh::*, sim::Car as SimCar};
use glam::*;

struct Look {
    sx: f32,
    sy: f32,
    sz: f32,
    /// Extra roof height, and the scaled-z range over which it fades in/out.
    lift: f32,
    from: f32,
    full: f32,
    to: f32,
    tail: f32,
    /// Extra front roof lift (one-box minivan profile).
    nose_lift: f32,
    /// Pickup: scaled-z where the cab ends and the cargo bed begins.
    bed: Option<f32>,
    roadster: bool,
}

fn look(kind: Vehicle) -> Look {
    let mut l = Look {
        sx: 1.,
        sy: 1.,
        sz: 1.,
        lift: 0.,
        from: 0.,
        full: 0.,
        to: 0.,
        tail: 0.,
        nose_lift: 0.,
        bed: None,
        roadster: false,
    };
    match kind.base() {
        Vehicle::Sedan => {
            l.sx = 0.99;
            l.sy = 1.035;
            l.sz = 1.035;
            l.lift = 0.065;
            l.from = 0.30;
            l.full = 0.62;
            l.to = 1.62;
            l.tail = 2.34;
        }
        Vehicle::Hatchback => {
            l.sx = 0.95;
            l.sy = 1.02;
            l.sz = 0.885;
            l.lift = 0.165;
            l.from = 0.18;
            l.full = 0.42;
            l.to = 1.53;
            l.tail = 1.98;
        }
        Vehicle::Wagon => {
            l.sx = 1.02;
            l.sy = 1.065;
            l.sz = 1.00;
            l.lift = 0.135;
            l.from = 0.22;
            l.full = 0.48;
            l.to = 1.76;
            l.tail = 2.26;
        }
        Vehicle::Suv => {
            l.sx = 1.055;
            l.sy = 1.255;
            l.sz = 1.00;
            l.lift = 0.085;
            l.from = 0.22;
            l.full = 0.45;
            l.to = 1.62;
            l.tail = 2.28;
        }
        Vehicle::Minivan => {
            l.sx = 1.075;
            l.sy = 1.205;
            l.sz = 1.085;
            l.lift = 0.145;
            l.from = 0.13;
            l.full = 0.44;
            l.to = 1.76;
            l.tail = 2.46;
            l.nose_lift = 0.10;
        }
        Vehicle::Pickup => {
            l.sx = 1.06;
            l.sy = 1.225;
            l.sz = 1.10;
            l.lift = 0.10;
            l.from = 0.0;
            l.full = 0.24;
            l.to = 0.55;
            l.tail = 0.78;
            l.bed = Some(0.84);
        }
        Vehicle::Roadster => {
            l.sx = 0.955;
            l.sy = 0.90;
            l.sz = 0.93;
            l.roadster = true;
        }
        _ => {}
    }
    l
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn roof_lift(l: &Look, z: f32) -> f32 {
    let mut lift = l.lift * smooth(l.from, l.full, z) * (1. - smooth(l.to, l.tail, z));
    if l.nose_lift != 0. {
        lift += l.nose_lift * smooth(-1.02, -0.20, z) * (1. - smooth(0.35, 0.95, z));
    }
    lift
}

/// Map one coupe-local point into the selected class's body.
fn map_point(l: &Look, p: Vec3) -> Vec3 {
    let mut x = p.x * l.sx;
    let mut y = p.y * l.sy;
    let z = p.z * l.sz;
    if l.roadster {
        // Rake the windscreen lower, then fold the roof and rear glass down
        // into a speedster deck behind the cabin rather than leaving a
        // vertical glass wall.
        let upper = smooth(0.80, 1.00, p.y);
        y -= 0.19 * smooth(-0.92, -0.23, p.z) * upper;
        let t = smooth(-0.25, 0.34, p.z);
        if t > 0. && p.y > 0.80 {
            let lowered = 0.845 + (y - 0.845) * 0.055;
            y += (lowered - y) * t;
        }
        return vec3(x, y, z);
    }
    let roof = smooth(0.80, 1.00, p.y);
    y += roof_lift(l, z) * roof;
    if let Some(start) = l.bed {
        // Keep the front cab, then flatten everything behind it into an open
        // load bed with a low tailgate.
        let t = smooth(start, start + 0.13, z);
        let floor = 0.93;
        if t > 0. && y > floor {
            let packed = floor + (y - floor) * 0.20;
            y = y + (packed - y) * t;
        }
        // The coupe's rear diffuser and exhausts stay below the bed line.
    }
    x *= 1. + 0.015 * smooth(1.4, 2.3, z);
    vec3(x, y, z)
}

fn remap(m: &mut Mesh, start: usize, pose: Mat4, kind: Vehicle) {
    let l = look(kind);
    let local = pose.inverse();
    let map = |p: Vec3| map_point(&l, p);
    for v in &mut m.vs[start..] {
        let world = Vec3::from_array(v.pos);
        let p = local.transform_point3(world);
        let n = local.transform_vector3(Vec3::from_array(v.normal));
        let q = map(p);
        // Numerical Jacobian for the piecewise smooth proportional transform.
        let e = 1e-3;
        let j = Mat3::from_cols(
            (map(p + Vec3::X * e) - q) / e,
            (map(p + Vec3::Y * e) - q) / e,
            (map(p + Vec3::Z * e) - q) / e,
        );
        let det = j.determinant();
        let n = if det.abs() > 1e-8 {
            j.inverse().transpose() * n
        } else {
            n
        }
        .normalize_or(n);
        v.pos = pose.transform_point3(q).to_array();
        v.normal = pose.transform_vector3(n).to_array();

        // Re-material the parts that changed role after reshaping.
        if l.bed.is_some()
            && p.z * l.sz > 0.84
            && p.y > 0.80
            && v.kind != LIGHT
            && v.kind != LEATHER
            && v.kind != DARK
        {
            v.kind = DARK;
            v.color = col(0x20262d).to_array();
        }
        if l.roadster
            && p.z > -0.08
            && p.z < 1.16
            && p.y > 0.98
            && matches!(v.kind as i32, 0 | 5 | 6 | 7)
        {
            v.kind = DARK;
            v.color = col(0x1b2027).to_array();
        }
    }
}

fn add_details(m: &mut Mesh, pose: Mat4, kind: Vehicle, paint: u32) {
    let l = look(kind);
    m.model = pose;
    match kind.base() {
        Vehicle::Wagon | Vehicle::Suv | Vehicle::Minivan => {
            // Flush roof rails and two crossbars, in dark satin aluminium.
            m.kind = METAL;
            let y = |z: f32| 1.353 * l.sy + roof_lift(&l, z) - 0.018;
            let (z0, z1) = (-0.33 * l.sz, 1.58 * l.sz);
            for side in [-1., 1.] {
                let x = side * 0.56 * l.sx;
                m.beam(
                    vec3(x, y(z0), z0),
                    vec3(x * 0.96, y(z1), z1),
                    0.034,
                    0.025,
                    0x59636c,
                );
            }
            for z in [0.16 * l.sz, 1.18 * l.sz] {
                let x = 0.56 * l.sx;
                m.beam(
                    vec3(-x, y(z) + 0.012, z),
                    vec3(x, y(z) + 0.012, z),
                    0.026,
                    0.018,
                    0x424b53,
                );
            }
            if kind.base() == Vehicle::Suv {
                // Rugged lower sill cladding on the high-riding class.
                m.kind = DARK;
                for side in [-1., 1.] {
                    m.beam(
                        vec3(side * 0.985 * l.sx, 0.215, -1.05),
                        vec3(side * 1.015 * l.sx, 0.215, 1.95),
                        0.055,
                        0.075,
                        0x1d2329,
                    );
                }
            }
        }
        Vehicle::Pickup => {
            // Dark spray-in bed liner, painted side rails and a tailgate cap.
            m.kind = DARK;
            m.quad(
                vec3(-0.76, 1.008, 0.95),
                vec3(0.76, 1.008, 0.95),
                vec3(0.77, 1.008, 2.46),
                vec3(-0.77, 1.008, 2.46),
                0x20262d,
            );
            for side in [-1., 1.] {
                m.kind = PAINT;
                m.beam(
                    vec3(side * 0.86, 1.075, 0.90),
                    vec3(side * 0.87, 1.075, 2.48),
                    0.060,
                    0.050,
                    paint,
                );
                m.kind = DARK;
                m.beam(
                    vec3(side * 0.80, 1.040, 0.98),
                    vec3(side * 0.80, 1.040, 2.42),
                    0.022,
                    0.024,
                    0x181d22,
                );
            }
            m.kind = PAINT;
            m.beam(
                vec3(-0.87, 1.075, 2.49),
                vec3(0.87, 1.075, 2.49),
                0.055,
                0.050,
                paint,
            );
            m.kind = DARK;
            m.beam(
                vec3(-0.80, 1.040, 2.455),
                vec3(0.80, 1.040, 2.455),
                0.022,
                0.024,
                0x181d22,
            );
        }
        Vehicle::Roadster => {
            // Low double-bubble deck, two headrest fairings and roll hoops.
            m.kind = LIGHT;
            for side in [-1., 1.] {
                let x = side * 0.35;
                m.beam(
                    vec3(x, 0.83, 0.56),
                    vec3(x, 0.985, 0.52),
                    0.036,
                    0.036,
                    0x8d989f,
                );
                m.beam(
                    vec3(x - 0.11, 0.83, 0.57),
                    vec3(x - 0.065, 0.955, 0.53),
                    0.026,
                    0.026,
                    0x8d989f,
                );
                m.beam(
                    vec3(x + 0.11, 0.83, 0.57),
                    vec3(x + 0.065, 0.955, 0.53),
                    0.026,
                    0.026,
                    0x8d989f,
                );
                m.kind = LEATHER;
                m.taper(vec3(x, 0.835, 0.34), vec3(0.34, 0.17, 0.30), 0.72, 0x272d35);
                m.kind = PAINT;
                m.beam(
                    vec3(x, 0.862, 0.29),
                    vec3(x, 0.955, 0.34),
                    0.12,
                    0.13,
                    paint,
                );
                m.kind = LIGHT;
            }
            m.kind = DARK;
            m.beam(
                vec3(-0.43, 0.815, -0.10),
                vec3(0.43, 0.815, -0.10),
                0.035,
                0.03,
                0x171b20,
            );
        }
        _ => {}
    }
    m.model = Mat4::IDENTITY;
    m.kind = 0.;
}

pub fn hood(m: &mut Mesh, kind: Vehicle, paint: u32) {
    if kind.base() == Vehicle::Coupe {
        crate::coupe::hood(m, paint);
        return;
    }
    let pose = m.model;
    let start = m.vs.len();
    crate::coupe::hood(m, paint);
    remap(m, start, pose, kind.base());
    m.kind = PAINT;
}

pub fn draw(m: &mut Mesh, pose: Mat4, car: SimCar, kind: Vehicle, paint: u32, braking: bool) {
    if let Vehicle::Custom(i) = kind {
        if let Some(import) = crate::custom_car::cars().get(i) {
            crate::custom_car::draw(m, import, pose, paint);
        }
        return;
    }
    let kind = kind.base();
    if kind == Vehicle::Coupe {
        crate::coupe::draw(m, pose, car, paint, braking);
        return;
    }
    m.model = pose;
    let start = m.vs.len();
    crate::coupe::draw(m, pose, car, paint, braking);
    remap(m, start, pose, kind);
    add_details(m, pose, kind, paint);
    m.model = Mat4::IDENTITY;
    m.kind = 0.;
}

/// Reflection hierarchy uses the same silhouette and proportions.
pub fn draw_reflection(m: &mut Mesh, kind: Vehicle) {
    if let Vehicle::Custom(i) = kind {
        if let Some(import) = crate::custom_car::cars().get(i) {
            crate::custom_car::draw(m, import, Mat4::IDENTITY, 0xffffff);
        }
        return;
    }
    draw(m, Mat4::IDENTITY, SimCar::default(), kind, 0xffffff, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_body_builds_finite_distinct_geometry() {
        let mut boxes = Vec::new();
        for kind in Vehicle::ALL {
            let mut mesh = Mesh::default();
            draw(
                &mut mesh,
                Mat4::IDENTITY,
                SimCar::default(),
                kind,
                0x2277aa,
                false,
            );
            assert!(mesh.vs.len() > 1500 && mesh.vs.len() % 3 == 0);
            assert!(mesh.vs.iter().all(|v| {
                v.pos.iter().all(|x| x.is_finite()) && v.normal.iter().all(|x| x.is_finite())
            }));
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for v in &mesh.vs {
                let p = Vec3::from_array(v.pos);
                lo = lo.min(p);
                hi = hi.max(p);
            }
            boxes.push((lo, hi));
        }
        // Normal coupe roof, tall SUV roof and low roadster deck are distinct.
        assert!(boxes[4].1.y > boxes[0].1.y + 0.25);
        assert!(boxes[7].1.y < boxes[0].1.y - 0.04);
        assert!(boxes[2].1.z < boxes[0].1.z - 0.15);
        assert!(boxes[6].1.z > boxes[0].1.z + 0.12);
        // No class should inherit the coupe's low roof unchanged.
        for (i, b) in boxes.iter().enumerate() {
            if i != 0 {
                assert!(
                    (b.1.y - boxes[0].1.y).abs() > 0.03,
                    "class {i} roof unchanged"
                );
            }
        }
    }
}
