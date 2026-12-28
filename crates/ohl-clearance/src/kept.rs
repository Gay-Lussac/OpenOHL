// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a check window's rule file holds besides what the window edits: a
//! window reads its own rules of a file and writes the file whole, so
//! everything else in it is kept here and written back as it was read
//! (2026-12-25: the tables of other checks, the aviation height limit and
//! what a `[check]` holds for another window were lost at the first change).
//!
//! What is written starts from what was read, so a table added to
//! [`RuleSet`] later is kept without a word here; [`Kept::take`] and
//! [`Kept::with`] name every field, so the compiler asks where it belongs.

use crate::rules::{CheckScope, PresetCheck, Rule, RuleSet};

/// What a rule file holds besides a window's own part.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kept(RuleSet);

impl Kept {
    /// Of the window's own file `set`: all of it.
    pub fn of_file(set: RuleSet) -> Self {
        Self(set)
    }

    /// Of the own file `set` of a clearance window, whose `[[rule]]` tables
    /// but `left` became its rows ([`crate::zone::Imported::left`]).
    pub fn of_clearances(set: RuleSet, left: Vec<Rule>) -> Self {
        Self(RuleSet { rules: left, ..set })
    }

    /// Of a rule file or preset loaded **into** the window: the tables that
    /// belong to no check (the aviation height limit, the limits of the
    /// departure angles), one it does not give staying. The rules of other
    /// checks stay in the file they came from.
    pub fn take(&mut self, set: &RuleSet) {
        let RuleSet {
            aviation,
            departure_limits,
            // The window's own, or another check's.
            name: _,
            rules: _,
            wind: _,
            check: _,
            vegetation: _,
            checks: _,
            tension_rules: _,
            string_rules: _,
            internal_rules: _,
            lightning_rules: _,
            ice_shedding_rules: _,
        } = set;
        if aviation.is_some() {
            self.0.aviation = aviation.clone();
        }
        crate::departure_limits::merge(&mut self.0.departure_limits, departure_limits);
    }

    /// The file written: `own` the window's part of it (its name, its
    /// `[check]`, the rules of `part`, a clearance window's wind), the rest
    /// as kept.
    pub fn with(&self, part: PresetCheck, own: RuleSet) -> RuleSet {
        let RuleSet {
            name,
            mut rules,
            wind,
            check,
            checks,
            tension_rules,
            string_rules,
            internal_rules,
            lightning_rules,
            ice_shedding_rules,
            // No window edits these.
            vegetation: _,
            aviation: _,
            departure_limits: _,
        } = own;
        let mut out = self.0.clone();
        out.name = name;
        out.check = check;
        out.checks = self.checks(checks);
        match part {
            PresetCheck::Vertical | PresetCheck::Radial => {
                rules.append(&mut out.rules);
                out.rules = rules;
                out.wind = wind;
            }
            PresetCheck::Tension => out.tension_rules = tension_rules,
            PresetCheck::Strings => out.string_rules = string_rules,
            PresetCheck::Internal => out.internal_rules = internal_rules,
            PresetCheck::Lightning => out.lightning_rules = lightning_rules,
            PresetCheck::IceShedding => out.ice_shedding_rules = ice_shedding_rules,
            // (Its window writes no rule file.)
            PresetCheck::Vegetation => {}
        }
        out
    }

    /// The checks the file is for: those the window writes (`own`; none: a
    /// clearance window declares none), and those the file was for.
    fn checks(&self, own: Vec<PresetCheck>) -> Vec<PresetCheck> {
        if own.is_empty() {
            return self.0.checks.clone();
        }
        let mut out = own;
        for c in PresetCheck::ALL {
            if self.0.is_for(c) && !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    /// Its `[check]`, for the window to write its own part into.
    pub fn check(&self) -> CheckScope {
        self.0.check.clone().unwrap_or_default()
    }

    /// What the window of `part` does not take of its `[check]`, for `line`
    /// (none: not known here), each a note.
    pub fn not_taken(&self, part: PresetCheck, line: Option<&ohl_line::Line>) -> Vec<String> {
        let taken = crate::check_scope::taken_by_window(part);
        (self.0.check.as_ref()).map_or_else(Vec::new, |c| c.not_taken(line, taken))
    }

    /// What it keeps that the window of `part` does not show, in words,
    /// each a line (none: nothing).
    pub fn words(&self, part: PresetCheck) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(a) = &self.0.aviation {
            let limit = a.height_limit.map_or("no limit given".to_owned(), |h| {
                format!("{h} m above the ground")
            });
            let source = if a.source.is_empty() {
                String::new()
            } else {
                format!(" ({})", a.source)
            };
            out.push(format!(
                "Aviation height limit read with the rules: {limit}{source} — not checked here; \
                 kept and written back with the rules, for the structure heights (Plans & sheets \
                 › Reports… › Structure heights)."
            ));
        }
        if !self.0.departure_limits.is_empty() {
            let names: Vec<&str> = self
                .0
                .departure_limits
                .iter()
                .map(|l| l.name.as_str())
                .collect();
            out.push(format!(
                "Limits of the departure angles read with the rules: {} — not checked here; kept \
                 and written back with the rules, for the departure angles (Plans & sheets › \
                 Reports… › Departure angles and blowout).",
                names.join(", ")
            ));
        }
        let clearances = matches!(part, PresetCheck::Vertical | PresetCheck::Radial);
        let others: Vec<String> = [
            // (A clearance window's kept rules are those it does not show.)
            (self.0.rules.len(), "clearance rule", None),
            (
                self.0.tension_rules.len(),
                "tension rule",
                Some(PresetCheck::Tension),
            ),
            (
                self.0.string_rules.len(),
                "string rule",
                Some(PresetCheck::Strings),
            ),
            (
                self.0.internal_rules.len(),
                "internal clearance rule",
                Some(PresetCheck::Internal),
            ),
            (
                self.0.lightning_rules.len(),
                "lightning rule",
                Some(PresetCheck::Lightning),
            ),
            (
                self.0.ice_shedding_rules.len(),
                "ice shedding rule",
                Some(PresetCheck::IceShedding),
            ),
        ]
        .into_iter()
        .filter(|(n, _, of)| *n > 0 && *of != Some(part))
        .map(|(n, what, _)| format!("{n} {what}{}", if n == 1 { "" } else { "s" }))
        .chain(
            self.0
                .vegetation
                .is_some()
                .then(|| "vegetation settings".to_owned()),
        )
        .chain((!clearances && self.0.wind.is_some()).then(|| "wind steps".to_owned()))
        .collect();
        if !others.is_empty() {
            out.push(format!(
                "Also in this rule file: {} — not used here; kept and written back.",
                others.join(", ")
            ));
        }
        out.extend(self.not_taken(part, None));
        out
    }
}
