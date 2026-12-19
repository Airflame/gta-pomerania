//! Hand-modelled landmarks, built on top of their real OSM footprints and placed from
//! documented facts:
//!
//! * Cathedral of the Immaculate Conception (1300-1333): three-nave brick-Gothic basilica
//!   with a long polygonal chancel, stepped buttresses, a hexagonal stair turret and a small
//!   ridge turret; 56 m west tower of four storeys with a clock (1754), a tent roof, a
//!   hexagonal gallery, a lantern and an onion-shaped helm.
//! * Town hall (1958-1962, W. and M. Michałowski): modernist block with a projecting
//!   staircase bay (ryzalit) carrying a clock, topped by a small open pavilion (glorieta)
//!   and a flagpole.
//! * St Gertrude's chapel (1383): octagonal brick chapel with stepped corner buttresses,
//!   an octagonal drum and an eight-sided pointed helm with a spire.
//! * Observation tower on Góra Chełmska (1888, 31.5 m).
//! * Amfiteatr im. I. J. Paderewskiego (1973, M. Czerner and A. Katzer; rebuilt 2019-2021 by
//!   J. Bułat): the audience roof by prof. Jan Filipkowski (c. 1975) is a cable roof spanning
//!   between two inclined edge arches, each held by eight tie-rods to anchor blocks, with pylons on
//!   the perimeter, clad in trapezoidal sheet painted white underneath. Under it, a raked bowl of
//!   4107 seats in seven sectors with aisles on both sides, a cross-walkway with the director's
//!   platforms and a closing wall on the crown. The separate new stage roof (about 12 m over the
//!   stage) hangs on cables between three arched steel-tube ribs springing from two foundation
//!   blocks; under it the stage and the fully glazed backstage building.
//! * In the other towns, found by their place on the map (see `SITES`):
//!   * Kołobrzeg: the basilica with its 42 m high west block (`basilica`) and the lighthouse on
//!     the drum of Fort Ujście (`lighthouses`).
//!   * Białogard: Brama Połczyńska; Sławno: Brama Koszalińska and Brama Słupska (`gates`), all
//!     three open to drive or walk through.
//!   * Bobolice and Polanów: their parish churches of the Assumption (`parish`).
//!   * Darłowo: the Castle of the Pomeranian Dukes, its courtyard open through both its gates
//!     (`castle`), and the lighthouse in Darłówko (`lighthouses`).
//!
//!   They are built of the brickwork in `masonry`.
//! * Other churches (e.g. the Gothic brick church in Jamno with its west tower) get a
//!   generic Gothic church with a tower at the west end.

mod amphitheatre;
mod basilica;
mod cable_roof;
mod castle;
mod cathedral;
mod churches;
mod civic;
mod gates;
mod lighthouses;
mod masonry;
mod parish;
mod parts;

use crate::geometry;
use crate::osm::{self, Area, MapData};
use crate::render::MeshBuilder;
use crate::scenery::buildings::normalise;
use crate::scenery::malls;
use crate::scenery::park::Park;
use crate::scenery::shapes::Frame;
use crate::scenery::zabka;
use crate::world::{parse_number, Chunks, Map2D};
use macroquad::math::Vec2;

const ROOF_TILE: [u8; 3] = [118, 50, 42];
const HELM: [u8; 3] = [64, 92, 86];
const GOLD: [u8; 3] = [236, 196, 96];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Landmark {
    Cathedral,
    TownHall,
    GertrudeChapel,
    ObservationTower,
    Amphitheatre,
    AmphitheatreStage,
    /// one of `SITES`, its frame's axis along this heading (radians)
    Site(Site, f32),
    Church { orthodox: bool, brick: bool, tower: bool },
}

/// The landmarks of the towns around Koszalin.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Site {
    KolobrzegBasilica,
    KolobrzegLighthouse,
    BialogardGate,
    BoboliceChurch,
    PolanowChurch,
    SlawnoKoszalinGate,
    SlawnoSlupskGate,
    DarlowoCastle,
    DarlowoLighthouse,
}

/// Where the sites stand: the latitude and longitude of a point in the footprint (some have no
/// name on the map, or share theirs with many others), and which way their model's axis points,
/// in degrees from east to south: from the tower to the apse of a church, from the town out
/// through a gate, from the gate house to the tower of the castle, to the square in front of
/// Kołobrzeg's lighthouse, along the house of Darłówko's.
const SITES: [(Site, f64, f64, f32); 9] = [
    (Site::KolobrzegBasilica, 54.17603, 15.57482, 7.0),
    (Site::KolobrzegLighthouse, 54.18638, 15.55424, 85.0),
    (Site::BialogardGate, 54.00423, 15.99212, 27.0),
    (Site::BoboliceChurch, 53.95397, 16.58540, 207.0),
    (Site::PolanowChurch, 54.11891, 16.68446, -25.6),
    (Site::SlawnoKoszalinGate, 54.36115, 16.67873, 101.0),
    (Site::SlawnoSlupskGate, 54.36423, 16.67902, 101.0),
    (Site::DarlowoCastle, 54.41979, 16.41196, 43.3),
    (Site::DarlowoLighthouse, 54.44034, 16.37856, -55.2),
];
/// Footprints with no corner this near a site's point can't hold it, m.
const SITE_REACH: f32 = 80.0;

impl Landmark {
    /// Whether the model adds its own collision walls, rather than standing inside its footprint's.
    fn adds_walls(self) -> bool {
        matches!(self, Landmark::Amphitheatre | Landmark::AmphitheatreStage | Landmark::Site(Site::BialogardGate | Site::SlawnoKoszalinGate | Site::SlawnoSlupskGate | Site::DarlowoCastle, _))
    }
}

/// Facts about the map that some landmarks need beyond their own footprint.
pub struct Hints {
    /// the village of Jamno (its churches are historic brick Gothic)
    jamno: Option<Vec2>,
    /// the points of `SITES`
    sites: [Vec2; SITES.len()],
    /// footprints of the amphitheatre's audience roof and of the separate stage roof next to it
    audience_roof: Option<Vec<Vec2>>,
    stage_roof: Option<Vec<Vec2>>,
    /// Park Książąt Pomorskich, which keeps mostly its old broadleaf trees
    pub park: Park,
    /// the footprints of the shopping malls
    pub malls: malls::Sites,
    /// the Żabka stores, whose fronts stand on ordinary buildings
    pub stores: zabka::Stores,
}

/// The stage roof is the roof nearest to the audience roof, its centre within this distance, m.
const STAGE_ROOF_REACH: f32 = 70.0;

impl Hints {
    pub fn find(data: &MapData, stores: zabka::Stores) -> Hints {
        let jamno = data
            .points
            .iter()
            .find(|point| point.tags.get("name").is_some_and(|name| name == "Jamno") && point.tags.contains_key("place"))
            .map(|point| point.position);
        let is_roof = |area: &Area| area.tags.get("building").is_some_and(|value| value == "roof");
        let is_audience_roof = |area: &Area| is_roof(area) && area.tags.get("name").is_some_and(|name| name.contains("Amfiteatr"));
        let audience_roof = data.areas.iter().find(|area| is_audience_roof(area));
        // the stage roof is an unnamed building=roof (Piastowska 7) overlapping the audience roof's stage edge
        let stage_roof = audience_roof.and_then(|audience| {
            let centre = geometry::centroid(&geometry::open_ring(&audience.outer));
            data.areas
                .iter()
                .filter(|area| is_roof(area) && !is_audience_roof(area))
                .map(|area| (area, geometry::centroid(&geometry::open_ring(&area.outer)).distance(centre)))
                .filter(|(_, distance)| *distance < STAGE_ROOF_REACH)
                .min_by(|first, second| first.1.total_cmp(&second.1))
                .map(|(area, _)| area.outer.clone())
        });
        let sites = SITES.map(|(_, latitude, longitude, _)| osm::project(latitude, longitude));
        Hints { jamno, sites, audience_roof: audience_roof.map(|area| area.outer.clone()), stage_roof, park: Park::find(data), malls: malls::Sites::find(data), stores }
    }
}

/// Churches within this distance of Jamno (m) are historic brick; those smaller than this (m²)
/// have no tower.
const JAMNO_RADIUS: f32 = 1500.0;
const MIN_TOWER_CHURCH_AREA: f32 = 160.0;

fn identify(area: &Area, hints: &Hints) -> Option<Landmark> {
    let tags = &area.tags;
    let name = tags.get("name").map(|value| value.as_str()).unwrap_or("");
    let building = tags.get("building").map(|value| value.as_str()).unwrap_or("");
    let holds = |point: &Vec2| area.outer.first().is_some_and(|corner| corner.distance(*point) < SITE_REACH) && geometry::point_in_polygon(*point, &area.outer);
    if let Some(index) = hints.sites.iter().position(holds) {
        let (site, _, _, heading) = SITES[index];
        return Some(Landmark::Site(site, heading.to_radians()));
    }
    let church = matches!(building, "church" | "cathedral" | "chapel");
    if church && name.contains("Katedra") && name.contains("Niepokalanego") {
        return Some(Landmark::Cathedral);
    }
    if tags.get("amenity").is_some_and(|value| value == "townhall") && name.contains("Urząd Miejski w Koszalinie") {
        return Some(Landmark::TownHall);
    }
    if name.contains("Gertrudy") {
        return Some(Landmark::GertrudeChapel);
    }
    if tags.get("man_made").is_some_and(|value| value == "tower") && tags.get("tower:type").is_some_and(|value| value == "observation") {
        return Some(Landmark::ObservationTower);
    }
    if name.contains("Amfiteatr") && building == "roof" {
        return Some(Landmark::Amphitheatre);
    }
    if hints.stage_roof.as_ref().is_some_and(|stage| *stage == area.outer) {
        return Some(Landmark::AmphitheatreStage);
    }
    if church {
        let centre = geometry::centroid(&area.outer);
        let in_jamno = hints.jamno.is_some_and(|jamno| jamno.distance(centre) < JAMNO_RADIUS);
        let historic = tags.contains_key("historic") || tags.contains_key("heritage") || in_jamno;
        let small = geometry::signed_area(&area.outer).abs() < MIN_TOWER_CHURCH_AREA || building == "chapel";
        return Some(Landmark::Church { orthodox: name.contains("Sobór") || name.contains("prawosław"), brick: historic, tower: !small });
    }
    None
}

/// Landmarks on the 2D map.
const MAP_COLOR: [u8; 3] = [110, 60, 120];
/// The observation tower's height without a height tag, m.
const OBSERVATION_TOWER_HEIGHT: f32 = 31.5;

/// Builds the landmark for this area if it is one. Returns false for ordinary buildings.
pub fn try_build(chunks: &mut Chunks, area: &Area, walls: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D, hints: &Hints) -> bool {
    let Some(landmark) = identify(area, hints) else { return false };
    let Some((outer, holes, _)) = normalise(&area.outer, &area.holes) else { return false };
    let centre = geometry::centroid(&outer);
    for triangle in geometry::triangulate(&outer, &holes) {
        map.triangles.push((triangle, MAP_COLOR));
    }
    let count = outer.len();
    for index in 0..count {
        let (start, end) = (outer[index], outer[(index + 1) % count]);
        map.outlines.push((start, end));
        // the amphitheatre is open under its roofs, and the gates and the castle have ways
        // through them: they add their own walls
        if !landmark.adds_walls() {
            walls.push((start, end));
        }
    }
    let tagged_height = area.tags.get("height").and_then(|value| parse_number(value));
    let mut mesh = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    let normalised = |footprint: &Option<Vec<Vec2>>| footprint.as_ref().and_then(|ring| normalise(ring, &[])).map(|(outer, _, _)| outer);
    match landmark {
        Landmark::Cathedral => cathedral::cathedral(&mut mesh, &mut glow, &outer),
        Landmark::TownHall => civic::town_hall(&mut mesh, &mut glow, &outer, &holes, tagged_height),
        Landmark::GertrudeChapel => churches::gertrude_chapel(&mut mesh, &outer),
        Landmark::ObservationTower => civic::observation_tower(&mut mesh, &mut glow, &outer, tagged_height.unwrap_or(OBSERVATION_TOWER_HEIGHT)),
        Landmark::Amphitheatre => amphitheatre::audience(&mut mesh, walls, &outer, normalised(&hints.stage_roof).as_deref()),
        Landmark::AmphitheatreStage => amphitheatre::stage(&mut mesh, walls, &outer, normalised(&hints.audience_roof).as_deref()),
        Landmark::Site(site, heading) => build_site(&mut mesh, &mut glow, walls, site, &Frame::facing(&outer, heading), &outer, &holes),
        Landmark::Church { orthodox, brick, tower } => churches::church(&mut mesh, &mut glow, &outer, tagged_height, orthodox, brick, tower),
    }
    chunks.on_ground(centre).append(&mesh);
    if !glow.indices.is_empty() {
        chunks.glow_on_ground(centre).append(&glow);
    }
    true
}

/// The niches across each face of Sławno's two gates.
const KOSZALIN_GATE_NICHES: usize = 7;
const SLUPSK_GATE_NICHES: usize = 6;

/// Builds one of `SITES` in the frame of its footprint (the `outer` ring and the `holes`).
fn build_site(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, site: Site, frame: &Frame, outer: &[Vec2], holes: &[Vec<Vec2>]) {
    match site {
        Site::KolobrzegBasilica => basilica::basilica(mesh, glow, frame),
        Site::KolobrzegLighthouse => lighthouses::kolobrzeg(mesh, glow, frame),
        Site::BialogardGate => gates::bialogard_gate(mesh, glow, walls, frame),
        Site::BoboliceChurch => parish::bobolice(mesh, glow, frame),
        Site::PolanowChurch => parish::polanow(mesh, glow, frame),
        Site::SlawnoKoszalinGate => gates::slawno_gate(mesh, glow, walls, frame, KOSZALIN_GATE_NICHES, false),
        Site::SlawnoSlupskGate => gates::slawno_gate(mesh, glow, walls, frame, SLUPSK_GATE_NICHES, true),
        Site::DarlowoCastle => castle::castle(mesh, glow, walls, frame, outer, holes),
        Site::DarlowoLighthouse => lighthouses::darlowo(mesh, glow, frame),
    }
}
