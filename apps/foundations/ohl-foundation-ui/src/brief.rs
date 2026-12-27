// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A run in brief, for a table of many structures: what the panel shows of an
//! answer first, without the answer, which is dropped (the forces of every
//! load case and situation are some MB a structure).

use std::path::{Path, PathBuf};

use ohl_core::budget::CancelToken;
use ohl_document::Document;
use ohl_foundation_calc::giving::{states, states_to_solve};
use ohl_foundation_calc::report::LoadCases;
use ohl_foundation_link::check::Outcome;
use ohl_foundation_link::open::Open;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::library::Named;

use crate::of_line::{Followed, word};
use crate::pages::Which;
use crate::results::Shown;
use crate::times::{Size, Times, about};
use crate::work::{At, Question, answer};

/// What a run came to.
#[derive(Debug, Clone, PartialEq)]
pub struct Brief {
    /// In words, as over the panel's table.
    pub outcome: String,
    /// The slope as a whole in words, where it was asked for, and whether
    /// something is wrong with it: said beside the outcome, always.
    pub slope: Option<(String, bool)>,
    /// By a norm (none: calculated, not checked).
    pub came_to: Option<Outcome>,
    /// The plugin that judged it, with its version and method, in words
    /// (none: calculated, not checked).
    pub judged_by: Option<String>,
    /// The worst (none: nothing gives a usage).
    pub governs: Option<Governs>,
    /// What is to settle, and what is not on the safe side.
    pub open: Open,
}

/// The part that governs.
#[derive(Debug, Clone, PartialEq)]
pub struct Governs {
    /// "foot A (behind, left): 7.3.2 Bearing": where and what.
    pub part: String,
    /// The load case.
    pub case: String,
    /// How much of what is allowed is used; without a norm the load over the
    /// resistance, no factor on either. None: no resistance, or no number.
    pub ratio: Option<f64>,
    /// No resistance at all: beyond any ratio.
    pub no_resistance: bool,
}

impl Brief {
    fn of(s: &Shown) -> Self {
        Self {
            outcome: s.outcome.clone(),
            slope: s.slope.clone(),
            came_to: s.came_to,
            judged_by: (s.answer.checked.as_ref()).map(|c| {
                format!(
                    "{}, plugin {} {}, method {}",
                    c.title, c.plugin, c.version, c.method
                )
            }),
            governs: governs(s).map(|g| Governs {
                part: s.words.of(&g.part),
                case: s.words.of(&g.case),
                ..g
            }),
            open: s.open.clone(),
        }
    }
}

/// The verdict with the largest usage, one not kept before all others; without
/// a norm the foot and the method with the largest ratio.
fn governs(s: &Shown) -> Option<Governs> {
    let size = |g: &Governs| match g.no_resistance {
        true => f64::INFINITY,
        false => g.ratio.unwrap_or(-1.0),
    };
    if let Some(c) = &s.answer.checked {
        let of = |v: &ohl_foundation_link::check::Judged| Governs {
            part: format!("{}: {} {}", v.place, v.clause, v.title),
            case: v.case.clone().unwrap_or_default(),
            ratio: v.usage.filter(|_| !v.no_resistance),
            no_resistance: v.no_resistance,
        };
        // (A clause without a number says nothing of how much is used, but
        // one that is not kept is said before a usage that is.)
        let all = (c.verdicts.iter())
            .filter(|v| v.kept == Some(false) || v.no_resistance || v.usage.is_some())
            .map(|v| (v.kept == Some(false), of(v)));
        return (all.max_by(|(a, x), (b, y)| a.cmp(b).then(size(x).total_cmp(&size(y)))))
            .map(|(_, g)| g);
    }
    (s.answer.results.feet.iter())
        .filter_map(|f| {
            let (m, c) = f.governing?;
            let (m, c) = (&f.methods[m], &f.methods[m].cases[c]);
            Some(Governs {
                part: format!("foot {}: {}", f.foot, m.title),
                case: c.title.clone(),
                ratio: c.ratio.filter(|_| !c.no_resistance),
                no_resistance: c.no_resistance,
            })
        })
        .max_by(|a, b| size(a).total_cmp(&size(b)))
}

/// Answers `q` as a run of the panel does, in brief. None: stopped.
///
/// Expected cost: that of the run ([`Times::seconds`]).
pub fn in_brief(q: Question, cancel: &CancelToken) -> Option<Result<Brief, String>> {
    let at = At::stopped_by(cancel);
    Some(in_brief_and_full(q, cancel, &at, None, None)?.map(|(b, _)| b))
}

/// As [`in_brief`], and with it the report the panel would save with the load
/// cases `full` (none: no report); `at`: where it is; `not_confirmed`: the ground, where nobody
/// confirmed it.
pub fn in_brief_and_full(
    q: Question,
    cancel: &CancelToken,
    at: &At,
    full: Option<LoadCases>,
    not_confirmed: Option<&str>,
) -> Option<Result<(Brief, Option<Document>), String>> {
    let profiles = q.profiles.clone();
    let done = answer(q, cancel, at)?;
    Some(done.map(|a| {
        let s = Shown::new(a);
        let doc = full.map(|cases| s.report(&[], not_confirmed, &profiles, cases));
        (Brief::of(&s), doc)
    }))
}

impl Times {
    /// Seconds a run of a structure of `size` takes once the program has run one, of a foundation tied by
    /// beams (`frame`), checked by a norm (`norm`).
    pub fn seconds(&self, size: Size, frame: bool, norm: bool) -> f64 {
        self.work(size, frame, norm)
    }
}

/// Seconds in words: "about 12 s".
pub fn about_words(seconds: f64) -> String {
    about(seconds)
}

/// How many states of its feet a structure on `feet` feet is solved in, where
/// they give; `moved`: they were measured to have moved.
pub fn states_on(
    foundation: Option<&FoundationType>,
    ground: Option<&GroundProfile>,
    feet: usize,
    moved: bool,
) -> usize {
    let stiffest = ground.is_some_and(|g| g.layers.iter().any(|l| l.stiffness_upper.is_some()));
    let slips = if moved { 3 } else { 1 };
    let all = foundation.map_or_else(
        || states(feet).len(),
        |f| states_to_solve(f, feet, stiffest || feet == 1),
    );
    slips * all
}

/// The files the line means, found for many structures.
#[derive(Default)]
pub struct Meant(Followed);

impl Meant {
    /// The foundation with the id `id` for a structure in the folder `dir`,
    /// or why there is none.
    pub fn foundation(&mut self, dir: &Path, id: &str) -> Result<PathBuf, String> {
        self.find(dir, Which::Foundation, id)
    }

    /// The ground with the id `id`.
    pub fn ground(&mut self, dir: &Path, id: &str) -> Result<PathBuf, String> {
        self.find(dir, Which::Ground, id)
    }

    /// The foundations and the grounds in their folders beside the structures
    /// of `dir`, each that one file alone says it is, by their ids.
    pub fn offered(&mut self, dir: &Path) -> [Vec<Named>; 2] {
        [Which::Foundation, Which::Ground].map(|w| self.0.offered(dir, w))
    }

    fn find(&mut self, dir: &Path, which: Which, id: &str) -> Result<PathBuf, String> {
        (self.0.find(Some(dir), which, id)).map_err(|e| e.words(word(which), id))
    }
}
