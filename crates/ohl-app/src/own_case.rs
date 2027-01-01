// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The case **"Each section's own case (Sections table)"** in OHL-Design
//! (decided 2026-12-06: "Ok with recommendations, go ahead but i would
//! rather not have the 117 cases just for 1 scan"; in active development):
//!
//! - **Its conditions**: each section's own, from the Sections table
//!   ([`crate::structure_reference::conditions`]: its first display case,
//!   else still air without ice, its conductor temperature replaced by its
//!   display temperature when it has one; a section with neither in the
//!   line's case, listed).
//! - **Solved once** for the whole line, in the background like any case,
//!   by the coupled solve of the reference state of the same name
//!   ([`ohl_loads::reference::solve_reference_each_section`]: the
//!   structures at calculation level 3, or 4 when the line's setting is
//!   full structures — no second solver), its sections and jumpers kept
//!   for drawing ([`OwnCase::solved`]).
//! - **Kept** until a section's display setting or anything the solve
//!   depends on changes: the reference fingerprint of the line, its wires,
//!   its structure types and their models, the conditions' weather and the
//!   calculation level ([`Model::want_own`]). Then solved again when shown;
//!   meanwhile the sections are drawn dashed red as solved before, said.
//!   Until it is first solved (about a minute on a long line), or when
//!   that failed, its sections are drawn in the cases shown for the whole
//!   line ([`Model::own_stand_in`]); the status bar says it is being
//!   solved, for how long, and then in how long and with how many
//!   sections not solved, or why not ([`solving_said`], [`arrived_said`]).
//! - **Drawn** by the per-section view (View › Display weather cases ›
//!   Each section's own case): every section with conditions of its own
//!   from this one solve ([`OWN_CASE`] among a section's cases,
//!   [`Model::solved`]); no display case is asked as a whole-line solve
//!   for it.
//! - **Solve and keep** of the reference "Each section's own case" keeps
//!   this solve when it is current, without solving again
//!   ([`Model::own_solve`]).

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use eframe::egui;
use ohl_line::reference::ReferenceFingerprint;
use ohl_loads::reference::{ReferenceSolve, SectionConditions};
use ohl_weather::WeatherCase;

use crate::model::{Model, Solved};

/// The index the case "Each section's own case (Sections table)" is
/// drawn under among a section's cases ([`Model::section_cases`]): none
/// of the weather cases' ([`Model::solved`] gives it).
pub const OWN_CASE: usize = usize::MAX;

/// Its name, in the lists and the notes.
pub const OWN_CASE_NAME: &str = "Each section's own case (Sections table)";

/// What its solve is made from: the reference fingerprint (line, wires,
/// structures, the conditions' weather) and the calculation level.
type From = (ReferenceFingerprint, u8);

/// What the model is compared at: line version, libraries' revision,
/// number of cases, the line's case.
type Key = (u64, u64, usize, Option<usize>);

/// A solve arriving: what it was made from, the answer.
type Arriving = (From, Receiver<Result<ReferenceSolve, String>>);

/// The case "Each section's own case (Sections table)" of the model.
pub struct OwnCase {
    /// Its solution as drawn: every section and jumper of the one solve
    /// (pending until solved; while solved again, the sections as solved
    /// before drawn dashed red: [`Solved::last_solved`]).
    pub solved: crate::off_thread::Shared<Solved>,
    /// The solve it was drawn from (Solve and keep keeps it when current).
    pub solve: Option<Arc<ReferenceSolve>>,
    /// What that solve was made from.
    from: Option<From>,
    /// What the model was last compared at (line version, libraries'
    /// revision, number of cases, line's case) and whether the solve was
    /// current then.
    checked: Option<(Key, bool)>,
    /// The solve under way.
    job: Option<(Arriving, Instant, ohl_core::budget::CancelToken)>,
    /// The conditions it was last asked with: what the notes list.
    pub conditions: SectionConditions,
    /// Why the last solve failed.
    pub error: Option<String>,
    /// The last solve's time, s (structures set up, coupled solve,
    /// jumpers).
    pub seconds: f64,
}

impl std::fmt::Debug for OwnCase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnCase")
            .field("solved", &self.solve.is_some())
            .field("solving", &self.job.is_some())
            .field("sections", &self.conditions.own.len())
            .field("error", &self.error)
            .field("seconds", &self.seconds)
            .finish()
    }
}

impl OwnCase {
    /// Its solution as drawn, shared, and nothing under way
    /// ([`crate::model::Model::shared_copy`]).
    pub fn shared_copy(&self) -> Self {
        Self {
            solved: self.solved.clone(),
            ..Self::default()
        }
    }
}

impl Default for OwnCase {
    fn default() -> Self {
        Self {
            solved: Solved::pending(own_weather()).into(),
            solve: None,
            from: None,
            checked: None,
            job: None,
            conditions: SectionConditions::default(),
            error: None,
            seconds: 0.0,
        }
    }
}

/// The weather case its solution carries (for its name: each section's
/// own conditions are in the sections' solves).
pub fn own_weather() -> WeatherCase {
    WeatherCase::still(
        OWN_CASE_NAME,
        ohl_core::units::Temperature::from_celsius(15.0),
    )
}

impl OwnCase {
    /// How long it has been solving.
    pub fn solving_for(&self) -> Option<std::time::Duration> {
        self.job.as_ref().map(|(_, t, _)| t.elapsed())
    }
}

impl Model {
    /// The solution drawn under index `k`: weather case `k`'s, or the case
    /// "Each section's own case" for [`OWN_CASE`].
    pub fn solved(&self, k: usize) -> Option<&Solved> {
        if k == OWN_CASE {
            Some(&self.own.solved)
        } else {
            self.cases.get(k).map(|c| &**c)
        }
    }

    /// The name of the case drawn under index `k` (none: "case k").
    pub fn case_name(&self, k: usize) -> String {
        self.solved(k)
            .map_or_else(|| format!("case {k}"), |c| c.case.name.clone())
    }

    /// The weather a section `section` is solved in under index `k`: case
    /// `k`'s, or for [`OWN_CASE`] the section's own conditions.
    pub fn weather_of(&self, k: usize, section: &str) -> Option<WeatherCase> {
        if k != OWN_CASE {
            return self.cases.get(k).map(|c| c.case.clone());
        }
        let c = crate::structure_reference::conditions(self);
        let name = c.own.get(section)?;
        c.weather.into_iter().find(|w| w.name == *name)
    }

    /// Whether the sections of the case "Each section's own case" are
    /// drawn in the cases shown for the whole line instead (as before it
    /// was applied): it is shown and has nothing to draw yet — its first
    /// solve under way (on a real line of 589 sections about a minute,
    /// 2026-12-09: no wire was drawn meanwhile), or failed with no solve
    /// before. Solved again, it is drawn dashed red as solved before
    /// instead. Said in the 3D view ([`stand_in_note`]) and the status bar.
    pub fn own_stand_in(&self) -> bool {
        self.cases_shown == crate::model::CasesShown::PerSection
            && !self.own.solved.ready
            && self.own.solved.last_solved.is_empty()
    }

    /// Whether section `section` is drawn from the case "Each section's
    /// own case" in the per-section view: it has conditions of its own (a
    /// first display case among the weather cases, or a display
    /// temperature alone), kept by the line's version and the number of
    /// cases.
    pub fn has_own_conditions(&self, section: &str) -> bool {
        self.kept
            .own_sections
            .get((self.line_version, self.cases.len()), || {
                let weather: Vec<WeatherCase> = self.cases.iter().map(|c| c.case.clone()).collect();
                Arc::new(
                    self.line
                        .sections
                        .iter()
                        .filter(|s| {
                            matches!(s.own_conditions(&weather), ohl_line::OwnConditions::Case(_))
                        })
                        .map(|s| s.id.clone())
                        .collect(),
                )
            })
            .contains(section)
    }

    /// The case "Each section's own case" solved when it is not, or not
    /// current: compared with what it was solved from whenever the line,
    /// the libraries, the weather cases or the line's case changed (the
    /// fingerprint: tens of ms on a long line), solved again on its own
    /// thread when it differs (one at a time; one under way for other
    /// inputs stopped). Meanwhile the sections are drawn as solved before,
    /// dashed red, said.
    ///
    /// Expected cost: one reference solve with each section in its own
    /// case (the structures set up, the coupled solve, the jumpers): on
    /// the example line about 0.6 s; on a real line of 85 structures and
    /// 589 sections in 117 conditions about 72 s at level 4
    /// (performance.md).
    pub fn want_own(&mut self, ctx: &egui::Context) {
        if self.previewing {
            return;
        }
        let key = (
            self.line_version,
            self.revisions.libraries,
            self.cases.len(),
            self.line_case(),
        );
        if self.own.checked.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let conditions = crate::structure_reference::conditions(self);
        let level = ohl_loads::reference::reference_level(&self.line).number();
        let now = {
            let types = self
                .types
                .as_ref()
                .map(|(t, _)| t.clone())
                .unwrap_or_default();
            let sections = self.section_library().unwrap_or_default();
            let mut part = self.reference_part();
            ohl_loads::reference::fingerprint_each_kept(
                &self.line,
                &self.library,
                &types,
                &sections,
                &conditions.own,
                &conditions.weather,
                &mut part.1,
            )
        };
        self.own.conditions = conditions.clone();
        let now = match now {
            Ok(f) => (f, level),
            Err(e) => {
                self.own.error = Some(e);
                self.own.checked = Some((key, false));
                return;
            }
        };
        let current = self
            .own
            .from
            .as_ref()
            .is_some_and(|(f, l)| *l == now.1 && f.changed(&now.0).is_empty());
        self.own.checked = Some((key, current));
        if current {
            return;
        }
        // Being solved from these inputs already.
        if let Some(((from, _), _, _)) = &self.own.job
            && from.1 == now.1
            && from.0.changed(&now.0).is_empty()
        {
            return;
        }
        if let Some((_, _, token)) = self.own.job.take() {
            token.cancel();
        }
        // Drawn as solved before, dashed red, while solved again.
        if self.own.solved.ready {
            let before =
                std::mem::replace(&mut self.own.solved, Solved::pending(own_weather()).into())
                    .into_inner();
            let mut last = before.last_solved;
            for s in before.shapes {
                last.insert(s.section.clone(), s);
            }
            self.own.solved.unsolved = last
                .keys()
                .map(|id| {
                    (
                        id.clone(),
                        "being solved again (each section's own case)".to_owned(),
                    )
                })
                .collect();
            self.own.solved.last_solved = last;
        }
        self.own.error = None;
        let line = self.line.clone();
        let library = self.library.clone();
        let types = self
            .types
            .as_ref()
            .map(|(t, _)| t.clone())
            .unwrap_or_default();
        let sections = self.section_library().unwrap_or_default();
        let token = ohl_core::budget::CancelToken::new();
        let stop = token.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let solved = ohl_loads::reference::solve_reference_each_section(
                &line,
                &library,
                &types,
                &sections,
                &conditions.weather,
                &conditions.own,
                &ohl_loads::default_budget(),
                None,
                Some(&stop),
            );
            let _ = tx.send(solved);
            ctx.request_repaint();
        });
        self.own.job = Some(((now, rx), Instant::now(), token));
    }

    /// Takes the case "Each section's own case" solved in the background;
    /// whether it arrived.
    pub fn poll_own(&mut self) -> bool {
        let Some(((_, rx), _, _)) = &self.own.job else {
            return false;
        };
        let answer = match rx.try_recv() {
            Ok(a) => a,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                // Its thread ended without an answer (2026-12-08: said
                // nothing before, the window said "solved when shown" and
                // nothing was drawn): said; asked again when the inputs
                // change.
                self.own.job = None;
                self.own.error =
                    Some("the solve stopped without an answer (an internal error)".to_owned());
                return true;
            }
        };
        let ((from, _), _, _) = self.own.job.take().expect("under way");
        match answer {
            Ok(solve) => {
                self.own.seconds = (solve.setup + solve.solve + solve.jumpers_time).as_secs_f64();
                self.own.solved = solved_of(&self.line, &solve).into();
                self.own.solve = Some(Arc::new(solve));
                self.own.from = Some(from);
                self.own.checked = None;
                self.own.error = None;
            }
            Err(e) => {
                self.own.error = Some(e);
                // (Asked again when the inputs change.)
            }
        }
        true
    }

    /// The case "Each section's own case" taken from a reference solve with
    /// each section in its own case (Solve and keep): drawn from it, kept
    /// as current while what it was solved from holds (its state's
    /// fingerprint and level).
    pub fn own_from_reference(&mut self, solve: &ReferenceSolve) {
        if let Some((_, _, token)) = self.own.job.take() {
            token.cancel();
        }
        self.own.seconds = (solve.setup + solve.solve + solve.jumpers_time).as_secs_f64();
        self.own.solved = solved_of(&self.line, solve).into();
        self.own.solve = Some(Arc::new(solve.clone()));
        self.own.from = Some((solve.state.fingerprint.clone(), solve.state.level));
        self.own.checked = None;
        self.own.error = None;
    }

    /// The solve of the case "Each section's own case" when it is solved
    /// and current for the model as it is now ([`Model::want_own`] last
    /// compared it): what Solve and keep keeps without solving again.
    pub fn own_solve(&self) -> Option<Arc<ReferenceSolve>> {
        let key = (
            self.line_version,
            self.revisions.libraries,
            self.cases.len(),
            self.line_case(),
        );
        match &self.own.checked {
            Some((k, true)) if *k == key => self.own.solve.clone(),
            _ => None,
        }
    }
}

/// What View › Display weather cases says under the choice "Each
/// section's own case (Sections table)": the state of its solve as it is
/// (2026-12-08: it said "solved when shown" before Apply and after a solve
/// that never answered, and "solved" for a solve out of date) — not shown
/// yet (Apply), being solved, not solved and why, solved and current
/// (with the sections not solved), out of date, or about to be solved.
pub fn status(model: &Model) -> String {
    let own = &model.own;
    let sections = model.line.sections.len();
    if model.cases_shown != crate::model::CasesShown::PerSection {
        return "not shown yet: Apply shows it, solved then in the background when it is not \
                solved for the line as it is"
            .to_owned();
    }
    if let Some(t) = own.solving_for() {
        return format!(
            "being solved… {:.0} s ({}{})",
            t.as_secs_f64(),
            meanwhile(model),
            // (The towers couple the sections: it has no part.)
            if model.working_on().is_some() {
                "; the whole line, also the routes not worked on"
            } else {
                ""
            }
        );
    }
    if let Some(e) = &own.error {
        return match stand_in_note(model) {
            Some(n) => format!("not solved: {e}; {n}"),
            None => format!("not solved: {e}"),
        };
    }
    if own.solved.ready && model.own_solve().is_some() {
        let failed = own.solved.unsolved.len();
        return format!(
            "solved in {:.1} s; {} different case(s) over {sections} sections{}",
            own.seconds,
            own.conditions.different(),
            if failed == 0 {
                String::new()
            } else {
                format!("; {failed} section(s) not solved, drawn dashed red")
            }
        );
    }
    if own.solved.ready {
        return "solved before, out of date: solved again".to_owned();
    }
    "not solved yet: being started".to_owned()
}

/// The names of the cases its sections are drawn in while it has nothing
/// to draw ([`Model::own_stand_in`]): the cases shown for the whole line,
/// quoted.
pub fn stand_in_names(model: &Model) -> String {
    let case = model.line_case().unwrap_or(0);
    model
        .shown(case)
        .iter()
        .map(|k| format!("\"{}\"", model.case_name(*k)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What is drawn while it has nothing to draw yet ([`Model::own_stand_in`]):
/// "drawn in "everyday" until each section's own case is solved"; none
/// when it is drawn (solved, or as solved before).
pub fn stand_in_note(model: &Model) -> Option<String> {
    model.own_stand_in().then(|| {
        format!(
            "its sections drawn in {} until each section's own case is solved",
            stand_in_names(model)
        )
    })
}

/// What is drawn of the lines shown beside in the per-section view: this case
/// is solved for the line worked on alone, so the sections with conditions of
/// their own are drawn in the cases shown for the whole line there; none where
/// no such section is drawn beside.
pub fn beside_note(model: &Model) -> Option<String> {
    let drawn = |l: &crate::model::OtherLine, id: &String| {
        model.other_lines_whole || l.differs.sections.contains(id)
    };
    let any = model.cases_shown == crate::model::CasesShown::PerSection
        && model.other_lines.iter().any(|l| {
            (l.line.sections.iter()).any(|s| drawn(l, &s.id) && model.has_own_conditions(&s.id))
        });
    any.then(|| {
        format!(
            "Of the lines beside, sections with a case of their own drawn in {}: not comparable \
             with the line worked on, which is drawn in that case",
            stand_in_names(model)
        )
    })
}

/// What is drawn while it is solved: the cases shown for the whole line
/// (its first solve), else its sections dashed red as solved before.
fn meanwhile(model: &Model) -> String {
    stand_in_note(model).unwrap_or_else(|| "meanwhile drawn dashed red as solved before".into())
}

/// What the status bar says while it is solved: its name and running
/// time, and what is drawn meanwhile; none when no solve is under way.
pub fn solving_said(model: &Model) -> Option<String> {
    model.own.solving_for().map(|t| {
        format!(
            "\"{OWN_CASE_NAME}\" {:.0} s ({})",
            t.as_secs_f64(),
            meanwhile(model)
        )
    })
}

/// What the status bar says when its solve arrived ([`Model::poll_own`]):
/// solved in how long, with how many sections not solved; or not solved
/// and why (an error).
pub fn arrived_said(model: &Model) -> (String, bool) {
    let own = &model.own;
    if let Some(e) = &own.error {
        let drawn = stand_in_note(model)
            .unwrap_or_else(|| "its sections drawn dashed red as solved before".into());
        return (
            format!("\"{OWN_CASE_NAME}\" not solved: {e}; {drawn}"),
            true,
        );
    }
    let sections = model.line.sections.len();
    let failed = own.solved.unsolved.len();
    let text = format!(
        "solved: \"{OWN_CASE_NAME}\" in {:.1} s, {} of {sections} sections{}",
        own.seconds,
        sections.saturating_sub(failed),
        if failed == 0 {
            String::new()
        } else {
            format!("; {failed} not solved, drawn dashed red (Properties of a span says why)")
        }
    );
    (text, false)
}

/// The solution drawn of a reference solve with each section in its own
/// case: its sections and jumpers (those failed listed with why).
pub fn solved_of(line: &ohl_line::Line, solve: &ReferenceSolve) -> Solved {
    let mut s = Solved::pending(own_weather());
    for (k, r) in solve.sections.iter().enumerate() {
        let id = line
            .sections
            .get(k)
            .map_or_else(String::new, |x| x.id.clone());
        match r {
            Ok(shape) => s.shapes.push(shape.clone()),
            Err(e) => {
                s.unsolved.push((id.clone(), e.to_string()));
                s.failed.push(format!("{id}: {e}"));
            }
        }
    }
    for (id, r) in &solve.jumpers {
        match ohl_loads::implausible::real_jumper(r.clone()) {
            Ok(j) => s.jumpers.push(j),
            Err(e) => s.failed.push(format!("{id}: {e}")),
        }
    }
    s.bundles = ohl_line::lookups::indexed(line, None, || {
        ohl_line::bundles::BundleLines::new(line, &s.shapes, &s.jumpers)
    });
    s.ready = true;
    s.serial = crate::model::next_serial();
    s
}

/// The (?) help of the case (View › Display weather cases; decided
/// 2026-12-06; every modelling setting explains its effect and its time).
pub const HELP: &str = "Each section's own case (Sections table): one case in which every \
    section takes its own conditions — its first display case; a section with a display \
    temperature but no display case takes still air without ice (standard air) — with its \
    conductor temperature replaced by its display temperature when it has one (e.g. the \
    conductor's temperature at the time its part of the line was scanned). A section with \
    neither is drawn in the line's case (the first case shown for the whole line), listed. \
    Its further display cases are drawn beside it, each a case of its own.\n\nSolved once for \
    the whole line with the structures at the line's calculation level (3, or 4 when Full \
    structures is chosen in Project › Criteria › Calculation options; a rigid line is solved at \
    level 3, as the reference state): the coupled solve of the reference state of the same \
    name, so a structure between a section at 26 °C and one at 33 °C deflects under both. \
    Solved in the background when shown (Apply): until it is first solved its sections are \
    drawn in the cases shown for the whole line, the status bar showing its progress and \
    then its result. Kept until a section's display setting, the line, its wires, its \
    structures or a case's weather changes; while solved again the sections are drawn dashed \
    red as solved before. Time: one structures' setup and one coupled solve — \
    on the example line about 0.6 s, as long as one weather case; on a real line of 85 \
    structures and 589 sections in 117 conditions about 72 s at level 4 (setup 13 s, the \
    coupled solve 58 s): more different conditions add no solve. Solve and keep (Calculation options, reference \"Each \
    section's own case\") keeps this solve when it is current.\n\nA display and scan \
    comparison state, not a design check: no load case or clearance check takes it.";
