//! Curved fastback body, glass and trim. All distances are in metres.
use crate::{mesh::*, sim::Car};
use glam::*;
use std::f32::consts::*;

fn spline(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> Vec3 {
    b + 0.5 * t * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) + d - a)))
}
fn through(points: &[Vec3], v: f32) -> Vec3 {
    let last = points.len() - 1;
    let t = v.clamp(0., last as f32);
    let i = (t as usize).min(last - 1);
    spline(
        points[i.saturating_sub(1)],
        points[i],
        points[i + 1],
        points[(i + 2).min(last)],
        t - i as f32,
    )
}
// Smooth normal ribbons. Shared vertices preserve specular highlights
// across panel edges, while adjacent strips can use different materials.
fn shell(
    m: &mut Mesh,
    nu: usize,
    nv: usize,
    position: impl Fn(f32, f32) -> Vec3,
    material: impl Fn(f32, f32) -> (f32, u32),
) {
    let mut grid = Vec::with_capacity((nu + 1) * (nv + 1));
    for j in 0..=nv {
        for i in 0..=nu {
            let p = position(i as f32 / nu as f32, j as f32 / nv as f32);
            grid.push(m.model.transform_point3(p));
        }
    }
    let stride = nu + 1;
    let mut normals = vec![];
    for j in 0..=nv {
        for i in 0..=nu {
            let a = j * stride + i;
            let du = grid[(a + 1).min(j * stride + nu)] - grid[a.saturating_sub(1).max(j * stride)];
            let dv = grid[(j + 1).min(nv) * stride + i] - grid[j.saturating_sub(1) * stride + i];
            normals.push(du.cross(dv).normalize_or(Vec3::Y));
        }
    }
    for j in 0..nv {
        for i in 0..nu {
            let (kind, rgb) = material((i as f32 + 0.5) / nu as f32, (j as f32 + 0.5) / nv as f32);
            let a = j * stride + i;
            for k in [a, a + 1, a + stride + 1, a, a + stride + 1, a + stride] {
                m.vs.push(Vertex {
                    pos: grid[k].to_array(),
                    normal: normals[k].to_array(),
                    color: col(rgb).to_array(),
                    kind,
                    uv: [0.; 2],
                });
            }
        }
    }
}
// Stations contain fore-aft position, shoulder half-width and belt height.
const SIDE: [Vec3; 14] = [
    vec3(-2.30, 0.785, 0.566),
    vec3(-2.18, 0.907, 0.675),
    vec3(-1.85, 0.977, 0.76),
    vec3(-1.39, 1.01, 0.858),
    vec3(-0.90, 0.975, 0.832),
    vec3(-0.23, 0.944, 0.845),
    vec3(0.15, 0.937, 0.854),
    vec3(0.56, 0.963, 0.866),
    vec3(0.88, 1.006, 0.903),
    vec3(1.21, 1.045, 0.952),
    vec3(1.53, 1.059, 0.956),
    vec3(1.78, 1.042, 0.929),
    vec3(2.028, 1.004, 0.911),
    vec3(2.198, 0.966, 0.914),
];
const TOP: [Vec3; 14] = [
    vec3(0.59, 0.60, 0.),
    vec3(0.68, 0.67, 0.),
    vec3(0.749, 0.715, 0.),
    vec3(0.805, 0.746, 0.),
    vec3(0.874, 0.801, 0.),
    vec3(1.286, 0.646, 0.),
    vec3(1.353, 0.642, 0.),
    vec3(1.346, 0.646, 0.),
    vec3(1.304, 0.672, 0.),
    vec3(1.196, 0.725, 0.),
    vec3(1.062, 0.754, 0.),
    vec3(0.976, 0.765, 0.),
    vec3(0.934, 0.805, 0.),
    vec3(0.955, 0.805, 0.),
];
/// Shared design language for every Roadbound body. Each class supplies its
/// own lengthwise stations (silhouette) and glazing ranges, but reuses the
/// coupe's surfacing, lamp signatures, bumpers, plate and trim.
pub struct Spec {
    pub side: [Vec3; 14],
    pub top: [Vec3; 14],
    /// Rear glass range in station units.
    pub back: (f32, f32),
    pub windshield: (f32, f32),
    pub wind_a: f32,
    pub window: (f32, f32),
    /// Station gap painted as the B pillar.
    pub pillar: (f32, f32),
    pub back_a: f32,
    /// Glass band on the rear panel; `None` gives a solid tailgate/deck.
    pub rear_glass: Option<(f32, f32)>,
    /// Station range and surface band treated as an open load bed.
    pub bed: Option<(f32, f32)>,
    pub lip: bool,
    /// Rear fascia scale and offset: x = width, y = height, z = length.
    pub rear: Vec3,
}
pub const COUPE: Spec = Spec {
    side: SIDE,
    top: TOP,
    back: (7.86, 10.94),
    windshield: (4.04, 5.17),
    wind_a: 2.98,
    window: (4.05, 8.77),
    pillar: (6.87, 7.06),
    back_a: 2.83,
    rear_glass: Some((0.59, 0.77)),
    bed: None,
    lip: true,
    rear: Vec3::new(1., 1., 0.),
};
fn hull(s: &Spec, u: f32, v: f32, side: f32) -> Vec3 {
    let Vec3 { x: z, y: w, z: h } = through(&s.side, v);
    let Vec3 { x: top, y: r, .. } = through(&s.top, v);
    let height = (top - h).max(0.);
    let crown = height * 0.093 + 0.018;
    let arch = ((z.abs() - 1.39).abs() / 0.53).min(1.);
    let bottom = (0.345 + 0.402 * (1. - arch * arch).sqrt()).max(0.15);
    let cut = 0.149 + (bottom - 0.149) * ((1. - arch) * 12.).min(1.);
    let p = through(
        &[
            vec3(0., top, 0.),
            vec3(r * 0.47, top - crown * 0.15, 0.),
            vec3(r * 0.86, top - crown * 0.62, 0.),
            vec3(r, top - crown, 0.),
            vec3(r + 0.046, top - crown - height * 0.1, 0.),
            vec3(w * 0.868, h + height * 0.095, 0.),
            vec3(w * 0.918, h + 0.007, 0.),
            vec3(w * 0.982, h - 0.016, 0.),
            vec3(w, h - 0.071, 0.),
            vec3(w - 0.005, (h - 0.071) * 0.65 + cut * 0.35, 0.),
            vec3(w - 0.041, 0.23 * (h - 0.071) + cut * 0.77, 0.),
            vec3(w - 0.048, cut, 0.),
        ],
        u,
    );
    let bend = (0.125 * (v - 11.).clamp(0., 1.) - 0.14 * (1. - v).max(0.)) * p.x.powi(4);
    vec3(side * p.x, p.y, z - bend)
}
fn hull_material(s: &Spec, a: f32, b: f32, paint: u32) -> (f32, u32) {
    if let Some((b0, b1)) = s.bed
        && b > b0
        && b < b1
    {
        // Open load bed: dark spray-in liner across the floor, painted rails.
        if a < 3.25 {
            return (0., 0x20262d);
        }
        return (PAINT, paint);
    }
    let back = s.back.1 > s.back.0 && (s.back.0..s.back.1).contains(&b) && a < s.back_a;
    let windshield = (s.windshield.0..s.windshield.1).contains(&b) && a < s.wind_a;
    let window = (s.window.0..s.window.1).contains(&b) && (3.86..5.).contains(&a);
    if back || windshield || window {
        if a > 2.63 && a < 3. || window && (s.pillar.0..s.pillar.1).contains(&b) {
            (0., 0x0e1013)
        } else {
            (GLASS, 0x121c23)
        }
    } else {
        (PAINT, paint)
    }
}
fn rear_z(x: f32, y: f32) -> f32 {
    2.227 - 0.125 * x.powi(4) + 0.051 * (1. - ((y - 0.585) * 2.7).powi(2))
}
fn strip(
    m: &mut Mesh,
    x0: f32,
    x1: f32,
    y: f32,
    h: f32,
    bow: f32,
    depth: f32,
    kind: f32,
    rgb: u32,
) {
    shell(
        m,
        ((x1 - x0).abs() * 32.).ceil().max(2.) as usize,
        2,
        |u, v| {
            let x = x0 + (x1 - x0) * u;
            let height = y + (v - 0.5) * h + bow * x * x;
            vec3(x, height, rear_z(x, height) + depth)
        },
        |_, _| (kind, rgb),
    );
}
fn rear(m: &mut Mesh, s: &Spec, paint: u32, brake: bool) {
    shell(
        m,
        56,
        34,
        |u, v| {
            let y = 0.14 + 0.814 * v;
            let w = 0.981
                - 0.045 * ((y - 0.68) * 1.97).powi(2)
                - 0.12 * ((y - 0.84) * 8.).max(0.).powi(2);
            let x = (u * 2. - 1.) * w;
            vec3(x, y - 0.015 * x * x, rear_z(x, y))
        },
        |u, v| {
            let x = (u * 2. - 1.).abs();
            if v < 0.17 + 0.079 * x {
                (0., 0x151619)
            } else if s.rear_glass.is_some_and(|(a, b)| (a..b).contains(&v)) {
                (GLASS, 0x251311)
            } else {
                (PAINT, paint)
            }
        },
    );
    // Tinted lamp housings, thin continuous running light and segmented LEDs.
    strip(m, -0.946, 0.946, 0.698, 0.147, 0.04, 0.011, 0., 0x240e13);
    strip(
        m,
        -0.911,
        0.911,
        0.731,
        0.029,
        0.033,
        0.019,
        LIGHT,
        if brake { 0xff6239 } else { 0xeb1012 },
    );
    strip(
        m, -0.924, 0.924, 0.749, 0.006, 0.033, 0.022, LIGHT, 0xff5531,
    );
    strip(m, -0.87, 0.87, 0.91, 0.025, 0.017, 0.012, 0., 0x16171a);
    strip(m, -0.89, 0.89, 0.938, 0.025, 0.008, 0.019, PAINT, paint);
    strip(m, -0.926, 0.926, 0.313, 0.037, 0.022, 0.017, 0., 0x202328);
    for side in [-1., 1.] {
        for i in 0..21 {
            let x = 0.483 + i as f32 * 0.021;
            strip(
                m,
                x * side,
                (x + 0.016) * side,
                0.68,
                0.021 + 0.039 * (x - 0.48) * 2.,
                0.047,
                0.023,
                LIGHT,
                if brake { 0xff4132 } else { 0xb50d0a },
            );
        }
        strip(
            m,
            side * 0.899,
            side * 0.94,
            0.705,
            0.098,
            0.034,
            0.022,
            LIGHT,
            0xed1411,
        );
        strip(
            m,
            side * 0.696,
            side * 0.86,
            0.39,
            0.023,
            0.044,
            0.014,
            LIGHT,
            0xb91a12,
        );
        for i in 0..6 {
            strip(
                m,
                side * 0.56,
                side * 0.838,
                0.45 + i as f32 * 0.021,
                0.014,
                0.033,
                0.017,
                0.,
                0x191a1d,
            );
        }
        for x in [0.61, 0.767] {
            let center = vec3(side * x, 0.248, 2.245);
            shell(
                m,
                32,
                4,
                |u, v| {
                    let a = u * TAU;
                    center + vec3(a.cos() * 0.075, a.sin() * 0.061, v * 0.119 - 0.059)
                },
                |_, _| (METAL, 0xa3acb4),
            );
            shell(
                m,
                32,
                3,
                |u, v| {
                    let a = u * TAU;
                    center + vec3(a.cos() * 0.076 * v, a.sin() * 0.062 * v, 0.06)
                },
                |_, v| {
                    if v > 0.8 {
                        (METAL, 0xbbbdc1)
                    } else {
                        (0., 0x070809)
                    }
                },
            );
        }
        for i in 1..=3 {
            m.kind = 0.;
            m.block(
                vec3(side * i as f32 * 0.144, 0.179, 2.18),
                vec3(0.019, 0.105, 0.27),
                0x191b20,
            );
        }
        // Sculpted lip integrated into the rear deck.
        if s.lip {
            shell(
                m,
                32,
                6,
                |u, v| {
                    let x = side * u * 0.927;
                    vec3(
                        x,
                        0.946 + 0.036 * v - 0.018 * x * x,
                        2.061 + 0.186 * v - 0.124 * x.powi(4),
                    )
                },
                |_, _| (PAINT, paint),
            );
        }
    }
    m.kind = 0.;
    m.block(vec3(0., 0.463, 2.28), vec3(0.571, 0.169, 0.039), 0x101116);
    m.kind = DARK;
    m.block(vec3(0., 0.463, 2.301), vec3(0.52, 0.138, 0.01), 0xdcd6c6);
    m.block(
        vec3(-0.24, 0.463, 2.309),
        vec3(0.036, 0.138, 0.006),
        0x18316d,
    );
    // Five-column dot matrix embossed plate, RB 029.
    let glyphs = [
        [30, 17, 17, 30, 20, 18, 17],
        [30, 17, 17, 30, 17, 17, 30],
        [14, 17, 19, 21, 25, 17, 14],
        [14, 17, 1, 2, 4, 8, 31],
        [14, 17, 17, 15, 1, 2, 12],
    ];
    for (i, rows) in glyphs.iter().enumerate() {
        for (y, row) in rows.iter().enumerate() {
            for x in 0..5 {
                if row & (16 >> x) != 0 {
                    let p = vec3(
                        -0.193
                            + i as f32 * 0.081
                            + x as f32 * 0.012
                            + if i >= 2 { 0.034 } else { 0. },
                        0.502 - y as f32 * 0.013,
                        2.31,
                    );
                    m.block(p, vec3(0.0125, 0.0135, 0.004), 0x15181e);
                }
            }
        }
    }
    m.kind = METAL;
    for i in -1..=1 {
        let a = vec3(i as f32 * 0.041 - 0.016, 0.642, 2.306);
        m.beam(a, a + vec3(0.031, 0.055, 0.), 0.008, 0.016, 0xe9e2df);
    }
}
pub fn draw(m: &mut Mesh, pose: Mat4, c: Car, paint: u32, brake: bool) {
    draw_spec(m, pose, c, paint, brake, &COUPE);
}
/// Traffic uses the same silhouette stations and material boundaries at every
/// viewing distance. A fixed tessellation avoids shape popping near the player.
pub fn traffic_shell(m: &mut Mesh, pose: Mat4, c: Car, s: &Spec) {
    m.model = pose;
    // Close both silhouette cross-sections. Lamps and bumper strips alone
    // leave a hollow shell visible from behind a tall wagon/van.
    for station in [0f32, 13.] {
        let center = vec3(0., 0.149, s.side[station as usize].x);
        for side in [-1., 1.] {
            m.kind = PAINT;
            for j in 0..22 {
                let a = hull(s, j as f32 * 0.5, station, side);
                let b = hull(s, (j + 1) as f32 * 0.5, station, side);
                m.tri(center, a, b, c.paint);
            }
        }
    }
    m.kind = DARK;
    m.block(
        vec3(0., 0.20, (s.side[0].x + s.side[13].x) * 0.5),
        vec3(s.side[6].y * 1.8, 0.09, s.side[13].x - s.side[0].x),
        0x111820,
    );
    for side in [-1., 1.] {
        shell(
            m,
            14,
            39,
            |u, v| hull(s, u * 11., v * 13., side),
            |u, v| hull_material(s, u * 11., v * 13., c.paint),
        );
        for z in [-1.39, 1.39] {
            let first_wheel_vertex = m.vs.len();
            let wheel = (if z > 0. { 2 } else { 0 }) + if side > 0. { 1 } else { 0 };
            m.model = pose
                * Mat4::from_translation(vec3(side * 0.895, 0.348 + c.wheel_travel[wheel], z))
                * Mat4::from_rotation_y(if z < 0. { -c.turn * 0.57 } else { 0. });
            m.kind = DARK;
            m.disc(Vec3::ZERO, 0.345, 0.28, 0x161a20);
            m.kind = METAL;
            m.disc(Vec3::X * side * 0.149, 0.244, 0.012, 0x7c858b);
            m.model *= Mat4::from_rotation_x(-c.spin);
            for i in 0..5 {
                let a = i as f32 * TAU / 5.;
                m.beam(
                    vec3(side * 0.16, 0., 0.),
                    vec3(side * 0.16, a.cos() * 0.23, a.sin() * 0.23),
                    0.031,
                    0.031,
                    0x303943,
                );
            }
            for vertex in &mut m.vs[first_wheel_vertex..] {
                vertex.uv[1] = RIGID_WHEEL_TAG - wheel as f32;
            }
            m.model = pose;
        }
        // Mirrors stay attached to each body; fascia follows its own stations.
        m.kind = PAINT;
        m.taper(
            vec3(side * 1.04, 0.94, -0.59),
            vec3(0.19, 0.12, 0.23),
            0.82,
            c.paint,
        );
    }
    for (z, width, height, rear) in [
        (s.side[0].x - 0.012, s.side[0].y, s.top[0].x, false),
        (
            s.side[13].x + 0.012,
            s.side[13].y,
            0.14 + 0.57 * s.rear.y,
            true,
        ),
    ] {
        m.kind = DARK;
        m.block(
            vec3(0., height - 0.12, z),
            vec3(width * 1.85, 0.13, 0.025),
            0x101720,
        );
        m.kind = LIGHT;
        m.block(
            vec3(0., height - 0.10, z + if rear { 0.017 } else { -0.017 }),
            vec3(
                width * 1.80,
                if rear && c.braking { 0.038 } else { 0.018 },
                0.012,
            ),
            if rear { 0xff291c } else { 0xf4f5dd },
        );
        m.kind = DARK;
        m.block(vec3(0., 0.28, z), vec3(width * 1.75, 0.15, 0.045), 0x1b222a);
        m.kind = METAL;
        m.block(
            vec3(0., 0.40, z + if rear { 0.033 } else { -0.033 }),
            vec3(0.37, 0.09, 0.008),
            0xc5cbd0,
        );
        if c.indicator != 0 {
            m.kind = LIGHT;
            m.block(
                vec3(
                    c.indicator as f32 * width * 0.84,
                    height - 0.06,
                    z + if rear { 0.024 } else { -0.024 },
                ),
                vec3(0.12, 0.045, 0.015),
                0xffa313,
            );
        }
    }
    m.kind = 0.;
    m.model = Mat4::IDENTITY;
}
/// Draw any body that shares the coupe's design language. `s` only changes
/// the silhouette and glazing layout; the fascia, lamps, plate and bumper
/// geometry stay recognisably the same family.
pub fn draw_spec(m: &mut Mesh, pose: Mat4, c: Car, paint: u32, brake: bool, s: &Spec) {
    m.model = pose;
    // Rear fascia, scaled to the class tailgate width and height.
    m.model = pose
        * Mat4::from_translation(vec3(0., 0.14, s.rear.z))
        * Mat4::from_scale(vec3(s.rear.x, s.rear.y, 1.))
        * Mat4::from_translation(vec3(0., -0.14, 0.));
    rear(m, s, paint, brake);
    m.model = pose;
    // Front fascia follows the nose height and width of the class.
    let fws = s.side[0].y / 0.785;
    let fhs = (s.top[0].x - 0.149) / (0.59 - 0.149);
    let fdz = s.side[0].x + 2.30;
    m.model = pose
        * Mat4::from_translation(vec3(0., 0.149, fdz))
        * Mat4::from_scale(vec3(fws, fhs, 1.))
        * Mat4::from_translation(vec3(0., -0.149, 0.));
    m.kind = 0.;
    shell(
        m,
        42,
        22,
        |u, v| {
            let x = (u * 2. - 1.) * (0.797 + 0.061 * (v * PI).sin());
            vec3(x, 0.149 + 0.445 * v, -2.307 + 0.136 * x.powi(4))
        },
        |u, v| {
            if v < 0.088
                || v > 0.19 && v < 0.68 && ((u - 0.5).abs() < 0.293 || (u - 0.5).abs() > 0.373)
            {
                (0., 0x121417)
            } else {
                (PAINT, paint)
            }
        },
    );
    for j in 0..5 {
        m.block(
            vec3(0., 0.262 + j as f32 * 0.042, -2.314),
            vec3(0.97, 0.009, 0.018),
            0x34353a,
        );
    }
    for side in [-1., 1.] {
        for (y, h, rgb) in [
            (0.539, 0.104, 0x14181c),
            (0.526, 0.034, 0xfffbe5),
            (0.584, 0.013, 0xfefdfd),
        ] {
            shell(
                m,
                18,
                3,
                |u, v| {
                    let x = side * (0.464 + 0.362 * u);
                    vec3(
                        x,
                        y + 0.091 * u * u + (v - 0.5) * h,
                        -2.331 + 0.223 * x.powi(4) + if h > 0.1 { 0.011 } else { 0. },
                    )
                },
                |_, _| (if h > 0.1 { 0. } else { LIGHT }, rgb),
            );
        }
    }
    m.model = pose;
    // Undertray and sills follow the class wheelbase and overhangs instead of
    // the coupe's span, so short hatches keep a clean tail and trucks a long
    // underbody.
    let (under_front, under_rear) = (s.side[0].x + 0.144, s.side[13].x - 0.043);
    m.block(
        vec3(0., 0.292, (under_front + under_rear) * 0.5),
        vec3(1.72 * (s.side[6].y / 0.937), 0.28, under_rear - under_front),
        0x111215,
    );
    for side in [-1., 1.] {
        shell(
            m,
            44,
            104,
            |u, v| hull(s, u * 11., v * 13., side),
            |u, v| hull_material(s, u * 11., v * 13., paint),
        );
        // Heated glass traces and center stop lamp.
        if s.back.1 > s.back.0 {
            let t0 = s.back.0 + 0.34;
            let step = ((s.back.1 - 0.26) - t0) / 8.;
            for j in 0..9 {
                let v = t0 + j as f32 * step;
                shell(
                    m,
                    12,
                    1,
                    |a, b| hull(s, a * 2.68, v + b * 0.011, side) + Vec3::Y * 0.002,
                    |_, _| (0., 0x423933),
                );
            }
            if brake {
                shell(
                    m,
                    12,
                    2,
                    |a, b| hull(s, a * 0.81, s.back.0 + 0.15 + b * 0.104, side) + Vec3::Y * 0.004,
                    |_, _| (LIGHT, 0xff2a14),
                );
            }
        }
        m.kind = 0.;
        m.block(
            vec3(side * 0.914, 0.172, 0.),
            vec3(0.131, 0.091, 1.94),
            0x101216,
        );
        m.beam(
            vec3(side * 0.87, 0.82, -0.68),
            vec3(side * 1.051, 0.947, -0.62),
            0.044,
            0.06,
            0x17191c,
        );
        shell(
            m,
            32,
            16,
            |u, v| {
                let h = v * PI;
                vec3(
                    side * 1.07 + 0.141 * h.sin() * (TAU * u).cos(),
                    0.953 + 0.073 * h.cos(),
                    -0.615 + 0.123 * h.sin() * (TAU * u).sin(),
                )
            },
            |_, v| {
                if v < 0.55 {
                    (PAINT, paint)
                } else {
                    (0., 0x17191b)
                }
            },
        );
        shell(
            m,
            24,
            3,
            |u, v| {
                vec3(
                    side * 1.07 + v * 0.103 * (u * TAU).cos(),
                    0.956 + v * 0.046 * (u * TAU).sin(),
                    -0.528 + 0.044 * (1. - v * v),
                )
            },
            |_, _| (GLASS, 0x22313c),
        );
        m.kind = METAL;
        m.block(
            vec3(0.98 * side, 0.793, 0.588),
            vec3(0.02, 0.029, 0.15),
            0x313438,
        );
        for z in [-1.39, 1.39] {
            let first_wheel_vertex = m.vs.len();
            let wheel = (if z > 0. { 2 } else { 0 }) + if side > 0. { 1 } else { 0 };
            let p = vec3(side * 0.895, 0.348 + c.wheel_travel[wheel], z);
            m.model = pose
                * Mat4::from_translation(p)
                * Mat4::from_rotation_y(if z < 0. { -c.turn * 0.57 } else { 0. });
            shell(
                m,
                48,
                14,
                |u, v| {
                    let theta = u * TAU;
                    let x = 2. * v - 1.;
                    let r = 0.349 - 0.045 * x.powi(8);
                    vec3(0.142 * x, r * theta.cos(), r * theta.sin())
                },
                |_, v| {
                    if ((v * 6.).fract() - 0.5).abs() < 0.08 {
                        (0., 0x111215)
                    } else {
                        (0., 0x222328)
                    }
                },
            );
            m.kind = 0.;
            m.disc(Vec3::X * side * 0.119, 0.314, 0.05, 0x16171a);
            m.kind = METAL;
            m.disc(Vec3::X * side * 0.146, 0.266, 0.012, 0x787c7e);
            m.kind = 0.;
            m.disc(Vec3::X * side * 0.154, 0.248, 0.011, 0x181a1c);
            m.disc(Vec3::X * side * 0.161, 0.192, 0.01, 0x555553);
            m.block(
                vec3(side * 0.171, 0., 0.19),
                vec3(0.027, 0.16, 0.053),
                0xb42815,
            );
            // Rear wheels keep spinning on top of road speed during a burnout.
            let spin = if z > 0. { c.spin + c.wheelspin } else { c.spin };
            m.model *= Mat4::from_rotation_x(-spin);
            for i in 0..10 {
                let a = i as f32 * TAU / 10.;
                let q = |r: f32, b: f32| vec3(side * 0.182, r * (a + b).cos(), r * (a + b).sin());
                m.kind = METAL;
                m.beam(q(0.032, 0.), q(0.262, 0.21), 0.025, 0.025, 0x555960);
            }
            m.disc(Vec3::X * side * 0.193, 0.063, 0.027, 0x24262a);
            for vertex in &mut m.vs[first_wheel_vertex..] {
                vertex.uv[1] = RIGID_WHEEL_TAG - wheel as f32;
            }
        }
        m.model = pose;
    }
    m.kind = 0.;
    m.model = Mat4::IDENTITY;
}
pub fn deform(vertices: &mut [Vertex], pose: Mat4, car: &Car) {
    let dents = car.dents;
    if dents.max_element() < 0.01 && !car.structure.initialized() {
        return;
    }
    let local = pose.inverse();
    for v in vertices {
        let mut p = local.transform_point3(Vec3::from_array(v.pos));
        if car.structure.initialized() {
            let n = local.transform_vector3(Vec3::from_array(v.normal));
            let mark;
            if (RIGID_WHEEL_TAG - 3. ..=RIGID_WHEEL_TAG).contains(&v.uv[1]) {
                let wheel = (RIGID_WHEEL_TAG - v.uv[1]).round() as usize;
                let mount = vec3(
                    if wheel % 2 == 0 { -0.895 } else { 0.895 },
                    0.348,
                    if wheel < 2 { -1.39 } else { 1.39 },
                );
                p += car.structure.displacement(mount);
                mark = 0.;
            } else {
                let (deformed, normal, strain) = car.structure.deform(p, n);
                p = deformed;
                v.normal = pose
                    .transform_vector3(normal)
                    .normalize_or(Vec3::Y)
                    .to_array();
                mark = strain;
            }
            v.pos = pose.transform_point3(p).to_array();
            let scrape = (p.z * 63. + p.y * 37. + p.x * 19.).sin().abs();
            if mark > 0.24 && v.kind == PAINT && scrape < (mark * 0.08).min(0.10) {
                v.color = col(if scrape < 0.025 { 0x777a7c } else { 0x252b31 }).to_array();
                v.kind = 0.;
            } else if mark > 0.36 && (v.kind == LIGHT || v.kind == GLASS) {
                v.color = col(0x303c45).to_array();
                v.kind = 0.;
            }
            continue;
        }
        let end = (p.z.abs() - 0.85).clamp(0., 1.4) / 1.4;
        let side = ((p.x.abs() - 0.45) / 0.62).clamp(0., 1.);
        let lengthwise = if p.z < 0. { dents.x } else { dents.y } * end * end;
        let sideways = if p.x < 0. { dents.z } else { dents.w } * side * side;
        let crease = (p.x * 9. + p.y * 13. + p.z * 7.).sin();
        p.z -= p.z.signum() * lengthwise * (0.62 + 0.12 * crease);
        p.x -= p.x.signum() * sideways * (0.30 + 0.08 * crease);
        p.y += (lengthwise + sideways) * (0.065 + 0.16 * crease);
        v.pos = pose.transform_point3(p).to_array();
        let mark = lengthwise.max(sideways);
        if mark > 0.25 {
            let n = local.transform_vector3(Vec3::from_array(v.normal));
            v.normal = pose
                .transform_vector3((n + vec3(0.32, -0.18, 0.35) * (mark * crease)).normalize_or(n))
                .to_array();
            if v.kind == PAINT && crease > 1.25 - mark * 1.9 {
                v.color = col(if crease > 0.70 { 0x6b6864 } else { 0x292b2d }).to_array();
                v.kind = 0.;
            } else if mark > 0.56 && (v.kind == LIGHT || v.kind == GLASS) {
                v.color = col(0x343940).to_array();
                v.kind = 0.;
            }
        }
    }
}
pub fn hood(m: &mut Mesh, color: u32) {
    shell(
        m,
        80,
        30,
        |u, v| {
            let t = u * 2. - 1.;
            let bulge = (-((t.abs() - 0.76) * 10.).powi(2)).exp();
            vec3(
                t * (1.02 - 0.12 * v * v),
                0.84 - 0.197 * v * v + 0.058 * bulge + 0.018 * (1. - t * t),
                -0.82 - 1.44 * v,
            )
        },
        |u, _| {
            if ((u * 2. - 1.).abs() - 0.69).abs() < 0.011 {
                (0., 0x151419)
            } else {
                (PAINT, color)
            }
        },
    );
}
