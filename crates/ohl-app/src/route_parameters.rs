// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Parameters per route (roadmap O17, the one country-wide model's C3):
//! Project › Criteria › Parameters per route… gives a route a set of its own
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
/// route worked on (Versions › Working on…), when it carries a set of its own.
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
            "For route {id} (its own parameters: the one route ticked in Versions › Working on…). The line's \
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
                     carry their own: Project › Criteria › Parameters per route…)."
                )
            }
        }
    }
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

/// Project › Criteria › Parameters per route…: each route, whether it takes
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
    crate::menu::window("Parameters per route")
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
                     under each, the worst kept. To edit a route's own: tick it alone in \
                     Versions › Working on…, then Project › Criteria.",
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
            let routes = r.model.object_rows(crate::object_list::Kind::Routes);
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
                                let text = match from {
                                    None => "a copy of the line's".to_owned(),
                                    Some(o) => format!("a copy of route {o}'s"),
                                };
                                let how = crate::object_list::Choose {
                                    current: Some(from.as_deref().unwrap_or("")),
                                    first: &[("", "a copy of the line's")],
                                    ..Default::default()
                                };
                                let (picked, _) = crate::object_list::combo(
                                    ui,
                                    ("copy from", &route.id),
                                    &routes,
                                    text,
                                    None,
                                    how,
                                );
                                if let Some(o) = picked {
                                    // (Its own: it takes the line's now.)
                                    *from = (!o.is_empty() && o != route.id).then_some(o);
                                }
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
