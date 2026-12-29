//! Trains: the consists of the services, their models, and running them along their routes.
//!
//! - `layout`: the inside of the cars in plan, for their models and for walking about in them
//! - `consist`: the kinds of car and what each service's trains are made of
//! - `dispatch`: who holds which stretch of line
//! - `running`: a train running its service (and the player riding or driving it)
//! - `pose`: where the cars of a train are
//! - `models`: the cars' models and lamps
//! - `tests`

mod consist;
mod dispatch;
pub mod layout;
mod models;
mod pose;
mod running;
#[cfg(test)]
mod tests;

pub use consist::{CarKind, Consist};
pub use models::{Lamps, TrainModels};
pub use pose::{car_poses, CarPose};
pub use running::{Rider, Train, TrainState, OFF_MAP_TIME};

use crate::world::railway::{Railway, Service};
use dispatch::Dispatch;
use serde::{Deserialize, Serialize};

/// Every train on the network, and who holds which stretch of line. (A saved game keeps them; they
/// fit only the railway they ran on, see `Railway::fingerprint`.)
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Trains {
    pub trains: Vec<Train>,
    dispatch: Dispatch,
}

/// To spread a service's trains out, each starts later by its share of the time a train takes
/// to go round, reckoned at this average speed, m/s, with this long at each stop, s.
const PLANNING_SPEED: f32 = 28.0;
const PLANNING_DWELL: f32 = 25.0;
/// Before the game starts, the trains run this long after the last of them has set off, s, in
/// steps of this length, s.
const WARM_UP_EXTRA: f32 = 900.0;
const WARM_UP_STEP: f32 = 1.0;
/// The longest warm-up, s.
const MAX_WARM_UP: f32 = 3.0 * 3600.0;

impl Trains {
    /// The trains of every service, spread out along their routes as if they had been running
    /// for a while.
    pub fn new(railway: &Railway) -> Trains {
        let mut trains = Trains::default();
        let mut latest_start: f32 = 0.0;
        for service in &railway.services {
            let consist = service.spec.consist;
            let routes = service.routes.map(|route| &railway.routes[route]);
            let round_trip: f32 = routes.iter().map(|route| route.path.length() / PLANNING_SPEED + route.stops.len() as f32 * PLANNING_DWELL).sum::<f32>()
                + routes.iter().filter(|route| route.ends_off_map).count() as f32 * OFF_MAP_TIME;
            // the shares of a service's trains (see `Service`) are spread out together
            let shares: Vec<&Service> = railway.services.iter().filter(|share| std::ptr::eq(share.spec, service.spec)).collect();
            let share = shares.iter().position(|share| share.routes == service.routes).unwrap_or(0);
            // half go one way, half the other
            let per_direction = service.spec.trains.div_ceil(2).max(1);
            for train in 0..service.trains {
                let number = train * shares.len() + share;
                let delay = (number / 2) as f32 * round_trip / per_direction as f32;
                latest_start = latest_start.max(delay);
                trains.trains.push(Train::new(service.routes[(train + share) % 2], consist.cars(), consist.length(), consist.performance(), delay));
            }
        }
        let warm_up = (latest_start + WARM_UP_EXTRA).min(MAX_WARM_UP);
        let mut elapsed = 0.0;
        while elapsed < warm_up {
            trains.update(railway, WARM_UP_STEP);
            elapsed += WARM_UP_STEP;
        }
        trains
    }

    pub fn update(&mut self, railway: &Railway, dt: f32) {
        for (index, train) in self.trains.iter_mut().enumerate() {
            train.update(index, railway, &mut self.dispatch, dt);
        }
    }

    /// The poses of the cars of train `index`.
    pub fn poses(&self, railway: &Railway, index: usize) -> Vec<CarPose> {
        let train = &self.trains[index];
        car_poses(train, &railway.routes[train.route].path)
    }
}
