//! Motor output is separate from the shared HID reader. No device opens
//! here unless the driver has enabled feedback in the wheel screen.
use sdl2::sys as raw;
use std::time::{Duration, Instant};

pub struct Feedback {
    h: *mut raw::SDL_Haptic,
    effect: i32,
    running: bool,
    renewed: Option<Instant>,
    // Keep both subsystems and the open joystick alive until after HapticClose.
    _stick: sdl2::joystick::Joystick,
    _haptics: sdl2::HapticSubsystem,
}

fn spring(strength: f32, speed: f32, slip: f32) -> raw::SDL_HapticEffect {
    // Use a symmetric spring centered on the physical wheel. No constant
    // torque, mode switch, or change to the device's rotation range.
    let grip = 1. - (slip.abs() * 2.).min(0.63);
    let gain =
        (strength * 0.01).clamp(0., 0.25) * (0.54 + 0.46 * (speed.abs() / 24.).min(1.)) * grip;
    let mut c: raw::SDL_HapticCondition = unsafe { std::mem::zeroed() };
    c.type_ = raw::SDL_HAPTIC_SPRING as u16;
    c.direction.type_ = raw::SDL_HAPTIC_STEERING_AXIS as u8;
    c.length = 200;
    c.right_sat[0] = (gain * 65535.).round() as u16;
    c.left_sat = c.right_sat;
    // LG4FF treats coefficients below 2048 as an unbounded dead zone.
    // Keep the slope usable at low speeds; saturation still caps torque.
    if gain > 0. {
        c.right_coeff[0] = ((0.29 + 0.82 * gain) * 32767.).round() as i16;
    }
    c.left_coeff = c.right_coeff;
    c.deadband[0] = 660;
    raw::SDL_HapticEffect { condition: c }
}
impl Feedback {
    pub fn active(&self) -> bool {
        self.running
    }
    pub fn open(sdl: &sdl2::Sdl) -> Result<Self, &'static str> {
        sdl2::hint::set("SDL_JOYSTICK_HIDAPI_LG4FF", "1");
        let joysticks = sdl
            .joystick()
            .map_err(|_| "SDL joystick support unavailable")?;
        let haptics = sdl.haptic().map_err(|_| "SDL haptics unavailable")?;
        let count = joysticks.num_joysticks().unwrap_or(0);
        let id = (0..count)
            .find(|&i| unsafe {
                raw::SDL_JoystickGetDeviceVendor(i as i32) == 0x046d
                    && raw::SDL_JoystickGetDeviceProduct(i as i32) == 0xc24f
            })
            .ok_or("G29 feedback interface missing")?;
        let stick = joysticks
            .open(id)
            .map_err(|_| "G29 busy. Quit Wheelio and retry.")?;
        // SDL2's safe wrapper exposes rumble only. Use the bundled SDL
        // haptics API for a limited, finite-duration steering spring.
        unsafe {
            let ptr = raw::SDL_JoystickFromInstanceID(stick.instance_id() as i32);
            if ptr.is_null()
                || raw::SDL_JoystickGetVendor(ptr) != 0x046d
                || raw::SDL_JoystickGetProduct(ptr) != 0xc24f
            {
                return Err("G29 disconnected");
            }
            let h = raw::SDL_HapticOpenFromJoystick(ptr);
            if h.is_null() {
                return Err("No feedback driver. Quit Wheelio and retry.");
            }
            if raw::SDL_HapticQuery(h) & raw::SDL_HAPTIC_SPRING == 0 {
                raw::SDL_HapticClose(h);
                return Err("This driver does not support a spring");
            }
            let effect = raw::SDL_HapticNewEffect(h, &mut spring(0., 0., 0.));
            if effect < 0 {
                raw::SDL_HapticClose(h);
                return Err("Driver refused the steering effect");
            }
            Ok(Self {
                h,
                effect,
                running: false,
                renewed: None,
                _stick: stick,
                _haptics: haptics,
            })
        }
    }
    pub fn stop(&mut self) {
        if self.running {
            unsafe {
                raw::SDL_HapticStopEffect(self.h, self.effect);
            }
            self.running = false;
            self.renewed = None;
        }
    }
    pub fn tick(&mut self, active: bool, strength: f32, speed: f32, slip: f32) -> bool {
        if !self._stick.attached() {
            self.stop();
            return false;
        }
        if !active || speed.abs() < 0.8 || strength <= 0. || !speed.is_finite() || !slip.is_finite()
        {
            self.stop();
            return true;
        }
        if self
            .renewed
            .is_some_and(|t| t.elapsed() < Duration::from_millis(45))
        {
            return true;
        }
        unsafe {
            let mut fx = spring(strength, speed, slip);
            if raw::SDL_HapticUpdateEffect(self.h, self.effect, &mut fx) < 0
                || raw::SDL_HapticRunEffect(self.h, self.effect, 1) < 0
            {
                eprintln!("G29 feedback: effect failed ({})", sdl2::get_error());
                self.stop();
                return false;
            }
        }
        if !self.running {
            eprintln!("G29 feedback: driving spring started");
        }
        self.renewed = Some(Instant::now());
        self.running = true;
        true
    }
}
impl Drop for Feedback {
    fn drop(&mut self) {
        self.stop();
        unsafe {
            raw::SDL_HapticDestroyEffect(self.h, self.effect);
            raw::SDL_HapticClose(self.h);
        }
    }
}
#[test]
fn motor_is_bounded_and_expires() {
    unsafe {
        let c = spring(100., 90., 0.).condition;
        assert_eq!(c.length, 200);
        assert_eq!(c.left_coeff, c.right_coeff);
        assert!(c.right_sat[0] <= 16384);
        assert_eq!(spring(0., 15., 0.).condition.right_sat[0], 0);
        assert!(spring(10., 3., 0.3).condition.right_coeff[0] > 2048);
        assert!(
            spring(10., 6., 0.).condition.right_sat[0]
                < spring(10., 28., 0.).condition.right_sat[0]
        );
        assert!(
            spring(10., 27., 0.3).condition.right_sat[0]
                < spring(10., 27., 0.).condition.right_sat[0]
        );
    }
}
