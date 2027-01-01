// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › **Wire tensions…** (decided 2026-10-22): the largest tension a
//! wire may carry, by rules ([`ohl_clearance::tension`]). Each rule: its
//! wires (wire types, systems, circuits; none: every wire), its weather
//! cases, a factor of the wire type's RTS (the allowed tension), and the
//! tension compared (the maximum, at the span's most tensioned support,
//! by default; or the horizontal). The rules are kept in the project as a
//! rule file (`<model>.tension-rules.ohlr`, `[[tension_rule]]` tables); a
//! design-code plugin's preset brings its tension rules (only those).
//! Run solves each case of the rules in the background and lists every
//! span: tension, allowed, usage, pass or fail, the largest usage first;
//! the spans above their allowed tension (else the worst) are marked in
//! the views while the window is open.

use crate::check_ui::ticks;

use eframe::egui;
use ohl_clearance::rules::{PresetCheck, RuleSet};
use ohl_clearance::tension::{self, TensionMeasure, TensionReport, TensionRule};
use ohl_document::limit;

use crate::check_help as help;
use crate::check_ui;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};
use crate::selection::Selection;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// Its **Use local conditions**: the wind taken, the check's name for
/// the run times, what the wind is for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Strength,
    "wire-tensions",
    "the wires' tensions",
);

/// The window's own page of the user guide (decided 2026-11-12: "next do
/// the wire tensions window").
pub const GUIDE: &str = "user-guide/wire-tensions";

/// The sections of [`GUIDE`] the window's **user guide ↗** buttons
/// open: *What it checks*, *Rules*, *Scope*, *Results*.
pub const GUIDE_SECTIONS: [&str; 4] = [
    "what-it-answers",
    "2-rules",
    "3-scope",
    "5-the-results-and-the-marks",
];

/// *What it checks*: its short line and its (?).
const WHAT_HELP: (&str, &str) = (
    "The tension of every span against the largest a rule allows, in each of the rules' weather \
     cases.",
    "Run solves the line in each weather case of the rules. In every span of the wires a rule \
     applies to, the tension (by default the larger end tension, at the most tensioned support; \
     or the horizontal tension, as the rule says) is compared with the rule's limit: a factor × \
     the wire type's rated tensile strength (RTS), or, from a rule file, a tension or a largest \
     catenary constant. The usage is tension / allowed; above 100 % the span fails. No limit is \
     built in: the rules' limits are yours or a design-code plugin's preset.",
);

/// *Rules*: what was the grey line under them, in their (?) (check
/// pages' guidelines §6).
const RULES_HELP: (&str, &str) = (
    "A rule: the largest tension allowed, for which wires, in which weather cases.",
    "Factor of RTS: the allowed tension is this factor × the wire type's rated tensile strength \
     (from the wire library); a wire type without one is not checked (said in the notes). A rule \
     file may give a tension or a largest catenary constant instead (shown as Limit, the factor \
     greyed). Tension compared: at the span's most tensioned support (the default) or the \
     horizontal tension. Weather cases: those the rule applies in (none ticked: every case). \
     Wires: wire types, electrical systems, circuits (none ticked: every wire). Calculation: how \
     the wires are solved for the rule. A preset (a design code's) brings only its tension \
     rules, merged (a rule of the same name replaced) or replacing them, its weather cases \
     matched to the project's. No factor is built in.",
);

/// *Scope*: what was the grey line under it, in its (?).
const SCOPE_HELP: (&str, &str) = (
    "Circuits: those checked. Routes: the routes and alignments checked (none ticked: the whole \
     line).",
    "Only the sections of the circuits ticked, on the routes and alignments ticked, are solved \
     and checked (a section with a structure on one of them, whole). Fewer: fewer sections \
     solved, faster. Each rule gives its own wires and weather cases besides (2 Rules).",
);

/// A check's answer: the report and the rules it was made with.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// The rows and notes.
    pub report: TensionReport,
    /// The rules checked.
    pub rules: Vec<TensionRule>,
}

/// What the window asks of the app.
#[derive(Default)]
pub struct Out {
    /// Go to a span.
    pub go: Option<Selection>,
    /// The weather case of the row clicked: the span drawn in it
    /// ([`crate::result_case`]).
    pub case: Option<String>,
    /// New marks to draw (a new report, or the window opened again);
    /// `Some(empty)`: take them off.
    pub marks: Option<Vec<[f64; 3]>>,
    /// A design-code plugin's preset loaded (its plugin, the preset): its
    /// weather cases missing from the model to add.
    pub plugin_preset: Option<(String, ohl_io::codes::RulePresetChecked)>,
    /// A section of its user guide page to open ([`GUIDE_SECTIONS`]).
    pub guide: Option<&'static str>,
}

/// The Wire tensions window.
#[derive(Default)]
pub struct WireTensionsWindow {
    /// Its rules, their file, its run ([`check_ui::RulesWindow`]).
    pub common: check_ui::RulesWindow<TensionRule, Report>,
}

impl std::ops::Deref for WireTensionsWindow {
    type Target = check_ui::RulesWindow<TensionRule, Report>;

    fn deref(&self) -> &Self::Target {
        &self.common
    }
}

impl std::ops::DerefMut for WireTensionsWindow {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.common
    }
}

impl check_ui::WindowRule for TensionRule {
    const PART: PresetCheck = PresetCheck::Tension;
    const NAME: &'static str = "Wire tensions";
    const FILE: &'static str = "tension-rules.ohlr";
    type Extra = ();

    fn list(set: &mut RuleSet) -> &mut Vec<Self> {
        &mut set.tension_rules
    }

    fn why_not(&self) -> Option<String> {
        self.problem()
    }
}

/// The check of the wires under one parameter set ([`OneSet::check`]).
struct OneSet<'a> {
    library: &'a ohl_cables::Library,
    rules: &'a [TensionRule],
    cases: &'a [ohl_weather::WeatherCase],
    /// Each weather case (its place) once per calculation its rules ask.
    plan: &'a [(usize, ohl_clearance::calculation::Calc)],
    on: &'a RunOn,
    cancel: &'a ohl_core::budget::CancelToken,
}

/// What [`OneSet::check`] gives.
struct OneSetReport {
    report: TensionReport,
    tally: ohl_loads::LevelTally,
    /// The largest change of level 3 or 4 against rigid, in words.
    change: Option<String>,
}

/// The sections of a line solved in a weather case.
type Sections = Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>>;

impl OneSet<'_> {
    /// The spans of the sections `takes` says of `line` (each section under
    /// one set), at the calculation level `at`; at level 2 solved by `rigid`.
    fn check(
        &self,
        line: &ohl_line::Line,
        at: &ohl_loads::CheckLevel,
        takes: &dyn Fn(&str) -> bool,
        rigid: &dyn Fn(&ohl_line::Line, &ohl_weather::WeatherCase) -> Sections,
    ) -> Result<OneSetReport, String> {
        let flexible = at.setup.is_some();
        let tag = format!(" (level {})", at.level.number());
        let mut tally = ohl_loads::LevelTally::default();
        let budget = ohl_loads::default_budget().cancel_token(self.cancel.clone());
        let mut notes = Vec::new();
        // Each case once per calculation its rules ask (2026-11-01):
        // the rigid solve, and at level 3 the level-3 solve too.
        let mut solved = Vec::new();
        let mut at_level = Vec::new();
        for &(k, calc) in self.plan {
            if self.cancel.is_cancelled() {
                return Err("cancelled".into());
            }
            let case = &self.cases[k];
            let line = ohl_clearance::calculation::line_for(line, calc);
            let label = ohl_clearance::calculation::label(&case.name, calc);
            let (still, level3) = if flexible {
                let s = at.solve(&line, self.library, case, &budget);
                tally.add(&s);
                let f = s.flexible().map(<[_]>::to_vec);
                (s.rigid, f)
            } else {
                (rigid(&line, case), None)
            };
            let mut keep_shapes = |results: Sections, what: &str| {
                let (mut shapes, failed) = self.on.exact_of(&line, results);
                let failed = failed.into_iter().filter(|(id, _)| takes(id));
                notes.extend(failed.map(|(id, e)| {
                    format!(
                        "{}: \"{label}\"{what}: section {id} not solved: {e}",
                        ohl_clearance::not_checked::MARK
                    )
                }));
                shapes.retain(|s| takes(&s.section));
                shapes
            };
            solved.push((case.name.as_str(), calc, keep_shapes(still, "")));
            if let Some(f) = level3 {
                at_level.push((case.name.as_str(), calc, keep_shapes(f, &tag)));
            }
        }
        let check = |solved: &[(&str, ohl_clearance::calculation::Calc, Vec<_>)]| {
            let v: Vec<(&str, _, &[ohl_line::solve::SectionShape])> =
                (solved.iter().map(|(n, c, s)| (*n, *c, s.as_slice()))).collect();
            tension::check_one_set(line, self.library, &v, self.rules, &Default::default())
        };
        let mut report = check(&solved);
        let mut change = None;
        if flexible {
            (report, change) = tension::envelope(report, check(&at_level), at.level.number());
        }
        report.notes.splice(0..0, notes);
        Ok(OneSetReport {
            report,
            tally,
            change,
        })
    }
}

impl WireTensionsWindow {
    /// Starts a check: each weather case of the rules solved in the
    /// background (as the line is), every span checked.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        let why = {
            let _s = crate::perf::span("run: why not");
            self.why_not_run().or_else(|| self.scope.why_not_on(model))
        };
        if let Some(why) = why {
            self.job.result = Some(Err(format!("not run: {why}")));
            return;
        }
        let cases: Vec<ohl_weather::WeatherCase> = model
            .cases
            .iter()
            .map(|c| c.case.clone())
            .filter(|c| self.rules.iter().any(|r| r.applies(&c.name)))
            .collect();
        if cases.is_empty() {
            self.job.result = Some(Err(
                "none of the rules' weather cases is in the model".into()
            ));
            return;
        }
        // The line's calculation level (plan of 2026-11-15, phases 5 and
        // 6).
        let level = {
            let _s = crate::perf::span("run: calculation level");
            crate::calc_level::LevelInputs::of(model)
        };
        let level = match level {
            Ok(l) => l,
            Err(e) => {
                self.job.result = Some(Err(format!("not run: {e}")));
                return;
            }
        };
        let library = {
            let _s = crate::perf::span("run: the library copied");
            model.library.clone()
        };
        let rules = self.rules.clone();
        // What it runs on worked out with the job, off the window's thread
        // (2026-12-20: 85 ms of Run's frame on a country), from a copy of
        // the model sharing its line and what it keeps: the same part.
        let copy = {
            let _s = crate::perf::span("run: the model shared");
            model.shared_copy()
        };
        let (scope, ticked) = (self.scope.clone(), self.local);
        let gone = crate::check_ui::cases_not_in_project(model, &self.rules);
        let rest = self.not_taken(&model.line);
        let _s = crate::perf::span("run: the revision taken, the job started");
        let cancel = self.job.cancel_token();
        let asked = self.asked();
        self.job.start_at(ctx, model.revision(), asked, move || {
            let started = std::time::Instant::now();
            // The line with the local conditions when ticked (the wind for
            // strength).
            // On the scope's sections; with the structures flexible on the
            // whole line (each structure moves every wire at it).
            let on = RunOn::of(&copy, &scope, Reads::Own).flexible(level.level);
            let local = crate::local_solve::prepare(on.line(&copy.line), ticked, LOCAL.0);
            let line = local.line();
            let mut notes = on.notes();
            notes.extend(gone.notes());
            notes.extend(rest);
            notes.extend(local.notes());
            // At level 3 or 4 the structures set up once for every case.
            let at = level.prepare(line, &library, &cases);
            let flexible = at.setup.is_some();
            let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
            let plan = ohl_clearance::calculation::solves(
                &names,
                &rules,
                |r, c| r.applies(c),
                |r| r.calculation,
            );
            let run = OneSet {
                library: &library,
                rules: &rules,
                cases: &cases,
                plan: &plan,
                on: &on,
                cancel: &cancel,
            };
            let kept = |line: &ohl_line::Line, case: &ohl_weather::WeatherCase| {
                local.sections(line, &library, case)
            };
            let drawn = run.check(line, &at, &|id| on.checks(id), &kept)?;
            // The sections on routes of different parameters under each other
            // set (2026-12-30), solved on the part of the line they read: not
            // kept, as the last lines' solves are for the views.
            let takes = |s: &ohl_line::Section| {
                on.checks(&s.id) && rules.iter().any(|r| r.targets.takes(s))
            };
            let mut others = Vec::new();
            for again in ohl_clearance::parameter_sets::solves_again(line, &takes, flexible) {
                let at = level.prepare(&again.line, &library, &cases);
                let once = |line: &ohl_line::Line, case: &ohl_weather::WeatherCase| {
                    ohl_line::solve::solve_line(line, &library, case)
                };
                let theirs = |id: &str| again.set.sections.contains(id);
                let mut under = run.check(&again.line, &at, &theirs, &once)?;
                under.report.notes.extend(at.notes(&under.tally, None));
                others.push((again.set, under.report));
            }
            let OneSetReport {
                report,
                tally,
                change,
            } = drawn;
            let mut report = tension::worst_of_sets(line, report, others, flexible);
            notes.extend(at.notes(&tally, change.clone()));
            report.notes.splice(0..0, notes);
            local.finish(LOCAL.1, started.elapsed());
            crate::calc_level::record_run(
                &at,
                format!("Wire tensions, {} case(s)", cases.len()),
                line,
                started.elapsed(),
                &tally,
                change,
            );
            Ok(Report { report, rules })
        });
    }

    /// What the last check was computed from that changed since, or was
    /// asked otherwise than the window is set now, in words (`None`:
    /// nothing, or no report).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.job.out_of_date(model, USES, || self.asked())
    }

    /// The window.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        model: &mut Model,
        presets: &[crate::rule_editor::PluginPresets],
    ) -> Out {
        let mut out = Out::default();
        self.poll();
        if !self.open {
            out.marks = self.marks_change(|r| r.report.marks());
            return out;
        }
        let mut open = true;
        let mut run = false;
        let mut changed = false;
        let stale = self.out_of_date(model);
        let mut guide = None;
        help::window(
            ctx,
            crate::dockable::Panel::WireTensions,
            "Wire tensions",
            [860.0, 760.0],
            &mut open,
            |ui| {
                let why = self.why_not_run().or_else(|| self.scope.why_not_on(model));
                let scope_words =
                    check_ui::run_words(ctx, "wire-tensions", model, &self.scope, true, true);
                let rule_cases = model
                    .cases
                    .iter()
                    .filter(|c| self.rules.iter().any(|r| r.applies(&c.case.name)))
                    .count();
                let findings = match &self.job.result {
                    Some(Ok(r)) => Some(r.report.failures().count()),
                    _ => None,
                };
                // Two tabs (decided 2026-10-27): the setup scrolls, the
                // results fill theirs; Run in the footer, always visible.
                let tab = check_ui::tabs(
                    ui,
                    "wire-tensions-window",
                    findings,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, "wire-tensions-window", |ui| {
                        guide = guide.or(check_ui::section(
                            ui,
                            1,
                            "What it checks",
                            Some(GUIDE_SECTIONS[0]),
                        ));
                        help::explain(ui, WHAT_HELP.0, WHAT_HELP.1);
                        check_ui::how_computed(
                            ui,
                            "wire-tensions-window",
                            "The wires solved in each weather case of the rules; per span the tension at its most tensioned support (or the horizontal tension, as the rule says) against the rule's limit: its factor × the wire type's RTS, or its tension, or its catenary constant × the wire's bare weight per metre.",
                            help::tension_check,
                        );
                        ui.separator();
                        // The rules first, then the scope (decided
                        // 2026-11-12: the windows "better designed for a
                        // human", as the vertical clearances); the grey
                        // lines in the (?) of their section or field.
                        guide = guide.or(check_ui::section_help(
                            ui,
                            2,
                            "Rules",
                            Some(GUIDE_SECTIONS[1]),
                            Some(RULES_HELP),
                        ));
                        changed |= self.rules_ui(ui, model, presets, &mut out);
                        self.status_ui(ui);
                        ui.separator();
                        guide = guide.or(check_ui::section_help(
                            ui,
                            3,
                            "Scope",
                            Some(GUIDE_SECTIONS[2]),
                            Some(SCOPE_HELP),
                        ));
                        if check_ui::ScopePicker::new("wire-tensions-scope", &model.line)
                            .route_of(model, check_ui::Others::Ticked)
                            .wires(&mut self.scope, true)
                            .ui(ui)
                        {
                            changed = true;
                        }
                    }),
                    check_ui::Tab::Results => {
                        check_ui::results_area(ui, "wire-tensions-window", |ui| {
                            guide = guide.or(help::heading(
                                ui,
                                "Results",
                                "5-the-results-and-the-marks",
                            ));
                            self.results_ui(ui, &model.line, &stale, &mut run, &mut out);
                        })
                    }
                }
                help::footer(ui, "wire-tensions-window", |ui| {
                    let plan = check_ui::scope_plan(model, &self.scope, rule_cases);
                    let (clicked, switched) = self.footer(
                        ui,
                        &model.line,
                        LOCAL,
                        why.clone(),
                        "Solve each weather case of the rules and check the tension of every span against its allowed tension",
                        Some(scope_words),
                        plan,
                    );
                    run |= clicked;
                    changed |= switched;
                });
            },
        );
        self.open = open;
        out.guide = guide;
        if changed {
            self.save(model);
        }
        if run {
            self.start(model, ctx);
        }
        out.marks = self.marks_change(|r| r.report.marks());
        out
    }

    /// The rules in the shared rule table (decided 2026-10-28): one row
    /// each, the selected one's fields below it, the presets for this
    /// check (only their tension rules), Import / Export; whether one
    /// changed.
    fn rules_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        presets: &[crate::rule_editor::PluginPresets],
        out: &mut Out,
    ) -> bool {
        let part = crate::preset_cases::Part::Check(PresetCheck::Tension);
        let common = &mut self.common;
        // The lists offered, made once per version of the line.
        let check_ui::LineChoices {
            cases,
            groups,
            types,
            systems,
            ..
        } = common.choices.of(model);
        let circuits = &model.object_rows(crate::object_list::Kind::CircuitNames);
        let t = check_ui::RuleTable::new("wire-tension-rules", &mut common.rules, &[])
            .add(
                "A tension rule",
                "for every wire in every case; set its factor of the RTS",
                |n| TensionRule::blank(&format!("rule {}", n + 1)),
            )
            .presets(model, presets, part, |set| {
                set.tension_rules.iter().map(rule_text).collect()
            })
            .ui(ui, |ui, _, r| {
                let mut changed = false;
                egui::Grid::new("wire-tension-rule")
                    .num_columns(2)
                    .spacing(help::GRID_SPACING)
                    .show(ui, |ui| {
                        ui.label("Weather cases").on_hover_text(
                            "The weather cases this rule is checked in (none ticked: every case). \
                             Each case a rule names is solved once per calculation: more cases, a \
                             longer run.",
                        );
                        crate::menu::options_menu(
                            ui,
                            &crate::rule_table::cases_words(&r.cases),
                            |ui| {
                                changed |= crate::case_groups::pick_names(ui, groups, &mut r.cases);
                                changed |= ticks(ui, cases, &mut r.cases);
                            },
                        );
                        ui.end_row();
                        // How the wires are solved (decided 2026-11-01).
                        ui.label("Calculation").on_hover_text(
                            "How every wire is solved for this rule: each section's own \
                             calculation (the default), or a condition (initial, after creep, after \
                             load, max sag) and a method (ruling span, finite elements). Another \
                             calculation solves the rule's cases once more; finite elements are \
                             slower than ruling span.",
                        );
                        changed |= crate::rule_table::calculation_combo(
                            ui,
                            "tension-rule-calc",
                            &mut r.calculation,
                        );
                        ui.end_row();
                        // A limit other than a factor (a catenary constant or
                        // a tension, from a rule file): shown, kept as it is.
                        if r.since_version_2() {
                            ui.label("Limit");
                            ui.label(r.limit().describe()).on_hover_text(
                                "This rule limits the tension by a catenary constant (the \
                                 horizontal tension over the wire's bare weight per metre as \
                                 strung) or by a tension, set in its rule file: usage = tension / \
                                 allowed as for a factor. No solve time.",
                            );
                            ui.end_row();
                        }
                        ui.label("Factor of RTS").on_hover_text(if r.since_version_2() {
                            "Greyed: this rule's limit is the tension or the catenary constant of \
                             its rule file (Limit above); change it there."
                        } else {
                            "The allowed tension = this factor × the wire type's rated tensile \
                             strength (from the wire library). A smaller factor: more spans fail. \
                             No factor is given for you: take it from the regulation you work to. \
                             No solve time."
                        });
                        ui.horizontal(|ui| {
                            if r.since_version_2() {
                                ui.disable();
                            }
                            let mut f = r.factor;
                            let response = crate::style::field(
                                ui,
                                egui::DragValue::new(&mut f)
                                    .range(0.0..=1.0)
                                    .speed(0.005)
                                    .max_decimals(3),
                            );
                            if response.changed() {
                                r.factor = f;
                            }
                            changed |= response.drag_stopped() || response.lost_focus();
                            if r.factor <= 0.0 && !r.since_version_2() {
                                ui.label(
                                    egui::RichText::new("set the factor")
                                        .color(ui.visuals().warn_fg_color),
                                );
                            }
                        });
                        ui.end_row();
                        ui.label("Tension compared").on_hover_text(
                            "Maximum: the tension at the span's most tensioned support, its \
                             higher end (the default, the larger). Horizontal: the horizontal \
                             tension, the same along the span, never larger. A catenary-constant \
                             rule always compares the horizontal tension. No solve time.",
                        );
                        if r.catenary_constant.is_some() {
                            // Its measure is the horizontal tension, whatever
                            // the field says: shown as compared.
                            ui.add_enabled(false, egui::Label::new(r.measured().describe()));
                        } else {
                            egui::ComboBox::from_id_salt("wire-tension-measure")
                                .selected_text(r.measure.describe())
                                .show_ui(ui, |ui| {
                                    for m in [TensionMeasure::Max, TensionMeasure::Horizontal] {
                                        changed |= ui
                                            .selectable_value(&mut r.measure, m, m.describe())
                                            .changed();
                                    }
                                });
                        }
                        ui.end_row();
                        ui.label("Wires").on_hover_text(
                            "The wires the rule applies to: the wire types, electrical systems and \
                             circuits ticked. None ticked: every wire; a wire counts when it is in \
                             every list ticked. Fewer wires: fewer rows, nothing else changes.",
                        );
                        crate::menu::options_menu(ui, &r.targets.describe(), |ui| {
                            ui.label(egui::RichText::new("Wire types").strong());
                            changed |= ticks(ui, types, &mut r.targets.wire_types);
                            ui.label(egui::RichText::new("Electrical systems").strong());
                            changed |= ticks(ui, systems, &mut r.targets.systems);
                            ui.label(egui::RichText::new("Circuits").strong());
                            changed |= check_ui::circuit_ticks(ui, "wire_tensions", circuits, &mut r.targets.circuits);
                        });
                        ui.end_row();
                    });
                changed
            });
        common.table_done(ui, t, model, &mut out.plugin_preset)
    }

    /// The results: every span, the largest usage first.
    fn results_ui(
        &mut self,
        ui: &mut egui::Ui,
        line: &ohl_line::Line,
        stale: &Option<String>,
        run: &mut bool,
        out: &mut Out,
    ) {
        use check_ui::{Cell, Col};
        let report = match &self.common.job.result {
            None => {
                ui.label("Run to check every span.");
                return;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e.as_str());
                return;
            }
            Some(Ok(r)) => r,
        };
        if let Some(what) = stale {
            *run |= crate::revision::banner(ui, what, !self.job.running());
        }
        // The verdict (the shared banner), first: green when every span is
        // within its allowed tension, red with the highest usage.
        let failed = report.report.failures().count();
        let worst = report
            .report
            .rows
            .iter()
            .max_by(|a, b| a.usage.total_cmp(&b.usage));
        let text = match worst {
            Some(r) if failed > 0 => {
                let [n, most] = limit::pair(r.tension / 1000.0, r.allowed / 1000.0, 1);
                format!(
                    "✖ {failed} span{} × case above the allowed tension — worst {}: {n} kN of \
                     {most} kN ({} %), rule {}, case {}{}",
                    if failed == 1 { "" } else { "s" },
                    Cell::span(&r.section, r.span).text,
                    limit::percent(r.usage, 0),
                    report.rules[r.rule].name,
                    r.case,
                    r.under_words()
                )
            }
            Some(r) => format!(
                "✔ Every span within its allowed tension ({} spans × cases × rules; highest usage \
                 {:.0} %)",
                report.report.rows.len(),
                100.0 * r.usage
            ),
            None => "✖ Nothing checked: no span takes a rule's weather case".to_owned(),
        };
        if check_ui::verdict(
            ui,
            check_ui::Found::of(failed > 0 || worst.is_none(), true),
            &text,
            failed > 0,
            &report.report.notes,
        ) && let Some(r) = worst
        {
            out.go = Some(Selection::Span {
                section: r.section.clone(),
                span: r.span,
            });
            out.case = Some(r.case.clone());
        }
        check_ui::notes_fold(ui, "wire-tension-rows", &report.report.notes);
        // Every row, sorted, filtered, grouped by the user; a row clicked
        // selects its span and draws it in the row's weather case.
        // Built once per answer, not every frame.
        let key = (self.common.job.generation, report.report.rows.len());
        let rows = self
            .common
            .rows
            .get_or_build(key, || table_rows(report, line));
        let mut columns = vec![
            Col::text("Span"),
            Col::text("Rule"),
            Col::text("Case"),
            Col::num("Tension [kN]"),
            Col::num("Allowed [kN]"),
            Col::num("Usage [%]"),
            Col::text("Verdict"),
        ];
        // The set each worst is under, on a line with such sections.
        if several_sets(&report.report) {
            columns.push(Col::text("Parameters"));
        }
        if let Some(k) = check_ui::ResultTable::new("wire-tension-rows", columns)
            .rows_kept(rows)
            .group_by(&[1, 2, 0])
            .span_structures(0)
            .csv("wire-tensions-table.csv")
            .full_csv(
                "wire-tensions.csv",
                "Every row with every field (the span's structures, wire type, RTS, factor, \
             tensions in N, the point), as ohl tensions writes it",
                || report.report.csv(&report.rules, line),
            )
            .ui(ui)
        {
            let r = &report.report.rows[k];
            out.go = Some(Selection::Span {
                section: r.section.clone(),
                span: r.span,
            });
            out.case = Some(r.case.clone());
        }
    }
}

/// Whether some row is of a section on routes of different parameters.
fn several_sets(report: &TensionReport) -> bool {
    report.rows.iter().any(|r| r.under.is_some())
}

/// The results table's rows: one per span × case × rule.
fn table_rows(report: &Report, line: &ohl_line::Line) -> Vec<check_ui::Row> {
    use check_ui::Cell;
    let several = several_sets(&report.report);
    report
        .report
        .rows
        .iter()
        .map(|r| {
            let rule = &report.rules[r.rule];
            let under = r.under.as_deref().unwrap_or_default();
            let [n, most] = limit::pair(r.tension / 1000.0, r.allowed / 1000.0, 2);
            check_ui::Row::new(
                [
                    Cell::span(&r.section, r.span),
                    Cell::text(&rule.name),
                    Cell::text(ohl_clearance::calculation::label(&r.case, r.calculation)),
                    Cell::sorted(n, r.tension / 1000.0).bad(!r.passes()),
                    Cell::sorted(most, r.allowed / 1000.0),
                    Cell::sorted(limit::percent(r.usage, 1), 100.0 * r.usage).bad(!r.passes()),
                    Cell::text(if r.passes() { "pass" } else { "fail" }).bad(!r.passes()),
                ]
                .into_iter()
                .chain(several.then(|| Cell::text(under)))
                .collect(),
                !r.passes(),
            )
            .export(line.span_structures(&r.section, r.span))
        })
        .collect()
}

/// A rule in words: "ice: 0.5 × RTS, maximum (most tensioned support),
/// cases ice; every wire".
pub fn rule_text(r: &TensionRule) -> String {
    format!(
        "{}: {}, {}, {}; {}",
        r.name,
        r.limit().describe(),
        r.measured().describe(),
        if r.cases.is_empty() {
            "every case".to_owned()
        } else {
            format!("cases {}", r.cases.join(", "))
        },
        r.targets.describe()
    )
}

/// A tension rule as a row of the shared rule table.
impl check_ui::RuleRow for TensionRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }

    fn summary(&self, _: &[f64]) -> check_ui::Summary {
        check_ui::Summary {
            target: format!("tension, {}", self.measured().describe()),
            voltages: "-".into(),
            cases: crate::rule_table::cases_words(&self.cases),
            distance: if self.problem().is_some() {
                "not set".into()
            } else {
                self.limit().describe()
            },
            wires: self.targets.describe(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Use local conditions ticked is kept in the rule file's [check] and
    /// read back from it (decided 2026-11-03).
    #[test]
    fn use_local_conditions_is_kept_in_the_rule_file() {
        let mut w: WireTensionsWindow = crate::check_ui::with_rules(Vec::new());
        w.local = true;
        let text = w.rule_set().to_toml();
        assert!(text.contains("local = true"), "{text}");
        assert!(!text.contains("override"), "{text}");
        let back = RuleSet::parse(&text).unwrap();
        assert!(back.check.unwrap().local);
        // None ticked: no [check] at all.
        assert!(
            !WireTensionsWindow::default()
                .rule_set()
                .to_toml()
                .contains("[check]")
        );
    }

    /// Rules loaded that ask for the local conditions tick the switch;
    /// rules that say nothing never untick it.
    #[test]
    fn rules_loaded_tick_use_local_conditions_and_never_untick_it() {
        let set = |check: &str| {
            RuleSet::parse(&format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n{check}\
                 [[tension_rule]]\nname = \"invented 0.4\"\nfactor = 0.4\n"
            ))
            .unwrap()
        };
        let mut w = WireTensionsWindow::default();
        assert!(!w.take_local(&set("")) && !w.local);
        assert!(w.take_local(&set("[check]\nlocal = true\n")) && w.local);
        // Ticked already: nothing to say; nothing given: kept.
        assert!(!w.take_local(&set("[check]\nlocal = true\n")) && w.local);
        assert!(!w.take_local(&set("")) && w.local);
    }

    /// Every section a **user guide ↗** button opens is a heading of the
    /// window's own page (mdBook's anchors: lower case, spaces as `-`,
    /// punctuation dropped), the page in the book's summary.
    #[test]
    fn the_user_guide_buttons_open_the_pages_sections() {
        let root = crate::tests::root();
        let text = std::fs::read_to_string(root.join("docs").join(format!("{GUIDE}.md"))).unwrap();
        let anchors: Vec<String> = text
            .lines()
            .filter_map(|l| l.strip_prefix('#'))
            .map(|h| {
                h.trim_start_matches('#')
                    .trim()
                    .to_lowercase()
                    .chars()
                    .filter_map(|c| match c {
                        ' ' => Some('-'),
                        c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        for s in GUIDE_SECTIONS {
            assert!(anchors.iter().any(|x| x == s), "{s}: {anchors:?}");
        }
        let summary = std::fs::read_to_string(root.join("docs/SUMMARY.md")).unwrap();
        assert!(summary.contains(&format!("({GUIDE}.md)")), "{summary}");
    }

    use eframe::egui;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// Runs the check on `model` in the high wind (Use local conditions
    /// ticked or not) and waits for its report.
    fn run_high_wind(model: &Model, local: bool) -> Report {
        let ctx = egui::Context::default();
        let mut w: WireTensionsWindow = crate::check_ui::with_rules(vec![TensionRule {
            factor: 1.0,
            cases: vec!["high wind".into()],
            ..TensionRule::blank("invented 1.0")
        }]);
        w.local = local;
        w.start(model, &ctx);
        let started = std::time::Instant::now();
        loop {
            w.job.poll();
            if let Some(r) = w.job.result.take() {
                return r.unwrap();
            }
            assert!(started.elapsed().as_secs() < 120, "no answer in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Use local conditions (decided 2026-11-03): structure T2's wind for
    /// strength 1.5 makes the tensions of its spans in the high wind
    /// larger than with the switch unticked, the notes say so; ticked
    /// with no local conditions, the same tensions as unticked.
    #[test]
    fn local_wind_at_a_structure_raises_its_spans_tensions() {
        let mut model = crate::tests::synthetic();
        let t = |r: &Report, span: usize| {
            r.report
                .rows
                .iter()
                .find(|x| x.section == "S1" && x.span == span)
                .unwrap()
                .tension
        };
        let base = run_high_wind(&model, false);
        let same = run_high_wind(&model, true);
        assert_eq!(t(&same, 0), t(&base, 0));
        assert!(
            same.report
                .notes
                .iter()
                .any(|n| n.contains("no structure gives any")),
            "{:?}",
            same.report.notes
        );
        model
            .line
            .structures
            .iter_mut()
            .find(|s| s.id == "T2")
            .unwrap()
            .local
            .wind_static = Some(1.5);
        let with = run_high_wind(&model, true);
        for span in [0, 1] {
            assert!(
                t(&with, span) > t(&base, span) * 1.01,
                "span {span}: {} > {}",
                t(&with, span),
                t(&base, span)
            );
        }
        assert!(
            with.report
                .notes
                .iter()
                .any(|n| n.contains("1 structure(s), spans worst; solved again")),
            "{:?}",
            with.report.notes
        );
        // Unticked: the weather case as written.
        assert_eq!(t(&run_high_wind(&model, false), 0), t(&base, 0));
    }

    /// Checks › Wire tensions: a rule with an invented factor so small that
    /// every span fails; Run lists every span, the failures marked in the
    /// views at their most tensioned support; the rules kept in the rule
    /// file and read back; closed, the marks go.
    #[test]
    fn the_window_runs_marks_and_keeps_its_rules() {
        let model = crate::tests::synthetic();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 1200.0))
            .build_eframe(|_| crate::app::App::with_model(model, None));
        harness.run();
        harness.get_by_label("Checks").click();
        harness.run();
        harness.get_by_label("Wire tensions…").click();
        harness.run();
        let dir = crate::tests::place("tensions");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.tension-rules.ohlr");
        {
            let r = harness.state_mut().ready().unwrap();
            let w = &mut r.wire_tensions;
            assert!(w.open);
            assert!(w.why_not_run().is_some());
            w.file = Some(file.clone());
            w.rules = vec![TensionRule {
                factor: 0.01,
                ..TensionRule::blank("invented 0.01")
            }];
            w.save(&mut r.model);
        }
        let back = RuleSet::load(&file).unwrap();
        assert_eq!(back.tension_rules.len(), 1);
        assert_eq!(back.checks, [PresetCheck::Tension]);
        harness.run();
        harness.get_by_label("Run").click();
        let started = std::time::Instant::now();
        loop {
            harness.step();
            let r = harness.state_mut().ready().unwrap();
            if let Some(Ok(rep)) = &r.wire_tensions.job.result {
                let spans: usize = r
                    .model
                    .line
                    .sections
                    .iter()
                    .map(|s| s.points.len() - 1)
                    .sum();
                let cases = r.model.cases.len();
                assert_eq!(rep.report.rows.len(), spans * cases);
                assert_eq!(rep.report.failures().count(), spans * cases);
                break;
            }
            assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        harness.run();
        // The verdict first (2026-10-31), red: every span fails.
        harness.get_by_label_contains("above the allowed tension — worst");
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.marks_from, crate::app::MarksFrom::Tensions);
        assert!(!r.view3d.marks.is_empty());
        assert!(r.view3d.marks.iter().all(|(a, b)| a == b));
        assert_eq!(r.plan.marks.len(), r.view3d.marks.len());
        r.wire_tensions.open = false;
        harness.run();
        let r = harness.state_mut().ready().unwrap();
        assert!(r.view3d.marks.is_empty() && r.plan.marks.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
