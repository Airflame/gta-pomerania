//! Cars in the water: driven down a beach or a bank they roll on along the bed (see
//! `Vehicle::follow_ground`), dragged by the water the deeper they are in it, and sink slowly
//! where it is deeper than they are tall. Deep enough, the water drowns the engine for good.

use crate::vehicle::Vehicle;
use crate::water;

/// The water slows a car by this much per second for each metre it stands in, as a share of its
/// speed (1/(m·s)).
const WATER_DRAG: f32 = 1.6;
/// Water this deep over the wheels drowns the engine, m.
const FLOOD_DEPTH: f32 = 0.7;
/// A car sinks through the water no faster than this, m/s.
const SINK_SPEED: f32 = 0.6;

impl Vehicle {
    /// The water's hold on a car over a step `dt` seconds long: the drag, the slow sinking and
    /// the drowned engine. Returns whether the engine drowned in this step.
    pub fn wade(&mut self, dt: f32) -> bool {
        let Some(surface) = water::still_surface(self.position) else { return false };
        let depth = surface - self.y;
        if depth <= 0.0 {
            return false;
        }
        self.velocity *= (-WATER_DRAG * depth * dt).exp();
        self.vertical_speed = self.vertical_speed.max(-SINK_SPEED);
        let drowned = depth > FLOOD_DEPTH && !self.flooded;
        if drowned {
            self.flooded = true;
        }
        drowned
    }
}
