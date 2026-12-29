// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The parts every check window is built of (decided 2026-10-27: "Two
//! tabs, yes"; one layout for all of them), on top of
//! [`crate::check_help`]'s window, body and footer:
//!
//! - [`tabs`]: **Setup** and **Results (n)**. The setup scrolls; the
//!   results fill their tab ([`results_area`]: the table's height follows
//!   the window, no scroll inside a scroll, no handle). Results opens by
//!   itself when a run ends; Setup again when Run greys with a "Before
//!   Run" reason.
//! - The setup in a fixed order: [`section`] *1 What it checks* (one line,
//!   [`how_computed`] folded), *2 Scope* ([`ScopePicker`]), *3 Rules*,
//!   *4 Model* ([`model_section`], folded).
//! - [`ResultTable`]: the verdict banner ([`verdict`]), a toolbar (*Only
//!   violations*, on by default; *Search*; *Group by*; *Export CSV…*),
//!   columns sorted by a click on their header and widened by dragging
//!   its right border ([`ohl_ui::rows::Table::resizable`]), units in
//!   brackets in the headers, a row clicked returned to the window (it selects the object
//!   and draws the finding's weather case, [`crate::result_case`]).
//! - [`run_footer`]: Run, Stop (every check), the progress and the time
//!   left, "Before Run: …" when Run is grey, the scope in one line, then
//!   what the window adds (overrides, *Save in Performed checks*).
//! - [`RuleTable`] (*3 Rules*): one compact row per rule, the selected
//!   rule's editor below the table, one *Preset ▾* with Merge / Replace,
//!   Import / Export ([`crate::rule_table`]).
//! - [`Kept`], [`keep`]: a window's setup kept in the project, a project
//!   setting per project line (`app.<check>.<line>`), as the magnetic
//!   field's.
//! - [`RulesWindow`]: what the windows with a rule file of their own have in
//!   common, the file and the rules beside the table.

use std::collections::BTreeSet;
use std::time::Duration;

use eframe::egui;

use crate::check_help as help;
use crate::model::Model;
use crate::object_list::{Kind, Rows};
use crate::result_rows::{Order, ReadRows, RowsOf};
use crate::tick_list::{self, How, Item};

pub use crate::rule_table::{PresetPick, RuleRow, RuleTable, Summary};
#[cfg(test)]
pub use rules_window::with_rules;
pub use rules_window::{CheckExtra, Overlay, RulesWindow, WindowRule, only, project_file};

mod rules_window;

// ---------------------------------------------------------------- tabs

/// A check window's tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// What is checked and how: scrolls.
    #[default]
    Setup,
    /// The last run's results: the table fills the tab.
    Results,
}

/// What [`tabs`] keeps from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
struct TabState {
    tab: Tab,
    /// The results seen (a new one opens Results).
    generation: u64,
    /// Run was grey with a reason.
    blocked: bool,
}

/// The memory key of a window's tab.
fn tab_key(id: &str) -> egui::Id {
    egui::Id::new(("check-tab", id))
}

/// The tab window `id` shows (tests).
#[cfg(test)]
pub fn current_tab(ctx: &egui::Context, id: &str) -> Tab {
    ctx.data(|d| d.get_temp::<TabState>(tab_key(id)))
        .map(|s| s.tab)
        .unwrap_or_default()
}

/// The **Setup** and **Results (n)** tabs of check window `id`, drawn at
/// its top; the tab shown. `findings`: the count said on Results (none:
/// no run yet). `generation`: counts the results arrived — a new one
/// opens Results by itself. `blocked`: Run is grey with a "Before Run"
/// reason — when it becomes so, Setup opens (where the reason is fixed).
pub fn tabs(
    ui: &mut egui::Ui,
    id: &str,
    findings: Option<usize>,
    generation: u64,
    blocked: bool,
) -> Tab {
    let key = tab_key(id);
    let mut st = ui
        .data(|d| d.get_temp::<TabState>(key))
        .unwrap_or(TabState {
            tab: if generation > 0 {
                Tab::Results
            } else {
                Tab::Setup
            },
            generation,
            blocked,
        });
    if generation != st.generation {
        st.generation = generation;
        if generation > 0 {
            st.tab = Tab::Results;
        }
    }
    if blocked && !st.blocked {
        st.tab = Tab::Setup;
    }
    st.blocked = blocked;
    ui.horizontal(|ui| {
        if ui
            .selectable_label(st.tab == Tab::Setup, "Setup")
            .on_hover_text("What is checked and how: scope, rules, settings")
            .clicked()
        {
            st.tab = Tab::Setup;
        }
        let results = match findings {
            Some(n) => format!("Results ({n})"),
            None => "Results".to_owned(),
        };
        if ui
            .selectable_label(st.tab == Tab::Results, results)
            .on_hover_text("The last run's results (opens by itself after a run)")
            .clicked()
        {
            st.tab = Tab::Results;
        }
    });
    ui.data_mut(|d| d.insert_temp(key, st));
    st.tab
}

/// The Results tab's area of check window `id` (the same id as its
/// [`help::body`] and [`help::footer`]): the room down to the footer,
/// filled by the [`ResultTable`] in it, so that its height follows the
/// window's. What does not fit (long notes opened in a low window) scrolls:
/// the footer stays in sight (2026-12-29; before, pushed out).
pub fn results_area<R>(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.spacing_mut().item_spacing = help::ITEM_SPACING;
    let height = help::room(ui, id);
    egui::ScrollArea::vertical()
        .id_salt((id, "results-area"))
        .auto_shrink([false, false])
        .max_height(height)
        .show(ui, |ui| {
            // (Its own width, less the bar's: else the window grows with it.)
            ui.set_min_size(egui::vec2(ui.available_width(), height));
            ui.set_max_height(height);
            add(ui)
        })
        .inner
}

// ------------------------------------------------------------ the setup

/// A numbered part of the setup ("1 What it checks", "2 Scope",
/// "3 Rules"; *Model* is [`model_section`]): its heading, with the user
/// guide's button — **`title`: user guide ↗**, titled as the windows'
/// [`crate::help::guide_button`] (the help review, 2026-12-06) — when
/// `anchor` is given; the anchor when that is clicked (the window opens
/// its page there and says so in its status line).
pub fn section(
    ui: &mut egui::Ui,
    number: usize,
    title: &str,
    anchor: Option<&'static str>,
) -> Option<&'static str> {
    section_help(ui, number, title, anchor, None)
}

/// [`section`] with a **(?)** after its title holding the section's
/// explanation, `help` (short line, longer text): the grey line it had
/// under its settings (decided 2026-11-12, the vertical and radial
/// clearance windows: "move the grey lines into the help").
pub fn section_help(
    ui: &mut egui::Ui,
    number: usize,
    title: &str,
    anchor: Option<&'static str>,
    help: Option<(&str, &str)>,
) -> Option<&'static str> {
    ui.add_space(4.0);
    let mut out = None;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("{number}")).weak().strong());
        ui.strong(title);
        if let Some((short, long)) = help {
            crate::check_help::question_both(ui, short, long);
        }
        if let Some(a) = anchor
            && ui
                .small_button(guide_label(title))
                .on_hover_text(format!("Help › User guide: {title} (and its theory)"))
                .clicked()
        {
            out = Some(a);
        }
    });
    out
}

/// The label of a setup section's user guide button: **`title`: user
/// guide ↗** ([`section_help`]).
pub fn guide_label(title: &str) -> String {
    format!("{title}: user guide ↗")
}

/// *How it is computed*, folded under *What it checks*: `text` (the
/// theory in short) and `draw` (the window's drawings, painted in the
/// theme's colours as [`help::falling_tree`]).
pub fn how_computed(ui: &mut egui::Ui, id: &str, text: &str, draw: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new("How it is computed")
        .id_salt((id, "how-computed"))
        .default_open(false)
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).small());
            draw(ui);
            ui.label(
                egui::RichText::new(
                    "Drawings of every measure and rule: this window's user guide page.",
                )
                .small()
                .weak(),
            );
        });
}

/// The numbered *Model* part of the setup (check pages' guidelines §1:
/// the modelling settings, **folded by default** — the defaults are
/// sound; a user opens it to change them): its heading is the fold's.
/// `add` draws the settings when it is open.
pub fn model_section<R>(
    ui: &mut egui::Ui,
    id: &str,
    number: usize,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    ui.add_space(4.0);
    egui::CollapsingHeader::new(egui::RichText::new(format!("{number}  Model")).strong())
        .id_salt((id, "model-section"))
        .default_open(false)
        .show(ui, add)
        .body_returned
}

/// Why a check of the LiDAR points cannot run without them, and where
/// they are brought in (Vegetation, As-built wires).
pub const NO_CLOUD: &str =
    "no point cloud in this model: import one with File › Import › LiDAR points (LAS/LAZ)";

// ---------------------------------------------------------------- scope

/// What a check covers besides its rules (decided 2026-10-27: Vegetation
/// needs a circuit choice — "some of them we will model but we don't need
/// them checked"): the circuits, the routes and alignments, the sections.
/// Kept with the window's setup.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Scope {
    /// The circuits checked, by name (`""`: sections without one);
    /// `None`: every circuit (also those added later).
    pub circuits: Option<Vec<String>>,
    /// The routes checked (with [`Scope::alignments`] empty too: the
    /// whole line).
    pub routes: Vec<String>,
    /// The alignments checked besides whole routes.
    pub alignments: Vec<String>,
    /// The sections checked, by id; `None`: every section.
    pub sections: Option<Vec<String>>,
    /// **Whole line** pressed while only some routes are worked on: an
    /// untouched scope covers every route. For this session, never kept in
    /// the project nor in a rule file (a later run on a whole country is
    /// asked for again).
    #[serde(skip)]
    pub whole_line: bool,
}

impl Scope {
    /// Whether the routes worked on narrow it (decided 2026-12-17: an
    /// untouched scope covers the routes worked on): only some are worked
    /// on, no route, alignment or section is ticked, **Whole line** is not
    /// pressed. They, with their sections.
    pub fn narrowed(&self, model: &Model) -> Option<std::sync::Arc<RouteOn>> {
        let untouched =
            self.sections.is_none() && self.routes.is_empty() && self.alignments.is_empty();
        (untouched && !self.whole_line)
            .then(|| RouteOn::of(model))
            .flatten()
    }

    /// The sections a run takes of `model`'s line: those ticked; where
    /// nothing but circuits is ticked while only some routes are worked
    /// on, those of the routes worked on ([`Scope::narrowed`]), and of a
    /// circuit ticked that is on none of them, its own. None: every
    /// section.
    pub fn keeps_on(&self, model: &Model) -> Option<BTreeSet<String>> {
        let Some(on) = self.narrowed(model) else {
            return self.keeps(&model.line);
        };
        let Some(circuits) = &self.circuits else {
            return Some(on.sections.clone());
        };
        let ticked: std::collections::HashSet<&str> = circuits.iter().map(String::as_str).collect();
        let here: std::collections::HashSet<&str> = model
            .line
            .sections
            .iter()
            .filter(|s| on.sections.contains(&s.id))
            .map(|s| s.circuit_name.as_str())
            .collect();
        Some(
            model
                .line
                .sections
                .iter()
                .filter(|s| {
                    let c = s.circuit_name.as_str();
                    ticked.contains(c) && (on.sections.contains(&s.id) || !here.contains(c))
                })
                .map(|s| s.id.clone())
                .collect(),
        )
    }

    /// [`Scope::keeps_on`], every section named.
    pub fn sections_on(&self, model: &Model) -> BTreeSet<String> {
        self.keeps_on(model)
            .unwrap_or_else(|| model.line.sections.iter().map(|s| s.id.clone()).collect())
    }

    /// How many sections a run takes of `model`'s line, and their spans
    /// (a window open says so in each frame: the untouched scope's
    /// counted once per choice of routes).
    pub fn counts_on(&self, model: &Model) -> (usize, usize) {
        match self.narrowed(model) {
            None => self.counts(&model.line),
            Some(on) if self.circuits.is_none() => (on.sections.len(), on.spans),
            Some(_) => {
                let taken = self.sections_on(model);
                let of = model.line.sections.iter().filter(|s| taken.contains(&s.id));
                of.fold((0, 0), |(n, k), s| {
                    (n + 1, k + s.points.len().saturating_sub(1))
                })
            }
        }
    }

    /// [`Scope::why_not`] of a run on `model`.
    pub fn why_not_on(&self, model: &Model) -> Option<String> {
        self.why_not(&model.line).or_else(|| {
            (self.circuits.is_some()
                && self.narrowed(model).is_some()
                && self.sections_on(model).is_empty())
            .then(|| "the scope takes no section: tick a circuit (Scope)".to_owned())
        })
    }

    /// The sections of `line` it takes: of a circuit ticked, on a route
    /// or alignment ticked, ticked themselves.
    pub fn sections_of(&self, line: &ohl_line::Line) -> BTreeSet<String> {
        self.taken(line).map(|s| s.id.clone()).collect()
    }

    /// How many sections of `line` it takes, and their spans: every
    /// section counted alone without a tick (a window open says so in
    /// each frame).
    pub fn counts(&self, line: &ohl_line::Line) -> (usize, usize) {
        let spans = |s: &ohl_line::Section| s.points.len().saturating_sub(1);
        self.taken(line)
            .fold((0, 0), |(n, k), s| (n + 1, k + spans(s)))
    }

    /// The sections of [`Scope::sections_of`], none copied.
    fn taken<'a>(&self, line: &'a ohl_line::Line) -> impl Iterator<Item = &'a ohl_line::Section> {
        #[cfg(test)]
        SCOPES_READ.with(|n| n.set(n.get() + 1));
        let on = (!(self.routes.is_empty() && self.alignments.is_empty()))
            .then(|| line.wires_on(&self.routes, &self.alignments).0);
        let set = |of: &Option<Vec<String>>| {
            of.as_ref().map(|x| {
                x.iter()
                    .cloned()
                    .collect::<std::collections::HashSet<String>>()
            })
        };
        let (circuits, sections) = (set(&self.circuits), set(&self.sections));
        line.sections.iter().filter(move |s| {
            circuits
                .as_ref()
                .is_none_or(|c| c.contains(&s.circuit_name))
                && sections.as_ref().is_none_or(|x| x.contains(&s.id))
                && on.as_ref().is_none_or(|on| on.contains(&s.id))
        })
    }

    /// Whether it takes every section of the line.
    pub fn whole(&self) -> bool {
        self.circuits.is_none()
            && self.sections.is_none()
            && self.routes.is_empty()
            && self.alignments.is_empty()
    }

    /// Why a check cannot run on it, if it cannot: a circuit the line
    /// does not have (as a rule file's `[check]` may name one: its wires
    /// would be left out unsaid), a route, alignment or section id it
    /// does not have (2026-12-15, the same), nothing ticked.
    pub fn why_not(&self, line: &ohl_line::Line) -> Option<String> {
        if let Some(c) = &self.circuits
            && let Err(e) = ohl_clearance::rules::circuits_known(line, c)
        {
            return Some(format!("{e}: tick the circuits again (Scope)"));
        }
        if let Err(e) = ohl_clearance::rules::routes_known(line, &self.routes, &self.alignments) {
            return Some(format!("{e}: tick the routes again (Scope)"));
        }
        if let Some(s) = &self.sections
            && let Err(e) = ohl_clearance::rules::sections_known(line, s)
        {
            return Some(format!("{e}: tick the sections again (Scope)"));
        }
        (!line.sections.is_empty() && self.taken(line).next().is_none())
            .then(|| "the scope takes no section: tick a circuit (Scope)".to_owned())
    }

    /// From a clearance rule file's `[check]` (an empty list: every one).
    pub fn of_check(check: &ohl_clearance::rules::CheckScope) -> Self {
        Self {
            circuits: (!check.circuits.is_empty()).then(|| check.circuits.clone()),
            routes: check.routes.clone(),
            alignments: check.alignments.clone(),
            sections: (!check.sections.is_empty()).then(|| check.sections.clone()),
            whole_line: false,
        }
    }

    /// The sections of `line` it keeps; `None`: every one (the whole
    /// line).
    pub fn keeps(&self, line: &ohl_line::Line) -> Option<BTreeSet<String>> {
        (!self.whole()).then(|| self.sections_of(line))
    }

    /// The scope picker `id` last showed for `check`, while `check` is
    /// as it left it (a list of no circuit, which `[check]` cannot hold,
    /// is kept so): none when `check` changed since (another rule file).
    pub fn remembered(
        ctx: &egui::Context,
        id: &str,
        check: &ohl_clearance::rules::CheckScope,
    ) -> Option<Self> {
        let key = egui::Id::new(("check-scope", id));
        ctx.data(|d| d.get_temp::<(Scope, Scope)>(key))
            .filter(|(from, _)| *from == Self::of_check(check))
            .map(|(_, s)| s)
    }

    /// Remembers what scope picker `id` shows for `check`
    /// ([`Scope::remembered`]).
    pub fn remember(
        ctx: &egui::Context,
        id: &str,
        check: &ohl_clearance::rules::CheckScope,
        scope: Scope,
    ) {
        let key = egui::Id::new(("check-scope", id));
        ctx.data_mut(|d| d.insert_temp(key, (Self::of_check(check), scope)));
    }

    /// Into a clearance rule file's `[check]` (the rest of it kept). A
    /// list of no circuit cannot be written there (empty is every one):
    /// kept as it was, Run greyed until one is ticked.
    pub fn write_check(&self, check: &mut ohl_clearance::rules::CheckScope) {
        match &self.circuits {
            None => check.circuits.clear(),
            Some(c) if !c.is_empty() => {
                check.circuits = c.clone();
                check.circuits.sort();
            }
            Some(_) => {}
        }
        check.routes = self.routes.clone();
        check.alignments = self.alignments.clone();
        match &self.sections {
            None => check.sections.clear(),
            Some(c) if !c.is_empty() => {
                check.sections = c.clone();
                check.sections.sort();
            }
            Some(_) => {}
        }
    }
}

/// The weather cases `rules` name that the project does not have (one
/// renamed or deleted since), for the check's list of what it left out.
pub fn cases_not_in_project<'a, R: ohl_clearance::case_names::NamesCases + 'a>(
    model: &'a Model,
    rules: impl IntoIterator<Item = &'a R>,
) -> ohl_clearance::NotChecked {
    let names: Vec<&str> = model.cases.iter().map(|c| c.case.name.as_str()).collect();
    ohl_clearance::case_names::not_in_project(rules, names)
}

/// A circuit's name as shown (`""`: the sections without one).
pub fn circuit_label(name: &str) -> String {
    if name.is_empty() {
        "(no circuit name)".to_owned()
    } else {
        name.to_owned()
    }
}

/// The line's circuits, by name, sorted.
pub fn circuits_of(line: &ohl_line::Line) -> Vec<String> {
    #[cfg(test)]
    SCOPES_READ.with(|n| n.set(n.get() + 1));
    let names: BTreeSet<&str> = line
        .sections
        .iter()
        .map(|s| s.circuit_name.as_str())
        .collect();
    names.into_iter().map(str::to_owned).collect()
}

/// What the checks' rule editors offer of the line (decided 2026-11-10:
/// five windows made these lists from the line again every frame, each
/// with its own copy of the code): made once per version of what they
/// read — the line ([`crate::model::Model::line_version`]), the route
/// worked on, the weather cases' names — and kept by the window. The
/// case groups are the weather case file's as read last, shared
/// ([`crate::case_groups::groups_shared`]).
#[derive(Debug, Clone, Default)]
pub struct LineChoices {
    /// What the lists were made from: the line's version and the route
    /// worked on (none: never made). The cases' names are compared
    /// themselves.
    made_for: Option<(u64, BTreeSet<String>)>,
    /// The weather cases' names, in the model's order.
    pub cases: Vec<String>,
    /// The weather case groups.
    pub groups: std::sync::Arc<Vec<ohl_weather::CaseGroup>>,
    /// The nominal voltages of the line's circuits that have one, kV,
    /// ascending, each once.
    pub voltages: Vec<f64>,
    /// As `voltages`, with 0 for what has none (earthed wires).
    pub voltages_or_zero: Vec<f64>,
    /// The wire types of the line's sections, sorted, each once.
    pub types: Vec<String>,
    /// The line's systems, then "none".
    pub systems: Vec<String>,
    /// The wire types of the sections on the route worked on (all
    /// without one), sorted, each once.
    pub route_types: Vec<String>,
    /// The systems with a section on the route worked on, sorted.
    pub route_systems: Vec<String>,
}

impl LineChoices {
    /// The lists for `model` now: made again when its line, the route
    /// worked on or the cases' names changed; the groups asked of the
    /// weather case file's cache every time.
    pub fn of(&mut self, model: &Model) -> &Self {
        let same = self
            .made_for
            .as_ref()
            .is_some_and(|(v, r)| *v == model.line_version && *r == model.work_routes)
            && self
                .cases
                .iter()
                .eq(model.cases.iter().map(|c| &c.case.name));
        if !same {
            *self = Self::made(model);
            #[cfg(test)]
            CHOICES_MADE.with(|n| n.set(n.get() + 1));
        }
        self.groups = crate::case_groups::groups_shared(model);
        self
    }

    /// The lists of `model` (the groups left empty).
    fn made(model: &Model) -> Self {
        let line = &model.line;
        let kv = |zero: bool| {
            let mut v: Vec<f64> = ohl_clearance::case::voltages_of(line)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|p| match p {
                    Some(p) => Some(p.nominal_kv),
                    None => zero.then_some(0.0),
                })
                .collect();
            v.sort_by(f64::total_cmp);
            v.dedup();
            v
        };
        let sorted_once = |mut v: Vec<String>| {
            v.sort();
            v.dedup();
            v
        };
        // With a route worked on: what has a section on it (2026-11-01).
        let on = model.scope();
        let sections: Vec<&ohl_line::Section> = line
            .sections
            .iter()
            .filter(|s| on.as_ref().is_none_or(|o| o.sections.contains(&s.id)))
            .collect();
        let mut systems: Vec<String> = line.systems.iter().map(|s| s.id.clone()).collect();
        systems.push("none".into());
        let mut route_systems: Vec<String> = line
            .systems
            .iter()
            .filter(|y| {
                sections
                    .iter()
                    .any(|s| s.system.as_deref() == Some(y.id.as_str()))
            })
            .map(|s| s.id.clone())
            .collect();
        route_systems.sort();
        Self {
            made_for: Some((model.line_version, model.work_routes.clone())),
            cases: model.cases.iter().map(|c| c.case.name.clone()).collect(),
            groups: Default::default(),
            voltages: kv(false),
            voltages_or_zero: kv(true),
            types: sorted_once(line.sections.iter().map(|s| s.cable.clone()).collect()),
            systems,
            route_types: sorted_once(sections.iter().map(|s| s.cable.clone()).collect()),
            route_systems,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Counts the times a [`LineChoices`] made its lists (tests).
    static CHOICES_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Counts the times a [`Scope`] was looked up in the line (tests: a
    /// closed window never does, `bench.rs`).
    static SCOPES_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times a scope was looked up in the line on this thread.
#[cfg(test)]
pub(crate) fn scopes_read() -> usize {
    SCOPES_READ.with(std::cell::Cell::get)
}

/// Counts the line's spans listed for a window as a scope looked up.
#[cfg(test)]
pub(crate) fn line_read() {
    SCOPES_READ.with(|n| n.set(n.get() + 1));
}

/// Under a window's rules: what its rule file holds that the window of
/// `part` does not check, kept and written back.
pub fn kept_said(
    ui: &mut egui::Ui,
    kept: &ohl_clearance::kept::Kept,
    part: ohl_clearance::rules::PresetCheck,
) {
    for words in kept.words(part) {
        ui.label(egui::RichText::new(words).small().weak());
    }
}

/// The weather cases of a check's scope.
pub enum Cases<'a> {
    /// Several, ticked (indices in `names`).
    Many(&'a [String], &'a mut Vec<usize>),
    /// One (an index in `names`).
    One(&'a [String], &'a mut usize),
}

/// The scope of a check (decided 2026-10-27: the same widget in every
/// window): circuits, routes and alignments, sections (optional), weather
/// cases, each a menu that stays open on a tick (the standing
/// rule) over a [`tick_list`] (search, All / None / Invert, the count),
/// and the scope said in one line.
pub struct ScopePicker<'a> {
    id: &'a str,
    line: &'a ohl_line::Line,
    scope: Option<&'a mut Scope>,
    sections: bool,
    cases: Option<Cases<'a>>,
    model: Option<&'a Model>,
    /// What the window does with the other routes' rows, on hover.
    note: &'a str,
    on: Option<std::sync::Arc<RouteOn>>,
    others: Others,
}

/// What a run does with the routes not worked on, as its window says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Others {
    /// It takes what is ticked, also on them.
    #[default]
    Ticked,
    /// It always takes the whole line.
    Taken,
    /// It leaves them out.
    LeftOut,
}

/// The routes worked on as the scope menus offer them (decided
/// 2026-11-01: "filter … the available circuits and systems … to the one
/// being worked on"; several routes since 2026-12-10): the routes themselves
/// and their sections.
#[derive(Debug, Clone, Default)]
pub struct RouteOn {
    /// The routes' ids.
    pub routes: BTreeSet<String>,
    /// Their sections.
    pub sections: BTreeSet<String>,
    /// How many spans those have.
    pub spans: usize,
}

impl RouteOn {
    /// The routes `model` works on (none: all routes), made once per
    /// version of the line and choice of routes.
    pub fn of(model: &crate::model::Model) -> Option<std::sync::Arc<Self>> {
        let routes = model.working_on()?.clone();
        model
            .kept
            .route_on
            .get((model.line_version, routes.clone()), || {
                let scope = model.scope_kept()?;
                let spans = model
                    .line
                    .sections
                    .iter()
                    .filter(|s| scope.sections.contains(&s.id))
                    .map(|s| s.points.len().saturating_sub(1))
                    .sum();
                Some(std::sync::Arc::new(Self {
                    routes,
                    sections: scope.sections.clone(),
                    spans,
                }))
            })
    }
}

/// The height of a scope menu's list, px.
const SCOPE_LIST: f32 = 260.0;

impl<'a> ScopePicker<'a> {
    /// The scope picker of window `id` on `line`: nothing in it yet.
    pub fn new(id: &'a str, line: &'a ohl_line::Line) -> Self {
        Self {
            id,
            line,
            scope: None,
            sections: false,
            cases: None,
            model: None,
            note: "",
            on: None,
            others: Others::Ticked,
        }
    }

    /// Its lists with the routes `model` works on first, the rest under
    /// *Other routes*. `note`: what the check does with the others (on
    /// hover; empty: it takes them as the rest).
    pub fn lists_of(mut self, model: &'a Model, note: &'a str) -> Self {
        self.model = Some(model);
        self.note = note;
        self
    }

    /// [`Self::lists_of`] with the routes worked on said under the menus,
    /// and what a run does with the others.
    pub fn route_of(mut self, model: &'a Model, others: Others) -> Self {
        self.on = RouteOn::of(model);
        self.others = others;
        let note = match others {
            Others::LeftOut => NOT_RUN,
            Others::Ticked | Others::Taken => RUN_TOO,
        };
        self.lists_of(model, note)
    }

    /// The circuits and the routes (and with `sections`, the sections).
    pub fn wires(mut self, scope: &'a mut Scope, sections: bool) -> Self {
        self.scope = Some(scope);
        self.sections = sections;
        self
    }

    /// The weather cases.
    pub fn cases(mut self, cases: Cases<'a>) -> Self {
        self.cases = Some(cases);
        self
    }

    /// The pickers in a row, the summary under them. True when something
    /// changed.
    pub fn ui(self, ui: &mut egui::Ui) -> bool {
        let Self {
            id,
            line,
            scope,
            sections,
            cases,
            model,
            note,
            on,
            others,
        } = self;
        // What an untouched list covers: the routes worked on, where the
        // window runs what is ticked and Whole line is not pressed.
        let narrows = on.is_some() && others == Others::Ticked;
        let untouched = if narrows && scope.as_ref().is_some_and(|s| !s.whole_line) {
            tick_list::Untouched::Worked
        } else {
            tick_list::Untouched::Every
        };
        let lists = Lists {
            id,
            line,
            model,
            note,
            untouched,
            narrows,
        };
        let mut changed = false;
        let mut summary: Vec<String> = Vec::new();
        ui.horizontal_wrapped(|ui| {
            if let Some(scope) = scope {
                changed |= circuits_menu(ui, &lists, scope);
                changed |= routes_menu(ui, &lists, scope);
                if sections {
                    changed |= sections_menu(ui, &lists, scope);
                }
                if narrows {
                    let pressed = whole_line_button(ui, line, &mut scope.whole_line);
                    if pressed && scope.whole_line {
                        scope.routes.clear();
                        scope.alignments.clear();
                        scope.sections = None;
                    }
                    changed |= pressed;
                }
                summary.push(match model {
                    Some(m) => {
                        let key = (scope.clone(), sections, narrows);
                        let id = egui::Id::new(("scope-words", id));
                        crate::object_list::kept_for(ui.ctx(), id, m, &key, || {
                            if narrows {
                                scope_words_on(m, scope, sections)
                            } else {
                                scope_words(line, scope, sections)
                            }
                        })
                        .to_string()
                    }
                    None => scope_words(line, scope, sections),
                });
            }
            if let Some(cases) = cases {
                let (c, words) = cases_menu(ui, id, cases);
                changed |= c;
                summary.push(words);
            }
        });
        if let Some(on) = &on {
            let routes: Vec<&str> = on.routes.iter().map(String::as_str).collect();
            let routes = format!(
                "{} {}",
                if routes.len() == 1 { "route" } else { "routes" },
                routes.join(", ")
            );
            let of = format!(
                "Versions › Working on…: {} of {} sections",
                on.sections.len(),
                line.sections.len()
            );
            summary.push(match others {
                Others::Ticked => format!(
                    "working on {routes} ({of}; nothing ticked: those; what is ticked on the \
                     other routes is run too; Whole line: every route)"
                ),
                Others::Taken => format!(
                    "working on {routes} ({of}; the whole line is computed, the other routes too)"
                ),
                Others::LeftOut => {
                    format!("kept to {routes} ({of}; what is ticked outside is kept, not run)")
                }
            });
        }
        if !summary.is_empty() {
            ui.label(egui::RichText::new(summary.join(", ")).small().weak());
        }
        changed
    }
}

/// The scope in words: "2 of 3 circuits, the whole line, 4 of 12
/// sections".
pub fn scope_words(line: &ohl_line::Line, scope: &Scope, sections: bool) -> String {
    let mut out = match &scope.circuits {
        None => "every circuit".to_owned(),
        Some(c) => {
            let all = circuits_of(line);
            let n = all.iter().filter(|x| c.contains(x)).count();
            format!(
                "{n} of {} circuit{}",
                all.len(),
                if all.len() == 1 { "" } else { "s" }
            )
        }
    };
    out.push_str(&match (scope.routes.len(), scope.alignments.len()) {
        (0, 0) => ", the whole line".to_owned(),
        (r, a) => format!(", {r} route(s), {a} alignment(s)"),
    });
    if sections || scope.sections.is_some() {
        let (n, _) = scope.counts(line);
        out.push_str(&format!(", {n} of {} sections", line.sections.len()));
    }
    out
}

/// [`scope_words`] of a run on `model`: "every circuit, the routes worked
/// on, 312 of 50936 sections" where nothing is ticked and only some routes
/// are worked on ([`Scope::narrowed`]).
pub fn scope_words_on(model: &Model, scope: &Scope, sections: bool) -> String {
    if scope.narrowed(model).is_none() {
        return scope_words(&model.line, scope, sections);
    }
    let words = scope_words(&model.line, scope, false);
    let (n, _) = scope.counts_on(model);
    format!(
        "{}, {n} of {} sections",
        words.replace(", the whole line", ", the routes worked on"),
        model.line.sections.len()
    )
}

/// A tick per item of `all`, `chosen` the ticked; whether one changed (the
/// menu stays open).
pub(crate) fn ticks(ui: &mut egui::Ui, all: &[String], chosen: &mut Vec<String>) -> bool {
    let mut changed = false;
    for item in all {
        let mut on = chosen.contains(item);
        if ui.checkbox(&mut on, item).changed() {
            if on {
                chosen.push(item.clone());
            } else {
                chosen.retain(|x| x != item);
            }
            changed = true;
        }
    }
    for gone in chosen.clone().iter().filter(|x| !all.contains(x)) {
        let mut on = true;
        if ui
            .checkbox(&mut on, format!("{gone} (not in the model)"))
            .changed()
        {
            chosen.retain(|x| x != gone);
            changed = true;
        }
    }
    changed
}

/// [`ticks`] of a rule's circuits, `rows` the line's: a line of few shows
/// them all, one of many a list with a search, those of the routes worked
/// on first ([`tick_list::object_ticks`]). None ticked: every circuit, as
/// before.
pub(crate) fn circuit_ticks(
    ui: &mut egui::Ui,
    id: &str,
    rows: &Rows,
    chosen: &mut Vec<String>,
) -> bool {
    let all = || rows.iter().map(|r| r.key.clone()).collect::<Vec<_>>();
    if !rows.has_others() && rows.len() <= 12 {
        return ticks(ui, &all(), chosen);
    }
    let how = How {
        bare: true,
        ..How::default()
    };
    let mut ticked = Some(std::mem::take(chosen));
    let mut changed =
        tick_list::object_ticks(ui, ("rule-circuits", id), rows, how, &mut ticked, 220.0);
    *chosen = ticked.unwrap_or_default();
    // Those the model does not have, to untick.
    let gone: Vec<String> = chosen
        .iter()
        .filter(|c| rows.find(c).is_none())
        .cloned()
        .collect();
    if !gone.is_empty() {
        let mut left = gone.clone();
        if ticks(ui, &[], &mut left) {
            chosen.retain(|c| !gone.contains(c) || left.contains(c));
            changed = true;
        }
    }
    changed
}

/// The file of a window's rules in a project: in its clearance rules (its
/// working copy), else next to the model, named `{line}.{name}`.
pub(crate) fn project_rule_file(model: &Model, name: &str) -> std::path::PathBuf {
    let model_file = &model.sources.file;
    let line = model_file
        .file_name()
        .map_or(String::from("line"), |n| n.to_string_lossy().into_owned());
    let stem = line.split('.').next().unwrap_or("line").to_owned();
    let dir = model
        .library_dir
        .as_ref()
        .filter(|_| model.editing.is_ok())
        .map(|w| w.join("rules"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| ohl_core::files::dir_of(model_file));
    dir.join(format!("{stem}.{name}"))
}

/// The status line after writing a window's rule file: `written` is how
/// the write went; the project's working copy goes into the project.
pub(crate) fn rule_file_status(
    written: Result<(), String>,
    file: &std::path::Path,
    model: &mut Model,
) -> (String, bool) {
    let in_project = model
        .library_dir
        .as_ref()
        .is_some_and(|w| file.starts_with(w));
    match written {
        Ok(()) if in_project => match model.store_libraries() {
            Ok(_) => ("kept in the project".to_owned(), false),
            Err(e) => (format!("keeping the rules in the project: {e}"), true),
        },
        Ok(()) => (format!("kept in {}", file.display()), false),
        Err(e) => (e, true),
    }
}

/// Asks where to export a window's rules, offered as `name`, and writes
/// them: the window's status line (none: cancelled).
pub(crate) fn export_rules(
    name: &str,
    rules: impl FnOnce() -> ohl_clearance::RuleSet,
) -> Option<(String, bool)> {
    let file = crate::rule_table::export_file(name)?;
    Some(match rules().save(&file) {
        Ok(()) => (format!("exported to {}", file.display()), false),
        Err(e) => (e, true),
    })
}

/// Whether what a window's views draw changed: `drawn` is what they drew
/// last (`key`: what they draw now). `None`: it did not; else whether they
/// drew nothing of it before (nothing to take off).
pub(crate) fn drawn_anew<K: PartialEq>(drawn: &mut Option<K>, key: K) -> Option<bool> {
    if drawn.as_ref() == Some(&key) {
        return None;
    }
    Some(drawn.replace(key).is_none())
}

/// A tick menu of the scope: `title` on its button, `list` inside.
fn tick_menu(ui: &mut egui::Ui, id: (&str, &str), title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.push_id(id, |ui| {
        crate::menu::options_menu(ui, title, |ui| {
            ui.set_min_width(260.0);
            add(ui);
        });
    });
}

/// What a scope picker's menus list ([`ScopePicker`]).
struct Lists<'a> {
    /// The window's.
    id: &'a str,
    line: &'a ohl_line::Line,
    model: Option<&'a Model>,
    note: &'a str,
    /// What a list nothing is ticked in covers.
    untouched: tick_list::Untouched,
    /// Only some routes are worked on and the window runs what is ticked.
    narrows: bool,
}

/// **Whole line**: the run covers every route while only some are worked
/// on; one click, pressed while it does. The circuits ticked stay.
pub fn whole_line_button(ui: &mut egui::Ui, line: &ohl_line::Line, on: &mut bool) -> bool {
    let words = if *on {
        "The run covers every route of the line (of the circuits ticked), not only those worked \
         on. Click: back to the routes worked on. For this session only."
            .to_owned()
    } else {
        format!(
            "Run this check on every route of the line once ({} sections), not only on those \
             worked on: a longer run on a large line. The routes, alignments and sections ticked \
             here are cleared; the circuits stay. For this session only.",
            crate::object_list::thousands(line.sections.len())
        )
    };
    let pressed = ui
        .add(
            egui::Button::new("Whole line")
                .selected(*on)
                .frame_when_inactive(true),
        )
        .on_hover_text(words)
        .clicked();
    if pressed {
        *on = !*on;
    }
    pressed
}

impl Lists<'_> {
    /// The line's objects of `kind`, those of the routes worked on first.
    fn rows(&self, kind: Kind) -> std::sync::Arc<Rows> {
        match self.model {
            Some(m) => m.object_rows(kind),
            None => std::sync::Arc::new(crate::object_list::line_rows(
                self.line,
                &crate::model::RoutesOf::of(self.line),
                &[],
                None,
                kind,
            )),
        }
    }

    /// How many of `rows` are ticked, of how many.
    fn count(
        &self,
        ctx: &egui::Context,
        list: (&str, &str),
        rows: &Rows,
        chosen: &Option<Vec<String>>,
    ) -> (usize, usize) {
        let (worked, others) = tick_list::counts(ctx, list, rows, chosen, self.untouched);
        (worked + others, rows.len())
    }

    /// How a list behaves.
    fn how(&self) -> How<'_> {
        How {
            note: self.note,
            untouched: self.untouched,
            ..How::default()
        }
    }
}

/// After a change of the routes or sections ticked, `n` of `rows` ticked
/// now, where only some routes are worked on: every row (by **All**, or one
/// by one) is the whole line, as its button; what is ticked one by one is
/// not.
fn whole_line_from(lists: &Lists<'_>, rows: &Rows, scope: &mut Scope, n: usize) {
    if lists.narrows {
        if n == rows.len() && rows.has_others() {
            scope.whole_line = true;
        } else if n > 0 {
            scope.whole_line = false;
        }
    }
}

/// What a check that takes what is ticked does with the routes not worked
/// on.
pub const RUN_TOO: &str = "Not on the routes worked on (Versions › Working on…): what is ticked \
     here is run too; beside Run stands how much.";

/// How many `one`s (a section, a span) a run's ticks take on routes not
/// worked on, and whether they are `run`; none: not one.
pub fn others_words(model: &Model, others: usize, one: &str, run: bool) -> Option<String> {
    (model.working_on().is_some() && others > 0).then(|| {
        format!(
            "{} ticked on routes not worked on: {}",
            count(others, one),
            if run { "run too" } else { "kept, not run" }
        )
    })
}

/// How many sections `scope` takes on routes `model` does not work on:
/// of those it `run`s, else (a check that always keeps to the routes
/// worked on) of those ticked.
pub fn others_in(model: &Model, scope: &Scope, run: bool) -> usize {
    let Some(on) = RouteOn::of(model) else {
        return 0;
    };
    let taken = if run {
        scope.keeps_on(model)
    } else {
        scope.keeps(&model.line)
    };
    match taken {
        None => model.line.sections.len().saturating_sub(on.sections.len()),
        Some(taken) => taken.difference(&on.sections).count(),
    }
}

/// How many sections `scope` takes on routes not worked on, beside Run of
/// window `id`, `run` with the rest or not; none: not one.
pub fn others_beside_run(
    ctx: &egui::Context,
    id: &str,
    model: &Model,
    scope: &Scope,
    run: bool,
) -> Option<String> {
    model.working_on()?;
    let id = egui::Id::new(("others-beside-run", id, run));
    let words = crate::object_list::kept_for(ctx, id, model, scope, || {
        others_words(model, others_in(model, scope, run), "section", run)
    });
    (*words).clone()
}

/// The scope beside Run, of window `id`: [`scope_words`] and how much of
/// it is on routes not worked on, `run` with the rest or not.
pub fn run_words(
    ctx: &egui::Context,
    id: &str,
    model: &Model,
    scope: &Scope,
    sections: bool,
    run: bool,
) -> String {
    let id = egui::Id::new(("run-words", id, sections, run));
    crate::object_list::kept_for(ctx, id, model, scope, || {
        let mut words = if run {
            scope_words_on(model, scope, sections)
        } else {
            scope_words(&model.line, scope, sections)
        };
        if let Some(o) = others_words(model, others_in(model, scope, run), "section", run) {
            words.push_str(&format!("; {o}"));
        }
        words
    })
    .to_string()
}

/// What a check kept to the routes worked on does with the others.
pub const NOT_RUN: &str = "Not on the routes worked on: ticked or not, it is left out of the run; \
     the tick is kept for when its route is worked on too (Versions › Working on…).";

/// The names ticked in `list` that `rows` do not have (from a rule file's
/// `[check]`, refused by Run) go once it is ticked again.
fn known_only(list: &mut Option<Vec<String>>, rows: &Rows) {
    if let Some(list) = list {
        let known: std::collections::HashSet<&str> = rows.iter().map(|r| r.key.as_str()).collect();
        list.retain(|n| known.contains(n.as_str()));
    }
}

fn circuits_menu(ui: &mut egui::Ui, lists: &Lists<'_>, scope: &mut Scope) -> bool {
    let (id, rows) = (lists.id, lists.rows(Kind::Circuits));
    let list = (id, "circuit-list");
    tick_list::keep(ui, list);
    let title = match &scope.circuits {
        None => match lists.untouched {
            tick_list::Untouched::Every => "Circuits: every one".to_owned(),
            tick_list::Untouched::Worked => "Circuits: of the routes worked on".to_owned(),
        },
        c => {
            let (n, of) = lists.count(ui.ctx(), list, &rows, c);
            format!("Circuits: {n} of {of}")
        }
    };
    let mut changed = false;
    tick_menu(ui, (id, "circuits"), &title, |ui| {
        ui.label(
            egui::RichText::new("Only the wires of the circuits ticked are checked")
                .small()
                .weak(),
        );
        changed = tick_list::object_ticks(
            ui,
            list,
            &rows,
            lists.how(),
            &mut scope.circuits,
            SCOPE_LIST,
        );
    });
    if changed {
        known_only(&mut scope.circuits, &rows);
        let (n, _) = lists.count(ui.ctx(), list, &rows, &scope.circuits);
        if n == rows.len() && lists.narrows && rows.has_others() {
            // Every circuit, those of the other routes too.
            scope.whole_line |=
                scope.routes.is_empty() && scope.alignments.is_empty() && scope.sections.is_none();
            scope.circuits = None;
        }
    }
    changed
}

fn routes_menu(ui: &mut egui::Ui, lists: &Lists<'_>, scope: &mut Scope) -> bool {
    let (id, line) = (lists.id, lists.line);
    if line.routes.is_empty() && line.alignments.is_empty() {
        return false;
    }
    let rows = lists.rows(Kind::RoutesAndAlignments);
    let list = (id, "route-list");
    tick_list::keep(ui, list);
    let mut chosen: Option<Vec<String>> =
        (!(scope.routes.is_empty() && scope.alignments.is_empty())).then(|| {
            scope
                .routes
                .iter()
                .map(|r| format!("r:{r}"))
                .chain(scope.alignments.iter().map(|a| format!("a:{a}")))
                .collect()
        });
    let title = match (scope.routes.len(), scope.alignments.len()) {
        (0, 0) => match lists.untouched {
            tick_list::Untouched::Every => "Routes: the whole line".to_owned(),
            tick_list::Untouched::Worked => "Routes: those worked on".to_owned(),
        },
        (1, 0) => format!("Routes: route {}", scope.routes[0]),
        (0, 1) => format!("Routes: alignment {}", scope.alignments[0]),
        (r, a) => format!("Routes: {r} route(s), {a} alignment(s)"),
    };
    let mut changed = false;
    tick_menu(ui, (id, "routes"), &title, |ui| {
        ui.label(
            egui::RichText::new(match lists.untouched {
                tick_list::Untouched::Every => {
                    "None ticked (or all): the whole line. A route ticked takes all of it, an \
                     alignment its own sections"
                }
                tick_list::Untouched::Worked => {
                    "Nothing changed, or none ticked: the routes worked on; all: the whole line. \
                     A route ticked takes all of it, an alignment its own sections"
                }
            })
            .small()
            .weak(),
        );
        if tick_list::object_ticks(ui, list, &rows, lists.how(), &mut chosen, SCOPE_LIST) {
            changed = true;
        }
    });
    if changed {
        // An id the line does not have (from a rule file's `[check]`,
        // refused by Run) goes once the routes are ticked again.
        known_only(&mut chosen, &rows);
        // Every one ticked is the whole line, as none.
        let (n, _) = lists.count(ui.ctx(), list, &rows, &chosen);
        let all = n == rows.len();
        whole_line_from(lists, &rows, scope, n);
        let keys = if all {
            Vec::new()
        } else {
            chosen.unwrap_or_default()
        };
        let of = |prefix: &str| -> Vec<String> {
            let mut v: Vec<String> = keys
                .iter()
                .filter_map(|k| k.strip_prefix(prefix).map(str::to_owned))
                .collect();
            v.sort();
            v
        };
        scope.routes = of("r:");
        scope.alignments = of("a:");
    }
    changed
}

fn sections_menu(ui: &mut egui::Ui, lists: &Lists<'_>, scope: &mut Scope) -> bool {
    let (id, rows) = (lists.id, lists.rows(Kind::Sections));
    let list = (id, "section-list");
    tick_list::keep(ui, list);
    let title = match &scope.sections {
        None => match lists.untouched {
            tick_list::Untouched::Every => "Sections: every one".to_owned(),
            tick_list::Untouched::Worked => "Sections: of the routes worked on".to_owned(),
        },
        c => {
            let (n, of) = lists.count(ui.ctx(), list, &rows, c);
            format!("Sections: {n} of {of}")
        }
    };
    let mut changed = false;
    tick_menu(ui, (id, "sections"), &title, |ui| {
        ui.label(
            egui::RichText::new("Optional: only these sections (with the circuits and routes)")
                .small()
                .weak(),
        );
        changed = tick_list::object_ticks(
            ui,
            list,
            &rows,
            lists.how(),
            &mut scope.sections,
            SCOPE_LIST,
        );
    });
    if changed {
        known_only(&mut scope.sections, &rows);
        let (n, _) = lists.count(ui.ctx(), list, &rows, &scope.sections);
        whole_line_from(lists, &rows, scope, n);
        if n == rows.len() {
            scope.sections = None;
        }
    }
    changed
}

fn cases_menu(ui: &mut egui::Ui, id: &str, cases: Cases<'_>) -> (bool, String) {
    let mut changed = false;
    match cases {
        Cases::One(names, case) => {
            if names.is_empty() {
                return (false, "no weather case".into());
            }
            ui.label("Weather case");
            crate::job::case_combo(ui, &format!("{id}-scope-case"), names, case);
            (false, format!("case {}", names[*case]))
        }
        Cases::Many(names, ticked) => {
            let items: Vec<Item> = names
                .iter()
                .enumerate()
                .map(|(k, n)| Item::new(k.to_string(), n.clone()))
                .collect();
            let mut chosen: Option<Vec<String>> =
                Some(ticked.iter().map(|k| k.to_string()).collect());
            let n = ticked.iter().filter(|k| **k < names.len()).count();
            let title = format!("Weather cases: {n} of {}", names.len());
            tick_menu(ui, (id, "cases"), &title, |ui| {
                changed =
                    tick_list::tick_list(ui, (id, "case-list"), &items, &mut chosen, SCOPE_LIST);
            });
            if changed {
                *ticked = match chosen {
                    None => (0..names.len()).collect(),
                    Some(c) => {
                        let mut v: Vec<usize> = c.iter().filter_map(|k| k.parse().ok()).collect();
                        v.sort_unstable();
                        v.dedup();
                        v
                    }
                };
            }
            (
                changed,
                format!("{n} weather case{}", if n == 1 { "" } else { "s" }),
            )
        }
    }
}

// --------------------------------------------------------- results

/// The verdict over the results, first (generalised from the ground
/// windows' banner): red with the worst finding when `failing`, green
/// when every rule is met. True when it was clicked (`clickable`: it
/// leads to the worst finding).
pub fn verdict(ui: &mut egui::Ui, failing: bool, text: &str, clickable: bool) -> bool {
    let color = if failing {
        ui.visuals().error_fg_color
    } else {
        crate::menu::ok_color(ui)
    };
    boxed(ui, color, text, clickable)
}

/// The headline of a report, in the colour of its judgement: green only
/// where every value was compared and holds, red where something is not
/// checked, as in every check window (2026-12-27; orange before), and beyond
/// a limit, else the text's.
pub fn judged(ui: &mut egui::Ui, j: ohl_document::Judgement, text: &str) {
    use ohl_document::Judgement;
    let color = match j {
        Judgement::ValuesOnly => ui.visuals().text_color(),
        Judgement::Holds => crate::menu::ok_color(ui),
        Judgement::NotAllChecked | Judgement::Over => ui.visuals().error_fg_color,
    };
    boxed(ui, color, &format!("{}. {text}", j.words()), false);
}

/// `text` in a box of `color`; true when it was clicked.
fn boxed(ui: &mut egui::Ui, color: egui::Color32, text: &str, clickable: bool) -> bool {
    let r = egui::Frame::group(ui.style())
        .stroke(egui::Stroke::new(1.5, color))
        .fill(color.gamma_multiply(0.12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(egui::RichText::new(text).strong().color(color))
                    .sense(egui::Sense::click()),
            )
        })
        .inner;
    if clickable {
        r.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Bring the views to it")
            .clicked()
    } else {
        false
    }
}

/// [`verdict`] of a check that left `left_out` things unchecked, each said
/// in its notes (2026-12-24): never "met" while there is one. How many of
/// its `notes` are not checked and how many not on the safe side is counted
/// in it, as in the head line of its report
/// ([`ohl_clearance::not_checked::head_line`]).
pub fn verdict_all(
    ui: &mut egui::Ui,
    failing: bool,
    text: &str,
    clickable: bool,
    left_out: usize,
    notes: &[String],
) -> bool {
    let text = &ohl_clearance::not_checked::head_line(text, notes);
    if left_out == 0 {
        return verdict(ui, failing, text, clickable);
    }
    let notes = match left_out {
        1 => "see the note".to_owned(),
        n => format!("see the {n} notes"),
    };
    let text = match text.strip_prefix("✔ ") {
        Some(met) => format!("NOT ALL CHECKED: {notes}. Of what was checked: {met}"),
        None => format!("{text}. NOT ALL CHECKED: {notes}"),
    };
    verdict(ui, true, &text, clickable)
}

/// The table's rows of what a check did not check: `cells` gives a row's
/// cells of its span (or "-"), its rule and why.
pub fn not_checked_rows(
    not: &ohl_clearance::NotChecked,
    line: &ohl_line::Line,
    cells: impl Fn(Cell, Cell, Cell) -> Vec<Cell>,
) -> Vec<Row> {
    not.rows()
        .iter()
        .map(|r| {
            let of = r.span.map(selection_of);
            let span = match &of {
                Some(crate::selection::Selection::Span { section, span }) => {
                    Cell::span(section, *span)
                }
                Some(other) => Cell::text(other.describe()),
                None => Cell::text("-"),
            };
            let row = Row::new(
                cells(
                    span,
                    Cell::text(&r.entry.rule),
                    Cell::text(format!("NOT CHECKED: {}", r.why())).bad(true),
                ),
                true,
            );
            match of {
                Some(what) => row.export(structures_of(line, &what)),
                None => row,
            }
        })
        .collect()
}

/// The span (or jumper) of a wire that was not checked.
pub fn selection_of(s: &ohl_clearance::not_checked::SpanWithout) -> crate::selection::Selection {
    match s.section.strip_prefix("jumper:") {
        Some(j) => crate::selection::Selection::Jumper(j.to_owned()),
        None => crate::selection::Selection::Span {
            section: s.section.clone(),
            span: s.span,
        },
    }
}

/// A column of a [`ResultTable`].
#[derive(Debug, Clone)]
pub struct Col {
    /// Its header, the unit in brackets (`Required [m]`).
    pub head: String,
    /// What it shows, on hover.
    pub tip: String,
    /// Numbers: right-aligned.
    pub num: bool,
}

impl Col {
    /// A column of text.
    pub fn text(head: impl Into<String>) -> Self {
        Self {
            head: head.into(),
            tip: String::new(),
            num: false,
        }
    }

    /// A column of numbers (right-aligned).
    pub fn num(head: impl Into<String>) -> Self {
        Self {
            head: head.into(),
            tip: String::new(),
            num: true,
        }
    }

    /// With a tip on its header.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }
}

/// How a cell sorts.
#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    /// By value (a span number, a distance…).
    Num(f64),
    /// By text.
    Text(String),
}

/// A cell of a [`ResultTable`].
#[derive(Debug, Clone)]
pub struct Cell {
    /// What it shows.
    pub text: String,
    /// How it sorts.
    pub key: Key,
    /// Shown in the error colour (the value below its requirement).
    pub bad: bool,
    /// Shown in the warning colour (not checked), unless `bad`.
    pub open: bool,
    /// More about it on hover (e.g. how it was found), before the row's
    /// own hover.
    pub tip: Option<String>,
}

impl Cell {
    /// A text cell.
    pub fn text(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            key: Key::Text(text.to_lowercase()),
            text,
            bad: false,
            open: false,
            tip: None,
        }
    }

    /// A number with `digits` decimals (`None`: "-", sorted last).
    pub fn num(v: Option<f64>, digits: usize) -> Self {
        Self {
            text: crate::job::or_dash(v, digits),
            key: Key::Num(v.unwrap_or(f64::INFINITY)),
            bad: false,
            open: false,
            tip: None,
        }
    }

    /// A margin in metres with two decimals; one below 0 with as many as it
    /// takes to be seen ([`ohl_clearance::written`]).
    pub fn margin(m: Option<f64>) -> Self {
        let digits = m.map_or(2, |m| ohl_clearance::written::decimals(m, 0.0, 2));
        Self::num(m, digits)
    }

    /// A cell shown as `text`, sorted by `v`.
    pub fn sorted(text: impl Into<String>, v: f64) -> Self {
        Self {
            text: text.into(),
            key: Key::Num(v),
            bad: false,
            open: false,
            tip: None,
        }
    }

    /// A span (or anything else) by its selection: its name 1-based
    /// ([`crate::selection::Selection::describe`]), sorted by its section
    /// then its number.
    pub fn span(section: &str, span: usize) -> Self {
        let sel = crate::selection::Selection::Span {
            section: section.to_owned(),
            span,
        };
        Self {
            text: sel.describe(),
            key: Key::Text(format!("{section}\u{0}{span:08}")),
            bad: false,
            open: false,
            tip: None,
        }
    }

    /// Shown in the error colour.
    pub fn bad(mut self, bad: bool) -> Self {
        self.bad = bad;
        self
    }

    /// Shown in the warning colour.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// `tip` on hover (none when empty).
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        let tip = tip.into();
        self.tip = (!tip.is_empty()).then_some(tip);
        self
    }
}

/// A row of a [`ResultTable`].
#[derive(Debug, Clone)]
pub struct Row {
    /// Its cells, one per column.
    pub cells: Vec<Cell>,
    /// A violation (kept by *Only violations*).
    pub violation: bool,
    /// Its texts written only to *Export CSV…*, one per export-only
    /// column of the table ([`ResultTable::export_cols`]), in their
    /// order; missing ones written empty.
    pub export: Vec<String>,
}

impl Row {
    /// A row of `cells`.
    pub fn new(cells: Vec<Cell>, violation: bool) -> Self {
        Self {
            cells,
            violation,
            export: Vec::new(),
        }
    }

    /// With `texts` written only to *Export CSV…*, after those given
    /// before (e.g. a span's structures,
    /// [`ohl_line::Line::span_structures`]).
    pub fn export(mut self, texts: impl IntoIterator<Item = String>) -> Self {
        self.export.extend(texts);
        self
    }
}

/// The headers of a span's structures in *Export CSV…*
/// ([`ResultTable::span_structures`]; decided 2026-12-02): its first and
/// last structure, in the line's direction.
pub const SPAN_STRUCTURES: [&str; 2] = ["From structure", "To structure"];

/// The same of the row's other span (a pair of wires, a crossing of
/// two spans).
pub const OTHER_SPAN_STRUCTURES: [&str; 2] = ["Other from structure", "Other to structure"];

/// The structures of what a row is about, for [`Row::export`]: a span's
/// first and last ([`ohl_line::Line::span_structures`]); empty for
/// anything else (a structure, a jumper, nothing).
pub fn structures_of(line: &ohl_line::Line, what: &crate::selection::Selection) -> [String; 2] {
    match what {
        crate::selection::Selection::Span { section, span } => line.span_structures(section, *span),
        _ => Default::default(),
    }
}

/// How the user views a table: kept for the session per table.
#[derive(Debug, Clone, PartialEq)]
struct View {
    /// The column sorted by, ascending.
    sort: Option<(usize, bool)>,
    /// Only the violations.
    only: bool,
    search: String,
    /// The column grouped by.
    group: Option<usize>,
    /// The row selected (its index in the rows given).
    selected: Option<usize>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            sort: None,
            // Decided 2026-10-27 (recommended, applied): on by default.
            only: true,
            search: String::new(),
            group: None,
            selected: None,
        }
    }
}

/// A line of the table drawn: a group's heading or a row.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Group(String, usize),
    Row(usize),
}

/// The next stamp of rows built ([`CachedRows`]): never one given before,
/// whichever window builds them.
fn next_stamp() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A check window's result rows kept from frame to frame (2026-11-10:
/// every window made every row, each cell a text, again every frame).
/// Built when what they are made from changes, said by the window as a
/// key: the answer's count ([`crate::job::Job::generation`]) and what
/// else the cells are written from (the page shown, a comparison…).
/// What only chooses among the rows (*Only violations*, the search, the
/// sort, the groups) is not in the key: the table does that itself.
#[derive(Debug, Clone)]
pub struct CachedRows<K> {
    /// The key they were built for, their stamp, the rows.
    kept: Option<(K, u64, Vec<Row>)>,
}

impl<K> Default for CachedRows<K> {
    fn default() -> Self {
        Self { kept: None }
    }
}

impl<K: PartialEq> CachedRows<K> {
    /// The rows of `key`: those kept when they were built for it, else
    /// built now by `build` (and kept, the older ones dropped).
    pub fn get_or_build(&mut self, key: K, build: impl FnOnce() -> Vec<Row>) -> KeptRows<'_> {
        if self.kept.as_ref().is_some_and(|(k, ..)| *k != key) {
            self.kept = None;
        }
        let (_, stamp, rows) = self
            .kept
            .get_or_insert_with(|| (key, next_stamp(), build()));
        KeptRows {
            rows,
            stamp: *stamp,
        }
    }

    /// Drops them: the next [`CachedRows::get_or_build`] builds (tests
    /// that change a result in place).
    #[cfg(test)]
    pub fn clear(&mut self) {
        self.kept = None;
    }

    /// The stamp of the rows kept, if any: another one after every build
    /// (tests).
    #[cfg(test)]
    pub fn stamp(&self) -> Option<u64> {
        self.kept.as_ref().map(|(_, stamp, _)| *stamp)
    }
}

/// The stamp of rows made when they are asked for
/// ([`ResultTable::rows_read`]): another one when what they are made from
/// changes, said by the window as a key.
#[derive(Debug)]
pub struct Stamp<K>(Option<(K, u64)>);

impl<K> Default for Stamp<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq> Stamp<K> {
    /// The stamp of `key`'s rows.
    pub fn of(&mut self, key: K) -> u64 {
        match &self.0 {
            Some((k, stamp)) if *k == key => *stamp,
            _ => self.0.insert((key, next_stamp())).1,
        }
    }
}

/// Rows of a [`CachedRows`] with their stamp: other rows, another stamp.
/// A [`ResultTable`] given them ([`ResultTable::rows_kept`]) filters,
/// sorts and groups once per stamp and view, not every frame.
#[derive(Debug, Clone, Copy)]
pub struct KeptRows<'a> {
    /// The rows.
    pub rows: &'a [Row],
    stamp: u64,
}

/// What a table shows of kept rows, kept in the memory per table: for
/// which rows and view ([`ShownFor`]), and the answer.
type ShownKept = std::sync::Arc<(ShownFor, Shown)>;

/// What [`ResultTable::shown`] reads: the rows (their stamp), the view's
/// choices and the table's own.
#[derive(Debug, Clone, PartialEq)]
struct ShownFor {
    stamp: u64,
    sort: Option<(usize, bool)>,
    only: bool,
    search: String,
    group: Option<usize>,
    filter: bool,
    groups: Vec<usize>,
}

/// The rows shown, in order (numbers in the rows given), the lines
/// drawn, and how many of all rows are violations.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    idx: Order,
    /// None: a line a row of `idx` (no groups).
    lines: Option<Vec<Line>>,
    violations: usize,
}

#[cfg(test)]
thread_local! {
    /// Counts the times a table filtered, sorted and grouped (tests).
    static SHOWN_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The results of a check as one table (decided 2026-10-27; built on the
/// ground windows' table, the best one): a toolbar (*Only violations*,
/// *Search*, *Group by*, *Export CSV…*), headers clicked to sort, rows
/// drawn only in view, a row clicked selected and returned.
pub struct ResultTable<'a> {
    id: &'a str,
    cols: Vec<Col>,
    rows: RowsOf<'a>,
    /// The stamp of rows kept ([`ResultTable::rows_kept`]).
    stamp: Option<u64>,
    filter: bool,
    groups: Vec<usize>,
    csv: Option<&'a str>,
    /// Columns written only to *Export CSV…*: each one's header and the
    /// column it follows (on screen the row is clicked to show it).
    export: Vec<(usize, String)>,
    /// *Full report (CSV)…*: the file's name, what it holds (on hover)
    /// and what writes it (when clicked).
    full_csv: Option<FullCsv<'a>>,
    /// Kept free under the table, px (the folds under it).
    below: f32,
}

/// A window's full report as CSV beside the table's *Export CSV…*: the
/// file's name, what it holds, what writes it when clicked.
type FullCsv<'a> = (&'a str, &'a str, Box<WriteCsv<'a>>);
type WriteCsv<'a> = dyn Fn(&mut dyn std::io::Write) -> std::io::Result<()> + 'a;

/// The memory key of a table's view.
fn view_key(id: &str) -> egui::Id {
    egui::Id::new(("result-table-view", id))
}

/// Sets *Only violations* of table `id` (tests).
#[cfg(test)]
pub fn set_only_violations(ctx: &egui::Context, id: &str, only: bool) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<View>(view_key(id)).only = only);
}

impl<'a> ResultTable<'a> {
    /// The table `id` of `cols`.
    pub fn new(id: &'a str, cols: Vec<Col>) -> Self {
        Self {
            id,
            cols,
            rows: RowsOf::Held(std::borrow::Cow::Borrowed(&[])),
            stamp: None,
            filter: true,
            groups: Vec::new(),
            csv: None,
            export: Vec::new(),
            full_csv: None,
            below: 0.0,
        }
    }

    /// Its rows, made for this frame (a few rows, or rows of what is
    /// edited: filtered and sorted again every frame).
    pub fn rows(mut self, rows: Vec<Row>) -> Self {
        self.rows = RowsOf::Held(std::borrow::Cow::Owned(rows));
        self.stamp = None;
        self
    }

    /// Its rows, kept by the window from frame to frame ([`CachedRows`]:
    /// built once per run, thousands of rows are not made again every
    /// frame; filtered, sorted and grouped once per view of them).
    pub fn rows_kept(mut self, kept: KeptRows<'a>) -> Self {
        self.rows = RowsOf::Held(std::borrow::Cow::Borrowed(kept.rows));
        self.stamp = Some(kept.stamp);
        self
    }

    /// Its rows, each made when it is drawn, searched, sorted by or
    /// written (2026-12-28: a report's table can have millions);
    /// `stamp` as [`Stamp::of`] gives it: filtered, sorted and grouped
    /// once per view of them.
    pub fn rows_read(mut self, rows: &'a dyn ReadRows, stamp: u64) -> Self {
        self.rows = RowsOf::Read(rows);
        self.stamp = Some(stamp);
        self
    }

    /// Without *Only violations* (a table of values, not findings).
    pub fn no_filter(mut self) -> Self {
        self.filter = false;
        self
    }

    /// *Group by* these columns.
    pub fn group_by(mut self, cols: &[usize]) -> Self {
        self.groups = cols.to_vec();
        self
    }

    /// *Export CSV…*, the file named `name`.
    pub fn csv(mut self, name: &'a str) -> Self {
        self.csv = Some(name);
        self
    }

    /// Columns written only to *Export CSV…*, not shown (decided
    /// 2026-12-02: on screen the row is clicked to show what they say):
    /// `heads` after column `after`, filled from each row's
    /// [`Row::export`] texts in the order given over every call.
    pub fn export_cols(mut self, after: usize, heads: &[&str]) -> Self {
        self.export
            .extend(heads.iter().map(|h| (after, (*h).to_owned())));
        self
    }

    /// A span's structures ([`SPAN_STRUCTURES`]) after column `after`,
    /// written only to *Export CSV…*; each row gives them with
    /// [`Row::export`] (empty: a row at a structure, a jumper).
    pub fn span_structures(self, after: usize) -> Self {
        self.export_cols(after, &SPAN_STRUCTURES)
    }

    /// The other span's structures ([`OTHER_SPAN_STRUCTURES`]) after
    /// column `after`, the same way.
    pub fn other_span_structures(self, after: usize) -> Self {
        self.export_cols(after, &OTHER_SPAN_STRUCTURES)
    }

    /// *Full report (CSV)…* beside *Export CSV…* (one place to export,
    /// check pages' guidelines §4): every row with every field, as the
    /// command line writes it — file `name`, `what` on hover, `text`
    /// made when clicked.
    pub fn full_csv(self, name: &'a str, what: &'a str, text: impl Fn() -> String + 'a) -> Self {
        self.full_csv_with(name, what, move |out| out.write_all(text().as_bytes()))
    }

    /// [`ResultTable::full_csv`] of a file that `write` writes a piece at a
    /// time (millions of rows).
    pub fn full_csv_with(
        mut self,
        name: &'a str,
        what: &'a str,
        write: impl Fn(&mut dyn std::io::Write) -> std::io::Result<()> + 'a,
    ) -> Self {
        self.full_csv = Some((name, what, Box::new(write)));
        self
    }

    /// `px` kept free under the table (for what the window shows below).
    pub fn below(mut self, px: f32) -> Self {
        self.below = px;
        self
    }

    /// The rows shown, in order (numbers in the rows given), and the
    /// lines drawn where they are grouped.
    fn shown(&self, view: &View) -> (Order, Option<Vec<Line>>) {
        #[cfg(test)]
        SHOWN_RUNS.with(|n| n.set(n.get() + 1));
        let q = view.search.trim().to_lowercase();
        let mut idx = self.rows.kept(self.filter && view.only, &q);
        if let Some((c, asc)) = view.sort {
            idx = self.rows.sorted(idx, c, asc);
        }
        let Some(g) = view.group.filter(|g| self.groups.contains(g)) else {
            return (idx, None);
        };
        // Each group's place in the order of the column, its rows as they
        // are sorted (stable).
        let mut firsts = Vec::new();
        let mut groups: Vec<(String, Vec<u32>)> = Vec::new();
        // Each group found by its name in a map (a search through the
        // groups made thousands of rows slow).
        let mut at: std::collections::HashMap<String, usize> = Default::default();
        for k in idx.iter() {
            let t = (self.rows.cell(k, g)).map_or(String::new(), |c| c.text.clone());
            match at.get(&t) {
                Some(&j) => groups[j].1.push(k as u32),
                None => {
                    at.insert(t.clone(), groups.len());
                    firsts.push(k as u32);
                    groups.push((t, vec![k as u32]));
                }
            }
        }
        let mut groups: std::collections::HashMap<u32, _> =
            firsts.iter().copied().zip(groups).collect();
        let (mut rows, mut lines) = (Vec::new(), Vec::new());
        for first in self.rows.sorted(Order::Some(firsts), g, true).iter() {
            let Some((name, of)) = groups.remove(&(first as u32)) else {
                continue;
            };
            lines.push(Line::Group(name, of.len()));
            lines.extend(of.iter().map(|&k| Line::Row(k as usize)));
            rows.extend(of);
        }
        (Order::Some(rows), Some(lines))
    }

    /// The memory key of what the table showed last.
    fn shown_key(&self) -> egui::Id {
        egui::Id::new(("result-table-shown", self.id))
    }

    /// What the table showed last of these very rows (kept rows, the
    /// same stamp), in whatever view.
    fn shown_before(&self, ui: &egui::Ui) -> Option<ShownKept> {
        let stamp = self.stamp?;
        ui.data(|d| d.get_temp::<ShownKept>(self.shown_key()))
            .filter(|kept| kept.0.stamp == stamp)
    }

    /// How many of all rows are violations (counted once for kept rows).
    fn violations(&self, ui: &egui::Ui) -> usize {
        match self.shown_before(ui) {
            Some(kept) => kept.1.violations,
            None => self.rows.violations(),
        }
    }

    /// [`ResultTable::shown`] and the count of violations: of kept rows
    /// ([`ResultTable::rows_kept`]) the answer of the last frame while
    /// the rows (their stamp), the view's choices and the table's are
    /// the same (kept in the memory per table); else made now.
    fn shown_kept(&self, ui: &egui::Ui, view: &View) -> ShownKept {
        let key = self.shown_key();
        if let Some(kept) = self.shown_before(ui)
            && let f = &kept.0
            && f.sort == view.sort
            && f.only == view.only
            && f.search == view.search
            && f.group == view.group
            && f.filter == self.filter
            && f.groups == self.groups
        {
            return kept;
        }
        let (idx, lines) = self.shown(view);
        let shown = Shown {
            idx,
            lines,
            violations: self.rows.violations(),
        };
        let made_for = ShownFor {
            stamp: self.stamp.unwrap_or(0),
            sort: view.sort,
            only: view.only,
            search: view.search.clone(),
            group: view.group,
            filter: self.filter,
            groups: self.groups.clone(),
        };
        let kept: ShownKept = std::sync::Arc::new((made_for, shown));
        if self.stamp.is_some() {
            ui.data_mut(|d| d.insert_temp(key, kept.clone()));
        }
        kept
    }

    /// Writes the rows shown as CSV (the headers first), with the
    /// export-only columns ([`ResultTable::export_cols`]) after the columns
    /// they follow.
    fn csv_to(&self, idx: &Order, out: &mut dyn std::io::Write) -> std::io::Result<()> {
        let heads: Vec<&str> = self.cols.iter().map(|c| c.head.as_str()).collect();
        crate::result_rows::csv_to(&self.rows, idx, &heads, &self.export, out)
    }

    #[cfg(test)]
    fn csv_text(&self, idx: &[u32]) -> String {
        let mut out = Vec::new();
        self.csv_to(&Order::Some(idx.to_vec()), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    /// The toolbar and the table, filling the room left (less
    /// [`ResultTable::below`]). The row clicked (its index in the rows
    /// given), if one was.
    pub fn ui(self, ui: &mut egui::Ui) -> Option<usize> {
        let key = view_key(self.id);
        let mut view: View = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let violations = self.violations(ui);
        ui.horizontal_wrapped(|ui| {
            if self.filter {
                ui.checkbox(&mut view.only, "Only violations")
                    .on_hover_text(format!(
                        "Only the rows below a requirement ({violations} of {})",
                        self.rows.len()
                    ));
            }
            let label = ui.label("Search");
            ui.add(
                egui::TextEdit::singleline(&mut view.search)
                    .hint_text("any cell")
                    .desired_width(140.0),
            )
            .labelled_by(label.id)
            .on_hover_text(
                "Shows the rows with a cell containing this (upper and lower case alike)",
            );
            if !self.groups.is_empty() {
                ui.label("Group by");
                let name = |g: Option<usize>| match g {
                    None => "none".to_owned(),
                    Some(c) => self.cols.get(c).map_or(String::new(), |c| c.head.clone()),
                };
                egui::ComboBox::from_id_salt((self.id, "group"))
                    .selected_text(name(view.group))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut view.group, None, name(None));
                        for &g in &self.groups {
                            ui.selectable_value(&mut view.group, Some(g), name(Some(g)));
                        }
                    });
            }
        });
        let shown = self.shown_kept(ui, &view);
        let (idx, lines) = (&shown.1.idx, &shown.1.lines);
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} of {} rows shown", idx.len(), self.rows.len()))
                    .small()
                    .weak(),
            );
            if let Some(name) = self.csv
                && ui
                    .add_enabled(!idx.is_empty(), egui::Button::new("Export CSV…"))
                    .on_hover_text("The rows shown, as a CSV file (the headers first)")
                    .clicked()
            {
                crate::job::save_csv_with(name, |out| self.csv_to(idx, out));
            }
            if let Some((name, what, write)) = &self.full_csv
                && ui
                    .button("Full report (CSV)…")
                    .on_hover_text(*what)
                    .clicked()
            {
                crate::job::save_csv_with(name, write);
            }
        });
        if self.rows.is_empty() {
            ui.label(egui::RichText::new("Nothing to list.").weak());
        } else if idx.is_empty() {
            ui.label(
                egui::RichText::new(if view.only && self.filter {
                    "No violation: untick Only violations to see every row."
                } else {
                    "No row matches the search."
                })
                .weak(),
            );
        }
        // The room left (in a scrolled body, which has no end: a list's).
        let room = ui.available_height();
        let height = if room.is_finite() {
            (room - self.below).max(80.0)
        } else {
            help::LIST_HEIGHT
        };
        egui::ScrollArea::both()
            .id_salt((self.id, "table"))
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                let mut table = crate::rows_in_view::Table::new(ui, self.id, self.cols.len())
                    .spacing(help::GRID_SPACING[0], help::GRID_SPACING[1])
                    .resizable(ui, self.id);
                table.header_cells(ui, |c| {
                    for (k, col) in self.cols.iter().enumerate() {
                        c.cell(|ui| {
                            let arrow = match view.sort {
                                Some((s, true)) if s == k => " ⏶",
                                Some((s, false)) if s == k => " ⏷",
                                _ => "",
                            };
                            let add = |ui: &mut egui::Ui| {
                                let r = ui
                                    .add(
                                        egui::Label::new(egui::RichText::new(&col.head).strong())
                                            .sense(egui::Sense::click()),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                if !arrow.is_empty() {
                                    ui.label(egui::RichText::new(arrow).small());
                                }
                                let tip = if col.tip.is_empty() {
                                    format!(
                                        "Click to sort by this column (again: the other way){WIDEN}"
                                    )
                                } else {
                                    format!(
                                        "{} — click to sort (again: the other way){WIDEN}",
                                        col.tip
                                    )
                                };
                                r.on_hover_text(tip)
                            };
                            let r = if col.num { num(ui, add) } else { add(ui) };
                            if r.clicked() {
                                view.sort = match view.sort {
                                    Some((s, true)) if s == k => Some((k, false)),
                                    Some((s, false)) if s == k => None,
                                    _ => Some((k, true)),
                                };
                            }
                        });
                    }
                });
                let many = lines.as_ref().map_or(idx.len(), Vec::len);
                let line = |i: usize| match lines {
                    Some(l) => l[i].clone(),
                    None => Line::Row(idx.get(i)),
                };
                table.rows(ui, many, None, |c, i| match line(i) {
                    Line::Group(name, n) => {
                        c.cell(|ui| ui.strong(format!("{name} ({n})")));
                    }
                    Line::Row(k) => {
                        let row = self.rows.row(k);
                        if view.selected == Some(k) {
                            let rect = c.ui.max_rect();
                            c.ui.painter().rect_filled(
                                rect,
                                2.0,
                                c.ui.visuals().selection.bg_fill.gamma_multiply(0.5),
                            );
                        }
                        let tip = "Select it and bring the views to it";
                        let mut hit = false;
                        for (j, cell) in row.cells.iter().enumerate() {
                            let numeric = self.cols.get(j).is_some_and(|c| c.num);
                            hit |= c.cell(|ui| {
                                let mut t = egui::RichText::new(&cell.text);
                                // (Red also where the cell says so itself.)
                                if cell.bad || ohl_document::is_warning(&cell.text) {
                                    t = t.color(ui.visuals().error_fg_color);
                                } else if cell.open {
                                    t = t.color(ui.visuals().warn_fg_color);
                                }
                                let hover = match &cell.tip {
                                    Some(more) => format!("{more}\n\n{tip}"),
                                    None => tip.to_owned(),
                                };
                                let add = |ui: &mut egui::Ui| {
                                    ui.add(egui::Label::new(t).sense(egui::Sense::click()))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(hover)
                                        .clicked()
                                };
                                if numeric { num(ui, add) } else { add(ui) }
                            });
                        }
                        if hit {
                            clicked = Some(k);
                        }
                    }
                });
            });
        if clicked.is_some() {
            view.selected = clicked;
        }
        ui.data_mut(|d| d.insert_temp(key, view));
        clicked
    }
}

/// A result table's header tip, said last: its columns are widened by
/// hand (2026-12-12, as the tables' since 2026-12-11).
const WIDEN: &str = "; drag its right border to widen or narrow it (double-click: its own width)";

/// `add` right-aligned in its cell (a number column).
fn num<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add)
        .inner
}

/// Folds under a results table: *Notes (n)* (fixed-height box: the
/// standing rule for long reports) and *Where the time went*. The room
/// they need closed, px (for [`ResultTable::below`]).
pub const FOLDS_BELOW: f32 = 64.0;

/// The notes of a result above its table: what is never folded
/// ([`notes_in_sight`]), the rest under *Notes (n)* ([`rest_fold`]).
pub fn notes_fold(ui: &mut egui::Ui, id: &str, notes: &[String]) {
    notes_in_sight(ui, id, notes);
    rest_fold(ui, id, notes);
}

/// The height the red notes of a result take at most, until their box is
/// dragged: their headings, a few short lines and a long text, px.
const RED_NOTES: f32 = 200.0;

/// Opens every note in sight, for the tests that read their long texts.
#[cfg(test)]
pub fn open_notes<S>(h: &mut egui_kittest::Harness<'_, S>) {
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    for _ in 0..40 {
        // (A box of one note has no button: its line.)
        let next = (h.query_all_by_label(ohl_ui::notes::OPEN_ALL).next()).or_else(|| {
            h.query_all_by_label_contains("⏵ ").find(|n| {
                let n = n.accesskit_node();
                (n.label().or(n.value())).is_some_and(|l| l.starts_with('⏵'))
            })
        });
        let Some(n) = next else { return };
        n.click();
        h.run_steps(4);
    }
    panic!("notes left closed");
}

/// What of `notes` is never folded: what the run covers, and the red ones
/// (not on the safe side, not checked) in a box of their own (2026-12-26;
/// before, folded with the others): their headings with their numbers, which
/// open to a short line each and that to its long text (2026-12-29,
/// [`ohl_ui::notes::short_notes`]).
pub fn notes_in_sight(ui: &mut egui::Ui, id: &str, notes: &[String]) {
    not_checked_in_sight(ui, id, &[], notes);
}

/// [`notes_in_sight`], before them in the same box what the check says it
/// did not do, `not_checked`: red, whatever its words.
pub fn not_checked_in_sight(ui: &mut egui::Ui, id: &str, not_checked: &[String], notes: &[String]) {
    use crate::check_help::{Tone, tone};
    crate::run_on::line_over_results(ui, notes);
    let red: Vec<(Tone, String)> = (not_checked.iter())
        .chain(notes.iter().filter(|n| tone(n) == Tone::Red))
        .map(|n| (Tone::Red, n.clone()))
        .collect();
    if !red.is_empty() {
        crate::check_help::notes(ui, (id, "red-notes"), RED_NOTES, &red);
    }
}

/// Those of `warnings` that are only that, each on its line in the warning
/// colour: the red ones among them stand in [`notes_in_sight`].
pub fn warnings_in_sight(ui: &mut egui::Ui, warnings: &[String]) {
    use crate::check_help::{Tone, tone};
    for w in warnings.iter().filter(|w| tone(w) != Tone::Red) {
        ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(w).small());
    }
}

/// The others of `notes`, folded as *Notes (n)*: a short line each that opens
/// its long text, in a box of its own.
pub fn rest_fold(ui: &mut egui::Ui, id: &str, notes: &[String]) {
    use crate::check_help::{Tone, tone};
    let rest: Vec<(Tone, String)> = (notes.iter())
        .filter(|n| tone(n) != Tone::Red)
        .map(|n| (Tone::Plain, n.clone()))
        .collect();
    if rest.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!("Notes ({})", rest.len()))
        .id_salt((id, "notes"))
        .show(ui, |ui| {
            crate::check_help::notes(ui, (id, "other-notes"), 160.0, &rest);
        });
}

// ---------------------------------------------------------------- footer

/// A run under way, as the footer says it.
#[derive(Debug, Clone, Default)]
pub struct Progress {
    /// The share done (none: not known, a spinner).
    pub fraction: Option<f32>,
    /// What it does and the time left, in words.
    pub text: String,
}

/// A time left in words: seconds, then minutes.
pub(crate) fn left_text(l: f64) -> String {
    if l < 90.0 {
        format!("{l:.0} s")
    } else {
        format!("{:.0} min", l / 60.0)
    }
}

impl Progress {
    /// A run started `elapsed` ago, `done` of `total` done: the bar and
    /// the time left.
    pub fn of(elapsed: Duration, done: usize, total: usize) -> Self {
        let s = elapsed.as_secs_f64();
        let fraction = (total > 0).then(|| done as f32 / total as f32);
        let left = (done > 0 && total > done).then(|| s / done as f64 * (total - done) as f64);
        Self {
            fraction,
            text: match left {
                Some(l) => format!("{s:.0} s, about {l:.0} s left"),
                None => format!("{s:.1} s"),
            },
        }
    }

    /// A run started `elapsed` ago with about `left` s to go (none:
    /// not known yet): the bar the share of the time gone.
    pub fn with_left(elapsed: Duration, left: Option<f64>) -> Self {
        let s = elapsed.as_secs_f64();
        Self {
            fraction: left.map(|l| (s / (s + l).max(1e-9)) as f32),
            text: match left {
                Some(l) if l > 0.0 => format!("{s:.0} s, about {} left", left_text(l)),
                _ => format!("{s:.1} s"),
            },
        }
    }

    /// A run started `elapsed` ago, how far unknown.
    pub fn elapsed(elapsed: Duration) -> Self {
        Self {
            fraction: None,
            text: format!("{:.1} s", elapsed.as_secs_f64()),
        }
    }
}

/// What the Run footer was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Nothing.
    None,
    /// Run.
    Run,
    /// Stop the run.
    Stop,
}

/// The Run footer's content (decided 2026-10-27: one for every check).
#[derive(Debug, Default)]
pub struct RunFooter<'a> {
    /// The run under way (none: idle).
    pub running: Option<Progress>,
    /// Why Run is grey ("Before Run: …").
    pub why_not: Option<String>,
    /// Run's hover text.
    pub hover: &'a str,
    /// The scope in one line.
    pub scope: Option<String>,
    /// Said after the last run (how long it took, what it solved), or
    /// what a run will do.
    pub info: Option<String>,
    /// What Stop does, where the previous results do not simply stay.
    pub stop: Option<&'a str>,
}

/// Where why the checks wait for the ground is kept for a frame.
fn ground_key() -> egui::Id {
    egui::Id::new("checks-wait-for-the-ground")
}

/// Told every frame: why the checks wait for the ground
/// ([`Model::ground_waits`]), read by every Run button.
pub(crate) fn tell_ground_waits(ctx: &egui::Context, why: Option<String>) {
    ctx.data_mut(|d| match why {
        Some(w) => {
            d.insert_temp(ground_key(), w);
        }
        None => d.remove::<String>(ground_key()),
    });
}

/// Why no check runs now: its ground is not there yet (none: it is).
pub(crate) fn ground_waits(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp(ground_key()))
}

/// The Run footer: Run (grey with "Before Run: …"), or Stop and the
/// progress while a run is under way; the scope; then `extra` (the
/// overrides, *Save in Performed checks*). Draw it inside
/// [`help::footer`].
pub fn run_footer(
    ui: &mut egui::Ui,
    f: RunFooter<'_>,
    extra: impl FnOnce(&mut egui::Ui),
) -> Action {
    let mut action = Action::None;
    match &f.running {
        Some(p) => {
            match p.fraction {
                Some(x) => {
                    ui.add(
                        egui::ProgressBar::new(x)
                            .desired_width(140.0)
                            .show_percentage(),
                    );
                }
                None => {
                    ui.spinner();
                }
            }
            ui.label(&p.text);
            let hover = (f.stop).unwrap_or("Stop this check: the previous results stay");
            if help::stop_button(ui, hover) {
                action = Action::Stop;
            }
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        None => {
            let why_not = f.why_not.clone().or_else(|| ground_waits(ui.ctx()));
            if help::run_button(ui, true, f.hover, why_not.as_deref()) {
                action = Action::Run;
            }
            if let Some(w) = &why_not {
                ui.colored_label(
                    help::note_colour(ui, w),
                    egui::RichText::new(format!("Before Run: {w}")).small(),
                );
            } else if let Some(i) = &f.info {
                ui.label(egui::RichText::new(i).small().weak());
            }
        }
    }
    if let Some(s) = &f.scope {
        ui.label(egui::RichText::new(format!("· {s}")).small().weak());
    }
    extra(ui);
    action
}

/// What a run will compute, said before Run (decided 2026-10-31, the
/// check pages' guidelines: "4 spans · 3 cases — about 25 s"): the words,
/// and how much it computes (objects × cases, counted the same way from
/// run to run) for the time estimated from the last run.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub what: String,
    pub units: usize,
    /// How long it takes, known before any run (none: from the last run).
    pub time: Option<String>,
}

impl Plan {
    /// `what`, computing `units`.
    pub fn new(what: impl Into<String>, units: usize) -> Self {
        Self {
            what: what.into(),
            units,
            time: None,
        }
    }

    /// The footer's line: what, about how long (from the last run of
    /// `job`, else measured on the first), and the last run's time.
    pub fn words<T: Send + 'static>(&self, job: &crate::job::Job<T>) -> String {
        let time = match (&self.time, job.estimate(self.units)) {
            (Some(known), _) => format!(" — {known}"),
            (None, Some(s)) => format!(" — {} (from the last run)", plan_duration(s)),
            (None, None) if self.units > 0 => " — time measured on the first run".into(),
            (None, None) => String::new(),
        };
        let last = job
            .took
            .map(|t| format!(" · last run {:.1} s", t.as_secs_f64()))
            .unwrap_or_default();
        format!("{}{time}{last}", self.what)
    }
}

/// The plan of a check run on `scope` in `cases` weather cases: "3
/// sections (12 spans) in 2 cases". Every route worked on: the line is
/// solved whole in each case (a scope only narrows what is checked), so
/// the time goes with the line's spans × the cases. Only some routes
/// worked on: the sections checked are solved ([`crate::run_on`]), so it
/// goes with theirs.
pub fn scope_plan(model: &Model, scope: &Scope, cases: usize) -> Plan {
    let (sections, spans) = scope.counts_on(model);
    let all: usize = if model.working_on().is_some() {
        spans
    } else {
        let spans = |s: &ohl_line::Section| s.points.len().saturating_sub(1);
        model.line.sections.iter().map(spans).sum()
    };
    Plan::new(
        format!(
            "{} ({}) in {}",
            count(sections, "section"),
            count(spans, "span"),
            count(cases, "case")
        ),
        all.max(1) * cases,
    )
}

/// "about 12 s", "about 3.5 min".
pub fn plan_duration(s: f64) -> String {
    if s < 1.0 {
        "under a second".into()
    } else if s < 90.0 {
        format!("about {s:.0} s")
    } else if s < 5400.0 {
        format!("about {:.1} min", s / 60.0)
    } else {
        format!("about {:.1} h", s / 3600.0)
    }
}

/// `n` `one`s, the plural with an s ("1 span", "4 spans").
pub fn count(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else if let Some(stem) = one.strip_suffix('y') {
        format!("{n} {stem}ies")
    } else if one.ends_with('s') || one.ends_with("sh") || one.ends_with("ch") {
        format!("{n} {one}es")
    } else {
        format!("{n} {one}s")
    }
}

/// The footer of a window computed by a [`crate::job::Job`]: its
/// progress while it runs (Stop discards the run: the previous results
/// stay), else what a run will compute and about how long it takes
/// (`plan`), or how long the last run took.
pub fn job_footer<T: Send + 'static>(
    ui: &mut egui::Ui,
    job: &mut crate::job::Job<T>,
    why_not: Option<String>,
    hover: &str,
    scope: Option<String>,
    plan: Option<Plan>,
    extra: impl FnOnce(&mut egui::Ui),
) -> bool {
    let units = plan.as_ref().map_or(0, |p| p.units);
    let f = RunFooter {
        running: job.progress(),
        why_not,
        hover,
        scope,
        info: match &plan {
            Some(p) => Some(p.words(job)),
            None => job
                .took
                .map(|t| format!("computed in {:.1} s", t.as_secs_f64())),
        },
        stop: (job.gives_finished).then_some(
            "Stop this check: the sections finished are shown, the others are NOT CHECKED \
             (none finished: the previous results stay)",
        ),
    };
    match run_footer(ui, f, extra) {
        Action::Run => {
            job.run_units = units;
            true
        }
        Action::Stop => {
            if job.gives_finished {
                job.end_early();
            } else {
                job.stop();
            }
            false
        }
        Action::None => false,
    }
}

// ------------------------------------------------------------ kept

/// A window's setup kept in the project (decided 2026-10-27: Vegetation,
/// Safety volumes and Distance between conductors keep it, as the
/// magnetic field's): a project setting per project line,
/// `<setting>.<line>`, JSON; read when the project opens or the line
/// worked on changes, written when it changed (not while dragging or
/// typing). A project this user cannot change keeps it for the session.
#[derive(Debug, Default)]
pub struct Kept {
    /// The key and the JSON as last read or written (none: not read).
    saved: Option<(String, String)>,
}

/// What [`Kept::step`] asks of the window.
pub enum Step {
    /// Nothing.
    Kept,
    /// Take this setup (none kept yet: the defaults), then
    /// [`Kept::loaded`] with what it is now.
    Load(Option<String>),
}

impl Kept {
    /// The key of `setting` for the line worked on (none without a
    /// project).
    fn key(model: &crate::model::Model, setting: &str) -> Option<String> {
        model
            .session()
            .map(|s| format!("{setting}.{}", s.current_line()))
    }

    /// Each frame: [`Step::Load`] when the line's setup is not read yet,
    /// else `json` (the setup now) written when it changed.
    pub fn step(
        &mut self,
        model: &mut crate::model::Model,
        ctx: &egui::Context,
        setting: &str,
        what: &str,
        json: &str,
    ) -> Step {
        let Some(key) = Self::key(model, setting) else {
            return Step::Kept;
        };
        if self.saved.as_ref().is_none_or(|(k, _)| *k != key) {
            let text = model.session().and_then(|s| s.setting(&key).ok().flatten());
            self.saved = Some((key, String::new()));
            return Step::Load(text);
        }
        if self.saved.as_ref().is_some_and(|(_, j)| j == json)
            || ctx.input(|i| i.pointer.any_down())
            || ctx.memory(|m| m.focused().is_some())
        {
            return Step::Kept;
        }
        let op = ohl_server::Op::SetSetting {
            key: key.clone(),
            value: Some(json.to_owned()),
        };
        // (Read-only for this user: kept for the session.)
        let _ = model.project_op(what, op);
        self.saved = Some((key, json.to_owned()));
        Step::Kept
    }

    /// The setup taken after [`Step::Load`]: `json` is what is kept.
    pub fn loaded(&mut self, json: String) {
        if let Some((_, j)) = &mut self.saved {
            *j = json;
        }
    }
}

/// What a run found, for its results tab; that there is none yet, or why it
/// failed, said there instead (`None`).
pub fn found<'a, T>(ui: &mut egui::Ui, result: &'a Option<Result<T, String>>) -> Option<&'a T> {
    match result {
        None => {
            ui.label(egui::RichText::new("No run yet: Run at the bottom.").weak());
            None
        }
        Some(Err(e)) => {
            crate::menu::error_label(ui, e);
            None
        }
        Some(Ok(r)) => Some(r),
    }
}

/// A window's setup read from the project when not read yet for the line
/// worked on, and written into it when it changed, each frame: `kept` is
/// where the window remembers it, `setting` the project setting and what an
/// edit of it is called, `stored` the setup as kept (JSON), `take` takes
/// what the project holds (none kept yet: no text).
pub fn keep<W>(
    window: &mut W,
    kept: fn(&mut W) -> &mut Kept,
    (setting, what): (&str, &str),
    model: &mut Model,
    ctx: &egui::Context,
    stored: impl Fn(&W, &Model) -> String,
    take: impl FnOnce(&mut W, &Model, Option<&str>),
) {
    let json = stored(window, model);
    let mut own = std::mem::take(kept(window));
    if let Step::Load(text) = own.step(model, ctx, setting, what, &json) {
        take(window, model, text.as_deref());
        own.loaded(stored(window, model));
    }
    *kept(window) = own;
}

/// A setup kept as JSON, read back (none, or not readable: the default).
pub fn from_kept<T: serde::de::DeserializeOwned + Default>(text: Option<&str>) -> T {
    text.and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default()
}

/// The names of the weather cases ticked (places in the model's list), as a
/// setup keeps them.
pub fn names_of_cases<'a>(
    model: &Model,
    cases: impl IntoIterator<Item = &'a usize>,
) -> Vec<String> {
    cases
        .into_iter()
        .filter_map(|&k| model.cases.get(k).map(|c| c.case.name.clone()))
        .collect()
}

/// The weather cases ticked (places in the model's list).
pub fn ticked_cases(model: &Model, cases: &[usize]) -> Vec<ohl_weather::WeatherCase> {
    cases
        .iter()
        .filter_map(|&k| model.cases.get(k).map(|c| c.case.clone()))
        .collect()
}

/// The largest wind pressure of the weather cases ticked, Pa (0: no wind).
pub fn largest_wind(model: &Model, cases: &[usize]) -> f64 {
    cases
        .iter()
        .filter_map(|&k| model.cases.get(k))
        .map(|c| c.case.wind_pressure.si())
        .fold(0.0, f64::max)
}

/// The places in the model's list of the weather cases a setup kept by name
/// (those it no longer has left out).
pub fn cases_by_name<C: FromIterator<usize>>(model: &Model, names: &[String]) -> C {
    names
        .iter()
        .filter_map(|n| model.cases.iter().position(|c| &c.case.name == n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// A red note is never folded away with the others: it stands above
    /// the fold, which counts and holds the rest only, under headings that count
    /// them; opened, those that do not fit are counted above their box.
    #[test]
    fn the_red_notes_stand_above_the_folded_ones() {
        let shown = |reds: usize| {
            let mut notes = vec!["the ground: a surface".to_owned()];
            for k in 0..reds {
                notes.push(match k % 2 {
                    0 => format!("NOT ON THE SAFE SIDE: reason {k}"),
                    _ => format!("NOT CHECKED: span {k}"),
                });
            }
            notes.push("the wires: as solved".into());
            let mut h = Harness::new_ui(move |ui| notes_fold(ui, "test", &notes));
            h.run();
            h
        };
        let mut h = shown(2);
        assert!(h.query_by_label("⏵ Not checked (1)").is_some());
        let red = h.get_by_label("⏵ Not on the safe side (1)").rect();
        let red = red.bottom();
        assert!(h.query_by_label_contains("in red, scroll").is_none());
        assert!(h.query_by_label_contains("as solved").is_none());
        assert!(h.get_by_label("Notes (2)").rect().top() > red);
        h.get_by_label("Notes (2)").click();
        h.run();
        let folded = h.get_by_label_contains("as solved");
        assert!(!format!("{folded:?}").contains("NOT "));
        let mut h = shown(30);
        assert!(h.query_by_label("⏵ Not checked (15)").is_some());
        h.get_by_label(ohl_ui::notes::OPEN_ALL).click();
        h.run();
        assert!(h.query_by_label("30 notes in red, scroll").is_some());
        assert!(shown(0).query_by_label("Notes (2)").is_some());
    }

    fn rows() -> Vec<Row> {
        vec![
            Row::new(
                vec![Cell::span("S1", 0), Cell::num(Some(7.5), 2).bad(true)],
                true,
            ),
            Row::new(vec![Cell::span("S1", 1), Cell::num(Some(12.0), 2)], false),
            Row::new(
                vec![Cell::span("S2", 0), Cell::num(Some(3.25), 2).bad(true)],
                true,
            ),
        ]
    }

    fn table(ui: &mut egui::Ui, picked: &mut Option<usize>) {
        let t = ResultTable::new("test-table", vec![Col::text("Span"), Col::num("Found [m]")])
            .rows(rows())
            .csv("test.csv");
        if let Some(k) = t.ui(ui) {
            *picked = Some(k);
        }
    }

    /// Spans are said 1-based; *Only violations* is on by default and
    /// hides the row that is clear; a header clicked sorts by it, again
    /// the other way; a row clicked is returned.
    #[test]
    fn a_result_table_filters_sorts_and_picks() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 400.0))
            .build_ui_state(table, None);
        h.run();
        h.get_by_label("S1 span 1");
        h.get_by_label("S2 span 1");
        assert!(
            h.query_by_label("S1 span 2").is_none(),
            "the clear span hidden"
        );
        h.get_by_label("2 of 3 rows shown");
        h.get_by_label("Only violations").click();
        h.run();
        h.get_by_label("S1 span 2");
        h.get_by_label("3 of 3 rows shown");
        // Sorted by Found: 3.25, 7.50, 12.00 top down.
        h.get_by_label("Found [m]").click();
        h.run();
        let y = |h: &Harness<'_, Option<usize>>, t: &str| h.get_by_label(t).rect().top();
        assert!(y(&h, "3.25") < y(&h, "7.50") && y(&h, "7.50") < y(&h, "12.00"));
        h.get_by_label("Found [m]").click();
        h.run();
        assert!(y(&h, "12.00") < y(&h, "7.50") && y(&h, "7.50") < y(&h, "3.25"));
        // Searched: one row.
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search")
            .focus();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search")
            .type_text("s2");
        h.run();
        h.get_by_label("1 of 3 rows shown");
        h.get_by_label("S2 span 1").click();
        h.run();
        assert_eq!(*h.state(), Some(2));
    }

    /// Presses or releases the primary button at `at`.
    fn button(h: &mut Harness<'_, Option<usize>>, at: egui::Pos2, pressed: bool) {
        h.input_mut().events.extend([
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        h.step();
    }

    /// A result list's column widened by hand, as the tables' (2026-12-12,
    /// completing the decision of 2026-12-11): its header's right border
    /// dragged moves the next column; narrowed below its text, the cells
    /// clipped at the least width; double-clicked, its own width again;
    /// the widths kept per list in the persisted memory.
    #[test]
    fn a_result_column_is_widened_by_dragging_its_border() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 400.0))
            .build_ui_state(table, None);
        h.run();
        let heads = |h: &Harness<'_, Option<usize>>| {
            (
                h.get_by_label("Span").rect(),
                h.get_by_label("Found [m]").rect(),
            )
        };
        let hand = |h: &Harness<'_, Option<usize>>| ohl_ui::rows::hand_widths(&h.ctx, "test-table");
        let (span, found) = heads(&h);
        assert!(hand(&h).is_empty());
        // The border: half a gap left of the next column (its header as
        // wide as it).
        let gap = help::GRID_SPACING[0];
        let own = found.left() - gap - span.left();
        let edge = |h: &Harness<'_, Option<usize>>| {
            let (span, found) = heads(h);
            egui::pos2(found.left() - gap / 2.0, span.center().y)
        };
        let at = edge(&h);
        button(&mut h, at, true);
        for k in 1..=3 {
            h.input_mut().events.push(egui::Event::PointerMoved(
                at + egui::vec2(20.0 * k as f32, 0.0),
            ));
            h.step();
        }
        button(&mut h, at + egui::vec2(60.0, 0.0), false);
        h.run();
        let w = hand(&h)[&0];
        assert!((w - own - 60.0).abs() < 1.0, "{w} after {own}");
        let (_, found2) = heads(&h);
        assert!((found2.left() - found.left() - 60.0).abs() < 1.5);
        // Far to the left: the least width, the cells clipped.
        let at = edge(&h);
        button(&mut h, at, true);
        h.input_mut()
            .events
            .push(egui::Event::PointerMoved(at - egui::vec2(400.0, 0.0)));
        h.step();
        button(&mut h, at - egui::vec2(400.0, 0.0), false);
        h.run();
        assert_eq!(hand(&h)[&0], ohl_ui::rows::MIN_COLUMN_WIDTH);
        let (span3, found3) = heads(&h);
        assert!((found3.left() - span3.left() - ohl_ui::rows::MIN_COLUMN_WIDTH - gap).abs() < 1.5);
        // Double-clicked (both clicks in one frame: the harness's frames
        // are further apart than a double-click): its own width.
        let at = edge(&h);
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        for pressed in [true, false, true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        h.run();
        assert!(hand(&h).is_empty());
        let (_, found4) = heads(&h);
        assert!((found4.left() - found.left()).abs() < 1.5);
    }

    /// Rows of three rules, for the kept-rows tests: `shift` moves the
    /// values (other rows for another key).
    fn rule_rows(shift: f64) -> Vec<Row> {
        [
            ("ice", 0, 7.5),
            ("wind", 1, 12.0),
            ("ice", 2, 3.25),
            ("cold", 0, 9.0),
            ("wind", 3, 1.0),
        ]
        .into_iter()
        .map(|(rule, span, v)| {
            let v = v + shift;
            Row::new(
                vec![
                    Cell::text(rule),
                    Cell::span("S1", span),
                    Cell::num(Some(v), 2).bad(v < 8.0),
                ],
                v < 8.0,
            )
        })
        .collect()
    }

    fn rule_cols() -> Vec<Col> {
        vec![Col::text("Rule"), Col::text("Span"), Col::num("Found [m]")]
    }

    /// Kept rows are built when their key changes and not otherwise, and
    /// every build has a stamp of its own.
    #[test]
    fn kept_rows_are_built_once_per_key() {
        let mut kept: CachedRows<(u64, bool)> = CachedRows::default();
        let mut builds = 0;
        let mut get = |kept: &mut CachedRows<(u64, bool)>, key: (u64, bool), shift: f64| {
            let k = kept.get_or_build(key, || {
                builds += 1;
                rule_rows(shift)
            });
            (k.stamp, k.rows[0].cells[2].text.clone())
        };
        let first = get(&mut kept, (1, false), 0.0);
        assert_eq!(first.1, "7.50");
        // The same key: the rows kept, whatever would be built now.
        for _ in 0..5 {
            assert_eq!(get(&mut kept, (1, false), 100.0), first);
        }
        // Another key (either part): built again, another stamp.
        let second = get(&mut kept, (2, false), 1.0);
        assert_eq!(second.1, "8.50");
        assert_ne!(second.0, first.0);
        let third = get(&mut kept, (2, true), 2.0);
        assert_eq!(third.1, "9.50");
        // Back to a key of before: built again (one answer is kept).
        let back = get(&mut kept, (1, false), 0.0);
        assert_eq!(back.1, "7.50");
        assert!(back.0 != first.0 && back.0 != third.0);
        drop(get);
        assert_eq!(builds, 4);
        // Another cache never gives a stamp given before.
        let mut other: CachedRows<u8> = CachedRows::default();
        assert_ne!(other.get_or_build(0, || rule_rows(0.0)).stamp, back.0);
    }

    /// Kept rows filtered, sorted and grouped give what rows made for the
    /// frame give, in every view; made once per view and rows, then taken
    /// from the memory.
    #[test]
    fn kept_rows_are_shown_as_fresh_ones_once_per_view() {
        let view = |sort, only, search: &str, group| View {
            sort,
            only,
            search: search.to_owned(),
            group,
            selected: None,
        };
        let views = [
            View::default(),
            view(None, false, "", None),
            view(Some((2, true)), false, "", None),
            view(Some((2, false)), true, "", None),
            view(Some((1, true)), false, " ICE ", None),
            view(None, false, "", Some(0)),
            view(Some((2, false)), false, "", Some(0)),
            view(Some((0, true)), true, "span", Some(0)),
            // Not a column grouped by: no groups.
            view(None, false, "", Some(2)),
        ];
        let runs = || SHOWN_RUNS.with(std::cell::Cell::get);
        let mut cache: CachedRows<u32> = CachedRows::default();
        egui::__run_test_ui(|ui| {
            for key in [1, 2] {
                for v in &views {
                    let kept = cache.get_or_build(key, || rule_rows(f64::from(key)));
                    let t = ResultTable::new("kept", rule_cols())
                        .rows_kept(kept)
                        .group_by(&[0, 1]);
                    let fresh = ResultTable::new("fresh", rule_cols())
                        .rows(rule_rows(f64::from(key)))
                        .group_by(&[0, 1])
                        .shown(v);
                    let before = runs();
                    let first = t.shown_kept(ui, v);
                    assert_eq!(runs(), before + 1, "{v:?}");
                    assert_eq!(
                        (&first.1.idx, &first.1.lines),
                        (&fresh.0, &fresh.1),
                        "{v:?}"
                    );
                    assert_eq!(
                        first.1.violations,
                        rule_rows(f64::from(key))
                            .iter()
                            .filter(|r| r.violation)
                            .count()
                    );
                    // Again, and what is selected changed: not made again.
                    let mut same = v.clone();
                    same.selected = Some(1);
                    for _ in 0..3 {
                        let again = t.shown_kept(ui, &same);
                        assert!(std::sync::Arc::ptr_eq(&first, &again), "{v:?}");
                    }
                    assert_eq!(runs(), before + 1, "{v:?}");
                    assert_eq!(t.violations(ui), first.1.violations);
                }
            }
            // The table's own choices are part of it: without the filter,
            // or grouped by other columns, made again.
            let v = view(None, true, "", Some(1));
            let kept = cache.get_or_build(2, Vec::new);
            let a = ResultTable::new("kept", rule_cols())
                .rows_kept(kept)
                .group_by(&[0, 1]);
            let with = a.shown_kept(ui, &v);
            let b = ResultTable::new("kept", rule_cols())
                .rows_kept(kept)
                .group_by(&[0, 1])
                .no_filter();
            let without = b.shown_kept(ui, &v);
            assert!(without.1.idx.len() > with.1.idx.len());
            let c = ResultTable::new("kept", rule_cols())
                .rows_kept(kept)
                .group_by(&[0]);
            let ungrouped = c.shown_kept(ui, &v);
            assert_eq!(ungrouped.1.lines, None);
        });
    }

    /// A table of kept rows drawn frame after frame filters once; rows of
    /// another key are shown at once, in the view chosen before.
    #[test]
    fn a_table_of_kept_rows_follows_its_rows() {
        type State = (CachedRows<u32>, u32, usize);
        let runs = || SHOWN_RUNS.with(std::cell::Cell::get);
        let before = runs();
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 400.0))
            .build_ui_state(
                |ui, s: &mut State| {
                    let key = s.1;
                    let kept = s.0.get_or_build(key, || {
                        s.2 += 1;
                        rule_rows(f64::from(key))
                    });
                    ResultTable::new("follows", rule_cols())
                        .rows_kept(kept)
                        .ui(ui);
                },
                (CachedRows::default(), 0, 0),
            );
        h.run();
        h.run();
        h.run();
        assert_eq!(h.state().2, 1, "built once");
        assert_eq!(runs(), before + 1, "filtered once");
        h.get_by_label("3 of 5 rows shown");
        h.get_by_label("7.50");
        // Every row, sorted by the value: one more filtering each.
        h.get_by_label("Only violations").click();
        h.run();
        h.get_by_label("Found [m]").click();
        h.run();
        h.run();
        assert_eq!((h.state().2, runs()), (1, before + 3));
        h.get_by_label("5 of 5 rows shown");
        // Other rows (a new run): built and filtered once more, shown in
        // the same view, the rows of before gone.
        h.state_mut().1 = 1;
        h.run();
        h.run();
        assert_eq!((h.state().2, runs()), (2, before + 4));
        h.get_by_label("5 of 5 rows shown");
        h.get_by_label("8.50");
        assert!(h.query_by_label("7.50").is_none(), "the rows of before");
        let y = |h: &Harness<'_, State>, t: &str| h.get_by_label(t).rect().top();
        assert!(y(&h, "2.00") < y(&h, "4.25") && y(&h, "4.25") < y(&h, "13.00"));
        h.get_by_label("Only violations").click();
        h.run();
        // 2.00 and 4.25 are below 8.
        h.get_by_label("2 of 5 rows shown");
    }

    /// What a frame of a results table cost before the rows were kept,
    /// and costs now (docs/development/performance.md), for 5000 rows of
    /// seven cells as Wire tensions writes them:
    ///
    /// ```bash
    /// cargo test --release -p ohl-app rows_kept_timing -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "a timing, printed"]
    fn rows_kept_timing() {
        const ROWS: usize = 5000;
        let build = || -> Vec<Row> {
            (0..ROWS)
                .map(|k| {
                    let tension = 20_000.0 + 7.0 * k as f64;
                    let bad = k % 3 == 0;
                    Row::new(
                        vec![
                            Cell::span(&format!("S{}", k % 40), k % 125),
                            Cell::text(format!("rule {}", k % 4)),
                            Cell::text(format!("case {}", k % 10)),
                            Cell::num(Some(tension / 1000.0), 2).bad(bad),
                            Cell::num(Some(55.0), 2),
                            Cell::num(Some(tension / 550.0), 1).bad(bad),
                            Cell::text(if bad { "fail" } else { "pass" }).bad(bad),
                        ],
                        bad,
                    )
                })
                .collect()
        };
        let cols = || {
            [
                "Span", "Rule", "Case", "Tension", "Allowed", "Usage", "Verdict",
            ]
            .map(Col::text)
            .to_vec()
        };
        let median = |mut t: Vec<f64>| {
            t.sort_by(f64::total_cmp);
            t[t.len() / 2]
        };
        let views = [
            ("only violations", View::default()),
            (
                "every row, sorted by tension, grouped by rule",
                View {
                    sort: Some((3, false)),
                    only: false,
                    group: Some(1),
                    ..View::default()
                },
            ),
        ];
        egui::__run_test_ui(|ui| {
            for (name, view) in &views {
                // Before: the rows made, then filtered, sorted and
                // grouped, every frame.
                let before = median(
                    (0..40)
                        .map(|_| {
                            let t = std::time::Instant::now();
                            let table = ResultTable::new("timing", cols())
                                .rows(build())
                                .group_by(&[1, 2, 0]);
                            let n = table.rows.violations();
                            std::hint::black_box((table.shown(view), n));
                            t.elapsed().as_secs_f64() * 1e3
                        })
                        .collect(),
                );
                // Now: the rows kept, what is shown of them kept.
                let mut cache: CachedRows<u64> = CachedRows::default();
                let frame = |cache: &mut CachedRows<u64>| {
                    let t = std::time::Instant::now();
                    let table = ResultTable::new("timing", cols())
                        .rows_kept(cache.get_or_build(1, build))
                        .group_by(&[1, 2, 0]);
                    let n = table.violations(ui);
                    std::hint::black_box((table.shown_kept(ui, view), n));
                    t.elapsed().as_secs_f64() * 1e3
                };
                let first = frame(&mut cache);
                let now = median((0..40).map(|_| frame(&mut cache)).collect());
                println!(
                    "{ROWS} rows, {name}: {before:.3} ms a frame before; now {first:.3} ms the \
                     first frame, then {:.4} ms a frame",
                    now
                );
            }
        });
    }

    /// The lists the rule editors offer are made once per version of the
    /// line, route worked on and case names, and are those the windows
    /// made every frame before.
    #[test]
    fn line_choices_are_made_once_per_version() {
        let mut model = crate::tests::synthetic();
        let made = || CHOICES_MADE.with(std::cell::Cell::get);
        let before = made();
        let mut choices = LineChoices::default();
        for _ in 0..4 {
            choices.of(&model);
        }
        assert_eq!(made(), before + 1);
        let c = choices.of(&model).clone();
        let names: Vec<String> = model.cases.iter().map(|c| c.case.name.clone()).collect();
        assert_eq!(c.cases, names);
        assert_eq!(*c.groups, crate::case_groups::groups(&model));
        let mut types: Vec<String> = model
            .line
            .sections
            .iter()
            .map(|s| s.cable.clone())
            .collect();
        types.sort();
        types.dedup();
        assert!(!types.is_empty());
        assert_eq!(c.types, types);
        // No route worked on: the route's lists are the line's.
        assert_eq!(c.route_types, types);
        let mut systems: Vec<String> = model.line.systems.iter().map(|s| s.id.clone()).collect();
        systems.push("none".into());
        assert_eq!(c.systems, systems);
        let kv = |zero: bool| {
            let mut v: Vec<f64> = ohl_clearance::case::voltages_of(&model.line)
                .unwrap()
                .into_iter()
                .filter_map(|p| p.map(|p| p.nominal_kv).or(zero.then_some(0.0)))
                .collect();
            v.sort_by(f64::total_cmp);
            v.dedup();
            v
        };
        assert_eq!((c.voltages, c.voltages_or_zero), (kv(false), kv(true)));
        // The line changed: made again, with the change.
        model.line.sections[0].cable = "a wire type of the test".into();
        model.line_version += 1;
        assert!(
            choices
                .of(&model)
                .types
                .contains(&"a wire type of the test".to_owned())
        );
        assert_eq!(made(), before + 2);
        // A case renamed (the line's version as it was): made again.
        model.cases[0].case.name = "renamed".into();
        assert_eq!(choices.of(&model).cases[0], "renamed");
        assert_eq!(made(), before + 3);
        // A route worked on: made again; the same again: kept.
        model.work_routes = ["a route of the test".to_owned()].into();
        assert!(choices.of(&model).route_types.is_empty());
        assert!(!choices.of(&model).types.is_empty());
        assert_eq!(made(), before + 4);
    }

    /// The tabs: Setup first; a new result opens Results; Run greyed with
    /// a reason opens Setup again.
    #[test]
    fn tabs_follow_the_runs() {
        let mut h = Harness::new_ui_state(
            |ui, s: &mut (u64, bool, Tab)| {
                s.2 = tabs(ui, "t", Some(4), s.0, s.1);
            },
            (0, false, Tab::Setup),
        );
        h.run();
        assert_eq!(h.state().2, Tab::Setup);
        h.get_by_label("Results (4)");
        h.state_mut().0 = 1;
        h.run();
        assert_eq!(h.state().2, Tab::Results);
        h.get_by_label("Setup").click();
        h.run();
        assert_eq!(h.state().2, Tab::Setup);
        h.get_by_label("Results (4)").click();
        h.run();
        assert_eq!(h.state().2, Tab::Results);
        h.state_mut().1 = true;
        h.run();
        assert_eq!(h.state().2, Tab::Setup);
    }

    #[test]
    fn csv_quotes_and_heads() {
        let t = ResultTable::new("csv", vec![Col::text("Span"), Col::num("Found [m]")]).rows(vec![
            Row::new(vec![Cell::text("a, b"), Cell::num(Some(1.0), 1)], true),
        ]);
        assert_eq!(t.csv_text(&[0]), "Span,Found [m]\n\"a, b\",1.0\n");
    }

    /// Export-only columns (2026-12-02): written to the CSV after the
    /// column they follow, from each row's texts (missing: empty), and
    /// not shown in the table.
    #[test]
    fn export_only_columns_are_written_not_shown() {
        let rows = || {
            vec![
                Row::new(vec![Cell::span("S1", 0), Cell::num(Some(1.0), 1)], true)
                    .export(["1".to_owned(), "2".to_owned()])
                    .export(["7".to_owned(), "8, 9".to_owned()]),
                Row::new(vec![Cell::span("S1", 1), Cell::num(Some(2.0), 1)], true),
            ]
        };
        let t = ResultTable::new("export", vec![Col::text("Span"), Col::num("Found [m]")])
            .rows(rows())
            .span_structures(0)
            .other_span_structures(1);
        assert_eq!(
            t.csv_text(&[0, 1]),
            "Span,From structure,To structure,Found [m],Other from structure,\
             Other to structure\n\
             S1 span 1,1,2,1.0,7,\"8, 9\"\n\
             S1 span 2,,,2.0,,\n"
        );
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 300.0))
            .build_ui(|ui| {
                ResultTable::new("export", vec![Col::text("Span"), Col::num("Found [m]")])
                    .rows(rows())
                    .span_structures(0)
                    .csv("export.csv")
                    .ui(ui);
            });
        h.run();
        h.get_by_label("S1 span 1");
        assert!(h.query_by_label("From structure").is_none(), "not shown");
        assert!(h.query_by_label("8, 9").is_none(), "not shown");
    }

    /// A rule file's `[check]` naming a circuit the line does not have
    /// (2026-12-15): the windows reading it through their scope refuse
    /// Run with the names given and the line's circuits — before, its
    /// wires were left out unsaid; the line's names run.
    #[test]
    fn a_scope_naming_an_unknown_circuit_does_not_run() {
        let model = crate::tests::synthetic();
        let line = &model.line;
        let name = line.sections[0].circuit_name.clone();
        let check = |c: &[&str]| ohl_clearance::rules::CheckScope {
            circuits: c.iter().map(|x| (*x).to_owned()).collect(),
            ..Default::default()
        };
        assert_eq!(
            Scope::of_check(&check(&[name.as_str()])).why_not(line),
            None
        );
        let why = Scope::of_check(&check(&[name.as_str(), "110 kV invented"]))
            .why_not(line)
            .expect("refused");
        assert!(
            why.contains("no circuit named \"110 kV invented\" on the line")
                && why.contains(&format!("\"{name}\""))
                && why.ends_with("tick the circuits again (Scope)"),
            "{why}"
        );
    }

    /// A rule file's `[check]` naming a route, alignment or section the
    /// line does not have (2026-12-15): the windows reading it through
    /// their scope refuse Run with the ids given and the line's ids; the
    /// line's ids run; ticking the menu again drops the unknown id.
    #[test]
    fn a_scope_naming_an_unknown_route_or_section_does_not_run() {
        let model = crate::tests::synthetic();
        let line: &ohl_line::Line = &model.line;
        let v = |x: &[&str]| x.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
        let check = |r: &[&str], a: &[&str], s: &[&str]| ohl_clearance::rules::CheckScope {
            routes: v(r),
            alignments: v(a),
            sections: v(s),
            ..Default::default()
        };
        assert_eq!(
            Scope::of_check(&check(&["main"], &["branch"], &["S1"])).why_not(line),
            None
        );
        for (c, said, then) in [
            (
                check(&["main", "north"], &[], &[]),
                "no route with the id \"north\" on the line",
                "tick the routes again (Scope)",
            ),
            (
                check(&[], &["A 9"], &[]),
                "no alignment with the id \"A 9\" on the line",
                "tick the routes again (Scope)",
            ),
            (
                check(&[], &[], &["S1", "S7"]),
                "no section with the id \"S7\" on the line",
                "tick the sections again (Scope)",
            ),
        ] {
            let why = Scope::of_check(&c).why_not(line).expect("refused");
            assert!(why.contains(said) && why.ends_with(then), "{why}");
        }
        // The menus: a tick drops the unknown id (Run then goes).
        let mut h = Harness::new_ui_state(
            |ui, s: &mut (ohl_line::Line, Scope)| {
                let (line, scope) = s;
                ScopePicker::new("t", line).wires(scope, true).ui(ui);
            },
            (
                line.clone(),
                Scope::of_check(&check(&["north"], &[], &["S1", "S7"])),
            ),
        );
        h.run();
        h.get_by_label("Routes: route north").click();
        h.run_steps(2);
        h.get_by_label("route Main route (main)").click();
        h.run_steps(2);
        assert_eq!(h.state().1.routes, ["main"]);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        h.get_by_label("Sections: 1 of 3").click();
        h.run_steps(2);
        h.get_by_label("S2 (Example 1)").click();
        h.run_steps(2);
        let (line, scope) = h.state();
        assert_eq!(scope.sections, Some(v(&["S1", "S2"])));
        assert_eq!(scope.why_not(line), None);
    }
}
