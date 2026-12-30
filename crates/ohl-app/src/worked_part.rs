// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What the display solves with routes ticked in Versions › Working on…**
//! (decided 2026-12-16): the sections and jumpers of the routes worked on,
//! on the part of the line holding everything their solution reads — not
//! the whole line. The results on them are the whole line's, bit for bit
//! (`tests::worked_part`); nothing is said of the others.
//!
//! **Which sections are solved exactly**, and what more the part holds:
//! [`ohl_scope::part`], shared with `ohl line` (2026-12-30).
//!
//! **Safe side.** A case solved on a part says so: it is not
//! [`ready`](crate::model::Solved::ready), which stays "the whole line
//! solved", so a check, a report, a sheet or an export that takes a ready
//! case solves the whole line itself first, as for a case not solved yet;
//! and its shapes, jumpers and failures hold the exact sections only, so a
//! section not worked on cannot be read from it. Those are drawn from
//! their stringing data ([`NotCalculated`], a type of its own, which no
//! check takes), labelled [`NOT_CALCULATED`].

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::index::LineIndex;
use ohl_line::{Line, Section, Stringing};
pub use ohl_scope::part::{Joined, WorkedPart, may_pull};

use crate::model::Model;

/// What a section or jumper not solved because its routes are not worked
/// on says wherever it is drawn or listed.
pub const NOT_CALCULATED: &str = "not calculated: not worked on";

/// Where to change it, after [`NOT_CALCULATED`].
pub const HOW_TO_CALCULATE: &str = "tick its route in Versions › Working on…";

/// What a section or jumper the display has not solved yet says: a large
/// line's are solved as the views show them ([`crate::view_solves`]).
pub const NOT_YET: &str = "not solved yet";

/// When it will be, after [`NOT_YET`].
pub const WHEN_SOLVED: &str = "solved when a view shows its wires from near, or when it is \
                               selected; the checks solve every section they cover";

/// Why a section or jumper has no answer in a weather case the display
/// solves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Why {
    /// Its routes are not worked on: never solved by itself.
    #[default]
    NotWorkedOn,
    /// No view has shown its wires yet ([`crate::view_solves`]).
    NotYet,
}

impl Why {
    /// What it is: [`NOT_CALCULATED`] or [`NOT_YET`].
    pub fn what(self) -> &'static str {
        match self {
            Self::NotWorkedOn => NOT_CALCULATED,
            Self::NotYet => NOT_YET,
        }
    }

    /// What makes it solved: [`HOW_TO_CALCULATE`] or [`WHEN_SOLVED`].
    pub fn how(self) -> &'static str {
        match self {
            Self::NotWorkedOn => HOW_TO_CALCULATE,
            Self::NotYet => WHEN_SOLVED,
        }
    }
}

/// A section not solved because its routes are not worked on, or because no
/// view of a large line has shown it yet ([`Why`]), as drawn in its
/// place: from its stringing data, never a solution — a type of its own, so
/// that no check, table, report, sheet or export can take it for one.
#[derive(Debug, Clone, PartialEq)]
pub struct NotCalculated {
    /// The section.
    pub section: String,
    /// Each span's points (a span without both wire points: empty).
    pub spans: Vec<Vec<[f64; 3]>>,
    /// Where the shape comes from, in words.
    pub from: &'static str,
    /// Why it is not solved.
    pub why: Why,
}

/// What the drawn sag comes from.
const FROM_STRINGING: &str = "drawn from its stringing data (in the blocks, at its stringing \
                              temperature, without the jumpers' loads)";
/// No sag known without a solve.
const FROM_CHORDS: &str = "drawn straight between its wire points (its sag needs a calculation)";

/// Points of a drawn parabola's span.
const SEGMENTS: usize = 8;

impl NotCalculated {
    /// What a view says of it.
    pub fn words(&self) -> String {
        format!(
            "{} {} — {}; {}",
            self.section,
            self.why.what(),
            self.from,
            self.why.how()
        )
    }

    /// `section` of `line`, not solved because of `why`, drawn from its
    /// stringing data.
    pub fn of(
        line: &Line,
        index: &LineIndex,
        library: &ohl_cables::Library,
        section: &Section,
        why: Why,
    ) -> Self {
        let at: Vec<Option<[f64; 3]>> = section
            .points
            .iter()
            .map(|p| index.wire_point(line, p).map(|w| w.position))
            .collect();
        let ends: Vec<Option<([f64; 3], [f64; 3])>> =
            at.windows(2).map(|w| w[0].zip(w[1])).collect();
        let lengths: Vec<f64> = ends
            .iter()
            .flatten()
            .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
            .collect();
        let constant = constant_of(&section.stringing, &lengths, || {
            library.get(&section.cable).map(|c| c.weight().si())
        })
        .filter(|c| c.is_finite() && *c > 0.0);
        let spans = ends
            .into_iter()
            .map(|e| match e {
                None => Vec::new(),
                Some((a, b)) => match constant {
                    None => vec![a, b],
                    Some(c) => parabola(a, b, c),
                },
            })
            .collect();
        Self {
            section: section.id.clone(),
            spans,
            from: if constant.is_some() {
                FROM_STRINGING
            } else {
                FROM_CHORDS
            },
            why,
        }
    }
}

/// The catenary constant (H / w, m) `stringing` gives without a solve;
/// none: it needs one. `spans`: the horizontal span lengths, m; `weight`:
/// the bare wire's weight, N/m.
fn constant_of(
    stringing: &Stringing,
    spans: &[f64],
    weight: impl Fn() -> Option<f64>,
) -> Option<f64> {
    match stringing {
        Stringing::Tension {
            horizontal_tension, ..
        } => weight().map(|w| horizontal_tension / w),
        Stringing::CatenaryConstant { constant, .. } => Some(*constant),
        Stringing::Sag { sag, span, .. } => {
            let l2 = match span {
                Some(k) => spans.get(*k)?.powi(2),
                // The ruling span's: ΣL³ / ΣL.
                None => {
                    let sum: f64 = spans.iter().sum();
                    spans.iter().map(|l| l.powi(3)).sum::<f64>() / sum
                }
            };
            Some(l2 / (8.0 * sag))
        }
        Stringing::UnstressedLengths { sagged, .. } => constant_of(sagged.as_ref()?, spans, weight),
    }
}

/// The parabola of catenary constant `c` between `a` and `b`, its sag
/// taken below the chord at each point.
fn parabola(a: [f64; 3], b: [f64; 3], c: f64) -> Vec<[f64; 3]> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    (0..=SEGMENTS)
        .map(|i| {
            let t = i as f64 / SEGMENTS as f64;
            let along = |k: usize| a[k] + (b[k] - a[k]) * t;
            [
                along(0),
                along(1),
                along(2) - l * l * t * (1.0 - t) / (2.0 * c),
            ]
        })
        .collect()
}

/// [`NotCalculated`] by section.
pub type NotCalculatedById = BTreeMap<String, std::sync::Arc<NotCalculated>>;

/// The sections of `line` not among `exact`, drawn from their stringing
/// data, by id (the tests: what [`not_calculated_from`] must give).
#[cfg(test)]
pub fn not_calculated(
    line: &Line,
    index: &LineIndex,
    library: &ohl_cables::Library,
    exact: &BTreeSet<String>,
) -> NotCalculatedById {
    not_calculated_from(line, || index, library, exact, None, |_| Why::NotWorkedOn)
}

/// `not_calculated`, each section taken from `made` where it is there:
/// those drawn for other routes worked on, of the same line and libraries
/// (a section is drawn from its own stringing data and where its
/// structures stand, whatever the routes; 2026-12-18: all drawn again at
/// each change of the routes, 0.5–0.7 s on a country network). The line's
/// index is asked only for a section not there. `why`: why each is not
/// solved.
pub fn not_calculated_from<'i>(
    line: &Line,
    index: impl FnOnce() -> &'i LineIndex,
    library: &ohl_cables::Library,
    exact: &BTreeSet<String>,
    made: Option<&NotCalculatedById>,
    why: impl Fn(&str) -> Why + Sync,
) -> NotCalculatedById {
    /// Fewer sections to draw than this: drawn on one core.
    const FEW: usize = 32;
    let shown: Vec<(&Section, Option<&std::sync::Arc<NotCalculated>>)> = line
        .sections
        .iter()
        .filter(|s| !exact.contains(&s.id))
        .map(|s| {
            let made = made.and_then(|m| m.get(&s.id));
            (s, made.filter(|d| d.why == why(&s.id)))
        })
        .collect();
    // Those not drawn before, drawn side by side on every core (2026-12-19:
    // the sections of the route left, 126 ms on one on a country network),
    // each as on one.
    let todo: Vec<&Section> = shown
        .iter()
        .filter(|(_, d)| d.is_none())
        .map(|(s, _)| *s)
        .collect();
    let mut drawn = if todo.is_empty() {
        Vec::new()
    } else {
        let index = index();
        let draw = |s: &&Section| {
            std::sync::Arc::new(NotCalculated::of(line, index, library, s, why(&s.id)))
        };
        let threads = ohl_core::parallel::count();
        if todo.len() < FEW || threads < 2 {
            todo.iter().map(draw).collect()
        } else {
            ohl_core::parallel::map_by_parts(&todo, todo.len().div_ceil(threads), draw)
        }
    }
    .into_iter();
    shown
        .into_iter()
        .map(|(s, d)| {
            let d = match d {
                Some(d) => d.clone(),
                None => drawn.next().expect("one drawn for each section not there"),
            };
            (s.id.clone(), d)
        })
        .collect()
}

/// Section `id`'s or jumper `id`'s words where a value of it is missing
/// in weather case `k` because its routes are not worked on, or because no
/// view has shown it yet (then it is asked for, [`Model::ask_for`]: what
/// is looked at is solved); none: it is solved there, or will be.
pub fn why_no_value(model: &Model, id: &str, k: usize) -> Option<String> {
    let why = model.missing(id, k)?;
    if why == Why::NotYet {
        model.ask_for(id);
    }
    Some(format!("{} ({})", why.what(), why.how()))
}

#[cfg(test)]
mod drawn_tests {
    use super::*;

    /// The sections not calculated of a country, drawn side by side on
    /// every core (none drawn before, and a few kept from before), are
    /// those drawn one after another, in the same order.
    #[test]
    fn the_sections_drawn_on_every_core_are_those_drawn_on_one() {
        let line = ohl_synth::country(&ohl_synth::Settings {
            pylons: 240,
            extent_scale: 0.15,
            ..Default::default()
        })
        .unwrap()
        .line;
        let library =
            ohl_cables::Library::load(&crate::tests::root().join("libraries/cables")).unwrap();
        let index = LineIndex::of(&line);
        let exact: BTreeSet<String> = line.sections.iter().take(3).map(|s| s.id.clone()).collect();
        let one: Vec<(String, NotCalculated)> = line
            .sections
            .iter()
            .filter(|s| !exact.contains(&s.id))
            .map(|s| {
                (
                    s.id.clone(),
                    NotCalculated::of(&line, &index, &library, s, Why::NotWorkedOn),
                )
            })
            .collect();
        assert!(one.len() > 64, "{}", one.len());
        let same = |made: &NotCalculatedById| {
            assert_eq!(made.len(), one.len());
            for (id, d) in &one {
                assert_eq!(**made.get(id).unwrap(), *d, "{id}");
            }
        };
        let all = not_calculated_from(
            &line,
            || &index,
            &library,
            &exact,
            None,
            |_| Why::NotWorkedOn,
        );
        same(&all);
        // A few kept from before (the very ones), the rest drawn.
        let before: NotCalculatedById = all
            .iter()
            .take(5)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let again = not_calculated_from(
            &line,
            || &index,
            &library,
            &exact,
            Some(&before),
            |_| Why::NotWorkedOn,
        );
        same(&again);
        for (k, v) in &before {
            assert!(std::sync::Arc::ptr_eq(v, &again[k]));
        }
    }
}
