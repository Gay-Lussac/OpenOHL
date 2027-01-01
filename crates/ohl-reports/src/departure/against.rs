// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The departure angles against the limits of the project's rule files
//! (`[[departure_limit]]`, [`ohl_clearance::departure_limits`]): optional
//! data, never assumed; what has no limit is said not checked.

use std::collections::{BTreeMap, BTreeSet};

use ohl_clearance::departure_limits::{Angle, DepartureLimit};
use ohl_document::{Column, Table, limit};
use ohl_line::Line;

use super::{Departure, circuit_phase, side_words};

/// The limits the angles are compared with.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limits {
    /// Each with the rule file it is in.
    pub given: Vec<(String, DepartureLimit)>,
    /// The rule files that do not read, each with why.
    pub not_read: Vec<String>,
}

impl Limits {
    /// Adds those of rule file `file`; one the same in another file (a
    /// preset taken into two windows) stands once, with both files.
    pub fn add(&mut self, file: &str, limits: &[DepartureLimit]) {
        for l in limits {
            match self.given.iter_mut().find(|(_, x)| x == l) {
                Some((f, _)) => f.push_str(&format!(", {file}")),
                None => self.given.push((file.to_owned(), l.clone())),
            }
        }
    }
}

/// The largest of one angle at one side of a wire point, against one limit.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitRow {
    /// The limit (its place in [`Limits::given`]).
    pub limit: usize,
    /// The section, and its point there (0 = its first).
    pub at: (String, usize),
    /// The structure.
    pub structure: String,
    /// `back`, `ahead`; empty: the angle turned.
    pub side: &'static str,
    /// Which angle.
    pub angle: Angle,
    /// Its largest value, degrees.
    pub value: f64,
    /// The limit, degrees.
    pub allowed: f64,
    /// The solve giving it.
    pub case: String,
}

impl LimitRow {
    /// Within its limit.
    pub fn pass(&self) -> bool {
        self.value <= self.allowed
    }

    /// The value over the limit (a limit of 0: 0 or not allowed).
    pub fn usage(&self) -> f64 {
        if self.allowed > 0.0 {
            self.value / self.allowed
        } else if self.value > 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    }
}

/// The angles against the limits.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Against {
    /// Every angle with a limit, the largest usage first.
    pub rows: Vec<LimitRow>,
    /// What was not checked, and why.
    pub not_checked: Vec<String>,
}

impl Against {
    /// How many are over their limit.
    pub fn over(&self) -> usize {
        self.rows.iter().filter(|r| !r.pass()).count()
    }
}

/// One angle against one limit: the limit, the wire point, the angle, the
/// side.
type Key<'a> = (usize, (&'a str, usize), Angle, &'static str);

/// The angles of `d` on `line` (the whole one) against `limits`.
///
/// Expected cost: linear in the angles times the limits.
pub fn against(line: &Line, d: &Departure, limits: &Limits) -> Against {
    let mut out = Against::default();
    if !limits.not_read.is_empty() {
        out.not_checked.push(format!(
            "NOT CHECKED — the limits of rule files that do not read: {}. Left out: the limits they \
             may give. Safe: correct the files and make the report again.",
            limits.not_read.join("; ")
        ));
    }
    if limits.given.is_empty() {
        out.not_checked.push(
            "NOT CHECKED — the angles against a limit: no rule file gives one \
             ([[departure_limit]]). A clamp, a suspension string's fitting or an armour rod allows \
             an angle its maker states. Safe: write it into a rule file with its source, or compare \
             it with the largest angles here."
                .to_owned(),
        );
        return out;
    }
    let ends: BTreeSet<(&str, u32)> = line
        .sections
        .iter()
        .flat_map(|s| [s.points.first(), s.points.last()].into_iter().flatten())
        .map(|p| (p.structure.as_str(), p.set))
        .collect();
    let points: BTreeSet<(&str, usize)> =
        d.angles.iter().map(|r| (r.at.0.as_str(), r.at.1)).collect();
    // The limits taking each wire point.
    let mut takes: BTreeMap<(&str, usize), Vec<usize>> = BTreeMap::new();
    let mut without: BTreeSet<&str> = BTreeSet::new();
    let mut unknown = 0_usize;
    for &(section, k) in &points {
        let Some((s, p)) = line
            .section_by_id(section)
            .and_then(|s| Some((s, s.points.get(k)?)))
        else {
            continue;
        };
        let strings: Vec<_> = line
            .structure(&p.structure)
            .and_then(|x| Some((x, x.wire_at_set(p.set)?)))
            .map(|(x, w)| x.strings_to(&w.label).collect())
            .unwrap_or_default();
        let dead_end =
            ends.contains(&(p.structure.as_str(), p.set)) || strings.iter().any(|x| x.strain);
        let types: Vec<&str> = strings
            .iter()
            .filter_map(|x| x.insulator.as_deref())
            .collect();
        let of: Vec<usize> = limits
            .given
            .iter()
            .enumerate()
            .filter(|(_, (_, l))| l.takes(dead_end, &types, &s.cable))
            .map(|(n, _)| n)
            .collect();
        if of.is_empty() {
            without.insert(&p.structure);
            unknown += 1;
        }
        takes.insert((section, k), of);
    }
    let mut largest: BTreeMap<Key<'_>, LimitRow> = BTreeMap::new();
    for r in &d.angles {
        let at = (r.at.0.as_str(), r.at.1);
        for &n in takes.get(&at).into_iter().flatten() {
            let l = &limits.given[n].1;
            if !l.applies(&r.weather) {
                continue;
            }
            let sides = r.sides.iter().enumerate().filter_map(|(on, a)| {
                let a = a.as_ref()?;
                let side = side_words(on);
                Some([
                    (Angle::Down, side, a.vertical.max(0.0)),
                    (Angle::Up, side, (-a.vertical).max(0.0)),
                    (Angle::Horizontal, side, a.horizontal.abs()),
                ])
            });
            let turned = r.turned.map(|t| (Angle::Turned, "", t));
            for (angle, side, value) in sides.flatten().chain(turned) {
                let Some(allowed) = l.of(angle) else { continue };
                let row = || LimitRow {
                    limit: n,
                    at: r.at.clone(),
                    structure: r.structure.clone(),
                    side,
                    angle,
                    value,
                    allowed,
                    case: super::solve_words(&Some((value, &r.case, r.wind))),
                };
                let e = largest.entry((n, at, angle, side)).or_insert_with(row);
                if value > e.value {
                    *e = row();
                }
            }
        }
    }
    out.rows = largest.into_values().collect();
    out.rows.sort_by(|a, b| b.usage().total_cmp(&a.usage()));
    for (n, (file, l)) in limits.given.iter().enumerate() {
        let name = format!("\"{}\" ({file})", l.name);
        let missing: Vec<&str> = Angle::ALL
            .into_iter()
            .filter(|a| l.of(*a).is_none())
            .map(Angle::words)
            .collect();
        if !missing.is_empty() {
            out.not_checked.push(format!(
                "NOT CHECKED — {name} gives no limit for these angles: {}. Safe: give them, or \
                 compare them yourself.",
                missing.join("; ")
            ));
        }
        let cases: Vec<&str> = l
            .cases
            .iter()
            .filter(|p| !d.cases.iter().any(|c| ohl_core::pattern::matches(p, c)))
            .map(String::as_str)
            .collect();
        if !cases.is_empty() {
            out.not_checked.push(format!(
                "NOT CHECKED — {name} in weather cases that are not in this report: {}. Safe: take \
                 them into the report, or correct their names.",
                cases.join(", ")
            ));
        }
        if !takes.values().any(|of| of.contains(&n)) {
            out.not_checked.push(format!(
                "NOT CHECKED — {name} takes no wire point of this report. Safe: check its strings, \
                 insulators and wires."
            ));
        }
    }
    if unknown > 0 {
        let mut names: Vec<&str> = without.into_iter().collect();
        let more = names.len().saturating_sub(20);
        names.truncate(20);
        let more = if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        };
        out.not_checked.push(format!(
            "NOT CHECKED — {unknown} wire point(s) no limit takes, at {}{more}. Safe: give a limit \
             that takes them.",
            names.join(", ")
        ));
    }
    out
}

/// The angles against their limits, those over red.
pub fn limits_table(line: &Line, limits: &Limits, a: &Against) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::text("Section"),
        Column::text("Side"),
        Column::text("Angle"),
        Column::num("Largest (°)"),
        Column::num("Limit (°)"),
        Column::num("Usage (%)"),
        Column::text("In"),
        Column::text("Limit of"),
        Column::text("Source"),
        Column::text("Rule file"),
    ]);
    for r in &a.rows {
        let [circuit, phase] = circuit_phase(line, &r.at.0);
        let (file, l) = &limits.given[r.limit];
        let u = r.usage();
        let [value, allowed] = limit::pair(r.value, r.allowed, 2);
        t.row_flagged(
            vec![
                r.structure.clone(),
                circuit,
                phase,
                r.at.0.clone(),
                r.side.to_owned(),
                r.angle.words().to_owned(),
                value,
                allowed,
                if u.is_finite() {
                    limit::percent(u, 1)
                } else {
                    "not allowed".into()
                },
                r.case.clone(),
                l.name.clone(),
                l.source.clone(),
                file.clone(),
            ],
            !r.pass(),
        );
    }
    t
}
