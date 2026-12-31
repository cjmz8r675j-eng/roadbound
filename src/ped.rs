//! Sidewalk pedestrians. Each walker is a road id and an arc-length `s`
//! offset, advanced every simulation tick and drawn as a small animated
//! low-poly figure with swinging limbs when near the camera.
use crate::{mesh::*, world::*};
use glam::*;

#[derive(Clone, Copy)]
pub struct Ped {
    pub path: Option<usize>,
    pub road: usize,
    pub s: f32,
    pub dir: f32,
    pub side: f32,
    pub speed: f32,
    pub phase: f32,
    pub seed: u32,
    pub len: f32,
}

const TOPS: [u32; 12] = [
    0xb83a36, 0x2f5f9e, 0x3d7a5a, 0xd6a23e, 0x6b4c8a, 0xe3ddd0, 0x2e3238, 0xb85c38, 0x4d8fa8,
    0xcf6f8c, 0x7f9160, 0x9b3f5a,
];
const PANTS: [u32; 7] = [
    0x252a34, 0x374862, 0x1f2328, 0x5a5044, 0x3b3e45, 0x6a788a, 0x2e2e33,
];
const SKIN: [u32; 6] = [0xf0c8a0, 0xd9a477, 0xb87d55, 0x8a5a3b, 0xf3d3b5, 0x6f4a34];
const HAIR: [u32; 7] = [
    0x1a1614, 0x3a2a1e, 0x6b4a2a, 0x9a7a45, 0x2b2b30, 0xb0a48e, 0x7a3b1e,
];
const BAGS: [u32; 4] = [0x23262b, 0x5c3b2a, 0x31465c, 0x8a7b57];

fn rand(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed >> 8) as f32) / 16777216.
}
fn shade(c: u32, f: f32) -> u32 {
    let s = |v: u32| -> u32 { ((v as f32 * f).round().clamp(0., 255.)) as u32 };
    (s(c >> 16 & 255) << 16) | (s(c >> 8 & 255) << 8) | s(c & 255)
}

/// Build the walker list for a world. Cities get a dense crowd on sidewalks
/// near the spawn road plus people scattered over the wider street network;
/// Azure Pass gets walkers through the villages along the main route.
pub fn spawn(w: &World) -> Vec<Ped> {
    let mut out = Vec::new();
    let mut rng = Rng(0x71ed5);
    let mut seed = 0x9e3779b9u32;
    if w.city {
        let cands: Vec<_> = w
            .road_candidates(w.start, 18.)
            .into_iter()
            .filter(|(road, _, _)| !w.is_freeway(*road))
            .collect();
        let near = w.near(w.start).0;
        let s0 = near.start + (w.start - near.a).dot(near.dir());
        for (idx, &(road, _dist, len)) in cands.iter().take(74).enumerate() {
            let count = if idx == 0 {
                11
            } else if idx < 4 {
                5
            } else if idx < 14 {
                3
            } else if idx < 42 {
                1
            } else if rng.f() < 0.5 {
                1
            } else {
                0
            };
            for j in 0..count {
                let s = if idx == 0 && j < 7 {
                    s0 + [-18., 5., 12., 21., 30., 43., 62.][j]
                } else {
                    rng.range(0., len)
                };
                out.push(Ped {
                    path: None,
                    road,
                    s: s.rem_euclid(len),
                    dir: if rng.f() < 0.5 { 1. } else { -1. },
                    side: if rng.f() < 0.5 { 1. } else { -1. },
                    speed: rng.range(1.05, 1.65),
                    phase: rng.range(0., std::f32::consts::TAU),
                    seed,
                    len,
                });
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            }
        }
    } else {
        let step = 7.3f32;
        let n = (w.route_len / step) as i32;
        for i in 0..n {
            let s = i as f32 * step + 2.;
            let (p, _) = w.along(s);
            let village = (72.0..340.).contains(&s)
                || (p.x > 375. && p.x < 760.)
                || (p.y > -420. && p.x > 980.);
            if village && !(485.0..560.0).contains(&s) && rng.f() < 0.72 {
                out.push(Ped {
                    path: None,
                    road: 0,
                    s,
                    dir: if i % 3 == 0 { 1. } else { -1. },
                    side: if i % 2 == 0 { 1. } else { -1. },
                    speed: rng.range(1.1, 1.6),
                    phase: rng.range(0., std::f32::consts::TAU),
                    seed,
                    len: w.route_len,
                });
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            }
        }
    }
    for (path, points) in w.walk_paths.iter().enumerate() {
        let len: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        if len < 10. {
            continue;
        }
        for j in 0..((len / 7.).ceil() as usize).clamp(3, 36) {
            out.push(Ped {
                path: Some(path),
                road: 0,
                s: rng.range(0., len),
                dir: if j % 2 == 0 { 1. } else { -1. },
                side: if j % 3 == 0 { -1. } else { 1. },
                speed: rng.range(0.75, 1.5),
                phase: rng.range(0., 6.28),
                seed,
                len,
            });
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        }
    }
    out.retain(|p| {
        p.position(w).is_some_and(|(at, _)| {
            let (s, _, gap) = w.near(at);
            gap > s.width * 0.5 + 0.25 && !w.is_freeway(s.road)
        })
    });
    out
}

impl Ped {
    pub fn position(&self, w: &World) -> Option<(Vec2, Vec2)> {
        if let Some(path) = self.path {
            let points = w.walk_paths.get(path)?;
            let mut s = self.s.clamp(0., self.len - 0.001);
            for pair in points.windows(2) {
                let d = pair[1] - pair[0];
                let len = d.length();
                if len < 0.001 {
                    continue;
                }
                if s <= len {
                    let direction = d / len;
                    return Some((
                        pair[0] + direction * s + right(direction) * self.side * 0.38,
                        direction * self.dir,
                    ));
                }
                s -= len;
            }
            None
        } else {
            w.lane_at(self.road, self.s).map(|(p, d, width)| {
                (
                    p + right(d) * self.side * (width * 0.5 + 0.97),
                    d * self.dir,
                )
            })
        }
    }
    pub fn step(&mut self, dt: f32) {
        if self.len <= 0. {
            return;
        }
        self.phase += self.speed * dt * 5.1;
        self.s += self.dir * self.speed * dt;
        if self.s > self.len {
            self.s = (2. * self.len - self.s).max(0.);
            self.dir = -1.;
        } else if self.s < 0. {
            self.s = -self.s;
            self.dir = 1.;
        }
    }
}

pub fn draw(m: &mut Mesh, w: &World, p: &Ped) {
    let Some((pos, v)) = p.position(w) else {
        return;
    };
    let gy = w.ground(pos) + 0.073;
    let yaw = angle(v);
    let mut seed = p.seed ^ 0x51ed270b;
    let pick =
        |seed: &mut u32, n: usize| -> usize { ((rand(seed) * n as f32) as usize).min(n - 1) };
    let top = TOPS[pick(&mut seed, TOPS.len())];
    let pants = PANTS[pick(&mut seed, PANTS.len())];
    let skin = SKIN[pick(&mut seed, SKIN.len())];
    let hair = HAIR[pick(&mut seed, HAIR.len())];
    let shoes = if rand(&mut seed) < 0.5 {
        0x17181c
    } else {
        0x3a2f28
    };
    let female = rand(&mut seed) < 0.46;
    let skirt = female && rand(&mut seed) < 0.6;
    let jacket = rand(&mut seed) < 0.48;
    let backpack = rand(&mut seed) < 0.24;
    let long_hair = female && rand(&mut seed) < 0.72;
    let height = 0.93 + rand(&mut seed) * 0.14;

    let root = Mat4::from_translation(xyz(pos, gy))
        * Mat4::from_rotation_y(-yaw)
        * Mat4::from_scale(Vec3::splat(height));
    let swing = p.phase.sin() * 0.56;
    let turn = |pivot: Vec3, ang: f32| -> Mat4 {
        Mat4::from_translation(pivot) * Mat4::from_rotation_x(ang) * Mat4::from_translation(-pivot)
    };
    m.kind = 0.;

    // Legs and shoes, swinging about each hip.
    for s in [-1f32, 1.] {
        let ang = swing * if s < 0. { 1. } else { -1. };
        m.model = root * turn(vec3(s * 0.105, 0.89, 0.), ang);
        m.block(vec3(s * 0.105, 0.49, 0.), vec3(0.155, 0.86, 0.19), pants);
        m.block(
            vec3(s * 0.105, 0.055, -0.045),
            vec3(0.17, 0.11, 0.30),
            shoes,
        );
    }

    // Hips: trousers, or a flared skirt for some outfits.
    m.model = root;
    if skirt {
        m.taper(
            vec3(0., 0.86, 0.),
            vec3(0.42, 0.38, 0.28),
            0.82,
            shade(top, 0.88),
        );
    } else {
        m.block(vec3(0., 0.90, 0.), vec3(0.40, 0.20, 0.25), pants);
    }

    // Torso / coat / shoulders.
    m.taper(
        vec3(0., 1.20, 0.),
        vec3(0.43, 0.60, 0.255),
        if female { 1.06 } else { 1.13 },
        top,
    );
    if jacket {
        // Open jacket over a contrasting shirt.
        let inner = if seed & 1 == 0 { 0xe4dfd4 } else { 0x1b1d22 };
        m.block(vec3(0., 1.27, -0.132), vec3(0.105, 0.46, 0.02), inner);
        m.block(
            vec3(-0.14, 1.22, -0.138),
            vec3(0.115, 0.56, 0.025),
            shade(top, 0.82),
        );
        m.block(
            vec3(0.14, 1.22, -0.138),
            vec3(0.115, 0.56, 0.025),
            shade(top, 0.82),
        );
    }
    if backpack {
        let bag = BAGS[pick(&mut seed, BAGS.len())];
        m.block(vec3(0., 1.21, 0.19), vec3(0.32, 0.42, 0.16), bag);
        m.block(
            vec3(0., 1.35, 0.285),
            vec3(0.20, 0.14, 0.035),
            shade(bag, 1.25),
        );
    }

    // Arms swing opposite the same-side leg; sleeves and hands.
    for s in [-1f32, 1.] {
        let ang = -swing * 0.66 * if s < 0. { 1. } else { -1. };
        m.model = root * turn(vec3(s * 0.255, 1.46, 0.), ang);
        m.block(
            vec3(s * 0.268, 1.19, 0.),
            vec3(0.118, 0.56, 0.135),
            shade(top, 0.88),
        );
        m.block(
            vec3(s * 0.268, 0.855, -0.008),
            vec3(0.105, 0.115, 0.12),
            skin,
        );
    }

    // Neck, head, hair.
    m.model = root;
    m.block(
        vec3(0., 1.505, 0.),
        vec3(0.11, 0.09, 0.11),
        shade(skin, 0.9),
    );
    m.taper(
        vec3(0., 1.655, -0.01),
        vec3(0.205, 0.235, 0.215),
        0.88,
        skin,
    );
    m.block(vec3(0., 1.768, 0.006), vec3(0.222, 0.075, 0.236), hair);
    m.block(vec3(0., 1.665, 0.098), vec3(0.224, 0.21, 0.055), hair);
    if long_hair {
        m.block(vec3(0., 1.49, 0.125), vec3(0.20, 0.24, 0.065), hair);
    }
    m.model = Mat4::IDENTITY;
    m.kind = 0.;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beach_crowds_follow_their_own_paths_and_turn_at_the_ends() {
        let w = coast();
        let crowd = spawn(&w);
        let mut beach: Vec<_> = crowd.into_iter().filter(|p| p.path.is_some()).collect();
        assert!(beach.len() >= 12);
        for p in &mut beach {
            for _ in 0..2000 {
                p.step(0.1);
            }
            assert!((0. ..=p.len).contains(&p.s));
            let (at, direction) = p.position(&w).unwrap();
            assert!(at.is_finite() && direction.is_finite());
            assert!(w.near(at).2 > 6.);
        }
    }
}
