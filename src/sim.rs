use crate::{garage::Vehicle, mesh::*, wheel::Gate, world::*};
use glam::*;
use std::f32::consts::*;
pub const DT: f32 = 1. / 120.;
#[derive(Default, Clone, Copy, Debug)]
pub struct Input {
    pub steer: f32,
    pub gas: f32,
    pub brake: f32,
    pub hand: bool,
    pub keys: bool,
    pub direction_keys: bool,
    pub gate: Option<Gate>,
    pub clutch: f32,
    pub five_speed: bool,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Car {
    pub traffic_id: usize,
    /// Stable traffic identity, independent of player selection and distance.
    pub body_style: Vehicle,
    pub paint: u32,
    pub taxi: bool,
    pub braking: bool,
    /// -1 left, +1 right, 0 off (traffic lane-change lamps).
    pub indicator: i8,
    pub pos: Vec2,
    pub yaw: f32,
    pub speed: f32,
    pub turn: f32,
    pub rev: bool,
    pub distance: f32,
    pub spin: f32,
    pub lean: f32,
    pub pitch: f32,
    pub heave: f32,
    heave_velocity: f32,
    roll_velocity: f32,
    pitch_velocity: f32,
    /// Per-wheel vertical travel: left/right front, left/right rear.
    pub wheel_travel: Vec4,
    pub impact_velocity: Vec2,
    pub collision_spin: f32,
    pub hit_speed: f32,
    pub hit_normal: Vec2,
    pub rate: f32,
    pub slip: f32,
    /// Burnout intensity 0..1 (gas and brake held together at low speed).
    pub burnout: f32,
    pub damage: f32,
    /// Front, rear, left, and right body damage.
    pub dents: Vec4,
    pub structure: crate::softbody::SoftBody,
    impact_cooldown: f32,
    /// Extra rear-wheel spin angle (radians) while the tires are smoking.
    pub wheelspin: f32,
    gear_index: usize,
    shift: f32,
    gearbox_drag: f32,
    load: f32,
    pub manual: bool,
    pub neutral: bool,
    clutch: f32,
    five_speed: bool,
    reverse_hold: f32,
}
/// One tire-smoke puff drifting up and back from the rear wheels.
#[derive(Clone, Copy)]
pub struct Smoke {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub seed: f32,
    pub engine: bool,
}
/// One short stretch of rubber laid down by a spinning rear tire.
#[derive(Clone, Copy)]
pub struct Skid {
    pub a: Vec3,
    pub b: Vec3,
    pub born: f32,
    /// Tone jitter 0..1.
    pub seed: f32,
}
pub fn diff(a: f32, b: f32) -> f32 {
    (a - b + PI).rem_euclid(TAU) - PI
}
impl Car {
    pub fn driving_input(&self, mut input: Input) -> Input {
        if input.direction_keys
            && input.gate.is_none()
            && !input.hand
            && !(input.gas > 0. && input.brake > 0.)
            && self.rev
        {
            if input.brake > 0. && input.gas == 0. {
                input.gas = input.brake;
                input.brake = 0.;
            } else if input.gas > 0. && self.speed.abs() >= 0.2 {
                input.brake = input.gas;
                input.gas = 0.;
            }
        }
        input
    }
    fn keyboard_direction(&mut self, input: &mut Input) {
        if !input.direction_keys
            || input.gate.is_some()
            || input.hand
            || (input.gas > 0. && input.brake > 0.)
        {
            self.reverse_hold = 0.;
            return;
        }
        if input.brake > 0. && input.gas == 0. {
            if !self.rev {
                if self.speed.abs() < 0.2 {
                    self.reverse_hold += DT;
                } else {
                    self.reverse_hold = 0.;
                }
                if self.reverse_hold >= 0.35 {
                    self.rev = true;
                }
            }
        } else if input.gas > 0. && self.rev {
            if self.speed.abs() < 0.2 {
                self.rev = false;
                self.reverse_hold = 0.;
            }
        } else {
            self.reverse_hold = 0.;
        }
        *input = self.driving_input(*input);
    }
    fn support(&self, direction: Vec2) -> f32 {
        let f = fwd(self.yaw);
        let r = right(f);
        if self.structure.initialized() {
            (0..crate::softbody::NODES)
                .map(|i| {
                    let p = self.structure.node(i);
                    (r * p.x - f * p.z).dot(direction)
                })
                .fold(0.2, f32::max)
        } else {
            let half = half_size(self.body_style);
            half.y * direction.dot(f).abs() + half.x * direction.dot(r).abs()
        }
    }
    fn impact(&mut self, normal: Vec2, closing: f32) {
        let radius = self.support(-normal);
        self.impact_at(normal, closing, -normal * radius);
    }
    fn impact_at(&mut self, normal: Vec2, closing: f32, point: Vec2) {
        if closing < 2.5 || self.impact_cooldown > 0. {
            return;
        }
        let severity = ((closing - 1.8) / 32.).powf(1.18).clamp(0.015, 0.75);
        let f = fwd(self.yaw);
        let end = -normal.dot(f);
        let side = -normal.dot(right(f));
        self.dents = (self.dents
            + severity * 1.8 * vec4(end.max(0.), (-end).max(0.), (-side).max(0.), side.max(0.)))
        .min(Vec4::ONE);
        self.damage = (self.damage + severity).min(1.);
        self.hit_speed = closing;
        self.hit_normal = normal;
        self.heave_velocity += (closing * 0.018).min(0.5);
        self.pitch_velocity += end * severity * 0.8;
        self.roll_velocity += side * severity * 0.8;
        let local_hit = vec3(point.dot(right(f)), 0.55, -point.dot(f));
        let local_normal = vec3(normal.dot(right(f)), 0., -normal.dot(f));
        let (bounds, _) = crate::vehicle::traffic_proxy(self.body_style);
        self.structure
            .impact(local_hit, local_normal, closing, bounds);
        self.impact_cooldown = 0.25;
    }
    fn velocity(self) -> Vec2 {
        fwd(self.yaw) * self.speed + self.impact_velocity
    }
    fn impulse(&mut self, delta: Vec2, lever: Vec2) {
        let direction = fwd(self.yaw);
        let velocity = self.velocity() + delta;
        self.speed = velocity.dot(direction);
        self.impact_velocity = velocity - direction * self.speed;
        self.collision_spin += (lever.perp_dot(delta) * 0.12).clamp(-2., 2.);
    }
    fn static_contact(&mut self, normal: Vec2, lever: Vec2) {
        let closing = -self.velocity().dot(normal);
        if closing > 0. {
            self.impact_at(normal, closing, lever - normal * 1.05);
            // Plastic crumple zones absorb normal kinetic energy; tangential
            // motion is preserved. Harder impacts have less elastic rebound.
            let restitution = 0.08 * (-closing / 18.).exp();
            self.impulse(normal * closing * (1. + restitution), lever);
        }
    }
    pub fn spawn(w: &World, p: Vec2) -> Self {
        let (s, q, _) = w.near(p);
        Self {
            pos: q + right(s.dir()) * s.width * 0.218,
            yaw: angle(s.dir()),
            ..Default::default()
        }
    }
    pub fn gear(self) -> usize {
        if self.rev { 1 } else { self.gear_index + 1 }
    }
    pub fn engine_load(self) -> f32 {
        self.load
    }
    pub fn toggle_automatic_reverse(&mut self) -> bool {
        self.select_gate(None, 0., false);
        self.rev = !self.rev;
        self.rev
    }
    fn coupled_rpm(self) -> f32 {
        let ratios = if self.manual && self.five_speed {
            [423., 275., 199., 132., 66., 66.]
        } else if self.manual {
            [423., 275., 199., 151., 104., 66.]
        } else {
            [423., 275., 199., 151., 122., 97.]
        };
        self.speed.abs() * ratios[self.gear() - 1]
    }
    fn clutch_engagement(self) -> f32 {
        // Fade in drive around mid-travel, with free play at both ends.
        let t = ((0.75 - self.clutch) / 0.55).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    pub fn rpm(self) -> f32 {
        let free = if self.neutral {
            1.
        } else {
            1. - self.clutch_engagement()
        };
        let idle = 890. + self.load * (1360. + 4300. * self.burnout);
        let coupled = self.coupled_rpm().max(idle);
        (coupled + (890. + self.load * 6550. - coupled) * free).min(7600.)
    }
    fn select_gate(&mut self, gate: Option<Gate>, clutch: f32, five_speed: bool) {
        let was_manual = self.manual;
        let previous = self.engaged_gate();
        let rpm_before = self.rpm();
        self.clutch = clutch;
        let Some(gate) = gate else {
            if self.manual {
                self.rev = false;
                self.gear_index = 0;
            }
            self.manual = false;
            self.neutral = false;
            self.gearbox_drag = 0.;
            return;
        };
        if gate == Gate::Reverse && self.speed > 1.25
            || matches!(gate, Gate::Forward(_)) && self.speed < -1.25
        {
            self.neutral = true;
        } else {
            self.neutral = gate == Gate::Neutral;
            self.rev = gate == Gate::Reverse;
            if let Gate::Forward(gear) = gate {
                self.gear_index = gear.clamp(1, if five_speed { 5 } else { 6 }) - 1;
            }
        }
        self.manual = true;
        self.five_speed = five_speed;
        self.shift = 0.;
        if self.neutral {
            self.gearbox_drag = 0.;
        } else if was_manual && previous != self.engaged_gate() {
            let engagement = self.clutch_engagement();
            self.gearbox_drag = if engagement > 0. && self.speed.abs() > 0.5 {
                // Forcing the new ratio in while the clutch is coupled
                // briefly interrupts power and drags against the wheels.
                let mismatch = ((self.coupled_rpm() - rpm_before).abs() / 3800.).min(1.);
                (8. + 5. * mismatch) * engagement
            } else {
                0.
            };
        }
    }
    fn engaged_gate(self) -> Gate {
        if self.neutral {
            Gate::Neutral
        } else if self.rev {
            Gate::Reverse
        } else {
            Gate::Forward(self.gear())
        }
    }
    pub fn pose(self, w: &World) -> Mat4 {
        let d = fwd(self.yaw);
        let r = right(d);
        let slope = |u: Vec2| (w.ground(self.pos + u) - w.ground(self.pos - u)) * 0.5;
        let y = if w.near(self.pos).2 > 6. {
            0.035
        } else {
            0.115
        };
        Mat4::from_translation(xyz(self.pos, w.ground(self.pos) + y + self.heave))
            * Mat4::from_rotation_y(-self.yaw)
            * Mat4::from_rotation_x(slope(d).atan() + self.pitch)
            * Mat4::from_rotation_z(slope(r).atan() + self.lean)
    }
    fn suspension(&mut self, w: &World, acceleration: f32, lateral: f32, off: bool) {
        fn spring(x: &mut f32, v: &mut f32, target: f32, stiffness: f32, damping: f32) {
            *v += ((target - *x) * stiffness - *v * damping) * DT;
            *x += *v * DT;
        }
        spring(
            &mut self.lean,
            &mut self.roll_velocity,
            (lateral * 0.0039).clamp(-0.075, 0.075),
            90.,
            14.,
        );
        spring(
            &mut self.pitch,
            &mut self.pitch_velocity,
            (acceleration * 0.0024).clamp(-0.045, 0.04),
            110.,
            16.,
        );
        let roughness = if off {
            (self.distance * 2.7).sin() * 0.012 + (self.distance * 5.1).sin() * 0.006
        } else {
            0.
        };
        spring(
            &mut self.heave,
            &mut self.heave_velocity,
            roughness,
            145.,
            17.,
        );
        self.heave = self.heave.clamp(-0.09, 0.09);
        let pose = self.pose(w);
        let inverse = pose.inverse();
        for (i, (side, z)) in [(-1., -1.39), (1., -1.39), (-1., 1.39), (1., 1.39)]
            .into_iter()
            .enumerate()
        {
            let local = vec3(side * 0.895, 0.348, z);
            let at = pose.transform_point3(local);
            let grounded = vec3(at.x, w.ground(flat(at)) + 0.115 + 0.348, at.z);
            self.wheel_travel[i] =
                (inverse.transform_point3(grounded).y - 0.348).clamp(-0.13, 0.13);
        }
    }
}
fn half_size(kind: Vehicle) -> Vec2 {
    match kind.base() {
        Vehicle::Pickup => vec2(1.06, 2.75),
        Vehicle::Minivan => vec2(1.04, 2.55),
        Vehicle::Suv | Vehicle::Wagon => vec2(1.04, 2.45),
        Vehicle::Hatchback | Vehicle::Roadster => vec2(1., 2.05),
        _ => vec2(1., 2.27),
    }
}
fn mass(kind: Vehicle) -> f32 {
    match kind.base() {
        Vehicle::Suv | Vehicle::Pickup | Vehicle::Minivan => 2200.,
        Vehicle::Hatchback | Vehicle::Roadster => 1250.,
        _ => 1600.,
    }
}
/// Oriented rectangle SAT. Cars are not collision circles: parallel lanes
/// should clear each other while nose/tail and glancing hits remain distinct.
fn car_contact(a: &Car, b: &Car) -> Option<(Vec2, f32)> {
    let af = fwd(a.yaw);
    let ar = right(af);
    let bf = fwd(b.yaw);
    let br = right(bf);
    let ah = half_size(a.body_style);
    let bh = half_size(b.body_style);
    let delta = a.pos - b.pos;
    let mut best = (Vec2::ZERO, f32::MAX);
    for axis in [af, ar, bf, br] {
        let projection = |car: &Car, f: Vec2, r: Vec2, half: Vec2| {
            if car.structure.initialized() {
                let mut lo = f32::MAX;
                let mut hi = -f32::MAX;
                for i in 0..crate::softbody::NODES {
                    let p = car.structure.node(i);
                    let d = (r * p.x - f * p.z).dot(axis);
                    lo = lo.min(d);
                    hi = hi.max(d);
                }
                (lo, hi)
            } else {
                let extent = f.dot(axis).abs() * half.y + r.dot(axis).abs() * half.x;
                (-extent, extent)
            }
        };
        let (alo, ahi) = projection(a, af, ar, ah);
        let (blo, bhi) = projection(b, bf, br, bh);
        let distance = delta.dot(axis);
        let negative = ahi + distance - blo;
        let positive = bhi - alo - distance;
        let penetration = negative.min(positive);
        if penetration <= 0. {
            return None;
        }
        if penetration < best.1 {
            best = (
                axis * if positive < negative { 1. } else { -1. },
                penetration,
            );
        }
    }
    Some(best)
}
#[derive(Clone, Copy)]
struct Npc {
    road: usize,
    s: f32,
    dir: f32,
    speed: f32,
    len: f32,
    cruise: f32,
    lane: f32,
    lane_goal: f32,
    next_change: f32,
}
fn lane_offset(width: f32, flow: i8, lane: f32) -> f32 {
    if flow != 0 && width >= 9. {
        width * (0.25 - 0.5 * lane)
    } else if width >= 14. {
        width * (0.34 - 0.22 * lane)
    } else {
        width * 0.218
    }
}
/// Continue across an endpoint onto a connected, permitted carriageway. Never
/// wrap a city polyline to an unrelated start point or enter against one-way flow.
fn continue_road(w: &World, n: &mut Npc) -> bool {
    let end = if n.dir > 0. { n.len - 0.01 } else { 0.01 };
    let Some((p, tangent, _)) = w.lane_at(n.road, end) else {
        return false;
    };
    let incoming = tangent * n.dir;
    let mut best = None;
    let mut score = -0.35f32;
    for e in &w.seg {
        if e.road == n.road || w.is_freeway(e.road) {
            continue;
        }
        let q = e.closest(p);
        if q.distance_squared(p) > 36. {
            continue;
        }
        let flow = w.oneway[e.road];
        for dir in [1f32, -1.] {
            if flow != 0 && dir != flow as f32 {
                continue;
            }
            let s = e.start + (q - e.a).dot(e.dir());
            let len = w.road_len[e.road];
            if (dir > 0. && s > len - 4.) || (dir < 0. && s < 4.) {
                continue;
            }
            let alignment = incoming.dot(e.dir() * dir);
            if alignment > score {
                score = alignment;
                best = Some((e.road, s, len, dir));
            }
        }
    }
    if let Some((road, s, len, dir)) = best {
        n.road = road;
        n.s = s;
        n.len = len;
        n.dir = dir;
        n.lane = 0.;
        n.lane_goal = 0.;
        true
    } else {
        false
    }
}
/// Deterministic city traffic: several cars on the spawn road ahead of the
/// player plus others spread over nearby and outlying streets.
fn city_npc(w: &World) -> Vec<Npc> {
    if !w.city {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rng = Rng(0x51a7);
    let cands: Vec<_> = w
        .road_candidates(w.start, 24.)
        .into_iter()
        .filter(|(road, _, _)| !w.is_freeway(*road))
        .collect();
    let near = w.near(w.start).0;
    let s0 = near.start + (w.start - near.a).dot(near.dir());
    for (idx, &(road, _dist, len)) in cands.iter().take(86).enumerate() {
        let count = if idx == 0 {
            5
        } else if idx < 8 {
            2
        } else if idx < 34 {
            1
        } else if rng.f() < 0.45 {
            1
        } else {
            0
        };
        for j in 0..count {
            let s = if idx == 0 && j == 0 {
                (s0 + 26.).rem_euclid(len)
            } else if idx == 0 && j == 1 {
                (s0 + 62.).rem_euclid(len)
            } else {
                rng.range(0., len)
            };
            // One-way carriageways (including freeway ramps and divided
            // motorways) only carry traffic in their OSM flow direction.
            let flow = w.oneway.get(road).copied().unwrap_or(0);
            let dir = if flow != 0 {
                flow as f32
            } else if idx == 0 && j == 0 {
                1.
            } else if idx == 0 && j < 3 {
                -1.
            } else if rng.f() < 0.5 {
                1.
            } else {
                -1.
            };
            if let Some((p, d, width)) = w.lane_at(road, s) {
                let position = p + right(d * dir) * lane_offset(width, flow, 0.);
                if position.distance(w.start) < 12.
                    || w.is_freeway(w.near(position).0.road)
                    || out.iter().any(|n: &Npc| {
                        w.lane_at(n.road, n.s).is_some_and(|(p, d, width)| {
                            (p + right(d * n.dir) * lane_offset(width, w.oneway[n.road], n.lane))
                                .distance_squared(position)
                                < 42.25
                        })
                    })
                {
                    continue;
                }
            }
            out.push(Npc {
                road,
                s,
                dir,
                speed: rng.range(6.5, 12.5),
                len,
                cruise: rng.range(7.5, 13.5),
                lane: 0.,
                lane_goal: 0.,
                next_change: rng.range(5., 20.),
            });
        }
    }
    out
}
pub const GATES: usize = 12;
pub struct Sim {
    pub car: Car,
    pub last: Car,
    pub camera: f32,
    pub clock: f32,
    pub road: usize,
    pub off: bool,
    pub traffic: Vec<Car>,
    pub peds: Vec<crate::ped::Ped>,
    ped_acc: f32,
    npc: Vec<Npc>,
    wrecks: std::collections::HashMap<usize, Car>,
    /// Live tire smoke and rubber marks left behind by burnouts.
    pub smoke: Vec<Smoke>,
    pub particles: crate::particles::System,
    pub skids: Vec<Skid>,
    smoke_acc: f32,
    skid_prev: [Option<Vec2>; 2],
    fx_seed: u32,
    /// Target 0-100 km/h launch time in seconds (0.1 ..= 100).
    pub accel_time: f32,
    pub elapsed: f32,
    pub target: usize,
    pub finished: Option<f32>,
    pub best: Option<f32>,
    pub race: bool,
    pub wet: bool,
    pub grip_scale: f32,
    pub vehicle: Vehicle,
    /// Player-adjustable forward limiter, in metres per second.
    pub top_speed: f32,
}
pub const TOP_SPEED: f32 = 1000. / 3.6;
fn gear_speed_limit(top_speed: f32, gear: usize, gear_count: usize) -> f32 {
    top_speed * gear.clamp(1, gear_count) as f32 / gear_count as f32
}
impl Sim {
    pub fn ped_remainder(&self) -> f32 {
        self.ped_acc
    }
    pub fn new(w: &World) -> Self {
        let c = Car::spawn(w, w.start);
        Self {
            car: c,
            last: c,
            camera: c.yaw,
            clock: 0.,
            off: false,
            road: 0,
            traffic: vec![],
            peds: crate::ped::spawn(w),
            ped_acc: 0.,
            npc: city_npc(w),
            wrecks: Default::default(),
            smoke: vec![],
            particles: Default::default(),
            skids: vec![],
            smoke_acc: 0.,
            skid_prev: [None; 2],
            fx_seed: 0x2545f491,
            accel_time: 4.0,
            elapsed: 0.,
            target: 1,
            finished: None,
            best: None,
            race: false,
            wet: true,
            grip_scale: 1.,
            vehicle: Vehicle::Coupe,
            top_speed: TOP_SPEED,
        }
    }
    pub fn reset(&mut self, w: &World, p: Vec2) {
        self.car = Car::spawn(w, p);
        self.last = self.car;
        self.camera = self.car.yaw;
        self.smoke.clear();
        self.particles.clear();
        self.skids.clear();
        self.skid_prev = [None; 2];
        self.wrecks.clear();
    }
    pub fn start_race(&mut self, w: &World) {
        self.reset(w, w.start);
        self.elapsed = 0.;
        self.race = true;
        self.target = 1;
        self.finished = None;
    }
    pub fn render_car(&self, f: f32) -> Car {
        Car {
            pos: self.last.pos.lerp(self.car.pos, f),
            yaw: self.last.yaw + diff(self.car.yaw, self.last.yaw) * f,
            lean: self.last.lean + (self.car.lean - self.last.lean) * f,
            pitch: self.last.pitch + (self.car.pitch - self.last.pitch) * f,
            heave: self.last.heave + (self.car.heave - self.last.heave) * f,
            wheel_travel: self.last.wheel_travel.lerp(self.car.wheel_travel, f),
            structure: self.car.structure.interpolate(&self.last.structure, f),
            ..self.car
        }
    }
    pub fn step(&mut self, w: &World, mut i: Input, traffic: bool) {
        self.clock += DT;
        self.particles.step(w);
        self.traffic.clear();
        if traffic && !w.city {
            for j in 0..18 {
                let dir = if j % 2 == 0 { -1. } else { 1. };
                let dist = 84.
                    + j as f32 * w.route_len / 18.
                    + dir * self.clock * (if dir < 0. { 13. } else { 16. });
                let (p, d) = w.along(dist);
                let (_, e) = w.along(dist + 3.);
                let v = (d + e).normalize_or(d) * dir;
                self.traffic.push(Car {
                    traffic_id: j,
                    body_style: Vehicle::ALL[j % Vehicle::ALL.len()],
                    paint: crate::car::COLORS[(j * 5 + 1) % crate::car::COLORS.len()],
                    pos: p + right(v) * 2.46,
                    yaw: angle(v),
                    speed: if dir < 0. { 13. } else { 16. },
                    spin: self.clock * dir * 39.,
                    ..Default::default()
                });
            }
        } else if traffic && w.city {
            // City NPC traffic drives its own lane along real OSM road paths.
            let snapshot = self.npc.clone();
            for (id, n) in self.npc.iter_mut().enumerate() {
                if w.is_freeway(n.road) {
                    continue;
                }
                let Some((at, heading, width)) = w.lane_at(n.road, n.s) else {
                    continue;
                };
                let flow = w.oneway[n.road];
                let travel = heading * n.dir;
                let mut target_speed = n.cruise;
                let mut gap = f32::MAX;
                for (other_id, other) in snapshot.iter().enumerate() {
                    if other_id == id
                        || other.road != n.road
                        || other.dir != n.dir
                        || (other.lane - n.lane).abs() > 0.45
                    {
                        continue;
                    }
                    let ds = (other.s - n.s) * n.dir;
                    if ds > 0. {
                        gap = gap.min(ds);
                    }
                }
                // Player-aware headway, including a stopped player in our lane.
                let relative = self.car.pos - at;
                let ahead = relative.dot(travel);
                let offset = lane_offset(width, flow, n.lane);
                if ahead > 0. && (relative.dot(right(travel)) - offset).abs() < 2.2 {
                    gap = gap.min(ahead);
                }
                for wreck in self.wrecks.values() {
                    let delta = wreck.pos - at;
                    if delta.dot(travel) > 0. && (delta.dot(right(travel)) - offset).abs() < 2.5 {
                        gap = gap.min(delta.dot(travel));
                    }
                }
                if gap < 9. + n.speed * 1.4 {
                    target_speed = target_speed.min(((gap - 6.).max(0.) * 0.6).min(n.cruise));
                }
                let multilane = (flow != 0 && width >= 9.) || width >= 14.;
                if multilane && self.clock > n.next_change && (n.lane - n.lane_goal).abs() < 0.02 {
                    let goal = 1. - n.lane_goal;
                    let clear = snapshot.iter().enumerate().all(|(j, o)| {
                        j == id
                            || o.road != n.road
                            || o.dir != n.dir
                            || (o.s - n.s).abs() > 12. + n.speed * 1.5
                            || (o.lane - goal).abs() > 0.45
                    });
                    let player_clear = ahead.abs() > 18.
                        || (relative.dot(right(travel)) - lane_offset(width, flow, goal)).abs()
                            > 2.8;
                    if clear && player_clear && n.s > 20. && n.s < n.len - 25. {
                        n.lane_goal = goal;
                    }
                    n.next_change = self.clock + 9. + (id % 9) as f32;
                }
                let indicator = if (n.lane_goal - n.lane).abs() > 0.03 {
                    if n.lane_goal > n.lane { -1 } else { 1 }
                } else {
                    0
                };
                n.lane += (n.lane_goal - n.lane).clamp(-DT * 0.32, DT * 0.32);
                // Slow at endpoints and negotiate the connection without teleporting.
                let to_end = if n.dir > 0. { n.len - n.s } else { n.s };
                if to_end < 18. {
                    target_speed = target_speed.min(4.);
                }
                let old_speed = n.speed;
                n.speed += (target_speed - n.speed).clamp(-DT * 6., DT * 2.);
                n.s += n.dir * n.speed * DT;
                if (n.s > n.len - 0.05 || n.s < 0.05) && !continue_road(w, n) {
                    n.s = n.s.clamp(0.05, n.len - 0.05);
                    n.speed = 0.;
                    // A two-way dead end can turn around; a one-way may not.
                    if w.oneway[n.road] == 0 {
                        n.dir = -n.dir;
                    }
                }
                if let Some((p, d, width)) = w.lane_at(n.road, n.s) {
                    let v = d * n.dir;
                    self.traffic.push(Car {
                        traffic_id: id,
                        body_style: if id % 7 == 0 {
                            Vehicle::Sedan
                        } else {
                            Vehicle::ALL[id % Vehicle::ALL.len()]
                        },
                        paint: if id % 7 == 0 {
                            0xffc52b
                        } else {
                            crate::car::COLORS[(id * 5 + 1) % crate::car::COLORS.len()]
                        },
                        taxi: id % 7 == 0,
                        braking: n.speed < old_speed - DT,
                        indicator: if (self.clock * 1.6).fract() < 0.55 {
                            indicator
                        } else {
                            0
                        },
                        pos: p + right(v) * lane_offset(width, w.oneway[n.road], n.lane),
                        yaw: angle(v),
                        speed: n.speed,
                        spin: self.clock * n.dir * 39.,
                        ..Default::default()
                    });
                }
            }
        }
        for car in &mut self.traffic {
            if let Some(wreck) = self.wrecks.get_mut(&car.traffic_id) {
                wreck.impact_cooldown = (wreck.impact_cooldown - DT).max(0.);
                wreck.speed *= (-DT * 1.3).exp();
                wreck.impact_velocity *= (-DT * 2.3).exp();
                wreck.collision_spin *= (-DT * 3.).exp();
                wreck.yaw += wreck.collision_spin * DT;
                wreck.pos += wreck.velocity() * DT;
                wreck.spin += wreck.speed * DT / 0.343;
                wreck.braking = true;
                wreck.suspension(w, 0., 0., false);
                wreck.structure.step(DT);
                *car = *wreck;
            }
        }
        // Pedestrian paths cannot interact with the car at this distance.
        // Run them at 30 Hz; the renderer extrapolates the remainder.
        self.ped_acc += DT;
        if self.ped_acc >= DT * 4. - 0.00001 {
            let positions: Vec<_> = self.peds.iter().map(|p| p.position(w)).collect();
            for (i, p) in self.peds.iter_mut().enumerate() {
                let blocked = positions[i].is_some_and(|(at, dir)| {
                    positions.iter().enumerate().any(|(j, other)| {
                        j != i
                            && other.is_some_and(|(q, _)| {
                                (q - at).dot(dir) > 0.
                                    && (q - at).dot(dir) < 1.2
                                    && (q - at).dot(right(dir)).abs() < 0.43
                            })
                    }) || (self.car.pos.distance(at) < 2.1 && self.car.speed.abs() < 3.)
                });
                if !blocked {
                    let old = *p;
                    p.step(DT * 4.);
                    if p.path.is_none()
                        && p.position(w).is_some_and(|(at, _)| {
                            let (s, _, gap) = w.near(at);
                            gap < s.width * 0.5 + 0.25 || w.is_freeway(s.road)
                        })
                    {
                        *p = old;
                        p.dir = -p.dir;
                    }
                }
            }
            self.ped_acc = 0.;
        }
        self.last = self.car;
        let c = &mut self.car;
        c.body_style = self.vehicle;
        if c.structure.initialized() {
            c.structure
                .configure(crate::vehicle::traffic_proxy(self.vehicle).0);
        }
        c.hit_speed = 0.;
        c.impact_velocity *= (-DT * 2.8).exp();
        c.collision_spin *= (-DT * 2.5).exp();
        c.impact_cooldown = (c.impact_cooldown - DT).max(0.);
        c.gearbox_drag = (c.gearbox_drag - 34. * DT).max(0.);
        c.select_gate(i.gate, i.clutch, i.five_speed);
        c.keyboard_direction(&mut i);
        let engagement = c.clutch_engagement();
        let shift_drag = c.gearbox_drag * engagement;
        let (seg, near, dist) = w.near(c.pos);
        self.road = seg.road;
        self.off = dist > seg.width * 0.5 + 0.35;
        let v = c.speed.abs();
        let steer = if i.keys {
            i.steer / (1. + v * v * 0.006)
        } else {
            i.steer
        };
        c.turn += (steer - c.turn) * (1. - (-DT * if i.keys { 7.5 } else { 28. }).exp());
        // Traction circle in m/s². Brake force and cornering share the
        // available tire force. The G29 provides the actual rack demand.
        let grip: f32 = (if self.off {
            5.5
        } else if self.wet {
            9.42
        } else {
            11.67
        }) * self.grip_scale.clamp(0., crate::garage::MAX_GRIP);
        // Burnout: throttle and brake held together at low speed spins the rear
        // tires against the brakes. The engine flares in first gear, the car
        // creeps forward slowly and the tires leave smoke and rubber.
        let both =
            i.gas > 0.3 && i.brake > 0.3 && !i.hand && !c.rev && !c.neutral && c.clutch < 0.25;
        let want_burn = both && c.speed.abs() < 14.;
        c.burnout += ((want_burn as u8 as f32) - c.burnout)
            * (1. - (-DT * if want_burn { 8. } else { 5. }).exp());
        let burning = want_burn && c.burnout > 0.45;
        c.wheelspin = (c.wheelspin + c.burnout * 132. * DT) % TAU;
        let throttle = if i.hand || (i.brake > 0.06 && !burning) {
            0.
        } else {
            i.gas
        };
        let engine_throttle = if c.neutral || engagement == 0. {
            i.gas
        } else {
            throttle
        };
        c.load += (engine_throttle - c.load) * (1. - (-DT * 16.).exp());
        c.shift = (c.shift - DT).max(0.);
        if !c.manual && !c.rev && engagement > 0.9 && c.shift <= 0. && c.burnout < 0.3 {
            let gear = c.gear_index;
            let per_gear = self.top_speed / 6.;
            if gear < 5 && v >= per_gear * (gear + 1) as f32 {
                c.gear_index += 1;
            } else if gear > 0 && v < per_gear * gear as f32 * 0.78 {
                c.gear_index -= 1;
            }
            if gear != c.gear_index {
                c.shift = 0.185;
            }
        }
        // Approximate wheel force for a 1,480 kg 6-speed coupe.
        // Strong game-tuned brakes with progressive pedal response. Extra
        // grip also grants brake authority, rather than only cornering grip.
        let assistance = self.grip_scale.max(1.).sqrt().min(12.);
        let brake_full = (i.brake.clamp(0., 1.).powf(0.75) * 38. * assistance
            + if i.hand { 12. } else { 0. })
        .min(grip * 2.4);
        // During a burnout the brakes cannot hold the drive torque at the rear
        // wheels, so only part of the braking force reaches the road.
        let brake = if burning {
            brake_full.min(grip * 0.86)
        } else {
            brake_full
        };
        let d = fwd(c.yaw);
        let grade = (w.ground(c.pos + d) - w.ground(c.pos - d)) * 0.5;
        // Road load matches the old coupe below ~100 km/h, then tapers so it
        // can pull all the way to the 1000 km/h limiter instead of capping
        // itself at the old ~250 km/h terminal speed.
        let road_drag = 0.179 + v * v * 0.00064 / (1. + (v / 42.).powi(4));
        let drive_throttle = if c.neutral { 0. } else { throttle * engagement };
        let engine_drag = if c.neutral {
            0.
        } else {
            0.45 * engagement * (1. - throttle) * v.min(1.)
        };
        let rolling = road_drag + engine_drag + if self.off { 1.15 + v * 0.29 } else { 0. };
        let slope = 9.81 * grade * ((v + throttle * 2.).min(1.));
        // Launch tuning: 0-100 km/h takes exactly `accel_time` seconds at full
        // throttle (a linear ramp of a_target below 100 km/h). Above 100 km/h
        // drive blends up to a floor that still overcomes drag at 1000 km/h.
        let a0 = (100. / 3.6) / self.accel_time.clamp(0.1, 100.);
        let blend = ((v - 100. / 3.6) / 20.).clamp(0., 1.);
        let hi = a0.max(1.6);
        let a_target = (a0 + (hi - a0) * blend * blend * (3. - 2. * blend))
            * (1. - 0.30 * (v / self.top_speed.max(1.)).powi(2));
        let requested_engine = if c.neutral {
            0.
        } else if c.rev {
            -5.43 * drive_throttle
        } else if burning {
            // Drive torque far exceeds tire grip here, so the rears spin and
            // the car only creeps: net forward acceleration follows a target
            // curve that fades to zero around 12 km/h.
            let creep = 1.5 * (1. - v / 3.3);
            brake + rolling + creep + slope
        } else if c.manual {
            let ratio = [1., 0.82, 0.70, 0.60, 0.52, 0.46][c.gear() - 1];
            let limiter = ((7600. - c.coupled_rpm()) / 400.).clamp(0., 1.);
            (a_target * ratio + road_drag) * drive_throttle * limiter
        } else {
            (a_target + road_drag) * drive_throttle
        };
        let curvature = (c.turn * 0.58).tan() / 2.65 * self.vehicle.steering();
        let paved_turn = !self.off && !burning && !i.hand && !c.rev;
        // Keep the launch slider's straight-line behavior. In a turn,
        // progressively trim excess drive torque before it uses up steering grip.
        let engine = if paved_turn {
            let demand = v * v * curvature.abs();
            let corner_load = ((demand / grip.max(0.0001) - 0.25) / 0.95).clamp(0., 1.);
            let blend = corner_load * corner_load * (3. - 2. * corner_load);
            requested_engine - (requested_engine - grip * 0.83).max(0.) * blend
        } else {
            requested_engine
        };
        // Reserve lateral grip under power. Braking and intentional slides
        // still use the original tire budget.
        let lat_use = if c.rev {
            engine.abs().min(grip).max(brake)
        } else if paved_turn {
            brake + (0.4 * engine.max(0.)).min(grip * 0.35)
        } else {
            brake + 0.75 * engine.max(0.)
        }
        .min(grip * 0.95);
        let lateral = if burning {
            grip * 0.6
        } else {
            let corner_grip = if self.off || i.hand {
                1.
            } else if self.wet {
                1.34
            } else {
                1.42
            };
            (grip * grip - lat_use * lat_use * 0.81).max(0.).sqrt() * corner_grip
        };
        let old = c.speed;
        let engine = if c.rev || self.grip_scale < 1. {
            engine.clamp(-grip, grip)
        } else {
            engine
        };
        let power = 1. - 0.85 * c.damage.powf(1.45);
        let damage_drag = 0.002 * c.damage.powi(3) * v * v;
        let torque = engine * power * (1. - (shift_drag / 5.).min(1.));
        c.speed += (torque - slope) * DT;
        c.speed = c.speed.signum()
            * (c.speed.abs() - (rolling + brake + damage_drag + shift_drag) * DT).max(0.);
        let gear_count = if c.manual && c.five_speed { 5. } else { 6. };
        let gear_limit = if c.neutral || c.rev {
            self.top_speed
        } else {
            gear_speed_limit(self.top_speed, c.gear(), gear_count as usize)
        };
        c.speed = c.speed.clamp(-11., gear_limit.clamp(60. / 3.6, TOP_SPEED));
        // Steering response uses the lateral grip left after longitudinal use.
        let demand = c.speed * curvature;
        let limit = (lateral / v.max(1.)).min(1.91 * self.grip_scale.max(1.).sqrt());
        let target = demand.clamp(-limit, limit) * if i.hand { 1.48 } else { 1. };
        let response = if i.hand { 7. } else { 17. };
        c.rate += (target - c.rate) * (1. - (-DT * response).exp());
        let slip = if burning {
            // Spinning rears walk the tail side to side and step out a little
            // when steering, giving the burnout a loose fishtail.
            c.burnout * (0.085 * (self.clock * 6.9).sin() + 0.06 * c.turn)
        } else if i.hand {
            -c.turn * 0.35
        } else if self.off {
            -0.002 * (demand - target) * v
        } else {
            // Extra steering past the tire limit should feel like understeer,
            // not push the whole car sideways at a large angle.
            let excess = (demand - target) * v;
            -0.00075 * excess / (1. + excess.abs() / 85.)
        };
        c.slip += (slip.clamp(-0.38, 0.38) - c.slip) * (1. - (-DT * 6.).exp());
        let accel = (c.speed - old) / DT;
        c.suspension(w, accel, c.rate * c.speed, self.off);
        c.yaw = diff(c.yaw + (c.rate * v.min(1.) + c.collision_spin) * DT, 0.);
        let beta = (1.28 * c.rate / c.speed.abs().max(2.)) * c.speed.signum();
        c.pos += fwd(c.yaw + beta + c.slip) * c.speed * DT;
        c.pos += c.impact_velocity * DT;
        c.distance += c.speed.abs() * DT;
        c.spin = (c.spin + c.speed * DT / 0.343) % TAU;
        // Rear tire rubber and smoke. Handbrake slides at speed also mark the
        // road, while only a burnout (throttle + brake) produces smoke.
        let marking = burning || (i.hand && v > 3. && !c.rev);
        let f = fwd(c.yaw);
        let r = right(f);
        for (k, s) in [-1f32, 1.].into_iter().enumerate() {
            if !marking {
                self.skid_prev[k] = None;
                continue;
            }
            let wheel = c.pos + f * 1.39 + r * (s * 0.895);
            if let Some(prev) = self.skid_prev[k] {
                if prev.distance_squared(wheel) > 0.02 {
                    if self.skids.len() >= 1400 {
                        self.skids.drain(..150);
                    }
                    self.fx_seed = self.fx_seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let seed = (self.fx_seed & 0xff) as f32 / 255.;
                    self.skids.push(Skid {
                        a: w.surface(prev) + Vec3::Y * 0.012,
                        b: w.surface(wheel) + Vec3::Y * 0.012,
                        born: self.clock,
                        seed,
                    });
                    self.skid_prev[k] = Some(wheel);
                }
            } else {
                self.skid_prev[k] = Some(wheel);
            }
        }
        if burning {
            self.smoke_acc += DT * 135. * c.burnout;
            let cv = f * c.speed;
            while self.smoke_acc >= 1. {
                self.smoke_acc -= 1.;
                self.fx_seed = self.fx_seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let sd = self.fx_seed;
                let u = |shift: u32| ((sd >> shift) & 0xff) as f32 / 255.;
                let s = if sd & 1 == 0 { -1. } else { 1. };
                let lat = r * (s * (0.35 + 0.95 * u(8)) + (u(16) - 0.5) * 0.8);
                let along = f * ((u(24) - 0.85) * 1.5) * c.speed.signum();
                let at = c.pos + f * 1.42 + r * (s * 0.895);
                if self.smoke.len() >= 320 {
                    self.smoke.remove(0);
                }
                self.smoke.push(Smoke {
                    pos: w.surface(at) + Vec3::Y * (0.06 + 0.10 * u(8)),
                    vel: vec3(
                        cv.x * 0.22 + lat.x + along.x,
                        0.55 + 0.8 * u(32),
                        cv.y * 0.22 + lat.y + along.y,
                    ),
                    age: 0.,
                    life: 1.35 + 1.15 * u(40),
                    size: 0.34 + 0.26 * u(48),
                    seed: u(8) * 53.7 + u(16) * 11.3,
                    engine: false,
                });
            }
            let clock = self.clock;
            self.skids.retain(|s| clock - s.born < 55.);
        } else if !self.smoke.is_empty() {
            self.smoke_acc = 0.;
        }
        if c.damage > 0.68
            && (self.clock * 18.).floor() != ((self.clock - DT) * 18.).floor()
            && self.smoke.len() < 320
        {
            let at = c.pos + f * 1.45;
            self.smoke.push(Smoke {
                pos: w.surface(at) + Vec3::Y * 0.76,
                vel: xyz(f * c.speed * 0.23 + r * (self.clock * 8.).sin() * 0.55, 0.8),
                age: 0.,
                life: 2.6,
                size: 0.42,
                seed: self.clock % 60.,
                engine: true,
            });
        }
        if !self.smoke.is_empty() {
            self.smoke.retain_mut(|p| {
                p.age += DT;
                if p.age >= p.life {
                    return false;
                }
                let drag = (-DT * 1.85).exp();
                p.vel.x *= drag;
                p.vel.z *= drag;
                p.vel.y = p.vel.y * (-DT * 1.15).exp() + 0.62 * DT;
                p.pos += p.vel * DT;
                true
            });
        }
        let clock = self.clock;
        self.skids
            .retain(|s| clock - s.born < 55. && flat(s.a).distance_squared(c.pos) < 420. * 420.);
        if w.city {
            for offset in [
                f * (c.support(f) - 1.05).max(0.),
                -f * (c.support(-f) - 1.05).max(0.),
                Vec2::ZERO,
            ] {
                if let Some((position, normal)) = w.wall_contact(c.pos + offset) {
                    c.static_contact(normal, offset);
                    c.pos = position - offset;
                }
            }
        }
        if self.off {
            for &(p, r) in &w.solids {
                let d = c.pos - p;
                let normal = d.normalize_or(Vec2::X);
                let support = c.support(-normal);
                if d.length_squared() < (r + support).powi(2) {
                    c.static_contact(normal, -normal);
                    c.pos = p + normal * (r + support + 0.01);
                }
            }
        }
        for other in &mut self.traffic {
            if c.pos.distance_squared(other.pos) > 40. {
                continue;
            }
            if let Some((normal, depth)) = car_contact(c, other) {
                let closing = -(c.velocity() - other.velocity()).dot(normal);
                let ma = mass(c.body_style);
                let mb = mass(other.body_style);
                if closing > 0. {
                    let impulse = normal * (closing * 1.08 / (1. / ma + 1. / mb));
                    let offset = other.pos - c.pos;
                    let lever = (offset - normal * offset.dot(normal)).clamp_length_max(2.);
                    let ah = half_size(c.body_style);
                    let bh = half_size(other.body_style);
                    let af = fwd(c.yaw);
                    let bf = fwd(other.yaw);
                    let ar = right(af);
                    let br = right(bf);
                    let a_radius = normal.dot(af).abs() * ah.y + normal.dot(ar).abs() * ah.x;
                    let b_radius = normal.dot(bf).abs() * bh.y + normal.dot(br).abs() * bh.x;
                    c.impact_at(normal, closing, lever - normal * a_radius);
                    other.impact_at(-normal, closing, -lever + normal * b_radius);
                    c.impulse(impulse / ma, lever);
                    other.impulse(-impulse / mb, -lever);
                    other.braking = true;
                    self.wrecks.insert(other.traffic_id, *other);
                }
                c.pos += normal * (depth + 0.015) * (mb / (ma + mb));
                other.pos -= normal * (depth + 0.015) * (ma / (ma + mb));
                if let Some(wreck) = self.wrecks.get_mut(&other.traffic_id) {
                    *wreck = *other;
                }
            }
        }
        let water = !w.city && w.ground(c.pos) < -4.5;
        if water
            || dist > 90.
            || (!w.city
                && near.x < 160.
                && dist > 5.82
                && (c.pos - near).dot(right(seg.dir())) < 0.)
        {
            if water || dist > 90. {
                if water {
                    c.impact(-fwd(c.yaw), c.speed.abs().max(7.));
                }
                *c = Car {
                    damage: c.damage,
                    dents: c.dents,
                    structure: c.structure,
                    ..Car::spawn(w, near)
                };
                self.last = *c;
                self.camera = c.yaw;
            } else {
                let normal = right(seg.dir());
                c.impact(normal, -(fwd(c.yaw) * c.speed).dot(normal));
                c.pos = near - right(seg.dir()) * 5.81;
                c.speed *= 0.92;
            }
        }
        self.camera += diff(c.yaw, self.camera) * (1. - (-DT * 8.8).exp());
        if self.race {
            if self.elapsed > 0. || c.speed.abs() > 0.15 {
                self.elapsed += DT;
            }
            let goal = w.along(w.route_len * self.target as f32 / GATES as f32).0;
            if c.pos.distance(goal) < 7.6 {
                self.target += 1;
                if self.target > GATES {
                    self.finished = Some(self.elapsed);
                    self.best = Some(self.best.unwrap_or(f32::MAX).min(self.elapsed));
                    self.race = false;
                }
            }
        }
        self.particles.trail(w, *c, self.wet, self.off);
        if c.hit_speed > 0. {
            self.particles.crash(w, *c);
        }
        c.structure.step(DT);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adjustable_top_speed_is_a_hard_forward_limiter() {
        let w = World::new("Limiter", false);
        let mut w = w;
        w.road("Road", &[vec2(-200., 0.), vec2(200., 0.)], 8., true);
        let mut sim = Sim::new(&w);
        sim.top_speed = 60. / 3.6;
        sim.car.speed = 80. / 3.6;
        sim.step(
            &w,
            Input {
                gas: 1.,
                ..Input::default()
            },
            false,
        );
        assert!(sim.car.speed <= sim.top_speed + 0.001);
    }
    #[test]
    fn selected_top_speed_is_split_evenly_across_each_gearbox() {
        let max = 240.;
        let six = (1..=6)
            .map(|gear| gear_speed_limit(max, gear, 6))
            .collect::<Vec<_>>();
        let five = (1..=5)
            .map(|gear| gear_speed_limit(max, gear, 5))
            .collect::<Vec<_>>();
        assert_eq!(six, vec![40., 80., 120., 160., 200., 240.]);
        assert_eq!(five, vec![48., 96., 144., 192., 240.]);
    }
    #[test]
    fn freeway_is_empty_of_npc_cars_and_pedestrians() {
        let mut w = World::new("Freeway", true);
        w.road_with_rules(
            "Freeway",
            &[vec2(0., 500.), vec2(0., -500.)],
            13.,
            true,
            1,
            true,
        );
        w.road(
            "Local street",
            &[vec2(35., 500.), vec2(35., -500.)],
            8.,
            true,
        );
        let mut sim = Sim::new(&w);
        assert!(!sim.npc.is_empty() && !sim.peds.is_empty());
        assert!(sim.npc.iter().all(|n| !w.is_freeway(n.road)));
        assert!(
            sim.peds
                .iter()
                .all(|p| p.path.is_some() || !w.is_freeway(p.road))
        );
        for _ in 0..240 {
            sim.step(&w, Input::default(), true);
        }
        assert!(
            sim.traffic
                .iter()
                .all(|car| !w.is_freeway(w.near(car.pos).0.road))
        );
    }
    #[test]
    fn keyboard_brakes_before_reversing_and_returns_to_drive() {
        let w = straight();
        let mut sim = Sim::new(&w);
        sim.car.speed = 15.;
        let back = Input {
            brake: 1.,
            direction_keys: true,
            ..Default::default()
        };
        for _ in 0..30 {
            sim.step(&w, back, false);
        }
        assert!(!sim.car.rev && sim.car.speed > 0.);
        for _ in 0..240 {
            sim.step(&w, back, false);
        }
        assert!(sim.car.rev && sim.car.speed < -2.);
        let shown = sim.car.driving_input(back);
        assert_eq!(shown.gas, 1.);
        assert_eq!(
            shown.brake, 0.,
            "reversing throttle must not light brake lamps"
        );
        for _ in 0..240 {
            sim.step(
                &w,
                Input {
                    gas: 1.,
                    direction_keys: true,
                    ..Default::default()
                },
                false,
            );
        }
        assert!(!sim.car.rev && sim.car.speed > 2.);
    }
    #[test]
    fn thousand_kmh_limit_and_high_grip_emergency_braking() {
        let w = straight();
        let mut sim = Sim::new(&w);
        sim.grip_scale = crate::garage::MAX_GRIP;
        sim.car.gear_index = 5;
        sim.car.speed = TOP_SPEED - 0.1;
        for _ in 0..30 {
            sim.step(
                &w,
                Input {
                    gas: 1.,
                    ..Default::default()
                },
                false,
            );
        }
        assert!((sim.car.speed * 3.6 - 1000.).abs() < 0.1);
        for _ in 0..120 {
            sim.step(
                &w,
                Input {
                    brake: 1.,
                    ..Default::default()
                },
                false,
            );
        }
        assert_eq!(sim.car.speed, 0.);
        assert!(sim.car.pos.is_finite());
    }
    #[test]
    fn barrier_collision_drives_the_soft_body_solver() {
        let w = crate::world::crash_test();
        let mut sim = Sim::new(&w);
        sim.car.speed = 27.;
        for _ in 0..180 {
            sim.step(&w, Input::default(), false);
        }
        assert!(sim.car.damage > 0.1 && sim.car.structure.initialized());
        assert!(sim.car.speed.abs() < 2.);
        let front = vec3(0., 0.55, -2.27);
        assert!(sim.car.structure.displacement(front).length() > 0.1);
    }
    #[test]
    fn soft_structure_changes_collision_support_and_recovery_repairs_it() {
        let w = straight();
        let mut sim = Sim::new(&w);
        let f = fwd(sim.car.yaw);
        let pristine = sim.car.support(f);
        sim.car.impact_at(-f, 35., f * pristine);
        for _ in 0..480 {
            sim.car.structure.step(DT);
        }
        let crushed = sim.car.support(f);
        assert!(sim.car.structure.initialized());
        assert!(crushed < pristine - 0.01, "{crushed} vs {pristine}");
        sim.reset(&w, Vec2::ZERO);
        assert!(!sim.car.structure.initialized());
        assert_eq!(sim.car.dents, Vec4::ZERO);
    }
    #[test]
    fn traffic_spawns_clear_of_the_player_and_other_traffic() {
        let w = straight();
        let npc = city_npc(&w);
        let positions: Vec<_> = npc
            .iter()
            .map(|n| {
                let (p, d, width) = w.lane_at(n.road, n.s).unwrap();
                p + right(d * n.dir) * lane_offset(width, w.oneway[n.road], n.lane)
            })
            .collect();
        for (i, p) in positions.iter().enumerate() {
            assert!(p.distance(w.start) >= 12.);
            for q in &positions[..i] {
                assert!(p.distance(*q) >= 6.5);
            }
        }
    }
    #[test]
    fn collision_boxes_clear_parallel_lanes_and_preserve_tangential_motion() {
        let mut a = Car::default();
        let mut b = Car::default();
        b.pos = vec2(3., 0.);
        assert!(car_contact(&a, &b).is_none());
        b.pos = vec2(0., -4.);
        assert!(car_contact(&a, &b).is_some());
        a.speed = 20.;
        a.impact_velocity = vec2(8., 0.);
        a.static_contact(-Vec2::X, vec2(0., -1.));
        assert!(
            (a.speed - 20.).abs() < 0.01,
            "glancing scrape killed forward motion"
        );
        assert!(a.impact_velocity.x < 0.);
        assert!(a.damage > 0. && a.collision_spin.abs() > 0.);
    }
    #[test]
    fn hit_traffic_becomes_a_persistent_deformed_wreck() {
        let w = straight();
        let mut sim = Sim::new(&w);
        sim.step(&w, Input::default(), true);
        let target = sim.traffic[0];
        sim.car.pos = target.pos - fwd(target.yaw) * 4.3;
        sim.car.yaw = target.yaw;
        sim.car.speed = target.speed + 18.;
        for _ in 0..8 {
            sim.step(&w, Input::default(), true);
        }
        assert!(!sim.wrecks.is_empty());
        let wreck = sim.wrecks.values().next().unwrap();
        assert!(wreck.damage > 0. && wreck.dents.max_element() > 0.);
        assert!(wreck.structure.initialized());
        let id = wreck.traffic_id;
        for _ in 0..120 {
            sim.step(&w, Input::default(), true);
        }
        assert!(sim.wrecks.contains_key(&id));
    }
    #[test]
    fn suspension_is_damped_and_keeps_independent_wheel_travel_bounded() {
        let w = straight();
        let mut car = Car::spawn(&w, Vec2::ZERO);
        for _ in 0..120 {
            car.suspension(&w, -8., 8., false);
        }
        assert!(car.pitch < 0. && car.lean > 0.);
        assert!((car.wheel_travel.x - car.wheel_travel.y).abs() > 0.02);
        for _ in 0..1200 {
            car.suspension(&w, 0., 0., false);
        }
        assert!(car.pitch.abs() < 0.001 && car.lean.abs() < 0.001);
        assert!(car.wheel_travel.abs().max_element() <= 0.13);
    }
    #[test]
    fn traffic_connects_roads_without_entering_a_oneway_backwards() {
        let mut w = World::new("Junction", true);
        w.road("Approach", &[vec2(0., 50.), Vec2::ZERO], 10., true);
        w.road("Continue", &[Vec2::ZERO, vec2(0., -80.)], 10., true);
        w.oneway[1] = 1;
        let mut n = Npc {
            road: 0,
            s: 50.,
            dir: 1.,
            speed: 4.,
            len: 50.,
            cruise: 10.,
            lane: 0.,
            lane_goal: 0.,
            next_change: 0.,
        };
        assert!(continue_road(&w, &mut n));
        assert_eq!(n.road, 1);
        assert_eq!(n.dir, 1.);
        w.oneway[1] = -1;
        n.road = 0;
        n.len = 50.;
        n.dir = 1.;
        assert!(!continue_road(&w, &mut n));
    }
    #[test]
    fn multilane_offsets_stay_in_the_permitted_carriageway() {
        for lane in [0., 0.25, 0.5, 0.75, 1.] {
            assert!(lane_offset(14., 0, lane) > 1.5);
            assert!(lane_offset(14., 0, lane) < 6.);
            assert!(lane_offset(10., 1, lane).abs() < 4.);
            assert_eq!(lane_offset(8., 0, lane), 8. * 0.218);
        }
    }
    fn straight() -> World {
        let mut w = World::new("Test", true);
        w.road("Street", &[vec2(0., 500.), vec2(0., -500.)], 10., true);
        w
    }
    #[test]
    fn crashes_accumulate_and_recovery_repairs_the_car() {
        let mut w = straight();
        w.building_walls(&[vec2(-4., -6.), vec2(-4., -3.), vec2(4., -3.), vec2(4., -6.)]);
        let mut sim = Sim::new(&w);
        let start = sim.car.pos;
        for _ in 0..4 {
            sim.car.pos = start;
            sim.car.speed = 15.;
            for _ in 0..55 {
                sim.step(&w, Input::default(), false);
            }
        }
        assert!(sim.car.damage > 0.85 && sim.car.dents.x > 0.85);
        sim.car.pos = start;
        sim.car.speed = 0.;
        let gas = Input {
            gas: 1.,
            ..Input::default()
        };
        sim.step(&w, gas, false);
        let damaged_speed = sim.car.speed;
        sim.reset(&w, Vec2::ZERO);
        assert_eq!(sim.car.damage, 0.);
        assert_eq!(sim.car.dents, Vec4::ZERO);
        sim.step(&w, gas, false);
        assert!(sim.car.speed > damaged_speed * 2.);
    }
    #[test]
    fn grip_slider_reaches_no_traction_and_extreme_cornering() {
        let w = straight();
        let run = |scale: f32| {
            let mut sim = Sim::new(&w);
            sim.grip_scale = scale;
            sim.car.speed = 22.;
            for _ in 0..30 {
                sim.step(
                    &w,
                    Input {
                        steer: 0.6,
                        gas: 1.,
                        ..Input::default()
                    },
                    false,
                );
            }
            sim.car
        };
        let ice = run(0.);
        let stock = run(1.);
        let extreme = run(1000.);
        assert!(ice.speed < 22. && ice.rate.abs() < 0.001);
        assert!(stock.rate.abs() > 0.05);
        assert!(extreme.rate.abs() > stock.rate.abs() * 1.5);
        assert!(extreme.pos.is_finite() && extreme.speed.is_finite());
    }
    #[test]
    fn clutchless_manual_shifts_brake_once_without_affecting_automatic() {
        let w = straight();
        let first = Input {
            gate: Some(Gate::Forward(1)),
            five_speed: true,
            ..Input::default()
        };
        let setup = || {
            let mut drive = Sim::new(&w);
            drive.car.speed = 20.;
            drive.step(&w, first, false);
            drive
        };
        let mut no_clutch = setup();
        let mut with_clutch = setup();
        no_clutch.step(
            &w,
            Input {
                gate: Some(Gate::Forward(2)),
                ..first
            },
            false,
        );
        with_clutch.step(
            &w,
            Input {
                gate: Some(Gate::Forward(2)),
                clutch: 1.,
                ..first
            },
            false,
        );
        assert!(no_clutch.car.gearbox_drag > 0.);
        assert_eq!(with_clutch.car.gearbox_drag, 0.);
        assert!(no_clutch.car.speed < with_clutch.car.speed - 0.03);
        let previous = no_clutch.car.gearbox_drag;
        no_clutch.step(
            &w,
            Input {
                gate: Some(Gate::Forward(2)),
                ..first
            },
            false,
        );
        assert!(no_clutch.car.gearbox_drag < previous);
        no_clutch.step(
            &w,
            Input {
                gate: Some(Gate::Neutral),
                ..first
            },
            false,
        );
        assert_eq!(no_clutch.car.gearbox_drag, 0.);
        no_clutch.step(&w, Input::default(), false);
        assert_eq!(no_clutch.car.gearbox_drag, 0.);
    }
    #[test]
    fn road_grip_is_stronger_on_dry_pavement() {
        let w = straight();
        let turn_rate = |wet: bool| {
            let mut sim = Sim::new(&w);
            sim.wet = wet;
            sim.car.speed = 22.;
            sim.car.turn = 0.3;
            for _ in 0..14 {
                sim.step(
                    &w,
                    Input {
                        steer: 0.3,
                        ..Input::default()
                    },
                    false,
                );
            }
            sim.car.rate
        };
        assert!(turn_rate(true) > 0.49);
        assert!(turn_rate(false) > turn_rate(true) + 0.08);
    }
    #[test]
    fn full_throttle_at_full_lock_keeps_cornering_on_wet_pavement() {
        let w = straight();
        let run = |gas, steer| {
            let mut s = Sim::new(&w);
            s.accel_time = 0.1;
            s.car.speed = 22.;
            s.car.turn = steer;
            for _ in 0..16 {
                s.step(
                    &w,
                    Input {
                        steer,
                        gas,
                        ..Input::default()
                    },
                    false,
                );
                assert!(!s.off);
            }
            s.car
        };
        let coast = run(0., 1.);
        let powered = run(1., 1.);
        let straight = run(1., 0.);
        assert!(powered.speed > 22.4 && powered.speed < 24.);
        assert!(powered.rate > coast.rate * 0.85);
        assert!(powered.slip.abs() < 0.065);
        assert!(straight.speed > powered.speed + 10.);
    }
    #[test]
    fn g29_clutch_cuts_drive_in_automatic_and_manual() {
        use crate::{
            rig::{Transmission, Tuning},
            wheel::{Profile, Report},
        };
        let w = straight();
        let profile = Profile::default();
        for transmission in [Transmission::Automatic, Transmission::HPattern] {
            let mut s = Sim::new(&w);
            let mut tune = Tuning::default();
            tune.transmission = transmission;
            let mut bytes = [8, 0, 1, 0, 0, 128, 0, 255, 0, 128, 128, 0];
            let held = tune.wheel_input(&profile, Report::parse(&bytes).unwrap());
            for _ in 0..120 {
                s.step(&w, held, false);
            }
            assert_eq!(s.car.speed, 0.);
            assert!(s.car.rpm() > 5000.);
            bytes[8] = 255;
            let released = tune.wheel_input(&profile, Report::parse(&bytes).unwrap());
            for _ in 0..120 {
                s.step(&w, released, false);
            }
            assert!(s.car.speed > 5.);
        }
    }
    #[test]
    fn manual_hold_neutral_clutch_and_reverse() {
        let w = straight();
        let mut s = Sim::new(&w);
        let mut drive = |gate, clutch, ticks| {
            for _ in 0..ticks {
                s.step(
                    &w,
                    Input {
                        gate: Some(gate),
                        clutch,
                        gas: 1.,
                        ..Default::default()
                    },
                    false,
                );
            }
            s.car
        };
        let c = drive(Gate::Neutral, 0., 120);
        assert!(c.neutral && c.speed == 0. && c.rpm() > 6000.);
        assert_eq!(drive(Gate::Forward(1), 1., 120).speed, 0.);
        let feathered = drive(Gate::Forward(1), 0.5, 120);
        assert!((0.5..5.).contains(&feathered.speed));
        let c = drive(Gate::Forward(1), 0., 360);
        assert!(c.speed > 12. && c.gear() == 1);
        let higher = drive(Gate::Forward(2), 0., 1);
        assert_eq!(higher.gear(), 2);
        assert!(higher.rpm() < c.rpm());
        let blocked = drive(Gate::Reverse, 0., 1);
        assert!(blocked.neutral && blocked.speed > 0.);
        s.reset(&w, Vec2::ZERO);
        s.step(
            &w,
            Input {
                gate: Some(Gate::Reverse),
                gas: 1.,
                ..Default::default()
            },
            false,
        );
        assert!(s.car.rev && s.car.speed < 0.);
        s.step(&w, Input::default(), false);
        assert!(!s.car.manual && !s.car.rev);
    }
    #[test]
    fn usb_motion_braking_and_reverse() {
        let w = straight();
        let mut s = Sim::new(&w);
        let mut report = [8, 0, 0, 0, 0, 128, 255, 255, 255, 128, 128, 0];
        let read = |b: &[u8]| {
            crate::wheel::Profile::default().decode(crate::wheel::Report::parse(b).unwrap())
        };
        for _ in 0..120 {
            s.step(&w, read(&report), false);
        }
        assert_eq!(s.car.speed, 0.);
        report[6] = 0;
        for _ in 0..240 {
            s.step(&w, read(&report), false);
        }
        assert!(s.car.speed > 12. && s.car.pos.y < -10.);
        report[5] = 165;
        for _ in 0..40 {
            s.step(&w, read(&report), false);
        }
        assert!(s.car.yaw > 0.1 && s.car.pos.x > 2.6);
        report[6] = 255;
        report[7] = 0;
        for _ in 0..240 {
            s.step(&w, read(&report), false);
        }
        assert_eq!(s.car.speed, 0.);
        s.car.rev = true;
        // Stronger brakes now stop before the bend takes us off the road.
        // Put this reverse-traction case explicitly on the shoulder.
        s.car.pos.x = 12.;
        report[6] = 0;
        report[7] = 255;
        for _ in 0..120 {
            s.step(&w, read(&report), false);
        }
        assert!(s.off && s.car.speed < -2.);
        s.reset(&w, Vec2::ZERO);
        s.car.rev = true;
        report[5] = 128;
        for _ in 0..120 {
            s.step(&w, read(&report), false);
        }
        assert!(s.car.speed < -4. && s.car.pos.y > 2.);
    }
    #[test]
    fn throttle_and_brake_burnout() {
        let w = straight();
        let mut s = Sim::new(&w);
        let both = Input {
            gas: 1.,
            brake: 1.,
            ..Default::default()
        };
        for _ in 0..(120 * 3) {
            s.step(&w, both, false);
        }
        assert!(s.car.burnout > 0.9, "burnout {}", s.car.burnout);
        assert!(
            s.car.speed > 0.5 && s.car.speed < 4.,
            "burnout should creep, speed {}",
            s.car.speed
        );
        assert!(
            s.car.rpm() > 5000.,
            "engine should flare, rpm {}",
            s.car.rpm()
        );
        assert!(s.smoke.len() > 20, "smoke puffs {}", s.smoke.len());
        assert!(s.skids.len() > 4, "skid segments {}", s.skids.len());
        assert!(s.car.wheelspin > 0.);
        // Lifting off: the engine settles and the smoke dissipates; the car
        // then rolls to a stop under the brakes.
        for _ in 0..(120 * 2) {
            s.step(&w, Input::default(), false);
        }
        assert!(s.car.burnout < 0.05 && s.car.speed < 4.);
        let live = s.smoke.len();
        for _ in 0..(120 * 3) {
            s.step(
                &w,
                Input {
                    brake: 1.,
                    ..Default::default()
                },
                false,
            );
        }
        assert!(s.car.speed == 0. && s.smoke.len() < live);
        // At speed, both pedals is ordinary braking, not a burnout.
        let mut fast = Sim::new(&w);
        for _ in 0..(120 * 6) {
            fast.step(
                &w,
                Input {
                    gas: 1.,
                    ..Default::default()
                },
                false,
            );
        }
        assert!(fast.car.speed > 16.);
        let before = fast.car.speed;
        for _ in 0..60 {
            fast.step(&w, both, false);
        }
        assert!(fast.car.burnout < 0.05 && fast.car.speed < before - 3.);
        assert!(fast.smoke.is_empty());
    }
    #[test]
    fn wet_braking_and_shift_response() {
        let w = straight();
        let stop = |wet: bool| {
            let mut sim = Sim::new(&w);
            sim.wet = wet;
            for _ in 0..720 {
                sim.step(
                    &w,
                    Input {
                        gas: 1.,
                        ..Default::default()
                    },
                    false,
                );
            }
            assert!(sim.car.speed > 28.);
            sim.car.speed = 28.;
            let start = sim.car.distance;
            for _ in 0..520 {
                sim.step(
                    &w,
                    Input {
                        brake: 1.,
                        ..Default::default()
                    },
                    false,
                );
            }
            assert_eq!(sim.car.speed, 0.);
            sim.car.distance - start
        };
        let (wet, dry) = (stop(true), stop(false));
        eprintln!("Braking distance from 28 m/s, wet {wet:.1} m, dry {dry:.1} m");
        assert!(wet > dry + 2. && wet < 22. && dry < 18.);
    }
    #[test]
    fn timed_lap() {
        let w = coast();
        let mut s = Sim::new(&w);
        s.start_race(&w);
        let mut dist = 0.;
        let mut worst = 0f32;
        for _ in 0..(120 * 370) {
            let (p, d) = w.along(dist);
            dist += (s.car.pos - p).dot(d).clamp(-0.25, 0.25);
            worst = worst.max((s.car.pos - p).dot(right(d)).abs());
            let (ahead, dir) = w.along(dist + 12.);
            let target = ahead + right(dir) * 2.35;
            let lateral = (target - s.car.pos).dot(right(fwd(s.car.yaw)));
            let steer = (5.3 * lateral / target.distance_squared(s.car.pos)).atan() / 0.58;
            let i = Input {
                steer: steer.clamp(-1., 1.),
                gas: ((19. - s.car.speed) * 0.7).clamp(0., 1.),
                ..Default::default()
            };
            s.step(&w, i, false);
            if !s.race {
                break;
            }
        }
        eprintln!(
            "Lap {:.0} m, worst offset {worst}, clock {:.1}, {} gates",
            w.route_len,
            s.elapsed,
            s.target - 1
        );
        assert!(worst < 5.4 && s.finished.is_some());
    }
    #[test]
    fn city_traffic_follows_oneway_flow_and_keeps_right() {
        for flow in [1i8, -1] {
            let mut w = straight();
            w.oneway[0] = flow;
            let mut sim = Sim::new(&w);
            for _ in 0..8 {
                sim.step(&w, Input::default(), true);
            }
            assert!(sim.traffic.len() >= 4);
            for c in &sim.traffic {
                let v = fwd(c.yaw);
                let (seg, q, _) = w.near(c.pos);
                let d = seg.dir();
                assert!(v.dot(d) * flow as f32 > 0.95, "wrong-way city traffic");
                let lane = (c.pos - q).dot(right(v));
                assert!(lane > 0.9 && lane < seg.width * 0.5, "traffic off its lane");
            }
        }
    }
}
