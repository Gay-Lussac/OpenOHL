// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The rows of the rigid solves and of the solves at the line's calculation
//! level merged (plan of 2026-11-15, phase 5; decided: never less safe than
//! rigid): one function ([`merge`]) for the wire tensions
//! ([`crate::tension::envelope`]) and the string checks
//! ([`crate::strings::envelope`]).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::Hash;

/// A result row that both solves can give.
pub(crate) trait LevelRow: Sized {
    /// What makes two rows the same one: rule, weather case, calculation
    /// and what is checked.
    type Key: Eq + Hash;

    /// Its key.
    fn key(&self) -> Self::Key;

    /// The value compared, N or degrees.
    fn value(&self) -> f64;

    /// Whether its value counts for the largest change against rigid.
    fn compared(&self) -> bool {
        true
    }

    /// What and where it is, in words, for the largest change.
    fn place(&self) -> String;

    /// Whether it governs over `rigid`, the same row of the rigid solve.
    fn governs(&self, rigid: &Self) -> bool;

    /// Keeps the values of both solves: rigid, at the level.
    fn keep(&mut self, both: [f64; 2]);

    /// The order of the results: the worst first.
    fn order(&self, other: &Self) -> Ordering;
}

/// What [`merge`] gives.
pub(crate) struct Merged<R> {
    /// Each row once, the worst first; rows of equal usage as they came:
    /// the rigid solve's, then those of the level alone.
    pub rows: Vec<R>,
    /// The notes of both, each once.
    pub notes: Vec<String>,
    /// The largest change against rigid (a part of the rigid value, signed)
    /// and where it is.
    pub change: Option<(f64, String)>,
}

/// The rows and notes of the rigid solves and of those at the level: each
/// row once, the governing one of the two with both values kept; a row of
/// one solve only (a weather case without a solve at the level, a section
/// that did not solve) as it is.
pub(crate) fn merge<R: LevelRow>(
    rigid: (Vec<R>, Vec<String>),
    level: (Vec<R>, Vec<String>),
) -> Merged<R> {
    // Each with its place, so that those left over go in the order they
    // came in: rows of equal usage else change places from run to run.
    let mut at_level: HashMap<R::Key, (usize, R)> = (level.0.into_iter())
        .enumerate()
        .map(|(k, r)| (r.key(), (k, r)))
        .collect();
    let mut change: Option<(f64, String)> = None;
    let mut rows = Vec::with_capacity(rigid.0.len());
    for mut r in rigid.0 {
        if let Some((_, f)) = at_level.remove(&r.key()) {
            let both = [r.value(), f.value()];
            if r.compared() && both[0].abs() > 0.0 {
                let c = (both[1] - both[0]) / both[0].abs();
                if change.as_ref().is_none_or(|(x, _)| c.abs() > x.abs()) {
                    change = Some((c, r.place()));
                }
            }
            if f.governs(&r) {
                r = f;
            }
            r.keep(both);
        }
        rows.push(r);
    }
    let mut left: Vec<(usize, R)> = at_level.into_values().collect();
    left.sort_by_key(|l| l.0);
    rows.extend(left.into_iter().map(|l| l.1));
    // (A stable sort: equal rows stay as they are.)
    rows.sort_by(R::order);
    let mut notes = rigid.1;
    // (A rule none of whose cases has a solve at the level: said by the
    // tally's failures, not as "none solved".)
    for n in level.1 {
        if !notes.contains(&n) && !crate::not_checked::is_no_case(&n) {
            notes.push(n);
        }
    }
    Merged {
        rows,
        notes,
        change,
    }
}

#[cfg(test)]
mod tests {
    use crate::strings::{Measure, Source, StringReport, StringRow};
    use crate::tension::{TensionReport, TensionRow};

    /// How often each merge is run: a map's order is drawn anew each time.
    const RUNS: usize = 50;

    /// Rows of equal usage, half of them of the level alone: the same order
    /// in every run, the order they came in, in the table and its CSV.
    #[test]
    fn rows_of_equal_usage_keep_their_order_in_every_run() {
        let tension = |case: &str, span: usize| TensionRow {
            rule: 0,
            case: case.into(),
            calculation: None,
            section: "S1".into(),
            span,
            wire_type: "invented".into(),
            tension: 1000.0,
            rts: 4000.0,
            allowed: 2000.0,
            usage: 0.5,
            at: [span as f64, 0.0, 0.0],
            levels: None,
            under: None,
        };
        let report = |case: &str| TensionReport {
            rows: (0..40).map(|k| tension(case, k)).collect(),
            notes: vec![format!("note of {case}")],
        };
        let run = || {
            let mut level = report("solved twice");
            level.rows.extend(report("at the level alone").rows);
            crate::tension::envelope(report("solved twice"), level, 3)
        };
        let first = run();
        let places: Vec<(&str, usize)> = (first.0.rows.iter())
            .map(|r| (r.case.as_str(), r.span))
            .collect();
        let want: Vec<(&str, usize)> = ["solved twice", "at the level alone"]
            .into_iter()
            .flat_map(|c| (0..40).map(move |k| (c, k)))
            .collect();
        assert_eq!(places, want);
        for _ in 0..RUNS {
            assert_eq!(run(), first);
        }

        let string = |case: &str, k: usize| StringRow {
            rule: 0,
            case: case.into(),
            calculation: None,
            section: "S1".into(),
            point: k,
            structure: format!("T{k}"),
            string: "a".into(),
            strain: false,
            measure: Measure::Swing,
            source: Source::Rule,
            value: 20.0,
            limit: 40.0,
            // (Two of the forty beyond their limit: first.)
            usage: if k % 20 == 7 { 1.5 } else { 0.5 },
            pass: k % 20 != 7,
            at: [k as f64, 0.0, 0.0],
            levels: None,
            level: 2,
            rating: None,
            lifted: false,
            under: None,
        };
        let report = |case: &str| StringReport {
            rows: (0..40).map(|k| string(case, k)).collect(),
            ..StringReport::default()
        };
        let run = || {
            let mut level = report("solved twice");
            level.rows.extend(report("at the level alone").rows);
            crate::strings::envelope(report("solved twice"), level, 3)
        };
        let first = run();
        let mut want: Vec<(&str, usize)> = want;
        want.sort_by_key(|(_, k)| k % 20 != 7);
        let places: Vec<(&str, usize)> = (first.0.rows.iter())
            .map(|r| (r.case.as_str(), r.point))
            .collect();
        assert_eq!(places, want);
        let csv = |r: &StringReport| r.csv(&[crate::strings::StringRule::blank("invented")]);
        for _ in 0..RUNS {
            let again = run();
            assert_eq!(again, first);
            assert_eq!(csv(&again.0), csv(&first.0));
        }
    }
}
