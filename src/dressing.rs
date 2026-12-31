//! Reusable street-furniture kits. These are simulated scene dressing, not
//! claims about the location of real-world bus stops or shops.
use crate::{mesh::*, world::World};
use glam::*;

fn bench(m: &mut Mesh) {
    for x in [-0.65, 0.65] {
        m.kind = METAL;
        m.block(vec3(x, 0.25, 0.), vec3(0.07, 0.5, 0.55), 0x35434a);
    }
    m.kind = WOOD;
    for i in 0..5 {
        m.block(
            vec3(0., 0.49, -0.24 + i as f32 * 0.115),
            vec3(1.72, 0.055, 0.09),
            0x80634b,
        );
    }
    for i in 0..3 {
        m.block(
            vec3(0., 0.66 + i as f32 * 0.13, 0.27),
            vec3(1.72, 0.09, 0.045),
            0x95755a,
        );
    }
}

fn shelter(m: &mut Mesh) {
    m.kind = METAL;
    for x in [-1.35, 1.35] {
        m.block(vec3(x, 1.28, 0.42), vec3(0.065, 2.56, 0.065), 0x46545e);
    }
    m.block(vec3(0., 2.55, 0.), vec3(3.1, 0.12, 1.45), 0x39454e);
    m.kind = GLASS;
    m.block(vec3(0., 1.35, 0.46), vec3(2.72, 2.2, 0.018), 0x526a73);
    m.kind = METAL;
    m.block(vec3(1.6, 1.25, -0.38), vec3(0.055, 2.5, 0.055), 0x53616c);
    m.block(vec3(1.6, 2.30, -0.38), vec3(0.4, 0.4, 0.07), 0x357797);
    bench(m);
}

fn kiosk(m: &mut Mesh, id: usize) {
    m.kind = METAL;
    m.block(vec3(0., 1.3, 0.), vec3(0.75, 2.6, 0.32), 0x242f3b);
    m.kind = DARK;
    m.block(vec3(0., 1.55, -0.17), vec3(0.63, 1.65, 0.025), 0x0b1420);
    m.kind = NEON;
    let color = if id % 2 == 0 { 0x28ddea } else { 0xf156b1 };
    for x in [-0.31, 0.31] {
        m.block(vec3(x, 1.55, -0.19), vec3(0.018, 1.62, 0.015), color);
    }
    for y in [0.74, 2.36] {
        m.block(vec3(0., y, -0.19), vec3(0.64, 0.018, 0.015), color);
    }
    for j in 0..5 {
        m.block(
            vec3(0., 1.15 + j as f32 * 0.17, -0.19),
            vec3(0.40 - j as f32 * 0.045, 0.035, 0.015),
            color,
        );
    }
}

pub fn streets(w: &mut World) {
    // Pick spaced road positions, not every subdivided ribbon segment.
    let roads: Vec<_> = w
        .road_candidates(w.start, 65.)
        .into_iter()
        .filter(|(road, _, _)| !w.is_freeway(*road))
        .take(if w.city { 52 } else { 1 })
        .collect();
    for (id, (road, _, len)) in roads.into_iter().enumerate() {
        let count = ((len / 65.) as usize).clamp(1, 10);
        for i in 0..count {
            let s = (i as f32 + 0.5) * len / count as f32;
            let Some((base, d, width)) = w.lane_at(road, s) else {
                continue;
            };
            let pos = base + right(d) * (width * 0.5 + 2.);
            let (near, _, gap) = w.near(pos);
            if gap < near.width * 0.5 + 1.2 || w.wall_contact(pos).is_some() {
                continue;
            }
            let ground = w.ground(pos);
            let slope = (ground - w.ground(pos + d * 2.)).abs();
            if slope > 0.6 {
                continue;
            }
            let m = w.mesh(pos);
            m.place(
                xyz(pos, ground + 0.10),
                angle(d) + std::f32::consts::FRAC_PI_2,
            );
            if kit_kind(id, i) == 0 {
                shelter(m);
            } else if (id + i) % 3 == 0 {
                kiosk(m, id);
            } else {
                bench(m);
            }
            // Waste bin, slatted housing and lid.
            m.kind = METAL;
            m.block(vec3(2.0, 0.48, 0.1), vec3(0.44, 0.86, 0.44), 0x354b49);
            m.kind = DARK;
            m.block(vec3(2.0, 0.94, 0.1), vec3(0.47, 0.07, 0.47), 0x152327);
            for j in 0..6 {
                m.block(
                    vec3(1.82 + j as f32 * 0.071, 0.47, -0.126),
                    vec3(0.012, 0.65, 0.008),
                    0x1b2c2e,
                );
            }
            m.kind = METAL;
            m.beam(
                vec3(-2.0, 0., 0.2),
                vec3(-2.0, 5.8, 0.2),
                0.065,
                0.065,
                0x394953,
            );
            m.beam(
                vec3(-2.0, 5.8, 0.2),
                vec3(-2.0, 5.8, -1.1),
                0.055,
                0.055,
                0x394953,
            );
            m.block(vec3(-2.0, 5.8, -1.1), vec3(0.32, 0.1, 0.6), 0x28353d);
            m.kind = LIGHT;
            m.block(vec3(-2.0, 5.74, -1.1), vec3(0.26, 0.015, 0.48), 0xffd7a3);
            m.model = Mat4::IDENTITY;
            m.kind = 0.;
            // Keep collision proxies off the roadway and out of walking lanes.
            w.solids.push((pos, 0.75));
        }
    }
    let paths = w.walk_paths.clone();
    for path in paths {
        for (i, pair) in path.windows(2).enumerate().step_by(9) {
            let d = (pair[1] - pair[0]).normalize_or(Vec2::Y);
            let p = pair[0] + right(d) * 2.3;
            if w.wall_contact(p).is_some() {
                continue;
            }
            let height = w.ground(p);
            let m = w.mesh(p);
            m.place(xyz(p, height + 0.08), angle(d));
            bench(m);
            // Beach shade canopy kit: pole, fabric ribs and alternating panels.
            m.kind = METAL;
            m.beam(vec3(2., 0., 0.), vec3(2., 2.4, 0.), 0.035, 0.035, 0xb1a591);
            m.kind = AWNING;
            for j in 0..10 {
                let a = j as f32 * std::f32::consts::TAU / 10.;
                let b = (j + 1) as f32 * std::f32::consts::TAU / 10.;
                m.tri(
                    vec3(2., 2.5, 0.),
                    vec3(2. + a.cos(), 2.15, a.sin()),
                    vec3(2. + b.cos(), 2.15, b.sin()),
                    if (i + j) % 2 == 0 { 0xe6caa1 } else { 0x4c929a },
                );
            }
            m.kind = 0.;
            m.model = Mat4::IDENTITY;
        }
    }
}
fn kit_kind(id: usize, i: usize) -> usize {
    (id * 3 + i) % 7
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn furniture_kits_build_finite_geometry() {
        let mut mesh = Mesh::default();
        mesh.model = Mat4::IDENTITY;
        bench(&mut mesh);
        shelter(&mut mesh);
        kiosk(&mut mesh, 1);
        assert!(mesh.vs.len() > 1000);
        assert!(mesh.vs.iter().all(|v| v.pos.iter().all(|x| x.is_finite())));
        assert!(mesh.vs.iter().any(|v| v.kind == NEON));
    }
}
