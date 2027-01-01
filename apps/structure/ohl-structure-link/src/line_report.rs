// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The load cases by a design code at every structure of a line, as a
//! table (CSV) and a printable report** (2026-12-23; built, in active
//! development, not approved yet): the same words in OHL-Design's Reports
//! window and from the command line. What is not checked comes first; a
//! table that is out of date gives no usage.

use ohl_clearance::not_checked::is_warning;
use ohl_document::{Column, Document, Flag, Judgement, Table, limit};

use crate::line_cases::{LineRow, LineSummary, Ran};
use crate::made_cases::{Offer, kind_name};
use crate::state::{NOT_SAFE_NOTE, Standing};

/// The name of the report.
pub const REPORT: &str = "Load cases by a design code";

/// A table of [`crate::line_cases`] to be written.
#[derive(Clone, Copy)]
pub struct LineReport<'a> {
    /// Its rows.
    pub rows: &'a [LineRow],
    /// The plugin.
    pub offer: &'a Offer,
    /// What changed since it was read (none: it holds).
    pub outdated: Option<&'a str>,
    /// What applies to all of it, first of the notes.
    pub notes: &'a [String],
}

/// Structures named one by one in a line of the report, at most.
const NAMED: usize = 12;

impl LineReport<'_> {
    /// The table in one line, with how many notes below are not on the safe
    /// side.
    pub fn verdict(&self) -> String {
        let words = match self.outdated {
            Some(what) => format!(
                "OUT OF DATE: {what} changed since the table was read, so no usage is given. {}",
                self.summary().words()
            ),
            None => self.summary().words(),
        };
        ohl_clearance::not_checked::head_line(&words, &self.open())
    }

    fn summary(&self) -> LineSummary {
        LineSummary::of(self.rows, self.outdated.is_some())
    }

    /// Whether every structure was checked and none is over.
    pub fn passes(&self) -> bool {
        self.outdated.is_none() && !self.rows.is_empty() && self.rows.iter().all(LineRow::passes)
    }

    /// How it is judged: it holds only where every structure was checked
    /// with nothing left open.
    pub fn judged(&self) -> Judgement {
        if self.rows.iter().any(|r| self.flagged(r)) {
            Judgement::Over
        } else if self.passes() {
            Judgement::Holds
        } else {
            Judgement::NotAllChecked
        }
    }

    fn kind(&self, id: &str) -> String {
        if id.is_empty() {
            String::new()
        } else {
            kind_name(&self.offer.offered, id).to_owned()
        }
    }

    /// The usage of `r` in % (empty: none).
    fn usage(&self, r: &LineRow) -> String {
        match r.result().and_then(|x| x.usage) {
            Some(u) if self.outdated.is_none() && u.is_finite() => limit::percent(u, 1),
            Some(_) if self.outdated.is_none() => "no limit (over)".into(),
            _ => String::new(),
        }
    }

    fn result<'r>(&self, r: &'r LineRow) -> &'r str {
        if self.outdated.is_some() && r.ran != Ran::No {
            "out of date"
        } else {
            r.result_words()
        }
    }

    /// Over its capacity, or its run failed: the headline is then red.
    fn flagged(&self, r: &LineRow) -> bool {
        self.outdated.is_none()
            && match &r.ran {
                Ran::No => false,
                Ran::Failed(_) => true,
                Ran::Done(x) => x.standing == Standing::Fails,
            }
    }

    /// How the row of `r` is flagged: red over its capacity, amber without
    /// a result that counts (not run, failed, out of date) or with one that
    /// leaves something open.
    fn flag(&self, r: &LineRow) -> Flag {
        let over = self.flagged(r) && !matches!(r.ran, Ran::Failed(_));
        Flag::of(over, self.outdated.is_some() || !r.passes())
    }

    /// Load case, clause and what governs of `r` (empty: no usage given).
    fn governing<'r>(&self, r: &'r LineRow) -> [&'r str; 3] {
        match r.result() {
            Some(x) if self.outdated.is_none() => [&x.case, &x.clause, &x.governs],
            _ => [""; 3],
        }
    }

    /// Everything of every structure, a row each (the CSV).
    pub fn table(&self) -> Table {
        let mut t = Table::new(vec![
            Column::text("Structure"),
            Column::text("Structure type"),
            Column::text("Kind"),
            Column::text("Kind proposed"),
            Column::text("Why"),
            Column::text("Confirmed"),
            Column::num("Load cases"),
            Column::text("State of the load cases"),
            Column::text("Result"),
            Column::num("Usage (%)"),
            Column::text("Governing load case"),
            Column::text("Clause"),
            Column::text("Governs"),
            Column::text("Not checked"),
        ])
        .saying();
        for r in self.rows {
            let [case, clause, governs] = self.governing(r).map(str::to_owned);
            t.row_flagged(
                vec![
                    r.structure.clone(),
                    r.structure_type.clone(),
                    self.kind(&r.entries.kind),
                    (r.proposal.as_ref()).map_or_else(|_| String::new(), |p| self.kind(&p.kind)),
                    r.why(),
                    if r.confirmed { "yes" } else { "no" }.into(),
                    (r.made.as_ref()).map_or_else(|_| String::new(), |m| m.cases.len().to_string()),
                    r.cases_state(),
                    self.result(r).to_owned(),
                    self.usage(r),
                    case,
                    clause,
                    governs,
                    r.open().join(" | "),
                ],
                self.flag(r),
            );
        }
        t
    }

    /// What is not on the safe side or not checked, each once with its
    /// structures, those not on the safe side first.
    pub fn open(&self) -> Vec<String> {
        let mut all: Vec<(String, Vec<&str>)> = Vec::new();
        for r in self.rows {
            for o in r.open() {
                match all.iter_mut().find(|(text, _)| *text == o) {
                    Some((_, of)) => of.push(&r.structure),
                    None => all.push((o, vec![&r.structure])),
                }
            }
        }
        all.sort_by_key(|(text, _)| !text.contains(NOT_SAFE_NOTE));
        (all.into_iter())
            .map(|(text, of)| {
                let more = of.len().saturating_sub(NAMED);
                format!(
                    "{text} ({}{})",
                    of[..of.len() - more].join(", "),
                    match more {
                        0 => String::new(),
                        n => format!(" and {n} more"),
                    }
                )
            })
            .chain(self.notes.iter().filter(|n| is_warning(n)).cloned())
            .collect()
    }

    /// How its values are defined.
    pub fn definitions(&self) -> Vec<String> {
        let mut out: Vec<String> = (self.notes.iter())
            .filter(|n| !is_warning(n))
            .cloned()
            .collect();
        out.push(format!(
            "The load cases are those {} ({}) makes for each structure from the wires there. Its \
             kind decides which ones; the user confirms it, never the program.",
            self.offer.by.words(),
            self.offer.by.code
        ));
        out.push(
            "The usage is the largest over the checks and load cases of the structure, those the \
             structure has of its own among them, solved as Results \u{203a} Run of \
             OHL-Structure does. A structure without a design has no usage: its load cases only."
                .into(),
        );
        out
    }

    /// The printable report on line `title`.
    pub fn document(&self, title: &str, date: &str) -> Document {
        let mut d = Document::new(REPORT, title, date);
        d.verdict(self.judged(), self.verdict());
        let open = self.open();
        if !open.is_empty() {
            d.list(open);
        }
        if self.outdated.is_none()
            && let Some(l) = self.summary().largest_words()
        {
            d.para(l);
        }
        d.h2("Results");
        let mut t = Table::new(vec![
            Column::text("Structure"),
            Column::text("Structure type"),
            Column::text("Kind"),
            Column::num("Load cases"),
            Column::text("Result"),
            Column::num("Usage (%)"),
            Column::text("Governing load case"),
            Column::text("Clause"),
            Column::text("Governs"),
        ])
        .saying();
        for r in self.rows {
            let [case, clause, governs] = self.governing(r).map(str::to_owned);
            t.row_flagged(
                vec![
                    r.structure.clone(),
                    r.structure_type.clone(),
                    self.kind(&r.entries.kind),
                    (r.made.as_ref()).map_or_else(|_| "none".into(), |m| m.cases.len().to_string()),
                    self.result(r).to_owned(),
                    self.usage(r),
                    case,
                    clause,
                    governs,
                ],
                self.flag(r),
            );
        }
        d.table(t);
        d.h2("Kinds of the structures");
        let mut t = Table::new(vec![
            Column::text("Structure"),
            Column::text("Kind"),
            Column::text("Kind proposed"),
            Column::text("Confirmed"),
            Column::text("Why"),
        ]);
        for r in self.rows {
            t.row(vec![
                r.structure.clone(),
                self.kind(&r.entries.kind),
                (r.proposal.as_ref()).map_or_else(|_| String::new(), |p| self.kind(&p.kind)),
                if r.confirmed { "yes" } else { "no" }.into(),
                r.why(),
            ]);
        }
        d.table(t);
        d.h2("How it was made");
        d.list(self.definitions());
        d
    }
}
