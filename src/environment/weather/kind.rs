//! The kinds of weather: what the sky and the air are like in each, how long a spell of it lasts
//! and how wet it leaves the ground.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Fog,
    Snow,
}

impl WeatherKind {
    pub const ALL: [WeatherKind; 6] = [WeatherKind::Clear, WeatherKind::Cloudy, WeatherKind::Rain, WeatherKind::Storm, WeatherKind::Fog, WeatherKind::Snow];

    pub fn name(self) -> &'static str {
        match self {
            WeatherKind::Clear => "Clear",
            WeatherKind::Cloudy => "Cloudy",
            WeatherKind::Rain => "Rain",
            WeatherKind::Storm => "Thunderstorm",
            WeatherKind::Fog => "Fog",
            WeatherKind::Snow => "Snow",
        }
    }

    /// A kind from its name ("storm" or "thunderstorm" both work).
    pub fn parse(text: &str) -> Option<WeatherKind> {
        let text = text.trim().to_lowercase();
        WeatherKind::ALL.into_iter().find(|kind| kind.name().to_lowercase() == text || (text == "storm" && *kind == WeatherKind::Storm))
    }

    /// Rain, storms and snow (something falls from the sky).
    pub(super) fn falls(self) -> bool {
        matches!(self, WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow)
    }

    /// What the sky and the air are like in this weather.
    pub(super) fn look(self) -> WeatherLook {
        let calm = WeatherLook {
            cloud_cover: (0.0, 0.0),
            precipitation: 0.0,
            snow_share: 0.0,
            storminess: 0.0,
            fog: 0.0,
            cloud_darkness: 0.0,
            wind_speed: (0.0, 0.0),
            temperature_departure: (0.0, 0.0),
        };
        match self {
            WeatherKind::Clear => WeatherLook { cloud_cover: (0.0, 0.35), wind_speed: (1.0, 5.0), temperature_departure: (-1.5, 2.0), ..calm },
            WeatherKind::Cloudy => WeatherLook { cloud_cover: (0.62, 0.9), cloud_darkness: 0.3, wind_speed: (3.0, 8.0), temperature_departure: (-1.0, 1.0), ..calm },
            WeatherKind::Rain => WeatherLook {
                cloud_cover: (0.95, 1.0),
                precipitation: 0.7,
                fog: 0.1,
                cloud_darkness: 0.6,
                wind_speed: (4.0, 9.0),
                temperature_departure: (-1.5, 0.5),
                ..calm
            },
            WeatherKind::Storm => WeatherLook {
                cloud_cover: (1.0, 1.0),
                precipitation: 1.0,
                storminess: 1.0,
                fog: 0.12,
                cloud_darkness: 0.95,
                wind_speed: (8.0, 15.0),
                temperature_departure: (1.0, 3.0),
                ..calm
            },
            WeatherKind::Fog => WeatherLook { cloud_cover: (0.3, 0.6), fog: 1.0, cloud_darkness: 0.2, wind_speed: (0.0, 1.5), temperature_departure: (-1.0, 0.5), ..calm },
            WeatherKind::Snow => WeatherLook {
                cloud_cover: (0.95, 1.0),
                precipitation: 0.75,
                snow_share: 1.0,
                fog: 0.2,
                cloud_darkness: 0.45,
                wind_speed: (2.0, 7.0),
                temperature_departure: (-3.0, -1.0),
                ..calm
            },
        }
    }

    /// How long a spell of it lasts, game minutes.
    pub(super) fn duration(self) -> (f32, f32) {
        match self {
            WeatherKind::Clear => (150.0, 360.0),
            WeatherKind::Cloudy => (60.0, 200.0),
            WeatherKind::Rain => (45.0, 140.0),
            WeatherKind::Storm => (25.0, 60.0),
            WeatherKind::Fog => (60.0, 180.0),
            WeatherKind::Snow => (60.0, 200.0),
        }
    }

    /// How wet the ground is after a while of this weather.
    pub(super) fn settled_wetness(self) -> f32 {
        match self {
            WeatherKind::Rain | WeatherKind::Storm => 1.0,
            WeatherKind::Fog => 0.5,
            WeatherKind::Snow => 0.35,
            WeatherKind::Cloudy => 0.2,
            WeatherKind::Clear => 0.05,
        }
    }
}

/// What a kind of weather looks like: the targets its spell eases towards (ranges are picked
/// from once per spell).
#[derive(Clone, Copy)]
pub(super) struct WeatherLook {
    pub(super) cloud_cover: (f32, f32),
    /// how hard it rains or snows
    pub(super) precipitation: f32,
    /// the share of it that falls as snow
    pub(super) snow_share: f32,
    pub(super) storminess: f32,
    pub(super) fog: f32,
    /// how dark the clouds are
    pub(super) cloud_darkness: f32,
    /// m/s
    pub(super) wind_speed: (f32, f32),
    /// departure of the temperature from the season's, °C
    pub(super) temperature_departure: (f32, f32),
}
