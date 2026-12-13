// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Structures › Spot structures: the least-cost structures along a route of the
//! model ([`ohl_spotting`]) on the model's ground, from its structure types
//! and a cost file, computed in the background (cancellable). The proposal
//! is listed and saved as a new line file; the model is not changed.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_core::budget::CancelToken;
use ohl_spotting::route::{RouteOptions, RouteProblem, RouteRun};

use crate::check_help as help;
use crate::model::Model;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE_GROUND;

/// The still-air design condition's name in the window.
const STILL_AIR: &str = "still air at the design temperature";

/// The page and section its **Spot structures: user guide ↗** opens.
pub const HELP: (&str, &str) = ("user-guide/spotting", "in-the-application");

/// The window's numbers, each its own range (decided 2026-12-06, the help
/// review; the user guide gives them): the design tension above 0, kN.
pub const TENSION_RANGE: std::ops::RangeInclusive<f64> = 0.1..=10_000.0;
/// The ground clearance, m (0 and more).
pub const CLEARANCE_RANGE: std::ops::RangeInclusive<f64> = 0.0..=100.0;
/// The step between candidate stations, m (above 0).
pub const STEP_RANGE: std::ops::RangeInclusive<f64> = 0.1..=1_000.0;
/// The longest span, m (0: worked out from the types).
pub const MAX_SPAN_RANGE: std::ops::RangeInclusive<f64> = 0.0..=10_000.0;

type Answer = Result<(RouteProblem, RouteRun, ohl_line::Line), String>;

/// The time limit of a run (500 million states too:
/// [`ohl_spotting::default_budget`]).
const TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(300);

/// The Spot structures window.
pub struct SpotWindow {
    /// Shown.
    pub open: bool,
    route: String,
    cable: String,
    /// Design tension, kN ([`TENSION_RANGE`]).
    pub(crate) tension_kn: f64,
    temperature: f64,
    /// The design condition: a weather case of the model, by name (none:
    /// still air at `temperature`).
    condition: Option<String>,
    /// The model's weather cases whose clearance is kept too, by name.
    pub(crate) cases: Vec<String>,
    /// Whether uplift is checked (on by default: the safe side).
    pub(crate) uplift: bool,
    /// Ground clearance, m ([`CLEARANCE_RANGE`]).
    pub(crate) clearance: f64,
    /// Step between candidate stations, m ([`STEP_RANGE`]).
    pub(crate) step: f64,
    /// Longest span, m (0: from the types; [`MAX_SPAN_RANGE`]).
    pub(crate) max_span: f64,
    /// Structures the user pins: the station as shown along the route, m,
    /// and the type (none: any).
    pub(crate) pins: Vec<(f64, Option<String>)>,
    /// The cost file.
    pub cost_path: Option<PathBuf>,
    /// The clearance rule file whose point rules' targets every span keeps
    /// (obstacles in plan; none: not checked, said).
    pub(crate) rules_path: Option<PathBuf>,
    /// Whether the rule file was chosen (by default once, on opening).
    rules_chosen: bool,
    running: Option<(CancelToken, Receiver<Answer>)>,
    /// The last answer.
    pub result: Option<Answer>,
    status: String,
    /// What the last answer was computed from ([`crate::revision`]).
    stamp: crate::revision::Stamp,
}

impl Default for SpotWindow {
    fn default() -> Self {
        Self {
            open: false,
            route: String::new(),
            cable: String::new(),
            tension_kn: 20.0,
            temperature: 80.0,
            condition: None,
            cases: Vec::new(),
            uplift: true,
            clearance: 7.0,
            step: 10.0,
            max_span: 0.0,
            pins: Vec::new(),
            cost_path: None,
            rules_path: None,
            rules_chosen: false,
            running: None,
            result: None,
            status: String::new(),
            stamp: Default::default(),
        }
    }
}

impl SpotWindow {
    /// Opens the window with the model's first route and cable.
    pub fn open(&mut self, model: &Model) {
        self.open = true;
        let routes = model.line.alignment_views();
        if !routes.iter().any(|r| r.id == self.route) {
            self.route = routes.first().map(|r| r.id.clone()).unwrap_or_default();
        }
        if self.cable.is_empty() {
            self.cable = model
                .line
                .sections
                .first()
                .map(|s| s.cable.clone())
                .unwrap_or_default();
        }
        if self.cost_path.is_none() {
            self.cost_path = model.project_files("costs").into_iter().next();
        }
        // The project's first rule file with point rules (the safe side:
        // the obstacles kept), chosen once.
        if !self.rules_chosen {
            self.rules_chosen = true;
            self.rules_path = point_rule_files(model).into_iter().next();
        }
    }

    /// Whether a run is going.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    fn options(
        &self,
        weather: Option<ohl_weather::WeatherCase>,
        cases: Vec<ohl_weather::WeatherCase>,
        pinned: Vec<ohl_spotting::route::Pin>,
    ) -> RouteOptions {
        RouteOptions {
            route: self.route.clone(),
            cable: self.cable.clone(),
            horizontal_tension: self.tension_kn * 1000.0,
            temperature: self.temperature,
            weather,
            cases,
            uplift: self.uplift,
            clearance: self.clearance,
            step: self.step,
            max_span: (self.max_span > 0.0).then_some(self.max_span),
            min_span: 0.0,
            forbidden: Vec::new(),
            conductors: None,
            pinned,
        }
    }

    /// Runs the optimiser on the model as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        let fail = |m: &str| Some(Err(m.to_owned()));
        let Some(ground) = model.ground.clone() else {
            self.result = fail(
                "no ground: import survey data or a surface first (Project › Terrain › Terrain surfaces (TIN)…)",
            );
            return;
        };
        let Some((types, insulators)) = model.types.clone() else {
            self.result = fail(
                "no structure types: the line uses none (Project › Structures › Structure library)",
            );
            return;
        };
        let Some(cost_path) = self.cost_path.clone() else {
            self.result = fail("choose a cost file (.ohlcost) first");
            return;
        };
        // The design condition and the cases checked: the model's weather
        // cases of those names.
        let case = |name: &str| model.cases.iter().find(|c| c.case.name == name);
        let weather = match &self.condition {
            None => None,
            Some(name) => match case(name) {
                Some(c) => Some(c.case.clone()),
                None => {
                    self.result = Some(Err(format!(
                        "design condition: the model has no weather case {name} (choose another)"
                    )));
                    return;
                }
            },
        };
        let mut cases = Vec::new();
        for name in &self.cases {
            match case(name) {
                Some(c) => cases.push(c.case.clone()),
                None => {
                    self.result = Some(Err(format!(
                        "weather cases checked: the model has no weather case {name} (untick it)"
                    )));
                    return;
                }
            }
        }
        // The pins' stations as shown along the route: the distances
        // (one in a gap of the station equations refused).
        let st = model.line.stationing_of(&self.route);
        let mut pinned = Vec::new();
        for (shown, kind) in &self.pins {
            match st.typed(*shown) {
                Ok(station) => pinned.push(ohl_spotting::route::Pin {
                    station,
                    structure_type: kind.clone(),
                }),
                Err(e) => {
                    self.result = Some(Err(format!("pinned structure at {shown:.1} m: {e}")));
                    return;
                }
            }
        }
        let line = model.line.clone();
        let cables = model.library.clone();
        let options = self.options(weather, cases, pinned);
        let rules_path = self.rules_path.clone();
        let survey = model.survey.clone();
        let cloud = model.cloud.clone();
        let scheme = model.scheme.clone();
        let token = CancelToken::new();
        let cancel = token.clone();
        let (tx, rx) = channel();
        let c = ctx.clone();
        self.stamp.started(model.revision());
        std::thread::spawn(move || {
            let r = (|| {
                let cost = ohl_bom::CostData::load(&cost_path)?;
                let mut rp = ohl_spotting::route::route_problem(
                    &line,
                    &ground,
                    &types,
                    &insulators,
                    &cables,
                    &cost,
                    &options,
                )?;
                if let Some(path) = &rules_path {
                    add_obstacles(
                        &mut rp,
                        path,
                        &line,
                        survey.as_deref(),
                        cloud.as_deref(),
                        &scheme,
                        &cancel,
                    )?;
                }
                let run = ohl_spotting::route::spot_route(
                    &mut rp,
                    &cables,
                    &options,
                    TIME_LIMIT,
                    Some(&cancel),
                )?;
                let spotted = ohl_spotting::route::spotted_line(
                    &line,
                    &mut rp,
                    &run.result,
                    &types,
                    &cables,
                    &options,
                )?;
                Ok((rp, run, spotted))
            })();
            let _ = tx.send(r);
            c.request_repaint();
        });
        self.running = Some((token, rx));
        self.result = None;
    }

    fn poll(&mut self) {
        let Some((_, rx)) = &self.running else {
            return;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("the run stopped".into()),
        };
        self.result = Some(r);
        self.stamp.arrived();
        self.running = None;
    }

    /// What the last proposal was computed from that changed since, in
    /// words (`None`: nothing, or none): the line, the ground
    /// ([`crate::revision`]).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, USES))
            .flatten()
    }

    /// The window, when open.
    pub fn show(&mut self, ctx: &egui::Context, model: &Model) {
        if !self.open {
            return;
        }
        self.poll();
        let mut open = true;
        // One design with the check windows (decided 2026-10-27: "keep it
        // standard too"): floating with 📌, the shared spacing.
        help::window(
            ctx,
            crate::dockable::Panel::Spot,
            crate::dockable::Panel::Spot.name(),
            [1180.0, 760.0],
            &mut open,
            |ui| {
                // Run in the footer at the bottom left, always visible
                // (decided 2026-10-21); the rest scrolls above it.
                help::body(ui, "spot-window", |ui| self.ui(ui, model));
                help::footer(ui, "spot-window", |ui| {
                    // The shared Run footer (2026-10-27).
                    let f = crate::check_ui::RunFooter {
                        running: self.running().then(crate::check_ui::Progress::default),
                        hover: "Spot the least-cost structures along the route",
                        ..Default::default()
                    };
                    match crate::check_ui::run_footer(ui, f, |_| {}) {
                        crate::check_ui::Action::Run => self.start(model, ui.ctx()),
                        crate::check_ui::Action::Stop => {
                            if let Some((token, _)) = &self.running {
                                token.cancel();
                            }
                        }
                        crate::check_ui::Action::None => {}
                    }
                });
            },
        );
        self.open = open;
        if !open && let Some((token, _)) = &self.running {
            token.cancel();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        ui.label(
            egui::RichText::new(
                "The least-cost structures along a route: types and extensions priced in the \
                 cost file, the wire's ground clearance kept at the design tension, the types' \
                 allowable spans. The model is not changed: the proposal is saved as a new line.",
            )
            .small()
            .weak(),
        );
        crate::help::guide_button(ui, "Spot structures", HELP);
        egui::Grid::new("spot-inputs")
            .num_columns(2)
            .spacing(help::GRID_SPACING)
            .show(ui, |ui| {
                ui.label("Route");
                egui::ComboBox::from_id_salt("spot-route")
                    .selected_text(&self.route)
                    .show_ui(ui, |ui| {
                        for r in model.alignment_views().iter() {
                            ui.selectable_value(&mut self.route, r.id.clone(), &r.id);
                        }
                    });
                ui.end_row();
                ui.label("Wire type");
                egui::ComboBox::from_id_salt("spot-cable")
                    .selected_text(&self.cable)
                    .show_ui(ui, |ui| {
                        for c in model.library.iter() {
                            ui.selectable_value(&mut self.cable, c.id.clone(), &c.id);
                        }
                    });
                ui.end_row();
                let number = |ui: &mut egui::Ui,
                              label: &str,
                              v: &mut f64,
                              range: std::ops::RangeInclusive<f64>,
                              unit: &str,
                              hint: &str| {
                    ui.label(label).on_hover_text(hint);
                    crate::style::field(
                        ui,
                        egui::DragValue::new(v).speed(0.5).range(range).suffix(unit),
                    )
                    .on_hover_text(hint);
                    ui.end_row();
                };
                number(
                    ui,
                    "Design tension",
                    &mut self.tension_kn,
                    TENSION_RANGE,
                    " kN",
                    "Horizontal tension in the maximum sag condition; 0.1 to 10 000 kN",
                );
                ui.label("Design condition").on_hover_text(
                    "The condition the ground clearance is kept in: still air at the design \
                     temperature, or one of the model's weather cases (its temperature, ice and \
                     wind) — the largest-sag case",
                );
                egui::ComboBox::from_id_salt("spot-condition")
                    .selected_text(self.condition.as_deref().unwrap_or(STILL_AIR))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.condition, None, STILL_AIR);
                        for c in &model.cases {
                            let name = &c.case.name;
                            ui.selectable_value(&mut self.condition, Some(name.clone()), name)
                                .on_hover_text(c.case.summary());
                        }
                    });
                ui.end_row();
                let hint = "The temperature of the still-air design condition; the spotted \
                            sections are strung to the tension at it (still air). With a weather \
                            case: its own; -50 to 250 °C";
                ui.label("Design temperature").on_hover_text(hint);
                ui.add_enabled_ui(self.condition.is_none(), |ui| {
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut self.temperature)
                            .speed(0.5)
                            .range(ohl_spotting::route::TEMPERATURE_RANGE)
                            .suffix(" °C"),
                    )
                    .on_hover_text(hint);
                });
                ui.end_row();
                let hint = "Weather cases whose ground clearance is kept too, each at the \
                            tension the spotted spans give it (strung to the design tension in \
                            the design condition); the largest sag governs. Each case adds a \
                            spotting round or none (the tensions refined by the spans found)";
                ui.label("Also checked in").on_hover_text(hint);
                let title = match self.cases.len() {
                    0 => "no other case".to_owned(),
                    1 => "1 weather case".to_owned(),
                    n => format!("{n} weather cases"),
                };
                crate::menu::options_menu(ui, &title, |ui| {
                    ui.set_min_width(260.0);
                    if model.cases.is_empty() {
                        ui.label("The model has no weather cases");
                    }
                    for c in &model.cases {
                        let name = &c.case.name;
                        let mut on = self.cases.contains(name);
                        if ui
                            .checkbox(&mut on, name)
                            .on_hover_text(c.case.summary())
                            .changed()
                        {
                            if on {
                                self.cases.push(name.clone());
                            } else {
                                self.cases.retain(|n| n != name);
                            }
                        }
                    }
                });
                ui.end_row();
                let hint = "No structure with a suspension string pulled up: its weight span \
                            0 or more in the design condition and every case checked (each \
                            computed; dead-ends not checked)";
                ui.label("Uplift").on_hover_text(hint);
                ui.checkbox(&mut self.uplift, "checked").on_hover_text(hint);
                ui.end_row();
                number(
                    ui,
                    "Ground clearance",
                    &mut self.clearance,
                    CLEARANCE_RANGE,
                    " m",
                    "Smallest vertical distance; 0 to 100 m",
                );
                number(
                    ui,
                    "Step",
                    &mut self.step,
                    STEP_RANGE,
                    " m",
                    "Distance between candidate stations; 0.1 to 1 000 m",
                );
                number(
                    ui,
                    "Longest span",
                    &mut self.max_span,
                    MAX_SPAN_RANGE,
                    " m",
                    "0: twice the largest allowable wind span of the types; 0 to 10 000 m",
                );
                self.pins_ui(ui, model);
                let hint = "The clearance rule file whose point rules' targets every span keeps: \
                            the coded survey points and the point cloud's points of their \
                            classes, within the line's width, by each rule's distances and \
                            weather cases (none: the ground only, said NOT ON THE SAFE SIDE)";
                ui.label("Obstacles").on_hover_text(hint);
                let name = |p: &PathBuf| {
                    p.file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                };
                egui::ComboBox::from_id_salt("spot-rules")
                    .selected_text(self.rules_path.as_ref().map_or("— none —".into(), name))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.rules_path, None, "— none —");
                        for p in point_rule_files(model) {
                            let n = name(&p);
                            ui.selectable_value(&mut self.rules_path, Some(p), n);
                        }
                    })
                    .response
                    .on_hover_text(hint);
                ui.end_row();
                ui.label("Cost file");
                ui.horizontal(|ui| {
                    let name = self.cost_path.as_ref().map_or("— none —".into(), |p| {
                        p.file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                    });
                    ui.strong(name);
                    if ui.button("Choose…").clicked()
                        && let Some(p) = rfd::FileDialog::new()
                            .add_filter("Unit costs", &[ohl_bom::cost::COST_FILE_EXTENSION])
                            .pick_file()
                    {
                        self.cost_path = Some(p);
                    }
                });
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let ready = matches!(&self.result, Some(Ok(_)));
            if ui
                .add_enabled(ready, egui::Button::new("Save as line file…"))
                .on_hover_text("The proposal as a new line (.ohl.json), to open or import")
                .clicked()
                && let Some(Ok((_, _, line))) = &self.result
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Line", &["json"])
                    .set_file_name("spotted.ohl.json")
                    .save_file()
            {
                self.status = match std::fs::write(&path, line.to_json()) {
                    Ok(()) => format!("wrote {}", path.display()),
                    Err(e) => format!("{}: {e}", path.display()),
                };
            }
            if ui
                .add_enabled(ready, egui::Button::new("Save the report (CSV)…"))
                .on_hover_text(
                    "What governed: every structure and span with each limit, its value, its \
                     condition and the share used, the one used most; then what governed the \
                     run and every note (as ohl spot --report writes it)",
                )
                .clicked()
                && let Some(Ok((rp, run, _))) = &self.result
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("spotting-report.csv")
                    .save_file()
            {
                let text = ohl_spotting::governed::report_csv(rp, &run.result);
                self.status = match std::fs::write(&path, text) {
                    Ok(()) => format!("wrote {}", path.display()),
                    Err(e) => format!("{}: {e}", path.display()),
                };
            }
        });
        if !self.status.is_empty() {
            ui.label(egui::RichText::new(&self.status).small().weak());
        }
        ui.separator();
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, !self.running())
        {
            self.start(model, ui.ctx());
        }
        match &self.result {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Some(Ok((rp, run, _))) => {
                let s = &run.result;
                if !run.kept {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "NOT KEPT: this proposal breaks a limit with the tensions its own spans \
                         give (the notes say which)",
                    );
                }
                help::list(
                    ui,
                    "spot-list-1",
                    450.0,
                    egui::ScrollArea::vertical(),
                    |ui| {
                        egui::Grid::new("spot-result")
                            .striped(true)
                            .spacing(help::GRID_SPACING)
                            .show(ui, |ui| {
                                for h in [
                                    "#",
                                    "station m",
                                    "type",
                                    "ext",
                                    "angle °",
                                    "span m",
                                    "clearance m",
                                    "obstacle m",
                                ] {
                                    ui.strong(h);
                                }
                                ui.strong("structure governed by").on_hover_text(
                                    "Of the structure's limits (allowable wind and weight spans, \
                                     least weight span, uplift, string swing), the one it uses \
                                     most and in which condition; every limit on hover",
                                );
                                ui.strong("span governed by").on_hover_text(
                                    "Of the span's limits (the ground clearance, each obstacle's \
                                     rule), the one it uses most and in which condition; every \
                                     limit on hover",
                                );
                                ui.end_row();
                                let governed = ohl_spotting::governed::governed(&rp.problem, s);
                                for (k, p) in s.structures.iter().enumerate() {
                                    let c = &rp.problem.candidates[p.candidate];
                                    let span = s.spans.get(k);
                                    ui.label(format!("{}", k + 1));
                                    // As shown along the route (its start
                                    // station and equations).
                                    ui.label(format!(
                                        "{:.1}",
                                        rp.route.stationing.shown(p.station)
                                    ));
                                    ui.label(&c.structure_type);
                                    ui.label(c.extension.as_deref().unwrap_or(""));
                                    ui.label(format!("{:.1}", p.angle_deg));
                                    ui.label(
                                        span.map_or(String::new(), |x| format!("{:.1}", x.length)),
                                    );
                                    ui.label(
                                        span.map_or(String::new(), |x| {
                                            format!("{:.2}", x.clearance)
                                        }),
                                    );
                                    // The least margin over the obstacles'
                                    // requirements (empty: none in reach).
                                    ui.label(
                                        span.and_then(|x| x.obstacle)
                                            .map_or(String::new(), |h| format!("{:+.2}", h.margin)),
                                    )
                                    .on_hover_text(
                                        "How far the wire passes above what the nearest \
                                         obstacle's rule requires, m",
                                    );
                                    let uses = &governed.structures[k];
                                    ui.label(ohl_spotting::governed::short(rp, uses))
                                        .on_hover_text(ohl_spotting::governed::detail(rp, uses));
                                    match governed.spans.get(k) {
                                        Some(uses) => {
                                            ui.label(ohl_spotting::governed::short(rp, uses))
                                                .on_hover_text(ohl_spotting::governed::detail(
                                                    rp, uses,
                                                ));
                                        }
                                        None => {
                                            ui.label("");
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    },
                );
                ui.strong(format!(
                    "{} structures: {:.2} (structures {:.2}, spans {:.2}, wire {:.2})",
                    s.structures.len(),
                    s.total,
                    s.structure_cost,
                    s.span_cost,
                    s.wire_cost
                ));
                for line in ohl_spotting::route::conditions_summary(rp, s) {
                    ui.label(line);
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} candidate stations, {} states, {} round{}, {:.2?}",
                        s.stations,
                        s.states,
                        run.rounds,
                        if run.rounds == 1 { "" } else { "s" },
                        s.elapsed
                    ))
                    .small()
                    .weak(),
                );
                for n in &rp.notes {
                    ui.label(egui::RichText::new(n).small().weak());
                }
            }
        }
    }
}

impl SpotWindow {
    /// The *Pinned structures* row: each pin's station (as shown along
    /// the route) and type, removable; a button to add one (at the middle
    /// of the route).
    fn pins_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let hint = "Structures kept where you pin them, besides the alignment points: the \
                    station as shown along the route, the type or any type that may stand \
                    there; the rest placed between. A pin can cost more than the free optimum";
        ui.label("Pinned structures").on_hover_text(hint);
        let types: Vec<String> = model
            .types
            .as_ref()
            .map(|(t, _)| t.iter().map(|x| x.id.clone()).collect())
            .unwrap_or_default();
        ui.vertical(|ui| {
            let mut remove = None;
            for (k, (station, kind)) in self.pins.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    crate::style::field(ui, egui::DragValue::new(station).speed(1.0).suffix(" m"))
                        .on_hover_text("Its station, as shown along the route");
                    egui::ComboBox::from_id_salt(("spot-pin-type", k))
                        .selected_text(kind.as_deref().unwrap_or("any type"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(kind, None, "any type");
                            for t in &types {
                                ui.selectable_value(kind, Some(t.clone()), t);
                            }
                        });
                    if ui.small_button("🗑").on_hover_text("Unpin").clicked() {
                        remove = Some(k);
                    }
                });
            }
            if let Some(k) = remove {
                self.pins.remove(k);
            }
            if ui.button("Pin a structure").on_hover_text(hint).clicked() {
                // At the middle of the route, as shown along it.
                let middle = model
                    .alignment_views()
                    .iter()
                    .find(|r| r.id == self.route)
                    .map_or(0.0, |r| {
                        let c = r.centreline(&model.line);
                        let length: f64 = c
                            .windows(2)
                            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                            .sum();
                        r.stationing.shown(length / 2.0)
                    });
                self.pins.push((middle.round(), None));
            }
        });
        ui.end_row();
    }
}

/// The project's clearance rule files holding point rules (those the
/// obstacles in plan read).
pub(crate) fn point_rule_files(model: &Model) -> Vec<PathBuf> {
    crate::clearance::rule_files(model, None)
        .into_iter()
        .filter(|p| {
            ohl_clearance::RuleSet::load(p).is_ok_and(|s| {
                s.rules
                    .iter()
                    .any(|r| matches!(r.target, ohl_clearance::Target::Points { .. }))
            })
        })
        .collect()
}

/// The obstacles of rule file `path` added to `rp`: the survey's coded
/// points and the point cloud's of the point rules' classes, read within
/// the width they can reach (Stop cancels the reading).
fn add_obstacles(
    rp: &mut RouteProblem,
    path: &std::path::Path,
    line: &ohl_line::Line,
    survey: Option<&crate::model::Survey>,
    cloud: Option<&str>,
    scheme: &ohl_lidar::ClassScheme,
    cancel: &CancelToken,
) -> Result<(), String> {
    let rules = ohl_clearance::RuleSet::load(path)?;
    let kv = line.systems.iter().map(|s| s.voltage_kv).reduce(f64::max);
    let wanted = ohl_spotting::targets::obstacle_classes(&rules.rules, scheme, kv);
    let width = ohl_spotting::targets::read_width(rp, &rules.rules, kv);
    let targets = survey.map_or(&[][..], |s| s.split.targets.as_slice());
    let mut points: Vec<([f64; 3], u8)> = targets
        .iter()
        .filter(|t| wanted.contains(&t.class))
        .map(|t| (t.xyz, t.class))
        .collect();
    let coded = points.len();
    rp.notes
        .extend(ohl_lidar::survey::unchecked_note(targets, &wanted));
    rp.notes.extend(survey.and_then(|s| s.left_out_note()));
    if let Some(spec) = cloud.filter(|_| !wanted.is_empty()) {
        let source = ohl_pointcloud::open_source(spec)?;
        let centre: Vec<[f64; 2]> = rp.centreline.iter().map(|p| [p[0], p[1]]).collect();
        let corridor = ohl_lidar::Corridor::new(&[centre], width);
        let budget = ohl_core::budget::Budget::new()
            .time_limit(std::time::Duration::from_secs(600))
            .cancel_token(cancel.clone());
        source.visit(
            Some(&corridor),
            Some(&wanted),
            &budget,
            &mut |x, y, z, c| points.push(([x, y, z], c)),
        )?;
    }
    rp.notes.push(format!(
        "obstacles from {}: {coded} coded survey point(s) and {} point cloud point(s) of the \
         point rules' classes within {width:.1} m of the centreline (voltage {})",
        path.file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        points.len() - coded,
        kv.map_or(
            "not given: a table's largest distance".to_owned(),
            |v| format!("{v} kV")
        )
    ));
    ohl_spotting::targets::add_obstacles(
        rp,
        &ohl_spotting::targets::ObstacleSource {
            rules: &rules.rules,
            scheme,
            points: &points,
            voltage_kv: kv,
            read_width: width,
        },
    )
}
