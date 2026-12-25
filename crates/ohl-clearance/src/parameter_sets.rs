// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wire clearances of a line whose routes carry parameters of their own
//! (roadmap O17, C3; `docs/theory/route-parameters.md`): which sections are
//! checked again, and under which set. One copy for OHL-Design, the command
//! line and the server's scoped checks (2026-12-24: before, only OHL-Design
//! checked again, and the others took the first route's set).

use std::collections::BTreeSet;

use ohl_line::Line;
use ohl_line::parameters::Parameters;

/// A set some sections are checked again under.
#[derive(Debug, Clone, PartialEq)]
pub struct Again {
    /// The set in words: "route B's parameters".
    pub words: String,
    /// The set: the line is solved under it with
    /// [`ohl_line::Line::with_parameters`].
    pub parameters: Parameters,
    /// The sections checked again: solved under this set too, but drawn
    /// with another.
    pub sections: BTreeSet<String>,
    /// The jumpers joined to one of them.
    pub jumpers: BTreeSet<String>,
}

impl Again {
    /// Whether wire `section` (`jumper:ID` for a jumper) is checked again.
    pub fn takes(&self, section: &str) -> bool {
        match section.strip_prefix("jumper:") {
            Some(j) => self.jumpers.contains(j),
            None => self.sections.contains(section),
        }
    }

    /// A weather case's name with the set: "ice, under route B's
    /// parameters".
    pub fn case(&self, case: &str) -> String {
        format!("{case}, under {}", self.words)
    }

    /// What a check that kept the worst says.
    pub fn note(&self) -> String {
        format!(
            "Section(s) {} on routes of different parameters: checked again under {}, the line's \
                other wires within the rules' reach solved under the same parameters; the worst \
                governs (the safe side; Criteria › Parameters per route).",
            crate::solve_notes::named(&self.sections.iter().collect::<Vec<_>>()),
            self.words
        )
    }
}

/// What checking sections again under each set leaves out: every other wire
/// is taken under the same set there, not under its own route's.
pub const LEFT_OUT: &str = "NOT ON THE SAFE SIDE: sections on routes of different parameters are \
    checked under each set with every other wire under the same set. Left out: such a section under \
    one route's parameters beside another route's wire under that route's own. Why it can be unsafe: \
    the two can hang nearer to each other than in either run. Safe: the same parameters on the \
    routes that meet (Project › Criteria › Parameters per route)";

/// The sets sections of `line` are checked again under; empty for a line of
/// one set.
///
/// Expected cost: none when no route carries parameters; else the sets of the
/// line once and a pass over its jumpers.
pub fn again(line: &Line) -> Vec<Again> {
    if !line.has_route_parameters() {
        return Vec::new();
    }
    let sets = line.parameter_sets();
    let several = sets.several();
    if several.is_empty() {
        return Vec::new();
    }
    let index = ohl_line::index::LineIndex::of(line);
    let ends: Vec<(&str, Vec<&str>)> = line
        .jumpers
        .iter()
        .map(|j| {
            let at = [&j.from, &j.to]
                .into_iter()
                .filter_map(|e| index.end_section(line, e, 0))
                .map(|s| s.id.as_str());
            (j.id.as_str(), at.collect())
        })
        .collect();
    sets.sets
        .iter()
        .enumerate()
        .filter_map(|(i, (parameters, _))| {
            let sections: BTreeSet<String> = several
                .iter()
                .filter(|&&k| sets.governing(k) != i && sets.of_section[k].contains(&i))
                .map(|&k| line.sections[k].id.clone())
                .collect();
            let jumpers = ends
                .iter()
                .filter(|(_, at)| at.iter().any(|s| sections.contains(*s)))
                .map(|(j, _)| (*j).to_owned())
                .collect();
            (!sections.is_empty()).then(|| Again {
                words: sets.words(i),
                parameters: parameters.clone(),
                sections,
                jumpers,
            })
        })
        .collect()
}
