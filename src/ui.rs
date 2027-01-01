use crate::{
    car::*,
    engine::Engine,
    garage::{self, Vehicle},
    mesh::*,
    sim::*,
    wheel::*,
    world::*,
};
use fontdue::{Font, FontSettings};
use glam::*;
use std::f32::consts::*;
const INK: u32 = 0x09121c;
const WHITE: u32 = 0xfefbf4;
const MUTED: u32 = 0xa8bdcc;
const GOLD: u32 = 0xffb653;
const MINT: u32 = 0x58efbf;
const RED: u32 = 0xff633e;
const PAUSE_HEIGHT: f32 = 736.;
const ENGINE_WIDTH: f32 = 81.;
/// Track hit/draw rectangle (logical coordinates) of the pause-menu 0-100 slider.
pub fn accel_slider_geom(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let y0 = (h - PAUSE_HEIGHT) * 0.5;
    (w * 0.5 - 272. + 190., y0 + 441., 300., 26.)
}
pub fn grip_slider_geom(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (x, y, width, height) = accel_slider_geom(w, h);
    (x, y + 50., width, height)
}
pub fn speed_slider_geom(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (x, y, width, height) = accel_slider_geom(w, h);
    (x, y + 100., width, height)
}
pub fn vehicle_at(w: f32, h: f32, x: f32, y: f32) -> Option<isize> {
    let left = w * 0.5 - 272. + 190.;
    let top = (h - PAUSE_HEIGHT) * 0.5 + 570.;
    if !(top..top + 33.).contains(&y) {
        return None;
    }
    if (left..left + 36.).contains(&x) {
        Some(-1)
    } else if ((left + 264.0)..(left + 300.0)).contains(&x) {
        Some(1)
    } else {
        None
    }
}
fn engine_origin(w: f32, h: f32) -> (f32, f32) {
    (w * 0.5 - 132., (h - PAUSE_HEIGHT) * 0.5 + 630.)
}
fn hud_scale(w: f32, h: f32) -> f32 {
    (w / 1250.).min(1.16) + (h / 780.).min(1.) * 0.12
}
pub fn autopilot_at(w: f32, h: f32, x: f32, y: f32) -> bool {
    let scale = hud_scale(w, h);
    (23. ..=251.).contains(&(x * scale)) && (128. ..=165.).contains(&(y * scale))
}
pub fn travel_at(w: f32, h: f32, x: f32, y: f32) -> Option<bool> {
    let left = w * 0.5 - 308. + 36.;
    let top = h * 0.5 - 476. * 0.5 + 138. + 148.;
    if !(top..top + 46.).contains(&y) {
        return None;
    }
    if (left..left + 266.).contains(&x) {
        Some(true)
    } else if (left + 279. ..left + 545.).contains(&x) {
        Some(false)
    } else {
        None
    }
}
pub fn stop_navigation_at(w: f32, h: f32, x: f32, y: f32) -> bool {
    let left = w * 0.5 - 308. + 36.;
    let top = h * 0.5 - 476. * 0.5 + 138. + 148.;
    (left..left + 545.).contains(&x) && (top..top + 46.).contains(&y)
}
fn settings_tab_geom(w: f32, h: f32, wheel: bool) -> (f32, f32) {
    let y = if wheel {
        (h - crate::rig::SIZE.1) * 0.5 + 77.
    } else {
        (h - PAUSE_HEIGHT) * 0.5 + 82.
    };
    (w * 0.5 + 120., y)
}
pub fn settings_tab_at(w: f32, h: f32, x: f32, y: f32, wheel: bool) -> Option<bool> {
    let (left, top) = settings_tab_geom(w, h, wheel);
    if !(top..top + 27.).contains(&y) {
        return None;
    }
    if (left..left + 78.).contains(&x) {
        Some(false)
    } else if (left + 84. ..left + 162.).contains(&x) {
        Some(true)
    } else {
        None
    }
}
pub fn settings_vr_at(w: f32, h: f32, x: f32, y: f32) -> bool {
    let left = w * 0.5 - 308.;
    let top = (h - PAUSE_HEIGHT) * 0.5 + 138. + 9. * 28.5;
    (left + 36. ..left + 580.).contains(&x) && (top - 3. ..top + 25.).contains(&y)
}
#[cfg(test)]
mod navigation_menu_tests {
    use super::travel_at;
    #[test]
    fn autopilot_button_tracks_hud_scaling() {
        for (w, h) in [(1250., 760.), (1600., 1000.), (900., 600.)] {
            let scale = super::hud_scale(w, h);
            assert!(super::autopilot_at(w, h, 137. / scale, 145. / scale));
            assert!(!super::autopilot_at(w, h, 137. / scale, 110. / scale));
            assert!(!super::autopilot_at(w, h, 270. / scale, 145. / scale));
        }
    }
    #[test]
    fn travel_buttons_are_distinct_and_bounded() {
        let (w, h) = (1250., 760.);
        let y = h * 0.5 - 238. + 138. + 170.;
        assert_eq!(travel_at(w, h, w * 0.5 - 308. + 55., y), Some(true));
        assert_eq!(travel_at(w, h, w * 0.5 - 308. + 340., y), Some(false));
        assert_eq!(travel_at(w, h, w * 0.5 - 308. + 311., y), None);
    }
    #[test]
    fn gps_stop_button_has_a_bounded_hit_target() {
        let (w, h) = (1250., 760.);
        let y = h * 0.5 - 238. + 138. + 148. + 20.;
        assert!(super::stop_navigation_at(w, h, w * 0.5, y));
        assert!(!super::stop_navigation_at(w, h, w * 0.5, y + 30.));
    }
    #[test]
    fn general_and_wheel_tabs_have_distinct_click_targets() {
        let (w, h) = (1250., 760.);
        let (x, y) = super::settings_tab_geom(w, h, false);
        assert_eq!(
            super::settings_tab_at(w, h, x + 20., y + 10., false),
            Some(false)
        );
        assert_eq!(
            super::settings_tab_at(w, h, x + 100., y + 10., false),
            Some(true)
        );
        assert_eq!(super::settings_tab_at(w, h, x + 200., y + 10., false), None);
    }
}
pub fn engine_at(w: f32, h: f32, x: f32, y: f32) -> Option<Engine> {
    let (left, top) = engine_origin(w, h);
    let offset = x - left;
    if !(top..top + 32.).contains(&y) || offset < 0. || offset % ENGINE_WIDTH > ENGINE_WIDTH - 5. {
        return None;
    }
    Engine::ALL.get((offset / ENGINE_WIDTH) as usize).copied()
}
struct Glyph {
    uv: Vec2,
    size: Vec2,
    offset: Vec2,
    advance: f32,
}
pub struct Ui {
    pub vs: Vec<[f32; 8]>,
    pub atlas: Vec<u8>,
    glyphs: Vec<Glyph>,
    pub w: f32,
    pub h: f32,
}
impl Ui {
    pub fn new() -> Self {
        let bytes = ["DIN Alternate Bold.ttf", "Arial Bold.ttf", "Verdana.ttf"]
            .iter()
            .find_map(|file| {
                std::fs::read(format!("/System/Library/Fonts/Supplemental/{file}")).ok()
            })
            .expect("macOS system fonts");
        let font = Font::from_bytes(bytes, FontSettings::default()).unwrap();
        let mut atlas = vec![0u8; 1024 * 1024];
        for y in 0..6 {
            for x in 0..6 {
                atlas[y * 1024 + x] = 255;
            }
        }
        let mut glyphs = vec![];
        for (k, ch) in (32u8..=126).map(char::from).chain(['©']).enumerate() {
            let (mt, bitmap) = font.rasterize(ch, 60.);
            let x = k % 12 * 82 + 7;
            let y = k / 12 * 100 + 12;
            for j in 0..mt.height {
                let a = (y + j) * 1024 + x;
                atlas[a..a + mt.width].copy_from_slice(&bitmap[j * mt.width..(j + 1) * mt.width]);
            }
            glyphs.push(Glyph {
                uv: vec2(x as f32, y as f32) / 1024.,
                size: vec2(mt.width as f32, mt.height as f32),
                offset: vec2(mt.xmin as f32, 45. - mt.ymin as f32 - mt.height as f32),
                advance: mt.advance_width,
            });
        }
        Self {
            vs: vec![],
            atlas,
            glyphs,
            w: 1280.,
            h: 800.,
        }
    }
    fn point(&mut self, p: Vec2, uv: Vec2, c: Vec3, a: f32) {
        self.vs.push([
            p.x * 2. / self.w - 1.,
            1. - p.y * 2. / self.h,
            uv.x,
            uv.y,
            c.x,
            c.y,
            c.z,
            a,
        ]);
    }
    fn glyph(&self, c: char) -> &Glyph {
        &self.glyphs[if c == '©' {
            95
        } else if c.is_ascii_graphic() {
            c as usize - 32
        } else {
            0
        }]
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.glyph(c).advance * size / 60.).sum()
    }
    fn text(&mut self, mut x: f32, y: f32, s: &str, size: f32, color: u32) {
        for c in s.chars() {
            let Glyph {
                uv,
                size: sz,
                offset,
                advance,
            } = *self.glyph(c);
            let a = vec2(x, y) + offset * size / 60.;
            for v in [
                Vec2::ZERO,
                Vec2::X,
                Vec2::ONE,
                Vec2::ZERO,
                Vec2::ONE,
                Vec2::Y,
            ] {
                self.point(
                    a + v * sz * (size / 60.),
                    uv + v * sz / 1024.,
                    col(color),
                    1.,
                );
            }
            x += advance * size / 60.;
        }
    }
    fn center(&mut self, x: f32, y: f32, s: &str, size: f32, c: u32) {
        self.text(x - self.width(s, size) * 0.5, y, s, size, c)
    }
    fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, color: u32, alpha: f32) {
        for p in [a, b, c] {
            self.point(p, Vec2::splat(0.003), col(color), alpha);
        }
    }
    fn line(&mut self, a: Vec2, b: Vec2, w: f32, color: u32, alpha: f32) {
        let v = right((b - a).normalize_or_zero()) * w * 0.5;
        self.tri(a - v, a + v, b + v, color, alpha);
        self.tri(a - v, b - v, b + v, color, alpha);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32, a: f32) {
        self.line(vec2(x, y + h * 0.5), vec2(x + w, y + h * 0.5), h, color, a);
    }
    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32, alpha: f32) {
        let center = vec2(x + w / 2., y + h / 2.);
        let pt = |i: usize| {
            let j = i % 28;
            let q = j / 7;
            let a = (q as f32 + (j % 7) as f32 / 6.) * FRAC_PI_2;
            let corner = vec2(
                if q == 0 || q == 3 { x + w - r } else { x + r },
                if q < 2 { y + h - r } else { y + r },
            );
            corner + vec2(a.cos(), a.sin()) * r
        };
        for j in 0..28 {
            self.tri(center, pt(j), pt(j + 1), c, alpha);
        }
    }
    pub fn begin(&mut self, size: (u32, u32)) {
        self.vs.clear();
        let scale = (size.0 as f32 / 1250.).min(size.1 as f32 / 760.);
        self.w = size.0 as f32 / scale;
        self.h = size.1 as f32 / scale;
    }
    fn mini(&mut self, w: &World, c: Car, sim: &Sim, route: &[Vec2]) {
        let center = vec2(120., self.h - 124.);
        self.panel(23., self.h - 217., 194., 194., 15., INK, 0.68);
        let project = |p: Vec2| center + Mat2::from_angle(-c.yaw) * (p - c.pos) * 0.62;
        let top = self.h - 208.;
        let bottom = self.h - 32.;
        let clip = |a: Vec2, b: Vec2| {
            let v = b - a;
            let l = v.length();
            if l < 0.001 {
                return None;
            }
            let t = v / l;
            let mut lo = 0f32;
            let mut hi = l;
            for j in 0..2 {
                let bounds = if j == 0 { (32., 208.) } else { (top, bottom) };
                if t[j].abs() < 0.0001 {
                    if a[j] < bounds.0 || a[j] > bounds.1 {
                        hi = -1.;
                    }
                } else {
                    let m = (bounds.0 - a[j]) / t[j];
                    let n = (bounds.1 - a[j]) / t[j];
                    lo = lo.max(m.min(n));
                    hi = hi.min(m.max(n));
                }
            }
            (hi > lo).then_some((a + t * lo, a + t * hi))
        };
        for s in &w.seg {
            if let Some((a, b)) = clip(project(s.a), project(s.b)) {
                self.line(
                    a,
                    b,
                    (s.width * 0.63).max(2.),
                    if s.road == 0 && !w.city {
                        GOLD
                    } else {
                        0x9aaabc
                    },
                    0.94,
                );
            }
        }
        for points in route.windows(2) {
            if let Some((a, b)) = clip(project(points[0]), project(points[1])) {
                self.line(a, b, 5., MINT, 0.98);
            }
        }
        if let Some(&target) = route.last() {
            let at = center + (project(target) - center).clamp_length_max(77.);
            self.panel(at.x - 4., at.y - 4., 8., 8., 4., GOLD, 1.);
        }
        if sim.race {
            let p = project(w.along(w.route_len * sim.target as f32 / GATES as f32).0);
            let d = (p - center).clamp_length_max(74.);
            self.panel(
                center.x + d.x - 5.,
                center.y + d.y - 5.,
                10.,
                10.,
                5.,
                MINT,
                1.,
            );
        }
        for (size, color) in [(15., INK), (11., WHITE)] {
            let a = center - Vec2::Y * size;
            for s in [-1., 1.] {
                self.tri(
                    a,
                    center + vec2(0.72 * s, 0.83) * size,
                    center + Vec2::Y * size * 0.51,
                    color,
                    1.,
                );
            }
        }
        self.text(39., self.h - 202., "N", 14., WHITE);
        let north = Mat2::from_angle(-c.yaw) * vec2(0., -1.);
        self.line(
            vec2(61., self.h - 196.),
            vec2(61., self.h - 196.) + north * 9.,
            2.5,
            RED,
            1.,
        );
    }
    pub fn hud(
        &mut self,
        w: &World,
        sim: &Sim,
        input: Input,
        wheel: &Wheel,
        mode: usize,
        fps: f32,
        rt: bool,
        feedback: Option<(&str, bool)>,
        autopilot: bool,
        route: &[Vec2],
        destination: Option<&str>,
        guidance: Option<&crate::maps::Guidance>,
        weather: Option<crate::maps::Weather>,
    ) {
        let c = sim.car;
        // Keep the driving UI small on large displays, leaving menu sizes unchanged.
        let original = (self.w, self.h);
        let scale = hud_scale(self.w, self.h);
        self.w *= scale;
        self.h *= scale;
        let x = self.w;
        let y = self.h;
        self.mini(w, c, sim, route);
        self.panel(23., 22., 227., 63., 15., INK, 0.84);
        for j in 0..3 {
            let a = vec2(39. + j as f32 * 8., 51.);
            self.line(
                a,
                a + vec2(6., -16.),
                5.,
                if j == 2 { GOLD } else { RED },
                1.,
            );
        }
        self.text(
            76.,
            33.,
            if rt { "ULTRA   /   RT" } else { "ROADBOUND" },
            22.,
            WHITE,
        );
        if let Some(weather) = weather {
            let label = format!("{}   /   {:.0} C", weather.description, weather.temperature);
            let width = self.width(&label, 15.) + 24.;
            self.panel(x - width - 23., 74., width, 29., 8., INK, 0.77);
            self.text(x - width - 11., 81., &label, 15., WHITE);
        }
        let (label, color) = if wheel.live.is_none() {
            ("KEYBOARD", MUTED)
        } else if wheel.armed {
            ("G29  /  USB", MINT)
        } else {
            ("LIFT GAS", GOLD)
        };
        self.text(40., 60., label, 14., color);
        if fps > 0. {
            self.text(143., 60., &format!("{:.0} FPS", fps), 14., MUTED);
        }
        if let Some((label, active)) = feedback {
            self.panel(23., 93., 131., 29., 9., INK, 0.84);
            self.center(88.5, 100., label, 14., if active { MINT } else { GOLD });
        }
        self.panel(
            23.,
            128.,
            228.,
            37.,
            9.,
            if autopilot { 0x185a51 } else { INK },
            0.94,
        );
        self.center(
            137.,
            140.,
            if autopilot {
                "DISENGAGE AUTOPILOT  [O]"
            } else {
                "ENGAGE AUTOPILOT  [O]"
            },
            14.,
            if autopilot { MINT } else { WHITE },
        );
        self.panel(x - 278., 22., 255., 43., 12., INK, 0.8);
        self.text(
            x - 259.,
            36.,
            "M   Travel      C   View      Esc   Menu",
            15.,
            WHITE,
        );
        let road = &w.roads[sim.road.min(w.roads.len() - 1)];
        let tag = if sim.race {
            format!(
                "GATE  {:02} / 12      {:02}:{:05.2}",
                sim.target,
                (sim.elapsed / 60.) as u32,
                sim.elapsed % 60.
            )
        } else if let Some(t) = sim.finished {
            format!(
                "FINISH   {:.2} s      BEST   {:.2} s",
                t,
                sim.best.unwrap_or(t)
            )
        } else if sim.off {
            "OFF ROAD    /    R  Recover".to_owned()
        } else if let (Some(destination), Some(g)) = (destination, guidance) {
            if g.arrived {
                format!("GPS   /   Arrived near {destination}")
            } else {
                format!(
                    "GPS   /   {destination}   {:.1} km by road",
                    g.metres_left / 1000.
                )
            }
        } else if w.city {
            format!("{}   /   {}", w.name, road)
        } else {
            format!("{}   /   {}", road, CAMERAS[mode])
        };
        let tag: String = tag.chars().take(49).collect();
        let width = self.width(&tag, 19.) + 54.;
        self.panel((x - width) / 2., 22., width, 43., 14., INK, 0.78);
        self.center(
            x / 2.,
            35.,
            &tag,
            19.,
            if sim.race || sim.off { GOLD } else { WHITE },
        );
        if let Some(center) = w.center {
            let (lat, lon) = crate::maps::moved(center, c.pos);
            let position = format!("OSM  {lat:.5}, {lon:.5}   /   ~1.8 km loaded area");
            let width = self.width(&position, 13.) + 28.;
            self.panel((x - width) / 2., 70., width, 26., 8., INK, 0.72);
            self.center(x / 2., 76., &position, 13., MINT);
        }
        if let Some(g) = guidance {
            // Windshield-style HUD in cockpit, compact turn banner in chase.
            // It remains readable without relying on the tiny 3D display.
            let (bx, by, bw) = (23., 139., if mode == 1 { 416. } else { 395. });
            self.panel(
                bx,
                by,
                bw,
                89.,
                13.,
                INK,
                if mode == 1 { 0.67 } else { 0.86 },
            );
            self.rect(
                bx + 14.,
                by + 14.,
                4.,
                60.,
                if g.off_route { GOLD } else { MINT },
                1.,
            );
            let turn = if g.metres_to_turn >= 1000. {
                format!("{:.1} km", g.metres_to_turn / 1000.)
            } else {
                format!("{:.0} m", g.metres_to_turn)
            };
            self.text(bx + 30., by + 9., &turn, 29., MINT);
            let arrow = vec2(bx + bw - 49., by + 29.);
            let color = if g.off_route { GOLD } else { MINT };
            match g.direction {
                crate::maps::Turn::Left | crate::maps::Turn::Right => {
                    let side = if g.direction == crate::maps::Turn::Left {
                        -1.
                    } else {
                        1.
                    };
                    self.line(
                        arrow + vec2(-side * 12., 13.),
                        arrow + vec2(-side * 12., -1.),
                        5.,
                        color,
                        1.,
                    );
                    self.line(
                        arrow + vec2(-side * 12., -1.),
                        arrow + vec2(side * 12., -1.),
                        5.,
                        color,
                        1.,
                    );
                    self.line(
                        arrow + vec2(side * 12., -1.),
                        arrow + vec2(side * 4., -9.),
                        5.,
                        color,
                        1.,
                    );
                    self.line(
                        arrow + vec2(side * 12., -1.),
                        arrow + vec2(side * 4., 7.),
                        5.,
                        color,
                        1.,
                    );
                }
                _ => {
                    self.line(arrow + vec2(0., 12.), arrow + vec2(0., -12.), 5., color, 1.);
                    self.line(
                        arrow + vec2(0., -12.),
                        arrow + vec2(-8., -4.),
                        5.,
                        color,
                        1.,
                    );
                    self.line(arrow + vec2(0., -12.), arrow + vec2(8., -4.), 5., color, 1.);
                }
            }
            let instruction: String = g.instruction.chars().take(38).collect();
            self.text(bx + 30., by + 42., &instruction, 18., WHITE);
            self.text(
                bx + 30.,
                by + 67.,
                &format!(
                    "{:.1} km left  /  ~{} min  /  OSRM",
                    g.metres_left / 1000.,
                    g.eta_minutes
                ),
                13.,
                MUTED,
            );
        }
        if mode == 1 {
            // Compact driver readout sits above the windshield: do not cover
            // the live exterior-camera composite on the center display.
            self.panel(x - 202., 91., 179., 99., 12., INK, 0.78);
            self.text(
                x - 189.,
                99.,
                &format!("{:03} km/h", (c.speed.abs() * 3.6).round() as u32),
                25.,
                WHITE,
            );
            self.text(
                x - 189.,
                137.,
                &format!(
                    "{}  /  GRIP {:.1}x",
                    if c.neutral {
                        "N".to_string()
                    } else if c.rev {
                        "R".to_string()
                    } else if c.manual {
                        c.gear().to_string()
                    } else {
                        format!("D{}", c.gear())
                    },
                    sim.grip_scale
                ),
                13.,
                MINT,
            );
            for (i, (name, level, color)) in [
                ("G", input.gas, MINT),
                ("B", input.brake, RED),
                ("C", input.clutch, 0x75b6ee),
            ]
            .into_iter()
            .enumerate()
            {
                let xx = x - 188. + i as f32 * 57.;
                self.text(xx, 158., name, 12., MUTED);
                self.rect(xx + 13., 164., 33., 4., WHITE, 0.22);
                self.rect(xx + 13., 164., 33. * level, 4., color, 1.);
            }
            (self.w, self.h) = original;
            return;
        }
        self.panel(x - 266., y - 176., 243., 153., 15., INK, 0.72);
        if c.damage > 0. {
            self.panel(x - 266., y - 214., 243., 31., 9., INK, 0.82);
            let status = if c.damage >= 0.80 {
                "CRITICAL"
            } else if c.damage >= 0.50 {
                "HEAVY"
            } else {
                "DAMAGE"
            };
            let label = format!("{status}  {:02.0}%   /   R Repair", c.damage * 100.);
            self.center(
                x - 144.5,
                y - 206.,
                &label,
                15.,
                if c.damage >= 0.50 { RED } else { GOLD },
            );
        }
        let speed = format!("{:03}", (c.speed.abs() * 3.6).round() as u32);
        self.text(x - 248., y - 153., &speed, 68., WHITE);
        self.text(x - 126., y - 120., "km/h", 17., MUTED);
        self.panel(x - 81., y - 150., 40., 49., 9., 0x29404c, 1.);
        self.center(
            x - 61.,
            y - 136.,
            &if c.neutral {
                "N".to_owned()
            } else if c.rev {
                "R".to_string()
            } else if c.manual {
                c.gear().to_string()
            } else {
                format!("D{}", c.gear())
            },
            24.,
            MINT,
        );
        for i in 0..24 {
            let t = i as f32 / 24.;
            self.rect(
                x - 246. + i as f32 * 8.6,
                y - 89.,
                6.,
                7.,
                if t > 0.8 { RED } else { GOLD },
                if t < c.rpm() / 8000. { 1. } else { 0.18 },
            );
        }
        let pedals = wheel.live.is_some() || c.manual || input.gate.is_some();
        let (spacing, bar) = if pedals { (55., 45.) } else { (73., 59.) };
        let meters = [
            ("TURN", input.steer, WHITE),
            ("GAS", input.gas, MINT),
            ("BRAKE", input.brake, RED),
            ("CLUTCH", input.clutch, 0x75b6ee),
        ];
        let count = if pedals { 4 } else { 3 };
        for (i, &(k, val, clr)) in meters[..count].iter().enumerate() {
            let p = x - 246. + i as f32 * spacing;
            self.text(p, y - 68., k, 12., MUTED);
            self.rect(p, y - 47., bar, 4., WHITE, 0.21);
            if i == 0 {
                self.rect(p + (bar - 4.) * (val + 1.) * 0.5, y - 49., 4., 8., clr, 1.)
            } else {
                self.rect(p, y - 47., bar * val, 4., clr, 1.)
            }
        }
        (self.w, self.h) = original;
    }
    pub fn credits(&mut self, weather: bool, cover: bool, route: bool) {
        let (x, y) = (self.w, self.h);
        let mut label =
            String::from("OpenFreeMap  © OpenMapTiles  © OpenStreetMap contributors / ODbL");
        if cover {
            label.push_str("  /  ESA WorldCover 2021");
        }
        if route {
            label.push_str("  /  OSRM");
        }
        if weather {
            label.push_str("  /  Open-Meteo");
        }
        let width = self.width(&label, 13.) + 28.;
        self.panel((x - width) / 2., y - 37., width, 26., 7., INK, 0.77);
        self.center(x / 2., y - 30., &label, 14., WHITE);
    }
    pub fn toast(&mut self, txt: &str) {
        let w = self.width(txt, 18.) + 52.;
        self.panel((self.w - w) * 0.5, self.h - 97., w, 41., 12., INK, 0.91);
        self.center(self.w * 0.5, self.h - 84., txt, 18., WHITE);
    }
    fn menu_frame(&mut self, title: &str, tag: &str, height: f32, footer: &str) -> (f32, f32) {
        self.rect(0., 0., self.w, self.h, 0x070f1c, 0.46);
        let x = self.w * 0.5 - 308.;
        let y = self.h * 0.5 - height * 0.5;
        self.panel(x, y, 616., height, 22., INK, 0.96);
        self.text(x + 36., y + 31., tag, 15., GOLD);
        self.text(x + 36., y + 62., title, 41., WHITE);
        self.rect(x + 36., y + 116., 544., 1., WHITE, 0.2);
        self.text(x + 36., y + height - 46., footer, 17., MUTED);
        (x + 36., y + 138.)
    }
    fn menu(&mut self, title: &str, tag: &str) -> (f32, f32) {
        self.menu_frame(title, tag, 476., "ESC    Return to road")
    }
    pub fn pause(
        &mut self,
        traffic: bool,
        sound: bool,
        city: bool,
        rt: bool,
        wet: bool,
        accel_time: f32,
        top_speed_kmh: f32,
        engine: Engine,
        grip: f32,
        vehicle: Vehicle,
        vr_on: bool,
    ) {
        let (x, y) = self.menu_frame(
            "Settings",
            "ROADBOUND    /    PAUSED",
            PAUSE_HEIGHT,
            "G / ESC  Close   /   J  Wheel section",
        );
        let graphics = format!(
            "Ray tracing {}     /     {} pavement",
            if rt { "on" } else { "off" },
            if wet { "Wet" } else { "Dry" }
        );
        for (j, (k, text)) in [
            ("WASD", "Hold S to reverse / Space Handbrake / B Gear"),
            ("C   /   V", "Camera / Paint / O Autopilot"),
            (
                "J   /   Z",
                "Open wheel section     /     Set current wheel center",
            ),
            ("M   /   U", "Travel     /     GPS route on real-world maps"),
            ("N   /   R", "Day / golden / night    /    Repair"),
            (
                "T",
                if city {
                    "Time trial available on Azure Pass"
                } else {
                    "Start or restart a time trial"
                },
            ),
            (
                "Y",
                if traffic {
                    "NPC traffic on"
                } else {
                    "NPC traffic off"
                },
            ),
            (
                "K   /   F",
                if sound {
                    "Mute engine     /     Full screen"
                } else {
                    "Enable engine     /     Full screen"
                },
            ),
            ("L   /   P", graphics.as_str()),
            ("H   /   Q", "Hide instruments     /     Quit"),
            (
                "VR",
                if vr_on {
                    "Quest USB bridge on (click to stop)"
                } else {
                    "Quest USB bridge off (click to start)"
                },
            ),
        ]
        .iter()
        .enumerate()
        {
            let a = y + j as f32 * 28.5;
            self.text(x, a, k, 18., MINT);
            self.text(x + 111., a, text, 17., WHITE);
        }
        // 0-100 km/h launch-time slider (logarithmic: 0.1 s .. 100 s).
        let (gx, gy, gw, gh) = accel_slider_geom(self.w, self.h);
        let t = ((accel_time.clamp(0.1, 100.) * 10.).log10() / 3.).clamp(0., 1.);
        self.text(x, gy + 1., "0-100 km/h", 17., MINT);
        let cy = gy + gh * 0.5;
        self.rect(gx, cy - 3.5, gw, 7., WHITE, 0.19);
        self.rect(gx, cy - 3.5, gw * t, 7., GOLD, 1.);
        self.panel(gx + gw * t - 8., cy - 11., 16., 22., 5., WHITE, 1.);
        let val = if accel_time < 9.95 {
            format!("{accel_time:.1} s")
        } else {
            format!("{accel_time:.0} s")
        };
        self.text(x + 544. - self.width(&val, 17.), gy + 1., &val, 17., WHITE);
        let (gx, gy, gw, gh) = grip_slider_geom(self.w, self.h);
        let t = garage::grip_position(grip);
        self.text(x, gy + 1., "Tire grip", 17., MINT);
        let cy = gy + gh * 0.5;
        self.rect(gx, cy - 3.5, gw, 7., WHITE, 0.19);
        self.rect(gx, cy - 3.5, gw * t, 7., MINT, 1.);
        self.panel(gx + gw * t - 8., cy - 11., 16., 22., 5., WHITE, 1.);
        let label = if grip < 10. {
            format!("{grip:.2}x")
        } else {
            format!("{grip:.0}x")
        };
        self.text(
            x + 544. - self.width(&label, 17.),
            gy + 1.,
            &label,
            17.,
            WHITE,
        );
        let (gx, gy, gw, gh) = speed_slider_geom(self.w, self.h);
        let t = ((top_speed_kmh.clamp(60., 1000.) / 60.).ln() / (1000f32 / 60.).ln()).clamp(0., 1.);
        self.text(x, gy + 1., "Top speed / equal gear steps", 17., MINT);
        let cy = gy + gh * 0.5;
        self.rect(gx, cy - 3.5, gw, 7., WHITE, 0.19);
        self.rect(gx, cy - 3.5, gw * t, 7., GOLD, 1.);
        self.panel(gx + gw * t - 8., cy - 11., 16., 22., 5., WHITE, 1.);
        let speed_label = format!("{top_speed_kmh:.0} km/h");
        self.text(
            x + 544. - self.width(&speed_label, 17.),
            gy + 1.,
            &speed_label,
            17.,
            WHITE,
        );
        let left = gx;
        let top = (self.h - PAUSE_HEIGHT) * 0.5 + 570.;
        self.text(x, top + 7., "Body  /  X", 17., MINT);
        self.panel(left, top, 300., 33., 7., WHITE, 0.10);
        self.center(left + 18., top + 7., "<", 20., MINT);
        self.center(left + 150., top + 8., vehicle.label(), 18., WHITE);
        self.center(left + 282., top + 7., ">", 20., MINT);
        self.text(
            x,
            top + 43.,
            "Import OBJ cars: see README / Custom cars (restart to load)",
            14.,
            MUTED,
        );
        let (left, top) = engine_origin(self.w, self.h);
        self.text(x, top + 7., "Engine  /  E", 17., MINT);
        for (i, preset) in Engine::ALL.into_iter().enumerate() {
            let bx = left + i as f32 * ENGINE_WIDTH;
            let selected = preset == engine;
            self.panel(
                bx,
                top,
                ENGINE_WIDTH - 5.,
                32.,
                8.,
                if selected { MINT } else { WHITE },
                if selected { 0.22 } else { 0.08 },
            );
            self.center(
                bx + (ENGINE_WIDTH - 5.) * 0.5,
                top + 7.,
                preset.label(),
                16.,
                if selected { MINT } else { WHITE },
            );
        }
        self.text(left, top + 39., engine.description(), 15., MUTED);
    }
    pub fn settings_tabs(&mut self, wheel: bool) {
        let (x, y) = settings_tab_geom(self.w, self.h, wheel);
        for (i, (label, active)) in [("DRIVE", !wheel), ("WHEEL", wheel)]
            .into_iter()
            .enumerate()
        {
            let bx = x + i as f32 * 84.;
            self.panel(
                bx,
                y,
                78.,
                27.,
                7.,
                if active { MINT } else { WHITE },
                if active { 0.24 } else { 0.10 },
            );
            self.center(
                bx + 39.,
                y + 6.,
                label,
                13.,
                if active { MINT } else { WHITE },
            );
        }
    }
    pub fn travel(&mut self, query: &str, busy: bool, error: &str, gps: bool, on_map: bool) {
        let (x, y) = if gps {
            self.menu("Set a destination", "GPS    /    OSRM")
        } else {
            self.menu("Where to?", "TRAVEL    /    WORLD ROADS")
        };
        self.text(
            x,
            y,
            "Enter a town, landmark, or latitude and longitude.",
            19.,
            WHITE,
        );
        self.panel(x, y + 35., 545., 54., 10., 0x243644, 1.);
        self.text(
            x + 14.,
            y + 52.,
            &if query.is_empty() {
                "Try Monaco, Kyoto or San Francisco".into()
            } else {
                format!("{query}|")
            },
            21.,
            if query.is_empty() { MUTED } else { WHITE },
        );
        self.text(
            x,
            y + 109.,
            if busy {
                "Finding roads and route..."
            } else if gps {
                "RETURN  Navigate     /     TAB  Clear route"
            } else if query.trim().is_empty() {
                "Type your full destination, then choose:"
            } else {
                "Click a button or press Return to Navigate:"
            },
            18.,
            MINT,
        );
        if !gps {
            for (i, (title, subtitle)) in [
                (
                    "NAVIGATE",
                    if on_map {
                        "Turn-by-turn from here"
                    } else {
                        "Load a starting map first"
                    },
                ),
                ("DRIVE THERE", "Load destination for free driving"),
            ]
            .into_iter()
            .enumerate()
            {
                let bx = x + i as f32 * 279.;
                self.panel(
                    bx,
                    y + 148.,
                    266.,
                    46.,
                    9.,
                    if i == 0 { MINT } else { GOLD },
                    0.21,
                );
                self.text(bx + 13., y + 158., title, 17., WHITE);
                self.text(bx + 13., y + 181., subtitle, 12., MUTED);
            }
        } else {
            self.panel(x, y + 148., 545., 46., 9., RED, 0.94);
            self.center(x + 272.5, y + 158., "STOP NAVIGATION", 18., WHITE);
        }
        self.text(x, y + 205., error, 16., GOLD);
        let notes = if gps {
            [
                "Follow the teal route and next-turn HUD.",
                "Route and maneuvers use OSRM / OpenStreetMap.",
                "© OpenStreetMap contributors   /   OSRM routing",
            ]
        } else {
            [
                "Finish typing, then click Navigate or Drive there. Return navigates.",
                "Place lookup uses Nominatim; streets come from OpenFreeMap.",
                "© OpenStreetMap contributors   /   openstreetmap.org/copyright",
            ]
        };
        for (j, s) in notes.iter().enumerate() {
            self.text(x, y + 230. + j as f32 * 21., s, 15., MUTED);
        }
    }
    fn action(&mut self, x: f32, y: f32, width: f32, label: &str, primary: bool) {
        self.panel(
            x,
            y,
            width,
            45.,
            10.,
            if primary { MINT } else { 0x253444 },
            1.,
        );
        self.center(
            x + width * 0.5,
            y + 13.,
            label,
            18.,
            if primary { INK } else { WHITE },
        );
    }
    fn toggle(&mut self, x: f32, y: f32, on: bool) {
        self.panel(x, y, 58., 28., 14., if on { MINT } else { 0x48596c }, 1.);
        self.panel(
            x + if on { 33. } else { 3. },
            y + 3.,
            22.,
            22.,
            11.,
            if on { INK } else { WHITE },
            1.,
        );
    }
    pub fn settings(&mut self, s: &Setup, wheel: &Wheel, rig: &crate::rig::Rig) {
        use crate::rig::*;
        let (width, height) = SIZE;
        let (x, y) = ((self.w - width) * 0.5, (self.h - height) * 0.5);
        self.rect(0., 0., self.w, self.h, 0x050a10, 0.62);
        self.panel(x, y, width, height, 24., 0x0c141f, 0.992);
        self.text(x + 30., y + 23., "ROADBOUND    /    CONTROLS", 15., MINT);
        self.text(x + 29., y + 47., "Logitech G29", 36., WHITE);
        let connected = wheel.live.is_some();
        let status = if connected { MINT } else { GOLD };
        self.panel(x + 831., y + 34., 198., 37., 18., status, 0.105);
        self.panel(x + 848., y + 48., 9., 9., 4.5, status, 1.);
        self.text(
            x + 870.,
            y + 44.,
            if connected {
                "USB connected"
            } else {
                "Waiting for USB"
            },
            17.,
            status,
        );
        self.panel(x + 27., y + 105., 343., 456., 16., 0x15222f, 1.);
        self.text(x + 49., y + 126., "LIVE INPUT", 15., MUTED);
        let buttons = wheel.live.map(|r| r.buttons).unwrap_or(0);
        let mut input = Input::default();
        let mut physical = 0.;
        let mut clutch = 0.;
        if let Some(r) = wheel.live {
            let raw = wheel.profile.calibrated(r);
            physical = raw.steer;
            input = rig.tune.wheel_input(&wheel.profile, r);
            let profile = if rig.calibrating && s.captures_clutch() {
                &s.draft
            } else {
                &wheel.profile
            };
            clutch = profile.clutch(r);
        }
        let readout = if buttons != 0 {
            format!("Button {}", buttons.trailing_zeros() + 1)
        } else {
            format!("{:+.0} deg", physical * 450.)
        };
        self.text(
            x + 349. - self.width(&readout, 18.),
            y + 125.,
            &readout,
            18.,
            MINT,
        );
        let center = vec2(x + 198., y + 256.);
        let rim = |a: f32, r: f32| center + vec2(a.sin(), -a.cos()) * r;
        let rotation = physical * PI * 2.5;
        for i in 0..96 {
            let a = TAU * i as f32 / 96.;
            let b = a + TAU / 96.;
            self.line(rim(a, 82.), rim(b, 82.), 16., 0x050b10, 1.);
            self.line(rim(a, 86.), rim(b, 86.), 2., 0x42515f, 1.);
            if i % 4 == 0 {
                self.line(
                    rim(a, 96.),
                    rim(a, if i % 12 == 0 { 103. } else { 99. }),
                    2.,
                    MUTED,
                    0.71,
                );
            }
        }
        for a in [1.43, PI, -1.43] {
            self.line(
                center,
                rim(rotation + a, 79.),
                if a == PI { 21. } else { 27. },
                0x3c4d5d,
                1.,
            );
            self.line(center, rim(rotation + a, 76.), 15., 0x0a1119, 1.);
        }
        for a in [-1.43, 1.43] {
            for j in 0..3 {
                let p = rim(rotation + a + (j as f32 - 1.) * 0.147, 53.);
                self.panel(
                    p.x - 3.5,
                    p.y - 3.5,
                    7.,
                    7.,
                    3.5,
                    if buttons & (1 << (j + if a > 0. { 0 } else { 3 })) != 0 {
                        MINT
                    } else {
                        0x8196a7
                    },
                    1.,
                );
            }
        }
        self.panel(center.x - 34., center.y - 34., 68., 68., 34., 0x475969, 1.);
        self.panel(center.x - 31., center.y - 31., 62., 62., 31., 0x0c131d, 1.);
        self.line(rim(rotation, 74.), rim(rotation, 90.), 7., MINT, 1.);
        self.center(
            center.x,
            center.y - 9.,
            &format!("{:.0}%", input.steer.abs() * 100.),
            19.,
            WHITE,
        );
        self.rect(x + 52., y + 373., 293., 5., WHITE, 0.12);
        let len = 146. * input.steer;
        self.rect(center.x + len.min(0.), y + 373., len.abs(), 5., MINT, 1.);
        self.rect(center.x - 1., y + 369., 2., 13., WHITE, 1.);
        for (i, (name, v, color)) in [
            ("Clutch", clutch, 0x75b6ee),
            ("Brake", input.brake, 0xff754f),
            ("Gas", input.gas, MINT),
        ]
        .into_iter()
        .enumerate()
        {
            let row = y + 401. + i as f32 * 46.;
            self.text(x + 51., row, name, 17., WHITE);
            self.text(x + 288., row, &format!("{:3.0}%", v * 100.), 16., color);
            self.rect(x + 51., row + 24., 291., 6., WHITE, 0.1);
            self.rect(x + 51., row + 24., 291. * v, 6., color, 1.);
        }
        self.rect(x + 25., y + 578., 1010., 1., WHITE, 0.1);
        if rig.calibrating {
            let steps: &[&str] = if s.clutch_only {
                &[
                    "Release the clutch completely.",
                    "Press the clutch all the way down.",
                ]
            } else {
                &[
                    "Center the wheel and release all pedals.",
                    "Turn right to your preferred full lock.",
                    "Center the wheel and press only the gas.",
                    "Release the gas and press only the brake.",
                    "Release the brake and press only the clutch.",
                ]
            };
            self.text(
                x + 414.,
                y + 118.,
                if s.clutch_only {
                    "Clutch calibration"
                } else {
                    "Calibration"
                },
                30.,
                WHITE,
            );
            for (i, label) in steps.iter().enumerate() {
                let row = y + 175. + i as f32 * 60.;
                let active = i == s.step;
                self.panel(
                    x + 409.,
                    row,
                    621.,
                    53.,
                    10.,
                    if active { 0x204b46 } else { 0x172331 },
                    1.,
                );
                self.center(
                    x + 445.,
                    row + 16.,
                    &format!("{:02}", i + 1),
                    20.,
                    if i <= s.step { MINT } else { MUTED },
                );
                self.text(
                    x + 482.,
                    row + 16.,
                    label,
                    20.,
                    if active { WHITE } else { MUTED },
                );
            }
            self.text(
                x + 412.,
                y + 489.,
                "Hold the highlighted position, then press Return.",
                18.,
                WHITE,
            );
            self.text(
                x + 412.,
                y + 519.,
                if s.error.is_empty() && s.clutch_only {
                    "Only the clutch calibration will change."
                } else if s.error.is_empty() {
                    "Backspace restores the factory mapping."
                } else {
                    s.error
                },
                16.,
                GOLD,
            );
            if s.can_skip_clutch() {
                self.action(x + 413., y + 595., 173., "S    Skip clutch", false);
            }
            self.action(x + 598., y + 595., 218., "Cancel", false);
            self.action(
                x + 829.,
                y + 595.,
                202.,
                if s.captures_clutch() {
                    "Save calibration"
                } else {
                    "Capture"
                },
                true,
            );
            return;
        }
        self.panel(x + 409., y + 106., 624., 45., 12., 0x172432, 1.);
        for (i, name) in TABS.iter().enumerate() {
            let tx = x + 409. + i as f32 * TAB_WIDTH;
            if i == rig.tab {
                self.panel(tx + 3., y + 109., TAB_WIDTH - 6., 39., 10., 0x2c4250, 1.);
            }
            self.center(
                tx + TAB_WIDTH * 0.5,
                y + 119.,
                name,
                18.,
                if i == rig.tab { MINT } else { MUTED },
            );
        }
        for i in 0..ROWS[rig.tab] {
            let row = y + 168. + i as f32 * 52.;
            if rig.row == i {
                self.panel(x + 409., row, 624., 49., 8., 0x192a3a, 1.);
            }
            let label = match rig.tab {
                0 => LABELS[i],
                1 => ["Steering spring", "Strength"][i],
                2 => ACTIONS[i],
                _ => ["Transmission", "Manual gearbox"][i],
            };
            self.text(x + 424., row + 15., label, 19., WHITE);
            match (rig.tab, i) {
                (0, 6) => self.toggle(x + 956., row + 10., rig.tune.invert),
                (1, 0) => self.toggle(x + 956., row + 10., rig.tune.feedback_enabled),
                (3, _) => {
                    let choices: &[(&str, bool)] = if i == 0 {
                        &Transmission::OPTIONS
                            .map(|mode| (mode.label(), rig.tune.transmission == mode))
                    } else {
                        &[
                            ("5-speed", rig.tune.five_speed),
                            ("6-speed", !rig.tune.five_speed),
                        ]
                    };
                    for (j, &(label, selected)) in choices.iter().enumerate() {
                        let left = x + SHIFTER_CHOICE_X + j as f32 * SHIFTER_CHOICE_W;
                        let color = if selected { MINT } else { MUTED };
                        self.panel(
                            left,
                            row + 7.,
                            SHIFTER_CHOICE_W - 5.,
                            35.,
                            8.,
                            color,
                            if selected { 0.23 } else { 0.10 },
                        );
                        self.center(
                            left + (SHIFTER_CHOICE_W - 5.) * 0.5,
                            row + 15.,
                            label,
                            17.,
                            color,
                        );
                    }
                }
                (2, _) => {
                    let b = rig.tune.buttons[i];
                    let waiting = rig.listening == Some(i);
                    let pressed = rig.tune.action_buttons(buttons) & (1 << b) != 0;
                    let c = if waiting {
                        GOLD
                    } else if pressed {
                        MINT
                    } else {
                        0xaac8df
                    };
                    self.panel(x + 793., row + 7., 223., 35., 8., c, 0.13);
                    let value = if waiting {
                        "Press a wheel button".to_owned()
                    } else {
                        format!("Button {}", b + 1)
                    };
                    self.center(x + 904., row + 15., &value, 17., c);
                }
                _ => {
                    let k = if rig.tab == 1 { 6 } else { i };
                    let t = rig.tune.fraction(k);
                    let l = x + 653.;
                    self.rect(l, row + 22., 277., 5., 0x445565, 1.);
                    self.rect(l, row + 22., 277. * t, 5., MINT, 1.);
                    self.panel(l + 277. * t - 8., row + 16., 17., 17., 8.5, MINT, 1.);
                    let v = rig.tune.value_text(k);
                    self.text(x + 1019. - self.width(&v, 17.), row + 16., &v, 17., MINT);
                }
            }
        }
        if rig.tab == 1 {
            self.panel(x + 409., y + 285., 624., 231., 14., 0x172432, 1.);
            self.text(
                x + 430.,
                y + 306.,
                rig.feedback_status(),
                23.,
                if rig.motor.is_some() { MINT } else { GOLD },
            );
            for (j, l) in [
                "Center the G29 and release the accelerator to connect.",
                "Resistance builds with speed and eases as the tires slip.",
                "The spring starts above 3 km/h. Strength is limited to 25%.",
                "Press I to turn it off immediately. Pausing stops the force.",
                "If the motor is busy, close the app using it and wait.",
            ]
            .iter()
            .enumerate()
            {
                self.text(x + 430., y + 351. + j as f32 * 29., l, 17., WHITE);
            }
        }
        if rig.tab == 3 {
            use crate::wheel::Gate;
            let paddles = rig.tune.transmission == Transmission::Paddles;
            self.panel(x + 409., y + 285., 624., 233., 14., 0x172432, 1.);
            self.text(
                x + 430.,
                y + 302.,
                if paddles {
                    "G29 Paddle Shifters"
                } else {
                    "Driving Force Shifter"
                },
                23.,
                WHITE,
            );
            if paddles {
                for (j, label) in ["Left  -", "Right  +"].into_iter().enumerate() {
                    let pressed =
                        rig.tune.action_buttons(buttons) & (1 << rig.tune.buttons[4 + j]) != 0;
                    let left = x + 812. + j as f32 * 101.;
                    let color = if pressed { MINT } else { MUTED };
                    self.panel(
                        left,
                        y + 297.,
                        94.,
                        32.,
                        8.,
                        color,
                        if pressed { 0.25 } else { 0.10 },
                    );
                    self.center(left + 47., y + 304., label, 16., color);
                }
            }
            self.text(
                x + 430.,
                y + 340.,
                if paddles {
                    "Right paddle shifts up. Left paddle shifts down."
                } else {
                    "Move the lever to check the mapped gear."
                },
                17.,
                MUTED,
            );
            let gate = wheel.live.map(|r| {
                if paddles {
                    rig.paddle_gate
                } else {
                    rig.tune.lever_gate(r)
                }
            });
            for (i, slot) in [
                Gate::Forward(1),
                Gate::Forward(2),
                Gate::Forward(3),
                Gate::Forward(4),
                Gate::Forward(5),
                Gate::Forward(6),
                Gate::Neutral,
                Gate::Reverse,
            ]
            .into_iter()
            .filter(|&slot| !rig.tune.five_speed || slot != Gate::Forward(6))
            .enumerate()
            {
                let left = x + 430. + i as f32 * 73.;
                let selected = gate == Some(slot);
                let color = if selected { MINT } else { MUTED };
                self.panel(
                    left,
                    y + 372.,
                    64.,
                    52.,
                    8.,
                    color,
                    if selected { 0.24 } else { 0.08 },
                );
                self.center(left + 32., y + 384., &slot.to_string(), 24., color);
            }
            self.text(
                x + 430.,
                y + 442.,
                if paddles {
                    "At a stop, tap left to go from 1 to N to R. Tap right to return."
                } else if connected {
                    "Clutch pedal disengages drive. Neutral lets the car coast."
                } else {
                    "Connect the lever to your G29 wheel base."
                },
                17.,
                WHITE,
            );
            self.text(
                x + 430.,
                y + 475.,
                if paddles {
                    "Pull both paddles together to select neutral."
                } else if rig.tune.five_speed {
                    "In 5-speed mode, the sixth lever position selects reverse."
                } else {
                    "Use 5-speed if your shifter only has five forward gears."
                },
                17.,
                MUTED,
            );
        }
        let msg = if rig.message.is_empty() {
            [
                "Drag to adjust    /    Tab switches panels    /    Arrows fine-tune",
                "Save & drive remembers the switch. The motor stays off during setup.",
                "Select an action and press a wheel button. Used buttons swap.",
                "Click a choice or use the arrow keys, then Save & drive.",
            ][rig.tab]
        } else {
            rig.message
        };
        self.text(
            x + 413.,
            y + 544.,
            msg,
            16.,
            if rig.message.is_empty() { MUTED } else { GOLD },
        );
        self.action(x + 28., y + 595., 164., "C    Calibrate", false);
        self.action(x + 202., y + 595., 167., "Z    Set center", false);
        self.action(x + 382., y + 595., 205., "U    Clutch setup", false);
        self.action(x + 634., y + 595., 166., "Reset tuning", false);
        self.action(x + 813., y + 595., 218., "Save & drive", true);
    }
}
