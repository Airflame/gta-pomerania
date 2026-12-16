//! Walkways from a platform down to the ground: stairs as mapped (see `underpass`), and for the
//! platforms high above the ground with none mapped, a made-up ramp from one end of the platform,
//! in line with it, or stairs where a ramp would run into a track or a building.

use super::graph::{Gauge, TrackGraph};
use super::platform::{Platform, PLATFORM_EDGE_CLEARANCE};
use super::stations::{StationBuilding, STATION_BUILDING_HALF_LENGTH, STATION_BUILDING_HALF_WIDTH};
use super::STANDING_DEPTH;
use crate::terrain::height;
use crate::world::areas::Site;
use crate::world::perp;
use macroquad::math::Vec2;
use std::collections::HashSet;

/// Platforms whose top stands more than this above the ground at their end get a way up, m.
const MIN_RISE: f32 = 1.0;
/// The walkway's surface meets the ground this far above it: where a person standing on the
/// ground is drawn, m.
const FOOT_LIFT: f32 = STANDING_DEPTH;
/// How steep a ramp and stairs are (rise over run), tried in this order.
const RAMP_GRADIENT: f32 = 0.125;
const STAIRS_GRADIENT: f32 = 0.6;
/// The walkway's half width at most, and at least (narrower platform ends get none), m.
const MAX_HALF_WIDTH: f32 = 1.5;
const MIN_HALF_WIDTH: f32 = 0.8;
/// The walkway keeps this much narrower than the platform's end on each side, m.
const SIDE_INSET: f32 = 0.25;
/// The platform's end is measured this far in from its tip, m.
const END_INSET: f32 = 0.5;
/// The walkway's footprint is tested for tracks and buildings at points this far apart, m.
const TEST_SPACING: f32 = 2.0;
/// Rounds of working out where the foot lands (its length depends on the ground there).
const FOOT_ROUNDS: usize = 3;
/// A walkway beside a platform begins with a level landing this long over the platform, so that
/// it meets the platform across its whole width where the platform's edge runs slanting to it, m.
pub(super) const LANDING: f32 = 1.0;

/// A straight walkway from a platform down to the ground: a ramp or stairs.
#[derive(Clone, Debug)]
pub struct Ramp {
    /// the middle of its top end, at the platform
    pub top: Vec2,
    /// the middle of its foot, on the ground
    pub foot: Vec2,
    pub half_width: f32,
    /// the heights of its surface at the top and the foot, m
    pub top_height: f32,
    pub foot_height: f32,
    /// built as a flight of steps rather than a slope
    pub stairs: bool,
    /// sunk into the platform (a stairwell down to an underpass) rather than beside it
    pub sunken: bool,
    /// the length of the level landing before `top`, over the platform, m
    pub landing: f32,
}

impl Ramp {
    /// The unit direction from the top down to the foot.
    pub fn direction(&self) -> Vec2 {
        (self.foot - self.top).normalize_or_zero()
    }

    pub fn length(&self) -> f32 {
        self.top.distance(self.foot)
    }

    /// The height of its surface at `point`, if `point` is on it.
    pub fn surface_at(&self, point: Vec2) -> Option<f32> {
        let direction = self.direction();
        let offset = point - self.top;
        let along = offset.dot(direction);
        let length = self.length();
        if along < -self.landing || along > length || offset.perp_dot(direction).abs() > self.half_width {
            return None;
        }
        Some(self.top_height + (self.foot_height - self.top_height) * (along.max(0.0) / length))
    }

    /// The corners of its footprint (without the landing): top left, top right, foot right, foot
    /// left.
    pub fn corners(&self) -> [Vec2; 4] {
        let side = perp(self.direction()) * self.half_width;
        [self.top - side, self.top + side, self.foot + side, self.foot - side]
    }
}

/// A way up onto each platform that needs one and has no stairs mapped (those in `mapped`): a
/// ramp at whichever end it fits (the lower end first), else stairs.
pub(super) fn ramps(platforms: &[Platform], mapped: &HashSet<usize>, graph: &TrackGraph, site: &Site, buildings: &[StationBuilding]) -> Vec<Ramp> {
    platforms
        .iter()
        .enumerate()
        .filter(|(index, _)| !mapped.contains(index))
        .filter_map(|(_, platform)| {
            let mut ends: Vec<Ramp> = [true, false].into_iter().filter_map(|first| end_ramp(platform, first, RAMP_GRADIENT)).collect();
            ends.sort_by(|ramp_a, ramp_b| ramp_a.length().total_cmp(&ramp_b.length()));
            if ends.is_empty() {
                return None;
            }
            let stairs = [true, false].into_iter().filter_map(|first| end_ramp(platform, first, STAIRS_GRADIENT));
            ends.into_iter().chain(stairs).find(|ramp| clear(ramp, graph, site, buildings))
        })
        .collect()
}

/// A walkway this steep from the platform's first or last end, in line with it, if the platform
/// stands high enough there to need one and is wide enough there to have one.
fn end_ramp(platform: &Platform, first: bool, gradient: f32) -> Option<Ramp> {
    let (along, direction) = if first { (END_INSET, -platform.axis) } else { (platform.length - END_INSET, platform.axis) };
    let (middle, section_half_width) = platform.cross_section(along)?;
    let half_width = (section_half_width - SIDE_INSET).min(MAX_HALF_WIDTH);
    if half_width < MIN_HALF_WIDTH {
        return None;
    }
    let top = middle + direction * END_INSET;
    let top_height = platform.top_at(top);
    if top_height - height(top) < MIN_RISE {
        return None;
    }
    let mut foot = top;
    for _ in 0..FOOT_ROUNDS {
        let rise = (top_height - height(foot) - FOOT_LIFT).max(0.0);
        foot = top + direction * (rise / gradient);
    }
    Some(Ramp { top, foot, half_width, top_height, foot_height: height(foot) + FOOT_LIFT, stairs: gradient > RAMP_GRADIENT, sunken: false, landing: LANDING })
}

/// Does the walkway keep clear of every track, building (the made-up station buildings too)
/// and water?
fn clear(ramp: &Ramp, graph: &TrackGraph, site: &Site, buildings: &[StationBuilding]) -> bool {
    let in_station_building = |point: Vec2| {
        buildings.iter().any(|building| {
            let offset = point - building.centre;
            offset.dot(building.axis).abs() < STATION_BUILDING_HALF_LENGTH && offset.perp_dot(building.axis).abs() < STATION_BUILDING_HALF_WIDTH
        })
    };
    let direction = ramp.direction();
    let across = perp(direction);
    let length = ramp.length();
    let steps = (length / TEST_SPACING).ceil().max(1.0) as usize;
    let reach = ramp.half_width + PLATFORM_EDGE_CLEARANCE;
    (0..=steps).all(|step| {
        let middle = ramp.top + direction * (length * step as f32 / steps as f32);
        let near_track = [Gauge::Standard, Gauge::Narrow].into_iter().any(|gauge| graph.nearest_track(middle, reach, gauge).is_some());
        let blocked = [-1.0, 0.0, 1.0].into_iter().any(|side| {
            let point = middle + across * (side * ramp.half_width);
            site.in_building(point) || site.in_water(point) || in_station_building(point)
        });
        !near_track && !blocked
    })
}
