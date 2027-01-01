//! Detailed residential kit. City placements preserve rectangular footprints;
//! Azure Pass uses the same construction with varied dimensions and finishes.
use crate::mesh::*;
use glam::*;

pub fn draw(m: &mut Mesh, pose: Mat4, size: Vec3, wall: u32, roof: u32) {
    let root = pose * Mat4::from_scale(vec3(size.x / 9., 1., size.z / 7.));
    let eaves = size.y * 0.74;
    m.model = root;
    m.kind = STONE;
    m.block(vec3(0., 0.12, 0.), vec3(9.2, 0.24, 7.2), 0x8c8a80);
    m.kind = HOUSE;
    m.block(
        vec3(0., (eaves + 0.18) * 0.5, 0.),
        vec3(9., eaves - 0.18, 7.),
        wall,
    );
    for side in [-1., 1.] {
        m.tri(
            vec3(-4.5, eaves, side * 3.5),
            vec3(4.5, eaves, side * 3.5),
            vec3(0., size.y, side * 3.5),
            wall,
        );
    }
    m.kind = ROOF;
    for side in [-1., 1.] {
        m.quad(
            vec3(0., size.y + 0.05, -3.95),
            vec3(side * 5., eaves - 0.12, -3.95),
            vec3(side * 5., eaves - 0.12, 3.95),
            vec3(0., size.y + 0.05, 3.95),
            roof,
        );
        m.map_quad(0., 5., 0., 7.9);
        m.kind = WOOD;
        m.beam(
            vec3(side * 5., eaves - 0.14, -3.98),
            vec3(side * 5., eaves - 0.14, 3.98),
            0.14,
            0.18,
            0x534b43,
        );
        m.kind = METAL;
        m.beam(
            vec3(side * 4.96, eaves - 0.28, -3.95),
            vec3(side * 4.96, eaves - 0.28, 3.95),
            0.10,
            0.09,
            0x596264,
        );
        m.beam(
            vec3(side * 4.58, eaves - 0.28, -3.45),
            vec3(side * 4.58, 0.20, -3.45),
            0.06,
            0.06,
            0x596264,
        );
        m.kind = ROOF;
    }
    let levels: &[f32] = if eaves > 4.8 {
        &[1.55, eaves - 1.35]
    } else {
        &[1.55]
    };
    for &y in levels {
        for side in [-1., 1.] {
            for x in [-2.7, 2.7] {
                m.model = root
                    * Mat4::from_translation(vec3(x, y, side * 3.53))
                    * Mat4::from_rotation_y(if side < 0. { std::f32::consts::PI } else { 0. });
                window(m);
            }
            for z in [-1.7, 1.7] {
                m.model = root
                    * Mat4::from_translation(vec3(side * 4.53, y, z))
                    * Mat4::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
                window(m);
            }
        }
    }
    m.model = root;
    m.kind = WOOD;
    m.block(vec3(0., 1.32, 3.56), vec3(1.42, 2.32, 0.14), 0xd6d0bd);
    m.block(vec3(0., 1.30, 3.65), vec3(1.16, 2.12, 0.06), 0x465953);
    m.kind = GLASS;
    m.block(vec3(0., 1.80, 3.69), vec3(0.74, 0.56, 0.018), 0x334c5c);
    m.kind = METAL;
    m.block(vec3(0.43, 1.22, 3.72), vec3(0.045, 0.17, 0.04), 0x9c9273);
    m.kind = STONE;
    for i in 0..3 {
        m.block(
            vec3(0., 0.06 + i as f32 * 0.07, 4.6 - i as f32 * 0.30),
            vec3(2.4, 0.12, 1.1),
            0xa5a397,
        );
    }
    m.kind = ROOF;
    m.block(vec3(0., 2.67, 4.05), vec3(2.9, 0.12, 1.6), roof);
    m.kind = WOOD;
    for side in [-1., 1.] {
        m.block(
            vec3(side * 1.20, 1.38, 4.60),
            vec3(0.10, 2.62, 0.10),
            0xd7ccba,
        );
    }
    m.kind = DARK;
    m.block(vec3(0.95, 2.04, 3.65), vec3(0.17, 0.32, 0.18), 0x303c40);
    m.kind = LIGHT;
    m.block(vec3(0.95, 2.04, 3.75), vec3(0.11, 0.22, 0.02), 0xf3cc8a);
    m.kind = STONE;
    m.block(
        vec3(-2.5, size.y - 0.1, -1.2),
        vec3(0.65, 1.7, 0.75),
        0x957e6c,
    );
    m.kind = METAL;
    m.block(
        vec3(-2.5, size.y + 0.80, -1.2),
        vec3(0.83, 0.10, 0.92),
        0x52595d,
    );
    m.kind = 0.;
    m.model = Mat4::IDENTITY;
}
/// Low- and mid-rise apartments use repeated floor plates, deeper openings,
/// balconies and a flat parapet instead of detached-home details.
pub fn draw_residential(m: &mut Mesh, pose: Mat4, size: Vec3, wall: u32, roof: u32) {
    let root = pose * Mat4::from_scale(vec3(size.x / 9., 1., size.z / 7.));
    let floors = ((size.y / 3.0).round() as usize).clamp(2, 7);
    let floor_h = size.y / floors as f32;
    m.model = root;
    m.kind = HOUSE;
    m.block(vec3(0., size.y * 0.5, 0.), vec3(9., size.y, 7.), wall);
    m.kind = STONE;
    m.block(vec3(0., 0.12, 0.), vec3(9.25, 0.24, 7.25), 0x928e84);
    for floor in 0..floors {
        let y = floor_h * (floor as f32 + 0.55);
        for side in [-1., 1.] {
            for x in [-3.1, -1.05, 1.05, 3.1] {
                m.model = root
                    * Mat4::from_translation(vec3(x, y, side * 3.53))
                    * Mat4::from_rotation_y(if side < 0. { std::f32::consts::PI } else { 0. });
                window(m);
            }
            if floor > 0 && size.x >= 8. {
                for x in [-2.1, 2.1] {
                    m.model =
                        root * Mat4::from_translation(vec3(x, y - floor_h * 0.37, side * 4.0));
                    m.kind = STONE;
                    m.block(vec3(0., 0., 0.), vec3(1.65, 0.12, 1.0), 0xb8b2a4);
                    m.kind = METAL;
                    for rail in [-0.42, 0.42] {
                        m.beam(
                            vec3(-0.78, 0.46, rail),
                            vec3(0.78, 0.46, rail),
                            0.045,
                            0.045,
                            0x5d625f,
                        );
                        for post in [-0.72, 0., 0.72] {
                            m.block(vec3(post, 0.22, rail), vec3(0.035, 0.45, 0.035), 0x626864);
                        }
                    }
                }
            }
            for z in [-1.8, 1.8] {
                m.model = root
                    * Mat4::from_translation(vec3(side * 4.53, y, z))
                    * Mat4::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
                window(m);
            }
        }
        if floor > 0 {
            m.model = root;
            m.kind = STONE;
            m.block(
                vec3(0., floor as f32 * floor_h, 0.),
                vec3(9.12, 0.10, 7.12),
                0xbab5a9,
            );
        }
    }
    m.model = root;
    m.kind = ROOF;
    m.block(vec3(0., size.y + 0.12, 0.), vec3(9.35, 0.24, 7.35), roof);
    m.kind = METAL;
    m.block(
        vec3(0., size.y + 0.27, 0.),
        vec3(9.05, 0.08, 7.05),
        0x666a6b,
    );
    m.kind = 0.;
    m.model = Mat4::IDENTITY;
}
fn window(m: &mut Mesh) {
    m.kind = WOOD;
    m.block(Vec3::ZERO, vec3(1.63, 1.70, 0.12), 0x514b43);
    m.kind = GLASS;
    m.block(vec3(0., 0., 0.075), vec3(1.36, 1.44, 0.02), 0x2d4659);
    m.kind = WOOD;
    for x in [-0.73, 0., 0.73] {
        m.block(vec3(x, 0., 0.10), vec3(0.055, 1.52, 0.045), 0xe1d8c7);
    }
    for y in [-0.76, 0., 0.76] {
        m.block(vec3(0., y, 0.10), vec3(1.50, 0.055, 0.045), 0xe1d8c7);
    }
    m.kind = STONE;
    m.block(vec3(0., -0.88, 0.13), vec3(1.84, 0.13, 0.34), 0xc7beaa);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn homes_have_real_roofs_windows_entries_and_finite_geometry() {
        let mut m = Mesh::default();
        draw(
            &mut m,
            Mat4::IDENTITY,
            vec3(9., 7.6, 7.),
            0xcbbf9f,
            0x665447,
        );
        for kind in [HOUSE, ROOF, GLASS, WOOD, METAL] {
            assert!(m.vs.iter().any(|v| v.kind == kind));
        }
        assert!(m.vs.iter().all(|v| v.pos.iter().all(|p| p.is_finite())));
        assert!(m.vs.iter().any(|v| v.pos[1] > 7.5));
    }

    #[test]
    fn apartment_blocks_have_multiple_floors_balconies_and_flat_roof() {
        let mut m = Mesh::default();
        draw_residential(
            &mut m,
            Mat4::IDENTITY,
            vec3(14., 15., 10.),
            0xcbbf9f,
            0x665447,
        );
        assert!(m.vs.iter().any(|v| v.kind == METAL));
        assert!(m.vs.iter().any(|v| v.kind == GLASS));
        assert!(m.vs.iter().all(|v| v.pos.iter().all(|p| p.is_finite())));
        assert!(m.vs.iter().map(|v| v.pos[1]).fold(0., f32::max) > 14.);
    }
}
