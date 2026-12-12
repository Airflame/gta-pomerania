# GTA Pomerania

An open-world driving game set in **Koszalin, Poland** and the coast around **Jezioro Jamno**, written in Rust.
It is loosely inspired by GTA, but it is not a clone: you drive around a faithful
3D model of the real city, take any car you like and explore.

The whole city is built from real **OpenStreetMap** data, so the streets, building
footprints, parks, forests, lakes, railway lines and district names all match the real Koszalin. The ground
follows a real elevation model, so Góra Chełmska rises 137 m above the city, roads climb and dip with the
hills, and bridges, viaducts and underpasses are lifted or sunk to match.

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

The elevation model (`assets/koszalin_dem.bin`, about 2 MB) is included too. The `tools/dem` tool rebuilds it from
the public [Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) on AWS (Terrarium PNGs, z13 averaged to a
grid of about 22 m). It reads the bounding box from `scripts/query.overpassql`, adds a 3 km margin and caches the
tiles in `target/dem-tiles`; `--preview relief.png` also writes a shaded relief picture. If the file is missing,
the game prints a note and the world is flat.

```sh
cargo run --release --manifest-path tools/dem/Cargo.toml
```

In the game the heights are smoothed onto a 20 m grid, the sea is set to sea level and each lake is levelled to its
shore. Roads and railways tagged as bridges get straight decks with piers, slab sides and parapets; the lines they
pass over keep their ground level, and the approaches rise on grass embankments with guard rails. Roads in tunnels
stay at ground level, the line above is raised over them and the passage under it gets walls, a light strip and a roof.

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
| Esc | pause menu: resume, settings (render distance, season, weather; saved to `settings.json`), quit |
| N | spawn a car in front of you |
| J | spawn a plane in front of you |
| R | put the car back on the nearest road |
| 1–9, 0 | teleport: Rynek Staromiejski, Dworzec PKP, Amfiteatr, Politechnika (Śniadeckich campus), Góra Chełmska, Bałtycki Teatr Dramatyczny, Os. Unii Europejskiej, Katedra, Jamno, Mielno (Jezioro Jamno) |
| T (hold) | fast-forward the time of day and the calendar (one game hour per second, also while paused) |
| P | pause / resume the passage of time |
| K | weather: Auto (changes by itself), then clear, cloudy, rain, thunderstorm, fog, snow |
| L | season: Auto (the calendar runs), then spring, summer, autumn, winter |
| H / F1 | help |

### Flying

Press J for a light prop plane, get in with F and take off along a straight street: open the throttle, and once
past about 72 km/h pull up. Buildings and other structures are solid, so stay above the roofs; trees and street lamps
are not. Touch down gently (wings level, nose not pointing down) or the landing is a hard one. You can only get out on
the ground.

| Key | Action |
|---|---|
| W / S | throttle up / down (S also brakes on the ground) |
| A / D or ← / → | bank and turn (steer on the ground) |
| Space / ↓ | pull up |
| Shift / ↑ | push the nose down |

The HUD shows the airspeed, the height above the ground and the throttle, and warns when the plane is about to stall.

## What is modelled from real data

See [docs/real-data.md](docs/real-data.md): buildings and hand-modelled landmarks, the Politechnika campuses,
the Mielno resort, street furniture, roads, land use, trees, traffic and the HUD.

## Look

The city runs through a full day and night cycle (one game minute per real second, so a day takes 24 minutes;
the clock is in the top-right corner). The game starts three quarters of an hour before sunset, just before the neon-soaked dusk: a pink-to-indigo
sky with a striped retro sun on the horizon and cloud streaks. After dusk the stars come out: thousands of twinkling
stars in a few colours, the brightest with a soft glint, a faint Milky Way and Polaris in the north; the whole sky turns about
the pole as the hours pass. The sun and a full moon follow a real solar path
over Koszalin (for the date in the game's calendar, solar time). The sky, haze and colour grade blend between four moods: a peach dawn, a
pastel turquoise day with a pink horizon haze, the pink-orange dusk and a violet night with a magenta city glow.
Walls, roofs and cars are lit from the side the sun is on (by the moon, more softly, at night), so the light moves
around the buildings during the day. Street lamps, headlights and most windows switch on as the sun gets low; shop neon and underglow stay on all day.
Other details: pastel art-deco facades with lit windows, shop-front neon and
glowing rooftop trims; wet asphalt and water that reflect the sky; coloured street lamps with
pools of light; palm trees; glowing car lights, headlight beams and neon underglow; and a pink/cyan
HUD with a dark neon map.

### Seasons and weather

The calendar starts on today's date and runs a month per game day (24 real minutes), so the seasons go round in about
five hours of play; holding a season in Settings or with L stops it there (at the end of April, mid-July, mid-October
or late January). The date, the temperature and the weather are under the clock. The year moves the sun: long, high summer days
and short winter ones where the sun barely clears the roofs. Deciduous trees bud in April, blossom pink and white
in spring, turn orange and red in October and stand bare from late November to April; conifers and palms stay green. Lawns
are fresh in spring, lush in summer and straw-coloured in a dry August; fields go from bare soil to green shoots,
yellow rapeseed, golden wheat and stubble.

The weather changes by itself after anything from half an hour (a thunderstorm) to six game hours (a clear spell), with odds that follow the season and the hour: showers and
thunderstorms in summer, fog in autumn mornings, snow only when it is cold enough (rain falls as snow below freezing).
Clouds drift across the sky in the wind and the light under them goes flat and grey; in rain and snow the far city
fades into the murk. Rain falls in streaks that slant with the wind and your speed, the streets get wet and
reflective, puddles collect and ripple, and they dry slowly afterwards. Snow flutters down, settles on roofs, lawns,
fields and tree tops, turns to slush on the roads, and melts when it warms up; lakes freeze in a hard winter.
Thunderstorms bring lightning: a forked bolt over the horizon and a flash that lights up the whole city. Wet roads
and snow reduce grip and braking (ice most of all), and traffic drives more carefully in bad weather and fog.

The loading screen is a comic-panel collage of photos of Koszalin, Mielno and Jezioro Jamno from Wikimedia Commons,
redrawn in the same neon-sunset style: painterly patches, sunset skies, turquoise water, ink outlines and halftone
shadows. The `tools/loading_art` tool downloads the photos and rebuilds the picture:

```sh
cargo run --release --manifest-path tools/loading_art/Cargo.toml
```

## Limitations

* The elevation model has a resolution of about 20 m, so small cuttings, dykes and kerb-level detail are smoothed away,
  and tree canopy can make wooded ground a few metres too high.
* Landmark shapes follow published descriptions and photos, not measured drawings, so proportions and roof colours are approximate.
* The Politechnika buildings are not measured. Their heights come from storey counts, and the window rhythm is the
  generic facade pattern.
* Bridge heights are worked out from OSM tags (`bridge`, `tunnel`, `layer`) and the network, not from surveyed
  clearances, so interchange ramps are approximate. Long tunnels are not modelled as cut-and-cover tubes under a hill;
  their road just stays on the ground.
* There are no pedestrians, police or missions; this version is purely about driving and exploring.

## Code layout

| File | Purpose |
|---|---|
| `src/osm.rs` | loads Overpass JSON, projects lat/lon to local metres, assembles multipolygons |
| `src/terrain.rs` | elevation model: loads the DEM, smooths it, levels the sea and lakes, builds the ground mesh |
| `src/elevation.rs` | bridges and tunnels: finds crossings, solves the height of each road and railway, builds decks, piers, embankments and tunnel portals |
| `src/geom.rs` | 2D geometry: triangulation (earcut), OBB, spatial hash grid |
| `src/world.rs` | builds the city: road ribbons, pavements, land use, trees, the sea, collision walls, skyline for planes, road graph |
| `src/buildings.rs` | generic buildings: style selection, facade styles, roofs, balconies, awnings, rooftop details |
| `src/landmarks.rs` | hand-modelled landmarks (cathedral, town hall, chapel, amphitheatre, observation tower, churches) |
| `src/mielno.rs` | the Mielno resort: zone and colour mood, restyled hotels, bungalows and kiosks, lamps and LED palms, the deptak, Ferris wheel, statues, billboards, arches and the beach |
| `src/park.rs` | Park Książąt Pomorskich (fountains, sculptures, gazebo, lanterns, swans, old trees) and the Filharmonia Koszalińska |
| `src/campus.rs` | Politechnika Koszalińska: the Śniadeckich, Kwiatkowskiego and Racławicka campuses, the sports hall, Hasior's "Płomienne ptaki" |
| `src/props.rs` | street furniture, walls, piers, masts, boats, beach umbrellas, sea polygon from the coastline |
| `src/daynight.rs` | day and night cycle: sun and moon path, sky palettes, colour grade and city lights by time of day |
| `src/season.rs` | the calendar: date, sun declination, mean temperature, leaf, lawn and field colours through the year |
| `src/weather.rs` | weather: changes with seasonal odds, clouds, rain, snow, fog, lightning, wet roads, snow cover and ice, grip |
| `src/render.rs` | miniquad renderer: sky shader, static GPU chunks, frustum culling, sky-coloured fog, colour grading, procedural windows and neon, reflective materials, additive glow pass |
| `src/vehicle.rs` | car and plane models, arcade driving and flight physics, AI traffic |
| `src/hud.rs` | map overview texture plus vector map for close zoom, minimap, full map with street labels, text |
| `src/main.rs` | game loop, input, camera, traffic spawning |
| `tools/pbf2json` | separate tool: converts an `.osm.pbf` extract into the game's Overpass-style JSON |
| `tools/dem` | separate tool: builds `assets/koszalin_dem.bin` from Terrain Tiles |
| `tools/loading_art` | separate tool: builds the loading screen collage `assets/loading.png` from photos on Wikimedia Commons |

Debug flags for automated screenshots:
`--screenshot out.png --frames 120 --at 3 --cam far --yaw 90 --zoom 4 --pitch 20 --throttle 1 --steer 0.3 --map --map-zoom 4`
(`--menu` or `--menu settings` opens the pause menu).
`--at` uses the same numbers as the teleport keys (1–9, 0). `--pos 54.2628,16.0560` starts at the road nearest to a
latitude and longitude. `--eye lat,lon,height --look lat,lon,height` fixes the camera anywhere, for close-ups;
both heights are metres above the ground there.
`--time 12` or `--time 21:30` sets the starting time of day. `--season winter` and `--weather rain` hold a season or
the weather (`auto` lets them change; both are also kept in `settings.json`), and `--date 07-15` starts the calendar on a
given day. Screenshots use a fixed seed for the weather, so they come out the same each time. `--fly 120` starts in a plane flying 120 m up
(`--fly 0`: parked on the road; `--throttle` then opens the throttle).

## Licence of the data

Map data © OpenStreetMap contributors, available under the Open Database License (ODbL).

Elevation data from the Terrain Tiles dataset (Mapzen / Amazon Web Services). Europe terrain data produced using
Copernicus data and information funded by the European Union - EU-DEM layers; global GMTED2010 and SRTM terrain data
courtesy of the U.S. Geological Survey; global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration.

The loading screen picture is based on photos from Wikimedia Commons and is licensed under CC BY-SA 4.0; the
photographers and licences are listed in [assets/loading-credits.md](assets/loading-credits.md).
