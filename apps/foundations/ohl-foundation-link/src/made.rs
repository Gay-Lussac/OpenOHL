// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The load cases a design code's plugin made for a placed structure
//! ([`MadeCases`]) as they reach its foundations: the loads **without the
//! one factor the code put on every load of a case**, and that factor beside
//! them as a number (`CaseLoads::own_factor`), with the case's clause.
//!
//! This is a form to hand them over in, no reading of any code: whether the
//! factor belongs on a foundation is for the norm to say. A plugin that
//! wants it puts it on with its own factor. Without a norm the note says
//! that it is off.
//!
//! **A structure that bends gives its foundation more than in proportion to
//! its loads.** A factor put on its reactions misses that. So every case is
//! solved under as many times its loads as a norm asks for too ([`asked`],
//! [`under`]; without a norm as [`Made::loads_at`] says), and what the feet get is divided by the same number: a solve of the
//! case beside the first. A factor of that size put on it gives what the
//! structure really gives under the larger loads. The checks take every
//! solve of a case, so the larger counts.

use std::path::Path;

use ohl_foundation_model::loads::{CaseLoads, FailedCase, FootLoad, SupportLoads};
use ohl_plugins::foundation_check::{BasisGiven, CaseUse};
use ohl_structure_link::SectionAreas;
use ohl_structure_link::made_cases::{self, MadeBy, MadeCases, Stand};
use ohl_structure_link::placed_run::not_current_words;
use ohl_structure_loads::{LoadCaseRecipe, LoadTable, PlacedValues, resolve_line_pressures};
use ohl_structures::StructureType;

use crate::{Ask, Structure, solved};

/// The cases and the values of the line they were made from.
#[derive(Clone, Copy)]
pub struct Made<'a> {
    /// The file `<structure file>.<placed>.made-cases.toml`.
    pub cases: &'a MadeCases,
    /// The line-values file of the same place.
    pub line: &'a PlacedValues,
    /// Also solved under so many times the loads (above 0).
    pub loads_at: &'a [f64],
}

/// Recipes and the loads they give.
type Table = (Vec<LoadCaseRecipe>, LoadTable);

impl<'a> Made<'a> {
    /// The extension the structure stands on: the one asked for, else the
    /// line's.
    pub fn extension(&self, asked: Option<&'a str>) -> Option<&'a str> {
        asked.or(self.line.extension.as_deref())
    }

    /// The plugin that made them as it is here: beside the structure, then
    /// among the user's. Err: why there is none.
    fn plugin_here(&self, ask: &Ask) -> Result<MadeBy, String> {
        let beside: Vec<&Path> = ask.dir.into_iter().collect();
        MadeBy::found_beside(&self.cases.made_by.plugin, &beside)
    }

    /// The load cases without the factor and their loads, all of them
    /// `times` as large.
    ///
    /// Err: the two files are of two places, or the cases were made from
    /// another state of the line, the structure or the plugin's parameters,
    /// or by another build of the plugin than the one here.
    pub(crate) fn table(&self, t: &StructureType, ask: &Ask, times: f64) -> Result<Table, String> {
        let (m, v) = (self.cases, self.line);
        if !(times.is_finite() && times > 0.0) {
            return Err(format!("solved under {times} times the loads: above 0"));
        }
        if m.structure != v.structure {
            return Err(format!(
                "the load cases were made for {}, the line's values are those at {}",
                m.structure, v.structure
            ));
        }
        let now = made_cases::sent(
            t,
            ask.dir.unwrap_or(Path::new(".")),
            ask.sections,
            v,
            self.extension(ask.extension),
        )
        .and_then(|s| made_cases::with_parameters(s, ask.dir, &m.made_by.plugin))?;
        let stand = m.stand(&now, self.plugin_here(ask).as_ref());
        // (That nobody can tell is said with the loads: [`Self::of_all`].)
        if let (Stand::OtherState | Stand::Before | Stand::OtherBuild(_), Some(why)) =
            (&stand, stand.why())
        {
            return Err(format!(
                "the load cases of {}: {why}; make them again in the structure application",
                m.structure
            ));
        }
        let recipes: Vec<_> = (m.cases.iter().cloned())
            .map(|mut c| {
                c.factor /= times;
                c.without_factor()
            })
            .collect();
        let areas = SectionAreas::new(t, ask.text, ask.dir, ask.sections);
        let mut table = ohl_structure_loads::evaluate_with_areas(&recipes, t, &v.values, &areas);
        // (Loads written into the structure's file are a case of their own,
        // none of the code's.)
        (table.rows).retain(|r| recipes.iter().any(|c| c.name == r.case));
        Ok((resolve_line_pressures(&recipes, &v.values), table))
    }

    /// What case `name` stands for ("<code>, <clause>") and the factor
    /// taken off its loads. A case of a group the plugin adds beyond its code
    /// is only like that clause, and says so ("<code>, <clause>, beyond the
    /// code: <groups>"): a norm must not take it for one the code asks for.
    pub(crate) fn clause(&self, name: &str) -> (String, Option<f64>) {
        self.cases.case(name).map_or_else(Default::default, |c| {
            let mut clause = format!("{}, {}", self.cases.made_by.code, c.clause);
            if !c.groups.is_empty() {
                clause += &format!(", beyond the code: {}", c.groups.join(", "));
            }
            (clause, Some(c.factor))
        })
    }

    /// What its maker says is left out of case `name`.
    pub(crate) fn notes(&self, name: &str) -> Vec<String> {
        (self.cases.case(name)).map_or_else(Vec::new, |c| c.notes.clone())
    }

    /// What holds for all of them.
    pub(crate) fn of_all(&self, ask: &Ask) -> Vec<String> {
        let m = self.cases;
        let mut factors: Vec<f64> = m.cases.iter().map(|c| c.factor).collect();
        factors.sort_by(f64::total_cmp);
        factors.dedup();
        let factors: Vec<String> = factors.iter().map(f64::to_string).collect();
        let mut out = vec![format!(
            "the load cases of {}, made by {} ({}) with the factor {} on every load, taken off \
             here: these are loads without a margin; whether that factor belongs on a foundation \
             is for the norm to say",
            m.structure,
            m.made_by.words(),
            m.made_by.code,
            factors.join(" or ")
        )];
        // (As the structure's own results say it.)
        out.extend(m.kind_words());
        if let Err(why) = self.plugin_here(ask) {
            let why = Stand::NotKnown(why).why();
            out.extend(why.map(|w| not_current_words(&w)));
        }
        out.extend(m.notes.iter().cloned());
        // (The code's cases take the line's loads as they are.)
        out.extend(ohl_structure_link::own_pull_missing(
            &self.line.library_cases,
        ));
        out
    }
}

fn label(times: f64) -> String {
    format!("under {times} times its loads, divided by {times}")
}

/// How many times its loads a case was solved under and divided by, by the
/// words of its solve (none: once).
fn raised(solve: &str) -> Option<f64> {
    let times = solve.rsplit("divided by ").next()?.parse().ok()?;
    solve.ends_with(&label(times)).then_some(times)
}

/// How far `n` may miss a factor and still be it.
const SAME: f64 = 1e-6;

/// Under how many times its loads the structure has to be solved for the
/// factors of `c`: the larger of the two (more weight bends it more).
pub(crate) fn times(c: &CaseUse) -> f64 {
    let f = c.factor.max(c.weight_factor);
    // (1.2 × 1.4 = 1.68, not 1.6799999999999999.)
    (f * 1e6).round() / 1e6
}

/// The factors above 1 that `basis` puts on cases not solved under them yet,
/// each with those cases.
pub(crate) fn asked(basis: &BasisGiven, loads: &SupportLoads) -> Vec<(f64, Vec<String>)> {
    let mut out: Vec<(f64, Vec<String>)> = Vec::new();
    for c in basis.situations.iter().flat_map(|s| &s.cases) {
        let (n, case) = (times(c), &loads.cases[c.load_case as usize].case);
        let there = (loads.cases.iter())
            .any(|l| l.case == *case && raised(&l.solve).is_some_and(|r| (r - n).abs() < SAME));
        if n <= 1.0 + SAME || there {
            continue;
        }
        match out.iter_mut().find(|(m, _)| *m == n) {
            Some((_, cases)) if cases.contains(case) => {}
            Some((_, cases)) => cases.push(case.clone()),
            None => out.push((n, vec![case.clone()])),
        }
    }
    out
}

/// `cases` of `structure` solved under `times` their loads, put behind those
/// of `loads`. How much more than in proportion that gives, in words.
pub(crate) fn under(
    structure: &Structure,
    loads: &mut SupportLoads,
    times: f64,
    cases: &[String],
) -> Result<String, String> {
    let more = solved(&structure.ask, &structure.budget, times, Some(cases))?;
    Ok(beside(loads, more, times))
}

/// Whether the case was solved under at least `factor` times its loads.
pub(crate) fn solved_at(loads: &SupportLoads, case: &str, factor: f64) -> bool {
    (loads.cases.iter())
        .any(|c| c.case == case && raised(&c.solve).is_some_and(|n| n >= factor - SAME))
}

/// Whether a solve of `case` holds for the loads times `factor`: those under
/// its loads once always, of those under more the first that reaches the
/// factor (else the one that comes nearest). One further up would give a
/// structure that bends more than it gets.
pub(crate) fn belongs(loads: &SupportLoads, case: &str, solve: &str, factor: f64) -> bool {
    let Some(n) = raised(solve) else {
        return true;
    };
    if factor <= 1.0 {
        return false;
    }
    let reaches = |n: f64| n >= factor - SAME;
    let all = (loads.cases.iter())
        .filter(|c| c.case == case)
        .filter_map(|c| raised(&c.solve));
    let first = all.clone().filter(|n| reaches(*n)).reduce(f64::min);
    Some(n) == first.or_else(|| all.reduce(f64::max))
}

/// `more`, solved under `times` the loads of `out`, beside its cases:
/// divided by `times`. How much more than in proportion they are, in words.
pub(crate) fn beside(out: &mut SupportLoads, more: SupportLoads, times: f64) -> String {
    let label = label(times);
    let size = |v: &[f64; 3]| v.iter().map(|v| v * v).sum::<f64>().sqrt();
    // How much more, of the force and of the moment (one of less than a
    // millimetre times the force is none).
    let more_than = |one: &FootLoad, now: &FootLoad| {
        let force = size(&one.force).max(1.0);
        let moment = size(&one.moment).max(1e-3 * force);
        f64::max(size(&now.force) / force, size(&now.moment) / moment) - 1.0
    };
    let mut most: f64 = 0.0;
    for mut c in more.cases {
        for f in c.feet.iter_mut().chain(&mut c.of_weight) {
            for v in f.force.iter_mut().chain(&mut f.moment) {
                *v /= times;
            }
        }
        let same = |o: &&CaseLoads| o.case == c.case && o.solve == c.solve;
        if let Some(one) = out.cases.iter().find(same) {
            for (a, b) in one.feet.iter().zip(&c.feet) {
                most = most.max(more_than(a, b));
            }
        }
        c.solve = if c.solve.is_empty() {
            label.clone()
        } else {
            format!("{}; {label}", c.solve)
        };
        out.cases.push(c);
    }
    (out.failed).extend(more.failed.into_iter().map(|f| FailedCase {
        case: format!("{} (under {times} times its loads)", f.case),
        why: f.why,
    }));
    format!(
        "the load cases are solved under {times} times their loads too: a foot gets at most {:.1} % \
         more of force or moment than in proportion",
        100.0 * most
    )
}
