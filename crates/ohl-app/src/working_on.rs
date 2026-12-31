// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Versions › Working on…** (roadmap O51, step 2; decided 2026-12-16:
//! one place for what is worked on): left the branches of the project —
//! the one to work on, those shown beside it —, right the routes of the
//! branch chosen, a tick each: calculated and edited ([`crate::branch_ticks`]).
//!
//! - **A draft** ([`WorkingOn`]): the window changes nothing of the
//!   project, the views or what is solved before **Apply** ([`apply`]);
//!   Cancel, Escape and the window's cross leave everything as it was.
//!   (Rename, Delete, Description and Details of a branch's … menu are
//!   windows of their own, each with its own button.)
//! - **Its size**: about 70 % of the program's window, at least what it
//!   needs, at most all but a margin; the branches and the routes scroll on
//!   their own, the foot with Apply and Cancel is always in sight
//!   ([`size`]).
//! - **What it lists** is read when it opens and when the project changes
//!   ([`Listed`]), not every frame.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use ohl_session::lines::LineInfo;
use ohl_session::route_branches::{BranchState, RouteBranch};

use crate::app::Ready;
use crate::branch_ticks::{MayEdit, Ticks};
use crate::project_lines::{LinesWindow, Rights};
use crate::tool_ui::{Keys, Pressed};

/// The manual's section of the window.
pub const GUIDE: (&str, &str) = ("user-guide/working-on", "the-window");

/// The window's id.
pub const ID: &str = "working-on-window";

const INTRO: &str = "Choose a branch and tick its routes: the ticked routes are calculated, and you \
                     can edit them.";

const INTRO_MORE: &str = "Only the ticked routes are calculated for the views: opening, another \
     weather case and every edit stay quick on a large network. The others are drawn faded, \"not \
     calculated: not worked on\", and you cannot change what is theirs. With more than 2 000 \
     sections ticked, the views calculate those they show first, the others when you get there. A \
     check, table, sheet, report or export still calculates everything it covers, whatever is \
     ticked or in view.\n\nA tower shared with a \
     route you have not ticked can be changed as long as that route stays connected; its results \
     are then marked out of date.\n\nNothing happens before Apply: no calculation, no change of \
     branch, nothing written. Cancel or Escape leave everything as it was. Each branch remembers \
     its ticks on this computer; the routes you edit are kept in the project under your name.";

const BRANCHES_HELP: &str = "The branches of the project. The round mark: the branch you work on \
     after Apply; your edits go to it, the others are not changed. Changes not committed stay on \
     their branch when you leave it: nothing is lost, and nothing is committed by itself.\n\n\
     \"show too\" draws a branch beside the one you work on, in its colour, calculated for the same \
     routes.\n\n… : what is done with a branch (its description, details, name, deletion).";

const ROUTES_HELP: &str = "A tick: the route is calculated and you can edit it. A lock: you cannot \
     edit it here (the reason when you point at it), but you can tick it to have it calculated.\n\n\
     All, None and Invert act on the routes shown. Ticked only shows your choice; a route you \
     untick there stays in the list until you switch it off. Press on a row and drag across \
     others to give them the same tick; shift-click for a range.\n\nkV: the voltages of the \
     wires only this route carries; on a shared tower the other route's are left out. Pylons: those on the route, a shared one counted on each \
     of its routes.\n\nOut of date: somebody changed a tower this route \
     shares. Check the route again, then Mark up to date (done with Apply).";

/// A margin kept between the window and the program's edges.
const MARGIN: f32 = 12.0;

/// What the window needs to be used: below, its share of the program's
/// window is not enough (a small screen, a large UI scale).
const NEEDS: egui::Vec2 = egui::vec2(900.0, 600.0);

/// The share of the program's window it opens at.
const SHARE: f32 = 0.7;

/// How large the window opens in `screen`, and how large it may become.
pub fn size(screen: egui::Vec2) -> (egui::Vec2, egui::Vec2) {
    let most = (screen - egui::Vec2::splat(2.0 * MARGIN)).max(egui::vec2(200.0, 150.0));
    ((screen * SHARE).max(NEEDS).min(most), most)
}

/// The window: what is chosen in it, nothing of it done before Apply.
#[derive(Debug, Default)]
pub struct WorkingOn {
    /// The branch to work on.
    pub branch: String,
    /// The routes ticked on each branch looked at.
    pub ticks: BTreeMap<String, BTreeSet<String>>,
    /// The branches whose ticks the user changed.
    touched: BTreeSet<String>,
    /// The branches shown beside it.
    pub beside: BTreeSet<String>,
    /// The branches shown whole (else only what differs).
    pub whole: bool,
    /// The routes not ticked hidden (else faded).
    pub hide: bool,
    /// The routes to mark up to date, each as it was looked at.
    pub marks: BTreeMap<String, crate::edit::MarkSeen>,
    /// The branches the user cannot edit listed too.
    pub view_only: bool,
    /// What the routes are searched for.
    pub search: String,
    /// Ticked only: the branch, and its routes ticked when it was switched
    /// on (they stay in the list when unticked: the rows would move under
    /// a sweep, and a slip could not be taken back). Off at opening.
    only: Option<(String, BTreeSet<String>)>,
    /// Why Apply did not do all of it.
    pub error: Option<String>,
    /// What is listed, and the version of the project it was read at.
    listed: Option<((u64, u64), Listed)>,
    /// The part of the line the routes ticked need, being made off the
    /// window's thread on a large line after Apply (2026-12-20: 440 ms in
    /// Apply's frame for half a country's routes): Apply is done when it
    /// is there. For the line's version and the routes worked on then.
    preparing: Option<Preparing>,
}

/// [`WorkingOn::preparing`].
type Preparing = crate::off_thread::Piece<
    (u64, BTreeSet<String>),
    Option<std::sync::Arc<crate::worked_part::WorkedPart>>,
>;

/// What the window lists of the project.
#[derive(Debug, Default)]
struct Listed {
    /// The branches, main first.
    branches: Vec<BranchRow>,
    /// The routes of the branches looked at, by branch.
    routes: BTreeMap<String, RoutesOf>,
    /// The routes out of date.
    stale: BTreeMap<String, crate::edit::OutOfDate>,
    /// The routes edited now where they are not those calculated
    /// ([`crate::model::Model::edited_otherwise`]).
    edited: Option<Option<BTreeSet<String>>>,
}

/// A branch as listed.
#[derive(Debug)]
struct BranchRow {
    info: LineInfo,
    /// Its record, when it is over routes.
    record: Option<RouteBranch>,
    may: MayEdit,
    /// Its working state differs from its last commit (`None`: not
    /// looked at yet — one branch a frame, so that the window is there at
    /// once on a large project).
    uncommitted: Option<bool>,
}

/// The routes of a branch.
#[derive(Debug, Default)]
struct RoutesOf {
    rows: Vec<RouteRow>,
    /// Each pylon's routes, as rows.
    pylons: Vec<Vec<usize>>,
}

/// A route as listed.
#[derive(Debug)]
struct RouteRow {
    id: String,
    /// Its name (empty: none but its id).
    name: String,
    /// Both, "NAME (ID)".
    label: String,
    /// Its voltages, kV ("380/220"; empty: not given).
    kv: String,
    pylons: usize,
    /// Why it is not edited here.
    lock: Option<String>,
    /// The branch covers it (or every route).
    covered: bool,
}

impl RoutesOf {
    /// Those of `line`: one pass over its structures and sections, the
    /// routes of each (`of`, [`crate::model::RoutesOf::of`]) and each
    /// section's system (`phases`, [`ohl_line::Line::section_phases`])
    /// given: the model's kept for its own line (2026-12-20: 157 ms found
    /// again at the window's opening on a country network).
    fn of(
        line: &ohl_line::Line,
        of: &crate::model::RoutesOf,
        phases: &BTreeMap<String, Option<(usize, usize)>>,
        may: &MayEdit,
        record: Option<&RouteBranch>,
    ) -> Self {
        let at: BTreeMap<&str, usize> = line
            .routes
            .iter()
            .enumerate()
            .map(|(k, r)| (r.id.as_str(), k))
            .collect();
        let rows = |ids: &Vec<String>| -> Vec<usize> {
            ids.iter()
                .filter_map(|r| at.get(r.as_str()).copied())
                .collect()
        };
        let pylons: Vec<Vec<usize>> = of.structures.values().map(rows).collect();
        let mut counts = vec![0usize; line.routes.len()];
        for &k in pylons.iter().flatten() {
            counts[k] += 1;
        }
        // The voltages of the wires it carries alone (on towers shared the
        // other route's are no voltage of this one); of all where it has
        // none alone.
        let mut kv: Vec<Vec<f64>> = vec![Vec::new(); line.routes.len()];
        let mut shared: Vec<Vec<f64>> = kv.clone();
        // (The voltage of its system: [`ohl_line::Line::potentials`].)
        for (id, p) in phases {
            let (Some((system, _)), Some(routes)) = (p, of.sections.get(id)) else {
                continue;
            };
            let nominal_kv = line.systems[*system].voltage_kv;
            let on = rows(routes);
            let list = if on.len() == 1 { &mut kv } else { &mut shared };
            for k in on {
                if !list[k].contains(&nominal_kv) {
                    list[k].push(nominal_kv);
                }
            }
        }
        for (own, shared) in kv.iter_mut().zip(shared) {
            if own.is_empty() {
                *own = shared;
            }
        }
        let rows = line
            .routes
            .iter()
            .enumerate()
            .map(|(k, r)| {
                kv[k].sort_by(|a, b| b.total_cmp(a));
                RouteRow {
                    label: if r.name.is_empty() || r.name == r.id {
                        r.id.clone()
                    } else {
                        format!("{} ({})", r.name, r.id)
                    },
                    kv: kv[k]
                        .iter()
                        .map(|v| format!("{v}"))
                        .collect::<Vec<_>>()
                        .join("/"),
                    pylons: counts[k],
                    lock: may.lock(&r.id).map(str::to_owned),
                    covered: record.is_none_or(|b| b.covered.contains(&r.id)),
                    name: if r.name == r.id {
                        String::new()
                    } else {
                        r.name.clone()
                    },
                    id: r.id.clone(),
                }
            })
            .collect();
        Self { rows, pylons }
    }

    /// The ids.
    fn ids(&self) -> BTreeSet<String> {
        self.rows.iter().map(|r| r.id.clone()).collect()
    }

    /// How many pylons are on a ticked route.
    fn pylons_of(&self, ticked: &BTreeSet<String>) -> usize {
        let t: Vec<bool> = self.rows.iter().map(|r| ticked.contains(&r.id)).collect();
        // (What is on no route is worked on with every route only.)
        let all = t.iter().all(|x| *x);
        self.pylons
            .iter()
            .filter(|rs| all || rs.iter().any(|&k| t[k]))
            .count()
    }
}

/// A row of the list of routes: a route, or the title of those after it.
#[derive(Debug, Clone, PartialEq)]
enum Shown {
    Title(String),
    Route(usize),
}

/// The rows `q` finds, of `only` where given: on a branch over routes its
/// own first.
fn shown_rows(
    routes: &RoutesOf,
    branch: &str,
    q: &str,
    only: Option<&BTreeSet<String>>,
) -> Vec<Shown> {
    let q = q.trim().to_lowercase();
    let found = |r: &RouteRow| {
        only.is_none_or(|o| o.contains(&r.id))
            && (q.is_empty()
                || r.label.to_lowercase().contains(&q)
                || r.kv.split('/').any(|v| v == q))
    };
    let (mut own, mut others) = (Vec::new(), Vec::new());
    for (k, r) in routes.rows.iter().enumerate().filter(|(_, r)| found(r)) {
        if r.covered { &mut own } else { &mut others }.push(Shown::Route(k));
    }
    if others.is_empty() {
        return own;
    }
    let mut out = vec![Shown::Title(format!(
        "Covered by {branch}: calculated and edited"
    ))];
    if own.is_empty() {
        out.clear();
    }
    out.append(&mut own);
    out.push(Shown::Title("Other routes: calculated only".into()));
    out.append(&mut others);
    out
}

impl WorkingOn {
    /// As things are now.
    pub fn new(r: &Ready) -> Self {
        let m = &r.model;
        Self {
            branch: m.project_line(),
            beside: m.other_lines.iter().map(|o| o.name.clone()).collect(),
            whole: m.other_lines_whole,
            hide: m.hide_other_routes,
            ..Self::default()
        }
    }

    /// Branch `from` renamed `to`, the window staying open.
    pub fn renamed(&mut self, from: &str, to: &str) {
        let put = |s: &mut BTreeSet<String>| {
            if s.remove(from) {
                s.insert(to.to_owned());
            }
        };
        put(&mut self.beside);
        put(&mut self.touched);
        if let Some(t) = self.ticks.remove(from) {
            self.ticks.insert(to.to_owned(), t);
        }
        if self.branch == from {
            to.clone_into(&mut self.branch);
        }
    }

    /// Branch `name` deleted, `current` the one worked on.
    pub fn deleted(&mut self, name: &str, current: &str) {
        self.beside.remove(name);
        self.touched.remove(name);
        self.ticks.remove(name);
        if self.branch == name {
            current.clone_into(&mut self.branch);
        }
    }

    /// What is listed, read again when the project changed; the branch
    /// chosen's routes and ticks with it.
    fn read(&mut self, r: &Ready) {
        let key = (r.model.project_version, r.model.line_version);
        if self.listed.as_ref().is_none_or(|(k, _)| *k != key) {
            let _s = crate::perf::span("working on: the branches listed");
            let session = r.model.session();
            let records = session
                .and_then(|s| s.route_branches().ok())
                .unwrap_or_default();
            let branches = crate::project_lines::lines(r)
                .into_iter()
                .map(|info| BranchRow {
                    may: r.model.may_edit(&info),
                    uncommitted: None,
                    record: records.get(&info.name).cloned(),
                    info,
                })
                .collect();
            self.listed = Some((
                key,
                Listed {
                    branches,
                    routes: BTreeMap::new(),
                    stale: {
                        let _s = crate::perf::span("working on: stale routes");
                        r.model.out_of_date()
                    },
                    edited: {
                        let _s = crate::perf::span("working on: edited otherwise");
                        r.model.edited_otherwise()
                    },
                },
            ));
        }
        let (_, listed) = self.listed.as_mut().expect("just read");
        if let Some(b) = listed.branches.iter_mut().find(|b| b.uncommitted.is_none()) {
            let _s = crate::perf::span("working on: uncommitted");
            b.uncommitted = Some(if b.info.name == r.model.project_line() {
                r.line_status.uncommitted() > 0
            } else {
                r.model
                    .session()
                    .is_some_and(|s| s.has_uncommitted(&b.info.name).unwrap_or(false))
            });
        }
        if !listed.routes.contains_key(&self.branch) {
            let _s = crate::perf::span("working on: the routes listed");
            let row = listed.branches.iter().find(|b| b.info.name == self.branch);
            let read_only = MayEdit {
                nothing: Some(
                    r.model
                        .may_write()
                        .err()
                        .unwrap_or_else(|| "no project is open".into()),
                ),
                only: None,
            };
            let may = row.map_or(&read_only, |b| &b.may);
            let record = row.and_then(|b| b.record.as_ref());
            let line = r
                .model
                .session()
                .filter(|_| self.branch != r.model.project_line())
                .and_then(|s| s.line_named(&self.branch).ok());
            let routes = match line {
                // Another branch's line: found for it.
                Some(line) => RoutesOf::of(
                    line,
                    &crate::model::RoutesOf::of(line),
                    &line.section_phases().unwrap_or_default(),
                    may,
                    record,
                ),
                // The line worked on: what the model keeps of it.
                None => {
                    let m = &r.model;
                    let facts = m.panel_facts();
                    RoutesOf::of(&m.line, &m.routes_of(), facts.phases(&m.line), may, record)
                }
            };
            listed.routes.insert(self.branch.clone(), routes);
        }
        if !self.ticks.contains_key(&self.branch) {
            let _s = crate::perf::span("working on: the first ticks");
            let ids = listed.routes[&self.branch].ids();
            let ticks = r.model.first_ticks(&self.branch).among(&ids);
            self.ticks.insert(self.branch.clone(), ticks);
        }
    }
}

impl Ready {
    /// Opens Versions › Working on….
    pub fn open_working_on(&mut self) {
        self.working_on = Some(WorkingOn::new(self));
    }

    /// Whether message `said` is what the small window about a route not
    /// ticked ([`question`]) says already, while it is open.
    pub(crate) fn asked_instead(&self, (said, error): &(String, bool)) -> bool {
        *error
            && self
                .model
                .route_asked
                .as_ref()
                .is_some_and(|a| said.contains(&a.why))
    }
}

/// The window, while it is open.
pub fn window(ctx: &egui::Context, r: &mut Ready) {
    let Some(mut w) = r.working_on.take() else {
        return;
    };
    w.read(r);
    let screen = ctx.content_rect();
    let (first, most) = size(screen.size());
    let mut open = true;
    let mut pressed = None;
    egui::Window::new("Working on")
        .id(egui::Id::new(ID))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(first)
        .min_size(egui::vec2(480.0, 300.0).min(most))
        .max_size(most)
        .default_pos(screen.center() - first / 2.0)
        .constrain_to(screen.shrink(MARGIN / 2.0))
        .show(ctx, |ui| pressed = ui_of(ui, r, &mut w));
    if !open {
        pressed = Some(Pressed::Cancel);
    }
    // The keys, where no window opened from here, no menu and no field
    // takes them.
    if pressed.is_none() && r.lines_window.is_none() && !egui::Popup::is_any_open(ctx) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            pressed = Some(Pressed::Cancel);
        } else if !ctx.text_edit_focused()
            && why_not(&w).is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
        {
            pressed = Some(Pressed::Action);
        }
    }
    let close = match pressed {
        Some(Pressed::Cancel) => true,
        Some(Pressed::Action) => match prepare(ctx, r, &w) {
            Some(piece) => {
                w.preparing = Some(piece);
                false
            }
            None => apply(r, &mut w),
        },
        None => match prepared(ctx, r, &mut w) {
            true => apply(r, &mut w),
            false => false,
        },
    };
    if !close {
        r.working_on = Some(w);
    }
}

impl WorkingOn {
    /// Whether Apply waits for the part of the line being prepared.
    #[cfg(test)]
    pub fn preparing(&self) -> bool {
        self.preparing.is_some()
    }
}

/// On a large line, the part of the line the routes ticked need made off
/// the window's thread before Apply ([`WorkingOn::preparing`]): by the
/// same code from the same line as Apply would make it in its frame. None:
/// Apply now (a small line, another branch, every route, the part kept
/// already, or one that is not made for the routes).
fn prepare(ctx: &egui::Context, r: &Ready, w: &WorkingOn) -> Option<Preparing> {
    let m = &r.model;
    if !crate::off_thread::wanted_for(m)
        || (m.session().is_some() && w.branch != m.project_line())
        || m.ground_lines.reads_wires()
    {
        return None;
    }
    let ticked = w.ticks.get(&w.branch)?;
    let routes = m.routes_ticked(ticked);
    if routes.is_empty() || routes == m.work_routes {
        return None;
    }
    let mut copy = m.shared_copy();
    copy.work_routes = routes.clone();
    let _s = crate::perf::span("working on: the part started");
    Some(crate::off_thread::Piece::start(
        ctx,
        (m.line_version, routes),
        move |_| Some(copy.worked_part_made()),
    ))
}

/// Whether the part being prepared ([`prepare`]) is there: given to the
/// model for the routes it was made for, Apply then done.
fn prepared(ctx: &egui::Context, r: &mut Ready, w: &mut WorkingOn) -> bool {
    let Some(piece) = &w.preparing else {
        return false;
    };
    match piece.poll() {
        None => {
            ctx.request_repaint();
            false
        }
        Some(made) => {
            let Some(mut piece) = w.preparing.take() else {
                return false;
            };
            // (Its thread ended without it: made in Apply's frame.)
            if let Some(part) = made {
                let (version, routes) = std::mem::take(&mut piece.key);
                r.model.worked_part_given(version, routes, part);
            }
            true
        }
    }
}

/// Why Apply is greyed (`None`: it is not).
fn why_not(w: &WorkingOn) -> Option<&'static str> {
    if w.preparing.is_some() {
        return Some("Preparing the part of the line the routes ticked need…");
    }
    let routes = w
        .listed
        .as_ref()
        .and_then(|(_, l)| l.routes.get(&w.branch))
        .is_some_and(|x| !x.rows.is_empty());
    (routes && w.ticks.get(&w.branch).is_none_or(BTreeSet::is_empty))
        .then_some("Tick at least one route")
}

fn ui_of(ui: &mut egui::Ui, r: &mut Ready, w: &mut WorkingOn) -> Option<Pressed> {
    let mut pressed = None;
    let frame = |l: i8, r: i8| {
        egui::Frame::NONE.inner_margin(egui::Margin {
            left: l,
            right: r,
            top: 4,
            bottom: 4,
        })
    };
    egui::Panel::top("working-on-top")
        .frame(frame(0, 0))
        .show(ui, |ui| {
            crate::tool_ui::intro(ui, INTRO, INTRO_MORE, GUIDE);
        });
    egui::Panel::bottom("working-on-foot")
        .frame(frame(0, 0))
        .show(ui, |ui| pressed = foot(ui, r, w));
    let in_project = r.model.session().is_some();
    if in_project {
        let width = ui.available_width();
        egui::Panel::left("working-on-branches")
            .frame(frame(0, 8))
            .resizable(true)
            .default_size((width * 0.33).clamp(292.0, 380.0))
            .size_range(200.0..=(width * 0.6).max(220.0))
            .show(ui, |ui| branches(ui, r, w));
    }
    egui::CentralPanel::default()
        .frame(frame(8, 0))
        .show(ui, |ui| routes(ui, r, w));
    // (A branch chosen in this frame: its routes are read for the next; a
    // branch not yet looked at for changes not committed: in the next.)
    if w.listed.as_ref().is_some_and(|(_, l)| {
        !l.routes.contains_key(&w.branch) || l.branches.iter().any(|b| b.uncommitted.is_none())
    }) {
        ui.ctx().request_repaint();
    }
    pressed
}

/// The branches: the one to work on, those beside it, a … menu each.
fn branches(ui: &mut egui::Ui, r: &mut Ready, w: &mut WorkingOn) {
    crate::tool_ui::heading(ui, "Branch", BRANCHES_HELP);
    let listed = &w.listed.as_ref().expect("read").1;
    let current = r.model.project_line();
    let read_only = r.model.may_write().is_err();
    let hidden = |b: &BranchRow| {
        b.may.nothing.is_some() && !read_only && b.info.name != current && b.info.name != w.branch
    };
    let to_look_at = listed.branches.iter().filter(|b| hidden(b)).count();
    let mut chosen = w.branch.clone();
    let mut next = None;
    let mut details = None;
    let rights = Rights::of(r);
    egui::Panel::bottom("working-on-branches-foot")
        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 4)))
        .show_separator_line(false)
        .show(ui, |ui| {
            if to_look_at > 0 {
                ui.checkbox(
                    &mut w.view_only,
                    format!("Also branches to look at only ({to_look_at})"),
                )
                .on_hover_text(
                    "The branches you may not edit: to work on as a viewer, or to show too",
                );
            }
            if !w.beside.is_empty() {
                ui.checkbox(&mut w.whole, "Shown too: whole branches")
                    .on_hover_text(
                        "Draw the branches shown too whole; else only their sections, structures \
                         and jumpers that differ from the branch you work on",
                    );
            }
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("working-on-branch-rows")
                .auto_shrink(false)
                .show(ui, |ui| {
                    for b in listed.branches.iter().filter(|b| w.view_only || !hidden(b)) {
                        branch_row(
                            ui,
                            r,
                            b,
                            listed.branches.len(),
                            &current,
                            &rights,
                            &mut chosen,
                            &mut w.beside,
                            &mut next,
                            &mut details,
                        );
                    }
                });
        });
    w.branch = chosen;
    if next.is_some() {
        r.lines_window = next;
    }
    if let Some(name) = details {
        let part = crate::versions_routes::Part::Branches;
        r.versions.show_routes(part);
        r.versions.routes.open_branch(&name, part);
    }
}

/// One branch: its round mark and name, **show too** (not on the one worked
/// on: it is always drawn) and …, then what it is
/// and its changes not committed.
#[allow(clippy::too_many_arguments)]
fn branch_row(
    ui: &mut egui::Ui,
    r: &Ready,
    b: &BranchRow,
    count: usize,
    current: &str,
    rights: &Rights,
    chosen: &mut String,
    beside: &mut BTreeSet<String>,
    next: &mut Option<LinesWindow>,
    details: &mut Option<String>,
) {
    let name = &b.info.name;
    let on = chosen == name;
    let fill = if on {
        ui.visuals().selection.bg_fill.gamma_multiply(0.35)
    } else {
        egui::Color32::TRANSPARENT
    };
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(4, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    branch_menu(ui, b, count, name == current, rights, next, details);
                    if !on {
                        let mut shown = beside.contains(name);
                        let mut text = egui::RichText::new("show too");
                        if let Some(c) = crate::project_lines::shown_color(r, name) {
                            text = text.color(c);
                        }
                        if ui
                            .checkbox(&mut shown, text)
                            .on_hover_text(
                                "This branch drawn in its colour beside the one worked on",
                            )
                            .changed()
                        {
                            if shown {
                                beside.insert(name.clone());
                            } else {
                                beside.remove(name);
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let hover = crate::project_lines::describe(&b.info);
                        let mark = ui.radio(on, "").on_hover_text("Work on this branch");
                        let label = ui
                            .add(
                                egui::Label::new(egui::RichText::new(name).strong())
                                    .truncate()
                                    .selectable(false)
                                    .sense(egui::Sense::click()),
                            )
                            .on_hover_text(hover);
                        if mark.clicked() || label.clicked() {
                            name.clone_into(chosen);
                        }
                    });
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_space(22.0);
                let (text, hover) = about(b, name == current, &rights.user);
                ui.label(egui::RichText::new(text).small().weak())
                    .on_hover_text(hover);
                if let Some(why) = &b.may.nothing {
                    lock_icon(ui);
                    ui.label(egui::RichText::new("look only").small())
                        .on_hover_text(why);
                }
                if b.uncommitted == Some(true) {
                    let (text, hover) = if name == current {
                        let n = r.line_status.uncommitted();
                        (format!("• {n} not committed"), r.line_status.details())
                    } else {
                        (
                            "• not committed".to_owned(),
                            "Changes not committed: they wait on this branch".to_owned(),
                        )
                    };
                    ui.label(
                        egui::RichText::new(text)
                            .small()
                            .color(ui.visuals().warn_fg_color),
                    )
                    .on_hover_text(hover);
                }
            });
        });
}

/// What a branch is, in short, and on hover.
fn about(b: &BranchRow, now: bool, user: &str) -> (String, String) {
    const NAMED: usize = 3;
    let mut parts = Vec::new();
    if now {
        parts.push("now".to_owned());
    }
    let hover = match &b.record {
        Some(x) => {
            let named: Vec<&str> = x.covered.iter().take(NAMED).map(String::as_str).collect();
            let more = x.covered.len().saturating_sub(NAMED);
            parts.push(format!(
                "{} {}{}",
                if x.covered.len() == 1 {
                    "route"
                } else {
                    "routes"
                },
                named.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            ));
            if x.state != BranchState::Open {
                parts.push(x.state.as_str().to_owned());
            }
            format!(
                "It covers {}{}. The other routes are read from main.",
                x.covered.iter().cloned().collect::<Vec<_>>().join(", "),
                x.parent
                    .as_ref()
                    .map_or(String::new(), |p| format!("; a stage of {p}"))
            )
        }
        None => {
            parts.push("every route".to_owned());
            if b.info.is_main() {
                "Main: every route as merged".to_owned()
            } else {
                "It covers every route".to_owned()
            }
        }
    };
    if !b.info.user.is_empty() && b.info.user != user && !b.info.is_main() {
        parts.push(format!("by {}", b.info.user));
    }
    (parts.join(" · "), hover)
}

/// A branch's …: each entry opens its window.
fn branch_menu(
    ui: &mut egui::Ui,
    b: &BranchRow,
    count: usize,
    now: bool,
    rights: &Rights,
    next: &mut Option<LinesWindow>,
    details: &mut Option<String>,
) {
    let l = &b.info;
    ui.menu_button("…", |ui| {
        if ui
            .button("Description…")
            .on_hover_text(if l.description.trim().is_empty() {
                "No description yet".to_owned()
            } else {
                l.description.chars().take(300).collect::<String>()
            })
            .clicked()
        {
            *next = Some(LinesWindow::Description {
                line: l.name.clone(),
                text: l.description.clone(),
            });
            ui.close();
        }
        if ui
            .add_enabled(b.record.is_some(), egui::Button::new("Details…"))
            .on_hover_text(
                "What it changed route by route, its merge groups and overlaps, what is done \
                 with it (the Routes page)",
            )
            .on_disabled_hover_text("Only a branch over routes has them")
            .clicked()
        {
            *details = Some(l.name.clone());
            ui.close();
        }
        let may = rights.manage(l);
        // (Refused by the project too: `Session::rename_line`.)
        let may_rename = may.clone().and_then(|()| match &b.record {
            Some(_) => Err(
                "A branch over routes keeps its name: the rights and approvals on it \
                            go by the name"
                    .to_owned(),
            ),
            None => Ok(()),
        });
        if ui
            .add_enabled(may_rename.is_ok(), egui::Button::new("Rename…"))
            .on_disabled_hover_text(may_rename.err().unwrap_or_default())
            .clicked()
        {
            *next = Some(LinesWindow::Rename {
                from: l.name.clone(),
                to: l.name.clone(),
            });
            ui.close();
        }
        let may_delete = may.and_then(|()| {
            if now {
                Err("you work on it: work on another branch first".to_owned())
            } else if count == 1 {
                Err("the project's only branch".to_owned())
            } else {
                Ok(())
            }
        });
        if ui
            .add_enabled(may_delete.is_ok(), egui::Button::new("Delete…"))
            .on_disabled_hover_text(may_delete.err().unwrap_or_default())
            .clicked()
        {
            *next = Some(LinesWindow::Delete(l.name.clone()));
            ui.close();
        }
    })
    .response
    .on_hover_text(format!("More for {}", l.name));
}

/// A small padlock.
fn lock_icon(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 12.0), egui::Sense::hover());
    paint_lock(ui.painter(), rect.center(), ui.visuals().weak_text_color());
}

/// The padlock, round `at`.
fn paint_lock(painter: &egui::Painter, at: egui::Pos2, colour: egui::Color32) {
    let body = egui::Rect::from_center_size(at + egui::vec2(0.0, 2.0), egui::vec2(9.0, 6.5));
    painter.rect_filled(body, 1.0, colour);
    let points: Vec<egui::Pos2> = (0..=8)
        .map(|k| {
            let a = std::f32::consts::PI * (1.0 + k as f32 / 8.0);
            egui::pos2(at.x + 2.8 * a.cos(), at.y - 1.5 + 3.2 * a.sin())
        })
        .collect();
    painter.line(points, egui::Stroke::new(1.4, colour));
}

/// Where the columns of the routes are.
struct Columns {
    /// Where the name starts and ends (the id before it: whole, as it
    /// tells the routes apart where a name is cut); the right edges of the
    /// voltages and the pylons; the left one of the state.
    name: (f32, f32),
    kv: f32,
    pylons: f32,
    state: f32,
    /// No room for the words "out of date" beside their button (a small
    /// screen): the button alone, in their colour.
    short: bool,
    /// The width of a row.
    width: f32,
}

impl Columns {
    /// In a row `width` wide: the state as wide as it needs (a button for
    /// a route out of date, a word for a locked one), the voltages as wide
    /// as the longest, the name the rest.
    fn of(ui: &egui::Ui, width: f32, rows: &[RouteRow], stale: bool) -> Self {
        let short = width < 620.0;
        let state = if stale {
            if short { 104.0 } else { 164.0 }
        } else if rows.iter().any(|r| r.lock.is_some()) {
            84.0
        } else {
            4.0
        };
        let lock = if rows.iter().any(|r| r.lock.is_some()) {
            LOCK
        } else {
            0.0
        };
        let id = rows
            .iter()
            .map(|r| text_width(ui, &r.id))
            .fold(text_width(ui, "route"), f32::max)
            .min(width * 0.35);
        let longest = rows
            .iter()
            .map(|r| text_width(ui, &r.kv))
            .fold(text_width(ui, "kV"), f32::max);
        let pylons = width - state - 10.0;
        let kv = pylons - 56.0;
        Self {
            name: (NAME_AT + lock + id + 12.0, kv - longest - 12.0),
            kv,
            pylons,
            state: width - state,
            short,
            width,
        }
    }
}

fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    egui::WidgetText::from(text)
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
        .size()
        .x
}

/// The routes of the branch chosen: search, All / None / Invert, the rows.
fn routes(ui: &mut egui::Ui, r: &Ready, w: &mut WorkingOn) {
    let title = if w.branch.is_empty() {
        "Routes".to_owned()
    } else {
        format!("Routes of {}", w.branch)
    };
    crate::tool_ui::heading(ui, &title, ROUTES_HELP);
    let WorkingOn {
        branch,
        ticks,
        touched,
        hide,
        marks,
        search,
        only,
        listed,
        ..
    } = w;
    let listed = &listed.as_ref().expect("read").1;
    let (Some(of), Some(ticked)) = (listed.routes.get(branch), ticks.get_mut(branch)) else {
        return;
    };
    if of.rows.is_empty() {
        ui.label("No route: everything is calculated.");
        return;
    }
    let stale = &listed.stale;
    // Another branch chosen: its own ticked routes.
    if only.as_ref().is_some_and(|(b, _)| b != branch) {
        *only = Some((branch.clone(), ticked.clone()));
    }
    let shown = shown_rows(of, branch, search, only.as_ref().map(|(_, o)| o));
    let over_routes = listed
        .branches
        .iter()
        .any(|b| b.info.name == *branch && b.record.is_some());
    let found: Vec<usize> = shown
        .iter()
        .filter_map(|s| match s {
            Shown::Route(k) => Some(*k),
            Shown::Title(_) => None,
        })
        .collect();
    // The ticks given in this frame.
    let mut given: Vec<(usize, bool)> = Vec::new();
    let is_on = |k: usize| ticked.contains(&of.rows[k].id);
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("search");
        ui.add(
            egui::TextEdit::singleline(search)
                .hint_text("name, id or kV")
                .desired_width(130.0),
        )
        .labelled_by(label.id);
        if !search.is_empty()
            && ui
                .small_button("×")
                .on_hover_text("Clear the search")
                .clicked()
        {
            search.clear();
        }
        if ui
            .button("All")
            .on_hover_text("Tick the routes shown")
            .clicked()
        {
            given.extend(found.iter().map(|&k| (k, true)));
        }
        if ui
            .button("None")
            .on_hover_text("Untick the routes shown")
            .clicked()
        {
            given.extend(found.iter().map(|&k| (k, false)));
        }
        if ui
            .button("Invert")
            .on_hover_text("Tick the routes shown that are not, untick the others")
            .clicked()
        {
            given.extend(found.iter().map(|&k| (k, !is_on(k))));
        }
        let mut on = only.is_some();
        if ui
            .checkbox(&mut on, "Ticked only")
            .on_hover_text(
                "List the ticked routes only. One you untick stays in the list until you switch \
                 this off.",
            )
            .changed()
        {
            *only = on.then(|| (branch.clone(), ticked.clone()));
        }
        if found.len() < of.rows.len() {
            ui.label(
                egui::RichText::new(format!("{} of {} shown", found.len(), of.rows.len()))
                    .small()
                    .weak(),
            );
        }
    });
    egui::Panel::bottom("working-on-routes-foot")
        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 4)))
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.checkbox(hide, "Hide the other routes").on_hover_text(
                "The routes not ticked are not drawn in the 3D view and the plan (else faded); \
                 the checks that need what is near still read them",
            );
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            let bar = ui.spacing().scroll.allocated_width().max(10.0);
            let any_stale = of.rows.iter().any(|x| stale.contains_key(&x.id));
            let columns = Columns::of(ui, ui.available_width() - bar, &of.rows, any_stale);
            let lost = r.model.lost_entries_notes(None);
            crate::check_ui::notes_in_sight(ui, "working-on-lost-entries", &lost);
            header(ui, &columns);
            let height = ui.spacing().interact_size.y;
            let sweep = crate::tick_list::Sweep::new(ui, egui::Id::new("working-on-routes"));
            egui::ScrollArea::vertical()
                .id_salt("working-on-route-rows")
                .auto_shrink(false)
                .show_rows(ui, height, shown.len(), |ui, range| {
                    if shown.is_empty() {
                        let none = if only.is_some() && search.trim().is_empty() {
                            "No route ticked"
                        } else {
                            "Nothing found"
                        };
                        ui.label(egui::RichText::new(none).weak());
                    }
                    ui.spacing_mut().item_spacing.y = ui.spacing().item_spacing.y.min(3.0);
                    for n in range {
                        match &shown[n] {
                            Shown::Title(text) => {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(columns.width, height),
                                    egui::Sense::hover(),
                                );
                                cell(
                                    ui,
                                    rect.left(),
                                    rect,
                                    columns.width,
                                    egui::RichText::new(text).small().strong(),
                                    ui.visuals().text_color(),
                                );
                            }
                            Shown::Route(k) => {
                                let row = &of.rows[*k];
                                let out = stale.get(&row.id).map(|s| OutOfDate {
                                    of: s,
                                    marked: marks.contains_key(&row.id),
                                    why_not: why_not_marked(
                                        r,
                                        row,
                                        ticked.contains(&row.id),
                                        over_routes,
                                    ),
                                    joined: r.model.remote.is_some(),
                                });
                                let on = ticked.contains(&row.id);
                                let (sweep, mark) =
                                    route_row(ui, &sweep, n, row, on, &columns, height, out);
                                if let Some((rows, v)) = sweep {
                                    for s in shown.iter().take(rows.end() + 1).skip(*rows.start()) {
                                        if let Shown::Route(k) = s {
                                            given.push((*k, v));
                                        }
                                    }
                                }
                                if mark
                                    && marks.remove(&row.id).is_none()
                                    && let Some(s) = stale.get(&row.id)
                                {
                                    marks.insert(row.id.clone(), s.seen);
                                }
                            }
                        }
                    }
                });
        });
    if !given.is_empty() {
        touched.insert(branch.clone());
        ui.ctx().request_repaint();
    }
    for (k, on) in given {
        let id = &of.rows[k].id;
        if on {
            ticked.insert(id.clone());
        } else {
            ticked.remove(id);
        }
    }
    // (A route unticked is not marked.)
    marks.retain(|id, _| ticked.contains(id));
}

/// The columns' names over the rows.
fn header(ui: &mut egui::Ui, c: &Columns) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(c.width, 16.0), egui::Sense::hover());
    let colour = ui.visuals().weak_text_color();
    let small = |t: &str| egui::RichText::new(t).small();
    cell(
        ui,
        rect.left() + NAME_AT,
        rect,
        100.0,
        small("route"),
        colour,
    );
    cell(
        ui,
        rect.left() + c.name.0,
        rect,
        100.0,
        small("name"),
        colour,
    );
    cell_right(ui, rect.left() + c.kv, rect, small("kV"), colour);
    cell_right(ui, rect.left() + c.pylons, rect, small("pylons"), colour);
}

/// `text` in `row` from `left`, cut with "…" at `width`.
fn cell(
    ui: &egui::Ui,
    left: f32,
    row: egui::Rect,
    width: f32,
    text: egui::RichText,
    colour: egui::Color32,
) {
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        egui::TextStyle::Body,
    );
    let at = egui::pos2(left, row.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, colour);
}

/// `text` in `row` ending at `right`.
fn cell_right(
    ui: &egui::Ui,
    right: f32,
    row: egui::Rect,
    text: egui::RichText,
    colour: egui::Color32,
) {
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let at = egui::pos2(
        right - galley.size().x,
        row.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, colour);
}

/// Where a route's id starts in its row, and how much later after a lock.
const NAME_AT: f32 = 22.0;
const LOCK: f32 = 15.0;

/// A route's results out of date, as its row shows them.
struct OutOfDate<'a> {
    of: &'a crate::edit::OutOfDate,
    /// To be marked up to date with Apply.
    marked: bool,
    /// Why it cannot be.
    why_not: Option<String>,
    /// Joined on a server.
    joined: bool,
}

impl OutOfDate<'_> {
    /// What changed, on hover.
    fn words(&self) -> String {
        let stale = &self.of.stale;
        match stale.notices.last() {
            Some(n) => format!(
                "Out of date: {} change(s) of a tower it shares — the last: {} by {}",
                stale.count, n.what, n.user
            ),
            None => format!(
                "Out of date: {} change(s) of a tower it shares",
                stale.count
            ),
        }
    }

    /// For whom the mark goes.
    fn whose(&self) -> &'static str {
        match (self.joined, self.of.seen.server.is_some()) {
            (false, _) => "",
            (true, true) => " and to the server, for everybody",
            (true, false) => {
                ". It is about your own check: the mark goes in this computer's copy only"
            }
        }
    }
}

/// Why route `row` cannot be marked up to date with Apply: the session
/// would refuse it ([`ohl_session::Session::clear_stale`]); joined, the
/// server decides the rest (who may change the whole route).
fn why_not_marked(r: &Ready, row: &RouteRow, ticked: bool, over_routes: bool) -> Option<String> {
    if let Err(why) = r.model.may_write() {
        return Some(format!("Read-only: {why}"));
    }
    if !ticked {
        return Some("Tick the route first: you mark the routes you work on".into());
    }
    // (Elsewhere the ticked routes are the working set after Apply.)
    ((over_routes || row.lock.is_some() || r.model.remote.is_some())
        && r.model.working_set().is_some_and(|w| !w.contains(&row.id)))
    .then(|| "Not one of the routes you edit on main: mark it there".into())
}

/// What a press on a row of the routes asks for: the rows swept and the
/// tick they get ([`crate::tick_list::Sweep::row`]).
type Swept = Option<(std::ops::RangeInclusive<usize>, bool)>;

/// One route: its tick (a lock when it is not edited here), name,
/// voltages, pylons, and its results out of date. Returns the rows to
/// tick or untick, and whether **Mark up to date** was pressed.
#[allow(clippy::too_many_arguments)]
fn route_row(
    ui: &mut egui::Ui,
    sweep: &crate::tick_list::Sweep,
    n: usize,
    row: &RouteRow,
    on: bool,
    c: &Columns,
    height: f32,
    out: Option<OutOfDate<'_>>,
) -> (Swept, bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(c.width, height), egui::Sense::hover());
    // The button of a route out of date is beside what ticks it.
    let press = if out.is_some() {
        egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.left() + c.state - 6.0, rect.bottom()),
        )
    } else {
        rect
    };
    let resp = ui.interact(
        press,
        ui.id().with(("route", &row.id)),
        egui::Sense::click(),
    );
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, &row.label)
    });
    let swept = sweep.row(ui, n, press, &resp, on);
    let on = swept.as_ref().map_or(on, |(_, v)| *v);
    let visuals = ui.visuals();
    let colour = if on {
        visuals.strong_text_color()
    } else {
        visuals.text_color()
    };
    if resp.hovered() {
        let fill = visuals.selection.bg_fill.gamma_multiply(0.25);
        ui.painter().rect_filled(rect, 2.0, fill);
    } else if n % 2 == 1 {
        ui.painter().rect_filled(rect, 0.0, visuals.faint_bg_color);
    }
    let middle = rect.center().y;
    crate::tick_list::paint_box(
        ui.painter(),
        egui::pos2(rect.left() + 3.0, middle),
        on,
        colour,
    );
    let mut name_at = rect.left() + NAME_AT;
    if row.lock.is_some() {
        paint_lock(ui.painter(), egui::pos2(name_at + 5.0, middle), colour);
        name_at += LOCK;
    }
    let text = |t: &str| egui::RichText::new(t);
    cell(
        ui,
        name_at,
        rect,
        (rect.left() + c.name.0 - 8.0 - name_at).max(20.0),
        text(&row.id),
        colour,
    );
    cell(
        ui,
        rect.left() + c.name.0,
        rect,
        (c.name.1 - c.name.0).max(20.0),
        text(&row.name),
        colour,
    );
    cell_right(ui, rect.left() + c.kv, rect, text(&row.kv), colour);
    cell_right(
        ui,
        rect.left() + c.pylons,
        rect,
        text(&row.pylons.to_string()),
        colour,
    );
    let state = egui::Rect::from_min_max(egui::pos2(rect.left() + c.state, rect.top()), rect.max);
    let mut mark = false;
    if let Some(o) = &out {
        let warn = ui.visuals().warn_fg_color;
        ui.scope_builder(egui::UiBuilder::new().max_rect(state), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let words = o.words();
                if !c.short {
                    ui.label(egui::RichText::new("out of date").small().color(warn))
                        .on_hover_text(&words);
                }
                let text = if o.marked {
                    "Will be marked"
                } else {
                    "Mark up to date"
                };
                mark = ui
                    .add_enabled(
                        o.why_not.is_none(),
                        egui::Button::selectable(
                            o.marked,
                            if c.short {
                                egui::RichText::new(text).small().color(warn)
                            } else {
                                egui::RichText::new(text).small()
                            },
                        )
                        .frame_when_inactive(true),
                    )
                    .on_hover_text(format!(
                        "{words}.\nCheck the route again first; the mark goes with Apply{}",
                        o.whose()
                    ))
                    .on_disabled_hover_text(o.why_not.clone().unwrap_or_default())
                    .clicked();
            });
        });
    } else if row.lock.is_some() {
        cell(
            ui,
            state.left(),
            rect,
            state.width(),
            text("calculate only").small(),
            ui.visuals().weak_text_color(),
        );
    }
    let mut hover = match &row.lock {
        Some(why) => format!("You cannot edit it here: {why}.\nTick it to have it calculated."),
        None => String::new(),
    };
    if !row.label.is_empty() && hover.is_empty() {
        hover = format!(
            "{}: {} pylons{}",
            row.label,
            row.pylons,
            if row.kv.is_empty() {
                String::new()
            } else {
                format!(", {} kV", row.kv)
            }
        );
    }
    resp.on_hover_text(hover);
    (swept, mark)
}

/// The foot: how much is calculated, what a change of branch leaves where,
/// why Apply did not do all of it, Apply and Cancel.
fn foot(ui: &mut egui::Ui, r: &Ready, w: &WorkingOn) -> Option<Pressed> {
    let listed = &w.listed.as_ref().expect("read").1;
    if let (Some(of), Some(ticked)) = (listed.routes.get(&w.branch), w.ticks.get(&w.branch))
        && !of.rows.is_empty()
    {
        let on = of.rows.iter().filter(|r| ticked.contains(&r.id));
        let editable = on.clone().filter(|r| r.lock.is_none()).count();
        let on = on.count();
        let text = format!(
            "{on} of {} routes calculated{} · {} of {} pylons",
            of.rows.len(),
            match editable {
                n if n == on => String::new(),
                0 => ", none of them editable".to_owned(),
                n => format!(", {n} of them editable"),
            },
            of.pylons_of(ticked),
            of.pylons.len()
        );
        ui.add(egui::Label::new(egui::RichText::new(text).strong()).wrap());
    }
    for note in notes(r, w) {
        ui.add(egui::Label::new(egui::RichText::new(note).small()).wrap());
    }
    if let Some(e) = &w.error {
        ohl_ui::messages::error_label(ui, egui::RichText::new(e).small());
    }
    let why_not = why_not(w);
    crate::tool_ui::buttons(ui, "Apply", why_not.is_none(), why_not, Keys::Both)
}

/// What Apply does besides the ticks, said before it.
fn notes(r: &Ready, w: &WorkingOn) -> Vec<String> {
    let m = &r.model;
    let mut out = Vec::new();
    let current = m.project_line();
    let listed = w.listed.as_ref().map(|(_, l)| l);
    if w.branch != current {
        let n = r.line_status.uncommitted();
        out.push(if n == 0 {
            format!("Apply changes from branch {current} to {}.", w.branch)
        } else {
            format!(
                "Apply changes from branch {current} to {}. The {n} change{} not committed on \
                 {current} stay{} there.",
                w.branch,
                if n == 1 { "" } else { "s" },
                if n == 1 { "s" } else { "" }
            )
        });
    } else if let Some(edited) = listed.and_then(|l| l.edited.as_ref()) {
        out.push(format!(
            "Until now you edit {}: Apply makes the ticked routes the ones you edit.",
            match edited {
                None => "every route".to_owned(),
                Some(x) if x.is_empty() => "no route".to_owned(),
                Some(x) => format!("only {}", crate::first_routes::named(x)),
            }
        ));
    }
    if listed.is_some_and(|l| l.branches.len() <= 1)
        && listed
            .and_then(|l| l.routes.get(&w.branch))
            .is_some_and(|x| x.rows.len() <= 1)
    {
        out.push("One branch and one route: nothing to choose.".to_owned());
    }
    if m.ground_lines.reads_wires() {
        out.push(
            "Every route is calculated whatever is ticked: the lines on the ground follow the \
             outermost conductors."
                .to_owned(),
        );
    } else if w.branch == current && m.working_on().is_some() && m.worked_part().is_none() {
        out.push(
            "Every route is calculated now: the results of the ticked routes depend on all of them."
                .to_owned(),
        );
    }
    out
}

/// Does what the window says: the branch, then its routes, the branches
/// beside it, the marks, the routes hidden. False (the window stays open,
/// its error said): the branch could not be changed or the ticks not be
/// written; what follows is not done then.
fn apply(r: &mut Ready, w: &mut WorkingOn) -> bool {
    w.error = None;
    let Some((_, listed)) = &w.listed else {
        return false;
    };
    let ids = listed
        .routes
        .get(&w.branch)
        .map(RoutesOf::ids)
        .unwrap_or_default();
    let ticked = w.ticks.get(&w.branch).cloned().unwrap_or_default();
    let before = (r.model.project_line(), r.model.work_routes.clone());
    if r.model.session().is_some() && w.branch != before.0 {
        // Its ticks first: nothing else of it is calculated on the way.
        let kept = r.model.branch_ticks.clone();
        if !ids.is_empty() {
            r.model
                .branch_ticks
                .insert(w.branch.clone(), Ticks::of(&ticked, &ids, true));
        }
        r.switch_line(&w.branch);
        if r.model.project_line() != w.branch {
            r.model.branch_ticks = kept;
            w.error = Some(match r.status.take() {
                Some((e, true)) => format!("Branch {} not worked on: {e}", w.branch),
                _ => format!("Branch {} not worked on", w.branch),
            });
            return false;
        }
    }
    if !ids.is_empty()
        && let Err(e) = r.model.tick_routes(&ticked)
    {
        w.error = Some(format!("The ticked routes were not kept: {e}"));
        return false;
    }
    for name in w.touched.iter().filter(|n| **n != w.branch) {
        if let (Some(t), Some(of)) = (w.ticks.get(name), listed.routes.get(name))
            && !t.is_empty()
        {
            r.model
                .branch_ticks
                .insert(name.clone(), Ticks::of(t, &of.ids(), true));
        }
    }
    let mut problems = match r.status.take() {
        Some((e, true)) if w.branch != before.0 => vec![e],
        _ => Vec::new(),
    };
    for (id, seen) in std::mem::take(&mut w.marks) {
        if let Err(e) = r.model.mark_up_to_date(&id, &seen) {
            problems.push(format!("route {id}: {e}"));
        }
    }
    if r.model.hide_other_routes != w.hide {
        r.model.hide_other_routes = w.hide;
        r.refresh_views();
    }
    if (r.model.project_line(), &r.model.work_routes) != (before.0, &before.1) {
        if let Some(id) = r.model.work_routes.first() {
            r.profile.show = Some(crate::profile::Show::Route(id.clone()));
        }
        r.clearances.stale = true;
        r.refresh_views();
    }
    // The branches beside it, calculated for the routes now worked on.
    if r.model.other_lines_whole != w.whole {
        r.model.other_lines_whole = w.whole;
        r.view3d.dirty.insert(crate::scene::Layer::OtherLines);
    }
    let shown: Vec<String> = r.model.other_lines.iter().map(|o| o.name.clone()).collect();
    for name in shown.iter().filter(|n| !w.beside.contains(*n)) {
        crate::project_lines::show(r, name, false);
    }
    for name in &w.beside {
        if *name != w.branch && !shown.contains(name) {
            r.status = None;
            crate::project_lines::show(r, name, true);
            if let Some((e, true)) = r.status.take() {
                problems.push(format!("branch {name} could not be shown: {e}"));
            }
        }
    }
    let mut said = match r.model.session() {
        Some(_) => format!("Working on branch {}", w.branch),
        None => "Working on".to_owned(),
    };
    if !ids.is_empty() {
        said.push_str(&format!(
            "{}{} of {} routes",
            if r.model.session().is_some() {
                ": "
            } else {
                " "
            },
            ticked.intersection(&ids).count(),
            ids.len()
        ));
    }
    let wrong = !problems.is_empty();
    if wrong {
        said.push_str(&format!(" — {}", problems.join("; ")));
    }
    r.status = Some((said, wrong));
    true
}

/// The message after an edit asked on a route not ticked
/// ([`crate::branch_ticks::RouteAsked`]): **Work on this route too** ticks
/// it; the edit is asked again by the user, seeing the route then.
pub fn question(ctx: &egui::Context, r: &mut Ready) {
    let Some(asked) = r.model.route_asked.clone() else {
        return;
    };
    let many = asked.routes.len() > 1;
    let named = format!(
        "{} {}",
        if many { "routes" } else { "route" },
        crate::first_routes::named(&asked.routes)
    );
    let title = if many {
        "Routes not ticked"
    } else {
        "Route not ticked"
    };
    let mut pressed = None;
    let mut open = true;
    egui::Window::new(title)
        .id(egui::Id::new("route-not-ticked"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .default_pos(ctx.content_rect().center() - egui::vec2(190.0, 80.0))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "Not done: it belongs to {named}, which you have not ticked."
                ));
                ohl_ui::tool_window::question(ui, &format!("{}: {}", asked.what, asked.why));
            });
            // (Never Enter: the Enter that asked the edit would answer.)
            pressed = crate::tool_ui::buttons(
                ui,
                if many {
                    "Work on these routes too"
                } else {
                    "Work on this route too"
                },
                true,
                None,
                Keys::Escape,
            );
        });
    if !open || (pressed.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        pressed = Some(Pressed::Cancel);
    }
    match pressed {
        Some(Pressed::Action) => {
            r.status = Some(match r.model.work_on_too(&asked.routes) {
                Ok(()) => {
                    r.clearances.stale = true;
                    r.refresh_views();
                    (
                        format!("Working on {named} too: make the change again"),
                        false,
                    )
                }
                Err(e) => (e, true),
            });
            r.model.route_asked = None;
        }
        Some(Pressed::Cancel) => {
            // (Said in the window: not again in red.)
            if r.status.as_ref().is_some_and(|s| r.asked_instead(s)) {
                r.status = None;
            }
            r.model.route_asked = None;
        }
        None => {}
    }
}

#[cfg(test)]
mod listed_tests {
    use super::*;

    /// The voltages listed per route from the routes and systems the model
    /// keeps ([`RoutesOf::of`]) are those of the line's potentials
    /// ([`ohl_line::Line::potentials`]): those a route carries alone, else
    /// those of the sections it shares.
    #[test]
    fn the_voltages_listed_are_the_line_s_potentials() {
        let country = ohl_synth::country(&ohl_synth::Settings {
            pylons: 240,
            extent_scale: 0.15,
            ..Default::default()
        })
        .unwrap();
        let line = country.line;
        let may = MayEdit {
            nothing: None,
            only: None,
        };
        let of = crate::model::RoutesOf::of(&line);
        let listed = RoutesOf::of(&line, &of, &line.section_phases().unwrap(), &may, None);
        let k_of = |r: &str| line.routes.iter().position(|x| x.id == r).unwrap();
        let mut own = vec![Vec::<f64>::new(); line.routes.len()];
        let mut shared = own.clone();
        for (id, p) in line.potentials().unwrap() {
            let (Some(p), Some(routes)) = (p, of.sections.get(&id)) else {
                continue;
            };
            let list = if routes.len() == 1 {
                &mut own
            } else {
                &mut shared
            };
            for r in routes {
                let k = k_of(r);
                if !list[k].contains(&p.nominal_kv) {
                    list[k].push(p.nominal_kv);
                }
            }
        }
        let mut said = 0;
        for (k, row) in listed.rows.iter().enumerate() {
            let mut kv = if own[k].is_empty() {
                shared[k].clone()
            } else {
                own[k].clone()
            };
            kv.sort_by(|a, b| b.total_cmp(a));
            let words: Vec<String> = kv.iter().map(|v| format!("{v}")).collect();
            assert_eq!(row.kv, words.join("/"), "{}", row.id);
            said += usize::from(!row.kv.is_empty());
        }
        assert!(said > 0, "no voltage listed");
    }
}
