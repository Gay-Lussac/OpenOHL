// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Work split over every core, one way for every crate (code review
//! 2026-12-20, C1): as many threads as cores (less those a program leaves
//! free, [`leave_free`]), each taking the next item in turn; the answers in
//! the items' order, each the one given alone; a panic in one raised again
//! here as it was.

use std::sync::atomic::{AtomicUsize, Ordering};

/// The cores left free of the work split here (0 unless a program says
/// otherwise with [`leave_free`]).
static LEFT_FREE: AtomicUsize = AtomicUsize::new(0);

/// Leaves `n` of the cores free of the work split here from now on, for
/// the program's own threads (OHL-Design leaves two for its window's
/// thread, decision of 2026-12-21): [`count`] gives the cores less `n`, at
/// least one. Only how many threads work changes: every answer is the
/// same, in the same order.
pub fn leave_free(n: usize) {
    LEFT_FREE.store(n, Ordering::Relaxed);
}

/// The number of cores (one where it cannot be told), less those left
/// free ([`leave_free`]), at least one.
pub fn count() -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .saturating_sub(LEFT_FREE.load(Ordering::Relaxed))
        .max(1)
}

/// `make` of each of `of`, in their order, one after the other on every
/// core (as many threads as cores, fewer where there are fewer items, each
/// taking the next item in turn); the first that fails, in their order
/// (once one fails, no other is begun). A panic in one is raised again
/// here, as it was.
pub fn on_every_core<T: Sync, U: Send, E: Send>(
    of: &[T],
    make: impl Fn(&T) -> Result<U, E> + Sync,
) -> Result<Vec<U>, E> {
    let threads = count().min(of.len());
    let next = AtomicUsize::new(0);
    let work = || {
        let mut made = Vec::new();
        while let Some((i, t)) = {
            let i = next.fetch_add(1, Ordering::Relaxed);
            of.get(i).map(|t| (i, t))
        } {
            let one = make(t);
            if one.is_err() {
                // (Nothing more is begun.)
                next.store(of.len(), Ordering::Relaxed);
            }
            made.push((i, one));
        }
        made
    };
    let mut all: Vec<(usize, Result<U, E>)> = std::thread::scope(|s| {
        let handles: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
        let mut all = work();
        for h in handles {
            all.extend(h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
        }
        all
    });
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}

/// `f` of each of `parts`, in their order, worked out on every core (one
/// thread a core, each part taken in turn).
pub fn each_part<T: Sync, U: Send>(parts: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let Ok(made) = on_every_core(parts, |p| Ok::<_, std::convert::Infallible>(f(p)));
    made
}

/// `f` of each of `items`, in their order, worked out on every core by
/// parts of `per` items (at least one), each part taken in turn by one of
/// as many threads as cores; each answer is the one `f` gives alone.
pub fn map_by_parts<T: Sync, U: Send>(
    items: &[T],
    per: usize,
    f: impl Fn(&T) -> U + Sync,
) -> Vec<U> {
    let parts: Vec<&[T]> = items.chunks(per.max(1)).collect();
    each_part(&parts, |part| part.iter().map(&f).collect::<Vec<U>>())
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    /// The text of a panic raised by `f`.
    fn raised(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
        let message = std::panic::catch_unwind(f).unwrap_err();
        message
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| message.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()
    }

    /// In their order, each as alone, whatever the parts; the first
    /// failure in their order; a panic raised again with its own message.
    #[test]
    fn parts_give_each_answer_in_order() {
        let items: Vec<u64> = (0..10_007).collect();
        let want: Vec<u64> = items.iter().map(|k| k * k + 1).collect();
        for per in [0, 1, 3, 1000, 20_000] {
            assert_eq!(
                super::map_by_parts(&items, per, |k| k * k + 1),
                want,
                "{per}"
            );
        }
        assert!(super::map_by_parts(&[] as &[u8], 4, |k| *k).is_empty());
        assert_eq!(super::each_part(&[3u8, 1, 2], |k| k * 2), vec![6, 2, 4]);
        assert_eq!(
            super::on_every_core(&items, |k| Ok::<_, ()>(k + 1)).unwrap(),
            items.iter().map(|k| k + 1).collect::<Vec<_>>()
        );
        let failed =
            super::on_every_core(&items, |k| if *k % 1000 == 999 { Err(*k) } else { Ok(*k) });
        assert_eq!(failed, Err(999));
        let text = raised(|| {
            super::map_by_parts(&items, 10, |k| {
                assert!(*k != 5_000, "the item 5000");
                *k
            });
        });
        assert!(text.contains("the item 5000"), "{text}");
    }

    /// Whatever is left free, the same answers in the same order; never
    /// fewer than one core.
    #[test]
    fn cores_left_free_give_the_same_answers() {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let items: Vec<u64> = (0..5_003).collect();
        let want: Vec<u64> = items.iter().map(|k| k * 3 + 7).collect();
        for n in [0, 1, 2, cores - 1, cores, cores + 3, usize::MAX] {
            super::leave_free(n);
            assert_eq!(super::count(), cores.saturating_sub(n).max(1), "{n}");
            assert_eq!(super::map_by_parts(&items, 7, |k| k * 3 + 7), want, "{n}");
            assert_eq!(
                super::on_every_core(&items, |k| Ok::<_, ()>(k * 3 + 7)).unwrap(),
                want,
                "{n}"
            );
            assert_eq!(super::each_part(&[3u8, 1, 2], |k| k * 2), vec![6, 2, 4]);
        }
        super::leave_free(0);
        assert_eq!(super::count(), cores);
    }
}
