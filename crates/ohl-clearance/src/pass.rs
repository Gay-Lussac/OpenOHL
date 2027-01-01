// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The wires of a line in one of the states their routes' parameters give**
//! (`docs/theory/route-parameters.md`, 2027-01-01): what the checks of each
//! wire by itself against the ground, the points or the trees (the clearance
//! zones, the positions of the danger trees and the safety volumes) run their
//! solves on, once per state:
//!
//! - **as drawn** ([`Pass::drawn`]): every section and jumper under the set it
//!   is drawn with. On a line of one set the only one.
//! - **the sections under another set** of their own routes ([`Pass::set`],
//!   [`crate::parameter_sets::solves_again`]), their jumpers left out;
//! - **jumpers solved together in another combination** of the sets of the
//!   sections at their ends ([`Pass::way`], [`ohl_loads::jumper_ways`]), the
//!   sections only solved for them.

use ohl_core::budget::Budget;
use ohl_line::jumper::{JumperShape, WindPath};
use ohl_line::solve::SectionShape;
use ohl_line::{Line, LineError};
use ohl_loads::jumper_sets::Drawn;
use ohl_loads::jumper_ways::{JumperWays, Way};
use ohl_weather::WeatherCase;

use crate::internal_sets::{Under, words_of};
use crate::parameter_sets::SolvedAgain;

/// One of the states (the module's notes).
pub(crate) struct Pass<'a> {
    of: Of<'a>,
    /// The parameters its wires are under, in words; none: as drawn.
    words: Option<String>,
}

enum Of<'a> {
    Drawn(&'a Line, Drawn<'a>),
    Set(&'a SolvedAgain),
    Way(&'a Way<'a>),
}

impl<'a> Pass<'a> {
    /// Every wire of `line` as it is drawn.
    pub(crate) fn drawn(line: &'a Line) -> Self {
        Self {
            of: Of::Drawn(line, Drawn::of(line)),
            words: None,
        }
    }

    /// The sections of `again` under its set.
    pub(crate) fn set(again: &'a SolvedAgain) -> Self {
        Self {
            of: Of::Set(again),
            words: Some(format!("under {}", again.set.words)),
        }
    }

    /// The jumpers of `way`, one of the states of `ways`.
    pub(crate) fn way(ways: &JumperWays, way: &'a Way<'a>) -> Self {
        Self {
            of: Of::Way(way),
            words: Some(words_of(ways.sets(), &way.sections(), Some(way.own()))),
        }
    }

    /// The line it is solved on.
    pub(crate) fn line(&self) -> &Line {
        match &self.of {
            Of::Drawn(line, _) => line,
            Of::Set(again) => &again.line,
            Of::Way(way) => way.line(),
        }
    }

    /// A weather case's name with its parameters: "ice, under route B's
    /// parameters"; as drawn: the name.
    pub(crate) fn case(&self, name: &str) -> String {
        match &self.words {
            Some(w) => format!("{name}, {w}"),
            None => name.to_owned(),
        }
    }

    /// The parameters of its wire `section` (`jumper:ID` for a jumper); none:
    /// as drawn.
    pub(crate) fn under(&self, section: &str) -> Option<Under> {
        let (sections, jumper) = match &self.of {
            Of::Drawn(..) => return None,
            Of::Set(again) => (vec![(section.to_owned(), again.set.set)], None),
            Of::Way(way) => (way.sections(), Some(way.own())),
        };
        Some(Under {
            words: self.words.clone()?,
            sections,
            jumper,
        })
    }

    /// Its sections are checked (else only solved for its jumpers).
    pub(crate) fn checks_sections(&self) -> bool {
        !matches!(self.of, Of::Way(_))
    }

    /// Jumpers of its line are checked.
    pub(crate) fn checks_jumpers(&self) -> bool {
        !matches!(self.of, Of::Set(_))
    }

    /// The sections of its line solved in `case`, in order; None: one that is
    /// not of this state.
    ///
    /// Expected cost: a solve of its line.
    pub(crate) fn sections(
        &self,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        fe: &Budget,
    ) -> Vec<Option<Result<SectionShape, String>>> {
        let line = self.line();
        let solved = match &self.of {
            Of::Drawn(line, _) => ohl_line::solve::solve_line_memo(line, library, case, fe),
            Of::Set(again) => ohl_line::solve::solve_line_with(&again.line, library, case, fe),
            Of::Way(way) => way.solve_sections(library, case, fe),
        };
        let solved = crate::implausible::real_sections(line, library, case, solved);
        (line.sections.iter().zip(solved))
            .map(|(s, r)| match &self.of {
                Of::Set(again) if !again.takes(&s.id) => None,
                _ => Some(r),
            })
            .collect()
    }

    /// The jumpers of its line in `case` on the sections' `shapes` along `path`,
    /// in order, on at most `threads` threads; None: one that is not of this
    /// state.
    pub(crate) fn jumpers(
        &self,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        shapes: &[SectionShape],
        path: WindPath,
        threads: usize,
    ) -> Vec<Option<Result<JumperShape, String>>> {
        let real = |r: Result<JumperShape, LineError>| Some(crate::implausible::real_jumper(r));
        match &self.of {
            Of::Drawn(_, drawn) => (drawn
                .solve(library, case, shapes, path, threads)
                .into_iter())
            .map(real)
            .collect(),
            Of::Set(_) => Vec::new(),
            Of::Way(way) => {
                let mut out = vec![None; way.line().jumpers.len()];
                let solved = way.solve(library, case, shapes, path, threads);
                for (&k, r) in way.jumpers().iter().zip(solved) {
                    out[k] = real(r);
                }
                out
            }
        }
    }

    /// The lines its jumpers are solved on, each with the numbers of those
    /// solved on it.
    pub(crate) fn lines(&self) -> Vec<(&Line, &[usize])> {
        match &self.of {
            Of::Drawn(_, drawn) => drawn.lines().collect(),
            Of::Set(_) => Vec::new(),
            Of::Way(way) => vec![(way.line(), way.jumpers())],
        }
    }

    /// What solving its jumpers `ids` alone takes, for `f`: of the line as drawn
    /// the part they read ([`crate::jumper_swaps::jumpers_part`]); a combination
    /// is solved on no more than that already.
    pub(crate) fn alone<R>(&self, ids: &[String], f: impl FnOnce(&Pass<'_>) -> R) -> R {
        match &self.of {
            Of::Drawn(line, _) => {
                let part = crate::jumper_swaps::jumpers_part(line, ids);
                f(&Pass::drawn(&part))
            }
            _ => f(self),
        }
    }
}
