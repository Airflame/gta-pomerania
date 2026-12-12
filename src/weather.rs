//! Weather: clear skies, clouds, rain, thunderstorms, fog and snow. Left alone it changes by
//! itself, with what each season brings (snow in winter, storms in summer, fog in autumn); a kind
//! of weather can also be held (Settings, K). It leaves things behind that outlast it: wet streets
//! that dry slowly, snow lying on the ground and the roofs until it melts, ice on the lakes.
//!
//! Spells of weather and what they leave behind run on game time; lightning, the drifting clouds
//! and the falling rain and snow on real time.

use crate::daynight;
use crate::geom::smoothstep;
use crate::render::{Env, Precip, PRECIP_MAX};
use crate::season::{cyclic, Calendar};
use macroquad::math::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Fog,
    Snow,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Clear, Kind::Cloudy, Kind::Rain, Kind::Storm, Kind::Fog, Kind::Snow];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Clear => "Clear",
            Kind::Cloudy => "Cloudy",
            Kind::Rain => "Rain",
            Kind::Storm => "Thunderstorm",
            Kind::Fog => "Fog",
            Kind::Snow => "Snow",
        }
    }

    /// A kind from its name ("storm" or "thunderstorm" both work).
    pub fn parse(s: &str) -> Option<Kind> {
        let s = s.trim().to_lowercase();
        Kind::ALL.into_iter().find(|k| k.name().to_lowercase() == s || (s == "storm" && *k == Kind::Storm))
    }

    /// Rain, storms and snow (something falls from the sky).
    fn falls(self) -> bool {
        matches!(self, Kind::Rain | Kind::Storm | Kind::Snow)
    }

    /// What the sky and the air are like in this weather.
    fn look(self) -> Look {
        let l = Look { cloud: (0.0, 0.0), precip: 0.0, snow: 0.0, storm: 0.0, fog: 0.0, dark: 0.0, wind: (0.0, 0.0), warm: (0.0, 0.0) };
        match self {
            Kind::Clear => Look { cloud: (0.0, 0.35), wind: (1.0, 5.0), warm: (-1.5, 2.0), ..l },
            Kind::Cloudy => Look { cloud: (0.62, 0.9), dark: 0.3, wind: (3.0, 8.0), warm: (-1.0, 1.0), ..l },
            Kind::Rain => Look { cloud: (0.95, 1.0), precip: 0.7, fog: 0.1, dark: 0.6, wind: (4.0, 9.0), warm: (-1.5, 0.5), ..l },
            Kind::Storm => Look { cloud: (1.0, 1.0), precip: 1.0, storm: 1.0, fog: 0.12, dark: 0.95, wind: (8.0, 15.0), warm: (1.0, 3.0), ..l },
            Kind::Fog => Look { cloud: (0.3, 0.6), fog: 1.0, dark: 0.2, wind: (0.0, 1.5), warm: (-1.0, 0.5), ..l },
            Kind::Snow => Look { cloud: (0.95, 1.0), precip: 0.75, snow: 1.0, fog: 0.2, dark: 0.45, wind: (2.0, 7.0), warm: (-3.0, -1.0), ..l },
        }
    }

    /// How long a spell of it lasts, game minutes.
    fn duration(self) -> (f32, f32) {
        match self {
            Kind::Clear => (150.0, 360.0),
            Kind::Cloudy => (60.0, 200.0),
            Kind::Rain => (45.0, 140.0),
            Kind::Storm => (25.0, 60.0),
            Kind::Fog => (60.0, 180.0),
            Kind::Snow => (60.0, 200.0),
        }
    }
}

/// What a kind of weather looks like: the targets its spell eases towards (ranges are picked
/// from once per spell).
#[derive(Clone, Copy)]
struct Look {
    cloud: (f32, f32),
    /// how hard it rains or snows
    precip: f32,
    /// the share of it that falls as snow
    snow: f32,
    storm: f32,
    fog: f32,
    /// how dark the clouds are
    dark: f32,
    /// wind speed, m/s
    wind: (f32, f32),
    /// departure of the temperature from the season's, °C
    warm: (f32, f32),
}

/// The targets of the spell under way.
#[derive(Clone, Copy, Default)]
struct Goal {
    cloud: f32,
    precip: f32,
    snow: f32,
    storm: f32,
    fog: f32,
    dark: f32,
    wind: Vec2,
    warm: f32,
}

/// How likely each kind is to come next through the year (in the order of `Kind::ALL`).
const ODDS: [(f32, [f32; 6]); 4] = [
    (15.0, [2.0, 4.0, 1.2, 0.0, 1.5, 3.0]),
    (105.0, [4.0, 3.0, 2.5, 0.3, 0.8, 0.4]),
    (196.0, [5.0, 2.5, 1.8, 1.4, 0.2, 0.0]),
    (288.0, [2.5, 3.5, 3.0, 0.3, 2.0, 0.3]),
];

/// The boxes of falling rain and snow around the camera, m.
const RAIN_BOX: Vec3 = Vec3::new(40.0, 28.0, 40.0);
const SNOW_BOX: Vec3 = Vec3::new(34.0, 22.0, 34.0);
/// Fall speeds, m/s.
const RAIN_SPEED: f32 = 9.0;
const SNOW_SPEED: f32 = 1.1;
/// Most snowflakes in the box (the rain uses all of `PRECIP_MAX`).
const SNOW_MAX: usize = 9000;
/// A frame's exposure for the rain streaks, s.
const EXPOSURE: f32 = 0.045;

/// A small random number generator (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, (a, b): (f32, f32)) -> f32 {
        a + (b - a) * self.next()
    }
}

pub struct Weather {
    /// the weather of the spell under way (its look is eased in)
    pub kind: Kind,
    /// held by the player; `None`: it changes by itself
    held: Option<Kind>,
    /// game minutes until the next spell (unless held)
    left: f32,
    goal: Goal,
    rng: Rng,
    /// eased state, 0..1: cloud cover, how hard it rains or snows and the share of it that is
    /// snow, storminess, fog, how dark the clouds are
    pub cloud: f32,
    pub precip: f32,
    pub snowfall: f32,
    storm: f32,
    pub fog: f32,
    dark: f32,
    /// m/s, x east and y south
    pub wind: Vec2,
    /// departure of the temperature from the day's mean, °C
    anomaly: f32,
    /// air temperature, °C
    pub temperature: f32,
    /// what it leaves behind, 0..1: how wet the ground is, how much snow lies, how much of the
    /// lakes is frozen
    pub wet: f32,
    pub snow: f32,
    pub ice: f32,
    /// real seconds of quick blending left after the player changed the weather
    quick: f32,
    /// lightning: real seconds to the next strike and since the last one, the bolt's direction
    /// (azimuth) and shape
    next_strike: f32,
    since_strike: f32,
    bolt_azimuth: f32,
    bolt_seed: f32,
    /// how far the cloud layer has drifted (x, z), m
    drift: [f64; 2],
    /// how far the rain and the snow have fallen (x, y, z), m, wrapped to their boxes
    fall: [[f64; 3]; 2],
}

impl Weather {
    /// The weather at the start: held, or picked for the season, with the ground as it would be
    /// after a while of it. `seed` makes the spells random (or, fixed, repeatable).
    pub fn new(held: Option<Kind>, cal: &Calendar, hour: f32, seed: u64) -> Weather {
        let mut w = Weather {
            kind: Kind::Clear,
            held,
            left: 0.0,
            goal: Goal::default(),
            rng: Rng(seed | 1),
            cloud: 0.0,
            precip: 0.0,
            snowfall: 0.0,
            storm: 0.0,
            fog: 0.0,
            dark: 0.0,
            wind: Vec2::ZERO,
            anomaly: 0.0,
            temperature: 0.0,
            wet: 0.0,
            snow: 0.0,
            ice: 0.0,
            quick: 0.0,
            next_strike: 3.0,
            since_strike: 100.0,
            bolt_azimuth: 0.0,
            bolt_seed: 0.0,
            drift: [0.0; 2],
            fall: [[0.0; 3]; 2],
        };
        let first = held.unwrap_or_else(|| w.first(cal));
        w.begin(first);
        w.settle(cal, hour);
        w
    }

    /// Holds a kind of weather (it rolls in within a few seconds), or lets it change by itself
    /// again (`None`).
    pub fn hold(&mut self, held: Option<Kind>) {
        self.held = held;
        match held {
            Some(k) => {
                self.begin(k);
                self.quick = 4.0;
            }
            None => self.left = self.rng.range(self.kind.duration()),
        }
    }

    /// Jumps to the spell's look at once, and the ground to what it would be after a while of
    /// this weather in this season (at the start).
    fn settle(&mut self, cal: &Calendar, hour: f32) {
        let g = self.goal;
        (self.cloud, self.precip, self.snowfall, self.storm, self.fog, self.dark) = (g.cloud, g.precip, g.snow, g.storm, g.fog, g.dark);
        (self.wind, self.anomaly) = (g.wind, g.warm);
        self.settle_ground(cal, hour);
    }

    /// The ground (wet streets, lying snow, lake ice) as it would be after a while of this
    /// weather in this season (when the season is changed).
    pub fn settle_ground(&mut self, cal: &Calendar, hour: f32) {
        self.temperature = self.air_temperature(cal, hour);
        let mean = cal.mean_temperature() + self.anomaly;
        self.wet = match self.kind {
            Kind::Rain | Kind::Storm => 1.0,
            Kind::Fog => 0.5,
            Kind::Snow => 0.35,
            Kind::Cloudy => 0.2,
            Kind::Clear => 0.05,
        };
        // snow lies through a cold spell, and the lakes freeze in a hard one
        let lying = 0.85 * smoothstep(1.5, -1.5, mean);
        self.snow = if self.kind == Kind::Snow { lying.max(0.75) } else { lying };
        self.ice = smoothstep(0.0, -3.5, mean);
    }

    /// Advances the weather by `game_min` minutes of game time and `real_dt` seconds of real time.
    pub fn update(&mut self, game_min: f32, real_dt: f32, cal: &Calendar, hour: f32) {
        if self.held.is_none() {
            self.left -= game_min;
            if self.left <= 0.0 {
                let next = self.pick(cal, hour);
                self.begin(next);
            }
        }
        self.ease(game_min, real_dt);
        self.temperature = self.air_temperature(cal, hour);
        let sun = daynight::sun_dir(hour, cal.declination()).y;
        self.leave_behind(game_min, sun);
        self.lightning(real_dt);
        // the clouds drift with the wind (faster than real: they cross the sky in minutes), and
        // the rain and snow fall, carried by it
        for (k, w) in [self.wind.x, self.wind.y].into_iter().enumerate() {
            self.drift[k] = (self.drift[k] + (w * 14.0 * real_dt) as f64).rem_euclid(1.0e5);
        }
        let falls = [(RAIN_SPEED, 0.8, RAIN_BOX), (SNOW_SPEED, 0.9, SNOW_BOX)];
        for (f, (speed, carry, size)) in self.fall.iter_mut().zip(falls) {
            let v = [self.wind.x * carry, -speed, self.wind.y * carry];
            for i in 0..3 {
                f[i] = (f[i] + (v[i] * real_dt) as f64).rem_euclid(size[i] as f64);
            }
        }
    }

    /// The state eases towards the spell's look: the clouds gather first, then it starts to rain.
    /// After the player changed the weather it blends in within seconds.
    fn ease(&mut self, game_min: f32, real_dt: f32) {
        let quick = if self.quick > 0.0 { real_dt / 0.8 } else { 0.0 };
        self.quick = (self.quick - real_dt).max(0.0);
        let k = |minutes: f32| 1.0 - (-(game_min / minutes + quick)).exp();
        let g = self.goal;
        let ease = |v: &mut f32, goal: f32, minutes: f32| *v += (goal - *v) * k(minutes);
        ease(&mut self.cloud, g.cloud, 14.0);
        ease(&mut self.dark, g.dark, 14.0);
        ease(&mut self.fog, g.fog, 16.0);
        ease(&mut self.storm, g.storm, 6.0);
        ease(&mut self.snowfall, g.snow, 5.0);
        ease(&mut self.precip, g.precip * smoothstep(0.6, 0.9, self.cloud), 6.0);
        ease(&mut self.anomaly, g.warm, 60.0);
        self.wind += (g.wind - self.wind) * k(20.0);
    }

    /// Wet streets, lying snow and lake ice, which outlast the weather that brought them.
    fn leave_behind(&mut self, game_min: f32, sun: f32) {
        let rain = self.precip * (1.0 - self.snowfall);
        let snowing = self.precip * self.snowfall;
        let t = self.temperature;
        let sunshine = (1.0 - self.cloud) * smoothstep(0.0, 0.5, sun);
        // snow piles up in an hour of snowfall and melts above zero, fast in the rain
        let melt = if t > 0.3 { (game_min * (0.0025 * t + 0.03 * rain + 0.006 * sunshine)).min(self.snow) } else { 0.0 };
        self.snow = (self.snow + snowing * game_min / 40.0 - melt).clamp(0.0, 1.0);
        // a few minutes of rain wet everything; it dries in a few hours, faster in the sun
        let dry = game_min * (0.003 + 0.01 * sunshine + 0.0003 * t.max(0.0)) * (1.0 - (rain * 4.0).min(1.0));
        self.wet = (self.wet + rain * game_min / 5.0 + melt * 2.0 - dry).clamp(0.0, 1.0);
        // the lakes freeze over in a hard frost and thaw above zero
        let freeze = if t < -1.0 { (-1.0 - t) * 0.0012 } else if t > 0.5 { -(0.004 * t + 0.02 * rain) } else { 0.0 };
        self.ice = (self.ice + game_min * freeze).clamp(0.0, 1.0);
    }

    /// Strikes now and then in a thunderstorm.
    fn lightning(&mut self, real_dt: f32) {
        self.since_strike += real_dt;
        if self.storm > 0.4 {
            self.next_strike -= real_dt * self.storm;
            if self.next_strike <= 0.0 {
                self.since_strike = 0.0;
                self.bolt_azimuth = self.rng.next() * TAU;
                self.bolt_seed = self.rng.next() * 100.0;
                self.next_strike = self.rng.range((2.5, 11.0));
            }
        }
    }

    /// Brightness of the lightning flash now: a stroke and two return strokes, each dying away fast.
    pub fn flash(&self) -> f32 {
        let t = self.since_strike;
        let pulse = |t0: f32, k: f32| if t >= t0 { k * (-(t - t0) * 16.0).exp() } else { 0.0 };
        pulse(0.0, 1.0) + pulse(0.11, 0.55) + pulse(0.24, 0.8)
    }

    /// Starts a spell of `kind`.
    fn begin(&mut self, kind: Kind) {
        self.kind = kind;
        let l = kind.look();
        let r = &mut self.rng;
        // mostly from the west-south-west, off the sea
        let towards = -0.35 + r.range((-0.9, 0.9));
        let speed = r.range(l.wind);
        self.goal = Goal {
            cloud: r.range(l.cloud),
            precip: l.precip,
            snow: l.snow,
            storm: l.storm,
            fog: l.fog,
            dark: l.dark,
            wind: Vec2::from_angle(towards) * speed,
            warm: r.range(l.warm),
        };
        self.left = r.range(kind.duration());
    }

    /// The next spell's weather, with the odds of the season and the hour.
    fn pick(&mut self, cal: &Calendar, hour: f32) -> Kind {
        let mut odds = self.odds(cal, hour);
        // the weather tends to change
        odds[self.kind as usize] *= 0.35;
        let k = self.draw(&odds);
        // rain, storms and snow come out of a cloudy sky, not out of the blue or the fog
        if k.falls() && matches!(self.kind, Kind::Clear | Kind::Fog) { Kind::Cloudy } else { k }
    }

    /// The weather at the start: as the season has it, but not fog or a storm.
    fn first(&mut self, cal: &Calendar) -> Kind {
        let mut odds = self.odds(cal, 12.0);
        odds[Kind::Fog as usize] = 0.0;
        odds[Kind::Storm as usize] = 0.0;
        self.draw(&odds)
    }

    fn odds(&self, cal: &Calendar, hour: f32) -> [f32; 6] {
        let mut odds = cyclic(cal.day, &ODDS);
        let t = cal.mean_temperature();
        // fog forms at night and in the morning
        odds[Kind::Fog as usize] *= if (1.0..10.0).contains(&hour) { 2.2 } else { 0.5 };
        // snow only in the cold, where rain falls as snow
        if t > 2.5 {
            odds[Kind::Snow as usize] = 0.0;
        }
        if t < -0.5 {
            odds[Kind::Snow as usize] += odds[Kind::Rain as usize];
            odds[Kind::Rain as usize] = 0.0;
            odds[Kind::Storm as usize] = 0.0;
        }
        odds
    }

    fn draw(&mut self, odds: &[f32; 6]) -> Kind {
        let mut x = self.rng.next() * odds.iter().sum::<f32>();
        for (k, o) in Kind::ALL.into_iter().zip(odds) {
            x -= o;
            if x < 0.0 {
                return k;
            }
        }
        Kind::Cloudy
    }

    /// The day's mean, the warmth of the afternoon (less under cloud) and the spell's departure;
    /// while it snows it stays below freezing.
    fn air_temperature(&self, cal: &Calendar, hour: f32) -> f32 {
        let amplitude = (2.5 + 3.0 * cal.warmth()) * (1.0 - 0.65 * self.cloud.max(self.fog));
        let t = cal.mean_temperature() + self.anomaly + amplitude * ((hour - 15.0) / 24.0 * TAU).cos();
        let snowing = self.snowfall * smoothstep(0.0, 0.2, self.precip);
        t + (t.min(-1.0) - t) * snowing
    }

    /// "Rain" (what the HUD shows).
    pub fn label(&self) -> &'static str {
        self.kind.name()
    }

    /// How far one can see, as a share of the distance on a clear day.
    pub fn visibility(&self) -> f32 {
        let snowing = self.precip * self.snowfall;
        let rain = self.precip - snowing;
        (1.0 - 0.84 * self.fog) * (1.0 - 0.35 * rain) * (1.0 - 0.55 * snowing)
    }

    /// Grip of the tyres on the road as a share of the dry grip.
    pub fn traction(&self) -> f32 {
        ((1.0 - 0.22 * self.wet) * (1.0 - 0.55 * self.snow)).max(0.4)
    }

    /// How fast the traffic dares to drive, as a share of its usual speed.
    pub fn caution(&self) -> f32 {
        (1.0 - 0.1 * self.wet - 0.25 * self.snow - 0.3 * self.fog).max(0.55)
    }

    /// Puts the weather into the shader environment: an overcast or misty sky, the sun, moon and
    /// stars behind the clouds, the softer and greyer light under them, lamps lit in the gloom,
    /// lightning flashes, and the scene's wet streets, snow and ice.
    pub fn apply(&self, env: &mut Env) {
        let (cloud, fog) = (self.cloud, self.fog);
        let night = env.moon[3];
        let lum = |c: &[f32; 4]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        // overcast, the sky pales to a lavender grey, darker under rain clouds; at night low cloud
        // glows with the city's light. In the mist the whole sky takes the colour of the haze.
        let glow = env.sky_hor;
        let dim = 1.0 - 0.5 * self.dark * cloud;
        let mist: [f32; 3] = {
            let l = lum(&glow) * 1.05 + 0.05;
            std::array::from_fn(|i| [l * 0.95, l * 0.93, l * 1.04][i] * (1.0 - night) + glow[i] * 0.75 * night)
        };
        for c in [&mut env.sky_hor, &mut env.sky_low, &mut env.sky_mid, &mut env.sky_zen] {
            let l = lum(c) * dim;
            for i in 0..3 {
                let grey = [l * 0.93, l * 0.92, l * 1.05][i] * 0.75 + c[i] * 0.25 * dim;
                let overcast = grey + (glow[i] * 0.55 - grey) * night;
                c[i] += (overcast - c[i]) * cloud * 0.85;
                c[i] += (mist[i] - c[i]) * fog * 0.95;
            }
        }
        // the sun's glow, the stars and the moon are hidden behind the clouds
        for i in 0..3 {
            env.sky_glow[i] *= 1.0 - 0.85 * cloud;
        }
        env.sky_glow[3] *= 1.0 - cloud;
        env.env[1] *= (1.0 - cloud) * (1.0 - fog);
        env.env[3] *= (1.0 - 0.9 * cloud) * (1.0 - fog);
        // soft light under the clouds: no sunny side
        env.light[3] *= 1.0 - 0.75 * cloud.max(fog);
        // the light under cloud and in the mist is even and nearly colourless: the grade's tints
        // fade towards grey (a little cool), darker under a heavy sky; and the lamps and windows
        // come on
        let flat = (0.6 * cloud + 0.4 * fog).min(1.0);
        for (c, k) in [(&mut env.grade_hi, 0.6), (&mut env.grade_lo, 0.4)] {
            let l = lum(c);
            for i in 0..3 {
                c[i] += (l * [0.97, 0.98, 1.04][i] - c[i]) * flat * k;
            }
        }
        let gloom = (cloud * (0.25 + 0.5 * self.dark) + 0.15 * fog).min(1.0);
        for i in 0..3 {
            env.grade_hi[i] *= 1.0 - 0.45 * gloom;
            env.grade_lo[i] *= 1.0 - 0.25 * gloom;
        }
        let sat = env.grade_lo[3];
        env.grade_lo[3] = sat - (sat - 1.0) * 0.55 * gloom;
        env.env[0] = env.env[0].max(smoothstep(0.25, 0.7, gloom) * 0.9);
        // lightning lights up the scene and the sky
        let f = self.flash();
        for i in 0..3 {
            env.grade_hi[i] += f * [0.5, 0.52, 0.7][i];
            env.grade_lo[i] += f * [0.25, 0.25, 0.4][i];
        }
        for c in [&mut env.sky_hor, &mut env.sky_low, &mut env.sky_mid, &mut env.sky_zen] {
            for i in 0..3 {
                c[i] += f * [0.16, 0.16, 0.26][i];
            }
        }
        env.weather = [cloud, self.wet, self.snow, fog];
        env.storm = [self.precip * (1.0 - self.snowfall), f, self.ice, 0.0];
    }

    /// The sky shader's cloud layer and lightning: (drift x, drift z, darkness, -) and
    /// (bolt azimuth, bolt seed, bolt brightness, flash).
    pub fn sky(&self) -> ([f32; 4], [f32; 4]) {
        let f = self.flash();
        let bolt = if self.since_strike < 0.35 { f.min(1.5) } else { 0.0 };
        ([self.drift[0] as f32, self.drift[1] as f32, self.dark, 0.0], [self.bolt_azimuth, self.bolt_seed, bolt, f])
    }

    /// The rain and the snow falling around the camera at `cam` (moving at `cam_vel`), lit by
    /// the environment `env`; `time` animates the flakes.
    pub fn precip(&self, cam: Vec3, cam_vel: Vec3, env: &Env, time: f32) -> Vec<Precip> {
        let (day, night) = (env.env[2], env.moon[3]);
        let flash = 1.0 + 1.5 * self.flash();
        // by day grey-white, golden-pink at dusk, lit violet by the city at night
        let lit = |day_c: [f32; 3], dusk_k: f32, night_c: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|i| {
                let dusk = env.sky_hor[i] * dusk_k + (1.0 - dusk_k) * 0.6;
                let c = dusk + (day_c[i] - dusk) * day;
                (c + (night_c[i] - c) * night) * flash
            })
        };
        let mut out = Vec::new();
        let snowing = self.precip * self.snowfall;
        let rain = self.precip - snowing;
        if rain > 0.02 {
            let fall = Vec3::new(self.wind.x * 0.8, -RAIN_SPEED, self.wind.y * 0.8);
            let c = lit([0.78, 0.82, 0.92], 0.5, [0.50, 0.45, 0.75]);
            out.push(Precip {
                count: (PRECIP_MAX as f32 * rain) as usize,
                snow: false,
                size: RAIN_BOX,
                shift: self.shift(0, cam, RAIN_BOX),
                time,
                streak: ((fall - cam_vel) * EXPOSURE).clamp_length_max(3.5),
                colour: [c[0], c[1], c[2], 0.18 + 0.17 * rain],
            });
        }
        if snowing > 0.02 {
            let c = lit([0.97, 0.97, 1.0], 0.3, [0.72, 0.66, 0.88]);
            out.push(Precip {
                count: (SNOW_MAX as f32 * snowing) as usize,
                snow: true,
                size: SNOW_BOX,
                shift: self.shift(1, cam, SNOW_BOX),
                time,
                streak: Vec3::ZERO,
                colour: [c[0], c[1], c[2], 0.9],
            });
        }
        out
    }

    /// Where the particles of fall `k` are in their box around the camera, as fractions of it.
    fn shift(&self, k: usize, cam: Vec3, size: Vec3) -> [f32; 3] {
        std::array::from_fn(|i| ((self.fall[k][i] - cam[i] as f64) / size[i] as f64).rem_euclid(1.0) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calendar(month: u32, day: u32) -> Calendar {
        let mut c = Calendar { day: 0.0, running: false };
        c.set_date(month, day);
        c
    }

    /// Runs the weather for `minutes` of game time in one-minute steps.
    fn run(w: &mut Weather, cal: &Calendar, minutes: usize) {
        for _ in 0..minutes {
            w.update(1.0, 1.0, cal, 13.0);
        }
    }

    #[test]
    fn names_parse_back() {
        for k in Kind::ALL {
            assert_eq!(Kind::parse(k.name()), Some(k));
        }
        assert_eq!(Kind::parse("STORM"), Some(Kind::Storm));
        assert_eq!(Kind::parse("hail"), None);
    }

    #[test]
    fn rain_wets_the_streets_and_they_dry_afterwards() {
        let summer = calendar(7, 10);
        let mut w = Weather::new(Some(Kind::Clear), &summer, 13.0, 7);
        assert!(w.wet < 0.1 && w.precip == 0.0);
        w.hold(Some(Kind::Rain));
        run(&mut w, &summer, 30);
        assert!(w.precip > 0.6 && w.wet > 0.95, "precip {} wet {}", w.precip, w.wet);
        assert!(w.traction() < 0.85);
        w.hold(Some(Kind::Clear));
        run(&mut w, &summer, 30);
        assert!(w.precip < 0.05 && w.wet > 0.3, "it should still be wet: {}", w.wet);
        run(&mut w, &summer, 300);
        assert!(w.wet < 0.1, "it should have dried: {}", w.wet);
    }

    #[test]
    fn snow_lies_and_melts_in_the_warmth() {
        let summer = calendar(7, 10);
        let mut w = Weather::new(Some(Kind::Clear), &summer, 13.0, 3);
        assert_eq!(w.snow, 0.0);
        w.hold(Some(Kind::Snow));
        run(&mut w, &summer, 90);
        assert!(w.snow > 0.9 && w.temperature < 0.0, "snow {} at {} C", w.snow, w.temperature);
        assert!(w.traction() < 0.6);
        w.hold(Some(Kind::Clear));
        run(&mut w, &summer, 120);
        assert!(w.snow < 0.05, "a summer day melts it: {}", w.snow);
    }

    #[test]
    fn winter_starts_white_and_frozen_and_summer_does_not() {
        let w = Weather::new(Some(Kind::Snow), &calendar(1, 20), 13.0, 1);
        assert!(w.snow > 0.5 && w.ice > 0.3, "snow {} ice {}", w.snow, w.ice);
        let w = Weather::new(Some(Kind::Clear), &calendar(7, 20), 13.0, 1);
        assert!(w.snow == 0.0 && w.ice == 0.0);
        assert!(w.temperature > 15.0, "{}", w.temperature);
    }

    #[test]
    fn left_alone_it_changes_with_the_season() {
        for (month, snow_ok) in [(1, true), (7, false)] {
            let cal = calendar(month, 15);
            let mut w = Weather::new(None, &cal, 12.0, 11);
            let mut seen = Vec::new();
            for _ in 0..20_000 {
                let before = w.kind;
                w.update(1.0, 0.0, &cal, 12.0);
                if w.kind != before {
                    // never straight from a clear sky or fog into rain or snow
                    assert!(!(w.kind.falls() && matches!(before, Kind::Clear | Kind::Fog)), "{before:?} -> {:?}", w.kind);
                }
                seen.push(w.kind);
            }
            let kinds = Kind::ALL.iter().filter(|k| seen.contains(k)).count();
            assert!(kinds >= 4, "month {month}: only {kinds} kinds of weather");
            assert_eq!(seen.contains(&Kind::Snow), snow_ok, "month {month}");
            assert_eq!(seen.contains(&Kind::Storm), !snow_ok, "month {month}");
        }
    }

    #[test]
    fn held_weather_stays() {
        let cal = calendar(4, 1);
        let mut w = Weather::new(Some(Kind::Fog), &cal, 6.0, 5);
        for _ in 0..2000 {
            w.update(1.0, 0.0, &cal, 6.0);
        }
        assert_eq!(w.kind, Kind::Fog);
        assert!(w.visibility() < 0.3);
    }

    #[test]
    fn thunderstorms_flash() {
        let cal = calendar(7, 1);
        let mut w = Weather::new(Some(Kind::Storm), &cal, 15.0, 9);
        let mut brightest = 0.0f32;
        for _ in 0..2000 {
            w.update(0.0, 0.02, &cal, 15.0);
            brightest = brightest.max(w.flash());
        }
        assert!(brightest > 0.9);
        let calm = Weather::new(Some(Kind::Clear), &cal, 15.0, 9);
        assert!(calm.flash() < 1e-3);
    }

    #[test]
    fn the_particles_stay_in_their_box_as_the_camera_moves() {
        let cal = calendar(1, 1);
        let mut w = Weather::new(Some(Kind::Snow), &cal, 15.0, 2);
        let env = daynight::sky(15.0, cal.declination()).1;
        for step in 0..50 {
            w.update(0.0, 0.1, &cal, 15.0);
            let cam = Vec3::new(9000.0 + step as f32 * 37.3, 40.0, -3000.0);
            for p in w.precip(cam, Vec3::ZERO, &env, 0.0) {
                assert!(p.shift.iter().all(|s| (0.0..=1.0).contains(s)));
                assert!(p.count <= PRECIP_MAX);
            }
        }
    }
}
