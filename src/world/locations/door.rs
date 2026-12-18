//! The doors between the world and a location. A door is closed on both sides (a wall to walk
//! into); walking into it takes the player through, from its threshold on one side to the same
//! place on its threshold on the other. The two thresholds also place the location on the map:
//! a point in the location lies where it would if the location stood behind the door it was
//! entered by.

use macroquad::math::Vec2;

/// Someone walking into a door goes through when they are at most this far beyond touching it,
/// m, and not past it by more than this (pushed back through it by a wall nearby), m...
const DOOR_REACH: f32 = 0.15;
const PAST_TOLERANCE: f32 = 0.1;
/// ...walking towards it at this speed at least, m/s, at most this far above or below its
/// threshold, m.
const MIN_PUSH_SPEED: f32 = 0.5;
const SAME_LEVEL: f32 = 1.5;
/// On the other side they come out this far clear of the door, m.
const STEP_THROUGH: f32 = 0.15;

/// One side of a door: the line its leaves close along, in the coordinates of the world or of a
/// location.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threshold {
    /// the middle of the line, and the way out of the location through it (unit, horizontal)
    pub centre: Vec2,
    pub out: Vec2,
    /// half the width of the doorway, m
    pub half_width: f32,
    /// the height of the floor in it, m (absolute)
    pub floor: f32,
}

impl Threshold {
    /// Along the door (x, along `out.perp()`) and out of it (y).
    fn local(&self, point: Vec2) -> Vec2 {
        let offset = point - self.centre;
        Vec2::new(offset.dot(self.out.perp()), offset.dot(self.out))
    }

    fn point(&self, local: Vec2) -> Vec2 {
        self.centre + self.out.perp() * local.x + self.out * local.y
    }

    /// Is someone `radius` wide at `position` and height `y`, walking at `velocity`, going through
    /// the door from its `side` (1: from outside the location, going in; -1: from inside, going
    /// out)?
    fn walked_through(&self, position: Vec2, y: f32, radius: f32, velocity: Vec2, side: f32) -> bool {
        let local = self.local(position);
        let in_front = local.y * side;
        local.x.abs() <= self.half_width && in_front > -PAST_TOLERANCE && in_front < radius + DOOR_REACH && velocity.dot(self.out) * -side > MIN_PUSH_SPEED && (y - self.floor).abs() < SAME_LEVEL
    }

    /// Where someone `radius` wide, `along` the door from its middle, comes out on its `side`
    /// (as in `walked_through`).
    fn come_out(&self, along: f32, radius: f32, side: f32) -> Vec2 {
        let room = (self.half_width - radius).max(0.0);
        self.point(Vec2::new(along.clamp(-room, room), side * (radius + STEP_THROUGH)))
    }
}

/// A door between the world and a location.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    /// in the world, outside the building
    pub outside: Threshold,
    /// in the location
    pub inside: Threshold,
}

/// Someone who has gone through a door: where they come out, which way they face, and the floor
/// there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    pub position: Vec2,
    pub heading: f32,
    pub floor: f32,
}

/// The heading of a direction (see `vehicle::forward`).
fn heading_of(direction: Vec2) -> f32 {
    direction.y.atan2(direction.x)
}

impl Door {
    /// A point in the world in the location's coordinates.
    pub fn in_location(&self, point: Vec2) -> Vec2 {
        self.inside.point(self.outside.local(point))
    }

    /// A point in the location in the world's coordinates.
    pub fn in_world(&self, point: Vec2) -> Vec2 {
        self.outside.point(self.inside.local(point))
    }

    /// A heading in the world as it is in the location.
    pub fn heading_in_location(&self, heading: f32) -> f32 {
        heading + heading_of(self.inside.out) - heading_of(self.outside.out)
    }

    /// A heading in the location as it is in the world.
    pub fn heading_in_world(&self, heading: f32) -> f32 {
        heading + heading_of(self.outside.out) - heading_of(self.inside.out)
    }

    /// Someone in the world going in through the door (see `Threshold::walked_through`).
    pub fn enter(&self, position: Vec2, y: f32, heading: f32, radius: f32, velocity: Vec2) -> Option<Passage> {
        self.outside.walked_through(position, y, radius, velocity, 1.0).then(|| Passage {
            position: self.inside.come_out(self.outside.local(position).x, radius, -1.0),
            heading: self.heading_in_location(heading),
            floor: self.inside.floor,
        })
    }

    /// Someone in the location going out through the door.
    pub fn leave(&self, position: Vec2, y: f32, heading: f32, radius: f32, velocity: Vec2) -> Option<Passage> {
        self.inside.walked_through(position, y, radius, velocity, -1.0).then(|| Passage {
            position: self.outside.come_out(self.inside.local(position).x, radius, 1.0),
            heading: self.heading_in_world(heading),
            floor: self.outside.floor,
        })
    }

    /// The distance from `point` in the world to the door.
    pub fn distance(&self, point: Vec2) -> f32 {
        point.distance(self.outside.centre)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    /// A door in the world at (10, 0) facing east (out: +x), into a location where it stands at
    /// the origin facing north (out: -y), its floor 2 m higher.
    fn door() -> Door {
        let outside = Threshold { centre: Vec2::new(10.0, 0.0), out: Vec2::X, half_width: 2.0, floor: 5.0 };
        let inside = Threshold { centre: Vec2::ZERO, out: Vec2::NEG_Y, half_width: 2.0, floor: 7.0 };
        Door { outside, inside }
    }

    #[test]
    fn walking_into_the_door_goes_through_it() {
        let door = door();
        let radius = 0.35;
        // standing against the door outside, walking west into it
        let against = Vec2::new(10.0 + radius, 0.5);
        let passage = door.enter(against, 5.0, std::f32::consts::PI, radius, Vec2::new(-1.0, 0.0)).expect("goes in");
        // in the location: half a metre beyond the door, inside (+y), and facing in (south, +y)
        assert!(passage.position.distance(Vec2::new(0.5, radius + STEP_THROUGH)) < 1e-4, "{}", passage.position);
        assert!((passage.heading.rem_euclid(std::f32::consts::TAU) - FRAC_PI_2).abs() < 1e-4, "{}", passage.heading);
        assert_eq!(passage.floor, 7.0);
        // and back out the same way
        let back = door.leave(passage.position - Vec2::new(0.0, STEP_THROUGH), 7.0, -FRAC_PI_2, radius, Vec2::new(0.0, -1.0)).expect("goes out");
        assert!(back.position.distance(Vec2::new(10.0 + radius + STEP_THROUGH, 0.5)) < 1e-4, "{}", back.position);
        assert!((back.heading.rem_euclid(std::f32::consts::TAU)).abs() < 1e-4, "{}", back.heading);
    }

    #[test]
    fn only_walking_into_it_goes_through() {
        let door = door();
        let against = Vec2::new(10.4, 0.0);
        assert!(door.enter(against, 5.0, 0.0, 0.35, Vec2::new(1.0, 0.0)).is_none(), "walking away");
        assert!(door.enter(against, 5.0, 0.0, 0.35, Vec2::new(0.0, 1.0)).is_none(), "walking along it");
        assert!(door.enter(Vec2::new(11.0, 0.0), 5.0, 0.0, 0.35, Vec2::new(-1.0, 0.0)).is_none(), "not there yet");
        assert!(door.enter(Vec2::new(10.4, 2.5), 5.0, 0.0, 0.35, Vec2::new(-1.0, 0.0)).is_none(), "beside it");
        assert!(door.enter(against, 9.0, 0.0, 0.35, Vec2::new(-1.0, 0.0)).is_none(), "on the floor above");
        assert!(door.leave(Vec2::new(0.0, 0.4), 7.0, 0.0, 0.35, Vec2::new(0.0, 1.0)).is_none(), "walking further in");
    }

    #[test]
    fn the_location_stands_behind_its_door_on_the_map() {
        let door = door();
        let inside = Vec2::new(1.0, 3.0);
        let world = door.in_world(inside);
        // 3 m in from the door (west of it), 1 m along it (south)
        assert!(world.distance(Vec2::new(7.0, 1.0)) < 1e-4, "{world}");
        assert!(door.in_location(world).distance(inside) < 1e-4);
        assert!((door.heading_in_world(FRAC_PI_2) - std::f32::consts::PI).abs() < 1e-4);
    }
}
