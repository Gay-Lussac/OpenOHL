// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the check windows with a rule file of their own have in common (wire
//! tensions, string checks, internal clearances, ice shedding, lightning
//! shielding): the rules and what is kept beside them, the file read and
//! written, presets, Import and Export, **Use local conditions**, what the
//! views draw. A window holds a [`RulesWindow`] of its rules and its answer,
//! and derefs to it.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use ohl_clearance::RuleSet;
use ohl_clearance::kept::Kept;
use ohl_clearance::rules::{CheckScope, PresetCheck};
use ohl_io::codes::RulePresetChecked;

use super::{CachedRows, LineChoices, Plan, Scope};
use crate::job::Job;
use crate::model::Model;
use crate::revision::Asked;
use crate::rule_table::{RuleRow, RuleTableOut};

/// A rule of a window with a rule file of its own.
pub trait WindowRule: RuleRow + std::fmt::Debug {
    /// Which check of a rule file the window is.
    const PART: PresetCheck;
    /// The rule file's name in its text: the window's.
    const NAME: &'static str;
    /// The rule file's name in a project, after the line's
    /// ([`super::project_rule_file`]), and the one Export offers.
    const FILE: &'static str;
    /// Whether the window has a scope (else the file's is kept as it is).
    const SCOPED: bool = true;
    /// Where the rules are, said when there is none (" (3 Rules)").
    const RULES_AT: &'static str = "";
    /// What else the window keeps in the file's `[check]`.
    type Extra: CheckExtra;

    /// The rules a window starts with when the project has no file.
    fn first() -> Vec<Self> {
        Vec::new()
    }

    /// The rules of its kind in `set`.
    fn list(set: &mut RuleSet) -> &mut Vec<Self>;

    /// Why the check cannot run with it (none: it can).
    fn why_not(&self) -> Option<String>;
}

/// What a window keeps in its rule file's `[check]` besides its scope and
/// **Use local conditions**.
pub trait CheckExtra: Default {
    /// Read from `check`.
    fn read(check: &CheckScope) -> Self;
    /// Written into `check`.
    fn write(&self, check: &mut CheckScope);
    /// What a run is asked of it.
    fn asked(&self, asked: Asked) -> Asked;
}

impl CheckExtra for () {
    fn read(_: &CheckScope) -> Self {}
    fn write(&self, _: &mut CheckScope) {}
    fn asked(&self, asked: Asked) -> Asked {
        asked
    }
}

/// The common part of a check window with a rule file: its rules `R`, its
/// answer `A`.
pub struct RulesWindow<R: WindowRule, A> {
    /// Shown.
    pub open: bool,
    /// **Use local conditions** (decided 2026-11-03): the structures' wind
    /// (for strength or for clearances, as the window says) and wire ice on
    /// their spans.
    pub local: bool,
    /// What it checks: the circuits, routes and sections (decided
    /// 2026-10-28: the scope of every check window), kept in its rule
    /// file's `[check]`.
    pub scope: Scope,
    /// What else of the file's `[check]` is the window's.
    pub extra: R::Extra,
    /// The project's rule file read.
    pub(crate) loaded: bool,
    /// The rule file kept.
    pub file: Option<PathBuf>,
    /// The rules.
    pub rules: Vec<R>,
    /// What its rule file (or a preset) holds besides its rules: not
    /// checked here, kept and written back.
    pub kept: Kept,
    /// What was done last, in words (an error: true).
    pub status: Option<(String, bool)>,
    /// The check.
    pub(crate) job: Job<A>,
    /// Counted up as a run ends or is stopped.
    generation: u64,
    /// What the views draw of it: (shown, generation, stale).
    drawn: Option<(bool, u64, bool)>,
    /// What the rule editor offers of the line.
    pub(crate) choices: LineChoices,
    /// The results table's rows, by the answer's count and its rows.
    pub(crate) rows: CachedRows<(u64, usize)>,
}

impl<R: WindowRule, A> Default for RulesWindow<R, A> {
    fn default() -> Self {
        Self {
            open: false,
            local: false,
            scope: Scope::default(),
            extra: R::Extra::default(),
            loaded: false,
            file: None,
            rules: Vec::new(),
            kept: Kept::default(),
            status: None,
            job: Job::default(),
            generation: 0,
            drawn: None,
            choices: LineChoices::default(),
            rows: CachedRows::default(),
        }
    }
}

/// The rule file of the window of `R` in a project: in its clearance rules
/// (its working copy), else next to the model.
pub fn project_file<R: WindowRule>(model: &Model) -> PathBuf {
    super::project_rule_file(model, R::FILE)
}

impl<R: WindowRule, A> RulesWindow<R, A> {
    /// Its rule file, the project's unless another one was chosen.
    fn rule_file(&mut self, model: &Model) -> PathBuf {
        self.file
            .get_or_insert_with(|| project_file::<R>(model))
            .clone()
    }

    /// Opens the window; the first time, reads the project's rule file (its
    /// rules, and from its `[check]` the scope and Use local conditions).
    pub fn show(&mut self, model: &Model) {
        self.open = true;
        if self.loaded {
            return;
        }
        self.loaded = true;
        let file = self.rule_file(model);
        if !file.exists() {
            self.rules = R::first();
            return;
        }
        match RuleSet::load(&file) {
            Ok(mut set) => {
                self.rules = R::list(&mut set).clone();
                if let Some(c) = &set.check {
                    self.local = c.local;
                    if R::SCOPED {
                        self.scope = Scope::of_check(c);
                    }
                    self.extra = R::Extra::read(c);
                }
                self.kept = Kept::of_file(set);
            }
            Err(e) => self.status = Some((e, true)),
        }
    }

    /// Why the check cannot run with the rules as they are (none: it can).
    pub fn why_not_run(&self) -> Option<String> {
        if self.rules.is_empty() {
            return Some(format!("no rule: add one, or load a preset{}", R::RULES_AT));
        }
        let why: Vec<String> = self.rules.iter().filter_map(R::why_not).collect();
        (!why.is_empty()).then(|| why.join("; "))
    }

    /// The `[check]` of the rule file: the scope, Use local conditions, what
    /// else is the window's; what the file had there besides stays (none
    /// when it changes nothing).
    fn check(&self) -> Option<CheckScope> {
        let mut check = CheckScope {
            local: self.local,
            ..self.kept.check()
        };
        if R::SCOPED {
            self.scope.write_check(&mut check);
        }
        self.extra.write(&mut check);
        Some(check).filter(|c| !c.is_empty())
    }

    /// What the rule file's `[check]` asks and this check does not take, for
    /// `line`: said with the result.
    pub fn not_taken(&self, line: &ohl_line::Line) -> Vec<String> {
        self.kept.not_taken(R::PART, Some(line))
    }

    /// The rules as a rule file, with what the file read held besides them.
    pub fn rule_set(&self) -> RuleSet {
        let mut own = only(self.rules.clone());
        own.check = self.check();
        self.kept.with(R::PART, own)
    }

    /// Writes the rule file; the project's working copy goes into the
    /// project.
    pub fn save(&mut self, model: &mut Model) {
        let file = self.rule_file(model);
        self.status = Some(super::rule_file_status(
            self.rule_set().save(&file),
            &file,
            model,
        ));
    }

    /// Ticks **Use local conditions** when rules loaded into the window
    /// (a preset, a rule file imported) ask for it in their `[check]`;
    /// never unticks it: rules that say nothing leave it as it is.
    /// Whether it was ticked by this.
    pub fn take_local(&mut self, set: &RuleSet) -> bool {
        crate::local_solve::ask(&mut self.local, set)
    }

    /// What the user asked of the rule table `t`: a preset merged into the
    /// rules or replacing them (given in `preset` for its weather cases), a
    /// rule file imported, the rules exported; below the table, what the
    /// file holds that this window does not check. Whether a rule changed.
    pub fn table_done(
        &mut self,
        ui: &mut egui::Ui,
        t: RuleTableOut,
        model: &Model,
        preset: &mut Option<(String, RulePresetChecked)>,
    ) -> bool {
        let mut changed = t.changed;
        if let Some(pick) = t.preset {
            match pick.taken(model, crate::preset_cases::Part::Check(R::PART)) {
                Ok((mut p, lines)) => {
                    let theirs = R::list(&mut p.rules).clone();
                    let done = crate::rule_table::merge(&mut self.rules, theirs, pick.how);
                    self.kept.take(&p.rules);
                    let mut said = pick.said(&done, &lines);
                    if self.take_local(&p.rules) {
                        said.push_str(crate::local_solve::ASKED);
                    }
                    self.status = Some((said, false));
                    *preset = Some((pick.group, p));
                    changed = true;
                }
                Err(e) => self.status = Some((e, true)),
            }
        }
        if t.import
            && let Some(p) = crate::rule_table::import_file()
        {
            match RuleSet::load(&p) {
                Ok(mut set) => {
                    self.take_local(&set);
                    self.kept.take(&set);
                    self.status = not_imported(&set).map(|said| (said, false));
                    self.rules = std::mem::take(R::list(&mut set));
                    changed = true;
                }
                Err(e) => self.status = Some((e, true)),
            }
        }
        if t.export
            && let Some(said) = super::export_rules(R::FILE, || self.rule_set())
        {
            self.status = Some(said);
        }
        super::kept_said(ui, &self.kept, R::PART);
        changed
    }

    /// What was done last with the rules, in words.
    pub fn status_ui(&self, ui: &mut egui::Ui) {
        if let Some((text, error)) = &self.status {
            if *error {
                crate::menu::error_label(ui, text.as_str());
            } else {
                ui.label(egui::RichText::new(text).small().weak());
            }
        }
    }

    /// What a run is asked, besides the model ([`Asked`]).
    pub fn asked(&self) -> Asked {
        let mut a = Asked::nothing().the("the rules", &self.rules);
        if R::SCOPED {
            a = a.the("the scope", &self.scope);
        }
        self.extra
            .asked(a.the("the tick Use local conditions", &self.local))
    }

    /// Whether what the views draw of the window changed since the last
    /// call: `None` when not, else the answer to draw (none: taken off).
    fn draw_now(&mut self, generation: u64, stale: bool) -> Option<Option<&A>> {
        let shown = self.open && matches!(self.job.result, Some(Ok(_)));
        let first = super::drawn_anew(&mut self.drawn, (shown, generation, stale))?;
        match &self.job.result {
            Some(Ok(a)) if shown => Some(Some(a)),
            // Nothing drawn yet and nothing to draw: the views left alone.
            _ if first => None,
            _ => Some(None),
        }
    }

    /// The marks to draw when what the views should show changed: `marks`
    /// of the answer while the window is open, taken off once it is closed
    /// (`Some(empty)`).
    pub fn marks_change(
        &mut self,
        marks: impl FnOnce(&A) -> Vec<[f64; 3]>,
    ) -> Option<Vec<[f64; 3]>> {
        self.draw_now(self.generation, false)
            .map(|a| a.map(marks).unwrap_or_default())
    }
}

impl<R: WindowRule, A: Send + 'static> RulesWindow<R, A> {
    /// Takes a finished answer.
    pub fn poll(&mut self) {
        let was_running = self.job.running();
        self.job.poll();
        if was_running && !self.job.running() {
            // A new answer: drawn anew.
            self.generation += 1;
        }
    }

    /// The footer: Run or Stop with `hover`, what a run covers and its time,
    /// the switch **Use local conditions** (`local`: the wind taken, the
    /// check's name for the run times, what the wind is for). (Run clicked,
    /// the switch changed).
    #[allow(clippy::too_many_arguments)]
    pub fn footer(
        &mut self,
        ui: &mut egui::Ui,
        line: &ohl_line::Line,
        local: (ohl_line::local::Purpose, &str, &str),
        why_not: Option<String>,
        hover: &str,
        scope: Option<String>,
        plan: Plan,
    ) -> (bool, bool) {
        let mut changed = false;
        let ticked = &mut self.local;
        let run = super::job_footer(ui, &mut self.job, why_not, hover, scope, Some(plan), |ui| {
            changed = crate::local_solve::switch(ui, ticked, local.1, local.0, local.2, line);
        });
        (run, changed)
    }
}

impl<R: WindowRule, T> RulesWindow<R, Arc<T>> {
    /// The overlay to draw when what the views should show changed; `stale`:
    /// the answer is out of date.
    pub fn overlay_change(&mut self, stale: bool) -> Option<Overlay<T>> {
        self.draw_now(self.job.generation, stale).map(|a| match a {
            Some(r) => Overlay {
                report: Some(r.clone()),
                stale,
            },
            None => Overlay::default(),
        })
    }
}

/// What an imported file's `[check]` asks that the window does not take over:
/// it keeps its own scope (none: nothing).
fn not_imported(set: &RuleSet) -> Option<String> {
    let check = CheckScope {
        local: false,
        ..set.check.clone()?
    };
    (!check.is_empty()).then(|| {
        "Rules imported. The file's [check] (circuits, routes, sections, weather cases, method, \
         …) was not taken over: this window keeps its own scope. Set it here, or open the file \
         as the project's rule file."
            .to_owned()
    })
}

/// What the views draw of an answer.
#[derive(Debug)]
pub struct Overlay<T> {
    /// The report (none: nothing drawn).
    pub report: Option<Arc<T>>,
    /// Out of date: dimmed.
    pub stale: bool,
}

impl<T> Default for Overlay<T> {
    fn default() -> Self {
        Self {
            report: None,
            stale: false,
        }
    }
}

/// `rules` alone as a rule file for their check, under its window's name.
pub fn only<R: WindowRule>(rules: Vec<R>) -> RuleSet {
    let mut set = RuleSet {
        name: R::NAME.into(),
        checks: vec![R::PART],
        ..RuleSet::default()
    };
    *R::list(&mut set) = rules;
    set
}

/// A window with `rules`, all else as it starts (tests).
#[cfg(test)]
pub fn with_rules<R, A, W>(rules: Vec<R>) -> W
where
    R: WindowRule,
    W: Default + std::ops::DerefMut<Target = RulesWindow<R, A>>,
{
    let mut w = W::default();
    w.rules = rules;
    w
}
