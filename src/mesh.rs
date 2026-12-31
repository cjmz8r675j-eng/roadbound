use glam::*;
pub fn xyz(v: Vec2, y: f32) -> Vec3 {
    vec3(v.x, y, v.y)
}
pub fn flat(v: Vec3) -> Vec2 {
    vec2(v.x, v.z)
}
pub fn right(d: Vec2) -> Vec2 {
    vec2(-d.y, d.x)
}
pub fn fwd(yaw: f32) -> Vec2 {
    vec2(yaw.sin(), -yaw.cos())
}
pub fn angle(d: Vec2) -> f32 {
    d.x.atan2(-d.y)
}
pub fn col(c: u32) -> Vec3 {
    vec3(
        (c >> 16 & 255) as f32,
        (c >> 8 & 255) as f32,
        (c & 255) as f32,
    ) / 255.
}
pub struct Rng(pub u32);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn pick(&mut self, l: &[u32]) -> u32 {
        l[(self.f() * l.len() as f32) as usize]
    }
}
pub const GROUND: f32 = 1.;
pub const ASPHALT: f32 = 2.;
pub const WATER: f32 = 3.;
pub const LIGHT: f32 = 4.;
pub const GLASS: f32 = 5.;
pub const PAINT: f32 = 6.;
pub const STRIPE: f32 = 7.;
pub const DARK: f32 = 8.;
pub const LEAVES: f32 = 9.;
pub const METAL: f32 = 10.;
pub const WOOD: f32 = 11.;
pub const WALL: f32 = 12.;
pub const GRAVEL: f32 = 13.;
pub const LEATHER: f32 = 15.;
pub const SCREEN: f32 = 16.;
pub const LANDUSE: f32 = 17.;
pub const FACADE: f32 = 18.;
pub const RIBBON: f32 = 19.;
pub const ROOF: f32 = 20.;
pub const AWNING: f32 = 22.;
pub const STONE: f32 = 23.;
pub const SKID: f32 = 24.;
pub const SMOKE: f32 = 25.;
pub const NEON: f32 = 26.;
pub const SPRAY: f32 = 27.;
pub const HOUSE: f32 = 28.;
/// Dynamic wheel vertices use an otherwise-unused UV channel to identify
/// rigid wheel assemblies attached to deforming chassis mounts (four IDs).
pub const RIGID_WHEEL_TAG: f32 = -400.;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub kind: f32,
    pub uv: [f32; 2],
}
#[derive(Default)]
pub struct Mesh {
    pub vs: Vec<Vertex>,
    pub kind: f32,
    pub model: Mat4,
}
impl Mesh {
    pub fn place(&mut self, p: Vec3, yaw: f32) {
        self.model = Mat4::from_translation(p) * Mat4::from_rotation_y(-yaw);
    }
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: u32) {
        let n = self
            .model
            .transform_vector3((b - a).cross(c - a))
            .normalize_or_zero();
        let color = col(color).to_array();
        for p in [a, b, c] {
            self.vs.push(Vertex {
                pos: self.model.transform_point3(p).to_array(),
                normal: n.to_array(),
                color,
                kind: self.kind,
                uv: [0.; 2],
            });
        }
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: u32) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }
    pub fn map_quad(&mut self, u0: f32, u1: f32, v0: f32, v1: f32) {
        let len = self.vs.len();
        let uv = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
        for (v, i) in self.vs[len - 6..].iter_mut().zip([0, 1, 2, 0, 2, 3]) {
            v.uv = uv[i];
        }
    }
    pub fn block(&mut self, p: Vec3, s: Vec3, c: u32) {
        self.taper(p, s, 1., c);
    }
    pub fn taper(&mut self, p: Vec3, s: Vec3, k: f32, c: u32) {
        let d = s * 0.5;
        let ring = |y: f32, r: f32| {
            [
                vec3(-r, y, -r),
                vec3(r, y, -r),
                vec3(r, y, r),
                vec3(-r, y, r),
            ]
            .map(|v| p + v * d)
        };
        let b = ring(-1., 1.);
        let t = ring(1., k);
        self.quad(t[0], t[3], t[2], t[1], c);
        self.quad(b[0], b[1], b[2], b[3], c);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(b[i], t[i], t[j], b[j], c);
        }
    }
    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32, h: f32, c: u32) {
        let t = self.model;
        let v = b - a;
        let u = Vec3::Y.cross(v).normalize_or(Vec3::X);
        let up = v.normalize_or_zero().cross(u);
        self.model *= Mat4::from_translation((a + b) * 0.5)
            * Mat4::from_mat3(Mat3::from_cols(u, up, v.normalize_or_zero()));
        self.block(Vec3::ZERO, vec3(w, h, v.length()), c);
        self.model = t;
    }
    /// Camera-facing smoke puff. The normal channel carries the billboard
    /// corner coordinates (x, y) and opacity; `uv.x` carries the puff seed.
    pub fn puff(
        &mut self,
        center: Vec3,
        right: Vec3,
        up: Vec3,
        size: f32,
        color: u32,
        alpha: f32,
        seed: f32,
    ) {
        let c = col(color).to_array();
        let corners = [
            (-1., -1.),
            (1., -1.),
            (1., 1.),
            (-1., -1.),
            (1., 1.),
            (-1., 1.),
        ];
        for (sx, sy) in corners {
            self.vs.push(Vertex {
                pos: (center + right * (sx * size) + up * (sy * size)).to_array(),
                normal: [sx, sy, alpha],
                color: c,
                kind: self.kind,
                uv: [seed, 0.],
            });
        }
    }
    pub fn cone(&mut self, p: Vec3, r: f32, top: f32, h: f32, sides: usize, c: u32) {
        let ring = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / sides as f32;
            vec3(a.cos(), 0., a.sin())
        };
        for i in 0..sides {
            let a = ring(i);
            let b = ring(i + 1);
            let t = p + Vec3::Y * h;
            self.tri(p + a * r, t + a * top, p + b * r, c);
            if top > 0. {
                self.tri(p + b * r, t + a * top, t + b * top, c);
                self.tri(t, t + b * top, t + a * top, c)
            }
        }
    }
    pub fn disc(&mut self, p: Vec3, r: f32, len: f32, c: u32) {
        let old = self.model;
        self.model *=
            Mat4::from_translation(p) * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        self.cone(-Vec3::Y * len * 0.5, r, r, len, 20, c);
        self.model *= Mat4::from_rotation_z(std::f32::consts::PI);
        self.cone(Vec3::Y * len * 0.5, r, r, 0., 20, c);
        self.model = old;
    }
}
