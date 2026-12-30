mod car;
mod coupe;
mod engine;
mod feedback;
mod maps;
mod mesh;
mod ped;
mod rays;
mod render;
mod rig;
mod sim;
mod ui;
mod wheel;
mod world;
mod worldcover;
use engine::Engine;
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

#[derive(PartialEq, Eq, Copy, Clone)]
enum Menu {
    Drive,
    Pause,
    Wheel,
    Travel,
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
    dusk: bool,
    traffic: bool,
    sound: bool,
    engine: Engine,
    engine_preview: Option<Instant>,
    rt: bool,
    wet: bool,
    hud: bool,
    accel_time: f32,
    drag_slider: bool,
    notice: String,
    until: Instant,
    search: String,
    err: &'static str,
    job: Option<maps::Job>,
    retry: Instant,
    acc: f32,
}
impl Game {
    fn new(w: world::World) -> Self {
        let sim = Sim::new(&w);
        let now = Instant::now();
        Self {
            w,
            sim,
            wheel: Wheel::start(),
            setup: Setup::default(),
            rig: rig::Rig::load(),
            menu: Menu::Drive,
            mode: 0,
            color: 0,
            night: 0.,
            dusk: false,
            traffic: true,
            sound: true,
            engine: Engine::load(),
            engine_preview: None,
            rt: true,
            wet: true,
            hud: true,
            accel_time: 4.0,
            drag_slider: false,
            notice: "C  Camera     G  Wheel setup     T  Time trial     M  Travel".into(),
            until: now + Duration::from_secs(7),
            search: String::new(),
            err: "",
            job: None,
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
        if engine.save().is_none() {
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
        self.rig.drag = None;
        if self.menu == Menu::Wheel && m != Menu::Wheel {
            if self.rig.tune.save().is_none() {
                self.toast("Settings active for this drive only");
            } else {
                self.toast("Wheel settings saved    /    Release gas");
            }
        }
        self.menu = m;
        self.acc = 0.;
        if m == Menu::Wheel {
            self.rig.tab(0);
            self.setup = Setup::default();
        }
        if m == Menu::Travel {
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
            K::Escape | K::G | K::F2 | K::S => self.set(Menu::Drive),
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
        if self.menu != Menu::Travel && k == K::I {
            self.rig.set_feedback(false);
            let saved = self.rig.tune.save().is_some();
            self.toast(if saved {
                "Wheel feedback off"
            } else {
                "Wheel feedback off for this drive"
            });
            return true;
        }
        if self.menu == Menu::Wheel {
            self.wheel_key(k);
            return true;
        }
        if k == K::Escape {
            self.set(if self.menu == Menu::Drive {
                Menu::Pause
            } else {
                Menu::Drive
            });
            return true;
        }
        if self.menu == Menu::Travel {
            match k {
                K::Backspace => {
                    self.search.pop();
                }
                K::Return | K::KpEnter if self.job.is_none() && !self.search.trim().is_empty() => {
                    self.err = "";
                    self.job = Some(maps::load(self.search.trim().to_string(), None));
                }
                K::Tab if self.job.is_none() => {
                    self.job = Some(maps::load(String::new(), None));
                }
                _ => {}
            }
            return true;
        }
        match k {
            K::Q => return false,
            K::F1 => self.set(if self.menu == Menu::Drive {
                Menu::Pause
            } else {
                Menu::Drive
            }),
            K::G | K::F2 => self.set(Menu::Wheel),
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
                self.set(Menu::Drive);
            }
            K::L => {
                self.rt = !self.rt;
                self.toast(if self.rt {
                    "Ray tracing on"
                } else {
                    "Ray tracing off"
                });
            }
            K::P => {
                self.wet = !self.wet;
                self.toast(if self.wet {
                    "Wet pavement"
                } else {
                    "Dry pavement"
                });
            }
            K::H => self.hud = !self.hud,
            K::N => {
                self.dusk = !self.dusk;
                self.set(Menu::Drive);
            }
            K::R => {
                self.sim.reset(&self.w, self.sim.car.pos);
                self.rig.paddle_gate = Gate::Neutral;
                self.set(Menu::Drive);
                self.toast("Back on the road");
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
                        "Reverse   /   Press gas to back up"
                    } else {
                        "Drive"
                    });
                } else {
                    self.toast("Brake to a stop before shifting");
                }
            }
            K::Left | K::A if self.menu == Menu::Pause => self.nudge_accel(-0.02),
            K::Right | K::D if self.menu == Menu::Pause => self.nudge_accel(0.02),
            K::Return => self.set(Menu::Drive),
            _ => {}
        }
        true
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
                        self.sim = Sim::new(&w);
                        self.rig.paddle_gate = Gate::Neutral;
                        self.set(Menu::Drive);
                        self.toast(&format!("Welcome to {}", w.name));
                    }
                    self.w = w;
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

fn main() -> Result<(), String> {
    let args = std::env::args().collect::<Vec<_>>();
    let smoke = args.iter().any(|s| s == "--smoke");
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
    let mut w = if let Some(q) = city {
        maps::city(q, None)?
    } else {
        world::coast()
    };
    renderer.upload(render::Scene::prepare(&mut w));
    let mut game = Game::new(w);
    game.rt = !args.iter().any(|s| s == "--no-rt");
    game.wet = !args.iter().any(|s| s == "--dry");
    game.hud = !args.iter().any(|s| s == "--no-hud");
    if !smoke && args.iter().any(|s| s == "--wheel") {
        game.set(Menu::Wheel);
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
    video.text_input().stop();
    'drive: loop {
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
                } if game.menu == Menu::Wheel => {
                    let (x, y) = game.pointer_logical(x, y, window.size(), window.drawable_size());
                    game.wheel_click(
                        x - (ui.w - rig::SIZE.0) * 0.5,
                        y - (ui.h - rig::SIZE.1) * 0.5,
                    );
                }
                Event::MouseMotion { x, y, .. } if game.menu == Menu::Wheel => {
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
                } if game.menu == Menu::Pause => {
                    let (lx, ly) =
                        game.pointer_logical(x, y, window.size(), window.drawable_size());
                    if let Some(engine) = ui::engine_at(ui.w, ui.h, lx, ly) {
                        game.select_engine(engine);
                    } else {
                        game.drag_slider = game.slider_pointer(lx, ly, false, ui.w, ui.h);
                    }
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    game.drag_slider = false;
                    game.rig.drag = None;
                }
                Event::MouseMotion { x, y, .. } if game.drag_slider && game.menu == Menu::Pause => {
                    let (lx, ly) =
                        game.pointer_logical(x, y, window.size(), window.drawable_size());
                    game.slider_pointer(lx, ly, true, ui.w, ui.h);
                }
                Event::TextInput { text, .. } if game.menu == Menu::Travel => {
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
        if (game.menu == Menu::Travel) != typing {
            typing = !typing;
            if typing {
                video.text_input().start()
            } else {
                video.text_input().stop()
            }
        }
        game.loader(&mut renderer);
        game.wheel.poll();
        let mut input = game
            .wheel
            .live
            .map(|r| game.rig.tune.wheel_input(&game.wheel.profile, r))
            .unwrap_or_default();
        if !game.wheel.armed {
            input.gas = 0.;
        }
        if game.menu == Menu::Wheel && focused && !smoke {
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
        input.hand |= keys.is_scancode_pressed(S::Space);
        if smoke {
            // Frames 50..=88 hold gas and brake together for a burnout demo.
            input = Input {
                gas: if total < 90 { 1. } else { 0. },
                brake: if (50..=88).contains(&total) { 1. } else { 0. },
                ..Default::default()
            };
            game.mode = match total {
                36..=50 | 54..=74 => 3,
                90..=119 => 1,
                120..=139 => 2,
                _ => 0,
            };
            if total == 140 {
                game.night = 1.;
                game.dusk = true;
            }
            if total == 161 {
                game.menu = Menu::Pause;
            }
            if total == 165 {
                game.key(K::G);
                let saved = game.rig.tune.clone();
                game.wheel_click(653., 193.);
                assert_eq!(game.rig.tune.values[0], 180.);
                game.key(K::Right);
                assert_eq!(game.rig.tune.values[0], 210.);
                game.rig.tune = saved;
                game.rig.drag = None;
            }
            if total == 169 {
                game.wheel_click(640., 124.);
                assert_eq!(game.rig.tab, 1);
            }
            if total == 171 {
                game.wheel_click(800., 127.);
                assert_eq!(game.rig.tab, 2);
            }
            if total == 173 {
                game.wheel_key(K::C);
            }
            if total == 175 {
                game.wheel_key(K::Escape);
                game.wheel_click(950., 124.);
                assert_eq!(game.rig.tab, 3);
                game.wheel_click(824., 190.);
                assert_eq!(game.rig.tune.transmission, Transmission::Paddles);
                game.wheel_click(710., 242.);
                assert!(game.rig.tune.five_speed);
            }
            if total == 176 {
                game.wheel_click(470., 616.);
                assert!(game.rig.calibrating && game.setup.clutch_only);
            }
        }
        let active = game.menu == Menu::Drive && (focused || smoke);
        if focused && !smoke && game.menu != Menu::Travel {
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
            game.night += ((game.dusk as u8 as f32) - game.night) * (1. - (-4. * dt).exp());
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
                a.inside = game.mode == 1;
            }
        }
        let size = window.drawable_size();
        if size.1 == 0 || size.0 == 0 {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let c = game.sim.render_car(game.acc / DT);
        let frame = car::camera(
            &game.w,
            &game.sim,
            c,
            game.mode,
            car::COLORS[game.color],
            input.brake > 0.05 || input.hand,
            game.night,
            size,
        );
        frame.render(&game.w, &game.sim, &mut mesh, &mut fx);
        ui.begin(size);
        if game.hud && game.menu != Menu::Wheel {
            ui.hud(
                &game.w,
                &game.sim,
                input,
                &game.wheel,
                game.mode,
                fps,
                game.rt,
                game.rig.feedback_badge(),
            );
        }
        if game.w.city {
            ui.credits();
        }
        match game.menu {
            Menu::Pause => ui.pause(
                game.traffic,
                game.sound,
                game.w.city,
                game.rt,
                game.wet,
                game.accel_time,
                game.engine,
            ),
            Menu::Travel => ui.travel(&game.search, game.job.is_some(), game.err),
            Menu::Wheel => ui.settings(&game.setup, &game.wheel, &game.rig),
            Menu::Drive if now < game.until && !smoke && game.hud => ui.toast(&game.notice),
            _ => {}
        }
        renderer.draw(&frame, &mesh, &fx, &ui, game.rt, game.wet);
        if smoke
            && [
                12, 46, 62, 74, 84, 107, 130, 159, 163, 168, 170, 172, 174, 175, 176,
            ]
            .contains(&total)
        {
            renderer.capture(
                &frame.view,
                &format!(
                    "work/{}-{total}.png",
                    if city.is_some() { "city" } else { "drive" }
                ),
            );
            if total == 84 && game.rt && !game.w.city {
                // Use identical geometry, camera, clock and overlay for an A/B capture.
                renderer.draw(&frame, &mesh, &fx, &ui, false, game.wet);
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
        count += 1;
        total += 1;
        if since.elapsed().as_secs_f32() > 0.5 {
            fps = count as f32 / since.elapsed().as_secs_f32();
            count = 0;
            since = Instant::now();
        }
        if smoke && total >= 177 {
            eprintln!("render test complete {:?}, fps {:.1}", size, fps);
            break;
        }
        if !active && !smoke {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    Ok(())
}
