// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The admin messages 5 on a network's server (2026-12-24; OHL-Server's
//! **Routes** and **Branches** pages; [`crate::admin`] for the messages):
//!
//! - the routes the asker may see, with their settings, last recorded
//!   change, tags and stale marks; a route's history, paged; chosen routes
//!   exported as a project file by the same function as the command line's
//!   `ohl network export-routes` ([`NetHost::export_plan`]), fetched in
//!   pieces as a line's export;
//! - the branches over routes the asker may see ([`nr::route_branch_rows`]),
//!   a branch's page and its overlay on the map ([`nr::seen_branch_page`]),
//!   its members, who may approve, what was done on it;
//! - what a change of a route's settings, or of a right on a branch, would
//!   do ("what changes"), by the store's own rules.
//!
//! Every answer is decided by the rights' one function; what the asker may
//! not see is refused as if it were not there (the same words for both),
//! and the refusal is in the audit. Nothing here changes the network but an
//! export (recorded and audited by the exports' own function): a route's
//! settings and the rights on a branch go through
//! [`crate::admin::AdminAsk::Change`].

use ohl_session::rights::{Assignment, Scope, Subject, may_give_on_branch, role_alias};
use ohl_session::rights::{BranchRef, Permission, RightsCommand, Target, may_approve};
use ohl_session::versions::MAIN;
use ohl_session::working_set::{Pick, WorkingSetSpec};

use super::admin::HIDDEN;
use super::*;
use crate::admin::{
    ACTS_MAX, AdminAsk, AdminReply, ApprovalRow, BRANCHES_MAX, BranchPageView, BranchRoute,
    BranchRow, BranchesView, HISTORY_PAGE_MAX, HistoryView, LastChange, MemberRow, MembersView,
    PAGE_OBJECTS_MAX, PAGE_OVERLAPS_MAX, RevisionRow, RouteRow, RoutesView, TagRow, WhatChanges,
};

/// Said in place of a free text (a commit's message, a tag's note, why
/// results are out of date) to who does not see the whole model: it may
/// name anything of it.
const NOT_SHOWN: &str = "(told to who sees the whole model)";

/// The time spent at once reading what the branches change, on the thread
/// that serves everybody: a branch is read once and kept until it changes;
/// the rest waits for the next step ([`NetHost::read_branches_step`]).
const READ_TIME: Duration = Duration::from_millis(50);

/// Questions of one connection waiting for the branches to be read.
const HELD_MAX: usize = 8;

/// A question waiting until every branch of its model is read.
#[derive(Debug)]
pub(super) struct HeldAsk {
    client: u64,
    user: String,
    id: u64,
    model: String,
    ask: Held,
}

/// What waits.
#[derive(Debug)]
pub(super) enum Held {
    /// An admin message.
    Admin(Box<AdminAsk>),
    /// A user's question on a branch ([`crate::ClientMsg::OnBranch`]).
    OnBranch(crate::on_branch::BranchAsk),
    /// The overlay of a branch ([`crate::ClientMsg::BranchOverlay`]).
    Overlay(String),
}

/// The longest name or list an audit row of these messages holds.
const AUDIT_TEXT: usize = 300;

/// `t` cut to what an audit row holds.
pub(super) fn brief(t: &str) -> String {
    if t.chars().count() <= AUDIT_TEXT {
        t.to_owned()
    } else {
        let cut: String = t.chars().take(AUDIT_TEXT).collect();
        format!("{cut}…")
    }
}

/// Free text `t` of `by` on model `model`, for `me`: whole to who sees the
/// whole model and to who wrote it, else [`NOT_SHOWN`].
fn told(me: &UserRights, model: &str, by: &str, t: String) -> String {
    if t.is_empty() || by == me.user() || me.sees_whole_line(model) {
        t
    } else {
        NOT_SHOWN.to_owned()
    }
}

/// Users or branches named in a note at most.
const NAMED: usize = 10;

/// Names in words, at most [`NAMED`] of them.
fn named(names: &[String]) -> String {
    if names.len() <= NAMED {
        names.join(", ")
    } else {
        format!(
            "{} and {} more",
            names[..NAMED].join(", "),
            names.len() - NAMED
        )
    }
}

impl NetHost {
    /// Answers the admin messages 5 (`me`: the asker's rights; the gate of
    /// [`NetHost::admin`] passed): the answer to push now, or none when it
    /// comes later (an export) — a refusal returned.
    pub(super) fn admin_routes(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        me: &Arc<UserRights>,
        ask: AdminAsk,
    ) -> Result<Option<AdminReply>, String> {
        let on = match &ask {
            AdminAsk::RouteHistory { model, route, .. } => format!("{model}/{route}"),
            AdminAsk::BranchPage { model, branch, .. }
            | AdminAsk::BranchMembers { model, branch }
            | AdminAsk::BranchOverlay { model, branch } => format!("{model}/{branch}"),
            _ => String::new(),
        };
        let what = ask.describe();
        // A branch's page tells its overlaps: every open branch is read for
        // it. Those not read yet are read step by step, other users'
        // requests between; the question waits.
        if let AdminAsk::BranchPage { model, branch, .. }
        | AdminAsk::BranchOverlay { model, branch } = &ask
            && let Some(m) = self.models.get(model)
            && nr::BranchOf::read(&m.session, model, branch).is_some_and(|b| b.seen(me))
            && self
                .hold(
                    client,
                    user,
                    id,
                    &model.clone(),
                    Held::Admin(Box::new(ask.clone())),
                )?
                .is_none()
        {
            return Ok(None);
        }
        let answer = match ask {
            AdminAsk::Routes => self
                .routes_view(me)
                .map(|v| AdminReply::Routes(Box::new(v))),
            AdminAsk::RouteHistory {
                model,
                route,
                skip,
                limit,
            } => self
                .route_history(me, &model, &route, skip, limit)
                .map(|h| AdminReply::RouteHistory(Box::new(h))),
            AdminAsk::ExportRoutes {
                model,
                routes,
                reach,
            } => {
                self.export_routes(client, id, user, me, &model, routes, reach)?;
                return Ok(None);
            }
            AdminAsk::Branches => self
                .branches_view(me)
                .map(|v| AdminReply::Branches(Box::new(v))),
            AdminAsk::BranchPage {
                model,
                branch,
                checks,
            } => self
                .branch_page_view(me, &model, &branch, checks)
                .map(|p| AdminReply::BranchPage(Box::new(p))),
            AdminAsk::BranchMembers { model, branch } => self
                .branch_members(me, &model, &branch)
                .map(|m| AdminReply::BranchMembers(Box::new(m))),
            AdminAsk::BranchOverlay { model, branch } => match self.models.get_mut(&model) {
                Some(m) => nr::branch_overlay(me, &model, &mut m.session, &m.places, &branch),
                None => Err(HIDDEN.into()),
            }
            .map(|o| AdminReply::BranchOverlay(Box::new(o))),
            _ => return Err("not an admin message of the routes and branches (a bug)".into()),
        };
        match answer {
            Ok(r) => Ok(Some(r)),
            Err(e) => {
                if e == HIDDEN {
                    self.audit_refused(user, &brief(&format!("admin: {what} {on}")), &e);
                }
                Err(self.admin_failed(me, e))
            }
        }
    }

    /// Has question `ask` on model `model` wait until every open branch of
    /// it is read (none); all read: given back, to answer now.
    pub(super) fn hold(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        model: &str,
        ask: Held,
    ) -> Result<Option<Held>, String> {
        let left = self
            .models
            .get(model)
            .map_or(0, |m| m.session.read_branches(READ_TIME).unwrap_or(0));
        if left == 0 {
            return Ok(Some(ask));
        }
        if self.held.iter().filter(|h| h.client == client).count() >= HELD_MAX {
            return Err("the branches are being read: ask again in a moment".into());
        }
        self.read_branches_on(model);
        self.held.push(HeldAsk {
            client,
            user: user.to_owned(),
            id,
            model: model.to_owned(),
            ask,
        });
        Ok(None)
    }

    /// The questions of connection `client` still waiting, dropped.
    pub(super) fn forget_held(&mut self, client: u64) {
        self.held.retain(|h| h.client != client);
    }

    /// At the server's start: what every model's branches change is read,
    /// one model after the other in the same small steps as for a question,
    /// each behind what users ask meanwhile. The first question about them
    /// then finds them read, or fewer left. (Not when the network is read
    /// again after a failure: what fails would fail for ever.)
    pub(super) fn read_every_branch(&mut self) {
        self.first_reads = self
            .models
            .iter()
            .filter(|(_, m)| m.session.route_branches().is_ok_and(|b| !b.is_empty()))
            .map(|(code, _)| code.to_string())
            .collect();
        self.read_next_model();
    }

    /// The next model of [`NetHost::read_every_branch`].
    fn read_next_model(&mut self) {
        while let Some(model) = self.first_reads.pop_front() {
            if !self.reading.contains(&model) {
                return self.read_branches_on(&model);
            }
        }
    }

    /// Has the branches of model `model` read step by step.
    fn read_branches_on(&mut self, model: &str) {
        if self.reading.insert(model.to_owned()) {
            let _ = self.admin_jobs.send(Job::Branches {
                model: model.to_owned(),
            });
        }
    }

    /// One step of reading the branches of model `model`
    /// ([`Job::Branches`]): the next one queued behind what others asked
    /// meanwhile; after the last, the questions held are answered.
    pub(super) fn read_branches_step(&mut self, model: &str) {
        let left = self.guarded("reading the branches", |h| {
            h.models.get(model).map_or(Ok(0), |m| {
                m.session
                    .read_branches(READ_TIME)
                    .map_err(|e| e.to_string())
            })
        });
        match left {
            Ok(n) if n > 0 => {
                let _ = self.admin_jobs.send(Job::Branches {
                    model: model.to_owned(),
                });
                return;
            }
            Ok(_) => {}
            // (The question itself then says what is wrong.)
            Err(e) => log(&format!("the branches of {model}: {e}")),
        }
        self.reading.remove(model);
        self.read_next_model();
        let (now, later) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|h: &HeldAsk| h.model == model);
        self.held = later;
        if !now.is_empty() {
            // Decided again by the rights as they are now.
            self.refresh_rights();
        }
        for h in now {
            let HeldAsk {
                client, user, id, ..
            } = h;
            let (what, model) = (format!("a question on {model}'s branches"), h.model);
            let (done, refused): (_, fn(u64, String) -> ServerMsg) = match h.ask {
                Held::Admin(ask) => (
                    self.guarded(&what, |s| s.admin(client, &user, id, *ask)),
                    |id, e| ServerMsg::Admin { id, result: Err(e) },
                ),
                Held::OnBranch(ask) => (
                    self.guarded(&what, |s| s.on_branch(client, &user, id, &model, ask)),
                    |id, e| ServerMsg::OnBranch { id, result: Err(e) },
                ),
                Held::Overlay(branch) => (
                    self.guarded(&what, |s| {
                        s.net_ask(client, &user, NetAsk::BranchOverlay { model, branch })
                    }),
                    |_, e| ServerMsg::Notice { text: e },
                ),
            };
            if let Err(e) = done {
                self.push(client, None, None, Some(refused(id, e)));
            }
        }
    }

    /// An answer that could not be worked out, for `me`: whole to who sees
    /// everything; to others only that it failed (the error may name what
    /// they may not see), the server's log keeping why.
    pub(super) fn admin_failed(&self, me: &UserRights, e: String) -> String {
        if e == HIDDEN || me.sees_everything() {
            return e;
        }
        log(&format!("{}'s question failed: {e}", me.user()));
        "the server could not work this out: ask a network admin (its log says why)".into()
    }

    /// May `me` see route `route` of model `model`?
    pub(super) fn route_seen(&self, me: &UserRights, model: &str, route: &str) -> bool {
        self.models.get(model).is_some_and(|m| {
            m.session.line().routes.iter().any(|r| r.id == route)
                && nr::sees(
                    me,
                    model,
                    Kind::Route,
                    route,
                    m.places.get(Kind::Route, route),
                )
        })
    }

    /// The active users who manage something, the network admins aside:
    /// who may be a route's admin.
    fn managers(&mut self) -> Vec<Arc<UserRights>> {
        self.active_rights()
            .into_iter()
            .filter(|r| {
                r.manages_anything() && !r.allows(Permission::ManageRights, &Target::Network)
            })
            .collect()
    }

    /// The rights of each active user.
    fn active_rights(&mut self) -> Vec<Arc<UserRights>> {
        let users: Vec<String> = self
            .rights
            .users
            .iter()
            .filter(|(_, active)| **active)
            .map(|(u, _)| u.clone())
            .collect();
        users.iter().map(|u| self.rights_of(u)).collect()
    }

    /// The Routes page as `me` may see it.
    fn routes_view(&mut self, me: &UserRights) -> Result<RoutesView, String> {
        let managers = self.managers();
        let all = me.sees_everything();
        let mut out = RoutesView::default();
        for (code, m) in &self.models {
            if !all && !me.sees_some_of_line(code) {
                continue;
            }
            let s = &m.session;
            let line = s.line();
            let first = out.rows.len();
            let last = s.route_last_changes().map_err(|e| e.to_string())?;
            let mut tags: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for t in s.route_refs().map_err(|e| e.to_string())? {
                if t.kind == "tag" {
                    tags.entry(t.route).or_default().push(t.name);
                }
            }
            let stale = s.stale_routes().unwrap_or_default();
            let mut structures: HashMap<&str, usize> = HashMap::new();
            for x in &line.structures {
                if let Some(p) = m.places.get(Kind::Structure, &x.id) {
                    for r in p.routes.iter() {
                        *structures.entry(r.as_str()).or_default() += 1;
                    }
                }
            }
            let mut branches: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for b in nr::route_branch_rows(me, code, s, &m.places)? {
                if b.state == "open" {
                    for r in b.routes.iter().filter(|r| !r.merged) {
                        branches
                            .entry(r.route.clone())
                            .or_default()
                            .push(b.name.clone());
                    }
                }
            }
            for r in &line.routes {
                let place = m.places.get(Kind::Route, &r.id);
                if !all && !nr::sees(me, code, Kind::Route, &r.id, place) {
                    continue;
                }
                let whole = Target::Route {
                    line: code,
                    route: &r.id,
                };
                let own = me.allows(Permission::ManageRights, &whole);
                let set = self
                    .rights
                    .routes
                    .get(&r.id)
                    .filter(|x| x.line == code.as_str());
                out.rows.push(RouteRow {
                    model: code.to_string(),
                    route: r.id.clone(),
                    name: r.name.clone(),
                    admins: own.then(|| {
                        managers
                            .iter()
                            .filter(|x| x.allows(Permission::ManageRights, &whole))
                            .map(|x| x.user().to_owned())
                            .collect()
                    }),
                    owner_group: set.and_then(|x| x.owner_group.clone()),
                    built: set.is_some_and(|x| x.built),
                    protected: set.is_some_and(|x| x.protected),
                    revision: last.get(&r.id).map(|x| x.id.clone()),
                    changed: last.get(&r.id).map(|x| LastChange {
                        time: x.time.clone(),
                        user: x.author.clone(),
                        what: told(me, code, &x.author, x.message.clone()),
                    }),
                    tags: tags.remove(&r.id).unwrap_or_default(),
                    stale: stale
                        .get(&r.id)
                        .map(|x| told(me, code, "", super::admin_cf::stale_words(x))),
                    structures: structures.get(r.id.as_str()).copied().unwrap_or(0),
                    branches: branches.remove(&r.id).unwrap_or_default(),
                    may_export: me.allows(Permission::Export, &whole)
                        && me.allows(Permission::Edit, &whole),
                    may_guard: me.allows(Permission::Lock, &whole),
                    may_own: own,
                });
            }
            if out.rows.len() > first && s.has_uncommitted(MAIN).map_err(|e| e.to_string())? {
                out.unrecorded.push(code.to_string());
            }
        }
        Ok(out)
    }

    /// A page of route `route`'s history.
    fn route_history(
        &self,
        me: &UserRights,
        model: &str,
        route: &str,
        skip: usize,
        limit: usize,
    ) -> Result<HistoryView, String> {
        if !self.route_seen(me, model, route) {
            return Err(HIDDEN.into());
        }
        let limit = if limit == 0 {
            100
        } else {
            limit.min(HISTORY_PAGE_MAX)
        };
        let s = &self.models[model].session;
        let (rows, total) = s
            .route_history_page(route, skip, limit)
            .map_err(|e| e.to_string())?;
        let refs = s.route_refs().map_err(|e| e.to_string())?;
        let main = refs
            .iter()
            .find(|f| f.route == route && f.kind == "branch" && f.name == MAIN)
            .map(|f| f.revision.clone());
        let tags: Vec<TagRow> = refs
            .into_iter()
            .filter(|t| t.route == route && t.kind == "tag")
            .map(|t| TagRow {
                name: t.name,
                revision: t.revision,
                made: LastChange {
                    time: t.time,
                    what: told(me, model, &t.user, t.note),
                    user: t.user,
                },
            })
            .collect();
        Ok(HistoryView {
            model: model.to_owned(),
            route: route.to_owned(),
            skip,
            rows: rows
                .into_iter()
                .map(|r| RevisionRow {
                    merge: r.parents.len() > 1,
                    main: main.as_ref() == Some(&r.id),
                    tags: tags
                        .iter()
                        .filter(|t| t.revision == r.id)
                        .map(|t| t.name.clone())
                        .collect(),
                    change: LastChange {
                        time: r.time,
                        what: told(me, model, &r.author, r.message),
                        user: r.author,
                    },
                    id: r.id,
                })
                .collect(),
            total,
            tags,
        })
    }

    /// Starts exporting `routes` of model `model` for client `client`:
    /// decided by the working sets' own export ([`NetHost::export_plan`]:
    /// each object exportable, something of each route editable, recorded
    /// and audited), written on the exports' thread, then fetched.
    #[allow(clippy::too_many_arguments)]
    fn export_routes(
        &mut self,
        client: u64,
        id: u64,
        user: &str,
        me: &Arc<UserRights>,
        model: &str,
        mut routes: Vec<String>,
        reach: Option<f64>,
    ) -> Result<(), String> {
        routes.sort();
        routes.dedup();
        if routes.is_empty() {
            return Err("choose the routes to export".into());
        }
        let name = match routes.as_slice() {
            [one] => format!("{model}-{one}.ohl"),
            more => format!("{model}-{}-routes.ohl", more.len()),
        };
        let spec = WorkingSetSpec {
            name: String::new(),
            model: model.to_owned(),
            picks: routes
                .into_iter()
                .map(|route| Pick::Route { route })
                .collect(),
        };
        // How many first: a refusal's audit row holds no endless list.
        check_picks(&spec)?;
        // The first route the asker may not see tells nothing of itself.
        let route_of = |p: &Pick| match p {
            Pick::Route { route } => route.clone(),
            _ => String::new(),
        };
        let list: Vec<String> = spec.picks.iter().map(route_of).collect();
        if list.iter().any(|r| !self.route_seen(me, model, r)) {
            self.audit_refused(
                user,
                &brief(&format!(
                    "admin: export routes {model}: {}",
                    list.join(", ")
                )),
                HIDDEN,
            );
            return Err(HIDDEN.into());
        }
        self.start_routes_export(client, id, user, me, spec, reach, &name)
    }

    /// The branches over routes `me` may see, over every model.
    fn branches_view(&mut self, me: &UserRights) -> Result<BranchesView, String> {
        let all = me.sees_everything();
        let mut rows = Vec::new();
        let mut uncounted = 0;
        let mut unread: Vec<String> = Vec::new();
        for (code, m) in &self.models {
            if !all && !me.sees_some_of_line(code) {
                continue;
            }
            let s = &m.session;
            let list = nr::route_branch_rows(me, code, s, &m.places)?;
            if list.is_empty() {
                continue;
            }
            let records = s.route_branches().map_err(|e| e.to_string())?;
            let heads: HashMap<String, String> = s
                .refs()
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|r| r.kind == ohl_session::versions::RefKind::Branch)
                .filter_map(|r| Some((r.name, r.revision?)))
                .collect();
            let read: HashMap<&str, nr::BranchOf> = records
                .iter()
                .map(|(n, r)| (n.as_str(), nr::BranchOf::of(code, n, r)))
                .collect();
            // What each changes, counted from what is read of it; not every
            // branch read yet: read on step by step, counted at the next
            // question.
            let whole = me.sees_whole_line(code);
            let left = s.read_branches(READ_TIME).unwrap_or(0);
            let mut counts = s
                .branches_counted(&|b, k, id, added| {
                    whole
                        || read
                            .get(b)
                            .is_some_and(|b| b.shows_added(me, &m.places, (k, id), added))
                })
                .unwrap_or_default();
            if left > 0 {
                unread.push(code.to_string());
            }
            let mut acts: HashMap<String, LastChange> = HashMap::new();
            for a in s.route_branch_audit(None).map_err(|e| e.to_string())? {
                acts.insert(
                    a.branch,
                    LastChange {
                        time: a.time,
                        user: a.user,
                        what: a.act,
                    },
                );
            }
            for b in list {
                let head = heads
                    .get(&b.name)
                    .and_then(|r| s.revision(r).ok())
                    .map(|r| LastChange {
                        time: r.time,
                        what: told(me, code, &r.author, r.message),
                        user: r.author,
                    });
                let last = match (acts.remove(&b.name), head) {
                    (Some(a), Some(h)) => Some(if h.time > a.time { h } else { a }),
                    (a, h) => a.or(h),
                };
                let covered = records.get(&b.name).map_or(0, |r| r.covered.len());
                let of = read.get(b.name.as_str());
                let may_give = b.state == "open"
                    && of.is_some_and(|x| {
                        x.routes
                            .iter()
                            .any(|r| may_give_on_branch(me, &x.as_ref(), &on(x, r)).is_ok())
                    });
                let count = counts.remove(&b.name);
                if left > 0 && matches!(b.state.as_str(), "open" | "stage") {
                    uncounted += 1;
                }
                rows.push(BranchRow {
                    model: code.to_string(),
                    reached: count
                        .iter()
                        .flat_map(|c| &c.reached)
                        .filter(|r| whole || of.is_some_and(|x| x.shows_route(me, &m.places, r)))
                        .cloned()
                        .collect(),
                    hidden_routes: covered.saturating_sub(b.routes.len()),
                    objects: count.as_ref().map(|c| c.objects),
                    overlaps: count
                        .into_iter()
                        .flat_map(|c| c.overlaps)
                        .filter(|o| whole || read.get(o.as_str()).is_some_and(|x| x.seen(me)))
                        .collect(),
                    last,
                    may_give,
                    branch: b,
                });
            }
        }
        let time = |r: &BranchRow| r.last.as_ref().map(|l| l.time.clone());
        let closed = |r: &BranchRow| !matches!(r.branch.state.as_str(), "open" | "stage");
        rows.sort_by(|a, b| {
            closed(a)
                .cmp(&closed(b))
                .then_with(|| time(b).cmp(&time(a)))
                .then_with(|| a.branch.name.cmp(&b.branch.name))
        });
        let total = rows.len();
        rows.truncate(BRANCHES_MAX);
        for model in unread {
            self.read_branches_on(&model);
        }
        Ok(BranchesView {
            rows,
            total,
            uncounted,
        })
    }

    /// Branch `branch`'s page, with its checks when asked.
    pub(super) fn branch_page_view(
        &self,
        me: &UserRights,
        model: &str,
        branch: &str,
        checks: bool,
    ) -> Result<BranchPageView, String> {
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let mut page = nr::seen_branch_page(me, model, &m.session, &m.places, branch)?;
        page.shorten(PAGE_OBJECTS_MAX, PAGE_OVERLAPS_MAX);
        let checks = if checks {
            let br = nr::BranchOf::read(&m.session, model, branch).ok_or(HIDDEN)?;
            let mut rows = m.session.branch_checks(branch).map_err(|e| e.to_string())?;
            rows.retain(|r| br.shows(me, &m.places, Kind::Report, &r.report));
            Some(rows)
        } else {
            None
        };
        Ok(BranchPageView {
            model: model.to_owned(),
            page,
            checks,
        })
    }

    /// Branch `branch`'s members, approvals and acts as `me` may know them.
    pub(super) fn branch_members(
        &mut self,
        me: &UserRights,
        model: &str,
        branch: &str,
    ) -> Result<MembersView, String> {
        // Who may approve is asked of each active user.
        let active = self.active_rights();
        let givers: HashMap<String, Arc<UserRights>> = self
            .rights
            .assignments
            .iter()
            .filter(|a| {
                a.scope.branch.as_deref() == Some(branch) && a.scope.line.as_deref() == Some(model)
            })
            .map(|a| a.by.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|u| (u.clone(), self.rights_of(&u)))
            .collect();
        let m = self.models.get(model).ok_or(HIDDEN)?;
        let s = &m.session;
        let br = nr::BranchOf::read(s, model, branch)
            .filter(|b| b.seen(me))
            .ok_or(HIDDEN)?;
        let record = s.route_branch(branch).map_err(|e| e.to_string())?;
        let e = |e: ohl_session::SessionError| e.to_string();
        let open = record.state == ohl_session::route_branches::BranchState::Open;
        let work = open || record.state == ohl_session::route_branches::BranchState::Stage;
        let b = br.as_ref();
        let gives = |r: &str| may_give_on_branch(me, &b, &on(&br, r)).is_ok();
        let shown = |r: &str| br.shows_route(me, &m.places, r);
        let mine: BTreeSet<Subject> = std::iter::once(Subject::User(me.user().to_owned()))
            .chain(
                self.rights
                    .groups_of(me.user())
                    .into_iter()
                    .map(|g| Subject::Group(g.to_owned())),
            )
            .collect();

        let mut out = MembersView {
            model: model.to_owned(),
            branch: branch.to_owned(),
            maker: record.by.clone(),
            state: record.state.as_str().to_owned(),
            ..MembersView::default()
        };
        // The grants on it.
        for a in self.rights.assignments.iter().filter(|a| {
            a.scope.branch.as_deref() == Some(branch) && a.scope.line.as_deref() == Some(model)
        }) {
            let route = a.scope.route.clone().unwrap_or_default();
            let may = gives(&route) || me.manages(&a.scope);
            if !(may || a.by == me.user() || mine.contains(&a.subject)) {
                out.hidden += 1;
                continue;
            }
            out.members.push(MemberRow {
                gives: self.given(a, &b, givers.get(&a.by).map(|r| &**r)),
                may_take: a.by == me.user() || (open && !a.deny && may),
                assignment: a.clone(),
            });
        }
        // Its routes: covered, then reached; where each one's approval
        // stands.
        let approvals: BTreeMap<String, ApprovalRow> = if work {
            s.route_approvals(branch)
                .map_err(e)?
                .into_iter()
                .map(|a| (a.route.clone(), a.into()))
                .collect()
        } else {
            BTreeMap::new()
        };
        let guarded = self.rights.guarded_routes(model);
        let names: HashMap<&str, &str> = s
            .line()
            .routes
            .iter()
            .map(|r| (r.id.as_str(), r.name.as_str()))
            .collect();
        let routes: BTreeSet<&String> = record.covered.iter().chain(approvals.keys()).collect();
        for r in routes {
            if !shown(r) {
                continue;
            }
            let covered = record.covered.contains(r);
            let may_give = open && br.routes.contains(r) && gives(r);
            let manages = me.allows(
                Permission::ManageRights,
                &Target::Route {
                    line: model,
                    route: r,
                },
            );
            let guard = guarded
                .get(r.as_str())
                .map_or("", |g| g.guard_word())
                .to_owned();
            out.routes.push(BranchRoute {
                name: names.get(r.as_str()).copied().unwrap_or("").to_owned(),
                covered,
                guard,
                approval: approvals.get(r).cloned().unwrap_or_else(|| ApprovalRow {
                    route: r.clone(),
                    ..ApprovalRow::default()
                }),
                approvers: (work && (may_give || manages)).then(|| {
                    active
                        .iter()
                        .filter(|u| {
                            !u.allows(Permission::ManageRights, &Target::Network)
                                && may_approve(u, &b, r).is_ok()
                        })
                        .map(|u| u.user().to_owned())
                        .collect()
                }),
                may_give,
                route: r.clone(),
            });
        }
        // After a widening: the grants not given on a route it covers.
        let known: BTreeSet<i64> = out.members.iter().map(|x| x.assignment.id).collect();
        for r in out.routes.iter().filter(|r| r.may_give) {
            for a in self.rights.branch_grants_without(model, branch, &r.route) {
                if known.contains(&a.id) {
                    out.without.push((a.id, r.route.clone()));
                }
            }
        }
        out.acts = s
            .route_branch_audit(Some(branch))
            .map_err(e)?
            .into_iter()
            .rev()
            .take(ACTS_MAX)
            .map(|a| LastChange {
                what: if a.detail.is_empty() {
                    a.act
                } else {
                    format!("{}: {}", a.act, told(me, model, &a.user, a.detail))
                },
                time: a.time,
                user: a.user,
            })
            .collect();
        Ok(out)
    }

    /// What grant `a` on branch `b` gives there: its role's permissions,
    /// each only while its giver (`giver`) holds it there (R4's cap).
    fn given(&self, a: &Assignment, b: &BranchRef, giver: Option<&UserRights>) -> Vec<Permission> {
        let perms = match a.role.as_deref().map(role_alias) {
            Some(r) => self.rights.roles.get(r).map(|(p, _)| p.list()),
            None => Some(Permission::ALL.to_vec()),
        }
        .unwrap_or_default();
        if a.deny {
            return perms;
        }
        let whole = Target::Route {
            line: b.line,
            route: a.scope.route.as_deref().unwrap_or_default(),
        };
        let there = Target::OnBranch {
            branch: *b,
            target: &whole,
        };
        perms
            .into_iter()
            .filter(|p| giver.is_some_and(|g| g.allows(*p, &there)))
            .collect()
    }

    /// Whether `command` names a route, a branch or an assignment `me` may
    /// not see (or that is not there): refused alike, before the store says which.
    pub(super) fn command_hidden(&self, me: &UserRights, command: &RightsCommand) -> bool {
        if me.sees_everything() || me.allows(Permission::ManageRights, &Target::Network) {
            return false;
        }
        let route_hidden = |line: Option<&str>, route: &str| match line {
            Some(l) => !self.route_seen(me, l, route),
            None => !self.models.keys().any(|l| self.route_seen(me, l, route)),
        };
        match command {
            RightsCommand::SetRoute { route, .. } => route_hidden(None, route),
            RightsCommand::Assign { scope, .. } => match (&scope.branch, &scope.line) {
                (Some(name), Some(line)) => !self.models.get(line.as_str()).is_some_and(|m| {
                    nr::BranchOf::read(&m.session, line, name).is_some_and(|b| b.seen(me))
                }),
                (Some(_), None) => true,
                (None, line) => scope
                    .route
                    .as_deref()
                    .is_some_and(|r| route_hidden(line.as_deref(), r)),
            },
            // An assignment known to them: given by them, on what they
            // manage, on a branch whose rights they give, or their own.
            RightsCommand::Unassign { id } => {
                let Some(a) = self.rights.assignments.iter().find(|a| a.id == *id) else {
                    return true;
                };
                let on_their_branch = match (&a.scope.branch, &a.scope.line) {
                    (Some(name), Some(line)) => self.models.get(line.as_str()).is_some_and(|m| {
                        nr::BranchOf::read(&m.session, line, name)
                            .is_some_and(|b| may_give_on_branch(me, &b.as_ref(), &a.scope).is_ok())
                    }),
                    _ => false,
                };
                let own = match &a.subject {
                    Subject::User(u) => u == me.user(),
                    Subject::Group(g) => {
                        self.rights.groups_of(me.user()).into_iter().any(|x| x == g)
                    }
                };
                !(a.by == me.user() || me.manages(&a.scope) || on_their_branch || own)
            }
            _ => false,
        }
    }

    /// What `command` changes, nothing saved: worked out on a copy of the
    /// rights, with what saving it would be refused for (the store's own
    /// rules) and what a route's settings or a right on a branch mean. Who
    /// may not make the change learns only that — never what others hold.
    pub(super) fn preview(
        &mut self,
        me: &UserRights,
        network_admin: bool,
        command: &RightsCommand,
    ) -> WhatChanges {
        let refused = |why: &str| WhatChanges {
            notes: vec![format!("{why}: saving it will be refused")],
            ..WhatChanges::default()
        };
        if self.command_hidden(me, command) {
            self.audit_refused(me.user(), "admin: what a change would do", HIDDEN);
            return refused(HIDDEN);
        }
        match command {
            RightsCommand::SetRoute {
                route,
                owner_group,
                built,
                protected,
            } => self.preview_route(me, route, owner_group.as_deref(), *built, *protected),
            RightsCommand::Assign { deny: true, .. } if !network_admin => {
                refused("a deny is set by network admins only")
            }
            RightsCommand::Assign { scope, .. } if scope.branch.is_some() => {
                self.preview_grant(me, command)
            }
            RightsCommand::Assign { scope, .. } if !network_admin && !me.manages(scope) => {
                refused("you do not manage rights on that scope")
            }
            RightsCommand::Unassign { id } => {
                let Some(a) = self
                    .rights
                    .assignments
                    .iter()
                    .find(|a| a.id == *id)
                    .cloned()
                else {
                    return refused(&format!("no assignment #{id}"));
                };
                match self.may_take(me, network_admin, &a) {
                    Ok(()) => crate::admin::what_changes(&self.rights, command),
                    Err(why) => refused(&why),
                }
            }
            RightsCommand::Assign { .. } => crate::admin::what_changes(&self.rights, command),
            _ if !network_admin => refused("network admins only"),
            RightsCommand::ReissueInvitation { name } => {
                let mut w = crate::admin::what_changes(&self.rights, command);
                w.notes
                    .push(if self.clients.values().any(|c| c.user == *name) {
                        format!("{name} is connected now")
                    } else {
                        format!("{name} is not connected now")
                    });
                w
            }
            _ => crate::admin::what_changes(&self.rights, command),
        }
    }

    /// May `me` take assignment `a` away (the store's rule)?
    fn may_take(&self, me: &UserRights, network_admin: bool, a: &Assignment) -> Result<(), String> {
        if a.deny {
            return if network_admin {
                Ok(())
            } else {
                Err("a deny is taken away by network admins only".into())
            };
        }
        if let (Some(name), Some(line)) = (&a.scope.branch, &a.scope.line) {
            if a.by == me.user() {
                return Ok(());
            }
            let m = self.models.get(line.as_str());
            let b = m.and_then(|m| nr::BranchOf::read(&m.session, line, name));
            return match (m, b) {
                (Some(m), Some(b))
                    if m.session.route_branch(name).is_ok_and(|r| {
                        r.state == ohl_session::route_branches::BranchState::Open
                    }) =>
                {
                    if may_give_on_branch(me, &b.as_ref(), &a.scope).is_ok() || me.manages(&a.scope)
                    {
                        Ok(())
                    } else {
                        Err(
                            "a right on a branch is taken back by its giver, the branch's maker \
                             and its route's admins"
                                .into(),
                        )
                    }
                }
                _ => Err(
                    "the branch is not open: its rights count for nothing there any more, and only \
                     their giver takes them back"
                        .into(),
                ),
            };
        }
        if network_admin || me.manages(&a.scope) {
            Ok(())
        } else {
            Err("you do not manage rights on that assignment's scope".into())
        }
    }

    /// "What changes" of a right given on a branch.
    fn preview_grant(&mut self, me: &UserRights, command: &RightsCommand) -> WhatChanges {
        let RightsCommand::Assign {
            subject,
            role,
            scope,
            note,
            ..
        } = command
        else {
            return WhatChanges::default();
        };
        let line = scope.line.clone().unwrap_or_default();
        let name = scope.branch.clone().unwrap_or_default();
        let refused = |why: String| WhatChanges {
            notes: vec![format!("{why}: saving it will be refused")],
            ..WhatChanges::default()
        };
        let Some(m) = self.models.get(line.as_str()) else {
            return refused(format!("the network has no model {line}"));
        };
        let open = m
            .session
            .route_branch(&name)
            .is_ok_and(|r| r.state == ohl_session::route_branches::BranchState::Open);
        let Some(b) = nr::BranchOf::read(&m.session, &line, &name).filter(|_| open) else {
            return refused(format!("no open branch {name} on model {line}"));
        };
        if let Err(why) = may_give_on_branch(me, &b.as_ref(), scope) {
            return refused(why);
        }
        let mut w = crate::admin::what_changes(&self.rights, command);
        w.notes.retain(|n| n != "nobody's rights change");
        w.notes.push(format!(
            "it counts on branch {name} only, on route {}: never on main nor on another branch, \
             and no longer once the branch is merged or dropped",
            scope.route.as_deref().unwrap_or_default()
        ));
        if *subject == Subject::User(b.maker.clone()) {
            w.notes.push(format!(
                "{} made the branch: they work on it already",
                b.maker
            ));
        }
        let a = Assignment {
            id: 0,
            subject: subject.clone(),
            role: role.clone(),
            deny: false,
            scope: scope.clone(),
            by: me.user().to_owned(),
            note: note.clone(),
        };
        let of_role = role
            .as_deref()
            .and_then(|r| self.rights.roles.get(role_alias(r)))
            .map(|(p, _)| p.list())
            .unwrap_or_default();
        let gives = self.given(&a, &b.as_ref(), Some(me));
        let capped: Vec<&str> = of_role
            .iter()
            .filter(|p| !gives.contains(p))
            .map(|p| p.as_str())
            .collect();
        if !capped.is_empty() {
            w.notes.push(format!(
                "a right on a branch is capped by what its giver holds there: of this role you \
                 hold {}, so {} is not given",
                if gives.is_empty() {
                    "nothing".to_owned()
                } else {
                    gives
                        .iter()
                        .map(|p| p.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                },
                capped.join(", ")
            ));
        }
        w
    }

    /// "What changes" of a route's settings: from what to what, and what
    /// built or protected changes for whom.
    fn preview_route(
        &mut self,
        me: &UserRights,
        route: &str,
        owner_group: Option<&str>,
        built: Option<bool>,
        protected: Option<bool>,
    ) -> WhatChanges {
        let mut w = WhatChanges::default();
        let Some(line) = self
            .models
            .iter()
            .find(|(_, m)| m.session.line().routes.iter().any(|r| r.id == route))
            .map(|(c, _)| c.to_string())
        else {
            w.notes.push(format!(
                "no route {route} in the network: saving it will be refused"
            ));
            return w;
        };
        let whole = Target::Route { line: &line, route };
        let was = self.rights.routes.get(route).cloned().unwrap_or_default();
        let group = owner_group.map(str::trim);
        let refusal = if group.is_some() && !me.allows(Permission::ManageRights, &whole) {
            Some("a route's owner group is set by who manages rights on the route whole".to_owned())
        } else if (built.is_some() || protected.is_some()) && !me.allows(Permission::Lock, &whole) {
            Some("built and protected are set by who may lock the route whole".to_owned())
        } else {
            group
                .filter(|g| !g.is_empty() && !self.rights.groups.contains_key(*g))
                .map(|g| format!("no group {g}"))
        };
        if let Some(why) = refusal {
            w.notes.push(format!("{why}: saving it will be refused"));
            return w;
        }
        let mut now = was.clone();
        if let Some(g) = group {
            now.owner_group = (!g.is_empty()).then(|| g.to_owned());
        }
        now.built = built.unwrap_or(was.built);
        now.protected = protected.unwrap_or(was.protected);
        if now.owner_group != was.owner_group {
            let words = |g: &Option<String>| g.clone().unwrap_or_else(|| "none".into());
            w.notes.push(format!(
                "owner group: {} becomes {} (who answers for the route; it gives nobody a right \
                 by itself)",
                words(&was.owner_group),
                words(&now.owner_group)
            ));
        }
        for (word, a, b) in [
            ("built", was.built, now.built),
            ("protected", was.protected, now.protected),
        ] {
            if a != b {
                w.notes.push(format!(
                    "{word}: {} becomes {}",
                    if a { "yes" } else { "no" },
                    if b { "yes" } else { "no" }
                ));
            }
        }
        if w.notes.is_empty() {
            w.notes.push("nothing changes".into());
            return w;
        }
        if now.guarded() == was.guarded() {
            return w;
        }
        // Who edits the route on main without being its admin.
        let designers: Vec<String> = self
            .active_rights()
            .into_iter()
            .filter(|u| {
                u.allows(Permission::Edit, &whole) && !u.allows(Permission::ManageRights, &whole)
            })
            .map(|u| u.user().to_owned())
            .collect();
        let tell = me.allows(Permission::ManageRights, &whole);
        let who = if designers.is_empty() {
            "nobody else edits the whole route now".to_owned()
        } else if tell {
            format!("{} user(s): {}", designers.len(), named(&designers))
        } else {
            format!("{} user(s)", designers.len())
        };
        let m = &self.models[line.as_str()];
        let over: Vec<String> = nr::route_branch_rows(me, &line, &m.session, &m.places)
            .unwrap_or_default()
            .into_iter()
            .filter(|b| b.state == "open" && b.routes.iter().any(|r| r.route == route && !r.merged))
            .map(|b| b.name)
            .collect();
        if now.guarded() {
            w.notes.push(format!(
                "from now on only its route admins and the network admins change the route on \
                 main; who else edits it works on a branch, whose part on this route somebody \
                 else approves before it is merged ({who})"
            ));
            if !over.is_empty() {
                w.notes.push(format!(
                    "{} open branch(es) over it need that approval from now on: {}",
                    over.len(),
                    named(&over)
                ));
            }
        } else {
            w.notes.push(format!(
                "who may edit the route changes it on main again, without an approval ({who})"
            ));
            if !over.is_empty() {
                w.notes.push(format!(
                    "{} open branch(es) over it need no approval for this route any more: {}",
                    over.len(),
                    named(&over)
                ));
            }
        }
        w
    }
}

/// A scope on branch `b`, on its route `route`.
fn on(b: &nr::BranchOf, route: &str) -> Scope {
    Scope {
        line: Some(b.line.to_owned()),
        route: Some(route.to_owned()),
        branch: Some(b.name.to_owned()),
        ..Scope::default()
    }
}
