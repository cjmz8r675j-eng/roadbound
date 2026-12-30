//! Bake original foliage sprites at build-authoring time. Run with cargo run --release --example forest.
use glam::*;
use image::{Rgba, RgbaImage};
struct Painter {
    img: RgbaImage,
    seed: u32,
    slot: i32,
}
impl Painter {
    fn r(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    fn dot(&mut self, p: Vec2, rx: f32, ry: f32, c: Vec3) {
        for y in (p.y - ry) as i32..=(p.y + ry) as i32 {
            for x in (p.x - rx) as i32..=(p.x + rx) as i32 {
                if !(6..762).contains(&x) || !(0..1024).contains(&y) {
                    continue;
                }
                if ((x as f32 - p.x) / rx).powi(2) + ((y as f32 - p.y) / ry).powi(2) > 1. {
                    continue;
                }
                self.img.put_pixel(
                    (x + self.slot * 768) as u32,
                    y as u32,
                    Rgba([c.x as u8, c.y as u8, c.z as u8, 255]),
                );
            }
        }
    }
    fn stem(&mut self, a: Vec2, b: Vec2, from: f32, to: f32) {
        let n = (b - a).length().ceil() as usize;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let r = from + (to - from) * t;
            self.dot(a.lerp(b, t), r, r, vec3(59., 45., 33.));
            self.dot(
                a.lerp(b, t) - Vec2::X * r * 0.65,
                r * 0.27,
                r * 0.7,
                vec3(99., 81., 67.),
            );
        }
    }
    fn spray(&mut self, p: Vec2, dir: f32, l: f32, brightness: f32, pine: bool) {
        let hue = if pine {
            vec3(53., 80., 54.)
        } else if self.slot == 3 {
            vec3(121., 106., 49.)
        } else {
            vec3(83., 112., 44.)
        };
        let d = Vec2::from_angle(dir);
        let count = if pine { 83 } else { 110 };
        for _ in 0..count {
            let t = self.r();
            let s = self.r() - 0.5;
            let pt = p + l * (d * t + d.perp() * s * (1.28 - t));
            let light = (0.52 + 0.83 * self.r() + 0.19 * t - 0.28 * s) * brightness;
            if pine {
                self.dot(pt, 1.2, 2.3, hue * light);
            } else {
                self.dot(pt, 2.8, 3.4, hue * light);
            }
        }
    }
    fn bough(&mut self, root: Vec2, angle: f32, l: f32, level: i32, lum: f32) {
        let end = root + Vec2::from_angle(angle) * l;
        self.stem(root, end, l * 0.046, l * 0.017);
        if level == 0 {
            for _ in 0..9 {
                let dir = self.r() * 6.28;
                let b = lum * (0.56 + 0.66 * self.r());
                self.spray(end, dir, 25., b, false);
            }
        } else {
            for j in -1..=1 {
                let a = angle * 0.82 - 0.32 + (j as f32 + self.r() - 0.5) * 0.78;
                let length = l * (0.53 + self.r() * 0.35);
                let b = lum * (0.75 + self.r() * 0.5);
                self.bough(end, a, length, level - 1, b);
            }
        }
    }
    fn tree(&mut self) {
        let base = vec2(384., 1024.);
        let pine = self.slot < 2;
        self.stem(
            base,
            vec2(384., if pine { 18. } else { 300. }),
            if pine { 14. } else { 23. },
            1.,
        );
        if pine {
            for j in 0..98 {
                let t = j as f32 / 98.;
                let y = 870. - t * 817.;
                let rot = j as f32 * 2.39996 + self.r() * 0.33;
                let l = (1. - t).powf(0.64) * (218. + 112. * self.r()) + 12.;
                let dir = rot.sin();
                let a = vec2(384., y);
                let b = a + vec2(dir * l, (self.r() * 0.44 - 0.04) * l - 20.);
                self.stem(a, b, 3., 0.5);
                let brightness = (0.63 + 0.46 * t + 0.34 * self.r() - 0.23 * dir
                    + 0.19 * rot.cos())
                    * if self.slot == 1 { 1.2 } else { 1. };
                for k in 0..30 {
                    let h = k as f32 / 30.;
                    let p = a.lerp(b, h) + vec2(0., (h * 3.14).sin() * l * 0.1);
                    let angle = -1.57 + dir * 1.3 + 2.9 * (self.r() - 0.5);
                    let length = 13. + self.r() * 40.;
                    self.spray(p, angle, length, brightness * (0.62 + 0.65 * h), true);
                }
            }
        } else {
            for j in 0..20 {
                let h = j as f32 / 20.;
                let ang = -1.57 + (self.r() - 0.5) * (2.3 - 1.1 * h);
                let b = 0.58 + self.r() * 0.59 + 0.45 * h;
                self.bough(vec2(384., 815. - h * 452.), ang, 99., 4, b);
            }
        }
    }
}
fn main() {
    let mut f = Painter {
        img: RgbaImage::new(3072, 1024),
        seed: 28147,
        slot: 0,
    };
    for i in 0..4 {
        f.slot = i;
        f.tree();
    }
    f.img.save("assets/forest.png").unwrap();
}
