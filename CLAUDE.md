# GTA Pomerania

An open-world driving game in Rust (macroquad 0.4 / raw miniquad GL), set around Koszalin, Jezioro Jamno and Mielno.
The world covers the whole of powiat koszaliński, with powiat kołobrzeski (Kołobrzeg) and powiat
sławieński (Darłowo, Sławno) on either side of it. It is built from real OpenStreetMap data (`assets/koszalin.json`,
split by `pbf2json` into `koszalin-2.json`, `koszalin-3.json`, ... to stay under GitHub's file size limit) draped
over a real elevation model (`assets/koszalin_dem.bin`). At startup a global pass works out everything but the
meshes (collision, road graph, 2D map); the meshes are built a region (1.28 km) at a time around the camera on a
worker thread (`world/streaming`). The README covers controls, data sources and the debug flags.

## Commands

```sh
cargo build --release                 # ~10 s incremental; always test the game in release
cargo run --release
cargo test --release                  # unit tests (geometry, world building, weather, seasons, ...)
cargo clippy --release                # must stay warning-free
cargo run --release -- --screenshot out.png --frames 120 --at 3 --cam far   # render one frame and quit
```

- **Tools.** The tools in `tools/` are separate crates: `cargo run --release --manifest-path tools/<name>/Cargo.toml`.
  - `dem` rebuilds `assets/koszalin_dem.bin`.
  - `loading_art` rebuilds `assets/loading.png` and `assets/loading-credits.md`.
  - `radio` sets up the player's radio stations in `radio/stations.json` (see docs/radio.md): a macroquad window
    with no command, or commands. It compiles game files through `#[path]`, so they must stay self-contained:
    `src/radio/library.rs` may use only `serde` and `std`; `src/ui/neon.rs`, `fonts.rs` and `icon.rs` only
    macroquad and `std`. It also uses the game's `build.rs`.
  - `pbf2json` converts the Geofabrik extract. The default toolchain here is `stable-x86_64-pc-windows-gnu`, and
    this tool needs MSVC: `cargo +stable-x86_64-pc-windows-msvc …`.
- **Map data.** Refresh it with `scripts/fetch_geofabrik.ps1` / `.sh`, which is the main route.
  - `scripts/fetch_map.*` (Overpass) and `scripts/fetch_tiles.py` are fallbacks.
  - The bounding box is in `scripts/query.overpassql`, and `pbf2json` reads it from there.
  - The feature selection is in `query.overpassql`, and `tools/pbf2json/src/main.rs` copies it by hand.
    Change both, or the Geofabrik route silently ignores the change.
- **Generated files.** `assets/` holds generated files: change the tool that makes them, never the files by hand.

## Layout

Every module begins with a `//!` comment saying what it holds and how it is divided. Read that first. The README has the table.

- **`main.rs`** is startup only: it loads the data, builds the world and hands over to `game::Game`.
- **`cli.rs`** holds the command-line options.
- **`saves.rs`** reads and writes the slots of the saved games; `game/saving.rs` decides what a saved game holds.
  - State that should survive a save goes into `SavedGame`, or into a type it contains (`Vehicle`, `Weather`, `Trains`, ...):
    those derive `Serialize` and `Deserialize`. A new field there needs a `#[serde(default)]`, and a renamed one an
    `alias`, or older saves no longer load. Otherwise raise `saves::VERSION`.
  - Don't save indices into world data (stores, doors, nodes): the map changes. Save the place and look it up again.
- **`radio/`** plays the player's own stations in vehicles (sound through `rodio`).
- **`world/`** turns OSM into meshes, collision data, the road graph and lookups.
  - `world/streaming/` loads and frees the regions; `chunks.rs` holds `Keep`, which lets the same builders make
    either the global pass (no meshes) or one region (its chunks only). A builder must put each object into the
    chunk of a point on or near the feature it comes from, so that a region comes out the same whichever regions
    around it are built.
  - Screenshots wait until every region in sight is loaded, so they stay comparable.
- **`scenery/`** holds buildings, props and the hand-modelled places.
  - `scenery/shapes.rs` and `scenery/lettering.rs` are the shared mesh primitives.
- **`environment/`** holds day and night, seasons and weather.
- **`render/`** is the renderer. GLSL lives in `render/shaders/*.vert|.frag|.glsl`, loaded with `include_str!`.
- **`vehicle/`** holds what all vehicles share, plus `car/` and `aircraft/`.
- **`game/`** holds the loop, input, camera, traffic and drawing the scene and the HUD.
- **`ui/`** holds the HUD, maps, menus, fonts and the loading screen.

Coordinates:
- In plan (`Vec2`): metres, x east, y south, from `osm::project`.
- In 3D: `render::to_3d(point, y)` gives `(x, y up, z = plan y)`.
- Angles are radians. A heading is measured from +x towards +y (south).

## Code style: keep the codebase clean

These rules were applied to the whole codebase in December 2026. New and changed code must follow them.

**Names**
- Use descriptive names, never 1–2 letter variables. The exceptions:
  - coordinates `x y z u v`
  - `dt` for the frame time step

  Loop indices are `index`, or something more specific like `row`, `column` or `axis`, never `i`.
- Closure parameters, tuple patterns and comparator arguments follow the same rule.
  For example `|(_, distance_a), (_, distance_b)|`, not `|a, b|`.
- Spell out abbreviations: `position`, not `pos`; `velocity`, `vertex_count`, `mesh`, `color`.
- Spelling: identifiers use American "color"; comments may use British "colour".

**No magic numbers**
- Every tuning value becomes a named `const` with a `///` comment giving its meaning and unit (m, s, m/s, °C,
  degrees, share 0..1).
  - Put it at module level when several functions use it, or as a `const` inside the function when only one does.
  - Group related constants with one comment, e.g. `/// ... between these, by up to this much`.
- Constants shared across modules live in one place and are imported, not redefined. For example,
  `daynight::HOURS_PER_DAY` and `MINUTES_PER_HOUR`, `vehicle::MODEL_LIFT` and `GRAVITY`.
- Literals may stay inline only in these cases:
  - tables of model parts, where the numbers are the geometry of a box model or a sculpted profile; comment what each row is
  - hash salts and tiny epsilons (`1e-4`)
  - `0.0`, `1.0`, `0.5` used as halving, and `2.0`
  - standard formula weights (Rec. 601 luma, Sobel kernel, HSV sectors), with a comment naming the formula
  - unit conversions that are obvious from context

**Files and modules**
- One concern per file. When a file grows past roughly 500 lines, or mixes concerns, split it into a module directory.
  Tables of model parts (e.g. `vehicle/aircraft/models.rs`) may be longer.
  - Example: `environment/weather/` has `mod.rs` for the state and spells, plus `kind.rs`, `lightning.rs`, `sky.rs`, `precipitation.rs` and `tests.rs`.
  - Child modules can use the parent's private fields, so a split does not need wider visibility.
- `impl Game` / `impl Weather` blocks may be spread over several files of their module, grouped by topic.
- Keep visibility as narrow as works: `pub(super)` for helpers used by a sibling module.
- Update the module's `//!` list of submodules and the README "Code layout" table when files move.

**Reuse instead of copying**
- Before writing a new mesh helper, look in:
  - `scenery/shapes.rs`
  - `scenery/lettering.rs`
  - `render/mesh.rs` (`MeshBuilder`, `mark_self_lit`, `glow_box`)
  - `geometry.rs` (`smoothstep`, `lerp_angle`, `AreaSampler`, `Grid`, triangulation)
  - `world/polyline.rs` (`polyline_length` and other polyline helpers)
- Factor out code that repeats in two places.

**Other rules**
- GLSL goes in files under `render/shaders/`, never in Rust strings.
- Doc comments say what and why, in plain sentences. Don't narrate the code.
- A comment must add something the name and signature don't already say: a unit, a range, a frame of reference,
  what an argument means, a reason. `/// The length of a polyline.` on `polyline_length` adds nothing. Drop such a
  comment, or rewrite it to say what is missing. A constant still needs its unit or meaning, but in a group it may
  get that from the group's comment.
  - Short labels that head a run of mesh-building steps (`// tailplane`, `// towel`) may stay.
- `cargo build`, `cargo test` and `cargo clippy` must stay free of warnings.
  `#![allow(clippy::too_many_arguments)]` in `main.rs` is deliberate, because mesh primitives take plain numbers.
  It covers the whole crate, so don't repeat it on single functions.
- Line endings: the repository stores LF, and `core.autocrlf` converts on checkout and commit. A working copy may
  hold both LF and CRLF files. Either is fine, but don't rewrite a whole file just to change its endings.

## Refactoring without changing behaviour

The game has few unit tests; most of its behaviour is what it draws. A cleanup must not change the output.

- **Keep floating-point operation order exactly.** Folding `A * B` into a constant is fine. But `1.0 - 0.95` is not
  `0.05f32`, and `6.55 + 0.15` is not `6.7`. Define the constant with the literal the code used, or keep both terms.
  `a + (-b)` equals `a - b`, and negation is exact.
- **Keep comparisons as written.** Inverting `if a < b` into `if !(a >= b)` changes behaviour with NaN.
- **Keep the order of random-number calls and of mesh building.** It decides which random values each object gets,
  and the vertex order.
- **Renaming a field:** after a rename, let the compiler errors list every use.

### Verifying a change

1. Run `cargo build --release`, `cargo test --release` and `cargo clippy --release`.
2. For rendering, world-building or game-logic changes, compare screenshots with the build from before the change:
   - Build the old commit in a `git worktree`.
   - Render the same scenarios with both builds, then diff the PNGs pixel by pixel.
   - Cover the different code paths with `--at N`, `--eye/--look`, `--cam`, `--time`, `--weather`, `--season`,
     `--date`, `--fly`, `--throttle`, `--map` and `--menu`. Screenshots use a fixed weather seed.
3. Expect some noise between two runs of the same build:
   - macroquad's glyph atlas repacks, which shifts HUD text pixels by up to 3/255.
   - World chunks are uploaded from a `HashMap`, so the draw order varies.
   - Animations follow the real `get_time()`.

   For an exact comparison, temporarily give both builds a fixed-step clock in place of `get_time` and
   `get_frame_time`, and upload chunks in sorted key order. Then remove those changes again.
4. For the tools, check that the output is byte-identical with `cmp` against the files in `assets/`. Their inputs are
   cached in `target/` (`dem-tiles`, `geofabrik`, `loading-photos`), so this works offline.

## Gotchas

- `build.rs` writes an empty `libimm32.a` for the windows-gnu toolchain. Leave it in place.
- `settings.json` and `saves/` are written by the game and ignored by git; so is `radio/`, the player's own stations.
- Without flags the game opens on the title menu. Flags that say where to start (`--at`, `--walk`, `--load`, ...) and
  `--screenshot` skip it (`Args::skips_title`).
- `rodio` stays at 0.21: from 0.22 on, `cpal` pulls in `windows` crates that link through `raw-dylib`, which
  needs MinGW's `dlltool` on the PATH under the windows-gnu toolchain.
- Screenshots are silent: the radio follows its schedule (the banner shows) but opens no sound output.
- Known oddity, left as is because fixing it changes the picture: street walls (`props` `wall_line`) and boat hulls
  are shaded with inward-facing normals.
