// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Versions menu: the branches of the project — the project lines
//! ([`ohl_session::lines`]): **main**, the **branches over routes**
//! ([`ohl_session::route_branches`], the work on some routes) and the lines
//! made before them (covering every route) — each edited on its own. Each
//! user works on one (their edits go to it) and shows others next to it.
//!
//! Since 2026-12-17 (roadmap O51, step 2) the menu reads: Working on… (the
//! branch, its routes and the branches beside it, [`crate::working_on`]);
//! Commit…, Changes since the last commit…; New branch…, This branch (what
//! it changes, Bring in changes, Widen to route, Submit for review, Merge,
//! Members and rights, Description); History (by route, by change, by
//! branch, the operation log, Tags); Offline copy. Each entry opens the one
//! place that does it (the Routes page of [`crate::versions`] for a branch
//! over routes, the windows here otherwise).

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

/// The Versions menu: Working on… (the branch and its routes), committing,
/// a new branch, what is done with the branch worked on (This branch), the
/// history and the tags, the offline copy.
pub fn menu(ui: &mut egui::Ui, r: &mut Ready) {
    let Some(current) = r.model.session().map(|s| s.current_line().to_owned()) else {
        working_on_entry(ui, r);
        ui.label(egui::RichText::new("Branches are kept in a project (.ohl): open one").small());
        ui.separator();
        history_entries(ui, r);
        return;
    };
    let all = lines(r);
    working_on_entry(ui, r);
    ui.separator();
    commit_entries(ui, r);
    ui.separator();
    new_branch_entry(ui, r, &all, &current);
    ui.menu_button("This branch", |ui| {
        branch_entries(ui, r, &all, &current);
    })
    .response
    .on_hover_text(format!(
        "{}: what it changes, bringing in, its review and merge, its members",
        r.line_status.branch_text()
    ));
    ui.separator();
    history_entries(ui, r);
    ui.menu_button("Offline copy", |ui| {
        crate::offline_copy::menu(ui, r, &current);
    })
    .response
    .on_hover_text(
        "The branch you work on carried to another copy of the project and back, as one file (a \
         bundle)",
    );
}

/// Versions › Working on….
fn working_on_entry(ui: &mut egui::Ui, r: &mut Ready) {
    if ui
        .button("Working on…")
        .on_hover_text(format!(
            "The branch and the routes you work on, and the branches shown beside it.\nNow: {}",
            r.line_status.details()
        ))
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
                "You work on main: work on a branch over routes (Versions › Working on…) or make one \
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

/// New branch…: over routes, else of every route.
fn new_branch_entry(ui: &mut egui::Ui, r: &mut Ready, all: &[LineInfo], current: &str) {
    let rights = Rights::of(r);
    let kept = crate::versions_routes::routes_kept(r);
    let network = kept && crate::network_branches::on_network(&r.model);
    if ui
        .add_enabled(rights.edit && !network, egui::Button::new("New branch…"))
        .on_hover_text(if kept {
            "A branch over routes: its name, the routes it covers (your working set's ticked), \
             made from the routes' mains, a tag or another branch (the Routes page's New branch); \
             you keep working on this branch until you choose the new one"
        } else {
            "A copy of the branch you work on, covering every route (this project keeps no route \
             histories); you keep working on this one until you choose the new one"
        })
        .on_disabled_hover_text(if network {
            "On a network a branch over routes comes from work brought back to it (Versions › \
             Offline copy), or from the command line"
        } else {
            "Read-only: designers and admins make branches"
        })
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
}

/// What is done with the branch worked on: one entry each, opening the one
/// place that does it.
fn branch_entries(ui: &mut egui::Ui, r: &mut Ready, all: &[LineInfo], current: &str) {
    use crate::versions::Page;
    use crate::versions_routes::Part;
    let rights = Rights::of(r);
    let worked = Worked::of(r, current);
    let kept = crate::versions_routes::routes_kept(r);
    let joined = r.model.remote.is_some();
    let network = crate::network_branches::on_network(&r.model);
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
    let over_routes = matches!(worked, Worked::Routes(_));
    if ui
        .add_enabled(
            over_routes || network,
            egui::Button::new("What it changes…"),
        )
        .on_hover_text(
            "Its page: routes covered, reached and read live, objects by kind, sections and \
             structures whose results change, library files, shared towers, circuits, overlaps; \
             checks and impact on demand",
        )
        .on_disabled_hover_text(worked.not_over_routes())
        .clicked()
    {
        if network {
            r.versions.show_routes(Part::Branches);
        } else {
            routes_page(r, current, Part::Changes);
        }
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
    let submit = match &worked {
        _ if network => Ok(()),
        Worked::Main => Err("Main is not submitted: work on a branch".to_owned()),
        _ if !rights.edit => Err("Read-only".to_owned()),
        Worked::Whole if !all.iter().any(LineInfo::is_main) => {
            Err("The project has no main to merge into".to_owned())
        }
        _ => Ok(()),
    };
    if ui
        .add_enabled(submit.is_ok(), egui::Button::new("Submit for review…"))
        .on_hover_text(if network {
            "A branch over routes of the network: choose it on the Routes page, then Members and \
             rights… (its server decides who may)"
        } else if over_routes {
            "Asks for the branch to be merged into its routes' mains: its Members and rights on \
             the Routes page, with the reviewers and the routes needing approval"
        } else {
            "Asks for this branch to be merged into main, when a stage is ready: a reviewer or an \
             admin approves it, then merges it (the Reviews page of Revisions, tags and reviews)"
        })
        .on_disabled_hover_text(submit.clone().err().unwrap_or_default())
        .clicked()
    {
        if network {
            r.versions.show_routes(Part::Branches);
        } else if over_routes {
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
            _ if network => {
                "A branch over routes of the network into its routes' mains: choose it on the \
                 Routes page, then Merge all at once… or a merge group (its server decides)"
            }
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
            _ if network => r.versions.show_routes(Part::Branches),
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
        .button("Description…")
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
    })
    .response
    .on_hover_text("The history by route, by change and by branch; the operation log; the tags");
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
         This branch › Bring in changes).",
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
             on the branch you are on; choose the new one in Versions › Working on….",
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
         (Versions › This branch › Merge…), then merges it — main changes only then. Keep working on \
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
        LinesWindow::New { .. } => "New branch".to_owned(),
        LinesWindow::BringIn(_) => format!("Bring changes into {current}"),
        LinesWindow::Review { .. } => format!("Submit {current} for review"),
        LinesWindow::Rename { from, .. } => format!("Rename branch {from}"),
        LinesWindow::Delete(n) => format!("Delete branch {n}?"),
        LinesWindow::Description { line, .. } => format!("Description of {line}"),
    };
    let mut open = true;
    crate::menu::window(title)
        .id(egui::Id::new("project-lines-window"))
        .open(&mut open)
        .collapsible(false)
        .default_width(620.0)
        .show(ctx, |ui| {
            let (title, guide) = w.help();
            crate::help::guide_button(ui, title, guide);
            let asked = &mut asked;
            match &mut w {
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
        show: target,
        mut close,
    } = asked;
    if let Some(target) = target {
        r.go_to(target);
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
                close = true;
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
    r.lines_window = (!close).then_some(w);
}
