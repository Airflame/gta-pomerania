# GTA Pomerania

[![Latest release](https://img.shields.io/github/v/release/Airflame/gta-pomerania)](https://github.com/Airflame/gta-pomerania/releases/latest)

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

On Windows, download the zip from the [latest release](https://github.com/Airflame/gta-pomerania/releases/latest),
unpack it and run `gta-pomerania.exe`. To build the game from source instead:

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
| V / C | camera mode: chase / far / bonnet / top-down (on foot: over the shoulder / far / first person / top-down; aboard a train: inside / chase / far / top-down) |
| Mouse, wheel | look around the car (the camera swings back behind it when the mouse stands still), camera distance |
| M | full map of the region (wheel: zoom, drag: pan): the city, towns and villages, and zoomed in the districts and street names; lakes and rivers; the borders of the powiats and gminas |
| R (on the map) | railway map: only the railway lines, the stations and the trains on their way |
| Right click (on either map) | set the marker there, or move it; on its pin: remove it |
| Esc | pause menu: resume, save and load the game, settings (render distance, light distance, mouse sensitivity, radio volume, season, weather; saved to `settings.json`), quit |
| N | spawn a car in front of you |
| J | spawn a plane in front of you |
| R | put the car back on the nearest road |
| T (hold) | fast-forward the time of day and the calendar (one game hour per second, also while paused) |
| P | pause / resume the passage of time |
| K | weather: Auto (changes by itself), then clear, cloudy, rain, thunderstorm, fog, snow |
| L | season: Auto (the calendar runs), then spring, summer, autumn, winter |
| , / . | radio: previous / next station, in a vehicle (your own music: see [docs/radio.md](docs/radio.md)) |
| H / F1 | help |

### Saving the game

A saved game keeps where you are and in what, the parked cars around you, the time, the date and the weather (with the
season and weather held in the settings, which loading sets again), your marker, and every train on the map. The traffic and the
people in the streets are not kept: they appear anew around you. The games are files in the `saves` folder, beside
`settings.json`. After an update of the map they still load, but the trains may start afresh; if you were aboard one, you
then stand beside the track.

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
| E | in a Żabka, at the portal: open the map of the stores |

### Żabka and Żabi Skok

The region's Żabka convenience stores stand where they really are (122 of them, from Dźwirzyno to Jarosławiec), and
you can walk into every one: no two are quite the same inside. They are the green dots on the maps (on the full map once it is zoomed in to about a town). At the back of each
turns **Żabi Skok** ("the frog's leap"), a portal to all the others. Press E at it for the map of the network:

| Key | Action |
|---|---|
| Mouse | point at a store and click to choose it; click it again (or the button) to leap there |
| Arrows or W / A / S / D | choose the next store that way |
| Enter / Space | leap to the store chosen |
| Wheel, + / −, drag | zoom and pan |
| The list of towns | click a town to see its stores (*Cała sieć*: all of them) |
| Esc / E | back to the store |

### Trains

Trains run on the real lines between the real stations. Walk onto a platform to see the next departures. In
Koszalin the platforms stand high on the embankment: go down the stairs into the underpass and up to the other
platform, as at the real station. Other high platforms have their mapped stairs, or stairs or a ramp at one end. When a
train stands at the platform, walk in through its open doors or press F to board it. You are then inside, in first
person: walk about in the cars and through the passages between them, look out of the windows and take any seat.
V switches between the inside and the views of the train from outside. At a stop, walk out or press F to get off.
Go up to the driver's cab at the front and press E to take over the driving: W powers, S brakes, and it is up to you to
stop at the platforms, where the doors open by themselves and shut again when you set off. Press E again and the
driver takes over. The fastest trains run at 200 km/h. Where the line leaves the map, a train with you aboard waits at
the edge for a moment and comes back the other way. Cars wait at the level crossings while the barriers are down. Trains do not
stop for anything on the track, so they push cars aside. The railway map (M, then R) shows the lines in their colours,
the stations, and where every train is and where it goes.

| Key | Action |
|---|---|
| F | board a train standing at the platform / get off at a stop |
| W / S, A / D | inside: walk (Shift: hurry) |
| Mouse | inside: turn and look |
| E | take a seat / get up; at the driver's cab, or seen from outside: take over the driving / hand it back |
| V / C | inside / chase / far / top-down view |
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

A neon, synthwave take on the real place.

- **Day and night.** One game minute passes per real second, so a day takes 24 minutes. The game starts just
  before dusk. The sun and the moon follow their real path over Koszalin for the game's date, and the sky moves
  through a peach dawn, a pastel day, a pink dusk and a violet night with stars.
- **Light and shadow.** Everything casts shadows from the sun and the moon. Street lamps, neon, signs, lit
  windows and vehicle lights light the scene in their own colours, and cast shadows of their own.
- **Surfaces.** Asphalt has cracks and patches, pavements are laid in slabs or setts, roofs in tiles, felt or sheet
  metal. Windows sit back in the wall behind frames and sills, with curtains, blinds or shelves of goods behind them.
- **Water.** Clear and turquoise in the shallows, deep blue further out, reflecting the sky, with waves breaking on
  the Baltic beach.
- **HUD.** Pink and cyan, with a dark neon map of places, streets, water and borders. The compass at the top shows
  which way you look and, once you have set a marker on the map, which way it is and how far in a straight line.
- **Seasons and weather.** See [docs/seasons-weather.md](docs/seasons-weather.md).
- **Radio.** Every vehicle has one, playing your own music. See [docs/radio.md](docs/radio.md).
- **Loading screen.** A comic-style collage of local photos from Wikimedia Commons, rebuilt by
  `cargo run --release --manifest-path tools/loading_art/Cargo.toml`.

## Limitations

* The elevation model has a resolution of about 20 m, so small cuttings, dykes and kerb-level detail are smoothed away,
  and tree canopy can make wooded ground a few metres too high.
* Landmark shapes follow published descriptions and photos, not measured drawings, so proportions and roof colours are approximate.
* The Politechnika buildings are not measured. Their heights come from storey counts, and the window rhythm is the
  generic facade pattern.
* Bridge heights are worked out from OSM tags (`bridge`, `tunnel`, `layer`) and the network, not from surveyed
  clearances, so interchange ramps are approximate. Long tunnels are not modelled as cut-and-cover tubes under a hill;
  their road just stays on the ground.
* Trains follow the real routes and stopping patterns, but not the real timetable: they run evenly spaced, much
  more often than the real ones, and faster: the lines' speed limits are raised by two thirds, up to 200 km/h. To let
  so many trains pass each other, the single-track lines have 23 passing loops that do not exist. Freight trains are
  left out.
* There are no pedestrians, police or missions; this version is purely about driving and exploring.

## Code layout

Each module starts with a comment saying what is in it and how it is divided.

| Module | Purpose |
|---|---|
| `src/main.rs` | startup: loads the map data and the elevation, builds the world, starts the game |
| `src/cli.rs` | command-line options (the debug flags below) |
| `src/settings.rs` | the settings saved in `settings.json` |
| `src/saves.rs` | the slots of the saved games: the files in `saves/`, and what the menu shows of them |
| `src/radio/` | the radio heard in vehicles: the stations' `library` (shared with `tools/radio`), the live `schedule`, the sound output (`player`) |
| `src/osm.rs` | loads Overpass JSON, projects lat/lon to local metres, assembles multipolygons and the borders of the powiats and gminas |
| `src/terrain/` | elevation model: loads the DEM (`dem`), smooths it and levels the sea, lakes and building pads (`levelling`), digs the beds of the lakes and the sea and builds the water map (`bed`), cuts ground layers along its triangles (`conform`), builds the ground mesh (`ground`) |
| `src/water/` | the water's surface: the levels of the lakes and the sea, what is in the water at a point, and the sea's rolling `waves` |
| `src/geometry.rs` | 2D geometry: triangulation (earcut), OBB, spatial hash grid, smoothstep and angle helpers |
| `src/hashing.rs` | a quick hash for maps with small keys looked up thousands of times a frame |
| `src/parallel.rs` | runs world-building work on all cores |
| `src/world/` | builds the city from the map: road ribbons and markings (`roads`, `ribbons`, `lines`), zebra crossings and manholes (`road_details`), bridges and tunnels (`elevation`, `structures`), land use (`areas`), trees, bushes, reeds and grass and where they grow (`vegetation`), street lamps, the road graph for the traffic and the walkways for the pedestrians (both a `network`), the skyline for aircraft, street names and districts (`places`, `queries`), the names of lakes and rivers on the map (`water_names`), buildings that can be walked into: the places inside them, drawn and walked apart from the world, loaded when the player comes near and entered through their doors (`locations`), their floors and walls (`indoor`), and what the player walks in, the world or a location (`surroundings`), the 2D map (`map2d`), the GPU chunks and the regions they are grouped in (`chunks`), loading the regions around the camera on a worker thread, their lights grouped by chunk (`streaming`), and the `railway`: the track graph, the stations and platforms, the stairs, ramps and underpasses up to them, the level crossings and the services' routes |
| `src/scenery/` | what stands in the world: generic `buildings` (styles, roofs, details), street furniture, walls, piers and boats (`props`), the hand-modelled `landmarks`, the `campus` of Politechnika Koszalińska, the `park` with the Filharmonia, the `mielno` resort, the shopping `malls` Forum and Emka (outside in the world, inside as locations; their `entrances`), the `zabka` stores (likewise: finding their `sites`, the `front`, the `plan` of the inside and what is in it, the `portal`), the `landing` before a door, railway `stations` (platforms, their stairs, ramps and underpasses, station buildings, level crossings); shared mesh `shapes` and `lettering` |
| `src/environment/` | the sky and the climate: the day and night cycle (`daynight`), the calendar (`season`), and the `weather` (spells, lightning, its look on the sky and the light, rain and snow) |
| `src/render/` | miniquad renderer: meshes (`mesh`; the uv codes of what is drawn on them: `patterns`), GPU chunks, frustum `culling`, shader uniforms (`draw_uniforms`: those that change from draw to draw), the precipitation pass, the `water` pass (lakes, rivers and the sea with its waves), the `shadows` (cascaded shadow maps of the sun and the moon near the camera, cached maps of theirs out to the light distance, and a cached shadow map for each of the coloured `lights`, which light the scene per pixel; `light_data` hands them to the shader in a float texture and `light_tiles` lists the lights reaching each tile of the screen); GLSL shaders in `src/render/shaders/` (`ground.glsl`: picks the pattern of a ground cover; `nature.glsl`: the natural ones and the foliage; `paving.glsl`: asphalt, slabs, setts and the like; `facades.glsl`: walls, windows, shop fronts, roofs and bark; `patterns.glsl`: what these share; `shadows.glsl` and `lights.glsl`: looking up the shadow maps and adding the lights; `shadow.vert`/`.frag`: the depth-only shadow pass) |
| `src/vehicle/` | vehicles: kinds, ground contact and collisions; `car` (driving, driving into the water, AI traffic, models), `aircraft` (flight, tractor beam, models, the light of their lamps) and `train` (consists, the `layout` of the cars inside, running on reserved track, the cars' `models` inside and out) |
| `src/game/` | the game loop: camera, input (`controls`, the mouse `pointer`), walking, wading and swimming (`on_foot`), the jointed and animated `person`, the player's and parked vehicles, `traffic` around the player and the `pedestrians` on the pavements and paths (their routes, what they do about cars, drawing them near and far; both appear at places picked by `spawn_area`), the `trains` (walking about `aboard` them and driving them, the level crossings, the departure boards), the title menu (`title`), where a new game starts (`starting_place`), what a saved game holds and putting it back (`saving`), going through doors (`doors`), the `marker` set on the map and the way to it, the assistant and the portal in the stores (`zabka`), drawing the scene and the HUD (`scene`, `overlay`), the shadow passes (`shadows`) and the lights near the camera (`lights`) |
| `src/ui/` | the HUD (neon text, logo, fonts, text cache), the `compass`, the window `icon`, the minimap and full map (`map/`: borders, the names of places, lakes, rivers and streets, the `railway` map, the player's `marker`, and the `network` of Żabka stores as a hologram), the menus (`menu/`: title, pause, `settings_page`, the save `slots`, spawning), the loading screen |
| `tools/pbf2json` | separate tool: converts an `.osm.pbf` extract into the game's Overpass-style JSON |
| `tools/dem` | separate tool: builds `assets/koszalin_dem.bin` from Terrain Tiles |
| `tools/loading_art` | separate tool: builds the loading screen collage `assets/loading.png` from photos on Wikimedia Commons |
| `tools/radio` | separate tool: a window to drop your own music on and set up the radio stations (`radio/stations.json`), or the same as commands; comes with the release zip as `radio.exe` |

Debug flags for automated screenshots:
`--screenshot out.png --frames 120 --at 3 --cam far --yaw 90 --zoom 4 --pitch 20 --throttle 1 --steer 0.3 --map --map-zoom 4`
(`--map railway` opens the railway map, `--map zabka` with `--walk` into a Żabka the map of the stores; `--marker 54.2028,16.1974` sets the marker at a latitude and longitude; `--menu` opens the pause menu, `--menu settings`, `--menu save` or `--menu load` a page of it, `--menu title` the title menu; `--load 2` goes on with the game saved in slot 2; `--loading` takes the screenshot of the loading screen).
The title menu is skipped for screenshots and whenever a flag says where, in what or with which menu open to start.
`--at` starts at a landmark: 1 Rynek Staromiejski, 2 Dworzec PKP, 3 Amfiteatr, 4 Politechnika (Śniadeckich campus), 5 Góra Chełmska,
6 Bałtycki Teatr Dramatyczny, 7 Os. Unii Europejskiej, 8 Katedra, 9 Jamno, 0 Mielno (Jezioro Jamno). `--pos 54.2628,16.0560` starts at the road nearest to a
latitude and longitude. `--eye lat,lon,height --look lat,lon,height` fixes the camera anywhere, for close-ups;
both heights are metres above the ground there. `--walk lat,lon` starts on foot there, inside a mall or a Żabka if the point is in
one (`--walk lat,lon,6` on the floor 6 m up, e.g. a mall's upper storey), facing `--yaw`. `--train 3` starts aboard a
train (the fourth of those on the map, counting round), in its first car or in `--car 1`, on `--seat 9` or at the
controls with `--drive`, looking `--yaw` to the right of the way it goes; `--cam chase` shows it from outside.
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
