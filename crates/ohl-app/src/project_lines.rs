// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Versions menu: the branches of the project — the project lines
//! ([`ohl_session::lines`]): **main**, the **branches over routes**
//! ([`ohl_session::route_branches`], the work on some routes) and the lines
//! made before them (covering every route) — each edited on its own. Each
//! user works on one (their edits go to it) and shows others next to it.
//!
//! Since R6a of O17's *Versions per route* (item 7, 2026-12-11) the menu
//! reads as branches over routes: *Working on: branch X (routes A, B) · N
//! uncommitted changes*; Branches…, New branch…, Widen to route…, What
//! this branch changes…, Bring in changes…, Submit for review…, Merge…,
//! Members and rights…, History (by route, by change, by branch), Tags…;
//! each opens the one place that does it (the Routes page of
//! [`crate::versions`] for a branch over routes, the windows here
//! otherwise).

use eframe::egui;
use ohl_server::Op;
use ohl_session::lines::LineInfo;
use ohl_session::versions::MAIN;

use crate::app::Ready;
use crate::merge_conflicts::{Settling, Source};
use crate::scene::Layer;

/// A window of the Versions menu.
#[derive(Debug, PartialEq)]
pub enum LinesWindow {
    /// Branches: every branch (project line), which one is worked on,
    /// which are shown, the routes each covers.
    Manage,
    /// Start a line: its name, the line (or revision) it starts from.
    New {
        /// Name.
        name: String,
        /// The line it starts from, or the revision `at`.
        from: String,
        /// A revision it may start from (from the working tree): its id
        /// and what it is in words (its line, when, its message).
        at: Option<(String, String)>,
    },
    /// Bring in the changes of another line: which, the conflicts settled
    /// so far and what it would give ([`crate::merge_conflicts`]).
    BringIn(Settling),
    /// Submit the line worked on for review into the main line.
    Review {
        /// Note to the reviewers.
        note: String,
    },
    /// Rename a line: from, to.
    Rename {
        /// Its name.
        from: String,
        /// The new one.
        to: String,
    },
    /// Delete a line (asked again).
    Delete(String),
    /// A line's description: the line, the text as edited.
    Description {
        /// The line.
        line: String,
        /// Its description, as edited.
        text: String,
    },
}

impl LinesWindow {
    /// The window's title on its **user guide ↗** and its section of the
    /// manual.
    pub fn help(&self) -> (&'static str, (&'static str, &'static str)) {
        match self {
            LinesWindow::Manage => (
                "Branches",
                ("user-guide/project-lines", "the-branches-window"),
            ),
            LinesWindow::New { .. } => (
                "New branch",
                ("user-guide/project-lines", "the-new-branch-window"),
            ),
            LinesWindow::BringIn(_) => (
                "Bring in changes",
                ("user-guide/project-lines", "the-bring-in-changes-window"),
            ),
            LinesWindow::Review { .. } => (
                "Submit for review",
                ("user-guide/project-lines", "the-submit-for-review-window"),
            ),
            LinesWindow::Rename { .. } => (
                "Rename branch",
                ("user-guide/project-lines", "the-rename-and-delete-windows"),
            ),
            LinesWindow::Delete(_) => (
                "Delete branch",
                ("user-guide/project-lines", "the-rename-and-delete-windows"),
            ),
            LinesWindow::Description { .. } => {
                ("Description", ("user-guide/project-lines", "descriptions"))
            }
        }
    }
}

/// Height of the box a description is edited or shown in, points: long
/// ones scroll.
pub const DESCRIPTION_HEIGHT: f32 = 160.0;

/// Shows a description in a box of fixed height that scrolls.
pub fn description_box(ui: &mut egui::Ui, id: &str, text: &str, height: f32) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if text.trim().is_empty() {
                    ui.label(egui::RichText::new("No description yet.").weak());
                } else {
                    ui.add(egui::Label::new(text).wrap());
                }
            });
    });
}

impl LinesWindow {
    /// Bring in the changes of line `from`, nothing settled yet.
    pub fn bring_in(from: impl Into<String>) -> Self {
        Self::BringIn(Settling::new(Source::BringIn { from: from.into() }))
    }
}

/// What the user may do with project lines.
pub(crate) struct Rights {
    /// Who they are.
    pub(crate) user: String,
    /// Designers and admins edit.
    edit: bool,
    /// Admins manage every line.
    admin: bool,
}

impl Rights {
    pub(crate) fn of(r: &Ready) -> Self {
        let role = r.model.my_role();
        Self {
            user: r.model.user_name(),
            edit: r.model.can_edit().is_ok(),
            admin: role == Some(ohl_session::Role::Admin),
        }
    }

    /// Whether they may rename or delete `line` (its creator or an admin;
    /// the main line an admin), else why not.
    pub(crate) fn manage(&self, line: &LineInfo) -> Result<(), String> {
        if self.admin {
            return Ok(());
        }
        if !self.edit {
            return Err("read-only".into());
        }
        if line.is_main() {
            return Err("only an admin deletes or renames main".into());
        }
        if line.user != self.user {
            return Err(format!(
                "{}'s branch: only they or an admin delete or rename it",
                if line.user.is_empty() {
                    "the project"
                } else {
                    &line.user
                }
            ));
        }
        Ok(())
    }
}

pub(crate) fn lines(r: &Ready) -> Vec<LineInfo> {
    r.model
        .session()
        .and_then(|s| s.lines().ok())
        .unwrap_or_default()
}

pub(crate) fn shown_color(r: &Ready, name: &str) -> Option<egui::Color32> {
    r.model
        .other_lines
        .iter()
        .find(|o| o.name == name)
        .map(|o| egui::Color32::from_rgb(o.color[0], o.color[1], o.color[2]))
}

/// Shows or hides line `name` next to the line worked on.
pub(crate) fn show(r: &mut Ready, name: &str, on: bool) {
    if on {
        match r.model.show_line(name) {
            Ok(m) if !m.is_empty() => r.status = Some((m, false)),
            Ok(_) => {}
            Err(e) => r.status = Some((e, true)),
        }
    } else {
        r.model.other_lines.retain(|o| o.name != name);
    }
    r.view3d.dirty.insert(Layer::OtherLines);
}

/// The Versions menu (it stays open while branches are ticked): what is
/// worked on, committing, the branch worked on and what is done with it,
/// the history, the offline copy, then the branches shown next to the one
/// worked on.
pub fn menu(ui: &mut egui::Ui, r: &mut Ready) {
    let Some(current) = r.model.session().map(|s| s.current_line().to_owned()) else {
        ui.label(egui::RichText::new("Branches are kept in a project (.ohl): open one").small());
        working_on_entry(ui, r);
        ui.separator();
        history_entries(ui, r);
        return;
    };
    let all = lines(r);
    status_label(ui, r);
    ui.separator();
    commit_entries(ui, r);
    ui.separator();
    branch_entries(ui, r, &all, &current);
    ui.separator();
    history_entries(ui, r);
    ui.separator();
    ui.menu_button("Offline copy", |ui| {
        crate::offline_copy::menu(ui, r, &current);
    })
    .response
    .on_hover_text(
        "The branch you work on carried to another copy of the project and back, as one file (a \
         bundle)",
    );
    ui.separator();
    shown_ticks(ui, r, &all, &current);
}

/// The menu's first line: the branch worked on, its routes and its
/// uncommitted changes (as last counted, [`crate::line_status`]). A label:
/// nothing opens.
fn status_label(ui: &mut egui::Ui, r: &Ready) {
    ui.label(egui::RichText::new(r.line_status.menu_text()).strong())
        .on_hover_text(format!(
            "{}.\nYour edits go to this branch; the others are not changed.",
            r.line_status.details()
        ));
}

/// Versions › Working on….
fn working_on_entry(ui: &mut egui::Ui, r: &mut Ready) {
    if ui
        .button("Working on…")
        .on_hover_text(
            "The branch and the routes you work on, and the branches shown beside it: one window",
        )
        .clicked()
    {
        r.open_working_on();
        ui.close();
    }
}

/// Commit, and what a commit would record.
fn commit_entries(ui: &mut egui::Ui, r: &mut Ready) {
    if ui
        .button("Commit…")
        .on_hover_text(
            "Records the branch you work on and its library files as a revision, with a message \
             saying what changed and why (the History page of Revisions, tags and reviews)",
        )
        .clicked()
    {
        r.versions.open_commit();
        ui.close();
    }
    if ui
        .button("Changes since the last commit…")
        .on_hover_text(
            "What a commit would record: the branch's last revision compared with it as it is \
             now, object by object and field by field (the Changes page of Revisions, tags and \
             reviews); nothing is changed",
        )
        .clicked()
    {
        r.versions.open_changes();
        ui.close();
    }
}

/// What the branch worked on is (O17 R6a).
enum Worked {
    /// Main: the mains of every route.
    Main,
    /// A branch over routes (its record).
    Routes(ohl_session::route_branches::RouteBranch),
    /// A project line made before branches over routes: every route.
    Whole,
}

impl Worked {
    fn of(r: &Ready, current: &str) -> Self {
        if current == MAIN {
            return Worked::Main;
        }
        match &r.line_status.branch {
            Some(b) if r.line_status.line == current => Worked::Routes(b.clone()),
            _ => Worked::Whole,
        }
    }

    /// Why an entry for branches over routes only is greyed out.
    fn not_over_routes(&self) -> &'static str {
        match self {
            Worked::Main => {
                "You work on main: work on a branch over routes (Versions › Branches…) or make one \
                 (New branch…)"
            }
            _ => {
                "This branch was made before branches over routes (it covers every route): make \
                 a branch over routes with New branch…"
            }
        }
    }
}

/// Opens the Routes page with the branch worked on chosen, part `part`.
fn routes_page(r: &mut Ready, current: &str, part: crate::versions_routes::Part) {
    r.versions.show_routes(part);
    r.versions.routes.open_branch(current, part);
}

/// The branch worked on and what is done with it: the branches' window, a
/// new branch, widening, its page, bringing in, submitting, merging, its
/// members and rights, its description — one entry each, opening the one
/// place that does it.
fn branch_entries(ui: &mut egui::Ui, r: &mut Ready, all: &[LineInfo], current: &str) {
    use crate::versions::Page;
    use crate::versions_routes::Part;
    let rights = Rights::of(r);
    let worked = Worked::of(r, current);
    let kept = crate::versions_routes::routes_kept(r);
    let joined = r.model.remote.is_some();
    working_on_entry(ui, r);
    if ui
        .button("Branches…")
        .on_hover_text(
            "Every branch of the project with the routes it covers: choose the one you work on \
             and those shown next to it; describe, rename, delete",
        )
        .clicked()
    {
        r.lines_window = Some(LinesWindow::Manage);
        ui.close();
    }
    if ui
        .add_enabled(rights.edit, egui::Button::new("New branch…"))
        .on_hover_text(if kept {
            "A branch over routes: its name, the routes it covers (your working set's ticked), \
             made from the routes' mains, a tag or another branch (the Routes page's New branch); \
             you keep working on this branch until you choose the new one"
        } else {
            "A copy of the branch you work on, covering every route (this project keeps no route \
             histories); you keep working on this one until you choose the new one"
        })
        .on_disabled_hover_text("Read-only: designers and admins make branches")
        .clicked()
    {
        let mut w = std::mem::take(&mut r.versions);
        let opened = crate::versions_routes::open_new_branch(r, &mut w, MAIN);
        r.versions = w;
        if !opened {
            r.lines_window = Some(new_window(all, current));
        }
        ui.close();
    }
    // A branch over routes, open, changed by its maker or an admin.
    let maker = match &worked {
        Worked::Routes(b) => {
            if b.state != ohl_session::route_branches::BranchState::Open {
                Err(format!("Branch {current} is {}", b.state.as_str()))
            } else if !(rights.admin || b.by == rights.user) {
                Err(format!(
                    "Branch {current} is {}'s: only they or an admin change it",
                    b.by
                ))
            } else if !rights.edit || joined {
                Err("Read-only here".to_owned())
            } else {
                Ok(())
            }
        }
        w => Err(w.not_over_routes().to_owned()),
    };
    if ui
        .add_enabled(maker.is_ok(), egui::Button::new("Widen to route…"))
        .on_hover_text(
            "The branch you work on covers one more route: the Routes page, the branch chosen, \
             its Widen (bring in afterwards for that route's main changes since it started)",
        )
        .on_disabled_hover_text(maker.clone().err().unwrap_or_default())
        .clicked()
    {
        r.versions.show_routes(Part::Branches);
        r.versions.routes.open_widen(current);
        ui.close();
    }
    let over_routes = matches!(worked, Worked::Routes(_));
    if ui
        .add_enabled(over_routes, egui::Button::new("What this branch changes…"))
        .on_hover_text(
            "Its page: routes covered, reached and read live, objects by kind, sections and \
             structures whose results change, library files, shared towers, circuits, overlaps; \
             checks and impact on demand",
        )
        .on_disabled_hover_text(worked.not_over_routes())
        .clicked()
    {
        routes_page(r, current, Part::Changes);
        ui.close();
    }
    let others = all.iter().any(|l| l.name != current);
    let bring_in = match &worked {
        Worked::Routes(_) => maker.clone(),
        _ if !rights.edit => Err("Read-only".to_owned()),
        _ if !others => Err("No other branch yet".to_owned()),
        _ => Ok(()),
    };
    if ui
        .add_enabled(bring_in.is_ok(), egui::Button::new("Bring in changes…"))
        .on_hover_text(if over_routes {
            "The mains' changes since the branch started (a stage: its parent's), shown on the \
             Routes page before Bring in: changes to different objects combine by themselves; \
             you choose where both changed the same one"
        } else {
            "The changes of another branch into this one, e.g. corrections made on main since \
             this stage started: changes to different objects combine by themselves; you choose \
             where both changed the same one"
        })
        .on_disabled_hover_text(bring_in.clone().err().unwrap_or_default())
        .clicked()
    {
        if over_routes {
            r.versions.show_routes(Part::Branches);
            r.versions.routes.open_bring_in(current);
        } else {
            let from = all
                .iter()
                .filter(|l| l.name != current)
                .find(|l| l.is_main())
                .or_else(|| all.iter().find(|l| l.name != current))
                .map(|l| l.name.clone())
                .unwrap_or_default();
            r.lines_window = Some(LinesWindow::bring_in(from));
        }
        ui.close();
    }
    let submit = match &worked {
        Worked::Main => Err("Main is not submitted: work on a branch".to_owned()),
        _ if !rights.edit => Err("Read-only".to_owned()),
        Worked::Whole if !all.iter().any(LineInfo::is_main) => {
            Err("The project has no main to merge into".to_owned())
        }
        _ => Ok(()),
    };
    if ui
        .add_enabled(submit.is_ok(), egui::Button::new("Submit for review…"))
        .on_hover_text(if over_routes {
            "Asks for the branch to be merged into its routes' mains: its Members and rights on \
             the Routes page, with the reviewers and the routes needing approval"
        } else {
            "Asks for this branch to be merged into main, when a stage is ready: a reviewer or an \
             admin approves it, then merges it (the Reviews page of Revisions, tags and reviews)"
        })
        .on_disabled_hover_text(submit.clone().err().unwrap_or_default())
        .clicked()
    {
        if over_routes {
            routes_page(r, current, Part::Rights);
        } else {
            r.lines_window = Some(LinesWindow::Review {
                note: String::new(),
            });
        }
        ui.close();
    }
    if ui
        .button("Merge…")
        .on_hover_text(match &worked {
            Worked::Routes(_) => {
                "Into its routes' mains, all at once or one merge group at a time, each showing \
                 what it does before Merge (made while working on main: Work on main there)"
            }
            Worked::Main if kept => {
                "A branch over routes into the routes' mains: choose it on the Routes page, then \
                 Merge all at once… or a merge group"
            }
            _ => {
                "Into main through a review: the Reviews page, where an approved review is merged \
                 (Submit for review… first)"
            }
        })
        .clicked()
    {
        match &worked {
            Worked::Routes(_) => routes_page(r, current, Part::Branches),
            Worked::Main if kept => r.versions.show_routes(Part::Branches),
            _ => r.versions.show_page(Page::Reviews),
        }
        ui.close();
    }
    if ui
        .button("Members and rights…")
        .on_hover_text(if over_routes {
            "Its maker and members, what each may edit on it, its review and its routes' \
             approvals, and what was done on it (the Routes page)"
        } else {
            "Who may edit what in this project (the Rights page of Revisions, tags and reviews; \
             admins change them)"
        })
        .clicked()
    {
        if over_routes {
            routes_page(r, current, Part::Rights);
        } else {
            r.versions.show_page(Page::Rights);
        }
        ui.close();
    }
    if ui
        .button(format!("Description of {current}…"))
        .on_hover_text("What this branch is for: read it, edit it (its maker or an admin)")
        .clicked()
    {
        let text = all
            .iter()
            .find(|l| l.name == current)
            .map(|l| l.description.clone())
            .unwrap_or_default();
        r.lines_window = Some(LinesWindow::Description {
            line: current.to_owned(),
            text,
        });
        ui.close();
    }
}

/// The history: by route, by change, by branch, the operation log; the
/// tags per route.
fn history_entries(ui: &mut egui::Ui, r: &mut Ready) {
    use crate::versions_routes::Part;
    let kept = crate::versions_routes::routes_kept(r);
    let no_routes = "This project keeps no route histories (opened read-only, as written by an \
                     earlier version, or without routes)";
    ui.menu_button("History", |ui| {
        if ui
            .add_enabled(kept, egui::Button::new("By route…"))
            .on_hover_text(
                "Each route's history, main and tags; the snapshots (the Routes page's Route \
                 histories)",
            )
            .on_disabled_hover_text(no_routes)
            .clicked()
        {
            r.versions.show_routes(Part::Histories);
            ui.close();
        }
        if ui
            .button("By change…")
            .on_hover_text(format!(
                "Every change of the whole model, newest first, with its branches and tags \
                 ({}: its History page; also what changed between two revisions, merging, \
                 reviews, rights and routes)",
                crate::versions::TITLE
            ))
            .clicked()
        {
            r.versions.show_page(crate::versions::Page::History);
            ui.close();
        }
        if ui
            .button("By branch…")
            .on_hover_text(
                "The working tree: the branches through time, left to right — when each started, \
                 where they were merged; admins roll a branch back",
            )
            .clicked()
        {
            r.working_tree.open = true;
            ui.close();
        }
        if ui
            .button("Operation log…")
            .on_hover_text(
                "Every edit, one entry each: who did what and when; admins reverse entries",
            )
            .clicked()
        {
            r.history_open = true;
            ui.close();
        }
    })
    .response
    .on_hover_text("The history by route, by change and by branch; the operation log");
    if ui
        .add_enabled(kept, egui::Button::new("Tags…"))
        .on_hover_text(
            "The tags of each route: a route's tag at one of its revisions (the Routes page's \
             Route histories); a tag of the whole model is made on a revision of History › By \
             change…",
        )
        .on_disabled_hover_text(no_routes)
        .clicked()
    {
        r.versions.show_routes(Part::Histories);
        ui.close();
    }
}

/// The lines shown next to the one worked on: a tick each (the menu
/// stays open).
fn shown_ticks(ui: &mut egui::Ui, r: &mut Ready, all: &[LineInfo], current: &str) {
    let others: Vec<&LineInfo> = all.iter().filter(|l| l.name != current).collect();
    if others.is_empty() {
        ui.label(egui::RichText::new("No other branch yet").small().weak());
        return;
    }
    ui.label(
        egui::RichText::new("Shown next to it (in their colour):")
            .small()
            .weak(),
    );
    if ui
        .checkbox(
            &mut r.model.other_lines_whole,
            "whole branches (else only what differs)",
        )
        .on_hover_text(
            "Draw the branches shown whole; by default only their sections, structures and \
             jumpers that differ from the branch worked on",
        )
        .changed()
    {
        r.view3d.dirty.insert(crate::scene::Layer::OtherLines);
    }
    let mut toggle = None;
    for l in others {
        let mut on = r.model.other_lines.iter().any(|o| o.name == l.name);
        let mut text = egui::RichText::new(&l.name);
        if let Some(c) = shown_color(r, &l.name) {
            text = text.color(c);
        }
        if ui
            .checkbox(&mut on, text)
            .on_hover_text(describe(l))
            .changed()
        {
            toggle = Some((l.name.clone(), on));
        }
    }
    if let Some((name, on)) = toggle {
        show(r, &name, on);
    }
}

/// A line in words: who made it, from what.
pub(crate) fn describe(l: &LineInfo) -> String {
    let mut out = if l.is_main() {
        "main: the mains of every route".to_owned()
    } else {
        format!(
            "made by {} on {}",
            if l.user.is_empty() { "?" } else { &l.user },
            l.time.get(..10).unwrap_or(&l.time)
        )
    };
    if !l.note.is_empty() {
        out.push_str(&format!(" — {}", l.note));
    }
    out.push_str(&format!("\n{} objects", l.objects));
    if l.protected {
        out.push_str("; protected: changed by admins or approved reviews");
    }
    out
}

fn new_window(all: &[LineInfo], from: &str) -> LinesWindow {
    let name = crate::editors::next_id(all.iter().map(|l| l.name.as_str()), "phase 0");
    LinesWindow::New {
        name,
        from: from.to_owned(),
        at: None,
    }
}

/// What the user asked for in a window of the Versions menu: done once
/// the window is drawn.
#[derive(Default)]
struct Asked {
    /// A project operation, and what it is in words.
    op: Option<(String, Op)>,
    /// Operations after it, when it was made.
    ops_after: Vec<(String, Op)>,
    /// The line to work on.
    switch: Option<String>,
    /// A line to show or hide next to the one worked on.
    toggle: Option<(String, bool)>,
    /// The window shown next.
    next: Option<LinesWindow>,
    /// A branch over routes' details: the Routes page with it chosen.
    details: Option<String>,
    /// Show of a conflict: what to select and bring the views to.
    show: Option<crate::selection::Selection>,
    /// The window closes.
    close: bool,
}

/// Bring in changes: the line they come from, then what
/// [`crate::merge_conflicts::panel`] shows for it, and Bring in. Closing
/// with choices made is asked again.
fn bring_in_ui(
    ui: &mut egui::Ui,
    r: &Ready,
    all: &[LineInfo],
    current: &str,
    st: &mut Settling,
    asked: &mut Asked,
) {
    ui.label(format!(
        "Brings the changes made on another branch into {current}: changes to different \
         objects combine by themselves; where both branches changed the same object, choose \
         which to keep. The other branch is not changed. Both branches' uncommitted work is \
         first recorded as a revision of its own."
    ));
    ui.horizontal(|ui| {
        ui.label("changes of");
        let Source::BringIn { from } = &st.source else {
            return;
        };
        let mut chosen = from.clone();
        egui::ComboBox::from_id_salt("bring-in-from")
            .selected_text(chosen.as_str())
            .show_ui(ui, |ui| {
                for l in all.iter().filter(|l| l.name != current) {
                    ui.selectable_value(&mut chosen, l.name.clone(), &l.name)
                        .on_hover_text(describe(l));
                }
            })
            .response
            .on_hover_text(
                "The branch whose changes come in. Choosing another drops what was \
                 settled for this one",
            );
        // Another line: the choices made for the one before are not its.
        st.set_source(Source::BringIn { from: chosen });
    });
    ui.separator();
    let mut resp = crate::merge_conflicts::panel(ui, r, st);
    asked.show = resp.show.take();
    if st.asking {
        asked.close = crate::merge_conflicts::close_question(ui, st);
        return;
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(resp.is_ready(), egui::Button::new(st.source.apply_label()))
            .on_hover_text(st.source.apply_hover())
            .on_disabled_hover_text(resp.why_not())
            .clicked()
        {
            asked.op = Some(st.source.op(current, &st.choices, None));
        }
        if ui
            .button("Cancel")
            .on_hover_text("Nothing is changed")
            .clicked()
        {
            asked.close = st.close();
        }
    });
}

/// Branches: every branch (project line), the one worked on, those shown,
/// the routes each covers (O17 R6a: the window was Project lines); what is
/// done with them. The actions on the branch worked on are in the Versions
/// menu, one entry each.
fn manage_ui(
    ui: &mut egui::Ui,
    r: &Ready,
    all: &[LineInfo],
    current: &str,
    rights: &Rights,
    asked: &mut Asked,
) {
    ui.label(
        "Branches are designs kept in this project: main (the mains of every route), the \
         branches over routes (the work on some routes, merged back into their mains) and the \
         lines made before them (covering every route). Each is edited on its own: your edits go \
         to the branch you work on, and Undo (⌘Z) undoes your edits on that branch. Others can \
         be shown next to it, in their colour. A new branch: Versions › New branch…; what is done \
         with the branch you work on: the Versions menu.",
    );
    if r.model.remote.is_some() {
        ui.label(
            egui::RichText::new(
                "On this server every user chooses their own branch; nobody else's changes.",
            )
            .small()
            .weak(),
        );
    }
    let records = r
        .model
        .session()
        .and_then(|s| s.route_branches().ok())
        .unwrap_or_default();
    ui.separator();
    egui::Grid::new("project-lines")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for h in [
                "work on", "show", "branch", "routes", "state", "made by", "objects", "",
            ] {
                ui.label(egui::RichText::new(h).small().strong());
            }
            ui.end_row();
            for l in all {
                manage_row(
                    ui,
                    r,
                    l,
                    records.get(&l.name),
                    current,
                    all.len(),
                    rights,
                    asked,
                );
                ui.end_row();
            }
        });
}

/// One row of the Branches window (`record`: a branch over routes';
/// `count`: how many branches the project has).
#[allow(clippy::too_many_arguments)]
fn manage_row(
    ui: &mut egui::Ui,
    r: &Ready,
    l: &LineInfo,
    record: Option<&ohl_session::route_branches::RouteBranch>,
    current: &str,
    count: usize,
    rights: &Rights,
    asked: &mut Asked,
) {
    let mine = l.name == current;
    if ui
        .radio(mine, "")
        .on_hover_text("Work on this branch: your edits go to it")
        .clicked()
        && !mine
    {
        asked.switch = Some(l.name.clone());
    }
    let mut on = mine || r.model.other_lines.iter().any(|o| o.name == l.name);
    let tick = ui
        .add_enabled(!mine, egui::Checkbox::without_text(&mut on))
        .on_hover_text("Show it next to the branch you work on")
        .on_disabled_hover_text("The branch you work on is always shown");
    if tick.changed() {
        asked.toggle = Some((l.name.clone(), on));
    }
    let mut name = egui::RichText::new(&l.name);
    if mine {
        name = name.strong();
    } else if let Some(c) = shown_color(r, &l.name) {
        name = name.color(c);
    }
    ui.label(name).on_hover_text(describe(l));
    match record {
        Some(b) => {
            let covered: Vec<&str> = b.covered.iter().map(String::as_str).collect();
            ui.label(covered.join(", ")).on_hover_text(
                "The routes it covers (Details… for those it reaches through shared towers)",
            );
            let mut state = b.state.as_str().to_owned();
            if let Some(p) = &b.parent {
                state.push_str(&format!(", a stage of {p}"));
            }
            ui.label(state);
        }
        None => {
            ui.label("every route").on_hover_text(if l.is_main() {
                "Main: the mains of every route"
            } else {
                "Made before branches over routes: it covers every route"
            });
            ui.label(if l.is_main() { "main" } else { "open" });
        }
    }
    ui.label(if l.is_main() || l.user.is_empty() {
        "—".to_owned()
    } else {
        l.user.clone()
    });
    ui.label(l.objects.to_string());
    ui.horizontal(|ui| {
        let may = rights.manage(l);
        if ui
            .add(egui::Button::new("Description…").small())
            .on_hover_text(if l.description.trim().is_empty() {
                "No description yet".to_owned()
            } else {
                l.description.chars().take(300).collect::<String>()
            })
            .clicked()
        {
            asked.next = Some(LinesWindow::Description {
                line: l.name.clone(),
                text: l.description.clone(),
            });
        }
        if record.is_some()
            && ui
                .add(egui::Button::new("Details…").small())
                .on_hover_text(
                    "The Routes page's Branches over routes with it chosen: what it changed route \
                     by route, its merge groups and overlaps, what is done with it",
                )
                .clicked()
        {
            asked.details = Some(l.name.clone());
        }
        if ui
            .add_enabled(may.is_ok(), egui::Button::new("Rename…").small())
            .on_disabled_hover_text(may.clone().err().unwrap_or_default())
            .clicked()
        {
            asked.next = Some(LinesWindow::Rename {
                from: l.name.clone(),
                to: l.name.clone(),
            });
        }
        let may_delete = may.and_then(|()| {
            if mine {
                Err("you work on it: choose another branch first".into())
            } else if count == 1 {
                Err("the project's only branch".into())
            } else {
                Ok(())
            }
        });
        if ui
            .add_enabled(may_delete.is_ok(), egui::Button::new("Delete…").small())
            .on_disabled_hover_text(may_delete.err().unwrap_or_default())
            .clicked()
        {
            asked.next = Some(LinesWindow::Delete(l.name.clone()));
        }
    });
}

/// New branch (covering every route: a project without route histories):
/// its name, what it is a copy of.
fn new_ui(
    ui: &mut egui::Ui,
    all: &[LineInfo],
    name: &mut String,
    from: &mut String,
    at: &Option<(String, String)>,
    asked: &mut Asked,
) {
    ui.label(
        "A new branch starts as a copy of another — as it is now, changes not yet committed \
         included — and covers every route. From then on each is edited on its own: corrections \
         made on the other branch reach the new one only when you bring them in (Versions › \
         Bring in changes).",
    );
    // A revision in words; a line by its name.
    let shown = |from: &String| match at {
        Some((id, words)) if id == from => words.clone(),
        _ => from.clone(),
    };
    egui::Grid::new("new-line").num_columns(2).show(ui, |ui| {
        ui.label("name");
        ui.text_edit_singleline(name);
        ui.end_row();
        ui.label("copy of");
        egui::ComboBox::from_id_salt("new-line-from")
            .selected_text(shown(from))
            .width(360.0)
            .show_ui(ui, |ui| {
                if let Some((id, words)) = at {
                    ui.selectable_value(from, id.clone(), words.as_str());
                    ui.separator();
                }
                for l in all {
                    ui.selectable_value(from, l.name.clone(), format!("{} as it is now", l.name));
                }
            });
        ui.end_row();
    });
    ui.label(
        egui::RichText::new(
            "The branch is yours: you and the admins may rename or delete it. You keep working \
             on the branch you are on; choose the new one in Versions › Branches.",
        )
        .small()
        .weak(),
    );
    ui.horizontal(|ui| {
        if ui.button("Create").clicked() {
            let n = name.trim().to_owned();
            asked.op = Some((
                format!("branch {n} started from {}", shown(from)),
                Op::CreateLine {
                    name: n,
                    from: from.clone(),
                },
            ));
        }
        asked.close |= ui.button("Cancel").clicked();
    });
}

/// Submit the branch worked on for review into main.
fn review_ui(ui: &mut egui::Ui, r: &Ready, current: &str, note: &mut String, asked: &mut Asked) {
    ui.label(format!(
        "Asks for {current} to be merged into main. Its uncommitted work is committed first. A \
         reviewer or an admin approves it on the Reviews page of Revisions, tags and reviews \
         (Versions › Merge…), then merges it — main changes only then. Keep working on \
         {current} meanwhile: submit again when it changed."
    ));
    ui.horizontal(|ui| {
        ui.label("note");
        ui.add(
            egui::TextEdit::singleline(note)
                .hint_text("e.g. stage 1 ready: structures 12 to 20 replaced")
                .desired_width(360.0),
        );
    });
    ui.horizontal(|ui| {
        if ui.button("Submit").clicked() {
            let dirty = r
                .model
                .session()
                .and_then(|s| s.status().ok())
                .is_some_and(|st| !st.changes.is_empty());
            let message = if note.trim().is_empty() {
                format!("{current} submitted for review")
            } else {
                note.trim().to_owned()
            };
            let review = (
                format!("{current} submitted for review into main"),
                Op::SubmitReview {
                    branch: current.to_owned(),
                    target: MAIN.to_owned(),
                    reviewers: vec![],
                    note: note.trim().to_owned(),
                },
            );
            if dirty {
                asked.op = Some((format!("{current} committed"), Op::Commit { message }));
                asked.ops_after.push(review);
            } else {
                asked.op = Some(review);
            }
        }
        asked.close |= ui.button("Cancel").clicked();
    });
}

/// Rename a line.
fn rename_ui(ui: &mut egui::Ui, from: &str, to: &mut String, asked: &mut Asked) {
    ui.horizontal(|ui| {
        ui.label("new name");
        ui.text_edit_singleline(to);
    });
    ui.label(
        egui::RichText::new("Its history, reviews and whoever works on it follow the new name.")
            .small()
            .weak(),
    );
    ui.horizontal(|ui| {
        if ui.button("Rename").clicked() {
            asked.op = Some((
                format!("branch {from} renamed {}", to.trim()),
                Op::RenameLine {
                    from: from.to_owned(),
                    to: to.trim().to_owned(),
                },
            ));
        }
        asked.close |= ui.button("Cancel").clicked();
    });
}

/// A line's description: edited by its creator or an admin, read by the
/// others.
fn description_ui(
    ui: &mut egui::Ui,
    all: &[LineInfo],
    rights: &Rights,
    line: &str,
    text: &mut String,
    asked: &mut Asked,
) {
    let info = all.iter().find(|l| l.name == line);
    let may = info.map_or(Err("no such branch".into()), |l| rights.manage(l));
    ui.label(
        egui::RichText::new(
            "What this branch is for: its scope, assumptions, status… (kept in the project, \
             shown under the working tree).",
        )
        .small()
        .weak(),
    );
    if let Err(why) = may {
        description_box(ui, "description-read", text, DESCRIPTION_HEIGHT);
        ui.label(
            egui::RichText::new(format!("Read only: {why}"))
                .small()
                .weak(),
        );
        asked.close |= ui.button("Close").clicked();
        return;
    }
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("description-edit")
            .max_height(DESCRIPTION_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(text)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY)
                        .char_limit(ohl_session::lines::MAX_DESCRIPTION),
                );
            });
    });
    ui.horizontal(|ui| {
        if ui.button("Save").clicked() {
            asked.op = Some((
                format!("description of {line} saved"),
                Op::SetLineDescription {
                    line: line.to_owned(),
                    description: text.clone(),
                },
            ));
        }
        asked.close |= ui.button("Cancel").clicked();
    });
}

/// Delete a line, asked again.
fn delete_ui(ui: &mut egui::Ui, name: &str, asked: &mut Asked) {
    ui.label(format!(
        "The branch {name} and its uncommitted work are deleted (its revisions stay: New branch \
         from it… on a revision of Versions › History › By change… brings it back). Open reviews \
         of it are closed. Whoever works on it is moved to another branch. Not undone with ⌘Z."
    ));
    ui.horizontal(|ui| {
        if ui.button("Delete").clicked() {
            asked.op = Some((
                format!("branch {name} deleted"),
                Op::DeleteLine {
                    name: name.to_owned(),
                },
            ));
        }
        asked.close |= ui.button("Cancel").clicked();
    });
}

/// The windows of the Versions menu.
pub fn window(ctx: &egui::Context, r: &mut Ready) {
    // (Taken, drawn and put back: nothing of it is copied.)
    let Some(mut w) = r.lines_window.take() else {
        return;
    };
    let Some(current) = r.model.session().map(|s| s.current_line().to_owned()) else {
        return;
    };
    let all = lines(r);
    let rights = Rights::of(r);
    let mut asked = Asked::default();
    let title = match &w {
        LinesWindow::Manage => "Branches".to_owned(),
        LinesWindow::New { .. } => "New branch".to_owned(),
        LinesWindow::BringIn(_) => format!("Bring changes into {current}"),
        LinesWindow::Review { .. } => format!("Submit {current} for review"),
        LinesWindow::Rename { from, .. } => format!("Rename branch {from}"),
        LinesWindow::Delete(n) => format!("Delete branch {n}?"),
        LinesWindow::Description { line, .. } => format!("Description of {line}"),
    };
    let mut open = true;
    egui::Window::new(title)
        .id(egui::Id::new("project-lines-window"))
        .open(&mut open)
        .collapsible(false)
        .default_width(620.0)
        .show(ctx, |ui| {
            let (title, guide) = w.help();
            crate::help::guide_button(ui, title, guide);
            let asked = &mut asked;
            match &mut w {
                LinesWindow::Manage => manage_ui(ui, r, &all, &current, &rights, asked),
                LinesWindow::New { name, from, at } => new_ui(ui, &all, name, from, at, asked),
                LinesWindow::BringIn(st) => bring_in_ui(ui, r, &all, &current, st, asked),
                LinesWindow::Review { note } => review_ui(ui, r, &current, note, asked),
                LinesWindow::Rename { from, to } => rename_ui(ui, from, to, asked),
                LinesWindow::Description { line, text } => {
                    description_ui(ui, &all, &rights, line, text, asked)
                }
                LinesWindow::Delete(name) => delete_ui(ui, name, asked),
            }
        });
    // Closed with its cross or Esc: a Bring in with choices made asks
    // first.
    if !asked.close && (!open || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        asked.close = match &mut w {
            LinesWindow::BringIn(st) => st.close(),
            _ => true,
        };
    }
    finish(r, w, asked);
}

/// Does what a window of the Versions menu asked for, and keeps, changes
/// or closes the window.
fn finish(r: &mut Ready, mut w: LinesWindow, asked: Asked) {
    let Asked {
        op,
        ops_after,
        switch,
        toggle,
        mut next,
        details,
        show: target,
        mut close,
    } = asked;
    if let Some(target) = target {
        r.go_to(target);
    }
    if let Some((name, on)) = toggle {
        show(r, &name, on);
    }
    if let Some(name) = switch {
        r.switch_line(&name);
    }
    if let Some(name) = details {
        let part = crate::versions_routes::Part::Branches;
        r.versions.show_routes(part);
        r.versions.routes.open_branch(&name, part);
    }
    if let Some((what, o)) = op {
        let renamed = match &o {
            Op::RenameLine { from, to } => Some((from.clone(), to.clone())),
            _ => None,
        };
        let deleted = match &o {
            Op::DeleteLine { name } => Some(name.clone()),
            _ => None,
        };
        match r.model.project_op(&what, o) {
            Ok(m) => {
                r.status = Some((m, false));
                for (what, o) in ops_after {
                    if let Err(e) = r.model.project_op(&what, o) {
                        r.status = Some((e.to_string(), true));
                        break;
                    }
                    r.status = Some((what, false));
                }
                if let Some((from, to)) = renamed {
                    if let Some(t) = r.model.branch_ticks.remove(&from) {
                        r.model.branch_ticks.insert(to.clone(), t);
                    }
                    if let Some(w) = &mut r.working_on {
                        w.renamed(&from, &to);
                    }
                    for o in &mut r.model.other_lines {
                        if o.name == from {
                            o.name = to.clone();
                        }
                    }
                }
                if let Some(name) = deleted {
                    r.model.branch_ticks.remove(&name);
                    let current = r.model.project_line();
                    if let Some(w) = &mut r.working_on {
                        w.deleted(&name, &current);
                    }
                    r.model.other_lines.retain(|o| o.name != name);
                }
                r.view3d.dirty.insert(Layer::OtherLines);
                r.clearances.stale = true;
                r.refresh_views();
                // Back to the list, or closed (Working on lists them).
                next = (r.working_on.is_none()
                    && matches!(w, LinesWindow::Delete(_) | LinesWindow::Rename { .. }))
                .then_some(LinesWindow::Manage);
                close = next.is_none();
            }
            Err(e) => {
                // Said in the window too; what was settled is kept.
                if let LinesWindow::BringIn(st) = &mut w {
                    st.refused(e.to_string());
                }
                r.status = Some((e.to_string(), true));
            }
        }
    }
    r.lines_window = if let Some(n) = next {
        Some(n)
    } else if close {
        None
    } else {
        Some(w)
    };
}
