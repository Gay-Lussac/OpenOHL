// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the header says of the design (2026-12-21): not that the file is
//! complete, but what is known of the structure — no load case, not
//! calculated, out of date, members over 100 %, not on the safe side, or
//! the largest usage of a run where everything run passes. Worked out from
//! the file, the load table and the last run; nothing is stored.
//!
//! **One place reads a run**: [`verdict`]. The colours and words of the
//! header (and of the design's steps) come from it alone.

use std::collections::BTreeSet;

use ohl_structure_link::{NOT_SAFE, StructureRun, UsageClass, classify, not_safe, usage_order};

use crate::app::StructureApp;
use crate::layout::Panel;

/// A part over 100 %, where it is worst.
#[derive(Debug, Clone, PartialEq)]
pub struct Over {
    /// What it is ("member L1", "joint J4", "the pole").
    pub what: String,
    /// The member, if it is one.
    pub member: Option<String>,
    /// Its usage.
    pub usage: f64,
    /// The case.
    pub case: String,
    /// What governs, as the check says it.
    pub governs: String,
}

/// A usage in per cent as the results' tables round it, but one over the
/// limit never reads 100 %, and one far beyond it is no number to compare.
pub fn percent(usage: f64) -> String {
    let p = usage * 100.0;
    if p > 1000.0 {
        return "over 1000 %".into();
    }
    let p = if p > 100.0 && p < 100.5 { 101.0 } else { p };
    format!("{p:.0} %")
}

impl Over {
    /// "member L1 at 190 % (case Wind)".
    pub fn words(&self) -> String {
        let u = match self.usage.is_finite() {
            true => percent(self.usage),
            false => "\u{221e}".into(),
        };
        format!("{} at {u} (case {})", self.what, self.case)
    }
}

/// What a run comes to, over all its cases.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verdict {
    /// Cases of the run.
    pub cases: usize,
    /// Cases that did not solve (members or pole), with why.
    pub unsolved: Vec<(String, String)>,
    /// Members over 100 % in a case.
    pub members_over: BTreeSet<String>,
    /// Joints with a plate, weld or bolt check over 100 %, or that do not
    /// fit.
    pub joints_over: BTreeSet<String>,
    /// The pole over 100 % in a case.
    pub pole_over: bool,
    /// Members, joints and poles within their capacity whose check is not
    /// on the safe side.
    pub not_safe: BTreeSet<String>,
    /// Members without a usage (no capacity known), and joint parts no
    /// check ran for.
    pub unchecked: BTreeSet<String>,
    /// What the run itself says is not on the safe side (its notes).
    pub not_safe_notes: BTreeSet<String>,
    /// The largest usage, what it is of and its case.
    pub largest: Option<(f64, String, String)>,
    /// The parts over 100 %, the worst first.
    pub over: Vec<Over>,
}

impl Verdict {
    fn take(&mut self, usage: Option<f64>, governs: &str, what: &str, case: &str) -> UsageClass {
        let Some(u) = usage else {
            self.unchecked.insert(what.to_owned());
            return UsageClass::NotSafe;
        };
        if self
            .largest
            .as_ref()
            .is_none_or(|l| usage_order(u, l.0).is_gt())
        {
            self.largest = Some((u, what.to_owned(), case.to_owned()));
        }
        let class = classify(u, governs);
        if class == UsageClass::Over {
            let new = Over {
                what: what.to_owned(),
                member: what.strip_prefix("member ").map(str::to_owned),
                usage: u,
                case: case.to_owned(),
                governs: governs.to_owned(),
            };
            match self.over.iter_mut().find(|o| o.what == what) {
                Some(o) if usage_order(u, o.usage).is_gt() => *o = new,
                Some(_) => {}
                None => self.over.push(new),
            }
        }
        if class == UsageClass::NotSafe {
            self.not_safe.insert(what.to_owned());
        }
        class
    }

    fn notes(&mut self, notes: &[String]) {
        for n in notes {
            // (Not checked, whatever words stand before it, too; 2026-12-26.)
            if ohl_structure_link::state::is_warning(n) || n.contains(NOT_SAFE) {
                self.not_safe_notes.insert(n.clone());
            }
        }
    }

    /// Something failed: over 100 %, not solved, or not fitting.
    pub fn fails(&self) -> bool {
        !self.unsolved.is_empty()
            || !self.members_over.is_empty()
            || !self.joints_over.is_empty()
            || self.pole_over
    }

    /// Nothing failed, but the usages may be too low somewhere.
    pub fn in_doubt(&self) -> bool {
        !self.not_safe.is_empty() || !self.unchecked.is_empty() || !self.not_safe_notes.is_empty()
    }

    /// What failed, in a few words ("3 members over 100 %").
    pub fn failing_words(&self) -> String {
        let mut parts = Vec::new();
        let some = |n: usize, one: &str, many: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        if !self.unsolved.is_empty() {
            parts.push(format!(
                "{} not solved",
                some(self.unsolved.len(), "case", "cases")
            ));
        }
        if !self.members_over.is_empty() {
            parts.push(format!(
                "{} over 100 %",
                some(self.members_over.len(), "member", "members")
            ));
        }
        if self.pole_over {
            parts.push("the pole over 100 %".into());
        }
        if !self.joints_over.is_empty() {
            parts.push(format!(
                "{} not passing",
                some(self.joints_over.len(), "joint", "joints")
            ));
        }
        parts.join(", ")
    }

    /// The largest usage in words ("87 %"; none: "no usage").
    pub fn largest_words(&self) -> String {
        match &self.largest {
            Some((u, ..)) if u.is_finite() => percent(*u),
            Some(_) => "\u{221e}".into(),
            None => "no usage".into(),
        }
    }
}

/// What `run` comes to. The one place where the header and the design's
/// steps read a run.
pub fn verdict(run: &StructureRun) -> Verdict {
    let mut v = Verdict {
        cases: run.cases.len(),
        ..Default::default()
    };
    v.notes(&run.notes);
    for c in &run.cases {
        match &c.fe {
            Some(Ok(r)) => {
                v.notes(&r.notes);
                for m in &r.members {
                    let what = format!("member {}", m.id);
                    if v.take(m.usage, &m.governs, &what, &c.name) == UsageClass::Over {
                        v.members_over.insert(m.id.clone());
                    }
                }
                for p in &r.plates {
                    let what = format!("joint {}", p.joint);
                    if p.does_not_fit.is_some() {
                        v.joints_over.insert(p.joint.clone());
                    } else if p.usage.is_some() || p.governs.starts_with("NOT CHECKED by") {
                        if v.take(p.usage, &p.governs, &what, &c.name) == UsageClass::Over {
                            v.joints_over.insert(p.joint.clone());
                        }
                    } else if not_safe(&p.governs) {
                        v.not_safe.insert(what);
                    }
                }
            }
            Some(Err(e)) => v.unsolved.push((c.name.clone(), e.clone())),
            None => {}
        }
        match &c.pole {
            Some(Ok(p)) => {
                v.notes(&p.notes);
                if v.take(Some(p.usage), &p.governs, "the pole", &c.name) == UsageClass::Over {
                    v.pole_over = true;
                }
            }
            Some(Err(e)) => v.unsolved.push((c.name.clone(), e.clone())),
            None => {}
        }
    }
    v.over.sort_by(|a, b| usage_order(b.usage, a.usage));
    v
}

/// What is known of the design.
#[derive(Debug, Clone, PartialEq)]
pub enum DesignState {
    /// The level lacks something: nothing can be calculated yet.
    NotComplete,
    /// No load case in the load table.
    NoLoads,
    /// Load cases, no run.
    NotCalculated {
        /// Load cases there are.
        cases: usize,
    },
    /// A run is going on.
    Running,
    /// The last run did not start or stopped.
    Failed(String),
    /// The file or the loads changed since the run.
    OutOfDate,
    /// The run of the file and the loads as they are.
    Calculated {
        /// What it comes to.
        verdict: std::sync::Arc<Verdict>,
        /// Load cases of the table not in the run.
        left: usize,
        /// Cases whose line forces lack a wire: not checked.
        incomplete: usize,
    },
}

/// How a state is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Something to do first.
    Open,
    /// Fails.
    Bad,
    /// Not on the safe side, or not all checked.
    Doubt,
    /// Everything run passes.
    Good,
}

impl DesignState {
    /// In words, for the header.
    pub fn words(&self) -> String {
        match self {
            DesignState::NotComplete => "not complete".into(),
            DesignState::NoLoads => "no load case".into(),
            DesignState::NotCalculated { .. } => "not calculated".into(),
            DesignState::Running => "calculating\u{2026}".into(),
            DesignState::Failed(_) => "calculation failed".into(),
            DesignState::OutOfDate => "results out of date".into(),
            DesignState::Calculated {
                verdict: v,
                left,
                incomplete,
            } => {
                if v.fails() {
                    format!("calculated: {}", v.failing_words())
                } else if v.largest.is_none() {
                    "calculated: nothing could be checked".into()
                } else if v.in_doubt() || *incomplete > 0 {
                    format!("calculated: {}, not on the safe side", v.largest_words())
                } else if *left > 0 {
                    format!(
                        "calculated: {}, {} of {} cases",
                        v.largest_words(),
                        v.cases,
                        v.cases + left
                    )
                } else {
                    format!("calculated: {}, passes", v.largest_words())
                }
            }
        }
    }

    /// How it is shown.
    pub fn tone(&self) -> Tone {
        match self {
            DesignState::Failed(_) => Tone::Bad,
            DesignState::Calculated {
                verdict: v,
                left,
                incomplete,
            } => {
                if v.fails() {
                    Tone::Bad
                } else if v.largest.is_none() || v.in_doubt() || *incomplete > 0 {
                    Tone::Doubt
                } else if *left > 0 {
                    Tone::Open
                } else {
                    Tone::Good
                }
            }
            _ => Tone::Open,
        }
    }

    /// The hover: what it means and where a click leads.
    pub fn tip(&self) -> String {
        const NOT_COVERED: &str = "A run checks the members (and at level 4 the joints) or the \
             pole's shaft for the load cases there are. It does not check the foundation, the \
             base plate and anchors, nor whether the load cases are all that a design needs.";
        match self {
            DesignState::NotComplete => "The Design steps say what is missing".into(),
            DesignState::NoLoads => "Nothing can be calculated without a load case. Click: the \
                 Load case editor (cases from the line, or typed by hand)"
                .into(),
            DesignState::NotCalculated { cases } => format!(
                "{cases} load case(s), no run yet: nothing says whether the structure stands. \
                 Click: FE results, to run them"
            ),
            DesignState::Running => "Click: FE results".into(),
            DesignState::Failed(e) => format!("{e}\nClick: FE results"),
            DesignState::OutOfDate => "The structure or its loads changed since the last run: its \
                 results are not of them. Click: FE results, to run again"
                .into(),
            DesignState::Calculated {
                verdict: v,
                left,
                incomplete,
            } => {
                let mut s = Vec::new();
                if let Some((_, what, case)) = &v.largest {
                    s.push(format!(
                        "Largest usage {}: {what}, case {case}.",
                        v.largest_words()
                    ));
                }
                if v.fails() {
                    s.push(format!("Not passing: {}.", v.failing_words()));
                }
                if !v.not_safe.is_empty() {
                    s.push(format!(
                        "{} part(s) with a check not on the safe side: their usage may be too low.",
                        v.not_safe.len()
                    ));
                }
                if !v.unchecked.is_empty() {
                    s.push(format!(
                        "{} part(s) not checked: no capacity known.",
                        v.unchecked.len()
                    ));
                }
                if !v.not_safe_notes.is_empty() {
                    s.push(format!(
                        "{} note(s) NOT ON THE SAFE SIDE or not checked in the results.",
                        v.not_safe_notes.len()
                    ));
                }
                if *incomplete > 0 {
                    s.push(format!(
                        "{incomplete} case(s) lack a wire the line did not solve: not checked."
                    ));
                }
                if *left > 0 {
                    s.push(format!("{left} load case(s) not run."));
                }
                s.push(NOT_COVERED.into());
                s.push("Click: FE results.".into());
                s.join("\n")
            }
        }
    }

    /// The panel a click brings to the front.
    pub fn panel(&self) -> Panel {
        match self {
            DesignState::NotComplete => Panel::Level,
            DesignState::NoLoads => Panel::LoadRecipes,
            _ => Panel::Results,
        }
    }
}

/// What the state was worked out from: the file's revision, the loads'
/// changes, the run, the run going on.
type Key = (u64, u64, u64, bool);

/// The state kept until something it is worked out from changes, and the
/// verdict of the run it was read from.
#[derive(Default)]
pub struct Cache {
    state: Option<(Key, DesignState)>,
    verdict: Option<(u64, std::sync::Arc<Verdict>)>,
}

impl StructureApp {
    /// What is known of the design now.
    pub(crate) fn design_state(&mut self) -> DesignState {
        let Some(f) = &self.file else {
            return DesignState::NotComplete;
        };
        let key = (
            f.revision(),
            self.loads.generation(),
            self.results.generation,
            self.results.running(),
        );
        if let Some((k, s)) = &self.design_cache.state
            && *k == key
        {
            return s.clone();
        }
        let s = self.work_out_state();
        self.design_cache.state = Some((key, s.clone()));
        s
    }

    fn work_out_state(&mut self) -> DesignState {
        let Some(f) = &self.file else {
            return DesignState::NotComplete;
        };
        if !f.structure().detail().is_design() {
            return DesignState::NotComplete;
        }
        self.loads.refresh(f);
        if self.results.running() {
            return DesignState::Running;
        }
        let names: BTreeSet<String> = self
            .loads
            .table()
            .cases()
            .iter()
            .map(|c| c.to_string())
            .collect();
        let run = match &self.results.results {
            None if names.is_empty() => return DesignState::NoLoads,
            None => return DesignState::NotCalculated { cases: names.len() },
            Some(_) if self.results.outdated(self.loads.key()) => {
                return if names.is_empty() {
                    DesignState::NoLoads
                } else {
                    DesignState::OutOfDate
                };
            }
            Some(Err(e)) => return DesignState::Failed(e.clone()),
            Some(Ok(run)) => run,
        };
        let generation = self.results.generation;
        let v = match &self.design_cache.verdict {
            Some((g, v)) if *g == generation => v.clone(),
            _ => std::sync::Arc::new(verdict(run)),
        };
        let left = names
            .iter()
            .filter(|n| !run.cases.iter().any(|c| c.name == **n))
            .count();
        let incomplete = run
            .cases
            .iter()
            .filter(|c| self.loads.incomplete(&c.name).is_some())
            .count();
        self.design_cache.verdict = Some((generation, v.clone()));
        DesignState::Calculated {
            verdict: v,
            left,
            incomplete,
        }
    }
}
