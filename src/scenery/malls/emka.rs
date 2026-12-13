//! The plan of Galeria Emka (Jana Pawła II 20; opened 2002, modernised 2017, extended 2023): a
//! compact two-storey mall round a central atrium, with an east-west gallery from the west
//! entrance to the glazed link into the extension, and a north-south gallery from Akademicka to
//! the main entrance on Jana Pawła II. Stokrotka, RTV Euro AGD and H&M on the ground floor, the
//! food court upstairs. The extension, an L round a courtyard car park, holds the Helios cinema,
//! HalfPrice, Jysk and Sinsay, each also entered from the car park, and Just Gym upstairs. The
//! anchors are placed where the tenant list and the footprint suggest; the smaller shops are a
//! likely mix. Its look: mint and aqua, with pink neon.

use super::plan::{Decor, DecorKind, Entrance, EntranceKind, Escalator, Heading, Look, Plan, Sign, Unit, UnitKind};

/// The ground floor.
const GROUND: &[&str] = &[
    "         SS                                                     ",
    "SSSSSSSSSSS                                                     ",
    " SSSSSSSSSS                                                     ",
    " SSSSSSSSSS rrrr...dddddmm                                      ",
    " SSSSSSSSSSrrrrr...dddddmmmmm####                               ",
    " SSSSSSSSSSrrrrr...dddddmmmmm####                               ",
    " SSSSSSSSSSrrrrr...dddddmmmmm####                               ",
    " SSSSSSSSSSrrrrr...dddddmmmmm####                    YYY        ",
    " SSSSSSSSSSrrrrr...dddddmmmmm###                     YYYYYYYYY  ",
    "  SSSSSSSSSppp.......aaammmmm###                     YYYYYYYYYY ",
    "  SSSSSSSSSppp.......aaammmmm###                     YYYYYYYYYY ",
    "  SSSSSSSSSppp.......aaammmmm##                      YYYYYYYYYY ",
    "  ............................#                      YYYYYYYYYY ",
    "  ............................#                     YYYYYYYYYYY ",
    "  ............................# ##                  YYYYYYYYYYY ",
    "  EEEEEEEEkkkk.......#######.....                   YYYYYYYYYY  ",
    "   EEEEEEEkkkk.......#######.....                   YYYYYYYYYY  ",
    "   EEEEEEEkkkk.......HHHHHHHHH ..                   YYYYYYYYYY  ",
    "   EEEEEEEkkkk##...ggHHHHHHHHH ..                  JJJJJJ#####  ",
    "   EEEEEEEkkkk##...ggHHHHHHHHH ..                  JJJJJJ#####  ",
    "   EEEEEEEiiiiii...ggHHHHHHHHH .                   JJJJJJ####   ",
    "   EEEEEEEiiiiii...ggHHHHHHHHH#...XX               JJJJJJ####   ",
    "      EEEEiiiiii...ggHHHHHHHH #...XXXXXXX          JJJJJJ####   ",
    "      EEEEiiiiii...qqHHHHHHHH XXXXXXXXXXXWWWWWW    JJJJJJ####   ",
    "      EEEEiiiiii.  qqHHHHHHHH XXXXXXXXXXXWWWWWWJJJJJJJJJJ####   ",
    "      EEEEiiiii       HHHHHHH XXXXXXXXXXXWWWWWWJJJJJJJJ  ####   ",
    "       E                    H XXXXXXXXXXXWWWWWWJJJJJJJJ         ",
    "                                 XXXXXXXXWWWWWWJJJJJJJJ         ",
    "                                       XXWWWWWWJJJJJJJJ         ",
    "                                             WWJJJJJJJJ         ",
    "                                                  JJJJ          ",
    "                                                                ",
];

/// The upper storey.
const UPPER: &[&str] = &[
    "         CC                                                     ",
    "CCCCCCCCCCC                                                     ",
    " CCCCCCCCCC                                                     ",
    " CCCCCCCCCC Cccc.o.fffffff                                      ",
    " CCCCCCCCCCCCccc.o.ffffffffff####                               ",
    " CCCCCCCCCCCCccc.o.ffffffffff####                               ",
    " CCCCCCCCCCCCccc.o.ffffffffff####                               ",
    " CCCCCCCCCCCCccc.o.ffffffffff####                    ###        ",
    " CCCCCCCCCCCCccc...ffffffffff###                     #########  ",
    "  CCCCCCCCCCC5.....ffffffffff###                     ########## ",
    "  CCCCCCCCCCC5.ooooffffffffff###                     ########## ",
    "  CCCCCCCCCCC5.ooooffffffffff##                      ########## ",
    "  .............ooooo..........#                      ########## ",
    "  .ooooooooo...ooooo.ooooooo..#                     ########### ",
    "  .............ooooo..........# ##                  ########### ",
    "  nnnneeeeettt.ooooll############                   ##########  ",
    "   nnneeeeettt.ooooll############                   ##########  ",
    "   nnneeeeettt.....llHHHHHHHHH ##                   ##########  ",
    "   nnneeeeettthh...llHHHHHHHHH ##                  ###########  ",
    "   nnneeeeettthh.o.llHHHHHHHHH ##                  ###########  ",
    "   nnneeeeettthh.o.llHHHHHHHHH #                   ##########   ",
    "   nnneeeeettthh.o.llHHHHHHHHH######               ##########   ",
    "      eeeeettthh.o.llHHHHHHHH ###########          ##########   ",
    "      eeeeettthh.o.llHHHHHHHH #################    ##########   ",
    "      eeeeettthh.  llHHHHHHHH ###############################   ",
    "      eeeeettth       HHHHHHH #########################  ####   ",
    "       e                    H #########################         ",
    "                                 ######################         ",
    "                                       ################         ",
    "                                             ##########         ",
    "                                                  ####          ",
    "                                                                ",
];

/// A unit of each kind, by its id, name and neon colour.
const fn unit(id: char, name: &'static str, kind: UnitKind, color: [u8; 3]) -> Unit {
    Unit { id, name, kind, color }
}

const UNITS: &[Unit] = &[
    unit('S', "STOKROTKA", UnitKind::Supermarket, [90, 220, 110]),
    unit('r', "ROSSMANN", UnitKind::Shop, [255, 80, 100]),
    unit('p', "PEPCO", UnitKind::Shop, [100, 160, 255]),
    unit('d', "GREY WOLF", UnitKind::Shop, [210, 210, 230]),
    unit('m', "MODA", UnitKind::Shop, [200, 160, 255]),
    unit('a', "KANTOR", UnitKind::Shop, [255, 215, 120]),
    unit('E', "RTV EURO AGD", UnitKind::Electronics, [80, 170, 255]),
    unit('k', "KAWIARNIA", UnitKind::FoodCourt, [255, 200, 160]),
    unit('i', "ZABAWKI", UnitKind::Shop, [255, 230, 90]),
    unit('H', "H&M", UnitKind::Anchor, [255, 60, 60]),
    unit('g', "GIACOMO CONTI", UnitKind::Shop, [230, 220, 200]),
    unit('q', "JUBILER", UnitKind::Shop, [255, 200, 240]),
    unit('X', "HELIOS", UnitKind::Cinema, [255, 70, 70]),
    unit('W', "HALFPRICE", UnitKind::Anchor, [255, 120, 200]),
    unit('J', "JYSK", UnitKind::Anchor, [90, 150, 255]),
    unit('Y', "SINSAY", UnitKind::Anchor, [255, 120, 200]),
    unit('C', "MARTES SPORT", UnitKind::Anchor, [255, 140, 60]),
    unit('c', "CARRY", UnitKind::Shop, [120, 220, 255]),
    unit('f', "FOOD COURT", UnitKind::FoodCourt, [255, 200, 230]),
    unit('1', "PIZZA", UnitKind::Kiosk, [255, 160, 60]),
    unit('2', "BURGER", UnitKind::Kiosk, [255, 200, 80]),
    unit('3', "WOK", UnitKind::Kiosk, [120, 255, 200]),
    unit('5', "LODY", UnitKind::Kiosk, [255, 170, 230]),
    unit('n', "CCC", UnitKind::Shop, [255, 200, 60]),
    unit('e', "DEICHMANN", UnitKind::Shop, [240, 90, 90]),
    unit('t', "OPTYK", UnitKind::Shop, [130, 230, 255]),
    unit('h', "PERFUMERIA", UnitKind::Shop, [255, 180, 230]),
    unit('l', "KSIĘGARNIA", UnitKind::Shop, [180, 255, 160]),
];

/// Pairs of escalators (up beside down) at the inner ends of the galleries' voids.
const ESCALATORS: &[Escalator] = &[
    Escalator { foot: (-30.4, -0.85), climbs: Heading::East, up: true },
    Escalator { foot: (-30.4, 0.85), climbs: Heading::East, up: false },
    Escalator { foot: (26.4, -0.85), climbs: Heading::West, up: true },
    Escalator { foot: (26.4, 0.85), climbs: Heading::West, up: false },
    Escalator { foot: (1.15, -32.4), climbs: Heading::South, up: true },
    Escalator { foot: (2.85, -32.4), climbs: Heading::South, up: false },
    Escalator { foot: (1.15, 32.4), climbs: Heading::North, up: true },
    Escalator { foot: (2.85, 32.4), climbs: Heading::North, up: false },
];

/// The main entrance from Jana Pawła II, the west and north ones, and the own entrances of the
/// extension's units from the courtyard car park.
const ENTRANCES: &[Entrance] = &[
    Entrance { at: (3.7, 41.3), kind: EntranceKind::Main },
    Entrance { at: (-68.0, 0.0), kind: EntranceKind::Side },
    Entrance { at: (2.8, -42.2), kind: EntranceKind::Side },
    Entrance { at: (80.0, 34.0), kind: EntranceKind::Unit },
    Entrance { at: (108.0, 37.0), kind: EntranceKind::Unit },
    Entrance { at: (127.0, 41.5), kind: EntranceKind::Unit },
    Entrance { at: (141.0, 5.0), kind: EntranceKind::Unit },
];

/// A piece of decor on a storey.
const fn decor(u: f32, v: f32, storey: usize, kind: DecorKind) -> Decor {
    Decor { at: (u, v), storey, kind }
}

const DECOR: &[Decor] = &[
    // the atrium: a fountain among busts and seating islands
    decor(2.0, 0.0, 0, DecorKind::Fountain(3.0)),
    decor(-5.0, -9.0, 0, DecorKind::Bust),
    decor(9.0, -9.0, 0, DecorKind::Bust),
    decor(-5.0, 9.0, 0, DecorKind::Bust),
    decor(9.0, 9.0, 0, DecorKind::Bust),
    decor(-9.0, 0.0, 0, DecorKind::Palm),
    decor(13.0, -6.0, 0, DecorKind::Palm),
    // the east-west gallery
    decor(-58.0, -3.5, 0, DecorKind::Palm),
    decor(-48.0, 3.5, 0, DecorKind::Island),
    decor(-40.0, -3.5, 0, DecorKind::Palm),
    decor(-54.0, 4.5, 0, DecorKind::Bench { across: false }),
    decor(38.0, 3.5, 0, DecorKind::Palm),
    // the north-south gallery
    decor(-1.5, -40.0, 0, DecorKind::Palm),
    decor(5.5, -40.0, 0, DecorKind::Palm),
    decor(6.0, -20.0, 0, DecorKind::Bench { across: true }),
    decor(-2.0, 20.0, 0, DecorKind::Bench { across: true }),
    decor(6.0, 40.0, 0, DecorKind::Planter { across: true }),
    // the link and the extension's corridor
    decor(66.0, 10.0, 0, DecorKind::Palm),
    // upstairs
    decor(-50.0, -4.5, 1, DecorKind::Planter { across: false }),
    decor(-36.0, 4.5, 1, DecorKind::Bench { across: false }),
    decor(36.0, -4.5, 1, DecorKind::Planter { across: false }),
    decor(-10.0, -16.0, 1, DecorKind::Bust),
    decor(14.0, 16.0, 1, DecorKind::Palm),
];

/// Lettering on the outer walls: the anchors and the mall's name.
const SIGNS: &[Sign] = &[
    Sign { at: (-50.0, -54.0), text: "STOKROTKA", height: 4.4, letter_height: 1.6, color: [90, 220, 110] },
    Sign { at: (-68.0, 30.0), text: "RTV EURO AGD", height: 4.4, letter_height: 1.4, color: [80, 170, 255] },
    Sign { at: (-30.0, 50.0), text: "EMKA", height: 9.0, letter_height: 3.0, color: [120, 230, 255] },
    Sign { at: (90.0, 62.0), text: "HELIOS", height: 9.0, letter_height: 2.4, color: [255, 70, 70] },
    Sign { at: (130.0, 68.0), text: "JUST GYM", height: 9.5, letter_height: 1.8, color: [255, 220, 60] },
];

pub(super) const PLAN: Plan = Plan {
    name: "Galeria Emka",
    greeting: "Witamy w Galerii Emka",
    storeys: [GROUND, UPPER],
    origin: (-68.0, -54.0),
    units: UNITS,
    escalators: ESCALATORS,
    entrances: ENTRANCES,
    decor: DECOR,
    signs: SIGNS,
    link: Some((60.0, 6.0, 14.0)),
    low_roof: 7.0,
    roof_parking: false,
    look: Look {
        facade: [214, 232, 230],
        band: [90, 180, 190],
        plinth: [110, 118, 124],
        trim: [120, 230, 255],
        wall: [226, 244, 240],
        ceiling: [244, 248, 250],
        tiles: [[250, 250, 246], [176, 222, 230]],
        neon: [255, 140, 220],
    },
};
