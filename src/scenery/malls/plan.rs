//! The plan of a mall: its storeys drawn as grids of characters, one per cell, and the lists of
//! what the grid does not show (the units' names, the escalators, the entrances, the decor and
//! the signs). Positions are in the mall's frame: metres along the long axis of its footprint
//! (`u`, eastwards) and across it (`v`, southwards), from the middle of its bounding box.
//!
//! The grid's characters:
//!
//! | char | cell |
//! |---|---|
//! | `.` | the mall's public floor |
//! | `*` | public floor under a skylight (top storey) |
//! | `o` | a void: open down to the storey below (upper storey) |
//! | `#` | closed: back of house, plant rooms, cinema screens |
//! | ` ` | closed on the ground floor; no upper storey (the roof of the ground floor is there) |
//! | other | a unit (shop, anchor, food court...), named in `Plan::units` |

/// A colour, 0..255 per channel.
pub type Color = [u8; 3];

/// What a unit is, which decides its front and what furnishes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitKind {
    /// a shop: a glass front with a door, racks and tables
    Shop,
    /// a large store: a wide opening, rows of racks
    Anchor,
    /// a supermarket: a wide opening, checkouts and rows of shelving
    Supermarket,
    /// electronics: a wide opening, walls and tables of glowing screens
    Electronics,
    /// a cinema lobby: a wide opening, a concession counter, poster light boxes
    Cinema,
    /// the food court: open to the mall, tables and chairs
    FoodCourt,
    /// a food kiosk on the food court: a counter and menu boards, closed to visitors
    Kiosk,
}

impl UnitKind {
    /// Units that open wide onto the mall (most of the front is open, not glass).
    pub fn wide_open(self) -> bool {
        matches!(self, UnitKind::Anchor | UnitKind::Supermarket | UnitKind::Electronics | UnitKind::Cinema)
    }
}

/// A unit: the character that marks its cells, its sign and what it is.
pub struct Unit {
    pub id: char,
    pub name: &'static str,
    pub kind: UnitKind,
    /// the neon of its sign
    pub color: Color,
}

/// Which way an escalator climbs (in the mall's frame).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Heading {
    East,
    West,
    South,
    North,
}

impl Heading {
    /// The unit direction in the mall's frame (u, v).
    pub fn direction(self) -> (f32, f32) {
        match self {
            Heading::East => (1.0, 0.0),
            Heading::West => (-1.0, 0.0),
            Heading::South => (0.0, 1.0),
            Heading::North => (0.0, -1.0),
        }
    }
}

/// An escalator from the ground floor to the upper storey: its foot (where the incline starts),
/// which way it climbs, and whether it runs up (or down).
pub struct Escalator {
    pub foot: (f32, f32),
    pub climbs: Heading,
    pub up: bool,
}

/// What an entrance is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntranceKind {
    /// a main entrance: wide, with a canopy and the mall's name over it
    Main,
    /// a side entrance: a canopy and the word for "entrance"
    Side,
    /// a unit's own entrance from outside, with the unit's name over it
    Unit,
}

/// An entrance in the outer wall: the point on the wall it is nearest to, and its kind.
pub struct Entrance {
    pub at: (f32, f32),
    pub kind: EntranceKind,
}

/// The mallsoft dressing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DecorKind {
    /// a palm in a round planter
    Palm,
    /// a tiered round fountain with glowing water, this wide (radius, m)
    Fountain(f32),
    /// a classical bust on a column, in pink neon light
    Bust,
    /// a bench along the frame's axis (or across it)
    Bench { across: bool },
    /// a long planter with ferns
    Planter { across: bool },
    /// a seating island: a round bench around a palm
    Island,
}

/// A piece of decor on a storey (0: the ground floor).
pub struct Decor {
    pub at: (f32, f32),
    pub storey: usize,
    pub kind: DecorKind,
}

/// Lettering on an outer wall: the point on the wall it is centred on, the text, its height
/// (the middle of the letters, above the floor) and colour.
pub struct Sign {
    pub at: (f32, f32),
    pub text: &'static str,
    pub height: f32,
    pub letter_height: f32,
    pub color: Color,
}

/// The colours of a mall.
pub struct Look {
    /// the outer walls, their band and plinth, the neon along the parapet
    pub facade: Color,
    pub band: Color,
    pub plinth: Color,
    pub trim: Color,
    /// the walls of the mall inside, its ceiling, the two colours of its checkered floor
    pub wall: Color,
    pub ceiling: Color,
    pub tiles: [Color; 2],
    /// the neon along the balustrades and the coves
    pub neon: Color,
}

/// The plan of a mall.
pub struct Plan {
    pub name: &'static str,
    pub greeting: &'static str,
    /// the storeys' grids, row by row from the north-west corner (ground floor first)
    pub storeys: [&'static [&'static str]; 2],
    /// where cell (0, 0) starts, in the frame (u, v)
    pub origin: (f32, f32),
    pub units: &'static [Unit],
    pub escalators: &'static [Escalator],
    pub entrances: &'static [Entrance],
    pub decor: &'static [Decor],
    pub signs: &'static [Sign],
    /// a glazed link between two footprints: its middle along the axis and its ends across it
    /// (its sides are found on the footprints' walls)
    pub link: Option<(f32, f32, f32)>,
    /// the roof where there is no upper storey: its height, and whether cars park on it
    pub low_roof: f32,
    pub roof_parking: bool,
    pub look: Look,
}

impl Plan {
    /// The index of the unit marked with `id`.
    pub fn unit_index(&self, id: char) -> Option<usize> {
        self.units.iter().position(|unit| unit.id == id)
    }
}
