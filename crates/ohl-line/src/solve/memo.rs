// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Memos of solves (performance review of 2026-10-26, approved):
//! work done once and taken again while nothing it depends on changed —
//! the same results bit for bit, as the same deterministic code on the
//! same inputs gives them.
//!
//! - **The weather-independent parts of a section solve** (review item 5):
//!   its holders with the strain strings' estimated weights and its
//!   stringing reference, the stringing state of a cable with stress-strain
//!   curves, and the final state after creep or after load. Every case and
//!   every wind state of a run solves them again otherwise.
//! - **Whole line solves** ([`solve_line_memo`], review item 4): the
//!   checks that solve the line in their weather cases and wind states —
//!   clearances by zone, vegetation, safety volumes, phase distances,
//!   internal clearances, tensions, strings — take a solve of the same
//!   line in the same case from the memo. Only full solves are kept: never
//!   OHL-Design's cases updated edit by edit (they may differ from a full
//!   solve, see performance.md).
//!
//! Keys: 128-bit fingerprints of the inputs' `Debug` text — every field,
//! the numbers exactly (shortest round-trip form) — so a change of any
//! input (a line edit, a library edit, another weather case, another
//! iteration limit) is another key: an old entry is never taken for it.
//! Failed solves are not kept (a stop on a time limit or a cancel depends
//! on the moment). Memory is bounded: the least recently used entries go
//! first ([`PARTS_LIMIT`], [`SOLVES_BYTES`]), and the whole solves of a
//! line no longer among the last [`SOLVED_LINES`] lines are dropped (a
//! line edited: its old solves go).

use std::collections::HashMap;
use std::fmt::{Debug, Write as _};
use std::hash::{DefaultHasher, Hasher};
use std::sync::{Arc, Mutex};

use ohl_cables::Cable;
use ohl_core::budget::Budget;
use ohl_weather::WeatherCase;

use super::{
    FinalState, Holder, Reference, SectionShape, estimate_strain_weights, holders_of, reference,
};
use crate::condition::Condition;
use crate::{Line, LineError, Section};

/// A 128-bit fingerprint of values' `Debug` text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Key(u64, u64);

/// Feeds `Debug` text into two independent hashes.
struct Fingerprint(DefaultHasher, DefaultHasher);

impl std::fmt::Write for Fingerprint {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        self.1.write(s.as_bytes());
        Ok(())
    }
}

/// The fingerprint of `parts` (each one's `Debug` text, separated).
pub(crate) fn key(parts: &[&dyn Debug]) -> Key {
    let mut f = Fingerprint(DefaultHasher::new(), DefaultHasher::new());
    // The second hash differs from the first from the start.
    f.1.write_u8(0xA5);
    for p in parts {
        // Writing into a hash never fails.
        let _ = write!(f, "{p:?}\u{1f}");
    }
    Key(f.0.finish(), f.1.finish())
}

/// [`key`] of one large part (the same fingerprint, bit for bit): its
/// `Debug` text written into a buffer kept on the thread, then fed to the
/// hashes at once (item 14's question 30, 2026-12-11: a jumper's cut key,
/// about 70 kB of text, fed piece by piece took about 5 % of a whole
/// case's solve).
pub(crate) fn key_of_large(part: &dyn Debug) -> Key {
    thread_local! {
        static TEXT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    }
    TEXT.with(|t| {
        // (Taken already: a part's `Debug` asking for a key itself.)
        let Ok(mut text) = t.try_borrow_mut() else {
            return key(&[part]);
        };
        text.clear();
        // Writing into a string never fails.
        let _ = write!(text, "{part:?}\u{1f}");
        let mut f = Fingerprint(DefaultHasher::new(), DefaultHasher::new());
        f.1.write_u8(0xA5);
        let _ = f.write_str(&text);
        Key(f.0.finish(), f.1.finish())
    })
}

/// Entries at most per memo of a solve's parts.
pub const PARTS_LIMIT: usize = 4096;

/// Estimated bytes at most of the whole solves kept.
pub const SOLVES_BYTES: usize = 512 << 20;

/// Lines whose whole solves are kept (the most recent).
pub const SOLVED_LINES: usize = 4;

/// A least-recently-used store.
struct Lru<V> {
    map: HashMap<Key, (u64, usize, V)>,
    clock: u64,
    bytes: usize,
}

impl<V: Clone> Lru<V> {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            clock: 0,
            bytes: 0,
        }
    }

    fn get(&mut self, k: &Key) -> Option<V> {
        self.clock += 1;
        let clock = self.clock;
        self.map.get_mut(k).map(|e| {
            e.0 = clock;
            e.2.clone()
        })
    }

    /// Keeps `v` (about `bytes` of memory); then drops the least recently
    /// used entries while there are more than `entries` or `max_bytes`.
    fn put(&mut self, k: Key, v: V, bytes: usize, entries: usize, max_bytes: usize) {
        self.clock += 1;
        if let Some((_, b, _)) = self.map.insert(k, (self.clock, bytes, v)) {
            self.bytes -= b;
        }
        self.bytes += bytes;
        while self.map.len() > entries || (self.bytes > max_bytes && self.map.len() > 1) {
            let Some(oldest) = self.map.iter().min_by_key(|(_, e)| e.0).map(|(k, _)| *k) else {
                break;
            };
            if let Some((_, b, _)) = self.map.remove(&oldest) {
                self.bytes -= b;
            }
        }
    }

    fn retain(&mut self, mut keep: impl FnMut(&Key) -> bool) {
        let mut freed = 0;
        self.map.retain(|k, e| {
            let kept = keep(k);
            if !kept {
                freed += e.1;
            }
            kept
        });
        self.bytes -= freed;
    }
}

/// A section's holders (the strain strings' weights estimated) and its
/// stringing reference: what every case of it starts from.
pub(super) struct Prepared {
    pub(super) layout: Vec<Holder>,
    pub(super) weights: Vec<Option<f64>>,
    pub(super) reference: Reference,
    /// Its stringing worked back from a final condition (none: an initial
    /// value, or clipped in).
    pub(super) worked_back: Option<super::WorkedBack>,
    /// Its memo key (the stringing state of curves builds on it).
    pub(super) key: Key,
}

impl Prepared {
    /// `section` as strung initially: with a stringing worked back from a
    /// final condition, the section at the initial tension found; else the
    /// section itself.
    pub(super) fn as_strung<'a>(&self, section: &'a Section) -> std::borrow::Cow<'a, Section> {
        as_strung(self.worked_back.as_ref(), section)
    }
}

/// [`Prepared::as_strung`] of a stringing worked back.
fn as_strung<'a>(
    worked_back: Option<&super::WorkedBack>,
    section: &'a Section,
) -> std::borrow::Cow<'a, Section> {
    match worked_back {
        Some(w) => {
            let mut s = section.clone();
            s.stringing = crate::Stringing::tension(w.initial, w.temperature);
            std::borrow::Cow::Owned(s)
        }
        None => std::borrow::Cow::Borrowed(section),
    }
}

type Parts<V> = Mutex<Option<Lru<V>>>;

static PREPARED: Parts<Arc<Prepared>> = Mutex::new(None);
static FINAL: Parts<FinalState> = Mutex::new(None);
static STRINGING: Parts<Arc<Vec<f64>>> = Mutex::new(None);
static GAP: Parts<ohl_cables::mechanics::Mechanics> = Mutex::new(None);

fn recall<V: Clone>(memo: &Parts<V>, k: &Key) -> Option<V> {
    memo.lock()
        .ok()
        .and_then(|mut m| m.get_or_insert_with(Lru::new).get(k))
}

fn keep<V: Clone>(memo: &Parts<V>, k: Key, v: V) {
    if let Ok(mut m) = memo.lock() {
        m.get_or_insert_with(Lru::new)
            .put(k, v, 1, PARTS_LIMIT, usize::MAX);
    }
}

/// [`estimate_strain_weights`] and [`reference`] of `section` (its holders
/// from `line`), from the memo when solved before. A stringing value in a
/// final condition is worked back to the initial one first
/// ([`super::final_stringing::work_back`]): it depends on the line's
/// creep-stretch cases, bimetallic model and calculation options too, which
/// are then part of the key.
pub(super) fn prepared(
    line: &Line,
    section: &Section,
    cable: &Cable,
    budget: &Budget,
) -> Result<Arc<Prepared>, LineError> {
    // A load case's own weather on its spans (2026-11-29) is no part of
    // the stringing: the same as the section without it.
    let bare;
    let section = match without_case_spans(section) {
        Some(s) => {
            bare = s;
            &bare
        }
        None => section,
    };
    let holders = holders_of(line, section)?;
    let final_condition = !section.stringing.condition().is_initial();
    let k = if final_condition {
        key(&[
            section,
            &holders,
            cable,
            &budget.iteration_limit(),
            &line.condition_cases,
            &line.creep_stretch.hot,
            &line.bimetallic,
            &line.solver,
        ])
    } else {
        key(&[section, &holders, cable, &budget.iteration_limit()])
    };
    if let Some(p) = recall(&PREPARED, &k) {
        return Ok(p);
    }
    let worked_back = if final_condition {
        Some(super::final_stringing::work_back(
            line, section, &holders, cable, budget,
        )?)
    } else {
        None
    };
    let strung = as_strung(worked_back.as_ref(), section);
    let (layout, weights) = estimate_strain_weights(&strung, holders, cable, budget)?;
    let reference = reference(&strung, &layout, cable, budget)?;
    let p = Arc::new(Prepared {
        layout,
        weights,
        reference,
        worked_back,
        key: k,
    });
    keep(&PREPARED, k, p.clone());
    Ok(p)
}

/// The spans' tensions in the stringing state of a cable with curves
/// (`solve` works them out), for the section of `prepared` solved with the
/// line's calculation options `options` (they are set on its reference).
pub(super) fn stringing(
    prepared: &Prepared,
    options: &dyn Debug,
    solve: impl FnOnce() -> Result<Vec<f64>, LineError>,
) -> Result<Arc<Vec<f64>>, LineError> {
    let k = key(&[&prepared.key, options]);
    if let Some(t) = recall(&STRINGING, &k) {
        return Ok(t);
    }
    let t = Arc::new(solve()?);
    keep(&STRINGING, k, t.clone());
    Ok(t)
}

/// The mechanics of a gap-type conductor as strung in the section of
/// `prepared` — its outer strands' offset set by that stringing state
/// (`build` works them out) — from the memo when worked out before.
pub(super) fn gap_mechanics(
    prepared: &Prepared,
    build: impl FnOnce() -> Result<ohl_cables::mechanics::Mechanics, LineError>,
) -> Result<ohl_cables::mechanics::Mechanics, LineError> {
    if let Some(m) = recall(&GAP, &prepared.key) {
        return Ok(m);
    }
    let m = build()?;
    keep(&GAP, prepared.key, m.clone());
    Ok(m)
}

/// The section without a load case's own weather on its spans
/// ([`Section::case_spans`]); none when it has none.
fn without_case_spans(section: &Section) -> Option<Section> {
    (!section.case_spans.is_empty()).then(|| Section {
        case_spans: Vec::new(),
        ..section.clone()
    })
}

/// [`super::final_state`], from the memo when worked out before.
pub(super) fn final_state(
    line: &Line,
    section: &Section,
    cable: &Cable,
    condition: Condition,
    budget: &Budget,
) -> Result<FinalState, LineError> {
    // Nor of the final state (its stretch is the line's).
    let bare;
    let section = match without_case_spans(section) {
        Some(s) => {
            bare = s;
            &bare
        }
        None => section,
    };
    let holders = holders_of(line, section)?;
    let k = key(&[
        section,
        &holders,
        cable,
        &line.bimetallic,
        &line.condition_cases,
        &line.creep_stretch.hot,
        &condition,
        &budget.iteration_limit(),
    ]);
    if let Some(f) = recall(&FINAL, &k) {
        return Ok(f);
    }
    let f = super::final_state(line, section, cable, condition, budget)?;
    keep(&FINAL, k, f.clone());
    Ok(f)
}

type Solved = Arc<Vec<Result<SectionShape, LineError>>>;
type Live = Arc<crate::incremental::SolvedLine>;

/// Whole solves kept, and the lines they are of (most recent last).
struct Solves<V> {
    lru: Lru<V>,
    /// Per key: its line's key.
    line_of: HashMap<Key, Key>,
    lines: Vec<Key>,
}

static SOLVES: Mutex<Option<Solves<Solved>>> = Mutex::new(None);
static LIVE: Mutex<Option<Solves<Live>>> = Mutex::new(None);

/// The solve of `line` with the other inputs `rest` from `store`, else
/// `solve`d: (the solve, about how many bytes it takes — none: not to be
/// kept).
fn through<V: Clone>(
    store: &Mutex<Option<Solves<V>>>,
    line: &Line,
    rest: &[&dyn Debug],
    solve: impl FnOnce() -> (V, Option<usize>),
) -> V {
    let line_key = key(&[line]);
    let mut parts: Vec<&dyn Debug> = vec![&line_key];
    parts.extend_from_slice(rest);
    let k = key(&parts);
    let found = store.lock().ok().and_then(|mut m| {
        let m = m.as_mut()?;
        let v = m.lru.get(&k)?;
        // Its line is the most recent again.
        m.lines.retain(|l| *l != line_key);
        m.lines.push(line_key);
        Some(v)
    });
    if let Some(v) = found {
        return v;
    }
    let (v, bytes) = solve();
    let Some(bytes) = bytes else {
        return v;
    };
    if let Ok(mut m) = store.lock() {
        let m = m.get_or_insert_with(|| Solves {
            lru: Lru::new(),
            line_of: HashMap::new(),
            lines: Vec::new(),
        });
        m.lines.retain(|l| *l != line_key);
        m.lines.push(line_key);
        if m.lines.len() > SOLVED_LINES {
            // A line no longer among the last: its solves go.
            let gone: Vec<Key> = m.lines.drain(..m.lines.len() - SOLVED_LINES).collect();
            let line_of = &m.line_of;
            m.lru
                .retain(|e| line_of.get(e).is_none_or(|l| !gone.contains(l)));
        }
        m.lru.put(k, v.clone(), bytes, usize::MAX, SOLVES_BYTES / 2);
        m.line_of.insert(k, line_key);
        let kept = &m.lru.map;
        m.line_of.retain(|e, _| kept.contains_key(e));
    }
    v
}

/// About how much memory a solve takes, bytes (none: not to be kept — a
/// failure that may depend on the moment, a time limit or a cancel: the
/// texts of [`ohl_core::budget::Stop`]).
pub(crate) fn bytes_of<'a>(
    solved: impl IntoIterator<Item = &'a Result<SectionShape, LineError>>,
) -> Option<usize> {
    let mut bytes = 0;
    for r in solved {
        bytes += match r {
            Ok(s) => {
                4096 + s
                    .spans
                    .iter()
                    .map(|x| 256 + 48 * x.points.len())
                    .sum::<usize>()
            }
            Err(e) => {
                let m = e.to_string();
                if m.contains("stopped after the time limit") || m.contains("cancelled after") {
                    return None;
                }
                64 + m.len()
            }
        };
    }
    Some(bytes)
}

/// [`super::solve_line_with`] taken from the memo of whole solves when the
/// same line (every field), library and weather case were solved before
/// with the same iteration limit; else solved and kept. The same results
/// as [`super::solve_line_with`], bit for bit. The key is a 128-bit
/// fingerprint of the inputs' every field (an edit is another key); a
/// solve stopped by a time limit or a cancel is not kept; the least
/// recently used solves go first beyond about 256 MB, and the solves of a
/// line no longer among the last four solved go with it.
///
/// Expected cost: the fingerprints of the line and the library (their
/// `Debug` text hashed: some milliseconds for a line of hundreds of
/// spans) and a copy of the solve; a solve when not kept.
pub fn solve_line_memo(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    budget: &Budget,
) -> Vec<Result<SectionShape, LineError>> {
    let solved = through(
        &SOLVES,
        line,
        &[library, case, &budget.iteration_limit()],
        || {
            let solved = super::solve_line_with(line, library, case, budget);
            let bytes = bytes_of(&solved);
            (Arc::new(solved), bytes)
        },
    );
    (*solved).clone()
}

/// [`solve_line_memo`] with the default exit clauses: [`super::solve_line`]
/// from the memo.
pub fn solve_line_memo_default(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> Vec<Result<SectionShape, LineError>> {
    solve_line_memo(line, library, case, &ohl_wirefe::default_fe_budget())
}

/// [`crate::incremental::SolvedLine::solve`] taken from its memo of whole
/// solves (as [`solve_line_memo`]; the same results bit for bit).
pub(crate) fn live_memo(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> crate::incremental::SolvedLine {
    let solved = through(&LIVE, line, &[library, case], || {
        let solved = crate::incremental::SolvedLine::solve(line, library, case);
        let bytes = bytes_of(solved.section_results());
        (Arc::new(solved), bytes)
    });
    (*solved).clone()
}

/// Drops every memo (e.g. to measure a solve from scratch).
pub fn forget_solves() {
    for m in [&PREPARED as &dyn Forget, &FINAL, &STRINGING, &GAP] {
        m.forget();
    }
    if let Ok(mut m) = SOLVES.lock() {
        *m = None;
    }
    if let Ok(mut m) = LIVE.lock() {
        *m = None;
    }
    super::still::forget();
    crate::jumper::forget_lengths();
}

trait Forget {
    fn forget(&self);
}

impl<V> Forget for Parts<V> {
    fn forget(&self) {
        if let Ok(mut m) = self.lock() {
            *m = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn library() -> ohl_cables::Library {
        ohl_cables::Library::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap()
    }

    /// A large part's key through the thread's buffer is its key fed
    /// piece by piece, bit for bit, also when the buffer is reused.
    #[test]
    fn a_large_part_keyed_at_once_as_piece_by_piece() {
        let line = crate::Line::load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        for part in [&line as &dyn Debug, &line.sections[0], &1.0_f64, &"", &line] {
            assert_eq!(key_of_large(part), key(&[part]));
        }
        assert_ne!(key_of_large(&line), key_of_large(&line.sections[0]));
    }

    /// A key sees every field, the numbers exactly.
    #[test]
    fn keys_see_every_change() {
        let line = crate::tests::example();
        let mut other = line.clone();
        other.structures[1].position[2] += 1e-9;
        assert_ne!(key(&[&line]), key(&[&other]));
        assert_eq!(key(&[&line]), key(&[&line.clone()]));
        let mut cases = line.clone();
        cases.condition_cases.creep = Some(WeatherCase::still(
            "c",
            ohl_core::units::Temperature::from_celsius(5.0),
        ));
        assert_ne!(key(&[&line]), key(&[&cases]));
    }

    /// The memo's solves are those of a solve, bit for bit, in every
    /// condition (the parts kept across cases), and a changed line is
    /// solved again.
    #[test]
    fn memo_solves_are_the_solves() {
        use crate::condition::Calculation;
        use ohl_core::units::{Stress, Temperature};
        let lib = library();
        let budget = ohl_wirefe::default_fe_budget();
        let mut windy = WeatherCase::still("w", Temperature::from_celsius(10.0));
        windy.wind_pressure = Stress::from_si(500.0);
        let cases = [
            WeatherCase::still("c", Temperature::from_celsius(-5.0)),
            WeatherCase::still("h", Temperature::from_celsius(60.0)),
            windy,
        ];
        for calc in [
            Calculation::INITIAL_FE,
            Calculation::CREEP_FE,
            Calculation::MAX_SAG_RS,
        ] {
            let mut line = crate::tests::example();
            line.condition_cases.creep = Some(cases[0].clone());
            line.condition_cases.loads = vec![cases[2].clone()];
            for s in &mut line.sections {
                s.calculation = calc;
            }
            for case in &cases {
                forget_solves();
                let fresh = super::super::solve_line_with(&line, &lib, case, &budget);
                assert!(fresh.iter().all(Result::is_ok), "{fresh:?}");
                // Twice: solved (its parts from the memo), then kept.
                for _ in 0..2 {
                    let memo = solve_line_memo(&line, &lib, case, &budget);
                    assert_eq!(format!("{memo:?}"), format!("{fresh:?}"));
                }
            }
            // An edit: solved again.
            let before = solve_line_memo(&line, &lib, &cases[1], &budget);
            for s in &mut line.sections {
                match &mut s.stringing {
                    crate::Stringing::Tension { temperature, .. }
                    | crate::Stringing::Sag { temperature, .. } => *temperature += 5.0,
                    _ => {}
                }
            }
            let after = solve_line_memo(&line, &lib, &cases[1], &budget);
            assert_ne!(format!("{before:?}"), format!("{after:?}"));
            assert_eq!(
                format!("{after:?}"),
                format!(
                    "{:?}",
                    super::super::solve_line_with(&line, &lib, &cases[1], &budget)
                )
            );
        }
    }
}
