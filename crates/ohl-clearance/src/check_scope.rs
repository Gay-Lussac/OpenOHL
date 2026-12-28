// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A rule file's `[check]` ([`CheckScope`]) taken by a check, the same in a
//! window and in a command (2026-12-28), and in words what a check does not
//! take of it: a key dropped without a word gives other numbers than the
//! file asks for, or more rows, and nobody knows.

use std::borrow::Cow;
use std::collections::BTreeSet;

use ohl_line::Line;
use ohl_line::condition::{Calculation, Method};
use ohl_line::local::{LocalConditions, Purpose};
use ohl_weather::WeatherCase;

use crate::not_checked::MARK;
use crate::rules::{CheckScope, PresetCheck, method_name, sections_known};

/// The keys of a `[check]` that choose or limit what is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// `circuits`.
    Circuits,
    /// `routes` and `alignments`.
    Routes,
    /// `sections`.
    Sections,
    /// `cases`.
    Cases,
    /// `method`.
    Method,
    /// `search_distance`.
    SearchDistance,
}

/// What the window of the check `part` takes of its rule file's `[check]`
/// (besides `local` and the wind study's keys).
pub fn taken_by_window(part: PresetCheck) -> &'static [Key] {
    use Key::{Cases, Circuits, Method, Routes, SearchDistance, Sections};
    match part {
        PresetCheck::Vertical | PresetCheck::Radial => &[Circuits, Routes, Method, SearchDistance],
        PresetCheck::IceShedding => &[Circuits, Routes, Sections, Cases, Method, SearchDistance],
        // (They read no LiDAR point, as the one above.)
        PresetCheck::Tension | PresetCheck::Strings | PresetCheck::Internal => {
            &[Circuits, Routes, Sections, SearchDistance]
        }
        PresetCheck::Lightning => &[SearchDistance],
        // (Its window writes no rule file.)
        PresetCheck::Vegetation => &[Circuits, Routes, Sections, Cases, Method, SearchDistance],
    }
}

/// `line` with every section solved by `method`, its own condition kept
/// (none: as it is).
pub fn line_by(line: &Line, method: Option<Method>) -> Cow<'_, Line> {
    let Some(m) = method.filter(|m| differs(line, *m)) else {
        return Cow::Borrowed(line);
    };
    let mut l = line.clone();
    for s in &mut l.sections {
        s.calculation = Calculation::of(s.calculation.condition(), m);
    }
    Cow::Owned(l)
}

/// Whether a section of `line` is solved otherwise than by `method`.
fn differs(line: &Line, method: Method) -> bool {
    let by = |s: &ohl_line::Section| Calculation::of(s.calculation.condition(), method);
    line.sections.iter().any(|s| s.calculation != by(s))
}

/// "finite elements".
pub fn method_words(m: Method) -> &'static str {
    match m {
        Method::Fe => "finite elements",
        Method::Rs => "ruling span",
    }
}

/// The factors of `l` that a check for `purpose` in cases with wind
/// (`wind`) and ice (`ice`) would take: the wind's, the wire ice's.
fn factors(l: &LocalConditions, purpose: Purpose, wind: bool, ice: bool) -> [Option<f64>; 2] {
    let w = match purpose {
        Purpose::Strength => l.wind_static,
        Purpose::Clearance => l.wind_clearance,
    };
    [w.filter(|_| wind), l.wire_ice.filter(|_| ice)]
}

/// The wind a purpose takes, in words.
pub fn wind_words(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Strength => "wind for strength",
        Purpose::Clearance => "wind for clearances",
    }
}

/// How many structures of `line` give a local factor `cases` would take,
/// and the largest (1 at least).
pub fn local_given(line: &Line, purpose: Purpose, cases: &[WeatherCase]) -> (usize, f64) {
    let wind = cases.iter().any(|c| c.wind_pressure.si() > 0.0);
    let ice = cases.iter().any(WeatherCase::has_ice);
    let given = (line.structures.iter())
        .map(|s| factors(&s.local, purpose, wind, ice))
        .filter(|f| f.iter().any(Option::is_some));
    given.fold((0, 1.0), |(n, largest), f| {
        (
            n + 1,
            f.iter().flatten().fold(largest, |a: f64, f| a.max(*f)),
        )
    })
}

/// What a check that leaves the structures' local conditions out says of
/// `cases` (none: no structure gives a factor they would take): NOT ON THE
/// SAFE SIDE where one is above 1. `to_take`: how to have them taken, a
/// sentence.
pub fn local_left(
    line: &Line,
    purpose: Purpose,
    cases: &[WeatherCase],
    to_take: &str,
) -> Option<String> {
    let (n, largest) = local_given(line, purpose, cases);
    if n == 0 {
        return None;
    }
    let safe = if largest > 1.0 {
        format!(
            "NOT ON THE SAFE SIDE (local conditions not taken): a structure's local wind or ice \
             factor is above 1 (the largest {largest}), its spans carry more than the weather \
             cases as written. "
        )
    } else {
        String::new()
    };
    Some(format!(
        "{safe}local conditions not taken ({}, wire ice), {n} structure(s) give some. {to_take}",
        wind_words(purpose)
    ))
}

impl CheckScope {
    /// The sections of `line` it takes: of its circuits, on its routes and
    /// alignments, its sections (none: every one). An error: a name or an
    /// id the line does not have, or no section left.
    pub fn sections_of(&self, line: &Line) -> Result<Option<BTreeSet<String>>, String> {
        self.circuits_known(line)?;
        self.routes_known(line)?;
        sections_known(line, &self.sections)?;
        let on = self.wires_on(line).map(|(sections, _)| sections);
        if self.circuits.is_empty() && self.sections.is_empty() && on.is_none() {
            return Ok(None);
        }
        let taken: BTreeSet<String> = (line.sections.iter())
            .filter(|s| {
                self.takes_circuit(&s.circuit_name)
                    && (self.sections.is_empty() || self.sections.contains(&s.id))
                    && on.as_ref().is_none_or(|on| on.contains(&s.id))
            })
            .map(|s| s.id.clone())
            .collect();
        if taken.is_empty() && !line.sections.is_empty() {
            return Err("[check]: no section is of its circuits, routes and sections".into());
        }
        Ok(Some(taken))
    }

    /// `cases`, those it runs first, each part in its order; how many run.
    /// The others stay: a rule can name one as its bare case.
    pub fn cases_first(&self, cases: Vec<WeatherCase>) -> (Vec<WeatherCase>, usize) {
        let (mut run, others): (Vec<_>, Vec<_>) =
            cases.into_iter().partition(|c| self.takes_case(&c.name));
        let n = run.len();
        run.extend(others);
        (run, n)
    }

    /// What a check that takes its `method` and `cases` says of them, for
    /// `line` and the weather cases `names` of the project: nothing without
    /// them.
    pub fn taken_notes<'a>(
        &self,
        line: &Line,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(m) = self.method.filter(|m| differs(line, *m)) {
            out.push(format!(
                "every section solved by {}, as the rule file's [check] says (method = \"{}\"), \
                 not each by its own calculation; a rule's own calculation goes before it",
                method_words(m),
                method_name(m)
            ));
        }
        if !self.cases.is_empty() {
            out.push(format!(
                "only these weather cases run, as the rule file's [check] says: {}",
                self.cases.join(", ")
            ));
            let names: Vec<&str> = names.into_iter().collect();
            let gone: Vec<&str> = (self.cases.iter())
                .filter(|c| !names.iter().any(|n| ohl_core::pattern::matches(c, n)))
                .map(String::as_str)
                .collect();
            if !gone.is_empty() {
                out.push(format!(
                    "{MARK}: {}: named under [check] cases in the rule file, and no weather case \
                     has that name: correct the name",
                    gone.join(", ")
                ));
            }
        }
        out
    }

    /// The keys given.
    fn given(&self) -> Vec<(Key, String)> {
        let list = |k, name: &str, v: &[String]| {
            (!v.is_empty()).then(|| (k, format!("{name} ({})", v.join(", "))))
        };
        [
            list(Key::Circuits, "circuits", &self.circuits),
            list(Key::Routes, "routes", &self.routes),
            list(Key::Routes, "alignments", &self.alignments),
            list(Key::Sections, "sections", &self.sections),
            list(Key::Cases, "cases", &self.cases),
            (self.search_distance)
                .map(|d| (Key::SearchDistance, format!("search_distance ({d} m)"))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The keys that limit a check, given and not `taken`, in words (none:
    /// none); not its method, nor its local conditions.
    pub fn rest(&self, taken: &[Key]) -> Option<String> {
        let rest: Vec<String> = (self.given().into_iter())
            .filter(|(k, _)| !taken.contains(k))
            .map(|(_, words)| words)
            .collect();
        (!rest.is_empty()).then(|| rest.join(", "))
    }

    /// What a check that takes `taken` alone says of the rest, each a note
    /// (nothing where the rest changes nothing): what narrows it, for more
    /// is then checked than asked; its method where a section of `line` is
    /// solved by the other one, NOT CHECKED, for the numbers are then not
    /// those asked for (`line` none: not known here).
    pub fn not_taken(&self, line: Option<&Line>, taken: &[Key]) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(rest) = self.rest(taken) {
            out.push(format!(
                "the rule file's [check] {rest}: not taken by this check; it checks more than the \
                 file asks, never less"
            ));
        }
        if let Some(m) = self.method
            && !taken.contains(&Key::Method)
            && line.is_none_or(|l| differs(l, m))
        {
            out.push(format!(
                "{MARK} by {}: the rule file's [check] method = \"{}\" is not taken by this \
                 check. Left out: each section is solved by its own calculation instead, and the \
                 other method can give larger sags or pulls. To be safe: give the sections that \
                 calculation (Section window), or the rule its own where it takes one",
                method_words(m),
                method_name(m)
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Line {
        let at = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/synthetic-line/synthetic-line.ohl.json"
        );
        Line::load(std::path::Path::new(at)).unwrap()
    }

    #[test]
    fn its_sections_are_all_of_what_it_names() {
        let line = example();
        let of = |c: CheckScope| c.sections_of(&line).map(|s| s.map(|s| s.len()));
        let s = |x: &str| vec![x.to_owned()];
        assert_eq!(of(CheckScope::default()), Ok(None));
        let c = CheckScope {
            circuits: s("Example 1"),
            ..CheckScope::default()
        };
        assert_eq!(of(c.clone()), Ok(Some(2)));
        let one = CheckScope {
            sections: s("S2"),
            ..c.clone()
        };
        assert_eq!(of(one), Ok(Some(1)));
        // Nothing left, and what the line does not have, are errors.
        for bad in [
            CheckScope {
                sections: s("S3"),
                ..c.clone()
            },
            CheckScope {
                sections: s("S9"),
                ..c
            },
            CheckScope {
                routes: s("no such route"),
                ..CheckScope::default()
            },
        ] {
            assert!(of(bad).is_err());
        }
    }

    #[test]
    fn its_method_is_taken_or_said() {
        let line = example();
        let own = line.sections[0].calculation;
        let other = [Method::Rs, Method::Fe]
            .into_iter()
            .find(|m| Calculation::of(own.condition(), *m) != own)
            .unwrap();
        let same = [Method::Rs, Method::Fe]
            .into_iter()
            .find(|m| *m != other)
            .unwrap();
        let of = |m| CheckScope {
            method: Some(m),
            ..CheckScope::default()
        };
        assert!(matches!(line_by(&line, Some(same)), Cow::Borrowed(_)));
        let by = line_by(&line, Some(other));
        assert!((by.sections.iter()).all(|s| s.calculation != own));
        assert!(of(same).not_taken(Some(&line), &[]).is_empty());
        assert!(of(other).not_taken(Some(&line), &[Key::Method]).is_empty());
        let said = of(other).not_taken(Some(&line), &[]);
        assert!(said.len() == 1 && said[0].starts_with(MARK), "{said:?}");
        assert_eq!(of(other).taken_notes(&line, []).len(), 1);
        assert!(of(same).taken_notes(&line, []).is_empty());
    }

    #[test]
    fn what_narrows_it_and_is_not_taken_is_said_once() {
        let c = CheckScope {
            circuits: vec!["North".into()],
            cases: vec!["ice*".into()],
            search_distance: Some(30.0),
            ..CheckScope::default()
        };
        let said = c.not_taken(None, &[Key::Circuits]);
        assert_eq!(said.len(), 1);
        assert!(
            said[0].contains("cases (ice*), search_distance (30 m)")
                && !said[0].contains("North")
                && !said[0].contains(MARK),
            "{said:?}"
        );
        assert!(
            CheckScope::default()
                .not_taken(Some(&example()), &[])
                .is_empty()
        );
    }
}
