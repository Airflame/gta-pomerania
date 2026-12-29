//! What the trains are made of: the kinds of car, their sizes, and the consists of the services
//! with their performance.

use serde::{Deserialize, Serialize};

/// A kind of railway car. Cars with a cab have it at their front (+x in the model).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CarKind {
    /// the end car of an electric multiple unit, with a cab and a pantograph
    ElectricCab,
    /// a middle car of an electric multiple unit
    ElectricMiddle,
    /// the end car of a diesel multiple unit, with a cab and the engine's exhaust on the roof
    DieselCab,
    /// the end car of a high-speed trainset, with a cab in its long nose
    ExpressCab,
    /// a middle car of a high-speed trainset
    ExpressMiddle,
    /// the narrow-gauge diesel locomotive
    NarrowLocomotive,
    /// a narrow-gauge carriage with open sides
    NarrowCarriage,
}

/// The size of a kind of car, m.
#[derive(Clone, Copy, Debug)]
pub struct CarSpec {
    pub length: f32,
    pub width: f32,
    /// the roof's height above the rails
    pub height: f32,
    /// the bogies' centres stand this far either side of the middle
    pub bogie_offset: f32,
}

impl CarKind {
    /// Every kind, in the order of the train models.
    pub const ALL: [CarKind; 7] =
        [CarKind::ElectricCab, CarKind::ElectricMiddle, CarKind::DieselCab, CarKind::ExpressCab, CarKind::ExpressMiddle, CarKind::NarrowLocomotive, CarKind::NarrowCarriage];

    pub fn spec(self) -> CarSpec {
        let spec = |length, width, height, bogie_offset| CarSpec { length, width, height, bogie_offset };
        match self {
            CarKind::ElectricCab => spec(22.0, 2.9, 4.04, 7.5),
            CarKind::ElectricMiddle => spec(19.0, 2.9, 4.04, 6.7),
            CarKind::DieselCab => spec(22.0, 2.9, 4.04, 7.5),
            CarKind::ExpressCab => spec(26.0, 2.9, 4.04, 8.4),
            CarKind::ExpressMiddle => spec(24.5, 2.9, 4.04, 8.8),
            CarKind::NarrowLocomotive => spec(10.0, 2.5, 3.4, 3.0),
            CarKind::NarrowCarriage => spec(10.5, 2.4, 3.2, 3.2),
        }
    }

    /// Position in `ALL`.
    pub fn index(self) -> usize {
        CarKind::ALL.iter().position(|kind| *kind == self).unwrap()
    }

    /// Has it a cab (and so head and tail lamps) at its front?
    pub fn has_cab(self) -> bool {
        matches!(self, CarKind::ElectricCab | CarKind::DieselCab | CarKind::ExpressCab | CarKind::NarrowLocomotive)
    }
}

/// A car in a train, front to back: its kind, and whether it is turned round (its cab at the back).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Car {
    pub kind: CarKind,
    pub reversed: bool,
}

/// The cars are coupled this far apart, m.
pub const COUPLING_GAP: f32 = 0.8;

/// What a service's trains are made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Consist {
    /// an electric multiple unit of this many cars (Polregio)
    Electric(u8),
    /// a two-car diesel multiple unit (Polregio, on the lines without wires)
    Diesel,
    /// a high-speed trainset (PKP Intercity)
    Intercity,
    /// the narrow-gauge tourist train: a diesel locomotive and two carriages
    NarrowGauge,
}

/// Top speed (m/s), acceleration and braking (m/s²) of a consist.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Performance {
    pub max_speed: f32,
    pub acceleration: f32,
    pub braking: f32,
}

/// The middle cars of an Intercity trainset, and the carriages behind the narrow-gauge locomotive.
const INTERCITY_MIDDLE_CARS: usize = 3;
const NARROW_GAUGE_CARRIAGES: usize = 2;

impl Consist {
    /// The cars, front to back.
    pub fn cars(self) -> Vec<Car> {
        let car = |kind, reversed| Car { kind, reversed };
        // a cab at either end, `count` cars between them
        let unit = |cab, middle, count| {
            let mut cars = vec![car(cab, false)];
            cars.extend(std::iter::repeat_n(car(middle, false), count));
            cars.push(car(cab, true));
            cars
        };
        match self {
            Consist::Electric(count) => unit(CarKind::ElectricCab, CarKind::ElectricMiddle, (count as usize).saturating_sub(2)),
            Consist::Diesel => unit(CarKind::DieselCab, CarKind::DieselCab, 0),
            Consist::Intercity => unit(CarKind::ExpressCab, CarKind::ExpressMiddle, INTERCITY_MIDDLE_CARS),
            Consist::NarrowGauge => std::iter::once(car(CarKind::NarrowLocomotive, false)).chain(std::iter::repeat_n(car(CarKind::NarrowCarriage, false), NARROW_GAUGE_CARRIAGES)).collect(),
        }
    }

    /// The train's length from the front of the first car to the back of the last, m.
    pub fn length(self) -> f32 {
        let cars = self.cars();
        cars.iter().map(|car| car.kind.spec().length).sum::<f32>() + COUPLING_GAP * cars.len().saturating_sub(1) as f32
    }

    pub fn performance(self) -> Performance {
        let performance = |max_speed, acceleration, braking| Performance { max_speed, acceleration, braking };
        match self {
            // 180 km/h, 160 km/h, 200 km/h and 50 km/h
            Consist::Electric(_) => performance(50.0, 1.3, 1.2),
            Consist::Diesel => performance(44.4, 1.1, 1.1),
            Consist::Intercity => performance(55.6, 1.0, 1.1),
            Consist::NarrowGauge => performance(13.9, 0.5, 0.7),
        }
    }
}
