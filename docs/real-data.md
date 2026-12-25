# What is modelled from real data

* **Buildings** with their real footprints. Heights come from `height` and
  `building:levels` tags where they exist, otherwise from the building type.
  `building:colour` and `roof:colour` tags are used. Each building gets one of ten procedural facade styles
  chosen from its type, size, shape and location: detached house, tenement with cornices and string courses,
  prefab block (wielka płyta) with balconies, glass office, corrugated industrial hall, Gothic brick with
  stained-glass lancets, plain brick, storefront, half-timbered (Fachwerk) and modernist. Street-facing ground
  floors get shop neon and striped awnings; roofs get chimneys, vents, aerials, parapets and neon trims.
* **Hand-modelled landmarks**, built on top of their real OSM footprints and placed automatically by name and tags
  (see `src/scenery/landmarks/`):
  * **Katedra Niepokalanego Poczęcia NMP** (1300–1333): a three-nave brick Gothic basilica with a nave higher than its aisles,
    a polygonal chancel, stepped buttresses, a hexagonal stair turret and a ridge turret. The four-storey west tower has
    clock faces (the clock dates from 1754), a tent roof, a hexagonal gallery, a lantern and an onion helm, about 56 m in total.
  * **Ratusz (town hall)** on Rynek Staromiejski (1958–1962, by W. and M. Michałowski): a modernist block with a projecting
    staircase bay (ryzalit) carrying a clock, an open pavilion on top and a flagpole.
  * **Kaplica św. Gertrudy** (1383): the small octagonal brick chapel with stepped corner buttresses, an octagonal drum
    and a pointed eight-sided helm.
  * **Amfiteatr im. I. J. Paderewskiego** (1973, rebuilt 2019–2021): prof. Jan Filipkowski's cable roof hung between
    two inclined edge arches, with pylons and tie-rods to anchor blocks, over a raked bowl of seats in seven sectors
    with aisles and a director's booth; the new stage roof on three arched steel ribs, the stage and the glazed backstage.
  * **Wieża widokowa on Góra Chełmska** (1888, 31.5 m): a brick observation tower with a glazed lookout.
  * **Kościół pw. Matki Boskiej Różańcowej in Jamno** and the other village churches: brick Gothic with a west tower,
    or an onion-domed Orthodox church.
  * **In the other towns** (found by their place on the map, as several have no name there; proportions read off
    photographs where no measurements are published):
    * **Kołobrzeg**: the Basilica of the Assumption (14th–15th c.), with its west block 42 m to the wall crown and 74 m
      to the tip of the helm, and the lighthouse (26 m) on the round base of the old fort, with its double gallery and
      lit lantern.
    * **Białogard**: Brama Połczyńska (14th c.), with a windowed side to the town and blind niches with loopholes outside.
    * **Sławno**: Brama Koszalińska and Brama Słupska (15th c.), the five-storey gate towers with tall blind niches.
      All three gates can be driven and walked through.
    * **Bobolice**: the parish church of the Assumption (1882–1886), neo-Gothic, with stepped gables and a west tower.
    * **Polanów**: the parish church of the Assumption, with its clock gables and tower spire.
    * **Darłowo**: the Castle of the Pomeranian Dukes (14th c.), with its 24 m tower, gate house, hall wing and a
      courtyard to walk through from gate to gate, and the lighthouse in Darłówko (22 m), a square brick tower on the
      pilots' house.
  * **Politechnika Koszalińska**, all three campuses, modelled from photographs and the university's own campus
    illustration on the real OSM footprints (see `src/scenery/campus/`)
  * **Filharmonia Koszalińska im. S. Moniuszki** (Piastowska 2, Jacek Bułat's studio, built 2010–2014), from the
    city's description of the design (see `src/scenery/park/`). It has four storeys of 3.9 m. The back of house at the
    southern end is clad in clinker panels. The foyer has fully glazed side walls, and its zinc-titanium front on
    Piastowska leans out over the glazed entrance, with standing seams, a canopy and the lit name. The zinc roof
    folds over the front. The concert hall is a faceted body of natural wood with timber battens. It rises above the
    roof, higher over the stage, and breaks out through the west glass wall to lean over the square by the river.
* **Politechnika Koszalińska**, all three campuses, modelled from photographs and the university's own campus
  illustration on the real OSM footprints (see `src/scenery/campus/`):
  * **Śniadeckich 2** (main campus, `--at 4`): the two 8-storey slabs on a red ground floor. The north slab (C)
    has green-grey bands, a glazed stair shaft, antenna masts and the name in gold letters. The south slab (A) has a
    gold-glazed stair strip. Between them is the dark-glass entrance pavilion B with the lit "POLITECHNIKA KOSZALIŃSKA"
    sign over a blue "REKRUTACJA" board, fairy lights and a canopy. Behind them are the six pavilions D–I of the 2007–2012 expansion, in white,
    timber and orange, with maroon roof bands, glazed corner stair towers and rooftop plant frames. They are joined
    by glazed footbridges with diagonal timber trusses. Nearby are the sports hall (Hala Widowiskowo-Sportowa,
    Śniadeckich 4), whose outward-leaning facade has a pattern of dark grey and red rectangles over a glazed ground
    floor, and Władysław Hasior's "Płomienne ptaki" (1982), a row of blue birds on red wheeled carts on the
    embankment.
  * **Kwiatkowskiego 6E**: the 7-storey beige slab with a stacked glazed bay, gold lettering, white pilasters on
    the gable and a white stair tower with antennas. It also has the 4-storey glazed wing with an orange end panel
    and the 2-storey yellow annex with an orange band and an entrance portico under a blue glass canopy.
  * **Racławicka 15–17**: buildings A, A1 (library, with a colonnade), B, B-C, C, D (with an external stair gallery),
    E (with a roof lantern), H, J, L, M and W (with green fins). They are cream, with dark roofs and orange copings,
    and have the storey counts shown in the university's illustration.
  * The prefab blocks of Osiedle Śniadeckich get their pale yellow and peach paint.
* **Park Książąt Pomorskich** (see `src/scenery/park/`), laid out from 1817 below the town walls and revitalised in
  2011–2012:
  * the main fountain on its OSM outline, built as the project describes it: a low outer bowl and a higher inner
    basin. Water spills over the inner basin's rim, and it has a central jet with a crown of spray and a ring of jets
    arcing in from the bowl, lit by coloured LEDs at night;
  * the floating fountain on the pond, with a tall central jet and a ring of arcs, lit from under the water. The
    swan island (1933–1934) has a small swan house, and swans swim around it;
  * the sculptures: Zygmunt Wujek's Syrenka (a mermaid on a rock) and Muza Erato (with a lyre), the bronze bust of
    Cyprian Kamil Norwid on its pillar, a gazebo, and park lanterns along the lit paths;
  * mostly broadleaf trees and few palms. The city's oldest tree, a maple that is a natural monument, is a big
    spreading tree, like the other natural-monument trees.
* **The shopping malls** (see `src/scenery/malls/`), on their real OSM footprints, can be walked into through their
  entrances: their insides are locations of their own, loaded as the player comes near and drawn without the world
  around them. Their two storeys are laid out after the real ones, with the anchors and shops of the tenant lists, and
  given a mallsoft look inside: pastel checkered floors, neon coves and balustrades, palms, glowing fountains, classical
  busts in pink light and orb lamps floating over the voids, all in their own soft light whatever the time of day.
  * **Forum Koszalin** (ul. Paderewskiego 1, opened 2008 as Atrium Koszalin): a long gallery under skylights from the
    west entrance to Kaufland, a cross gallery north to the Multikino, a piazza with Roman busts round its fountain,
    and voids with escalators to the upper floor and its food court. Kaufland's east block and the south wing
    (HalfPrice, Media Markt, the south entrance hall) are single-storey, with a car park on their roof.
  * **Galeria Emka** (ul. Jana Pawła II 20, opened 2002, extended 2023): a compact mall round a central atrium, with
    galleries from the west entrance to a glazed link into the extension and from Akademicka to the main entrance on
    Jana Pawła II, and the food court upstairs. The extension, an L round a courtyard car park, holds the Helios
    cinema, HalfPrice, Jysk and Sinsay, each also entered from the car park, and Just Gym upstairs.
* **The Żabka stores** (see `src/scenery/zabka/`): all 122 on the map in the region, from their OSM nodes and buildings
  (known by their names, as many lack the brand). Each gets a front on the wall of its building that is nearest to its
  node and faces a street or path with nothing before it: a green lit fascia with the name and a frog, shop windows
  with posters, a sliding door and a landing. The address is the one in the map data, or else the street before the
  door. The insides are modelled on the real stores, but made up from each one's position: fridges along the back wall,
  open chillers and bread, rows of shelves, the counter with the till, the hot dog grill, the coffee machine and the
  menu over it, and by the window seats, ice cream, newspapers or parcel lockers. They differ in size, in which side
  the counter is on, in how the shelves run and in their colours (green and white, graphite, oak, cream). The portal
  at the back is not modelled on anything real.
* **Mielno and Unieście** (see `src/scenery/mielno/`), the seaside resort on the spit between Jezioro Jamno and the Baltic,
  have a look of their own: a flashy, over-the-top Polish beach resort, luxurious and a bit trashy. All of it is placed
  from the OSM data:
  * hotels and apartment blocks become marble-and-gold *apartamentowce*, with gold floor bands, glass balconies
    with gold rails, a glowing gold crown, column porticos with a red carpet, rooftop infinity pools with LED rims,
    glass penthouses and rooftop signs ("APARTAMENTY", "HOTEL *****", "PLATINUM", ...). Buildings under construction
    get tower cranes and "APARTAMENTY PREMIUM" sales banners;
  * holiday bungalows are candy-coloured with fairy lights along the eaves, plus the odd plastic flamingo on the lawn.
    Shops and kiosks get loud signs (GOFRY, LODY, KEBAB, ZAPIEKANKI, ...) and giant ice creams or beer mugs on the roof;
  * the streets have gold double-globe lamps, rows of palms with LED-wrapped trunks, warm marble paving, gold road
    lines, billboards, and gold welcome arches where the main roads enter the town;
  * the deptak (ul. Kościuszki and the promenades) has string lights across it and rows of stalls. Skwer Mieleńskich
    Osadników has a Ferris wheel. The artworks on the deptak are gold: walruses in sunglasses (the *morsy*, Mielno's
    winter sea bathers), the Queen of the Promenade and giant MIELNO letters;
  * the beach is packed with *parawany* (striped windbreak screens), with WOPR lifeguard towers, tiki beach bars and
    inflatable flamingos in the surf;
  * inside the resort the colour grade turns golden, more saturated and warmer at sunset. The district name turns
    gold, a welcome message appears as you arrive, and the resort's buildings are gold on the map.
* **Street furniture and details** from OSM points and lines: traffic lights on the real junctions,
  bus shelters with lit adverts, benches, fountains with lit jets (basins mapped as areas get a stone rim on their
  outline, fountains on ponds float), memorials and busts, artworks (statues on pedestals, Ryszard Moroz's Muzykanci,
  Hubert Marchlewicz's steel "Organy" pipes, carved stones), gazebos and picnic shelters, lanterns along the lit
  paths of parks, swans on park ponds with an island, city walls with battlements
  (Koszalin's medieval wall fragments), walls and hedges, and telecom masts. Ordinary mobile-phone masts are grey;
  the 87 m radio and TV tower on Góra Chełmska is red and white with aviation lights. There are also jetties with
  lamps at the marinas on Jezioro Jamno (Unieście, Jamno, Mielno), groynes, sailboats on the lake and striped
  umbrellas along the beaches.
* **About 17,500 roads and paths**: widths come from the road class and lane count, with centre and edge markings,
  red cycle paths, paved footways and pedestrian zones such as Rynek Staromiejski. The OSM `surface` tag gives
  each its paving: asphalt, slabs, setts, concrete plates, gravel or earth (unpaved roads have no markings). Zebra
  crossings are where the map has a crossing of a road that is not tagged as unmarked; the manholes are made up.
* **Land use**: parks, forests (including the woods of Góra Chełmska), farmland, lawns, meadows, heath, scrub,
  wetlands, cemeteries, allotments, water (Jezioro Jamno, Jezioro Lubiatowo, Dzierżęcinka and other streams),
  the Baltic Sea north of the real coastline, beaches, car parks and railways (including the narrow-gauge line).
  Main streets in built-up areas get pavements. Each kind of ground has its own surface, drawn in the shader:
  * every field grows one crop (cereal, rapeseed, maize, grass ley or fallow) in rows, with tractor tramlines;
  * lawns have mowing stripes and the odd daisy, meadows tufts of grass and wildflowers in early summer;
  * the forest floor is leaf litter, needles and moss; heath is heather that flowers purple in August;
  * beaches have wind ripples, shells, a line of washed-up wrack and wet sand at the waterline;
  * wetlands are sedge with reed streaks and pools of dark water, frozen in a hard winter;
  * allotment gardens are split into plots with vegetable beds between paths;
  * squares and car parks are paved, yards worn grass, industrial land gravel.
* **Trees**: individually mapped trees and tree rows, plus forests and parks filled procedurally (never on water).
  Forests take their mix from OSM `leaf_type`: spruces with tiered crowns, pines with flat crowns on tall orange
  trunks, birches, poplars and round broadleaf trees, the odd copper beech, and palms for the neon look. Trees that
  are natural monuments are big old broadleaf trees. Orchards are planted in rows.
* **Plants**: bushes under the trees and in parks and cemeteries, thickets on scrub, junipers on heath, reeds in
  marshes and along the shore, marram grass on the dunes behind the beach, fruit trees in the allotments and hay
  bales on some fields. They grow in clumps, and keep off roads, paths and buildings.
* **Traffic** drives on the real street graph. It respects one-way streets and roundabouts and keeps
  to the right-hand side (Polish traffic). It brakes for cars ahead and slows down for turns.
  A hard crash knocks a car out of traffic. It reaches as far as the render distance, up to 2.2 km from
  the player, and there are more cars where there are more and faster roads.
* **Pedestrians** walk along the real footpaths and pedestrian streets, and on the pavements of the streets in
  town. There are more of them in the pedestrian streets and in Mielno, fewer at night and in the rain. They wait at the kerb for
  cars, which stop for those already on the road, and jump out of the way of a car coming straight at them. Those
  who are hit fall over and get up again.
* **Trains** (see `src/world/railway/`) run on the real tracks between the real stations and halts
  (`railway=station` / `halt`), on the routes of the services that call there:
  * Polregio line 202 Słupsk – Sławno – Koszalin – Białogard – Szczecin and PKP Intercity on the same line,
  * line 402 Koszalin – Ustronie Morskie – Kołobrzeg, and on from Kołobrzeg through Trzebiatów towards Szczecin,
  * line 427 Koszalin – Mielno Koszalińskie,
  * line 404 Kołobrzeg – Karlino – Białogard – Szczecinek (a diesel unit), and PKP Intercity's trains to
    Kołobrzeg on the same line,
  * line 418 Darłowo – Sławno, running on to Słupsk (a diesel unit),
  * and the narrow-gauge Koszalińska Kolej Wąskotorowa from Koszalin Wąskotorowy to Rosnowo.

  Most of the lines are single track, so trains in opposite directions pass each other on the loops at the
  stations, as the real ones do, and on 23 made-up loops between them (`src/world/railway/loops.rs`), which let more
  trains run. Each train reserves the track ahead of it, and only one train may hold a stretch of track at a time.
  Trains run at five thirds of the tracks' `maxspeed`, up to 200 km/h, and slow down for curves. They stop at the
  real platforms (`railway=platform`), or at a made-up one beside the track where none is mapped, and they vanish
  where their line leaves the map and come back later. Stations get name boards, lamps and shelters on their
  platforms, and a brick station building where none is mapped. The mapped steps onto platforms become
  stairs: down a stairwell in the platform into the station's underpass (a footway tunnel the steps lead to, built
  only where the tracks over it already stand high, as in Koszalin, because the world raises what passes over a
  tunnel and cannot sink the tunnel below the ground), or down beside the platform. A platform's top follows the
  tracks on both its sides, smoothed. Platforms high up on an embankment with no stairs mapped get stairs or a ramp
  at one end, wherever there is room clear of the tracks. The level crossings are on the real nodes
  where a road meets a track, with St Andrew's crosses, lights that flash and barriers that come down as a
  train approaches.
* **HUD**: the current street name (real OSM names) and district/osiedle (for example Śródmieście,
  Osiedle Na Skarpie, Rokosowo, or Jamno, which has been part of Koszalin since 2010), or the village or town
  outside the city (Mielno, Unieście, Łazy), a minimap and a full city map. On the full map, street names follow
  the direction of each street. Main roads are labelled first, and residential streets appear as you zoom in.
  Zoomed in, the map and minimap are drawn as vector geometry on the GPU, so they stay sharp down to
  individual building outlines and footpaths. Even the smallest named streets and paths are labelled at maximum zoom.

## Sources for the park and the Filharmonia

* "Rewitalizacja Parku Książąt Pomorskich „A" w Koszalinie" (koszalin.pl, EU project card), on the 2011–2012
  revitalisation: the two-basin fountain with LED-lit jets, the floating fountain lit from under the water, the
  lighting, gazebos and benches.
* "Pierwsi goście w Filharmonii Koszalińskiej" and the project card "Filharmonia Koszalińska im. Stanisława Moniuszki
  w Koszalinie" (koszalin.pl), on the design: the site, the storeys, the layout, the entrance on Piastowska, the
  materials and the hall breaking out through the glass.
* OSM: the fountain's outline, the pond and its island, the sculptures, the bust, the gazebo and the trees.

## Sources for the Politechnika models

* Wikimedia Commons, category "Koszalin University of Technology" (CC licences): "Koszalin University of Technology
  2010-08.jpg", "Technical University of Koszalin.jpg", "Politechnika koszalińska blok e.jpg", "Politechnika
  koszalińska tyły.jpg", "Politechnika Koszalińska-ekonomia i zarzadzanie.jpg",
  "Plomienne ptaki.Wladyslaw.Hasior.Koszalin.JPG" and "Hala widowiskowo-sportowa koszalin.jpg".
* The university brochure "Koszalin and Its University" (tu.koszalin.pl), with the illustrated plans of all three campuses.
* "Rozbudowa kampusu Politechniki Koszalińskiej przy ul. Śniadeckich" (tu.koszalin.pl), about the 2007–2012 expansion.