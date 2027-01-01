// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Versions › Revisions, tags and reviews: the project's version control and
//! collaboration (`ohl_session::versions`, `ohl_session::collab`). Also
//! opened by Versions › Commit (its History page, the message field ready)
//! and Versions › Changes since the last commit (its Changes page, the
//! line's last revision compared with the working state).
//!
//! - **History**: the revisions, newest first, with their branches (the
//!   project lines; Versions › History › By change…) and tags; commit the
//!   working state with a message; work on, protect and delete branches;
//!   tag, start a branch from or revert a revision (a branch made on the
//!   Routes page since R6a: one place, Versions › New branch…).
//! - **Changes**: what differs between two revisions (or a revision and
//!   the working state), field by field, and its engineering impact in the
//!   weather case shown.
//! - **Merge**: the changes of a project line, tag or revision brought
//!   into the line worked on ([`crate::merge_conflicts`], as Versions ›
//!   Bring in changes… shows it); refused with uncommitted work.
//! - **Reviews**: submit a line, approve or reject, merge approved ones
//!   (their conflicts settled in a window of their own, as a revert's).
//! - **Rights** (admins): who may edit what.
//! - **Routes** ([`crate::versions_routes`]): each route's history, tags
//!   and the snapshots; the branches over routes, made, widened, merged
//!   into the routes' mains and brought in.
//!
//! Every change is a project operation (`ohl_server::Op`): through the
//! server when joined, so the replicas follow.

use eframe::egui;
use ohl_server::Op;
use ohl_session::Role;
use ohl_session::collab::{GRANT_KINDS, Grant, GrantEntry, Review, ReviewState};
use ohl_session::impact::{Impact, ImpactOptions};
use ohl_session::revision_releases::{HeldAt, ReleaseChange, Releases, release_changes};
use ohl_session::versions::{
    Diff, Head, Ref, RefDeletion, RefKind, Revision, State, Status, diff, short,
};

use crate::app::Ready;
use crate::merge_conflicts::{Settling, Source};
use crate::model::Model;

/// The pages of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Page {
    #[default]
    History,
    Changes,
    Merge,
    Reviews,
    Rights,
    Routes,
}

impl Page {
    /// The page's section of the manual (the window's **Revisions, tags
    /// and reviews: user guide ↗** opens the section of the page shown).
    pub(crate) fn help(self) -> (&'static str, &'static str) {
        match self {
            Page::History => ("user-guide/versions", "the-history-page"),
            Page::Changes => ("user-guide/versions", "the-changes-page"),
            Page::Merge => ("user-guide/versions", "the-merge-page"),
            Page::Reviews => ("user-guide/versions", "the-reviews-page"),
            Page::Rights => ("user-guide/versions", "the-rights-page"),
            Page::Routes => ("user-guide/versions", "the-routes-page"),
        }
    }

    /// Every page, in the window's order (tests).
    #[cfg(test)]
    pub(crate) const ALL: [Page; 6] = [
        Page::History,
        Page::Changes,
        Page::Merge,
        Page::Reviews,
        Page::Rights,
        Page::Routes,
    ];
}

/// The section of the manual of the Merge a review and Revert a revision
/// windows.
pub const SETTLE_HELP: (&str, &str) = (
    "user-guide/versions",
    "merge-a-review-and-revert-a-revision",
);

/// What the window shows, read again when the project changes.
struct Snapshot {
    key: (u64, i64, u64),
    status: Result<Status, String>,
    revisions: Vec<Revision>,
    refs: Vec<Ref>,
    reviews: Vec<Review>,
    grants: Vec<GrantEntry>,
    users: Vec<String>,
}

/// The Versions window.
#[derive(Default)]
pub struct VersionsWindow {
    /// Shown.
    pub open: bool,
    page: Page,
    serial: u64,
    /// A branch to work on (asked from the list of branches).
    switch_to: Option<String>,
    /// A revision to start a branch from: its id and what it is in words
    /// (the Routes page's New branch, or in a project without route
    /// histories the New branch window, asks for the name).
    new_line_at: Option<(String, String)>,
    /// The commit message is given the keyboard (Versions › Commit).
    focus_message: bool,
    /// The Changes page compares as it is shown (Versions › Changes since
    /// the last commit).
    compare_now: bool,
    snapshot: Option<Snapshot>,
    message: String,
    new_tag: String,
    tag_note: String,
    tag_at: Option<String>,
    /// A line or tag to delete, asked again: what it drops, and whether
    /// the line has uncommitted changes (deleted with it).
    deleting: Option<Result<(RefDeletion, bool), String>>,
    from: String,
    to: String,
    changes: Option<Result<Compared, String>>,
    impact: Option<ImpactShown>,
    /// The Merge page: the project line, tag or revision typed or picked.
    pub(crate) other: String,
    /// The Merge page: the merge previewed, its conflicts as settled so
    /// far (kept when a merge is refused; dropped when it is made or
    /// another side is previewed).
    pub(crate) merge: Option<Settling>,
    merge_message: String,
    /// A review's merge or a revision's revert being settled, in a window
    /// of its own.
    pub(crate) settle: Option<Settling>,
    /// An object to select and bring the views to (Show of a conflict).
    show: Option<crate::selection::Selection>,
    review_branch: String,
    review_target: String,
    reviewers: String,
    review_note: String,
    comment: String,
    grant: Grant,
    grant_objects: String,
    grant_area: String,
    /// The Routes page (route histories, branches over routes).
    pub(crate) routes: crate::versions_routes::RoutesPage,
}

fn session(model: &Model) -> Option<&ohl_session::Session> {
    match (&model.editing, &model.viewer_session) {
        (Ok(e), _) => Some(&e.session),
        (Err(_), Some(s)) => Some(s),
        _ => None,
    }
}

pub(crate) fn weak(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text.into()).small().weak());
}

fn error(ui: &mut egui::Ui, text: &str) {
    crate::menu::error_label(ui, text);
}

fn value(v: &Option<serde_json::Value>) -> String {
    match v {
        None => "(none)".into(),
        Some(v) => {
            let t = v.to_string();
            if t.chars().count() > 60 {
                format!("{}…", t.chars().take(60).collect::<String>())
            } else {
                t
            }
        }
    }
}

fn read(model: &Model, key: (u64, i64, u64)) -> Option<Snapshot> {
    let s = session(model)?;
    let e = |e: ohl_session::SessionError| e.to_string();
    Some(Snapshot {
        key,
        status: s.status().map_err(e),
        revisions: s.revisions().unwrap_or_default(),
        refs: s.refs().unwrap_or_default(),
        reviews: s.reviews().unwrap_or_default(),
        grants: s.grants().unwrap_or_default(),
        users: s
            .users()
            .unwrap_or_default()
            .into_iter()
            .map(|(n, _)| n)
            .collect(),
    })
}

/// The window's title (the entry of the Versions menu that opens it).
pub const TITLE: &str = "Revisions, tags and reviews";

/// The most revisions listed (the newest).
const REVISIONS_SHOWN: usize = 500;

/// Versions › Revisions, tags and reviews, when open.
pub fn window(ctx: &egui::Context, r: &mut Ready) {
    // (A merge or revert being settled keeps its window when this one is
    // closed.)
    if !r.versions.open && r.versions.settle.is_none() {
        return;
    }
    let mut w = std::mem::take(&mut r.versions);
    let mut ops: Vec<(String, Op)> = Vec::new();
    if w.open {
        let mut open = true;
        crate::menu::window(TITLE)
            .id(egui::Id::new("versions-window"))
            .open(&mut open)
            .default_width(820.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = crate::check_help::ITEM_SPACING;
                w.ui(ui, r, &mut ops)
            });
        w.open = open;
    }
    // On a network: what the Routes page asks its server, sent; what it
    // answered to an act, told to the page. Nothing is waited for.
    crate::network_branches::exchange(r, &mut w.routes);
    if let Some(name) = w.switch_to.take() {
        r.switch_line(&name);
    }
    // A branch from a revision: the Routes page's New branch (its routes
    // the working set's), or without route histories asked as the working
    // tree asks: the name, then Create.
    if let Some((id, words)) = w.new_line_at.take()
        && !crate::versions_routes::open_new_branch(r, &mut w, &id)
    {
        let names: Vec<String> = w
            .snapshot
            .iter()
            .flat_map(|s| s.refs.iter().map(|x| x.name.clone()))
            .collect();
        r.lines_window = Some(crate::project_lines::LinesWindow::New {
            name: crate::editors::next_id(names.iter().map(String::as_str), "phase 0"),
            from: id.clone(),
            at: Some((id, words)),
        });
    }
    settle_window(ctx, r, &mut w, &mut ops);
    if let Some(target) = w.show.take() {
        r.go_to(target);
    }
    if !ops.is_empty() {
        // Library files changed by a checkout or merge: the project is
        // opened again to read them (local projects).
        let libraries = |m: &Model| {
            session(m)
                .and_then(|s| s.working_state().ok())
                .map(|s| s.libraries)
        };
        let before = libraries(&r.model);
        for (what, op) in ops {
            let settled = match &op {
                Op::Merge { .. } => Some(true),
                Op::Revert { .. } | Op::MergeReview { .. } => Some(false),
                _ => None,
            };
            let route_settled = matches!(
                op,
                Op::MergeRouteBranch { .. } | Op::BringInRouteBranch { .. }
            );
            r.project_op(&what, op);
            // A merge made: its choices are done with. Refused: they are
            // kept, and the window says why.
            let refused = r.status.as_ref().filter(|s| s.1).map(|s| s.0.clone());
            if route_settled {
                w.routes.settled(refused);
                continue;
            }
            let slot = match settled {
                Some(true) => &mut w.merge,
                Some(false) => &mut w.settle,
                None => continue,
            };
            match (refused, slot.as_mut()) {
                (Some(why), Some(st)) => st.refused(why),
                _ => *slot = None,
            }
        }
        if r.model.remote.is_none() && libraries(&r.model) != before {
            r.reopen = true;
        }
        w.serial += 1;
        w.changes = None;
        w.impact = None;
        w.deleting = None;
    }
    r.versions = w;
}

/// A review's merge or a revision's revert being settled: what it does,
/// its conflicts, what it changes; applied only from here (a revert is
/// asked so before it is made). Closing with choices made is asked again.
fn settle_window(
    ctx: &egui::Context,
    r: &Ready,
    w: &mut VersionsWindow,
    ops: &mut Vec<(String, Op)>,
) {
    let Some(mut st) = w.settle.take() else {
        return;
    };
    let Some(current) = session(&r.model).map(|s| s.current_line().to_owned()) else {
        return;
    };
    let can_edit = r.model.can_edit().is_ok();
    let title = match &st.source {
        Source::Revert { .. } => "Revert a revision",
        _ => "Merge a review",
    };
    let (mut open, mut close) = (true, false);
    crate::menu::window(title)
        .id(egui::Id::new("versions-settle-window"))
        .open(&mut open)
        .collapsible(false)
        .default_width(640.0)
        .show(ctx, |ui| {
            crate::help::guide_button(ui, title, SETTLE_HELP);
            let mut resp = crate::merge_conflicts::panel(ui, r, &mut st);
            if resp.commit_first {
                w.open_commit();
            }
            if resp.show.is_some() {
                w.show = resp.show.take();
            }
            if st.asking {
                close = crate::merge_conflicts::close_question(ui, &mut st);
                return;
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        can_edit && resp.is_ready(),
                        egui::Button::new(st.source.apply_label()),
                    )
                    .on_hover_text(st.source.apply_hover())
                    .on_disabled_hover_text(if can_edit {
                        resp.why_not()
                    } else {
                        "Read-only"
                    })
                    .clicked()
                {
                    st.error = None;
                    ops.push(st.source.op(&current, &st.choices, None));
                }
                if ui
                    .button("Cancel")
                    .on_hover_text("Nothing is changed")
                    .clicked()
                {
                    close = st.close();
                }
            });
        });
    if !open && !close {
        close = st.close();
    }
    if !close {
        w.settle = Some(st);
    }
}

impl VersionsWindow {
    /// Shows page `page` (the Versions menu's entries).
    pub(crate) fn show_page(&mut self, page: Page) {
        self.open = true;
        self.page = page;
    }

    /// The page shown (tests).
    #[cfg(test)]
    pub(crate) fn page(&self) -> Page {
        self.page
    }

    /// Shows the Routes page's part `part` (the Versions menu's entries;
    /// O17 R6a).
    pub(crate) fn show_routes(&mut self, part: crate::versions_routes::Part) {
        self.show_page(Page::Routes);
        self.routes.part = part;
    }

    /// Versions › Commit: the History page, the message field ready.
    pub fn open_commit(&mut self) {
        self.open = true;
        self.page = Page::History;
        self.focus_message = true;
    }

    /// The Routes page with branch `name` chosen (asked for again: it may
    /// be newer than what is shown).
    pub(crate) fn open_branch(&mut self, name: &str) {
        self.open = true;
        self.page = Page::Routes;
        self.routes.show_branch(name, false);
        self.routes.ask_again();
    }

    /// Versions › Changes since the last commit: the Changes page, the
    /// line's last revision compared with its working state.
    pub fn open_changes(&mut self) {
        self.open = true;
        self.page = Page::Changes;
        self.from.clear();
        self.to.clear();
        self.changes = None;
        self.impact = None;
        self.compare_now = true;
    }

    fn ui(&mut self, ui: &mut egui::Ui, r: &Ready, ops: &mut Vec<(String, Op)>) {
        let Some(s) = session(&r.model) else {
            ui.label("Version control needs a project file (.ohl).");
            return;
        };
        let key = (r.model.line_version, s.last_seq().unwrap_or(0), self.serial);
        if self.snapshot.as_ref().is_none_or(|x| x.key != key) {
            self.snapshot = read(&r.model, key);
        }
        let Some(snap) = self.snapshot.take() else {
            return;
        };
        let can_edit = r.model.can_edit().is_ok();
        let admin = r.model.my_role() == Some(Role::Admin) && can_edit;
        crate::help::guide_button(ui, TITLE, self.page.help());
        ui.horizontal(|ui| {
            match &snap.status {
                Ok(st) => {
                    let head = match &st.head {
                        Head::Branch(b) => format!(
                            "On branch {b}{}",
                            st.revision
                                .as_deref()
                                .map(|r| format!(" at {}", short(r)))
                                .unwrap_or_else(|| " (no revision yet)".into())
                        ),
                        Head::Detached(id) => {
                            format!("Revision {} checked out (no commits here)", short(id))
                        }
                    };
                    ui.strong(head);
                    if st.is_clean() {
                        ui.label("— nothing to commit");
                    } else {
                        ui.label(format!("— uncommitted: {}", st.summary()));
                    }
                }
                Err(e) => error(ui, e),
            }
            if ui.small_button("Refresh").clicked() {
                self.serial += 1;
                if self.page == Page::Routes {
                    self.routes.ask_again();
                }
            }
        });
        ui.horizontal(|ui| {
            for (p, name) in [
                (Page::History, "History"),
                (Page::Changes, "Changes"),
                (Page::Merge, "Merge"),
                (Page::Reviews, "Reviews"),
                (Page::Rights, "Rights"),
                (Page::Routes, "Routes"),
            ] {
                ui.selectable_value(&mut self.page, p, name);
            }
        });
        ui.separator();
        match self.page {
            Page::History => self.history(ui, s, &snap, can_edit, admin, ops),
            Page::Changes => self.changes_page(ui, r, &snap),
            Page::Merge => self.merge_page(ui, r, &snap, can_edit, ops),
            Page::Reviews => self.reviews_page(ui, &r.model, &snap, can_edit, ops),
            Page::Rights => self.rights_page(ui, &snap, admin, ops),
            Page::Routes => {
                let asked = self.routes.ui(ui, r, key, can_edit, admin, ops);
                if let Some(line) = asked.switch_to {
                    self.switch_to = Some(line);
                }
                if asked.commit_first {
                    self.open_commit();
                }
                if asked.show.is_some() {
                    self.show = asked.show;
                }
            }
        }
        self.snapshot = Some(snap);
    }

    fn history(
        &mut self,
        ui: &mut egui::Ui,
        s: &ohl_session::Session,
        snap: &Snapshot,
        can_edit: bool,
        admin: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        let (head, head_rev) = match &snap.status {
            Ok(st) => (Some(st.head.clone()), st.revision.clone()),
            Err(_) => (None, None),
        };
        self.commit_row(ui, can_edit, ops);
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Branches and tags").strong());
        egui::Grid::new("version-refs")
            .striped(true)
            .spacing([10.0, 3.0])
            .show(ui, |ui| {
                for x in &snap.refs {
                    let current = head == Some(Head::Branch(x.name.clone()));
                    self.ref_row(ui, s, x, current, can_edit, admin, ops);
                    ui.end_row();
                }
            });
        self.deleting_ui(ui, ops);
        self.tag_ui(ui, ops);
        ui.add_space(4.0);
        let all = snap.revisions.len();
        ui.label(
            egui::RichText::new(if all > REVISIONS_SHOWN {
                format!("Revisions ({all}; the newest {REVISIONS_SHOWN} shown)")
            } else {
                format!("Revisions ({all})")
            })
            .strong(),
        );
        if snap.revisions.is_empty() {
            weak(ui, "No revision yet: commit the working state.");
        }
        crate::check_help::list(
            ui,
            "versions-revisions",
            360.0,
            egui::ScrollArea::vertical().id_salt("revisions"),
            |ui| {
                egui::Grid::new("version-revisions")
                    .striped(true)
                    .spacing(crate::check_help::GRID_SPACING)
                    .show(ui, |ui| {
                        for rev in snap.revisions.iter().take(REVISIONS_SHOWN) {
                            let here = head_rev.as_deref() == Some(rev.id.as_str());
                            self.revision_row(ui, snap, rev, here, can_edit);
                            ui.end_row();
                        }
                    });
            },
        );
    }

    /// The commit message and Commit.
    fn commit_row(&mut self, ui: &mut egui::Ui, can_edit: bool, ops: &mut Vec<(String, Op)>) {
        ui.add_enabled_ui(can_edit, |ui| {
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.message)
                        .hint_text("Why: raised T12 by 3 m for the road crossing")
                        .desired_width(420.0),
                );
                if std::mem::take(&mut self.focus_message) {
                    field.request_focus();
                }
                if ui
                    .add_enabled(!self.message.trim().is_empty(), egui::Button::new("Commit"))
                    .on_hover_text("Record the line and its libraries as a revision of this branch")
                    .on_disabled_hover_text("Say first what changed and why (the message)")
                    .clicked()
                {
                    let message = std::mem::take(&mut self.message);
                    ops.push((format!("committed \"{message}\""), Op::Commit { message }));
                }
            });
        });
    }

    /// A project line or tag: what it is at; work on it, protect it,
    /// delete it.
    #[allow(clippy::too_many_arguments)]
    fn ref_row(
        &mut self,
        ui: &mut egui::Ui,
        s: &ohl_session::Session,
        x: &Ref,
        current: bool,
        can_edit: bool,
        admin: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        let kind = match x.kind {
            RefKind::Branch => "branch",
            RefKind::Tag => "tag",
        };
        let name = if current {
            egui::RichText::new(format!("{} (current)", x.name)).strong()
        } else {
            egui::RichText::new(&x.name)
        };
        ui.label(kind);
        ui.label(name);
        ui.label(x.revision.as_deref().map(short).unwrap_or("no revision"));
        ui.label(if x.protected { "protected" } else { "" });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(can_edit, |ui| {
                if !current
                    && x.kind == RefKind::Branch
                    && ui
                        .small_button("Work on it")
                        .on_hover_text(
                            "Your edits go to this branch from now on (nothing \
                             changes; also Versions › Working on…)",
                        )
                        .clicked()
                {
                    self.switch_to = Some(x.name.clone());
                }
                if x.kind == RefKind::Branch && admin {
                    let mut p = x.protected;
                    if ui
                        .checkbox(&mut p, "protect")
                        .on_hover_text("Changed only by admins or approved reviews")
                        .changed()
                    {
                        ops.push((
                            format!("branch {} protection", x.name),
                            Op::ProtectBranch {
                                name: x.name.clone(),
                                protected: p,
                            },
                        ));
                    }
                }
                if !current
                    && ui
                        .small_button("Delete…")
                        .on_hover_text(
                            "Asked again, with what is dropped: its uncommitted \
                             changes, its open reviews (its revisions stay)",
                        )
                        .clicked()
                {
                    self.deleting = Some(deletion(s, &x.name));
                }
            });
        });
        ui.label(&x.note);
    }

    /// The question asked before a line or tag is deleted.
    fn deleting_ui(&mut self, ui: &mut egui::Ui, ops: &mut Vec<(String, Op)>) {
        if let Some(d) = &self.deleting {
            let mut close = false;
            ui.group(|ui| match d {
                Ok((d, uncommitted)) => {
                    ui.label(deletion_text(d, *uncommitted));
                    weak(
                        ui,
                        "The revisions stay in the project: a line or tag made at the revision \
                         listed brings it back. Not undone with ⌘Z.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            ops.push((
                                format!("{} deleted", d.name),
                                Op::DeleteRef {
                                    name: d.name.clone(),
                                    confirm: true,
                                },
                            ));
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                Err(e) => {
                    error(ui, e);
                    close = ui.button("Close").clicked();
                }
            });
            if close {
                self.deleting = None;
            }
        }
    }

    /// The tag being made at a revision: its name and note.
    fn tag_ui(&mut self, ui: &mut egui::Ui, ops: &mut Vec<(String, Op)>) {
        if let Some(at) = self.tag_at.clone() {
            ui.group(|ui| {
                ui.label(format!("Tag revision {}", short(&at)));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_tag)
                            .hint_text("IFC rev B")
                            .desired_width(160.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.tag_note)
                            .hint_text("note: issued for construction")
                            .desired_width(240.0),
                    );
                    if ui
                        .add_enabled(!self.new_tag.trim().is_empty(), egui::Button::new("Tag"))
                        .clicked()
                    {
                        let name = std::mem::take(&mut self.new_tag);
                        ops.push((
                            format!("tag {name} made"),
                            Op::Tag {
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
    }

    /// A revision: what it is, its lines and tags; compare, tag, start a
    /// line from it, revert it (`here`: the line worked on is at it).
    fn revision_row(
        &mut self,
        ui: &mut egui::Ui,
        snap: &Snapshot,
        rev: &Revision,
        here: bool,
        can_edit: bool,
    ) {
        let labels: Vec<String> = snap
            .refs
            .iter()
            .filter(|x| x.revision.as_deref() == Some(rev.id.as_str()))
            .map(|x| match x.kind {
                RefKind::Branch => x.name.clone(),
                RefKind::Tag => format!("tag: {}", x.name),
            })
            .collect();
        let mark = if rev.parents.len() > 1 { "◎" } else { "○" };
        ui.label(if here {
            egui::RichText::new(mark).strong()
        } else {
            egui::RichText::new(mark).weak()
        })
        .on_hover_text(if rev.parents.is_empty() {
            "○ first revision".to_owned()
        } else {
            format!(
                "{}: {}",
                if rev.parents.len() > 1 {
                    "◎ a merge, of"
                } else {
                    "○ a revision, after"
                },
                rev.parents
                    .iter()
                    .map(|p| short(p))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        });
        ui.monospace(rev.short());
        ui.label(labels.join(", "));
        ui.label(rev.time.get(..16).unwrap_or(&rev.time).replace('T', " "));
        ui.label(&rev.author);
        ui.label(&rev.message);
        ui.horizontal(|ui| {
            if ui
                .small_button("Diff")
                .on_hover_text("What it changed (against its first parent)")
                .clicked()
            {
                self.from = rev.parents.first().cloned().unwrap_or_default();
                self.to = rev.id.clone();
                self.page = Page::Changes;
                self.changes = None;
                self.impact = None;
            }
            ui.add_enabled_ui(can_edit, |ui| {
                if ui.small_button("Tag…").clicked() {
                    self.tag_at = Some(rev.id.clone());
                }
                if !here
                    && ui
                        .small_button("New branch from it…")
                        .on_hover_text(
                            "A branch starting from this revision: over the routes \
                             ticked on the Routes page (your working set's at first; \
                             Versions › New branch…), or covering every route in a \
                             project without route histories; you choose it in \
                             Versions › Working on…",
                        )
                        .clicked()
                {
                    self.new_line_at = Some((
                        rev.id.clone(),
                        format!(
                            "revision {} of {} — {}",
                            rev.short(),
                            rev.time.get(..10).unwrap_or(&rev.time),
                            rev.message
                        ),
                    ));
                }
                if !rev.parents.is_empty()
                    && ui
                        .small_button("Revert…")
                        .on_hover_text(
                            "A new revision undoing its changes on the line \
                             you work on: what it would change is shown \
                             first, with the conflicts to settle where the \
                             same objects were changed again since",
                        )
                        .clicked()
                {
                    self.settle = Some(Settling::new(Source::Revert {
                        revision: rev.id.clone(),
                    }));
                }
            });
        });
    }

    fn changes_page(&mut self, ui: &mut egui::Ui, r: &Ready, snap: &Snapshot) {
        let model = &r.model;
        let Some(s) = session(model) else {
            return;
        };
        weak(
            ui,
            "Compare two revisions (a branch, tag or revision id). \"From\" empty: the last \
             commit of the branch you work on; \"To\" empty: its working state.",
        );
        ui.horizontal(|ui| {
            ui.label("From");
            ref_combo(ui, "diff-from", &mut self.from, snap, "HEAD");
            ui.label("To");
            ref_combo(ui, "diff-to", &mut self.to, snap, "working state");
            if ui.button("Compare").clicked() || std::mem::take(&mut self.compare_now) {
                self.impact = None;
                self.changes = Some(compare(s, &self.from, &self.to));
            }
        });
        let Some(changes) = &self.changes else {
            return;
        };
        let c = match changes {
            Ok(c) => c,
            Err(e) => {
                error(ui, e);
                return;
            }
        };
        let d = &c.diff;
        let mut summary = format!("{}: {}", c.title, d.summary());
        if !c.releases.is_empty() {
            let n = c.releases.len();
            summary.push_str(&format!("; {n} library entry(ies) routes read otherwise"));
        }
        ui.label(egui::RichText::new(summary).strong());
        for why in &c.said {
            weak(ui, why);
        }
        // (Of the points as they are now, the same for both sides.)
        for (k, n) in crate::check_ground::files_missing(&r.model)
            .iter()
            .enumerate()
        {
            crate::check_help::told_here(ui, ("compared-without", k), n);
        }
        crate::check_help::list(
            ui,
            "versions-diff",
            300.0,
            egui::ScrollArea::vertical().id_salt("diff"),
            |ui| {
                for o in &d.objects {
                    let head = format!("{} {} {}", o.change.as_str(), o.kind.as_str(), o.id);
                    if o.fields.is_empty() {
                        ui.label(head);
                        continue;
                    }
                    egui::CollapsingHeader::new(head)
                        .id_salt(("diff", o.kind.as_str(), &o.id))
                        .show(ui, |ui| {
                            for f in &o.fields {
                                ui.label(format!(
                                    "{}: {} ➡ {}",
                                    f.path,
                                    value(&f.before),
                                    value(&f.after)
                                ));
                            }
                        });
                }
                for l in &d.libraries {
                    ui.label(format!(
                        "{} library file {}/{} ({} lines out, {} in)",
                        l.change.as_str(),
                        l.kind,
                        l.name,
                        l.lines.0,
                        l.lines.1
                    ));
                }
                for x in &c.releases {
                    ui.label(x.to_string());
                }
            },
        );
        let case = model.cases.get(r.case).map(|c| c.case.clone());
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !(d.is_empty() && c.releases.is_empty())
                        && case.is_some()
                        && r.model.ground_waits().is_none(),
                    egui::Button::new("Engineering impact"),
                )
                .on_hover_text("Solve the sections touched on both sides in the weather case shown")
                .clicked()
            {
                let [a, b] = &c.states;
                self.impact = impact_between(r, [a, b], [&c.held[0], &c.held[1]], d);
            }
            if let Some(c) = &case {
                weak(ui, format!("in \"{}\"", c.name));
            }
        });
        if let Some(impact) = &self.impact {
            impact_ui(ui, impact);
        }
    }

    /// The Merge page: the changes of a project line, tag or revision
    /// brought into the line worked on. What Versions › This branch › Bring in changes…
    /// does for a line as it is now, for anything that has a revision —
    /// without recording uncommitted work first (it is refused).
    fn merge_page(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        snap: &Snapshot,
        can_edit: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        let Some(current) = session(&r.model).map(|s| s.current_line().to_owned()) else {
            return;
        };
        weak(
            ui,
            format!(
                "Brings the changes of a branch, a tag or a revision into the branch you \
                 work on ({current}): changes to different objects combine by themselves; where \
                 both changed the same object, choose which to keep. Uncommitted work is not \
                 recorded for you here (Versions › This branch › Bring in changes… does that, for a project \
                 line as it is now)."
            ),
        );
        // Said before anything is previewed: a merge is refused with
        // uncommitted work.
        if self.merge.is_none()
            && let Ok(st) = &snap.status
            && !st.changes.is_empty()
        {
            let refusal = crate::merge_conflicts::Refusal {
                text: format!(
                    "{current} has uncommitted changes ({}): commit them first.",
                    st.changes.summary()
                ),
                commit_here: true,
            };
            if crate::merge_conflicts::refusal_ui(ui, &refusal) {
                self.open_commit();
            }
        }
        ui.horizontal(|ui| {
            ui.label("Changes of");
            ref_combo(
                ui,
                "merge-other",
                &mut self.other,
                snap,
                "branch, tag or revision",
            );
            let other = self.other.trim();
            if ui
                .add_enabled(!other.is_empty(), egui::Button::new("Preview"))
                .on_hover_text(
                    "Works out what bringing it in would change and where both changed the same \
                     object; nothing is changed. What was settled for another line, tag or \
                     revision is dropped",
                )
                .on_disabled_hover_text("Name a branch, a tag or a revision first")
                .clicked()
            {
                let source = Source::Merge {
                    other: other.to_owned(),
                };
                // Another side: the choices made for the one before are
                // not its. The same again: they are kept.
                match &mut self.merge {
                    Some(st) => st.set_source(source),
                    None => self.merge = Some(Settling::new(source)),
                }
            }
        });
        let Some(st) = &mut self.merge else {
            return;
        };
        ui.separator();
        let mut resp = crate::merge_conflicts::panel(ui, r, st);
        if resp.show.is_some() {
            self.show = resp.show.take();
        }
        ui.add_enabled_ui(can_edit, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.merge_message)
                        .hint_text("message (default: Merge … into …)")
                        .desired_width(320.0),
                )
                .on_hover_text("The message of the merge revision, in the history");
                if ui
                    .add_enabled(resp.is_ready(), egui::Button::new(st.source.apply_label()))
                    .on_hover_text(st.source.apply_hover())
                    .on_disabled_hover_text(resp.why_not())
                    .clicked()
                {
                    st.error = None;
                    let message = self.merge_message.trim();
                    ops.push(st.source.op(
                        &current,
                        &st.choices,
                        (!message.is_empty()).then(|| message.to_owned()),
                    ));
                }
            });
        });
        if resp.commit_first {
            self.open_commit();
        }
    }

    fn reviews_page(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        snap: &Snapshot,
        can_edit: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        let me = model
            .editing
            .as_ref()
            .map(|e| e.user.clone())
            .unwrap_or_default();
        let admin = model.my_role() == Some(Role::Admin);
        ui.add_enabled_ui(can_edit, |ui| {
            ui.horizontal(|ui| {
                ui.label("Submit");
                ref_combo(ui, "review-branch", &mut self.review_branch, snap, "line");
                ui.label("into");
                if self.review_target.is_empty() {
                    self.review_target = ohl_session::versions::MAIN.into();
                }
                ref_combo(ui, "review-target", &mut self.review_target, snap, "main");
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.reviewers)
                        .hint_text(format!(
                            "reviewers, comma-separated ({})",
                            snap.users.join(", ")
                        ))
                        .desired_width(300.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.review_note)
                        .hint_text("what to look at")
                        .desired_width(220.0),
                );
                if ui
                    .add_enabled(
                        !self.review_branch.trim().is_empty(),
                        egui::Button::new("Submit"),
                    )
                    .clicked()
                {
                    let reviewers = self
                        .reviewers
                        .split(',')
                        .map(|x| x.trim().to_owned())
                        .filter(|x| !x.is_empty())
                        .collect();
                    ops.push((
                        format!("{} submitted for review", self.review_branch),
                        Op::SubmitReview {
                            branch: self.review_branch.clone(),
                            target: self.review_target.clone(),
                            reviewers,
                            note: std::mem::take(&mut self.review_note),
                        },
                    ));
                }
            });
        });
        ui.separator();
        if snap.reviews.is_empty() {
            weak(ui, "No review yet.");
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.comment)
                .hint_text("comment for approve / reject")
                .desired_width(420.0),
        );
        crate::check_help::list(
            ui,
            "versions-reviews",
            360.0,
            egui::ScrollArea::vertical().id_salt("reviews"),
            |ui| {
                for rv in &snap.reviews {
                    ui.group(|ui| self.review_card(ui, rv, &me, admin, can_edit, ops));
                }
            },
        );
    }

    /// One review: what it asks, its notes; approve or reject (its
    /// reviewers), merge once approved (its conflicts settled in a window
    /// of their own).
    fn review_card(
        &mut self,
        ui: &mut egui::Ui,
        rv: &Review,
        me: &str,
        admin: bool,
        can_edit: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        ui.label(
            egui::RichText::new(format!(
                "#{} {} ➡ {} ({}) — {}",
                rv.id,
                rv.branch,
                rv.target,
                short(&rv.revision),
                rv.state.as_str()
            ))
            .strong(),
        );
        weak(
            ui,
            format!(
                "by {} {}; reviewers: {}",
                rv.author,
                rv.time.get(..16).unwrap_or(&rv.time).replace('T', " "),
                if rv.reviewers.is_empty() {
                    "admins".to_owned()
                } else {
                    rv.reviewers.join(", ")
                }
            ),
        );
        if !rv.note.is_empty() {
            ui.label(&rv.note);
        }
        for n in &rv.notes {
            ui.label(format!("{} {}: {}", n.user, n.verdict, n.comment));
        }
        let reviewer = rv.author != me && (admin || rv.reviewers.iter().any(|r| r == me));
        // The author merges too, once somebody else approved.
        ui.add_enabled_ui(can_edit && (reviewer || rv.author == me), |ui| {
            ui.horizontal(|ui| {
                if rv.state == ReviewState::Open && reviewer {
                    for (approve, label) in [(true, "Approve"), (false, "Reject")] {
                        if ui.button(label).clicked() {
                            ops.push((
                                format!(
                                    "review #{} {}",
                                    rv.id,
                                    if approve { "approved" } else { "rejected" }
                                ),
                                Op::DecideReview {
                                    id: rv.id,
                                    approve,
                                    comment: std::mem::take(&mut self.comment),
                                },
                            ));
                        }
                    }
                }
                if rv.state == ReviewState::Approved
                    && ui
                        .button("Merge…")
                        .on_hover_text(format!(
                            "Into {}, whichever line you work on: what the merge would change \
                             is shown first, with the conflicts to settle where both lines \
                             changed the same object",
                            rv.target
                        ))
                        .clicked()
                {
                    self.settle = Some(Settling::new(Source::Review { id: rv.id }));
                }
            });
        });
    }

    fn rights_page(
        &mut self,
        ui: &mut egui::Ui,
        snap: &Snapshot,
        admin: bool,
        ops: &mut Vec<(String, Op)>,
    ) {
        weak(
            ui,
            "Users without grants edit what their role allows. A user (or role) with grants edits only what one of them covers; admins are never limited.",
        );
        egui::Grid::new("grants")
            .striped(true)
            .spacing([10.0, 3.0])
            .show(ui, |ui| {
                for g in &snap.grants {
                    ui.label(g.id.to_string());
                    ui.label(&g.grant.subject);
                    ui.label(g.grant.describe());
                    ui.label(&g.grant.note);
                    if ui
                        .add_enabled(admin, egui::Button::new("Revoke").small())
                        .clicked()
                    {
                        ops.push((format!("grant {} revoked", g.id), Op::Revoke { id: g.id }));
                    }
                    ui.end_row();
                }
            });
        if !admin {
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Who");
            egui::ComboBox::from_id_salt("grant-subject")
                .selected_text(if self.grant.subject.is_empty() {
                    "user or role".to_owned()
                } else {
                    self.grant.subject.clone()
                })
                .show_ui(ui, |ui| {
                    for u in &snap.users {
                        ui.selectable_value(&mut self.grant.subject, u.clone(), u);
                    }
                    for role in ["viewer", "designer"] {
                        let s = format!("role:{role}");
                        ui.selectable_value(&mut self.grant.subject, s.clone(), s);
                    }
                });
            ui.label("kinds");
            for k in GRANT_KINDS {
                let mut on = self.grant.kinds.iter().any(|x| x == k);
                if ui.checkbox(&mut on, k).changed() {
                    self.grant.kinds.retain(|x| x != k);
                    if on {
                        self.grant.kinds.push(k.to_owned());
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.grant_objects)
                    .hint_text("objects: T12, structure:T13 (empty: any)")
                    .desired_width(260.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.grant_area)
                    .hint_text("area X,Y; X,Y; X,Y (empty: anywhere)")
                    .desired_width(260.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.grant.note)
                    .hint_text("note")
                    .desired_width(140.0),
            );
        });
        let area = parse_area(&self.grant_area);
        if let Err(e) = &area {
            error(ui, e);
        }
        if ui
            .add_enabled(
                !self.grant.subject.is_empty() && area.is_ok(),
                egui::Button::new("Grant"),
            )
            .clicked()
        {
            let mut grant = self.grant.clone();
            grant.objects = self
                .grant_objects
                .split(',')
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect();
            grant.area = area.ok().flatten();
            ops.push((
                format!("{} may edit {}", grant.subject, grant.describe()),
                Op::Grant { grant },
            ));
            self.grant = Grant::default();
            self.grant_objects.clear();
            self.grant_area.clear();
        }
    }
}

/// What deleting line or tag `name` drops, and whether the line has
/// uncommitted changes.
fn deletion(s: &ohl_session::Session, name: &str) -> Result<(RefDeletion, bool), String> {
    let d = s.ref_deletion(name).map_err(|e| e.to_string())?;
    let uncommitted =
        d.kind == RefKind::Branch && s.is_line(name) && s.has_uncommitted(name).unwrap_or(false);
    Ok((d, uncommitted))
}

/// The question asked before a line or tag is deleted: what goes with it.
fn deletion_text(d: &RefDeletion, uncommitted: bool) -> String {
    let at = d.revision.as_deref().map(short).unwrap_or("no revision");
    let mut out = match d.kind {
        RefKind::Branch => format!("Delete branch \"{}\" (at {at})?", d.name),
        RefKind::Tag => format!("Delete tag \"{}\" (at {at})?", d.name),
    };
    if d.kind == RefKind::Branch {
        out.push_str(if uncommitted {
            " It has uncommitted changes: they are deleted with it (commit them on that line \
             first to keep them)."
        } else {
            " It has no uncommitted changes."
        });
    }
    if d.only_here > 0 {
        out.push_str(&format!(
            " {} revision(s) only on it stay in the file, reachable by id.",
            d.only_here
        ));
    }
    if !d.reviews.is_empty() {
        let ids: Vec<String> = d.reviews.iter().map(|r| format!("#{r}")).collect();
        out.push_str(&format!(" Open reviews closed: {}.", ids.join(", ")));
    }
    out
}

/// A text field with a menu of the branches and tags.
fn ref_combo(ui: &mut egui::Ui, id: &str, text: &mut String, snap: &Snapshot, hint: &str) {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(160.0),
    );
    egui::ComboBox::from_id_salt(id)
        .selected_text("")
        .width(24.0)
        .show_ui(ui, |ui| {
            for x in &snap.refs {
                if x.revision.is_some() {
                    ui.selectable_value(text, x.name.clone(), &x.name);
                }
            }
        });
}

/// Two states compared.
struct Compared {
    title: String,
    /// Their differences.
    diff: Diff,
    states: [State; 2],
    /// The library releases of their own that the routes held on each side.
    held: [Releases; 2],
    /// What the routes read otherwise through them.
    releases: Vec<ReleaseChange>,
    /// Of a side that does not keep them.
    said: Vec<String>,
}

/// The states compared and their differences.
fn compare(s: &ohl_session::Session, from: &str, to: &str) -> Result<Compared, String> {
    let e = |e: ohl_session::SessionError| e.to_string();
    let from = if from.trim().is_empty() {
        "HEAD"
    } else {
        from.trim()
    };
    let a_id = s.resolve_revision(from).map_err(e)?;
    let a = s.revision_state(&a_id).map_err(e)?;
    let (b_name, b) = if to.trim().is_empty() {
        ("working state".to_owned(), s.working_state().map_err(e)?)
    } else {
        let id = s.resolve_revision(to).map_err(e)?;
        (short(&id).to_owned(), s.revision_state(&id).map_err(e)?)
    };
    let to_side = match to.trim() {
        "" => HeldAt::Working,
        to => HeldAt::Revision(to),
    };
    let held = [
        s.releases_held(HeldAt::Revision(&a_id)).map_err(e)?,
        s.releases_held(to_side).map_err(e)?,
    ];
    let said = ([short(&a_id), &b_name].iter().zip(&held))
        .filter(|(_, h)| h.now && !h.entries.is_empty())
        .map(|(name, _)| format!("{name} {}", ohl_session::libraries::RELEASES_NOW))
        .collect();
    Ok(Compared {
        title: format!("{} ➡ {b_name}", short(&a_id)),
        diff: diff(&a, &b),
        releases: release_changes([&a, &b], [&held[0], &held[1]]),
        states: [a, b],
        held,
        said,
    })
}

/// An engineering impact with the ground its clearances were measured to, as
/// it was then.
pub(crate) struct ImpactShown {
    impact: Impact,
    /// The lines naming the ground, with what is not on the safe side of it
    /// ([`crate::check_ground`]).
    ground: Vec<String>,
}

/// The engineering impact of going from state `a` to state `b` (their
/// differences `d`) in the weather case shown: the sections touched solved
/// on both sides (at most 200, 10 s). `None`: no weather case is shown. `held`:
/// the library releases of their own that the routes hold on each side.
pub(crate) fn impact_between(
    r: &Ready,
    [a, b]: [&State; 2],
    held: [&Releases; 2],
    d: &Diff,
) -> Option<ImpactShown> {
    let model = &r.model;
    // (Its buttons are grey meanwhile.)
    if model.ground_waits().is_some() {
        return None;
    }
    let case = &model.cases.get(r.case)?.case;
    let cases: Vec<_> = model.cases.iter().map(|c| c.case.clone()).collect();
    let terrain = model.ground_for_checks();
    let ground = |x: f64, y: f64| terrain.as_ref().and_then(|t| t.height(x, y));
    let g: Option<ohl_session::impact::Ground<'_>> = match &terrain {
        Some(_) => Some(&ground),
        None => None,
    };
    // (Refused where a piece of the ground could not be made: no section
    // shown, the reason said.)
    let watch = crate::job::GroundWatch::begin();
    let mut impact = ohl_session::impact::engineering_impact(
        a,
        b,
        d,
        &ImpactOptions {
            case,
            cases: &cases,
            fallback_cables: Some(&model.library),
            route_entries: held.map(|h| &h.entries[..]),
            ground: g,
            max_sections: 200,
            time_limit: std::time::Duration::from_secs(10),
        },
    );
    if let Some(why) = watch.failed() {
        impact.skipped += impact.sections.len();
        impact.sections.clear();
        impact.stopped = Some(why);
    }
    let ground = crate::check_ground::of_impact(model);
    Some(ImpactShown { impact, ground })
}

pub(crate) fn impact_ui(ui: &mut egui::Ui, shown: &ImpactShown) {
    let impact = &shown.impact;
    for (k, n) in shown.ground.iter().enumerate() {
        match ohl_document::is_warning(n) {
            true => crate::check_help::told_here(ui, ("impact-ground", k), n),
            false => weak(ui, n),
        }
    }
    egui::Grid::new("impact")
        .striped(true)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            for h in [
                "section",
                "max sag, m",
                "max tension, kN",
                "min clearance, m",
                "",
            ] {
                ui.strong(h);
            }
            ui.end_row();
            let pair = |x: Option<f64>, y: Option<f64>, k: f64| {
                let f = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{:.2}", v * k));
                match (x, y) {
                    (Some(a), Some(b)) => format!("{} ➡ {} ({:+.2})", f(x), f(y), (b - a) * k),
                    _ => format!("{} ➡ {}", f(x), f(y)),
                }
            };
            for s in &impact.sections {
                let (x, y) = (s.before, s.after);
                ui.label(&s.section);
                ui.label(pair(x.map(|f| f.max_sag), y.map(|f| f.max_sag), 1.0));
                ui.label(pair(
                    x.map(|f| f.max_tension),
                    y.map(|f| f.max_tension),
                    1e-3,
                ));
                ui.label(pair(
                    x.and_then(|f| f.min_clearance),
                    y.and_then(|f| f.min_clearance),
                    1.0,
                ));
                ui.label(s.errors.join("; "));
                ui.end_row();
            }
        });
    if let Some(why) = &impact.stopped {
        weak(
            ui,
            format!("Stopped ({why}): {} sections not solved.", impact.skipped),
        );
    }
}

fn parse_area(text: &str) -> Result<Option<Vec<[f64; 2]>>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let pts = text
        .split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let v: Vec<f64> = p
                .split(',')
                .map(ohl_core::units::parse_finite)
                .collect::<Result<_, _>>()
                .map_err(|_| format!("area: \"{}\" is not X,Y", p.trim()))?;
            match v[..] {
                [x, y] => Ok([x, y]),
                _ => Err(format!("area: \"{}\" is not X,Y", p.trim())),
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    if pts.len() < 3 {
        return Err("area: at least 3 points".into());
    }
    Ok(Some(pts))
}
