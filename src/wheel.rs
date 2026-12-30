//! Native G29 reports from the shared joystick interface. We only ever read.
use crate::sim::Input;
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Debug)]
pub struct Report {
    pub axes: [f32; 4],
    pub buttons: u32,
}

// G29 native joystick report: buttons 13–19 (one-based) are the six gates
// and reverse. The four-bit hat has already been removed from `buttons`.
const GATE_SHIFT: u32 = 12;
pub const GATE_BUTTONS: u32 = 0x7f << GATE_SHIFT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gate {
    #[default]
    Neutral,
    Forward(usize),
    Reverse,
}
impl std::fmt::Display for Gate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Neutral => f.write_str("N"),
            Self::Forward(gear) => write!(f, "{gear}"),
            Self::Reverse => f.write_str("R"),
        }
    }
}

impl Report {
    pub fn gate(self) -> Gate {
        let gates = (self.buttons & GATE_BUTTONS) >> GATE_SHIFT;
        match gates {
            0x40 => Gate::Reverse,
            bits if bits.is_power_of_two() => Gate::Forward(bits.trailing_zeros() as usize + 1),
            _ => Gate::Neutral,
        }
    }
    pub fn parse(buf: &[u8]) -> Option<Self> {
        let b = match buf {
            [0, rest @ ..] if rest.len() == 12 => rest,
            x if x.len() == 12 => x,
            _ => return None,
        };
        let buttons = (u32::from_le_bytes(b[..4].try_into().ok()?) >> 4) & 0x1ffffff;
        let s = u16::from_le_bytes([b[4], b[5]]) as f32;
        Some(Self {
            axes: [
                s / 65535.,
                b[6] as f32 / 255.,
                b[7] as f32 / 255.,
                b[8] as f32 / 255.,
            ],
            buttons,
        })
    }
}

type State = Arc<Mutex<Option<(Instant, Report)>>>;
const REPORT_FRESHNESS: Duration = Duration::from_millis(160);
fn read_device(state: &State) -> Option<()> {
    let api = hidapi::HidApi::new().ok()?;
    let info = api.device_list().find(|i| {
        i.vendor_id() == 0x046d && i.product_id() == 0xc24f && i.usage_page() == 1 && i.usage() == 4
    })?;
    let d = info.open_device(&api).ok()?;
    let mut last = Instant::now();
    loop {
        let mut buf = [0u8; 64];
        let mut report = match d.read_timeout(&mut buf, 16) {
            Ok(n) => Report::parse(&buf[..n]),
            Err(_) => {
                thread::sleep(Duration::from_millis(16));
                None
            }
        };
        // Keep reading streaming input even if a snapshot fails. A bad or
        // missing report must not discard the last good packet immediately.
        if report.is_none() && last.elapsed() >= Duration::from_millis(65) {
            report = d
                .get_input_report(&mut buf)
                .ok()
                .and_then(|n| Report::parse(&buf[..n]));
        }
        if let Some(rep) = report {
            last = Instant::now();
            *state.lock().ok()? = Some((last, rep));
        } else if last.elapsed() >= Duration::from_millis(450) {
            return None;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub rest: [f32; 4],
    pub steer: usize,
    pub gas: usize,
    pub brake: usize,
    pub span: [f32; 3],
    clutch_span: Option<f32>,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            rest: [0.5, 1., 1., 1.],
            steer: 0,
            gas: 1,
            brake: 2,
            span: [0.5, -1., -0.88],
            clutch_span: None,
        }
    }
}
fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("HOME")?)
            .join("Library/Application Support/Roadbound 3D/g29-v1.txt"),
    )
}
impl Profile {
    fn clutch_axis(&self) -> Option<usize> {
        (0..4).find(|i| ![self.steer, self.gas, self.brake].contains(i))
    }
    pub fn clutch(&self, r: Report) -> f32 {
        let Some(axis) = self.clutch_axis() else {
            return 0.;
        };
        let rest = self.rest[axis];
        let span = self
            .clutch_span
            .unwrap_or(if rest >= 0.5 { -rest } else { 1. - rest });
        let value = (r.axes[axis] - rest) / span;
        ((value - 0.04) / 0.94).clamp(0., 1.)
    }
    pub fn calibrated(&self, r: Report) -> Input {
        let axis = |i: usize, k: usize| {
            let delta = r.axes[i] - self.rest[i];
            let range = if k == 0 && delta * self.span[k] < 0. {
                let available = if delta < 0. {
                    self.rest[i]
                } else {
                    1. - self.rest[i]
                };
                self.span[0].signum() * self.span[0].abs().min(available.max(0.04))
            } else {
                self.span[k]
            };
            delta / range
        };
        Input {
            steer: axis(self.steer, 0).clamp(-1., 1.),
            gas: axis(self.gas, 1).clamp(0., 1.),
            brake: axis(self.brake, 2).clamp(0., 1.),
            hand: r.buttons & 1 != 0,
            clutch: self.clutch(r),
            ..Default::default()
        }
    }
    pub fn decode(&self, r: Report) -> Input {
        let mut input = self.calibrated(r);
        let pedal = |v: f32| ((v - 0.024) / 0.96).clamp(0., 1.);
        input.steer = ((input.steer.abs() - 0.012) / 0.988).max(0.) * input.steer.signum();
        input.gas = pedal(input.gas);
        input.brake = pedal(input.brake);
        input
    }
    fn load() -> Option<Self> {
        Self::parse(&fs::read_to_string(path()?).ok()?)
    }
    fn parse(text: &str) -> Option<Self> {
        let a: Vec<f32> = text
            .split_whitespace()
            .map(|s| s.parse().ok())
            .collect::<Option<_>>()?;
        if !(10..=11).contains(&a.len())
            || a.iter().any(|x| !x.is_finite())
            || a[0..4].iter().any(|x| !(0.0..=1.0).contains(x))
            || a[4..7].iter().any(|v| !(0.0..=3.0).contains(v))
            || a[7].abs() < 0.04
            || a[8..10].iter().any(|v| v.abs() < 0.1)
        {
            return None;
        }
        Some(Self {
            rest: a[..4].try_into().ok()?,
            steer: a[4] as usize,
            gas: a[5] as usize,
            brake: a[6] as usize,
            span: a[7..10].try_into().ok()?,
            clutch_span: a
                .get(10)
                .copied()
                .filter(|v| (0.08..=1.).contains(&v.abs())),
        })
    }
    fn encode(&self) -> String {
        let [a, b, c, d] = self.rest;
        let [x, y, z] = self.span;
        let mut text = format!(
            "{a} {b} {c} {d} {} {} {} {x} {y} {z}",
            self.steer, self.gas, self.brake
        );
        if let Some(span) = self.clutch_span {
            text.push_str(&format!(" {span}"));
        }
        text
    }
    fn save(&self) -> Option<()> {
        let p = path()?;
        fs::create_dir_all(p.parent()?).ok()?;
        fs::write(p, self.encode()).ok()
    }
}

#[derive(Default)]
pub struct Setup {
    pub step: usize,
    pub draft: Profile,
    pub error: &'static str,
    pub clutch_only: bool,
}
impl Setup {
    pub const CLUTCH_STEP: usize = 4;

    pub fn for_clutch(profile: Profile) -> Self {
        Self {
            draft: profile,
            clutch_only: true,
            ..Self::default()
        }
    }
    pub fn can_skip_clutch(&self) -> bool {
        !self.clutch_only && self.step == Self::CLUTCH_STEP
    }
    pub fn captures_clutch(&self) -> bool {
        self.step
            == if self.clutch_only {
                1
            } else {
                Self::CLUTCH_STEP
            }
    }
    fn finish(&mut self) -> Profile {
        std::mem::take(self).draft
    }
    pub fn skip_clutch(&mut self) -> Option<Profile> {
        self.can_skip_clutch().then(|| self.finish())
    }
    pub fn capture(&mut self, r: Report) -> Option<Profile> {
        self.error = "";
        let captures_clutch = self.captures_clutch();
        let p = &mut self.draft;
        if self.clutch_only && self.step == 0 {
            let axis = p.clutch_axis()?;
            p.rest[axis] = r.axes[axis];
        } else if self.step == 0 {
            p.rest = r.axes;
        } else if captures_clutch {
            let axis = p.clutch_axis()?;
            let delta = r.axes[axis] - p.rest[axis];
            if delta.abs() < 0.08 {
                self.error = "No clutch travel detected. Press the clutch fully and try again.";
                return None;
            }
            p.clutch_span = Some(delta);
            return Some(self.finish());
        } else {
            let (i, delta) = (0..4)
                .map(|i| (i, r.axes[i] - p.rest[i]))
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
            if delta.abs() < (if self.step == 1 { 0.04 } else { 0.14 }) {
                self.error = "Hold the control farther, then press Return.";
                return None;
            }
            if (self.step >= 2 && i == p.steer) || (self.step == 3 && i == p.gas) {
                self.error = "Release the previous control and try again.";
                return None;
            }
            match self.step {
                1 => p.steer = i,
                2 => p.gas = i,
                _ => p.brake = i,
            }
            p.span[self.step - 1] = delta;
        }
        self.step += 1;
        None
    }
}
pub struct Wheel {
    data: State,
    pub profile: Profile,
    pub live: Option<Report>,
    pub centered: bool,
    pub armed: bool,
    pub pressed: u32,
}
impl Wheel {
    pub fn start() -> Self {
        let data: State = Arc::default();
        let state = data.clone();
        thread::spawn(move || {
            loop {
                read_device(&state);
                if let Ok(mut v) = state.lock() {
                    *v = None;
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
        Self {
            data,
            profile: Profile::load().unwrap_or_default(),
            live: None,
            centered: false,
            armed: false,
            pressed: 0,
        }
    }
    pub fn apply(&mut self, p: Profile) -> bool {
        self.profile = p;
        self.armed = false;
        p.save().is_some()
    }
    pub fn zero(&mut self) -> bool {
        let Some(r) = self.live else { return false };
        let k = self.profile.steer;
        let middle = r.axes[k];
        if !(0.035..=0.965).contains(&middle) {
            return false;
        }
        self.profile.rest[k] = middle;
        let travel = middle.min(1. - middle);
        self.profile.span[0] = self.profile.span[0].signum() * travel.clamp(0.07, 0.46);
        self.centered = true;
        true
    }
    pub fn fresh(&self) -> bool {
        self.data
            .lock()
            .is_ok_and(|s| s.is_some_and(|(time, _)| time.elapsed() < REPORT_FRESHNESS))
    }
    pub fn poll(&mut self) -> Input {
        let old = self.live;
        self.live = self
            .data
            .lock()
            .ok()
            .and_then(|x| *x)
            .filter(|(t, _)| t.elapsed() < Duration::from_millis(450))
            .map(|p| p.1);
        self.pressed = 0;
        let Some(r) = self.live else {
            self.armed = false;
            return Input::default();
        };
        if let Some(old) = old {
            self.pressed = r.buttons & !old.buttons;
        } else {
            self.centered = false;
            self.profile = Profile::load().unwrap_or_default();
            if (self.profile.rest[self.profile.steer] - r.axes[self.profile.steer]).abs() > 0.24 {
                self.zero();
            }
        }
        let mut f = self.profile.decode(r);
        if !self.fresh() {
            self.armed = false;
        } else if f.gas < 0.04 {
            self.armed = true
        }
        if !self.armed {
            f.gas = 0.
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn g29_shifter_report_positions() {
        let mut raw = [0, 8, 0, 0, 0, 0, 128, 255, 255, 255, 128, 128, 0];
        let read = |report: &[u8]| Report::parse(report).unwrap().gate();
        assert_eq!(read(&raw), Gate::Neutral);
        for gear in 1..=6 {
            raw[3] = 1 << (gear - 1);
            assert_eq!(read(&raw), Gate::Forward(gear));
            assert_eq!(read(&raw[1..]), Gate::Forward(gear));
        }
        raw[3] = 0x40;
        assert_eq!(read(&raw), Gate::Reverse);
        raw[3] = 0x03;
        assert_eq!(read(&raw), Gate::Neutral);
        raw[3] = 0x80; // Plus button, not a gate.
        assert_eq!(read(&raw), Gate::Neutral);
    }
    #[test]
    fn signed_travel() {
        let mut b = [0, 8, 0, 0, 0, 0, 128, 255, 255, 255, 128, 128, 0];
        let input = |r: &[u8]| Profile::default().decode(Report::parse(r).unwrap());
        assert_eq!(input(&b).gas, 0.);
        assert_eq!(input(&b[1..]).steer, 0.);
        b[7] = 0;
        assert_eq!(input(&b).gas, 1.);
        assert_eq!(input(&b).brake, 0.);
        b[8] = 0;
        assert_eq!(input(&b).brake, 1.);
        assert_eq!(input(&b).steer, 0.);
        b[6] = 0;
        assert_eq!(input(&b).steer, -1.);
        assert!(Report::parse(&b[..8]).is_none());
    }
    #[test]
    fn learn_inversion() {
        let mut s = Setup::default();
        for axes in [[0.5, 0., 1., 1.], [1., 0., 1., 1.], [0.5, 0., 1., 0.]] {
            assert!(s.capture(Report { axes, buttons: 0 }).is_none())
        }
        assert!(
            s.capture(Report {
                axes: [0.5, 1., 1., 1.],
                buttons: 0,
            })
            .is_none()
        );
        let p = s.skip_clutch().unwrap();
        assert_eq!((p.gas, p.brake), (3, 1));
        assert_eq!(
            p.decode(Report {
                axes: p.rest,
                buttons: 0
            })
            .gas,
            0.
        );
    }
    #[test]
    fn clutch_calibration_saves_nonstandard_travel() {
        let mut setup = Setup::default();
        let report = |axes| Report { axes, buttons: 0 };
        let rest = [0.5, 1., 1., 0.3];
        for axes in [
            rest,
            [1., 1., 1., 0.3],
            [0.5, 0., 1., 0.3],
            [0.5, 1., 0., 0.3],
        ] {
            assert!(setup.capture(report(axes)).is_none());
        }
        assert_eq!(setup.step, Setup::CLUTCH_STEP);
        assert!(setup.capture(report(rest)).is_none());
        let profile = setup.capture(report([0.5, 1., 1., 0.7])).unwrap();
        let loaded = Profile::parse(&profile.encode()).unwrap();
        assert_eq!(loaded.clutch(report(rest)), 0.);
        assert_eq!(loaded.clutch(report([0.5, 1., 1., 0.7])), 1.);
        assert!((0.45..0.55).contains(&loaded.clutch(report([0.5, 1., 1., 0.5]))));
        let legacy = Profile::parse("0.5 1 1 1 0 1 2 0.5 -1 -0.88").unwrap();
        assert_eq!(legacy.clutch(report([0.5, 1., 1., 0.])), 1.);

        let mut solo = Setup::for_clutch(loaded);
        assert!(solo.capture(report([0.52, 0.8, 0.7, 0.35])).is_none());
        let updated = solo.capture(report([0.49, 1., 1., 0.47])).unwrap();
        assert_eq!(&updated.rest[..3], &loaded.rest[..3]);
        assert_eq!(updated.span, loaded.span);
        assert_eq!(updated.clutch(report([0.5, 1., 1., 0.47])), 1.);
    }
}
#[cfg(test)]
mod disconnect_tests {
    use super::*;
    #[test]
    fn centering_does_not_overwrite_pedal_mapping() {
        let mut w = Wheel {
            data: Arc::default(),
            profile: Profile::default(),
            live: Some(Report {
                axes: [0.09468, 1., 1., 1.],
                buttons: 0,
            }),
            centered: false,
            armed: false,
            pressed: 0,
        };
        assert!(w.zero());
        let mut r = w.live.unwrap();
        assert_eq!(w.profile.decode(r).steer, 0.);
        r.axes[0] = 0.04;
        r.axes[2] = 0.;
        let i = w.profile.decode(r);
        assert!(i.steer < -0.5 && i.brake == 1. && i.gas == 0.);
        r.axes[0] = 0.15;
        r.axes[2] = 1.;
        r.axes[1] = 0.;
        let i = w.profile.decode(r);
        assert!(i.steer > 0.5 && i.brake == 0. && i.gas == 1.);
        *w.data.lock().unwrap() = Some((Instant::now() - Duration::from_secs(2), r));
        assert_eq!(w.poll().gas, 0.);
        assert!(w.live.is_none());
    }
}
