//! Seasons: the calendar of the game world, the sun's path through the year, the colours of
//! trees, grass and fields, and the climate of the Baltic coast.
//!
//! The year starts on the real date. While the seasons run, a month passes in each game day (a
//! year in 12 game days, a little under five real hours); a season can also be held (Settings, L),
//! which stops the calendar on a day typical of it.

use crate::environment::daynight::HOURS_PER_DAY;
use crate::geometry::smoothstep;
use crate::render::Environment;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Calendar days that pass in one game day while the seasons run.
pub const DAYS_PER_GAME_DAY: f32 = 30.0;
const DAYS_PER_YEAR: f32 = 365.0;
const SECONDS_PER_DAY: u64 = 86_400;
/// Dates start at midday (the fraction of the day gone by).
const MIDDAY: f32 = 0.5;
const MONTH_NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// First day of each month (day of the year, 0 = 1 January; the game's years have no 29 February).
const MONTH_START: [u16; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
const LONGEST_MONTH: u32 = 31;
const MARCH: u32 = 3;
const JUNE: u32 = 6;
const SEPTEMBER: u32 = 9;
const DECEMBER: u32 = 12;

/// Tilt of the Earth's axis: the sun's declination at the solstices, degrees.
const AXIAL_TILT: f32 = 23.44;
/// Days from the December solstice to 1 January.
const DAYS_FROM_WINTER_SOLSTICE: f32 = 10.0;
/// Mean temperature over the year, °C.
const MEAN_ANNUAL_TEMPERATURE: f32 = 8.0;
/// How far the mean temperature of a day swings above and below that through the year, °C.
const TEMPERATURE_SWING: f32 = 10.5;
/// The coldest day of the year (day of the year; the warmest is half a year later).
const COLDEST_DAY: f32 = 20.0;

// The leaves' year (days of the year): before `LEAF_YEAR_TURN` they come out, after it they turn
// and fall.
const LEAF_YEAR_TURN: f32 = 200.0;
/// Buds open in late April...
const BUDDING_START: f32 = 100.0;
const LEAVES_OUT: f32 = 128.0;
/// ...and they turn from mid-September to late October...
const TURNING_START: f32 = 252.0;
const TURNED: f32 = 292.0;
/// ...and fall in November.
const BARE: f32 = 322.0;
/// Fruit trees blossom around this day, for about this many days either side.
const BLOSSOM_PEAK: f32 = 120.0;
const BLOSSOM_SPREAD: f32 = 11.0;
/// The fresh green of spring fades into summer's.
const FRESH_GREEN_FADE_START: f32 = 150.0;
const FRESH_GREEN_GONE: f32 = 185.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
        }
    }

    pub fn parse(text: &str) -> Option<Season> {
        Season::ALL
            .into_iter()
            .find(|season| season.name().eq_ignore_ascii_case(text) || (text.eq_ignore_ascii_case("fall") && *season == Season::Autumn))
    }

    /// The day that stands for the season while it is held: fruit trees in blossom, high summer,
    /// autumn in full colour and the depth of winter.
    fn day(self) -> f32 {
        match self {
            Season::Spring => 117.5,
            Season::Summer => 192.5,
            Season::Autumn => 288.5,
            Season::Winter => 20.5,
        }
    }

    /// The (meteorological) season of a day of the year: spring from March, summer from June,
    /// autumn from September, winter from December.
    pub fn of_day(day: f32) -> Season {
        match day.rem_euclid(DAYS_PER_YEAR) {
            day if day < month_start(MARCH) => Season::Winter,
            day if day < month_start(JUNE) => Season::Spring,
            day if day < month_start(SEPTEMBER) => Season::Summer,
            day if day < month_start(DECEMBER) => Season::Autumn,
            _ => Season::Winter,
        }
    }
}

/// The first day of a month (1-12) as a day of the year.
fn month_start(month: u32) -> f32 {
    MONTH_START[(month - 1) as usize] as f32
}

/// The date in the game world.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    /// day of the year, 0 = 1 January (the fraction is the part of the day gone by)
    pub day: f32,
    /// the year runs; otherwise the date stands still on the held season's day
    pub running: bool,
}

impl Calendar {
    /// Today's date from the system clock, with the year running, or a held season's day.
    pub fn new(held: Option<Season>) -> Calendar {
        let mut calendar = Calendar { day: today(), running: true };
        calendar.hold(held);
        calendar
    }

    /// Holds a season (the date jumps to its typical day) or, with `None`, lets the year run on
    /// from the current date.
    pub fn hold(&mut self, held: Option<Season>) {
        self.running = held.is_none();
        if let Some(season) = held {
            self.day = season.day();
        }
    }

    /// Starts on a given day of the month (`month` 1-12).
    pub fn set_date(&mut self, month: u32, day: u32) {
        self.day = month_start(month.clamp(1, 12)) + (day.clamp(1, LONGEST_MONTH) - 1) as f32 + MIDDAY;
    }

    /// Moves the date on by `game_hours` of game time (while the year runs).
    pub fn advance(&mut self, game_hours: f32) {
        if self.running {
            self.day = (self.day + game_hours / HOURS_PER_DAY * DAYS_PER_GAME_DAY).rem_euclid(DAYS_PER_YEAR);
        }
    }

    pub fn season(&self) -> Season {
        Season::of_day(self.day)
    }

    /// Solar declination in degrees: +23.4 at the June solstice, -23.4 at the December one.
    pub fn declination(&self) -> f32 {
        -AXIAL_TILT * ((self.day + DAYS_FROM_WINTER_SOLSTICE) / DAYS_PER_YEAR * TAU).cos()
    }

    /// "12 Dec"
    pub fn date_text(&self) -> String {
        let day = self.day.rem_euclid(DAYS_PER_YEAR) as u16;
        let month = MONTH_START.iter().rposition(|&start| start <= day).unwrap_or(0);
        format!("{} {}", day - MONTH_START[month] + 1, MONTH_NAMES[month])
    }

    /// How far through the climate's year the day is, as the cosine of an angle that is 0 on the
    /// coldest day.
    fn climate_phase(&self) -> f32 {
        ((self.day - COLDEST_DAY) / DAYS_PER_YEAR * TAU).cos()
    }

    /// Mean temperature of the day, °C: a curve through the year from about -2.5 °C in late
    /// January to 18.5 °C in late July (the coast's mild winters, made a little snowier).
    pub fn mean_temperature(&self) -> f32 {
        MEAN_ANNUAL_TEMPERATURE - TEMPERATURE_SWING * self.climate_phase()
    }

    /// How far into summer the climate is (0 in late January, 1 in late July).
    pub fn warmth(&self) -> f32 {
        0.5 - 0.5 * self.climate_phase()
    }

    /// Puts the season's colours (trees, grass and fields) into the shader environment.
    pub fn apply(&self, environment: &mut Environment) {
        environment.foliage = leaves(self.day);
        environment.grass = cyclic(self.day, &GRASS);
        environment.farmland = cyclic(self.day, &FARMLAND);
        environment.rapeseed = cyclic(self.day, &RAPESEED);
        environment.maize = cyclic(self.day, &MAIZE);
        environment.wildflowers = cyclic(self.day, &WILDFLOWERS);
    }
}

/// Leaves on a day of the year: (autumn colours, fallen, fruit trees in blossom, fresh spring green).
fn leaves(day: f32) -> [f32; 4] {
    let day = day.rem_euclid(DAYS_PER_YEAR);
    let budding = smoothstep(BUDDING_START, LEAVES_OUT, day);
    let turning = smoothstep(TURNING_START, TURNED, day);
    let falling = smoothstep(TURNED, BARE, day);
    let (autumn, bare) = if day < LEAF_YEAR_TURN { (0.0, 1.0 - budding) } else { (turning, falling) };
    let blossom = (-((day - BLOSSOM_PEAK) / BLOSSOM_SPREAD).powi(2)).exp();
    let fresh = if day < LEAF_YEAR_TURN { budding * (1.0 - smoothstep(FRESH_GREEN_FADE_START, FRESH_GREEN_GONE, day)) } else { 0.0 };
    [autumn, bare, blossom, fresh]
}

/// Grass through the year: a hue (luminance about 1) the green ground turns towards, and how far.
/// Dormant khaki in winter, fresh green in spring, straw in a dry August, olive-brown in November.
const GRASS: [(f32, [f32; 4]); 8] = [
    (15.0, [1.10, 1.02, 0.80, 0.55]),
    (69.0, [1.10, 1.02, 0.80, 0.50]),
    (110.0, [0.80, 1.22, 0.62, 0.45]),
    (145.0, [0.86, 1.18, 0.64, 0.30]),
    (182.0, [1.00, 1.00, 1.00, 0.00]),
    (222.0, [1.18, 1.06, 0.62, 0.35]),
    (263.0, [1.05, 1.08, 0.72, 0.12]),
    (314.0, [1.12, 1.00, 0.78, 0.45]),
];

/// Farmland through the year: a colour (lit like the summer crop, see the shader) and how far
/// the fields turn to it. Dark soil in winter, green shoots in spring, gold at harvest time,
/// stubble and then the plough in autumn.
const FARMLAND: [(f32, [f32; 4]); 9] = [
    (15.0, [0.42, 0.37, 0.29, 0.75]),
    (79.0, [0.45, 0.40, 0.29, 0.70]),
    (115.0, [0.46, 0.62, 0.30, 0.75]),
    (152.0, [0.58, 0.66, 0.34, 0.55]),
    (191.0, [0.80, 0.70, 0.36, 0.45]),
    (222.0, [0.88, 0.74, 0.40, 0.50]),
    (243.0, [0.80, 0.70, 0.50, 0.60]),
    (274.0, [0.46, 0.36, 0.28, 0.80]),
    (319.0, [0.42, 0.40, 0.28, 0.75]),
];

/// Rapeseed through the year (as `FARMLAND`): sown in late summer, it stays a dark leafy green
/// through the winter, blooms bright yellow in May, sets green pods and is cut, golden-brown, in
/// late July; then stubble and the plough.
const RAPESEED: [(f32, [f32; 4]); 9] = [
    (15.0, [0.34, 0.44, 0.27, 0.60]),
    (90.0, [0.36, 0.50, 0.26, 0.70]),
    (112.0, [0.62, 0.66, 0.20, 0.80]),
    (127.0, [1.00, 0.86, 0.12, 0.95]),
    (148.0, [0.52, 0.62, 0.26, 0.80]),
    (195.0, [0.70, 0.58, 0.34, 0.80]),
    (215.0, [0.78, 0.70, 0.48, 0.60]),
    (240.0, [0.44, 0.36, 0.28, 0.80]),
    (285.0, [0.38, 0.48, 0.27, 0.65]),
];

/// Maize through the year (as `FARMLAND`): bare soil until it comes up in late May, deep green
/// by July, tan and dry in late September, cut in October.
const MAIZE: [(f32, [f32; 4]); 7] = [
    (15.0, [0.42, 0.37, 0.29, 0.75]),
    (135.0, [0.44, 0.38, 0.28, 0.80]),
    (165.0, [0.40, 0.52, 0.26, 0.70]),
    (200.0, [0.30, 0.52, 0.20, 0.85]),
    (245.0, [0.40, 0.50, 0.22, 0.80]),
    (272.0, [0.66, 0.58, 0.36, 0.80]),
    (295.0, [0.46, 0.40, 0.30, 0.80]),
];

/// Wildflowers and heather through the year: (wildflowers, heather in bloom, unused, unused),
/// shares of their peak. Meadows flower from late April to August, most in June; heather in
/// August and early September.
const WILDFLOWERS: [(f32, [f32; 4]); 7] = [
    (95.0, [0.0, 0.0, 0.0, 0.0]),
    (125.0, [0.45, 0.0, 0.0, 0.0]),
    (165.0, [1.0, 0.0, 0.0, 0.0]),
    (205.0, [0.75, 0.15, 0.0, 0.0]),
    (232.0, [0.40, 1.0, 0.0, 0.0]),
    (258.0, [0.15, 0.55, 0.0, 0.0]),
    (290.0, [0.0, 0.0, 0.0, 0.0]),
];

/// Values interpolated smoothly between keyframes (day of the year, value) that go round the year.
/// The keyframes are sorted by day.
pub fn cyclic<const N: usize>(day: f32, keyframes: &[(f32, [f32; N])]) -> [f32; N] {
    let day = day.rem_euclid(DAYS_PER_YEAR);
    let count = keyframes.len();
    // the last keyframe at or before `day` (the one before the first is the last of the year)
    let current = keyframes.iter().rposition(|keyframe| keyframe.0 <= day).unwrap_or(count - 1);
    let (from, to) = (&keyframes[current], &keyframes[(current + 1) % count]);
    let span = (to.0 - from.0).rem_euclid(DAYS_PER_YEAR).max(1e-3);
    let progress = smoothstep(0.0, 1.0, (day - from.0).rem_euclid(DAYS_PER_YEAR) / span);
    std::array::from_fn(|component| from.1[component] + (to.1[component] - from.1[component]) * progress)
}

/// Today's day of the year (UTC) from the system clock.
fn today() -> f32 {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|duration| duration.as_secs()).unwrap_or(0);
    let (_, month, day) = civil_from_days((seconds / SECONDS_PER_DAY) as i64);
    // (29 February counts as 28 February)
    month_start(month) + (day - 1).min(LONGEST_MONTH - 1) as f32 + MIDDAY
}

/// Days from 1 March of the year 0 to 1 January 1970.
const DAYS_TO_EPOCH_FROM_MARCH_0: i64 = 719_468;
/// Days in 400 years of the Gregorian calendar.
const DAYS_PER_ERA: i64 = 146_097;

/// (year, month 1-12, day 1-31) of a day counted from 1 January 1970 (Howard Hinnant's
/// `civil_from_days`, with years that start on 1 March so that leap days come last).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let days = days_since_epoch + DAYS_TO_EPOCH_FROM_MARCH_0;
    let era = days.div_euclid(DAYS_PER_ERA);
    let day_of_era = days.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_from_march + 2) / 5 + 1) as u32;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 } as u32;
    let year = year_of_era + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_from_the_epoch() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(31), (1970, 2, 1));
        assert_eq!(civil_from_days(20_799), (2026, 12, 12));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn date_text_and_seasons() {
        let mut calendar = Calendar { day: 0.5, running: false };
        assert_eq!(calendar.date_text(), "1 Jan");
        calendar.set_date(12, 24);
        assert_eq!(calendar.date_text(), "24 Dec");
        assert_eq!(calendar.season(), Season::Winter);
        calendar.set_date(3, 1);
        assert_eq!((calendar.date_text().as_str(), calendar.season()), ("1 Mar", Season::Spring));
        for season in Season::ALL {
            calendar.hold(Some(season));
            assert_eq!(calendar.season(), season);
        }
    }

    #[test]
    fn the_sun_and_the_climate_follow_the_year() {
        let on = |month, day| {
            let mut calendar = Calendar { day: 0.0, running: true };
            calendar.set_date(month, day);
            calendar
        };
        assert!((on(6, 21).declination() - 23.44).abs() < 0.1);
        assert!((on(12, 21).declination() + 23.44).abs() < 0.1);
        assert!(on(9, 22).declination().abs() < 1.5);
        assert!(on(1, 20).mean_temperature() < -2.0 && on(7, 20).mean_temperature() > 18.0);
    }

    #[test]
    fn the_year_runs_only_when_not_held() {
        let mut calendar = Calendar { day: 364.0, running: true };
        calendar.advance(HOURS_PER_DAY);
        assert!((calendar.day - (364.0 + DAYS_PER_GAME_DAY - DAYS_PER_YEAR)).abs() < 1e-3);
        calendar.hold(Some(Season::Summer));
        let held_day = calendar.day;
        calendar.advance(48.0);
        assert_eq!(calendar.day, held_day);
    }

    #[test]
    fn keyframes_go_round_the_year() {
        let keyframes = [(100.0, [1.0]), (300.0, [3.0])];
        assert_eq!(cyclic(100.0, &keyframes), [1.0]);
        assert_eq!(cyclic(200.0, &keyframes), [2.0]);
        // from 300 round the new year to 100 (165 days): halfway is day 17.5
        assert!((cyclic(17.5, &keyframes)[0] - 2.0).abs() < 1e-4);
        assert!(cyclic(350.0, &keyframes)[0] > 2.0 && cyclic(50.0, &keyframes)[0] < 2.0);
    }

    #[test]
    fn leaves_through_the_year() {
        let [_, bare, _, _] = leaves(20.0);
        assert_eq!(bare, 1.0);
        let [autumn, bare, blossom, fresh] = leaves(120.0);
        assert!(autumn == 0.0 && bare < 0.5 && blossom > 0.99 && fresh > 0.5);
        let [autumn, bare, _, _] = leaves(195.0);
        assert!(autumn == 0.0 && bare == 0.0);
        let [autumn, bare, _, _] = leaves(290.0);
        assert!(autumn > 0.95 && bare < 0.05);
        let [_, bare, _, _] = leaves(340.0);
        assert_eq!(bare, 1.0);
    }
}
