//! A quick hash for the small keys (grid cells, the views of lights) looked up thousands of times
//! a frame: the standard library's withstands keys made up to collide, which costs several times
//! as much, and nobody makes up these.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// The state turns by this many bits and is multiplied by this odd number with each word, as in
/// rustc's FxHash.
const TURN: u32 = 5;
const MULTIPLIER: u64 = 0x517c_c1b7_2722_0a95;

#[derive(Default)]
pub struct QuickHasher(u64);

/// A map hashed with `QuickHasher`.
pub type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<QuickHasher>>;

impl Hasher for QuickHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.write_u64(u64::from_le_bytes(*word));
        }
        for byte in rest {
            self.write_u64(*byte as u64);
        }
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(word as u64);
    }

    fn write_i32(&mut self, word: i32) {
        self.write_u64(word as u32 as u64);
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(TURN) ^ word).wrapping_mul(MULTIPLIER);
    }

    fn finish(&self) -> u64 {
        // (the multiplication leaves the low bits, which pick the map's slot, the least mixed)
        self.0 ^ (self.0 >> 32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::hash::{BuildHasher, Hash};

    fn hash(key: impl Hash) -> u64 {
        BuildHasherDefault::<QuickHasher>::default().hash_one(key)
    }

    #[test]
    fn neighbouring_cells_spread_over_the_slots() {
        // 10 000 cells in a map of 16 384 slots: about as many slots hit as by chance (45%)
        let cells = (-50..50).flat_map(|column: i32| (-50..50).map(move |row: i32| (column, row)));
        let slots: HashSet<u64> = cells.map(|cell| hash(cell) & 0x3fff).collect();
        assert!(slots.len() > 6000, "{}", slots.len());
        assert_eq!(hash((3i32, -4i32)), hash((3i32, -4i32)));
    }
}
