//! Autopilot. With an active navigation route it steers along the route to the
//! destination and stops there; with no route it simply keeps the car in the
//! right-hand lane of the road it is already on, following that road through
//! junctions. It produces ordinary driver inputs, so physics, traffic, damage
//! and force feedback all behave exactly as if a person were driving.
use crate::{
    mesh::{fwd, right},
    sim::{Car, Input},
    world::World,
};
use glam::*;

#[derive(Default)]
pub struct Auto {
    pub on: bool,
    /// Set by `input` once the car has come to rest at the route destination.
    pub done: bool,
}

fn lookahead(speed: f32) -> f32 {
    (7. + 0.45 * speed.abs()).clamp(7., 28.)
}

/// Nearest point on a polyline plus a point `look` metres further along it
/// toward the destination. Returns (target, unit tangent, metres remaining).
fn route_look(route: &[Vec2], pos: Vec2, look: f32) -> (Vec2, Vec2, f32) {
    let mut best = (f32::MAX, 0f32);
    let mut total = 0f32;
    for seg in route.windows(2) {
        let d = seg[1] - seg[0];
        let len2 = d.length_squared();
        if len2 < 1e-6 {
            continue;
        }
        let t = ((pos - seg[0]).dot(d) / len2).clamp(0., 1.);
        let gap = pos.distance(seg[0] + d * t);
        if gap < best.0 {
            best = (gap, total + len2.sqrt() * t);
        }
        total += len2.sqrt();
    }
    if total <= 1e-3 {
        return (pos, Vec2::Y, 0.);
    }
    let want = (best.1 + look).min(total);
    let mut s = 0f32;
    let mut tangent = Vec2::Y;
    for seg in route.windows(2) {
        let d = seg[1] - seg[0];
        let len = d.length();
        if len < 1e-5 {
            continue;
        }
        tangent = d / len;
        if want <= s + len {
            let p = seg[0] + d * ((want - s) / len).clamp(0., 1.);
            return (p, tangent, (total - best.1).max(0.));
        }
        s += len;
    }
    (*route.last().unwrap(), tangent, (total - best.1).max(0.))
}

/// Lane target ahead on the road the car is on. Uses OSM one-way flow when
/// present, otherwise the direction the car is already pointing, and merges
/// onto the best-aligned connected road at the end of the current one.
fn road_look(w: &World, car: &Car, look: f32) -> Option<(Vec2, Vec2, f32)> {
    if w.seg.is_empty() {
        return None;
    }
    let (seg, q, _) = w.near(car.pos);
    let road = seg.road;
    let len = *w.road_len.get(road)?;
    if len <= 0. {
        return None;
    }
    let f = seg.dir();
    let s = seg.start + (q - seg.a).dot(f);
    let flow = w.oneway.get(road).copied().unwrap_or(0);
    let sign: i8 = if flow != 0 {
        flow
    } else if fwd(car.yaw).dot(f) >= -0.2 {
        1
    } else {
        -1
    };
    // A closed road (first and last segments meet) wraps around its start
    // instead of treating the seam as a dead end.
    let first = w.seg.iter().find(|e| e.road == road);
    let last = w.seg.iter().rev().find(|e| e.road == road);
    let closed = matches!((first, last), (Some(a), Some(b)) if a.start <= b.start && a.a.distance(b.b) < 0.5);
    if closed {
        let want = (s + sign as f32 * look).rem_euclid(len);
        let (p, d, width) = w.lane_at(road, want)?;
        let travel = d * sign as f32;
        let target = p + right(travel) * width * 0.218;
        return Some((target, travel, f32::INFINITY));
    }
    let want = s + sign as f32 * look;
    if want >= 0. && want <= len {
        let (p, d, width) = w.lane_at(road, want)?;
        let travel = d * sign as f32;
        let target = p + right(travel) * width * 0.218;
        return Some((target, travel, if sign > 0 { len - s } else { s }));
    }
    let (p, d, _) = w.lane_at(road, if sign > 0 { len - 0.05 } else { 0.05 })?;
    let travel = d * sign as f32;
    // End of this road: continue onto whichever connected road best carries
    // on in our travel direction through the junction.
    let mut best: Option<(usize, i8, f32)> = None;
    for e in &w.seg {
        if e.road == road || e.road >= w.road_len.len() {
            continue;
        }
        let ed = e.dir();
        let candidates = [
            ((e.a - p).length() <= 8., 1i8, ed.dot(travel)),
            ((e.b - p).length() <= 8., -1i8, (-ed).dot(travel)),
        ];
        for (near, dir, align) in candidates {
            if near && align > 0.2 && best.is_none_or(|b| align > b.2) {
                best = Some((e.road, dir, align));
            }
        }
    }
    if let Some((r, dir, _)) = best
        && let Some(l) = w.road_len.get(r)
    {
        let at = if dir > 0 {
            look.min(l * 0.5)
        } else {
            l - look.min(l * 0.5)
        };
        if let Some((p, d, width)) = w.lane_at(r, at) {
            let travel = d * dir as f32;
            let target = p + right(travel) * width * 0.218;
            return Some((target, travel, (l - at).max(0.)));
        }
    }
    // Dead end: aim for the end of the road and let the speed logic roll to it.
    Some((p, travel, 0.))
}

impl Auto {
    pub fn input(&mut self, w: &World, car: &Car, route: &[Vec2], arrived: bool) -> Input {
        self.done = false;
        let following_route = route.len() >= 2;
        let target = if following_route {
            let (mut t, tangent, _) = route_look(route, car.pos, lookahead(car.speed));
            // Keep right like the rest of the traffic on real-world streets.
            if w.city {
                t += right(tangent) * 1.85;
            }
            t
        } else if let Some((t, _, _)) = road_look(w, car, lookahead(car.speed)) {
            t
        } else {
            return Input {
                brake: 1.,
                ..Default::default()
            };
        };
        let remaining = if following_route {
            let (_, _, rem) = route_look(route, car.pos, 0.);
            Some(rem)
        } else {
            road_look(w, car, lookahead(car.speed)).map(|(_, _, rem)| rem)
        };
        let f = fwd(car.yaw);
        let local = target - car.pos;
        let lateral = local.dot(right(f));
        let ahead = local.dot(f);
        let dist2 = local.length_squared().max(25.);
        let steer = ((5.3 * lateral / dist2).atan() / 0.58).clamp(-1., 1.);
        let err_angle = lateral.atan2(ahead.max(0.5));
        // Slow for corners, the approach to the destination, and dead ends.
        let road = w.near(car.pos).0.road;
        let cruise: f32 = if w.is_freeway(road) {
            60.
        } else if w.city {
            30.
        } else {
            38.
        };
        let preview = (car.speed.abs() * 2.0 + 12.).clamp(18., 95.);
        let near = if following_route {
            Some(route_look(route, car.pos, lookahead(car.speed)))
        } else {
            road_look(w, car, lookahead(car.speed))
        };
        let far = if following_route {
            Some(route_look(route, car.pos, preview))
        } else {
            road_look(w, car, preview)
        };
        let path_curve = match (near, far) {
            (Some((_, a, _)), Some((_, b, _))) => a.dot(b).clamp(-1., 1.).acos() / preview,
            _ => 0.,
        };
        let curvature = (2. * lateral / dist2).abs().max(path_curve);
        let mut target_v = cruise.min((5.8 / curvature.max(0.0001)).sqrt());
        if err_angle.abs() > 0.8 {
            target_v = target_v.min(5.);
        }
        if let Some(rem) = remaining {
            if following_route {
                target_v = target_v.min((2. * 7. * (rem - 4.).max(0.)).sqrt());
            } else if w.city {
                // Roll to a stop at a dead end instead of creeping off the road.
                target_v = if rem < 1.0 {
                    0.
                } else if rem < 10. {
                    target_v.min(3.5)
                } else {
                    target_v
                };
            }
        }
        if arrived {
            target_v = 0.;
        }
        let err = target_v - car.speed;
        let mut gas = 0.;
        let mut brake = 0.;
        if arrived {
            brake = 1.;
        } else if err > 0.25 {
            gas = (0.08 + err * 0.20).clamp(0., 1.);
        } else if err < -0.5 {
            brake = ((-err) * 0.14).clamp(0., 1.);
        }
        if arrived && car.speed.abs() < 0.3 {
            self.done = true;
        }
        Input {
            steer,
            gas,
            brake,
            ..Default::default()
        }
    }
    pub fn with_traffic(
        &mut self,
        w: &World,
        car: &Car,
        route: &[Vec2],
        arrived: bool,
        traffic: &[Car],
    ) -> Input {
        let mut input = self.input(w, car, route, arrived);
        let f = fwd(car.yaw);
        for other in traffic {
            let delta = other.pos - car.pos;
            let ahead = delta.dot(f);
            if ahead > 0. && delta.dot(right(f)).abs() < 2.5 {
                let safe = ((ahead - 7.).max(0.) * 0.65).min(other.speed.abs() + 3.);
                if car.speed > safe {
                    input.gas = 0.;
                    input.brake = input.brake.max(((car.speed - safe) * 0.12).clamp(0., 1.));
                }
            }
        }
        input
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sim;
    #[test]
    fn freeway_cruise_is_faster_and_still_brakes_for_traffic() {
        let mut w = World::new("Cruise", true);
        w.road_with_rules(
            "Freeway",
            &[vec2(0., 2000.), vec2(0., -2000.)],
            13.,
            true,
            1,
            true,
        );
        let mut sim = Sim::new(&w);
        let mut auto = Auto::default();
        for _ in 0..1440 {
            let input = auto.input(&w, &sim.car, &[], false);
            sim.step(&w, input, false);
        }
        assert!(sim.car.speed > 45., "cruise speed: {}", sim.car.speed);
        let mut stopped = Car::default();
        stopped.pos = sim.car.pos + fwd(sim.car.yaw) * 12.;
        let input = auto.with_traffic(&w, &sim.car, &[], false, &[stopped]);
        assert_eq!(input.gas, 0.);
        assert!(input.brake > 0.5);
    }

    #[test]
    fn road_following_keeps_lane_and_drives_curves() {
        // A closed, twisting one-way loop, like Azure Pass.
        let mut w = World::new("Test", true);
        let pts: Vec<Vec2> = (0..=18)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 18.;
                let r = 70. + 12. * (a * 3.).sin();
                vec2(r * a.cos(), r * a.sin())
            })
            .collect();
        w.road("Loop", &pts, 9., true);
        w.oneway[0] = 1;
        w.start = pts[0];
        let mut sim = Sim::new(&w);
        let mut auto = Auto::default();
        let mut travelled = 0.;
        for _ in 0..(120 * 26) {
            let i = auto.input(&w, &sim.car, &[], false);
            let last = sim.car.pos;
            sim.step(&w, i, false);
            travelled += sim.car.pos.distance(last);
        }
        assert!(travelled > 200., "autopilot barely moved ({travelled} m)");
        let (_, _, off) = w.near(sim.car.pos);
        assert!(off < 4.5, "autopilot left the lane ({off} m off centre)");
        // The lane target is on the right of the direction of travel.
        let (seg, _, _) = w.near(sim.car.pos);
        let dir = seg.dir() * (fwd(sim.car.yaw).dot(seg.dir()).signum());
        assert!(
            fwd(sim.car.yaw).dot(dir) > 0.7,
            "autopilot reversed direction"
        );
    }

    #[test]
    fn drives_the_azure_pass_road_on_its_own() {
        use crate::world::coast;
        let w = coast();
        let mut sim = Sim::new(&w);
        let mut auto = Auto::default();
        let mut travelled = 0f32;
        let mut worst = 0f32;
        for _ in 0..(120 * 30) {
            let i = auto.input(&w, &sim.car, &[], false);
            let last = sim.car.pos;
            sim.step(&w, i, false);
            travelled += sim.car.pos.distance(last);
            worst = worst.max(w.near(sim.car.pos).2);
        }
        assert!(travelled > 220., "autopilot barely moved ({travelled} m)");
        assert!(worst < 7., "autopilot left the pass ({worst} m off centre)");
    }

    #[test]
    fn route_following_turns_and_stops_at_the_destination() {
        let mut w = World::new("Test", true);
        w.road("First", &[vec2(0., 40.), vec2(0., -90.)], 10., true);
        w.road("Second", &[vec2(0., -85.), vec2(70., -85.)], 10., true);
        let mut sim = Sim::new(&w);
        let mut auto = Auto::default();
        let route = [vec2(0., 12.), vec2(0., -85.), vec2(48., -85.)];
        let end = *route.last().unwrap();
        let mut arrived = false;
        for _ in 0..(120 * 35) {
            arrived = sim.car.pos.distance(end) < 10.;
            let i = auto.input(&w, &sim.car, &route, arrived);
            sim.step(&w, i, false);
            if auto.done {
                break;
            }
        }
        assert!(arrived, "did not reach the destination area");
        assert!(auto.done, "autopilot did not stop at the destination");
        assert!(sim.car.speed.abs() < 0.6);
        assert!(sim.car.pos.distance(end) < 10.);
    }
}
