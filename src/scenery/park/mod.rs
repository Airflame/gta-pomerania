//! Park Książąt Pomorskich (the Park of the Pomeranian Dukes) in the centre of Koszalin, and
//! the Filharmonia Koszalińska on its edge, from the city's project descriptions (koszalin.pl):
//!
//! * The park was laid out from 1817 below the town walls; its pond got a swan island in
//!   1933-1934. The 2011-2012 revitalisation built a new main fountain "of two round basins, a
//!   low outer bowl and a higher inner one", with LED-lit jets, a floating fountain on the pond
//!   lit from under the water, new lamps, gazebos and benches. The fountain is drawn on its OSM
//!   outline, the floating fountain at its OSM node. Around them stand the park's sculptures
//!   (Zygmunt Wujek's Syrenka and Muza Erato, 1967; Ryszard Moroz's Muzykanci; Hubert
//!   Marchlewicz's steel "Organy") and the bust of Cyprian Kamil Norwid. The park keeps mostly
//!   its old broadleaf trees, with the city's oldest tree, a maple that is a natural monument.
//! * Filharmonia Koszalińska im. Stanisława Moniuszki (Piastowska 2, design by Jacek Bułat's
//!   studio, Poznań; built 2010-2014): four storeys of 3.9 m. The northern part holds the concert
//!   hall (518 seats) and the foyer, the southern end the back of house. "The roof and the front
//!   wall are zinc-titanium sheet, the back of house clinker panels, the side curtain walls fully
//!   glazed and the body of the hall natural wood"; the hall's dynamic, faceted shape shows
//!   through the glass and breaks out through it. The main entrance is in the north-east front
//!   along Piastowska; a square runs along the west front by the river.
//!
//! Also used city-wide: fountain basins mapped as areas, the other fountains on ponds, park
//! lanterns along lit paths in parks, gazebos and picnic shelters, artworks outside Mielno,
//! busts, swans on park ponds with an island, and big old trees for natural monuments.

mod filharmonia;
mod fountains;
mod furniture;
mod pond;
mod sculptures;
mod trees;

use crate::geometry::{self, Grid};
use crate::osm::{tag, MapData};
use macroquad::math::Vec2;

pub use filharmonia::try_build;
pub use fountains::{floating, floating_fountain, fountain_area};
pub use furniture::{lit_path, path_lanterns, shelter};
pub use pond::pond;
pub use sculptures::{artwork, bust, is_bust};
pub use trees::old_tree;

const GRANITE: [u8; 3] = [170, 164, 172];

/// The outline of Park Książąt Pomorskich (in OSM: "Park Książąt Pomorskich 'A'").
#[derive(Default)]
pub struct Park {
    outline: Vec<Vec2>,
    min: Vec2,
    max: Vec2,
}

/// Share of palms among the trees in the park: it keeps mostly its broadleaf trees.
const PARK_PALM_SHARE: f32 = 0.15;

impl Park {
    pub fn find(data: &MapData) -> Park {
        data.areas
            .iter()
            .find(|area| tag(&area.tags, "leisure") == "park" && tag(&area.tags, "name").starts_with("Park Książąt Pomorskich"))
            .map(|area| {
                let outline = geometry::open_ring(&area.outer);
                let (min, max) = geometry::bounds(&outline);
                Park { outline, min, max }
            })
            .unwrap_or_default()
    }

    pub fn contains(&self, point: Vec2) -> bool {
        self.outline.len() >= 3 && point.cmpge(self.min).all() && point.cmple(self.max).all() && geometry::point_in_polygon(point, &self.outline)
    }

    /// Share of palms among the trees at `point`: in the park its own, elsewhere `elsewhere`.
    pub fn palm_share(&self, point: Vec2, elsewhere: f32) -> f32 {
        if self.contains(point) { PARK_PALM_SHARE } else { elsewhere }
    }
}

const PARKS_GRID_CELL: f32 = 128.0;

/// All parks, for finding the lit paths that run through them.
pub struct Parks<'a> {
    rings: Vec<&'a [Vec2]>,
    grid: Grid,
}

impl<'a> Parks<'a> {
    pub fn new(data: &'a MapData) -> Parks<'a> {
        let rings: Vec<&[Vec2]> = data.areas.iter().filter(|area| tag(&area.tags, "leisure") == "park").map(|area| area.outer.as_slice()).collect();
        let mut grid = Grid::new(PARKS_GRID_CELL);
        for (index, ring) in rings.iter().enumerate() {
            let (min, max) = geometry::bounds(ring);
            grid.insert_box(min, max, index as u32);
        }
        Parks { rings, grid }
    }

    pub fn contains(&self, point: Vec2) -> bool {
        let mut inside = false;
        self.grid.query(point, point, |index| inside = inside || geometry::point_in_polygon(point, self.rings[index as usize]));
        inside
    }
}

/// A random number (0..1) for `point`, one per `seed`.
fn hash_at(point: Vec2, seed: u32) -> f32 {
    geometry::hash01(point.x, point.y, seed)
}
