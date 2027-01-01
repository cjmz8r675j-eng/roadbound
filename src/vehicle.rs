//! Selectable road-car classes built as a coupe design family. Every body uses
//! the coupe's sculpted hull, full-width front and rear light bars, tinted lamp
//! housings, diffuser, exhausts, plate and mirrors, but each class supplies its
//! own roofline, tail, glazing layout and load area so the silhouettes read as
//! genuinely different vehicles rather than scaled coupes.
use crate::{
    coupe::{self, Spec},
    garage::Vehicle,
    mesh::*,
    sim::Car as SimCar,
};
use glam::*;

const SEDAN: Spec = Spec {
    side: [
        vec3(-2.30, 0.785, 0.566),
        vec3(-2.18, 0.907, 0.675),
        vec3(-1.85, 0.977, 0.760),
        vec3(-1.39, 1.010, 0.858),
        vec3(-0.90, 0.980, 0.845),
        vec3(-0.23, 0.955, 0.860),
        vec3(0.15, 0.950, 0.870),
        vec3(0.56, 0.975, 0.885),
        vec3(0.88, 1.015, 0.920),
        vec3(1.21, 1.050, 0.965),
        vec3(1.53, 1.062, 0.965),
        vec3(1.78, 1.045, 0.940),
        vec3(2.028, 1.010, 0.925),
        vec3(2.198, 0.970, 0.930),
    ],
    top: [
        vec3(0.590, 0.600, 0.),
        vec3(0.680, 0.670, 0.),
        vec3(0.749, 0.715, 0.),
        vec3(0.805, 0.746, 0.),
        vec3(0.874, 0.801, 0.),
        vec3(1.310, 0.660, 0.),
        vec3(1.400, 0.665, 0.),
        vec3(1.410, 0.670, 0.),
        vec3(1.385, 0.680, 0.),
        vec3(1.260, 0.700, 0.),
        vec3(1.075, 0.745, 0.),
        vec3(1.015, 0.775, 0.),
        vec3(1.000, 0.800, 0.),
        vec3(1.000, 0.800, 0.),
    ],
    back: (8.15, 10.55),
    windshield: (4.04, 5.18),
    wind_a: 3.0,
    window: (4.05, 8.45),
    pillar: (6.55, 6.76),
    back_a: 2.9,
    rear_glass: Some((0.59, 0.77)),
    bed: None,
    lip: true,
    rear: Vec3::new(1.004, 1.055, 0.),
};

const HATCHBACK: Spec = Spec {
    side: [
        vec3(-2.30, 0.785, 0.566),
        vec3(-2.18, 0.907, 0.675),
        vec3(-1.85, 0.977, 0.760),
        vec3(-1.39, 1.005, 0.850),
        vec3(-0.90, 0.975, 0.840),
        vec3(-0.23, 0.950, 0.850),
        vec3(0.15, 0.945, 0.860),
        vec3(0.56, 0.970, 0.875),
        vec3(0.88, 1.010, 0.900),
        vec3(1.21, 1.040, 0.945),
        vec3(1.36, 1.035, 0.950),
        vec3(1.60, 1.020, 0.950),
        vec3(1.81, 0.990, 0.945),
        vec3(1.95, 0.945, 0.945),
    ],
    top: [
        vec3(0.590, 0.600, 0.),
        vec3(0.680, 0.670, 0.),
        vec3(0.749, 0.715, 0.),
        vec3(0.805, 0.746, 0.),
        vec3(0.874, 0.801, 0.),
        vec3(1.360, 0.660, 0.),
        vec3(1.440, 0.665, 0.),
        vec3(1.450, 0.670, 0.),
        vec3(1.430, 0.675, 0.),
        vec3(1.385, 0.700, 0.),
        vec3(1.290, 0.735, 0.),
        vec3(1.130, 0.780, 0.),
        vec3(1.020, 0.800, 0.),
        vec3(0.985, 0.800, 0.),
    ],
    back: (8.9, 11.55),
    windshield: (4.04, 5.18),
    wind_a: 3.0,
    window: (4.05, 9.10),
    pillar: (6.40, 6.62),
    back_a: 2.86,
    rear_glass: Some((0.55, 0.78)),
    bed: None,
    lip: false,
    rear: Vec3::new(0.978, 1.037, -0.248),
};

const WAGON: Spec = Spec {
    side: [
        vec3(-2.30, 0.785, 0.566),
        vec3(-2.18, 0.907, 0.675),
        vec3(-1.85, 0.977, 0.760),
        vec3(-1.39, 1.010, 0.860),
        vec3(-0.90, 0.985, 0.850),
        vec3(-0.23, 0.960, 0.865),
        vec3(0.15, 0.955, 0.875),
        vec3(0.56, 0.980, 0.890),
        vec3(0.88, 1.020, 0.925),
        vec3(1.21, 1.055, 0.970),
        vec3(1.50, 1.060, 0.970),
        vec3(1.80, 1.055, 0.965),
        vec3(2.10, 1.030, 0.955),
        vec3(2.30, 0.975, 0.945),
    ],
    top: [
        vec3(0.590, 0.600, 0.),
        vec3(0.680, 0.670, 0.),
        vec3(0.749, 0.715, 0.),
        vec3(0.805, 0.746, 0.),
        vec3(0.874, 0.801, 0.),
        vec3(1.350, 0.660, 0.),
        vec3(1.430, 0.665, 0.),
        vec3(1.440, 0.670, 0.),
        vec3(1.430, 0.675, 0.),
        vec3(1.415, 0.690, 0.),
        vec3(1.400, 0.720, 0.),
        vec3(1.370, 0.770, 0.),
        vec3(1.190, 0.800, 0.),
        vec3(1.010, 0.805, 0.),
    ],
    back: (10.55, 12.85),
    windshield: (4.04, 5.18),
    wind_a: 3.0,
    window: (4.05, 10.45),
    pillar: (6.50, 6.72),
    back_a: 2.88,
    rear_glass: Some((0.58, 0.78)),
    bed: None,
    lip: false,
    rear: Vec3::new(1.009, 1.067, 0.102),
};

const SUV: Spec = Spec {
    side: [
        vec3(-2.30, 0.790, 0.575),
        vec3(-2.18, 0.925, 0.688),
        vec3(-1.85, 1.010, 0.788),
        vec3(-1.39, 1.050, 0.888),
        vec3(-0.90, 1.025, 0.895),
        vec3(-0.23, 1.000, 0.910),
        vec3(0.15, 0.995, 0.920),
        vec3(0.56, 1.020, 0.935),
        vec3(0.88, 1.055, 0.960),
        vec3(1.21, 1.080, 0.985),
        vec3(1.53, 1.080, 0.985),
        vec3(1.78, 1.055, 0.972),
        vec3(2.028, 1.015, 0.962),
        vec3(2.198, 0.985, 0.958),
    ],
    top: [
        vec3(0.610, 0.600, 0.),
        vec3(0.725, 0.670, 0.),
        vec3(0.820, 0.715, 0.),
        vec3(0.930, 0.746, 0.),
        vec3(0.920, 0.801, 0.),
        vec3(1.620, 0.690, 0.),
        vec3(1.730, 0.700, 0.),
        vec3(1.740, 0.705, 0.),
        vec3(1.720, 0.705, 0.),
        vec3(1.700, 0.700, 0.),
        vec3(1.700, 0.720, 0.),
        vec3(1.630, 0.780, 0.),
        vec3(1.380, 0.810, 0.),
        vec3(1.080, 0.820, 0.),
    ],
    back: (10.75, 12.95),
    windshield: (4.04, 5.28),
    wind_a: 3.0,
    window: (4.05, 10.50),
    pillar: (6.55, 6.78),
    back_a: 2.92,
    rear_glass: Some((0.56, 0.78)),
    bed: None,
    lip: false,
    rear: Vec3::new(1.020, 1.153, 0.),
};

const MINIVAN: Spec = Spec {
    side: [
        vec3(-2.30, 0.800, 0.585),
        vec3(-2.18, 0.940, 0.700),
        vec3(-1.85, 1.030, 0.800),
        vec3(-1.39, 1.065, 0.895),
        vec3(-0.90, 1.050, 0.905),
        vec3(-0.23, 1.030, 0.920),
        vec3(0.15, 1.025, 0.930),
        vec3(0.56, 1.045, 0.940),
        vec3(0.88, 1.075, 0.960),
        vec3(1.21, 1.090, 0.980),
        vec3(1.53, 1.080, 0.975),
        vec3(1.78, 1.060, 0.965),
        vec3(2.12, 1.030, 0.960),
        vec3(2.36, 0.995, 0.955),
    ],
    top: [
        vec3(0.630, 0.600, 0.),
        vec3(0.760, 0.675, 0.),
        vec3(0.865, 0.725, 0.),
        vec3(0.935, 0.760, 0.),
        vec3(1.030, 0.820, 0.),
        vec3(1.520, 0.700, 0.),
        vec3(1.680, 0.705, 0.),
        vec3(1.700, 0.705, 0.),
        vec3(1.690, 0.700, 0.),
        vec3(1.670, 0.690, 0.),
        vec3(1.620, 0.710, 0.),
        vec3(1.560, 0.770, 0.),
        vec3(1.300, 0.820, 0.),
        vec3(1.070, 0.830, 0.),
    ],
    back: (10.75, 12.93),
    windshield: (3.70, 5.15),
    wind_a: 3.0,
    window: (3.95, 10.55),
    pillar: (5.90, 6.15),
    back_a: 2.92,
    rear_glass: Some((0.55, 0.78)),
    bed: None,
    lip: false,
    rear: Vec3::new(1.030, 1.141, 0.162),
};

const PICKUP: Spec = Spec {
    side: [
        vec3(-2.30, 0.790, 0.575),
        vec3(-2.18, 0.925, 0.688),
        vec3(-1.85, 1.010, 0.788),
        vec3(-1.39, 1.050, 0.888),
        vec3(-0.90, 1.025, 0.895),
        vec3(-0.23, 1.000, 0.910),
        vec3(0.15, 0.995, 0.920),
        vec3(0.56, 1.020, 0.935),
        vec3(0.88, 1.040, 0.955),
        vec3(1.21, 1.055, 0.965),
        vec3(1.53, 1.060, 0.975),
        vec3(1.78, 1.060, 0.980),
        vec3(2.12, 1.055, 0.985),
        vec3(2.42, 1.035, 0.985),
    ],
    top: [
        vec3(0.610, 0.600, 0.),
        vec3(0.725, 0.670, 0.),
        vec3(0.820, 0.715, 0.),
        vec3(0.930, 0.746, 0.),
        vec3(0.920, 0.801, 0.),
        vec3(1.480, 0.690, 0.),
        vec3(1.600, 0.705, 0.),
        vec3(1.610, 0.710, 0.),
        vec3(1.600, 0.700, 0.),
        vec3(1.060, 0.840, 0.),
        vec3(1.040, 0.850, 0.),
        vec3(1.040, 0.850, 0.),
        vec3(1.040, 0.850, 0.),
        vec3(1.040, 0.850, 0.),
    ],
    back: (7.95, 8.92),
    windshield: (4.04, 5.18),
    wind_a: 3.0,
    window: (4.05, 7.15),
    pillar: (5.78, 6.00),
    back_a: 2.88,
    // Solid tailgate: the full-width coupe light bar now spans a truck bed.
    rear_glass: None,
    bed: Some((9.05, 12.70)),
    lip: false,
    rear: Vec3::new(1.071, 1.104, 0.222),
};

const ROADSTER: Spec = Spec {
    side: [
        vec3(-2.30, 0.770, 0.530),
        vec3(-2.18, 0.890, 0.640),
        vec3(-1.85, 0.965, 0.730),
        vec3(-1.39, 0.995, 0.820),
        vec3(-0.90, 0.975, 0.815),
        vec3(-0.23, 0.955, 0.825),
        vec3(0.15, 0.950, 0.835),
        vec3(0.56, 0.975, 0.850),
        vec3(0.88, 1.000, 0.870),
        vec3(1.21, 1.030, 0.900),
        vec3(1.53, 1.045, 0.910),
        vec3(1.78, 1.040, 0.910),
        vec3(2.028, 1.010, 0.900),
        vec3(2.198, 0.970, 0.900),
    ],
    top: [
        vec3(0.560, 0.590, 0.),
        vec3(0.650, 0.660, 0.),
        vec3(0.715, 0.700, 0.),
        vec3(0.775, 0.735, 0.),
        vec3(0.845, 0.790, 0.),
        vec3(1.100, 0.700, 0.),
        vec3(0.990, 0.800, 0.),
        vec3(0.950, 0.830, 0.),
        vec3(0.935, 0.830, 0.),
        vec3(0.930, 0.830, 0.),
        vec3(0.935, 0.830, 0.),
        vec3(0.945, 0.820, 0.),
        vec3(0.955, 0.810, 0.),
        vec3(0.965, 0.800, 0.),
    ],
    back: (0., 0.),
    windshield: (4.05, 5.12),
    wind_a: 2.92,
    window: (4.05, 4.72),
    pillar: (0., 0.),
    back_a: 0.,
    rear_glass: None,
    bed: None,
    lip: false,
    rear: Vec3::new(1.004, 1.012, 0.),
};

fn spec(kind: Vehicle) -> Option<&'static Spec> {
    match kind.base() {
        Vehicle::Coupe => Some(&coupe::COUPE),
        Vehicle::Sedan => Some(&SEDAN),
        Vehicle::Hatchback => Some(&HATCHBACK),
        Vehicle::Wagon => Some(&WAGON),
        Vehicle::Suv => Some(&SUV),
        Vehicle::Minivan => Some(&MINIVAN),
        Vehicle::Pickup => Some(&PICKUP),
        Vehicle::Roadster => Some(&ROADSTER),
        Vehicle::Custom(_) => None,
    }
}

fn add_details(m: &mut Mesh, pose: Mat4, kind: Vehicle, paint: u32) {
    let Some(s) = spec(kind) else { return };
    m.model = pose;
    let base = kind.base();
    if base == Vehicle::Coupe {
        return;
    }
    match base {
        Vehicle::Wagon | Vehicle::Suv | Vehicle::Minivan => {
            // Flush roof rails and two crossbars, in dark satin aluminium.
            let roof = match base {
                Vehicle::Wagon => 1.432,
                Vehicle::Suv => 1.732,
                _ => 1.692,
            };
            let x = s.side[7].y * 0.58;
            let (z0, z1) = (s.side[5].x + 0.10, s.side[11].x + 0.30);
            m.kind = METAL;
            for side in [-1., 1.] {
                m.beam(
                    vec3(side * x, roof - 0.012, z0),
                    vec3(side * x * 0.97, roof - 0.012, z1),
                    0.034,
                    0.025,
                    0x59636c,
                );
            }
            for z in [s.side[6].x, s.side[9].x] {
                m.beam(
                    vec3(-x, roof + 0.012, z),
                    vec3(x, roof + 0.012, z),
                    0.026,
                    0.018,
                    0x424b53,
                );
            }
        }
        _ => {}
    }
    match base {
        Vehicle::Suv | Vehicle::Pickup => {
            // Rugged lower cladding and fender lips shared by the high-riding
            // and load-carrying members of the family.
            m.kind = DARK;
            for side in [-1., 1.] {
                let x = side * (s.side[5].y - 0.01);
                m.beam(
                    vec3(x, 0.225, -0.98),
                    vec3(x * 0.985, 0.225, 0.98),
                    0.055,
                    0.085,
                    0x1d2329,
                );
                m.beam(
                    vec3(x * 0.965, 0.235, -2.02),
                    vec3(x, 0.235, -1.83),
                    0.050,
                    0.075,
                    0x1d2329,
                );
                m.beam(
                    vec3(x, 0.235, 1.83),
                    vec3(x * 1.01, 0.235, s.side[13].x - 0.04),
                    0.050,
                    0.075,
                    0x1d2329,
                );
            }
        }
        _ => {}
    }
    if base == Vehicle::Pickup {
        // Painted bed rails, a satin tailgate cap and a recessed handle.
        let (z0, z1, top) = (s.side[8].x + 0.34, s.side[13].x, s.top[13].x + 0.014);
        for side in [-1., 1.] {
            m.kind = PAINT;
            let x = side * (s.side[13].y - 0.115);
            m.beam(
                vec3(x, top, z0),
                vec3(x * 1.005, top, z1),
                0.070,
                0.042,
                paint,
            );
            m.kind = DARK;
            m.beam(
                vec3(x - side * 0.052, top - 0.030, z0 + 0.02),
                vec3(x - side * 0.052, top - 0.030, z1 - 0.02),
                0.016,
                0.020,
                0x181d22,
            );
        }
        m.kind = PAINT;
        m.beam(
            vec3(-(s.side[13].y - 0.115), top, z1 + 0.012),
            vec3(s.side[13].y - 0.115, top, z1 + 0.012),
            0.075,
            0.040,
            paint,
        );
        m.kind = DARK;
        let y = 0.14 + (0.875 - 0.14) * s.rear.y;
        m.beam(
            vec3(-0.30, y, s.rear.z + 2.272),
            vec3(0.30, y, s.rear.z + 2.272),
            0.050,
            0.022,
            0x15181c,
        );
    }
    if base == Vehicle::Hatchback {
        // Roof-edge spoiler that carries the coupe's rear lip over the hatch.
        let (y, z) = (s.top[12].x + 0.045, s.side[13].x + 0.035);
        m.kind = PAINT;
        m.beam(vec3(-0.79, y, z), vec3(0.79, y, z), 0.080, 0.030, paint);
        m.kind = DARK;
        m.beam(
            vec3(-0.74, y - 0.026, z + 0.004),
            vec3(0.74, y - 0.026, z + 0.004),
            0.060,
            0.014,
            0x14171b,
        );
    }
    if base == Vehicle::Roadster {
        // Low double-bubble deck with two headrest fairings and roll hoops.
        for side in [-1., 1.] {
            let x = side * 0.35;
            m.kind = LIGHT;
            m.beam(
                vec3(x, 0.925, 0.72),
                vec3(x, 1.070, 0.68),
                0.036,
                0.036,
                0x8d989f,
            );
            m.beam(
                vec3(x - 0.105, 0.925, 0.73),
                vec3(x - 0.060, 1.040, 0.69),
                0.026,
                0.026,
                0x8d989f,
            );
            m.beam(
                vec3(x + 0.105, 0.925, 0.73),
                vec3(x + 0.060, 1.040, 0.69),
                0.026,
                0.026,
                0x8d989f,
            );
            m.kind = PAINT;
            m.beam(
                vec3(x, 0.905, 0.94),
                vec3(x, 1.005, 0.70),
                0.19,
                0.15,
                paint,
            );
            m.kind = LEATHER;
            m.beam(
                vec3(x, 0.902, 0.94),
                vec3(x, 1.012, 0.705),
                0.13,
                0.10,
                0x272d35,
            );
        }
        m.kind = DARK;
        m.beam(
            vec3(-0.42, 0.905, 0.44),
            vec3(0.42, 0.905, 0.44),
            0.035,
            0.03,
            0x171b20,
        );
    }
    m.model = Mat4::IDENTITY;
    m.kind = 0.;
}

pub fn hood(m: &mut Mesh, kind: Vehicle, paint: u32) {
    let _ = kind;
    crate::coupe::hood(m, paint);
}

pub fn draw_traffic(m: &mut Mesh, pose: Mat4, car: SimCar, distance_fade: f32) {
    let first = m.vs.len();
    let Some(s) = spec(car.body_style) else {
        return;
    };
    coupe::traffic_shell(m, pose, car, s);
    add_details(m, pose, car.body_style, car.paint);
    if car.taxi {
        m.model = pose;
        m.kind = DARK;
        let roof = s.top.iter().map(|p| p.x).fold(0f32, f32::max);
        m.block(
            vec3(0., roof + 0.045, 0.10),
            vec3(0.44, 0.07, 0.18),
            0x141b23,
        );
        m.kind = LIGHT;
        m.block(
            vec3(0., roof + 0.10, 0.10),
            vec3(0.36, 0.065, 0.14),
            0xffd16a,
        );
        m.kind = DARK;
        for side in [-1., 1.] {
            for j in 0..14 {
                for row in 0..2 {
                    if (j + row) % 2 == 0 {
                        m.block(
                            vec3(
                                side * (s.side[7].y + 0.009),
                                0.65 + row as f32 * 0.052,
                                -0.45 + j as f32 * 0.075,
                            ),
                            vec3(0.018, 0.05, 0.073),
                            0x131922,
                        );
                    }
                }
            }
        }
    }
    // Fade distant traffic into the scene's aerial perspective before the
    // renderer's final visibility cutoff, preventing visible spawn/pop edges.
    let fog = col(0x929995);
    for vertex in &mut m.vs[first..] {
        let color = Vec3::from_array(vertex.color);
        vertex.color = color.lerp(fog, distance_fade.clamp(0., 1.)).to_array();
    }
    m.model = Mat4::IDENTITY;
    m.kind = 0.;
    coupe::deform(&mut m.vs[first..], pose, &car);
}

/// Low-cost ray proxies retain each traffic class's roof and load-area size.
pub fn traffic_proxy(kind: Vehicle) -> (Vec3, Vec3) {
    let s = spec(kind).unwrap_or(&coupe::COUPE);
    let width = s.side.iter().map(|v| v.y).fold(0f32, f32::max);
    let roof = s.top.iter().map(|v| v.x).fold(0f32, f32::max);
    let length = s.side[0].x.abs().max(s.side[13].x.abs());
    let (z, half_length, roof_width) = match kind {
        Vehicle::Pickup => (-0.55, 0.85, 0.79),
        Vehicle::Minivan => (0.15, 1.65, 0.84),
        Vehicle::Suv | Vehicle::Wagon => (0.20, 1.43, 0.80),
        Vehicle::Hatchback => (0.20, 1.15, 0.77),
        Vehicle::Roadster => (-0.55, 0.10, 0.70),
        _ => (0.10, 0.85, 0.74),
    };
    (vec3(width, roof, length), vec3(z, half_length, roof_width))
}

pub fn draw(m: &mut Mesh, pose: Mat4, car: SimCar, kind: Vehicle, paint: u32, braking: bool) {
    if let Vehicle::Custom(i) = kind {
        if let Some(import) = crate::custom_car::cars().get(i) {
            crate::custom_car::draw(m, import, pose, paint);
        }
        return;
    }
    let Some(s) = spec(kind) else { return };
    if kind == Vehicle::Coupe {
        coupe::draw(m, pose, car, paint, braking);
    } else {
        coupe::draw_spec(m, pose, car, paint, braking, s);
    }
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
    fn soft_crashes_deform_every_body_but_keep_wheels_rigid() {
        for kind in Vehicle::ALL {
            let mut car = SimCar::default();
            car.body_style = kind;
            let bounds = traffic_proxy(kind).0;
            car.structure
                .impact(vec3(-0.8, 0.55, -bounds.z), Vec3::Z, 30., bounds);
            for _ in 0..180 {
                car.structure.step(crate::sim::DT);
            }
            let mut mesh = Mesh::default();
            draw(&mut mesh, Mat4::IDENTITY, car, kind, 0xd12319, false);
            let before = mesh.vs.clone();
            coupe::deform(&mut mesh.vs, Mat4::IDENTITY, &car);
            assert!(
                before
                    .iter()
                    .zip(&mesh.vs)
                    .any(|(a, b)| Vec3::from(a.pos).distance(Vec3::from(b.pos)) > 0.02),
                "{kind:?}"
            );
            assert!(
                mesh.vs
                    .iter()
                    .all(|v| v.pos.iter().chain(v.normal.iter()).all(|n| n.is_finite()))
            );
            for wheel in 0..4 {
                let tag = RIGID_WHEEL_TAG - wheel as f32;
                let mut displacement = None;
                for (a, b) in before.iter().zip(&mesh.vs).filter(|(a, _)| a.uv[1] == tag) {
                    let delta = Vec3::from(b.pos) - Vec3::from(a.pos);
                    if let Some(previous) = displacement {
                        assert!(delta.distance(previous) < 1e-5, "wheel stretched: {kind:?}");
                    } else {
                        displacement = Some(delta);
                    }
                }
                assert!(displacement.is_some());
            }
        }
    }
    #[test]
    fn traffic_reflections_keep_class_proportions() {
        let (coupe, _) = traffic_proxy(Vehicle::Coupe);
        let (van, van_cabin) = traffic_proxy(Vehicle::Minivan);
        let (truck, truck_cabin) = traffic_proxy(Vehicle::Pickup);
        assert!(van.y > coupe.y && truck.z > coupe.z);
        assert!(van_cabin.y > truck_cabin.y);
    }
    #[test]
    fn traffic_keeps_distinct_body_geometry_and_taxi_equipment() {
        let mut counts = Vec::new();
        for body_style in Vehicle::ALL {
            let mut mesh = Mesh::default();
            let mut car = SimCar::default();
            car.body_style = body_style;
            car.paint = 0xffc52b;
            draw_traffic(&mut mesh, Mat4::IDENTITY, car, 0.);
            assert!(!mesh.vs.is_empty());
            assert!(mesh.vs.iter().all(|v| v.pos.iter().all(|x| x.is_finite())));
            counts.push(mesh.vs.len());
        }
        assert!(counts.windows(2).any(|p| p[0] != p[1]));
        let mut taxi = Mesh::default();
        let mut car = SimCar::default();
        car.body_style = Vehicle::Sedan;
        car.taxi = true;
        car.paint = 0xffc52b;
        draw_traffic(&mut taxi, Mat4::IDENTITY, car, 0.);
        assert!(taxi.vs.len() > counts[1]);
    }
    #[test]
    fn distant_traffic_colors_fade_toward_aerial_perspective() {
        let mut car = SimCar::default();
        car.body_style = Vehicle::Coupe;
        car.paint = 0xd62238;
        let mut near = Mesh::default();
        let mut far = Mesh::default();
        draw_traffic(&mut near, Mat4::IDENTITY, car, 0.);
        draw_traffic(&mut far, Mat4::IDENTITY, car, 1.);
        assert_eq!(near.vs.len(), far.vs.len());
        assert!(near.vs.iter().zip(&far.vs).any(|(a, b)| a.color != b.color));
        let fog = col(0x929995).to_array();
        assert!(far.vs.iter().all(|v| v.color == fog));
    }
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
    #[test]
    fn every_body_family_shares_the_full_width_light_bar() {
        // Each class must carry real red LED geometry across most of its width,
        // not just the coupe's scaled shell.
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
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for v in &mesh.vs {
                if v.kind == LIGHT && v.color[0] > 0.6 && v.color[1] < 0.35 && v.pos[2] > 1.5 {
                    lo = lo.min(v.pos[0]);
                    hi = hi.max(v.pos[0]);
                }
            }
            assert!(
                hi - lo > 1.5,
                "{:?} lacks the family tail-light bar",
                kind.label()
            );
        }
    }
}
