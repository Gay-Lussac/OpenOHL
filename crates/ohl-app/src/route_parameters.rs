// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Parameters per route (roadmap O17, the one country-wide model's C3):
//! Line › Criteria › Parameters per route… gives a route a set of its own
//! — a copy of the line's or of another route's, chosen (decided
//! 2026-12-10: none copied silently) — or takes it back to the line's;
//! the Criteria windows edit the set of the route worked on (View ›
//! Working on one route that carries its own), else the line's.

use eframe::egui;
use ohl_line::parameters::Parameters;
use ohl_session::Command;

use crate::app::Ready;
use crate::model::Model;

/// The route whose own parameters the Criteria windows edit: the one
/// route worked on (View › Working on), when it carries a set of its own.
pub fn edited_route(model: &Model) -> Option<String> {
    let id = model.one_work_route()?;
    let line = model.stored_line().unwrap_or(&model.line);
    line.routes
        .iter()
        .find(|r| r.id == id && r.parameters.is_some())
        .map(|r| r.id.clone())
}

/// The parameters the Criteria windows show: the edited route's
/// ([`edited_route`]), else the line's.
pub fn current(model: &Model) -> Parameters {
    let line = model.stored_line().unwrap_or(&model.line);
    match edited_route(model) {
        Some(id) => line.route_parameters(&id),
        None => line.parameters(),
    }
}

/// The command giving the edited route ([`edited_route`]) its set changed
/// by `change`; none when the line's are edited (the windows' own line
/// commands then).
pub fn route_command(
    model: &Model,
    change: impl FnOnce(&mut Parameters),
) -> Option<Result<Command, String>> {
    let id = edited_route(model)?;
    Some(model.editing.as_ref().map_err(Clone::clone).and_then(|e| {
        let mut p = e.session.line().route_parameters(&id);
        change(&mut p);
        e.session
            .route_parameters_command(&id, Some(p))
            .map_err(|e| e.to_string())
    }))
}

/// What a Criteria window edits, in words (its first line).
pub fn for_words(model: &Model) -> String {
    match edited_route(model) {
        Some(id) => format!(
            "For route {id} (its own parameters; View › Working on that route). The line's \
             are edited when working on every route."
        ),
        None => {
            let own = model
                .line
                .routes
                .iter()
                .filter(|r| r.parameters.is_some())
                .count();
            if own == 0 {
                "For the line (every route).".to_owned()
            } else {
                format!(
                    "For the line: every route without parameters of its own ({own} route(s) \
                     carry their own: Line › Criteria › Parameters per route…)."
                )
            }
        }
    }
}

/// What a result (`what`: "the structure loads") says of a line whose
/// routes carry parameters of their own: each section under its routes'
/// parameters, how many sets; where sections are on routes of different
/// parameters, that they are taken under their own routes' set only here — NOT
/// ON THE SAFE SIDE, with what is left out, why it can be unsafe and what
/// makes it safe. None: one set for every section.
pub fn several_note(line: &ohl_line::Line, what: &str) -> Option<String> {
    if !line.has_route_parameters() {
        return None;
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return None;
    }
    let several = sets.several();
    let head = format!(
        "Parameters per route: {what} with each section under its routes' parameters ({} sets: \
         {}).",
        sets.sets.len(),
        (0..sets.sets.len())
            .map(|i| sets.words(i))
            .collect::<Vec<_>>()
            .join("; ")
    );
    if several.is_empty() {
        return Some(head);
    }
    let names: Vec<String> = several
        .iter()
        .map(|&k| {
            format!(
                "{} ({}; taken under {})",
                line.sections[k].id,
                sets.of_section[k]
                    .iter()
                    .map(|&i| sets.words(i))
                    .collect::<Vec<_>>()
                    .join(", "),
                sets.words(sets.governing(k))
            )
        })
        .collect();
    Some(format!(
        "{head} NOT ON THE SAFE SIDE: section(s) {} are on routes of different parameters (or \
         solved together with a section of another route's) and are taken here under their own \
         routes' set only — what is left out: the results under the other set(s); why it can be unsafe: \
         another route's parameters (a creep-stretch case, the calculation options, the \
         electrical settings) may give larger sags, tensions or loads there; what makes it safe: \
         the same parameters on those routes (Line › Criteria › Parameters per route), or the \
         wire clearances, which check such sections under each set.",
        names.join(", ")
    ))
}

/// The fields' note on a line whose routes carry electrical settings of
/// their own: the fields take the line's (soil resistivity, earth return,
/// the wires' height in a span) for every span — NOT ON THE SAFE SIDE,
/// said. None: no route's differ.
pub fn electrical_note(line: &ohl_line::Line) -> Option<String> {
    let routes: Vec<&str> = line
        .routes
        .iter()
        .filter(|r| {
            r.parameters
                .as_ref()
                .is_some_and(|p| p.electrical != line.electrical)
        })
        .map(|r| r.id.as_str())
        .collect();
    (!routes.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: route(s) {} carry electrical settings of their own; the \
             field takes the line's for every span — what is left out: those routes' soil \
             resistivity, earth return method and wires' height in a span; why it can be \
             unsafe: they may give a larger field there; what makes it safe: the same electrical \
             settings on those routes as the line's (Line › Criteria › Parameters per route).",
            routes.join(", ")
        )
    })
}

/// The structure loads' envelope over the parameter sets (C3's question
/// 10, the safe side): per set a section may be under but is not drawn
/// with, the set in words, the line preferring it
/// ([`ohl_line::Line::preferring`]) and the structures where a section
/// taken otherwise there hangs — computed again under it, the larger
/// usage kept ([`crate::loads::run`]). None: one set for every section.
pub fn load_variants(
    line: &ohl_line::Line,
) -> Vec<(String, ohl_line::Line, std::collections::BTreeSet<String>)> {
    if !line.has_route_parameters() {
        return Vec::new();
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..sets.sets.len() {
        if !(0..line.sections.len()).any(|k| sets.own[k].contains(&i) && sets.governing(k) != i) {
            continue;
        }
        let variant = line.preferring(&sets, i);
        let theirs = variant.parameter_sets();
        let at: std::collections::BTreeSet<String> = (0..line.sections.len())
            .filter(|&k| theirs.sets[theirs.governing(k)].0 != sets.sets[sets.governing(k)].0)
            .flat_map(|k| ohl_loads::section_structures(line, &line.sections[k].id))
            .collect();
        if !at.is_empty() {
            out.push((sets.words(i), variant, at));
        }
    }
    out
}

/// What the structure loads say of a line whose routes carry parameters
/// of their own: each section under its routes' parameters; the
/// structures computed again under each other set of their sections, the
/// larger usage kept ([`load_variants`]); where several sections on
/// routes of different parameters hang at one structure, that each set is
/// taken for all of them at once — NOT ON THE SAFE SIDE, with what is left
/// out, why it can be unsafe and what makes it safe. None: one set.
pub fn loads_note(line: &ohl_line::Line) -> Option<String> {
    if !line.has_route_parameters() {
        return None;
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return None;
    }
    let head = format!(
        "Parameters per route: the structure loads with each section under its routes' \
         parameters ({} sets: {}).",
        sets.sets.len(),
        (0..sets.sets.len())
            .map(|i| sets.words(i))
            .collect::<Vec<_>>()
            .join("; ")
    );
    let mut again: std::collections::BTreeSet<String> = Default::default();
    for (_, _, at) in load_variants(line) {
        again.extend(at);
    }
    if again.is_empty() {
        return Some(head);
    }
    let list = |v: &[String]| -> String {
        let mut first: Vec<&str> = v.iter().take(10).map(String::as_str).collect();
        if v.len() > 10 {
            first.push("…");
        }
        first.join(", ")
    };
    let again: Vec<String> = again.into_iter().collect();
    let mut out = format!(
        "{head} {} structure(s) where a section on routes of different parameters hangs \
         computed again under each other set of their sections (every such section under \
         it), the larger usage kept with its loads and named in the structure's notes (the \
         safe side): {}.",
        again.len(),
        list(&again)
    );
    // Several sections of several sets at one structure: each set taken
    // for all of them at once.
    let mut several: std::collections::BTreeMap<&str, usize> = Default::default();
    for (k, s) in line.sections.iter().enumerate() {
        if sets.own[k].len() < 2 {
            continue;
        }
        let mut at: Vec<&str> = s.points.iter().map(|p| p.structure.as_str()).collect();
        at.sort_unstable();
        at.dedup();
        for t in at {
            *several.entry(t).or_default() += 1;
        }
    }
    let mixed: Vec<String> = several
        .into_iter()
        .filter(|(_, n)| *n >= 2)
        .map(|(t, _)| t.to_owned())
        .collect();
    if !mixed.is_empty() {
        out.push_str(&format!(
            " NOT ON THE SAFE SIDE: at {} structure(s) several sections on routes of different \
             parameters hang ({}); each set is taken for all of them at once — what is left \
             out: one of them under one route's parameters and another under another's at the \
             same time; why it can be unsafe: their wires may each pull hardest under a \
             different route's parameters, and their loads on the structure add up; what makes \
             it safe: the same parameters on the routes sharing those structures (Line › \
             Criteria › Parameters per route).",
            mixed.len(),
            list(&mixed)
        ));
    }
    Some(out)
}

/// The check windows' own settings among the default values (C3's
/// question 14): the clearances' wind step, vertical band and search
/// margin, the zones' width and depth — the **finest** of the sets of the
/// sections checked (`sections`, by id; none: every section): the
/// smallest wind step and zone depth, the largest band, margin and zone
/// width (conservative). The line's default values with those five
/// replaced, and the words saying where they differ from the line's (none:
/// they do not).
pub fn check_defaults(
    line: &ohl_line::Line,
    sections: Option<&std::collections::BTreeSet<String>>,
) -> (ohl_line::Defaults, Option<String>) {
    let mut d = line.defaults;
    if !line.has_route_parameters() {
        return (d, None);
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return (d, None);
    }
    let mut used: std::collections::BTreeSet<usize> = Default::default();
    for (k, s) in line.sections.iter().enumerate() {
        if sections.is_none_or(|on| on.contains(&s.id)) {
            used.extend(sets.of_section[k].iter().copied());
        }
    }
    // Each field: its value and the set giving it.
    let mut said: Vec<String> = Vec::new();
    type Get = fn(&ohl_line::Defaults) -> f64;
    type Set = fn(&mut ohl_line::Defaults, f64);
    let fields: [(&str, &str, bool, Get, Set); 5] = [
        (
            "the clearances' wind step",
            "Pa",
            false,
            |d| d.clearance_wind_step,
            |d, v| d.clearance_wind_step = v,
        ),
        (
            "the vertical band",
            "m",
            true,
            |d| d.clearance_vertical_band,
            |d, v| d.clearance_vertical_band = v,
        ),
        (
            "the search margin",
            "m",
            true,
            |d| d.clearance_search_margin,
            |d, v| d.clearance_search_margin = v,
        ),
        (
            "the zones' width",
            "m",
            true,
            |d| d.clearance_zone_width,
            |d, v| d.clearance_zone_width = v,
        ),
        (
            "the zones' depth",
            "m",
            false,
            |d| d.clearance_zone_depth,
            |d, v| d.clearance_zone_depth = v,
        ),
    ];
    for (name, unit, largest, get, put) in fields {
        let mut best = (get(&line.defaults), None::<usize>);
        for &i in &used {
            let v = get(&sets.sets[i].0.defaults);
            let finer = if largest { v > best.0 } else { v < best.0 };
            if finer {
                best = (v, Some(i));
            }
        }
        if let (v, Some(i)) = best {
            put(&mut d, v);
            said.push(format!("{name} {v} {unit} ({})", sets.words(i)));
        }
    }
    let note = (!said.is_empty()).then(|| {
        format!(
            "Parameters per route: the window's own settings the finest of the sets of the \
             sections checked (conservative): {}; the line's are {} Pa, {} m, {} m, {} m and \
             {} m.",
            said.join(", "),
            line.defaults.clearance_wind_step,
            line.defaults.clearance_vertical_band,
            line.defaults.clearance_search_margin,
            line.defaults.clearance_zone_width,
            line.defaults.clearance_zone_depth
        )
    });
    (d, note)
}

/// [`check_defaults`] for a check window checking `check`'s wires (its
/// routes and alignments; none: every section).
pub fn window_defaults(
    line: &ohl_line::Line,
    check: &ohl_clearance::CheckScope,
) -> (ohl_line::Defaults, Option<String>) {
    let on = check.wires_on(line).map(|(on, _)| on);
    check_defaults(line, on.as_ref())
}

/// `line` with the check windows' own settings of `d` ([`check_defaults`])
/// on the line and on every route's own set alike (so that the sets its
/// sections take, and their solves, stay as they were: the solve reads
/// none of the five).
pub fn with_check_defaults(line: &ohl_line::Line, d: &ohl_line::Defaults) -> ohl_line::Line {
    let mut line = line.clone();
    let put = |x: &mut ohl_line::Defaults| {
        x.clearance_wind_step = d.clearance_wind_step;
        x.clearance_vertical_band = d.clearance_vertical_band;
        x.clearance_search_margin = d.clearance_search_margin;
        x.clearance_zone_width = d.clearance_zone_width;
        x.clearance_zone_depth = d.clearance_zone_depth;
    };
    put(&mut line.defaults);
    for r in &mut line.routes {
        if let Some(p) = r.parameters.as_mut() {
            put(&mut p.defaults);
        }
    }
    line
}

/// [`for_words`] as the windows show it.
pub fn for_label(ui: &mut egui::Ui, model: &Model) {
    ui.label(egui::RichText::new(for_words(model)).small().strong());
}

/// The window's state: open, and per route the set its copy is taken
/// from (none: the line's).
#[derive(Debug, Default)]
pub struct Window {
    pub open: bool,
    pub copy_from: std::collections::BTreeMap<String, Option<String>>,
}

/// Line › Criteria › Parameters per route…: each route, whether it takes
/// the line's parameters or carries its own (and where they differ from
/// the line's); a route given its own takes a copy of the line's or of a
/// chosen route's; each change one undoable command, its sections solved
/// again.
pub fn window(ctx: &egui::Context, r: &mut Ready) {
    if !r.route_parameters.open {
        return;
    }
    let mut open = true;
    let mut action: Option<(String, Option<Parameters>)> = None;
    let mut said = None;
    let line = r.model.stored_line().unwrap_or(&r.model.line).clone();
    let own = line.parameters();
    egui::Window::new("Parameters per route")
        .open(&mut open)
        .collapsible(false)
        .default_width(620.0)
        .show(ctx, |ui| {
            said = crate::help::guide_button(
                ui,
                "Parameters per route",
                crate::guides::ROUTE_PARAMETERS,
            );
            ui.label(
                egui::RichText::new(
                    "A route carrying its own parameters has its sections solved and checked \
                     under them: Creep-Stretch, the bimetallic conductor model, the calculation \
                     options, the default values and the electrical settings. A route without \
                     takes the line's. A section on routes of different parameters is solved \
                     under each, the worst kept. To edit a route's own: View › Working on that \
                     route, then Line › Criteria.",
                )
                .small()
                .weak(),
            );
            if let Err(why) = r.model.can_edit() {
                crate::menu::error_label(ui, format!("read-only: {why}"));
            }
            ui.separator();
            if line.routes.is_empty() {
                ui.label("The line has no route.");
            }
            let ids: Vec<String> = line.routes.iter().map(|x| x.id.clone()).collect();
            egui::Grid::new("route parameters")
                .striped(true)
                .num_columns(3)
                .show(ui, |ui| {
                    ui.strong("Route");
                    ui.strong("Parameters");
                    ui.strong("");
                    ui.end_row();
                    for route in &line.routes {
                        ui.label(&route.id);
                        match &route.parameters {
                            None => {
                                ui.label("the line's");
                            }
                            Some(p) => {
                                let differ: Vec<&str> = p
                                    .differing(&own)
                                    .into_iter()
                                    .map(Parameters::words)
                                    .collect();
                                ui.label(if differ.is_empty() {
                                    "its own (as the line's)".to_owned()
                                } else {
                                    format!("its own: {} differ", differ.join(", "))
                                });
                            }
                        }
                        ui.horizontal(|ui| {
                            let editable = r.model.can_edit().is_ok();
                            if route.parameters.is_none() {
                                let from = r
                                    .route_parameters
                                    .copy_from
                                    .entry(route.id.clone())
                                    .or_default();
                                egui::ComboBox::from_id_salt(("copy from", &route.id))
                                    .selected_text(match from {
                                        None => "a copy of the line's".to_owned(),
                                        Some(o) => format!("a copy of route {o}'s"),
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(from, None, "a copy of the line's");
                                        for o in ids.iter().filter(|o| **o != route.id) {
                                            ui.selectable_value(
                                                from,
                                                Some(o.clone()),
                                                format!("a copy of route {o}'s"),
                                            );
                                        }
                                    });
                                if ui
                                    .add_enabled(editable, egui::Button::new("Give it its own"))
                                    .clicked()
                                {
                                    let p = match from {
                                        None => own.clone(),
                                        Some(o) => line.route_parameters(o),
                                    };
                                    action = Some((route.id.clone(), Some(p)));
                                }
                            } else if ui
                                .add_enabled(editable, egui::Button::new("Take the line's"))
                                .on_hover_text("Its own parameters dropped: it takes the line's")
                                .clicked()
                            {
                                action = Some((route.id.clone(), None));
                            }
                        });
                        ui.end_row();
                    }
                });
        });
    if let Some((id, p)) = action {
        let what = match &p {
            Some(_) => format!("route {id} given its own parameters"),
            None => format!("route {id} takes the line's parameters"),
        };
        let command = r
            .model
            .editing
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|e| {
                e.session
                    .route_parameters_command(&id, p)
                    .map_err(|e| e.to_string())
            });
        match command {
            Ok(command) => {
                r.perform(crate::edit::Action::Command { what, command });
            }
            Err(why) => r.status = Some((why, true)),
        }
    }
    if said.is_some() {
        r.status = said;
    }
    r.route_parameters.open = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of what the Criteria windows edit.
    #[test]
    fn a_line_without_route_parameters_edits_the_line() {
        let model = crate::tests::synthetic();
        assert_eq!(for_words(&model), "For the line (every route).");
        assert_eq!(edited_route(&model), None);
        assert_eq!(current(&model), model.line.parameters());
    }
}
