use std::{fs, path::PathBuf};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Vehicle {
    #[default]
    Coupe,
    Sedan,
    Hatchback,
    Wagon,
    Suv,
    Minivan,
    Pickup,
    Roadster,
    Custom(usize),
}
impl Vehicle {
    pub const ALL: [Self; 8] = [
        Self::Coupe,
        Self::Sedan,
        Self::Hatchback,
        Self::Wagon,
        Self::Suv,
        Self::Minivan,
        Self::Pickup,
        Self::Roadster,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Coupe => "Coupe",
            Self::Sedan => "Sedan",
            Self::Hatchback => "Hatchback",
            Self::Wagon => "Wagon",
            Self::Suv => "SUV",
            Self::Minivan => "Minivan",
            Self::Pickup => "Pickup truck",
            Self::Roadster => "Roadster",
            Self::Custom(i) => crate::custom_car::cars()
                .get(i)
                .map_or("Missing custom car", |car| car.name.as_str()),
        }
    }
    pub fn next(self, step: isize) -> Self {
        let count = Self::ALL.len() + crate::custom_car::cars().len();
        let current = match self {
            Self::Custom(i) => Self::ALL.len() + i,
            _ => Self::ALL.iter().position(|v| *v == self).unwrap_or(0),
        };
        let next = (current as isize + step).rem_euclid(count as isize) as usize;
        if next < Self::ALL.len() {
            Self::ALL[next]
        } else {
            Self::Custom(next - Self::ALL.len())
        }
    }
    pub fn steering(self) -> f32 {
        if let Self::Custom(i) = self {
            return crate::custom_car::cars()
                .get(i)
                .map_or(1., |car| car.base.steering());
        }
        match self {
            Self::Coupe | Self::Roadster => 1.,
            Self::Sedan | Self::Hatchback => 0.94,
            Self::Wagon => 0.89,
            Self::Suv => 0.82,
            Self::Minivan | Self::Pickup => 0.77,
            Self::Custom(_) => unreachable!(),
        }
    }
    pub fn eye_height(self) -> f32 {
        if let Self::Custom(i) = self {
            return crate::custom_car::cars()
                .get(i)
                .map_or(1.27, |car| car.eye_height);
        }
        match self {
            Self::Suv | Self::Pickup => 1.52,
            Self::Minivan => 1.48,
            Self::Wagon | Self::Sedan => 1.32,
            _ => 1.27,
        }
    }
    pub fn base(self) -> Self {
        match self {
            Self::Custom(i) => crate::custom_car::cars()
                .get(i)
                .map_or(Self::Coupe, |car| car.base),
            _ => self,
        }
    }
}

pub const MAX_GRIP: f32 = 10_000.;
/// Exact zero, linear control to 1x at the midpoint, then logarithmic to 10000x.
pub fn grip_at(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t <= 0.5 {
        t * 2.
    } else {
        MAX_GRIP.powf((t - 0.5) * 2.)
    }
}
pub fn grip_position(grip: f32) -> f32 {
    if !grip.is_finite() || grip <= 0. {
        0.
    } else if grip <= 1. {
        grip * 0.5
    } else {
        (0.5 + grip.min(MAX_GRIP).log10() / 8.).clamp(0., 1.)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Garage {
    pub vehicle: Vehicle,
    pub grip: f32,
    pub color: usize,
    pub top_speed_kmh: f32,
}
impl Default for Garage {
    fn default() -> Self {
        Self {
            vehicle: Vehicle::Coupe,
            grip: 1.,
            color: 0,
            top_speed_kmh: 1000.,
        }
    }
}
impl Garage {
    fn path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("HOME")?)
                .join("Library/Application Support/Roadbound Ultra/garage.json"),
        )
    }
    pub fn load() -> Self {
        let Some(doc) = Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        else {
            return Self::default();
        };
        Self {
            vehicle: doc["vehicle"]
                .as_str()
                .and_then(|name| {
                    Vehicle::ALL
                        .into_iter()
                        .find(|v| v.label() == name)
                        .or_else(|| {
                            name.strip_prefix("custom:").and_then(|id| {
                                crate::custom_car::cars()
                                    .iter()
                                    .position(|c| c.id == id)
                                    .map(Vehicle::Custom)
                            })
                        })
                })
                .unwrap_or_default(),
            grip: doc["grip"]
                .as_f64()
                .filter(|v| v.is_finite())
                .map_or(1., |v| v.clamp(0., MAX_GRIP as f64) as f32),
            color: doc["color"].as_u64().unwrap_or(0).min(5) as usize,
            top_speed_kmh: doc["top_speed_kmh"]
                .as_f64()
                .filter(|v| v.is_finite())
                .map_or(1000., |v| v.clamp(60., 1000.) as f32),
        }
    }
    pub fn save(self) -> Option<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent()?).ok()?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let json = serde_json::json!({
            "vehicle": match self.vehicle {
                Vehicle::Custom(i) => format!("custom:{}", crate::custom_car::cars().get(i)?.id),
                _ => self.vehicle.label().to_owned(),
            },
            "grip": self.grip.clamp(0., MAX_GRIP),
            "color": self.color,
            "top_speed_kmh": self.top_speed_kmh.clamp(60., 1000.)
        });
        fs::write(&tmp, json.to_string()).ok()?;
        fs::rename(tmp, path).ok()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grip_endpoints_and_inversion() {
        assert_eq!(grip_at(0.), 0.);
        assert_eq!(grip_at(0.5), 1.);
        assert!((grip_at(1.) - MAX_GRIP).abs() < 0.001);
        for value in [0., 0.05, 0.5, 1., 2., 10., 100., 1000., 10_000.] {
            assert!((grip_at(grip_position(value)) - value).abs() < value.max(1.) * 0.0001);
        }
        assert!(Vehicle::ALL.iter().all(|v| v.next(1).next(-1) == *v));
        assert_eq!(Garage::default().top_speed_kmh, 1000.);
    }
}
