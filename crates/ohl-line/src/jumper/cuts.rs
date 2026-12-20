// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers' cut lengths kept between solves (O17, item 14's question
//! 30, decided 2026-12-11: "okay but still keep a limit on the list that
//! can be set to avoid overflows").
//!
//! A jumper given by its sag is cut once in its design case and the length
//! kept by everything it depends on ([`CutKey`]): equal keys, equal cuts,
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
//! - **Between runs** (decided 2026-12-16): a program may hand in the
//!   lengths of earlier runs ([`know_cuts`]) and take out those made and
//!   used since ([`take_cuts`]); the file they are kept in, and what makes
//!   it trustworthy, is the program's (`ohl-io`'s `cut_file`). Handed in
//!   lengths must come from the same method ([`CUT_METHOD`]).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What a cut length is kept under: the fingerprint of everything it
/// depends on ([`crate::reference::StableHash`] of its `Debug` text, the
/// numbers exactly), the same in every build and every run.
pub type CutKey = [u64; 2];

/// The version of the method a cut length is found with, for lengths kept
/// between runs: to be raised whenever the length found for the same
/// inputs can change, in its last bit too — the jumpers' own solves, the
/// sections' at their ends, the wires' data worked out for them. (Another
/// input in the key needs nothing: its keys are others.) A test with fixed
/// lengths fails when it was forgotten (`the_cut_lengths_of_this_method`).
///
/// - 1: 2026-12-16.
/// - 2: 2026-12-16, the rod's solve finished where it was left half-way, its
///   damping, the lengths at a change of the number of pieces.
/// - 3: 2026-12-17, a length whose wire turns over kept as a negative
///   number (`CutLength`); other starts where a length of the search does
///   not solve from the hanging wire.
/// - 4: 2026-12-20, the keys the first 128 bits of the SHA-256 of their
///   text (FNV-1a before); the lengths the same.
pub const CUT_METHOD: u32 = 4;

/// A jumper's cut length as it is kept: the length, and whether the wire cut
/// to it turns over, its shape of lowest energy being another one than the
/// one of the sag asked. Kept as one number, the length negative where it
/// does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CutLength {
    pub length: f64,
    pub turns_over: bool,
}

impl CutLength {
    fn kept(self) -> f64 {
        if self.turns_over {
            -self.length
        } else {
            self.length
        }
    }

    fn of(kept: f64) -> Self {
        Self {
            length: kept.abs(),
            turns_over: kept < 0.0,
        }
    }
}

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
pub const CUT_BYTES_PER_ENTRY: usize = std::mem::size_of::<(CutKey, (u64, f64))>() + 1;

/// The upper limit set (0: [`CUTS_MOST`]).
static MOST: AtomicUsize = AtomicUsize::new(0);

/// The kept cut lengths.
static CUTS: Mutex<Option<Cuts>> = Mutex::new(None);

/// The memo: lengths by key with their last use.
#[derive(Default)]
struct Cuts {
    map: HashMap<CutKey, (u64, f64)>,
    /// Counts every lookup and keep: the order of last use.
    clock: u64,
    /// The jumpers of the largest line solved since the memo was forgotten.
    jumpers: usize,
    /// Cuts found kept and cuts made, since the memo was forgotten.
    hits: u64,
    misses: u64,
    /// The lengths of earlier runs ([`know_cuts`]).
    known: Known,
}

/// The lengths of earlier runs, and what a program takes out for the next
/// ones.
#[derive(Default)]
struct Known {
    /// Whether a program keeps lengths between runs (else nothing is put
    /// aside for it).
    wanted: bool,
    /// Where they come from, asked at the first length not in the memo.
    #[allow(clippy::type_complexity)]
    read: Option<Box<dyn FnOnce() -> Vec<(CutKey, f64)> + Send>>,
    /// By key, ascending.
    lengths: Vec<(CutKey, f64)>,
    /// Those of them used, and the lengths made, since last taken out.
    taken: CutsTaken,
    /// How many of them were used.
    used: u64,
}

impl Known {
    fn bytes(&self) -> usize {
        let entries = [&self.lengths, &self.taken.made, &self.taken.found];
        entries.iter().map(|v| v.capacity()).sum::<usize>() * std::mem::size_of::<(CutKey, f64)>()
    }

    /// The length known under `key`, at most `most` of them held.
    fn recall(&mut self, key: &CutKey, most: usize) -> Option<f64> {
        if let Some(read) = self.read.take() {
            self.lengths = read();
            // (The first ones are the ones used last.)
            self.lengths.truncate(most);
            self.lengths.retain(|(_, l)| l.is_finite() && *l != 0.0);
            self.lengths.shrink_to_fit();
            self.lengths.sort_unstable_by_key(|(key, _)| *key);
        }
        let at = self.lengths.binary_search_by_key(key, |(k, _)| *k).ok()?;
        let length = self.lengths[at].1;
        self.used += 1;
        if self.taken.found.len() < most {
            self.taken.found.push((*key, length));
        }
        Some(length)
    }
}

/// The cut lengths a program keeps for its next runs ([`take_cuts`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutsTaken {
    /// Made here.
    pub made: Vec<(CutKey, f64)>,
    /// Handed in and used here.
    pub found: Vec<(CutKey, f64)>,
}

impl Cuts {
    /// The most kept for lines of up to `jumpers` jumpers under the upper
    /// limit `most`.
    fn limit(&self, most: usize) -> usize {
        limit(self.jumpers, most)
    }

    /// Keeps `length` under `key`, for a line of `jumpers` jumpers, the
    /// upper limit `most`; past the limit drops the least recently used
    /// eighth.
    fn put(&mut self, key: CutKey, length: f64, jumpers: usize, most: usize) {
        self.jumpers = self.jumpers.max(jumpers);
        self.clock += 1;
        self.map.insert(key, (self.clock, length));
        let limit = self.limit(most);
        if self.map.len() > limit {
            self.trim(limit - limit / 8);
        }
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
        if c.known.lengths.len() > most {
            c.known.lengths = Vec::new();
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
    /// Cuts taken from an earlier run ([`know_cuts`]) since the memo was
    /// forgotten.
    pub known: u64,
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
            bytes: table_bytes(c.map.capacity()) + c.known.bytes(),
            hits: c.hits,
            misses: c.misses,
            known: c.known.used,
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

/// From now on, the cut lengths of earlier runs that `read` gives are taken
/// where their key is asked, and what is made and used is put aside for
/// [`take_cuts`]. `read` is asked once, at the first cut not in the memo
/// (other threads cutting jumpers wait for it); the lengths used last
/// first, since no more than the upper limit ([`set_cuts_most`]) are held
/// (24 bytes each). They must be lengths taken out by the same method
/// ([`CUT_METHOD`]) on the same kind of computer, unchanged: nothing here
/// can tell a wrong one, but for one that is no length at all.
pub fn know_cuts(read: impl FnOnce() -> Vec<(CutKey, f64)> + Send + 'static) {
    if let Ok(mut m) = CUTS.lock() {
        let known = &mut m.get_or_insert_with(Cuts::default).known;
        known.wanted = true;
        known.read = Some(Box::new(read));
    }
}

/// The cut lengths made, and those handed in that were used, since last
/// taken out; none unless [`know_cuts`] was called.
pub fn take_cuts() -> CutsTaken {
    CUTS.lock()
        .ok()
        .and_then(|mut m| Some(std::mem::take(&mut m.as_mut()?.known.taken)))
        .unwrap_or_default()
}

/// The cut kept under `key`, if any (marked as used now), from the memo or
/// from an earlier run; asked for a line of `jumpers` jumpers.
pub(super) fn recall(key: &CutKey, jumpers: usize) -> Option<CutLength> {
    let most = cuts_most();
    let mut m = CUTS.lock().ok()?;
    let c = m.get_or_insert_with(Cuts::default);
    c.clock += 1;
    let now = c.clock;
    if let Some((used, l)) = c.map.get_mut(key) {
        *used = now;
        c.hits += 1;
        return Some(CutLength::of(*l));
    }
    let known = c.known.recall(key, most);
    match known {
        Some(length) => c.put(*key, length, jumpers, most),
        None => c.misses += 1,
    }
    known.map(CutLength::of)
}

/// Whether a cut is kept under `key` (its last use unchanged).
pub(super) fn is_kept(key: &CutKey) -> bool {
    CUTS.lock()
        .is_ok_and(|m| m.as_ref().is_some_and(|c| c.map.contains_key(key)))
}

/// Keeps `cut` under `key`, made for a line of `jumpers` jumpers; then,
/// past the limit, drops the least recently used eighth.
pub(super) fn keep(key: CutKey, cut: CutLength, jumpers: usize) {
    let length = cut.kept();
    let most = cuts_most();
    let Ok(mut m) = CUTS.lock() else {
        return;
    };
    let c = m.get_or_insert_with(Cuts::default);
    c.put(key, length, jumpers, most);
    if c.known.wanted && c.known.taken.made.len() < most {
        c.known.taken.made.push((key, length));
    }
}

/// Forgets every cut kept, those of earlier runs too (a solve from
/// scratch), its memory given back. What a program takes out for its next
/// runs ([`take_cuts`]) stays, and goes on.
pub(super) fn forget() {
    if let Ok(mut m) = CUTS.lock()
        && let Some(c) = m.as_mut()
    {
        let known = Known {
            wanted: c.known.wanted,
            taken: std::mem::take(&mut c.known.taken),
            ..Known::default()
        };
        *c = Cuts {
            known,
            ..Cuts::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u64) -> CutKey {
        [n, !n]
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

    /// A cut kept as one number comes back as it was, a wire that turns over
    /// among them.
    #[test]
    fn a_cut_that_turns_over_is_kept_as_such() {
        for turns_over in [false, true] {
            let cut = CutLength {
                length: 7.25,
                turns_over,
            };
            assert_eq!(CutLength::of(cut.kept()), cut);
        }
    }

    /// The lengths of earlier runs: asked for once, at the first one not in
    /// the memo, taken by their key alone, no more than the limit held (the
    /// first ones), none that is no length; those used are said once.
    #[test]
    fn lengths_of_earlier_runs_are_taken_by_their_key() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let handed = || {
            ASKED.fetch_add(1, Ordering::Relaxed);
            let mut all = vec![(key(9), f64::NAN), (key(8), -0.0), (key(7), 0.0)];
            all.extend((0..5).rev().map(|n| (key(n), 1.0 + n as f64)));
            all
        };
        let mut known = Known {
            wanted: true,
            read: Some(Box::new(handed)),
            ..Known::default()
        };
        assert_eq!(ASKED.load(Ordering::Relaxed), 0);
        assert_eq!(known.recall(&key(3), 100), Some(4.0));
        assert_eq!(known.recall(&key(0), 100), Some(1.0));
        for none in [5, 7, 8, 9] {
            assert_eq!(known.recall(&key(none), 100), None);
        }
        assert_eq!(ASKED.load(Ordering::Relaxed), 1);
        assert_eq!(known.taken.found, vec![(key(3), 4.0), (key(0), 1.0)]);
        assert_eq!(known.used, 2);
        // At most five: the three that are none and the first two.
        let mut few = Known {
            read: Some(Box::new(handed)),
            ..Known::default()
        };
        assert_eq!(few.recall(&key(4), 5), Some(5.0));
        assert_eq!(few.recall(&key(3), 5), Some(4.0));
        assert_eq!(few.recall(&key(2), 5), None);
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
