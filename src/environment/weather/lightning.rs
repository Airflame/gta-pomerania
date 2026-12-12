//! Lightning: strikes now and then in a thunderstorm, each a flash (a stroke and two return
//! strokes) and a bolt in the sky.

use super::Weather;
use std::f32::consts::TAU;

/// Lightning strikes when the storminess is above this...
const LIGHTNING_MIN_STORMINESS: f32 = 0.4;
/// ...every so many real seconds (at full storminess).
const STRIKE_INTERVAL: (f32, f32) = (2.5, 11.0);
/// The first strike of a storm comes after this many seconds.
pub(super) const FIRST_STRIKE: f32 = 3.0;
/// The bolt's random seed is picked up to this (it shapes the bolt in the sky shader).
const BOLT_SEED_RANGE: f32 = 100.0;
/// A flash: a stroke and two return strokes (seconds after the strike, brightness), each dying
/// away at this rate per second.
const FLASH_STROKES: [(f32, f32); 3] = [(0.0, 1.0), (0.11, 0.55), (0.24, 0.8)];
const FLASH_DECAY: f32 = 16.0;
/// The bolt shows in the sky for this long after a strike, s, up to this brightness.
const BOLT_SECONDS: f32 = 0.35;
const MAX_BOLT_BRIGHTNESS: f32 = 1.5;
/// Seconds since the last strike at the start: long ago, so no flash.
pub(super) const LONG_AGO: f32 = 100.0;

impl Weather {
    /// Strikes now and then in a thunderstorm.
    pub(super) fn update_lightning(&mut self, real_seconds: f32) {
        self.since_strike += real_seconds;
        if self.storminess > LIGHTNING_MIN_STORMINESS {
            self.next_strike -= real_seconds * self.storminess;
            if self.next_strike <= 0.0 {
                self.since_strike = 0.0;
                self.bolt_azimuth = self.random.next_fraction() * TAU;
                self.bolt_seed = self.random.next_fraction() * BOLT_SEED_RANGE;
                self.next_strike = self.random.in_range(STRIKE_INTERVAL);
            }
        }
    }

    /// Brightness of the lightning flash now: a stroke and two return strokes, each dying away fast.
    pub fn flash(&self) -> f32 {
        let since = self.since_strike;
        FLASH_STROKES
            .iter()
            .map(|&(start, brightness)| if since >= start { brightness * (-(since - start) * FLASH_DECAY).exp() } else { 0.0 })
            .sum()
    }

    /// Brightness of the bolt in the sky now (it shows only just after a strike).
    pub(super) fn bolt(&self) -> f32 {
        if self.since_strike < BOLT_SECONDS { self.flash().min(MAX_BOLT_BRIGHTNESS) } else { 0.0 }
    }
}
