//! The pages of the saved games: which slot to save to, and which to load.

use super::Action;
use crate::saves::{self, Saves, Slot};

/// What picking a slot does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SlotUse {
    Save,
    Load,
}

/// The slots, as they were when the page was opened.
pub(super) struct SlotList {
    slots: Vec<Slot>,
    /// when the page was opened, s since 1970 (the saves' ages count from it)
    opened_at: u64,
    /// the slot last saved to or loaded from, where the page to save opens
    current: Option<usize>,
    /// the full slot picked to save to: picking it again overwrites it
    overwriting: Option<usize>,
}

impl SlotList {
    pub(super) fn new() -> SlotList {
        SlotList { slots: Vec::new(), opened_at: 0, current: None, overwriting: None }
    }

    /// Looks up what the slots hold. Returns the one to start on: to save, the one used last or
    /// the first empty one; to load, the newest.
    pub(super) fn open(&mut self, slot_use: SlotUse, saves: &Saves) -> usize {
        self.slots = saves.slots();
        self.opened_at = saves::now();
        self.overwriting = None;
        let start = match slot_use {
            SlotUse::Save => self.current.or_else(|| self.slots.iter().position(|slot| *slot == Slot::Empty)),
            SlotUse::Load => {
                let ages = self.slots.iter().enumerate().filter_map(|(index, slot)| match slot {
                    Slot::Saved(summary) => Some((summary.saved_at, index)),
                    _ => None,
                });
                ages.max().map(|(_, index)| index)
            }
        };
        start.unwrap_or(0)
    }

    /// The game was saved to or loaded from `slot`.
    pub(super) fn set_current(&mut self, slot: usize) {
        self.current = Some(slot);
    }

    /// Picks slot `index`. A slot that is not empty has to be picked twice to be overwritten.
    pub(super) fn pick(&mut self, slot_use: SlotUse, index: usize) -> Action {
        match (slot_use, &self.slots[index]) {
            (SlotUse::Save, Slot::Empty) => Action::Save(index),
            (SlotUse::Save, _) if self.overwriting == Some(index) => Action::Save(index),
            (SlotUse::Save, _) => {
                self.overwriting = Some(index);
                Action::None
            }
            (SlotUse::Load, Slot::Saved(_)) => Action::Load(index),
            (SlotUse::Load, _) => Action::None,
        }
    }

    /// Whether the player is being asked to confirm overwriting a slot.
    pub(super) fn is_asking(&self) -> bool {
        self.overwriting.is_some()
    }

    pub(super) fn stop_asking(&mut self) {
        self.overwriting = None;
    }

    /// Where the game in slot `index` was saved, and when: in the game and in the real world.
    pub(super) fn row_text(&self, index: usize) -> (String, String) {
        match &self.slots[index] {
            _ if self.overwriting == Some(index) => ("Overwrite this save?".to_string(), "Enter: yes".to_string()),
            Slot::Empty => ("Empty".to_string(), String::new()),
            Slot::Saved(summary) => (summary.place.clone(), format!("{}  {}   {}", summary.date, summary.clock, summary.age(self.opened_at))),
            Slot::Unreadable => ("Cannot be read".to_string(), String::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::Summary;

    fn list() -> SlotList {
        let saved = Slot::Saved(Summary { place: "Mielno".to_string(), date: "1 Jul".to_string(), clock: "12:00".to_string(), saved_at: 0 });
        SlotList { slots: vec![saved, Slot::Empty, Slot::Unreadable], opened_at: 0, current: None, overwriting: None }
    }

    #[test]
    fn a_full_slot_is_overwritten_only_when_picked_twice() {
        let mut list = list();
        assert!(list.pick(SlotUse::Save, 1) == Action::Save(1), "an empty one at once");
        for full in [0, 2] {
            assert!(list.pick(SlotUse::Save, full) == Action::None && list.is_asking());
            assert!(list.pick(SlotUse::Save, full) == Action::Save(full));
            list.stop_asking();
        }
        assert!(list.pick(SlotUse::Save, 0) == Action::None, "asked again after moving away");
    }

    #[test]
    fn only_saved_games_load() {
        let mut list = list();
        assert!(list.pick(SlotUse::Load, 0) == Action::Load(0));
        assert!(list.pick(SlotUse::Load, 1) == Action::None && list.pick(SlotUse::Load, 2) == Action::None);
    }
}
