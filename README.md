# GTA Pomerania

An open-world driving game set in **Koszalin, Poland** and the coast around **Jezioro Jamno**, written in Rust.
It is loosely inspired by GTA, but it is not a clone: you drive around a faithful
3D model of the real city, take any car you like and explore.

The whole city is built from real **OpenStreetMap** data, so the streets, building
footprints, parks, forests, lakes, railway lines and district names all match the real Koszalin.

## Running

```sh
cargo run --release
```

The map data (`assets/koszalin.json`, about 33 MB) is already included. The most reliable way to refresh it
with the latest OSM data is the Geofabrik extract of the Zachodniopomorskie voivodeship (about 100 MB). The
script downloads it, verifies its checksum and converts it with the small Rust tool in `tools/pbf2json`, which is
built on first use. On Windows with the GNU toolchain it falls back to the MSVC toolchain.

```sh
./scripts/fetch_geofabrik.sh        # Linux / macOS / Git Bash
.\scripts\fetch_geofabrik.ps1       # Windows PowerShell
```

Pass `--no-download` (`-NoDownload` in PowerShell) to convert an extract you have already downloaded.

The bounding box (54.140–54.318 N, 16.040–16.285 E: Koszalin, Jamno, the lake, Mielno and the Baltic
coast) and the feature selection are in `scripts/query.overpassql`. The converter reads both from that file.
The same data can also be queried from the Overpass API when its public servers aren't overloaded:

```sh
./scripts/fetch_map.sh        # Linux / macOS / Git Bash
.\scripts\fetch_map.ps1       # Windows PowerShell
```

If the Overpass servers time out on the full query, it can be downloaded in tiles. Finished tiles are cached in
`target/osm-tiles`, so an interrupted run resumes where it stopped:

```sh
python scripts/fetch_tiles.py 3     # 3×3 tiles, merged into assets/koszalin.json
```

## Controls

| Key | Action |
|---|---|
| W / S or ↑ / ↓ | accelerate / brake, reverse |
| A / D or ← / → | steer |
| Space | handbrake (drift) |
| F / Enter | get in / out of a car; you can take any car, including traffic |
| Shift | sprint (on foot) |
| V / C | camera mode: chase / far / bonnet / top-down |
| Mouse drag, wheel | look around, camera distance |
| M | full map of Koszalin with street names (wheel: zoom, drag: pan) |
| N | spawn a car in front of you |
| R | put the car back on the nearest road |
| 1–9, 0 | teleport: Rynek Staromiejski, Dworzec PKP, Amfiteatr, Politechnika (Śniadeckich campus), Góra Chełmska, Bałtycki Teatr Dramatyczny, Os. Unii Europejskiej, Katedra, Jamno, Mielno (Jezioro Jamno) |
| T (hold) | fast-forward the time of day (one game hour per second, also while paused) |
| P | pause / resume the passage of time |
| H / F1 | help |

## What is modelled from real data

* **Buildings** with their real footprints. Heights come from `height` and
  `building:levels` tags where they exist, otherwise from the building type.
  `building:colour` and `roof:colour` tags are used. Each building gets one of ten procedural facade styles
  chosen from its type, size, shape and location: detached house, tenement with cornices and string courses,
  prefab block (wielka płyta) with balconies, glass office, corrugated industrial hall, Gothic brick with
  stained-glass lancets, plain brick, storefront, half-timbered (Fachwerk) and modernist. Street-facing ground
  floors get shop neon and striped awnings; roofs get chimneys, vents, aerials, parapets and neon trims.
* **Hand-modelled landmarks**, built on top of their real OSM footprints and placed automatically by name and tags
  (see `src/landmarks.rs`):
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
  * **Politechnika Koszalińska**, all three campuses, modelled from photographs and the university's own campus
    illustration on the real OSM footprints (see `src/campus.rs`)
* **Politechnika Koszalińska**, all three campuses, modelled from photographs and the university's own campus
  illustration on the real OSM footprints (see `src/campus.rs`):
  * **Śniadeckich 2** (main campus, teleport key 4): the two 8-storey slabs on a red ground floor. The north slab (C)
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
* **Mielno and Unieście** (see `src/mielno.rs`), the seaside resort on the spit between Jezioro Jamno and the Baltic,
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
  bus shelters with lit adverts, benches, fountains with lit jets, memorials, city walls with battlements
  (Koszalin's medieval wall fragments), walls and hedges, and telecom masts. Ordinary mobile-phone masts are grey;
  the 87 m radio and TV tower on Góra Chełmska is red and white with aviation lights. There are also jetties with
  lamps at the marinas on Jezioro Jamno (Unieście, Jamno, Mielno), groynes, sailboats on the lake and striped
  umbrellas along the beaches.
* **About 17,500 roads and paths**: widths come from the road class and lane count, with centre and edge markings,
  red cycle paths, paved footways and pedestrian zones such as Rynek Staromiejski.
* **Land use**: parks, forests (including the woods of Góra Chełmska), farmland with crop rows, lawns with
  mowing stripes, cemeteries, allotments, water (Jezioro Jamno, Jezioro Lubiatowo, Dzierżęcinka and other streams),
  the Baltic Sea north of the real coastline, beaches, car parks and railways (including the narrow-gauge line).
  Main streets in built-up areas get pavements.
* **Trees**: individually mapped trees, plus forests and parks filled procedurally, with conifers, birches,
  poplars, broadleaf trees, the odd copper beech, and palms for the neon look.
* **Traffic** drives on the real street graph. It respects one-way streets and roundabouts and keeps
  to the right-hand side (Polish traffic). It brakes for cars ahead and slows down for turns.
  A hard crash knocks a car out of traffic.
* **HUD**: the current street name (real OSM names) and district/osiedle (for example Śródmieście,
  Osiedle Na Skarpie, Rokosowo, or Jamno, which has been part of Koszalin since 2010), or the village or town
  outside the city (Mielno, Unieście, Łazy), a minimap and a full city map. On the full map, street names follow
  the direction of each street. Main roads are labelled first, and residential streets appear as you zoom in.
  Zoomed in, the map and minimap are drawn as vector geometry on the GPU, so they stay sharp down to
  individual building outlines and footpaths. Even the smallest named streets and paths are labelled at maximum zoom.

## Look

The city runs through a full day and night cycle (one game minute per real second, so a day takes 24 minutes;
the clock is in the top-right corner). The game starts at 18:00, just before the neon-soaked dusk: a pink-to-indigo
sky with a striped retro sun on the horizon, stars and cloud streaks. The sun and a full moon follow a real solar path
over Koszalin (early autumn, solar time). The sky, haze and colour grade blend between four moods: a peach dawn, a
pastel turquoise day with a pink horizon haze, the pink-orange dusk and a violet night with a magenta city glow.
Walls, roofs and cars are lit from the side the sun is on (by the moon, more softly, at night), so the light moves
around the buildings during the day. Street lamps, headlights and most windows switch on as the sun gets low; shop neon and underglow stay on all day.
Other details: pastel art-deco facades with lit windows, shop-front neon and
glowing rooftop trims; wet asphalt and water that reflect the sky; coloured street lamps with
pools of light; palm trees; glowing car lights, headlight beams and neon underglow; and a pink/cyan
HUD with a dark neon map.

## Limitations

* The terrain is flat. Real Koszalin is hilly (Góra Chełmska is 137 m high), so the observation tower stands on level ground.
  Adding elevation would need a DEM data source.
* Landmark shapes follow published descriptions and photos, not measured drawings, so proportions and roof colours are approximate.
* The Politechnika buildings are not measured. Their heights come from storey counts, and the window rhythm is the
  generic facade pattern.
* Bridges and tunnels are drawn at ground level.
* There are no pedestrians, police or missions; this version is purely about driving and exploring.

## Code layout

| File | Purpose |
|---|---|
| `src/osm.rs` | loads Overpass JSON, projects lat/lon to local metres, assembles multipolygons |
| `src/geom.rs` | 2D geometry: triangulation (earcut), OBB, spatial hash grid |
| `src/world.rs` | builds the city: road ribbons, pavements, land use, trees, the sea, collision walls, road graph |
| `src/buildings.rs` | generic buildings: style selection, facade styles, roofs, balconies, awnings, rooftop details |
| `src/landmarks.rs` | hand-modelled landmarks (cathedral, town hall, chapel, amphitheatre, observation tower, churches) |
| `src/mielno.rs` | the Mielno resort: zone and colour mood, restyled hotels, bungalows and kiosks, lamps and LED palms, the deptak, Ferris wheel, statues, billboards, arches and the beach |
| `src/campus.rs` | Politechnika Koszalińska: the Śniadeckich, Kwiatkowskiego and Racławicka campuses, the sports hall, Hasior's "Płomienne ptaki" |
| `src/props.rs` | street furniture, walls, piers, masts, boats, beach umbrellas, sea polygon from the coastline |
| `src/daynight.rs` | day and night cycle: sun and moon path, sky palettes, colour grade and city lights by time of day |
| `src/render.rs` | miniquad renderer: sky shader, static GPU chunks, frustum culling, sky-coloured fog, colour grading, procedural windows and neon, reflective materials, additive glow pass |
| `src/vehicle.rs` | car models, arcade driving physics, AI traffic |
| `src/hud.rs` | map overview texture plus vector map for close zoom, minimap, full map with street labels, text |
| `src/main.rs` | game loop, input, camera, traffic spawning |
| `tools/pbf2json` | separate tool: converts an `.osm.pbf` extract into the game's Overpass-style JSON |

Debug flags for automated screenshots:
`--screenshot out.png --frames 120 --at 3 --cam far --yaw 90 --zoom 4 --pitch 20 --throttle 1 --steer 0.3 --map --map-zoom 4`.
`--at` uses the same numbers as the teleport keys (1–9, 0). `--pos 54.2628,16.0560` starts at the road nearest to a
latitude and longitude. `--eye lat,lon,height --look lat,lon,height` fixes the camera anywhere, for close-ups.
`--time 12` or `--time 21:30` sets the starting time of day.

## Licence of the data

Map data © OpenStreetMap contributors, available under the Open Database License (ODbL).
