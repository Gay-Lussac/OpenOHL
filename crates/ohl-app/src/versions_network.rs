// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **Routes** page of Versions › Revisions, tags and reviews while
//! joined to a network (2026-12-24): its parts **Branches over routes**,
//! **What this branch changes** and **Members and rights** as the
//! network's server tells them, drawn as a project file's
//! ([`super::RoutesPage`]); a branch submitted for review, approved or
//! rejected route by route, and merged — what the merge changes shown
//! first — by the server.
//!
//! The server decides each act; what it would refuse is greyed out here
//! with its reason. An approval names the state of the branch its page was
//! read at: approved is what was looked at. Nothing is waited for
//! ([`crate::network_branches`]).

use ohl_server::RouteBranchRow;
use ohl_server::on_branch::BranchStanding;

use super::*;
use crate::network_branches::{Acted, Call, NetBranches, Told, no_act, silent};

/// The most branches listed (the search narrows them).
const BRANCHES_SHOWN: usize = 200;

/// Said where a branch over a working set has nothing to show.
const OVER_A_SET: &str = "A branch over a working set has no such page and is not reviewed route \
                          by route: its maker or a user of its team merges it, and Merge into \
                          main… shows first what it changes. (A project file brought back is a \
                          branch over routes, which has both.)";

/// The page's state on a network.
#[derive(Default)]
pub(super) struct NetPage {
    /// What is asked of the server after this frame.
    calls: Vec<Call>,
    /// The branches listed are those holding this text.
    search: String,
    /// The rows found, for the list's version and the search.
    found: Option<(u64, String, Vec<usize>)>,
    /// The branch and the state of it its page was last drawn at.
    looked: Option<(String, String)>,
    /// How the last act ended.
    said: Option<(String, bool)>,
    /// The branch **Delete the branch…** was pressed for: asked again
    /// before the server is.
    delete: Option<String>,
}

impl NetPage {
    /// A question for the server.
    pub(super) fn ask(&mut self, ask: BranchAsk) {
        self.calls.push(Call::Ask(ask));
    }

    /// An act for the server; what was said of the one before goes.
    pub(super) fn act(&mut self, ask: BranchAsk) {
        self.said = None;
        self.ask(ask);
    }
}

/// `text` holds every word of `search` (lower case).
fn holds(row: &RouteBranchRow, search: &str) -> bool {
    let text = format!(
        "{} {} {} {} {}",
        row.name,
        row.maker,
        row.state,
        row.description,
        row.routes
            .iter()
            .map(|r| r.route.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    )
    .to_lowercase();
    search.split_whitespace().all(|w| text.contains(w))
}

/// A button of the page, greyed out with `refused`, its reason.
fn button(ui: &mut egui::Ui, label: impl Into<String>, refused: Option<&str>, hover: &str) -> bool {
    ui.add_enabled(refused.is_none(), egui::Button::new(label.into()))
        .on_hover_text(hover)
        .on_disabled_hover_text(refused.unwrap_or_default())
        .clicked()
}

/// A spinner with what is waited for.
fn waiting(ui: &mut egui::Ui, what: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(what);
    });
}

/// The routes of a branch, listed.
fn routes_of(row: &RouteBranchRow, merged: bool) -> BTreeSet<String> {
    row.routes
        .iter()
        .filter(|r| r.merged == merged)
        .map(|r| r.route.clone())
        .collect()
}

impl RoutesPage {
    /// What the page asks of the network's server.
    pub(crate) fn take_calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.net.calls)
    }

    /// An act ended: done, or refused and why.
    pub(crate) fn acted(&mut self, acted: Acted) {
        // (What was asked in the meantime is answered again.)
        let Acted { ask, result } = acted;
        let refused = result.as_ref().err().cloned();
        if let BranchAsk::Merge { .. } = &ask {
            self.settled(refused);
        } else if refused.is_none() {
            match &ask {
                BranchAsk::Submit { route: None, .. } => self.reviewers.clear(),
                BranchAsk::Submit { .. } | BranchAsk::Decide { .. } | BranchAsk::Reject { .. } => {
                    self.approval_comment.clear()
                }
                _ => {}
            }
        }
        self.net.said = Some(match result {
            Ok(done) => (format!("Done: {done}"), false),
            Err(why) => (format!("Not done: {why}"), true),
        });
    }

    /// The deletion of branch `name` ended.
    pub(crate) fn branch_deleted(&mut self, name: &str, result: Result<String, String>) {
        self.net.said = Some(match result {
            Ok(_) => {
                if self.branch.as_deref() == Some(name) {
                    self.branch = None;
                    self.settle = None;
                }
                (format!("Done: branch {name} deleted"), false)
            }
            Err(why) => (format!("Not done: {why}"), true),
        });
    }

    /// The page on a network.
    pub(super) fn network_ui(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        ops: &mut Vec<(String, Op)>,
        asked: &mut Asked,
    ) {
        let Some(n) = crate::network_branches::of(&r.model) else {
            return;
        };
        if self.part == Part::Histories {
            self.part = Part::Branches;
        }
        weak(
            ui,
            "The branches over routes of the network, as its server tells them: the work on some \
             routes, submitted for review, approved route by route and merged back into the \
             routes' mains. The server decides what you may do; what it would refuse is greyed \
             out with its reason.",
        );
        let silent = silent(&r.model);
        if let Some(why) = &silent {
            error(ui, why);
        }
        if let Some(a) = n.acting() {
            waiting(
                ui,
                &format!(
                    "Branch {}: the server is asked to {}…",
                    a.branch(),
                    a.describe()
                ),
            );
        }
        if let Some(branch) = n.deleting() {
            waiting(ui, &format!("The server is asked to delete {branch}…"));
        }
        if let Some((text, refused)) = &self.net.said {
            if *refused {
                error(ui, text);
            } else {
                let green = crate::menu::ok_color(ui);
                crate::menu::message(ui, text.as_str(), Some(green));
            }
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(false, |ui| {
                ui.selectable_label(false, "Route histories")
                    .on_disabled_hover_text(
                        "On a network a route's history is on the Routes page of OHL-Server (your \
                         working set holds a part of the line, without its histories)",
                    );
            });
            ui.selectable_value(&mut self.part, Part::Branches, "Branches over routes")
                .on_hover_text(
                    "The work on some routes: what each changed, merged back into the routes' \
                     mains",
                );
            let over_a_set = self.branch.as_deref().is_some_and(|b| n.is_over_a_set(b));
            let none = silent.as_deref().unwrap_or(if over_a_set {
                OVER_A_SET
            } else {
                "Choose a branch under Branches over routes first"
            });
            let pages = self.branch.is_some() && silent.is_none() && !over_a_set;
            if over_a_set {
                self.part = Part::Branches;
            }
            ui.add_enabled_ui(pages, |ui| {
                ui.selectable_value(&mut self.part, Part::Changes, "What this branch changes")
                    .on_hover_text(
                        "The chosen branch's page: routes, objects, wires and loads, library, \
                         shared towers, circuits, overlaps",
                    )
                    .on_disabled_hover_text(none);
                ui.selectable_value(&mut self.part, Part::Rights, "Members and rights")
                    .on_hover_text(
                        "The chosen branch's maker and members, its review and its routes' \
                         approvals, and what was done on it",
                    )
                    .on_disabled_hover_text(none);
            });
        });
        ui.separator();
        let open = r.model.remote.as_ref().is_some_and(|x| x.closed.is_none());
        if n.list_wanted() && open {
            self.net.calls.push(Call::List);
        }
        let act = no_act(&r.model);
        match (self.part, self.branch.clone()) {
            (Part::Changes, Some(name)) if silent.is_none() => {
                self.network_changes(ui, r, n, &name, asked);
            }
            (Part::Rights, Some(name)) if silent.is_none() => {
                self.network_rights(ui, n, &name, act.as_deref());
            }
            _ => self.network_branches(ui, r, n, silent.as_deref(), act.as_deref(), ops, asked),
        }
        if n.busy() || !self.net.calls.is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// The branches, and the one chosen.
    #[allow(clippy::too_many_arguments)]
    fn network_branches(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        n: &NetBranches,
        silent: Option<&str>,
        act: Option<&str>,
        ops: &mut Vec<(String, Op)>,
        asked: &mut Asked,
    ) {
        let rows = match n.rows() {
            Some(Ok(rows)) => rows,
            Some(Err(e)) => {
                error(ui, e);
                self.refresh_button(ui);
                return;
            }
            None => {
                waiting(ui, "The server is asked for the branches…");
                return;
            }
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Branches over routes ({})", rows.len())).strong(),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.net.search)
                    .hint_text("search: name, route, maker, state")
                    .desired_width(240.0),
            );
            self.refresh_button(ui);
            if n.listing() {
                ui.spinner();
            }
        });
        if rows.is_empty() {
            weak(ui, "None you may see.");
        }
        if !n.working_sets {
            weak(
                ui,
                "This server is of an older program: branches over a working set (offline work \
                 brought back as a bundle) are not listed until it is updated.",
            );
        }
        let search = self.net.search.trim().to_lowercase();
        if self
            .net
            .found
            .as_ref()
            .is_none_or(|(v, s, _)| *v != n.rows_version || *s != search)
        {
            let found = rows
                .iter()
                .enumerate()
                .filter(|(_, b)| holds(b, &search))
                .map(|(k, _)| k)
                .collect();
            self.net.found = Some((n.rows_version, search, found));
        }
        let found = self
            .net
            .found
            .as_ref()
            .map_or(&[][..], |(_, _, f)| f.as_slice());
        let mut chosen_now = None;
        if !found.is_empty() {
            crate::check_help::list(
                ui,
                "network-branches",
                200.0,
                egui::ScrollArea::vertical().id_salt("network-branches"),
                |ui| {
                    egui::Grid::new("route-branches")
                        .striped(true)
                        .spacing(crate::check_help::GRID_SPACING)
                        .show(ui, |ui| {
                            for h in ["branch", "state", "covers", "waits for", "by", "the work"] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for b in found
                                .iter()
                                .take(BRANCHES_SHOWN)
                                .filter_map(|k| rows.get(*k))
                            {
                                let chosen = self.branch.as_deref() == Some(b.name.as_str());
                                let mut name = egui::RichText::new(&b.name);
                                if chosen {
                                    name = name.strong();
                                }
                                if ui
                                    .selectable_label(chosen, name)
                                    .on_hover_text("What it is, and what to do with it")
                                    .clicked()
                                {
                                    chosen_now = Some(b.name.clone());
                                }
                                let mut state = b.state.clone();
                                if let Some(p) = &b.parent {
                                    state.push_str(&format!(", a stage of {p}"));
                                }
                                if b.team.is_some() {
                                    state.push_str(", over a working set");
                                }
                                ui.label(state);
                                ui.label(list(&routes_of(b, false)));
                                ui.label(if b.waiting.is_empty() {
                                    String::new()
                                } else {
                                    let mut t = format!(
                                        "approval of {}",
                                        list(&b.waiting.iter().cloned().collect())
                                    );
                                    if !b.rejected.is_empty() {
                                        t.push_str(&format!(
                                            " (rejected: {})",
                                            list(&b.rejected.iter().cloned().collect())
                                        ));
                                    }
                                    t
                                });
                                ui.label(&b.maker);
                                ui.label(&b.description);
                                ui.end_row();
                            }
                        });
                },
            );
            if found.len() > BRANCHES_SHOWN {
                weak(
                    ui,
                    format!(
                        "The first {BRANCHES_SHOWN} of {} shown: search for the others.",
                        found.len()
                    ),
                );
            }
        } else if !rows.is_empty() {
            weak(ui, "No branch holds this text.");
        }
        if let Some(name) = chosen_now
            && self.branch.as_deref() != Some(name.as_str())
        {
            self.branch = Some(name);
            self.settle = None;
            self.net.said = None;
        }
        weak(
            ui,
            "A new branch is made by work brought back: Versions › Offline copy exports your \
             working set, and the file you worked on comes back as a branch here. Branches are \
             not made, widened or brought in on this page yet. Members are given their rights \
             in OHL-Server.",
        );
        let Some(name) = self.branch.clone() else {
            return;
        };
        let Some(b) = rows.iter().find(|b| b.name == name) else {
            weak(ui, format!("Branch {name} is not told any more."));
            return;
        };
        ui.separator();
        self.network_chosen(ui, r, n, b, silent, act, ops, asked);
    }

    /// Asks for everything again.
    fn refresh_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .small_button("Ask again")
            .on_hover_text("Asks the server again for the branches and what is shown of them")
            .clicked()
        {
            self.ask_again();
        }
    }

    /// Asks for everything again (also the window's **Refresh**; only sent
    /// on a network).
    pub(crate) fn ask_again(&mut self) {
        self.net.calls.push(Call::Again);
    }

    /// Where the branch stands, or that it is asked for.
    fn standing_of<'a>(
        &mut self,
        ui: &mut egui::Ui,
        n: &'a NetBranches,
        name: &str,
    ) -> Option<&'a BranchStanding> {
        match n.standing(name, &mut self.net.calls) {
            Told::Is(Ok(s), _) => Some(s),
            Told::Is(Err(e), _) => {
                error(ui, e);
                None
            }
            Told::Waiting => {
                waiting(ui, "The server is asked where the branch stands…");
                None
            }
        }
    }

    /// The branch chosen: what it is, its merge.
    #[allow(clippy::too_many_arguments)]
    fn network_chosen(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        n: &NetBranches,
        b: &RouteBranchRow,
        silent: Option<&str>,
        act: Option<&str>,
        ops: &mut Vec<(String, Op)>,
        asked: &mut Asked,
    ) {
        let name = b.name.as_str();
        let mut head = format!("Branch {name}: {} (by {}", b.state, b.maker);
        if let Some(p) = &b.parent {
            head.push_str(&format!(", a stage of {p}"));
        }
        if b.team.is_some() {
            head.push_str(", over a working set");
        }
        head.push(')');
        if !b.description.is_empty() {
            head.push_str(&format!(" — {}", b.description));
        }
        ui.label(egui::RichText::new(head).strong());
        ui.label(format!("Covers {}", list(&routes_of(b, false))));
        let merged = routes_of(b, true);
        if !merged.is_empty() {
            ui.label(format!("Merged already: {}", list(&merged)));
        }
        if let Some(team) = b.team.as_ref().filter(|t| !t.is_empty()) {
            ui.label(format!("Shared with {}", team.join(", ")));
        }
        // (A server that does not tell more of it: what is done here greyed
        // out, with why.)
        let nothing = BranchStanding {
            merge: silent.map(str::to_owned),
            ..BranchStanding::default()
        };
        let st = if silent.is_some() {
            &nothing
        } else {
            match self.standing_of(ui, n, name) {
                Some(st) => st,
                None => return,
            }
        };
        if st.uncommitted {
            error(
                ui,
                &format!(
                    "{name} has changes not committed: they are committed on it before it is \
                     submitted, approved or merged."
                ),
            );
        }
        for g in &st.groups {
            ui.label(format!(
                "Merge group: {}",
                list(&g.iter().cloned().collect())
            ));
        }
        let no_page = silent.or(b.team.is_some().then_some(OVER_A_SET));
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                "What this branch changes…",
                no_page,
                "Its page: routes covered, reached and read live, objects by kind, sections and \
                 structures whose results change, library files, shared towers, circuits, overlaps",
            ) {
                self.part = Part::Changes;
            }
            if button(
                ui,
                "Members and rights…",
                no_page,
                "Its members, its review, its routes' approvals; submit, approve, reject",
            ) {
                self.part = Part::Rights;
            }
        });
        // (What merging would do is only asked for; Merge itself waits for
        // what the server says of it.)
        let refused = st.merge.as_deref();
        let rejected: BTreeSet<String> = st
            .members
            .routes
            .iter()
            .filter(|r| !r.approval.rejected.is_empty())
            .map(|r| r.approval.route.clone())
            .collect();
        let mut merges: Vec<(String, Option<Vec<String>>)> = vec![(
            if b.team.is_some() {
                "Merge into main…"
            } else {
                "Merge all at once…"
            }
            .to_owned(),
            None,
        )];
        if st.groups.len() > 1 {
            merges.extend(st.groups.iter().map(|g| {
                let routes: Vec<&str> = g
                    .iter()
                    .map(|r| if r == MODEL { "model" } else { r.as_str() })
                    .collect();
                (format!("Merge {}…", routes.join(" + ")), Some(g.clone()))
            }));
        }
        ui.horizontal_wrapped(|ui| {
            for (label, routes) in merges {
                let hover = if b.team.is_some() {
                    "Shows what merging it would change on main, with the conflicts to settle; \
                     then Merge"
                } else if routes.is_none() {
                    "Shows what merging every route it changed would do, with the conflicts to \
                     settle; then Merge"
                } else {
                    "Merges this merge group alone (routes sharing an object it changed go \
                     together); its routes leave the branch, the others stay open"
                };
                let group: Option<BTreeSet<String>> =
                    routes.as_ref().map(|g| g.iter().cloned().collect());
                let held = rejected_in(&rejected, group.as_ref());
                if button(ui, label, refused.or(held.as_deref()), hover) {
                    self.open_settle(Source::RouteMerge {
                        branch: name.to_owned(),
                        routes,
                    });
                }
            }
        });
        let of_this =
            |s: &Settling| matches!(&s.source, Source::RouteMerge { branch, .. } if branch == name);
        if silent.is_some() || self.settle.as_ref().is_some_and(|s| !of_this(s)) {
            self.settle = None;
        }
        self.settling(ui, r, act, ops, asked);
        if b.team.is_some() {
            self.delete_set_branch(ui, r, b, st, silent.or(act));
        }
    }

    /// **Delete the branch…** of a branch over a working set: its maker's,
    /// once main has all of it; asked again first.
    fn delete_set_branch(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        b: &RouteBranchRow,
        st: &BranchStanding,
        act: Option<&str>,
    ) {
        let name = b.name.as_str();
        let link = r.model.remote.as_ref().map(|r| &r.link);
        let maker = format!("Its maker, {}, deletes it", b.maker);
        let in_main = !b.routes.is_empty() && b.routes.iter().all(|r| r.merged);
        let refused = if act.is_some() {
            act
        } else if link.is_none_or(|l| l.user != b.maker) {
            Some(maker.as_str())
        } else if link.is_some_and(|l| l.line == name) {
            Some("It is the branch you work on: choose another one first")
        } else if st.uncommitted || !in_main {
            Some("Main does not have all of it: it is merged first")
        } else {
            None
        };
        if button(
            ui,
            "Delete the branch…",
            refused,
            "Main has all of it: takes it off the list. Asks again first",
        ) {
            self.net.delete = Some(name.to_owned());
        }
        if refused.is_some() || self.net.delete.as_deref() != Some(name) {
            self.net.delete = None;
            return;
        }
        ui.label(format!(
            "The branch {name} is deleted. Main keeps what was merged, and its revisions stay in \
             the history. Open reviews of it are closed. Not undone with ⌘Z."
        ));
        ui.horizontal(|ui| {
            if ui.button("Delete").clicked() {
                self.net.delete = None;
                self.net.said = None;
                self.net.calls.push(Call::Delete(name.to_owned()));
            }
            if ui.button("Cancel").clicked() {
                self.net.delete = None;
            }
        });
    }

    /// *What this branch changes*, as the server tells it.
    fn network_changes(
        &mut self,
        ui: &mut egui::Ui,
        r: &Ready,
        n: &NetBranches,
        name: &str,
        asked: &mut Asked,
    ) {
        // (Where it stands tells whether what is shown is still so.)
        n.standing(name, &mut self.net.calls);
        let page = match n.page(name, &mut self.net.calls) {
            Told::Is(Ok(p), newer) => {
                if newer {
                    waiting(ui, "The branch changed: its page is asked for again…");
                }
                p
            }
            Told::Is(Err(e), _) => {
                error(ui, e);
                self.refresh_button(ui);
                return;
            }
            Told::Waiting => {
                waiting(ui, "The server is asked what the branch changes…");
                return;
            }
        };
        self.net.looked = Some((name.to_owned(), page.seen.clone()));
        page_head(ui, &page.page);
        egui::ScrollArea::vertical()
            .id_salt("route-branch-changes")
            .auto_shrink([false, true])
            .min_scrolled_height(620.0)
            .show(ui, |ui| {
                let drawn = |id: &str| r.model.line.structure(id).is_some();
                page_parts(ui, &page.page, &drawn, asked);
                every_object(ui, &page.page);
                if ui
                    .button("Save as HTML…")
                    .on_hover_text("The page as one HTML file")
                    .clicked()
                    && let Some(to) = rfd::FileDialog::new()
                        .set_file_name(format!("{name}-changes.html"))
                        .save_file()
                {
                    let html = page.page.to_html(page.checks.as_deref(), None);
                    self.page_saved = Some(match std::fs::write(&to, html) {
                        Ok(()) => format!("saved {}", to.display()),
                        Err(e) => format!("{}: {e}", to.display()),
                    });
                }
                if let Some(saved) = &self.page_saved {
                    weak(ui, saved);
                }
            });
    }

    /// The branch's members, its review and its routes' approvals.
    fn network_rights(
        &mut self,
        ui: &mut egui::Ui,
        n: &NetBranches,
        name: &str,
        act: Option<&str>,
    ) {
        let Some(st) = self.standing_of(ui, n, name) else {
            return;
        };
        let m = &st.members;
        let covered: BTreeSet<String> = m
            .routes
            .iter()
            .filter(|r| r.covered)
            .map(|r| r.route.clone())
            .collect();
        ui.label(
            egui::RichText::new(format!(
                "Branch {name}: made by {} — covers {}",
                m.maker,
                list(&covered)
            ))
            .strong(),
        );
        weak(
            ui,
            "Who works on it: its maker, its members (a right on it, on the routes it names) and \
             its routes' admins. A right on a branch counts on that branch only; it is given and \
             taken back in OHL-Server, or with ohl network rights.",
        );
        ui.add_space(4.0);
        ui.strong(format!("Members ({})", m.members.len()));
        if !m.members.is_empty() {
            egui::Grid::new("route-branch-members")
                .striped(true)
                .spacing(crate::check_help::GRID_SPACING)
                .show(ui, |ui| {
                    for h in ["#", "member", "may", "on", "given by"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for x in &m.members {
                        ui.label(x.assignment.id.to_string());
                        ui.label(x.assignment.subject.to_string());
                        ui.label(
                            x.gives
                                .iter()
                                .map(|p| p.as_str())
                                .collect::<Vec<_>>()
                                .join(", "),
                        );
                        ui.label(route_name(
                            x.assignment.scope.route.as_deref().unwrap_or_default(),
                        ));
                        ui.label(&x.assignment.by);
                        ui.end_row();
                    }
                });
        }
        if m.hidden > 0 {
            weak(ui, format!("{} more, not told to you.", m.hidden));
        }
        ui.add_space(6.0);
        ui.strong("Review and approvals per route");
        weak(
            ui,
            "Each built or protected route the branch changed needs an approval by somebody who \
             may review it — never the branch's maker, nor the one merging; a route's admin \
             merges into it alone. A later commit lapses only the approvals of the routes whose \
             part changed. A reject counts for its route only: nobody merges that part until it \
             changes, or somebody who may review the route approves it; the other routes go on.",
        );
        let looked = self
            .net
            .looked
            .as_ref()
            .filter(|(b, _)| b == name)
            .map(|(_, seen)| seen.clone());
        let read = looked.as_deref() == Some(st.seen.as_str());
        let approvals: Vec<ApprovalRow> = m
            .routes
            .iter()
            .map(|r| r.approval.clone())
            .filter(|a| st.decide.iter().any(|(r, _)| *r == a.route))
            .collect();
        let mut decided = None;
        let mut again = None;
        if approvals.is_empty() {
            weak(ui, "It changed no route yet (commit first).");
        } else {
            approvals_grid(ui, &approvals, |ui, a| {
                let route = a.route.as_str();
                let refused = st.decides(route).or(act).or((!read).then_some(
                    "Read What this branch changes first, as the branch is now: you approve what \
                     it shows",
                ));
                for (word, approve) in [("Approve", true), ("Reject", false)] {
                    if button(
                        ui,
                        word,
                        refused,
                        "The branch's part on this route, as you read it",
                    ) {
                        decided = Some((route.to_owned(), approve, a.rejected.clone()));
                    }
                }
                if st.submits_again(route) && button(ui, "Submit again", act, AGAIN) {
                    again = Some(route.to_owned());
                }
            });
            if !read && st.decide.iter().any(|(_, why)| why.is_none()) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if looked.is_some() {
                        "The branch changed since you read what it changes: read it again to \
                         approve or reject."
                    } else {
                        "Read what the branch changes to approve or reject."
                    });
                    if ui.button("What this branch changes…").clicked() {
                        self.part = Part::Changes;
                    }
                });
            }
        }
        if let Some(route) = again {
            self.net.act(BranchAsk::Submit {
                branch: name.to_owned(),
                seen: st.seen.clone(),
                reviewers: Vec::new(),
                note: self.approval_comment.trim().to_owned(),
                route: Some(route),
            });
        }
        if let (Some((route, approve, over)), Some(seen)) = (decided, looked) {
            self.net.act(BranchAsk::Decide {
                branch: name.to_owned(),
                seen,
                route,
                approve,
                comment: self.approval_comment.trim().to_owned(),
                over,
            });
        }
        match &st.review {
            Some(rv) => {
                let mut who = rv.reviewers.join(", ");
                if rv.hidden > 0 {
                    if !who.is_empty() {
                        who.push_str(" and ");
                    }
                    who.push_str(&format!("{} not told to you", rv.hidden));
                }
                ui.label(format!(
                    "Submitted: review #{}, reviewers {}",
                    rv.id,
                    if who.is_empty() { "none named" } else { &who }
                ));
                ui.horizontal(|ui| {
                    ui.label("Comment");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.approval_comment)
                            .char_limit(2000)
                            .desired_width(260.0),
                    );
                    let refused = st.reject.as_deref().or(act).or((!read)
                        .then_some("Read What this branch changes first, as the branch is now"));
                    if button(ui, "Reject the whole review", refused, WHOLE) {
                        self.net.act(BranchAsk::Reject {
                            branch: name.to_owned(),
                            seen: st.seen.clone(),
                            comment: self.approval_comment.trim().to_owned(),
                        });
                    }
                });
            }
            None => {
                ui.horizontal(|ui| {
                    ui.label("Reviewers");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.reviewers)
                            .hint_text("names, comma separated")
                            .desired_width(200.0),
                    );
                    if button(
                        ui,
                        "Submit for review",
                        st.submit.as_deref().or(act),
                        "Asks for the branch to be merged into its routes' mains; who may review a \
                         route approves its part",
                    ) {
                        self.net.act(BranchAsk::Submit {
                            branch: name.to_owned(),
                            seen: st.seen.clone(),
                            reviewers: reviewers_of(&self.reviewers),
                            note: String::new(),
                            route: None,
                        });
                    }
                });
            }
        }
        ui.add_space(6.0);
        let acts: Vec<(&str, &str, String)> = m
            .acts
            .iter()
            .map(|a| (a.time.as_str(), a.user.as_str(), a.what.clone()))
            .collect();
        acts_list(ui, &acts);
    }
}
