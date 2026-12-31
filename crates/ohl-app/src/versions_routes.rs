// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **Routes** page of Versions › Revisions, tags and reviews (roadmap
//! O17, *Versions per route*, R2's question 25): the route histories and
//! the branches over routes, doing what `ohl project route-history`,
//! `route-tag`, `snapshot`, `check-routes` and `route-branch` do, through
//! the same session functions ([`ohl_session::route_histories`],
//! [`ohl_session::route_branches`]).
//!
//! - **Route histories**: each route's main and tags (the model's own
//!   history too); a route's revisions, newest first, with the objects
//!   each changed and the edits in it on demand; a route's tag at a
//!   revision; the snapshots (admins take one); every revision rebuilt
//!   from its routes on demand.
//! - **Branches over routes**: the branches with the routes they cover
//!   and reach; a new one (from the mains, a tag or another branch: a
//!   stage); the one chosen with what it changed route by route, its
//!   merge groups and overlaps; widen, narrow, work on it, merge all at
//!   once or by merge group and bring in (their conflicts settled as the
//!   Merge page settles them), kept as a stage, open again, dropped,
//!   closed with a tag; two branches compared.
//! - **Members and rights** of the branch chosen (R4): its maker and
//!   members with what each may edit there (given, taken back, extended
//!   to a route after a widening), submitted for review, its routes'
//!   approvals (approved, rejected, lapsed) and what was done on it.
//!
//! Every change is a project operation (`ohl_server::Op`), applied in the
//! project file; joined to a served project file the page only reads. On a
//! network ([`net`]) its server tells what is shown and does what is asked:
//! branches submitted, approved, rejected and merged, in the same words.
//! What it shows is read again when the project changes, never per frame.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use ohl_server::Op;
use ohl_server::admin::ApprovalRow;
use ohl_server::on_branch::BranchAsk;
use ohl_session::LogEntry;
use ohl_session::branch_page::{BranchPage, CheckRow};
use ohl_session::branch_rights::{AuditEntry, BranchGrantEntry, Membership};
use ohl_session::collab::Grant;
use ohl_session::route_branches::{BranchState, BranchWork, Overlap, Overlaps, RouteBranch};
use ohl_session::route_histories::{
    MODEL, RouteChange, RouteCheck, RouteRef, RouteRevision, Snapshot,
};
use ohl_session::versions::{MAIN, short};

use crate::app::Ready;
use crate::merge_conflicts::{Settling, Source};
use crate::versions::weak;

// On a network: what its server tells (a child module: the page's state).
#[path = "versions_network.rs"]
mod net;

/// The most revisions of a route listed (the newest).
const SHOWN: usize = 300;

/// The routes a new branch covers at first (O17 R6a, item 7: "the
/// working set's by default"): the working set's, else the routes worked
/// on (Versions › Working on…), else none ticked.
pub(crate) fn default_routes(r: &Ready) -> BTreeSet<String> {
    r.model
        .working_set()
        .or_else(|| r.model.working_on().cloned())
        .unwrap_or_default()
}

/// Whether branches over routes are made in this project: it keeps route
/// histories and has routes.
pub(crate) fn routes_kept(r: &Ready) -> bool {
    r.model
        .session()
        .is_some_and(|s| s.route_histories_kept() && !s.line().routes.is_empty())
}

/// Versions › New branch… (and **New branch from it…** on a revision,
/// `from`): the Routes page's New branch, its routes the working set's
/// ([`default_routes`]). False when the project makes no branches over
/// routes ([`routes_kept`]): the New branch window is asked instead.
pub(crate) fn open_new_branch(
    r: &Ready,
    w: &mut crate::versions::VersionsWindow,
    from: &str,
) -> bool {
    if !routes_kept(r) {
        return false;
    }
    w.show_routes(Part::Branches);
    w.routes.open_new(default_routes(r), from);
    true
}

/// A route as the page names it (`""`: the model's own history).
pub(crate) fn route_name(route: &str) -> String {
    if route == MODEL {
        "the model's own history".to_owned()
    } else {
        format!("route {route}")
    }
}

/// Routes listed by name.
fn list(routes: &BTreeSet<String>) -> String {
    if routes.is_empty() {
        return "no route".to_owned();
    }
    routes
        .iter()
        .map(|r| route_name(r))
        .collect::<Vec<_>>()
        .join(", ")
}

fn error(ui: &mut egui::Ui, text: &str) {
    crate::menu::error_label(ui, text);
}

fn when(time: &str) -> String {
    time.get(..16).unwrap_or(time).replace('T', " ")
}

/// The two parts of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Part {
    /// Each route's history, tags and snapshots.
    #[default]
    Histories,
    /// The branches over routes.
    Branches,
    /// What the branch chosen changes (R3).
    Changes,
    /// The branch chosen's members, approvals and audit (R4).
    Rights,
}

/// A branch's rights as read (R4).
struct RightsRead {
    /// How the user stands to it.
    me: Result<Membership, String>,
    grants: Vec<BranchGrantEntry>,
    /// Per route it covers, the grants not given there.
    without: Vec<(String, Vec<BranchGrantEntry>)>,
    approvals: Result<Vec<ApprovalRow>, String>,
    /// The routes whose part may be submitted again alone.
    again: BTreeSet<String>,
    /// Its open review: id and reviewers.
    review: Option<(i64, Vec<String>)>,
    audit: Vec<AuditEntry>,
    /// The project's users.
    users: Vec<String>,
}

/// A branch over routes, as listed.
struct Branch {
    name: String,
    record: RouteBranch,
    work: Result<BranchWork, String>,
    /// The routes on which it is rejected as it is now.
    rejected: BTreeSet<String>,
}

/// What the page shows, read again when the project changes.
struct Data {
    key: (u64, i64, u64),
    /// Whether the project keeps route histories.
    kept: bool,
    /// The line's routes: id and name.
    routes: Vec<(String, String)>,
    /// The routes' mains and tags.
    refs: Vec<RouteRef>,
    snapshots: Vec<Snapshot>,
    branches: Vec<Branch>,
    /// What a branch is made from: the project lines' and tags' names.
    starts: Vec<String>,
    error: Option<String>,
}

fn read(s: &ohl_session::Session, key: (u64, i64, u64)) -> Data {
    let mut error = None;
    let mut keep = |e: ohl_session::SessionError| {
        error.get_or_insert(e.to_string());
    };
    let refs = s.route_refs().unwrap_or_else(|e| {
        keep(e);
        Vec::new()
    });
    let snapshots = s.snapshots().unwrap_or_else(|e| {
        keep(e);
        Vec::new()
    });
    let records = s.route_branches().unwrap_or_else(|e| {
        keep(e);
        BTreeMap::new()
    });
    let rejects = s.branches_with_rejects().unwrap_or_else(|e| {
        keep(e);
        BTreeSet::new()
    });
    let branches = records
        .into_iter()
        .map(|(name, record)| Branch {
            work: s.route_branch_work(&name).map_err(|e| e.to_string()),
            rejected: if rejects.contains(&name) {
                s.route_approvals(&name)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|a| !a.rejected.is_empty())
                    .map(|a| a.route)
                    .collect()
            } else {
                BTreeSet::new()
            },
            name,
            record,
        })
        .collect();
    let starts = s
        .refs()
        .unwrap_or_default()
        .into_iter()
        .filter(|x| x.revision.is_some())
        .map(|x| x.name)
        .collect();
    Data {
        key,
        kept: s.route_histories_kept(),
        routes: s
            .line()
            .routes
            .iter()
            .map(|r| (r.id.clone(), r.name.clone()))
            .collect(),
        refs,
        snapshots,
        branches,
        starts,
        error,
    }
}

/// What the page asks of the window.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    /// A project line to work on.
    pub switch_to: Option<String>,
    /// Commit first was clicked.
    pub commit_first: bool,
    /// An object to select and bring the views to.
    pub show: Option<crate::selection::Selection>,
}

/// Something read for a route or a branch: the project's state it was
/// read at, the route or branch, what was read.
type Read<T> = ((u64, i64, u64), String, Result<T, String>);

/// A route revision's objects and edits, as read.
type Details = Result<(Vec<RouteChange>, Vec<LogEntry>), String>;

/// The Routes page's state.
#[derive(Default)]
pub(crate) struct RoutesPage {
    pub(crate) part: Part,
    data: Option<Data>,
    /// The route whose history is shown, and that history.
    route: Option<String>,
    history: Option<Read<Vec<RouteRevision>>>,
    /// A route revision's objects and edits.
    details: Option<(String, Details)>,
    /// A route's tag being made: route and route revision.
    tag_at: Option<(String, String)>,
    tag_name: String,
    tag_note: String,
    snapshot_name: String,
    snapshot_note: String,
    check: Option<Result<RouteCheck, String>>,
    /// The branch chosen.
    pub(crate) branch: Option<String>,
    overlaps: Option<Read<Vec<Overlaps>>>,
    new_name: String,
    new_routes: BTreeSet<String>,
    new_from: String,
    new_description: String,
    widen: String,
    narrow: String,
    close_tag: String,
    compare_with: String,
    comparison: Option<(String, Result<Vec<String>, String>)>,
    /// A merge or bring in being settled.
    pub(crate) settle: Option<Settling>,
    merge_message: String,
    /// The page *What this branch changes* of the branch chosen.
    page: Option<Read<BranchPage>>,
    /// Its checks and engineering impact, worked out on demand (kept by
    /// the project's state they were worked out at: stale after the next
    /// command).
    page_checks: Option<Read<Vec<CheckRow>>>,
    page_impact: Option<Read<Option<crate::versions::ImpactShown>>>,
    /// Where the page was last saved as HTML.
    page_saved: Option<String>,
    /// The branch chosen's rights (R4), read at the project's state.
    rights: Option<Read<RightsRead>>,
    give_subject: String,
    /// What a grant given covers: every kind, or one kind.
    give_kind: String,
    give_routes: BTreeSet<String>,
    reviewers: String,
    approval_comment: String,
    /// The New branch form is given the keyboard and scrolled to
    /// (Versions › New branch…).
    focus_new: bool,
    /// The chosen branch's Widen is scrolled to (Versions › This branch › Widen to
    /// route…).
    focus_widen: bool,
    /// On a network: what its server is asked and told.
    net: net::NetPage,
}

impl RoutesPage {
    /// The New branch form ready: its routes ticked, made from `from`
    /// (Versions › New branch…, New branch from it… on a revision).
    pub(crate) fn open_new(&mut self, routes: BTreeSet<String>, from: &str) {
        self.part = Part::Branches;
        self.new_routes = routes;
        from.clone_into(&mut self.new_from);
        self.focus_new = true;
    }

    /// Branch `name` chosen, part `part` shown (the Versions menu's entries
    /// on the branch worked on).
    pub(crate) fn open_branch(&mut self, name: &str, part: Part) {
        if self.branch.as_deref() != Some(name) {
            self.settle = None;
            self.comparison = None;
        }
        self.part = part;
        self.branch = Some(name.to_owned());
    }

    /// Versions › This branch › Widen to route…: branch `name` chosen, its Widen
    /// scrolled to.
    pub(crate) fn open_widen(&mut self, name: &str) {
        self.open_branch(name, Part::Branches);
        self.focus_widen = true;
    }

    /// Versions › This branch › Bring in changes… on a branch over routes: what bringing
    /// the mains' changes in would do, shown before Bring in.
    pub(crate) fn open_bring_in(&mut self, name: &str) {
        self.open_branch(name, Part::Branches);
        self.open_settle(Source::RouteBringIn {
            branch: name.to_owned(),
        });
    }

    /// The New branch form: the routes ticked and what it is made from
    /// (tests).
    #[cfg(test)]
    pub(crate) fn new_form(&self) -> (&BTreeSet<String>, &str) {
        (&self.new_routes, &self.new_from)
    }

    /// Route `route`'s history shown (tests).
    #[cfg(test)]
    pub(crate) fn show_route(&mut self, route: &str) {
        self.part = Part::Histories;
        self.route = Some(route.to_owned());
    }

    /// Branch `name` chosen, its merge all at once previewed when `merge`.
    pub(crate) fn show_branch(&mut self, name: &str, merge: bool) {
        self.part = Part::Branches;
        self.branch = Some(name.to_owned());
        self.settle = merge.then(|| {
            Settling::new(Source::RouteMerge {
                branch: name.to_owned(),
                routes: None,
            })
        });
    }

    /// Branch `name`'s members and rights shown (tests).
    #[cfg(test)]
    pub(crate) fn show_rights(&mut self, name: &str) {
        self.part = Part::Rights;
        self.branch = Some(name.to_owned());
    }

    /// Branch `name`'s page *What this branch changes* shown (tests).
    #[cfg(test)]
    pub(crate) fn show_changes(&mut self, name: &str) {
        self.part = Part::Changes;
        self.branch = Some(name.to_owned());
    }

    /// The page (`can_edit`: the project file edited here; `admin`: an
    /// admin's).
    pub(crate) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        key: (u64, i64, u64),
        can_edit: bool,
        admin: bool,
        ops: &mut Vec<(String, Op)>,
    ) -> Asked {
        let mut asked = Asked::default();
        if crate::network_branches::on_network(&r.model) {
            self.network_ui(ui, r, ops, &mut asked);
            return asked;
        }
        let Some(s) = r.model.session() else {
            return asked;
        };
        if self.data.as_ref().is_none_or(|d| d.key != key) {
            self.data = Some(read(s, key));
            self.comparison = None;
        }
        let Some(data) = self.data.take() else {
            return asked;
        };
        let joined = r.model.remote.is_some();
        let can_edit = can_edit && !joined;
        weak(
            ui,
            "Each route keeps a history of its own beside the whole line's; a branch over routes \
             is the work on some routes, merged back into their mains all at once or a group of \
             routes at a time.",
        );
        if joined {
            weak(
                ui,
                "Joined to a served project file: read only here (route tags, snapshots and \
                 branches over routes are worked on in the project file itself; on a network its \
                 server does what is asked on this page).",
            );
        }
        if !data.kept {
            error(
                ui,
                "This project keeps no route histories (it was opened read-only, as written by an \
                 earlier version): open it in this version to have them worked out.",
            );
        }
        if let Some(e) = &data.error {
            error(ui, e);
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.part, Part::Histories, "Route histories")
                .on_hover_text("Each route's main, revisions and tags; the snapshots");
            ui.selectable_value(&mut self.part, Part::Branches, "Branches over routes")
                .on_hover_text(
                    "The work on some routes: what each changed, merged back into the routes' \
                     mains",
                );
            ui.add_enabled_ui(self.branch.is_some(), |ui| {
                ui.selectable_value(&mut self.part, Part::Changes, "What this branch changes")
                    .on_hover_text(
                        "The chosen branch's page: routes, objects, wires and loads, library, \
                         shared towers, circuits, overlaps, checks and impact",
                    )
                    .on_disabled_hover_text("Choose a branch under Branches over routes first");
                ui.selectable_value(&mut self.part, Part::Rights, "Members and rights")
                    .on_hover_text(
                        "The chosen branch's maker and members, what each may edit on it, its \
                         review and its routes' approvals, and what was done on it",
                    )
                    .on_disabled_hover_text("Choose a branch under Branches over routes first");
            });
        });
        ui.separator();
        match self.part {
            Part::Histories => self.histories(ui, s, &data, key, can_edit, admin, ops),
            Part::Branches => self.branches(ui, r, s, &data, key, can_edit, ops, &mut asked),
            Part::Changes => self.changes(ui, r, s, key, &mut asked),
            Part::Rights => self.rights_part(ui, r, s, &data, key, can_edit, ops),
        }
        self.data = Some(data);
        asked
    }

    // ---------------------------------------------------------------- //
    // Route histories
    // ---------------------------------------------------------------- //

    #[allow(clippy::too_many_arguments)]
    fn histories(
        &mut self,
        ui: &mut egui::Ui,
        s: &ohl_session::Session,
        data: &Data,
        key: (u64, i64, u64),
        can_edit: bool,
        admin: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        // Each route (the line's, then those only in the histories) and
        // the model's own history.
        let mut routes: Vec<(String, String)> = data.routes.clone();
        for x in &data.refs {
            if x.route != MODEL && !routes.iter().any(|(r, _)| *r == x.route) {
                routes.push((x.route.clone(), "(not in the line now)".to_owned()));
            }
        }
        routes.push((MODEL.to_owned(), "library files, settings".to_owned()));
        ui.label(egui::RichText::new("Routes").strong());
        egui::Grid::new("route-mains")
            .striped(true)
            .spacing(crate::check_help::GRID_SPACING)
            .show(ui, |ui| {
                for h in ["route", "", "main", "tags", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                for (route, name) in &routes {
                    let main = data
                        .refs
                        .iter()
                        .find(|x| x.route == *route && x.kind == "branch" && x.name == MAIN);
                    let tags: Vec<&str> = data
                        .refs
                        .iter()
                        .filter(|x| x.route == *route && x.kind == "tag")
                        .map(|x| x.name.as_str())
                        .collect();
                    let shown = self.route.as_deref() == Some(route.as_str());
                    let label = if route == MODEL {
                        "model".to_owned()
                    } else {
                        route.clone()
                    };
                    ui.label(if shown {
                        egui::RichText::new(label).strong()
                    } else {
                        egui::RichText::new(label)
                    });
                    ui.label(name);
                    ui.monospace(main.map(|m| short(&m.revision)).unwrap_or("—"));
                    ui.label(tags.join(", "));
                    if ui
                        .small_button("History")
                        .on_hover_text("Its revisions, newest first")
                        .clicked()
                    {
                        self.route = Some(route.clone());
                        self.details = None;
                        self.tag_at = None;
                    }
                    ui.end_row();
                }
            });
        if let Some(route) = self.route.clone() {
            ui.add_space(4.0);
            self.route_history(ui, s, data, key, &route, can_edit);
        }
        self.tag_ui(ui, ops);
        ui.add_space(4.0);
        self.snapshots(ui, data, can_edit, admin, ops);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .button("Check the route histories")
                .on_hover_text(
                    "Rebuilds every revision of the whole line from its route revisions and says \
                     whether each equals it, to the bit (nothing is changed; on a big project it \
                     takes a while)",
                )
                .clicked()
            {
                self.check = Some(s.check_route_histories().map_err(|e| e.to_string()));
            }
            match &self.check {
                Some(Ok(c)) if c.problems.is_empty() => {
                    ui.label(format!(
                        "{} revision(s) rebuilt from {} route revision(s): each equal, to the bit",
                        c.revisions, c.route_revisions
                    ));
                }
                Some(Ok(c)) => {
                    error(
                        ui,
                        &format!("{} problem(s): {}", c.problems.len(), c.problems.join("; ")),
                    );
                }
                Some(Err(e)) => error(ui, e),
                None => {}
            }
        });
    }

    /// Route `route`'s revisions, newest first; a revision's objects and
    /// edits; Tag….
    fn route_history(
        &mut self,
        ui: &mut egui::Ui,
        s: &ohl_session::Session,
        data: &Data,
        key: (u64, i64, u64),
        route: &str,
        can_edit: bool,
    ) {
        if self
            .history
            .as_ref()
            .is_none_or(|(k, r, _)| *k != key || r != route)
        {
            self.history = Some((
                key,
                route.to_owned(),
                s.route_history(route).map_err(|e| e.to_string()),
            ));
        }
        let Some((_, _, history)) = &self.history else {
            return;
        };
        let history = match history {
            Ok(h) => h.clone(),
            Err(e) => {
                error(ui, e);
                return;
            }
        };
        let all = history.len();
        let name = route_name(route);
        let title = if all > SHOWN {
            format!("Revisions of {name} ({all}; the newest {SHOWN} shown)")
        } else {
            format!("Revisions of {name} ({all})")
        };
        ui.label(egui::RichText::new(title).strong());
        if history.is_empty() {
            weak(
                ui,
                "No revision yet: a commit changing its objects makes one.",
            );
            return;
        }
        let main = data
            .refs
            .iter()
            .find(|x| x.route == route && x.kind == "branch" && x.name == MAIN)
            .map(|x| x.revision.clone());
        crate::check_help::list(
            ui,
            "route-revisions",
            220.0,
            egui::ScrollArea::vertical().id_salt("route-revisions"),
            |ui| {
                egui::Grid::new("route-revisions-grid")
                    .striped(true)
                    .spacing(crate::check_help::GRID_SPACING)
                    .show(ui, |ui| {
                        for rev in history.iter().take(SHOWN) {
                            let tags: Vec<String> = data
                                .refs
                                .iter()
                                .filter(|x| x.route == route && x.revision == rev.id)
                                .map(|x| {
                                    if x.kind == "branch" {
                                        x.name.clone()
                                    } else {
                                        format!("tag: {}", x.name)
                                    }
                                })
                                .collect();
                            let mark = if rev.parents.len() > 1 { "◎" } else { "○" };
                            let here = main.as_deref() == Some(rev.id.as_str());
                            ui.label(if here {
                                egui::RichText::new(mark).strong()
                            } else {
                                egui::RichText::new(mark).weak()
                            })
                            .on_hover_text(if rev.parents.len() > 1 {
                                format!(
                                    "◎ a merge: second parent {} (the branch's revision of the \
                                     route)",
                                    short(&rev.parents[1])
                                )
                            } else {
                                format!("○ in revision {} of the whole line", short(&rev.revision))
                            });
                            ui.monospace(rev.short());
                            ui.label(tags.join(", "));
                            ui.label(when(&rev.time));
                            ui.label(&rev.author);
                            ui.label(&rev.message);
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button("Objects and edits")
                                    .on_hover_text(
                                        "What it changed on the route (added, joined, changed, \
                                         left, deleted) and the edits it holds (operation log)",
                                    )
                                    .clicked()
                                {
                                    let read = s
                                        .route_changes(&rev.id)
                                        .and_then(|c| Ok((c, s.route_log(&rev.id)?)));
                                    self.details =
                                        Some((rev.id.clone(), read.map_err(|e| e.to_string())));
                                }
                                if ui
                                    .add_enabled(can_edit, egui::Button::new("Tag…").small())
                                    .on_hover_text(
                                        "Names this revision of the route for good (issued for \
                                         construction)",
                                    )
                                    .clicked()
                                {
                                    self.tag_at = Some((route.to_owned(), rev.id.clone()));
                                }
                            });
                            ui.end_row();
                        }
                    });
            },
        );
        let mut close = false;
        if let Some((id, read)) = &self.details {
            ui.group(|ui| {
                ui.label(egui::RichText::new(format!("Route revision {}", short(id))).strong());
                match read {
                    Err(e) => error(ui, e),
                    Ok((changes, log)) => {
                        if changes.is_empty() {
                            weak(ui, "No object of the route changed (library files only).");
                        }
                        let mut by: BTreeMap<&str, Vec<String>> = BTreeMap::new();
                        for c in changes {
                            by.entry(c.what).or_default().push(format!(
                                "{} {}",
                                c.kind.as_str().replace('_', " "),
                                c.id
                            ));
                        }
                        for (what, objects) in by {
                            ui.label(format!(
                                "{what} ({}): {}",
                                objects.len(),
                                objects.join(", ")
                            ));
                        }
                        ui.label(format!("{} edit(s):", log.len()));
                        for e in log.iter().take(50) {
                            let what = e.note.clone().unwrap_or_else(|| {
                                e.objects
                                    .iter()
                                    .take(4)
                                    .map(|(k, id)| format!("{} {id}", k.as_str()))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            });
                            weak(
                                ui,
                                format!("#{} {} {} — {what}", e.seq, when(&e.time), e.user),
                            );
                        }
                    }
                }
                if ui.small_button("Close").clicked() {
                    close = true;
                }
            });
        }
        if close {
            self.details = None;
        }
    }

    /// The route's tag being made: name, note, Tag, Cancel.
    fn tag_ui(&mut self, ui: &mut egui::Ui, ops: &mut Vec<(String, Op)>) {
        let Some((route, at)) = self.tag_at.clone() else {
            return;
        };
        ui.group(|ui| {
            ui.label(format!(
                "Tag revision {} of {}",
                short(&at),
                route_name(&route)
            ));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.tag_name)
                        .hint_text("issued for construction")
                        .desired_width(180.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.tag_note)
                        .hint_text("note")
                        .desired_width(220.0),
                );
                if ui
                    .add_enabled(!self.tag_name.trim().is_empty(), egui::Button::new("Tag"))
                    .on_hover_text("Made by who may edit the route; read back as ROUTE:TAG")
                    .on_disabled_hover_text("Name the tag first")
                    .clicked()
                {
                    let name = std::mem::take(&mut self.tag_name);
                    ops.push((
                        format!("tag {name} of {} made", route_name(&route)),
                        Op::TagRoute {
                            route: route.clone(),
                            name,
                            at: Some(at.clone()),
                            note: std::mem::take(&mut self.tag_note),
                        },
                    ));
                    self.tag_at = None;
                }
                if ui.button("Cancel").clicked() {
                    self.tag_at = None;
                }
            });
        });
    }

    /// The snapshots; an admin takes one.
    fn snapshots(
        &mut self,
        ui: &mut egui::Ui,
        data: &Data,
        can_edit: bool,
        admin: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        ui.label(egui::RichText::new(format!("Snapshots ({})", data.snapshots.len())).strong());
        if data.snapshots.is_empty() {
            weak(
                ui,
                "None yet: a snapshot names every route's main at one moment (a tag of the whole \
                 line makes one of its name).",
            );
        } else {
            egui::Grid::new("route-snapshots")
                .striped(true)
                .spacing(crate::check_help::GRID_SPACING)
                .show(ui, |ui| {
                    for x in &data.snapshots {
                        ui.label(&x.name);
                        ui.label(when(&x.time));
                        ui.label(&x.user);
                        ui.label(format!("{} route(s)", x.routes.len()))
                            .on_hover_text(
                                x.routes
                                    .iter()
                                    .map(|(r, id)| format!("{}: {}", route_name(r), short(id)))
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            );
                        ui.label(&x.note);
                        ui.end_row();
                    }
                });
        }
        ui.add_enabled_ui(can_edit && admin, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.snapshot_name)
                        .hint_text("before the works")
                        .desired_width(180.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.snapshot_note)
                        .hint_text("note")
                        .desired_width(220.0),
                );
                if ui
                    .add_enabled(
                        !self.snapshot_name.trim().is_empty(),
                        egui::Button::new("Take a snapshot"),
                    )
                    .on_hover_text("Names every route's main now (admins)")
                    .on_disabled_hover_text("Name the snapshot first")
                    .clicked()
                {
                    let name = std::mem::take(&mut self.snapshot_name);
                    ops.push((
                        format!("snapshot {name} taken"),
                        Op::TakeSnapshot {
                            name,
                            note: std::mem::take(&mut self.snapshot_note),
                        },
                    ));
                }
            });
        })
        .response
        .on_disabled_hover_text("Admins take snapshots");
    }

    // ---------------------------------------------------------------- //
    // Branches over routes
    // ---------------------------------------------------------------- //

    #[allow(clippy::too_many_arguments)]
    fn branches(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        s: &ohl_session::Session,
        data: &Data,
        key: (u64, i64, u64),
        can_edit: bool,
        ops: &mut Vec<(String, Op)>,
        asked: &mut Asked,
    ) {
        ui.label(
            egui::RichText::new(format!("Branches over routes ({})", data.branches.len())).strong(),
        );
        if data.branches.is_empty() {
            weak(ui, "None yet: make one below.");
        } else {
            egui::Grid::new("route-branches")
                .striped(true)
                .spacing(crate::check_help::GRID_SPACING)
                .show(ui, |ui| {
                    for h in ["branch", "state", "covers", "reaches", "by", "the work"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for b in &data.branches {
                        let chosen = self.branch.as_deref() == Some(b.name.as_str());
                        let mut name = egui::RichText::new(&b.name);
                        if chosen {
                            name = name.strong();
                        }
                        if ui
                            .selectable_label(chosen, name)
                            .on_hover_text(
                                "What it changed, route by route, and what to do with it",
                            )
                            .clicked()
                        {
                            self.branch = Some(b.name.clone());
                            self.settle = None;
                            self.comparison = None;
                        }
                        let mut state = b.record.state.as_str().to_owned();
                        if let Some(p) = &b.record.parent {
                            state.push_str(&format!(", a stage of {p}"));
                        }
                        ui.label(state);
                        ui.label(list(&b.record.covered));
                        ui.label(match &b.work {
                            Ok(w) if !w.reached.is_empty() => list(&w.reached),
                            Ok(_) => String::new(),
                            Err(e) => e.clone(),
                        });
                        ui.label(&b.record.by);
                        ui.label(&b.record.description);
                        ui.end_row();
                    }
                });
        }
        ui.add_space(4.0);
        self.new_branch(ui, data, can_edit, ops);
        let Some(name) = self.branch.clone() else {
            return;
        };
        let Some(b) = data.branches.iter().find(|b| b.name == name) else {
            self.branch = None;
            return;
        };
        ui.separator();
        self.chosen(ui, r, s, data, b, key, can_edit, ops, asked);
    }

    /// A new branch: name, routes covered, made from, what the work is.
    fn new_branch(
        &mut self,
        ui: &mut egui::Ui,
        data: &Data,
        can_edit: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        if self.new_from.is_empty() {
            MAIN.clone_into(&mut self.new_from);
        }
        ui.add_enabled_ui(can_edit && data.kept, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("New branch");
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.new_name)
                        .hint_text("works on route branch")
                        .desired_width(170.0),
                );
                if std::mem::take(&mut self.focus_new) {
                    field.request_focus();
                    field.scroll_to_me(Some(egui::Align::Center));
                }
                ui.label("covering");
                for (route, name) in &data.routes {
                    let mut on = self.new_routes.contains(route);
                    if ui
                        .checkbox(&mut on, route.as_str())
                        .on_hover_text(if name.is_empty() { route } else { name })
                        .changed()
                    {
                        if on {
                            self.new_routes.insert(route.clone());
                        } else {
                            self.new_routes.remove(route);
                        }
                    }
                }
                ui.label("from");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_from)
                        .hint_text(MAIN)
                        .desired_width(110.0),
                )
                .on_hover_text(
                    "main: the routes' mains now; a tag or revision; another branch over routes \
                     (a stage of it: its last commit)",
                );
                egui::ComboBox::from_id_salt("route-branch-from")
                    .selected_text("")
                    .width(24.0)
                    .show_ui(ui, |ui| {
                        for x in data
                            .starts
                            .iter()
                            .chain(data.branches.iter().map(|b| &b.name))
                            .collect::<BTreeSet<_>>()
                        {
                            ui.selectable_value(&mut self.new_from, x.clone(), x.as_str());
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_description)
                        .hint_text("what the work is")
                        .desired_width(180.0),
                );
                let ready = !self.new_name.trim().is_empty() && !self.new_routes.is_empty();
                if ui
                    .add_enabled(ready, egui::Button::new("Make the branch"))
                    .on_hover_text(
                        "A branch of its own (only what it changes is kept), edited on the \
                         routes it covers; you keep working on your branch (Work on it, below)",
                    )
                    .on_disabled_hover_text("Name it and tick at least one route")
                    .clicked()
                {
                    let name = std::mem::take(&mut self.new_name);
                    ops.push((
                        format!("branch {name} over routes made"),
                        Op::CreateRouteBranch {
                            name: name.clone(),
                            routes: std::mem::take(&mut self.new_routes).into_iter().collect(),
                            from: self.new_from.trim().to_owned(),
                            description: std::mem::take(&mut self.new_description),
                        },
                    ));
                    self.branch = Some(name);
                }
            });
        });
    }

    /// The branch chosen: what it changed, its groups and overlaps, and
    /// what to do with it.
    #[allow(clippy::too_many_arguments)]
    fn chosen(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        s: &ohl_session::Session,
        data: &Data,
        b: &Branch,
        key: (u64, i64, u64),
        can_edit: bool,
        ops: &mut Vec<(String, Op)>,
        asked: &mut Asked,
    ) {
        let name = b.name.as_str();
        let rec = &b.record;
        let current = s.current_line().to_owned();
        let mut head = format!("Branch {name}: {} (by {}", rec.state.as_str(), rec.by);
        if let Some(p) = &rec.parent {
            head.push_str(&format!(", a stage of {p}"));
        }
        head.push(')');
        if !rec.description.is_empty() {
            head.push_str(&format!(" — {}", rec.description));
        }
        ui.label(egui::RichText::new(head).strong());
        ui.label(format!(
            "Covers {}; started at revision {}",
            list(&rec.covered),
            short(&rec.from)
        ));
        if !rec.merged.is_empty() {
            ui.label(format!("Merged already: {}", list(&rec.merged)));
        }
        let work = match &b.work {
            Ok(w) => w.clone(),
            Err(e) => {
                error(ui, e);
                BranchWork::default()
            }
        };
        if !work.reached.is_empty() {
            ui.label(format!(
                "Reaches {} (through towers it shares with them)",
                list(&work.reached)
            ));
        }
        if work.head.is_none() {
            weak(ui, "Nothing committed on it yet: work on it, then commit.");
        }
        if work.uncommitted {
            error(
                ui,
                &format!(
                    "{name} has changes not committed (not counted here): commit them on it \
                     first."
                ),
            );
        }
        if !work.routes.is_empty() {
            egui::Grid::new("route-branch-work")
                .striped(true)
                .spacing(crate::check_help::GRID_SPACING)
                .show(ui, |ui| {
                    for h in ["route", "added", "changed", "deleted", "library files", ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (route, w) in &work.routes {
                        ui.label(route_name(route));
                        ui.label(w.added.len().to_string());
                        ui.label(w.changed.len().to_string());
                        ui.label(w.deleted.len().to_string());
                        ui.label(w.libraries.to_string());
                        ui.label(if w.behind {
                            "its main moved on: bring in"
                        } else {
                            ""
                        });
                        ui.end_row();
                    }
                });
        }
        for g in &work.groups {
            ui.label(format!("Merge group: {}", list(g)));
        }
        if ui
            .button("What this branch changes…")
            .on_hover_text(
                "Its page: routes covered, reached and read live, objects by kind, sections and \
                 structures whose results change, library files, shared towers, circuits, \
                 overlaps; checks and impact on demand",
            )
            .clicked()
        {
            self.part = Part::Changes;
        }
        // The overlaps with the other open branches.
        if self
            .overlaps
            .as_ref()
            .is_none_or(|(k, n, _)| *k != key || n != name)
        {
            self.overlaps = Some((
                key,
                name.to_owned(),
                s.route_branch_overlaps(name).map_err(|e| e.to_string()),
            ));
        }
        if let Some((_, _, o)) = &self.overlaps {
            match o {
                Err(e) => error(ui, e),
                Ok(list) if list.is_empty() => {
                    weak(ui, "No overlap with the other open branches.");
                }
                Ok(list) => {
                    for o in list {
                        ui.label(format!(
                            "Overlaps with {}: {}",
                            o.branch,
                            o.overlaps
                                .iter()
                                .take(8)
                                .map(overlap_text)
                                .collect::<Vec<_>>()
                                .join("; ")
                        ))
                        .on_hover_text(
                            "Told, never blocking: whoever merges second brings in and settles",
                        );
                    }
                }
            }
        }
        ui.add_space(4.0);
        let open = rec.state == BranchState::Open;
        let maker = can_edit;
        // Work on it; widen and narrow.
        ui.horizontal_wrapped(|ui| {
            if current != name
                && ui
                    .add_enabled(
                        !matches!(rec.state, BranchState::Merged | BranchState::Dropped),
                        egui::Button::new("Work on it"),
                    )
                    .on_hover_text("Your edits go to this branch from now on")
                    .clicked()
            {
                asked.switch_to = Some(name.to_owned());
            }
            ohl_ui::in_row::whole_enabled(ui, "widen", maker && open, |ui| {
                let combo = ui
                    .scope(|ui| {
                        route_combo(
                            ui,
                            "route-branch-widen",
                            &mut self.widen,
                            data.routes
                                .iter()
                                .map(|(r, _)| r)
                                .filter(|r| !rec.covered.contains(*r)),
                        )
                    })
                    .response;
                if std::mem::take(&mut self.focus_widen) {
                    combo.scroll_to_me(Some(egui::Align::Center));
                }
                if ui
                    .add_enabled(!self.widen.is_empty(), egui::Button::new("Widen"))
                    .on_hover_text(
                        "The branch covers this route too (its maker or an admin); bring in for \
                         the main's changes since it started",
                    )
                    .on_disabled_hover_text("Choose a route first")
                    .clicked()
                {
                    let route = std::mem::take(&mut self.widen);
                    ops.push((
                        format!("branch {name} widened to {}", route_name(&route)),
                        Op::WidenRouteBranch {
                            name: name.to_owned(),
                            route,
                        },
                    ));
                }
            });
            ohl_ui::in_row::whole_enabled(ui, "narrow", maker && open, |ui| {
                route_combo(
                    ui,
                    "route-branch-narrow",
                    &mut self.narrow,
                    rec.covered.iter(),
                );
                if ui
                    .add_enabled(!self.narrow.is_empty(), egui::Button::new("Narrow"))
                    .on_hover_text(
                        "Takes the route off the branch (its maker or an admin): refused when \
                         the branch changed it, and for its last route",
                    )
                    .on_disabled_hover_text("Choose a route first")
                    .clicked()
                {
                    let route = std::mem::take(&mut self.narrow);
                    ops.push((
                        format!("branch {name} narrowed: {} taken off", route_name(&route)),
                        Op::NarrowRouteBranch {
                            name: name.to_owned(),
                            route,
                        },
                    ));
                }
            });
        });
        // Merge all at once or by group; bring in.
        let on_main = current == MAIN;
        let can_merge = maker && open && work.head.is_some() && !work.routes.is_empty();
        ui.horizontal_wrapped(|ui| {
            let why = if !on_main {
                "Merged into the mains while you work on main: Work on main first (beside), then Merge"
            } else {
                "An open branch with committed changes is merged"
            };
            let of = |g: Option<&BTreeSet<String>>| rejected_in(&b.rejected, g);
            let all = of(None);
            if ui
                .add_enabled(
                    can_merge && on_main && all.is_none(),
                    egui::Button::new("Merge all at once…"),
                )
                .on_hover_text(
                    "Shows what merging every route it changed would do, with the conflicts to \
                     settle; then Merge",
                )
                .on_disabled_hover_text(all.as_deref().unwrap_or(why))
                .clicked()
            {
                self.open_settle(Source::RouteMerge {
                    branch: name.to_owned(),
                    routes: None,
                });
            }
            if work.groups.len() > 1 {
                for g in &work.groups {
                    let label = format!(
                        "Merge {}…",
                        g.iter()
                            .map(|r| if r == MODEL { "model" } else { r.as_str() })
                            .collect::<Vec<_>>()
                            .join(" + ")
                    );
                    let no = of(Some(g));
                    if ui
                        .add_enabled(can_merge && on_main && no.is_none(), egui::Button::new(label))
                        .on_hover_text(
                            "Merges this merge group alone (routes sharing an object it changed \
                             go together); its routes leave the branch, the others stay open",
                        )
                        .on_disabled_hover_text(no.as_deref().unwrap_or(why))
                        .clicked()
                    {
                        self.open_settle(Source::RouteMerge {
                            branch: name.to_owned(),
                            routes: Some(g.iter().cloned().collect()),
                        });
                    }
                }
            }
            if !on_main
                && ui
                    .button("Work on main")
                    .on_hover_text("A branch over routes is merged while you work on main")
                    .clicked()
            {
                asked.switch_to = Some(MAIN.to_owned());
            }
            if ui
                .add_enabled(
                    maker && open && current == name,
                    egui::Button::new("Bring in…"),
                )
                .on_hover_text(
                    "Shows what bringing the mains' changes in (a stage: its parent's) would do; \
                     then Bring in: its routes start again from there",
                )
                .on_disabled_hover_text(if current == name {
                    "An open branch brings in"
                } else {
                    "Brought in while you work on the branch: Work on it first"
                })
                .clicked()
            {
                self.open_settle(Source::RouteBringIn {
                    branch: name.to_owned(),
                });
            }
        });
        // Its state: kept as a stage, open again, dropped, closed.
        ui.add_enabled_ui(maker, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut state = |ui: &mut egui::Ui, to: BranchState, label: &str, hover: &str| {
                    if rec.state != to
                        && rec.state != BranchState::Merged
                        && ui.button(label).on_hover_text(hover).clicked()
                    {
                        ops.push((
                            format!("branch {name}: {}", to.as_str()),
                            Op::SetRouteBranchState {
                                name: name.to_owned(),
                                state: to,
                            },
                        ));
                    }
                };
                state(
                    ui,
                    BranchState::Stage,
                    "Keep as a stage",
                    "Compared and drawn, never merged (a temporary by-pass for the building \
                     time); closed with a tag when built",
                );
                state(
                    ui,
                    BranchState::Open,
                    "Open again",
                    "Worked on and merged again",
                );
                state(
                    ui,
                    BranchState::Dropped,
                    "Drop",
                    "Not merged; its branch stays until it is deleted",
                );
                if rec.state == BranchState::Stage {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.close_tag)
                            .hint_text("by-pass built")
                            .desired_width(140.0),
                    );
                    if ui
                        .add_enabled(
                            !self.close_tag.trim().is_empty(),
                            egui::Button::new("Close the stage"),
                        )
                        .on_hover_text("Tags its last revision with this name, then drops it")
                        .on_disabled_hover_text("Name the tag first")
                        .clicked()
                    {
                        ops.push((
                            format!("stage {name} closed"),
                            Op::CloseStage {
                                name: name.to_owned(),
                                tag: std::mem::take(&mut self.close_tag),
                            },
                        ));
                    }
                }
            });
        });
        // Alternatives compared.
        ui.horizontal(|ui| {
            ui.label("Compare with");
            egui::ComboBox::from_id_salt("route-branch-compare")
                .selected_text(self.compare_with.clone())
                .width(140.0)
                .show_ui(ui, |ui| {
                    for o in data.branches.iter().filter(|o| o.name != name) {
                        ui.selectable_value(&mut self.compare_with, o.name.clone(), &o.name);
                    }
                });
            if ui
                .add_enabled(!self.compare_with.is_empty(), egui::Button::new("Compare"))
                .on_hover_text(
                    "The two branches' last revisions compared (alternatives for the same \
                     stretch): what differs, and how many objects per route",
                )
                .on_disabled_hover_text("Choose the other branch first")
                .clicked()
            {
                let other = self.compare_with.clone();
                let out = s
                    .compare_route_branches(name, &other)
                    .map(|c| {
                        let mut lines =
                            vec![format!("{name} against {other}: {}", c.diff.summary())];
                        for (route, n) in &c.routes {
                            lines.push(format!("{}: {n} object(s) differ", route_name(route)));
                        }
                        lines
                    })
                    .map_err(|e| e.to_string());
                self.comparison = Some((name.to_owned(), out));
            }
        });
        if let Some((of, out)) = &self.comparison
            && of == name
        {
            match out {
                Ok(lines) => {
                    for l in lines {
                        ui.label(l);
                    }
                }
                Err(e) => error(ui, e),
            }
        }
        // A merge or bring in being settled.
        self.settling(ui, r, (!can_edit).then_some("Read-only"), ops, asked);
    }

    fn open_settle(&mut self, source: Source) {
        match &mut self.settle {
            Some(st) => st.set_source(source),
            None => self.settle = Some(Settling::new(source)),
        }
    }

    /// The merge or bring in being settled: its plan, the conflicts, then
    /// Merge (or Bring in) and Cancel.
    fn settling(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        refused: Option<&str>,
        ops: &mut Vec<(String, Op)>,
        asked: &mut Asked,
    ) {
        let Some(st) = &mut self.settle else {
            return;
        };
        ui.separator();
        let current = r.model.session().map(|s| s.current_line().to_owned());
        let mut resp = crate::merge_conflicts::panel(ui, r, st);
        if resp.show.is_some() {
            asked.show = resp.show.take();
        }
        if resp.commit_first {
            asked.commit_first = true;
        }
        let mut close = false;
        ui.horizontal(|ui| {
            if matches!(st.source, Source::RouteMerge { .. }) {
                ui.add(
                    egui::TextEdit::singleline(&mut self.merge_message)
                        .hint_text("message (default: Merge branch …)")
                        .desired_width(260.0),
                )
                .on_hover_text("The message of the revision, in the history");
            }
            if ui
                .add_enabled(
                    refused.is_none() && resp.is_ready(),
                    egui::Button::new(st.source.apply_label()),
                )
                .on_hover_text(st.source.apply_hover())
                .on_disabled_hover_text(refused.unwrap_or(resp.why_not()))
                .clicked()
            {
                st.error = None;
                let message = self.merge_message.trim();
                if let (Some(seen), Source::RouteMerge { branch, routes }) = (st.seen(), &st.source)
                {
                    self.net.act(BranchAsk::Merge {
                        branch: branch.clone(),
                        seen: seen.to_owned(),
                        routes: routes.clone(),
                        message: (!message.is_empty()).then(|| message.to_owned()),
                        choices: st.choices.clone(),
                    });
                    return;
                }
                ops.push(st.source.op(
                    current.as_deref().unwrap_or(MAIN),
                    &st.choices,
                    (!message.is_empty()).then(|| message.to_owned()),
                ));
            }
            if ui
                .button("Cancel")
                .on_hover_text("Nothing is changed; what you settled is dropped")
                .clicked()
            {
                close = true;
            }
        });
        if let Some(ask) = st.wants.take() {
            self.net.ask(ask);
        }
        if close {
            self.settle = None;
        }
    }

    /// The merge or bring in was made: its choices are done with.
    pub(crate) fn settled(&mut self, refused: Option<String>) {
        match (refused, self.settle.as_mut()) {
            (Some(why), Some(st)) => st.refused(why),
            _ => {
                self.settle = None;
                self.merge_message.clear();
            }
        }
    }
}

/// A route chosen from `routes` (empty: none).
impl RoutesPage {
    /// The page *What this branch changes* of the branch chosen (R3).
    fn changes(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        s: &ohl_session::Session,
        key: (u64, i64, u64),
        asked: &mut Asked,
    ) {
        let Some(name) = self.branch.clone() else {
            weak(ui, "Choose a branch under Branches over routes first.");
            return;
        };
        if self
            .page
            .as_ref()
            .is_none_or(|(k, n, _)| *k != key || *n != name)
        {
            self.page = Some((
                key,
                name.clone(),
                s.branch_page(&name).map_err(|e| e.to_string()),
            ));
        }
        let page = match &self.page {
            Some((_, _, Ok(p))) => p.clone(),
            Some((_, _, Err(e))) => {
                error(ui, e);
                return;
            }
            None => return,
        };
        page_head(ui, &page);
        egui::ScrollArea::vertical()
            .id_salt("route-branch-changes")
            .auto_shrink([false, true])
            .min_scrolled_height(620.0)
            .show(ui, |ui| {
                page_parts(ui, &page, &|_| true, asked);
                ui.strong("Checks and impact (worked out when asked)");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Compare the checks")
                        .on_hover_text(
                            "Main's performed checks against the branch's: stale, \
                             passing, failing, newly failing",
                        )
                        .clicked()
                    {
                        self.page_checks = Some((
                            key,
                            name.clone(),
                            s.branch_checks(&name).map_err(|e| e.to_string()),
                        ));
                    }
                    if ui
                        .add_enabled(
                            r.model.ground_waits().is_none(),
                            egui::Button::new("Engineering impact"),
                        )
                        .on_disabled_hover_text(
                            "The ground is still being made from the LiDAR points",
                        )
                        .on_hover_text(
                            "The sections it touches solved before and after in the weather case \
                             shown (at most 200 sections, 10 s)",
                        )
                        .clicked()
                    {
                        let out = s
                            .branch_before_after(&name)
                            .and_then(|(a, b, d)| {
                                let held = s.branch_releases(&name)?;
                                let held = [&held[0], &held[1]];
                                Ok(crate::versions::impact_between(r, [&a, &b], held, &d))
                            })
                            .map_err(|e| e.to_string());
                        self.page_impact = Some((key, name.clone(), out));
                    }
                    if ui
                        .button("Save as HTML…")
                        .on_hover_text(
                            "The page as one HTML file (with the checks and impact shown)",
                        )
                        .clicked()
                        && let Some(to) = rfd::FileDialog::new()
                            .set_file_name(format!("{name}-changes.html"))
                            .save_file()
                    {
                        let checks = self
                            .page_checks
                            .as_ref()
                            .filter(|(k, n, _)| *k == key && *n == name)
                            .and_then(|(_, _, c)| c.as_ref().ok())
                            .map(Vec::as_slice);
                        let html = page.to_html(checks, None);
                        self.page_saved = Some(match std::fs::write(&to, html) {
                            Ok(()) => format!("saved {}", to.display()),
                            Err(e) => format!("{}: {e}", to.display()),
                        });
                    }
                });
                if let Some(saved) = &self.page_saved {
                    weak(ui, saved);
                }
                if let Some((k, n, c)) = &self.page_checks
                    && *n == name
                {
                    if *k != key {
                        weak(ui, "The checks below are stale: the project changed since.");
                    }
                    match c {
                        Err(e) => error(ui, e),
                        Ok(list) => checks_table(ui, list),
                    }
                }
                if let Some((k, n, i)) = &self.page_impact
                    && *n == name
                {
                    if *k != key {
                        weak(ui, "The impact below is stale: the project changed since.");
                    }
                    match i {
                        Err(e) => error(ui, e),
                        Ok(None) => weak(ui, "No weather case shown: choose one first."),
                        Ok(Some(i)) => crate::versions::impact_ui(ui, i),
                    }
                }
                ui.add_space(4.0);
                every_object(ui, &page);
            });
    }
}

/// The heading of a branch's page.
fn page_head(ui: &mut egui::Ui, page: &BranchPage) {
    ui.label(egui::RichText::new(page.title()).strong());
    if !page.description.is_empty() {
        weak(ui, &page.description);
    }
    weak(
        ui,
        "Worked out from the branch's own changes over its bases, kept current with each \
         command; the checks and the engineering impact are worked out when asked.",
    );
    if page.uncommitted {
        weak(
            ui,
            "Its work not committed is counted here (commit before merging).",
        );
    }
}

/// The parts of a branch's page; `drawn`: whether a structure is in the
/// views here (its button shows it).
fn page_parts(
    ui: &mut egui::Ui,
    page: &BranchPage,
    drawn: &dyn Fn(&str) -> bool,
    asked: &mut Asked,
) {
    use ohl_session::branch_page::Part;
    for (part, lines) in page.parts() {
        ui.strong(part.title());
        if part == Part::Objects && !page.counts.is_empty() {
            egui::Grid::new("route-branch-counts")
                .striped(true)
                .spacing(crate::check_help::GRID_SPACING)
                .show(ui, |ui| {
                    for h in ["kind", "added", "changed", "deleted", "replaced"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for c in &page.counts {
                        ui.label(&c.kind);
                        ui.label(c.added.to_string());
                        ui.label(c.changed.to_string());
                        ui.label(c.deleted.to_string());
                        ui.label(c.replaced.to_string());
                        ui.end_row();
                    }
                });
        }
        for l in &lines {
            if l.weak {
                weak(ui, &l.text);
            } else if l.tip.is_empty() {
                ui.label(&l.text);
            } else {
                ui.label(&l.text).on_hover_text(&l.tip);
            }
        }
        if part == Part::Objects {
            // The structures changed, to show in the views.
            let structures: Vec<&str> = page
                .objects
                .iter()
                .filter(|o| {
                    o.kind == "structure" && o.how != ohl_session::branch_page::How::Deleted
                })
                .map(|o| o.id.as_str())
                .collect();
            if !structures.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Show:");
                    for id in structures.iter().take(24) {
                        if ui
                            .add_enabled(drawn(id), egui::Button::new(*id).small())
                            .on_hover_text("Selects it and brings the views to it (worked on line)")
                            .on_disabled_hover_text("Not in your working set")
                            .clicked()
                        {
                            asked.show =
                                Some(crate::selection::Selection::Structure((*id).to_owned()));
                        }
                    }
                    if structures.len() > 24 {
                        weak(ui, format!("… {} more", structures.len() - 24));
                    }
                });
            }
        }
        ui.add_space(4.0);
    }
}

/// Main's performed checks against the branch's.
fn checks_table(ui: &mut egui::Ui, list: &[CheckRow]) {
    if list.is_empty() {
        weak(ui, "No performed check on main or the branch.");
        return;
    }
    egui::Grid::new("route-branch-checks")
        .striped(true)
        .spacing(crate::check_help::GRID_SPACING)
        .show(ui, |ui| {
            for h in ["report", "check", "main", "branch", "state"] {
                ui.strong(h);
            }
            ui.end_row();
            for x in list {
                ui.label(&x.report);
                ui.label(&x.title);
                ui.label(x.main.as_deref().unwrap_or("—"));
                ui.label(x.branch.as_deref().unwrap_or("—"));
                ui.label(&x.state);
                ui.end_row();
            }
        });
}

/// Every object a branch changed, on a click.
fn every_object(ui: &mut egui::Ui, page: &BranchPage) {
    let all = page.objects.len() + page.objects_more;
    egui::CollapsingHeader::new(format!("Every object ({all})"))
        .id_salt("route-branch-every-object")
        .show(ui, |ui| {
            for o in page.objects.iter().take(SHOWN) {
                let routes = if o.routes.is_empty() {
                    "none".to_owned()
                } else {
                    o.routes
                        .iter()
                        .map(|x| route_name(x))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                ui.label(format!(
                    "{} {}: {} — {routes}",
                    o.kind,
                    o.id,
                    o.how.as_str(),
                ));
            }
            if all > SHOWN.min(page.objects.len()) {
                weak(
                    ui,
                    format!(
                        "… {} more (Save as HTML lists {})",
                        all - SHOWN.min(page.objects.len()),
                        if page.objects_more > 0 {
                            format!("the first {}", page.objects.len())
                        } else {
                            "them all".to_owned()
                        }
                    ),
                );
            }
        });
}

/// Why the merge group `group` (none: every route) of a branch rejected on
/// `rejected` is not merged.
fn rejected_in(rejected: &BTreeSet<String>, group: Option<&BTreeSet<String>>) -> Option<String> {
    let on: BTreeSet<String> = rejected
        .iter()
        .filter(|r| group.is_none_or(|g| g.contains(*r)))
        .cloned()
        .collect();
    (!on.is_empty()).then(|| {
        format!(
            "Rejected on {}: merged once that part changes, or somebody who may review the route \
             approves it (Members and rights…)",
            list(&on)
        )
    })
}

/// Where each route's approval stands; `buttons` draws what is done on a
/// route, at the end of its row.
fn approvals_grid(
    ui: &mut egui::Ui,
    list: &[ApprovalRow],
    mut buttons: impl FnMut(&mut egui::Ui, &ApprovalRow),
) {
    egui::Grid::new("route-branch-approvals")
        .striped(true)
        .spacing(crate::check_help::GRID_SPACING)
        .show(ui, |ui| {
            for h in ["route", "state", "", "what was decided"] {
                ui.strong(h);
            }
            ui.end_row();
            for a in list {
                ui.label(route_name(&a.route));
                if a.rejected.is_empty() {
                    ui.label(a.state());
                } else {
                    error(ui, a.state());
                }
                ui.horizontal(|ui| buttons(ui, a));
                ui.label(a.words());
                ui.end_row();
            }
        });
}

/// What was done on a branch, newest first.
fn acts_list(ui: &mut egui::Ui, acts: &[(&str, &str, String)]) {
    egui::CollapsingHeader::new(format!("What was done on it ({})", acts.len()))
        .id_salt("route-branch-audit")
        .default_open(true)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("route-branch-audit-scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    for (time, user, what) in acts {
                        ui.label(format!("{} {user} {what}", when(time)));
                    }
                });
        });
}

/// What *Submit again* does.
const AGAIN: &str = "Asks the reviewers to look at this route's part again, alone, with the \
                     comment typed; a reject of the part as it is stays until a reviewer approves \
                     it";

/// What *Reject the whole review* does.
const WHOLE: &str = "Rejects every route and closes the review: the branch is submitted again \
                     whole. To hold one route only, use Reject beside it";

/// The reviewers typed, one by one.
fn reviewers_of(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_owned)
        .collect()
}

fn route_combo<'a>(
    ui: &mut egui::Ui,
    id: &str,
    text: &mut String,
    routes: impl Iterator<Item = &'a String>,
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if text.is_empty() {
            "route".to_owned()
        } else {
            text.clone()
        })
        .width(110.0)
        .show_ui(ui, |ui| {
            for r in routes {
                ui.selectable_value(text, r.clone(), r.as_str());
            }
        });
}

impl RoutesPage {
    // ---------------------------------------------------------------- //
    // Members and rights (R4)
    // ---------------------------------------------------------------- //

    #[allow(clippy::too_many_arguments)]
    fn rights_part(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        s: &ohl_session::Session,
        data: &Data,
        key: (u64, i64, u64),
        can_edit: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        let Some(name) = self.branch.clone() else {
            weak(ui, "Choose a branch under Branches over routes first.");
            return;
        };
        let Some(b) = data.branches.iter().find(|b| b.name == name) else {
            self.branch = None;
            return;
        };
        let me = r.model.user_name();
        if self
            .rights
            .as_ref()
            .is_none_or(|(k, n, _)| *k != key || *n != name)
        {
            self.rights = Some((key, name.clone(), Ok(read_rights(s, &name, &me, b))));
        }
        let Some((_, _, Ok(read))) = &self.rights else {
            return;
        };
        let rec = &b.record;
        ui.label(
            egui::RichText::new(format!(
                "Branch {name}: made by {} — covers {}",
                rec.by,
                list(&rec.covered)
            ))
            .strong(),
        );
        weak(
            ui,
            "Who works on it: its maker, the project's admins and its members (a grant on it, \
             on the routes it names; capped by what its giver may edit, read at each use). A \
             designer who is none of them does not edit it; a grant on it never counts on main or \
             another branch.",
        );
        let (giver, member) = match &read.me {
            Ok(Membership::Admin) => {
                ui.label(format!(
                    "You ({me}) are an admin: you work on it and give rights on it."
                ));
                (true, true)
            }
            Ok(Membership::Maker) => {
                ui.label(format!(
                    "You ({me}) made it: you work on it and give rights on it."
                ));
                (true, true)
            }
            Ok(Membership::Member(g)) => {
                ui.label(format!(
                    "You ({me}) are a member: {}",
                    g.iter()
                        .map(|g| g.grant.describe())
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
                (false, true)
            }
            Ok(Membership::Outside) => {
                ui.label(format!(
                    "You ({me}) are no member: you see it, but do not work on it (its maker or \
                     an admin gives you a grant on it)."
                ));
                (false, false)
            }
            Err(e) => {
                error(ui, e);
                (false, false)
            }
        };
        let open = matches!(rec.state, BranchState::Open | BranchState::Stage);
        // Members.
        ui.add_space(4.0);
        ui.strong(format!("Members ({})", read.grants.len()));
        if read.grants.is_empty() {
            weak(ui, "None yet.");
        } else {
            egui::Grid::new("route-branch-members")
                .striped(true)
                .spacing(crate::check_help::GRID_SPACING)
                .show(ui, |ui| {
                    for h in ["#", "member", "may edit", "given by", ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for g in &read.grants {
                        ui.label(g.id.to_string());
                        ui.label(&g.grant.subject);
                        ui.label(g.grant.describe());
                        ui.label(format!("{} {}", g.by, when(&g.time)));
                        if ui
                            .add_enabled(
                                can_edit && (giver || g.by == me),
                                egui::Button::new("Take back"),
                            )
                            .on_hover_text("Its giver, the branch's maker or an admin")
                            .on_disabled_hover_text("Its giver, the branch's maker or an admin")
                            .clicked()
                        {
                            ops.push((
                                format!("grant {} on branch {name} taken back", g.id),
                                Op::RevokeOnBranch {
                                    name: name.clone(),
                                    id: g.id,
                                },
                            ));
                        }
                        ui.end_row();
                    }
                });
        }
        // After a widening: the grants not given on a route it covers.
        for (route, list) in &read.without {
            for g in list {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "#{} {} is not given on {} (a widening extends no grant)",
                        g.id,
                        g.grant.subject,
                        route_name(route)
                    ));
                    if ui
                        .add_enabled(can_edit && giver && open, egui::Button::new("Extend"))
                        .on_hover_text(
                            "Gives the same grant on this route too (its maker or an admin)",
                        )
                        .clicked()
                    {
                        ops.push((
                            format!("grant {} on branch {name} extended", g.id),
                            Op::ExtendBranchGrant {
                                name: name.clone(),
                                id: g.id,
                                route: route.clone(),
                            },
                        ));
                    }
                });
            }
        }
        // Give a grant.
        ui.add_enabled_ui(can_edit && giver && open, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Give");
                egui::ComboBox::from_id_salt("route-branch-give-subject")
                    .selected_text(if self.give_subject.is_empty() {
                        "user".to_owned()
                    } else {
                        self.give_subject.clone()
                    })
                    .show_ui(ui, |ui| {
                        for u in read.users.iter().filter(|u| **u != rec.by) {
                            ui.selectable_value(&mut self.give_subject, u.clone(), u.as_str());
                        }
                    });
                ui.label("edit of");
                egui::ComboBox::from_id_salt("route-branch-give-kind")
                    .selected_text(if self.give_kind.is_empty() {
                        "every kind".to_owned()
                    } else {
                        format!("{}s", self.give_kind)
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.give_kind, String::new(), "every kind");
                        for k in ["structure", "section", "jumper", "alignment_point"] {
                            ui.selectable_value(
                                &mut self.give_kind,
                                k.to_owned(),
                                format!("{}s", k.replace('_', " ")),
                            );
                        }
                    });
                ui.label("on");
                for route in &rec.covered {
                    let mut on = self.give_routes.contains(route);
                    if ui.checkbox(&mut on, route_name(route)).changed() {
                        if on {
                            self.give_routes.insert(route.clone());
                        } else {
                            self.give_routes.remove(route);
                        }
                    }
                }
                if ui
                    .add_enabled(!self.give_subject.is_empty(), egui::Button::new("Give"))
                    .on_hover_text(
                        "A grant on this branch only, on the routes ticked (none ticked: every \
                         route it covers now); capped by what you may edit yourself",
                    )
                    .on_disabled_hover_text("Choose a user first")
                    .clicked()
                {
                    let grant = Grant {
                        subject: std::mem::take(&mut self.give_subject),
                        kinds: if self.give_kind.is_empty() {
                            Vec::new()
                        } else {
                            vec![self.give_kind.clone()]
                        },
                        branch: Some(name.clone()),
                        routes: std::mem::take(&mut self.give_routes).into_iter().collect(),
                        ..Grant::default()
                    };
                    ops.push((
                        format!("{} may edit {}", grant.subject, grant.describe()),
                        Op::Grant { grant },
                    ));
                }
            });
        });
        // Review and approvals per route.
        ui.add_space(6.0);
        ui.strong("Review and approvals per route");
        weak(
            ui,
            "Into a protected main, each route the branch changed needs an approval by a \
             reviewer (never its maker nor the one merging); a later commit lapses only the \
             approvals of the routes whose part changed. An admin merges alone. A reject counts \
             for its route only: nobody merges that part until it changes, or a reviewer approves \
             it; the other routes go on.",
        );
        match &read.approvals {
            Err(e) => error(ui, e),
            Ok(list) if list.is_empty() => weak(ui, "It changed no route yet (commit first)."),
            Ok(list) => {
                let may = can_edit && read.review.is_some() && me != rec.by;
                approvals_grid(ui, list, |ui, a| {
                    let route = a.route.as_str();
                    for (word, approve) in [("Approve", true), ("Reject", false)] {
                        if ui
                            .add_enabled(may, egui::Button::new(word))
                            .on_disabled_hover_text(
                                "A named reviewer or an admin, once it is submitted; never its \
                                 maker",
                            )
                            .clicked()
                        {
                            ops.push((
                                format!(
                                    "branch {name} {} on {}",
                                    if approve { "approved" } else { "rejected" },
                                    route_name(route)
                                ),
                                Op::DecideRouteApproval {
                                    name: name.clone(),
                                    route: Some(route.to_owned()),
                                    approve,
                                    comment: self.approval_comment.trim().to_owned(),
                                    right: None,
                                },
                            ));
                        }
                    }
                    if read.review.is_some()
                        && read.again.contains(route)
                        && ui
                            .add_enabled(can_edit && member, egui::Button::new("Submit again"))
                            .on_hover_text(AGAIN)
                            .on_disabled_hover_text("Its maker, a member or an admin")
                            .clicked()
                    {
                        ops.push((
                            format!("branch {name} submitted again on {}", route_name(route)),
                            Op::SubmitRouteBranch {
                                name: name.clone(),
                                reviewers: Vec::new(),
                                note: self.approval_comment.trim().to_owned(),
                                route: Some(route.to_owned()),
                            },
                        ));
                    }
                });
            }
        }
        match &read.review {
            Some((id, reviewers)) => {
                ui.label(format!(
                    "Submitted: review #{id}, reviewers {}",
                    if reviewers.is_empty() {
                        "none named (admins)".to_owned()
                    } else {
                        reviewers.join(", ")
                    }
                ));
                ui.horizontal(|ui| {
                    ui.label("Comment");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.approval_comment).desired_width(260.0),
                    );
                    if ui
                        .add_enabled(
                            can_edit && me != rec.by,
                            egui::Button::new("Reject the whole review"),
                        )
                        .on_hover_text(WHOLE)
                        .on_disabled_hover_text("A named reviewer or an admin; never its maker")
                        .clicked()
                    {
                        ops.push((
                            format!("the whole review of branch {name} rejected"),
                            Op::DecideRouteApproval {
                                name: name.clone(),
                                route: None,
                                approve: false,
                                comment: self.approval_comment.trim().to_owned(),
                                right: None,
                            },
                        ));
                    }
                });
            }
            None => {
                ui.add_enabled_ui(can_edit && member && rec.state == BranchState::Open, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Reviewers");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.reviewers)
                                .hint_text("names, comma separated")
                                .desired_width(200.0),
                        );
                        if ui
                            .button("Submit for review")
                            .on_hover_text(
                                "Its maker, a member or an admin; its changes committed first",
                            )
                            .clicked()
                        {
                            let reviewers = reviewers_of(&self.reviewers);
                            ops.push((
                                format!("branch {name} submitted for review"),
                                Op::SubmitRouteBranch {
                                    name: name.clone(),
                                    reviewers,
                                    note: String::new(),
                                    route: None,
                                },
                            ));
                        }
                    });
                });
            }
        }
        // What was done on it.
        ui.add_space(6.0);
        let acts: Vec<(&str, &str, String)> = read
            .audit
            .iter()
            .rev()
            .map(|a| {
                (
                    a.time.as_str(),
                    a.user.as_str(),
                    if a.detail.is_empty() {
                        a.act.clone()
                    } else {
                        format!("{}: {}", a.act, a.detail)
                    },
                )
            })
            .collect();
        acts_list(ui, &acts);
    }
}

/// Branch `name`'s rights as `me` sees them.
fn read_rights(s: &ohl_session::Session, name: &str, me: &str, b: &Branch) -> RightsRead {
    let without = b
        .record
        .covered
        .iter()
        .map(|r| {
            (
                r.clone(),
                s.branch_grants_without(name, r).unwrap_or_default(),
            )
        })
        .filter(|(_, l)| !l.is_empty())
        .collect();
    let review = s
        .reviews()
        .unwrap_or_default()
        .into_iter()
        .find(|x| {
            x.branch == name
                && x.target == MAIN
                && matches!(
                    x.state,
                    ohl_session::collab::ReviewState::Open
                        | ohl_session::collab::ReviewState::Approved
                )
        })
        .map(|x| (x.id, x.reviewers));
    let states = s.route_approvals(name).map_err(|e| e.to_string());
    let again = states
        .iter()
        .flatten()
        .filter(|a| a.not_again().is_none())
        .map(|a| a.route.clone())
        .collect();
    RightsRead {
        again,
        me: s.membership(me, name).map_err(|e| e.to_string()),
        grants: s.branch_grants(Some(name)).unwrap_or_default(),
        without,
        approvals: states.map(|v| v.into_iter().map(ApprovalRow::from).collect()),
        review,
        audit: s.route_branch_audit(Some(name)).unwrap_or_default(),
        users: s
            .users()
            .unwrap_or_default()
            .into_iter()
            .map(|(u, _)| u)
            .collect(),
    }
}

/// An overlap in words.
fn overlap_text(o: &Overlap) -> String {
    match o {
        Overlap::Same((k, id)) => format!("both changed {} {id}", k.as_str().replace('_', " ")),
        Overlap::Uses { deleted, by } => format!(
            "{} {} deleted, {} {} names it",
            deleted.0.as_str().replace('_', " "),
            deleted.1,
            by.0.as_str().replace('_', " "),
            by.1
        ),
        Overlap::Near {
            ours,
            theirs,
            distance,
        } => format!("structures {ours} and {theirs} added {distance:.2} m apart"),
    }
}
