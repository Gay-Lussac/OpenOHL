// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A line's sections and jumpers solved in one weather case, those that did
//! not solve kept with why: what is made of them names what is missing. A
//! solution that is no real wire counts as none
//! ([`ohl_clearance::implausible`]).

use std::time::{Duration, Instant};

use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_line::{Line, LineError};
use ohl_weather::WeatherCase;

/// What did not solve: its id, why.
pub type Failed = Vec<(String, String)>;

/// What the solve of each section in `case` gives, in the line's order.
pub fn each(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> Vec<Result<SectionShape, String>> {
    let results = ohl_line::solve::solve_line(line, library, case);
    ohl_clearance::implausible::real_sections(line, library, case, results)
}

/// The solutions of its sections and jumpers as they came, those of a wire
/// that is no real one too.
pub struct Raw {
    pub sections: Vec<Result<SectionShape, LineError>>,
    pub jumpers: Vec<Result<JumperShape, LineError>>,
    /// How long the sections took.
    pub took: Duration,
}

impl Raw {
    /// Of `line` in `case`.
    pub fn of(line: &Line, library: &ohl_cables::Library, case: &WeatherCase) -> Self {
        let started = Instant::now();
        let sections = ohl_line::solve::solve_line(line, library, case);
        let took = started.elapsed();
        let (shapes, _) = real(line, library, case, sections.clone());
        Self {
            jumpers: ohl_loads::jumper_sets::solve_jumpers(line, library, case, &shapes),
            sections,
            took,
        }
    }

    /// As [`sections`] and [`jumpers`] give them.
    #[allow(clippy::type_complexity)]
    pub fn apart(
        self,
        line: &Line,
        library: &ohl_cables::Library,
        case: &WeatherCase,
    ) -> ((Vec<SectionShape>, Failed), (Vec<JumperShape>, Failed)) {
        (
            real(line, library, case, self.sections),
            real_jumpers(line, self.jumpers),
        )
    }
}

/// Its sections solved in `case`.
pub fn sections(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> (Vec<SectionShape>, Failed) {
    let results = ohl_line::solve::solve_line(line, library, case);
    real(line, library, case, results)
}

fn real(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    results: Vec<Result<SectionShape, LineError>>,
) -> (Vec<SectionShape>, Failed) {
    let results = ohl_clearance::implausible::real_sections(line, library, case, results);
    split(line.sections.iter().map(|s| &s.id).zip(results))
}

/// Its jumpers solved in `case` on the sections' `shapes`.
pub fn jumpers(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    shapes: &[SectionShape],
) -> (Vec<JumperShape>, Failed) {
    let results = ohl_loads::jumper_sets::solve_jumpers(line, library, case, shapes);
    real_jumpers(line, results)
}

fn real_jumpers(
    line: &Line,
    results: Vec<Result<JumperShape, LineError>>,
) -> (Vec<JumperShape>, Failed) {
    let results = (results.into_iter()).map(ohl_clearance::implausible::real_jumper);
    split(line.jumpers.iter().map(|j| &j.id).zip(results))
}

/// The results apart: solved, and not with why.
fn split<'a, T, E: std::fmt::Display>(
    results: impl Iterator<Item = (&'a String, Result<T, E>)>,
) -> (Vec<T>, Failed) {
    let (mut solved, mut failed) = (Vec::new(), Vec::new());
    for (id, r) in results {
        match r {
            Ok(x) => solved.push(x),
            Err(e) => failed.push((id.clone(), e.to_string())),
        }
    }
    (solved, failed)
}
