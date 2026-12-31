//! Chassis-local deformable structure: 30 mass nodes and 167 axial/shear beams.
//! Four solver substeps per 120 Hz driving tick. Over-yield beams acquire new
//! rest lengths; plastic node anchors retain the resulting crumpled shape.
use glam::*;

pub const NODES: usize = 30;
const BEAMS: usize = 167;
const SUBSTEPS: usize = 4;
const BOTTOM: f32 = 0.20;

const fn coordinates(i: usize) -> (usize, usize, usize) {
    (i % 3, (i / 3) % 2, i / 6)
}
const fn topology() -> [(usize, usize); BEAMS] {
    let mut links = [(0, 0); BEAMS];
    let mut count = 0;
    let mut a = 0;
    while a < NODES {
        let (ax, ay, az) = coordinates(a);
        let mut b = a + 1;
        while b < NODES {
            let (bx, by, bz) = coordinates(b);
            if ax.abs_diff(bx) <= 1 && ay.abs_diff(by) <= 1 && az.abs_diff(bz) <= 1 {
                links[count] = (a, b);
                count += 1;
            }
            b += 1;
        }
        a += 1;
    }
    assert!(count == BEAMS);
    links
}
const LINKS: [(usize, usize); BEAMS] = topology();

#[derive(Clone, Copy, Debug)]
pub struct SoftBody {
    /// Half width, roof height, half length, in the car's local frame.
    bounds: Vec3,
    offsets: [Vec3; NODES],
    velocities: [Vec3; NODES],
    plastic: [Vec3; NODES],
    rest_lengths: [f32; BEAMS],
    sleeping: bool,
    quiet_ticks: u16,
}
impl Default for SoftBody {
    fn default() -> Self {
        Self {
            bounds: Vec3::ZERO,
            offsets: [Vec3::ZERO; NODES],
            velocities: [Vec3::ZERO; NODES],
            plastic: [Vec3::ZERO; NODES],
            rest_lengths: [0.; BEAMS],
            sleeping: true,
            quiet_ticks: 0,
        }
    }
}
impl SoftBody {
    pub fn initialized(&self) -> bool {
        self.bounds.x > 0.
    }
    fn rest(&self, i: usize) -> Vec3 {
        let (x, y, z) = coordinates(i);
        vec3(
            (x as f32 - 1.) * self.bounds.x,
            BOTTOM + y as f32 * (self.bounds.y - BOTTOM),
            (z as f32 * 0.5 - 1.) * self.bounds.z,
        )
    }
    fn core(i: usize) -> bool {
        let (x, y, z) = coordinates(i);
        (x == 1 && (1..=3).contains(&z)) || (y == 1 && z == 2)
    }
    pub fn configure(&mut self, bounds: Vec3) {
        let bounds = bounds.max(vec3(0.5, 0.8, 1.));
        if self.bounds == bounds {
            return;
        }
        // Changing body style preserves normalized damage rather than putting
        // the old pickup's metre-sized deformation onto a short hatch.
        let scale = if self.initialized() {
            bounds / self.bounds
        } else {
            Vec3::ONE
        };
        self.bounds = bounds;
        for i in 0..NODES {
            self.offsets[i] *= scale;
            self.velocities[i] *= scale;
            self.plastic[i] *= scale;
        }
        for (k, &(a, b)) in LINKS.iter().enumerate() {
            self.rest_lengths[k] =
                (self.rest(b) + self.plastic[b] - self.rest(a) - self.plastic[a]).length();
        }
    }
    /// Distribute contact velocity around its actual local hit point, not
    /// uniformly over the whole front or side of the car.
    pub fn impact(&mut self, point: Vec3, direction: Vec3, closing: f32, bounds: Vec3) {
        if !closing.is_finite() || closing < 2.5 || !point.is_finite() || !direction.is_finite() {
            return;
        }
        self.configure(bounds);
        self.sleeping = false;
        self.quiet_ticks = 0;
        let direction = direction.normalize_or_zero();
        for i in 0..NODES {
            let delta = self.rest(i) + self.offsets[i] - point;
            // Surface sheet spans lower and upper nodes. Vertical attenuation
            // is broad enough that a bumper impact loads the roof rails too.
            let distance2 = (delta * vec3(1., 0.35, 0.75)).length_squared();
            let weight = (-distance2 / 0.75).exp();
            let rigidity = if Self::core(i) { 0.10 } else { 1. };
            self.velocities[i] += direction * closing.min(65.) * 1.5 * weight * rigidity;
        }
    }
    pub fn step(&mut self, dt: f32) {
        if !self.initialized() || self.sleeping || !dt.is_finite() || dt <= 0. {
            return;
        }
        let h = dt.min(1. / 60.) / SUBSTEPS as f32;
        for _ in 0..SUBSTEPS {
            let mut force = [Vec3::ZERO; NODES];
            let mut strain = [0f32; NODES];
            for (k, &(a, b)) in LINKS.iter().enumerate() {
                let initial = self.rest(b) - self.rest(a);
                let original = initial.length();
                let delta = initial + self.offsets[b] - self.offsets[a];
                let length = delta.length().max(0.001);
                let direction = delta / length;
                let rest = self.rest_lengths[k].max(0.001);
                let stretch = (length - rest) / rest;
                // Rails inside the passenger cell are stiff; a beam entering
                // the cell from a bumper still belongs to the crumple zone.
                let core = Self::core(a) && Self::core(b);
                let yield_strain = if core { 0.24 } else { 0.09 };
                if stretch.abs() > yield_strain {
                    // Plastic flow dissipates energy and records crushed beams.
                    let flow = (length - rest - stretch.signum() * rest * yield_strain) * 22. * h;
                    self.rest_lengths[k] = (rest + flow).clamp(original * 0.28, original * 1.4);
                    strain[a] = strain[a].max(stretch.abs());
                    strain[b] = strain[b].max(stretch.abs());
                }
                let stiffness = if core { 400. } else { 120. };
                let relative = (self.velocities[b] - self.velocities[a]).dot(direction);
                let load =
                    direction * ((length - self.rest_lengths[k]) * stiffness + relative * 3.8);
                force[a] += load;
                force[b] -= load;
            }
            for i in 0..NODES {
                let core = Self::core(i);
                if strain[i] > if core { 0.24 } else { 0.09 } {
                    let rate = if core { 3. } else { 18. };
                    self.plastic[i] = self.plastic[i].lerp(self.offsets[i], (rate * h).min(1.));
                }
                let anchor = if core { 360. } else { 24. };
                force[i] -= (self.offsets[i] - self.plastic[i]) * anchor;
                force[i] -= self.velocities[i] * 5.;
                self.velocities[i] = (self.velocities[i] + force[i] * h).clamp_length_max(35.);
                self.offsets[i] += self.velocities[i] * h;
                let limit = vec3(self.bounds.x * 0.55, 0.50, self.bounds.z * 0.42);
                let limited = self.offsets[i].clamp(-limit, limit);
                for axis in 0..3 {
                    if limited[axis] != self.offsets[i][axis] {
                        self.velocities[i][axis] = 0.;
                    }
                }
                self.offsets[i] = limited;
                self.plastic[i] = self.plastic[i].clamp(-limit, limit);
            }
        }
        let speed2 = self
            .velocities
            .iter()
            .map(|v| v.length_squared())
            .fold(0f32, f32::max);
        if speed2 < 0.000025 {
            self.quiet_ticks += 1;
        } else {
            self.quiet_ticks = 0;
        }
        if self.quiet_ticks >= 120 {
            self.sleeping = true;
            self.velocities.fill(Vec3::ZERO);
        }
    }
    /// Trilinear skinning and its analytic deformation gradient. Cofactors
    /// transform normals correctly through dents without rebuilding a mesh.
    pub fn deform(&self, point: Vec3, normal: Vec3) -> (Vec3, Vec3, f32) {
        if !self.initialized() {
            return (point, normal, 0.);
        }
        let raw = vec3(
            point.x / self.bounds.x + 1.,
            (point.y - BOTTOM) / (self.bounds.y - BOTTOM),
            (point.z / self.bounds.z + 1.) * 2.,
        );
        let q = raw.clamp(Vec3::ZERO, vec3(2., 1., 4.));
        let cell = [
            q.x.floor().min(1.) as usize,
            0usize,
            q.z.floor().min(3.) as usize,
        ];
        let t = q - vec3(cell[0] as f32, 0., cell[2] as f32);
        let scale = vec3(
            1. / self.bounds.x,
            1. / (self.bounds.y - BOTTOM),
            2. / self.bounds.z,
        );
        let mut offset = Vec3::ZERO;
        let mut gradient = [Vec3::ZERO; 3];
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    let bits = [x, y, z];
                    let mut w = Vec3::ZERO;
                    for a in 0..3 {
                        w[a] = if bits[a] == 1 { t[a] } else { 1. - t[a] };
                    }
                    let i = (cell[2] + z) * 6 + y * 3 + cell[0] + x;
                    let d = self.offsets[i];
                    offset += d * w.x * w.y * w.z;
                    for axis in 0..3 {
                        if raw[axis] < 0. || raw[axis] > [2., 1., 4.][axis] {
                            continue;
                        }
                        let sign = if bits[axis] == 1 { 1. } else { -1. };
                        gradient[axis] +=
                            d * sign * scale[axis] * w[(axis + 1) % 3] * w[(axis + 2) % 3];
                    }
                }
            }
        }
        let a = Vec3::X + gradient[0];
        let b = Vec3::Y + gradient[1];
        let c = Vec3::Z + gradient[2];
        let transformed = (b.cross(c) * normal.x + c.cross(a) * normal.y + a.cross(b) * normal.z)
            .normalize_or(normal);
        let strain = gradient
            .iter()
            .map(|g| g.length_squared())
            .sum::<f32>()
            .sqrt();
        (point + offset, transformed, strain)
    }
    pub fn displacement(&self, point: Vec3) -> Vec3 {
        self.deform(point, Vec3::Y).0 - point
    }
    pub fn difference(&self, previous: &Self) -> f32 {
        if self.bounds != previous.bounds {
            return f32::MAX;
        }
        self.offsets
            .iter()
            .zip(previous.offsets.iter())
            .map(|(a, b)| a.distance(*b))
            .fold(0f32, f32::max)
    }
    pub fn node(&self, i: usize) -> Vec3 {
        self.rest(i) + self.offsets[i]
    }
    pub fn interpolate(&self, previous: &Self, t: f32) -> Self {
        if !self.initialized() || previous.bounds != self.bounds {
            return *self;
        }
        let mut result = *self;
        for i in 0..NODES {
            result.offsets[i] = previous.offsets[i].lerp(self.offsets[i], t);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subyield_motion_rebounds_without_acquiring_a_permanent_dent() {
        let mut body = SoftBody::default();
        body.configure(vec3(1., 1.5, 2.3));
        body.sleeping = false;
        body.velocities[0] = Vec3::Z * 0.10;
        for _ in 0..600 {
            body.step(1. / 120.);
        }
        assert!(body.offsets.iter().all(|p| p.length() < 0.001));
        assert!(body.plastic.iter().all(|p| p.length() < 0.00001));
    }
    fn hit(speed: f32, point: Vec3) -> SoftBody {
        let mut body = SoftBody::default();
        body.impact(point, Vec3::Z, speed, vec3(1., 1.5, 2.3));
        for _ in 0..480 {
            body.step(1. / 120.);
        }
        body
    }
    #[test]
    fn front_impact_crumples_locally_and_retains_permanent_damage() {
        let mut body = hit(28., vec3(-0.8, 0.55, -2.3));
        let front = body.displacement(vec3(-0.8, 0.6, -2.3)).length();
        let rear = body.displacement(vec3(0.8, 0.6, 2.3)).length();
        assert!(front > 0.045, "front barely crumpled: {front}");
        assert!(
            front > rear * 2.,
            "impact was not localized: {front}, {rear}"
        );
        for _ in 0..1200 {
            body.step(1. / 120.);
        }
        assert!(body.displacement(vec3(-0.8, 0.6, -2.3)).length() > 0.04);
    }
    #[test]
    fn stronger_impacts_cause_more_permanent_crushing() {
        let point = vec3(0., 0.5, -2.3);
        let light = hit(5., point).displacement(point).length();
        let heavy = hit(35., point).displacement(point).length();
        assert!(heavy > light + 0.04, "{heavy} vs {light}");
    }
    #[test]
    fn repeated_extreme_hits_stay_finite_and_bounded() {
        let mut body = SoftBody::default();
        for k in 0..12 {
            body.impact(
                vec3(1., 0.6, -2.3),
                vec3(-1., 0.2, 1.),
                200.,
                vec3(1., 1.5, 2.3),
            );
            for _ in 0..60 {
                body.step(1. / 120.);
            }
            for i in 0..NODES {
                assert!(body.node(i).is_finite(), "hit {k}");
            }
        }
        for i in 0..NODES {
            assert!(body.offsets[i].length() < 1.3);
        }
        let (p, n, _) = body.deform(vec3(1., 0.7, -2.), Vec3::X);
        assert!(p.is_finite() && n.is_finite() && (n.length() - 1.).abs() < 1e-4);
    }
    #[test]
    fn undamaged_skin_and_repair_are_exactly_unchanged() {
        let body = SoftBody::default();
        let point = vec3(0.7, 0.9, 1.);
        assert_eq!(body.deform(point, Vec3::X), (point, Vec3::X, 0.));
        let mut damaged = hit(25., vec3(0., 0.6, -2.3));
        assert!(damaged.initialized());
        damaged = SoftBody::default();
        assert!(!damaged.initialized());
    }
}
