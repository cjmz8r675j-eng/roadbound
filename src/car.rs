use crate::{mesh::*, render::View, sim::*, world::*};
use glam::*;
use std::f32::consts::*;
pub const COLORS: [u32; 6] = [0xdf2919, 0x168bdc, 0xffb02a, 0xe6ebec, 0x23ae93, 0x383950];
pub const CAMERAS: [&str; 4] = ["Chase", "Cockpit", "Hood", "Quarter"];
pub struct Frame {
    pub car: Car,
    pub pose: Mat4,
    pub mode: usize,
    pub paint: u32,
    pub braking: bool,
    pub view: View,
    pub moving: Vec<(Mat4, Vec3)>,
}
impl Frame {
    pub fn render(&self, w: &World, sim: &Sim, m: &mut Mesh, fx: &mut Mesh) {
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
            let alpha = (t * 14.).min(1.) * fade * 0.68 * (1. - 0.25 * t);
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
        for (i, &t) in sim.traffic.iter().enumerate() {
            let d = t.pos.distance(self.car.pos);
            if d < 32. {
                crate::coupe::draw(m, t.pose(w), t, COLORS[(i + 1) % 6], false);
            } else if d < 295. {
                body(m, t.pose(w), t, COLORS[(i + 1) % 6], false, d < 56.);
            }
        }
        for p in &sim.peds {
            if let Some((base, _, _)) = w.lane_at(p.road, p.s)
                && base.distance_squared(self.car.pos) < 190. * 190.
            {
                crate::ped::draw(m, w, p);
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
            0 | 3 => {
                let start = m.vs.len();
                crate::coupe::draw(m, self.pose, self.car, self.paint, self.braking);
                crate::coupe::deform(&mut m.vs[start..], self.pose, self.car.dents);
            }
            _ => interior(m, self.pose, self.car, self.paint, self.mode == 1),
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
            let eye = point(vec3(-0.32, 1.23, 0.306));
            (eye, eye + dir * 12. - Vec3::Y * 1.58, 70.)
        }
        2 => {
            let eye = point(vec3(0., 1.18, -0.68));
            (eye, eye + dir * 12. - Vec3::Y * 1.49, 68.)
        }
        3 => (
            point(vec3(-3.28, 1.44, 5.46)),
            point(vec3(0., 0.92, 0.04)),
            45.,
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
        if mode == 0 { 0.24 } else { 0.062 },
        4600.,
    ) * Mat4::look_at_rh(eye, at, Vec3::Y);
    Frame {
        car: c,
        pose,
        mode,
        paint,
        braking,
        moving: sim
            .traffic
            .iter()
            .enumerate()
            .filter(|(_, t)| t.pos.distance_squared(c.pos) < 84. * 84.)
            .take(8)
            .map(|(i, t)| (t.pose(w).inverse(), col(COLORS[(i + 1) % 6])))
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
fn interior(m: &mut Mesh, pose: Mat4, c: Car, color: u32, cockpit: bool) {
    m.model = pose;
    m.kind = PAINT;
    let start = m.vs.len();
    crate::coupe::hood(m, color);
    crate::coupe::deform(&mut m.vs[start..], pose, c.dents);
    if !cockpit {
        return;
    }
    m.kind = LEATHER;
    m.block(vec3(0., 0.66, -0.65), vec3(2.24, 0.48, 0.69), 0x232a33);
    m.block(vec3(0., 0.893, -0.633), vec3(2.2, 0.04, 0.678), 0x2c343f);
    // Contrast stitching along the top pad and a glovebox seam on the front.
    m.kind = DARK;
    for i in 0..44 {
        let x = -0.97 + i as f32 * 0.045;
        m.block(vec3(x, 0.9145, -0.38), vec3(0.014, 0.002, 0.0025), 0xbfb49a);
    }
    for y in [0.56, 0.79] {
        m.block(vec3(0.735, y, -0.303), vec3(0.57, 0.004, 0.004), 0x0d1116);
    }
    for x in [0.455, 1.015] {
        m.block(vec3(x, 0.675, -0.303), vec3(0.004, 0.23, 0.004), 0x0d1116);
    }
    m.kind = METAL;
    m.block(vec3(0., 0.809, -0.302), vec3(2.21, 0.008, 0.04), 0xc2571f);
    m.block(
        vec3(-0.32, 0.926, -0.482),
        vec3(0.484, 0.118, 0.327),
        0x111a24,
    );
    m.kind = LEATHER;
    for s in [-1., 1.] {
        m.beam(
            vec3(1.06 * s, 0.731, -0.68),
            vec3(0.84 * s, 1.54, -0.06),
            0.055,
            0.05,
            0x1c2129,
        );
    }
    // Header panel and rear-view mirror. The mirror face is glass (kind 5),
    // so the trace reflects the traffic/road behind.
    m.block(vec3(0., 1.52, -0.48), vec3(1.75, 0.07, 0.14), 0x232b35);
    m.kind = DARK;
    m.block(vec3(0., 1.37, -0.42), vec3(0.04, 0.26, 0.025), 0x14181e);
    m.model = pose * Mat4::from_translation(vec3(0., 1.205, -0.41)) * Mat4::from_rotation_x(-0.12);
    m.block(Vec3::ZERO, vec3(0.30, 0.105, 0.028), 0x10141a);
    m.kind = GLASS;
    m.quad(
        vec3(-0.135, -0.04, 0.016),
        vec3(0.135, -0.04, 0.016),
        vec3(0.135, 0.04, 0.016),
        vec3(-0.135, 0.04, 0.016),
        0x11161c,
    );
    m.model = pose;
    m.kind = DARK;
    // Recessed instrument binnacle, brushed rings and illuminated needles.
    m.kind = LEATHER;
    m.block(
        vec3(-0.32, 0.912, -0.312),
        vec3(0.414, 0.167, 0.058),
        0x11161d,
    );
    m.kind = DARK;
    for side in [-1., 1.] {
        let p = vec3(-0.32 + side * 0.108, 0.919, -0.276);
        m.model = pose * Mat4::from_translation(p) * Mat4::from_rotation_y(-FRAC_PI_2);
        m.disc(Vec3::ZERO, 0.073, 0.01, 0x838990);
        m.disc(vec3(0.005, 0., 0.), 0.07, 0.008, 0x13161a);
        m.model = pose * Mat4::from_translation(p + Vec3::Z * 0.012);
        let dial = |f: f32| {
            let a = (f - 0.5) * 4.78;
            vec3(a.sin(), a.cos(), 0.)
        };
        for j in 0..=40 {
            let frac = j as f32 / 40.;
            let d = dial(frac);
            let big = j % 5 == 0;
            let color = if side < 0. && j >= 33 {
                0xff4121
            } else if big {
                0xf5f3e5
            } else {
                0x7f95a6
            };
            m.beam(
                d * 0.063,
                d * if big { 0.052 } else { 0.058 },
                0.0018,
                if big { 0.0034 } else { 0.0017 },
                color,
            );
            if j < 40 {
                m.beam(d * 0.066, dial(frac + 0.025) * 0.066, 0.0016, 0.001, color);
            }
        }
        m.kind = LIGHT;
        let pointer = if side < 0. {
            c.rpm() / 8000.
        } else {
            c.speed.abs() * 3.6 / 260.
        };
        m.beam(
            Vec3::Z * 0.002,
            dial(pointer) * 0.055 + Vec3::Z * 0.002,
            0.0028,
            0.0028,
            0xff2918,
        );
        m.kind = DARK;
        m.block(Vec3::Z * 0.003, Vec3::splat(0.01), 0x878984);
        m.model = pose;
        // Horizontal air vents with individual slats.
        let x = -0.32 + side * 0.415;
        m.block(vec3(x, 0.82, -0.298), vec3(0.235, 0.113, 0.03), 0x0a1013);
        for i in 0..6 {
            m.block(
                vec3(x, 0.777 + i as f32 * 0.017, -0.275),
                vec3(0.214, 0.005, 0.019),
                0x4a525a,
            );
        }
        m.block(vec3(x, 0.824, -0.261), vec3(0.045, 0.009, 0.019), 0x818488);
    }
    let speed = (c.speed.abs() * 3.6).round() as usize;
    for i in 0..3 {
        let digit = (speed / [100, 10, 1][i]) % 10;
        let pattern = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111][digit];
        let origin = vec3(-0.34 + 0.02 * i as f32, 0.927, -0.267);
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
                vec3(0.013, 0.0024, 0.001)
            } else {
                vec3(0.0024, 0.013, 0.001)
            };
            m.block(
                origin + vec3(x * 0.007, y * 0.014, 0.),
                size,
                if pattern & (1 << j) != 0 {
                    0xeaf6fd
                } else {
                    0x14232c
                },
            );
        }
    }
    // Centre touchscreen with climate controls below it. The speed fraction
    // is packed into the red channel of the screen vertex colour.
    m.model =
        pose * Mat4::from_translation(vec3(0.04, 0.855, -0.30)) * Mat4::from_rotation_x(-0.22);
    m.kind = DARK;
    m.block(Vec3::ZERO, vec3(0.33, 0.20, 0.025), 0x0d1218);
    m.kind = SCREEN;
    let sf = ((c.speed.abs() / 55.).clamp(0., 1.) * 255.) as u32;
    m.quad(
        vec3(-0.145, -0.082, 0.014),
        vec3(0.145, -0.082, 0.014),
        vec3(0.145, 0.082, 0.014),
        vec3(-0.145, 0.082, 0.014),
        (sf << 16) | (0xff << 8) | 0xd9,
    );
    m.map_quad(0., 1., 0., 1.);
    m.model = pose;
    m.kind = METAL;
    m.block(vec3(0.04, 0.72, -0.29), vec3(0.36, 0.016, 0.02), 0x8a929c);
    m.kind = DARK;
    for i in -1..=1 {
        m.block(
            vec3(0.04 + i as f32 * 0.095, 0.687, -0.285),
            vec3(0.055, 0.03, 0.015),
            0x11161d,
        );
    }
    m.kind = METAL;
    m.block(
        vec3(0.04, 0.687, -0.276),
        vec3(0.30, 0.004, 0.004),
        0xb9c0c7,
    );
    m.model *= Mat4::from_translation(vec3(-0.32, 0.867, -0.186))
        * Mat4::from_rotation_x(-0.31)
        * Mat4::from_rotation_z(-c.turn * PI * 2.5);
    m.kind = LEATHER;
    for j in 0..64 {
        let p = |i: i32| {
            let a = i as f32 * TAU / 64.;
            vec3(a.sin(), a.cos(), 0.) * 0.184
        };
        m.beam(
            p(j),
            p(j + 1),
            0.029,
            0.029,
            if j == 0 || j == 63 {
                0xf37e42
            } else {
                0x14171d
            },
        );
    }
    m.block(Vec3::ZERO, vec3(0.348, 0.036, 0.038), 0x323943);
    for side in [-1., 1.] {
        m.block(
            vec3(side * 0.102, 0., 0.018),
            vec3(0.06, 0.052, 0.015),
            0x1b2429,
        );
        for i in 0..3 {
            m.block(
                vec3(side * (0.082 + i as f32 * 0.018), 0., 0.029),
                vec3(0.012, 0.012, 0.008),
                0x858989,
            );
        }
        m.block(
            vec3(side * 0.139, 0.023, -0.049),
            vec3(0.029, 0.134, 0.017),
            0x5a636c,
        );
    }
    m.block(vec3(0., -0.1, 0.), vec3(0.043, 0.16, 0.033), 0x383c42);
    m.block(Vec3::ZERO, vec3(0.124, 0.114, 0.061), 0x222732);
    m.block(vec3(0., 0., 0.032), vec3(0.043, 0.011, 0.006), 0xf68149);
    // Centre tunnel with gear lever/boot, handbrake, pedals and door cards.
    m.model = pose;
    m.kind = LEATHER;
    m.block(vec3(0.03, 0.42, 0.14), vec3(0.30, 0.30, 0.95), 0x1e242e);
    m.block(vec3(0.03, 0.575, 0.04), vec3(0.26, 0.03, 0.55), 0x272f39);
    m.model = pose * Mat4::from_translation(vec3(0.03, 0.585, -0.04));
    m.kind = DARK;
    m.cone(Vec3::ZERO, 0.05, 0.016, 0.10, 10, 0x14181e);
    m.kind = METAL;
    m.beam(
        vec3(0., 0.07, 0.),
        vec3(0., 0.16, 0.05),
        0.016,
        0.014,
        0x3a4149,
    );
    m.kind = DARK;
    m.block(vec3(0., 0.175, 0.055), vec3(0.052, 0.045, 0.052), 0x1a1e24);
    m.model = pose;
    m.kind = LEATHER;
    m.beam(
        vec3(0.21, 0.56, 0.30),
        vec3(0.21, 0.635, 0.12),
        0.024,
        0.02,
        0x14181e,
    );
    for (x, w, h) in [
        (-0.50, 0.075, 0.13),
        (-0.375, 0.075, 0.13),
        (-0.235, 0.05, 0.17),
    ] {
        m.model = pose * Mat4::from_translation(vec3(x, 0.19, -1.0)) * Mat4::from_rotation_x(-0.5);
        m.kind = METAL;
        m.block(Vec3::ZERO, vec3(w, h, 0.012), 0x9aa2ab);
        m.kind = DARK;
        m.block(vec3(0., 0., 0.01), vec3(w * 0.7, h * 0.75, 0.006), 0x15181c);
    }
    m.model = pose;
    for s in [-1., 1.] {
        m.kind = LEATHER;
        m.block(
            vec3(s * 1.02, 0.52, -0.05),
            vec3(0.07, 0.55, 1.15),
            0x20262f,
        );
        m.block(vec3(s * 0.99, 0.63, 0.05), vec3(0.10, 0.05, 0.55), 0x2a323d);
        m.kind = METAL;
        m.block(
            vec3(s * 0.97, 0.75, -0.35),
            vec3(0.03, 0.025, 0.14),
            0x9aa2ab,
        );
        m.kind = DARK;
        m.block(
            vec3(s * 0.985, 0.37, -0.42),
            vec3(0.02, 0.16, 0.20),
            0x11151a,
        );
    }
    m.model = pose;
}
