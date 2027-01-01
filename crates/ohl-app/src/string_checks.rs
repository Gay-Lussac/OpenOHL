// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › **String checks…** (decided 2026-10-24): every string as
//! solved, by rules ([`ohl_clearance::strings`]) — its load against its
//! own maximum load, its swing against its own swing limits and the
//! rule's, and the suspension strings' uplift (going slack, or pushed
//! beyond their compression limit). Each rule: its weather cases, its
//! strings (suspension, strain or all; the voltages of their sections)
//! and what it checks. The rules are kept in the project as a rule file
//! (`<model>.string-rules.ohlr`, `[[string_rule]]` tables); a design-code
//! plugin's preset brings its string rules (only those). Run solves each
//! case of the rules in the background and lists every limit of every
//! string, failures first; the strings beyond a limit (else the worst)
//! are marked in the views while the window is open.

use crate::check_ui::ticks;

use eframe::egui;
use ohl_clearance::calculation::Calc;
use ohl_clearance::parameter_sets::{SolvedAgain, solves_again_of_strings};
use ohl_clearance::rules::{PresetCheck, RuleSet};
use ohl_clearance::strings::{self, Measure, Source, StringKind, StringReport, StringRule};
use ohl_document::limit;
use ohl_line::solve::SectionShape;

use crate::check_help as help;
use crate::check_ui;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};
use crate::selection::Selection;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// The window's page and section of the manual, opened by its **String checks:
/// user guide ↗** (help pages' pattern § 1).
pub const HELP: (&str, &str) = ("user-guide/string-checks", "string-checks");

/// Its **Use local conditions**: the wind taken, the check's name for
/// the run times, what the wind is for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Strength,
    "string-checks",
    "the strings' loads against their resistance",
);

/// A check's answer: the report and the rules it was made with.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// The rows and notes.
    pub report: StringReport,
    /// The rules checked.
    pub rules: Vec<StringRule>,
}

/// What the window asks of the app.
#[derive(Default)]
pub struct Out {
    /// Go to a structure.
    pub go: Option<Selection>,
    /// New marks to draw (a new report, or the window opened again);
    /// `Some(empty)`: take them off.
    pub marks: Option<Vec<[f64; 3]>>,
    /// A design-code plugin's preset loaded (its plugin, the preset): its
    /// weather cases missing from the model to add.
    pub plugin_preset: Option<(String, ohl_io::codes::RulePresetChecked)>,
}

/// The String checks window.
#[derive(Default)]
pub struct StringChecksWindow {
    /// Its rules, their file, its run ([`check_ui::RulesWindow`]).
    pub common: check_ui::RulesWindow<StringRule, Report>,
}

impl std::ops::Deref for StringChecksWindow {
    type Target = check_ui::RulesWindow<StringRule, Report>;

    fn deref(&self) -> &Self::Target {
        &self.common
    }
}

impl std::ops::DerefMut for StringChecksWindow {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.common
    }
}

impl check_ui::WindowRule for StringRule {
    const PART: PresetCheck = PresetCheck::Strings;
    const NAME: &'static str = "String checks";
    const FILE: &'static str = "string-rules.ohlr";
    type Extra = ();

    /// One rule checking the strings' own limits and uplift in every case.
    fn first() -> Vec<Self> {
        vec![StringRule::blank("the strings' own limits")]
    }

    fn list(set: &mut RuleSet) -> &mut Vec<Self> {
        &mut set.string_rules
    }

    fn why_not(&self) -> Option<String> {
        self.problem()
    }
}

/// The solves of the wires under one parameter set ([`OneSet::solve`]).
struct OneSet<'a> {
    library: &'a ohl_cables::Library,
    rules: &'a [StringRule],
    cases: &'a [ohl_weather::WeatherCase],
    /// Each weather case (its place) once per calculation its rules ask.
    plan: &'a [(usize, Calc)],
    on: &'a RunOn,
    cancel: &'a ohl_core::budget::CancelToken,
}

/// A weather case (its place) solved by one calculation: the sections and the
/// fixed posts' loads (their ratings).
struct Solve {
    case: usize,
    calc: Calc,
    shapes: Vec<SectionShape>,
    posts: Vec<ohl_line::post::PostLoad>,
}

/// What [`OneSet::solve`] gives.
#[derive(Default)]
struct Solves {
    /// The rigid solves.
    solves: Vec<Solve>,
    /// Those at calculation level 3 or 4.
    at_level: Vec<Solve>,
    /// The sections not solved.
    notes: Vec<String>,
    tally: ohl_loads::LevelTally,
}

/// What [`OneSet::check`] gives.
struct OneSetReport {
    report: StringReport,
    /// The largest change of level 3 or 4 against rigid, in words.
    change: Option<String>,
}

/// The sections of a line solved in a weather case.
type Sections = Vec<Result<SectionShape, ohl_line::LineError>>;

impl OneSet<'_> {
    /// The sections `takes` says of `line` (each under one set) solved in each
    /// case at the calculation level `at`; at level 2 by `rigid`.
    fn solve(
        &self,
        line: &ohl_line::Line,
        at: &ohl_loads::CheckLevel,
        takes: &dyn Fn(&str) -> bool,
        rigid: &dyn Fn(&ohl_line::Line, &ohl_weather::WeatherCase) -> Sections,
    ) -> Result<Solves, String> {
        let mut out = Solves::default();
        let budget = ohl_loads::default_budget().cancel_token(self.cancel.clone());
        for &(k, calc) in self.plan {
            if self.cancel.is_cancelled() {
                return Err("cancelled".into());
            }
            let case = &self.cases[k];
            let line = ohl_clearance::calculation::line_for(line, calc);
            let label = ohl_clearance::calculation::label(&case.name, calc);
            let (still, level3) = if at.setup.is_some() {
                let s = at.solve(&line, self.library, case, &budget);
                out.tally.add(&s);
                let f = s.flexible().map(<[_]>::to_vec);
                (s.rigid, f)
            } else {
                (rigid(&line, case), None)
            };
            let mut keep = |results: Sections, what: &str| {
                let (mut shapes, failed) = self.on.exact_of(&line, results);
                let failed = failed.into_iter().filter(|(id, _)| takes(id));
                out.notes.extend(failed.map(|(id, e)| {
                    format!(
                        "{}: \"{label}\"{what}: section {id} not solved: {e}",
                        ohl_clearance::not_checked::MARK
                    )
                }));
                shapes.retain(|s| takes(&s.section));
                Solve {
                    case: k,
                    calc,
                    shapes,
                    posts: Vec::new(),
                }
            };
            out.solves.push(keep(still, ""));
            if let Some(f) = level3 {
                let tag = format!(" (level {})", at.level.number());
                out.at_level.push(keep(f, &tag));
            }
        }
        Ok(out)
    }

    /// The fixed posts' loads of the line as drawn put to its solves, and what
    /// the check does not look at taken out of them; the jumpers whose own pull
    /// is missing added to `own_pull`.
    fn held(
        &self,
        line: &ohl_line::Line,
        solves: &mut Solves,
        own_pull: &mut ohl_loads::own_pull::OwnPull,
    ) {
        let on = self.on;
        for s in solves.solves.iter_mut().chain(&mut solves.at_level) {
            let case = &self.cases[s.case];
            let line = ohl_clearance::calculation::line_for(line, s.calc);
            own_pull.add(&line, self.library, case, &case.name, s.shapes.iter());
            if !on.reads_targets() {
                s.shapes.retain(|s| on.checks(&s.section));
            }
            s.posts = ohl_loads::post_sets::post_loads(&line, self.library, case, &s.shapes);
            if on.reads_targets() {
                // The strings and posts of the sections checked, with what the
                // others put on them.
                let held = on.strings(&line, &s.shapes);
                for shape in &mut s.shapes {
                    on.keep_strings(&line, shape, &held);
                }
                s.posts.retain(|p| on.checks_post(&line, p));
            }
        }
    }

    /// [`OneSet::held`] of the sections of `line` solved `again` under another
    /// set of theirs, beside those `drawn`: the posts that they reach.
    fn held_again(
        &self,
        line: &ohl_line::Line,
        again: &SolvedAgain,
        solves: &mut Solves,
        drawn: &Solves,
        own_pull: &mut ohl_loads::own_pull::OwnPull,
    ) {
        let on = self.on;
        let mut posts = strings::PostsAgain::of(line, again);
        for (theirs, drawn) in [
            (&mut solves.solves, &drawn.solves),
            (&mut solves.at_level, &drawn.at_level),
        ] {
            for s in theirs {
                again.keep(&mut s.shapes);
                let same = |d: &&Solve| (d.case, d.calc) == (s.case, s.calc);
                let beside = (drawn.iter().find(same)).map_or(&[][..], |d| &d.shapes);
                let (case, of) = (&self.cases[s.case], [beside, &s.shapes]);
                s.posts = posts.loads(self.library, case, s.calc, of, own_pull);
                if on.reads_targets() {
                    let mut held = on.strings(line, beside);
                    held.extend(on.strings(&again.line, &s.shapes));
                    for shape in &mut s.shapes {
                        on.keep_strings(&again.line, shape, &held);
                    }
                    s.posts.retain(|p| on.checks_post(line, p));
                }
            }
        }
    }

    /// The check of `line` (each section under one set) by the solves
    /// `solves`, at calculation level 3 or 4 the worse of these and `at_level`.
    fn check(
        &self,
        line: &ohl_line::Line,
        at: &ohl_loads::CheckLevel,
        solves: &[Solve],
        at_level: &[Solve],
    ) -> OneSetReport {
        let check = |solved: &[Solve]| {
            let name = |s: &Solve| self.cases[s.case].name.as_str();
            let views: Vec<(&str, Calc, &[SectionShape])> = (solved.iter())
                .map(|s| (name(s), s.calc, s.shapes.as_slice()))
                .collect();
            let posts: Vec<strings::PostCase> = (solved.iter())
                .map(|s| (name(s), s.calc, s.posts.as_slice()))
                .collect();
            strings::check_one_set(line, &views, &posts, self.rules, &Default::default())
        };
        let (mut report, mut change) = (check(solves), None);
        if at.setup.is_some() {
            (report, change) = strings::envelope(report, check(at_level), at.level.number());
        }
        OneSetReport { report, change }
    }
}

impl StringChecksWindow {
    /// Starts a check: each weather case of the rules solved in the
    /// background (as the line is), every string checked.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if let Some(why) = self.why_not_run().or_else(|| self.scope.why_not_on(model)) {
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
        let level = match crate::calc_level::LevelInputs::of(model) {
            Ok(l) => l,
            Err(e) => {
                self.job.result = Some(Err(format!("not run: {e}")));
                return;
            }
        };
        // What it runs on worked out with the job, off the window's thread, as
        // the wire tensions' (2026-12-31: 0.3 to 0.6 s of Run's frame on a
        // country).
        let copy = model.shared_copy();
        let (scope, ticked) = (self.scope.clone(), self.local);
        let library = model.library.clone();
        let rules = self.rules.clone();
        let cancel = self.job.cancel_token();
        let gone = crate::check_ui::cases_not_in_project(model, &rules);
        let rest = self.not_taken(&model.line);
        let asked = self.asked();
        self.job.start_at(ctx, model.revision(), asked, move || {
            let started = std::time::Instant::now();
            // The line with the local conditions when ticked.
            // On the scope's sections and those hanging beside them (a post
            // holding wires of two routes is loaded by both); with the
            // structures flexible on the whole line.
            let on = RunOn::of(&copy, &scope, Reads::Structures).flexible(level.level);
            let local = crate::local_solve::prepare(on.line(&copy.line), ticked, LOCAL.0);
            let line = local.line();
            let mut notes = on.notes();
            notes.extend(gone.notes());
            notes.extend(rest);
            notes.extend(local.notes());
            // At level 3 the structures set up once for every case.
            let at = level.prepare(line, &library, &cases);
            let flexible = at.setup.is_some();
            // Each case once per calculation its rules ask (2026-11-01).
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
            // The jumpers whose own pull is missing (2026-12-29).
            let mut own_pull = ohl_loads::own_pull::OwnPull::default();
            let kept = |line: &ohl_line::Line, case: &ohl_weather::WeatherCase| {
                local.sections(line, &library, case)
            };
            let mut drawn = run.solve(line, &at, &|_| true, &kept)?;
            run.held(line, &mut drawn, &mut own_pull);
            let mut report = run.check(line, &at, &drawn.solves, &drawn.at_level);
            on.drop_free_posts(line, &mut report.report.notes);
            // The sections on routes of different parameters under each other
            // set (2026-12-31), solved on the part of the line they read; of
            // the other routes' those whose strings are looked at.
            let takes = |s: &ohl_line::Section| on.exact(&s.id) && on.takes(&s.id);
            let mut others = Vec::new();
            for again in solves_again_of_strings(line, &takes, flexible) {
                let at = level.prepare(&again.line, &library, &cases);
                let once = |line: &ohl_line::Line, case: &ohl_weather::WeatherCase| {
                    ohl_line::solve::solve_line(line, &library, case)
                };
                let theirs = |id: &str| again.takes(id);
                let mut under = run.solve(&again.line, &at, &theirs, &once)?;
                run.held_again(line, &again, &mut under, &drawn, &mut own_pull);
                let mut found = run.check(&again.line, &at, &under.solves, &under.at_level);
                (found.report.notes).extend(at.notes(&under.tally, None));
                found.report.notes.extend(under.notes);
                others.push((again.set, found.report));
            }
            let (tally, change) = (drawn.tally, report.change);
            notes.extend(drawn.notes);
            let mut report = strings::worst_of_sets(line, report.report, others, &rules, flexible);
            notes.extend(at.notes(&tally, change.clone()));
            // The jumpers' loads where they are estimated (2026-12-28).
            notes.extend(ohl_loads::jumper_notes::estimate_note(line, &|s| {
                on.checks_at(s)
            }));
            notes.extend(ohl_loads::own_pull::notes(
                line,
                &own_pull,
                ohl_loads::own_pull::Of::Strings,
                &|s| on.checks_at(s),
            ));
            report.notes.splice(0..0, notes);
            local.finish(LOCAL.1, started.elapsed());
            crate::calc_level::record_run(
                &at,
                format!("String checks, {} case(s)", cases.len()),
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
        help::window(
            ctx,
            crate::dockable::Panel::StringChecks,
            "String checks",
            [860.0, 760.0],
            &mut open,
            |ui| {
                let why = self.why_not_run().or_else(|| self.scope.why_not_on(model));
                let scope_words =
                    check_ui::run_words(ctx, "string-checks", model, &self.scope, true, true);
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
                    "string-checks-window",
                    findings,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, "string-checks-window", |ui| {
                        crate::help::guide_button(ui, "String checks", HELP);
                        check_ui::section(ui, 1, "What it checks", None);
                        help::explain(
                            ui,
                            "Every string as solved, per weather case: its load and swing against its limits, the \
                             suspension strings' uplift.",
                            "Run solves the line in each weather case of the rules and takes every \
                             string as solved, at every point of the sections of the rule's kind \
                             and voltages. Load: its axial force against its own maximum load (the \
                             string's, else its insulator's) divided by the rule's strength factor \
                             where the rating is a failing load; a rating stated as a design value \
                             (already divided by the material factor) is compared as given. A \
                             failing load with no strength factor is compared as given and \
                             described above the results (what EN 50341-1 asks, what to do); a \
                             rating that does not say what it is is read as a failing load. Own \
                             swing: its swing from straight \
                             down, across and along the line, against its own swing limits; the \
                             rule's swing limits are checked besides where the rule gives them. \
                             Uplift: a suspension string fails when it goes slack, or is pushed \
                             beyond the compression it may take. No limit is built in: they are \
                             the strings' own and the rules'.",
                        );
                        check_ui::how_computed(
                            ui,
                            "string-checks-window",
                            "The wires solved in each weather case of the rules; per string its axial force, its swing across and along the line, and whether it goes slack.",
                            help::string_check,
                        );
                        ui.separator();
                        check_ui::section(ui, 2, "Scope", None);
                        if check_ui::ScopePicker::new("string-checks-scope", &model.line)
                            .route_of(model, check_ui::Others::Ticked)
                            .wires(&mut self.scope, true)
                            .ui(ui)
                        {
                            changed = true;
                        }
                        ui.label(
                            egui::RichText::new(
                                "Each rule gives its own strings, voltages and weather cases besides (3 Rules).",
                            )
                            .small()
                            .weak(),
                        );
                        ui.separator();
                        check_ui::section(ui, 3, "Rules", None);
                        changed |= self.rules_ui(ui, model, presets, &mut out);
                        self.status_ui(ui);
                    }),
                    check_ui::Tab::Results => {
                        check_ui::results_area(ui, "string-checks-window", |ui| {
                            self.results_ui(ui, &stale, &mut run, &mut out);
                        })
                    }
                }
                help::footer(ui, "string-checks-window", |ui| {
                    let plan = check_ui::scope_plan(model, &self.scope, rule_cases);
                    let (clicked, switched) = self.footer(
                        ui,
                        &model.line,
                        LOCAL,
                        why.clone(),
                        "Solve each weather case of the rules and check every string",
                        Some(scope_words),
                        plan,
                    );
                    run |= clicked;
                    changed |= switched;
                });
            },
        );
        self.open = open;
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
    /// check (only their string rules), Import / Export; whether one
    /// changed.
    fn rules_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        presets: &[crate::rule_editor::PluginPresets],
        out: &mut Out,
    ) -> bool {
        let part = crate::preset_cases::Part::Check(PresetCheck::Strings);
        let common = &mut self.common;
        // The lists offered, made once per version of the line.
        let check_ui::LineChoices {
            cases,
            groups,
            voltages_or_zero: voltages,
            ..
        } = common.choices.of(model);
        let t = check_ui::RuleTable::new("string-check-rules", &mut common.rules, voltages)
            .heads("Checks", "Strings")
            .add(
                "A string rule",
                "for every string in every case: their own limits and uplift",
                |n| StringRule::blank(&format!("rule {}", n + 1)),
            )
            .presets(model, presets, part, |set| {
                set.string_rules.iter().map(rule_text).collect()
            })
            .ui(ui, |ui, _, r| {
                let mut changed = false;
                egui::Grid::new("string-check-rule")
                    .num_columns(2)
                    .spacing(help::GRID_SPACING)
                    .show(ui, |ui| {
                        ui.label("Weather cases");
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
                        ui.label("Calculation");
                        changed |= crate::rule_table::calculation_combo(
                            ui,
                            "string-rule-calc",
                            &mut r.calculation,
                        );
                        ui.end_row();
                        ui.label("Strings");
                        egui::ComboBox::from_id_salt("string-check-kind")
                            .selected_text(r.strings.describe())
                            .show_ui(ui, |ui| {
                                for kind in
                                    [StringKind::All, StringKind::Suspension, StringKind::Strain]
                                {
                                    changed |= ui
                                        .selectable_value(&mut r.strings, kind, kind.describe())
                                        .changed();
                                }
                            });
                        ui.end_row();
                        ui.label("Voltages");
                        changed |= crate::rule_table::voltages_menu(
                            ui,
                            voltages,
                            &mut r.voltages,
                            "None ticked: every voltage (0 kV: earth wires)",
                        );
                        ui.end_row();
                        ui.label("Checks");
                        ui.horizontal_wrapped(|ui| {
                            changed |= ui
                                .checkbox(&mut r.load, "load")
                                .on_hover_text("The strings' own maximum load")
                                .changed();
                            changed |= ui
                                .checkbox(&mut r.swing, "own swing")
                                .on_hover_text("The strings' own swing limits")
                                .changed();
                            changed |= ui
                                .checkbox(&mut r.uplift, "uplift")
                                .on_hover_text(
                                    "Suspension strings going slack, or pushed beyond the \
                                     compression they may take",
                                )
                                .changed();
                        });
                        ui.end_row();
                        ui.label("Rule's swing limits");
                        ui.horizontal_wrapped(|ui| {
                            for (label, v) in [
                                ("vertical", &mut r.max_swing_deg),
                                ("across", &mut r.max_swing_across_deg),
                                ("along", &mut r.max_swing_along_deg),
                            ] {
                                changed |= angle(ui, label, v);
                            }
                        });
                        ui.end_row();
                        // Decided 2026-12-06: optional; none is 1, said
                        // in the results.
                        ui.label("Strength factor");
                        changed |= strength(ui, &mut r.strength_factor);
                        ui.end_row();
                    });
                changed
            });
        common.table_done(ui, t, model, &mut out.plugin_preset)
    }

    /// The results: every limit of every string, failures first.
    fn results_ui(
        &mut self,
        ui: &mut egui::Ui,
        stale: &Option<String>,
        run: &mut bool,
        out: &mut Out,
    ) {
        let report = match &self.common.job.result {
            None => {
                ui.label("Run to check every string.");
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
        // The verdict (the shared banner): green when every limit is met,
        // red with the worst (the rows come failures first, then the
        // largest usage).
        let failed = report.report.failures().count();
        let worst = report.report.rows.first();
        let text = match worst {
            Some(r) if failed > 0 => format!(
                "✖ {failed} limit{} beyond — worst {} {}: {} {}, rule {}, case {}{}",
                if failed == 1 { "" } else { "s" },
                r.structure,
                r.string,
                r.measure.describe(),
                against(r),
                report.rules[r.rule].name,
                r.case,
                r.under_words()
            ),
            Some(_) => format!(
                "✔ Every string within its limits ({} limits × strings × cases)",
                report.report.rows.len()
            ),
            None => "✖ Nothing checked: no string takes a rule's limit".to_owned(),
        };
        if check_ui::verdict(
            ui,
            check_ui::Found::of(failed > 0 || worst.is_none(), true),
            &text,
            failed > 0,
            &report.report.notes,
        ) && let Some(r) = worst
        {
            out.go = Some(Selection::Structure(r.structure.clone()));
        }
        // No strength factor (decided 2026-12-06; described 2026-12-08):
        // said above the results, not folded, while a rule compares a
        // load with a failing load as given.
        if let Some(w) = report.report.strength_warning(&report.rules) {
            ui.colored_label(crate::check_help::note_colour(ui, &w), &w);
        }
        // What was assumed and left out, folded above the table.
        check_ui::notes_fold(ui, "string-check-rows", &report.report.notes);
        // Every row, sorted, filtered, grouped by the user; a row clicked
        // goes to its structure.
        use check_ui::Col;
        // Built once per answer, not every frame.
        let key = (self.common.job.generation, report.report.rows.len());
        let rows = self.common.rows.get_or_build(key, || table_rows(report));
        let mut columns = vec![
            Col::text("String"),
            Col::text("Kind"),
            Col::text("Rule"),
            Col::text("Case"),
            Col::text("Check"),
            Col::num("Value"),
            Col::num("Limit"),
            Col::text("From"),
            Col::num("Usage [%]"),
            Col::text("Verdict"),
        ];
        // The set each worst is under, on a line with such sections.
        if several_sets(&report.report) {
            columns.push(Col::text("Parameters"));
        }
        if let Some(k) = check_ui::ResultTable::new("string-check-rows", columns)
        .rows_kept(rows)
        .group_by(&[2, 3, 0, 4])
        .csv("string-checks-table.csv")
        .full_csv(
            "string-checks.csv",
            "Every row with every field (section, point, forces in N, the point), as ohl strings \
             writes it",
            || report.report.csv(&report.rules),
        )
        .ui(ui)
        {
            out.go = Some(Selection::Structure(
                report.report.rows[k].structure.clone(),
            ));
        }
    }
}

/// Whether some row is of a string on routes of different parameters.
fn several_sets(report: &StringReport) -> bool {
    report.rows.iter().any(|r| r.under.is_some())
}

/// The results table's rows: one per limit × string × case.
fn table_rows(report: &Report) -> Vec<check_ui::Row> {
    use check_ui::Cell;
    let several = several_sets(&report.report);
    report
        .report
        .rows
        .iter()
        .map(|r| {
            let rule = &report.rules[r.rule];
            let share = || Cell::sorted(limit::percent(r.usage, 1), 100.0 * r.usage);
            let (value, limit, usage) = match r.measure {
                Measure::Load | Measure::Cantilever | Measure::Compression => {
                    let [n, most] = limit::pair(r.value / 1000.0, r.limit / 1000.0, 2);
                    (
                        Cell::sorted(format!("{n} kN"), r.value),
                        Cell::sorted(format!("{most} kN"), r.limit),
                        share(),
                    )
                }
                Measure::Uplift => (
                    Cell::sorted(format!("{:.2} kN", r.value / 1000.0), r.value),
                    Cell::text(r.uplift_words()),
                    Cell::num(None, 1),
                ),
                _ => {
                    let [angle, most] = limit::pair(r.value, r.limit, 1);
                    (
                        Cell::sorted(format!("{angle}°"), r.value),
                        Cell::sorted(format!("{most}°"), r.limit),
                        share(),
                    )
                }
            };
            let under = r.under.as_deref().unwrap_or_default();
            check_ui::Row::new(
                [
                    Cell::text(format!("{} {}", r.structure, r.string)),
                    Cell::text(if r.strain { "strain" } else { "suspension" }),
                    Cell::text(&rule.name),
                    Cell::text(ohl_clearance::calculation::label(&r.case, r.calculation)),
                    Cell::text(r.measure.describe()),
                    value.bad(!r.pass),
                    limit,
                    Cell::text(limit_from(r, rule)),
                    usage.bad(!r.pass),
                    Cell::text(if r.pass { "pass" } else { "fail" }).bad(!r.pass),
                ]
                .into_iter()
                .chain(several.then(|| Cell::text(under)))
                .collect(),
                !r.pass,
            )
        })
        .collect()
}

/// Where a row's limit comes from, in words: "string", "rule", a failing
/// load divided by the rule's strength factor "string / 2", or a design
/// value compared as given "string (design value)".
fn limit_from(r: &strings::StringRow, rule: &StringRule) -> String {
    let rating = r.measure.is_force() && r.measure != Measure::Uplift;
    match r.source {
        Source::Rule => "rule".to_owned(),
        Source::String if rating && r.rating == Some(ohl_structures::RatingKind::DesignValue) => {
            "string (design value)".to_owned()
        }
        Source::String if rating && rule.strength_factor.is_some() => {
            format!("string / {}", r.divided_by(rule))
        }
        Source::String => "string".to_owned(),
    }
}

/// A row's value against its limit, in words: "52.1 kN of 40.0 kN (130 %)",
/// "62.0° of 45.0°", "slack".
fn against(r: &strings::StringRow) -> String {
    match r.measure {
        Measure::Load | Measure::Cantilever | Measure::Compression => {
            let [n, most] = limit::pair(r.value / 1000.0, r.limit / 1000.0, 1);
            format!("{n} kN of {most} kN ({} %)", limit::percent(r.usage, 0))
        }
        Measure::Uplift => r.uplift_words().to_owned(),
        _ => {
            let [angle, most] = limit::pair(r.value, r.limit, 1);
            format!("{angle}° of {most}°")
        }
    }
}

/// The rule's optional strength factor (none: 1, the ratings as given);
/// whether it changed.
fn strength(ui: &mut egui::Ui, v: &mut Option<f64>) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let mut on = v.is_some();
        if ui
            .checkbox(&mut on, "ratings divided by")
            .on_hover_text(STRENGTH_HELP)
            .changed()
        {
            *v = on.then_some(v.unwrap_or(2.0));
            changed = true;
        }
        match v.as_mut() {
            Some(x) => {
                let r =
                    crate::style::field(ui, egui::DragValue::new(x).range(1.0..=10.0).speed(0.05));
                changed |= r.drag_stopped() || r.lost_focus();
            }
            None => {
                ui.label(egui::RichText::new("none (1): failing loads compared as given").weak());
            }
        }
    });
    changed
}

/// The strength factor's hover.
const STRENGTH_HELP: &str = "The partial factor γM on the strings' and posts' mechanical \
    ratings given as failing loads: every such load limit (maximum load, cantilever, \
    compression, tension, the compression limit for uplift) is the rating divided by it. A \
    rating stated as a design value (already divided) is compared as given. Not ticked: 1 — a \
    failing load is then compared as given, and the results describe it: EN 50341-1:2001, 10.7 \
    (p. 132) asks at least 2.0 on the specified mechanical failing load.";

/// An optional angle typed in, degrees (empty: none); whether it changed.
fn angle(ui: &mut egui::Ui, label: &str, v: &mut Option<f64>) -> bool {
    let mut on = v.is_some();
    let mut changed = false;
    if ui.checkbox(&mut on, label).changed() {
        *v = on.then_some(v.unwrap_or(45.0));
        changed = true;
    }
    if let Some(x) = v.as_mut() {
        let r = crate::style::field(
            ui,
            egui::DragValue::new(x)
                .range(0.1..=180.0)
                .speed(0.5)
                .suffix("°"),
        );
        changed |= r.drag_stopped() || r.lost_focus();
    }
    changed
}

/// A rule in words: "wind: suspension strings, every voltage, cases
/// wind*; load, swing (the strings' own; ≤ 60° across), uplift".
pub fn rule_text(r: &StringRule) -> String {
    format!(
        "{}: {}, {}, {}; {}",
        r.name,
        r.strings.describe(),
        if r.voltages.is_empty() {
            "every voltage".to_owned()
        } else {
            r.voltages
                .iter()
                .map(|v| format!("{v} kV"))
                .collect::<Vec<_>>()
                .join(", ")
        },
        if r.cases.is_empty() {
            "every case".to_owned()
        } else {
            format!("cases {}", r.cases.join(", "))
        },
        r.describe_checks()
    )
}

/// A string rule as a row of the shared rule table.
impl check_ui::RuleRow for StringRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }

    fn summary(&self, _: &[f64]) -> check_ui::Summary {
        check_ui::Summary {
            target: self.strings.describe().to_owned(),
            voltages: crate::rule_table::voltages_words(&self.voltages),
            cases: crate::rule_table::cases_words(&self.cases),
            distance: self.describe_checks(),
            wires: "strings".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// Checks › String checks: opened from the menu with one rule (the
    /// strings' own limits and uplift); an INVENTED rule of 0.1° across
    /// the line (not from any code) fails the suspension strings at
    /// angles; Run lists the rows, the failures marked; the rules kept in
    /// the rule file and read back; closed, the marks go.
    #[test]
    fn the_window_runs_marks_and_keeps_its_rules() {
        let model = crate::tests::synthetic();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 1200.0))
            .build_eframe(|_| crate::app::App::with_model(model, None));
        harness.run();
        harness.get_by_label("Checks").click();
        harness.run();
        harness.get_by_label("String checks…").click();
        harness.run();
        let dir = crate::tests::place("strings");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.string-rules.ohlr");
        {
            let r = harness.state_mut().ready().unwrap();
            let w = &mut r.string_checks;
            assert!(w.open);
            assert_eq!(w.rules, vec![StringRule::blank("the strings' own limits")]);
            w.file = Some(file.clone());
            w.rules.push(StringRule {
                strings: StringKind::Suspension,
                max_swing_across_deg: Some(0.1),
                ..StringRule::blank("invented 0.1° across")
            });
            w.save(&mut r.model);
        }
        let back = RuleSet::load(&file).unwrap();
        assert_eq!(back.string_rules.len(), 2);
        assert_eq!(back.checks, [PresetCheck::Strings]);
        harness.run();
        harness.get_by_label("Run").click();
        let started = std::time::Instant::now();
        loop {
            harness.step();
            let r = harness.state_mut().ready().unwrap();
            if let Some(Ok(rep)) = &r.string_checks.job.result {
                assert!(rep.report.failures().count() > 0);
                assert!(
                    rep.report
                        .failures()
                        .all(|x| x.rule == 1 && x.measure == Measure::SwingAcross),
                    "{:?}",
                    rep.report.failures().next()
                );
                break;
            }
            assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        harness.run();
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.marks_from, crate::app::MarksFrom::Strings);
        assert!(!r.view3d.marks.is_empty());
        r.string_checks.open = false;
        harness.run();
        let r = harness.state_mut().ready().unwrap();
        assert!(r.view3d.marks.is_empty() && r.plan.marks.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
