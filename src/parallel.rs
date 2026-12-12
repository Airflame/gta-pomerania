//! Deterministic data parallelism on scoped threads (the world is built on all cores).

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Several ranges per thread even out uneven work (a few large buildings, dense areas).
const RANGES_PER_THREAD: usize = 8;

/// Splits `0..count` into ranges, runs `work` on them on all cores and returns the results in the
/// order of the ranges, so that merging them gives the same output as a single sequential pass.
pub fn map_ranges<T: Send>(count: usize, work: impl Fn(Range<usize>) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map(|threads| threads.get()).unwrap_or(1);
    let parts = (threads * RANGES_PER_THREAD).clamp(1, count.max(1));
    let range = |part: usize| part * count / parts..(part + 1) * count / parts;
    if threads == 1 || parts == 1 {
        return (0..parts).map(|part| work(range(part))).collect();
    }
    let next_part = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<T>>> = Mutex::new((0..parts).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(parts) {
            scope.spawn(|| loop {
                let part = next_part.fetch_add(1, Ordering::Relaxed);
                if part >= parts {
                    break;
                }
                let result = work(range(part));
                results.lock().expect("a worker panicked")[part] = Some(result);
            });
        }
    });
    results.into_inner().expect("a worker panicked").into_iter().map(|result| result.expect("every range is processed")).collect()
}

/// `work` applied to every item, on all cores, results in item order.
pub fn map<T: Sync, U: Send>(items: &[T], work: impl Fn(&T) -> U + Sync) -> Vec<U> {
    map_ranges(items.len(), |range| items[range].iter().map(&work).collect::<Vec<_>>()).into_iter().flatten().collect()
}

/// Frees `garbage` on a background thread. (The Windows heap takes a long time to free hundreds
/// of megabytes in tens of thousands of buffers, which would otherwise hold up loading.)
pub fn drop_later<T: Send + 'static>(garbage: T) {
    std::thread::spawn(move || drop(garbage));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_in_order() {
        let items: Vec<u64> = (0..10_000).collect();
        assert_eq!(map(&items, |item| item * item), items.iter().map(|item| item * item).collect::<Vec<_>>());
        let ranges = map_ranges(1000, |range| range);
        assert_eq!(ranges.first().map(|range| range.start), Some(0));
        assert!(ranges.windows(2).all(|pair| pair[0].end == pair[1].start));
        assert_eq!(ranges.last().map(|range| range.end), Some(1000));
    }

    #[test]
    fn empty() {
        assert!(map(&[] as &[u8], |item| *item).is_empty());
        assert!(map_ranges(0, |range| range.len()).iter().all(|length| *length == 0));
    }
}
