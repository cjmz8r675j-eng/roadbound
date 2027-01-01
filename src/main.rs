mod autopilot;
mod car;
mod coupe;
mod custom_car;
mod dressing;
mod engine;
mod feedback;
mod garage;
mod houses;
mod maps;
mod mesh;
mod particles;
mod ped;
mod rays;
mod render;
mod rig;
mod sim;
mod softbody;
mod ui;
mod vehicle;
mod vr;
#[cfg(target_os = "macos")]
mod vr_jpeg;
mod wheel;
mod world;
mod worldcover;
use engine::Engine;
use garage::{Garage, Vehicle};
use glam::*;
use rig::Transmission;
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Keycode as K, Scancode as S},
    mouse::MouseButton,
    video::{FullscreenType, GLProfile},
};
use sim::*;
use std::time::{Duration, Instant};
use wheel::*;

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
enum TextAction {
    None,
    Backspace,
    Navigate,
    ClearRoute,
    LoadMap,
}
/// Destination fields swallow printable keys. Number and letter shortcuts must
/// never fire while the driver is still typing a place name or street number;
/// explicit actions are Return (Navigate), Tab (map/clear) or clicking a button.
fn text_action(menu: Menu, k: K, has_query: bool, busy: bool) -> TextAction {
    match menu {
        Menu::Travel => match k {
            K::Backspace => TextAction::Backspace,
            K::Return | K::KpEnter if has_query && !busy => TextAction::Navigate,
            K::Tab if !busy => TextAction::LoadMap,
            _ => TextAction::None,
        },
        Menu::Gps => match k {
            K::Backspace => TextAction::Backspace,
            K::Return | K::KpEnter if has_query && !busy => TextAction::Navigate,
            K::Tab => TextAction::ClearRoute,
            _ => TextAction::None,
        },
        _ => TextAction::None,
    }
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
enum Menu {
    Drive,
    Pause,
    Travel,
    Gps,
}
struct Game {
    w: world::World,
    sim: Sim,
    wheel: Wheel,
    setup: Setup,
    rig: rig::Rig,
    menu: Menu,
    mode: usize,
    color: usize,
    night: f32,
    dusk: u8,
    traffic: bool,
    sound: bool,
    engine: Engine,
    engine_preview: Option<Instant>,
    rt: bool,
    wet: bool,
    hud: bool,
    accel_time: f32,
    drag_slider: bool,
    drag_grip: bool,
    drag_speed: bool,
    top_speed_kmh: f32,
    wheel_tab: bool,
    persist: bool,
    notice: String,
    until: Instant,
    search: String,
    err: &'static str,
    job: Option<maps::Job>,
    route_job: Option<std::sync::mpsc::Receiver<Result<maps::Route, &'static str>>>,
    route: Option<maps::Route>,
    route_line: Vec<Vec2>,
    auto: autopilot::Auto,
    guidance: Option<maps::Guidance>,
    guidance_refresh: Instant,
    reroute_after: Instant,
    weather_job: Option<std::sync::mpsc::Receiver<Option<maps::Weather>>>,
    weather: Option<maps::Weather>,
    weather_refresh: Instant,
    weather_override: bool,
    retry: Instant,
    acc: f32,
}
impl Game {
    fn new(w: world::World) -> Self {
        let garage = Garage::load();
        let mut sim = Sim::new(&w);
        sim.grip_scale = garage.grip;
        sim.vehicle = garage.vehicle;
        sim.top_speed = garage.top_speed_kmh / 3.6;
        let now = Instant::now();
        Self {
            w,
            sim,
            wheel: Wheel::start(),
            setup: Setup::default(),
            rig: rig::Rig::load(),
            menu: Menu::Drive,
            mode: 0,
            color: garage.color,
            night: 0.,
            dusk: 0,
            traffic: true,
            sound: true,
            engine: Engine::load(),
            engine_preview: None,
            rt: true,
            wet: true,
            hud: true,
            accel_time: 4.0,
            drag_slider: false,
            drag_grip: false,
            drag_speed: false,
            top_speed_kmh: garage.top_speed_kmh,
            wheel_tab: false,
            persist: true,
            notice: "G  Settings     C  Camera     O  Autopilot     M  Travel".into(),
            until: now + Duration::from_secs(7),
            search: String::new(),
            err: "",
            job: None,
            route_job: None,
            route: None,
            route_line: vec![],
            auto: Default::default(),
            guidance: None,
            guidance_refresh: now,
            reroute_after: now,
            weather_job: None,
            weather: None,
            weather_refresh: now,
            weather_override: false,
            retry: now,
            acc: 0.,
        }
    }
    fn toast(&mut self, s: &str) {
        self.notice = s.to_owned();
        self.until = Instant::now() + Duration::from_secs(3);
    }
    fn select_engine(&mut self, engine: Engine) {
        self.engine = engine;
        if self.menu == Menu::Pause {
            self.engine_preview = Some(Instant::now());
        }
        if !self.persist || engine.save().is_none() {
            self.toast(&format!(
                "{} engine   /   Current drive only",
                engine.label()
            ));
        } else {
            self.toast(&format!("{} engine", engine.label()));
        }
    }
    /// Set the 0-100 km/h time from a normalised slider position (log scale).
    fn set_accel(&mut self, t: f32) {
        let t = t.clamp(0., 1.);
        self.accel_time = (0.1 * 1000f32.powf(t)).clamp(0.1, 100.);
        self.sim.accel_time = self.accel_time;
    }
    fn nudge_accel(&mut self, delta: f32) {
        let t = ((self.accel_time.clamp(0.1, 100.) * 10.).log10() / 3.).clamp(0., 1.);
        self.set_accel(t + delta);
    }
    fn set_speed(&mut self, t: f32) {
        self.top_speed_kmh = 60. * (1000f32 / 60.).powf(t.clamp(0., 1.));
        self.sim.top_speed = self.top_speed_kmh / 3.6;
    }
    fn speed_pointer(&mut self, lx: f32, ly: f32, dragging: bool, lw: f32, lh: f32) -> bool {
        let (gx, gy, gw, gh) = ui::speed_slider_geom(lw, lh);
        let hit = lx >= gx - 12. && lx <= gx + gw + 12. && ly >= gy - 8. && ly <= gy + gh + 8.;
        if dragging || hit {
            self.set_speed((lx - gx) / gw);
            true
        } else {
            false
        }
    }
    fn save_garage(&self) {
        if !self.persist {
            return;
        }
        let _ = (Garage {
            vehicle: self.sim.vehicle,
            grip: self.sim.grip_scale,
            color: self.color,
            top_speed_kmh: self.top_speed_kmh,
        })
        .save();
    }
    fn wheel_section(&mut self, active: bool) {
        if self.wheel_tab && !active {
            self.rig.calibrating = false;
            self.rig.listening = None;
            self.rig.drag = None;
            if !self.persist || self.rig.tune.save().is_none() {
                self.toast("Wheel settings active for this drive only");
            } else {
                self.toast("Wheel settings saved");
            }
        }
        self.wheel_tab = active;
    }
    fn select_vehicle(&mut self, vehicle: Vehicle) {
        self.sim.vehicle = vehicle;
        self.save_garage();
        self.toast(vehicle.label());
    }
    fn grip_pointer(&mut self, lx: f32, ly: f32, dragging: bool, lw: f32, lh: f32) -> bool {
        let (gx, gy, gw, gh) = ui::grip_slider_geom(lw, lh);
        if dragging || lx >= gx - 12. && lx <= gx + gw + 12. && ly >= gy - 8. && ly <= gy + gh + 8.
        {
            self.sim.grip_scale = garage::grip_at((lx - gx) / gw);
            true
        } else {
            false
        }
    }
    fn pointer_logical(&self, x: i32, y: i32, win: (u32, u32), draw: (u32, u32)) -> (f32, f32) {
        let px = x as f32 * draw.0 as f32 / win.0.max(1) as f32;
        let py = y as f32 * draw.1 as f32 / win.1.max(1) as f32;
        let scale = (draw.0 as f32 / 1250.).min(draw.1 as f32 / 760.);
        (px / scale, py / scale)
    }
    fn slider_pointer(&mut self, lx: f32, ly: f32, dragging: bool, lw: f32, lh: f32) -> bool {
        let (gx, gy, gw, gh) = ui::accel_slider_geom(lw, lh);
        let hit = lx >= gx - 12. && lx <= gx + gw + 12. && ly >= gy - 8. && ly <= gy + gh + 8.;
        if dragging || hit {
            self.set_accel((lx - gx) / gw);
            true
        } else {
            false
        }
    }
    fn set(&mut self, m: Menu) {
        self.engine_preview = None;
        self.drag_slider = false;
        self.drag_grip = false;
        self.drag_speed = false;
        self.rig.drag = None;
        if self.wheel_tab && m != Menu::Pause {
            self.wheel_section(false);
        }
        self.menu = m;
        self.acc = 0.;
        if m == Menu::Pause {
            self.rig.tab(0);
            self.setup = Setup::default();
            self.wheel_tab = false;
        }
        if matches!(m, Menu::Travel | Menu::Gps) {
            self.search.clear();
            self.err = "";
        }
        if m == Menu::Drive {
            self.wheel.armed = false;
        }
    }
    fn wheel_key(&mut self, k: K) {
        if self.rig.calibrating {
            match k {
                K::Return | K::KpEnter => self.rig.capture(&mut self.wheel, &mut self.setup, false),
                K::S if self.setup.can_skip_clutch() => {
                    self.rig.capture(&mut self.wheel, &mut self.setup, true);
                }
                K::Escape | K::G => self.rig.calibrating = false,
                K::Backspace => {
                    self.wheel.apply(Profile::default());
                    self.setup = Setup::default();
                    self.rig.calibrating = false;
                    self.rig.message = "Factory mapping restored";
                }
                _ => {}
            }
            return;
        }
        if self.rig.listening.is_some() && k == K::Escape {
            self.rig.listening = None;
            return;
        }
        let rows = rig::ROWS[self.rig.tab];
        match k {
            K::Escape | K::G | K::S => self.set(Menu::Drive),
            K::Tab => self.rig.tab((self.rig.tab + 1) % rig::TABS.len()),
            K::Up => self.rig.row = (self.rig.row + rows - 1) % rows,
            K::Down => self.rig.row = (self.rig.row + 1) % rows,
            K::Right => self.rig.change(1.),
            K::Left => self.rig.change(-1.),
            K::Return | K::KpEnter => self.rig.select(),
            K::C => {
                self.rig.tab(0);
                self.setup = Setup::default();
                self.rig.calibrating = true;
            }
            K::U => {
                self.rig.tab(0);
                self.setup = Setup::for_clutch(self.wheel.profile);
                self.rig.calibrating = true;
            }
            K::Z => {
                self.rig.message = if self.wheel.zero() {
                    if self.wheel.apply(self.wheel.profile) {
                        "Center saved"
                    } else {
                        "Centered for this drive"
                    }
                } else {
                    "Hold the G29 straight and retry"
                };
            }
            K::Backspace => {
                self.rig.release_feedback();
                self.rig.tune = rig::Tuning::default();
                self.rig.paddle_gate = Gate::Neutral;
                self.rig.listening = None;
                self.rig.message = "Tuning and buttons reset";
            }
            _ => {}
        }
    }
    fn wheel_click(&mut self, x: f32, y: f32) {
        self.rig.drag = None;
        if self.rig.calibrating {
            if (585.0..639.).contains(&y) {
                if (829.0..1031.).contains(&x) {
                    self.wheel_key(K::Return)
                } else if (598.0..818.).contains(&x) {
                    self.wheel_key(K::Escape)
                } else if (413.0..586.).contains(&x) {
                    self.wheel_key(K::S)
                }
            }
            return;
        }
        if (595.0..641.).contains(&y) {
            match x as i32 {
                28..=192 => self.wheel_key(K::C),
                202..=369 => self.wheel_key(K::Z),
                382..=587 => self.wheel_key(K::U),
                634..=800 => self.wheel_key(K::Backspace),
                813..=1031 => self.wheel_key(K::S),
                _ => {}
            }
        } else if (409.0..1033.).contains(&x) {
            if (106.0..151.).contains(&y) {
                self.rig.tab(((x - 409.) / rig::TAB_WIDTH) as usize)
            } else if (168.0..532.).contains(&y) {
                let row = ((y - 168.) / 52.) as usize;
                if row >= rig::ROWS[self.rig.tab] {
                    return;
                }
                self.rig.row = row;
                if self.rig.tab == 3 {
                    let choice = ((x - rig::SHIFTER_CHOICE_X) / rig::SHIFTER_CHOICE_W).floor();
                    if choice >= 0. {
                        if row == 0 {
                            if let Some(&mode) = Transmission::OPTIONS.get(choice as usize) {
                                self.rig.set_transmission(mode);
                            }
                        } else if choice < 2. {
                            self.rig.set_five_speed(choice == 0.);
                        }
                    }
                } else if let Some(i) = self.rig.slider() {
                    if (632.0..951.).contains(&x) {
                        self.rig.slide(i, x);
                        self.rig.drag = Some(i);
                    }
                } else if self.rig.tab != 1 || x > 918. {
                    self.rig.select();
                }
            }
        }
    }
    fn key(&mut self, k: K) -> bool {
        if self.menu == Menu::Pause
            && self.wheel_tab
            && k == K::Escape
            && (self.rig.calibrating || self.rig.listening.is_some())
        {
            self.wheel_key(k);
            return true;
        }
        if !matches!(self.menu, Menu::Travel | Menu::Gps) && k == K::I {
            let enabled = !self.rig.tune.feedback_enabled;
            self.rig.set_feedback(enabled);
            let saved = self.rig.tune.save().is_some();
            self.toast(match (enabled, saved) {
                (true, true) => "Wheel feedback on   /   Center wheel and release gas",
                (true, false) => "Wheel feedback on for this drive",
                (false, true) => "Wheel feedback off",
                (false, false) => "Wheel feedback off for this drive",
            });
            return true;
        }
        if k == K::Escape {
            if matches!(self.menu, Menu::Gps | Menu::Travel) {
                self.route_job = None;
            }
            self.set(if self.menu == Menu::Drive {
                Menu::Pause
            } else {
                Menu::Drive
            });
            return true;
        }
        if matches!(self.menu, Menu::Travel | Menu::Gps) && matches!(k, K::G | K::J | K::U) {
            return true;
        }
        if k == K::G {
            self.set(if self.menu == Menu::Pause {
                Menu::Drive
            } else {
                Menu::Pause
            });
            return true;
        }
        if k == K::J {
            if self.menu == Menu::Pause {
                self.wheel_section(!self.wheel_tab);
            } else if self.menu == Menu::Drive {
                self.set(Menu::Pause);
                self.wheel_section(true);
            }
            return true;
        }
        if self.menu == Menu::Pause && self.wheel_tab {
            self.wheel_key(k);
            return true;
        }
        if matches!(self.menu, Menu::Gps | Menu::Travel) {
            // While typing a destination, printable keys belong to the text
            // field. Only Backspace, Return (Navigate) and Tab act on the menu,
            // so typing "1 Main St" cannot fire a button shortcut mid-address.
            let busy = self.route_job.is_some() || self.job.is_some();
            match text_action(self.menu, k, !self.search.trim().is_empty(), busy) {
                TextAction::Backspace => {
                    self.search.pop();
                }
                TextAction::Navigate => self.start_navigation(),
                TextAction::ClearRoute => {
                    self.route_job = None;
                    self.route = None;
                    self.guidance = None;
                    self.route_line.clear();
                    self.set(Menu::Drive);
                    self.toast("GPS route cleared");
                }
                TextAction::LoadMap => {
                    self.job = Some(maps::load(String::new(), None));
                }
                TextAction::None => {}
            }
            return true;
        }
        match k {
            K::Q => return false,
            K::U => {
                if self.w.city {
                    self.set(Menu::Gps);
                } else {
                    self.toast("GPS is available on real-world maps");
                }
            }
            K::Z => {
                if self.wheel.zero() {
                    self.toast("G29 centered");
                } else {
                    self.toast("Connect the G29 and hold it straight");
                }
            }
            K::M => self.set(Menu::Travel),
            K::C => {
                self.mode = (self.mode + 1) % car::CAMERAS.len();
                self.set(Menu::Drive);
                self.toast(car::CAMERAS[self.mode]);
            }
            K::V => {
                self.color = (self.color + 1) % car::COLORS.len();
                self.save_garage();
                self.set(Menu::Drive);
            }
            K::X => self.select_vehicle(self.sim.vehicle.next(1)),
            K::L => {
                self.rt = !self.rt;
                self.toast(if self.rt {
                    "Ray tracing on"
                } else {
                    "Ray tracing off"
                });
            }
            K::P => {
                self.weather_override = true;
                self.wet = !self.wet;
                self.toast(if self.wet {
                    "Wet pavement"
                } else {
                    "Dry pavement"
                });
            }
            K::H => self.hud = !self.hud,
            K::O => self.toggle_autopilot(),
            K::N => {
                self.dusk = (self.dusk + 1) % 3;
                self.toast(["Daylight", "Golden hour", "Night"][self.dusk as usize]);
                self.set(Menu::Drive);
            }
            K::R => {
                self.sim.reset(&self.w, self.sim.car.pos);
                self.rig.paddle_gate = Gate::Neutral;
                self.set(Menu::Drive);
                self.toast("Car recovered and repaired");
            }
            K::T if !self.w.city => {
                self.sim.start_race(&self.w);
                self.rig.paddle_gate = Gate::Neutral;
                self.set(Menu::Drive);
                self.toast("Pass 12 turquoise gates   /   Timer starts when you move");
            }
            K::Y => {
                self.traffic = !self.traffic;
                self.sim.traffic.clear();
            }
            K::K => {
                self.sound = !self.sound;
                self.toast(if self.sound { "Engine on" } else { "Muted" });
            }
            K::E => self.select_engine(self.engine.next()),
            K::B => {
                let mode = if self.wheel.live.is_some() {
                    self.rig.tune.transmission
                } else {
                    Transmission::Automatic
                };
                if mode == Transmission::HPattern {
                    self.toast("Use the H-pattern shifter to select reverse");
                } else if self.sim.car.speed.abs() < 1.25 {
                    self.sim.car.speed = 0.;
                    let reverse = if mode == Transmission::Paddles {
                        let reverse = self.rig.paddle_gate != Gate::Reverse;
                        self.rig.paddle_gate = if reverse {
                            Gate::Reverse
                        } else {
                            Gate::Forward(1)
                        };
                        reverse
                    } else {
                        self.sim.car.toggle_automatic_reverse()
                    };
                    self.toast(if reverse {
                        if self.wheel.live.is_some() {
                            "Reverse   /   Press gas to back up"
                        } else {
                            "Reverse   /   Hold S or Down to back up"
                        }
                    } else {
                        "Drive"
                    });
                } else {
                    self.toast("Brake to a stop before shifting");
                }
            }
            K::Left | K::A if self.menu == Menu::Pause => self.nudge_accel(-0.02),
            K::Right | K::D if self.menu == Menu::Pause => self.nudge_accel(0.02),
            K::Minus if self.menu == Menu::Pause => {
                self.sim.grip_scale =
                    garage::grip_at(garage::grip_position(self.sim.grip_scale) - 0.02);
                self.save_garage();
            }
            K::Equals if self.menu == Menu::Pause => {
                self.sim.grip_scale =
                    garage::grip_at(garage::grip_position(self.sim.grip_scale) + 0.02);
                self.save_garage();
            }
            K::Return => self.set(Menu::Drive),
            _ => {}
        }
        true
    }
    fn project_route(&mut self) {
        self.route_line.clear();
        if let (Some(route), Some(center)) = (&self.route, self.w.center) {
            self.route_line
                .extend(route.points.iter().map(|&p| maps::positioned(center, p)));
        }
    }
    fn start_navigation(&mut self) {
        if self.search.trim().is_empty() || self.route_job.is_some() {
            return;
        }
        let Some(center) = self.w.center else {
            self.err = "Load a real-world starting location first (Drive there).";
            return;
        };
        self.err = "";
        self.route_job = Some(maps::route(
            maps::moved(center, self.sim.car.pos),
            self.search.trim().to_owned(),
        ));
    }
    fn toggle_autopilot(&mut self) {
        self.auto.on = !self.auto.on;
        self.auto.done = false;
        if self.auto.on {
            let route = self.route.is_some() && self.route_line.len() >= 2;
            self.toast(if route {
                "Autopilot on   /   following the route"
            } else {
                "Autopilot on   /   following the road"
            });
        } else {
            self.toast("Autopilot off");
        }
    }
    fn start_travel(&mut self) {
        if self.job.is_none() && !self.search.trim().is_empty() {
            self.route_job = None;
            self.err = "";
            self.job = Some(maps::load(self.search.trim().to_owned(), None));
        }
    }
    fn update_guidance(&mut self, now: Instant) {
        if now < self.guidance_refresh {
            return;
        }
        self.guidance_refresh = now + Duration::from_millis(300);
        self.guidance = self.route.as_ref().and_then(|route| {
            self.w
                .center
                .and_then(|center| maps::guidance(route, maps::moved(center, self.sim.car.pos)))
        });
        if self.menu == Menu::Drive
            && self.route_job.is_none()
            && now >= self.reroute_after
            && self.guidance.as_ref().is_some_and(|g| g.off_route)
            && let (Some(route), Some(center)) = (&self.route, self.w.center)
        {
            self.route_job = Some(maps::route(
                maps::moved(center, self.sim.car.pos),
                route.name.clone(),
            ));
            self.reroute_after = now + Duration::from_secs(20);
        }
    }
    fn online_updates(&mut self, now: Instant) {
        use std::sync::mpsc::TryRecvError;
        if let Some(job) = &self.route_job {
            match job.try_recv() {
                Ok(Ok(route)) => {
                    let notice =
                        format!("GPS: {:.1} km  /  {}", route.distance / 1000., route.name);
                    self.route = Some(route);
                    self.route_job = None;
                    self.project_route();
                    self.guidance_refresh = Instant::now();
                    if self.menu != Menu::Drive {
                        self.set(Menu::Drive);
                    }
                    self.toast(&notice);
                }
                Ok(Err(e)) => {
                    self.route_job = None;
                    self.err = e;
                    if self.menu == Menu::Drive {
                        self.toast(e);
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.route_job = None;
                    self.err = "GPS request failed. Try another destination.";
                    if self.menu == Menu::Drive {
                        self.toast(self.err);
                    }
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(job) = &self.weather_job {
            match job.try_recv() {
                Ok(weather) => {
                    self.weather_job = None;
                    if let Some(weather) = weather {
                        if !self.weather_override {
                            self.wet = weather.wet;
                        }
                        self.weather = Some(weather);
                    }
                }
                Err(TryRecvError::Disconnected) => self.weather_job = None,
                Err(TryRecvError::Empty) => {}
            }
        } else if now >= self.weather_refresh
            && let Some(center) = self.w.center
        {
            self.weather_job = Some(maps::weather(center));
            self.weather_refresh = now + Duration::from_secs(600);
        }
    }
    fn loader(&mut self, renderer: &mut render::Renderer) {
        if let Some(job) = &self.job {
            let shift = job.shift;
            let result = match job.rx.try_recv() {
                Ok(r) => r,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Map load failed. Try another location."),
            };
            self.job = None;
            match result {
                Ok((w, scene)) => {
                    renderer.upload(scene);
                    if let Some(delta) = shift {
                        self.sim.car.pos -= delta;
                        self.sim.last.pos -= delta;
                        self.sim.road = w.near(self.sim.car.pos).0.road;
                    } else {
                        let (vehicle, grip) = (self.sim.vehicle, self.sim.grip_scale);
                        self.sim = Sim::new(&w);
                        self.sim.vehicle = vehicle;
                        self.sim.grip_scale = grip;
                        self.sim.top_speed = self.top_speed_kmh / 3.6;
                        self.sim.accel_time = self.accel_time;
                        self.rig.paddle_gate = Gate::Neutral;
                        self.route_job = None;
                        self.route = None;
                        self.guidance = None;
                        self.weather_job = None;
                        self.weather = None;
                        self.weather_override = false;
                        self.weather_refresh = Instant::now();
                        self.set(Menu::Drive);
                        self.toast(&format!("Welcome to {}", w.name));
                    }
                    self.w = w;
                    self.project_route();
                    self.acc = 0.;
                }
                Err(e) => {
                    self.retry = Instant::now() + Duration::from_secs(10);
                    self.err = e;
                    if self.menu != Menu::Travel {
                        self.toast(e)
                    }
                }
            }
        } else if let Some(center) = self.w.center
            && self.menu == Menu::Drive
            && self.sim.car.pos.length() > 435.
            && Instant::now() > self.retry
        {
            self.job = Some(maps::load(
                self.w.name.clone(),
                Some((self.sim.car.pos, center)),
            ));
        }
    }
}

fn start_vr(game: &mut Game) -> Option<vr::Bridge> {
    match vr::Bridge::start() {
        Ok(bridge) => {
            let notice = format!("Quest VR ready  /  Open http://127.0.0.1:{}", vr::PORT);
            eprintln!("{notice}");
            game.toast(&notice);
            Some(bridge)
        }
        Err(e) => {
            eprintln!("Quest VR could not start: {e}");
            game.toast("Quest VR port unavailable");
            None
        }
    }
}

fn main() -> Result<(), String> {
    // SDL 3.4's HIDAPI Logitech driver has no haptic effects: it takes the G29
    // away from the IOKit force-feedback service, so springs silently fail.
    // Keep the G29 on SDL's native IOKit joystick path, which exposes FF.
    // This must be set before SDL initializes joysticks.
    sdl2::hint::set("SDL_JOYSTICK_HIDAPI_LG4FF", "0");
    let args = std::env::args().collect::<Vec<_>>();
    let smoke = args.iter().any(|s| s == "--smoke");
    let crash_demo = smoke && args.iter().any(|s| s == "--crash-demo");
    let nav_demo = smoke && args.iter().any(|s| s == "--nav-demo");
    let city = args
        .iter()
        .position(|s| s == "--place")
        .and_then(|i| args.get(i + 1));
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let attr = video.gl_attr();
    attr.set_context_profile(GLProfile::Core);
    attr.set_context_version(4, 1);
    attr.set_depth_size(24);
    attr.set_double_buffer(true);
    let mut builder = video.window("Roadbound Ultra", 1280, 800);
    builder
        .position_centered()
        .resizable()
        .opengl()
        .allow_highdpi();
    if smoke {
        builder.hidden();
    }
    let (mut window, _ctxt) = [4, 0]
        .into_iter()
        .find_map(|samples| {
            attr.set_multisample_buffers((samples > 0) as u8);
            attr.set_multisample_samples(samples);
            let w = builder.build().ok()?;
            let ctx = w.gl_create_context().ok()?;
            Some((w, ctx))
        })
        .ok_or("Could not initialize the 3D graphics context")?;
    let _ = window.set_minimum_size(780, 500);
    let _ = video.gl_set_swap_interval(if smoke { 0 } else { 1 });
    let g = unsafe {
        glow::Context::from_loader_function(|n| video.gl_get_proc_address(n) as *const _)
    };
    let mut ui = ui::Ui::new();
    let mut renderer = render::Renderer::new(g, &ui);
    let mut w = if crash_demo {
        world::crash_test()
    } else if let Some(q) = city {
        maps::city(q, None)?
    } else {
        world::coast()
    };
    renderer.upload(render::Scene::prepare(&mut w));
    let mut game = Game::new(w);
    if smoke {
        game.persist = false;
        game.sim.vehicle = args
            .iter()
            .position(|s| s == "--vehicle")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| {
                Vehicle::ALL
                    .into_iter()
                    .find(|v| v.label().eq_ignore_ascii_case(s))
                    .or_else(|| {
                        custom_car::cars()
                            .iter()
                            .position(|car| car.id == *s)
                            .map(Vehicle::Custom)
                    })
            })
            .unwrap_or(Vehicle::Coupe);
        game.sim.grip_scale = 1.;
        if crash_demo {
            game.sim.car.speed = 27.;
            game.traffic = false;
        }
        game.color = 0;
        if nav_demo && let Some(center) = game.w.center {
            let end = maps::moved(center, vec2(300., -220.));
            let query = format!("{:.6}, {:.6}", end.0, end.1);
            let start = maps::moved(center, game.sim.car.pos);
            match maps::route(start, query).recv_timeout(Duration::from_secs(20)) {
                Ok(Ok(route)) => {
                    eprintln!("Navigation demo: {} turns", route.maneuvers.len());
                    game.route = Some(route);
                    game.project_route();
                }
                other => eprintln!("Navigation demo unavailable: {:?}", other.err()),
            }
        }
    }
    let mut vr = if !smoke && args.iter().any(|s| s == "--vr") {
        start_vr(&mut game)
    } else {
        None
    };
    game.rt = !args.iter().any(|s| s == "--no-rt");
    game.wet = !args.iter().any(|s| s == "--dry");
    game.weather_override = !game.wet;
    game.hud = !args.iter().any(|s| s == "--no-hud");
    if args.iter().any(|s| s == "--autopilot") {
        game.auto.on = true;
    }
    if !smoke && args.iter().any(|s| s == "--wheel") {
        game.set(Menu::Pause);
        game.wheel_tab = true;
    }
    let mut motor = if smoke { None } else { engine::open(&sdl) };
    let mut events = sdl.event_pump()?;
    let mut mesh = mesh::Mesh::default();
    let mut fx = mesh::Mesh::default();
    let mut last = Instant::now();
    let mut count = 0;
    let mut fps = 0.;
    let mut since = last;
    let mut total = 0;
    let mut typing = false;
    let mut was_live = false;
    let mut focused = true;
    let mut mirror_window = false;
    let benchmark = smoke && args.iter().any(|s| s == "--benchmark");
    let mut timings = Vec::with_capacity(177);
    video.text_input().stop();
    'drive: loop {
        let frame_start = Instant::now();
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. } => break 'drive,
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } if !smoke => {
                    focused = false;
                    game.rig.drag = None;
                    game.rig.release_feedback();
                    game.rig.message = "";
                    if game.menu == Menu::Drive {
                        game.set(Menu::Pause);
                    }
                }
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } => {
                    focused = true;
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if game.menu == Menu::Drive && game.hud => {
                    let (lx, ly) =
                        game.pointer_logical(x, y, window.size(), window.drawable_size());
                    if ui::autopilot_at(ui.w, ui.h, lx, ly) {
                        game.toggle_autopilot();
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if game.menu == Menu::Pause => {
                    let (lx, ly) =
                        game.pointer_logical(x, y, window.size(), window.drawable_size());
                    if let Some(wheel_tab) = ui::settings_tab_at(ui.w, ui.h, lx, ly, game.wheel_tab)
                    {
                        game.wheel_section(wheel_tab);
                    } else if game.wheel_tab {
                        game.wheel_click(
                            lx - (ui.w - rig::SIZE.0) * 0.5,
                            ly - (ui.h - rig::SIZE.1) * 0.5,
                        );
                    } else if ui::settings_vr_at(ui.w, ui.h, lx, ly) && !smoke {
                        if vr.take().is_some() {
                            game.toast("Quest VR disconnected");
                        } else {
                            vr = start_vr(&mut game);
                        }
                    } else if let Some(engine) = ui::engine_at(ui.w, ui.h, lx, ly) {
                        game.select_engine(engine);
                    } else if let Some(step) = ui::vehicle_at(ui.w, ui.h, lx, ly) {
                        game.select_vehicle(game.sim.vehicle.next(step));
                    } else {
                        game.drag_grip = game.grip_pointer(lx, ly, false, ui.w, ui.h);
                        game.drag_speed = game.speed_pointer(lx, ly, false, ui.w, ui.h);
                        game.drag_slider = game.drag_grip
                            || game.drag_speed
                            || game.slider_pointer(lx, ly, false, ui.w, ui.h);
                    }
                }
                Event::MouseMotion { x, y, .. } if game.menu == Menu::Pause && game.wheel_tab => {
                    if let Some(i) = game.rig.drag {
                        let (x, _) =
                            game.pointer_logical(x, y, window.size(), window.drawable_size());
                        game.rig.slide(i, x - (ui.w - rig::SIZE.0) * 0.5);
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if game.menu == Menu::Travel => {
                    let (lx, ly) =
                        game.pointer_logical(x, y, window.size(), window.drawable_size());
                    match ui::travel_at(ui.w, ui.h, lx, ly) {
                        Some(true) => game.start_navigation(),
                        Some(false) => game.start_travel(),
                        None => {}
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } if game.menu == Menu::Gps => {
                    let (lx, ly) =
                        game.pointer_logical(x, y, window.size(), window.drawable_size());
                    if ui::stop_navigation_at(ui.w, ui.h, lx, ly) {
                        game.route_job = None;
                        game.route = None;
                        game.guidance = None;
                        game.route_line.clear();
                        game.set(Menu::Drive);
                        game.toast("Navigation stopped");
                    }
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    if game.drag_grip || game.drag_speed {
                        game.save_garage();
                    }
                    game.drag_slider = false;
                    game.drag_grip = false;
                    game.drag_speed = false;
                    game.rig.drag = None;
                }
                Event::MouseMotion { x, y, .. } if game.drag_slider && game.menu == Menu::Pause => {
                    let (lx, ly) =
                        game.pointer_logical(x, y, window.size(), window.drawable_size());
                    if game.drag_grip {
                        game.grip_pointer(lx, ly, true, ui.w, ui.h);
                    } else if game.drag_speed {
                        game.speed_pointer(lx, ly, true, ui.w, ui.h);
                    } else {
                        game.slider_pointer(lx, ly, true, ui.w, ui.h);
                    }
                }
                Event::TextInput { text, .. } if matches!(game.menu, Menu::Travel | Menu::Gps) => {
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if game.search.len() < 48 {
                            game.search.push(c)
                        }
                    }
                }
                Event::KeyDown {
                    keycode: Some(k),
                    repeat: false,
                    ..
                } => {
                    if k == K::F && matches!(game.menu, Menu::Drive | Menu::Pause) {
                        let full = window.fullscreen_state() == FullscreenType::Off;
                        let _ = window.set_fullscreen(if full {
                            FullscreenType::Desktop
                        } else {
                            FullscreenType::Off
                        });
                    } else if !game.key(k) {
                        break 'drive;
                    }
                }
                _ => {}
            }
        }
        if matches!(game.menu, Menu::Travel | Menu::Gps) != typing {
            typing = !typing;
            if typing {
                video.text_input().start()
            } else {
                video.text_input().stop()
            }
        }
        game.loader(&mut renderer);
        if !smoke {
            game.online_updates(now);
        }
        game.wheel.poll();
        let mut input = game
            .wheel
            .live
            .map(|r| game.rig.tune.wheel_input(&game.wheel.profile, r))
            .unwrap_or_default();
        if !game.wheel.armed {
            input.gas = 0.;
        }
        if game.menu == Menu::Pause && game.wheel_tab && focused && !smoke {
            if !game.rig.calibrating {
                game.rig.bind(game.wheel.pressed);
            }
        }
        if was_live && game.wheel.live.is_none() {
            game.rig.release_feedback();
            game.rig.paddle_gate = Gate::Neutral;
            game.rig.message = "G29 disconnected";
            game.rig.listening = None;
            game.setup = Setup::default();
            if game.menu == Menu::Drive {
                game.set(Menu::Pause);
            }
            game.toast("Wheel disconnected    /    Esc for keyboard");
        }
        if !was_live && game.wheel.centered {
            game.toast(
                "G29 ready    /    Z  Set center     G  Wheel settings     C  View     M  Travel",
            );
        }
        was_live = game.wheel.live.is_some();
        if !smoke && focused && game.menu == Menu::Drive {
            for (b, k) in [(1, K::B), (2, K::C), (3, K::R), (6, K::Escape)] {
                if game.rig.tune.action_buttons(game.wheel.pressed)
                    & (1 << game.rig.tune.buttons[b])
                    != 0
                {
                    game.key(k);
                }
            }
            if game.menu == Menu::Drive
                && game.rig.tune.transmission == Transmission::Paddles
                && let Some(report) = game.wheel.live
            {
                game.rig
                    .shift_paddles(game.wheel.pressed, report.buttons, game.sim.car.speed);
                input.gate = Some(game.rig.paddle_gate);
            }
        }
        let keys = events.keyboard_state();
        let down = |a, b| keys.is_scancode_pressed(a) || keys.is_scancode_pressed(b);
        let steer = down(S::D, S::Right) as i32 - down(S::A, S::Left) as i32;
        if steer != 0 {
            input.steer = steer as f32;
            input.keys = true;
        }
        if down(S::W, S::Up) {
            input.gas = 1.;
        }
        if down(S::S, S::Down) {
            input.brake = 1.;
        }
        input.direction_keys = down(S::W, S::Up) || down(S::S, S::Down);
        input.hand |= keys.is_scancode_pressed(S::Space);
        if smoke {
            // Frames 50..=88 hold gas and brake together for a burnout demo.
            input = Input {
                gas: if total < 90 && !crash_demo { 1. } else { 0. },
                brake: if (50..=88).contains(&total) && !crash_demo {
                    1.
                } else {
                    0.
                },
                ..Default::default()
            };
            game.mode = match total {
                36..=50 | 54..=74 => 3,
                90..=119 => 1,
                120..=139 => 2,
                _ => 0,
            };
            if crash_demo {
                game.mode = 7;
            }
            if total == 140 {
                game.night = 1.;
                game.dusk = 2;
            }
            if total == 132 && !game.w.city {
                game.sim.car.damage = 0.91;
                game.sim.car.dents = vec4(0.8, 0.62, 0.98, 0.15);
            }
            if (132..=138).contains(&total) && !game.w.city {
                game.mode = 3;
            }
            if total == 161 {
                if nav_demo {
                    game.set(Menu::Travel);
                    game.search = "Brooklyn Bridge, New York".to_owned();
                } else {
                    game.menu = Menu::Pause;
                }
            }
            if total == 165 && !nav_demo {
                game.key(K::J);
                let saved = game.rig.tune.clone();
                game.wheel_click(653., 193.);
                assert_eq!(game.rig.tune.values[0], 180.);
                game.key(K::Right);
                assert_eq!(game.rig.tune.values[0], 210.);
                game.rig.tune = saved;
                game.rig.drag = None;
            }
            if total == 169 && !nav_demo {
                game.wheel_click(640., 124.);
                assert_eq!(game.rig.tab, 1);
            }
            if total == 171 && !nav_demo {
                game.wheel_click(800., 127.);
                assert_eq!(game.rig.tab, 2);
            }
            if total == 173 && !nav_demo {
                game.wheel_key(K::C);
            }
            if total == 175 && !nav_demo {
                game.wheel_key(K::Escape);
                game.wheel_click(950., 124.);
                assert_eq!(game.rig.tab, 3);
                game.wheel_click(824., 190.);
                assert_eq!(game.rig.tune.transmission, Transmission::Paddles);
                game.wheel_click(710., 242.);
                assert!(game.rig.tune.five_speed);
            }
            if total == 176 && !nav_demo {
                game.wheel_click(470., 616.);
                assert!(game.rig.calibrating && game.setup.clutch_only);
            }
        }
        // Autopilot replaces the driver's inputs while engaged. With a route it
        // drives to the destination; without one it follows the current road.
        if game.auto.on && game.menu == Menu::Drive {
            if !smoke && (input.brake > 0.25 || input.hand || input.steer.abs() > 0.6) {
                game.auto.on = false;
                game.auto.done = false;
                game.toast("Autopilot off   /   manual control");
            } else {
                let route = if game.route.is_some() {
                    game.route_line.as_slice()
                } else {
                    &[]
                };
                let arrived = game.guidance.as_ref().is_some_and(|g| g.arrived);
                input = game.auto.with_traffic(
                    &game.w,
                    &game.sim.car,
                    route,
                    arrived,
                    &game.sim.traffic,
                );
                if game.auto.done {
                    game.auto.on = false;
                    game.auto.done = false;
                    game.toast("Autopilot   /   destination reached");
                }
            }
        }
        let active = game.menu == Menu::Drive && (focused || smoke);
        if focused && !smoke && !matches!(game.menu, Menu::Travel | Menu::Gps) {
            game.rig.connect_feedback(&sdl, &game.wheel, now);
        }
        if active {
            game.sim.wet = game.wet;
            game.sim.accel_time = game.accel_time;
            game.acc += if smoke { 1. / 60. } else { dt };
            while game.acc >= DT {
                game.sim.step(&game.w, input, game.traffic);
                game.acc -= DT;
            }
            let lighting = [0., 0.48, 1.][game.dusk as usize];
            game.night += (lighting - game.night) * (1. - (-0.32 * dt).exp());
        }
        if let Some(ff) = &mut game.rig.motor {
            let engage = active && !smoke && game.wheel.fresh();
            if !ff.tick(
                engage,
                game.rig.tune.values[6],
                game.sim.car.speed,
                game.sim.car.slip,
            ) {
                game.rig.feedback_interrupted(now);
                game.toast("Feedback interrupted   /   Center the wheel and lift gas to reconnect");
            }
        }
        // Show the actual pedal action in keyboard reverse, not the physical
        // key's original brake binding (which would light the brake lamps).
        input = game.sim.car.driving_input(input);
        let simulation_end = Instant::now();
        if let Some(dev) = &mut motor {
            let preview = game
                .engine_preview
                .filter(|_| focused && game.menu == Menu::Pause)
                .map(|start| start.elapsed().as_secs_f32() / 1.65)
                .filter(|&time| time < 1.);
            let mut a = dev.lock();
            a.engine = game.engine;
            a.wet = game.wet;
            a.on = game.sound && (active || preview.is_some());
            if let Some(time) = preview {
                let rev = (time * std::f32::consts::PI).sin().powf(1.45);
                a.rpm = 1000. + 5550. * rev;
                a.gas = if time < 0.56 { 0.16 + 0.84 * rev } else { 0. };
                a.skid = 0.;
                a.speed = 0.;
                a.inside = false;
            } else {
                a.rpm = game.sim.car.rpm();
                a.gas = game.sim.car.engine_load();
                a.skid = (game.sim.car.slip.abs() * 3.
                    + (input.hand as u8 as f32) * 0.6
                    + game.sim.car.burnout * 0.8)
                    .min(1.);
                a.speed = game.sim.car.speed.abs();
                a.inside = game.mode == 1 || vr.as_ref().is_some_and(vr::Bridge::streaming);
            }
        }
        let size = window.drawable_size();
        if size.1 == 0 || size.0 == 0 {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let c = game.sim.render_car(game.acc / DT);
        if renderer.player_vehicle() != game.sim.vehicle {
            renderer.set_player_vehicle(game.sim.vehicle);
        }
        if game.rt {
            renderer.sync_player_structure(&game.sim.car, game.sim.clock);
        }
        let vr_request = vr.as_mut().and_then(vr::Bridge::frame);
        let mirror = game.menu == Menu::Drive && vr.as_ref().is_some_and(vr::Bridge::streaming);
        if mirror != mirror_window {
            let _ = video.gl_set_swap_interval(if mirror { 0 } else { 1 });
            mirror_window = mirror;
        }
        if mirror && vr_request.is_none() {
            // The headset requests frames at its own rate. Leave its latest
            // desktop mirror visible instead of racing it with a third view.
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        let frame = car::camera(
            &game.w,
            &game.sim,
            c,
            if mirror { 1 } else { game.mode },
            car::COLORS[game.color],
            input.brake > 0.05 || input.hand,
            game.night,
            size,
        );
        game.update_guidance(now);
        frame.render(
            &game.w,
            &game.sim,
            &mut mesh,
            &mut fx,
            &game.route_line,
            game.guidance.as_ref(),
            game.rt && !mirror,
        );
        let geometry_end = Instant::now();
        if mirror {
            frame.vr_cabin(&mut mesh);
        }
        ui.begin(size);
        if game.hud && !(game.menu == Menu::Pause && game.wheel_tab) {
            ui.hud(
                &game.w,
                &game.sim,
                input,
                &game.wheel,
                frame.mode,
                fps,
                game.rt,
                game.rig.feedback_badge(),
                game.auto.on,
                &game.route_line,
                game.route.as_ref().map(|r| r.name.as_str()),
                game.guidance.as_ref(),
                game.weather,
            );
        }
        if game.w.city {
            ui.credits(
                game.weather.is_some(),
                game.w.worldcover,
                game.route.is_some(),
            );
        }
        match game.menu {
            Menu::Pause if game.wheel_tab => {
                ui.settings(&game.setup, &game.wheel, &game.rig);
                ui.settings_tabs(true);
            }
            Menu::Pause => {
                ui.pause(
                    game.traffic,
                    game.sound,
                    game.w.city,
                    game.rt,
                    game.wet,
                    game.accel_time,
                    game.top_speed_kmh,
                    game.engine,
                    game.sim.grip_scale,
                    game.sim.vehicle,
                    vr.is_some(),
                );
                ui.settings_tabs(false);
            }
            Menu::Travel => ui.travel(
                &game.search,
                game.job.is_some() || game.route_job.is_some(),
                game.err,
                false,
                game.w.city,
            ),
            Menu::Gps => ui.travel(&game.search, game.route_job.is_some(), game.err, true, true),
            Menu::Drive if now < game.until && !smoke && game.hud => ui.toast(&game.notice),
            _ => {}
        }
        if !mirror {
            renderer.draw(&frame, &mesh, &fx, &ui, game.rt, game.wet, game.weather);
        }
        if let Some(request) = vr_request {
            let cockpit;
            let view = if mirror {
                &frame
            } else {
                cockpit = car::camera(
                    &game.w,
                    &game.sim,
                    c,
                    1,
                    frame.paint,
                    frame.braking,
                    game.night,
                    size,
                );
                cockpit.render(
                    &game.w,
                    &game.sim,
                    &mut mesh,
                    &mut fx,
                    &game.route_line,
                    game.guidance.as_ref(),
                    false, // Quest stereo rendering is always raster-only.
                );
                cockpit.vr_cabin(&mut mesh);
                &cockpit
            };
            let views = request.eyes.map(|eye| view.vr_view(eye));
            match renderer.vr_frame(view, &views, &mesh, &fx, game.wet, game.weather) {
                Ok(pixels) => {
                    if mirror {
                        renderer.vr_mirror(size, &ui);
                    }
                    let _ = request.pixels.send(pixels);
                }
                Err(e) => {
                    eprintln!("Quest VR renderer: {e}");
                    vr = None;
                    game.toast("Quest VR renderer could not start");
                }
            }
        }
        let render_end = Instant::now();
        if smoke
            && !benchmark
            && [
                12, 46, 62, 74, 84, 107, 130, 138, 159, 163, 168, 170, 172, 174, 175, 176,
            ]
            .contains(&total)
        {
            renderer.capture(
                &frame.view,
                &format!(
                    "work/{}-{total}.png",
                    if crash_demo {
                        "crash"
                    } else if city.is_some() {
                        "city"
                    } else {
                        "drive"
                    }
                ),
            );
            if total == 84 && game.rt && !game.w.city {
                // Use identical geometry, camera, clock and overlay for an A/B capture.
                renderer.draw(&frame, &mesh, &fx, &ui, false, game.wet, game.weather);
                renderer.capture(&frame.view, "work/paired-raster.png");
            }
            eprintln!(
                "{}: pos={:?}, speed={:.1}, wheel={:?}, input={:?}",
                total,
                c.pos,
                c.speed,
                game.wheel.live,
                game.wheel
                    .live
                    .map(|r| game.rig.tune.wheel_input(&game.wheel.profile, r))
            );
        }
        window.gl_swap_window();
        if benchmark {
            timings.push([
                simulation_end.duration_since(frame_start).as_secs_f64() * 1000.,
                geometry_end.duration_since(simulation_end).as_secs_f64() * 1000.,
                render_end.duration_since(geometry_end).as_secs_f64() * 1000.,
                frame_start.elapsed().as_secs_f64() * 1000.,
            ]);
        }
        count += 1;
        total += 1;
        if since.elapsed().as_secs_f32() > 0.5 {
            fps = count as f32 / since.elapsed().as_secs_f32();
            count = 0;
            since = Instant::now();
        }
        if smoke && total >= 177 {
            eprintln!("render test complete {:?}, fps {:.1}", size, fps);
            if benchmark {
                for (i, name) in ["simulation", "geometry", "render submission", "total"]
                    .iter()
                    .enumerate()
                {
                    let mut samples: Vec<_> = timings.iter().skip(20).map(|t| t[i]).collect();
                    samples.sort_by(f64::total_cmp);
                    let n = samples.len();
                    eprintln!(
                        "benchmark {name}: median {:.2} ms, p95 {:.2} ms, p99 {:.2} ms",
                        samples[n / 2],
                        samples[n * 95 / 100],
                        samples[n * 99 / 100]
                    );
                    if i == 3 {
                        eprintln!(
                            "benchmark: {:.1} average fps, {:.1} 1% low fps, {}x{}, {} frames (first 20 warmup); GPU timing unavailable on this OpenGL path; total includes swap",
                            1000. / (samples.iter().sum::<f64>() / n as f64),
                            1000. / samples[n * 99 / 100],
                            size.0,
                            size.1,
                            n
                        );
                    }
                }
            }
            break;
        }
        if !active && !smoke {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    Ok(())
}

#[cfg(test)]
mod destination_typing_tests {
    use super::*;
    #[test]
    fn typing_a_address_never_fires_navigation_or_travel() {
        for menu in [Menu::Travel, Menu::Gps] {
            for k in [
                K::Num1,
                K::Num2,
                K::N,
                K::A,
                K::Space,
                K::Period,
                K::Comma,
                K::Minus,
                K::H,
                K::G,
                K::J,
                K::U,
            ] {
                assert_eq!(
                    text_action(menu, k, true, false),
                    TextAction::None,
                    "{menu:?} acted on {k:?} while typing"
                );
            }
            assert_eq!(
                text_action(menu, K::Backspace, true, false),
                TextAction::Backspace
            );
            // Return only submits once there is a destination and no lookup is
            // already running.
            assert_eq!(
                text_action(menu, K::Return, true, false),
                TextAction::Navigate
            );
            assert_eq!(text_action(menu, K::Return, false, false), TextAction::None);
            assert_eq!(text_action(menu, K::Return, true, true), TextAction::None);
        }
        assert_eq!(
            text_action(Menu::Travel, K::Tab, true, false),
            TextAction::LoadMap
        );
        assert_eq!(
            text_action(Menu::Gps, K::Tab, true, false),
            TextAction::ClearRoute
        );
    }
}
