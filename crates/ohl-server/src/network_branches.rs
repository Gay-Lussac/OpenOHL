// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The branches over routes on a network's server, as OHL-Design's
//! **Routes** page asks for them and acts on them (2026-12-24;
//! [`crate::on_branch`] for the messages): a branch's page, where it
//! stands, what merging it would change; submitted, approved, rejected,
//! merged. The map's overlay of a branch is answered here too.
//!
//! - Every question and act is decided when it is asked, by the rights as
//!   they are then: whether the asker sees the branch (one that is not
//!   there is refused in the same words), what they may do with it, what
//!   of it they are told (hidden objects and routes counted, never named).
//! - An act names the state of the branch its user looked at; changed
//!   since, it is refused ([`CHANGED_SINCE`]).
//! - An act is then carried out as any edit is ([`NetHost::apply`]), which
//!   decides it once more, object by object.
//! - Every refusal of an act is in the audit, as every act done is.
//! - Who sees as another user asks and does nothing here.

use std::collections::BTreeSet;

use ohl_session::rights::{ApprovalRight, BranchRef, Permission, Target, may_approve};
use ohl_session::route_branches::BranchState;
use ohl_session::versions::{Change, Conflict, Diff, MAIN};
use sha2::Digest;

use super::admin::HIDDEN;
use super::admin_routes::{Held, brief};
use super::*;
use crate::on_branch::{
    BranchAsk, BranchPlan, BranchReply, BranchStanding, CHANGED_SINCE, CHANGES_MAX,
    CONFLICT_BYTES_MAX, CONFLICTS_MAX, OpenReview, PageSeen,
};

/// Objects named in a refusal at most.
const NAMED: usize = 8;

fn text(e: ohl_session::SessionError) -> String {
    e.to_string()
}

/// The state of branch `name`: its last commit, marked when it holds work
/// not committed; with `routes`, the state of those routes' mains too (and
/// of the model's own history, which a merge reads).
fn state_of(s: &Session, name: &str, routes: Option<&BTreeSet<String>>) -> Result<String, String> {
    let mut out = s.branch_revision(name).map_err(text)?.unwrap_or_default();
    if s.has_uncommitted(name).map_err(text)? {
        out.push('*');
    }
    if let Some(routes) = routes {
        let mut mains: Vec<(String, String)> = s
            .route_refs()
            .map_err(text)?
            .into_iter()
            .filter(|r| {
                r.kind == "branch"
                    && r.name == MAIN
                    && (r.route.is_empty() || routes.contains(&r.route))
            })
            .map(|r| (r.route, r.revision))
            .collect();
        mains.sort();
        let mut h = sha2::Sha256::new();
        for (route, revision) in &mains {
            h.update(route.as_bytes());
            h.update([0]);
            h.update(revision.as_bytes());
            h.update([0]);
        }
        out.push('+');
        out.extend(h.finalize().iter().map(|b| format!("{b:02x}")));
    }
    Ok(out)
}

/// Why branch `b` is not worked on by `me` (`do_what` it), if so.
fn may_work(me: &UserRights, b: &BranchRef, do_what: &str) -> Result<(), String> {
    if me.allows(Permission::Edit, &Target::Branch(*b)) {
        Ok(())
    } else {
        Err(format!(
            "{} may not {do_what} branch {}: its maker, its members and its routes' admins do",
            me.user(),
            b.name
        ))
    }
}

/// Why a branch in `state` is not submitted, decided on or merged.
fn is_open(state: BranchState, uncommitted: bool, head: Option<&String>) -> Result<(), String> {
    if state != BranchState::Open {
        return Err(format!("the branch is {}, not open", state.as_str()));
    }
    if uncommitted {
        return Err("the branch holds work not committed: commit it on the branch first".into());
    }
    if head.is_none() {
        return Err("nothing is committed on the branch yet".into());
    }
    Ok(())
}

impl NetHost {
    /// Answers `ask` of client `client` (`user`) about a branch of model
    /// `model` on its own queue; an act carried out is answered as an edit
    /// ([`ServerMsg::Response`] of `id`).
    pub(super) fn on_branch(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        model: &str,
        ask: BranchAsk,
    ) -> Result<(), String> {
        let Some(c) = self.clients.get(&client) else {
            return Err("not joined (let go): join again".into());
        };
        let see_as = c.see_as.is_some();
        let me = self.rights_of(user);
        let what = brief(&format!("{model}/{}: {}", ask.branch(), ask.describe()));
        let refusals = self.refusals.get();
        let act = ask.is_act();
        let done = if see_as {
            Err(
                "seeing as another user: the branches are asked for and acted on as yourself \
                 only (join again as yourself)"
                    .into(),
            )
        } else {
            ask.check()
                .and_then(|()| self.answer_on_branch(client, user, id, &me, model, ask))
        };
        let result = match done {
            // (An act: answered with its change; a question held: later.)
            Ok(None) => return Ok(()),
            Ok(Some(r)) => Ok(r),
            Err(e) => {
                // An act refused, or something hidden asked for: audited
                // (unless the edit's own path did).
                if (act || see_as || e == HIDDEN || e == no_line())
                    && self.refusals.get() == refusals
                {
                    self.audit_refused(user, &what, &brief(&e));
                }
                Err(e)
            }
        };
        self.push(client, None, None, Some(ServerMsg::OnBranch { id, result }));
        Ok(())
    }

    fn answer_on_branch(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        me: &Arc<UserRights>,
        model: &str,
        ask: BranchAsk,
    ) -> Result<Option<BranchReply>, String> {
        let branch = ask.branch().to_owned();
        self.line_seen(me, model)?;
        if self.over_a_set(model, &branch) {
            return self.on_set_branch(client, user, id, me, model, ask);
        }
        {
            let m = self.models.get(model).ok_or(HIDDEN)?;
            nr::BranchOf::read(&m.session, model, &branch)
                .filter(|b| b.seen(me))
                .ok_or(HIDDEN)?;
        }
        match ask {
            BranchAsk::Page { checks, .. } => {
                // It tells the branch's overlaps: every open branch is read
                // for it, step by step.
                let held = Held::OnBranch(BranchAsk::Page {
                    branch: branch.clone(),
                    checks,
                });
                if self.hold(client, user, id, model, held)?.is_none() {
                    return Ok(None);
                }
                let page = self
                    .branch_page_view(me, model, &branch, checks)
                    .map_err(|e| self.failed(me, model, e))?;
                Ok(Some(BranchReply::Page(Box::new(PageSeen {
                    seen: state_of(&self.models[model].session, &branch, None)?,
                    page: page.page,
                    checks: page.checks,
                }))))
            }
            BranchAsk::Standing { .. } => self
                .standing(me, model, &branch)
                .map(|s| Some(BranchReply::Standing(Box::new(s))))
                .map_err(|e| self.failed(me, model, e)),
            BranchAsk::Plan {
                routes, choices, ..
            } => self
                .plan(me, model, &branch, routes, &choices)
                .map(|p| Some(BranchReply::Plan(Box::new(p)))),
            BranchAsk::Submit {
                seen,
                reviewers,
                note,
                route,
                ..
            } => {
                match &route {
                    None => self.may_submit(me, model, &branch)?,
                    Some(_) if !reviewers.is_empty() => {
                        return Err("a part submitted again keeps the review's reviewers".into());
                    }
                    Some(r) => self.may_submit_again(me, model, &branch, r)?,
                }
                self.may_review(model, &branch, &reviewers)?;
                self.still(model, &branch, None, &seen)?;
                self.carry_out(
                    client,
                    user,
                    id,
                    me,
                    model,
                    Op::SubmitRouteBranch {
                        name: branch,
                        reviewers,
                        note,
                        route,
                    },
                )
            }
            BranchAsk::Decide {
                seen,
                route,
                approve,
                comment,
                over,
                ..
            } => {
                let right = self.may_decide(me, model, &branch, &route)?;
                self.still(model, &branch, None, &seen)?;
                if approve {
                    // An approval after a reject ends it: by who knows.
                    let unknown: Vec<String> = self.models[model]
                        .session
                        .route_approvals(&branch)
                        .map_err(|e| self.failed(me, model, text(e)))?
                        .into_iter()
                        .filter(|a| a.route == route)
                        .flat_map(|a| a.rejected)
                        .filter(|u| u != user && !over.contains(u))
                        .collect();
                    if !unknown.is_empty() {
                        return Err(format!(
                            "{} rejected it as it is now, and your approval would end that: look \
                             at where it stands, then decide (a program of before 2026-12-25 does \
                             not tell it)",
                            names(&unknown)
                        ));
                    }
                }
                self.carry_out(
                    client,
                    user,
                    id,
                    me,
                    model,
                    Op::DecideRouteApproval {
                        name: branch,
                        route: Some(route),
                        approve,
                        comment,
                        right: Some(right.to_string()),
                    },
                )
            }
            BranchAsk::Reject { seen, comment, .. } => {
                self.may_reject(me, model, &branch)?;
                self.still(model, &branch, None, &seen)?;
                self.carry_out(
                    client,
                    user,
                    id,
                    me,
                    model,
                    Op::DecideRouteApproval {
                        name: branch,
                        route: None,
                        approve: false,
                        comment,
                        right: Some("review on each of its routes".into()),
                    },
                )
            }
            BranchAsk::Merge {
                seen,
                routes,
                message,
                choices,
                ..
            } => {
                self.may_merge(me, model, &branch)?;
                let group = self.group(me, model, &branch, routes.as_deref())?;
                self.still(model, &branch, Some(&group), &seen)?;
                if !me.sees_whole_line(model) {
                    // What the merge would be refused for, in words that
                    // name nothing hidden.
                    let plan = self.plan(me, model, &branch, routes.clone(), &choices)?;
                    if let Some(why) = plan.refusal.or(plan.problem) {
                        return Err(why);
                    }
                    if plan.conflicts.iter().any(|c| c.chosen.is_none()) {
                        return Err("conflicts are still to settle".into());
                    }
                }
                self.carry_out(
                    client,
                    user,
                    id,
                    me,
                    model,
                    Op::MergeRouteBranch {
                        name: branch,
                        routes,
                        message,
                        choices,
                    },
                )
            }
        }
    }

    /// Refused unless branch `branch` (and the mains of `routes`) is as its
    /// user saw it.
    fn still(
        &self,
        model: &str,
        branch: &str,
        routes: Option<&BTreeSet<String>>,
        seen: &str,
    ) -> Result<(), String> {
        if state_of(&self.models[model].session, branch, routes)? == seen {
            Ok(())
        } else {
            Err(CHANGED_SINCE.into())
        }
    }

    /// Carries `op` out as any edit of `user` on main; what it is refused
    /// for told whole to who sees the whole model, else only where the
    /// rights refused it (they name nothing hidden).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn carry_out(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        me: &UserRights,
        model: &str,
        op: Op,
    ) -> Result<Option<BranchReply>, String> {
        let refusals = self.refusals.get();
        self.request_op(
            client,
            user,
            id,
            op,
            MAIN.to_owned(),
            Some(model.to_owned()),
        )
        .map(|()| None)
        .map_err(|e| {
            if self.refusals.get() > refusals {
                e
            } else {
                self.failed(me, model, e)
            }
        })
    }

    /// An answer that could not be worked out, for `me`: whole to who sees
    /// all of model `model`; to others only that it failed (the error may
    /// name what they may not see), the server's log keeping why.
    pub(super) fn failed(&self, me: &UserRights, model: &str, e: String) -> String {
        if e == HIDDEN || me.sees_whole_line(model) {
            return e;
        }
        log(&format!("{}'s question on a branch failed: {e}", me.user()));
        "the server could not do this: ask a network admin (its log says why)".into()
    }

    /// May `me` submit branch `branch` for review?
    fn may_submit(&self, me: &UserRights, model: &str, branch: &str) -> Result<(), String> {
        let s = &self.models.get(model).ok_or(HIDDEN)?.session;
        let br = nr::BranchOf::read(s, model, branch).ok_or(HIDDEN)?;
        may_work(me, &br.as_ref(), "submit")?;
        self.is_ready(model, branch)?;
        if self.open_review(model, branch)?.is_some() {
            return Err("it is submitted for review already".into());
        }
        Ok(())
    }

    /// May `me` submit branch `branch`'s part on `route` again, alone?
    fn may_submit_again(
        &self,
        me: &UserRights,
        model: &str,
        branch: &str,
        route: &str,
    ) -> Result<(), String> {
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let br = nr::BranchOf::read(&m.session, model, branch).ok_or(HIDDEN)?;
        if !br.shows_route(me, &m.places, route) {
            return Err(HIDDEN.into());
        }
        may_work(me, &br.as_ref(), "submit")?;
        self.is_ready(model, branch)?;
        if self.open_review(model, branch)?.is_none() {
            return Err("it is not submitted for review: submit the branch".into());
        }
        let parts = m
            .session
            .route_approvals(branch)
            .map_err(|e| self.failed(me, model, text(e)))?;
        match parts.iter().find(|a| a.route == route) {
            None => Err("the branch changed nothing on it".into()),
            Some(a) => a.not_again().map_or(Ok(()), |why| Err(why.into())),
        }
    }

    /// May `me` reject the whole review of branch `branch`: who may approve
    /// its part on every route it changed?
    fn may_reject(&self, me: &UserRights, model: &str, branch: &str) -> Result<(), String> {
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let br = nr::BranchOf::read(&m.session, model, branch).ok_or(HIDDEN)?;
        let b = br.as_ref();
        let parts = m
            .session
            .route_approvals(branch)
            .map_err(|e| self.failed(me, model, text(e)))?;
        if me.user() == b.maker {
            return Err(format!("{} made it: another user reviews it", me.user()));
        }
        let (no, hidden): (Vec<&str>, Vec<&str>) = parts
            .iter()
            .map(|a| a.route.as_str())
            .filter(|r| may_approve(me, &b, r).is_err())
            .partition(|r| br.shows_route(me, &m.places, r));
        if !(no.is_empty() && hidden.is_empty()) {
            let mut on: Vec<String> = no.iter().map(|r| format!("route {r}")).collect();
            if !hidden.is_empty() {
                on.push(format!("{} route(s) not told to you", hidden.len()));
            }
            return Err(format!(
                "who rejects the whole review may review each of its routes: you may not on {}",
                names(&on)
            ));
        }
        self.is_ready(model, branch)?;
        if self.open_review(model, branch)?.is_none() {
            return Err("it is not submitted for review".into());
        }
        Ok(())
    }

    /// Why branch `branch` (its merge group `routes`; none: whole) is not
    /// merged by anybody, for somebody rejected a part of it as it is now;
    /// a route `me` may not see is not named.
    pub(super) fn rejected_there(
        &self,
        me: &UserRights,
        model: &str,
        branch: &str,
        routes: Option<&BTreeSet<String>>,
    ) -> Result<Option<String>, String> {
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let s = &m.session;
        if !s.branches_with_rejects().map_err(text)?.contains(branch) {
            return Ok(None);
        }
        let br = nr::BranchOf::read(s, model, branch).ok_or(HIDDEN)?;
        let rejected: Vec<String> = s
            .route_approvals(branch)
            .map_err(|e| self.failed(me, model, text(e)))?
            .into_iter()
            .filter(|a| !a.rejected.is_empty() && routes.is_none_or(|r| r.contains(&a.route)))
            .map(|a| {
                if !br.shows_route(me, &m.places, &a.route) {
                    "a route you may not see".into()
                } else if a.route.is_empty() {
                    format!("the model's own history (by {})", a.rejected.join(", "))
                } else {
                    format!("route {} (by {})", a.route, a.rejected.join(", "))
                }
            })
            .collect();
        Ok((!rejected.is_empty()).then(|| {
            format!(
                "rejected on {}: merged there once the part changes, or somebody who may review \
                 the route approves it",
                names(&rejected)
            )
        }))
    }

    /// Can each of `reviewers` be asked for a review of branch `branch`?
    fn may_review(
        &mut self,
        model: &str,
        branch: &str,
        reviewers: &[String],
    ) -> Result<(), String> {
        for r in reviewers {
            let theirs = self.rights.active(r).then(|| self.rights_of(r));
            let s = &self.models[model].session;
            let br = nr::BranchOf::read(s, model, branch).ok_or(HIDDEN)?;
            if !theirs.is_some_and(|t| br.seen(&t)) {
                return Err(format!(
                    "{r} is not a user of this network who may see the branch"
                ));
            }
            if *r == br.maker {
                return Err(format!("{r} made the branch: another user reviews it"));
            }
        }
        Ok(())
    }

    /// Is branch `branch` open, with everything committed?
    fn is_ready(&self, model: &str, branch: &str) -> Result<(), String> {
        let s = &self.models[model].session;
        is_open(
            s.route_branch(branch).map_err(text)?.state,
            s.has_uncommitted(branch).map_err(text)?,
            s.branch_revision(branch).map_err(text)?.as_ref(),
        )
    }

    /// The open review of branch `branch`: its number and reviewers (one
    /// rejected is closed: the branch is submitted again).
    fn open_review(&self, model: &str, branch: &str) -> Result<Option<(i64, Vec<String>)>, String> {
        use ohl_session::collab::ReviewState;
        Ok(self.models[model]
            .session
            .reviews()
            .map_err(text)?
            .into_iter()
            .find(|r| {
                r.branch == branch
                    && r.target == MAIN
                    && matches!(r.state, ReviewState::Open | ReviewState::Approved)
            })
            .map(|r| (r.id, r.reviewers)))
    }

    /// May `me` approve or reject branch `branch`'s part on `route`, and
    /// by which right?
    fn may_decide(
        &self,
        me: &UserRights,
        model: &str,
        branch: &str,
        route: &str,
    ) -> Result<ApprovalRight, String> {
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let br = nr::BranchOf::read(&m.session, model, branch).ok_or(HIDDEN)?;
        if !br.shows_route(me, &m.places, route) {
            return Err(HIDDEN.into());
        }
        let right = may_approve(me, &br.as_ref(), route)?;
        self.is_ready(model, branch)?;
        if self.open_review(model, branch)?.is_none() {
            return Err(
                "it is not submitted for review (a review rejected whole is submitted again)"
                    .into(),
            );
        }
        Ok(right)
    }

    /// May `me` merge branch `branch` (as far as told before the merge is
    /// worked out)?
    fn may_merge(&self, me: &UserRights, model: &str, branch: &str) -> Result<(), String> {
        let s = &self.models.get(model).ok_or(HIDDEN)?.session;
        let br = nr::BranchOf::read(s, model, branch).ok_or(HIDDEN)?;
        may_work(me, &br.as_ref(), "merge")?;
        self.is_ready(model, branch)?;
        if let Some(p) = s.route_branch(branch).map_err(text)?.parent
            && s.route_branch(&p)
                .is_ok_and(|x| x.state != BranchState::Merged)
        {
            let seen = nr::BranchOf::read(s, model, &p).is_some_and(|b| b.seen(me));
            return Err(if seen {
                format!("it is a stage of branch {p}: {p} is merged first")
            } else {
                "it is a stage of another branch, merged first".into()
            });
        }
        Ok(())
    }

    /// The routes a merge of branch `branch` goes into: `asked` (each one
    /// `me` may see), or every one it changed.
    fn group(
        &self,
        me: &UserRights,
        model: &str,
        branch: &str,
        asked: Option<&[String]>,
    ) -> Result<BTreeSet<String>, String> {
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let Some(asked) = asked else {
            let changed = m
                .session
                .route_branch_work(branch)
                .map_err(|e| self.failed(me, model, text(e)))?
                .changed_routes();
            if changed.is_empty() {
                return Err("the branch changed nothing to merge".into());
            }
            return Ok(changed);
        };
        let br = nr::BranchOf::read(&m.session, model, branch).ok_or(HIDDEN)?;
        if !asked.iter().all(|r| br.shows_route(me, &m.places, r)) {
            return Err(HIDDEN.into());
        }
        Ok(asked.iter().cloned().collect())
    }

    /// Where branch `branch` stands and what `me` may do with it.
    fn standing(
        &mut self,
        me: &UserRights,
        model: &str,
        branch: &str,
    ) -> Result<BranchStanding, String> {
        let members = self.branch_members(me, model, branch)?;
        let decide: Vec<(String, Option<String>)> = members
            .routes
            .iter()
            .map(|r| r.approval.route.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|r| {
                let why = self.may_decide(me, model, branch, &r).err();
                (r, why)
            })
            .collect();
        let again = decide
            .iter()
            .map(|(r, _)| (r.clone(), self.may_submit_again(me, model, branch, r).err()))
            .collect();
        let reject = self.may_reject(me, model, branch).err();
        let submit = self.may_submit(me, model, branch).err();
        let merge = self.may_merge(me, model, branch).err();
        let review = self.open_review(model, branch)?;
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let s = &m.session;
        let br = nr::BranchOf::read(s, model, branch).ok_or(HIDDEN)?;
        let b = br.as_ref();
        let work = s.route_branch_work(branch).map_err(text)?;
        // Who reviews it: told to who works on it, and to who decides.
        let told = may_work(me, &b, "see").is_ok()
            || br.routes.iter().any(|r| may_approve(me, &b, r).is_ok());
        Ok(BranchStanding {
            seen: state_of(s, branch, None)?,
            uncommitted: work.uncommitted,
            groups: work
                .groups
                .iter()
                .filter(|g| g.iter().all(|r| br.shows_route(me, &m.places, r)))
                .map(|g| g.iter().cloned().collect())
                .collect(),
            review: review.map(|(id, reviewers)| {
                let all = reviewers.len();
                let reviewers: Vec<String> = reviewers
                    .into_iter()
                    .filter(|r| told || r == me.user())
                    .collect();
                OpenReview {
                    id,
                    hidden: all - reviewers.len(),
                    reviewers,
                }
            }),
            submit,
            merge,
            decide,
            again,
            reject,
            members,
        })
    }

    /// The built or protected routes whose part on branch `branch`, as it
    /// is now, was approved by somebody else who may still approve it, for
    /// a merge by `user`.
    pub(super) fn approved_now(
        &mut self,
        model: &str,
        branch: &str,
        user: &str,
    ) -> Result<BTreeSet<String>, String> {
        let users: BTreeSet<String> = self.models[model]
            .session
            .route_approvals(branch)
            .map(|v| v.into_iter().flat_map(|a| a.approved).collect())
            .unwrap_or_default();
        let of: HashMap<String, Arc<UserRights>> = users
            .into_iter()
            .map(|u| {
                let r = self.rights_of(&u);
                (u, r)
            })
            .collect();
        nr::approved_routes(&self.models[model].session, model, branch, user, &mut |u| {
            of.get(u)
                .cloned()
                .unwrap_or_else(|| Arc::new(UserRights::none(u)))
        })
    }

    /// What merging branch `branch` would change, as `me` may know it;
    /// nothing is changed.
    fn plan(
        &mut self,
        me: &UserRights,
        model: &str,
        branch: &str,
        routes: Option<Vec<String>>,
        choices: &ohl_session::versions::Choices,
    ) -> Result<BranchPlan, String> {
        self.may_merge(me, model, branch)?;
        let group = self.group(me, model, branch, routes.as_deref())?;
        let approved = self.approved_now(model, branch, me.user())?;
        let rejected = self.rejected_there(me, model, branch, Some(&group))?;
        let asked = routes.is_some().then_some(&group);
        let m = self.models.get_mut(model).ok_or(HIDDEN)?;
        let worked = m
            .session
            .with_line(MAIN, |s| s.route_merge_plan(branch, asked, choices));
        let p = match worked {
            Ok(p) => p,
            Err(e) => return Err(self.failed(me, model, text(e))),
        };
        let m = &self.models[model];
        let s = &m.session;
        let br = nr::BranchOf::read(s, model, branch).ok_or(HIDDEN)?;
        let whole = me.sees_whole_line(model);
        let added = if whole {
            Default::default()
        } else {
            s.branch_added(branch).map_err(text)?
        };
        let shown = |k: Kind, id: &str| {
            let on = added.get(&(k, id.to_owned())).map(Vec::as_slice);
            whole || br.shows_added(me, &m.places, (k, id), on)
        };
        let shown_route = |r: &str| br.shows_route(me, &m.places, r);

        // The conflicts of what `me` may see; the others counted.
        let (mut conflicts, unseen) = told_conflicts(p.conflicts, whole, &shown);
        let mut refusal: Option<String> = None;
        let mut refuse = |why: String| {
            refusal.get_or_insert(why);
        };
        if s.has_uncommitted(MAIN).map_err(text)? {
            refuse(MAIN_UNCOMMITTED.into());
        }
        if let Some(why) = rejected {
            refuse(why);
        }
        // The built and protected routes still waiting for an approval.
        let waiting: Vec<String> = self
            .rights
            .guarded_routes(model)
            .keys()
            .filter(|r| {
                let on = Target::Route {
                    line: model,
                    route: r,
                };
                p.routes.contains(**r)
                    && !approved.contains(**r)
                    && !(me.allows(Permission::Edit, &on)
                        && me.allows(Permission::ManageRights, &on))
            })
            .map(|r| {
                if shown_route(r) {
                    format!("route {r}")
                } else {
                    "a route you may not see".into()
                }
            })
            .collect();
        if !waiting.is_empty() {
            refuse(format!(
                "built or protected, waiting for an approval by somebody else: {}",
                names(&waiting)
            ));
        }
        if let Some(why) = conflicts_unseen(unseen) {
            refuse(why);
        }
        // What `me` may not change on main.
        let place = |k: Kind, id: &str| m.places.get(k, id);
        if let Some(why) = kept_from(me, model, &p.changes, &place, &shown) {
            refuse(why);
        }
        if let Some(why) = bounded(&mut conflicts) {
            refuse(why);
        }

        let summary = p.changes.summary();
        let (changes, more, hidden) = told_changes(p.changes, &shown);
        let (routes, hidden_routes): (Vec<String>, Vec<String>) =
            p.routes.iter().cloned().partition(|r| shown_route(r));
        Ok(BranchPlan {
            branch: branch.to_owned(),
            hidden_routes: hidden_routes.len(),
            routes,
            all: p.all,
            seen: state_of(s, branch, Some(&group))?,
            conflicts,
            more,
            hidden,
            changes,
            summary,
            // These may name anything of the model.
            problem: p.problem.map(|t| {
                if whole {
                    t
                } else {
                    log(&format!("merging {model}/{branch}, not valid: {t}"));
                    "(why is told to who sees the whole model)".into()
                }
            }),
            notes: if whole { p.notes } else { Vec::new() },
            refusal,
        })
    }

    /// What branch `branch` of model `model` changes, for a map: every open
    /// branch is read for it, step by step, the question waiting meanwhile.
    pub(super) fn overlay_asked(
        &mut self,
        client: u64,
        user: &str,
        rights: &UserRights,
        model: String,
        branch: String,
    ) -> Result<(), String> {
        let seen = self.line_seen(rights, &model).and_then(|()| {
            nr::BranchOf::read(&self.models[&*model].session, &model, &branch)
                .filter(|b| b.seen(rights))
                .map(|_| ())
                .ok_or_else(|| HIDDEN.to_owned())
        });
        let result = match seen {
            Ok(()) => {
                let held = Held::Overlay(branch.clone());
                match self.hold(client, user, 0, &model, held) {
                    Ok(None) => return Ok(()),
                    Ok(Some(_)) => {
                        let started = Instant::now();
                        let m = self.models.get_mut(&model).expect("found above");
                        let o =
                            nr::branch_overlay(rights, &model, &mut m.session, &m.places, &branch);
                        keep(
                            &mut self.stats.overlay_ms,
                            started.elapsed().as_secs_f64() * 1e3,
                        );
                        o.map_err(|e| self.failed(rights, &model, e))
                    }
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        };
        self.push(
            client,
            None,
            None,
            Some(ServerMsg::BranchOverlay {
                model,
                branch,
                result,
            }),
        );
        Ok(())
    }
}

/// Said while main holds work no commit records.
pub(super) const MAIN_UNCOMMITTED: &str = "main holds changes no commit records yet: they are \
                                           committed first, by who may commit them. Your choices \
                                           are kept.";

/// Whether an object is told to who asks.
type Shown<'a> = &'a dyn Fn(Kind, &str) -> bool;

/// The conflicts of a merge told to who does (`whole`: all), the others
/// counted.
pub(super) fn told_conflicts(
    all: Vec<Conflict>,
    whole: bool,
    shown: Shown<'_>,
) -> (Vec<Conflict>, usize) {
    let (mut told, mut unseen) = (Vec::new(), 0);
    for c in all {
        let c = if whole {
            Some(c)
        } else {
            in_own_words(c).filter(|c| {
                let (key, _) = c.split_key();
                key.split_once(':')
                    .and_then(|(k, id)| Some((Kind::parse(k).ok()?, id)))
                    .is_some_and(|(k, id)| shown(k, id))
            })
        };
        match c {
            Some(c) => told.push(c),
            None => unseen += 1,
        }
    }
    (told, unseen)
}

/// Why a merge with `unseen` conflicts not told is not theirs.
pub(super) fn conflicts_unseen(unseen: usize) -> Option<String> {
    (unseen > 0).then(|| {
        format!(
            "{unseen} conflict(s) are on objects you may not see, or on renumbered ones: \
             somebody who sees the whole model merges it"
        )
    })
}

/// What of `changes` `me` may not change on main (`place`: where an object
/// lies), if anything.
pub(super) fn kept_from<'p>(
    me: &UserRights,
    model: &str,
    changes: &Diff,
    place: &dyn Fn(Kind, &str) -> Option<&'p nr::Place>,
    shown: Shown<'_>,
) -> Option<String> {
    let kept: Vec<String> = changes
        .objects
        .iter()
        .filter_map(|o| {
            let at = place(o.kind, &o.id)?;
            let need = match o.change {
                Change::Added => Permission::Create,
                Change::Removed => Permission::Delete,
                Change::Changed => Permission::Edit,
            };
            (!me.allows(need, &nr::target(model, o.kind, &o.id, Some(at)))).then(|| {
                if shown(o.kind, &o.id) {
                    format!("{} {}", o.kind.as_str().replace('_', " "), o.id)
                } else {
                    "an object you may not see".into()
                }
            })
        })
        .collect();
    (!kept.is_empty()).then(|| {
        format!(
            "you may not change on main: {}; who may merges it",
            names(&kept)
        )
    })
}

/// Bounds `conflicts`: why more than can be settled in a window are settled
/// on the branch.
pub(super) fn bounded(conflicts: &mut Vec<Conflict>) -> Option<String> {
    let all = conflicts.len();
    let mut bytes = 0;
    let fits = conflicts
        .iter()
        .take(CONFLICTS_MAX)
        .take_while(|c| {
            bytes += serde_json::to_string(c).map_or(0, |t| t.len());
            bytes <= CONFLICT_BYTES_MAX
        })
        .count();
    (fits < all).then(|| {
        conflicts.truncate(fits);
        format!(
            "{all} conflicts, more than are settled here: bring the mains' changes into the \
             branch first and settle them there"
        )
    })
}

/// The changes told, bounded, by name (their values are the page's to
/// show); those left out and those not told, counted.
pub(super) fn told_changes(mut changes: Diff, shown: Shown<'_>) -> (Diff, usize, usize) {
    let count = |d: &Diff| d.objects.len() + d.libraries.len();
    let total = count(&changes);
    changes.objects.retain(|o| shown(o.kind, &o.id));
    changes
        .libraries
        .retain(|l| shown(Kind::Library, &format!("{}/{}", l.kind, l.name)));
    let seen = count(&changes);
    changes.objects.truncate(CHANGES_MAX);
    changes.libraries.truncate(CHANGES_MAX);
    for f in changes.objects.iter_mut().flat_map(|o| &mut o.fields) {
        f.before = None;
        f.after = None;
    }
    let more = seen - count(&changes);
    (changes, more, total - seen)
}

/// Names in a refusal, at most [`NAMED`] of them.
fn names(all: &[String]) -> String {
    let mut list: Vec<&str> = Vec::new();
    for n in all {
        if !list.contains(&n.as_str()) {
            list.push(n);
        }
    }
    let more = list.len().saturating_sub(NAMED);
    list.truncate(NAMED);
    let mut out = list.join(", ");
    if more > 0 {
        out.push_str(&format!(" and {more} more"));
    }
    out
}

/// Conflict `c` as somebody is told it who does not see the whole model:
/// only its own object named. `None` for one of an object given another id
/// on a side (or by the merge): its id may be another object's now, so whom
/// it is shown to cannot be told by it.
fn in_own_words(mut c: Conflict) -> Option<Conflict> {
    if c.key.starts_with("library:") || c.split_key().1.is_some() {
        return Some(c);
    }
    let name = c.key.replacen(':', " ", 1);
    let rest = c.what.strip_prefix(&name)?;
    if rest.starts_with(" (deleted on one line;") && !rest.contains("(now ") {
        c.what = format!("{name} (deleted on one line, in use on the other)");
    } else if !rest.is_empty() {
        return None;
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conflict_names_its_own_object_only() {
        let told = |key: &str, what: &str| {
            in_own_words(Conflict {
                key: key.into(),
                what: what.into(),
                base: None,
                ours: None,
                theirs: None,
                chosen: None,
                keep_both: None,
            })
            .map(|c| c.what)
        };
        for (key, what) in [
            ("structure:T6", "structure T6"),
            ("structure:T6/position", "structure T6 position"),
            ("library:cables/x.ohlw", "library file cables/x.ohlw"),
        ] {
            assert_eq!(told(key, what).as_deref(), Some(what));
        }
        // Another object's name is left out.
        let gone = "structure T6 (deleted on one line; on the other, on it: section S4)";
        let said = told("structure:T6", gone).unwrap();
        assert!(!said.contains("S4") && said.contains("deleted"), "{said}");
        // Ids that changed hands: to who sees the whole model only.
        for (key, what) in [
            ("structure:T6", "structure T6 (now T7, ours)"),
            (
                "structure:T6/position",
                "structure T6 position (now T7, theirs)",
            ),
            (
                "structure:T6/id",
                "structure T6: given another id on each side (T6A, T6B)",
            ),
            (
                "structure:T6",
                "structure T6 (deleted on one line; on the other, on it: section S4) (now T7, ours)",
            ),
        ] {
            assert_eq!(told(key, what), None, "{what}");
        }
    }
}
