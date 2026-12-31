//! Bounded fixed-timestep crash debris, sparks, dust and wet tire spray.
use crate::{
    mesh::*,
    sim::{Car, DT},
    world::World,
};
use glam::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Spark,
    Debris,
    Dust,
    Spray,
}
pub struct Particle {
    pub position: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
    seed: f32,
    pub kind: Kind,
}
pub struct System {
    pub items: Vec<Particle>,
    rng: Rng,
    trail_acc: f32,
}
impl Default for System {
    fn default() -> Self {
        Self {
            items: vec![],
            rng: Rng(0x90ace17),
            trail_acc: 0.,
        }
    }
}
impl System {
    const LIMIT: usize = 512;
    fn push(&mut self, particle: Particle) {
        if self.items.len() >= Self::LIMIT {
            self.items.remove(0);
        }
        self.items.push(particle);
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.trail_acc = 0.;
    }
    pub fn step(&mut self, w: &World) {
        self.items.retain_mut(|p| {
            p.age += DT;
            if p.age >= p.life {
                return false;
            }
            let solid = matches!(p.kind, Kind::Spark | Kind::Debris);
            p.velocity.y -= if solid {
                9.81 * DT
            } else if p.kind == Kind::Spray {
                3. * DT
            } else {
                -0.3 * DT
            };
            p.velocity *= (-DT * if solid { 0.4 } else { 1.7 }).exp();
            p.position += p.velocity * DT;
            let floor = w.ground(flat(p.position)) + 0.13;
            if p.position.y < floor {
                p.position.y = floor;
                if solid {
                    p.velocity.y = p.velocity.y.abs() * 0.24;
                    p.velocity.x *= 0.78;
                    p.velocity.z *= 0.78;
                } else if p.kind == Kind::Spray {
                    return false;
                }
            }
            true
        });
    }
    pub fn crash(&mut self, w: &World, car: Car) {
        if car.hit_speed < 2.5 {
            return;
        }
        let at = car.pos - car.hit_normal * 1.4;
        let start = w.surface(at) + Vec3::Y * 0.45;
        let count = (car.hit_speed * 2.).clamp(12., 68.) as usize;
        for i in 0..count {
            let lateral = vec2(self.rng.range(-1., 1.), self.rng.range(-1., 1.))
                * car.hit_speed.min(22.)
                * 0.42;
            let v = fwd(car.yaw) * car.speed * 0.25 + lateral;
            let kind = if i % 4 == 0 {
                Kind::Debris
            } else {
                Kind::Spark
            };
            let life = if kind == Kind::Debris {
                self.rng.range(2.5, 5.)
            } else {
                self.rng.range(0.18, 0.8)
            };
            let size = if kind == Kind::Debris {
                self.rng.range(0.018, 0.065)
            } else {
                0.012
            };
            let particle = Particle {
                position: start,
                velocity: xyz(v, self.rng.range(0.6, 4.2)),
                age: 0.,
                life,
                size,
                seed: self.rng.f() * 40.,
                kind,
            };
            self.push(particle);
        }
    }
    pub fn trail(&mut self, w: &World, car: Car, wet: bool, offroad: bool) {
        if car.speed.abs() < 5. || (!wet && !offroad) {
            self.trail_acc = 0.;
            return;
        }
        self.trail_acc += DT * car.speed.abs().min(35.) * 2.2;
        while self.trail_acc >= 1. {
            self.trail_acc -= 1.;
            let direction = fwd(car.yaw);
            let side = if self.rng.f() < 0.5 { -1. } else { 1. };
            let at = car.pos - direction * 1.39 + right(direction) * side * 0.9;
            let kind = if offroad { Kind::Dust } else { Kind::Spray };
            let v =
                direction * car.speed * 0.16 + right(direction) * side * self.rng.range(0.1, 1.8);
            let particle = Particle {
                position: w.surface(at) + Vec3::Y * 0.12,
                velocity: xyz(v, self.rng.range(0.25, 0.9)),
                age: 0.,
                life: if offroad { 1.3 } else { 0.65 },
                size: if offroad { 0.22 } else { 0.11 },
                seed: self.rng.f() * 40.,
                kind,
            };
            self.push(particle);
        }
    }
    pub fn draw(&self, m: &mut Mesh, fx: &mut Mesh, eye: Vec3, center: Vec2) {
        m.model = Mat4::IDENTITY;
        fx.model = Mat4::IDENTITY;
        for p in &self.items {
            if flat(p.position).distance_squared(center) > 100. * 100. {
                continue;
            }
            let fade = 1. - p.age / p.life;
            match p.kind {
                Kind::Spark => {
                    m.kind = LIGHT;
                    m.beam(
                        p.position,
                        p.position - p.velocity * 0.022,
                        0.009 * fade,
                        0.009 * fade,
                        0xffb94d,
                    );
                }
                Kind::Debris => {
                    m.model = Mat4::from_translation(p.position)
                        * Mat4::from_rotation_y(p.seed + p.age * 7.)
                        * Mat4::from_rotation_x(p.seed + p.age * 4.);
                    m.kind = if p.seed.fract() > 0.5 { METAL } else { GLASS };
                    m.block(
                        Vec3::ZERO,
                        vec3(p.size, p.size * 0.3, p.size * 1.7),
                        0x78878d,
                    );
                    m.model = Mat4::IDENTITY;
                }
                Kind::Dust | Kind::Spray => {
                    let toward = (eye - p.position).normalize_or(Vec3::Z);
                    let side = Vec3::Y.cross(toward).normalize_or(Vec3::X);
                    let up = toward.cross(side).normalize_or(Vec3::Y);
                    fx.kind = if p.kind == Kind::Spray { SPRAY } else { SMOKE };
                    fx.puff(
                        p.position,
                        side,
                        up,
                        p.size * (1. + p.age * 2.),
                        if p.kind == Kind::Spray {
                            0xaec5d0
                        } else {
                            0xa3957f
                        },
                        fade * if p.kind == Kind::Spray { 0.18 } else { 0.28 },
                        p.seed,
                    );
                }
            }
        }
        m.kind = 0.;
        fx.kind = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crash_particles_are_bounded_and_expire() {
        let mut w = World::new("Particles", true);
        w.road("Road", &[vec2(0., 100.), vec2(0., -100.)], 10., true);
        let mut car = Car::default();
        car.hit_speed = 30.;
        car.hit_normal = Vec2::Y;
        let mut system = System::default();
        for _ in 0..30 {
            system.crash(&w, car);
        }
        assert_eq!(system.items.len(), System::LIMIT);
        assert!(system.items.iter().any(|p| p.kind == Kind::Debris));
        for _ in 0..720 {
            system.step(&w);
        }
        assert!(system.items.is_empty());
    }
    #[test]
    fn dry_asphalt_does_not_emit_water_spray() {
        let mut w = World::new("Particles", true);
        w.road("Road", &[vec2(0., 100.), vec2(0., -100.)], 10., true);
        let mut car = Car::default();
        car.speed = 20.;
        let mut system = System::default();
        for _ in 0..120 {
            system.trail(&w, car, false, false);
        }
        assert!(system.items.is_empty());
        for _ in 0..120 {
            system.trail(&w, car, true, false);
        }
        assert!(system.items.iter().all(|p| p.kind == Kind::Spray));
        assert!(!system.items.is_empty());
    }
}
