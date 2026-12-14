//! A station's broadcast: what it plays at any moment, so that tuning in lands in the middle of
//! a song, as on real radio. The songs play round after round, in a new order each round
//! (unless the station keeps its order), with a jingle in some of the breaks. All of it follows
//! from the station's seed, so asking again gives the same answer.

use super::library::Station;

/// Tracks shorter than this are left out (their length was never measured), s.
const MIN_TRACK_SECONDS: f64 = 1.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Song,
    Jingle,
}

/// One item of a broadcast: a song or a jingle (its index in the station's list of them),
/// between two times on the station's clock, s.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slot {
    pub kind: Kind,
    pub index: usize,
    pub start: f64,
    pub end: f64,
}

/// A small, fast random number generator (SplitMix64): the same seed, the same numbers.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// 0..1
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// 0..count
    fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }
}

/// The numbers of the tracks in `tracks` long enough to play.
fn playable(tracks: &[super::library::Track]) -> Vec<usize> {
    (0..tracks.len()).filter(|&index| tracks[index].seconds >= MIN_TRACK_SECONDS).collect()
}

/// Round `round` of the broadcast, starting at `start`: every song once, a jingle in some of the
/// breaks after them. A shuffled round does not start with the song that ended the round before
/// (`previous_last`).
fn round_slots(station: &Station, songs: &[usize], jingles: &[usize], seed: u64, round: u64, start: f64, previous_last: Option<usize>) -> Vec<Slot> {
    let mut random = Random(seed ^ round.wrapping_mul(0x2545_f491_4f6c_dd1d));
    let mut order = songs.to_vec();
    if station.shuffle {
        for index in (1..order.len()).rev() {
            order.swap(index, random.below(index + 1));
        }
        if order.len() > 1 && previous_last == Some(order[0]) {
            order.swap(0, 1);
        }
    }
    let mut slots = Vec::with_capacity(order.len() * 2);
    let mut time = start;
    for song in order {
        let end = time + station.songs[song].seconds;
        slots.push(Slot { kind: Kind::Song, index: song, start: time, end });
        time = end;
        if !jingles.is_empty() && random.unit() < station.jingle_share as f64 {
            let jingle = jingles[random.below(jingles.len())];
            let end = time + station.jingles[jingle].seconds;
            slots.push(Slot { kind: Kind::Jingle, index: jingle, start: time, end });
            time = end;
        }
    }
    slots
}

/// What `station` (broadcasting with `seed`) plays at `time` on its clock (s, from 0), if it
/// has anything to play.
pub fn slot_at(station: &Station, seed: u64, time: f64) -> Option<Slot> {
    let songs = playable(&station.songs);
    if songs.is_empty() {
        return None;
    }
    let jingles = playable(&station.jingles);
    let time = time.max(0.0);
    let mut start = 0.0;
    let mut previous_last = None;
    for round in 0.. {
        let slots = round_slots(station, &songs, &jingles, seed, round, start, previous_last);
        if let Some(slot) = slots.iter().find(|slot| time < slot.end) {
            return Some(*slot);
        }
        previous_last = slots.iter().rev().find(|slot| slot.kind == Kind::Song).map(|slot| slot.index);
        start = slots.last().map_or(start, |slot| slot.end);
    }
    None
}

/// The length of all of a station's songs together, s (the length of a round without jingles).
pub fn songs_length(station: &Station) -> f64 {
    playable(&station.songs).iter().map(|&song| station.songs[song].seconds).sum()
}

#[cfg(test)]
mod tests {
    use super::super::library::Track;
    use super::*;

    fn station(song_seconds: &[f64], jingle_seconds: &[f64], jingle_share: f32) -> Station {
        let tracks = |seconds: &[f64]| seconds.iter().enumerate().map(|(index, &seconds)| Track { file: format!("{index}.mp3"), seconds, ..Track::default() }).collect();
        Station { songs: tracks(song_seconds), jingles: tracks(jingle_seconds), jingle_share, ..Station::default() }
    }

    /// The slots from 0 to `until`, one after another.
    fn broadcast(station: &Station, seed: u64, until: f64) -> Vec<Slot> {
        let mut slots = Vec::new();
        let mut time = 0.0;
        while time < until {
            let slot = slot_at(station, seed, time).expect("something plays");
            assert!(slot.start <= time && time < slot.end, "{slot:?} holds {time}");
            slots.push(slot);
            time = slot.end;
        }
        slots
    }

    #[test]
    fn the_broadcast_runs_on_without_gaps() {
        let station = station(&[180.0, 200.0, 240.0, 210.0], &[10.0, 15.0], 0.5);
        let slots = broadcast(&station, 7, 20_000.0);
        assert!(slots.windows(2).all(|pair| pair[0].end == pair[1].start));
        assert!(slots.iter().any(|slot| slot.kind == Kind::Jingle));
        // the same seed, the same broadcast; another seed, another order
        assert_eq!(slot_at(&station, 7, 12_345.0), slot_at(&station, 7, 12_345.0));
        let order = |seed| broadcast(&station, seed, 3_000.0).iter().filter(|slot| slot.kind == Kind::Song).map(|slot| slot.index).collect::<Vec<_>>();
        assert_ne!(order(7), order(8));
    }

    #[test]
    fn every_song_plays_each_round_and_none_twice_in_a_row() {
        let station = station(&[100.0, 110.0, 120.0, 130.0, 140.0], &[], 0.5);
        let songs: Vec<usize> = broadcast(&station, 3, 30_000.0).iter().map(|slot| slot.index).collect();
        for round in songs.chunks_exact(5) {
            let mut sorted = round.to_vec();
            sorted.sort();
            assert_eq!(sorted, [0, 1, 2, 3, 4]);
        }
        assert!(songs.windows(2).all(|pair| pair[0] != pair[1]));
    }

    #[test]
    fn a_station_in_order_keeps_it_and_unmeasured_tracks_are_left_out() {
        let mut station = station(&[100.0, 0.0, 120.0], &[0.0], 1.0);
        station.shuffle = false;
        let slots = broadcast(&station, 1, 600.0);
        assert!(slots.iter().all(|slot| slot.kind == Kind::Song));
        assert_eq!(slots.iter().map(|slot| slot.index).take(4).collect::<Vec<_>>(), [0, 2, 0, 2]);
        assert_eq!(songs_length(&station), 220.0);
        assert_eq!(slot_at(&super::tests::station(&[0.0], &[], 0.0), 1, 5.0), None);
    }
}
