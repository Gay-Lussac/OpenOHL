// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers' cut lengths kept between solves (O17, item 14's question
//! 30, decided 2026-12-11: "okay but still keep a limit on the list that
//! can be set to avoid overflows").
//!
//! A jumper given by its sag is cut once in its design case and the length
//! kept by everything it depends on (the 128-bit fingerprint of its key's
//! `Debug` text, as the solves' memos keep theirs): equal keys, equal cuts,
//! so what is kept changes only the time, never a result.
//!
//! - **How many**: about twice the jumpers of the largest line solved
//!   since the memo was last forgotten ([`CUTS_PER_JUMPER`]), at least
//!   [`CUTS_AT_LEAST`] (the limit before), and never more than the upper
//!   limit set ([`set_cuts_most`], [`CUTS_MOST`] by default) so that the
//!   memory cannot run over.
//! - **When full**: the least recently used eighth is dropped (before, the
//!   whole memo was forgotten at 20 000 entries — fewer than the 43 041
//!   jumpers of the 12 000-pylon country, whose second weather case then
//!   cut most of them again).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::solve::MemoKey;

/// The cut lengths kept at least (whatever the line's size), unless the
/// upper limit set is lower: the limit before 2026-12-11.
pub const CUTS_AT_LEAST: usize = 20_000;

/// Cut lengths kept per jumper of the largest line solved: a whole
/// line's cuts and as many again for the edits' old ones.
pub const CUTS_PER_JUMPER: usize = 2;

/// The upper limit by default (cut lengths): about 70 MB of memory at
/// most ([`CUT_BYTES_PER_ENTRY`] and the table's spare room), the cuts of
/// a model of 500 000 jumpers.
pub const CUTS_MOST: usize = 1_000_000;

/// Bytes one kept cut takes in the memo's table, besides the table's spare
/// room (a fingerprint of 16 bytes, the length and its last use, and one
/// control byte of the table).
pub const CUT_BYTES_PER_ENTRY: usize = std::mem::size_of::<(MemoKey, (u64, f64))>() + 1;

/// The upper limit set (0: [`CUTS_MOST`]).
static MOST: AtomicUsize = AtomicUsize::new(0);

/// The kept cut lengths.
static CUTS: Mutex<Option<Cuts>> = Mutex::new(None);

/// The memo: lengths by key with their last use.
#[derive(Default)]
struct Cuts {
    map: HashMap<MemoKey, (u64, f64)>,
    /// Counts every lookup and keep: the order of last use.
    clock: u64,
    /// The jumpers of the largest line solved since the memo was forgotten.
    jumpers: usize,
    /// Cuts found kept and cuts made, since the memo was forgotten.
    hits: u64,
    misses: u64,
}

impl Cuts {
    /// The most kept for lines of up to `jumpers` jumpers under the upper
    /// limit `most`.
    fn limit(&self, most: usize) -> usize {
        limit(self.jumpers, most)
    }

    /// Drops the least recently used entries down to `keep` (the newest
    /// kept).
    fn trim(&mut self, keep: usize) {
        if self.map.len() <= keep {
            return;
        }
        let drop = self.map.len() - keep;
        let mut uses: Vec<u64> = self.map.values().map(|(u, _)| *u).collect();
        // Every use is a different tick: the drop-th oldest is the last
        // one dropped.
        let (_, last, _) = uses.select_nth_unstable(drop - 1);
        let last = *last;
        self.map.retain(|_, (u, _)| *u > last);
    }
}

/// The most kept for lines of up to `jumpers` jumpers under the upper
/// limit `most`: [`CUTS_PER_JUMPER`] per jumper, at least
/// [`CUTS_AT_LEAST`], at most `most` (at least one).
pub fn limit(jumpers: usize, most: usize) -> usize {
    jumpers
        .saturating_mul(CUTS_PER_JUMPER)
        .max(CUTS_AT_LEAST)
        .min(most)
        .max(1)
}

/// The upper limit in force (cut lengths).
pub fn cuts_most() -> usize {
    match MOST.load(Ordering::Relaxed) {
        0 => CUTS_MOST,
        n => n,
    }
}

/// Sets the upper limit (cut lengths, at least one; none: [`CUTS_MOST`]);
/// what is kept beyond it is dropped at once (least recently used first)
/// and its memory given back. Only the time changes, never a result.
pub fn set_cuts_most(most: Option<usize>) {
    MOST.store(most.map_or(0, |n| n.max(1)), Ordering::Relaxed);
    let most = cuts_most();
    if let Ok(mut m) = CUTS.lock()
        && let Some(c) = m.as_mut()
    {
        let limit = c.limit(most);
        if c.map.len() > limit {
            c.trim(limit);
            c.map.shrink_to(limit);
        }
    }
}

/// What the memo keeps now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CutsKept {
    /// Cut lengths kept.
    pub entries: usize,
    /// The most kept now (twice the largest line's jumpers, at least
    /// [`CUTS_AT_LEAST`], at most [`CutsKept::most`]).
    pub limit: usize,
    /// The upper limit set.
    pub most: usize,
    /// The jumpers of the largest line solved since the memo was forgotten.
    pub jumpers: usize,
    /// About the memory the memo takes, bytes (its table with its spare
    /// room).
    pub bytes: usize,
    /// Cuts found kept since the memo was forgotten.
    pub hits: u64,
    /// Cuts made (not found kept) since the memo was forgotten.
    pub misses: u64,
}

/// What the memo keeps now (for the settings and the measurements).
pub fn cuts_kept() -> CutsKept {
    let most = cuts_most();
    let Ok(m) = CUTS.lock() else {
        return CutsKept::default();
    };
    m.as_ref().map_or(
        CutsKept {
            limit: limit(0, most),
            most,
            ..CutsKept::default()
        },
        |c| CutsKept {
            entries: c.map.len(),
            limit: c.limit(most),
            most,
            jumpers: c.jumpers,
            bytes: table_bytes(c.map.capacity()),
            hits: c.hits,
            misses: c.misses,
        },
    )
}

/// About the memory the memo takes holding `entries` cut lengths, bytes
/// (its table with its spare room): what an upper limit set may take.
pub fn cuts_memory(entries: usize) -> usize {
    table_bytes(entries)
}

/// About the bytes of a hash table holding `capacity` entries: its slots
/// (a power of two, an eighth spare) of an entry and a control byte each.
fn table_bytes(capacity: usize) -> usize {
    if capacity == 0 {
        return 0;
    }
    let slots = if capacity < 8 {
        (capacity + 1).next_power_of_two()
    } else {
        (capacity * 8 / 7).next_power_of_two()
    };
    slots * CUT_BYTES_PER_ENTRY + 16
}

/// The cut kept under `key`, if any (marked as used now).
pub(super) fn recall(key: &MemoKey) -> Option<f64> {
    let mut m = CUTS.lock().ok()?;
    let c = m.get_or_insert_with(Cuts::default);
    c.clock += 1;
    let now = c.clock;
    match c.map.get_mut(key) {
        Some((used, l)) => {
            *used = now;
            c.hits += 1;
            Some(*l)
        }
        None => {
            c.misses += 1;
            None
        }
    }
}

/// Whether a cut is kept under `key` (its last use unchanged).
pub(super) fn is_kept(key: &MemoKey) -> bool {
    CUTS.lock()
        .is_ok_and(|m| m.as_ref().is_some_and(|c| c.map.contains_key(key)))
}

/// Keeps `length` under `key`, made for a line of `jumpers` jumpers; then,
/// past the limit, drops the least recently used eighth.
pub(super) fn keep(key: MemoKey, length: f64, jumpers: usize) {
    let most = cuts_most();
    let Ok(mut m) = CUTS.lock() else {
        return;
    };
    let c = m.get_or_insert_with(Cuts::default);
    c.jumpers = c.jumpers.max(jumpers);
    c.clock += 1;
    c.map.insert(key, (c.clock, length));
    let limit = c.limit(most);
    if c.map.len() > limit {
        c.trim(limit - limit / 8);
    }
}

/// Forgets every cut kept (a solve from scratch), its memory given back.
pub(super) fn forget() {
    if let Ok(mut m) = CUTS.lock() {
        *m = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u64) -> MemoKey {
        crate::solve::memo_key_of_large(&n)
    }

    /// The memo's own table never holds more than its limit, and what it
    /// drops when full is the least recently used.
    #[test]
    fn the_cuts_kept_stay_within_the_limit_least_recently_used_dropped() {
        let mut c = Cuts::default();
        for limit in [1, 2, 3, 8, 9, 100] {
            c.map.clear();
            // Every key's last use, also of those dropped.
            let mut used = std::collections::HashMap::new();
            for n in 0..(5 * limit as u64 + 7) {
                // Every other one found again before the next is kept
                // (as `recall` then `keep`): those stay longer.
                if n % 2 == 1 {
                    c.clock += 1;
                    if let Some(e) = c.map.get_mut(&key(n - 1)) {
                        e.0 = c.clock;
                        used.insert(n - 1, c.clock);
                    }
                }
                c.clock += 1;
                c.map.insert(key(n), (c.clock, n as f64));
                used.insert(n, c.clock);
                if c.map.len() > limit {
                    c.trim(limit - limit / 8);
                }
                assert!(c.map.len() <= limit, "{} > {limit}", c.map.len());
                // The one just kept is kept.
                assert!(c.map.contains_key(&key(n)));
                // Every one dropped was used before every one kept.
                let (kept, dropped): (Vec<_>, Vec<_>) = used
                    .iter()
                    .partition(|(n, _)| c.map.contains_key(&key(**n)));
                let first_kept = kept.iter().map(|(_, u)| **u).min().unwrap();
                assert!(dropped.iter().all(|(_, u)| **u < first_kept));
            }
        }
    }

    /// The limit follows the line, at least the limit of before, at most
    /// the upper limit set.
    #[test]
    fn the_limit_follows_the_line_under_the_upper_limit() {
        assert_eq!(limit(0, CUTS_MOST), CUTS_AT_LEAST);
        assert_eq!(limit(43_041, CUTS_MOST), 86_082);
        assert_eq!(limit(43_041, 50_000), 50_000);
        assert_eq!(limit(10, 5), 5);
        assert_eq!(limit(10, 0), 1);
        assert_eq!(limit(usize::MAX, CUTS_MOST), CUTS_MOST);
        assert!(table_bytes(86_082) < 86_082 * 2 * CUT_BYTES_PER_ENTRY);
        assert!(table_bytes(86_082) >= 86_082 * CUT_BYTES_PER_ENTRY);
    }
}
