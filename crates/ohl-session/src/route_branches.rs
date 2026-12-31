// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Branches over routes** (roadmap O17, *Versions per route*, R2;
//! ADR-0013): the work on a line done on a branch that names the routes
//! it covers, merged back into the mains of its routes all at once or by
//! merge group.
//!
//! - **A route branch** is a project line ([`crate::lines`]: its rows over
//!   the revision it starts from, nothing else stored) with a record: its
//!   maker, the **routes it covers** (where its users edit: the line is a
//!   branch over that working set, [`crate::shared::BranchScope`], so that
//!   an edit changing another route's own objects is refused by the rules
//!   of shared towers), the revision of the whole line its bases are taken
//!   at, a **base per route** (the route revision of each route at that
//!   revision, [`crate::route_histories`]), an optional **parent branch**
//!   (a stage), its state and the routes already merged.
//! - **What it changed** is read from the route histories alone: on each
//!   route, the branch head's route tree against the route's base (the
//!   cost of what differs); an object whose place in its list alone moved
//!   (its value the same) is no change (decided 2026-12-13: order-only
//!   changes ignored). The routes it changed but does not cover are
//!   the routes it **reaches** (through shared towers); routes are in one
//!   **merge group** when an object it changed lies on both.
//! - **Merged back** three-way per route (base: the branch's base on the
//!   route; ours: the route's main as it is now; theirs: the branch), the
//!   objects that differ on each side of the group's routes read alone and
//!   merged by the merge engine of whole states, laid over the main line
//!   and validated whole as a command is, then written as **one change**:
//!   a revision of the whole line with a route revision on every route it
//!   changes, each with the route's revision on the branch as second
//!   parent. **All at once** (the whole line's revision has the branch's
//!   head as second parent too) or **by merge group** (the routes merged
//!   leave the branch; the others stay open).
//! - **Bring in** the mains' changes: the whole line's merge into the
//!   branch (equal, route by route, to a merge per route: the branch
//!   changes only its routes), its bases moved to the main's heads.
//! - **Stages**: a branch made from another takes the parent's heads as
//!   bases, merges into it as a project line does, and into the mains
//!   only once its parent is merged. A branch **kept as a stage** is
//!   never merged; it is closed with a tag.
//! - **Alternatives** compared: the diff between two branches' heads, by
//!   route. **Overlaps** with the other open branches: the same object
//!   changed, an object deleted that the other's changed objects name,
//!   structures added by both within 1 m of each other.
//!
//! The records are kept in the project's settings (`ols_meta` key
//! `route_branches`, a JSON map by name): no table and no format step.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::route_histories::MODEL;
use crate::trees::{Differs, Side as TreeSide, hex};
use crate::versions::{
    Choices, Conflict, Diff, MAIN, Patch, State, diff, merge_states_with, settle_local, short,
};
use crate::{Kind, Role, Session, SessionError, refused};

/// The settings key of the route branches' records.
pub const ROUTE_BRANCHES_KEY: &str = "route_branches";

/// Structures added by two branches nearer than this overlap (m).
pub const NEAR_M: f64 = 1.0;

/// Where a route branch stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BranchState {
    /// Being worked on (and merged route by route meanwhile).
    Open,
    /// Kept as a stage: compared, checked and drawn, never merged.
    Stage,
    /// Merged into the mains of all the routes it changed.
    Merged,
    /// Dropped (its line kept until deleted).
    Dropped,
}

impl BranchState {
    /// The state's name.
    pub fn as_str(self) -> &'static str {
        match self {
            BranchState::Open => "open",
            BranchState::Stage => "kept as a stage",
            BranchState::Merged => "merged",
            BranchState::Dropped => "dropped",
        }
    }
}

/// A branch over routes: the record beside its project line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteBranch {
    /// Who made it.
    pub by: String,
    /// What the work is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The routes it covers.
    pub covered: BTreeSet<String>,
    /// The revision of the whole line its bases are taken at (made from,
    /// or last brought in).
    pub from: String,
    /// Per route, the route revision it starts from (the route's head at
    /// `from`; a route with none had no object then).
    pub bases: BTreeMap<String, String>,
    /// The branch it was made from (a stage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Where it stands.
    pub state: BranchState,
    /// The routes merged into their mains already.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub merged: BTreeSet<String>,
}

/// What a branch changed on one route against its base.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteWork {
    /// Objects added (by key).
    pub added: Vec<(Kind, String)>,
    /// Objects changed.
    pub changed: Vec<(Kind, String)>,
    /// Objects deleted.
    pub deleted: Vec<(Kind, String)>,
    /// Library files changed (the model's own history only).
    pub libraries: usize,
    /// Whether the route's main moved since the base (bring in).
    pub behind: bool,
}

impl RouteWork {
    /// Whether nothing changed on the route.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.changed.is_empty()
            && self.deleted.is_empty()
            && self.libraries == 0
    }

    /// The objects changed, added or deleted.
    pub fn keys(&self) -> impl Iterator<Item = &(Kind, String)> {
        self.added
            .iter()
            .chain(self.changed.iter())
            .chain(self.deleted.iter())
    }
}

/// What a branch changed, route by route (its committed head against its
/// bases).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BranchWork {
    /// The branch's head revision (none: nothing committed).
    pub head: Option<String>,
    /// Per route changed (or behind its main): what changed.
    pub routes: BTreeMap<String, RouteWork>,
    /// The routes it changed without covering them (through shared
    /// towers).
    pub reached: BTreeSet<String>,
    /// Its merge groups: routes sharing an object it changed, together.
    pub groups: Vec<BTreeSet<String>>,
    /// Whether the line holds changes not committed (not counted here).
    pub uncommitted: bool,
}

impl BranchWork {
    /// The routes it changed.
    pub fn changed_routes(&self) -> BTreeSet<String> {
        self.routes
            .iter()
            .filter(|(_, w)| !w.is_empty())
            .map(|(r, _)| r.clone())
            .collect()
    }
}

/// Merging a route branch into the mains, worked out.
#[derive(Debug, Clone)]
pub struct RouteMergePlan {
    /// The routes merged.
    pub routes: BTreeSet<String>,
    /// Whether every route the branch changed is merged (the whole line's
    /// revision then has the branch's head as second parent).
    pub all: bool,
    /// The main line's revision.
    pub ours: String,
    /// The branch's head.
    pub theirs: String,
    /// The objects merged (those that differ on either side on the
    /// group's routes).
    pub keys: BTreeSet<(Kind, String)>,
    /// Whether library files are merged too.
    pub libraries: bool,
    /// Conflicts (settled or not).
    pub conflicts: Vec<Conflict>,
    /// What the merge changes in the main line.
    pub changes: Diff,
    /// Why the merged line is not valid, if it is not.
    pub problem: Option<String>,
    /// Notes (places settled, …).
    pub notes: Vec<String>,
    /// The main line's state after the merge.
    pub merged: State,
    /// Per route merged: the branch's route revision (the route
    /// revision's second parent).
    pub route_parents: BTreeMap<String, String>,
}

impl RouteMergePlan {
    /// The conflicts not settled.
    pub fn unresolved(&self) -> Vec<&Conflict> {
        self.conflicts
            .iter()
            .filter(|c| c.chosen.is_none())
            .collect()
    }
}

/// A route branch merged.
#[derive(Debug, Clone)]
pub struct RouteMergeOutcome {
    /// The revision of the whole line written (one change).
    pub revision: crate::versions::Revision,
    /// The routes merged.
    pub routes: BTreeSet<String>,
    /// Whether the branch is merged whole now.
    pub all: bool,
    /// The main line's working state's change (a logged command), if
    /// any.
    pub applied: Option<crate::Applied>,
    /// Library files changed in the main line's working state.
    pub libraries_changed: bool,
}

/// How two open branches overlap.
#[derive(Debug, Clone, PartialEq)]
pub enum Overlap {
    /// Both changed (or deleted) this object.
    Same((Kind, String)),
    /// One deleted the first object, the other's changed second one names
    /// it.
    Uses {
        /// The object deleted.
        deleted: (Kind, String),
        /// The other's object naming it.
        by: (Kind, String),
    },
    /// Structures added by each, nearer than [`NEAR_M`] (distance, m).
    Near {
        /// This branch's structure.
        ours: String,
        /// The other's.
        theirs: String,
        /// Their distance (m).
        distance: f64,
    },
}

/// The overlaps of a branch with another open branch.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlaps {
    /// The other branch.
    pub branch: String,
    /// What overlaps.
    pub overlaps: Vec<Overlap>,
}

/// What [`Session::refresh_route_branch`] read live.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveRead {
    /// The routes taken from their mains now.
    pub live: BTreeSet<String>,
    /// The objects taken.
    pub objects: usize,
    /// The routes behind their mains held at their base, with why.
    pub held: BTreeMap<String, String>,
}

/// Two branches compared (alternatives).
#[derive(Debug, Clone)]
pub struct Comparison {
    /// The diff from the first branch's head to the second's.
    pub diff: Diff,
    /// Per route either changed: the objects that differ between them.
    pub routes: BTreeMap<String, usize>,
}

impl Session {
    /// The route branches' records, by name.
    pub fn route_branches(&self) -> Result<BTreeMap<String, RouteBranch>, SessionError> {
        match self.conn.meta(ROUTE_BRANCHES_KEY)? {
            Some(text) => serde_json::from_str(&text)
                .map_err(|e| SessionError::Store(format!("route branches: {e}"))),
            None => Ok(BTreeMap::new()),
        }
    }

    /// Route branch `name`'s record.
    pub fn route_branch(&self, name: &str) -> Result<RouteBranch, SessionError> {
        self.route_branches()?
            .remove(name)
            .ok_or_else(|| refused(format!("no branch over routes \"{name}\"")))
    }

    fn write_route_branches(
        &self,
        all: &BTreeMap<String, RouteBranch>,
    ) -> Result<(), SessionError> {
        if all.is_empty() {
            self.conn.delete_meta(ROUTE_BRANCHES_KEY)
        } else {
            let text = serde_json::to_string(all).expect("serialises");
            self.conn.set_meta(ROUTE_BRANCHES_KEY, &text)
        }
    }

    fn put_route_branch(&self, name: &str, b: RouteBranch) -> Result<(), SessionError> {
        let mut all = self.route_branches()?;
        all.insert(name.to_owned(), b);
        self.write_route_branches(&all)
    }

    /// The routes of the line worked on, checked: each must exist.
    fn known_routes(&self, routes: &BTreeSet<String>) -> Result<(), SessionError> {
        if routes.is_empty() {
            return Err(refused("a branch over routes covers at least one route"));
        }
        if let Some(x) = routes
            .iter()
            .find(|x| !self.line.routes.iter().any(|y| y.id == **x))
        {
            return Err(refused(format!("no route {x}")));
        }
        Ok(())
    }

    /// Who may change route branch `name`'s record: its maker or an admin.
    fn check_branch_maker(
        &self,
        user: &str,
        name: &str,
        b: &RouteBranch,
    ) -> Result<(), SessionError> {
        // On a network (R5) the server decided it (manage rights on the
        // branch: its maker, its routes' admins).
        let outside = self.branch_rules_outside().is_some();
        if !outside && b.by != user && self.role(user)? != Some(Role::Admin) {
            return Err(refused(format!(
                "branch \"{name}\" is {}'s: only they or an admin change it",
                b.by
            )));
        }
        Ok(())
    }

    /// Makes branch `name` over `routes` from `from`: `main` (the routes'
    /// mains now), a tag or revision, or another route branch (a stage:
    /// its head; the parent's changes committed). Its project line is
    /// `user`'s and starts at that revision (rows over it only); its bases
    /// are the route heads there. Not selected.
    pub fn create_route_branch(
        &mut self,
        user: &str,
        name: &str,
        routes: &BTreeSet<String>,
        from: &str,
        description: &str,
    ) -> Result<RouteBranch, SessionError> {
        self.require(user, Role::Designer)?;
        if !self.conn.route_histories() {
            return Err(refused(
                "branches over routes need route histories (a project of session schema 8)",
            ));
        }
        self.known_routes(routes)?;
        let all = self.route_branches()?;
        if all.contains_key(name) || self.is_line(name) {
            return Err(refused(format!("\"{name}\" exists already")));
        }
        let (rev, parent) = match all.get(from) {
            Some(p) => {
                if p.state != BranchState::Open && p.state != BranchState::Stage {
                    return Err(refused(format!(
                        "branch \"{from}\" is {}",
                        p.state.as_str()
                    )));
                }
                if self.has_uncommitted(from)? {
                    return Err(refused(format!(
                        "branch \"{from}\" has changes not committed: commit them first"
                    )));
                }
                let rev = self
                    .branch_revision(from)?
                    .ok_or_else(|| refused(format!("branch \"{from}\" has no revision")))?;
                (rev, Some(from.to_owned()))
            }
            None => (self.resolve_revision(from)?, None),
        };
        // The route heads there (derived first if the history is older).
        self.sync_route_histories()?;
        let heads = self.heads_at(&*self.conn, &rev, &Default::default())?;
        let record = RouteBranch {
            by: user.to_owned(),
            description: description.trim().to_owned(),
            covered: routes.clone(),
            from: rev.clone(),
            bases: heads.into_iter().map(|(r, (id, _))| (r, id)).collect(),
            parent,
            state: BranchState::Open,
            merged: BTreeSet::new(),
        };
        self.create_line(user, name, &rev)?;
        self.set_branch_scope(
            user,
            name,
            Some(crate::shared::BranchScope {
                by: user.to_owned(),
                routes: routes.clone(),
                team: Vec::new(),
            }),
        )?;
        self.put_route_branch(name, record.clone())?;
        let list: Vec<&str> = routes.iter().map(String::as_str).collect();
        self.audit(
            user,
            name,
            "made",
            &format!("over {} from {from}", list.join(", ")),
        )?;
        Ok(record)
    }

    /// Widens branch `name` to `route`: its maker or an admin. The route's
    /// base stays the branch's (its line holds the route as at `from`;
    /// bring in for the main's changes since). Its members' grants are not
    /// extended (O17, R4): [`Session::branch_grants_without`] lists them,
    /// [`Session::extend_branch_grant`] extends one ticked.
    pub fn widen_route_branch(
        &mut self,
        user: &str,
        name: &str,
        route: &str,
    ) -> Result<(), SessionError> {
        let mut b = self.route_branch(name)?;
        self.check_branch_maker(user, name, &b)?;
        self.known_routes(&[route.to_owned()].into())?;
        if !b.covered.insert(route.to_owned()) {
            return Ok(());
        }
        self.set_route_scope(user, name, &b)?;
        self.put_route_branch(name, b)?;
        let asked = self.branch_grants_without(name, route)?.len();
        self.audit(
            user,
            name,
            "widened",
            &format!(
                "to {}{}",
                crate::branch_rights::route_words(route),
                if asked == 0 {
                    String::new()
                } else {
                    format!(" ({asked} grant(s) not extended)")
                }
            ),
        )
    }

    /// Narrows branch `name`: `route` taken off the routes it covers;
    /// refused when the branch changed the route (merge or undo that
    /// first) or it is the last.
    pub fn narrow_route_branch(
        &mut self,
        user: &str,
        name: &str,
        route: &str,
    ) -> Result<(), SessionError> {
        let mut b = self.route_branch(name)?;
        self.check_branch_maker(user, name, &b)?;
        if !b.covered.contains(route) {
            return Ok(());
        }
        let work = self.route_branch_work(name)?;
        if work.routes.get(route).is_some_and(|w| !w.is_empty()) {
            return Err(refused(format!(
                "branch \"{name}\" changed route {route}: merge or undo that first"
            )));
        }
        if b.covered.len() == 1 {
            return Err(refused("a branch over routes covers at least one route"));
        }
        b.covered.remove(route);
        self.set_route_scope(user, name, &b)?;
        self.put_route_branch(name, b)?;
        self.audit(
            user,
            name,
            "narrowed",
            &format!("{} taken off", crate::branch_rights::route_words(route)),
        )
    }

    fn set_route_scope(
        &mut self,
        user: &str,
        name: &str,
        b: &RouteBranch,
    ) -> Result<(), SessionError> {
        let scope = crate::shared::BranchScope {
            by: b.by.clone(),
            routes: b.covered.clone(),
            team: self
                .branch_scope(name)
                .map(|s| s.team.clone())
                .unwrap_or_default(),
        };
        // (The maker's or an admin's act: given as the record's maker.)
        let by = if self.role(user)? == Some(Role::Admin) {
            user.to_owned()
        } else {
            b.by.clone()
        };
        self.set_branch_scope(&by, name, Some(scope))
    }

    /// Sets branch `name`'s state: kept as a stage, open again, or
    /// dropped (its maker or an admin; a merged branch stays merged).
    pub fn set_route_branch_state(
        &mut self,
        user: &str,
        name: &str,
        state: BranchState,
    ) -> Result<(), SessionError> {
        let mut b = self.route_branch(name)?;
        self.check_branch_maker(user, name, &b)?;
        if b.state == BranchState::Merged || state == BranchState::Merged {
            return Err(refused(format!(
                "branch \"{name}\" is {}: its state is set by merging",
                b.state.as_str()
            )));
        }
        b.state = state;
        self.put_route_branch(name, b)?;
        self.audit(user, name, state.as_str(), "")
    }

    /// Closes stage `name` with a tag `tag` at its head (built): the tag
    /// made, the branch dropped.
    pub fn close_stage(&mut self, user: &str, name: &str, tag: &str) -> Result<(), SessionError> {
        let b = self.route_branch(name)?;
        if b.state != BranchState::Stage {
            return Err(refused(format!("branch \"{name}\" is not kept as a stage")));
        }
        let head = self
            .branch_revision(name)?
            .ok_or_else(|| refused(format!("branch \"{name}\" has no revision")))?;
        self.tag(user, tag, Some(&head), &format!("stage {name} closed"))?;
        self.set_route_branch_state(user, name, BranchState::Dropped)?;
        self.audit(user, name, "closed", &format!("with tag {tag}"))
    }

    /// The route trees of a branch's bases: per route, the base's tree
    /// (none: the route had no object then).
    pub(crate) fn base_trees(
        &self,
        b: &RouteBranch,
    ) -> Result<BTreeMap<String, String>, SessionError> {
        let mut out = BTreeMap::new();
        for (route, id) in &b.bases {
            // (Its tree alone: the change it was made in is not read. Every
            // branch has a base for each route, mostly the same ones: what
            // was read is kept, a revision never changes.)
            let kept = self.pages_lock().base_trees.get(id).cloned();
            let tree = match kept {
                Some(t) => t,
                None => {
                    let t = match self.conn.route_revision(id)? {
                        Some(r) => r.tree,
                        None => self.route_revision(id)?.tree,
                    };
                    self.pages_lock().base_trees.insert(id.clone(), t.clone());
                    t
                }
            };
            out.insert(route.clone(), tree);
        }
        Ok(out)
    }

    /// The tree of an empty route.
    fn empty_route_tree(&self) -> Result<String, SessionError> {
        let text = crate::trees::root_text(None, &BTreeMap::new());
        let h = hex(&crate::trees::sha(&text));
        if self.conn.blob(&h)?.is_none() {
            Self::write_blobs(&*self.conn, &[(h.clone(), text)])?;
        }
        Ok(h)
    }

    /// Per route of `routes`: what differs between tree `a` and tree `b`
    /// of the route (either missing: the empty tree).
    pub(crate) fn route_diffs(
        &self,
        routes: &BTreeSet<String>,
        a: &BTreeMap<String, String>,
        b: &BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, Differs>, SessionError> {
        let mut out = BTreeMap::new();
        let mut empty = None;
        for route in routes {
            let (x, y) = (a.get(route), b.get(route));
            if x == y {
                out.insert(route.clone(), Differs::default());
                continue;
            }
            let mut tree = |t: Option<&String>| -> Result<String, SessionError> {
                match t {
                    Some(t) => Ok(t.clone()),
                    None => {
                        if empty.is_none() {
                            empty = Some(self.empty_route_tree()?);
                        }
                        Ok(empty.clone().expect("made"))
                    }
                }
            };
            let (x, y) = (tree(x)?, tree(y)?);
            out.insert(
                route.clone(),
                self.differs(TreeSide::Stored(&x), TreeSide::Stored(&y))?,
            );
        }
        Ok(out)
    }

    /// What branch `name` changed, route by route: its committed head's
    /// route trees against its bases (the routes merged already left out
    /// until the next bring in), the routes it reaches and its merge
    /// groups.
    pub fn route_branch_work(&self, name: &str) -> Result<BranchWork, SessionError> {
        let b = self.route_branch(name)?;
        let mut work = BranchWork {
            uncommitted: self.has_uncommitted(name)?,
            ..BranchWork::default()
        };
        let Some(head) = self.branch_revision(name)? else {
            return Ok(work);
        };
        work.head = Some(head.clone());
        let heads = crate::route_histories::tree_heads(&self.heads_at(
            &*self.conn,
            &head,
            &Default::default(),
        )?);
        let mains = self.main_trees()?;
        let bases = self.base_trees(&b)?;
        let mut routes: BTreeSet<String> = bases.keys().chain(heads.keys()).cloned().collect();
        routes.retain(|r| !b.merged.contains(r));
        let diffs = self.route_diffs(&routes, &bases, &heads)?;
        for (route, d) in diffs {
            let mut w = RouteWork {
                libraries: d.libraries.len(),
                behind: mains.get(&route) != bases.get(&route),
                ..RouteWork::default()
            };
            for (key, (was, now)) in d.objects {
                match (was, now) {
                    (None, Some(_)) => w.added.push(key),
                    (Some(_), None) => w.deleted.push(key),
                    // Moved in its list only: no change of the object,
                    // the route neither changed nor reached by it.
                    _ if crate::trees::same_value(was, now) => {}
                    _ => w.changed.push(key),
                }
            }
            if !w.is_empty() || w.behind {
                work.routes.insert(route, w);
            }
        }
        work.reached = work
            .changed_routes()
            .into_iter()
            .filter(|r| !b.covered.contains(r) && r != MODEL)
            .collect();
        work.groups = groups(&work);
        Ok(work)
    }

    /// The routes' mains: per route, its main's tree.
    fn main_trees(&self) -> Result<BTreeMap<String, String>, SessionError> {
        match self.branch_revision(MAIN)? {
            Some(m) => Ok(crate::route_histories::tree_heads(&self.heads_at(
                &*self.conn,
                &m,
                &Default::default(),
            )?)),
            None => Ok(BTreeMap::new()),
        }
    }

    /// Works out merging branch `name` into the mains of `routes` (none:
    /// every route it changed, all at once), changing nothing. From the
    /// main line, its changes committed; the branch's committed.
    pub fn route_merge_plan(
        &self,
        name: &str,
        routes: Option<&BTreeSet<String>>,
        choices: &Choices,
    ) -> Result<RouteMergePlan, SessionError> {
        let b = self.route_branch(name)?;
        if self.current != MAIN {
            return Err(refused(
                "a branch over routes is merged into the mains from the main line",
            ));
        }
        match b.state {
            BranchState::Open => {}
            s => return Err(refused(format!("branch \"{name}\" is {}", s.as_str()))),
        }
        if let Some(p) = &b.parent {
            let open = self
                .route_branches()?
                .get(p)
                .is_some_and(|x| x.state != BranchState::Merged);
            if open {
                return Err(refused(format!(
                    "branch \"{name}\" is a stage of \"{p}\": merge it into \"{p}\", or \
                     merge \"{p}\" first"
                )));
            }
        }
        let work = self.route_branch_work(name)?;
        if work.uncommitted {
            return Err(refused(format!(
                "branch \"{name}\" has changes not committed: commit them first"
            )));
        }
        let theirs = work
            .head
            .clone()
            .ok_or_else(|| refused(format!("branch \"{name}\" has no revision")))?;
        let ours = self
            .branch_revision(MAIN)?
            .ok_or_else(|| refused("the main line has no revision"))?;
        let changed = work.changed_routes();
        if changed.is_empty() {
            return Err(refused(format!(
                "branch \"{name}\" changed nothing to merge"
            )));
        }
        let group: BTreeSet<String> = match routes {
            None => changed.clone(),
            Some(asked) => {
                let mut g = BTreeSet::new();
                for r in asked {
                    if !changed.contains(r) {
                        return Err(refused(format!(
                            "branch \"{name}\" changed nothing on route {r}"
                        )));
                    }
                    // A route's whole merge group with it.
                    let whole = work
                        .groups
                        .iter()
                        .find(|x| x.contains(r))
                        .cloned()
                        .unwrap_or_else(|| [r.clone()].into());
                    if !whole.iter().all(|x| asked.contains(x)) {
                        return Err(refused(format!(
                            "routes {} share objects branch \"{name}\" changed: merged together",
                            whole.iter().cloned().collect::<Vec<_>>().join(", ")
                        )));
                    }
                    g.extend(whole);
                }
                g
            }
        };
        let all = group == changed;
        // What differs on each side, route by route.
        let bases = self.base_trees(&b)?;
        let heads_b = self.heads_at(&*self.conn, &theirs, &Default::default())?;
        let heads_m = self.heads_at(&*self.conn, &ours, &Default::default())?;
        // (The model's own history read too: an object a side took off
        // every route — a structure renamed, its new id on no route yet —
        // is merged with what the other side changed.)
        let mut read: BTreeSet<String> = group.clone();
        read.insert(MODEL.to_owned());
        let d_t = self.route_diffs(&read, &bases, &crate::route_histories::tree_heads(&heads_b))?;
        let d_o = self.route_diffs(&read, &bases, &crate::route_histories::tree_heads(&heads_m))?;
        let mut keys: BTreeSet<(Kind, String)> = BTreeSet::new();
        let mut at_base = Differs::default();
        // Library files merged when the branch changed some.
        let libraries = d_t.values().any(|d| !d.libraries.is_empty());
        for d in d_t.values().chain(d_o.values()) {
            for (k, (was, _)) in &d.objects {
                keys.insert(k.clone());
                if was.is_some() {
                    at_base.objects.insert(k.clone(), (*was, None));
                }
            }
        }
        // The three sides of those objects: the base as the routes' bases
        // hold it (an object on none of them then: as the revision the
        // bases are taken at holds it), ours the main line's working
        // state, theirs the branch's line.
        let unknown: BTreeSet<(Kind, String)> = keys
            .iter()
            .filter(|k| !at_base.objects.contains_key(*k))
            .cloned()
            .collect();
        if !unknown.is_empty() {
            let from_tree = self.revision(&b.from)?.tree;
            for (k, e) in self.stored_entries(&from_tree, &unknown)? {
                at_base.objects.insert(k, (Some(e), None));
            }
        }
        let (mut base_s, _) = self.partial_states(&at_base, None, None)?;
        let working = self.working_state()?;
        let branch_objects = self.line_objects_named(name)?;
        let mut ours_s = State::default();
        let mut theirs_s = State::default();
        for k in &keys {
            if let Some(v) = working.objects.get(k) {
                ours_s.objects.insert(k.clone(), v.clone());
            }
            if let Some(o) = branch_objects.get(k) {
                theirs_s.objects.insert(k.clone(), (o.ord, o.value.clone()));
            }
        }
        // An object only joining or leaving a route, the same on all three
        // sides, is no change to merge.
        keys.retain(|k| {
            let (b0, o, t) = (
                base_s.objects.get(k),
                ours_s.objects.get(k),
                theirs_s.objects.get(k),
            );
            let same = b0 == o && o == t;
            if same {
                base_s.objects.remove(k);
                ours_s.objects.remove(k);
                theirs_s.objects.remove(k);
            }
            !same
        });
        if libraries {
            base_s.libraries = self.revision_libraries(&b.from)?;
            ours_s.libraries.clone_from(&working.libraries);
            theirs_s.libraries = State::of_objects(branch_objects).libraries;
        }
        let (part, mut conflicts) =
            merge_states_with(&base_s, &ours_s, &theirs_s, &Patch::new(), choices);
        // (Objects given another id by the merge itself, a side having
        // renumbered.)
        for k in part.objects.keys() {
            if keys.insert(k.clone()) && working.objects.contains_key(k) {
                return Err(refused(format!(
                    "branch \"{name}\" and the main line renumbered objects, and {} {} is \
                     another one on a route not merged here: merge the whole branch",
                    k.0.as_str(),
                    k.1
                )));
            }
        }
        let mut merged = working.clone();
        for k in &keys {
            match part.objects.get(k) {
                Some(v) => merged.objects.insert(k.clone(), v.clone()),
                None => merged.objects.remove(k),
            };
        }
        if libraries {
            merged.libraries = part.libraries;
        }
        crate::shared::connection_conflicts(
            &base_s,
            &ours_s,
            &theirs_s,
            &mut merged,
            &mut conflicts,
            choices,
            self.shared_rules_in_use(),
        );
        let mut notes = Vec::new();
        let mut plan = RouteMergePlan {
            routes: group.clone(),
            all,
            ours,
            theirs,
            keys,
            libraries,
            conflicts,
            changes: Diff::default(),
            problem: None,
            notes: Vec::new(),
            merged,
            route_parents: group
                .iter()
                .filter_map(|r| heads_b.get(r).map(|(id, _)| (r.clone(), id.clone())))
                .collect(),
        };
        if plan.unresolved().is_empty() {
            plan.problem = settle_local(&mut plan.merged, &plan.keys, &mut notes);
            if plan.problem.is_none() && plan.libraries {
                plan.problem = plan.merged.line().err().map(|e| e.to_string());
            }
        }
        let same = self.same_routes_of(name, None)?;
        let of = self.brought_by(name, &plan.theirs)?;
        let said = self.releases_said(&plan.merged, same.as_ref(), &of)?;
        let said = if plan.libraries {
            said
        } else {
            said.of_objects_only()
        };
        notes.extend(said.notes());
        plan.notes = notes;
        plan.changes = if plan.libraries {
            diff(&working, &plan.merged)
        } else {
            diff(&working.only(&plan.keys), &plan.merged.only(&plan.keys))
        };
        Ok(plan)
    }

    /// The revisions a merge of branch `name` with head `theirs` brings a
    /// state of: what it changed since it was made.
    fn brought_by(
        &self,
        name: &str,
        theirs: &str,
    ) -> Result<crate::held_releases::Brought, SessionError> {
        let from = self.route_branch(name)?.from;
        Ok(crate::held_releases::Brought::since(theirs, Some(&from)))
    }

    /// The library files of revision `rev` (texts).
    fn revision_libraries(
        &self,
        rev: &str,
    ) -> Result<BTreeMap<(String, String), String>, SessionError> {
        let tree = self.stored_tree(&self.revision(rev)?.tree)?;
        let mut out = BTreeMap::new();
        for (k, h) in tree.libraries() {
            out.insert(k.clone(), self.read_blob(&hex(h))?);
        }
        Ok(out)
    }

    /// Merges branch `name` into the mains of `routes` (none: all at
    /// once), as [`Session::route_merge_plan`] works it out: one change
    /// (a revision of the main line, a route revision on each route it
    /// changes with the branch's route revision as second parent). Refused
    /// with unsettled conflicts or an invalid merged line. The routes
    /// merged leave the branch; merged whole, it is `merged`.
    pub fn merge_route_branch(
        &mut self,
        user: &str,
        name: &str,
        routes: Option<&BTreeSet<String>>,
        message: Option<&str>,
        choices: &Choices,
    ) -> Result<RouteMergeOutcome, SessionError> {
        self.require(user, Role::Designer)?;
        self.require_unrestricted(user)?;
        // Its maker, a member or an admin merges it (O17, R4).
        self.check_branch_work(user, name)?;
        self.require_clean()?;
        let plan = self.route_merge_plan(name, routes, choices)?;
        // Into a protected main: each route's part approved (R4).
        let approved = self.check_route_approvals(user, name, &plan.routes)?;
        self.check_branch_write(user, MAIN, approved)?;
        let unresolved = plan.unresolved();
        if !unresolved.is_empty() {
            let list: Vec<String> = unresolved.iter().map(|c| c.key.clone()).collect();
            return Err(refused(format!(
                "{} conflict(s) to settle (choose ours or theirs for each): {}",
                list.len(),
                list.join(", ")
            )));
        }
        if let Some(p) = &plan.problem {
            return Err(refused(format!("the merged line is not valid: {p}")));
        }
        let list = plan.routes.iter().cloned().collect::<Vec<_>>().join(", ");
        let note = format!(
            "merge branch {name} ({}) into the mains of {list}",
            short(&plan.theirs)
        );
        let message = message
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if plan.all {
                    format!("Merge branch {name}")
                } else {
                    format!("Merge branch {name}: routes {list}")
                }
            });
        let parents = if plan.all {
            vec![plan.ours.clone(), plan.theirs.clone()]
        } else {
            vec![plan.ours.clone()]
        };
        let mut record = self.route_branch(name)?;
        // The working set of the merge: the routes it merges, those the
        // branch still covers and those merged already (a shared object
        // settled with them); the other routes reached get their notices.
        let mut covered = record.covered.clone();
        covered.extend(plan.routes.iter().cloned());
        covered.extend(record.merged.iter().cloned());
        let kept_routes = self.merge_routes.replace(Some(covered));
        // Approved per route (R4): as a review's merge into a protected line.
        let kept_approved = std::mem::replace(&mut self.approved_merge, approved);
        let same = self.same_routes_of(name, None)?;
        let kept_same = std::mem::replace(&mut self.same_routes, same);
        self.route_parents = Some(plan.route_parents.clone());
        let of = self.brought_by(name, &plan.theirs)?;
        let out = self.unit(|s| {
            let (applied, libraries_changed) = if plan.libraries {
                s.set_working(user, &plan.merged, &note, &of)?
            } else {
                s.set_working_on(user, &plan.merged, &plan.keys, &note, &of)?
            };
            let revision = s.write_revision(user, parents, &message, Some(MAIN))?;
            record.merged.extend(plan.routes.iter().cloned());
            if plan.all {
                record.state = BranchState::Merged;
            } else {
                // The routes merged leave the branch (edited again after
                // the next bring in, which moves their bases on).
                for r in &plan.routes {
                    record.covered.remove(r);
                }
                if !record.covered.is_empty() {
                    s.set_route_scope(user, name, &record)?;
                }
            }
            s.put_route_branch(name, record)?;
            Ok((revision, applied, libraries_changed))
        });
        self.route_parents = None;
        self.same_routes = kept_same;
        self.merge_routes = kept_routes;
        self.approved_merge = kept_approved;
        let (revision, applied, libraries_changed) = out?;
        let list: Vec<String> = plan
            .routes
            .iter()
            .map(|r| crate::branch_rights::route_words(r))
            .collect();
        if plan.all
            && let Some(id) = self.conn.open_review(name, MAIN)?
        {
            self.conn.set_review_state(id, "merged")?;
            self.conn
                .add_review_note(id, user, "merge", &list.join(", "))?;
        }
        self.audit(
            user,
            name,
            "merged",
            &format!(
                "{} into the mains of {} ({})",
                if plan.all { "whole" } else { "a group" },
                list.join(", "),
                short(&revision.id)
            ),
        )?;
        Ok(RouteMergeOutcome {
            revision,
            routes: plan.routes,
            all: plan.all,
            applied,
            libraries_changed,
        })
    }

    /// Brings the mains' changes (a stage: its parent's) into branch
    /// `name`, the line worked on: the whole line's merge into it (the
    /// branch changes only its routes, so it is the merge of each route),
    /// its bases moved to the heads brought in.
    pub fn bring_in_route_branch(
        &mut self,
        user: &str,
        name: &str,
        choices: &Choices,
    ) -> Result<crate::versions::MergeOutcome, SessionError> {
        let mut b = self.route_branch(name)?;
        if self.current != name {
            return Err(refused(format!(
                "bring in from branch \"{name}\": work on it first"
            )));
        }
        self.check_branch_work(user, name)?;
        let from = match &b.parent {
            Some(p)
                if self
                    .route_branches()?
                    .get(p)
                    .is_some_and(|x| x.state != BranchState::Merged) =>
            {
                p.clone()
            }
            _ => MAIN.to_owned(),
        };
        let at = self
            .branch_revision(&from)?
            .ok_or_else(|| refused(format!("\"{from}\" has no revision")))?;
        // The routes it reads live brought to their mains first: their
        // objects then agree with the mains' (no conflict on them).
        if from == MAIN {
            self.refresh_route_branch(user, name)?;
        }
        let out = self.bring_in(user, &from, choices)?;
        let heads = self.heads_at(&*self.conn, &at, &Default::default())?;
        b.from = at;
        b.bases = heads.into_iter().map(|(r, (id, _))| (r, id)).collect();
        if from == MAIN {
            b.merged.clear();
        }
        self.put_route_branch(name, b)?;
        Ok(out)
    }

    /// Reads the routes branch `name` does not cover live (R2's question
    /// 21, with R3): each route it neither covers, changed nor merged
    /// whose main moved on since its base, and none of whose objects
    /// changed there lies on a route held at its base, is taken from its
    /// main as it is now into the branch's working state — one entry of
    /// kind `live` in the log (not undone by undo), no revision — and its
    /// base moves to its main's head. Called when the branch is worked on
    /// ([`Session::checkout`]) and before it brings in. Returns the routes
    /// read live now and those held at their base with why.
    pub fn refresh_route_branch(
        &mut self,
        user: &str,
        name: &str,
    ) -> Result<LiveRead, SessionError> {
        let mut out = LiveRead::default();
        if !self.conn.route_histories() {
            return Ok(out);
        }
        let mut b = self.route_branch(name)?;
        if !matches!(b.state, BranchState::Open | BranchState::Stage) {
            return Ok(out);
        }
        let Some(main) = self.branch_revision(MAIN)? else {
            return Ok(out);
        };
        let mains = self.heads_at(&*self.conn, &main, &Default::default())?;
        let changed = self.changed_routes_of(name, &b)?;
        let all: BTreeSet<String> = mains.keys().chain(b.bases.keys()).cloned().collect();
        let mut candidates: BTreeSet<String> = all
            .iter()
            .filter(|r| {
                r.as_str() != MODEL
                    && !b.covered.contains(*r)
                    && !b.merged.contains(*r)
                    && b.bases.get(*r) != mains.get(*r).map(|x| &x.0)
            })
            .cloned()
            .collect();
        for r in &candidates {
            if changed.contains(r) {
                out.held
                    .insert(r.clone(), "changed by the branch".to_owned());
            }
        }
        candidates.retain(|r| !changed.contains(r));
        if candidates.is_empty() {
            return Ok(out);
        }
        let bases = self.base_trees(&b)?;
        let main_trees = crate::route_histories::tree_heads(&mains);
        let diffs = self.route_diffs(&candidates, &bases, &main_trees)?;
        // A route whose objects changed on main lie on a route held at its
        // base too is held as well (its objects read one way only).
        loop {
            let held_routes: Vec<&String> =
                all.iter().filter(|r| !candidates.contains(*r)).collect();
            let wanted: BTreeSet<(Kind, String)> = candidates
                .iter()
                .flat_map(|r| diffs[r].objects.keys().cloned())
                .collect();
            let mut found: BTreeSet<(Kind, String)> = BTreeSet::new();
            for r in held_routes {
                for t in [bases.get(r), main_trees.get(r)].into_iter().flatten() {
                    found.extend(self.stored_entries(t, &wanted)?.into_keys());
                }
            }
            let before = candidates.len();
            candidates.retain(|r| {
                let shared = diffs[r].objects.keys().any(|k| found.contains(k));
                if shared {
                    out.held.insert(
                        r.clone(),
                        "shares objects with a route held at its base".to_owned(),
                    );
                }
                !shared
            });
            if candidates.len() == before {
                break;
            }
        }
        if candidates.is_empty() {
            return Ok(out);
        }
        let mut d = Differs::default();
        for r in &candidates {
            for (k, v) in &diffs[r].objects {
                d.objects.insert(k.clone(), *v);
            }
        }
        let keys: BTreeSet<(Kind, String)> = d.objects.keys().cloned().collect();
        let (_, target) = self.partial_states(&d, None, None)?;
        let list = candidates.iter().cloned().collect::<Vec<_>>().join(", ");
        let note = format!("routes {list} read live from their mains");
        self.with_line(name, |s| {
            let same = s.same_routes_of(MAIN, None)?;
            s.unit(|s| {
                let kept_same = std::mem::replace(&mut s.same_routes, same);
                let of = crate::held_releases::Brought::default();
                let set = s.set_working_on_as(user, &target, &keys, &note, "live", &of);
                s.same_routes = kept_same;
                set?;
                for r in &candidates {
                    if let Some((id, _)) = mains.get(r) {
                        b.bases.insert(r.clone(), id.clone());
                    }
                }
                s.put_route_branch(name, b)
            })
        })?;
        out.objects = keys.len();
        out.live = candidates;
        Ok(out)
    }

    /// Branches `a` and `b` compared (alternatives): the diff between
    /// their heads and, per route either changed, the objects that differ.
    /// An object with the same value at another place in its list is no
    /// difference (as for the route coverage and the branch page), and an
    /// object that differs shows no change of its place.
    pub fn compare_route_branches(&self, a: &str, b: &str) -> Result<Comparison, SessionError> {
        let head = |n: &str| {
            self.branch_revision(n)?
                .ok_or_else(|| refused(format!("branch \"{n}\" has no revision")))
        };
        let (ha, hb) = (head(a)?, head(b)?);
        let (ra, rb) = (self.revision(&ha)?, self.revision(&hb)?);
        let mut d = self.differs(TreeSide::Stored(&ra.tree), TreeSide::Stored(&rb.tree))?;
        d.objects
            .retain(|_, (was, now)| !crate::trees::same_value(*was, *now));
        let (sa, sb) = self.partial_states(&d, None, None)?;
        let mut diff = crate::versions::diff(&sa, &sb);
        for o in &mut diff.objects {
            o.fields.retain(|f| f.path != "(order)");
        }
        let ta = crate::route_histories::tree_heads(&self.heads_at(
            &*self.conn,
            &ha,
            &Default::default(),
        )?);
        let tb = crate::route_histories::tree_heads(&self.heads_at(
            &*self.conn,
            &hb,
            &Default::default(),
        )?);
        let routes: BTreeSet<String> = ta.keys().chain(tb.keys()).cloned().collect();
        let routes = self
            .route_diffs(&routes, &ta, &tb)?
            .into_iter()
            .map(|(r, d)| {
                let moved_only = d
                    .objects
                    .values()
                    .filter(|(was, now)| crate::trees::same_value(*was, *now))
                    .count();
                (r, d.objects.len() - moved_only + d.libraries.len())
            })
            .filter(|(_, n)| *n > 0)
            .collect();
        Ok(Comparison { diff, routes })
    }

    /// Branch `name`'s overlaps with every other open branch (or kept as a
    /// stage): told, never blocking.
    pub fn route_branch_overlaps(&self, name: &str) -> Result<Vec<Overlaps>, SessionError> {
        let all = self.route_branches()?;
        let mine = self.branch_changes(name)?;
        let mut out = Vec::new();
        for (other, b) in &all {
            if other == name || !matches!(b.state, BranchState::Open | BranchState::Stage) {
                continue;
            }
            let theirs = self.branch_changes(other)?;
            let overlaps = overlaps_of(&mine, &theirs);
            if !overlaps.is_empty() {
                out.push(Overlaps {
                    branch: other.clone(),
                    overlaps,
                });
            }
        }
        Ok(out)
    }

    /// A branch's changes for the overlaps: its committed work and its
    /// line's objects now.
    fn branch_changes(&self, name: &str) -> Result<Changes<'_>, SessionError> {
        let work = self.route_branch_work(name)?;
        let objects = self.line_objects_named(name)?;
        let mut c = Changes {
            added: BTreeSet::new(),
            changed: BTreeSet::new(),
            deleted: BTreeSet::new(),
            objects,
        };
        // Object by object (R3): an object only joining or leaving a
        // route is no change of it; its values at the bases and at the
        // head read from their route trees.
        let keys: BTreeSet<(Kind, String)> = work
            .routes
            .values()
            .flat_map(|w| w.keys().cloned())
            .collect();
        let Some(head) = &work.head else {
            return Ok(c);
        };
        let b = self.route_branch(name)?;
        let bases = self.base_trees(&b)?;
        let heads = crate::route_histories::tree_heads(&self.heads_at(
            &*self.conn,
            head,
            &Default::default(),
        )?);
        let at = |trees: &BTreeMap<String, String>| -> Result<crate::trees::Found, SessionError> {
            let mut out = BTreeMap::new();
            for (r, t) in trees {
                if !b.merged.contains(r) {
                    out.extend(self.stored_entries(t, &keys)?);
                }
            }
            Ok(out)
        };
        let (was, now) = (at(&bases)?, at(&heads)?);
        for k in keys {
            match (was.get(&k), now.get(&k)) {
                (None, Some(_)) => c.added.insert(k),
                (Some(_), None) => c.deleted.insert(k),
                // Its value, not its place in its list (an order-only
                // change is none).
                (Some(x), Some(y)) if x.1 != y.1 => c.changed.insert(k),
                _ => false,
            };
        }
        Ok(c)
    }
}

/// A branch's changed objects (for the overlaps).
struct Changes<'a> {
    added: BTreeSet<(Kind, String)>,
    changed: BTreeSet<(Kind, String)>,
    deleted: BTreeSet<(Kind, String)>,
    objects: &'a BTreeMap<(Kind, String), crate::Object>,
}

/// Whether JSON `v` holds the text `id` anywhere (a reference, counted
/// generously: an overlap is told, never blocking).
fn names(v: &Value, id: &str) -> bool {
    match v {
        Value::String(s) => s == id,
        Value::Array(a) => a.iter().any(|x| names(x, id)),
        Value::Object(m) => m.values().any(|x| names(x, id)),
        _ => false,
    }
}

/// A structure's position (x, y) in its JSON.
pub(crate) fn position(v: &Value) -> Option<(f64, f64)> {
    let p = v.get("position")?.as_array()?;
    Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?))
}

/// Where an object lies, to tell apart two branches' objects added under
/// the same id (fresh ids given by separate imports or edits; decided
/// 2026-12-12: added objects compared by place, not by id).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Place {
    /// A structure's or a point's position (x, y).
    At(f64, f64),
    /// The structures it is strung on or tied to (its `structure` fields:
    /// a section's points, a jumper's ends), sorted, once each.
    On(Vec<String>),
}

/// Object value `v`'s [`Place`]: none when it has no position and names
/// no structure (a spacer, a circuit…).
pub(crate) fn place(v: &Value) -> Option<Place> {
    fn structures<'a>(v: &'a Value, out: &mut BTreeSet<&'a str>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    match (k.as_str(), x) {
                        ("structure", Value::String(id)) => {
                            out.insert(id);
                        }
                        _ => structures(x, out),
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| structures(x, out)),
            _ => {}
        }
    }
    if let Some((x, y)) = position(v) {
        return Some(Place::At(x, y));
    }
    let mut on = BTreeSet::new();
    structures(v, &mut on);
    (!on.is_empty()).then(|| Place::On(on.into_iter().map(str::to_owned).collect()))
}

/// Whether two objects added under one id are the same object by place:
/// positions nearer than [`NEAR_M`], or strung on the same structures;
/// either without a place: taken as the same (the overlap told, on the
/// safe side).
pub(crate) fn same_place(a: Option<&Place>, b: Option<&Place>) -> bool {
    match (a, b) {
        (Some(Place::At(xa, ya)), Some(Place::At(xb, yb))) => (xa - xb).hypot(ya - yb) < NEAR_M,
        (Some(Place::On(x)), Some(Place::On(y))) => x == y,
        _ => true,
    }
}

/// The overlaps between two branches' changes.
fn overlaps_of(a: &Changes<'_>, b: &Changes<'_>) -> Vec<Overlap> {
    let mut out = Vec::new();
    let touched = |c: &Changes<'_>| -> BTreeSet<(Kind, String)> {
        c.added
            .iter()
            .chain(c.changed.iter())
            .chain(c.deleted.iter())
            .cloned()
            .collect()
    };
    let (ta, tb) = (touched(a), touched(b));
    let place_in = |c: &Changes<'_>, k: &(Kind, String)| {
        c.objects.get(k).and_then(|o| place(&o.value.value()))
    };
    for k in ta.intersection(&tb) {
        // Added by both under one id: the same object only at one place.
        if a.added.contains(k)
            && b.added.contains(k)
            && !same_place(place_in(a, k).as_ref(), place_in(b, k).as_ref())
        {
            continue;
        }
        out.push(Overlap::Same(k.clone()));
    }
    for (x, y) in [(a, b), (b, a)] {
        for d in &x.deleted {
            for k in y.added.iter().chain(y.changed.iter()) {
                if k == d {
                    continue;
                }
                if let Some(o) = y.objects.get(k)
                    && names(&o.value.value(), &d.1)
                {
                    out.push(Overlap::Uses {
                        deleted: d.clone(),
                        by: k.clone(),
                    });
                }
            }
        }
    }
    let added = |c: &Changes<'_>| -> Vec<(String, (f64, f64))> {
        c.added
            .iter()
            .filter(|k| k.0 == Kind::Structure)
            .filter_map(|k| Some((k.1.clone(), position(&c.objects.get(k)?.value.value())?)))
            .collect()
    };
    let (pa, pb) = (added(a), added(b));
    for (ia, (xa, ya)) in &pa {
        for (ib, (xb, yb)) in &pb {
            let d = (xa - xb).hypot(ya - yb);
            if d < NEAR_M && ia != ib {
                out.push(Overlap::Near {
                    ours: ia.clone(),
                    theirs: ib.clone(),
                    distance: d,
                });
            }
        }
    }
    out
}

/// A branch's merge groups: the routes it changed, two in one group when
/// an object it changed lies on both.
fn groups(work: &BranchWork) -> Vec<BTreeSet<String>> {
    let changed: Vec<&String> = work
        .routes
        .iter()
        .filter(|(_, w)| !w.is_empty())
        .map(|(r, _)| r)
        .collect();
    // Each route's group, joined through the objects they share.
    let mut group: Vec<usize> = (0..changed.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let mut first: BTreeMap<&(Kind, String), usize> = BTreeMap::new();
    for (i, r) in changed.iter().enumerate() {
        for k in work.routes[*r].keys() {
            match first.get(k) {
                Some(&j) => {
                    let (a, b) = (root(&mut group, i), root(&mut group, j));
                    group[a] = b;
                }
                None => {
                    first.insert(k, i);
                }
            }
        }
    }
    // The model's own history (library files, objects on no route) goes
    // with every route: a route's objects may need what it changed
    // (counted generously, on the safe side: merged all at once).
    if let Some(m) = changed.iter().position(|r| *r == MODEL) {
        for i in 0..changed.len() {
            let (a, b) = (root(&mut group, i), root(&mut group, m));
            group[a] = b;
        }
    }
    let mut out: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for (i, r) in changed.iter().enumerate() {
        let g = root(&mut group, i);
        out.entry(g).or_default().insert((*r).clone());
    }
    out.into_values().collect()
}
