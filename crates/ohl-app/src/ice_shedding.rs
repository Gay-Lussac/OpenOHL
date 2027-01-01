// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › **Ice shedding…** (roadmap O13, decided 2026-11-02: the
//! simplified method; since 2026-12-28 the wire followed over time too,
//! [`over_time`]; built, in active development, not approved yet):
//! the conductor jump when the ice drops ([`ohl_clearance::ice_shedding`]).
//! The rules are kept in the project as a rule file
//! (`<model>.ice-shedding-rules.ohlr`, `[[ice_shedding_rule]]` tables; a
//! design-code plugin's preset brings its ice shedding rules). Run solves
//! each iced case of the rules (and, for a rule shedding every span, its
//! bare case) in the background; per span of the wires named, the jumped
//! wire against each other wire of its span and of the two neighbouring
//! spans (those the jump brings closer; decided 2026-12-06): the
//! clearance before and after, the required, the smallest margin first. A row clicked selects
//! its span drawn in its iced case. The 3D view's layer *Ice shedding*
//! draws the jumped spans (red where a clearance is short) while the
//! window is open. A run is saved in Checks › Performed checks.

mod over_time;

use crate::check_ui::ticks;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use eframe::egui;
use ohl_clearance::check_scope::{line_by, method_words};
use ohl_clearance::ice_shedding::{
    self as engine, IceSheddingReport, IceSheddingRule, Method, Shedding,
};
use ohl_clearance::rules::{self, CheckScope, PairVoltage, PresetCheck, RuleSet};
use ohl_session::reports::CheckReport;
use serde_json::json;

use crate::check_help as help;
use crate::check_ui;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};
use crate::selection::Selection;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// The window's page and section of the manual, opened by its **Ice shedding:
/// user guide ↗** (help pages' pattern § 1).
pub const HELP: (&str, &str) = ("user-guide/ice-shedding", "ice-shedding");

/// Its **Use local conditions**: the wind taken, the check's name for
/// the run times, what the wind is for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Strength,
    "ice-shedding",
    "the wires' tensions and sags before and after the ice drops",
);

/// Its id in the library of performed checks.
pub const CHECK_ID: &str = "ohl.ice-shedding";

/// The id of the window's body, tabs and footer.
const WINDOW: &str = "ice-shedding-window";

/// The room *Save in Performed checks* takes under the table, px.
const SAVE_BELOW: f32 = 48.0;

/// What the rule file's `[check]` asks besides the scope and the local
/// conditions, taken as `ohl ice-shedding` takes it (2026-12-28; before,
/// neither did and nothing said so). Shown under the scope, with a button
/// that takes it out; the window sets neither.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FileAsks {
    /// Every section solved by this method (`"fe"`, `"rs"`), its own
    /// condition kept.
    method: Option<String>,
    /// The weather cases run (`*` `?` wildcards); none: every one.
    cases: Vec<String>,
}

impl FileAsks {
    /// As a `[check]` of its own.
    fn check(&self) -> CheckScope {
        CheckScope {
            method: (self.method.as_deref()).and_then(|m| rules::parse_method(m).ok()),
            cases: self.cases.clone(),
            ..CheckScope::default()
        }
    }

    /// The weather cases of `model`, those run first; how many run.
    fn cases(&self, model: &Model) -> (Vec<ohl_weather::WeatherCase>, usize) {
        let all = model.cases.iter().map(|c| c.case.clone()).collect();
        self.check().cases_first(all)
    }

    /// Whether weather case `name` is run.
    fn runs(&self, name: &str) -> bool {
        self.cases.is_empty() || self.check().takes_case(name)
    }

    /// Its line under the scope; whether it was taken out.
    fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut words = Vec::new();
        if let Some(m) = self.check().method {
            words.push(format!("every section solved by {}", method_words(m)));
        }
        if !self.cases.is_empty() {
            words.push(format!("only the weather cases {}", self.cases.join(", ")));
        }
        if words.is_empty() {
            return false;
        }
        ui.horizontal(|ui| {
            ui.label(format!("The rule file also asks: {}.", words.join("; ")));
            ui.button("Take it out")
                .on_hover_text(
                    "Each section by its own calculation and every weather case of the rules \
                     again: written into the rule file ([check] method and cases)",
                )
                .clicked()
        })
        .inner
        .then(|| *self = Self::default())
        .is_some()
    }
}

impl check_ui::CheckExtra for FileAsks {
    fn read(check: &CheckScope) -> Self {
        Self {
            method: check.method.map(|m| rules::method_name(m).to_owned()),
            cases: check.cases.clone(),
        }
    }

    fn write(&self, check: &mut CheckScope) {
        let own = self.check();
        check.method = own.method;
        check.cases = own.cases;
    }

    fn asked(&self, asked: crate::revision::Asked) -> crate::revision::Asked {
        asked.the("what the rule file asks besides its scope", self)
    }
}

/// A check's answer: the report and the rules it was made with.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// The rows, jumped spans and notes.
    pub report: IceSheddingReport,
    /// The rules checked.
    pub rules: Vec<IceSheddingRule>,
}

/// What the window asks of the app.
#[derive(Default)]
pub struct Out {
    /// Go to a span.
    pub go: Option<Selection>,
    /// The weather case of the row clicked: the span drawn in it.
    pub case: Option<String>,
    /// A design-code plugin's preset loaded (its plugin, the preset): its
    /// weather cases missing from the model to add.
    pub plugin_preset: Option<(String, ohl_io::codes::RulePresetChecked)>,
    /// What the 3D view draws changed (a new report, the window closed).
    pub overlay: Option<Overlay>,
}

/// What the views draw of a report.
pub type Overlay = check_ui::Overlay<Report>;

/// The Ice shedding window.
#[derive(Default)]
pub struct IceSheddingWindow {
    /// Its rules, their file, its run ([`check_ui::RulesWindow`]).
    pub common: check_ui::RulesWindow<IceSheddingRule, Arc<Report>>,
    /// Save in Performed checks.
    saving: crate::field_saved::Saving,
    /// A report saved: the command the app applies.
    pub apply: Option<(String, ohl_session::Command)>,
    /// The jumps over time of a run with the rules as they are.
    expected: over_time::Expected,
    /// The table shown.
    shown: over_time::Shown,
    /// The rows of the heights and of the strings, by the answer's count.
    heights: check_ui::CachedRows<u64>,
    strings: check_ui::CachedRows<u64>,
}

impl std::ops::Deref for IceSheddingWindow {
    type Target = check_ui::RulesWindow<IceSheddingRule, Arc<Report>>;

    fn deref(&self) -> &Self::Target {
        &self.common
    }
}

impl std::ops::DerefMut for IceSheddingWindow {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.common
    }
}

impl check_ui::WindowRule for IceSheddingRule {
    const PART: PresetCheck = PresetCheck::IceShedding;
    const NAME: &'static str = "Ice shedding";
    const FILE: &'static str = "ice-shedding-rules.ohlr";
    const RULES_AT: &'static str = " (3 Rules)";
    type Extra = FileAsks;

    fn list(set: &mut RuleSet) -> &mut Vec<Self> {
        &mut set.ice_shedding_rules
    }

    fn why_not(&self) -> Option<String> {
        self.problem()
    }
}

impl IceSheddingWindow {
    /// Why the check cannot run (none: it can).
    pub fn why_not_run(&self, model: &Model) -> Option<String> {
        if let Some(why) = self.common.why_not_run() {
            return Some(why);
        }
        if !model
            .cases
            .iter()
            .filter(|c| c.case.has_ice() && self.extra.runs(&c.case.name))
            .any(|c| self.rules.iter().any(|r| r.applies(&c.case.name)))
        {
            return Some("none of the rules' weather cases has ice (3 Rules)".into());
        }
        if let Some(r) = self.rules.iter().find(|r| {
            r.bare
                .as_ref()
                .is_some_and(|b| !model.cases.iter().any(|c| &c.case.name == b))
        }) {
            return Some(format!(
                "\"{}\": its bare case is not a weather case of the model (3 Rules)",
                r.name
            ));
        }
        self.scope.why_not_on(model)
    }

    /// The iced cases × rules to run.
    fn work(&self, model: &Model) -> usize {
        model
            .cases
            .iter()
            .filter(|c| c.case.has_ice() && self.extra.runs(&c.case.name))
            .map(|c| {
                self.rules
                    .iter()
                    .filter(|r| r.applies(&c.case.name))
                    .count()
            })
            .sum()
    }

    /// Starts a check: each iced case of the rules (and the bare cases
    /// asked) solved in the background, every span checked.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if let Some(why) = self.why_not_run(model) {
            self.job.result = Some(Err(format!("not run: {why}")));
            return;
        }
        let (cases, checked) = self.extra.cases(model);
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let (scope, ticked) = (self.scope.clone(), self.local);
        let method = self.extra.check().method;
        let taken = (self.extra.check()).taken_notes(
            &model.line,
            model.cases.iter().map(|c| c.case.name.as_str()),
        );
        let library = model.library.clone();
        let rules = self.rules.clone();
        self.saving.stale = None;
        // How long this run is expected to take, for the next one's.
        let asked = self.asked();
        let pace = self.expected.pace();
        let cancel = self.job.cancel_token();
        let gone = crate::check_ui::cases_not_in_project(model, &rules);
        let told = Arc::new(over_time::Told::default());
        let say = told.clone();
        self.job.tell(move |elapsed| say.progress(elapsed));
        self.job.start_at(ctx, model.revision(), asked, move || {
            let started = std::time::Instant::now();
            // The line with the local conditions when ticked.
            // On the scope's sections, and those hanging beside them.
            let on = RunOn::of(&copy, &scope, Reads::Structures);
            let targets = on.targets(&copy.line);
            let dynamic = rules.iter().any(|r| r.method == Method::Dynamic);
            let expected = (dynamic.then(|| {
                engine::over_time::expected(&engine::Ask {
                    line: on.line(&copy.line),
                    library: &library,
                    rules: &rules,
                    cases: &cases,
                    checked,
                    solved: &[],
                    failed: &[],
                    filter: &Default::default(),
                    keep: on.checked(),
                    targets: targets.as_ref(),
                })
            }))
            .flatten();
            let by = line_by(on.line(&copy.line), method);
            let local = crate::local_solve::prepare(&by, ticked, LOCAL.0);
            drop(by);
            drop(copy);
            let line = local.line();
            let (plan, mut notes) = engine::solves(&rules, &cases, checked);
            notes.splice(0..0, on.notes().into_iter().chain(local.with_reference()));
            notes.extend(gone.notes());
            notes.extend(taken);
            told.solves.store(plan.len(), Ordering::Relaxed);
            let mut shapes = Vec::new();
            let mut missing = Vec::new();
            for (case, calc) in &plan {
                if cancel.is_cancelled() {
                    return Err("cancelled".into());
                }
                let l = ohl_clearance::calculation::line_for(line, *calc);
                let (solved, failed) = on.exact_of(&l, local.sections(&l, &library, case));
                missing.extend(failed.into_iter().map(|(id, e)| engine::Failed {
                    label: ohl_clearance::calculation::label(&case.name, *calc),
                    section: id.to_owned(),
                    why: e.to_string(),
                }));
                shapes.push(solved);
                told.solved.fetch_add(1, Ordering::Relaxed);
            }
            let solved: Vec<engine::Solved<'_>> = plan
                .iter()
                .zip(&shapes)
                .map(|((c, k), s)| (c, *k, s.as_slice()))
                .collect();
            let ask = engine::Ask {
                line,
                library: &library,
                rules: &rules,
                cases: &cases,
                checked,
                solved: &solved,
                failed: &missing,
                filter: &Default::default(),
                keep: on.checked(),
                targets: targets.as_ref(),
            };
            // Exit clause: seconds for a long line; for the jumps over time
            // some times what is expected.
            let limit = engine::over_time::planned(&ask)
                .map_or(std::time::Duration::from_secs(600), |p| p.time_limit());
            let budget = ohl_core::budget::Budget::new()
                .time_limit(limit)
                .cancel_token(cancel.clone());
            let mut report = engine::check_told(&ask, &told.jumps, &budget)?;
            report.notes.splice(0..0, notes);
            local.finish(LOCAL.1, started.elapsed());
            pace.took(started.elapsed(), expected);
            Ok(Arc::new(Report { report, rules }))
        });
    }

    /// What the last check was computed from that changed since, or was
    /// asked otherwise than the window is set now, in words (`None`:
    /// nothing, or no report).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.job.out_of_date(model, USES, || self.asked())
    }

    /// The saved run `r` shown (its rules and results), with what changed
    /// since it was saved.
    pub fn load_saved(&mut self, r: &CheckReport, model: &Model) -> Result<(), String> {
        let text = r
            .parameters
            .get("rules")
            .and_then(serde_json::Value::as_str)
            .ok_or("the saved run has no rules")?;
        let rules = RuleSet::parse(text)?.ice_shedding_rules;
        let report: IceSheddingReport =
            serde_json::from_value(r.results.get("report").cloned().unwrap_or_default())
                .map_err(|e| format!("the saved results: {e}"))?;
        if report.rows.iter().any(|x| x.rule >= rules.len()) {
            return Err("the saved results name a rule not saved".into());
        }
        self.job.stop();
        self.rules.clone_from(&rules);
        // The scope and the tick it was run with (saved since 2026-12-24;
        // before, the window's stay: its notes say what it covers).
        if let Some(s) = crate::field_saved::part(&r.parameters, "scope") {
            self.scope = s;
        }
        if let Some(l) = crate::field_saved::part(&r.parameters, "local") {
            self.local = l;
        }
        self.extra = crate::field_saved::part(&r.parameters, "file_asks").unwrap_or_default();
        let asked = self.asked();
        self.job
            .stamp
            .set(crate::revision::saved_revision(&r.parameters, model), asked);
        self.job.result = Some(Ok(Arc::new(Report { report, rules })));
        self.job.generation += 1;
        self.loaded = true;
        self.saving.stale = crate::field_saved::changed_since(r, model);
        self.saving.name = r.id.clone();
        self.open = true;
        Ok(())
    }

    /// The run shown as report `name` of the performed checks.
    fn check_report(&self, model: &Model, name: &str) -> Result<CheckReport, String> {
        let Some(Ok(a)) = &self.job.result else {
            return Err("run it first".into());
        };
        crate::revision::refuse_to_save(self.out_of_date(model))?;
        let failed = a.report.failures().count();
        let summary = format!(
            "{} pair{} × case × rule, {failed} below the required clearance after the jump",
            a.report.rows.len(),
            if a.report.rows.len() == 1 { "" } else { "s" }
        ) + &crate::run_on::after_summary(&a.report.notes);
        let rules = check_ui::only(a.rules.clone());
        crate::field_saved::report(
            model,
            (CHECK_ID, "Ice shedding"),
            name,
            summary,
            json!({
                "version": crate::field_saved::SAVED_VERSION,
                "loads_per": self.job.stamp.loads_per(model).as_str(),
                "rules": rules.to_toml(),
                // (The window's are the run's: refused above otherwise.)
                "scope": self.scope,
                "local": self.local,
                "file_asks": self.extra,
            }),
            json!({ "report": serde_json::to_value(&a.report).map_err(|e| e.to_string())? }),
        )
    }

    /// The window.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        model: &mut Model,
        presets: &[crate::rule_editor::PluginPresets],
    ) -> Out {
        let mut out = Out::default();
        self.job.poll();
        if !self.open {
            let stale = self.out_of_date(model).is_some();
            out.overlay = self.overlay_change(stale);
            return out;
        }
        let mut open = true;
        let mut run = false;
        let mut changed = false;
        let stale = self.out_of_date(model);
        help::window(
            ctx,
            crate::dockable::Panel::IceShedding,
            "Ice shedding",
            [980.0, 760.0],
            &mut open,
            |ui| {
                let why = self.why_not_run(model);
                let scope_words = check_ui::run_words(ctx, WINDOW, model, &self.scope, true, true);
                let findings = match &self.job.result {
                    Some(Ok(r)) => Some(r.report.failures().count()),
                    _ => None,
                };
                let tab = check_ui::tabs(
                    ui,
                    WINDOW,
                    findings,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, WINDOW, |ui| {
                        crate::help::guide_button(ui, "Ice shedding", HELP);
                        check_ui::section(ui, 1, "What it checks", None);
                        help::explain(
                            ui,
                            "The jump of a wire when its ice drops, against the other wires of \
                             its span and of the neighbouring spans (phase to phase, phase to \
                             earth wire): the clearance after the jump against the rule's \
                             distance.",
                            "Simplified method: the static rise from the iced to the bare \
                             position at rest, times the rule's rebound factor, is added to the \
                             iced position. One span shedding alone (the default) holds the \
                             span's iced tension — at rest the bare wire rises the most so; \
                             every span shedding solves the line in the bare case. The other \
                             wires keep their ice. Followed over time (a rule's Method): the wire \
                             moves by its weight and its pull from the moment the ice falls, up \
                             and aside, with no factor; it takes far longer. When the rule gives \
                             no rebound factor, it is 2.25 with one span shedding (our own value, \
                             above every one of our trials) and 2 with every span (one mass on a \
                             spring, undamped). Neither is a published factor nor an upper bound \
                             for a wire; a rule may give its own. NOT ON THE SAFE SIDE: with \
                             every span shedding the jump can be well above 2 times the rise; one \
                             span alone does not stand for every span at once where the spans of \
                             a section are unequal (there: followed over time); the simplified \
                             method leaves out that the wire swings aside; another line's \
                             wires, the jumpers and the structures are not measured \
                             (said in the results). Built, in active development, not approved \
                             yet.",
                        );
                        let over_time = self.rules.iter().any(|r| r.method == Method::Dynamic);
                        check_ui::how_computed(
                            ui,
                            WINDOW,
                            "Simplified: each iced case of the rules solved; per span of the wires named the \
                             rise Δ (bare less iced at rest) and the jumped wire, iced + k Δ; the \
                             shortest distance from it to each other wire of the span and of \
                             the neighbouring spans near the shared structures (segment \
                             against segment, to the surfaces: the jumped wire bare, the other \
                             iced). Followed over time: the section as point masses joined by \
                             elastic bars, let go as the ice falls from one span, from each in \
                             turn and from every span at once; the least distance at any moment, \
                             and the greatest heights and pulls.",
                            |ui| {
                                help::ice_jump(ui);
                                if over_time {
                                    help::ice_jump_over_time(ui);
                                }
                            },
                        );
                        ui.separator();
                        check_ui::section(ui, 2, "Scope", None);
                        if check_ui::ScopePicker::new("ice-shedding-scope", &model.line)
                            .route_of(model, check_ui::Others::Ticked)
                            .wires(&mut self.scope, true)
                            .ui(ui)
                        {
                            changed = true;
                        }
                        changed |= self.extra.ui(ui);
                        ui.label(
                            egui::RichText::new(
                                "The wires that shed; the other wires of their spans are checked \
                                 against in any case. Each rule gives its own wires and iced \
                                 cases besides (3 Rules).",
                            )
                            .small()
                            .weak(),
                        );
                        ui.separator();
                        check_ui::section(ui, 3, "Rules", None);
                        changed |= self.rules_ui(ui, model, presets, &mut out);
                        self.status_ui(ui);
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| {
                        self.results_ui(ui, model, &stale, &mut run, &mut out);
                    }),
                }
                let work = self.work(model);
                let asked = self.asked();
                let IceSheddingWindow {
                    common, expected, ..
                } = self;
                let jumps = expected.of(ui.ctx(), model, common, asked);
                help::footer(ui, WINDOW, |ui| {
                    let mut plan = check_ui::scope_plan(model, &self.scope, work);
                    plan.time = jumps;
                    let (clicked, switched) = self.footer(
                        ui,
                        &model.line,
                        LOCAL,
                        why.clone(),
                        "Solve each iced case of the rules and check every span's jump against \
                         the other wires of its span and of the neighbouring spans",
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
        let stale = self.out_of_date(model).is_some();
        out.overlay = self.overlay_change(stale);
        out
    }

    /// The rules in the shared rule table; whether one changed.
    fn rules_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        presets: &[crate::rule_editor::PluginPresets],
        out: &mut Out,
    ) -> bool {
        let part = crate::preset_cases::Part::Check(PresetCheck::IceShedding);
        let common = &mut self.common;
        // The lists offered, made once per version of the line.
        let check_ui::LineChoices {
            cases,
            groups,
            voltages,
            types,
            systems,
            ..
        } = common.choices.of(model);
        let circuits = &model.object_rows(crate::object_list::Kind::CircuitNames);
        let t = check_ui::RuleTable::new("ice-shedding-rules", &mut common.rules, voltages)
            .add(
                "An ice shedding rule",
                "every wire, one span shedding alone; set its rebound factor and distance",
                |n| IceSheddingRule::blank(&format!("rule {}", n + 1)),
            )
            .presets(model, presets, part, |set| {
                set.ice_shedding_rules.iter().map(rule_text).collect()
            })
            .ui(ui, |ui, k, r| {
                rule_fields(
                    ui,
                    k,
                    r,
                    cases,
                    groups,
                    voltages,
                    (types, systems, circuits),
                )
            });
        common.table_done(ui, t, model, &mut out.plugin_preset)
    }

    /// The results: the verdict, the notes, every pair (the smallest
    /// margin first), Save in Performed checks.
    fn results_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        stale: &Option<String>,
        run: &mut bool,
        out: &mut Out,
    ) {
        use check_ui::Cell;
        let report = match &self.job.result {
            None => {
                ui.label("Run to check every span.");
                return;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e.as_str());
                return;
            }
            Some(Ok(r)) => r.clone(),
        };
        if let Some(what) = stale {
            *run |= crate::revision::banner(ui, what, !self.job.running());
        } else if let Some(what) = &self.saving.stale {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("Saved run: {what} changed since it was saved."),
            );
        }
        let failed = report.report.failures().count();
        let worst = report.report.rows.first();
        let none_closer = report.report.none_closer();
        let text = match worst {
            Some(r) if failed > 0 => {
                let d = ohl_clearance::written::decimals(r.after, r.required, 2);
                format!(
                    "✖ {failed} pair{} × case below the required clearance after the jump — \
                     worst {} to {} span {}: {:.d$} m of {:.d$} m ({}, rule {}, case {})",
                    if failed == 1 { "" } else { "s" },
                    Cell::span(&r.section, r.span).text,
                    r.other,
                    r.other_span + 1,
                    r.after,
                    r.required,
                    match &r.over_time {
                        Some(w) => over_time::when_words(w),
                        None => format!("jump {:.2} m", r.jump),
                    },
                    report.rules[r.rule].name,
                    r.case
                )
            }
            Some(r) => format!(
                "✔ Every clearance kept after the jump ({} pairs × cases × rules; smallest \
                 margin {:.2} m)",
                report.report.rows.len(),
                r.margin()
            ),
            None if none_closer => {
                "✔ No jump brings a wire closer to another one (only wires of neighbouring spans \
                 hang beside those checked: see the notes)"
                    .to_owned()
            }
            None => {
                "✖ Nothing checked: no span of the rules' wires with another wire in it".to_owned()
            }
        };
        if check_ui::verdict(
            ui,
            // (None closer: no distance was compared with its requirement.)
            check_ui::Found::of(
                failed > 0 || (worst.is_none() && !none_closer),
                worst.is_some(),
            ),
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
        check_ui::notes_fold(ui, WINDOW, &report.report.notes);
        // The heights and pulls, where a wire was followed over time.
        if report.report.over_time.iter().any(|j| !j.spans.is_empty()) {
            over_time::pick(ui, &mut self.shown);
        } else {
            self.shown = Default::default();
        }
        match self.shown {
            over_time::Shown::Distances => self.distances_ui(ui, model, &report, out),
            over_time::Shown::Heights => {
                let line = &model.line;
                let build = || over_time::height_rows(&report, line);
                let rows = self.heights.get_or_build(self.job.generation, build);
                if let Some(k) =
                    check_ui::ResultTable::new("ice-shedding-heights", over_time::height_cols())
                        .rows_kept(rows)
                        .no_filter()
                        .group_by(&[1, 2])
                        .span_structures(0)
                        .csv("ice-shedding-heights.csv")
                        .below(SAVE_BELOW)
                        .ui(ui)
                    && let Some((span, case)) = over_time::span_of(&report, k)
                {
                    out.go = Some(span);
                    out.case = Some(case);
                }
            }
            over_time::Shown::Strings => {
                let build = || over_time::string_rows(&report);
                let rows = self.strings.get_or_build(self.job.generation, build);
                if let Some(k) =
                    check_ui::ResultTable::new("ice-shedding-strings", over_time::string_cols())
                        .rows_kept(rows)
                        .no_filter()
                        .group_by(&[0, 2, 3, 4])
                        .csv("ice-shedding-strings.csv")
                        .below(SAVE_BELOW)
                        .ui(ui)
                {
                    out.go = over_time::structure_of(&report, k);
                }
            }
        }
        // Save in Performed checks.
        ui.separator();
        if let Some(name) = self.saving.ui(ui, model) {
            let r = self.check_report(model, &name).map(|report| {
                self.apply = Some((format!("saved the ice shedding check {name}"), report.put()));
            });
            self.saving.outcome(&name, &r);
        }
    }

    /// The table of the distances.
    fn distances_ui(&mut self, ui: &mut egui::Ui, model: &Model, report: &Report, out: &mut Out) {
        use check_ui::Col;
        // Built once per answer, not every frame.
        let key = (self.job.generation, report.report.rows.len());
        let line = &model.line;
        // Two columns more where a wire was followed over time.
        let timed = report.report.rows.iter().any(|r| r.over_time.is_some());
        let rows = self
            .rows
            .get_or_build(key, || table_rows(report, line, timed));
        let when = timed.then(|| {
            [
                Col::text("Shed").tip("Followed over time: the spans that shed when it is nearest"),
                Col::num("Time [s]").tip("Followed over time: when, seconds after the ice fell"),
            ]
        });
        let id = if timed {
            "ice-shedding-rows-over-time"
        } else {
            "ice-shedding-rows"
        };
        if let Some(k) = check_ui::ResultTable::new(
            id,
            [
                Col::text("Span"),
                Col::text("Other wire"),
                Col::text("Rule"),
                Col::text("Case"),
                Col::num("Rise [m]").tip("The largest static rise, iced to bare at rest"),
                Col::num("Jump [m]").tip(
                    "The rule's rebound factor × the rise; followed over time, the greatest \
                     height",
                ),
                Col::num("Before [m]").tip("The clearance with both wires iced"),
                Col::num("After [m]").tip("The clearance with the wire jumped"),
                Col::num("Required [m]"),
                Col::num("At [%]").tip("Where along the span, in plan"),
            ]
            .into_iter()
            .chain(when.into_iter().flatten())
            .chain([Col::text("Verdict")])
            .collect(),
        )
        .rows_kept(rows)
        .below(SAVE_BELOW)
        .group_by(&[2, 3, 0])
        .span_structures(0)
        .other_span_structures(1)
        .csv("ice-shedding-table.csv")
        .full_csv(
            "ice-shedding.csv",
            "Every row with every field (both spans' structures, the bare case, the factor, \
             the margin, the closest points), as ohl ice-shedding writes it",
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

/// A rule in words: "drop: k = 1.5, one span alone (tension held), 2 m;
/// cases glaze ice; every wire".
pub fn rule_text(r: &IceSheddingRule) -> String {
    format!(
        "{}: {}, distance {}, {}; {}",
        r.name,
        r.jump_words(),
        crate::rule_table::distance_words(&r.distance),
        cases_words(r),
        r.targets.describe()
    )
}

/// The iced and bare cases of a rule, in words.
fn cases_words(r: &IceSheddingRule) -> String {
    let iced = if r.cases.is_empty() {
        "every case with ice".to_owned()
    } else {
        r.cases.join(", ")
    };
    let bare = match &r.bare {
        Some(b) => format!("bare: {b}"),
        None => "bare: the iced case without ice".to_owned(),
    };
    match r.calculation {
        Some(k) => format!("{iced} ({bare}), {}", k.label()),
        None => format!("{iced} ({bare})"),
    }
}

/// An ice shedding rule as a row of the shared rule table.
impl check_ui::RuleRow for IceSheddingRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }

    fn summary(&self, _: &[f64]) -> check_ui::Summary {
        check_ui::Summary {
            target: match self.method {
                Method::Simplified => {
                    format!("jump × {}, {}", self.factor, self.shedding.as_str())
                }
                Method::Dynamic => "jump over time".into(),
            },
            voltages: "-".into(),
            cases: cases_words(self),
            distance: crate::rule_table::distance_words(&self.distance),
            wires: self.targets.describe(),
        }
    }
}

/// A rule's fields; whether one changed.
fn rule_fields(
    ui: &mut egui::Ui,
    k: usize,
    r: &mut IceSheddingRule,
    cases: &[String],
    groups: &[ohl_weather::CaseGroup],
    voltages: &[f64],
    (types, systems, circuits): (&[String], &[String], &crate::object_list::Rows),
) -> bool {
    let mut changed = false;
    egui::Grid::new("ice-shedding-rule")
        .num_columns(2)
        .spacing(help::GRID_SPACING)
        .show(ui, |ui| {
            ui.label("Iced cases");
            crate::menu::options_menu(
                ui,
                &if r.cases.is_empty() {
                    "every case with ice".to_owned()
                } else {
                    r.cases.join(", ")
                },
                |ui| {
                    ui.label(
                        egui::RichText::new(
                            "None ticked: every case with ice; a case without ice is skipped",
                        )
                        .small()
                        .weak(),
                    );
                    changed |= crate::case_groups::pick_names(ui, groups, &mut r.cases);
                    changed |= ticks(ui, cases, &mut r.cases);
                },
            );
            ui.end_row();
            ui.label("Bare case");
            let bare_text = r
                .bare
                .clone()
                .unwrap_or_else(|| "the iced case without its ice".into());
            egui::ComboBox::from_id_salt(("ice-shedding-bare", k))
                .selected_text(bare_text)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(&mut r.bare, None, "the iced case without its ice")
                        .changed();
                    for c in cases {
                        changed |= ui
                            .selectable_value(&mut r.bare, Some(c.clone()), c)
                            .changed();
                    }
                });
            ui.end_row();
            ui.label("Calculation");
            changed |=
                crate::rule_table::calculation_combo(ui, "ice-shedding-calc", &mut r.calculation);
            ui.end_row();
            ui.label("Method");
            egui::ComboBox::from_id_salt(("ice-shedding-method", k))
                .selected_text(r.method.describe())
                .show_ui(ui, |ui| {
                    for m in [Method::Simplified, Method::Dynamic] {
                        changed |= ui
                            .selectable_value(&mut r.method, m, m.describe())
                            .changed();
                    }
                });
            ui.end_row();
            // (Followed over time, each span alone and every span are always
            // calculated, and no factor is used.)
            if r.method == Method::Dynamic {
                changed |= over_time::damping_fields(ui, r);
            }
            if r.method == Method::Simplified {
                ui.label("Spans shedding");
                ui.horizontal(|ui| {
                    let before = r.shedding;
                    for s in [Shedding::One, Shedding::All] {
                        changed |= ui
                            .selectable_value(&mut r.shedding, s, s.describe())
                            .changed();
                    }
                    // (A factor nobody changed goes with the choice; one of
                    // your own stays.)
                    if r.factor == before.default_factor() {
                        r.factor = r.shedding.default_factor();
                    }
                });
                ui.end_row();
                ui.label("Rebound factor k");
                ui.horizontal(|ui| {
                    let mut f = r.factor;
                    let resp = crate::style::field(
                        ui,
                        egui::DragValue::new(&mut f)
                            .range(0.0..=10.0)
                            .speed(0.01)
                            .max_decimals(3),
                    );
                    if resp.changed() {
                        r.factor = f;
                    }
                    changed |= resp.drag_stopped() || resp.lost_focus();
                    if r.factor <= 0.0 {
                        ui.label(
                            egui::RichText::new(format!(
                                "a factor above 0 ({} by default)",
                                r.shedding.default_factor()
                            ))
                            .color(ui.visuals().warn_fg_color),
                        );
                    }
                });
                ui.end_row();
            }
            ui.label("Distance");
            changed |= crate::requirement_ui::requirement_ui(
                ui,
                ("ice-shedding-distance", k),
                &mut r.distance,
                voltages,
            );
            ui.end_row();
            ui.label("Pair voltage");
            egui::ComboBox::from_id_salt(("ice-shedding-pair", k))
                .selected_text(pair_words(r.pair_voltage))
                .show_ui(ui, |ui| {
                    for p in [
                        PairVoltage::Higher,
                        PairVoltage::Sum,
                        PairVoltage::Difference,
                    ] {
                        changed |= ui
                            .selectable_value(&mut r.pair_voltage, p, pair_words(p))
                            .changed();
                    }
                });
            ui.end_row();
            ui.label("Wires that shed");
            crate::menu::options_menu(ui, &r.targets.describe(), |ui| {
                ui.label(
                    egui::RichText::new(
                        "None ticked: every wire; a wire counts when it is in every list ticked",
                    )
                    .small()
                    .weak(),
                );
                ui.label(egui::RichText::new("Wire types").strong());
                changed |= ticks(ui, types, &mut r.targets.wire_types);
                ui.label(egui::RichText::new("Electrical systems").strong());
                changed |= ticks(ui, systems, &mut r.targets.systems);
                ui.label(egui::RichText::new("Circuits").strong());
                changed |=
                    check_ui::circuit_ticks(ui, "ice_shedding", circuits, &mut r.targets.circuits);
            });
            ui.end_row();
        });
    // What each setting does to the results (settings explain their
    // effect).
    if r.method == Method::Dynamic {
        over_time::explain(ui);
        return changed;
    }
    help::explain(
        ui,
        "The jump is k × the static rise; k = 1 is the bare wire at rest, a larger k a higher \
         overshoot and a smaller clearance after the jump.",
        "Spans shedding — one span alone: the iced tension held (the neighbouring iced spans \
         hold it through the strings), the largest rise at rest, one solve per iced case. \
         Every span: the line solved also in the bare case (one solve more per iced case), the \
         tension drops and the rise at rest is smaller, but the wire overshoots it by more: the \
         factor 2 is too small there, and in sections of unequal spans no factor of this \
         size covers the short ones, NOT ON THE SAFE SIDE. One span alone does not cover them \
         there either: have the wire followed over time (Method). Bare case: its loads give the bare \
         wire's \
         weight (one span) or the bare line (every span); the iced case without its ice keeps \
         its temperature. Pair voltage: the voltage the distance is read at for a distance by \
         voltage. No value is built in: the factor from a published source, the distance from \
         your regulation.",
    );
    changed
}

/// A pair voltage in words.
fn pair_words(p: PairVoltage) -> &'static str {
    match p {
        PairVoltage::Higher => "the higher of the two",
        PairVoltage::Sum => "the sum of both",
        PairVoltage::Difference => "the voltage between them",
    }
}

/// The 3D layer: each jumped span (red where a clearance after the jump
/// is short, else orange) and, for each pair below its requirement, the
/// shortest distance as a red line. Followed over time, the wire is drawn
/// at the moment it comes nearest to another one, with that distance; the
/// greatest height of each of its places is a thin yellow line: a wire
/// that swings aside can be near one the heights alone stay clear of.
pub fn scene(origin: [f64; 3], overlay: &Overlay) -> ohl_render::Scene {
    let mut s = ohl_render::Scene::new(origin);
    let Some(r) = &overlay.report else {
        return s;
    };
    let red = crate::revision::dimmed([235, 70, 60, 255], overlay.stale);
    let orange = crate::revision::dimmed([240, 160, 40, 230], overlay.stale);
    let yellow = crate::revision::dimmed([235, 215, 90, 200], overlay.stale);
    for j in &r.report.jumped {
        let colour = if j.short { red } else { orange };
        if j.nearest.is_empty() {
            s.polyline(&j.points, colour, 3.0);
            continue;
        }
        s.polyline(&j.points, yellow, 1.5);
        for n in &j.nearest {
            let colour = if n.passes() { orange } else { red };
            s.polyline(&n.points, colour, 3.0);
            s.polyline(&n.places, colour, 2.0);
        }
    }
    // (Followed over time: with the wire at its moment, above.)
    for row in (r.report.failures()).filter(|r| r.over_time.is_none()) {
        s.polyline(&row.points, red, 2.0);
    }
    s
}

/// What the window asks of the app: go to a span (drawn in the row's
/// case), a preset's weather cases, the 3D layer.
pub fn handle(r: &mut crate::app::Ready, out: Out) {
    if let Some(target) = out.go {
        r.go_to(target.clone());
        if let Some(case) = &out.case {
            r.show_check_case(crate::dockable::Panel::IceShedding, target, case);
        }
    }
    if let Some((plugin, p)) = out.plugin_preset
        && let Some(wc) = &p.weather
        && let Err(e) = crate::rule_editor::preset_cases(r, &plugin, &p.name, &p.weather_text, wc)
    {
        r.status = Some((
            format!("preset {plugin} {}: weather cases: {e}", p.name),
            true,
        ));
    }
    if let Some(overlay) = out.overlay {
        if overlay.report.is_some() {
            r.visible.insert(crate::scene::Layer::IceShedding);
        }
        r.view3d.ice_shedding = overlay;
        r.view3d.dirty.insert(crate::scene::Layer::IceShedding);
    }
    if let Some((what, command)) = r.ice_shedding.apply.take() {
        r.perform(crate::edit::Action::Command { what, command });
    }
}

/// The results table's rows: one per pair × case × rule; `timed`: with the
/// spans that shed and the moment.
fn table_rows(report: &Report, line: &ohl_line::Line, timed: bool) -> Vec<check_ui::Row> {
    use check_ui::Cell;
    report
        .report
        .rows
        .iter()
        .map(|r| {
            let rule = &report.rules[r.rule];
            let bad = !r.passes();
            let d = ohl_clearance::written::decimals(r.after, r.required, 2);
            let mut cells = vec![
                Cell::span(&r.section, r.span),
                Cell::span(&r.other, r.other_span),
                Cell::text(&rule.name),
                Cell::text(ohl_clearance::calculation::label(&r.case, r.calculation)),
                Cell::num(Some(r.rise), 2),
                Cell::num(Some(r.jump), 2),
                Cell::num(Some(r.before), 2),
                Cell::num(Some(r.after), d).bad(bad),
                Cell::num(Some(r.required), d),
                Cell::num(Some(r.at * 100.0), 0),
            ];
            if timed {
                let when = r.over_time.as_ref();
                cells.push(Cell::text(when.map_or("-".into(), |w| w.shed.words())));
                cells.push(Cell::num(when.map(|w| w.time), 1));
            }
            cells.push(Cell::text(if bad { "fail" } else { "pass" }).bad(bad));
            check_ui::Row::new(cells, bad)
                .export(line.span_structures(&r.section, r.span))
                .export(line.span_structures(&r.other, r.other_span))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// The rules and the scope are kept in the rule file and read back.
    #[test]
    fn the_rules_are_kept_in_the_rule_file() {
        let mut w: IceSheddingWindow = crate::check_ui::with_rules(vec![IceSheddingRule {
            factor: 1.5,
            distance: ohl_clearance::rules::Requirement::Fixed(1.0),
            ..IceSheddingRule::blank("invented")
        }]);
        w.local = true;
        let text = w.rule_set().to_toml();
        assert!(text.contains("[[ice_shedding_rule]]"), "{text}");
        let back = RuleSet::parse(&text).unwrap();
        assert_eq!(back.ice_shedding_rules, w.rules);
        assert_eq!(back.checks, [PresetCheck::IceShedding]);
        assert!(back.check.unwrap().local);
    }

    /// How long the jumps over time take is worked out beside the window: the
    /// frame after an edit does not wait for it, and says so.
    #[test]
    fn the_expected_time_is_worked_out_beside_the_window() {
        let mut model = crate::tests::synthetic_project("ice-shedding-expected");
        let mut w: IceSheddingWindow = crate::check_ui::with_rules(vec![IceSheddingRule {
            method: Method::Dynamic,
            distance: ohl_clearance::rules::Requirement::Fixed(1.0),
            ..IceSheddingRule::blank("invented")
        }]);
        let ctx = egui::Context::default();
        let words = |w: &mut IceSheddingWindow, model: &Model| {
            let asked = w.asked();
            let IceSheddingWindow {
                common, expected, ..
            } = w;
            expected.of(&ctx, model, common, asked)
        };
        let known = |w: &mut IceSheddingWindow, model: &Model| {
            let first = words(w, model).unwrap();
            assert_eq!(first, over_time::ESTIMATING);
            let started = std::time::Instant::now();
            loop {
                match words(w, model).unwrap() {
                    s if s != over_time::ESTIMATING => return s,
                    _ => assert!(started.elapsed().as_secs() < 60),
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        let before = known(&mut w, &model);
        assert_eq!(words(&mut w, &model).as_ref(), Some(&before), "kept");
        // An edit: anew, of the line as it is now.
        let id = model.line.structures[1].id.clone();
        let mut position = model.line.structures[1].position;
        position[2] += 0.5;
        let command = ohl_session::Command::MoveStructure { id, position };
        model.apply("moved", command).unwrap();
        assert_eq!(known(&mut w, &model), before);
        // No such rule: nothing.
        w.rules[0].method = Method::default();
        assert_eq!(words(&mut w, &model), None);
    }

    /// A rule file with every key of `[check]` gives the rows of `ohl
    /// ice-shedding` (its test compares with the same table); what the file
    /// asks besides the scope is shown, and gone once taken out.
    #[test]
    fn the_file_gives_the_commands_rows() {
        let model = crate::tests::synthetic_project("ice-shedding-check");
        let data = crate::tests::root().join("crates/ohl-cli/tests/data");
        let mut w = IceSheddingWindow::default();
        w.common.file = Some(data.join("ice-shedding-check.ohlr"));
        w.show(&model);
        assert!(w.status.is_none(), "{:?}", w.status);
        // (Nothing of the file is lost when written.)
        let read = RuleSet::load(&data.join("ice-shedding-check.ohlr")).unwrap();
        assert_eq!(w.rule_set().check, read.check);
        w.start(&model, &egui::Context::default());
        let started = std::time::Instant::now();
        while w.job.running() {
            w.job.poll();
            assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let r = w.job.result.clone().unwrap().unwrap();
        let kept = std::fs::read_to_string(data.join("ice-shedding-check.csv")).unwrap();
        assert_eq!(r.report.csv(&r.rules, &model.line), kept);
        let notes = r.report.notes.join("\n");
        assert!(notes.contains("solved by ruling span"), "{notes}");
        // Saved and read back with it.
        let saved = w.check_report(&model, "both ways").unwrap();
        let mut again = IceSheddingWindow::default();
        again.load_saved(&saved, &model).unwrap();
        assert_eq!(again.extra, w.extra);
        // Taken out in the window.
        let mut h = Harness::new_ui_state(
            |ui, a: &mut FileAsks| {
                a.ui(ui);
            },
            w.extra.clone(),
        );
        h.run();
        h.get_by_label_contains("every section solved by ruling span");
        h.get_by_label("Take it out").click();
        h.run();
        assert_eq!(*h.state(), FileAsks::default());
        assert!(h.query_by_label("Take it out").is_none());
    }

    /// Checks › Ice shedding… on the example line with the example's
    /// rules (invented factors): Run lists every pair of S1 and S2 by
    /// both rules, the smallest margin first; the 3D layer drawn while the
    /// window is open; a row clicked selects its span; a distance too
    /// large fails; the run saved in Performed checks and opened back;
    /// closed, the layer goes.
    #[test]
    fn the_window_runs_draws_and_saves() {
        let model = crate::tests::synthetic_project("ice-shedding-window");
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 1200.0))
            .build_eframe(|_| crate::app::App::with_model(model, None));
        harness.run();
        harness.get_by_label("Checks").click();
        harness.run();
        harness.get_by_label("Ice shedding…").click();
        harness.run();
        {
            let r = harness.state_mut().ready().unwrap();
            let w = &mut r.ice_shedding;
            assert!(w.open);
            assert!(w.why_not_run(&r.model).is_some());
            w.rules = RuleSet::load(
                &crate::tests::root().join("examples/synthetic-line/ice-shedding-rules.ohlr"),
            )
            .unwrap()
            .ice_shedding_rules;
            // A distance no pair keeps: every row fails.
            w.rules[1].distance = ohl_clearance::rules::Requirement::Fixed(50.0);
            assert!(w.why_not_run(&r.model).is_none());
        }
        harness.run();
        harness
            .query_all_by_label("Run")
            .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
            .expect("Run in the footer")
            .click();
        let started = std::time::Instant::now();
        loop {
            harness.step();
            let r = harness.state_mut().ready().unwrap();
            if let Some(res) = &r.ice_shedding.job.result {
                let rep = res.as_ref().unwrap();
                // S1 and S2 in four spans: 8 pairs per rule; the
                // neighbouring spans' wires the jump brings closer
                // (2026-12-06): 2 more by one span (the branch S3's
                // first span against S2's near T3, below 2 m as iced
                // already), 12 more by every span.
                assert_eq!(rep.report.rows.len(), 30, "{:?}", rep.report.notes);
                assert_eq!(rep.report.failures().count(), 22);
                assert!(
                    rep.report
                        .failures()
                        .all(|x| x.rule == 1 || (x.section == "S3" && x.other == "S2"))
                );
                assert!(
                    rep.report
                        .rows
                        .windows(2)
                        .all(|w| w[0].margin() <= w[1].margin())
                );
                break;
            }
            assert!(started.elapsed().as_secs() < 120, "no report in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        harness.run();
        harness.get_by_label_contains("below the required clearance after the jump — worst");
        {
            let r = harness.state_mut().ready().unwrap();
            assert!(r.visible.contains(&crate::scene::Layer::IceShedding));
            // Every span jumped, by two rules: S1 and S2 four spans each,
            // the branch S3 two.
            assert_eq!(
                r.view3d
                    .ice_shedding
                    .report
                    .as_ref()
                    .map(|x| x.report.jumped.len()),
                Some(20)
            );
            // Saved in Performed checks and read back.
            let report = r.ice_shedding.check_report(&r.model, "ice run").unwrap();
            assert_eq!(report.check, CHECK_ID);
            let mut again = IceSheddingWindow::default();
            again.load_saved(&report, &r.model).unwrap();
            let (Some(Ok(a)), Some(Ok(b))) = (&again.job.result, &r.ice_shedding.job.result) else {
                panic!("no result");
            };
            assert_eq!(a.report, b.report);
            assert_eq!(a.rules, b.rules);
            r.ice_shedding.open = false;
        }
        harness.run();
        let r = harness.state_mut().ready().unwrap();
        assert!(r.view3d.ice_shedding.report.is_none());
    }
}
