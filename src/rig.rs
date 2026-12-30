//! Driver preferences are separate from the raw HID calibration.
use crate::{
    feedback::Feedback,
    sim::Input,
    wheel::{GATE_BUTTONS, Gate, Profile, Report, Setup, Wheel},
};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
pub const SIZE: (f32, f32) = (1060., 666.);
pub const TABS: [&str; 4] = ["Steering & pedals", "Force feedback", "Buttons", "Shifter"];
pub const ROWS: [usize; 4] = [7, 2, 7, 2];
pub const TAB_WIDTH: f32 = 624. / TABS.len() as f32;
pub const SHIFTER_CHOICE_X: f32 = 654.;
pub const SHIFTER_CHOICE_W: f32 = 120.;
pub const LABELS: [&str; 7] = [
    "Steering range",
    "Steering curve",
    "Center dead zone",
    "Gas dead zone",
    "Brake dead zone",
    "Brake sensitivity",
    "Invert steering",
];
pub const ACTIONS: [&str; 7] = [
    "Handbrake",
    "Drive / reverse",
    "Camera",
    "Recover car",
    "Downshift paddle",
    "Upshift paddle",
    "Pause",
];
// Minimum, maximum, step, factory setting.
pub const LIMITS: [[f32; 4]; 7] = [
    [180., 900., 30., 900.],
    [60., 200., 5., 100.],
    [0., 15., 0.5, 1.5],
    [0., 24., 0.5, 2.5],
    [0., 24., 0.5, 2.5],
    [60., 180., 5., 100.],
    [0., 25., 1., 10.],
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transmission {
    #[default]
    Automatic,
    Paddles,
    HPattern,
}
impl Transmission {
    pub const OPTIONS: [Self; 3] = [Self::Automatic, Self::Paddles, Self::HPattern];

    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Paddles => "Paddles",
            Self::HPattern => "H-pattern",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    pub values: [f32; 7],
    pub invert: bool,
    pub buttons: [u8; 7],
    pub transmission: Transmission,
    pub five_speed: bool,
    pub feedback_enabled: bool,
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            values: LIMITS.map(|v| v[3]),
            invert: false,
            buttons: [0, 1, 2, 3, 5, 4, 9],
            transmission: Transmission::Automatic,
            five_speed: false,
            feedback_enabled: false,
        }
    }
}
impl Tuning {
    pub fn action_buttons(&self, buttons: u32) -> u32 {
        if self.transmission != Transmission::Automatic {
            buttons & !GATE_BUTTONS
        } else {
            buttons
        }
    }
    pub fn wheel_input(&self, profile: &Profile, report: Report) -> Input {
        let mut input = self.apply(
            profile.calibrated(report),
            self.action_buttons(report.buttons),
        );
        if self.transmission != Transmission::Automatic {
            input.five_speed = self.five_speed;
        }
        if self.transmission == Transmission::HPattern {
            input.gate = Some(self.lever_gate(report));
        }
        input
    }
    pub fn lever_gate(&self, report: Report) -> Gate {
        match report.gate() {
            Gate::Forward(6) if self.five_speed => Gate::Reverse,
            gate => gate,
        }
    }
    fn gears(&self) -> usize {
        if self.five_speed { 5 } else { 6 }
    }
    pub fn set(&mut self, i: usize, v: f32) {
        let [lo, hi, step, _] = LIMITS[i];
        if v.is_finite() {
            self.values[i] = (v / step).round().mul_add(step, 0.).clamp(lo, hi)
        }
    }
    pub fn fraction(&self, i: usize) -> f32 {
        let [lo, hi, ..] = LIMITS[i];
        (self.values[i] - lo) / (hi - lo)
    }
    pub fn value_text(&self, i: usize) -> String {
        let v = self.values[i];
        match i {
            0 => format!("{v:.0} deg"),
            1 => format!("{:.2}x", v / 100.),
            2..=4 => format!("{v:.1}%"),
            _ => format!("{v:.0}%"),
        }
    }
    pub fn apply(&self, mut input: Input, buttons: u32) -> Input {
        let [degrees, curve, center, gas, brake, gain, _] = self.values;
        let dead = |x: f32, pct: f32| ((x - pct * 0.01) / (1. - pct * 0.01)).clamp(0., 1.);
        input.steer = (dead(input.steer.abs(), center) * 900. / degrees)
            .min(1.)
            .powf(curve * 0.01)
            * input.steer.signum()
            * if self.invert { -1. } else { 1. };
        input.gas = dead(input.gas, gas);
        input.brake = (dead(input.brake, brake) * gain * 0.01).min(1.);
        input.hand = buttons & (1 << self.buttons[0]) != 0;
        input
    }
    fn path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("HOME")?)
                .join("Library/Application Support/Roadbound Ultra/controls.json"),
        )
    }
    fn encode(&self) -> String {
        serde_json::json!({
            "version": 1, "values": self.values, "invert": self.invert,
            "buttons": self.buttons, "transmission": self.transmission.label(),
            "five_speed": self.five_speed, "feedback_enabled": self.feedback_enabled
        })
        .to_string()
    }
    fn parse(s: &str) -> Option<Self> {
        let doc: serde_json::Value = serde_json::from_str(s).ok()?;
        if doc["version"].as_u64()? != 1 {
            return None;
        }
        let mut t = Self::default();
        for i in 0..7 {
            t.set(i, doc["values"][i].as_f64()? as f32);
            let b = doc["buttons"][i].as_u64()?;
            if b >= 25 || t.buttons[..i].contains(&(b as u8)) {
                return None;
            }
            t.buttons[i] = b as u8;
        }
        t.invert = doc["invert"].as_bool()?;
        t.transmission = match doc["transmission"].as_str() {
            Some(label) => Transmission::OPTIONS
                .into_iter()
                .find(|m| m.label() == label)?,
            None => {
                // The old defaults listed right then left; both used to reverse.
                if t.buttons[4..6] == [4, 5] {
                    t.buttons.swap(4, 5);
                }
                if doc["h_pattern"].as_bool() == Some(true) {
                    Transmission::HPattern
                } else {
                    Transmission::Automatic
                }
            }
        };
        t.five_speed = doc["five_speed"].as_bool().unwrap_or(false);
        t.feedback_enabled = doc["feedback_enabled"].as_bool().unwrap_or(false);
        Some(t)
    }
    fn load() -> Option<Self> {
        Self::parse(&fs::read_to_string(Self::path()?).ok()?)
    }
    pub fn save(&self) -> Option<()> {
        let dst = Self::path()?;
        fs::create_dir_all(dst.parent()?).ok()?;
        let tmp = dst.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, self.encode()).ok()?;
        fs::rename(tmp, dst).ok()
    }
}
#[derive(Default)]
pub struct Rig {
    pub tune: Tuning,
    pub tab: usize,
    pub row: usize,
    pub calibrating: bool,
    pub listening: Option<usize>,
    pub drag: Option<usize>,
    pub motor: Option<Feedback>,
    pub message: &'static str,
    feedback_retry: Option<Instant>,
    feedback_status: &'static str,
    pub paddle_gate: Gate,
}
impl Rig {
    pub fn set_transmission(&mut self, transmission: Transmission) {
        if self.tune.transmission != transmission {
            self.tune.transmission = transmission;
            self.paddle_gate = Gate::Neutral;
        }
    }
    pub fn set_five_speed(&mut self, five_speed: bool) {
        self.tune.five_speed = five_speed;
        if five_speed && self.paddle_gate == Gate::Forward(6) {
            self.paddle_gate = Gate::Forward(5);
        }
    }
    pub fn shift_paddles(&mut self, pressed: u32, held: u32, speed: f32) {
        let down = 1 << self.tune.buttons[4];
        let up = 1 << self.tune.buttons[5];
        let pressed = self.tune.action_buttons(pressed);
        if pressed & (down | up) == 0 {
            return;
        }
        self.paddle_gate = if held & (down | up) == down | up {
            Gate::Neutral
        } else {
            let stopped = speed.abs() < 0.5;
            match (self.paddle_gate, pressed & up != 0) {
                (Gate::Forward(n), true) => Gate::Forward((n + 1).min(self.tune.gears())),
                (Gate::Forward(1), false) if stopped => Gate::Neutral,
                (Gate::Forward(n), false) => Gate::Forward(n.saturating_sub(1).max(1)),
                (Gate::Neutral, true) => Gate::Forward(1),
                (Gate::Neutral, false) if stopped => Gate::Reverse,
                (Gate::Reverse, true) if stopped => Gate::Neutral,
                (gate, _) => gate,
            }
        };
    }
    pub fn load() -> Self {
        Self {
            tune: Tuning::load().unwrap_or_default(),
            ..Self::default()
        }
    }
    pub fn tab(&mut self, i: usize) {
        self.tab = i;
        self.row = 0;
        self.listening = None;
        self.calibrating = false;
        self.drag = None;
        self.message = "";
    }
    pub fn release_feedback(&mut self) {
        self.motor = None;
        self.feedback_retry = None;
        self.feedback_status = "";
    }
    pub fn set_feedback(&mut self, enabled: bool) {
        self.release_feedback();
        self.tune.feedback_enabled = enabled;
    }
    pub fn feedback_status(&self) -> &'static str {
        if !self.tune.feedback_enabled {
            "Off"
        } else if self.motor.is_some() {
            "Ready"
        } else if self.feedback_status.is_empty() {
            "Waiting for G29"
        } else {
            self.feedback_status
        }
    }
    pub fn feedback_badge(&self) -> Option<(&'static str, bool)> {
        if !self.tune.feedback_enabled {
            None
        } else if let Some(motor) = &self.motor {
            let active = motor.active();
            Some((if active { "FFB ACTIVE" } else { "FFB READY" }, active))
        } else {
            Some(("FFB WAITING", false))
        }
    }
    pub fn bind(&mut self, pressed: u32) {
        let pressed = self.tune.action_buttons(pressed);
        if let Some(i) = self.listening
            && pressed != 0
        {
            let b = pressed.trailing_zeros() as u8;
            if b >= 25 {
                return;
            }
            let slots = &mut self.tune.buttons;
            if let Some(prev) = slots.iter().position(|&v| v == b) {
                slots.swap(prev, i);
            } else {
                slots[i] = b;
            }
            self.listening = None;
            self.message = "Button assigned";
        }
    }
    pub fn capture(&mut self, w: &mut Wheel, s: &mut Setup, skip_clutch: bool) {
        let Some(r) = w.live else {
            s.error = "Connect the G29 to calibrate";
            return;
        };
        let profile = if skip_clutch {
            s.skip_clutch()
        } else {
            s.capture(r)
        };
        if let Some(profile) = profile {
            self.message = if w.apply(profile) {
                "Calibration saved"
            } else {
                "Calibration active for this drive"
            };
            self.calibrating = false;
        }
    }
    pub fn select(&mut self) {
        match self.tab {
            0 if self.row == 6 => self.tune.invert = !self.tune.invert,
            1 if self.row == 0 => {
                self.set_feedback(!self.tune.feedback_enabled);
            }
            2 => {
                self.listening = if self.listening == Some(self.row) {
                    None
                } else {
                    Some(self.row)
                };
                self.message = "";
            }
            3 if self.row == 0 => self.cycle_transmission(1),
            3 => self.set_five_speed(!self.tune.five_speed),
            _ => {}
        }
    }
    pub fn slider(&self) -> Option<usize> {
        match (self.tab, self.row) {
            (0, 0..=5) => Some(self.row),
            (1, 1) => Some(6),
            _ => None,
        }
    }
    pub fn slide(&mut self, i: usize, x: f32) {
        let [lo, hi, ..] = LIMITS[i];
        self.tune
            .set(i, lo + (hi - lo) * ((x - 653.) / 277.).clamp(0., 1.));
    }
    pub fn change(&mut self, d: f32) {
        if let Some(i) = self.slider() {
            self.tune.set(i, self.tune.values[i] + LIMITS[i][2] * d)
        } else if self.tab == 0 && self.row == 6 {
            self.tune.invert = d > 0.
        } else if self.tab == 3 {
            if self.row == 0 {
                self.cycle_transmission(d as isize);
            } else {
                self.set_five_speed(d < 0.);
            }
        }
    }
    fn cycle_transmission(&mut self, step: isize) {
        let options = Transmission::OPTIONS;
        let current = options
            .iter()
            .position(|&mode| mode == self.tune.transmission)
            .unwrap();
        self.set_transmission(
            options[(current as isize + step).rem_euclid(options.len() as isize) as usize],
        );
    }
    pub fn connect_feedback(&mut self, sdl: &sdl2::Sdl, w: &Wheel, now: Instant) {
        if !self.tune.feedback_enabled || self.motor.is_some() {
            return;
        }
        let Some(r) = w.live.filter(|_| w.fresh()) else {
            self.feedback_status = "";
            return;
        };
        if (r.axes[0] - 0.5).abs() > 0.065 || w.profile.steer != 0 {
            self.feedback_status = "Center the physical wheel";
            return;
        }
        if w.profile.calibrated(r).gas >= 0.04 {
            self.feedback_status = "Release the accelerator";
            return;
        }
        if self.feedback_retry.is_some_and(|retry| now < retry) {
            return;
        }
        match Feedback::open(sdl) {
            Ok(m) => {
                self.motor = Some(m);
                self.feedback_retry = None;
                eprintln!("G29 feedback: steering spring ready");
            }
            Err(e) => {
                if self.feedback_status != e {
                    eprintln!("G29 feedback: {e} ({})", sdl2::get_error());
                }
                self.feedback_status = e;
                self.feedback_retry = Some(now + Duration::from_secs(2));
            }
        }
    }
    pub fn feedback_interrupted(&mut self, now: Instant) {
        self.release_feedback();
        self.feedback_status = "Feedback driver stopped; reconnecting";
        self.feedback_retry = Some(now + Duration::from_secs(2));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_controls() {
        let mut r = Rig::default();
        r.slide(0, 653.);
        assert_eq!(r.tune.values[0], 180.);
        r.change(1.);
        assert_eq!(r.tune.values[0], 210.);
        r.tab(2);
        r.select();
        r.bind(1 << 2);
        assert_eq!(&r.tune.buttons[..3], &[2, 1, 0]);
        r.tab(3);
        r.select();
        assert_eq!(r.tune.transmission, Transmission::Paddles);
        r.set_five_speed(true);
        assert_eq!(Tuning::parse(&r.tune.encode()), Some(r.tune.clone()));
        let legacy = serde_json::json!({
            "version": 1, "values": r.tune.values, "invert": false,
            "buttons": [0, 1, 2, 3, 4, 5, 9], "h_pattern": true
        });
        let migrated = Tuning::parse(&legacy.to_string()).unwrap();
        assert_eq!(migrated.transmission, Transmission::HPattern);
        assert_eq!(&migrated.buttons[4..6], &[5, 4]);
        assert!(!migrated.five_speed);
        assert!(Tuning::parse("{}").is_none());
    }
    #[test]
    fn shifter_buttons_do_not_trigger_wheel_actions_in_manual() {
        let mut tune = Tuning::default();
        tune.buttons[0] = 12;
        let profile = Profile::default();
        let report = Report {
            axes: [0.5, 1., 1., 0.],
            buttons: 1 << 12,
        };
        assert!(tune.wheel_input(&profile, report).hand);
        tune.transmission = Transmission::HPattern;
        let input = tune.wheel_input(&profile, report);
        assert_eq!(input.gate, Some(crate::wheel::Gate::Forward(1)));
        assert_eq!(input.clutch, 1.);
        assert!(!input.hand);
    }
    #[test]
    fn paddle_edges_and_five_speed_limit() {
        let mut rig = Rig::default();
        rig.set_transmission(Transmission::Paddles);
        let (down, up) = (1 << 5, 1 << 4);
        rig.shift_paddles(up, up, 0.);
        assert_eq!(rig.paddle_gate, Gate::Forward(1));
        rig.shift_paddles(0, up, 0.);
        assert_eq!(rig.paddle_gate, Gate::Forward(1));
        for _ in 0..7 {
            rig.shift_paddles(up, up, 0.);
        }
        assert_eq!(rig.paddle_gate, Gate::Forward(6));
        rig.set_five_speed(true);
        rig.shift_paddles(up, up, 0.);
        assert_eq!(rig.paddle_gate, Gate::Forward(5));
        rig.shift_paddles(down, down, 0.);
        assert_eq!(rig.paddle_gate, Gate::Forward(4));
        rig.shift_paddles(up, down | up, 0.);
        assert_eq!(rig.paddle_gate, Gate::Neutral);

        rig.set_transmission(Transmission::HPattern);
        let profile = Profile::default();
        let mut report = Report {
            axes: profile.rest,
            buttons: 1 << 17,
        };
        assert_eq!(
            rig.tune.wheel_input(&profile, report).gate,
            Some(Gate::Reverse)
        );
        rig.set_five_speed(false);
        assert_eq!(
            rig.tune.wheel_input(&profile, report).gate,
            Some(Gate::Forward(6))
        );
        rig.set_five_speed(true);
        report.buttons = 1 << 18;
        assert_eq!(
            rig.tune.wheel_input(&profile, report).gate,
            Some(Gate::Reverse)
        );
    }
    #[test]
    fn paddle_reverse_is_available_only_at_a_stop() {
        let mut rig = Rig::default();
        rig.set_transmission(Transmission::Paddles);
        let (down, up) = (1 << rig.tune.buttons[4], 1 << rig.tune.buttons[5]);
        rig.paddle_gate = Gate::Forward(1);
        rig.shift_paddles(down, down, 2.);
        assert_eq!(rig.paddle_gate, Gate::Forward(1));
        rig.shift_paddles(down, down, 0.);
        assert_eq!(rig.paddle_gate, Gate::Neutral);
        rig.shift_paddles(0, down, 0.);
        assert_eq!(rig.paddle_gate, Gate::Neutral);
        rig.shift_paddles(down, down, 2.);
        assert_eq!(rig.paddle_gate, Gate::Neutral);
        rig.shift_paddles(down, down, 0.);
        assert_eq!(rig.paddle_gate, Gate::Reverse);
        rig.shift_paddles(up, up, -2.);
        assert_eq!(rig.paddle_gate, Gate::Reverse);
        rig.shift_paddles(up, up, 0.);
        assert_eq!(rig.paddle_gate, Gate::Neutral);
        rig.shift_paddles(up, up, 0.);
        assert_eq!(rig.paddle_gate, Gate::Forward(1));
    }
    #[test]
    fn range_dead_zone_and_pedal_gain() {
        let mut t = Tuning::default();
        let i = Input {
            steer: 0.011,
            gas: 0.01,
            brake: 0.02,
            ..Default::default()
        };
        let a = t.apply(i, 0);
        assert_eq!((a.steer, a.gas, a.brake), (0., 0., 0.));
        t.set(0, 450.);
        t.set(5, 160.);
        t.invert = true;
        let b = t.apply(
            Input {
                steer: 0.61,
                brake: 0.8,
                ..i
            },
            1,
        );
        assert_eq!((b.steer, b.brake, b.hand), (-1., 1., true));
    }
    #[test]
    fn feedback_preference_survives_releasing_the_driver() {
        let mut rig = Rig::default();
        rig.tab(1);
        rig.select();
        rig.release_feedback();
        let saved = Tuning::parse(&rig.tune.encode()).unwrap();
        assert!(saved.feedback_enabled);
        let legacy = saved.encode().replace("\"feedback_enabled\":true,", "");
        assert!(!Tuning::parse(&legacy).unwrap().feedback_enabled);
        rig.set_feedback(false);
        assert!(!rig.tune.feedback_enabled);
    }
}
