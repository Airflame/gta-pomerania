//! The people out walking around the player: they appear on the walkways out of sight, more of
//! them by day, in good weather and in busy places, and are taken away again far behind.
//!
//! - `pedestrian`: one of them, walking, waiting, jumping aside or knocked down
//! - `route`: their way over the network of walkways
//! - `danger`: what the vehicles around mean to them
//! - `looks`: the colours of their clothes, skin and hair
//! - `drawing`: drawing them, near and far, and their shadows

mod danger;
mod drawing;
mod looks;
mod pedestrian;
mod route;
#[cfg(test)]
mod tests;

use super::on_foot::PERSON_RADIUS;
use super::person::CrowdModel;
use super::spawn_area::SpawnArea;
use super::{Game, SAME_LEVEL};
use crate::environment::daynight::HOURS_PER_DAY;
use crate::render::{to_3d, Renderer};
use crate::world::perp;
use danger::{contact, danger, Danger, Hazard};
use looks::LOOKS;
use macroquad::prelude::*;
use pedestrian::{Pedestrian, RADIUS};

/// People walk this far around the player, m (or as far as the render distance, if nearer); past
/// it by this share they are taken away.
const REACH: f32 = 300.0;
const DESPAWN_MARGIN: f32 = 0.15;
/// There are at most this many.
const MAX_PEDESTRIANS: f32 = 260.0;
/// New ones appear out of the camera's view this far from the player at least, or beyond the
/// second distance, m; so many tries a frame.
const SPAWN_MIN_DISTANCE: f32 = 25.0;
const SPAWN_IN_VIEW_DISTANCE: f32 = 220.0;
const SPAWN_TRIES: usize = 4;
/// At the start and after a teleport the streets are filled at once, in view too: so many tries a
/// frame, from this near, m.
const FILL_TRIES: usize = 40;
const FILL_MIN_DISTANCE: f32 = 6.0;
/// With this many times too many of them (at nightfall, in the rain), those out of view leave.
const SURPLUS: f32 = 1.15;
/// The share of people out at these hours of the day, blending in between.
const OUT_BY_HOUR: [(f32, f32); 9] = [(0.0, 0.14), (4.0, 0.05), (7.0, 0.5), (10.0, 0.9), (13.0, 1.0), (18.0, 1.0), (21.0, 0.6), (23.0, 0.25), (HOURS_PER_DAY, 0.14)];
/// Rain and snow at their hardest keep this share of them at home.
const KEPT_IN_BY_RAIN: f32 = 0.65;
/// Two people are kept this far apart, m, stepping aside at this speed, m/s.
const PERSONAL_SPACE: f32 = 0.7;
const STEP_ASIDE_SPEED: f32 = 0.8;
/// Vehicles further than this from where people walk are no hazard to them, m.
const HAZARD_MARGIN: f32 = 100.0;
/// People stop for a train or a closed crossing this far ahead of them, this far to the sides, m.
const TRAIN_STOPPING_DISTANCE: f32 = 4.0;
const TRAIN_SIDEWAYS: f32 = 3.0;

pub struct Pedestrians {
    list: Vec<Pedestrian>,
    area: SpawnArea,
    /// the streets are still being filled after a start or a teleport
    filling: bool,
    crowd: CrowdModel,
}

impl Pedestrians {
    pub fn new(renderer: &Renderer) -> Pedestrians {
        Pedestrians { list: Vec::new(), area: SpawnArea::default(), filling: false, crowd: CrowdModel::new(renderer, &LOOKS) }
    }

    /// Takes everyone away and fills the streets again at once, as at the start.
    pub fn refill(&mut self) {
        self.list.clear();
        self.area = SpawnArea::default();
        self.filling = true;
    }

    /// The people (where they are, and how high) that cars stop for: not those knocked down, who
    /// would hold up the traffic.
    pub fn standing(&self) -> impl Iterator<Item = (Vec2, f32)> {
        self.list.iter().filter(|person| !person.is_down()).map(|person| (person.position, person.y))
    }
}

/// The share of people out at `hour` in this much rain or snow (0..1).
fn share_out(hour: f32, precipitation: f32) -> f32 {
    let later = OUT_BY_HOUR.iter().position(|(limit, _)| hour < *limit).unwrap_or(OUT_BY_HOUR.len() - 1).max(1);
    let ((start, from), (end, to)) = (OUT_BY_HOUR[later - 1], OUT_BY_HOUR[later]);
    (from + (to - from) * ((hour - start) / (end - start)).clamp(0.0, 1.0)) * (1.0 - KEPT_IN_BY_RAIN * precipitation)
}

/// Does one of the `obstacles` (the trains and closed crossings: points and heights) stand just
/// ahead of `person` walking along `way_ahead`?
fn train_ahead(obstacles: &[(Vec2, f32)], person: &Pedestrian, way_ahead: Vec2) -> bool {
    obstacles.iter().any(|(point, y)| {
        let offset = *point - person.position;
        let along = offset.dot(way_ahead);
        (y - person.y).abs() < SAME_LEVEL && along > 0.0 && along < TRAIN_STOPPING_DISTANCE && offset.perp_dot(way_ahead).abs() < TRAIN_SIDEWAYS
    })
}

impl Game {
    /// One step of everyone out walking, `dt` seconds long.
    pub(super) fn update_pedestrians(&mut self, dt: f32) {
        let (player, _) = self.player_pose();
        let reach = REACH.min(self.settings.render_distance);
        let near = |point: Vec2| point.distance(player) < reach + HAZARD_MARGIN;
        let hazards: Vec<Hazard> = self.vehicles.iter().filter(|vehicle| near(vehicle.position)).filter_map(Hazard::of).collect();
        let mut trains = self.train_obstacles();
        trains.retain(|(point, _)| near(*point));
        let on_foot = self.on_foot.as_ref().filter(|_| self.inside.is_none()).map(|person| (person.position, person.y));
        for person in &mut self.pedestrians.list {
            let way_ahead = person.way_ahead();
            let mut threat = danger(&hazards, person.position, person.y, way_ahead);
            if threat == Danger::None && train_ahead(&trains, person, way_ahead) {
                threat = Danger::Wait;
            }
            person.update(dt, &self.world, threat);
            if person.is_down() {
                continue;
            }
            let (push, knocked) = contact(&hazards, person.position, person.y);
            person.position += push;
            if let Some(velocity) = knocked {
                person.knock_down(velocity);
            }
            // the player walks people aside
            if let Some((position, y)) = on_foot {
                let offset = person.position - position;
                let distance = offset.length();
                if distance < PERSON_RADIUS + RADIUS && distance > 1e-3 && (y - person.y).abs() < SAME_LEVEL {
                    person.position = position + offset / distance * (PERSON_RADIUS + RADIUS);
                }
            }
        }
        self.keep_people_apart(dt);
        self.manage_pedestrians(player, reach);
    }

    /// People who come too close step aside for each other.
    fn keep_people_apart(&mut self, dt: f32) {
        let list = &mut self.pedestrians.list;
        for first in 0..list.len() {
            for second in (first + 1)..list.len() {
                let offset = list[first].position - list[second].position;
                let distance = offset.length();
                if distance > PERSONAL_SPACE || distance < 1e-3 || list[first].is_down() || list[second].is_down() {
                    continue;
                }
                // (and round each other, so that those meeting head-on get past)
                let away = offset / distance;
                let aside = (away - perp(away)) * (STEP_ASIDE_SPEED * dt);
                list[first].position += aside;
                list[second].position -= aside;
            }
        }
    }

    /// Takes away the people far from the player, and those too many; and puts new ones on the
    /// walkways within `reach`.
    fn manage_pedestrians(&mut self, player: Vec2, reach: f32) {
        let renderer = &self.renderer;
        let unseen = |person: &Pedestrian| person.position.distance(player) > SPAWN_MIN_DISTANCE && !renderer.in_view(to_3d(person.position, person.y));
        let people = &mut self.pedestrians;
        // (each walkway is two edges, one each way)
        people.filling |= people.area.update(&self.world.walkways, player, reach, |walkway| walkway.crowd * 0.5);
        let target = (people.area.total() * share_out(self.time_of_day, self.weather.precipitation)).min(MAX_PEDESTRIANS);
        let mut surplus = people.list.len() as f32 - target * SURPLUS;
        people.list.retain(|person| {
            let leaves = person.position.distance(player) > reach * (1.0 + DESPAWN_MARGIN) || ((person.lost || surplus > 0.0) && unseen(person));
            surplus -= leaves as i32 as f32;
            !leaves
        });
        let filling = people.filling;
        for _ in 0..if filling { FILL_TRIES } else { SPAWN_TRIES } {
            if people.list.len() >= target as usize {
                people.filling = false;
                break;
            }
            let Some(person) = people.area.pick(&self.world.walkways).and_then(|place| Pedestrian::at(&self.world, place)) else { continue };
            let distance = person.position.distance(player);
            if distance > SPAWN_IN_VIEW_DISTANCE || unseen(&person) || (filling && distance > FILL_MIN_DISTANCE) {
                people.list.push(person);
            }
        }
    }
}
