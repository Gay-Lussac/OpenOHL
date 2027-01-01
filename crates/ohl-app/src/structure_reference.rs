// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line's reference state of the structures in OHL-Design (plan of
//! 2026-11-15, phase 5b; decided 2026-11-16; in active development):
//!
//! - **Chosen** in Project › Criteria › Calculation options under the
//!   calculation level ([`ui`]): first **each section's own case** (the
//!   Sections table's display cases, the first of each section; decided
//!   2026-11-29: "i would like to be able to choose the line's own as the
//!   first choice so that if we implemented a thermal caluclation with
//!   weather data corresponding to the survey data, we can show it":
//!   [`ohl_loads::reference::solve_reference_each_section`]; a section
//!   without one refuses the solve, listed), or a weather case, **Solve and keep** (the
//!   case solved at calculation level 3 — 4 when the calculation level
//!   chosen above is full structures — on its own thread,
//!   [`ohl_loads::reference::solve_reference`], then kept with the line by
//!   one undoable command), **Remove** (one command too). Neither solves
//!   a weather case at the click (Decision 2026-11-29): every case is
//!   solved again when it is needed ([`crate::edit`], `Model::sync`).
//! - **Checked** whenever the line comes from the project (an edit, its
//!   undo, a library read again, the project opened: [`check`]), and for
//!   each section's own case with the cases each section takes now
//!   ([`conditions`]: its display cases are saved with the line since
//!   2026-12-06, so changing one is an edit like any other); a state out
//!   of date is never used, and the views and results say so. A structure
//!   dragged makes it out of date until let go. A project of before
//!   2026-12-06 kept the display cases only in that state: written into
//!   the sections once when it opens ([`restore_own_cases`]).
//! - **Drawn**: the structures with a model drawn deflected in the 3D view
//!   (and wherever their bodies are drawn: the sheets) while the state is
//!   in use, the 3D view noting it ([`paint_note`]); their bodies are not
//!   stored — made again on their own thread from the stored forces
//!   ([`frame`]).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;
use ohl_line::Line;
use ohl_line::reference::{ReferenceState, StructureReference};
use ohl_loads::reference::{ReferenceSolve, SectionConditions};
use ohl_structures_fe::drawn::BodyDeflection;
use ohl_weather::WeatherCase;

use crate::job::Job;
use crate::model::Model;
use crate::revision::Asked;

/// Why internal clearances keep the structures as drawn.
pub const INTERNAL_AS_DRAWN: &str = "internal clearances keep the structures and their strings \
    as drawn: the structure body is not deflected in the check";

/// Why the As-built wires window compares with the structures as drawn
/// (its switch unticked).
pub const LIDAR_AS_DRAWN: &str = "As-built wires: compared with the structures as drawn (its \
    switch unticked)";

/// `line`'s reference state checked against the libraries and weather
/// cases given (`types` none: no structure library; the cross-sections
/// read from `sections`); nothing without a reference case.
///
/// Expected cost: [`ohl_loads::reference::fingerprint`] (the types'
/// model files and poles read: some 0.6 s on a real line of 78
/// structures; [`check`] keeps that part between edits).
pub fn check_with(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: Option<&ohl_structures::StructureLibrary>,
    sections: &Path,
    weather: &[WeatherCase],
) {
    check_kept(
        line,
        library,
        types,
        sections,
        weather,
        &mut Default::default(),
        None,
    );
}

/// [`check_with`] with the fingerprint's structures' part kept in `part`
/// ([`ohl_loads::reference::check_reference_kept`]: the same status) and,
/// for each section's own case, the conditions each section takes now
/// (`own`, [`conditions_in`]: its names and the weather cases they name,
/// those made from the display temperatures with them; none: those it was
/// solved in — [`ohl_loads::reference::check_reference_own`]).
pub fn check_kept(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: Option<&ohl_structures::StructureLibrary>,
    sections: &Path,
    weather: &[WeatherCase],
    part: &mut ohl_loads::reference::StructuresPart,
    own: Option<&SectionConditions>,
) {
    if line.reference.is_none() && !line.has_foot_movements() {
        return;
    }
    let empty = ohl_structures::StructureLibrary::default();
    let sections = ohl_sections::SectionLibrary::load(sections).unwrap_or_default();
    ohl_loads::reference::check_reference_own(
        line,
        library,
        types.unwrap_or(&empty),
        &sections,
        own.map_or(weather, |c| &c.weather),
        part,
        own.map(|c| &c.own),
    );
}

/// The conditions each section of `line` takes in the case "Each
/// section's own case (Sections table)" and in the reference state of that
/// name — one function for both (decided 2026-12-06): its first display
/// case among the weather cases `weather`, else still air without ice, its
/// conductor temperature replaced by its display temperature when it has
/// one; a section with neither (or a display case not among them) in the
/// line's case `line_case` (the first case shown for the whole line),
/// listed ([`ohl_loads::reference::section_conditions`]).
pub fn conditions_of(
    line: &Line,
    weather: &[WeatherCase],
    line_case: Option<&WeatherCase>,
) -> SectionConditions {
    ohl_loads::reference::section_conditions(line, weather, line_case)
}

/// [`conditions_of`] of `line` with the model's weather cases and its
/// line's case ([`Model::line_case`]).
pub fn conditions_in(model: &Model, line: &Line) -> SectionConditions {
    let weather: Vec<WeatherCase> = model.cases.iter().map(|c| c.case.clone()).collect();
    let line_case = model
        .line_case()
        .and_then(|k| model.cases.get(k))
        .map(|c| &c.case);
    conditions_of(line, &weather, line_case)
}

/// [`conditions_in`] of the model's own line.
pub fn conditions(model: &Model) -> SectionConditions {
    conditions_in(model, &model.line)
}

/// [`conditions_in`] when `line`'s reference is each section's own case
/// (none otherwise: the check needs no cases of the model).
fn own_for(model: &Model, line: &Line) -> Option<SectionConditions> {
    line.reference
        .as_ref()
        .filter(|r| r.each_section)
        .map(|_| conditions_in(model, line))
}

/// The reference state checked again against the model's line and
/// weather cases as they are (a test changing a case's weather in
/// memory; a line changed in memory without a project): when the state
/// in use changes (out of date, or current again), every weather case is
/// solved again when it is needed, as after Solve and keep (none solved
/// here). Returns whether it changed. An edit of the line (a display case
/// included) checks it by itself.
///
/// Expected cost: the reference check (tens of ms on a long line); none
/// without a reference.
#[cfg(test)]
pub fn recheck(model: &mut Model) -> bool {
    if model.line.reference.is_none() {
        return false;
    }
    let before = model.line.reference_in_use().cloned();
    let weather: Vec<WeatherCase> = model.cases.iter().map(|c| c.case.clone()).collect();
    let own = own_for(model, &model.line);
    let folder = model.sections_folder();
    {
        let mut part =
            crate::model::reference_part_for(&model.kept.reference_part, model.revisions.libraries);
        check_kept(
            &mut model.line,
            &model.library,
            model.types.as_ref().map(|(t, _)| t),
            &folder,
            &weather,
            &mut part.1,
            own.as_ref(),
        );
    }
    if model.line.reference_in_use() == before.as_ref() {
        return false;
    }
    for c in &mut model.cases {
        if c.answered() {
            *c = crate::model::Solved::pending(c.case.clone()).into();
        }
    }
    model.line_version += 1;
    model.edited_at = None;
    true
}

/// A project of before 2026-12-06 kept the sections' display cases only
/// in its reference state of each section's own case (they were not saved
/// with the line): the cases that state was solved in written into the
/// sections without display settings, once, as one logged, undoable
/// command — so nothing set is lost. What was done, in words; none when
/// nothing was to take, or the project is read-only (then nothing is
/// written: the state is still read as it is).
pub fn restore_own_cases(model: &mut Model) -> Option<String> {
    let state = model
        .line
        .reference
        .as_ref()
        .filter(|r| r.each_section)
        .and_then(|r| r.state.as_ref())?;
    let stored = model.stored_line()?;
    let mut puts = Vec::new();
    for (section, name) in &state.sections {
        let Some(s) = stored.sections.iter().find(|s| s.id == *section) else {
            continue;
        };
        if s.has_display() {
            continue;
        }
        let mut s = s.clone();
        s.display_cases = vec![name.clone()];
        puts.push(ohl_session::Command::Put {
            kind: ohl_session::Kind::Section,
            id: s.id.clone(),
            value: serde_json::to_value(&s).ok()?,
            ord: None,
        });
    }
    if puts.is_empty() || model.can_edit().is_err() || model.remote.is_some() {
        return None;
    }
    let n = puts.len();
    let what = format!(
        "display cases of {n} section(s) taken from the kept reference state of each section's \
         own case (saved with the line since 2026-12-06)"
    );
    match model.apply(&what, ohl_session::Command::Batch { commands: puts }) {
        Ok(said) => Some(said),
        Err(e) => Some(format!("{what}: not taken ({e})")),
    }
}

/// [`check_with`] with the model's libraries and weather cases (as
/// shown, as the reference solve takes them), the fingerprint's
/// structures' part kept with the libraries as read
/// ([`Model::reference_part`]; decided 2026-11-29: an edit fingerprints
/// the line, the types' model files and poles read again only when a
/// library is read again or written, or when one of those files has
/// another modified time or length on the disk).
///
/// Expected cost: the line's part of the fingerprint (tens of ms on a
/// long line) and a look at each model file's entry; the first check
/// after the libraries are read or a model file changed, as
/// [`check_with`].
pub fn check(model: &Model, line: &mut Line) {
    let weather: Vec<WeatherCase> = model.cases.iter().map(|c| c.case.clone()).collect();
    let own = own_for(model, line);
    check_kept(
        line,
        &model.library,
        model.types.as_ref().map(|(t, _)| t),
        &model.sections_folder(),
        &weather,
        &mut model.reference_part().1,
        own.as_ref(),
    );
}

/// The key of a state's deflected bodies (another state: made again).
fn key(state: &ReferenceState) -> String {
    format!(
        "{}|{:?}|{}",
        state.case,
        state.fingerprint,
        state.points.len()
    )
}

/// The deflected bodies of a state's flexible structures (by id), and the
/// structures whose body could not be made, with why.
type Deflections = (BTreeMap<String, BodyDeflection>, Vec<String>);

/// A choice of the window's list ([`ReferenceTool::chosen`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Each section in its own case (the Sections table's display cases).
    EachSection,
    /// One weather case (its name).
    Case(String),
}

/// The words of the list's first choice.
pub const EACH_SECTION_CHOICE: &str = "Each section's own case (Sections table)";

/// The window's list, in its order (decided 2026-11-29: each section's own
/// case first), with the words of each: each section's own case, none,
/// then the weather cases `names`.
pub fn choices(names: &[String]) -> Vec<(Option<Choice>, String)> {
    [
        (Some(Choice::EachSection), EACH_SECTION_CHOICE.to_owned()),
        (None, "— none —".to_owned()),
    ]
    .into_iter()
    .chain(
        names
            .iter()
            .map(|n| (Some(Choice::Case(n.clone())), n.clone())),
    )
    .collect()
}

/// What OHL-Design keeps of the reference state: the solve under way, the
/// deflected bodies made for a state, the case chosen in the window.
#[derive(Default)]
pub struct ReferenceTool {
    /// The choice in the window (none: the line's).
    pub chosen: Option<Choice>,
    /// The solve of a reference case.
    pub job: Job<ReferenceSolve>,
    /// The deflected bodies of a state (its key).
    bodies: Option<(String, Arc<Deflections>)>,
    /// Bodies being made for a state (its key).
    making: Option<(String, Receiver<Deflections>)>,
    /// The last solve's message (kept, or why not).
    pub said: Option<(String, bool)>,
}

// (Its answer is kept with the line as it comes, with the state it was
// solved in: nothing of it is shown that could get out of date here, so
// its runs say they are asked nothing.)
impl ReferenceTool {
    /// Starts the solve of case `case` on the model as it is.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context, case: &str) {
        let line = model.line.clone();
        let library = model.library.clone();
        let types = model
            .types
            .as_ref()
            .map(|(t, _)| t.clone())
            .unwrap_or_default();
        let sections = model.section_library().unwrap_or_default();
        let weather: Vec<WeatherCase> = model.cases.iter().map(|c| c.case.clone()).collect();
        let case = case.to_owned();
        let token = self.job.cancel_token();
        self.said = None;
        let asked = Asked::nothing();
        self.job.start_at(ctx, model.revision(), asked, move || {
            ohl_loads::reference::solve_reference(
                &line,
                &library,
                &types,
                &sections,
                &weather,
                &case,
                &ohl_loads::default_budget(),
                None,
                Some(&token),
            )
        });
    }

    /// Starts the solve with each section in its own conditions
    /// ([`conditions`]) on the model as it is — the solve of the case
    /// "Each section's own case (Sections table)" (decided 2026-12-06: the
    /// kept state and the drawn case from one solve): when that case is
    /// solved and current, it is kept as it is, without solving again.
    pub fn start_each(&mut self, model: &Model, ctx: &egui::Context) {
        if let Some(solved) = model.own_solve() {
            let solved = (*solved).clone();
            self.said = None;
            let asked = Asked::nothing();
            self.job
                .start_at(ctx, model.revision(), asked, move || Ok(solved));
            return;
        }
        let line = model.line.clone();
        let library = model.library.clone();
        let types = model
            .types
            .as_ref()
            .map(|(t, _)| t.clone())
            .unwrap_or_default();
        let sections = model.section_library().unwrap_or_default();
        let own = conditions(model);
        let token = self.job.cancel_token();
        self.said = None;
        let asked = Asked::nothing();
        self.job.start_at(ctx, model.revision(), asked, move || {
            ohl_loads::reference::solve_reference_each_section(
                &line,
                &library,
                &types,
                &sections,
                &own.weather,
                &own.own,
                &ohl_loads::default_budget(),
                None,
                Some(&token),
            )
        });
    }
}

/// Every frame: a solve arrived is kept with the line (one command), its
/// bodies with it; the bodies of the state in use made (on their own
/// thread) and drawn, none drawn deflected otherwise.
pub fn frame(r: &mut crate::app::Ready, ctx: &egui::Context) {
    let generation = r.structure_reference.job.generation;
    r.structure_reference.job.poll();
    if r.structure_reference.job.generation != generation {
        match r.structure_reference.job.result.take() {
            Some(Ok(solved)) => {
                // The case "Each section's own case" drawn from the same
                // solve (one set of conditions, one solver).
                if solved.state.each_section() {
                    r.model.own_from_reference(&solved);
                    r.refresh_views();
                }
                let k = key(&solved.state);
                let state = solved.state.clone();
                r.structure_reference.bodies = Some((
                    k,
                    Arc::new((solved.bodies.clone(), solved.bodies_failed.clone())),
                ));
                let mut reference = if state.each_section() {
                    StructureReference::each_section()
                } else {
                    StructureReference::new(&state.case)
                };
                let words = format!(
                    "structures solved in {} at calculation level {} in {:.1} s ({} passes), \
                     kept as the line's reference state",
                    state.named(),
                    state.level,
                    state.seconds,
                    state.passes
                );
                reference.state = Some(state);
                let command = r
                    .model
                    .editing
                    .as_ref()
                    .map(|e| e.session.reference_command(Some(reference)));
                match command {
                    Ok(command) => {
                        r.perform(crate::edit::Action::Command {
                            what: "reference state of the structures".into(),
                            command,
                        });
                        r.structure_reference.said = Some((words, false));
                    }
                    Err(why) => {
                        r.structure_reference.said = Some((format!("read-only: {why}"), true));
                    }
                }
                r.structure_reference.job.result = Some(Ok(solved));
            }
            Some(Err(e)) => {
                r.structure_reference.said = Some((format!("not solved: {e}"), true));
                r.structure_reference.job.result = Some(Err(e));
            }
            None => {}
        }
    }
    let tool = &mut r.structure_reference;
    // Bodies arriving.
    if let Some((k, rx)) = &tool.making {
        match rx.try_recv() {
            Ok(made) => {
                tool.bodies = Some((k.clone(), Arc::new(made)));
                tool.making = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => tool.making = None,
        }
    }
    let wanted = r.model.line.reference_in_use().map(|s| (key(s), s.clone()));
    let drawn = r.model.bodies.placed_count() > 0;
    match wanted {
        None => {
            if drawn {
                r.model.bodies = Arc::new(r.model.bodies.with_placed(BTreeMap::new()));
                r.view3d.dirty.insert(crate::scene::Layer::Structures);
            }
            r.model.reference_drawn = None;
        }
        Some((k, state)) => {
            let have = tool.bodies.as_ref().filter(|(b, _)| *b == k).cloned();
            match have {
                Some((_, made)) => {
                    if r.model.reference_drawn.as_deref() != Some(&k) || !drawn {
                        let versions = r.model.type_versions();
                        let mut placed = BTreeMap::new();
                        for (id, d) in &made.0 {
                            let Some(st) = r.model.line.structure(id) else {
                                continue;
                            };
                            let Some(b) = versions.type_of(st).and_then(|t| {
                                r.model
                                    .bodies
                                    .get_placed(t, st.extension.as_deref(), &st.legs)
                            }) else {
                                continue;
                            };
                            placed.insert(id.clone(), b.deflected(d));
                        }
                        r.model.bodies = Arc::new(r.model.bodies.with_placed(placed));
                        r.model.reference_drawn = Some(k);
                        r.view3d.dirty.insert(crate::scene::Layer::Structures);
                    }
                }
                None if tool.making.as_ref().is_none_or(|(m, _)| *m != k) => {
                    let line = r.model.line.clone();
                    let types = r
                        .model
                        .types
                        .as_ref()
                        .map(|(t, _)| t.clone())
                        .unwrap_or_default();
                    let sections = r.model.section_library().unwrap_or_default();
                    let weather: Vec<WeatherCase> =
                        r.model.cases.iter().map(|c| c.case.clone()).collect();
                    let (tx, rx) = std::sync::mpsc::channel();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let made = ohl_loads::reference::reference_bodies(
                            &line, &types, &sections, &state, &weather,
                        );
                        let _ = tx.send(made);
                        ctx.request_repaint();
                    });
                    tool.making = Some((k, rx));
                }
                None => {}
            }
        }
    }
}

/// The 3D view's note of the reference state (bottom left, in the
/// structures' colour, no box): drawn deflected in case X, or out of
/// date (as drawn); drawn on their measured foot movements (decided
/// 2026-11-16) when those are what is used; none without a reference
/// case or foot movements.
pub fn view_note(model: &Model) -> Option<(String, bool)> {
    let making = if model.reference_drawn.is_none() {
        " — bodies being made"
    } else {
        ""
    };
    let in_use = model.line.reference_in_use();
    let feet = in_use.filter(|s| s.level == ohl_loads::reference::FEET_LEVEL);
    let feet_words = |s: &ohl_line::reference::ReferenceState| {
        format!(
            "structures drawn on their measured foot movements alone (no load){}{making}",
            if s.rigid.is_empty() {
                String::new()
            } else {
                format!(" — NOT taken at {} structure(s)", s.rigid.len())
            }
        )
    };
    let Some(r) = model.line.reference.as_ref() else {
        let s = feet?;
        let mut w = feet_words(s);
        w[..1].make_ascii_uppercase();
        return Some((w, !s.rigid.is_empty()));
    };
    Some(match in_use {
        Some(s) if feet.is_none() => (
            format!(
                "Structures drawn as deflected in {} (calculation level {}){}{making}",
                s.named(),
                s.level,
                if s.fingerprint.feet.is_empty() {
                    ""
                } else {
                    " on their measured foot movements"
                }
            ),
            false,
        ),
        _ => {
            let mut named = r.named();
            named[..1].make_ascii_uppercase();
            let why = match (&r.state, &r.status) {
                (None, _) => format!("{named} not solved"),
                (_, ohl_line::reference::ReferenceStatus::Stale(why)) => {
                    format!("{named} out of date ({why})")
                }
                _ => format!("{named} not in use"),
            };
            match feet {
                Some(s) => (format!("{why}: {}", feet_words(s)), true),
                None => (format!("{why}: structures as drawn"), true),
            }
        }
    })
}

/// What the 3D view says while weather cases are being solved in the
/// background (after a change of the reference state in use every case
/// is solved again when needed, those drawn first): which, and that
/// their wires are drawn once solved; and, in the per-section view, why
/// the case "Each section's own case" was not solved and in which cases the
/// lines beside are drawn; none when there is nothing of it.
pub fn solving_note(model: &Model) -> Option<String> {
    let mut names: Vec<String> = model
        .solving
        .iter()
        .filter_map(|run| model.cases.get(run.case))
        .map(|c| format!("\"{}\"", c.case.name))
        .collect();
    if let Some(t) = model.own.solving_for() {
        // Its first solve: its sections drawn in the cases shown for the
        // whole line meanwhile, said (2026-12-09: nothing was drawn for
        // about a minute on a long line).
        names.push(format!(
            "\"{}\" ({:.0} s; {})",
            crate::own_case::OWN_CASE_NAME,
            t.as_secs_f64(),
            crate::own_case::stand_in_note(model)
                .unwrap_or_else(|| "drawn dashed red as solved before meanwhile".into())
        ));
    }
    // Shown and not solved: said in the view too (2026-12-08: only the
    // Display weather cases window said why, once it was open again).
    let failed = (model.cases_shown == crate::model::CasesShown::PerSection)
        .then_some(model.own.error.as_ref())
        .flatten()
        .map(|e| {
            let drawn = crate::own_case::stand_in_note(model)
                .map_or_else(String::new, |n| format!(" — {n}"));
            format!(
                "\"{}\" not solved: {e}{drawn}",
                crate::own_case::OWN_CASE_NAME
            )
        });
    let solving = (!names.is_empty()).then(|| {
        format!(
            "Being solved: weather case{} {} — the wires drawn once solved",
            if names.len() == 1 { "" } else { "s" },
            names.join(", ")
        )
    });
    let beside = crate::own_case::beside_note(model);
    let said: Vec<String> = solving.into_iter().chain(failed).chain(beside).collect();
    (!said.is_empty()).then(|| said.join("; "))
}

/// Paints [`view_note`] at the bottom left of `rect`, and above it
/// [`solving_note`].
pub fn paint_note(painter: &egui::Painter, rect: egui::Rect, model: &Model) {
    let note = view_note(model);
    if let Some(text) = solving_note(model) {
        let up = if note.is_some() { 26.0 } else { 8.0 };
        painter.text(
            rect.left_bottom() + egui::vec2(8.0, -up),
            egui::Align2::LEFT_BOTTOM,
            text,
            egui::FontId::proportional(12.0),
            egui::Color32::from_rgb(215, 215, 220),
        );
    }
    let Some((text, warn)) = note else {
        return;
    };
    let colour = if warn {
        egui::Color32::from_rgb(255, 190, 60)
    } else {
        egui::Color32::from_rgb(215, 215, 220)
    };
    painter.text(
        rect.left_bottom() + egui::vec2(8.0, -8.0),
        egui::Align2::LEFT_BOTTOM,
        text,
        egui::FontId::proportional(12.0),
        colour,
    );
}

/// The section of the Calculation options window: the reference case,
/// its state, Solve and keep, Remove — each kept by one undoable command.
pub fn ui(ui: &mut egui::Ui, r: &mut crate::app::Ready) {
    ui.horizontal(|ui| {
        ui.strong("Reference state of the structures");
        crate::check_help::question(ui, HELP);
    });
    ui.label(
        "A weather case the structures are solved in once (at calculation level 3, or 4 when \
         Full structures is chosen above) and kept: the structures are then drawn deflected as \
         in it, and every rigid (level 2) solve \
         takes their attachment points as moved there — e.g. the survey day's temperature and \
         wind, to make the model match the LiDAR scan.",
    );
    ui.label(
        egui::RichText::new(TOWERS_FROM_PLANS)
            .small()
            .color(ui.visuals().warn_fg_color),
    );
    let names: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let set = r.model.line.reference.as_ref().map(|x| {
        if x.each_section {
            Choice::EachSection
        } else {
            Choice::Case(x.case.clone())
        }
    });
    let own = conditions(&r.model);
    let n_sections = r.model.line.sections.len();
    let tool = &mut r.structure_reference;
    let mut chosen = tool.chosen.clone().or_else(|| set.clone());
    ui.horizontal(|ui| {
        ui.label("Reference case");
        let text = match &chosen {
            None => "— none —",
            Some(Choice::EachSection) => EACH_SECTION_CHOICE,
            Some(Choice::Case(n)) => n.as_str(),
        };
        egui::ComboBox::from_id_salt("reference-case")
            .selected_text(text)
            .width(280.0)
            .show_ui(ui, |ui| {
                for (choice, words) in choices(&names) {
                    let each = choice == Some(Choice::EachSection);
                    let r = ui.selectable_value(&mut chosen, choice, words);
                    if each {
                        r.on_hover_text(
                            "Each section in its own case: the first of its display cases in \
                             the Sections table — e.g. the weather at the time its part of the \
                             survey was flown",
                        );
                    }
                }
            });
    });
    tool.chosen = chosen.clone();
    let missing: Vec<&str> = r
        .model
        .line
        .sections
        .iter()
        .filter(|s| !own.own.contains_key(&s.id))
        .map(|s| s.id.as_str())
        .collect();
    if chosen == Some(Choice::EachSection) {
        let with_own = n_sections - own.without.len() - own.unknown.len();
        ui.label(
            egui::RichText::new(format!(
                "Sections table: {with_own} of {n_sections} sections have their own conditions \
                 (a display case or a display temperature), {} different case(s).",
                own.different()
            ))
            .small(),
        );
        for note in own.notes() {
            ui.label(egui::RichText::new(note).small().weak());
        }
        let unknown = r.model.display_unknown();
        if !unknown.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new(format!(
                    "Display cases not among the weather cases (nothing put in their place): {}",
                    unknown
                        .iter()
                        .take(10)
                        .map(|(s, n)| format!("{s} \"{n}\""))
                        .collect::<Vec<_>>()
                        .join(", ")
                        + &if unknown.len() > 10 {
                            format!(" and {} more", unknown.len() - 10)
                        } else {
                            String::new()
                        }
                ))
                .small(),
            );
        }
        if !missing.is_empty() {
            let more = missing.len().saturating_sub(10);
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new(format!(
                    "No conditions of their own and no case shown for the line: {}{} — give each a \
                     display case or a display temperature (Sections table); Solve and keep \
                     refuses until then.",
                    missing[..missing.len().min(10)].join(", "),
                    if more > 0 {
                        format!(" and {more} more")
                    } else {
                        String::new()
                    }
                ))
                .small(),
            );
        }
    }
    // What the line has now.
    let note = r.model.line.reference_note();
    let in_use = r.model.line.reference_in_use().cloned();
    match (&note, &in_use) {
        (Some(n), Some(s)) if s.level == ohl_loads::reference::FEET_LEVEL => {
            let mut ids: Vec<&str> = s.points.iter().map(|p| p.structure.as_str()).collect();
            ids.dedup();
            ui.label(
                egui::RichText::new(format!(
                    "In use: the measured foot movements alone — {} points of {} structure(s) \
                     moved (solved without loads, automatically, in {:.2} s). {n}",
                    s.points.len(),
                    ids.len(),
                    s.seconds
                ))
                .small(),
            );
        }
        (Some(_), Some(s)) => {
            let most = ohl_loads::reference::moves_in_structure_axes(&r.model.line, s)
                .into_iter()
                .map(|(st, l, u)| ((u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt(), st, l))
                .fold(None::<(f64, String, String)>, |best, x| match best {
                    Some(b) if b.0 >= x.0 => Some(b),
                    _ => Some(x),
                });
            ui.label(
                egui::RichText::new(format!(
                    "In use: {} at calculation level {}, {} points of {} structures moved{}; {} \
                     structure(s) as drawn (no model, or refused: listed in the results). \
                     Solved in {:.1} s ({} passes) on the computer that solved it.",
                    s.named(),
                    s.level,
                    s.points.len(),
                    {
                        let mut ids: Vec<&str> =
                            s.points.iter().map(|p| p.structure.as_str()).collect();
                        ids.dedup();
                        ids.len()
                    },
                    most.map_or(String::new(), |(d, st, l)| format!(
                        ", the most {:.0} mm at {st} {l}",
                        d * 1e3
                    )),
                    s.rigid.len(),
                    s.seconds,
                    s.passes
                ))
                .small(),
            );
            if let Some((_, made)) = &r.structure_reference.bodies
                && !made.1.is_empty()
            {
                ui.label(
                    egui::RichText::new(format!(
                        "Drawn as drawn (their deflected body not made): {}",
                        made.1.join("; ")
                    ))
                    .small()
                    .weak(),
                );
            }
        }
        (Some(n), None) => {
            ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(n).small());
        }
        (None, _) => {
            ui.label(
                egui::RichText::new("None: the structures as drawn (the default).")
                    .small()
                    .weak(),
            );
        }
    }
    let can_edit = r.model.can_edit().is_ok();
    let running = r.structure_reference.job.running();
    let mut solve = false;
    let mut remove = false;
    let mut stop = false;
    ui.horizontal(|ui| {
        let each_ready = chosen != Some(Choice::EachSection) || missing.is_empty();
        solve = ui
            .add_enabled(
                can_edit && chosen.is_some() && each_ready && !running,
                egui::Button::new("Solve and keep"),
            )
            .on_hover_text(
                "Solve the structures in the chosen case — or each section in its own — at \
                 calculation level 3 (4 when Full structures is chosen above) and keep the \
                 state with the line (one undoable step)",
            )
            .on_disabled_hover_text(if each_ready {
                "Choose a case; editing needed"
            } else {
                "Every section needs its own conditions (Sections table) or a case shown for the line"
            })
            .clicked();
        remove = ui
            .add_enabled(
                can_edit && set.is_some() && !running,
                egui::Button::new("Remove"),
            )
            .on_hover_text("The structures as drawn again (one undoable step)")
            .clicked();
        if running {
            ui.spinner();
            ui.label(format!(
                "solving… {:.0?}",
                r.structure_reference.job.elapsed().unwrap_or_default()
            ));
            stop = ui.button("Stop").clicked();
        }
    });
    if let Some((said, bad)) = &r.structure_reference.said {
        if *bad {
            crate::menu::error_label(ui, said.clone());
        } else {
            ui.label(egui::RichText::new(said).small());
        }
    }
    ui.label(
        egui::RichText::new(format!(
            "Time: once per solve — the structures set up (one condensation per structure) and \
             the case's coupled solve (2–5 line solves; on the example line 0.6 s); each \
             section's own case: the same, with one more substitution per different case for \
             the structures' own wind and ice ({EACH_SECTION_TIME}). Kept, Removed or undone: no \
             weather case is solved at the click — each is solved again when it is needed \
             (the cases drawn in the background, the 3D view saying so; any other when shown, \
             picked or asked for by a check, a table or a report), every later rigid solve as \
             fast as before. {}",
            crate::calc_level::beside(ohl_line::StructuresInSolve::Linear)
        ))
        .small()
        .weak(),
    );
    if stop {
        r.structure_reference.job.stop();
    }
    if solve && let Some(choice) = chosen {
        let ctx = ui.ctx().clone();
        match choice {
            Choice::EachSection => r.structure_reference.start_each(&r.model, &ctx),
            Choice::Case(case) => r.structure_reference.start(&r.model, &ctx, &case),
        }
    }
    if remove {
        let command = r
            .model
            .editing
            .as_ref()
            .map(|e| e.session.reference_command(None));
        if let Ok(command) = command {
            r.structure_reference.chosen = None;
            r.perform(crate::edit::Action::Command {
                what: "reference state of the structures removed".into(),
                command,
            });
        }
    }
}

/// How towers are built (decided 2026-11-16: "the tower should not be
/// initially built from a scan but from plans then adjusted based on the
/// movement of the feet and the lean of the weather case"), shown in the
/// section.
pub const TOWERS_FROM_PLANS: &str = "Model the towers from their design plans, not from \
    scanned positions: their as-built lean comes from the measured movements of their feet \
    (each structure's form: Foot movements) and from the reference case's deflection. Points \
    placed from a scan already contain the lean: with a reference case it would be counted \
    twice.";

/// The measured time of a solve with each section in its own case (said
/// in the section's Time line; measured 2026-11-29 with
/// `tests::lazy_cases::reference_check_timing`, `OHL_REF_EACH`).
pub const EACH_SECTION_TIME: &str = "measured: on the example line, its three sections in \
    three cases, the coupled solve 18 ms against 5 ms in one case, the structures set up as for \
    one case; on a real line of 78 structures and 554 sections in 10 cases 11.5 s against 11.8 s \
    in one case. A display case changed: the state checked at once, at most as an edit's check \
    (about 50 ms on that line)";

/// The (?) help of the section.
const HELP: &str = "The structures solved once in a weather case at calculation level 3 \
    (each structure with a model a linear stiffness at its attachment points, condensed at the \
    stringing state, its own wind and ice of the case in it) — or at level 4 when Full \
    structures is chosen as the calculation level above (from there each structure solved in \
    full: P-Delta, tension-only members and guys; its body drawn on the level-3 stiffness) — \
    and that state kept with the line. A state solved at the other level is out of date. \
    While it is current: the structures are drawn deflected as in it (3D view; the views say \
    so), and every rigid (level 2) solve — the views, the tables, the clearances, the LiDAR \
    comparison — takes each attachment point moved by its displacement there. Every other \
    case keeps that lean, not its own: NOT ON THE SAFE SIDE where a case would lean the \
    structures further (heavier ice, stronger wind) — check those at calculation level 3. \
    Not taken: the structure loads (kept as drawn, rigid: on the safe side), internal \
    clearances (the body is not deflected in the check), calculation level 3 (each case its own \
    deflection). An edit of the line, the wires, the structures or the case's weather makes it \
    out of date: it is then not used (the structures as drawn, said) until solved again. \
    Structures without a model stay as drawn, listed.\n\nEach section's own case (the list's \
    first choice): each section's wires in the first of its display cases (Sections table) — \
    e.g. the weather and conductor temperature at the time its part of the survey was flown — \
    in one coupled solve of the whole line. A structure between sections in different cases \
    takes its own wind and ice of the one of their cases that deflects it most (the larger \
    lean, said in the results). Sections solved together (a shared assembly or spacer) take \
    their first section's case, a jumper solved with its own pull its first end's section's \
    case (said). Every section needs a display case: a section without one refuses the solve \
    (listed), no case is taken in its place. Changing a section's display case, or a case's \
    weather, makes the state out of date (said with which). The display cases are not saved \
    with the project: a line read takes them back from its state.";
