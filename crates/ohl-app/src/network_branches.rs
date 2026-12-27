// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The branches over routes of a network joined to, as its server tells
//! them (2026-12-24): a working set's replica holds a part of the line and
//! none of its branches, so what the **Routes** page of Versions shows
//! there — the branches, what one changes, where it stands, what merging
//! it would change — is asked of the server, and what is done there —
//! submitted, approved, rejected, merged — is done by it
//! ([`ohl_server::on_branch`]).
//!
//! Nothing is waited for: a question is sent after a frame ([`exchange`]),
//! its answer taken between two frames with the server's other messages
//! ([`crate::model::Model::poll_remote`]) and kept here ([`NetBranches`])
//! until the next one. The page draws what is kept, and says when an
//! answer is still to come.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ohl_server::on_branch::{
    BranchAsk, BranchPlan, BranchReply, BranchStanding, ON_BRANCH_FROM, PageSeen,
};
use ohl_server::{ClientMsg, RouteBranchRow};
use ohl_session::versions::Choices;

use crate::app::Ready;
use crate::merge_plan::Source;
use crate::model::Model;
use crate::versions_routes::RoutesPage;

/// An answer not come after this long is no more waited for.
const ANSWER_MAX: Duration = Duration::from_secs(120);

/// Where a branch stands is asked again after this long while it is shown
/// (somebody else commits, approves or merges).
const STANDING_AGAIN: Duration = Duration::from_secs(30);

/// Questions sent at once at most, and then one more after each
/// [`QUESTION_EVERY`]: below what the server takes of a connection (8, then
/// 4 a second), which its other questions share. One not sent is asked for
/// again by the next frame; an act is always sent.
const QUESTIONS: u32 = 5;
const QUESTION_EVERY: Duration = Duration::from_millis(350);

/// Said in place of an answer that did not come.
const NO_ANSWER: &str = "no answer from the server: Ask again asks it once more";

/// What the page asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Call {
    /// The branches listed.
    List,
    /// Everything told, asked for again.
    Again,
    /// A question about a branch, or an act on it.
    Ask(BranchAsk),
    /// This branch over a working set deleted.
    Delete(String),
}

/// What an answer kept is of: a branch.
#[derive(Debug)]
struct Kept<T> {
    branch: String,
    result: Result<T, String>,
    at: Instant,
    /// Something was done since: asked for again.
    old: bool,
}

/// A plan's question: the branch, the merge group, the choices.
type PlanOf = (String, Option<Vec<String>>, Choices);

/// How an act ended, for the page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Acted {
    /// What was asked.
    pub ask: BranchAsk,
    /// What was done, or why not.
    pub result: Result<String, String>,
}

/// The branches over routes as the server told them.
#[derive(Debug, Default)]
pub(crate) struct NetBranches {
    /// A branch over a working set the server is asked to delete: the
    /// question's id, the branch.
    deleting: Option<(u64, String, Instant)>,
    /// How the last deletion ended, for the page: the branch, why not.
    deleted: Option<(String, Result<String, String>)>,
    /// The questions sent, by id.
    waiting: BTreeMap<u64, (BranchAsk, Instant)>,
    /// The list, and when it was asked for if it did not come yet.
    rows: Option<Result<Vec<RouteBranchRow>, String>>,
    listing: Option<Instant>,
    /// The branches over a working set are among them.
    pub working_sets: bool,
    /// Changes with each list told.
    pub rows_version: u64,
    page: Option<Kept<PageSeen>>,
    standing: Option<Kept<BranchStanding>>,
    /// The plan last worked out, numbered.
    plan: Option<(u64, PlanOf, Result<BranchPlan, String>)>,
    plans: u64,
    /// The acts ended, for the page.
    acted: Vec<Acted>,
    /// The questions sent lately: how many, as of when.
    sent: Option<(u32, Instant)>,
}

/// A merge's plan on a network.
pub(crate) enum Planned<'a> {
    /// To ask for.
    Ask(BranchAsk),
    /// Asked for, not told yet.
    Waiting,
    /// Told: its number, the plan or why there is none.
    Ready(u64, &'a Result<BranchPlan, String>),
}

/// What is shown of an answer.
pub(crate) enum Told<'a, T> {
    /// Asked for (or about to be), nothing to show yet.
    Waiting,
    /// The answer (`true`: a newer one is asked for).
    Is(&'a Result<T, String>, bool),
}

impl NetBranches {
    fn waits(&self, of: impl Fn(&BranchAsk) -> bool) -> bool {
        self.waiting.values().any(|(a, _)| of(a))
    }

    /// The branches told.
    pub(crate) fn rows(&self) -> Option<&Result<Vec<RouteBranchRow>, String>> {
        self.rows.as_ref()
    }

    /// Whether the branch listed as `name` is over a working set.
    pub(crate) fn is_over_a_set(&self, name: &str) -> bool {
        matches!(&self.rows, Some(Ok(rows)) if rows.iter().any(|b| b.name == name && b.team.is_some()))
    }

    /// The list is asked for.
    pub(crate) fn listing(&self) -> bool {
        self.listing.is_some()
    }

    /// The act the server is carrying out.
    pub(crate) fn acting(&self) -> Option<&BranchAsk> {
        self.waiting.values().map(|(a, _)| a).find(|a| a.is_act())
    }

    /// The branch the server is asked to delete.
    pub(crate) fn deleting(&self) -> Option<&str> {
        self.deleting.as_ref().map(|d| d.1.as_str())
    }

    /// Something is waited for.
    pub(crate) fn busy(&self) -> bool {
        !self.waiting.is_empty() || self.listing.is_some() || self.deleting.is_some()
    }

    /// The server's answer to the deletion asked.
    fn deletion_ended(&mut self, result: Result<String, String>) -> Option<String> {
        let (_, branch, _) = self.deleting.take()?;
        let said = match &result {
            Ok(done) => done.clone(),
            Err(why) => format!("branch {branch}: {why}"),
        };
        self.again();
        self.deleted = Some((branch, result));
        Some(said)
    }

    /// Where branch `branch` stands; what to ask when it is not known, or
    /// not known lately, into `calls`.
    pub(crate) fn standing(&self, branch: &str, calls: &mut Vec<Call>) -> Told<'_, BranchStanding> {
        let kept = self.standing.as_ref().filter(|k| k.branch == branch);
        let waits = self.waits(|a| matches!(a, BranchAsk::Standing { branch: b } if b == branch));
        let asked = !waits && kept.is_none_or(|k| k.old || k.at.elapsed() > STANDING_AGAIN);
        if asked {
            calls.push(Call::Ask(BranchAsk::Standing {
                branch: branch.to_owned(),
            }));
        }
        match kept {
            Some(k) => Told::Is(&k.result, k.old),
            None => Told::Waiting,
        }
    }

    /// The state branch `branch` is known to be in.
    pub(crate) fn seen(&self, branch: &str) -> Option<&str> {
        let k = self
            .standing
            .as_ref()
            .filter(|k| k.branch == branch && !k.old)?;
        k.result.as_ref().ok().map(|s| s.seen.as_str())
    }

    /// What branch `branch` changes; asked for when it is not known, or
    /// was read at another state than the branch is known to be in.
    pub(crate) fn page(&self, branch: &str, calls: &mut Vec<Call>) -> Told<'_, PageSeen> {
        let now = self.seen(branch);
        let kept = self.page.as_ref().filter(|k| k.branch == branch);
        let waits = self.waits(|a| matches!(a, BranchAsk::Page { branch: b, .. } if b == branch));
        let old = kept.is_none_or(|k| {
            k.old || matches!((&k.result, now), (Ok(p), Some(now)) if p.seen != now)
        });
        if !waits && old {
            calls.push(Call::Ask(BranchAsk::Page {
                branch: branch.to_owned(),
                checks: false,
            }));
        }
        match kept {
            Some(k) => Told::Is(&k.result, old || waits),
            None => Told::Waiting,
        }
    }

    /// Everything told is asked for again (Refresh, an act done).
    pub(crate) fn again(&mut self) {
        self.rows_old();
        if let Some(k) = &mut self.standing {
            k.old = true;
        }
        if let Some(k) = &mut self.page {
            k.old = true;
        }
        self.plan = None;
    }

    fn rows_old(&mut self) {
        // (The rows shown stay until the new ones come.)
        self.listing = None;
        self.rows_version = 0;
    }

    /// The list is still to be asked for.
    pub(crate) fn list_wanted(&self) -> bool {
        self.listing.is_none() && (self.rows.is_none() || self.rows_version == 0)
    }

    /// The branches told by the server.
    pub(crate) fn listed(
        &mut self,
        result: Result<Vec<RouteBranchRow>, String>,
        working_sets: bool,
    ) {
        self.working_sets = working_sets;
        self.listing = None;
        self.rows = Some(result);
        self.plans += 1;
        self.rows_version = self.plans;
    }

    /// Whether a question may be sent `now` (then it is counted), and an
    /// act is counted.
    fn paced(&mut self, act: bool, now: Instant) -> bool {
        let (mut sent, mut at) = self.sent.unwrap_or((0, now));
        while sent > 0 && now.duration_since(at) >= QUESTION_EVERY {
            sent -= 1;
            at += QUESTION_EVERY;
        }
        if sent == 0 {
            at = now;
        }
        let may = act || sent < QUESTIONS;
        self.sent = Some((sent + u32::from(may), at));
        may
    }

    /// The answer to question `id`: for the status line when it is an
    /// act's.
    pub(crate) fn answered(
        &mut self,
        id: u64,
        result: Result<BranchReply, String>,
    ) -> Option<String> {
        let (ask, _) = self.waiting.remove(&id)?;
        // (Asked faster than the server takes questions: asked for again.)
        if !ask.is_act() && result.as_ref().is_err_and(|e| e.contains("slow down")) {
            return None;
        }
        let odd = || "the server answered something else".to_owned();
        let at = Instant::now();
        let branch = ask.branch().to_owned();
        match ask {
            BranchAsk::Page { .. } => {
                // (Changed since it was last asked where it stands.)
                if let (Ok(BranchReply::Page(p)), Some(now)) = (&result, self.seen(&branch))
                    && p.seen != now
                    && let Some(k) = &mut self.standing
                {
                    k.old = true;
                }
                self.page = Some(Kept {
                    branch,
                    result: result.and_then(|r| match r {
                        BranchReply::Page(p) => Ok(*p),
                        _ => Err(odd()),
                    }),
                    at,
                    old: false,
                });
                None
            }
            BranchAsk::Standing { .. } => {
                self.standing = Some(Kept {
                    branch,
                    result: result.and_then(|r| match r {
                        BranchReply::Standing(s) => Ok(*s),
                        _ => Err(odd()),
                    }),
                    at,
                    old: false,
                });
                None
            }
            BranchAsk::Plan {
                branch,
                routes,
                choices,
            } => {
                self.plans += 1;
                self.plan = Some((
                    self.plans,
                    (branch, routes, choices),
                    result.and_then(|r| match r {
                        BranchReply::Plan(p) => Ok(*p),
                        _ => Err(odd()),
                    }),
                ));
                None
            }
            // (An act is answered here only when it is refused.)
            act => Some(self.ended(act, result.and_then(|_| Err(odd())))),
        }
    }

    /// The answer to edit `id`: an act of this page's, for the status
    /// line.
    pub(crate) fn acted(&mut self, id: u64, result: Result<String, String>) -> Option<String> {
        if self.deleting.as_ref().is_some_and(|d| d.0 == id) {
            return self.deletion_ended(result);
        }
        let (ask, _) = self.waiting.remove(&id)?;
        Some(self.ended(ask, result))
    }

    fn ended(&mut self, ask: BranchAsk, result: Result<String, String>) -> String {
        let said = match &result {
            Ok(done) => done.clone(),
            Err(why) => format!("branch {}: {why}", ask.branch()),
        };
        self.again();
        self.acted.push(Acted { ask, result });
        said
    }

    /// The connection is gone, or an answer did not come: no more waited
    /// for.
    fn give_up(&mut self, all: bool) {
        let late: Vec<u64> = self
            .waiting
            .iter()
            .filter(|(_, (_, at))| all || at.elapsed() > ANSWER_MAX)
            .map(|(id, _)| *id)
            .collect();
        for id in late {
            let act = self.waiting.get(&id).is_some_and(|(a, _)| a.is_act());
            let why = if act {
                "no answer from the server: whether it was done shows in where the branch stands"
            } else {
                NO_ANSWER
            };
            self.answered(id, Err(why.into()));
        }
        if (self.deleting.as_ref()).is_some_and(|(_, _, at)| all || at.elapsed() > ANSWER_MAX) {
            let why = "no answer from the server: whether it was deleted shows in the list";
            self.deletion_ended(Err(why.into()));
        }
        if self
            .listing
            .is_some_and(|at| all || at.elapsed() > ANSWER_MAX)
        {
            self.listed(Err(NO_ANSWER.into()), true);
        }
    }
}

/// Whether the model is a network's, joined to.
pub(crate) fn on_network(model: &Model) -> bool {
    of(model).is_some()
}

/// The branches of the network joined to.
pub(crate) fn of(model: &Model) -> Option<&NetBranches> {
    model.remote.as_ref()?.network.as_ref().map(|n| &n.branches)
}

/// Why nothing about a branch is asked of the server or done there now.
pub(crate) fn silent(model: &Model) -> Option<String> {
    let r = model.remote.as_ref()?;
    let n = r.network.as_ref()?;
    if let Some(why) = &r.closed {
        return Some(format!("Disconnected from the server: {why}"));
    }
    match &n.info {
        None => Some("Waiting for the network's description…".into()),
        Some(i) if i.admin < ON_BRANCH_FROM => Some(
            "This server is of an older program: it lists the branches only. What a branch \
             changes, its approvals and its merge need the server updated"
                .into(),
        ),
        Some(_) => None,
    }
}

/// Why nothing is done on a branch now, whoever asks: [`silent`], this
/// program's plugins not the network's, an act under way.
pub(crate) fn no_act(model: &Model) -> Option<String> {
    if let Some(why) = silent(model) {
        return Some(why);
    }
    let r = model.remote.as_ref()?;
    if let Some(why) = r.plugins.as_ref().and_then(|p| p.read_only.clone()) {
        return Some(why);
    }
    let n = of(model)?;
    if let Some(branch) = n.deleting() {
        return Some(format!("The server is asked to delete {branch}: a moment"));
    }
    n.acting()
        .map(|a| format!("The server is asked to {}: a moment", a.describe()))
}

/// The plan of `source` with `choices` when a network's server works it
/// out (a merge into the mains, on a network).
pub(crate) fn planned<'a>(
    model: &'a Model,
    source: &Source,
    choices: &Choices,
) -> Option<Planned<'a>> {
    let n = of(model)?;
    let Source::RouteMerge { branch, routes } = source else {
        return None;
    };
    if let Some((number, (b, r, c), result)) = &n.plan
        && b == branch
        && r == routes
        && c == choices
    {
        return Some(Planned::Ready(*number, result));
    }
    // One at a time: the choices made meanwhile are asked for after it.
    if n.waits(|a| matches!(a, BranchAsk::Plan { .. })) || n.acting().is_some() {
        return Some(Planned::Waiting);
    }
    Some(Planned::Ask(BranchAsk::Plan {
        branch: branch.clone(),
        routes: routes.clone(),
        choices: choices.clone(),
    }))
}

/// Sends what the Routes page asks for, and tells it how its acts ended;
/// nothing is waited for.
pub(crate) fn exchange(r: &mut Ready, page: &mut RoutesPage) {
    let calls = page.take_calls();
    let silent = silent(&r.model);
    let Some(remote) = r.model.remote.as_mut() else {
        return;
    };
    let closed = remote.closed.is_some();
    let Some(n) = remote.network.as_mut() else {
        return;
    };
    n.branches.give_up(closed);
    let now = Instant::now();
    for call in calls {
        match call {
            Call::List if !closed && n.branches.paced(false, now) => {
                let sent = remote.link.send(ClientMsg::RouteBranches {
                    model: n.model.clone(),
                });
                match sent {
                    Ok(()) => n.branches.listing = Some(Instant::now()),
                    Err(e) => n.branches.listed(Err(e), true),
                }
            }
            Call::Again => n.branches.again(),
            // (The operation a shared project's branches are deleted by, by
            // the server's rules for this branch.)
            Call::Delete(branch) if silent.is_none() && n.branches.deleting.is_none() => {
                n.branches.paced(true, now);
                let id = remote.link.next_id();
                let sent = remote.link.send(ClientMsg::RequestOn {
                    id,
                    model: n.model.clone(),
                    op: ohl_server::Op::DeleteLine {
                        name: branch.clone(),
                    },
                    line: ohl_session::versions::MAIN.into(),
                });
                n.branches.deleting = Some((id, branch, now));
                if let Err(e) = sent {
                    n.branches.deletion_ended(Err(e));
                }
            }
            Call::Ask(ask) if silent.is_none() && n.branches.paced(ask.is_act(), now) => {
                let id = remote.link.next_id();
                let sent = remote.link.send(ClientMsg::OnBranch {
                    id,
                    model: n.model.clone(),
                    ask: ask.clone(),
                });
                n.branches.waiting.insert(id, (ask, Instant::now()));
                if let Err(e) = sent {
                    n.branches.answered(id, Err(e));
                }
            }
            _ => {}
        }
    }
    for a in std::mem::take(&mut n.branches.acted) {
        page.acted(a);
    }
    if let Some((branch, result)) = n.branches.deleted.take() {
        page.branch_deleted(&branch, result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(n: &mut NetBranches, id: u64, seen: &str) {
        n.waiting.insert(
            id,
            (
                BranchAsk::Standing {
                    branch: "work".into(),
                },
                Instant::now(),
            ),
        );
        n.answered(
            id,
            Ok(BranchReply::Standing(Box::new(BranchStanding {
                seen: seen.into(),
                ..Default::default()
            }))),
        );
    }

    #[test]
    fn asked_once_and_again_after_an_act() {
        let mut n = NetBranches::default();
        let mut calls = Vec::new();
        assert!(matches!(n.standing("work", &mut calls), Told::Waiting));
        assert_eq!(calls.len(), 1);
        standing(&mut n, 1, "a");
        calls.clear();
        assert!(matches!(
            n.standing("work", &mut calls),
            Told::Is(Ok(_), false)
        ));
        assert!(calls.is_empty());
        // An act refused: said, and everything asked for again.
        let act = BranchAsk::Submit {
            route: None,
            branch: "work".into(),
            seen: "a".into(),
            reviewers: Vec::new(),
            note: String::new(),
        };
        n.waiting.insert(2, (act.clone(), Instant::now()));
        assert_eq!(n.acting(), Some(&act));
        let said = n.answered(2, Err("not yours".into())).unwrap();
        assert!(said.contains("not yours"), "{said}");
        assert_eq!(n.acted[0].result, Err("not yours".into()));
        assert!(matches!(
            n.standing("work", &mut calls),
            Told::Is(Ok(_), true)
        ));
        assert_eq!(calls.len(), 1);
        assert!(n.list_wanted());
        // An answer nobody waits for changes nothing.
        assert!(n.acted(99, Ok("done".into())).is_none());
    }

    /// No more questions than the server takes; an act always goes.
    #[test]
    fn questions_are_paced_and_asked_again() {
        let mut n = NetBranches::default();
        let t = Instant::now();
        let taken =
            |n: &mut NetBranches, at: Instant| (0..20).filter(|_| n.paced(false, at)).count();
        assert_eq!(taken(&mut n, t), QUESTIONS as usize);
        assert!(n.paced(true, t));
        assert_eq!(taken(&mut n, t + QUESTION_EVERY), 0);
        assert_eq!(taken(&mut n, t + 3 * QUESTION_EVERY), 2);
        assert_eq!(taken(&mut n, t + 100 * QUESTION_EVERY), QUESTIONS as usize);
        // Refused for it all the same: not taken as the answer.
        let ask = BranchAsk::Standing {
            branch: "work".into(),
        };
        n.waiting.insert(1, (ask, t));
        assert!(
            n.answered(1, Err("too many questions at once: slow down".into()))
                .is_none()
        );
        let mut calls = Vec::new();
        assert!(matches!(n.standing("work", &mut calls), Told::Waiting));
        assert_eq!(calls.len(), 1);
    }

    #[test]
    fn a_connection_gone_ends_what_is_waited_for() {
        let mut n = NetBranches::default();
        n.waiting.insert(
            1,
            (
                BranchAsk::Page {
                    branch: "work".into(),
                    checks: false,
                },
                Instant::now(),
            ),
        );
        n.listing = Some(Instant::now());
        n.give_up(false);
        assert!(n.busy());
        n.give_up(true);
        assert!(!n.busy());
        assert!(matches!(n.rows(), Some(Err(_))));
    }
}
