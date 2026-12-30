// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **On a large line the display solves what the views show** (decided
//! 2026-12-22). Two steps limit what a weather case ticked in View ›
//! Display weather cases solves:
//!
//! 1. **Versions › Working on…**: what may be solved for the display at
//!    all ([`Model::worked_part`]; every route: the whole line).
//! 2. **The view** within it, when more than [`ABOVE`] sections are worked
//!    on: the sections whose wires are drawn as wires in the 3D view
//!    (nearer than [`crate::lod::OVERVIEW_FROM`], in the frustum) or in the
//!    plan (above [`crate::plan_net::COARSE_BELOW`]), those selected, and
//!    those a profile, a cut, a measurement or Properties shows
//!    ([`Model::ask_for`]).
//!
//! **Exact.** A section is solved as on the whole line, never coarser: on a
//! [`WorkedPart`], the part of the line holding everything its solution
//! reads and every section solved together with it — an assembly or a
//! spacer shared, a jumper whose own pull is put on its clamps. Where that
//! closes over the whole network, the whole network is solved. The results
//! are the whole line's bit for bit (`tests::view_solves`).
//!
//! **Never taken for the whole.** Such a case is not
//! [`ready`](crate::model::Solved::ready) and
//! [`covers`](crate::model::Solved::covers) says what it holds, as for the
//! routes worked on ([`crate::worked_part`]): a check, a report, a sheet or
//! an export solves its own scope whole first; a table shown solves every
//! section worked on ([`Model::ask_every`]). A section no view has shown is
//! drawn from its stringing data and says [`crate::worked_part::NOT_YET`].
//!
//! **Fluid.** What is in view is worked out when the view rests ([`REST`]),
//! or every [`MOVING`] while it moves; the solves run on a thread of their
//! own, the nearest sections first, [`BATCHES`] at a time, so a view left
//! is given up after the batch under way. What is solved is kept, up to
//! [`KEPT`] sections a case and [`CASES_KEPT`] times that in all (some 90 kB
//! each),
//! the longest unseen let go first.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_line::index::Of;
use ohl_line::{JumperEnd, Line};
use ohl_render::Bounds;
use ohl_render::lod::Frustum;

use crate::model::{CasesShown, Model, Scope, Solved, Solving};
use crate::selection::Selection;
use crate::worked_part::{Why, WorkedPart};

/// With more sections than this worked on, the display solves what the
/// views show; with fewer, all of them, as before (some 2 s).
pub const ABOVE: usize = crate::frame_work::SPREAD_ABOVE;

/// Sections a weather case keeps solved for the views at most (those in
/// view, and the longest unseen of the others let go): some 0.4 GB. A view
/// showing more solves its nearest.
pub const KEPT: usize = 4_000;

/// [`KEPT`] where a jumper's own pull may be put on one of them: those are
/// solved from the start whenever more is (their passes start from the
/// last pulls), so fewer are kept.
pub const KEPT_PULLED: usize = 600;

/// The weather cases together keep this many times [`KEPT`] for the views at
/// most, the cases displayed left alone: 12 000 sections, some 1.1 GB.
pub const CASES_KEPT: usize = 3;

/// Sections solved at once: at first (the nearest, seen soonest), then.
pub const BATCHES: [usize; 2] = [300, 1_000];

/// How long the view rests before what it shows is solved.
pub const REST: Duration = Duration::from_millis(200);

/// How often what a moving view shows is looked at.
pub const MOVING: Duration = Duration::from_secs(1);

/// An edit solves its sections again at once up to this many, else in the
/// background.
const EDIT_AT_ONCE: usize = 400;

/// The side of the squares the spans are looked up in, m.
const SQUARE: f64 = 1_000.0;

/// What the views show of the line.
#[derive(Debug, Default)]
pub struct Shown {
    /// Counted up whenever it changes.
    pub serial: u64,
    /// The sections, the nearest first, at most [`KEPT`].
    pub sections: Vec<String>,
    /// How many there are, more than [`KEPT`] or not.
    pub in_view: usize,
}

/// What windows and tools ask to be solved in a frame.
#[derive(Debug, Default)]
struct Asks {
    /// Sections and jumpers.
    ids: BTreeSet<String>,
    /// Every section worked on.
    every: bool,
}

/// What the model keeps of the views' solves.
#[derive(Debug, Default)]
pub struct ViewSolves {
    /// The display solves by the view with more sections than this worked
    /// on; none: never (no window shows the model).
    pub above: Option<usize>,
    /// [`KEPT`] (the tests: fewer).
    pub kept: usize,
    /// What the views show.
    pub shown: Arc<Shown>,
    asks: Mutex<Asks>,
    /// The sections asked for in the last frame.
    asked: Vec<String>,
    /// When each section was last in view, by [`Shown::serial`].
    seen: HashMap<String, u64>,
    /// The cases up to date with the views: for which shown, which
    /// solution.
    up: BTreeMap<usize, (u64, u64)>,
    /// [`Model::view_words`], by what is shown and the solutions.
    words: crate::kept::Kept<WordsKey, Option<String>>,
}

/// What [`Model::view_words`] is made from.
type WordsKey = (u64, u64, usize, Vec<u64>);

impl ViewSolves {
    /// The display solving by the view with more than `above` sections
    /// worked on (none: never).
    pub fn above(above: Option<usize>) -> Self {
        Self {
            above,
            kept: KEPT,
            ..Self::default()
        }
    }

    /// For a copy of the model ([`Model::shared_copy`]).
    pub fn shared_copy(&self) -> Self {
        Self {
            above: self.above,
            kept: self.kept,
            shown: self.shown.clone(),
            ..Self::default()
        }
    }

    fn asks(&self) -> std::sync::MutexGuard<'_, Asks> {
        self.asks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Where the spans of a line are: by squares of the plan, each with the
/// box of its spans and their sections.
#[derive(Debug, Default)]
pub struct Places {
    sections: Vec<String>,
    squares: Vec<(Bounds, Vec<u32>)>,
}

impl Places {
    /// Of `line` (indexed by `index`): one pass over its sections' points.
    pub fn of(line: &Line, index: &ohl_line::index::LineIndex) -> Self {
        let mut squares: HashMap<[i64; 2], (Bounds, Vec<u32>)> = HashMap::new();
        for (n, s) in line.sections.iter().enumerate() {
            let at: Vec<Option<[f64; 3]>> = s
                .points
                .iter()
                .map(|p| index.wire_point(line, p).map(|w| w.position))
                .collect();
            for (a, b) in at.windows(2).filter_map(|w| w[0].zip(w[1])) {
                let square = [0, 1].map(|k| (0.5 * (a[k] + b[k]) / SQUARE).floor() as i64);
                let (bounds, sections) = squares
                    .entry(square)
                    .or_insert((Bounds { min: a, max: a }, Vec::new()));
                for p in [a, b] {
                    for (k, x) in p.into_iter().enumerate() {
                        bounds.min[k] = bounds.min[k].min(x);
                        bounds.max[k] = bounds.max[k].max(x);
                    }
                }
                // (The wire hangs below its ends.)
                let sag = 0.1 * (b[0] - a[0]).hypot(b[1] - a[1]);
                bounds.min[2] = bounds.min[2].min(a[2].min(b[2]) - sag);
                if sections.last() != Some(&(n as u32)) {
                    sections.push(n as u32);
                }
            }
        }
        Self {
            sections: line.sections.iter().map(|s| s.id.clone()).collect(),
            squares: squares.into_values().collect(),
        }
    }

    /// The sections in the squares `distance` gives a distance for, by it.
    fn near(&self, distance: impl Fn(&Bounds) -> Option<f64>, out: &mut HashMap<u32, f64>) {
        for (b, sections) in &self.squares {
            let Some(d) = distance(b) else {
                continue;
            };
            for &n in sections {
                let at = out.entry(n).or_insert(d);
                *at = at.min(d);
            }
        }
    }

    /// The sections with a span drawn as a wire in a 3D view of `frustum`,
    /// nearer than `within`, m.
    pub fn in_3d(&self, frustum: &Frustum, within: f64, out: &mut HashMap<u32, f64>) {
        self.near(
            |b| {
                let d = frustum.distance(b);
                (d < within && frustum.sees(b)).then_some(d)
            },
            out,
        );
    }

    /// The sections with a span drawn as a wire in the plan's window.
    pub fn in_plan(&self, w: &crate::plan_net::Window, out: &mut HashMap<u32, f64>) {
        if w.scale < crate::plan_net::COARSE_BELOW {
            return;
        }
        let middle = [0, 1].map(|k| 0.5 * (w.lo[k] + w.hi[k]));
        self.near(
            |b| {
                (0..2)
                    .all(|k| b.min[k] <= w.hi[k] && b.max[k] >= w.lo[k])
                    .then(|| {
                        let d = [0, 1]
                            .map(|k| (b.min[k] - middle[k]).max(middle[k] - b.max[k]).max(0.0));
                        d[0].hypot(d[1])
                    })
            },
            out,
        );
    }

    /// The ids of `found`, the nearest first.
    pub fn nearest(&self, found: &HashMap<u32, f64>) -> Vec<String> {
        let mut v: Vec<(f64, u32)> = found.iter().map(|(n, d)| (*d, *n)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        v.into_iter()
            .filter_map(|(_, n)| self.sections.get(n as usize).cloned())
            .collect()
    }
}

impl Model {
    /// Whether the display solves what the views show only: more sections
    /// worked on than [`ABOVE`], in the window. (Not with the lines on the
    /// ground drawn from the outermost conductor of every route: they need
    /// every section's wires.)
    pub fn by_view(&self) -> bool {
        let Some(above) = self.view.above else {
            return false;
        };
        self.line.sections.len() > above
            && !self.ground_lines.reads_wires()
            && self.worked_part().is_none_or(|p| p.sections.len() > above)
    }

    /// Why section or jumper `id` has no answer in weather case `k` though
    /// nothing is solving it: its routes are not worked on, or no view has
    /// shown it; none: it has one, or the whole case will be solved.
    pub fn missing(&self, id: &str, k: usize) -> Option<Why> {
        let part = self.worked_part();
        let worked_on = part
            .as_ref()
            .is_none_or(|p| p.sections.contains(id) || p.jumpers.contains(id));
        if worked_on && (k == crate::own_case::OWN_CASE || !self.by_view()) {
            return None;
        }
        if self.solved(k).is_some_and(|c| c.holds(id)) {
            return None;
        }
        Some(if worked_on {
            Why::NotYet
        } else {
            Why::NotWorkedOn
        })
    }

    /// Section or jumper `id` is looked at (its values, a cut through it,
    /// a measurement on it): solved with what the views show, until the
    /// next frame unless asked for again.
    pub fn ask_for(&self, id: &str) {
        let mut asks = self.view.asks();
        if !asks.ids.contains(id) {
            asks.ids.insert(id.to_owned());
        }
    }

    /// A list of every section is shown (a table): every section worked on
    /// is solved, until the next frame unless asked for again.
    pub fn ask_every(&self) {
        self.view.asks().every = true;
    }

    /// The views show `sections` now (the nearest first; the ones not
    /// worked on are left out).
    pub fn view_shows(&mut self, sections: Vec<String>) {
        let part = self.worked_part();
        let mut sections = sections;
        if let Some(p) = &part {
            sections.retain(|id| p.sections.contains(id));
        }
        let in_view = sections.len();
        sections.truncate(self.view.kept);
        if sections == self.view.shown.sections && in_view == self.view.shown.in_view {
            return;
        }
        let serial = crate::model::next_serial();
        for id in &sections {
            match self.view.seen.get_mut(id) {
                Some(at) => *at = serial,
                None => {
                    self.view.seen.insert(id.clone(), serial);
                }
            }
        }
        self.view.shown = Arc::new(Shown {
            serial,
            sections,
            in_view,
        });
    }

    /// The sections of what was asked for since the last frame, and
    /// whether every one was.
    fn asked(&self) -> (Vec<String>, bool) {
        let asks = std::mem::take(&mut *self.view.asks());
        if asks.ids.is_empty() {
            return (Vec::new(), asks.every);
        }
        let index = self.line_index();
        let mut out = Vec::new();
        for id in asks.ids {
            if index.position(Of::Section, &id).is_some() {
                out.push(id);
            } else if let Some(j) = index.jumper(&self.line, &id) {
                out.extend([&j.from, &j.to].into_iter().filter_map(|end| {
                    match end {
                        JumperEnd::Wire(p) => {
                            index.first_section_at(&self.line, &p.structure, p.set)
                        }
                        JumperEnd::Tap { tap } => index.tap_section(&self.line, tap, 0),
                    }
                    .map(|s| s.id.clone())
                }));
            }
        }
        if let Some(p) = self.worked_part() {
            out.retain(|id| p.sections.contains(id));
        }
        (out, asks.every)
    }

    /// Whether weather case `k` holds what the views show.
    pub fn view_up(&self, k: usize) -> bool {
        let Some(c) = self.cases.get(k) else {
            return false;
        };
        self.solved_whole_or_worked(k)
            || self.view.asked.iter().all(|id| c.asked.contains(id))
                && (self.view.up.get(&k) == Some(&(self.view.shown.serial, c.serial))
                    || self
                        .view
                        .shown
                        .sections
                        .iter()
                        .all(|id| c.asked.contains(id)))
    }

    /// Whether weather case `k` is solved whole, or on every route worked
    /// on.
    fn solved_whole_or_worked(&self, k: usize) -> bool {
        self.cases.get(k).is_some_and(|c| {
            c.solved_as_shown() || {
                let part = self.worked_part();
                part.is_some() && c.drawn_for(part.as_deref())
            }
        })
    }

    /// [`Model::want`] on a large line: the sections the views show and
    /// those asked for, not solved yet in the cases `wanted`, one batch at a
    /// time in the background.
    pub(crate) fn want_in_view(&mut self, wanted: &[usize], ctx: &egui::Context) {
        let (asked, every) = self.asked();
        self.view.asked.clone_from(&asked);
        // (Not from a line being dragged: solved when it is let go.)
        if self.previewing {
            return;
        }
        if every {
            for &k in wanted {
                self.solve_worked(k, ctx);
            }
            return;
        }
        if self.solving.iter().any(|s| s.view) {
            return;
        }
        let shown = self.view.shown.clone();
        let mut best: Option<(usize, Vec<String>)> = None;
        for &k in wanted {
            if k >= self.cases.len()
                || self.solving.iter().any(|s| s.case == k)
                || self.solved_whole_or_worked(k)
            {
                continue;
            }
            let c = &self.cases[k];
            let result = self
                .result_case
                .as_ref()
                .filter(|r| r.case == Some(k))
                .map(|r| &r.sections[..])
                .unwrap_or_default();
            let mut missing: Vec<&String> = asked
                .iter()
                .chain(result)
                .filter(|id| !c.asked.contains(*id))
                .collect();
            let at = (shown.serial, c.serial);
            if self.view.up.get(&k) != Some(&at) {
                // (A case only some sections are drawn in: those.)
                let some =
                    self.cases_shown == CasesShown::PerSection && !self.shown_cases.contains(&k);
                let before = missing.len();
                missing.extend(shown.sections.iter().filter(|id| {
                    !c.asked.contains(*id) && (!some || self.section_cases(id, k).contains(&k))
                }));
                if missing.len() == before {
                    self.view.up.insert(k, at);
                }
            }
            if best.as_ref().is_none_or(|b| missing.len() > b.1.len()) && !missing.is_empty() {
                let mut once = BTreeSet::new();
                missing.retain(|id| once.insert(*id));
                best = Some((k, missing.into_iter().cloned().collect()));
            }
        }
        if let Some((k, missing)) = best {
            self.solve_batch(k, missing, ctx);
        }
    }

    /// Solves the first of `missing` in weather case `k` in the background,
    /// with those it holds.
    fn solve_batch(&mut self, k: usize, mut missing: Vec<String>, ctx: &egui::Context) {
        let c = &self.cases[k];
        let first = c.asked.is_empty();
        missing.truncate(BATCHES[usize::from(!first)]);
        let new = missing.len();
        // Those kept: in view, then the last seen.
        let in_view: BTreeSet<&String> = self.view.shown.sections.iter().collect();
        let mut before: Vec<(bool, u64, &String)> = c
            .asked
            .iter()
            .map(|id| {
                (
                    in_view.contains(id),
                    self.view.seen.get(id).copied().unwrap_or(0),
                    id,
                )
            })
            .collect();
        before.sort_unstable_by(|a, b| b.cmp(a));
        let kept_in_view = before.iter().filter(|b| b.0).count();
        if new + before.len() > self.view.kept {
            // (Well under it, not let go at every step.)
            before.truncate(
                (self.view.kept * 3 / 4)
                    .saturating_sub(new)
                    .max(kept_in_view),
            );
        }
        let mut order = missing;
        order.extend(before.into_iter().map(|b| b.2.clone()));
        let must = new + kept_in_view;
        let (library, case, start) = (self.library.clone(), c.case.clone(), c.start());
        let copy = self.shared_copy();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        crate::off_thread::spawn("a case solved for the view", None, move || {
            let (part, asked) =
                copy.view_part(&order, must, start.as_ref().map(|(_, covers)| &**covers));
            // (The line not held while solving: an edit would copy it.)
            let line = part.is_none().then(|| copy.line.clone());
            drop(copy);
            let on = match (&line, &part) {
                (Some(l), _) => l,
                (None, Some(p)) => &p.line,
                (None, None) => return,
            };
            let mut s = Solved::on_part(on, &library, case, part.clone(), start);
            s.asked = Arc::new(asked);
            let _ = tx.send(s);
            ctx.request_repaint();
        });
        self.solving.push(Solving {
            case: k,
            version: self.line_version,
            whole: false,
            view: true,
            rx,
        });
    }

    /// The part of the line that solves the sections `order` exactly (the
    /// wanted first, `must` of them at least) with the jumpers at them, and
    /// those of them it is for; none: the whole line. `before`: the part it
    /// follows.
    fn view_part(
        &self,
        order: &[String],
        must: usize,
        before: Option<&WorkedPart>,
    ) -> (Option<Arc<WorkedPart>>, BTreeSet<String>) {
        let index = self.line_index();
        let joined = self.kept.worked_joined.get(self.line_version, || {
            Arc::new(crate::worked_part::Joined::of(&self.line, &index))
        });
        let of = |n: usize| {
            let sections: BTreeSet<String> = order[..n].iter().cloned().collect();
            let scope = Scope {
                jumpers: joined.jumpers_at(&self.line, &sections),
                sections: sections.clone(),
                ..Scope::default()
            };
            (
                WorkedPart::of_joined(&self.line, &index, &scope.sections, &scope.jumpers, &joined),
                sections,
            )
        };
        let (mut part, mut sections) = of(order.len());
        let few = KEPT_PULLED.max(must).min(order.len());
        if few < order.len()
            && part.as_ref().is_some_and(|p| {
                (p.pulled || before.is_some_and(|b| b.pulled))
                    && before.is_some_and(|b| b.sections != p.sections)
            })
        {
            (part, sections) = of(few);
        }
        (part.map(Arc::new), sections)
    }

    /// Weather case `k` after an edit of the sections `dirty`: those it
    /// holds for the views solved again on the line as it is now, at once
    /// when they are few, else left to the background; how many were.
    pub(crate) fn edited_in_view(&mut self, k: usize, dirty: &[String]) -> usize {
        let index = self.line_index();
        let there = |id: &String| index.position(Of::Section, id).is_some();
        let worked = self.worked_part();
        let c = &self.cases[k];
        let whole = c.ready;
        let held = |id: &String| whole || c.holds(id);
        let mut order: Vec<String> = Vec::new();
        // The sections edited first: solved with it (one just strung too),
        // when the edit is of a few.
        if dirty.len() <= EDIT_AT_ONCE {
            order.extend(dirty.iter().filter(|id| there(id)).cloned());
        }
        let few = dirty.iter().filter(|id| held(id)).count() <= EDIT_AT_ONCE;
        if whole {
            order.extend(
                self.view
                    .shown
                    .sections
                    .iter()
                    .filter(|id| there(id))
                    .cloned(),
            );
        } else {
            order.extend(c.asked.iter().filter(|id| there(id)).cloned());
        }
        if let Some(p) = &worked {
            order.retain(|id| p.sections.contains(id));
        }
        let mut once = BTreeSet::new();
        order.retain(|id| once.insert(id.clone()));
        let made =
            (few && !order.is_empty() && order.len() <= self.view.kept + EDIT_AT_ONCE).then(|| {
                // (Never fewer than asked: nothing in view stops being solved.)
                self.view_part(&order, order.len(), c.covers.as_deref())
            });
        drop(index);
        let c = &mut self.cases[k];
        match made {
            Some((Some(part), asked)) => {
                let n = c.update_on(&self.line, &self.library, dirty, Some(part));
                c.asked = Arc::new(asked);
                n
            }
            _ => {
                let pending = Solved::pending(c.case.clone());
                crate::off_thread::dropped(std::mem::replace(c, pending.into()));
                0
            }
        }
    }

    /// Weather case `k`, solved for the views, while structure `id` is
    /// dragged: the sections `dirty` through it solved again on the part of
    /// before with the structure where it is now. False: it is not solved
    /// for the views.
    pub(crate) fn moved_in_view(&mut self, k: usize, id: &str, dirty: &[String]) -> bool {
        if !self.by_view() {
            return false;
        }
        if self.cases.get(k).is_some_and(|c| c.ready) {
            self.edited_in_view(k, dirty);
            return true;
        }
        let Some(now) = self.line.structure(id).cloned() else {
            return false;
        };
        let (line, library) = (&self.line, &self.library);
        let Some(c) = self.cases.get_mut(k) else {
            return false;
        };
        // (Taken out, so that the part is not copied when nothing else
        // holds it.)
        if let Some(mut part) = c.covers.take() {
            let p = Arc::make_mut(&mut part);
            p.line.reference_stale("a structure being moved");
            if let Some(s) = p.line.structures.iter_mut().find(|s| s.id == id) {
                *s = now;
            }
            c.covers = Some(part.clone());
            c.update_on(line, library, dirty, Some(part));
        }
        true
    }

    /// Takes a batch solved for the views (`s`, of weather case `k`):
    /// whether it was wanted still.
    pub(crate) fn take_in_view(&mut self, k: usize, mut s: Solved) -> bool {
        if !s.ready && (!self.by_view() || self.solved_whole_or_worked(k)) {
            return false;
        }
        s.inherit(&self.cases[k]);
        crate::off_thread::dropped(std::mem::replace(&mut self.cases[k], s.into()));
        self.let_views_go(k);
        true
    }

    /// The cases solved for the views let go beyond [`CASES_KEPT`] times
    /// [`KEPT`] sections, the longest not displayed first; those displayed,
    /// and `k`, stay.
    fn let_views_go(&mut self, k: usize) {
        let live = self.live_cases();
        let of = |c: &Solved| if c.ready { 0 } else { c.shapes.len() };
        let mut held: usize = self.cases.iter().map(|c| of(c)).sum();
        let mut idle: Vec<(Option<Instant>, usize)> = (0..self.cases.len())
            .filter(|j| *j != k && !live.contains(j) && of(&self.cases[*j]) > 0)
            .map(|j| (self.recently_wanted.get(&j).copied(), j))
            .collect();
        idle.sort_unstable();
        for (_, j) in idle {
            if held <= self.view.kept * CASES_KEPT {
                break;
            }
            held -= of(&self.cases[j]);
            let pending = Solved::pending(self.cases[j].case.clone());
            crate::off_thread::dropped(std::mem::replace(&mut self.cases[j], pending.into()));
        }
    }

    /// What the window says of the weather cases displayed on a large line
    /// (`case`: the one shown): how many sections are solved for the view,
    /// how many the checks solve; none: they are solved whole, or on every
    /// route worked on.
    pub fn view_words(&self, case: usize) -> Option<String> {
        if !self.by_view() {
            return None;
        }
        let cases = self.shown(case);
        let serials = cases
            .iter()
            .filter_map(|k| Some(self.cases.get(*k)?.serial))
            .collect();
        let shown = &self.view.shown;
        let key = (self.line_version, shown.serial, case, serials);
        self.view.words.get(key, || {
            if cases.iter().all(|&k| self.solved_whole_or_worked(k)) {
                return None;
            }
            let checks = match self.worked_part() {
                None => format!("the checks solve all {}", grouped(self.line.sections.len())),
                Some(p) => format!(
                    "the checks solve all {} of the routes worked on",
                    grouped(p.sections.len())
                ),
            };
            if shown.in_view == 0 {
                return Some(format!(
                    "Solved: none in the 3D view or the plan (the wires are too far away to show \
                     their shape); {checks}"
                ));
            }
            let solved = shown
                .sections
                .iter()
                .filter(|id| {
                    cases
                        .iter()
                        .all(|k| self.cases.get(*k).is_some_and(|c| c.holds(id)))
                })
                .count();
            let of = if shown.in_view > shown.sections.len() {
                format!(
                    "{} of the nearest {} of {} sections in view",
                    grouped(solved),
                    grouped(shown.sections.len()),
                    grouped(shown.in_view)
                )
            } else if solved < shown.in_view {
                format!(
                    "{} of {} sections in view",
                    grouped(solved),
                    grouped(shown.in_view)
                )
            } else if solved == 1 {
                "1 section in view".to_owned()
            } else {
                format!("{} sections in view", grouped(solved))
            };
            Some(format!("Solved: {of}; {checks}"))
        })
    }
}

/// `n` with its thousands apart: 31 887.
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// The help of the sentence [`Model::view_words`] in the status bar and
/// under View › Display weather cases.
pub const HELP: &str = "On a large line a displayed weather case is solved where you look: the \
     sections whose wires are drawn as wires in the 3D view (up to 20 km away) or in the plan, \
     what is selected, and what the profile, a cut or a measurement shows, with everything \
     that acts on them. The rest follows when a view gets there; until then a wire is drawn \
     thin, from its stringing data, and says \"not solved yet\". What is solved is exact, the \
     same as on the whole line, and stays solved while you move on (up to 4 000 sections a \
     weather case).\n\nVersions › Working on… limits what may be solved at all. Checks, tables, \
     reports, sheets and exports solve every section they cover, whatever the view shows.";

/// What the views look at, frame by frame: when they rest, what they show
/// is handed to the model ([`Model::view_shows`]).
#[derive(Debug, Default)]
pub struct Look {
    /// What they looked at in the last frame, and since when.
    at: (Vec<u64>, Option<Instant>),
    /// What the model was told for, and when.
    told: (Vec<u64>, Option<Instant>),
    places: Option<Arc<Places>>,
    /// The line's version `places` is of.
    version: Option<u64>,
    making: Option<crate::off_thread::Piece<u64, Places>>,
    /// The sections of what is selected, by it and the line's version.
    selected: Option<(u64, Vec<Selection>, Vec<String>)>,
}

/// What one frame's views show.
#[derive(Debug, Default)]
pub struct Views {
    /// The 3D view's camera and shape, and how far wires are drawn as
    /// wires, m.
    pub three: Option<(ohl_render::Camera, f64, Option<ohl_render::Clip>, f64)>,
    /// The plan's window.
    pub plan: Option<crate::plan_net::Window>,
}

impl Views {
    fn key(&self) -> Vec<u64> {
        let mut key = Vec::new();
        if let Some((c, aspect, clip, within)) = &self.three {
            key.extend(c.target.map(f64::to_bits));
            key.extend([c.distance, c.yaw, c.pitch, c.fov_y, c.exaggeration].map(f64::to_bits));
            key.extend([u64::from(c.ortho), aspect.to_bits(), within.to_bits()]);
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{clip:?}").hash(&mut h);
            key.push(h.finish());
        }
        if let Some(w) = &self.plan {
            key.extend([w.lo[0], w.lo[1], w.hi[0], w.hi[1], w.scale].map(f64::to_bits));
        }
        key
    }
}

impl Look {
    /// Every frame, before the cases are asked for: what `views` and
    /// `selection` show handed to `model` when the views rest, or have
    /// moved for [`MOVING`].
    pub fn frame(
        &mut self,
        model: &mut Model,
        views: &Views,
        selection: &Selection,
        ctx: &egui::Context,
    ) {
        if !model.by_view() {
            return;
        }
        let _s = crate::perf::span("view solves: what is shown");
        self.places(model, ctx);
        let Some(places) = self.places.clone() else {
            return;
        };
        for id in self.selected(model, selection) {
            model.ask_for(&id);
        }
        let mut key = views.key();
        key.push(Arc::as_ptr(&places) as usize as u64);
        key.push(model.worked_part().map_or(0, |p| p.sections.len() as u64));
        let now = Instant::now();
        if self.at.0 != key || self.at.1.is_none() {
            self.at = (key.clone(), Some(now));
        }
        if self.told.0 == key && self.told.1.is_some() {
            return;
        }
        let rested = self.at.1.map_or(Duration::ZERO, |t| now - t);
        let since = self.told.1.map_or(MOVING, |t| now - t);
        if rested < REST && since < MOVING {
            ctx.request_repaint_after(REST - rested);
            return;
        }
        let mut found = HashMap::new();
        if let Some((camera, aspect, clip, within)) = &views.three {
            let frustum = Frustum::new(camera, *aspect).clipped(*clip);
            places.in_3d(&frustum, *within, &mut found);
        }
        if let Some(w) = &views.plan {
            places.in_plan(w, &mut found);
        }
        model.view_shows(places.nearest(&found));
        self.told = (key, Some(now));
    }

    /// Where the spans are, made on a thread of its own when the line
    /// changed; those of before until then.
    fn places(&mut self, model: &Model, ctx: &egui::Context) {
        if self.version == Some(model.line_version) || model.previewing {
            return;
        }
        match self
            .making
            .as_ref()
            .filter(|p| p.key == model.line_version)
            .map(crate::off_thread::Piece::poll)
        {
            Some(None) => {}
            Some(Some(Some(made))) => {
                self.making = None;
                self.version = Some(model.line_version);
                if let Some(before) = self.places.replace(Arc::new(made)) {
                    crate::off_thread::dropped(before);
                }
            }
            Some(Some(None)) | None => {
                let copy = model.shared_copy();
                self.making = Some(crate::off_thread::Piece::start(
                    ctx,
                    model.line_version,
                    move |_| {
                        let index = copy.line_index();
                        Some(Places::of(&copy.line, &index))
                    },
                ));
            }
        }
    }

    /// The sections (and jumpers) of what is selected.
    fn selected(&mut self, model: &Model, selection: &Selection) -> Vec<String> {
        let all: Vec<&Selection> = crate::selection::all_selected(selection, model).collect();
        if let Some((version, of, ids)) = &self.selected
            && *version == model.line_version
            && of.iter().eq(all.iter().copied())
        {
            return ids.clone();
        }
        let ids: BTreeSet<String> = all
            .iter()
            .flat_map(|s| sections_of(&model.line, s))
            .collect();
        let ids: Vec<String> = ids.into_iter().take(KEPT).collect();
        self.selected = Some((
            model.line_version,
            all.into_iter().cloned().collect(),
            ids.clone(),
        ));
        ids
    }
}

/// The sections and jumpers `selection` is of: a wire's or jumper's own, a
/// structure's all its wires' and jumpers'.
pub fn sections_of(line: &Line, selection: &Selection) -> Vec<String> {
    use Selection as S;
    match selection {
        S::Structure(id)
        | S::Attachment { structure: id, .. }
        | S::String { structure: id, .. }
        | S::Point { structure: id, .. } => line
            .sections
            .iter()
            .filter(|s| s.points.iter().any(|p| &p.structure == id))
            .map(|s| s.id.clone())
            .collect(),
        S::Span { section: id, .. }
        | S::SpanPoint { section: id, .. }
        | S::Spread { section: id, .. }
        | S::Jumper(id)
        | S::JumperPoint { jumper: id, .. } => vec![id.clone()],
        S::Spacer(id) => line
            .spacers
            .iter()
            .filter(|x| &x.id == id)
            .flat_map(|x| [x.a.section.clone(), x.b.section.clone()])
            .collect(),
        S::None | S::AlignmentPoint { .. } | S::LidarPoint(_) | S::SurveyPoint(_) => Vec::new(),
    }
}

/// The part of project line `line` shown beside the line worked on, solved
/// for the views as `main` is: the sections `main` holds, and `differ`,
/// those of it that differ; none: the whole of it.
pub(crate) fn other_part(line: &Line, main: &Solved, differ: &[String]) -> Option<Arc<WorkedPart>> {
    let index = ohl_line::index::LineIndex::of(line);
    let joined = crate::worked_part::Joined::of(line, &index);
    let sections: BTreeSet<String> = main
        .asked
        .iter()
        .chain(differ)
        .filter(|id| index.position(Of::Section, id).is_some())
        .cloned()
        .collect();
    let scope = Scope {
        jumpers: joined.jumpers_at(line, &sections),
        sections,
        ..Scope::default()
    };
    WorkedPart::of_joined(line, &index, &scope.sections, &scope.jumpers, &joined).map(Arc::new)
}
