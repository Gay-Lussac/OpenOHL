// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The routes ticked on each branch** (Versions › Working on…; roadmap
//! O51, step 2): one tick for what were two sets — the routes calculated
//! (kept on this computer, [`crate::model::ViewPrefs`]) and the routes
//! edited (the user's working set, kept in the project,
//! [`ohl_session::Session::set_working_set`]; the rules of shared towers
//! go by it, [`ohl_session::shared`]).
//!
//! - **Kept** per branch on this computer ([`Ticks`]): a branch chosen
//!   again has its ticks again. A branch never ticked starts with every
//!   route if every route was worked on, else with the routes it covers
//!   (a branch over routes) or those worked on before
//!   ([`Model::first_ticks`]).
//! - **The working set** is the ticked routes (none kept when every route
//!   is ticked), written where the user may edit the branch
//!   ([`Model::tick_routes`]). On a branch over routes the branch's own
//!   routes are its working set, as before: nothing is written; a route
//!   the branch covers that is not ticked is asked about before an edit
//!   changes it ([`Model::unticked_refusal`]).
//! - **The project goes first**: a working set that is another one than
//!   when the ticks were kept ([`SeenSet`]) was set elsewhere (the command
//!   line, another computer): the project opens with it
//!   ([`crate::first_routes`]).
//! - **Older choices** (View › Working on and View › Editable routes until 2026-12-17, two
//!   sets) are read as they are: what was calculated is ticked, what could
//!   be edited stays so until the window's Apply makes them one
//!   ([`Model::ticks_edit`]).

use std::collections::BTreeSet;

use ohl_session::Role;
use ohl_session::branch_rights::Membership;
use ohl_session::lines::LineInfo;
use ohl_session::versions::MAIN;

use crate::model::Model;

/// Where the branch and its routes are chosen.
const WINDOW: &str = "Versions › Working on…";

/// The routes ticked on a branch.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ticks {
    /// The routes (empty when every one is).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub routes: BTreeSet<String>,
    /// Every route, also one added later.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every: bool,
    /// Ticked in the window: the routes edited too (else the routes
    /// calculated only, as an older build kept them).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edit: bool,
}

impl Ticks {
    /// Those of `routes` among `all` (every one of them: every route).
    pub fn of(routes: &BTreeSet<String>, all: &BTreeSet<String>, edit: bool) -> Self {
        let known: BTreeSet<String> = routes.intersection(all).cloned().collect();
        let every = known.len() >= all.len();
        Self {
            routes: if every { BTreeSet::new() } else { known },
            every,
            edit,
        }
    }

    /// The routes ticked among `all`.
    pub fn among(&self, all: &BTreeSet<String>) -> BTreeSet<String> {
        if self.every {
            all.clone()
        } else {
            self.routes.intersection(all).cloned().collect()
        }
    }
}

/// The user's working set in the project when the ticks were kept
/// (`None` in it: every route).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SeenSet {
    /// Its routes.
    #[serde(default)]
    pub routes: Option<BTreeSet<String>>,
}

/// What the user may edit on a branch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MayEdit {
    /// Why nothing of it (`None`: something).
    pub nothing: Option<String>,
    /// The only routes, and why the others not (`None`: every route).
    pub only: Option<(BTreeSet<String>, String)>,
}

impl MayEdit {
    /// Why route `id` is not edited on it (`None`: it is).
    pub fn lock(&self, id: &str) -> Option<&str> {
        match (&self.nothing, &self.only) {
            (Some(why), _) => Some(why),
            (None, Some((routes, why))) if !routes.contains(id) => Some(why),
            _ => None,
        }
    }
}

/// An edit asked on a route not ticked: what the message says and the
/// routes it would add ([`crate::working_on::question`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteAsked {
    /// The edit, in words.
    pub what: String,
    /// Why it was not made.
    pub why: String,
    /// The routes to work on too.
    pub routes: BTreeSet<String>,
}

/// The ids of `line`'s routes.
pub fn route_ids(line: &ohl_line::Line) -> BTreeSet<String> {
    line.routes.iter().map(|r| r.id.clone()).collect()
}

impl Model {
    /// The routes of the branch worked on.
    pub(crate) fn all_routes(&self) -> BTreeSet<String> {
        route_ids(self.session().map_or(&self.line, |s| s.line()))
    }

    /// The ticks of the branch worked on (`None`: no choice of the user's
    /// yet).
    pub fn ticks(&self) -> Option<Ticks> {
        if self.routes_chosen_for_you.is_some()
            || (self.work_routes.is_empty() && !self.every_route)
        {
            return None;
        }
        Some(Ticks {
            routes: self.work_routes.clone(),
            every: self.work_routes.is_empty(),
            edit: self.ticks_edit,
        })
    }

    /// Keeps the ticks of the branch worked on under its name.
    pub fn keep_ticks(&mut self) {
        let branch = self.project_line();
        match self.ticks() {
            Some(t) => self.branch_ticks.insert(branch, t),
            None => self.branch_ticks.remove(&branch),
        };
    }

    /// The routes branch `name` covers (`None`: every one).
    pub fn covered(&self, name: &str) -> Option<BTreeSet<String>> {
        let s = self.session()?;
        s.route_branch(name).ok().map(|b| b.covered)
    }

    /// The ticks a branch starts with: those kept, else every route while
    /// every route is worked on, else the routes it covers (a branch over
    /// routes), else those worked on now — coming from a branch over
    /// routes, main's, or the working set.
    pub fn first_ticks(&self, name: &str) -> Ticks {
        if name == self.project_line() {
            return Ticks {
                routes: self.work_routes.clone(),
                every: self.work_routes.is_empty(),
                edit: self.ticks_edit,
            };
        }
        if let Some(t) = self.branch_ticks.get(name) {
            return t.clone();
        }
        if self.work_routes.is_empty() {
            return Ticks {
                every: true,
                ..Ticks::default()
            };
        }
        if let Some(routes) = self.covered(name) {
            return Ticks {
                routes,
                every: false,
                edit: self.ticks_edit,
            };
        }
        if self.covered(&self.project_line()).is_some() {
            if let Some(t) = self.branch_ticks.get(MAIN) {
                return t.clone();
            }
            if let Some(routes) = self.working_set().filter(|w| !w.is_empty()) {
                return Ticks {
                    routes,
                    every: false,
                    edit: true,
                };
            }
        }
        Ticks {
            routes: self.work_routes.clone(),
            every: false,
            edit: self.ticks_edit,
        }
    }

    /// What the user may edit on branch `info` (its record, when it is
    /// over routes, read). On a server joined the server decides each edit:
    /// here only what the user's role says.
    pub fn may_edit(&self, info: &LineInfo) -> MayEdit {
        let nothing = |why: String| MayEdit {
            nothing: Some(why),
            only: None,
        };
        if let Err(why) = self.may_write() {
            return nothing(format!("read-only: {why}"));
        }
        if self.remote.is_some() {
            return MayEdit::default();
        }
        let Some(s) = self.session() else {
            return nothing("no project".into());
        };
        let user = self.user_name();
        if info.protected && self.my_role() != Some(Role::Admin) {
            return nothing(
                "protected: changed by an admin, or by a branch of your own through a review"
                    .into(),
            );
        }
        let Ok(b) = s.route_branch(&info.name) else {
            return MayEdit::default();
        };
        let not_covered = format!(
            "branch {} does not cover it: it is read from main (Versions › Widen to route… \
             covers one more)",
            info.name
        );
        match s.membership(&user, &info.name) {
            Ok(Membership::Admin | Membership::Maker) => MayEdit {
                nothing: None,
                only: Some((b.covered, not_covered)),
            },
            Ok(Membership::Member(grants)) => MayEdit {
                nothing: None,
                only: Some((
                    grants
                        .iter()
                        .flat_map(|g| g.grant.routes.iter().cloned())
                        .filter(|r| b.covered.contains(r))
                        .collect(),
                    format!(
                        "{not_covered}, or no right on it was given to you ({} or an admin \
                         gives it)",
                        b.by
                    ),
                )),
            },
            Ok(Membership::Outside) => nothing(format!(
                "{}'s branch: {} or an admin gives you a right on it",
                b.by, b.by
            )),
            Err(e) => nothing(e.to_string()),
        }
    }

    /// The branch worked on as listed.
    fn branch_now(&self) -> Option<LineInfo> {
        let s = self.session()?;
        let name = s.current_line().to_owned();
        s.lines().ok()?.into_iter().find(|l| l.name == name)
    }

    /// Whether the ticks of the branch worked on are its user's working
    /// set in the project: a project edited here, on a branch that is not
    /// over routes (whose own routes are its working set) and that they may
    /// edit.
    fn ticks_are_the_working_set(&self) -> bool {
        self.remote.is_none()
            && self.branch_now().is_some_and(|b| {
                self.covered(&b.name).is_none() && self.may_edit(&b).nothing.is_none()
            })
    }

    /// Works on `routes` of the branch worked on from now on: calculated,
    /// and edited where the user may. Nothing is solved here (the views ask
    /// for what they draw). An error: the project could not be written;
    /// nothing is changed then.
    pub fn tick_routes(&mut self, routes: &BTreeSet<String>) -> Result<(), String> {
        let ticks = Ticks::of(routes, &self.all_routes(), true);
        self.put_ticks(&ticks)
    }

    /// The routes worked on (calculated) once `routes` are ticked
    /// ([`Model::tick_routes`]): none, every route.
    pub fn routes_ticked(&self, routes: &BTreeSet<String>) -> BTreeSet<String> {
        let all = self.all_routes();
        Self::calculated(&Ticks::of(routes, &all, true), &all)
    }

    /// The routes calculated for `ticks` among `all`: none, every route.
    fn calculated(ticks: &Ticks, all: &BTreeSet<String>) -> BTreeSet<String> {
        let routes = ticks.among(all);
        if routes.len() >= all.len() {
            BTreeSet::new()
        } else {
            routes
        }
    }

    /// [`Model::tick_routes`] of ticks kept: as calculated only when they
    /// were ([`Ticks::edit`]).
    pub(crate) fn put_ticks(&mut self, ticks: &Ticks) -> Result<(), String> {
        let all = self.all_routes();
        let routes = ticks.among(&all);
        if ticks.edit && self.ticks_are_the_working_set() {
            let set = (routes.len() < all.len()).then(|| routes.clone());
            if set != self.working_set() {
                self.set_working_set(set).map_err(|e| e.to_string())?;
            }
        }
        self.work_routes = Self::calculated(ticks, &all);
        self.every_route = self.work_routes.is_empty();
        self.routes_chosen_for_you = None;
        self.ticks_edit = ticks.edit;
        Ok(())
    }

    /// The routes edited now where they are not the routes calculated
    /// (an older choice, not made one yet): `None`: the same, or nothing
    /// edited here.
    pub fn edited_otherwise(&self) -> Option<Option<BTreeSet<String>>> {
        if !self.ticks_are_the_working_set() {
            return None;
        }
        let set = self.working_set();
        let calculated = (!self.work_routes.is_empty()).then(|| self.work_routes.clone());
        (set != calculated).then_some(set)
    }

    /// On a branch over routes, the refusal of an edit of what the branch
    /// covers but the user has not ticked — by the very rules of shared
    /// towers, with the ticked routes as the working set
    /// ([`ohl_session::Session::check_on_routes`]); `None`: none. (On any
    /// other branch the ticked routes are the working set kept in the
    /// project: the session refuses by itself.)
    pub(crate) fn unticked_refusal(
        &mut self,
        command: &ohl_session::Command,
    ) -> Option<ohl_session::SessionError> {
        let ticked = self.ticked_of_covered()?;
        let e = self.editing.as_mut().ok()?;
        let user = e.user.clone();
        e.session.check_on_routes(&user, command, &ticked).err()
    }

    /// Whether `command` will be refused for what it changes on a route not
    /// ticked (on a branch over routes), or not in the working set kept in
    /// the project: asked before anything is written for it.
    pub(crate) fn off_the_routes(&mut self, command: &ohl_session::Command) -> bool {
        if self.unticked_refusal(command).is_some() {
            return true;
        }
        if self.remote.is_some() {
            return false;
        }
        let (Some(set), Ok(e)) = (self.working_set(), self.editing.as_mut()) else {
            return false;
        };
        let user = e.user.clone();
        e.session.check_on_routes(&user, command, &set).is_err()
    }

    /// [`Model::unticked_refusal`] of the next undo (`redo`: redo): what
    /// it would change back.
    pub(crate) fn unticked_reversal(&mut self, redo: bool) -> Option<ohl_session::SessionError> {
        let ticked = self.ticked_of_covered()?;
        let line = self.project_line();
        let e = self.editing.as_mut().ok()?;
        let user = e.user.clone();
        let seq = if redo {
            e.session.redo_entry(&user, &line)
        } else {
            e.session.undo_entry(&user, &line)
        };
        e.session
            .check_reversal_on_routes(&user, seq.ok()??, &ticked)
            .err()
    }

    /// On a branch over routes of which some are not ticked: those ticked
    /// (the edits are held to them); none: nothing to hold them to here.
    fn ticked_of_covered(&self) -> Option<BTreeSet<String>> {
        if !self.ticks_edit || self.work_routes.is_empty() || self.remote.is_some() {
            return None;
        }
        let covered = self.covered(&self.project_line())?;
        let ticked: BTreeSet<String> = covered.intersection(&self.work_routes).cloned().collect();
        (ticked.len() < covered.len()).then_some(ticked)
    }

    /// A refusal of the project in the window's words: it speaks of the
    /// user's working set, the window of the routes ticked. `unticked`:
    /// refused for want of a tick, on a branch over routes
    /// ([`Model::unticked_refusal`]; else what it does not cover).
    pub(crate) fn in_ticks_words(&self, said: &str, unticked: bool) -> String {
        if !said.contains("working set") || self.remote.is_some() {
            return said.to_owned();
        }
        let branch = self.project_line();
        let (not, tick, with) = if self.covered(&branch).is_some() && !unticked {
            (
                format!("not covered by branch {branch}"),
                " (Versions › This branch › Widen to route…)",
                "on a branch that covers that route",
            )
        } else if self.ticks_edit {
            (
                format!("not ticked in {WINDOW}"),
                " (tick the route)",
                "with that route ticked",
            )
        } else {
            // Older choices: the routes edited are others than those ticked.
            (
                format!("not a route you edit ({WINDOW})"),
                " (tick the route)",
                "with that route ticked",
            )
        };
        let said = said.strip_prefix("refused: ").unwrap_or(said);
        let words = said
            .replace("with that route in the working set", with)
            .replace(" (plan §7.4)", "")
            .replace(" (add the route to your working set)", tick)
            .replace("not in your working set", &not);
        format!("not done: {words}")
    }

    /// Asks whether to work on more routes too when `command`, refused with
    /// `why`, would be let through by them ([`RouteAsked`]).
    pub(crate) fn ask_routes(&mut self, what: &str, command: &ohl_session::Command, why: &str) {
        if self.remote.is_some() {
            return;
        }
        let ticked = match self.covered(&self.project_line()) {
            Some(covered) if self.ticks_edit && !self.work_routes.is_empty() => covered
                .intersection(&self.work_routes)
                .cloned()
                .collect::<BTreeSet<_>>(),
            Some(covered) => covered,
            None => match self.working_set() {
                Some(w) => w,
                None => return,
            },
        };
        let may = self.branch_now().map(|b| self.may_edit(&b));
        let Ok(e) = &mut self.editing else {
            return;
        };
        let user = e.user.clone();
        let routes = e.session.routes_to_add(&user, command, &ticked);
        if routes.is_empty() || may.is_none_or(|m| routes.iter().any(|r| m.lock(r).is_some())) {
            return;
        }
        self.route_asked = Some(RouteAsked {
            what: what.to_owned(),
            why: why.trim_start_matches("not done: ").to_owned(),
            routes,
        });
    }

    /// Works on `more` routes too, besides those worked on: calculated and
    /// edited.
    pub fn work_on_too(&mut self, more: &BTreeSet<String>) -> Result<(), String> {
        let all = self.all_routes();
        // An older choice: the routes edited stay so.
        let mut edited: BTreeSet<String> = match self.working_set() {
            Some(w) if self.ticks_are_the_working_set() => w,
            _ => BTreeSet::new(),
        };
        edited.extend(more.iter().cloned());
        if self.work_routes.is_empty() {
            // Every route calculated already: the routes edited only.
            if self.ticks_are_the_working_set() {
                let set = (edited.len() < all.len()).then_some(edited);
                self.set_working_set(set).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let mut routes = self.work_routes.clone();
        routes.extend(edited);
        self.tick_routes(&routes)
    }
}
