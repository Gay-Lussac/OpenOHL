// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Rights on branches over routes** in a project file (roadmap O17,
//! *Versions per route*, R4; ADR-0013). The project's three roles and its
//! edit grants ([`crate::collab`]) stay; what R4 adds:
//!
//! - **Who works on a branch over routes** (its commands, undo and redo,
//!   commits, bringing in, submitting and merging it): its maker, the
//!   project's admins and its **members** — users given a grant on it. A
//!   designer who is none of them does not work on someone else's branch
//!   (the rule of a network's team branches, phase 11).
//! - **A grant on a branch** ([`Grant::branch`]) names the routes it is
//!   given on ([`Grant::routes`]; by default the routes the branch covers
//!   then) besides the kinds, objects and area of every grant. It lets its
//!   subject change, **on that branch only**, the objects it covers that
//!   lie on one of its routes (a section, jumper or spacer on several
//!   routes: on each); objects of no route (the line's settings, library
//!   files) only where it names their kind. It is **capped by the rights
//!   of who gave it**, read at each use: given by an admin, by nothing;
//!   given by the branch's maker, by the maker's own grants while the
//!   maker is a designer — else nothing.
//! - **Who gives it**: the branch's maker or an admin; who takes it back:
//!   the same or its giver.
//! - **Widened**: a branch widened to a route extends no grant; the one
//!   widening it is shown the grants without the route
//!   ([`Session::branch_grants_without`]) and extends each one ticked
//!   ([`Session::extend_branch_grant`]: someone who may give rights there).
//! - **Approvals per route**: a branch merged into a protected main needs,
//!   on each route its merge changes, an approval by a designer or admin
//!   named as its reviewer (or an admin), never its maker nor the one
//!   merging; per (branch, route, the branch head's tree of the route): a
//!   later commit lapses only the approvals of the routes whose part
//!   changed. An admin merges alone (decided 2026-10-26).
//! - **Rejects per route** (2026-12-25): a reject counts for its route's
//!   part as it is then. The review stays open, the other routes are
//!   approved and merged; a merge group holding a rejected route is not
//!   merged, by nobody, whether or not the route needs an approval. The
//!   reject ends when the part changes, or when somebody who may approve
//!   the route approves it after the reject
//!   ([`Session::decide_route_approval`]). The part is submitted again
//!   alone ([`Session::submit_route_again`]). Rejecting the whole review is
//!   an act of its own: it rejects every route and closes the review.
//! - **Audit**: every act on a branch over routes (made, widened, narrowed,
//!   grants given, extended and taken, submitted, approved or rejected per
//!   route, merged, kept as a stage, opened, dropped, closed), and the
//!   approvals in the review's notes.
//!
//! Kept in the project's settings (`ols_meta` keys `branch_grants`,
//! `route_approvals`, `route_submissions`, `route_branch_audit`, JSON): no
//! table and no format step.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::collab::Grant;
use crate::rights::ON_EACH_ROUTE;
use crate::route_branches::{BranchState, RouteBranch};
use crate::versions::MAIN;
use crate::{Kind, Role, Session, SessionError, refused};

/// The settings key of the grants on branches over routes.
pub const BRANCH_GRANTS_KEY: &str = "branch_grants";
/// The settings key of the approvals per route.
pub const ROUTE_APPROVALS_KEY: &str = "route_approvals";
/// The settings key of the parts submitted again alone (additive,
/// 2026-12-25: a program that does not know it reads the rest as before).
pub const ROUTE_SUBMISSIONS_KEY: &str = "route_submissions";
/// The settings key of the branches' audit.
pub const BRANCH_AUDIT_KEY: &str = "route_branch_audit";

/// A grant on a branch over routes, kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BranchGrantEntry {
    /// Its number (to take it back).
    pub id: i64,
    /// The grant (its branch and routes set).
    pub grant: Grant,
    /// Who gave it (its rights cap it).
    pub by: String,
    /// When (UTC).
    pub time: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptGrants {
    next: i64,
    grants: Vec<BranchGrantEntry>,
}

/// How a user stands to a branch over routes.
#[derive(Debug, Clone, PartialEq)]
pub enum Membership {
    /// An admin of the project (works on every branch, gives rights).
    Admin,
    /// Its maker (works by their own grants, gives rights).
    Maker,
    /// A member: by the grants on the branch given to them.
    Member(Vec<BranchGrantEntry>),
    /// None of them: does not work on it.
    Outside,
}

/// An approval (or a rejection) of a branch's part on one route.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteApproval {
    /// The route (`""`: the model's own history).
    pub route: String,
    /// The branch head's tree of the route when decided.
    pub tree: String,
    /// Who.
    pub user: String,
    /// When (UTC).
    pub time: String,
    /// Approved (else rejected).
    pub approve: bool,
    /// Comment.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
}

/// A branch's part on one route submitted again alone, after it was
/// decided on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Submission {
    /// The branch head's tree of the route when submitted.
    pub tree: String,
    /// Who.
    pub user: String,
    /// When (UTC).
    pub time: String,
    /// What is said with it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// Where a branch's part on one route stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ApprovalState {
    /// The route (`""`: the model's own history).
    pub route: String,
    /// It needs an approval before it is merged: the main is protected, or
    /// the part is rejected as it is now.
    pub needed: bool,
    /// Who approved it as it is now (after the last reject of it).
    pub approved: Vec<String>,
    /// Who rejected it as it is now, no approval after it.
    pub rejected: Vec<String>,
    /// Who decided on it before it changed (lapsed).
    pub lapsed: Vec<String>,
    /// Who approved it as it is now before somebody rejected it: counts no
    /// more.
    pub approved_before: Vec<String>,
    /// Who rejected it as it is now before somebody approved it: counts no
    /// more.
    pub rejected_before: Vec<String>,
    /// Submitted again alone as it is now, not decided on since.
    pub again: Option<Submission>,
}

impl ApprovalState {
    /// Why the part is not submitted again alone (none: it may be).
    pub fn not_again(&self) -> Option<&'static str> {
        if self.again.is_some() {
            Some("it is submitted again already, as it is now")
        } else if !self.approved.is_empty() {
            Some("it is approved as it is now")
        } else if self.rejected.is_empty() && self.lapsed.is_empty() {
            Some("it waits for its review: nobody decided on it yet")
        } else {
            None
        }
    }

    /// It may be merged by `merger`: no approval needed, or one by
    /// somebody else as it is now, and no rejection.
    pub fn passes(&self, merger: &str) -> bool {
        !self.needed || (self.rejected.is_empty() && self.approved.iter().any(|u| u != merger))
    }
}

/// An act on a branch over routes, kept for the audit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditEntry {
    /// When (UTC).
    pub time: String,
    /// Who.
    pub user: String,
    /// The branch.
    pub branch: String,
    /// What (`made`, `widened`, `narrowed`, `granted`, `extended`,
    /// `revoked`, `submitted`, `approved`, `rejected`, `merged`, `kept as
    /// a stage`, `open`, `dropped`, `closed`).
    pub act: String,
    /// In words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// Now, UTC, as the store writes times.
pub(crate) fn now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default();
    let (ms, s) = (secs % 1000, secs / 1000);
    let (y, mo, d) = ohl_core::time::civil_from_days(s.div_euclid(86_400));
    let t = s.rem_euclid(86_400);
    format!(
        "{y:04}-{mo:02}-{d:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        t / 3600,
        t / 60 % 60,
        t % 60
    )
}

/// A route in words (`""`: the model's own history).
pub fn route_words(route: &str) -> String {
    if route.is_empty() {
        "the model's own history".to_owned()
    } else {
        format!("route {route}")
    }
}

impl Session {
    fn kept_grants(&self) -> Result<KeptGrants, SessionError> {
        match self.conn.meta(BRANCH_GRANTS_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map_err(|e| SessionError::Store(format!("grants on branches: {e}"))),
            None => Ok(KeptGrants::default()),
        }
    }

    fn write_grants(&self, k: &KeptGrants) -> Result<(), SessionError> {
        if k.grants.is_empty() && k.next == 0 {
            self.conn.delete_meta(BRANCH_GRANTS_KEY)
        } else {
            self.conn.set_meta(
                BRANCH_GRANTS_KEY,
                &serde_json::to_string(k).expect("serialises"),
            )
        }
    }

    /// The grants on branches over routes (on `branch` only, when named).
    pub fn branch_grants(
        &self,
        branch: Option<&str>,
    ) -> Result<Vec<BranchGrantEntry>, SessionError> {
        Ok(self
            .kept_grants()?
            .grants
            .into_iter()
            .filter(|g| branch.is_none_or(|b| g.grant.branch.as_deref() == Some(b)))
            .collect())
    }

    /// How `user` stands to branch over routes `branch`.
    pub fn membership(&self, user: &str, branch: &str) -> Result<Membership, SessionError> {
        let b = self.route_branch(branch)?;
        self.membership_of(user, branch, &b)
    }

    fn membership_of(
        &self,
        user: &str,
        branch: &str,
        b: &RouteBranch,
    ) -> Result<Membership, SessionError> {
        let role = self.role(user)?;
        if role == Some(Role::Admin) {
            return Ok(Membership::Admin);
        }
        if b.by == user {
            return Ok(Membership::Maker);
        }
        let as_role = role.map(|r| format!("role:{}", r.as_str()));
        let mine: Vec<BranchGrantEntry> = self
            .branch_grants(Some(branch))?
            .into_iter()
            .filter(|g| g.grant.subject == user || Some(&g.grant.subject) == as_role.as_ref())
            .collect();
        Ok(if mine.is_empty() || role.is_none() {
            Membership::Outside
        } else {
            Membership::Member(mine)
        })
    }

    /// Refuses `user`'s work on project line `line` when it is a branch
    /// over routes they are not the maker, an admin or a member of. Gives
    /// how they stand (`None`: not a branch over routes).
    pub(crate) fn check_branch_work(
        &self,
        user: &str,
        line: &str,
    ) -> Result<Option<Membership>, SessionError> {
        // On a network's server the network's rights decided it before
        // (R5): the server's objects on the branch too.
        if line == MAIN || self.branch_rules_outside().is_some() {
            return Ok(None);
        }
        let Some(b) = self.route_branches()?.remove(line) else {
            return Ok(None);
        };
        let m = self.membership_of(user, line, &b)?;
        if m == Membership::Outside {
            return Err(refused(format!(
                "branch \"{line}\" is {}'s: {user} may not work on it (its maker or an admin \
                 gives a grant on it)",
                b.by
            )));
        }
        Ok(Some(m))
    }

    /// The member's grants of `user` on the line worked on, when it is a
    /// branch over routes and they work on it as a member (none: as its
    /// maker, an admin, or not on such a branch); refused when they may
    /// not work on it.
    pub(crate) fn member_grants_here(
        &self,
        user: &str,
    ) -> Result<Option<Vec<BranchGrantEntry>>, SessionError> {
        Ok(match self.check_branch_work(user, &self.current.clone())? {
            Some(Membership::Member(g)) => Some(g),
            _ => None,
        })
    }

    /// Who may give and take rights on branch `name` (`b`): its maker (a
    /// designer) or an admin.
    fn check_branch_giver(
        &self,
        user: &str,
        name: &str,
        b: &RouteBranch,
    ) -> Result<(), SessionError> {
        match self.membership_of(user, name, b)? {
            Membership::Admin => Ok(()),
            Membership::Maker if self.role(user)? >= Some(Role::Designer) => Ok(()),
            _ => Err(refused(format!(
                "{user} may not give rights on branch \"{name}\": its maker ({}) or an admin \
                 does",
                b.by
            ))),
        }
    }

    /// Gives a grant on branch `grant.branch` (its maker or an admin):
    /// its subject a user of the project (or every user of a role), its
    /// routes those the branch covers (all of them when none is named).
    /// Returns its id.
    pub(crate) fn grant_on_branch(&self, user: &str, grant: &Grant) -> Result<i64, SessionError> {
        let name = grant.branch.clone().unwrap_or_default();
        let b = self.route_branch(&name)?;
        if !matches!(b.state, BranchState::Open | BranchState::Stage) {
            return Err(refused(format!(
                "branch \"{name}\" is {}",
                b.state.as_str()
            )));
        }
        self.check_branch_giver(user, &name, &b)?;
        grant.check()?;
        let subject = grant.subject.trim().to_owned();
        if !subject.starts_with("role:") && self.role(&subject)?.is_none() {
            return Err(refused(format!("{subject}: not a user of the project")));
        }
        if subject == b.by {
            return Err(refused(format!(
                "{subject} made branch \"{name}\": they work on it already"
            )));
        }
        let routes: Vec<String> = if grant.routes.is_empty() {
            b.covered.iter().cloned().collect()
        } else {
            grant.routes.clone()
        };
        if let Some(r) = routes.iter().find(|r| !b.covered.contains(*r)) {
            return Err(refused(format!(
                "branch \"{name}\" does not cover {} (widen it first)",
                route_words(r)
            )));
        }
        let mut k = self.kept_grants()?;
        k.next += 1;
        let id = k.next;
        let mut g = grant.clone();
        g.subject = subject;
        g.routes = routes;
        g.note = g.note.trim().to_owned();
        let detail = format!("{} may edit {}", g.subject, g.describe());
        k.grants.push(BranchGrantEntry {
            id,
            grant: g,
            by: user.to_owned(),
            time: now(),
        });
        self.write_grants(&k)?;
        self.audit(user, &name, "granted", &format!("#{id}: {detail}"))?;
        Ok(id)
    }

    /// Takes back grant `id` on branch `branch`: its giver, the branch's
    /// maker or an admin.
    pub fn revoke_on_branch(
        &self,
        user: &str,
        branch: &str,
        id: i64,
    ) -> Result<Grant, SessionError> {
        let b = self.route_branch(branch)?;
        let mut k = self.kept_grants()?;
        let at = k
            .grants
            .iter()
            .position(|g| g.id == id && g.grant.branch.as_deref() == Some(branch))
            .ok_or_else(|| refused(format!("no grant {id} on branch \"{branch}\"")))?;
        if k.grants[at].by != user {
            self.check_branch_giver(user, branch, &b)?;
        }
        let g = k.grants.remove(at);
        self.write_grants(&k)?;
        self.audit(
            user,
            branch,
            "revoked",
            &format!("#{id} of {}", g.grant.subject),
        )?;
        Ok(g.grant)
    }

    /// The grants on branch `branch` that do not name `route`: those the
    /// one widening it to `route` is asked about (a widening extends no
    /// grant).
    pub fn branch_grants_without(
        &self,
        branch: &str,
        route: &str,
    ) -> Result<Vec<BranchGrantEntry>, SessionError> {
        Ok(self
            .branch_grants(Some(branch))?
            .into_iter()
            .filter(|g| !g.grant.routes.iter().any(|r| r == route))
            .collect())
    }

    /// Extends grant `id` on branch `branch` to `route` (a route the
    /// branch covers): ticked by its maker or an admin when the branch was
    /// widened.
    pub fn extend_branch_grant(
        &self,
        user: &str,
        branch: &str,
        id: i64,
        route: &str,
    ) -> Result<(), SessionError> {
        let b = self.route_branch(branch)?;
        self.check_branch_giver(user, branch, &b)?;
        if !b.covered.contains(route) {
            return Err(refused(format!(
                "branch \"{branch}\" does not cover {} (widen it first)",
                route_words(route)
            )));
        }
        let mut k = self.kept_grants()?;
        let g = k
            .grants
            .iter_mut()
            .find(|g| g.id == id && g.grant.branch.as_deref() == Some(branch))
            .ok_or_else(|| refused(format!("no grant {id} on branch \"{branch}\"")))?;
        if g.grant.routes.iter().any(|r| r == route) {
            return Ok(());
        }
        g.grant.routes.push(route.to_owned());
        g.grant.routes.sort();
        // The one ticking it gives it there: their rights cap it from now.
        if self.role(user)? != Some(Role::Admin) {
            g.by = user.to_owned();
        }
        let who = g.grant.subject.clone();
        self.write_grants(&k)?;
        self.audit(
            user,
            branch,
            "extended",
            &format!("#{id} of {who} to {}", route_words(route)),
        )
    }

    /// Whether the giver `by` of a grant on branch `b` still has rights
    /// that cover changing `kind`/`id` (plan bounds `bounds`): an admin;
    /// the branch's maker while a designer, by their own grants (none:
    /// everything); anybody else nothing (the cap, read at each use).
    fn cap_allows(
        &self,
        by: &str,
        b: &RouteBranch,
        kind: Kind,
        id: &str,
        bounds: &[ohl_core::grid::Bounds],
    ) -> Result<bool, SessionError> {
        Ok(match self.role(by)? {
            Some(Role::Admin) => true,
            Some(Role::Designer) if by == b.by => {
                let own = self.grants_for(by)?;
                own.is_empty() || own.iter().any(|g| g.allows(kind, id, bounds))
            }
            _ => false,
        })
    }

    /// A member's change on the branch worked on (`grants`: their grants
    /// on it; `changed`, with plan bounds `before` and `after` it): each
    /// object covered by the kinds, objects and area of one of their
    /// grants whose giver's rights still cover it — the line's settings
    /// and library files only by a grant naming `meta` or `library`. Their
    /// routes are decided by [`Session::check_member_routes`].
    pub(crate) fn check_member_edit(
        &self,
        user: &str,
        grants: &[BranchGrantEntry],
        changed: &[(Kind, String)],
        before: &BTreeMap<(Kind, String), crate::spatial::Entry>,
        after: &BTreeMap<(Kind, String), crate::spatial::Entry>,
        points: Option<(&crate::collab::Points, &crate::collab::Points)>,
    ) -> Result<(), SessionError> {
        let b = self.route_branch(&self.current)?;
        for key in changed {
            if matches!(key.0, Kind::Report | Kind::Annotation) {
                continue;
            }
            // A structure's own files go where it goes.
            if self.files_following.contains(key) {
                continue;
            }
            if key.0 == Kind::AlignmentPoint
                && let Some((old, new)) = points
                && crate::collab::follows_structures(old, new, &key.1, changed)
            {
                continue;
            }
            let bounds: Vec<ohl_core::grid::Bounds> = [before.get(key), after.get(key)]
                .into_iter()
                .flatten()
                .map(|e| e.bounds)
                .collect();
            let (kind, id) = match crate::setting_objects::row_of(key.0) {
                Some(row) => (Kind::Meta, row.to_owned()),
                None => (key.0, key.1.clone()),
            };
            let named = |g: &Grant, k: &str| g.kinds.iter().any(|x| x == k);
            let mut ok = false;
            for g in grants {
                let covers = match kind {
                    Kind::Library => named(&g.grant, "library"),
                    Kind::Meta => named(&g.grant, "meta") && g.grant.allows(kind, &id, &bounds),
                    _ => g.grant.allows(kind, &id, &bounds),
                };
                if covers && self.cap_allows(&g.by, &b, kind, &id, &bounds)? {
                    ok = true;
                    break;
                }
            }
            if !ok {
                let may: Vec<String> = grants.iter().map(|g| g.grant.describe()).collect();
                return Err(refused(format!(
                    "{user} may edit on branch \"{}\" only {}: {} {} is outside",
                    self.current,
                    may.join("; "),
                    key.0.as_str(),
                    key.1
                )));
            }
        }
        Ok(())
    }

    /// The routes of a member's change on the branch worked on: each
    /// object changed (`keys`), on its routes before and after the change
    /// (`routes`), lies on a route of one of their grants — a section,
    /// jumper or spacer on several routes on each; an object of no route
    /// (the line's settings, library files, a system with no member yet)
    /// only by a grant naming its kind.
    pub(crate) fn check_member_routes(
        &self,
        user: &str,
        grants: &[BranchGrantEntry],
        keys: &[(Kind, String)],
        routes: &[BTreeSet<String>],
    ) -> Result<(), SessionError> {
        for (key, on) in keys.iter().zip(routes) {
            if matches!(key.0, Kind::Report | Kind::Annotation)
                || self.files_following.contains(key)
            {
                continue;
            }
            // (An alignment point tied to a structure follows it: the
            // structure's grants place it too; its kind was decided by
            // [`Session::check_member_edit`].)
            let given: Vec<&BranchGrantEntry> = grants
                .iter()
                .filter(|g| {
                    g.grant.kinds.is_empty()
                        || g.grant.kinds.iter().any(|k| k == key.0.as_str())
                        || (key.0 == Kind::AlignmentPoint
                            && g.grant.kinds.iter().any(|k| k == "structure"))
                        || (crate::setting_objects::is_setting(key.0)
                            && g.grant.kinds.iter().any(|k| k == "meta"))
                })
                .collect();
            let ok = if on.is_empty() {
                let kind = match crate::setting_objects::row_of(key.0) {
                    Some(_) => "meta",
                    None => key.0.as_str(),
                };
                given
                    .iter()
                    .any(|g| g.grant.kinds.iter().any(|k| k == kind))
            } else if ON_EACH_ROUTE.contains(&key.0) {
                on.iter()
                    .all(|r| given.iter().any(|g| g.grant.routes.contains(r)))
            } else {
                on.iter()
                    .any(|r| given.iter().any(|g| g.grant.routes.contains(r)))
            };
            if !ok {
                let list: Vec<String> = on.iter().map(|r| route_words(r)).collect();
                return Err(refused(format!(
                    "{user} may edit on branch \"{}\" only on the routes given to them: {} {} is \
                     on {}",
                    self.current,
                    key.0.as_str(),
                    key.1,
                    if list.is_empty() {
                        "no route".to_owned()
                    } else {
                        list.join(", ")
                    }
                )));
            }
        }
        Ok(())
    }

    // ----- approvals per route -----

    fn kept_approvals(&self) -> Result<BTreeMap<String, Vec<RouteApproval>>, SessionError> {
        match self.conn.meta(ROUTE_APPROVALS_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map_err(|e| SessionError::Store(format!("approvals per route: {e}"))),
            None => Ok(BTreeMap::new()),
        }
    }

    fn write_approvals(
        &self,
        all: &BTreeMap<String, Vec<RouteApproval>>,
    ) -> Result<(), SessionError> {
        if all.is_empty() {
            self.conn.delete_meta(ROUTE_APPROVALS_KEY)
        } else {
            self.conn.set_meta(
                ROUTE_APPROVALS_KEY,
                &serde_json::to_string(all).expect("serialises"),
            )
        }
    }

    /// The branch head's tree of each route branch `name` changed (its
    /// committed head; the routes merged already left out).
    fn branch_route_trees(&self, name: &str) -> Result<BTreeMap<String, String>, SessionError> {
        let work = self.route_branch_work(name)?;
        let routes = work.changed_routes();
        let Some(head) = self.branch_revision(name)? else {
            return Ok(BTreeMap::new());
        };
        let heads = self.heads_at(&*self.conn, &head, &Default::default())?;
        let trees = crate::route_histories::tree_heads(&heads);
        Ok(routes
            .into_iter()
            .map(|r| {
                let t = trees.get(&r).cloned().unwrap_or_default();
                (r, t)
            })
            .collect())
    }

    fn kept_submissions(
        &self,
    ) -> Result<BTreeMap<String, BTreeMap<String, Submission>>, SessionError> {
        match self.conn.meta(ROUTE_SUBMISSIONS_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map_err(|e| SessionError::Store(format!("parts submitted again: {e}"))),
            None => Ok(BTreeMap::new()),
        }
    }

    /// Keeps the parts of branch `name` submitted again (none: forgotten).
    fn write_submissions(
        &self,
        name: &str,
        parts: BTreeMap<String, Submission>,
    ) -> Result<(), SessionError> {
        let mut all = self.kept_submissions()?;
        let was = if parts.is_empty() {
            all.remove(name)
        } else {
            all.insert(name.to_owned(), parts.clone())
        };
        if was.unwrap_or_default() == parts {
            return Ok(());
        }
        if all.is_empty() {
            self.conn.delete_meta(ROUTE_SUBMISSIONS_KEY)
        } else {
            self.conn.set_meta(
                ROUTE_SUBMISSIONS_KEY,
                &serde_json::to_string(&all).expect("serialises"),
            )
        }
    }

    /// The branches on which somebody ever rejected a part (told without
    /// reading a branch: whether the reject still counts, see
    /// [`Session::route_approvals`]).
    pub fn branches_with_rejects(&self) -> Result<BTreeSet<String>, SessionError> {
        Ok(self
            .kept_approvals()?
            .into_iter()
            .filter(|(_, v)| v.iter().any(|a| !a.approve))
            .map(|(name, _)| name)
            .collect())
    }

    /// Where branch `name`'s part on each route it changed stands: needed
    /// (the main is protected, or the part rejected), approved, rejected,
    /// lapsed, submitted again. A verdict counts for the part as it was
    /// then; an approval after a reject ends it.
    pub fn route_approvals(&self, name: &str) -> Result<Vec<ApprovalState>, SessionError> {
        self.route_branch(name)?;
        // On a network (R5): the built or protected routes; else the main
        // protected.
        let guarded = self.branch_rules_outside();
        let protected = self.find_ref(MAIN)?.is_some_and(|r| r.protected);
        let needed = |route: &str| match &guarded {
            Some(g) => g.contains(route) || (route.is_empty() && !g.is_empty()),
            None => protected,
        };
        let trees = self.branch_route_trees(name)?;
        let kept = self.kept_approvals()?.remove(name).unwrap_or_default();
        let mut again = self.kept_submissions()?.remove(name).unwrap_or_default();
        Ok(trees
            .iter()
            .map(|(route, tree)| {
                let mut st = ApprovalState {
                    route: route.clone(),
                    again: again.remove(route).filter(|a| a.tree == *tree),
                    ..ApprovalState::default()
                };
                // The latest decision of each user on the route, in the
                // order they were taken.
                let mut latest: Vec<&RouteApproval> = Vec::new();
                for a in kept.iter().filter(|a| a.route == *route) {
                    latest.retain(|x| x.user != a.user);
                    latest.push(a);
                }
                let (now, lapsed): (Vec<_>, Vec<_>) =
                    latest.into_iter().partition(|a| a.tree == *tree);
                let who = |v: &[&RouteApproval], approve: bool| -> Vec<String> {
                    v.iter()
                        .filter(|a| a.approve == approve)
                        .map(|a| a.user.clone())
                        .collect()
                };
                // What comes after the last reject counts: nothing, and it
                // stands; an approval, and it is over.
                let after = now.iter().rposition(|a| !a.approve).map_or(0, |k| k + 1);
                let (before, since) = now.split_at(after);
                st.approved = who(since, true);
                st.approved_before = who(before, true);
                if since.is_empty() {
                    st.rejected = who(before, false);
                } else {
                    st.rejected_before = who(before, false);
                }
                st.lapsed = lapsed.iter().map(|a| a.user.clone()).collect();
                st.needed = needed(route) || !st.rejected.is_empty();
                st
            })
            .collect())
    }

    /// Refuses to merge branch `name` (its merge group `routes`; none:
    /// every route it changed) while somebody's reject of one of these
    /// routes' parts, as it is now, stands: whoever merges, and whether or
    /// not the route needs an approval.
    pub(crate) fn check_no_reject(
        &self,
        name: &str,
        routes: Option<&BTreeSet<String>>,
    ) -> Result<(), SessionError> {
        if !self.branches_with_rejects()?.contains(name) {
            return Ok(());
        }
        let rejected: Vec<String> = self
            .route_approvals(name)?
            .into_iter()
            .filter(|a| !a.rejected.is_empty() && routes.is_none_or(|r| r.contains(&a.route)))
            .map(|a| format!("{} (by {})", route_words(&a.route), a.rejected.join(", ")))
            .collect();
        if rejected.is_empty() {
            return Ok(());
        }
        Err(refused(format!(
            "branch \"{name}\" is rejected on {}: it is merged there once that part changes or \
             somebody who may approve it does",
            rejected.join(", ")
        )))
    }

    /// The review of branch `branch` no longer approved as a whole, for its
    /// head moved (a program that knows the review's one state only never
    /// reads it approved for what nobody approved). Where each route
    /// stands, see [`Session::route_approvals`].
    pub(crate) fn review_open_again(
        &self,
        tx: &dyn crate::store::Store,
        branch: &str,
    ) -> Result<(), SessionError> {
        if branch == MAIN || self.route_branch(branch).is_err() {
            return Ok(());
        }
        if let Some(id) = tx.open_review(branch, MAIN)? {
            tx.set_review_state(id, "open")?;
        }
        Ok(())
    }

    /// Submits branch `name` for review into the main line, naming its
    /// reviewers (designers or admins, never its maker): its maker, a
    /// member or an admin; its changes committed. Returns the review's id
    /// and the routes needing an approval.
    pub fn submit_route_branch(
        &mut self,
        user: &str,
        name: &str,
        reviewers: &[String],
        note: &str,
    ) -> Result<(i64, BTreeSet<String>), SessionError> {
        let b = self.route_branch(name)?;
        if b.state != BranchState::Open {
            return Err(refused(format!(
                "branch \"{name}\" is {}",
                b.state.as_str()
            )));
        }
        self.check_branch_work(user, name)?;
        if self.has_uncommitted(name)? {
            return Err(refused(format!(
                "branch \"{name}\" has changes not committed: commit them first"
            )));
        }
        if let Some(r) = reviewers.iter().find(|r| **r == b.by) {
            return Err(refused(format!(
                "{r} made branch \"{name}\": another user reviews it"
            )));
        }
        let id = self.submit_review(user, name, MAIN, reviewers, note)?;
        self.write_submissions(name, BTreeMap::new())?;
        let routes: BTreeSet<String> = self
            .route_approvals(name)?
            .into_iter()
            .filter(|a| a.needed)
            .map(|a| a.route)
            .collect();
        let list: Vec<String> = routes.iter().map(|r| route_words(r)).collect();
        self.audit(
            user,
            name,
            "submitted",
            &format!(
                "review #{id}{}",
                if list.is_empty() {
                    String::new()
                } else {
                    format!(", approvals needed on {}", list.join(", "))
                }
            ),
        )?;
        Ok((id, routes))
    }

    /// Submits branch `name`'s part on `route` again, alone, in its open
    /// review: one rejected, or decided on before it changed. Its maker, a
    /// member or an admin; its changes committed. It lifts no reject: a
    /// part changed is no longer rejected, one as it was waits for who may
    /// approve it. In the review's notes and the branch's audit.
    pub fn submit_route_again(
        &mut self,
        user: &str,
        name: &str,
        route: &str,
        note: &str,
    ) -> Result<(), SessionError> {
        let b = self.route_branch(name)?;
        if b.state != BranchState::Open {
            return Err(refused(format!(
                "branch \"{name}\" is {}",
                b.state.as_str()
            )));
        }
        self.require(user, Role::Designer)?;
        self.check_branch_work(user, name)?;
        if self.has_uncommitted(name)? {
            return Err(refused(format!(
                "branch \"{name}\" has changes not committed: commit them first"
            )));
        }
        let id = self.conn.open_review(name, MAIN)?.ok_or_else(|| {
            refused(format!(
                "branch \"{name}\" is not submitted for review: submit it whole"
            ))
        })?;
        let on = route_words(route);
        let state = self
            .route_approvals(name)?
            .into_iter()
            .find(|a| a.route == route)
            .ok_or_else(|| refused(format!("branch \"{name}\" changed nothing on {on}")))?;
        if let Some(why) = state.not_again() {
            return Err(refused(format!("branch \"{name}\" on {on}: {why}")));
        }
        let tree = self
            .branch_route_trees(name)?
            .remove(route)
            .unwrap_or_default();
        let note = note.trim();
        let mut parts = self.kept_submissions()?.remove(name).unwrap_or_default();
        parts.insert(
            route.to_owned(),
            Submission {
                tree,
                user: user.to_owned(),
                time: now(),
                note: note.to_owned(),
            },
        );
        let words = if note.is_empty() {
            on
        } else {
            format!("{on}: {note}")
        };
        self.unit(|s| {
            s.write_submissions(name, parts)?;
            s.conn.add_review_note(id, user, "submit", &words)?;
            s.audit(user, name, "submitted", &format!("again, alone: {words}"))
        })
    }

    /// Approves (or rejects) branch `name`'s part on `route`: a reviewer
    /// named in its open review who is a designer or admin, or an admin —
    /// never its maker.
    ///
    /// - A reject counts for its route's part as it is; the review stays
    ///   open. It ends when the part changes, or with an approval of the
    ///   same route after it.
    /// - Without a route, an approval is of every route still waiting for
    ///   this user — never of one somebody else rejected: that is decided
    ///   on by its name.
    /// - Without a route, a reject is of the whole review: every route is
    ///   rejected and the review closed (the branch is submitted again).
    ///
    /// Recorded with the branch head's tree of the route
    /// (a later change of the route's part lapses it) and in the review's
    /// notes, and in the branch's audit with the right it was given by
    /// (`right`: as a network's server decided it; a project file's own
    /// rule says it itself). Returns the routes decided.
    ///
    /// (A project file has no right to review a route: only the reviewers
    /// named and the admins decide there, as before 2026-12-25.)
    pub fn decide_route_approval(
        &mut self,
        user: &str,
        name: &str,
        route: Option<&str>,
        approve: bool,
        comment: &str,
        right: Option<&str>,
    ) -> Result<Vec<String>, SessionError> {
        let b = self.route_branch(name)?;
        if b.by == user {
            return Err(refused(format!(
                "{user} made branch \"{name}\": another user approves it"
            )));
        }
        let id = self.conn.open_review(name, MAIN)?.ok_or_else(|| {
            refused(format!(
                "branch \"{name}\" is not submitted for review: submit it first"
            ))
        })?;
        let review = self.review(id)?;
        let role = self.role(user)?;
        let named = review.reviewers.iter().any(|r| r == user);
        // On a network (R5) the server decided it (review on the route on
        // the branch, never the maker).
        let outside = self.branch_rules_outside().is_some();
        if !outside
            && (role == Some(Role::Viewer)
                || role.is_none()
                || !(named || role == Some(Role::Admin)))
        {
            return Err(refused(format!(
                "{user} is not a reviewer of branch \"{name}\" (reviewers: {}; admins)",
                if review.reviewers.is_empty() {
                    "none named".to_owned()
                } else {
                    review.reviewers.join(", ")
                }
            )));
        }
        let right = match right {
            Some(r) if outside => r.to_owned(),
            None if outside => "a right of the network".to_owned(),
            _ if named => "a reviewer named".to_owned(),
            _ => "an admin".to_owned(),
        };
        let trees = self.branch_route_trees(name)?;
        let states = self.route_approvals(name)?;
        let routes: Vec<String> = match route {
            Some(r) => {
                if !trees.contains_key(r) {
                    return Err(refused(format!(
                        "branch \"{name}\" changed nothing on {}",
                        route_words(r)
                    )));
                }
                vec![r.to_owned()]
            }
            None if approve => states
                .iter()
                .filter(|s| {
                    !s.approved.iter().any(|u| u == user) && s.rejected.iter().all(|u| u == user)
                })
                .map(|s| s.route.clone())
                .collect(),
            None => states.iter().map(|s| s.route.clone()).collect(),
        };
        let whole = route.is_none() && !approve;
        if routes.is_empty() && approve {
            let by_others: Vec<String> = states
                .iter()
                .filter(|s| s.rejected.iter().any(|u| u != user))
                .map(|s| route_words(&s.route))
                .collect();
            return Err(refused(if by_others.is_empty() {
                format!("{user} decided on every route of branch \"{name}\" as it is now")
            } else {
                format!(
                    "somebody else rejected branch \"{name}\" on {}: approve it there by the \
                     route's name",
                    by_others.join(", ")
                )
            }));
        }
        let mut all = self.kept_approvals()?;
        let time = now();
        let verdict = if approve { "approve" } else { "reject" };
        let list: Vec<String> = routes.iter().map(|r| route_words(r)).collect();
        self.unit(|s| {
            let kept = all.entry(name.to_owned()).or_default();
            for r in &routes {
                kept.push(RouteApproval {
                    route: r.clone(),
                    tree: trees.get(r).cloned().unwrap_or_default(),
                    user: user.to_owned(),
                    time: time.clone(),
                    approve,
                    comment: comment.trim().to_owned(),
                });
            }
            s.write_approvals(&all)?;
            let mut again = s.kept_submissions()?.remove(name).unwrap_or_default();
            again.retain(|r, _| !routes.contains(r));
            s.write_submissions(name, again)?;
            let note = if comment.trim().is_empty() {
                list.join(", ")
            } else {
                format!("{}: {}", list.join(", "), comment.trim())
            };
            s.conn.add_review_note(id, user, verdict, &note)?;
            // The review approved once every route needing it is (a route
            // rejected needs it), open while one waits; closed only when
            // it is rejected whole.
            let now = s.route_approvals(name)?;
            let state = if whole {
                "rejected"
            } else if now.iter().all(|a| !a.needed || !a.approved.is_empty()) {
                "approved"
            } else {
                "open"
            };
            s.conn.set_review_state(id, state)?;
            s.audit(
                user,
                name,
                if approve { "approved" } else { "rejected" },
                &if whole {
                    format!("the whole review: {note} (by {right})")
                } else {
                    format!("{note} (by {right})")
                },
            )
        })?;
        Ok(routes)
    }

    /// Refuses a merge of `routes` of branch `name` into a protected main
    /// by `user` (not an admin) unless each route's part as it is now was
    /// approved by somebody else; refuses it for anybody while one of them
    /// is rejected as it is now. Gives whether the merge goes in as
    /// approved.
    pub(crate) fn check_route_approvals(
        &self,
        user: &str,
        name: &str,
        routes: &BTreeSet<String>,
    ) -> Result<bool, SessionError> {
        self.check_no_reject(name, Some(routes))?;
        // On a network (R5) the server checked each built or protected
        // route's approval (or its route admin merging) before: approved.
        if self.branch_rules_outside().is_some() {
            return Ok(true);
        }
        let protected = self.find_ref(MAIN)?.is_some_and(|r| r.protected);
        if !protected || self.role(user)? == Some(Role::Admin) {
            return Ok(false);
        }
        let states = self.route_approvals(name)?;
        let waiting: Vec<String> = states
            .iter()
            .filter(|a| routes.contains(&a.route) && !a.passes(user))
            .map(|a| route_words(&a.route))
            .collect();
        if !waiting.is_empty() {
            return Err(refused(format!(
                "main is protected: branch \"{name}\" waits for an approval by somebody else \
                 than the one merging on {} (submit it for review)",
                waiting.join(", ")
            )));
        }
        Ok(true)
    }

    // ----- audit -----

    /// The acts on branches over routes (on `branch` only, when named),
    /// oldest first.
    pub fn route_branch_audit(
        &self,
        branch: Option<&str>,
    ) -> Result<Vec<AuditEntry>, SessionError> {
        let all: Vec<AuditEntry> = match self.conn.meta(BRANCH_AUDIT_KEY)? {
            Some(t) => serde_json::from_str(&t)
                .map_err(|e| SessionError::Store(format!("branches' audit: {e}")))?,
            None => Vec::new(),
        };
        Ok(all
            .into_iter()
            .filter(|a| branch.is_none_or(|b| a.branch == b))
            .collect())
    }

    /// Records an act on branch `branch` in the audit.
    pub(crate) fn audit(
        &self,
        user: &str,
        branch: &str,
        act: &str,
        detail: &str,
    ) -> Result<(), SessionError> {
        let mut all = self.route_branch_audit(None)?;
        all.push(AuditEntry {
            time: now(),
            user: user.to_owned(),
            branch: branch.to_owned(),
            act: act.to_owned(),
            detail: detail.to_owned(),
        });
        self.conn.set_meta(
            BRANCH_AUDIT_KEY,
            &serde_json::to_string(&all).expect("serialises"),
        )
    }
}
