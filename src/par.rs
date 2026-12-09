//! Deterministic data parallelism on scoped threads (the world is built on all cores).

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Splits `0..n` into ranges, runs `f` on them on all cores and returns the results in the
/// order of the ranges, so that merging them gives the same output as a single sequential pass.
pub fn map_ranges<T: Send>(n: usize, f: impl Fn(Range<usize>) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map(|t| t.get()).unwrap_or(1);
    // several ranges per thread even out uneven work (a few large buildings, dense areas)
    let parts = (threads * 8).clamp(1, n.max(1));
    let range = |k: usize| k * n / parts..(k + 1) * n / parts;
    if threads == 1 || parts == 1 {
        return (0..parts).map(|k| f(range(k))).collect();
    }
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<T>>> = Mutex::new((0..parts).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..threads.min(parts) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= parts {
                    break;
                }
                let r = f(range(k));
                results.lock().expect("a worker panicked")[k] = Some(r);
            });
        }
    });
    results.into_inner().expect("a worker panicked").into_iter().map(|r| r.expect("every range is processed")).collect()
}

/// `f` applied to every item, on all cores, results in item order.
pub fn map<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    map_ranges(items.len(), |r| items[r].iter().map(&f).collect::<Vec<_>>()).into_iter().flatten().collect()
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
        assert_eq!(map(&items, |x| x * x), items.iter().map(|x| x * x).collect::<Vec<_>>());
        let ranges = map_ranges(1000, |r| r);
        assert_eq!(ranges.first().map(|r| r.start), Some(0));
        assert!(ranges.windows(2).all(|w| w[0].end == w[1].start));
        assert_eq!(ranges.last().map(|r| r.end), Some(1000));
    }

    #[test]
    fn empty() {
        assert!(map(&[] as &[u8], |x| *x).is_empty());
        assert!(map_ranges(0, |r| r.len()).iter().all(|n| *n == 0));
    }
}
