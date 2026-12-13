//! The plan of Forum Koszalin (Paderewskiego 1; opened 2008 as Atrium Koszalin): a long
//! two-storey mall with a gallery from the west entrance to Kaufland, a cross gallery north to
//! the Multikino, a central piazza, and a single-storey east block (Kaufland) and south wing
//! (HalfPrice, Media Markt, the south entrance hall) with a car park on their roof. The anchors
//! are placed where the tenant list and the footprint suggest; the smaller shops are a likely mix.
//! Its look: lilac and pink, Roman busts round the piazza's fountain.

use super::plan::{Decor, DecorKind, Entrance, EntranceKind, Escalator, Heading, Look, Plan, Sign, Unit, UnitKind};

/// The ground floor.
const GROUND: &[&str] = &[
    "                                                               K                    ",
    "         T  .uu                                              KKK                    ",
    "        TT...uu                                            KKKKKK                   ",
    "        TT...uuu              ##                         KKKKKKKK                   ",
    "   T  TTTT...uuu             #####                     KKKKKKKKKKK KK               ",
    " TTTTTTTTT...uuuu             #####                  KKKKKKKKKKKKKKKK               ",
    " TTTTTTTTT...uuuu           #######              ###KKKKKKKKKKKKKKKKKK              ",
    "TTTTTTTTTT...uuuuu        ##########           #####KKKKKKKKKKKKKKKKKK              ",
    " TTTTTTTTT...RRRRR      ############           #####KKKKKKKKKKKKKKKKKKK             ",
    " TTTTTTTTT...RRRRRR   ###############        #######KKKKKKKKKKKKKKKKKKK             ",
    "  TTTTTTTT...RRRRRR RRcccddmmmrrrr###      #########KKKKKKKKKKKKKKKKKKKKK           ",
    "  TTTTTTTT...RRRRRRRRRcccddmmmrrrr#### #############KKKKKKKKKKKKKKKKKKKKK           ",
    "   TTTTTTT...RRRRRRRRRcccddmmmrrrr####..........wwaaKKKKKKKKKKKKKKKKKKKKK           ",
    "   TTTTTTT...RRRRRRRRRcccddmmmrrrr####..........wwaaKKKKKKKKKKKKKKKKKKKKK           ",
    "    TTTTTT...RRRRRRRRRcccddmmmrrrr####..........wwaaKKKKKKKKKKKKKKKKKKKKKK          ",
    "   TTTTTTT...RRRRRRRRRcccddmmmrrrr####..........wwaaKKKKKKKKKKKKKKKKKKKKKK          ",
    "   .................................................KKKKKKKKKKKKKKKKKKKKKKK         ",
    "  ..................................................KKKKKKKKKKKKKKKKKKKKKKK         ",
    "   .................................................KKKKKKKKKKKKKKKKKKKKKKKK        ",
    "     ...............................................KKKKKKKKKKKKKKKKKKKKKKKKK       ",
    "     PPPPPPPPPHHHHHHHHHHHHnnnsss44kkgg..........hhhhKKKKKKKKKKKKKKKKKKKKKKKKK       ",
    "      PPPPPPPPHHHHHHHHHHHHnnnsss44kkgg..........hhhhKKKKKKKKKKKKKKKKKKKKKKKKK       ",
    "      PPPPPPPPHHHHHHHHHHHHnnnsss44kkgg..........ppppKKKKKKKKKKKKKKKKKKKKKKKKKKK     ",
    "       PPPPPPPHHHHHHHHHHHHnnnsss44kkgg..........ppppKKKKKKKKKKKKKKKKKKKKKKKKKK      ",
    "       PPPPPPPHHHHHHHHHHHHnnnsss44kkggeeee...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKK     ",
    "        PPPPPPHHHHHHHHHHHHnnnsss44kkggeeee...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKK     ",
    "         PPPPPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKK    ",
    "         PPPPPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKK    ",
    "        PPPPPPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKK   ",
    "        PPPPPPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK  ",
    "         PPPPPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK  ",
    "         P PPPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK  ",
    "           PPPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK ",
    "            PPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK ",
    "            PPHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK",
    "             PHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK  ",
    "             PHHHHHHHHHHHH####FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKKKK    ",
    "              HHHHHHHHHH   ###FFFFFFFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKKKK      ",
    "                    HHHH           FFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKKKK        ",
    "                                   FFFFFFF...MMMMMMMKKKKKKKKKKKKKKKKKKKKKK          ",
    "                                   FFFFFFF...MMMMMM  KKKKKKKKKKKKKKKKKKK            ",
    "                                      F   .   M  MM      KKKKKKKKKKKKK              ",
    "                                                          KKKKKKKKKK                ",
    "                                                          KKKKKKKKKK                ",
    "                                                           KKKKKK                   ",
    "                                                           KKK                      ",
    "                                                                                    ",
];

/// The upper storey.
const UPPER: &[&str] = &[
    "                                                                                    ",
    "         C  .##                                                                     ",
    "        CC...##                                                                     ",
    "        CC.o.###              ##                                                    ",
    "   #  CCCC.o.###             #####                                                  ",
    " ####CCCCC.o.####             #####                                                 ",
    " ####CCCCC.o.####           #######              ###                                ",
    "#####CCCCC.o.#####        ##########           #####                                ",
    " ####CCCCC.o.11122      55llllllll##           #####                                ",
    " ####CCCCC.o.11122#   3355llllllll###        #######                                ",
    "  ###CCCCC.o.ffffff ffffffllllllllxxx      #########                                ",
    "  ###CCCCC.o.fffffffffffffllllllllxxxx .........zzzz                                ",
    "   ##CCCCC.o.fffffffffffffllllllllxxxx..........zzzz                                ",
    "   ##CCCCC.o.fffffffffffffllllllllxxxx..oooooo..zzzz                                ",
    "    #CCCCC...fffffffffffffllllllllxxxx..oooooo..zzzz                                ",
    "   ##CCCCC...fffffffffffffllllllllxxxx..oooooo..zzzz                                ",
    "   .....................................oooooo......                                ",
    "  .....ooooooooooooooooooooooooooooooo..oooooo......                                ",
    "   ....ooooooooooooooooooooooooooooooo..oooooo......                                ",
    "     ...................................oooooo......                                ",
    "     PPPPPPPPPHHHHHHHHHHHHjjjjttttvvvv..oooooo..bbbb                                ",
    "      PPPPPPPPHHHHHHHHHHHHjjjjttttvvvv..oooooo..bbbb                                ",
    "      PPPPPPPPHHHHHHHHHHHHjjjjttttvvvv..........bbbb                                ",
    "       PPPPPPPHHHHHHHHHHHHjjjjttttvvvv..........bbbb                                ",
    "       PPPPPPPHHHHHHHHHHHHjjjjttttvvvv##########bbbb                                ",
    "        PPPPPPHHHHHHHHHHHHjjjjttttvvvv##########bbbb                                ",
    "         PPPPPHHHHHHHHHHHH                                                          ",
    "         PPPPPHHHHHHHHHHHH                                                          ",
    "        PPPPPPHHHHHHHHHHHH                                                          ",
    "        PPPPPPHHHHHHHHHHHH                                                          ",
    "         PPPPPHHHHHHHHHHHH                                                          ",
    "         P PPPHHHHHHHHHHHH                                                          ",
    "           PPPHHHHHHHHHHHH                                                          ",
    "            PPHHHHHHHHHHHH                                                          ",
    "            PPHHHHHHHHHHHH                                                          ",
    "             PHHHHHHHHHHHH                                                          ",
    "             PHHHHHHHHHHHH                                                          ",
    "              HHHHHHHHHH                                                            ",
    "                    HHHH                                                            ",
    "                                                                                    ",
    "                                                                                    ",
    "                                                                                    ",
    "                                                                                    ",
    "                                                                                    ",
    "                                                                                    ",
    "                                                                                    ",
    "                                                                                    ",
];

/// A unit of each kind, by its id, name and neon colour.
const fn unit(id: char, name: &'static str, kind: UnitKind, color: [u8; 3]) -> Unit {
    Unit { id, name, kind, color }
}

const UNITS: &[Unit] = &[
    unit('K', "KAUFLAND", UnitKind::Supermarket, [255, 70, 70]),
    unit('T', "TK MAXX", UnitKind::Anchor, [255, 90, 120]),
    unit('P', "PRIMARK", UnitKind::Anchor, [90, 200, 255]),
    unit('H', "H&M", UnitKind::Anchor, [255, 60, 60]),
    unit('F', "HALFPRICE", UnitKind::Anchor, [255, 120, 200]),
    unit('M', "MEDIA MARKT", UnitKind::Electronics, [255, 60, 80]),
    unit('u', "DECATHLON", UnitKind::Anchor, [70, 150, 255]),
    unit('R', "RESERVED", UnitKind::Shop, [250, 250, 255]),
    unit('c', "CCC", UnitKind::Shop, [255, 200, 60]),
    unit('d', "DOUGLAS", UnitKind::Shop, [120, 255, 230]),
    unit('m', "MOHITO", UnitKind::Shop, [255, 170, 200]),
    unit('r', "ROSSMANN", UnitKind::Shop, [255, 80, 100]),
    unit('w', "W.KRUK", UnitKind::Shop, [255, 215, 120]),
    unit('a', "PANDORA", UnitKind::Shop, [255, 190, 230]),
    unit('n', "NEW YORKER", UnitKind::Shop, [255, 80, 80]),
    unit('s', "ADIDAS", UnitKind::Shop, [220, 220, 255]),
    unit('4', "4F", UnitKind::Shop, [120, 200, 255]),
    unit('k', "KAZAR", UnitKind::Shop, [255, 220, 170]),
    unit('g', "GATTA", UnitKind::Shop, [255, 120, 180]),
    unit('h', "HEBE", UnitKind::Shop, [255, 120, 200]),
    unit('p', "PEPCO", UnitKind::Shop, [100, 160, 255]),
    unit('e', "YES", UnitKind::Shop, [255, 230, 160]),
    unit('C', "MULTIKINO", UnitKind::Cinema, [255, 80, 200]),
    unit('f', "FOOD COURT", UnitKind::FoodCourt, [255, 200, 230]),
    unit('1', "PIZZA", UnitKind::Kiosk, [255, 160, 60]),
    unit('2', "SUSHI", UnitKind::Kiosk, [120, 255, 200]),
    unit('3', "KEBAB", UnitKind::Kiosk, [255, 90, 90]),
    unit('5', "LODY", UnitKind::Kiosk, [255, 170, 230]),
    unit('l', "HOMLA", UnitKind::Shop, [230, 200, 160]),
    unit('x', "MODA", UnitKind::Shop, [200, 160, 255]),
    unit('z', "OPTYK", UnitKind::Shop, [130, 230, 255]),
    unit('j', "ZABAWKI", UnitKind::Shop, [255, 230, 90]),
    unit('t', "KSIĘGARNIA", UnitKind::Shop, [180, 255, 160]),
    unit('v', "GSM", UnitKind::Shop, [110, 255, 220]),
    unit('b', "KOSMETYKI", UnitKind::Shop, [255, 150, 220]),
];

/// Pairs of escalators (up beside down) at both ends of the main gallery's void, in the cross
/// gallery and in the piazza.
const ESCALATORS: &[Escalator] = &[
    Escalator { foot: (-129.6, -22.85), climbs: Heading::West, up: true },
    Escalator { foot: (-129.6, -21.15), climbs: Heading::West, up: false },
    Escalator { foot: (-26.4, -22.85), climbs: Heading::East, up: true },
    Escalator { foot: (-26.4, -21.15), climbs: Heading::East, up: false },
    Escalator { foot: (-122.85, -71.6), climbs: Heading::North, up: true },
    Escalator { foot: (-121.15, -71.6), climbs: Heading::North, up: false },
    Escalator { foot: (13.15, -31.6), climbs: Heading::North, up: true },
    Escalator { foot: (14.85, -31.6), climbs: Heading::North, up: false },
];

/// The west and south entrances, the north one to the cross gallery, and the own entrances of
/// Primark (from the west car park) and Kaufland (from the south).
const ENTRANCES: &[Entrance] = &[
    Entrance { at: (-168.0, -22.0), kind: EntranceKind::Main },
    Entrance { at: (8.5, 71.4), kind: EntranceKind::Main },
    Entrance { at: (-122.0, -94.0), kind: EntranceKind::Side },
    Entrance { at: (-132.4, 28.6), kind: EntranceKind::Unit },
    Entrance { at: (52.0, 69.8), kind: EntranceKind::Unit },
];

/// A piece of decor on a storey.
const fn decor(u: f32, v: f32, storey: usize, kind: DecorKind) -> Decor {
    Decor { at: (u, v), storey, kind }
}

const DECOR: &[Decor] = &[
    // the piazza: a fountain among four busts, palms at its corners
    decor(4.0, -26.0, 0, DecorKind::Fountain(3.5)),
    decor(-4.0, -34.0, 0, DecorKind::Bust),
    decor(4.0, -38.0, 0, DecorKind::Bust),
    decor(-4.0, -18.0, 0, DecorKind::Bust),
    decor(10.0, -18.0, 0, DecorKind::Bust),
    decor(-12.0, -42.0, 0, DecorKind::Palm),
    decor(20.0, -42.0, 0, DecorKind::Palm),
    decor(-12.0, -6.0, 0, DecorKind::Palm),
    decor(20.0, -6.0, 0, DecorKind::Palm),
    // the main gallery: seating islands down its middle, palms and benches along it
    decor(-108.0, -22.0, 0, DecorKind::Island),
    decor(-84.0, -22.0, 0, DecorKind::Island),
    decor(-58.0, -22.0, 0, DecorKind::Island),
    decor(-120.0, -28.0, 0, DecorKind::Palm),
    decor(-97.0, -16.0, 0, DecorKind::Palm),
    decor(-71.0, -28.0, 0, DecorKind::Palm),
    decor(-45.0, -16.0, 0, DecorKind::Palm),
    decor(-97.0, -28.0, 0, DecorKind::Bench { across: false }),
    decor(-71.0, -16.0, 0, DecorKind::Bench { across: false }),
    decor(-45.0, -28.0, 0, DecorKind::Bench { across: false }),
    decor(-130.0, -16.0, 0, DecorKind::Bench { across: false }),
    // the cross gallery and the south entrance hall
    decor(-122.0, -52.0, 0, DecorKind::Bust),
    decor(-126.0, -62.0, 0, DecorKind::Palm),
    decor(-118.0, -46.0, 0, DecorKind::Palm),
    decor(2.0, 30.0, 0, DecorKind::Palm),
    decor(10.0, 30.0, 0, DecorKind::Palm),
    decor(6.0, 50.0, 0, DecorKind::Planter { across: true }),
    decor(2.0, 70.0, 0, DecorKind::Palm),
    decor(10.0, 70.0, 0, DecorKind::Palm),
    // upstairs: planters and benches along the balustrades
    decor(-132.0, -28.0, 1, DecorKind::Planter { across: false }),
    decor(-104.0, -15.5, 1, DecorKind::Bench { across: false }),
    decor(-80.0, -28.0, 1, DecorKind::Planter { across: false }),
    decor(-56.0, -15.5, 1, DecorKind::Bench { across: false }),
    decor(-34.0, -28.0, 1, DecorKind::Planter { across: false }),
    decor(-12.0, -26.0, 1, DecorKind::Bust),
    decor(20.0, -14.0, 1, DecorKind::Palm),
];

/// Lettering on the outer walls: the anchors and the mall's name.
const SIGNS: &[Sign] = &[
    Sign { at: (168.0, 10.0), text: "KAUFLAND", height: 4.6, letter_height: 2.0, color: [255, 70, 70] },
    Sign { at: (-168.0, 40.0), text: "PRIMARK", height: 9.0, letter_height: 2.2, color: [90, 200, 255] },
    Sign { at: (-140.0, -94.0), text: "MULTIKINO", height: 9.0, letter_height: 2.0, color: [255, 80, 200] },
    Sign { at: (26.0, 80.0), text: "MEDIA MARKT", height: 4.6, letter_height: 1.6, color: [255, 60, 80] },
    Sign { at: (-40.0, -60.0), text: "FORUM", height: 8.5, letter_height: 3.2, color: [255, 90, 200] },
    Sign { at: (-88.0, 70.0), text: "H&M", height: 9.0, letter_height: 2.4, color: [255, 60, 60] },
];

pub(super) const PLAN: Plan = Plan {
    name: "Forum Koszalin",
    greeting: "Witamy w Forum Koszalin",
    storeys: [GROUND, UPPER],
    origin: (-168.0, -94.0),
    units: UNITS,
    escalators: ESCALATORS,
    entrances: ENTRANCES,
    decor: DECOR,
    signs: SIGNS,
    link: None,
    low_roof: 7.0,
    roof_parking: true,
    look: Look {
        facade: [228, 214, 230],
        band: [150, 120, 200],
        plinth: [112, 104, 124],
        trim: [255, 90, 200],
        wall: [250, 226, 236],
        ceiling: [246, 240, 250],
        tiles: [[252, 246, 250], [244, 186, 214]],
        neon: [120, 255, 230],
    },
};
