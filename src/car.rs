use crate::garage::Vehicle;
use crate::{mesh::*, render::View, sim::*, world::*};
use glam::*;
use std::f32::consts::*;
pub const COLORS: [u32; 6] = [0xdf2919, 0x168bdc, 0xffb02a, 0xe6ebec, 0x23ae93, 0x383950];
pub const CAMERAS: [&str; 8] = [
    "Chase",
    "Cockpit",
    "Hood",
    "Quarter",
    "Low chase",
    "High chase",
    "Front tracking",
    "Side tracking",
];
// Built-in bodies share the dashboard and seat hard points. Exterior roof
// height is not the driver's eye position; custom cars retain their own setup.
fn cockpit_eye(vehicle: Vehicle) -> Vec3 {
    let height = if matches!(vehicle, Vehicle::Custom(_)) {
        vehicle.eye_height()
    } else {
        1.19
    };
    vec3(-0.32, height, 0.36)
}
pub struct Frame {
    pub car: Car,
    pub pose: Mat4,
    pub mode: usize,
    pub paint: u32,
    pub braking: bool,
    pub vehicle: Vehicle,
    pub view: View,
    pub moving: Vec<(Mat4, Vec3, Vec3, Vec3)>,
}
impl Frame {
    pub fn vr_view(&self, eye: crate::vr::Eye) -> View {
        let seat = self.pose * Mat4::from_translation(cockpit_eye(self.vehicle));
        let camera = seat * Mat4::from_rotation_translation(eye.rotation, eye.offset);
        View {
            eye: camera.transform_point3(Vec3::ZERO),
            vp: eye.projection() * camera.inverse(),
            w: crate::vr::EYE_SIZE,
            h: crate::vr::EYE_SIZE,
            ..self.view
        }
    }
    pub fn vr_cabin(&self, m: &mut Mesh) {
        // The fixed cockpit camera never sees behind the driver. Give
        // head-tracked views a floor, headliner, seats, and rear trim.
        m.model = self.pose;
        m.kind = 0.;
        m.block(vec3(0., 0.08, 0.20), vec3(2., 0.14, 2.52), 0x15191e);
        m.block(vec3(0., 1.54, 0.18), vec3(1.69, 0.035, 1.31), 0x25282c);
        m.block(vec3(0., 0.80, 1.30), vec3(1.85, 0.17, 0.63), 0x24272c);
        for side in [-1., 1.] {
            m.kind = LEATHER;
            let x = side * 0.44;
            m.taper(vec3(x, 0.30, 0.43), vec3(0.56, 0.25, 0.67), 0.93, 0x252a32);
            m.taper(
                vec3(x, 0.432, 0.43),
                vec3(0.39, 0.018, 0.53),
                0.96,
                0x323a43,
            );
            m.model = self.pose
                * Mat4::from_translation(vec3(x, 0.72, 0.71))
                * Mat4::from_rotation_x(0.21);
            m.taper(Vec3::ZERO, vec3(0.54, 0.73, 0.18), 0.74, 0x252b33);
            m.taper(vec3(0., 0., -0.10), vec3(0.36, 0.57, 0.021), 0.81, 0x343b43);
            m.block(vec3(0., 0.40, 0.), vec3(0.29, 0.18, 0.17), 0x232831);
            m.kind = METAL;
            m.beam(
                vec3(-0.17, -0.31, -0.102),
                vec3(-0.13, 0.28, -0.102),
                0.003,
                0.003,
                0x9b8671,
            );
            m.beam(
                vec3(0.17, -0.31, -0.102),
                vec3(0.13, 0.28, -0.102),
                0.003,
                0.003,
                0x9b8671,
            );
            m.kind = LEATHER;
            m.model = self.pose;
            m.block(
                vec3(side * 0.99, 0.49, 0.93),
                vec3(0.12, 0.58, 0.85),
                0x22272f,
            );
            m.kind = 0.;
            m.beam(
                vec3(side, 0.75, 0.65),
                vec3(side * 0.81, 1.52, 0.47),
                0.075,
                0.055,
                0x262a31,
            );
            m.beam(
                vec3(side * 0.81, 1.52, 0.70),
                vec3(side, 0.83, 1.35),
                0.08,
                0.055,
                0x262a31,
            );
        }
        m.model = Mat4::IDENTITY;
        m.kind = 0.;
    }
    pub fn render(
        &self,
        w: &World,
        sim: &Sim,
        m: &mut Mesh,
        fx: &mut Mesh,
        route: &[Vec2],
        guidance: Option<&crate::maps::Guidance>,
        tracing: bool,
    ) {
        m.vs.clear();
        fx.vs.clear();
        m.model = Mat4::IDENTITY;
        fx.model = Mat4::IDENTITY;
        m.kind = SKID;
        // Rubber laid down by spinning rear tires, kept just above the road.
        for s in &sim.skids {
            if flat(s.a).distance_squared(self.car.pos) > 260. * 260. {
                continue;
            }
            let d = s.b - s.a;
            let len = d.length();
            if len < 1e-3 {
                continue;
            }
            let side = vec3(-d.z, 0., d.x) / len * 0.105;
            let wear = (sim.clock - s.born) / 55.;
            let tone = (0.13 + 0.05 * s.seed + 0.07 * wear).min(0.34);
            let c = ((tone * 255.).round() as u32) * 0x010101;
            let (a, b) = (s.a + Vec3::Y * 0.002, s.b + Vec3::Y * 0.002);
            m.quad(a - side, a + side, b + side, b - side, c);
        }
        m.kind = 0.;
        fx.kind = SMOKE;
        // Camera-facing tire smoke; opacity lives in the normal channel.
        let eye = self.view.eye;
        for p in &sim.smoke {
            let t = (p.age / p.life).clamp(0., 1.);
            let fade = (1. - t) * (1. - t);
            let density = if p.engine { 0.38 } else { 0.68 };
            let alpha = (t * 14.).min(1.) * fade * density * (1. - 0.25 * t);
            if alpha < 0.008 {
                continue;
            }
            let to_eye = (eye - p.pos).normalize_or(Vec3::Y);
            let side = Vec3::Y.cross(to_eye).normalize_or(Vec3::X);
            let up = to_eye.cross(side).normalize_or(Vec3::Y);
            let size = p.size * (0.72 + 2.15 * t.powf(0.72));
            let base = if p.engine { 0x666a70 } else { 0xc4c7cb };
            let gray = base + (((p.seed * 37.) as u32 % 22) * 0x010101);
            fx.puff(p.pos, side, up, size, gray, alpha, p.seed);
        }
        fx.kind = 0.;
        sim.particles.draw(m, fx, self.view.eye, self.car.pos);
        for &t in &sim.traffic {
            let d = t.pos.distance(self.car.pos);
            if d < 430. {
                let fade = ((d - 210.) / 220.).clamp(0., 1.);
                let fade = fade * fade * (3. - 2. * fade);
                crate::vehicle::draw_traffic(m, t.pose(w), t, fade);
            }
        }
        for p in &sim.peds {
            let mut visual = *p;
            visual.step(sim.ped_remainder());
            if let Some((base, _)) = visual.position(w)
                && base.distance_squared(self.car.pos) < 190. * 190.
            {
                crate::ped::draw(m, w, &visual);
            }
        }
        if sim.race {
            let (p, d) = w.along(w.route_len * sim.target as f32 / GATES as f32);
            m.place(w.surface(p), angle(d));
            m.kind = LIGHT;
            for s in [-1., 1.] {
                m.block(vec3(s * 5.6, 2.9, 0.), vec3(0.35, 6., 0.35), 0x22f2cb);
            }
            m.block(vec3(0., 5.82, 0.), vec3(11.55, 0.34, 0.32), 0x22f2cb);
        }
        match self.mode {
            0 | 3..=7 => {
                let start = m.vs.len();
                crate::vehicle::draw(
                    m,
                    self.pose,
                    self.car,
                    self.vehicle,
                    self.paint,
                    self.braking,
                );
                crate::coupe::deform(&mut m.vs[start..], self.pose, &self.car);
            }
            _ => interior(
                m,
                w,
                self.pose,
                self.car,
                self.paint,
                self.mode == 1,
                self.vehicle,
                route,
                guidance,
                tracing,
            ),
        }
    }
}
pub fn camera(
    w: &World,
    sim: &Sim,
    c: Car,
    mode: usize,
    paint: u32,
    braking: bool,
    night: f32,
    size: (u32, u32),
) -> Frame {
    let pose = c.pose(w);
    let point = |p: Vec3| pose.transform_point3(p);
    let center = point(Vec3::ZERO);
    let dir = pose.transform_vector3(-Vec3::Z);
    let v = c.speed.abs();
    let (eye, at, fov) = match mode {
        1 => {
            let eye = point(cockpit_eye(sim.vehicle));
            // Look straight over the steering-wheel centre, not diagonally
            // toward the passenger display. Keep pitch car-local on slopes.
            let up = pose.transform_vector3(Vec3::Y);
            (eye, eye + dir * 12. - up * 1.15, 78.)
        }
        2 => {
            let eye = point(vec3(0., sim.vehicle.eye_height() - 0.09, -0.68));
            (eye, eye + dir * 12. - Vec3::Y * 1.49, 68.)
        }
        3 => (
            point(vec3(-3.28, 1.44, 5.46)),
            point(vec3(0., 0.92, 0.04)),
            45.,
        ),
        4 => (point(vec3(0., 1.05, 6.7)), point(vec3(0., 0.80, -2.)), 58.),
        5 => (point(vec3(0., 5.4, 8.5)), point(vec3(0., 0.65, -1.8)), 52.),
        6 => (point(vec3(2.7, 1.65, -6.8)), point(vec3(0., 0.85, 0.)), 48.),
        7 => (
            point(vec3(-7.2, 1.75, 0.9)),
            point(vec3(0., 0.8, -0.2)),
            48.,
        ),
        _ => {
            let facing = xyz(fwd(sim.camera), 0.);
            let mut eye = center - facing * (6.55 + v * 0.017) + Vec3::Y * (2.21 + v * 0.01);
            eye.y += 0.68 * (w.ground(flat(eye)) - w.ground(c.pos));
            eye.y = eye.y.max(w.ground(flat(eye)) + 1.68);
            for &(p, r) in &w.solids {
                if r > 1. && p.distance(flat(eye)) < r + 0.85 {
                    eye = center + (eye - center) * 0.59 + Vec3::Y * 1.16;
                    break;
                }
            }
            (
                eye,
                center + facing * 3.5 + Vec3::Y * (0.898 + dir.y * 3.5),
                52. + (v * 0.104).min(6.),
            )
        }
    };
    let (sw, sh) = size;
    let aspect = sw as f32 / sh.max(1) as f32;
    let vp = Mat4::perspective_rh_gl(
        fov.to_radians(),
        aspect,
        if mode == 1 || mode == 2 { 0.12 } else { 0.35 },
        2800.,
    ) * Mat4::look_at_rh(eye, at, Vec3::Y);
    Frame {
        car: c,
        pose,
        mode,
        paint,
        braking,
        vehicle: sim.vehicle,
        moving: sim
            .traffic
            .iter()
            .enumerate()
            .filter(|(_, t)| t.pos.distance_squared(c.pos) < 84. * 84.)
            .take(8)
            .map(|(_, t)| {
                let (bounds, cabin) = crate::vehicle::traffic_proxy(t.body_style);
                (t.pose(w).inverse(), col(t.paint), bounds, cabin)
            })
            .collect(),
        view: View {
            vp,
            eye,
            center,
            dir,
            night,
            time: sim.clock,
            w: sw as i32,
            h: sh as i32,
        },
    }
}
#[allow(dead_code)] // Retained legacy mesh; traffic now uses stable class shells.
fn body(m: &mut Mesh, pose: Mat4, c: Car, paint: u32, brake: bool, detail: bool) {
    m.model = pose;
    m.kind = PAINT;
    // Cross sections along the length of the coupe, nose first.
    let mut prev = None::<[Vec3; 10]>;
    for (z, w, h, roof, top) in [
        (-2.28, 0.76, 0.52, 0.55, 0.62),
        (-2.06, 0.96, 0.68, 0.71, 0.73),
        (-1.38, 1.005, 0.82, 0.825, 0.77),
        (-0.92, 0.974, 0.834, 0.869, 0.80),
        (-0.22, 0.946, 0.858, 1.319, 0.655),
        (0.17, 0.94, 0.863, 1.366, 0.66),
        (0.73, 0.97, 0.87, 1.34, 0.655),
        (1.55, 1.045, 0.901, 0.983, 0.736),
        (2.02, 1.02, 0.89, 0.933, 0.82),
        (2.19, 0.94, 0.82, 0.884, 0.766),
    ] {
        let ring = [
            (-w * 0.87, 0.207),
            (-w, 0.41),
            (-w, h - 0.105),
            (-w * 0.93, h),
            (-top, roof),
            (top, roof),
            (w * 0.93, h),
            (w, h - 0.105),
            (w, 0.41),
            (w * 0.87, 0.207),
        ]
        .map(|(x, y)| vec3(x, y, z));
        if let Some(old) = prev {
            for j in 0..9 {
                let glass = if j == 4 {
                    z == -0.22 || z == 1.55
                } else {
                    (j == 3 || j == 5) && (-0.22..=1.55).contains(&z)
                };
                m.kind = if glass { GLASS } else { PAINT };
                m.quad(
                    old[j],
                    old[j + 1],
                    ring[j + 1],
                    ring[j],
                    if glass { 0x1c3049 } else { paint },
                );
            }
        }
        prev = Some(ring);
    }
    m.kind = 0.;
    m.block(vec3(0., 0.463, 2.114), vec3(1.84, 0.54, 0.158), 0x161b21);
    m.block(vec3(0., 0.44, -2.206), vec3(1.55, 0.38, 0.154), 0x1a1c21);
    m.kind = PAINT;
    m.block(vec3(0., 0.811, 2.128), vec3(1.835, 0.143, 0.139), paint);
    m.block(vec3(0., 0.427, 2.148), vec3(1.881, 0.17, 0.123), paint);
    m.kind = 0.;
    m.block(vec3(0., 0.21, 2.101), vec3(1.854, 0.122, 0.288), 0x13171d);
    m.block(vec3(0., 0.923, 2.028), vec3(1.85, 0.047, 0.21), 0x191d24);
    m.kind = LIGHT;
    m.block(
        vec3(0., 0.617, 2.197),
        vec3(1.74, 0.031, 0.03),
        if brake { 0xff4b27 } else { 0xa0110a },
    );
    for s in [-1., 1.] {
        m.kind = LIGHT;
        m.block(
            vec3(s * 0.641, 0.652, 2.211),
            vec3(0.488, 0.07, 0.045),
            if brake { 0xff5130 } else { 0xe91212 },
        );
        m.block(
            vec3(s * 0.854, 0.608, 2.21),
            vec3(0.062, 0.132, 0.046),
            0xfe2e0c,
        );
        m.block(
            vec3(s * 0.575, 0.573, -2.239),
            vec3(0.383, 0.085, 0.096),
            0xfff5df,
        );
        m.kind = 0.;
        m.block(
            vec3(s * 0.956, 0.212, 0.),
            vec3(0.08, 0.133, 2.31),
            0x14191d,
        );
        m.block(
            vec3(s * 1.004, 0.938, -0.553),
            vec3(0.276, 0.115, 0.211),
            paint,
        );
        m.block(
            vec3(s * 1.025, 0.942, -0.437),
            vec3(0.184, 0.083, 0.026),
            0x243443,
        );
        if detail {
            m.beam(
                vec3(s * 0.704, 1.338, 0.58),
                vec3(s * 0.976, 0.88, 1.568),
                0.117,
                0.108,
                paint,
            );
            m.beam(
                vec3(s * 0.673, 1.31, -0.22),
                vec3(s * 0.902, 0.821, -0.918),
                0.085,
                0.081,
                paint,
            );
            m.beam(
                vec3(s * 0.846, 0.89, 0.42),
                vec3(s * 0.673, 1.349, 0.47),
                0.064,
                0.079,
                0x191a1f,
            );
            m.block(
                vec3(s * 0.642, 0.248, 2.254),
                vec3(0.293, 0.119, 0.132),
                0x9ca6ac,
            );
            m.block(
                vec3(s * 0.642, 0.245, 2.325),
                vec3(0.243, 0.092, 0.032),
                0x0a0c0e,
            );
        }
        for z in [-1.422, 1.405] {
            let p = vec3(s * 0.924, 0.353, z);
            m.model = pose
                * Mat4::from_translation(p)
                * Mat4::from_rotation_y(if z < 0. { -c.turn * 0.57 } else { 0. });
            m.disc(Vec3::ZERO, 0.354, 0.246, 0x12131a);
            if detail {
                m.disc(Vec3::X * s * 0.128, 0.262, 0.019, 0x626a73);
                m.disc(Vec3::X * s * 0.141, 0.224, 0.013, 0x1c202a);
                m.model *= Mat4::from_rotation_x(-c.spin);
                for _ in 0..5 {
                    m.block(vec3(s * 0.155, 0., 0.), vec3(0.023, 0.49, 0.032), 0xa7abb1);
                    m.model *= Mat4::from_rotation_x(PI / 5.);
                }
            }
        }
        m.model = pose;
    }
    m.block(vec3(0., 0.447, 2.225), vec3(0.498, 0.145, 0.044), 0xf6f1ce);
    for j in 0..7 {
        m.block(
            vec3(j as f32 * 0.054 - 0.16, 0.447, 2.25),
            vec3(0.032, 0.079, 0.012),
            0x151829,
        );
    }
    m.block(vec3(0., 0.72, 2.213), vec3(0.119, 0.052, 0.029), 0xbec9cf);
    m.model = Mat4::IDENTITY;
}
const DIGITS: [u8; 10] = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111];
/// Seven-segment glyph drawn as raised geometry on a display face in the
/// vehicle-local frame.
#[allow(clippy::too_many_arguments)]
fn seg7(
    m: &mut Mesh,
    pattern: u8,
    origin: Vec3,
    half_w: f32,
    half_h: f32,
    thickness: f32,
    on: u32,
    off: u32,
) {
    for (j, (x, y)) in [
        (0., 1.),
        (1., 0.5),
        (1., -0.5),
        (0., -1.),
        (-1., -0.5),
        (-1., 0.5),
        (0., 0.),
    ]
    .into_iter()
    .enumerate()
    {
        let size = if x == 0. {
            vec3(half_w, thickness, 0.001)
        } else {
            vec3(thickness, half_h * 0.92, 0.001)
        };
        m.block(
            origin + vec3(x * half_w, y * half_h, 0.),
            size,
            if pattern & (1 << j) != 0 { on } else { off },
        );
    }
}
/// Flat rectangle on the plane z under the current mesh model.
#[allow(clippy::too_many_arguments)]
fn flat_rect(m: &mut Mesh, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, color: u32) {
    m.quad(
        vec3(x0, y0, z),
        vec3(x1, y0, z),
        vec3(x1, y1, z),
        vec3(x0, y1, z),
        color,
    );
}
/// Flat line with a consistent in-plane thickness on the plane z.
fn flat_line(m: &mut Mesh, a: Vec2, b: Vec2, z: f32, t: f32, color: u32) {
    let d = b - a;
    let len = d.length();
    if len < 1e-5 {
        return;
    }
    let n = vec2(-d.y, d.x) / len * (t * 0.5);
    m.quad(
        vec3(a.x - n.x, a.y - n.y, z),
        vec3(b.x - n.x, b.y - n.y, z),
        vec3(b.x + n.x, b.y + n.y, z),
        vec3(a.x + n.x, a.y + n.y, z),
        color,
    );
}
fn flat_frame(m: &mut Mesh, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, t: f32, color: u32) {
    flat_line(m, vec2(x0, y0), vec2(x1, y0), z, t, color);
    flat_line(m, vec2(x1, y0), vec2(x1, y1), z, t, color);
    flat_line(m, vec2(x1, y1), vec2(x0, y1), z, t, color);
    flat_line(m, vec2(x0, y1), vec2(x0, y0), z, t, color);
}
/// Liang-Barsky clip of a 2D segment against an axis-aligned rectangle.
fn clip_segment(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> Option<(Vec2, Vec2)> {
    let d = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (p, q) in [
        (-d.x, a.x - lo.x),
        (d.x, hi.x - a.x),
        (-d.y, a.y - lo.y),
        (d.y, hi.y - a.y),
    ] {
        if p.abs() < 1e-9 {
            if q < 0. {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0. {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    Some((a + d * t0, a + d * t1))
}

fn dashboard(m: &mut Mesh) {
    // Wraparound soft-touch dash pad: crests under the windshield, crowns
    // gently over the driver display and rolls over into the leading lip.
    let pad = |x: f32, t: f32| -> Vec3 {
        let z = -0.985 + t * 0.60;
        let shoulder = (x.abs() / 1.07).clamp(0., 1.).powi(4);
        let crown = 1. - 0.085 * (x / 0.62).powi(2);
        let crest = (t.clamp(0., 1.) * PI * 0.5).sin();
        let lip = ((t - 0.82) / 0.18).clamp(0., 1.);
        let y = 0.842 + 0.088 * crest * crown - 0.070 * shoulder - 0.030 * lip * lip;
        vec3(x, y, z)
    };
    let nx = 40usize;
    let nt = 9usize;
    m.kind = LEATHER;
    for ix in 0..nx {
        let x0 = -1.07 + ix as f32 * 2.14 / nx as f32;
        let x1 = -1.07 + (ix + 1) as f32 * 2.14 / nx as f32;
        for iz in 0..nt {
            let t0 = iz as f32 / nt as f32;
            let t1 = (iz + 1) as f32 / nt as f32;
            let tone = match iz {
                0..=1 => 0x171c22,
                i if i >= nt - 2 => 0x1e242c,
                _ => 0x1a2028,
            };
            m.quad(pad(x0, t0), pad(x1, t0), pad(x1, t1), pad(x0, t1), tone);
        }
    }
    // Front fascia sweeps from the pad lip down into the footwell.
    for ix in 0..nx {
        let x0 = -1.07 + ix as f32 * 2.14 / nx as f32;
        let x1 = -1.07 + (ix + 1) as f32 * 2.14 / nx as f32;
        let (a, b) = (pad(x0, 1.), pad(x1, 1.));
        let (c, d) = (vec3(x1, 0.60, -0.355), vec3(x0, 0.60, -0.355));
        m.quad(a, b, c, d, 0x20262e);
    }
    // Twin stitch rows along the front edge of the soft-touch pad.
    m.kind = DARK;
    for i in 0..76 {
        let x = -1.035 + i as f32 * 2.07 / 75.;
        let p = pad(x, 0.955);
        m.beam(p, p + vec3(0.009, 0.0006, 0.0), 0.0008, 0.0016, 0x8f7f6a);
        let q = pad(x, 0.905);
        m.beam(q, q + vec3(0.009, 0.0006, 0.0), 0.0008, 0.0016, 0x6f6354);
    }
    // Recessed full-width vent slit with slats and satin metal vanes.
    m.kind = DARK;
    m.block(vec3(0., 0.884, -0.357), vec3(1.92, 0.012, 0.010), 0x05080b);
    for dy in [-0.0025f32, 0.0025] {
        m.block(
            vec3(0., 0.884 + dy, -0.350),
            vec3(1.88, 0.0016, 0.006),
            0x2b333b,
        );
    }
    m.kind = METAL;
    for x in [-0.62f32, 0.0, 0.62] {
        m.block(vec3(x, 0.884, -0.346), vec3(0.045, 0.006, 0.006), 0x7d858a);
    }
    // Open-pore wood trim band with metal inlays and an ambient light line.
    m.kind = LEATHER;
    m.beam(
        vec3(-1.045, 0.842, -0.359),
        vec3(1.045, 0.842, -0.359),
        0.014,
        0.040,
        0x6b472e,
    );
    m.kind = METAL;
    for y in [0.8235f32, 0.8605] {
        m.beam(
            vec3(-1.045, y, -0.3545),
            vec3(1.045, y, -0.3545),
            0.006,
            0.0022,
            0x8b9296,
        );
    }
    m.kind = LIGHT;
    m.beam(
        vec3(-1.04, 0.869, -0.363),
        vec3(1.04, 0.869, -0.363),
        0.004,
        0.0035,
        0x4a9fbd,
    );
    // Glovebox lid seam, latch and dashboard convenience hooks.
    m.kind = DARK;
    for y in [0.615, 0.818] {
        m.beam(
            vec3(0.44, y, -0.349),
            vec3(1.015, y, -0.349),
            0.0018,
            0.0018,
            0x0c1015,
        );
    }
    for x in [0.44, 1.015] {
        m.beam(
            vec3(x, 0.616, -0.349),
            vec3(x, 0.817, -0.349),
            0.0018,
            0.0018,
            0x0c1015,
        );
    }
    m.kind = METAL;
    m.block(
        vec3(0.73, 0.789, -0.346),
        vec3(0.060, 0.011, 0.008),
        0x8a9297,
    );
    // Slim centre stack rising from the tunnel toward the floating display.
    m.kind = LEATHER;
    m.beam(
        vec3(0.04, 0.612, -0.305),
        vec3(0.04, 0.782, -0.333),
        0.30,
        0.030,
        0x1c222a,
    );
    m.kind = DARK;
    m.beam(
        vec3(0.04, 0.612, -0.290),
        vec3(0.04, 0.782, -0.318),
        0.27,
        0.006,
        0x0b1015,
    );
}

#[allow(clippy::too_many_arguments)]
/// Physical controls and layered trim, separate from the emissive displays.
fn tiny_label(m: &mut Mesh, origin: Vec3, text: &str, size: f32, color: u32) {
    for (i, c) in text.chars().enumerate() {
        let rows: [u8; 5] = match c {
            'A' => [2, 5, 7, 5, 5],
            'C' => [7, 4, 4, 4, 7],
            'D' => [6, 5, 5, 5, 6],
            'E' => [7, 4, 6, 4, 7],
            'H' => [5, 5, 7, 5, 5],
            'I' => [7, 2, 2, 2, 7],
            'K' => [5, 5, 6, 5, 5],
            'L' => [4, 4, 4, 4, 7],
            'M' => [5, 7, 7, 5, 5],
            'O' => [7, 5, 5, 5, 7],
            'P' => [6, 5, 6, 4, 4],
            'R' => [6, 5, 6, 5, 5],
            'T' => [7, 2, 2, 2, 2],
            'V' => [5, 5, 5, 5, 2],
            'W' => [5, 5, 7, 7, 5],
            _ => [0; 5],
        };
        for (row, bits) in rows.into_iter().enumerate() {
            for col in 0..3 {
                if bits & (1 << (2 - col)) == 0 {
                    continue;
                }
                let x = origin.x + (i * 4 + col) as f32 * size;
                let y = origin.y - row as f32 * size;
                flat_rect(m, x, y, x + size * 0.8, y + size * 0.8, origin.z, color);
            }
        }
    }
}
fn cabin_details(m: &mut Mesh, pose: Mat4, vehicle: Vehicle) {
    m.model = pose;
    let trim = match vehicle.base() {
        Vehicle::Suv | Vehicle::Pickup => 0x756454,
        Vehicle::Minivan | Vehicle::Wagon => 0x65574b,
        _ => 0x39434c,
    };
    // Satin trim blade and a fine stitched seam across the passenger dash.
    m.kind = METAL;
    m.block(vec3(0.59, 0.837, -0.37), vec3(0.57, 0.032, 0.016), trim);
    m.kind = LEATHER;
    for i in 0..45 {
        let x = -0.91 + i as f32 * 0.041;
        m.beam(
            vec3(x, 0.881, -0.405),
            vec3(x + 0.018, 0.881, -0.405),
            0.0014,
            0.0014,
            0xafa08c,
        );
    }
    // Outboard vents: recessed housings, metal surrounds, individual louvers.
    for x in [-0.80, 0.80] {
        m.kind = METAL;
        m.block(vec3(x, 0.90, -0.32), vec3(0.20, 0.09, 0.025), 0x77818a);
        m.kind = DARK;
        m.block(vec3(x, 0.90, -0.302), vec3(0.184, 0.074, 0.014), 0x080d13);
        for j in 0..4 {
            m.kind = METAL;
            m.block(
                vec3(x, 0.875 + j as f32 * 0.016, -0.291),
                vec3(0.17, 0.003, 0.006),
                0x454f59,
            );
        }
        m.block(vec3(x, 0.90, -0.282), vec3(0.018, 0.026, 0.008), 0x959da4);
    }
    // Dedicated climate panel beneath the screen, with temperature readouts,
    // two knurled rotary controls and a row of tactile switches.
    m.kind = DARK;
    m.block(
        vec3(0.04, 0.683, -0.265),
        vec3(0.47, 0.096, 0.032),
        0x10161e,
    );
    for x in [-0.14, 0.22] {
        m.model = pose
            * Mat4::from_translation(vec3(x, 0.686, -0.235))
            * Mat4::from_rotation_z(FRAC_PI_2);
        m.kind = METAL;
        m.disc(Vec3::ZERO, 0.028, 0.022, 0x8b959e);
        m.kind = DARK;
        m.disc(Vec3::X * 0.013, 0.022, 0.008, 0x1d252e);
        m.model = pose;
        m.kind = LIGHT;
        m.block(vec3(x, 0.706, -0.217), vec3(0.002, 0.009, 0.002), 0x65dbe5);
    }
    m.kind = LIGHT;
    for (i, digit) in [2usize, 1, 2, 1].iter().enumerate() {
        seg7(
            m,
            DIGITS[*digit],
            vec3(-0.075 + i as f32 * 0.052, 0.691, -0.245),
            0.005,
            0.011,
            0.0016,
            0xbcebf2,
            0x14232d,
        );
    }
    for i in 0..5 {
        let x = -0.06 + i as f32 * 0.05;
        m.kind = METAL;
        m.block(vec3(x, 0.651, -0.239), vec3(0.036, 0.012, 0.012), 0x55616c);
    }
    // Passenger glovebox seam, latch, and perforated door speaker grilles.
    m.kind = DARK;
    m.beam(
        vec3(0.37, 0.66, -0.34),
        vec3(0.89, 0.66, -0.34),
        0.002,
        0.003,
        0x080c12,
    );
    m.kind = METAL;
    m.block(
        vec3(0.63, 0.645, -0.326),
        vec3(0.074, 0.011, 0.01),
        0x879098,
    );
    for side in [-1., 1.] {
        m.kind = DARK;
        m.block(
            vec3(side * 0.97, 0.39, 0.08),
            vec3(0.023, 0.18, 0.27),
            0x0c1118,
        );
        for row in 0..8 {
            for col in 0..12 {
                m.kind = METAL;
                m.block(
                    vec3(
                        side * 0.953,
                        0.32 + row as f32 * 0.019,
                        -0.025 + col as f32 * 0.019,
                    ),
                    vec3(0.002, 0.003, 0.006),
                    0x414b56,
                );
            }
        }
    }
    m.model = pose;
    m.kind = 0.;
}

fn interior(
    m: &mut Mesh,
    w: &World,
    pose: Mat4,
    c: Car,
    color: u32,
    cockpit: bool,
    vehicle: Vehicle,
    route: &[Vec2],
    guidance: Option<&crate::maps::Guidance>,
    tracing: bool,
) {
    m.model = pose;
    m.kind = PAINT;
    let start = m.vs.len();
    if vehicle.base() == Vehicle::Coupe {
        crate::coupe::hood(m, color);
    } else {
        crate::vehicle::hood(m, vehicle.base(), color);
    }
    crate::coupe::deform(&mut m.vs[start..], pose, &c);
    if !cockpit {
        return;
    }
    let cabin_start = m.vs.len();
    dashboard(m);
    cabin_details(m, pose, vehicle);

    // ---- header, pillars, sun visors and mirror ----
    m.kind = LEATHER;
    for s in [-1., 1.] {
        m.beam(
            vec3(1.035 * s, 0.734, -0.70),
            vec3(0.845 * s, 1.55, -0.08),
            0.042,
            0.036,
            0x171c23,
        );
        m.beam(
            vec3(0.40 * s, 1.535, -0.38),
            vec3(0.83 * s, 1.52, -0.34),
            0.055,
            0.022,
            0x20252c,
        );
    }
    m.kind = DARK;
    m.block(vec3(0., 1.575, -0.56), vec3(1.62, 0.026, 0.075), 0x1b2027);
    m.block(vec3(0., 1.47, -0.53), vec3(0.022, 0.14, 0.018), 0x12161c);
    m.model = pose * Mat4::from_translation(vec3(0., 1.395, -0.525)) * Mat4::from_rotation_x(-0.14);
    m.kind = DARK;
    m.block(Vec3::ZERO, vec3(0.265, 0.082, 0.022), 0x0c1015);
    m.kind = GLASS;
    m.quad(
        vec3(-0.119, -0.031, 0.0125),
        vec3(0.119, -0.031, 0.0125),
        vec3(0.119, 0.031, 0.0125),
        vec3(-0.119, 0.031, 0.0125),
        0x11161c,
    );
    m.model = pose;

    // ---- frameless digital driver display ----
    let (cx, cy, cz) = (-0.30f32, 0.945f32, -0.330f32);
    m.kind = METAL;
    m.block(
        vec3(cx, cy, cz - 0.014),
        vec3(0.482, 0.138, 0.006),
        0x525e68,
    );
    m.kind = DARK;
    m.block(vec3(cx, cy, cz), vec3(0.522, 0.158, 0.020), 0x05090e);
    m.block(
        vec3(cx, cy, cz + 0.0115),
        vec3(0.496, 0.137, 0.003),
        0x07131b,
    );
    let face = cz + 0.0138;
    m.kind = LIGHT;
    let gear = if c.rev {
        0x52u8
    } else if c.neutral {
        0x54
    } else {
        0x5e
    };
    seg7(
        m,
        gear,
        vec3(cx - 0.170, cy + 0.019, face),
        0.012,
        0.027,
        0.0042,
        0xffffff,
        0x1a3443,
    );
    for k in 0..4 {
        let on = k == 3 && !c.rev && !c.neutral || k == 0 && c.rev;
        m.block(
            vec3(cx - 0.170 + (k as f32 - 1.5) * 0.0062, cy - 0.013, face),
            vec3(0.0032, 0.0018, 0.001),
            if on { 0x63e6ff } else { 0x23343f },
        );
    }
    let speed = (c.speed.abs() * 3.6).round() as usize;
    let digits = if speed >= 1000 {
        4
    } else if speed >= 100 {
        3
    } else if speed >= 10 {
        2
    } else {
        1
    };
    for i in 0..digits {
        let d = (speed / [1, 10, 100, 1000][i]) % 10;
        let x = cx + 0.040 - i as f32 * if digits == 4 { 0.037 } else { 0.046 };
        seg7(
            m,
            DIGITS[d],
            vec3(x, cy + 0.004, face),
            0.014,
            0.031,
            0.0046,
            0xffffff,
            0x1a3443,
        );
    }
    tiny_label(
        m,
        vec3(cx + 0.122, cy + 0.050, face),
        "KMH",
        0.0018,
        0x78cfff,
    );
    // Range bar (top) and live power meter (bottom).
    let (bx0, bx1) = (cx + 0.062, cx + 0.150);
    let by = cy + 0.032;
    m.block(
        vec3((bx0 + bx1) * 0.5, by, face),
        vec3(bx1 - bx0, 0.011, 0.001),
        0x15212b,
    );
    let charge = 0.78f32;
    m.block(
        vec3(bx0 + (bx1 - bx0) * charge * 0.5, by, face),
        vec3((bx1 - bx0) * charge, 0.008, 0.001),
        0x55dba6,
    );
    m.block(
        vec3(bx1 + 0.003, by, face),
        vec3(0.004, 0.006, 0.001),
        0x55dba6,
    );
    let py = cy - 0.002;
    m.block(
        vec3((bx0 + bx1) * 0.5, py, face),
        vec3(bx1 - bx0, 0.007, 0.001),
        0x13202a,
    );
    let load = (c.rpm() / 7000.).clamp(0.05, 1.);
    let mid = (bx0 + bx1) * 0.5;
    let half = (bx1 - bx0) * 0.5 - 0.004;
    m.block(
        vec3(mid + half * load * 0.5, py, face),
        vec3(half * load, 0.0046, 0.001),
        0x46bdf2,
    );
    m.block(vec3(mid, py, face), vec3(0.0014, 0.008, 0.001), 0x89a3b4);
    for s in [-1f32, 1.] {
        let tx = cx + s * 0.185;
        let ty = cy + 0.040;
        let tone = 0x1f4037;
        flat_line(
            m,
            vec2(tx - s * 0.009, ty),
            vec2(tx + s * 0.006, ty + 0.007),
            face,
            0.0024,
            tone,
        );
        flat_line(
            m,
            vec2(tx - s * 0.009, ty),
            vec2(tx + s * 0.006, ty - 0.007),
            face,
            0.0024,
            tone,
        );
    }

    // ---- floating centre touchscreen ----
    let (sx, sy, sz) = (0.04f32, 0.94f32, -0.300f32);
    let (sw, sh) = (0.60f32, 0.375f32);
    let screen_pose =
        pose * Mat4::from_translation(vec3(sx, sy, sz)) * Mat4::from_rotation_x(-0.12);
    m.model = pose;
    // Pedestal reaching back to the centre stack.
    m.kind = DARK;
    m.block(
        vec3(sx, sy - 0.176, sz - 0.050),
        vec3(0.15, 0.11, 0.026),
        0x11161c,
    );
    m.block(
        vec3(sx, sy - 0.214, sz - 0.040),
        vec3(0.22, 0.014, 0.085),
        0x181e25,
    );
    m.model = screen_pose;
    // Satin metal back shell, slim gloss-black bezel and the emissive pane.
    m.kind = METAL;
    m.block(
        vec3(0., 0., -0.010),
        vec3(sw + 0.006, sh + 0.006, 0.010),
        0x2b343d,
    );
    m.kind = DARK;
    m.block(
        vec3(0., 0., 0.),
        vec3(sw + 0.024, sh + 0.024, 0.012),
        0x070a0e,
    );
    m.kind = SCREEN;
    let sf = ((c.speed.abs() / TOP_SPEED).clamp(0., 1.) * 255.) as u32;
    let rpm = ((c.rpm() / 7600.).clamp(0., 1.) * 255.) as u32;
    let load = (c.engine_load().clamp(0., 1.) * 255.) as u32;
    const ZFACE: f32 = 0.0065;
    m.quad(
        vec3(-sw * 0.5, -sh * 0.5, ZFACE),
        vec3(sw * 0.5, -sh * 0.5, ZFACE),
        vec3(sw * 0.5, sh * 0.5, ZFACE),
        vec3(-sw * 0.5, sh * 0.5, ZFACE),
        (sf << 16) | (rpm << 8) | load,
    );
    m.map_quad(0., 1., 0., 1.);

    // Screen UI is real geometry so it stays crisp in the desktop cockpit
    // and in the headset. Everything below lives on the display plane.
    m.kind = LIGHT;
    if !tracing {
        tiny_label(
            m,
            vec3(-0.274, 0.147, 0.010),
            "VEHICLE DATA",
            0.004,
            0x78dce8,
        );
        tiny_label(m, vec3(-0.104, 0.004, 0.010), "KMH", 0.003, 0xa0b6c4);
        tiny_label(m, vec3(-0.274, -0.063, 0.010), "POWER", 0.003, 0x85cdb2);
        tiny_label(m, vec3(-0.274, -0.103, 0.010), "RPM", 0.003, 0x8cc4e2);
        for i in 0..digits {
            let digit = (speed / [1, 10, 100, 1000][i]) % 10;
            seg7(
                m,
                DIGITS[digit],
                vec3(-0.115 - i as f32 * 0.033, 0.053, 0.010),
                0.009,
                0.020,
                0.003,
                0xe4f3fa,
                0x142a36,
            );
        }
    }
    let (px0, px1) = (0.040f32, 0.290f32);
    let (py0, py1) = (-0.152f32, 0.152f32);
    flat_rect(m, px0, py0, px1, py1, 0.0070, 0x0a141d);
    for i in 0..=6 {
        let x = px0 + (px1 - px0) * i as f32 / 6.;
        flat_line(
            m,
            vec2(x, py0 + 0.004),
            vec2(x, py1 - 0.004),
            0.0074,
            0.0005,
            0x13222d,
        );
        let y = py0 + (py1 - py0) * i as f32 / 6.;
        flat_line(
            m,
            vec2(px0 + 0.004, y),
            vec2(px1 - 0.004, y),
            0.0074,
            0.0005,
            0x13222d,
        );
    }
    flat_frame(m, px0, py0, px1, py1, 0.0076, 0.0011, 0x1e3d4f);
    // Heading-up local map centred just ahead of the car.
    let map_center = vec2((px0 + px1) * 0.5, -0.006);
    let scale = 0.00078f32;
    let heading = fwd(c.yaw);
    let rightv = right(heading);
    let project = |p: Vec2| -> Vec2 {
        let rel = p - c.pos;
        map_center + vec2(rel.dot(rightv), rel.dot(heading)) * scale
    };
    let map_lo = vec2(px0 + 0.004, py0 + 0.004);
    let map_hi = vec2(px1 - 0.004, py1 - 0.004);
    let mut count = 0;
    for road in &w.seg {
        if count >= 520 {
            break;
        }
        if road.closest(c.pos).distance_squared(c.pos) > 195. * 195. {
            continue;
        }
        let (a, b) = (project(road.a), project(road.b));
        let Some((a, b)) = clip_segment(a, b, map_lo, map_hi) else {
            continue;
        };
        let (t, color) = if road.width > 8. {
            (0.0020, 0x4f7489)
        } else if road.width > 5. {
            (0.0015, 0x36576b)
        } else {
            (0.0010, 0x253f50)
        };
        flat_line(m, a, b, 0.0080, t, color);
        count += 1;
    }
    // Active route casing and core, clipped to the map viewport.
    for pair in route.windows(2) {
        let (a, b) = (project(pair[0]), project(pair[1]));
        if let Some((a, b)) = clip_segment(a, b, map_lo, map_hi) {
            flat_line(m, a, b, 0.0084, 0.0062, 0x0b3033);
            flat_line(m, a, b, 0.0088, 0.0034, 0x3df0c4);
        }
    }
    if let Some(dest) = route.last() {
        let p = project(*dest);
        if p.x > map_lo.x + 0.008
            && p.x < map_hi.x - 0.008
            && p.y > map_lo.y + 0.008
            && p.y < map_hi.y - 0.008
        {
            let d = 0.0105;
            m.quad(
                vec3(p.x, p.y + d, 0.0090),
                vec3(p.x + d, p.y, 0.0090),
                vec3(p.x, p.y - d, 0.0090),
                vec3(p.x - d, p.y, 0.0090),
                0x1a2a30,
            );
            let d = 0.0072;
            m.quad(
                vec3(p.x, p.y + d, 0.0094),
                vec3(p.x + d, p.y, 0.0094),
                vec3(p.x, p.y - d, 0.0094),
                vec3(p.x - d, p.y, 0.0094),
                0xffbe55,
            );
        }
    }
    // Car marker: dark halo and a cyan navigation chevron at map centre.
    let (mx, my) = (map_center.x, map_center.y);
    m.tri(
        vec3(mx, my + 0.022, 0.0090),
        vec3(mx - 0.014, my - 0.014, 0.0090),
        vec3(mx + 0.014, my - 0.014, 0.0090),
        0x061119,
    );
    m.tri(
        vec3(mx, my + 0.016, 0.0094),
        vec3(mx - 0.010, my - 0.010, 0.0094),
        vec3(mx, my - 0.003, 0.0094),
        0x6ff2ff,
    );
    m.tri(
        vec3(mx, my + 0.016, 0.0094),
        vec3(mx, my - 0.003, 0.0094),
        vec3(mx + 0.010, my - 0.010, 0.0094),
        0x6ff2ff,
    );
    if let Some(g) = guidance {
        // Maneuver card in the top-left corner of the map.
        let (kx0, ky0, kx1, ky1) = (px0 + 0.007, py1 - 0.068, px0 + 0.068, py1 - 0.007);
        flat_rect(m, kx0, ky0, kx1, ky1, 0.0096, 0x0d2733);
        flat_frame(m, kx0, ky0, kx1, ky1, 0.0098, 0.0012, 0x2a6a82);
        let cc = vec2((kx0 + kx1) * 0.5, (ky0 + ky1) * 0.5);
        let color = if g.off_route { 0xffb653 } else { 0x58efbf };
        let z = 0.0102;
        match g.direction {
            crate::maps::Turn::Left | crate::maps::Turn::Right => {
                let s = if g.direction == crate::maps::Turn::Left {
                    -1.
                } else {
                    1.
                };
                let stem = cc + vec2(-s * 0.011, -0.020);
                let elbow = cc + vec2(-s * 0.011, 0.008);
                let tip = cc + vec2(s * 0.014, 0.008);
                flat_line(m, stem, elbow, z, 0.0046, color);
                flat_line(m, elbow, tip, z, 0.0046, color);
                flat_line(m, tip, tip + vec2(-s * 0.012, 0.013), z, 0.0046, color);
                flat_line(m, tip, tip + vec2(-s * 0.012, -0.013), z, 0.0046, color);
            }
            crate::maps::Turn::Arrive => {
                flat_line(
                    m,
                    cc + vec2(0., -0.020),
                    cc + vec2(0., 0.004),
                    z,
                    0.0046,
                    color,
                );
                flat_line(
                    m,
                    cc + vec2(-0.010, -0.006),
                    cc + vec2(0.010, -0.006),
                    z,
                    0.0046,
                    color,
                );
                flat_line(
                    m,
                    cc + vec2(0., 0.004),
                    cc + vec2(-0.010, -0.006),
                    z,
                    0.0046,
                    color,
                );
                flat_line(
                    m,
                    cc + vec2(0., 0.004),
                    cc + vec2(0.010, -0.006),
                    z,
                    0.0046,
                    color,
                );
            }
            _ => {
                flat_line(
                    m,
                    cc + vec2(0., -0.020),
                    cc + vec2(0., 0.019),
                    z,
                    0.0046,
                    color,
                );
                flat_line(
                    m,
                    cc + vec2(0., 0.019),
                    cc + vec2(-0.012, 0.006),
                    z,
                    0.0046,
                    color,
                );
                flat_line(
                    m,
                    cc + vec2(0., 0.019),
                    cc + vec2(0.012, 0.006),
                    z,
                    0.0046,
                    color,
                );
            }
        }
    }
    // Status strip: V15 wordmark (left) and signal / battery glyphs (right).
    let zt = 0.0096;
    let mark = |m: &mut Mesh, pts: &[(f32, f32)], color: u32| {
        for pair in pts.windows(2) {
            flat_line(
                m,
                vec2(pair[0].0, pair[0].1),
                vec2(pair[1].0, pair[1].1),
                zt,
                0.0024,
                color,
            );
        }
    };
    let cyan = 0x68dbec;
    mark(
        m,
        &[(-0.280, 0.181), (-0.270, 0.172), (-0.260, 0.181)],
        cyan,
    );
    mark(
        m,
        &[(-0.252, 0.176), (-0.245, 0.181), (-0.245, 0.167)],
        0xd6e8f2,
    );
    mark(
        m,
        &[
            (-0.211, 0.181),
            (-0.229, 0.181),
            (-0.229, 0.174),
            (-0.211, 0.174),
            (-0.211, 0.167),
            (-0.229, 0.167),
        ],
        0xd6e8f2,
    );
    for i in 0..4 {
        let h = 0.003 + i as f32 * 0.002;
        flat_rect(
            m,
            0.232 + i as f32 * 0.006,
            0.173,
            0.235 + i as f32 * 0.006,
            0.173 + h,
            zt,
            0x6f8ea1,
        );
    }
    flat_frame(m, 0.262, 0.173, 0.286, 0.182, zt, 0.0012, 0x7d9aab);
    flat_rect(m, 0.264, 0.175, 0.280, 0.180, zt, 0x7fe0b0);
    flat_rect(m, 0.2865, 0.1755, 0.289, 0.1795, zt, 0x7fe0b0);

    // ---- steering column and wheel ----
    m.model = pose;
    m.kind = DARK;
    m.block(
        vec3(-0.32, 0.862, -0.11),
        vec3(0.105, 0.095, 0.15),
        0x12161c,
    );
    m.model = pose
        * Mat4::from_translation(vec3(-0.32, 0.884, -0.186))
        * Mat4::from_rotation_x(-0.31)
        * Mat4::from_rotation_z(-c.turn * PI * 2.5);
    m.kind = LEATHER;
    let rim = 0.170f32;
    let p = |i: i32| {
        let a = i as f32 * TAU / 64.;
        vec3(a.sin(), a.cos(), 0.) * rim
    };
    for j in 0..64 {
        let col = if j == 0 || j == 63 {
            0xe8773f
        } else {
            0x14181e
        };
        m.beam(p(j), p(j + 1), 0.022, 0.024, col);
    }
    // Three-spoke layout with a round hub and satin metal controls.
    for s in [-1f32, 1.] {
        m.kind = LEATHER;
        m.beam(
            vec3(s * 0.058, -0.004, 0.002),
            vec3(s * 0.160, -0.002, 0.0),
            0.030,
            0.022,
            0x20262d,
        );
        m.kind = METAL;
        m.block(
            vec3(s * 0.038, 0.004, 0.036),
            vec3(0.009, 0.028, 0.008),
            0x8d949a,
        );
        m.kind = DARK;
        m.block(
            vec3(s * 0.024, -0.020, 0.035),
            vec3(0.018, 0.012, 0.008),
            0x2b323a,
        );
    }
    m.kind = LEATHER;
    m.beam(
        vec3(0., -0.056, 0.002),
        vec3(0., -0.160, 0.0),
        0.028,
        0.022,
        0x20262d,
    );
    m.model *= Mat4::from_rotation_y(-FRAC_PI_2);
    m.kind = DARK;
    m.disc(Vec3::ZERO, 0.064, 0.056, 0x1c2128);
    m.kind = METAL;
    m.disc(Vec3::X * 0.026, 0.030, 0.010, 0x4b545c);
    m.model = pose
        * Mat4::from_translation(vec3(-0.32, 0.884, -0.186))
        * Mat4::from_rotation_x(-0.31)
        * Mat4::from_rotation_z(-c.turn * PI * 2.5);
    m.kind = METAL;
    flat_line(
        m,
        vec2(-0.016, 0.0),
        vec2(0.016, 0.0),
        0.0315,
        0.0042,
        0x9aa2ab,
    );
    flat_line(
        m,
        vec2(0.0, 0.0),
        vec2(0.0, -0.022),
        0.0315,
        0.0042,
        0x9aa2ab,
    );
    m.model = pose;

    // ---- centre tunnel: wireless pad, cupholders, armrest ----
    m.kind = LEATHER;
    m.block(vec3(0.03, 0.42, 0.14), vec3(0.30, 0.30, 0.95), 0x1b2028);
    m.block(vec3(0.03, 0.582, 0.10), vec3(0.31, 0.04, 0.98), 0x232a33);
    m.kind = METAL;
    for s in [-1f32, 1.] {
        m.beam(
            vec3(0.03 + s * 0.155, 0.598, -0.34),
            vec3(0.03 + s * 0.155, 0.598, 0.56),
            0.005,
            0.004,
            0x7b848a,
        );
    }
    // Wireless charging tray with a small charge indicator.
    m.kind = DARK;
    m.block(vec3(0.03, 0.604, -0.185), vec3(0.20, 0.008, 0.20), 0x0c1116);
    m.kind = LIGHT;
    m.block(
        vec3(0.03, 0.609, -0.275),
        vec3(0.022, 0.002, 0.004),
        0x53dba6,
    );
    // Twin cupholders with satin rings.
    for z in [0.03f32, 0.145] {
        m.kind = METAL;
        m.disc(vec3(0.03, 0.606, z), 0.046, 0.008, 0x6b7479);
        m.kind = DARK;
        m.disc(vec3(0.03, 0.6095, z), 0.039, 0.008, 0x080c10);
    }
    // Centre armrest lid with stitched edges.
    m.kind = LEATHER;
    m.block(vec3(0.03, 0.614, 0.40), vec3(0.27, 0.055, 0.30), 0x20262e);
    m.kind = DARK;
    for z in [0.275f32, 0.525] {
        m.beam(
            vec3(-0.095, 0.643, z),
            vec3(0.155, 0.643, z),
            0.0018,
            0.0018,
            0x786a59,
        );
    }
    // ----
    for (x, wide, high) in [
        (-0.50, 0.075, 0.13),
        (-0.375, 0.075, 0.13),
        (-0.235, 0.05, 0.17),
    ] {
        m.model = pose * Mat4::from_translation(vec3(x, 0.19, -1.0)) * Mat4::from_rotation_x(-0.5);
        m.kind = METAL;
        m.block(Vec3::ZERO, vec3(wide, high, 0.012), 0x9aa2ab);
        m.kind = DARK;
        m.block(
            vec3(0., 0., 0.01),
            vec3(wide * 0.7, high * 0.75, 0.006),
            0x15181c,
        );
    }
    m.model = pose;
    for s in [-1f32, 1.] {
        m.kind = LEATHER;
        m.block(
            vec3(s * 1.02, 0.52, -0.05),
            vec3(0.07, 0.55, 1.15),
            0x1c222a,
        );
        m.block(
            vec3(s * 0.99, 0.635, 0.05),
            vec3(0.10, 0.05, 0.62),
            0x2a323d,
        );
        m.kind = METAL;
        m.block(
            vec3(s * 0.97, 0.755, -0.35),
            vec3(0.03, 0.025, 0.14),
            0x9aa2ab,
        );
        m.kind = DARK;
        m.block(
            vec3(s * 0.985, 0.37, -0.42),
            vec3(0.02, 0.16, 0.20),
            0x11151a,
        );
        m.kind = LIGHT;
        m.beam(
            vec3(s * 0.978, 0.70, -0.50),
            vec3(s * 0.978, 0.70, 0.40),
            0.004,
            0.003,
            0x3d7f97,
        );
    }
    m.model = pose;
    if c.structure.initialized() {
        crate::coupe::deform(&mut m.vs[cabin_start..], pose, &c);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raster_cockpit_adds_telemetry_labels_and_four_digit_speed() {
        let mut w = World::new("Display", true);
        w.road("Road", &[vec2(0., 50.), vec2(0., -50.)], 10., true);
        let mut car = Car::default();
        car.speed = TOP_SPEED;
        let mut traced = Mesh::default();
        let mut raster = Mesh::default();
        interior(
            &mut traced,
            &w,
            Mat4::IDENTITY,
            car,
            COLORS[0],
            true,
            Vehicle::Coupe,
            &[],
            None,
            true,
        );
        interior(
            &mut raster,
            &w,
            Mat4::IDENTITY,
            car,
            COLORS[0],
            true,
            Vehicle::Coupe,
            &[],
            None,
            false,
        );
        assert!(raster.vs.len() > traced.vs.len());
        assert!(
            raster
                .vs
                .iter()
                .all(|v| v.pos.iter().all(|x| x.is_finite()))
        );
    }
    #[test]
    fn upgraded_cabin_and_all_camera_views_are_finite() {
        let w = crate::world::coast();
        let sim = Sim::new(&w);
        for mode in 0..CAMERAS.len() {
            let frame = camera(&w, &sim, sim.car, mode, COLORS[0], false, 0., (1250, 780));
            assert!(frame.view.eye.is_finite() && frame.view.vp.is_finite());
        }
        for vehicle in [
            Vehicle::Coupe,
            Vehicle::Hatchback,
            Vehicle::Suv,
            Vehicle::Minivan,
            Vehicle::Pickup,
        ] {
            let mut mesh = Mesh::default();
            cabin_details(&mut mesh, Mat4::IDENTITY, vehicle);
            assert!(mesh.vs.len() > 1000);
            assert!(mesh.vs.iter().all(|v| v.pos.iter().all(|x| x.is_finite())));
        }
    }
    #[test]
    fn cockpit_is_aligned_with_the_shared_driver_seat() {
        for vehicle in [
            Vehicle::Coupe,
            Vehicle::Hatchback,
            Vehicle::Suv,
            Vehicle::Minivan,
            Vehicle::Pickup,
        ] {
            let eye = cockpit_eye(vehicle);
            assert_eq!(eye.x, -0.32);
            assert!((eye.y - 0.884) > 0.28 && (eye.y - 0.884) < 0.35);
            assert!(eye.z > 0.3);
        }
    }
    #[test]
    fn route_map_lines_clip_to_the_panel() {
        let lo = vec2(0., 0.);
        let hi = vec2(1., 1.);
        // Fully inside is unchanged.
        let (a, b) = clip_segment(vec2(0.2, 0.3), vec2(0.8, 0.7), lo, hi).unwrap();
        assert!((a - vec2(0.2, 0.3)).length() < 1e-6 && (b - vec2(0.8, 0.7)).length() < 1e-6);
        // Crossing from outside is trimmed to the border, not dropped.
        let (a, b) = clip_segment(vec2(-1., 0.5), vec2(2., 0.5), lo, hi).unwrap();
        assert!((a - vec2(0., 0.5)).length() < 1e-6 && (b - vec2(1., 0.5)).length() < 1e-6);
        // A line that misses the panel entirely is rejected.
        assert!(clip_segment(vec2(-2., 2.), vec2(2., 2.), lo, hi).is_none());
    }
}
