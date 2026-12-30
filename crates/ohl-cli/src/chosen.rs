// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What `ohl line` solves with routes or alignments chosen**
//! (`--clearance-route`, `--clearance-alignment`; 2026-12-30: before, every
//! section of the line was solved and those chosen were checked). The
//! sections and jumpers chosen, on the part of the line their solution reads
//! ([`ohl_scope::part`], as OHL-Design solves the routes worked on): the
//! whole line's results, bit for bit. The part's other sections are solved
//! along for them, not exactly, and never leave here.
//!
//! All that is made of the solutions (the wires, their names, voltages and
//! places in the results) is made with the whole line, as before.

use std::collections::BTreeSet;

use ohl_clearance::{Rule, Target, Wire};
use ohl_line::Line;
use ohl_line::index::LineIndex;
use ohl_scope::near::{Near, outside_bound};
use ohl_scope::part::{Joined, WorkedPart};

use crate::clearance_run::{Prepared, WiresOn};

/// The sections and jumpers chosen of a line, and what solving them alone
/// takes.
pub struct Chosen {
    on: WiresOn,
    index: LineIndex,
    joined: Joined,
}

/// The part of a line solved, and what of it is taken.
#[derive(Clone)]
pub struct Part {
    /// The line solved.
    pub line: Line,
    on: WiresOn,
}

impl Part {
    /// How many sections are chosen.
    pub fn sections(&self) -> usize {
        self.on.0.len()
    }

    /// Whether section `id` is one of those chosen.
    pub fn section(&self, id: &str) -> bool {
        self.on.0.contains(id)
    }

    /// Whether jumper `id` is one of those chosen.
    pub fn jumper(&self, id: &str) -> bool {
        self.on.1.contains(id)
    }
}

impl Chosen {
    /// Those `on` of `line`; none where the whole line is solved: every
    /// section is needed, or it cannot be told what they read.
    ///
    /// Expected cost: a pass over the line, and a copy of the part.
    pub fn of(line: &Line, on: &WiresOn) -> Option<Self> {
        let index = LineIndex::of(line);
        let joined = Joined::of(line, &index);
        let chosen = Self {
            on: on.clone(),
            index,
            joined,
        };
        chosen.part(line).is_some().then_some(chosen)
    }

    /// The sections chosen.
    pub fn sections(&self) -> &BTreeSet<String> {
        &self.on.0
    }

    /// The part of `line` solved for them: of the line they were chosen of,
    /// or of that line with other values (a calculation, a set of
    /// parameters, its local conditions), the same objects in the same
    /// order. What solves sections together is known for every set of the
    /// line's routes ([`Joined`]).
    pub fn part(&self, line: &Line) -> Option<Part> {
        let (sections, jumpers) = &self.on;
        let WorkedPart {
            line,
            sections: exact,
            jumpers: exact_jumpers,
            ..
        } = WorkedPart::of_joined(line, &self.index, sections, jumpers, &self.joined)?;
        (sections.is_subset(&exact) && jumpers.is_subset(&exact_jumpers)).then(|| Part {
            line,
            on: self.on.clone(),
        })
    }

    /// What the tables and the checks below it hold, said once.
    pub fn words(&self, line: &Line) -> String {
        let (sections, jumpers) = &self.on;
        let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let along = (self.part(line)).map_or(0, |p| p.line.sections.len() - sections.len());
        let along = match along {
            0 => String::new(),
            n => format!(", with {} their solution reads", count(n, "more section")),
        };
        let others = line.sections.len() - sections.len();
        format!(
            "only the routes and alignments chosen are solved: {} and {}{along}. The line's other {} \
             {} neither listed nor checked. The whole line's tensions: without --clearance-route \
             and --clearance-alignment",
            count(sections.len(), "section"),
            count(jumpers.len(), "jumper"),
            count(others, "section"),
            if others == 1 { "is" } else { "are" },
        )
    }
}

/// How many of the sections left out are named.
const NAMED: usize = 8;

/// What the rules of `p` between the wires of one line leave out with routes
/// or alignments chosen: the wires chosen are compared with each other alone,
/// and wires of other sections that can come within the rules' distances of
/// them are said, not checked. None: no such rule applies, or none is near.
/// `wires`: those checked, in any case (one outside the bound its section is
/// looked up by: every other section may be near).
///
/// Expected cost: a pass over the line.
pub fn others_near<'a>(
    line: &Line,
    p: &Prepared,
    cases: &[&str],
    wires: impl IntoIterator<Item = &'a Wire>,
) -> Option<String> {
    let (on, _) = p.scope.as_ref()?;
    let applies = |r: &&Rule| {
        matches!(r.target, Target::SameLine { .. })
            && (!r.case_pairs.is_empty() || cases.iter().any(|c| ohl_clearance::applies(r, c)))
    };
    let rules: Vec<&Rule> = p.rules().iter().filter(applies).collect();
    if rules.is_empty() || on.len() == line.sections.len() {
        return None;
    }
    let near = Near::of(line, &|s| on.contains(&s.id), &|s| !on.contains(&s.id));
    let reach = (rules.iter())
        .map(|r| r.reach_in_plan(&p.voltages, &p.voltages, near.top))
        .fold(0.0, f64::max);
    // (The wires' axes; a bundle's subconductors beside them.)
    let (mut found, bounds) = near.within(reach + 2.0 * ohl_scope::bound::BUNDLE_ALLOWANCE);
    if outside_bound(wires, &bounds).is_some() {
        found = (line.sections.iter().map(|s| s.id.clone()))
            .filter(|id| !on.contains(id))
            .collect();
    }
    if found.is_empty() {
        return None;
    }
    let mut named: Vec<&str> = found.iter().take(NAMED).map(String::as_str).collect();
    let more = found.len() - named.len();
    let rest = format!("{more} more");
    if more > 0 {
        named.push(&rest);
    }
    let names: BTreeSet<&str> = rules.iter().map(|r| r.name.as_str()).collect();
    Some(format!(
        "the wires chosen beside those of {} other section(s) that can come within {reach:.1} m of \
         them ({}), by {}: with routes or alignments chosen the rules between the wires of one \
         line compare the wires chosen with each other only. A wire of the others can be nearer \
         than the distances given here. Safe: choose their routes too, or none (the whole line)",
        found.len(),
        named.join(", "),
        (names.iter())
            .map(|n| format!("rule \"{n}\""))
            .collect::<Vec<_>>()
            .join(", "),
    ))
}
