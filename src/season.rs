//! Seasons: the calendar of the game world, the sun's path through the year, the colours of
//! trees, grass and fields, and the climate of the Baltic coast.
//!
//! The year starts on the real date. While the seasons run, a month passes in each game day (a
//! year in 12 game days, a little under five real hours); a season can also be held (Settings, L),
//! which stops the calendar on a day typical of it.

use crate::geom::smoothstep;
use crate::render::Env;
use serde::{Deserialize, Serialize};

/// Calendar days that pass in one game day while the seasons run.
pub const DAYS_PER_GAME_DAY: f32 = 30.0;
const YEAR: f32 = 365.0;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// First day of each month (day of the year, 0 = 1 January; the game's years have no 29 February).
const MONTH_START: [u16; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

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

    pub fn parse(s: &str) -> Option<Season> {
        Season::ALL.into_iter().find(|k| k.name().eq_ignore_ascii_case(s) || (s.eq_ignore_ascii_case("fall") && *k == Season::Autumn))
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
        match day.rem_euclid(YEAR) {
            d if d < 59.0 => Season::Winter,
            d if d < 151.0 => Season::Spring,
            d if d < 243.0 => Season::Summer,
            d if d < 334.0 => Season::Autumn,
            _ => Season::Winter,
        }
    }
}

/// The date in the game world.
#[derive(Clone, Copy)]
pub struct Calendar {
    /// day of the year, 0 = 1 January (the fraction is the part of the day gone by)
    pub day: f32,
    /// the year runs; otherwise the date stands still on the held season's day
    pub running: bool,
}

impl Calendar {
    /// Today's date from the system clock, with the year running, or a held season's day.
    pub fn new(held: Option<Season>) -> Calendar {
        let mut c = Calendar { day: today(), running: true };
        c.hold(held);
        c
    }

    /// Holds a season (the date jumps to its typical day) or, with `None`, lets the year run on
    /// from the current date.
    pub fn hold(&mut self, held: Option<Season>) {
        self.running = held.is_none();
        if let Some(s) = held {
            self.day = s.day();
        }
    }

    /// Starts on a given day of the month (`month` 1-12).
    pub fn set_date(&mut self, month: u32, day: u32) {
        let m = (month.clamp(1, 12) - 1) as usize;
        self.day = MONTH_START[m] as f32 + (day.clamp(1, 31) - 1) as f32 + 0.5;
    }

    /// Moves the date on by `game_hours` of game time (while the year runs).
    pub fn advance(&mut self, game_hours: f32) {
        if self.running {
            self.day = (self.day + game_hours / 24.0 * DAYS_PER_GAME_DAY).rem_euclid(YEAR);
        }
    }

    pub fn season(&self) -> Season {
        Season::of_day(self.day)
    }

    /// Solar declination in degrees: +23.4 at the June solstice, -23.4 at the December one.
    pub fn declination(&self) -> f32 {
        -23.44 * ((self.day + 10.0) / YEAR * std::f32::consts::TAU).cos()
    }

    /// "12 Dec"
    pub fn date_text(&self) -> String {
        let d = self.day.rem_euclid(YEAR) as u16;
        let m = MONTH_START.iter().rposition(|&s| s <= d).unwrap_or(0);
        format!("{} {}", d - MONTH_START[m] + 1, MONTHS[m])
    }

    /// Mean temperature of the day, °C: a curve through the year from about -2.5 °C in late
    /// January to 18.5 °C in late July (the coast's mild winters, made a little snowier).
    pub fn mean_temperature(&self) -> f32 {
        8.0 - 10.5 * ((self.day - 20.0) / YEAR * std::f32::consts::TAU).cos()
    }

    /// How far into summer the climate is (0 in late January, 1 in late July).
    pub fn warmth(&self) -> f32 {
        0.5 - 0.5 * ((self.day - 20.0) / YEAR * std::f32::consts::TAU).cos()
    }

    /// Puts the season's colours (trees, grass and fields) into the shader environment.
    pub fn apply(&self, env: &mut Env) {
        env.foliage = leaves(self.day);
        env.grass = cyclic(self.day, &GRASS);
        env.field = cyclic(self.day, &FIELDS);
    }
}

/// Leaves on a day of the year: (autumn colours, fallen, fruit trees in blossom, fresh spring green).
fn leaves(day: f32) -> [f32; 4] {
    let day = day.rem_euclid(YEAR);
    // they come out in late April, turn from mid-September to late October and fall in November
    let budding = smoothstep(100.0, 128.0, day);
    let turning = smoothstep(252.0, 292.0, day);
    let falling = smoothstep(292.0, 322.0, day);
    let (autumn, bare) = if day < 200.0 { (0.0, 1.0 - budding) } else { (turning, falling) };
    let blossom = (-((day - 120.0) / 11.0).powi(2)).exp();
    let fresh = if day < 200.0 { budding * (1.0 - smoothstep(150.0, 185.0, day)) } else { 0.0 };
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
const FIELDS: [(f32, [f32; 4]); 9] = [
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

/// Values interpolated smoothly between keyframes (day of the year, value) that go round the year.
/// The keyframes are sorted by day.
pub fn cyclic<const N: usize>(day: f32, frames: &[(f32, [f32; N])]) -> [f32; N] {
    let day = day.rem_euclid(YEAR);
    let n = frames.len();
    // the last keyframe at or before `day` (the one before the first is the last of the year)
    let i = frames.iter().rposition(|f| f.0 <= day).unwrap_or(n - 1);
    let (a, b) = (&frames[i], &frames[(i + 1) % n]);
    let span = (b.0 - a.0).rem_euclid(YEAR).max(1e-3);
    let t = smoothstep(0.0, 1.0, (day - a.0).rem_euclid(YEAR) / span);
    std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * t)
}

/// Today's day of the year (UTC) from the system clock.
fn today() -> f32 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (_, m, d) = civil_from_days((secs / 86_400) as i64);
    MONTH_START[m as usize - 1] as f32 + (d - 1).min(30) as f32 + 0.5
}

/// (year, month 1-12, day 1-31) of a day counted from 1 January 1970 (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400;
    (if m <= 2 { y + 1 } else { y }, m, d)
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
        let mut c = Calendar { day: 0.5, running: false };
        assert_eq!(c.date_text(), "1 Jan");
        c.set_date(12, 24);
        assert_eq!(c.date_text(), "24 Dec");
        assert_eq!(c.season(), Season::Winter);
        c.set_date(3, 1);
        assert_eq!((c.date_text().as_str(), c.season()), ("1 Mar", Season::Spring));
        for s in Season::ALL {
            c.hold(Some(s));
            assert_eq!(c.season(), s);
        }
    }

    #[test]
    fn the_sun_and_the_climate_follow_the_year() {
        let at = |m, d| {
            let mut c = Calendar { day: 0.0, running: true };
            c.set_date(m, d);
            c
        };
        assert!((at(6, 21).declination() - 23.44).abs() < 0.1);
        assert!((at(12, 21).declination() + 23.44).abs() < 0.1);
        assert!(at(9, 22).declination().abs() < 1.5);
        assert!(at(1, 20).mean_temperature() < -2.0 && at(7, 20).mean_temperature() > 18.0);
    }

    #[test]
    fn the_year_runs_only_when_not_held() {
        let mut c = Calendar { day: 364.0, running: true };
        c.advance(24.0);
        assert!((c.day - (364.0 + DAYS_PER_GAME_DAY - YEAR)).abs() < 1e-3);
        c.hold(Some(Season::Summer));
        let d = c.day;
        c.advance(48.0);
        assert_eq!(c.day, d);
    }

    #[test]
    fn keyframes_go_round_the_year() {
        let f = [(100.0, [1.0]), (300.0, [3.0])];
        assert_eq!(cyclic(100.0, &f), [1.0]);
        assert_eq!(cyclic(200.0, &f), [2.0]);
        // from 300 round the new year to 100 (165 days): halfway is day 17.5
        assert!((cyclic(17.5, &f)[0] - 2.0).abs() < 1e-4);
        assert!(cyclic(350.0, &f)[0] > 2.0 && cyclic(50.0, &f)[0] < 2.0);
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
