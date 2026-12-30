//! Two-bank combustion, intake and road effects driven by the live car state.
use sdl2::audio::*;
use std::{f32::consts::TAU, fs, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Engine {
    Inline4,
    Flat6,
    #[default]
    V8,
    V10,
    V12,
}

impl Engine {
    pub const ALL: [Self; 5] = [Self::Inline4, Self::Flat6, Self::V8, Self::V10, Self::V12];

    pub fn label(self) -> &'static str {
        match self {
            Self::Inline4 => "Inline-4",
            Self::Flat6 => "Flat-6",
            Self::V8 => "V8",
            Self::V10 => "V10",
            Self::V12 => "V12",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Inline4 => "Tight pulses and a bright intake rasp",
            Self::Flat6 => "An even, throaty note that opens up with revs",
            Self::V8 => "Deep crossplane burble and a strong exhaust bark",
            Self::V10 => "Uneven firing intervals and a sharp high-rev howl",
            Self::V12 => "Smooth exhaust pulses with a layered high-rev shimmer",
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
    fn path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("HOME")?)
                .join("Library/Application Support/Roadbound Ultra/engine.txt"),
        )
    }
    pub fn load() -> Self {
        let Some(text) = Self::path().and_then(|p| fs::read_to_string(p).ok()) else {
            return Self::default();
        };
        Self::ALL
            .into_iter()
            .find(|e| e.label() == text.trim())
            .unwrap_or_default()
    }
    pub fn save(self) -> Option<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent()?).ok()?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, self.label()).ok()?;
        fs::rename(tmp, path).ok()
    }

    fn tone(self) -> Tone {
        // Pulse positions in a 720-degree cycle. Separate exhaust paths are
        // especially noticeable on a crossplane V8 and an odd-fire V10.
        let (banks, decay, bass, intake) = match self {
            Self::Inline4 => ([&[0., 0.5][..], &[0.25, 0.75][..]], 0.031, 0.62, 0.46),
            Self::Flat6 => (
                [&[0., 0.333, 0.667][..], &[0.167, 0.5, 0.833][..]],
                0.048,
                0.90,
                0.33,
            ),
            Self::V8 => (
                [
                    &[0., 0.25, 0.625, 0.875][..],
                    &[0.125, 0.375, 0.5, 0.75][..],
                ],
                0.068,
                1.20,
                0.21,
            ),
            Self::V10 => (
                [
                    &[0., 0.2, 0.4, 0.6, 0.8][..],
                    &[0.125, 0.325, 0.525, 0.725, 0.925][..],
                ],
                0.027,
                0.73,
                0.51,
            ),
            Self::V12 => (
                [
                    &[0., 0.167, 0.333, 0.5, 0.667, 0.833][..],
                    &[0.083, 0.25, 0.417, 0.583, 0.75, 0.917][..],
                ],
                0.055,
                0.82,
                0.36,
            ),
        };
        Tone {
            banks,
            decay,
            bass,
            intake,
        }
    }
}

struct Tone {
    banks: [&'static [f32]; 2],
    decay: f32,
    bass: f32,
    intake: f32,
}

const TABLE_LEN: usize = 512;
const PROFILE_COUNT: usize = Engine::ALL.len();

struct Voice {
    exhaust: [[f32; 2]; TABLE_LEN],
    bass: f32,
    intake: f32,
}

impl Voice {
    fn new(engine: Engine) -> Self {
        let tone = engine.tone();
        let mut exhaust = [[0.; 2]; TABLE_LEN];
        // Build a band-limited pressure waveform once, off the audio
        // callback. Even at redline the highest order stays below 3 kHz.
        for (bank, pulses) in tone.banks.iter().enumerate() {
            for order in 1..=40 {
                let h = order as f32;
                let mut re = 0.;
                let mut im = 0.;
                for (cylinder, &position) in pulses.iter().enumerate() {
                    let (sin, cos) = (TAU * h * position).sin_cos();
                    let pulse = 1. + 0.075 * (cylinder as f32 * 2.4 + bank as f32).sin();
                    re += cos * pulse;
                    im -= sin * pulse;
                }
                let pressure = (-tone.decay * h).exp() / (h + 1.5).sqrt();
                for (i, frame) in exhaust.iter_mut().enumerate() {
                    let angle = TAU * h * i as f32 / TABLE_LEN as f32 - (h * 0.22).atan();
                    let (sin, cos) = angle.sin_cos();
                    frame[bank] += pressure * (re * cos - im * sin);
                }
            }
        }
        let rms = (exhaust.iter().map(|[l, r]| l * l + r * r).sum::<f32>()
            / (2 * TABLE_LEN) as f32)
            .sqrt();
        for frame in &mut exhaust {
            for sample in frame {
                *sample = (*sample * 0.40 / rms).tanh();
            }
        }
        Self {
            exhaust,
            bass: tone.bass,
            intake: tone.intake,
        }
    }

    fn sample(&self, phase: f32) -> [f32; 2] {
        let p = phase * TABLE_LEN as f32;
        let i = p as usize;
        let a = self.exhaust[i % TABLE_LEN];
        let b = self.exhaust[(i + 1) % TABLE_LEN];
        let t = p.fract();
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }
}

pub struct Motor {
    rate: f32,
    channels: usize,
    voices: [Voice; PROFILE_COUNT],
    mix: [f32; PROFILE_COUNT],
    phase: f32,
    rev: f32,
    load: f32,
    volume: f32,
    seed: u32,
    road: f32,
    wind: f32,
    hiss: f32,
    low: [f32; 2],
    cabin: [f32; 2],
    pub engine: Engine,
    pub rpm: f32,
    pub gas: f32,
    pub speed: f32,
    pub on: bool,
    pub wet: bool,
    pub skid: f32,
    pub inside: bool,
}

impl Motor {
    fn new(rate: f32, channels: usize) -> Self {
        let mut mix = [0.; PROFILE_COUNT];
        mix[Engine::default() as usize] = 1.;
        Self {
            rate,
            channels,
            voices: Engine::ALL.map(Voice::new),
            mix,
            phase: 0.,
            rev: 950.,
            load: 0.,
            volume: 0.,
            seed: 3021,
            road: 0.,
            wind: 0.,
            hiss: 0.,
            low: [0.; 2],
            cabin: [0.; 2],
            engine: Engine::default(),
            rpm: 950.,
            gas: 0.,
            speed: 0.,
            on: false,
            wet: true,
            skid: 0.,
            inside: false,
        }
    }
}

impl AudioCallback for Motor {
    type Channel = f32;
    fn callback(&mut self, buf: &mut [f32]) {
        let scaled = 48000. / self.rate;
        let rpm = self.rpm.clamp(700., 8000.);
        let gas = self.gas.clamp(0., 1.);
        let listen = if self.on { 1. } else { 0. };
        let speed = self.speed.min(85.) / 85.;
        let wet = if self.wet { 1. } else { 0. };
        let cabin_mix = if self.inside { 0.8 } else { 0. };
        let target = self.engine as usize;

        for frame in buf.chunks_exact_mut(self.channels) {
            self.rev += (rpm - self.rev) * (0.00065 * scaled);
            self.load += (gas - self.load) * (0.00115 * scaled);
            self.volume += (listen - self.volume) * (0.0018 * scaled);
            self.phase = (self.phase + self.rev / (120. * self.rate)).fract();
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = self.seed as i32 as f32 / 2147483648.;
            self.road += (white - self.road) * (0.14 * scaled);
            self.wind += (white - self.wind) * (0.018 * scaled);
            self.hiss += (white - self.hiss) * (0.44 * scaled);

            let mut bank = [0.; 2];
            let mut bass = 0.;
            let mut intake = 0.;
            for (i, voice) in self.voices.iter().enumerate() {
                let level = if target == i { 1. } else { 0. };
                self.mix[i] += (level - self.mix[i]) * (0.00085 * scaled);
                let weight = self.mix[i];
                if weight > 0.001 {
                    let [l, r] = voice.sample(self.phase);
                    bank[0] += l * weight;
                    bank[1] += r * weight;
                    bass += voice.bass * weight;
                    intake += voice.intake * weight;
                }
            }

            let center = (bank[0] + bank[1]) * 0.5;
            let rev = self.rev / 8000.;
            let intake_air = (self.hiss - self.road) * intake * self.load * (0.10 + 0.29 * rev);
            let tires = speed * (0.15 * self.road + 0.15 * wet * (self.hiss - self.road))
                + speed * speed * (0.70 * self.wind)
                + 0.34 * self.skid * speed.sqrt() * (self.hiss - self.wind);
            let level = 0.20 + 0.30 * self.load + 0.13 * rev;
            let sample: [f32; 2] = std::array::from_fn(|channel| {
                let pipe = 0.72 * center + 0.28 * bank[channel];
                self.low[channel] += (pipe - self.low[channel]) * (0.024 * scaled);
                let exhaust = self.low[channel] * (bass + 0.18 * self.load)
                    + (pipe - self.low[channel]) * (0.49 + 0.61 * self.load);
                let exterior = level * exhaust + intake_air + tires;
                self.cabin[channel] += (exterior - self.cabin[channel]) * (0.069 * scaled);
                let sample =
                    (exterior + (self.cabin[channel] - exterior) * cabin_mix) * self.volume;
                0.94 * sample / (1. + sample.abs())
            });
            if self.channels == 1 {
                frame[0] = 0.5 * (sample[0] + sample[1]);
            } else {
                for (i, out) in frame.iter_mut().enumerate() {
                    *out = sample[i % 2];
                }
            }
        }
    }
}

pub fn open(sdl: &sdl2::Sdl) -> Option<AudioDevice<Motor>> {
    let dev = sdl
        .audio()
        .ok()?
        .open_playback(
            None,
            &AudioSpecDesired {
                freq: Some(48000),
                channels: Some(2),
                samples: Some(512),
            },
            |spec| Motor::new(spec.freq as f32, spec.channels as usize),
        )
        .ok()?;
    dev.resume();
    Some(dev)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_produce_distinct_bounded_audio_and_mute() {
        let mut fingerprints = Vec::new();
        let mut motor = Motor::new(48000., 2);
        let mut samples = [0.; 4096];
        for engine in Engine::ALL {
            motor.engine = engine;
            motor.on = true;
            motor.rpm = 6250.;
            motor.gas = 0.85;
            for _ in 0..8 {
                motor.callback(&mut samples);
            }
            assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 1.));
            assert!(samples.iter().map(|s| s.abs()).sum::<f32>() > 100.);
            assert!(samples.chunks_exact(2).any(|s| (s[0] - s[1]).abs() > 0.01));
            let fingerprint: Vec<_> = samples.iter().take(50).copied().collect();
            assert!(!fingerprints.contains(&fingerprint));
            fingerprints.push(fingerprint);
        }
        motor.on = false;
        for _ in 0..8 {
            motor.callback(&mut samples);
        }
        assert!(samples.iter().all(|s| s.abs() < 0.0001));
    }
}
