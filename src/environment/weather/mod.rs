//! Weather: clear skies, clouds, rain, thunderstorms, fog and snow. Left alone it changes by
//! itself, with what each season brings (snow in winter, storms in summer, fog in autumn); a kind
//! of weather can also be held (Settings, K). It leaves things behind that outlast it: wet streets
//! that dry slowly, snow lying on the ground and the roofs until it melts, ice on the lakes.
//!
//! Spells of weather and what they leave behind run on game time; lightning, the drifting clouds
//! and the falling rain and snow on real time.
//!
//! - `kind`: the kinds of weather, what each looks like and how long it lasts
//! - `lightning`: strikes and flashes in a thunderstorm
//! - `sky`: what the weather does to the sky and the light, and the drifting clouds
//! - `precipitation`: the falling rain and snow

mod kind;
mod lightning;
mod precipitation;
mod sky;
#[cfg(test)]
mod tests;

pub use kind::WeatherKind;

use crate::environment::daynight::{self, HOURS_PER_DAY};
use crate::environment::season::{cyclic, Calendar};
use crate::geometry::smoothstep;
use macroquad::math::Vec2;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::ops::Range;

/// The targets of the spell under way.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct SpellTargets {
    cloud_cover: f32,
    precipitation: f32,
    snow_share: f32,
    storminess: f32,
    fog: f32,
    cloud_darkness: f32,
    wind: Vec2,
    temperature_departure: f32,
}

/// How likely each kind is to come next through the year (in the order of `WeatherKind::ALL`).
const KIND_ODDS_THROUGH_YEAR: [(f32, [f32; 6]); 4] = [
    (15.0, [2.0, 4.0, 1.2, 0.0, 1.5, 3.0]),
    (105.0, [4.0, 3.0, 2.5, 0.3, 0.8, 0.4]),
    (196.0, [5.0, 2.5, 1.8, 1.4, 0.2, 0.0]),
    (288.0, [2.5, 3.5, 3.0, 0.3, 2.0, 0.3]),
];
/// The odds of the weather staying as it is are cut to this share (it tends to change).
const SAME_AGAIN_ODDS: f32 = 0.35;
/// Fog forms at night and in the morning, between these hours, with odds multiplied by...
const FOG_HOURS: Range<f32> = 1.0..10.0;
const FOG_HOURS_ODDS: f32 = 2.2;
/// ...and by this at other times.
const FOG_OTHER_HOURS_ODDS: f32 = 0.5;
/// No snow on days with a mean temperature above this, °C...
const NO_SNOW_ABOVE: f32 = 2.5;
/// ...and no rain (or storms) below this: it falls as snow.
const ONLY_SNOW_BELOW: f32 = -0.5;
/// The hour at which the first weather is picked for the season.
const NOON: f32 = 12.0;

/// Real seconds of quick blending after the player changes the weather...
const QUICK_BLEND_SECONDS: f32 = 4.0;
/// ...during which it eases with this time constant, real seconds.
const QUICK_BLEND_TIME_CONSTANT: f32 = 0.8;
// Time constants (game minutes) with which the parts of the weather ease to a new spell's look:
// the clouds gather first, then it starts to rain.
const CLOUD_EASE_MINUTES: f32 = 14.0;
const FOG_EASE_MINUTES: f32 = 16.0;
const STORM_EASE_MINUTES: f32 = 6.0;
const SNOW_SHARE_EASE_MINUTES: f32 = 5.0;
const PRECIPITATION_EASE_MINUTES: f32 = 6.0;
const TEMPERATURE_EASE_MINUTES: f32 = 60.0;
const WIND_EASE_MINUTES: f32 = 20.0;
/// Rain and snow start to fall when the cloud cover passes the first value and fall in full above
/// the second.
const PRECIPITATION_CLOUD_COVER: (f32, f32) = (0.6, 0.9);

// What the weather leaves behind (per game minute unless noted).
/// Snow piles up to a full cover in this many minutes of full snowfall.
const SNOW_PILE_UP_MINUTES: f32 = 40.0;
/// Snow melts above this temperature, °C...
const SNOW_MELTS_ABOVE: f32 = 0.3;
/// ...by this much per degree above zero, by this much in full rain and in full sunshine.
const MELT_PER_DEGREE: f32 = 0.0025;
const MELT_BY_RAIN: f32 = 0.03;
const MELT_BY_SUNSHINE: f32 = 0.006;
/// Melting snow wets the ground this many times its melt.
const MELTWATER_WETNESS: f32 = 2.0;
/// Full rain wets everything in this many minutes...
const WET_THROUGH_MINUTES: f32 = 5.0;
/// ...and it dries by this much, more in the sunshine and per degree of warmth...
const DRYING: f32 = 0.003;
const DRYING_BY_SUNSHINE: f32 = 0.01;
const DRYING_PER_DEGREE: f32 = 0.0003;
/// ...unless it rains: a quarter of full rain stops the drying.
const RAIN_STOPS_DRYING: f32 = 4.0;
/// The sunshine is full once the sun is this high (sine of its elevation).
const FULL_SUNSHINE_HEIGHT: f32 = 0.5;
/// The lakes freeze below this temperature, °C, by this much per degree below it...
const LAKES_FREEZE_BELOW: f32 = -1.0;
const FREEZE_PER_DEGREE: f32 = 0.0012;
/// ...and thaw above this one, by this much per degree and in full rain.
const LAKES_THAW_ABOVE: f32 = 0.5;
const THAW_PER_DEGREE: f32 = 0.004;
const THAW_BY_RAIN: f32 = 0.02;
/// How much snow lies at most after a cold spell (more while it snows), and the mean temperatures
/// between which it goes from none to that, °C.
const SETTLED_SNOW: f32 = 0.85;
const SETTLED_SNOW_WHILE_SNOWING: f32 = 0.75;
const SETTLED_SNOW_TEMPERATURES: (f32, f32) = (1.5, -1.5);
/// The mean temperatures between which the lakes go from open to frozen, °C.
const SETTLED_ICE_TEMPERATURES: (f32, f32) = (0.0, -3.5);

/// Winds blow mostly towards this angle (radians from east, negative towards the north: towards
/// the east-north-east, so from the west-south-west, off the sea), give or take this much.
const PREVAILING_WIND_ANGLE: f32 = -0.35;
const WIND_ANGLE_SPREAD: f32 = 0.9;

/// The day's temperature swings by this much either side of its mean, °C, more in the warmth of
/// summer, less under cloud.
const DAILY_SWING: f32 = 2.5;
const SUMMER_DAILY_SWING: f32 = 3.0;
const CLOUDY_SWING_LOSS: f32 = 0.65;
/// The hour (0..24) at which the daily swing peaks.
const WARMEST_HOUR: f32 = 15.0;
/// While it snows the air stays at or below this, °C...
const SNOWING_TEMPERATURE: f32 = -1.0;
/// ...once the snowfall is this heavy.
const FULL_SNOWFALL: f32 = 0.2;

/// A small random number generator (xorshift64*).
#[derive(Clone, Serialize, Deserialize)]
struct Random(u64);

impl Random {
    /// A random number 0..1.
    fn next_fraction(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        // the top 24 bits as a fraction
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn in_range(&mut self, (low, high): (f32, f32)) -> f32 {
        low + (high - low) * self.next_fraction()
    }
}

/// (A saved game keeps all of it.)
#[derive(Clone, Serialize, Deserialize)]
pub struct Weather {
    /// the weather of the spell under way (its look is eased in)
    pub kind: WeatherKind,
    /// held by the player; `None`: it changes by itself
    held: Option<WeatherKind>,
    /// game minutes until the next spell (unless held)
    minutes_left: f32,
    targets: SpellTargets,
    random: Random,
    /// eased state, 0..1: cloud cover, how hard it rains or snows and the share of it that is
    /// snow, storminess, fog, how dark the clouds are
    pub cloud_cover: f32,
    pub precipitation: f32,
    pub snow_share: f32,
    storminess: f32,
    pub fog: f32,
    cloud_darkness: f32,
    /// m/s, x east and y south
    pub wind: Vec2,
    /// departure of the temperature from the day's mean, °C
    temperature_departure: f32,
    /// air temperature, °C
    pub temperature: f32,
    /// what it leaves behind, 0..1: how wet the ground is, how much snow lies, how much of the
    /// lakes is frozen
    pub wetness: f32,
    pub snow_cover: f32,
    pub lake_ice: f32,
    /// real seconds of quick blending left after the player changed the weather
    quick_blend_left: f32,
    /// lightning: real seconds to the next strike and since the last one, the bolt's direction
    /// (azimuth) and shape
    next_strike: f32,
    since_strike: f32,
    bolt_azimuth: f32,
    bolt_seed: f32,
    /// how far the cloud layer has drifted (x, z), m
    cloud_drift: [f64; 2],
    /// how far the rain and the snow have fallen (x, y, z), m, wrapped to their boxes
    particle_fall: [[f64; 3]; 2],
}

impl Weather {
    /// The weather at the start: held, or picked for the season, with the ground as it would be
    /// after a while of it. `seed` makes the spells random (or, fixed, repeatable).
    pub fn new(held: Option<WeatherKind>, calendar: &Calendar, hour: f32, seed: u64) -> Weather {
        let mut weather = Weather {
            kind: WeatherKind::Clear,
            held,
            minutes_left: 0.0,
            targets: SpellTargets::default(),
            // (xorshift needs a non-zero state)
            random: Random(seed | 1),
            cloud_cover: 0.0,
            precipitation: 0.0,
            snow_share: 0.0,
            storminess: 0.0,
            fog: 0.0,
            cloud_darkness: 0.0,
            wind: Vec2::ZERO,
            temperature_departure: 0.0,
            temperature: 0.0,
            wetness: 0.0,
            snow_cover: 0.0,
            lake_ice: 0.0,
            quick_blend_left: 0.0,
            next_strike: lightning::FIRST_STRIKE,
            since_strike: lightning::LONG_AGO,
            bolt_azimuth: 0.0,
            bolt_seed: 0.0,
            cloud_drift: [0.0; 2],
            particle_fall: [[0.0; 3]; 2],
        };
        let first = held.unwrap_or_else(|| weather.first_kind(calendar));
        weather.begin(first);
        weather.settle(calendar, hour);
        weather
    }

    /// Holds a kind of weather (it rolls in within a few seconds), or lets it change by itself
    /// again (`None`).
    pub fn hold(&mut self, held: Option<WeatherKind>) {
        self.held = held;
        match held {
            Some(kind) => {
                self.begin(kind);
                self.quick_blend_left = QUICK_BLEND_SECONDS;
            }
            None => self.minutes_left = self.random.in_range(self.kind.duration()),
        }
    }

    /// Jumps to the spell's look at once, and the ground to what it would be after a while of
    /// this weather in this season (at the start).
    fn settle(&mut self, calendar: &Calendar, hour: f32) {
        let targets = self.targets;
        self.cloud_cover = targets.cloud_cover;
        self.precipitation = targets.precipitation;
        self.snow_share = targets.snow_share;
        self.storminess = targets.storminess;
        self.fog = targets.fog;
        self.cloud_darkness = targets.cloud_darkness;
        self.wind = targets.wind;
        self.temperature_departure = targets.temperature_departure;
        self.settle_ground(calendar, hour);
    }

    /// The ground (wet streets, lying snow, lake ice) as it would be after a while of this
    /// weather in this season (when the season is changed).
    pub fn settle_ground(&mut self, calendar: &Calendar, hour: f32) {
        self.temperature = self.air_temperature(calendar, hour);
        let mean_temperature = calendar.mean_temperature() + self.temperature_departure;
        self.wetness = self.kind.settled_wetness();
        // snow lies through a cold spell, and the lakes freeze in a hard one
        let (no_snow, full_snow) = SETTLED_SNOW_TEMPERATURES;
        let lying = SETTLED_SNOW * smoothstep(no_snow, full_snow, mean_temperature);
        self.snow_cover = if self.kind == WeatherKind::Snow { lying.max(SETTLED_SNOW_WHILE_SNOWING) } else { lying };
        let (open, frozen) = SETTLED_ICE_TEMPERATURES;
        self.lake_ice = smoothstep(open, frozen, mean_temperature);
    }

    /// Advances the weather by `game_minutes` of game time and `real_seconds` of real time.
    pub fn update(&mut self, game_minutes: f32, real_seconds: f32, calendar: &Calendar, hour: f32) {
        if self.held.is_none() {
            self.minutes_left -= game_minutes;
            if self.minutes_left <= 0.0 {
                let next = self.pick_next(calendar, hour);
                self.begin(next);
            }
        }
        self.ease(game_minutes, real_seconds);
        self.temperature = self.air_temperature(calendar, hour);
        let sun_height = daynight::sun_direction(hour, calendar.declination()).y;
        self.leave_behind(game_minutes, sun_height);
        self.update_lightning(real_seconds);
        // the clouds drift with the wind, and the rain and snow fall, carried by it
        self.drift_clouds(real_seconds);
        self.fall_precipitation(real_seconds);
    }

    /// The state eases towards the spell's look: the clouds gather first, then it starts to rain.
    /// After the player changed the weather it blends in within seconds.
    fn ease(&mut self, game_minutes: f32, real_seconds: f32) {
        let quick = if self.quick_blend_left > 0.0 { real_seconds / QUICK_BLEND_TIME_CONSTANT } else { 0.0 };
        self.quick_blend_left = (self.quick_blend_left - real_seconds).max(0.0);
        let rate = |time_constant: f32| 1.0 - (-(game_minutes / time_constant + quick)).exp();
        let targets = self.targets;
        let ease = |value: &mut f32, target: f32, time_constant: f32| *value += (target - *value) * rate(time_constant);
        ease(&mut self.cloud_cover, targets.cloud_cover, CLOUD_EASE_MINUTES);
        ease(&mut self.cloud_darkness, targets.cloud_darkness, CLOUD_EASE_MINUTES);
        ease(&mut self.fog, targets.fog, FOG_EASE_MINUTES);
        ease(&mut self.storminess, targets.storminess, STORM_EASE_MINUTES);
        ease(&mut self.snow_share, targets.snow_share, SNOW_SHARE_EASE_MINUTES);
        let (precipitation_start, precipitation_full) = PRECIPITATION_CLOUD_COVER;
        let precipitation_target = targets.precipitation * smoothstep(precipitation_start, precipitation_full, self.cloud_cover);
        ease(&mut self.precipitation, precipitation_target, PRECIPITATION_EASE_MINUTES);
        ease(&mut self.temperature_departure, targets.temperature_departure, TEMPERATURE_EASE_MINUTES);
        self.wind += (targets.wind - self.wind) * rate(WIND_EASE_MINUTES);
    }

    /// Wet streets, lying snow and lake ice, which outlast the weather that brought them.
    fn leave_behind(&mut self, game_minutes: f32, sun_height: f32) {
        let rain = self.precipitation * (1.0 - self.snow_share);
        let snowing = self.precipitation * self.snow_share;
        let temperature = self.temperature;
        let sunshine = (1.0 - self.cloud_cover) * smoothstep(0.0, FULL_SUNSHINE_HEIGHT, sun_height);
        // snow piles up in an hour of snowfall and melts above zero, fast in the rain
        let melt = if temperature > SNOW_MELTS_ABOVE {
            (game_minutes * (MELT_PER_DEGREE * temperature + MELT_BY_RAIN * rain + MELT_BY_SUNSHINE * sunshine)).min(self.snow_cover)
        } else {
            0.0
        };
        self.snow_cover = (self.snow_cover + snowing * game_minutes / SNOW_PILE_UP_MINUTES - melt).clamp(0.0, 1.0);
        // a few minutes of rain wet everything; it dries in a few hours, faster in the sun
        let drying_rate = DRYING + DRYING_BY_SUNSHINE * sunshine + DRYING_PER_DEGREE * temperature.max(0.0);
        let dry = game_minutes * drying_rate * (1.0 - (rain * RAIN_STOPS_DRYING).min(1.0));
        self.wetness = (self.wetness + rain * game_minutes / WET_THROUGH_MINUTES + melt * MELTWATER_WETNESS - dry).clamp(0.0, 1.0);
        // the lakes freeze over in a hard frost and thaw above zero
        let freeze = if temperature < LAKES_FREEZE_BELOW {
            (LAKES_FREEZE_BELOW - temperature) * FREEZE_PER_DEGREE
        } else if temperature > LAKES_THAW_ABOVE {
            -(THAW_PER_DEGREE * temperature + THAW_BY_RAIN * rain)
        } else {
            0.0
        };
        self.lake_ice = (self.lake_ice + game_minutes * freeze).clamp(0.0, 1.0);
    }

    /// Starts a spell of `kind`.
    fn begin(&mut self, kind: WeatherKind) {
        self.kind = kind;
        let look = kind.look();
        let random = &mut self.random;
        let wind_angle = PREVAILING_WIND_ANGLE + random.in_range((-WIND_ANGLE_SPREAD, WIND_ANGLE_SPREAD));
        let wind_speed = random.in_range(look.wind_speed);
        self.targets = SpellTargets {
            cloud_cover: random.in_range(look.cloud_cover),
            precipitation: look.precipitation,
            snow_share: look.snow_share,
            storminess: look.storminess,
            fog: look.fog,
            cloud_darkness: look.cloud_darkness,
            wind: Vec2::from_angle(wind_angle) * wind_speed,
            temperature_departure: random.in_range(look.temperature_departure),
        };
        self.minutes_left = random.in_range(kind.duration());
    }

    /// The next spell's weather, with the odds of the season and the hour.
    fn pick_next(&mut self, calendar: &Calendar, hour: f32) -> WeatherKind {
        let mut odds = self.odds(calendar, hour);
        odds[self.kind as usize] *= SAME_AGAIN_ODDS;
        let kind = self.draw(&odds);
        // rain, storms and snow come out of a cloudy sky, not out of the blue or the fog
        if kind.falls() && matches!(self.kind, WeatherKind::Clear | WeatherKind::Fog) { WeatherKind::Cloudy } else { kind }
    }

    /// The weather at the start: as the season has it, but not fog or a storm.
    fn first_kind(&mut self, calendar: &Calendar) -> WeatherKind {
        let mut odds = self.odds(calendar, NOON);
        odds[WeatherKind::Fog as usize] = 0.0;
        odds[WeatherKind::Storm as usize] = 0.0;
        self.draw(&odds)
    }

    /// How likely each kind is to come next (in the order of `WeatherKind::ALL`).
    fn odds(&self, calendar: &Calendar, hour: f32) -> [f32; 6] {
        let mut odds = cyclic(calendar.day, &KIND_ODDS_THROUGH_YEAR);
        let mean_temperature = calendar.mean_temperature();
        odds[WeatherKind::Fog as usize] *= if FOG_HOURS.contains(&hour) { FOG_HOURS_ODDS } else { FOG_OTHER_HOURS_ODDS };
        // snow only in the cold, where rain falls as snow
        if mean_temperature > NO_SNOW_ABOVE {
            odds[WeatherKind::Snow as usize] = 0.0;
        }
        if mean_temperature < ONLY_SNOW_BELOW {
            odds[WeatherKind::Snow as usize] += odds[WeatherKind::Rain as usize];
            odds[WeatherKind::Rain as usize] = 0.0;
            odds[WeatherKind::Storm as usize] = 0.0;
        }
        odds
    }

    /// A kind drawn at random with these odds.
    fn draw(&mut self, odds: &[f32; 6]) -> WeatherKind {
        let mut remaining = self.random.next_fraction() * odds.iter().sum::<f32>();
        for (kind, kind_odds) in WeatherKind::ALL.into_iter().zip(odds) {
            remaining -= kind_odds;
            if remaining < 0.0 {
                return kind;
            }
        }
        WeatherKind::Cloudy
    }

    /// The day's mean, the warmth of the afternoon (less under cloud) and the spell's departure;
    /// while it snows it stays below freezing.
    fn air_temperature(&self, calendar: &Calendar, hour: f32) -> f32 {
        let swing = (DAILY_SWING + SUMMER_DAILY_SWING * calendar.warmth()) * (1.0 - CLOUDY_SWING_LOSS * self.cloud_cover.max(self.fog));
        let temperature = calendar.mean_temperature() + self.temperature_departure + swing * ((hour - WARMEST_HOUR) / HOURS_PER_DAY * TAU).cos();
        let snowing = self.snow_share * smoothstep(0.0, FULL_SNOWFALL, self.precipitation);
        temperature + (temperature.min(SNOWING_TEMPERATURE) - temperature) * snowing
    }

    /// "Rain" (what the HUD shows).
    pub fn label(&self) -> &'static str {
        self.kind.name()
    }

    /// How far one can see, as a share of the distance on a clear day.
    pub fn visibility(&self) -> f32 {
        const LOSS_IN_FOG: f32 = 0.84;
        const LOSS_IN_RAIN: f32 = 0.35;
        const LOSS_IN_SNOW: f32 = 0.55;
        let snowing = self.precipitation * self.snow_share;
        let rain = self.precipitation - snowing;
        (1.0 - LOSS_IN_FOG * self.fog) * (1.0 - LOSS_IN_RAIN * rain) * (1.0 - LOSS_IN_SNOW * snowing)
    }

    /// Grip of the tyres on the road as a share of the dry grip.
    pub fn traction(&self) -> f32 {
        const LOSS_ON_WET: f32 = 0.22;
        const LOSS_ON_SNOW: f32 = 0.55;
        const MIN_TRACTION: f32 = 0.4;
        ((1.0 - LOSS_ON_WET * self.wetness) * (1.0 - LOSS_ON_SNOW * self.snow_cover)).max(MIN_TRACTION)
    }

    /// How fast the traffic dares to drive, as a share of its usual speed.
    pub fn caution(&self) -> f32 {
        const SLOWER_ON_WET: f32 = 0.1;
        const SLOWER_ON_SNOW: f32 = 0.25;
        const SLOWER_IN_FOG: f32 = 0.3;
        const SLOWEST: f32 = 0.55;
        (1.0 - SLOWER_ON_WET * self.wetness - SLOWER_ON_SNOW * self.snow_cover - SLOWER_IN_FOG * self.fog).max(SLOWEST)
    }
}
