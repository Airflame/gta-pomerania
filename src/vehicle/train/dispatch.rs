//! Who may run where: each edge of the track graph a train runs on, or may run on next, belongs to
//! that train until its back has passed it. A train takes the edges up to its next hold all at
//! once or not at all, so two trains never head for each other on a single track.

use std::collections::HashMap;

#[derive(Default)]
pub struct Dispatch {
    /// the train each reserved edge belongs to
    owners: HashMap<u32, usize>,
}

impl Dispatch {
    /// Gives `train` all of `edges` if none belongs to another train. Returns whether it did.
    pub fn try_reserve(&mut self, train: usize, edges: &[u32]) -> bool {
        if edges.iter().any(|edge| self.owners.get(edge).is_some_and(|owner| *owner != train)) {
            return false;
        }
        self.reserve(train, edges);
        true
    }

    /// Gives `train` all of `edges`, whoever had them.
    pub fn reserve(&mut self, train: usize, edges: &[u32]) {
        for edge in edges {
            self.owners.insert(*edge, train);
        }
    }

    /// Frees `edge` if it belongs to `train`.
    pub fn release(&mut self, train: usize, edge: u32) {
        if self.owners.get(&edge) == Some(&train) {
            self.owners.remove(&edge);
        }
    }

    pub fn release_all(&mut self, train: usize) {
        self.owners.retain(|_, owner| *owner != train);
    }

    #[cfg(test)]
    pub fn owner(&self, edge: u32) -> Option<usize> {
        self.owners.get(&edge).copied()
    }
}
