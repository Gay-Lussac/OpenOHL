// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How long a run of the vegetation check takes (2026-12-29): the points
//! along the routes chosen counted before it, how far it has got, the time
//! limit that follows from the time estimated, and what is said when it
//! ends before its last point.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_core::budget::CancelToken;
use ohl_io::vegetation_batches::{Ended, PIECE, Pieces, Progress};

use crate::check_ui;
use crate::model::Model;
use crate::off_thread::Piece;

/// The vegetation points checked at a time, the most held: 16 MB (4 million
/// in `ohl lidar vegetation`).
const BATCH: usize = 1 << 20;

/// Exit clause of the solves; the checks of the points have at least as
/// long.
pub const LIMIT: Duration = Duration::from_secs(3600);

/// The checks of the points may take this many times the time estimated.
const TIMES: u32 = 3;

/// The limit stays as it is once this share of the points is checked: the
/// estimate is good enough then, and a run that slows down ends.
const SETTLED: f64 = 0.1;

/// What a test runs with instead.
#[cfg(test)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Tried {
    /// The points checked at a time.
    pub batch: Option<usize>,
    /// The squares the line is gone through by, m.
    pub side: Option<f64>,
    /// Ended once this share is checked: by Stop, or by the time limit.
    pub ends: Option<(f64, bool)>,
}

#[cfg(test)]
thread_local! {
    /// What the runs started from this thread are tried with.
    pub static TRIED: Cell<Tried> = const {
        Cell::new(Tried { batch: None, side: None, ends: None })
    };
}

/// How the points are gone through.
#[derive(Debug, Clone, Copy)]
pub struct How {
    /// The points checked at a time.
    pub batch: usize,
    /// The squares the line is gone through by, m.
    pub side: f64,
    /// (Set by a test only: ended at this share.)
    ends: Option<(f64, bool)>,
}

impl How {
    /// Taken where a run starts.
    pub fn now() -> Self {
        #[cfg(test)]
        {
            let t = TRIED.get();
            Self {
                batch: t.batch.unwrap_or(BATCH),
                side: t.side.unwrap_or(PIECE),
                ends: t.ends,
            }
        }
        #[cfg(not(test))]
        Self {
            batch: BATCH,
            side: PIECE,
            ends: None,
        }
    }

    /// The time the checks of the points may take, by the share done and
    /// the time they took for it: [`TIMES`] times the time estimated, at
    /// least [`LIMIT`].
    pub fn limit(self, cancel: CancelToken) -> impl Fn(f64, Duration) -> Duration {
        let settled = Cell::new(None);
        move |share, spent| {
            if let Some((at, by_stop)) = self.ends
                && share >= at
            {
                if by_stop {
                    cancel.cancel();
                }
                return Duration::ZERO;
            }
            settled.get().unwrap_or_else(|| {
                let limit = ohl_io::vegetation_batches::estimate(share, spent)
                    .map_or(LIMIT, |t| (t * TIMES).max(LIMIT));
                if share >= SETTLED {
                    settled.set(Some(limit));
                }
                limit
            })
        }
    }
}

/// How far a run has got, for its footer.
#[derive(Debug, Default)]
pub struct Going {
    /// When the points began to be gone through.
    began: OnceLock<Instant>,
    /// How far.
    pub points: Progress,
}

impl Going {
    /// The points begin now.
    pub fn begin(&self) {
        let _ = self.began.set(Instant::now());
    }

    /// What the footer says `elapsed` after the start.
    pub fn say(&self, elapsed: Duration) -> check_ui::Progress {
        let s = elapsed.as_secs_f64();
        let Some(began) = self.began.get() else {
            return check_ui::Progress {
                fraction: None,
                text: format!("solving the wires, {s:.0} s"),
            };
        };
        let Some(all) = self.points.estimate() else {
            return check_ui::Progress {
                fraction: None,
                text: format!("checking the first points, {s:.0} s"),
            };
        };
        let left = all.saturating_sub(began.elapsed()).as_secs_f64();
        check_ui::Progress {
            fraction: Some(self.points.share() as f32),
            text: format!(
                "{} points checked, {s:.0} s, about {} left (estimated)",
                rough(self.points.points()),
                check_ui::left_text(left)
            ),
        }
    }
}

/// A number of points: "8 300", "120 thousand", "12.3 million".
pub fn rough(n: u64) -> String {
    match n {
        0..10_000 => n.to_string(),
        10_000..1_000_000 => format!("{} thousand", n / 1000),
        _ => format!("{:.1} million", n as f64 / 1e6),
    }
}

/// How a run ended early, by Stop or by its time limit, and the sections
/// it had not checked whole: nothing of them is in the report (2026-12-29).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Early {
    /// What ended it, in words ("stopped by hand").
    pub why: String,
    /// The share of the points checked, about.
    pub share: f64,
    /// How many sections it was run on.
    pub sections: usize,
    /// Those not checked whole, and how many points were already found too
    /// near each.
    pub not_checked: Vec<(String, u64)>,
}

impl Early {
    /// How the run over `pieces` of `line` that ended as `ended` did, its
    /// `share` checked, is reported (none: every point is checked). An
    /// error: no section is checked whole, so there is nothing to show.
    pub fn of(
        ended: &Ended,
        pieces: &Pieces,
        line: &ohl_line::Line,
        checked: Option<&BTreeSet<String>>,
        share: f64,
    ) -> Result<Option<Self>, String> {
        use ohl_io::vegetation_batches::Early as Why;
        let Some((why, said)) = &ended.early else {
            return Ok(None);
        };
        log::info!("vegetation check ended early: {said}");
        let why = match why {
            Why::Stopped => "stopped by hand".to_owned(),
            Why::Limit(l) => format!(
                "ended by its time limit, {} for the points ({TIMES} times the time estimated, \
                 at least an hour)",
                check_ui::left_text(l.as_secs_f64())
            ),
        };
        // (Those the run was asked for: the others are in no result.)
        let asked = || {
            let ids = line.sections.iter().map(|s| &s.id);
            ids.filter(|id| checked.is_none_or(|c| c.contains(*id)))
        };
        let sections = asked().count();
        let not_checked: Vec<(String, u64)> = asked()
            .filter(|id| !pieces.finished(id, ended.pieces))
            .map(|id| (id.clone(), 0))
            .collect();
        if not_checked.len() == sections {
            return Err(format!(
                "NOT CHECKED: {why} before every point near any one section was checked, so \
                 there is no result. Run it to its end, or work on fewer routes (Versions › \
                 Working on…)"
            ));
        }
        Ok(Some(Self {
            why,
            share,
            sections,
            not_checked,
        }))
    }

    /// "NOT ALL CHECKED: 2 of 5 sections NOT CHECKED".
    pub fn words(&self) -> String {
        ohl_reports::danger_trees::unchecked_words(self.not_checked.len(), self.sections)
    }

    /// The note of the results: what is left out, why that can be unsafe
    /// and what makes it safe.
    pub fn note(&self) -> String {
        const NAMED: usize = 20;
        let names: Vec<&str> = (self.not_checked.iter().take(NAMED))
            .map(|(s, _)| s.as_str())
            .collect();
        let more = match self.not_checked.len().saturating_sub(NAMED) {
            0 => String::new(),
            n => format!(" and {n} more (every one in the table and in the CSV)"),
        };
        format!(
            "{}, {}: {} with about {:.0} % of the points checked. Sections NOT CHECKED: \
             {}{more}. A tree near their wires is not in these results, also not one already \
             found when the run ended. Safe: run the check to its end, or with only the routes \
             of these sections worked on (Versions › Working on…). With every route worked on, \
             ticking sections alone makes a run no shorter.",
            ohl_document::NOT_ALL_CHECKED,
            ohl_document::NOT_SAFE,
            self.why,
            (100.0 * self.share).min(99.0).floor(),
            names.join(", ")
        )
    }
}

/// What the points were counted of.
#[derive(Debug, Clone, PartialEq)]
struct Of {
    line: u64,
    working_on: Option<BTreeSet<String>>,
    points: u64,
    cloud: String,
    scope: check_ui::Scope,
    classes: Vec<u8>,
    search: f64,
}

/// How many vegetation points lie along the sections chosen: counted in
/// the background, by the stored squares, none read.
#[derive(Default)]
pub struct Count {
    counted: Option<(Of, Option<u64>)>,
    counting: Option<Piece<Of, Option<u64>>>,
    /// Whether the last run's points were counted before it.
    ran_counted: bool,
}

impl Count {
    /// The number now: `Err` while it is being counted, `Ok(None)` where
    /// the points are not told without reading them (a COPC file).
    ///
    /// Expected cost: one compare a frame; counting some 20 ms on a thread
    /// of its own, one at a time.
    fn look(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        scope: &check_ui::Scope,
        classes: Vec<u8>,
        search: f64,
    ) -> Result<Option<u64>, ()> {
        let Some(cloud) = model.cloud.clone() else {
            return Ok(None);
        };
        let of = Of {
            line: model.line_version,
            working_on: model.working_on().cloned(),
            points: model.revision().points,
            cloud,
            scope: scope.clone(),
            classes,
            search,
        };
        if let Some(piece) = &self.counting
            && let Some(n) = piece.poll()
        {
            self.counted = Some((piece.key.clone(), n.flatten()));
            self.counting = None;
        }
        if let Some((was, n)) = &self.counted
            && *was == of
        {
            return Ok(*n);
        }
        if self.counting.is_none() {
            // (As the run reads them, [`crate::run_on::RunOn::along`]: with
            // every route worked on along the whole line, whatever is
            // ticked.)
            let some = model.working_on().is_some();
            let keeps = scope.keeps_on(model).filter(|_| some);
            let line = model.line.clone();
            self.counting = Some(Piece::start(ctx, of.clone(), move |_| {
                let mut chords = ohl_lidar::Corridor::chords(&line);
                if let Some(keeps) = keeps {
                    let mut of = line.sections.iter();
                    chords.retain(|_| of.next().is_some_and(|s| keeps.contains(&s.id)));
                }
                let area = ohl_lidar::Corridor::new(&chords, of.search);
                let n = ohl_pointcloud::of_spec::open_whole(&of.cloud)
                    .and_then(|s| s.count_in(&area, &of.classes));
                Some(n.unwrap_or_else(|e| {
                    log::info!("the vegetation points are not counted: {e}");
                    None
                }))
            }));
        }
        Err(())
    }

    /// `plan` (what a run computes, by its spans) with the points it goes
    /// through and the time estimated from the last run's rate; without one
    /// the first points give it.
    #[allow(clippy::too_many_arguments)]
    pub fn plan(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        scope: &check_ui::Scope,
        classes: Vec<u8>,
        search: f64,
        cases: usize,
        rate: impl Fn(usize) -> Option<f64>,
    ) -> check_ui::Plan {
        let mut plan = check_ui::scope_plan(model, scope, cases);
        const FIRST: &str = "the time is estimated once the first points are checked";
        let n = match self.look(ctx, model, scope, classes, search) {
            Ok(n) => n,
            Err(()) => {
                // (As long as the words after it: Run stays in its place.)
                plan.what += ", counting the vegetation points";
                let known = self.ran_counted && rate(1).is_some();
                let time = if known {
                    "estimated once counted, at the last run's rate"
                } else {
                    FIRST
                };
                (plan.units, plan.time) = (0, Some(time.into()));
                return plan;
            }
        };
        if let Some(n) = n {
            plan.what += &format!(", about {} vegetation points", rough(n));
            plan.units = usize::try_from(n).unwrap_or(usize::MAX / 1000).max(1) * cases.max(1);
        }
        let known = (self.ran_counted == n.is_some())
            .then(|| rate(plan.units))
            .flatten();
        plan.time = Some(match known {
            Some(s) => format!(
                "estimated {}, at the last run's rate",
                check_ui::plan_duration(s)
            ),
            None => FIRST.into(),
        });
        plan
    }

    /// A run starts.
    pub fn starts(&mut self) {
        self.ran_counted = matches!(self.counted, Some((_, Some(_))));
    }
}

#[cfg(test)]
#[path = "vegetation_run_tests.rs"]
mod tests;
