// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **branches over a working set** on a network's server
//! ([`ohl_session::shared::BranchScope`]: a bundle brought back, or made
//! through the protocol), as OHL-Design's Routes page lists and merges them
//! (2026-12-27), in the messages of the branches over routes
//! ([`crate::on_branch`]): where one stands, what merging it into main
//! would change, merged.
//!
//! - Told to its maker, its team and who sees the whole model; to others it
//!   is a branch that is not there.
//! - Merged by its maker or its team, whole, for the state of the branch
//!   and of main they looked at; carried out as any merge is
//!   ([`NetHost::apply`]), which decides it object by object once more.
//! - It is not reviewed route by route: what it changes on a built or
//!   protected route goes in by that route's admin alone.

use ohl_session::versions::{Choices, MAIN};
use sha2::Digest;

use super::branches::{
    MAIN_UNCOMMITTED, bounded, conflicts_unseen, kept_from, told_changes, told_conflicts,
};
use super::*;
use crate::admin::MembersView;
use crate::on_branch::{BranchAsk, BranchPlan, BranchReply, BranchStanding, CHANGED_SINCE};
use crate::{RouteBranchRow, RouteRef};

/// Said of a review of such a branch.
const NOT_REVIEWED: &str = "a branch over a working set is not reviewed route by route: its \
                            maker or a user of its team merges it. (A project file brought back \
                            is a branch over routes, which is reviewed.)";

/// Said of its page.
const NO_PAGE: &str = "a branch over a working set has no page of what it changes: its merge \
                       shows it first";

/// Said when there is nothing to merge.
const ALL_THERE: &str = "main has all of it: nothing to merge";

fn text(e: ohl_session::SessionError) -> String {
    e.to_string()
}

/// Whether main has every revision of branch `name`.
fn in_main(s: &Session, name: &str) -> Result<bool, String> {
    Ok(s.ahead_behind(name, MAIN).map_err(text)?.0 == 0)
}

/// The state of branch `name` and of main: their last commits, the
/// branch's marked when it holds work not committed.
fn state_of(s: &Session, name: &str) -> Result<String, String> {
    let head = |l: &str| Ok::<_, String>(s.branch_revision(l).map_err(text)?.unwrap_or_default());
    let mark = if s.has_uncommitted(name).map_err(text)? {
        "*"
    } else {
        ""
    };
    let main: String = sha2::Sha256::digest(head(MAIN)?)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(format!("{}{mark}+{main}", head(name)?))
}

impl NetHost {
    /// Whether `branch` of model `model` is a branch over a working set.
    pub(super) fn over_a_set(&self, model: &str, branch: &str) -> bool {
        self.models.get(model).is_some_and(|m| {
            m.session.branch_scope(branch).is_some() && m.session.route_branch(branch).is_err()
        })
    }

    /// Whether `me` works on branch over a working set `branch`.
    fn of_its_team(&self, me: &UserRights, model: &str, branch: &str) -> Result<(), String> {
        let s = &self.models.get(model).ok_or(admin::HIDDEN)?.session;
        nr::check_member(
            &self.rights,
            s,
            &nr::Member::Team(branch.to_owned()),
            me.user(),
        )
    }

    /// The branches over a working set of model `model` that `me` is told
    /// of.
    pub(super) fn set_branch_rows(
        &self,
        me: &UserRights,
        model: &str,
    ) -> Result<Vec<RouteBranchRow>, String> {
        let m = self.models.get(model).ok_or(admin::HIDDEN)?;
        let s = &m.session;
        let whole = me.sees_whole_line(model);
        let mut out = Vec::new();
        for (name, scope) in s.branch_scopes() {
            if !self.over_a_set(model, name)
                || !(whole || self.of_its_team(me, model, name).is_ok())
            {
                continue;
            }
            let merged = in_main(s, name)? && !s.has_uncommitted(name).map_err(text)?;
            out.push(RouteBranchRow {
                name: name.clone(),
                maker: scope.by.clone(),
                state: if merged { "main has all of it" } else { "open" }.to_owned(),
                parent: None,
                description: String::new(),
                routes: scope
                    .routes
                    .iter()
                    .filter(|r| nr::sees(me, model, Kind::Route, r, m.places.get(Kind::Route, r)))
                    .map(|r| RouteRef {
                        route: r.clone(),
                        base: None,
                        merged,
                    })
                    .collect(),
                waiting: Vec::new(),
                rejected: Vec::new(),
                team: Some(scope.team.clone()),
            });
        }
        Ok(out)
    }

    /// Answers `ask` about branch over a working set `branch`.
    pub(super) fn on_set_branch(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        me: &Arc<UserRights>,
        model: &str,
        ask: BranchAsk,
    ) -> Result<Option<BranchReply>, String> {
        let branch = ask.branch().to_owned();
        let works = self.of_its_team(me, model, &branch);
        if works.is_err() && !me.sees_whole_line(model) {
            return Err(admin::HIDDEN.into());
        }
        match ask {
            BranchAsk::Page { .. } => Err(NO_PAGE.into()),
            BranchAsk::Submit { .. } | BranchAsk::Decide { .. } | BranchAsk::Reject { .. } => {
                Err(NOT_REVIEWED.into())
            }
            BranchAsk::Standing { .. } => {
                let merge = self.may_merge_set(me, model, &branch).err();
                let s = &self.models[model].session;
                let scope = s.branch_scope(&branch).ok_or(admin::HIDDEN)?;
                Ok(Some(BranchReply::Standing(Box::new(BranchStanding {
                    members: MembersView {
                        model: model.to_owned(),
                        branch: branch.clone(),
                        maker: scope.by.clone(),
                        state: "open".into(),
                        members: Vec::new(),
                        hidden: 0,
                        routes: Vec::new(),
                        without: Vec::new(),
                        acts: Vec::new(),
                    },
                    seen: state_of(s, &branch)?,
                    uncommitted: s.has_uncommitted(&branch).map_err(text)?,
                    submit: Some(NOT_REVIEWED.into()),
                    reject: Some(NOT_REVIEWED.into()),
                    merge,
                    ..BranchStanding::default()
                }))))
            }
            BranchAsk::Plan {
                routes, choices, ..
            } => {
                whole_only(routes.as_deref())?;
                self.set_plan(me, model, &branch, &choices)
                    .map(|p| Some(BranchReply::Plan(Box::new(p))))
            }
            BranchAsk::Merge {
                seen,
                routes,
                message,
                choices,
                ..
            } => {
                whole_only(routes.as_deref())?;
                self.may_merge_set(me, model, &branch)?;
                if state_of(&self.models[model].session, &branch)? != seen {
                    return Err(CHANGED_SINCE.into());
                }
                if !me.sees_whole_line(model) {
                    // What the merge would be refused for, in words that
                    // name nothing hidden.
                    let plan = self.set_plan(me, model, &branch, &choices)?;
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
                    Op::Merge {
                        other: branch,
                        message,
                        choices,
                    },
                )
            }
        }
    }

    /// May `me` merge branch over a working set `branch` (as far as told
    /// before the merge is worked out)?
    fn may_merge_set(&self, me: &UserRights, model: &str, branch: &str) -> Result<(), String> {
        self.of_its_team(me, model, branch)?;
        let s = &self.models[model].session;
        if s.has_uncommitted(branch).map_err(text)? {
            return Err(
                "the branch holds work not committed: commit it on the branch first".into(),
            );
        }
        if s.branch_revision(branch).map_err(text)?.is_none() {
            return Err("nothing is committed on the branch yet".into());
        }
        if in_main(s, branch)? {
            return Err(ALL_THERE.into());
        }
        Ok(())
    }

    /// What merging branch over a working set `branch` into main would
    /// change, as `me` may know it; nothing is changed.
    fn set_plan(
        &mut self,
        me: &UserRights,
        model: &str,
        branch: &str,
        choices: &Choices,
    ) -> Result<BranchPlan, String> {
        self.may_merge_set(me, model, branch)?;
        let op = Op::Merge {
            other: branch.to_owned(),
            message: None,
            choices: Choices::new(),
        };
        let drafts = {
            let s = &self.models[model].session;
            nr::check_library_need(&self.lib, me.user(), model, MAIN, &op, s).err()
        };
        let m = self.models.get_mut(model).ok_or(admin::HIDDEN)?;
        let worked = m.session.with_line(MAIN, |s| s.merge_plan(branch, choices));
        let p = match worked {
            Ok(p) => p,
            Err(e) => return Err(self.failed(me, model, text(e))),
        };
        let whole = me.sees_whole_line(model);
        let guarded = self.rights.guarded_routes(model);
        // Where what it changes lies on the branch: what it adds has no
        // place on main, what it moves may reach another route.
        let mut there = nr::Places::default();
        if !whole || !guarded.is_empty() {
            let keys: Vec<(Kind, String)> = (p.changes.objects.iter())
                .map(|o| (o.kind, o.id.clone()))
                .collect();
            let m = self.models.get_mut(model).ok_or(admin::HIDDEN)?;
            let placed = m.session.with_line(branch, |s| {
                there.update(s, &keys);
                Ok(())
            });
            if let Err(e) = placed {
                return Err(self.failed(me, model, text(e)));
            }
        }
        let m = &self.models[model];
        let s = &m.session;
        let place = |k: Kind, id: &str| m.places.get(k, id).or_else(|| there.get(k, id));
        let shown = |k: Kind, id: &str| whole || nr::sees(me, model, k, id, place(k, id));

        let mut refusal: Option<String> = None;
        let mut refuse = |why: Option<String>| {
            if let Some(why) = why {
                refusal.get_or_insert(why);
            }
        };
        if s.has_uncommitted(MAIN).map_err(text)? {
            refuse(Some(MAIN_UNCOMMITTED.into()));
        }
        // A protected main takes changes through a review of the whole model.
        refuse(s.check_write_on(me.user(), MAIN).err().map(text));
        // (It names a library file.)
        refuse(drafts.map(|why| self.failed(me, model, why)));
        let mut changed: Vec<(Kind, String)> = (p.changes.objects.iter())
            .map(|o| (o.kind, o.id.clone()))
            .collect();
        changed.extend(
            (p.changes.libraries.iter()).map(|l| (Kind::Library, format!("{}/{}", l.kind, l.name))),
        );
        refuse(
            nr::guarded_by_change(me, model, &changed, [&m.places, &there], &guarded)
                .err()
                .map(|why| {
                    format!(
                        "{why}. A branch over a working set is not reviewed: the route's admin \
                         merges it, or the project file itself is brought back, as a branch over \
                         its routes that somebody approves"
                    )
                }),
        );
        let (mut conflicts, unseen) = told_conflicts(p.conflicts, whole, &shown);
        refuse(conflicts_unseen(unseen));
        refuse(kept_from(me, model, &p.changes, &place, &shown));
        refuse(bounded(&mut conflicts));
        let summary = p.changes.summary();
        let (changes, more, hidden) = told_changes(p.changes, &shown);
        let routes = s.branch_scope(branch).ok_or(admin::HIDDEN)?.routes.clone();
        let (routes, hidden_routes): (Vec<String>, Vec<String>) =
            routes.into_iter().partition(|r| shown(Kind::Route, r));
        Ok(BranchPlan {
            branch: branch.to_owned(),
            hidden_routes: hidden_routes.len(),
            routes,
            all: true,
            seen: state_of(s, branch)?,
            conflicts,
            more,
            hidden,
            changes,
            summary,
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
}

/// A branch over a working set goes in whole.
fn whole_only(routes: Option<&[String]>) -> Result<(), String> {
    match routes {
        None => Ok(()),
        Some(_) => Err("a branch over a working set is merged whole, not route by route".into()),
    }
}
