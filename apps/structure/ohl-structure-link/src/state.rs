// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What a result may be shown as** — a run, one of its cases, a check, a
//! joint: one rule for the window, the 3D view, the report, the reply and
//! the command line (2026-12-21). Built, in active development, not
//! approved yet.
//!
//! The usage shown is the most used part's; the **state** counts every
//! part. Before, a case took the colour of its most used part alone: one
//! plain member at 60 % made a case green over hundreds of members marked
//! *not on the safe side* at 59 %, and a pole marked so was green in the
//! list of cases. A result has one of the states ([`Standing`]), the worst
//! of its parts:
//!
//! 1. **fails**: a part over its capacity (or its usage not a number), a
//!    check that did not solve, a joint that does not fit;
//! 2. **not on the safe side**: every part within its capacity, but one is
//!    marked so (part of its check not done, a limit of the design code
//!    exceeded: [`crate::not_safe`]), or a
//!    note of the case or the run is (`NOT ON THE SAFE SIDE`: a load left
//!    out, …) — the usage shown can be too low;
//! 3. **not all checked**: nothing over and nothing marked, but a part has
//!    no usage (no capacity known, its check switched off or not run), a
//!    load has no value or reaches nothing (a note `NOT ALL CHECKED: …`,
//!    [`NOT_ALL_CHECKED_NOTE`]), or the result is older than the file
//!    ([`State::outdated`]);
//! 4. **passes**: every part checked, none over, none marked.
//!
//! Only the last is ever green. Equal findings are one line with their
//! count and the first few parts named ([`Finding`]), so a mark on every
//! member of a tower reads as one line. A **modelling member** (`check =
//! false` in the file: no steel of its own, only there for the model) is no
//! part of the count.

use std::collections::BTreeMap;

use ohl_structures_fe::check::usage_order;

use crate::plate_checks::PlateUsage;
use crate::run::{StructureCase, StructureRun};
use crate::{CaseResult, UsageClass, classify};

/// What a note of a case or a run says when what it left out can make a
/// usage too low.
pub const NOT_SAFE_NOTE: &str = ohl_document::NOT_SAFE;

/// What a note says first when a load or a check was left out for want of
/// something the file does not give.
pub const NOT_ALL_CHECKED_NOTE: &str = ohl_document::NOT_ALL_CHECKED;

pub use ohl_document::is_warning;

pub use ohl_member_check::METHOD_NOTE;

/// Why a result older than the file is never a pass ([`State::outdated`]).
pub const OUTDATED: &str = "the file, the load table or what is run changed since: run again";

/// How many parts of a [`Finding`] are named (the others counted).
pub const NAMED: usize = 3;

/// What a result comes to ([module docs](self)), the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Standing {
    /// Every part checked, none over its capacity, none marked.
    #[default]
    Passes,
    /// A part without a usage.
    NotAllChecked,
    /// A part or a note marked not on the safe side.
    NotSafe,
    /// A part over its capacity, not solved or not fitting.
    Fails,
}

impl Standing {
    /// In words.
    pub fn as_str(self) -> &'static str {
        match self {
            Standing::Passes => "passes",
            Standing::NotAllChecked => "not all checked",
            Standing::NotSafe => NOT_SAFE_NOTE,
            Standing::Fails => "fails",
        }
    }
}

/// The checks of a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// The members (finite elements), with the case's notes.
    Members,
    /// The joints: plates, welds, bolt groups, bearing.
    Plates,
    /// The pole, with its notes.
    Pole,
}

impl Check {
    /// Every one.
    pub const ALL: [Check; 3] = [Check::Members, Check::Plates, Check::Pole];
}

/// Equal findings of a result: why, and the parts it is said of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Which state it is a reason for (never [`Standing::Passes`]).
    pub standing: Standing,
    /// Why, in words (the first part's, where they differ in a number
    /// only).
    pub why: String,
    /// How many parts.
    pub count: usize,
    /// The first of them, up to [`NAMED`].
    pub parts: Vec<String>,
}

impl Finding {
    /// The parts in words: "member L1, member L2, member L3 and 40 more".
    pub fn parts_words(&self) -> String {
        let named = self.parts.join(", ");
        match self.count - self.parts.len() {
            0 => named,
            more => format!("{named} and {more} more"),
        }
    }

    /// In one line: "3 parts: why (member L1, …)".
    pub fn words(&self) -> String {
        let parts = self.parts_words();
        if self.count > 1 {
            format!("{} parts: {} ({parts})", self.count, self.why)
        } else {
            format!("{parts}: {}", self.why)
        }
    }
}

/// The state of a result: its largest usage and every finding, the worst
/// first ([module docs](self)).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    /// The largest usage of its parts (none: no part has one).
    pub usage: Option<f64>,
    /// Why it does not pass: the worst state first, the most parts first
    /// within one.
    pub findings: Vec<Finding>,
}

impl State {
    /// What it comes to.
    pub fn standing(&self) -> Standing {
        self.findings
            .iter()
            .map(|f| f.standing)
            .max()
            .unwrap_or_default()
    }

    /// Every part checked, none over, none marked.
    pub fn passes(&self) -> bool {
        self.findings.is_empty()
    }

    /// How many parts are in state `s`.
    pub fn count(&self, s: Standing) -> usize {
        self.findings
            .iter()
            .filter(|f| f.standing == s)
            .map(|f| f.count)
            .sum()
    }

    /// The findings of state `s`.
    pub fn of(&self, s: Standing) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(move |f| f.standing == s)
    }

    /// The same state of a result older than the file it is shown with: at
    /// best not all checked, whatever it was.
    #[must_use]
    pub fn outdated(mut self) -> Self {
        self.findings.push(Finding {
            standing: Standing::NotAllChecked,
            why: OUTDATED.to_owned(),
            count: 1,
            parts: vec!["the whole result".to_owned()],
        });
        self
    }

    /// In a few words, without the usage: "passes"; "NOT ON THE SAFE SIDE
    /// (12), not all checked (3)".
    pub fn words(&self) -> String {
        if self.passes() {
            return Standing::Passes.as_str().to_owned();
        }
        [Standing::Fails, Standing::NotSafe, Standing::NotAllChecked]
            .into_iter()
            .filter_map(|s| match self.count(s) {
                0 => None,
                n => Some(format!("{} ({n})", s.as_str())),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Every finding, one line each.
    pub fn lines(&self) -> Vec<String> {
        self.findings
            .iter()
            .map(|f| format!("{}: {}", f.standing.as_str(), f.words()))
            .collect()
    }
}

/// Findings being gathered: per state and reason (its numbers aside) the
/// words and the parts, each part once.
#[derive(Default)]
struct Gather {
    usage: Option<f64>,
    found: BTreeMap<(Standing, String), (String, Vec<String>)>,
}

/// The load case a note of its results speaks of, named in the note itself
/// (2026-12-29: the notes of several cases read alike in one list).
pub(crate) fn of_case(name: &str) -> String {
    format!(" of load case \"{name}\"")
}

/// `note` of load case `name` without the name in it (as `of_case` puts it there): where the
/// case is said beside it, and the same note of several cases is one.
pub fn without_case(note: &str, name: &str) -> String {
    note.replace(&of_case(name), "")
}

/// `words` with every run of digits (and its decimal point) one `#`: the
/// same reason on parts that differ in a number only.
fn without_numbers(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut number = false;
    for c in words.chars() {
        if c.is_ascii_digit() || (number && c == '.') {
            if !number {
                out.push('#');
            }
            number = true;
        } else {
            number = false;
            out.push(c);
        }
    }
    out
}

/// What the marks in what governs a part say: the words after each `[not
/// on the safe side:` up to its bracket, and each `[limit exceeded: …]`
/// (of the design code, with those words).
fn marks(governs: &str) -> Vec<String> {
    let mark = ohl_structures_fe::check::NOT_SAFE;
    let limit = ohl_member_check::LIMIT_EXCEEDED;
    let mut out = Vec::new();
    let mut rest = governs;
    loop {
        let (k, len, is_limit) = match (rest.find(mark), rest.find(limit)) {
            (Some(a), Some(b)) if b < a => (b, limit.len(), true),
            (Some(a), _) => (a, mark.len(), false),
            (None, Some(b)) => (b, limit.len(), true),
            (None, None) => return out,
        };
        rest = &rest[k + len..];
        // To its own closing bracket (one in the words belongs to them).
        let mut depth = 1;
        let end = rest
            .char_indices()
            .find(|(_, c)| {
                match c {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    _ => {}
                }
                depth == 0
            })
            .map_or(rest.len(), |(k, _)| k);
        let words = rest[..end].trim();
        out.push(if is_limit {
            format!("limit exceeded: {words}")
        } else {
            words.to_owned()
        });
        rest = &rest[end..];
    }
}

impl Gather {
    fn add(&mut self, standing: Standing, part: String, why: &str) {
        let e = self
            .found
            .entry((standing, without_numbers(why)))
            .or_insert_with(|| (why.to_owned(), Vec::new()));
        e.1.push(part);
    }

    fn take(&mut self, usage: f64) {
        if self.usage.is_none_or(|u| usage_order(usage, u).is_gt()) {
            self.usage = Some(usage);
        }
    }

    /// A part with `usage` and what `governs` it.
    fn part(&mut self, usage: Option<f64>, governs: &str, name: impl Fn() -> String) {
        match usage {
            Some(u) => {
                self.take(u);
                if classify(u, "") == UsageClass::Over {
                    self.add(Standing::Fails, name(), "over its capacity");
                }
            }
            // A plugin that did not run marks it itself (below).
            None if governs.contains(NOT_SAFE_NOTE) => {}
            None if governs == ohl_structures_fe::check::NOT_CHECKED => {}
            None => self.add(
                Standing::NotAllChecked,
                name(),
                if governs.is_empty() {
                    "no usage: no capacity known (no yield strength or allowable force given)"
                } else {
                    governs
                },
            ),
        }
        for w in marks(governs) {
            self.add(Standing::NotSafe, name(), &w);
        }
        if governs.contains(NOT_SAFE_NOTE) {
            self.add(Standing::NotSafe, name(), governs);
        }
    }

    fn plate(&mut self, p: &PlateUsage) {
        let name = || format!("joint {}, {}", p.joint, p.what());
        if let Some(w) = &p.does_not_fit {
            self.add(
                Standing::Fails,
                name(),
                if p.misfit_assumed {
                    "does not fit as assumed (not detailed)"
                } else {
                    w
                },
            );
            return;
        }
        self.part(p.usage, &p.governs, name);
    }

    /// The `notes` of load case `case` (none: the run's), said of the part `of`,
    /// which names the case: the same of several cases is one finding.
    fn notes(&mut self, notes: &[String], of: &str, case: Option<&str>) {
        for n in notes {
            let n = &match case {
                Some(c) => without_case(n, c),
                None => n.clone(),
            };
            // (The capacity method's count of the marked members: they are
            // counted themselves. What its plugin says of the method counts.)
            if n.starts_with(ohl_member_check::METHOD_NOTE) && !ohl_member_check::method_warns(n) {
                continue;
            }
            if n.contains(NOT_SAFE_NOTE) {
                self.add(Standing::NotSafe, of.to_owned(), n);
            } else if ohl_document::is_open(n) {
                self.add(Standing::NotAllChecked, of.to_owned(), n);
            }
        }
    }

    fn fe(&mut self, r: &CaseResult, case: &str, checks: &[Check]) {
        if checks.contains(&Check::Members) {
            for m in &r.members {
                self.part(m.usage, &m.governs, || format!("member {}", m.id));
            }
            self.notes(&r.notes, &format!("case {case}"), Some(case));
        }
        if checks.contains(&Check::Plates) {
            for p in &r.plates {
                self.plate(p);
            }
        }
    }

    fn case(&mut self, c: &StructureCase, checks: &[Check]) {
        match &c.fe {
            _ if !checks.contains(&Check::Members) && !checks.contains(&Check::Plates) => {}
            Some(Ok(r)) => self.fe(r, &c.name, checks),
            Some(Err(e)) => {
                self.take(f64::INFINITY);
                self.add(Standing::Fails, format!("case {}", c.name), e);
            }
            None => {}
        }
        match &c.pole {
            _ if !checks.contains(&Check::Pole) => {}
            Some(Ok(p)) => {
                self.part(Some(p.usage), &p.governs, || "the pole".into());
                let of = format!("case {}, the pole", c.name);
                self.notes(&p.notes, &of, Some(&c.name));
            }
            Some(Err(e)) => {
                self.take(f64::INFINITY);
                self.add(Standing::Fails, format!("case {}, the pole", c.name), e);
            }
            None => {}
        }
    }

    fn done(self) -> State {
        let mut findings: Vec<Finding> = self
            .found
            .into_iter()
            .map(|((standing, _), (why, mut parts))| {
                // Each part once (the cases of a run), in its first order.
                let mut seen = std::collections::HashSet::new();
                parts.retain(|p| seen.insert(p.clone()));
                let count = parts.len();
                parts.truncate(NAMED);
                Finding {
                    standing,
                    why,
                    count,
                    parts,
                }
            })
            .collect();
        findings.sort_by(|a, b| b.standing.cmp(&a.standing).then(b.count.cmp(&a.count)));
        State {
            usage: self.usage,
            findings,
        }
    }
}

/// The state of one member, part or pole: its usage and what governs it.
pub fn part_state(usage: Option<f64>, governs: &str, name: &str) -> State {
    let mut g = Gather::default();
    g.part(usage, governs, || name.to_owned());
    g.done()
}

/// The state of case `c` over all its members, joint checks, its pole and
/// its notes.
///
/// Expected cost: one search of each part's words (a few milliseconds for
/// a tower of some thousand members): worked out once per run, not per
/// frame.
pub fn case_state(c: &StructureCase) -> State {
    let mut g = Gather::default();
    g.case(c, &Check::ALL);
    g.done()
}

/// The state of a run: every case's findings, each part counted once, and
/// the run's own notes.
pub fn run_state(run: &StructureRun) -> State {
    let mut g = Gather::default();
    g.notes(&run.notes, "every case", None);
    if let Some(Err(e)) = &run.pole {
        g.add(Standing::Fails, "the pole".into(), e);
    }
    for c in &run.cases {
        g.case(c, &Check::ALL);
    }
    g.done()
}

/// The state of one check over `cases`, each part counted once.
pub fn check_state(cases: &[StructureCase], check: Check) -> State {
    let mut g = Gather::default();
    for c in cases {
        g.case(c, &[check]);
    }
    g.done()
}

/// The state of every joint of a case's joint checks: its plates', welds',
/// bolt groups' and bearing, all of them (2026-11-19: the joint's usage the
/// largest of them; since 2026-12-21 a joint with a part marked, or
/// without a usage, is never green).
pub fn joint_states(plates: &[PlateUsage]) -> BTreeMap<String, State> {
    let mut of: BTreeMap<&str, Gather> = BTreeMap::new();
    for p in plates {
        of.entry(p.joint.as_str()).or_default().plate(p);
    }
    of.into_iter()
        .map(|(j, g)| (j.to_owned(), g.done()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_counts_every_part() {
        let mut g = Gather::default();
        // The most used part is plain; the marks are below it.
        g.part(Some(0.6), "compression", || "member a".into());
        for (k, u) in [(1, 0.59), (2, 0.58), (3, 0.5), (4, 0.4), (5, 0.3)] {
            g.part(
                Some(u),
                &format!("tension [not on the safe side: net section not known ({k} bolts)]"),
                || format!("member b{k}"),
            );
        }
        g.part(None, "", || "member c".into());
        let s = g.done();
        assert_eq!(s.usage, Some(0.6));
        assert_eq!(s.standing(), Standing::NotSafe);
        assert!(!s.passes());
        // Marks that differ in a number only are one finding.
        assert_eq!(s.findings.len(), 2, "{:?}", s.findings);
        assert_eq!(s.count(Standing::NotSafe), 5);
        assert_eq!(s.count(Standing::NotAllChecked), 1);
        assert_eq!(
            s.findings[0].words(),
            "5 parts: net section not known (1 bolts) (member b1, member b2, member b3 and 2 more)"
        );
        assert_eq!(s.words(), "NOT ON THE SAFE SIDE (5), not all checked (1)");
    }

    #[test]
    fn a_usage_over_or_no_number_fails_and_a_plain_one_passes() {
        for u in [1.01, f64::INFINITY, f64::NAN] {
            let s = part_state(Some(u), "x [not on the safe side: y]", "member a");
            assert_eq!(s.standing(), Standing::Fails, "{u}");
            assert_eq!(s.count(Standing::NotSafe), 1);
        }
        let s = part_state(Some(0.99), "compression", "member a");
        assert!(s.passes());
        assert_eq!(s.words(), "passes");
        assert_eq!(
            part_state(None, "not checked", "member a").standing(),
            Standing::NotAllChecked
        );
    }

    /// Just over its capacity it fails, and the usage beside it says so: of
    /// 100 %, and of the sizer's target below it.
    #[test]
    fn what_fails_never_reads_as_the_limit() {
        use crate::{percent, percent_beside};
        for (u, want, passes) in [
            (0.9996, "100 %", true),
            (1.0, "100 %", true),
            (1.0004, "100.04 %", false),
            (1.3, "130 %", false),
        ] {
            assert_eq!(part_state(Some(u), "x", "member a").passes(), passes);
            assert_eq!(percent(Some(u)), want);
        }
        for (u, want) in [
            (0.9, "90 %"),
            (0.9004, "90.04 %"),
            (0.96, "96 %"),
            (1.0004, "100.04 %"),
        ] {
            assert_eq!(percent_beside(Some(u), 0.9), want);
        }
        assert_eq!(percent_beside(None, 0.9), "–");
    }

    /// The case is named in the note, and in the finding by its part: one of
    /// several cases, not one each.
    #[test]
    fn the_same_note_of_several_cases_is_one_finding() {
        let mut g = Gather::default();
        for case in ["wind", "ice"] {
            let note = format!("NOT ALL CHECKED: 2 row(s){} left out", of_case(case));
            assert!(note.contains(" of load case \"") && note.contains(case));
            g.notes(&[note], &format!("case {case}"), Some(case));
        }
        let s = g.done();
        assert_eq!(s.findings.len(), 1, "{:?}", s.findings);
        assert_eq!(
            s.findings[0].words(),
            "2 parts: NOT ALL CHECKED: 2 row(s) left out (case wind, case ice)"
        );
    }

    #[test]
    fn notes_and_an_old_result_are_never_a_pass() {
        let state = |note: &str| {
            let mut g = Gather::default();
            g.part(Some(0.5), "compression", || "member a".into());
            g.notes(&[note.to_owned()], "case x", Some("x"));
            g.done()
        };
        assert!(state("2 members in the check").passes());
        assert_eq!(
            state("NOT ALL CHECKED: 3 row(s) without a value left out").standing(),
            Standing::NotAllChecked
        );
        assert_eq!(
            state("NOT ON THE SAFE SIDE: the measured foot movements not taken").standing(),
            Standing::NotSafe
        );
        // Not checked, whatever words stand before it (2026-12-26; before,
        // a plain pass).
        assert_eq!(
            state("wind 2: NOT CHECKED: no pressure given").standing(),
            Standing::NotAllChecked
        );
        // The method's note counts what its plugin says of the method, not
        // its count of the members, which are counted themselves.
        let method = "member capacities: the invented method — method m of the plugin p";
        assert!(state(method).passes());
        let counted =
            format!("{method}; 2 member(s) NOT ON THE SAFE SIDE: part of their check not done (…)");
        assert!(state(&counted).passes());
        assert_eq!(
            state("member capacities: buckling only, tension NOT CHECKED — method m of p")
                .standing(),
            Standing::NotAllChecked
        );
        assert_eq!(
            state("member capacities: NOT ON THE SAFE SIDE: no buckling — method m of p")
                .standing(),
            Standing::NotSafe
        );
        // Older than the file: at best not all checked.
        let old = part_state(Some(0.5), "compression", "member a").outdated();
        assert_eq!(old.standing(), Standing::NotAllChecked);
        assert_eq!(old.usage, Some(0.5));
        let old = part_state(Some(1.5), "compression", "member a").outdated();
        assert_eq!(old.standing(), Standing::Fails);
        // A modelling member is no part to check.
        let m = part_state(None, ohl_structures_fe::check::NOT_CHECKED, "member m");
        assert!(m.passes());
    }

    #[test]
    fn a_mark_ends_at_its_own_bracket() {
        assert_eq!(
            marks("M 3 of 4 [not on the safe side: A [1] b] c [not on the safe side: d]"),
            ["A [1] b", "d"]
        );
        assert_eq!(
            marks("C [limit exceeded: KL/r 210 above 200 (3.4)] [not on the safe side: d]"),
            ["limit exceeded: KL/r 210 above 200 (3.4)", "d"]
        );
    }
}
