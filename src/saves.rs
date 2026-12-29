//! The saved games: a fixed number of slots, each a file in the `saves` folder (beside
//! `settings.json`). A file holds a version, a summary for the list in the menu, and the game
//! itself (what that is, `game::saving` knows).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many games can be saved side by side.
pub const SLOT_COUNT: usize = 8;
const SAVES_FOLDER: &str = "saves";
/// The version of the files. Raise it when older files no longer load as they should; new fields
/// with a `serde` default do not need it.
const VERSION: u32 = 1;

/// Units of the age of a save, s.
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// What the menu shows of a saved game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// where the player is
    pub place: String,
    /// the date and the time of day in the game
    pub date: String,
    pub clock: String,
    /// when it was saved, s since 1970
    pub saved_at: u64,
}

/// What a slot holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    Empty,
    Saved(Summary),
    /// a file that is damaged, or of another version of the game
    Unreadable,
}

/// The part of a file read for the list in the menu.
#[derive(Deserialize)]
struct Header {
    version: u32,
    summary: Summary,
}

/// A file as it is written.
#[derive(Serialize)]
struct Written<'a, T> {
    version: u32,
    summary: &'a Summary,
    game: &'a T,
}

/// What is read of a file to load it.
#[derive(Deserialize)]
struct Loaded<T> {
    game: T,
}

/// The time now, s since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

impl Summary {
    /// How long before `now` (s since 1970) it was saved, in words.
    pub fn age(&self, now: u64) -> String {
        match now.saturating_sub(self.saved_at) {
            seconds if seconds < MINUTE => "just now".to_string(),
            seconds if seconds < HOUR => format!("{} min ago", seconds / MINUTE),
            seconds if seconds < DAY => format!("{} h ago", seconds / HOUR),
            seconds if seconds < 2 * DAY => "1 day ago".to_string(),
            seconds => format!("{} days ago", seconds / DAY),
        }
    }
}

/// The folder of the saved games. Slots are numbered from 0; the player sees them from 1.
pub struct Saves {
    folder: PathBuf,
}

impl Saves {
    pub fn new() -> Saves {
        Saves { folder: PathBuf::from(SAVES_FOLDER) }
    }

    fn path(&self, slot: usize) -> PathBuf {
        self.folder.join(format!("slot-{}.json", slot + 1))
    }

    /// What each slot holds.
    pub fn slots(&self) -> Vec<Slot> {
        (0..SLOT_COUNT)
            .map(|slot| {
                let path = self.path(slot);
                if !path.exists() {
                    return Slot::Empty;
                }
                let header = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<Header>(&bytes).ok());
                header.filter(|header| header.version == VERSION).map_or(Slot::Unreadable, |header| Slot::Saved(header.summary))
            })
            .collect()
    }

    /// Writes `game` into `slot`, over what is there. The old file stays until the new one is
    /// written and known to load.
    pub fn write<T: Serialize + DeserializeOwned>(&self, slot: usize, summary: &Summary, game: &T) -> Result<(), String> {
        let bytes = serde_json::to_vec(&Written { version: VERSION, summary, game }).map_err(|error| error.to_string())?;
        serde_json::from_slice::<Loaded<T>>(&bytes).map_err(|error| error.to_string())?;
        let path = self.path(slot);
        let partial = path.with_extension("json.tmp");
        std::fs::create_dir_all(&self.folder)
            .and_then(|()| std::fs::write(&partial, bytes))
            .and_then(|()| std::fs::rename(&partial, &path))
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    /// The game in `slot`.
    pub fn read<T: DeserializeOwned>(&self, slot: usize) -> Result<T, String> {
        let path = self.path(slot);
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let damaged = |error: serde_json::Error| format!("{}: {error}", path.display());
        let header: Header = serde_json::from_slice(&bytes).map_err(damaged)?;
        if header.version != VERSION {
            return Err(format!("{}: saved by another version of the game", path.display()));
        }
        serde_json::from_slice::<Loaded<T>>(&bytes).map(|loaded| loaded.game).map_err(damaged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saves in a folder of the test's own, removed afterwards.
    struct TestSaves(Saves);

    impl TestSaves {
        fn new(name: &str) -> TestSaves {
            TestSaves(Saves { folder: std::env::temp_dir().join(format!("gta-pomerania-{name}-{}", std::process::id())) })
        }
    }

    impl Drop for TestSaves {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.folder);
        }
    }

    fn summary(saved_at: u64) -> Summary {
        Summary { place: "Śródmieście, Koszalin".to_string(), date: "12 Dec".to_string(), clock: "19:30".to_string(), saved_at }
    }

    #[test]
    fn a_game_is_read_back_from_its_slot() {
        let test = TestSaves::new("round-trip");
        let saves = &test.0;
        assert_eq!(saves.slots(), vec![Slot::Empty; SLOT_COUNT]);
        assert!(saves.read::<Vec<f32>>(2).is_err(), "nothing is there");
        saves.write(2, &summary(5), &vec![1.5f32, -0.1]).unwrap();
        assert_eq!(saves.read::<Vec<f32>>(2), Ok(vec![1.5, -0.1]));
        let slots = saves.slots();
        assert_eq!((&slots[1], &slots[2]), (&Slot::Empty, &Slot::Saved(summary(5))));
        // over the old one
        saves.write(2, &summary(6), &vec![2.0f32]).unwrap();
        assert_eq!((saves.read::<Vec<f32>>(2), &saves.slots()[2]), (Ok(vec![2.0]), &Slot::Saved(summary(6))));
    }

    #[test]
    fn a_game_that_would_not_load_does_not_replace_the_old_one() {
        let test = TestSaves::new("bad-write");
        let saves = &test.0;
        saves.write(0, &summary(5), &vec![1.5f32]).unwrap();
        // (JSON has no such number: it is written as null)
        assert!(saves.write(0, &summary(6), &vec![f32::NAN]).is_err());
        assert_eq!(saves.read::<Vec<f32>>(0), Ok(vec![1.5]));
    }

    #[test]
    fn damaged_files_and_other_versions_are_told_apart_from_empty_slots() {
        let test = TestSaves::new("damaged");
        let saves = &test.0;
        saves.write(0, &summary(5), &1).unwrap();
        let text = std::fs::read_to_string(saves.path(0)).unwrap();
        std::fs::write(saves.path(1), &text[..text.len() / 2]).unwrap();
        std::fs::write(saves.path(3), text.replace("\"version\":1", "\"version\":999")).unwrap();
        let slots = saves.slots();
        assert_eq!((&slots[1], &slots[2], &slots[3]), (&Slot::Unreadable, &Slot::Empty, &Slot::Unreadable));
        assert!(saves.read::<i32>(1).is_err() && saves.read::<i32>(3).is_err());
    }

    #[test]
    fn ages_in_words() {
        let age = |seconds: u64| summary(1000).age(1000 + seconds);
        assert_eq!(age(20), "just now");
        assert_eq!(age(59 * MINUTE), "59 min ago");
        assert_eq!(age(5 * HOUR + 10), "5 h ago");
        assert_eq!(age(30 * HOUR), "1 day ago");
        assert_eq!(age(9 * DAY), "9 days ago");
        assert_eq!(summary(1000).age(0), "just now", "the clock was set back");
    }
}
