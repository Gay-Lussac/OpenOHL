// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Sag to the limits** (roadmap O22 item 3): what `ohl tensions
//! --sag-to-limits` does ([`ohl_clearance::tension::sag_to_limits`]) for
//! the sections chosen — a section's window, or the sections selected in
//! the Sections table — shown before Apply: each section's stringing now
//! and the one found, the rule, weather case and span that govern, and
//! what every reader must know (the tightest line the rules allow). Apply
//! writes the stringings found as one change of the project (one undo).
//! The rules are those of Checks › Wire tensions (as shown there, else
//! its rule file).

use eframe::egui;
use ohl_clearance::tension::{self, SagToLimits, TensionRule};
use ohl_session::{Command, Kind};

use crate::job::Job;
use crate::model::Model;

/// Its section of the user guide (page, anchor).
pub const GUIDE: (&str, &str) = ("user-guide/wire-tensions", "sag-to-the-limits");

/// What a run found.
pub struct Found {
    /// Per section asked, in the line's order.
    pub sections: Vec<SagToLimits>,
    /// What every reader of the result must know.
    pub notes: Vec<String>,
    /// The rules' names (governing rows name them).
    pub rules: Vec<String>,
    /// The line's version it was found on: Apply only on that one.
    pub line_version: u64,
}

/// What the window asks of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Write the stringings found (one change).
    Apply,
    /// Close, nothing changed.
    Cancel,
    /// Open Checks › Wire tensions (its rules).
    OpenRules,
}

/// The window.
#[derive(Default)]
pub struct SagToLimitsWindow {
    /// Shown.
    pub open: bool,
    /// The sections to sag, by id.
    pub sections: Vec<String>,
    /// The tension rules, or why there are none.
    rules: Option<Result<Vec<TensionRule>, String>>,
    /// **Use local conditions**: sagged with the structures' local wind for
    /// strength and wire ice on their spans, as the check after it.
    pub local: bool,
    /// The run and its answer.
    pub(crate) job: Job<Found>,
}

/// Its **Use local conditions**: the wind taken, its name for the run
/// times, what it takes them for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Strength,
    "sag-to-limits",
    "the tensions the rules limit",
);

/// The opening sentence of the window.
const WHAT: &str = "For each section: the highest stringing tension at which no span \
                    exceeds a wire tension rule — found by trial solves and shown here; Apply \
                    makes it the section's stringing.";

/// Its (?).
const MORE: &str = "As `ohl tensions --sag-to-limits`: each section in the blocks is solved \
                    at trial horizontal tensions (at its stringing temperature and condition) \
                    in every weather case of the rules, about 40 times, by bisection to one part in a million; \
                    the tension found is rounded down to a newton and solved once more, every \
                    rule at or below its limit there. Clipped-in sections are left as they are. \
                    The result is the TIGHTEST line the rules allow: the least sag and the \
                    highest loads on the structures — check the clearances and the structures \
                    after it. Each section is sagged alone (sections sharing an assembly or a \
                    spacer: the others as they are): check the wire tensions of the whole line \
                    afterwards. Nothing changes until Apply; Apply is one change of the \
                    project: Edit › Undo (⌘Z) takes it back.";

impl SagToLimitsWindow {
    /// Opens it for `sections` with the tension rules `shown` (those of
    /// the Wire tensions window, when it has any), else those of the
    /// project's rule file; **Use local conditions** as there (`local`,
    /// with the rules shown; else the file's `[check]`).
    pub fn open_for(
        &mut self,
        model: &Model,
        sections: Vec<String>,
        shown: &[TensionRule],
        local: bool,
    ) {
        self.open = true;
        self.sections = sections;
        self.job = Job::default();
        self.local = local;
        self.rules = Some(if shown.is_empty() {
            rules_of_file(model).map(|(rules, asked)| {
                self.local |= asked;
                rules
            })
        } else {
            Ok(shown.to_vec())
        });
    }

    /// What it says of the structures' local conditions left out (none:
    /// taken, or no structure with a factor its cases would take): NOT ON
    /// THE SAFE SIDE with a factor above 1.
    fn left_out(&self, model: &Model) -> Option<String> {
        if self.local {
            return None;
        }
        let named = self.cases(model);
        let cases = || {
            let named = &named;
            model
                .cases
                .iter()
                .map(|c| &c.case)
                .filter(move |c| named.contains(&c.name))
        };
        let wind = cases().any(|c| c.wind_pressure.si() > 0.0);
        let ice = cases().any(|c| c.has_ice());
        let most = model
            .line
            .structures
            .iter()
            .flat_map(|s| {
                [
                    s.local.wind_static.filter(|_| wind),
                    s.local.wire_ice.filter(|_| ice),
                ]
            })
            .flatten()
            .reduce(f64::max)?;
        Some(if most > 1.0 {
            format!(
                "NOT ON THE SAFE SIDE (local conditions not taken): a structure's local wind or \
                 ice factor is above 1 (the largest {most}). Its spans carry more than the \
                 weather cases as written: the tension found can be too high there. Tick Use \
                 local conditions and Run again"
            )
        } else {
            "local conditions not taken: the weather cases as written".into()
        })
    }

    /// The rules (empty: none, or not read).
    fn rules(&self) -> &[TensionRule] {
        match &self.rules {
            Some(Ok(r)) => r,
            _ => &[],
        }
    }

    /// The weather cases of the model the rules take, by name.
    fn cases(&self, model: &Model) -> Vec<String> {
        model
            .cases
            .iter()
            .map(|c| c.case.name.clone())
            .filter(|n| self.rules().iter().any(|r| r.applies(n)))
            .collect()
    }

    /// Why it cannot run (none: it can).
    fn why_not(&self, model: &Model) -> Option<String> {
        if let Some(Err(e)) = &self.rules {
            return Some(e.clone());
        }
        if self.rules().is_empty() {
            return Some("no tension rule: make them in Checks › Wire tensions…".into());
        }
        if self.sections.is_empty() {
            return Some("no section chosen".into());
        }
        if self.cases(model).is_empty() {
            return Some("none of the rules' weather cases is in the project".into());
        }
        let missing: Vec<&str> = self
            .sections
            .iter()
            .filter(|id| model.line.section_by_id(id).is_none())
            .map(String::as_str)
            .collect();
        (!missing.is_empty()).then(|| format!("no section {}", missing.join(", ")))
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    fn asked(&self) -> crate::revision::Asked {
        crate::revision::Asked::nothing()
            .the("the sections", &self.sections)
            .the("the rules", &self.rules())
            .the("the tick Use local conditions", &self.local)
    }

    /// Runs it on the line as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if self.why_not(model).is_some() {
            return;
        }
        let left_out = self.left_out(model);
        let local = crate::local_solve::prepare(&model.line, self.local, LOCAL.0);
        let library = model.library.clone();
        let rules = self.rules().to_vec();
        let cases: Vec<ohl_weather::WeatherCase> = model
            .cases
            .iter()
            .map(|c| c.case.clone())
            .filter(|c| rules.iter().any(|r| r.applies(&c.name)))
            .collect();
        let ids = self.sections.clone();
        let line_version = model.line_version;
        self.job.run_units = ids.len() * cases.len();
        let token = self.job.cancel_token();
        let asked = self.asked();
        self.job.start_at(ctx, model.revision(), asked, move || {
            let started = std::time::Instant::now();
            let line = local.line();
            let budget = ohl_core::budget::Budget::new()
                .time_limit(std::time::Duration::from_secs(
                    tension::SAG_TO_LIMITS_SECONDS,
                ))
                .cancel_token(token);
            let out = tension::sag_to_limits(
                line,
                &library,
                &rules,
                &cases,
                &ids,
                &Default::default(),
                &budget,
            );
            let mut notes = local.notes();
            notes.extend(left_out);
            ohl_clearance::solve_notes::add(
                &mut notes,
                ohl_clearance::solve_notes::of(
                    line,
                    Some(&library),
                    [],
                    // (Each section under every set it takes.)
                    ohl_clearance::solve_notes::Check {
                        every_set: true,
                        ..ohl_clearance::solve_notes::Check::FORCES
                    },
                ),
            );
            notes.extend(out.notes);
            local.finish(LOCAL.1, started.elapsed());
            Ok(Found {
                sections: out.sections,
                notes,
                rules: rules.iter().map(|r| r.name.clone()).collect(),
                line_version,
            })
        });
    }

    /// The change Apply makes: each section found given its stringing,
    /// one command (one undo), with what it does in words.
    pub fn command(&self, model: &Model) -> Result<(String, Command), String> {
        let Some(Ok(found)) = &self.job.result else {
            return Err("nothing found yet: Run first".into());
        };
        if found.line_version != model.line_version {
            return Err("the line changed since the run: Run again".into());
        }
        // (The weather cases, the wires, the rules and sections too.)
        let uses = crate::revision::Uses::LINE;
        if let Some(what) = self.job.out_of_date(model, uses, || self.asked()) {
            return Err(format!("{what} changed since the run: Run again"));
        }
        let stored = model.stored_line().unwrap_or(&model.line);
        let mut commands = Vec::new();
        let mut ids = Vec::new();
        for s in &found.sections {
            let Some(stringing) = &s.stringing else {
                continue;
            };
            let mut section = stored
                .section_by_id(&s.section)
                .ok_or_else(|| format!("no section {}", s.section))?
                .clone();
            if section.stringing == *stringing {
                continue;
            }
            section.stringing = stringing.clone();
            commands.push(Command::Put {
                kind: Kind::Section,
                id: s.section.clone(),
                value: serde_json::to_value(&section).map_err(|e| e.to_string())?,
                ord: None,
            });
            ids.push(s.section.as_str());
        }
        if commands.is_empty() {
            return Err("no stringing found that differs from the sections' own".into());
        }
        let what = format!("sagged to the limits: {}", ids.join(", "));
        Ok(if commands.len() == 1 {
            (what, commands.remove(0))
        } else {
            (what, Command::Batch { commands })
        })
    }

    /// The window's content; what was asked for.
    pub fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Option<Outcome> {
        self.job.poll();
        let mut out = None;
        crate::tool_ui::intro(ui, WHAT, MORE, GUIDE);
        let line = &model.line;
        egui::Grid::new("sag-limits-what")
            .num_columns(2)
            .show(ui, |ui| {
                ohl_ui::tool_window::label(
                    ui,
                    "sections",
                    "The sections sagged: the section whose window it was opened from, or \
                     those selected in the Sections table (⤴, Shift+⤴). Each is sagged alone.",
                );
                ui.add(egui::Label::new(self.sections.join(", ")).wrap());
                ui.end_row();
                ohl_ui::tool_window::label(
                    ui,
                    "tension rules",
                    "The limits: the rules of Checks › Wire tensions (as shown there, else its \
                     rule file) — a factor of the wire's rated tensile strength, a tension or a \
                     catenary constant, for the wires and weather cases each names.",
                );
                ui.vertical(|ui| {
                    match &self.rules {
                        Some(Ok(r)) if !r.is_empty() => {
                            let names: Vec<&str> = r.iter().map(|r| r.name.as_str()).collect();
                            ui.add(egui::Label::new(names.join(", ")).wrap());
                        }
                        Some(Err(e)) => {
                            crate::menu::error_label(ui, egui::RichText::new(e).small());
                        }
                        _ => {
                            ui.label("none");
                        }
                    }
                    if ui
                        .small_button("Open Wire tensions…")
                        .on_hover_text(
                            "Checks › Wire tensions: its rules (then open this window again)",
                        )
                        .clicked()
                    {
                        out = Some(Outcome::OpenRules);
                    }
                });
                ui.end_row();
                ohl_ui::tool_window::label(
                    ui,
                    "weather cases",
                    "The project's weather cases the rules apply to: each trial tension is \
                     solved in each of them.",
                );
                ui.add(egui::Label::new(self.cases(model).join(", ")).wrap());
                ui.end_row();
            });
        // As in Checks › Wire tensions; another answer: Run again.
        if crate::local_solve::switch(ui, &mut self.local, LOCAL.1, LOCAL.0, LOCAL.2, line) {
            self.job = Job::default();
        }
        let why = self.why_not(model);
        let cases = self.cases(model).len();
        let plan = crate::check_ui::Plan::new(
            format!(
                "{} × {} — about 40 trial solves of each section per case (at most {} s a \
                 section)",
                crate::check_ui::count(self.sections.len(), "section"),
                crate::check_ui::count(cases, "weather case"),
                tension::SAG_TO_LIMITS_SECONDS
            ),
            self.sections.len() * cases,
        );
        if crate::check_ui::job_footer(
            ui,
            &mut self.job,
            why,
            "Find each section's stringing from the line as it is now (nothing changes until \
             Apply)",
            None,
            Some(plan),
            |_| {},
        ) {
            self.start(model, ui.ctx());
        }
        let current = match &self.job.result {
            Some(Ok(found)) => {
                results_ui(ui, line, found);
                found.line_version == model.line_version
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, egui::RichText::new(e).small());
                false
            }
            None => false,
        };
        if matches!(&self.job.result, Some(Ok(_))) && !current {
            crate::menu::message(
                ui,
                egui::RichText::new("The line changed since the run: Run again before Apply.")
                    .small(),
                Some(ui.visuals().warn_fg_color),
            );
        }
        let applicable = current && self.command(model).is_ok();
        let why_not = match self.command(model) {
            Err(e) => e,
            Ok(_) => String::new(),
        };
        match crate::tool_ui::buttons(
            ui,
            "Apply",
            applicable,
            Some(&why_not),
            crate::tool_ui::Keys::Both,
        ) {
            Some(crate::tool_ui::Pressed::Action) => out = Some(Outcome::Apply),
            Some(crate::tool_ui::Pressed::Cancel) => out = Some(Outcome::Cancel),
            None => {}
        }
        out
    }
}

/// The rules of the project's Wire tensions rule file, and whether it asks
/// for the structures' local conditions (or why none).
fn rules_of_file(model: &Model) -> Result<(Vec<TensionRule>, bool), String> {
    let file = crate::check_ui::project_file::<ohl_clearance::tension::TensionRule>(model);
    if !file.exists() {
        return Err("no tension rules yet: make them in Checks › Wire tensions…".into());
    }
    ohl_clearance::rules::RuleSet::load(&file).map(|s| {
        let local = s.check.as_ref().is_some_and(|c| c.local);
        (s.tension_rules, local)
    })
}

/// The rule, case and span that govern a section, in words ("\"rule\"
/// in case, span 3 (100.00 %)").
pub fn governing(found: &Found, s: &SagToLimits) -> String {
    s.governing.as_ref().map_or(String::new(), |g| {
        format!(
            "\"{}\" in {}, span {} ({:.2} %){}",
            found.rules.get(g.rule).map_or("?", String::as_str),
            ohl_clearance::calculation::label(&g.case, g.calculation),
            g.span + 1,
            100.0 * g.usage,
            tension::under_words(g.under.as_deref())
        )
    })
}

/// The results: per section its stringing now and the one found, what
/// governs and the trials; under them every note (always shown).
fn results_ui(ui: &mut egui::Ui, line: &ohl_line::Line, found: &Found) {
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("sag-limits-results")
        .max_height(220.0)
        .show(ui, |ui| {
            egui::Grid::new("sag-limits-results-grid")
                .num_columns(5)
                .striped(true)
                .show(ui, |ui| {
                    for h in ["section", "now", "found", "governed by", "trials"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for s in &found.sections {
                        ui.label(&s.section);
                        let now = line
                            .section_by_id(&s.section)
                            .map_or(String::new(), |x| crate::editors::describe(&x.stringing));
                        ui.label(now);
                        match &s.stringing {
                            Some(st) => {
                                ui.strong(crate::editors::describe(st));
                            }
                            None => {
                                ui.colored_label(ui.visuals().warn_fg_color, "not sagged");
                            }
                        }
                        ui.label(governing(found, s));
                        ui.label(s.trials.to_string());
                        ui.end_row();
                        for n in &s.notes {
                            ui.label("");
                            crate::check_help::told_here(ui, (&s.section, n), n);
                            ui.end_row();
                        }
                    }
                });
        });
    let warning = crate::check_help::Tone::Warning;
    crate::check_help::told(ui, "sag-limits-notes", 160.0, &found.notes, warning);
}
