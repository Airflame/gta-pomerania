//! Sets up the game's radio stations with the player's own music. The game cannot come with
//! songs (they are copyrighted), so each player builds their stations here from music files on
//! their own computer: in a window, by dropping music on it, or with commands. The stations go
//! into `radio/stations.json`, in the format of the game's `src/radio/library.rs`, which this
//! tool compiles as it is (as it does the game's neon look, its fonts and its icon). The game
//! finds the file in its working directory, beside its executable or two levels up from it (for
//! `cargo run`).
//!
//! - `window`: the window (with no command)
//! - `commands`: what each command does to the library
//! - `stations`: what both do to it: loading, saving, reading a music file in
//! - `files`: finding music files and the stations folders make, copying them into the library,
//!   how paths are kept
//! - `probe`: a file's length and tags (symphonia)

// (the game uses parts of the shared files that the tool does not)
#[allow(dead_code)]
#[path = "../../../src/radio/library.rs"]
mod library;
#[allow(dead_code)]
mod ui {
    #[path = "../../../../src/ui/fonts.rs"]
    pub mod fonts;
    #[path = "../../../../src/ui/icon.rs"]
    pub mod icon;
    #[path = "../../../../src/ui/neon.rs"]
    pub mod neon;
}

mod commands;
mod files;
mod probe;
mod stations;
mod window;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

const USAGE: &str = "\
Sets up the game's radio stations with your own music files.

    radio.exe [COMMAND ...]                                  (in the release zip)
    cargo run --release --manifest-path tools/radio/Cargo.toml [-- COMMAND ...]

With no command it opens a window: drop folders of music on it, one folder per station (a
'jingles' folder inside a station's folder holds its idents, DJ talk and adverts). The commands
do the same from the command line:

    radio import PATH/TO/FOLDER

Commands (STATION: its name or its number in 'list'; TRACK: its number in 'list STATION'):
    list [STATION]                      the stations, or one station's songs and jingles
    import FOLDER [--copy]              a station from each folder in FOLDER (or from FOLDER
                                        itself when the music is right in it)
    new NAME [--color #rrggbb] [--genre TEXT]
                                        an empty station
    add STATION PATH... [--jingle] [--copy]
                                        music files, or all those in folders, as songs (or jingles)
    remove STATION TRACK... [--jingle]  takes songs (or jingles) off a station
    tag STATION TRACK [--title TEXT] [--artist TEXT] [--jingle]
                                        sets what the game shows for a song
    set STATION [--name TEXT] [--color #rrggbb] [--genre TEXT] [--jingles SHARE] [--shuffle yes|no]
                                        renames a station, sets its colour on the HUD, its genre,
                                        the share of breaks with a jingle (0..1) and whether the
                                        songs are shuffled each round
    move STATION POSITION               puts a station at another place on the dial
    delete STATION                      takes a station off (its files stay)
    scan                                measures every file again and drops those that are gone

Options:
    --library DIR    the library's folder (default: radio, in the game's folder)
    --copy           copies the files into the library's folder (else they are used where they are)

Formats: MP3, FLAC, Ogg Vorbis, WAV, AAC (.m4a, .mp4).
";

/// The options that take a value; the others are flags.
const VALUE_OPTIONS: [&str; 8] = ["--library", "--color", "--genre", "--name", "--title", "--artist", "--jingles", "--shuffle"];
const FLAGS: [&str; 3] = ["--copy", "--jingle", "--help"];

/// The command line: the words, and the options with their values (None for flags).
pub struct Arguments {
    pub words: Vec<String>,
    options: HashMap<String, Option<String>>,
}

impl Arguments {
    fn parse(list: impl Iterator<Item = String>) -> Result<Arguments, String> {
        let mut words = Vec::new();
        let mut options = HashMap::new();
        let mut list = list.peekable();
        while let Some(word) = list.next() {
            if VALUE_OPTIONS.contains(&word.as_str()) {
                let value = list.next().ok_or_else(|| format!("{word} needs a value"))?;
                options.insert(word, Some(value));
            } else if FLAGS.contains(&word.as_str()) {
                options.insert(word, None);
            } else if word.starts_with("--") {
                return Err(format!("unknown option {word} (radio help lists them)"));
            } else {
                words.push(word);
            }
        }
        Ok(Arguments { words, options })
    }

    pub fn flag(&self, name: &str) -> bool {
        self.options.contains_key(name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.options.get(name).and_then(|value| value.as_deref())
    }
}

fn main() {
    let arguments = match Arguments::parse(std::env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("radio: {error}");
            std::process::exit(2);
        }
    };
    if arguments.flag("--help") {
        print!("{USAGE}");
        return;
    }
    let folder = match arguments.value("--library") {
        Some(folder) => PathBuf::from(folder),
        None => game_folder().join(library::LIBRARY_FOLDER),
    };
    if arguments.words.is_empty() {
        window::run(folder);
        return;
    }
    if let Err(error) = commands::run(&folder, &arguments) {
        eprintln!("radio: {error}");
        std::process::exit(1);
    }
}

/// A file only the game's folder has.
const GAME_MAP: &str = "assets/koszalin.json";

/// The game's folder, where the library goes: the working directory when it has a library or the
/// game's map; else the nearest folder above the tool's executable with the map (the tool is
/// built in tools/radio/target/release); else the working directory.
fn game_folder() -> PathBuf {
    let here = PathBuf::from(".");
    if here.join(library::LIBRARY_FOLDER).join(library::LIBRARY_FILE).is_file() || here.join(GAME_MAP).is_file() {
        return here;
    }
    let executable = std::env::current_exe().ok();
    let above = executable.as_deref().and_then(Path::parent).into_iter().flat_map(Path::ancestors);
    above.into_iter().find(|folder| folder.join(GAME_MAP).is_file()).map_or(here, Path::to_path_buf)
}
