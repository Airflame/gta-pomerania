# The radio

Every car and aircraft has a radio. The game comes without music, because songs are copyrighted. You
fill the stations with music files from your own computer, using the small tool in `tools/radio`. The stations
are kept in `radio/stations.json`, and the music stays on your computer. The `radio/` folder is ignored by git.

## In the game

| Key | Action |
|---|---|
| `.` | next station |
| `,` | previous station |

These keys work in a vehicle; after the last station comes **Radio off**. The radio plays while you are in a car
or an aircraft. It goes quiet when you get out and while the pause menu is open. When you tune in, the station's
name comes up at the top of the screen in its colour, with the song under it. The name shows again at each new
song.

Each station broadcasts all the time, whether you listen or not, so tuning in lands in the middle of a song.
The songs play round after round, in a new order each round unless the station keeps its order. A jingle plays
in some of the breaks between them: idents, DJ talk or adverts. Switching stations brings a burst of static.

The volume is in the pause menu (Esc → Settings → Radio volume). The game remembers the volume and the station in
`settings.json`.

## Setting up stations

In the release zip, the radio tool is `radio.exe`, beside the game. Double-click it to open it. With the source
code, open it from the game's folder:

```sh
cargo run --release --manifest-path tools/radio/Cargo.toml
```

Its window looks like the game. You drop music on it from Explorer, and every change is saved at once.

The quickest way is one folder per station:

```
My stations/
  Neon FM/
    Kavinsky - Nightcall.mp3
    The Midnight - Sunset.flac
    album/...                  (folders inside count too)
    jingles/                   (idents, DJ talk, adverts)
      Neon FM ident.ogg
  Radio Bałtyk/
    ...
```

Drop `My stations` (or a few station folders) on the list of stations, or anywhere in an empty window:

- Each folder becomes a station named after it, and the tool gives each station its own colour.
- A folder called `jingles`, `idents`, `adverts`, `ads` or `dj` holds a station's jingles.
- A folder with music right in it, or with a jingles folder, is one station. Its other folders count as part of
  it, like the `album` above.
- A folder of folders makes one station from each.
- Dropping a folder again adds its new files to the station of the same name.

Where you drop decides where the music goes:

| Dropped on | Goes into |
|---|---|
| the list of stations, or the empty window | new stations, as above (loose files make one, named after their folder) |
| a station's card | that station: songs, plus the jingles in its jingle folders |
| the Songs list | the station shown: songs, plus the jingles in its jingle folders |
| the Jingles list | the station shown, all of it as jingles |

The files are read in the background, and the bar at the bottom shows the progress. Stop skips the files still
waiting. Files the game cannot play are skipped; click the bar to see the log of what happened.

**Copy dropped music into the library**, at the top, copies the files into `radio/<station>/`, so the library no
longer depends on where they were. With it off, the tool records where the files are, and they must stay there.

In the window you can also:

- **Edit text.** Click a station's name, genre or colour, or a song's artist or title, to edit it. Enter keeps the
  change, and Escape drops it.
- **Pick a colour.** Choose the colour on the HUD from the swatches, or type any `#rrggbb`.
- **Set how a station plays.** Shuffle plays the songs in a new order each round. The Jingles slider sets the
  share of the breaks between songs that get a jingle.
- **Move things.** Drag a station's card to move it on the dial. Drag a song to reorder the list, which matters
  when Shuffle is off. Drag a song between Songs and Jingles, or onto another station's card.
- **Take things off.** × takes a song off. **Delete station** takes a station off after a second click; its music
  files stay.
- **Check files.** It measures every file again, and marks in red those that are gone. **Remove missing** then
  takes them off the station.

The tool reads each song's length, title and artist from its tags. Without tags, it uses the file's name,
`Artist - Title.mp3`, with any track number in front left out. It turns away files the game cannot play. The
formats are MP3, FLAC, Ogg Vorbis, WAV and AAC (`.m4a`, `.mp4`); Opus is not supported.

## The tool's commands

The tool does the same from the command line, for scripts. With a command, it opens no window. `import` makes
stations from a folder the way a drop on the list of stations does. In the commands below, `radio` stands for
`.\radio.exe` in the release zip, and for `cargo run --release --manifest-path tools/radio/Cargo.toml --` with the
source code. A station is given by its name (in any case) or
its number in `list`. A track is given by its number in `list STATION`.

| Command | What it does |
|---|---|
| `radio list` | lists the stations: colour, genre, songs, total length, jingles |
| `radio list "Neon FM"` | lists one station's songs and jingles, numbered, and marks missing files |
| `radio import FOLDER [--copy]` | makes stations from folders of music (see above) |
| `radio new "Talk Koszalin" --color #ffb347 --genre talk` | adds an empty station |
| `radio add "Neon FM" song.mp3 more-music/ [--copy]` | adds files, or whole folders, as songs |
| `radio add "Neon FM" ident.ogg --jingle` | adds jingles |
| `radio remove "Neon FM" 3 5` | takes songs 3 and 5 off the station (`--jingle`: jingles) |
| `radio tag "Neon FM" 2 --artist Kavinsky --title Nightcall` | sets what the HUD shows for a song |
| `radio set "Neon FM" --name "Neon 101" --color #3ff6ff --genre synthwave` | renames a station, sets its colour and genre |
| `radio set 2 --jingles 25% --shuffle no` | sets the share of breaks with a jingle; plays the songs in the listed order |
| `radio move "Radio Bałtyk" 1` | puts a station first on the dial |
| `radio delete "Talk Koszalin"` | takes a station off (its music files stay) |
| `radio scan` | measures every file again, and drops those that are gone |

The tool keeps the library in the game's folder, `radio/`. That is the working directory when the game's map is
there; otherwise it is the nearest folder above the tool that has it. The window and the commands take
`--library DIR` for a library somewhere else. The game looks for `radio/stations.json` in its working directory,
beside its executable, and two folders up from it (for `cargo run`).

The station's genre shows under its name while a jingle plays. If you edit `stations.json` by hand, run
`radio scan` afterwards so that every track has its length.
