# GTA Pomerania

An open-world driving game written in Rust set in **Koszalin, Poland**, the coast around **Jezioro Jamno** and the whole of
**powiat koszaliński** around them (Mielno, Sianów, Polanów, Bobolice, Będzino, Biesiekierz, Manowo, Świeszyno),
with its neighbours on the coast: **powiat kołobrzeski** to the west (Kołobrzeg, Ustronie Morskie, Dygowo, Gościno,
Rymań, Siemyśl) and **powiat sławieński** to the north-east (Darłowo, Sławno, Postomino, Malechowo), plus some towns
from powiat białogardzki (Białogard, Karlino, Tychowo). It is loosely inspired by GTA Vice City
aesthetically. You drive around a faithful 3D model of the region (7790 km²: a rectangle roughly 99 km east to west
by 78 km north to south), take any car or aircraft you like and explore.

The whole city is built from real **OpenStreetMap** data, so the streets, building
footprints, parks, forests, lakes, railway lines and district names all match the real places. The ground
follows a real elevation model, so Góra Chełmska rises 137 m above the city, roads climb and dip with the
hills, and bridges, viaducts and underpasses are lifted or sunk to match.

<table>
  <tr>
    <td width="33%"><a href="docs/screenshots/loading.jpg"><img src="docs/screenshots/loading.jpg" alt="The loading screen"></a></td>
    <td width="33%"><a href="docs/screenshots/town-hall.jpg"><img src="docs/screenshots/town-hall.jpg" alt="The town hall on Rynek Staromiejski at dusk"></a></td>
    <td width="33%"><a href="docs/screenshots/mielno-flight.jpg"><img src="docs/screenshots/mielno-flight.jpg" alt="Flying over Mielno between the sea and Jezioro Jamno"></a></td>
  </tr>
  <tr>
    <td width="33%"><a href="docs/screenshots/gora-chelmska.jpg"><img src="docs/screenshots/gora-chelmska.jpg" alt="Autumn on Góra Chełmska"></a></td>
    <td width="33%"><a href="docs/screenshots/rain.jpg"><img src="docs/screenshots/rain.jpg" alt="Rain in the city centre"></a></td>
    <td width="33%"><a href="docs/screenshots/winter.jpg"><img src="docs/screenshots/winter.jpg" alt="Snow on Bolesława Chrobrego"></a></td>
  </tr>
  <tr>
    <td width="33%"><a href="docs/screenshots/night.jpg"><img src="docs/screenshots/night.jpg" alt="A summer night by the railway station"></a></td>
    <td width="33%"><a href="docs/screenshots/saucer.jpg"><img src="docs/screenshots/saucer.jpg" alt="A flying saucer with its tractor beam over the city"></a></td>
    <td width="33%"><a href="docs/screenshots/map.jpg"><img src="docs/screenshots/map.jpg" alt="The full-screen map of powiat koszaliński"></a></td>
  </tr>
</table>

## Running

```sh
cargo run --release
```

The map data (about 205 MB) is already included, split into parts of at most 45 MB so that each stays under
GitHub's file size limit: `assets/koszalin.json`, then `assets/koszalin-2.json` to `assets/koszalin-5.json`. The
game reads them one after another. The most reliable way to refresh it
with the latest OSM data is the Geofabrik extract of the Zachodniopomorskie voivodeship (about 100 MB). The
script downloads it, verifies its checksum and converts it with the small Rust tool in `tools/pbf2json`, which is
built on first use. On Windows with the GNU toolchain it falls back to the MSVC toolchain.

```sh
./scripts/fetch_geofabrik.sh        # Linux / macOS / Git Bash
.\scripts\fetch_geofabrik.ps1       # Windows PowerShell
```

Pass `--no-download` (`-NoDownload` in PowerShell) to convert an extract you have already downloaded.

The bounding box (53.870–54.575 N, 15.345–16.870 E: the powiats koszaliński, kołobrzeski and sławieński, and the
Baltic coast in front of them) and the feature selection are in `scripts/query.overpassql`. The converter reads both from that
file, and splits its output into parts when it is larger than 45 MB.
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

These two write the whole map into one file (and remove the parts of a split one), which is fine to play
with but too large to commit to GitHub.

The elevation model (`assets/koszalin_dem.bin`, about 36 MB) is included too. The `tools/dem` tool rebuilds it from
the public [Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) on AWS (Terrarium PNGs, z13 averaged to a
grid of about 22 m). It reads the bounding box from `scripts/query.overpassql`, adds a 3 km margin and caches the
tiles in `target/dem-tiles`; `--preview relief.png` also writes a shaded relief picture. If the file is missing,
the game prints a note and the world is flat.

```sh
cargo run --release --manifest-path tools/dem/Cargo.toml
```

In the game the heights are smoothed onto a 20 m grid, the sea is set to sea level, each lake is levelled to its
shore, and the ground under the shopping malls is graded flat. The lakes and the sea get beds under their surfaces,
deeper the further from the shore: the Baltic shelves gently out to about 20 m with a sandbar off the beach, and each
lake is deeper the larger it is (Jamno, a shallow lagoon, a few metres). Roads and railways tagged as bridges get straight decks with piers, slab sides and parapets; the lines they
pass over keep their ground level, and the approaches rise on grass embankments with guard rails. Roads in tunnels
stay at ground level, the line above is raised over them and the passage under it gets walls, a light strip and a roof.

## Controls

| Key | Action |
|---|---|
| W / S or ↑ / ↓ | accelerate / brake, reverse |
| A / D or ← / → | steer |
| Space | handbrake (drift) |
| F / Enter | get in / out of a car; you can take any car, including traffic; board a train standing at a platform, or get off |
| V / C | camera mode: chase / far / bonnet / top-down (on foot: over the shoulder / far / first person / top-down) |
| Mouse, wheel | look around the car (the camera swings back behind it when the mouse stands still), camera distance |
| M | full map of the region (wheel: zoom, drag: pan): the city, towns and villages, and zoomed in the districts and street names; lakes and rivers; the borders of the powiats and gminas |
| R (on the map) | railway map: only the railway lines, the stations and the trains on their way |
| Esc | pause menu: resume, settings (render distance, mouse sensitivity, season, weather; saved to `settings.json`), quit |
| N | spawn a car in front of you |
| J | spawn a plane in front of you |
| R | put the car back on the nearest road |
| 1–9, 0 | teleport: Rynek Staromiejski, Dworzec PKP, Amfiteatr, Politechnika (Śniadeckich campus), Góra Chełmska, Bałtycki Teatr Dramatyczny, Os. Unii Europejskiej, Katedra, Jamno, Mielno (Jezioro Jamno) |
| T (hold) | fast-forward the time of day and the calendar (one game hour per second, also while paused) |
| P | pause / resume the passage of time |
| K | weather: Auto (changes by itself), then clear, cloudy, rain, thunderstorm, fog, snow |
| L | season: Auto (the calendar runs), then spring, summer, autumn, winter |
| , / . | radio: previous / next station, in a vehicle (your own music: see [docs/radio.md](docs/radio.md)) |
| H / F1 | help |

### On foot

Get out of the car with F and walk as in a first-person game: the mouse pointer is caught, and moving the mouse turns
you and looks up and down. It is let go for the map, the pause menu and when another window is in front.

Walk into a lake or the sea and you wade, slower the deeper it gets; once it is deeper than your chest you swim:
treading water when you stop, the crawl when you move, riding up and down the sea's waves. A car driven into the
water rolls down onto the bed, and if the water rises over its wheels the engine drowns (R tows it back to a road).

| Key | Action |
|---|---|
| W / S or ↑ / ↓ | walk forward / back |
| A / D or ← / → | step left / right |
| Shift | sprint |
| Mouse | turn and look up and down (the sensitivity is in the settings) |
| Middle mouse button (hold) | look around without turning; let go and the view swings back |

### Trains

Trains run on the real lines between the real stations. Walk onto a platform to see the next departures. In
Koszalin the platforms stand high on the embankment: go down the stairs into the underpass and up to the other
platform, as at the real station. Other high platforms have their mapped stairs, or stairs or a ramp at one end. When a
train stands at the platform, press F to board it and ride along. Press F again at a stop to get off onto the
platform. Press E to take over the driving: W powers, S brakes, and it is up to you to stop at the platforms. Press
E again and the driver takes over. Cars wait at the level crossings while the barriers are down. Trains do not
stop for anything on the track, so they push cars aside. The railway map (M, then R) shows the lines in their colours,
the stations, and where every train is and where it goes.

| Key | Action |
|---|---|
| F | board a train standing at the platform / get off at a stop |
| E | take over the driving / hand it back |
| W / S | driving: power / brake |

### Flying

Press J for a light prop plane, get in with F and take off along a straight street: open the throttle, and once
past about 72 km/h pull up. Buildings and other structures are solid, so stay above the roofs; trees and street lamps
are not. Touch down gently (wings level, nose not pointing down) or the landing is a hard one; touch down on water
and the plane ditches, leaving you to swim for the shore. You can only get out on the ground.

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
glowing rooftop trims; wet asphalt that reflects the sky; clear water over sandy beds, turquoise in the shallows
and deep blue further out, mirroring the sky at low angles, glittering in the sun and the moonlight, with light
rippling over the bed; the Baltic's waves rolling in with the wind and breaking in foam on the beach; coloured street lamps with
pools of light; palm trees; glowing car lights, headlight beams and neon underglow; and a pink/cyan
HUD with a dark neon map, which names places, lakes, rivers and streets and marks the borders of the powiats
(orange) and gminas (pale amber).

Every vehicle has a radio. The game comes without songs, so you fill the stations with your own music: open
`tools/radio` (`cargo run --release --manifest-path tools/radio/Cargo.toml`) and drop folders of music on its window.
The stations broadcast all the time, as in GTA. See [docs/radio.md](docs/radio.md).

The city also goes through the seasons and the weather changes: see [docs/seasons-weather.md](docs/seasons-weather.md)
for the calendar, the trees, lawns and fields through the year, rain, snow, fog, thunderstorms and their effect on driving.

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
* Trains follow the real routes and stopping patterns, but not the real timetable: they run evenly spaced, as many
  as the line has, and turn back at once at the end of the line on the map. Freight trains are left out.
* There are no pedestrians, police or missions; this version is purely about driving and exploring.

## Code layout

Each module starts with a comment saying what is in it and how it is divided.

| Module | Purpose |
|---|---|
| `src/main.rs` | startup: loads the map data and the elevation, builds the world, starts the game |
| `src/cli.rs` | command-line options (the debug flags below) |
| `src/settings.rs` | the settings saved in `settings.json` |
| `src/radio/` | the radio heard in vehicles: the stations' `library` (shared with `tools/radio`), the live `schedule`, the sound output (`player`) |
| `src/osm.rs` | loads Overpass JSON, projects lat/lon to local metres, assembles multipolygons and the borders of the powiats and gminas |
| `src/terrain/` | elevation model: loads the DEM (`dem`), smooths it and levels the sea, lakes and building pads (`levelling`), digs the beds of the lakes and the sea and builds the water map (`bed`), cuts ground layers along its triangles (`conform`), builds the ground mesh (`ground`) |
| `src/water/` | the water's surface: the levels of the lakes and the sea, what is in the water at a point, and the sea's rolling `waves` |
| `src/geometry.rs` | 2D geometry: triangulation (earcut), OBB, spatial hash grid, smoothstep and angle helpers |
| `src/parallel.rs` | runs world-building work on all cores |
| `src/world/` | builds the city from the map: road ribbons and markings (`roads`, `ribbons`, `lines`), bridges and tunnels (`elevation`, `structures`), land use (`areas`), trees, bushes, reeds and grass and where they grow (`vegetation`), street lamps, the road graph for the traffic, the skyline for aircraft, street names and districts (`places`, `queries`), the names of lakes and rivers on the map (`water_names`), buildings that can be walked into (`indoor`), the 2D map (`map2d`), the GPU chunks and the regions they are grouped in (`chunks`), loading the regions around the camera on a worker thread (`streaming`), and the `railway`: the track graph, the stations and platforms, the stairs, ramps and underpasses up to them, the level crossings and the services' routes |
| `src/scenery/` | what stands in the world: generic `buildings` (styles, roofs, details), street furniture, walls, piers and boats (`props`), the hand-modelled `landmarks`, the `campus` of Politechnika Koszalińska, the `park` with the Filharmonia, the `mielno` resort, the shopping `malls` Forum and Emka (outside and in), railway `stations` (platforms, their stairs, ramps and underpasses, station buildings, level crossings); shared mesh `shapes` and `lettering` |
| `src/environment/` | the sky and the climate: the day and night cycle (`daynight`), the calendar (`season`), and the `weather` (spells, lightning, its look on the sky and the light, rain and snow) |
| `src/render/` | miniquad renderer: meshes, GPU chunks, frustum culling, shader uniforms, the precipitation pass, the `water` pass (lakes, rivers and the sea with its waves); GLSL shaders in `src/render/shaders/` (`nature.glsl`: the ground covers and foliage colours) |
| `src/vehicle/` | vehicles: kinds, ground contact and collisions; `car` (driving, driving into the water, AI traffic, models), `aircraft` (flight, tractor beam, models) and `train` (consists, running to the timetable on reserved track, models) |
| `src/game/` | the game loop: camera, input (`controls`, the mouse `pointer`), walking, wading and swimming (`on_foot`), the jointed and animated `person`, the player's and parked vehicles, traffic around the player, the `trains` (riding and driving them, the level crossings, the departure boards), teleports, drawing the scene and the HUD (`scene`, `overlay`) |
| `src/ui/` | the HUD (neon text, logo, fonts, text cache), the window `icon`, the minimap and full map (`map/`: borders, the names of places, lakes, rivers and streets, and the `railway` map), the menus, the loading screen |
| `tools/pbf2json` | separate tool: converts an `.osm.pbf` extract into the game's Overpass-style JSON |
| `tools/dem` | separate tool: builds `assets/koszalin_dem.bin` from Terrain Tiles |
| `tools/loading_art` | separate tool: builds the loading screen collage `assets/loading.png` from photos on Wikimedia Commons |
| `tools/radio` | separate tool: a window to drop your own music on and set up the radio stations (`radio/stations.json`), or the same as commands |

Debug flags for automated screenshots:
`--screenshot out.png --frames 120 --at 3 --cam far --yaw 90 --zoom 4 --pitch 20 --throttle 1 --steer 0.3 --map --map-zoom 4`
(`--map railway` opens the railway map; `--menu` or `--menu settings` opens the pause menu; `--loading` takes the screenshot of the loading screen).
`--at` uses the same numbers as the teleport keys (1–9, 0). `--pos 54.2628,16.0560` starts at the road nearest to a
latitude and longitude. `--eye lat,lon,height --look lat,lon,height` fixes the camera anywhere, for close-ups;
both heights are metres above the ground there. `--walk lat,lon` starts on foot there (`--walk lat,lon,6` on the
floor 6 m up, e.g. a mall's upper storey), facing `--yaw`. `--train 3` starts aboard a train (the fourth of those
on the map, counting round).
`--time 12` or `--time 21:30` sets the starting time of day. `--season winter` and `--weather rain` hold a season or
the weather (`auto` lets them change; both are also kept in `settings.json`), and `--date 07-15` starts the calendar on a
given day. Screenshots use a fixed seed for the weather, so they come out the same each time. `--fly 120` starts in a plane flying 120 m up
(`--fly 0`: parked on the road; `--throttle` then opens the throttle). On foot `--throttle 1` walks forward
(`2` sprints, `-1` walks back) and `--steer` steps sideways.

## Licence of the data

Map data © OpenStreetMap contributors, available under the Open Database License (ODbL).

Elevation data from the Terrain Tiles dataset (Mapzen / Amazon Web Services). Europe terrain data produced using
Copernicus data and information funded by the European Union - EU-DEM layers; global GMTED2010 and SRTM terrain data
courtesy of the U.S. Geological Survey; global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration.

The loading screen picture is based on photos from Wikimedia Commons and is licensed under CC BY-SA 4.0; the
photographers and licences are listed in [assets/loading-credits.md](assets/loading-credits.md).
