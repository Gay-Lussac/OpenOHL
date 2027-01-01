// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › Electrical › **Line parameters…** (roadmap O18, decided
//! 2026-10-27; built, in active development, not approved yet): the
//! line's electrical settings (soil resistivity, earth return method, the
//! wires' height in a span; one undoable command each change) and, on
//! Run, its line parameters in a weather case ([`ohl_electrical::run`]):
//! a row per circuit — positive and zero sequence R, X, B per km and in
//! total — its stretches folded under it, the coupling between circuits,
//! the notes (what was assumed); Export CSV. Out of date like the other
//! checks when the line changes.

use eframe::egui;
use ohl_electrical::LineParameters;
use ohl_electrical::report::{self, Row};

/// What the wires' length is and does, on the column's header.
pub const WIRE_LENGTH_HELP: &str = "The length of the circuit's wires: along each wire as solved \
     in the weather case (its sag and its slope in), the mean of the phases. The totals (Z1, Z0, \
     B) are the values per kilometre times this length — more than over the horizontal length \
     by the sag (0.1–0.3 %) and the slope (1.5 % on 10°, 6.4 % on 20°). The values per \
     kilometre are per kilometre of wire and do not change with it.";
use ohl_line::electrical::{
    DEFAULT_SOIL_RESISTIVITY_OHM_M, EarthReturn, ElectricalSettings, MeanHeight,
};

use crate::check_help as help;
use crate::check_ui;
use crate::field_ground::{self, FieldGround};
use crate::job::Job;

use crate::model::Model;

/// The id of the window's body, tabs and footer.
const WINDOW: &str = "line-parameters-window";

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE_GROUND;

/// What the ground is to the line parameters.
const GROUND: &str = "The wires' heights are taken above it: the capacitances depend on them, the \
                      impedances hardly";

/// The window's page and section of the manual, opened by its **Line parameters:
/// user guide ↗** (help pages' pattern § 1).
pub const HELP: (&str, &str) = ("user-guide/line-parameters", "line-parameters");

/// What the window asks of the app.
#[derive(Default)]
pub struct Out {
    /// New electrical settings for the line (one command).
    pub settings: Option<ElectricalSettings>,
    /// A row clicked: the spans of its circuit's (or stretch's) sections
    /// to select.
    pub select: Option<Vec<crate::selection::Selection>>,
}

/// The answer: the parameters and the weather case.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The parameters.
    pub parameters: LineParameters,
    /// The weather case's name.
    pub case: String,
    /// The ground the heights are above, in words.
    pub ground: String,
}

/// The Line parameters window.
#[derive(Default)]
pub struct LineParametersWindow {
    /// Shown.
    pub open: bool,
    /// The weather case (index into the model's cases).
    pub case: usize,
    /// Where the ground comes from (2027-01-01; before, always straight
    /// between the structures' feet).
    pub ground_from: FieldGround,
    /// The run.
    pub(crate) job: Job<Answer>,
}

impl LineParametersWindow {
    /// Opens the window on the weather case shown.
    pub fn show(&mut self, case: usize) {
        if !self.open {
            self.case = case;
        }
        self.open = true;
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    fn asked(&self, model: &Model) -> crate::revision::Asked {
        crate::revision::Asked::nothing()
            .the(
                "the weather case",
                &crate::revision::case_names(model, [self.case]),
            )
            .the("the ground chosen", &self.ground_from)
    }

    /// What the last run was computed from that changed since, in words
    /// (`None`: nothing, or no answer).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.job.out_of_date(model, USES, || self.asked(model))
    }

    /// Starts a run: the parameters from the case's solved sections.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        let Some(solved) = model.cases.get(self.case) else {
            self.job.result = Some(Err("no weather case in the model".into()));
            return;
        };
        let line = model.line.clone();
        let library = model.library.clone();
        // A case not solved yet (solved when needed, decided 2026-11-29):
        // solved here first, as the model would solve it.
        let unsolved = !solved.solved_as_shown();
        let mut shapes = solved.shapes.clone();
        let mut failed = solved.failed.clone();
        let case = solved.case.clone();
        let asked = self.asked(model);
        let source = field_ground::source(model, &self.ground_from);
        let chosen = field_ground::words(&self.ground_from, model);
        // Every section is taken: any route read without its own library
        // entries is said first (2027-01-01).
        let lost = model.lost_entries_notes(None);
        let routes = model.routes_of();
        self.job.start_at(ctx, model.revision(), asked, move || {
            if unsolved {
                let solved = crate::model::Solved::as_shown(&line, &library, case.clone());
                (shapes, failed) = (solved.shapes, solved.failed);
            }
            let (terrain, said) = source.read()?;
            let height = |x: f64, y: f64| terrain.as_ref().and_then(|t| t.height(x, y));
            let ground: Option<&(dyn Fn(f64, f64) -> Option<f64> + Sync)> =
                terrain.as_ref().map(|_| &height as _);
            let mut parameters =
                ohl_electrical::run(&line, &library, &shapes, case.temperature, ground);
            parameters.notes.extend(said);
            use ohl_electrical::unsolved;
            unsolved::say_in_parameters(
                &mut parameters.notes,
                &unsolved::Taken {
                    line: &line,
                    shapes: &shapes,
                    jumpers: None,
                    failed: &failed,
                    routes: &routes.sections,
                    places: &[],
                    case: &case.name,
                },
            );
            parameters.notes.splice(0..0, lost);
            Ok(Answer {
                parameters,
                case: case.name.clone(),
                ground: match terrain {
                    Some(_) => chosen,
                    None => "straight between the structures' feet".into(),
                },
            })
        });
    }

    /// The window.
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model) -> Out {
        let mut out = Out::default();
        self.job.poll();
        if !self.open {
            return out;
        }
        let mut open = true;
        let mut run = false;
        let stale = self.out_of_date(model);
        help::window(
            ctx,
            crate::dockable::Panel::LineParameters,
            "Line parameters",
            [860.0, 760.0],
            &mut open,
            |ui| {
                let names: Vec<String> = model.cases.iter().map(|c| c.case.name.clone()).collect();
                let why = names
                    .is_empty()
                    .then(|| "no weather case in the model".to_owned());
                let findings = match &self.job.result {
                    Some(Ok(a)) => Some(a.parameters.circuits.len()),
                    _ => None,
                };
                // Two tabs (decided 2026-10-27): the setup scrolls, the
                // results fill theirs; Run in the footer, always visible.
                let tab = check_ui::tabs(
                    ui,
                    WINDOW,
                    findings,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, WINDOW, |ui| {
                        crate::help::guide_button(ui, "Line parameters", HELP);
                        check_ui::section(ui, 1, "What it checks", None);
                        help::explain(
                            ui,
                            "Series impedance with earth return and shunt capacitance of every \
                             circuit, from the wires where they hang in a weather case.",
                            "The earth wires reduced out; positive and zero sequence per km and \
                             in total, the ideally transposed line's; how much the sequences \
                             couple as built. Built, in active development, not approved yet.",
                        );
                        crate::field_help::earth_return(
                            ui,
                            model
                                .line
                                .electrical
                                .soil_resistivity_ohm_m
                                .unwrap_or(DEFAULT_SOIL_RESISTIVITY_OHM_M),
                        );
                        ui.separator();
                        // The weather case: in the scope (it was in the
                        // footer until 2026-10-27).
                        check_ui::section(ui, 2, "Scope", None);
                        check_ui::ScopePicker::new(WINDOW, &model.line)
                            .route_of(model, check_ui::Others::Taken)
                            .cases(check_ui::Cases::One(&names, &mut self.case))
                            .ui(ui);
                        field_ground::choice(ui, WINDOW, model, &mut self.ground_from, GROUND);
                        ui.separator();
                        // The line's electrical settings (they change the
                        // results): folded, as every window's model.
                        if let Some(Some(s)) =
                            check_ui::model_section(ui, WINDOW, 3, |ui| settings_ui(ui, model))
                        {
                            out.settings = Some(s);
                        }
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| {
                        out.select = self.results_ui(ui, model, &stale, &mut run);
                    }),
                }
                help::footer(ui, WINDOW, |ui| {
                    run |= check_ui::job_footer(
                        ui,
                        &mut self.job,
                        why.clone(),
                        "Compute the line parameters from the wires as solved in the weather case \
                         chosen (the conductor temperature for the resistances is the case's)",
                        None,
                        Some(check_ui::Plan::new(
                            format!(
                                "{} in {}, R, X and B per circuit",
                                check_ui::count(model.line.sections.len(), "section"),
                                names.get(self.case).map_or("-", String::as_str)
                            ),
                            model.line.sections.len(),
                        )),
                        |_| {},
                    );
                });
            },
        );
        self.open = open;
        if run {
            self.start(model, ctx);
        }
        out
    }

    /// The results; the spans to select when a row was clicked.
    fn results_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        stale: &Option<String>,
        run: &mut bool,
    ) -> Option<Vec<crate::selection::Selection>> {
        let answer = match &self.job.result {
            None => {
                ui.label("Run to compute the line parameters.");
                return None;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e.as_str());
                return None;
            }
            Some(Ok(a)) => a,
        };
        if let Some(what) = stale {
            *run |= crate::revision::banner(ui, what, !self.job.running());
        }
        let p = &answer.parameters;
        ui.label(format!(
            "In \"{}\"; earth return: {}; ground: {}",
            answer.case,
            p.method.describe(),
            answer.ground
        ));
        ui.label(
            egui::RichText::new(format!(
                "{} circuit(s), {} span(s); a row clicked selects its sections",
                p.circuits.len(),
                p.spans.len()
            ))
            .small()
            .weak(),
        );
        // Why sequence values are empty, said outside the folded notes
        // (2026-10-31: on the synthetic example they all were, unexplained).
        let partial: Vec<String> = p
            .circuits
            .iter()
            .filter(|c| c.phases.len() != 3)
            .map(|c| format!("{} ({} phase(s))", c.key.label(), c.phases.len()))
            .collect();
        if !partial.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new(format!(
                    "No sequence values for {}: they need three phases (Notes).",
                    partial.join(", ")
                ))
                .small(),
            );
        }
        // What was assumed, folded above the table.
        check_ui::notes_fold(ui, WINDOW, &p.notes);
        let rows = report::rows(p, &[]);
        // One table (decided 2026-10-28: the shared results table): the
        // circuits, their stretches and the mutual couplings, grouped by
        // circuit at will, sortable, as CSV.
        use check_ui::{Cell, Col};
        let num = |x: Option<f64>, d: usize| Cell::num(x, d);
        let total = |r: &Row, k: usize| match r.totals() {
            Some((z, _)) => Cell::sorted(
                format!("{:.3} + j{:.3}", z[2 * k], z[2 * k + 1]),
                z[2 * k].hypot(z[2 * k + 1]),
            ),
            None => num(None, 3),
        };
        let table: Vec<check_ui::Row> = rows
            .iter()
            .filter_map(|r| {
                let cells = match r.kind {
                    "circuit" => vec![
                        Cell::text(&r.circuit).tip(match r.unbalance {
                            Some(u) if u > 0.01 => format!(
                                "As built the sequences couple by {:.1} % of Z1: the line is \
                                 not transposed; the values are those of the ideally \
                                 transposed line",
                                100.0 * u
                            ),
                            _ => "Ideally transposed values".into(),
                        }),
                        Cell::text("circuit"),
                        num(Some(r.length_km), 3),
                        num(Some(r.wire_km), 3),
                        num(r.positive.map(|x| x[0]), 4),
                        num(r.positive.map(|x| x[1]), 4),
                        num(r.positive.map(|x| x[2]), 3),
                        num(r.zero.map(|x| x[0]), 4),
                        num(r.zero.map(|x| x[1]), 4),
                        num(r.zero_b, 3),
                        total(r, 0),
                        total(r, 1),
                    ],
                    "stretch" => vec![
                        Cell::text(&r.circuit),
                        Cell::text(format!("{}–{}: {}", r.from, r.to, r.sections.join(", "))),
                        num(Some(r.length_km), 3),
                        num(Some(r.wire_km), 3),
                        num(r.positive.map(|x| x[0]), 4),
                        num(r.positive.map(|x| x[1]), 4),
                        num(r.positive.map(|x| x[2]), 3),
                        num(r.zero.map(|x| x[0]), 4),
                        num(r.zero.map(|x| x[1]), 4),
                        num(r.zero_b, 3),
                        total(r, 0),
                        total(r, 1),
                    ],
                    "coupling" => {
                        let z = r.zero.unwrap_or_default();
                        vec![
                            Cell::text(&r.circuit),
                            Cell::text("zero sequence mutual"),
                            num(Some(r.length_km), 3),
                            num(Some(r.wire_km), 3),
                            num(None, 4),
                            num(None, 4),
                            num(None, 3),
                            num(Some(z[0]), 4),
                            num(Some(z[1]), 4),
                            num(r.zero_b, 3).tip(ohl_electrical::parameters::MUTUAL_NOTE),
                            num(None, 3),
                            Cell::sorted(
                                format!("{:.3} + j{:.3}", z[0] * r.wire_km, z[1] * r.wire_km),
                                (z[0] * r.wire_km).hypot(z[1] * r.wire_km),
                            ),
                        ]
                    }
                    _ => return None,
                };
                Some(check_ui::Row::new(cells, false))
            })
            .collect();
        let clicked = check_ui::ResultTable::new(
            "line-parameters-rows",
            vec![
                Col::text("Circuit"),
                Col::text("Stretch").tip("The circuit, a stretch of it, or a mutual coupling"),
                Col::num("Length [km]").tip("Horizontal, between the structures"),
                Col::num("Wire [km]").tip(WIRE_LENGTH_HELP),
                Col::num("R1 [Ω/km]"),
                Col::num("X1 [Ω/km]"),
                Col::num("B1 [µS/km]"),
                Col::num("R0 [Ω/km]"),
                Col::num("X0 [Ω/km]"),
                Col::num("B0 [µS/km]"),
                Col::num("Z1 total [Ω]"),
                Col::num("Z0 total [Ω]"),
            ],
        )
        .rows(table)
        .no_filter()
        .group_by(&[0])
        .csv("line-parameters-table.csv")
        .full_csv(
            "line-parameters.csv",
            "Every row with every field (the totals besides), as ohl electrical writes it",
            || report::csv(p, &[]),
        )
        .ui(ui)?;
        // The row clicked: its circuit's sections (a stretch: its own; a
        // coupling: both circuits').
        let kept: Vec<&Row> = rows
            .iter()
            .filter(|r| matches!(r.kind, "circuit" | "stretch" | "coupling"))
            .collect();
        let r = kept.get(clicked)?;
        let sections: Vec<&ohl_line::Section> = if r.kind == "stretch" {
            model
                .line
                .sections
                .iter()
                .filter(|s| r.sections.contains(&s.id))
                .collect()
        } else {
            let names: Vec<&str> = r.circuit.split(" – ").collect();
            let keys: Vec<&ohl_electrical::parameters::CircuitKey> = p
                .circuits
                .iter()
                .map(|c| &c.key)
                .filter(|k| names.contains(&k.label().as_str()))
                .collect();
            model
                .line
                .sections
                .iter()
                .filter(|s| {
                    keys.iter().any(|k| {
                        if k.circuit.is_empty() {
                            s.system.as_deref() == Some(k.system.as_str())
                        } else {
                            s.circuit_name == k.circuit
                        }
                    })
                })
                .collect()
        };
        Some(
            sections
                .iter()
                .flat_map(|s| crate::selection::spans_of(s))
                .collect(),
        )
    }
}

/// The line's electrical settings; the new ones when changed.
fn settings_ui(ui: &mut egui::Ui, model: &Model) -> Option<ElectricalSettings> {
    let current = crate::route_parameters::current(model).electrical;
    let mut s = current;
    let editable = model.can_edit().is_ok();
    ui.add_enabled_ui(editable, |ui| {
        egui::Grid::new("line-parameters-settings")
            .num_columns(2)
            .spacing(help::GRID_SPACING)
            .show(ui, |ui| {
                ui.label("Soil resistivity");
                ui.horizontal(|ui| {
                    let mut given = s.soil_resistivity_ohm_m.is_some();
                    if ui
                        .checkbox(&mut given, "given")
                        .on_hover_text(
                            "The line's, for the spans where neither structure has one measured \
                             (Structures table, soil ρ Ω·m: a span takes the geometric mean of its \
                             two structures'). Not given: 100 Ω·m assumed — the value the IEEE \
                             distribution test feeders assume; soils range from a few Ω·m to \
                             thousands",
                        )
                        .changed()
                    {
                        s.soil_resistivity_ohm_m = given.then_some(DEFAULT_SOIL_RESISTIVITY_OHM_M);
                    }
                    match &mut s.soil_resistivity_ohm_m {
                        Some(r) => {
                            let mut v = *r;
                            let resp = crate::style::field(
                                ui,
                                egui::DragValue::new(&mut v)
                                    .range(0.1..=100_000.0)
                                    .speed(1.0)
                                    .suffix(" Ω·m"),
                            );
                            if resp.drag_stopped() || resp.lost_focus() {
                                *r = v;
                            }
                        }
                        None => {
                            ui.label(
                                egui::RichText::new("100 Ω·m assumed (not given)")
                                    .color(ui.visuals().warn_fg_color),
                            );
                        }
                    }
                });
                ui.end_row();
                ui.label("Earthing resistance");
                ui.horizontal(|ui| {
                    let mut given = s.earthing_resistance_ohm.is_some();
                    if ui
                        .checkbox(&mut given, "given")
                        .on_hover_text(
                            "The structures', where a structure has none of its own (Structures \
                             table, earthing Ω): the current a structure leads from the earth wires \
                             into the ground (Magnetic field, earth wires through the structures). \
                             Not given: 10 Ω assumed — a common design target for towers; measured \
                             values range from under 1 Ω to hundreds",
                        )
                        .changed()
                    {
                        s.earthing_resistance_ohm =
                            given.then_some(ohl_line::electrical::DEFAULT_EARTHING_RESISTANCE_OHM);
                    }
                    match &mut s.earthing_resistance_ohm {
                        Some(r) => {
                            let mut v = *r;
                            let resp = crate::style::field(
                                ui,
                                egui::DragValue::new(&mut v)
                                    .range(0.01..=100_000.0)
                                    .speed(0.1)
                                    .suffix(" Ω"),
                            );
                            if resp.drag_stopped() || resp.lost_focus() {
                                *r = v;
                            }
                        }
                        None => {
                            ui.label(
                                egui::RichText::new("10 Ω assumed (not given)")
                                    .color(ui.visuals().warn_fg_color),
                            );
                        }
                    }
                });
                ui.end_row();
                ui.label("Earth return");
                egui::ComboBox::from_id_salt("line-parameters-earth")
                    .selected_text(s.earth_return.describe())
                    .show_ui(ui, |ui| {
                        for m in EarthReturn::ALL {
                            ui.selectable_value(&mut s.earth_return, m, m.describe());
                        }
                    });
                ui.end_row();
                ui.label("Height in a span");
                egui::ComboBox::from_id_salt("line-parameters-height")
                    .selected_text(s.mean_height.describe())
                    .show_ui(ui, |ui| {
                        for m in MeanHeight::ALL {
                            ui.selectable_value(&mut s.mean_height, m, m.describe());
                        }
                    });
                ui.end_row();
            });
    });
    if !editable {
        ui.label(
            egui::RichText::new("read-only: the settings are the line's")
                .small()
                .weak(),
        );
    }
    (s != current).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heights are above the ground chosen, the surface of the checks at
    /// first, and the result names it; without any NOT ON THE SAFE SIDE
    /// (2027-01-01; before, always straight between the feet).
    #[test]
    fn the_ground_is_the_one_chosen() {
        let ctx = egui::Context::default();
        let mut model = crate::tests::synthetic();
        assert!(model.ground.is_some());
        let mut w = LineParametersWindow::default();
        let mut run = |model: &Model| {
            w.start(model, &ctx);
            while w.job.running() {
                std::thread::sleep(std::time::Duration::from_millis(10));
                w.job.poll();
            }
            let a = w.job.result.clone().expect("run").expect("an answer");
            let mark = "NOT ON THE SAFE SIDE: no terrain is given";
            let said = a.parameters.notes.iter().any(|n| n.starts_with(mark));
            let heights: Vec<f64> = (a.parameters.spans.iter())
                .flat_map(|(_, cs, _)| cs.wires.iter().map(|w| w.height))
                .collect();
            (a.ground, said, heights)
        };
        let (on, said, real) = run(&model);
        assert!(on.starts_with("the surface of the checks"), "{on}");
        assert!(!said);
        model.ground = None;
        let (on, said, straight) = run(&model);
        assert_eq!(on, "straight between the structures' feet");
        assert!(said);
        assert_eq!(real.len(), straight.len());
        let off = (real.iter().zip(&straight)).map(|(a, b)| (a - b).abs());
        assert!(off.fold(0.0, f64::max) > 0.1, "the same heights");
    }
}
